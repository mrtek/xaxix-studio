import fs from "node:fs";
import path from "node:path";
import vm from "node:vm";

const ROOT = process.cwd();
const NAMESPACES = ["common", "shell", "wizard", "settings", "prompt", "modals", "images", "presets", "video", "director", "assets", "guide", "watermark", "assistant"];

// Keys explicitly allowed to contain Cyrillic in the EN dictionary (e.g. native language names).
const EN_CYRILLIC_ALLOWLIST = new Set([
  "common.langNameRu",
  "shell.sidebar.langToggleTooltip",
]);

// Components migrated to useI18n() — must contain zero hardcoded Cyrillic outside comments
// (unless the line is explicitly annotated with `// i18n-ignore`).
const MIGRATED_FILES = [
  "src/components/Header.tsx",
  "src/components/HardwareMonitorBar.tsx",
  "src/components/Sidebar.tsx",
  "src/components/LogConsole.tsx",
  "src/components/WizardScreen.tsx",
  "src/components/SettingsView.tsx",
  "src/components/modals/SkillEditorModal.tsx",
  "src/components/modals/JobQueueDrawer.tsx",
  "src/components/modals/CommandPaletteModal.tsx",
  "src/components/modals/DiagnosticModal.tsx",
  "src/components/PromptSection.tsx",
  "src/components/generation/GenerationProgressBar.tsx",
  "src/components/generation/GenerationResultPreview.tsx",
  "src/utils/generationEta.ts",
  "src/components/modals/ComparisonGridModal.tsx",
  "src/components/EulaModal.tsx",
  "src/components/modals/CivitaiPromptExplorerModal.tsx",
  "src/components/generation/BeforeAfterSlider.tsx",
  "src/components/generation/EditLayerBlendCanvas.tsx",
  "src/components/IdeogramEditPanel.tsx",
  "src/components/IdeogramBoxCanvas.tsx",
  "src/components/IdeogramOutpaintCanvas.tsx",
  "src/components/IdeogramTextLayoutEditor.tsx",
  "src/components/generation/MaskCanvas.tsx",
  "src/components/generation/CharacterSheetPresetSvg.tsx",
  "src/components/generation/CharacterSheetSection.tsx",
  "src/components/generation/UpscalePopoverButton.tsx",
  "src/components/generation/VideoUpscalePopoverButton.tsx",
  "src/components/generation/PresetCatalogPicker.tsx",
  "src/components/generation/PresetsCanvasSection.tsx",
  "src/components/generation/PresetOptionsPanel.tsx",
  "src/components/generation/AdonisRestorePanel.tsx",
  "src/components/generation/EditSmartPresetBar.tsx",
  "src/components/StudioWorkspace.tsx",
  "src/components/VideoRemasterView.tsx",
  "src/components/CharacterSwapView.tsx",
  "src/components/charswap/CharacterSwapGuideModal.tsx",
  "src/components/charswap/CharacterSwapMaskTools.tsx",
  "src/components/charswap/CharacterSwapProgressOverlay.tsx",
  "src/components/modals/VideoToPromptModal.tsx",
  "src/components/director/AudioTimelineBar.tsx",
  "src/components/director/DirectorModuleBanner.tsx",
  "src/components/director/DirectorSettingsPanel.tsx",
  "src/components/director/DirectorStepperHeader.tsx",
  "src/components/director/DirectorWorkspace.tsx",
  "src/components/director/LipsyncShotBadge.tsx",
  "src/components/director/ProjectModal.tsx",
  "src/components/director/ProjectModeOnboarding.tsx",
  "src/components/director/ShotCardCompact.tsx",
  "src/components/director/steps/Step1IdeaAndSong.tsx",
  "src/components/director/steps/Step2ProjectBible.tsx",
  "src/components/director/steps/Step3StoryboardAndShoot.tsx",
  "src/components/director/steps/Step4AssemblyEdit.tsx",
  "src/App.tsx",
  "src/components/GlobalTooltipHost.tsx",
  "src/components/gallery/GalleryView.tsx",
  "src/components/gallery/AssetCard.tsx",
  "src/components/modals/AssetLightboxModal.tsx",
  "src/components/modals/AssetPickerModal.tsx",
  "src/components/characters/CharacterManagerView.tsx",
  "src/components/modals/CharacterEditorModal.tsx",
  "src/components/LoraCatalogView.tsx",
  "src/components/LoraPickerModal.tsx",
  "src/components/modals/StudioGuideModal.tsx",
  "src/data/studioGuides.ts",
  "src/components/BrandLogoIcon.tsx",
  "src/components/modals/ThemedGuideSvg.tsx",
  "src/utils/theme.ts",
  "src/types/generation.ts",
  "src/components/assistant/AssistantMarkdown.tsx",
  "src/components/assistant/AssistantView.tsx",
  "src/components/SupportModal.tsx",
  "src/components/UpdateModal.tsx",
];

const CYRILLIC_RE = /[А-Яа-яЁё]/;
const PLACEHOLDER_RE = /\{([a-zA-Z0-9_]+)\}/g;

