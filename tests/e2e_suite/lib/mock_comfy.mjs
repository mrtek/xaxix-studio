import http from "node:http";
import crypto from "node:crypto";
import zlib from "node:zlib";
import assert from "node:assert/strict";

function crc32(buf) {
  let c = 0xffffffff;
  for (let i = 0; i < buf.length; i++) {
    c ^= buf[i];
    for (let k = 0; k < 8; k++) {
      c = (c >>> 1) ^ (0xedb88320 & -(c & 1));
    }
  }
  return (c ^ 0xffffffff) >>> 0;
}

function pngChunk(type, data) {
  const len = Buffer.alloc(4);
  len.writeUInt32BE(data.length, 0);
  const typeBuf = Buffer.from(type, "ascii");
  const crcBuf = Buffer.alloc(4);
  crcBuf.writeUInt32BE(crc32(Buffer.concat([typeBuf, data])), 0);
  return Buffer.concat([len, typeBuf, data, crcBuf]);
}

export function buildTinyPngBuffer(width = 64, height = 64, rgb = [255, 163, 26]) {
  const sig = Buffer.from([137, 80, 78, 71, 13, 10, 26, 10]);
  const ihdr = Buffer.alloc(13);
  ihdr.writeUInt32BE(width, 0);
  ihdr.writeUInt32BE(height, 4);
  ihdr[8] = 8; // bit depth
  ihdr[9] = 2; // RGB
  ihdr[10] = 0;
  ihdr[11] = 0;
  ihdr[12] = 0;

  const stride = 1 + width * 3;
  const raw = Buffer.alloc(stride * height);
  for (let y = 0; y < height; y++) {
    const rowOff = y * stride;
    raw[rowOff] = 0;
    for (let x = 0; x < width; x++) {
      const px = rowOff + 1 + x * 3;
      raw[px] = rgb[0];
      raw[px + 1] = rgb[1];
      raw[px + 2] = rgb[2];
    }
  }
  const idat = zlib.deflateSync(raw);
  return Buffer.concat([
    sig,
    pngChunk("IHDR", ihdr),
    pngChunk("IDAT", idat),
    pngChunk("IEND", Buffer.alloc(0)),
  ]);
}

function encodeWsTextFrame(text) {
  const payload = Buffer.from(text, "utf8");
  const len = payload.length;
  let header;
  if (len < 126) {
    header = Buffer.from([0x81, len]);
  } else if (len < 65536) {
    header = Buffer.alloc(4);
    header[0] = 0x81;
    header[1] = 126;
    header.writeUInt16BE(len, 2);
  } else {
    header = Buffer.alloc(10);
    header[0] = 0x81;
    header[1] = 127;
    header.writeBigUInt64BE(BigInt(len), 2);
  }
  return Buffer.concat([header, payload]);
}

function parseMultipartSingleFile(rawBuf, contentType) {
  const m = /boundary=(?:"([^"]+)"|([^;\s]+))/i.exec(contentType || "");
  if (!m) return { filename: "upload.bin", data: rawBuf };
  const boundary = m[1] || m[2];
  const rawStr = rawBuf.toString("latin1");
  const parts = rawStr.split(`--${boundary}`);
  for (const part of parts) {
    const headerEnd = part.indexOf("\r\n\r\n");
    if (headerEnd === -1) continue;
    const headersText = part.slice(0, headerEnd);
    const fnMatch = /name="image"[^]*?filename="([^"]+)"/i.exec(headersText) ||
      /filename="([^"]+)"/i.exec(headersText);
    if (!fnMatch) continue;
    let bodyLatin1 = part.slice(headerEnd + 4);
    if (bodyLatin1.endsWith("\r\n")) {
      bodyLatin1 = bodyLatin1.slice(0, -2);
    }
    return {
      filename: fnMatch[1],
      data: Buffer.from(bodyLatin1, "latin1"),
    };
  }
  return { filename: "upload.bin", data: rawBuf };
}

