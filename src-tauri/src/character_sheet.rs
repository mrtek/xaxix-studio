use serde::{Deserialize, Serialize};
use serde_json::{json, Value};

use crate::workflows_image::{
    align_qwen21_dimension, build_flux2_clip_loader, build_moss_clip_loader, build_moss_slg_node,
    build_power_lora_loader, build_qwen21_clip_loader, build_qwen21_text_encode_node,
    build_snapref_moss_node, build_unet_loader, filter_klein9b_loras, filter_moss_loras,
    filter_qwen21_loras, is_moss_image_engine, is_qwen21_image_engine,
    resolve_qwen21_sampling_params, CommonGenParams, LoraSlot, FLUX2_KLEIN_CLIP, FLUX2_KLEIN_UNET,
    FLUX2_KLEIN_VAE, IDEOGRAM46_UNET, MOSS_CLIP_UNCENSORED, MOSS_PORNMASTER_UNET, QWEN21_CLIP_INT8,
    QWEN21_TURBO_8STEP_LORA, QWEN21_UNET, QWEN21_VAE, SNOFS_KLEIN_9B_LORA,
};

/// Preset layout geometries for character sheets
#[derive(Debug, Clone, Copy, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "snake_case")]
pub enum LayoutPreset {
    /// 4 views: front full-body, side profile full-body, back full-body, close-up face portrait
    Basic4,
    /// 5 views (2-tier compact grid): left column 2 portraits (front + 3/4), right row 3 bodies (front, side, back)
    Standard5,
    /// 6 head views: 3x2 grid (angles or expressions)
    Head6,
    /// 4 headless body/outfit views (1x4): front, 3/4, side, back cropped cleanly at neck/collarbones
    #[serde(rename = "outfit_4", alias = "outfit4")]
    Outfit4,
}

impl LayoutPreset {
    pub fn dimensions(&self) -> (u32, u32) {
        match self {
            Self::Basic4 => (1792, 768),
            Self::Standard5 => (1920, 768),
            Self::Head6 => (1536, 1024),
            Self::Outfit4 => (2322, 1152),
        }
    }

    pub fn display_name_ru(&self) -> &'static str {
        match self {
            Self::Basic4 => "4 ракурса (Базовый)",
            Self::Standard5 => "5 ракурсов (Стандарт)",
            Self::Head6 => "6 ракурсов головы (Сетка 3×2)",
            Self::Outfit4 => "Тело / Одежда: 4 ракурса от шеи вниз",
        }
    }
}

/// Clothing mode for the character sheet
#[derive(Debug, Clone, Copy, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "snake_case")]
pub enum ClothingMode {
    /// Consistent clothing and fabrics across all angles
    Clothed,
    /// Natural uncensored surface anatomy, proportions, HMNSFW
    NoClothing,
}

/// Artistic rendering style for the character sheet
#[derive(Debug, Clone, Copy, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "snake_case")]
pub enum StylePreset {
    AsReference,
    Photorealism,
    Anime,
    ThreeD,
}

/// Background color preset for character sheet panels
#[derive(Debug, Clone, Copy, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "snake_case")]
pub enum BackgroundPreset {
    White,
    #[serde(alias = "grey")]
    Gray,
}

fn default_background_preset() -> BackgroundPreset {
    BackgroundPreset::White
}

/// Input parameters for compiling a character sheet
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct CharacterSheetParams {
    pub layout: LayoutPreset,
    #[serde(default = "default_clothing_mode")]
    pub clothing_mode: ClothingMode,
    #[serde(default = "default_style_preset")]
    pub style: StylePreset,
    #[serde(default = "default_background_preset")]
    pub background: BackgroundPreset,
    pub prompt: String,
    #[serde(default)]
    pub char_ref: Option<String>,
    #[serde(default)]
    pub char_refs: Vec<String>,
    #[serde(default)]
    pub outfit_ref: Option<String>,
    #[serde(default)]
    pub outfit_ref_mode: Option<String>,
    #[serde(default)]
    pub available_loras: Vec<String>,
    #[serde(default)]
    pub expressions_mode: bool,
    #[serde(default)]
    pub gender: Option<String>,
    #[serde(default)]
    pub soften_body_faces: bool,
    #[serde(default)]
    pub vram_gb: Option<f32>,
    #[serde(default)]
    pub is_amd: bool,
    #[serde(default)]
    pub character_dna: Option<crate::prompt_agent::CharacterDna>,
}

impl Default for CharacterSheetParams {
    fn default() -> Self {
        Self {
            layout: LayoutPreset::Basic4,
            clothing_mode: ClothingMode::Clothed,
            style: StylePreset::AsReference,
            background: BackgroundPreset::White,
            prompt: String::new(),
            char_ref: None,
            char_refs: Vec::new(),
            outfit_ref: None,
            outfit_ref_mode: None,
            available_loras: Vec::new(),
            expressions_mode: false,
            gender: None,
            soften_body_faces: false,
            vram_gb: None,
            is_amd: false,
            character_dna: None,
        }
    }
}

/// Метаданные отдельного ракурса карты персонажа для сборки из `PreviewImage` (`"650".."659"`).
#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
pub struct ExpectedPanelMeta {
    pub node_id: String,
    pub role: String,
    pub group: String,
    pub label_ru: String,
    pub headless: bool,
    pub order: usize,
    pub width: u32,
    pub height: u32,
}

/// Полный результат сборки покадрового workflow карты персонажа.
#[derive(Debug, Clone)]
pub struct CharacterSheetWorkflowOutput {
    pub graph: Value,
    pub expected_panels: Vec<ExpectedPanelMeta>,
    pub body_face_blur_rects: Vec<(u32, u32, u32, u32)>,
    pub panel_node_labels: std::collections::HashMap<String, String>,
    pub effective_loras: Vec<LoraSlot>,
    pub sheet_width: u32,
    pub sheet_height: u32,
    pub vram_tier: String,
}

fn default_clothing_mode() -> ClothingMode {
    ClothingMode::Clothed
}

fn default_style_preset() -> StylePreset {
    StylePreset::AsReference
}

/// Information about a missing recommended LoRA so UI can offer 1-click download
#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
pub struct MissingLoraInfo {
    pub id: String,
    pub name: String,
    pub filename: String,
    pub download_url: String,
}

/// Compiled character sheet specification ready for workflow generation
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct CharacterSheetSpec {
    pub compiled_prompt: String,
    pub negative_prompt: String,
    pub width: u32,
    pub height: u32,
    pub loras: Vec<LoraSlot>,
    pub hires_fix: bool,
    pub missing_loras: Vec<MissingLoraInfo>,
}

// LoRA constants from registry
pub const LORA_4VIEW_NAME: &str = "Krea2_Character_Design_4-View_V1.safetensors";
pub const LORA_4VIEW_ID: &str = "character_design_4view";
pub const LORA_4VIEW_URL: &str = "https://civitai.red/api/download/models/3325168";

pub const LORA_SHEET_DESIGN_NAME: &str = "CharacterDesign-KREA2_v1.safetensors";
pub const LORA_SHEET_DESIGN_ID: &str = "character_design_sheet";
pub const LORA_SHEET_DESIGN_URL: &str = "https://civitai.red/api/download/models/3175060";

pub const LORA_SHEET_FULLBODY_NAME: &str = "FullBody-character-sheet_Krea2_LOREVER.safetensors";
pub const LORA_SHEET_FULLBODY_ID: &str = "character_sheet_helper";
pub const LORA_SHEET_FULLBODY_URL: &str = "https://civitai.red/api/download/models/3319758";

pub const LORA_OUTFIT_NAME: &str = "krea_outfittransfer.safetensors";
pub const LORA_OUTFIT_ID: &str = "krea2_outfit_transfer";
pub const LORA_OUTFIT_URL: &str = "https://civitai.red/api/download/models/3144203";
pub const LORA_GENERAL_PENIS_NAME: &str = "Klein9BGeneralPenis-v1-5BETA.safetensors";

// Qwen-Image-2.1 Character Sheet LoRA constants (from resources/loras_registry.example.json)
pub const QWEN21_LORA_CONSISTENCY: &str = "qwen-image-2.1-consistency.safetensors";
pub const QWEN21_LORA_OUTFIT_SWAP: &str = "qwen-image-2.1-outfit-swap.safetensors";
pub const QWEN21_LORA_PENIS: &str = "qwen2.1_penisV01_000004956.safetensors";
pub const QWEN21_LORA_FEMALE_NSFW: &str = "qwen2_1-femaledVaginus-nsfw-v1_3-fine_L22-31.safetensors";

pub const DEFAULT_CS_NEGATIVE_PROMPT: &str =
    "labels, text, watermark, borders, frames, split lines, dividing lines, grids, multiple characters, two-faced, janus face, fused heads, double face, extra face, asymmetric eyes, cross-eyed, cropped, distorted anatomy, bad hands, low quality, artifacts, blurry, room, interior, furniture, window, curtains, refrigerator, walls, props, short legs, stubby legs, dwarf proportions";

fn is_lora_available(filename_or_id: &str, available: &[String]) -> bool {
    let needle = filename_or_id.to_lowercase();
    available.iter().any(|item| {
        let l = item.to_lowercase();
        l == needle || l.ends_with(&format!("/{needle}")) || l.ends_with(&format!("\\{needle}"))
    })
}

/// Собирает уникальные непустые референсы персонажа (`char_ref` + `char_refs`, до 3 ракурсов).
pub fn collect_char_refs(params: &CharacterSheetParams) -> Vec<String> {
    let mut out: Vec<String> = Vec::new();
    if let Some(ref primary) = params.char_ref {
        let trimmed = primary.trim();
        if !trimmed.is_empty() {
            out.push(trimmed.to_string());
        }
    }
    for extra in &params.char_refs {
        let trimmed = extra.trim();
        if !trimmed.is_empty() && !out.iter().any(|existing| existing == trimmed) {
            out.push(trimmed.to_string());
            if out.len() >= 3 {
                break;
            }
        }
    }
    out
}

fn format_figure_list(count: usize) -> String {
    match count {
        0 => String::new(),
        1 => "Figure 1".to_string(),
        2 => "Figure 1 and Figure 2".to_string(),
        _ => (1..=count)
            .map(|i| format!("Figure {i}"))
            .collect::<Vec<_>>()
            .join(", "),
    }
}

fn format_image_ref_list(count: usize) -> String {
    match count {
        0 => String::new(),
        1 => "image 1".to_string(),
        2 => "image 1 and image 2".to_string(),
        _ => {
            let mut parts: Vec<String> = (1..count).map(|i| format!("image {i}")).collect();
            parts.push(format!("and image {count}"));
            parts.join(", ")
        }
    }
}

/// Single panel specification for frame-by-frame character sheet rendering
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct CharacterSheetPanelSpec {
    pub id: String,
    pub width: u32,
    pub height: u32,
    pub prompt: String,
    pub is_rear_view: bool,
    #[serde(default)]
    pub headless: bool,
}

pub const CS_STITCH_SPACING: u32 = 6;

pub fn resolve_cs_vram_tier(vram_gb: Option<f32>) -> &'static str {
    match vram_gb {
        Some(v) if v > 0.1 && v < 11.0 => "low_8_10gb",
        Some(v) if v >= 11.0 && v < 15.0 => "mid_12gb",
        _ => "high_16gb_plus",
    }
}

/// Возвращает компактные разрешения панелей `(portrait_w, portrait_h, body_w, body_h)`
/// с гарантированной кратностью ÷64 (FLUX.2 Klein 9B) и ÷32 (Qwen Image 2.1) для 4 профилей VRAM.
pub fn resolve_cs_panel_dims(
    layout: LayoutPreset,
    vram_gb: Option<f32>,
    is_draft: bool,
    is_qwen21: bool,
) -> (u32, u32, u32, u32) {
    let tier = resolve_cs_vram_tier(vram_gb);
    match layout {
        LayoutPreset::Standard5 => {
            if is_draft {
                (384, 384, 384, 768)
            } else if tier == "low_8_10gb" {
                (512, 512, 448, 1024)
            } else if tier == "mid_12gb" {
                if is_qwen21 {
                    (608, 608, 544, 1216)
                } else {
                    (576, 576, 512, 1152)
                }
            } else {
                (640, 640, 576, 1280)
            }
        }
        LayoutPreset::Basic4 => {
            if is_draft {
                if is_qwen21 {
                    (512, 832, 384, 832)
                } else {
                    (512, 896, 384, 896)
                }
            } else if tier == "low_8_10gb" {
                (640, 1024, 448, 1024)
            } else if tier == "mid_12gb" {
                (704, 1152, 512, 1152)
            } else if is_qwen21 {
                (736, 1216, 544, 1216)
            } else {
                (768, 1280, 576, 1280)
            }
        }
        LayoutPreset::Head6 => {
            if is_draft {
                (448, 512, 448, 512)
            } else if tier == "low_8_10gb" {
                (512, 640, 512, 640)
            } else if tier == "mid_12gb" {
                if is_qwen21 {
                    (672, 800, 672, 800)
                } else {
                    (640, 768, 640, 768)
                }
            } else {
                (768, 896, 768, 896)
            }
        }
        LayoutPreset::Outfit4 => {
            if is_draft {
                (384, 768, 384, 768)
            } else if tier == "low_8_10gb" {
                (448, 960, 448, 960)
            } else if tier == "mid_12gb" {
                if is_qwen21 {
                    (512, 1088, 512, 1088)
                } else {
                    (512, 1024, 512, 1024)
                }
            } else if is_qwen21 {
                (544, 1152, 544, 1152)
            } else {
                (576, 1152, 576, 1152)
            }
        }
    }
}

pub fn cs_panel_role_label_ru(role: &str) -> &'static str {
    cs_panel_role_label(role, "ru")
}

pub fn cs_panel_role_label(role: &str, lang: &str) -> &'static str {
    if crate::i18n::is_en(lang) {
        return match role {
            "face_front" => "Front face",
            "face_3q" => "3/4 face",
            "face_3q_left" => "3/4 face left",
            "face_3q_right" => "3/4 face right",
            "face_profile_left" => "Left profile",
            "face_profile_right" => "Right profile",
            "face_back" => "Back of head",
            "body_front" => "Full body front",
            "body_3q" => "Full body 3/4",
            "body_side" => "Full body side",
            "body_back" => "Full body back",
            "expr_neutral" => "Neutral expression",
            "expr_joy" => "Joy / smile",
            "expr_surprise" => "Surprise",
            "expr_angry" => "Anger",
            "expr_sad" => "Sadness",
            "expr_fear" => "Fear",
            _ => "Angle",
        };
    }
    match role {
        "face_front" => "Анфас (лицо)",
        "face_3q" => "Лицо 3/4",
        "face_3q_left" => "Лицо 3/4 слева",
        "face_3q_right" => "Лицо 3/4 справа",
        "face_profile_left" => "Профиль слева",
        "face_profile_right" => "Профиль справа",
        "face_back" => "Затылок",
        "body_front" => "Фигура анфас",
        "body_3q" => "Фигура 3/4",
        "body_side" => "Фигура профиль",
        "body_back" => "Фигура со спины",
        "expr_neutral" => "Нейтральная мимика",
        "expr_joy" => "Радость / улыбка",
        "expr_surprise" => "Удивление",
        "expr_angry" => "Злость / гнев",
        "expr_sad" => "Грусть",
        "expr_fear" => "Испуг / страх",
        _ => "Ракурс",
    }
}

pub fn cs_panel_group(role: &str) -> &'static str {
    if role.starts_with("expr_") {
        "expression"
    } else if role.starts_with("face_") {
        "face"
    } else {
        "body"
    }
}

/// Единый предикат отсечения генитальных, анатомических и NSFW LoRA для изоляции
/// на портретах (`face_*`, `expr_*`) и виде сзади (`body_back`) и в режиме `Clothed`.
pub fn is_anatomical_or_nsfw_cs_lora(name: &str) -> bool {
    let low = name.to_lowercase();
    [
        "snofs",
        "generalpenis",
        "pussydiffusion",
        "nipplediffusion",
        "anus_fem",
        "pawg",
        "penisv01",
        "femaledvaginus",
        "nsfw-posture",
        "thesealpacas",
        "transparent_clothes",
        "hmnsfw",
        "nud3",
    ]
    .iter()
    .any(|kw| low.contains(kw))
}

fn is_genital_only_cs_lora(name: &str) -> bool {
    let low = name.to_lowercase();
    [
        "generalpenis",
        "pussydiffusion",
        "nipplediffusion",
        "anus_fem",
        "pawg",
        "penisv01",
        "femaledvaginus",
        "nsfw-posture",
        "thesealpacas",
    ]
    .iter()
    .any(|kw| low.contains(kw))
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum PanelRefSource {
    UserChar(usize),
    UserOutfit,
    FaceFront,
    FaceProfileLeft,
    BodyFront,
    Body3Q,
    BodySide,
}

fn format_panel_ref_tag(is_qwen21: bool, idx_1based: usize) -> String {
    if is_qwen21 {
        format!("<image{idx_1based}>")
    } else {
        format!("image {idx_1based}")
    }
}

fn resolve_cs_gender(params: &CharacterSheetParams) -> Option<&'static str> {
    if let Some(ref g) = params.gender {
        let low = g.trim().to_lowercase();
        if low == "trans" || low == "futa" || low == "shemale" || low == "транс" {
            return Some("trans");
        }
        if low == "male" || low == "m" || low == "мужчина" {
            return Some("male");
        }
        if low == "female" || low == "f" || low == "женщина" {
            return Some("female");
        }
    }
    if let Some(ref dna) = params.character_dna {
        match dna.detected_gender.trim().to_lowercase().as_str() {
            "male" => return Some("male"),
            "female" => return Some("female"),
            "trans" => return Some("trans"),
            _ => {}
        }
    }
    let p = params.prompt.to_lowercase();
    let is_trans = [
        "транс", "фута", "шимейл", "transgender", "trans woman", "shemale", "futa", "ladyboy",
    ]
    .iter()
    .any(|kw| p.contains(kw));
    if is_trans {
        return Some("trans");
    }
    let is_male = ["мужчин", "парен", "пацан", "мужик", "борода", "щетина", "пенис", "член"]
        .iter()
        .any(|kw| p.contains(kw))
        || ["man", "male", "guy", "boy", "his", "him", "beard", "stubble", "penis"]
            .iter()
            .any(|w| p.split(|c: char| !c.is_ascii_alphanumeric()).any(|tok| tok == *w));
    if is_male {
        return Some("male");
    }
    let is_female = ["девушк", "женщин", "девочк", "грудь", "вульв", "киск"]
        .iter()
        .any(|kw| p.contains(kw))
        || ["woman", "female", "girl", "lady", "her", "she", "breasts", "vulva", "pussy"]
            .iter()
            .any(|w| p.split(|c: char| !c.is_ascii_alphanumeric()).any(|tok| tok == *w));
    if is_female {
        return Some("female");
    }
    None
}

fn wants_no_nipples(params: &CharacterSheetParams, common_neg: &str) -> bool {
    let neg_l = common_neg.to_lowercase();
    if neg_l.contains("nipple") || neg_l.contains("areola") {
        return true;
    }
    let p_l = params.prompt.to_lowercase();
    p_l.contains("no nipple")
        || p_l.contains("without nipple")
        || p_l.contains("без соск")
        || (p_l.contains("соск") && (p_l.contains("отсутств") || p_l.contains("нет") || p_l.contains("убра")))
}

fn build_style_and_clothing_clauses(
    params: &CharacterSheetParams,
    char_ref_count: usize,
    has_outfit_ref: bool,
    suppress_nipples: bool,
) -> (String, String, String) {
    let has_char_ref = char_ref_count > 0;
    let effective_has_outfit = params.clothing_mode == ClothingMode::Clothed && has_outfit_ref;
    let nipples_phrase = if suppress_nipples {
        "smooth featureless doll-like chest"
    } else {
        "exposed breasts with visible nipples"
    };
    let clothing = match params.clothing_mode {
        ClothingMode::Clothed => {
            if let Some(dna_wardrobe) = params
                .character_dna
                .as_ref()
                .map(|d| d.wardrobe_full.trim())
                .filter(|s| !s.is_empty())
            {
                if effective_has_outfit {
                    let outfit_img = char_ref_count + 1;
                    format!(
                        "wearing the exact outfit ({dna_wardrobe}) from image {outfit_img}"
                    )
                } else {
                    format!("wearing {dna_wardrobe}")
                }
            } else if effective_has_outfit {
                let outfit_img = char_ref_count + 1;
                format!(
                    "wearing the exact outfit, fabric textures, and colors from image {outfit_img}"
                )
            } else if has_char_ref {
                "wearing the same clothing styling, colors, and fabric textures as image 1"
                    .to_string()
            } else {
                "consistent casual studio clothing styling, colors, and fabric textures".to_string()
            }
        }
        ClothingMode::NoClothing => match resolve_cs_gender(params) {
            Some("male") => {
                if suppress_nipples {
                    "uncensored anatomically accurate nude male body, smooth featureless chest, visible male genitalia, completely relaxed soft downward-hanging flaccid penis and testicles, realistic skin texture, completely unclothed barefoot from head to toe, HMNSFW".to_string()
                } else {
                    "uncensored anatomically accurate nude male body, exposed bare chest, visible male genitalia, completely relaxed soft downward-hanging flaccid penis and testicles, realistic skin texture, completely unclothed barefoot from head to toe, HMNSFW".to_string()
                }
            }
            Some("female") => {
                format!("uncensored anatomically accurate nude female body, {nipples_phrase}, exposed bare vulva, realistic skin texture, completely unclothed barefoot from head to toe, HMNSFW")
            }
            Some("trans") => {
                format!("uncensored anatomically accurate nude trans woman body, feminine curvy body with {nipples_phrase}, visible male genitalia with completely relaxed soft downward-hanging flaccid penis and testicles between female thighs, no vulva, realistic skin texture, completely unclothed barefoot from head to toe, HMNSFW")
            }
            _ => {
                if suppress_nipples {
                    "uncensored anatomically accurate nude body with smooth featureless chest and natural exposed genitalia, realistic skin texture, completely unclothed barefoot from head to toe, HMNSFW".to_string()
                } else {
                    "uncensored anatomically accurate nude body with natural exposed genitalia, realistic skin texture, completely unclothed barefoot from head to toe, HMNSFW".to_string()
                }
            }
        },
    };

    let style = match params.style {
        StylePreset::AsReference => {
            if has_char_ref {
                "matching the exact visual style and realistic natural skin tone of image 1, clean neutral studio lighting"
            } else {
                "photorealistic studio portrait photography, natural skin tone"
            }
        }
        StylePreset::Photorealism => {
            "photorealistic candid studio photography, natural realistic skin tone, soft even studio lighting"
        }
        StylePreset::Anime => {
            "clean anime character art, crisp linework, cel-shading, faithful to original eye color, hair color, and facial hair density"
        }
        StylePreset::ThreeD => {
            "high-end 3D digital character render, subsurface scattering, clean studio lighting"
        }
    };

    let gender_key = resolve_cs_gender(params).unwrap_or("auto");
    let identity_suffix = if let Some(ref dna) = params.character_dna {
        let mut dna_parts: Vec<String> = Vec::new();
        for f in [
            &dna.physique_skin,
            &dna.face_front,
            &dna.hair_and_head,
            &dna.facial_hair,
            &dna.accessories_front,
        ] {
            let t = f.trim();
            if !t.is_empty() {
                dna_parts.push(t.trim_end_matches('.').to_string());
            }
        }
        let dna_desc = dna_parts.join(", ");
        if char_ref_count > 0 {
            let imgs = format_image_ref_list(char_ref_count);
            if dna_desc.is_empty() {
                format!("keeping exact facial structure, jawline, hair or scalp state, and build from {imgs}")
            } else {
                format!("{dna_desc}, keeping exact identity matching {imgs}")
            }
        } else {
            dna_desc
        }
    } else if char_ref_count > 0 {
        let imgs = format_image_ref_list(char_ref_count);
        match gender_key {
            "female" => format!("keeping exact female facial structure, eye color, iris shade, eyebrows, nose, lips, jawline, hair or scalp state, and feminine build exactly as shown in {imgs}"),
            "male" => format!("keeping exact male facial structure, eye color, iris shade, eyebrows, nose, lips, jawline, hair or scalp state, facial hair, and masculine build exactly as shown in {imgs}"),
            _ => format!("keeping exact facial structure, eye color, iris shade, eyebrows, nose, lips, jawline, hair or scalp state, and build exactly as shown in {imgs}"),
        }
    } else {
        match gender_key {
            "female" => "consistent female facial features, eye color, hair or scalp state, and feminine proportions".to_string(),
            "male" => "consistent male facial features, eye color, hair or scalp state, and masculine proportions".to_string(),
            _ => "consistent facial features, eye color, hair or scalp state, and proportions".to_string(),
        }
    };

    (clothing, style.to_string(), identity_suffix)
}

fn build_rear_identity_clause(params: &CharacterSheetParams) -> String {
    let mut parts: Vec<String> = Vec::new();
    if let Some(ref dna) = params.character_dna {
        let hair = dna.hair_and_head.trim();
        if !hair.is_empty() {
            parts.push(hair.trim_end_matches('.').to_string());
        } else if dna.is_bald {
            parts.push("completely bald smooth shaved scalp with bare hairless skin across crown, temples, sides, and back nape".to_string());
        }
        let skin = dna.physique_skin.trim();
        if !skin.is_empty() {
            parts.push(skin.trim_end_matches('.').to_string());
        }
        let acc_rear = dna.accessories_rear.trim();
        if !acc_rear.is_empty() {
            parts.push(acc_rear.trim_end_matches('.').to_string());
        }
    }
    if parts.is_empty() {
        "preserving the exact back-of-head crown silhouette, scalp or hair state without inventing extra hair".to_string()
    } else {
        parts.join(", ")
    }
}

/// Compiles individual per-angle prompts and optimal panel dimensions for frame-by-frame generation.
pub fn compile_character_sheet_panels(params: &CharacterSheetParams) -> Vec<CharacterSheetPanelSpec> {
    compile_character_sheet_panels_with_neg_and_engine(params, "", false)
}

pub fn compile_character_sheet_panels_with_neg(
    params: &CharacterSheetParams,
    common_neg: &str,
) -> Vec<CharacterSheetPanelSpec> {
    compile_character_sheet_panels_with_neg_and_engine(params, common_neg, false)
}

