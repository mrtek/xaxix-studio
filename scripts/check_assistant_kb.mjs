import fs from "node:fs";
import path from "node:path";

const ROOT = process.cwd();
const KB_PATH = path.join(ROOT, "resources", "assistant_knowledge.json");
const PRESETS_PATH = path.join(ROOT, "resources", "edit_smart_presets.json");

const REQUIRED_SECTIONS = ["tabs", "features", "presets", "troubleshooting", "action_cards"];
const EXPECTED_ACTION_IDS = [
  "send_prompt_to_photo",
  "send_prompt_to_video",
  "open_preset",
  "open_tab",
  "open_component_manager",
  "open_watermark_settings",
];

function main() {
  const errors = [];

  if (!fs.existsSync(KB_PATH)) {
    console.error(`Missing ${KB_PATH}`);
    process.exit(1);
  }
  if (!fs.existsSync(PRESETS_PATH)) {
    console.error(`Missing ${PRESETS_PATH}`);
    process.exit(1);
  }

  let kb;
  try {
    kb = JSON.parse(fs.readFileSync(KB_PATH, "utf8"));
  } catch (err) {
    console.error(`Invalid JSON in assistant_knowledge.json: ${err.message}`);
    process.exit(1);
  }

  const maxChars = Number(kb.max_section_chars || 3500);
  if (!kb.sections || typeof kb.sections !== "object") {
    errors.push("Missing top-level 'sections' object.");
  } else {
    for (const secName of REQUIRED_SECTIONS) {
      const sec = kb.sections[secName];
      if (!sec || typeof sec !== "object") {
        errors.push(`Missing required section '${secName}'.`);
        continue;
      }
      if (!Array.isArray(sec.keywords) || sec.keywords.length === 0) {
        errors.push(`Section '${secName}' must have a non-empty 'keywords' array.`);
      }
      for (const langKey of ["content_ru", "content_en"]) {
        const val = sec[langKey];
        if (typeof val !== "string" || val.trim().length === 0) {
          errors.push(`Section '${secName}.${langKey}' must be a non-empty string.`);
        } else if (val.length > maxChars) {
          errors.push(
            `Section '${secName}.${langKey}' exceeds max_section_chars (${val.length} > ${maxChars}).`
          );
        }
      }
    }
  }

  // Verify sync with edit_smart_presets.json
  const presetsJson = JSON.parse(fs.readFileSync(PRESETS_PATH, "utf8"));
  const actualPresetIds = (presetsJson.presets || []).map((p) => p.id).filter(Boolean);
  const presetSec = kb.sections?.presets;
  const kbPresetIds = new Set(Array.isArray(presetSec?.preset_ids) ? presetSec.preset_ids : []);
  const ruText = presetSec?.content_ru || "";
  const enText = presetSec?.content_en || "";

  for (const id of actualPresetIds) {
    if (!kbPresetIds.has(id)) {
      errors.push(`Preset '${id}' from edit_smart_presets.json is missing in sections.presets.preset_ids.`);
    }
    if (!ruText.includes(id)) {
      errors.push(`Preset '${id}' is not mentioned in sections.presets.content_ru.`);
    }
    if (!enText.includes(id)) {
      errors.push(`Preset '${id}' is not mentioned in sections.presets.content_en.`);
    }
  }

  // Verify sync with whitelisted action_ids
  const actionSec = kb.sections?.action_cards;
  const kbActionIds = new Set(Array.isArray(actionSec?.action_ids) ? actionSec.action_ids : []);
  for (const id of EXPECTED_ACTION_IDS) {
    if (!kbActionIds.has(id)) {
      errors.push(`Action '${id}' is missing in sections.action_cards.action_ids.`);
    }
  }
  for (const id of kbActionIds) {
    if (!EXPECTED_ACTION_IDS.includes(id)) {
      errors.push(`Unknown action '${id}' in sections.action_cards.action_ids.`);
    }
  }

  if (errors.length > 0) {
    console.error("assistant_knowledge.json check FAILED:");
    for (const e of errors) console.error(`  - ${e}`);
    process.exit(1);
  }

  console.log(
    `assistant_knowledge.json check OK: ${REQUIRED_SECTIONS.length} sections, ${actualPresetIds.length} presets synced, ${EXPECTED_ACTION_IDS.length} action_ids synced, max_chars=${maxChars}.`
  );
}

main();
