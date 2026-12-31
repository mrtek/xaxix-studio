import http from "node:http";

function sleep(ms) {
  return new Promise((resolve) => setTimeout(resolve, ms));
}

function extractUserText(messages) {
  if (!Array.isArray(messages) || messages.length === 0) return "";
  const last = messages[messages.length - 1];
  if (typeof last?.content === "string") return last.content;
  if (Array.isArray(last?.content)) {
    return last.content
      .filter((p) => p?.type === "text" && typeof p.text === "string")
      .map((p) => p.text)
      .join(" ");
  }
  return "";
}

function buildSmartResponseContent(body, config = {}) {
  const sysMsg = (Array.isArray(body?.messages) ? body.messages[0]?.content : "") || "";
  const sysStr = typeof sysMsg === "string" ? sysMsg : JSON.stringify(sysMsg);
  const userText = extractUserText(body?.messages);

  // Detect director script split request (expects JSON array)
  if (
    sysStr.includes("continuity_mode") &&
    sysStr.includes("duration_sec") &&
    sysStr.trim().includes("[")
  ) {
    const scenes = [
      {
        title: "Сцена 1: Вступление",
        continuity_mode: "shot",
        duration_sec: 8,
        mode: "t2v",
        prompt_en:
          "cinematic wide tracking shot across rain-slicked neon boulevard at dusk, warm reflections on wet asphalt, gentle camera push-in, ambient city hum and distant rain",
        prompt_ru: "Широкий план неонового бульвара после дождя с плавным наездом камеры",
      },
      {
        title: "Сцена 2: Кульминация",
        continuity_mode: "context",
        duration_sec: 5,
        mode: "t2v",
        prompt_en:
          "dynamic medium shot following the protagonist turning toward warm amber backlight, flowing coat motion in evening breeze, footsteps and fabric rustle",
        prompt_ru: "Средний план главного героя в тёплом контровом свете с динамикой движения",
      },
    ];
    return JSON.stringify(scenes);
  }

  // Detect plist / frame series request
  const wantsPlist =
    config.plistCount ||
    sysStr.includes('"prompts"') ||
    sysStr.toLowerCase().includes("plist");

  const baseEn =
    "A candid sunlit editorial photograph of a young woman with chestnut wavy hair standing near a tall arched loft window, wearing a tailored dark wool coat over a silk blouse, soft natural window light sculpting subtle shadows across warm wooden floorboards and plaster walls, shallow depth of field, calm confident expression looking toward the lens, crisp focus on eyes and fabric weave, rich analog film tones with balanced highlights and deep shadows.";

  if (wantsPlist) {
    const count = config.plistCount || 4;
    const prefix = "Sunlit editorial scene featuring Elena, a 25-year-old woman with chestnut wavy hair in a tailored dark coat, warm loft interior.";
    const actions = [
      "Standing calmly by the tall arched window looking out over morning rooftops.",
      "Turning toward the camera with a subtle confident smile, hand resting on a wooden chair.",
      "Walking slowly across warm oak floorboards holding a ceramic cup of coffee.",
      "Sitting on a leather armchair reading notes under soft directional sunlight.",
      "Leaning near a bookshelf in warm afternoon light, relaxed posture.",
      "Stepping onto a stone balcony as gentle breeze moves her hair.",
    ];
    const prompts = [];
    for (let i = 0; i < count; i++) {
      prompts.push({
        title: `Кадр ${i + 1}`,
        prompt_en: `${prefix} ${actions[i % actions.length]}`,
        prompt_ru: `Кадр ${i + 1}: Елена в тёплом лофте (${userText.slice(0, 40)}).`,
      });
    }
    return JSON.stringify({
      prompt_en: prompts[0].prompt_en,
      prompt_ru: prompts[0].prompt_ru,
      selected_loras: config.selectedLoras || [],
      prompts,
    });
  }

  return JSON.stringify({
    prompt_en: config.promptEn || `${baseEn} Scene context: ${userText.slice(0, 80).replace(/[^\x20-\x7E]/g, "scene")}`.trim(),
    prompt_ru: config.promptRu || `Детализированная сцена на основе запроса: ${userText}`,
    selected_loras: config.selectedLoras || [],
  });
}

