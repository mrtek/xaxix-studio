use serde::{Deserialize, Serialize};
use serde_json::{json, Map, Value};

/// Selected LoRA slot with name and weight.
#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
pub struct LoraSlot {
    pub name: String,
    pub weight: f64,
    #[serde(default = "default_true")]
    pub on: bool,
}

fn default_true() -> bool {
    true
}

impl LoraSlot {
    pub fn new(name: impl Into<String>, weight: f64) -> Self {
        Self {
            name: name.into(),
            weight,
            on: true,
        }
    }
}

/// Unified FLUX.2 klein 9B Photo Stack Constants
pub const FLUX2_KLEIN_UNET: &str = "flux-2-klein-9b-Q8_0.gguf";
pub const FLUX2_KLEIN_CLIP: &str = "flux2-klein-9b-uncensored-text-encoder-q5_k_m.gguf";
pub const FLUX2_KLEIN_VAE: &str = "flux2-vae.safetensors";
pub const SNOFS_KLEIN_9B_LORA: &str = "klein_snofs_v1_4.safetensors";
pub const FLUX2_KLEIN_CONSISTENCY_V2_LORA: &str = "Flux2-Klein-9B-consistency-V2.safetensors";
pub const FLUX2_KLEIN_CONSISTENCY_V2_DEFAULT_WEIGHT: f64 = 0.60;

/// Auto-injects `Flux2-Klein-9B-consistency-V2.safetensors` (weight `0.60`) for portrait
/// presets (`make_selfie` / `selfie`, `outfit_change`, `hairstyle`, `age_shift`) on
/// `FLUX.2 Klein 9B` when the file is installed and not already present in `selected_loras`.
/// Returns `true` if injected, `false` if already present or not applicable.
pub fn maybe_auto_attach_flux2_consistency_lora(
    selected_loras: &mut Vec<LoraSlot>,
    edit_preset: Option<&str>,
    is_installed: bool,
) -> bool {
    let Some(preset) = edit_preset.map(str::trim) else {
        return false;
    };
    let is_portrait_preset = matches!(
        preset.to_ascii_lowercase().as_str(),
        "make_selfie" | "selfie" | "outfit_change" | "hairstyle" | "age_shift"
    );
    if !is_portrait_preset || !is_installed {
        return false;
    }
    let already_present = selected_loras.iter().any(|l| {
        let lower = l.name.to_ascii_lowercase();
        lower.contains("flux2-klein-9b-consistency-v2")
    });
    if already_present {
        return false;
    }
    selected_loras.push(LoraSlot::new(
        FLUX2_KLEIN_CONSISTENCY_V2_LORA,
        FLUX2_KLEIN_CONSISTENCY_V2_DEFAULT_WEIGHT,
    ));
    true
}
pub const DEFAULT_UPSCALE_MODEL: &str = "4xNomosWebPhoto_RealPLKSR.safetensors";
pub const SEEDVR2_VAE_MODEL: &str = "seedvr2_ema_vae_fp16.safetensors";

/// Additional MOSS-Image 5B Photo Stack Constants (PornMaster Moss MIX_V2)
pub const MOSS_PORNMASTER_UNET: &str = "PornMaster_Moss_MIX_V2_int8_convrot.safetensors";
pub const MOSS_CLIP_UNCENSORED: &str = "qwen3.5_9b_ultra_uncensored_heretic_int8_convrot.safetensors";
pub const MOSS_EDIT_LORA: &str = "moss_image_edit_lora_rank_64_bf16.safetensors";
pub const MOSS_SNAPREF_ADAPTER: &str = "snapref_moss_v1_pre1_fp8.safetensors";
pub const MOSS_ISNETIS_MODEL: &str = "isnetis.onnx";
pub const MOSS_FACE_DETECTOR_ONNX: &str = "version-RFB-320.onnx";
pub const DEFAULT_MOSS_NEGATIVE_PROMPT: &str =
    "worst quality, low quality, bad anatomy, extra limbs, extra fingers, mutated hands, deformed hands, fused fingers, deformed face, watermark, signature, jpeg artifacts, blurry";

/// Qwen-Image-2.1 (7B Single-Stream DiT Uncensored Omni + 8-Step Turbo LoRA) Photo Stack Constants
pub const QWEN21_UNET: &str = "qwen-image-2.1-step90000-INT8-ConvRot-comfy.safetensors";
pub const QWEN21_CLIP_INT8: &str = "qwen3vl_8b_int8_convrot.safetensors";
pub const QWEN21_CLIP_W4A8: &str = "qwen3vl_8b_w4a8.safetensors";
pub const QWEN21_VAE: &str = "qwen_image_2.1_vae_bf16.safetensors";
pub const QWEN21_TURBO_8STEP_LORA: &str = "chatrlabs-omni-turbo-8step-fp32.safetensors";
pub const ADONIS_BASE_LOKR: &str = "adonis_base.safetensors";
pub const ADONIS_POST_LOKR: &str = "adonis_post.safetensors";
pub const ADONIS_REFINE_LOKR: &str = "adonis_refine.safetensors";

/// Ideogram 4.6 Dev (INT8 ConvRot, native ComfyUI >= 0.48.0) Photo Stack Constants
pub const IDEOGRAM46_UNET: &str = "ideogram_4.6_int8_convrot.safetensors";
pub const IDEOGRAM46_OUTPAINT_LORA: &str = "ideogram-4.6-dev-outpaint.safetensors";
pub const IDEOGRAM46_OUTPAINT_LORA_REL: &str =
    "ideogram46_loras\\ideogram-4.6-dev-outpaint.safetensors";
pub const IDEOGRAM46_RESTORE_LORA: &str = "ID4.6_Up_lora.safetensors";
pub const IDEOGRAM46_RESTORE_PROMPT: &str = "RSTRX. Restore this image to high quality: make it sharp, remove blur, noise and compression artifacts, and bring back natural fine detail and texture. Keep the content and colors unchanged.";
pub const IDEOGRAM46_SKIN_TEXTURE_LORA: &str = "ID46dev_NB3_000001400.safetensors";
pub const IDEOGRAM46_TURBO_3STEP_LORA: &str =
    "ideogram46_3steps_edmd_ladd_rank_64_lora_comfyui.safetensors";

/// Computes aspect-preserving `32 px`-aligned target dimensions for the `ideogram_restore_4mp`
/// smart preset: up to `~4.0 MP` on `16+ GB` VRAM and up to `~2.0 MP` on `8–12 GB` VRAM.
pub fn compute_ideogram_restore_target_dimensions(
    src_w: u32,
    src_h: u32,
    vram_gb: f64,
) -> (u32, u32) {
    let w = src_w.max(64) as f64;
    let h = src_h.max(64) as f64;
    let target_mp = if vram_gb >= 15.0 { 4_000_000.0 } else { 2_000_000.0 };
    let max_mp = if vram_gb >= 15.0 { 4_050_000.0 } else { 2_050_000.0 };
    let scale = (target_mp / (w * h)).sqrt();
    let mut out_w = ((((w * scale) / 32.0).round() * 32.0) as u32).max(512);
    let mut out_h = ((((h * scale) / 32.0).round() * 32.0) as u32).max(512);
    if (out_w as f64) * (out_h as f64) > max_mp {
        let s2 = (target_mp / ((out_w as f64) * (out_h as f64))).sqrt();
        out_w = ((((out_w as f64 * s2) / 32.0).floor() * 32.0) as u32).max(512);
        out_h = ((((out_h as f64 * s2) / 32.0).floor() * 32.0) as u32).max(512);
    }
    (out_w, out_h)
}

/// Возвращает `true`, если выбрана или передана модель семейства `Ideogram 4.6 Dev`.
pub fn is_ideogram46_image_engine(model_filename: &str, image_engine: Option<&str>) -> bool {
    if let Some(eng) = image_engine {
        let low = eng.trim().to_ascii_lowercase();
        if low == "ideogram46" || low == "ideogram_46" || low.contains("ideogram") {
            return true;
        }
    }
    model_filename.to_ascii_lowercase().contains("ideogram")
}

pub const DEFAULT_NEGATIVE_PROMPT: &str = "";

/// Возвращает `true`, если выбрана или передана модель семейства `MOSS Image` (например `PornMaster_Moss_MIX_V2`).
pub fn is_moss_image_engine(model_filename: &str, image_engine: Option<&str>) -> bool {
    if let Some(eng) = image_engine {
        let low = eng.trim().to_lowercase();
        if low == "moss_mix" || low == "moss" || low.contains("moss") {
            return true;
        }
    }
    model_filename.to_lowercase().contains("moss")
}

/// Возвращает `true`, если выбрана или передана модель семейства `Qwen-Image-2.1`.
pub fn is_qwen21_image_engine(model_filename: &str, image_engine: Option<&str>) -> bool {
    if let Some(eng) = image_engine {
        let low = eng.trim().to_lowercase();
        if low == "qwen_21" || low == "qwen21" || low.contains("qwen") {
            return true;
        }
    }
    let m = model_filename.to_lowercase();
    m.contains("qwen-image-2.1")
        || m.contains("qwen_image_2.1")
        || m.contains("qwen21")
        || m.contains("qwen_21")
        || m.contains("noctq")
}

fn contains_whole_word_ascii(text: &str, word: &str) -> bool {
    let bytes = text.as_bytes();
    let needle = word.as_bytes();
    let n_len = needle.len();
    if n_len == 0 || bytes.len() < n_len {
        return false;
    }
    let mut idx = 0usize;
    while idx + n_len <= bytes.len() {
        if bytes[idx..idx + n_len].eq_ignore_ascii_case(needle) {
            let left_ok = idx == 0 || !bytes[idx - 1].is_ascii_alphanumeric();
            let right_ok =
                idx + n_len == bytes.len() || !bytes[idx + n_len].is_ascii_alphanumeric();
            if left_ok && right_ok {
                return true;
            }
        }
        if let Some(ch) = text[idx..].chars().next() {
            idx += ch.len_utf8();
        } else {
            break;
        }
    }
    false
}

/// Проверяет, содержит ли промпт явный NSFW / анатомический запрос или сексуальное действие.
pub fn is_nsfw_or_anatomical_prompt(prompt: &str) -> bool {
    let lower = prompt.to_lowercase().replace('ё', "е");
    const NSFW_SUBSTRINGS: &[&str] = &[
        "unclothed",
        "topless",
        "bottomless",
        "nipple",
        "areola",
        "vulva",
        "pussy",
        "vagina",
        "labia",
        "clitoris",
        "genital",
        "penis",
        "nsfw",
        "erotic",
        "explicit",
        "blowjob",
        "fellatio",
        "deepthroat",
        "handjob",
        "footjob",
        "titjob",
        "titfuck",
        "boobjob",
        "paizuri",
        "doggystyle",
        "doggy style",
        "cowgirl",
        "missionary",
        "creampie",
        "cumshot",
        "masturbat",
        "intercourse",
        "penetration",
        "orgasm",
        "semen",
        "hentai",
        "porn",
        "обнаж",
        "гол",
        "соск",
        "генит",
        "полов",
        "вульв",
        "пенис",
        "член",
        "стояк",
        "эрекц",
        "эрегир",
        "минет",
        "сосет",
        "отсос",
        "оральн",
        "анал",
        "анус",
        "влагалищ",
        "киск",
        "пизд",
        "клитор",
        "сперм",
        "конч",
        "кримпай",
        "кремпай",
        "камшот",
        "трах",
        "секс",
        "порно",
        "мастурб",
        "дроч",
        "наездниц",
        "миссионер",
        "пайдзури",
        "пайзури",
        "хентай",
        "без штанов",
        "без трус",
        "без одежд",
    ];
    if NSFW_SUBSTRINGS.iter().any(|kw| lower.contains(kw)) {
        return true;
    }
    const NSFW_WHOLE_WORDS: &[&str] = &[
        "nude", "naked", "cock", "dick", "erect", "sex", "anal", "anus", "cum", "cumming",
        "boobs", "tits", "sucking", "oral",
    ];
    NSFW_WHOLE_WORDS
        .iter()
        .any(|w| contains_whole_word_ascii(&lower, w))
}

/// Проверяет, должна ли LoRA быть исключена из фото-графов `FLUX.2 klein 9B`
/// (старые Krea 2 / Moody / P-H3 / MiniMax H3 видео-LoRA и Klein 4B).
pub fn is_klein9b_excluded_lora(name: &str) -> bool {
    let low = name.trim().to_lowercase();
    if low.is_empty() {
        return true;
    }
    if low.contains("krea2")
        || low.contains("krea_2")
        || low == "realismslider-v1.safetensors"
        || low.contains("snofs_krea")
        || low.contains("characterdesign-krea2")
        || low.contains("krea2_character")
    {
        return true;
    }
    if low.contains("minimax")
        || low.contains("mmh3")
        || low.contains("mysticxxx_mmh3")
        || low.contains("p-h3-image")
        || low.contains("p-image-oss")
        || low.contains("turbo_v4")
        || low.contains("moss")
        || low.contains("cndamiph")
        || low.contains("qwen")
        || low.contains("chatrlabs")
        || low.contains("noctq")
        || low.contains("adonis_base")
        || low.contains("adonis_post")
        || low.contains("adonis_refine")
    {
        return true;
    }
    false
}

/// Проверяет, должна ли LoRA быть исключена из фото-графов `MOSS Image`
/// (LoRA от FLUX.2 klein 9B, Qwen-Image-2.1, Krea 2, MiniMax H3 и системная Edit LoRA, добавляемая автоматически).
pub fn is_moss_excluded_lora(name: &str) -> bool {
    let low = name.trim().to_lowercase();
    if low.is_empty() {
        return true;
    }
    if low.contains("klein")
        || low.contains("snofs")
        || low.contains("krea2")
        || low.contains("krea_2")
        || low.contains("minimax")
        || low.contains("mmh3")
        || low.contains("p-h3-image")
        || low.contains("p-image-oss")
        || low.contains("turbo_v4")
        || low == "realismslider-v1.safetensors"
        || low.contains("adonis_base")
        || low.contains("adonis_post")
        || low.contains("adonis_refine")
        || low == "moss_image_edit_lora_rank_64_bf16.safetensors"
        || low.contains("generalpenis")
        || low.contains("consistency_v2")
        || low.contains("qwen")
        || low.contains("chatrlabs")
        || low.contains("noctq")
        || low.contains("adonis_base")
        || low.contains("adonis_post")
        || low.contains("adonis_refine")
    {
        return true;
    }
    false
}

/// Проверяет, должна ли LoRA быть исключена из фото-графов `Qwen-Image-2.1`
/// (чужие семейства Klein/SNOFS/MOSS/Krea2/MiniMax и дубли системной Turbo 8-step/4-step LoRA).
pub fn is_qwen21_excluded_lora(name: &str) -> bool {
    let low = name.trim().to_lowercase();
    if low.is_empty() {
        return true;
    }
    if low.contains("klein")
        || low.contains("snofs")
        || low.contains("moss")
        || low.contains("krea2")
        || low.contains("krea_2")
        || low.contains("krea_outfittransfer")
        || low.contains("minimax")
        || low.contains("mmh3")
        || low.contains("p-h3-image")
        || low.contains("p-image-oss")
        || low.contains("turbo_v4")
        || low == "realismslider-v1.safetensors"
        || low.contains("adonis_base")
        || low.contains("adonis_post")
        || low.contains("adonis_refine")
        || low.contains("generalpenis")
        || low.contains("consistency_v2")
        || (low.contains("cndamiph") && low.contains("moss"))
        || low.contains("chatrlabs-omni-turbo")
        || low.contains("omni-turbo-8step")
        || low.contains("omni-turbo-4step")
        || low.contains("omni_turbo")
        || low.contains("turbo-8step")
        || low.contains("turbo-4step")
        || low.contains("turbo_8step")
        || low.contains("turbo_4step")
    {
        return true;
    }
    false
}

/// Фильтрует список LoRA для фото-воркфлоу `Qwen-Image-2.1`.
pub fn filter_qwen21_loras(selected_loras: &[LoraSlot]) -> Vec<LoraSlot> {
    let mut active: Vec<LoraSlot> = selected_loras
        .iter()
        .filter(|l| l.on && !is_qwen21_excluded_lora(&l.name))
        .map(|l| LoraSlot {
            name: l.name.clone(),
            weight: l.weight.clamp(-1.5, 1.2),
            on: true,
        })
        .collect();

    let total_pos: f64 = active
        .iter()
        .filter(|l| l.weight > 0.0)
        .map(|l| l.weight)
        .sum();
    if active.len() >= 2 && total_pos > 1.6 {
        let first_pos = if active[0].weight > 0.0 { active[0].weight } else { 0.0 };
        let rest_pos = total_pos - first_pos;
        if rest_pos > 0.001 {
            let budget = (1.6 - first_pos).max(0.15);
            let scale = (budget / rest_pos).min(1.0);
            for slot in active.iter_mut().skip(1) {
                if slot.weight > 0.0 {
                    slot.weight = ((slot.weight * scale) * 100.0).round() / 100.0;
                }
            }
        }
    }

    active
}

/// Фильтрует список LoRA для фото-воркфлоу `MOSS Image` (`PornMaster Moss MIX_V2`).
pub fn filter_moss_loras(selected_loras: &[LoraSlot]) -> Vec<LoraSlot> {
    let mut active: Vec<LoraSlot> = selected_loras
        .iter()
        .filter(|l| l.on && !is_moss_excluded_lora(&l.name))
        .map(|l| {
            let low = l.name.to_ascii_lowercase();
            let is_slider = low.contains("slider") || low.contains("silder");
            let max_w = if is_slider { 1.5 } else { 1.2 };
            LoraSlot {
                name: l.name.clone(),
                weight: l.weight.clamp(-1.5, max_w),
                on: true,
            }
        })
        .collect();

    let total_pos: f64 = active
        .iter()
        .filter(|l| l.weight > 0.0)
        .map(|l| l.weight)
        .sum();
    if active.len() >= 2 && total_pos > 1.8 {
        let first_pos = if active[0].weight > 0.0 { active[0].weight } else { 0.0 };
        let rest_pos = total_pos - first_pos;
        if rest_pos > 0.001 {
            let budget = (1.8 - first_pos).max(0.15);
            let scale = (budget / rest_pos).min(1.0);
            for slot in active.iter_mut().skip(1) {
                if slot.weight > 0.0 {
                    slot.weight = ((slot.weight * scale) * 100.0).round() / 100.0;
                }
            }
        }
    }

    active
}

/// Фильтрует список LoRA для фото-воркфлоу `FLUX.2 klein 9B`, ограничивает одиночный вес до 1.1
/// и балансирует суммарный положительный вес группы LoRA до <= 1.5 (без пережарки кожи на 4 шагах).
pub fn filter_klein9b_loras(selected_loras: &[LoraSlot]) -> Vec<LoraSlot> {
    let mut active: Vec<LoraSlot> = selected_loras
        .iter()
        .filter(|l| l.on && !is_klein9b_excluded_lora(&l.name))
        .map(|l| LoraSlot {
            name: l.name.clone(),
            weight: l.weight.clamp(-1.5, 1.1),
            on: true,
        })
        .collect();

    let total_pos: f64 = active
        .iter()
        .filter(|l| l.weight > 0.0)
        .map(|l| l.weight)
        .sum();
    if active.len() >= 2 && total_pos > 1.5 {
        let first_pos = if active[0].weight > 0.0 { active[0].weight } else { 0.0 };
        let rest_pos = total_pos - first_pos;
        if rest_pos > 0.001 {
            let budget = (1.5 - first_pos).max(0.1);
            let scale = (budget / rest_pos).min(1.0);
            for slot in active.iter_mut().skip(1) {
                if slot.weight > 0.0 {
                    slot.weight = ((slot.weight * scale) * 100.0).round() / 100.0;
                }
            }
        }
    }

    active
}

/// Вычисляет компактное черновое разрешение (~0.5 МП, кратно 64 px) с сохранением пропорций.
pub fn draft_dimensions_for_size(width: u32, height: u32) -> (u32, u32) {
    if width == 0 || height == 0 {
        return (704, 704);
    }
    let aspect = (width as f64) / (height as f64);
    let target_area = 896.0 * 512.0; // ~0.46 MP
    let ideal_w = (target_area * aspect).sqrt();
    let ideal_h = (target_area / aspect).sqrt();
    let dw = (((ideal_w / 64.0).round() as i32).clamp(6, 20) * 64) as u32;
    let dh = (((ideal_h / 64.0).round() as i32).clamp(6, 20) * 64) as u32;
    (dw, dh)
}

/// Common generation parameters for FLUX.2 klein 9B Photo Workflows
#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct CommonGenParams {
    pub prompt: String,
    pub negative_prompt: Option<String>,
    pub width: u32,
    pub height: u32,
    #[serde(default = "default_steps")]
    pub steps: u32,
    #[serde(default = "default_cfg")]
    pub cfg: f64,
    #[serde(default = "default_sampler")]
    pub sampler: String,
    #[serde(default = "default_scheduler")]
    pub scheduler: String,
    pub seed: i64,
    #[serde(default)]
    pub hires_fix: bool,
    #[serde(default)]
    pub tiled_vae: bool,
    /// Optional cap on the long side (in px) for Hires Fix 2x when starting at >= 1.8 MP (e.g. Some(2560) for 8–12 GB VRAM).
    /// None allows true 2x upscale (e.g. 3840x2176 on 16–24+ GB VRAM with tiled VAE).
    #[serde(default)]
    pub hires_max_long_side: Option<u32>,
    #[serde(default)]
    pub selected_loras: Vec<LoraSlot>,
    #[serde(default = "default_model")]
    pub model_filename: String,
    #[serde(default)]
    pub image_engine: Option<String>,
    #[serde(default)]
    pub nag_strength: Option<String>,
    /// Native RGBA transparent PNG mode for Qwen-Image-2.1 (safely ignored on other engines)
    #[serde(default)]
    pub transparent_bg: bool,
}

fn default_steps() -> u32 {
    4
}

fn default_cfg() -> f64 {
    1.0
}

fn default_sampler() -> String {
    "euler".to_string()
}

fn default_scheduler() -> String {
    "simple".to_string()
}

fn default_model() -> String {
    FLUX2_KLEIN_UNET.to_string()
}

/// Parameters for Text-to-Image
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Txt2ImgParams {
    #[serde(flatten)]
    pub common: CommonGenParams,
}

/// Parameters for Reference-to-Image (1..=4 references)
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Ref2ImgParams {
    #[serde(flatten)]
    pub common: CommonGenParams,
    pub reference_images: Vec<String>,
    #[serde(default = "default_ref_denoise")]
    pub denoise: f64,
}

fn default_ref_denoise() -> f64 {
    0.70
}

/// Padding (in px) for Outpaint / Expand mode in Image Edit.
#[derive(Debug, Clone, Serialize, Deserialize, Default, PartialEq)]
pub struct OutpaintPad {
    #[serde(default)]
    pub left: u32,
    #[serde(default)]
    pub top: u32,
    #[serde(default)]
    pub right: u32,
    #[serde(default)]
    pub bottom: u32,
    #[serde(default = "default_outpaint_feather")]
    pub feather: u32,
}

pub fn default_outpaint_feather() -> u32 {
    40
}

impl OutpaintPad {
    pub fn has_padding(&self) -> bool {
        self.left > 0 || self.top > 0 || self.right > 0 || self.bottom > 0
    }
}

/// Outpaint / rotation configuration for Ideogram 4.6 Dev.
#[derive(Debug, Clone, Serialize, Deserialize, Default)]
pub struct IdeogramOutpaintConfig {
    #[serde(default)]
    pub pad_left: u32,
    #[serde(default)]
    pub pad_right: u32,
    #[serde(default)]
    pub pad_top: u32,
    #[serde(default)]
    pub pad_bottom: u32,
    /// Rotation angle in degrees, clamped to `-25.0..=25.0`.
    #[serde(default)]
    pub rotate_deg: f32,
}

/// Normalized rectangle (`0.0..=1.0`) for Ideogram 4.6 Edit in a Box / Text Boxes.
#[derive(Debug, Clone, Serialize, Deserialize, Default)]
pub struct IdeogramNormalizedBox {
    pub x: f32,
    pub y: f32,
    pub w: f32,
    pub h: f32,
}

pub const IDEOGRAM46_OUTPAINT_PROMPT_PREFIX: &str = "Outpaint the image: replace the solid gray areas with a seamless continuation of the scene, keeping the existing picture unchanged.";

/// Prepares a `#808080`-padded and optionally rotated canvas PNG plus an exact binary mask PNG
/// (`255` = white = keep generated / outpainted area, `0` = black = restore original pixels).
/// Output dimensions are clamped to `1.0..=1.5 MP` (target `~1.4 MP`), multiples of `32 px`.
pub fn prepare_ideogram_outpaint_canvas_and_mask(
    src_bytes: &[u8],
    cfg: &IdeogramOutpaintConfig,
) -> Result<(Vec<u8>, Vec<u8>, u32, u32), String> {
    use image::{imageops, DynamicImage, GrayImage, ImageFormat, Luma, Rgb, RgbImage};
    use std::io::Cursor;

    let src = image::load_from_memory(src_bytes)
        .map_err(|e| format!("Не удалось декодировать изображение для Outpaint: {e}"))?
        .to_rgba8();
    let (sw, sh) = (src.width().max(1), src.height().max(1));

    let deg = cfg.rotate_deg.clamp(-25.0, 25.0);
    let (rot_img, rot_mask): (RgbImage, GrayImage) = if deg.abs() > 0.01 {
        let rad = deg.to_radians();
        let cos_a = rad.cos();
        let sin_a = rad.sin();
        let abs_c = cos_a.abs();
        let abs_s = sin_a.abs();
        let rw = ((sw as f32 * abs_c + sh as f32 * abs_s).ceil() as u32).max(1);
        let rh = ((sw as f32 * abs_s + sh as f32 * abs_c).ceil() as u32).max(1);

        let mut out_rgb = RgbImage::from_pixel(rw, rh, Rgb([128, 128, 128]));
        let mut out_mask = GrayImage::from_pixel(rw, rh, Luma([255u8]));

        let scx = (sw as f32 - 1.0) * 0.5;
        let scy = (sh as f32 - 1.0) * 0.5;
        let rcx = (rw as f32 - 1.0) * 0.5;
        let rcy = (rh as f32 - 1.0) * 0.5;

        for y in 0..rh {
            let dy = y as f32 - rcy;
            for x in 0..rw {
                let dx = x as f32 - rcx;
                // Inverse rotation to sample from source
                let sx = dx * cos_a + dy * sin_a + scx;
                let sy = -dx * sin_a + dy * cos_a + scy;
                if sx >= 0.0 && sx <= (sw as f32 - 1.0) && sy >= 0.0 && sy <= (sh as f32 - 1.0) {
                    let x0 = sx.floor() as u32;
                    let y0 = sy.floor() as u32;
                    let x1 = (x0 + 1).min(sw - 1);
                    let y1 = (y0 + 1).min(sh - 1);
                    let fx = sx - x0 as f32;
                    let fy = sy - y0 as f32;

                    let p00 = src.get_pixel(x0, y0);
                    let p10 = src.get_pixel(x1, y0);
                    let p01 = src.get_pixel(x0, y1);
                    let p11 = src.get_pixel(x1, y1);

                    let mut rgb = [0u8; 3];
                    for c in 0..3 {
                        let v0 = p00[c] as f32 * (1.0 - fx) + p10[c] as f32 * fx;
                        let v1 = p01[c] as f32 * (1.0 - fx) + p11[c] as f32 * fx;
                        rgb[c] = (v0 * (1.0 - fy) + v1 * fy).round().clamp(0.0, 255.0) as u8;
                    }
                    out_rgb.put_pixel(x, y, Rgb(rgb));
                    out_mask.put_pixel(x, y, Luma([0u8]));
                }
            }
        }

        // Erode valid original area by 2 px so rotated anti-aliased boundary blends cleanly.
        let mut eroded = out_mask.clone();
        for y in 0..rh {
            for x in 0..rw {
                if out_mask.get_pixel(x, y)[0] == 0 {
                    let mut touches_bg = false;
                    let y_lo = y.saturating_sub(2);
                    let y_hi = (y + 2).min(rh - 1);
                    let x_lo = x.saturating_sub(2);
                    let x_hi = (x + 2).min(rw - 1);
                    'outer: for ny in y_lo..=y_hi {
                        for nx in x_lo..=x_hi {
                            if out_mask.get_pixel(nx, ny)[0] == 255 {
                                touches_bg = true;
                                break 'outer;
                            }
                        }
                    }
                    if touches_bg {
                        eroded.put_pixel(x, y, Luma([255u8]));
                    }
                }
            }
        }
        (out_rgb, eroded)
    } else {
        let mut rgb = RgbImage::new(sw, sh);
        for (x, y, px) in src.enumerate_pixels() {
            rgb.put_pixel(x, y, Rgb([px[0], px[1], px[2]]));
        }
        (rgb, GrayImage::from_pixel(sw, sh, Luma([0u8])))
    };

    let (rw, rh) = (rot_img.width(), rot_img.height());
    let pl = cfg.pad_left.min(4096);
    let pr = cfg.pad_right.min(4096);
    let pt = cfg.pad_top.min(4096);
    let pb = cfg.pad_bottom.min(4096);
    let cw = rw.saturating_add(pl).saturating_add(pr).max(1);
    let ch = rh.saturating_add(pt).saturating_add(pb).max(1);

    let mut canvas = RgbImage::from_pixel(cw, ch, Rgb([128, 128, 128]));
    let mut mask = GrayImage::from_pixel(cw, ch, Luma([255u8]));
    imageops::overlay(&mut canvas, &rot_img, pl as i64, pt as i64);
    imageops::overlay(&mut mask, &rot_mask, pl as i64, pt as i64);

    // Zero-halo seam erosion (2 px) for straight Outpaint too: slightly overlap the original
    // border into the generated zone so Snapback never leaves a #808080 gray seam.
    if deg.abs() <= 0.01 && (pl > 0 || pr > 0 || pt > 0 || pb > 0) {
        let mut eroded = mask.clone();
        for y in 0..ch {
            for x in 0..cw {
                if mask.get_pixel(x, y)[0] == 0 {
                    let mut touches_bg = false;
                    let y_lo = y.saturating_sub(2);
                    let y_hi = (y + 2).min(ch - 1);
                    let x_lo = x.saturating_sub(2);
                    let x_hi = (x + 2).min(cw - 1);
                    'seam: for ny in y_lo..=y_hi {
                        for nx in x_lo..=x_hi {
                            if mask.get_pixel(nx, ny)[0] == 255 {
                                touches_bg = true;
                                break 'seam;
                            }
                        }
                    }
                    if touches_bg {
                        eroded.put_pixel(x, y, Luma([255u8]));
                    }
                }
            }
        }
        mask = eroded;
    }

    // Resize proportionally to target ~1.4 MP, clamped strictly to 1.0..=1.5 MP, aligned to 32 px.
    let area = (cw as f64) * (ch as f64);
    let target_area = 1_400_000.0_f64;
    let mut scale = (target_area / area).sqrt();
    let mut out_w = ((((cw as f64 * scale) / 32.0).round() * 32.0) as u32).max(512);
    let mut out_h = ((((ch as f64 * scale) / 32.0).round() * 32.0) as u32).max(512);
    // Keep within 1.0..=1.5 MP band when aspect ratio allows
    let mut out_area = (out_w as f64) * (out_h as f64);
    if out_area > 1_500_000.0 {
        scale *= (1_450_000.0 / out_area).sqrt();
        out_w = ((((cw as f64 * scale) / 32.0).floor() * 32.0) as u32).max(512);
        out_h = ((((ch as f64 * scale) / 32.0).floor() * 32.0) as u32).max(512);
        out_area = (out_w as f64) * (out_h as f64);
        if out_area > 1_500_000.0 {
            if out_w >= out_h && out_w > 512 {
                out_w -= 32;
            } else if out_h > 512 {
                out_h -= 32;
            }
        }
    }

    let final_canvas = imageops::resize(&canvas, out_w, out_h, imageops::FilterType::Lanczos3);
    let mut final_mask = imageops::resize(&mask, out_w, out_h, imageops::FilterType::Nearest);
    for px in final_mask.pixels_mut() {
        px[0] = if px[0] >= 128 { 255 } else { 0 };
    }

    let mut canvas_png = Vec::new();
    DynamicImage::ImageRgb8(final_canvas)
        .write_to(&mut Cursor::new(&mut canvas_png), ImageFormat::Png)
        .map_err(|e| format!("Не удалось сохранить PNG для Outpaint: {e}"))?;

    let mut mask_png = Vec::new();
    DynamicImage::ImageLuma8(final_mask)
        .write_to(&mut Cursor::new(&mut mask_png), ImageFormat::Png)
        .map_err(|e| format!("Не удалось сохранить маску Outpaint: {e}"))?;

    Ok((canvas_png, mask_png, out_w, out_h))
}

/// Prepares a marked reference PNG with crisp hollow rectangle(s) for `ReferenceLatent`
/// plus a binary mask PNG (`255` = white = inside edited box incl. border margin, `0` = untouched).
/// When `multi_color` is `true`, draws up to 4 distinct colors (`#FF2A2A`, `#00E5FF`, `#00FF66`, `#FFEA00`).
/// When `extra_pad` is `true`, expands the mask margin for glow/shadow/3D text effects.
pub fn prepare_ideogram_edit_boxes_ex(
    src_bytes: &[u8],
    boxes: &[IdeogramNormalizedBox],
    multi_color: bool,
    extra_pad: bool,
) -> Result<(Vec<u8>, Vec<u8>), String> {
    use image::{DynamicImage, GrayImage, ImageFormat, Luma, Rgb};
    use std::io::Cursor;

    let mut marked = image::load_from_memory(src_bytes)
        .map_err(|e| format!("Не удалось декодировать изображение для Edit in a Box: {e}"))?
        .to_rgb8();
    let (w, h) = (marked.width().max(1), marked.height().max(1));
    let mut mask = GrayImage::from_pixel(w, h, Luma([0u8]));

    let stroke = (((w.max(h) as f32) / 512.0).round() as u32).clamp(2, 4);
    let pad = if extra_pad { stroke + 10 } else { stroke + 4 };
    let palette = [
        Rgb([255, 42, 42]),  // red
        Rgb([0, 229, 255]),  // cyan
        Rgb([0, 255, 102]),  // green
        Rgb([255, 234, 0]),  // yellow
    ];
    let limit = if multi_color { 4 } else { 2 };

    for (idx, b) in boxes.iter().take(limit).enumerate() {
        let box_color = if multi_color {
            palette[idx % palette.len()]
        } else {
            palette[0]
        };
        let bx0 = (b.x.clamp(0.0, 1.0) * w as f32).round() as u32;
        let by0 = (b.y.clamp(0.0, 1.0) * h as f32).round() as u32;
        let bw = (b.w.clamp(0.01, 1.0) * w as f32).round() as u32;
        let bh = (b.h.clamp(0.01, 1.0) * h as f32).round() as u32;
        let bx1 = bx0.saturating_add(bw).min(w);
        let by1 = by0.saturating_add(bh).min(h);
        if bx1 <= bx0 || by1 <= by0 {
            continue;
        }

        // Draw hollow colored border on marked copy
        for t in 0..stroke {
            let y_top = (by0 + t).min(h - 1);
            let y_bot = by1.saturating_sub(1 + t);
            for x in bx0..bx1 {
                marked.put_pixel(x.min(w - 1), y_top, box_color);
                marked.put_pixel(x.min(w - 1), y_bot, box_color);
            }
            let x_left = (bx0 + t).min(w - 1);
            let x_right = bx1.saturating_sub(1 + t);
            for y in by0..by1 {
                marked.put_pixel(x_left, y.min(h - 1), box_color);
                marked.put_pixel(x_right, y.min(h - 1), box_color);
            }
        }

        // White mask covers the box interior + border margin so the colored outline is erased cleanly
        let mx0 = bx0.saturating_sub(pad);
        let my0 = by0.saturating_sub(pad);
        let mx1 = bx1.saturating_add(pad).min(w);
        let my1 = by1.saturating_add(pad).min(h);
        for y in my0..my1 {
            for x in mx0..mx1 {
                mask.put_pixel(x, y, Luma([255u8]));
            }
        }
    }

    let mut marked_png = Vec::new();
    DynamicImage::ImageRgb8(marked)
        .write_to(&mut Cursor::new(&mut marked_png), ImageFormat::Png)
        .map_err(|e| format!("Не удалось сохранить marked PNG: {e}"))?;

    let mut mask_png = Vec::new();
    DynamicImage::ImageLuma8(mask)
        .write_to(&mut Cursor::new(&mut mask_png), ImageFormat::Png)
        .map_err(|e| format!("Не удалось сохранить box mask PNG: {e}"))?;

    Ok((marked_png, mask_png))
}

/// Prepares a marked reference PNG with crisp `#FF2A2A` hollow rectangle(s) for `ReferenceLatent`
/// plus a binary mask PNG (`255` = white = inside edited box incl. border margin, `0` = untouched).
pub fn prepare_ideogram_edit_boxes(
    src_bytes: &[u8],
    boxes: &[IdeogramNormalizedBox],
) -> Result<(Vec<u8>, Vec<u8>), String> {
    prepare_ideogram_edit_boxes_ex(src_bytes, boxes, false, false)
}

/// Draws a crisp bright-red contour along the boundary of a freehand brush mask on a copy of the
/// source image so Ideogram 4.6 can visually locate the masked region while keeping the interior
/// and exterior pixels untouched.
pub fn prepare_ideogram_brush_mask_highlight(
    src_bytes: &[u8],
    mask_bytes: &[u8],
) -> Result<Vec<u8>, String> {
    let mut img = image::load_from_memory(src_bytes)
        .map_err(|e| format!("Не удалось декодировать исходник для контура маски: {e}"))?
        .to_rgba8();
    let (w, h) = img.dimensions();
    if w == 0 || h == 0 {
        return Err("Пустой исходник для контура маски.".to_string());
    }

    let raw_mask = image::load_from_memory(mask_bytes)
        .map_err(|e| format!("Не удалось декодировать маску для контура: {e}"))?
        .to_luma8();
    let mask = if raw_mask.dimensions() != (w, h) {
        image::imageops::resize(&raw_mask, w, h, image::imageops::FilterType::Triangle)
    } else {
        raw_mask
    };

    let thickness = ((w.max(h) as f32 * 0.0035).round() as i32).clamp(2, 5);
    let outline_color = image::Rgba([255, 30, 30, 255]);
    let offsets = [
        (-thickness, 0),
        (thickness, 0),
        (0, -thickness),
        (0, thickness),
        (-thickness, -thickness),
        (thickness, -thickness),
        (-thickness, thickness),
        (thickness, thickness),
    ];

    let mut border_pixels: Vec<(u32, u32)> = Vec::new();
    for y in 0..h {
        for x in 0..w {
            if mask.get_pixel(x, y)[0] < 128 {
                continue;
            }
            let mut is_border = false;
            for (dx, dy) in offsets {
                let nx = x as i32 + dx;
                let ny = y as i32 + dy;
                if nx < 0 || ny < 0 || nx >= w as i32 || ny >= h as i32 {
                    is_border = true;
                    break;
                }
                if mask.get_pixel(nx as u32, ny as u32)[0] < 128 {
                    is_border = true;
                    break;
                }
            }
            if is_border {
                border_pixels.push((x, y));
            }
        }
    }

    for (x, y) in border_pixels {
        img.put_pixel(x, y, outline_color);
    }

    let mut out_png = Vec::new();
    image::DynamicImage::ImageRgba8(img)
        .write_to(&mut std::io::Cursor::new(&mut out_png), image::ImageFormat::Png)
        .map_err(|e| format!("Не удалось сохранить PNG с контуром маски: {e}"))?;
    Ok(out_png)
}

