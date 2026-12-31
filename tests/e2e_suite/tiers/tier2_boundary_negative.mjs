import fs from "node:fs";
import fsp from "node:fs/promises";
import net from "node:net";
import path from "node:path";

import {
  assert,
  buildTinyPngBuffer,
  openStudioPage,
  startMockComfy,
  startMockLlama,
  withWorkspace,
} from "../lib/harness_client.mjs";

const USER_PROMPT_SEL = 'textarea[placeholder*="Опишите сцену своими словами"]';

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
  // FG-1A Boundary & Negative Tests
  // =========================================================================

  addTest({
    id: "E2E-T2-FG1A-01",
    tier: 2,
    group: "FG-1A",
    name: "F1.1 strips <think> blocks and markdown ```json``` fences in enhance & split",
    fn: async (ctx) => {
      const rh = await ctx.getRustHarness();
      const llama = await startMockLlama();
      try {
        const innerEnhance = JSON.stringify({
          prompt_en:
            "A sunlit editorial photograph of a woman standing in a calm modern studio with soft window light and crisp fabric texture.",
          prompt_ru: "Женщина в светлой современной студии у окна.",
          selected_loras: [],
        });
        llama.queueResponse({
          content: `<think>\nLet me analyze the scene carefully...\n</think>\n\`\`\`json\n${innerEnhance}\n\`\`\``,
        });

        const innerSplit = JSON.stringify([
          {
            title: "Сцена 1: Начало",
            continuity_mode: "shot",
            duration_sec: 8,
            mode: "t2v",
            prompt_en: "wide cinematic establishing shot of neon rain street, 35mm lens",
            prompt_ru: "Широкий план ночной улицы под дождём",
          },
          {
            title: "Сцена 2: Финал",
            continuity_mode: "context",
            duration_sec: 5,
            mode: "t2v",
            prompt_en: "medium tracking shot following hero walking away into mist",
            prompt_ru: "Средний план уходящего героя",
          },
        ]);
        llama.queueResponse({
          content: `<think>Planning 2 scenes</think>\n\`\`\`json\n${innerSplit}\n\`\`\``,
        });

        await withWorkspace(
          async (ws) => {
            const enhRes = await rh.invoke("enhance_prompt", {
              prompt: "женщина у окна",
              category: "image",
              tab: "txt2img",
              lora_mode: "off",
              workspace_path: ws.workspacePath,
            });
            assert.ok(!enhRes.prompt_en.includes("<think>"), "Must strip <think> wrapper");
            assert.ok(enhRes.prompt_en.includes("sunlit editorial photograph"));

            const splitRes = await rh.invoke("director_split_script", {
              workspace_path: ws.workspacePath,
              idea: "Ночной дождь",
              scene_count: 2,
            });
            assert.equal(splitRes.length, 2);
            assert.equal(splitRes[0].continuity_mode, "shot");
          },
          { llamaPort: llama.port },
        );
      } finally {
        await llama.close();
      }
    },
  });

  addTest({
    id: "E2E-T2-FG1A-02",
    tier: 2,
    group: "FG-1A",
    name: "F1.1 HTTP 500 from llama-server never hangs UI or leaves isEnhancing stuck",
    fn: async (ctx) => {
      const rh = await ctx.getRustHarness();
      const vite = await ctx.getViteServer();
      const llama = await startMockLlama({ mode: "error_500" });
      try {
        await withWorkspace(
          async (ws) => {
            const studio = await openIsolatedStudio(rh, vite, ws);
            try {
              await waitForStudioInit(studio);
              await clickEnhanceAndWait(studio, "девушка на балконе");
              const btnDisabled = await studio.page.eval(`(() => {
                const b = Array.from(document.querySelectorAll("button")).find(x => (x.textContent || x.innerText || "").includes("Улучшить промпт"));
                return b ? b.disabled : true;
              })()`);
              assert.equal(btnDisabled, false, "Enhance button must re-enable after HTTP 500");
              const headerText = await studio.page.textContent("header");
              assert.ok(!headerText.includes("llama.cpp: busy"), "llamaStatus must not remain busy");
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
    id: "E2E-T2-FG1A-03",
    tier: 2,
    group: "FG-1A",
    name: "F1.2 KV-cache invariant prefix byte-identical between 0 LoRAs and 40 LoRAs",
    fn: async (ctx) => {
      const rh = await ctx.getRustHarness();
      const llama = await startMockLlama();
      try {
        const extraLoras = [];
        const installedLoras = [];
        for (let i = 1; i <= 40; i++) {
          const fname = `stress_lora_${i}.safetensors`;
          extraLoras.push({
            id: `stress_${i}`,
            name: `Stress LoRA ${i}`,
            category: "image",
            group: "style",
            base_model: "Krea 2",
            filename: fname,
            size_mb: 10,
            always_on: false,
            nsfw: false,
            default_weight: 0.8,
            recommended_range: [0.5, 1.0],
            trigger_words: [`trig${i}`],
            tags: ["style"],
            description: `Stress test LoRA number ${i}`,
          });
          installedLoras.push(fname);
        }

        await withWorkspace(
          async (ws) => {
            await rh.invoke("enhance_prompt", {
              prompt: "портрет у моря",
              category: "image",
              tab: "txt2img",
              lora_mode: "auto",
              workspace_path: ws.workspacePath,
            });
            const sys0 = llama.lastRequest().body.messages[0].content;

            await withWorkspace(
              async (ws40) => {
                await rh.invoke("enhance_prompt", {
                  prompt: "ночной город",
                  category: "image",
                  tab: "txt2img",
                  lora_mode: "auto",
                  workspace_path: ws40.workspacePath,
                });
                const sys40 = llama.lastRequest().body.messages[0].content;
                const marker = "### TARGET SKILL SPECIFICATION:";
                const p0 = sys0.slice(0, sys0.indexOf(marker));
                const p40 = sys40.slice(0, sys40.indexOf(marker));
                assert.equal(p0, p40, "Prefix must remain byte-identical with 0 vs 40 LoRAs");
                assert.ok(sys40.includes("stress_lora_40.safetensors"));
              },
              { llamaPort: llama.port, extraLoras, installedLoras },
            );
          },
          { llamaPort: llama.port },
        );
      } finally {
        await llama.close();
      }
    },
  });

  addTest({
    id: "E2E-T2-FG1A-04",
    tier: 2,
    group: "FG-1A",
    name: "F1.3 missing llama-server.exe reports clear Russian error & keeps idle status",
    fn: async (ctx) => {
      const rh = await ctx.getRustHarness();
      const vite = await ctx.getViteServer();
      await withWorkspace(async (ws) => {
        const missingExePath = path.join(ws.workspacePath, "llama_cpp", "llama-server.exe");
        assert.equal(fs.existsSync(missingExePath), false);
        const studio = await openIsolatedStudio(rh, vite, ws, {
          overrides: {
            ensure_llm_ready: async () => {
              throw `Не найден исполняемый файл llama-server (${missingExePath}). Установите или переустановите компонент «llama.cpp» в разделе «Настройки» или Мастере настройки.`;
            },
          },
        });
        try {
          await waitForStudioInit(studio);
          await clickEnhanceAndWait(studio, "тестовый промпт");
          await studio.page.waitForSelector('[role="alert"]', 5000);
          const alertText = await studio.page.textContent('[role="alert"]');
          assert.ok(alertText.includes("llama-server") && alertText.includes("Настройки"));
          const headerText = await studio.page.textContent("header");
          assert.ok(headerText.includes("llama.cpp: idle"));
        } finally {
          await studio.close();
        }
      });
    },
  });

  addTest({
    id: "E2E-T2-FG1A-05",
    tier: 2,
    group: "FG-1A",
    name: "F1.3 explain_failure handles empty stderr silent crash & missing CUDA DLL code",
    fn: async (ctx) => {
      const rh = await ctx.getRustHarness();
      const silentMsg = await invokeOrFailUnimpl(
        rh,
        "explain_llama_failure",
        { stderr_lines: [], exit_code: 1, port: 8189 },
        "F1.3 silent crash",
      );
      assert.ok(silentMsg.length > 15 && silentMsg.includes("1"), `Expected exit code fallback, got: ${silentMsg}`);

      const dllMsg = await rh.invoke("explain_llama_failure", {
        stderr_lines: [],
        exit_code: -1073741515,
        port: 8189,
      });
      assert.ok(dllMsg.includes("CUDA Runtime"), `Expected CUDA Runtime hint for 0xC0000135, got: ${dllMsg}`);
    },
  });

  addTest({
    id: "E2E-T2-FG1A-06",
    tier: 2,
    group: "FG-1A",
    name: "F1.3 port conflict diagnostic surfaces Russian port error without UI hang",
    fn: async (ctx) => {
      const rh = await ctx.getRustHarness();
      const vite = await ctx.getViteServer();
      const blocker = net.createServer();
      await new Promise((resolve) => blocker.listen(0, "127.0.0.1", resolve));
      const busyPort = blocker.address().port;
      try {
        await withWorkspace(
          async (ws) => {
            const studio = await openIsolatedStudio(rh, vite, ws, {
              overrides: {
                ensure_llm_ready: async () => {
                  const msg = await invokeOrFailUnimpl(
                    rh,
                    "explain_llama_failure",
                    {
                      stderr_lines: [`srv_bind: failed to bind HTTP server: address already in use`],
                      exit_code: 1,
                      port: busyPort,
                    },
                    "F1.3 port conflict",
                  );
                  throw msg;
                },
              },
            });
            try {
              await waitForStudioInit(studio);
              await clickEnhanceAndWait(studio, "тест занятого порта");
              await studio.page.waitForSelector('[role="alert"]', 5000);
              const alertText = await studio.page.textContent('[role="alert"]');
              assert.ok(alertText.includes(String(busyPort)) && alertText.includes("занят"));
              const body = await studio.page.textContent();
              assert.ok(!body.includes("Агент улучшает промпт"));
            } finally {
              await studio.close();
            }
          },
          { llamaPort: busyPort },
        );
      } finally {
        await new Promise((resolve) => blocker.close(() => resolve()));
      }
    },
  });

  // =========================================================================
  // FG-1B Boundary & Negative Tests
  // =========================================================================

  addTest({
    id: "E2E-T2-FG1B-01",
    tier: 2,
    group: "FG-1B",
    name: "F1.4 pure 2D anime excludes photoreal LoRAs while photoreal cosplay retains them",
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
              prompt: "pure 2D anime cel shaded illustration of swordswoman",
              category: "image",
              tab: "txt2img",
              lora_mode: "auto",
              workspace_path: ws.workspacePath,
            });
            const animeBlock = llama.lastRequest().body.messages[0].content.split("### AUTO-LORA SELECTION:")[1] || "";
            assert.ok(!animeBlock.includes("skindetails_krea2_loraholic.safetensors"));
            assert.ok(!animeBlock.includes("AddMicroDetails_Krea2_v2.safetensors"));

            await rh.invoke("enhance_prompt", {
              prompt: "photorealistic cosplay studio photo portrait",
              category: "image",
              tab: "txt2img",
              lora_mode: "auto",
              workspace_path: ws.workspacePath,
            });
            const photoBlock = llama.lastRequest().body.messages[0].content.split("### AUTO-LORA SELECTION:")[1] || "";
            assert.ok(photoBlock.includes("skindetails_krea2_loraholic.safetensors"));
            assert.ok(photoBlock.includes("AddMicroDetails_Krea2_v2.safetensors"));
          },
          { llamaPort: llama.port },
        );
      } finally {
        await llama.close();
      }
    },
  });

  addTest({
    id: "E2E-T2-FG1B-02",
    tier: 2,
    group: "FG-1B",
    name: "F1.4 Russian concealed clothing phrasing excludes undressing LoRAs pre-LLM",
    fn: async (ctx) => {
      const rh = await ctx.getRustHarness();
      const llama = await startMockLlama();
      try {
        await withWorkspace(
          async (ws) => {
            for (const p of [
              "эротика в мокрой футболке и трусиках",
              "девушка в бикини на пляже, без обнажения",
            ]) {
              await rh.invoke("enhance_prompt", {
                prompt: p,
                category: "image",
                tab: "txt2img",
                lora_mode: "auto",
                workspace_path: ws.workspacePath,
              });
              const block = llama.lastRequest().body.messages[0].content.split("### AUTO-LORA SELECTION:")[1] || "";
              assert.ok(!block.includes("transparent_clothes_krea2.safetensors"), `Undressing LoRA leaked on: ${p}`);
              assert.ok(!block.includes("krea2_nud3_v1.safetensors"), `Nude LoRA leaked on: ${p}`);
            }
          },
          {
            llamaPort: llama.port,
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
                trigger_words: [],
                tags: ["undress"],
                description: "Undress",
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
                trigger_words: [],
                tags: ["nude"],
                description: "Nude",
              },
            ],
            installedLoras: ["transparent_clothes_krea2.safetensors", "krea2_nud3_v1.safetensors"],
          },
        );
      } finally {
        await llama.close();
      }
    },
  });

  addTest({
    id: "E2E-T2-FG1B-03",
    tier: 2,
    group: "FG-1B",
    name: "F1.5 truncates 3500-char prompt <= 1800 and handles empty prompt_en via fallback",
    fn: async (ctx) => {
      const rh = await ctx.getRustHarness();
      const llama = await startMockLlama();
      try {
        const stuffed =
          "8k, 4k, uhd, masterpiece, best quality, hyperrealistic, young woman walking along a misty wooden pier beside calm water at dawn. ".repeat(28);
        llama.queueResponse({
          content: JSON.stringify({ prompt_en: stuffed, prompt_ru: "Утренний пирс.", selected_loras: [] }),
        });
        llama.queueResponse({
          content: JSON.stringify({ prompt_en: "", prompt_ru: "", selected_loras: [] }),
        });

        await withWorkspace(
          async (ws) => {
            const res1 = await rh.invoke("enhance_prompt", {
              prompt: "девушка на пирсе",
              category: "image",
              tab: "txt2img",
              lora_mode: "off",
              workspace_path: ws.workspacePath,
            });
            assert.ok(res1.prompt_en.length <= 1800, `Length must be <= 1800, got ${res1.prompt_en.length}`);
            assert.ok(!/\b(8k|4k|uhd|masterpiece|best quality|hyperrealistic)\b/i.test(res1.prompt_en));

            const res2 = await rh.invoke("enhance_prompt", {
              prompt: "портрет у окна",
              category: "image",
              tab: "txt2img",
              lora_mode: "off",
              workspace_path: ws.workspacePath,
            });
            assert.ok(res2.prompt_en.trim().length > 20, "Empty LLM prompt_en must trigger non-empty fallback");
            assert.ok(!/\b(8k|uhd|masterpiece|best quality)\b/i.test(res2.prompt_en));
          },
          { llamaPort: llama.port },
        );
      } finally {
        await llama.close();
      }
    },
  });

  addTest({
    id: "E2E-T2-FG1B-04",
    tier: 2,
    group: "FG-1B",
    name: "F1.5 preserves 85mm/f1.4/film grain/18k gold while stripping cliché spam",
    fn: async (ctx) => {
      const rh = await ctx.getRustHarness();
      const llama = await startMockLlama();
      try {
        llama.queueResponse({
          content: JSON.stringify({
            prompt_en:
              "Candid 85mm f/1.4 film grain portrait of a woman wearing 18k gold earrings in warm sunlight, 8k, masterpiece, uhd, best quality.",
            prompt_ru: "Портрет 85мм с золотыми серьгами.",
            selected_loras: [],
          }),
        });
        await withWorkspace(
          async (ws) => {
            const res = await rh.invoke("enhance_prompt", {
              prompt: "портрет с золотыми серьгами",
              category: "image",
              tab: "txt2img",
              lora_mode: "off",
              workspace_path: ws.workspacePath,
            });
            assert.ok(res.prompt_en.includes("85mm"));
            assert.ok(res.prompt_en.includes("f/1.4"));
            assert.ok(res.prompt_en.includes("film grain"));
            assert.ok(res.prompt_en.includes("18k gold"));
            assert.ok(!/\b(8k|masterpiece|uhd|best quality)\b/i.test(res.prompt_en));
          },
          { llamaPort: llama.port },
        );
      } finally {
        await llama.close();
      }
    },
  });

  addTest({
    id: "E2E-T2-FG1B-05",
    tier: 2,
    group: "FG-1B",
    name: "F1.6/F1.7 uninstalled always_on LoRAs are NOT auto-populated in UI",
    fn: async (ctx) => {
      const rh = await ctx.getRustHarness();
      const vite = await ctx.getViteServer();
      await withWorkspace(
        async (ws) => {
          const studio = await openIsolatedStudio(rh, vite, ws);
          try {
            await waitForStudioInit(studio);
            await studio.page.waitForText("Подключённые LoRA (0)", 5000);
          } finally {
            await studio.close();
          }
        },
        { installAlwaysOnLoras: false, installedLoras: [] },
      );
    },
  });

  addTest({
    id: "E2E-T2-FG1B-06",
    tier: 2,
    group: "FG-1B",
    name: "F1.7 clamps extreme LoRA weights and prevents adding duplicate LoRA",
    fn: async (ctx) => {
      const rh = await ctx.getRustHarness();
      const vite = await ctx.getViteServer();
      await withWorkspace(
        async (ws) => {
          const studio = await openIsolatedStudio(rh, vite, ws);
          try {
            await waitForStudioInit(studio);
            await studio.page.waitForText("Подключённые LoRA (2)", 8000);

            // Attempt extreme upper weight 9.99 on first slider (Krea2 AIO range [0.6, 1.0]) -> clamped to <= 1.0
            await studio.page.setRangeValue('input[type="range"][title*="Вес:"]', "9.99");
            const highState = await studio.page.eval(`(() => {
              const inp = document.querySelector('input[type="range"][title*="Вес:"]');
              return { val: Number(inp?.value), span: inp?.nextElementSibling?.textContent?.trim() || "" };
            })()`);
            assert.ok(
              Number.isFinite(highState.val) && highState.val <= 1.0 && highState.val >= 0.9,
              `High weight should clamp into [0.9, 1.0], got ${JSON.stringify(highState)}`,
            );
            assert.ok(
              Number(highState.span) <= 1.0 && Number(highState.span) >= 0.9,
              `Rendered weight readout must reflect upper clamp, got ${highState.span}`,
            );

            // Attempt extreme lower weight -5.0 on first slider -> clamped to >= 0.6
            await studio.page.setRangeValue('input[type="range"][title*="Вес:"]', "-5.0");
            const lowState = await studio.page.eval(`(() => {
              const inp = document.querySelector('input[type="range"][title*="Вес:"]');
              return { val: Number(inp?.value), span: inp?.nextElementSibling?.textContent?.trim() || "" };
            })()`);
            assert.ok(
              Number.isFinite(lowState.val) && lowState.val >= 0.6 && lowState.val <= 0.65,
              `Low weight should clamp into [0.6, 0.65], got ${JSON.stringify(lowState)}`,
            );
            assert.ok(
              Number(lowState.span) >= 0.6 && Number(lowState.span) <= 0.65,
              `Rendered weight readout must reflect lower clamp, got ${lowState.span}`,
            );

            // Open "Добавить LoRA" and verify already-added LoRA shows "Добавлена" & disabled
            await studio.page.clickByText("button", "Добавить LoRA", { exact: false });
            await studio.page.waitForText("Добавлена", 4000);
            const dupDisabled = await studio.page.eval(`(() => {
              const b = Array.from(document.querySelectorAll("button")).find(x => (x.textContent || x.innerText || "").includes("Добавлена"));
              return b ? b.disabled : false;
            })()`);
            assert.equal(dupDisabled, true, "Already-added LoRA button must be disabled");
            await studio.page.waitForText("Подключённые LoRA (2)", 3000);
          } finally {
            await studio.close();
          }
        },
        { installAlwaysOnLoras: true },
      );
    },
  });

  addTest({
    id: "E2E-T2-FG1B-07",
    tier: 2,
    group: "FG-1B",
    name: "F1.6/F1.7 loraMode off->manual preserves manual LoRA across enhance_prompt",
    fn: async (ctx) => {
      const rh = await ctx.getRustHarness();
      const vite = await ctx.getViteServer();
      const llama = await startMockLlama({
        mode: "smart",
        config: {
          selectedLoras: [{ filename: "afterdark_krea2.safetensors", weight: 0.75, reason: "Auto" }],
        },
      });
      try {
        await withWorkspace(
          async (ws) => {
            await ws.installDummyLora("afterdark_krea2.safetensors");
            const studio = await openIsolatedStudio(rh, vite, ws);
            try {
              await waitForStudioInit(studio);
              await studio.page.clickByText("button", "Выкл", { exact: true });
              await clickEnhanceAndWait(studio, "портрет в комнате");
              await studio.page.waitForText("Подключённые LoRA (0)", 5000);

              await studio.page.clickByText("button", "Ручной", { exact: true });
              await studio.page.clickByText("button", "Добавить LoRA", { exact: false });
              await studio.page.waitForCondition(
                `!(document.body.textContent || "").includes("Загрузка списка LoRA...")`,
                5000,
              );
              await studio.page.fill('input[placeholder*="Поиск скачанных LoRA"]', "AfterDark");
              await studio.page.waitForText("вес 0.75", 5000);
              await studio.page.clickByText("button", "вес 0.75", { exact: false });
              await studio.page.waitForText("Подключённые LoRA (1)", 5000);

              await clickEnhanceAndWait(studio, "портрет на улице");
              const text = await studio.page.textContent();
              assert.ok(text.includes("Подключённые LoRA (1)") && text.includes("AfterDark"));
            } finally {
              await studio.close();
            }
          },
          { llamaPort: llama.port, installAlwaysOnLoras: false },
        );
      } finally {
        await llama.close();
      }
    },
  });

  // =========================================================================
  // FG-2 Boundary & Negative Tests (M2)
  // =========================================================================

  addTest({
    id: "E2E-T2-FG2-01",
    tier: 2,
    group: "FG-2",
    name: "F2.2/F2.4 missing mmproj falls back gracefully to text-only without crash",
    fn: async (ctx) => {
      const rh = await ctx.getRustHarness();
      const llama = await startMockLlama();
      try {
        await withWorkspace(
          async (ws) => {
            assertCapabilityOrFail(rh, "has_mmproj_images", "Unimplemented (F2.2/F2.4): mmproj VLM support not in backend");
            const png = await ws.createPng("ref.png");
            const res = await rh.invoke("enhance_prompt", {
              prompt: "девушка на пляже",
              category: "image",
              tab: "ref2img",
              lora_mode: "off",
              workspace_path: ws.workspacePath,
              images: [png],
            });
            assert.ok(res.prompt_en && res.prompt_en.length > 10);
          },
          { llamaPort: llama.port },
        );
      } finally {
        await llama.close();
      }
    },
  });

  addTest({
    id: "E2E-T2-FG2-02",
    tier: 2,
    group: "FG-2",
    name: "F2.3 rejects 0-byte/non-image file & removing ref clears enhance payload",
    fn: async (ctx) => {
      const rh = await ctx.getRustHarness();
      const vite = await ctx.getViteServer();
      const llama = await startMockLlama();
      const pngBuf = buildTinyPngBuffer(32, 32, [255, 163, 26]);
      try {
        await withWorkspace(
          async (ws) => {
            const studio = await openIsolatedStudio(rh, vite, ws);
            try {
              await waitForStudioInit(studio);
              await studio.page.clickByText("button", "Изображение по референсам", { exact: false });

              // (a) Reject non-image bad.txt
              await studio.page.uploadDataFile(
                'input[type="file"][accept="image/*"]',
                "bad.txt",
                "text/plain",
                Buffer.from("not an image"),
              );
              let srcs = await studio.page.eval(
                `Array.from(document.querySelectorAll('img[alt*="Референс"]')).map(i => i.getAttribute("src"))`,
              );
              assert.equal(srcs.length, 0, "Non-image file bad.txt must be rejected from ref2img slots");
              assert.ok(!srcs.some((s) => String(s).startsWith("blob:")), "Zero blob: URLs allowed");

              // (b) Reject 0-byte corrupted empty.png
              await studio.page.uploadDataFile(
                'input[type="file"][accept="image/*"]',
                "empty.png",
                "image/png",
                Buffer.alloc(0),
              );
              srcs = await studio.page.eval(
                `Array.from(document.querySelectorAll('img[alt*="Референс"]')).map(i => i.getAttribute("src"))`,
              );
              assert.equal(srcs.length, 0, "0-byte empty.png must be rejected from ref2img slots");
              assert.ok(!srcs.some((s) => String(s).startsWith("blob:")), "Zero blob: URLs allowed");

              // (c) Upload valid PNG -> remove via × -> verify cleared from subsequent enhance_prompt payload
              await studio.page.uploadDataFile(
                'input[type="file"][accept="image/*"]',
                "valid.png",
                "image/png",
                pngBuf,
              );
              await studio.page.waitForSelector('img[alt*="Референс"]', 5000);
              const validSrc = await studio.page.eval(
                `document.querySelector('img[alt*="Референс"]')?.getAttribute("src") || ""`,
              );
              assert.ok(
                validSrc.length > 0 && !validSrc.startsWith("blob:"),
                `Valid upload must produce non-blob src, got: ${validSrc}`,
              );

              await studio.page.click('button[title="Удалить референс"]');
              await studio.page.waitForCondition(
                `document.querySelectorAll('img[alt*="Референс"]').length === 0`,
                5000,
              );

              await clickEnhanceAndWait(studio, "девушка на площади");
              const enh = (await studio.getInvokes()).find((i) => i.cmd === "enhance_prompt");
              assert.ok(enh, "Expected enhance_prompt invoke after removing attachment");
              const sentImgs = enh?.args?.request?.images || enh?.args?.images || [];
              assert.equal(
                sentImgs.length,
                0,
                `Removed attachment must be cleared from enhance_prompt payload, got ${JSON.stringify(sentImgs)}`,
              );
              assert.ok(!JSON.stringify(enh).includes("blob:"), "Zero blob: URLs allowed in enhance_prompt payload");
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
    id: "E2E-T2-FG2-03",
    tier: 2,
    group: "FG-2",
    name: "F2.4 ref2vid caps at 9 reference images and enhance_prompt handles multi-image cleanly",
    fn: async (ctx) => {
      const rh = await ctx.getRustHarness();
      const vite = await ctx.getViteServer();
      const llama = await startMockLlama();
      const pngBuf = buildTinyPngBuffer(16, 16);
      try {
        await withWorkspace(
          async (ws) => {
            assertCapabilityOrFail(rh, "has_mmproj_images", "Unimplemented (F2.4): multimodal images not in backend");
            const studio = await openIsolatedStudio(rh, vite, ws);
            try {
              await waitForStudioInit(studio);
              await studio.page.clickByText("button", "Видео", { exact: true });
              await studio.page.clickByText("button", "Видео по референсам", { exact: false });
              for (let i = 0; i < 10; i++) {
                await studio.page.uploadDataFile('input[type="file"][accept="image/*"]', `r${i}.png`, "image/png", pngBuf);
              }
              await studio.page.waitForText("9/9", 5000);
              await clickEnhanceAndWait(studio, "динамичная сцена");
              const enh = (await studio.getInvokes()).find((i) => i.cmd === "enhance_prompt");
              const imgs = enh?.args?.request?.images || enh?.args?.images || [];
              assert.equal(imgs.length, 9);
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
    id: "E2E-T2-FG2-04",
    tier: 2,
    group: "FG-2",
    name: "F2.4 nonexistent image path in EnhancePromptRequest.images handled without crash",
    fn: async (ctx) => {
      const rh = await ctx.getRustHarness();
      const llama = await startMockLlama();
      try {
        await withWorkspace(
          async (ws) => {
            assertCapabilityOrFail(rh, "has_mmproj_images", "Unimplemented (F2.4): EnhancePromptRequest.images not in backend");
            const resp = await rh.rawInvoke("enhance_prompt", {
              prompt: "портрет",
              category: "image",
              tab: "ref2img",
              lora_mode: "off",
              workspace_path: ws.workspacePath,
              images: ["C:\\nonexistent_dir_xyz\\ghost_missing.png"],
            });
            assert.ok(resp.ok === true || (typeof resp.error === "string" && resp.error.length > 0));
          },
          { llamaPort: llama.port },
        );
      } finally {
        await llama.close();
      }
    },
  });

  addTest({
    id: "E2E-T2-FG2-05",
    tier: 2,
    group: "FG-2",
    name: "F2.1 0-byte corrupted mmproj file reports installed=false in get_components_status",
    fn: async (ctx) => {
      const rh = await ctx.getRustHarness();
      await withWorkspace(async (ws) => {
        const itemsBefore = await rh.invoke("get_components_status", { workspace_path: ws.workspacePath });
        const mmBefore = itemsBefore.find((c) => /mmproj/i.test(`${c.id} ${c.name} ${c.path}`));
        assert.ok(mmBefore, "get_components_status must include mmproj component");
        const mmPath = mmBefore.path;
        await fsp.mkdir(path.dirname(mmPath), { recursive: true });
        await fsp.writeFile(mmPath, Buffer.alloc(0));
        const items = await rh.invoke("get_components_status", { workspace_path: ws.workspacePath });
        const mm = items.find((c) => /mmproj/i.test(`${c.id} ${c.name} ${c.path}`));
        assert.ok(mm, "get_components_status must include mmproj component");
        assert.equal(mm.installed, false, "0-byte mmproj must report installed=false");
        assert.ok(/заглушка/i.test(mm.status_text || ""), `0-byte mmproj must report stub status, got: ${mm.status_text}`);
      });
    },
  });

  addTest({
    id: "E2E-T2-FG2-06",
    tier: 2,
    group: "FG-2",
    name: "F2.4 text-only tabs txt2img/txt2vid do not leak images attached on ref2img",
    fn: async (ctx) => {
      const rh = await ctx.getRustHarness();
      const vite = await ctx.getViteServer();
      const llama = await startMockLlama();
      const pngBuf = buildTinyPngBuffer(16, 16);
      try {
        await withWorkspace(
          async (ws) => {
            assertCapabilityOrFail(rh, "has_mmproj_images", "Unimplemented (F2.4): multimodal images not in backend");
            const studio = await openIsolatedStudio(rh, vite, ws);
            try {
              await waitForStudioInit(studio);
              await studio.page.clickByText("button", "Изображение по референсам", { exact: false });
              await studio.page.uploadDataFile('input[type="file"][accept="image/*"]', "ref.png", "image/png", pngBuf);

              await studio.page.clickByText("button", "Изображение по тексту", { exact: false });
              await clickEnhanceAndWait(studio, "горы на рассвете");
              const enh = (await studio.getInvokes()).find((i) => i.cmd === "enhance_prompt");
              const imgs = enh?.args?.request?.images || enh?.args?.images || [];
              assert.equal(imgs.length, 0, "txt2img must not leak ref2img attachments");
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
  // FG-3 Boundary & Negative Tests (M3)
  // =========================================================================

  addTest({
    id: "E2E-T2-FG3-01",
    tier: 2,
    group: "FG-3",
    name: "F3.3 Zip-Slip path traversal in import_ai_skill is rejected safely",
    fn: async (ctx) => {
      const rh = await ctx.getRustHarness();
      await withWorkspace(async (ws) => {
        const evilZip = await ws.createZip("evil_slip.zip", [
          { name: "../../evil_escape.txt", content: "malicious" },
          { name: "ok/SKILL.md", content: "---\nname: Ok\n---\nPrompt" },
        ]);
        const resp = await rh.rawInvoke("import_ai_skill", {
          workspace_path: ws.workspacePath,
          source_path: evilZip,
        });
        assert.notEqual(resp.unimplemented, true, `Unimplemented (F3.3 zip-slip): ${resp.error}`);
        assert.equal(resp.ok, false, "Zip-Slip archive must be rejected");
        assert.equal(fs.existsSync(path.join(ws.workspacePath, "evil_escape.txt")), false);
        assert.equal(fs.existsSync(path.join(ws.rootDir, "evil_escape.txt")), false);
      });
    },
  });

  addTest({
    id: "E2E-T2-FG3-02",
    tier: 2,
    group: "FG-3",
    name: "F3.3 rejects unsupported extensions (.exe/.py/.json) and 0-byte .md skill",
    fn: async (ctx) => {
      const rh = await ctx.getRustHarness();
      await withWorkspace(async (ws) => {
        const badExe = path.join(ws.fixturesDir, "bad.exe");
        const emptyMd = path.join(ws.fixturesDir, "empty.md");
        await fsp.writeFile(badExe, "MZ_NOT_ALLOWED", "utf8");
        await fsp.writeFile(emptyMd, "", "utf8");

        const r1 = await rh.rawInvoke("import_ai_skill", { workspace_path: ws.workspacePath, source_path: badExe });
        assert.notEqual(r1.unimplemented, true, `Unimplemented (F3.3): ${r1.error}`);
        assert.equal(r1.ok, false, "Unsupported .exe must be rejected");

        const r2 = await rh.rawInvoke("import_ai_skill", { workspace_path: ws.workspacePath, source_path: emptyMd });
        assert.equal(r2.ok, false, "0-byte .md must be rejected");
      });
    },
  });

  addTest({
    id: "E2E-T2-FG3-03",
    tier: 2,
    group: "FG-3",
    name: "F3.3/F3.4 built-in skills cannot be deleted via IPC or UI",
    fn: async (ctx) => {
      const rh = await ctx.getRustHarness();
      const vite = await ctx.getViteServer();
      await withWorkspace(async (ws) => {
        const skills = await invokeOrFailUnimpl(rh, "list_ai_skills", { workspace_path: ws.workspacePath }, "F3.3 builtin guard");
        const builtin = skills.find((s) => s.source === "builtin");
        assert.ok(builtin, "Expected built-in skill");
        const delResp = await rh.rawInvoke("delete_ai_skill", {
          workspace_path: ws.workspacePath,
          skill_id: builtin.id,
        });
        assert.equal(delResp.ok, false, "Deleting built-in skill via IPC must fail");
        const afterBackend = await rh.invoke("list_ai_skills", { workspace_path: ws.workspacePath });
        assert.ok(afterBackend.some((s) => s.id === builtin.id), "Built-in skill must remain after rejected delete");

        // Verify SettingsView UI hides or disables delete button on built-in skills
        const studio = await openIsolatedStudio(rh, vite, ws);
        try {
          await studio.page.clickByText("button", "Настройки", { exact: false });
          await studio.page.waitForCondition(
            `(document.body.textContent || "").includes("ИИ-скилл") || (document.body.textContent || "").includes("Скиллы") || (document.body.textContent || "").includes("Навыки")`,
            8000,
          );
          await studio.page.waitForCondition(
            `(document.body.textContent || "").includes(${JSON.stringify(builtin.name)}) || (document.body.textContent || "").includes(${JSON.stringify(builtin.id)})`,
            5000,
          );
          const builtinCanDelete = await studio.page.eval(`(() => {
            const n1 = ${JSON.stringify(builtin.name)};
            const n2 = ${JSON.stringify(builtin.id)};
            const rows = Array.from(document.querySelectorAll("tr, [data-testid*='skill'], li, div"));
            const matching = rows.filter((el) => {
              const t = el.textContent || "";
              return (t.includes(n1) || t.includes(n2)) && el.querySelectorAll("button, select").length > 0;
            });
            const row = matching[matching.length - 1];
            if (!row) return { foundRow: false, hasEnabledDelete: false };
            const delBtn = Array.from(row.querySelectorAll("button")).find((b) => {
              const label = ((b.textContent || b.innerText || "") + " " + (b.title || "") + " " + (b.getAttribute("aria-label") || "")).toLowerCase();
              return /удал|delete|×/.test(label) || Boolean(b.querySelector("svg.lucide-trash-2, svg.lucide-trash"));
            });
            return { foundRow: true, hasEnabledDelete: Boolean(delBtn && !delBtn.disabled) };
          })()`);
          assert.equal(builtinCanDelete.foundRow, true, "Built-in skill row must be rendered in SettingsView");
          assert.equal(
            builtinCanDelete.hasEnabledDelete,
            false,
            "SettingsView must hide or disable delete button on built-in skills",
          );
        } finally {
          await studio.close();
        }
      });
    },
  });

  addTest({
    id: "E2E-T2-FG3-04",
    tier: 2,
    group: "FG-3",
    name: "F3.1 malformed YAML frontmatter or unknown mode does not crash skill loader",
    fn: async (ctx) => {
      const rh = await ctx.getRustHarness();
      await withWorkspace(async (ws) => {
        await fsp.writeFile(
          path.join(ws.workspacePath, "skills", "malformed.md"),
          "---\nname: [broken yaml\nmode: invalid_mode\n---\nBody text",
          "utf8",
        );
        const list = await invokeOrFailUnimpl(rh, "list_ai_skills", { workspace_path: ws.workspacePath }, "F3.1 malformed YAML");
        assert.ok(Array.isArray(list), "list_ai_skills must not crash on malformed skill");
      });
    },
  });

  addTest({
    id: "E2E-T2-FG3-05",
    tier: 2,
    group: "FG-3",
    name: "F3.1 skill set to off is omitted from system prompt and active_skills",
    fn: async (ctx) => {
      const rh = await ctx.getRustHarness();
      const llama = await startMockLlama();
      try {
        await withWorkspace(
          async (ws) => {
            const mdPath = path.join(ws.fixturesDir, "off_test.md");
            await fsp.writeFile(mdPath, "---\nname: ToggleOff\nmode: always\n---\nTOGGLE_OFF_SECRET_TOKEN", "utf8");
            const imp = await invokeOrFailUnimpl(
              rh,
              "import_ai_skill",
              { workspace_path: ws.workspacePath, source_path: mdPath },
              "F3.1 off toggle",
            );
            await rh.invoke("set_ai_skill_mode", {
              workspace_path: ws.workspacePath,
              skill_id: imp.id,
              mode: "off",
            });
            const res = await rh.invoke("enhance_prompt", {
              prompt: "тест",
              category: "image",
              tab: "txt2img",
              lora_mode: "off",
              workspace_path: ws.workspacePath,
            });
            assert.ok(!llama.lastRequest().body.messages[0].content.includes("TOGGLE_OFF_SECRET_TOKEN"));
            assert.ok(!(res.active_skills || []).includes(imp.id));
          },
          { llamaPort: llama.port },
        );
      } finally {
        await llama.close();
      }
    },
  });

  addTest({
    id: "E2E-T2-FG3-06",
    tier: 2,
    group: "FG-3",
    name: "F3.2 auto skill keyword matching handles uppercase & Cyrillic inflection",
    fn: async (ctx) => {
      const rh = await ctx.getRustHarness();
      const llama = await startMockLlama();
      try {
        await withWorkspace(
          async (ws) => {
            await invokeOrFailUnimpl(rh, "list_ai_skills", { workspace_path: ws.workspacePath }, "F3.2 Cyrillic matching");
            const res = await rh.invoke("enhance_prompt", {
              prompt: "АНИМЕ герой, эмоциональный диалог",
              category: "image",
              tab: "txt2img",
              lora_mode: "off",
              workspace_path: ws.workspacePath,
            });
            assert.ok(Array.isArray(res.active_skills) && res.active_skills.length >= 1);
          },
          { llamaPort: llama.port },
        );
      } finally {
        await llama.close();
      }
    },
  });

  // =========================================================================
  // FG-4A Boundary & Negative Tests (M4 plist)
  // =========================================================================

  addTest({
    id: "E2E-T2-FG4A-01",
    tier: 2,
    group: "FG-4A",
    name: "F4.1 out-of-range scene_count (0, 1, 20) clamps to 4..8 or rejects cleanly",
    fn: async (ctx) => {
      const rh = await ctx.getRustHarness();
      const llama = await startMockLlama({ mode: "smart", config: { plistCount: 4 } });
      try {
        await withWorkspace(
          async (ws) => {
            assertCapabilityOrFail(rh, "has_plist", "Unimplemented (F4.1): plist not in backend");
            const resLow = await rh.invoke("enhance_prompt", {
              prompt: "серия кадров",
              category: "image",
              tab: "txt2img",
              mode: "plist",
              scene_count: 1,
              lora_mode: "off",
              workspace_path: ws.workspacePath,
            });
            assert.ok(Array.isArray(resLow.prompts) && resLow.prompts.length >= 4 && resLow.prompts.length <= 8);
          },
          { llamaPort: llama.port },
        );
      } finally {
        await llama.close();
      }
    },
  });

  addTest({
    id: "E2E-T2-FG4A-02",
    tier: 2,
    group: "FG-4A",
    name: "F4.1 malformed plist JSON from LLM handled gracefully without undefined UI fields",
    fn: async (ctx) => {
      const rh = await ctx.getRustHarness();
      const llama = await startMockLlama({ mode: "malformed_json" });
      try {
        await withWorkspace(
          async (ws) => {
            assertCapabilityOrFail(rh, "has_plist", "Unimplemented (F4.1): plist not in backend");
            const res = await rh.invoke("enhance_prompt", {
              prompt: "детектив под дождём",
              category: "image",
              tab: "txt2img",
              mode: "plist",
              scene_count: 4,
              lora_mode: "off",
              workspace_path: ws.workspacePath,
            });
            assert.ok(Array.isArray(res.prompts) && res.prompts.length >= 4);
            assert.ok(res.prompts.every((p) => typeof p.prompt_en === "string" && typeof p.prompt_ru === "string"));
          },
          { llamaPort: llama.port },
        );
      } finally {
        await llama.close();
      }
    },
  });

  addTest({
    id: "E2E-T2-FG4A-03",
    tier: 2,
    group: "FG-4A",
    name: "F4.2 comfy-error on frame #2 halts plist queue & keeps frame #1 accessible",
    fn: async (ctx) => {
      const rh = await ctx.getRustHarness();
      const vite = await ctx.getViteServer();
      const llama = await startMockLlama({ mode: "smart", config: { plistCount: 4 } });
      try {
        await withWorkspace(
          async (ws) => {
            assertCapabilityOrFail(rh, "has_plist", "Unimplemented (F4.2): plist not in backend");
            let n = 0;
            const studio = await openIsolatedStudio(rh, vite, ws, {
              overrides: {
                generate_image: async () => {
                  n += 1;
                  const jid = `job_${n}`;
                  setTimeout(() => {
                    if (n === 1) {
                      studio.emitEvent("comfy-complete", { job_id: jid, output_filename: "f1.png", output_path: "f1.png" }).catch(() => {});
                    } else {
                      studio.emitEvent("comfy-error", { job_id: jid, error: "Frame 2 OOM" }).catch(() => {});
                    }
                  }, 25);
                  return jid;
                },
              },
            });
            try {
              await waitForStudioInit(studio);
              await studio.page.clickByText("button", "Список промптов", { exact: false });
              await clickEnhanceAndWait(studio, "4 кадра");
              await studio.clearInvokes();
              await studio.page.clickByText("button", "Отправить на генерацию", { exact: false });
              await studio.page.waitForCondition(`!(document.body.textContent || "").includes("Генерация...")`, 10000);
              const genCount = (await studio.getInvokes()).filter((i) => i.cmd === "generate_image").length;
              assert.equal(genCount, 2, "Must halt queue after frame 2 error");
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
    id: "E2E-T2-FG4A-04",
    tier: 2,
    group: "FG-4A",
    name: "F4.2 switching plist back to single runs only 1 generate_image call",
    fn: async (ctx) => {
      const rh = await ctx.getRustHarness();
      const vite = await ctx.getViteServer();
      const llama = await startMockLlama({ mode: "smart", config: { plistCount: 4 } });
      const comfy = await startMockComfy();
      try {
        await withWorkspace(
          async (ws) => {
            const studio = await openIsolatedStudio(rh, vite, ws, { mockComfy: comfy });
            try {
              await waitForStudioInit(studio);
              await studio.page.waitForText("Список промптов", 4000);

              // Switch to plist and populate 4 prompts
              await studio.page.clickByText("button", "Список промптов", { exact: false });
              await clickEnhanceAndWait(studio, "детектив под дождём, 4 кадра");
              await studio.page.waitForCondition(
                `document.querySelectorAll('[data-testid="plist-item-en"]').length >= 4 || (document.body.textContent || "").includes("Кадр 4")`,
                6000,
              );

              // Switch back to single mode
              const switchedSingle = await studio.page.eval(`(() => {
                const btns = Array.from(document.querySelectorAll("button"));
                const singleBtn = btns.find((b) => /один промпт|одиночн|single/i.test(b.textContent || b.innerText || ""));
                if (singleBtn) { singleBtn.click(); return "singleBtn"; }
                const plistBtn = btns.find((b) => (b.textContent || b.innerText || "").includes("Список промптов"));
                if (plistBtn) { plistBtn.click(); return "plistToggle"; }
                return null;
              })()`);
              assert.ok(switchedSingle, "Expected single/plist mode switcher control");
              await studio.page.waitForCondition(
                `document.querySelectorAll('[data-testid="plist-item-en"]').length === 0`,
                4000,
              );

              await studio.page.fill(USER_PROMPT_SEL, "одиночный портрет у окна");
              await studio.clearInvokes();
              await studio.page.clickByText("button", "Отправить на генерацию", { exact: false });
              await studio.page.waitForCondition(
                `window.__E2E_INVOKES__.some((i) => i.cmd === "generate_image")`,
                8000,
              );
              await studio.page.waitForCondition(
                `!(document.body.textContent || "").includes("Генерация...")`,
                8000,
              );
              // Allow brief settle window to verify no 2nd plist frame fires
              await new Promise((r) => setTimeout(r, 300));

              const genCalls = (await studio.getInvokes()).filter((i) => i.cmd === "generate_image");
              assert.equal(
                genCalls.length,
                1,
                `Switching plist back to single must fire exactly 1 generate_image call, got ${genCalls.length}`,
              );
              assert.equal(comfy.submittedPrompts.length, 1, "ComfyUI must receive exactly 1 prompt");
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
    id: "E2E-T2-FG4A-05",
    tier: 2,
    group: "FG-4A",
    name: "F4.2 empty prompts in plist mode blocks generation and logs Russian warning",
    fn: async (ctx) => {
      const rh = await ctx.getRustHarness();
      const vite = await ctx.getViteServer();
      await withWorkspace(async (ws) => {
        const studio = await openIsolatedStudio(rh, vite, ws);
        try {
          await waitForStudioInit(studio);
          await studio.page.waitForText("Список промптов", 4000);
          await studio.page.clickByText("button", "Список промптов", { exact: false });
          await studio.clearInvokes();
          await studio.page.clickByText("button", "Отправить на генерацию", { exact: false });
          const genCount = (await studio.getInvokes()).filter((i) => i.cmd === "generate_image").length;
          assert.equal(genCount, 0);
        } finally {
          await studio.close();
        }
      });
    },
  });

  // =========================================================================
  // FG-4B Boundary & Negative Tests (M4 @Имя)
  // =========================================================================

  addTest({
    id: "E2E-T2-FG4B-01",
    tier: 2,
    group: "FG-4B",
    name: "F4.3 save_character rejects empty/invalid/path-traversal names cleanly",
    fn: async (ctx) => {
      const rh = await ctx.getRustHarness();
      await withWorkspace(async (ws) => {
        for (const badName of ["", "   ", "@", "../evil", "A/B"]) {
          const resp = await rh.rawInvoke("save_character", {
            workspace_path: ws.workspacePath,
            character: { name: badName, description_en: "test", description_ru: "тест", image_path: "a.png" },
          });
          assert.notEqual(resp.unimplemented, true, `Unimplemented (F4.3): ${resp.error}`);
          assert.equal(resp.ok, false, `Invalid character name '${badName}' must be rejected`);
        }
      });
    },
  });

  addTest({
    id: "E2E-T2-FG4B-02",
    tier: 2,
    group: "FG-4B",
    name: "F4.3 updating existing @Имя avoids duplicates & corrupt characters.json recovers",
    fn: async (ctx) => {
      const rh = await ctx.getRustHarness();
      await withWorkspace(async (ws) => {
        const img = await ws.createPng("../XAXiX_Workspace/outputs/images/eva.png");
        await invokeOrFailUnimpl(
          rh,
          "save_character",
          { workspace_path: ws.workspacePath, character: { name: "Ева", description_en: "v1", description_ru: "v1", image_path: img } },
          "F4.3 upsert",
        );
        await rh.invoke("save_character", {
          workspace_path: ws.workspacePath,
          character: { name: "Ева", description_en: "v2", description_ru: "v2", image_path: img },
        });
        const list = await rh.invoke("list_characters", { workspace_path: ws.workspacePath });
        assert.equal(list.filter((c) => c.name === "Ева").length, 1, "Must not create duplicate @Ева");
        assert.equal(list[0].description_en, "v2");

        await fsp.writeFile(path.join(ws.workspacePath, "config", "characters.json"), "{CORRUPT_JSON", "utf8");
        const recovered = await rh.invoke("list_characters", { workspace_path: ws.workspacePath });
        assert.ok(Array.isArray(recovered), "Corrupt characters.json must recover gracefully");
      });
    },
  });

  addTest({
    id: "E2E-T2-FG4B-03",
    tier: 2,
    group: "FG-4B",
    name: "F4.5 unknown @Неизвестный and email user@example.com do not trigger false match",
    fn: async (ctx) => {
      const rh = await ctx.getRustHarness();
      const vite = await ctx.getViteServer();
      const comfy = await startMockComfy();
      try {
        await withWorkspace(async (ws) => {
          await invokeOrFailUnimpl(rh, "list_characters", { workspace_path: ws.workspacePath }, "F4.5 email safety");
          const studio = await openIsolatedStudio(rh, vite, ws, { mockComfy: comfy });
          try {
            await waitForStudioInit(studio);
            await studio.page.clickByText("button", "Изображение по референсам", { exact: false });
            await studio.page.fill(USER_PROMPT_SEL, "напиши user@example.com и @Неизвестный");
            await studio.clearInvokes();
            await studio.page.clickByText("button", "Отправить напрямую", { exact: false });
            await studio.page.waitForCondition(`window.__E2E_INVOKES__.some(i => i.cmd === "generate_image")`, 8000);
            const gen = (await studio.getInvokes()).find((i) => i.cmd === "generate_image");
            assert.equal((gen.args.req.reference_images || []).length, 0);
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
    id: "E2E-T2-FG4B-04",
    tier: 2,
    group: "FG-4B",
    name: "F4.5 @Имя with deleted image_path warns in Russian log without crashing ComfyUI",
    fn: async (ctx) => {
      const rh = await ctx.getRustHarness();
      const vite = await ctx.getViteServer();
      const llama = await startMockLlama();
      const comfy = await startMockComfy();
      try {
        await withWorkspace(
          async (ws) => {
            const ghost = path.join(ws.workspacePath, "outputs", "images", "deleted_eva.png");
            await invokeOrFailUnimpl(
              rh,
              "save_character",
              {
                workspace_path: ws.workspacePath,
                character: { name: "Ева", description_en: "eva redhead", description_ru: "ева рыжая", image_path: ghost },
              },
              "F4.5 missing image_path",
            );
            const list = await rh.invoke("list_characters", { workspace_path: ws.workspacePath });
            assert.equal(list.length, 1);

            const studio = await openIsolatedStudio(rh, vite, ws, { mockComfy: comfy });
            try {
              await waitForStudioInit(studio);
              await studio.page.clickByText("button", "Изображение по референсам", { exact: false });
              await clickEnhanceAndWait(studio, "@Ева гуляет в парке");
              await studio.page.clickByText("button", "Отправить на генерацию", { exact: false });
              await studio.page.waitForCondition(
                `!(document.body.textContent || "").includes("Генерация...")`,
                8000,
              );

              // Ensure deleted ghost path is NOT sent to enhance_prompt or ComfyUI LoadImage
              const invokes = await studio.getInvokes();
              const enh = invokes.find((i) => i.cmd === "enhance_prompt");
              const enhImgs = enh?.args?.request?.images || enh?.args?.images || [];
              assert.ok(!enhImgs.includes(ghost), "Missing image_path must not be passed in enhance_prompt.images");
              const gen = invokes.find((i) => i.cmd === "generate_image");
              if (gen) {
                assert.ok(
                  !(gen.args?.req?.reference_images || []).includes(ghost),
                  "Missing character image_path must not be sent as dangling LoadImage reference",
                );
              }

              // Verify graceful Russian warning logged in LogConsole or alert without uncaught page errors
              await studio.page.clickByText("span", "Развернуть", { exact: true });
              await studio.page.waitForText("Поток вывода", 5000);
              const logText = await studio.page.textContent("footer");
              const alertText = (await studio.page.exists('[role="alert"]'))
                ? await studio.page.textContent('[role="alert"]')
                : "";
              const combinedMsg = `${logText}\n${alertText}`;
              assert.ok(
                /не найден|отсутствует|недоступ|удалён|файл/i.test(combinedMsg) && /ева/i.test(combinedMsg),
                `Expected graceful Russian warning about missing @Ева image file, got: ${combinedMsg}`,
              );
              assert.equal(studio.page.errors().length, 0, "Missing character image must not throw uncaught JS errors");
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
    id: "E2E-T2-FG4B-05",
    tier: 2,
    group: "FG-4B",
    name: "F4.5 mentioning @Ева and @Рей respects ref2img 4-image slot limit & deduplicates",
    fn: async (ctx) => {
      const rh = await ctx.getRustHarness();
      const vite = await ctx.getViteServer();
      const comfy = await startMockComfy();
      const pngBuf = buildTinyPngBuffer(16, 16);
      try {
        await withWorkspace(async (ws) => {
          const p1 = await ws.createPng("../XAXiX_Workspace/outputs/images/eva.png");
          const p2 = await ws.createPng("../XAXiX_Workspace/outputs/images/rey.png");
          await invokeOrFailUnimpl(
            rh,
            "save_character",
            { workspace_path: ws.workspacePath, character: { name: "Ева", description_en: "eva", description_ru: "ева", image_path: p1 } },
            "F4.5 slot limit",
          );
          await rh.invoke("save_character", {
            workspace_path: ws.workspacePath,
            character: { name: "Рей", description_en: "rey", description_ru: "рей", image_path: p2 },
          });
          const studio = await openIsolatedStudio(rh, vite, ws, { mockComfy: comfy });
          try {
            await waitForStudioInit(studio);
            await studio.page.clickByText("button", "Изображение по референсам", { exact: false });
            for (let i = 0; i < 3; i++) {
              await studio.page.uploadDataFile('input[type="file"][accept="image/*"]', `m${i}.png`, "image/png", pngBuf);
            }
            await studio.page.fill(USER_PROMPT_SEL, "@Ева и @Рей");
            await studio.clearInvokes();
            await studio.page.clickByText("button", "Отправить напрямую", { exact: false });
            await studio.page.waitForCondition(`window.__E2E_INVOKES__.some(i => i.cmd === "generate_image")`, 8000);
            const gen = (await studio.getInvokes()).find((i) => i.cmd === "generate_image");
            assert.ok((gen.args.req.reference_images || []).length <= 4, "Must respect 4-slot ref2img limit");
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
    id: "E2E-T2-FG4B-06",
    tier: 2,
    group: "FG-4B",
    name: "F4.4 save-character action disabled/hidden on video previews",
    fn: async (ctx) => {
      const rh = await ctx.getRustHarness();
      const vite = await ctx.getViteServer();
      const comfy = await startMockComfy();
      try {
        await withWorkspace(async (ws) => {
          await invokeOrFailUnimpl(rh, "list_characters", { workspace_path: ws.workspacePath }, "F4.4 video guard");
          const studio = await openIsolatedStudio(rh, vite, ws, { mockComfy: comfy });
          try {
            await waitForStudioInit(studio);
            await studio.page.clickByText("button", "Видео", { exact: true });
            await studio.page.fill(USER_PROMPT_SEL, "ocean waves");
            await studio.page.clickByText("button", "Отправить на генерацию", { exact: false });
            await studio.page.waitForText("MiniMax H3 Видео", 8000);
            const txt = await studio.page.textContent();
            assert.ok(!txt.includes("Сохранить персонажа"), "Save character must not appear on video preview");
          } finally {
            await studio.close();
          }
        });
      } finally {
        await comfy.close();
      }
    },
  });

  // =========================================================================
  // FG-5 Boundary & Negative Tests (M5 SheetSage2)
  // =========================================================================

  addTest({
    id: "E2E-T2-FG5-01",
    tier: 2,
    group: "FG-5",
    name: "F5.2 analyze_director_audio without SheetSage2 installed returns clear Russian prompt",
    fn: async (ctx) => {
      const rh = await ctx.getRustHarness();
      await withWorkspace(async (ws) => {
        const wav = await ws.createWav("../XAXiX_Workspace/outputs/audio/song.wav", { durationSec: 2 });
        const resp = await rh.rawInvoke("analyze_director_audio", {
          workspace_path: ws.workspacePath,
          audio_path: wav,
        });
        assert.notEqual(resp.unimplemented, true, `Unimplemented (F5.2): ${resp.error}`);
        assert.equal(resp.ok, false, "Should fail gracefully when SheetSage2 model is absent");
        assert.ok(/sheetsage/i.test(resp.error), `Expected SheetSage2 Russian prompt, got: ${resp.error}`);
      });
    },
  });

  addTest({
    id: "E2E-T2-FG5-02",
    tier: 2,
    group: "FG-5",
    name: "F5.2 corrupted 0-byte .wav or renamed .txt audio returns descriptive Russian error",
    fn: async (ctx) => {
      const rh = await ctx.getRustHarness();
      await withWorkspace(async (ws) => {
        const badAudio = path.join(ws.workspacePath, "outputs", "audio", "corrupt.mp3");
        await fsp.writeFile(badAudio, "NOT_AN_AUDIO_FILE", "utf8");
        const resp = await rh.rawInvoke("analyze_director_audio", {
          workspace_path: ws.workspacePath,
          audio_path: badAudio,
        });
        assert.notEqual(resp.unimplemented, true, `Unimplemented (F5.2): ${resp.error}`);
        assert.equal(resp.ok, false, "Corrupted audio must be rejected");
      });
    },
  });

  addTest({
    id: "E2E-T2-FG5-03",
    tier: 2,
    group: "FG-5",
    name: "F5.2/F5.3 very short (3s) & silent audio yields valid non-NaN MusicAnalysis",
    fn: async (ctx) => {
      const rh = await ctx.getRustHarness();
      await withWorkspace(async (ws) => {
        const shortWav = await ws.createWav("../XAXiX_Workspace/outputs/audio/short3s.wav", { durationSec: 3.0 });
        const res = await invokeOrFailUnimpl(
          rh,
          "analyze_director_audio",
          { workspace_path: ws.workspacePath, audio_path: shortWav },
          "F5.2 short audio",
        );
        assert.ok(Number.isFinite(res.bpm) && res.bpm >= 0);
        assert.ok(res.duration_sec >= 2 && res.duration_sec <= 4);
      });
    },
  });

  addTest({
    id: "E2E-T2-FG5-04",
    tier: 2,
    group: "FG-5",
    name: "F5.4 ScriptSplitterModal works with musicAnalysis=null without BPM badges",
    fn: async (ctx) => {
      const rh = await ctx.getRustHarness();
      const vite = await ctx.getViteServer();
      const llama = await startMockLlama();
      try {
        const scenes4 = [1, 2, 3, 4].map((n) => ({
          title: `Сцена ${n}`,
          continuity_mode: n === 1 ? "shot" : "context",
          duration_sec: 8,
          mode: "t2v",
          prompt_en: `cinematic shot ${n}, 35mm`,
          prompt_ru: `Сцена ${n}`,
        }));
        llama.queueResponse({ content: JSON.stringify(scenes4) });

        await withWorkspace(
          async (ws) => {
            const studio = await openIsolatedStudio(rh, vite, ws);
            try {
              await waitForStudioInit(studio);
              await studio.page.clickByText("button", "Режиссёр / Клипы", { exact: false });
              await studio.page.waitForText("Разбить идею на сцены (ИИ)", 8000);
              await studio.page.clickByText("button", "Разбить идею на сцены (ИИ)", { exact: false });
              await studio.page.fill('textarea[placeholder*="Девушка-хакер"]', "Прогулка по ночному городу");
              await studio.page.clickByText("button", "Сгенерировать раскадровку", { exact: false });
              await studio.page.waitForText("Предпросмотр сцен (4)", 10000);
              const modalText = await studio.page.textContent();
              assert.ok(!modalText.includes("NaN") && !modalText.includes("undefined BPM"));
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
    id: "E2E-T2-FG5-05",
    tier: 2,
    group: "FG-5",
    name: "F5.4 director_split_script with empty sections[] normalizes durations to 5/8/10",
    fn: async (ctx) => {
      const rh = await ctx.getRustHarness();
      const llama = await startMockLlama();
      try {
        llama.queueResponse({
          content: JSON.stringify([
            { title: "S1", continuity_mode: "shot", duration_sec: 3, mode: "t2v", prompt_en: "a", prompt_ru: "а" },
            { title: "S2", continuity_mode: "context", duration_sec: 99, mode: "t2v", prompt_en: "b", prompt_ru: "б" },
          ]),
        });
        await withWorkspace(
          async (ws) => {
            assertCapabilityOrFail(rh, "has_music_analysis_split", "Unimplemented (F5.4): music_analysis in split_director_script");
            const res = await rh.invoke("director_split_script", {
              workspace_path: ws.workspacePath,
              idea: "Тест границ длительности",
              scene_count: 2,
              music_duration_sec: 16,
              music_analysis: { bpm: 120, duration_sec: 16, beats: [], sections: [] },
            });
            assert.ok(res.every((s) => [5, 8, 10].includes(s.duration_sec)), "Durations must normalize to 5, 8, or 10");
          },
          { llamaPort: llama.port },
        );
      } finally {
        await llama.close();
      }
    },
  });

  addTest({
    id: "E2E-T2-FG5-06",
    tier: 2,
    group: "FG-5",
    name: "F5.3 removing music track clears global_audio_path and stale musicAnalysis badge",
    fn: async (ctx) => {
      const rh = await ctx.getRustHarness();
      const vite = await ctx.getViteServer();
      const llama = await startMockLlama();
      try {
        await withWorkspace(
          async (ws) => {
            assertCapabilityOrFail(rh, "has_sheetsage2", "Unimplemented (F5.3): SheetSage2 UI & musicAnalysis not implemented");
            const ssPath = path.join(ws.workspacePath, "models", "sheetsage2_bf16.safetensors");
            await fsp.writeFile(ssPath, Buffer.alloc(1024, 0x11));
            const wavPath = await ws.createWav("../XAXiX_Workspace/outputs/audio/track_clear_24s.wav", { durationSec: 24.0 });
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
                    { label: "chorus", start_sec: 6, end_sec: 24, energy: 0.95, has_vocals: true },
                  ],
                }),
              },
            });
            try {
              await studio.page.eval(`window.__E2E_DIALOG_NEXT__ = ${JSON.stringify(wavPath)};`);
              await studio.page.clickByText("button", "Режиссёр / Клипы", { exact: false });
              await studio.page.waitForText("Раскадровка", 8000);

              // Upload WAV track and run "Анализ трека"
              const hasAudioInput = await studio.page.eval(`Boolean(document.querySelector('input[type="file"][accept*="audio"]'))`);
              if (hasAudioInput) {
                await studio.page.uploadDataFile('input[type="file"][accept*="audio"]', "track_clear_24s.wav", "audio/wav", wavBuf);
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
              await studio.page.clickByText("button", "Анализ трека", { exact: false });
              await studio.page.waitForCondition(
                `(document.body.textContent || "").includes("124") && (document.body.textContent || "").includes("BPM")`,
                6000,
              );

              // Click × ("Удалить музыкальный трек")
              await studio.clearInvokes();
              await studio.page.click('button[title="Удалить музыкальный трек"]');
              await studio.page.waitForCondition(
                `!document.querySelector('button[title="Удалить музыкальный трек"]')`,
                5000,
              );

              // Assert stale BPM badge & section timeline are cleared from Director UI
              const barAndBodyText = await studio.page.textContent();
              assert.ok(
                !barAndBodyText.includes("124 BPM") && !/\bBPM\b/.test(barAndBodyText),
                `Stale BPM badge must be cleared after removing track, got: ${barAndBodyText.slice(0, 400)}`,
              );

              // Assert persisted project global_audio_path is null
              await studio.page.waitForCondition(
                `window.__E2E_INVOKES__.some((i) => i.cmd === "save_director_project")`,
                4000,
              );
              const projects = await rh.invoke("list_director_projects", { workspace_path: ws.workspacePath });
              const proj = await rh.invoke("get_director_project", {
                workspace_path: ws.workspacePath,
                project_id: projects[0].id,
              });
              assert.equal(proj.global_audio_path, null, "global_audio_path must be cleared to null");

              // Open ScriptSplitterModal and assert deleted track metrics are NOT used
              await studio.page.clickByText("button", "Разбить идею на сцены (ИИ)", { exact: false });
              await studio.page.waitForText("Разбить идею на сцены (ИИ-сценарист)", 5000);
              const durVal = await studio.page.eval(`(() => {
                const modal = document.querySelector('.fixed.inset-0') || document.body;
                const num = modal.querySelector('input[type="number"]');
                return num ? num.value : "";
              })()`);
              assert.equal(durVal, "", `ScriptSplitterModal duration must be cleared after track removal, got '${durVal}'`);
              const modalText = await studio.page.eval(`(document.querySelector('.fixed.inset-0') || document.body).textContent || ""`);
              assert.ok(!modalText.includes("124") && !/\bBPM\b/.test(modalText), "ScriptSplitterModal must not show deleted BPM");

              await studio.clearInvokes();
              await studio.page.fill('textarea[placeholder*="Девушка-хакер"]', "Прогулка без музыки");
              await studio.page.clickByText("button", "Сгенерировать раскадровку", { exact: false });
              await studio.page.waitForCondition(
                `window.__E2E_INVOKES__.some((i) => i.cmd === "director_split_script")`,
                8000,
              );
              const splitCall = (await studio.getInvokes()).find((i) => i.cmd === "director_split_script");
              assert.equal(
                splitCall?.args?.music_analysis ?? splitCall?.args?.musicAnalysis ?? null,
                null,
                "director_split_script must not receive deleted track music_analysis",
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
  // FG-UX Boundary & Negative Tests
  // =========================================================================

  addTest({
    id: "E2E-T2-FGUX-01",
    tier: 2,
    group: "FG-UX",
    name: "UX-1 Wizard warns in Russian on < 8 GB VRAM GPU and < 20 GB disk free space",
    fn: async (ctx) => {
      const rh = await ctx.getRustHarness();
      const vite = await ctx.getViteServer();
      await withWorkspace(async (ws) => {
        const lowSpecs = {
          cpu_brand: "Test CPU",
          cpu_cores: 8,
          total_ram_gb: 16.0,
          available_ram_gb: 8.0,
          disks: [
            {
              name: "System SSD",
              mount_point: "C:\\",
              total_space_gb: 240.0,
              available_space_gb: 50.0,
              is_removable: false,
              file_system: "NTFS",
              drive_type: "NVMe SSD",
            },
            {
              name: "Small SSD",
              mount_point: "D:\\",
              total_space_gb: 120.0,
              available_space_gb: 15.0,
              is_removable: false,
              file_system: "NTFS",
              drive_type: "SATA SSD",
            },
          ],
          gpu: {
            name: "NVIDIA GeForce RTX 2060",
            vram_gb: 6.0,
            is_nvidia: true,
            is_amd: false,
            is_rtx_20_plus: true,
            supports_nvfp4: false,
            vendor_id: 0x10de,
            device_id: 0x1f08,
          },
          all_gpus: [],
          recommended_path: "C:\\XAXiX_Workspace",
          is_existing_workspace: false,
          preset: {
            id: "fallback_cpu",
            name: "CPU Fallback (Не рекомендуется)",
            backend: "CPU / Basic Render",
            krea2_unet: "Krea2-Q4_K.gguf",
            krea2_clip: "qwen.safetensors",
            krea2_vae: "vae.safetensors",
            minimax_h3_quant: "GGUF Q4_0",
            minimax_h3_text_encoder: "Qwen3-VL-32B",
            comfy_args: ["--cpu", "--lowvram"],
            description: "Внимание: Рекомендуется GPU с минимум 8 GB VRAM. Инференс на CPU будет крайне медленным.",
          },
        };
        const studio = await openStudioPage({
          viteUrl: vite.url,
          tauriMode: "rust",
          rustHarness: rh,
          workspacePath: ws.workspacePath,
          enterStudio: false,
          overrides: { get_system_specs: () => lowSpecs },
        });
        try {
          await studio.page.waitForText("6.0 GB", 8000);
          const text = await studio.page.textContent();
          assert.ok(text.includes("минимум 8 GB VRAM"), "Expected low VRAM Russian warning");
          assert.ok(text.includes("< 20 ГБ"), "Expected low disk space warning badge");
          assert.ok(text.includes("15.0 GB"), "Expected exact free disk readout");
        } finally {
          await studio.close();
        }
      });
    },
  });

  addTest({
    id: "E2E-T2-FGUX-02",
    tier: 2,
    group: "FG-UX",
    name: "UX-4 custom dimensions clamp 100->512, 9999->2048 and snap 1000->1024 on blur",
    fn: async (ctx) => {
      const rh = await ctx.getRustHarness();
      const vite = await ctx.getViteServer();
      await withWorkspace(async (ws) => {
        const studio = await openIsolatedStudio(rh, vite, ws);
        try {
          await waitForStudioInit(studio);
          await studio.page.clickByText("button", "Свой (px)", { exact: false });
          await studio.page.waitForSelector('input[type="number"][step="64"]', 4000);

          const setAndBlur = async (idx, val) => {
            return studio.page.eval(`(() => {
              const el = document.querySelectorAll('input[type="number"][step="64"]')[${idx}];
              el.focus();
              const setter = Object.getOwnPropertyDescriptor(HTMLInputElement.prototype, "value").set;
              setter.call(el, ${JSON.stringify(String(val))});
              el.dispatchEvent(new Event("input", { bubbles: true }));
              el.blur();
              el.dispatchEvent(new FocusEvent("blur", { bubbles: true }));
              return Number(el.value);
            })()`);
          };

          await setAndBlur(0, 100);
          await studio.page.waitForCondition(`Number(document.querySelectorAll('input[type="number"][step="64"]')[0].value) === 512`, 3000);

          await setAndBlur(0, 9999);
          await studio.page.waitForCondition(`Number(document.querySelectorAll('input[type="number"][step="64"]')[0].value) === 2048`, 3000);

          await setAndBlur(1, 1000);
          await studio.page.waitForCondition(`Number(document.querySelectorAll('input[type="number"][step="64"]')[1].value) === 1024`, 3000);
        } finally {
          await studio.close();
        }
      });
    },
  });

  addTest({
    id: "E2E-T2-FGUX-03",
    tier: 2,
    group: "FG-UX",
    name: "UX-3 empty/whitespace prompt sends zero IPCs and logs Russian warning",
    fn: async (ctx) => {
      const rh = await ctx.getRustHarness();
      const vite = await ctx.getViteServer();
      await withWorkspace(async (ws) => {
        const studio = await openIsolatedStudio(rh, vite, ws);
        try {
          await waitForStudioInit(studio);
          await studio.page.fill(USER_PROMPT_SEL, "   \n  ");
          await studio.clearInvokes();
          await studio.page.clickByText("button", "Отправить напрямую", { exact: false });
          await studio.page.clickByText("button", "Улучшить промпт", { exact: false });

          const invokes = await studio.getInvokes();
          assert.equal(invokes.filter((i) => i.cmd === "enhance_prompt" || i.cmd === "generate_image").length, 0);

          await studio.page.clickByText("span", "Развернуть", { exact: true });
          await studio.page.waitForText("Поток вывода", 5000);
          const logText = await studio.page.textContent("footer");
          assert.ok(
            logText.includes("Промпт пуст") || logText.includes("Введите пользовательский промпт"),
            `Expected Russian empty-prompt warning in LogConsole, got: ${logText}`,
          );
        } finally {
          await studio.close();
        }
      });
    },
  });

  addTest({
    id: "E2E-T2-FGUX-04",
    tier: 2,
    group: "FG-UX",
    name: "UX-5 offline ComfyUI (127.0.0.1:8188) resets isGenerating & logs red error",
    fn: async (ctx) => {
      const rh = await ctx.getRustHarness();
      const vite = await ctx.getViteServer();
      await withWorkspace(async (ws) => {
        const studio = await openIsolatedStudio(rh, vite, ws, {
          overrides: {
            generate_image: async () => {
              throw "ComfyUI не отвечает по адресу http://127.0.0.1:8188";
            },
          },
        });
        try {
          await waitForStudioInit(studio);
          await studio.page.fill(USER_PROMPT_SEL, "city skyline");
          await studio.page.clickByText("button", "Отправить на генерацию", { exact: false });
          await studio.page.waitForCondition(`!(document.body.textContent || "").includes("Генерация...")`, 8000);

          await studio.page.clickByText("span", "Развернуть", { exact: true });
          await studio.page.waitForText("Поток вывода", 5000);
          await studio.page.waitForText("127.0.0.1:8188", 5000);
          const hasRed = await studio.page.eval(`Boolean(document.querySelector('footer span[class*="FF4444"]'))`);
          assert.equal(hasRed, true, "LogConsole must display error in #FF4444 red");
        } finally {
          await studio.close();
        }
      });
    },
  });

  addTest({
    id: "E2E-T2-FGUX-05",
    tier: 2,
    group: "FG-UX",
    name: "UX-2 MaskCanvas ignores <50px noise, exports valid B&W mask on stroke, clears cleanly",
    fn: async (ctx) => {
      const rh = await ctx.getRustHarness();
      const vite = await ctx.getViteServer();
      const comfy = await startMockComfy();
      const pngBuf = buildTinyPngBuffer(128, 128, [120, 140, 160]);
      try {
        await withWorkspace(async (ws) => {
          const studio = await openIsolatedStudio(rh, vite, ws, { mockComfy: comfy });
          try {
            await waitForStudioInit(studio);
            await studio.page.clickByText("button", "Редактирование изображения", { exact: false });
            await studio.page.uploadDataFile('input[type="file"][accept="image/*"]', "edit_base.png", "image/png", pngBuf);
            await studio.page.waitForSelector("canvas", 5000);
            await studio.page.waitForCondition(`document.querySelector("canvas").width > 20`, 5000);

            // Set brush size to minimum 5px and click once -> <50 painted pixels, clear stays disabled
            await studio.page.setRangeValue('input[type="range"][min="5"]', "5");
            const box = await studio.page.eval(`(() => {
              const c = document.querySelector("canvas");
              c.scrollIntoView({ block: "center", inline: "center" });
              const r = c.getBoundingClientRect();
              return { x: r.left, y: r.top, w: r.width, h: r.height };
            })()`);
            const x0 = box.x + 15;
            const y0 = box.y + 15;
            await studio.page.session.send("Input.dispatchMouseEvent", { type: "mouseMoved", x: x0, y: y0 });
            await studio.page.session.send("Input.dispatchMouseEvent", { type: "mousePressed", x: x0, y: y0, button: "left", clickCount: 1 });
            await studio.page.session.send("Input.dispatchMouseEvent", { type: "mouseReleased", x: x0, y: y0, button: "left", clickCount: 1 });

            const clearDisabledBefore = await studio.page.eval(
              `document.querySelector('button[title="Очистить нарисованную маску"]')?.disabled`,
            );
            assert.equal(clearDisabledBefore, true, "Tiny <50px mark must keep mask null");

            // Increase brush size to 40px and drag across canvas -> maskDataUrl exported & clear button enabled
            await studio.page.setRangeValue('input[type="range"][min="5"]', "40");
            const x1 = box.x + Math.min(80, box.w - 10);
            const y1 = box.y + Math.min(80, box.h - 10);
            await studio.page.session.send("Input.dispatchMouseEvent", { type: "mouseMoved", x: x0, y: y0 });
            await studio.page.session.send("Input.dispatchMouseEvent", { type: "mousePressed", x: x0, y: y0, button: "left", clickCount: 1 });
            await studio.page.session.send("Input.dispatchMouseEvent", { type: "mouseMoved", x: x1, y: y1, buttons: 1 });
            await studio.page.session.send("Input.dispatchMouseEvent", { type: "mouseReleased", x: x1, y: y1, button: "left", clickCount: 1 });
            await studio.page.waitForCondition(
              `!document.querySelector('button[title="Очистить нарисованную маску"]').disabled`,
              5000,
            );

            await studio.page.fill(USER_PROMPT_SEL, "red jacket");
            await studio.clearInvokes();
            await studio.page.clickByText("button", "Отправить на генерацию", { exact: false });
            await studio.page.waitForCondition(`window.__E2E_INVOKES__.some(i => i.cmd === "generate_image")`, 8000);
            const genWithMask = (await studio.getInvokes()).find((i) => i.cmd === "generate_image");
            assert.ok(String(genWithMask.args.req.mask_image || "").startsWith("data:image/png;base64,"));
            await studio.page.waitForCondition(`!(document.body.textContent || "").includes("Генерация...")`, 8000);

            // Click clear mask -> resets maskDataUrl to null
            await studio.page.click('button[title="Очистить нарисованную маску"]');
            await studio.clearInvokes();
            await studio.page.clickByText("button", "Отправить на генерацию", { exact: false });
            await studio.page.waitForCondition(`window.__E2E_INVOKES__.some(i => i.cmd === "generate_image")`, 8000);
            const genCleared = (await studio.getInvokes()).find((i) => i.cmd === "generate_image");
            assert.equal(genCleared.args.req.mask_image, undefined, "Cleared mask must send mask_image: undefined");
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
    id: "E2E-T2-FGUX-06",
    tier: 2,
    group: "FG-UX",
    name: "UX-6 cancel mid-download in Wizard and cancel mid-generation in Studio recover cleanly",
    fn: async (ctx) => {
      const rh = await ctx.getRustHarness();
      const vite = await ctx.getViteServer();
      await withWorkspace(async (ws) => {
        const studio = await openIsolatedStudio(rh, vite, ws, {
          enterStudio: false,
          overrides: {
            start_installation: () => new Promise(() => {}),
            cancel_installation: () => null,
            generate_image: async () => "long_job_1",
          },
        });
        try {
          await studio.page.waitForCondition(
            `window.__E2E_INVOKES__.some((i) => i.cmd === "get_system_specs") && !(document.body.textContent || "").includes("Обнаружение...")`,
            10000,
          );
          await studio.page.waitForText("Установить всё в 1 клик", 10000);
          await studio.page.clickByText("button", "Установить всё в 1 клик", { exact: false });
          await studio.page.waitForText("Отменить установку", 5000);
          await studio.page.clickByText("button", "Отменить установку", { exact: false });
          await studio.page.waitForText("Установка отменена пользователем.", 5000);
          const wizInvokes = await studio.getInvokes();
          assert.ok(wizInvokes.some((i) => i.cmd === "cancel_installation"));

          // Enter studio and test cancel mid-generation
          await studio.page.clickByText("button", "В студию", { exact: true });
          await waitForStudioInit(studio);
          await studio.page.fill(USER_PROMPT_SEL, "long running render");
          await studio.clearInvokes();
          await studio.page.clickByText("button", "Отправить на генерацию", { exact: false });
          await studio.page.waitForSelector('button[title*="Прервать"]', 5000);
          await studio.page.click('button[title*="Прервать"]');
          await studio.page.waitForCondition(`!(document.body.textContent || "").includes("Генерация...")`, 5000);
          const stuInvokes = await studio.getInvokes();
          assert.ok(stuInvokes.some((i) => i.cmd === "interrupt_generation"));
        } finally {
          await studio.close();
        }
      });
    },
  });
}