export function assertComfyGraphValid(graph) {
  assert.ok(graph && typeof graph === "object" && !Array.isArray(graph), "Comfy graph must be a plain object");
  const nodeIds = Object.keys(graph);
  assert.ok(nodeIds.length > 0, "Comfy graph must have at least one node");

  for (const nodeId of nodeIds) {
    const node = graph[nodeId];
    assert.ok(node && typeof node === "object" && !Array.isArray(node), `Node '${nodeId}' must be an object`);
    assert.equal(typeof node.class_type, "string", `Node '${nodeId}' missing string class_type`);
    assert.ok(node.class_type.trim().length > 0, `Node '${nodeId}' has empty class_type`);
    assert.ok(
      node.inputs && typeof node.inputs === "object" && !Array.isArray(node.inputs),
      `Node '${nodeId}' (${node.class_type}) missing inputs object`,
    );

    for (const [inputKey, inputVal] of Object.entries(node.inputs)) {
      if (Array.isArray(inputVal) && inputVal.length === 2 && typeof inputVal[0] === "string") {
        const targetId = inputVal[0];
        const slot = inputVal[1];
        assert.ok(
          Object.prototype.hasOwnProperty.call(graph, targetId),
          `Dangling link in node '${nodeId}' (${node.class_type}).inputs.${inputKey}: references missing node '${targetId}'`,
        );
        assert.ok(
          typeof slot === "number" && Number.isInteger(slot) && slot >= 0,
          `Invalid link slot in node '${nodeId}'.inputs.${inputKey}: ${JSON.stringify(inputVal)}`,
        );
      }

      if (node.class_type === "Power Lora Loader (rgthree)" && inputKey.startsWith("lora_")) {
        assert.ok(inputVal && typeof inputVal === "object", `Power Lora slot ${inputKey} must be object`);
        assert.equal(typeof inputVal.on, "boolean", `Power Lora slot ${inputKey}.on must be boolean`);
        assert.equal(typeof inputVal.lora, "string", `Power Lora slot ${inputKey}.lora must be string`);
        assert.equal(typeof inputVal.strength, "number", `Power Lora slot ${inputKey}.strength must be number`);
      }
    }
  }
}

