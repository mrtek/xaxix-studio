import fs from "node:fs";
import fsp from "node:fs/promises";
import path from "node:path";
import os from "node:os";
import { spawn, spawnSync } from "node:child_process";
import { fileURLToPath } from "node:url";

const __dirname = path.dirname(fileURLToPath(import.meta.url));
const SUITE_ROOT = path.resolve(__dirname, "..");

function findGlobbedPlaywrightBinary(baseDir, prefix, relBin) {
  try {
    if (!fs.existsSync(baseDir)) return null;
    const entries = fs.readdirSync(baseDir, { withFileTypes: true });
    const matches = entries
      .filter((e) => e.isDirectory() && e.name.startsWith(prefix))
      .map((e) => path.join(baseDir, e.name, relBin))
      .filter((p) => fs.existsSync(p));
    matches.sort().reverse();
    return matches[0] || null;
  } catch {
    return null;
  }
}

export function findBrowserExecutable() {
  const envPath = process.env.XAXIX_CDP_BROWSER;
  if (envPath && fs.existsSync(envPath)) {
    return envPath;
  }

  const localAppData = process.env.LOCALAPPDATA || path.join(os.homedir(), "AppData", "Local");
  const pwDir = path.join(localAppData, "ms-playwright");

  const candidates = [
    findGlobbedPlaywrightBinary(
      pwDir,
      "chromium_headless_shell-",
      path.join("chrome-headless-shell-win64", "chrome-headless-shell.exe"),
    ),
    findGlobbedPlaywrightBinary(
      pwDir,
      "chromium-",
      path.join("chrome-win64", "chrome.exe"),
    ),
    "C:\\Program Files\\Google\\Chrome\\Application\\chrome.exe",
    "C:\\Program Files (x86)\\Google\\Chrome\\Application\\chrome.exe",
    "C:\\Program Files (x86)\\Microsoft\\Edge\\Application\\msedge.exe",
    "C:\\Program Files\\Microsoft\\Edge\\Application\\msedge.exe",
  ].filter(Boolean);

  for (const candidate of candidates) {
    if (fs.existsSync(candidate)) {
      return candidate;
    }
  }
  return null;
}

export function killProcessTree(pid) {
  if (!pid) return;
  try {
    if (process.platform === "win32") {
      spawnSync("taskkill", ["/PID", String(pid), "/T", "/F"], {
        stdio: "ignore",
        windowsHide: true,
      });
    } else {
      process.kill(-pid, "SIGKILL");
    }
  } catch {
    try {
      process.kill(pid, "SIGKILL");
    } catch {
      // ignore already exited
    }
  }
}

function sleep(ms) {
  return new Promise((resolve) => setTimeout(resolve, ms));
}

async function waitForDevToolsEndpoint(proc, timeoutMs = 15000) {
  return new Promise((resolve, reject) => {
    let buffer = "";
    let settled = false;

    const timer = setTimeout(() => {
      if (!settled) {
        settled = true;
        reject(new Error(`Timed out waiting for browser DevTools URL. Output:\n${buffer}`));
      }
    }, timeoutMs);

    const onData = (chunk) => {
      buffer += chunk.toString("utf8");
      const m = buffer.match(/DevTools listening on (ws:\/\/127\.0\.0\.1:(\d+)\/devtools\/browser\/[^\s]+)/);
      if (m && !settled) {
        settled = true;
        clearTimeout(timer);
        resolve({ browserWsUrl: m[1], port: Number(m[2]) });
      }
    };

    proc.stderr?.on("data", onData);
    proc.stdout?.on("data", onData);
    proc.once("exit", (code) => {
      if (!settled) {
        settled = true;
        clearTimeout(timer);
        reject(new Error(`Browser exited prematurely with code ${code}. Output:\n${buffer}`));
      }
    });
  });
}

async function resolvePageWsUrl(port, browserWsUrl) {
  for (let i = 0; i < 20; i++) {
    try {
      const res = await fetch(`http://127.0.0.1:${port}/json/list`);
      if (res.ok) {
        const targets = await res.json();
        const page = targets.find((t) => t.type === "page" && t.webSocketDebuggerUrl);
        if (page) return page.webSocketDebuggerUrl;
      }
    } catch {
      // retry
    }
    await sleep(50);
  }
  // Fallback: create target via /json/new
  try {
    const res = await fetch(`http://127.0.0.1:${port}/json/new?about:blank`, { method: "PUT" });
    if (res.ok) {
      const t = await res.json();
      if (t.webSocketDebuggerUrl) return t.webSocketDebuggerUrl;
    }
  } catch {
    // ignore
  }
  throw new Error(`Could not resolve CDP page WebSocket URL (browser=${browserWsUrl})`);
}