pub fn compile_character_sheet_panels_with_neg_and_engine(
    params: &CharacterSheetParams,
    common_neg: &str,
    is_qwen21: bool,
) -> Vec<CharacterSheetPanelSpec> {
    let char_refs = collect_char_refs(params);
    let char_ref_count = char_refs.len();
    let has_outfit_ref = params.clothing_mode == ClothingMode::Clothed
        && params.outfit_ref.as_ref().map(|s| !s.trim().is_empty()).unwrap_or(false);
    let suppress_nipples = wants_no_nipples(params, common_neg);
    let (clothing, style, identity) =
        build_style_and_clothing_clauses(params, char_ref_count, has_outfit_ref, suppress_nipples);
    let user_desc = params.prompt.trim();
    let gender_noun = match resolve_cs_gender(params).unwrap_or("auto") {
        "female" => "the woman",
        "male" => "the man",
        "trans" => "the transgender woman",
        _ => "the character",
    };
    let subject_clause = if user_desc.is_empty() {
        gender_noun.to_string()
    } else {
        format!("{gender_noun} ({user_desc})")
    };

    let rear_clothing = match params.clothing_mode {
        ClothingMode::Clothed => {
            if let Some(back_w) = params
                .character_dna
                .as_ref()
                .map(|d| d.wardrobe_back.trim())
                .filter(|s| !s.is_empty())
            {
                if has_outfit_ref {
                    let outfit_img = char_ref_count + 1;
                    format!("wearing the back view of {back_w} matching image {outfit_img}")
                } else {
                    format!("wearing the back view of {back_w}")
                }
            } else {
                clothing.clone()
            }
        }
        ClothingMode::NoClothing => {
            "uncensored anatomically accurate nude body viewed strictly from behind, natural smooth buttocks and lower back, no front genitalia visible from behind, realistic skin texture, completely unclothed barefoot from head to toe, HMNSFW".to_string()
        }
    };
    let head_clothing = match params.clothing_mode {
        ClothingMode::Clothed => {
            if let Some(top_w) = params
                .character_dna
                .as_ref()
                .map(|d| d.wardrobe_top.trim())
                .filter(|s| !s.is_empty())
            {
                let lower_kws = [
                    "pants", "jeans", "trousers", "shorts", "skirt", "shoes", "sneakers", "boots",
                    "heels", "footwear", "socks", "leggings", "joggers", "waist", "legs",
                    "full-body", "full body", "ankle", "barefoot",
                ];
                let cleaned_top: Vec<&str> = top_w
                    .split(',')
                    .map(str::trim)
                    .filter(|seg| {
                        let sl = seg.to_lowercase();
                        !sl.is_empty() && !lower_kws.iter().any(|kw| sl.contains(kw))
                    })
                    .collect();
                if cleaned_top.is_empty() {
                    "wearing only the matching upper collar and shoulder neckline".to_string()
                } else {
                    format!("wearing {}", cleaned_top.join(", "))
                }
            } else {
                "wearing only the matching upper collar and shoulder neckline".to_string()
            }
        }
        ClothingMode::NoClothing => {
            "completely naked bare shoulders, bare collarbones and bare upper chest, bare skin, unclothed, HMNSFW".to_string()
        }
    };

    // Head-only identity clause (excludes physique_skin / full-body build so portrait never drifts to legs/full body)
    let head_identity = if let Some(ref dna) = params.character_dna {
        let mut head_parts: Vec<String> = Vec::new();
        for f in [
            &dna.face_front,
            &dna.hair_and_head,
            &dna.facial_hair,
            &dna.accessories_front,
        ] {
            let t = f.trim();
            if !t.is_empty() {
                head_parts.push(t.trim_end_matches('.').to_string());
            }
        }
        let desc = head_parts.join(", ");
        if char_ref_count > 0 {
            let imgs = format_image_ref_list(char_ref_count);
            if desc.is_empty() {
                format!("keeping exact facial structure, jawline, and hair or scalp state from {imgs}")
            } else {
                format!("{desc}, keeping exact facial identity matching {imgs}")
            }
        } else {
            desc
        }
    } else {
        identity.clone()
    };

    let rear_identity = build_rear_identity_clause(params);
    let (_, _, is_draft_unused) = (0u32, 0u32, false);
    let _ = is_draft_unused;
    let (pw, ph, bw, bh) = resolve_cs_panel_dims(params.layout, params.vram_gb, false, is_qwen21);

    let make_panel = |id: &str, w: u32, h: u32, view_lead: &str, is_rear: bool, headless: bool| {
        let is_head_closeup = id.starts_with("face_") || id.starts_with("expr_");
        let panel_clothing = if is_head_closeup {
            &head_clothing
        } else if is_rear {
            &rear_clothing
        } else {
            &clothing
        };
        let panel_style = if is_rear && params.style == StylePreset::Anime {
            "clean anime character art, crisp linework, cel-shading, faithful to original hair color and scalp silhouette"
        } else {
            style.as_str()
        };
        let bg_clause = match params.background {
            BackgroundPreset::White => {
                "seamless solid flat pure white studio backdrop only, completely empty background, no room, no furniture, no windows, no curtains, no walls, no props"
            }
            BackgroundPreset::Gray => {
                "seamless solid flat neutral mid-light studio gray backdrop (#D4D4D4) only, completely empty background, no room, no furniture, no windows, no curtains, no walls, no props"
            }
        };
        let proportions_clause = if !is_head_closeup && !headless {
            "natural adult human proportions, realistic leg length, full-length standing figure from head to toe with margin above head and below feet, "
        } else {
            ""
        };
        let panel_tail = format!(
            "{panel_clothing}, {proportions_clause}{panel_style}, {bg_clause}, soft even studio lighting, single subject only, centered framing."
        );
        let prompt = if headless {
            let physique = params
                .character_dna
                .as_ref()
                .map(|d| d.physique_skin.trim())
                .filter(|s| !s.is_empty())
                .unwrap_or("consistent adult human body proportions and skin tone");
            format!("{view_lead} of {subject_clause}, {physique}, {panel_tail}")
        } else if is_rear {
            format!("{view_lead} of {subject_clause}, {rear_identity}, {panel_tail}")
        } else if is_head_closeup {
            format!("{view_lead} of {subject_clause}, {head_identity}, {panel_tail}")
        } else {
            format!("{view_lead} of {subject_clause}, {identity}, {panel_tail}")
        };
        CharacterSheetPanelSpec {
            id: id.to_string(),
            width: w,
            height: h,
            prompt,
            is_rear_view: is_rear,
            headless,
        }
    };

    let foot_word = if params.clothing_mode == ClothingMode::NoClothing {
        "bare feet"
    } else {
        "shoes"
    };

    match params.layout {
        LayoutPreset::Basic4 => vec![
            make_panel(
                "body_front",
                bw,
                bh,
                &format!("Full-body studio photograph standing straight in a neutral relaxed pose, front view facing directly toward the camera, complete figure from top of head to {foot_word}"),
                false,
                false,
            ),
            make_panel(
                "body_side",
                bw,
                bh,
                &format!("STRICT 90-DEGREE FULL-BODY SIDE PROFILE VIEW ONLY, studio photograph standing straight turned completely sideways toward the left edge of the frame, head, chest, hips, knees, and {foot_word} all pointing strictly left perpendicular to the camera, showing ONLY ONE side of the face, ONE shoulder, ONE side of the torso, and ONE arm in narrow sideways silhouette from head to {foot_word}, torso NEVER facing the camera"),
                false,
                false,
            ),
            make_panel(
                "body_back",
                bw,
                bh,
                "STRICT 180-DEGREE REAR BACK VIEW ONLY, full-body studio photograph viewed directly from behind, head and torso facing completely away from the camera, showing only the back of the head and neck contour, back of shoulders/torso, back of legs, and heels, zero face visible",
                true,
                false,
            ),
            make_panel(
                "face_front",
                pw,
                ph,
                "Tight head-and-shoulders close-up studio portrait cropped at chest/collarbone level, face centered, facing directly forward at eye level, neutral calm expression, sharp detailed eyes, no waist, no pants, no legs, no shoes, no full body",
                false,
                false,
            ),
        ],
        LayoutPreset::Standard5 => vec![
            make_panel(
                "face_front",
                pw,
                ph,
                "Tight head-and-shoulders close-up studio portrait cropped at chest/collarbone level, face centered, facing directly forward at eye level, neutral calm expression, sharp detailed eyes, no waist, no pants, no legs, no shoes, no full body",
                false,
                false,
            ),
            make_panel(
                "face_3q",
                pw,
                ph,
                "Close-up head and shoulders studio portrait in three-quarter view turned forty-five degrees toward the left, natural gaze, sharp facial features",
                false,
                false,
            ),
            make_panel(
                "body_front",
                bw,
                bh,
                &format!("Full-body studio photograph standing straight in a neutral relaxed pose, front view facing directly toward the camera, complete figure from head to {foot_word}"),
                false,
                false,
            ),
            make_panel(
                "body_side",
                bw,
                bh,
                &format!("STRICT 90-DEGREE FULL-BODY SIDE PROFILE VIEW ONLY, studio photograph standing straight turned completely sideways toward the left edge of the frame, head, chest, hips, knees, and {foot_word} all pointing strictly left perpendicular to the camera, showing ONLY ONE side of the face, ONE shoulder, ONE side of the torso, and ONE arm in narrow sideways silhouette from head to {foot_word}, torso NEVER facing the camera"),
                false,
                false,
            ),
            make_panel(
                "body_back",
                bw,
                bh,
                "STRICT 180-DEGREE REAR BACK VIEW ONLY, full-body studio photograph viewed directly from behind, head and torso facing completely away from the camera, showing only the back of the head and neck contour, back of torso, and heels, zero face visible",
                true,
                false,
            ),
        ],
        LayoutPreset::Head6 => {
            if params.expressions_mode {
                vec![
                    make_panel("expr_neutral", pw, ph, "Close-up head and shoulders front-facing studio portrait showing a calm neutral resting expression, relaxed lips and eyes", false, false),
                    make_panel("expr_joy", pw, ph, "Close-up head and shoulders front-facing studio portrait showing a beaming joyful wide open-mouth smile showing teeth, laughing crinkled eyes, raised cheeks", false, false),
                    make_panel("expr_surprise", pw, ph, "Close-up head and shoulders front-facing studio portrait showing a strongly shocked surprised expression, eyebrows raised high, wide open astonished eyes, open O-shaped mouth and dropped jaw", false, false),
                    make_panel("expr_angry", pw, ph, "Close-up head and shoulders front-facing studio portrait showing an intense fierce angry glare, eyebrows sharply furrowed downward, narrowed eyes, clenched jaw and scowling mouth", false, false),
                    make_panel("expr_sad", pw, ph, "Close-up head and shoulders front-facing studio portrait showing a deeply sad sorrowful expression, inner eyebrows tilted upward in grief, glistening downcast eyes, drooping mouth corners and lower lip", false, false),
                    make_panel("expr_fear", pw, ph, "Close-up head and shoulders front-facing studio portrait showing a visibly terrified frightened startled expression, wide panic-stricken eyes showing sclera, raised tense eyebrows, parted tense mouth pulling back", false, false),
                ]
            } else {
                vec![
                    make_panel("face_front", pw, ph, "Close-up head and shoulders studio portrait facing directly forward, calm neutral expression, sharp eyes", false, false),
                    make_panel("face_profile_left", pw, ph, "Close-up head and shoulders strict side profile portrait facing toward the right edge of the frame, clean nose and jawline profile", false, false),
                    make_panel("face_3q_right", pw, ph, "STRICT 45-DEGREE THREE-QUARTER HEAD AND SHOULDERS PORTRAIT turned clearly 45 degrees toward the right edge of the frame — NOT front-facing, nose bridge, chin, and gaze angled 45 degrees right with far cheek foreshortened and only left ear visible", false, false),
                    make_panel("face_profile_right", pw, ph, "Close-up head and shoulders strict side profile portrait facing toward the left edge of the frame, clean nose and jawline profile", false, false),
                    make_panel("face_3q_left", pw, ph, "STRICT 45-DEGREE THREE-QUARTER HEAD AND SHOULDERS PORTRAIT turned clearly 45 degrees toward the left edge of the frame — NOT front-facing, nose bridge, chin, and gaze angled 45 degrees left with far cheek foreshortened and only right ear visible", false, false),
                    make_panel("face_back", pw, ph, "STRICT CLOSE-UP REAR BACK OF HEAD AND SHOULDERS PORTRAIT VIEW ONLY, framed from mid-shoulders up, NO torso, NO waist, NO buttocks, NO legs, showing only the back of the head, ears, neck, and upper shoulders viewed directly from behind, facing completely away from camera, zero face visible", true, false),
                ]
            }
        }
        LayoutPreset::Outfit4 => vec![
            make_panel(
                "body_front",
                bw,
                bh,
                &format!("HEADLESS OUTFIT AND FULL-BODY REFERENCE cropped cleanly right at the base of the neck and collarbones, head strictly above top frame edge and out of frame, front view facing directly toward the camera, showing full shoulders, arms, hands, torso, legs, and {foot_word}"),
                false,
                true,
            ),
            make_panel(
                "body_3q",
                bw,
                bh,
                &format!("HEADLESS OUTFIT AND FULL-BODY REFERENCE cropped cleanly right at the base of the neck and collarbones, head strictly above top frame edge and out of frame, STRICT 45-DEGREE THREE-QUARTER POSE ONLY with entire torso, shoulders, hips and feet rotated 45 degrees to the left side — NOT front-facing torso, showing full torso, arms, hands, hips, legs, and {foot_word}"),
                false,
                true,
            ),
            make_panel(
                "body_side",
                bw,
                bh,
                &format!("HEADLESS OUTFIT AND FULL-BODY REFERENCE cropped cleanly right at the base of the neck and collarbones, head strictly above top frame edge and out of frame, strict 90-degree left-facing side profile silhouette from collarbones to {foot_word}"),
                false,
                true,
            ),
            make_panel(
                "body_back",
                bw,
                bh,
                &format!("HEADLESS OUTFIT AND FULL-BODY REAR REFERENCE cropped cleanly right at the base of the neck and upper shoulders, head strictly above top frame edge and out of frame, strict 180-degree rear back view from shoulders down to {foot_word}"),
                true,
                true,
            ),
        ],
    }
}

/// Filters out multi-panel sheet LoRAs and face-aging realism sliders that break character sheet likeness.
pub fn filter_single_panel_loras(loras: &[LoraSlot]) -> Vec<LoraSlot> {
    loras
        .iter()
        .filter(|l| {
            let low = l.name.to_lowercase();
            !low.contains("4-view")
                && !low.contains("4view")
                && !low.contains("characterdesign-krea2")
                && !low.contains("fullbody-character-sheet")
                && !low.contains("realismslider")
        })
        .cloned()
        .collect()
}

/// Выбор типизированных визуальных источников для конкретной панели с учётом VRAM-бюджета.
fn select_panel_ref_sources(
    panel_id: &str,
    layout: LayoutPreset,
    clothed: bool,
    char_ref_count: usize,
    has_outfit_ref: bool,
    has_face_front: bool,
    has_face_profile_left: bool,
    has_body_front: bool,
    has_body_3q: bool,
    has_body_side: bool,
    vram_tier: &str,
    max_refs_per_panel: usize,
) -> Vec<PanelRefSource> {
    let cap = max_refs_per_panel.max(2);
    let mut out: Vec<PanelRefSource> = Vec::new();
    let push_uniq = |vec: &mut Vec<PanelRefSource>, item: PanelRefSource| {
        if vec.len() < cap && !vec.contains(&item) {
            vec.push(item);
        }
    };

    let use_outfit = clothed && has_outfit_ref;

    match panel_id {
        "face_front" | "expr_neutral" => {
            let include_outfit = use_outfit && layout != LayoutPreset::Basic4;
            let max_chars = if include_outfit { cap.saturating_sub(1) } else { cap };
            for j in 0..char_ref_count.min(max_chars) {
                push_uniq(&mut out, PanelRefSource::UserChar(j));
            }
            if include_outfit {
                push_uniq(&mut out, PanelRefSource::UserOutfit);
            }
        }
        "face_3q" | "face_3q_left" | "face_3q_right" => {
            if char_ref_count > 0 {
                push_uniq(&mut out, PanelRefSource::UserChar(0));
            }
            if has_face_front {
                push_uniq(&mut out, PanelRefSource::FaceFront);
            }
            if char_ref_count > 1 && out.len() < cap {
                push_uniq(&mut out, PanelRefSource::UserChar(1));
            }
            if use_outfit && out.len() < cap {
                push_uniq(&mut out, PanelRefSource::UserOutfit);
            }
        }
        "face_profile_left" => {
            if char_ref_count > 0 {
                push_uniq(&mut out, PanelRefSource::UserChar(0));
            }
            if has_face_front {
                push_uniq(&mut out, PanelRefSource::FaceFront);
            }
            if char_ref_count > 2 && out.len() < cap {
                push_uniq(&mut out, PanelRefSource::UserChar(2));
            } else if char_ref_count > 1 && out.len() < cap {
                push_uniq(&mut out, PanelRefSource::UserChar(1));
            }
        }
        "face_profile_right" => {
            if has_face_front {
                push_uniq(&mut out, PanelRefSource::FaceFront);
            }
            if has_face_profile_left {
                push_uniq(&mut out, PanelRefSource::FaceProfileLeft);
            }
            if char_ref_count > 0 && out.len() < cap {
                push_uniq(&mut out, PanelRefSource::UserChar(0));
            }
        }
        // Задняя сторона головы: НИКАКОГО фронтального анфаса без профиля! Приоритет `face_profile_left` + `face_front`
        "face_back" => {
            if has_face_profile_left {
                push_uniq(&mut out, PanelRefSource::FaceProfileLeft);
            }
            if has_face_front {
                push_uniq(&mut out, PanelRefSource::FaceFront);
            }
            if out.is_empty() && char_ref_count > 0 {
                push_uniq(&mut out, PanelRefSource::UserChar(0));
            }
        }
        id if id.starts_with("expr_") => {
            if char_ref_count > 0 {
                push_uniq(&mut out, PanelRefSource::UserChar(0));
            }
            if use_outfit {
                push_uniq(&mut out, PanelRefSource::UserOutfit);
            }
            if has_face_front {
                push_uniq(&mut out, PanelRefSource::FaceFront);
            }
        }
        "body_front" => {
            if layout == LayoutPreset::Outfit4 {
                if use_outfit {
                    push_uniq(&mut out, PanelRefSource::UserOutfit);
                }
                if char_ref_count > 0 {
                    push_uniq(&mut out, PanelRefSource::UserChar(0));
                }
                if !use_outfit && char_ref_count > 1 && out.len() < cap {
                    push_uniq(&mut out, PanelRefSource::UserChar(1));
                }
            } else {
                if char_ref_count > 0 {
                    push_uniq(&mut out, PanelRefSource::UserChar(0));
                }
                if use_outfit {
                    push_uniq(&mut out, PanelRefSource::UserOutfit);
                }
                if has_face_front {
                    push_uniq(&mut out, PanelRefSource::FaceFront);
                }
                if !use_outfit && char_ref_count > 1 && out.len() < cap {
                    push_uniq(&mut out, PanelRefSource::UserChar(1));
                }
            }
        }
        "body_3q" => {
            if has_body_front {
                push_uniq(&mut out, PanelRefSource::BodyFront);
            }
            if use_outfit {
                push_uniq(&mut out, PanelRefSource::UserOutfit);
            }
            if char_ref_count > 0 && out.len() < cap {
                push_uniq(&mut out, PanelRefSource::UserChar(0));
            }
        }
        "body_side" => {
            if layout == LayoutPreset::Outfit4 {
                if has_body_front {
                    push_uniq(&mut out, PanelRefSource::BodyFront);
                }
                if has_body_3q {
                    push_uniq(&mut out, PanelRefSource::Body3Q);
                }
                if use_outfit && out.len() < cap {
                    push_uniq(&mut out, PanelRefSource::UserOutfit);
                }
            } else {
                if has_body_front {
                    push_uniq(&mut out, PanelRefSource::BodyFront);
                }
                if has_face_front {
                    push_uniq(&mut out, PanelRefSource::FaceFront);
                }
                if char_ref_count > 2 && out.len() < cap {
                    push_uniq(&mut out, PanelRefSource::UserChar(2));
                } else if use_outfit && out.len() < cap {
                    push_uniq(&mut out, PanelRefSource::UserOutfit);
                }
            }
        }
        // ГЛАВНОЕ ИСПРАВЛЕНИЕ КОНСИСТЕНТНОСТИ `body_back`:
        // Вход: `[BodyFront, BodySide]` (+ UserOutfit 3-м слотом на >=11 ГБ в Clothed). `FaceFront` ИСКЛЮЧЁН!
        "body_back" => {
            if has_body_front {
                push_uniq(&mut out, PanelRefSource::BodyFront);
            }
            if has_body_side {
                push_uniq(&mut out, PanelRefSource::BodySide);
            }
            if use_outfit && vram_tier != "low_8_10gb" && out.len() < cap {
                push_uniq(&mut out, PanelRefSource::UserOutfit);
            }
            if out.is_empty() && char_ref_count > 0 {
                push_uniq(&mut out, PanelRefSource::UserChar(0));
            }
        }
        _ => {
            for j in 0..char_ref_count.min(cap) {
                push_uniq(&mut out, PanelRefSource::UserChar(j));
            }
        }
    }
    out
}

/// Переписывает абстрактные ссылки `image 1..N` из `panel.prompt` под реальные индексы слотов
/// конкретной панели (для Klein `image K`, для Qwen `<imageK>`) и добавляет точные инструкции цепочки.
fn build_cs_panel_effective_prompt(
    panel: &CharacterSheetPanelSpec,
    sources: &[PanelRefSource],
    params: &CharacterSheetParams,
    orig_char_count: usize,
    is_qwen21: bool,
) -> String {
    let char_slot_indices: Vec<usize> = sources
        .iter()
        .enumerate()
        .filter_map(|(idx, s)| match s {
            PanelRefSource::UserChar(_) => Some(idx + 1),
            _ => None,
        })
        .collect();
    let outfit_slot_idx = sources
        .iter()
        .position(|s| *s == PanelRefSource::UserOutfit)
        .map(|i| i + 1);
    let face_front_slot_idx = sources
        .iter()
        .position(|s| *s == PanelRefSource::FaceFront)
        .map(|i| i + 1);
    let face_prof_slot_idx = sources
        .iter()
        .position(|s| *s == PanelRefSource::FaceProfileLeft)
        .map(|i| i + 1);
    let body_front_slot_idx = sources
        .iter()
        .position(|s| *s == PanelRefSource::BodyFront)
        .map(|i| i + 1);
    let body_3q_slot_idx = sources
        .iter()
        .position(|s| *s == PanelRefSource::Body3Q)
        .map(|i| i + 1);
    let body_side_slot_idx = sources
        .iter()
        .position(|s| *s == PanelRefSource::BodySide)
        .map(|i| i + 1);

    let mut s = panel.prompt.clone();
    if is_qwen21 {
        s = s.replace(", HMNSFW", "").replace("HMNSFW", "");
    }

    let char_tags = if char_slot_indices.is_empty() {
        format_panel_ref_tag(is_qwen21, 1)
    } else if char_slot_indices.len() == 1 {
        format_panel_ref_tag(is_qwen21, char_slot_indices[0])
    } else if char_slot_indices.len() == 2 {
        format!(
            "{} and {}",
            format_panel_ref_tag(is_qwen21, char_slot_indices[0]),
            format_panel_ref_tag(is_qwen21, char_slot_indices[1])
        )
    } else {
        let last = *char_slot_indices.last().unwrap();
        let prefix: Vec<String> = char_slot_indices[..char_slot_indices.len() - 1]
            .iter()
            .map(|&idx| format_panel_ref_tag(is_qwen21, idx))
            .collect();
        format!("{}, and {}", prefix.join(", "), format_panel_ref_tag(is_qwen21, last))
    };

    s = s.replace("image 1, image 2, and image 3", &char_tags);
    s = s.replace("image 1 and image 2", &char_tags);

    if let Some(o_idx) = outfit_slot_idx {
        let orig_outfit = orig_char_count + 1;
        s = s.replace(
            &format!("image {orig_outfit}"),
            &format_panel_ref_tag(is_qwen21, o_idx),
        );
    }
    if char_slot_indices.is_empty() && sources.is_empty() {
        s = s
            .replace(" exactly as shown in image 1", "")
            .replace(" matching image 1", "")
            .replace(" as image 1", "")
            .replace(" of image 1", "")
            .replace(" from image 1", "");
    } else if let Some(&first_char_idx) = char_slot_indices.first() {
        s = s.replace("image 1", &format_panel_ref_tag(is_qwen21, first_char_idx));
    } else if let Some(fallback_idx) = face_front_slot_idx.or(body_front_slot_idx) {
        s = s.replace("image 1", &format_panel_ref_tag(is_qwen21, fallback_idx));
    }

    let hair_anchor = params
        .character_dna
        .as_ref()
        .map(|d| {
            let h = d.hair_and_head.trim();
            if h.is_empty() && d.is_bald {
                "completely bald smooth shaved scalp with bare hairless skin across crown, temples, sides, and back nape".to_string()
            } else {
                h.to_string()
            }
        })
        .filter(|h| !h.is_empty())
        .unwrap_or_else(|| "the exact back-of-head crown silhouette and hair/scalp state".to_string());

    if panel.id == "face_back" {
        if let Some(fpl_idx) = face_prof_slot_idx {
            let fpl_tag = format_panel_ref_tag(is_qwen21, fpl_idx);
            let ff_clause = face_front_slot_idx
                .map(|i| {
                    format!(
                        " and skin/collar tone from {}",
                        format_panel_ref_tag(is_qwen21, i)
                    )
                })
                .unwrap_or_default();
            s.push_str(&format!(
                " Match the exact back-of-head contour, ears, neck, and {hair_anchor} from {fpl_tag}{ff_clause}. Head facing completely away, zero face visible."
            ));
        } else if let Some(ff_idx) = face_front_slot_idx {
            let ff_tag = format_panel_ref_tag(is_qwen21, ff_idx);
            s.push_str(&format!(
                " Match the exact neck, ears, art style, and {hair_anchor} matching {ff_tag}. Head facing completely away, zero face visible."
            ));
        }
    } else if panel.id == "body_back" {
        let bf_tag = body_front_slot_idx.map(|i| format_panel_ref_tag(is_qwen21, i));
        let bs_tag = body_side_slot_idx.map(|i| format_panel_ref_tag(is_qwen21, i));
        match (bf_tag, bs_tag) {
            (Some(bf), Some(bs)) => {
                if params.clothing_mode == ClothingMode::NoClothing {
                    s.push_str(&format!(
                        " Preserve the exact back-of-head contour and {hair_anchor} from {bs}, and the exact body build, height, skin tone, and rear anatomy matching {bf} and {bs}. Head and torso facing completely away from the camera, zero face visible."
                    ));
                } else {
                    s.push_str(&format!(
                        " Preserve the exact back-of-head contour and {hair_anchor} from {bs}, and the exact clothing back view, full-length pants/skirt, shoes, sleeve length, and build matching {bf} and {bs}. Head and torso facing completely away from the camera, zero face visible."
                    ));
                }
            }
            (Some(bf), None) => {
                if params.clothing_mode == ClothingMode::NoClothing {
                    s.push_str(&format!(
                        " Match the exact body build, skin tone, proportions, and {hair_anchor} from {bf}. Head and torso facing completely away, zero face visible."
                    ));
                } else {
                    s.push_str(&format!(
                        " Match the exact clothing, full-length pants, shoes, sleeve length, and {hair_anchor} from {bf}. Head and torso facing completely away, zero face visible."
                    ));
                }
            }
            _ => {}
        }
    } else {
        if let Some(ff_idx) = face_front_slot_idx {
            let ff_tag = format_panel_ref_tag(is_qwen21, ff_idx);
            let is_non_neutral_expr = panel.id.starts_with("expr_") && panel.id != "expr_neutral";
            if is_non_neutral_expr {
                s.push_str(&format!(
                    " Keep the exact same person, hairstyle or bald head, eye color, and collar of {ff_tag}, while DRAMATICALLY changing only the facial expression as described above."
                ));
            } else if panel.id == "face_profile_right" {
                let fpl_note = face_prof_slot_idx
                    .map(|p| {
                        format!(
                            " and symmetrical nose bridge, jawline, ears, and nape silhouette matching {}",
                            format_panel_ref_tag(is_qwen21, p)
                        )
                    })
                    .unwrap_or_default();
                s.push_str(&format!(
                    " Match the exact eye color, iris shade, hair/scalp state, facial hair, and art style of {ff_tag}{fpl_note}."
                ));
            } else if matches!(panel.id.as_str(), "face_3q_right" | "face_3q_left" | "face_3q") {
                let turn_clause = if panel.id == "face_3q_right" {
                    "45 degrees toward the RIGHT edge of the frame (chin, nose bridge, and gaze turned 45 degrees right)"
                } else {
                    "45 degrees toward the LEFT edge of the frame (chin, nose bridge, and gaze turned 45 degrees left)"
                };
                s.push_str(&format!(
                    " Match the exact eye color, iris shade, hair/scalp state, facial hair, and art style of {ff_tag}, while rotating the head and shoulders strictly {turn_clause} — NOT front-facing, do NOT copy the straight-on front pose of {ff_tag}."
                ));
            } else if matches!(panel.id.as_str(), "body_front" | "body_side") {
                let body_rule = " Realistic adult human body proportions: 7.5 to 8 heads tall, normal head-to-shoulder ratio, naturally long full-length legs, standing straight from head to toe with margin above head and below feet.";
                s.push_str(&format!(
                    " Match the exact face, eye color, hair color, hairstyle or baldness, facial hair, and art style of {ff_tag}.{body_rule}"
                ));
            } else {
                s.push_str(&format!(
                    " Match the exact eye color, iris shade, hair color, hairstyle or baldness, facial hair pattern, and art style of {ff_tag}."
                ));
            }
        }
        if panel.id == "body_3q" {
            if let Some(bf_idx) = body_front_slot_idx {
                let bf_tag = format_panel_ref_tag(is_qwen21, bf_idx);
                let angle_override = format!(
                    " Rotate the ENTIRE body 45 degrees into a three-quarter pose — entire torso, shoulders, hips and feet rotated 45 degrees to the side, NOT front-facing torso — do NOT copy the straight-on front chest pose of {bf_tag}."
                );
                if params.clothing_mode == ClothingMode::NoClothing {
                    s.push_str(&format!(
                        " Match the exact body build, skin tone, and headless neck cut of {bf_tag}.{angle_override}"
                    ));
                } else {
                    s.push_str(&format!(
                        " Match the exact clothing, pants, shoes, and headless neck cut of {bf_tag}.{angle_override}"
                    ));
                }
            }
        } else if panel.id == "body_side" {
            if let Some(bf_idx) = body_front_slot_idx {
                let bf_tag = format_panel_ref_tag(is_qwen21, bf_idx);
                let b3q_clause = body_3q_slot_idx
                    .map(|i| format!(" and {}", format_panel_ref_tag(is_qwen21, i)))
                    .unwrap_or_default();
                let angle_override = format!(
                    " Rotate the ENTIRE body 90 degrees into a strict left-facing side profile — do NOT copy the front-facing torso or both-shoulders pose of {bf_tag}."
                );
                if params.clothing_mode == ClothingMode::NoClothing {
                    s.push_str(&format!(
                        " Match the exact body build, skin tone, and proportions of {bf_tag}{b3q_clause}.{angle_override}"
                    ));
                } else {
                    s.push_str(&format!(
                        " Match the exact clothing, pants, shoes, sleeve length, and bare arms of {bf_tag}{b3q_clause} with zero extra accessories.{angle_override}"
                    ));
                }
            }
        }
    }

    if is_qwen21 && matches!(panel.id.as_str(), "body_front" | "body_3q") && params.clothing_mode == ClothingMode::Clothed {
        let low_p = s.to_lowercase();
        let has_lower_garment = [
            "pants", "jeans", "trousers", "shorts", "skirt", "dress", "leggings", "joggers",
            "sweatpants", "chinos", "slacks", "jumpsuit", "bodysuit", "armor", "gown",
        ]
        .iter()
        .any(|kw| low_p.contains(kw));
        if !has_lower_garment && outfit_slot_idx.is_none() {
            s.push_str(
                " Fully clothed from neck to ankles, wearing full-length dark casual pants and matching sneakers, completely dressed with lower body fully covered by pants.",
            );
        } else {
            s.push_str(" Fully clothed from neck to ankles with complete lower-body garment and footwear.");
        }
    }

    s.trim().to_string()
}

