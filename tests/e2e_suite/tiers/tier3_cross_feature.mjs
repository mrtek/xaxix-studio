import fs from "node:fs";
import path from "node:path";

import {
  assert,
  assertComfyGraphValid,
  buildTinyPngBuffer,
  openStudioPage,
  startMockComfy,
  startMockLlama,
  withWorkspace,
} from "../lib/harness_client.mjs";

const SEL = {
  userPrompt: 'textarea[placeholder*="Опишите сцену"]',
  enhancedEn: 'textarea[placeholder*="Detailed English prompt"]',
  removeLoraBtn: 'button[title="Удалить LoRA"]',
  loraRangeInput: 'input[type="range"][title^="Вес:"]',
  loraSearchInput: 'input[placeholder*="Поиск скачанных LoRA"]',
  fileImageInput: 'input[type="file"][accept="image/*"]',
};

async function waitForHostCondition(fn, timeoutMs = 8000, errorMsg = null) {
  const deadline = Date.now() + timeoutMs;
  let lastErr = null;
  while (Date.now() < deadline) {
    try {
      if (await fn()) return true;
    } catch (err) {
      lastErr = err;
    }
    await new Promise((resolve) => setTimeout(resolve, 25));
  }
  throw new Error(
    errorMsg || `Timed out (${timeoutMs}ms) waiting for host condition${lastErr ? `: ${lastErr.message}` : ""}`,
  );
}

async function waitForStudioSettled(studio) {
  await studio.page.waitForCondition(
    `Array.isArray(window.__E2E_INVOKES__) && window.__E2E_INVOKES__.some((i) => i.cmd === "get_system_specs") && window.__E2E_INVOKES__.some((i) => i.cmd === "get_loras_registry")`,
    8000,
  );
  await studio.page.waitForCondition(
    `Boolean(document.body && (document.body.textContent || "").includes("Подключённые LoRA"))`,
    6000,
  );
}

function getAllActiveLorasFromGraph(graph) {
  const active = [];
  for (const node of Object.values(graph || {})) {
    if (node && node.class_type === "Power Lora Loader (rgthree)" && node.inputs) {
      for (const [k, v] of Object.entries(node.inputs)) {
        if (k.startsWith("lora_") && v && typeof v === "object" && v.on === true) {
          active.push({ lora: v.lora, strength: v.strength });
        }
      }
    }
  }
  return active;
}

function extractImageUrlParts(requestBody) {
  const messages = Array.isArray(requestBody?.messages) ? requestBody.messages : [];
  const parts = [];
  for (const msg of messages) {
    if (Array.isArray(msg?.content)) {
      for (const p of msg.content) {
        if (p?.type === "image_url" && p?.image_url?.url) {
          parts.push(p.image_url.url);
        }
      }
    }
  }
  return parts;
}

async function waitForPageText(page, text, timeoutMs = 3000, errorMsg = null) {
  try {
    await page.waitForCondition(
      `Boolean(document.body && (document.body.textContent || "").includes(${JSON.stringify(text)}))`,
      timeoutMs,
    );
  } catch {
    const body = await page.textContent().catch(() => "");
    throw new Error(errorMsg || `Expected UI text '${text}' not found within ${timeoutMs}ms. Visible excerpt: ${body.slice(0, 300)}`);
  }
}

async function paintMaskStrokeOnCanvas(page, canvasSelector = "canvas") {
  await page.waitForSelector(canvasSelector, 5000);
  const box = await page.eval(`(() => {
    const c = document.querySelector(${JSON.stringify(canvasSelector)});
    if (!c) return null;
    c.scrollIntoView({ block: "center", inline: "center" });
    const r = c.getBoundingClientRect();
    return { x: r.left, y: r.top, w: r.width, h: r.height };
  })()`);
  assert.ok(box && box.w > 20 && box.h > 20, "MaskCanvas <canvas> did not render with valid dimensions");

  const startX = box.x + box.w * 0.25;
  const startY = box.y + box.h * 0.35;
  const endX = box.x + box.w * 0.75;
  const endY = box.y + box.h * 0.65;

  await page.session.send("Input.dispatchMouseEvent", { type: "mouseMoved", x: startX, y: startY });
  await page.session.send("Input.dispatchMouseEvent", {
    type: "mousePressed",
    x: startX,
    y: startY,
    button: "left",
    clickCount: 1,
  });
  for (let i = 1; i <= 6; i++) {
    const mx = startX + ((endX - startX) * i) / 6;
    const my = startY + ((endY - startY) * i) / 6;
    await page.session.send("Input.dispatchMouseEvent", { type: "mouseMoved", x: mx, y: my, button: "left" });
  }
  await page.session.send("Input.dispatchMouseEvent", {
    type: "mouseReleased",
    x: endX,
    y: endY,
    button: "left",
    clickCount: 1,
  });
}