/// Optional localized context crop for `decensor` preset on Qwen-Image-2.1:
/// renders the cropped region at high detail and alpha-composites back onto the unscaled original.
#[derive(Debug, Clone, Serialize, Deserialize, Default)]
pub struct DecensorCropRect {
    pub x: u32,
    pub y: u32,
    pub width: u32,
    pub height: u32,
    pub mask_image: String,
}

/// Computes a 2.8x context crop around the active mask bbox (`>= 64`) when the censored region
/// occupies `< 45%` of the frame area. Returns `(x, y, w, h, crop_mask_png)` with dilated/feathered
/// edges and a zeroed 2px border along interior crop sides to prevent seams.
pub fn compute_decensor_crop_and_mask(
    mask_gray: &image::GrayImage,
) -> Result<Option<(u32, u32, u32, u32, Vec<u8>)>, String> {
    let (orig_w, orig_h) = mask_gray.dimensions();
    if orig_w < 64 || orig_h < 64 {
        return Ok(None);
    }
    let mut bx0 = orig_w;
    let mut by0 = orig_h;
    let mut bx1 = 0u32;
    let mut by1 = 0u32;
    let mut found = false;
    for y in 0..orig_h {
        for x in 0..orig_w {
            if mask_gray.get_pixel(x, y)[0] >= 64 {
                bx0 = bx0.min(x);
                by0 = by0.min(y);
                bx1 = bx1.max(x + 1);
                by1 = by1.max(y + 1);
                found = true;
            }
        }
    }
    if !found || bx1 <= bx0 || by1 <= by0 {
        return Ok(None);
    }
    let bw = bx1 - bx0;
    let bh = by1 - by0;
    let bbox_area = (bw as f64) * (bh as f64);
    let frame_area = (orig_w as f64) * (orig_h as f64);
    if bbox_area >= frame_area * 0.45 {
        return Ok(None);
    }
    let side = (bw.max(bh) as f64 * 2.8).round().max(384.0) as u32;
    let cw = side.min(orig_w);
    let ch = side.min(orig_h);
    let cx = (bx0 + bx1) / 2;
    let cy = (by0 + by1) / 2;
    let x0 = cx.saturating_sub(cw / 2).min(orig_w - cw);
    let y0 = cy.saturating_sub(ch / 2).min(orig_h - ch);

    let mut sub = image::imageops::crop_imm(mask_gray, x0, y0, cw, ch).to_image();
    // Dilate 5px (separable max-filter) to cover mosaic borders, then soften with Gaussian blur
    let mut horiz = image::GrayImage::new(cw, ch);
    for y in 0..ch {
        for x in 0..cw {
            let mut m = 0u8;
            let lx0 = x.saturating_sub(5);
            let lx1 = (x + 5).min(cw - 1);
            for nx in lx0..=lx1 {
                m = m.max(sub.get_pixel(nx, y)[0]);
            }
            horiz.put_pixel(x, y, image::Luma([m]));
        }
    }
    for y in 0..ch {
        let ly0 = y.saturating_sub(5);
        let ly1 = (y + 5).min(ch - 1);
        for x in 0..cw {
            let mut m = 0u8;
            for ny in ly0..=ly1 {
                m = m.max(horiz.get_pixel(x, ny)[0]);
            }
            sub.put_pixel(x, y, image::Luma([m]));
        }
    }
    let mut feathered = image::imageops::blur(&sub, 4.5);

    // Zero 2px border along interior crop edges so ImageCompositeMasked leaves no seam
    if x0 > 0 && cw > 2 {
        for y in 0..ch {
            feathered.put_pixel(0, y, image::Luma([0]));
            feathered.put_pixel(1, y, image::Luma([0]));
        }
    }
    if x0 + cw < orig_w && cw > 2 {
        for y in 0..ch {
            feathered.put_pixel(cw - 1, y, image::Luma([0]));
            feathered.put_pixel(cw - 2, y, image::Luma([0]));
        }
    }
    if y0 > 0 && ch > 2 {
        for x in 0..cw {
            feathered.put_pixel(x, 0, image::Luma([0]));
            feathered.put_pixel(x, 1, image::Luma([0]));
        }
    }
    if y0 + ch < orig_h && ch > 2 {
        for x in 0..cw {
            feathered.put_pixel(x, ch - 1, image::Luma([0]));
            feathered.put_pixel(x, ch - 2, image::Luma([0]));
        }
    }

    let mut png_bytes = Vec::new();
    feathered
        .write_to(&mut std::io::Cursor::new(&mut png_bytes), image::ImageFormat::Png)
        .map_err(|e| format!("Failed to encode decensor crop mask PNG: {e}"))?;
    Ok(Some((x0, y0, cw, ch, png_bytes)))
}

/// Parameters for Image Edit / Inpainting
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct InpaintParams {
    #[serde(flatten)]
    pub common: CommonGenParams,
    pub original_image: String,
    pub mask_image: Option<String>,
    #[serde(default = "default_denoise")]
    pub denoise: f64,
    #[serde(default)]
    pub reference_images: Vec<String>,
    #[serde(default)]
    pub outpaint_pad: Option<OutpaintPad>,
    #[serde(default)]
    pub edit_preset: Option<String>,
    #[serde(default)]
    pub comic_panels: Vec<crate::comic_bubbles::ComicPanelRect>,
    /// Optional localized context crop for `decensor` preset on Qwen-Image-2.1.
    #[serde(default)]
    pub decensor_crop: Option<DecensorCropRect>,
    /// Ideogram 4.6 Edit Snapback (`true` by default): restores unchanged pixels from source image
    #[serde(default)]
    pub ideogram_snapback: Option<bool>,
    /// Ideogram 4.6 Outpaint/Rotation mode (uses Outpaint LoRA 0.5 + mandatory prefix + Snapback 255/0/24).
    #[serde(default)]
    pub ideogram_outpaint_mode: bool,
    /// Relative ComfyUI LoRA path for `ideogram-4.6-dev-outpaint.safetensors`.
    #[serde(default)]
    pub ideogram_outpaint_lora_rel: Option<String>,
    /// Optional clean original image path for `Ideogram46Snapback.reference` (used by Edit in a Box).
    #[serde(default)]
    pub ideogram_snapback_reference: Option<String>,
    /// When `true`, load mask PNG via `LoadImage` + `ImageToMask(channel="red")` (`255`=keep generated, `0`=restore reference).
    #[serde(default)]
    pub ideogram_mask_as_rgb: bool,
    /// Optional feather override for Ideogram 4.6 box edits (e.g. `28.0` for neon glow/shadow text boxes).
    #[serde(default)]
    pub ideogram_box_feather: Option<f32>,
}

/// Computes target render dimensions (~0.85 MP, aligned to `align`) for an individual comic panel
/// so each panel receives high-resolution face/hand detail without exceeding 8-12 GB VRAM budgets.
fn compute_panel_render_dims(pw: u32, ph: u32, align: u32) -> (u32, u32) {
    let w = pw.max(64) as f64;
    let h = ph.max(64) as f64;
    let target_area = 850_000.0_f64;
    let scale = (target_area / (w * h)).sqrt();
    let max_side = 1152.0_f64;
    let capped_scale = scale.min(max_side / w.max(h));
    let align_f = align.max(16) as f64;
    let rw = (((w * capped_scale) / align_f).round() * align_f).clamp(512.0, max_side) as u32;
    let rh = (((h * capped_scale) / align_f).round() * align_f).clamp(512.0, max_side) as u32;
    (rw, rh)
}

fn default_denoise() -> f64 {
    0.75
}

/// Builds a `UnetLoaderGGUF` or `UNETLoader` node based on file extension.
pub fn build_unet_loader(model_filename: &str) -> Value {
    let is_gguf = model_filename.to_lowercase().ends_with(".gguf");
    if is_gguf {
        json!({
            "inputs": {
                "unet_name": model_filename
            },
            "class_type": "UnetLoaderGGUF",
            "_meta": {
                "title": "Load FLUX.2 klein 9B UNet (GGUF)"
            }
        })
    } else {
        json!({
            "inputs": {
                "unet_name": model_filename,
                "weight_dtype": "default"
            },
            "class_type": "UNETLoader",
            "_meta": {
                "title": "Load FLUX.2 klein 9B UNet"
            }
        })
    }
}

/// Builds a `CLIPLoaderGGUF` or `CLIPLoader` node with `type: "flux2"`.
pub fn build_flux2_clip_loader(clip_filename: &str) -> Value {
    let is_gguf = clip_filename.to_lowercase().ends_with(".gguf");
    if is_gguf {
        json!({
            "inputs": {
                "clip_name": clip_filename,
                "type": "flux2"
            },
            "class_type": "CLIPLoaderGGUF",
            "_meta": {
                "title": "Load FLUX.2 Abliterated CLIP (GGUF)"
            }
        })
    } else {
        json!({
            "inputs": {
                "clip_name": clip_filename,
                "type": "flux2",
                "device": "default"
            },
            "class_type": "CLIPLoader",
            "_meta": {
                "title": "Load FLUX.2 CLIP"
            }
        })
    }
}

/// Helper function to build rgthree Power Lora Loader inputs strictly from `selected_loras`.
pub fn build_power_lora_loader(
    model_node_id: &str,
    clip_node_id: &str,
    selected_loras: &[LoraSlot],
) -> Value {
    let mut inputs = Map::new();
    inputs.insert(
        "PowerLoraLoaderHeaderWidget".to_string(),
        json!({ "type": "PowerLoraLoaderHeaderWidget" }),
    );
    inputs.insert("model".to_string(), json!([model_node_id, 0]));
    inputs.insert("clip".to_string(), json!([clip_node_id, 0]));

    for (idx, lora) in selected_loras.iter().enumerate() {
        inputs.insert(
            format!("lora_{}", idx + 1),
            json!({
                "on": lora.on,
                "lora": lora.name,
                "strength": lora.weight
            }),
        );
    }

    json!({
        "inputs": inputs,
        "class_type": "Power Lora Loader (rgthree)",
        "_meta": {
            "title": "Power Lora Loader"
        }
    })
}

/// Attaches base FLUX.2 klein 9B nodes (UNet, CLIP, VAE, Power Lora Loader, Positive & Negative prompts).
/// Returns `(model_node_id, clip_node_id, pos_node_id, neg_node_id)`.
pub fn attach_base_flux2_nodes(
    nodes: &mut Map<String, Value>,
    common: &CommonGenParams,
    unet_name: &str,
    clip_name: &str,
    vae_name: &str,
) -> (String, String, String, String) {
    let effective_unet = if unet_name.trim().is_empty() {
        FLUX2_KLEIN_UNET
    } else {
        unet_name
    };
    let effective_clip = if clip_name.trim().is_empty() {
        FLUX2_KLEIN_CLIP
    } else {
        clip_name
    };
    let effective_vae = if vae_name.trim().is_empty() {
        FLUX2_KLEIN_VAE
    } else {
        vae_name
    };

    nodes.insert("7".to_string(), build_unet_loader(effective_unet));
    nodes.insert("8".to_string(), build_flux2_clip_loader(effective_clip));
    nodes.insert(
        "9".to_string(),
        json!({
            "inputs": { "vae_name": effective_vae },
            "class_type": "VAELoader",
            "_meta": { "title": "Load FLUX.2 VAE" }
        }),
    );

    let active_loras = filter_klein9b_loras(&common.selected_loras);
    let (model_out, clip_out) = if !active_loras.is_empty() {
        nodes.insert(
            "18".to_string(),
            build_power_lora_loader("7", "8", &active_loras),
        );
        ("18".to_string(), "18".to_string())
    } else {
        ("7".to_string(), "8".to_string())
    };

    let clip_slot_idx = if clip_out == "18" { 1 } else { 0 };
    nodes.insert(
        "4".to_string(),
        json!({
            "inputs": {
                "text": common.prompt,
                "clip": [clip_out, clip_slot_idx]
            },
            "class_type": "CLIPTextEncode",
            "_meta": { "title": "Positive Prompt" }
        }),
    );

    let neg_prompt_opt = common
        .negative_prompt
        .as_deref()
        .map(str::trim)
        .filter(|s| !s.is_empty());

    let use_real_cfg = common.cfg > 1.05;

    let effective_model = if let Some(neg_text) = neg_prompt_opt {
        if use_real_cfg {
            // Native CFGGuider (> 1.0) evaluates negative conditioning directly without NAG distortion
            nodes.insert(
                "5".to_string(),
                json!({
                    "inputs": {
                        "text": neg_text,
                        "clip": [clip_out, clip_slot_idx]
                    },
                    "class_type": "CLIPTextEncode",
                    "_meta": { "title": "Negative Prompt (CFG)" }
                }),
            );
            model_out
        } else {
            let nag_scale = match common.nag_strength.as_deref() {
                Some("soft") => 1.4,
                Some("strict") => 3.0,
                _ => 2.0,
            };
            let nag_alpha = 0.16;
            let nag_tau = 1.5;
            nodes.insert(
                "41".to_string(),
                json!({
                    "inputs": {
                        "model": [model_out, 0],
                        "nag_scale": nag_scale,
                        "nag_alpha": nag_alpha,
                        "nag_tau": nag_tau
                    },
                    "class_type": "NAGuidance",
                    "_meta": { "title": "Normalized Attention Guidance (NAG)" }
                }),
            );
            nodes.insert(
                "5".to_string(),
                json!({
                    "inputs": {
                        "text": neg_text,
                        "clip": [clip_out, clip_slot_idx]
                    },
                    "class_type": "CLIPTextEncode",
                    "_meta": { "title": "Negative Prompt (NAG)" }
                }),
            );
            "41".to_string()
        }
    } else {
        nodes.insert(
            "5".to_string(),
            json!({
                "inputs": { "conditioning": ["4", 0] },
                "class_type": "ConditioningZeroOut",
                "_meta": { "title": "Zero Out Negative" }
            }),
        );
        model_out
    };

    (effective_model, clip_out, "4".to_string(), "5".to_string())
}

/// Attaches either direct `SaveImage` or Hires Fix 2x (`RealESRGAN_x4plus` + `ImageScaleBy` + `KSampler` 4-step denoise 0.28).
/// Uses `VAEEncodeTiled` / `VAEDecodeTiled` on 8–12 GB VRAM profiles or `>= 1.8 MP` base resolutions,
/// and optionally caps the long side (e.g. `Some(2560)` on 8–12 GB VRAM) when starting at `>= 1.8 MP` to prevent OOM.
#[allow(clippy::too_many_arguments)]
pub fn attach_hires_or_save_flux2(
    nodes: &mut Map<String, Value>,
    model_node: &str,
    pos_node: &str,
    neg_node: &str,
    source_image_node: &str,
    seed: i64,
    hires_fix: bool,
    tiled_vae: bool,
    hires_max_long_side: Option<u32>,
    src_width: u32,
    src_height: u32,
    filename_prefix: &str,
) {
    if !hires_fix {
        nodes.insert(
            "13".to_string(),
            json!({
                "inputs": {
                    "filename_prefix": filename_prefix,
                    "images": [source_image_node, 0]
                },
                "class_type": "SaveImage",
                "_meta": { "title": "Save Image" }
            }),
        );
        return;
    }

    let area = (src_width as u64) * (src_height as u64);
    let long_side = src_width.max(src_height).max(1) as f64;
    let scale_by = if let Some(cap) = hires_max_long_side {
        if area >= 1_800_000 {
            let target_long = (long_side * 2.0).min(cap as f64);
            ((target_long / (long_side * 4.0)) * 10000.0).round() / 10000.0
        } else {
            0.5
        }
    } else {
        0.5
    };
    let use_tiled = tiled_vae || area >= 1_800_000;

    nodes.insert(
        "34".to_string(),
        json!({
            "inputs": { "model_name": DEFAULT_UPSCALE_MODEL },
            "class_type": "UpscaleModelLoader",
            "_meta": { "title": "Load Upscale Model" }
        }),
    );
    nodes.insert(
        "32".to_string(),
        json!({
            "inputs": {
                "upscale_model": ["34", 0],
                "image": [source_image_node, 0]
            },
            "class_type": "ImageUpscaleWithModel",
            "_meta": { "title": "Upscale Image 4x" }
        }),
    );
    nodes.insert(
        "35".to_string(),
        json!({
            "inputs": {
                "upscale_method": "lanczos",
                "scale_by": scale_by,
                "image": ["32", 0]
            },
            "class_type": "ImageScaleBy",
            "_meta": { "title": "Scale Down to 2x (OOM-Safe)" }
        }),
    );
    nodes.insert(
        "37".to_string(),
        if use_tiled {
            json!({
                "inputs": {
                    "pixels": ["35", 0],
                    "vae": ["9", 0],
                    "tile_size": 512,
                    "overlap": 64,
                    "temporal_size": 64,
                    "temporal_overlap": 8
                },
                "class_type": "VAEEncodeTiled",
                "_meta": { "title": "VAE Encode Tiled (Hires)" }
            })
        } else {
            json!({
                "inputs": {
                    "pixels": ["35", 0],
                    "vae": ["9", 0]
                },
                "class_type": "VAEEncode",
                "_meta": { "title": "VAE Encode (Hires)" }
            })
        },
    );
    nodes.insert(
        "38".to_string(),
        json!({
            "inputs": {
                "seed": seed.saturating_add(1),
                "steps": 4,
                "cfg": 1.0,
                "sampler_name": "euler",
                "scheduler": "beta",
                "denoise": 0.22,
                "model": [model_node, 0],
                "positive": [pos_node, 0],
                "negative": [neg_node, 0],
                "latent_image": ["37", 0]
            },
            "class_type": "KSampler",
            "_meta": { "title": "Hires Detail Pass" }
        }),
    );
    nodes.insert(
        "39".to_string(),
        if use_tiled {
            json!({
                "inputs": {
                    "samples": ["38", 0],
                    "vae": ["9", 0],
                    "tile_size": 512,
                    "overlap": 64,
                    "temporal_size": 64,
                    "temporal_overlap": 8
                },
                "class_type": "VAEDecodeTiled",
                "_meta": { "title": "VAE Decode Tiled (Hires)" }
            })
        } else {
            json!({
                "inputs": {
                    "samples": ["38", 0],
                    "vae": ["9", 0]
                },
                "class_type": "VAEDecode",
                "_meta": { "title": "VAE Decode (Hires)" }
            })
        },
    );
    nodes.insert(
        "13".to_string(),
        json!({
            "inputs": {
                "filename_prefix": filename_prefix,
                "images": ["39", 0]
            },
            "class_type": "SaveImage",
            "_meta": { "title": "Save Image (Hires 2x)" }
        }),
    );
}

/// Standalone post-generation image upscaler (`nomos` 2x/4x or `seedvr2` 2x/4x).
/// Returns `(workflow_json, target_width, target_height)`.
#[allow(clippy::too_many_arguments)]
pub fn build_standalone_upscale_workflow(
    uploaded_filename: &str,
    method: &str,
    scale_factor: u32,
    upscale_model_name: &str,
    seedvr2_unet: Option<&str>,
    src_width: u32,
    src_height: u32,
    max_long_side: Option<u32>,
    seed: i64,
) -> (Value, u32, u32) {
    let scale = if scale_factor >= 4 { 4u32 } else { 2u32 };
    let sw = src_width.max(64);
    let sh = src_height.max(64);
    let long_side = sw.max(sh) as f64;
    let desired_long = long_side * (scale as f64);
    let capped_long = match max_long_side {
        Some(cap) if (cap as f64) < desired_long => cap as f64,
        _ => desired_long,
    };
    let effective_scale = (capped_long / long_side).max(1.0);
    let target_w = ((sw as f64 * effective_scale).round() as u32).max(64);
    let target_h = ((sh as f64 * effective_scale).round() as u32).max(64);

    if method.eq_ignore_ascii_case("seedvr2") {
        if let Some(sv_unet) = seedvr2_unet.filter(|s| !s.trim().is_empty()) {
            let scale_by = (effective_scale * 10000.0).round() / 10000.0;
            let prefix = format!("XAXiX_Upscale_{scale}x_SeedVR2");
            let wf = json!({
                "1": {
                    "inputs": {
                        "image": uploaded_filename,
                        "upload": "image"
                    },
                    "class_type": "LoadImage",
                    "_meta": { "title": "Load Source Image" }
                },
                "70": {
                    "inputs": {
                        "upscale_method": "lanczos",
                        "scale_by": scale_by,
                        "image": ["1", 0]
                    },
                    "class_type": "ImageScaleBy",
                    "_meta": { "title": "Scale Image (SeedVR2 Target)" }
                },
                "71": {
                    "inputs": {
                        "resized_images": ["70", 0]
                    },
                    "class_type": "SeedVR2Preprocess",
                    "_meta": { "title": "Pre-Process SeedVR2 Input" }
                },
                "72": {
                    "inputs": {
                        "vae_name": SEEDVR2_VAE_MODEL
                    },
                    "class_type": "VAELoader",
                    "_meta": { "title": "Load SeedVR2 EMA VAE" }
                },
                "73": {
                    "inputs": {
                        "unet_name": sv_unet,
                        "weight_dtype": "default"
                    },
                    "class_type": "UNETLoader",
                    "_meta": { "title": "Load SeedVR2 DiT Model" }
                },
                "74": {
                    "inputs": {
                        "pixels": ["71", 0],
                        "vae": ["72", 0],
                        "tile_size": 512,
                        "overlap": 128,
                        "temporal_size": 64,
                        "temporal_overlap": 8
                    },
                    "class_type": "VAEEncodeTiled",
                    "_meta": { "title": "VAE Encode Tiled (SeedVR2)" }
                },
                "75": {
                    "inputs": {
                        "model": ["73", 0],
                        "vae_conditioning": ["74", 0]
                    },
                    "class_type": "SeedVR2Conditioning",
                    "_meta": { "title": "Apply SeedVR2 Conditioning" }
                },
                "76": {
                    "inputs": {
                        "seed": seed.saturating_add(1),
                        "steps": 1,
                        "cfg": 1.0,
                        "sampler_name": "euler",
                        "scheduler": "simple",
                        "denoise": 1.0,
                        "model": ["73", 0],
                        "positive": ["75", 0],
                        "negative": ["75", 1],
                        "latent_image": ["74", 0]
                    },
                    "class_type": "KSampler",
                    "_meta": { "title": "SeedVR2 Super Upscale Pass" }
                },
                "77": {
                    "inputs": {
                        "samples": ["76", 0],
                        "vae": ["72", 0],
                        "tile_size": 512,
                        "overlap": 128,
                        "temporal_size": 64,
                        "temporal_overlap": 8
                    },
                    "class_type": "VAEDecodeTiled",
                    "_meta": { "title": "VAE Decode Tiled (SeedVR2)" }
                },
                "13": {
                    "inputs": {
                        "filename_prefix": prefix,
                        "images": ["77", 0]
                    },
                    "class_type": "SaveImage",
                    "_meta": { "title": "Save Upscaled Image (SeedVR2)" }
                }
            });
            return (wf, target_w, target_h);
        }
    }

    // Fast path: 4xNomos (native 4x model, optional Lanczos resize for 2x or cap)
    let prefix = format!("XAXiX_Upscale_{scale}x_Nomos");
    let post_scale = ((effective_scale / 4.0) * 10000.0).round() / 10000.0;
    let needs_resize = (post_scale - 1.0).abs() > 0.005;

    let mut wf = json!({
        "1": {
            "inputs": {
                "image": uploaded_filename,
                "upload": "image"
            },
            "class_type": "LoadImage",
            "_meta": { "title": "Load Source Image" }
        },
        "34": {
            "inputs": {
                "model_name": upscale_model_name
            },
            "class_type": "UpscaleModelLoader",
            "_meta": { "title": "Load 4xNomos Upscaler" }
        },
        "35": {
            "inputs": {
                "upscale_model": ["34", 0],
                "image": ["1", 0]
            },
            "class_type": "ImageUpscaleWithModel",
            "_meta": { "title": "Upscale Image 4x (Nomos)" }
        }
    });

    if let Some(nodes) = wf.as_object_mut() {
        let final_image_ref = if needs_resize {
            nodes.insert(
                "36".to_string(),
                json!({
                    "inputs": {
                        "upscale_method": "lanczos",
                        "scale_by": post_scale,
                        "image": ["35", 0]
                    },
                    "class_type": "ImageScaleBy",
                    "_meta": { "title": "Resize Upscaled Image (Lanczos)" }
                }),
            );
            json!(["36", 0])
        } else {
            json!(["35", 0])
        };

        nodes.insert(
            "13".to_string(),
            json!({
                "inputs": {
                    "filename_prefix": prefix,
                    "images": final_image_ref
                },
                "class_type": "SaveImage",
                "_meta": { "title": "Save Upscaled Image (Nomos)" }
            }),
        );
    }

    (wf, target_w, target_h)
}

/// Applies runtime upscale options (`4xNomosWebPhoto_RealPLKSR` / fallback `RealESRGAN`, or native `SeedVR2` Super Upscale).
#[allow(clippy::too_many_arguments)]
pub fn apply_upscale_options_to_workflow(
    workflow: &mut Value,
    hires_fix: bool,
    upscale_mode: Option<&str>,
    upscale_model_name: Option<&str>,
    seedvr2_unet: Option<&str>,
    hires_max_long_side: Option<u32>,
    src_width: u32,
    src_height: u32,
    seed: i64,
    default_prefix: &str,
) {
    if !hires_fix {
        return;
    }
    let Some(nodes) = workflow.as_object_mut() else {
        return;
    };

    if upscale_mode == Some("seedvr2") {
        if let Some(sv_unet) = seedvr2_unet.filter(|s| !s.trim().is_empty()) {
            let prefix = nodes
                .get("13")
                .and_then(|n| n.get("inputs"))
                .and_then(|i| i.get("filename_prefix"))
                .and_then(|v| v.as_str())
                .unwrap_or(default_prefix)
                .to_string();

            for old_id in ["34", "32", "35", "37", "38", "39"] {
                nodes.remove(old_id);
            }

            let area = (src_width as u64) * (src_height as u64);
            let long_side = src_width.max(src_height).max(1) as f64;
            let scale_by = if let Some(cap) = hires_max_long_side {
                if area >= 1_800_000 {
                    let target_long = (long_side * 2.0).min(cap as f64);
                    ((target_long / long_side) * 10000.0).round() / 10000.0
                } else {
                    2.0
                }
            } else {
                2.0
            };

            nodes.insert(
                "70".to_string(),
                json!({
                    "inputs": {
                        "upscale_method": "lanczos",
                        "scale_by": scale_by,
                        "image": ["12", 0]
                    },
                    "class_type": "ImageScaleBy",
                    "_meta": { "title": "Scale Image 2x (SeedVR2 Target)" }
                }),
            );
            nodes.insert(
                "71".to_string(),
                json!({
                    "inputs": {
                        "resized_images": ["70", 0]
                    },
                    "class_type": "SeedVR2Preprocess",
                    "_meta": { "title": "Pre-Process SeedVR2 Input" }
                }),
            );
            nodes.insert(
                "72".to_string(),
                json!({
                    "inputs": {
                        "vae_name": SEEDVR2_VAE_MODEL
                    },
                    "class_type": "VAELoader",
                    "_meta": { "title": "Load SeedVR2 EMA VAE" }
                }),
            );
            nodes.insert(
                "73".to_string(),
                json!({
                    "inputs": {
                        "unet_name": sv_unet,
                        "weight_dtype": "default"
                    },
                    "class_type": "UNETLoader",
                    "_meta": { "title": "Load SeedVR2 DiT Model" }
                }),
            );
            nodes.insert(
                "74".to_string(),
                json!({
                    "inputs": {
                        "pixels": ["71", 0],
                        "vae": ["72", 0],
                        "tile_size": 512,
                        "overlap": 128,
                        "temporal_size": 64,
                        "temporal_overlap": 8
                    },
                    "class_type": "VAEEncodeTiled",
                    "_meta": { "title": "VAE Encode Tiled (SeedVR2)" }
                }),
            );
            nodes.insert(
                "75".to_string(),
                json!({
                    "inputs": {
                        "model": ["73", 0],
                        "vae_conditioning": ["74", 0]
                    },
                    "class_type": "SeedVR2Conditioning",
                    "_meta": { "title": "Apply SeedVR2 Conditioning" }
                }),
            );
            nodes.insert(
                "76".to_string(),
                json!({
                    "inputs": {
                        "seed": seed.saturating_add(1),
                        "steps": 1,
                        "cfg": 1.0,
                        "sampler_name": "euler",
                        "scheduler": "simple",
                        "denoise": 1.0,
                        "model": ["73", 0],
                        "positive": ["75", 0],
                        "negative": ["75", 1],
                        "latent_image": ["74", 0]
                    },
                    "class_type": "KSampler",
                    "_meta": { "title": "SeedVR2 Super Upscale Pass" }
                }),
            );
            nodes.insert(
                "77".to_string(),
                json!({
                    "inputs": {
                        "samples": ["76", 0],
                        "vae": ["72", 0],
                        "tile_size": 512,
                        "overlap": 128,
                        "temporal_size": 64,
                        "temporal_overlap": 8
                    },
                    "class_type": "VAEDecodeTiled",
                    "_meta": { "title": "VAE Decode Tiled (SeedVR2)" }
                }),
            );
            nodes.insert(
                "78".to_string(),
                json!({
                    "inputs": {
                        "images": ["77", 0],
                        "original_resized_images": ["70", 0],
                        "color_correction_method": "lab"
                    },
                    "class_type": "SeedVR2PostProcessing",
                    "_meta": { "title": "Post-Process SeedVR2 Output" }
                }),
            );
            nodes.insert(
                "13".to_string(),
                json!({
                    "inputs": {
                        "filename_prefix": prefix,
                        "images": ["78", 0]
                    },
                    "class_type": "SaveImage",
                    "_meta": { "title": "Save Image (SeedVR2 Super Upscale)" }
                }),
            );
            return;
        }
    }

    if let Some(model_name) = upscale_model_name.filter(|s| !s.trim().is_empty()) {
        if let Some(loader) = nodes.get_mut("34").and_then(|n| n.get_mut("inputs")) {
            if let Some(obj) = loader.as_object_mut() {
                obj.insert("model_name".to_string(), json!(model_name));
            }
        }
    }
}

fn attach_flux2_sampler_chain(
    nodes: &mut Map<String, Value>,
    model_node: &str,
    pos_node: &str,
    neg_node: &str,
    latent_node: &str,
    width: u32,
    height: u32,
    steps: u32,
    cfg: f64,
    seed: i64,
) {
    let flux_steps = if steps == 0 { 4 } else { steps.clamp(4, 8) };
    let effective_cfg = if cfg > 0.0 {
        (cfg * 100.0).round() / 100.0
    } else {
        1.0
    };

    nodes.insert(
        "14".to_string(),
        json!({
            "inputs": {
                "steps": flux_steps,
                "width": width,
                "height": height
            },
            "class_type": "Flux2Scheduler",
            "_meta": { "title": format!("FLUX.2 Scheduler ({} steps)", flux_steps) }
        }),
    );
    nodes.insert(
        "15".to_string(),
        json!({
            "inputs": { "sampler_name": "euler" },
            "class_type": "KSamplerSelect",
            "_meta": { "title": "Sampler Select" }
        }),
    );
    nodes.insert(
        "16".to_string(),
        json!({
            "inputs": { "noise_seed": seed },
            "class_type": "RandomNoise",
            "_meta": { "title": "Random Noise" }
        }),
    );
    nodes.insert(
        "17".to_string(),
        json!({
            "inputs": {
                "cfg": effective_cfg,
                "model": [model_node, 0],
                "positive": [pos_node, 0],
                "negative": [neg_node, 0]
            },
            "class_type": "CFGGuider",
            "_meta": { "title": format!("CFG Guider ({:.2})", effective_cfg) }
        }),
    );
    nodes.insert(
        "11".to_string(),
        json!({
            "inputs": {
                "noise": ["16", 0],
                "guider": ["17", 0],
                "sampler": ["15", 0],
                "sigmas": ["14", 0],
                "latent_image": [latent_node, 0]
            },
            "class_type": "SamplerCustomAdvanced",
            "_meta": { "title": "FLUX.2 klein 9B Sampler" }
        }),
    );
    nodes.insert(
        "12".to_string(),
        json!({
            "inputs": {
                "samples": ["11", 0],
                "vae": ["9", 0]
            },
            "class_type": "VAEDecode",
            "_meta": { "title": "VAE Decode" }
        }),
    );
}

pub fn build_txt2img_workflow(params: &Txt2ImgParams) -> Value {
    build_txt2img_workflow_with_models(
        params,
        &params.common.model_filename,
        FLUX2_KLEIN_CLIP,
        FLUX2_KLEIN_VAE,
    )
}

fn align_to_32(v: u32) -> u32 {
    let clamped = v.max(256).min(4096);
    ((clamped + 16) / 32) * 32
}

/// Attaches native ComfyUI 0.48+ Ideogram 4.6 Dev core nodes:
/// `UNETLoader` -> optional `LoraLoaderModelOnly` chain (model-only, never CLIP) ->
/// `CLIPLoader(type="ideogram4")` -> `VAELoader(flux2-vae)` -> `CLIPTextEncode`.
fn attach_ideogram46_base_nodes(
    nodes: &mut Map<String, Value>,
    common: &CommonGenParams,
    unet_name: &str,
    clip_name: &str,
    vae_name: &str,
) -> (String, String, String) {
    let eff_unet = if unet_name.trim().is_empty() {
        IDEOGRAM46_UNET
    } else {
        unet_name
    };
    let eff_clip = if clip_name.trim().is_empty() {
        QWEN21_CLIP_INT8
    } else {
        clip_name
    };
    let eff_vae = if vae_name.trim().is_empty() {
        FLUX2_KLEIN_VAE
    } else {
        vae_name
    };

    nodes.insert(
        "7".to_string(),
        json!({
            "inputs": {
                "unet_name": eff_unet,
                "weight_dtype": "default"
            },
            "class_type": "UNETLoader",
            "_meta": { "title": "Load Ideogram 4.6 Dev UNet (INT8 ConvRot)" }
        }),
    );

    let mut model_out = "7".to_string();
    let mut lora_idx = 0usize;
    for slot in &common.selected_loras {
        if !slot.on || slot.weight.abs() < 1e-4 {
            continue;
        }
        let low = slot.name.to_ascii_lowercase();
        if !low.contains("ideogram")
            && !low.contains("ideogram46_loras")
            && !low.contains("id4.6_up_lora")
            && !low.contains("id46dev_")
            && !low.contains("albe_v3")
            && !low.contains("friendlysketch_ideogram")
        {
            continue;
        }
        lora_idx += 1;
        let node_id = format!("{}", 20 + lora_idx);
        nodes.insert(
            node_id.clone(),
            json!({
                "inputs": {
                    "model": [model_out, 0],
                    "lora_name": slot.name,
                    "strength_model": slot.weight.clamp(-2.0, 2.0)
                },
                "class_type": "LoraLoaderModelOnly",
                "_meta": { "title": format!("Ideogram 4.6 LoRA #{lora_idx} (Model Only)") }
            }),
        );
        model_out = node_id;
    }

    nodes.insert(
        "8".to_string(),
        json!({
            "inputs": {
                "clip_name": eff_clip,
                "type": "ideogram4",
                "device": "default"
            },
            "class_type": "CLIPLoader",
            "_meta": { "title": "Load Qwen3-VL-8B Text Encoder (ideogram4)" }
        }),
    );
    nodes.insert(
        "9".to_string(),
        json!({
            "inputs": { "vae_name": eff_vae },
            "class_type": "VAELoader",
            "_meta": { "title": "Load FLUX.2 VAE (Ideogram 4.6)" }
        }),
    );
    nodes.insert(
        "4".to_string(),
        json!({
            "inputs": {
                "text": common.prompt,
                "clip": ["8", 0]
            },
            "class_type": "CLIPTextEncode",
            "_meta": { "title": "Ideogram 4.6 Prompt" }
        }),
    );

    (model_out, "4".to_string(), "9".to_string())
}

fn attach_ideogram46_sampler_and_save(
    nodes: &mut Map<String, Value>,
    model_node: &str,
    pos_node: &str,
    vae_node: &str,
    latent_node: &str,
    width: u32,
    height: u32,
    steps: u32,
    seed: i64,
    tiled_vae: bool,
    filename_prefix: &str,
) -> String {
    let eff_steps = if steps == 0 { 12 } else { steps.clamp(2, 40) };
    nodes.insert(
        "14".to_string(),
        json!({
            "inputs": {
                "steps": eff_steps,
                "width": width,
                "height": height,
                "mu": 1.25,
                "std": 2.25,
                "alpha": 0.25
            },
            "class_type": "Ideogram4Scheduler",
            "_meta": { "title": format!("Ideogram 4.6 Scheduler ({eff_steps} steps)") }
        }),
    );
    nodes.insert(
        "15".to_string(),
        json!({
            "inputs": { "sampler_name": "euler" },
            "class_type": "KSamplerSelect",
            "_meta": { "title": "Sampler Select (euler)" }
        }),
    );
    nodes.insert(
        "16".to_string(),
        json!({
            "inputs": { "noise_seed": seed },
            "class_type": "RandomNoise",
            "_meta": { "title": "Random Noise" }
        }),
    );
    nodes.insert(
        "17".to_string(),
        json!({
            "inputs": {
                "model": [model_node, 0],
                "conditioning": [pos_node, 0]
            },
            "class_type": "BasicGuider",
            "_meta": { "title": "Basic Guider (Ideogram 4.6, 1-pass)" }
        }),
    );
    nodes.insert(
        "11".to_string(),
        json!({
            "inputs": {
                "noise": ["16", 0],
                "guider": ["17", 0],
                "sampler": ["15", 0],
                "sigmas": ["14", 0],
                "latent_image": [latent_node, 0]
            },
            "class_type": "SamplerCustomAdvanced",
            "_meta": { "title": "Ideogram 4.6 Sampler" }
        }),
    );
    let eff_tiled_vae = tiled_vae || (width as u64) * (height as u64) > 2_500_000;
    if eff_tiled_vae {
        nodes.insert(
            "12".to_string(),
            json!({
                "inputs": {
                    "samples": ["11", 0],
                    "vae": [vae_node, 0],
                    "tile_size": 512,
                    "overlap": 64,
                    "temporal_size": 64,
                    "temporal_overlap": 8
                },
                "class_type": "VAEDecodeTiled",
                "_meta": { "title": "VAE Decode (Tiled)" }
            }),
        );
    } else {
        nodes.insert(
            "12".to_string(),
            json!({
                "inputs": {
                    "samples": ["11", 0],
                    "vae": [vae_node, 0]
                },
                "class_type": "VAEDecode",
                "_meta": { "title": "VAE Decode" }
            }),
        );
    }
    nodes.insert(
        "13".to_string(),
        json!({
            "inputs": {
                "images": ["12", 0],
                "filename_prefix": filename_prefix
            },
            "class_type": "SaveImage",
            "_meta": { "title": "Save Image" }
        }),
    );
    "12".to_string()
}

