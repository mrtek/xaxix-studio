import http from "node:http";
import fs from "node:fs";
import fsp from "node:fs/promises";
import path from "node:path";

const MIME_BY_EXT = {
  ".png": "image/png",
  ".jpg": "image/jpeg",
  ".jpeg": "image/jpeg",
  ".webp": "image/webp",
  ".mp4": "video/mp4",
  ".webm": "video/webm",
  ".wav": "audio/wav",
  ".mp3": "audio/mpeg",
  ".json": "application/json",
};

export function buildTauriInitScript({ bridgeUrl, appVersion = "0.0.21-alpha", workspacePath, localStorageInit = {} }) {
  return `(() => {
    const BRIDGE_URL = ${JSON.stringify(bridgeUrl)};
    const APP_VERSION = ${JSON.stringify(appVersion)};
    const INIT_WORKSPACE = ${JSON.stringify(workspacePath || null)};
    const INIT_LS = ${JSON.stringify(localStorageInit)};

    try {
      if (INIT_WORKSPACE) {
        localStorage.setItem("xaxix_workspace_path", INIT_WORKSPACE);
      }
      for (const [k, v] of Object.entries(INIT_LS)) {
        if (v === null || v === undefined) localStorage.removeItem(k);
        else localStorage.setItem(k, typeof v === "string" ? v : JSON.stringify(v));
      }
    } catch {}

    let nextCallbackId = 1;
    const callbacks = new Map();
    const listenersByEvent = new Map();
    window.__E2E_INVOKES__ = [];
    window.__E2E_COMMAND_OVERRIDES__ = {};
    window.__E2E_DIALOG_NEXT__ = INIT_WORKSPACE;

    window.__E2E_EMIT_EVENT__ = function(eventName, payload) {
      const eventMap = listenersByEvent.get(eventName);
      if (!eventMap) return 0;
      let count = 0;
      for (const [eventId, handlerId] of eventMap.entries()) {
        const cb = callbacks.get(handlerId);
        if (typeof cb === "function") {
          try {
            cb({ event: eventName, id: eventId, payload });
            count += 1;
          } catch (err) {
            console.error("[E2E tauri_shim] listener error:", err);
          }
        }
      }
      return count;
    };

    window.__TAURI_EVENT_PLUGIN_INTERNALS__ = {
      unregisterListener(eventName, eventId) {
        const eventMap = listenersByEvent.get(eventName);
        if (eventMap) {
          const handlerId = eventMap.get(eventId);
          eventMap.delete(eventId);
          if (handlerId !== undefined) callbacks.delete(handlerId);
        }
      },
    };

    window.__TAURI_INTERNALS__ = {
      metadata: {
        currentWindow: { label: "main" },
        currentWebview: { label: "main", windowLabel: "main" },
      },
      convertFileSrc(filePath, _protocol = "asset") {
        if (!filePath) return "";
        if (filePath.startsWith("data:") || filePath.startsWith("http://") || filePath.startsWith("https://")) {
          return filePath;
        }
        return BRIDGE_URL + "/asset?path=" + encodeURIComponent(filePath);
      },
      transformCallback(callback, once = false) {
        const id = nextCallbackId++;
        callbacks.set(id, (data) => {
          if (once) callbacks.delete(id);
          return callback(data);
        });
        return id;
      },
      runCallback(id, data) {
        const cb = callbacks.get(id);
        if (typeof cb === "function") cb(data);
      },
      async invoke(cmd, args = {}, _options) {
        window.__E2E_INVOKES__.push({ cmd, args, timestamp: Date.now() });

        if (cmd === "plugin:event|listen" || cmd === "plugin:event|registerListener") {
          const eventName = args.event;
          const handlerId = typeof args.handler === "object" ? args.handler.id : args.handler;
          if (!listenersByEvent.has(eventName)) {
            listenersByEvent.set(eventName, new Map());
          }
          listenersByEvent.get(eventName).set(handlerId, handlerId);
          return handlerId;
        }
        if (cmd === "plugin:event|unlisten") {
          window.__TAURI_EVENT_PLUGIN_INTERNALS__.unregisterListener(args.event, args.eventId);
          return null;
        }
        if (cmd === "plugin:event|emit" || cmd === "plugin:event|emit_to") {
          window.__E2E_EMIT_EVENT__(args.event, args.payload);
          return null;
        }
        if (cmd === "plugin:app|version") {
          return APP_VERSION;
        }
        if (cmd === "plugin:dialog|open") {
          return window.__E2E_DIALOG_NEXT__;
        }

        const override = window.__E2E_COMMAND_OVERRIDES__[cmd];
        if (typeof override === "function") {
          return await override(args);
        }

        const resp = await fetch(BRIDGE_URL + "/invoke", {
          method: "POST",
          headers: { "Content-Type": "application/json" },
          body: JSON.stringify({ cmd, args }),
        });
        const data = await resp.json();
        if (!data.ok) {
          throw data.error || ("Tauri invoke failed: " + cmd);
        }
        return data.result;
      },
    };
  })();`;
}

