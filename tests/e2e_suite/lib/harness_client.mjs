import fs from "node:fs";
import fsp from "node:fs/promises";
import path from "node:path";
import assert from "node:assert/strict";
import { spawn, spawnSync } from "node:child_process";
import { fileURLToPath } from "node:url";

import { launchBrowser, findBrowserExecutable, killProcessTree } from "./cdp.mjs";
import { startViteServer } from "./vite_server.mjs";
import { startMockLlama } from "./mock_llama.mjs";
import { startMockComfy, assertComfyGraphValid, buildTinyPngBuffer } from "./mock_comfy.mjs";
import {
  createTempWorkspace,
  withWorkspace,
  createValidPng,
  createValidWav,
  createValidMp4,
  createZipArchive,
  createCorruptFile,
  cleanupAllTempWorkspaces,
} from "./workspace_fx.mjs";
import { buildTauriInitScript, startTauriBridge, emitTauriEvent } from "./tauri_shim.mjs";

const __dirname = path.dirname(fileURLToPath(import.meta.url));
const SUITE_ROOT = path.resolve(__dirname, "..");
const RUST_HARNESS_DIR = path.join(SUITE_ROOT, "rust_harness");

export {
  assert,
  assertComfyGraphValid,
  buildTinyPngBuffer,
  findBrowserExecutable,
  launchBrowser,
  startViteServer,
  startMockLlama,
  startMockComfy,
  createTempWorkspace,
  withWorkspace,
  createValidPng,
  createValidWav,
  createValidMp4,
  createZipArchive,
  createCorruptFile,
  cleanupAllTempWorkspaces,
  emitTauriEvent,
};

function getRustHarnessBinPath() {
  const binName = process.platform === "win32" ? "xaxix_e2e_harness.exe" : "xaxix_e2e_harness";
  return path.join(RUST_HARNESS_DIR, "target", "debug", binName);
}

export function buildRustHarness({ quiet = true } = {}) {
  const args = ["build"];
  if (quiet) args.push("--quiet");
  const res = spawnSync("cargo", args, {
    cwd: RUST_HARNESS_DIR,
    stdio: "pipe",
    windowsHide: true,
    timeout: 300000,
  });
  if (res.status !== 0) {
    const out = [res.stdout?.toString("utf8"), res.stderr?.toString("utf8")].filter(Boolean).join("\n");
    throw new Error(`cargo build failed in rust_harness (code=${res.status}):\n${out}`);
  }
  return getRustHarnessBinPath();
}

export async function startRustHarness({ build = true, timeoutMs = 20000 } = {}) {
  let binPath = getRustHarnessBinPath();
  if (build || !fs.existsSync(binPath)) {
    binPath = buildRustHarness({ quiet: true });
  }

  const proc = spawn(binPath, ["--serve", "--port", "0"], {
    cwd: RUST_HARNESS_DIR,
    stdio: ["ignore", "pipe", "pipe"],
    windowsHide: true,
  });

  const readyInfo = await new Promise((resolve, reject) => {
    let stdoutBuf = "";
    let stderrBuf = "";
    let settled = false;

    const timer = setTimeout(() => {
      if (!settled) {
        settled = true;
        reject(new Error(`rust_harness --serve timed out.\nstdout: ${stdoutBuf}\nstderr: ${stderrBuf}`));
      }
    }, timeoutMs);

    proc.stdout?.on("data", (chunk) => {
      stdoutBuf += chunk.toString("utf8");
      const m = stdoutBuf.match(/READY (http:\/\/127\.0\.0\.1:(\d+))/);
      if (m && !settled) {
        settled = true;
        clearTimeout(timer);
        resolve({ url: m[1], port: Number(m[2]) });
      }
    });

    proc.stderr?.on("data", (chunk) => {
      stderrBuf += chunk.toString("utf8");
    });

    proc.once("exit", (code) => {
      if (!settled) {
        settled = true;
        clearTimeout(timer);
        reject(new Error(`rust_harness exited early (${code}).\nstdout: ${stdoutBuf}\nstderr: ${stderrBuf}`));
      }
    });
  }).catch((err) => {
    killProcessTree(proc.pid);
    throw err;
  });

  const healthRes = await fetch(`${readyInfo.url}/health`);
  if (!healthRes.ok) {
    killProcessTree(proc.pid);
    throw new Error(`rust_harness /health failed: ${healthRes.status}`);
  }
  const healthData = await healthRes.json();

  return {
    url: readyInfo.url,
    port: readyInfo.port,
    pid: proc.pid,
    capabilities: healthData.capabilities || {},

    async health() {
      const r = await fetch(`${readyInfo.url}/health`);
      return r.json();
    },

    async rawInvoke(cmd, args = {}) {
      const r = await fetch(`${readyInfo.url}/invoke`, {
        method: "POST",
        headers: { "Content-Type": "application/json" },
        body: JSON.stringify({ cmd, args }),
      });
      return r.json();
    },

    async invoke(cmd, args = {}) {
      const resp = await this.rawInvoke(cmd, args);
      if (!resp.ok) {
        const err = new Error(resp.error || `rust_harness command failed: ${cmd}`);
        err.unimplemented = Boolean(resp.unimplemented);
        err.cmd = cmd;
        throw err;
      }
      return resp.result;
    },

    async close() {
      killProcessTree(proc.pid);
    },
  };
}