pub fn build_ideogram46_txt2img_workflow(
    params: &Txt2ImgParams,
    unet_name: &str,
    clip_name: &str,
    vae_name: &str,
) -> Value {
    let mut nodes = Map::new();
    let w = align_to_32(params.common.width);
    let h = align_to_32(params.common.height);
    let (model_node, pos_node, vae_node) =
        attach_ideogram46_base_nodes(&mut nodes, &params.common, unet_name, clip_name, vae_name);
    nodes.insert(
        "36".to_string(),
        json!({
            "inputs": {
                "width": w,
                "height": h,
                "batch_size": 1
            },
            "class_type": "EmptyFlux2LatentImage",
            "_meta": { "title": "Empty Latent (Ideogram 4.6, 32px grid)" }
        }),
    );
    attach_ideogram46_sampler_and_save(
        &mut nodes,
        &model_node,
        &pos_node,
        &vae_node,
        "36",
        w,
        h,
        params.common.steps,
        params.common.seed,
        params.common.tiled_vae,
        "XAXiX_Ideogram46_Txt2Img",
    );
    Value::Object(nodes)
}

pub fn build_ideogram46_ref2img_workflow(
    params: &Ref2ImgParams,
    unet_name: &str,
    clip_name: &str,
    vae_name: &str,
) -> Value {
    let mut nodes = Map::new();
    let w = align_to_32(params.common.width);
    let h = align_to_32(params.common.height);
    let (model_node, mut pos_node, vae_node) =
        attach_ideogram46_base_nodes(&mut nodes, &params.common, unet_name, clip_name, vae_name);

    let ref_mp = if params.common.tiled_vae { 1.0 } else { 2.0 };
    for (idx, img_path) in params.reference_images.iter().take(5).enumerate() {
        let load_id = format!("{}", 60 + idx);
        let scale_id = format!("{}", 110 + idx);
        let align_id = format!("{}", 120 + idx);
        let enc_id = format!("{}", 70 + idx);
        let ref_id = format!("{}", 80 + idx);
        nodes.insert(
            load_id.clone(),
            json!({
                "inputs": { "image": img_path },
                "class_type": "LoadImage",
                "_meta": { "title": format!("Reference Picture {}", idx + 1) }
            }),
        );
        // Auto-downscale heavy references (1 MP low-VRAM / 2 MP standard) and align to 32 px
        nodes.insert(
            scale_id.clone(),
            json!({
                "inputs": {
                    "input": [load_id, 0],
                    "scale_method": "lanczos",
                    "resize_type": "scale total pixels",
                    "resize_type.megapixels": ref_mp
                },
                "class_type": "ResizeImageMaskNode",
                "_meta": { "title": format!("Scale Reference {} ({ref_mp} MP)", idx + 1) }
            }),
        );
        nodes.insert(
            align_id.clone(),
            json!({
                "inputs": {
                    "input": [scale_id, 0],
                    "scale_method": "lanczos",
                    "resize_type": "stretch to multiple",
                    "resize_type.multiple": 32
                },
                "class_type": "ResizeImageMaskNode",
                "_meta": { "title": format!("Align Reference {} (x32)", idx + 1) }
            }),
        );
        nodes.insert(
            enc_id.clone(),
            json!({
                "inputs": {
                    "pixels": [align_id, 0],
                    "vae": [vae_node, 0]
                },
                "class_type": "VAEEncode",
                "_meta": { "title": format!("Encode Reference {}", idx + 1) }
            }),
        );
        nodes.insert(
            ref_id.clone(),
            json!({
                "inputs": {
                    "conditioning": [pos_node, 0],
                    "latent": [enc_id, 0]
                },
                "class_type": "ReferenceLatent",
                "_meta": { "title": format!("Set Reference Latent #{}", idx + 1) }
            }),
        );
        pos_node = ref_id;
    }

    nodes.insert(
        "36".to_string(),
        json!({
            "inputs": {
                "width": w,
                "height": h,
                "batch_size": 1
            },
            "class_type": "EmptyFlux2LatentImage",
            "_meta": { "title": "Empty Latent (Ideogram 4.6 Ref2Img)" }
        }),
    );
    attach_ideogram46_sampler_and_save(
        &mut nodes,
        &model_node,
        &pos_node,
        &vae_node,
        "36",
        w,
        h,
        params.common.steps,
        params.common.seed,
        params.common.tiled_vae,
        "XAXiX_Ideogram46_Ref2Img",
    );
    // Ref2Img NEVER attaches Ideogram46Snapback
    Value::Object(nodes)
}

pub fn build_ideogram46_inpaint_workflow(
    params: &InpaintParams,
    unet_name: &str,
    clip_name: &str,
    vae_name: &str,
) -> Value {
    let mut nodes = Map::new();
    let w = align_to_32(params.common.width);
    let h = align_to_32(params.common.height);

    // Clone common so we can inject mandatory Outpaint prefix and Outpaint LoRA before user LoRAs
    let mut common = params.common.clone();
    if params.ideogram_outpaint_mode {
        let trimmed = common.prompt.trim();
        let low = trimmed.to_ascii_lowercase();
        if !low.contains("replace the solid gray areas") {
            let stripped = if let Some(pos) = low.strip_prefix("outpaint the image:") {
                let _ = pos;
                trimmed["outpaint the image:".len()..].trim()
            } else {
                trimmed
            };
            common.prompt = if stripped.is_empty() {
                IDEOGRAM46_OUTPAINT_PROMPT_PREFIX.to_string()
            } else {
                format!("{IDEOGRAM46_OUTPAINT_PROMPT_PREFIX} {stripped}")
            };
        }
        let outpaint_lora_name = params
            .ideogram_outpaint_lora_rel
            .as_deref()
            .map(str::trim)
            .filter(|s| !s.is_empty())
            .unwrap_or(IDEOGRAM46_OUTPAINT_LORA_REL);
        let already_has_outpaint = common
            .selected_loras
            .iter()
            .any(|l| l.name.to_ascii_lowercase().contains("outpaint"));
        if !already_has_outpaint {
            common.selected_loras.insert(
                0,
                LoraSlot {
                    on: true,
                    name: outpaint_lora_name.to_string(),
                    weight: 0.85,
                },
            );
        }
    }

    let (model_node, mut pos_node, vae_node) =
        attach_ideogram46_base_nodes(&mut nodes, &common, unet_name, clip_name, vae_name);

    nodes.insert(
        "50".to_string(),
        json!({
            "inputs": { "image": params.original_image },
            "class_type": "LoadImage",
            "_meta": { "title": "Load Source Image (Edit)" }
        }),
    );
    nodes.insert(
        "51".to_string(),
        json!({
            "inputs": {
                "pixels": ["50", 0],
                "vae": [vae_node, 0]
            },
            "class_type": "VAEEncode",
            "_meta": { "title": "Encode Source Image" }
        }),
    );
    nodes.insert(
        "80".to_string(),
        json!({
            "inputs": {
                "conditioning": [pos_node, 0],
                "latent": ["51", 0]
            },
            "class_type": "ReferenceLatent",
            "_meta": { "title": "Set Source Reference Latent" }
        }),
    );
    pos_node = "80".to_string();

    let mask_path_opt = params
        .mask_image
        .as_deref()
        .map(str::trim)
        .filter(|s| !s.is_empty());
    let has_mask = mask_path_opt.is_some();
    let mask_output_node = if let Some(mask_path) = mask_path_opt {
        if params.ideogram_mask_as_rgb {
            nodes.insert(
                "52".to_string(),
                json!({
                    "inputs": { "image": mask_path },
                    "class_type": "LoadImage",
                    "_meta": { "title": "Load RGB Edit/Outpaint Mask" }
                }),
            );
            nodes.insert(
                "53".to_string(),
                json!({
                    "inputs": {
                        "image": ["52", 0],
                        "channel": "red"
                    },
                    "class_type": "ImageToMask",
                    "_meta": { "title": "Mask (Red: 1=Keep Generated, 0=Restore Ref)" }
                }),
            );
            Some("53")
        } else {
            nodes.insert(
                "52".to_string(),
                json!({
                    "inputs": {
                        "image": mask_path,
                        "channel": "red"
                    },
                    "class_type": "LoadImageMask",
                    "_meta": { "title": "Load Edit Mask" }
                }),
            );
            Some("52")
        }
    } else {
        None
    };

    nodes.insert(
        "36".to_string(),
        json!({
            "inputs": {
                "width": w,
                "height": h,
                "batch_size": 1
            },
            "class_type": "EmptyFlux2LatentImage",
            "_meta": { "title": "Empty Latent (Ideogram 4.6 Edit)" }
        }),
    );

    let decoded_node = attach_ideogram46_sampler_and_save(
        &mut nodes,
        &model_node,
        &pos_node,
        &vae_node,
        "36",
        w,
        h,
        common.steps,
        common.seed,
        common.tiled_vae,
        "XAXiX_Ideogram46_Edit",
    );

    let clean_snapback_ref = params
        .ideogram_snapback_reference
        .as_deref()
        .map(str::trim)
        .filter(|s| !s.is_empty());
    let snapback_ref_node = if let Some(ref_img) = clean_snapback_ref {
        nodes.insert(
            "54".to_string(),
            json!({
                "inputs": { "image": ref_img },
                "class_type": "LoadImage",
                "_meta": { "title": "Load Clean Reference (Snapback)" }
            }),
        );
        "54"
    } else {
        "50"
    };

    let is_box_edit = clean_snapback_ref.is_some();
    let use_snapback =
        params.ideogram_outpaint_mode || is_box_edit || params.ideogram_snapback.unwrap_or(true);
    if use_snapback {
        let mut sb_inputs = Map::new();
        sb_inputs.insert("image".to_string(), json!([decoded_node, 0]));
        sb_inputs.insert("reference".to_string(), json!([snapback_ref_node, 0]));
        if let Some(m_node) = mask_output_node {
            sb_inputs.insert("mask".to_string(), json!([m_node, 0]));
        }
        if params.ideogram_outpaint_mode {
            sb_inputs.insert("change_threshold".to_string(), json!(255.0));
            sb_inputs.insert("blur".to_string(), json!(0.0));
            sb_inputs.insert("feather".to_string(), json!(24.0));
        } else if is_box_edit {
            sb_inputs.insert("change_threshold".to_string(), json!(255.0));
            sb_inputs.insert("blur".to_string(), json!(0.0));
            sb_inputs.insert(
                "feather".to_string(),
                json!(params.ideogram_box_feather.unwrap_or(20.0)),
            );
        } else {
            let _ = has_mask;
            sb_inputs.insert("change_threshold".to_string(), json!(15.0));
            sb_inputs.insert("blur".to_string(), json!(8.0));
            sb_inputs.insert("feather".to_string(), json!(60.0));
        }
        sb_inputs.insert("shade_match".to_string(), json!(true));
        nodes.insert(
            "90".to_string(),
            json!({
                "inputs": sb_inputs,
                "class_type": "Ideogram46Snapback",
                "_meta": { "title": "Ideogram 4.6 Snapback (Preserve Unchanged)" }
            }),
        );
        if let Some(save_node) = nodes.get_mut("13").and_then(|v| v.get_mut("inputs")) {
            save_node["images"] = json!(["90", 0]);
        }
    }

    Value::Object(nodes)
}

pub fn build_txt2img_workflow_with_models(
    params: &Txt2ImgParams,
    unet_name: &str,
    clip_name: &str,
    vae_name: &str,
) -> Value {
    if is_ideogram46_image_engine(unet_name, params.common.image_engine.as_deref()) {
        return build_ideogram46_txt2img_workflow(params, unet_name, clip_name, vae_name);
    }
    if is_qwen21_image_engine(unet_name, params.common.image_engine.as_deref()) {
        return build_qwen21_txt2img_workflow(params, unet_name, clip_name, vae_name);
    }
    if is_moss_image_engine(unet_name, params.common.image_engine.as_deref()) {
        return build_moss_txt2img_workflow(params, unet_name, clip_name, vae_name);
    }
    let mut nodes = Map::new();
    let (model_node, _clip_node, pos_node, neg_node) =
        attach_base_flux2_nodes(&mut nodes, &params.common, unet_name, clip_name, vae_name);

    nodes.insert(
        "36".to_string(),
        json!({
            "inputs": {
                "width": params.common.width,
                "height": params.common.height,
                "batch_size": 1
            },
            "class_type": "EmptyFlux2LatentImage",
            "_meta": { "title": "Empty FLUX.2 Latent" }
        }),
    );

    attach_flux2_sampler_chain(
        &mut nodes,
        &model_node,
        &pos_node,
        &neg_node,
        "36",
        params.common.width,
        params.common.height,
        params.common.steps,
        params.common.cfg,
        params.common.seed,
    );

    attach_hires_or_save_flux2(
        &mut nodes,
        &model_node,
        &pos_node,
        &neg_node,
        "12",
        params.common.seed,
        params.common.hires_fix,
        params.common.tiled_vae,
        params.common.hires_max_long_side,
        params.common.width,
        params.common.height,
        "XAXiX_Klein9B_Txt2Img",
    );

    Value::Object(nodes)
}

pub fn build_ref2img_workflow(params: &Ref2ImgParams) -> Value {
    build_ref2img_workflow_with_models(
        params,
        &params.common.model_filename,
        FLUX2_KLEIN_CLIP,
        FLUX2_KLEIN_VAE,
    )
}

pub fn build_ref2img_workflow_with_models(
    params: &Ref2ImgParams,
    unet_name: &str,
    clip_name: &str,
    vae_name: &str,
) -> Value {
    if is_ideogram46_image_engine(unet_name, params.common.image_engine.as_deref()) {
        return build_ideogram46_ref2img_workflow(params, unet_name, clip_name, vae_name);
    }
    if is_qwen21_image_engine(unet_name, params.common.image_engine.as_deref()) {
        return build_qwen21_ref2img_workflow(params, unet_name, clip_name, vae_name);
    }
    if is_moss_image_engine(unet_name, params.common.image_engine.as_deref()) {
        return build_moss_ref2img_workflow(params, unet_name, clip_name, vae_name);
    }
    let mut nodes = Map::new();
    let (model_node, _clip_node, mut pos_node, mut neg_node) =
        attach_base_flux2_nodes(&mut nodes, &params.common, unet_name, clip_name, vae_name);

    let has_nag = nodes.contains_key("41");
    let ref_count = params.reference_images.iter().take(4).count();
    let ref_megapixels = match ref_count {
        0 | 1 => 1.0,
        _ => 0.75,
    };

    for (idx, ref_img) in params.reference_images.iter().take(4).enumerate() {
        let load_id = format!("{}", 101 + idx);
        let scale_id = format!("{}", 110 + idx);
        let enc_id = format!("{}", 120 + idx);
        let ref_pos_id = format!("{}", 130 + idx);
        let ref_neg_id = format!("{}", 140 + idx);

        nodes.insert(
            load_id.clone(),
            json!({
                "inputs": { "image": ref_img },
                "class_type": "LoadImage",
                "_meta": { "title": format!("Reference Image {}", idx + 1) }
            }),
        );
        nodes.insert(
            scale_id.clone(),
            json!({
                "inputs": {
                    "upscale_method": "lanczos",
                    "megapixels": ref_megapixels,
                    "resolution_steps": 16,
                    "image": [load_id, 0]
                },
                "class_type": "ImageScaleToTotalPixels",
                "_meta": { "title": format!("Scale Reference {}", idx + 1) }
            }),
        );
        nodes.insert(
            enc_id.clone(),
            json!({
                "inputs": {
                    "pixels": [scale_id, 0],
                    "vae": ["9", 0]
                },
                "class_type": "VAEEncode",
                "_meta": { "title": format!("Encode Reference {}", idx + 1) }
            }),
        );
        nodes.insert(
            ref_pos_id.clone(),
            json!({
                "inputs": {
                    "conditioning": [pos_node, 0],
                    "latent": [enc_id, 0]
                },
                "class_type": "ReferenceLatent",
                "_meta": { "title": format!("Positive ReferenceLatent {}", idx + 1) }
            }),
        );
        pos_node = ref_pos_id;

        // When NAGuidance is active, keep negative conditioning strictly textual (do not attach
        // ReferenceLatent to neg_node, otherwise NAG subtracts reference facial features).
        if !has_nag {
            nodes.insert(
                ref_neg_id.clone(),
                json!({
                    "inputs": {
                        "conditioning": [neg_node, 0],
                        "latent": [enc_id, 0]
                    },
                    "class_type": "ReferenceLatent",
                    "_meta": { "title": format!("Negative ReferenceLatent {}", idx + 1) }
                }),
            );
            neg_node = ref_neg_id;
        }
    }

    nodes.insert(
        "36".to_string(),
        json!({
            "inputs": {
                "width": params.common.width,
                "height": params.common.height,
                "batch_size": 1
            },
            "class_type": "EmptyFlux2LatentImage",
            "_meta": { "title": "Empty FLUX.2 Latent" }
        }),
    );

    attach_flux2_sampler_chain(
        &mut nodes,
        &model_node,
        &pos_node,
        &neg_node,
        "36",
        params.common.width,
        params.common.height,
        params.common.steps,
        params.common.cfg,
        params.common.seed,
    );

    attach_hires_or_save_flux2(
        &mut nodes,
        &model_node,
        &pos_node,
        &neg_node,
        "12",
        params.common.seed,
        params.common.hires_fix,
        params.common.tiled_vae,
        params.common.hires_max_long_side,
        params.common.width,
        params.common.height,
        "XAXiX_Klein9B_Ref2Img",
    );

    Value::Object(nodes)
}

/// Вычисляет целевые размеры для режима редактирования (`edit` / `inpaint`),
/// сохраняя пропорции исходного изображения и приводя обе стороны к кратности 64 px
/// в безопасном рабочем диапазоне (512..=1536 px, ~1.0–1.3 МП).
pub fn compute_edit_target_dimensions(src_w: u32, src_h: u32) -> (u32, u32) {
    if src_w == 0 || src_h == 0 {
        return (1024, 1024);
    }

    let aspect = (src_w as f64) / (src_h as f64);
    let raw_area = (src_w as f64) * (src_h as f64);
    let min_area = 1024.0 * 1024.0;
    let max_area = 1280.0 * 1024.0;
    let clamped_area = raw_area.clamp(min_area, max_area);

    let mut ideal_w = (clamped_area * aspect).sqrt();
    let mut ideal_h = (clamped_area / aspect).sqrt();

    let max_long = 1536.0;
    let min_short = 512.0;

    let long = ideal_w.max(ideal_h);
    if long > max_long {
        let k = max_long / long;
        ideal_w *= k;
        ideal_h *= k;
    }

    let short = ideal_w.min(ideal_h);
    if short < min_short {
        let k = min_short / short;
        ideal_w *= k;
        ideal_h *= k;
        let new_long = ideal_w.max(ideal_h);
        if new_long > max_long {
            let clamp_k = max_long / new_long;
            ideal_w *= clamp_k;
            ideal_h *= clamp_k;
        }
    }

    let base_w = ((ideal_w / 64.0).round() as i32).clamp(8, 24);
    let base_h = ((ideal_h / 64.0).round() as i32).clamp(8, 24);

    let mut best_w = (base_w * 64) as u32;
    let mut best_h = (base_h * 64) as u32;
    let mut best_score = f64::MAX;

    for dw in -1..=1 {
        for dh in -1..=1 {
            let cw = ((base_w + dw).clamp(8, 24) * 64) as u32;
            let ch = ((base_h + dh).clamp(8, 24) * 64) as u32;
            let cand_aspect = (cw as f64) / (ch as f64);
            let aspect_err = ((cand_aspect - aspect).abs() / aspect.max(0.01)) * 100.0;
            let size_err = (((cw as f64) - ideal_w).abs() + ((ch as f64) - ideal_h).abs()) / 1024.0;
            let score = aspect_err + size_err * 0.15;
            if score < best_score {
                best_score = score;
                best_w = cw;
                best_h = ch;
            }
        }
    }

    (best_w, best_h)
}

/// Вычисляет целевые размеры и пропорционально смасштабированные отступы для Outpaint / Expand,
/// укладывая итоговый холст в безопасный рабочий диапазон (длинная сторона <= 1536 px)
/// с выравниванием по `align` (32 для Qwen 2.1, 64 для FLUX / MOSS).
pub fn compute_outpaint_target_dimensions(
    src_w: u32,
    src_h: u32,
    pad: &OutpaintPad,
    align: u32,
) -> (u32, u32, OutpaintPad) {
    let sw = src_w.max(64);
    let sh = src_h.max(64);
    let align = align.max(32);

    let raw_w = sw.saturating_add(pad.left).saturating_add(pad.right) as f64;
    let raw_h = sh.saturating_add(pad.top).saturating_add(pad.bottom) as f64;
    let long = raw_w.max(raw_h).max(1.0);
    let scale = (1536.0 / long).min(1.0);

    let scaled_w = raw_w * scale;
    let scaled_h = raw_h * scale;

    let align_f = align as f64;
    let min_dim = (256.0_f64).max(align_f * 4.0);
    let target_w = (((scaled_w / align_f).round() * align_f).clamp(min_dim, 1536.0)) as u32;
    let target_h = (((scaled_h / align_f).round() * align_f).clamp(min_dim, 1536.0)) as u32;

    let kx = (target_w as f64) / raw_w;
    let ky = (target_h as f64) / raw_h;

    let mut scaled_pad = OutpaintPad {
        left: ((pad.left as f64) * kx).round() as u32,
        top: ((pad.top as f64) * ky).round() as u32,
        right: ((pad.right as f64) * kx).round() as u32,
        bottom: ((pad.bottom as f64) * ky).round() as u32,
        feather: pad.feather.clamp(8, 128),
    };
    if pad.left > 0 && scaled_pad.left == 0 {
        scaled_pad.left = 1;
    }
    if pad.right > 0 && scaled_pad.right == 0 {
        scaled_pad.right = 1;
    }
    if pad.top > 0 && scaled_pad.top == 0 {
        scaled_pad.top = 1;
    }
    if pad.bottom > 0 && scaled_pad.bottom == 0 {
        scaled_pad.bottom = 1;
    }

    (target_w, target_h, scaled_pad)
}

fn resolve_outpaint_scale_and_pad(
    target_w: u32,
    target_h: u32,
    pad: &OutpaintPad,
) -> (u32, u32, u32, u32, u32, u32) {
    let max_pad_x = target_w.saturating_sub(64);
    let max_pad_y = target_h.saturating_sub(64);

    let sum_x = pad.left.saturating_add(pad.right);
    let (left, right) = if sum_x > max_pad_x && sum_x > 0 {
        let scale = (max_pad_x as f64) / (sum_x as f64);
        let l = ((pad.left as f64) * scale).floor() as u32;
        let r = max_pad_x.saturating_sub(l);
        (l, r)
    } else {
        (pad.left, pad.right)
    };

    let sum_y = pad.top.saturating_add(pad.bottom);
    let (top, bottom) = if sum_y > max_pad_y && sum_y > 0 {
        let scale = (max_pad_y as f64) / (sum_y as f64);
        let t = ((pad.top as f64) * scale).floor() as u32;
        let b = max_pad_y.saturating_sub(t);
        (t, b)
    } else {
        (pad.top, pad.bottom)
    };

    let base_w = target_w.saturating_sub(left + right).max(64);
    let base_h = target_h.saturating_sub(top + bottom).max(64);
    (base_w, base_h, left, top, right, bottom)
}

fn build_outpaint_prompt_directive(user_prompt: &str, pad: &OutpaintPad) -> String {
    let trimmed = user_prompt.trim();
    let lower = trimmed.to_lowercase();
    if lower.contains("gray") || lower.contains("grey") {
        return trimmed.to_string();
    }

    let mut side_list: Vec<&str> = Vec::new();
    if pad.left > 0 {
        side_list.push("left");
    }
    if pad.right > 0 {
        side_list.push("right");
    }
    if pad.top > 0 {
        side_list.push("top");
    }
    if pad.bottom > 0 {
        side_list.push("bottom");
    }

    let sides = match side_list.len() {
        4 => "all four sides".to_string(),
        3 => format!(
            "{}, {}, and {} sides",
            side_list[0], side_list[1], side_list[2]
        ),
        2 => format!("{} and {} sides", side_list[0], side_list[1]),
        1 => format!("{} side", side_list[0]),
        _ => "empty sides".to_string(),
    };

    if trimmed.is_empty() {
        format!(
            "Outpaint and expand the image: completely replace the solid gray empty border areas on the {sides} with a seamless, natural continuation of the scene, matching the exact lighting, background, textures, perspective, and style. Keep the original central image unchanged with zero gray borders or margins."
        )
    } else {
        format!(
            "Outpaint and expand the image: completely replace the solid gray empty border areas on the {sides} with a seamless continuation of the scene. Remove all gray borders and margins while keeping the original central image unchanged. {trimmed}"
        )
    }
}

fn attach_outpaint_composite_node(nodes: &mut Map<String, Value>, title: &str) {
    nodes.insert(
        "66".to_string(),
        json!({
            "inputs": {
                "destination": ["55", 0],
                "source": ["12", 0],
                "x": 0,
                "y": 0,
                "resize_source": false,
                "mask": ["55", 1]
            },
            "class_type": "ImageCompositeMasked",
            "_meta": { "title": title }
        }),
    );
}

fn attach_outpaint_pad_node(
    nodes: &mut Map<String, Value>,
    left: u32,
    top: u32,
    right: u32,
    bottom: u32,
    feather: u32,
) {
    nodes.insert(
        "55".to_string(),
        json!({
            "inputs": {
                "image": ["52", 0],
                "left": left,
                "top": top,
                "right": right,
                "bottom": bottom,
                "feathering": feather.clamp(8, 128)
            },
            "class_type": "ImagePadForOutpaint",
            "_meta": { "title": "Pad Image for Outpaint" }
        }),
    );
}

fn attach_masked_composite_nodes(
    nodes: &mut Map<String, Value>,
    mask_file: &str,
    target_w: u32,
    target_h: u32,
    composite_title: &str,
) {
    nodes.insert(
        "60".to_string(),
        json!({
            "inputs": {
                "image": mask_file,
                "channel": "red"
            },
            "class_type": "LoadImageMask",
            "_meta": { "title": "Load Edit Mask" }
        }),
    );
    nodes.insert(
        "63".to_string(),
        json!({
            "inputs": {
                "mask": ["60", 0]
            },
            "class_type": "MaskToImage",
            "_meta": { "title": "Mask to Image (Resize)" }
        }),
    );
    nodes.insert(
        "64".to_string(),
        json!({
            "inputs": {
                "upscale_method": "bilinear",
                "width": target_w,
                "height": target_h,
                "crop": "disabled",
                "image": ["63", 0]
            },
            "class_type": "ImageScale",
            "_meta": { "title": "Scale Edit Mask to Target Dims" }
        }),
    );
    nodes.insert(
        "65".to_string(),
        json!({
            "inputs": {
                "image": ["64", 0],
                "channel": "red"
            },
            "class_type": "ImageToMask",
            "_meta": { "title": "Image to Mask (Aligned)" }
        }),
    );
    nodes.insert(
        "61".to_string(),
        json!({
            "inputs": {
                "image": ["65", 0],
                "blur_radius": 10,
                "sigma": 4.0
            },
            "class_type": "ImageBlur",
            "_meta": { "title": "Blur Edit Mask Contour" }
        }),
    );
    nodes.insert(
        "62".to_string(),
        json!({
            "inputs": {
                "x": 0,
                "y": 0,
                "resize_source": true,
                "destination": ["52", 0],
                "source": ["12", 0],
                "mask": ["61", 0]
            },
            "class_type": "ImageCompositeMasked",
            "_meta": { "title": composite_title }
        }),
    );
}

pub fn build_inpaint_workflow(params: &InpaintParams) -> Value {
    build_inpaint_workflow_with_models(
        params,
        &params.common.model_filename,
        FLUX2_KLEIN_CLIP,
        FLUX2_KLEIN_VAE,
    )
}

pub fn build_inpaint_workflow_with_models(
    params: &InpaintParams,
    unet_name: &str,
    clip_name: &str,
    vae_name: &str,
) -> Value {
    if is_ideogram46_image_engine(unet_name, params.common.image_engine.as_deref()) {
        return build_ideogram46_inpaint_workflow(params, unet_name, clip_name, vae_name);
    }
    if is_qwen21_image_engine(unet_name, params.common.image_engine.as_deref()) {
        return build_qwen21_inpaint_workflow(params, unet_name, clip_name, vae_name);
    }
    if is_moss_image_engine(unet_name, params.common.image_engine.as_deref()) {
        return build_moss_inpaint_workflow(params, unet_name, clip_name, vae_name);
    }
    let mut nodes = Map::new();
    let active_outpaint = params.outpaint_pad.as_ref().filter(|p| p.has_padding());
    let flux_common = if let Some(pad) = active_outpaint {
        let mut c = params.common.clone();
        c.prompt = build_outpaint_prompt_directive(&params.common.prompt, pad);
        c
    } else {
        params.common.clone()
    };
    let (model_node, _clip_node, mut pos_node, mut neg_node) =
        attach_base_flux2_nodes(&mut nodes, &flux_common, unet_name, clip_name, vae_name);

    let has_mask_early = params
        .mask_image
        .as_deref()
        .map(|m| !m.trim().is_empty())
        .unwrap_or(false);

    // Multi-panel comic mode (FLUX.2 Klein 9B): process each panel independently at high resolution
    // to eliminate cross-panel attention bleed, then paste back onto the original comic page gutters.
    if !params.comic_panels.is_empty() && active_outpaint.is_none() && !has_mask_early {
        nodes.insert(
            "50".to_string(),
            json!({
                "inputs": { "image": params.original_image },
                "class_type": "LoadImage",
                "_meta": { "title": "Load Source Comic Page" }
            }),
        );
        let has_nag = nodes.contains_key("41");
        // Multi-panel comic art2real MUST start from EmptyLatent (denoise=1.0) so Flow-Matching
        // models can fully leave the 2D drawn domain; ReferenceLatent locks pose/composition.
        let use_partial_denoise = false;
        let clamped_denoise = 1.0_f64;
        let flux_steps = if params.common.steps == 0 {
            6
        } else {
            params.common.steps.clamp(4, 8)
        };
        let effective_cfg = if params.common.cfg > 0.0 {
            (params.common.cfg * 100.0).round() / 100.0
        } else {
            1.0
        };
        nodes.insert(
            "15".to_string(),
            json!({
                "inputs": { "sampler_name": "euler" },
                "class_type": "KSamplerSelect",
                "_meta": { "title": "Sampler Select" }
            }),
        );

        let mut canvas_node = "50".to_string();
        for (idx, panel) in params.comic_panels.iter().enumerate() {
            let base = 700 + idx * 20;
            let crop_id = format!("{}", base + 1);
            let scale_up_id = format!("{}", base + 2);
            let enc_id = format!("{}", base + 3);
            let pos_ref_id = format!("{}", base + 4);
            let neg_ref_id = format!("{}", base + 5);
            let sched_id = format!("{}", base + 6);
            let split_id = format!("{}", base + 7);
            let noise_id = format!("{}", base + 8);
            let guider_id = format!("{}", base + 9);
            let empty_id = format!("{}", base + 10);
            let sampler_id = format!("{}", base + 11);
            let decode_id = format!("{}", base + 12);
            let scale_back_id = format!("{}", base + 13);
            let comp_id = format!("{}", base + 14);

            let (pw, ph) = compute_panel_render_dims(panel.width, panel.height, 16);

            nodes.insert(
                crop_id.clone(),
                json!({
                    "inputs": {
                        "image": ["50", 0],
                        "width": panel.width,
                        "height": panel.height,
                        "x": panel.x,
                        "y": panel.y
                    },
                    "class_type": "ImageCrop",
                    "_meta": { "title": format!("Crop Comic Panel {}", idx + 1) }
                }),
            );
            nodes.insert(
                scale_up_id.clone(),
                json!({
                    "inputs": {
                        "upscale_method": "lanczos",
                        "width": pw,
                        "height": ph,
                        "crop": "disabled",
                        "image": [crop_id, 0]
                    },
                    "class_type": "ImageScale",
                    "_meta": { "title": format!("Scale Panel {} ({pw}x{ph})", idx + 1) }
                }),
            );
            nodes.insert(
                enc_id.clone(),
                json!({
                    "inputs": {
                        "pixels": [scale_up_id, 0],
                        "vae": ["9", 0]
                    },
                    "class_type": "VAEEncode",
                    "_meta": { "title": format!("Encode Panel {}", idx + 1) }
                }),
            );
            nodes.insert(
                pos_ref_id.clone(),
                json!({
                    "inputs": {
                        "conditioning": [pos_node, 0],
                        "latent": [enc_id, 0]
                    },
                    "class_type": "ReferenceLatent",
                    "_meta": { "title": format!("Panel {} Positive Ref", idx + 1) }
                }),
            );
            let panel_neg = if !has_nag {
                nodes.insert(
                    neg_ref_id.clone(),
                    json!({
                        "inputs": {
                            "conditioning": [neg_node, 0],
                            "latent": [enc_id, 0]
                        },
                        "class_type": "ReferenceLatent",
                        "_meta": { "title": format!("Panel {} Negative Ref", idx + 1) }
                    }),
                );
                neg_ref_id
            } else {
                neg_node.clone()
            };

            nodes.insert(
                sched_id.clone(),
                json!({
                    "inputs": { "steps": flux_steps, "width": pw, "height": ph },
                    "class_type": "Flux2Scheduler",
                    "_meta": { "title": format!("Panel {} Scheduler", idx + 1) }
                }),
            );
            let (sigmas_ref, latent_ref) = if use_partial_denoise {
                nodes.insert(
                    split_id.clone(),
                    json!({
                        "inputs": { "sigmas": [sched_id, 0], "denoise": clamped_denoise },
                        "class_type": "SplitSigmasDenoise",
                        "_meta": { "title": format!("Panel {} Partial Denoise ({:.2})", idx + 1, clamped_denoise) }
                    }),
                );
                (json!([split_id, 1]), json!([enc_id, 0]))
            } else {
                nodes.insert(
                    empty_id.clone(),
                    json!({
                        "inputs": { "width": pw, "height": ph, "batch_size": 1 },
                        "class_type": "EmptyFlux2LatentImage",
                        "_meta": { "title": format!("Panel {} Empty Latent", idx + 1) }
                    }),
                );
                (json!([sched_id, 0]), json!([empty_id, 0]))
            };

            nodes.insert(
                noise_id.clone(),
                json!({
                    "inputs": { "noise_seed": params.common.seed.wrapping_add(idx as i64) },
                    "class_type": "RandomNoise",
                    "_meta": { "title": format!("Panel {} Noise", idx + 1) }
                }),
            );
            nodes.insert(
                guider_id.clone(),
                json!({
                    "inputs": {
                        "cfg": effective_cfg,
                        "model": [model_node, 0],
                        "positive": [pos_ref_id, 0],
                        "negative": [panel_neg, 0]
                    },
                    "class_type": "CFGGuider",
                    "_meta": { "title": format!("Panel {} CFG Guider", idx + 1) }
                }),
            );
            nodes.insert(
                sampler_id.clone(),
                json!({
                    "inputs": {
                        "noise": [noise_id, 0],
                        "guider": [guider_id, 0],
                        "sampler": ["15", 0],
                        "sigmas": sigmas_ref,
                        "latent_image": latent_ref
                    },
                    "class_type": "SamplerCustomAdvanced",
                    "_meta": { "title": format!("Panel {} Sampler", idx + 1) }
                }),
            );
            nodes.insert(
                decode_id.clone(),
                json!({
                    "inputs": { "samples": [sampler_id, 0], "vae": ["9", 0] },
                    "class_type": "VAEDecode",
                    "_meta": { "title": format!("Panel {} Decode", idx + 1) }
                }),
            );
            nodes.insert(
                scale_back_id.clone(),
                json!({
                    "inputs": {
                        "upscale_method": "lanczos",
                        "width": panel.width,
                        "height": panel.height,
                        "crop": "disabled",
                        "image": [decode_id, 0]
                    },
                    "class_type": "ImageScale",
                    "_meta": { "title": format!("Restore Panel {} Size", idx + 1) }
                }),
            );
            nodes.insert(
                comp_id.clone(),
                json!({
                    "inputs": {
                        "destination": [canvas_node, 0],
                        "source": [scale_back_id, 0],
                        "x": panel.x,
                        "y": panel.y,
                        "resize_source": false
                    },
                    "class_type": "ImageCompositeMasked",
                    "_meta": { "title": format!("Paste Panel {} onto Page", idx + 1) }
                }),
            );
            canvas_node = comp_id;
        }

        attach_hires_or_save_flux2(
            &mut nodes,
            &model_node,
            &pos_node,
            &neg_node,
            &canvas_node,
            params.common.seed,
            params.common.hires_fix,
            params.common.tiled_vae,
            params.common.hires_max_long_side,
            params.common.width,
            params.common.height,
            "XAXiX_Klein9B_Edit",
        );
        return Value::Object(nodes);
    }

    let (scale_w, scale_h, base_img_node) = if let Some(pad) = active_outpaint {
        let (bw, bh, left, top, right, bottom) =
            resolve_outpaint_scale_and_pad(params.common.width, params.common.height, pad);
        attach_outpaint_pad_node(&mut nodes, left, top, right, bottom, pad.feather);
        (bw, bh, "55")
    } else {
        (params.common.width, params.common.height, "52")
    };

    // Source image scaled to exact target (or pre-pad) dimensions
    nodes.insert(
        "50".to_string(),
        json!({
            "inputs": { "image": params.original_image },
            "class_type": "LoadImage",
            "_meta": { "title": "Load Source Image" }
        }),
    );
    nodes.insert(
        "52".to_string(),
        json!({
            "inputs": {
                "upscale_method": "lanczos",
                "width": scale_w,
                "height": scale_h,
                "crop": "disabled",
                "image": ["50", 0]
            },
            "class_type": "ImageScale",
            "_meta": { "title": "Scale Source to Target Dims" }
        }),
    );
    nodes.insert(
        "51".to_string(),
        json!({
            "inputs": {
                "pixels": [base_img_node, 0],
                "vae": ["9", 0]
            },
            "class_type": "VAEEncode",
            "_meta": { "title": "Encode Source Image" }
        }),
    );

    // Attach ReferenceLatent of the source image for identity/composition preservation
    let has_nag = nodes.contains_key("41");
    nodes.insert(
        "53".to_string(),
        json!({
            "inputs": {
                "conditioning": [pos_node, 0],
                "latent": ["51", 0]
            },
            "class_type": "ReferenceLatent",
            "_meta": { "title": "Edit Positive ReferenceLatent" }
        }),
    );
    pos_node = "53".to_string();
    if !has_nag {
        nodes.insert(
            "54".to_string(),
            json!({
                "inputs": {
                    "conditioning": [neg_node, 0],
                    "latent": ["51", 0]
                },
                "class_type": "ReferenceLatent",
                "_meta": { "title": "Edit Negative ReferenceLatent" }
            }),
        );
        neg_node = "54".to_string();
    }

    // Extra reference images (up to 3) chained via ReferenceLatent
    for (idx, ref_img) in params
        .reference_images
        .iter()
        .filter(|s| !s.trim().is_empty())
        .take(3)
        .enumerate()
    {
        let load_id = format!("{}", 151 + idx);
        let scale_id = format!("{}", 161 + idx);
        let enc_id = format!("{}", 171 + idx);
        let ref_pos_id = format!("{}", 181 + idx);
        let ref_neg_id = format!("{}", 191 + idx);

        nodes.insert(
            load_id.clone(),
            json!({
                "inputs": { "image": ref_img },
                "class_type": "LoadImage",
                "_meta": { "title": format!("Edit Reference Image {}", idx + 2) }
            }),
        );
        nodes.insert(
            scale_id.clone(),
            json!({
                "inputs": {
                    "upscale_method": "lanczos",
                    "megapixels": 0.75,
                    "resolution_steps": 16,
                    "image": [load_id, 0]
                },
                "class_type": "ImageScaleToTotalPixels",
                "_meta": { "title": format!("Scale Edit Reference {}", idx + 2) }
            }),
        );
        nodes.insert(
            enc_id.clone(),
            json!({
                "inputs": {
                    "pixels": [scale_id, 0],
                    "vae": ["9", 0]
                },
                "class_type": "VAEEncode",
                "_meta": { "title": format!("Encode Edit Reference {}", idx + 2) }
            }),
        );
        nodes.insert(
            ref_pos_id.clone(),
            json!({
                "inputs": {
                    "conditioning": [pos_node, 0],
                    "latent": [enc_id, 0]
                },
                "class_type": "ReferenceLatent",
                "_meta": { "title": format!("Edit Positive ReferenceLatent {}", idx + 2) }
            }),
        );
        pos_node = ref_pos_id;

        if !has_nag {
            nodes.insert(
                ref_neg_id.clone(),
                json!({
                    "inputs": {
                        "conditioning": [neg_node, 0],
                        "latent": [enc_id, 0]
                    },
                    "class_type": "ReferenceLatent",
                    "_meta": { "title": format!("Edit Negative ReferenceLatent {}", idx + 2) }
                }),
            );
            neg_node = ref_neg_id;
        }
    }

    // Native FLUX.2 Klein Edit MUST start from EmptyFlux2LatentImage + full Flux2Scheduler
    // (ReferenceLatent locks composition/poses; VAEEncode + SplitSigmasDenoise freezes 2D art style).
    nodes.insert(
        "36".to_string(),
        json!({
            "inputs": {
                "width": params.common.width,
                "height": params.common.height,
                "batch_size": 1
            },
            "class_type": "EmptyFlux2LatentImage",
            "_meta": { "title": "Empty FLUX.2 Latent" }
        }),
    );

    attach_flux2_sampler_chain(
        &mut nodes,
        &model_node,
        &pos_node,
        &neg_node,
        "36",
        params.common.width,
        params.common.height,
        params.common.steps,
        params.common.cfg,
        params.common.seed,
    );

    let has_mask = params
        .mask_image
        .as_deref()
        .map(|m| !m.trim().is_empty())
        .unwrap_or(false);

    // Preserve crisp original center while blending generated outpaint borders via ImagePadForOutpaint feather mask.
    let final_image_node = if active_outpaint.is_some() {
        attach_outpaint_composite_node(&mut nodes, "Composite Outpaint Border (FLUX.2)");
        "66"
    } else if has_mask {
        let mask_file = params.mask_image.as_deref().unwrap_or_default();
        attach_masked_composite_nodes(
            &mut nodes,
            mask_file,
            params.common.width,
            params.common.height,
            "Composite Masked Edit",
        );
        "62"
    } else {
        "12"
    };

    attach_hires_or_save_flux2(
        &mut nodes,
        &model_node,
        &pos_node,
        &neg_node,
        final_image_node,
        params.common.seed,
        params.common.hires_fix,
        params.common.tiled_vae,
        params.common.hires_max_long_side,
        params.common.width,
        params.common.height,
        "XAXiX_Klein9B_Edit",
    );

    Value::Object(nodes)
}

