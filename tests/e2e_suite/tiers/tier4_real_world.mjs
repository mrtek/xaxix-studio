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
  fileImageInput: 'input[type="file"][accept="image/*"]',
  fileAudioInput: 'input[type="file"][accept="audio/*"]',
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
    throw new Error(
      errorMsg || `Expected UI text '${text}' not found within ${timeoutMs}ms. Visible excerpt: ${body.slice(0, 300)}`,
    );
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
  assert.ok(box && box.w > 20 && box.h > 20, "MaskCanvas <canvas> missing valid dimensions");

  const startX = box.x + box.w * 0.25;
  const startY = box.y + box.h * 0.3;
  const endX = box.x + box.w * 0.75;
  const endY = box.y + box.h * 0.7;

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

function buildValidKrea2PlistHandler(count = 5) {
  const prefix =
    "A candid cinematic 35mm photograph of a gritty detective in his late 30s wearing a weathered olive trenchcoat and fedora under heavy evening rain in a neon-drenched alleyway, sharp facial features, wet wool texture, warm amber streetlight reflections on slick cobblestones, shallow depth of field.";
  const scenes = [
    "He crouches beside a flickering neon puddle examining a brass locket with intense focus as raindrops fall around him.",
    "He rises slowly and looks down the misty alley toward a distant glowing diner sign, steam rising from a street grate.",
    "He steps under a dimly lit awning and flips open a damp leather notebook under warm tungsten light.",
    "He walks briskly past wet brick storefronts with coat collar raised, reflections shimmering in shop windows.",
    "He pauses at a crosswalk beneath amber traffic lights, holding an evidence bag toward the camera in sharp focus.",
    "He enters a quiet subway stairwell lit by fluorescent tubes, glancing back over his shoulder into the rain.",
  ];
  return async () => ({
    content: JSON.stringify({
      prompt_en: `${prefix} ${scenes[0]}`,
      prompt_ru: "Детектив в плаще ищет улики на мокрой ночной улице под дождём.",
      selected_loras: [],
      prompts: Array.from({ length: count }, (_, i) => ({
        title: `Кадр ${i + 1}`,
        prompt_en: `${prefix} ${scenes[i % scenes.length]}`,
        prompt_ru: `Кадр ${i + 1}: детектив в дождливом городе.`,
      })),
    }),
  });
}