fn compute_cs_exec_order(panels: &[CharacterSheetPanelSpec]) -> Vec<usize> {
    let priority = |id: &str| -> u8 {
        match id {
            "face_front" | "expr_neutral" => 0,
            "face_profile_left" => 1,
            "face_3q" | "face_3q_right" | "face_3q_left" | "face_profile_right" => 2,
            "body_front" => 3,
            "body_3q" => 4,
            "body_side" => 5,
            "body_back" | "face_back" => 6,
            _ => 7,
        }
    };
    let mut order: Vec<usize> = (0..panels.len()).collect();
    order.sort_by_key(|&idx| (priority(&panels[idx].id), idx));
    order
}

/// Строит граф `ImageStitch` для всех 4 раскладок (включая 2-этажную сетку `Standard5`)
/// и возвращает `(final_image_node, sheet_width, sheet_height, body_face_blur_rects)`.
fn build_cs_stitch_network(
    nodes: &mut serde_json::Map<String, Value>,
    layout: LayoutPreset,
    panel_image_nodes: &[String],
    panel_dims: &[(u32, u32)],
) -> (String, u32, u32, Vec<(u32, u32, u32, u32)>) {
    let mut stitch_counter = 600usize;
    let mut stitch_pair = |img1: String, img2: String, dir: &str, title: &str| -> String {
        let sid = format!("{}", stitch_counter);
        stitch_counter += 1;
        nodes.insert(
            sid.clone(),
            json!({
                "inputs": {
                    "image1": [img1, 0],
                    "image2": [img2, 0],
                    "direction": dir,
                    "match_image_size": true,
                    "spacing_width": CS_STITCH_SPACING,
                    "spacing_color": "white"
                },
                "class_type": "ImageStitch",
                "_meta": { "title": title }
            }),
        );
        sid
    };

    if layout == LayoutPreset::Head6 && panel_image_nodes.len() == 6 {
        let top_12 = stitch_pair(
            panel_image_nodes[0].clone(),
            panel_image_nodes[1].clone(),
            "right",
            "Stitch Top Row 1-2",
        );
        let top_row = stitch_pair(
            top_12,
            panel_image_nodes[2].clone(),
            "right",
            "Stitch Top Row 1-3",
        );
        let bot_12 = stitch_pair(
            panel_image_nodes[3].clone(),
            panel_image_nodes[4].clone(),
            "right",
            "Stitch Bottom Row 4-5",
        );
        let bot_row = stitch_pair(
            bot_12,
            panel_image_nodes[5].clone(),
            "right",
            "Stitch Bottom Row 4-6",
        );
        let final_node = stitch_pair(top_row, bot_row, "down", "Stitch Head6 Grid 3x2");
        let w = panel_dims[0].0 * 3 + CS_STITCH_SPACING * 2;
        let h = panel_dims[0].1 * 2 + CS_STITCH_SPACING;
        (final_node, w, h, Vec::new())
    } else if layout == LayoutPreset::Standard5 && panel_image_nodes.len() == 5 {
        // 2-этажная компактная сетка под MiniMax H3 (~16:9):
        // Левая колонка (`down`): face_front (0) + face_3q (1)
        // Правый блок (`right`): body_front (2) + body_side (3) + body_back (4)
        let left_col = stitch_pair(
            panel_image_nodes[0].clone(),
            panel_image_nodes[1].clone(),
            "down",
            "Stitch Standard5 Left Portraits (2x1)",
        );
        let right_12 = stitch_pair(
            panel_image_nodes[2].clone(),
            panel_image_nodes[3].clone(),
            "right",
            "Stitch Standard5 Bodies 1-2",
        );
        let right_row = stitch_pair(
            right_12,
            panel_image_nodes[4].clone(),
            "right",
            "Stitch Standard5 Bodies 1-3",
        );
        let final_node = stitch_pair(
            left_col,
            right_row,
            "right",
            "Stitch Standard5 Compact Grid (2+3)",
        );
        let (pw, ph) = panel_dims[0];
        let (bw, bh) = panel_dims[2];
        let left_h = ph * 2 + CS_STITCH_SPACING;
        let sheet_h = left_h.max(bh);
        let sheet_w = pw + CS_STITCH_SPACING + bw * 3 + CS_STITCH_SPACING * 2;
        let blur_rects = vec![
            (pw + CS_STITCH_SPACING, 0, bw, sheet_h),
            (pw + CS_STITCH_SPACING + bw + CS_STITCH_SPACING, 0, bw, sheet_h),
        ];
        (final_node, sheet_w, sheet_h, blur_rects)
    } else {
        let mut cur = panel_image_nodes[0].clone();
        for (idx, next_img) in panel_image_nodes.iter().skip(1).enumerate() {
            cur = stitch_pair(
                cur,
                next_img.clone(),
                "right",
                &format!("Stitch Sheet Panel {}", idx + 2),
            );
        }
        let total_w: u32 = panel_dims.iter().map(|d| d.0).sum::<u32>()
            + CS_STITCH_SPACING * (panel_dims.len().saturating_sub(1) as u32);
        let max_h: u32 = panel_dims.iter().map(|d| d.1).max().unwrap_or(1024);
        let blur_rects = if layout == LayoutPreset::Basic4 && panel_dims.len() >= 2 {
            vec![
                (0, 0, panel_dims[0].0, panel_dims[0].1),
                (
                    panel_dims[0].0 + CS_STITCH_SPACING,
                    0,
                    panel_dims[1].0,
                    panel_dims[1].1,
                ),
            ]
        } else {
            Vec::new()
        };
        (cur, total_w, max_h, blur_rects)
    }
}

/// Подключает нативные `PreviewImage` ("650".."659") к каждому декодированному кадру
/// для надёжного сохранения отдельных чистых PNG без засорения `outputs/images/`.
fn attach_cs_preview_nodes(
    nodes: &mut serde_json::Map<String, Value>,
    panels: &[CharacterSheetPanelSpec],
    panel_image_nodes: &[String],
    panel_dims: &[(u32, u32)],
) -> Vec<ExpectedPanelMeta> {
    let mut expected = Vec::with_capacity(panels.len());
    for (order, (panel, decode_id)) in panels.iter().zip(panel_image_nodes.iter()).enumerate() {
        let preview_id = format!("{}", 650 + order);
        nodes.insert(
            preview_id.clone(),
            json!({
                "inputs": { "images": [decode_id, 0] },
                "class_type": "PreviewImage",
                "_meta": { "title": format!("Panel {} Preview ({})", order + 1, panel.id) }
            }),
        );
        let (pw, ph) = panel_dims.get(order).copied().unwrap_or((panel.width, panel.height));
        expected.push(ExpectedPanelMeta {
            node_id: preview_id,
            role: panel.id.clone(),
            group: cs_panel_group(&panel.id).to_string(),
            label_ru: cs_panel_role_label_ru(&panel.id).to_string(),
            headless: panel.headless,
            order,
            width: pw,
            height: ph,
        });
    }
    expected
}

/// Scales a character-sheet panel dimension for fast ~0.5 MP draft previews, aligned to 64px.
#[allow(dead_code)]
fn scale_cs_draft_dim(dim: u32) -> u32 {
    let scaled = ((dim as f64) * 0.707 / 64.0).round() as u32 * 64;
    scaled.max(384)
}

pub fn build_frame_by_frame_character_sheet_workflow(
    params: &CharacterSheetParams,
    common: &CommonGenParams,
    flux_unet: &str,
    flux_clip: &str,
    reference_images: &[String],
) -> Value {
    build_frame_by_frame_character_sheet_workflow_v2(
        params,
        common,
        flux_unet,
        flux_clip,
        reference_images,
    )
    .graph
}

/// Builds a frame-by-frame ComfyUI workflow graph + metadata (direct clean panel outputs,
/// blur rects, active LoRAs, and VRAM-aware compact dimensions).
pub fn build_frame_by_frame_character_sheet_workflow_v2(
    params: &CharacterSheetParams,
    common: &CommonGenParams,
    flux_unet: &str,
    flux_clip: &str,
    reference_images: &[String],
) -> CharacterSheetWorkflowOutput {
    if is_qwen21_image_engine(flux_unet, common.image_engine.as_deref()) {
        return build_qwen21_frame_by_frame_character_sheet_workflow_v2(
            params,
            common,
            flux_unet,
            flux_clip,
            QWEN21_VAE,
            reference_images,
        );
    }
    if is_moss_image_engine(flux_unet, common.image_engine.as_deref()) {
        return build_moss_frame_by_frame_character_sheet_workflow_with_bg_v2(
            params,
            common,
            flux_unet,
            flux_clip,
            reference_images,
            "auto",
        );
    }
    let mut nodes = serde_json::Map::new();
    let vram_tier = resolve_cs_vram_tier(params.vram_gb);
    let max_refs_per_panel: usize = if vram_tier == "low_8_10gb" || (vram_tier == "mid_12gb" && params.is_amd) {
        3
    } else {
        4
    };
    let is_draft = common.steps > 0 && common.steps <= 5;
    let flux_steps = if is_draft { 4 } else if common.steps == 0 { 6 } else { common.steps.clamp(4, 6) };
    let ref_scale_mp: f64 = if is_draft || vram_tier == "low_8_10gb" {
        0.5
    } else if vram_tier == "mid_12gb" && params.is_amd {
        0.75
    } else if vram_tier == "mid_12gb" {
        0.85
    } else {
        1.0
    };

    // Фильтруем outfit_ref в NoClothing и собираем char_refs отдельно (как в Qwen 2.1)
    let mut char_ref_files = collect_char_refs(params);
    let has_any_outfit_param = params
        .outfit_ref
        .as_deref()
        .map(|s| !s.trim().is_empty())
        .unwrap_or(false);
    let outfit_ref_file: Option<String> = if params.clothing_mode == ClothingMode::Clothed {
        params
            .outfit_ref
            .as_deref()
            .map(str::trim)
            .filter(|s| !s.is_empty())
            .map(str::to_string)
    } else {
        None
    };
    if char_ref_files.is_empty() && !has_any_outfit_param && !reference_images.is_empty() {
        char_ref_files = reference_images
            .iter()
            .map(|s| s.trim())
            .filter(|s| !s.is_empty())
            .take(3)
            .map(str::to_string)
            .collect();
    }
    let orig_char_count = char_ref_files.len();
    let need_anchor = char_ref_files.is_empty() && outfit_ref_file.is_none();

    let raw_common_neg = common.negative_prompt.as_deref().unwrap_or("");
    let panels = compile_character_sheet_panels_with_neg_and_engine(params, raw_common_neg, false);
    let suppress_nipples = wants_no_nipples(params, raw_common_neg);
    let mut effective_negative = raw_common_neg.trim().to_string();
    if suppress_nipples && !effective_negative.to_lowercase().contains("nipple") {
        if !effective_negative.is_empty() {
            effective_negative.push_str(", ");
        }
        effective_negative.push_str("nipples, areolas");
    }
    // BFL Positive Replacement Strategy: не включаем NAG автоматически в NoClothing!
    // NAG активен ТОЛЬКО при явном пользовательском negative_prompt или suppress_nipples (`scale <= 4.5` по умолчанию).
    let has_nag = !effective_negative.is_empty();

    // 1. FLUX.2 klein 9B shared loaders
    nodes.insert("10".to_string(), build_unet_loader(flux_unet));
    nodes.insert("11".to_string(), build_flux2_clip_loader(flux_clip));
    nodes.insert(
        "12".to_string(),
        json!({
            "inputs": { "vae_name": FLUX2_KLEIN_VAE },
            "class_type": "VAELoader",
            "_meta": { "title": "Load FLUX.2 VAE" }
        }),
    );
    nodes.insert(
        "15".to_string(),
        json!({
            "inputs": { "sampler_name": "euler" },
            "class_type": "KSamplerSelect",
            "_meta": { "title": "FLUX.2 Sampler Select" }
        }),
    );

    // Изоляция LoRA:
    // - Clothed: отсечь ВСЕ анатомические/NSFW LoRA
    // - NoClothing:
    //   * main_body (`body_front`, `body_3q`, `body_side`): SNOFS (0.65/0.70) + GeneralPenis (0.60 male/trans) + consistency (0.35)
    //   * rear_nude (`body_back`): SNOFS (0.45) + consistency (0.35), БЕЗ GeneralPenis/pussydiffusion/nipplediffusion/anus_fem
    //   * safe (`face_*`, `expr_*`): БЕЗ SNOFS и БЕЗ генитальных LoRA + consistency (0.65)
    let mut user_loras = filter_single_panel_loras(&filter_klein9b_loras(&common.selected_loras));
    if params.clothing_mode == ClothingMode::Clothed {
        user_loras.retain(|l| !is_anatomical_or_nsfw_cs_lora(&l.name));
    }

    let want_consistency = matches!(params.style, StylePreset::AsReference | StylePreset::Photorealism)
        && !need_anchor
        && !user_loras
            .iter()
            .any(|l| l.name.to_lowercase().contains("consistency"));
    let consist_file_opt = if want_consistency {
        params
            .available_loras
            .iter()
            .find(|l| l.to_lowercase().contains("consistency"))
            .cloned()
    } else {
        None
    };

    // Safe branch (used for ALL panels in Clothed, and for face_*/expr_* in NoClothing)
    let mut safe_loras: Vec<LoraSlot> = user_loras
        .iter()
        .filter(|l| !is_anatomical_or_nsfw_cs_lora(&l.name))
        .cloned()
        .collect();
    if let Some(ref cf) = consist_file_opt {
        safe_loras.push(LoraSlot::new(cf.clone(), 0.65));
        safe_loras.retain(|l| !l.name.to_lowercase().contains("anatomy"));
    }

    // Main body branch (NoClothing body_front/body_3q/body_side; equals safe_loras in Clothed)
    let main_loras: Vec<LoraSlot> = if params.clothing_mode == ClothingMode::NoClothing {
        let mut m: Vec<LoraSlot> = user_loras
            .iter()
            .map(|l| {
                let mut cloned = l.clone();
                if cloned.name.to_lowercase().contains("consistency") {
                    cloned.weight = 0.35;
                }
                cloned
            })
            .collect();
        if let Some(ref cf) = consist_file_opt {
            m.push(LoraSlot::new(cf.clone(), 0.35));
            m.retain(|l| !l.name.to_lowercase().contains("anatomy"));
        }
        if !m
            .iter()
            .any(|l| l.name.eq_ignore_ascii_case(SNOFS_KLEIN_9B_LORA))
            && params
                .available_loras
                .iter()
                .any(|l| l.eq_ignore_ascii_case(SNOFS_KLEIN_9B_LORA))
        {
            let snofs_w = if matches!(resolve_cs_gender(params), Some("male") | Some("trans")) {
                0.65
            } else {
                0.70
            };
            m.insert(0, LoraSlot::new(SNOFS_KLEIN_9B_LORA, snofs_w));
        }
        if matches!(resolve_cs_gender(params), Some("male") | Some("trans"))
            && !m
                .iter()
                .any(|l| l.name.to_lowercase().contains("generalpenis"))
            && params
                .available_loras
                .iter()
                .any(|l| l.eq_ignore_ascii_case(LORA_GENERAL_PENIS_NAME))
        {
            m.push(LoraSlot::new(LORA_GENERAL_PENIS_NAME, 0.60));
        }
        m
    } else {
        safe_loras.clone()
    };

    // Rear nude branch (NoClothing body_back): SNOFS (0.45) + consistency (0.35), zero genital LoRAs
    let rear_nude_loras: Vec<LoraSlot> = if params.clothing_mode == ClothingMode::NoClothing {
        main_loras
            .iter()
            .filter(|l| !is_genital_only_cs_lora(&l.name))
            .map(|l| {
                let mut cloned = l.clone();
                if cloned.name.to_lowercase().contains("snofs") {
                    cloned.weight = cloned.weight.min(0.45);
                }
                cloned
            })
            .collect()
    } else {
        safe_loras.clone()
    };

    let (flux_model_out, flux_clip_node, flux_clip_out): (&str, &str, u32) =
        if !main_loras.is_empty() {
            nodes.insert(
                "18".to_string(),
                build_power_lora_loader("10", "11", &main_loras),
            );
            ("18", "18", 1)
        } else {
            ("10", "11", 0)
        };

    let (safe_model_out, safe_clip_node, safe_clip_out): (&str, &str, u32) =
        if safe_loras == main_loras {
            (flux_model_out, flux_clip_node, flux_clip_out)
        } else if !safe_loras.is_empty() {
            nodes.insert(
                "19".to_string(),
                build_power_lora_loader("10", "11", &safe_loras),
            );
            ("19", "19", 1)
        } else {
            ("10", "11", 0)
        };

    let (rear_model_out, rear_clip_node, rear_clip_out): (&str, &str, u32) =
        if rear_nude_loras == main_loras {
            (flux_model_out, flux_clip_node, flux_clip_out)
        } else if rear_nude_loras == safe_loras {
            (safe_model_out, safe_clip_node, safe_clip_out)
        } else if !rear_nude_loras.is_empty() {
            nodes.insert(
                "20".to_string(),
                build_power_lora_loader("10", "11", &rear_nude_loras),
            );
            ("20", "20", 1)
        } else {
            ("10", "11", 0)
        };

    let flux_model_idx = 0u32;

    // 2. Encode Reference Latents for FLUX.2 klein 9B
    let mut user_char_latents: Vec<String> = Vec::new();
    let mut user_outfit_latent: Option<String> = None;
    let mut anchor_latent_for_text_only: Option<String> = None;

    if need_anchor {
        let anchor_prompt = panels
            .iter()
            .find(|p| p.id == "face_front" || p.id == "expr_neutral" || p.id == "body_front")
            .or_else(|| panels.first())
            .map(|p| p.prompt.clone())
            .unwrap_or_else(|| common.prompt.clone());

        nodes.insert(
            "21".to_string(),
            json!({
                "inputs": { "text": "", "clip": [safe_clip_node, safe_clip_out] },
                "class_type": "CLIPTextEncode",
                "_meta": { "title": "Anchor Empty Negative" }
            }),
        );
        nodes.insert(
            "22".to_string(),
            json!({
                "inputs": { "conditioning": ["21", 0] },
                "class_type": "ConditioningZeroOut",
                "_meta": { "title": "Anchor Zero Out Negative" }
            }),
        );
        nodes.insert(
            "23".to_string(),
            json!({
                "inputs": { "text": anchor_prompt, "clip": [safe_clip_node, safe_clip_out] },
                "class_type": "CLIPTextEncode",
                "_meta": { "title": "Anchor Portrait Prompt" }
            }),
        );
        let anchor_w = if is_draft { 448 } else { 768 };
        let anchor_h = if is_draft { 512 } else { 896 };
        nodes.insert(
            "24".to_string(),
            json!({
                "inputs": { "steps": flux_steps, "width": anchor_w, "height": anchor_h },
                "class_type": "Flux2Scheduler",
                "_meta": { "title": "Anchor FLUX.2 Scheduler" }
            }),
        );
        nodes.insert(
            "25".to_string(),
            json!({
                "inputs": { "noise_seed": common.seed },
                "class_type": "RandomNoise",
                "_meta": { "title": "Anchor Random Noise" }
            }),
        );
        nodes.insert(
            "26".to_string(),
            json!({
                "inputs": {
                    "model": [safe_model_out, flux_model_idx],
                    "positive": ["23", 0],
                    "negative": ["22", 0],
                    "cfg": 1.0
                },
                "class_type": "CFGGuider",
                "_meta": { "title": "Anchor CFG Guider" }
            }),
        );
        nodes.insert(
            "27".to_string(),
            json!({
                "inputs": { "width": anchor_w, "height": anchor_h, "batch_size": 1 },
                "class_type": "EmptyFlux2LatentImage",
                "_meta": { "title": "Anchor Latent" }
            }),
        );
        nodes.insert(
            "28".to_string(),
            json!({
                "inputs": {
                    "noise": ["25", 0],
                    "guider": ["26", 0],
                    "sampler": ["15", 0],
                    "sigmas": ["24", 0],
                    "latent_image": ["27", 0]
                },
                "class_type": "SamplerCustomAdvanced",
                "_meta": { "title": "Anchor Portrait Sampler" }
            }),
        );
        nodes.insert(
            "29".to_string(),
            json!({
                "inputs": { "samples": ["28", 0], "vae": ["12", 0] },
                "class_type": "VAEDecode",
                "_meta": { "title": "Anchor Portrait Decode" }
            }),
        );
        nodes.insert(
            "120".to_string(),
            json!({
                "inputs": { "pixels": ["29", 0], "vae": ["12", 0] },
                "class_type": "VAEEncode",
                "_meta": { "title": "Encode Anchor for FLUX.2" }
            }),
        );
        user_char_latents.push("120".to_string());
        anchor_latent_for_text_only = Some("120".to_string());
    } else {
        for (j, ref_img) in char_ref_files.iter().take(3).enumerate() {
            let load_id = format!("{}", 101 + j);
            let scale_id = format!("{}", 110 + j);
            let enc_id = format!("{}", 120 + j);
            nodes.insert(
                load_id.clone(),
                json!({
                    "inputs": { "image": ref_img },
                    "class_type": "LoadImage",
                    "_meta": { "title": format!("Reference Image {}", j + 1) }
                }),
            );
            nodes.insert(
                scale_id.clone(),
                json!({
                    "inputs": {
                        "upscale_method": "lanczos",
                        "megapixels": ref_scale_mp,
                        "resolution_steps": 16,
                        "image": [load_id, 0]
                    },
                    "class_type": "ImageScaleToTotalPixels",
                    "_meta": { "title": format!("Scale Reference {}", j + 1) }
                }),
            );
            nodes.insert(
                enc_id.clone(),
                json!({
                    "inputs": { "pixels": [scale_id, 0], "vae": ["12", 0] },
                    "class_type": "VAEEncode",
                    "_meta": { "title": format!("Encode Reference {}", j + 1) }
                }),
            );
            user_char_latents.push(enc_id);
        }
        if let Some(ref outfit_img) = outfit_ref_file {
            nodes.insert(
                "104".to_string(),
                json!({
                    "inputs": { "image": outfit_img },
                    "class_type": "LoadImage",
                    "_meta": { "title": "Outfit Reference Image" }
                }),
            );
            nodes.insert(
                "113".to_string(),
                json!({
                    "inputs": {
                        "upscale_method": "lanczos",
                        "megapixels": ref_scale_mp,
                        "resolution_steps": 16,
                        "image": ["104", 0]
                    },
                    "class_type": "ImageScaleToTotalPixels",
                    "_meta": { "title": "Scale Outfit Reference" }
                }),
            );
            nodes.insert(
                "123".to_string(),
                json!({
                    "inputs": { "pixels": ["113", 0], "vae": ["12", 0] },
                    "class_type": "VAEEncode",
                    "_meta": { "title": "Encode Outfit Reference" }
                }),
            );
            user_outfit_latent = Some("123".to_string());
        }
    }

    // Shared FLUX.2 negative conditioning: `NAGuidance (<= 4.5)` ONLY when user/nipples negative is explicit,
    // otherwise pure `ConditioningZeroOut` (without bloated negative ReferenceLatent chains at CFG=1.0).
    let nag_scale = match common.nag_strength.as_deref() {
        Some("soft") => 2.5,
        Some("strict") => 4.5,
        _ => 3.5,
    };
    let (effective_flux_model, effective_safe_model, effective_rear_model) = if has_nag {
        nodes.insert(
            "41".to_string(),
            json!({
                "inputs": {
                    "model": [flux_model_out, 0],
                    "nag_scale": nag_scale,
                    "nag_alpha": 0.22,
                    "nag_tau": 2.0
                },
                "class_type": "NAGuidance",
                "_meta": { "title": "Normalized Attention Guidance (Main)" }
            }),
        );
        let safe_nag = if safe_model_out == flux_model_out {
            "41"
        } else {
            nodes.insert(
                "42".to_string(),
                json!({
                    "inputs": {
                        "model": [safe_model_out, 0],
                        "nag_scale": nag_scale,
                        "nag_alpha": 0.22,
                        "nag_tau": 2.0
                    },
                    "class_type": "NAGuidance",
                    "_meta": { "title": "Normalized Attention Guidance (Safe)" }
                }),
            );
            "42"
        };
        let rear_nag = if rear_model_out == flux_model_out {
            "41"
        } else if rear_model_out == safe_model_out {
            safe_nag
        } else {
            nodes.insert(
                "43".to_string(),
                json!({
                    "inputs": {
                        "model": [rear_model_out, 0],
                        "nag_scale": nag_scale,
                        "nag_alpha": 0.22,
                        "nag_tau": 2.0
                    },
                    "class_type": "NAGuidance",
                    "_meta": { "title": "Normalized Attention Guidance (Rear)" }
                }),
            );
            "43"
        };
        ("41", safe_nag, rear_nag)
    } else {
        (flux_model_out, safe_model_out, rear_model_out)
    };

    nodes.insert(
        "130".to_string(),
        json!({
            "inputs": { "text": effective_negative, "clip": [flux_clip_node, flux_clip_out] },
            "class_type": "CLIPTextEncode",
            "_meta": { "title": if has_nag { "FLUX.2 Negative Prompt (NAG)" } else { "FLUX.2 Empty Negative Base" } }
        }),
    );
    let panel_neg_node = if has_nag {
        "130".to_string()
    } else {
        nodes.insert(
            "131".to_string(),
            json!({
                "inputs": { "conditioning": ["130", 0] },
                "class_type": "ConditioningZeroOut",
                "_meta": { "title": "FLUX.2 Zero Out Negative" }
            }),
        );
        "131".to_string()
    };

    // 3. Per-panel generation with clean `base = 200 + i * 40` (ZERO Node ID collisions!)
    let exec_order = compute_cs_exec_order(&panels);
    let (pw, ph, bw, bh) = resolve_cs_panel_dims(params.layout, params.vram_gb, is_draft, false);
    let panel_dims: Vec<(u32, u32)> = panels
        .iter()
        .map(|p| {
            if p.id.starts_with("face_") || p.id.starts_with("expr_") {
                (pw, ph)
            } else {
                (bw, bh)
            }
        })
        .collect();

    let mut panel_image_nodes: Vec<Option<String>> = vec![None; panels.len()];
    let mut panel_node_labels = std::collections::HashMap::new();
    let mut body_front_sampler_id: Option<String> = None;
    let mut body_3q_sampler_id: Option<String> = None;
    let mut body_side_sampler_id: Option<String> = None;
    let mut face_front_sampler_id: Option<String> = None;
    let mut face_profile_left_sampler_id: Option<String> = None;

    for i in exec_order {
        let panel = &panels[i];
        let base = 200 + i * 40;
        let clip_id = format!("{}", base);
        let latent_id = format!("{}", base + 10);
        let sched_id = format!("{}", base + 11);
        let noise_id = format!("{}", base + 12);
        let guider_id = format!("{}", base + 13);
        let sampler_id = format!("{}", base + 14);
        let decode_id = format!("{}", base + 15);

        let label = cs_panel_role_label_ru(&panel.id).to_string();
        for nid in [&clip_id, &sched_id, &guider_id, &sampler_id, &decode_id] {
            panel_node_labels.insert(nid.clone(), label.clone());
        }

        let effective_char_count = if anchor_latent_for_text_only.is_some() {
            1
        } else {
            user_char_latents.len()
        };
        let selected_sources = select_panel_ref_sources(
            &panel.id,
            params.layout,
            params.clothing_mode == ClothingMode::Clothed,
            effective_char_count,
            user_outfit_latent.is_some(),
            face_front_sampler_id.is_some(),
            face_profile_left_sampler_id.is_some(),
            body_front_sampler_id.is_some(),
            body_3q_sampler_id.is_some(),
            body_side_sampler_id.is_some(),
            vram_tier,
            max_refs_per_panel,
        );

        let mut active_sources: Vec<PanelRefSource> = Vec::new();
        let mut panel_lat_ids: Vec<String> = Vec::new();
        for src in selected_sources {
            let lat_opt = match src {
                PanelRefSource::UserChar(idx) => user_char_latents.get(idx).cloned(),
                PanelRefSource::UserOutfit => user_outfit_latent.clone(),
                PanelRefSource::FaceFront => face_front_sampler_id.clone(),
                PanelRefSource::FaceProfileLeft => face_profile_left_sampler_id.clone(),
                PanelRefSource::BodyFront => body_front_sampler_id.clone(),
                PanelRefSource::Body3Q => body_3q_sampler_id.clone(),
                PanelRefSource::BodySide => body_side_sampler_id.clone(),
            };
            if let Some(lat_id) = lat_opt {
                active_sources.push(src);
                panel_lat_ids.push(lat_id);
            }
        }

        let effective_prompt = build_cs_panel_effective_prompt(
            panel,
            &active_sources,
            params,
            orig_char_count,
            false,
        );

        let (panel_model_out, panel_clip_node, panel_clip_out) =
            if panel.id.starts_with("face_") || panel.id.starts_with("expr_") {
                (effective_safe_model, safe_clip_node, safe_clip_out)
            } else if panel.id == "body_back" {
                (effective_rear_model, rear_clip_node, rear_clip_out)
            } else {
                (effective_flux_model, flux_clip_node, flux_clip_out)
            };

        nodes.insert(
            clip_id.clone(),
            json!({
                "inputs": { "text": effective_prompt, "clip": [panel_clip_node, panel_clip_out] },
                "class_type": "CLIPTextEncode",
                "_meta": { "title": format!("Panel {} Prompt ({})", i + 1, panel.id) }
            }),
        );

        let mut pos_node = clip_id;
        for (j, lat_id) in panel_lat_ids.iter().enumerate() {
            let ref_pos_id = format!("{}", base + 1 + j);
            nodes.insert(
                ref_pos_id.clone(),
                json!({
                    "inputs": { "conditioning": [pos_node, 0], "latent": [lat_id, 0] },
                    "class_type": "ReferenceLatent",
                    "_meta": { "title": format!("Panel {} RefLatent {}", i + 1, j + 1) }
                }),
            );
            pos_node = ref_pos_id;
        }

        let (panel_w, panel_h) = panel_dims[i];

        nodes.insert(
            latent_id.clone(),
            json!({
                "inputs": { "width": panel_w, "height": panel_h, "batch_size": 1 },
                "class_type": "EmptyFlux2LatentImage",
                "_meta": { "title": format!("Panel {} Latent", i + 1) }
            }),
        );
        nodes.insert(
            sched_id.clone(),
            json!({
                "inputs": { "steps": flux_steps, "width": panel_w, "height": panel_h },
                "class_type": "Flux2Scheduler",
                "_meta": { "title": format!("Panel {} Scheduler", i + 1) }
            }),
        );
        nodes.insert(
            noise_id.clone(),
            json!({
                "inputs": { "noise_seed": common.seed.saturating_add((i as i64) * 101) },
                "class_type": "RandomNoise",
                "_meta": { "title": format!("Panel {} Noise", i + 1) }
            }),
        );
        nodes.insert(
            guider_id.clone(),
            json!({
                "inputs": {
                    "model": [panel_model_out, flux_model_idx],
                    "positive": [pos_node, 0],
                    "negative": [panel_neg_node, 0],
                    "cfg": 1.0
                },
                "class_type": "CFGGuider",
                "_meta": { "title": format!("Panel {} Guider", i + 1) }
            }),
        );
        nodes.insert(
            sampler_id.clone(),
            json!({
                "inputs": {
                    "noise": [noise_id, 0],
                    "guider": [guider_id, 0],
                    "sampler": ["15", 0],
                    "sigmas": [sched_id, 0],
                    "latent_image": [latent_id, 0]
                },
                "class_type": "SamplerCustomAdvanced",
                "_meta": { "title": format!("Panel {} FLUX.2 Sampler", i + 1) }
            }),
        );
        nodes.insert(
            decode_id.clone(),
            json!({
                "inputs": { "samples": [sampler_id, 0], "vae": ["12", 0] },
                "class_type": "VAEDecode",
                "_meta": { "title": format!("Panel {} FLUX.2 Decode", i + 1) }
            }),
        );

        match panel.id.as_str() {
            "body_front" => body_front_sampler_id = Some(sampler_id.clone()),
            "body_3q" => body_3q_sampler_id = Some(sampler_id.clone()),
            "body_side" => body_side_sampler_id = Some(sampler_id.clone()),
            "face_front" | "expr_neutral" => face_front_sampler_id = Some(sampler_id.clone()),
            "face_profile_left" => face_profile_left_sampler_id = Some(sampler_id.clone()),
            _ => {}
        }

        panel_image_nodes[i] = Some(decode_id);
    }
    let panel_image_nodes: Vec<String> = panel_image_nodes
        .into_iter()
        .map(|o| o.expect("all character sheet panels decoded"))
        .collect();

    // 4. Direct panel PreviewImage outputs ("650".."659") + Stitch assembly
    let expected_panels = attach_cs_preview_nodes(&mut nodes, &panels, &panel_image_nodes, &panel_dims);
    let (final_image_node, sheet_width, sheet_height, body_face_blur_rects) =
        build_cs_stitch_network(&mut nodes, params.layout, &panel_image_nodes, &panel_dims);

    // 5. SaveImage (node "13" for ComfyClient output collection)
    nodes.insert(
        "13".to_string(),
        json!({
            "inputs": {
                "filename_prefix": "XAXiX_CharacterSheet",
                "images": [final_image_node, 0]
            },
            "class_type": "SaveImage",
            "_meta": { "title": "Save Character Sheet" }
        }),
    );

    CharacterSheetWorkflowOutput {
        graph: Value::Object(nodes),
        expected_panels,
        body_face_blur_rects,
        panel_node_labels,
        effective_loras: main_loras,
        sheet_width,
        sheet_height,
        vram_tier: vram_tier.to_string(),
    }
}

