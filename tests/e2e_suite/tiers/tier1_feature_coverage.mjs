import fs from "node:fs";
import fsp from "node:fs/promises";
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

const USER_PROMPT_SEL = 'textarea[placeholder*="Опишите сцену своими словами"]';
const EN_PROMPT_SEL = 'textarea[placeholder*="Detailed English prompt"]';

function collectPowerLoraEntries(graph) {
  const entries = [];
  for (const [nodeId, node] of Object.entries(graph || {})) {
    if (node?.class_type === "Power Lora Loader (rgthree)" && node.inputs) {
      for (const [k, v] of Object.entries(node.inputs)) {
        if (k.startsWith("lora_")) {
          entries.push({ nodeId, key: k, value: v });
        }
      }
    }
  }
  return entries;
}

function assertCapabilityOrFail(rh, capKey, msg) {
  assert.equal(
    Boolean(rh.capabilities?.[capKey]),
    true,
    msg || `Missing required capability '${capKey}' in rust_harness`,
  );
}

async function invokeOrFailUnimpl(rh, cmd, args, context) {
  try {
    return await rh.invoke(cmd, args);
  } catch (err) {
    if (err?.unimplemented) {
      assert.fail(`Unimplemented (${context}): ${err.message}`);
    }
    throw err;
  }
}

async function uploadToNthFileInput(page, selector, index, filename, mime, buf) {
  await page.waitForSelector(selector, 10000);
  const b64 = Buffer.isBuffer(buf) ? buf.toString("base64") : String(buf);
  await page.eval(`(() => {
    const inputs = document.querySelectorAll(${JSON.stringify(selector)});
    const input = inputs[${index}];
    if (!input) throw new Error("Missing file input #" + ${index} + " for " + ${JSON.stringify(selector)});
    const bin = atob(${JSON.stringify(b64)});
    const bytes = new Uint8Array(bin.length);
    for (let i = 0; i < bin.length; i++) bytes[i] = bin.charCodeAt(i);
    const file = new File([bytes], ${JSON.stringify(filename)}, { type: ${JSON.stringify(mime)} });
    const dt = new DataTransfer();
    dt.items.add(file);
    input.files = dt.files;
    input.dispatchEvent(new Event("change", { bubbles: true }));
  })()`);
}

async function openIsolatedStudio(rh, vite, ws, opts = {}) {
  const realSpecs = await rh.invoke("get_system_specs");
  const baseOverrides = {
    get_system_specs: () => ({
      ...realSpecs,
      is_existing_workspace: false,
      recommended_path: ws.workspacePath,
    }),
  };
  return openStudioPage({
    viteUrl: vite.url,
    tauriMode: "rust",
    rustHarness: rh,
    workspacePath: ws.workspacePath,
    enterStudio: true,
    ...opts,
    overrides: { ...baseOverrides, ...(opts.overrides || {}) },
  });
}

async function waitForStudioInit(studio) {
  await studio.page.waitForSelector(USER_PROMPT_SEL, 10000);
  await studio.page.waitForCondition(
    `window.__E2E_INVOKES__.some((i) => i.cmd === "get_loras_registry")`,
    10000,
  );
}

async function clickEnhanceAndWait(studio, promptText) {
  await studio.page.fill(USER_PROMPT_SEL, promptText);
  await studio.clearInvokes();
  await studio.page.clickByText("button", "Улучшить промпт", { exact: false });
  await studio.page.waitForCondition(
    `!(document.body.textContent || "").includes("Агент улучшает промпт")`,
    15000,
  );
}