export async function startMockLlama(options = {}) {
  const requests = [];
  const queuedResponses = [];
  let healthy = options.healthy !== false;
  let mode = options.mode || "smart";
  let modeConfig = options.config || {};
  let customHandler = options.handler || null;

  const server = http.createServer(async (req, res) => {
    const urlPath = (req.url || "/").split("?")[0];

    if (req.method === "GET" && urlPath === "/health") {
      if (!healthy) {
        res.writeHead(503, { "Content-Type": "application/json" });
        res.end(JSON.stringify({ status: "error" }));
        return;
      }
      res.writeHead(200, { "Content-Type": "application/json" });
      res.end(JSON.stringify({ status: "ok" }));
      return;
    }

    if (req.method === "POST" && urlPath === "/v1/chat/completions") {
      const chunks = [];
      for await (const chunk of req) chunks.push(chunk);
      const rawBody = Buffer.concat(chunks).toString("utf8");
      let body = null;
      try {
        body = JSON.parse(rawBody);
      } catch {
        body = null;
      }

      const record = {
        timestamp: Date.now(),
        method: req.method,
        path: urlPath,
        headers: { ...req.headers },
        rawBody,
        body,
      };
      requests.push(record);

      let spec = queuedResponses.length > 0 ? queuedResponses.shift() : null;
      if (!spec && customHandler) {
        spec = await customHandler(record);
      }

      if (spec) {
        if (spec.delayMs) await sleep(spec.delayMs);
        const status = spec.status || 200;
        res.writeHead(status, {
          "Content-Type": "application/json",
          ...(spec.headers || {}),
        });
        if (spec.body !== undefined) {
          res.end(typeof spec.body === "string" ? spec.body : JSON.stringify(spec.body));
        } else {
          const content =
            typeof spec.content === "string" ? spec.content : JSON.stringify(spec.content);
          res.end(
            JSON.stringify({
              id: `chatcmpl-mock-${requests.length}`,
              object: "chat.completion",
              choices: [{ index: 0, message: { role: "assistant", content }, finish_reason: "stop" }],
            }),
          );
        }
        return;
      }

      if (mode === "error_500") {
        res.writeHead(500, { "Content-Type": "application/json" });
        res.end(JSON.stringify({ error: { message: "Simulated llama-server 500 failure" } }));
        return;
      }

      if (mode === "malformed_json") {
        res.writeHead(200, { "Content-Type": "application/json" });
        res.end(
          JSON.stringify({
            id: `chatcmpl-mock-${requests.length}`,
            choices: [
              {
                index: 0,
                message: { role: "assistant", content: "NOT VALID JSON AT ALL" },
                finish_reason: "stop",
              },
            ],
          }),
        );
        return;
      }

      if (mode === "delay") {
        await sleep(modeConfig.delayMs || 2000);
      }

      let content = buildSmartResponseContent(body, modeConfig);
      if (mode === "think_wrapper") {
        content = `<think>\nInternal chain-of-thought reasoning here...\n</think>\n${content}`;
      }

      res.writeHead(200, { "Content-Type": "application/json" });
      res.end(
        JSON.stringify({
          id: `chatcmpl-mock-${requests.length}`,
          object: "chat.completion",
          choices: [{ index: 0, message: { role: "assistant", content }, finish_reason: "stop" }],
        }),
      );
      return;
    }

    res.writeHead(404, { "Content-Type": "application/json" });
    res.end(JSON.stringify({ error: `Not found: ${req.method} ${urlPath}` }));
  });

  await new Promise((resolve, reject) => {
    server.once("error", reject);
    server.listen(0, "127.0.0.1", resolve);
  });

  const addr = server.address();
  const port = addr && typeof addr === "object" ? addr.port : 0;

  return {
    port,
    url: `http://127.0.0.1:${port}`,
    requests,
    lastRequest() {
      return requests[requests.length - 1] || null;
    },
    setHealthy(val) {
      healthy = Boolean(val);
    },
    setResponseMode(nextMode, nextConfig = {}) {
      mode = nextMode;
      modeConfig = nextConfig;
      customHandler = null;
    },
    setHandler(fn) {
      customHandler = fn;
    },
    queueResponse(respSpec) {
      queuedResponses.push(respSpec);
    },
    reset() {
      requests.length = 0;
      queuedResponses.length = 0;
      healthy = true;
      mode = "smart";
      modeConfig = {};
      customHandler = null;
    },
    close() {
      server.closeAllConnections?.();
      return new Promise((resolve) => server.close(() => resolve()));
    },
  };
}