/// Strip edit-oriented wording before passing panel prompts to `CLIPTextEncode` (`SnapRef`).
fn clean_cs_prompt_for_snapref(raw: &str) -> String {
    raw.replace(", HMNSFW", "")
        .replace("as shown in image 1, image 2, and image 3", "")
        .replace("as shown in image 1 and image 2", "")
        .replace("as shown in image 1", "")
        .replace("from image 1, image 2, and image 3", "")
        .replace("from image 1 and image 2", "")
        .replace(
            "from image 1 without cropping or inventing hair",
            "without cropping or inventing hair",
        )
        .replace("from image 1", "")
        .replace("matching image 1", "")
        .replace("  ", " ")
        .trim()
        .to_string()
}

/// Frame-by-frame Character Sheet workflow for `MOSS Image` (`PornMaster_Moss_MIX_V2`),
/// using `SnapRefMossAdvanced` + `SkipLayerGuidanceDiTSimple(layer 22)` + `CLIPTextEncode`
/// and native `ImageStitch`.
pub fn build_moss_frame_by_frame_character_sheet_workflow(
    params: &CharacterSheetParams,
    common: &CommonGenParams,
    moss_unet: &str,
    moss_clip: &str,
    reference_images: &[String],
) -> Value {
    build_moss_frame_by_frame_character_sheet_workflow_with_bg(
        params,
        common,
        moss_unet,
        moss_clip,
        reference_images,
        "auto",
    )
}

pub fn build_moss_frame_by_frame_character_sheet_workflow_with_bg(
    params: &CharacterSheetParams,
    common: &CommonGenParams,
    moss_unet: &str,
    moss_clip: &str,
    reference_images: &[String],
    snapref_face_bg: &str,
) -> Value {
    build_moss_frame_by_frame_character_sheet_workflow_with_bg_v2(
        params,
        common,
        moss_unet,
        moss_clip,
        reference_images,
        snapref_face_bg,
    )
    .graph
}

pub fn build_moss_frame_by_frame_character_sheet_workflow_with_bg_v2(
    params: &CharacterSheetParams,
    common: &CommonGenParams,
    moss_unet: &str,
    moss_clip: &str,
    reference_images: &[String],
    snapref_face_bg: &str,
) -> CharacterSheetWorkflowOutput {
    let mut nodes = serde_json::Map::new();
    let eff_unet = if moss_unet.trim().is_empty() {
        MOSS_PORNMASTER_UNET
    } else {
        moss_unet
    };
    let eff_clip = if moss_clip.trim().is_empty() {
        MOSS_CLIP_UNCENSORED
    } else {
        moss_clip
    };

    let raw_common_neg = common.negative_prompt.as_deref().unwrap_or("");
    let panels = compile_character_sheet_panels_with_neg(params, raw_common_neg);
    let suppress_nipples = wants_no_nipples(params, raw_common_neg);

    let mut effective_negative = if raw_common_neg.trim().is_empty() {
        DEFAULT_CS_NEGATIVE_PROMPT.to_string()
    } else {
        format!("{DEFAULT_CS_NEGATIVE_PROMPT}, {}", raw_common_neg.trim())
    };
    if suppress_nipples && !effective_negative.to_lowercase().contains("nipple") {
        effective_negative.push_str(", nipples, areolas");
    }
    if params.clothing_mode == ClothingMode::NoClothing && !reference_images.is_empty() {
        let low = effective_negative.to_lowercase();
        if !low.contains("dress") && !low.contains("clothing") {
            effective_negative.push_str(
                ", clothing, garment, dress, slip dress, red dress, skirt, shirt, tank top, black tank top, undershirt, shoulder straps, bra, panties, underwear, bikini, lingerie, robe, jacket, coat, pants, jeans, shorts",
            );
        } else if !low.contains("dress") {
            effective_negative.push_str(
                ", dress, slip dress, red dress, skirt, bra, panties, underwear, bikini, lingerie",
            );
        }
    }
    match params.gender.as_deref().unwrap_or("auto").to_lowercase().as_str() {
        "female" => {
            effective_negative
                .push_str(", man, male, beard, stubble, mustache, facial hair, masculine jaw");
        }
        "male" => {
            effective_negative.push_str(", woman, female, feminine breasts");
        }
        _ => {}
    }

    let is_draft = common.steps > 0 && common.steps <= 14;
    let need_anchor = reference_images.is_empty();
    let panel_steps = if is_draft {
        12
    } else if common.steps >= 16 {
        common.steps.clamp(16, 36)
    } else {
        28
    };
    let face_bg = if snapref_face_bg == "keep" { "keep" } else { "auto" };

    // 1. Shared MOSS loaders (no MOSS_EDIT_LORA — SnapRef injects decoupled reference attention cleanly)
    nodes.insert("10".to_string(), build_unet_loader(eff_unet));
    nodes.insert("11".to_string(), build_moss_clip_loader(eff_clip));
    nodes.insert(
        "12".to_string(),
        json!({
            "inputs": { "vae_name": FLUX2_KLEIN_VAE },
            "class_type": "VAELoader",
            "_meta": { "title": "Load FLUX.2 VAE (MOSS)" }
        }),
    );

    let user_moss_loras = filter_moss_loras(&common.selected_loras);
    let (base_model_node, base_clip_node, base_clip_slot) = if !user_moss_loras.is_empty() {
        nodes.insert(
            "14".to_string(),
            build_power_lora_loader("10", "11", &user_moss_loras),
        );
        ("14".to_string(), "14".to_string(), 1u32)
    } else {
        ("10".to_string(), "11".to_string(), 0u32)
    };

    // 2. Prepare SnapRef reference IMAGE nodes (or text-only anchor portrait)
    let primary_face_ref_id: String;
    let mut extra_face_ref_ids: Vec<String> = Vec::new();
    let mut outfit_ref_id: Option<String> = None;

    if need_anchor {
        let anchor_prompt = panels
            .iter()
            .find(|p| p.id == "face_front")
            .or_else(|| panels.first())
            .map(|p| clean_cs_prompt_for_snapref(&p.prompt))
            .unwrap_or_else(|| common.prompt.clone());
        let anchor_w = if is_draft { 512 } else { 768 };
        let anchor_h = if is_draft { 640 } else { 896 };

        nodes.insert(
            "21".to_string(),
            json!({
                "inputs": { "text": anchor_prompt, "clip": [base_clip_node, base_clip_slot] },
                "class_type": "CLIPTextEncode",
                "_meta": { "title": "MOSS Anchor Positive Prompt" }
            }),
        );
        nodes.insert(
            "22".to_string(),
            json!({
                "inputs": { "text": effective_negative, "clip": [base_clip_node, base_clip_slot] },
                "class_type": "CLIPTextEncode",
                "_meta": { "title": "MOSS Anchor Negative Prompt" }
            }),
        );
        nodes.insert(
            "27".to_string(),
            json!({
                "inputs": { "width": anchor_w, "height": anchor_h, "batch_size": 1 },
                "class_type": "EmptyFlux2LatentImage",
                "_meta": { "title": "MOSS Anchor Latent" }
            }),
        );
        nodes.insert(
            "28".to_string(),
            json!({
                "inputs": {
                    "seed": common.seed,
                    "steps": panel_steps,
                    "cfg": 2.5,
                    "sampler_name": "er_sde",
                    "scheduler": "simple",
                    "denoise": 1.0,
                    "model": [base_model_node, 0],
                    "positive": ["21", 0],
                    "negative": ["22", 0],
                    "latent_image": ["27", 0]
                },
                "class_type": "KSampler",
                "_meta": { "title": "MOSS Anchor Portrait Sampler" }
            }),
        );
        nodes.insert(
            "29".to_string(),
            json!({
                "inputs": { "samples": ["28", 0], "vae": ["12", 0] },
                "class_type": "VAEDecode",
                "_meta": { "title": "MOSS Anchor Portrait Decode" }
            }),
        );
        primary_face_ref_id = "29".to_string();
    } else {
        let primary_ref = &reference_images[0];
        nodes.insert(
            "101".to_string(),
            json!({
                "inputs": { "image": primary_ref },
                "class_type": "LoadImage",
                "_meta": { "title": "MOSS SnapRef Primary Face Ref" }
            }),
        );
        primary_face_ref_id = "101".to_string();

        let outfit_trimmed = params
            .outfit_ref
            .as_deref()
            .map(str::trim)
            .filter(|s| !s.is_empty());

        for (extra_idx, extra_ref) in reference_images.iter().skip(1).take(2).enumerate() {
            if outfit_trimmed.is_some_and(|o| o == extra_ref) {
                continue;
            }
            let load_id = format!("{}", 102 + extra_idx);
            nodes.insert(
                load_id.clone(),
                json!({
                    "inputs": { "image": extra_ref },
                    "class_type": "LoadImage",
                    "_meta": { "title": format!("MOSS SnapRef Extra Ref {}", extra_idx + 2) }
                }),
            );
            extra_face_ref_ids.push(load_id);
        }

        if params.clothing_mode != ClothingMode::NoClothing {
            if let Some(outfit_ref) = outfit_trimmed {
                if outfit_ref != primary_ref {
                    nodes.insert(
                        "104".to_string(),
                        json!({
                            "inputs": { "image": outfit_ref },
                            "class_type": "LoadImage",
                            "_meta": { "title": "MOSS Sheet Outfit Ref" }
                        }),
                    );
                    outfit_ref_id = Some("104".to_string());
                }
            }
        }
    }

    let vram_tier = resolve_cs_vram_tier(params.vram_gb);
    let (pw, ph, bw, bh) = resolve_cs_panel_dims(params.layout, params.vram_gb, is_draft, false);
    let panel_dims: Vec<(u32, u32)> = panels
        .iter()
        .map(|p| {
            if p.id.starts_with("face_") || p.id.starts_with("expr_") {
                (pw, ph)
            } else {
                (bw, bh)
            }
        })
        .collect();
    let mut panel_node_labels = std::collections::HashMap::new();

    // 3. Per-panel generation via SnapRefMossAdvanced + CLIPTextEncode
    let exec_order = compute_cs_exec_order(&panels);

    let mut panel_image_nodes: Vec<Option<String>> = vec![None; panels.len()];
    let mut face_front_decode_id: Option<String> = None;
    let mut body_front_decode_id: Option<String> = None;

    for i in exec_order {
        let panel = &panels[i];
        let base = 200 + i * 40;
        let is_non_neutral_expr =
            panel.id.starts_with("expr_") && panel.id != "expr_neutral";

        let mut panel_refs: Vec<(String, f64)> = Vec::new();
        let mut effective_prompt = clean_cs_prompt_for_snapref(&panel.prompt);
        let mut panel_negative = effective_negative.clone();
        let panel_strength: f64;
        let panel_fidelity: f64;
        let panel_bg: &str;

        if panel.id == "body_front" {
            panel_refs.push((primary_face_ref_id.clone(), 1.0));
            if let Some(ref outfit) = outfit_ref_id {
                panel_refs.push((outfit.clone(), 0.85));
                panel_bg = "auto";
                panel_fidelity = 0.84;
            } else {
                panel_bg = face_bg;
                panel_fidelity = if params.clothing_mode == ClothingMode::NoClothing {
                    0.75
                } else {
                    0.85
                };
            }
            panel_strength = if need_anchor { 1.35 } else { 1.48 };
            effective_prompt = format!(
                "Full-body front studio reference photograph on a clean neutral plain gray seamless studio background, standing straight facing the camera with both arms relaxed straight down at the sides, even soft studio lighting. {effective_prompt}"
            );
            panel_negative.push_str(", close-up portrait, head and shoulders only, cropped body, waist up, raised arm, hand on wall");
        } else if panel.id == "body_side" {
            if let Some(ref bf) = body_front_decode_id {
                panel_refs.push((bf.clone(), 1.0));
                panel_refs.push((primary_face_ref_id.clone(), 0.55));
                panel_bg = "auto";
            } else {
                panel_refs.push((primary_face_ref_id.clone(), 1.0));
                panel_bg = face_bg;
            }
            panel_strength = 1.42;
            panel_fidelity = 0.84;
            effective_prompt = format!(
                "Strict 90-degree left-facing full-body side profile studio photograph from head to feet on a clean neutral plain gray seamless background, arms relaxed straight down at sides, even soft studio lighting. {effective_prompt}"
            );
            panel_negative.push_str(
                ", close-up portrait, head and shoulders only, cropped body, waist up, front-facing torso, facing camera, both shoulders visible, raised arm",
            );
        } else if panel.id == "body_back" {
            if let Some(ref bf) = body_front_decode_id {
                panel_refs.push((bf.clone(), 1.0));
                panel_bg = "auto";
            } else {
                panel_refs.push((primary_face_ref_id.clone(), 1.0));
                panel_bg = face_bg;
            }
            panel_strength = 1.38;
            panel_fidelity = 0.82;
            effective_prompt = format!(
                "Strict 180-degree rear back view full-body studio photograph from head to feet facing completely away from the camera on a clean neutral plain gray seamless background, arms relaxed straight down at sides, showing only the back of head, hair, back, buttocks, legs, and heels, even studio lighting. {effective_prompt}"
            );
            panel_negative.push_str(
                ", close-up portrait, head and shoulders only, cropped body, waist up, facing camera, front view, visible face, eyes, raised arm, hand up, hand on wall",
            );
        } else if matches!(panel.id.as_str(), "face_front" | "expr_neutral") {
            panel_refs.push((primary_face_ref_id.clone(), 1.0));
            for extra in extra_face_ref_ids.iter().take(2) {
                panel_refs.push((extra.clone(), 0.65));
            }
            panel_strength = if need_anchor { 1.30 } else { 1.50 };
            panel_fidelity = 0.90;
            panel_bg = face_bg;
            let bare_shoulders = if params.clothing_mode == ClothingMode::NoClothing {
                " with bare collarbones and bare upper chest,"
            } else {
                ","
            };
            let extra_dna = params.prompt.trim();
            let dna_suffix = if extra_dna.is_empty() {
                String::new()
            } else {
                format!(" {extra_dna}.")
            };
            effective_prompt = format!(
                "Close-up front-facing head and shoulders studio portrait{bare_shoulders} facing directly forward against a plain solid neutral light gray studio background, calm natural expression, soft even studio lighting, sharp focus.{dna_suffix}"
            );
        } else if is_non_neutral_expr {
            if let Some(ref ff) = face_front_decode_id {
                panel_refs.push((ff.clone(), 0.65));
            }
            panel_refs.push((primary_face_ref_id.clone(), 1.0));
            panel_strength = 1.45;
            panel_fidelity = 0.85;
            panel_bg = face_bg;
            effective_prompt = format!(
                "Close-up head and shoulders front-facing studio portrait against a plain solid light gray studio background, soft even studio lighting. {effective_prompt}"
            );
        } else if panel.id == "face_back" {
            if let Some(ref ff) = face_front_decode_id {
                panel_refs.push((ff.clone(), 1.0));
                panel_refs.push((primary_face_ref_id.clone(), 0.40));
                panel_bg = "auto";
            } else {
                panel_refs.push((primary_face_ref_id.clone(), 1.0));
                panel_bg = face_bg;
            }
            panel_strength = 1.25;
            panel_fidelity = 0.78;
            effective_prompt = format!(
                "Close-up rear back-of-head and shoulders studio portrait against a plain solid light gray studio background, facing completely away from the camera, no face visible. {effective_prompt}"
            );
            panel_negative.push_str(", facing camera, front view, visible face, eyes");
        } else {
            panel_refs.push((primary_face_ref_id.clone(), 1.0));
            if let Some(ref ff) = face_front_decode_id {
                panel_refs.push((ff.clone(), 0.65));
            }
            panel_strength = 1.45;
            panel_fidelity = 0.85;
            panel_bg = face_bg;
            effective_prompt = format!(
                "Close-up head and shoulders studio portrait against a plain solid light gray studio background, soft even studio lighting. {effective_prompt}"
            );
            if panel.id.starts_with("face_profile") {
                panel_negative.push_str(", front view, facing camera, both eyes visible");
            }
        }

        let pos_id = format!("{}", base);
        let neg_id = format!("{}", base + 1);
        let snapref_id = format!("{}", base + 2);
        let slg_id = format!("{}", base + 3);
        let latent_id = format!("{}", base + 6);
        let sampler_id = format!("{}", base + 10);
        let decode_id = format!("{}", base + 11);

        let (panel_w, panel_h) = panel_dims[i];
        let label = cs_panel_role_label_ru(&panel.id).to_string();
        for nid in [&pos_id, &sampler_id, &decode_id] {
            panel_node_labels.insert(nid.clone(), label.clone());
        }

        let ref_slices: Vec<(&str, f64)> = panel_refs
            .iter()
            .map(|(id, w)| (id.as_str(), *w))
            .collect();
        nodes.insert(
            snapref_id.clone(),
            build_snapref_moss_node(
                &base_model_node,
                0,
                "12",
                &ref_slices,
                panel_strength,
                panel_fidelity,
                panel_bg,
                &format!("MOSS Panel {} SnapRef ({})", i + 1, panel.id),
            ),
        );
        nodes.insert(
            slg_id.clone(),
            build_moss_slg_node(
                &snapref_id,
                0,
                &format!("MOSS Panel {} SLG ({})", i + 1, panel.id),
            ),
        );
        nodes.insert(
            pos_id.clone(),
            json!({
                "inputs": { "text": effective_prompt, "clip": [base_clip_node, base_clip_slot] },
                "class_type": "CLIPTextEncode",
                "_meta": { "title": format!("MOSS Panel {} Positive ({})", i + 1, panel.id) }
            }),
        );
        nodes.insert(
            neg_id.clone(),
            json!({
                "inputs": { "text": panel_negative, "clip": [base_clip_node, base_clip_slot] },
                "class_type": "CLIPTextEncode",
                "_meta": { "title": format!("MOSS Panel {} Negative ({})", i + 1, panel.id) }
            }),
        );
        nodes.insert(
            latent_id.clone(),
            json!({
                "inputs": { "width": panel_w, "height": panel_h, "batch_size": 1 },
                "class_type": "EmptyFlux2LatentImage",
                "_meta": { "title": format!("MOSS Panel {} Latent", i + 1) }
            }),
        );
        nodes.insert(
            sampler_id.clone(),
            json!({
                "inputs": {
                    "seed": common.seed.saturating_add((i as i64) * 101),
                    "steps": panel_steps,
                    "cfg": 4.0,
                    "sampler_name": "euler",
                    "scheduler": "simple",
                    "denoise": 1.0,
                    "model": [slg_id, 0],
                    "positive": [pos_id, 0],
                    "negative": [neg_id, 0],
                    "latent_image": [latent_id, 0]
                },
                "class_type": "KSampler",
                "_meta": { "title": format!("MOSS Panel {} Sampler", i + 1) }
            }),
        );
        nodes.insert(
            decode_id.clone(),
            json!({
                "inputs": { "samples": [sampler_id, 0], "vae": ["12", 0] },
                "class_type": "VAEDecode",
                "_meta": { "title": format!("MOSS Panel {} Decode", i + 1) }
            }),
        );

        if panel.id == "body_front" {
            body_front_decode_id = Some(decode_id.clone());
        } else if panel.id == "face_front" || panel.id == "expr_neutral" {
            face_front_decode_id = Some(decode_id.clone());
        }

        panel_image_nodes[i] = Some(decode_id);
    }

    let panel_image_nodes: Vec<String> = panel_image_nodes
        .into_iter()
        .map(|o| o.expect("all MOSS character sheet panels decoded"))
        .collect();

    // 4. Direct panel PreviewImage outputs + Stitch frames into final Character Sheet
    let expected_panels =
        attach_cs_preview_nodes(&mut nodes, &panels, &panel_image_nodes, &panel_dims);
    let (final_image_node, sheet_width, sheet_height, body_face_blur_rects) =
        build_cs_stitch_network(&mut nodes, params.layout, &panel_image_nodes, &panel_dims);

    // 5. SaveImage (node "13")
    nodes.insert(
        "13".to_string(),
        json!({
            "inputs": {
                "filename_prefix": "XAXiX_MossMix_CharacterSheet",
                "images": [final_image_node, 0]
            },
            "class_type": "SaveImage",
            "_meta": { "title": "Save Character Sheet (MOSS)" }
        }),
    );

    CharacterSheetWorkflowOutput {
        graph: Value::Object(nodes),
        expected_panels,
        body_face_blur_rects,
        panel_node_labels,
        effective_loras: user_moss_loras,
        sheet_width,
        sheet_height,
        vram_tier: vram_tier.to_string(),
    }
}