class CdpSession {
  constructor(ws) {
    this.ws = ws;
    this.nextId = 1;
    this.pending = new Map();
    this.listeners = new Map();
    this.closed = false;

    ws.addEventListener("message", (evt) => {
      let msg;
      try {
        msg = JSON.parse(typeof evt.data === "string" ? evt.data : String(evt.data));
      } catch {
        return;
      }
      if (typeof msg.id === "number") {
        const entry = this.pending.get(msg.id);
        if (entry) {
          this.pending.delete(msg.id);
          if (msg.error) {
            entry.reject(new Error(`CDP error (${entry.method}): ${msg.error.message || JSON.stringify(msg.error)}`));
          } else {
            entry.resolve(msg.result || {});
          }
        }
      } else if (msg.method) {
        const handlers = this.listeners.get(msg.method);
        if (handlers) {
          for (const fn of handlers) {
            try {
              fn(msg.params || {});
            } catch {
              // ignore handler errors
            }
          }
        }
      }
    });

    ws.addEventListener("close", () => {
      this.closed = true;
      for (const entry of this.pending.values()) {
        entry.reject(new Error(`CDP WebSocket closed before ${entry.method} completed`));
      }
      this.pending.clear();
    });
  }

  on(event, fn) {
    if (!this.listeners.has(event)) this.listeners.set(event, new Set());
    this.listeners.get(event).add(fn);
  }

  off(event, fn) {
    this.listeners.get(event)?.delete(fn);
  }

  send(method, params = {}, timeoutMs = 15000) {
    if (this.closed) {
      return Promise.reject(new Error(`Cannot send ${method}: CDP session is closed`));
    }
    const id = this.nextId++;
    return new Promise((resolve, reject) => {
      const timer = setTimeout(() => {
        if (this.pending.has(id)) {
          this.pending.delete(id);
          reject(new Error(`CDP timeout (${timeoutMs}ms) calling ${method}`));
        }
      }, timeoutMs);

      this.pending.set(id, {
        method,
        resolve: (res) => {
          clearTimeout(timer);
          resolve(res);
        },
        reject: (err) => {
          clearTimeout(timer);
          reject(err);
        },
      });

      this.ws.send(JSON.stringify({ id, method, params }));
    });
  }

  close() {
    this.closed = true;
    try {
      this.ws.close();
    } catch {
      // ignore
    }
  }
}