function loadDictFile(filePath) {
  let code = fs.readFileSync(filePath, "utf8");
  // Strip TS import lines and export wrapper so vm can evaluate the plain object literal.
  code = code.replace(/^\s*import\s+[\s\S]*?;?\s*$/gm, "");
  code = code.replace(/export\s+const\s+\w+\s*(?::[^=]+)?=\s*/, "module.exports = ");
  code = code.replace(/\bas\s+const\s*;?\s*$/, ";");
  code = code.replace(/\bsatisfies\s+[\w<>\[\]\s.|&]+;?\s*$/, ";");
  const sandbox = { module: { exports: null } };
  vm.runInNewContext(code, sandbox, { filename: filePath });
  const obj = sandbox.module.exports;
  if (!obj || typeof obj !== "object") {
    throw new Error(`Failed to parse dictionary object from ${filePath}`);
  }
  return obj;
}

function flatten(obj, prefix = "", out = new Map()) {
  for (const [k, v] of Object.entries(obj)) {
    const key = prefix ? `${prefix}.${k}` : k;
    if (v && typeof v === "object" && !Array.isArray(v)) {
      flatten(v, key, out);
    } else if (typeof v === "string") {
      out.set(key, v);
    } else {
      throw new Error(`Unsupported value type at key "${key}": ${typeof v}`);
    }
  }
  return out;
}

function getPlaceholders(str) {
  const set = new Set();
  for (const m of str.matchAll(PLACEHOLDER_RE)) {
    set.add(m[1]);
  }
  return [...set].sort();
}

function stripCommentsPreservingLines(source) {
  // Remove block comments /* ... */ (including JSX {/* ... */}) while preserving line count
  let out = source.replace(/\/\*[\s\S]*?\*\//g, (m) => m.replace(/[^\n]/g, " "));
  // Remove single-line // comments outside obvious URLs (http://, https://)
  out = out
    .split("\n")
    .map((line) => {
      if (line.includes("i18n-ignore")) {
        return "";
      }
      // Find first // not preceded by :
      let idx = -1;
      for (let i = 0; i < line.length - 1; i++) {
        if (line[i] === "/" && line[i + 1] === "/" && line[i - 1] !== ":") {
          idx = i;
          break;
        }
      }
      return idx >= 0 ? line.slice(0, idx) : line;
    })
    .join("\n");
  return out;
}

const errors = [];
let totalKeys = 0;

for (const ns of NAMESPACES) {
  const ruPath = path.join(ROOT, "src", "i18n", "ru", `${ns}.ts`);
  const enPath = path.join(ROOT, "src", "i18n", "en", `${ns}.ts`);

  if (!fs.existsSync(ruPath)) {
    errors.push(`Missing RU dictionary: ${ruPath}`);
    continue;
  }
  if (!fs.existsSync(enPath)) {
    errors.push(`Missing EN dictionary: ${enPath}`);
    continue;
  }

  let ruMap;
  let enMap;
  try {
    ruMap = flatten(loadDictFile(ruPath), ns);
    enMap = flatten(loadDictFile(enPath), ns);
  } catch (err) {
    errors.push(`Dictionary parse error in namespace "${ns}": ${err.message}`);
    continue;
  }

  totalKeys += ruMap.size;

  for (const [key, ruVal] of ruMap.entries()) {
    if (ruVal.trim().length === 0) {
      errors.push(`[empty-ru] ${key}`);
    }
    if (!enMap.has(key)) {
      errors.push(`[missing-en] ${key}`);
      continue;
    }
    const enVal = enMap.get(key);
    if (enVal.trim().length === 0) {
      errors.push(`[empty-en] ${key}`);
    }
    if (!EN_CYRILLIC_ALLOWLIST.has(key) && CYRILLIC_RE.test(enVal)) {
      errors.push(`[cyrillic-in-en] ${key} => ${JSON.stringify(enVal)}`);
    }
    const ruPh = getPlaceholders(ruVal);
    const enPh = getPlaceholders(enVal);
    if (ruPh.join(",") !== enPh.join(",")) {
      errors.push(
        `[placeholder-mismatch] ${key}: ru={${ruPh.join(", ")}} vs en={${enPh.join(", ")}}`
      );
    }
  }

  for (const key of enMap.keys()) {
    if (!ruMap.has(key)) {
      errors.push(`[extra-en] ${key}`);
    }
  }
}

for (const relPath of MIGRATED_FILES) {
  const fullPath = path.join(ROOT, relPath);
  if (!fs.existsSync(fullPath)) {
    errors.push(`[missing-file] ${relPath}`);
    continue;
  }
  const raw = fs.readFileSync(fullPath, "utf8");
  const stripped = stripCommentsPreservingLines(raw);
  const lines = stripped.split("\n");
  for (let i = 0; i < lines.length; i++) {
    if (CYRILLIC_RE.test(lines[i])) {
      const snippet = lines[i].trim().slice(0, 120);
      errors.push(`[hardcoded-cyrillic] ${relPath}:${i + 1}: ${snippet}`);
    }
  }
}

if (errors.length > 0) {
  console.error(`i18n check FAILED with ${errors.length} error(s):`);
  for (const e of errors) {
    console.error(`  - ${e}`);
  }
  process.exit(1);
}

console.log(
  `i18n check PASSED: ${totalKeys} keys across ${NAMESPACES.length} namespaces, ${MIGRATED_FILES.length} migrated file(s), 0 errors.`
);