/// Compiles prompt, layout geometry, artifact protections, and auto-selects profile LoRAs
pub fn compile_character_sheet(params: &CharacterSheetParams) -> CharacterSheetSpec {
    let (width, height) = params.layout.dimensions();
    let mut loras: Vec<LoraSlot> = Vec::new();
    let mut missing_loras: Vec<MissingLoraInfo> = Vec::new();

    // 1. Auto-LoRA selection based on layout and reference presence (no hidden always-on injection)
    let char_refs = collect_char_refs(params);
    let char_ref_count = char_refs.len();
    let has_char_ref = char_ref_count > 0;
    let has_outfit_ref = params.outfit_ref.as_ref().map(|s| !s.trim().is_empty()).unwrap_or(false);

    let use_4view_trigger = if params.layout == LayoutPreset::Basic4 && has_char_ref {
        if is_lora_available(LORA_4VIEW_NAME, &params.available_loras)
            || is_lora_available(LORA_4VIEW_ID, &params.available_loras)
        {
            loras.push(LoraSlot::new(LORA_4VIEW_NAME, 0.95));
            true
        } else {
            missing_loras.push(MissingLoraInfo {
                id: LORA_4VIEW_ID.to_string(),
                name: "Character Design 4-View Edit".to_string(),
                filename: LORA_4VIEW_NAME.to_string(),
                download_url: LORA_4VIEW_URL.to_string(),
            });
            false
        }
    } else {
        // For Standard5, Head6, or Basic4 text-only
        if is_lora_available(LORA_SHEET_DESIGN_NAME, &params.available_loras)
            || is_lora_available(LORA_SHEET_DESIGN_ID, &params.available_loras)
        {
            loras.push(LoraSlot::new(LORA_SHEET_DESIGN_NAME, 0.90));
        } else if is_lora_available(LORA_SHEET_FULLBODY_NAME, &params.available_loras)
            || is_lora_available(LORA_SHEET_FULLBODY_ID, &params.available_loras)
        {
            loras.push(LoraSlot::new(LORA_SHEET_FULLBODY_NAME, 0.85));
        } else {
            missing_loras.push(MissingLoraInfo {
                id: LORA_SHEET_DESIGN_ID.to_string(),
                name: "Character Design Sheet".to_string(),
                filename: LORA_SHEET_DESIGN_NAME.to_string(),
                download_url: LORA_SHEET_DESIGN_URL.to_string(),
            });
        }
        false
    };

    // Outfit transfer LoRA if outfit reference is provided
    if has_outfit_ref {
        if is_lora_available(LORA_OUTFIT_NAME, &params.available_loras)
            || is_lora_available(LORA_OUTFIT_ID, &params.available_loras)
        {
            loras.push(LoraSlot::new(LORA_OUTFIT_NAME, 0.95));
        } else {
            missing_loras.push(MissingLoraInfo {
                id: LORA_OUTFIT_ID.to_string(),
                name: "Krea 2 Outfit Transfer".to_string(),
                filename: LORA_OUTFIT_NAME.to_string(),
                download_url: LORA_OUTFIT_URL.to_string(),
            });
        }
    }

    // 3. Compile prompt components with natural panel descriptions and artifact protections
    let char_figure_phrase = format_figure_list(char_ref_count);
    let multi_angle_suffix = if char_ref_count > 1 {
        format!(
            " Preserve exact facial identity, profile, and proportions of the character from {char_figure_phrase}."
        )
    } else if char_ref_count == 1 {
        " Preserve the exact identity of the character in Figure 1.".to_string()
    } else {
        String::new()
    };

    let layout_prompt = match params.layout {
        LayoutPreset::Basic4 => {
            if use_4view_trigger {
                format!(
                    "Convert the character in {char_figure_phrase} into a 4-view turnaround: from left to right, full-body front view, full-body side view, full-body back view, and a close-up facial shot. Pure white background.{multi_angle_suffix}"
                )
            } else {
                format!(
                    "character turnaround model sheet: from left to right, full-body front view, full-body side profile view, full-body back rear view, and close-up face portrait of the same character on a single sheet, pure solid white background, uniform character height, identical anatomy proportions across all views, clean white margins between panels.{multi_angle_suffix}"
                )
            }
        }
        LayoutPreset::Standard5 => {
            format!(
                "character model turnaround sheet: on the left side, two portraits showing front face view and three-quarter view; on the right side, three full-body views showing front view, side profile view, and rear back view of the same character on a single sheet, pure solid white studio background, consistent lighting, uniform height and identical anatomy proportions across all views, clean white margins.{multi_angle_suffix}"
            )
        }
        LayoutPreset::Head6 => {
            format!(
                "head turnaround model sheet arranged in a clean 3x2 grid of 6 separate bust portraits with equal spacing and no overlapping heads on a pure solid white studio background: top-left front-facing neutral face view; top-center three-quarter angle view; top-right left side profile view; bottom-left right side profile view; bottom-center rear back of head view showing only hair and back of neck; bottom-right close-up natural smiling portrait, identical facial features, uniform scale, sharp detailed eyes, natural skin texture, consistent studio lighting.{multi_angle_suffix}"
            )
        }
        LayoutPreset::Outfit4 => {
            format!(
                "headless outfit and full-body turnaround sheet cropped cleanly at the base of the neck: front view, three-quarter view, side profile view, and rear back view on a pure solid white background, uniform proportions and footwear.{multi_angle_suffix}"
            )
        }
    };

    let clothing_prompt = match params.clothing_mode {
        ClothingMode::Clothed => {
            if has_outfit_ref {
                let outfit_fig = char_ref_count + 1;
                format!(
                    "transfer the outfit from Figure {outfit_fig} reference clothing into all views, consistent clothing and fabric textures across every angle"
                )
            } else {
                "consistent clothing styling, colors, and textures across all views".to_string()
            }
        }
        ClothingMode::NoClothing => {
            "uncensored natural surface anatomy, natural nude body, realistic skin textures, accurate human proportions, uncensored full-body anatomy without clothing across all views".to_string()
        }
    };

    let style_prompt = match params.style {
        StylePreset::AsReference => {
            if has_char_ref {
                "matching the exact visual style, realistic natural skin texture, sharp detailed eyes, and lighting of the reference character"
            } else {
                "photorealistic, candid portrait photography, highly detailed skin texture, 8k resolution"
            }
        }
        StylePreset::Photorealism => {
            "photorealistic, candid portrait photography, smooth natural clean skin, natural studio lighting"
        }
        StylePreset::Anime => {
            "anime aesthetic, clean cel-shading, vibrant colors, expressive anime character design, crisp linework"
        }
        StylePreset::ThreeD => {
            "high-end 3D digital sculpt, octane render, unreal engine 5 render, clean 3D character asset, subsurface scattering"
        }
    };

    let user_desc = params.prompt.trim();
    let compiled_prompt = if user_desc.is_empty() {
        format!("{layout_prompt} {clothing_prompt}, {style_prompt}, pure solid white background, clean white margins, studio lighting, sharp focus, identical proportions.")
    } else {
        format!("{layout_prompt} Character features: {user_desc}. {clothing_prompt}, {style_prompt}, pure solid white background, clean white margins, studio lighting, sharp focus, identical proportions.")
    };

    CharacterSheetSpec {
        compiled_prompt,
        negative_prompt: DEFAULT_CS_NEGATIVE_PROMPT.to_string(),
        width,
        height,
        loras,
        hires_fix: false,
        missing_loras,
    }
}

/// Builds a complete ComfyUI API workflow JSON for the character sheet.
/// Delegates to the unified FLUX.2 klein 9B frame-by-frame / layout builder.
pub fn build_character_sheet_workflow(
    params: &CharacterSheetParams,
    common_overrides: Option<CommonGenParams>,
) -> Value {
    let common = common_overrides.unwrap_or_default();
    let mut ref_images: Vec<String> = Vec::new();
    if let Some(cr) = &params.char_ref {
        let trimmed = cr.trim();
        if !trimmed.is_empty() {
            ref_images.push(trimmed.to_string());
        }
    }
    for cr in &params.char_refs {
        let trimmed = cr.trim();
        if !trimmed.is_empty() && !ref_images.iter().any(|x| x == trimmed) {
            ref_images.push(trimmed.to_string());
        }
    }
    if let Some(orr) = &params.outfit_ref {
        let trimmed = orr.trim();
        if !trimmed.is_empty() && !ref_images.iter().any(|x| x == trimmed) {
            ref_images.push(trimmed.to_string());
        }
    }
    build_frame_by_frame_character_sheet_workflow(
        params,
        &common,
        FLUX2_KLEIN_UNET,
        FLUX2_KLEIN_CLIP,
        &ref_images,
    )
}

fn format_qwen21_image_tags(count: usize) -> String {
    match count {
        0 | 1 => "<image1>".to_string(),
        2 => "<image1> and <image2>".to_string(),
        _ => {
            let mut parts: Vec<String> = (1..count).map(|i| format!("<image{i}>")).collect();
            parts.push(format!("and <image{count}>"));
            parts.join(", ")
        }
    }
}

/// Translates panel prompts produced by `compile_character_sheet_panels_with_neg`
/// from Klein `image N` syntax into native Qwen-Image-2.1 `<imageN>` tags,
/// accounting for dynamic slot shifts (e.g. truncating `char_refs` to 1 on non-neutral expressions)
/// and stripping Klein-only `, HMNSFW` trigger tokens.
pub fn adapt_cs_prompt_for_qwen21(
    raw: &str,
    orig_char_count: usize,
    actual_char_count: usize,
    outfit_idx: Option<usize>,
) -> String {
    let mut s = raw.to_string();
    let char_tags = format_qwen21_image_tags(actual_char_count);
    // 1. Replace multi-image lists first to avoid partial substring collisions.
    s = s.replace("image 1, image 2, and image 3", &char_tags);
    s = s.replace("image 1 and image 2", &char_tags);
    // 2. Replace outfit slot (`image {orig_char_count + 1}`) with its actual `<image{outfit_idx}>`.
    if let Some(o_idx) = outfit_idx {
        let orig_outfit = orig_char_count + 1;
        s = s.replace(&format!("image {orig_outfit}"), &format!("<image{o_idx}>"));
    }
    // 3. Replace remaining `image 1` references with `<image1>`.
    s = s.replace("image 1", "<image1>");
    // 4. Strip Klein-only HMNSFW trigger.
    s = s.replace(", HMNSFW", "").replace("HMNSFW", "");
    s.trim().to_string()
}

/// Frame-by-frame Character Sheet workflow for `Qwen-Image-2.1` (NSFW Omni + 8-step Turbo LoRA),
/// using native `TextEncodeQwenImage21` (`images.image_1..image_N`, max 6 <= 10),
/// `QwenImage21Cache(device="auto", dtype="default")`, per-panel `ModelSamplingFlux` in Turbo mode,
/// safe branch isolation without genital LoRAs for `face_*` / `expr_*` / `body_back`,
/// and native `ImageStitch` assembly.
pub fn build_qwen21_frame_by_frame_character_sheet_workflow(
    params: &CharacterSheetParams,
    common: &CommonGenParams,
    qwen_unet: &str,
    qwen_clip: &str,
    qwen_vae: &str,
    reference_images: &[String],
) -> Value {
    build_qwen21_frame_by_frame_character_sheet_workflow_v2(
        params,
        common,
        qwen_unet,
        qwen_clip,
        qwen_vae,
        reference_images,
    )
    .graph
}

/// Frame-by-frame Character Sheet workflow for `Qwen-Image-2.1` (NSFW Omni + 8-step Turbo LoRA),
/// using native `TextEncodeQwenImage21`, `QwenImage21Cache` (max 2 branches),
/// enhanced visual reference chaining (`body_side` + `body_front` -> `body_back`),
/// single-pass text-only generation, `PreviewImage` direct panels, and compact 16:9 grids.
pub fn build_qwen21_frame_by_frame_character_sheet_workflow_v2(
    params: &CharacterSheetParams,
    common: &CommonGenParams,
    qwen_unet: &str,
    qwen_clip: &str,
    qwen_vae: &str,
    reference_images: &[String],
) -> CharacterSheetWorkflowOutput {
    let mut nodes = serde_json::Map::new();
    let eff_unet = if qwen_unet.trim().is_empty() {
        QWEN21_UNET
    } else {
        qwen_unet
    };
    let eff_clip = if qwen_clip.trim().is_empty() {
        QWEN21_CLIP_INT8
    } else {
        qwen_clip
    };
    let eff_vae = if qwen_vae.trim().is_empty() {
        QWEN21_VAE
    } else {
        qwen_vae
    };

    let vram_tier = resolve_cs_vram_tier(params.vram_gb);
    let max_refs_per_panel: usize = if vram_tier == "low_8_10gb" || (vram_tier == "mid_12gb" && params.is_amd) {
        3
    } else {
        4
    };

    let (steps, cfg, sampler, scheduler, base_neg_text) = resolve_qwen21_sampling_params(common);
    let is_turbo = steps <= 12;
    let is_draft = steps <= 5;
    let encode_resolution: u32 = if is_draft
        || vram_tier == "low_8_10gb"
        || (vram_tier == "mid_12gb" && params.is_amd)
    {
        768
    } else if vram_tier == "mid_12gb" {
        896
    } else {
        1024
    };

    let raw_common_neg = common.negative_prompt.as_deref().unwrap_or("");
    let panels = compile_character_sheet_panels_with_neg_and_engine(params, raw_common_neg, true);
    let suppress_nipples = wants_no_nipples(params, raw_common_neg);

    let mut effective_negative = base_neg_text;
    if suppress_nipples && !effective_negative.to_lowercase().contains("nipple") {
        if !effective_negative.trim().is_empty() {
            effective_negative.push_str(", ");
        } else {
            effective_negative.clear();
        }
        effective_negative.push_str("nipples, areolas");
    }

    // Separate character refs (up to 3) from outfit_ref (ONLY when Clothed; ignored on NoClothing).
    let mut char_ref_files = collect_char_refs(params);
    let has_any_outfit_param = params
        .outfit_ref
        .as_deref()
        .map(|s| !s.trim().is_empty())
        .unwrap_or(false);
    let outfit_ref_file: Option<String> = if params.clothing_mode == ClothingMode::Clothed {
        params
            .outfit_ref
            .as_deref()
            .map(str::trim)
            .filter(|s| !s.is_empty())
            .map(str::to_string)
    } else {
        None
    };
    if char_ref_files.is_empty() && !has_any_outfit_param && !reference_images.is_empty() {
        char_ref_files = reference_images
            .iter()
            .map(|s| s.trim())
            .filter(|s| !s.is_empty())
            .take(3)
            .map(str::to_string)
            .collect();
    }
    let orig_char_count = char_ref_files.len();
    let need_anchor = char_ref_files.is_empty() && outfit_ref_file.is_none();

    // 1. Shared Qwen-Image-2.1 loaders
    nodes.insert("10".to_string(), build_unet_loader(eff_unet));
    nodes.insert("11".to_string(), build_qwen21_clip_loader(eff_clip));
    nodes.insert(
        "12".to_string(),
        json!({
            "inputs": { "vae_name": eff_vae },
            "class_type": "VAELoader",
            "_meta": { "title": "Load Qwen-Image-2.1 64-ch VAE" }
        }),
    );

    let model_after_turbo: &str = if is_turbo {
        nodes.insert(
            "19".to_string(),
            json!({
                "inputs": {
                    "model": ["10", 0],
                    "lora_name": QWEN21_TURBO_8STEP_LORA,
                    "strength_model": 1.0
                },
                "class_type": "LoraLoaderModelOnly",
                "_meta": { "title": "Qwen-Image-2.1 8-Step Turbo LoRA" }
            }),
        );
        "19"
    } else {
        "10"
    };

    // LoRA isolation (max 2 QwenImage21Cache branches: Main "20" и Safe "22"):
    // - Clothed: отсечь ВСЕ анатомические/NSFW LoRA; consistency=0.65, outfit-swap=0.75
    // - NoClothing:
    //   * Main ("20"): penisV01 (0.60, male/trans) или femaledVaginus (0.60, female) + consistency=0.35
    //   * Safe ("22"): ZERO анатомических/NSFW LoRA + consistency=0.50 (для face_*, expr_*, body_back, и body_side у female)
    let mut raw_loras = filter_single_panel_loras(&filter_qwen21_loras(&common.selected_loras));
    if params.clothing_mode == ClothingMode::Clothed {
        raw_loras.retain(|l| !is_anatomical_or_nsfw_cs_lora(&l.name));
    }
    let want_consist = !need_anchor
        && matches!(params.style, StylePreset::AsReference | StylePreset::Photorealism)
        && !raw_loras
            .iter()
            .any(|l| l.name.to_lowercase().contains("consistency"))
        && is_lora_available(QWEN21_LORA_CONSISTENCY, &params.available_loras);

    let resolved_gender = resolve_cs_gender(params);
    if params.clothing_mode == ClothingMode::Clothed {
        if want_consist {
            raw_loras.push(LoraSlot::new(QWEN21_LORA_CONSISTENCY, 0.65));
        }
        if outfit_ref_file.is_some()
            && !raw_loras.iter().any(|l| {
                let low = l.name.to_lowercase();
                low.contains("outfit-swap") || low.contains("outfit_swap")
            })
            && is_lora_available(QWEN21_LORA_OUTFIT_SWAP, &params.available_loras)
        {
            raw_loras.push(LoraSlot::new(QWEN21_LORA_OUTFIT_SWAP, 0.75));
        }
    } else {
        if want_consist {
            raw_loras.push(LoraSlot::new(QWEN21_LORA_CONSISTENCY, 0.35));
        } else {
            for l in &mut raw_loras {
                if l.name.to_lowercase().contains("consistency") {
                    l.weight = l.weight.min(0.35);
                }
            }
        }
        match resolved_gender {
            Some("male") | Some("trans") => {
                if !raw_loras
                    .iter()
                    .any(|l| l.name.to_lowercase().contains("penisv01"))
                    && is_lora_available(QWEN21_LORA_PENIS, &params.available_loras)
                {
                    raw_loras.push(LoraSlot::new(QWEN21_LORA_PENIS, 0.60));
                }
            }
            Some("female") => {
                if !raw_loras
                    .iter()
                    .any(|l| l.name.to_lowercase().contains("femaledvaginus"))
                    && is_lora_available(QWEN21_LORA_FEMALE_NSFW, &params.available_loras)
                {
                    raw_loras.push(LoraSlot::new(QWEN21_LORA_FEMALE_NSFW, 0.60));
                }
            }
            _ => {}
        }
    }
    let panel_loras = filter_qwen21_loras(&raw_loras);

    let (model_after_loras, clip_node, clip_slot): (&str, &str, u32) = if !panel_loras.is_empty() {
        nodes.insert(
            "18".to_string(),
            build_power_lora_loader(model_after_turbo, "11", &panel_loras),
        );
        ("18", "18", 1)
    } else {
        (model_after_turbo, "11", 0)
    };

    nodes.insert(
        "20".to_string(),
        json!({
            "inputs": {
                "model": [model_after_loras, 0],
                "device": "auto",
                "dtype": "default"
            },
            "class_type": "QwenImage21Cache",
            "_meta": { "title": "Qwen-Image-2.1 Prefix KV-Cache (Main)" }
        }),
    );
    let main_cached_model = "20";

    let safe_loras: Vec<LoraSlot> = panel_loras
        .iter()
        .filter(|l| {
            let low = l.name.to_lowercase();
            !is_anatomical_or_nsfw_cs_lora(&l.name)
                && !(params.clothing_mode == ClothingMode::Clothed
                    && (low.contains("outfit-swap") || low.contains("outfit_swap")))
        })
        .map(|l| {
            let mut c = l.clone();
            if params.clothing_mode == ClothingMode::NoClothing
                && c.name.to_lowercase().contains("consistency")
            {
                c.weight = c.weight.max(0.50).min(0.65);
            }
            c
        })
        .collect();
    let (safe_cached_model, safe_clip_node, safe_clip_slot): (&str, &str, u32) =
        if safe_loras != panel_loras {
            let (safe_model_after_loras, s_clip_node, s_clip_slot) = if !safe_loras.is_empty() {
                nodes.insert(
                    "17".to_string(),
                    build_power_lora_loader(model_after_turbo, "11", &safe_loras),
                );
                ("17", "17", 1)
            } else {
                (model_after_turbo, "11", 0)
            };
            nodes.insert(
                "22".to_string(),
                json!({
                    "inputs": {
                        "model": [safe_model_after_loras, 0],
                        "device": "auto",
                        "dtype": "default"
                    },
                    "class_type": "QwenImage21Cache",
                    "_meta": { "title": "Qwen-Image-2.1 Prefix KV-Cache (Safe)" }
                }),
            );
            ("22", s_clip_node, s_clip_slot)
        } else {
            (main_cached_model, clip_node, clip_slot)
        };

    // 2. Load reference images (в text-only `need_anchor == true` референсов 0, первый ракурс рендерится один раз без дубля)
    let mut char_ref_nodes: Vec<String> = Vec::new();
    let mut outfit_ref_node: Option<String> = None;
    if !need_anchor {
        for (j, ref_img) in char_ref_files.iter().take(3).enumerate() {
            let load_id = format!("{}", 101 + j);
            nodes.insert(
                load_id.clone(),
                json!({
                    "inputs": { "image": ref_img },
                    "class_type": "LoadImage",
                    "_meta": { "title": format!("Qwen 2.1 Character Reference {}", j + 1) }
                }),
            );
            char_ref_nodes.push(load_id);
        }
        if let Some(ref outfit_img) = outfit_ref_file {
            nodes.insert(
                "104".to_string(),
                json!({
                    "inputs": { "image": outfit_img },
                    "class_type": "LoadImage",
                    "_meta": { "title": "Qwen 2.1 Outfit Reference" }
                }),
            );
            outfit_ref_node = Some("104".to_string());
        }
    }

    // 3. Per-panel Qwen-Image-2.1 generation (`base = 200 + i * 40`)
    let exec_order = compute_cs_exec_order(&panels);
    let (pw, ph, bw, bh) = resolve_cs_panel_dims(params.layout, params.vram_gb, is_draft, true);
    let panel_dims: Vec<(u32, u32)> = panels
        .iter()
        .map(|p| {
            let (rw, rh) = if p.id.starts_with("face_") || p.id.starts_with("expr_") {
                (pw, ph)
            } else {
                (bw, bh)
            };
            (align_qwen21_dimension(rw), align_qwen21_dimension(rh))
        })
        .collect();

    let mut panel_image_nodes: Vec<Option<String>> = vec![None; panels.len()];
    let mut panel_node_labels = std::collections::HashMap::new();
    let mut face_front_image_id: Option<String> = None;
    let mut face_profile_left_image_id: Option<String> = None;
    let mut body_front_image_id: Option<String> = None;
    let mut body_3q_image_id: Option<String> = None;
    let mut body_side_image_id: Option<String> = None;

    for i in exec_order {
        let panel = &panels[i];
        let base = 200 + i * 40;
        let encode_id = format!("{}", base);
        let latent_id = format!("{}", base + 10);
        let shift_id = format!("{}", base + 11);
        let sampler_id = format!("{}", base + 14);
        let decode_id = format!("{}", base + 15);

        let label = cs_panel_role_label_ru(&panel.id).to_string();
        for nid in [&encode_id, &shift_id, &sampler_id, &decode_id] {
            panel_node_labels.insert(nid.clone(), label.clone());
        }

        let selected_sources = select_panel_ref_sources(
            &panel.id,
            params.layout,
            params.clothing_mode == ClothingMode::Clothed,
            char_ref_nodes.len(),
            outfit_ref_node.is_some(),
            face_front_image_id.is_some(),
            face_profile_left_image_id.is_some(),
            body_front_image_id.is_some(),
            body_3q_image_id.is_some(),
            body_side_image_id.is_some(),
            vram_tier,
            max_refs_per_panel,
        );

        let mut active_sources: Vec<PanelRefSource> = Vec::new();
        let mut panel_image_refs: Vec<String> = Vec::new();
        for src in selected_sources {
            let img_opt = match src {
                PanelRefSource::UserChar(idx) => char_ref_nodes.get(idx).cloned(),
                PanelRefSource::UserOutfit => outfit_ref_node.clone(),
                PanelRefSource::FaceFront => face_front_image_id.clone(),
                PanelRefSource::FaceProfileLeft => face_profile_left_image_id.clone(),
                PanelRefSource::BodyFront => body_front_image_id.clone(),
                PanelRefSource::Body3Q => body_3q_image_id.clone(),
                PanelRefSource::BodySide => body_side_image_id.clone(),
            };
            if let Some(img_id) = img_opt {
                active_sources.push(src);
                panel_image_refs.push(img_id);
            }
        }

        let effective_prompt = build_cs_panel_effective_prompt(
            panel,
            &active_sources,
            params,
            orig_char_count,
            true,
        );

        let use_safe_branch = panel.is_rear_view
            || panel.id.starts_with("face_")
            || panel.id.starts_with("expr_")
            || (params.clothing_mode == ClothingMode::NoClothing
                && resolved_gender == Some("female")
                && panel.id == "body_side");
        let (panel_base_model, panel_clip_node, panel_clip_slot) = if use_safe_branch {
            (safe_cached_model, safe_clip_node, safe_clip_slot)
        } else {
            (main_cached_model, clip_node, clip_slot)
        };

        let (panel_w, panel_h) = panel_dims[i];

        nodes.insert(
            encode_id.clone(),
            build_qwen21_text_encode_node(
                panel_clip_node,
                panel_clip_slot,
                "12",
                &effective_prompt,
                &effective_negative,
                encode_resolution,
                &panel_image_refs,
                &format!("Panel {} Prompt ({})", i + 1, panel.id),
            ),
        );

        let panel_model: &str = if is_turbo {
            nodes.insert(
                shift_id.clone(),
                json!({
                    "inputs": {
                        "model": [panel_base_model, 0],
                        "max_shift": 0.6935483870967742,
                        "base_shift": 0.5,
                        "width": panel_w,
                        "height": panel_h
                    },
                    "class_type": "ModelSamplingFlux",
                    "_meta": { "title": format!("Panel {} Qwen 2.1 Turbo Shift", i + 1) }
                }),
            );
            &shift_id
        } else {
            panel_base_model
        };

        nodes.insert(
            latent_id.clone(),
            json!({
                "inputs": {
                    "width": panel_w,
                    "height": panel_h,
                    "batch_size": 1
                },
                "class_type": "EmptyLatentImage",
                "_meta": { "title": format!("Panel {} Qwen 2.1 Latent", i + 1) }
            }),
        );

        nodes.insert(
            sampler_id.clone(),
            json!({
                "inputs": {
                    "seed": common.seed.saturating_add((i as i64) * 101),
                    "steps": steps,
                    "cfg": cfg,
                    "sampler_name": sampler,
                    "scheduler": scheduler,
                    "denoise": 1.0,
                    "model": [panel_model, 0],
                    "positive": [encode_id, 0],
                    "negative": [encode_id, 1],
                    "latent_image": [latent_id, 0]
                },
                "class_type": "KSampler",
                "_meta": { "title": format!("Panel {} Qwen 2.1 KSampler ({steps} steps)", i + 1) }
            }),
        );

        nodes.insert(
            decode_id.clone(),
            json!({
                "inputs": { "samples": [sampler_id, 0], "vae": ["12", 0] },
                "class_type": "VAEDecode",
                "_meta": { "title": format!("Panel {} Qwen 2.1 Decode", i + 1) }
            }),
        );

        match panel.id.as_str() {
            "body_front" => body_front_image_id = Some(decode_id.clone()),
            "body_3q" => body_3q_image_id = Some(decode_id.clone()),
            "body_side" => body_side_image_id = Some(decode_id.clone()),
            "face_front" | "expr_neutral" => face_front_image_id = Some(decode_id.clone()),
            "face_profile_left" => face_profile_left_image_id = Some(decode_id.clone()),
            _ => {}
        }

        panel_image_nodes[i] = Some(decode_id);
    }

    let panel_image_nodes: Vec<String> = panel_image_nodes
        .into_iter()
        .map(|o| o.expect("all Qwen 2.1 character sheet panels decoded"))
        .collect();

    // 4. Direct panel PreviewImage outputs ("650".."659") + Stitch frames
    let expected_panels =
        attach_cs_preview_nodes(&mut nodes, &panels, &panel_image_nodes, &panel_dims);
    let (final_image_node, sheet_width, sheet_height, body_face_blur_rects) =
        build_cs_stitch_network(&mut nodes, params.layout, &panel_image_nodes, &panel_dims);

    // 5. SaveImage (node "13" for ComfyClient output collection)
    nodes.insert(
        "13".to_string(),
        json!({
            "inputs": {
                "filename_prefix": "XAXiX_Qwen21_CharacterSheet",
                "images": [final_image_node, 0]
            },
            "class_type": "SaveImage",
            "_meta": { "title": "Save Qwen 2.1 Character Sheet" }
        }),
    );

    CharacterSheetWorkflowOutput {
        graph: Value::Object(nodes),
        expected_panels,
        body_face_blur_rects,
        panel_node_labels,
        effective_loras: panel_loras,
        sheet_width,
        sheet_height,
        vram_tier: vram_tier.to_string(),
    }
}