export async function launchBrowser(options = {}) {
  const exe = options.executablePath || findBrowserExecutable();
  if (!exe) {
    throw new Error("No headless Chromium/Chrome/Edge executable found for CDP");
  }

  const tmpBase = path.join(SUITE_ROOT, ".tmp");
  await fsp.mkdir(tmpBase, { recursive: true });
  const ownedProfile = !options.userDataDir;
  const userDataDir =
    options.userDataDir ||
    path.join(tmpBase, `cdp_${Date.now()}_${Math.random().toString(36).slice(2, 8)}`);
  await fsp.mkdir(userDataDir, { recursive: true });

  const args = [
    "--headless",
    "--remote-debugging-port=0",
    `--user-data-dir=${userDataDir}`,
    "--no-first-run",
    "--no-default-browser-check",
    "--disable-gpu",
    "--disable-background-networking",
    "--disable-extensions",
    "--disable-sync",
    "--metrics-recording-only",
    "--window-size=1440,900",
    "about:blank",
  ];

  const proc = spawn(exe, args, {
    stdio: ["ignore", "pipe", "pipe"],
    windowsHide: true,
  });

  let session = null;
  try {
    const { browserWsUrl, port } = await waitForDevToolsEndpoint(proc, options.launchTimeoutMs || 15000);
    const pageWsUrl = await resolvePageWsUrl(port, browserWsUrl);

    const ws = new WebSocket(pageWsUrl);
    await new Promise((resolve, reject) => {
      const t = setTimeout(() => reject(new Error("Timed out connecting CDP WebSocket")), 10000);
      ws.addEventListener("open", () => {
        clearTimeout(t);
        resolve();
      });
      ws.addEventListener("error", (e) => {
        clearTimeout(t);
        reject(new Error(`CDP WebSocket error: ${e?.message || "unknown"}`));
      });
    });

    session = new CdpSession(ws);
    const capturedErrors = [];
    const capturedConsole = [];

    session.on("Runtime.exceptionThrown", (params) => {
      const details = params.exceptionDetails || {};
      const msg =
        details.exception?.description ||
        details.exception?.value ||
        details.text ||
        "Uncaught exception";
      capturedErrors.push(`pageerror: ${msg}`);
    });

    session.on("Runtime.consoleAPICalled", (params) => {
      const text = (params.args || [])
        .map((a) => (a.value !== undefined ? String(a.value) : a.description || ""))
        .join(" ");
      capturedConsole.push({ type: params.type, text, timestamp: Date.now() });
      if (params.type === "error") {
        capturedErrors.push(`console.error: ${text}`);
      }
    });

    session.on("Log.entryAdded", (params) => {
      const entry = params.entry || {};
      if (entry.level === "error") {
        capturedErrors.push(`log.error: ${entry.text || ""}`);
      }
    });

    await session.send("Page.enable");
    await session.send("Runtime.enable");
    await session.send("DOM.enable");
    await session.send("Log.enable");

    const page = {
      executablePath: exe,
      pid: proc.pid,
      port,
      session,

      async addInitScript(jsSource) {
        return session.send("Page.addScriptToEvaluateOnNewDocument", {
          source: jsSource,
        });
      },

      async goto(url, { timeoutMs = 15000 } = {}) {
        const loadPromise = new Promise((resolve) => {
          const handler = () => {
            session.off("Page.loadEventFired", handler);
            resolve();
          };
          session.on("Page.loadEventFired", handler);
          setTimeout(() => {
            session.off("Page.loadEventFired", handler);
            resolve();
          }, timeoutMs);
        });
        await session.send("Page.navigate", { url }, timeoutMs);
        await loadPromise;
        await this.waitForCondition(
          `document.readyState === "complete" || document.readyState === "interactive"`,
          timeoutMs,
        );
      },

      async eval(expression, { awaitPromise = true, timeoutMs = 15000 } = {}) {
        const res = await session.send(
          "Runtime.evaluate",
          {
            expression,
            returnByValue: true,
            awaitPromise,
          },
          timeoutMs,
        );
        if (res.exceptionDetails) {
          const msg =
            res.exceptionDetails.exception?.description ||
            res.exceptionDetails.exception?.value ||
            res.exceptionDetails.text ||
            "Runtime.evaluate failed";
          throw new Error(`Browser eval error: ${msg}`);
        }
        return res.result ? res.result.value : undefined;
      },

      async waitForCondition(expr, timeoutMs = 10000) {
        const deadline = Date.now() + timeoutMs;
        let lastErr = null;
        while (Date.now() < deadline) {
          try {
            const val = await this.eval(`Boolean(${expr})`, { awaitPromise: false });
            if (val) return true;
          } catch (e) {
            lastErr = e;
          }
          await sleep(50);
        }
        throw new Error(
          `Timed out (${timeoutMs}ms) waiting for condition: ${expr}${lastErr ? ` (${lastErr.message})` : ""}`,
        );
      },

      async waitForSelector(selector, timeoutMs = 10000) {
        const selJson = JSON.stringify(selector);
        await this.waitForCondition(`document.querySelector(${selJson}) !== null`, timeoutMs);
        return true;
      },

      async waitForText(text, timeoutMs = 10000) {
        const txtJson = JSON.stringify(text);
        await this.waitForCondition(
          `(document.body && ((document.body.textContent || "").includes(${txtJson}) || (document.body.innerText || "").includes(${txtJson})))`,
          timeoutMs,
        );
        return true;
      },

      async exists(selector) {
        return Boolean(await this.eval(`document.querySelector(${JSON.stringify(selector)}) !== null`));
      },

      async textContent(selector = "body") {
        return this.eval(
          `(() => { const el = document.querySelector(${JSON.stringify(selector)}); return el ? (el.textContent || el.innerText || "") : ""; })()`,
        );
      },

      async click(selector, timeoutMs = 10000) {
        await this.waitForSelector(selector, timeoutMs);
        const selJson = JSON.stringify(selector);
        const info = await this.eval(`(() => {
          const el = document.querySelector(${selJson});
          if (!el) return { missing: true };
          if (el.disabled) return { disabled: true };
          el.scrollIntoView({ block: "center", inline: "center" });
          const rect = el.getBoundingClientRect();
          return { x: rect.left + rect.width / 2, y: rect.top + rect.height / 2, w: rect.width, h: rect.height };
        })()`);
        if (info.missing) throw new Error(`Element not found for click: ${selector}`);
        if (info.disabled) throw new Error(`Element is disabled for click: ${selector}`);
        if (info.w > 0 && info.h > 0) {
          await session.send("Input.dispatchMouseEvent", {
            type: "mouseMoved",
            x: info.x,
            y: info.y,
          });
          await session.send("Input.dispatchMouseEvent", {
            type: "mousePressed",
            x: info.x,
            y: info.y,
            button: "left",
            clickCount: 1,
          });
          await session.send("Input.dispatchMouseEvent", {
            type: "mouseReleased",
            x: info.x,
            y: info.y,
            button: "left",
            clickCount: 1,
          });
        } else {
          await this.eval(`document.querySelector(${selJson}).click()`);
        }
      },

      async clickByText(selector, text, { exact = false, timeoutMs = 10000 } = {}) {
        const selJson = JSON.stringify(selector || "*");
        const txtJson = JSON.stringify(text);
        const exactFlag = exact ? "true" : "false";
        await this.waitForCondition(
          `Array.from(document.querySelectorAll(${selJson})).some((el) => {
            const t1 = (el.textContent || "").trim();
            const t2 = (el.innerText || "").trim();
            return ${exactFlag} ? (t1 === ${txtJson} || t2 === ${txtJson}) : (t1.includes(${txtJson}) || t2.includes(${txtJson}));
          })`,
          timeoutMs,
        );
        const info = await this.eval(`(() => {
          const els = Array.from(document.querySelectorAll(${selJson}));
          const matches = els.filter((el) => {
            const t1 = (el.textContent || "").trim();
            const t2 = (el.innerText || "").trim();
            return ${exactFlag} ? (t1 === ${txtJson} || t2 === ${txtJson}) : (t1.includes(${txtJson}) || t2.includes(${txtJson}));
          });
          const isVisibleEnabled = (e) => {
            if (e.disabled) return false;
            const style = window.getComputedStyle(e);
            if (style.display === "none" || style.visibility === "hidden" || style.opacity === "0") return false;
            const r = e.getBoundingClientRect();
            return r.width > 0 && r.height > 0;
          };
          const visibleEnabled = matches.filter(isVisibleEnabled);
          const enabled = matches.filter((e) => !e.disabled);
          const pool = visibleEnabled.length > 0 ? visibleEnabled : (enabled.length > 0 ? enabled : matches);
          const leaves = pool.filter((e) => !pool.some((other) => other !== e && e.contains(other)));
          const candidates = leaves.length > 0 ? leaves : pool;
          candidates.sort((a, b) => ((a.textContent || "").trim().length - (b.textContent || "").trim().length));
          const el = candidates[0];
          if (!el) return { missing: true };
          if (el.disabled) return { disabled: true };
          el.scrollIntoView({ block: "center", inline: "center" });
          const rect = el.getBoundingClientRect();
          if (rect.width <= 0 || rect.height <= 0) {
            el.click();
            return { clickedDom: true };
          }
          return { x: rect.left + rect.width / 2, y: rect.top + rect.height / 2, w: rect.width, h: rect.height };
        })()`);
        if (info.missing) throw new Error(`Element not found matching (${selector}, ${text})`);
        if (info.disabled) throw new Error(`Element is disabled matching (${selector}, ${text})`);
        if (!info.clickedDom) {
          await session.send("Input.dispatchMouseEvent", {
            type: "mouseMoved",
            x: info.x,
            y: info.y,
          });
          await session.send("Input.dispatchMouseEvent", {
            type: "mousePressed",
            x: info.x,
            y: info.y,
            button: "left",
            clickCount: 1,
          });
          await session.send("Input.dispatchMouseEvent", {
            type: "mouseReleased",
            x: info.x,
            y: info.y,
            button: "left",
            clickCount: 1,
          });
        }
      },

      async fill(selector, value, timeoutMs = 10000) {
        await this.waitForSelector(selector, timeoutMs);
        const selJson = JSON.stringify(selector);
        const valJson = JSON.stringify(String(value));
        await this.eval(`(() => {
          const el = document.querySelector(${selJson});
          if (!el) throw new Error("Missing element: " + ${selJson});
          el.focus();
          const tag = el.tagName.toLowerCase();
          const proto = tag === "textarea"
            ? HTMLTextAreaElement.prototype
            : tag === "select"
              ? HTMLSelectElement.prototype
              : HTMLInputElement.prototype;
          const desc = Object.getOwnPropertyDescriptor(proto, "value");
          if (desc && desc.set) {
            desc.set.call(el, ${valJson});
          } else {
            el.value = ${valJson};
          }
          el.dispatchEvent(new Event("input", { bubbles: true }));
          el.dispatchEvent(new Event("change", { bubbles: true }));
        })()`);
      },

      async setRangeValue(selector, value, timeoutMs = 10000) {
        await this.waitForSelector(selector, timeoutMs);
        const selJson = JSON.stringify(selector);
        const valJson = JSON.stringify(String(value));
        await this.eval(`(() => {
          const el = document.querySelector(${selJson});
          if (!el) throw new Error("Missing range element: " + ${selJson});
          const desc = Object.getOwnPropertyDescriptor(HTMLInputElement.prototype, "value");
          if (desc && desc.set) desc.set.call(el, ${valJson});
          else el.value = ${valJson};
          el.dispatchEvent(new Event("input", { bubbles: true }));
          el.dispatchEvent(new Event("change", { bubbles: true }));
        })()`);
      },

      async uploadDataFile(selector, filename, mime, base64OrBuffer, timeoutMs = 10000) {
        await this.waitForSelector(selector, timeoutMs);
        const b64 = Buffer.isBuffer(base64OrBuffer)
          ? base64OrBuffer.toString("base64")
          : String(base64OrBuffer);
        await this.eval(`(() => {
          const input = document.querySelector(${JSON.stringify(selector)});
          if (!input) throw new Error("Missing file input: " + ${JSON.stringify(selector)});
          const bin = atob(${JSON.stringify(b64)});
          const bytes = new Uint8Array(bin.length);
          for (let i = 0; i < bin.length; i++) bytes[i] = bin.charCodeAt(i);
          const file = new File([bytes], ${JSON.stringify(filename)}, { type: ${JSON.stringify(mime)} });
          const dt = new DataTransfer();
          dt.items.add(file);
          input.files = dt.files;
          input.dispatchEvent(new Event("change", { bubbles: true }));
        })()`);
      },

      async uploadFilePaths(selector, filePaths, timeoutMs = 10000) {
        await this.waitForSelector(selector, timeoutMs);
        const doc = await session.send("DOM.getDocument", { depth: -1 });
        const nodeRes = await session.send("DOM.querySelector", {
          nodeId: doc.root.nodeId,
          selector,
        });
        if (!nodeRes.nodeId) {
          throw new Error(`DOM.querySelector failed for file input: ${selector}`);
        }
        await session.send("DOM.setFileInputFiles", {
          nodeId: nodeRes.nodeId,
          files: Array.isArray(filePaths) ? filePaths : [filePaths],
        });
      },

      errors() {
        return [...capturedErrors];
      },

      clearErrors() {
        capturedErrors.length = 0;
      },

      consoleLogs() {
        return [...capturedConsole];
      },

      async close() {
        session?.close();
        killProcessTree(proc.pid);
        if (ownedProfile) {
          for (let i = 0; i < 5; i++) {
            try {
              await fsp.rm(userDataDir, { recursive: true, force: true });
              break;
            } catch {
              await sleep(100);
            }
          }
        }
      },
    };

    return page;
  } catch (err) {
    session?.close();
    killProcessTree(proc.pid);
    if (ownedProfile) {
      await fsp.rm(userDataDir, { recursive: true, force: true }).catch(() => {});
    }
    throw err;
  }
}