/// Builds a `CLIPLoader` (or `CLIPLoaderGGUF`) node with `type: "moss_image"`.
pub fn build_moss_clip_loader(clip_filename: &str) -> Value {
    let is_gguf = clip_filename.to_lowercase().ends_with(".gguf");
    if is_gguf {
        json!({
            "inputs": {
                "clip_name": clip_filename,
                "type": "moss_image"
            },
            "class_type": "CLIPLoaderGGUF",
            "_meta": { "title": "Load MOSS-Image Qwen3.5-9B CLIP (GGUF)" }
        })
    } else {
        json!({
            "inputs": {
                "clip_name": clip_filename,
                "type": "moss_image",
                "device": "default"
            },
            "class_type": "CLIPLoader",
            "_meta": { "title": "Load MOSS-Image Qwen3.5-9B CLIP" }
        })
    }
}

fn effective_moss_negative(neg: Option<&str>) -> String {
    let trimmed = neg.unwrap_or("").trim();
    if trimmed.is_empty() {
        DEFAULT_MOSS_NEGATIVE_PROMPT.to_string()
    } else {
        trimmed.to_string()
    }
}

#[allow(clippy::too_many_arguments)]
fn attach_hires_or_save_moss(
    nodes: &mut Map<String, Value>,
    model_node: &str,
    pos_node: &str,
    neg_node: &str,
    source_image_node: &str,
    seed: i64,
    hires_fix: bool,
    tiled_vae: bool,
    hires_max_long_side: Option<u32>,
    src_width: u32,
    src_height: u32,
    hires_cfg: f64,
    hires_sampler: &str,
    hires_scheduler: &str,
    filename_prefix: &str,
) {
    if !hires_fix {
        nodes.insert(
            "13".to_string(),
            json!({
                "inputs": {
                    "filename_prefix": filename_prefix,
                    "images": [source_image_node, 0]
                },
                "class_type": "SaveImage",
                "_meta": { "title": "Save Image (MOSS)" }
            }),
        );
        return;
    }

    let area = (src_width as u64) * (src_height as u64);
    let long_side = src_width.max(src_height).max(1) as f64;
    let scale_by = if let Some(cap) = hires_max_long_side {
        if area >= 1_800_000 {
            let target_long = (long_side * 2.0).min(cap as f64);
            ((target_long / (long_side * 4.0)) * 10000.0).round() / 10000.0
        } else {
            0.5
        }
    } else {
        0.5
    };
    let use_tiled = tiled_vae || area >= 1_800_000;

    nodes.insert(
        "34".to_string(),
        json!({
            "inputs": { "model_name": DEFAULT_UPSCALE_MODEL },
            "class_type": "UpscaleModelLoader",
            "_meta": { "title": "Load Upscale Model" }
        }),
    );
    nodes.insert(
        "32".to_string(),
        json!({
            "inputs": {
                "upscale_model": ["34", 0],
                "image": [source_image_node, 0]
            },
            "class_type": "ImageUpscaleWithModel",
            "_meta": { "title": "Upscale Image 4x" }
        }),
    );
    nodes.insert(
        "35".to_string(),
        json!({
            "inputs": {
                "upscale_method": "lanczos",
                "scale_by": scale_by,
                "image": ["32", 0]
            },
            "class_type": "ImageScaleBy",
            "_meta": { "title": "Scale Down to 2x (OOM-Safe)" }
        }),
    );
    nodes.insert(
        "37".to_string(),
        if use_tiled {
            json!({
                "inputs": {
                    "pixels": ["35", 0],
                    "vae": ["9", 0],
                    "tile_size": 512,
                    "overlap": 64,
                    "temporal_size": 64,
                    "temporal_overlap": 8
                },
                "class_type": "VAEEncodeTiled",
                "_meta": { "title": "VAE Encode Tiled (Hires)" }
            })
        } else {
            json!({
                "inputs": {
                    "pixels": ["35", 0],
                    "vae": ["9", 0]
                },
                "class_type": "VAEEncode",
                "_meta": { "title": "VAE Encode (Hires)" }
            })
        },
    );
    nodes.insert(
        "38".to_string(),
        json!({
            "inputs": {
                "seed": seed.saturating_add(1),
                "steps": 8,
                "cfg": hires_cfg,
                "sampler_name": hires_sampler,
                "scheduler": hires_scheduler,
                "denoise": 0.16,
                "model": [model_node, 0],
                "positive": [pos_node, 0],
                "negative": [neg_node, 0],
                "latent_image": ["37", 0]
            },
            "class_type": "KSampler",
            "_meta": { "title": "MOSS Hires Detail Pass" }
        }),
    );
    nodes.insert(
        "39".to_string(),
        if use_tiled {
            json!({
                "inputs": {
                    "samples": ["38", 0],
                    "vae": ["9", 0],
                    "tile_size": 512,
                    "overlap": 64,
                    "temporal_size": 64,
                    "temporal_overlap": 8
                },
                "class_type": "VAEDecodeTiled",
                "_meta": { "title": "VAE Decode Tiled (Hires)" }
            })
        } else {
            json!({
                "inputs": {
                    "samples": ["38", 0],
                    "vae": ["9", 0]
                },
                "class_type": "VAEDecode",
                "_meta": { "title": "VAE Decode (Hires)" }
            })
        },
    );
    nodes.insert(
        "13".to_string(),
        json!({
            "inputs": {
                "filename_prefix": filename_prefix,
                "images": ["39", 0]
            },
            "class_type": "SaveImage",
            "_meta": { "title": "Save Image (MOSS Hires 2x)" }
        }),
    );
}

/// Text-to-Image workflow for `MOSS Image` (`PornMaster_Moss_MIX_V2_int8_convrot.safetensors`).
pub fn build_moss_txt2img_workflow(
    params: &Txt2ImgParams,
    unet_name: &str,
    clip_name: &str,
    vae_name: &str,
) -> Value {
    let mut nodes = Map::new();
    let eff_unet = if unet_name.trim().is_empty() { MOSS_PORNMASTER_UNET } else { unet_name };
    let eff_clip = if clip_name.trim().is_empty() { MOSS_CLIP_UNCENSORED } else { clip_name };
    let eff_vae = if vae_name.trim().is_empty() { FLUX2_KLEIN_VAE } else { vae_name };

    nodes.insert("7".to_string(), build_unet_loader(eff_unet));
    nodes.insert("8".to_string(), build_moss_clip_loader(eff_clip));
    nodes.insert(
        "9".to_string(),
        json!({
            "inputs": { "vae_name": eff_vae },
            "class_type": "VAELoader",
            "_meta": { "title": "Load FLUX.2 VAE (MOSS)" }
        }),
    );

    let active_loras = filter_moss_loras(&params.common.selected_loras);
    let (model_out, clip_out, clip_slot_idx) = if !active_loras.is_empty() {
        nodes.insert(
            "18".to_string(),
            build_power_lora_loader("7", "8", &active_loras),
        );
        ("18".to_string(), "18".to_string(), 1)
    } else {
        ("7".to_string(), "8".to_string(), 0)
    };

    nodes.insert(
        "4".to_string(),
        json!({
            "inputs": {
                "text": params.common.prompt,
                "clip": [clip_out, clip_slot_idx]
            },
            "class_type": "CLIPTextEncode",
            "_meta": { "title": "MOSS Positive Prompt" }
        }),
    );
    let neg_text = effective_moss_negative(params.common.negative_prompt.as_deref());
    nodes.insert(
        "5".to_string(),
        json!({
            "inputs": {
                "text": neg_text,
                "clip": [clip_out, clip_slot_idx]
            },
            "class_type": "CLIPTextEncode",
            "_meta": { "title": "MOSS Negative Prompt" }
        }),
    );
    nodes.insert(
        "36".to_string(),
        json!({
            "inputs": {
                "width": params.common.width,
                "height": params.common.height,
                "batch_size": 1
            },
            "class_type": "EmptyFlux2LatentImage",
            "_meta": { "title": "Empty MOSS Latent" }
        }),
    );

    let moss_steps = if params.common.steps == 0 {
        25
    } else {
        params.common.steps.clamp(8, 50)
    };
    let moss_cfg = if params.common.cfg >= 1.5 {
        (params.common.cfg * 100.0).round() / 100.0
    } else {
        2.5
    };
    let moss_sampler = match params.common.sampler.trim() {
        "euler" | "er_sde" | "dpmpp_2m" | "res_multistep" => params.common.sampler.trim(),
        _ => "er_sde",
    };
    let moss_scheduler = match params.common.scheduler.trim() {
        "simple" | "normal" | "beta" | "sgm_uniform" => params.common.scheduler.trim(),
        _ => "simple",
    };

    nodes.insert(
        "11".to_string(),
        json!({
            "inputs": {
                "seed": params.common.seed,
                "steps": moss_steps,
                "cfg": moss_cfg,
                "sampler_name": moss_sampler,
                "scheduler": moss_scheduler,
                "denoise": 1.0,
                "model": [model_out, 0],
                "positive": ["4", 0],
                "negative": ["5", 0],
                "latent_image": ["36", 0]
            },
            "class_type": "KSampler",
            "_meta": { "title": format!("MOSS KSampler ({moss_steps} steps)") }
        }),
    );
    nodes.insert(
        "12".to_string(),
        json!({
            "inputs": {
                "samples": ["11", 0],
                "vae": ["9", 0]
            },
            "class_type": "VAEDecode",
            "_meta": { "title": "VAE Decode (MOSS)" }
        }),
    );

    attach_hires_or_save_moss(
        &mut nodes,
        &model_out,
        "4",
        "5",
        "12",
        params.common.seed,
        params.common.hires_fix,
        params.common.tiled_vae,
        params.common.hires_max_long_side,
        params.common.width,
        params.common.height,
        moss_cfg,
        moss_sampler,
        moss_scheduler,
        "XAXiX_MossMix_Txt2Img",
    );

    Value::Object(nodes)
}

/// Shared base loaders for `MOSS Image` without `MOSS_EDIT_LORA` (used by `SnapRef` Ref2Img).
pub fn attach_moss_snapref_base_nodes(
    nodes: &mut Map<String, Value>,
    selected_loras: &[LoraSlot],
    unet_name: &str,
    clip_name: &str,
    vae_name: &str,
) -> (String, String, u32) {
    let eff_unet = if unet_name.trim().is_empty() { MOSS_PORNMASTER_UNET } else { unet_name };
    let eff_clip = if clip_name.trim().is_empty() { MOSS_CLIP_UNCENSORED } else { clip_name };
    let eff_vae = if vae_name.trim().is_empty() { FLUX2_KLEIN_VAE } else { vae_name };

    nodes.insert("7".to_string(), build_unet_loader(eff_unet));
    nodes.insert("8".to_string(), build_moss_clip_loader(eff_clip));
    nodes.insert(
        "9".to_string(),
        json!({
            "inputs": { "vae_name": eff_vae },
            "class_type": "VAELoader",
            "_meta": { "title": "Load FLUX.2 VAE (MOSS)" }
        }),
    );

    let active_loras = filter_moss_loras(selected_loras);
    if !active_loras.is_empty() {
        nodes.insert("18".to_string(), build_power_lora_loader("7", "8", &active_loras));
        ("18".to_string(), "18".to_string(), 1u32)
    } else {
        ("7".to_string(), "8".to_string(), 0u32)
    }
}

/// Builds a `SnapRefMossAdvanced` reference-conditioning node (`ComfyUI-SnapRef-Moss`).
pub fn build_snapref_moss_node(
    model_node: &str,
    model_slot: u32,
    vae_node: &str,
    refs: &[(&str, f64)],
    strength: f64,
    fidelity: f64,
    background: &str,
    title: &str,
) -> Value {
    let mut inputs = Map::new();
    inputs.insert("model".to_string(), json!([model_node, model_slot]));
    inputs.insert("vae".to_string(), json!([vae_node, 0]));
    inputs.insert("adapter".to_string(), json!(MOSS_SNAPREF_ADAPTER));
    inputs.insert("strength".to_string(), json!((strength * 100.0).round() / 100.0));
    inputs.insert("fidelity".to_string(), json!((fidelity * 100.0).round() / 100.0));
    inputs.insert("background".to_string(), json!(background));

    for (idx, (img_node, weight)) in refs.iter().take(4).enumerate() {
        let slot = idx + 1;
        inputs.insert(format!("image_{slot}"), json!([*img_node, 0]));
        inputs.insert(
            format!("weight_{slot}"),
            json!((*weight * 100.0).round() / 100.0),
        );
    }

    json!({
        "inputs": inputs,
        "class_type": "SnapRefMossAdvanced",
        "_meta": { "title": title }
    })
}

/// Builds `SkipLayerGuidanceDiTSimple` on single layer `"22"` (official MOSS / SnapRef recipe).
pub fn build_moss_slg_node(model_node: &str, model_slot: u32, title: &str) -> Value {
    json!({
        "inputs": {
            "model": [model_node, model_slot],
            "double_layers": "",
            "single_layers": "22",
            "start_percent": 0.0,
            "end_percent": 1.0
        },
        "class_type": "SkipLayerGuidanceDiTSimple",
        "_meta": { "title": title }
    })
}

/// Helper for MOSS Edit (`Inpaint`) base loaders: UNET + `moss_image_edit_lora_rank_64_bf16` + optional user MOSS LoRAs + `SkipLayerGuidanceDiTSimple(layer 22)`.
fn attach_moss_edit_base_nodes(
    nodes: &mut Map<String, Value>,
    selected_loras: &[LoraSlot],
    unet_name: &str,
    clip_name: &str,
    vae_name: &str,
) -> (String, String, u32) {
    let eff_unet = if unet_name.trim().is_empty() { MOSS_PORNMASTER_UNET } else { unet_name };
    let eff_clip = if clip_name.trim().is_empty() { MOSS_CLIP_UNCENSORED } else { clip_name };
    let eff_vae = if vae_name.trim().is_empty() { FLUX2_KLEIN_VAE } else { vae_name };

    nodes.insert("7".to_string(), build_unet_loader(eff_unet));
    nodes.insert("8".to_string(), build_moss_clip_loader(eff_clip));
    nodes.insert(
        "9".to_string(),
        json!({
            "inputs": { "vae_name": eff_vae },
            "class_type": "VAELoader",
            "_meta": { "title": "Load FLUX.2 VAE (MOSS)" }
        }),
    );
    nodes.insert(
        "19".to_string(),
        json!({
            "inputs": {
                "model": ["7", 0],
                "lora_name": MOSS_EDIT_LORA,
                "strength_model": 1.0
            },
            "class_type": "LoraLoaderModelOnly",
            "_meta": { "title": "MOSS-Image Edit LoRA (Official rank64)" }
        }),
    );

    let active_loras = filter_moss_loras(selected_loras);
    let (pre_slg_model, clip_out, clip_slot_idx) = if !active_loras.is_empty() {
        nodes.insert(
            "18".to_string(),
            build_power_lora_loader("19", "8", &active_loras),
        );
        ("18".to_string(), "18".to_string(), 1u32)
    } else {
        ("19".to_string(), "8".to_string(), 0u32)
    };

    nodes.insert(
        "20".to_string(),
        json!({
            "inputs": {
                "model": [pre_slg_model, 0],
                "double_layers": "",
                "single_layers": "22",
                "start_percent": 0.0,
                "end_percent": 1.0
            },
            "class_type": "SkipLayerGuidanceDiTSimple",
            "_meta": { "title": "MOSS Edit SLG (Layer 22)" }
        }),
    );

    ("20".to_string(), clip_out, clip_slot_idx)
}

/// Builds a native `TextEncodeMOSSImageEdit` node with autogrown `images.image_0..N` keys.
pub fn build_moss_edit_encode_node(
    clip_node: &str,
    clip_slot: u32,
    vae_node: &str,
    prompt: &str,
    image_node_ids: &[String],
    title: &str,
) -> Value {
    let mut inputs = Map::new();
    inputs.insert("clip".to_string(), json!([clip_node, clip_slot]));
    inputs.insert("prompt".to_string(), json!(prompt));
    inputs.insert("vae".to_string(), json!([vae_node, 0]));
    inputs.insert("edit_format".to_string(), json!("Moss-Image-Edit"));
    inputs.insert("image_strength".to_string(), json!(1.0));
    for (idx, img_id) in image_node_ids.iter().take(4).enumerate() {
        inputs.insert(format!("images.image_{idx}"), json!([img_id, 0]));
    }
    json!({
        "inputs": inputs,
        "class_type": "TextEncodeMOSSImageEdit",
        "_meta": { "title": title }
    })
}

/// Reference-to-Image workflow (1..=4 refs) for `MOSS Image` via `SnapRefMossAdvanced`.
pub fn build_moss_ref2img_workflow(
    params: &Ref2ImgParams,
    unet_name: &str,
    clip_name: &str,
    vae_name: &str,
) -> Value {
    build_moss_ref2img_workflow_with_bg(params, unet_name, clip_name, vae_name, "auto")
}

/// Reference-to-Image workflow for `MOSS Image` via `SnapRefMossAdvanced` with explicit matting mode (`"auto"` or `"keep"`).
pub fn build_moss_ref2img_workflow_with_bg(
    params: &Ref2ImgParams,
    unet_name: &str,
    clip_name: &str,
    vae_name: &str,
    snapref_background: &str,
) -> Value {
    let mut nodes = Map::new();
    let (base_model_node, clip_node, clip_slot) = attach_moss_snapref_base_nodes(
        &mut nodes,
        &params.common.selected_loras,
        unet_name,
        clip_name,
        vae_name,
    );

    let mut load_ref_ids: Vec<String> = Vec::new();
    for (idx, ref_img) in params.reference_images.iter().take(4).enumerate() {
        let load_id = format!("{}", 101 + idx);
        nodes.insert(
            load_id.clone(),
            json!({
                "inputs": { "image": ref_img },
                "class_type": "LoadImage",
                "_meta": { "title": format!("MOSS SnapRef Reference {}", idx + 1) }
            }),
        );
        load_ref_ids.push(load_id);
    }

    let model_node = if load_ref_ids.is_empty() {
        nodes.insert(
            "20".to_string(),
            build_moss_slg_node(&base_model_node, 0, "MOSS Ref2Img SLG (Layer 22)"),
        );
        "20".to_string()
    } else {
        let low_prompt = params.common.prompt.to_lowercase();
        let is_nudity_or_swap = low_prompt.contains("nude")
            || low_prompt.contains("naked")
            || low_prompt.contains("topless")
            || low_prompt.contains("bare ")
            || low_prompt.contains("undressed")
            || low_prompt.contains("pussy")
            || low_prompt.contains("breasts")
            || low_prompt.contains("wearing ");
        let fidelity = if is_nudity_or_swap { 0.80 } else { 0.90 };
        let strength = 1.45;
        let bg = if snapref_background == "keep" { "keep" } else { "auto" };

        let ref_pairs: Vec<(&str, f64)> = load_ref_ids
            .iter()
            .enumerate()
            .map(|(i, id)| (id.as_str(), if i == 0 { 1.0 } else { 0.80 }))
            .collect();
        nodes.insert(
            "19".to_string(),
            build_snapref_moss_node(
                &base_model_node,
                0,
                "9",
                &ref_pairs,
                strength,
                fidelity,
                bg,
                "SnapRef Moss (Ref2Img)",
            ),
        );
        nodes.insert(
            "20".to_string(),
            build_moss_slg_node("19", 0, "MOSS SnapRef SLG (Layer 22)"),
        );
        "20".to_string()
    };

    let neg_text = effective_moss_negative(params.common.negative_prompt.as_deref());
    nodes.insert(
        "4".to_string(),
        json!({
            "inputs": { "text": params.common.prompt, "clip": [clip_node, clip_slot] },
            "class_type": "CLIPTextEncode",
            "_meta": { "title": "MOSS Positive Prompt (SnapRef Scene)" }
        }),
    );
    nodes.insert(
        "5".to_string(),
        json!({
            "inputs": { "text": neg_text, "clip": [clip_node, clip_slot] },
            "class_type": "CLIPTextEncode",
            "_meta": { "title": "MOSS Negative Prompt" }
        }),
    );

    nodes.insert(
        "36".to_string(),
        json!({
            "inputs": {
                "width": params.common.width,
                "height": params.common.height,
                "batch_size": 1
            },
            "class_type": "EmptyFlux2LatentImage",
            "_meta": { "title": "Empty MOSS Latent" }
        }),
    );

    let moss_steps = if params.common.steps == 0 {
        28
    } else {
        params.common.steps.clamp(10, 50)
    };
    let moss_cfg = if params.common.cfg >= 2.0 {
        (params.common.cfg * 100.0).round() / 100.0
    } else {
        4.0
    };

    nodes.insert(
        "11".to_string(),
        json!({
            "inputs": {
                "seed": params.common.seed,
                "steps": moss_steps,
                "cfg": moss_cfg,
                "sampler_name": "euler",
                "scheduler": "simple",
                "denoise": 1.0,
                "model": [model_node, 0],
                "positive": ["4", 0],
                "negative": ["5", 0],
                "latent_image": ["36", 0]
            },
            "class_type": "KSampler",
            "_meta": { "title": format!("MOSS Ref2Img KSampler ({moss_steps} steps)") }
        }),
    );
    nodes.insert(
        "12".to_string(),
        json!({
            "inputs": {
                "samples": ["11", 0],
                "vae": ["9", 0]
            },
            "class_type": "VAEDecode",
            "_meta": { "title": "VAE Decode (MOSS Ref2Img)" }
        }),
    );

    attach_hires_or_save_moss(
        &mut nodes,
        &model_node,
        "4",
        "5",
        "12",
        params.common.seed,
        params.common.hires_fix,
        params.common.tiled_vae,
        params.common.hires_max_long_side,
        params.common.width,
        params.common.height,
        moss_cfg,
        "euler",
        "simple",
        "XAXiX_MossMix_Ref2Img",
    );

    Value::Object(nodes)
}

/// Image Edit / Masked Inpainting workflow for `MOSS Image` via native `TextEncodeMOSSImageEdit`.
pub fn build_moss_inpaint_workflow(
    params: &InpaintParams,
    unet_name: &str,
    clip_name: &str,
    vae_name: &str,
) -> Value {
    let mut nodes = Map::new();
    let (model_node, clip_node, clip_slot) = attach_moss_edit_base_nodes(
        &mut nodes,
        &params.common.selected_loras,
        unet_name,
        clip_name,
        vae_name,
    );

    let active_outpaint = params.outpaint_pad.as_ref().filter(|p| p.has_padding());
    let (scale_w, scale_h, base_img_node) = if let Some(pad) = active_outpaint {
        let (bw, bh, left, top, right, bottom) =
            resolve_outpaint_scale_and_pad(params.common.width, params.common.height, pad);
        attach_outpaint_pad_node(&mut nodes, left, top, right, bottom, pad.feather);
        (bw, bh, "55")
    } else {
        (params.common.width, params.common.height, "52")
    };

    nodes.insert(
        "50".to_string(),
        json!({
            "inputs": { "image": params.original_image },
            "class_type": "LoadImage",
            "_meta": { "title": "Load Source Image" }
        }),
    );
    nodes.insert(
        "52".to_string(),
        json!({
            "inputs": {
                "upscale_method": "lanczos",
                "width": scale_w,
                "height": scale_h,
                "crop": "disabled",
                "image": ["50", 0]
            },
            "class_type": "ImageScale",
            "_meta": { "title": "Scale Source to Target Dims" }
        }),
    );

    let mut src_ref = vec![base_img_node.to_string()];
    for (idx, ref_img) in params
        .reference_images
        .iter()
        .filter(|s| !s.trim().is_empty())
        .take(3)
        .enumerate()
    {
        let load_id = format!("{}", 151 + idx);
        nodes.insert(
            load_id.clone(),
            json!({
                "inputs": { "image": ref_img },
                "class_type": "LoadImage",
                "_meta": { "title": format!("MOSS Edit Reference {}", idx + 1) }
            }),
        );
        src_ref.push(load_id);
    }

    let moss_prompt = if let Some(pad) = active_outpaint {
        build_outpaint_prompt_directive(&params.common.prompt, pad)
    } else {
        params.common.prompt.clone()
    };
    let neg_text = effective_moss_negative(params.common.negative_prompt.as_deref());
    nodes.insert(
        "4".to_string(),
        build_moss_edit_encode_node(
            &clip_node,
            clip_slot,
            "9",
            &moss_prompt,
            &src_ref,
            "MOSS Edit Positive",
        ),
    );
    nodes.insert(
        "5".to_string(),
        build_moss_edit_encode_node(
            &clip_node,
            clip_slot,
            "9",
            &neg_text,
            &src_ref,
            "MOSS Edit Negative",
        ),
    );
    nodes.insert(
        "36".to_string(),
        json!({
            "inputs": {
                "width": params.common.width,
                "height": params.common.height,
                "batch_size": 1
            },
            "class_type": "EmptyFlux2LatentImage",
            "_meta": { "title": "Empty MOSS Latent" }
        }),
    );

    let moss_steps = if params.common.steps == 0 {
        28
    } else {
        params.common.steps.clamp(10, 50)
    };
    let moss_cfg = if params.common.cfg >= 2.0 {
        (params.common.cfg * 100.0).round() / 100.0
    } else {
        4.0
    };

    nodes.insert(
        "11".to_string(),
        json!({
            "inputs": {
                "seed": params.common.seed,
                "steps": moss_steps,
                "cfg": moss_cfg,
                "sampler_name": "euler",
                "scheduler": "normal",
                "denoise": 1.0,
                "model": [model_node, 0],
                "positive": ["4", 0],
                "negative": ["5", 0],
                "latent_image": ["36", 0]
            },
            "class_type": "KSampler",
            "_meta": { "title": format!("MOSS Edit KSampler ({moss_steps} steps)") }
        }),
    );
    nodes.insert(
        "12".to_string(),
        json!({
            "inputs": {
                "samples": ["11", 0],
                "vae": ["9", 0]
            },
            "class_type": "VAEDecode",
            "_meta": { "title": "VAE Decode (MOSS Edit)" }
        }),
    );

    let has_mask = params
        .mask_image
        .as_deref()
        .map(|m| !m.trim().is_empty())
        .unwrap_or(false);

    let final_image_node = if active_outpaint.is_some() {
        attach_outpaint_composite_node(&mut nodes, "Composite Outpaint Border (MOSS)");
        "66"
    } else if has_mask {
        let mask_file = params.mask_image.as_deref().unwrap_or_default();
        attach_masked_composite_nodes(
            &mut nodes,
            mask_file,
            params.common.width,
            params.common.height,
            "Composite Masked MOSS Edit",
        );
        "62"
    } else {
        "12"
    };

    attach_hires_or_save_moss(
        &mut nodes,
        &model_node,
        "4",
        "5",
        final_image_node,
        params.common.seed,
        params.common.hires_fix,
        params.common.tiled_vae,
        params.common.hires_max_long_side,
        params.common.width,
        params.common.height,
        moss_cfg,
        "euler",
        "normal",
        "XAXiX_MossMix_Edit",
    );

    Value::Object(nodes)
}

/// Aligns a dimension to a multiple of 32 (required by Qwen-Image-2.1 64-ch VAE).
pub fn align_qwen21_dimension(dim: u32) -> u32 {
    ((dim.max(256) / 32) * 32).max(256)
}

/// Builds a `CLIPLoader` (or `CLIPLoaderGGUF`) node with `type: "qwen_image"` for Qwen-Image-2.1.
pub fn build_qwen21_clip_loader(clip_filename: &str) -> Value {
    let is_gguf = clip_filename.to_lowercase().ends_with(".gguf");
    if is_gguf {
        json!({
            "inputs": {
                "clip_name": clip_filename,
                "type": "qwen_image"
            },
            "class_type": "CLIPLoaderGGUF",
            "_meta": { "title": "Load Qwen3-VL-8B CLIP (GGUF)" }
        })
    } else {
        json!({
            "inputs": {
                "clip_name": clip_filename,
                "type": "qwen_image",
                "device": "default"
            },
            "class_type": "CLIPLoader",
            "_meta": { "title": "Load Qwen3-VL-8B CLIP" }
        })
    }
}

/// Builds a native `TextEncodeQwenImage21` node (supports Txt2Img, Edit, and up to 10 references via `images.image_1`..`images.image_10`).
pub fn build_qwen21_text_encode_node(
    clip_node: &str,
    clip_slot: u32,
    vae_node: &str,
    prompt: &str,
    negative_prompt: &str,
    resolution: u32,
    image_node_ids: &[String],
    title: &str,
) -> Value {
    let mut inputs = Map::new();
    inputs.insert("clip".to_string(), json!([clip_node, clip_slot]));
    inputs.insert("vae".to_string(), json!([vae_node, 0]));
    inputs.insert("prompt".to_string(), json!(prompt));
    inputs.insert("negative_prompt".to_string(), json!(negative_prompt));
    inputs.insert("resolution".to_string(), json!(resolution));
    for (idx, img_id) in image_node_ids.iter().take(10).enumerate() {
        inputs.insert(format!("images.image_{}", idx + 1), json!([img_id, 0]));
    }
    json!({
        "inputs": inputs,
        "class_type": "TextEncodeQwenImage21",
        "_meta": { "title": title }
    })
}

/// Attaches Qwen-Image-2.1 base nodes: UNET, CLIP, 64-ch VAE, optional Turbo 8-step LoRA (`steps <= 12`),
/// user Qwen 2.1 LoRAs, optional `QwenImage21Cache` (for references/edit), and `ModelSamplingFlux` (in Turbo mode).
/// Returns `(model_node_id, clip_node_id, clip_slot_idx, is_turbo)`.
#[allow(clippy::too_many_arguments)]
fn attach_qwen21_base_nodes(
    nodes: &mut Map<String, Value>,
    selected_loras: &[LoraSlot],
    unet_name: &str,
    clip_name: &str,
    vae_name: &str,
    aligned_w: u32,
    aligned_h: u32,
    effective_steps: u32,
    use_kv_cache: bool,
) -> (String, String, u32, bool) {
    let eff_unet = if unet_name.trim().is_empty() { QWEN21_UNET } else { unet_name };
    let eff_clip = if clip_name.trim().is_empty() { QWEN21_CLIP_INT8 } else { clip_name };
    let eff_vae = if vae_name.trim().is_empty() { QWEN21_VAE } else { vae_name };
    let is_turbo = effective_steps <= 12;

    nodes.insert("7".to_string(), build_unet_loader(eff_unet));
    nodes.insert("8".to_string(), build_qwen21_clip_loader(eff_clip));
    nodes.insert(
        "9".to_string(),
        json!({
            "inputs": { "vae_name": eff_vae },
            "class_type": "VAELoader",
            "_meta": { "title": "Load Qwen-Image-2.1 64-ch VAE" }
        }),
    );

    let model_after_turbo = if is_turbo {
        nodes.insert(
            "19".to_string(),
            json!({
                "inputs": {
                    "model": ["7", 0],
                    "lora_name": QWEN21_TURBO_8STEP_LORA,
                    "strength_model": 1.0
                },
                "class_type": "LoraLoaderModelOnly",
                "_meta": { "title": "Qwen-Image-2.1 8-Step Turbo LoRA" }
            }),
        );
        "19".to_string()
    } else {
        "7".to_string()
    };

    let active_loras = filter_qwen21_loras(selected_loras);
    let (model_after_loras, clip_out, clip_slot) = if !active_loras.is_empty() {
        nodes.insert(
            "18".to_string(),
            build_power_lora_loader(&model_after_turbo, "8", &active_loras),
        );
        ("18".to_string(), "18".to_string(), 1u32)
    } else {
        (model_after_turbo, "8".to_string(), 0u32)
    };

    let model_after_cache = if use_kv_cache {
        nodes.insert(
            "20".to_string(),
            json!({
                "inputs": {
                    "model": [model_after_loras, 0],
                    "device": "auto",
                    "dtype": "default"
                },
                "class_type": "QwenImage21Cache",
                "_meta": { "title": "Qwen-Image-2.1 Prefix KV-Cache" }
            }),
        );
        "20".to_string()
    } else {
        model_after_loras
    };

    // Apply resolution-dependent ModelSamplingFlux shift in BOTH Turbo and Base (25-step) modes:
    // without it, high-resolution (>1 MP, e.g. 1920x1088) Base generations suffer sigma-schedule drift,
    // causing warped geometry and smeared faces/hands.
    nodes.insert(
        "21".to_string(),
        json!({
            "inputs": {
                "model": [model_after_cache, 0],
                "max_shift": 0.6935483870967742,
                "base_shift": 0.5,
                "width": aligned_w,
                "height": aligned_h
            },
            "class_type": "ModelSamplingFlux",
            "_meta": { "title": if is_turbo { "Qwen-Image-2.1 Turbo Shift" } else { "Qwen-Image-2.1 Base Shift" } }
        }),
    );
    let final_model = "21".to_string();

    (final_model, clip_out, clip_slot, is_turbo)
}

pub(crate) fn resolve_qwen21_sampling_params(
    common: &CommonGenParams,
) -> (u32, f64, &'static str, &'static str, String) {
    let steps = if common.steps == 0 {
        8
    } else {
        common.steps.clamp(4, 40)
    };
    let is_turbo = steps <= 12;
    let raw_neg = common.negative_prompt.as_deref().unwrap_or("").trim();
    let cfg = if is_turbo {
        1.0
    } else if common.cfg > 1.05 {
        (common.cfg * 100.0).round() / 100.0
    } else {
        1.0
    };
    let sampler = if is_turbo {
        "euler"
    } else {
        match common.sampler.trim() {
            "er_sde" => "er_sde",
            "dpmpp_2m" => "dpmpp_2m",
            "res_multistep" => "res_multistep",
            _ => "euler",
        }
    };
    let scheduler = match common.scheduler.trim() {
        "normal" => "normal",
        "beta" => "beta",
        "sgm_uniform" => "sgm_uniform",
        _ => "simple",
    };
    let negative_prompt = if cfg <= 1.05 {
        String::new()
    } else if raw_neg.is_empty() {
        " ".to_string()
    } else {
        raw_neg.to_string()
    };
    (steps, cfg, sampler, scheduler, negative_prompt)
}

#[allow(clippy::too_many_arguments)]
fn attach_hires_or_save_qwen21(
    nodes: &mut Map<String, Value>,
    model_node: &str,
    encode_node: &str,
    source_image_node: &str,
    seed: i64,
    hires_fix: bool,
    tiled_vae: bool,
    hires_max_long_side: Option<u32>,
    src_width: u32,
    src_height: u32,
    hires_cfg: f64,
    hires_sampler: &str,
    hires_scheduler: &str,
    filename_prefix: &str,
) {
    if !hires_fix {
        nodes.insert(
            "13".to_string(),
            json!({
                "inputs": {
                    "filename_prefix": filename_prefix,
                    "images": [source_image_node, 0]
                },
                "class_type": "SaveImage",
                "_meta": { "title": "Save Image (Qwen 2.1)" }
            }),
        );
        return;
    }

    let area = (src_width as u64) * (src_height as u64);
    let long_side = src_width.max(src_height).max(1) as f64;
    let scale_by = if let Some(cap) = hires_max_long_side {
        if area >= 1_800_000 {
            let target_long = (long_side * 2.0).min(cap as f64);
            ((target_long / (long_side * 4.0)) * 10000.0).round() / 10000.0
        } else {
            0.5
        }
    } else {
        0.5
    };
    let use_tiled = tiled_vae || area >= 1_800_000;

    nodes.insert(
        "34".to_string(),
        json!({
            "inputs": { "model_name": DEFAULT_UPSCALE_MODEL },
            "class_type": "UpscaleModelLoader",
            "_meta": { "title": "Load Upscale Model" }
        }),
    );
    nodes.insert(
        "32".to_string(),
        json!({
            "inputs": {
                "upscale_model": ["34", 0],
                "image": [source_image_node, 0]
            },
            "class_type": "ImageUpscaleWithModel",
            "_meta": { "title": "Upscale Image 4x" }
        }),
    );
    nodes.insert(
        "35".to_string(),
        json!({
            "inputs": {
                "upscale_method": "lanczos",
                "scale_by": scale_by,
                "image": ["32", 0]
            },
            "class_type": "ImageScaleBy",
            "_meta": { "title": "Scale Down to 2x (OOM-Safe)" }
        }),
    );
    nodes.insert(
        "37".to_string(),
        if use_tiled {
            json!({
                "inputs": {
                    "pixels": ["35", 0],
                    "vae": ["9", 0],
                    "tile_size": 512,
                    "overlap": 64,
                    "temporal_size": 64,
                    "temporal_overlap": 8
                },
                "class_type": "VAEEncodeTiled",
                "_meta": { "title": "VAE Encode Tiled (Qwen 2.1 Hires)" }
            })
        } else {
            json!({
                "inputs": {
                    "pixels": ["35", 0],
                    "vae": ["9", 0]
                },
                "class_type": "VAEEncode",
                "_meta": { "title": "VAE Encode (Qwen 2.1 Hires)" }
            })
        },
    );
    nodes.insert(
        "38".to_string(),
        json!({
            "inputs": {
                "seed": seed.saturating_add(1),
                "steps": 4,
                "cfg": hires_cfg,
                "sampler_name": hires_sampler,
                "scheduler": hires_scheduler,
                "denoise": 0.18,
                "model": [model_node, 0],
                "positive": [encode_node, 0],
                "negative": [encode_node, 1],
                "latent_image": ["37", 0]
            },
            "class_type": "KSampler",
            "_meta": { "title": "Qwen 2.1 Hires Detail Pass" }
        }),
    );
    nodes.insert(
        "39".to_string(),
        if use_tiled {
            json!({
                "inputs": {
                    "samples": ["38", 0],
                    "vae": ["9", 0],
                    "tile_size": 512,
                    "overlap": 64,
                    "temporal_size": 64,
                    "temporal_overlap": 8
                },
                "class_type": "VAEDecodeTiled",
                "_meta": { "title": "VAE Decode Tiled (Qwen 2.1 Hires)" }
            })
        } else {
            json!({
                "inputs": {
                    "samples": ["38", 0],
                    "vae": ["9", 0]
                },
                "class_type": "VAEDecode",
                "_meta": { "title": "VAE Decode (Qwen 2.1 Hires)" }
            })
        },
    );
    nodes.insert(
        "13".to_string(),
        json!({
            "inputs": {
                "filename_prefix": filename_prefix,
                "images": ["39", 0]
            },
            "class_type": "SaveImage",
            "_meta": { "title": "Save Image (Qwen 2.1 Hires 2x)" }
        }),
    );
}

