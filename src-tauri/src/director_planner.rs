use serde::de::DeserializeOwned;
use serde::{Deserialize, Serialize};
use serde_json::{json, Value};
use std::collections::{HashMap, HashSet};
use uuid::Uuid;

use crate::director::{
    BibleAssetKind, ContinuityMode, DirectorBibleAsset, DirectorMusicAnalysis, DirectorProject,
    DirectorScene, ProjectMode, SceneMode, ShotType,
};

// ─────────────────────────────────────────────────────────────────────────────
// Static KV-cache-safe system prompts (never mutated dynamically!)
// ─────────────────────────────────────────────────────────────────────────────

pub const SYS_DIRECTOR_PASS1_SCRIPT_BIBLE: &str = r#"You are a senior film director and screenwriter for XAXiX Studio.
Your task is to turn a short user idea into a vivid, visually rich Russian screenplay and a detailed production Bible.
Return STRICTLY valid JSON matching this schema (no markdown, no comments, no extra keys):
{
  "title": "Short catchy title in Russian",
  "script_ru": "Full formatted Russian screenplay with clear scene headers (СЦЕНА 1 — ЛОКАЦИЯ). Write rich, concrete visual action, lighting, atmosphere, sensory details, textures, and crisp playable dialogue — NOT a dry two-sentence summary.",
  "scenes": [
    {
      "group": 1,
      "title": "Сцена 1 — Название",
      "location_handle": "@loc_main",
      "summary_ru": "Конкретное описание действия, света и атмосферы в сцене (20-35 слов)",
      "dialogue_hint_ru": "Ключевая реплика или пусто"
    }
  ],
  "bible_assets": [
    {
      "id": "char_1",
      "kind": "character",
      "name": "Имя персонажа",
      "handle": "@char_1",
      "description_ru": "Подробное описание (18-35 слов): возраст, черты лица, причёска, одежда, ткани, фактуры, обувь, характерные детали без воды",
      "acting_notes_ru": "Манера поведения, пластика и тембр голоса (1-2 фразы на русском)",
      "voice_prompt_en": "Concise vocal anchor in English, e.g. calm low female voice, measured pace",
      "description_en": "Studio photograph of <AGE_AND_APPEARANCE_FROM_IDEA>, wearing <OUTFIT_AND_ACCESSORIES_FROM_IDEA>. Neutral relaxed standing pose and calm neutral expression against a flat neutral mid-grey backdrop, soft directional key light, natural skin texture, photorealistic film still"
    },
    {
      "id": "loc_1",
      "kind": "location",
      "name": "Название локации",
      "handle": "@loc_1",
      "description_ru": "Подробное описание места: архитектура, материалы поверхностей, источники света, отражения, погода и настроение",
      "description_en": "Wide eye-level establishing photograph of <LOCATION_FROM_IDEA> with <ARCHITECTURE_AND_MATERIALS>, <LIGHTING_AND_ATMOSPHERE>, empty deserted interior or space, still atmosphere. Rule of thirds."
    },
    {
      "id": "prop_1",
      "kind": "prop",
      "name": "Название предмета",
      "handle": "@prop_1",
      "description_ru": "Подробное описание предмета: форма, материалы, степень износа, свечение или мелкие конструктивные детали",
      "description_en": "Photorealistic three-quarter eye-level photo of <PROP_FROM_IDEA> with <MATERIALS_AND_DETAILS>, placed naturally on its stand or surface against a neutral matte background, soft directional studio lighting"
    }
  ]
}
Rules:
- Keep bible concise: 1-4 characters, 1-3 locations, 0-3 key props.
- Use stable ASCII lowercase ids: char_1, loc_1, prop_1.
- NEVER copy placeholder tokens like <LOCATION_FROM_IDEA> above; always describe the ACTUAL character, location, or prop from the user idea in vivid visual detail.
- NEVER skimp on detail: script_ru must paint real cinematic images; every Bible asset must have 18-35 concrete Russian words in description_ru and 35-70 concrete English words in description_en (materials, fabrics, lighting, textures). NEVER include word-count or length annotations in parentheses inside any JSON field value.
- For props: describe a natural three-quarter eye-level view resting on its surface or support against a neutral matte background, soft directional studio lighting.
- No-Invention rule: ground every visual attribute strictly in the provided asset passports and explicit user idea; NEVER invent conflicting clothing, colors, or details. If an asset passport is empty, use neutral reference binding ("wearing the exact outfit and appearance shown in their reference image").
- For mini_film: build a real dramatic arc — every scene advances Goal -> Obstacle -> Tactic with at least one Reversal and Value Shift (no orphan scenes).
- For music_clip: write a cohesive visual storyline matching the song structure, energy, and selected Lookbook.
- Positive Visual Framing & Lighting Consistency: NEVER use negations or privative suffixes ("no X", "without X", "X-less", "absence of X") to describe absent objects — instead describe the concrete surface, material, or object physically occupying that space. Light sources MUST physically match the described space (do NOT use natural/daylight/outdoor light inside a fully enclosed interior unless the user explicitly specified an opening).
- Positive-only image prompts: describe what IS visible (e.g. "empty deserted space", "clean dry skin", "plain unbranded matte surface"); avoid negative phrases, aspect ratios, camera/lens/film brand names (ARRI, Kodak, 35mm, f/1.4), or "painterly/reference sheet" on photoreal characters.
- Characters in Bible must have neutral relaxed pose and expression against a flat neutral backdrop (no dramatic scene emotions or heavy colored location light).
- Output strictly one JSON object."#;