export function registerTests(addTest) {
  // E2E-T4-01: First-Time Creator Setup & plist Storyboard Series (5 frames)
  addTest({
    id: "E2E-T4-01",
    tier: 4,
    group: "FG-4A",
    name: "First-time Creator Setup on Wizard -> mmproj check -> plist 5-frame storyboard -> sequential ComfyUI render",
    fn: async (ctx) => {
      const rh = await ctx.getRustHarness();
      const vite = await ctx.getViteServer();
      const llama = await startMockLlama({ handler: buildValidKrea2PlistHandler(5) });
      const comfy = await startMockComfy();

      try {
        await withWorkspace(
          async (ws) => {
            // 1. Verify hardware recommendation & Wizard UI (UX-1)
            const specs = await rh.invoke("get_system_specs");
            assert.ok(specs.recommended_path && specs.recommended_path.endsWith("XAXiX_Workspace"), "UX-1: expected single XAXiX_Workspace path");

            const studio = await openStudioPage({
              viteUrl: vite.url,
              tauriMode: "rust",
              rustHarness: rh,
              mockComfy: comfy,
              workspacePath: ws.workspacePath,
              enterStudio: false,
            });

            try {
              await studio.page.waitForText("Авто-конфигурация железа", 8000);
              await studio.page.waitForCondition(
                `window.__E2E_INVOKES__.some((i) => i.cmd === "get_system_specs") && (document.body.textContent || "").includes(${JSON.stringify(specs.gpu.name)})`,
                8000,
              );
              const wizardText = await studio.page.textContent();
              assert.ok(wizardText.includes(specs.gpu.name), "WizardScreen must display detected GPU name");

              // 2. Verify mmproj presence in component manifest (F2.1)
              const components = await rh.invoke("get_components_status", { workspace_path: ws.workspacePath });
              const mmprojItem = components.find(
                (c) => String(c.id).toLowerCase().includes("mmproj") || String(c.name).toLowerCase().includes("mmproj"),
              );
              assert.ok(
                mmprojItem,
                "M2 F2.1 unimplemented: Gemma 4 E4B mmproj entry missing from get_components_status manifest",
              );

              // Enter Studio
              await studio.page.clickByText("button", "В студию", { exact: true });
              await studio.page.waitForCondition(
                `Boolean(document.body && !(document.body.textContent || "").includes("Авто-конфигурация железа"))`,
                8000,
              );
              await waitForStudioSettled(studio);

              // 3. Confirm default always_on LoRAs visible in UI (F1.7)
              await studio.page.waitForText("Подключённые LoRA (2)", 6000);

              // 4. Switch to plist (5 scenes) (F4.1)
              await waitForPageText(
                studio.page,
                "Список промптов",
                2500,
                "M4 F4.1 unimplemented: 'Список промптов' (plist) mode missing in txt2img",
              );
              await studio.page.clickByText("button", "Список промптов");
              await studio.page.fill(SEL.userPrompt, "Детектив в плаще ищет улики в дождливом городе");
              await studio.page.clickByText("button", "Улучшить промпт");

              await waitForPageText(studio.page, "Кадр 5", 10000);

              // Verify F1.1, F1.2, F1.5 on captured LLM request & result
              assert.ok(llama.requests.length >= 1, "Expected /v1/chat/completions call");
              const reqBody = llama.lastRequest().body;
              assert.equal(reqBody.cache_prompt, true, "F1.1: cache_prompt must be true");
              assert.equal(reqBody.chat_template_kwargs?.enable_thinking, false, "F1.1: enable_thinking must be false");
              assert.equal(reqBody.thinking_budget_tokens, 0, "F1.1: thinking_budget_tokens must be 0");

              // 5. Queue sequential 5-frame generation (F4.2 + UX-5 + F1.6)
              await studio.clearInvokes();
              await studio.page.clickByText("button", "Отправить на генерацию");
              await studio.page.waitForCondition(
                `window.__E2E_INVOKES__.filter((i) => i.cmd === "generate_image").length === 5`,
                15000,
              );
              await waitForHostCondition(
                () => comfy.submittedPrompts.length >= 5,
                10000,
                "Expected 5 sequential ComfyUI graph submissions",
              );
              await studio.page.waitForCondition(
                `!(document.body.textContent || "").includes("Остановить")`,
                8000,
              );

              const invokes = await studio.getInvokes();
              const stopIdx = invokes.findIndex((i) => i.cmd === "stop_llm");
              const firstGenIdx = invokes.findIndex((i) => i.cmd === "generate_image");
              assert.ok(stopIdx >= 0 && firstGenIdx > stopIdx, "UX-5: stop_llm must precede ComfyUI generation");
              assert.equal(comfy.submittedPrompts.length, 5, "Expected 5 sequential ComfyUI graph submissions");
              for (const sub of comfy.submittedPrompts) {
                assertComfyGraphValid(sub.prompt);
              }
            } finally {
              await studio.close();
            }
          },
          { llamaPort: llama.port, comfyPort: comfy.port, installAlwaysOnLoras: true },
        );
      } finally {
        await comfy.close();
        await llama.close();
      }
    },
  });

  // E2E-T4-02: Anime Stylist with Custom .zip Skill, Pre-Filtered LoRAs & Hires Fix 2x (9:16)
  addTest({
    id: "E2E-T4-02",
    tier: 4,
    group: "FG-3",
    name: "Anime Stylist: .zip custom skill import -> pre-filtered LoRAs -> slider 0.85 -> 9:16 Hires Fix 2x",
    fn: async (ctx) => {
      const rh = await ctx.getRustHarness();
      const vite = await ctx.getViteServer();
      const llama = await startMockLlama({
        mode: "smart",
        config: {
          promptEn:
            "2D anime illustration of a crimson-haired mage girl holding a blazing arcane staff atop a windswept cliff, vibrant cel shading, clean crisp lineart, dramatic embers swirling against twilight clouds, dynamic low-angle composition.",
          promptRu: "Аниме-иллюстрация девушки-мага с огненным посохом на скале.",
          selectedLoras: [
            {
              id: "test_anime_mage",
              filename: "anime_cel_test.safetensors",
              weight: 0.9,
              reason: "Аниме стиль",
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
            await ws.installDummyLora("anime_cel_test.safetensors");

            const zipPath = await ws.createZip("anime_lighting.zip", [
              {
                name: "anime_lighting/SKILL.md",
                content:
                  "---\nname: Аниме Освещение\nmode: auto\nkeywords: [аниме, маг]\ntabs: [txt2img]\n---\nANIME_LIGHTING_ZIP_SKILL: Emphasize sharp cel-shaded rim highlights.\n",
              },
            ]);

            const studio = await openStudioPage({
              viteUrl: vite.url,
              tauriMode: "rust",
              rustHarness: rh,
              mockComfy: comfy,
              workspacePath: ws.workspacePath,
              enterStudio: true,
              overrides: {
                "plugin:dialog|open": () => zipPath,
              },
            });

            try {
              await waitForStudioSettled(studio);
              // 1. SettingsView -> import .zip skill -> set always (F3.3, F3.4)
              await studio.page.clickByText("button", "Настройки");
              await waitForPageText(
                studio.page,
                "Навыки",
                2500,
                "M3 F3.4 unimplemented: SettingsView lacks AI Skills table & .zip import UI",
              );

              await studio.page.eval(`(() => {
                const btns = Array.from(document.querySelectorAll("button"));
                const target = btns.find((b) => /импорт|добавить навык|загрузить/i.test(b.textContent || ""));
                if (target) target.click();
              })()`);
              await waitForPageText(studio.page, "Аниме Освещение", 4000, "Imported .zip skill not visible in SettingsView");

              // 2. Back to txt2img -> enhance anime prompt
              await studio.page.clickByText("button", "Изображения");
              await studio.page.fill(SEL.userPrompt, "аниме девушка-маг с огненным посохом");
              await studio.page.clickByText("button", "Улучшить промпт");
              await studio.page.waitForCondition(
                `(() => { const el = document.querySelector(${JSON.stringify(SEL.enhancedEn)}); return el && el.value.includes("mage girl"); })()`,
                10000,
              );

              // F1.4: photoreal LoRAs excluded pre-LLM
              const sysPrompt = llama.lastRequest().body.messages[0].content;
              assert.ok(!sysPrompt.includes("skindetails_krea2_loraholic.safetensors"), "Photoreal LoRA leaked on anime prompt");
              assert.ok(sysPrompt.includes("ANIME_LIGHTING_ZIP_SKILL"), "Custom .zip skill must be injected into system prompt");

              // 3. Remove one LoRA & adjust remaining slider to 0.85 (F1.7)
              if (await studio.page.exists(SEL.removeLoraBtn)) {
                const countBefore = await studio.page.eval(`document.querySelectorAll(${JSON.stringify(SEL.removeLoraBtn)}).length`);
                if (countBefore > 1) {
                  await studio.page.click(SEL.removeLoraBtn);
                }
              }
              await studio.page.setRangeValue(SEL.loraRangeInput, "0.85");

              // 4. Select 9:16 + Hires Fix 2x (UX-3, UX-4)
              await studio.page.clickByText("button", "9:16");
              await studio.page.click('button[title="Переключить Hires Fix 2x"]');

              await studio.page.clickByText("button", "Отправить на генерацию");
              await studio.page.waitForCondition(
                `window.__E2E_INVOKES__.some((i) => i.cmd === "generate_image")`,
                8000,
              );
              const genInvoke = (await studio.getInvokes()).find((i) => i.cmd === "generate_image");
              const req = genInvoke.args.req || genInvoke.args;
              assert.equal(req.width, 768, "9:16 width should be 768");
              assert.equal(req.height, 1344, "9:16 height should be 1344");
              assert.equal(req.hires_fix, true, "Hires Fix 2x must be enabled");
              assert.equal(req.steps, 9, "Hires Fix 2x must use 9 steps (not draft 5)");
              assert.ok(
                req.selected_loras.some((l) => Math.abs(l.weight - 0.85) < 0.01),
                `Expected LoRA weight 0.85 in generate_image, got ${JSON.stringify(req.selected_loras)}`,
              );
            } finally {
              await studio.close();
            }
          },
          { llamaPort: llama.port, comfyPort: comfy.port, installAlwaysOnLoras: true },
        );
      } finally {
        await comfy.close();
        await llama.close();
      }
    },
  });

  // E2E-T4-03: Character Identity Creation (@Алиса) -> ref2img Photoshoot -> Mask Inpaint Edit
  addTest({
    id: "E2E-T4-03",
    tier: 4,
    group: "FG-4B",
    name: "Character Creation (@Алиса) -> ref2img Photoshoot -> MaskCanvas Inpaint Edit",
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
              // 1. Character Sheet + upload local portrait (no blob: F2.3) + VLM enhance (F2.4)
              await studio.page.clickByText("button", "Создание карты персонажа");
              await studio.page.clickByText("div", "5 ракурсов");
              await studio.page.clickByText("button", "Фотореализм");

              await studio.page.uploadDataFile(
                SEL.fileImageInput,
                "alisa_portrait.png",
                "image/png",
                buildTinyPngBuffer(64, 64, [230, 140, 120]),
              );
              await studio.page.waitForSelector('img[alt="Референс персонажа"]', 5000);
              const charSrc = await studio.page.eval(
                `document.querySelector('img[alt="Референс персонажа"]')?.getAttribute("src") || ""`,
              );
              assert.ok(
                !charSrc.startsWith("blob:"),
                `M2 F2.3 unimplemented: CharacterSheetSection uses blob: URL (${charSrc})`,
              );

              await studio.page.fill(SEL.userPrompt, "Алиса, девушка с рыжими волосами и веснушками");
              await studio.page.clickByText("button", "Улучшить промпт");
              await studio.page.waitForCondition(
                `window.__E2E_INVOKES__.some((i) => i.cmd === "enhance_prompt") && (
                  !(document.body.textContent || "").includes("Агент улучшает промпт") ||
                  Boolean(document.querySelector('[role="alert"]'))
                )`,
                8000,
              );
              const enhCs = (await studio.getInvokes()).find((i) => i.cmd === "enhance_prompt");
              const csImages = enhCs?.args?.request?.images || enhCs?.args?.images;
              assert.ok(
                Array.isArray(csImages) && csImages.length >= 1,
                `M2 F2.4 unimplemented: charsheet enhance_prompt did not pass charRef in images`,
              );

              await studio.page.clickByText("button", "Отправить на генерацию");
              await studio.page.waitForCondition(
                `(document.body.textContent || "").includes("Карта персонажа") && (document.body.textContent || "").includes("Кадры сессии:")`,
                10000,
              );

              // 2. Save character as @Алиса (F4.3, F4.4)
              await waitForPageText(
                studio.page,
                "Сохранить персонажа",
                2500,
                "M4 F4.4 unimplemented: 'Сохранить персонажа (@Имя)' button missing",
              );
              await studio.page.clickByText("button", "Сохранить персонажа");
              await studio.page.fill('input[placeholder*="Имя"], input[type="text"]', "Алиса");
              await studio.page.clickByText("button", "Сохранить");
              await studio.page.waitForCondition(
                `window.__E2E_INVOKES__.some((i) => i.cmd === "save_character")`,
                5000,
              );
              await waitForHostCondition(
                async () => {
                  const chars = await rh.invoke("list_characters", { workspace_path: ws.workspacePath });
                  return Array.isArray(chars) && chars.some((c) => c.name === "Алиса");
                },
                5000,
                "Expected @Алиса persisted via save_character",
              );

              // 3. ref2img @Алиса autocomplete & photoshoot (F4.5)
              await studio.page.clickByText("button", "Изображение по референсам");
              await studio.page.fill(SEL.userPrompt, "@Ал");
              await waitForPageText(studio.page, "@Алиса", 2500, "M4 F4.5 unimplemented: @Алиса autocomplete did not appear");
              await studio.page.clickByText("button, li, div", "@Алиса");
              await studio.page.fill(SEL.userPrompt, "@Алиса в красном платье на балконе");

              await studio.clearInvokes();
              await studio.page.clickByText("button", "Улучшить промпт");
              await studio.page.waitForCondition(
                `window.__E2E_INVOKES__.some((i) => i.cmd === "enhance_prompt") && !(document.body.textContent || "").includes("Агент улучшает промпт")`,
                8000,
              );
              await studio.page.clickByText("button", "Отправить на генерацию");
              await studio.page.waitForCondition(
                `window.__E2E_INVOKES__.some((i) => i.cmd === "generate_image")`,
                8000,
              );
              await waitForHostCondition(() => comfy.submittedPrompts.length >= 2, 8000, "Expected ref2img ComfyUI submission");
              await studio.page.waitForCondition(
                `!(document.body.textContent || "").includes("Остановить") && (document.body.textContent || "").includes("Отправить в Редактирование")`,
                8000,
              );

              // 4. Send to Edit -> MaskCanvas -> enhance -> generate
              await studio.page.clickByText("button", "Отправить в Редактирование");
              await studio.page.waitForSelector('img[alt="Исходное изображение для редактирования"]', 5000);
              await paintMaskStrokeOnCanvas(studio.page, "canvas");
              await studio.page.fill(SEL.userPrompt, "замени платье на синее шёлковое");
              await studio.clearInvokes();
              await studio.page.clickByText("button", "Улучшить промпт");
              await studio.page.waitForCondition(
                `window.__E2E_INVOKES__.some((i) => i.cmd === "enhance_prompt") && !(document.body.textContent || "").includes("Агент улучшает промпт")`,
                8000,
              );
              await studio.page.clickByText("button", "Отправить на генерацию");
              await studio.page.waitForCondition(
                `window.__E2E_INVOKES__.some((i) => i.cmd === "generate_image")`,
                8000,
              );
              await waitForHostCondition(() => comfy.submittedPrompts.length >= 3, 8000, "Expected charsheet + ref2img + inpaint ComfyUI submissions");

              assert.ok(comfy.submittedPrompts.length >= 3, "Expected charsheet + ref2img + inpaint ComfyUI submissions");
              for (const sub of comfy.submittedPrompts) {
                assertComfyGraphValid(sub.prompt);
              }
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

  // E2E-T4-04: Full Video Creator Pipeline (img2vid -> Last Frame -> flf2vid -> ref2vid @Алиса + Audio)
  addTest({
    id: "E2E-T4-04",
    tier: 4,
    group: "FG-2",
    name: "Full Video Creator Pipeline: img2vid -> extract_last_frame -> flf2vid -> ref2vid (@Алиса + WAV)",
    fn: async (ctx) => {
      const rh = await ctx.getRustHarness();
      const vite = await ctx.getViteServer();
      const llama = await startMockLlama({ mode: "smart" });
      const comfy = await startMockComfy();

      try {
        await withWorkspace(
          async (ws) => {
            const alisaPng = path.join(ws.workspacePath, "outputs", "images", "alisa_sheet.png");
            await ws.createPng("alisa_tmp.png");
            fs.copyFileSync(path.join(ws.fixturesDir, "alisa_tmp.png"), alisaPng);
            const voiceWav = await ws.createWav("alisa_voice.wav", { durationSec: 2.0 });
            const sampleMp4 = await ws.createMp4("alisa_clip.mp4", { durationSec: 0.6, withAudio: true });

            // Requires M4 save_character
            await rh.invoke("save_character", {
              workspace_path: ws.workspacePath,
              character: {
                id: "char_alisa",
                name: "Алиса",
                description_en: "young red-haired woman with freckles in evening dress",
                description_ru: "рыжеволосая девушка с веснушками в вечернем платье",
                image_path: alisaPng,
                style: "photorealism",
                created_at: new Date().toISOString(),
              },
            });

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
              // 1. img2vid: upload frame (F2.3 no blob:) -> enhance (F2.4) -> generate
              await studio.page.clickByText("button", "Видео", { exact: true });
              await studio.page.clickByText("button", "Видео по изображению");
              await studio.page.uploadDataFile(
                SEL.fileImageInput,
                "balcony_start.png",
                "image/png",
                buildTinyPngBuffer(64, 64, [180, 120, 90]),
              );
              await studio.page.waitForSelector('img[alt="Стартовый кадр"]', 5000);
              const firstSrc = await studio.page.eval(`document.querySelector('img[alt="Стартовый кадр"]')?.getAttribute("src") || ""`);
              assert.ok(!firstSrc.startsWith("blob:"), `F2.3 violation in img2vid: ${firstSrc}`);

              await studio.page.fill(SEL.userPrompt, "камера плавно облетает героиню на балконе");
              await studio.page.clickByText("button", "Улучшить промпт");
              await studio.page.waitForCondition(
                `window.__E2E_INVOKES__.some((i) => i.cmd === "enhance_prompt") && !(document.body.textContent || "").includes("Агент улучшает промпт")`,
                8000,
              );
              const i2vEnh = (await studio.getInvokes()).find((i) => i.cmd === "enhance_prompt");
              assert.ok((i2vEnh?.args?.request?.images || i2vEnh?.args?.images || []).length === 1, "F2.4: img2vid must pass 1 image");

              await studio.page.clickByText("button", "Отправить на генерацию");
              await studio.page.waitForCondition(`window.__E2E_INVOKES__.some((i) => i.cmd === "generate_video")`, 8000);
              await waitForHostCondition(() => comfy.submittedPrompts.length >= 1, 8000, "Expected img2vid ComfyUI submission");
              await studio.page.waitForCondition(`!(document.body.textContent || "").includes("Остановить")`, 8000);

              // 2. extract_last_frame on real MP4
              const lastFrameAsset = await rh.invoke("extract_last_frame", {
                workspace_path: ws.workspacePath,
                video_path: sampleMp4,
              });
              assert.ok(lastFrameAsset?.path && fs.existsSync(lastFrameAsset.path), "extract_last_frame must output real PNG");

              // 3. flf2vid: dual frames VLM enhance + generate
              await studio.page.clickByText("button", "Первый и последний кадр");
              await studio.page.uploadFilePaths('input[type="file"][accept="image/*"]', [lastFrameAsset.path]);
              await studio.page.eval(`(() => {
                const inputs = document.querySelectorAll('input[type="file"][accept="image/*"]');
                return inputs.length;
              })()`);
              // Upload second frame via second hidden file input
              await studio.page.uploadDataFile(
                'input[type="file"][accept="image/*"]:nth-of-type(2)',
                "night_end.png",
                "image/png",
                buildTinyPngBuffer(64, 64, [20, 30, 80]),
              );
              await studio.clearInvokes();
              await studio.page.fill(SEL.userPrompt, "плавный переход от заката к ночи");
              await studio.page.clickByText("button", "Улучшить промпт");
              await studio.page.waitForCondition(
                `window.__E2E_INVOKES__.some((i) => i.cmd === "enhance_prompt") && !(document.body.textContent || "").includes("Агент улучшает промпт")`,
                8000,
              );
              const flfEnh = (await studio.getInvokes()).find((i) => i.cmd === "enhance_prompt");
              assert.equal((flfEnh?.args?.request?.images || flfEnh?.args?.images || []).length, 2, "F2.4: flf2vid must pass 2 images");

              // 4. ref2vid with @Алиса + audio track
              await studio.page.clickByText("button", "Видео по референсам");
              await studio.page.uploadFilePaths(SEL.fileAudioInput, [voiceWav]);
              await studio.page.fill(SEL.userPrompt, "@Алиса улыбается и говорит на камеру");
              await studio.clearInvokes();
              await studio.page.clickByText("button", "Улучшить промпт");
              await studio.page.waitForCondition(
                `window.__E2E_INVOKES__.some((i) => i.cmd === "enhance_prompt") && !(document.body.textContent || "").includes("Агент улучшает промпт")`,
                8000,
              );
              await studio.page.clickByText("button", "Отправить на генерацию");
              await studio.page.waitForCondition(`window.__E2E_INVOKES__.some((i) => i.cmd === "generate_video")`, 8000);
              await waitForHostCondition(() => comfy.submittedPrompts.length >= 2, 8000, "Expected video ComfyUI submissions");

              assert.ok(comfy.submittedPrompts.length >= 2, "Expected video ComfyUI submissions");
              for (const sub of comfy.submittedPrompts) {
                assertComfyGraphValid(sub.prompt);
              }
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

  // E2E-T4-05: Music Video Director Production (SheetSage2 -> Beat-Synced Script -> @Алиса Render -> FFmpeg Assembly)
  addTest({
    id: "E2E-T4-05",
    tier: 4,
    group: "FG-5",
    name: "Music Video Director: SheetSage2 track analysis -> Beat-synced Script -> @Алиса ref2va -> FFmpeg Assembly",
    fn: async (ctx) => {
      const rh = await ctx.getRustHarness();
      const vite = await ctx.getViteServer();
      const llama = await startMockLlama({ mode: "smart" });
      const comfy = await startMockComfy();

      try {
        await withWorkspace(
          async (ws) => {
            const wavPath = await ws.createWav("neon_clip_24s.wav", { durationSec: 24.0 });
            fs.writeFileSync(path.join(ws.workspacePath, "models", "sheetsage2_bf16.safetensors"), Buffer.alloc(1024, 1));

            const studio = await openStudioPage({
              viteUrl: vite.url,
              tauriMode: "rust",
              rustHarness: rh,
              mockComfy: comfy,
              workspacePath: ws.workspacePath,
              enterStudio: true,
              overrides: {
                "plugin:dialog|open": () => wavPath,
              },
            });

            try {
              await waitForStudioSettled(studio);
              // 1. Check SheetSage2 component status (F5.1)
              const comps = await rh.invoke("get_components_status", { workspace_path: ws.workspacePath });
              const ssComp = comps.find(
                (c) => String(c.id).toLowerCase().includes("sheetsage") || String(c.name).toLowerCase().includes("sheetsage"),
              );
              assert.ok(
                ssComp,
                "M5 F5.1 unimplemented: SheetSage2 component missing from get_components_status",
              );

              // Seed @Алиса character card for Director script/scene resolution (F4.5)
              const alisaPng = path.join(ws.workspacePath, "outputs", "images", "alisa_director_sheet.png");
              await ws.createPng("alisa_director_tmp.png");
              fs.copyFileSync(path.join(ws.fixturesDir, "alisa_director_tmp.png"), alisaPng);
              await rh.invoke("save_character", {
                workspace_path: ws.workspacePath,
                character: {
                  id: "char_alisa_t405",
                  name: "Алиса",
                  description_en: "young red-haired singer in metallic cyberpunk jacket",
                  description_ru: "рыжеволосая певица в металлической киберпанк-куртке",
                  image_path: alisaPng,
                  style: "photorealism",
                  created_at: new Date().toISOString(),
                },
              });

              // 2. Open Director & analyze audio track (F5.2, F5.3)
              await studio.page.clickByText("button", "Режиссёр / Клипы");
              await studio.page.waitForText("Разбить идею на сцены (ИИ)", 6000);
              await waitForPageText(
                studio.page,
                "Анализ трека",
                2500,
                "M5 F5.3 unimplemented: DirectorProjectBar missing 'Анализ трека'",
              );

              await studio.page.clickByText("button", "Анализ трека");
              await studio.page.waitForCondition(
                `Boolean(document.body && (document.body.textContent || "").toUpperCase().includes("BPM"))`,
                8000,
              );

              // 3. Open ScriptSplitterModal -> split with @Алиса & music_analysis -> apply (F5.4, F4.5)
              await studio.page.clickByText("button", "Разбить идею на сцены (ИИ)");
              await studio.page.fill('textarea[placeholder*="Девушка-хакер"]', "@Алиса поёт и танцует на ночной крыше под дождём");
              await studio.page.clickByText("button", "Сгенерировать раскадровку");
              await studio.page.waitForText("Применить в раскадровку", 8000);
              await studio.clearInvokes();
              await studio.page.clickByText("button", "Применить в раскадровку");

              // Wait for 500ms debounced save_director_project auto-save to persist split scenes to disk
              await studio.page.waitForCondition(
                `window.__E2E_INVOKES__.some((i) => i.cmd === "save_director_project")`,
                6000,
              );
              let activeProject = null;
              await waitForHostCondition(
                async () => {
                  const list = await rh.invoke("list_director_projects", { workspace_path: ws.workspacePath });
                  if (!Array.isArray(list) || list.length === 0) return false;
                  const proj = await rh.invoke("get_director_project", {
                    workspace_path: ws.workspacePath,
                    project_id: list[0].id,
                  });
                  if (proj && Array.isArray(proj.scenes) && proj.scenes.length >= 2) {
                    activeProject = proj;
                    return true;
                  }
                  return false;
                },
                6000,
                "Expected split scenes to persist via save_director_project before rendering",
              );

              // 4. Render all scenes via DirectorProjectBar ("Рендер всех сцен" -> render_director_project bridge)
              await studio.clearInvokes();
              await studio.page.clickByText("button", "Рендер всех сцен");
              await studio.page.waitForCondition(
                `window.__E2E_INVOKES__.some((i) => i.cmd === "render_director_project")`,
                8000,
              );
              await waitForHostCondition(
                () => comfy.submittedPrompts.length >= activeProject.scenes.length,
                15000,
                `Expected ${activeProject.scenes.length} ComfyUI submissions from render_director_project`,
              );
              await studio.page.waitForCondition(
                `Boolean(document.body && !(document.body.textContent || "").includes("Рендер сцен..."))`,
                10000,
              );
              for (const sub of comfy.submittedPrompts) {
                assertComfyGraphValid(sub.prompt);
              }

              // Verify takes persisted on every scene in project JSON and on disk
              const renderedProject = await rh.invoke("get_director_project", {
                workspace_path: ws.workspacePath,
                project_id: activeProject.id,
              });
              for (const sc of renderedProject.scenes) {
                assert.ok(
                  Array.isArray(sc.takes) && sc.takes.length >= 1 && sc.active_take_id,
                  `Scene '${sc.id}' missing persisted take after render_director_project`,
                );
                const activeTake = sc.takes.find((t) => t.id === sc.active_take_id) || sc.takes[0];
                assert.ok(
                  activeTake?.video_path && fs.existsSync(activeTake.video_path),
                  `Take video file missing on disk: ${activeTake?.video_path}`,
                );
              }

              // 5. Assemble final clip via FFmpeg ("Собрать финальный клип" -> assemble_director_video)
              await studio.clearInvokes();
              await studio.page.clickByText("button", "Собрать финальный клип");
              await studio.page.waitForCondition(
                `window.__E2E_INVOKES__.some((i) => i.cmd === "assemble_director_video") && Boolean(document.body && !(document.body.textContent || "").includes("Сборка фильма..."))`,
                20000,
              );
              let assembledProject = null;
              await waitForHostCondition(
                async () => {
                  const proj = await rh.invoke("get_director_project", {
                    workspace_path: ws.workspacePath,
                    project_id: activeProject.id,
                  });
                  if (proj?.assembled_video_path && fs.existsSync(proj.assembled_video_path)) {
                    assembledProject = proj;
                    return true;
                  }
                  return false;
                },
                10000,
                "Expected assembled_video_path created on disk after 'Собрать финальный клип'",
              );
              assert.ok(
                fs.statSync(assembledProject.assembled_video_path).size > 0,
                "Assembled final clip MP4 must be non-empty",
              );

              // 6. Verify hidden process policy (UX-6)
              const policy = await rh.invoke("probe_no_console_policy");
              assert.equal(policy.create_no_window_is_0x08000000, true, "UX-6: CREATE_NO_WINDOW must be 0x08000000");
              assert.equal(policy.job_object_initialized, true, "UX-6: JobObjectGuard required");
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

  // E2E-T4-06: Fault Tolerance (explain_failure OOM/Corrupt GGUF -> Direct Generation Recovery -> plist Cancel -> Clean Process Exit)
  addTest({
    id: "E2E-T4-06",
    tier: 4,
    group: "FG-1A",
    name: "Fault tolerance: explain_failure OOM & corrupt GGUF -> Direct generation recovery -> plist cancel -> clean policy",
    fn: async (ctx) => {
      const rh = await ctx.getRustHarness();
      const vite = await ctx.getViteServer();
      const llama = await startMockLlama({ handler: buildValidKrea2PlistHandler(6) });
      const comfy = await startMockComfy();

      try {
        await withWorkspace(
          async (ws) => {
            // 1. Verify real Rust explain_llama_failure for VRAM OOM & Corrupt GGUF (F1.3)
            const oomMsg = await rh.invoke("explain_llama_failure", {
              stderr_lines: [
                "ggml_backend_cuda_buffer_type_alloc_buffer: allocating 4096.00 MiB failed",
                "CUDA error: out of memory",
              ],
              exit_code: 1,
              port: 8189,
            });
            assert.ok(oomMsg.includes("VRAM"), `Expected VRAM OOM explanation, got: ${oomMsg}`);

            const corruptMsg = await rh.invoke("explain_llama_failure", {
              stderr_lines: ["gguf_init_from_file: invalid magic characters", "failed to load model"],
              exit_code: 1,
              port: 8189,
            });
            assert.ok(corruptMsg.includes("GGUF") && corruptMsg.includes("повреждён"), `Expected corrupt GGUF explanation, got: ${corruptMsg}`);

            let failLlm = true;
            const studio = await openStudioPage({
              viteUrl: vite.url,
              tauriMode: "rust",
              rustHarness: rh,
              mockComfy: comfy,
              workspacePath: ws.workspacePath,
              enterStudio: true,
              overrides: {
                ensure_llm_ready: async () => {
                  if (failLlm) throw corruptMsg;
                  return 50003;
                },
              },
            });

            try {
              await waitForStudioSettled(studio);
              // 2. Trigger failure in UI -> verify banner & idle reset (F1.3)
              await studio.page.fill(SEL.userPrompt, "девушка в красном платье под дождём");
              await studio.page.clickByText("button", "Улучшить промпт");
              await studio.page.waitForSelector('[role="alert"]', 6000);
              const alertText = await studio.page.textContent('[role="alert"]');
              assert.ok(alertText.includes("повреждён"), `Expected corrupt GGUF banner, got: ${alertText}`);
              const headerText = await studio.page.textContent("header");
              assert.ok(headerText.includes("llama.cpp: idle"), `Expected llama.cpp: idle after failure, got: ${headerText}`);

              // 3. Immediate recovery via "Отправить напрямую" (UX-3)
              await studio.page.clickByText("button", "Отправить напрямую");
              await studio.page.waitForCondition(`(document.body.textContent || "").includes("Кадры сессии:")`, 8000);
              assert.equal(comfy.submittedPrompts.length, 1, "Expected Direct generation to succeed despite LLM error");

              // 4. Restore valid LLM & test 6-frame plist cancellation after frame 2 (F4.2)
              failLlm = false;
              await waitForPageText(
                studio.page,
                "Список промптов",
                2500,
                "M4 F4.2 unimplemented: 'Список промптов' (plist) mode missing for 6-frame cancellation workflow",
              );
              await studio.page.clickByText("button", "Список промптов");
              await studio.page.clickByText("button", "Улучшить промпт");
              await waitForPageText(studio.page, "Кадр 6", 8000);

              let plistCount = 0;
              studio.setOverride("generate_image", async (args) => {
                plistCount += 1;
                const req = args.req || args;
                const graph = await rh.invoke("build_image_workflow", { req });
                assertComfyGraphValid(graph);
                const jobId = `job_t4_${plistCount}`;
                if (plistCount <= 2) {
                  setTimeout(async () => {
                    await studio.emitEvent("comfy-complete", {
                      job_id: jobId,
                      prompt_id: `p_${plistCount}`,
                      output_filename: `t4_${plistCount}.png`,
                      output_path: path.join(ws.workspacePath, "outputs", "images", `t4_${plistCount}.png`),
                      asset_id: jobId,
                      images: [{ filename: `t4_${plistCount}.png`, subfolder: "", type: "output" }],
                    });
                  }, 30);
                }
                return jobId;
              });

              await studio.clearInvokes();
              await studio.page.clickByText("button", "Отправить на генерацию");
              await studio.page.waitForCondition(
                `window.__E2E_INVOKES__.filter((i) => i.cmd === "generate_image").length === 3`,
                10000,
              );
              await studio.page.clickByText("button", "Остановить");
              await studio.page.waitForCondition(
                `window.__E2E_INVOKES__.some((i) => i.cmd === "interrupt_generation") && !(document.body.textContent || "").includes("Остановить")`,
                6000,
              );

              const invokes = await studio.getInvokes();
              assert.ok(invokes.some((i) => i.cmd === "interrupt_generation"), "Expected interrupt_generation on cancel");
              assert.ok(invokes.filter((i) => i.cmd === "generate_image").length <= 3, "Frames 4-6 must not queue after cancel");

              // 5. Verify clean process policy (UX-6)
              const policy = await rh.invoke("probe_no_console_policy");
              assert.equal(policy.create_no_window_is_0x08000000, true, "UX-6: CREATE_NO_WINDOW required");
              assert.equal(policy.job_object_initialized, true, "UX-6: JobObjectGuard required");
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