/// Builds a frame-by-frame Character Sheet workflow using **Ideogram 4.6 Dev**
/// (native ComfyUI `0.48.2` nodes: `UNETLoader` + `CLIPLoader(type="ideogram4")` + `VAELoader`,
/// `ReferenceLatent` chaining with `ResizeImageMaskNode` aligned to 32 px, `Ideogram4Scheduler`,
/// `BasicGuider`, `KSamplerSelect(euler)`, `SamplerCustomAdvanced`, **without** `Ideogram46Snapback`).
pub fn build_ideogram46_frame_by_frame_character_sheet_workflow_v2(
    params: &CharacterSheetParams,
    common: &CommonGenParams,
    ideogram_unet: &str,
    ideogram_clip: &str,
    ideogram_vae: &str,
    reference_images: &[String],
) -> CharacterSheetWorkflowOutput {
    let mut nodes = serde_json::Map::new();
    let eff_unet = if ideogram_unet.trim().is_empty() {
        IDEOGRAM46_UNET
    } else {
        ideogram_unet
    };
    let eff_clip = if ideogram_clip.trim().is_empty() {
        QWEN21_CLIP_INT8
    } else {
        ideogram_clip
    };
    let eff_vae = if ideogram_vae.trim().is_empty() {
        FLUX2_KLEIN_VAE
    } else {
        ideogram_vae
    };

    let vram_tier = resolve_cs_vram_tier(params.vram_gb);
    let max_refs_per_panel: usize = if vram_tier == "low_8_10gb" || (vram_tier == "mid_12gb" && params.is_amd) {
        3
    } else {
        4
    };

    let panel_steps: u32 = if common.steps == 0 {
        12
    } else {
        common.steps.clamp(2, 40)
    };
    let is_draft = panel_steps <= 5;

    // Slot-neutral prompts (no <imageN> tags) for Ideogram 4.6 ReferenceLatent chaining
    let panels = compile_character_sheet_panels_with_neg_and_engine(params, "", false);

    // Separate character refs (up to 3) from outfit_ref (only when Clothed)
    let mut char_ref_files = collect_char_refs(params);
    let has_any_outfit_param = params
        .outfit_ref
        .as_deref()
        .map(|s| !s.trim().is_empty())
        .unwrap_or(false);
    let outfit_ref_file: Option<String> = if params.clothing_mode == ClothingMode::Clothed {
        params
            .outfit_ref
            .as_deref()
            .map(str::trim)
            .filter(|s| !s.is_empty())
            .map(str::to_string)
    } else {
        None
    };
    if char_ref_files.is_empty() && !has_any_outfit_param && !reference_images.is_empty() {
        char_ref_files = reference_images
            .iter()
            .map(|s| s.trim())
            .filter(|s| !s.is_empty())
            .take(3)
            .map(str::to_string)
            .collect();
    }
    let orig_char_count = char_ref_files.len();
    let need_anchor = char_ref_files.is_empty() && outfit_ref_file.is_none();

    // 1. Shared Ideogram 4.6 loaders
    nodes.insert(
        "10".to_string(),
        json!({
            "inputs": {
                "unet_name": eff_unet,
                "weight_dtype": "default"
            },
            "class_type": "UNETLoader",
            "_meta": { "title": "Load Ideogram 4.6 Dev UNet" }
        }),
    );
    nodes.insert(
        "11".to_string(),
        json!({
            "inputs": {
                "clip_name": eff_clip,
                "type": "ideogram4",
                "device": "default"
            },
            "class_type": "CLIPLoader",
            "_meta": { "title": "Load Ideogram 4.6 Text Encoder (Qwen3-VL-8B)" }
        }),
    );
    nodes.insert(
        "12".to_string(),
        json!({
            "inputs": { "vae_name": eff_vae },
            "class_type": "VAELoader",
            "_meta": { "title": "Load FLUX.2 VAE" }
        }),
    );

    // Filter compatible Ideogram 4.6 model-only LoRAs (never outpaint; drop NSFW/ALBE on Clothed)
    let mut panel_loras: Vec<LoraSlot> = Vec::new();
    let mut model_after_loras = "10".to_string();
    let mut lora_idx = 0usize;
    for slot in &common.selected_loras {
        if !slot.on || slot.weight.abs() < 1e-4 {
            continue;
        }
        let low = slot.name.to_ascii_lowercase();
        if low.contains("outpaint") {
            continue;
        }
        let is_id46 = low.contains("ideogram")
            || low.contains("ideogram46_loras")
            || low.contains("id4.6_up_lora")
            || low.contains("id46dev_")
            || low.contains("albe_v3")
            || low.contains("friendlysketch_ideogram");
        if !is_id46 {
            continue;
        }
        if params.clothing_mode == ClothingMode::Clothed && is_anatomical_or_nsfw_cs_lora(&slot.name) {
            continue;
        }
        lora_idx += 1;
        let node_id = format!("{}", 20 + lora_idx);
        nodes.insert(
            node_id.clone(),
            json!({
                "inputs": {
                    "model": [model_after_loras, 0],
                    "lora_name": slot.name,
                    "strength_model": slot.weight.clamp(-2.0, 2.0)
                },
                "class_type": "LoraLoaderModelOnly",
                "_meta": { "title": format!("Ideogram 4.6 LoRA #{lora_idx}") }
            }),
        );
        model_after_loras = node_id;
        panel_loras.push(slot.clone());
    }

    // 2. Load reference images
    let mut char_ref_nodes: Vec<String> = Vec::new();
    let mut outfit_ref_node: Option<String> = None;
    if !need_anchor {
        for (j, ref_img) in char_ref_files.iter().take(3).enumerate() {
            let load_id = format!("{}", 101 + j);
            nodes.insert(
                load_id.clone(),
                json!({
                    "inputs": { "image": ref_img },
                    "class_type": "LoadImage",
                    "_meta": { "title": format!("Ideogram 4.6 Character Reference {}", j + 1) }
                }),
            );
            char_ref_nodes.push(load_id);
        }
        if let Some(ref outfit_img) = outfit_ref_file {
            nodes.insert(
                "104".to_string(),
                json!({
                    "inputs": { "image": outfit_img },
                    "class_type": "LoadImage",
                    "_meta": { "title": "Ideogram 4.6 Outfit Reference" }
                }),
            );
            outfit_ref_node = Some("104".to_string());
        }
    }

    // 3. Per-panel Ideogram 4.6 generation (`base = 200 + i * 40`)
    let exec_order = compute_cs_exec_order(&panels);
    let (pw, ph, bw, bh) = resolve_cs_panel_dims(params.layout, params.vram_gb, is_draft, true);
    let panel_dims: Vec<(u32, u32)> = panels
        .iter()
        .map(|p| {
            let (rw, rh) = if p.id.starts_with("face_") || p.id.starts_with("expr_") {
                (pw, ph)
            } else {
                (bw, bh)
            };
            (align_qwen21_dimension(rw), align_qwen21_dimension(rh))
        })
        .collect();

    let mut panel_image_nodes: Vec<Option<String>> = vec![None; panels.len()];
    let mut panel_node_labels = std::collections::HashMap::new();
    let mut face_front_image_id: Option<String> = None;
    let mut face_profile_left_image_id: Option<String> = None;
    let mut body_front_image_id: Option<String> = None;
    let mut body_3q_image_id: Option<String> = None;
    let mut body_side_image_id: Option<String> = None;

    for i in exec_order {
        let panel = &panels[i];
        let base = 200 + i * 40;
        let encode_id = format!("{}", base);
        let latent_id = format!("{}", base + 10);
        let sched_id = format!("{}", base + 11);
        let guider_id = format!("{}", base + 12);
        let noise_id = format!("{}", base + 13);
        let sampler_id = format!("{}", base + 14);
        let decode_id = format!("{}", base + 15);
        let kselect_id = format!("{}", base + 16);

        let label = cs_panel_role_label_ru(&panel.id).to_string();
        for nid in [&encode_id, &sched_id, &sampler_id, &decode_id] {
            panel_node_labels.insert(nid.clone(), label.clone());
        }

        let selected_sources = select_panel_ref_sources(
            &panel.id,
            params.layout,
            params.clothing_mode == ClothingMode::Clothed,
            char_ref_nodes.len(),
            outfit_ref_node.is_some(),
            face_front_image_id.is_some(),
            face_profile_left_image_id.is_some(),
            body_front_image_id.is_some(),
            body_3q_image_id.is_some(),
            body_side_image_id.is_some(),
            vram_tier,
            max_refs_per_panel,
        );

        let mut active_sources: Vec<PanelRefSource> = Vec::new();
        let mut panel_image_refs: Vec<String> = Vec::new();
        for src in selected_sources {
            let img_opt = match src {
                PanelRefSource::UserChar(idx) => char_ref_nodes.get(idx).cloned(),
                PanelRefSource::UserOutfit => outfit_ref_node.clone(),
                PanelRefSource::FaceFront => face_front_image_id.clone(),
                PanelRefSource::FaceProfileLeft => face_profile_left_image_id.clone(),
                PanelRefSource::BodyFront => body_front_image_id.clone(),
                PanelRefSource::Body3Q => body_3q_image_id.clone(),
                PanelRefSource::BodySide => body_side_image_id.clone(),
            };
            if let Some(img_id) = img_opt {
                active_sources.push(src);
                panel_image_refs.push(img_id);
            }
        }

        let effective_prompt = build_cs_panel_effective_prompt(
            panel,
            &active_sources,
            params,
            orig_char_count,
            false,
        );

        let (panel_w, panel_h) = panel_dims[i];

        nodes.insert(
            encode_id.clone(),
            json!({
                "inputs": {
                    "clip": ["11", 0],
                    "text": effective_prompt
                },
                "class_type": "CLIPTextEncode",
                "_meta": { "title": format!("Panel {} Ideogram 4.6 Prompt ({})", i + 1, panel.id) }
            }),
        );

        // Chain ReferenceLatent for each panel reference (auto-downscaled to 1.0 MP, multiple of 32)
        let mut cond_node = encode_id.clone();
        for (k, ref_img_node) in panel_image_refs.iter().take(4).enumerate() {
            let resize_id = format!("{}", base + 1 + k * 2);
            let vae_enc_id = format!("{}", base + 2 + k * 2);
            let ref_lat_id = format!("{}", base + 20 + k);
            nodes.insert(
                resize_id.clone(),
                json!({
                    "inputs": {
                        "input": [ref_img_node, 0],
                        "resize_type": "scale total pixels",
                        "resize_type.megapixels": 1.0,
                        "resize_type.multiple_of": 32,
                        "scale_method": "lanczos"
                    },
                    "class_type": "ResizeImageMaskNode",
                    "_meta": { "title": format!("Panel {} Ref {} Resize (32px)", i + 1, k + 1) }
                }),
            );
            nodes.insert(
                vae_enc_id.clone(),
                json!({
                    "inputs": {
                        "pixels": [resize_id, 0],
                        "vae": ["12", 0]
                    },
                    "class_type": "VAEEncode",
                    "_meta": { "title": format!("Panel {} Ref {} VAEEncode", i + 1, k + 1) }
                }),
            );
            nodes.insert(
                ref_lat_id.clone(),
                json!({
                    "inputs": {
                        "conditioning": [cond_node, 0],
                        "latent": [vae_enc_id, 0]
                    },
                    "class_type": "ReferenceLatent",
                    "_meta": { "title": format!("Panel {} ReferenceLatent {}", i + 1, k + 1) }
                }),
            );
            cond_node = ref_lat_id;
        }

        nodes.insert(
            latent_id.clone(),
            json!({
                "inputs": {
                    "width": panel_w,
                    "height": panel_h,
                    "batch_size": 1
                },
                "class_type": "EmptyFlux2LatentImage",
                "_meta": { "title": format!("Panel {} Ideogram 4.6 Latent", i + 1) }
            }),
        );
        nodes.insert(
            sched_id.clone(),
            json!({
                "inputs": {
                    "steps": panel_steps,
                    "width": panel_w,
                    "height": panel_h,
                    "mu": 1.25,
                    "std": 2.25,
                    "alpha": 0.25
                },
                "class_type": "Ideogram4Scheduler",
                "_meta": { "title": format!("Panel {} Ideogram4Scheduler ({panel_steps} steps)", i + 1) }
            }),
        );
        nodes.insert(
            guider_id.clone(),
            json!({
                "inputs": {
                    "model": [model_after_loras, 0],
                    "conditioning": [cond_node, 0]
                },
                "class_type": "BasicGuider",
                "_meta": { "title": format!("Panel {} BasicGuider", i + 1) }
            }),
        );
        nodes.insert(
            noise_id.clone(),
            json!({
                "inputs": {
                    "noise_seed": common.seed.saturating_add((i as i64) * 101)
                },
                "class_type": "RandomNoise",
                "_meta": { "title": format!("Panel {} Noise", i + 1) }
            }),
        );
        nodes.insert(
            kselect_id.clone(),
            json!({
                "inputs": { "sampler_name": "euler" },
                "class_type": "KSamplerSelect",
                "_meta": { "title": format!("Panel {} Sampler (euler)", i + 1) }
            }),
        );
        nodes.insert(
            sampler_id.clone(),
            json!({
                "inputs": {
                    "noise": [noise_id, 0],
                    "guider": [guider_id, 0],
                    "sampler": [kselect_id, 0],
                    "sigmas": [sched_id, 0],
                    "latent_image": [latent_id, 0]
                },
                "class_type": "SamplerCustomAdvanced",
                "_meta": { "title": format!("Panel {} Ideogram 4.6 Sampler", i + 1) }
            }),
        );
        if common.tiled_vae {
            nodes.insert(
                decode_id.clone(),
                json!({
                    "inputs": {
                        "samples": [sampler_id, 0],
                        "vae": ["12", 0],
                        "tile_size": 512,
                        "overlap": 64,
                        "temporal_size": 64,
                        "temporal_overlap": 8
                    },
                    "class_type": "VAEDecodeTiled",
                    "_meta": { "title": format!("Panel {} Ideogram 4.6 Decode Tiled", i + 1) }
                }),
            );
        } else {
            nodes.insert(
                decode_id.clone(),
                json!({
                    "inputs": { "samples": [sampler_id, 0], "vae": ["12", 0] },
                    "class_type": "VAEDecode",
                    "_meta": { "title": format!("Panel {} Ideogram 4.6 Decode", i + 1) }
                }),
            );
        }

        match panel.id.as_str() {
            "body_front" => body_front_image_id = Some(decode_id.clone()),
            "body_3q" => body_3q_image_id = Some(decode_id.clone()),
            "body_side" => body_side_image_id = Some(decode_id.clone()),
            "face_front" | "expr_neutral" => face_front_image_id = Some(decode_id.clone()),
            "face_profile_left" => face_profile_left_image_id = Some(decode_id.clone()),
            _ => {}
        }

        panel_image_nodes[i] = Some(decode_id);
    }

    let panel_image_nodes: Vec<String> = panel_image_nodes
        .into_iter()
        .map(|o| o.expect("all Ideogram 4.6 character sheet panels decoded"))
        .collect();

    // 4. Direct panel PreviewImage outputs ("650".."659") + Stitch frames
    let expected_panels =
        attach_cs_preview_nodes(&mut nodes, &panels, &panel_image_nodes, &panel_dims);
    let (final_image_node, sheet_width, sheet_height, body_face_blur_rects) =
        build_cs_stitch_network(&mut nodes, params.layout, &panel_image_nodes, &panel_dims);

    // 5. SaveImage (node "13")
    nodes.insert(
        "13".to_string(),
        json!({
            "inputs": {
                "filename_prefix": "XAXiX_Ideogram46_CharSheet",
                "images": [final_image_node, 0]
            },
            "class_type": "SaveImage",
            "_meta": { "title": "Save Ideogram 4.6 Character Sheet" }
        }),
    );

    CharacterSheetWorkflowOutput {
        graph: Value::Object(nodes),
        expected_panels,
        body_face_blur_rects,
        panel_node_labels,
        effective_loras: panel_loras,
        sheet_width,
        sheet_height,
        vram_tier: vram_tier.to_string(),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_basic_4_with_char_ref_clothed() {
        let params = CharacterSheetParams {
            layout: LayoutPreset::Basic4,
            clothing_mode: ClothingMode::Clothed,
            style: StylePreset::Photorealism,
            prompt: "Athletic 24-year-old cyberpunk girl with silver short hair".to_string(),
            char_ref: Some("character_ref_123.png".to_string()),
            char_refs: Vec::new(),
            outfit_ref: None,
            available_loras: vec![LORA_4VIEW_NAME.to_string()],
            ..Default::default()
        };

        let spec = compile_character_sheet(&params);
        assert_eq!(spec.width, 1792);
        assert_eq!(spec.height, 768);
        assert!(spec.missing_loras.is_empty());

        // Check 4-view trigger word from registry is used when available
        assert!(spec.compiled_prompt.contains("Convert the character in Figure 1 into a 4-view turnaround"));
        assert!(spec.compiled_prompt.contains("Pure white background"));
        assert!(spec.compiled_prompt.contains("Athletic 24-year-old cyberpunk girl"));
        assert!(spec.compiled_prompt.contains("consistent clothing styling"));

        // Check LoRAs: strictly profile 4-view LoRA, no hidden always-on injection
        assert_eq!(spec.loras.len(), 1);
        assert_eq!(spec.loras[0].name, LORA_4VIEW_NAME);

        // Negative prompt artifact protection
        assert!(spec.negative_prompt.contains("labels"));
        assert!(spec.negative_prompt.contains("borders"));
        assert!(spec.negative_prompt.contains("watermark"));
    }

    #[test]
    fn test_standard_5_no_clothing() {
        let params = CharacterSheetParams {
            layout: LayoutPreset::Standard5,
            clothing_mode: ClothingMode::NoClothing,
            style: StylePreset::Photorealism,
            prompt: "Muscular fantasy warrior, detailed anatomy".to_string(),
            char_ref: None,
            char_refs: Vec::new(),
            outfit_ref: None,
            available_loras: vec![LORA_SHEET_DESIGN_NAME.to_string()],
            ..Default::default()
        };

        let spec = compile_character_sheet(&params);
        assert_eq!(spec.width, 1920);
        assert_eq!(spec.height, 768);
        assert!(spec.missing_loras.is_empty());

        // Check 5 views description
        assert!(spec.compiled_prompt.contains("on the left side, two portraits"));
        assert!(spec.compiled_prompt.contains("on the right side, three full-body views"));

        // Check anatomy instructions (FLUX.2 klein 9B + SNOFS)
        assert!(spec.compiled_prompt.contains("uncensored natural surface anatomy"));

        // Check LoRA selection
        assert!(spec.loras.iter().any(|l| l.name == LORA_SHEET_DESIGN_NAME));
    }

    #[test]
    fn test_head_6_clothed() {
        let params = CharacterSheetParams {
            layout: LayoutPreset::Head6,
            clothing_mode: ClothingMode::Clothed,
            style: StylePreset::Anime,
            prompt: "Sci-fi android with glowing blue eyes".to_string(),
            char_ref: None,
            char_refs: Vec::new(),
            outfit_ref: None,
            available_loras: vec![LORA_SHEET_FULLBODY_NAME.to_string()],
            ..Default::default()
        };

        let spec = compile_character_sheet(&params);
        assert_eq!(spec.width, 1536);
        assert_eq!(spec.height, 1024);
        assert!(spec.missing_loras.is_empty());

        // Check 3x2 grid description
        assert!(spec.compiled_prompt.contains("3x2 grid"));
        assert!(spec.compiled_prompt.contains("anime aesthetic"));

        // Fallback to FullBody character sheet helper
        assert!(spec.loras.iter().any(|l| l.name == LORA_SHEET_FULLBODY_NAME));
    }

    #[test]
    fn test_outfit_ref_triggers_outfit_lora() {
        let params = CharacterSheetParams {
            layout: LayoutPreset::Basic4,
            clothing_mode: ClothingMode::Clothed,
            style: StylePreset::AsReference,
            prompt: "Heroine".to_string(),
            char_ref: Some("heroine.png".to_string()),
            char_refs: Vec::new(),
            outfit_ref: Some("leather_armor.png".to_string()),
            available_loras: vec![
                LORA_4VIEW_NAME.to_string(),
                LORA_OUTFIT_NAME.to_string(),
            ],
            ..Default::default()
        };

        let spec = compile_character_sheet(&params);
        assert!(spec.loras.iter().any(|l| l.name == LORA_OUTFIT_NAME));
        assert!(spec.compiled_prompt.contains("transfer the outfit from Figure 2 reference clothing"));
    }

    #[test]
    fn test_missing_loras_graceful_fallback() {
        let params = CharacterSheetParams {
            layout: LayoutPreset::Basic4,
            clothing_mode: ClothingMode::Clothed,
            style: StylePreset::Photorealism,
            prompt: "Detective".to_string(),
            char_ref: Some("detective.png".to_string()),
            char_refs: Vec::new(),
            outfit_ref: Some("trenchcoat.png".to_string()),
            available_loras: Vec::new(), // No LoRAs available in workspace
            ..Default::default()
        };

        let spec = compile_character_sheet(&params);
        // No hidden always-on LoRAs injected when available_loras is empty
        assert!(spec.loras.is_empty());
        // Missing LoRAs flagged for 1-click download
        assert_eq!(spec.missing_loras.len(), 2);
        assert!(spec.missing_loras.iter().any(|m| m.id == LORA_4VIEW_ID));
        assert!(spec.missing_loras.iter().any(|m| m.id == LORA_OUTFIT_ID));

        // Prompt still compiles cleanly with natural description fallback
        assert!(spec.compiled_prompt.contains("character turnaround model sheet"));
    }

    #[test]
    fn test_build_character_sheet_workflow_graph_validity() {
        let params = CharacterSheetParams {
            layout: LayoutPreset::Basic4,
            clothing_mode: ClothingMode::Clothed,
            style: StylePreset::Photorealism,
            prompt: "Warrior".to_string(),
            char_ref: Some("char.png".to_string()),
            char_refs: Vec::new(),
            outfit_ref: Some("armor.png".to_string()),
            available_loras: vec![LORA_4VIEW_NAME.to_string()],
            ..Default::default()
        };

        let graph = build_character_sheet_workflow(&params, None);
        let obj = graph.as_object().expect("graph must be object");

        // Nodes 101 (char_ref), 104 (outfit_ref) must exist and be connected
        assert!(obj.contains_key("101"));
        assert!(obj.contains_key("104"));
        assert!(obj.contains_key("120")); // VAEEncode char_ref
        assert!(obj.contains_key("123")); // VAEEncode outfit_ref
        assert!(obj.contains_key("210")); // Panel 1 FLUX latent
        assert!(obj.contains_key("13"));  // SaveImage
    }

    #[test]
    fn test_build_character_sheet_workflow_respects_override_loras() {
        let params = CharacterSheetParams {
            layout: LayoutPreset::Basic4,
            clothing_mode: ClothingMode::NoClothing,
            style: StylePreset::Photorealism,
            prompt: "Warrior".to_string(),
            char_ref: Some("char.png".to_string()),
            char_refs: Vec::new(),
            outfit_ref: None,
            available_loras: vec![SNOFS_KLEIN_9B_LORA.to_string()],
            ..Default::default()
        };

        // 1. UI selected LoRAs preserved and SNOFS attached for NoClothing
        let overrides = CommonGenParams {
            selected_loras: vec![
                LoraSlot::new("Krea2_HMNSFW_AIO.safetensors", 0.9), // excluded!
                LoraSlot::new("klein_slider_anime.safetensors", 0.8),
            ],
            ..Default::default()
        };
        let graph = build_character_sheet_workflow(&params, Some(overrides));
        let lora_inputs = &graph["18"]["inputs"];
        assert_eq!(lora_inputs["lora_1"]["lora"], SNOFS_KLEIN_9B_LORA);
        assert_eq!(lora_inputs["lora_2"]["lora"], "klein_slider_anime.safetensors");
        assert!(lora_inputs.get("lora_3").is_none());

        // 2. When loraMode === "off" (empty selected_loras & empty available_loras), 0 LoRAs go to ComfyUI
        let off_params = CharacterSheetParams {
            available_loras: Vec::new(),
            ..params
        };
        let off_overrides = CommonGenParams {
            selected_loras: Vec::new(),
            ..Default::default()
        };
        let off_graph = build_character_sheet_workflow(&off_params, Some(off_overrides));
        assert!(off_graph.get("18").is_none());
    }

    #[test]
    fn test_multi_angle_char_refs_numbering() {
        let params = CharacterSheetParams {
            layout: LayoutPreset::Head6,
            clothing_mode: ClothingMode::Clothed,
            style: StylePreset::AsReference,
            background: BackgroundPreset::White,
            prompt: String::new(),
            char_ref: Some("front.png".to_string()),
            char_refs: vec![
                "front.png".to_string(), // duplicate ignored
                "three_quarter.png".to_string(),
                "profile.png".to_string(),
            ],
            outfit_ref: Some("dress.png".to_string()),
            available_loras: Vec::new(),
            ..Default::default()
        };

        let collected = collect_char_refs(&params);
        assert_eq!(collected, vec!["front.png", "three_quarter.png", "profile.png"]);

        let spec = compile_character_sheet(&params);
        assert!(spec.compiled_prompt.contains("Figure 1, Figure 2, Figure 3"));
        assert!(spec.compiled_prompt.contains("transfer the outfit from Figure 4 reference clothing"));
    }

    #[test]
    fn test_frame_by_frame_character_sheet_with_refs_and_snofs() {
        let params = CharacterSheetParams {
            layout: LayoutPreset::Head6,
            clothing_mode: ClothingMode::NoClothing,
            style: StylePreset::AsReference,
            prompt: "woman in studio".to_string(),
            char_ref: Some("front.png".to_string()),
            char_refs: vec!["front.png".to_string(), "profile.png".to_string()],
            outfit_ref: None,
            available_loras: vec![SNOFS_KLEIN_9B_LORA.to_string()],
            expressions_mode: false,
            gender: None,
            ..Default::default()
        };
        let common = CommonGenParams {
            steps: 8,
            cfg: 1.0,
            seed: 42,
            model_filename: "flux-2-klein-9b-Q8_0.gguf".to_string(),
            image_engine: Some("flux2_klein_9b".to_string()),
            selected_loras: vec![
                LoraSlot::new(LORA_4VIEW_NAME, 0.9),
                LoraSlot::new("klein_slider_anime.safetensors", 0.7),
            ],
            ..Default::default()
        };

        let graph = build_frame_by_frame_character_sheet_workflow(
            &params,
            &common,
            "flux-2-klein-9b-Q8_0.gguf",
            "flux2-klein-9b-uncensored-text-encoder-q5_k_m.gguf",
            &["front.png".to_string(), "profile.png".to_string()],
        );
        let obj = graph.as_object().unwrap();

        assert_eq!(obj["10"]["class_type"], "UnetLoaderGGUF");
        assert_eq!(obj["18"]["class_type"], "Power Lora Loader (rgthree)");
        assert_eq!(obj["18"]["inputs"]["lora_1"]["lora"], SNOFS_KLEIN_9B_LORA);
        assert_eq!(obj["18"]["inputs"]["lora_2"]["lora"], "klein_slider_anime.safetensors");
        // Safe branch "19" for face_*/expr_* in NoClothing excludes SNOFS
        assert_eq!(obj["19"]["class_type"], "Power Lora Loader (rgthree)");
        assert!(!obj["19"].to_string().contains("snofs"));
        assert!(obj.contains_key("214")); // Panel 0 FLUX sampler (base 200 + 14)
        assert!(obj.contains_key("414")); // Panel 5 FLUX sampler (base 400 + 14)
        assert_eq!(obj["650"]["class_type"], "PreviewImage");
        assert_eq!(obj["655"]["class_type"], "PreviewImage");
        assert_eq!(obj["600"]["class_type"], "ImageStitch");
        assert_eq!(obj["604"]["class_type"], "ImageStitch");
        assert_eq!(obj["604"]["inputs"]["direction"], "down");
        assert_eq!(obj["13"]["class_type"], "SaveImage");
        assert_eq!(obj["13"]["inputs"]["images"], json!(["604", 0]));
    }

    #[test]
    fn test_frame_by_frame_text_only_anchor_and_expressions() {
        let params = CharacterSheetParams {
            layout: LayoutPreset::Head6,
            expressions_mode: true,
            prompt: "young woman with red bob haircut".to_string(),
            ..Default::default()
        };
        let panels = compile_character_sheet_panels(&params);
        assert_eq!(panels.len(), 6);
        assert_eq!(panels[0].id, "expr_neutral");
        assert_eq!(panels[5].id, "expr_fear");

        let common = CommonGenParams {
            steps: 8,
            selected_loras: vec![
                LoraSlot::new(LORA_4VIEW_NAME, 0.9),
                LoraSlot::new("RealismSlider-v1.safetensors", 0.8),
                LoraSlot::new("klein_slider_detail.safetensors", 0.6),
            ],
            ..Default::default()
        };
        let graph = build_frame_by_frame_character_sheet_workflow(
            &params,
            &common,
            "flux-2-klein-9b-Q6_K.gguf",
            "flux2-klein-9b-uncensored-text-encoder-q5_k_m.gguf",
            &[],
        );
        let obj = graph.as_object().unwrap();
        // Text-only uses FLUX.2 klein 9B anchor portrait (node 28 SamplerCustomAdvanced) -> VAEEncode (node 120)
        assert_eq!(obj["28"]["class_type"], "SamplerCustomAdvanced");
        assert_eq!(obj["120"]["inputs"]["pixels"], json!(["29", 0]));
        // Krea2 LoRAs filtered out, Klein 9B LoRA preserved
        assert_eq!(obj["18"]["inputs"]["lora_1"]["lora"], "klein_slider_detail.safetensors");
        assert!(obj["18"]["inputs"].get("lora_2").is_none());
        assert_eq!(obj["211"]["inputs"]["steps"], 6);
    }

    #[test]
    fn test_frame_by_frame_basic4_chains_body_front_and_side_without_face_in_back() {
        let params = CharacterSheetParams {
            layout: LayoutPreset::Basic4,
            char_ref: Some("front.png".to_string()),
            char_refs: vec!["front.png".to_string(), "three_quarter.png".to_string()],
            ..Default::default()
        };

        let common = CommonGenParams {
            steps: 8,
            seed: 42,
            ..Default::default()
        };
        let graph = build_frame_by_frame_character_sheet_workflow(
            &params,
            &common,
            "flux-2-klein-9b-Q6_K.gguf",
            "flux2-klein-9b-uncensored-text-encoder-q5_k_m.gguf",
            &["front.png".to_string(), "three_quarter.png".to_string()],
        );
        let obj = graph.as_object().unwrap();

        // Uses FLUX.2 "image 1" reference syntax (not "Figure 1")
        let p0_prompt = obj["200"]["inputs"]["text"].as_str().unwrap();
        assert!(p0_prompt.contains("image 1"));
        assert!(!p0_prompt.contains("Figure 1"));
        assert_eq!(obj["211"]["inputs"]["steps"], 6);

        // Panel 0 (body_front, base=200) chains face_front sampler output ["334", 0]
        assert_eq!(obj["202"]["class_type"], "ReferenceLatent");
        assert_eq!(obj["202"]["inputs"]["latent"], json!(["334", 0]));

        // Panel 1 (body_side, base=240) chains body_front ["214", 0] + face_front ["334", 0]
        assert_eq!(obj["241"]["class_type"], "ReferenceLatent");
        assert_eq!(obj["241"]["inputs"]["latent"], json!(["214", 0]));
        assert_eq!(obj["242"]["class_type"], "ReferenceLatent");
        assert_eq!(obj["242"]["inputs"]["latent"], json!(["334", 0]));

        // Panel 2 (body_back, base=280) MUST chain ONLY [body_front "214", body_side "254"] — NO face_front "334"!
        assert_eq!(obj["281"]["inputs"]["latent"], json!(["214", 0]));
        assert_eq!(obj["282"]["inputs"]["latent"], json!(["254", 0]));
        assert!(obj.get("283").is_none(), "body_back must NOT chain face_front");
        let back_prompt = obj["280"]["inputs"]["text"].as_str().unwrap();
        assert!(back_prompt.contains("STRICT 180-DEGREE REAR BACK VIEW ONLY"));
        assert!(!back_prompt.contains("facial hair"));
        assert!(!back_prompt.contains("sharp eyes"));

        // Final stitch feeds node "13" SaveImage directly from FLUX decode "335" (panel 3 face_front)
        assert_eq!(obj["602"]["inputs"]["image2"], json!(["335", 0]));
        assert_eq!(obj["13"]["inputs"]["images"], json!(["602", 0]));
    }

    #[test]
    fn test_character_sheet_empty_loras_wires_clip_to_node_11() {
        let params = CharacterSheetParams {
            layout: LayoutPreset::Basic4,
            clothing_mode: ClothingMode::Clothed,
            style: StylePreset::AsReference,
            char_ref: Some("front.png".to_string()),
            ..Default::default()
        };
        let common = CommonGenParams {
            selected_loras: vec![],
            seed: 99,
            ..Default::default()
        };
        let graph = build_frame_by_frame_character_sheet_workflow(
            &params,
            &common,
            "flux-2-klein-9b-Q8_0.gguf",
            "flux2-klein-9b-uncensored-text-encoder-q5_k_m.gguf",
            &["front.png".to_string()],
        );
        let obj = graph.as_object().unwrap();

        assert!(!obj.contains_key("18"));
        assert_eq!(obj["130"]["inputs"]["clip"], json!(["11", 0]));
        assert_eq!(obj["200"]["inputs"]["clip"], json!(["11", 0]));
        assert_eq!(obj["240"]["inputs"]["clip"], json!(["11", 0]));
        assert_eq!(obj["280"]["inputs"]["clip"], json!(["11", 0]));
        assert_eq!(obj["320"]["inputs"]["clip"], json!(["11", 0]));
        assert_eq!(obj["213"]["inputs"]["model"], json!(["10", 0]));
    }

    #[test]
    fn test_male_no_clothing_character_sheet_attaches_penis_lora_and_prompt() {
        let params = CharacterSheetParams {
            layout: LayoutPreset::Basic4,
            clothing_mode: ClothingMode::NoClothing,
            style: StylePreset::AsReference,
            prompt: String::new(),
            gender: Some("male".to_string()),
            char_ref: Some("front.png".to_string()),
            available_loras: vec![
                SNOFS_KLEIN_9B_LORA.to_string(),
                LORA_GENERAL_PENIS_NAME.to_string(),
            ],
            ..Default::default()
        };
        let common = CommonGenParams {
            seed: 77,
            ..Default::default()
        };
        let graph = build_frame_by_frame_character_sheet_workflow(
            &params,
            &common,
            "flux-2-klein-9b-Q8_0.gguf",
            "flux2-klein-9b-uncensored-text-encoder-q5_k_m.gguf",
            &["front.png".to_string()],
        );
        let obj = graph.as_object().unwrap();

        let p0 = obj["200"]["inputs"]["text"].as_str().unwrap();
        assert!(p0.contains("visible male genitalia"));
        assert!(p0.contains("flaccid penis"));
        assert!(p0.contains("bare feet"));
        assert!(!p0.contains("to shoes"));

        // Rear view (body_back = node 280) MUST NOT mention penis/testicles and uses rear_nude_branch ("20")
        let p_back = obj["280"]["inputs"]["text"].as_str().unwrap();
        assert!(!p_back.contains("penis"));
        assert!(!p_back.contains("testicles"));
        assert!(p_back.contains("natural smooth buttocks"));
        assert_eq!(obj["293"]["inputs"]["model"], json!(["20", 0]));
        assert!(!obj["20"].to_string().contains("GeneralPenis"));
        assert!(obj["20"].to_string().contains(SNOFS_KLEIN_9B_LORA));

        // Face front (node 320 -> guider 333) uses safe_branch ("19" if UI LoRAs present, or clean base "10") with ZERO SNOFS and ZERO GeneralPenis
        assert!(
            obj["333"]["inputs"]["model"] == json!(["19", 0])
                || obj["333"]["inputs"]["model"] == json!(["10", 0]),
            "face_front guider must use safe/base branch, got {:?}",
            obj["333"]["inputs"]["model"]
        );
        assert!(!obj.contains_key("19") || !obj["19"].to_string().contains("snofs"));
        assert!(!obj.contains_key("19") || !obj["19"].to_string().contains("GeneralPenis"));

        let loader_inputs = obj["18"]["inputs"].to_string();
        assert!(loader_inputs.contains(SNOFS_KLEIN_9B_LORA));
        assert!(loader_inputs.contains(LORA_GENERAL_PENIS_NAME));

        let trans_params = CharacterSheetParams {
            gender: Some("trans".to_string()),
            ..params
        };
        let trans_graph = build_frame_by_frame_character_sheet_workflow(
            &trans_params,
            &common,
            "flux-2-klein-9b-Q8_0.gguf",
            "flux2-klein-9b-uncensored-text-encoder-q5_k_m.gguf",
            &["front.png".to_string()],
        );
        let trans_p0 = trans_graph["200"]["inputs"]["text"].as_str().unwrap();
        assert!(trans_p0.contains("exposed breasts"));
        assert!(trans_p0.contains("flaccid penis"));
        assert!(trans_graph["18"]["inputs"].to_string().contains(LORA_GENERAL_PENIS_NAME));
    }

    #[test]
    fn test_character_sheet_nag_only_with_explicit_negative_and_no_nipples() {
        // Without negative prompt, NoClothing does NOT force NAGuidance
        let clean_nude = CharacterSheetParams {
            layout: LayoutPreset::Basic4,
            clothing_mode: ClothingMode::NoClothing,
            style: StylePreset::AsReference,
            gender: Some("female".to_string()),
            char_ref: Some("front.png".to_string()),
            ..Default::default()
        };
        let g_no_nag = build_frame_by_frame_character_sheet_workflow(
            &clean_nude,
            &CommonGenParams::default(),
            "flux-2-klein-9b-Q8_0.gguf",
            "flux2-klein-9b-uncensored-text-encoder-q5_k_m.gguf",
            &["front.png".to_string()],
        );
        assert!(g_no_nag.get("41").is_none(), "NAGuidance must NOT be forced when user negative is empty");

        let params = CharacterSheetParams {
            layout: LayoutPreset::Basic4,
            clothing_mode: ClothingMode::NoClothing,
            style: StylePreset::AsReference,
            prompt: "very skinny slender body".to_string(),
            gender: Some("female".to_string()),
            char_ref: Some("front.png".to_string()),
            available_loras: vec![SNOFS_KLEIN_9B_LORA.to_string()],
            ..Default::default()
        };
        let common = CommonGenParams {
            negative_prompt: Some("nipples, areolas".to_string()),
            nag_strength: Some("strict".to_string()),
            seed: 55,
            ..Default::default()
        };
        let graph = build_frame_by_frame_character_sheet_workflow(
            &params,
            &common,
            "flux-2-klein-9b-Q8_0.gguf",
            "flux2-klein-9b-uncensored-text-encoder-q5_k_m.gguf",
            &["front.png".to_string()],
        );
        let obj = graph.as_object().unwrap();

        let p0 = obj["200"]["inputs"]["text"].as_str().unwrap();
        assert!(!p0.contains("visible nipples"));
        assert!(p0.contains("smooth featureless doll-like chest"));

        // NAGuidance node "41" attached with strict scale <= 4.5 and textual negative "130"
        assert_eq!(obj["41"]["class_type"], "NAGuidance");
        assert_eq!(obj["41"]["inputs"]["nag_scale"], 4.5);
        let neg_text = obj["130"]["inputs"]["text"].as_str().unwrap();
        assert!(neg_text.contains("nipples, areolas"));
        assert_eq!(obj["213"]["inputs"]["model"], json!(["41", 0]));
        assert_eq!(obj["213"]["inputs"]["negative"], json!(["130", 0]));
    }

    #[test]
    fn test_head6_no_clothing_face_back_chains_profile_without_eye_or_beard_tokens() {
        let params = CharacterSheetParams {
            prompt: "man with ponytail".to_string(),
            layout: LayoutPreset::Head6,
            clothing_mode: ClothingMode::NoClothing,
            style: StylePreset::Anime,
            gender: Some("male".to_string()),
            char_ref: Some("front.png".to_string()),
            ..Default::default()
        };
        let common = CommonGenParams {
            seed: 99,
            ..Default::default()
        };
        let graph = build_frame_by_frame_character_sheet_workflow(
            &params,
            &common,
            "flux-2-klein-9b-Q8_0.gguf",
            "flux2-klein-9b-uncensored-text-encoder-q5_k_m.gguf",
            &["front.png".to_string()],
        );
        let obj = graph.as_object().unwrap();

        // Panel 5 (index 5 => base 400) is face_back: head_clothing, chains face_profile_left (254) + face_front (214)
        let face_back_prompt = obj["400"]["inputs"]["text"].as_str().unwrap();
        assert!(face_back_prompt.contains("completely naked bare shoulders"));
        assert!(!face_back_prompt.contains("natural smooth buttocks"));
        assert!(!face_back_prompt.contains("eye color"));
        assert!(!face_back_prompt.contains("facial hair"));

        assert_eq!(obj["401"]["class_type"], "ReferenceLatent");
        assert_eq!(obj["401"]["inputs"]["latent"], json!(["254", 0]));
        assert_eq!(obj["402"]["class_type"], "ReferenceLatent");
        assert_eq!(obj["402"]["inputs"]["latent"], json!(["214", 0]));
    }

    #[test]
    fn test_character_sheet_draft_halves_panel_resolution() {
        let params = CharacterSheetParams {
            layout: LayoutPreset::Head6,
            char_ref: Some("front.png".to_string()),
            ..Default::default()
        };
        let draft_common = CommonGenParams {
            steps: 4,
            seed: 10,
            ..Default::default()
        };
        let graph = build_frame_by_frame_character_sheet_workflow(
            &params,
            &draft_common,
            "flux-2-klein-9b-Q8_0.gguf",
            "flux2-klein-9b-uncensored-text-encoder-q5_k_m.gguf",
            &["front.png".to_string()],
        );
        let obj = graph.as_object().unwrap();

        // Head6 draft => 448x512 @ 4 steps, ref scale 0.5 MP
        assert_eq!(obj["110"]["inputs"]["megapixels"], 0.5);
        assert_eq!(obj["210"]["inputs"]["width"], 448);
        assert_eq!(obj["210"]["inputs"]["height"], 512);
        assert_eq!(obj["211"]["inputs"]["steps"], 4);

        let full_common = CommonGenParams {
            steps: 6,
            seed: 10,
            ..Default::default()
        };
        let full_graph = build_frame_by_frame_character_sheet_workflow(
            &params,
            &full_common,
            "flux-2-klein-9b-Q8_0.gguf",
            "flux2-klein-9b-uncensored-text-encoder-q5_k_m.gguf",
            &["front.png".to_string()],
        );
        assert_eq!(full_graph["110"]["inputs"]["megapixels"], 1.0);
        assert_eq!(full_graph["210"]["inputs"]["width"], 768);
        assert_eq!(full_graph["210"]["inputs"]["height"], 896);
        assert_eq!(full_graph["211"]["inputs"]["steps"], 6);
    }

    #[test]
    fn test_moss_character_sheet_chains_face_and_body_with_max_4_refs() {
        let params = CharacterSheetParams {
            layout: LayoutPreset::Basic4,
            clothing_mode: ClothingMode::Clothed,
            style: StylePreset::Photorealism,
            prompt: "athletic man in black tank top and dark jeans".to_string(),
            char_ref: Some("ref_front.png".to_string()),
            char_refs: vec!["ref_34.png".to_string(), "ref_side.png".to_string()],
            ..Default::default()
        };
        let common = CommonGenParams {
            steps: 24,
            cfg: 4.0,
            seed: 555,
            model_filename: MOSS_PORNMASTER_UNET.to_string(),
            image_engine: Some("moss_mix".to_string()),
            ..Default::default()
        };
        let refs = vec![
            "ref_front.png".to_string(),
            "ref_34.png".to_string(),
            "ref_side.png".to_string(),
        ];
        let graph = build_frame_by_frame_character_sheet_workflow(
            &params,
            &common,
            MOSS_PORNMASTER_UNET,
            MOSS_CLIP_UNCENSORED,
            &refs,
        );
        let obj = graph.as_object().unwrap();
        assert_eq!(obj["10"]["class_type"], "UNETLoader");
        assert_eq!(obj["11"]["class_type"], "CLIPLoader");
        assert_eq!(obj["11"]["inputs"]["type"], "moss_image");
        // Panel 1 (body_side, base = 240)
        assert_eq!(obj["240"]["class_type"], "CLIPTextEncode");
        assert_eq!(obj["242"]["class_type"], "SnapRefMossAdvanced");
        assert_eq!(obj["242"]["inputs"]["adapter"], crate::workflows_image::MOSS_SNAPREF_ADAPTER);
        assert_eq!(obj["242"]["inputs"]["image_1"], json!(["211", 0]));
        assert_eq!(obj["242"]["inputs"]["image_2"], json!(["101", 0]));
        assert_eq!(obj["243"]["class_type"], "SkipLayerGuidanceDiTSimple");
        assert_eq!(obj["250"]["inputs"]["scheduler"], "simple");
        let back_prompt = obj["280"]["inputs"]["text"].as_str().unwrap_or("");
        assert!(!back_prompt.contains("Match the exact face"), "body_back must not ask to match face: {back_prompt}");
        assert_eq!(obj["13"]["inputs"]["filename_prefix"], "XAXiX_MossMix_CharacterSheet");
    }

    #[test]
    fn test_qwen21_basic4_chaining_tags_and_turbo_nodes() {
        let params = CharacterSheetParams {
            layout: LayoutPreset::Basic4,
            clothing_mode: ClothingMode::Clothed,
            style: StylePreset::Photorealism,
            prompt: "athletic woman with red wavy hair".to_string(),
            char_ref: Some("ref_front.png".to_string()),
            char_refs: vec!["ref_34.png".to_string()],
            outfit_ref: Some("jacket_outfit.png".to_string()),
            available_loras: vec![
                QWEN21_LORA_CONSISTENCY.to_string(),
                QWEN21_LORA_OUTFIT_SWAP.to_string(),
            ],
            gender: Some("female".to_string()),
            ..Default::default()
        };
        let common = CommonGenParams {
            steps: 8,
            cfg: 1.0,
            seed: 42,
            model_filename: QWEN21_UNET.to_string(),
            image_engine: Some("qwen_21".to_string()),
            ..Default::default()
        };
        let refs = vec![
            "ref_front.png".to_string(),
            "ref_34.png".to_string(),
            "jacket_outfit.png".to_string(),
        ];
        let out = build_frame_by_frame_character_sheet_workflow_v2(
            &params,
            &common,
            QWEN21_UNET,
            QWEN21_CLIP_INT8,
            &refs,
        );
        let obj = out.graph.as_object().unwrap();

        assert_eq!(obj["10"]["class_type"], "UNETLoader");
        assert_eq!(obj["11"]["class_type"], "CLIPLoader");
        assert_eq!(obj["11"]["inputs"]["type"], "qwen_image");
        assert_eq!(obj["12"]["inputs"]["vae_name"], QWEN21_VAE);
        assert_eq!(obj["19"]["class_type"], "LoraLoaderModelOnly");
        assert_eq!(obj["19"]["inputs"]["lora_name"], QWEN21_TURBO_8STEP_LORA);
        assert_eq!(obj["18"]["class_type"], "Power Lora Loader (rgthree)");
        assert_eq!(obj["20"]["class_type"], "QwenImage21Cache");

        assert_eq!(obj["101"]["inputs"]["image"], "ref_front.png");
        assert_eq!(obj["102"]["inputs"]["image"], "ref_34.png");
        assert_eq!(obj["104"]["inputs"]["image"], "jacket_outfit.png");

        // Panel 1 (body_side, base = 240): [BodyFront(215), FaceFront(335), UserOutfit(104)]
        assert_eq!(obj["240"]["class_type"], "TextEncodeQwenImage21");
        assert_eq!(obj["240"]["inputs"]["images.image_1"], json!(["215", 0]));
        assert_eq!(obj["240"]["inputs"]["images.image_2"], json!(["335", 0]));
        assert_eq!(obj["240"]["inputs"]["images.image_3"], json!(["104", 0]));
        assert!(obj["240"]["inputs"].get("images.image_4").is_none());

        let side_prompt = obj["240"]["inputs"]["prompt"].as_str().unwrap();
        assert!(side_prompt.contains("<image1>"), "body_front chain tag missing: {side_prompt}");
        assert!(side_prompt.contains("<image2>"), "face_front chain tag missing: {side_prompt}");
        assert!(!side_prompt.contains("HMNSFW"), "must not contain HMNSFW: {side_prompt}");
        assert!(!side_prompt.contains("Figure 1"), "must not contain Figure 1: {side_prompt}");

        // Panel 2 (body_back, base = 280): [BodyFront(215), BodySide(255), UserOutfit(104)] — NO face_front(335)!
        assert_eq!(obj["280"]["inputs"]["images.image_1"], json!(["215", 0]));
        assert_eq!(obj["280"]["inputs"]["images.image_2"], json!(["255", 0]));
        assert_eq!(obj["280"]["inputs"]["images.image_3"], json!(["104", 0]));
        assert!(obj["280"]["inputs"].get("images.image_4").is_none());

        // Per-panel ModelSamplingFlux in Turbo mode (base + 11) with compact Qwen HD Basic4 dims (544x1216 / 736x1216)
        assert_eq!(obj["211"]["class_type"], "ModelSamplingFlux");
        assert_eq!(obj["251"]["class_type"], "ModelSamplingFlux");
        assert_eq!(obj["291"]["class_type"], "ModelSamplingFlux");
        assert_eq!(obj["331"]["class_type"], "ModelSamplingFlux");
        assert_eq!(obj["251"]["inputs"]["width"], 544);
        assert_eq!(obj["251"]["inputs"]["height"], 1216);
        assert_eq!(obj["331"]["inputs"]["width"], 736);
        assert_eq!(obj["331"]["inputs"]["height"], 1216);

        // PreviewImage "650".."653" + Stitch & SaveImage
        assert_eq!(out.expected_panels.len(), 4);
        assert_eq!(obj["650"]["class_type"], "PreviewImage");
        assert_eq!(obj["653"]["class_type"], "PreviewImage");
        assert_eq!(obj["600"]["class_type"], "ImageStitch");
        assert_eq!(obj["602"]["class_type"], "ImageStitch");
        assert_eq!(obj["13"]["class_type"], "SaveImage");
        assert_eq!(obj["13"]["inputs"]["filename_prefix"], "XAXiX_Qwen21_CharacterSheet");
    }

    #[test]
    fn test_qwen21_draft_optimum_and_quality_modes_resolutions_mult32() {
        let params = CharacterSheetParams {
            layout: LayoutPreset::Head6,
            clothing_mode: ClothingMode::Clothed,
            style: StylePreset::Photorealism,
            char_ref: Some("front.png".to_string()),
            ..Default::default()
        };

        // Draft mode (4 steps): Turbo ON, resolution=768, 448x512
        let draft_common = CommonGenParams {
            steps: 4,
            seed: 10,
            image_engine: Some("qwen_21".to_string()),
            ..Default::default()
        };
        let draft_graph = build_qwen21_frame_by_frame_character_sheet_workflow(
            &params,
            &draft_common,
            QWEN21_UNET,
            QWEN21_CLIP_INT8,
            QWEN21_VAE,
            &["front.png".to_string()],
        );
        let d_obj = draft_graph.as_object().unwrap();
        assert_eq!(d_obj["19"]["class_type"], "LoraLoaderModelOnly");
        assert_eq!(d_obj["211"]["class_type"], "ModelSamplingFlux");
        assert_eq!(d_obj["200"]["inputs"]["resolution"], 768);
        assert_eq!(d_obj["210"]["inputs"]["width"], 448);
        assert_eq!(d_obj["210"]["inputs"]["height"], 512);
        assert_eq!(d_obj["214"]["inputs"]["steps"], 4);
        assert_eq!(d_obj["214"]["inputs"]["cfg"], 1.0);

        // Optimum mode (8 steps): Turbo ON, resolution=1024, 768x896
        let opt_common = CommonGenParams {
            steps: 8,
            seed: 10,
            image_engine: Some("qwen_21".to_string()),
            ..Default::default()
        };
        let opt_graph = build_qwen21_frame_by_frame_character_sheet_workflow(
            &params,
            &opt_common,
            QWEN21_UNET,
            QWEN21_CLIP_INT8,
            QWEN21_VAE,
            &["front.png".to_string()],
        );
        let o_obj = opt_graph.as_object().unwrap();
        assert_eq!(o_obj["19"]["class_type"], "LoraLoaderModelOnly");
        assert_eq!(o_obj["211"]["class_type"], "ModelSamplingFlux");
        assert_eq!(o_obj["200"]["inputs"]["resolution"], 1024);
        assert_eq!(o_obj["210"]["inputs"]["width"], 768);
        assert_eq!(o_obj["210"]["inputs"]["height"], 896);
        assert_eq!(o_obj["214"]["inputs"]["steps"], 8);

        // Quality mode (20 steps): Turbo OFF, ModelSamplingFlux OFF, cfg=3.0
        let qual_common = CommonGenParams {
            steps: 20,
            cfg: 1.0,
            sampler: String::new(),
            seed: 10,
            image_engine: Some("qwen_21".to_string()),
            ..Default::default()
        };
        let qual_graph = build_qwen21_frame_by_frame_character_sheet_workflow(
            &params,
            &qual_common,
            QWEN21_UNET,
            QWEN21_CLIP_INT8,
            QWEN21_VAE,
            &["front.png".to_string()],
        );
        let q_obj = qual_graph.as_object().unwrap();
        assert!(q_obj.get("19").is_none());
        assert!(q_obj.get("211").is_none());
        assert_eq!(q_obj["200"]["inputs"]["resolution"], 1024);
        assert_eq!(q_obj["214"]["inputs"]["steps"], 20);
        assert_eq!(q_obj["214"]["inputs"]["cfg"], 1.0);

        for graph_obj in [d_obj, o_obj, q_obj] {
            for node in graph_obj.values() {
                if node["class_type"] == "EmptyLatentImage" {
                    let w = node["inputs"]["width"].as_u64().unwrap();
                    let h = node["inputs"]["height"].as_u64().unwrap();
                    assert_eq!(w % 32, 0, "width {w} not multiple of 32");
                    assert_eq!(h % 32, 0, "height {h} not multiple of 32");
                }
            }
        }
    }

    #[test]
    fn test_qwen21_no_clothing_gender_loras_and_safe_branch_isolation() {
        let base_loras = vec![
            LoraSlot::new(SNOFS_KLEIN_9B_LORA, 0.7),
            LoraSlot::new(LORA_GENERAL_PENIS_NAME, 0.6),
            LoraSlot::new(LORA_OUTFIT_NAME, 0.7),
            LoraSlot::new("moss_image_edit_lora_rank_64_bf16.safetensors", 0.5),
        ];
        let available = vec![
            QWEN21_LORA_CONSISTENCY.to_string(),
            QWEN21_LORA_OUTFIT_SWAP.to_string(),
            QWEN21_LORA_PENIS.to_string(),
            QWEN21_LORA_FEMALE_NSFW.to_string(),
        ];

        for gender in ["male", "trans"] {
            let params = CharacterSheetParams {
                layout: LayoutPreset::Basic4,
                clothing_mode: ClothingMode::NoClothing,
                style: StylePreset::Photorealism,
                char_ref: Some("ref.png".to_string()),
                outfit_ref: Some("ignored_dress.png".to_string()),
                available_loras: available.clone(),
                gender: Some(gender.to_string()),
                ..Default::default()
            };
            let common = CommonGenParams {
                steps: 8,
                seed: 77,
                selected_loras: base_loras.clone(),
                image_engine: Some("qwen_21".to_string()),
                ..Default::default()
            };
            let graph = build_qwen21_frame_by_frame_character_sheet_workflow(
                &params,
                &common,
                QWEN21_UNET,
                QWEN21_CLIP_INT8,
                QWEN21_VAE,
                &["ref.png".to_string(), "ignored_dress.png".to_string()],
            );
            let obj = graph.as_object().unwrap();

            assert!(obj.get("104").is_none(), "outfit_ref must be ignored on NoClothing");
            let main_loras_str = obj["18"].to_string();
            assert!(main_loras_str.contains(QWEN21_LORA_PENIS));
            assert!(!main_loras_str.contains(QWEN21_LORA_OUTFIT_SWAP));

            assert_eq!(obj["22"]["class_type"], "QwenImage21Cache");
            let safe_loras_str = obj["17"].to_string();
            assert!(!safe_loras_str.contains(QWEN21_LORA_PENIS));

            // body_front (211) & body_side (251) -> main "20"; body_back (291) & face_front (331) -> safe "22"
            assert_eq!(obj["211"]["inputs"]["model"], json!(["20", 0]));
            assert_eq!(obj["251"]["inputs"]["model"], json!(["20", 0]));
            assert_eq!(obj["291"]["inputs"]["model"], json!(["22", 0]));
            assert_eq!(obj["331"]["inputs"]["model"], json!(["22", 0]));

            let body_prompt = obj["200"]["inputs"]["prompt"].as_str().unwrap();
            assert!(!body_prompt.contains("HMNSFW"));
        }

        // Female: body_front uses main "20", body_side ALSO uses safe "22" so frontal bias doesn't break profile
        let female_params = CharacterSheetParams {
            layout: LayoutPreset::Basic4,
            clothing_mode: ClothingMode::NoClothing,
            style: StylePreset::Photorealism,
            char_ref: Some("ref_f.png".to_string()),
            available_loras: available,
            gender: Some("female".to_string()),
            ..Default::default()
        };
        let common = CommonGenParams {
            steps: 8,
            seed: 88,
            selected_loras: base_loras,
            image_engine: Some("qwen_21".to_string()),
            ..Default::default()
        };
        let f_graph = build_qwen21_frame_by_frame_character_sheet_workflow(
            &female_params,
            &common,
            QWEN21_UNET,
            QWEN21_CLIP_INT8,
            QWEN21_VAE,
            &["ref_f.png".to_string()],
        );
        let f_obj = f_graph.as_object().unwrap();
        assert_eq!(f_obj["211"]["inputs"]["model"], json!(["20", 0]));
        assert_eq!(f_obj["251"]["inputs"]["model"], json!(["22", 0]));
        assert_eq!(f_obj["291"]["inputs"]["model"], json!(["22", 0]));
        assert_eq!(f_obj["331"]["inputs"]["model"], json!(["22", 0]));
    }

    #[test]
    fn test_qwen21_single_pass_text_only_and_expressions_ref_indexing() {
        // Part A: Text-only renders face_front ONCE without separate "28"/"29" anchor duplicate
        let text_only_params = CharacterSheetParams {
            layout: LayoutPreset::Basic4,
            clothing_mode: ClothingMode::NoClothing,
            style: StylePreset::Photorealism,
            prompt: "tall man with dark beard".to_string(),
            char_ref: None,
            outfit_ref: Some("ignored_coat.png".to_string()),
            gender: Some("male".to_string()),
            ..Default::default()
        };
        let common = CommonGenParams {
            steps: 8,
            seed: 123,
            image_engine: Some("qwen_21".to_string()),
            ..Default::default()
        };
        let anchor_graph = build_qwen21_frame_by_frame_character_sheet_workflow(
            &text_only_params,
            &common,
            QWEN21_UNET,
            QWEN21_CLIP_INT8,
            QWEN21_VAE,
            &["ignored_coat.png".to_string()],
        );
        let a_obj = anchor_graph.as_object().unwrap();
        assert!(a_obj.get("28").is_none(), "Qwen 2.1 text-only must not generate duplicate anchor 28");
        assert!(a_obj["320"]["inputs"].get("images.image_1").is_none(), "face_front generates once with 0 refs");
        // body_front (200) chains face_front decode "335"
        assert_eq!(a_obj["200"]["inputs"]["images.image_1"], json!(["335", 0]));
        // body_back (280) chains body_front ("215") + body_side ("255"), NOT face_front ("335")
        assert_eq!(a_obj["280"]["inputs"]["images.image_1"], json!(["215", 0]));
        assert_eq!(a_obj["280"]["inputs"]["images.image_2"], json!(["255", 0]));
        assert!(a_obj["280"]["inputs"].get("images.image_3").is_none());

        // Part B: Multi-ref Head6 expressions_mode
        let expr_params = CharacterSheetParams {
            layout: LayoutPreset::Head6,
            clothing_mode: ClothingMode::Clothed,
            style: StylePreset::Photorealism,
            prompt: "young woman with green eyes".to_string(),
            char_ref: Some("c1.png".to_string()),
            char_refs: vec!["c2.png".to_string(), "c3.png".to_string()],
            outfit_ref: Some("sweater.png".to_string()),
            expressions_mode: true,
            gender: Some("female".to_string()),
            ..Default::default()
        };
        let expr_graph = build_qwen21_frame_by_frame_character_sheet_workflow(
            &expr_params,
            &common,
            QWEN21_UNET,
            QWEN21_CLIP_INT8,
            QWEN21_VAE,
            &[
                "c1.png".to_string(),
                "c2.png".to_string(),
                "c3.png".to_string(),
                "sweater.png".to_string(),
            ],
        );
        let e_obj = expr_graph.as_object().unwrap();

        // expr_neutral (panel 0, base 200): 3 char_refs + outfit_ref => images 1..4
        assert_eq!(e_obj["200"]["inputs"]["images.image_1"], json!(["101", 0]));
        assert_eq!(e_obj["200"]["inputs"]["images.image_2"], json!(["102", 0]));
        assert_eq!(e_obj["200"]["inputs"]["images.image_3"], json!(["103", 0]));
        assert_eq!(e_obj["200"]["inputs"]["images.image_4"], json!(["104", 0]));

        // expr_joy (panel 1, base 240): 1 char_ref (101) + outfit (104 => <image2>) + expr_neutral (215 => <image3>)
        assert_eq!(e_obj["240"]["inputs"]["images.image_1"], json!(["101", 0]));
        assert_eq!(e_obj["240"]["inputs"]["images.image_2"], json!(["104", 0]));
        assert_eq!(e_obj["240"]["inputs"]["images.image_3"], json!(["215", 0]));
        assert!(e_obj["240"]["inputs"].get("images.image_4").is_none());
        let joy_prompt = e_obj["240"]["inputs"]["prompt"].as_str().unwrap();
        assert!(joy_prompt.contains("<image3>"));
        assert!(!joy_prompt.contains("<image4>"));
    }

    #[test]
    fn test_v2_vram_tiers_multiples_32_64_no_node_collision_and_bald_dna_back() {
        // 1. All VRAM tiers & both engines obey ÷64 (Klein) and ÷32 (Qwen)
        for vram in [Some(8.0), Some(12.0), Some(16.0), Some(24.0)] {
            for layout in [
                LayoutPreset::Basic4,
                LayoutPreset::Standard5,
                LayoutPreset::Head6,
                LayoutPreset::Outfit4,
            ] {
                for is_draft in [false, true] {
                    let (kpw, kph, kbw, kbh) = resolve_cs_panel_dims(layout, vram, is_draft, false);
                    assert_eq!(kpw % 64, 0);
                    assert_eq!(kph % 64, 0);
                    assert_eq!(kbw % 64, 0);
                    assert_eq!(kbh % 64, 0);

                    let (qpw, qph, qbw, qbh) = resolve_cs_panel_dims(layout, vram, is_draft, true);
                    assert_eq!(qpw % 32, 0);
                    assert_eq!(qph % 32, 0);
                    assert_eq!(qbw % 32, 0);
                    assert_eq!(qbh % 32, 0);
                }
            }
        }

        // 2. 3 char_refs + 1 outfit_ref on Klein 9B MUST NOT collide node IDs and ignores outfit in NoClothing
        let dna = crate::prompt_agent::CharacterDna {
            detected_gender: "male".to_string(),
            physique_skin: "middle-aged Caucasian man in his 40s, sturdy build".to_string(),
            face_front: "square jaw, brown eyes, thick eyebrows".to_string(),
            hair_and_head: "completely bald smooth shaved scalp with bare hairless skin across crown, temples, sides, and back nape".to_string(),
            is_bald: true,
            facial_hair: "thick dark full beard and mustache".to_string(),
            accessories_front: "dark-rimmed glasses".to_string(),
            accessories_rear: "thin glasses temple tips behind ears".to_string(),
            wardrobe_full: "green hoodie, dark jeans, black sneakers".to_string(),
            wardrobe_top: "green hoodie collar".to_string(),
            wardrobe_back: "green hoodie back with hood down, dark jeans, black sneaker heels".to_string(),
        };
        let params = CharacterSheetParams {
            layout: LayoutPreset::Standard5,
            clothing_mode: ClothingMode::Clothed,
            style: StylePreset::AsReference,
            char_ref: Some("c1.png".to_string()),
            char_refs: vec!["c2.png".to_string(), "c3.png".to_string()],
            outfit_ref: Some("o1.png".to_string()),
            vram_gb: Some(16.0),
            character_dna: Some(dna),
            ..Default::default()
        };
        let out_klein = build_frame_by_frame_character_sheet_workflow_v2(
            &params,
            &CommonGenParams::default(),
            FLUX2_KLEIN_UNET,
            FLUX2_KLEIN_CLIP,
            &["c1.png".to_string(), "c2.png".to_string(), "c3.png".to_string(), "o1.png".to_string()],
        );
        let k_obj = out_klein.graph.as_object().unwrap();
        // Guider positive on every panel points to CONDITIONING (`CLIPTextEncode` or `ReferenceLatent`), NEVER `EmptyFlux2LatentImage`
        for panel_idx in 0..5 {
            let base = 200 + panel_idx * 40;
            let guider_id = format!("{}", base + 13);
            let pos_ref = k_obj[&guider_id]["inputs"]["positive"][0].as_str().unwrap();
            let pos_class = k_obj[pos_ref]["class_type"].as_str().unwrap();
            assert!(
                pos_class == "CLIPTextEncode" || pos_class == "ReferenceLatent",
                "node collision detected at guider {guider_id}: positive={pos_ref} ({pos_class})"
            );
        }
        // Standard5 body_back (panel index 4 => base 360): explicitly contains bald scalp DNA, ZERO beard, chains body_front+body_side
        let k_back = k_obj["360"]["inputs"]["text"].as_str().unwrap();
        assert!(k_back.contains("completely bald smooth shaved scalp"), "got: {k_back}");
        assert!(!k_back.contains("full beard"), "body_back must not mention beard: {k_back}");
        // Standard5 2-tier ImageStitch: 600 is "down" (left portraits), 601-602 "right" (bodies), 603 "right"
        assert_eq!(k_obj["600"]["inputs"]["direction"], "down");
        assert_eq!(k_obj["603"]["inputs"]["direction"], "right");
        assert!(out_klein.sheet_width <= 2400 && out_klein.sheet_height <= 1300);
        assert_eq!(out_klein.body_face_blur_rects.len(), 2);

        // 3. Outfit4 preset (headless)
        let outfit4_params = CharacterSheetParams {
            layout: LayoutPreset::Outfit4,
            vram_gb: Some(12.0),
            is_amd: true,
            ..params
        };
        let out_qwen_o4 = build_qwen21_frame_by_frame_character_sheet_workflow_v2(
            &outfit4_params,
            &CommonGenParams {
                steps: 8,
                image_engine: Some("qwen_21".to_string()),
                ..Default::default()
            },
            QWEN21_UNET,
            QWEN21_CLIP_INT8,
            QWEN21_VAE,
            &["c1.png".to_string(), "o1.png".to_string()],
        );
        assert_eq!(out_qwen_o4.expected_panels.len(), 4);
        assert_eq!(out_qwen_o4.expected_panels[1].role, "body_3q");
        assert!(out_qwen_o4.expected_panels.iter().all(|p| p.headless));
        assert!(out_qwen_o4.body_face_blur_rects.is_empty());
        // 12 GB AMD uses encode_resolution=768 due to --reserve-vram 3
        assert_eq!(out_qwen_o4.graph["200"]["inputs"]["resolution"], 768);
    }

    #[test]
    fn test_layout_preset_outfit4_deserializes_from_both_aliases() {
        let a: LayoutPreset = serde_json::from_str("\"outfit4\"").unwrap();
        let b: LayoutPreset = serde_json::from_str("\"outfit_4\"").unwrap();
        assert_eq!(a, LayoutPreset::Outfit4);
        assert_eq!(b, LayoutPreset::Outfit4);
        assert_eq!(serde_json::to_string(&LayoutPreset::Outfit4).unwrap(), "\"outfit_4\"");
    }

    #[test]
    fn test_ideogram46_basic4_charsheet_chaining_and_no_snapback() {
        let params = CharacterSheetParams {
            layout: LayoutPreset::Basic4,
            clothing_mode: ClothingMode::Clothed,
            style: StylePreset::Photorealism,
            background: BackgroundPreset::White,
            char_ref: Some("hero.png".to_string()),
            vram_gb: Some(16.0),
            ..Default::default()
        };
        let common = CommonGenParams {
            prompt: "young warrior in leather jacket".to_string(),
            steps: 12,
            seed: 42,
            image_engine: Some("ideogram46".to_string()),
            ..Default::default()
        };
        let out = build_ideogram46_frame_by_frame_character_sheet_workflow_v2(
            &params,
            &common,
            IDEOGRAM46_UNET,
            QWEN21_CLIP_INT8,
            FLUX2_KLEIN_VAE,
            &["hero.png".to_string()],
        );

        assert_eq!(out.expected_panels.len(), 4);
        assert_eq!(out.graph["11"]["class_type"], "CLIPLoader");
        assert_eq!(out.graph["11"]["inputs"]["type"], "ideogram4");
        assert_eq!(out.graph["211"]["class_type"], "Ideogram4Scheduler");
        assert_eq!(out.graph["212"]["class_type"], "BasicGuider");
        assert_eq!(out.graph["214"]["class_type"], "SamplerCustomAdvanced");

        let obj = out.graph.as_object().unwrap();
        assert!(
            obj.values().any(|n| n["class_type"] == "ReferenceLatent"),
            "expected ReferenceLatent chaining nodes"
        );
        assert!(
            !obj.values().any(|n| n["class_type"] == "Ideogram46Snapback"),
            "Character sheet must NOT attach Ideogram46Snapback"
        );
        assert!(
            !obj.values().any(|n| n["class_type"] == "Negative"),
            "Ideogram 4.6 must NOT emit Negative nodes"
        );

        // Verify all panel dimensions are multiples of 32
        for p in &out.expected_panels {
            assert_eq!(p.width % 32, 0, "panel {} width not mult 32: {}", p.role, p.width);
            assert_eq!(p.height % 32, 0, "panel {} height not mult 32: {}", p.role, p.height);
        }
    }

    #[test]
    fn test_basic4_panel4_isolates_portrait_from_lower_body_and_blocks_interior() {
        let mut dna = crate::prompt_agent::CharacterDna {
            detected_gender: "male".to_string(),
            physique_skin: "adult man, light skin, stocky, average build".to_string(),
            face_front: "round face, brown eyes, kitchen window".to_string(),
            hair_and_head: "short dark hair".to_string(),
            is_bald: false,
            facial_hair: "short brown beard".to_string(),
            accessories_front: "".to_string(),
            accessories_rear: "".to_string(),
            wardrobe_full: "black t-shirt, blue jeans, white sneakers".to_string(),
            wardrobe_top: "black t-shirt collar, blue jeans, white sneakers".to_string(),
            wardrobe_back: "black t-shirt back, blue jeans, white sneakers".to_string(),
        };
        crate::prompt_agent::sanitize_character_dna(&mut dna, false);

        let params = CharacterSheetParams {
            layout: LayoutPreset::Basic4,
            clothing_mode: ClothingMode::Clothed,
            style: StylePreset::AsReference,
            background: BackgroundPreset::White,
            prompt: String::new(),
            char_ref: Some("face_src.png".to_string()),
            outfit_ref: Some("outfit_full.png".to_string()),
            character_dna: Some(dna),
            ..Default::default()
        };

        let panels = compile_character_sheet_panels_with_neg_and_engine(&params, "", true);
        assert_eq!(panels.len(), 4);

        // Panel 4 (face_front) must NOT mention lower garments, footwear, or interior
        let p4 = &panels[3];
        assert_eq!(p4.id, "face_front");
        let p4_low = p4.prompt.to_lowercase();
        assert!(p4_low.contains("cropped at chest/collarbone level"));
        assert!(p4_low.contains("no waist, no pants, no legs, no shoes, no full body"));
        assert!(!p4_low.contains("blue jeans"));
        assert!(!p4_low.contains("white sneakers"));
        assert!(!p4_low.contains("kitchen window"));
        assert!(p4_low.contains("no room, no furniture, no windows, no curtains"));

        // Panels 1-3 (body_front, body_side, body_back) enforce adult proportions and clean studio backdrop
        for p in &panels[0..3] {
            let pl = p.prompt.to_lowercase();
            assert!(pl.contains("natural adult human proportions, realistic leg length, full-length standing figure from head to toe"));
            assert!(pl.contains("no room, no furniture, no windows, no curtains"));
            assert!(!pl.contains("stocky"));
        }

        // In Qwen 2.1 Basic4, face_front must only reference the source face image (101), never body panels or outfit_ref
        let common = CommonGenParams::default();
        let out = build_qwen21_frame_by_frame_character_sheet_workflow_v2(
            &params,
            &common,
            QWEN21_UNET,
            QWEN21_CLIP_INT8,
            QWEN21_VAE,
            &["face_src.png".to_string()],
        );
        let p4_meta = out.expected_panels.iter().find(|p| p.role == "face_front").unwrap();
        assert_eq!(p4_meta.node_id, "653");
        // face_front is panels[3] -> base = 200 + 3 * 40 = 320
        let enc_inputs = out.graph["320"]["inputs"].as_object().unwrap();
        assert_eq!(enc_inputs.get("images.image_1"), Some(&json!(["101", 0])));
        assert!(!enc_inputs.contains_key("images.image_2"), "face_front must not receive outfit/body refs in Basic4");
    }
}