/// Text-to-Image workflow for `Qwen-Image-2.1` (Turbo 4/8-step or Quality Base mode).
const QWEN21_TURBO_8STEP_MANUAL_SIGMAS: &str =
    "1.0, 0.978453, 0.95418, 0.926626, 0.89508, 0.845148, 0.704534, 0.414568, 0.0";

/// Inserts a `SamplerCustomAdvanced` + `ManualSigmas` (8-step exact Turbo schedule, without `ModelSamplingFlux`)
/// at node `"11"` when `steps == 8`, or falls back to standard `KSampler` for 4/12/25-step modes.
fn attach_qwen21_sampler_node(
    nodes: &mut Map<String, Value>,
    model_before_shift: &str,
    model_with_shift: &str,
    positive_node: &str,
    latent_node: &str,
    seed: i64,
    steps: u32,
    cfg: f64,
    sampler: &str,
    scheduler: &str,
) {
    if steps == 8 {
        nodes.insert(
            "11a".to_string(),
            json!({
                "inputs": { "noise_seed": seed },
                "class_type": "RandomNoise",
                "_meta": { "title": "Qwen 2.1 Turbo Noise" }
            }),
        );
        nodes.insert(
            "11b".to_string(),
            json!({
                "inputs": {
                    "model": [model_before_shift, 0],
                    "conditioning": [positive_node, 0]
                },
                "class_type": "BasicGuider",
                "_meta": { "title": "Qwen 2.1 Turbo Guider (CFG 1.0)" }
            }),
        );
        nodes.insert(
            "11c".to_string(),
            json!({
                "inputs": { "sampler_name": "euler" },
                "class_type": "KSamplerSelect",
                "_meta": { "title": "Qwen 2.1 Euler Sampler" }
            }),
        );
        nodes.insert(
            "11d".to_string(),
            json!({
                "inputs": { "sigmas": QWEN21_TURBO_8STEP_MANUAL_SIGMAS },
                "class_type": "ManualSigmas",
                "_meta": { "title": "Qwen 2.1 Turbo 8-Step ManualSigmas" }
            }),
        );
        nodes.insert(
            "11".to_string(),
            json!({
                "inputs": {
                    "noise": ["11a", 0],
                    "guider": ["11b", 0],
                    "sampler": ["11c", 0],
                    "sigmas": ["11d", 0],
                    "latent_image": [latent_node, 0]
                },
                "class_type": "SamplerCustomAdvanced",
                "_meta": { "title": "Qwen 2.1 SamplerCustomAdvanced (8-Step ManualSigmas)" }
            }),
        );
    } else {
        nodes.insert(
            "11".to_string(),
            json!({
                "inputs": {
                    "seed": seed,
                    "steps": steps,
                    "cfg": cfg,
                    "sampler_name": sampler,
                    "scheduler": scheduler,
                    "denoise": 1.0,
                    "model": [model_with_shift, 0],
                    "positive": [positive_node, 0],
                    "negative": [positive_node, 1],
                    "latent_image": [latent_node, 0]
                },
                "class_type": "KSampler",
                "_meta": { "title": format!("Qwen 2.1 KSampler ({steps} steps)") }
            }),
        );
    }
}

/// Wraps a prompt in the official Qwen-Image-2.1 native RGBA transparency template,
/// avoiding double-wrapping when the prefix/suffix is already present.
pub fn wrap_qwen21_rgba_prompt(prompt: &str) -> String {
    let clean = prompt.trim();
    if clean.is_empty() {
        return "This is an RGBA image with transparency. Isolated subject on a fully transparent background. The image has alpha channel and the background is transparent.".to_string();
    }
    let lower = clean.to_ascii_lowercase();
    let has_prefix = lower.contains("this is an rgba image with transparency");
    let has_suffix = lower.contains("background is transparent") || lower.contains("alpha channel");
    if has_prefix && has_suffix {
        return clean.to_string();
    }
    let body = clean.trim_end_matches('.');
    if has_prefix {
        format!("{body}. The image has alpha channel and the background is transparent.")
    } else if has_suffix {
        format!("This is an RGBA image with transparency. {body}.")
    } else {
        format!("This is an RGBA image with transparency. {body}. The image has alpha channel and the background is transparent.")
    }
}

pub fn build_qwen21_txt2img_workflow(
    params: &Txt2ImgParams,
    unet_name: &str,
    clip_name: &str,
    vae_name: &str,
) -> Value {
    let mut nodes = Map::new();
    let aligned_w = align_qwen21_dimension(params.common.width);
    let aligned_h = align_qwen21_dimension(params.common.height);
    let (steps, cfg, sampler, scheduler, neg_text) = resolve_qwen21_sampling_params(&params.common);

    let (model_node, clip_node, clip_slot, _is_turbo) = attach_qwen21_base_nodes(
        &mut nodes,
        &params.common.selected_loras,
        unet_name,
        clip_name,
        vae_name,
        aligned_w,
        aligned_h,
        steps,
        false,
    );
    let model_before_shift = nodes
        .get("21")
        .and_then(|n| n["inputs"]["model"][0].as_str())
        .unwrap_or(&model_node)
        .to_string();

    let qwen_t2i_prompt = if params.common.transparent_bg {
        wrap_qwen21_rgba_prompt(&params.common.prompt)
    } else {
        params.common.prompt.clone()
    };
    nodes.insert(
        "4".to_string(),
        build_qwen21_text_encode_node(
            &clip_node,
            clip_slot,
            "9",
            &qwen_t2i_prompt,
            &neg_text,
            1024,
            &[],
            "Qwen-Image-2.1 Text Encode (Txt2Img)",
        ),
    );
    nodes.insert(
        "36".to_string(),
        json!({
            "inputs": {
                "width": aligned_w,
                "height": aligned_h,
                "batch_size": 1
            },
            "class_type": "EmptyLatentImage",
            "_meta": { "title": "Empty Qwen 2.1 Latent (32x)" }
        }),
    );
    attach_qwen21_sampler_node(
        &mut nodes,
        &model_before_shift,
        &model_node,
        "4",
        "36",
        params.common.seed,
        steps,
        cfg,
        sampler,
        scheduler,
    );
    nodes.insert(
        "12".to_string(),
        json!({
            "inputs": {
                "samples": ["11", 0],
                "vae": ["9", 0]
            },
            "class_type": "VAEDecode",
            "_meta": { "title": "VAE Decode (Qwen 2.1)" }
        }),
    );

    attach_hires_or_save_qwen21(
        &mut nodes,
        &model_node,
        "4",
        "12",
        params.common.seed,
        params.common.hires_fix && !params.common.transparent_bg,
        params.common.tiled_vae,
        params.common.hires_max_long_side,
        aligned_w,
        aligned_h,
        cfg,
        sampler,
        scheduler,
        "XAXiX_Qwen21_Txt2Img",
    );

    Value::Object(nodes)
}

/// Reference-to-Image workflow for `Qwen-Image-2.1` supporting up to 10 references via `TextEncodeQwenImage21` + `QwenImage21Cache`.
pub fn build_qwen21_ref2img_workflow(
    params: &Ref2ImgParams,
    unet_name: &str,
    clip_name: &str,
    vae_name: &str,
) -> Value {
    let mut nodes = Map::new();
    let aligned_w = align_qwen21_dimension(params.common.width);
    let aligned_h = align_qwen21_dimension(params.common.height);
    let (steps, cfg, sampler, scheduler, neg_text) = resolve_qwen21_sampling_params(&params.common);

    let (model_node, clip_node, clip_slot, _is_turbo) = attach_qwen21_base_nodes(
        &mut nodes,
        &params.common.selected_loras,
        unet_name,
        clip_name,
        vae_name,
        aligned_w,
        aligned_h,
        steps,
        true,
    );

    let mut load_ref_ids: Vec<String> = Vec::new();
    for (idx, ref_img) in params.reference_images.iter().take(10).enumerate() {
        let load_id = format!("{}", 101 + idx);
        nodes.insert(
            load_id.clone(),
            json!({
                "inputs": { "image": ref_img },
                "class_type": "LoadImage",
                "_meta": { "title": format!("Qwen 2.1 Reference {}", idx + 1) }
            }),
        );
        load_ref_ids.push(load_id);
    }

    let qwen_ref_prompt = if params.common.transparent_bg {
        wrap_qwen21_rgba_prompt(&params.common.prompt)
    } else {
        params.common.prompt.clone()
    };
    nodes.insert(
        "4".to_string(),
        build_qwen21_text_encode_node(
            &clip_node,
            clip_slot,
            "9",
            &qwen_ref_prompt,
            &neg_text,
            1024,
            &load_ref_ids,
            "Qwen-Image-2.1 Text Encode (Multi-Ref)",
        ),
    );
    nodes.insert(
        "36".to_string(),
        json!({
            "inputs": {
                "width": aligned_w,
                "height": aligned_h,
                "batch_size": 1
            },
            "class_type": "EmptyLatentImage",
            "_meta": { "title": "Empty Qwen 2.1 Latent (32x)" }
        }),
    );
    let model_before_shift = nodes
        .get("21")
        .and_then(|n| n["inputs"]["model"][0].as_str())
        .unwrap_or(&model_node)
        .to_string();
    attach_qwen21_sampler_node(
        &mut nodes,
        &model_before_shift,
        &model_node,
        "4",
        "36",
        params.common.seed,
        steps,
        cfg,
        sampler,
        scheduler,
    );
    nodes.insert(
        "12".to_string(),
        json!({
            "inputs": {
                "samples": ["11", 0],
                "vae": ["9", 0]
            },
            "class_type": "VAEDecode",
            "_meta": { "title": "VAE Decode (Qwen 2.1 Ref2Img)" }
        }),
    );

    attach_hires_or_save_qwen21(
        &mut nodes,
        &model_node,
        "4",
        "12",
        params.common.seed,
        params.common.hires_fix && !params.common.transparent_bg,
        params.common.tiled_vae,
        params.common.hires_max_long_side,
        aligned_w,
        aligned_h,
        cfg,
        sampler,
        scheduler,
        "XAXiX_Qwen21_Ref2Img",
    );

    Value::Object(nodes)
}

/// Image Edit / Masked Inpainting workflow for `Qwen-Image-2.1` via native `TextEncodeQwenImage21` + optional pixel mask compositing.
pub fn build_qwen21_inpaint_workflow(
    params: &InpaintParams,
    unet_name: &str,
    clip_name: &str,
    vae_name: &str,
) -> Value {
    let mut nodes = Map::new();
    let aligned_w = align_qwen21_dimension(params.common.width);
    let aligned_h = align_qwen21_dimension(params.common.height);
    let (steps, cfg, sampler, scheduler, neg_text) = resolve_qwen21_sampling_params(&params.common);

    let (model_node, clip_node, clip_slot, _is_turbo) = attach_qwen21_base_nodes(
        &mut nodes,
        &params.common.selected_loras,
        unet_name,
        clip_name,
        vae_name,
        aligned_w,
        aligned_h,
        steps,
        true,
    );

    let active_outpaint = params.outpaint_pad.as_ref().filter(|p| p.has_padding());
    let has_mask_early = params
        .mask_image
        .as_deref()
        .map(|m| !m.trim().is_empty())
        .unwrap_or(false);

    // Multi-panel comic mode for Qwen Image 2.1: process each panel independently at high resolution
    // and paste back onto the original comic gutters to prevent cross-panel attention bleed.
    if !params.comic_panels.is_empty() && active_outpaint.is_none() && !has_mask_early {
        nodes.insert(
            "50".to_string(),
            json!({
                "inputs": { "image": params.original_image },
                "class_type": "LoadImage",
                "_meta": { "title": "Load Source Comic Page" }
            }),
        );
        // Multi-panel comic art2real MUST start from EmptyLatent (denoise=1.0) so Qwen 2.1
        // with ModelSamplingFlux + Turbo can fully leave the 2D drawn domain; TextEncodeQwenImage21 locks geometry.
        let use_partial_denoise = false;
        let effective_denoise = 1.0_f64;

        let mut canvas_node = "50".to_string();
        let mut last_enc_text_node = String::new();
        for (idx, panel) in params.comic_panels.iter().enumerate() {
            let base = 700 + idx * 20;
            let crop_id = format!("{}", base + 1);
            let scale_up_id = format!("{}", base + 2);
            let text_id = format!("{}", base + 3);
            let enc_id = format!("{}", base + 4);
            let empty_id = format!("{}", base + 5);
            let sampler_id = format!("{}", base + 6);
            let decode_id = format!("{}", base + 7);
            let scale_back_id = format!("{}", base + 8);
            let comp_id = format!("{}", base + 9);

            let (pw, ph) = compute_panel_render_dims(panel.width, panel.height, 32);

            nodes.insert(
                crop_id.clone(),
                json!({
                    "inputs": {
                        "image": ["50", 0],
                        "width": panel.width,
                        "height": panel.height,
                        "x": panel.x,
                        "y": panel.y
                    },
                    "class_type": "ImageCrop",
                    "_meta": { "title": format!("Crop Comic Panel {}", idx + 1) }
                }),
            );
            nodes.insert(
                scale_up_id.clone(),
                json!({
                    "inputs": {
                        "upscale_method": "lanczos",
                        "width": pw,
                        "height": ph,
                        "crop": "disabled",
                        "image": [crop_id, 0]
                    },
                    "class_type": "ImageScale",
                    "_meta": { "title": format!("Scale Panel {} ({pw}x{ph})", idx + 1) }
                }),
            );
            nodes.insert(
                text_id.clone(),
                build_qwen21_text_encode_node(
                    &clip_node,
                    clip_slot,
                    "9",
                    &params.common.prompt,
                    &neg_text,
                    0,
                    &[scale_up_id.clone()],
                    &format!("Qwen 2.1 Text Encode (Panel {})", idx + 1),
                ),
            );
            last_enc_text_node = text_id.clone();

            let latent_ref = if use_partial_denoise {
                nodes.insert(
                    enc_id.clone(),
                    json!({
                        "inputs": { "pixels": [scale_up_id, 0], "vae": ["9", 0] },
                        "class_type": "VAEEncode",
                        "_meta": { "title": format!("Encode Panel {} Latent", idx + 1) }
                    }),
                );
                enc_id
            } else {
                nodes.insert(
                    empty_id.clone(),
                    json!({
                        "inputs": { "width": pw, "height": ph, "batch_size": 1 },
                        "class_type": "EmptyLatentImage",
                        "_meta": { "title": format!("Panel {} Empty Latent", idx + 1) }
                    }),
                );
                empty_id
            };

            nodes.insert(
                sampler_id.clone(),
                json!({
                    "inputs": {
                        "seed": params.common.seed.wrapping_add(idx as i64),
                        "steps": steps,
                        "cfg": cfg,
                        "sampler_name": sampler,
                        "scheduler": scheduler,
                        "denoise": effective_denoise,
                        "model": [model_node, 0],
                        "positive": [text_id, 0],
                        "negative": [text_id, 1],
                        "latent_image": [latent_ref, 0]
                    },
                    "class_type": "KSampler",
                    "_meta": { "title": format!("Qwen 2.1 Panel {} KSampler ({steps} steps, denoise {:.2})", idx + 1, effective_denoise) }
                }),
            );
            nodes.insert(
                decode_id.clone(),
                json!({
                    "inputs": { "samples": [sampler_id, 0], "vae": ["9", 0] },
                    "class_type": "VAEDecode",
                    "_meta": { "title": format!("Decode Panel {}", idx + 1) }
                }),
            );
            nodes.insert(
                scale_back_id.clone(),
                json!({
                    "inputs": {
                        "upscale_method": "lanczos",
                        "width": panel.width,
                        "height": panel.height,
                        "crop": "disabled",
                        "image": [decode_id, 0]
                    },
                    "class_type": "ImageScale",
                    "_meta": { "title": format!("Restore Panel {} Size", idx + 1) }
                }),
            );
            nodes.insert(
                comp_id.clone(),
                json!({
                    "inputs": {
                        "destination": [canvas_node, 0],
                        "source": [scale_back_id, 0],
                        "x": panel.x,
                        "y": panel.y,
                        "resize_source": false
                    },
                    "class_type": "ImageCompositeMasked",
                    "_meta": { "title": format!("Paste Panel {} onto Page", idx + 1) }
                }),
            );
            canvas_node = comp_id;
        }

        attach_hires_or_save_qwen21(
            &mut nodes,
            &model_node,
            &last_enc_text_node,
            &canvas_node,
            params.common.seed,
            params.common.hires_fix,
            params.common.tiled_vae,
            params.common.hires_max_long_side,
            aligned_w,
            aligned_h,
            cfg,
            sampler,
            scheduler,
            "XAXiX_Qwen21_Edit",
        );
        return Value::Object(nodes);
    }

    // Localized crop-and-paste mode for `decensor` preset on Qwen-Image-2.1:
    // processes only the 2.8x context square around the censor defect at full resolution
    // and alpha-composites back onto the unscaled original image (100% surrounding art intact).
    if let Some(ref crop) = params.decensor_crop {
        if active_outpaint.is_none() {
            // Keep ModelSamplingFlux ("21") wired in BOTH Turbo (<=12) and Base (>12) modes:
            // bypassing it at steps > 12 causes sigma-schedule drift and severe anatomy mutations.
            let edit_model_node = model_node.as_str();
            let (pw, ph) = compute_panel_render_dims(crop.width, crop.height, 32);
            nodes.insert(
                "50".to_string(),
                json!({
                    "inputs": { "image": params.original_image },
                    "class_type": "LoadImage",
                    "_meta": { "title": "Load Clean Source (Decensor)" }
                }),
            );
            nodes.insert(
                "701".to_string(),
                json!({
                    "inputs": {
                        "image": ["50", 0],
                        "width": crop.width,
                        "height": crop.height,
                        "x": crop.x,
                        "y": crop.y
                    },
                    "class_type": "ImageCrop",
                    "_meta": { "title": "Crop Censor Region" }
                }),
            );
            nodes.insert(
                "702".to_string(),
                json!({
                    "inputs": {
                        "upscale_method": "lanczos",
                        "width": pw,
                        "height": ph,
                        "crop": "disabled",
                        "image": ["701", 0]
                    },
                    "class_type": "ImageScale",
                    "_meta": { "title": format!("Scale Censor Crop ({pw}x{ph})") }
                }),
            );
            nodes.insert(
                "4".to_string(),
                build_qwen21_text_encode_node(
                    &clip_node,
                    clip_slot,
                    "9",
                    &params.common.prompt,
                    &neg_text,
                    0,
                    &["702".to_string()],
                    "Qwen 2.1 Text Encode (Decensor Crop)",
                ),
            );
            nodes.insert(
                "36".to_string(),
                json!({
                    "inputs": { "width": pw, "height": ph, "batch_size": 1 },
                    "class_type": "EmptyLatentImage",
                    "_meta": { "title": "Decensor Crop Empty Latent" }
                }),
            );
            nodes.insert(
                "11".to_string(),
                json!({
                    "inputs": {
                        "seed": params.common.seed,
                        "steps": steps,
                        "cfg": cfg,
                        "sampler_name": sampler,
                        "scheduler": scheduler,
                        "denoise": 1.0,
                        "model": [edit_model_node, 0],
                        "positive": ["4", 0],
                        "negative": ["4", 1],
                        "latent_image": ["36", 0]
                    },
                    "class_type": "KSampler",
                    "_meta": { "title": format!("Qwen 2.1 Decensor KSampler ({steps} steps, denoise 1.00)") }
                }),
            );
            nodes.insert(
                "12".to_string(),
                json!({
                    "inputs": { "samples": ["11", 0], "vae": ["9", 0] },
                    "class_type": "VAEDecode",
                    "_meta": { "title": "Decode Decensor Crop" }
                }),
            );
            nodes.insert(
                "708".to_string(),
                json!({
                    "inputs": {
                        "upscale_method": "lanczos",
                        "width": crop.width,
                        "height": crop.height,
                        "crop": "disabled",
                        "image": ["12", 0]
                    },
                    "class_type": "ImageScale",
                    "_meta": { "title": "Restore Decensor Crop Size" }
                }),
            );
            nodes.insert(
                "709".to_string(),
                json!({
                    "inputs": { "image": crop.mask_image },
                    "class_type": "LoadImage",
                    "_meta": { "title": "Load Decensor Crop Mask" }
                }),
            );
            nodes.insert(
                "710".to_string(),
                json!({
                    "inputs": { "image": ["709", 0], "channel": "red" },
                    "class_type": "ImageToMask",
                    "_meta": { "title": "Decensor Crop Image to Mask" }
                }),
            );
            nodes.insert(
                "62".to_string(),
                json!({
                    "inputs": {
                        "destination": ["50", 0],
                        "source": ["708", 0],
                        "x": crop.x,
                        "y": crop.y,
                        "resize_source": false,
                        "mask": ["710", 0]
                    },
                    "class_type": "ImageCompositeMasked",
                    "_meta": { "title": "Composite Decensor Crop onto Original" }
                }),
            );
            attach_hires_or_save_qwen21(
                &mut nodes,
                edit_model_node,
                "4",
                "62",
                params.common.seed,
                false,
                params.common.tiled_vae,
                params.common.hires_max_long_side,
                aligned_w,
                aligned_h,
                cfg,
                sampler,
                scheduler,
                "XAXiX_Qwen21_Edit",
            );
            return Value::Object(nodes);
        }
    }

    let (scale_w, scale_h, base_img_node) = if let Some(pad) = active_outpaint {
        let (bw, bh, left, top, right, bottom) =
            resolve_outpaint_scale_and_pad(aligned_w, aligned_h, pad);
        attach_outpaint_pad_node(&mut nodes, left, top, right, bottom, pad.feather);
        (bw, bh, "55")
    } else {
        (aligned_w, aligned_h, "52")
    };

    nodes.insert(
        "50".to_string(),
        json!({
            "inputs": { "image": params.original_image },
            "class_type": "LoadImage",
            "_meta": { "title": "Load Source Image" }
        }),
    );
    nodes.insert(
        "52".to_string(),
        json!({
            "inputs": {
                "upscale_method": "lanczos",
                "width": scale_w,
                "height": scale_h,
                "crop": "disabled",
                "image": ["50", 0]
            },
            "class_type": "ImageScale",
            "_meta": { "title": "Scale Source to Target Dims (32x)" }
        }),
    );

    let mut src_ref = vec![base_img_node.to_string()];
    for (idx, ref_img) in params
        .reference_images
        .iter()
        .filter(|s| !s.trim().is_empty())
        .take(9)
        .enumerate()
    {
        let load_id = format!("{}", 151 + idx);
        nodes.insert(
            load_id.clone(),
            json!({
                "inputs": { "image": ref_img },
                "class_type": "LoadImage",
                "_meta": { "title": format!("Qwen 2.1 Edit Reference {}", idx + 2) }
            }),
        );
        src_ref.push(load_id);
    }

    // Pass resolution=0 since ImageScale("52") already aligned the source to exact 32x target dims;
    // prevents TextEncodeQwenImage21 from rescaling/shifting the reference relative to EmptyLatentImage.
    let qwen_prompt = if let Some(pad) = active_outpaint {
        build_outpaint_prompt_directive(&params.common.prompt, pad)
    } else if params.common.transparent_bg {
        wrap_qwen21_rgba_prompt(&params.common.prompt)
    } else {
        params.common.prompt.clone()
    };
    nodes.insert(
        "4".to_string(),
        build_qwen21_text_encode_node(
            &clip_node,
            clip_slot,
            "9",
            &qwen_prompt,
            &neg_text,
            0,
            &src_ref,
            "Qwen-Image-2.1 Text Encode (Edit)",
        ),
    );

    // Native Qwen Image 2.1 Edit MUST start from EmptyLatentImage + denoise=1.0
    // (TextEncodeQwenImage21 locks composition/poses; VAEEncode + denoise<1.0 freezes 2D art style).
    nodes.insert(
        "36".to_string(),
        json!({
            "inputs": {
                "width": aligned_w,
                "height": aligned_h,
                "batch_size": 1
            },
            "class_type": "EmptyLatentImage",
            "_meta": { "title": "Empty Qwen 2.1 Latent (32x)" }
        }),
    );

    // Keep ModelSamplingFlux ("21") wired in BOTH Turbo (<=12) and Base (24-step) Edit modes:
    // bypassing it at steps > 12 causes sigma-schedule drift, mutations, and collapsed anatomy.
    let edit_model_node = model_node.as_str();
    nodes.insert(
        "11".to_string(),
        json!({
            "inputs": {
                "seed": params.common.seed,
                "steps": steps,
                "cfg": cfg,
                "sampler_name": sampler,
                "scheduler": scheduler,
                "denoise": 1.0,
                "model": [edit_model_node, 0],
                "positive": ["4", 0],
                "negative": ["4", 1],
                "latent_image": ["36", 0]
            },
            "class_type": "KSampler",
            "_meta": { "title": format!("Qwen 2.1 Edit KSampler ({steps} steps)") }
        }),
    );
    nodes.insert(
        "12".to_string(),
        json!({
            "inputs": {
                "samples": ["11", 0],
                "vae": ["9", 0]
            },
            "class_type": "VAEDecode",
            "_meta": { "title": "VAE Decode (Qwen 2.1 Edit)" }
        }),
    );

    let has_mask = params
        .mask_image
        .as_deref()
        .map(|m| !m.trim().is_empty())
        .unwrap_or(false);

    let prompt_lower = params.common.prompt.to_lowercase();
    let is_explicit_non_remove_preset = params
        .edit_preset
        .as_deref()
        .map(|p| !p.trim().is_empty() && !p.eq_ignore_ascii_case("remove_object"))
        .unwrap_or(false);
    let is_remove_object = params
        .edit_preset
        .as_deref()
        .map(|p| p.eq_ignore_ascii_case("remove_object"))
        .unwrap_or(false)
        || (!is_explicit_non_remove_preset
            && (prompt_lower.contains("remove ")
                || prompt_lower.contains("erase ")
                || prompt_lower.contains("delete ")
                || prompt_lower.contains("убер")
                || prompt_lower.contains("удал")));

    // For Qwen 2.1 Edit in `remove_object` mode (e.g. removing a lamp/person casting light or
    // shadows onto surrounding walls/floors), pasting a tight mask silhouette via ImageCompositeMasked
    // traps old glow/shadows outside the mask and leaves a dark/bright ghost silhouette. Let Qwen 2.1
    // output the full seamlessly relit frame natively.
    let final_image_node = if active_outpaint.is_some() {
        attach_outpaint_composite_node(&mut nodes, "Composite Outpaint Border (Qwen 2.1)");
        "66"
    } else if is_remove_object {
        "12"
    } else if has_mask {
        let mask_file = params.mask_image.as_deref().unwrap_or_default();
        attach_masked_composite_nodes(
            &mut nodes,
            mask_file,
            aligned_w,
            aligned_h,
            "Composite Masked Qwen 2.1 Edit",
        );
        if params.edit_preset.as_deref() == Some("decensor") {
            // Tighter feather preserves crisp 2D comic lineart around censored region
            if let Some(blur_inputs) = nodes.get_mut("61").and_then(|v| v.get_mut("inputs")) {
                blur_inputs["blur_radius"] = json!(5);
                blur_inputs["sigma"] = json!(2.0);
            }
        }
        if let Some(clean_ref) = params
            .ideogram_snapback_reference
            .as_deref()
            .filter(|s| !s.trim().is_empty())
        {
            nodes.insert(
                "67".to_string(),
                json!({
                    "inputs": { "image": clean_ref },
                    "class_type": "LoadImage",
                    "_meta": { "title": "Load Clean Source (Qwen Mask Composite)" }
                }),
            );
            nodes.insert(
                "68".to_string(),
                json!({
                    "inputs": {
                        "upscale_method": "lanczos",
                        "width": aligned_w,
                        "height": aligned_h,
                        "crop": "disabled",
                        "image": ["67", 0]
                    },
                    "class_type": "ImageScale",
                    "_meta": { "title": "Scale Clean Source to Target Dims" }
                }),
            );
            nodes.insert(
                "69".to_string(),
                json!({
                    "inputs": {
                        "mask": ["65", 0],
                        "expand": 10,
                        "tapered_corners": true
                    },
                    "class_type": "GrowMask",
                    "_meta": { "title": "Grow Edit Mask (Cover Contour & Corners)" }
                }),
            );
            if let Some(blur_inputs) = nodes.get_mut("61").and_then(|v| v.get_mut("inputs")) {
                blur_inputs["image"] = json!(["69", 0]);
            }
            if let Some(comp_inputs) = nodes.get_mut("62").and_then(|v| v.get_mut("inputs")) {
                comp_inputs["destination"] = json!(["68", 0]);
            }
        }
        "62"
    } else {
        "12"
    };

    attach_hires_or_save_qwen21(
        &mut nodes,
        edit_model_node,
        "4",
        final_image_node,
        params.common.seed,
        params.common.hires_fix && !params.common.transparent_bg,
        params.common.tiled_vae,
        params.common.hires_max_long_side,
        aligned_w,
        aligned_h,
        cfg,
        sampler,
        scheduler,
        "XAXiX_Qwen21_Edit",
    );

    Value::Object(nodes)
}

/// Derives a deterministic 48-bit edit noise seed from `(user_seed, source_bytes)` so that
/// editing an image with the same seed it was generated with never triggers contrast doubling
/// or reversion to the unedited source (`edit_plan.py:noise_seed` technique).
pub fn derive_edit_noise_seed(user_seed: i64, source_bytes: &[u8]) -> i64 {
    let mut hash: u64 = 0xcbf2_9ce4_8422_2325;
    let mix = |h: &mut u64, bytes: &[u8]| {
        for &b in bytes {
            *h ^= b as u64;
            *h = h.wrapping_mul(0x0000_0100_0000_01b3);
        }
    };
    mix(&mut hash, b"studio-edit:");
    mix(&mut hash, &user_seed.to_le_bytes());
    mix(&mut hash, b":");
    // Sample up to 64 KB evenly across the file for instant hashing even on 20 MB 4K PNGs
    if source_bytes.len() <= 65_536 {
        mix(&mut hash, source_bytes);
    } else {
        let step = (source_bytes.len() / 65_536).max(1);
        for chunk in source_bytes.chunks(step).take(65_536) {
            mix(&mut hash, &chunk[..1]);
        }
        mix(&mut hash, &(source_bytes.len() as u64).to_le_bytes());
    }
    ((hash & 0x0000_FFFF_FFFF_FFFF) as i64).max(1)
}

/// Parameters for a single Auto Detail Refiner pass (either a face crop or full-frame fallback).
#[derive(Debug, Clone)]
pub struct DetailRefineParams {
    pub input_image: String,
    pub prompt: String,
    pub negative_prompt: String,
    pub width: u32,
    pub height: u32,
    pub denoise: f64,
    pub seed: i64,
    pub tiled_vae: bool,
    pub image_engine: Option<String>,
    pub selected_loras: Vec<LoraSlot>,
}

/// Builds a lightweight img2img detail-refinement ComfyUI graph ending in `PreviewImage` ("13")
/// so temporary crops never pollute `outputs/`. Supports Qwen Image 2.1, FLUX.2 Klein 9B / PM, and MOSS PM.
pub fn build_detail_refine_workflow(
    params: &DetailRefineParams,
    unet_name: &str,
    clip_name: &str,
    vae_name: &str,
) -> Value {
    let mut nodes = Map::new();
    let clamped_denoise = (params.denoise.clamp(0.15, 1.0) * 100.0).round() / 100.0;

    if is_qwen21_image_engine(unet_name, params.image_engine.as_deref()) {
        let aligned_w = align_qwen21_dimension(params.width);
        let aligned_h = align_qwen21_dimension(params.height);
        let steps = 8u32;
        let (model_node, clip_node, clip_slot, _) = attach_qwen21_base_nodes(
            &mut nodes,
            &params.selected_loras,
            unet_name,
            clip_name,
            vae_name,
            aligned_w,
            aligned_h,
            steps,
            true,
        );
        nodes.insert(
            "50".to_string(),
            json!({
                "inputs": { "image": params.input_image },
                "class_type": "LoadImage",
                "_meta": { "title": "Load Detail Refine Source" }
            }),
        );
        nodes.insert(
            "52".to_string(),
            json!({
                "inputs": {
                    "upscale_method": "lanczos",
                    "width": aligned_w,
                    "height": aligned_h,
                    "crop": "disabled",
                    "image": ["50", 0]
                },
                "class_type": "ImageScale",
                "_meta": { "title": "Scale Detail Refine Source (32x)" }
            }),
        );
        nodes.insert(
            "4".to_string(),
            build_qwen21_text_encode_node(
                &clip_node,
                clip_slot,
                "9",
                &params.prompt,
                &params.negative_prompt,
                0,
                &["52".to_string()],
                "Qwen 2.1 Detail Refine Encode",
            ),
        );
        // For Qwen 2.1, TextEncodeQwenImage21(images.image_1) natively locks identity, lighting,
        // and framing; starting from EmptyLatentImage at denoise=1.0 allows all 8 Turbo steps to
        // actually synthesize crisp eyes, eyelashes, pores, and hair instead of freezing via VAEEncode.
        let use_empty_latent = clamped_denoise >= 0.99;
        let latent_node_id = if use_empty_latent {
            nodes.insert(
                "36".to_string(),
                json!({
                    "inputs": { "width": aligned_w, "height": aligned_h, "batch_size": 1 },
                    "class_type": "EmptyLatentImage",
                    "_meta": { "title": "Empty Qwen 2.1 Latent (Detail Refine)" }
                }),
            );
            "36"
        } else if params.tiled_vae {
            nodes.insert(
                "51".to_string(),
                json!({
                    "inputs": { "pixels": ["52", 0], "vae": ["9", 0], "tile_size": 512, "overlap": 64, "temporal_size": 64, "temporal_overlap": 8 },
                    "class_type": "VAEEncodeTiled",
                    "_meta": { "title": "VAE Encode Tiled (Detail Refine)" }
                }),
            );
            "51"
        } else {
            nodes.insert(
                "51".to_string(),
                json!({
                    "inputs": { "pixels": ["52", 0], "vae": ["9", 0] },
                    "class_type": "VAEEncode",
                    "_meta": { "title": "VAE Encode (Detail Refine)" }
                }),
            );
            "51"
        };
        nodes.insert(
            "11".to_string(),
            json!({
                "inputs": {
                    "seed": params.seed,
                    "steps": steps,
                    "cfg": 1.0,
                    "sampler_name": "euler",
                    "scheduler": "simple",
                    "denoise": clamped_denoise,
                    "model": [model_node, 0],
                    "positive": ["4", 0],
                    "negative": ["4", 1],
                    "latent_image": [latent_node_id, 0]
                },
                "class_type": "KSampler",
                "_meta": { "title": format!("Qwen 2.1 Detail Refine ({steps} steps, denoise {:.2})", clamped_denoise) }
            }),
        );
    } else if is_moss_image_engine(unet_name, params.image_engine.as_deref()) {
        let (model_node, clip_node, clip_slot) = attach_moss_edit_base_nodes(
            &mut nodes,
            &params.selected_loras,
            unet_name,
            clip_name,
            vae_name,
        );
        nodes.insert(
            "4".to_string(),
            json!({
                "inputs": { "text": params.prompt, "clip": [clip_node, clip_slot] },
                "class_type": "CLIPTextEncode",
                "_meta": { "title": "MOSS Detail Refine Positive" }
            }),
        );
        nodes.insert(
            "5".to_string(),
            json!({
                "inputs": { "text": params.negative_prompt, "clip": [clip_node, clip_slot] },
                "class_type": "CLIPTextEncode",
                "_meta": { "title": "MOSS Detail Refine Negative" }
            }),
        );
        nodes.insert(
            "50".to_string(),
            json!({
                "inputs": { "image": params.input_image },
                "class_type": "LoadImage",
                "_meta": { "title": "Load Detail Refine Source" }
            }),
        );
        nodes.insert(
            "52".to_string(),
            json!({
                "inputs": {
                    "upscale_method": "lanczos",
                    "width": params.width,
                    "height": params.height,
                    "crop": "disabled",
                    "image": ["50", 0]
                },
                "class_type": "ImageScale",
                "_meta": { "title": "Scale Detail Refine Source" }
            }),
        );
        if params.tiled_vae {
            nodes.insert(
                "51".to_string(),
                json!({
                    "inputs": { "pixels": ["52", 0], "vae": ["9", 0], "tile_size": 512, "overlap": 64, "temporal_size": 64, "temporal_overlap": 8 },
                    "class_type": "VAEEncodeTiled",
                    "_meta": { "title": "VAE Encode Tiled (MOSS Detail Refine)" }
                }),
            );
        } else {
            nodes.insert(
                "51".to_string(),
                json!({
                    "inputs": { "pixels": ["52", 0], "vae": ["9", 0] },
                    "class_type": "VAEEncode",
                    "_meta": { "title": "VAE Encode (MOSS Detail Refine)" }
                }),
            );
        }
        nodes.insert(
            "11".to_string(),
            json!({
                "inputs": {
                    "seed": params.seed,
                    "steps": 16,
                    "cfg": 3.5,
                    "sampler_name": "euler",
                    "scheduler": "simple",
                    "denoise": clamped_denoise,
                    "model": [model_node, 0],
                    "positive": ["4", 0],
                    "negative": ["5", 0],
                    "latent_image": ["51", 0]
                },
                "class_type": "KSampler",
                "_meta": { "title": format!("MOSS Detail Refine (16 steps, denoise {:.2})", clamped_denoise) }
            }),
        );
    } else {
        // FLUX.2 Klein 9B
        let common = CommonGenParams {
            prompt: params.prompt.clone(),
            negative_prompt: Some(params.negative_prompt.clone()),
            width: params.width,
            height: params.height,
            steps: 8,
            cfg: 1.0,
            seed: params.seed,
            selected_loras: params.selected_loras.clone(),
            image_engine: params.image_engine.clone(),
            ..CommonGenParams::default()
        };
        let (model_node, _clip_node, pos_node, neg_node) =
            attach_base_flux2_nodes(&mut nodes, &common, unet_name, clip_name, vae_name);
        nodes.insert(
            "50".to_string(),
            json!({
                "inputs": { "image": params.input_image },
                "class_type": "LoadImage",
                "_meta": { "title": "Load Detail Refine Source" }
            }),
        );
        nodes.insert(
            "52".to_string(),
            json!({
                "inputs": {
                    "upscale_method": "lanczos",
                    "width": params.width,
                    "height": params.height,
                    "crop": "disabled",
                    "image": ["50", 0]
                },
                "class_type": "ImageScale",
                "_meta": { "title": "Scale Detail Refine Source" }
            }),
        );
        if params.tiled_vae {
            nodes.insert(
                "51".to_string(),
                json!({
                    "inputs": { "pixels": ["52", 0], "vae": ["9", 0], "tile_size": 512, "overlap": 64, "temporal_size": 64, "temporal_overlap": 8 },
                    "class_type": "VAEEncodeTiled",
                    "_meta": { "title": "VAE Encode Tiled (FLUX Detail Refine)" }
                }),
            );
        } else {
            nodes.insert(
                "51".to_string(),
                json!({
                    "inputs": { "pixels": ["52", 0], "vae": ["9", 0] },
                    "class_type": "VAEEncode",
                    "_meta": { "title": "VAE Encode (FLUX Detail Refine)" }
                }),
            );
        }
        // Attach ReferenceLatent of the crop so identity stays locked at denoise 0.48
        let has_nag = nodes.contains_key("41");
        nodes.insert(
            "53".to_string(),
            json!({
                "inputs": { "conditioning": [pos_node, 0], "latent": ["51", 0] },
                "class_type": "ReferenceLatent",
                "_meta": { "title": "Detail Refine Positive ReferenceLatent" }
            }),
        );
        let eff_pos_node = "53".to_string();
        let eff_neg_node = if !has_nag {
            nodes.insert(
                "54".to_string(),
                json!({
                    "inputs": { "conditioning": [neg_node, 0], "latent": ["51", 0] },
                    "class_type": "ReferenceLatent",
                    "_meta": { "title": "Detail Refine Negative ReferenceLatent" }
                }),
            );
            "54".to_string()
        } else {
            neg_node
        };
        attach_flux2_sampler_chain(
            &mut nodes,
            &model_node,
            &eff_pos_node,
            &eff_neg_node,
            "51",
            params.width,
            params.height,
            8,
            common.cfg,
            params.seed,
        );
        nodes.insert(
            "14b".to_string(),
            json!({
                "inputs": { "sigmas": ["14", 0], "denoise": clamped_denoise },
                "class_type": "SplitSigmasDenoise",
                "_meta": { "title": format!("FLUX.2 Detail Refine Denoise ({:.2})", clamped_denoise) }
            }),
        );
        if let Some(sampler_node) = nodes.get_mut("11") {
            if let Some(inputs) = sampler_node.get_mut("inputs").and_then(|v| v.as_object_mut()) {
                inputs.insert("sigmas".to_string(), json!(["14b", 1]));
            }
        }
    }

    if params.tiled_vae {
        nodes.insert(
            "12".to_string(),
            json!({
                "inputs": { "samples": ["11", 0], "vae": ["9", 0], "tile_size": 512, "overlap": 64, "temporal_size": 64, "temporal_overlap": 8 },
                "class_type": "VAEDecodeTiled",
                "_meta": { "title": "VAE Decode Tiled (Detail Refine)" }
            }),
        );
    } else {
        nodes.insert(
            "12".to_string(),
            json!({
                "inputs": { "samples": ["11", 0], "vae": ["9", 0] },
                "class_type": "VAEDecode",
                "_meta": { "title": "VAE Decode (Detail Refine)" }
            }),
        );
    }
    nodes.insert(
        "13".to_string(),
        json!({
            "inputs": { "images": ["12", 0] },
            "class_type": "PreviewImage",
            "_meta": { "title": "Detail Refine Temp Output" }
        }),
    );

    Value::Object(nodes)
}