export function registerTests(addTest) {
  // E2E-T3-01: F1.4 + F1.6 + F1.7
  addTest({
    id: "E2E-T3-01",
    tier: 3,
    group: "FG-1B",
    name: "Pre-LLM photoreal LoRA exclusion on anime + transparent UI LoRA sync + zero hidden always_on injection",
    fn: async (ctx) => {
      const rh = await ctx.getRustHarness();
      const vite = await ctx.getViteServer();
      const llama = await startMockLlama({
        mode: "smart",
        config: {
          promptEn:
            "2D anime illustration of a fearless swordswoman standing atop a neon-lit pagoda roof under falling rain, cel shading, clean dynamic lineart, glowing katana blade, atmospheric mist, vibrant dusk sky.",
          promptRu: "Аниме-иллюстрация девушки-мечника на крыше неоновой пагоды под дождём.",
          selectedLoras: [
            {
              id: "test_anime_ink",
              filename: "anime_ink_style_test.safetensors",
              weight: 0.85,
              reason: "Аниме контур и штриховка",
            },
          ],
        },
      });
      const comfy = await startMockComfy();

      try {
        await withWorkspace(
          async (ws) => {
            await ws.installDummyLora("skindetails_krea2_loraholic.safetensors");
            await ws.installDummyLora("AddMicroDetails_Krea2_v2.safetensors");
            await ws.installDummyLora("anime_ink_style_test.safetensors");

            const studio = await openStudioPage({
              viteUrl: vite.url,
              tauriMode: "rust",
              rustHarness: rh,
              mockComfy: comfy,
              workspacePath: ws.workspacePath,
              enterStudio: true,
            });

            try {
              await waitForStudioSettled(studio);
              // F1.7: Default always_on installed image LoRAs must appear in UI
              await waitForPageText(studio.page, "Подключённые LoRA (2)", 6000);
              const initialText = await studio.page.textContent();
              assert.ok(
                initialText.includes("Krea 2 Realism Slider") && initialText.includes("Krea2 AIO NSFW LoRA"),
                "Expected default installed always_on image LoRAs in UI",
              );

              await studio.page.fill(SEL.userPrompt, "аниме девушка-мечник под дождём");
              await studio.page.clickByText("button", "Улучшить промпт");

              await studio.page.waitForCondition(
                `(() => { const el = document.querySelector(${JSON.stringify(SEL.enhancedEn)}); return el && el.value.includes("swordswoman"); })()`,
                10000,
              );

              // F1.4: Pre-LLM filter excluded photoreal LoRAs before sending to LLM
              assert.ok(llama.requests.length >= 1, "Expected /v1/chat/completions call");
              const sysPrompt = llama.lastRequest().body.messages[0].content;
              assert.ok(!sysPrompt.includes("skindetails_krea2_loraholic.safetensors"), "Photoreal skindetails LoRA leaked into anime LLM prompt");
              assert.ok(!sysPrompt.includes("AddMicroDetails_Krea2_v2.safetensors"), "Photoreal AddMicroDetails LoRA leaked into anime LLM prompt");
              assert.ok(sysPrompt.includes("anime_ink_style_test.safetensors"), "Anime LoRA should remain in LLM catalog");

              // F1.7: UI updated: RealismSlider removed for anime, Anime Ink Style added
              const postEnhanceText = await studio.page.textContent();
              assert.ok(!postEnhanceText.includes("Krea 2 Realism Slider"), "RealismSlider should be removed for anime prompt");
              assert.ok(postEnhanceText.includes("Anime Ink Style"), "LLM-selected Anime Ink Style LoRA must appear in UI");

              // Generate & verify ComfyUI graph matches exact UI LoRAs without hidden always_on injection (F1.6)
              await studio.page.clickByText("button", "Отправить на генерацию");
              await studio.page.waitForCondition(
                `window.__E2E_INVOKES__.some((i) => i.cmd === "generate_image")`,
                8000,
              );
              await waitForHostCondition(
                () => comfy.submittedPrompts.length >= 1,
                8000,
                "Expected ComfyUI prompt submission",
              );
              await studio.page.waitForCondition(
                `Boolean(document.body && (document.body.textContent || "").includes("Кадры сессии:"))`,
                8000,
              );
              assert.ok(comfy.submittedPrompts.length >= 1, "Expected ComfyUI prompt submission");

              const graph = comfy.submittedPrompts[0].prompt;
              assertComfyGraphValid(graph);
              const activeGraphLoras = getAllActiveLorasFromGraph(graph);
              const activeNames = activeGraphLoras.map((l) => l.lora);
              assert.ok(!activeNames.includes("RealismSlider-v1.safetensors"), "Hidden RealismSlider must not be injected into ComfyUI graph");
              assert.ok(activeNames.includes("anime_ink_style_test.safetensors"), "UI Anime Ink Style LoRA must be in ComfyUI graph");
            } finally {
              await studio.close();
            }
          },
          {
            llamaPort: llama.port,
            comfyPort: comfy.port,
            installAlwaysOnLoras: true,
            extraLoras: [
              {
                id: "test_anime_ink",
                name: "Anime Ink Style",
                category: "image",
                group: "style",
                base_model: "Krea 2",
                filename: "anime_ink_style_test.safetensors",
                size_mb: 50.0,
                always_on: false,
                nsfw: false,
                default_weight: 0.85,
                recommended_range: [0.4, 1.2],
                trigger_words: ["anime_ink"],
                tags: ["anime", "2d", "cel"],
                description: "Anime ink style LoRA",
                download_url: "",
                model_url: "",
              },
            ],
          },
        );
      } finally {
        await comfy.close();
        await llama.close();
      }
    },
  });

  // E2E-T3-02: F1.1 + F1.2 + F3.1 + F3.2
  addTest({
    id: "E2E-T3-02",
    tier: 3,
    group: "FG-3",
    name: "LLM speed params + KV-cache prefix invariance + always vs keyword-triggered auto skills",
    fn: async (ctx) => {
      const rh = await ctx.getRustHarness();
      const llama = await startMockLlama({ mode: "smart" });
      try {
        await withWorkspace(
          async (ws) => {
            const alwaysSkillPath = path.join(ws.fixturesDir, "noir_always.md");
            const autoSkillPath = path.join(ws.fixturesDir, "acting_auto.md");
            fs.writeFileSync(
              alwaysSkillPath,
              "---\nname: Always Cinema Prefix\nmode: always\ntabs: [txt2img]\n---\nALWAYS_SKILL_MARKER: Maintain crisp 35mm cinematic framing.\n",
              "utf8",
            );
            fs.writeFileSync(
              autoSkillPath,
              "---\nname: Acting Auto Skill\nmode: auto\nkeywords: [эмоция, диалог]\ntabs: [txt2img]\n---\nAUTO_SKILL_MARKER: Describe subtle facial micro-expressions and dialogue tension.\n",
              "utf8",
            );

            // Requires M3 skills API
            const importedAlways = await rh.invoke("import_ai_skill", {
              workspace_path: ws.workspacePath,
              source_path: alwaysSkillPath,
            });
            const importedAuto = await rh.invoke("import_ai_skill", {
              workspace_path: ws.workspacePath,
              source_path: autoSkillPath,
            });
            assert.ok(importedAlways?.id && importedAuto?.id, "Expected imported skill metadata with IDs");

            await rh.invoke("set_ai_skill_mode", {
              workspace_path: ws.workspacePath,
              skill_id: importedAlways.id,
              mode: "always",
            });
            await rh.invoke("set_ai_skill_mode", {
              workspace_path: ws.workspacePath,
              skill_id: importedAuto.id,
              mode: "auto",
            });

            const res1 = await rh.invoke("enhance_prompt", {
              prompt: "портрет у окна",
              category: "image",
              tab: "txt2img",
              lora_mode: "off",
              workspace_path: ws.workspacePath,
            });
            const res2 = await rh.invoke("enhance_prompt", {
              prompt: "актёрская игра, диалог, сильная эмоция",
              category: "image",
              tab: "txt2img",
              lora_mode: "off",
              workspace_path: ws.workspacePath,
            });

            assert.equal(llama.requests.length, 2, "Expected 2 /v1/chat/completions requests");
            for (const [idx, req] of llama.requests.entries()) {
              assert.equal(req.body.cache_prompt, true, `Req ${idx + 1} missing cache_prompt: true`);
              assert.equal(req.body.chat_template_kwargs?.enable_thinking, false, `Req ${idx + 1} missing enable_thinking: false`);
              assert.equal(req.body.thinking_budget_tokens, 0, `Req ${idx + 1} missing thinking_budget_tokens: 0`);
            }

            const sys1 = llama.requests[0].body.messages[0].content;
            const sys2 = llama.requests[1].body.messages[0].content;
            assert.ok(sys1.includes("ALWAYS_SKILL_MARKER") && sys2.includes("ALWAYS_SKILL_MARKER"), "always skill must appear in both system prompts");
            assert.ok(!sys1.includes("AUTO_SKILL_MARKER"), "auto skill must NOT appear when keywords do not match");
            assert.ok(sys2.includes("AUTO_SKILL_MARKER"), "auto skill MUST appear when keywords match");

            const idxSuffix1 = sys1.indexOf("### TARGET SKILL SPECIFICATION:");
            const idxSuffix2 = sys2.indexOf("### TARGET SKILL SPECIFICATION:");
            assert.ok(idxSuffix1 > 0 && idxSuffix2 > 0, "Expected variable suffix boundary marker");
            assert.equal(
              sys1.slice(0, idxSuffix1),
              sys2.slice(0, idxSuffix2),
              "KV-cache prefix (including always skill) must be byte-identical across calls",
            );

            assert.ok(Array.isArray(res1.active_skills) && Array.isArray(res2.active_skills), "Expected active_skills telemetry array");
            assert.ok(!res1.active_skills.includes(importedAuto.id), "res1 must omit non-matching auto skill");
            assert.ok(res2.active_skills.includes(importedAuto.id), "res2 must include matching auto skill");
          },
          { llamaPort: llama.port },
        );
      } finally {
        await llama.close();
      }
    },
  });

  // E2E-T3-03: F2.3 + F2.4 + F1.7
  addTest({
    id: "E2E-T3-03",
    tier: 3,
    group: "FG-2",
    name: "ref2img PNG upload without blob: URLs + manual LoRA weight 0.75 preserved across VLM enhance and ComfyUI",
    fn: async (ctx) => {
      const rh = await ctx.getRustHarness();
      const vite = await ctx.getViteServer();
      const llama = await startMockLlama({ mode: "smart" });
      const comfy = await startMockComfy();

      try {
        await withWorkspace(
          async (ws) => {
            await ws.installDummyLora("Detailer-KREA2.safetensors");
            const studio = await openStudioPage({
              viteUrl: vite.url,
              tauriMode: "rust",
              rustHarness: rh,
              mockComfy: comfy,
              workspacePath: ws.workspacePath,
              enterStudio: true,
            });

            try {
              await waitForStudioSettled(studio);
              // Switch to ref2img
              await studio.page.clickByText("button", "Изображение по референсам");
              await waitForPageText(studio.page, "Референсные изображения (1–4 кадра)", 5000);

              // Upload PNG via file input
              await studio.page.uploadDataFile(
                SEL.fileImageInput,
                "hero_ref.png",
                "image/png",
                buildTinyPngBuffer(64, 64, [40, 180, 250]),
              );
              await studio.page.waitForSelector('img[alt="Референс #1"]', 5000);

              const imgSrc = await studio.page.eval(`document.querySelector('img[alt="Референс #1"]')?.getAttribute("src") || ""`);
              assert.ok(
                !imgSrc.startsWith("blob:"),
                `F2.3 violation: uploaded ref2img preview uses blob: URL (${imgSrc}) instead of base64 data URI or workspace path`,
              );

              // Switch LoRA mode to Ручной, clear defaults, add Detailer-KREA2 at weight 0.75
              await studio.page.clickByText("button", "Ручной", { exact: true });
              while (true) {
                const count = await studio.page.eval(`document.querySelectorAll(${JSON.stringify(SEL.removeLoraBtn)}).length`);
                if (!count) break;
                await studio.page.click(SEL.removeLoraBtn);
                await studio.page.waitForCondition(
                  `document.querySelectorAll(${JSON.stringify(SEL.removeLoraBtn)}).length < ${count}`,
                  3000,
                );
              }
              await studio.page.clickByText("button", "Добавить LoRA");
              await studio.page.fill(SEL.loraSearchInput, "Detail");
              await waitForPageText(studio.page, "Detail Slider", 5000);
              await studio.page.clickByText("button", "Detail Slider");
              await studio.page.setRangeValue(SEL.loraRangeInput, "0.75");

              await studio.page.fill(SEL.userPrompt, "добавь неоновое освещение с референса");
              await studio.page.clickByText("button", "Улучшить промпт");

              await studio.page.waitForCondition(
                `window.__E2E_INVOKES__.some((i) => i.cmd === "enhance_prompt")`,
                8000,
              );
              await studio.page.waitForCondition(
                `(() => { const el = document.querySelector(${JSON.stringify(SEL.enhancedEn)}); return el && el.value.length > 10; })()`,
                10000,
              );
              await waitForHostCondition(() => llama.requests.length >= 1, 5000, "Expected /v1/chat/completions request");

              // Verify VLM images payload (F2.4)
              const invokes = await studio.getInvokes();
              const enhCall = invokes.find((i) => i.cmd === "enhance_prompt");
              const sentImages = enhCall?.args?.request?.images || enhCall?.args?.images;
              assert.ok(
                Array.isArray(sentImages) && sentImages.length === 1,
                `F2.4 violation: enhance_prompt did not receive attached ref2img image (got ${JSON.stringify(sentImages)})`,
              );
              assert.ok(!String(sentImages[0]).startsWith("blob:"), "enhance_prompt image must not be blob:");

              assert.ok(llama.requests.length >= 1, "Expected /v1/chat/completions request");
              const imageUrls = extractImageUrlParts(llama.lastRequest().body);
              assert.ok(imageUrls.length >= 1, "Expected image_url content part in /v1/chat/completions VLM request");

              // Verify manual LoRA weight 0.75 preserved
              const uiWeight = await studio.page.eval(`document.querySelector(${JSON.stringify(SEL.loraRangeInput)})?.value`);
              assert.equal(Number(uiWeight), 0.75, "Manual LoRA weight 0.75 must be preserved after enhance_prompt");

              await studio.page.clickByText("button", "Отправить на генерацию");
              await studio.page.waitForCondition(
                `window.__E2E_INVOKES__.some((i) => i.cmd === "generate_image")`,
                8000,
              );
              await waitForHostCondition(() => comfy.submittedPrompts.length >= 1, 8000, "Expected ComfyUI submission");
              await studio.page.waitForCondition(
                `Boolean(document.body && (document.body.textContent || "").includes("Кадры сессии:"))`,
                8000,
              );
              assert.ok(comfy.submittedPrompts.length >= 1, "Expected ComfyUI submission");
              const graph = comfy.submittedPrompts[0].prompt;
              assertComfyGraphValid(graph);
              const loras = getAllActiveLorasFromGraph(graph);
              assert.ok(
                loras.some((l) => l.lora === "Detailer-KREA2.safetensors" && Math.abs(l.strength - 0.75) < 0.01),
                `Expected Detailer-KREA2.safetensors @ 0.75 in ComfyUI graph, got ${JSON.stringify(loras)}`,
              );
            } finally {
              await studio.close();
            }
          },
          { llamaPort: llama.port, comfyPort: comfy.port, installedLoras: ["Detailer-KREA2.safetensors"] },
        );
      } finally {
        await comfy.close();
        await llama.close();
      }
    },
  });

  // E2E-T3-04: F2.4 + F4.5
  addTest({
    id: "E2E-T3-04",
    tier: 3,
    group: "FG-4B",
    name: "Character @Ари auto-resolves image_path into VLM images and description_en in ref2vid enhance_prompt",
    fn: async (ctx) => {
      const rh = await ctx.getRustHarness();
      const vite = await ctx.getViteServer();
      const llama = await startMockLlama({ mode: "smart" });

      try {
        await withWorkspace(
          async (ws) => {
            const ariImg = path.join(ws.workspacePath, "outputs", "images", "ari_sheet.png");
            await ws.createPng("ari_tmp.png");
            fs.copyFileSync(path.join(ws.fixturesDir, "ari_tmp.png"), ariImg);

            // Requires M4 characters API
            await rh.invoke("save_character", {
              workspace_path: ws.workspacePath,
              character: {
                id: "char_ari",
                name: "Ари",
                description_en: "young silver-haired cyber dancer wearing a crimson cropped jacket",
                description_ru: "сереброволосая кибер-танцовщица в алой куртке",
                image_path: ariImg,
                style: "photorealism",
                created_at: new Date().toISOString(),
              },
            });

            const studio = await openStudioPage({
              viteUrl: vite.url,
              tauriMode: "rust",
              rustHarness: rh,
              workspacePath: ws.workspacePath,
              enterStudio: true,
            });

            try {
              await waitForStudioSettled(studio);
              await studio.page.clickByText("button", "Видео", { exact: true });
              await studio.page.clickByText("button", "Видео по референсам");
              await studio.page.fill(SEL.userPrompt, "@Ари танцует под неоновым дождём");
              await studio.page.clickByText("button", "Улучшить промпт");

              await studio.page.waitForCondition(
                `window.__E2E_INVOKES__.some((i) => i.cmd === "enhance_prompt") && (
                  !(document.body.textContent || "").includes("Агент улучшает промпт") ||
                  Boolean(document.querySelector('[role="alert"]'))
                )`,
                10000,
              );
              await waitForHostCondition(() => llama.requests.length >= 1, 5000, "Expected /v1/chat/completions request");

              const invokes = await studio.getInvokes();
              const enh = invokes.find((i) => i.cmd === "enhance_prompt");
              const reqObj = enh?.args?.request || enh?.args || {};
              const images = reqObj.images || [];
              assert.ok(
                Array.isArray(images) && images.some((img) => String(img).includes("ari_sheet.png") || String(img).startsWith("data:image/")),
                `Expected @Ари's image_path resolved into EnhancePromptRequest.images, got ${JSON.stringify(images)}`,
              );

              assert.ok(llama.requests.length >= 1, "Expected /v1/chat/completions request");
              const lastReq = llama.lastRequest().body;
              const userContentStr = JSON.stringify(lastReq.messages[lastReq.messages.length - 1]);
              assert.ok(
                userContentStr.includes("silver-haired cyber dancer") || userContentStr.includes("crimson cropped jacket"),
                "Expected @Ари description_en injected into LLM prompt",
              );
              assert.ok(
                extractImageUrlParts(lastReq).length >= 1,
                "Expected @Ари reference image sent as image_url part to VLM",
              );
            } finally {
              await studio.close();
            }
          },
          { llamaPort: llama.port },
        );
      } finally {
        await llama.close();
      }
    },
  });

  // E2E-T3-05: F3.3 + F3.4 + F4.1
  addTest({
    id: "E2E-T3-05",
    tier: 3,
    group: "FG-3",
    name: "Import custom .md skill in Settings UI + set always + txt2img plist 4-scene series",
    fn: async (ctx) => {
      const rh = await ctx.getRustHarness();
      const vite = await ctx.getViteServer();
      const llama = await startMockLlama({ mode: "smart", config: { plistCount: 4 } });

      try {
        await withWorkspace(
          async (ws) => {
            const skillMdPath = path.join(ws.fixturesDir, "noir_1940s.md");
            fs.writeFileSync(
              skillMdPath,
              "---\nname: Нуар 1940-х\nmode: auto\nkeywords: [нуар, детектив]\n---\nNOIR_1940S_SKILL: High-contrast venetian blind shadows, monochrome 1940s detective aesthetic.\n",
              "utf8",
            );

            const studio = await openStudioPage({
              viteUrl: vite.url,
              tauriMode: "rust",
              rustHarness: rh,
              workspacePath: ws.workspacePath,
              enterStudio: true,
              overrides: {
                // OS file dialog boundary when importing custom skill from SettingsView
                "plugin:dialog|open": () => skillMdPath,
              },
            });

            try {
              await waitForStudioSettled(studio);
              await studio.page.clickByText("button", "Настройки");
              await waitForPageText(
                studio.page,
                "Навыки",
                2500,
                "M3 F3.4 unimplemented: SettingsView lacks AI Skills management section",
              );

              // Import custom .md skill via Settings UI
              const clickedImport = await studio.page.eval(`(() => {
                const btns = Array.from(document.querySelectorAll("button"));
                const target = btns.find((b) => /импорт|добавить навык|загрузить/i.test(b.textContent || ""));
                if (target) { target.click(); return true; }
                return false;
              })()`);
              assert.ok(clickedImport, "Expected AI Skill import button in SettingsView");
              await waitForPageText(studio.page, "Нуар 1940-х", 4000, "Imported custom skill 'Нуар 1940-х' did not appear in SettingsView");

              // Set mode to always via UI
              await studio.page.eval(`(() => {
                const rows = Array.from(document.querySelectorAll("tr, div"));
                const row = rows.find((el) => (el.textContent || "").includes("Нуар 1940-х"));
                const sel = row?.querySelector("select");
                if (sel) { sel.value = "always"; sel.dispatchEvent(new Event("change", { bubbles: true })); }
              })()`);
              await waitForHostCondition(
                async () => {
                  const list = await rh.invoke("list_ai_skills", { workspace_path: ws.workspacePath });
                  return Array.isArray(list) && list.some((s) => (s.name || "").includes("Нуар 1940-х") && s.mode === "always");
                },
                5000,
                "Skill 'Нуар 1940-х' did not persist with mode 'always'",
              );

              // Switch to txt2img plist mode (4 scenes)
              await studio.page.clickByText("button", "Изображения");
              await waitForPageText(
                studio.page,
                "Список промптов",
                2500,
                "M4 F4.1 unimplemented: PromptSection lacks 'Список промптов' (plist) mode toggle",
              );
              await studio.page.clickByText("button", "Список промптов");
              await studio.page.fill(SEL.userPrompt, "детектив в плаще под дождём, 4 сцены");
              await studio.page.clickByText("button", "Улучшить промпт");

              await studio.page.waitForCondition(
                `window.__E2E_INVOKES__.some((i) => i.cmd === "enhance_prompt") && (
                  (document.body.textContent || "").includes("Кадр 4") ||
                  Boolean(document.querySelector('[role="alert"]'))
                )`,
                8000,
              );
              await waitForHostCondition(() => llama.requests.length >= 1, 5000, "Expected /v1/chat/completions call");

              assert.ok(llama.requests.length >= 1, "Expected /v1/chat/completions call");
              const sysPrompt = llama.lastRequest().body.messages[0].content;
              assert.ok(sysPrompt.includes("NOIR_1940S_SKILL"), "Custom always skill must be injected into system prompt");

              const bodyText = await studio.page.textContent();
              assert.ok(bodyText.includes("Кадр 1") && bodyText.includes("Кадр 4"), "Expected 4 plist scenes rendered in UI");
            } finally {
              await studio.close();
            }
          },
          { llamaPort: llama.port },
        );
      } finally {
        await llama.close();
      }
    },
  });

  // E2E-T3-06: F4.1 + F4.2 + UX-5
  addTest({
    id: "E2E-T3-06",
    tier: 3,
    group: "FG-4A",
    name: "plist 5-frame enhance + stop_llm VRAM hand-off + sequential queue cancelled after frame 2",
    fn: async (ctx) => {
      const rh = await ctx.getRustHarness();
      const vite = await ctx.getViteServer();
      const llama = await startMockLlama({ mode: "smart", config: { plistCount: 5 } });
      const comfy = await startMockComfy();

      try {
        await withWorkspace(
          async (ws) => {
            const studio = await openStudioPage({
              viteUrl: vite.url,
              tauriMode: "rust",
              rustHarness: rh,
              mockComfy: comfy,
              workspacePath: ws.workspacePath,
              enterStudio: true,
            });

            try {
              await waitForStudioSettled(studio);
              await waitForPageText(
                studio.page,
                "Список промптов",
                2500,
                "M4 F4.1 unimplemented: 'Список промптов' (plist) toggle missing in txt2img PromptSection",
              );
              await studio.page.clickByText("button", "Список промптов");
              await studio.page.fill(SEL.userPrompt, "детектив ищет улики в дождливом городе, 5 сцен");
              await studio.page.clickByText("button", "Улучшить промпт");

              await waitForPageText(studio.page, "Кадр 5", 8000);

              // Slow down generate_image on frame 3 so we can deterministically cancel after frame 2 completes
              let genCount = 0;
              studio.setOverride("generate_image", async (args) => {
                genCount += 1;
                const req = args.req || args;
                const graph = await rh.invoke("build_image_workflow", { req });
                assertComfyGraphValid(graph);
                await fetch(`${comfy.url}/prompt`, {
                  method: "POST",
                  headers: { "Content-Type": "application/json" },
                  body: JSON.stringify({ client_id: `plist_${genCount}`, prompt: graph }),
                });
                const jobId = `job_plist_${genCount}`;
                if (genCount <= 2) {
                  setTimeout(async () => {
                    const outFile = `XAXiX_plist_${genCount}.png`;
                    await studio.emitEvent("comfy-complete", {
                      job_id: jobId,
                      prompt_id: `p_${genCount}`,
                      output_filename: outFile,
                      output_path: path.join(ws.workspacePath, "outputs", "images", outFile),
                      asset_id: jobId,
                      images: [{ filename: outFile, subfolder: "", type: "output" }],
                    });
                  }, 40);
                } else {
                  setTimeout(async () => {
                    await studio.emitEvent("comfy-progress", {
                      job_id: jobId,
                      prompt_id: `p_${genCount}`,
                      node: "11",
                      step: 1,
                      total_steps: 9,
                      phase: "Генерация 1/9",
                      percent: 11,
                    });
                  }, 20);
                }
                return jobId;
              });

              await studio.clearInvokes();
              await studio.page.clickByText("button", "Отправить на генерацию");

              // Wait until frame 3 has started (frames 1 and 2 completed)
              await studio.page.waitForCondition(
                `window.__E2E_INVOKES__.filter((i) => i.cmd === "generate_image").length === 3`,
                10000,
              );

              // UX-5: stop_llm called before frame 1
              const invokesBeforeCancel = await studio.getInvokes();
              const stopIdx = invokesBeforeCancel.findIndex((i) => i.cmd === "stop_llm");
              const firstGenIdx = invokesBeforeCancel.findIndex((i) => i.cmd === "generate_image");
              assert.ok(stopIdx >= 0 && firstGenIdx > stopIdx, "UX-5 violation: stop_llm must precede generate_image");

              await studio.page.clickByText("button", "Остановить");
              await studio.page.waitForCondition(
                `window.__E2E_INVOKES__.some((i) => i.cmd === "interrupt_generation") && !(document.body.textContent || "").includes("Остановить")`,
                6000,
              );

              const invokesAfterCancel = await studio.getInvokes();
              assert.ok(
                invokesAfterCancel.some((i) => i.cmd === "interrupt_generation"),
                "Expected interrupt_generation invoke on plist cancel",
              );
              const totalQueued = invokesAfterCancel.filter((i) => i.cmd === "generate_image").length;
              assert.ok(totalQueued <= 3, `Cancelled plist queue must not submit frames 4-5 (queued ${totalQueued})`);
            } finally {
              await studio.close();
            }
          },
          { llamaPort: llama.port, comfyPort: comfy.port },
        );
      } finally {
        await comfy.close();
        await llama.close();
      }
    },
  });

  // E2E-T3-07: F4.3 + F4.4 + F4.5
  addTest({
    id: "E2E-T3-07",
    tier: 3,
    group: "FG-4B",
    name: "Save character @Ника from Character Sheet -> SceneCard @Ни autocomplete -> valid ref2va Director workflow",
    fn: async (ctx) => {
      const rh = await ctx.getRustHarness();
      const vite = await ctx.getViteServer();
      const comfy = await startMockComfy();

      try {
        await withWorkspace(
          async (ws) => {
            const studio = await openStudioPage({
              viteUrl: vite.url,
              tauriMode: "rust",
              rustHarness: rh,
              mockComfy: comfy,
              workspacePath: ws.workspacePath,
              enterStudio: true,
            });

            try {
              await waitForStudioSettled(studio);
              await studio.page.clickByText("button", "Создание карты персонажа");
              await studio.page.fill(SEL.userPrompt, "девушка-киборг Ника с бирюзовыми волосами");
              await studio.page.clickByText("button", "Отправить напрямую");

              await studio.page.waitForCondition(
                `(document.body.textContent || "").includes("Карта персонажа") && (document.body.textContent || "").includes("Кадры сессии:")`,
                10000,
              );

              // F4.4: Save Character (@Имя) button in Character Sheet / Preview
              await waitForPageText(
                studio.page,
                "Сохранить персонажа",
                2500,
                "M4 F4.4 unimplemented: 'Сохранить персонажа (@Имя)' button missing in GenerationResultPreview/CharacterSheetSection",
              );
              await studio.page.clickByText("button", "Сохранить персонажа");

              // Fill modal/popover character name & confirm
              await studio.page.fill('input[placeholder*="Имя"], input[placeholder*="Ника"], input[type="text"]', "Ника");
              await studio.page.clickByText("button", "Сохранить");
              await studio.page.waitForCondition(
                `window.__E2E_INVOKES__.some((i) => i.cmd === "save_character")`,
                5000,
              );
              await waitForHostCondition(
                async () => {
                  const list = await rh.invoke("list_characters", { workspace_path: ws.workspacePath });
                  return Array.isArray(list) && list.some((c) => c.name === "Ника");
                },
                5000,
                "Expected @Ника persisted in config/characters.json via list_characters",
              );

              const chars = await rh.invoke("list_characters", { workspace_path: ws.workspacePath });
              assert.ok(
                Array.isArray(chars) && chars.some((c) => c.name === "Ника"),
                "Expected @Ника persisted in config/characters.json via list_characters",
              );

              // Switch to DirectorWorkspace and test SceneCard @Ни autocomplete
              await studio.page.clickByText("button", "Режиссёр / Клипы");
              await studio.page.waitForText("Разбить идею на сцены (ИИ)", 6000);

              const sceneTextarea = 'textarea[placeholder*="Опишите, что происходит в этой сцене"]';
              await studio.page.fill(sceneTextarea, "@Ни");
              await waitForPageText(
                studio.page,
                "@Ника",
                2500,
                "M4 F4.5 unimplemented: SceneCard @Ника autocomplete dropdown did not appear",
              );
              await studio.page.clickByText("button, li, div", "@Ника");

              const savedProjects = await rh.invoke("list_director_projects", { workspace_path: ws.workspacePath });
              assert.ok(savedProjects.length >= 1, "Expected active Director project");
              const proj = await rh.invoke("get_director_project", {
                workspace_path: ws.workspacePath,
                project_id: savedProjects[0].id,
              });
              const scene = proj.scenes[0];
              assert.ok(
                scene.reference_assets.length >= 1 || scene.prompt_raw.includes("@Ника"),
                "Expected @Ника linked in DirectorScene",
              );

              // Build Director ref2va workflow via rust_harness
              const graph = await rh.invoke("build_director_workflow", {
                project: proj,
                scene: {
                  ...scene,
                  mode: "ref2va",
                  reference_assets: scene.reference_assets.length ? scene.reference_assets : [chars[0].image_path],
                },
              });
              assertComfyGraphValid(graph);
              const hasLoadImg = Object.values(graph).some((n) => n?.class_type === "LoadImage");
              assert.ok(hasLoadImg, "Expected LoadImage node for @Ника reference in Director workflow");
            } finally {
              await studio.close();
            }
          },
          { comfyPort: comfy.port },
        );
      } finally {
        await comfy.close();
      }
    },
  });

  // E2E-T3-08: F5.2 + F5.3 + F5.4
  addTest({
    id: "E2E-T3-08",
    tier: 3,
    group: "FG-5",
    name: "Director 24s WAV upload + SheetSage2 track analysis + pre-populated ScriptSplitterModal + music_analysis split",
    fn: async (ctx) => {
      const rh = await ctx.getRustHarness();
      const vite = await ctx.getViteServer();
      const llama = await startMockLlama({ mode: "smart" });

      try {
        await withWorkspace(
          async (ws) => {
            const wavPath = await ws.createWav("beat_24s.wav", { durationSec: 24.0 });
            // Place SheetSage2 safetensors marker in models/
            const ssPath = path.join(ws.workspacePath, "models", "sheetsage2_bf16.safetensors");
            fs.writeFileSync(ssPath, Buffer.alloc(1024, 1));

            const studio = await openStudioPage({
              viteUrl: vite.url,
              tauriMode: "rust",
              rustHarness: rh,
              workspacePath: ws.workspacePath,
              enterStudio: true,
              overrides: {
                "plugin:dialog|open": () => wavPath,
              },
            });

            try {
              await waitForStudioSettled(studio);
              await studio.page.clickByText("button", "Режиссёр / Клипы");
              await studio.page.waitForText("Разбить идею на сцены (ИИ)", 6000);

              // F5.3: Look for direct audio upload & Анализ трека button
              await waitForPageText(
                studio.page,
                "Анализ трека",
                2500,
                "M5 F5.3 unimplemented: DirectorProjectBar lacks 'Анализ трека' SheetSage2 control",
              );

              // Invoke analyze_director_audio through UI or click
              await studio.page.clickByText("button", "Анализ трека");
              await studio.page.waitForCondition(
                `Boolean(document.body && (document.body.textContent || "").toUpperCase().includes("BPM"))`,
                8000,
              );

              await studio.page.clickByText("button", "Разбить идею на сцены (ИИ)");
              await studio.page.waitForText("Разбить идею на сцены (ИИ-сценарист)", 5000);

              const durVal = await studio.page.eval(`document.querySelector('input[type="number"]')?.value`);
              assert.equal(Number(durVal), 24, "Expected ScriptSplitterModal music duration pre-populated to 24s");

              await studio.page.fill('textarea[placeholder*="Девушка-хакер"]', "Неоновая прогулка под синти-поп");
              await studio.page.clickByText("button", "Сгенерировать раскадровку");

              await studio.page.waitForCondition(
                `window.__E2E_INVOKES__.some((i) => i.cmd === "director_split_script")`,
                8000,
              );
              const splitInvoke = (await studio.getInvokes()).find((i) => i.cmd === "director_split_script");
              assert.ok(
                splitInvoke?.args?.music_analysis || splitInvoke?.args?.musicAnalysis,
                "Expected music_analysis passed to director_split_script",
              );
            } finally {
              await studio.close();
            }
          },
          { llamaPort: llama.port },
        );
      } finally {
        await llama.close();
      }
    },
  });

  // E2E-T3-09: F5.4 + F4.5
  addTest({
    id: "E2E-T3-09",
    tier: 3,
    group: "FG-5",
    name: "Music-synced ScriptSplitterModal with @Ника resolves character reference on Director workflow build",
    fn: async (ctx) => {
      const rh = await ctx.getRustHarness();
      const llama = await startMockLlama({
        handler: async (record) => {
          const sys = JSON.stringify(record.body.messages);
          assert.ok(sys.includes("128") || sys.includes("chorus"), "Expected BPM/sections in director_split_script LLM prompt");
          return {
            content: JSON.stringify([
              {
                title: "Куплет — @Ника на крыше",
                continuity_mode: "shot",
                duration_sec: 8,
                mode: "ref2va",
                prompt_en: "@Ника stands on a rain-soaked neon rooftop looking at the city skyline, wind blowing hair",
                prompt_ru: "@Ника стоит на мокрой неоновой крыше под дождём",
              },
              {
                title: "Припев — @Ника в движении",
                continuity_mode: "context",
                duration_sec: 10,
                mode: "ref2va",
                prompt_en: "Dynamic tracking shot of @Ника dancing under glowing signs, energetic choreography",
                prompt_ru: "@Ника танцует под светящимися вывесками в динамике",
              },
            ]),
          };
        },
      });

      try {
        await withWorkspace(
          async (ws) => {
            const nikaImg = path.join(ws.workspacePath, "outputs", "images", "nika_sheet.png");
            await ws.createPng("nika_tmp.png");
            fs.copyFileSync(path.join(ws.fixturesDir, "nika_tmp.png"), nikaImg);

            // Requires M4 characters + M5 music_analysis split
            await rh.invoke("save_character", {
              workspace_path: ws.workspacePath,
              character: {
                id: "char_nika",
                name: "Ника",
                description_en: "turquoise-haired cyber vocalist in black leather trenchcoat",
                description_ru: "кибер-вокалистка с бирюзовыми волосами в чёрном плаще",
                image_path: nikaImg,
                style: "photorealism",
                created_at: new Date().toISOString(),
              },
            });

            const musicAnalysis = {
              bpm: 128.0,
              duration_sec: 18,
              beats: [0.0, 0.47, 0.94, 1.41],
              sections: [
                { label: "verse", start_sec: 0.0, end_sec: 8.0, energy: 0.5, has_vocals: true },
                { label: "chorus", start_sec: 8.0, end_sec: 18.0, energy: 0.95, has_vocals: true },
              ],
            };

            const health = await rh.health();
            assert.equal(
              health.capabilities.has_music_analysis_split,
              true,
              "M5 F5.4 unimplemented: split_director_script does not accept music_analysis parameter yet",
            );

            const scenes = await rh.invoke("director_split_script", {
              workspace_path: ws.workspacePath,
              idea: "@Ника выступает в ночном городе",
              scene_count: 2,
              style: "Киберпанк клип",
              music_duration_sec: 18,
              music_analysis: musicAnalysis,
            });
            assert.ok(Array.isArray(scenes) && scenes.length === 2, "Expected 2 music-synced scenes");

            const proj = await rh.invoke("create_director_project", {
              workspace_path: ws.workspacePath,
              title: "Ника Клип",
              aspect_ratio: "16:9",
            });
            const graph = await rh.invoke("build_director_workflow", {
              project: proj,
              scene: {
                id: "sc_1",
                order: 1,
                title: scenes[0].title,
                duration_sec: scenes[0].duration_sec,
                continuity_mode: scenes[0].continuity_mode,
                mode: "ref2va",
                prompt_raw: "@Ника на крыше",
                prompt_en: scenes[0].prompt_en,
                prompt_ru: scenes[0].prompt_ru,
                reference_assets: [nikaImg],
                loras: [],
                takes: [],
                active_take_id: null,
              },
            });
            assertComfyGraphValid(graph);
          },
          { llamaPort: llama.port },
        );
      } finally {
        await llama.close();
      }
    },
  });

  // E2E-T3-10: F1.3 + F2.2 + UX-3
  addTest({
    id: "E2E-T3-10",
    tier: 3,
    group: "FG-1A",
    name: "Corrupt mmproj startup failure -> Russian explain_failure banner & idle reset -> Direct generation recovery",
    fn: async (ctx) => {
      const rh = await ctx.getRustHarness();
      const vite = await ctx.getViteServer();
      const comfy = await startMockComfy();

      try {
        await withWorkspace(
          async (ws) => {
            // Create corrupt 0-byte mmproj file
            const mmprojPath = path.join(ws.workspacePath, "models", "llm", "mmproj-F16.gguf");
            fs.writeFileSync(mmprojPath, Buffer.alloc(0));

            // F1.3: Verify real Rust explain_failure handles corrupt mmproj/GGUF stderr
            const explainedMsg = await rh.invoke("explain_llama_failure", {
              stderr_lines: [
                `clip_model_load: failed to load model from '${mmprojPath}': invalid magic`,
                "llama_model_load: failed to load model",
              ],
              exit_code: 1,
              port: 8189,
            });
            assert.ok(
              (explainedMsg.includes("mmproj") && explainedMsg.includes("проектор")) ||
                (explainedMsg.includes("GGUF") && explainedMsg.includes("повреждён")),
              `Expected Russian mmproj/GGUF corruption explanation, got: ${explainedMsg}`,
            );

            // Open Studio with ensure_llm_ready invoking real explain_llama_failure
            const studio = await openStudioPage({
              viteUrl: vite.url,
              tauriMode: "rust",
              rustHarness: rh,
              mockComfy: comfy,
              workspacePath: ws.workspacePath,
              enterStudio: true,
              overrides: {
                ensure_llm_ready: async () => {
                  throw explainedMsg;
                },
              },
            });

            try {
              await studio.page.waitForCondition(
                `Array.isArray(window.__E2E_INVOKES__) && window.__E2E_INVOKES__.some((i) => i.cmd === "get_system_specs") && window.__E2E_INVOKES__.some((i) => i.cmd === "get_loras_registry")`,
                8000,
              );
              await studio.page.fill(SEL.userPrompt, "портрет в неоновом свете");
              await studio.page.clickByText("button", "Улучшить промпт");

              // F1.3: Verify UI error banner & llamaStatus reset to idle
              await studio.page.waitForSelector('[role="alert"]', 6000);
              const alertText = await studio.page.textContent('[role="alert"]');
              assert.ok(
                (alertText.includes("mmproj") && alertText.includes("проектор")) || alertText.includes("повреждён"),
                `Expected Russian diagnostic in UI banner, got: ${alertText}`,
              );
              const headerText = await studio.page.textContent("header");
              assert.ok(headerText.includes("llama.cpp: idle"), `Expected llama.cpp: idle in Header, got: ${headerText}`);

              // UX-3: Recover immediately via "Отправить напрямую" bypassing LLM
              await studio.page.clickByText("button", "Отправить напрямую");
              await studio.page.waitForCondition(
                `(document.body.textContent || "").includes("Кадры сессии:")`,
                8000,
              );
              assert.equal(comfy.submittedPrompts.length, 1, "Expected direct generation to submit to ComfyUI despite llama failure");

              // F2.2: Verify components manifest tracks mmproj and marks 0-byte mmproj as not installed
              const components = await rh.invoke("get_components_status", { workspace_path: ws.workspacePath });
              const mmprojEntry = components.find(
                (c) => String(c.id).toLowerCase().includes("mmproj") || String(c.name).toLowerCase().includes("mmproj"),
              );
              assert.ok(
                mmprojEntry,
                "M2 F2.1/F2.2 unimplemented: get_components_status does not track Gemma 4 E4B mmproj projector yet",
              );
              assert.equal(mmprojEntry.installed, false, "0-byte corrupt mmproj must report installed: false");
            } finally {
              await studio.close();
            }
          },
          { comfyPort: comfy.port },
        );
      } finally {
        await comfy.close();
      }
    },
  });

  // E2E-T3-11: F3.1 + F3.3 + F1.4
  addTest({
    id: "E2E-T3-11",
    tier: 3,
    group: "FG-3",
    name: "Custom auto skill keyword match ('кружево') + pre-LLM exclusion of undressing LoRAs",
    fn: async (ctx) => {
      const rh = await ctx.getRustHarness();
      const llama = await startMockLlama({ mode: "smart" });

      try {
        await withWorkspace(
          async (ws) => {
            await ws.installDummyLora("transparent_clothes_test.safetensors");
            await ws.installDummyLora("lingerie_glamour_test.safetensors");

            const skillPath = path.join(ws.fixturesDir, "lace_auto.md");
            fs.writeFileSync(
              skillPath,
              "---\nname: Lace Glamour\nmode: auto\nkeywords: [кружево, кружевном]\ntabs: [txt2img]\n---\nLACE_AUTO_SKILL_MARKER: Emphasize intricate opaque lace fabric weave.\n",
              "utf8",
            );

            // Requires M3 import_ai_skill
            const imported = await rh.invoke("import_ai_skill", {
              workspace_path: ws.workspacePath,
              source_path: skillPath,
            });
            await rh.invoke("set_ai_skill_mode", {
              workspace_path: ws.workspacePath,
              skill_id: imported.id,
              mode: "auto",
            });

            const res = await rh.invoke("enhance_prompt", {
              prompt: "девушка в кружевном белье позирует у окна",
              category: "image",
              tab: "txt2img",
              lora_mode: "auto",
              workspace_path: ws.workspacePath,
            });

            assert.ok(llama.requests.length >= 1, "Expected /v1/chat/completions call");
            const sysPrompt = llama.lastRequest().body.messages[0].content;

            assert.ok(sysPrompt.includes("LACE_AUTO_SKILL_MARKER"), "Custom auto skill must inject when keyword matches");
            assert.ok(
              Array.isArray(res.active_skills) && res.active_skills.includes(imported.id),
              "Expected custom auto skill ID in active_skills",
            );
            // F1.4: undressing LoRA excluded while lingerie style LoRA remains
            assert.ok(!sysPrompt.includes("transparent_clothes_test.safetensors"), "Undressing LoRA must be excluded pre-LLM");
            assert.ok(sysPrompt.includes("lingerie_glamour_test.safetensors"), "Non-undressing lingerie LoRA should remain eligible");
          },
          {
            llamaPort: llama.port,
            extraLoras: [
              {
                id: "test_transparent_clothes",
                name: "Transparent Clothes Undress",
                category: "image",
                group: "nsfw",
                base_model: "Krea 2",
                filename: "transparent_clothes_test.safetensors",
                size_mb: 80.0,
                always_on: false,
                nsfw: true,
                default_weight: 0.8,
                recommended_range: [0.4, 1.0],
                trigger_words: ["transparent"],
                tags: ["undress", "nsfw"],
                description: "Undressing LoRA",
                download_url: "",
                model_url: "",
              },
              {
                id: "test_lingerie_glamour",
                name: "Lingerie Glamour",
                category: "image",
                group: "style",
                base_model: "Krea 2",
                filename: "lingerie_glamour_test.safetensors",
                size_mb: 45.0,
                always_on: false,
                nsfw: false,
                default_weight: 0.8,
                recommended_range: [0.4, 1.0],
                trigger_words: ["lace_glamour"],
                tags: ["lingerie", "fashion"],
                description: "Concealed lingerie fashion style",
                download_url: "",
                model_url: "",
              },
            ],
          },
        );
      } finally {
        await llama.close();
      }
    },
  });

  // E2E-T3-12: F2.3 + F2.4 + UX-2
  addTest({
    id: "E2E-T3-12",
    tier: 3,
    group: "FG-2",
    name: "txt2img -> Send to Edit (MaskCanvas) -> VLM enhance -> Generate -> Send to Video I2V -> VLM enhance",
    fn: async (ctx) => {
      const rh = await ctx.getRustHarness();
      const vite = await ctx.getViteServer();
      const llama = await startMockLlama({ mode: "smart" });
      const comfy = await startMockComfy();

      try {
        await withWorkspace(
          async (ws) => {
            const studio = await openStudioPage({
              viteUrl: vite.url,
              tauriMode: "rust",
              rustHarness: rh,
              mockComfy: comfy,
              workspacePath: ws.workspacePath,
              enterStudio: true,
            });

            try {
              await waitForStudioSettled(studio);
              // 1. txt2img direct generation
              await studio.page.fill(SEL.userPrompt, "девушка в синем платье в студии");
              await studio.page.clickByText("button", "Отправить напрямую");
              await studio.page.waitForCondition(
                `(document.body.textContent || "").includes("Кадры сессии:")`,
                8000,
              );

              // 2. Send to Edit
              await studio.page.clickByText("button", "Отправить в Редактирование");
              await waitForPageText(studio.page, "Сила изменений (Denoise):", 5000);
              await studio.page.waitForSelector('img[alt="Исходное изображение для редактирования"]', 5000);

              const editImgSrc = await studio.page.eval(
                `document.querySelector('img[alt="Исходное изображение для редактирования"]')?.getAttribute("src") || ""`,
              );
              assert.ok(!editImgSrc.startsWith("blob:"), `Expected non-blob src in MaskCanvas, got ${editImgSrc}`);

              // Paint mask stroke > 50 pixels
              await paintMaskStrokeOnCanvas(studio.page, "canvas");

              // 3. Multimodal enhance_prompt on edit tab
              await studio.clearInvokes();
              await studio.page.fill(SEL.userPrompt, "замени синее платье на алое шёлковое");
              await studio.page.clickByText("button", "Улучшить промпт");
              await studio.page.waitForCondition(
                `window.__E2E_INVOKES__.some((i) => i.cmd === "enhance_prompt") && (
                  !(document.body.textContent || "").includes("Агент улучшает промпт") ||
                  Boolean(document.querySelector('[role="alert"]'))
                )`,
                8000,
              );
              await waitForHostCondition(() => llama.requests.length >= 1, 5000, "Expected edit VLM request");

              const editEnhInvoke = (await studio.getInvokes()).find((i) => i.cmd === "enhance_prompt");
              const editImages = editEnhInvoke?.args?.request?.images || editEnhInvoke?.args?.images;
              assert.ok(
                Array.isArray(editImages) && editImages.length >= 1,
                `M2 F2.4 unimplemented: edit enhance_prompt did not pass baseImage in images (got ${JSON.stringify(editImages)})`,
              );
              assert.ok(extractImageUrlParts(llama.lastRequest().body).length >= 1, "Expected image_url in edit VLM request");

              // 4. Generate edited image & Send to Video (I2V)
              await studio.page.clickByText("button", "Отправить на генерацию");
              await studio.page.waitForCondition(
                `window.__E2E_INVOKES__.some((i) => i.cmd === "generate_image")`,
                8000,
              );
              await waitForHostCondition(() => comfy.submittedPrompts.length >= 2, 8000, "Expected edited image ComfyUI submission");
              await studio.page.waitForCondition(
                `!(document.body.textContent || "").includes("Остановить") && (document.body.textContent || "").includes("Отправить в Видео (I2V)")`,
                8000,
              );

              await studio.page.clickByText("button", "Отправить в Видео (I2V)");
              await waitForPageText(studio.page, "Стартовый кадр для анимации", 5000);

              await studio.clearInvokes();
              await studio.page.fill(SEL.userPrompt, "девушка плавно поворачивается к камере");
              await studio.page.clickByText("button", "Улучшить промпт");
              await studio.page.waitForCondition(
                `window.__E2E_INVOKES__.some((i) => i.cmd === "enhance_prompt") && (
                  !(document.body.textContent || "").includes("Агент улучшает промпт") ||
                  Boolean(document.querySelector('[role="alert"]'))
                )`,
                8000,
              );
              await waitForHostCondition(() => llama.requests.length >= 2, 5000, "Expected I2V VLM request");

              const i2vEnhInvoke = (await studio.getInvokes()).find((i) => i.cmd === "enhance_prompt");
              const i2vImages = i2vEnhInvoke?.args?.request?.images || i2vEnhInvoke?.args?.images;
              assert.ok(
                Array.isArray(i2vImages) && i2vImages.length >= 1,
                `M2 F2.4 unimplemented: img2vid enhance_prompt did not pass propagated frame in images (got ${JSON.stringify(i2vImages)})`,
              );
              assert.ok(!String(i2vImages[0]).startsWith("blob:"), "Propagated img2vid frame must not be blob:");
            } finally {
              await studio.close();
            }
          },
          { llamaPort: llama.port, comfyPort: comfy.port },
        );
      } finally {
        await comfy.close();
        await llama.close();
      }
    },
  });
}