export async function startMockComfy(options = {}) {
  const submittedPrompts = [];
  const uploadedImages = [];
  const queueClears = [];
  const freeCalls = [];
  const historyById = new Map();
  const wsClients = new Map(); // socket -> { clientId }
  let interruptCount = 0;
  let sequence = 0;
  let mode = options.mode || "normal"; // 'normal' | 'http_error' | 'ws_error'
  let nextPromptError = null;
  const tinyPng = buildTinyPngBuffer(64, 64);

  function broadcastWs(clientId, obj) {
    const frame = encodeWsTextFrame(JSON.stringify(obj));
    for (const [socket, meta] of wsClients.entries()) {
      if (!clientId || !meta.clientId || meta.clientId === clientId) {
        try {
          socket.write(frame);
        } catch {
          // ignore closed socket
        }
      }
    }
  }

  const server = http.createServer(async (req, res) => {
    const parsedUrl = new URL(req.url || "/", "http://127.0.0.1");
    const urlPath = parsedUrl.pathname;

    if (req.method === "GET" && urlPath === "/system_stats") {
      res.writeHead(200, { "Content-Type": "application/json" });
      res.end(
        JSON.stringify({
          system: { os: "nt", comfyui_version: "0.3.0-mock", python_version: "3.11.9" },
          devices: [
            {
              name: "cuda:0 NVIDIA GeForce RTX 5060 Ti : cudaMallocAsync",
              type: "cuda",
              index: 0,
              vram_total: 16827514880,
              vram_free: 15100000000,
            },
          ],
        }),
      );
      return;
    }

    if (req.method === "POST" && urlPath === "/prompt") {
      const chunks = [];
      for await (const c of req) chunks.push(c);
      const raw = Buffer.concat(chunks).toString("utf8");
      let payload = {};
      try {
        payload = JSON.parse(raw);
      } catch {
        res.writeHead(400, { "Content-Type": "application/json" });
        res.end(JSON.stringify({ error: "Invalid JSON" }));
        return;
      }

      if (nextPromptError || mode === "http_error") {
        const errInfo = nextPromptError || { status: 400, message: "Simulated ComfyUI node error" };
        nextPromptError = null;
        res.writeHead(errInfo.status || 400, { "Content-Type": "application/json" });
        res.end(JSON.stringify({ error: errInfo.message || "Simulated ComfyUI error" }));
        return;
      }

      const promptId = crypto.randomUUID();
      const clientId = payload.client_id || "";
      const graph = payload.prompt || {};
      sequence += 1;

      submittedPrompts.push({
        timestamp: Date.now(),
        prompt_id: promptId,
        client_id: clientId,
        prompt: graph,
      });

      const isVideo = Object.values(graph).some(
        (n) => n && typeof n === "object" && n.class_type === "VHS_VideoCombine",
      );
      const outFilename = isVideo
        ? `XAXiX_Video_mock_${sequence}.mp4`
        : `XAXiX_Image_mock_${sequence}.png`;

      const outputs = isVideo
        ? {
            "50": {
              gifs: [{ filename: outFilename, subfolder: "", type: "output", format: "video/h264-mp4" }],
            },
          }
        : {
            "13": {
              images: [{ filename: outFilename, subfolder: "", type: "output" }],
            },
          };

      historyById.set(promptId, {
        prompt: [sequence, promptId, graph, { client_id: clientId }, []],
        outputs,
        status: {
          status_str: mode === "ws_error" ? "error" : "success",
          completed: mode !== "ws_error",
          messages: [],
        },
      });

      // Schedule WS lifecycle notifications
      setTimeout(() => {
        if (mode === "ws_error") {
          broadcastWs(clientId, {
            type: "execution_error",
            data: { prompt_id: promptId, exception_message: "Simulated WS execution error" },
          });
          return;
        }
        broadcastWs(clientId, {
          type: "progress",
          data: { prompt_id: promptId, node: "11", value: 1, max: 2 },
        });
        setTimeout(() => {
          broadcastWs(clientId, {
            type: "progress",
            data: { prompt_id: promptId, node: "11", value: 2, max: 2 },
          });
          broadcastWs(clientId, {
            type: "executing",
            data: { prompt_id: promptId, node: null },
          });
        }, 15);
      }, 15);

      res.writeHead(200, { "Content-Type": "application/json" });
      res.end(JSON.stringify({ prompt_id: promptId, number: sequence, node_errors: {} }));
      return;
    }

    if (req.method === "POST" && urlPath === "/upload/image") {
      const chunks = [];
      for await (const c of req) chunks.push(c);
      const buf = Buffer.concat(chunks);
      const parsed = parseMultipartSingleFile(buf, req.headers["content-type"]);
      uploadedImages.push({
        timestamp: Date.now(),
        filename: parsed.filename,
        size: parsed.data.length,
        data: parsed.data,
      });
      res.writeHead(200, { "Content-Type": "application/json" });
      res.end(JSON.stringify({ name: parsed.filename, subfolder: "", type: "input" }));
      return;
    }

    if (req.method === "POST" && urlPath === "/interrupt") {
      interruptCount += 1;
      res.writeHead(200, { "Content-Type": "application/json" });
      res.end(JSON.stringify({ ok: true }));
      return;
    }

    if (req.method === "POST" && urlPath === "/queue") {
      const chunks = [];
      for await (const c of req) chunks.push(c);
      queueClears.push(Buffer.concat(chunks).toString("utf8"));
      res.writeHead(200, { "Content-Type": "application/json" });
      res.end(JSON.stringify({ ok: true }));
      return;
    }

    if (req.method === "POST" && urlPath === "/free") {
      const chunks = [];
      for await (const c of req) chunks.push(c);
      freeCalls.push(Buffer.concat(chunks).toString("utf8"));
      res.writeHead(200, { "Content-Type": "application/json" });
      res.end(JSON.stringify({ ok: true }));
      return;
    }

    if (req.method === "GET" && urlPath.startsWith("/history/")) {
      const pid = decodeURIComponent(urlPath.slice("/history/".length));
      const item = historyById.get(pid);
      res.writeHead(200, { "Content-Type": "application/json" });
      res.end(JSON.stringify(item ? { [pid]: item } : {}));
      return;
    }

    if (req.method === "GET" && urlPath === "/view") {
      const fname = parsedUrl.searchParams.get("filename") || "out.png";
      if (fname.endsWith(".mp4")) {
        // Minimal valid ftyp+moov placeholder bytes for HTTP /view download check
        const mp4Stub = Buffer.from("00000018667479706d703432000000006d70343269736f6d", "hex");
        res.writeHead(200, { "Content-Type": "video/mp4", "Content-Length": mp4Stub.length });
        res.end(mp4Stub);
      } else {
        res.writeHead(200, { "Content-Type": "image/png", "Content-Length": tinyPng.length });
        res.end(tinyPng);
      }
      return;
    }

    res.writeHead(404, { "Content-Type": "application/json" });
    res.end(JSON.stringify({ error: `Not found: ${req.method} ${urlPath}` }));
  });

  server.on("upgrade", (req, socket) => {
    const key = req.headers["sec-websocket-key"];
    if (!key) {
      socket.destroy();
      return;
    }
    const accept = crypto
      .createHash("sha1")
      .update(`${key}258EAFA5-E914-47DA-95CA-C5AB0DC85B11`)
      .digest("base64");

    socket.write(
      [
        "HTTP/1.1 101 Switching Protocols",
        "Upgrade: websocket",
        "Connection: Upgrade",
        `Sec-WebSocket-Accept: ${accept}`,
        "",
        "",
      ].join("\r\n"),
    );

    const parsedUrl = new URL(req.url || "/ws", "http://127.0.0.1");
    const clientId = parsedUrl.searchParams.get("clientId") || "";
    wsClients.set(socket, { clientId });

    socket.on("data", (buf) => {
      // Handle close (0x8) or ping (0x9) frames gracefully
      if (buf.length > 0) {
        const opcode = buf[0] & 0x0f;
        if (opcode === 0x08) {
          socket.end();
        } else if (opcode === 0x09) {
          const pong = Buffer.from(buf);
          pong[0] = (pong[0] & 0xf0) | 0x0a;
          socket.write(pong);
        }
      }
    });

    socket.on("close", () => wsClients.delete(socket));
    socket.on("error", () => wsClients.delete(socket));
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
    wsUrl: `ws://127.0.0.1:${port}/ws`,
    submittedPrompts,
    uploadedImages,
    queueClears,
    freeCalls,
    get interruptCount() {
      return interruptCount;
    },
    setMode(nextMode) {
      mode = nextMode;
    },
    queueNextPromptError(errSpec) {
      nextPromptError = errSpec;
    },
    emitProgress(clientId, data) {
      broadcastWs(clientId, { type: "progress", data });
    },
    reset() {
      submittedPrompts.length = 0;
      uploadedImages.length = 0;
      queueClears.length = 0;
      freeCalls.length = 0;
      historyById.clear();
      interruptCount = 0;
      mode = "normal";
      nextPromptError = null;
    },
    async close() {
      for (const socket of wsClients.keys()) {
        try {
          socket.destroy();
        } catch {
          // ignore
        }
      }
      wsClients.clear();
      server.closeAllConnections?.();
      await new Promise((resolve) => server.close(() => resolve()));
    },
  };
}