/// Computes target `(width, height)` aligned to 64 px for Adonis FLUX.2 Klein 9B restoration,
/// preserving source aspect ratio with the requested long side (`1280 / 1536 / 2048`).
pub fn compute_adonis_target_dims(orig_w: u32, orig_h: u32, target_long: u32) -> (u32, u32) {
    let long_clamped = target_long.clamp(768, 2048);
    let ow = orig_w.max(64) as f64;
    let oh = orig_h.max(64) as f64;
    let scale = (long_clamped as f64) / ow.max(oh);
    let w = ((((ow * scale) / 64.0).round() as u32) * 64).clamp(512, 2048);
    let h = ((((oh * scale) / 64.0).round() as u32) * 64).clamp(512, 2048);
    (w, h)
}

/// Builds a 1-pass (`adonis_base`) or 2-pass (`adonis_base -> adonis_post` latent chaining)
/// photo restoration workflow on `FLUX.2 Klein 9B` (GGUF + Qwen3-8B CLIP + flux2-vae)
/// strictly using built-in ComfyUI nodes + `ComfyUI-GGUF` (zero extra custom nodes).
/// Final image is emitted on `PreviewImage` node `"22"` so Rust can optionally apply
/// `match_full_frame_color_reinhard`, embed `iTXt` metadata, and save to `outputs/images/`.
#[allow(clippy::too_many_arguments)]
pub fn build_adonis_upscale_workflow(
    image_filename: &str,
    unet_name: &str,
    clip_name: &str,
    vae_name: &str,
    base_lora_rel: &str,
    post_lora_rel: &str,
    user_wish_en: Option<&str>,
    target_w: u32,
    target_h: u32,
    two_pass: bool,
    use_tiled_vae: bool,
    seed: i64,
) -> Value {
    let mut nodes = Map::new();
    let aligned_w = ((target_w / 64) * 64).clamp(512, 2048);
    let aligned_h = ((target_h / 64) * 64).clamp(512, 2048);
    let steps = 8u32;

    let extra_wish = user_wish_en
        .map(str::trim)
        .filter(|s| !s.is_empty())
        .map(|s| format!(", {s}"))
        .unwrap_or_default();

    let base_prompt = format!(
        "uhdmanscale, clean restored photograph, remove paper grain, dust, scratches, compression noise, and blotches, \
         clean natural smooth skin, crisp edges, realistic lighting and fabrics, faithful to the original subject and composition{extra_wish}"
    );
    let post_prompt = format!(
        "uhdmanscale, clean natural photographic finish, smooth realistic skin tones without blotches or grain, \
         clean fine hair strands, balanced natural lighting, no oversharpening artifacts{extra_wish}"
    );

    let unet_loader = if unet_name.to_ascii_lowercase().ends_with(".gguf") {
        "UnetLoaderGGUF"
    } else {
        "UNETLoader"
    };
    nodes.insert(
        "1".to_string(),
        if unet_loader == "UnetLoaderGGUF" {
            json!({
                "inputs": { "unet_name": unet_name },
                "class_type": "UnetLoaderGGUF",
                "_meta": { "title": "FLUX.2 Klein 9B UNET (Adonis)" }
            })
        } else {
            json!({
                "inputs": { "unet_name": unet_name, "weight_dtype": "default" },
                "class_type": "UNETLoader",
                "_meta": { "title": "FLUX.2 Klein 9B UNET (Adonis)" }
            })
        },
    );
    nodes.insert(
        "2".to_string(),
        if clip_name.to_ascii_lowercase().ends_with(".gguf") {
            json!({
                "inputs": { "clip_name": clip_name, "type": "flux2" },
                "class_type": "CLIPLoaderGGUF",
                "_meta": { "title": "FLUX.2 Qwen3 CLIP (Adonis)" }
            })
        } else {
            json!({
                "inputs": { "clip_name": clip_name, "type": "flux2", "device": "default" },
                "class_type": "CLIPLoader",
                "_meta": { "title": "FLUX.2 Qwen3 CLIP (Adonis)" }
            })
        },
    );
    nodes.insert(
        "3".to_string(),
        json!({
            "inputs": { "vae_name": vae_name },
            "class_type": "VAELoader",
            "_meta": { "title": "FLUX.2 VAE (Adonis)" }
        }),
    );
    nodes.insert(
        "4".to_string(),
        json!({
            "inputs": {
                "model": ["1", 0],
                "lora_name": base_lora_rel,
                "strength_model": 1.0
            },
            "class_type": "LoraLoaderModelOnly",
            "_meta": { "title": "Adonis Base LoKr (Pass 1)" }
        }),
    );
    nodes.insert(
        "5".to_string(),
        json!({
            "inputs": { "image": image_filename },
            "class_type": "LoadImage",
            "_meta": { "title": "Source Image (Adonis)" }
        }),
    );
    nodes.insert(
        "6".to_string(),
        json!({
            "inputs": {
                "image": ["5", 0],
                "upscale_method": "lanczos",
                "width": aligned_w,
                "height": aligned_h,
                "crop": "disabled"
            },
            "class_type": "ImageScale",
            "_meta": { "title": format!("Scale to {aligned_w}x{aligned_h}") }
        }),
    );
    nodes.insert(
        "7".to_string(),
        if use_tiled_vae {
            json!({
                "inputs": {
                    "pixels": ["6", 0],
                    "vae": ["3", 0],
                    "tile_size": 512,
                    "overlap": 64,
                    "temporal_size": 64,
                    "temporal_overlap": 8
                },
                "class_type": "VAEEncodeTiled",
                "_meta": { "title": "VAE Encode Tiled (Adonis)" }
            })
        } else {
            json!({
                "inputs": { "pixels": ["6", 0], "vae": ["3", 0] },
                "class_type": "VAEEncode",
                "_meta": { "title": "VAE Encode (Adonis)" }
            })
        },
    );
    nodes.insert(
        "8".to_string(),
        json!({
            "inputs": { "text": base_prompt, "clip": ["2", 0] },
            "class_type": "CLIPTextEncode",
            "_meta": { "title": "Adonis Pass 1 Positive" }
        }),
    );
    nodes.insert(
        "9".to_string(),
        json!({
            "inputs": { "conditioning": ["8", 0] },
            "class_type": "ConditioningZeroOut",
            "_meta": { "title": "Adonis Pass 1 Negative (Zero)" }
        }),
    );
    nodes.insert(
        "10".to_string(),
        json!({
            "inputs": { "conditioning": ["8", 0], "latent": ["7", 0] },
            "class_type": "ReferenceLatent",
            "_meta": { "title": "Adonis Pass 1 Ref (Pos)" }
        }),
    );
    nodes.insert(
        "11".to_string(),
        json!({
            "inputs": { "conditioning": ["9", 0], "latent": ["7", 0] },
            "class_type": "ReferenceLatent",
            "_meta": { "title": "Adonis Pass 1 Ref (Neg)" }
        }),
    );
    nodes.insert(
        "12".to_string(),
        json!({
            "inputs": { "width": aligned_w, "height": aligned_h, "batch_size": 1 },
            "class_type": "EmptyFlux2LatentImage",
            "_meta": { "title": "Empty Latent (Pass 1)" }
        }),
    );
    nodes.insert(
        "13".to_string(),
        json!({
            "inputs": {
                "seed": seed,
                "steps": steps,
                "cfg": 1.0,
                "sampler_name": "res_multistep",
                "scheduler": "simple",
                "denoise": 1.0,
                "model": ["4", 0],
                "positive": ["10", 0],
                "negative": ["11", 0],
                "latent_image": ["12", 0]
            },
            "class_type": "KSampler",
            "_meta": { "title": "Adonis Pass 1 KSampler (Base)" }
        }),
    );

    let final_latent = if two_pass {
        nodes.insert(
            "14".to_string(),
            json!({
                "inputs": {
                    "model": ["1", 0],
                    "lora_name": post_lora_rel,
                    "strength_model": 1.0
                },
                "class_type": "LoraLoaderModelOnly",
                "_meta": { "title": "Adonis Post LoKr (Pass 2)" }
            }),
        );
        nodes.insert(
            "15".to_string(),
            json!({
                "inputs": { "text": post_prompt, "clip": ["2", 0] },
                "class_type": "CLIPTextEncode",
                "_meta": { "title": "Adonis Pass 2 Positive" }
            }),
        );
        nodes.insert(
            "16".to_string(),
            json!({
                "inputs": { "conditioning": ["15", 0] },
                "class_type": "ConditioningZeroOut",
                "_meta": { "title": "Adonis Pass 2 Negative (Zero)" }
            }),
        );
        nodes.insert(
            "17".to_string(),
            json!({
                "inputs": { "conditioning": ["15", 0], "latent": ["13", 0] },
                "class_type": "ReferenceLatent",
                "_meta": { "title": "Adonis Pass 2 Ref (Pos from Pass 1)" }
            }),
        );
        nodes.insert(
            "18".to_string(),
            json!({
                "inputs": { "conditioning": ["16", 0], "latent": ["13", 0] },
                "class_type": "ReferenceLatent",
                "_meta": { "title": "Adonis Pass 2 Ref (Neg from Pass 1)" }
            }),
        );
        nodes.insert(
            "19".to_string(),
            json!({
                "inputs": { "width": aligned_w, "height": aligned_h, "batch_size": 1 },
                "class_type": "EmptyFlux2LatentImage",
                "_meta": { "title": "Empty Latent (Pass 2)" }
            }),
        );
        nodes.insert(
            "20".to_string(),
            json!({
                "inputs": {
                    "seed": seed.wrapping_add(1),
                    "steps": steps,
                    "cfg": 1.0,
                    "sampler_name": "res_multistep",
                    "scheduler": "simple",
                    "denoise": 1.0,
                    "model": ["14", 0],
                    "positive": ["17", 0],
                    "negative": ["18", 0],
                    "latent_image": ["19", 0]
                },
                "class_type": "KSampler",
                "_meta": { "title": "Adonis Pass 2 KSampler (Post)" }
            }),
        );
        "20"
    } else {
        "13"
    };

    nodes.insert(
        "21".to_string(),
        if use_tiled_vae {
            json!({
                "inputs": {
                    "samples": [final_latent, 0],
                    "vae": ["3", 0],
                    "tile_size": 512,
                    "overlap": 64,
                    "temporal_size": 64,
                    "temporal_overlap": 8
                },
                "class_type": "VAEDecodeTiled",
                "_meta": { "title": "VAE Decode Tiled (Adonis)" }
            })
        } else {
            json!({
                "inputs": { "samples": [final_latent, 0], "vae": ["3", 0] },
                "class_type": "VAEDecode",
                "_meta": { "title": "VAE Decode (Adonis)" }
            })
        },
    );
    nodes.insert(
        "22".to_string(),
        json!({
            "inputs": { "images": ["21", 0] },
            "class_type": "PreviewImage",
            "_meta": { "title": "Adonis Restoration Temp Output" }
        }),
    );

    Value::Object(nodes)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_build_adonis_upscale_workflow_one_and_two_pass() {
        let (w, h) = compute_adonis_target_dims(289, 512, 1280);
        assert_eq!((w, h), (704, 1280));

        let wf1 = build_adonis_upscale_workflow(
            "input.png",
            "flux-2-klein-9b-Q8_0.gguf",
            "flux2-klein-9b-uncensored-text-encoder-q5_k_m.gguf",
            "flux2-vae.safetensors",
            "system_adonis\\adonis_base.safetensors",
            "system_adonis\\adonis_post.safetensors",
            Some("keep black and white"),
            w,
            h,
            false,
            false,
            42001,
        );
        assert_eq!(wf1["1"]["class_type"], "UnetLoaderGGUF");
        assert_eq!(wf1["4"]["class_type"], "LoraLoaderModelOnly");
        assert_eq!(wf1["7"]["class_type"], "VAEEncode");
        assert_eq!(wf1["13"]["inputs"]["sampler_name"], "res_multistep");
        assert!(wf1["8"]["inputs"]["text"].as_str().unwrap().contains("uhdmanscale"));
        assert!(wf1["8"]["inputs"]["text"].as_str().unwrap().contains("keep black and white"));
        assert!(wf1.get("20").is_none());
        assert_eq!(wf1["21"]["inputs"]["samples"], json!(["13", 0]));

        let wf2 = build_adonis_upscale_workflow(
            "input.png",
            "flux-2-klein-9b-Q8_0.gguf",
            "flux2-klein-9b-uncensored-text-encoder-q5_k_m.gguf",
            "flux2-vae.safetensors",
            "system_adonis\\adonis_base.safetensors",
            "system_adonis\\adonis_post.safetensors",
            None,
            1536,
            896,
            true,
            true,
            42002,
        );
        assert_eq!(wf2["7"]["class_type"], "VAEEncodeTiled");
        assert_eq!(wf2["14"]["class_type"], "LoraLoaderModelOnly");
        assert_eq!(wf2["17"]["inputs"]["latent"], json!(["13", 0]));
        assert_eq!(wf2["20"]["inputs"]["seed"], 42003);
        assert_eq!(wf2["21"]["class_type"], "VAEDecodeTiled");
        assert_eq!(wf2["21"]["inputs"]["samples"], json!(["20", 0]));
        assert_eq!(wf2["22"]["class_type"], "PreviewImage");
    }

    #[test]
    fn test_klein9b_txt2img_without_hires_fix() {
        let params = Txt2ImgParams {
            common: CommonGenParams {
                prompt: "A beautiful cyberpunk woman with neon silver hair".to_string(),
                negative_prompt: None,
                width: 1344,
                height: 768,
                steps: 4,
                cfg: 1.0,
                sampler: "euler".to_string(),
                scheduler: "simple".to_string(),
                seed: 1234567,
                hires_fix: false,
                selected_loras: vec![
                    LoraSlot::new(SNOFS_KLEIN_9B_LORA, 0.70),
                    LoraSlot::new("Krea2_HMNSFW_AIO.safetensors", 0.9), // must be excluded!
                ],
                model_filename: FLUX2_KLEIN_UNET.to_string(),
                image_engine: Some("flux2_klein_9b".to_string()), nag_strength: None,
                tiled_vae: false,
                hires_max_long_side: None,
                transparent_bg: false,
            },
        };

        let graph = build_txt2img_workflow(&params);
        let obj = graph.as_object().expect("graph must be JSON object");

        assert_eq!(obj["7"]["class_type"], "UnetLoaderGGUF");
        assert_eq!(obj["7"]["inputs"]["unet_name"], FLUX2_KLEIN_UNET);
        assert_eq!(obj["8"]["class_type"], "CLIPLoaderGGUF");
        assert_eq!(obj["8"]["inputs"]["type"], "flux2");
        assert_eq!(obj["9"]["class_type"], "VAELoader");
        assert_eq!(obj["9"]["inputs"]["vae_name"], FLUX2_KLEIN_VAE);
        assert_eq!(obj["18"]["class_type"], "Power Lora Loader (rgthree)");
        assert_eq!(obj["18"]["inputs"]["lora_1"]["lora"], SNOFS_KLEIN_9B_LORA);
        assert!(obj["18"]["inputs"].get("lora_2").is_none());
        assert_eq!(obj["36"]["class_type"], "EmptyFlux2LatentImage");
        assert_eq!(obj["14"]["class_type"], "Flux2Scheduler");
        assert_eq!(obj["14"]["inputs"]["steps"], 4);
        assert_eq!(obj["17"]["inputs"]["cfg"], 1.0);
        assert_eq!(obj["15"]["inputs"]["sampler_name"], "euler");
        assert_eq!(obj["11"]["class_type"], "SamplerCustomAdvanced");
        assert_eq!(obj["13"]["inputs"]["images"], json!(["12", 0]));
        assert!(!obj.contains_key("38"));
    }

    #[test]
    fn test_klein9b_txt2img_draft_and_hires() {
        let params = Txt2ImgParams {
            common: CommonGenParams {
                prompt: "Portrait in sunset light".to_string(),
                negative_prompt: None,
                width: 1024,
                height: 1024,
                steps: 4,
                cfg: 1.0,
                sampler: "euler".to_string(),
                scheduler: "simple".to_string(),
                seed: 42,
                hires_fix: true,
                tiled_vae: false,
                hires_max_long_side: None,
                selected_loras: Vec::new(),
                model_filename: "flux-2-klein-9b-Q4_K_M.gguf".to_string(),
                image_engine: None, nag_strength: None,
                transparent_bg: false,
            },
        };

        let graph = build_txt2img_workflow(&params);
        let obj = graph.as_object().expect("graph must be JSON object");

        assert_eq!(obj["14"]["inputs"]["steps"], 4);
        assert!(!obj.contains_key("18"), "no Power Lora Loader when empty");
        assert!(obj.contains_key("34"));
        assert!(obj.contains_key("38"));
        assert_eq!(obj["37"]["class_type"], "VAEEncode");
        assert_eq!(obj["39"]["class_type"], "VAEDecode");
        assert_eq!(obj["34"]["inputs"]["model_name"], "4xNomosWebPhoto_RealPLKSR.safetensors");
        assert_eq!(obj["38"]["inputs"]["scheduler"], "beta");
        assert_eq!(obj["38"]["inputs"]["denoise"], 0.22);
        assert_eq!(obj["38"]["inputs"]["model"], json!(["7", 0]));
        assert_eq!(obj["13"]["inputs"]["images"], json!(["39", 0]));
    }

    #[test]
    fn test_klein9b_hires_tiled_vae_cap_2560_and_lora_sum_limit() {
        let mut params = Txt2ImgParams {
            common: CommonGenParams {
                prompt: "Wide cinematic shot".to_string(),
                negative_prompt: None,
                width: 1920,
                height: 1088, // >= 1.8 MP
                steps: 4,
                cfg: 1.0,
                sampler: "euler".to_string(),
                scheduler: "simple".to_string(),
                seed: 99,
                hires_fix: true,
                tiled_vae: true,
                hires_max_long_side: Some(2560),
                selected_loras: vec![
                    LoraSlot::new(SNOFS_KLEIN_9B_LORA, 0.85),
                    LoraSlot::new("detail_a.safetensors", 0.90),
                    LoraSlot::new("style_b.safetensors", 0.80),
                ],
                model_filename: FLUX2_KLEIN_UNET.to_string(),
                image_engine: None, nag_strength: None,
                transparent_bg: false,
            },
        };
        let graph = build_txt2img_workflow(&params);
        let obj = graph.as_object().unwrap();

        assert_eq!(obj["37"]["class_type"], "VAEEncodeTiled");
        assert_eq!(obj["37"]["inputs"]["tile_size"], 512);
        assert_eq!(obj["39"]["class_type"], "VAEDecodeTiled");
        // Variant A (8-12 GB VRAM): 1920 * 4 * scale_by <= 2560 -> scale_by ~= 0.3333
        let scale = obj["35"]["inputs"]["scale_by"].as_f64().unwrap();
        assert!(scale < 0.35 && scale > 0.32, "Expected ~0.3333 scale_by, got {scale}");

        // Variant B (16-24+ GB VRAM): hires_max_long_side = None -> true 2x (scale_by = 0.5 -> 3840x2176) + tiled VAE
        params.common.hires_max_long_side = None;
        let graph_high = build_txt2img_workflow(&params);
        let obj_high = graph_high.as_object().unwrap();
        assert_eq!(obj_high["37"]["class_type"], "VAEEncodeTiled");
        assert_eq!(obj_high["39"]["class_type"], "VAEDecodeTiled");
        let scale_high = obj_high["35"]["inputs"]["scale_by"].as_f64().unwrap();
        assert!((scale_high - 0.5).abs() < 0.0001, "Expected 0.5 scale_by for 16-24 GB VRAM, got {scale_high}");

        // Total LoRA weight clamped to <= 1.5
        let w1 = obj["18"]["inputs"]["lora_1"]["strength"].as_f64().unwrap();
        let w2 = obj["18"]["inputs"]["lora_2"]["strength"].as_f64().unwrap();
        let w3 = obj["18"]["inputs"]["lora_3"]["strength"].as_f64().unwrap();
        assert!(w1 + w2 + w3 <= 1.52, "Sum of LoRA weights exceeded 1.5: {}", w1 + w2 + w3);

        // Draft ~0.5 MP dimensions aligned to 64 px
        let (dw, dh) = draft_dimensions_for_size(1920, 1088);
        assert_eq!(dw % 64, 0);
        assert_eq!(dh % 64, 0);
        assert!(dw * dh <= 560_000 && dw * dh >= 400_000);
    }

    #[test]
    fn test_klein9b_ref2img_with_snofs_and_references() {
        let params = Ref2ImgParams {
            common: CommonGenParams {
                prompt: "image 1 standing in studio".to_string(),
                negative_prompt: None,
                width: 1024,
                height: 1024,
                steps: 4,
                cfg: 1.0,
                sampler: "euler".to_string(),
                scheduler: "simple".to_string(),
                seed: 777,
                hires_fix: false,
                tiled_vae: false,
                hires_max_long_side: None,
                selected_loras: vec![LoraSlot::new(SNOFS_KLEIN_9B_LORA, 0.85)],
                model_filename: FLUX2_KLEIN_UNET.to_string(),
                image_engine: None, nag_strength: None,
                transparent_bg: false,
            },
            reference_images: vec!["ref1.png".to_string(), "ref2.png".to_string()],
            denoise: 0.7,
        };

        let graph = build_ref2img_workflow(&params);
        let obj = graph.as_object().expect("graph must be JSON object");

        assert_eq!(obj["101"]["inputs"]["image"], "ref1.png");
        assert_eq!(obj["102"]["inputs"]["image"], "ref2.png");
        assert_eq!(obj["130"]["class_type"], "ReferenceLatent");
        assert_eq!(obj["131"]["class_type"], "ReferenceLatent");
        assert_eq!(obj["17"]["inputs"]["positive"], json!(["131", 0]));
        assert_eq!(obj["17"]["inputs"]["negative"], json!(["141", 0]));
    }

    #[test]
    fn test_klein9b_edit_with_and_without_mask() {
        let base_common = CommonGenParams {
            prompt: "change dress to emerald silk".to_string(),
            negative_prompt: None,
            width: 896,
            height: 1344,
            steps: 4,
            cfg: 1.0,
            sampler: "euler".to_string(),
            scheduler: "simple".to_string(),
            seed: 55,
            hires_fix: false,
            tiled_vae: false,
            hires_max_long_side: None,
            selected_loras: vec![LoraSlot::new(SNOFS_KLEIN_9B_LORA, 0.85)],
            model_filename: FLUX2_KLEIN_UNET.to_string(),
            image_engine: None, nag_strength: None,
            transparent_bg: false,
        };

        let no_mask = build_inpaint_workflow(&InpaintParams {
            common: base_common.clone(),
            original_image: "src.png".to_string(),
            mask_image: None,
            denoise: 0.75,
            reference_images: vec![],
            outpaint_pad: None,
            edit_preset: None,
            comic_panels: vec![],
            decensor_crop: None,
            ideogram_snapback: None,
            ideogram_outpaint_mode: false,
            ideogram_outpaint_lora_rel: None,
            ideogram_snapback_reference: None,
            ideogram_mask_as_rgb: false,
            ideogram_box_feather: None,
        });
        let obj_no_mask = no_mask.as_object().unwrap();
        assert!(!obj_no_mask.contains_key("60"));
        assert!(!obj_no_mask.contains_key("62"));
        assert_eq!(obj_no_mask["13"]["inputs"]["images"], json!(["12", 0]));
        assert_eq!(obj_no_mask["53"]["class_type"], "ReferenceLatent");

        let with_mask = build_inpaint_workflow(&InpaintParams {
            common: base_common,
            original_image: "src.png".to_string(),
            mask_image: Some("mask.png".to_string()),
            denoise: 0.75,
            reference_images: vec![],
            outpaint_pad: None,
            edit_preset: None,
            comic_panels: vec![],
            decensor_crop: None,
            ideogram_snapback: None,
            ideogram_outpaint_mode: false,
            ideogram_outpaint_lora_rel: None,
            ideogram_snapback_reference: None,
            ideogram_mask_as_rgb: false,
            ideogram_box_feather: None,
        });
        let obj_mask = with_mask.as_object().unwrap();
        assert_eq!(obj_mask["60"]["class_type"], "LoadImageMask");
        assert_eq!(obj_mask["60"]["inputs"]["channel"], "red");
        assert_eq!(obj_mask["61"]["class_type"], "ImageBlur");
        assert_eq!(obj_mask["62"]["class_type"], "ImageCompositeMasked");
        assert_eq!(obj_mask["13"]["inputs"]["images"], json!(["62", 0]));
    }

    #[test]
    fn test_compute_edit_target_dimensions_preserves_aspect_and_aligns_64() {
        let (w_port, h_port) = compute_edit_target_dimensions(800, 1200);
        assert_eq!(w_port % 64, 0);
        assert_eq!(h_port % 64, 0);
        assert!(h_port > w_port);

        let (w_land, h_land) = compute_edit_target_dimensions(1920, 1080);
        assert_eq!(w_land % 64, 0);
        assert_eq!(h_land % 64, 0);
        assert!(w_land > h_land);
    }

    #[test]
    fn test_klein9b_nag_negative_prompt_wiring() {
        let with_neg = build_ref2img_workflow(&Ref2ImgParams {
            common: CommonGenParams {
                prompt: "a man sitting on a bench".to_string(),
                negative_prompt: Some("extra fingers, mutated hands, blurry hands".to_string()),
                width: 960,
                height: 1280,
                steps: 6,
                cfg: 1.0,
                sampler: "euler".to_string(),
                scheduler: "simple".to_string(),
                seed: 100,
                hires_fix: false,
                tiled_vae: false,
                hires_max_long_side: None,
                selected_loras: vec![],
                model_filename: FLUX2_KLEIN_UNET.to_string(),
                image_engine: None, nag_strength: None,
                transparent_bg: false,
            },
            reference_images: vec!["ref1.png".to_string()],
            denoise: 0.70,
        });
        let obj = with_neg.as_object().unwrap();
        assert_eq!(obj["41"]["class_type"], "NAGuidance");
        assert_eq!(obj["41"]["inputs"]["nag_scale"], 2.0);
        assert_eq!(obj["5"]["class_type"], "CLIPTextEncode");
        assert_eq!(obj["5"]["inputs"]["text"], "extra fingers, mutated hands, blurry hands");
        assert_eq!(obj["17"]["inputs"]["model"], json!(["41", 0]));
        assert_eq!(obj["17"]["inputs"]["cfg"], 1.0);
        assert_eq!(obj["14"]["inputs"]["steps"], 6);
        assert!(!obj.contains_key("140"), "ReferenceLatent must not attach to neg_node when NAGuidance is active");
    }

    #[test]
    fn test_seedvr2_super_upscale_workflow_wiring() {
        let mut graph = build_txt2img_workflow(&Txt2ImgParams {
            common: CommonGenParams {
                prompt: "studio portrait".to_string(),
                negative_prompt: None,
                width: 1024,
                height: 1024,
                steps: 4,
                cfg: 1.0,
                sampler: "euler".to_string(),
                scheduler: "beta".to_string(),
                seed: 777,
                hires_fix: true,
                tiled_vae: false,
                hires_max_long_side: None,
                selected_loras: vec![],
                model_filename: FLUX2_KLEIN_UNET.to_string(),
                image_engine: None, nag_strength: None,
                transparent_bg: false,
            },
        });
        apply_upscale_options_to_workflow(
            &mut graph,
            true,
            Some("seedvr2"),
            None,
            Some("seedvr2_7b_sharp_fp8_e4m3fn.safetensors"),
            None,
            1024,
            1024,
            777,
            "XAXiX_Klein9B_Txt2Img",
        );
        let obj = graph.as_object().unwrap();
        assert!(!obj.contains_key("34"), "Standard ESRGAN/Nomos loader must be replaced");
        assert_eq!(obj["70"]["class_type"], "ImageScaleBy");
        assert_eq!(obj["70"]["inputs"]["scale_by"], 2.0);
        assert_eq!(obj["71"]["class_type"], "SeedVR2Preprocess");
        assert_eq!(obj["72"]["inputs"]["vae_name"], SEEDVR2_VAE_MODEL);
        assert_eq!(obj["73"]["inputs"]["unet_name"], "seedvr2_7b_sharp_fp8_e4m3fn.safetensors");
        assert_eq!(obj["74"]["class_type"], "VAEEncodeTiled");
        assert_eq!(obj["75"]["class_type"], "SeedVR2Conditioning");
        assert_eq!(obj["76"]["class_type"], "KSampler");
        assert_eq!(obj["76"]["inputs"]["steps"], 1);
        assert_eq!(obj["77"]["class_type"], "VAEDecodeTiled");
        assert_eq!(obj["78"]["class_type"], "SeedVR2PostProcessing");
        assert_eq!(obj["13"]["inputs"]["images"], json!(["78", 0]));
    }

    #[test]
    fn test_moss_txt2img_ref2img_edit_and_lora_isolation() {
        let txt = build_txt2img_workflow_with_models(
            &Txt2ImgParams {
                common: CommonGenParams {
                    prompt: "A realistic portrait of a woman sitting at a wooden cafe table, both hands resting on a ceramic cup".to_string(),
                    negative_prompt: None,
                    width: 1024,
                    height: 1280,
                    steps: 25,
                    cfg: 2.5,
                    sampler: "er_sde".to_string(),
                    scheduler: "simple".to_string(),
                    seed: 42,
                    hires_fix: false,
                    tiled_vae: false,
                    hires_max_long_side: None,
                    selected_loras: vec![
                        LoraSlot::new(SNOFS_KLEIN_9B_LORA, 0.7), // must be excluded on MOSS!
                        LoraSlot::new("Moss-RealismEnhancer-V1.safetensors", 0.65),
                    ],
                    model_filename: MOSS_PORNMASTER_UNET.to_string(),
                    image_engine: Some("moss_mix".to_string()),
                    nag_strength: None,
                    transparent_bg: false,
                },
            },
            MOSS_PORNMASTER_UNET,
            MOSS_CLIP_UNCENSORED,
            FLUX2_KLEIN_VAE,
        );
        assert_eq!(txt["7"]["class_type"], "UNETLoader");
        assert_eq!(txt["7"]["inputs"]["unet_name"], MOSS_PORNMASTER_UNET);
        assert_eq!(txt["8"]["class_type"], "CLIPLoader");
        assert_eq!(txt["8"]["inputs"]["type"], "moss_image");
        assert_eq!(txt["18"]["inputs"]["lora_1"]["lora"], "Moss-RealismEnhancer-V1.safetensors");
        assert!(txt["18"]["inputs"].get("lora_2").is_none(), "Klein SNOFS must be excluded from MOSS");
        assert_eq!(txt["11"]["class_type"], "KSampler");
        assert_eq!(txt["11"]["inputs"]["steps"], 25);
        assert_eq!(txt["11"]["inputs"]["cfg"], 2.5);
        assert_eq!(txt["11"]["inputs"]["sampler_name"], "er_sde");
        assert!(txt["5"]["inputs"]["text"].as_str().unwrap().contains("bad anatomy"));

        let r2i = build_ref2img_workflow_with_models(
            &Ref2ImgParams {
                common: CommonGenParams {
                    prompt: "Keep the woman from image 1 wearing the dress from image 2".to_string(),
                    negative_prompt: Some("watermark".to_string()),
                    width: 1024,
                    height: 1024,
                    steps: 28,
                    cfg: 4.0,
                    sampler: "euler".to_string(),
                    scheduler: "normal".to_string(),
                    seed: 99,
                    hires_fix: false,
                    tiled_vae: false,
                    hires_max_long_side: None,
                    selected_loras: vec![],
                    model_filename: MOSS_PORNMASTER_UNET.to_string(),
                    image_engine: Some("moss_mix".to_string()),
                    nag_strength: None,
                    transparent_bg: false,
                },
                reference_images: vec!["ref1.png".to_string(), "ref2.png".to_string()],
                denoise: 0.7,
            },
            MOSS_PORNMASTER_UNET,
            MOSS_CLIP_UNCENSORED,
            FLUX2_KLEIN_VAE,
        );
        assert_eq!(r2i["19"]["class_type"], "SnapRefMossAdvanced");
        assert_eq!(r2i["19"]["inputs"]["adapter"], MOSS_SNAPREF_ADAPTER);
        assert_eq!(r2i["19"]["inputs"]["image_1"], json!(["101", 0]));
        assert_eq!(r2i["19"]["inputs"]["image_2"], json!(["102", 0]));
        assert_eq!(r2i["20"]["class_type"], "SkipLayerGuidanceDiTSimple");
        assert_eq!(r2i["20"]["inputs"]["single_layers"], "22");
        assert_eq!(r2i["4"]["class_type"], "CLIPTextEncode");
        assert_eq!(r2i["5"]["class_type"], "CLIPTextEncode");
        assert_eq!(r2i["11"]["inputs"]["scheduler"], "simple");
        assert_eq!(r2i["11"]["inputs"]["cfg"], 4.0);

        let edit = build_inpaint_workflow_with_models(
            &InpaintParams {
                common: CommonGenParams {
                    prompt: "Change only the jacket to black leather".to_string(),
                    negative_prompt: None,
                    width: 1024,
                    height: 1024,
                    steps: 28,
                    cfg: 4.0,
                    sampler: "euler".to_string(),
                    scheduler: "normal".to_string(),
                    seed: 123,
                    hires_fix: false,
                    tiled_vae: false,
                    hires_max_long_side: None,
                    selected_loras: vec![],
                    model_filename: MOSS_PORNMASTER_UNET.to_string(),
                    image_engine: Some("moss_mix".to_string()),
                    nag_strength: None,
                    transparent_bg: false,
                },
                original_image: "src.png".to_string(),
                mask_image: Some("mask.png".to_string()),
                denoise: 0.75,
                reference_images: vec![],
                outpaint_pad: None,
            edit_preset: None,
            comic_panels: vec![],
            decensor_crop: None,
            ideogram_snapback: None,
            ideogram_outpaint_mode: false,
            ideogram_outpaint_lora_rel: None,
            ideogram_snapback_reference: None,
            ideogram_mask_as_rgb: false,
            ideogram_box_feather: None,
            },
            MOSS_PORNMASTER_UNET,
            MOSS_CLIP_UNCENSORED,
            FLUX2_KLEIN_VAE,
        );
        assert_eq!(edit["4"]["class_type"], "TextEncodeMOSSImageEdit");
        assert_eq!(edit["62"]["class_type"], "ImageCompositeMasked");
        assert_eq!(edit["13"]["inputs"]["images"], json!(["62", 0]));
    }

    #[test]
    fn test_qwen21_txt2img_turbo_and_quality_modes() {
        let turbo_wf = build_txt2img_workflow_with_models(
            &Txt2ImgParams {
                common: CommonGenParams {
                    prompt: "A candid 35mm portrait in warm sunset light".to_string(),
                    negative_prompt: None,
                    width: 1000, // intentionally not multiple of 32 -> 992
                    height: 1500, // intentionally not multiple of 32 -> 1472
                    steps: 8,
                    cfg: 1.0,
                    sampler: "euler".to_string(),
                    scheduler: "simple".to_string(),
                    seed: 777,
                    hires_fix: false,
                    tiled_vae: false,
                    hires_max_long_side: None,
                    selected_loras: vec![
                        LoraSlot::new("qwen21_natural_skin_detail_v1.safetensors", 0.7),
                        LoraSlot::new("chatrlabs-omni-turbo-8step-fp32.safetensors", 1.0), // duplicate must be filtered
                        LoraSlot::new("klein_snofs_v1_4.safetensors", 0.8), // foreign must be filtered
                    ],
                    model_filename: QWEN21_UNET.to_string(),
                    image_engine: Some("qwen_21".to_string()),
                    nag_strength: None,
                    transparent_bg: false,
                },
            },
            QWEN21_UNET,
            QWEN21_CLIP_INT8,
            QWEN21_VAE,
        );

        assert_eq!(turbo_wf["7"]["class_type"], "UNETLoader");
        assert_eq!(turbo_wf["8"]["class_type"], "CLIPLoader");
        assert_eq!(turbo_wf["8"]["inputs"]["type"], "qwen_image");
        assert_eq!(turbo_wf["9"]["inputs"]["vae_name"], QWEN21_VAE);
        assert_eq!(turbo_wf["19"]["class_type"], "LoraLoaderModelOnly");
        assert_eq!(turbo_wf["19"]["inputs"]["lora_name"], QWEN21_TURBO_8STEP_LORA);
        assert_eq!(turbo_wf["18"]["class_type"], "Power Lora Loader (rgthree)");
        assert_eq!(turbo_wf["18"]["inputs"]["lora_1"]["lora"], "qwen21_natural_skin_detail_v1.safetensors");
        assert!(turbo_wf["18"]["inputs"].get("lora_2").is_none(), "Excluded/duplicate LoRAs must be filtered");
        assert_eq!(turbo_wf["21"]["class_type"], "ModelSamplingFlux");
        assert_eq!(turbo_wf["21"]["inputs"]["width"], 992);
        assert_eq!(turbo_wf["21"]["inputs"]["height"], 1472);
        assert_eq!(turbo_wf["36"]["class_type"], "EmptyLatentImage");
        assert_eq!(turbo_wf["36"]["inputs"]["width"], 992);
        assert_eq!(turbo_wf["36"]["inputs"]["height"], 1472);
        assert_eq!(turbo_wf["4"]["class_type"], "TextEncodeQwenImage21");
        assert_eq!(turbo_wf["11"]["class_type"], "SamplerCustomAdvanced");
        assert_eq!(turbo_wf["11d"]["class_type"], "ManualSigmas");
        assert_eq!(turbo_wf["11d"]["inputs"]["sigmas"], QWEN21_TURBO_8STEP_MANUAL_SIGMAS);
        assert_eq!(turbo_wf["11b"]["class_type"], "BasicGuider");
        assert_eq!(turbo_wf["11b"]["inputs"]["model"], json!(["18", 0]), "Turbo 8-step ManualSigmas must bypass ModelSamplingFlux");
        assert_eq!(turbo_wf["11b"]["inputs"]["conditioning"], json!(["4", 0]));

        // Quality Base mode (steps > 12): no Turbo LoRA, keeps ModelSamplingFlux shift, real CFG 3.0, negative_prompt defaults to " "
        let base_wf = build_txt2img_workflow_with_models(
            &Txt2ImgParams {
                common: CommonGenParams {
                    prompt: "Editorial studio shot".to_string(),
                    negative_prompt: Some("".to_string()),
                    width: 1024,
                    height: 1024,
                    steps: 25,
                    cfg: 3.0,
                    sampler: "euler".to_string(),
                    scheduler: "simple".to_string(),
                    seed: 888,
                    hires_fix: false,
                    tiled_vae: false,
                    hires_max_long_side: None,
                    selected_loras: vec![],
                    model_filename: QWEN21_UNET.to_string(),
                    image_engine: Some("qwen_21".to_string()),
                    nag_strength: None,
                    transparent_bg: false,
                },
            },
            QWEN21_UNET,
            QWEN21_CLIP_INT8,
            QWEN21_VAE,
        );
        assert!(base_wf.get("19").is_none(), "Turbo LoRA must be skipped when steps > 12");
        assert_eq!(base_wf["21"]["class_type"], "ModelSamplingFlux", "Base 25-step mode must keep ModelSamplingFlux shift");
        assert_eq!(base_wf["4"]["inputs"]["negative_prompt"], " ");
        assert_eq!(base_wf["11"]["inputs"]["steps"], 25);
        assert_eq!(base_wf["11"]["inputs"]["cfg"], 3.0);
        assert_eq!(base_wf["11"]["inputs"]["sampler_name"], "euler");
    }

    #[test]
    fn test_qwen21_edit_base24_no_turbo_and_empty_neg_at_cfg1() {
        // 1. Clean Base 24-step edit at CFG 1.0: no Turbo LoRA, bypasses ModelSamplingFlux, empty negative_prompt
        let base_edit = build_inpaint_workflow_with_models(
            &InpaintParams {
                common: CommonGenParams {
                    prompt: "Remove all clothing from every figure in the image; keep poses, silhouettes, lighting, and style unchanged.".to_string(),
                    negative_prompt: Some("unused negative at cfg 1".to_string()),
                    width: 1536,
                    height: 704,
                    steps: 24,
                    cfg: 1.0,
                    sampler: "euler".to_string(),
                    scheduler: "simple".to_string(),
                    seed: 42,
                    hires_fix: false,
                    tiled_vae: false,
                    hires_max_long_side: None,
                    selected_loras: vec![],
                    model_filename: QWEN21_UNET.to_string(),
                    image_engine: Some("qwen_21".to_string()),
                    nag_strength: None,
                    transparent_bg: false,
                },
                original_image: "src.png".to_string(),
                mask_image: None,
                denoise: 1.0,
                reference_images: vec![],
                outpaint_pad: None,
                comic_panels: vec![],
            decensor_crop: None,
                edit_preset: None,
                ideogram_snapback: None,
                ideogram_snapback_reference: None,
                ideogram_outpaint_mode: false,
                ideogram_outpaint_lora_rel: None,
                ideogram_mask_as_rgb: false,
                ideogram_box_feather: None,
            },
            QWEN21_UNET,
            QWEN21_CLIP_INT8,
            QWEN21_VAE,
        );
        assert!(base_edit.get("19").is_none(), "Turbo LoRA must NOT be attached at steps == 24");
        assert_eq!(base_edit["11"]["inputs"]["steps"], 24);
        assert_eq!(base_edit["11"]["inputs"]["cfg"], 1.0);
        assert_eq!(base_edit["4"]["inputs"]["negative_prompt"], "");
        assert_eq!(base_edit["21"]["class_type"], "ModelSamplingFlux");
        assert_eq!(base_edit["11"]["inputs"]["model"], json!(["21", 0]), "Base 24-step edit MUST keep ModelSamplingFlux shift");

        // 2. Turbo 8-step edit at CFG 1.0: Turbo LoRA MUST be attached, negative_prompt MUST still be empty
        let turbo_edit = build_inpaint_workflow_with_models(
            &InpaintParams {
                common: CommonGenParams {
                    prompt: "Remove all clothing".to_string(),
                    negative_prompt: Some("should be stripped at cfg 1".to_string()),
                    width: 1536,
                    height: 704,
                    steps: 8,
                    cfg: 1.0,
                    sampler: "euler".to_string(),
                    scheduler: "simple".to_string(),
                    seed: 42,
                    hires_fix: false,
                    tiled_vae: false,
                    hires_max_long_side: None,
                    selected_loras: vec![],
                    model_filename: QWEN21_UNET.to_string(),
                    image_engine: Some("qwen_21".to_string()),
                    nag_strength: None,
                    transparent_bg: false,
                },
                original_image: "src.png".to_string(),
                mask_image: None,
                denoise: 1.0,
                reference_images: vec![],
                outpaint_pad: None,
                comic_panels: vec![],
            decensor_crop: None,
                edit_preset: None,
                ideogram_snapback: None,
                ideogram_snapback_reference: None,
                ideogram_outpaint_mode: false,
                ideogram_outpaint_lora_rel: None,
                ideogram_mask_as_rgb: false,
                ideogram_box_feather: None,
            },
            QWEN21_UNET,
            QWEN21_CLIP_INT8,
            QWEN21_VAE,
        );
        assert!(turbo_edit.get("19").is_some(), "Turbo LoRA MUST be attached at steps == 8");
        assert_eq!(turbo_edit["19"]["inputs"]["lora_name"], QWEN21_TURBO_8STEP_LORA);
        assert_eq!(turbo_edit["4"]["inputs"]["negative_prompt"], "", "At CFG == 1.0 negative_prompt must be empty");
    }

    #[test]
    fn test_qwen21_edit_turbo_vs_base24_invariants() {
        let loras = vec![
            LoraSlot::new("Qwen2.1_Anything2RealCharacters.safetensors", 0.8),
            LoraSlot::new(QWEN21_TURBO_8STEP_LORA, 1.0), // leaked turbo must be filtered from Power Lora Loader
        ];
        for steps in [4u32, 8, 12] {
            let wf = build_inpaint_workflow_with_models(
                &InpaintParams {
                    common: CommonGenParams {
                        prompt: "transform the image to realistic photograph".to_string(),
                        negative_prompt: Some("cel shading, flat colors".to_string()),
                        width: 1024,
                        height: 1024,
                        steps,
                        cfg: 1.0,
                        sampler: "euler".to_string(),
                        scheduler: "simple".to_string(),
                        seed: 123,
                        hires_fix: false,
                        tiled_vae: false,
                        hires_max_long_side: None,
                        selected_loras: loras.clone(),
                        model_filename: QWEN21_UNET.to_string(),
                        image_engine: Some("qwen_21".to_string()),
                        nag_strength: None,
                        transparent_bg: false,
                    },
                    original_image: "src.png".to_string(),
                    mask_image: None,
                    denoise: 1.0,
                    reference_images: vec![],
                    outpaint_pad: None,
                    comic_panels: vec![],
                    decensor_crop: None,
                    edit_preset: Some("art2real".to_string()),
                    ideogram_snapback: None,
                    ideogram_snapback_reference: None,
                    ideogram_outpaint_mode: false,
                    ideogram_outpaint_lora_rel: None,
                    ideogram_mask_as_rgb: false,
                    ideogram_box_feather: None,
                },
                QWEN21_UNET,
                QWEN21_CLIP_INT8,
                QWEN21_VAE,
            );
            assert_eq!(wf["19"]["inputs"]["lora_name"], QWEN21_TURBO_8STEP_LORA);
            assert_eq!(wf["18"]["inputs"]["lora_1"]["lora"], "Qwen2.1_Anything2RealCharacters.safetensors");
            assert_eq!(wf["18"]["inputs"]["lora_1"]["strength"], 0.8);
            assert!(wf["18"]["inputs"].get("lora_2").is_none(), "Turbo LoRA must not duplicate inside Power Lora Loader");
            assert_eq!(wf["11"]["inputs"]["cfg"], 1.0);
            assert_eq!(wf["11"]["inputs"]["model"], json!(["21", 0]));
            assert_eq!(wf["4"]["inputs"]["negative_prompt"], "");
        }

        let wf24 = build_inpaint_workflow_with_models(
            &InpaintParams {
                common: CommonGenParams {
                    prompt: "transform the image to realistic photograph".to_string(),
                    negative_prompt: Some("cel shading, flat colors".to_string()),
                    width: 1024,
                    height: 1024,
                    steps: 24,
                    cfg: 1.0,
                    sampler: "euler".to_string(),
                    scheduler: "simple".to_string(),
                    seed: 123,
                    hires_fix: false,
                    tiled_vae: false,
                    hires_max_long_side: None,
                    selected_loras: loras,
                    model_filename: QWEN21_UNET.to_string(),
                    image_engine: Some("qwen_21".to_string()),
                    nag_strength: None,
                    transparent_bg: false,
                },
                original_image: "src.png".to_string(),
                mask_image: None,
                denoise: 1.0,
                reference_images: vec![],
                outpaint_pad: None,
                comic_panels: vec![],
                decensor_crop: None,
                edit_preset: Some("art2real".to_string()),
                ideogram_snapback: None,
                ideogram_snapback_reference: None,
                ideogram_outpaint_mode: false,
                ideogram_outpaint_lora_rel: None,
                ideogram_mask_as_rgb: false,
                ideogram_box_feather: None,
            },
            QWEN21_UNET,
            QWEN21_CLIP_INT8,
            QWEN21_VAE,
        );
        assert!(wf24.get("19").is_none(), "Turbo LoRA node 19 MUST be absent at steps == 24");
        assert_eq!(wf24["18"]["inputs"]["lora_1"]["lora"], "Qwen2.1_Anything2RealCharacters.safetensors");
        assert_eq!(wf24["18"]["inputs"]["lora_1"]["strength"], 0.8);
        assert!(wf24["18"]["inputs"].get("lora_2").is_none(), "Leaked Turbo LoRA must be stripped from Power Lora Loader at 24 steps");
        let wf24_str = wf24.to_string();
        assert!(!wf24_str.contains(QWEN21_TURBO_8STEP_LORA), "Turbo LoRA must not appear anywhere in 24-step graph");
        assert_eq!(wf24["11"]["inputs"]["steps"], 24);
        assert_eq!(wf24["11"]["inputs"]["cfg"], 1.0);
        assert_eq!(wf24["4"]["inputs"]["negative_prompt"], "");
        assert_eq!(wf24["21"]["class_type"], "ModelSamplingFlux");
        assert_eq!(wf24["11"]["inputs"]["model"], json!(["21", 0]));
    }

    #[test]
    fn test_qwen21_ref2img_10_refs_align32_and_lora_isolation() {
        let refs: Vec<String> = (1..=12).map(|i| format!("ref_{i}.png")).collect();
        let r2i = build_ref2img_workflow_with_models(
            &Ref2ImgParams {
                common: CommonGenParams {
                    prompt: "Combine <image1> through <image10> in a studio scene".to_string(),
                    negative_prompt: None,
                    width: 1080, // -> 1056
                    height: 1350, // -> 1344
                    steps: 8,
                    cfg: 1.0,
                    sampler: "euler".to_string(),
                    scheduler: "simple".to_string(),
                    seed: 999,
                    hires_fix: false,
                    tiled_vae: false,
                    hires_max_long_side: None,
                    selected_loras: vec![],
                    model_filename: QWEN21_UNET.to_string(),
                    image_engine: Some("qwen_21".to_string()),
                    nag_strength: None,
                    transparent_bg: false,
                },
                reference_images: refs,
                denoise: 0.7,
            },
            QWEN21_UNET,
            QWEN21_CLIP_W4A8,
            QWEN21_VAE,
        );

        assert_eq!(r2i["20"]["class_type"], "QwenImage21Cache");
        assert_eq!(r2i["4"]["class_type"], "TextEncodeQwenImage21");
        for i in 1..=10 {
            let key = format!("images.image_{i}");
            let load_id = format!("{}", 100 + i);
            assert_eq!(r2i["4"]["inputs"][&key], json!([load_id, 0]));
        }
        assert!(r2i["4"]["inputs"].get("images.image_11").is_none(), "Must cap at 10 references");
        assert_eq!(r2i["36"]["inputs"]["width"], 1056);
        assert_eq!(r2i["36"]["inputs"]["height"], 1344);

        // 3-way LoRA isolation checks
        assert!(is_klein9b_excluded_lora("qwen21_natural_skin_detail_v1.safetensors"));
        assert!(is_moss_excluded_lora("qwen21_natural_skin_detail_v1.safetensors"));
        assert!(is_qwen21_excluded_lora("klein_snofs_v1_4.safetensors"));
        assert!(is_qwen21_excluded_lora("moss_image_edit_lora_rank_64_bf16.safetensors"));
        assert!(is_qwen21_excluded_lora(QWEN21_TURBO_8STEP_LORA));
        assert!(!is_qwen21_excluded_lora("qwen21_natural_skin_detail_v1.safetensors"));
        assert!(!is_qwen21_excluded_lora("cndamiph_Candid_Amateur_iPhone_Qwen21_v1.safetensors"));
        assert!(is_qwen21_excluded_lora("cndamiph_Candid_Amateur_iPhone_MOSS_v1.safetensors"));
    }

    #[test]
    fn test_qwen21_inpaint_with_mask_compositing() {
        let edit = build_inpaint_workflow_with_models(
            &InpaintParams {
                common: CommonGenParams {
                    prompt: "Change only the dress to red silk".to_string(),
                    negative_prompt: None,
                    width: 1024,
                    height: 1024,
                    steps: 8,
                    cfg: 1.0,
                    sampler: "euler".to_string(),
                    scheduler: "simple".to_string(),
                    seed: 321,
                    hires_fix: false,
                    tiled_vae: false,
                    hires_max_long_side: None,
                    selected_loras: vec![],
                    model_filename: QWEN21_UNET.to_string(),
                    image_engine: Some("qwen_21".to_string()),
                    nag_strength: None,
                    transparent_bg: false,
                },
                original_image: "base.png".to_string(),
                mask_image: Some("mask.png".to_string()),
                denoise: 0.75,
                reference_images: vec![],
                outpaint_pad: None,
            edit_preset: None,
            comic_panels: vec![],
            decensor_crop: None,
            ideogram_snapback: None,
            ideogram_outpaint_mode: false,
            ideogram_outpaint_lora_rel: None,
            ideogram_snapback_reference: None,
            ideogram_mask_as_rgb: false,
            ideogram_box_feather: None,
            },
            QWEN21_UNET,
            QWEN21_CLIP_INT8,
            QWEN21_VAE,
        );

        assert_eq!(edit["20"]["class_type"], "QwenImage21Cache");
        assert_eq!(edit["4"]["class_type"], "TextEncodeQwenImage21");
        assert_eq!(edit["4"]["inputs"]["images.image_1"], json!(["52", 0]));
        assert_eq!(edit["60"]["class_type"], "LoadImageMask");
        assert_eq!(edit["60"]["inputs"]["channel"], "red");
        assert_eq!(edit["61"]["class_type"], "ImageBlur");
        assert_eq!(edit["62"]["class_type"], "ImageCompositeMasked");
        assert_eq!(edit["13"]["inputs"]["images"], json!(["62", 0]));

        // With clean snapback reference (red contour on node 50, clean original on node 67 -> 68)
        let edit_hl = build_inpaint_workflow_with_models(
            &InpaintParams {
                common: CommonGenParams {
                    prompt: "Replace sphere with cube. Edit ONLY inside the red-outlined area.".to_string(),
                    negative_prompt: None,
                    width: 1024,
                    height: 1024,
                    steps: 8,
                    cfg: 1.0,
                    sampler: "euler".to_string(),
                    scheduler: "simple".to_string(),
                    seed: 322,
                    hires_fix: false,
                    tiled_vae: false,
                    hires_max_long_side: None,
                    selected_loras: vec![],
                    model_filename: QWEN21_UNET.to_string(),
                    image_engine: Some("qwen_21".to_string()),
                    nag_strength: None,
                    transparent_bg: false,
                },
                original_image: "marked.png".to_string(),
                mask_image: Some("mask.png".to_string()),
                denoise: 1.0,
                reference_images: vec![],
                outpaint_pad: None,
                edit_preset: None,
                comic_panels: vec![],
            decensor_crop: None,
                ideogram_snapback: None,
                ideogram_outpaint_mode: false,
                ideogram_outpaint_lora_rel: None,
                ideogram_snapback_reference: Some("clean_base.png".to_string()),
                ideogram_mask_as_rgb: false,
                ideogram_box_feather: None,
            },
            QWEN21_UNET,
            QWEN21_CLIP_INT8,
            QWEN21_VAE,
        );
        assert_eq!(edit_hl["50"]["inputs"]["image"], "marked.png");
        assert_eq!(edit_hl["67"]["class_type"], "LoadImage");
        assert_eq!(edit_hl["67"]["inputs"]["image"], "clean_base.png");
        assert_eq!(edit_hl["68"]["class_type"], "ImageScale");
        assert_eq!(edit_hl["69"]["class_type"], "GrowMask");
        assert_eq!(edit_hl["69"]["inputs"]["expand"], 10);
        assert_eq!(edit_hl["61"]["inputs"]["image"], json!(["69", 0]));
        assert_eq!(edit_hl["62"]["inputs"]["destination"], json!(["68", 0]));
    }

    #[test]
    fn test_build_standalone_upscale_workflow_nomos_and_seedvr2() {
        // 1. Nomos 2x -> 4x model + 0.5 Lanczos downscale
        let (wf_n2, w2, h2) = build_standalone_upscale_workflow(
            "src.png",
            "nomos",
            2,
            DEFAULT_UPSCALE_MODEL,
            None,
            1344,
            768,
            Some(5376),
            42,
        );
        assert_eq!((w2, h2), (2688, 1536));
        assert_eq!(wf_n2["34"]["class_type"], "UpscaleModelLoader");
        assert_eq!(wf_n2["35"]["class_type"], "ImageUpscaleWithModel");
        assert_eq!(wf_n2["36"]["class_type"], "ImageScaleBy");
        assert_eq!(wf_n2["36"]["inputs"]["scale_by"], 0.5);
        assert_eq!(wf_n2["13"]["inputs"]["images"], json!(["36", 0]));

        // 2. Nomos 4x within cap -> direct save without extra resize node
        let (wf_n4, w4, h4) = build_standalone_upscale_workflow(
            "src.png",
            "nomos",
            4,
            DEFAULT_UPSCALE_MODEL,
            None,
            1344,
            768,
            Some(5376),
            42,
        );
        assert_eq!((w4, h4), (5376, 3072));
        assert!(wf_n4.get("36").is_none());
        assert_eq!(wf_n4["13"]["inputs"]["images"], json!(["35", 0]));

        // 3. SeedVR2 4x respects 4096 cap
        let (wf_sv, wsv, hsv) = build_standalone_upscale_workflow(
            "src.png",
            "seedvr2",
            4,
            DEFAULT_UPSCALE_MODEL,
            Some("seedvr2_7b_sharp_fp8_e4m3fn.safetensors"),
            1344,
            768,
            Some(4096),
            99,
        );
        assert_eq!(wsv, 4096);
        assert!(hsv > 2300 && hsv < 2400);
        assert_eq!(wf_sv["73"]["inputs"]["unet_name"], "seedvr2_7b_sharp_fp8_e4m3fn.safetensors");
        assert_eq!(wf_sv["76"]["class_type"], "KSampler");
        assert_eq!(wf_sv["13"]["inputs"]["images"], json!(["77", 0]));
    }

    #[test]
    fn test_edit_multi_ref_qwen21_flux_and_moss() {
        // 1. Qwen 2.1: base "52" as image_1, extra refs 151..=159 as image_2..=image_10 (capped at 9 extra)
        let extra_qwen_refs: Vec<String> = (1..=11).map(|i| format!("extra_{i}.png")).collect();
        let qwen = build_inpaint_workflow_with_models(
            &InpaintParams {
                common: CommonGenParams {
                    prompt: "Put the necklace from image 2 on the woman in image 1".to_string(),
                    negative_prompt: None,
                    width: 1024,
                    height: 1024,
                    steps: 8,
                    cfg: 1.0,
                    sampler: "euler".to_string(),
                    scheduler: "simple".to_string(),
                    seed: 101,
                    hires_fix: false,
                    tiled_vae: false,
                    hires_max_long_side: None,
                    selected_loras: vec![],
                    model_filename: QWEN21_UNET.to_string(),
                    image_engine: Some("qwen_21".to_string()),
                    nag_strength: None,
                    transparent_bg: false,
                },
                original_image: "base.png".to_string(),
                mask_image: None,
                denoise: 0.75,
                reference_images: extra_qwen_refs,
                outpaint_pad: None,
            edit_preset: None,
            comic_panels: vec![],
            decensor_crop: None,
            ideogram_snapback: None,
            ideogram_outpaint_mode: false,
            ideogram_outpaint_lora_rel: None,
            ideogram_snapback_reference: None,
            ideogram_mask_as_rgb: false,
            ideogram_box_feather: None,
            },
            QWEN21_UNET,
            QWEN21_CLIP_INT8,
            QWEN21_VAE,
        );
        assert_eq!(qwen["4"]["inputs"]["images.image_1"], json!(["52", 0]));
        for i in 0..9 {
            let load_id = format!("{}", 151 + i);
            assert_eq!(qwen[&load_id]["class_type"], "LoadImage");
            assert_eq!(
                qwen["4"]["inputs"][format!("images.image_{}", i + 2)],
                json!([load_id, 0])
            );
        }
        assert!(qwen.get("160").is_none(), "Qwen 2.1 Edit must cap extra refs at 9");
        assert!(qwen["4"]["inputs"].get("images.image_11").is_none());

        // 2a. FLUX Klein 9B without NAG: extra refs (up to 3) chain ReferenceLatent on BOTH positive and negative
        let flux_no_nag = build_inpaint_workflow_with_models(
            &InpaintParams {
                common: CommonGenParams {
                    prompt: "Add leather jacket from image 2".to_string(),
                    negative_prompt: None,
                    width: 1024,
                    height: 1024,
                    steps: 4,
                    cfg: 1.0,
                    sampler: "euler".to_string(),
                    scheduler: "simple".to_string(),
                    seed: 202,
                    hires_fix: false,
                    tiled_vae: false,
                    hires_max_long_side: None,
                    selected_loras: vec![],
                    model_filename: FLUX2_KLEIN_UNET.to_string(),
                    image_engine: Some("flux2_klein_9b".to_string()),
                    nag_strength: None,
                    transparent_bg: false,
                },
                original_image: "base.png".to_string(),
                mask_image: None,
                denoise: 0.75,
                reference_images: vec![
                    "obj1.png".to_string(),
                    "obj2.png".to_string(),
                    "obj3.png".to_string(),
                    "obj4_ignored.png".to_string(),
                ],
                outpaint_pad: None,
            edit_preset: None,
            comic_panels: vec![],
            decensor_crop: None,
            ideogram_snapback: None,
            ideogram_outpaint_mode: false,
            ideogram_outpaint_lora_rel: None,
            ideogram_snapback_reference: None,
            ideogram_mask_as_rgb: false,
            ideogram_box_feather: None,
            },
            FLUX2_KLEIN_UNET,
            FLUX2_KLEIN_CLIP,
            FLUX2_KLEIN_VAE,
        );
        assert_eq!(flux_no_nag["151"]["inputs"]["image"], "obj1.png");
        assert_eq!(flux_no_nag["153"]["inputs"]["image"], "obj3.png");
        assert!(flux_no_nag.get("154").is_none(), "FLUX Edit must cap extra refs at 3");
        assert_eq!(flux_no_nag["181"]["class_type"], "ReferenceLatent");
        assert_eq!(flux_no_nag["183"]["class_type"], "ReferenceLatent");
        assert_eq!(flux_no_nag["17"]["inputs"]["positive"], json!(["183", 0]));
        assert_eq!(flux_no_nag["17"]["inputs"]["negative"], json!(["193", 0]));

        // 2b. FLUX Klein 9B WITH NAG: extra refs chain ReferenceLatent ONLY on positive, never negative
        let flux_with_nag = build_inpaint_workflow_with_models(
            &InpaintParams {
                common: CommonGenParams {
                    prompt: "Add leather jacket from image 2".to_string(),
                    negative_prompt: Some("extra fingers, deformed hands".to_string()),
                    width: 1024,
                    height: 1024,
                    steps: 4,
                    cfg: 1.0,
                    sampler: "euler".to_string(),
                    scheduler: "simple".to_string(),
                    seed: 203,
                    hires_fix: false,
                    tiled_vae: false,
                    hires_max_long_side: None,
                    selected_loras: vec![],
                    model_filename: FLUX2_KLEIN_UNET.to_string(),
                    image_engine: Some("flux2_klein_9b".to_string()),
                    nag_strength: None,
                    transparent_bg: false,
                },
                original_image: "base.png".to_string(),
                mask_image: None,
                denoise: 0.75,
                reference_images: vec!["obj1.png".to_string(), "obj2.png".to_string()],
                outpaint_pad: None,
            edit_preset: None,
            comic_panels: vec![],
            decensor_crop: None,
            ideogram_snapback: None,
            ideogram_outpaint_mode: false,
            ideogram_outpaint_lora_rel: None,
            ideogram_snapback_reference: None,
            ideogram_mask_as_rgb: false,
            ideogram_box_feather: None,
            },
            FLUX2_KLEIN_UNET,
            FLUX2_KLEIN_CLIP,
            FLUX2_KLEIN_VAE,
        );
        assert_eq!(flux_with_nag["41"]["class_type"], "NAGuidance");
        assert_eq!(flux_with_nag["17"]["inputs"]["positive"], json!(["182", 0]));
        assert_eq!(flux_with_nag["17"]["inputs"]["negative"], json!(["5", 0]));
        assert!(flux_with_nag.get("54").is_none());
        assert!(flux_with_nag.get("191").is_none());

        // 3. MOSS PM: base "52" as image_0, extra refs (up to 3) as image_1..=image_3 on both pos & neg
        let moss = build_inpaint_workflow_with_models(
            &InpaintParams {
                common: CommonGenParams {
                    prompt: "Wear the dress from image 2".to_string(),
                    negative_prompt: None,
                    width: 1024,
                    height: 1024,
                    steps: 28,
                    cfg: 4.0,
                    sampler: "euler".to_string(),
                    scheduler: "normal".to_string(),
                    seed: 303,
                    hires_fix: false,
                    tiled_vae: false,
                    hires_max_long_side: None,
                    selected_loras: vec![],
                    model_filename: MOSS_PORNMASTER_UNET.to_string(),
                    image_engine: Some("moss_mix".to_string()),
                    nag_strength: None,
                    transparent_bg: false,
                },
                original_image: "base.png".to_string(),
                mask_image: None,
                denoise: 0.75,
                reference_images: vec![
                    "dress.png".to_string(),
                    "hat.png".to_string(),
                    "shoes.png".to_string(),
                    "extra4.png".to_string(),
                ],
                outpaint_pad: None,
            edit_preset: None,
            comic_panels: vec![],
            decensor_crop: None,
            ideogram_snapback: None,
            ideogram_outpaint_mode: false,
            ideogram_outpaint_lora_rel: None,
            ideogram_snapback_reference: None,
            ideogram_mask_as_rgb: false,
            ideogram_box_feather: None,
            },
            MOSS_PORNMASTER_UNET,
            MOSS_CLIP_UNCENSORED,
            FLUX2_KLEIN_VAE,
        );
        assert_eq!(moss["4"]["inputs"]["images.image_0"], json!(["52", 0]));
        assert_eq!(moss["4"]["inputs"]["images.image_1"], json!(["151", 0]));
        assert_eq!(moss["4"]["inputs"]["images.image_2"], json!(["152", 0]));
        assert_eq!(moss["4"]["inputs"]["images.image_3"], json!(["153", 0]));
        assert!(moss["4"]["inputs"].get("images.image_4").is_none());
        assert_eq!(moss["5"]["inputs"]["images.image_0"], json!(["52", 0]));
        assert_eq!(moss["5"]["inputs"]["images.image_3"], json!(["153", 0]));
    }

    #[test]
    fn test_edit_outpaint_pad_wiring() {
        let pad = OutpaintPad {
            left: 128,
            top: 0,
            right: 128,
            bottom: 64,
            feather: 48,
        };

        // Check dimension helper respects 1536 cap and alignment
        let (tw, th, scaled_pad) = compute_outpaint_target_dimensions(1920, 1080, &pad, 64);
        assert!(tw <= 1536 && th <= 1536);
        assert_eq!(tw % 64, 0);
        assert_eq!(th % 64, 0);
        assert!(scaled_pad.has_padding());

        // 1. FLUX Klein 9B outpaint
        let flux = build_inpaint_workflow_with_models(
            &InpaintParams {
                common: CommonGenParams {
                    prompt: "Expand the studio background seamlessly".to_string(),
                    negative_prompt: None,
                    width: 1280,
                    height: 1088,
                    steps: 4,
                    cfg: 1.0,
                    sampler: "euler".to_string(),
                    scheduler: "simple".to_string(),
                    seed: 401,
                    hires_fix: false,
                    tiled_vae: false,
                    hires_max_long_side: None,
                    selected_loras: vec![],
                    model_filename: FLUX2_KLEIN_UNET.to_string(),
                    image_engine: Some("flux2_klein_9b".to_string()),
                    nag_strength: None,
                    transparent_bg: false,
                },
                original_image: "src.png".to_string(),
                mask_image: None,
                denoise: 1.0,
                reference_images: vec![],
                outpaint_pad: Some(pad.clone()),
                edit_preset: None,
            comic_panels: vec![],
            decensor_crop: None,
            ideogram_snapback: None,
            ideogram_outpaint_mode: false,
            ideogram_outpaint_lora_rel: None,
            ideogram_snapback_reference: None,
            ideogram_mask_as_rgb: false,
            ideogram_box_feather: None,
            },
            FLUX2_KLEIN_UNET,
            FLUX2_KLEIN_CLIP,
            FLUX2_KLEIN_VAE,
        );
        assert_eq!(flux["55"]["class_type"], "ImagePadForOutpaint");
        assert_eq!(flux["55"]["inputs"]["image"], json!(["52", 0]));
        assert_eq!(flux["55"]["inputs"]["left"], 128);
        assert_eq!(flux["55"]["inputs"]["right"], 128);
        assert_eq!(flux["55"]["inputs"]["bottom"], 64);
        assert_eq!(flux["55"]["inputs"]["feathering"], 48);
        assert_eq!(flux["52"]["inputs"]["width"], 1024);
        assert_eq!(flux["52"]["inputs"]["height"], 1024);
        assert_eq!(flux["51"]["inputs"]["pixels"], json!(["55", 0]));
        assert_eq!(flux["66"]["class_type"], "ImageCompositeMasked");
        assert_eq!(flux["66"]["inputs"]["destination"], json!(["55", 0]));
        assert_eq!(flux["66"]["inputs"]["source"], json!(["12", 0]));
        assert_eq!(flux["66"]["inputs"]["mask"], json!(["55", 1]));
        assert!(flux["4"]["inputs"]["text"]
            .as_str()
            .unwrap_or("")
            .contains("replace the solid gray"));
        assert!(flux.get("62").is_none());
        assert_eq!(flux["13"]["inputs"]["images"], json!(["66", 0]));

        // 2. MOSS PM outpaint
        let moss = build_inpaint_workflow_with_models(
            &InpaintParams {
                common: CommonGenParams {
                    prompt: "Extend outdoor park scenery".to_string(),
                    negative_prompt: None,
                    width: 1280,
                    height: 1088,
                    steps: 28,
                    cfg: 4.0,
                    sampler: "euler".to_string(),
                    scheduler: "normal".to_string(),
                    seed: 402,
                    hires_fix: false,
                    tiled_vae: false,
                    hires_max_long_side: None,
                    selected_loras: vec![],
                    model_filename: MOSS_PORNMASTER_UNET.to_string(),
                    image_engine: Some("moss_mix".to_string()),
                    nag_strength: None,
                    transparent_bg: false,
                },
                original_image: "src.png".to_string(),
                mask_image: None,
                denoise: 1.0,
                reference_images: vec![],
                outpaint_pad: Some(pad.clone()),
                edit_preset: None,
            comic_panels: vec![],
            decensor_crop: None,
            ideogram_snapback: None,
            ideogram_outpaint_mode: false,
            ideogram_outpaint_lora_rel: None,
            ideogram_snapback_reference: None,
            ideogram_mask_as_rgb: false,
            ideogram_box_feather: None,
            },
            MOSS_PORNMASTER_UNET,
            MOSS_CLIP_UNCENSORED,
            FLUX2_KLEIN_VAE,
        );
        assert_eq!(moss["55"]["class_type"], "ImagePadForOutpaint");
        assert_eq!(moss["4"]["inputs"]["images.image_0"], json!(["55", 0]));
        assert_eq!(moss["5"]["inputs"]["images.image_0"], json!(["55", 0]));
        assert_eq!(moss["66"]["class_type"], "ImageCompositeMasked");
        assert_eq!(moss["66"]["inputs"]["destination"], json!(["55", 0]));
        assert_eq!(moss["66"]["inputs"]["source"], json!(["12", 0]));
        assert_eq!(moss["66"]["inputs"]["mask"], json!(["55", 1]));
        assert!(moss["4"]["inputs"]["prompt"]
            .as_str()
            .unwrap_or("")
            .contains("replace the solid gray"));
        assert!(moss.get("62").is_none());
        assert_eq!(moss["13"]["inputs"]["images"], json!(["66", 0]));

        // 3. Qwen 2.1 outpaint
        let qwen = build_inpaint_workflow_with_models(
            &InpaintParams {
                common: CommonGenParams {
                    prompt: "Continue the room interior naturally".to_string(),
                    negative_prompt: None,
                    width: 1280,
                    height: 1088,
                    steps: 8,
                    cfg: 1.0,
                    sampler: "euler".to_string(),
                    scheduler: "simple".to_string(),
                    seed: 403,
                    hires_fix: false,
                    tiled_vae: false,
                    hires_max_long_side: None,
                    selected_loras: vec![],
                    model_filename: QWEN21_UNET.to_string(),
                    image_engine: Some("qwen_21".to_string()),
                    nag_strength: None,
                    transparent_bg: false,
                },
                original_image: "src.png".to_string(),
                mask_image: None,
                denoise: 1.0,
                reference_images: vec![],
                outpaint_pad: Some(pad),
                edit_preset: None,
            comic_panels: vec![],
            decensor_crop: None,
            ideogram_snapback: None,
            ideogram_outpaint_mode: false,
            ideogram_outpaint_lora_rel: None,
            ideogram_snapback_reference: None,
            ideogram_mask_as_rgb: false,
            ideogram_box_feather: None,
            },
            QWEN21_UNET,
            QWEN21_CLIP_INT8,
            QWEN21_VAE,
        );
        assert_eq!(qwen["55"]["class_type"], "ImagePadForOutpaint");
        assert_eq!(qwen["4"]["inputs"]["images.image_1"], json!(["55", 0]));
        assert_eq!(qwen["66"]["class_type"], "ImageCompositeMasked");
        assert_eq!(qwen["66"]["inputs"]["destination"], json!(["55", 0]));
        assert_eq!(qwen["66"]["inputs"]["source"], json!(["12", 0]));
        assert_eq!(qwen["66"]["inputs"]["mask"], json!(["55", 1]));
        assert!(qwen["4"]["inputs"]["prompt"]
            .as_str()
            .unwrap_or("")
            .contains("replace the solid gray"));
        assert!(qwen.get("62").is_none());
        assert_eq!(qwen["13"]["inputs"]["images"], json!(["66", 0]));
    }

    #[test]
    fn test_partial_denoise_and_multipanel_comic_workflows() {
        let mut common = CommonGenParams::default();
        common.width = 896;
        common.height = 1280;
        common.steps = 8;
        common.cfg = 1.0;

        // 1. Single full-frame Qwen 2.1 Edit uses EmptyLatentImage("36") + denoise=1.0
        //    so 2D art can fully transition to photorealism without freezing 2D contours.
        let qwen_single = build_inpaint_workflow_with_models(
            &InpaintParams {
                common: CommonGenParams {
                    image_engine: Some("qwen_21".to_string()),
                    ..common.clone()
                },
                original_image: "art.png".to_string(),
                mask_image: None,
                denoise: 0.75,
                reference_images: vec![],
                outpaint_pad: None,
                edit_preset: None,
                comic_panels: vec![],
            decensor_crop: None,
                ideogram_snapback: None,
            ideogram_outpaint_mode: false,
            ideogram_outpaint_lora_rel: None,
            ideogram_snapback_reference: None,
            ideogram_mask_as_rgb: false,
            ideogram_box_feather: None,
            },
            QWEN21_UNET,
            QWEN21_CLIP_INT8,
            QWEN21_VAE,
        );
        assert_eq!(qwen_single["36"]["class_type"], "EmptyLatentImage");
        assert_eq!(qwen_single["11"]["inputs"]["latent_image"], json!(["36", 0]));
        assert_eq!(qwen_single["11"]["inputs"]["denoise"], json!(1.0));

        // 2. Single full-frame FLUX Klein 9B Edit uses EmptyFlux2LatentImage("36") + full Flux2Scheduler
        let klein_single = build_inpaint_workflow_with_models(
            &InpaintParams {
                common: CommonGenParams {
                    steps: 6,
                    ..common.clone()
                },
                original_image: "art.png".to_string(),
                mask_image: None,
                denoise: 0.80,
                reference_images: vec![],
                outpaint_pad: None,
                edit_preset: None,
                comic_panels: vec![],
            decensor_crop: None,
                ideogram_snapback: None,
            ideogram_outpaint_mode: false,
            ideogram_outpaint_lora_rel: None,
            ideogram_snapback_reference: None,
            ideogram_mask_as_rgb: false,
            ideogram_box_feather: None,
            },
            FLUX2_KLEIN_UNET,
            FLUX2_KLEIN_CLIP,
            FLUX2_KLEIN_VAE,
        );
        assert_eq!(klein_single["36"]["class_type"], "EmptyFlux2LatentImage");
        assert_eq!(klein_single["11"]["inputs"]["sigmas"], json!(["14", 0]));
        assert_eq!(klein_single["11"]["inputs"]["latent_image"], json!(["36", 0]));

        // 3. Multi-panel comic mode (2 panels) builds per-panel ImageCrop + ImageCompositeMasked chain
        let panels = vec![
            crate::comic_bubbles::ComicPanelRect { x: 20, y: 20, width: 400, height: 500 },
            crate::comic_bubbles::ComicPanelRect { x: 440, y: 20, width: 400, height: 500 },
        ];
        let qwen_comic = build_inpaint_workflow_with_models(
            &InpaintParams {
                common: CommonGenParams {
                    image_engine: Some("qwen_21".to_string()),
                    ..common.clone()
                },
                original_image: "comic.png".to_string(),
                mask_image: None,
                denoise: 0.75,
                reference_images: vec![],
                outpaint_pad: None,
                edit_preset: None,
                comic_panels: panels.clone(),
                decensor_crop: None,
                ideogram_snapback: None,
            ideogram_outpaint_mode: false,
            ideogram_outpaint_lora_rel: None,
            ideogram_snapback_reference: None,
            ideogram_mask_as_rgb: false,
            ideogram_box_feather: None,
            },
            QWEN21_UNET,
            QWEN21_CLIP_INT8,
            QWEN21_VAE,
        );
        assert_eq!(qwen_comic["701"]["class_type"], "ImageCrop");
        assert_eq!(qwen_comic["721"]["class_type"], "ImageCrop");
        assert_eq!(qwen_comic["709"]["class_type"], "ImageCompositeMasked");
        assert_eq!(qwen_comic["729"]["class_type"], "ImageCompositeMasked");
        assert_eq!(qwen_comic["13"]["inputs"]["images"], json!(["729", 0]));

        let klein_comic = build_inpaint_workflow_with_models(
            &InpaintParams {
                common: CommonGenParams {
                    steps: 6,
                    ..common
                },
                original_image: "comic.png".to_string(),
                mask_image: None,
                denoise: 0.80,
                reference_images: vec![],
                outpaint_pad: None,
                edit_preset: None,
                comic_panels: panels,
                decensor_crop: None,
                ideogram_snapback: None,
            ideogram_outpaint_mode: false,
            ideogram_outpaint_lora_rel: None,
            ideogram_snapback_reference: None,
            ideogram_mask_as_rgb: false,
            ideogram_box_feather: None,
            },
            FLUX2_KLEIN_UNET,
            FLUX2_KLEIN_CLIP,
            FLUX2_KLEIN_VAE,
        );
        assert_eq!(klein_comic["701"]["class_type"], "ImageCrop");
        assert_eq!(klein_comic["721"]["class_type"], "ImageCrop");
        assert_eq!(klein_comic["710"]["class_type"], "EmptyFlux2LatentImage");
        assert_eq!(klein_comic["730"]["class_type"], "EmptyFlux2LatentImage");
        assert_eq!(klein_comic["734"]["class_type"], "ImageCompositeMasked");
        assert_eq!(klein_comic["13"]["inputs"]["images"], json!(["734", 0]));
    }

    #[test]
    fn test_build_detail_refine_workflow_all_engines() {
        let base_params = DetailRefineParams {
            input_image: "crop_0.png".to_string(),
            prompt: "Close-up high-resolution natural portrait detail enhancement.".to_string(),
            negative_prompt: "blurry, plastic skin".to_string(),
            width: 1024,
            height: 1024,
            denoise: 0.34,
            seed: 42,
            tiled_vae: false,
            image_engine: Some("qwen_21".to_string()),
            selected_loras: vec![],
        };

        let qwen_face = build_detail_refine_workflow(
            &DetailRefineParams {
                denoise: 1.0,
                ..base_params.clone()
            },
            QWEN21_UNET,
            QWEN21_CLIP_INT8,
            QWEN21_VAE,
        );
        assert_eq!(qwen_face["36"]["class_type"], "EmptyLatentImage");
        assert_eq!(qwen_face["11"]["inputs"]["denoise"], json!(1.0));
        assert_eq!(qwen_face["13"]["class_type"], "PreviewImage");

        let qwen_ff = build_detail_refine_workflow(&base_params, QWEN21_UNET, QWEN21_CLIP_INT8, QWEN21_VAE);
        assert_eq!(qwen_ff["51"]["class_type"], "VAEEncode");
        assert_eq!(qwen_ff["11"]["inputs"]["denoise"], json!(0.34));
        assert_eq!(qwen_ff["13"]["class_type"], "PreviewImage");

        let klein = build_detail_refine_workflow(
            &DetailRefineParams {
                image_engine: Some("flux2_klein_9b".to_string()),
                denoise: 0.48,
                ..base_params.clone()
            },
            FLUX2_KLEIN_UNET,
            FLUX2_KLEIN_CLIP,
            FLUX2_KLEIN_VAE,
        );
        assert_eq!(klein["53"]["class_type"], "ReferenceLatent");
        assert_eq!(klein["14b"]["class_type"], "SplitSigmasDenoise");
        assert_eq!(klein["14b"]["inputs"]["denoise"], json!(0.48));
        assert_eq!(klein["11"]["inputs"]["sigmas"], json!(["14b", 1]));
        assert_eq!(klein["13"]["class_type"], "PreviewImage");

        let moss = build_detail_refine_workflow(
            &DetailRefineParams {
                image_engine: Some("moss_mix".to_string()),
                tiled_vae: true,
                ..base_params
            },
            MOSS_PORNMASTER_UNET,
            MOSS_CLIP_UNCENSORED,
            FLUX2_KLEIN_VAE,
        );
        assert_eq!(moss["51"]["class_type"], "VAEEncodeTiled");
        assert_eq!(moss["12"]["class_type"], "VAEDecodeTiled");
        assert_eq!(moss["11"]["inputs"]["denoise"], json!(0.34));
        assert_eq!(moss["13"]["class_type"], "PreviewImage");
    }

    #[test]
    fn test_filter_moss_loras_preserves_full_slider_range_minus_1_5_to_plus_1_5() {
        let slots = vec![
            LoraSlot {
                name: "moss_age_silder_rank2.safetensors".to_string(),
                weight: 1.5,
                on: true,
            },
            LoraSlot {
                name: "Moss-Afterlight-V1.safetensors".to_string(),
                weight: 1.5,
                on: true,
            },
        ];
        let res = filter_moss_loras(&slots);
        assert_eq!(res.len(), 2);
        assert!((res[0].weight - 1.5).abs() < 1e-4, "slider must allow +1.5");
        assert!(res[1].weight <= 1.2, "normal LoRA must be clamped <= 1.2");

        let neg = filter_moss_loras(&[LoraSlot {
            name: "moss_age_silder_rank2.safetensors".to_string(),
            weight: -1.5,
            on: true,
        }]);
        assert!((neg[0].weight - (-1.5)).abs() < 1e-4);
    }

    #[test]
    fn test_ideogram46_t2i_workflow_nodes_and_no_snapback() {
        let g = build_txt2img_workflow_with_models(
            &Txt2ImgParams {
                common: CommonGenParams {
                    prompt: "A poster with text \"HELLO\"".to_string(),
                    width: 1024,
                    height: 1024,
                    steps: 12,
                    cfg: 1.0,
                    seed: 42,
                    image_engine: Some("ideogram46".to_string()),
                    ..CommonGenParams::default()
                },
            },
            IDEOGRAM46_UNET,
            QWEN21_CLIP_INT8,
            FLUX2_KLEIN_VAE,
        );
        assert_eq!(g["7"]["class_type"], "UNETLoader");
        assert_eq!(g["7"]["inputs"]["unet_name"], IDEOGRAM46_UNET);
        assert_eq!(g["8"]["class_type"], "CLIPLoader");
        assert_eq!(g["8"]["inputs"]["type"], "ideogram4");
        assert_eq!(g["9"]["inputs"]["vae_name"], FLUX2_KLEIN_VAE);
        assert_eq!(g["14"]["class_type"], "Ideogram4Scheduler");
        assert_eq!(g["14"]["inputs"]["steps"], 12);
        assert_eq!(g["14"]["inputs"]["mu"], 1.25);
        assert_eq!(g["14"]["inputs"]["std"], 2.25);
        assert_eq!(g["14"]["inputs"]["alpha"], 0.25);
        assert_eq!(g["15"]["inputs"]["sampler_name"], "euler");
        assert_eq!(g["17"]["class_type"], "BasicGuider");
        assert!(!g.as_object().unwrap().values().any(|n| n["class_type"] == "Ideogram46Snapback"));
    }

    #[test]
    fn test_ideogram46_edit_workflow_snapback_on_and_off() {
        let mk = |sb: Option<bool>| {
            build_inpaint_workflow_with_models(
                &InpaintParams {
                    common: CommonGenParams {
                        prompt: "Change shirt color".to_string(),
                        width: 1000,
                        height: 1000,
                        steps: 12,
                        seed: 7,
                        image_engine: Some("ideogram46".to_string()),
                        ..CommonGenParams::default()
                    },
                    original_image: "src.png".to_string(),
                    mask_image: None,
                    denoise: 1.0,
                    reference_images: vec![],
                    outpaint_pad: None,
                    edit_preset: None,
                    comic_panels: vec![],
            decensor_crop: None,
                    ideogram_snapback: sb,
                    ideogram_outpaint_mode: false,
                    ideogram_outpaint_lora_rel: None,
                    ideogram_snapback_reference: None,
                    ideogram_mask_as_rgb: false,
                ideogram_box_feather: None,
                },
                IDEOGRAM46_UNET,
                QWEN21_CLIP_INT8,
                FLUX2_KLEIN_VAE,
            )
        };
        let on_g = mk(Some(true));
        assert_eq!(on_g["80"]["class_type"], "ReferenceLatent");
        assert_eq!(on_g["90"]["class_type"], "Ideogram46Snapback");
        assert_eq!(on_g["13"]["inputs"]["images"], json!(["90", 0]));
        assert_eq!(on_g["90"]["inputs"]["change_threshold"], 15.0);
        assert_eq!(on_g["90"]["inputs"]["shade_match"], true);

        let off_g = mk(Some(false));
        assert!(!off_g.as_object().unwrap().contains_key("90"));
        assert_eq!(off_g["13"]["inputs"]["images"], json!(["12", 0]));
    }

    #[test]
    fn test_ideogram46_ref2img_multiref_no_snapback_and_model_only_lora() {
        let g = build_ref2img_workflow_with_models(
            &Ref2ImgParams {
                common: CommonGenParams {
                    prompt: "Combine picture 1 and picture 2".to_string(),
                    width: 1024,
                    height: 1024,
                    steps: 12,
                    seed: 99,
                    image_engine: Some("ideogram46".to_string()),
                    selected_loras: vec![LoraSlot::new(
                        "ideogram46_loras\\my_style\\ideogram_style.safetensors",
                        0.75,
                    )],
                    ..CommonGenParams::default()
                },
                reference_images: vec!["p1.png".to_string(), "p2.png".to_string()],
                denoise: 1.0,
            },
            IDEOGRAM46_UNET,
            QWEN21_CLIP_INT8,
            FLUX2_KLEIN_VAE,
        );
        assert_eq!(g["21"]["class_type"], "LoraLoaderModelOnly");
        assert!(g["21"]["inputs"].get("clip").is_none());
        assert_eq!(g["17"]["inputs"]["model"], json!(["21", 0]));
        assert_eq!(g["80"]["class_type"], "ReferenceLatent");
        assert_eq!(g["81"]["class_type"], "ReferenceLatent");
        assert_eq!(g["110"]["class_type"], "ResizeImageMaskNode");
        assert_eq!(g["110"]["inputs"]["resize_type"], "scale total pixels");
        assert_eq!(g["120"]["class_type"], "ResizeImageMaskNode");
        assert_eq!(g["120"]["inputs"]["resize_type.multiple"], 32);
        assert_eq!(g["70"]["inputs"]["pixels"], json!(["120", 0]));
        assert!(!g.as_object().unwrap().values().any(|n| n["class_type"] == "Ideogram46Snapback"));
    }

    #[test]
    fn test_ideogram46_outpaint_canvas_mask_and_workflow() {
        use image::{DynamicImage, ImageFormat, Rgb, RgbImage};
        use std::io::Cursor;

        let img = RgbImage::from_pixel(400, 300, Rgb([20, 180, 90]));
        let mut src_bytes = Vec::new();
        DynamicImage::ImageRgb8(img)
            .write_to(&mut Cursor::new(&mut src_bytes), ImageFormat::Png)
            .unwrap();

        let cfg = IdeogramOutpaintConfig {
            pad_left: 100,
            pad_right: 100,
            pad_top: 50,
            pad_bottom: 50,
            rotate_deg: 0.0,
        };
        let (canvas_png, mask_png, out_w, out_h) =
            prepare_ideogram_outpaint_canvas_and_mask(&src_bytes, &cfg).unwrap();
        assert_eq!(out_w % 32, 0);
        assert_eq!(out_h % 32, 0);
        let mp = (out_w as f64 * out_h as f64) / 1_000_000.0;
        assert!(
            (1.0..=1.5).contains(&mp),
            "Outpaint MP must be clamped to 1.0..=1.5, got {mp:.2} ({out_w}x{out_h})"
        );

        let canvas = image::load_from_memory(&canvas_png).unwrap().to_rgb8();
        let mask = image::load_from_memory(&mask_png).unwrap().to_luma8();
        // Corner is gray padding (#808080) with mask=255 (keep generated)
        assert_eq!(canvas.get_pixel(2, 2).0, [128, 128, 128]);
        assert_eq!(mask.get_pixel(2, 2).0[0], 255);
        // Center is original green pixel with mask=0 (restore original)
        assert_eq!(mask.get_pixel(out_w / 2, out_h / 2).0[0], 0);
        assert!(canvas.get_pixel(out_w / 2, out_h / 2).0[1] > 140);

        let wf = build_ideogram46_inpaint_workflow(
            &InpaintParams {
                common: CommonGenParams {
                    prompt: "sunny garden".to_string(),
                    width: out_w,
                    height: out_h,
                    steps: 12,
                    seed: 42,
                    image_engine: Some("ideogram46".to_string()),
                    ..Default::default()
                },
                original_image: "padded.png".to_string(),
                mask_image: Some("mask.png".to_string()),
                denoise: 1.0,
                reference_images: vec![],
                outpaint_pad: None,
                edit_preset: None,
                comic_panels: vec![],
            decensor_crop: None,
                ideogram_snapback: Some(false), // forced ON in outpaint mode
                ideogram_outpaint_mode: true,
                ideogram_outpaint_lora_rel: Some(IDEOGRAM46_OUTPAINT_LORA_REL.to_string()),
                ideogram_snapback_reference: None,
                ideogram_mask_as_rgb: true,
                ideogram_box_feather: None,
            },
            IDEOGRAM46_UNET,
            QWEN21_CLIP_INT8,
            FLUX2_KLEIN_VAE,
        );

        assert_eq!(wf["21"]["class_type"], "LoraLoaderModelOnly");
        assert_eq!(wf["21"]["inputs"]["lora_name"], IDEOGRAM46_OUTPAINT_LORA_REL);
        assert_eq!(wf["21"]["inputs"]["strength_model"], 0.85);
        let prompt_text = wf["4"]["inputs"]["text"].as_str().unwrap();
        assert!(prompt_text.starts_with(IDEOGRAM46_OUTPAINT_PROMPT_PREFIX));
        assert!(prompt_text.contains("sunny garden"));
        assert_eq!(wf["52"]["class_type"], "LoadImage");
        assert_eq!(wf["53"]["class_type"], "ImageToMask");
        assert_eq!(wf["53"]["inputs"]["channel"], "red");
        assert_eq!(wf["90"]["class_type"], "Ideogram46Snapback");
        assert_eq!(wf["90"]["inputs"]["change_threshold"], 255.0);
        assert_eq!(wf["90"]["inputs"]["blur"], 0.0);
        assert_eq!(wf["90"]["inputs"]["feather"], 24.0);
        assert_eq!(wf["90"]["inputs"]["shade_match"], true);
        assert_eq!(wf["90"]["inputs"]["mask"], json!(["53", 0]));
    }

    #[test]
    fn test_ideogram46_edit_in_a_box_canvas_and_clean_snapback_ref() {
        use image::{DynamicImage, ImageFormat, Rgb, RgbImage};
        use std::io::Cursor;

        let img = RgbImage::from_pixel(512, 512, Rgb([40, 80, 160]));
        let mut src_bytes = Vec::new();
        DynamicImage::ImageRgb8(img)
            .write_to(&mut Cursor::new(&mut src_bytes), ImageFormat::Png)
            .unwrap();

        let boxes = vec![IdeogramNormalizedBox {
            x: 0.25,
            y: 0.25,
            w: 0.5,
            h: 0.5,
        }];
        let (marked_png, mask_png) = prepare_ideogram_edit_boxes(&src_bytes, &boxes).unwrap();
        let marked = image::load_from_memory(&marked_png).unwrap().to_rgb8();
        let mask = image::load_from_memory(&mask_png).unwrap().to_luma8();

        // Red border #FF2A2A drawn at box top edge (128, 128)
        assert_eq!(marked.get_pixel(256, 128).0, [255, 42, 42]);
        // Mask is 255 inside box and 0 far outside
        assert_eq!(mask.get_pixel(256, 256).0[0], 255);
        assert_eq!(mask.get_pixel(10, 10).0[0], 0);

        let wf = build_ideogram46_inpaint_workflow(
            &InpaintParams {
                common: CommonGenParams {
                    prompt: "replace with golden lantern".to_string(),
                    width: 512,
                    height: 512,
                    steps: 12,
                    seed: 7,
                    image_engine: Some("ideogram46".to_string()),
                    ..Default::default()
                },
                original_image: "marked_with_red_box.png".to_string(),
                mask_image: Some("box_mask.png".to_string()),
                denoise: 1.0,
                reference_images: vec![],
                outpaint_pad: None,
                edit_preset: None,
                comic_panels: vec![],
            decensor_crop: None,
                ideogram_snapback: Some(false), // forced ON in box edit mode
                ideogram_outpaint_mode: false,
                ideogram_outpaint_lora_rel: None,
                ideogram_snapback_reference: Some("clean_original.png".to_string()),
                ideogram_mask_as_rgb: true,
                ideogram_box_feather: None,
            },
            IDEOGRAM46_UNET,
            QWEN21_CLIP_INT8,
            FLUX2_KLEIN_VAE,
        );

        // ReferenceLatent encodes marked image ("50"), Snapback uses clean original ("54")
        assert_eq!(wf["50"]["inputs"]["image"], "marked_with_red_box.png");
        assert_eq!(wf["54"]["inputs"]["image"], "clean_original.png");
        assert_eq!(wf["90"]["inputs"]["reference"], json!(["54", 0]));
        assert_eq!(wf["90"]["inputs"]["mask"], json!(["53", 0]));
        assert_eq!(wf["90"]["inputs"]["change_threshold"], 255.0);
        assert_eq!(wf["90"]["inputs"]["blur"], 0.0);
        assert_eq!(wf["90"]["inputs"]["feather"], 20.0);
        assert_eq!(wf["90"]["inputs"]["shade_match"], true);
    }

    #[test]
    fn test_ideogram46_restore_4mp_preset_workflow_and_dims() {
        let (w16, h16) = compute_ideogram_restore_target_dimensions(800, 600, 16.0);
        assert_eq!(w16 % 32, 0);
        assert_eq!(h16 % 32, 0);
        let mp16 = (w16 as f64 * h16 as f64) / 1_000_000.0;
        assert!((3.5..=4.05).contains(&mp16), "expected ~4 MP on 16GB, got {mp16:.2} ({w16}x{h16})");

        let (w8, h8) = compute_ideogram_restore_target_dimensions(1920, 1080, 12.0);
        assert_eq!(w8 % 32, 0);
        assert_eq!(h8 % 32, 0);
        let mp8 = (w8 as f64 * h8 as f64) / 1_000_000.0;
        assert!((1.7..=2.05).contains(&mp8), "expected ~2 MP on 12GB, got {mp8:.2} ({w8}x{h8})");

        let wf = build_ideogram46_inpaint_workflow(
            &InpaintParams {
                common: CommonGenParams {
                    prompt: IDEOGRAM46_RESTORE_PROMPT.to_string(),
                    width: w16,
                    height: h16,
                    steps: 12,
                    seed: 99,
                    image_engine: Some("ideogram46".to_string()),
                    selected_loras: vec![LoraSlot {
                        on: true,
                        name: IDEOGRAM46_RESTORE_LORA.to_string(),
                        weight: 1.0,
                    }],
                    ..Default::default()
                },
                original_image: "blurry.png".to_string(),
                mask_image: None,
                denoise: 1.0,
                reference_images: vec![],
                outpaint_pad: None,
                edit_preset: Some("ideogram_restore_4mp".to_string()),
                comic_panels: vec![],
            decensor_crop: None,
                ideogram_snapback: Some(false),
                ideogram_outpaint_mode: false,
                ideogram_outpaint_lora_rel: None,
                ideogram_snapback_reference: None,
                ideogram_mask_as_rgb: false,
                ideogram_box_feather: None,
            },
            IDEOGRAM46_UNET,
            QWEN21_CLIP_INT8,
            FLUX2_KLEIN_VAE,
        );
        assert_eq!(wf["21"]["class_type"], "LoraLoaderModelOnly");
        assert_eq!(wf["21"]["inputs"]["lora_name"], IDEOGRAM46_RESTORE_LORA);
        assert!(wf["4"]["inputs"]["text"].as_str().unwrap().starts_with("RSTRX."));
        assert!(
            !wf.as_object()
                .unwrap()
                .values()
                .any(|n| n["class_type"] == "Ideogram46Snapback"),
            "Snapback must be OFF for Restore 4MP"
        );

        // 4K (~8.3 MP) auto-enables VAEDecodeTiled and preserves 3-step Turbo
        let wf_4k = build_ideogram46_txt2img_workflow(
            &Txt2ImgParams {
                common: CommonGenParams {
                    prompt: "vast mountain vista".to_string(),
                    width: 3840,
                    height: 2176,
                    steps: 3,
                    seed: 123,
                    tiled_vae: false,
                    image_engine: Some("ideogram46".to_string()),
                    ..Default::default()
                },
            },
            IDEOGRAM46_UNET,
            QWEN21_CLIP_INT8,
            FLUX2_KLEIN_VAE,
        );
        assert_eq!(wf_4k["12"]["class_type"], "VAEDecodeTiled");
        assert_eq!(wf_4k["14"]["inputs"]["steps"], 3);
    }

    #[test]
    fn test_ideogram46_edit_text_boxes_four_colors_and_extra_pad() {
        use image::{DynamicImage, ImageFormat, Rgb, RgbImage};
        use std::io::Cursor;

        let src = RgbImage::from_pixel(512, 512, Rgb([120, 120, 120]));
        let mut src_png = Vec::new();
        DynamicImage::ImageRgb8(src)
            .write_to(&mut Cursor::new(&mut src_png), ImageFormat::Png)
            .unwrap();

        let boxes = vec![
            IdeogramNormalizedBox { x: 0.1, y: 0.1, w: 0.3, h: 0.15 },
            IdeogramNormalizedBox { x: 0.55, y: 0.1, w: 0.3, h: 0.15 },
            IdeogramNormalizedBox { x: 0.1, y: 0.55, w: 0.3, h: 0.15 },
            IdeogramNormalizedBox { x: 0.55, y: 0.55, w: 0.3, h: 0.15 },
        ];

        let (marked_png, mask_std_png) =
            prepare_ideogram_edit_boxes_ex(&src_png, &boxes, true, false).unwrap();
        let (_, mask_glow_png) =
            prepare_ideogram_edit_boxes_ex(&src_png, &boxes, true, true).unwrap();

        let marked = image::load_from_memory(&marked_png).unwrap().to_rgb8();
        // Verify each box draws its own distinct outline color
        assert_eq!(*marked.get_pixel(51, 51), Rgb([255, 42, 42])); // red
        assert_eq!(*marked.get_pixel(282, 51), Rgb([0, 229, 255])); // cyan
        assert_eq!(*marked.get_pixel(51, 282), Rgb([0, 255, 102])); // green
        assert_eq!(*marked.get_pixel(282, 282), Rgb([255, 234, 0])); // yellow

        // Glow/shadow extra_pad must expand the white mask area
        let mask_std = image::load_from_memory(&mask_std_png).unwrap().to_luma8();
        let mask_glow = image::load_from_memory(&mask_glow_png).unwrap().to_luma8();
        let white_std = mask_std.pixels().filter(|p| p[0] > 128).count();
        let white_glow = mask_glow.pixels().filter(|p| p[0] > 128).count();
        assert!(white_glow > white_std, "expected expanded mask for glow ({white_glow} > {white_std})");

        // Custom feather flows into Ideogram46Snapback node
        let wf = build_ideogram46_inpaint_workflow(
            &InpaintParams {
                common: CommonGenParams {
                    prompt: "test".to_string(),
                    width: 512,
                    height: 512,
                    steps: 12,
                    seed: 1,
                    image_engine: Some("ideogram46".to_string()),
                    ..Default::default()
                },
                original_image: "marked.png".to_string(),
                mask_image: Some("mask.png".to_string()),
                denoise: 1.0,
                reference_images: vec![],
                outpaint_pad: None,
                edit_preset: None,
                comic_panels: vec![],
            decensor_crop: None,
                ideogram_snapback: Some(true),
                ideogram_outpaint_mode: false,
                ideogram_outpaint_lora_rel: None,
                ideogram_snapback_reference: Some("clean.png".to_string()),
                ideogram_mask_as_rgb: true,
                ideogram_box_feather: Some(28.0),
            },
            IDEOGRAM46_UNET,
            QWEN21_CLIP_INT8,
            FLUX2_KLEIN_VAE,
        );
        assert_eq!(wf["90"]["inputs"]["feather"], 28.0);
    }

    #[test]
    fn test_ideogram46_brush_mask_highlight_and_strict_snapback() {
        let mut src = image::RgbaImage::from_pixel(128, 128, image::Rgba([40, 80, 120, 255]));
        let mut mask = image::GrayImage::from_pixel(128, 128, image::Luma([0]));
        for y in 0..128u32 {
            for x in 0..128u32 {
                let dx = x as i32 - 64;
                let dy = y as i32 - 64;
                if dx * dx + dy * dy <= 24 * 24 {
                    mask.put_pixel(x, y, image::Luma([255]));
                }
            }
        }
        src.put_pixel(64, 64, image::Rgba([20, 180, 90, 255]));

        let mut src_png = Vec::new();
        image::DynamicImage::ImageRgba8(src)
            .write_to(&mut std::io::Cursor::new(&mut src_png), image::ImageFormat::Png)
            .unwrap();
        let mut mask_png = Vec::new();
        image::DynamicImage::ImageLuma8(mask)
            .write_to(&mut std::io::Cursor::new(&mut mask_png), image::ImageFormat::Png)
            .unwrap();

        let out_png = prepare_ideogram_brush_mask_highlight(&src_png, &mask_png).unwrap();
        let out_img = image::load_from_memory(&out_png).unwrap().to_rgba8();
        // Interior center and far exterior stay untouched
        assert_eq!(*out_img.get_pixel(64, 64), image::Rgba([20, 180, 90, 255]));
        assert_eq!(*out_img.get_pixel(5, 5), image::Rgba([40, 80, 120, 255]));
        // Contour pixel right inside radius=24 is highlighted red
        assert_eq!(*out_img.get_pixel(64 + 23, 64), image::Rgba([255, 30, 30, 255]));

        let wf = build_ideogram46_inpaint_workflow(
            &InpaintParams {
                common: CommonGenParams {
                    prompt: "Edit ONLY inside the red-outlined area.".to_string(),
                    width: 1024,
                    height: 1024,
                    steps: 12,
                    cfg: 1.0,
                    seed: 7,
                    image_engine: Some("ideogram46".to_string()),
                    ..Default::default()
                },
                original_image: "marked_brush.png".to_string(),
                mask_image: Some("brush.png".to_string()),
                denoise: 1.0,
                reference_images: vec![],
                outpaint_pad: None,
                edit_preset: None,
                comic_panels: vec![],
            decensor_crop: None,
                ideogram_snapback: Some(true),
                ideogram_outpaint_mode: false,
                ideogram_outpaint_lora_rel: None,
                ideogram_snapback_reference: Some("clean.png".to_string()),
                ideogram_mask_as_rgb: false,
                ideogram_box_feather: Some(24.0),
            },
            IDEOGRAM46_UNET,
            QWEN21_CLIP_INT8,
            FLUX2_KLEIN_VAE,
        );
        assert_eq!(wf["52"]["inputs"]["channel"], "red");
        assert_eq!(wf["54"]["inputs"]["image"], "clean.png");
        assert_eq!(wf["90"]["inputs"]["change_threshold"], 255.0);
        assert_eq!(wf["90"]["inputs"]["feather"], 24.0);
    }

    #[test]
    fn test_qwen21_decensor_crop_and_paste_and_no_remove_bypass() {
        // 1. Localized crop-and-paste graph
        let wf_crop = build_qwen21_inpaint_workflow(
            &InpaintParams {
                common: CommonGenParams {
                    prompt: "Remove the mosaic pixelation inside the masked region.".to_string(),
                    width: 1280,
                    height: 960,
                    steps: 10,
                    cfg: 1.0,
                    seed: 7,
                    image_engine: Some("qwen_21".to_string()),
                    ..Default::default()
                },
                original_image: "comic_page.png".to_string(),
                mask_image: Some("full_mask.png".to_string()),
                denoise: 1.0,
                reference_images: vec![],
                outpaint_pad: None,
                edit_preset: Some("decensor".to_string()),
                comic_panels: vec![],
                decensor_crop: Some(DecensorCropRect {
                    x: 200,
                    y: 300,
                    width: 400,
                    height: 400,
                    mask_image: "crop_mask.png".to_string(),
                }),
                ideogram_snapback: None,
                ideogram_outpaint_mode: false,
                ideogram_outpaint_lora_rel: None,
                ideogram_snapback_reference: None,
                ideogram_mask_as_rgb: false,
                ideogram_box_feather: None,
            },
            "qwen21.safetensors",
            QWEN21_CLIP_INT8,
            FLUX2_KLEIN_VAE,
        );
        assert_eq!(wf_crop["701"]["class_type"], "ImageCrop");
        assert_eq!(wf_crop["11"]["class_type"], "KSampler");
        assert_eq!(wf_crop["11"]["inputs"]["denoise"], 1.0);
        assert_eq!(wf_crop["62"]["class_type"], "ImageCompositeMasked");
        assert_eq!(wf_crop["62"]["inputs"]["destination"], json!(["50", 0]));
        assert_eq!(wf_crop["62"]["inputs"]["mask"], json!(["710", 0]));
        assert_eq!(wf_crop["13"]["inputs"]["images"], json!(["62", 0]));

        // 2. Full-frame fallback with "remove " in prompt must NOT bypass ImageCompositeMasked
        let wf_full = build_qwen21_inpaint_workflow(
            &InpaintParams {
                common: CommonGenParams {
                    prompt: "Remove the mosaic pixelation inside the masked area.".to_string(),
                    width: 1024,
                    height: 1024,
                    steps: 10,
                    cfg: 1.0,
                    seed: 8,
                    image_engine: Some("qwen_21".to_string()),
                    ..Default::default()
                },
                original_image: "comic_page.png".to_string(),
                mask_image: Some("full_mask.png".to_string()),
                denoise: 1.0,
                reference_images: vec![],
                outpaint_pad: None,
                edit_preset: Some("decensor".to_string()),
                comic_panels: vec![],
                decensor_crop: None,
                ideogram_snapback: None,
                ideogram_outpaint_mode: false,
                ideogram_outpaint_lora_rel: None,
                ideogram_snapback_reference: None,
                ideogram_mask_as_rgb: false,
                ideogram_box_feather: None,
            },
            "qwen21.safetensors",
            QWEN21_CLIP_INT8,
            FLUX2_KLEIN_VAE,
        );
        assert_eq!(wf_full["62"]["class_type"], "ImageCompositeMasked");
        assert_eq!(wf_full["61"]["inputs"]["blur_radius"], 5);
        assert_eq!(wf_full["13"]["inputs"]["images"], json!(["62", 0]));

        // 3. compute_decensor_crop_and_mask leaves zeroed 2px border on interior edges
        let mask = image::GrayImage::from_fn(800, 600, |x, y| {
            if (350..450).contains(&x) && (250..350).contains(&y) {
                image::Luma([255u8])
            } else {
                image::Luma([0u8])
            }
        });
        let (x, y, cw, ch, png) = compute_decensor_crop_and_mask(&mask).unwrap().expect("expected crop");
        assert!(x > 0 && y > 0 && x + cw < 800 && y + ch < 600);
        let cm = image::load_from_memory(&png).unwrap().to_luma8();
        assert_eq!(cm.get_pixel(0, ch / 2)[0], 0);
        assert_eq!(cm.get_pixel(cw - 1, ch / 2)[0], 0);
        assert_eq!(cm.get_pixel(cw / 2, 0)[0], 0);
        assert_eq!(cm.get_pixel(cw / 2, ch - 1)[0], 0);
    }

    #[test]
    fn test_qwen21_transparent_bg_rgba_prompt_and_png_save() {
        let once = wrap_qwen21_rgba_prompt("cute golden fox sticker");
        assert!(once.starts_with("This is an RGBA image with transparency."));
        assert!(once.contains("cute golden fox sticker"));
        assert!(once.ends_with("The image has alpha channel and the background is transparent."));
        // Idempotent — never double-wraps
        let twice = wrap_qwen21_rgba_prompt(&once);
        assert_eq!(twice, once);

        let t2i_params = Txt2ImgParams {
            common: CommonGenParams {
                prompt: "minimalist glass bottle".to_string(),
                width: 1024,
                height: 1024,
                steps: 8,
                cfg: 1.0,
                seed: 7,
                hires_fix: true,
                transparent_bg: true,
                ..Default::default()
            },
        };
        let wf_t2i = build_qwen21_txt2img_workflow(&t2i_params, QWEN21_UNET, QWEN21_CLIP_INT8, QWEN21_VAE);
        let enc_prompt = wf_t2i["4"]["inputs"]["prompt"].as_str().unwrap();
        assert!(enc_prompt.starts_with("This is an RGBA image with transparency."));
        assert!(enc_prompt.ends_with("The image has alpha channel and the background is transparent."));
        assert_eq!(wf_t2i["13"]["class_type"].as_str(), Some("SaveImage"));
        // RGB hires upscaler must be skipped to preserve native 4-ch RGBA PNG
        assert_eq!(wf_t2i["13"]["inputs"]["images"], json!(["12", 0]));

        let edit_params = InpaintParams {
            common: CommonGenParams {
                prompt: "Remove background and isolate the cat".to_string(),
                width: 1024,
                height: 1024,
                steps: 8,
                cfg: 1.0,
                seed: 8,
                hires_fix: true,
                transparent_bg: true,
                ..Default::default()
            },
            original_image: "cat.png".to_string(),
            mask_image: None,
            denoise: 1.0,
            reference_images: vec![],
            outpaint_pad: None,
            edit_preset: Some("remove_bg".to_string()),
            comic_panels: vec![],
            decensor_crop: None,
            ideogram_snapback: None,
            ideogram_snapback_reference: None,
            ideogram_outpaint_mode: false,
            ideogram_outpaint_lora_rel: None,
            ideogram_mask_as_rgb: false,
            ideogram_box_feather: None,
        };
        let wf_edit = build_qwen21_inpaint_workflow(&edit_params, QWEN21_UNET, QWEN21_CLIP_INT8, QWEN21_VAE);
        assert!(wf_edit["4"]["inputs"]["prompt"].as_str().unwrap().contains("This is an RGBA image with transparency."));
        assert_eq!(wf_edit["13"]["class_type"].as_str(), Some("SaveImage"));
        assert_eq!(wf_edit["13"]["inputs"]["images"], json!(["12", 0]));
    }

    #[test]
    fn test_flux2_selfie_auto_attaches_consistency_v2_without_duplicates() {
        // 1. Installed + selfie preset -> auto-attaches at 0.60
        let mut loras = Vec::new();
        assert!(maybe_auto_attach_flux2_consistency_lora(&mut loras, Some("selfie"), true));
        assert_eq!(loras.len(), 1);
        assert_eq!(loras[0].name, FLUX2_KLEIN_CONSISTENCY_V2_LORA);
        assert!((loras[0].weight - 0.60).abs() < 1e-6);

        let params_on = InpaintParams {
            common: CommonGenParams {
                prompt: "Turn this into a selfie".to_string(),
                width: 1024,
                height: 1024,
                steps: 6,
                cfg: 1.0,
                seed: 1,
                selected_loras: loras.clone(),
                ..Default::default()
            },
            original_image: "portrait.png".to_string(),
            mask_image: None,
            denoise: 1.0,
            reference_images: vec![],
            outpaint_pad: None,
            edit_preset: Some("selfie".to_string()),
            comic_panels: vec![],
            decensor_crop: None,
            ideogram_snapback: None,
            ideogram_snapback_reference: None,
            ideogram_outpaint_mode: false,
            ideogram_outpaint_lora_rel: None,
            ideogram_mask_as_rgb: false,
            ideogram_box_feather: None,
        };
        let wf_on = build_inpaint_workflow(&params_on);
        assert!(wf_on.to_string().contains(FLUX2_KLEIN_CONSISTENCY_V2_LORA));

        // 2. Already present with user weight 0.85 -> no duplicate, keeps 0.85
        let mut manual = vec![LoraSlot::new(FLUX2_KLEIN_CONSISTENCY_V2_LORA, 0.85)];
        assert!(!maybe_auto_attach_flux2_consistency_lora(&mut manual, Some("make_selfie"), true));
        assert_eq!(manual.len(), 1);
        assert!((manual[0].weight - 0.85).abs() < 1e-6);

        // 3. Not installed -> not injected, graph builds cleanly
        let mut missing = Vec::new();
        assert!(!maybe_auto_attach_flux2_consistency_lora(&mut missing, Some("selfie"), false));
        assert!(missing.is_empty());
        let params_off = InpaintParams {
            common: CommonGenParams {
                selected_loras: missing,
                ..params_on.common.clone()
            },
            ..params_on
        };
        let wf_off = build_inpaint_workflow(&params_off);
        assert!(!wf_off.to_string().contains(FLUX2_KLEIN_CONSISTENCY_V2_LORA));
    }
}