export async function startTauriBridge({ rustHarness = null, overrides = {} } = {}) {
  const commandOverrides = new Map(Object.entries(overrides));
  const invokeHistory = [];

  const server = http.createServer(async (req, res) => {
    const cors = {
      "Access-Control-Allow-Origin": "*",
      "Access-Control-Allow-Methods": "GET, POST, OPTIONS",
      "Access-Control-Allow-Headers": "Content-Type",
    };

    if (req.method === "OPTIONS") {
      res.writeHead(204, cors);
      res.end();
      return;
    }

    const parsedUrl = new URL(req.url || "/", "http://127.0.0.1");

    if (req.method === "GET" && parsedUrl.pathname === "/asset") {
      const targetPath = parsedUrl.searchParams.get("path") || "";
      if (!targetPath || !fs.existsSync(targetPath)) {
        res.writeHead(404, cors);
        res.end("Asset not found");
        return;
      }
      const ext = path.extname(targetPath).toLowerCase();
      const mime = MIME_BY_EXT[ext] || "application/octet-stream";
      const bytes = await fsp.readFile(targetPath);
      res.writeHead(200, { ...cors, "Content-Type": mime, "Content-Length": bytes.length });
      res.end(bytes);
      return;
    }

    if (req.method === "POST" && parsedUrl.pathname === "/invoke") {
      const chunks = [];
      for await (const c of req) chunks.push(c);
      let payload = {};
      try {
        payload = JSON.parse(Buffer.concat(chunks).toString("utf8"));
      } catch {
        res.writeHead(400, { ...cors, "Content-Type": "application/json" });
        res.end(JSON.stringify({ ok: false, error: "Invalid JSON envelope" }));
        return;
      }

      const { cmd, args = {} } = payload;
      invokeHistory.push({ cmd, args, timestamp: Date.now() });

      try {
        if (commandOverrides.has(cmd)) {
          const result = await commandOverrides.get(cmd)(args);
          res.writeHead(200, { ...cors, "Content-Type": "application/json" });
          res.end(JSON.stringify({ ok: true, result: result === undefined ? null : result }));
          return;
        }

        if (rustHarness) {
          const rustResp = await rustHarness.rawInvoke(cmd, args);
          res.writeHead(200, { ...cors, "Content-Type": "application/json" });
          res.end(JSON.stringify(rustResp));
          return;
        }

        res.writeHead(200, { ...cors, "Content-Type": "application/json" });
        res.end(JSON.stringify({ ok: false, unimplemented: true, error: `No handler for ${cmd}` }));
      } catch (err) {
        res.writeHead(200, { ...cors, "Content-Type": "application/json" });
        res.end(JSON.stringify({ ok: false, error: err?.message || String(err) }));
      }
      return;
    }

    res.writeHead(404, cors);
    res.end("Not found");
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
    invokeHistory,
    setOverride(cmd, fn) {
      commandOverrides.set(cmd, fn);
    },
    deleteOverride(cmd) {
      commandOverrides.delete(cmd);
    },
    close() {
      server.closeAllConnections?.();
      return new Promise((resolve) => server.close(() => resolve()));
    },
  };
}

export async function emitTauriEvent(page, eventName, payload) {
  return page.eval(
    `window.__E2E_EMIT_EVENT__ && window.__E2E_EMIT_EVENT__(${JSON.stringify(eventName)}, ${JSON.stringify(payload)})`,
  );
}
