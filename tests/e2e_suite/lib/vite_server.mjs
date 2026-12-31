import net from "node:net";
import path from "node:path";
import { spawn } from "node:child_process";
import { fileURLToPath } from "node:url";
import { killProcessTree } from "./cdp.mjs";

const __dirname = path.dirname(fileURLToPath(import.meta.url));
const REPO_ROOT = path.resolve(__dirname, "../../..");

export function findFreePort() {
  return new Promise((resolve, reject) => {
    const srv = net.createServer();
    srv.unref();
    srv.on("error", reject);
    srv.listen(0, "127.0.0.1", () => {
      const addr = srv.address();
      const port = addr && typeof addr === "object" ? addr.port : 0;
      srv.close(() => resolve(port));
    });
  });
}

function sleep(ms) {
  return new Promise((resolve) => setTimeout(resolve, ms));
}

export async function startViteServer(options = {}) {
  const port = options.port || (await findFreePort());
  const viteBin = path.join(REPO_ROOT, "node_modules", "vite", "bin", "vite.js");
  const timeoutMs = options.timeoutMs || 25000;

  const args = [viteBin, "--host", "127.0.0.1", "--port", String(port), "--strictPort"];
  const proc = spawn(process.execPath, args, {
    cwd: REPO_ROOT,
    stdio: ["ignore", "pipe", "pipe"],
    windowsHide: true,
    env: { ...process.env, FORCE_COLOR: "0" },
  });

  let output = "";
  proc.stdout?.on("data", (d) => {
    output += d.toString("utf8");
  });
  proc.stderr?.on("data", (d) => {
    output += d.toString("utf8");
  });

  let exited = false;
  let exitCode = null;
  proc.once("exit", (code) => {
    exited = true;
    exitCode = code;
  });

  const url = `http://127.0.0.1:${port}`;
  const deadline = Date.now() + timeoutMs;
  let ready = false;

  while (Date.now() < deadline) {
    if (exited) {
      throw new Error(`Vite exited prematurely (code=${exitCode}). Output:\n${output}`);
    }
    try {
      const res = await fetch(url);
      if (res.status === 200) {
        ready = true;
        break;
      }
    } catch {
      // not listening yet
    }
    await sleep(100);
  }

  if (!ready) {
    killProcessTree(proc.pid);
    throw new Error(`Timed out waiting for Vite at ${url}. Output:\n${output}`);
  }

  return {
    url,
    port,
    pid: proc.pid,
    async close() {
      killProcessTree(proc.pid);
    },
  };
}