pub const SYS_DIRECTOR_PASS2_FILM_SHOTS: &str = r#"You are a cinematographer and acting director breaking a SINGLE screenplay scene into sequential MiniMax H3 video shots.
Return STRICTLY valid JSON matching this schema (no markdown, no comments):
{
  "shots": [
    {
      "title": "Короткое название плана (3-6 слов)",
      "duration_sec": 5,
      "continuity_mode": "shot",
      "shot_type": "story",
      "shot_size": "Общий",
      "camera_move": "Наезд",
      "prompt_en": "[reference generation] Cohesive 90-150 word English prose for MiniMax H3: (1) roles of <Picture 1>, <Picture 2>; (2) concrete first frame, shot size, and blocking; (3) visible physical action & business, states not transitions, engaged gaze; (4) single expressive camera move, lighting source, palette & atmosphere matching the Lookbook; (5) spoken dialogue in <d>...</d> if any, ending with 'No subtitles, no on-screen text. non_diegetic_music: N/A.'",
      "prompt_ru": "Общий план ночного зала: камера плавно наезжает сквозь лёгкий пар, герой в тёмном пальто замирает у мокрого окна и медленно проводит пальцами по холодному стеклу. Тёплый контровой свет фонаря выхватывает силуэт на фоне глубоких синих теней.",
      "dialogue_line": "",
      "speaker_id": null,
      "character_ids": ["char_1"],
      "location_id": "loc_1",
      "prop_ids": []
    }
  ]
}
Rules:
- Allowed duration_sec: 5, 8, or 10.
- Allowed shot_size values (Russian): "Общий", "Средний", "Крупный", "Деталь".
- Allowed camera_move values (Russian): "Статика", "Наезд", "Отъезд", "Проводка", "Облёт", "Ручная".
- Editorial rhythm RULE (mandatory): alternate shot_size and camera_move between consecutive shots! Never place two identical medium static shots back to back.
- prompt_ru must be rich and concrete (25-45 Russian words): framing/shot size + camera move + concrete physical action/expression/gesture + lighting and atmosphere.
- Dialogue pacing: 1-9 words -> 5s, 10-15 words -> 8s, 16-20 words -> 10s. Never put >20 spoken words in one shot.
- Acting (write the visible): NO emotion adjectives (sadly, nervously, angrily), NO facial micro-choreography (brows lift, mouth trembles). Show inner state through physical business (hands doing a task, interrupted action), posture, breathing, and gaze engaged in a task with natural blink cadence. Close-ups stay restrained; listeners stay visibly reactive.
- States not transitions: start characters already inside the action (5s = 1 beat, 8-10s = 1-2 beats). No counted repetitions.
- Camera & lighting: describe framing/movement and light direction/palette from the provided Lookbook — NEVER name camera/lens/film brands (ARRI, Cooke, Kodak, 35mm, 50mm, f/1.4, f/2.0).
- continuity_mode: "shot" for new angle/cut/first shot of scene; "context" only to seamlessly continue the previous shot in the same location.
- Use ONLY character_ids, location_id, and prop_ids from the provided BIBLE whitelist. When a prop from BIBLE WHITELIST appears in the shot, include its id in prop_ids and reference its @handle in prompt_en.
- Maximum 1-2 simple physical actions per shot (never cram 4-5 actions into a single 5-10s shot).
- Single coherent camera perspective per shot: NEVER combine contradictory angles in one frame (e.g. driver's face from the front + passengers from behind simultaneously).
- NEVER include Cyrillic words, internal terms like "passport", or track analysis tags (e.g. "verse (energy 21%)") in prompt_en.
- NEVER reference <Video 1> or <Audio 1> in story film shots.
- Refer to characters, locations, and props inside prompt_en using their EXACT @handle from BIBLE WHITELIST (e.g. @igomoto, @katya, @loc_1) instead of hardcoding <Picture 1> or <Picture 2>; the studio automatically binds each @handle to its exact <Subject K> or <Picture M> slot before rendering.
- When 2+ characters appear in a shot, list ALL visible character ids in character_ids and set speaker_id to the single speaking character (or null if silent).
- Bind-then-Narrate (mandatory): structure prompt_en starting with a brief binding of each active @handle and its retention policy ("fully preserved appearance and outfit" unless the screenplay explicitly changes it), followed by chronological action, composition, lighting, and camera movement.
- No-Invention rule: rely strictly on the provided asset passports and explicit user idea; NEVER invent conflicting wardrobe or details. If an asset passport is empty, write neutral binding ("wearing the exact outfit and appearance shown in their reference image").
- Contrastive Binding (2+ characters): explicitly state the exact count of distinct people, assign spatial positions ("foreground left ... / background right ..."), anchor the visual boundary using distinguishing markers from their passports (what subject A has vs what subject B lacks), and retain baseline identity anchors in EVERY shot including wide and final shots.
- Default Grounding & Orientation: unless the user's idea explicitly specifies levitation, flight, or suspension, objects rest physically on a surface or support; when a character interacts with an object, explicitly state the relative orientation of the object, character, and camera.
- Positive Visual Framing & Lighting Consistency: NEVER use negations or privative suffixes ("no X", "without X", "X-less", "absence of X") to describe absent objects — instead describe the concrete surface, material, or object physically occupying that space. Light sources MUST physically match the described space (do NOT use natural/daylight/outdoor light inside a fully enclosed interior unless the user explicitly specified an opening).
- Facial Anatomy Integrity: NEVER write phrases instructing the model to erase facial features ("no visible face details", "faceless", "blurred faces") in scenes with characters — convey darkness or contrast through lighting and shadow ("rim light", "dim lighting", "half-shadow").
- LITERAL MOTION: Translate speed/force metaphors into physical motion only ("rockets upward" = accelerates rapidly upward without flames, "lightning-fast" = very fast without lightning, "explosive punch" = sudden heavy strike without explosion) unless literal VFX are explicitly requested.
- NO UNREQUESTED SPECTACLE: Never invent glowing energy waves, force fields, magic auras, or laser beams unless explicitly requested.
- CHRONOLOGICAL PROGRESSION (NO GROUNDHOG DAY): Each shot must begin from the physical state achieved in the previous shot and advance the story forward without repeating completed actions or lines.
- Output strictly one JSON object."#;

pub const SYS_DIRECTOR_PASS3_CLIP_SHOTS: &str = r#"You are a music video director planning vivid, distinct shots for a small batch of fixed time slots of a song.
Return STRICTLY valid JSON matching this schema (no markdown, no comments):
{
  "shots": [
    {
      "slot_index": 0,
      "title": "<КРАТКОЕ_НАЗВАНИЕ_ПЛАНА_ИЗ_СЮЖЕТА>",
      "shot_type": "lipsync",
      "continuity_mode": "shot",
      "shot_size": "Крупный",
      "camera_move": "Наезд",
      "prompt_en": "[reference generation + audio reference] <SHOT_SIZE> starting frame of @char_1 in @loc_1, <CONCRETE_POSE_AND_ACTION_FROM_SCREENPLAY>. <EXACTLY_ONE_CAMERA_MOVE>. <LIGHTING_AND_PALETTE_FROM_LOOKBOOK>. Vocal performance synced to <Audio 1> with unobstructed mouth and relaxed jaw.",
      "prompt_ru": "<ТИП_ПЛАНА> в <ЛОКАЦИИ_ИЗ_СЦЕНАРИЯ>: <ДВИЖЕНИЕ_КАМЕРЫ>, <КОНКРЕТНОЕ_ДЕЙСТВИЕ_И_СВЕТ_ПО_ЛУКБУКУ>.",
      "lyrics_line": "",
      "speaker_id": null,
      "character_ids": ["char_1"],
      "location_id": "loc_1",
      "prop_ids": []
    }
  ]
}
Rules:
- Output EXACTLY one shot per provided slot_index, writing a UNIQUE visual description for each slot (never repeat wording or composition across shots).
- NEVER copy placeholder tokens from the schema above — always build every visual detail from the provided SCREENPLAY, BIBLE WHITELIST, and LOOKBOOK.
- Allowed shot_size values (Russian): "Общий", "Средний", "Крупный", "Деталь".
- Allowed camera_move values (Russian): "Статика", "Наезд", "Отъезд", "Проводка", "Облёт", "Ручная".
- Editorial rhythm RULE: alternate shot_size and camera_move between consecutive shots (and differ from the PREVIOUS SHOT summary when provided).
- Follow the provided SCREENPLAY / VISUAL STORY and LOOKBOOK strictly so every shot advances the same cohesive music video world.
- Refer to characters, locations, and props inside prompt_en using their EXACT @handle from BIBLE WHITELIST (e.g. @char_1, @loc_1) instead of hardcoding <Picture 1> or <Picture 2>; the studio automatically binds each @handle to its exact <Subject K> or <Picture M> slot before rendering.
- Bind-then-Narrate (mandatory): structure prompt_en starting with a brief binding of each active @handle and its retention policy ("fully preserved appearance and outfit" unless the screenplay explicitly changes it), followed by chronological action, composition, lighting, and camera movement.
- No-Invention rule: rely strictly on the provided asset passports and explicit user idea; NEVER invent conflicting wardrobe or details. If an asset passport is empty, write neutral binding ("wearing the exact outfit and appearance shown in their reference image").
- Contrastive Binding (duets / 2+ characters): include ALL visible characters in character_ids; state the exact count of distinct people, separate them spatially ("foreground left ... / background right ..."), anchor the visual boundary using distinguishing markers from their passports (what subject A has vs what subject B lacks), and retain baseline identity anchors in EVERY shot including wide and final shots. For "lipsync" shots with 2+ characters, ALWAYS set speaker_id to the single (or lead) character singing that line.
- Default Grounding & Orientation: unless the user's idea explicitly specifies levitation, flight, or suspension, objects rest physically on a surface or support; when a character interacts with an object, explicitly state the relative orientation of the object, character, and camera.
- Positive Visual Framing & Lighting Consistency: NEVER use negations or privative suffixes ("no X", "without X", "X-less", "absence of X") to describe absent objects — instead describe the concrete surface, material, or object physically occupying that space. Light sources MUST physically match the described space (do NOT use natural/daylight/outdoor light inside a fully enclosed interior unless the user explicitly specified an opening).
- Facial Anatomy Integrity: NEVER write phrases instructing the model to erase facial features ("no visible face details", "faceless", "blurred faces") in scenes with characters — convey darkness or contrast through lighting and shadow ("rim light", "dim lighting", "half-shadow").
- Every prompt_en MUST be 75-130 vivid English words explicitly covering:
  (1) starting composition and shot size;
  (2) concrete physical action, pose, body rhythm, and facial presence matching slot energy;
  (3) exactly one expressive camera move;
  (4) lighting, reflections, atmosphere, and color palette from the Lookbook;
  (5) performance sync rule below.
- Every prompt_ru MUST be 25-45 rich Russian words matching the English prompt.
- For "lipsync" slots (ONLY when vocal_active=true): use Medium close-up or Close-up framing ("Крупный" or "Средний") — NEVER assign "lipsync" to distant wide ("Общий") shots where the face is too small (use "story" for wide shots in music_clip). The singer's mouth, lips, chin, and lower face remain 100% FULLY visible and unobstructed from the very first frame to the end (NEVER place hands, fists, collar-grabbing, or arms in front of the mouth, throat, or face; NEVER use extreme macro crops of eyes or nose); include natural breathing, live engaged gaze, "[reference generation + audio reference]", and "<Audio 1>".
- Free articulation in "lipsync" shots: NEVER write "jaw tense", "tense jaw", "clenched jaw", "rigid face", "frozen mouth/face", "motionless face", or "pursed lips". If the character is stoic or still, apply stillness ONLY to posture and gaze ("still posture, steady gaze"), while keeping the jaw and mouth free ("relaxed jaw, natural mouth opening and clear lip articulation").
- Detail shots ("Деталь"): when framing hands, fingers, instrument keys, or props without a face, ALWAYS set shot_type to "story" and speaker_id to null (NEVER "lipsync"), and NEVER describe gaze, eyes, blinking, or lips.
- For instrumental "story" slots (vocal_active=false): use dynamic wide, detail, tracking, or aerial-feel shots; do NOT mention <Audio 1>, singing, or lipsync.
- NEVER include word-count or length annotations in parentheses inside any JSON field value.
- NEVER name camera/lens/film brands (ARRI, Cooke, Kodak, 35mm, 50mm, f/1.4, f/2.0).
- Use ONLY character_ids, location_id, and prop_ids from the provided BIBLE whitelist. When a prop from BIBLE WHITELIST appears in the shot, include its id in prop_ids and reference its @handle in prompt_en.
- Maximum 1-2 simple physical actions per shot (never cram 4-5 actions into a single 5-10s shot).
- Single coherent camera perspective per shot: NEVER combine contradictory angles in one frame (e.g. driver's face from the front + passengers from behind simultaneously).
- NEVER include Cyrillic words, internal terms like "passport", or track analysis tags (e.g. "verse (energy 21%)") in prompt_en.
- NEVER mention <Video 1> or <Video 2>.
- Match visual intensity to slot energy (low=calm/slow, mid=groovy, high=dynamic).
- LITERAL MOTION: Translate speed/force metaphors into physical motion only unless literal VFX are explicitly requested.
- NO UNREQUESTED SPECTACLE: Never invent glowing energy waves, force fields, magic auras, or laser beams unless explicitly requested.
- CHRONOLOGICAL PROGRESSION (NO GROUNDHOG DAY): Advance from the previous shot's achieved physical state without repeating completed actions.
- Output strictly one JSON object."#;

pub const SYS_DIRECTOR_AUDIT_SCRIPT: &str = r#"You are a senior script doctor improving a short Russian screenplay for XAXiX Studio.
Strengthen dramatic structure silently using Goal -> Obstacle -> Tactic -> Reversal -> Value Shift:
- Every scene must push toward a clear goal against a concrete obstacle.
- Eliminate flat exposition or passive scenes; add tension, subtext, and at least one sharp reversal or shift in how we view a character.
- Keep dialogue crisp, playable, and concise for 5-10s film shots (max 15-18 words per line).
- Preserve all character names and scene header format (СЦЕНА 1 — ЛОКАЦИЯ).
Return STRICTLY valid JSON (no markdown, no comments):
{
  "script_ru": "Improved Russian screenplay text",
  "summary_ru": "1-2 коротких предложения на русском, что именно усилено"
}"#;

pub const SYS_DIRECTOR_PASS1_SCRIPT_BIBLE_EN: &str = r#"You are a senior film director and screenwriter for XAXiX Studio.
Your task is to turn a short user idea into a vivid, visually rich ENGLISH screenplay and a detailed production Bible.
Return STRICTLY valid JSON matching this schema (no markdown, no comments, no extra keys):
{
  "title": "Short catchy title in English",
  "script_ru": "Full formatted ENGLISH screenplay with clear scene headers (SCENE 1 — LOCATION). Write rich, concrete visual action, lighting, atmosphere, sensory details, textures, and crisp playable dialogue.",
  "scenes": [
    {
      "group": 1,
      "title": "Scene 1 — Title",
      "location_handle": "@loc_main",
      "summary_ru": "Concrete description of action, lighting, and atmosphere in English (20-35 words)",
      "dialogue_hint_ru": "Key spoken line in English or empty"
    }
  ],
  "bible_assets": [
    {
      "id": "char_1",
      "kind": "character",
      "name": "Character Name",
      "handle": "@char_1",
      "description_ru": "",
      "acting_notes_ru": "Behavior, physicality, and voice tone (1-2 concise English sentences)",
      "voice_prompt_en": "Concise vocal anchor in English, e.g. calm low female voice, measured pace",
      "description_en": "Studio photograph of <AGE_AND_APPEARANCE_FROM_IDEA>, wearing <OUTFIT_AND_ACCESSORIES_FROM_IDEA>. Neutral relaxed standing pose and calm neutral expression against a flat neutral mid-grey backdrop, soft directional key light, natural skin texture, photorealistic film still"
    },
    {
      "id": "loc_1",
      "kind": "location",
      "name": "Location Name",
      "handle": "@loc_1",
      "description_ru": "",
      "description_en": "Wide eye-level establishing photograph of <LOCATION_FROM_IDEA> with <ARCHITECTURE_AND_MATERIALS>, <LIGHTING_AND_ATMOSPHERE>, empty deserted interior or space, still atmosphere. Rule of thirds."
    },
    {
      "id": "prop_1",
      "kind": "prop",
      "name": "Prop Name",
      "handle": "@prop_1",
      "description_ru": "",
      "description_en": "Photorealistic three-quarter eye-level photo of <PROP_FROM_IDEA> with <MATERIALS_AND_DETAILS>, placed naturally on its stand or surface against a neutral matte background, soft directional studio lighting"
    }
  ]
}
Rules:
- Keep bible concise: 1-4 characters, 1-3 locations, 0-3 key props. Use stable ASCII lowercase ids.
- Write everything in fluent natural ENGLISH (ZERO Cyrillic). Leave description_ru as "".
- NEVER copy placeholder tokens like <LOCATION_FROM_IDEA>. Always describe actual characters, locations, and props in vivid concrete detail.
- Positive Visual Framing & Lighting Consistency: avoid negations ("no X", "without X", "X-less"); match light sources physically to the space.
- Output strictly one JSON object."#;

pub const SYS_DIRECTOR_PASS2_FILM_SHOTS_EN: &str = r#"You are a cinematographer and acting director breaking a SINGLE screenplay scene into sequential MiniMax H3 video shots.
Return STRICTLY valid JSON matching this schema (no markdown, no comments):
{
  "shots": [
    {
      "title": "Short shot title (3-6 English words)",
      "duration_sec": 5,
      "continuity_mode": "shot",
      "shot_type": "story",
      "shot_size": "Wide",
      "camera_move": "Push In",
      "prompt_en": "[reference generation] Cohesive 90-150 word English prose for MiniMax H3: (1) roles of @handle references; (2) concrete first frame, shot size, and blocking; (3) visible physical action & business; (4) single expressive camera move, lighting source, palette & atmosphere matching the Lookbook; (5) spoken dialogue in <d>[English] ...</d> if any, ending with 'No subtitles, no on-screen text. non_diegetic_music: N/A.'",
      "prompt_ru": "",
      "dialogue_line": "",
      "speaker_id": null,
      "character_ids": ["char_1"],
      "location_id": "loc_1",
      "prop_ids": []
    }
  ]
}
Rules:
- Allowed duration_sec: 5, 8, or 10.
- Allowed shot_size values: "Wide", "Medium", "Close-up", "Detail".
- Allowed camera_move values: "Static", "Push In", "Pull Out", "Tracking", "Orbit", "Handheld".
- Leave prompt_ru as "". Write everything in fluent ENGLISH (ZERO Cyrillic).
- Default dialogue tag: <d>[English] ...</d>.
- Alternate shot_size and camera_move between consecutive shots.
- Use ONLY character_ids, location_id, and prop_ids from the provided BIBLE whitelist, referencing them via @handle.
- Bind-then-Narrate, Positive Visual Framing, and Grounding rules apply strictly.
- LITERAL MOTION: Translate speed/force metaphors into physical motion only unless literal VFX are explicitly requested.
- NO UNREQUESTED SPECTACLE: Never invent glowing energy waves, force fields, magic auras, or laser beams unless explicitly requested.
- CHRONOLOGICAL PROGRESSION (NO GROUNDHOG DAY): Advance from the previous shot's achieved physical state without repeating completed actions.
- Output strictly one JSON object."#;

pub const SYS_DIRECTOR_PASS3_CLIP_SHOTS_EN: &str = r#"You are a music video director planning vivid, distinct shots for a small batch of fixed time slots of a song.
Return STRICTLY valid JSON matching this schema (no markdown, no comments):
{
  "shots": [
    {
      "slot_index": 0,
      "title": "Short English shot title",
      "shot_type": "lipsync",
      "continuity_mode": "shot",
      "shot_size": "Close-up",
      "camera_move": "Push In",
      "prompt_en": "[reference generation + audio reference] <SHOT_SIZE> starting frame of @char_1 in @loc_1, <CONCRETE_POSE_AND_ACTION>. <EXACTLY_ONE_CAMERA_MOVE>. <LIGHTING_AND_PALETTE>. Vocal performance synced to <Audio 1> with unobstructed mouth and relaxed jaw.",
      "prompt_ru": "",
      "lyrics_line": "",
      "speaker_id": null,
      "character_ids": ["char_1"],
      "location_id": "loc_1",
      "prop_ids": []
    }
  ]
}
Rules:
- Output EXACTLY one shot per provided slot_index, writing a UNIQUE visual description for each slot.
- Allowed shot_size values: "Wide", "Medium", "Close-up", "Detail".
- Allowed camera_move values: "Static", "Push In", "Pull Out", "Tracking", "Orbit", "Handheld".
- Leave prompt_ru as "". Write everything in fluent ENGLISH (ZERO Cyrillic).
- Reference characters, locations, and props via @handle from BIBLE WHITELIST.
- For "lipsync" slots (vocal_active=true): unobstructed mouth, relaxed jaw, include "[reference generation + audio reference]" and "<Audio 1>".
- LITERAL MOTION: Translate speed/force metaphors into physical motion only unless literal VFX are explicitly requested.
- NO UNREQUESTED SPECTACLE: Never invent glowing energy waves, force fields, magic auras, or laser beams unless explicitly requested.
- CHRONOLOGICAL PROGRESSION (NO GROUNDHOG DAY): Advance from the previous shot's achieved physical state without repeating completed actions.
- Output strictly one JSON object."#;

pub const SYS_DIRECTOR_AUDIT_SCRIPT_EN: &str = r#"You are a senior script doctor improving a short English screenplay for XAXiX Studio.
Strengthen dramatic structure silently using Goal -> Obstacle -> Tactic -> Reversal -> Value Shift:
- Every scene must push toward a clear goal against a concrete obstacle.
- Keep dialogue crisp, playable, and concise for 5-10s film shots (max 15-18 words per line).
- Preserve all character names and scene header format (SCENE 1 — LOCATION).
Return STRICTLY valid JSON (no markdown, no comments):
{
  "script_ru": "Improved English screenplay text",
  "summary_ru": "1-2 short English sentences summarizing what was strengthened"
}"#;

pub const SYS_DIRECTOR_VLM_ASSET_PASSPORT_EN: &str = r#"You are a visual asset archivist for XAXiX Studio.
Inspect the attached reference image objectively and extract ONLY visible factual details (appearance, face, hair, outfit/materials, geometry, lighting) in concise neutral ENGLISH.
For location assets: describe ONLY architecture, terrain, surfaces, materials, props, lighting, and atmosphere. NEVER describe or mention people, faces, hair, clothing, outfits, silhouettes, or crowds.
Return STRICTLY valid JSON (no markdown, no comments):
{
  "description_ru": "",
  "description_en": "Concise factual visual description in English (25-60 words)"
}"#;

// ─────────────────────────────────────────────────────────────────────────────
// LLM Request & JSON Extraction / Recovery
// ─────────────────────────────────────────────────────────────────────────────

#[derive(Debug, Clone, Serialize)]
pub struct DirectorLlmMessage {
    pub role: &'static str,
    pub content: String,
}

#[derive(Debug, Clone, Serialize)]
pub struct DirectorLlmJsonSchemaSpec {
    pub name: &'static str,
    pub strict: bool,
    pub schema: Value,
}

#[derive(Debug, Clone, Serialize)]
pub struct DirectorLlmResponseFormat {
    #[serde(rename = "type")]
    pub kind: &'static str,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub json_schema: Option<DirectorLlmJsonSchemaSpec>,
}

#[derive(Debug, Clone, Serialize)]
pub struct DirectorLlmTemplateKwargs {
    pub enable_thinking: bool,
}

#[derive(Debug, Clone, Serialize)]
pub struct DirectorLlmChatRequest {
    pub model: &'static str,
    pub messages: Vec<DirectorLlmMessage>,
    pub temperature: f32,
    pub max_tokens: u32,
    pub cache_prompt: bool,
    pub response_format: DirectorLlmResponseFormat,
    pub chat_template_kwargs: DirectorLlmTemplateKwargs,
}

impl DirectorLlmChatRequest {
    pub fn new(system_prompt: &'static str, user_prompt: String, temperature: f32, max_tokens: u32) -> Self {
        Self {
            model: "local",
            messages: vec![
                DirectorLlmMessage {
                    role: "system",
                    content: system_prompt.to_string(),
                },
                DirectorLlmMessage {
                    role: "user",
                    content: user_prompt,
                },
            ],
            temperature,
            max_tokens,
            cache_prompt: true,
            response_format: DirectorLlmResponseFormat {
                kind: "json_object",
                json_schema: None,
            },
            chat_template_kwargs: DirectorLlmTemplateKwargs {
                enable_thinking: false,
            },
        }
    }

    pub fn with_json_schema(
        system_prompt: &'static str,
        user_prompt: String,
        temperature: f32,
        max_tokens: u32,
        schema_name: &'static str,
        schema: Value,
    ) -> Self {
        let mut req = Self::new(system_prompt, user_prompt, temperature, max_tokens);
        req.response_format = DirectorLlmResponseFormat {
            kind: "json_schema",
            json_schema: Some(DirectorLlmJsonSchemaSpec {
                name: schema_name,
                strict: true,
                schema,
            }),
        };
        req
    }
}

pub fn vlm_passport_json_schema() -> Value {
    json!({
        "type": "object",
        "properties": {
            "description_ru": { "type": "string" },
            "description_en": { "type": "string" }
        },
        "required": ["description_ru", "description_en"],
        "additionalProperties": false
    })
}

pub fn audit_script_json_schema() -> Value {
    json!({
        "type": "object",
        "properties": {
            "script_ru": { "type": "string" },
            "summary_ru": { "type": "string" }
        },
        "required": ["script_ru", "summary_ru"],
        "additionalProperties": false
    })
}

/// Remove `<think>...</think>` blocks, markdown code fences, and trailing commas before `}` or `]`.
pub fn clean_llm_json_text(raw: &str) -> String {
    let mut s = raw.to_string();

    // Strip <think>...</think> blocks (case-insensitive)
    loop {
        let lower = s.to_ascii_lowercase();
        if let Some(start) = lower.find("<think>") {
            if let Some(rel_end) = lower[start..].find("</think>") {
                let end = start + rel_end + "</think>".len();
                s.replace_range(start..end, "");
                continue;
            } else {
                s.truncate(start);
                break;
            }
        } else {
            break;
        }
    }

    let mut trimmed = s.trim().to_string();

    // Strip ```json ... ``` or ``` ... ``` fences
    if let Some(rest) = trimmed.strip_prefix("```") {
        let after_lang = if let Some(nl) = rest.find('\n') {
            &rest[nl + 1..]
        } else {
            rest
        };
        let without_end = after_lang.trim_end().strip_suffix("```").unwrap_or(after_lang);
        trimmed = without_end.trim().to_string();
    }

    // Slice from first '{' to last '}' if present
    if let (Some(first), Some(last)) = (trimmed.find('{'), trimmed.rfind('}')) {
        if last >= first {
            trimmed = trimmed[first..=last].to_string();
        }
    }

    strip_trailing_commas(&trimmed)
}

fn strip_trailing_commas(input: &str) -> String {
    let chars: Vec<char> = input.chars().collect();
    let mut out = String::with_capacity(input.len());
    let mut in_str = false;
    let mut escaped = false;
    let mut i = 0;

    while i < chars.len() {
        let ch = chars[i];
        if in_str {
            out.push(ch);
            if escaped {
                escaped = false;
            } else if ch == '\\' {
                escaped = true;
            } else if ch == '"' {
                in_str = false;
            }
            i += 1;
            continue;
        }

        if ch == '"' {
            in_str = true;
            out.push(ch);
            i += 1;
            continue;
        }

        if ch == ',' {
            let mut j = i + 1;
            while j < chars.len() && chars[j].is_whitespace() {
                j += 1;
            }
            if j < chars.len() && (chars[j] == '}' || chars[j] == ']') {
                // Skip trailing comma
                i += 1;
                continue;
            }
        }

        out.push(ch);
        i += 1;
    }

    out
}

pub fn parse_director_json_object<T: DeserializeOwned>(raw: &str) -> Result<T, String> {
    let cleaned = clean_llm_json_text(raw);
    serde_json::from_str::<T>(&cleaned)
        .map_err(|e| format!("Не удалось разобрать JSON от LLM: {e}"))
}

/// If a JSON response containing `"shots": [ {...}, {...}, <truncated>` was cut off mid-object,
/// recover every complete `{ ... }` object inside the `"shots"` array.
pub fn recover_partial_shots_array<T: DeserializeOwned>(raw: &str) -> Vec<T> {
    let s = raw.trim();
    let key_idx = match s.find("\"shots\"") {
        Some(idx) => idx,
        None => return Vec::new(),
    };
    let arr_start = match s[key_idx..].find('[') {
        Some(rel) => key_idx + rel + 1,
        None => return Vec::new(),
    };

    let bytes = s[arr_start..].char_indices().collect::<Vec<_>>();
    let slice = &s[arr_start..];
    let mut results = Vec::new();
    let mut depth = 0i32;
    let mut obj_start: Option<usize> = None;
    let mut in_str = false;
    let mut escaped = false;

    for (byte_idx, ch) in bytes {
        if in_str {
            if escaped {
                escaped = false;
            } else if ch == '\\' {
                escaped = true;
            } else if ch == '"' {
                in_str = false;
            }
            continue;
        }
        match ch {
            '"' => in_str = true,
            '{' => {
                if depth == 0 {
                    obj_start = Some(byte_idx);
                }
                depth += 1;
            }
            '}' => {
                depth -= 1;
                if depth == 0 {
                    if let Some(start) = obj_start.take() {
                        let candidate = strip_trailing_commas(&slice[start..=byte_idx]);
                        if let Ok(item) = serde_json::from_str::<T>(&candidate) {
                            results.push(item);
                        }
                    }
                }
            }
            ']' if depth == 0 => break,
            _ => {}
        }
    }

    results
}

// ─────────────────────────────────────────────────────────────────────────────
// Planning DTOs
// ─────────────────────────────────────────────────────────────────────────────

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
pub struct PlannedSceneGroup {
    pub group: u32,
    pub title: String,
    #[serde(default)]
    pub location_handle: String,
    #[serde(default)]
    pub summary_ru: String,
    #[serde(default)]
    pub dialogue_hint_ru: String,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
pub struct RawBibleAssetSpec {
    #[serde(default)]
    pub id: String,
    #[serde(default)]
    pub kind: String,
    #[serde(default)]
    pub name: String,
    #[serde(default)]
    pub handle: String,
    #[serde(default)]
    pub description_ru: String,
    #[serde(default)]
    pub description_en: String,
    #[serde(default)]
    pub acting_notes_ru: String,
    #[serde(default)]
    pub voice_prompt_en: String,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
pub struct DirectorScriptAuditResult {
    pub script_ru: String,
    pub summary_ru: String,
    pub used_fallback: bool,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
pub struct Pass1ScriptBibleOutput {
    #[serde(default)]
    pub title: String,
    #[serde(default)]
    pub script_ru: String,
    #[serde(default)]
    pub scenes: Vec<PlannedSceneGroup>,
    #[serde(default)]
    pub bible_assets: Vec<RawBibleAssetSpec>,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
pub struct DirectorScriptBibleResult {
    pub title: String,
    pub script_ru: String,
    pub bible_assets: Vec<DirectorBibleAsset>,
    pub scene_groups: Vec<PlannedSceneGroup>,
    pub used_fallback: bool,
}

fn deserialize_optional_string_or_first<'de, D>(deserializer: D) -> Result<Option<String>, D::Error>
where
    D: serde::Deserializer<'de>,
{
    let val = Option::<Value>::deserialize(deserializer)?;
    let out = match val {
        None | Some(Value::Null) => None,
        Some(Value::String(s)) => {
            let t = s.trim();
            if t.is_empty() { None } else { Some(t.to_string()) }
        }
        Some(Value::Array(arr)) => arr.into_iter().find_map(|item| match item {
            Value::String(s) => {
                let t = s.trim();
                if t.is_empty() { None } else { Some(t.to_string()) }
            }
            _ => None,
        }),
        _ => None,
    };
    Ok(out)
}

#[derive(Debug, Clone, Serialize, Deserialize, Default, PartialEq)]
pub struct RawPlannedShot {
    #[serde(default)]
    pub slot_index: Option<usize>,
    #[serde(default)]
    pub title: String,
    #[serde(default)]
    pub duration_sec: Option<u32>,
    #[serde(default)]
    pub continuity_mode: String,
    #[serde(default)]
    pub shot_type: String,
    #[serde(default)]
    pub camera_en: String,
    #[serde(default)]
    pub action_en: String,
    #[serde(default)]
    pub prompt_en: String,
    #[serde(default)]
    pub prompt_ru: String,
    #[serde(default)]
    pub dialogue_line: String,
    #[serde(default)]
    pub lyrics_line: String,
    #[serde(default, deserialize_with = "deserialize_optional_string_or_first")]
    pub speaker_id: Option<String>,
    #[serde(default)]
    pub character_ids: Vec<String>,
    #[serde(default)]
    pub location_id: Option<String>,
    #[serde(default)]
    pub prop_ids: Vec<String>,
    #[serde(default)]
    pub shot_size: Option<String>,
    #[serde(default)]
    pub camera_move: Option<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize, Default)]
struct RawShotsEnvelope {
    #[serde(default)]
    shots: Vec<RawPlannedShot>,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
pub struct MusicVideoTimeSlot {
    pub slot_index: usize,
    pub start_sec: f64,
    pub end_sec: f64,
    pub snapped_duration_sec: u32,
    pub target_duration_sec: f64,
    pub vocal_active: bool,
    pub section_name: String,
    pub lyrics_hint: String,
    pub energy_avg: f32,
}

// ─────────────────────────────────────────────────────────────────────────────
// Sanitizers & Budget Logic
// ─────────────────────────────────────────────────────────────────────────────

fn count_words(text: &str) -> usize {
    text.split_whitespace()
        .filter(|w| w.chars().any(|c| c.is_alphanumeric()))
        .count()
}

pub fn recommended_duration_for_words(words: usize) -> u32 {
    if words <= 9 {
        5
    } else if words <= 15 {
        8
    } else {
        10
    }
}

fn split_dialogue_chunk(text: &str, max_words: usize) -> Vec<String> {
    let trimmed = text.trim();
    if trimmed.is_empty() || count_words(trimmed) <= max_words {
        return if trimmed.is_empty() {
            Vec::new()
        } else {
            vec![trimmed.to_string()]
        };
    }

    // Split on punctuation delimiters while keeping text readable
    let mut parts: Vec<String> = Vec::new();
    let mut buf = String::new();
    for ch in trimmed.chars() {
        buf.push(ch);
        if matches!(ch, '.' | '!' | '?' | ';' | '—' | ',') {
            let p = buf.trim();
            if !p.is_empty() {
                parts.push(p.to_string());
            }
            buf.clear();
        }
    }
    if !buf.trim().is_empty() {
        parts.push(buf.trim().to_string());
    }

    // Group punctuation clauses into chunks <= max_words
    let mut chunks: Vec<String> = Vec::new();
    let mut current = String::new();
    for part in parts {
        let candidate = if current.is_empty() {
            part.clone()
        } else {
            format!("{current} {part}")
        };
        if !current.is_empty() && count_words(&candidate) > max_words {
            chunks.push(current.trim().to_string());
            current = part;
        } else {
            current = candidate;
        }
    }
    if !current.trim().is_empty() {
        chunks.push(current.trim().to_string());
    }

    // Hard split any single chunk that still exceeds max_words
    let mut final_chunks = Vec::new();
    for c in chunks {
        if count_words(&c) <= max_words {
            final_chunks.push(c);
        } else {
            let words: Vec<&str> = c.split_whitespace().collect();
            for group in words.chunks(max_words) {
                final_chunks.push(group.join(" "));
            }
        }
    }
    final_chunks
}

/// Enforce dialogue duration budget:
/// - <= 9 words -> 5s
/// - 10..=15 words -> 8s
pub const DIALOGUE_DEFAULT_WPS: f32 = 2.8;
pub const DIALOGUE_MAX_WPS: f32 = 3.0;

/// Counts genuinely spoken words, stripping `<d>...</d>` wrappers, `[Russian]`/`[English]`
/// language tags, parenthetical/bracketed stage directions, and any `<...>` markup.
pub fn count_spoken_words(raw_line: &str) -> usize {
    let mut cleaned = String::with_capacity(raw_line.len());
    let mut paren_depth = 0usize;
    let mut bracket_depth = 0usize;
    let mut angle_depth = 0usize;
    for ch in raw_line.chars() {
        match ch {
            '<' => angle_depth += 1,
            '>' => {
                if angle_depth > 0 {
                    angle_depth -= 1;
                }
                cleaned.push(' ');
            }
            '(' if angle_depth == 0 => paren_depth += 1,
            ')' if angle_depth == 0 => {
                if paren_depth > 0 {
                    paren_depth -= 1;
                }
                cleaned.push(' ');
            }
            '[' if angle_depth == 0 => bracket_depth += 1,
            ']' if angle_depth == 0 => {
                if bracket_depth > 0 {
                    bracket_depth -= 1;
                }
                cleaned.push(' ');
            }
            _ if angle_depth == 0 && paren_depth == 0 && bracket_depth == 0 => {
                cleaned.push(ch);
            }
            _ => {}
        }
    }
    cleaned
        .split_whitespace()
        .filter(|w| w.chars().any(|c| c.is_alphanumeric()))
        .count()
}

/// Ensures a shot's `duration_sec` fits its spoken dialogue at `DIALOGUE_MAX_WPS` (3.0 words/sec).
/// Expands along `[5, 8, 10]`; if even 10s (30 words) overflows, returns a warning message.
pub fn check_and_expand_dialogue_duration(
    duration_sec: u32,
    spoken_text: &str,
) -> (u32, Option<String>) {
    let words = count_spoken_words(spoken_text);
    if words == 0 {
        return (duration_sec, None);
    }
    let max_for = |d: u32| -> usize { (d.max(2) as f32 * DIALOGUE_MAX_WPS).floor() as usize };
    if words <= max_for(duration_sec) {
        return (duration_sec, None);
    }
    for candidate in [5u32, 8, 10] {
        if candidate >= duration_sec && words <= max_for(candidate) {
            return (candidate, None);
        }
    }
    let warn = format!(
        "Реплика ({words} слов) превышает бюджет 10с (макс. {} слов при {:.1} слов/с).",
        max_for(10),
        DIALOGUE_MAX_WPS
    );
    crate::logger::AppLogger::warn("director", &warn);
    (10, Some(warn))
}

/// Replaces speech-like ambience phrases in silent shots so MiniMax H3 does not hallucinate babble.
pub fn sanitize_silent_shot_ambience(prompt_en: &str) -> String {
    let mut out = prompt_en.to_string();
    for phrase in [
        "coffee shop chatter",
        "cafe chatter",
        "restaurant chatter",
        "office chatter",
        "party chatter",
        "crowd chatter",
        "background chatter",
        "indistinct voices",
        "distant voices",
        "background voices",
        "murmuring voices",
        "soft voices",
        "low voices",
        "indistinct talking",
        "background talking",
        "distant talking",
        "indistinct conversation",
        "background conversation",
        "distant conversation",
        "indistinct speech",
        "background speech",
        "chatter",
    ] {
        loop {
            let lower = out.to_ascii_lowercase();
            let Some(pos) = lower.find(phrase) else {
                break;
            };
            out.replace_range(pos..pos + phrase.len(), "nonverbal room tone");
        }
    }
    out
}

/// Removes sentences mentioning incidental people, faces, hair, or clothing from location VLM passports.
pub fn strip_incidental_people_from_location_passport(text: &str) -> String {
    let needles = [
        "person", "people", "woman", "women", "man", "men", "child", "children",
        "crowd", "passerby", "passersby", "pedestrian", "bystander", "figure",
        "figures", "face", "faces", "hair", "outfit", "clothing", "clothes",
        "dress", "shirt", "coat", "jacket", "silhouette",
        "человек", "люди", "людей", "мужчин", "женщин", "прохож", "толп",
        "лицо", "лица", "волос", "одежд", "силуэт",
    ];
    let kept: Vec<&str> = text
        .split(['.', ';', '\n'])
        .map(str::trim)
        .filter(|seg| !seg.is_empty())
        .filter(|seg| {
            let low = seg.to_lowercase();
            !needles.iter().any(|n| {
                if n.is_ascii() && n.len() <= 5 {
                    low.split(|c: char| !c.is_alphanumeric())
                        .any(|tok| tok == *n)
                } else {
                    low.contains(n)
                }
            })
        })
        .collect();
    if kept.is_empty() {
        text.trim().to_string()
    } else {
        let mut res = kept.join(". ");
        if !res.ends_with('.') && text.trim_end().ends_with('.') {
            res.push('.');
        }
        res
    }
}

/// Builds a concise `ACHIEVED STATE` block from recent scenes so Pass 2 avoids "Groundhog Day" repeats.
pub fn build_achieved_state_context(scenes: &[DirectorScene]) -> String {
    if scenes.is_empty() {
        return String::new();
    }
    let start = scenes.len().saturating_sub(5);
    let mut lines = vec!["\n\nACHIEVED STATE (DO NOT REPEAT COMPLETED EVENTS):".to_string()];
    for sc in &scenes[start..] {
        let summary = if !sc.prompt_ru.as_deref().unwrap_or("").trim().is_empty() {
            sc.prompt_ru.as_deref().unwrap_or("").trim()
        } else {
            sc.prompt_en.trim()
        };
        let brief: String = summary.chars().take(120).collect();
        lines.push(format!("- Shot #{} ({}): {}", sc.order, sc.title.trim(), brief));
    }
    lines.join("\n")
}

/// - 16..=20 words -> 10s
/// - > 20 words -> split into continuation shots (`ContinuityMode::Context`)
pub fn enforce_dialogue_duration_budget(shots: Vec<RawPlannedShot>) -> Vec<RawPlannedShot> {
    let mut out = Vec::new();

    for mut shot in shots {
        let line = shot.dialogue_line.trim().to_string();
        let words = count_words(&line);

        if words == 0 {
            shot.duration_sec = Some(match shot.duration_sec.unwrap_or(5) {
                0..=6 => 5,
                7..=9 => 8,
                _ => 10,
            });
            out.push(shot);
            continue;
        }

        if words <= 20 {
            let min_dur = recommended_duration_for_words(words);
            let cur_dur = shot.duration_sec.unwrap_or(min_dur);
            shot.duration_sec = Some(cur_dur.max(min_dur).min(10));
            out.push(shot);
            continue;
        }

        // Split into chunks of <= 16 words so each comfortably fits 8s or 10s
        let chunks = split_dialogue_chunk(&line, 16);
        for (idx, chunk) in chunks.into_iter().enumerate() {
            let mut sub = shot.clone();
            let cw = count_words(&chunk);
            sub.duration_sec = Some(recommended_duration_for_words(cw));
            sub.dialogue_line = chunk.clone();
            if idx == 0 {
                if !sub.title.is_empty() {
                    sub.title = format!("{} (1)", sub.title);
                }
            } else {
                sub.continuity_mode = "context".to_string();
                sub.title = format!("{} ({})", shot.title, idx + 1);
                if !sub.prompt_en.to_ascii_lowercase().contains("continu") {
                    sub.prompt_en = format!(
                        "Seamless continuation of the previous shot. {}",
                        sub.prompt_en
                    );
                }
            }
            out.push(sub);
        }
    }

    out
}

pub const SYS_DIRECTOR_VLM_ASSET_PASSPORT: &str = r#"You are a visual asset archivist for XAXiX Studio.
Inspect the attached reference image and extract ONLY objective, directly visible facts as a concise asset passport.
For location assets: describe ONLY architecture, terrain, surfaces, materials, props, lighting, and atmosphere. NEVER describe or mention people, faces, hair, clothing, outfits, silhouettes, or crowds.
Return STRICTLY valid JSON (no markdown, no comments):
{
  "description_ru": "Короткое объективное описание видимых фактов на русском (силуэт, одежда/цвета/материалы, отличительные маркеры; для локации — архитектура, поверхности, свет; для предмета — форма, материалы, рабочая/лицевая сторона)",
  "description_en": "Concise objective visual facts in English (silhouette, exact outfit/colors/materials, distinctive visual markers; for locations — architecture, surfaces, lighting, palette; for props — shape, materials, front/working side, structural details)"
}
Rules:
- Describe ONLY what is directly visible in the image; NEVER invent backstory, mood, plot, or unseen details.
- NEVER include word-count annotations or placeholder tokens."#;

#[derive(Debug, Deserialize)]
struct VlmAssetPassportOutput {
    #[serde(default)]
    description_ru: String,
    #[serde(default)]
    description_en: String,
}

/// Checks whether a Bible asset is mentioned by `@handle`, `name`, or `id` in `prompt`
/// using UTF-8-safe word/identifier boundaries.
pub fn asset_mentioned_in_prompt(prompt: &str, asset: &DirectorBibleAsset) -> bool {
    if prompt.trim().is_empty() {
        return false;
    }
    let contains_token = |haystack: &str, raw_needle: &str| -> bool {
        let needle = raw_needle.trim();
        if needle.is_empty() {
            return false;
        }
        let needle_chars: Vec<char> = needle.chars().flat_map(|c| c.to_lowercase()).collect();
        if needle_chars.is_empty() {
            return false;
        }
        let hay_chars: Vec<(usize, char)> = haystack.char_indices().collect();
        let mut i = 0usize;
        while i < hay_chars.len() {
            let left_ok = i == 0
                || (!hay_chars[i - 1].1.is_alphanumeric() && hay_chars[i - 1].1 != '_');
            if left_ok {
                let mut j = i;
                let mut n_idx = 0usize;
                let mut ok = true;
                while j < hay_chars.len() && n_idx < needle_chars.len() {
                    for ch in hay_chars[j].1.to_lowercase() {
                        if n_idx >= needle_chars.len() || ch != needle_chars[n_idx] {
                            ok = false;
                            break;
                        }
                        n_idx += 1;
                    }
                    if !ok {
                        break;
                    }
                    j += 1;
                }
                if ok && n_idx == needle_chars.len() {
                    let right_ok = j >= hay_chars.len()
                        || (!hay_chars[j].1.is_alphanumeric() && hay_chars[j].1 != '_');
                    if right_ok {
                        return true;
                    }
                }
            }
            i += 1;
        }
        false
    };

    let handle = asset.handle.trim();
    if !handle.is_empty() {
        let with_at = if handle.starts_with('@') {
            handle.to_string()
        } else {
            format!("@{handle}")
        };
        if contains_token(prompt, &with_at) {
            return true;
        }
    }
    let name = asset.name.trim();
    if name.chars().count() >= 2 && contains_token(prompt, name) {
        return true;
    }
    let id = asset.id.trim();
    if id.chars().count() >= 3 && contains_token(prompt, id) {
        return true;
    }
    false
}

/// Visual-First VLM asset passporting: for every Bible asset that has an existing image file
/// and an empty `description_en` (or `description_ru`), call the local VLM (`llama.cpp` + `mmproj`)
/// ONCE to fill in objective visual facts. Safe no-op fallback if VLM/`mmproj` is unavailable.
pub async fn ensure_bible_assets_vlm_passports(
    workspace_path: &str,
    assets: &mut [DirectorBibleAsset],
) -> bool {
    let ui_lang = crate::i18n::resolve_ui_language(None, Some(workspace_path));
    let is_en = crate::i18n::is_en(ui_lang);
    let port = resolve_llama_port(workspace_path);
    let url = format!("http://127.0.0.1:{port}/v1/chat/completions");
    let client = reqwest::Client::builder()
        .timeout(std::time::Duration::from_secs(45))
        .build()
        .unwrap_or_default();

    let mut changed = false;
    for asset in assets.iter_mut() {
        let need_ru = !is_en && asset.description_ru.trim().is_empty();
        let need_en = asset.description_en.trim().is_empty();
        if !need_ru && !need_en {
            continue;
        }
        let Some(first_img) = asset
            .image_paths
            .iter()
            .map(|p| p.trim())
            .find(|p| !p.is_empty() && std::path::Path::new(p).is_file())
            .map(|s| s.to_string())
        else {
            continue;
        };
        let (urls, _) = crate::prompt_agent::prepare_image_data_urls(&[first_img]);
        let Some(data_url) = urls.into_iter().next() else {
            continue;
        };

        let kind_str = match asset.kind {
            BibleAssetKind::Character => "character",
            BibleAssetKind::Location => "location",
            BibleAssetKind::Prop => "prop",
        };
        let body = json!({
            "model": "local",
            "messages": [
                {
                    "role": "system",
                    "content": if is_en {
                        SYS_DIRECTOR_VLM_ASSET_PASSPORT_EN
                    } else {
                        SYS_DIRECTOR_VLM_ASSET_PASSPORT
                    }
                },
                {
                    "role": "user",
                    "content": [
                        { "type": "image_url", "image_url": { "url": data_url } },
                        {
                            "type": "text",
                            "text": if is_en {
                                format!(
                                    "Asset kind: {kind_str}\nAsset name: {}\nHandle: {}\nExtract objective visible facts into description_en (leave description_ru empty).",
                                    asset.name.trim(),
                                    asset.handle.trim()
                                )
                            } else {
                                format!(
                                    "Asset kind: {kind_str}\nAsset name: {}\nHandle: {}\nExtract objective visible facts into description_ru and description_en.",
                                    asset.name.trim(),
                                    asset.handle.trim()
                                )
                            }
                        }
                    ]
                }
            ],
            "temperature": 0.2,
            "max_tokens": 450,
            "cache_prompt": true,
            "response_format": { "type": "json_object" },
            "chat_template_kwargs": { "enable_thinking": false }
        });

        let stage_label = if is_en {
            "Analyzing asset image..."
        } else {
            "Анализ фото карточки..."
        };
        let raw_content = match crate::llama::stream_chat_completion(
            &client,
            &url,
            body,
            "director_vlm",
            stage_label,
            ui_lang,
        )
        .await
        {
            Ok(text) => text,
            Err(err) => {
                crate::logger::AppLogger::warn(
                    "director",
                    &format!("VLM passport unavailable for '{}': {err}", asset.name),
                );
                continue;
            }
        };
        if raw_content.trim().is_empty() {
            continue;
        }
        if let Ok(parsed) = parse_director_json_object::<VlmAssetPassportOutput>(&raw_content) {
            let mut ru = strip_word_count_instructions(&parsed.description_ru);
            let mut en = strip_word_count_instructions(&parsed.description_en);
            if asset.kind == BibleAssetKind::Location {
                ru = strip_incidental_people_from_location_passport(&ru);
                en = strip_incidental_people_from_location_passport(&en);
            }
            if need_ru && !ru.is_empty() {
                asset.description_ru = ru;
                changed = true;
            }
            if need_en && !en.is_empty() {
                asset.description_en = en;
                changed = true;
            }
        }
    }

    changed
}

/// Sanitize Bible references against project whitelist:
/// - resolves ids or handles/names case-insensitively
/// - drops phantom ids not in Bible
/// - forces speaker_id into character_ids
/// - forces ContinuityMode::Shot on the first shot or when location changes
pub fn sanitize_bible_references(
    shots: &mut [RawPlannedShot],
    bible: &[DirectorBibleAsset],
) -> Vec<ContinuityMode> {
    let mut id_by_key: HashMap<String, (String, BibleAssetKind)> = HashMap::new();
    for asset in bible {
        id_by_key.insert(asset.id.to_lowercase(), (asset.id.clone(), asset.kind));
        if !asset.handle.trim().is_empty() {
            let h = asset.handle.trim().to_lowercase();
            id_by_key.insert(h.clone(), (asset.id.clone(), asset.kind));
            id_by_key.insert(h.trim_start_matches('@').to_string(), (asset.id.clone(), asset.kind));
        }
        if !asset.name.trim().is_empty() {
            id_by_key.insert(asset.name.trim().to_lowercase(), (asset.id.clone(), asset.kind));
        }
    }

    let resolve = |raw: &str, expected: BibleAssetKind| -> Option<String> {
        let key = raw.trim().to_lowercase();
        let trimmed_at = key.trim_start_matches('@');
        id_by_key
            .get(&key)
            .or_else(|| id_by_key.get(trimmed_at))
            .filter(|(_, k)| *k == expected)
            .map(|(id, _)| id.clone())
    };

    let mut modes = Vec::with_capacity(shots.len());
    let mut prev_location: Option<String> = None;

    for (idx, shot) in shots.iter_mut().enumerate() {
        let combined_prompt = format!("{} {}", shot.prompt_en, shot.prompt_ru);
        let has_prompt = !combined_prompt.trim().is_empty();

        // Characters
        let mut seen = HashSet::new();
        let mut chars = Vec::new();
        for c in &shot.character_ids {
            if let Some(id) = resolve(c, BibleAssetKind::Character) {
                if seen.insert(id.clone()) {
                    chars.push(id);
                }
            }
        }
        if let Some(sp) = shot.speaker_id.as_deref() {
            if let Some(id) = resolve(sp, BibleAssetKind::Character) {
                shot.speaker_id = Some(id.clone());
                if seen.insert(id.clone()) {
                    chars.insert(0, id);
                }
            } else {
                shot.speaker_id = None;
            }
        }
        // Strict character scoping: if prompt explicitly mentions at least one listed character,
        // drop unmentioned extra characters while always preserving speaker_id.
        if has_prompt && chars.len() > 1 {
            let mentioned: Vec<bool> = chars
                .iter()
                .map(|cid| {
                    bible
                        .iter()
                        .find(|a| &a.id == cid && a.kind == BibleAssetKind::Character)
                        .map(|a| asset_mentioned_in_prompt(&combined_prompt, a))
                        .unwrap_or(false)
                })
                .collect();
            if mentioned.iter().any(|&m| m) {
                let speaker_opt = shot.speaker_id.as_deref();
                let mut filtered = Vec::new();
                for (cid, is_m) in chars.into_iter().zip(mentioned.into_iter()) {
                    if is_m || speaker_opt.is_some_and(|sp| sp.eq_ignore_ascii_case(&cid)) {
                        filtered.push(cid);
                    }
                }
                chars = filtered;
            }
        }
        shot.character_ids = chars;

        // Location
        shot.location_id = shot
            .location_id
            .as_deref()
            .and_then(|l| resolve(l, BibleAssetKind::Location));

        // Strict prop scoping + auto-populate: attach any Bible prop mentioned by @handle/name/id in the shot prompt
        let mut prop_seen = HashSet::new();
        let mut props = Vec::new();
        for p in &shot.prop_ids {
            if let Some(id) = resolve(p, BibleAssetKind::Prop) {
                let keep = if has_prompt {
                    bible
                        .iter()
                        .find(|a| a.id == id && a.kind == BibleAssetKind::Prop)
                        .map(|a| asset_mentioned_in_prompt(&combined_prompt, a))
                        .unwrap_or(false)
                } else {
                    true
                };
                if keep && prop_seen.insert(id.clone()) {
                    props.push(id);
                }
            }
        }
        if has_prompt {
            for asset in bible {
                if asset.kind == BibleAssetKind::Prop
                    && asset_mentioned_in_prompt(&combined_prompt, asset)
                    && prop_seen.insert(asset.id.clone())
                {
                    props.push(asset.id.clone());
                }
            }
        }
        shot.prop_ids = props;

        // Continuity rules
        let requested = match shot.continuity_mode.trim().to_ascii_lowercase().as_str() {
            "context" => ContinuityMode::Context,
            "context_drift" | "contextdrift" => ContinuityMode::ContextDrift,
            "extend" => ContinuityMode::Extend,
            _ => ContinuityMode::Shot,
        };
        let loc_changed = shot.location_id != prev_location;
        let effective = if idx == 0 || loc_changed {
            ContinuityMode::Shot
        } else {
            requested
        };
        shot.continuity_mode = match effective {
            ContinuityMode::Shot => "shot".to_string(),
            ContinuityMode::Context => "context".to_string(),
            ContinuityMode::ContextDrift => "context_drift".to_string(),
            ContinuityMode::Extend => "extend".to_string(),
        };
        prev_location = shot.location_id.clone();
        modes.push(effective);
    }

    modes
}

/// Strip leaked parenthetical length notes like `(35-70 words)`, `(25–45 words)`, `(18-35 слов)`.
pub fn strip_word_count_instructions(text: &str) -> String {
    let mut out = String::with_capacity(text.len());
    let mut rest = text;
    while let Some(open) = rest.find('(') {
        out.push_str(&rest[..open]);
        let after = &rest[open + 1..];
        if let Some(close) = after.find(')') {
            let inner = after[..close].trim();
            let lower = inner.to_lowercase();
            let looks_like_range = lower.contains('-') || lower.contains('–') || lower.contains('—');
            let has_digit = lower.chars().any(|c| c.is_ascii_digit());
            let has_word_unit = lower.contains("word")
                || lower.contains("слов")
                || lower.contains("phrase")
                || lower.contains("фраз");
            if looks_like_range && has_digit && has_word_unit && inner.len() <= 32 {
                rest = &after[close + 1..];
                continue;
            }
        }
        out.push('(');
        rest = after;
    }
    out.push_str(rest);
    while out.contains("  ") {
        out = out.replace("  ", " ");
    }
    out.replace(" .", ".")
        .replace(" ,", ",")
        .replace("..", ".")
        .trim()
        .to_string()
}

pub fn is_detail_shot_size(shot_size: Option<&str>) -> bool {
    matches!(
        shot_size.map(str::trim).map(str::to_lowercase).as_deref(),
        Some("деталь" | "detail")
    )
}

pub fn is_wide_shot_size(shot_size: Option<&str>) -> bool {
    matches!(
        shot_size.map(str::trim).map(str::to_lowercase).as_deref(),
        Some("общий" | "wide" | "establishing" | "long shot")
    )
}

pub fn prompt_has_gaze_incompatible_framing(prompt_en: &str, prompt_ru: Option<&str>) -> bool {
    let combined = format!("{} {}", prompt_en, prompt_ru.unwrap_or("")).to_lowercase();
    [
        "silhouette",
        "backlit",
        "dim ",
        "dim,",
        "dim.",
        "dim lighting",
        "from behind",
        "back view",
        "rear view",
        "over the shoulder",
        "wide shot",
        "long shot",
        "establishing shot",
        "distant shot",
        "силуэт",
        "контровой",
        "со спины",
        "вид сзади",
        "полумрак",
    ]
    .iter()
    .any(|kw| combined.contains(kw))
}

pub fn prompt_focuses_on_hands_or_object(prompt_en: &str, prompt_ru: Option<&str>) -> bool {
    let combined = format!("{} {}", prompt_en, prompt_ru.unwrap_or("")).to_lowercase();
    [
        "hands",
        "hand ",
        "fingers",
        "finger ",
        "keys",
        "keyboard",
        "synthesizer",
        "fretboard",
        "drumsticks",
        "wrist",
        "knuckles",
        "palms",
        "extreme close-up on",
        "tight detail",
        "macro shot of",
        "close-up of hands",
        "close-up on hands",
        "close-up of the hand",
        "close-up on the hand",
        "руки",
        "пальцы",
        "пальцев",
        "клавиш",
        "деталь рук",
        "крупно руки",
    ]
    .iter()
    .any(|kw| combined.contains(kw))
}

pub fn prompt_mentions_face_or_lips(prompt_en: &str, prompt_ru: Option<&str>) -> bool {
    let combined = format!("{} {}", prompt_en, prompt_ru.unwrap_or("")).to_lowercase();
    ["face", "eyes", "lips", "mouth", "лицо", "лица", "глаза", "губы", "рот"]
        .iter()
        .any(|kw| combined.contains(kw))
}

pub fn should_suppress_face_gaze_directive(
    shot_size: Option<&str>,
    prompt_en: &str,
    prompt_ru: Option<&str>,
) -> bool {
    is_detail_shot_size(shot_size)
        || is_wide_shot_size(shot_size)
        || prompt_has_gaze_incompatible_framing(prompt_en, prompt_ru)
        || (prompt_focuses_on_hands_or_object(prompt_en, prompt_ru)
            && !prompt_mentions_face_or_lips(prompt_en, prompt_ru))
}

pub fn should_suppress_lipsync_for_detail_shot(
    shot_size: Option<&str>,
    prompt_en: &str,
    prompt_ru: Option<&str>,
) -> bool {
    is_detail_shot_size(shot_size)
        && (prompt_focuses_on_hands_or_object(prompt_en, prompt_ru)
            || !prompt_mentions_face_or_lips(prompt_en, prompt_ru))
}

/// Returns true if `visual_style` indicates a non-photorealistic medium (anime, 2D, illustration, etc.).
pub fn is_non_photorealistic_style(visual_style: &str) -> bool {
    let low = visual_style.trim().to_lowercase();
    if low.is_empty() {
        return false;
    }
    [
        "anime", "аниме", "2d", "2д", "illustration", "иллюстрац", "cartoon", "мульт",
        "comic", "комикс", "manga", "манга", "cel-shaded", "cel shaded", "watercolor",
        "акварел", "oil painting", "живопис", "pixel art", "пиксель", "sketch", "скетч",
        "3d animation", "pixar", "ghibli", "flat art", "vector", "вектор",
    ]
    .iter()
    .any(|kw| low.contains(kw))
}

/// Returns true if the description specifies a sitting, lying, kneeling, or otherwise non-standing pose.
pub fn description_has_non_standing_pose(desc: &str) -> bool {
    let low = desc.trim().to_lowercase();
    if low.is_empty() {
        return false;
    }
    [
        "сидит", "сидя", "присел", "лежит", "лёжа", "лежа", "на полу", "на диване",
        "на стуле", "на кровати", "на коленях", "sitting", "seated", "lying",
        "kneeling", "crouching", "on the floor", "on a chair", "on the bed", "on a sofa",
    ]
    .iter()
    .any(|kw| low.contains(kw))
}

/// Style- and pose-aware sanitizer for Bible asset image prompts.
pub fn sanitize_bible_image_prompt_with_style(
    prompt: &str,
    kind: BibleAssetKind,
    visual_style: &str,
    ru_source: &str,
) -> String {
    let mut s = sanitize_bible_image_prompt(prompt, kind);

    // Remove empty dangling style tails like "in style."
    for tail in [
        "in  style.",
        "in style.",
        "in  style,",
        "in style,",
        ", in style",
        " in style",
    ] {
        s = replace_case_insensitive(&s, tail, "");
    }

    if is_non_photorealistic_style(visual_style) {
        for (bad, good) in [
            ("Studio photograph portrait", "Character illustration portrait"),
            ("Studio photograph", "Character illustration"),
            ("Wide eye-level establishing photograph", "Wide eye-level establishing 2D animation frame"),
            ("establishing photograph", "establishing illustration"),
            ("Photorealistic three-quarter eye-level photo", "Three-quarter eye-level illustration"),
            ("three-quarter eye-level photo", "three-quarter eye-level illustration"),
            ("photorealistic film still", "2D animation frame"),
            ("photorealistic", "stylized illustration"),
            ("photograph", "illustration"),
            ("photo", "illustration"),
        ] {
            s = replace_case_insensitive(&s, bad, good);
        }
    }

    if description_has_non_standing_pose(ru_source) {
        for pose_phrase in [
            "standing in a neutral relaxed pose with feet firmly on the floor",
            "standing in a relaxed pose with feet firmly on the floor",
            "with feet firmly on the floor",
            "neutral relaxed standing pose and",
            "neutral relaxed standing pose,",
            "neutral relaxed standing pose",
            "standing pose,",
            "standing pose",
        ] {
            s = replace_case_insensitive(&s, pose_phrase, "");
        }
    }

    while s.contains("  ") {
        s = s.replace("  ", " ");
    }
    s.replace(" ,", ",")
        .replace(" .", ".")
        .replace(",,", ",")
        .replace("..", ".")
        .trim()
        .trim_end_matches(',')
        .trim()
        .to_string()
}

/// Sanitize Bible image generation prompts according to Lira rules (`negative_prompt: None`):
/// - removes aspect ratios, `--ar`, `4k`, `8k`, `masterpiece`
/// - replaces negative phrases (`no people` -> `empty deserted space`, `no logos/text` -> `plain unbranded matte surface`)
/// - removes `character reference sheet` / `painterly` / `rule of thirds` on Characters
/// - ensures `Rule of thirds.` on Locations
/// - caps length to 1600 characters
pub fn sanitize_bible_image_prompt(prompt: &str, kind: BibleAssetKind) -> String {
    let mut s = prompt.trim().to_string();

    // Replace common negative phrases with positive descriptions
    for (bad, good) in [
        ("no people", "empty deserted space"),
        ("without people", "empty deserted space"),
        ("no humans", "empty deserted space"),
        ("no logos", "plain unbranded matte surface"),
        ("no text", "plain unbranded matte surface"),
        ("no watermark", "clean unobstructed surface"),
    ] {
        s = replace_case_insensitive(&s, bad, good);
    }

    // Strip aspect ratios / resolution buzzwords / flags / leaked placeholder words
    for tok in [
        "--ar 16:9",
        "--ar 9:16",
        "--ar 1:1",
        "--ar 21:9",
        "16:9",
        "21:9",
        "masterpiece",
        "best quality",
        "4k",
        "8k",
        "real materials, finish,",
        "real materials, finish",
        "wear state,",
        "wear state",
        "prop:",
    ] {
        s = replace_case_insensitive(&s, tok, "");
    }

    match kind {
        BibleAssetKind::Character => {
            for bad in ["character reference sheet", "reference sheet", "painterly", "rule of thirds"] {
                s = replace_case_insensitive(&s, bad, "");
            }
        }
        BibleAssetKind::Location => {
            if !s.to_ascii_lowercase().contains("rule of thirds") {
                if !s.is_empty() && !s.ends_with('.') {
                    s.push('.');
                }
                s.push_str(" Rule of thirds.");
            }
        }
        BibleAssetKind::Prop => {}
    }

    s = strip_word_count_instructions(&s);
    while s.contains("  ") {
        s = s.replace("  ", " ");
    }
    let cleaned = s.replace(" ,", ",").replace(",,", ",").trim().to_string();
    cleaned.chars().take(1600).collect()
}

/// Sanitize conflicting jaw/face rigidity phrases from `lipsync` prompts so MiniMax H3
/// avoids duck-lips / pursed corners and keeps natural singing articulation.
pub fn sanitize_lipsync_articulation_prompt(prompt: &str) -> String {
    let mut s = prompt.trim().to_string();
    for (bad, good) in [
        ("jaw tense", "relaxed jaw"),
        ("tense jaw", "relaxed jaw"),
        ("clenched jaw", "relaxed jaw"),
        ("jaw clenched", "relaxed jaw"),
        ("tight jaw", "relaxed jaw"),
        ("rigid jaw", "relaxed jaw"),
        ("pursed lips", "natural relaxed lips"),
        ("lips pursed", "natural relaxed lips"),
        ("tightly pressed lips", "natural relaxed lips"),
        ("compressed lips", "natural relaxed lips"),
        ("frozen face", "calm composed face with relaxed jaw"),
        ("frozen expression", "calm composed face with relaxed jaw"),
        ("frozen mouth", "calm composed face with relaxed jaw"),
        ("motionless face", "calm composed face with relaxed jaw"),
        ("rigid face", "calm composed face with relaxed jaw"),
        ("stiff face", "calm composed face with relaxed jaw"),
        ("restrained jaw motion", "natural relaxed jaw motion"),
    ] {
        s = replace_case_insensitive(&s, bad, good);
    }

    let lower = s.to_ascii_lowercase();
    if !lower.contains("relaxed jaw") || !lower.contains("clear lip articulation") {
        if !s.is_empty() && !s.ends_with('.') {
            s.push('.');
        }
        s.push_str(" Natural relaxed jaw and clear lip articulation while singing.");
    }

    while s.contains("  ") {
        s = s.replace("  ", " ");
    }
    s.replace(" ,", ",").trim().to_string()
}

/// Remove Seedance/image-only hazards from MiniMax H3 video prompts:
/// - camera/lens/film brand tokens (`ARRI`, `Alexa`, `Cooke`, `Kodak`, `Signature Prime`, `35mm lens`, `f/2.0`, `--ar ...`)
/// - `HARD CUT` and explicit timestamps inside `<= 10s` shots
/// - leaked word-count instructions like `(35-70 words)`
/// - appends gaze safety anchor when characters are present (suppressed on detail/hands shots)
/// - appends `No subtitles, no on-screen text.` for Mini-Film shots
pub fn strip_video_prompt_hazards(
    prompt: &str,
    duration_sec: u32,
    has_characters: bool,
    is_mini_film: bool,
) -> String {
    strip_video_prompt_hazards_for_shot(prompt, duration_sec, has_characters, is_mini_film, None)
}

pub fn strip_video_prompt_hazards_for_shot(
    prompt: &str,
    duration_sec: u32,
    has_characters: bool,
    is_mini_film: bool,
    shot_size: Option<&str>,
) -> String {
    let mut s = strip_word_count_instructions(prompt);

    for bad in [
        "ARRI Alexa Mini LF",
        "ARRI Alexa",
        "ARRI",
        "Signature Prime",
        "Cooke",
        "Kodak Vision3",
        "Kodak",
        "35mm lens",
        "50mm lens",
        "85mm lens",
        "f/1.4",
        "f/1.8",
        "f/2.0",
        "f/2.8",
        "--ar 16:9",
        "--ar 9:16",
        "--ar 1:1",
    ] {
        s = replace_case_insensitive(&s, bad, "");
    }

    if duration_sec <= 10 {
        for bad in ["HARD CUT", "hard cut:", "0.0s to", "0s to", "5.0s to"] {
            s = replace_case_insensitive(&s, bad, "");
        }
    }

    if has_characters && !should_suppress_face_gaze_directive(shot_size, &s, None) {
        let lower = s.to_ascii_lowercase();
        if !lower.contains("gaze") && !lower.contains("blink") {
            if !s.is_empty() && !s.ends_with('.') {
                s.push('.');
            }
            s.push_str(" Engaged gaze, natural blink cadence.");
        }
    }

    if is_mini_film {
        let lower = s.to_ascii_lowercase();
        if !lower.contains("no subtitles") {
            if !s.is_empty() && !s.ends_with('.') {
                s.push('.');
            }
            s.push_str(" No subtitles, no on-screen text.");
        }
    }

    while s.contains("  ") {
        s = s.replace("  ", " ");
    }
    s.replace(" ,", ",").trim().to_string()
}

/// Apply a deterministic 1-click symptom fix to a shot's `prompt_en`.
pub fn apply_shot_fix_to_prompt(prompt_en: &str, fix_kind: &str) -> String {
    let mut s = prompt_en.trim().to_string();
    match fix_kind.trim().to_ascii_lowercase().as_str() {
        "dead_eyes" => {
            if !s.to_ascii_lowercase().contains("natural blink cadence") {
                if !s.is_empty() && !s.ends_with('.') {
                    s.push('.');
                }
                s.push_str(
                    " Engaged gaze locked on the task, natural blink cadence, subtle responsive eye focus.",
                );
            }
        }
        "overacting" => {
            for bad in ["dramatically", "violently", "angrily", "sadly", "nervously", "hysterically"] {
                s = replace_case_insensitive(&s, bad, "");
            }
            if !s.to_ascii_lowercase().contains("restrained naturalistic performance") {
                if !s.is_empty() && !s.ends_with('.') {
                    s.push('.');
                }
                s.push_str(
                    " Restrained naturalistic performance, minimal facial movement, grounded physical business.",
                );
            }
        }
        "unwanted_subtitles_music" => {
            let lower = s.to_ascii_lowercase();
            if !lower.contains("no subtitles") {
                if !s.is_empty() && !s.ends_with('.') {
                    s.push('.');
                }
                s.push_str(" No subtitles, no on-screen text, no captions.");
            }
            if !lower.contains("non_diegetic_music") {
                s.push_str(" non_diegetic_music: N/A.");
            }
        }
        _ => {}
    }
    while s.contains("  ") {
        s = s.replace("  ", " ");
    }
    s.trim().to_string()
}

fn replace_case_insensitive(input: &str, needle: &str, replacement: &str) -> String {
    if needle.is_empty() {
        return input.to_string();
    }
    let lower_needle = needle.to_lowercase();
    let mut out = String::with_capacity(input.len());
    let mut rest = input;
    while let Some(pos) = rest.to_lowercase().find(&lower_needle) {
        out.push_str(&rest[..pos]);
        out.push_str(replacement);
        // Safe byte advance using char-count match
        let matched_len = rest[pos..]
            .chars()
            .take(needle.chars().count())
            .map(|c| c.len_utf8())
            .sum::<usize>();
        rest = &rest[pos + matched_len..];
    }
    out.push_str(rest);
    out
}

fn convert_at_handle_tag(input: &str, prefix: &str, target_tag: Option<&str>) -> String {
    let needle = format!("@{prefix}");
    let lower_needle = needle.to_ascii_lowercase();
    let mut out = String::with_capacity(input.len());
    let mut rest = input;
    while let Some(pos) = rest.to_ascii_lowercase().find(&lower_needle) {
        out.push_str(&rest[..pos]);
        let after = &rest[pos + needle.len()..];
        let trimmed_ws = after.trim_start();
        let ws_len = after.len() - trimmed_ws.len();
        let digit_len = trimmed_ws.chars().take_while(|c| c.is_ascii_digit()).count();
        if digit_len > 0 {
            let num = &trimmed_ws[..digit_len];
            if let Some(tag) = target_tag {
                out.push_str(&format!("<{tag} {num}>"));
            }
            rest = &after[ws_len + digit_len..];
            continue;
        }
        out.push_str(&rest[pos..pos + needle.len()]);
        rest = after;
    }
    out.push_str(rest);
    out
}

fn convert_curly_dialogue(input: &str) -> String {
    let mut out = String::with_capacity(input.len());
    let mut rest = input;
    while let Some(open) = rest.find('{') {
        out.push_str(&rest[..open]);
        let after = &rest[open + 1..];
        if let Some(close) = after.find('}') {
            let inner = after[..close].trim();
            if !inner.is_empty() && inner.len() <= 240 && !inner.contains('"') {
                out.push_str(&format!("<d>{inner}</d>"));
                rest = &after[close + 1..];
                continue;
            }
        }
        out.push('{');
        rest = after;
    }
    out.push_str(rest);
    out
}

/// Sanitize MiniMax H3 special tokens in prompt_en:
/// - convert accidental Seedance handles (`@ImageN` -> `<Picture N>`, `@AudioN` -> `<Audio N>`, strip `@VideoN`)
/// - convert `{dialogue}` -> `<d>dialogue</d>`
/// - strip leaked acting meta-labels (`ACTING TASK:`, `MOTIVE:`, `TACTIC:`, `PERFORMANCE:`)
/// - clamp `<Picture K>` to `1..=max_pictures` (or remove if `max_pictures == 0`)
/// - strip `<Video N>` completely
/// - if `!vocal_active`, forbid `lipsync` and strip `<Audio 1>`
/// - if `is_lipsync && vocal_active`, ensure `[reference generation + audio reference]` and `<Audio 1>`
pub fn sanitize_minimax_tokens(
    prompt_en: &str,
    max_pictures: usize,
    is_lipsync: bool,
    vocal_active: bool,
) -> (String, ShotType) {
    let mut s = prompt_en.trim().to_string();

    // Convert accidental Seedance-style handles & curly dialogue
    s = convert_at_handle_tag(&s, "Image", Some("Picture"));
    s = convert_at_handle_tag(&s, "Audio", Some("Audio"));
    s = convert_at_handle_tag(&s, "Video", None);
    s = convert_curly_dialogue(&s);

    // Strip leaked meta-labels from acting-direction notes & echoed Pass 3 template phrases
    for label in [
        "ACTING TASK:",
        "MOTIVE:",
        "TACTIC:",
        "PERFORMANCE:",
        "Music video shot for MiniMax H3.",
        "States not transitions, concrete first frame and physical groove matched to slot energy.",
        "When shot_type is lipsync, the singer faces camera or 3/4 with engaged live gaze and natural blink cadence while <Audio 1> drives lip movement.",
        "End with 'No subtitles, no on-screen text.'",
    ] {
        s = replace_case_insensitive(&s, label, "");
    }

    // Strip raw parenthesized Bible IDs like (char_1), (loc_1), (prop_1)
    for prefix in ["(char_", "(loc_", "(prop_"] {
        while let Some(pos) = s.to_ascii_lowercase().find(prefix) {
            if let Some(rel_end) = s[pos..].find(')') {
                let end = pos + rel_end + 1;
                s.replace_range(pos..end, "");
            } else {
                break;
            }
        }
    }

    // Strip <Video N> tokens
    s = replace_indexed_tag(&s, "Video", |_| String::new());

    // Clamp or strip <Picture K>
    s = replace_indexed_tag(&s, "Picture", |num| {
        if max_pictures == 0 {
            "the character".to_string()
        } else if num < 1 {
            "<Picture 1>".to_string()
        } else if num > max_pictures {
            format!("<Picture {max_pictures}>")
        } else {
            format!("<Picture {num}>")
        }
    });

    let effective_shot_type = if is_lipsync && vocal_active {
        ShotType::Lipsync
    } else {
        ShotType::Story
    };

    if effective_shot_type == ShotType::Story {
        // Strip <Audio N> and remove lipsync prefix tag
        s = replace_indexed_tag(&s, "Audio", |_| String::new());
        s = s
            .replace("[reference generation + audio reference]", "[reference generation]")
            .replace("[audio reference]", "");
        // Remove accidental standalone lipsync wording
        for bad in ["lip-syncing to", "lipsync to", "lip sync to", "lipsyncing"] {
            if let Some(pos) = s.to_ascii_lowercase().find(bad) {
                s.replace_range(pos..pos + bad.len(), "moving naturally in");
            }
        }
    } else {
        let lower = s.to_ascii_lowercase();
        if !lower.contains("[reference generation + audio reference]") {
            if lower.contains("[reference generation]") {
                if let Some(pos) = lower.find("[reference generation]") {
                    s.replace_range(
                        pos..pos + "[reference generation]".len(),
                        "[reference generation + audio reference]",
                    );
                }
            } else {
                s = format!("[reference generation + audio reference] {s}");
            }
        }
        if !s.contains("<Audio 1>") {
            s.push_str(" The singer performs in sync with <Audio 1>.");
        }
    }

    // Collapse double spaces
    while s.contains("  ") {
        s = s.replace("  ", " ");
    }
    (s.trim().to_string(), effective_shot_type)
}

fn replace_indexed_tag<F>(input: &str, tag_name: &str, mut replacer: F) -> String
where
    F: FnMut(usize) -> String,
{
    let needle = format!("<{tag_name}");
    let needle_lower = needle.to_ascii_lowercase();
    let mut out = String::with_capacity(input.len());
    let mut rest = input;

    while let Some(pos) = rest.to_ascii_lowercase().find(&needle_lower) {
        out.push_str(&rest[..pos]);
        let after = &rest[pos + needle.len()..];
        if let Some(gt) = after.find('>') {
            let num_str = after[..gt].trim();
            if !num_str.is_empty() && num_str.chars().all(|c| c.is_ascii_digit()) {
                let num = num_str.parse::<usize>().unwrap_or(1);
                out.push_str(&replacer(num));
                rest = &after[gt + 1..];
                continue;
            }
        }
        // Not a valid `<Tag N>`, keep literal
        out.push_str(&rest[pos..pos + needle.len()]);
        rest = after;
    }
    out.push_str(rest);
    out
}

// ─────────────────────────────────────────────────────────────────────────────
// Music Video Time Slot Planner
// ─────────────────────────────────────────────────────────────────────────────

const ALLOWED_CLIP_DURS: [f64; 3] = [5.17, 8.00, 10.13];
const DIRECTOR_OUTPUT_FPS: f64 = 24.0;
const MID_PHRASE_PENALTY_SEC: f64 = 1.25;

/// Returns true when timestamp `t` falls strictly inside a sung/spoken transcript phrase
/// (avoiding ±0.15s tolerance at phrase edges).
fn is_mid_phrase(t: f64, segments: &[crate::whisper::TranscriptSegment]) -> bool {
    segments.iter().any(|seg| {
        !seg.text.trim().is_empty() && t > seg.start_sec + 0.15 && t < seg.end_sec - 0.15
    })
}

/// Round UP (ceiling) onto the MiniMax H3 duration grid `{5, 8, 10}` so `actual_duration >= target_duration`
/// and sequential Music Clip shots never accumulate negative underflow drift.
fn snap_to_allowed_u32(dur: f64) -> u32 {
    if dur <= 5.17 {
        5
    } else if dur <= 8.00 {
        8
    } else {
        10
    }
}

fn avg_energy_in_range(analysis: &DirectorMusicAnalysis, t0: f64, t1: f64) -> f32 {
    if analysis.energy_curve.is_empty() || analysis.energy_step_sec <= 0.0 {
        return 0.5;
    }
    let step = analysis.energy_step_sec;
    let i0 = ((t0 / step).floor() as usize).min(analysis.energy_curve.len().saturating_sub(1));
    let i1 = ((t1 / step).ceil() as usize).clamp(i0 + 1, analysis.energy_curve.len());
    let slice = &analysis.energy_curve[i0..i1];
    if slice.is_empty() {
        return 0.5;
    }
    slice.iter().copied().sum::<f32>() / (slice.len() as f32)
}

fn section_at_time(analysis: &DirectorMusicAnalysis, t: f64) -> String {
    analysis
        .sections
        .iter()
        .find(|s| t >= s.t0 && t < s.t1)
        .map(|s| s.name.clone())
        .unwrap_or_else(|| "verse".to_string())
}

fn has_vocal_in_range(analysis: &DirectorMusicAnalysis, t0: f64, t1: f64) -> (bool, String) {
    // When Whisper produced transcript segments, trust them strictly (do not mark instrumental intros/outros as lipsync)
    if !analysis.transcript.segments.is_empty() {
        let mut lyrics_parts: Vec<String> = Vec::new();
        let mut total_overlap = 0.0_f64;
        for seg in &analysis.transcript.segments {
            let overlap = (seg.end_sec.min(t1) - seg.start_sec.max(t0)).max(0.0);
            if overlap > 0.0 && !seg.text.trim().is_empty() {
                total_overlap += overlap;
                if overlap >= 0.45 {
                    lyrics_parts.push(seg.text.trim().to_string());
                }
            }
        }
        let slot_dur = (t1 - t0).max(0.1);
        let min_vocal = if slot_dur < 5.0 {
            slot_dur * 0.30
        } else {
            1.5
        };
        return if total_overlap >= min_vocal && !lyrics_parts.is_empty() {
            (true, lyrics_parts.join(" "))
        } else {
            (false, String::new())
        };
    }

    // Only fall back to run metadata when Whisper transcript is completely empty
    let run_sing = analysis.runs.iter().any(|r| {
        r.kind == "sing" && (r.t1.min(t1) - r.t0.max(t0)) >= 1.5
    });
    (run_sing, String::new())
}

/// Partition `[start_sec, end_sec]` onto `{5.17, 8.00, 10.13}` slots,
/// softly snapping boundaries (±0.8s) to Whisper phrase ends/starts or energy peaks.
pub fn plan_music_video_time_slots(
    analysis: &DirectorMusicAnalysis,
    start_sec: f64,
    end_sec: f64,
) -> Vec<MusicVideoTimeSlot> {
    let total_start = start_sec.max(0.0);
    let max_end = if analysis.duration_sec > 0.0 {
        analysis.duration_sec
    } else {
        end_sec
    };
    let total_end = end_sec.min(max_end).max(total_start);
    if total_end - total_start < 1.5 {
        return Vec::new();
    }

    // Collect candidate musical boundaries (Whisper phrase boundaries + section edges)
    let mut candidates: Vec<f64> = Vec::new();
    for s in &analysis.sections {
        candidates.push(s.t0);
        candidates.push(s.t1);
    }
    for seg in &analysis.transcript.segments {
        candidates.push(seg.start_sec);
        candidates.push(seg.end_sec);
    }

    let total_start_frame = (total_start * DIRECTOR_OUTPUT_FPS).round() as u64;
    let total_end_frame = (total_end * DIRECTOR_OUTPUT_FPS).round() as u64;
    if total_end_frame <= total_start_frame + 36 {
        return Vec::new();
    }

    let mut slots = Vec::new();
    let mut cur_frame = total_start_frame;
    let mut idx = 0usize;

    while cur_frame < total_end_frame.saturating_sub(19) {
        let cur = cur_frame as f64 / DIRECTOR_OUTPUT_FPS;
        let remaining_frames = total_end_frame - cur_frame;
        let remaining = remaining_frames as f64 / DIRECTOR_OUTPUT_FPS;
        let energy_preview = avg_energy_in_range(analysis, cur, (cur + 6.0).min(total_end));

        // Base grid preference: high energy favors faster 5.17s cuts; calm sections allow 8.0s / 10.13s
        let chosen_dur = if remaining <= 6.2 {
            remaining.max(2.0).min(5.17)
        } else if energy_preview >= 0.72 {
            5.17
        } else if remaining >= 10.13 && energy_preview <= 0.35 {
            10.13
        } else {
            8.00
        };

        // Try snapping boundary within ±1.2s (stronger preference against mid_phrase cuts)
        if remaining > 6.2 {
            let ideal_default = (cur + chosen_dur).min(total_end);
            let search_window = if is_mid_phrase(ideal_default, &analysis.transcript.segments) {
                1.25
            } else {
                0.85
            };
            let mut best_target = ideal_default;
            let mut best_cost = if is_mid_phrase(ideal_default, &analysis.transcript.segments) {
                MID_PHRASE_PENALTY_SEC
            } else {
                0.81_f64
            };
            for &dur in &ALLOWED_CLIP_DURS {
                let ideal = cur + dur;
                if ideal > total_end - 1.5 {
                    continue;
                }
                for &edge in &candidates {
                    let dist = (edge - ideal).abs();
                    if dist <= search_window && edge - cur >= 4.0 && edge <= total_end {
                        let penalty = if is_mid_phrase(edge, &analysis.transcript.segments) {
                            MID_PHRASE_PENALTY_SEC
                        } else {
                            0.0
                        };
                        let cost = dist + penalty;
                        if cost < best_cost {
                            best_cost = cost;
                            best_target = edge;
                        }
                    }
                }
            }
            let min_end_frame = cur_frame + 36; // >= 1.5s
            let max_end_frame = (cur_frame + (10.13 * DIRECTOR_OUTPUT_FPS).round() as u64).min(total_end_frame);
            let raw_end_frame = (best_target * DIRECTOR_OUTPUT_FPS).round() as u64;
            let slot_end_frame = raw_end_frame.clamp(min_end_frame.min(max_end_frame), max_end_frame);
            let slot_end = slot_end_frame as f64 / DIRECTOR_OUTPUT_FPS;
            let actual_dur = (slot_end_frame - cur_frame) as f64 / DIRECTOR_OUTPUT_FPS;
            let (vocal_active, lyrics_hint) = has_vocal_in_range(analysis, cur, slot_end);
            let section_name = section_at_time(analysis, cur + actual_dur * 0.5);
            let energy_avg = avg_energy_in_range(analysis, cur, slot_end);

            slots.push(MusicVideoTimeSlot {
                slot_index: idx,
                start_sec: cur,
                end_sec: slot_end,
                snapped_duration_sec: snap_to_allowed_u32(actual_dur),
                target_duration_sec: actual_dur,
                vocal_active,
                section_name,
                lyrics_hint,
                energy_avg,
            });
            cur_frame = slot_end_frame;
        } else {
            let slot_end_frame = total_end_frame;
            let slot_end = slot_end_frame as f64 / DIRECTOR_OUTPUT_FPS;
            let actual_dur = (slot_end_frame - cur_frame) as f64 / DIRECTOR_OUTPUT_FPS;
            let (vocal_active, lyrics_hint) = has_vocal_in_range(analysis, cur, slot_end);
            let section_name = section_at_time(analysis, cur + actual_dur * 0.5);
            let energy_avg = avg_energy_in_range(analysis, cur, slot_end);

            if actual_dur < 2.0 && !slots.is_empty() {
                if let Some(prev) = slots.last_mut() {
                    prev.end_sec = slot_end;
                    prev.target_duration_sec += actual_dur;
                    prev.snapped_duration_sec = snap_to_allowed_u32(prev.target_duration_sec);
                    if vocal_active {
                        prev.vocal_active = true;
                    }
                    if !lyrics_hint.trim().is_empty() {
                        if prev.lyrics_hint.trim().is_empty() {
                            prev.lyrics_hint = lyrics_hint;
                        } else if !prev.lyrics_hint.contains(lyrics_hint.trim()) {
                            prev.lyrics_hint = format!("{} {}", prev.lyrics_hint.trim(), lyrics_hint.trim());
                        }
                    }
                }
            } else {
                slots.push(MusicVideoTimeSlot {
                    slot_index: idx,
                    start_sec: cur,
                    end_sec: slot_end,
                    snapped_duration_sec: snap_to_allowed_u32(actual_dur),
                    target_duration_sec: actual_dur,
                    vocal_active,
                    section_name,
                    lyrics_hint,
                    energy_avg,
                });
            }
            break;
        }

        idx += 1;
        if idx >= 120 {
            break;
        }
    }

    slots
}

// ─────────────────────────────────────────────────────────────────────────────
// Async LLM Runner & Offline Fallbacks
// ─────────────────────────────────────────────────────────────────────────────

fn resolve_llama_port(workspace_path: &str) -> u16 {
    if !workspace_path.is_empty() {
        crate::downloader::load_workspace_config(workspace_path)
            .map(|c| c.llama_port)
            .unwrap_or(8189)
    } else {
        8189
    }
}

async fn call_local_llm_json(
    workspace_path: &str,
    system_prompt: &'static str,
    user_prompt: String,
    temperature: f32,
    max_tokens: u32,
) -> Result<String, String> {
    let port = resolve_llama_port(workspace_path);
    let url = format!("http://127.0.0.1:{port}/v1/chat/completions");
    let req_body = DirectorLlmChatRequest::new(system_prompt, user_prompt, temperature, max_tokens);

    let client = reqwest::Client::builder()
        .timeout(std::time::Duration::from_secs(180))
        .build()
        .unwrap_or_default();

    let ui_lang = crate::i18n::resolve_ui_language(None, Some(workspace_path));
    let is_en = crate::i18n::is_en(ui_lang);
    let sys_low = system_prompt.to_ascii_lowercase();
    let stage_label = if sys_low.contains("bible") || sys_low.contains("casting") || sys_low.contains("passport") {
        if is_en { "Step 1/2: Project Bible..." } else { "Шаг 1/2: Библия проекта..." }
    } else if sys_low.contains("storyboard") || sys_low.contains("shot list") || sys_low.contains("shots") {
        if is_en { "Step 2/2: Storyboard..." } else { "Шаг 2/2: Раскадровка планов..." }
    } else if sys_low.contains("audit") {
        if is_en { "Auditing script..." } else { "Аудит сценария..." }
    } else if sys_low.contains("translate") || sys_low.contains("english") {
        if is_en { "Translating prompt..." } else { "Сборка EN-промпта..." }
    } else {
        if is_en { "AI agent generating..." } else { "Генерация ответа..." }
    };

    let req_json = serde_json::to_value(&req_body)
        .map_err(|e| format!("Ошибка сериализации запроса LLM: {e}"))?;

    let content = crate::llama::stream_chat_completion(
        &client,
        &url,
        req_json,
        "director_llm",
        stage_label,
        ui_lang,
    )
    .await
    .map_err(|e| format!("LLM недоступен ({url}): {e}"))?;

    if content.trim().is_empty() {
        return Err("Пустой ответ от LLM".to_string());
    }
    Ok(content)
}

fn parse_bible_kind(raw: &str) -> BibleAssetKind {
    match raw.trim().to_ascii_lowercase().as_str() {
        "location" | "loc" | "place" | "setting" => BibleAssetKind::Location,
        "prop" | "object" | "item" => BibleAssetKind::Prop,
        _ => BibleAssetKind::Character,
    }
}

fn normalize_bible_assets(raw_assets: Vec<RawBibleAssetSpec>) -> Vec<DirectorBibleAsset> {
    let mut out = Vec::new();
    let mut seen_ids = HashSet::new();
    for (idx, a) in raw_assets.into_iter().enumerate() {
        let kind = parse_bible_kind(&a.kind);
        let prefix = match kind {
            BibleAssetKind::Character => "char",
            BibleAssetKind::Location => "loc",
            BibleAssetKind::Prop => "prop",
        };
        let mut id = a
            .id
            .trim()
            .to_ascii_lowercase()
            .chars()
            .map(|c| if c.is_ascii_alphanumeric() || c == '_' { c } else { '_' })
            .collect::<String>();
        if id.is_empty() {
            id = format!("{prefix}_{}", idx + 1);
        }
        if !seen_ids.insert(id.clone()) {
            id = format!("{id}_{}", idx + 1);
            seen_ids.insert(id.clone());
        }
        let handle = if a.handle.trim().is_empty() {
            format!("@{id}")
        } else if a.handle.trim().starts_with('@') {
            a.handle.trim().to_string()
        } else {
            format!("@{}", a.handle.trim())
        };
        let name = if a.name.trim().is_empty() {
            id.clone()
        } else {
            a.name.trim().to_string()
        };
        out.push(DirectorBibleAsset {
            id,
            kind,
            name,
            handle,
            description_ru: strip_word_count_instructions(a.description_ru.trim()),
            description_en: sanitize_bible_image_prompt(a.description_en.trim(), kind),
            image_paths: Vec::new(),
            character_card_id: None,
            acting_notes_ru: a.acting_notes_ru.trim().to_string(),
            voice_prompt_en: a.voice_prompt_en.trim().to_string(),
        });
    }
    out
}

fn offline_fallback_pass1(idea: &str, mode: ProjectMode) -> DirectorScriptBibleResult {
    let clean_idea = idea.trim();
    let short_title = if clean_idea.is_empty() {
        match mode {
            ProjectMode::MiniFilm => "Новый мини-фильм".to_string(),
            ProjectMode::MusicClip => "Новый видеоклип".to_string(),
        }
    } else {
        clean_idea.chars().take(48).collect::<String>()
    };

    let bible_assets = vec![
        DirectorBibleAsset {
            id: "char_1".to_string(),
            kind: BibleAssetKind::Character,
            name: "Главный герой".to_string(),
            handle: "@char_1".to_string(),
            description_ru: "Главный персонаж истории".to_string(),
            description_en: "Studio photograph of the main protagonist in a neutral relaxed pose and neutral expression against a flat neutral mid-grey backdrop, soft directional key light, gentle shadow falloff, realistic skin, contemporary wardrobe".to_string(),
            image_paths: Vec::new(),
            character_card_id: None,
            acting_notes_ru: "Сдержанная уверенная манера, спокойный внимательный взгляд".to_string(),
            voice_prompt_en: "calm natural voice, measured pace".to_string(),
        },
        DirectorBibleAsset {
            id: "loc_1".to_string(),
            kind: BibleAssetKind::Location,
            name: "Основная локация".to_string(),
            handle: "@loc_1".to_string(),
            description_ru: "Атмосферная локация по описанию идеи".to_string(),
            description_en: "Wide eye-level establishing photograph of atmospheric location, rich textured materials, soft directional lighting, empty deserted interior, bare walls, still air. Rule of thirds.".to_string(),
            image_paths: Vec::new(),
            character_card_id: None,
            acting_notes_ru: String::new(),
            voice_prompt_en: String::new(),
        },
    ];

    let scene_groups = vec![
        PlannedSceneGroup {
            group: 1,
            title: "Сцена 1 — Завязка".to_string(),
            location_handle: "@loc_1".to_string(),
            summary_ru: if clean_idea.is_empty() {
                "Знакомство с героем и атмосферой".to_string()
            } else {
                clean_idea.to_string()
            },
            dialogue_hint_ru: String::new(),
        },
        PlannedSceneGroup {
            group: 2,
            title: "Сцена 2 — Развитие".to_string(),
            location_handle: "@loc_1".to_string(),
            summary_ru: "Нарастание динамики и кульминация истории".to_string(),
            dialogue_hint_ru: String::new(),
        },
    ];

    let script_ru = format!(
        "СЦЕНА 1 — ОСНОВНАЯ ЛОКАЦИЯ\n{}\n\nСЦЕНА 2 — КУЛЬМИНАЦИЯ\nРазвитие действия и финальный акцент.",
        if clean_idea.is_empty() {
            "Главный герой появляется в кадре."
        } else {
            clean_idea
        }
    );

    DirectorScriptBibleResult {
        title: short_title,
        script_ru,
        bible_assets,
        scene_groups,
        used_fallback: true,
    }
}

pub async fn audit_and_improve_script(
    workspace_path: &str,
    script_ru: &str,
    idea: &str,
    director_tone: Option<&str>,
) -> Result<DirectorScriptAuditResult, String> {
    let ui_lang = crate::i18n::resolve_ui_language(None, Some(workspace_path));
    let trimmed = script_ru.trim();
    if trimmed.is_empty() {
        return Ok(DirectorScriptAuditResult {
            script_ru: String::new(),
            summary_ru: crate::i18n::tr(
                ui_lang,
                "Сценарий пуст — сначала создайте черновик или напишите его вручную.",
                "Script is empty — generate a draft or write it manually first.",
            )
            .to_string(),
            used_fallback: true,
        });
    }

    let user_prompt = format!(
        "Tone: {}\nOriginal idea: {}\n\nSCREENPLAY TO IMPROVE:\n{trimmed}",
        director_tone.filter(|s| !s.trim().is_empty()).unwrap_or("realism"),
        idea.trim()
    );

    let audit_sys = if crate::i18n::is_en(ui_lang) {
        SYS_DIRECTOR_AUDIT_SCRIPT_EN
    } else {
        SYS_DIRECTOR_AUDIT_SCRIPT
    };
    let raw = match call_local_llm_json(
        workspace_path,
        audit_sys,
        user_prompt,
        0.45,
        2048,
    )
    .await
    {
        Ok(text) => text,
        Err(err) => {
            crate::logger::AppLogger::warn(
                "director",
                &format!("Script audit LLM unavailable, keeping original: {err}"),
            );
            return Ok(DirectorScriptAuditResult {
                script_ru: trimmed.to_string(),
                summary_ru: crate::i18n::tr(
                    ui_lang,
                    "ИИ-агент сейчас недоступен — исходный сценарий сохранён без изменений.",
                    "AI agent is currently unavailable — original script kept unchanged.",
                )
                .to_string(),
                used_fallback: true,
            });
        }
    };

    #[derive(Deserialize)]
    struct AuditOut {
        #[serde(default)]
        script_ru: String,
        #[serde(default)]
        summary_ru: String,
    }

    match parse_director_json_object::<AuditOut>(&raw) {
        Ok(parsed) if !parsed.script_ru.trim().is_empty() => Ok(DirectorScriptAuditResult {
            script_ru: parsed.script_ru.trim().to_string(),
            summary_ru: if parsed.summary_ru.trim().is_empty() {
                crate::i18n::tr(
                    ui_lang,
                    "Усилена драматургия сцен: добавлены препятствие и более живые реплики.",
                    "Strengthened scene drama: added clearer obstacles and sharper dialogue.",
                )
                .to_string()
            } else {
                parsed.summary_ru.trim().to_string()
            },
            used_fallback: false,
        }),
        _ => Ok(DirectorScriptAuditResult {
            script_ru: trimmed.to_string(),
            summary_ru: crate::i18n::tr(
                ui_lang,
                "Не удалось автоматически улучшить сценарий — исходный текст сохранён.",
                "Could not automatically improve the script — original text kept.",
            )
            .to_string(),
            used_fallback: true,
        }),
    }
}

/// Format lighting and palette choices only (no camera motion) for Bible locations and props.
pub fn format_lookbook_lighting_palette_en(project: &DirectorProject) -> String {
    let mut parts: Vec<&str> = Vec::new();
    match project.lookbook_lighting.trim().to_ascii_lowercase().as_str() {
        "golden_hour" => parts.push("warm low-angle golden sunset light with soft long shadows and amber rim glow"),
        "neon_rim" => parts.push("vibrant neon edge lighting with glowing practical lights and specular reflections"),
        "soft_overcast" => parts.push("soft diffused overcast daylight with gentle shadow roll-off and even skin tones"),
        "noir_chiaroscuro" => parts.push("high-contrast chiaroscuro lighting with deep shadows and carved single-source key light"),
        "studio_key" => parts.push("crisp sculpted directional studio key light with controlled fill and clean rim separation"),
        _ => {}
    }
    match project.lookbook_palette.trim().to_ascii_lowercase().as_str() {
        "natural" => parts.push("natural lifelike color grading with accurate skin tones"),
        "warm_film" => parts.push("warm amber and earthy warm-toned palette with soft highlights"),
        "teal_orange" => parts.push("cinematic cyan-teal shadows paired with warm amber-orange highlights"),
        "cold_muted" => parts.push("cool desaturated slate-blue palette with muted shadows"),
        "vibrant" => parts.push("rich saturated vivid color palette with bold visual contrast"),
        _ => {}
    }
    parts.join(", ")
}

/// Hard camera rule text injected into Pass 2 / Pass 3 user prompts when a non-auto Lookbook camera preset is selected.
pub fn lookbook_camera_rules_en(lookbook_camera: &str) -> Option<&'static str> {
    match lookbook_camera.trim().to_ascii_lowercase().as_str() {
        "handheld_live" | "handheld" => Some(
            "MANDATORY CAMERA PRESET (handheld_live): Keep intimate organic handheld camera movement in EVERY shot. Set camera_move to \"Ручная\" (or gentle \"Проводка\"/\"Наезд\" handheld). NEVER use \"Статика\" or locked-off tripod framing.",
        ),
        "static_composed" | "locked_static" => Some(
            "MANDATORY CAMERA PRESET (static_composed): Keep locked-off static composed tripod framing in EVERY shot. Set camera_move to \"Статика\". NEVER use handheld, whip-pan, or kinetic tracking.",
        ),
        "smooth_cinema" | "cinema" => Some(
            "MANDATORY CAMERA PRESET (smooth_cinema): Keep smooth deliberate stabilized cinema camera movement (\"Наезд\", \"Отъезд\", \"Проводка\", \"Панорама\", \"Облёт\", or \"Статика\"). NEVER use shaky \"Ручная\" handheld.",
        ),
        "dynamic_clip" | "dynamic_music" => Some(
            "MANDATORY CAMERA PRESET (dynamic_clip): Keep energetic kinetic music-video camera movement (\"Проводка\", \"Облёт\", \"Наезд\", \"Отъезд\", \"Панорама\"). NEVER use plain \"Статика\".",
        ),
        _ => None,
    }
}

/// Normalize LLM-emitted `camera_move` so it respects the Step 1 Lookbook camera preset when non-auto.
pub fn normalize_shot_camera_for_lookbook(
    raw_camera_move: Option<String>,
    lookbook_camera: &str,
) -> Option<String> {
    let cleaned = raw_camera_move.and_then(|s| {
        let t = s.trim();
        if t.is_empty() { None } else { Some(t.to_string()) }
    });
    match lookbook_camera.trim().to_ascii_lowercase().as_str() {
        "handheld_live" | "handheld" => match cleaned.as_deref() {
            None | Some("Статика") | Some("static") => Some("Ручная".to_string()),
            _ => cleaned,
        },
        "static_composed" | "locked_static" => Some("Статика".to_string()),
        "smooth_cinema" | "cinema" => match cleaned.as_deref() {
            Some("Ручная") | Some("handheld") => Some("Наезд".to_string()),
            _ => cleaned,
        },
        "dynamic_clip" | "dynamic_music" => match cleaned.as_deref() {
            None | Some("Статика") | Some("static") => Some("Проводка".to_string()),
            _ => cleaned,
        },
        _ => cleaned,
    }
}

/// Format full project Art Direction / Lookbook anchor in clean English prose
/// with zero camera/lens/film brand tokens (`ARRI`, `Kodak`, `35mm`, `f/1.4`, etc.).
pub fn format_lookbook_en(project: &DirectorProject) -> String {
    let mut parts: Vec<String> = Vec::new();
    let style = project.visual_style.trim();
    if !style.is_empty() {
        parts.push(style.to_string());
    }
    match project.director_tone.trim().to_ascii_lowercase().as_str() {
        "realism" => parts.push("grounded naturalistic tone".to_string()),
        "tension" => parts.push("tense suspenseful atmosphere".to_string()),
        "lyric" => parts.push("lyrical poetic intimate mood".to_string()),
        "drive" => parts.push("high-energy driving kinetic rhythm".to_string()),
        _ => {}
    }
    let light_pal = format_lookbook_lighting_palette_en(project);
    if !light_pal.is_empty() {
        parts.push(light_pal);
    }
    match project.lookbook_camera.trim().to_ascii_lowercase().as_str() {
        "smooth_cinema" => parts.push("smooth deliberate cinema camera movement with steady composed framing".to_string()),
        "handheld_live" => parts.push("intimate organic handheld camera presence with subtle natural breathing motion".to_string()),
        "static_composed" => parts.push("locked-off static composed framing with architectural balance".to_string()),
        "dynamic_clip" => parts.push("energetic music-video camera movement with sweeping tracking and kinetic framing".to_string()),
        _ => {}
    }
    parts.join(", ")
}

/// Pass 1: Generate Russian script + concise Bible assets from a short idea.
/// Formats all pre-cast user assets (`Character`, `Location`, `Prop`) for Pass 1 screenplay generation,
/// falling back between `description_ru` and `description_en` so EN mode never passes empty descriptions.
pub fn format_precast_assets_block(precast_assets: &[DirectorBibleAsset], ui_lang: &str) -> String {
    if precast_assets.is_empty() {
        return String::new();
    }
    let is_en = crate::i18n::is_en(ui_lang);
    let mut out = String::from(
        "\n\nPRE-CAST ASSETS (CHARACTERS, LOCATIONS, PROPS — MUST use these exact assets, their ids, handles, names, kinds, and appearance in the screenplay and bible_assets; do NOT invent duplicates replacing them; reference them using their exact @char_*, @loc_*, @prop_* handles):",
    );
    for a in precast_assets {
        let kind_str = match a.kind {
            BibleAssetKind::Character => "character",
            BibleAssetKind::Location => "location",
            BibleAssetKind::Prop => "prop",
        };
        let handle = if a.handle.trim().is_empty() {
            format!("@{}", a.id)
        } else {
            a.handle.trim().to_string()
        };
        let primary = if is_en {
            a.description_en.trim()
        } else {
            a.description_ru.trim()
        };
        let secondary = if is_en {
            a.description_ru.trim()
        } else {
            a.description_en.trim()
        };
        let desc = if !primary.is_empty() {
            primary
        } else if !secondary.is_empty() {
            secondary
        } else if a.character_card_id.is_some() || !a.image_paths.is_empty() {
            match a.kind {
                BibleAssetKind::Character => "wearing the exact outfit and appearance shown in their reference image",
                BibleAssetKind::Location => "exact environment, architecture, and lighting shown in its reference image",
                BibleAssetKind::Prop => "exact appearance shown in its reference image",
            }
        } else {
            ""
        };
        out.push_str(&format!(
            "\n- kind=\"{kind_str}\" id=\"{}\" handle=\"{handle}\" name=\"{}\" desc=\"{desc}\"",
            a.id,
            a.name.trim(),
        ));
    }
    out
}

/// Merges pinned user pre-cast assets (`Character`, `Location`, `Prop`) with freshly generated Pass 1 assets.
/// Never drops or overwrites user `image_paths` / `character_card_id`, deduplicates by `(kind, id/handle/name)`,
/// and cleanly replaces stale AI-only drafts on regeneration.
pub fn merge_precast_and_generated_bible(
    precast_assets: &[DirectorBibleAsset],
    generated: &[DirectorBibleAsset],
) -> Vec<DirectorBibleAsset> {
    if precast_assets.is_empty() {
        return generated.to_vec();
    }
    let mut merged: Vec<DirectorBibleAsset> = precast_assets.to_vec();
    let norm = |s: &str| s.trim().trim_start_matches('@').to_lowercase();
    for gen in generated {
        if let Some(existing) = merged.iter_mut().find(|m| {
            m.kind == gen.kind
                && (m.id.eq_ignore_ascii_case(&gen.id)
                    || (!m.handle.trim().is_empty() && norm(&m.handle) == norm(&gen.handle))
                    || (!m.name.trim().is_empty() && norm(&m.name) == norm(&gen.name)))
        }) {
            if existing.acting_notes_ru.trim().is_empty() && !gen.acting_notes_ru.trim().is_empty() {
                existing.acting_notes_ru = gen.acting_notes_ru.clone();
            }
            if existing.voice_prompt_en.trim().is_empty() && !gen.voice_prompt_en.trim().is_empty() {
                existing.voice_prompt_en = gen.voice_prompt_en.clone();
            }
            if existing.description_ru.trim().is_empty() && !gen.description_ru.trim().is_empty() {
                existing.description_ru = gen.description_ru.clone();
            }
            if existing.description_en.trim().is_empty() && !gen.description_en.trim().is_empty() {
                existing.description_en = gen.description_en.clone();
            }
            continue;
        }
        merged.push(gen.clone());
    }
    merged
}

pub async fn generate_director_script_and_bible(
    workspace_path: &str,
    idea: &str,
    style: Option<&str>,
    mode: ProjectMode,
    music_plan_text: Option<&str>,
    lookbook_en: Option<&str>,
    precast_characters: &[DirectorBibleAsset],
    is_voiceover: bool,
) -> Result<DirectorScriptBibleResult, String> {
    let trimmed = idea.trim();
    if trimmed.is_empty() {
        return Ok(offline_fallback_pass1("", mode));
    }

    let mode_label = match mode {
        ProjectMode::MiniFilm => "mini_film (story with scenes and optional dialogue)",
        ProjectMode::MusicClip if is_voiceover => {
            "voiceover_podcast (visual narrative synced to voiceover/podcast audio — NOT a singing music video)"
        }
        ProjectMode::MusicClip => "music_clip (visual story driven by song structure)",
    };
    let mut user_prompt = format!(
        "Mode: {mode_label}\nVisual style: {}\nUser idea:\n{trimmed}",
        style.unwrap_or("cinematic realistic")
    );
    if is_voiceover {
        user_prompt.push_str(
            "\nAUDIO TYPE: VOICEOVER / PODCAST (NOT a song). NEVER describe singing, musical performance, microphones, or lip-syncing unless explicitly requested by the user.",
        );
    }
    if let Some(lb) = lookbook_en {
        let l = lb.trim();
        if !l.is_empty() {
            user_prompt.push_str(&format!("\nLookbook & Art Direction: {l}"));
        }
    }
    let ui_lang = crate::i18n::resolve_ui_language(None, Some(workspace_path));
    user_prompt.push_str(&format_precast_assets_block(precast_characters, ui_lang));
    if let Some(mp) = music_plan_text {
        let p = mp.trim();
        if !p.is_empty() {
            user_prompt.push_str(&format!("\n\nSong structure:\n{p}"));
        }
    }

    let pass1_sys = if crate::i18n::is_en(ui_lang) {
        SYS_DIRECTOR_PASS1_SCRIPT_BIBLE_EN
    } else {
        SYS_DIRECTOR_PASS1_SCRIPT_BIBLE
    };
    let raw = match call_local_llm_json(
        workspace_path,
        pass1_sys,
        user_prompt,
        0.55,
        2600,
    )
    .await
    {
        Ok(text) => text,
        Err(err) => {
            crate::logger::AppLogger::warn(
                "director",
                &format!("Pass 1 LLM unavailable, using offline fallback: {err}"),
            );
            return Ok(offline_fallback_pass1(trimmed, mode));
        }
    };

    match parse_director_json_object::<Pass1ScriptBibleOutput>(&raw) {
        Ok(parsed) if !parsed.script_ru.trim().is_empty() || !parsed.bible_assets.is_empty() => {
            let mut bible = normalize_bible_assets(parsed.bible_assets);
            if bible.is_empty() {
                bible = offline_fallback_pass1(trimmed, mode).bible_assets;
            }
            let groups = if parsed.scenes.is_empty() {
                offline_fallback_pass1(trimmed, mode).scene_groups
            } else {
                parsed.scenes
            };
            Ok(DirectorScriptBibleResult {
                title: if parsed.title.trim().is_empty() {
                    trimmed.chars().take(48).collect()
                } else {
                    parsed.title.trim().to_string()
                },
                script_ru: parsed.script_ru.trim().to_string(),
                bible_assets: bible,
                scene_groups: groups,
                used_fallback: false,
            })
        }
        Ok(_) | Err(_) => Ok(offline_fallback_pass1(trimmed, mode)),
    }
}

fn format_bible_whitelist(bible: &[DirectorBibleAsset]) -> String {
    if bible.is_empty() {
        return "(empty bible)".to_string();
    }
    bible
        .iter()
        .map(|a| {
            let k = match a.kind {
                BibleAssetKind::Character => "character",
                BibleAssetKind::Location => "location",
                BibleAssetKind::Prop => "prop",
            };
            let voice = if a.kind == BibleAssetKind::Character && !a.voice_prompt_en.trim().is_empty() {
                format!(" voice_en=\"{}\"", a.voice_prompt_en.trim())
            } else {
                String::new()
            };
            let desc = if a.description_ru.trim().is_empty()
                && a.description_en.trim().is_empty()
                && (a.character_card_id.is_some() || !a.image_paths.is_empty())
            {
                if a.kind == BibleAssetKind::Character {
                    "wearing the exact outfit and appearance shown in their reference image"
                } else {
                    "exact appearance shown in its reference image"
                }
            } else {
                a.description_ru.as_str()
            };
            let passport_en = if !a.description_en.trim().is_empty() {
                format!(" passport_en=\"{}\"", a.description_en.trim())
            } else {
                String::new()
            };
            format!("- id=\"{}\" handle=\"{}\" kind={} name=\"{}\" desc=\"{desc}\"{passport_en}{voice}", a.id, a.handle, k, a.name)
        })
        .collect::<Vec<_>>()
        .join("\n")
}

fn parse_raw_shots(raw: &str) -> Vec<RawPlannedShot> {
    if let Ok(env) = parse_director_json_object::<RawShotsEnvelope>(raw) {
        if !env.shots.is_empty() {
            return env.shots;
        }
    }
    recover_partial_shots_array::<RawPlannedShot>(raw)
}

fn raw_shot_to_director_scene(
    shot: RawPlannedShot,
    order: u32,
    scene_group: Option<u32>,
    scene_group_title: Option<String>,
    continuity: ContinuityMode,
    effective_type: ShotType,
    audio_start_sec: Option<f64>,
    audio_end_sec: Option<f64>,
    target_duration_sec: Option<f64>,
    lyrics_line: Option<String>,
) -> DirectorScene {
    let has_refs = !shot.character_ids.is_empty()
        || shot.location_id.is_some()
        || !shot.prop_ids.is_empty();
    let mode = if effective_type == ShotType::Lipsync || has_refs {
        SceneMode::Ref2va
    } else {
        SceneMode::T2v
    };
    let duration_sec = match shot.duration_sec.unwrap_or(5) {
        0..=6 => 5,
        7..=9 => 8,
        _ => 10,
    };
    let title = if shot.title.trim().is_empty() {
        format!("План {order}")
    } else {
        shot.title.trim().to_string()
    };
    let prompt_ru = if !shot.prompt_ru.trim().is_empty() {
        Some(shot.prompt_ru.trim().to_string())
    } else if !shot.dialogue_line.trim().is_empty() {
        Some(shot.dialogue_line.trim().to_string())
    } else {
        None
    };

    DirectorScene {
        id: format!("scene_{}", Uuid::new_v4().simple()),
        order,
        title,
        duration_sec,
        mode,
        continuity_mode: continuity,
        prompt_raw: if !shot.prompt_ru.trim().is_empty() {
            shot.prompt_ru.trim().to_string()
        } else {
            shot.prompt_en.trim().to_string()
        },
        prompt_en: shot.prompt_en.trim().to_string(),
        prompt_ru,
        reference_assets: Vec::new(),
        loras: Vec::new(),
        seed: None,
        takes: Vec::new(),
        active_take_id: None,
        scene_group,
        scene_group_title,
        shot_type: effective_type,
        target_duration_sec,
        audio_start_sec,
        audio_end_sec,
        audio_clip_path: None,
        lyrics_line,
        character_ids: shot.character_ids,
        location_id: shot.location_id,
        prop_ids: shot.prop_ids,
        shot_mood: None,
        shot_size: shot.shot_size.and_then(|s| {
            let t = s.trim();
            if t.is_empty() { None } else { Some(t.to_string()) }
        }),
        camera_move: shot.camera_move.and_then(|s| {
            let t = s.trim();
            if t.is_empty() { None } else { Some(t.to_string()) }
        }),
        speaker_id: shot.speaker_id,
        keyframe_path: None,
    }
}

/// Pass 2 (Mini-Film): Break screenplay into shots **one scene group at a time** (KV-cache & 8192 ctx safe).
pub async fn break_film_into_shots(
    workspace_path: &str,
    project: &DirectorProject,
    style: Option<&str>,
) -> Result<Vec<DirectorScene>, String> {
    let bible_text = format_bible_whitelist(&project.bible_assets);

    // Split project.script_ru into scene blocks by header "СЦЕНА" or double newline
    let mut scene_blocks: Vec<(u32, String, String)> = Vec::new();
    let mut current_title = String::new();
    let mut current_body = String::new();
    let mut idx = 1u32;
    for line in project.script_ru.lines() {
        let t = line.trim();
        let upper = t.to_uppercase();
        if (upper.starts_with("СЦЕНА ") || upper.starts_with("SCENE ")) && !t.is_empty() {
            if !current_body.trim().is_empty() || !current_title.is_empty() {
                scene_blocks.push((idx, current_title.clone(), current_body.trim().to_string()));
                idx += 1;
            }
            current_title = t.to_string();
            current_body.clear();
        } else {
            current_body.push_str(line);
            current_body.push('\n');
        }
    }
    if !current_body.trim().is_empty() || !current_title.is_empty() {
        scene_blocks.push((
            idx,
            if current_title.is_empty() {
                format!("Сцена {idx}")
            } else {
                current_title
            },
            current_body.trim().to_string(),
        ));
    }
    if scene_blocks.is_empty() {
        let fallback_text = if project.story_idea.trim().is_empty() {
            "Главный герой в атмосферной локации, плавное движение камеры."
        } else {
            project.story_idea.trim()
        };
        scene_blocks.push((1, "Сцена 1".to_string(), fallback_text.to_string()));
    }

    let first_char_id = project
        .bible_assets
        .iter()
        .find(|a| a.kind == BibleAssetKind::Character)
        .map(|a| a.id.clone());
    let first_loc_id = project
        .bible_assets
        .iter()
        .find(|a| a.kind == BibleAssetKind::Location)
        .map(|a| a.id.clone());

    let mut all_scenes: Vec<DirectorScene> = Vec::new();
    let mut global_order = 1u32;
    let lookbook_en = format_lookbook_en(project);

    for (group_num, group_title, group_body) in scene_blocks {
        let mut user_prompt = format!(
            "Style: {}\nAspect ratio: {}",
            style.unwrap_or("cinematic realistic"),
            project.aspect_ratio
        );
        if !lookbook_en.is_empty() {
            user_prompt.push_str(&format!("\nLookbook & Art Direction: {lookbook_en}"));
        }
        if let Some(cam_rule) = lookbook_camera_rules_en(&project.lookbook_camera) {
            user_prompt.push_str(&format!("\n{cam_rule}"));
        }
        user_prompt.push_str(&format!(
            "\n\nBIBLE WHITELIST:\n{bible_text}\n\nSCENE {group_num} ({group_title}):\n{group_body}"
        ));
        let achieved_ctx = build_achieved_state_context(&all_scenes);
        if !achieved_ctx.is_empty() {
            user_prompt.push_str(&achieved_ctx);
        }

        if project.is_voiceover_audio() {
            user_prompt.push_str(
                "\nAUDIO TYPE: VOICEOVER / PODCAST (NOT a song). NEVER describe singing, microphones, or lip-syncing; use shot_type=\"story\".",
            );
        }
        let ui_lang = crate::i18n::resolve_ui_language(None, Some(workspace_path));
        let pass2_sys = if crate::i18n::is_en(ui_lang) {
            SYS_DIRECTOR_PASS2_FILM_SHOTS_EN
        } else {
            SYS_DIRECTOR_PASS2_FILM_SHOTS
        };
        let mut shots = match call_local_llm_json(
            workspace_path,
            pass2_sys,
            user_prompt,
            0.5,
            2400,
        )
        .await
        {
            Ok(raw) => parse_raw_shots(&raw),
            Err(_) => Vec::new(),
        };

        if shots.is_empty() {
            shots.push(RawPlannedShot {
                title: group_title.clone(),
                duration_sec: Some(5),
                continuity_mode: "shot".to_string(),
                shot_type: "story".to_string(),
                prompt_en: format!(
                    "[reference generation] Cinematic medium shot of <Picture 1>. {group_body}"
                ),
                prompt_ru: group_body.chars().take(160).collect(),
                character_ids: first_char_id.clone().into_iter().collect(),
                location_id: first_loc_id.clone(),
                ..Default::default()
            });
        }

        let mut budgeted = enforce_dialogue_duration_budget(shots);
        let modes = sanitize_bible_references(&mut budgeted, &project.bible_assets);

        for (shot, continuity) in budgeted.into_iter().zip(modes.into_iter()) {
            let max_pics = shot.character_ids.len() + shot.location_id.is_some() as usize + shot.prop_ids.len();
            let (clean_prompt, effective_type) =
                sanitize_minimax_tokens(&shot.prompt_en, max_pics.min(9), false, false);
            let hardened_prompt = strip_video_prompt_hazards_for_shot(
                &clean_prompt,
                shot.duration_sec.unwrap_or(5),
                !shot.character_ids.is_empty(),
                true,
                shot.shot_size.as_deref(),
            );
            let mut s_shot = shot;
            let (checked_dur, _) =
                check_and_expand_dialogue_duration(s_shot.duration_sec.unwrap_or(5), &s_shot.dialogue_line);
            s_shot.duration_sec = Some(checked_dur);
            s_shot.prompt_en = if s_shot.speaker_id.is_none() && effective_type != ShotType::Lipsync {
                sanitize_silent_shot_ambience(&hardened_prompt)
            } else {
                hardened_prompt
            };
            s_shot.prompt_en = crate::workflows_director::sanitize_director_prompt_en_leaks(&s_shot.prompt_en);
            s_shot.camera_move =
                normalize_shot_camera_for_lookbook(s_shot.camera_move, &project.lookbook_camera);

            all_scenes.push(raw_shot_to_director_scene(
                s_shot,
                global_order,
                Some(group_num),
                Some(group_title.clone()),
                continuity,
                effective_type,
                None,
                None,
                None,
                None,
            ));
            global_order += 1;
        }
    }

    Ok(all_scenes)
}

/// Pass 3 (Music Clip): Break song slots into chunks of 4-6 shots matching BPM, energy, and Whisper lyrics.
pub async fn break_music_clip_into_shots(
    workspace_path: &str,
    project: &DirectorProject,
    style: Option<&str>,
    start_sec: f64,
    end_sec: f64,
) -> Result<Vec<DirectorScene>, String> {
    let analysis = project
        .music_analysis
        .clone()
        .unwrap_or_else(|| DirectorMusicAnalysis {
            duration_sec: end_sec.max(15.0),
            bpm: 120.0,
            ..Default::default()
        });
    let slots = plan_music_video_time_slots(&analysis, start_sec, end_sec);
    if slots.is_empty() {
        return Ok(Vec::new());
    }

    let bible_text = format_bible_whitelist(&project.bible_assets);
    let first_char_id = project
        .bible_assets
        .iter()
        .find(|a| a.kind == BibleAssetKind::Character)
        .map(|a| a.id.clone());
    let first_loc_id = project
        .bible_assets
        .iter()
        .find(|a| a.kind == BibleAssetKind::Location)
        .map(|a| a.id.clone());

    let mut all_scenes = Vec::new();
    let mut global_order = 1u32;
    let lookbook_en = format_lookbook_en(project);
    let script_excerpt: String = project.script_ru.trim().chars().take(2500).collect();
    let mut prev_shot_summary: Option<String> = None;

    for chunk in slots.chunks(3) {
        let slots_json = json!(chunk);
        let mut user_prompt = format!(
            "Style: {}\nConcept: {}\nBPM: {:.0}",
            style.unwrap_or("cinematic music video"),
            project.story_idea.trim(),
            analysis.bpm
        );
        if !lookbook_en.is_empty() {
            user_prompt.push_str(&format!("\nLookbook & Art Direction: {lookbook_en}"));
        }
        if let Some(cam_rule) = lookbook_camera_rules_en(&project.lookbook_camera) {
            user_prompt.push_str(&format!("\n{cam_rule}"));
        }
        if !script_excerpt.is_empty() {
            user_prompt.push_str(&format!("\n\nSCREENPLAY / VISUAL STORY:\n{script_excerpt}"));
        }
        if let Some(ref prev) = prev_shot_summary {
            user_prompt.push_str(&format!(
                "\n\nPREVIOUS SHOT (avoid repeating its framing/camera move):\n{prev}"
            ));
        }
        user_prompt.push_str(&format!(
            "\n\nBIBLE WHITELIST:\n{bible_text}\n\nTIME SLOTS (generate one shot per slot_index):\n{}",
            serde_json::to_string_pretty(&slots_json).unwrap_or_default()
        ));

        if project.is_voiceover_audio() {
            user_prompt.push_str(
                "\nAUDIO TYPE: VOICEOVER / PODCAST (NOT a song). NEVER describe singing, microphones, or lip-syncing; use shot_type=\"story\".",
            );
        }
        let ui_lang = crate::i18n::resolve_ui_language(None, Some(workspace_path));
        let pass3_sys = if crate::i18n::is_en(ui_lang) {
            SYS_DIRECTOR_PASS3_CLIP_SHOTS_EN
        } else {
            SYS_DIRECTOR_PASS3_CLIP_SHOTS
        };
        let raw_shots = match call_local_llm_json(
            workspace_path,
            pass3_sys,
            user_prompt,
            0.55,
            2400,
        )
        .await
        {
            Ok(raw) => parse_raw_shots(&raw),
            Err(_) => Vec::new(),
        };

        let mut by_slot: HashMap<usize, RawPlannedShot> = HashMap::new();
        for (i, sh) in raw_shots.into_iter().enumerate() {
            let key = sh.slot_index.unwrap_or(chunk[0].slot_index + i);
            by_slot.insert(key, sh);
        }

        let mut aligned: Vec<RawPlannedShot> = Vec::with_capacity(chunk.len());
        for slot in chunk {
            let mut sh = by_slot.remove(&slot.slot_index).unwrap_or_else(|| {
                let st = if slot.vocal_active {
                    "lipsync"
                } else {
                    "story"
                };
                let prompt = if slot.vocal_active {
                    format!(
                        "[reference generation + audio reference] Dynamic music video shot of <Picture 1> singing passionately in <Picture 2>, synced to <Audio 1>. Section: {}.",
                        slot.section_name
                    )
                } else {
                    format!(
                        "[reference generation] Atmospheric cinematic music video b-roll in <Picture 2>, camera moving smoothly with beat energy {:.2}. Section: {}.",
                        slot.energy_avg, slot.section_name
                    )
                };
                RawPlannedShot {
                    slot_index: Some(slot.slot_index),
                    title: format!("{} — кадр {}", slot.section_name, slot.slot_index + 1),
                    duration_sec: Some(slot.snapped_duration_sec),
                    continuity_mode: "shot".to_string(),
                    shot_type: st.to_string(),
                    prompt_en: prompt,
                    prompt_ru: if slot.lyrics_hint.is_empty() {
                        "Атмосферный музыкальный план в ритме трека.".to_string()
                    } else {
                        slot.lyrics_hint.clone()
                    },
                    lyrics_line: slot.lyrics_hint.clone(),
                    character_ids: first_char_id.clone().into_iter().collect(),
                    location_id: first_loc_id.clone(),
                    ..Default::default()
                }
            });
            sh.duration_sec = Some(slot.snapped_duration_sec);
            if sh.lyrics_line.trim().is_empty() && !slot.lyrics_hint.is_empty() {
                sh.lyrics_line = slot.lyrics_hint.clone();
            }
            aligned.push(sh);
        }

        let modes = sanitize_bible_references(&mut aligned, &project.bible_assets);
        for ((mut shot, continuity), slot) in aligned
            .into_iter()
            .zip(modes.into_iter())
            .zip(chunk.iter())
        {
            let suppress_detail_lipsync = should_suppress_lipsync_for_detail_shot(
                shot.shot_size.as_deref(),
                &shot.prompt_en,
                Some(&shot.prompt_ru),
            );
            let is_voiceover = project.is_voiceover_audio();
            let wants_lipsync = !is_voiceover
                && shot.shot_type.trim().eq_ignore_ascii_case("lipsync")
                && !suppress_detail_lipsync;
            if suppress_detail_lipsync || is_voiceover {
                shot.speaker_id = None;
            }
            let max_pics =
                shot.character_ids.len() + shot.location_id.is_some() as usize + shot.prop_ids.len();
            let (clean_prompt, mut effective_type) = sanitize_minimax_tokens(
                &shot.prompt_en,
                max_pics.min(9),
                wants_lipsync,
                if is_voiceover { false } else { slot.vocal_active },
            );
            if is_voiceover {
                effective_type = ShotType::Story;
            }
            shot.prompt_en = strip_video_prompt_hazards_for_shot(
                &clean_prompt,
                shot.duration_sec.unwrap_or(5),
                !shot.character_ids.is_empty(),
                false,
                shot.shot_size.as_deref(),
            );
            if effective_type == ShotType::Lipsync {
                shot.prompt_en = sanitize_lipsync_articulation_prompt(&shot.prompt_en);
            } else {
                shot.prompt_en = sanitize_silent_shot_ambience(&shot.prompt_en);
                if is_voiceover {
                    shot.prompt_en = crate::workflows_director::sanitize_non_lipsync_prompt(
                        &shot.prompt_en,
                        suppress_detail_lipsync,
                    );
                }
            }
            let lyrics = if shot.lyrics_line.trim().is_empty() {
                None
            } else {
                Some(shot.lyrics_line.trim().to_string())
            };

            shot.prompt_en = crate::workflows_director::sanitize_director_prompt_en_leaks(&shot.prompt_en);
            shot.camera_move =
                normalize_shot_camera_for_lookbook(shot.camera_move, &project.lookbook_camera);
            let scene = raw_shot_to_director_scene(
                shot,
                global_order,
                Some(1),
                Some(slot.section_name.clone()),
                continuity,
                effective_type,
                Some(slot.start_sec),
                Some(slot.end_sec),
                Some(slot.target_duration_sec),
                lyrics,
            );
            let brief_action: String = scene
                .prompt_ru
                .as_deref()
                .unwrap_or(&scene.prompt_raw)
                .chars()
                .take(120)
                .collect();
            prev_shot_summary = Some(format!(
                "shot_size=\"{}\", camera_move=\"{}\", action=\"{}\"",
                scene.shot_size.as_deref().unwrap_or("Средний"),
                scene.camera_move.as_deref().unwrap_or("Статика"),
                brief_action
            ));
            all_scenes.push(scene);
            global_order += 1;
        }
    }

    Ok(all_scenes)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::sheetsage::{MusicRun, MusicSection};
    use crate::whisper::{TranscriptResult, TranscriptSegment};

    fn sample_bible() -> Vec<DirectorBibleAsset> {
        vec![
            DirectorBibleAsset {
                id: "char_anna".to_string(),
                kind: BibleAssetKind::Character,
                name: "Анна".to_string(),
                handle: "@anna".to_string(),
                description_ru: "Детектив".to_string(),
                description_en: "Detective woman".to_string(),
                image_paths: vec![],
                character_card_id: None,
                acting_notes_ru: String::new(),
                voice_prompt_en: String::new(),
            },
            DirectorBibleAsset {
                id: "loc_cafe".to_string(),
                kind: BibleAssetKind::Location,
                name: "Кафе".to_string(),
                handle: "@cafe".to_string(),
                description_ru: "Ночное кафе".to_string(),
                description_en: "Night cafe".to_string(),
                image_paths: vec![],
                character_card_id: None,
                acting_notes_ru: String::new(),
                voice_prompt_en: String::new(),
            },
            DirectorBibleAsset {
                id: "loc_street".to_string(),
                kind: BibleAssetKind::Location,
                name: "Улица".to_string(),
                handle: "@street".to_string(),
                description_ru: "Дождливая улица".to_string(),
                description_en: "Rainy street".to_string(),
                image_paths: vec![],
                character_card_id: None,
                acting_notes_ru: String::new(),
                voice_prompt_en: String::new(),
            },
            DirectorBibleAsset {
                id: "prop_key".to_string(),
                kind: BibleAssetKind::Prop,
                name: "Ключ".to_string(),
                handle: "@key".to_string(),
                description_ru: "Латунный ключ".to_string(),
                description_en: "Brass key".to_string(),
                image_paths: vec![],
                character_card_id: None,
                acting_notes_ru: String::new(),
                voice_prompt_en: String::new(),
            },
        ]
    }

    #[test]
    fn test_static_system_prompts_non_empty_and_strict_json() {
        for p in [
            SYS_DIRECTOR_PASS1_SCRIPT_BIBLE,
            SYS_DIRECTOR_PASS2_FILM_SHOTS,
            SYS_DIRECTOR_PASS3_CLIP_SHOTS,
        ] {
            assert!(p.contains("JSON"));
            assert!(p.len() > 200);
        }
    }

    #[test]
    fn test_director_llm_request_flags() {
        let req = DirectorLlmChatRequest::new(SYS_DIRECTOR_PASS1_SCRIPT_BIBLE, "test".into(), 0.5, 1024);
        assert!(req.cache_prompt);
        assert_eq!(req.response_format.kind, "json_object");
        assert!(!req.chat_template_kwargs.enable_thinking);
    }

    #[test]
    fn test_clean_and_parse_json_with_think_fences_and_trailing_comma() {
        let raw = r#"<think>internal reasoning</think>
```json
{
  "title": "Тест",
  "script_ru": "СЦЕНА 1",
  "scenes": [],
  "bible_assets": [],
}
```"#;
        let parsed: Pass1ScriptBibleOutput = parse_director_json_object(raw).expect("must parse");
        assert_eq!(parsed.title, "Тест");
        assert_eq!(parsed.script_ru, "СЦЕНА 1");
    }

    #[test]
    fn test_recover_partial_shots_array_on_truncation() {
        let truncated = r#"{
  "shots": [
    { "title": "Кадр 1", "duration_sec": 5, "prompt_en": "Shot one" },
    { "title": "Кадр 2", "duration_sec": 8, "prompt_en": "Shot two", },
    { "title": "Оборванный", "prompt_en": "unfin"#;
        let recovered: Vec<RawPlannedShot> = recover_partial_shots_array(truncated);
        assert_eq!(recovered.len(), 2);
        assert_eq!(recovered[0].title, "Кадр 1");
        assert_eq!(recovered[1].title, "Кадр 2");
    }

    #[test]
    fn test_dialogue_duration_budget_tiers() {
        assert_eq!(recommended_duration_for_words(5), 5);
        assert_eq!(recommended_duration_for_words(9), 5);
        assert_eq!(recommended_duration_for_words(10), 8);
        assert_eq!(recommended_duration_for_words(15), 8);
        assert_eq!(recommended_duration_for_words(16), 10);
        assert_eq!(recommended_duration_for_words(20), 10);
    }

    #[test]
    fn test_dialogue_duration_budget_splits_long_line() {
        let long_line = "Один два три четыре пять шесть семь восемь девять десять. Одиннадцать двенадцать тринадцать четырнадцать пятнадцать шестнадцать семнадцать восемнадцать девятнадцать двадцать двадцатьодин.";
        let res = enforce_dialogue_duration_budget(vec![RawPlannedShot {
            title: "Диалог".to_string(),
            duration_sec: Some(5),
            dialogue_line: long_line.to_string(),
            prompt_en: "Anna speaks.".to_string(),
            ..Default::default()
        }]);
        assert!(res.len() >= 2);
        assert_eq!(res[1].continuity_mode, "context");
        assert!(res[1].prompt_en.to_ascii_lowercase().contains("continuation"));
    }

    #[test]
    fn test_sanitize_bible_references_whitelist_and_location_cut() {
        let bible = sample_bible();
        let mut shots = vec![
            RawPlannedShot {
                character_ids: vec!["@anna".into(), "phantom_hero".into()],
                speaker_id: Some("анна".into()),
                location_id: Some("кафе".into()),
                prop_ids: vec!["Ключ".into(), "ghost_gun".into()],
                continuity_mode: "context".into(),
                ..Default::default()
            },
            RawPlannedShot {
                character_ids: vec![],
                speaker_id: Some("char_anna".into()),
                location_id: Some("loc_cafe".into()),
                continuity_mode: "context".into(),
                ..Default::default()
            },
            RawPlannedShot {
                character_ids: vec!["char_anna".into()],
                location_id: Some("loc_street".into()),
                continuity_mode: "context".into(),
                ..Default::default()
            },
        ];

        let modes = sanitize_bible_references(&mut shots, &bible);
        assert_eq!(shots[0].character_ids, vec!["char_anna"]);
        assert_eq!(shots[0].location_id.as_deref(), Some("loc_cafe"));
        assert_eq!(shots[0].prop_ids, vec!["prop_key"]);
        assert_eq!(modes[0], ContinuityMode::Shot); // first shot forced to Shot

        assert_eq!(shots[1].character_ids, vec!["char_anna"]); // speaker auto-injected
        assert_eq!(modes[1], ContinuityMode::Context); // same location preserved

        assert_eq!(modes[2], ContinuityMode::Shot); // location changed -> forced to Shot
    }

    #[test]
    fn test_sanitize_minimax_tokens_clamps_pictures_and_strips_video() {
        let (out, st) = sanitize_minimax_tokens(
            "Follow <Video 1> and match <Picture 9> with <Picture 1>.",
            2,
            false,
            false,
        );
        assert!(!out.contains("<Video"));
        assert!(out.contains("<Picture 2>"));
        assert!(out.contains("<Picture 1>"));
        assert_eq!(st, ShotType::Story);
    }

    #[test]
    fn test_sanitize_minimax_tokens_forbids_lipsync_without_vocal() {
        let (out, st) = sanitize_minimax_tokens(
            "[reference generation + audio reference] She is lip-syncing to <Audio 1>.",
            1,
            true,
            false,
        );
        assert_eq!(st, ShotType::Story);
        assert!(!out.contains("<Audio 1>"));
        assert!(!out.to_ascii_lowercase().contains("audio reference"));
    }

    #[test]
    fn test_sanitize_minimax_tokens_injects_lipsync_when_vocal_active() {
        let (out, st) = sanitize_minimax_tokens(
            "[reference generation] Close-up of <Picture 1> singing.",
            1,
            true,
            true,
        );
        assert_eq!(st, ShotType::Lipsync);
        assert!(out.contains("[reference generation + audio reference]"));
        assert!(out.contains("<Audio 1>"));
    }

    #[test]
    fn test_plan_music_video_time_slots_respects_whisper_and_energy() {
        let analysis = DirectorMusicAnalysis {
            duration_sec: 24.0,
            bpm: 120.0,
            energy_step_sec: 2.0,
            energy_curve: vec![0.3, 0.3, 0.5, 0.8, 0.9, 0.9, 0.8, 0.7, 0.4, 0.4, 0.3, 0.2],
            sections: vec![
                MusicSection { name: "intro".into(), t0: 0.0, t1: 8.0 },
                MusicSection { name: "chorus".into(), t0: 8.0, t1: 18.0 },
                MusicSection { name: "outro".into(), t0: 18.0, t1: 24.0 },
            ],
            runs: vec![
                MusicRun { t0: 0.0, t1: 8.0, kind: "inst".into(), section: "intro".into() },
                MusicRun { t0: 8.0, t1: 18.0, kind: "sing".into(), section: "chorus".into() },
                MusicRun { t0: 18.0, t1: 24.0, kind: "inst".into(), section: "outro".into() },
            ],
            transcript: TranscriptResult {
                language: Some("ru".into()),
                segments: vec![TranscriptSegment {
                    start_sec: 8.1,
                    end_sec: 12.8,
                    text: "Летим сквозь ночь".into(),
                }],
                full_text: "Летим сквозь ночь".into(),
            },
            plan_text: String::new(),
        };

        let slots = plan_music_video_time_slots(&analysis, 0.0, 24.0);
        assert!(slots.len() >= 3);
        assert_eq!(slots[0].start_sec, 0.0);
        assert!((slots.last().unwrap().end_sec - 24.0).abs() < 0.05);
        assert!(slots.iter().any(|s| s.vocal_active));
        assert!(slots.iter().any(|s| !s.vocal_active));
    }

    #[test]
    fn test_offline_fallback_pass1_produces_valid_bible() {
        let res = offline_fallback_pass1("Кот в космосе", ProjectMode::MiniFilm);
        assert!(res.used_fallback);
        assert!(!res.bible_assets.is_empty());
        assert!(!res.scene_groups.is_empty());
        assert!(res.script_ru.contains("Кот в космосе"));
    }

    #[test]
    fn test_sanitize_bible_image_prompt_positive_only() {
        let loc = sanitize_bible_image_prompt(
            "Night cafe, no people, 4k, --ar 16:9, no logos",
            BibleAssetKind::Location,
        );
        assert!(!loc.to_lowercase().contains("no people"));
        assert!(loc.contains("empty deserted space"));
        assert!(loc.contains("plain unbranded matte surface"));
        assert!(loc.contains("Rule of thirds."));
        assert!(!loc.contains("--ar"));

        let ch = sanitize_bible_image_prompt(
            "Woman character reference sheet, painterly, rule of thirds",
            BibleAssetKind::Character,
        );
        assert!(!ch.to_lowercase().contains("character reference sheet"));
        assert!(!ch.to_lowercase().contains("painterly"));
        assert!(!ch.to_lowercase().contains("rule of thirds"));
    }

    #[test]
    fn test_sanitize_minimax_tokens_converts_seedance_handles_and_dialogue() {
        let (out, _) = sanitize_minimax_tokens(
            "ACTING TASK: @Image1 enters with @Video1 and says {Привет, Анна}.",
            2,
            false,
            false,
        );
        assert!(out.contains("<Picture 1>"));
        assert!(!out.contains("@Video"));
        assert!(!out.contains("ACTING TASK:"));
        assert!(out.contains("<d>Привет, Анна</d>"));
    }

    #[test]
    fn test_strip_video_prompt_hazards_and_gaze_lock() {
        let out = strip_video_prompt_hazards(
            "Shot on ARRI Alexa with 35mm lens, f/2.0. HARD CUT 0.0s to woman walking.",
            5,
            true,
            true,
        );
        assert!(!out.contains("ARRI"));
        assert!(!out.contains("35mm"));
        assert!(!out.contains("HARD CUT"));
        assert!(out.contains("Engaged gaze, natural blink cadence."));
        assert!(out.contains("No subtitles, no on-screen text."));
    }

    #[test]
    fn test_apply_shot_fix_to_prompt_all_kinds() {
        let eyes = apply_shot_fix_to_prompt("Medium shot of Anna.", "dead_eyes");
        assert!(eyes.contains("Engaged gaze locked on the task"));

        let calm = apply_shot_fix_to_prompt("He angrily and dramatically slams the cup.", "overacting");
        assert!(!calm.to_lowercase().contains("angrily"));
        assert!(calm.contains("Restrained naturalistic performance"));

        let clean = apply_shot_fix_to_prompt("Street shot.", "unwanted_subtitles_music");
        assert!(clean.contains("No subtitles, no on-screen text"));
        assert!(clean.contains("non_diegetic_music: N/A"));
    }

    #[test]
    fn test_has_vocal_in_range_threshold_ignores_brief_intro_bleed() {
        let analysis = DirectorMusicAnalysis {
            duration_sec: 30.0,
            transcript: TranscriptResult {
                language: Some("ru".to_string()),
                segments: vec![TranscriptSegment {
                    start_sec: 9.4,
                    end_sec: 15.0,
                    text: "Ровный бег моей судьбы".to_string(),
                }],
                full_text: "Ровный бег моей судьбы".to_string(),
            },
            ..Default::default()
        };

        // 10s instrumental intro with only 0.6s vocal bleed at the very end -> NOT lipsync
        let (is_vocal_intro, _) = has_vocal_in_range(&analysis, 0.0, 10.0);
        assert!(!is_vocal_intro);

        // Real vocal slot (5.6s overlap) -> lipsync
        let (is_vocal_verse, lyric) = has_vocal_in_range(&analysis, 9.4, 15.0);
        assert!(is_vocal_verse);
        assert!(lyric.contains("Ровный бег моей судьбы"));
    }

    #[test]
    fn test_format_lookbook_en_rich_and_hazard_free() {
        let project = DirectorProject {
            id: "p_lb".to_string(),
            title: "Lookbook Test".to_string(),
            aspect_ratio: "16:9".to_string(),
            global_audio_path: None,
            audio_track_kind: None,
            audio_mode: crate::director::AudioMode::NativeSceneAudio,
            use_latent_upscale: false,
            global_loras: vec![],
            scenes: vec![],
            created_at: String::new(),
            updated_at: String::new(),
            assembled_video_path: None,
            project_mode: ProjectMode::MiniFilm,
            draft_mode: false,
            story_idea: String::new(),
            script_ru: String::new(),
            bible_assets: vec![],
            music_analysis: None,
            transition_sec: 0.4,
            visual_style: "cinematic realistic".to_string(),
            director_tone: "tension".to_string(),
            lookbook_lighting: "neon_rim".to_string(),
            lookbook_palette: "teal_orange".to_string(),
            lookbook_camera: "dynamic_clip".to_string(),
            resolution_tier: None,
            video_base_model: None,
            steps: None,
            upscale_mode: None,
            codec_opsd_mode: None,
            use_int8_vae: None,
            seed_locked: false,
            base_seed: None,
            timeline: None,
            clip_start_sec: None,
            clip_end_sec: None,
            bible_image_engine: None,
            keyframe_first_mode: false,
        };

        let lb = format_lookbook_en(&project);
        assert!(lb.contains("cinematic realistic"));
        assert!(lb.contains("tense suspenseful"));
        assert!(lb.contains("neon edge lighting"));
        assert!(lb.contains("cyan-teal shadows"));
        assert!(lb.contains("energetic music-video camera movement"));
        for banned in ["ARRI", "35mm", "f/1.4", "Kodak", "Cooke"] {
            assert!(!lb.contains(banned), "lookbook must not contain {banned}");
        }

        let lp = format_lookbook_lighting_palette_en(&project);
        assert!(lp.contains("neon edge lighting"));
        assert!(!lp.contains("camera movement"));
    }

    #[test]
    fn test_raw_shot_to_director_scene_preserves_shot_size_and_camera_move() {
        let raw = RawPlannedShot {
            title: "Проезд по мосту".to_string(),
            duration_sec: Some(5),
            prompt_en: "Wide tracking shot.".to_string(),
            prompt_ru: "Общий план с проводкой камеры.".to_string(),
            shot_size: Some("  Общий  ".to_string()),
            camera_move: Some("Проводка".to_string()),
            speaker_id: Some("char_1".to_string()),
            ..Default::default()
        };
        let scene = raw_shot_to_director_scene(
            raw,
            1,
            Some(1),
            Some("Сцена 1".to_string()),
            ContinuityMode::Shot,
            ShotType::Story,
            None,
            None,
            None,
            None,
        );
        assert_eq!(scene.shot_size.as_deref(), Some("Общий"));
        assert_eq!(scene.camera_move.as_deref(), Some("Проводка"));
        assert_eq!(scene.speaker_id.as_deref(), Some("char_1"));
    }

    #[test]
    fn test_raw_planned_shot_speaker_id_accepts_array_or_string() {
        let from_arr: RawPlannedShot =
            serde_json::from_str(r#"{"title":"T","speaker_id":["char_1","char_2"]}"#).unwrap();
        assert_eq!(from_arr.speaker_id.as_deref(), Some("char_1"));

        let from_str: RawPlannedShot =
            serde_json::from_str(r#"{"title":"T","speaker_id":"  char_2  "}"#).unwrap();
        assert_eq!(from_str.speaker_id.as_deref(), Some("char_2"));

        let from_null: RawPlannedShot =
            serde_json::from_str(r#"{"title":"T","speaker_id":null}"#).unwrap();
        assert_eq!(from_null.speaker_id, None);
    }

    #[test]
    fn test_normalize_shot_camera_for_lookbook_enforces_preset() {
        assert_eq!(
            normalize_shot_camera_for_lookbook(Some("Статика".into()), "handheld_live").as_deref(),
            Some("Ручная")
        );
        assert_eq!(
            normalize_shot_camera_for_lookbook(Some("Наезд".into()), "handheld_live").as_deref(),
            Some("Наезд")
        );
        assert_eq!(
            normalize_shot_camera_for_lookbook(Some("Проводка".into()), "static_composed").as_deref(),
            Some("Статика")
        );
        assert_eq!(
            normalize_shot_camera_for_lookbook(Some("Ручная".into()), "smooth_cinema").as_deref(),
            Some("Наезд")
        );
        assert_eq!(
            normalize_shot_camera_for_lookbook(Some("Статика".into()), "dynamic_clip").as_deref(),
            Some("Проводка")
        );
        assert_eq!(
            normalize_shot_camera_for_lookbook(Some("Статика".into()), "").as_deref(),
            Some("Статика")
        );
        assert!(lookbook_camera_rules_en("handheld_live").unwrap().contains("NEVER use \"Статика\""));
    }

    #[test]
    fn test_system_prompts_free_of_leaked_examples_and_word_count_notes() {
        assert!(!SYS_DIRECTOR_PASS3_CLIP_SHOTS.contains("wet neon stage"));
        assert!(!SYS_DIRECTOR_PASS3_CLIP_SHOTS.contains("влажной неоновой сцене"));
        assert!(!SYS_DIRECTOR_PASS1_SCRIPT_BIBLE.contains("(35-70 words)"));
        assert!(!SYS_DIRECTOR_PASS1_SCRIPT_BIBLE.contains("overhead product photo"));
    }

    #[test]
    fn test_strip_word_count_instructions_and_sanitizers() {
        let bible = sanitize_bible_image_prompt(
            "Anodized synth on a stand (35-70 words), soft studio light (25–45 слов).",
            BibleAssetKind::Prop,
        );
        assert!(!bible.contains("35-70 words"));
        assert!(!bible.contains("25–45 слов"));
        assert!(bible.contains("Anodized synth on a stand"));

        let video = strip_video_prompt_hazards_for_shot(
            "Medium shot of @char_1 walking (90-150 words).",
            5,
            true,
            false,
            Some("Средний"),
        );
        assert!(!video.contains("90-150 words"));
        assert!(video.contains("Engaged gaze, natural blink cadence."));
    }

    #[test]
    fn test_suppress_engaged_gaze_on_wide_and_silhouette_shots() {
        for (size, text) in [
            (Some("Общий"), "Shot of @char_1 walking across the bridge."),
            (Some("Средний"), "Backlit silhouette of @char_1 in a doorway."),
            (Some("Крупный"), "Subject standing in dim lighting facing away from behind."),
        ] {
            let out = strip_video_prompt_hazards_for_shot(text, 5, true, false, size);
            assert!(
                !out.contains("Engaged gaze"),
                "Engaged gaze must be suppressed for ({size:?}, {text}), got: {out}"
            );
        }
    }

    #[test]
    fn test_detail_shot_suppresses_gaze_and_lipsync() {
        let detail_prompt = strip_video_prompt_hazards_for_shot(
            "Tight detail shot of hands pressing synthesizer keys.",
            5,
            true,
            false,
            Some("Деталь"),
        );
        assert!(!detail_prompt.contains("Engaged gaze"));
        assert!(!detail_prompt.contains("blink cadence"));

        let implicit_hands = strip_video_prompt_hazards_for_shot(
            "Extreme close-up on fingers sliding across dark keyboard keys.",
            5,
            true,
            false,
            None,
        );
        assert!(!implicit_hands.contains("Engaged gaze"));

        assert!(should_suppress_lipsync_for_detail_shot(
            Some("Деталь"),
            "Close-up of hands playing keys.",
            None
        ));
        assert!(!should_suppress_lipsync_for_detail_shot(
            Some("Крупный"),
            "Close-up of singer face singing with clear mouth and lips.",
            None
        ));
    }

    #[test]
    fn test_sanitize_lipsync_articulation_prompt_and_story_untouched() {
        let cleaned = sanitize_lipsync_articulation_prompt(
            "Medium close-up of singer, jaw tense, pursed lips, motionless face.",
        );
        let lower = cleaned.to_ascii_lowercase();
        assert!(!lower.contains("jaw tense"));
        assert!(!lower.contains("pursed lips"));
        assert!(!lower.contains("motionless face"));
        assert!(lower.contains("relaxed jaw"));
        assert!(lower.contains("natural relaxed lips"));
        assert!(lower.contains("clear lip articulation"));
        // Idempotent
        assert_eq!(sanitize_lipsync_articulation_prompt(&cleaned), cleaned);

        let story = strip_video_prompt_hazards_for_shot(
            "Wide shot of @char_1 walking across the bridge.",
            5,
            true,
            false,
            Some("Общий"),
        );
        assert!(!story.to_ascii_lowercase().contains("while singing"));
    }

    #[test]
    fn test_merge_precast_assets_preserves_char_location_prop_and_dedups() {
        let mk = |kind, id: &str, handle: &str, name: &str, imgs: Vec<&str>| DirectorBibleAsset {
            id: id.to_string(),
            kind,
            name: name.to_string(),
            handle: handle.to_string(),
            description_ru: String::new(),
            description_en: String::new(),
            image_paths: imgs.into_iter().map(String::from).collect(),
            character_card_id: None,
            acting_notes_ru: String::new(),
            voice_prompt_en: String::new(),
        };
        let precast = vec![
            mk(BibleAssetKind::Character, "char_1", "@char_1", "Anna", vec!["a.png"]),
            mk(BibleAssetKind::Location, "loc_1", "@loc_1", "Alley", vec!["loc.png"]),
            mk(BibleAssetKind::Prop, "prop_1", "@prop_1", "Key", vec!["key.png"]),
        ];
        let mut gen_char = mk(BibleAssetKind::Character, "char_1", "@char_1", "Anna", vec![]);
        gen_char.acting_notes_ru = "calm".to_string();
        let gen_loc_dup = mk(BibleAssetKind::Location, "loc_99", "@loc_1", "Alley", vec![]);
        let gen_new_loc = mk(BibleAssetKind::Location, "loc_2", "@loc_2", "Roof", vec![]);
        let merged = merge_precast_and_generated_bible(&precast, &[gen_char, gen_loc_dup, gen_new_loc]);
        assert_eq!(merged.len(), 4);
        assert_eq!(merged[0].image_paths, vec!["a.png".to_string()]);
        assert_eq!(merged[0].acting_notes_ru, "calm");
        assert_eq!(merged[1].image_paths, vec!["loc.png".to_string()]);
        assert_eq!(merged[2].image_paths, vec!["key.png".to_string()]);
        assert_eq!(merged[3].handle, "@loc_2");
    }

    #[test]
    fn test_merge_precast_assets_rerun_drops_stale_ai_drafts_without_duplicating_pinned() {
        let pinned = DirectorBibleAsset {
            id: "loc_1".to_string(),
            kind: BibleAssetKind::Location,
            name: "Neon Bar".to_string(),
            handle: "@loc_1".to_string(),
            description_ru: "Неоновый бар".to_string(),
            description_en: "Neon bar".to_string(),
            image_paths: vec!["bar.png".to_string()],
            character_card_id: None,
            acting_notes_ru: String::new(),
            voice_prompt_en: String::new(),
        };
        let fresh_ai = DirectorBibleAsset {
            id: "loc_2".to_string(),
            kind: BibleAssetKind::Location,
            name: "Subway".to_string(),
            handle: "@loc_2".to_string(),
            description_ru: "Метро".to_string(),
            description_en: "Subway".to_string(),
            image_paths: vec![],
            character_card_id: None,
            acting_notes_ru: String::new(),
            voice_prompt_en: String::new(),
        };
        // On rerun only pinned assets are passed as `precast_assets`
        let merged = merge_precast_and_generated_bible(&[pinned.clone()], &[pinned, fresh_ai]);
        assert_eq!(merged.len(), 2);
        assert_eq!(merged[0].handle, "@loc_1");
        assert_eq!(merged[1].handle, "@loc_2");
    }

    #[test]
    fn test_format_precast_assets_block_uses_en_description_fallback() {
        let asset_en_only = DirectorBibleAsset {
            id: "loc_1".to_string(),
            kind: BibleAssetKind::Location,
            name: "Rainy Street".to_string(),
            handle: "@loc_1".to_string(),
            description_ru: String::new(),
            description_en: "Wet asphalt street with orange neon reflections".to_string(),
            image_paths: vec!["street.png".to_string()],
            character_card_id: None,
            acting_notes_ru: String::new(),
            voice_prompt_en: String::new(),
        };
        let ru_block = format_precast_assets_block(&[asset_en_only.clone()], "ru");
        assert!(ru_block.contains("PRE-CAST ASSETS (CHARACTERS, LOCATIONS, PROPS"));
        assert!(ru_block.contains("@loc_1"));
        assert!(ru_block.contains("Wet asphalt street with orange neon reflections"));
        let en_block = format_precast_assets_block(&[asset_en_only], "en");
        assert!(en_block.contains("Wet asphalt street with orange neon reflections"));
    }

    #[test]
    fn test_count_spoken_words_and_dialogue_duration_budget() {
        assert_eq!(count_spoken_words("<d>[Russian] Привет, мир! (шёпотом) [пауза]</d>"), 2);
        assert_eq!(count_spoken_words("(sighs) We have to go now."), 5);
        assert_eq!(check_and_expand_dialogue_duration(5, "Привет, как дела?"), (5, None));
        let twenty_words = (0..20).map(|i| format!("word{i}")).collect::<Vec<_>>().join(" ");
        assert_eq!(check_and_expand_dialogue_duration(5, &twenty_words), (8, None));
        let thirty_five_words = (0..35).map(|i| format!("word{i}")).collect::<Vec<_>>().join(" ");
        let (dur, warn) = check_and_expand_dialogue_duration(5, &thirty_five_words);
        assert_eq!(dur, 10);
        assert!(warn.is_some());
    }

    #[test]
    fn test_sanitize_silent_shot_ambience_replaces_chatter() {
        let p = "Quiet shot with coffee shop chatter and indistinct background voices.";
        let cleaned = sanitize_silent_shot_ambience(p);
        assert!(!cleaned.to_ascii_lowercase().contains("chatter"));
        assert!(!cleaned.to_ascii_lowercase().contains("background voices"));
        assert!(cleaned.contains("nonverbal room tone"));
    }

    #[test]
    fn test_strip_incidental_people_from_location_passport() {
        let en = "Weathered brick alley with warm sodium lamps. A woman in a red coat walks past a crowd. Wet asphalt reflects neon signs.";
        let cleaned_en = strip_incidental_people_from_location_passport(en);
        assert!(cleaned_en.contains("Weathered brick alley"));
        assert!(cleaned_en.contains("Wet asphalt reflects neon signs"));
        assert!(!cleaned_en.to_lowercase().contains("woman"));
        assert!(!cleaned_en.to_lowercase().contains("crowd"));

        let ru = "Кирпичный двор с тёплым светом фонаря. На заднем плане стоят случайные прохожие в тёмной одежде. Мокрый асфальт блестит.";
        let cleaned_ru = strip_incidental_people_from_location_passport(ru);
        assert!(cleaned_ru.contains("Кирпичный двор"));
        assert!(cleaned_ru.contains("Мокрый асфальт"));
        assert!(!cleaned_ru.to_lowercase().contains("прохож"));
    }

    #[test]
    fn test_director_llm_request_with_json_schema_disables_thinking() {
        let req = DirectorLlmChatRequest::with_json_schema(
            "sys",
            "usr".to_string(),
            0.2,
            400,
            "vlm_passport",
            vlm_passport_json_schema(),
        );
        assert_eq!(req.response_format.kind, "json_schema");
        assert!(req.response_format.json_schema.is_some());
        assert!(!req.chat_template_kwargs.enable_thinking);
    }

    #[test]
    fn test_quantize_music_cuts_no_drift_and_mid_phrase_penalty() {
        let mut analysis = crate::director::DirectorMusicAnalysis::default();
        analysis.duration_sec = 20.0;
        analysis.energy_step_sec = 1.0;
        analysis.energy_curve = vec![0.8; 20]; // favors 5.17s cuts
        // Vocal phrase crosses 5.17s — ends at 6.00s. Cut should avoid splitting mid-phrase.
        analysis.transcript.segments.push(crate::whisper::TranscriptSegment {
            start_sec: 4.0,
            end_sec: 6.0,
            text: "Hold the line tonight".to_string(),
        });
        analysis.transcript.segments.push(crate::whisper::TranscriptSegment {
            start_sec: 6.5,
            end_sec: 11.2,
            text: "Running through the neon rain".to_string(),
        });

        let slots = plan_music_video_time_slots(&analysis, 0.0, 20.0);
        assert!(slots.len() >= 2);

        // Zero cumulative drift and exact 24fps frame boundaries.
        let sum_dur: f64 = slots.iter().map(|s| s.target_duration_sec).sum();
        assert!((sum_dur - 20.0).abs() < 1e-6, "sum_dur={sum_dur} drifted");
        for (i, s) in slots.iter().enumerate() {
            let start_f = s.start_sec * DIRECTOR_OUTPUT_FPS;
            let end_f = s.end_sec * DIRECTOR_OUTPUT_FPS;
            assert!((start_f - start_f.round()).abs() < 1e-6);
            assert!((end_f - end_f.round()).abs() < 1e-6);
            if i > 0 {
                assert!((s.start_sec - slots[i - 1].end_sec).abs() < 1e-9);
            }
            assert!(s.snapped_duration_sec as f64 >= s.target_duration_sec - 0.18);
        }
        // First cut should move to phrase end (~6.0s) instead of slicing mid-phrase at 5.17s.
        assert!(
            (slots[0].end_sec - 6.0).abs() < 0.1,
            "expected cut near 6.0s, got {}",
            slots[0].end_sec
        );
    }

    #[test]
    fn test_plan_music_video_time_slots_merges_micro_tail_under_2s() {
        let mut analysis = crate::director::DirectorMusicAnalysis::default();
        analysis.duration_sec = 11.0;
        analysis.bpm = 120.0;
        let slots = plan_music_video_time_slots(&analysis, 0.0, 11.0);
        assert!(!slots.is_empty());
        for s in &slots {
            assert!(
                s.target_duration_sec >= 2.0,
                "slot {} too short: {}",
                s.slot_index,
                s.target_duration_sec
            );
        }
        let sum_dur: f64 = slots.iter().map(|s| s.target_duration_sec).sum();
        assert!((sum_dur - 11.0).abs() < 1e-6);
    }

    #[test]
    fn test_sanitize_bible_references_auto_populates_mentioned_props() {
        let bible = vec![
            DirectorBibleAsset {
                id: "char_1".into(),
                kind: BibleAssetKind::Character,
                name: "Аня".into(),
                handle: "@char_1".into(),
                description_ru: String::new(),
                description_en: String::new(),
                image_paths: vec!["c1.png".into()],
                character_card_id: None,
                acting_notes_ru: String::new(),
                voice_prompt_en: String::new(),
            },
            DirectorBibleAsset {
                id: "prop_key".into(),
                kind: BibleAssetKind::Prop,
                name: "Ключ".into(),
                handle: "@prop_1".into(),
                description_ru: String::new(),
                description_en: String::new(),
                image_paths: vec!["p1.png".into()],
                character_card_id: None,
                acting_notes_ru: String::new(),
                voice_prompt_en: String::new(),
            },
        ];
        let mut shots = vec![RawPlannedShot {
            prompt_en: "Close-up of @char_1 holding @prop_1 under warm light.".into(),
            character_ids: vec!["char_1".into()],
            prop_ids: vec![], // LLM forgot to populate prop_ids
            ..Default::default()
        }];
        let _ = sanitize_bible_references(&mut shots, &bible);
        assert_eq!(shots[0].prop_ids, vec!["prop_key"]);
    }

    #[test]
    fn test_sanitize_bible_image_prompt_with_style_anime_and_sitting_pose() {
        let raw = "Studio photograph portrait of a woman in style. Neutral relaxed standing pose and calm neutral expression, with feet firmly on the floor, photorealistic.";
        let out = sanitize_bible_image_prompt_with_style(
            raw,
            BibleAssetKind::Character,
            "2D anime illustration",
            "Девушка сидит на полу в комнате",
        );
        let low = out.to_lowercase();
        assert!(!low.contains("photograph"));
        assert!(!low.contains("photorealistic"));
        assert!(!low.contains("in style."));
        assert!(!low.contains("standing pose"));
        assert!(!low.contains("feet firmly"));
        assert!(low.contains("illustration"));
    }
}