export async function openStudioPage({
  viteUrl,
  tauriMode = "browser", // "browser" | "rust"
  rustHarness = null,
  mockComfy = null,
  workspacePath = null,
  overrides = {},
  localStorageInit = {},
  enterStudio = false,
  isolateWorkspace = true,
  appVersion = "0.0.21-alpha",
} = {}) {
  if (!viteUrl) throw new Error("openStudioPage requires viteUrl");

  const page = await launchBrowser();
  let bridge = null;

  try {
    if (tauriMode === "rust") {
      let comfyCancelled = false;
      const defaultOverrides = {
        get_engine_status: () => ({ comfy: "stopped", llama: "idle" }),
        start_comfyui: () => 50001,
        stop_comfyui: () => null,
        restart_comfyui: () => 50002,
        start_llm: () => 50003,
        ensure_llm_ready: () => 50003,
        stop_llm: () => null,
        get_generation_status: () => ({ is_generating: false, comfy_running: true, active_job_id: null }),
        get_live_hardware_stats: () => ({
          cpu_usage_percent: 12.0,
          ram_used_gb: 8.5,
          ram_total_gb: 31.1,
          vram_used_gb: 2.1,
          vram_total_gb: 15.7,
          gpu_utilization_percent: 5.0,
          gpu_temp_c: 45,
        }),
        get_recent_logs: () => [],
        clear_logs: () => null,
        open_in_explorer: () => null,
        open_asset_in_explorer: () => null,
        open_logs_folder: () => workspacePath || "",
        free_vram_and_ram: async () => {
          if (mockComfy) {
            await fetch(`${mockComfy.url}/queue`, {
              method: "POST",
              headers: { "Content-Type": "application/json" },
              body: JSON.stringify({ clear: true }),
            }).catch(() => {});
            await fetch(`${mockComfy.url}/interrupt`, { method: "POST" }).catch(() => {});
            await fetch(`${mockComfy.url}/free`, {
              method: "POST",
              headers: { "Content-Type": "application/json" },
              body: JSON.stringify({ unload_models: true, free_memory: true }),
            }).catch(() => {});
          }
          return {
            comfy_freed: Boolean(mockComfy),
            llama_stopped: true,
            message: "Память очищена: модели ComfyUI выгружены из VRAM, llama.cpp выгружен из памяти.",
          };
        },
        interrupt_generation: async () => {
          comfyCancelled = true;
          if (mockComfy) {
            await fetch(`${mockComfy.url}/interrupt`, { method: "POST" }).catch(() => {});
          }
          return null;
        },
      };

      if (
        rustHarness &&
        workspacePath &&
        isolateWorkspace !== false &&
        !Object.prototype.hasOwnProperty.call(overrides, "get_system_specs")
      ) {
        defaultOverrides.get_system_specs = async () => {
          const realSpecs = await rustHarness.invoke("get_system_specs", {});
          return {
            ...realSpecs,
            is_existing_workspace: false,
            recommended_path: workspacePath,
          };
        };
      }

      const executeDirectorSceneRender = async ({
        wsPath,
        projectId,
        sceneId,
        sceneIndex = 1,
        totalScenes = 1,
      }) => {
        if (!wsPath) throw new Error("render_director_scene: missing workspacePath");
        if (!projectId) throw new Error("render_director_scene: missing projectId");
        if (!sceneId) throw new Error("render_director_scene: missing sceneId");

        const project = await rustHarness.invoke("get_director_project", {
          workspace_path: wsPath,
          project_id: projectId,
        });
        const sceneIdx = project.scenes.findIndex((s) => s.id === sceneId);
        if (sceneIdx === -1) {
          throw new Error(`Сцена ${sceneId} не найдена в проекте`);
        }
        const scene = project.scenes[sceneIdx];
        const previousTake =
          project.scenes
            .filter((s) => s.order < scene.order)
            .sort((a, b) => b.order - a.order)
            .map((prevScene) => {
              if (prevScene.active_take_id) {
                return (
                  prevScene.takes.find((t) => t.id === prevScene.active_take_id) ||
                  prevScene.takes[prevScene.takes.length - 1] ||
                  null
                );
              }
              return prevScene.takes[prevScene.takes.length - 1] || null;
            })[0] || null;

        const graph = await rustHarness.invoke("build_director_workflow", {
          project,
          scene,
          previous_take: previousTake,
        });
        assertComfyGraphValid(graph);

        if (!mockComfy) {
          throw new Error(
            "ComfyUI сервер недоступен (mockComfy не запущен в тестовом окружении). Запустите ComfyUI перед рендером сцены.",
          );
        }
        if (comfyCancelled) {
          throw new Error("Генерация сцены отменена пользователем");
        }

        const clientId = `e2e_dir_${Date.now()}`;
        const promptRes = await fetch(`${mockComfy.url}/prompt`, {
          method: "POST",
          headers: { "Content-Type": "application/json" },
          body: JSON.stringify({ client_id: clientId, prompt: graph }),
        });
        if (!promptRes.ok) {
          const errTxt = await promptRes.text();
          throw new Error(`Ошибка отправки графа сцены в ComfyUI: ${promptRes.status} ${errTxt}`);
        }
        const { prompt_id } = await promptRes.json();

        await emitTauriEvent(page, "director-render-progress", {
          project_id: projectId,
          scene_id: sceneId,
          scene_index: sceneIndex,
          total_scenes: totalScenes,
          phase: `Генерация (1/2)`,
          step: 1,
          total_steps: 2,
          percent: 50,
        }).catch(() => {});

        await new Promise((r) => setTimeout(r, 40));
        if (comfyCancelled) {
          throw new Error("Генерация сцены отменена пользователем");
        }

        const histRes = await fetch(`${mockComfy.url}/history/${encodeURIComponent(prompt_id)}`).catch(() => null);
        if (histRes && histRes.ok) {
          const histJson = await histRes.json().catch(() => ({}));
          const item = histJson?.[prompt_id];
          if (item?.status?.status_str === "error") {
            throw new Error("Ошибка ComfyUI при рендере сцены: Simulated WS execution error");
          }
        }

        const takeId = `take_${Date.now().toString(36)}_${Math.random().toString(36).slice(2, 8)}`;
        const takesDir = path.join(wsPath, "projects", projectId, "takes");
        await fsp.mkdir(takesDir, { recursive: true });
        const shortScene = sceneId.slice(0, 8);
        const shortTake = takeId.slice(0, 8);
        const destVideoPath = path.join(takesDir, `scene_${shortScene}_${shortTake}.mp4`);
        const destThumbPath = path.join(takesDir, `scene_${shortScene}_${shortTake}_thumb.png`);

        try {
          await createValidMp4(destVideoPath, { durationSec: Math.min(Number(scene.duration_sec) || 1, 2) });
        } catch {
          // Minimal valid ISO MP4 container fallback (ftyp + moov + mdat)
          const mp4Fallback = Buffer.from(
            "00000018667479706d7034320000020069736f6d6d703432000000086d6f6f76000000106d646174000000016742c01e",
            "hex",
          );
          await fsp.writeFile(destVideoPath, mp4Fallback);
        }
        await createValidPng(destThumbPath).catch(() => {});

        await emitTauriEvent(page, "director-render-progress", {
          project_id: projectId,
          scene_id: sceneId,
          scene_index: sceneIndex,
          total_scenes: totalScenes,
          phase: `Генерация (2/2)`,
          step: 2,
          total_steps: 2,
          percent: 100,
        }).catch(() => {});

        const take = {
          id: takeId,
          scene_id: sceneId,
          video_path: destVideoPath,
          seed: scene.seed ?? 42,
          duration_sec: scene.duration_sec || 5,
          created_at: new Date().toISOString(),
          thumbnail_path: fs.existsSync(destThumbPath) ? destThumbPath : null,
        };

        project.scenes[sceneIdx].takes.push(take);
        project.scenes[sceneIdx].active_take_id = takeId;
        await rustHarness.invoke("save_director_project", {
          workspace_path: wsPath,
          project,
        });

        return take;
      };

      if (rustHarness) {
        defaultOverrides.render_director_scene = async (args = {}) => {
          comfyCancelled = false;
          const wsPath = args.workspacePath || args.workspace_path || workspacePath;
          const projectId = args.projectId || args.project_id;
          const sceneId = args.sceneId || args.scene_id;
          return executeDirectorSceneRender({ wsPath, projectId, sceneId, sceneIndex: 1, totalScenes: 1 });
        };

        defaultOverrides.render_director_project = async (args = {}) => {
          comfyCancelled = false;
          const wsPath = args.workspacePath || args.workspace_path || workspacePath;
          const projectId = args.projectId || args.project_id;
          if (!wsPath) throw new Error("render_director_project: missing workspacePath");
          if (!projectId) throw new Error("render_director_project: missing projectId");

          const project = await rustHarness.invoke("get_director_project", {
            workspace_path: wsPath,
            project_id: projectId,
          });
          const orderedScenes = [...(project.scenes || [])].sort((a, b) => (a.order ?? 0) - (b.order ?? 0));
          if (orderedScenes.length === 0) {
            throw new Error("В проекте нет сцен для рендера");
          }

          let scenesToRender = orderedScenes.filter(
            (s) => !s.active_take_id || !Array.isArray(s.takes) || s.takes.length === 0,
          );
          if (scenesToRender.length === 0) {
            scenesToRender = orderedScenes;
          }

          const totalScenes = scenesToRender.length;
          for (let i = 0; i < totalScenes; i++) {
            const sc = scenesToRender[i];
            await executeDirectorSceneRender({
              wsPath,
              projectId,
              sceneId: sc.id,
              sceneIndex: i + 1,
              totalScenes,
            });
          }
          return null;
        };
      }

      if (rustHarness && mockComfy) {
        defaultOverrides.generate_image = async (args) => {
          comfyCancelled = false;
          const req = args.req || args;
          const graph = await rustHarness.invoke("build_image_workflow", { req });
          assertComfyGraphValid(graph);
          const clientId = `e2e_${Date.now()}`;
          const jobId = `job_${Math.random().toString(36).slice(2, 10)}`;
          const promptRes = await fetch(`${mockComfy.url}/prompt`, {
            method: "POST",
            headers: { "Content-Type": "application/json" },
            body: JSON.stringify({ client_id: clientId, prompt: graph }),
          });
          if (!promptRes.ok) {
            const errTxt = await promptRes.text();
            throw new Error(`Ошибка отправки задания в ComfyUI: ${promptRes.status} ${errTxt}`);
          }
          const { prompt_id } = await promptRes.json();

          setTimeout(async () => {
            if (comfyCancelled) return;
            await emitTauriEvent(page, "comfy-progress", {
              job_id: jobId,
              prompt_id,
              node: "11",
              step: 1,
              total_steps: 2,
              phase: "generating",
              percent: 50,
              preview: null,
            }).catch(() => {});
            if (comfyCancelled) return;
            setTimeout(async () => {
              if (comfyCancelled) return;
              const ws = req.workspace_path || workspacePath || "";
              const outFile = `XAXiX_Image_${jobId}.png`;
              const outPath = ws ? path.join(ws, "outputs", "images", outFile) : outFile;
              if (ws) {
                await createValidPng(outPath).catch(() => {});
              }
              await emitTauriEvent(page, "comfy-complete", {
                job_id: jobId,
                prompt_id,
                output_filename: outFile,
                output_path: outPath,
                asset_id: jobId,
                images: [{ filename: outFile, subfolder: "", type: "output" }],
              }).catch(() => {});
            }, 40);
          }, 25);

          return jobId;
        };

        defaultOverrides.generate_video = async (args) => {
          comfyCancelled = false;
          const req = args.req || args;
          const graph = await rustHarness.invoke("build_video_workflow", { req });
          assertComfyGraphValid(graph);
          const clientId = `e2e_${Date.now()}`;
          const jobId = `job_${Math.random().toString(36).slice(2, 10)}`;
          const promptRes = await fetch(`${mockComfy.url}/prompt`, {
            method: "POST",
            headers: { "Content-Type": "application/json" },
            body: JSON.stringify({ client_id: clientId, prompt: graph }),
          });
          if (!promptRes.ok) {
            const errTxt = await promptRes.text();
            throw new Error(`Ошибка отправки видео в ComfyUI: ${promptRes.status} ${errTxt}`);
          }
          const { prompt_id } = await promptRes.json();

          setTimeout(async () => {
            if (comfyCancelled) return;
            await emitTauriEvent(page, "comfy-progress", {
              job_id: jobId,
              prompt_id,
              node: "11",
              step: 1,
              total_steps: 2,
              phase: "generating",
              percent: 50,
              preview: null,
            }).catch(() => {});
            setTimeout(async () => {
              if (comfyCancelled) return;
              const outFile = `XAXiX_Video_${jobId}.mp4`;
              await emitTauriEvent(page, "comfy-complete", {
                job_id: jobId,
                prompt_id,
                output_filename: outFile,
                output_path: outFile,
                asset_id: jobId,
                images: [{ filename: outFile, subfolder: "", type: "output", format: "video/h264-mp4" }],
              }).catch(() => {});
            }, 40);
          }, 25);

          return jobId;
        };
      }

      bridge = await startTauriBridge({
        rustHarness,
        overrides: { ...defaultOverrides, ...overrides },
      });

      const initScript = buildTauriInitScript({
        bridgeUrl: bridge.url,
        appVersion,
        workspacePath,
        localStorageInit,
      });
      await page.addInitScript(initScript);
    } else {
      const lsScript = `(() => {
        try {
          ${workspacePath ? `localStorage.setItem("xaxix_workspace_path", ${JSON.stringify(workspacePath)});` : ""}
          const init = ${JSON.stringify(localStorageInit)};
          for (const [k, v] of Object.entries(init)) {
            if (v === null || v === undefined) localStorage.removeItem(k);
            else localStorage.setItem(k, typeof v === "string" ? v : JSON.stringify(v));
          }
        } catch {}
      })();`;
      await page.addInitScript(lsScript);
    }

    await page.goto(viteUrl);
    await page.waitForCondition(
      `document.querySelector("#root") && document.querySelector("#root").children.length > 0`,
      15000,
    );

    if (tauriMode === "rust") {
      await page.waitForCondition(
        `Array.isArray(window.__E2E_INVOKES__) && window.__E2E_INVOKES__.some((i) => i.cmd === "get_system_specs") && document.body && !(document.body.textContent || "").includes("Обнаружение...")`,
        25000,
      );
    }

    if (enterStudio) {
      await page.waitForText("В студию", 10000);
      await page.clickByText("button", "В студию", { exact: true });
      await page.waitForCondition(
        `document.body && !(document.body.textContent || "").includes("Авто-конфигурация железа")`,
        10000,
      );
    }

    return {
      page,
      bridge,
      async emitEvent(eventName, payload) {
        return emitTauriEvent(page, eventName, payload);
      },
      async getInvokes() {
        return page.eval(`window.__E2E_INVOKES__ || []`);
      },
      async clearInvokes() {
        return page.eval(`window.__E2E_INVOKES__ = []`);
      },
      setOverride(cmd, fn) {
        if (!bridge) throw new Error("setOverride requires tauriMode='rust'");
        bridge.setOverride(cmd, fn);
      },
      async close() {
        await page.close();
        if (bridge) await bridge.close();
      },
    };
  } catch (err) {
    await page.close().catch(() => {});
    if (bridge) await bridge.close().catch(() => {});
    throw err;
  }
}

export function createSuiteContext() {
  let sharedRustHarness = null;
  let sharedViteServer = null;

  return {
    async getRustHarness() {
      if (!sharedRustHarness) {
        sharedRustHarness = await startRustHarness({ build: true });
      }
      return sharedRustHarness;
    },

    async getViteServer() {
      if (!sharedViteServer) {
        sharedViteServer = await startViteServer();
      }
      return sharedViteServer;
    },

    async close() {
      if (sharedViteServer) {
        await sharedViteServer.close().catch(() => {});
        sharedViteServer = null;
      }
      if (sharedRustHarness) {
        await sharedRustHarness.close().catch(() => {});
        sharedRustHarness = null;
      }
      await cleanupAllTempWorkspaces();
    },
  };
}