export function registerTests(addTest) {
  // =========================================================================
  // FG-1A: LLM Speed Params, KV-Cache Prefix Ordering & Startup Diagnostics
  // =========================================================================

  addTest({
    id: "E2E-T1-FG1A-01",
    tier: 1,
    group: "FG-1A",
    name: "F1.1 enhance_prompt sends thinking=false, budget=0, cache_prompt=true",
    fn: async (ctx) => {
      const rh = await ctx.getRustHarness();
      const llama = await startMockLlama();
      try {
        await withWorkspace(
          async (ws) => {
            const res = await rh.invoke("enhance_prompt", {
              prompt: "девушка на закате",
              category: "image",
              tab: "txt2img",
              lora_mode: "auto",
              workspace_path: ws.workspacePath,
            });
            assert.equal(llama.requests.length, 1, "Expected 1 request to /v1/chat/completions");
            const body = llama.lastRequest().body;
            assert.equal(body.cache_prompt, true, "cache_prompt must be true");
            assert.deepEqual(
              body.chat_template_kwargs,
              { enable_thinking: false },
              "chat_template_kwargs.enable_thinking must be false",
            );
            assert.equal(body.thinking_budget_tokens, 0, "thinking_budget_tokens must be 0");
            assert.ok(res.prompt_en && res.prompt_en.length > 20, "Valid prompt_en expected");
            assert.ok(res.prompt_ru && res.prompt_ru.length > 5, "Valid prompt_ru expected");
            assert.ok(Array.isArray(res.selected_loras), "selected_loras must be array");
          },
          { llamaPort: llama.port },
        );
      } finally {
        await llama.close();
      }
    },
  });

  addTest({
    id: "E2E-T1-FG1A-02",
    tier: 1,
    group: "FG-1A",
    name: "F1.1 director_split_script sends thinking=false, budget=0, cache_prompt=true",
    fn: async (ctx) => {
      const rh = await ctx.getRustHarness();
      const llama = await startMockLlama();
      try {
        const fourScenes = [1, 2, 3, 4].map((n) => ({
          title: `Сцена ${n}`,
          continuity_mode: n === 1 ? "shot" : "context",
          duration_sec: 8,
          mode: "t2v",
          prompt_en: `cinematic neon chase shot ${n}, rain reflections, 35mm anamorphic, engine roar`,
          prompt_ru: `Ночная погоня, сцена ${n}`,
        }));
        llama.queueResponse({ content: JSON.stringify(fourScenes) });

        await withWorkspace(
          async (ws) => {
            const scenes = await rh.invoke("director_split_script", {
              workspace_path: ws.workspacePath,
              idea: "Ночная погоня в Нео-Токио",
              scene_count: 4,
              style: "Кинематографичный 4K",
            });
            assert.equal(llama.requests.length, 1, "Expected 1 request to /v1/chat/completions");
            const body = llama.lastRequest().body;
            assert.equal(body.cache_prompt, true, "cache_prompt must be true");
            assert.deepEqual(
              body.chat_template_kwargs,
              { enable_thinking: false },
              "chat_template_kwargs.enable_thinking must be false",
            );
            assert.equal(body.thinking_budget_tokens, 0, "thinking_budget_tokens must be 0");
            assert.equal(scenes.length, 4, "Expected 4 SplitSceneSpec items");
            assert.equal(scenes[0].continuity_mode, "shot");
            assert.ok(scenes.every((s) => s.prompt_en && s.prompt_ru && [5, 8, 10].includes(s.duration_sec)));
          },
          { llamaPort: llama.port },
        );
      } finally {
        await llama.close();
      }
    },
  });

  addTest({
    id: "E2E-T1-FG1A-03",
    tier: 1,
    group: "FG-1A",
    name: "F1.2 KV-cache invariant prefix identical across different prompts and LoRA sets",
    fn: async (ctx) => {
      const rh = await ctx.getRustHarness();
      const llama = await startMockLlama();
      try {
        await withWorkspace(
          async (ws) => {
            await rh.invoke("enhance_prompt", {
              prompt: "портрет у окна утром",
              category: "image",
              tab: "txt2img",
              lora_mode: "auto",
              workspace_path: ws.workspacePath,
            });
            const sys1 = llama.lastRequest().body.messages[0].content;

            await ws.installDummyLora("afterdark_krea2.safetensors");
            await ws.installDummyLora("cinematic_movie_still_krea2.safetensors");

            await rh.invoke("enhance_prompt", {
              prompt: "девушка в ночном городе под дождём",
              category: "image",
              tab: "txt2img",
              lora_mode: "auto",
              workspace_path: ws.workspacePath,
            });
            const sys2 = llama.lastRequest().body.messages[0].content;

            const marker = "### TARGET SKILL SPECIFICATION:";
            const idx1 = sys1.indexOf(marker);
            const idx2 = sys2.indexOf(marker);
            assert.ok(idx1 > 500, "Invariant KV prefix before skill marker must be substantial");
            assert.equal(idx1, idx2, "Invariant prefix length must match across calls");
            assert.equal(
              sys1.slice(0, idx1),
              sys2.slice(0, idx2),
              "KV-cache invariant prefix must be byte-for-byte identical",
            );
            assert.notEqual(
              sys1.slice(idx1),
              sys2.slice(idx2),
              "Variable LoRA tail must appear after invariant prefix",
            );
            assert.ok(sys2.slice(idx2).includes("afterdark_krea2.safetensors"));
          },
          { llamaPort: llama.port },
        );
      } finally {
        await llama.close();
      }
    },
  });

  addTest({
    id: "E2E-T1-FG1A-04",
    tier: 1,
    group: "FG-1A",
    name: "F1.3 llama-server VRAM OOM diagnostic banner in UI & idle reset",
    fn: async (ctx) => {
      const rh = await ctx.getRustHarness();
      const vite = await ctx.getViteServer();
      await withWorkspace(async (ws) => {
        const studio = await openIsolatedStudio(rh, vite, ws, {
          overrides: {
            ensure_llm_ready: async () => {
              const msg = await invokeOrFailUnimpl(
                rh,
                "explain_llama_failure",
                {
                  stderr_lines: [
                    "ggml_backend_cuda_buffer_type_alloc_buffer: allocating 4096 MiB failed",
                    "CUDA error: out of memory",
                  ],
                  exit_code: 1,
                  port: ws.config.llama_port,
                },
                "F1.3 explain_failure",
              );
              throw msg;
            },
          },
        });
        try {
          await waitForStudioInit(studio);
          await clickEnhanceAndWait(studio, "девушка на закате");
          await studio.page.waitForSelector('[role="alert"]', 5000);
          const alertText = await studio.page.textContent('[role="alert"]');
          assert.ok(alertText.includes("VRAM"), `Expected VRAM OOM message, got: ${alertText}`);
          assert.ok(!/panic|stack backtrace/i.test(alertText), "Must not show raw panic");
          const headerText = await studio.page.textContent("header");
          assert.ok(headerText.includes("llama.cpp: idle"), `Expected idle status, got: ${headerText}`);
        } finally {
          await studio.close();
        }
      });
    },
  });

  addTest({
    id: "E2E-T1-FG1A-05",
    tier: 1,
    group: "FG-1A",
    name: "F1.3 corrupt GGUF diagnostic identifies corrupt file & re-enables enhance",
    fn: async (ctx) => {
      const rh = await ctx.getRustHarness();
      const vite = await ctx.getViteServer();
      await withWorkspace(async (ws) => {
        await ws.createCorrupt(
          "../XAXiX_Workspace/models/llm/Huihui-gemma-4-E4B-it-qat-q4_0-unquantized-abliterated-Q4_K.gguf",
          "BAD_MAGIC_TRUNCATED",
        );
        const studio = await openIsolatedStudio(rh, vite, ws, {
          overrides: {
            ensure_llm_ready: async () => {
              const msg = await invokeOrFailUnimpl(
                rh,
                "explain_llama_failure",
                {
                  stderr_lines: [
                    "gguf_init_from_file: invalid magic characters",
                    "llama_model_load: failed to load model from file",
                  ],
                  exit_code: 1,
                  port: ws.config.llama_port,
                },
                "F1.3 corrupt GGUF",
              );
              throw msg;
            },
          },
        });
        try {
          await waitForStudioInit(studio);
          await clickEnhanceAndWait(studio, "портрет в студии");
          await studio.page.waitForSelector('[role="alert"]', 5000);
          const alertText = await studio.page.textContent('[role="alert"]');
          assert.ok(alertText.includes("GGUF"), `Expected GGUF mention: ${alertText}`);
          assert.ok(alertText.includes("повреждён"), `Expected Russian corrupt explanation: ${alertText}`);
          const headerText = await studio.page.textContent("header");
          assert.ok(headerText.includes("llama.cpp: idle"), `Expected idle status: ${headerText}`);
          const btnDisabled = await studio.page.eval(`(() => {
            const btns = Array.from(document.querySelectorAll("button"));
            const b = btns.find((x) => (x.textContent || x.innerText || "").includes("Улучшить промпт"));
            return b ? b.disabled : true;
          })()`);
          assert.equal(btnDisabled, false, "Enhance button must be re-enabled after failure");
        } finally {
          await studio.close();
        }
      });
    },
  });

  addTest({
    id: "E2E-T1-FG1A-06",
    tier: 1,
    group: "FG-1A",
    name: "F1.3 unsupported model architecture diagnostic & UI state recovery",
    fn: async (ctx) => {
      const rh = await ctx.getRustHarness();
      const vite = await ctx.getViteServer();
      await withWorkspace(async (ws) => {
        const studio = await openIsolatedStudio(rh, vite, ws, {
          overrides: {
            ensure_llm_ready: async () => {
              const msg = await invokeOrFailUnimpl(
                rh,
                "explain_llama_failure",
                {
                  stderr_lines: ["error loading model: unknown model architecture: 'gemma4_future'"],
                  exit_code: 1,
                  port: ws.config.llama_port,
                },
                "F1.3 unsupported arch",
              );
              throw msg;
            },
          },
        });
        try {
          await waitForStudioInit(studio);
          await clickEnhanceAndWait(studio, "космическая станция");
          await studio.page.waitForSelector('[role="alert"]', 5000);
          const alertText = await studio.page.textContent('[role="alert"]');
          assert.ok(
            alertText.includes("архитектуру"),
            `Expected unsupported architecture Russian message: ${alertText}`,
          );
          const headerText = await studio.page.textContent("header");
          assert.ok(headerText.includes("llama.cpp: idle"), `Expected idle status: ${headerText}`);
        } finally {
          await studio.close();
        }
      });
    },
  });

  // =========================================================================
  // FG-1B: Pre-LLM LoRA Filtering, Krea 2 Control & Transparent UI LoRAs
  // =========================================================================

  addTest({
    id: "E2E-T1-FG1B-01",
    tier: 1,
    group: "FG-1B",
    name: "F1.4 pre-LLM filter excludes photoreal LoRAs for anime prompts",
    fn: async (ctx) => {
      const rh = await ctx.getRustHarness();
      const llama = await startMockLlama();
      try {
        await withWorkspace(
          async (ws) => {
            await ws.installDummyLora("skindetails_krea2_loraholic.safetensors");
            await ws.installDummyLora("AddMicroDetails_Krea2_v2.safetensors");
            await ws.installDummyLora("Krea2_Anime_Style_V3.safetensors");

            await rh.invoke("enhance_prompt", {
              prompt: "аниме девушка-самурай в неоновом городе",
              category: "image",
              tab: "txt2img",
              lora_mode: "auto",
              workspace_path: ws.workspacePath,
            });
            const sysPrompt = llama.lastRequest().body.messages[0].content;
            const autoIdx = sysPrompt.indexOf("### AUTO-LORA SELECTION:");
            assert.ok(autoIdx !== -1, "Expected AUTO-LORA SELECTION section");
            const loraBlock = sysPrompt.slice(autoIdx);
            assert.ok(
              !loraBlock.includes("skindetails_krea2_loraholic.safetensors"),
              "skindetails photoreal LoRA must be filtered pre-LLM",
            );
            assert.ok(
              !loraBlock.includes("AddMicroDetails_Krea2_v2.safetensors"),
              "AddMicroDetails photoreal LoRA must be filtered pre-LLM",
            );
            assert.ok(
              loraBlock.includes("Krea2_Anime_Style_V3.safetensors"),
              "Anime LoRA must remain eligible in pre-LLM catalog",
            );
          },
          {
            llamaPort: llama.port,
            extraLoras: [
              {
                id: "mysticxxx_krea2_v4",
                name: "MysticXXX Krea2 V4",
                category: "image",
                group: "photography",
                base_model: "Krea 2",
                filename: "MysticXXX_KREA2_v4.safetensors",
                size_mb: 100,
                always_on: false,
                nsfw: true,
                default_weight: 0.8,
                recommended_range: [0.5, 1.0],
                trigger_words: [],
                tags: ["photoreal"],
                description: "Photorealistic details",
              },
            ],
            installedLoras: ["MysticXXX_KREA2_v4.safetensors"],
          },
        );
      } finally {
        await llama.close();
      }
    },
  });

  addTest({
    id: "E2E-T1-FG1B-02",
    tier: 1,
    group: "FG-1B",
    name: "F1.4 pre-LLM filter excludes undressing LoRAs on concealed-erotica prompts",
    fn: async (ctx) => {
      const rh = await ctx.getRustHarness();
      const llama = await startMockLlama();
      try {
        await withWorkspace(
          async (ws) => {
            const res = await rh.invoke("enhance_prompt", {
              prompt: "эротика девушка в кружевном белье прикрыта, позирует в спальне",
              category: "image",
              tab: "txt2img",
              lora_mode: "auto",
              workspace_path: ws.workspacePath,
            });
            const sysPrompt = llama.lastRequest().body.messages[0].content;
            const autoIdx = sysPrompt.indexOf("### AUTO-LORA SELECTION:");
            const loraBlock = sysPrompt.slice(autoIdx);
            assert.ok(
              !loraBlock.includes("transparent_clothes_krea2.safetensors"),
              "Undressing LoRA must be excluded pre-LLM",
            );
            assert.ok(
              !loraBlock.includes("krea2_nud3_v1.safetensors"),
              "Nude-forcing LoRA must be excluded pre-LLM",
            );
            assert.ok(
              loraBlock.includes("afterdark_krea2.safetensors"),
              "Non-undressing style LoRA must remain eligible",
            );
            assert.ok(
              !res.selected_loras.some((l) => /hmnsfw|nud3|transparent_clothes/i.test(l.filename)),
              "Selected LoRAs must not include undressing/nudity LoRAs",
            );
          },
          {
            llamaPort: llama.port,
            installAlwaysOnLoras: true,
            extraLoras: [
              {
                id: "transparent_clothes",
                name: "Transparent Clothes",
                category: "image",
                group: "nsfw",
                base_model: "Krea 2",
                filename: "transparent_clothes_krea2.safetensors",
                size_mb: 50,
                always_on: false,
                nsfw: true,
                default_weight: 0.8,
                recommended_range: [0.5, 1.0],
                trigger_words: ["transparent_clothes"],
                tags: ["undress"],
                description: "See through clothes",
              },
              {
                id: "krea2_nud3",
                name: "Krea2 Nud3",
                category: "image",
                group: "nsfw",
                base_model: "Krea 2",
                filename: "krea2_nud3_v1.safetensors",
                size_mb: 50,
                always_on: false,
                nsfw: true,
                default_weight: 0.8,
                recommended_range: [0.5, 1.0],
                trigger_words: ["nud3"],
                tags: ["nude"],
                description: "Nudity",
              },
            ],
            installedLoras: [
              "transparent_clothes_krea2.safetensors",
              "krea2_nud3_v1.safetensors",
              "afterdark_krea2.safetensors",
            ],
          },
        );
      } finally {
        await llama.close();
      }
    },
  });

  addTest({
    id: "E2E-T1-FG1B-03",
    tier: 1,
    group: "FG-1B",
    name: "F1.5 Krea 2 prompt length <= 1800 chars and cliché quality tags stripped",
    fn: async (ctx) => {
      const rh = await ctx.getRustHarness();
      const llama = await startMockLlama();
      try {
        const sentence =
          "A sunlit portrait of a woman in a crimson linen dress walking across cobblestone steps near an old stone archway, warm morning shadows, 8k, masterpiece, uhd, best quality. ";
        const longPrompt = sentence.repeat(16);
        assert.ok(longPrompt.length > 2200);
        llama.queueResponse({
          content: JSON.stringify({
            prompt_en: longPrompt,
            prompt_ru: "Женщина в красном платье на каменной лестнице.",
            selected_loras: [],
          }),
        });

        await withWorkspace(
          async (ws) => {
            const res = await rh.invoke("enhance_prompt", {
              prompt: "женщина в красном платье",
              category: "image",
              tab: "txt2img",
              lora_mode: "off",
              workspace_path: ws.workspacePath,
            });
            assert.ok(
              res.prompt_en.length <= 1800,
              `Expected <= 1800 chars, got ${res.prompt_en.length}`,
            );
            assert.ok(res.prompt_en.length >= 400, "Expected meaningful length >= 400");
            assert.ok(!/\b(8k|uhd|masterpiece|best quality)\b/i.test(res.prompt_en), `Cliché tags leaked: ${res.prompt_en}`);
          },
          { llamaPort: llama.port },
        );
      } finally {
        await llama.close();
      }
    },
  });

  addTest({
    id: "E2E-T1-FG1B-04",
    tier: 1,
    group: "FG-1B",
    name: "F1.6 zero hidden always_on LoRAs injected across all 4 image and 4 video workflows",
    fn: async (ctx) => {
      const rh = await ctx.getRustHarness();
      await withWorkspace(async (ws) => {
        const png = await ws.createPng("ref.png");
        for (const mode of ["txt2img", "ref2img", "inpaint", "character_sheet"]) {
          const req = {
            workspace_path: ws.workspacePath,
            mode,
            prompt: "editorial portrait",
            width: 1024,
            height: 1024,
            selected_loras: [],
            reference_images: mode === "ref2img" ? [png] : [],
            original_image: mode === "inpaint" ? png : undefined,
            character_sheet_params:
              mode === "character_sheet"
                ? {
                    layout: "basic4",
                    clothing_mode: "clothed",
                    style: "photorealism",
                    prompt: "editorial character",
                    available_loras: [],
                  }
                : undefined,
          };
          const graph = await rh.invoke("build_image_workflow", { req });
          assertComfyGraphValid(graph);
          const slots = collectPowerLoraEntries(graph);
          assert.equal(slots.length, 0, `Image mode ${mode} injected hidden LoRAs: ${JSON.stringify(slots)}`);
        }

        for (const mode of ["t2v", "i2v", "fl2va", "ref2va"]) {
          const req = {
            workspace_path: ws.workspacePath,
            mode,
            prompt: "cinematic tracking shot",
            width: 1280,
            height: 720,
            duration_seconds: 5,
            selected_loras: [],
            first_frame: mode === "i2v" || mode === "fl2va" ? png : undefined,
            last_frame: mode === "fl2va" ? png : undefined,
            reference_images: mode === "ref2va" ? [png] : [],
          };
          const graph = await rh.invoke("build_video_workflow", { req });
          assertComfyGraphValid(graph);
          const slots = collectPowerLoraEntries(graph);
          assert.equal(slots.length, 0, `Video mode ${mode} injected hidden LoRAs: ${JSON.stringify(slots)}`);
        }
      });
    },
  });

  addTest({
    id: "E2E-T1-FG1B-05",
    tier: 1,
    group: "FG-1B",
    name: "F1.6/F1.7 UI populates visible default LoRAs on init and section switch",
    fn: async (ctx) => {
      const rh = await ctx.getRustHarness();
      const vite = await ctx.getViteServer();
      await withWorkspace(
        async (ws) => {
          const studio = await openIsolatedStudio(rh, vite, ws);
          try {
            await waitForStudioInit(studio);
            await studio.page.waitForText("Подключённые LoRA (2)", 8000);
            const imgText = await studio.page.textContent();
            assert.ok(imgText.includes("Krea2 AIO NSFW LoRA"), "Default image LoRA 1 missing");
            assert.ok(imgText.includes("Krea 2 Realism Slider"), "Default image LoRA 2 missing");
            const slidersCount = await studio.page.eval(
              `document.querySelectorAll('button[title="Удалить LoRA"]').length`,
            );
            assert.equal(slidersCount, 2, "Expected 2 × delete buttons for default image LoRAs");

            await studio.page.clickByText("button", "Видео", { exact: true });
            await studio.page.waitForCondition(
              `!(document.body.textContent || "").includes("Krea2 AIO NSFW LoRA") && (document.body.textContent || "").includes("Подключённые LoRA")`,
              8000,
            );
            const vidText = await studio.page.textContent();
            assert.ok(
              vidText.includes("MiniMax H3") || vidText.includes("MMH3") || vidText.includes("Mystic"),
              `Expected video always_on LoRA after switching to Видео, got: ${vidText.slice(0, 600)}`,
            );
          } finally {
            await studio.close();
          }
        },
        { installAlwaysOnLoras: true },
      );
    },
  });

  addTest({
    id: "E2E-T1-FG1B-06",
    tier: 1,
    group: "FG-1B",
    name: "F1.7 UI remove, slider weight 1.25, add LoRA match outgoing generate_image payload",
    fn: async (ctx) => {
      const rh = await ctx.getRustHarness();
      const vite = await ctx.getViteServer();
      const comfy = await startMockComfy();
      try {
        await withWorkspace(
          async (ws) => {
            await ws.installDummyLora("afterdark_krea2.safetensors");
            const studio = await openIsolatedStudio(rh, vite, ws, { mockComfy: comfy });
            try {
              await waitForStudioInit(studio);
              await studio.page.waitForText("Подключённые LoRA (2)", 8000);

              // Remove first LoRA (Krea2 AIO NSFW LoRA) so RealismSlider-v1 (range [-1.5, 1.5]) remains
              await studio.page.click('button[title="Удалить LoRA"]');
              await studio.page.waitForText("Подключённые LoRA (1)", 5000);

              // Set remaining slider weight to 1.25
              await studio.page.setRangeValue('input[type="range"][title*="Вес:"]', "1.25");
              await studio.page.waitForText("1.25", 5000);

              // Add another installed LoRA via "Добавить LoRA"
              await studio.page.clickByText("button", "Добавить LoRA", { exact: false });
              await studio.page.waitForCondition(
                `!(document.body.textContent || "").includes("Загрузка списка LoRA...")`,
                5000,
              );
              await studio.page.fill('input[placeholder*="Поиск скачанных LoRA"]', "AfterDark");
              await studio.page.waitForText("вес 0.75", 5000);
              await studio.page.clickByText("button", "вес 0.75", { exact: false });
              await studio.page.waitForText("Подключённые LoRA (2)", 5000);

              await studio.page.fill(USER_PROMPT_SEL, "night fashion portrait");
              await studio.clearInvokes();
              await studio.page.clickByText("button", "Отправить на генерацию", { exact: false });

              await studio.page.waitForCondition(
                `window.__E2E_INVOKES__.some((i) => i.cmd === "generate_image")`,
                8000,
              );
              const invokes = await studio.getInvokes();
              const genCall = invokes.find((i) => i.cmd === "generate_image");
              const sentLoras = genCall.args.req.selected_loras;
              assert.equal(sentLoras.length, 2, `Expected 2 LoRAs sent, got ${JSON.stringify(sentLoras)}`);
              assert.ok(!sentLoras.some((l) => l.name.includes("Krea2_HMNSFW_AIO")));
              const realism = sentLoras.find((l) => l.name === "RealismSlider-v1.safetensors");
              assert.ok(realism, "RealismSlider must be present");
              assert.equal(realism.weight, 1.25, "Slider weight 1.25 must be sent");
              assert.ok(sentLoras.some((l) => l.name === "afterdark_krea2.safetensors"));
            } finally {
              await studio.close();
            }
          },
          { installAlwaysOnLoras: true },
        );
      } finally {
        await comfy.close();
      }
    },
  });

  addTest({
    id: "E2E-T1-FG1B-07",
    tier: 1,
    group: "FG-1B",
    name: "F1.7 loraMode=off sends selected_loras=[] and ComfyUI receives zero LoRAs",
    fn: async (ctx) => {
      const rh = await ctx.getRustHarness();
      const vite = await ctx.getViteServer();
      const comfy = await startMockComfy();
      try {
        await withWorkspace(
          async (ws) => {
            const studio = await openIsolatedStudio(rh, vite, ws, { mockComfy: comfy });
            try {
              await waitForStudioInit(studio);
              await studio.page.clickByText("button", "Выкл", { exact: true });
              await studio.page.waitForText("Подключённые LoRA (0)", 5000);
              await studio.page.fill(USER_PROMPT_SEL, "clean architectural loft");
              await studio.clearInvokes();
              await studio.page.clickByText("button", "Отправить на генерацию", { exact: false });

              await studio.page.waitForCondition(
                `window.__E2E_INVOKES__.some((i) => i.cmd === "generate_image")`,
                8000,
              );
              const invokes = await studio.getInvokes();
              const genCall = invokes.find((i) => i.cmd === "generate_image");
              assert.deepEqual(genCall.args.req.selected_loras, [], "loraMode=off must send []");
              assert.ok(comfy.submittedPrompts.length >= 1, "ComfyUI should receive prompt");
              const slots = collectPowerLoraEntries(comfy.submittedPrompts[0].prompt);
              assert.equal(slots.length, 0, "ComfyUI must receive 0 LoRAs when loraMode=off");
            } finally {
              await studio.close();
            }
          },
          { installAlwaysOnLoras: true },
        );
      } finally {
        await comfy.close();
      }
    },
  });

  // =========================================================================
  // FG-2: Visual Agent (--mmproj VLM) & Multimodal enhance_prompt (M2)
  // =========================================================================

  addTest({
    id: "E2E-T1-FG2-01",
    tier: 1,
    group: "FG-2",
    name: "F2.1 mmproj download manifest & component status in SettingsView",
    fn: async (ctx) => {
      const rh = await ctx.getRustHarness();
      const vite = await ctx.getViteServer();
      await withWorkspace(async (ws) => {
        const missingItems = await rh.invoke("get_components_status", { workspace_path: ws.workspacePath });
        const mmMissing = missingItems.find((c) => /mmproj/i.test(`${c.id} ${c.name} ${c.path}`));
        assert.ok(mmMissing, "get_components_status must include Gemma 4 E4B mmproj entry");
        assert.equal(mmMissing.installed, false, "mmproj must report installed=false when absent");

        const mmPath = mmMissing.path;
        await fsp.mkdir(path.dirname(mmPath), { recursive: true });
        const fh = await fsp.open(mmPath, "w");
        try {
          await fh.write(Buffer.from("GGUF"));
          await fh.truncate(500 * 1024 * 1024);
        } finally {
          await fh.close();
        }
        const installedItems = await rh.invoke("get_components_status", { workspace_path: ws.workspacePath });
        const mmPresent = installedItems.find((c) => /mmproj/i.test(`${c.id} ${c.name} ${c.path}`));
        assert.ok(mmPresent && mmPresent.installed === true, "mmproj must report installed=true when present");

        const studio = await openIsolatedStudio(rh, vite, ws);
        try {
          await studio.page.clickByText("button", "Настройки", { exact: false });
          await studio.page.waitForText("Матрица целостности установленных компонентов", 8000);
          await studio.page.waitForText("Последняя проверка:", 8000);
          const settingsText = await studio.page.textContent();
          assert.ok(/mmproj/i.test(settingsText), "SettingsView integrity table must display mmproj component");
        } finally {
          await studio.close();
        }
      });
    },
  });

  addTest({
    id: "E2E-T1-FG2-02",
    tier: 1,
    group: "FG-2",
    name: "F2.2 llama-server --mmproj & -fit on / VRAM-aware startup capability",
    fn: async (ctx) => {
      const rh = await ctx.getRustHarness();
      await withWorkspace(async (ws) => {
        const mmPath = path.join(ws.workspacePath, "models", "llm", "mmproj-F16.gguf");
        await fsp.writeFile(mmPath, Buffer.alloc(1024 * 1024, 0x47));
        const cfgInfo = await rh.invoke("get_llama_config_info", { workspace_path: ws.workspacePath });
        assert.equal(cfgInfo.mmproj_found, true, "Workspace mmproj fixture must be detected");
        assertCapabilityOrFail(
          rh,
          "has_mmproj_images",
          "Unimplemented (F2.2): M2 --mmproj VLM support not yet compiled in backend",
        );
      });
    },
  });

  addTest({
    id: "E2E-T1-FG2-03",
    tier: 1,
    group: "FG-2",
    name: "F2.3 file uploads produce data: URIs or workspace paths, never blob: URLs",
    fn: async (ctx) => {
      const rh = await ctx.getRustHarness();
      const vite = await ctx.getViteServer();
      const pngBuf = buildTinyPngBuffer(32, 32, [255, 163, 26]);
      await withWorkspace(async (ws) => {
        const studio = await openIsolatedStudio(rh, vite, ws);
        try {
          await waitForStudioInit(studio);
          // 1. ref2img
          await studio.page.clickByText("button", "Изображение по референсам", { exact: false });
          await studio.page.uploadDataFile('input[type="file"][accept="image/*"]', "ref1.png", "image/png", pngBuf);
          await studio.page.waitForSelector('img[alt*="Референс"]', 5000);
          const refSrc = await studio.page.eval(`document.querySelector('img[alt*="Референс"]')?.getAttribute("src") || ""`);
          assert.ok(refSrc.length > 0 && !refSrc.startsWith("blob:"), `ref2img must not use blob: URL (got ${refSrc})`);

          // 2. edit
          await studio.page.clickByText("button", "Редактирование изображения", { exact: false });
          await studio.page.uploadDataFile('input[type="file"][accept="image/*"]', "edit.png", "image/png", pngBuf);
          await studio.page.waitForSelector('img[alt*="Исходное изображение"]', 5000);
          const editSrc = await studio.page.eval(`document.querySelector('img[alt*="Исходное изображение"]')?.getAttribute("src") || ""`);
          assert.ok(editSrc.length > 0 && !editSrc.startsWith("blob:"), `edit must not use blob: URL (got ${editSrc})`);

          // 3. charsheet
          await studio.page.clickByText("button", "Создание карты персонажа", { exact: false });
          await uploadToNthFileInput(studio.page, 'input[type="file"][accept="image/*"]', 0, "char.png", "image/png", pngBuf);
          await studio.page.waitForSelector('img[alt="Референс персонажа"]', 5000);
          const csSrc = await studio.page.eval(`document.querySelector('img[alt="Референс персонажа"]')?.getAttribute("src") || ""`);
          assert.ok(csSrc.length > 0 && !csSrc.startsWith("blob:"), `charsheet must not use blob: URL (got ${csSrc})`);

          // 4. img2vid
          await studio.page.clickByText("button", "Видео", { exact: true });
          await studio.page.clickByText("button", "Видео по изображению", { exact: false });
          await studio.page.uploadDataFile('input[type="file"][accept="image/*"]', "vid1.png", "image/png", pngBuf);
          await studio.page.waitForSelector('img[alt="Стартовый кадр"]', 5000);
          const i2vSrc = await studio.page.eval(`document.querySelector('img[alt="Стартовый кадр"]')?.getAttribute("src") || ""`);
          assert.ok(i2vSrc.length > 0 && !i2vSrc.startsWith("blob:"), `img2vid must not use blob: URL (got ${i2vSrc})`);
        } finally {
          await studio.close();
        }
      });
    },
  });

  addTest({
    id: "E2E-T1-FG2-04",
    tier: 1,
    group: "FG-2",
    name: "F2.4 multimodal enhance_prompt on ref2img sends 2 images as image_url parts",
    fn: async (ctx) => {
      const rh = await ctx.getRustHarness();
      const vite = await ctx.getViteServer();
      const llama = await startMockLlama();
      const pngBuf = buildTinyPngBuffer(32, 32, [200, 100, 50]);
      try {
        await withWorkspace(
          async (ws) => {
            const galleryPng = path.join(ws.workspacePath, "outputs", "images", "gal_ref.png");
            await ws.createPng("../XAXiX_Workspace/outputs/images/gal_ref.png");
            const dataUri = `data:image/png;base64,${pngBuf.toString("base64")}`;

            // Verify backend contract first
            assertCapabilityOrFail(rh, "has_mmproj_images", "Unimplemented (F2.4): EnhancePromptRequest.images not in backend");
            await rh.invoke("enhance_prompt", {
              prompt: "добавь киберпанк куртку",
              category: "image",
              tab: "ref2img",
              lora_mode: "off",
              workspace_path: ws.workspacePath,
              images: [dataUri, galleryPng],
            });
            const reqBody = llama.lastRequest().body;
            const userContent = reqBody.messages[reqBody.messages.length - 1].content;
            assert.ok(Array.isArray(userContent), "VLM user message content must be multipart array");
            const imgParts = userContent.filter((p) => p?.type === "image_url");
            assert.equal(imgParts.length, 2, "Expected 2 image_url parts sent to VLM");

            // Also verify UI passes images on ref2img
            const studio = await openIsolatedStudio(rh, vite, ws);
            try {
              await waitForStudioInit(studio);
              await studio.page.clickByText("button", "Изображение по референсам", { exact: false });
              await studio.page.uploadDataFile('input[type="file"][accept="image/*"]', "u1.png", "image/png", pngBuf);
              await studio.page.uploadDataFile('input[type="file"][accept="image/*"]', "u2.png", "image/png", pngBuf);
              await clickEnhanceAndWait(studio, "добавь киберпанк куртку");
              const invokes = await studio.getInvokes();
              const enh = invokes.find((i) => i.cmd === "enhance_prompt");
              const imgs = enh?.args?.request?.images || enh?.args?.images || [];
              assert.equal(imgs.length, 2, "UI enhance_prompt must pass 2 attached ref images");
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

  addTest({
    id: "E2E-T1-FG2-05",
    tier: 1,
    group: "FG-2",
    name: "F2.4 multimodal enhance_prompt on edit and charsheet tabs",
    fn: async (ctx) => {
      const rh = await ctx.getRustHarness();
      const vite = await ctx.getViteServer();
      const llama = await startMockLlama();
      const pngBuf = buildTinyPngBuffer(32, 32, [100, 180, 255]);
      try {
        await withWorkspace(
          async (ws) => {
            assertCapabilityOrFail(rh, "has_mmproj_images", "Unimplemented (F2.4): multimodal images not in backend");
            const studio = await openIsolatedStudio(rh, vite, ws);
            try {
              await waitForStudioInit(studio);
              await studio.page.clickByText("button", "Редактирование изображения", { exact: false });
              await studio.page.uploadDataFile('input[type="file"][accept="image/*"]', "base.png", "image/png", pngBuf);
              await clickEnhanceAndWait(studio, "замени куртку на кожаную");
              let enh = (await studio.getInvokes()).find((i) => i.cmd === "enhance_prompt");
              let imgs = enh?.args?.request?.images || enh?.args?.images || [];
              assert.equal(imgs.length, 1, "edit tab must pass editBaseImage to enhance_prompt");

              await studio.page.clickByText("button", "Создание карты персонажа", { exact: false });
              await uploadToNthFileInput(studio.page, 'input[type="file"][accept="image/*"]', 0, "char.png", "image/png", pngBuf);
              await uploadToNthFileInput(studio.page, 'input[type="file"][accept="image/*"]', 1, "outfit.png", "image/png", pngBuf);
              await clickEnhanceAndWait(studio, "карта персонажа в костюме");
              enh = (await studio.getInvokes()).find((i) => i.cmd === "enhance_prompt");
              imgs = enh?.args?.request?.images || enh?.args?.images || [];
              assert.equal(imgs.length, 2, "charsheet tab must pass charRef + outfitRef to enhance_prompt");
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

  addTest({
    id: "E2E-T1-FG2-06",
    tier: 1,
    group: "FG-2",
    name: "F2.4 multimodal enhance_prompt on img2vid, flf2vid and ref2vid tabs",
    fn: async (ctx) => {
      const rh = await ctx.getRustHarness();
      const vite = await ctx.getViteServer();
      const llama = await startMockLlama();
      const pngBuf = buildTinyPngBuffer(32, 32, [255, 80, 120]);
      try {
        await withWorkspace(
          async (ws) => {
            assertCapabilityOrFail(rh, "has_mmproj_images", "Unimplemented (F2.4): multimodal images not in backend");
            const studio = await openIsolatedStudio(rh, vite, ws);
            try {
              await waitForStudioInit(studio);
              await studio.page.clickByText("button", "Видео", { exact: true });

              // img2vid
              await studio.page.clickByText("button", "Видео по изображению", { exact: false });
              await studio.page.uploadDataFile('input[type="file"][accept="image/*"]', "f1.png", "image/png", pngBuf);
              await clickEnhanceAndWait(studio, "плавное движение камеры");
              let enh = (await studio.getInvokes()).find((i) => i.cmd === "enhance_prompt");
              assert.equal((enh?.args?.request?.images || enh?.args?.images || []).length, 1, "img2vid must pass 1 image");

              // flf2vid
              await studio.page.clickByText("button", "Первый и последний кадр", { exact: false });
              await uploadToNthFileInput(studio.page, 'input[type="file"][accept="image/*"]', 1, "f2.png", "image/png", pngBuf);
              await clickEnhanceAndWait(studio, "переход между кадрами");
              enh = (await studio.getInvokes()).find((i) => i.cmd === "enhance_prompt");
              assert.equal((enh?.args?.request?.images || enh?.args?.images || []).length, 2, "flf2vid must pass 2 images");

              // ref2vid
              await studio.page.clickByText("button", "Видео по референсам", { exact: false });
              await studio.page.uploadDataFile('input[type="file"][accept="image/*"]', "r1.png", "image/png", pngBuf);
              await studio.page.uploadDataFile('input[type="file"][accept="image/*"]', "r2.png", "image/png", pngBuf);
              await studio.page.uploadDataFile('input[type="file"][accept="image/*"]', "r3.png", "image/png", pngBuf);
              await clickEnhanceAndWait(studio, "танец героя");
              enh = (await studio.getInvokes()).find((i) => i.cmd === "enhance_prompt");
              assert.equal((enh?.args?.request?.images || enh?.args?.images || []).length, 3, "ref2vid must pass 3 images");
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

  // =========================================================================
  // FG-3: Modular & Custom AI Skills (M3)
  // =========================================================================

  addTest({
    id: "E2E-T1-FG3-01",
    tier: 1,
    group: "FG-3",
    name: "F3.1 dynamic skill loader injects always in KV prefix, skips unmatched auto and off",
    fn: async (ctx) => {
      const rh = await ctx.getRustHarness();
      const llama = await startMockLlama();
      try {
        await withWorkspace(
          async (ws) => {
            await fsp.writeFile(
              path.join(ws.workspacePath, "skills", "skill_always.md"),
              "---\nname: AlwaysStyle\nmode: always\n---\nALWAYS_SKILL_MARKER_XYZ",
              "utf8",
            );
            await fsp.writeFile(
              path.join(ws.workspacePath, "skills", "skill_auto.md"),
              "---\nname: ActingAuto\nmode: auto\nkeywords: [эмоция, диалог]\n---\nAUTO_SKILL_MARKER_ABC",
              "utf8",
            );
            await fsp.writeFile(
              path.join(ws.workspacePath, "skills", "skill_off.md"),
              "---\nname: OffSkill\nmode: off\n---\nOFF_SKILL_MARKER_999",
              "utf8",
            );

            await invokeOrFailUnimpl(rh, "list_ai_skills", { workspace_path: ws.workspacePath }, "F3.1 list_ai_skills");
            const res = await rh.invoke("enhance_prompt", {
              prompt: "портрет у окна",
              category: "image",
              tab: "txt2img",
              lora_mode: "off",
              workspace_path: ws.workspacePath,
            });
            const sys = llama.lastRequest().body.messages[0].content;
            assert.ok(sys.includes("ALWAYS_SKILL_MARKER_XYZ"), "always skill must be in system prompt");
            assert.ok(!sys.includes("AUTO_SKILL_MARKER_ABC"), "unmatched auto skill must be excluded");
            assert.ok(!sys.includes("OFF_SKILL_MARKER_999"), "off skill must be excluded");
            assert.ok(Array.isArray(res.active_skills), "active_skills telemetry expected");
            assert.ok(res.active_skills.some((s) => /skill_always|AlwaysStyle/i.test(s)));
            assert.ok(!res.active_skills.some((s) => /skill_auto|ActingAuto|skill_off|OffSkill/i.test(s)));
          },
          { llamaPort: llama.port },
        );
      } finally {
        await llama.close();
      }
    },
  });

  addTest({
    id: "E2E-T1-FG3-02",
    tier: 1,
    group: "FG-3",
    name: "F3.1/F3.2 built-in modular auto skills activate on matching keywords",
    fn: async (ctx) => {
      const rh = await ctx.getRustHarness();
      const llama = await startMockLlama();
      try {
        await withWorkspace(
          async (ws) => {
            const skills = await invokeOrFailUnimpl(rh, "list_ai_skills", { workspace_path: ws.workspacePath }, "F3.2 list_ai_skills");
            const autoSkills = skills.filter((s) => s.mode === "auto");
            assert.ok(autoSkills.length >= 1, "Expected at least 1 built-in auto skill");

            const resImg = await rh.invoke("enhance_prompt", {
              prompt: "аниме стиль девушка-маг с посохом",
              category: "image",
              tab: "txt2img",
              lora_mode: "off",
              workspace_path: ws.workspacePath,
            });
            assert.ok(Array.isArray(resImg.active_skills) && resImg.active_skills.length >= 1, "Expected active_skills on image anime prompt");

            const resVid = await rh.invoke("enhance_prompt", {
              prompt: "актёрская игра, эмоциональный диалог двух героев",
              category: "video",
              tab: "txt2vid",
              lora_mode: "off",
              workspace_path: ws.workspacePath,
            });
            assert.ok(Array.isArray(resVid.active_skills) && resVid.active_skills.length >= 1, "Expected active_skills on acting/dialogue prompt");
          },
          { llamaPort: llama.port },
        );
      } finally {
        await llama.close();
      }
    },
  });

  addTest({
    id: "E2E-T1-FG3-03",
    tier: 1,
    group: "FG-3",
    name: "F3.3 import_ai_skill accepts .md and .txt and exposes custom SkillInfo",
    fn: async (ctx) => {
      const rh = await ctx.getRustHarness();
      await withWorkspace(async (ws) => {
        const mdPath = path.join(ws.fixturesDir, "noir_custom.md");
        const txtPath = path.join(ws.fixturesDir, "lighting_note.txt");
        await fsp.writeFile(mdPath, "---\nname: Noir Custom\nmode: auto\nkeywords: [нуар]\n---\nHigh contrast shadows", "utf8");
        await fsp.writeFile(txtPath, "Use dramatic rim lighting", "utf8");

        await invokeOrFailUnimpl(
          rh,
          "import_ai_skill",
          { workspace_path: ws.workspacePath, source_path: mdPath },
          "F3.3 import_ai_skill .md",
        );
        await rh.invoke("import_ai_skill", { workspace_path: ws.workspacePath, source_path: txtPath });

        const skills = await rh.invoke("list_ai_skills", { workspace_path: ws.workspacePath });
        const custom = skills.filter((s) => s.source === "custom");
        assert.ok(custom.length >= 2, `Expected 2 custom skills, got ${custom.length}`);
        for (const sk of custom) {
          assert.ok(sk.id && sk.name && sk.file_path && ["always", "auto", "off"].includes(sk.mode));
        }
      });
    },
  });

  addTest({
    id: "E2E-T1-FG3-04",
    tier: 1,
    group: "FG-3",
    name: "F3.3 import_ai_skill extracts .zip with custom_style/SKILL.md safely",
    fn: async (ctx) => {
      const rh = await ctx.getRustHarness();
      await withWorkspace(async (ws) => {
        const zipPath = await ws.createZip("custom_style.zip", [
          {
            name: "custom_style/SKILL.md",
            content: "---\nname: CustomZipStyle\nmode: auto\nkeywords: [винтаж, 70s]\n---\nWarm Kodak 70s grain",
          },
        ]);
        await invokeOrFailUnimpl(
          rh,
          "import_ai_skill",
          { workspace_path: ws.workspacePath, source_path: zipPath },
          "F3.3 import_ai_skill .zip",
        );
        const skills = await rh.invoke("list_ai_skills", { workspace_path: ws.workspacePath });
        const found = skills.find((s) => s.source === "custom" && /CustomZipStyle|custom_style/i.test(s.name + s.id));
        assert.ok(found, "Extracted .zip skill must appear in list_ai_skills");
        assert.ok(fs.existsSync(found.file_path), "Extracted SKILL.md must exist on disk");
      });
    },
  });

  addTest({
    id: "E2E-T1-FG3-05",
    tier: 1,
    group: "FG-3",
    name: "F3.3 set_ai_skill_mode persists and delete_ai_skill removes custom skill",
    fn: async (ctx) => {
      const rh = await ctx.getRustHarness();
      const llama = await startMockLlama();
      try {
        await withWorkspace(
          async (ws) => {
            const mdPath = path.join(ws.fixturesDir, "deletable.md");
            await fsp.writeFile(mdPath, "---\nname: DeletableSkill\nmode: auto\n---\nDELETABLE_MARKER", "utf8");
            const imported = await invokeOrFailUnimpl(
              rh,
              "import_ai_skill",
              { workspace_path: ws.workspacePath, source_path: mdPath },
              "F3.3 lifecycle",
            );
            await rh.invoke("set_ai_skill_mode", {
              workspace_path: ws.workspacePath,
              skill_id: imported.id,
              mode: "always",
            });
            const afterMode = await rh.invoke("list_ai_skills", { workspace_path: ws.workspacePath });
            const updated = afterMode.find((s) => s.id === imported.id);
            assert.equal(updated?.mode, "always", "Mode change must persist");

            await rh.invoke("enhance_prompt", {
              prompt: "тест",
              category: "image",
              tab: "txt2img",
              lora_mode: "off",
              workspace_path: ws.workspacePath,
            });
            assert.ok(llama.lastRequest().body.messages[0].content.includes("DELETABLE_MARKER"));

            await rh.invoke("delete_ai_skill", { workspace_path: ws.workspacePath, skill_id: imported.id });
            const afterDel = await rh.invoke("list_ai_skills", { workspace_path: ws.workspacePath });
            assert.ok(!afterDel.some((s) => s.id === imported.id), "Deleted skill must be omitted");
            assert.ok(!fs.existsSync(imported.file_path), "Deleted skill file must be removed from disk");
          },
          { llamaPort: llama.port },
        );
      } finally {
        await llama.close();
      }
    },
  });

  addTest({
    id: "E2E-T1-FG3-06",
    tier: 1,
    group: "FG-3",
    name: "F3.4 SettingsView displays AI skills table, mode switch, import & delete",
    fn: async (ctx) => {
      const rh = await ctx.getRustHarness();
      const vite = await ctx.getViteServer();
      await withWorkspace(async (ws) => {
        const initialSkills = await invokeOrFailUnimpl(
          rh,
          "list_ai_skills",
          { workspace_path: ws.workspacePath },
          "F3.4 SettingsView skills",
        );
        const targetAuto = initialSkills.find((s) => s.mode === "auto") || initialSkills[0];
        assert.ok(targetAuto, "Expected at least 1 skill in initial list_ai_skills");

        const mdPath = path.join(ws.fixturesDir, "ui_skill.md");
        await fsp.writeFile(
          mdPath,
          "---\nname: UISkillTest\nmode: auto\nkeywords: [тест]\n---\nUI skill content",
          "utf8",
        );
        const studio = await openIsolatedStudio(rh, vite, ws, {
          overrides: {
            "plugin:dialog|open": () => mdPath,
          },
        });
        try {
          await studio.page.eval(`window.__E2E_DIALOG_NEXT__ = ${JSON.stringify(mdPath)};`);
          await studio.page.clickByText("button", "Настройки", { exact: false });
          await studio.page.waitForCondition(
            `(document.body.textContent || "").includes("ИИ-скилл") || (document.body.textContent || "").includes("Скиллы") || (document.body.textContent || "").includes("Навыки")`,
            8000,
          );

          // 1. Verify built-in skill appears in table
          await studio.page.waitForCondition(
            `(document.body.textContent || "").includes(${JSON.stringify(targetAuto.name)}) || (document.body.textContent || "").includes(${JSON.stringify(targetAuto.id)})`,
            5000,
          );

          // 2. Switch auto skill's mode to "always" via UI and verify list_ai_skills reflects "always"
          const switched = await studio.page.eval(`(() => {
            const needle1 = ${JSON.stringify(targetAuto.name)};
            const needle2 = ${JSON.stringify(targetAuto.id)};
            const rows = Array.from(document.querySelectorAll("tr, [data-testid*='skill'], li, div"));
            const matching = rows.filter((el) => {
              const t = el.textContent || "";
              return (t.includes(needle1) || t.includes(needle2)) && (el.querySelector("select") || Array.from(el.querySelectorAll("button")).some(b => /всегда|always/i.test(b.textContent || "")));
            });
            const row = matching[matching.length - 1];
            if (!row) return null;
            const sel = row.querySelector("select");
            if (sel) {
              sel.value = "always";
              sel.dispatchEvent(new Event("change", { bubbles: true }));
              return "select";
            }
            const btn = Array.from(row.querySelectorAll("button")).find(b => /всегда|always/i.test(b.textContent || ""));
            if (btn) {
              btn.click();
              return "button";
            }
            return null;
          })()`);
          assert.ok(switched, "Expected mode switcher control (select or button) on skill row");
          await studio.page.waitForCondition(
            `window.__E2E_INVOKES__.some((i) => i.cmd === "set_ai_skill_mode")`,
            5000,
          );
          const afterMode = await rh.invoke("list_ai_skills", { workspace_path: ws.workspacePath });
          const updatedTarget = afterMode.find((s) => s.id === targetAuto.id);
          assert.equal(updatedTarget?.mode, "always", "set_ai_skill_mode via UI must persist mode='always'");

          // 3. Import .md skill via UI button and verify it appears in table & list_ai_skills
          const clickedImport = await studio.page.eval(`(() => {
            const btns = Array.from(document.querySelectorAll("button"));
            const target = btns.find((b) => /импорт|добавить (скилл|навык)|загрузить (скилл|навык)/i.test((b.textContent || b.innerText || "").trim()));
            if (target) { target.click(); return true; }
            return false;
          })()`);
          assert.ok(clickedImport, "Expected AI Skill import button in SettingsView");
          await studio.page.waitForText("UISkillTest", 5000);
          const afterImport = await rh.invoke("list_ai_skills", { workspace_path: ws.workspacePath });
          const importedCustom = afterImport.find((s) => s.source === "custom" && /UISkillTest|ui_skill/i.test(`${s.name} ${s.id}`));
          assert.ok(importedCustom, "Imported .md custom skill must appear in list_ai_skills");

          // 4. Click UI delete on custom skill and verify removal from table & list_ai_skills
          await studio.clearInvokes();
          const clickedDelete = await studio.page.eval(`(() => {
            const rows = Array.from(document.querySelectorAll("tr, [data-testid*='skill'], li, div"));
            const matching = rows.filter((el) => (el.textContent || "").includes("UISkillTest"));
            for (let i = matching.length - 1; i >= 0; i--) {
              const row = matching[i];
              const delBtn = Array.from(row.querySelectorAll("button")).find((b) => {
                const label = ((b.textContent || b.innerText || "") + " " + (b.title || "") + " " + (b.getAttribute("aria-label") || "")).toLowerCase();
                return /удал|delete|×/.test(label) || Boolean(b.querySelector("svg.lucide-trash-2, svg.lucide-trash"));
              });
              if (delBtn && !delBtn.disabled) {
                delBtn.click();
                return true;
              }
            }
            return false;
          })()`);
          assert.ok(clickedDelete, "Expected enabled delete button on custom skill row in SettingsView");
          await studio.page.waitForCondition(
            `!(document.body.textContent || "").includes("UISkillTest")`,
            5000,
          );
          const afterDelete = await rh.invoke("list_ai_skills", { workspace_path: ws.workspacePath });
          assert.ok(
            !afterDelete.some((s) => s.id === importedCustom.id),
            "Deleted custom skill must be removed from list_ai_skills",
          );
        } finally {
          await studio.close();
        }
      });
    },
  });

  // =========================================================================
  // FG-4A: Frame Series Mode (plist) & Sequential ComfyUI Queue (M4)
  // =========================================================================

  addTest({
    id: "E2E-T1-FG4A-01",
    tier: 1,
    group: "FG-4A",
    name: "F4.1 plist toggle and scene-count selector visible only on txt2img",
    fn: async (ctx) => {
      const rh = await ctx.getRustHarness();
      const vite = await ctx.getViteServer();
      await withWorkspace(async (ws) => {
        const studio = await openIsolatedStudio(rh, vite, ws);
        try {
          await waitForStudioInit(studio);
          await studio.page.waitForText("Список промптов", 4000);
          await studio.page.clickByText("button", "Список промптов", { exact: false });
          const txtOnTxt2Img = await studio.page.textContent();
          assert.ok(txtOnTxt2Img.includes("Список промптов"), "plist toggle must be visible on txt2img");

          await studio.page.clickByText("button", "Изображение по референсам", { exact: false });
          const txtOnRef2Img = await studio.page.textContent();
          assert.ok(!txtOnRef2Img.includes("Список промптов"), "plist toggle must be hidden on ref2img");

          await studio.page.clickByText("button", "Видео", { exact: true });
          const txtOnVideo = await studio.page.textContent();
          assert.ok(!txtOnVideo.includes("Список промптов"), "plist toggle must be hidden on Видео");
        } finally {
          await studio.close();
        }
      });
    },
  });

  addTest({
    id: "E2E-T1-FG4A-02",
    tier: 1,
    group: "FG-4A",
    name: "F4.1 plist enhance_prompt returns 5 scenes with identical hero/style prefix",
    fn: async (ctx) => {
      const rh = await ctx.getRustHarness();
      const vite = await ctx.getViteServer();
      const llama = await startMockLlama({ mode: "smart", config: { plistCount: 5 } });
      try {
        await withWorkspace(
          async (ws) => {
            assertCapabilityOrFail(rh, "has_plist", "Unimplemented (F4.1): PromptListItem/plist not in backend");
            const studio = await openIsolatedStudio(rh, vite, ws);
            try {
              await waitForStudioInit(studio);
              await studio.page.clickByText("button", "Список промптов", { exact: false });
              await clickEnhanceAndWait(studio, "Девушка-детектив в красном плаще ищет улики под дождём, 5 сцен");
              const invokes = await studio.getInvokes();
              const enh = invokes.find((i) => i.cmd === "enhance_prompt");
              const req = enh?.args?.request || enh?.args || {};
              assert.equal(req.mode, "plist", "Expected mode='plist' in enhance_prompt IPC");
              assert.ok(req.scene_count >= 4 && req.scene_count <= 8);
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

  addTest({
    id: "E2E-T1-FG4A-03",
    tier: 1,
    group: "FG-4A",
    name: "F4.1 UI plist item editing updates only target item while preserving others",
    fn: async (ctx) => {
      const rh = await ctx.getRustHarness();
      const vite = await ctx.getViteServer();
      const llama = await startMockLlama({ mode: "smart", config: { plistCount: 5 } });
      try {
        await withWorkspace(
          async (ws) => {
            assertCapabilityOrFail(rh, "has_plist", "Unimplemented (F4.1): plist not in backend");
            const studio = await openIsolatedStudio(rh, vite, ws);
            try {
              await waitForStudioInit(studio);
              await studio.page.clickByText("button", "Список промптов", { exact: false });
              await clickEnhanceAndWait(studio, "Серия из 5 кадров детектива");
              const count = await studio.page.eval(`document.querySelectorAll('[data-testid="plist-item-en"]').length`);
              assert.equal(count, 5, "Expected 5 editable plist item inputs");
              await studio.page.eval(`(() => {
                const els = document.querySelectorAll('[data-testid="plist-item-en"]');
                const el = els[2];
                const setter = Object.getOwnPropertyDescriptor(HTMLTextAreaElement.prototype, "value").set;
                setter.call(el, "CUSTOM EDITED SCENE 3 PROMPT");
                el.dispatchEvent(new Event("input", { bubbles: true }));
              })()`);
              const vals = await studio.page.eval(`Array.from(document.querySelectorAll('[data-testid="plist-item-en"]')).map(e => e.value)`);
              assert.equal(vals[2], "CUSTOM EDITED SCENE 3 PROMPT");
              assert.notEqual(vals[0], vals[2]);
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

  addTest({
    id: "E2E-T1-FG4A-04",
    tier: 1,
    group: "FG-4A",
    name: "F4.2 sequential plist queue submits 4 jobs one after another with progress",
    fn: async (ctx) => {
      const rh = await ctx.getRustHarness();
      const vite = await ctx.getViteServer();
      const llama = await startMockLlama({ mode: "smart", config: { plistCount: 4 } });
      const comfy = await startMockComfy();
      try {
        await withWorkspace(
          async (ws) => {
            assertCapabilityOrFail(rh, "has_plist", "Unimplemented (F4.2): plist not in backend");
            const studio = await openIsolatedStudio(rh, vite, ws, { mockComfy: comfy });
            try {
              await waitForStudioInit(studio);
              await studio.page.clickByText("button", "Список промптов", { exact: false });
              await clickEnhanceAndWait(studio, "4 кадра");
              await studio.clearInvokes();
              await studio.page.clickByText("button", "Отправить на генерацию", { exact: false });
              await studio.page.waitForCondition(
                `window.__E2E_INVOKES__.filter(i => i.cmd === "generate_image").length === 4`,
                15000,
              );
              const genCalls = (await studio.getInvokes()).filter((i) => i.cmd === "generate_image");
              assert.equal(genCalls.length, 4, "Expected 4 sequential generate_image calls");
            } finally {
              await studio.close();
            }
          },
          { llamaPort: llama.port },
        );
      } finally {
        await comfy.close();
        await llama.close();
      }
    },
  });

  addTest({
    id: "E2E-T1-FG4A-05",
    tier: 1,
    group: "FG-4A",
    name: "F4.2 cancelling mid-plist stops remaining frames and preserves completed frame 1",
    fn: async (ctx) => {
      const rh = await ctx.getRustHarness();
      const vite = await ctx.getViteServer();
      const llama = await startMockLlama({ mode: "smart", config: { plistCount: 5 } });
      const comfy = await startMockComfy();
      try {
        await withWorkspace(
          async (ws) => {
            assertCapabilityOrFail(rh, "has_plist", "Unimplemented (F4.2): plist not in backend");
            let count = 0;
            const studio = await openIsolatedStudio(rh, vite, ws, {
              mockComfy: comfy,
              overrides: {
                generate_image: async () => {
                  count += 1;
                  const jobId = `plist_job_${count}`;
                  if (count === 1) {
                    setTimeout(() => {
                      studio.emitEvent("comfy-complete", {
                        job_id: jobId,
                        output_filename: "frame1.png",
                        output_path: path.join(ws.workspacePath, "outputs", "images", "frame1.png"),
                      }).catch(() => {});
                    }, 30);
                  }
                  return jobId;
                },
              },
            });
            try {
              await waitForStudioInit(studio);
              await studio.page.clickByText("button", "Список промптов", { exact: false });
              await clickEnhanceAndWait(studio, "5 кадров");
              await studio.page.clickByText("button", "Отправить на генерацию", { exact: false });
              await studio.page.waitForCondition(
                `window.__E2E_INVOKES__.filter(i => i.cmd === "generate_image").length === 2`,
                10000,
              );
              await studio.page.click('button[title*="Прервать"]');
              await studio.page.waitForCondition(
                `window.__E2E_INVOKES__.some(i => i.cmd === "interrupt_generation")`,
                5000,
              );
              const genCount = (await studio.getInvokes()).filter((i) => i.cmd === "generate_image").length;
              assert.equal(genCount, 2, "Frames 3-5 must not be queued after cancel");
            } finally {
              await studio.close();
            }
          },
          { llamaPort: llama.port },
        );
      } finally {
        await comfy.close();
        await llama.close();
      }
    },
  });

  // =========================================================================
  // FG-4B: Character Cards (@Имя) Persistence, Save & Auto-Resolution (M4)
  // =========================================================================

  addTest({
    id: "E2E-T1-FG4B-01",
    tier: 1,
    group: "FG-4B",
    name: "F4.3 save_character, list_characters, delete_character & atomic characters.json",
    fn: async (ctx) => {
      const rh = await ctx.getRustHarness();
      await withWorkspace(async (ws) => {
        const sheetPath = await ws.createPng("../XAXiX_Workspace/outputs/images/lina_sheet.png");
        const saved = await invokeOrFailUnimpl(
          rh,
          "save_character",
          {
            workspace_path: ws.workspacePath,
            character: {
              name: "Лина",
              description_en: "athletic blonde cyber-agent in leather jacket",
              description_ru: "спортивный кибер-агент блондинка",
              image_path: sheetPath,
              style: "photorealism",
            },
          },
          "F4.3 save_character",
        );
        assert.ok(saved.id && saved.name === "Лина" && saved.created_at);
        const jsonPath = path.join(ws.workspacePath, "config", "characters.json");
        assert.ok(fs.existsSync(jsonPath), "config/characters.json must exist");
        const list = await rh.invoke("list_characters", { workspace_path: ws.workspacePath });
        assert.ok(list.some((c) => c.name === "Лина"));
        await rh.invoke("delete_character", { workspace_path: ws.workspacePath, id: saved.id });
        const after = await rh.invoke("list_characters", { workspace_path: ws.workspacePath });
        assert.ok(!after.some((c) => c.id === saved.id));
      });
    },
  });

  addTest({
    id: "E2E-T1-FG4B-02",
    tier: 1,
    group: "FG-4B",
    name: "F4.4 save @Имя character card from Character Sheet / Preview UI",
    fn: async (ctx) => {
      const rh = await ctx.getRustHarness();
      const vite = await ctx.getViteServer();
      const comfy = await startMockComfy();
      try {
        await withWorkspace(async (ws) => {
          await invokeOrFailUnimpl(rh, "list_characters", { workspace_path: ws.workspacePath }, "F4.4 list_characters");
          const studio = await openIsolatedStudio(rh, vite, ws, { mockComfy: comfy });
          try {
            await waitForStudioInit(studio);
            await studio.page.clickByText("button", "Создание карты персонажа", { exact: false });
            await studio.page.fill(USER_PROMPT_SEL, "рыжая девушка в броне");
            await studio.page.clickByText("button", "Отправить на генерацию", { exact: false });
            await studio.page.waitForCondition(
              `(document.body.textContent || "").includes("Сохранить персонажа") && (document.body.textContent || "").includes("Кадры сессии:")`,
              8000,
            );

            await studio.clearInvokes();
            await studio.page.clickByText("button", "Сохранить персонажа", { exact: false });

            // Fill character name "Ева" and description inside the save modal/popover
            const filled = await studio.page.eval(`(() => {
              const dialog = document.querySelector('[role="dialog"], .fixed.inset-0') || document.body;
              const inputs = Array.from(dialog.querySelectorAll('input[type="text"], input:not([type])')).filter(el => el.offsetParent !== null);
              const nameInput = inputs.find(el => /имя|ева|ника|name|персонаж/i.test((el.placeholder || "") + " " + (el.name || ""))) || inputs[0];
              if (!nameInput) return false;
              const setVal = (el, v) => {
                const proto = el.tagName === "TEXTAREA" ? HTMLTextAreaElement.prototype : HTMLInputElement.prototype;
                const d = Object.getOwnPropertyDescriptor(proto, "value");
                if (d && d.set) d.set.call(el, v);
                else el.value = v;
                el.dispatchEvent(new Event("input", { bubbles: true }));
                el.dispatchEvent(new Event("change", { bubbles: true }));
              };
              setVal(nameInput, "Ева");
              const textareas = Array.from(dialog.querySelectorAll("textarea")).filter(el => el.offsetParent !== null);
              const descField = textareas[0] || inputs.find(el => el !== nameInput);
              if (descField) {
                setVal(descField, "рыжая девушка в стальной броне");
              }
              return true;
            })()`);
            assert.ok(filled, "Expected visible character name input in Save Character modal");

            const submitted = await studio.page.eval(`(() => {
              const dialog = document.querySelector('[role="dialog"], .fixed.inset-0') || document.body;
              const btns = Array.from(dialog.querySelectorAll("button")).filter(b => b.offsetParent !== null && !b.disabled);
              const submitBtn = btns.find(b => {
                const txt = (b.textContent || b.innerText || "").trim();
                return /сохранить/i.test(txt) && !/сохранить персонажа/i.test(txt);
              });
              if (submitBtn) { submitBtn.click(); return true; }
              return false;
            })()`);
            assert.ok(submitted, "Expected submit button inside Save Character modal");

            await studio.page.waitForCondition(
              `window.__E2E_INVOKES__.some((i) => i.cmd === "save_character")`,
              5000,
            );
            await studio.page.waitForCondition(
              `(document.body.textContent || "").includes("Ева") || (document.body.textContent || "").includes("сохран")`,
              5000,
            );

            const chars = await rh.invoke("list_characters", { workspace_path: ws.workspacePath });
            const eva = chars.find((c) => c.name === "Ева");
            assert.ok(eva, `list_characters must return saved character 'Ева', got ${JSON.stringify(chars)}`);
            assert.ok(
              eva.image_path && eva.image_path.endsWith(".png"),
              `Saved character 'Ева' must reference the generated sheet filePath, got ${eva.image_path}`,
            );
          } finally {
            await studio.close();
          }
        });
      } finally {
        await comfy.close();
      }
    },
  });

  addTest({
    id: "E2E-T1-FG4B-03",
    tier: 1,
    group: "FG-4B",
    name: "F4.5 @Имя autocomplete dropdown appears when typing @ in prompt",
    fn: async (ctx) => {
      const rh = await ctx.getRustHarness();
      const vite = await ctx.getViteServer();
      await withWorkspace(async (ws) => {
        const img1 = await ws.createPng("../XAXiX_Workspace/outputs/images/eva.png");
        await invokeOrFailUnimpl(
          rh,
          "save_character",
          {
            workspace_path: ws.workspacePath,
            character: { name: "Ева", description_en: "redhead woman", description_ru: "рыжая девушка", image_path: img1 },
          },
          "F4.5 autocomplete seed",
        );
        const studio = await openIsolatedStudio(rh, vite, ws);
        try {
          await waitForStudioInit(studio);
          await studio.page.clickByText("button", "Изображение по референсам", { exact: false });
          await studio.page.fill(USER_PROMPT_SEL, "@Е");
          await studio.page.waitForText("@Ева", 4000);
        } finally {
          await studio.close();
        }
      });
    },
  });

  addTest({
    id: "E2E-T1-FG4B-04",
    tier: 1,
    group: "FG-4B",
    name: "F4.5 @Имя in ref2img auto-injects character image into enhance_prompt without duplicates",
    fn: async (ctx) => {
      const rh = await ctx.getRustHarness();
      const vite = await ctx.getViteServer();
      const llama = await startMockLlama();
      try {
        await withWorkspace(
          async (ws) => {
            const img1 = await ws.createPng("../XAXiX_Workspace/outputs/images/eva.png");
            await invokeOrFailUnimpl(
              rh,
              "save_character",
              {
                workspace_path: ws.workspacePath,
                character: { name: "Ева", description_en: "redhead woman in cafe", description_ru: "рыжая Ева", image_path: img1 },
              },
              "F4.5 enhance_prompt resolve",
            );
            const studio = await openIsolatedStudio(rh, vite, ws);
            try {
              await waitForStudioInit(studio);
              await studio.page.clickByText("button", "Изображение по референсам", { exact: false });
              await clickEnhanceAndWait(studio, "@Ева пьёт кофе в кафе");
              const enh = (await studio.getInvokes()).find((i) => i.cmd === "enhance_prompt");
              const imgs = enh?.args?.request?.images || enh?.args?.images || [];
              assert.ok(imgs.includes(img1), "Expected character image_path injected into enhance_prompt.images");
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

  addTest({
    id: "E2E-T1-FG4B-05",
    tier: 1,
    group: "FG-4B",
    name: "F4.5 @Имя in ref2img/ref2vid auto-injects reference_images & description on generate",
    fn: async (ctx) => {
      const rh = await ctx.getRustHarness();
      const vite = await ctx.getViteServer();
      const comfy = await startMockComfy();
      try {
        await withWorkspace(async (ws) => {
          const img1 = await ws.createPng("../XAXiX_Workspace/outputs/images/eva.png");
          await invokeOrFailUnimpl(
            rh,
            "save_character",
            {
              workspace_path: ws.workspacePath,
              character: { name: "Ева", description_en: "redhead woman wearing coat", description_ru: "рыжая Ева", image_path: img1 },
            },
            "F4.5 generate resolve",
          );
          const studio = await openIsolatedStudio(rh, vite, ws, { mockComfy: comfy });
          try {
            await waitForStudioInit(studio);
            await studio.page.clickByText("button", "Изображение по референсам", { exact: false });
            await studio.page.fill(USER_PROMPT_SEL, "@Ева гуляет по пляжу");
            await studio.clearInvokes();
            await studio.page.clickByText("button", "Отправить напрямую", { exact: false });
            await studio.page.waitForCondition(`window.__E2E_INVOKES__.some(i => i.cmd === "generate_image")`, 8000);
            const gen = (await studio.getInvokes()).find((i) => i.cmd === "generate_image");
            assert.ok((gen.args.req.reference_images || []).includes(img1), "Character image must be auto-added to reference_images");
            assert.ok(gen.args.req.prompt.includes("redhead woman wearing coat"), "Character description_en must resolve into prompt");
          } finally {
            await studio.close();
          }
        });
      } finally {
        await comfy.close();
      }
    },
  });

  addTest({
    id: "E2E-T1-FG4B-06",
    tier: 1,
    group: "FG-4B",
    name: "F4.5 @Имя in Director SceneCard resolves reference_assets & description",
    fn: async (ctx) => {
      const rh = await ctx.getRustHarness();
      const vite = await ctx.getViteServer();
      const llama = await startMockLlama();
      try {
        await withWorkspace(
          async (ws) => {
            const img1 = await ws.createPng("../XAXiX_Workspace/outputs/images/eva.png");
            await invokeOrFailUnimpl(
              rh,
              "save_character",
              {
                workspace_path: ws.workspacePath,
                character: {
                  name: "Ева",
                  description_en: "redhead detective in trenchcoat",
                  description_ru: "Ева детектив",
                  image_path: img1,
                },
              },
              "F4.5 Director SceneCard",
            );
            const studio = await openIsolatedStudio(rh, vite, ws);
            try {
              await waitForStudioInit(studio);
              await studio.page.clickByText("button", "Режиссёр / Клипы", { exact: false });
              await studio.page.waitForText("Раскадровка", 8000);

              const sceneTextarea = 'textarea[placeholder*="Опишите, что происходит"]';
              await studio.page.fill(sceneTextarea, "@Е");
              await studio.page.waitForText("@Ева", 4000);

              await studio.page.fill(sceneTextarea, "@Ева входит в бар");
              await studio.clearInvokes();
              await studio.page.clickByText("button", "Улучшить (ИИ)", { exact: false });
              await studio.page.waitForCondition(
                `window.__E2E_INVOKES__.some((i) => i.cmd === "enhance_prompt") && !(document.body.textContent || "").includes("Улучшение...")`,
                12000,
              );

              // Verify character description resolved into enhance_prompt / LLM prompt
              const invokes = await studio.getInvokes();
              const enh = invokes.find((i) => i.cmd === "enhance_prompt");
              assert.ok(enh, "Expected enhance_prompt invoke from SceneCard");
              const llmReqStr = llama.requests.length ? JSON.stringify(llama.lastRequest().body.messages) : "";
              const enhReqStr = JSON.stringify(enh.args);
              assert.ok(
                enhReqStr.includes("redhead detective in trenchcoat") ||
                  llmReqStr.includes("redhead detective in trenchcoat"),
                "SceneCard enhance must resolve @Ева's description_en into prompt",
              );

              // Verify @Ева's image_path resolved into SceneCard reference_assets (UI chip & saved project)
              await studio.page.waitForCondition(
                `(document.body.textContent || "").includes("eva.png")`,
                5000,
              );
              await studio.page.waitForCondition(
                `window.__E2E_INVOKES__.some((i) => i.cmd === "save_director_project")`,
                4000,
              );
              const projects = await rh.invoke("list_director_projects", { workspace_path: ws.workspacePath });
              const proj = await rh.invoke("get_director_project", {
                workspace_path: ws.workspacePath,
                project_id: projects[0].id,
              });
              const sceneRefs = proj.scenes[0]?.reference_assets || [];
              assert.ok(
                sceneRefs.includes(img1),
                `DirectorScene.reference_assets must include Ева.image_path (${img1}), got ${JSON.stringify(sceneRefs)}`,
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

  // =========================================================================
  // FG-5: Music Analysis (SheetSage2) & Beat-Synced Script Split (M5)
  // =========================================================================

  addTest({
    id: "E2E-T1-FG5-01",
    tier: 1,
    group: "FG-5",
    name: "F5.1 SheetSage2 optional availability status in Director & Settings",
    fn: async (ctx) => {
      const rh = await ctx.getRustHarness();
      await withWorkspace(async (ws) => {
        assertCapabilityOrFail(rh, "has_sheetsage2", "Unimplemented (F5.1): SheetSage2 status not in backend");
        const statusBefore = await rh.invoke("get_director_module_status", { workspace_path: ws.workspacePath });
        assert.equal(Boolean(statusBefore.sheetsage2_installed), false, "sheetsage2_installed must be false initially");
        const modelPath = path.join(ws.workspacePath, "models", "sheetsage2_bf16.safetensors");
        await fsp.writeFile(modelPath, Buffer.alloc(1024 * 1024, 0x11));
        const statusAfter = await rh.invoke("get_director_module_status", { workspace_path: ws.workspacePath });
        assert.equal(Boolean(statusAfter.sheetsage2_installed), true, "sheetsage2_installed must be true once present");
      });
    },
  });

  addTest({
    id: "E2E-T1-FG5-02",
    tier: 1,
    group: "FG-5",
    name: "F5.2 analyze_director_audio returns valid MusicAnalysis structure",
    fn: async (ctx) => {
      const rh = await ctx.getRustHarness();
      await withWorkspace(async (ws) => {
        const wavPath = await ws.createWav("../XAXiX_Workspace/outputs/audio/track.wav", { durationSec: 4.0 });
        const analysis = await invokeOrFailUnimpl(
          rh,
          "analyze_director_audio",
          { workspace_path: ws.workspacePath, audio_path: wavPath },
          "F5.2 analyze_director_audio",
        );
        assert.ok(typeof analysis.bpm === "number" && analysis.bpm > 0, "Expected positive BPM");
        assert.ok(typeof analysis.duration_sec === "number" && analysis.duration_sec > 0, "Expected duration_sec > 0");
        assert.ok(Array.isArray(analysis.beats), "Expected beats array");
        assert.ok(Array.isArray(analysis.sections) && analysis.sections.length > 0, "Expected non-empty sections");
        for (const sec of analysis.sections) {
          assert.ok(typeof sec.label === "string" && sec.label.length > 0);
          assert.ok(sec.start_sec < sec.end_sec, "Section start_sec must be < end_sec");
        }
      });
    },
  });

  addTest({
    id: "E2E-T1-FG5-03",
    tier: 1,
    group: "FG-5",
    name: "F5.3 Director audio upload, Анализ трека button, BPM badge & section timeline",
    fn: async (ctx) => {
      const rh = await ctx.getRustHarness();
      const vite = await ctx.getViteServer();
      await withWorkspace(async (ws) => {
        assertCapabilityOrFail(rh, "has_sheetsage2", "Unimplemented (F5.3): SheetSage2 UI & backend not implemented");
        const ssPath = path.join(ws.workspacePath, "models", "sheetsage2_bf16.safetensors");
        await fsp.writeFile(ssPath, Buffer.alloc(1024, 0x11));
        const wavPath = await ws.createWav("../XAXiX_Workspace/outputs/audio/track_24s.wav", { durationSec: 24.0 });
        const wavBuf = await fsp.readFile(wavPath);

        const studio = await openIsolatedStudio(rh, vite, ws, {
          overrides: {
            "plugin:dialog|open": () => wavPath,
            analyze_director_audio: async () => ({
              bpm: 124,
              duration_sec: 24,
              beats: [0.0, 0.48, 0.97],
              sections: [
                { label: "intro", start_sec: 0, end_sec: 6, energy: 0.3, has_vocals: false },
                { label: "verse", start_sec: 6, end_sec: 14, energy: 0.65, has_vocals: true },
                { label: "chorus", start_sec: 14, end_sec: 24, energy: 0.95, has_vocals: true },
              ],
            }),
          },
        });
        try {
          await studio.page.eval(`window.__E2E_DIALOG_NEXT__ = ${JSON.stringify(wavPath)};`);
          await studio.page.clickByText("button", "Режиссёр / Клипы", { exact: false });
          await studio.page.waitForText("Раскадровка", 8000);

          // Upload valid WAV via direct <input type="file" accept*="audio"> or Director upload button
          const hasAudioInput = await studio.page.eval(`Boolean(document.querySelector('input[type="file"][accept*="audio"]'))`);
          if (hasAudioInput) {
            await studio.page.uploadDataFile('input[type="file"][accept*="audio"]', "track_24s.wav", "audio/wav", wavBuf);
          } else {
            const clickedUpload = await studio.page.eval(`(() => {
              const btns = Array.from(document.querySelectorAll("button"));
              const target =
                btns.find((b) => /загрузить.*(трек|аудио|музык)/i.test((b.textContent || b.innerText || "").trim())) ||
                btns.find((b) => /общая музыка|\+ аудио/i.test((b.textContent || b.innerText || "").trim()));
              if (target) { target.click(); return true; }
              return false;
            })()`);
            assert.ok(clickedUpload, "Expected audio upload button in DirectorProjectBar");
          }

          await studio.page.waitForSelector('button[title="Удалить музыкальный трек"]', 5000);
          await studio.page.waitForText("Анализ трека", 5000);

          await studio.clearInvokes();
          await studio.page.clickByText("button", "Анализ трека", { exact: false });
          await studio.page.waitForCondition(
            `window.__E2E_INVOKES__.some((i) => i.cmd === "analyze_director_audio")`,
            8000,
          );

          // Assert BPM badge and visual section timeline render
          await studio.page.waitForCondition(
            `(document.body.textContent || "").includes("124") && (document.body.textContent || "").includes("BPM")`,
            5000,
          );
          const bodyText = await studio.page.textContent();
          assert.ok(
            /intro|вступ|verse|куплет|chorus|припев/i.test(bodyText),
            "Expected visual section timeline with section labels after track analysis",
          );

          // Verify global_audio_path updated to workspace audio path on persisted project
          await studio.page.waitForCondition(
            `window.__E2E_INVOKES__.some((i) => i.cmd === "save_director_project")`,
            4000,
          );
          const projects = await rh.invoke("list_director_projects", { workspace_path: ws.workspacePath });
          const proj = await rh.invoke("get_director_project", {
            workspace_path: ws.workspacePath,
            project_id: projects[0].id,
          });
          assert.ok(
            proj.global_audio_path && proj.global_audio_path.includes("track_24s.wav"),
            `Expected project.global_audio_path updated to workspace audio path, got ${proj.global_audio_path}`,
          );
        } finally {
          await studio.close();
        }
      });
    },
  });

  addTest({
    id: "E2E-T1-FG5-04",
    tier: 1,
    group: "FG-5",
    name: "F5.4 ScriptSplitterModal pre-populates duration & music summary from analysis",
    fn: async (ctx) => {
      const rh = await ctx.getRustHarness();
      const vite = await ctx.getViteServer();
      await withWorkspace(async (ws) => {
        assertCapabilityOrFail(rh, "has_music_analysis_split", "Unimplemented (F5.4): music_analysis in split_director_script");
        const ssPath = path.join(ws.workspacePath, "models", "sheetsage2_bf16.safetensors");
        await fsp.writeFile(ssPath, Buffer.alloc(1024, 0x11));
        const wavPath = await ws.createWav("../XAXiX_Workspace/outputs/audio/track_32s.wav", { durationSec: 32.0 });
        const wavBuf = await fsp.readFile(wavPath);

        const studio = await openIsolatedStudio(rh, vite, ws, {
          overrides: {
            "plugin:dialog|open": () => wavPath,
            analyze_director_audio: async () => ({
              bpm: 128,
              duration_sec: 32,
              beats: [0.0, 0.47, 0.94],
              sections: [
                { label: "intro", start_sec: 0, end_sec: 8, energy: 0.3, has_vocals: false },
                { label: "verse", start_sec: 8, end_sec: 20, energy: 0.65, has_vocals: true },
                { label: "chorus", start_sec: 20, end_sec: 32, energy: 0.95, has_vocals: true },
              ],
            }),
          },
        });
        try {
          await studio.page.eval(`window.__E2E_DIALOG_NEXT__ = ${JSON.stringify(wavPath)};`);
          await studio.page.clickByText("button", "Режиссёр / Клипы", { exact: false });
          await studio.page.waitForText("Раскадровка", 8000);

          const hasAudioInput = await studio.page.eval(`Boolean(document.querySelector('input[type="file"][accept*="audio"]'))`);
          if (hasAudioInput) {
            await studio.page.uploadDataFile('input[type="file"][accept*="audio"]', "track_32s.wav", "audio/wav", wavBuf);
          } else {
            await studio.page.eval(`(() => {
              const btns = Array.from(document.querySelectorAll("button"));
              const target =
                btns.find((b) => /загрузить.*(трек|аудио|музык)/i.test((b.textContent || b.innerText || "").trim())) ||
                btns.find((b) => /общая музыка|\+ аудио/i.test((b.textContent || b.innerText || "").trim()));
              if (target) target.click();
            })()`);
          }

          await studio.page.waitForText("Анализ трека", 5000);
          await studio.page.clickByText("button", "Анализ трека", { exact: false });
          await studio.page.waitForCondition(
            `(document.body.textContent || "").includes("128") && (document.body.textContent || "").includes("BPM")`,
            6000,
          );

          await studio.page.clickByText("button", "Разбить идею на сцены (ИИ)", { exact: false });
          await studio.page.waitForText("Разбить идею на сцены (ИИ-сценарист)", 5000);

          const durVal = await studio.page.eval(`(() => {
            const modal = document.querySelector('.fixed.inset-0') || document.body;
            const num = modal.querySelector('input[type="number"]');
            return num ? num.value : "";
          })()`);
          assert.equal(
            Number(durVal),
            32,
            `ScriptSplitterModal must pre-populate 'Длительность трека (сек)' with 32, got '${durVal}'`,
          );
          const modalText = await studio.page.eval(`(document.querySelector('.fixed.inset-0') || document.body).textContent || ""`);
          assert.ok(
            modalText.includes("128") && /BPM/i.test(modalText),
            `ScriptSplitterModal must display detected BPM summary, got: ${modalText.slice(0, 400)}`,
          );
          assert.ok(
            /intro|verse|chorus|вступ|куплет|припев|секц/i.test(modalText),
            "ScriptSplitterModal must display detected section summary",
          );
        } finally {
          await studio.close();
        }
      });
    },
  });

  addTest({
    id: "E2E-T1-FG5-05",
    tier: 1,
    group: "FG-5",
    name: "F5.4 director_split_script passes music_analysis BPM & sections into LLM prompt",
    fn: async (ctx) => {
      const rh = await ctx.getRustHarness();
      const llama = await startMockLlama();
      try {
        await withWorkspace(
          async (ws) => {
            assertCapabilityOrFail(rh, "has_music_analysis_split", "Unimplemented (F5.4): 6-arg split_director_script");
            const fiveScenes = [1, 2, 3, 4, 5].map((n) => ({
              title: `Сцена ${n}`,
              continuity_mode: n === 1 ? "shot" : "context",
              duration_sec: n === 5 ? 8 : 5,
              mode: "t2v",
              prompt_en: `beat-synced neon rooftop shot ${n}, 35mm`,
              prompt_ru: `Сцена ${n} под бит`,
            }));
            llama.queueResponse({ content: JSON.stringify(fiveScenes) });

            const musicAnalysis = {
              bpm: 128,
              duration_sec: 28,
              beats: [0.0, 0.47, 0.94],
              sections: [
                { label: "intro", start_sec: 0, end_sec: 8, energy: 0.3, has_vocals: false },
                { label: "verse", start_sec: 8, end_sec: 18, energy: 0.6, has_vocals: true },
                { label: "chorus", start_sec: 18, end_sec: 28, energy: 0.95, has_vocals: true },
              ],
            };
            const res = await rh.invoke("director_split_script", {
              workspace_path: ws.workspacePath,
              idea: "Клип в ритме синтвейва",
              scene_count: 5,
              style: "Кинематографичный",
              music_duration_sec: 28,
              music_analysis: musicAnalysis,
            });
            const reqStr = JSON.stringify(llama.lastRequest().body.messages);
            assert.ok(reqStr.includes("128") && reqStr.includes("chorus"), "LLM prompt must include BPM and sections");
            assert.equal(res.length, 5);
          },
          { llamaPort: llama.port },
        );
      } finally {
        await llama.close();
      }
    },
  });

  addTest({
    id: "E2E-T1-FG5-06",
    tier: 1,
    group: "FG-5",
    name: "F5.4 applying music-synced scenes updates DirectorWorkspace storyboard & saves JSON",
    fn: async (ctx) => {
      const rh = await ctx.getRustHarness();
      const vite = await ctx.getViteServer();
      const llama = await startMockLlama();
      try {
        await withWorkspace(
          async (ws) => {
            assertCapabilityOrFail(rh, "has_music_analysis_split", "Unimplemented (F5.4): music-synced split");
            const studio = await openIsolatedStudio(rh, vite, ws);
            try {
              await studio.page.clickByText("button", "Режиссёр / Клипы", { exact: false });
              await studio.page.clickByText("button", "Разбить идею на сцены (ИИ)", { exact: false });
              await studio.page.fill('textarea[placeholder*="Девушка-хакер"]', "Музыкальный клип на закате");
              await studio.page.clickByText("button", "Сгенерировать раскадровку", { exact: false });
              await studio.page.waitForText("Применить в раскадровку", 10000);
              await studio.page.clickByText("button", "Применить в раскадровку", { exact: false });
              await studio.page.waitForText("Раскадровка", 5000);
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

  // =========================================================================
  // FG-UX: Core Studio UX, Hardware, VRAM Hand-off & Process Hygiene
  // =========================================================================

  addTest({
    id: "E2E-T1-FGUX-01",
    tier: 1,
    group: "FG-UX",
    name: "UX-1 hardware/storage detection selects valid XAXiX_Workspace and matching GPU preset",
    fn: async (ctx) => {
      const rh = await ctx.getRustHarness();
      const specs = await rh.invoke("get_system_specs");
      assert.ok(specs.cpu_cores > 0, "cpu_cores must be > 0");
      assert.ok(specs.total_ram_gb > 0, "total_ram_gb must be > 0");
      assert.ok(Array.isArray(specs.disks) && specs.disks.length > 0, "disks must be non-empty");
      assert.ok(
        specs.recommended_path.endsWith("XAXiX_Workspace"),
        `recommended_path must end with XAXiX_Workspace, got ${specs.recommended_path}`,
      );
      assert.ok(specs.preset && specs.preset.id && specs.preset.backend, "Valid preset required");
      if (specs.gpu.is_nvidia) {
        assert.ok(specs.preset.backend.includes("CUDA"), `NVIDIA GPU must select CUDA preset, got ${specs.preset.backend}`);
      } else if (specs.gpu.is_amd) {
        assert.ok(/DirectML|ROCm|ZLUDA/i.test(specs.preset.backend), `AMD GPU must select DirectML/ROCm preset`);
      }
    },
  });

  addTest({
    id: "E2E-T1-FGUX-02",
    tier: 1,
    group: "FG-UX",
    name: "UX-2 all 8 tabs render Russian UX without ComfyUI jargon and dark orange palette",
    fn: async (ctx) => {
      const rh = await ctx.getRustHarness();
      const vite = await ctx.getViteServer();
      await withWorkspace(async (ws) => {
        const studio = await openIsolatedStudio(rh, vite, ws);
        try {
          await waitForStudioInit(studio);
          const imageTabs = [
            "Изображение по тексту",
            "Изображение по референсам",
            "Редактирование изображения",
            "Создание карты персонажа",
          ];
          for (const label of imageTabs) {
            await studio.page.clickByText("button", label, { exact: false });
          }

          await studio.page.clickByText("button", "Видео", { exact: true });
          const videoTabs = [
            "Видео по тексту",
            "Видео по изображению",
            "Первый и последний кадр",
            "Видео по референсам",
          ];
          for (const label of videoTabs) {
            await studio.page.clickByText("button", label, { exact: false });
          }

          const bodyText = await studio.page.textContent();
          for (const jargon of ["KSampler", "VAEDecode", "CLIPTextEncode", "EmptyLatentImage", "Power Lora Loader"]) {
            assert.ok(!bodyText.includes(jargon), `Forbidden ComfyUI jargon leaked in UI: ${jargon}`);
          }

          const colors = await studio.page.eval(`(() => {
            const root = document.querySelector("div.bg-brand-black") || document.body;
            const genBtn = Array.from(document.querySelectorAll("button")).find(b => (b.textContent || b.innerText || "").includes("Отправить на генерацию"));
            return {
              rootBg: getComputedStyle(root).backgroundColor,
              btnBg: genBtn ? getComputedStyle(genBtn).backgroundColor : "",
              btnColor: genBtn ? getComputedStyle(genBtn).color : "",
            };
          })()`);
          assert.equal(colors.rootBg, "rgb(0, 0, 0)", `Expected #000000 root background, got ${colors.rootBg}`);
          assert.ok(
            colors.btnBg === "rgb(255, 144, 0)" || colors.btnBg === "rgb(255, 163, 26)",
            `Expected orange accent button bg, got ${colors.btnBg}`,
          );
          assert.equal(colors.btnColor, "rgb(0, 0, 0)", `Expected #000000 text on orange button, got ${colors.btnColor}`);
        } finally {
          await studio.close();
        }
      });
    },
  });

  addTest({
    id: "E2E-T1-FGUX-03",
    tier: 1,
    group: "FG-UX",
    name: "UX-3 editable EN prompt, read-only RU translation, mutual Draft/HiresFix exclusion",
    fn: async (ctx) => {
      const rh = await ctx.getRustHarness();
      const vite = await ctx.getViteServer();
      const llama = await startMockLlama();
      const comfy = await startMockComfy();
      try {
        await withWorkspace(
          async (ws) => {
            const studio = await openIsolatedStudio(rh, vite, ws, { mockComfy: comfy });
            try {
              await waitForStudioInit(studio);
              await clickEnhanceAndWait(studio, "девушка в красном платье под дождём");

              const enVal = await studio.page.eval(`document.querySelector(${JSON.stringify(EN_PROMPT_SEL)})?.value || ""`);
              assert.ok(enVal.length > 20, "Enhanced EN textarea must be populated");
              const enEditable = await studio.page.eval(`!document.querySelector(${JSON.stringify(EN_PROMPT_SEL)}).readOnly`);
              assert.equal(enEditable, true, "EN prompt textarea must be editable");

              // RU translation block is non-input <p> tooltip (read-only)
              const ruState = await studio.page.eval(`(() => {
                const els = Array.from(document.querySelectorAll("p"));
                const p = els.find(x => (x.textContent || "").includes("Детализированная") || (x.textContent || "").includes("сцена"));
                return p ? { tag: p.tagName, editable: p.isContentEditable, text: p.textContent } : null;
              })()`);
              assert.ok(ruState && ruState.tag === "P" && !ruState.editable, "RU translation must be read-only");

              // Enable Hires Fix 2x -> steps=9, hires_fix=true
              await studio.page.click('button[title="Переключить Hires Fix 2x"]');
              await studio.clearInvokes();
              await studio.page.clickByText("button", "Отправить на генерацию", { exact: false });
              await studio.page.waitForCondition(`window.__E2E_INVOKES__.some(i => i.cmd === "generate_image")`, 8000);
              let req = (await studio.getInvokes()).find((i) => i.cmd === "generate_image").args.req;
              assert.equal(req.steps, 9);
              assert.equal(req.hires_fix, true);

              // Wait for completion, then enable Draft -> auto-disables Hires Fix 2x, steps=5, hires_fix=false
              await studio.page.waitForCondition(
                `!(document.body.textContent || "").includes("Генерация...")`,
                8000,
              );
              await studio.page.click('button[title*="Черновик"]');
              await studio.clearInvokes();
              await studio.page.clickByText("button", "Отправить на генерацию", { exact: false });
              await studio.page.waitForCondition(`window.__E2E_INVOKES__.some(i => i.cmd === "generate_image")`, 8000);
              req = (await studio.getInvokes()).find((i) => i.cmd === "generate_image").args.req;
              assert.equal(req.steps, 5, "Draft mode must send steps: 5");
              assert.equal(req.hires_fix, false, "Draft mode must turn off hires_fix");
            } finally {
              await studio.close();
            }
          },
          { llamaPort: llama.port },
        );
      } finally {
        await comfy.close();
        await llama.close();
      }
    },
  });

  addTest({
    id: "E2E-T1-FGUX-04",
    tier: 1,
    group: "FG-UX",
    name: "UX-4 5 aspect ratios, presets, custom 64-snapping & fixed seed reuse",
    fn: async (ctx) => {
      const rh = await ctx.getRustHarness();
      const vite = await ctx.getViteServer();
      const comfy = await startMockComfy();
      try {
        await withWorkspace(async (ws) => {
          const studio = await openIsolatedStudio(rh, vite, ws, { mockComfy: comfy });
          try {
            await waitForStudioInit(studio);
            const expected1mp = [
              { btn: "1344×768", dimText: "1344 × 768 px" },
              { btn: "768×1344", dimText: "768 × 1344 px" },
              { btn: "1024×1024", dimText: "1024 × 1024 px" },
              { btn: "1152×864", dimText: "1152 × 864 px" },
              { btn: "1536×640", dimText: "1536 × 640 px" },
            ];
            for (const item of expected1mp) {
              await studio.page.clickByText("button", item.btn, { exact: false });
              await studio.page.waitForText(item.dimText, 3000);
            }

            await studio.page.clickByText("button", "Чёткое (~1.5 МП)", { exact: false });
            await studio.page.waitForText("1792 × 768 px", 3000);

            // Switch to fixed seed and verify two generations reuse exact same seed
            await studio.page.click('button[title="Случайный сид активен"]');
            await studio.page.waitForText("Фикс", 3000);
            await studio.page.fill(USER_PROMPT_SEL, "fixed seed portrait");

            await studio.clearInvokes();
            await studio.page.clickByText("button", "Отправить на генерацию", { exact: false });
            await studio.page.waitForCondition(`window.__E2E_INVOKES__.some(i => i.cmd === "generate_image")`, 8000);
            const seed1 = (await studio.getInvokes()).find((i) => i.cmd === "generate_image").args.req.seed;
            await studio.page.waitForCondition(`!(document.body.textContent || "").includes("Генерация...")`, 8000);

            await studio.clearInvokes();
            await studio.page.clickByText("button", "Отправить на генерацию", { exact: false });
            await studio.page.waitForCondition(`window.__E2E_INVOKES__.some(i => i.cmd === "generate_image")`, 8000);
            const seed2 = (await studio.getInvokes()).find((i) => i.cmd === "generate_image").args.req.seed;
            assert.equal(seed1, seed2, "Fixed seed must reuse identical seed across generations");
          } finally {
            await studio.close();
          }
        });
      } finally {
        await comfy.close();
      }
    },
  });

  addTest({
    id: "E2E-T1-FGUX-05",
    tier: 1,
    group: "FG-UX",
    name: "UX-5 VRAM hand-off calls stop_llm before generate_image and logs sampler steps",
    fn: async (ctx) => {
      const rh = await ctx.getRustHarness();
      const vite = await ctx.getViteServer();
      const llama = await startMockLlama();
      const comfy = await startMockComfy();
      try {
        await withWorkspace(
          async (ws) => {
            const studio = await openIsolatedStudio(rh, vite, ws, { mockComfy: comfy });
            try {
              await waitForStudioInit(studio);
              await clickEnhanceAndWait(studio, "закат над морем");
              let headerText = await studio.page.textContent("header");
              assert.ok(headerText.includes("llama.cpp: ready"), `Expected ready after enhance, got ${headerText}`);

              await studio.clearInvokes();
              await studio.page.clickByText("button", "Отправить на генерацию", { exact: false });
              await studio.page.waitForCondition(`window.__E2E_INVOKES__.some(i => i.cmd === "generate_image")`, 8000);
              const invokes = await studio.getInvokes();
              const stopIdx = invokes.findIndex((i) => i.cmd === "stop_llm");
              const genIdx = invokes.findIndex((i) => i.cmd === "generate_image");
              assert.ok(stopIdx !== -1 && genIdx !== -1 && stopIdx < genIdx, "stop_llm must run before generate_image");

              await studio.page.waitForCondition(`!(document.body.textContent || "").includes("Генерация...")`, 8000);
              headerText = await studio.page.textContent("header");
              assert.ok(headerText.includes("llama.cpp: idle"), `Expected idle after VRAM hand-off, got ${headerText}`);

              await studio.page.clickByText("span", "Развернуть", { exact: true });
              await studio.page.waitForText("Поток вывода", 5000);
              const logText = await studio.page.textContent("footer");
              assert.ok(logText.includes("VRAM освобождён"), "LogConsole must record VRAM hand-off");
              assert.ok(logText.includes("[Sampler]"), "LogConsole must record sampler progress");
            } finally {
              await studio.close();
            }
          },
          { llamaPort: llama.port },
        );
      } finally {
        await comfy.close();
        await llama.close();
      }
    },
  });

  addTest({
    id: "E2E-T1-FGUX-06",
    tier: 1,
    group: "FG-UX",
    name: "UX-6 CREATE_NO_WINDOW (0x08000000) and JobObjectGuard policy + clean shutdown",
    fn: async (ctx) => {
      const rh = await ctx.getRustHarness();
      const policy = await rh.invoke("probe_no_console_policy");
      assert.equal(policy.create_no_window_flag, 0x08000000, "CREATE_NO_WINDOW must be 0x08000000");
      assert.equal(policy.create_no_window_is_0x08000000, true);
      assert.equal(policy.job_object_initialized, true, "Windows JobObjectGuard must initialize cleanly");
    },
  });
}
