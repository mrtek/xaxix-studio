use serde::{Deserialize, Serialize};
use serde_json::{json, Map, Value};
use crate::workflows_image::LoraSlot;

/// Primary Video Model (V3 tier for RTX 30/40/50 12+ GB & AMD RX 7000/9000 16+ GB)
pub const UNET_SINGULARITY_V3_W4A8: &str = "minimini-h3-singularity-v3-w4a8-ldlq-r2.safetensors";

/// Secondary 18+ Video Model (V3 tier — baked 8-step Turbo, strictly NO Pika / pi-H3)
pub const UNET_PRISM_DMAD_W6A8: &str = "PRISM_DMAD_PDMD_w6a8_g32.safetensors";

/// Primary Video Model (legacy/low-VRAM): MiniMax H3 Singularity V2 Pruned GGUF (HDR clarity, distant-face restoration, NVIDIA + AMD)
pub const UNET_SINGULARITY_V2_Q6_K: &str = "Minimax-h3-Singularity-ref2va-v2-Pruned-Q6_K.gguf";
pub const UNET_SINGULARITY_V2_Q5_K_M: &str = "Minimax-h3-Singularity-ref2va-v2-Pruned-Q5_K_M.gguf";
pub const UNET_SINGULARITY_V2_Q4_K_M: &str = "Minimax-h3-Singularity-ref2va-v2-Pruned-Q4_K_M.gguf";
pub const UNET_SINGULARITY_V2_Q3_K_M: &str = "Minimax-h3-Singularity-ref2va-v2-Pruned-Q3_K_M.gguf";

/// Companion 8-step HD Turbo LoRA for Singularity V2 (`Pika-Labs/Pika-H3-Flex-Turbo-LoRA`)
pub const PIKA_FLEX_TURBO_8STEP_HD_LORA: &str = "pika_h3_flex_turbo_8step_hd_ref2va.safetensors";

/// Secondary (optional 18+) Video Model: MiniMax H3 10Eros-Max (TriPRISM / Beta7 Built-in Turbo)
pub const UNET_10EROS_TURBO_INT8: &str =
    "Sulphur3_10ErosMax_SingularityV2_TriPRISM_TurboFusion_realism_int8_convrot.safetensors";
pub const UNET_10EROS_TURBO_Q5_K_M: &str = "10Eros-Max-Turbo-Beta7-Q5_K_M.gguf";
pub const UNET_10EROS_TURBO_Q4_K_M: &str = "10Eros-Max-Turbo-Beta7-Q4_K_M.gguf";
pub const UNET_10EROS_TURBO_Q3_K_M: &str = "10Eros-Max-Turbo-Beta7-Q3_K_M.gguf";

pub const TEXT_ENCODER_QWEN3_VL_NVFP4: &str = "qwen3vl_32b_minimax_h3_nvfp4_awq.safetensors";
pub const TEXT_ENCODER_QWEN3_VL_Q4_K: &str = "qwen3vl_32b_minimax_h3-Q4_K_M.gguf";
pub const TEXT_ENCODER_QWEN3_VL_Q2_K: &str = "qwen3vl_32b_minimax_h3-Q2_K_M.gguf";

pub const VIDEO_VAE_FP16: &str = "minimax_h3_video_vae_fp16.safetensors";
pub const VIDEO_VAE_INT8: &str = "minimax_h3_video_vae_int8_convrot.safetensors";
pub const AUDIO_VAE_FP32: &str = "minimax_h3_audio_vae_fp32.safetensors";

/// Compatibility aliases for older callers/tests
pub const DEFAULT_VIDEO_VAE: &str = VIDEO_VAE_FP16;

/// Recommended base LoRAs for MiniMax H3 (8-step Turbo is built into 10Eros-Max / TriPRISM)
pub const ALWAYS_ON_LORA_REALISM: &str = "MMH3-RealismSlider-V1.safetensors";
pub const ALWAYS_ON_LORA_MYSTIC: &str = "MysticXXX_MMH3-V5-ref2va.safetensors";
pub const ALWAYS_ON_LORA_UNLOCKED: &str = "M3_Unlocked_V3.2_B.safetensors";

/// CodecOPSD acceleration assets for MiniMax H3 Ref2VA
pub const CODECOPSD_REF2VA_LORA: &str = "codecopsd_minimax_h3_ref2va.safetensors";
pub const TAEH3_VAE_APPROX: &str = "taeh3.safetensors";

/// Open-H3-Regenerate-2K («Ремастер 2K») latent upscaler + merged Rank-128 refiner LoRA (Apache-2.0 / MIT)
pub const REGENERATE_2K_LORA: &str = "minimax_h3_open_regenerate_2k_r128_bf16.safetensors";
pub const REGENERATE_2K_LATENT_UPSCALER: &str = "minimax_h3_latent_upscaler_3d_conv_v1_bf16.safetensors";

/// Character Swap (nodesai-swap MIT + Comfy-Org SAM 3.1) checkpoint filename
pub const SAM31_MULTIPLEX_CHECKPOINT: &str = "sam3.1_multiplex_fp16.safetensors";

pub const DEFAULT_VIDEO_NEGATIVE_PROMPT: &str =
    "low quality, distorted anatomy, blurry, artifacts, watermark, stutter, jitter, flickering, deformed";

pub const DEFAULT_VIDEO_FALLBACK_PROMPT: &str =
    "cinematic atmospheric motion, natural lighting, high detail";

/// 4 Supported Video Generation Modes
#[derive(Debug, Clone, Copy, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "snake_case")]
pub enum VideoGenerationMode {
    T2v,
    I2v,
    Fl2va,
    Ref2va,
}

/// Common video generation parameters
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct CommonVideoParams {
    pub prompt: String,
    #[serde(default)]
    pub prompt_ru: Option<String>,
    #[serde(default)]
    pub negative_prompt: Option<String>,
    #[serde(default = "default_video_width")]
    pub width: u32,
    #[serde(default = "default_video_height")]
    pub height: u32,
    #[serde(default = "default_duration")]
    pub duration_seconds: u32,
    #[serde(default = "default_fps")]
    pub fps: u32,
    #[serde(default = "default_video_steps")]
    pub steps: u32,
    #[serde(default = "default_cfg")]
    pub cfg: f64,
    #[serde(default = "default_sampler")]
    pub sampler: String,
    #[serde(default = "default_scheduler")]
    pub scheduler: String,
    #[serde(default = "default_seed")]
    pub seed: i64,
    #[serde(default)]
    pub enable_upscaler: bool,
    #[serde(default)]
    pub upscale_mode: Option<String>,
    #[serde(default)]
    pub target_width: Option<u32>,
    #[serde(default)]
    pub target_height: Option<u32>,
    #[serde(default)]
    pub upscaler_model_name: Option<String>,
    #[serde(default)]
    pub seedvr2_unet: Option<String>,
    #[serde(default = "default_true")]
    pub enable_audio: bool,
    /// When true, suppresses spontaneous speech / lip movement / singing in MiniMax H3.
    #[serde(default)]
    pub no_speech: bool,
    #[serde(default)]
    pub selected_loras: Vec<LoraSlot>,
    #[serde(default = "default_model")]
    pub model_filename: String,
    #[serde(default = "default_ref_image_size")]
    pub ref_image_size: String,
    /// Optional CodecOPSD Ref2VA acceleration mode: `None` | `Some("standard")` | `Some("extra")`
    #[serde(default)]
    pub codec_opsd_mode: Option<String>,
    /// Use fast `taeh3.safetensors` VAE for Ref2VA reference encoding in `extra` mode (when installed)
    #[serde(default)]
    pub codec_opsd_use_taeh3: bool,
    /// Selected video base model: `"singularity_v2"` (default primary) or `"10eros_turbo"` (optional 18+)
    #[serde(default)]
    pub video_base_model: Option<String>,
    /// Optional companion Pika Flex Turbo 8-step HD LoRA path (auto-attached for Singularity V2)
    #[serde(default)]
    pub pika_turbo_lora_path: Option<String>,
    /// Optional Lakonik/pi-H3 2-step or 4-step adapter path (mutually exclusive with Pika LoRA & sol-attn; T2V/I2V/FL2V only)
    #[serde(default)]
    pub pih3_adapter_path: Option<String>,
    /// When true alongside `pih3_adapter_path`, uses `DWD Decode` instead of `VAEDecode`
    #[serde(default)]
    pub pih3_use_dwd: bool,
    /// When true in Ref2VA with `ref_audios`, route original `LoadAudio` (`node "300"`) directly to `CreateVideo`
    /// instead of decoding `VAEDecodeAudio` (prevents English vocal hallucinations on Music Clip lipsync takes).
    #[serde(default)]
    pub use_ref_audio_direct_output: bool,
    /// Optional sub-second exact target duration (seconds) snapped to MiniMax H3's `17k + 5` frame grid.
    #[serde(default)]
    pub exact_duration_seconds: Option<f64>,
    /// Optional ComfyUI input filename of a driving audio track to lock into the joint AV latent
    /// with zero noise (`SolidMask(0.0)` + `SetLatentNoiseMask`) for frame-exact lipsync.
    #[serde(default)]
    pub lock_audio_latent_filename: Option<String>,
    /// Start offset (in seconds) within `lock_audio_latent_filename` for multi-segment
    /// continuation trims so segment 2+ stays aligned with the driving vocal track.
    #[serde(default)]
    pub lock_audio_start_sec: Option<f64>,
    /// When true (and `lock_audio_latent_filename` is None), locks silence (`EmptyAudio`) into the
    /// joint AV latent so non-singing Music Clip story shots never invent vocals or speech.
    #[serde(default)]
    pub lock_silent_audio_latent: bool,
}

fn default_video_width() -> u32 {
    896
}

fn default_video_height() -> u32 {
    512
}

fn default_duration() -> u32 {
    5
}

fn default_fps() -> u32 {
    24
}

fn default_video_steps() -> u32 {
    8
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

fn default_seed() -> i64 {
    42
}

fn default_true() -> bool {
    true
}

fn default_model() -> String {
    UNET_10EROS_TURBO_Q5_K_M.to_string()
}

fn default_ref_image_size() -> String {
    "match".to_string()
}

impl Default for CommonVideoParams {
    fn default() -> Self {
        Self {
            prompt: String::new(),
            prompt_ru: None,
            negative_prompt: None,
            width: default_video_width(),
            height: default_video_height(),
            duration_seconds: default_duration(),
            fps: default_fps(),
            steps: default_video_steps(),
            cfg: default_cfg(),
            sampler: default_sampler(),
            scheduler: default_scheduler(),
            seed: default_seed(),
            enable_upscaler: false,
            upscale_mode: None,
            target_width: None,
            target_height: None,
            upscaler_model_name: None,
            seedvr2_unet: None,
            enable_audio: true,
            no_speech: false,
            selected_loras: Vec::new(),
            model_filename: default_model(),
            ref_image_size: default_ref_image_size(),
            codec_opsd_mode: None,
            codec_opsd_use_taeh3: false,
            video_base_model: None,
            pika_turbo_lora_path: None,
            pih3_adapter_path: None,
            pih3_use_dwd: false,
            use_ref_audio_direct_output: false,
            exact_duration_seconds: None,
            lock_audio_latent_filename: None,
            lock_audio_start_sec: None,
            lock_silent_audio_latent: false,
        }
    }
}

/// Resolves the optimal `Singularity V2 Pruned` GGUF quantization for the detected VRAM tier
/// (works on both NVIDIA and AMD GPUs via `UnetLoaderGGUF`).
pub fn resolve_singularity_v2_unet(vram_gb: f64) -> (&'static str, f64, &'static str) {
    if vram_gb >= 15.0 {
        (UNET_SINGULARITY_V2_Q6_K, 15954.0, "~15.6 GB")
    } else if vram_gb >= 11.5 {
        (UNET_SINGULARITY_V2_Q5_K_M, 13414.0, "~13.1 GB")
    } else if vram_gb >= 9.0 {
        (UNET_SINGULARITY_V2_Q4_K_M, 11028.0, "~10.8 GB")
    } else {
        (UNET_SINGULARITY_V2_Q3_K_M, 8489.0, "~8.3 GB")
    }
}

/// Returns true for GPUs where native `comfy-kitchen` `w4a8`/`w6a8` video models
/// (`Singularity V3 w4a8` and `PRISM DMAD PDMD w6a8`) are recommended:
/// - NVIDIA RTX 30/40/50 (12+ GB VRAM)
/// - AMD Radeon RX 7000/9000 RDNA3/4 (16+ GB VRAM)
pub fn supports_v3_prism_video_models(gpu: &crate::hardware::GpuInfo) -> bool {
    let name_low = gpu.name.to_ascii_lowercase();
    if gpu.is_nvidia && gpu.vram_gb >= 11.0 {
        return gpu.supports_nvfp4
            || gpu.supports_sage_attention
            || name_low.contains("rtx 30")
            || name_low.contains("rtx 40")
            || name_low.contains("rtx 50")
            || name_low.contains("rtx a")
            || name_low.contains("l40")
            || name_low.contains("h100")
            || name_low.contains("a100");
    }
    if gpu.is_amd && gpu.vram_gb >= 15.0 {
        return name_low.contains("rx 7")
            || name_low.contains("rx 9")
            || name_low.contains("radeon 7")
            || name_low.contains("radeon 9")
            || name_low.contains("w7800")
            || name_low.contains("w7900")
            || name_low.contains("pro w7");
    }
    false
}

/// Returns true if the video UNet checkpoint already has a distilled 8-step Turbo baked in
/// (attaching external Pika Flex Turbo, pi-H3, or LightX2V Turbo LoRAs causes severe artifacts).
pub fn is_baked_turbo_unet(unet_filename: &str) -> bool {
    let low = unet_filename.to_ascii_lowercase();
    low.contains("prism_dmad")
        || low.contains("turbofusion")
        || low.contains("10eros-max-turbo")
        || low.contains("pikaflex")
}

/// Target primary video model (slot 1: "Main") for the detected GPU preset.
/// Returns `(filename, estimated_mb, size_display, download_url)`.
pub fn resolve_primary_video_unet_for_gpu(
    gpu: &crate::hardware::GpuInfo,
) -> (&'static str, f64, &'static str, String) {
    if supports_v3_prism_video_models(gpu) {
        (
            UNET_SINGULARITY_V3_W4A8,
            13060.0,
            "~13.7 GB",
            "https://huggingface.co/OrientLuna/MiniMini-H3-Singularity-V3-4-bit/resolve/main/minimini-h3-singularity-v3-w4a8-ldlq-r2.safetensors".to_string(),
        )
    } else {
        let (fname, mb, disp) = resolve_singularity_v2_unet(gpu.vram_gb);
        (
            fname,
            mb,
            disp,
            format!(
                "https://huggingface.co/Abiray/Minimax-h3-Singularity-V2-Pruned-GGUF/resolve/main/{fname}"
            ),
        )
    }
}

/// Target 18+ video model (slot 2: "18+ option") for the detected GPU preset.
/// Returns `(filename, estimated_mb, size_display, download_url)`.
pub fn resolve_adult_video_unet_for_gpu(
    gpu: &crate::hardware::GpuInfo,
) -> (&'static str, f64, &'static str, String) {
    if supports_v3_prism_video_models(gpu) {
        (
            UNET_PRISM_DMAD_W6A8,
            15165.0,
            "~15.9 GB",
            "https://huggingface.co/OliviaRossi/Minimax-h3_Singularity-x-10Eros-Max_PRISM/resolve/main/PRISM_DMAD_PDMD_w6a8_g32.safetensors".to_string(),
        )
    } else if gpu.vram_gb >= 11.5 {
        (
            UNET_10EROS_TURBO_Q5_K_M,
            13414.0,
            "~13.1 GB",
            format!(
                "https://huggingface.co/Abiray/10Eros-Max-Turbo-Beta7-GGUF/resolve/main/{UNET_10EROS_TURBO_Q5_K_M}"
            ),
        )
    } else if gpu.vram_gb >= 9.0 {
        (
            UNET_10EROS_TURBO_Q4_K_M,
            11028.0,
            "~10.8 GB",
            format!(
                "https://huggingface.co/Abiray/10Eros-Max-Turbo-Beta7-GGUF/resolve/main/{UNET_10EROS_TURBO_Q4_K_M}"
            ),
        )
    } else {
        (
            UNET_10EROS_TURBO_Q3_K_M,
            8489.0,
            "~8.3 GB",
            format!(
                "https://huggingface.co/Abiray/10Eros-Max-Turbo-Beta7-GGUF/resolve/main/{UNET_10EROS_TURBO_Q3_K_M}"
            ),
        )
    }
}

/// Resolves the best installed clean base video model (slot 1: `Singularity V3 w4a8` -> `Singularity V2 GGUF`).
pub fn resolve_installed_primary_video_unet(
    minimax_dir: &std::path::Path,
    gpu: &crate::hardware::GpuInfo,
) -> Option<&'static str> {
    if supports_v3_prism_video_models(gpu) && minimax_dir.join(UNET_SINGULARITY_V3_W4A8).is_file() {
        return Some(UNET_SINGULARITY_V3_W4A8);
    }
    let (rec_v2, _, _) = resolve_singularity_v2_unet(gpu.vram_gb);
    let mut candidates = vec![rec_v2];
    if !gpu.is_nvidia && gpu.vram_gb >= 11.5 && gpu.vram_gb < 22.0 {
        candidates.insert(0, UNET_SINGULARITY_V2_Q5_K_M);
    }
    for cand in [
        UNET_SINGULARITY_V2_Q6_K,
        UNET_SINGULARITY_V2_Q5_K_M,
        UNET_SINGULARITY_V2_Q4_K_M,
        UNET_SINGULARITY_V2_Q3_K_M,
    ] {
        if !candidates.contains(&cand) {
            candidates.push(cand);
        }
    }
    candidates
        .into_iter()
        .find(|f| minimax_dir.join(f).is_file())
}

/// Resolves the best installed 18+ video model (slot 2: `PRISM w6a8` -> `TriPRISM INT8` / `10Eros GGUF`).
pub fn resolve_installed_adult_video_unet(
    minimax_dir: &std::path::Path,
    gpu: &crate::hardware::GpuInfo,
) -> Option<&'static str> {
    if supports_v3_prism_video_models(gpu) && minimax_dir.join(UNET_PRISM_DMAD_W6A8).is_file() {
        return Some(UNET_PRISM_DMAD_W6A8);
    }
    let mut candidates = Vec::new();
    if gpu.vram_gb >= 23.0 {
        candidates.push(UNET_10EROS_TURBO_INT8);
    }
    let (target_adult, _, _, _) = resolve_adult_video_unet_for_gpu(gpu);
    if !candidates.contains(&target_adult) && target_adult != UNET_PRISM_DMAD_W6A8 {
        candidates.push(target_adult);
    }
    for cand in [
        UNET_10EROS_TURBO_INT8,
        UNET_10EROS_TURBO_Q5_K_M,
        UNET_10EROS_TURBO_Q4_K_M,
        UNET_10EROS_TURBO_Q3_K_M,
    ] {
        if !candidates.contains(&cand) {
            candidates.push(cand);
        }
    }
    candidates
        .into_iter()
        .find(|f| minimax_dir.join(f).is_file())
}

/// Resolves active video slot + installed UNet filename with graceful V3 -> V2 / PRISM -> 10Eros fallback.
/// Returns `(slot_id, filename)` where `slot_id` is `"singularity_v3" | "singularity_v2" | "prism_dmad" | "10eros_turbo"`.
pub fn resolve_active_video_unet(
    minimax_dir: &std::path::Path,
    gpu: &crate::hardware::GpuInfo,
    requested_slot: Option<&str>,
) -> (&'static str, &'static str) {
    let slot_id_for = |f: &'static str| -> &'static str {
        if f == UNET_SINGULARITY_V3_W4A8 {
            "singularity_v3"
        } else if f == UNET_PRISM_DMAD_W6A8 {
            "prism_dmad"
        } else if is_baked_turbo_unet(f) {
            "10eros_turbo"
        } else {
            "singularity_v2"
        }
    };

    let want_adult = matches!(
        requested_slot.map(|s| s.trim().to_ascii_lowercase()).as_deref(),
        Some("10eros_turbo" | "10eros" | "prism_dmad")
    );

    if want_adult {
        if let Some(f) = resolve_installed_adult_video_unet(minimax_dir, gpu) {
            return (slot_id_for(f), f);
        }
        if let Some(f) = resolve_installed_primary_video_unet(minimax_dir, gpu) {
            return (slot_id_for(f), f);
        }
    } else {
        if let Some(f) = resolve_installed_primary_video_unet(minimax_dir, gpu) {
            return (slot_id_for(f), f);
        }
        if let Some(f) = resolve_installed_adult_video_unet(minimax_dir, gpu) {
            return (slot_id_for(f), f);
        }
    }

    let (default_fname, _, _, _) = resolve_primary_video_unet_for_gpu(gpu);
    (slot_id_for(default_fname), default_fname)
}

/// Always forces a clean (non-baked-turbo) base video model for Open-H3-Regenerate-2K.
/// Returns `Some((filename, is_clean_base))` or `None` if no video model is installed.
pub fn resolve_clean_base_video_unet_for_remaster(
    minimax_dir: &std::path::Path,
    gpu: &crate::hardware::GpuInfo,
) -> Option<(&'static str, bool)> {
    if let Some(clean) = resolve_installed_primary_video_unet(minimax_dir, gpu) {
        return Some((clean, true));
    }
    resolve_installed_adult_video_unet(minimax_dir, gpu).map(|f| (f, false))
}

/// Resolved hardware configuration for video generation
#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
pub struct VideoHardwareConfig {
    pub unet_filename: String,
    pub text_encoder_filename: String,
    pub video_vae_filename: String,
    pub audio_vae_filename: String,
    pub text_encoder_offload_cpu: bool,
    pub auto_unload_text_encoder: bool,
    pub use_sage_attention: bool,
    pub supports_latent_upscaler: bool,
}

/// Hardware Quantization Resolver
/// Maps GPU architecture and VRAM capacity to Singularity-V2-x-10Eros-Max / Qwen3-VL-32B / VAE variants.
pub fn resolve_video_hardware_config(
    vram_gb: f64,
    is_nvidia: bool,
    is_rtx50: bool,
) -> VideoHardwareConfig {
    if vram_gb >= 23.0 {
        let text_encoder = if is_nvidia && is_rtx50 {
            TEXT_ENCODER_QWEN3_VL_NVFP4.to_string()
        } else {
            TEXT_ENCODER_QWEN3_VL_Q4_K.to_string()
        };

        VideoHardwareConfig {
            unet_filename: UNET_10EROS_TURBO_INT8.to_string(),
            text_encoder_filename: text_encoder,
            video_vae_filename: VIDEO_VAE_FP16.to_string(),
            audio_vae_filename: AUDIO_VAE_FP32.to_string(),
            text_encoder_offload_cpu: false,
            auto_unload_text_encoder: true,
            use_sage_attention: is_rtx50,
            supports_latent_upscaler: true,
        }
    } else if is_nvidia && is_rtx50 && vram_gb >= 15.0 {
        VideoHardwareConfig {
            unet_filename: UNET_10EROS_TURBO_Q5_K_M.to_string(),
            text_encoder_filename: TEXT_ENCODER_QWEN3_VL_NVFP4.to_string(),
            video_vae_filename: VIDEO_VAE_FP16.to_string(),
            audio_vae_filename: AUDIO_VAE_FP32.to_string(),
            text_encoder_offload_cpu: false,
            auto_unload_text_encoder: true,
            use_sage_attention: true,
            supports_latent_upscaler: true,
        }
    } else if vram_gb >= 15.0 {
        VideoHardwareConfig {
            unet_filename: UNET_10EROS_TURBO_Q5_K_M.to_string(),
            text_encoder_filename: TEXT_ENCODER_QWEN3_VL_Q4_K.to_string(),
            video_vae_filename: VIDEO_VAE_FP16.to_string(),
            audio_vae_filename: AUDIO_VAE_FP32.to_string(),
            text_encoder_offload_cpu: false,
            auto_unload_text_encoder: true,
            use_sage_attention: false,
            supports_latent_upscaler: false,
        }
    } else if vram_gb >= 11.0 {
        VideoHardwareConfig {
            unet_filename: UNET_10EROS_TURBO_Q4_K_M.to_string(),
            text_encoder_filename: TEXT_ENCODER_QWEN3_VL_Q4_K.to_string(),
            video_vae_filename: VIDEO_VAE_INT8.to_string(),
            audio_vae_filename: AUDIO_VAE_FP32.to_string(),
            text_encoder_offload_cpu: false,
            auto_unload_text_encoder: true,
            use_sage_attention: false,
            supports_latent_upscaler: false,
        }
    } else {
        VideoHardwareConfig {
            unet_filename: UNET_10EROS_TURBO_Q3_K_M.to_string(),
            text_encoder_filename: TEXT_ENCODER_QWEN3_VL_Q2_K.to_string(),
            video_vae_filename: VIDEO_VAE_INT8.to_string(),
            audio_vae_filename: AUDIO_VAE_FP32.to_string(),
            text_encoder_offload_cpu: true,
            auto_unload_text_encoder: false,
            use_sage_attention: false,
            supports_latent_upscaler: false,
        }
    }
}

pub fn align_minimax_dim(dim: u32) -> u32 {
    let rounded = ((dim + 16) / 32) * 32;
    rounded.max(32)
}

/// Snaps `duration_seconds * 24` up to the official MiniMax H3 `17k + 5` frame grid in `5..=362`.
/// Examples: `5s -> 124`, `8s -> 192`, `10s -> 243`, `15s -> 362`.
pub fn align_minimax_frame_count(duration_seconds: u32) -> u32 {
    let raw = (duration_seconds.clamp(1, 15) * 24).clamp(5, 362);
    if raw <= 5 {
        return 5;
    }
    let k = (raw - 5 + 16) / 17;
    (5 + k * 17).clamp(5, 362)
}

/// Snaps a floating-point duration (seconds) up to the official MiniMax H3 `17k + 5` frame grid in `5..=362`.
pub fn align_minimax_frame_count_f64(duration_seconds: f64) -> u32 {
    let sec = duration_seconds.clamp(1.0, 15.0);
    let raw = (sec * 24.0).ceil().clamp(5.0, 362.0) as u32;
    if raw <= 5 {
        return 5;
    }
    let k = (raw - 5 + 16) / 17;
    (5 + k * 17).clamp(5, 362)
}

/// Exact target video duration in seconds at native 24 FPS for the snapped `17k + 5` frame count.
pub fn exact_minimax_duration_sec(duration_seconds: u32) -> f64 {
    align_minimax_frame_count(duration_seconds) as f64 / 24.0
}

fn compute_minimax_length(duration_seconds: u32) -> u32 {
    align_minimax_frame_count(duration_seconds)
}

fn safe_scheduler_name(raw: &str) -> &'static str {
    match raw.trim().to_ascii_lowercase().as_str() {
        "beta" => "beta",
        "beta57" => "beta57",
        "simple" => "simple",
        "sgm_uniform" => "sgm_uniform",
        "karras" => "karras",
        "exponential" => "exponential",
        "ddim_uniform" => "ddim_uniform",
        "normal" => "normal",
        "linear_quadratic" => "linear_quadratic",
        "kl_optimal" => "kl_optimal",
        _ => "simple",
    }
}

/// Filters out external Turbo LoRAs when using a checkpoint with built-in 8-step Turbo
/// (e.g. `PRISM_DMAD_PDMD`, `10Eros-Max-Turbo-Beta7`, `TriPRISM_TurboFusion`, `PikaFlex`).
/// Also caps `MMH3-RealismSlider-V1` to `0.35` on baked-turbo merges to avoid over-sharpening.
pub fn filter_video_loras(selected_loras: &[LoraSlot], unet_filename: &str) -> Vec<LoraSlot> {
    let baked_turbo = is_baked_turbo_unet(unet_filename);
    let builtin_turbo = baked_turbo || unet_filename.to_ascii_lowercase().contains("turbo");
    selected_loras
        .iter()
        .filter(|l| {
            if !l.on {
                return false;
            }
            let low = l.name.to_ascii_lowercase();
            if builtin_turbo
                && (low.contains("minimax_h3_turbo")
                    || low.contains("pika_h3_flex_turbo")
                    || low.contains("lightx2v"))
            {
                return false;
            }
            if low.contains("codecopsd_minimax_h3_ref2va") {
                return false;
            }
            if low.contains("open_regenerate_2k") || low.contains("open_h3_regenerate") {
                return false;
            }
            true
        })
        .cloned()
        .map(|mut l| {
            if baked_turbo && l.name.to_ascii_lowercase().contains("realismslider") {
                l.weight = l.weight.min(0.35);
            }
            l
        })
        .collect()
}

/// Dynamic Power LoRA Loader Chain for Video Workflows (rgthree)
pub fn build_power_lora_loader_video(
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
                "strength": lora.weight,
            }),
        );
    }

    inputs.insert("➕ Add Lora".to_string(), json!(""));

    json!({
        "inputs": inputs,
        "class_type": "Power Lora Loader (rgthree)",
        "_meta": {
            "title": "Power Lora Loader (rgthree)"
        }
    })
}

/// Helper to build diffusion UNet loader for MiniMax H3
/// Uses `UnetLoaderGGUF` for `.gguf` quants, or native `UNETLoader` for `.safetensors`.
pub fn build_video_unet_loader(model_filename: &str) -> Value {
    if model_filename.to_lowercase().ends_with(".gguf") {
        json!({
            "inputs": {
                "unet_name": model_filename
            },
            "class_type": "UnetLoaderGGUF",
            "_meta": {
                "title": "Unet Loader (GGUF)"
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
                "title": "Load Diffusion Model"
            }
        })
    }
}

/// Helper to build CLIP loader (`Qwen3-VL-32B` with `type: "minimax"`).
/// Uses `CLIPLoaderGGUF` for `.gguf` (omitting `device`) or native `CLIPLoader` for `.safetensors`.
pub fn build_video_clip_loader(clip_filename: &str, offload_cpu: bool) -> Value {
    if clip_filename.to_lowercase().ends_with(".gguf") {
        json!({
            "inputs": {
                "clip_name": clip_filename,
                "type": "minimax"
            },
            "class_type": "CLIPLoaderGGUF",
            "_meta": {
                "title": "Load CLIP GGUF (Qwen3-VL-32B MiniMax)"
            }
        })
    } else {
        let low = clip_filename.to_ascii_lowercase();
        let effective_cpu = offload_cpu
            && !low.contains("int8_convrot")
            && !low.contains("qwen3vl")
            && !low.contains("qwen3_vl")
            && !low.contains("nvfp4");
        json!({
            "inputs": {
                "clip_name": clip_filename,
                "type": "minimax",
                "device": if effective_cpu { "cpu" } else { "default" }
            },
            "class_type": "CLIPLoader",
            "_meta": {
                "title": "Load CLIP (Qwen3-VL-32B MiniMax)"
            }
        })
    }
}

/// Attaches base MiniMax H3 loaders (compatible with `workflows_director.rs`):
/// - `"7"`: Diffusion UNet Loader
/// - `"8"`: Text Encoder CLIPLoader / CLIPLoaderGGUF (`type: "minimax"`)
/// - `"9"`: Video VAE Loader
/// - `"19"`: Audio VAE Loader
/// - `"18"`: Power Lora Loader (rgthree)
/// - `"4"`: Positive CLIPTextEncode
/// - `"5"`: Negative CLIPTextEncode
pub fn attach_base_minimax_nodes(
    nodes: &mut Map<String, Value>,
    hw_config: &VideoHardwareConfig,
    prompt: &str,
    negative_prompt: Option<&str>,
    selected_loras: &[LoraSlot],
) {
    nodes.insert("7".to_string(), build_video_unet_loader(&hw_config.unet_filename));
    nodes.insert(
        "8".to_string(),
        build_video_clip_loader(
            &hw_config.text_encoder_filename,
            hw_config.text_encoder_offload_cpu,
        ),
    );
    nodes.insert(
        "9".to_string(),
        json!({
            "inputs": {
                "vae_name": hw_config.video_vae_filename
            },
            "class_type": "VAELoader",
            "_meta": {
                "title": "Load MiniMax Video VAE"
            }
        }),
    );
    nodes.insert(
        "19".to_string(),
        json!({
            "inputs": {
                "vae_name": hw_config.audio_vae_filename
            },
            "class_type": "VAELoader",
            "_meta": {
                "title": "Load MiniMax Audio VAE"
            }
        }),
    );

    let effective_loras = filter_video_loras(selected_loras, &hw_config.unet_filename);
    nodes.insert(
        "18".to_string(),
        build_power_lora_loader_video("7", "8", &effective_loras),
    );

    let clean_prompt = prompt.trim();
    let pos_text = if clean_prompt.is_empty() {
        DEFAULT_VIDEO_FALLBACK_PROMPT
    } else {
        clean_prompt
    };
    nodes.insert(
        "4".to_string(),
        json!({
            "inputs": {
                "text": pos_text,
                "clip": ["18", 1]
            },
            "class_type": "CLIPTextEncode",
            "_meta": {
                "title": "Positive Video Prompt"
            }
        }),
    );

    let neg_text = negative_prompt
        .map(|s| s.trim())
        .filter(|s| !s.is_empty())
        .unwrap_or(DEFAULT_VIDEO_NEGATIVE_PROMPT);
    nodes.insert(
        "5".to_string(),
        json!({
            "inputs": {
                "text": neg_text,
                "clip": ["18", 1]
            },
            "class_type": "CLIPTextEncode",
            "_meta": {
                "title": "Negative Video Prompt"
            }
        }),
    );
}

/// Attaches core loaders + optional Power LoRA Loader + optional CodecOPSD (BlockSparseAttention + CodecOPSDLoRA)
/// OR optional Lakonik/pi-H3 adapter (disables Pika LoRA and Sol-Attn, places user LoRAs before `Load LakonLab Adapter`)
/// + MiniMaxH3SigmaShift.
/// Returns `(model_after_shift_id, clip_node_id, clip_slot_idx)`.
fn attach_native_h3_core_with_codecopsd(
    nodes: &mut Map<String, Value>,
    hw_config: &VideoHardwareConfig,
    selected_loras: &[LoraSlot],
    codecopsd_mode: Option<&str>,
    pika_turbo_lora: Option<&str>,
) -> (String, String, u32) {
    attach_native_h3_core_full(
        nodes,
        hw_config,
        selected_loras,
        codecopsd_mode,
        pika_turbo_lora,
        None,
    )
}

fn attach_native_h3_core_full(
    nodes: &mut Map<String, Value>,
    hw_config: &VideoHardwareConfig,
    selected_loras: &[LoraSlot],
    codecopsd_mode: Option<&str>,
    pika_turbo_lora: Option<&str>,
    pih3_adapter: Option<&str>,
) -> (String, String, u32) {
    let baked_turbo = is_baked_turbo_unet(&hw_config.unet_filename);
    let pih3_clean = if baked_turbo {
        None
    } else {
        pih3_adapter.map(str::trim).filter(|s| !s.is_empty())
    };
    let is_pih3 = pih3_clean.is_some();

    nodes.insert("7".to_string(), build_video_unet_loader(&hw_config.unet_filename));
    nodes.insert(
        "8".to_string(),
        build_video_clip_loader(
            &hw_config.text_encoder_filename,
            hw_config.text_encoder_offload_cpu,
        ),
    );
    nodes.insert(
        "9".to_string(),
        json!({
            "inputs": {
                "vae_name": hw_config.video_vae_filename
            },
            "class_type": "VAELoader",
            "_meta": {
                "title": "Load Video VAE"
            }
        }),
    );
    nodes.insert(
        "19".to_string(),
        json!({
            "inputs": {
                "vae_name": hw_config.audio_vae_filename
            },
            "class_type": "VAELoader",
            "_meta": {
                "title": "Load Audio VAE"
            }
        }),
    );

    // Optional node "16": Pika Flex Turbo 8-step HD LoRA for Singularity V2/V3
    // Strictly disabled when pi-H3 or any baked-turbo checkpoint (PRISM / TurboFusion / 10Eros Turbo / PikaFlex) is active.
    let base_model_id = if !is_pih3 && !baked_turbo {
        if let Some(pika_lora) = pika_turbo_lora.map(str::trim).filter(|s| !s.is_empty()) {
            nodes.insert(
                "16".to_string(),
                json!({
                    "inputs": {
                        "model": ["7", 0],
                        "lora_name": pika_lora,
                        "strength_model": 1.0
                    },
                    "class_type": "LoraLoaderModelOnly",
                    "_meta": {
                        "title": "Load Pika H3 Flex Turbo 8-Step HD LoRA"
                    }
                }),
            );
            "16"
        } else {
            "7"
        }
    } else {
        "7"
    };

    let effective_loras = filter_video_loras(selected_loras, &hw_config.unet_filename);
    let (mut model_src, clip_src, clip_idx) = if effective_loras.is_empty() {
        (base_model_id.to_string(), "8".to_string(), 0u32)
    } else {
        nodes.insert(
            "18".to_string(),
            build_power_lora_loader_video(base_model_id, "8", &effective_loras),
        );
        ("18".to_string(), "18".to_string(), 1u32)
    };

    // 25: Lakonik/pi-H3 Adapter (attached AFTER user LoRAs per official ComfyUI-piFlow graph)
    if let Some(adapter_name) = pih3_clean {
        nodes.insert(
            "25".to_string(),
            json!({
                "inputs": {
                    "model": [model_src, 0],
                    "adapter_name": adapter_name,
                    "adapter_strength": 1.0
                },
                "class_type": "Load LakonLab Adapter",
                "_meta": {
                    "title": "Load pi-H3 Turbo Adapter"
                }
            }),
        );
        model_src = "25".to_string();
    }

    // 225: ComfyUI v0.44+ native BlockSparseAttention (Sol-Attn) — 1.5x–2x speedup & lower VRAM
    // Disabled in pi-H3 mode (per ComfyUI-piFlow docs, sol-attn degrades pi-H3 quality) and CodecOPSD standard mode.
    let enable_sol_attn = !is_pih3 && codecopsd_mode != Some("standard");
    if enable_sol_attn {
        nodes.insert(
            "225".to_string(),
            json!({
                "inputs": {
                    "model": [model_src, 0],
                    "selection": "sol-attn",
                    "selection.tau": 1.0,
                    "start_percent": 0.0,
                    "end_percent": 1.0,
                    "dense_blocks": "0, 1",
                    "min_tokens": 12288,
                    "extra_tokens": 0,
                    "sink_conditioning": "exact_kv_and_rows",
                    "verbose": false
                },
                "class_type": "BlockSparseAttention",
                "_meta": {
                    "title": "Block Sparse Attention (Sol-Attn)"
                }
            }),
        );
        model_src = "225".to_string();
    }

    if !is_pih3 {
        if let Some(mode) = codecopsd_mode {
            let is_extra = mode == "extra";
            // 226: CodecOPSD LoRA (reference-row LoRA + token pruning wrapper)
            nodes.insert(
                "226".to_string(),
                json!({
                    "inputs": {
                        "model": [model_src, 0],
                        "lora_name": CODECOPSD_REF2VA_LORA,
                        "strength": 1.0,
                        "sage_attention": is_extra
                    },
                    "class_type": "CodecOPSDLoRA",
                    "_meta": {
                        "title": "CodecOPSD Ref2VA LoRA"
                    }
                }),
            );
            model_src = "226".to_string();
        }
    }

    // 20: MiniMaxH3SigmaShift (shift_video = 12, shift_audio = 3)
    nodes.insert(
        "20".to_string(),
        json!({
            "inputs": {
                "model": [model_src, 0],
                "shift_video": 12.0,
                "shift_audio": 3.0
            },
            "class_type": "MiniMaxH3SigmaShift",
            "_meta": {
                "title": "MiniMax H3 Sigma Shift"
            }
        }),
    );

    ("20".to_string(), clip_src, clip_idx)
}

/// Attaches core loaders + optional Power LoRA Loader + optional pi-H3 adapter + MiniMaxH3SigmaShift.
/// Returns `(model_after_shift_id, clip_node_id, clip_slot_idx)`.
fn attach_native_h3_core(
    nodes: &mut Map<String, Value>,
    hw_config: &VideoHardwareConfig,
    selected_loras: &[LoraSlot],
    pika_turbo_lora: Option<&str>,
    pih3_adapter: Option<&str>,
) -> (String, String, u32) {
    attach_native_h3_core_full(nodes, hw_config, selected_loras, None, pika_turbo_lora, pih3_adapter)
}

/// Legacy compatibility helper kept for callers/tests; wires `CreateVideo` + `SaveVideo`.
pub fn attach_video_output(
    nodes: &mut Map<String, Value>,
    images_node_id: &str,
    fps: u32,
    filename_prefix: &str,
    _enable_audio: bool,
    audio_source: Option<(&str, u32)>,
) {
    let mut create_inputs = Map::new();
    create_inputs.insert("images".to_string(), json!([images_node_id, 0]));
    create_inputs.insert("fps".to_string(), json!(fps.max(1) as f64));
    create_inputs.insert("bit_depth".to_string(), json!(8));
    if let Some((audio_node_id, slot)) = audio_source {
        create_inputs.insert("audio".to_string(), json!([audio_node_id, slot]));
    }

    nodes.insert(
        "13".to_string(),
        json!({
            "inputs": create_inputs,
            "class_type": "CreateVideo",
            "_meta": {
                "title": "Create Video"
            }
        }),
    );
    nodes.insert(
        "50".to_string(),
        json!({
            "inputs": {
                "video": ["13", 0],
                "filename_prefix": filename_prefix,
                "format": "auto",
                "codec": "auto"
            },
            "class_type": "SaveVideo",
            "_meta": {
                "title": "Save Video (MP4)"
            }
        }),
    );
}

/// Attaches `BasicGuider` (when cfg <= 1.05) or `CFGGuider`, `RandomNoise`,
/// `BasicScheduler`, `KSamplerSelect`, `SamplerCustomAdvanced`, `VAEDecode`,
/// `VAEDecodeAudio`, `CreateVideo`, and `SaveVideo`.
fn attach_native_h3_sampling_and_output(
    nodes: &mut Map<String, Value>,
    params: &CommonVideoParams,
    model_id: &str,
    clip_id: &str,
    clip_slot: u32,
    cond_node_id: &str,
    filename_prefix: &str,
    allow_pih3: bool,
) {
    let is_pih3 = allow_pih3
        && nodes.contains_key("25")
        && !is_baked_turbo_unet(&params.model_filename)
        && params
            .pih3_adapter_path
            .as_deref()
            .map(str::trim)
            .filter(|s| !s.is_empty())
            .is_some();

    // 21: Guider (pi-H3 always uses BasicGuider at CFG 1.0; standard H3 uses CFGGuider when CFG > 1.05)
    if !is_pih3 && params.cfg > 1.05 {
        let neg_text = params
            .negative_prompt
            .as_deref()
            .map(|s| s.trim())
            .filter(|s| !s.is_empty())
            .unwrap_or(DEFAULT_VIDEO_NEGATIVE_PROMPT);
        nodes.insert(
            "5".to_string(),
            json!({
                "inputs": {
                    "text": neg_text,
                    "clip": [clip_id, clip_slot]
                },
                "class_type": "CLIPTextEncode",
                "_meta": {
                    "title": "Negative Video Prompt"
                }
            }),
        );
        nodes.insert(
            "21".to_string(),
            json!({
                "inputs": {
                    "model": [model_id, 0],
                    "positive": [cond_node_id, 0],
                    "negative": ["5", 0],
                    "cfg": params.cfg
                },
                "class_type": "CFGGuider",
                "_meta": {
                    "title": "CFG Guider"
                }
            }),
        );
    } else {
        nodes.insert(
            "21".to_string(),
            json!({
                "inputs": {
                    "model": [model_id, 0],
                    "conditioning": [cond_node_id, 0]
                },
                "class_type": "BasicGuider",
                "_meta": {
                    "title": "Basic Guider"
                }
            }),
        );
    }

    // 22: RandomNoise
    nodes.insert(
        "22".to_string(),
        json!({
            "inputs": {
                "noise_seed": params.seed
            },
            "class_type": "RandomNoise",
            "_meta": {
                "title": "Random Noise"
            }
        }),
    );

    // 23: Scheduler (pi-Flow Scheduler for pi-H3 2/4 steps; ManualSigmas for Pika 6-step LCM; BasicScheduler otherwise)
    let is_pika_6step_lcm = !is_pih3
        && params
            .pika_turbo_lora_path
            .as_deref()
            .is_some_and(|s| !s.trim().is_empty())
        && params.steps == 6;

    if is_pih3 {
        let pi_steps = if params.steps <= 2 { 2 } else { 4 };
        nodes.insert(
            "23".to_string(),
            json!({
                "inputs": {
                    "model": [model_id, 0],
                    "steps": pi_steps,
                    "min_raw_t": 0.0,
                    "max_raw_t": 1.0,
                    "final_step_size_scale": 0.5
                },
                "class_type": "pi-Flow Scheduler",
                "_meta": {
                    "title": "pi-H3 Scheduler"
                }
            }),
        );
    } else if is_pika_6step_lcm {
        nodes.insert(
            "23".to_string(),
            json!({
                "inputs": {
                    "sigmas": "1.0, 0.972973, 0.923077, 0.8, 0.571429, 0.333333, 0.0"
                },
                "class_type": "ManualSigmas",
                "_meta": {
                    "title": "Pika Flex 6-Step LCM Sigmas"
                }
            }),
        );
    } else {
        let steps = params.steps.clamp(4, 30);
        nodes.insert(
            "23".to_string(),
            json!({
                "inputs": {
                    "model": [model_id, 0],
                    "scheduler": safe_scheduler_name(&params.scheduler),
                    "steps": steps,
                    "denoise": 1.0
                },
                "class_type": "BasicScheduler",
                "_meta": {
                    "title": "Video Scheduler"
                }
            }),
        );
    }

    // 24: KSamplerSelect (pi-H3 -> euler; Pika 6-step -> lcm; Base >= 16 steps -> res_multistep)
    let sampler_name = if is_pih3 {
        "euler"
    } else if is_pika_6step_lcm {
        "lcm"
    } else if params.steps >= 16
        && (params.sampler.trim().is_empty() || params.sampler.trim() == "euler")
    {
        "res_multistep"
    } else if params.sampler.trim().is_empty() {
        "euler"
    } else {
        params.sampler.trim()
    };
    nodes.insert(
        "24".to_string(),
        json!({
            "inputs": {
                "sampler_name": sampler_name
            },
            "class_type": "KSamplerSelect",
            "_meta": {
                "title": "Sampler Select"
            }
        }),
    );

    // 11: SamplerCustomAdvanced (uses joint AV latent from slot 1 of MiniMaxH3ImageToVideo / ReferenceToVideo)
    nodes.insert(
        "11".to_string(),
        json!({
            "inputs": {
                "noise": ["22", 0],
                "guider": ["21", 0],
                "sampler": ["24", 0],
                "sigmas": ["23", 0],
                "latent_image": [cond_node_id, 1]
            },
            "class_type": "SamplerCustomAdvanced",
            "_meta": {
                "title": "Sampler Custom Advanced"
            }
        }),
    );

    // 12: Video Decode (DWD Decode on output slot 0 for pi-H3 DWD; standard VAEDecode on denoised_output slot 1 otherwise)
    if is_pih3 && params.pih3_use_dwd {
        nodes.insert(
            "12".to_string(),
            json!({
                "inputs": {
                    "samples": ["11", 0]
                },
                "class_type": "DWD Decode",
                "_meta": {
                    "title": "pi-H3 DWD Decode"
                }
            }),
        );
    } else {
        nodes.insert(
            "12".to_string(),
            json!({
                "inputs": {
                    "samples": ["11", 1],
                    "vae": ["9", 0]
                },
                "class_type": "VAEDecode",
                "_meta": {
                    "title": "Video VAE Decode"
                }
            }),
        );
    }

    // 14: Optional Audio VAEDecodeAudio + 14a: AudioAdjustVolume (-4 dB headroom to prevent AAC peak clipping)
    let audio_src = if params.enable_audio {
        let audio_sample_slot = if is_pih3 { 0 } else { 1 };
        nodes.insert(
            "14".to_string(),
            json!({
                "inputs": {
                    "samples": ["11", audio_sample_slot],
                    "vae": ["19", 0]
                },
                "class_type": "VAEDecodeAudio",
                "_meta": {
                    "title": "Audio VAE Decode"
                }
            }),
        );
        nodes.insert(
            "14a".to_string(),
            json!({
                "inputs": {
                    "audio": ["14", 0],
                    "volume": -4
                },
                "class_type": "AudioAdjustVolume",
                "_meta": {
                    "title": "Anti-Clipping Headroom (-4 dB)"
                }
            }),
        );
        Some(("14a", 0u32))
    } else {
        None
    };

    // 13 & 50: CreateVideo + SaveVideo (native ComfyUI v0.47.1 MP4/H.264 output)
    let final_images_id = attach_video_upscaler(nodes, "12", params);
    attach_video_output(nodes, &final_images_id, 24, filename_prefix, params.enable_audio, audio_src);
}

fn align_8(dim: u32) -> u32 {
    (((dim + 4) / 8) * 8).max(64)
}

fn compute_video_fullhd_dims(
    src_w: u32,
    src_h: u32,
    target_w_opt: Option<u32>,
    target_h_opt: Option<u32>,
) -> (u32, u32) {
    if let (Some(w), Some(h)) = (target_w_opt, target_h_opt) {
        if w >= 64 && h >= 64 {
            return (align_8(w), align_8(h));
        }
    }
    let w = src_w.max(32) as f64;
    let h = src_h.max(32) as f64;
    let ratio = w / h;
    if (ratio - 1.0).abs() < 0.08 {
        return (1440, 1440);
    }
    if ratio > 1.0 {
        let target_h = 1080u32;
        let target_w = align_8((1080.0 * ratio).round() as u32).max(1080);
        (target_w, target_h)
    } else {
        let target_w = 1080u32;
        let target_h = align_8((1080.0 / ratio).round() as u32).max(1080);
        (target_w, target_h)
    }
}

/// Optional FullHD upscaling stage after Video VAE Decode (`"fast"`, `"quality"`, `"rtx_vsr"`).
/// Returns the node ID producing the final `IMAGE` batch.
fn attach_video_upscaler(
    nodes: &mut Map<String, Value>,
    images_node_id: &str,
    params: &CommonVideoParams,
) -> String {
    if !params.enable_upscaler {
        return images_node_id.to_string();
    }

    let (target_w, target_h) = compute_video_fullhd_dims(
        params.width,
        params.height,
        params.target_width,
        params.target_height,
    );
    let mode = params
        .upscale_mode
        .as_deref()
        .map(str::trim)
        .unwrap_or("fast");

    if mode == "rtx_vsr" {
        nodes.insert(
            "60".to_string(),
            json!({
                "inputs": {
                    "images": [images_node_id, 0],
                    "resize_type": "target dimensions",
                    "resize_type.width": target_w,
                    "resize_type.height": target_h,
                    "quality": "ULTRA",
                    "strength": 1.0,
                    "image_encoding": "8-bit RGB"
                },
                "class_type": "RTXVideoSuperResolution",
                "_meta": { "title": "NVIDIA RTX Video Super Resolution (FullHD)" }
            }),
        );
        return "60".to_string();
    }

    if mode == "quality" {
        if let Some(sv_unet) = params
            .seedvr2_unet
            .as_deref()
            .map(str::trim)
            .filter(|s| !s.is_empty())
        {
            nodes.insert(
                "70".to_string(),
                json!({
                    "inputs": {
                        "image": [images_node_id, 0],
                        "upscale_method": "lanczos",
                        "width": target_w,
                        "height": target_h,
                        "crop": "center"
                    },
                    "class_type": "ImageScale",
                    "_meta": { "title": "Scale Video Frames (SeedVR2 FullHD Target)" }
                }),
            );
            nodes.insert(
                "71".to_string(),
                json!({
                    "inputs": {
                        "resized_images": ["70", 0]
                    },
                    "class_type": "SeedVR2Preprocess",
                    "_meta": { "title": "Pre-Process SeedVR2 Video" }
                }),
            );
            nodes.insert(
                "72".to_string(),
                json!({
                    "inputs": {
                        "vae_name": crate::workflows_image::SEEDVR2_VAE_MODEL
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
                        "tile_size": 1024,
                        "overlap": 256,
                        "temporal_size": 64,
                        "temporal_overlap": 8
                    },
                    "class_type": "VAEEncodeTiled",
                    "_meta": { "title": "VAE Encode Tiled (SeedVR2 Video)" }
                }),
            );
            nodes.insert(
                "75".to_string(),
                json!({
                    "inputs": {
                        "latent": ["74", 0],
                        "temporal_overlap": 8,
                        "chunking_mode": "auto"
                    },
                    "class_type": "SeedVR2TemporalChunk",
                    "_meta": { "title": "Split SeedVR2 Video Latent (Auto VRAM)" }
                }),
            );
            nodes.insert(
                "76".to_string(),
                json!({
                    "inputs": {
                        "model": ["73", 0],
                        "vae_conditioning": ["75", 0]
                    },
                    "class_type": "SeedVR2Conditioning",
                    "_meta": { "title": "Apply SeedVR2 Conditioning" }
                }),
            );
            nodes.insert(
                "77".to_string(),
                json!({
                    "inputs": {
                        "seed": params.seed.saturating_add(1),
                        "steps": 1,
                        "cfg": 1.0,
                        "sampler_name": "euler",
                        "scheduler": "simple",
                        "denoise": 1.0,
                        "model": ["73", 0],
                        "positive": ["76", 0],
                        "negative": ["76", 1],
                        "latent_image": ["75", 0]
                    },
                    "class_type": "KSampler",
                    "_meta": { "title": "SeedVR2 Video Restoration Pass" }
                }),
            );
            nodes.insert(
                "78".to_string(),
                json!({
                    "inputs": {
                        "latents": ["77", 0],
                        "temporal_overlap": ["75", 1]
                    },
                    "class_type": "SeedVR2TemporalMerge",
                    "_meta": { "title": "Merge SeedVR2 Video Latents" }
                }),
            );
            nodes.insert(
                "79".to_string(),
                json!({
                    "inputs": {
                        "samples": ["78", 0],
                        "vae": ["72", 0],
                        "tile_size": 1024,
                        "overlap": 256,
                        "temporal_size": 64,
                        "temporal_overlap": 8
                    },
                    "class_type": "VAEDecodeTiled",
                    "_meta": { "title": "VAE Decode Tiled (SeedVR2 Video)" }
                }),
            );
            nodes.insert(
                "80".to_string(),
                json!({
                    "inputs": {
                        "images": ["79", 0],
                        "original_resized_images": ["70", 0],
                        "color_correction_method": "lab"
                    },
                    "class_type": "SeedVR2PostProcessing",
                    "_meta": { "title": "Post-Process SeedVR2 Video" }
                }),
            );
            return "80".to_string();
        }
    }

    // Default / "fast": 4xNomos (or fallback RealESRGAN) + resize to exact FullHD dimensions
    let upscaler_model = params
        .upscaler_model_name
        .as_deref()
        .map(str::trim)
        .filter(|s| !s.is_empty())
        .unwrap_or(crate::workflows_image::DEFAULT_UPSCALE_MODEL);
    nodes.insert(
        "60".to_string(),
        json!({
            "inputs": {
                "model_name": upscaler_model
            },
            "class_type": "UpscaleModelLoader",
            "_meta": { "title": "Load Fast Video Upscaler (4xNomos)" }
        }),
    );
    nodes.insert(
        "61".to_string(),
        json!({
            "inputs": {
                "upscale_model": ["60", 0],
                "image": [images_node_id, 0]
            },
            "class_type": "ImageUpscaleWithModel",
            "_meta": { "title": "Fast AI Upscale Frames" }
        }),
    );
    nodes.insert(
        "62".to_string(),
        json!({
            "inputs": {
                "image": ["61", 0],
                "upscale_method": "lanczos",
                "width": target_w,
                "height": target_h,
                "crop": "center"
            },
            "class_type": "ImageScale",
            "_meta": { "title": "Scale to FullHD Target" }
        }),
    );
    "62".to_string()
}

/// Parameters for standalone video upscaling (from Gallery or Studio result preview).
#[derive(Debug, Clone)]
pub struct StandaloneVideoUpscaleParams {
    pub input_video_filename: String,
    /// `"rtx_vsr"`, `"fast"` (4xNomos), or `"quality"` (SeedVR2 Video)
    pub method: String,
    /// `"fullhd"` (short side 1080p / 1440 square) or `"2x"` (exact 2× up to cap)
    pub target_preset: String,
    pub src_width: u32,
    pub src_height: u32,
    pub fps: f64,
    pub has_audio: bool,
    pub upscaler_model_name: Option<String>,
    pub seedvr2_unet: Option<String>,
    pub max_long_side: Option<u32>,
    pub seed: i64,
}

/// Computes target `(width, height)` for standalone video upscaling, aligned to multiples of 8.
pub fn compute_standalone_video_upscale_dims(
    src_w: u32,
    src_h: u32,
    target_preset: &str,
    max_long_side: Option<u32>,
) -> (u32, u32) {
    let w = src_w.max(64);
    let h = src_h.max(64);
    let preset = target_preset.trim().to_ascii_lowercase();

    let (mut tw, mut th) = if preset == "2x" {
        (w.saturating_mul(2), h.saturating_mul(2))
    } else {
        let (fhd_w, fhd_h) = compute_video_fullhd_dims(w, h, None, None);
        // Never downscale if source is already larger than FullHD
        if w >= fhd_w && h >= fhd_h {
            (w, h)
        } else {
            (fhd_w, fhd_h)
        }
    };

    if let Some(cap) = max_long_side {
        let cap = cap.max(256);
        let long_side = tw.max(th);
        if long_side > cap {
            let ratio = cap as f64 / long_side as f64;
            tw = ((tw as f64) * ratio).round() as u32;
            th = ((th as f64) * ratio).round() as u32;
        }
    }

    (align_8(tw), align_8(th))
}

/// Builds a standalone ComfyUI video upscaling workflow:
/// `LoadVideo ("1")` -> `GetVideoComponents ("2")` -> `attach_video_upscaler` (`RTX VSR` / `4xNomos` / `SeedVR2`)
/// -> `CreateVideo ("13")` (preserving original FPS & audio track) -> `SaveVideo ("50")`.
pub fn build_standalone_video_upscale_workflow(
    params: &StandaloneVideoUpscaleParams,
) -> (Value, u32, u32) {
    let (target_w, target_h) = compute_standalone_video_upscale_dims(
        params.src_width,
        params.src_height,
        &params.target_preset,
        params.max_long_side,
    );

    let mut nodes = Map::new();

    // 1: Load source video
    nodes.insert(
        "1".to_string(),
        json!({
            "inputs": {
                "file": params.input_video_filename.trim()
            },
            "class_type": "LoadVideo",
            "_meta": {
                "title": "Load Source Video"
            }
        }),
    );

    // 2: Split into frames [0], audio [1], fps [2]
    nodes.insert(
        "2".to_string(),
        json!({
            "inputs": {
                "video": ["1", 0]
            },
            "class_type": "GetVideoComponents",
            "_meta": {
                "title": "Extract Video Frames & Audio"
            }
        }),
    );

    let normalized_method = match params.method.trim().to_ascii_lowercase().as_str() {
        "rtx_vsr" | "rtx" => "rtx_vsr",
        "quality" | "seedvr2" => "quality",
        _ => "fast",
    };

    let helper_params = CommonVideoParams {
        width: params.src_width.max(64),
        height: params.src_height.max(64),
        seed: params.seed,
        enable_upscaler: true,
        upscale_mode: Some(normalized_method.to_string()),
        target_width: Some(target_w),
        target_height: Some(target_h),
        upscaler_model_name: params.upscaler_model_name.clone(),
        seedvr2_unet: params.seedvr2_unet.clone(),
        ..Default::default()
    };

    let final_images_id = attach_video_upscaler(&mut nodes, "2", &helper_params);

    let fps_val = if params.fps.is_finite() && params.fps > 1.0 && params.fps <= 240.0 {
        params.fps
    } else {
        24.0
    };

    let mut create_inputs = Map::new();
    create_inputs.insert("images".to_string(), json!([final_images_id, 0]));
    create_inputs.insert("fps".to_string(), json!(fps_val));
    create_inputs.insert("bit_depth".to_string(), json!(8));
    if params.has_audio {
        create_inputs.insert("audio".to_string(), json!(["2", 1]));
    }

    nodes.insert(
        "13".to_string(),
        json!({
            "inputs": create_inputs,
            "class_type": "CreateVideo",
            "_meta": {
                "title": "Create Upscaled Video"
            }
        }),
    );

    let method_tag = match normalized_method {
        "rtx_vsr" => "RTX",
        "quality" => "SeedVR2",
        _ => "Nomos",
    };
    let filename_prefix = format!("XAXiX_Upscale_Video_{method_tag}");

    nodes.insert(
        "50".to_string(),
        json!({
            "inputs": {
                "video": ["13", 0],
                "filename_prefix": filename_prefix,
                "format": "auto",
                "codec": "auto"
            },
            "class_type": "SaveVideo",
            "_meta": {
                "title": "Save Upscaled Video (MP4)"
            }
        }),
    );

    (Value::Object(nodes), target_w, target_h)
}

/// Parameters for Open-H3-Regenerate-2K («Ремастер 2K») workflow.
/// Completely isolated from T2V/I2V/FL2VA/Ref2VA and pixel video upscalers.
#[derive(Debug, Clone)]
pub struct Regenerate2kParams {
    pub input_video_filename: String,
    pub hw_config: VideoHardwareConfig,
    /// Relative path to `minimax_h3_open_regenerate_2k_r128_bf16.safetensors` inside `loras/`
    pub regenerate_lora_path: String,
    /// Target resolution preset: `"1080p"` or `"2k"`
    pub target_resolution: String,
    /// Detail preset: `"gentle"` (2 steps, release 0.7), `"balanced"` (3 steps, shift-6 0.8), `"max_detail"` (3 steps, release 0.909)
    pub detail_preset: String,
    /// Optional scene description prompt (auto-filled from sidecar/MP4 metadata or fallback)
    pub prompt: String,
    /// Preserve original audio track from input video
    pub preserve_audio: bool,
    /// Whether the probed input video actually has an audio stream
    pub has_audio: bool,
    /// Source video width & height (used to compute output portrait/landscape dimensions)
    pub src_width: u32,
    pub src_height: u32,
    /// Whether source was generated by MiniMax H3 (uses `"768p (1344x768)"` draft prep vs `"576p (1024x576)"` for external videos)
    pub is_h3_draft: bool,
    /// Use smaller VAE decode tiles (`512/128`) on <= 12 GB VRAM GPUs
    pub low_vram_tiling: bool,
    pub seed: i64,
    /// Optional SaveVideo filename prefix (defaults to `"XAXiX_Remaster_2K"`)
    pub filename_prefix: Option<String>,
}

/// Builds an isolated Open-H3-Regenerate-2K workflow using Apache-2.0/MIT nodes:
/// `LoadVideo ("260")` -> `GetVideoComponents ("261")` -> `OpenH3RegenPrepareDraft ("262")`
/// -> `VAEEncode ("263")` -> `OpenH3RegenUpscale ("264")` -> `OpenH3RegenRefineLatent ("265")`
/// -> `LoraLoaderModelOnly ("266", Rank-128 BF16, NO Pika / NO CodecOPSD)`
/// -> `OpenH3RegenSigmas ("267")` -> `SamplerCustomAdvanced ("11", Euler CFG 1.0)`
/// -> `VAEDecodeTiled ("271", standard MiniMax H3 Video VAE)`
/// -> `OpenH3RegenFinish ("272")` -> `CreateVideo ("13")` -> `SaveVideo ("50", "XAXiX_Remaster_2K")`.
pub fn build_regenerate_2k_workflow(params: &Regenerate2kParams) -> (Value, u32, u32) {
    let mut nodes = Map::new();

    let is_portrait = params.src_height > params.src_width;
    let is_2k = params.target_resolution.trim().eq_ignore_ascii_case("2k");
    let resolution_label = if is_2k {
        "2k (2560x1440)"
    } else {
        "1080p (1920x1080)"
    };
    let (out_w, out_h) = match (is_2k, is_portrait) {
        (true, false) => (2560, 1440),
        (true, true) => (1440, 2560),
        (false, false) => (1920, 1080),
        (false, true) => (1080, 1920),
    };

    let (steps, start_sigma): (u32, f64) = match params.detail_preset.trim().to_ascii_lowercase().as_str() {
        "gentle" => (2, 0.0),      // Official 2-step release grid: 0.7 -> 0.494 -> 0
        "max_detail" => (3, 0.0),  // Official 3-step release grid: 0.909375 -> 0.857 -> 0.667 -> 0
        _ => (3, 0.8),             // Balanced 3-step shift-6 grid: 0.8 -> 0.686 -> 0.48 -> 0
    };

    let draft_size = if params.is_h3_draft {
        "768p (1344x768)"
    } else {
        "576p (1024x576)"
    };

    let prompt_text = {
        let trimmed = params.prompt.trim();
        if trimmed.is_empty() {
            "High-resolution cinematic live-action video with sharp natural textures, crisp facial details, realistic lighting, and clean film grain."
        } else {
            trimmed
        }
    };

    // Base MiniMax H3 loaders (clean Singularity V2 UNet, NO Pika Turbo LoRA, NO CodecOPSD)
    nodes.insert("7".to_string(), build_video_unet_loader(&params.hw_config.unet_filename));
    nodes.insert(
        "8".to_string(),
        build_video_clip_loader(
            &params.hw_config.text_encoder_filename,
            params.hw_config.text_encoder_offload_cpu,
        ),
    );
    nodes.insert(
        "9".to_string(),
        json!({
            "inputs": {
                "vae_name": params.hw_config.video_vae_filename
            },
            "class_type": "VAELoader",
            "_meta": {
                "title": "Load MiniMax Video VAE"
            }
        }),
    );
    nodes.insert(
        "19".to_string(),
        json!({
            "inputs": {
                "vae_name": params.hw_config.audio_vae_filename
            },
            "class_type": "VAELoader",
            "_meta": {
                "title": "Load MiniMax Audio VAE"
            }
        }),
    );

    // Positive & Negative text conditioning (CFG 1.0)
    nodes.insert(
        "4".to_string(),
        json!({
            "inputs": {
                "text": prompt_text,
                "clip": ["8", 0]
            },
            "class_type": "CLIPTextEncode",
            "_meta": {
                "title": "Prompt (Regenerate 2K)"
            }
        }),
    );
    nodes.insert(
        "5".to_string(),
        json!({
            "inputs": {
                "text": "",
                "clip": ["8", 0]
            },
            "class_type": "CLIPTextEncode",
            "_meta": {
                "title": "Empty Negative (CFG 1.0)"
            }
        }),
    );

    // 260: Load source video
    nodes.insert(
        "260".to_string(),
        json!({
            "inputs": {
                "file": params.input_video_filename.trim()
            },
            "class_type": "LoadVideo",
            "_meta": {
                "title": "Load Source Video (Remaster 2K)"
            }
        }),
    );

    // 261: Split video into frames [0], audio [1], fps [2]
    nodes.insert(
        "261".to_string(),
        json!({
            "inputs": {
                "video": ["260", 0]
            },
            "class_type": "GetVideoComponents",
            "_meta": {
                "title": "Get Video Components (Remaster 2K)"
            }
        }),
    );

    // 262: Prepare draft frames (resample to 24fps, cover-crop, align to 17k+5)
    nodes.insert(
        "262".to_string(),
        json!({
            "inputs": {
                "images": ["261", 0],
                "size": draft_size,
                "max_frames": 0,
                "source_fps": ["261", 2]
            },
            "class_type": "OpenH3RegenPrepareDraft",
            "_meta": {
                "title": "Prepare Draft Frames (Open-H3 Regenerate)"
            }
        }),
    );

    // 263: Encode draft frames into H3 video latent
    nodes.insert(
        "263".to_string(),
        json!({
            "inputs": {
                "pixels": ["262", 0],
                "vae": ["9", 0]
            },
            "class_type": "VAEEncode",
            "_meta": {
                "title": "VAE Encode Draft (Remaster 2K)"
            }
        }),
    );

    // 264: 3D-Conv Latent Upscale directly to 1080p / 2K grid (with temporal_chunking for VRAM safety)
    nodes.insert(
        "264".to_string(),
        json!({
            "inputs": {
                "latent": ["263", 0],
                "model_name": REGENERATE_2K_LATENT_UPSCALER,
                "resolution": resolution_label,
                "precision": "bf16",
                "temporal_chunking": true
            },
            "class_type": "OpenH3RegenUpscale",
            "_meta": {
                "title": "3D Latent Upscale (Open-H3 Regenerate)"
            }
        }),
    );

    // 265: Build H3 AV refine latent (pass real draft audio when available so lip-sync & facial motion stay alive)
    let mut refine_inputs = Map::new();
    refine_inputs.insert("latent".to_string(), json!(["264", 0]));
    refine_inputs.insert("audio_vae".to_string(), json!(["19", 0]));
    if params.has_audio {
        refine_inputs.insert("audio_mode".to_string(), json!("draft audio (AUDIO input)"));
        refine_inputs.insert("audio".to_string(), json!(["261", 1]));
    } else {
        refine_inputs.insert("audio_mode".to_string(), json!("silence (reference)"));
    }
    nodes.insert(
        "265".to_string(),
        json!({
            "inputs": refine_inputs,
            "class_type": "OpenH3RegenRefineLatent",
            "_meta": {
                "title": "Build Refine AV Latent (Open-H3 Regenerate)"
            }
        }),
    );

    // 266: Native ComfyUI Rank-128 BF16 Regenerate-2K LoRA (merged refiner + LightX2V Turbo + LMS Sharp)
    nodes.insert(
        "266".to_string(),
        json!({
            "inputs": {
                "model": ["7", 0],
                "lora_name": params.regenerate_lora_path,
                "strength_model": 1.0
            },
            "class_type": "LoraLoaderModelOnly",
            "_meta": {
                "title": "Load Open-H3-Regenerate-2K LoRA (r128)"
            }
        }),
    );

    // 267: Official NVlabs Open-H3-Regenerate sigmas
    nodes.insert(
        "267".to_string(),
        json!({
            "inputs": {
                "steps": steps,
                "start_sigma": start_sigma
            },
            "class_type": "OpenH3RegenSigmas",
            "_meta": {
                "title": "Open-H3 Regenerate Sigmas"
            }
        }),
    );

    // 273: Native ComfyUI BlockSparseAttention (Sol-Attn, NVlabs Open-H3-Regenerate-2K speed + VRAM boost)
    nodes.insert(
        "273".to_string(),
        json!({
            "inputs": {
                "model": ["266", 0],
                "selection": "sol-attn",
                "selection.tau": 1.0,
                "start_percent": 0.0,
                "end_percent": 1.0,
                "dense_blocks": "0, 1",
                "min_tokens": 12288,
                "extra_tokens": 0,
                "sink_conditioning": "exact_kv_and_rows",
                "verbose": false
            },
            "class_type": "BlockSparseAttention",
            "_meta": {
                "title": "Block Sparse Attention (Sol-Attn)"
            }
        }),
    );

    // 268: CFGGuider (CFG = 1.0)
    nodes.insert(
        "268".to_string(),
        json!({
            "inputs": {
                "model": ["273", 0],
                "positive": ["4", 0],
                "negative": ["5", 0],
                "cfg": 1.0
            },
            "class_type": "CFGGuider",
            "_meta": {
                "title": "CFGGuider (CFG 1.0)"
            }
        }),
    );

    // 269: RandomNoise
    nodes.insert(
        "269".to_string(),
        json!({
            "inputs": {
                "noise_seed": params.seed
            },
            "class_type": "RandomNoise",
            "_meta": {
                "title": "RandomNoise (Remaster 2K)"
            }
        }),
    );

    // 270: Euler sampler
    nodes.insert(
        "270".to_string(),
        json!({
            "inputs": {
                "sampler_name": "euler"
            },
            "class_type": "KSamplerSelect",
            "_meta": {
                "title": "KSamplerSelect (Euler)"
            }
        }),
    );

    // 11: SamplerCustomAdvanced (standard node ID "11" for live step progress reporting)
    nodes.insert(
        "11".to_string(),
        json!({
            "inputs": {
                "noise": ["269", 0],
                "guider": ["268", 0],
                "sampler": ["270", 0],
                "sigmas": ["267", 0],
                "latent_image": ["265", 0]
            },
            "class_type": "SamplerCustomAdvanced",
            "_meta": {
                "title": "Regenerate 2K Refine Sampler"
            }
        }),
    );

    // 271: Tiled Video VAE Decode (uses standard MiniMax H3 Video VAE, no 6.5GB Fast VAE needed)
    let (tile_size, overlap) = if params.low_vram_tiling {
        (512, 128)
    } else {
        (1024, 256)
    };
    nodes.insert(
        "271".to_string(),
        json!({
            "inputs": {
                "samples": ["11", 1],
                "vae": ["9", 0],
                "tile_size": tile_size,
                "overlap": overlap,
                "temporal_size": 64,
                "temporal_overlap": 8
            },
            "class_type": "VAEDecodeTiled",
            "_meta": {
                "title": "VAE Decode Tiled (Remaster 2K)"
            }
        }),
    );

    // 272: Trim padded frames, crop 1088->1080, optionally mux original audio
    let attach_audio = params.preserve_audio && params.has_audio;
    let mut finish_inputs = Map::new();
    finish_inputs.insert("images".to_string(), json!(["271", 0]));
    finish_inputs.insert("frame_count".to_string(), json!(["262", 1]));
    finish_inputs.insert(
        "crop".to_string(),
        json!("auto (1088 -> 1080, 2176 -> 2160)"),
    );
    if attach_audio {
        finish_inputs.insert("audio".to_string(), json!(["261", 1]));
    }
    nodes.insert(
        "272".to_string(),
        json!({
            "inputs": finish_inputs,
            "class_type": "OpenH3RegenFinish",
            "_meta": {
                "title": "Finish Frames & Audio (Open-H3 Regenerate)"
            }
        }),
    );

    // 13: CreateVideo (24 fps)
    let mut create_inputs = Map::new();
    create_inputs.insert("images".to_string(), json!(["272", 0]));
    create_inputs.insert("fps".to_string(), json!(24.0));
    create_inputs.insert("bit_depth".to_string(), json!(8));
    if attach_audio {
        create_inputs.insert("audio".to_string(), json!(["272", 1]));
    }
    nodes.insert(
        "13".to_string(),
        json!({
            "inputs": create_inputs,
            "class_type": "CreateVideo",
            "_meta": {
                "title": "Create Remastered Video"
            }
        }),
    );

    // 50: SaveVideo (MP4/H.264)
    let filename_prefix = params
        .filename_prefix
        .as_deref()
        .map(str::trim)
        .filter(|s| !s.is_empty())
        .unwrap_or("XAXiX_Remaster_2K");
    nodes.insert(
        "50".to_string(),
        json!({
            "inputs": {
                "video": ["13", 0],
                "filename_prefix": filename_prefix,
                "format": "auto",
                "codec": "auto"
            },
            "class_type": "SaveVideo",
            "_meta": {
                "title": "Save Remastered Video (MP4)"
            }
        }),
    );

    (Value::Object(nodes), out_w, out_h)
}

/// Extended SAM 3.1 + nodesai-swap mask controls shared by both mask preview and full swap.
#[derive(Debug, Clone)]
pub struct CharacterSwapMaskOptions {
    /// Text prompt for SAM 3.1 (default `"person"`, supports `"woman"`, `"man"`, `"dog"`, etc.)
    pub target_prompt: String,
    /// Number of people/objects to track (`1..=16`, or `0` = all detected in frame)
    pub people: u32,
    /// Temporal hold frames to prevent mask flicker on brief occlusions (`0..=24`, default `2`)
    pub hold_frames: u32,
    /// Optional extra object prompt (`Some("hand")`, `Some("shoes")`, `None` = disabled)
    pub extra_prompt: Option<String>,
    /// Optional positive point prompts JSON for SAM3_Detect: `[{"x": int, "y": int}, ...]`
    pub positive_coords_json: Option<String>,
    /// Optional negative point prompts JSON for SAM3_Detect: `[{"x": int, "y": int}, ...]`
    pub negative_coords_json: Option<String>,
    /// Optional uploaded eraser mask PNG (white = exclude from silhouette via `MaskComposite: subtract`)
    pub exclude_mask_filename: Option<String>,
}

impl Default for CharacterSwapMaskOptions {
    fn default() -> Self {
        Self {
            target_prompt: "person".to_string(),
            people: 1,
            hold_frames: 2,
            extra_prompt: Some("hand".to_string()),
            positive_coords_json: None,
            negative_coords_json: None,
            exclude_mask_filename: None,
        }
    }
}

/// Computes exact `(sam_w, sam_h)` seen by `SAM3_Detect` on node `"704"` (`NodesSwapPrepare` -> `ImageScaleToMaxDimension(1008)`),
/// so normalized UI clicks `(0..1, 0..1)` map pixel-accurately to `SAM3_Detect` coordinates.
pub fn compute_sam3_frame_dimensions(src_w: u32, src_h: u32, megapixels: f64) -> (u32, u32) {
    let w = src_w.max(32) as f64;
    let h = src_h.max(32) as f64;
    let mp = megapixels.clamp(0.3, 1.2);
    let scale = (mp * 1_000_000.0 / (w * h)).sqrt().min(1.0);
    let tw = (((w * scale) / 32.0).round() as u32 * 32).max(32);
    let th = (((h * scale) / 32.0).round() as u32 * 32).max(32);
    let largest = tw.max(th);
    if largest <= 1008 {
        (tw, th)
    } else {
        let s2 = 1008.0 / (largest as f64);
        (
            ((tw as f64 * s2).round() as u32).max(16),
            ((th as f64 * s2).round() as u32).max(16),
        )
    }
}

/// Shared SAM 3.1 tracking + optional point-selection + optional eraser exclude mask wiring (`703..710`, `731..737`).
/// Returns `(mannequin_mask_node_id, edit_mask_node_id)`.
fn wire_character_swap_sam3_and_masks(
    nodes: &mut Map<String, Value>,
    thresh: f64,
    headroom: f64,
    opts: &CharacterSwapMaskOptions,
    build_edit_mask: bool,
) -> (String, String) {
    let target_text = {
        let t = opts.target_prompt.trim();
        if t.is_empty() { "person" } else { t }
    };
    let people = opts.people.min(16);
    let hold_frames = opts.hold_frames.min(24);
    let extra_text = opts
        .extra_prompt
        .as_deref()
        .map(str::trim)
        .filter(|s| !s.is_empty());
    let pos_json = opts
        .positive_coords_json
        .as_deref()
        .map(str::trim)
        .filter(|s| !s.is_empty() && *s != "[]");
    let neg_json = opts
        .negative_coords_json
        .as_deref()
        .map(str::trim)
        .filter(|s| !s.is_empty() && *s != "[]");
    let use_point_select = pos_json.is_some() || neg_json.is_some();

    // 703: SAM 3.1 checkpoint (MODEL + built-in sam3_clip)
    nodes.insert(
        "703".to_string(),
        json!({
            "inputs": { "ckpt_name": SAM31_MULTIPLEX_CHECKPOINT },
            "class_type": "CheckpointLoaderSimple",
            "_meta": { "title": "Load SAM 3.1 Multiplex" }
        }),
    );
    // 704: Downscale to <=1008px for fast SAM 3.1 tracking
    nodes.insert(
        "704".to_string(),
        json!({
            "inputs": {
                "image": ["702", 0],
                "upscale_method": "area",
                "largest_size": 1008
            },
            "class_type": "ImageScaleToMaxDimension",
            "_meta": { "title": "Scale for SAM 3.1 (1008px)" }
        }),
    );

    if use_point_select {
        // 731: First frame slice for point-prompted SAM3_Detect
        nodes.insert(
            "731".to_string(),
            json!({
                "inputs": {
                    "image": ["704", 0],
                    "batch_index": 0,
                    "length": 1
                },
                "class_type": "ImageFromBatch",
                "_meta": { "title": "First Frame for Point Select" }
            }),
        );
        // 732: SAM3_Detect with positive/negative point coordinates -> initial_mask
        let mut det_inputs = Map::new();
        det_inputs.insert("model".to_string(), json!(["703", 0]));
        det_inputs.insert("image".to_string(), json!(["731", 0]));
        if let Some(pj) = pos_json {
            det_inputs.insert("positive_coords".to_string(), json!(pj));
        }
        if let Some(nj) = neg_json {
            det_inputs.insert("negative_coords".to_string(), json!(nj));
        }
        det_inputs.insert("threshold".to_string(), json!(thresh));
        det_inputs.insert("refine_iterations".to_string(), json!(2));
        det_inputs.insert("individual_masks".to_string(), json!(false));
        nodes.insert(
            "732".to_string(),
            json!({
                "inputs": det_inputs,
                "class_type": "SAM3_Detect",
                "_meta": { "title": "SAM 3.1 Point Selection (Frame 0)" }
            }),
        );
        // 706: SAM3_VideoTrack locked strictly to initial_mask from point selection
        nodes.insert(
            "706".to_string(),
            json!({
                "inputs": {
                    "images": ["704", 0],
                    "model": ["703", 0],
                    "initial_mask": ["732", 0],
                    "detection_threshold": thresh,
                    "max_objects": 0,
                    "detect_interval": 1
                },
                "class_type": "SAM3_VideoTrack",
                "_meta": { "title": "SAM 3.1 Track Selected Target" }
            }),
        );
    } else {
        // 705: CLIPTextEncode target prompt (default "person")
        nodes.insert(
            "705".to_string(),
            json!({
                "inputs": { "text": target_text, "clip": ["703", 1] },
                "class_type": "CLIPTextEncode",
                "_meta": { "title": format!("SAM Prompt: {target_text}") }
            }),
        );
        // 706: SAM3_VideoTrack target
        nodes.insert(
            "706".to_string(),
            json!({
                "inputs": {
                    "images": ["704", 0],
                    "model": ["703", 0],
                    "conditioning": ["705", 0],
                    "detection_threshold": thresh,
                    "max_objects": 0,
                    "detect_interval": 1
                },
                "class_type": "SAM3_VideoTrack",
                "_meta": { "title": "SAM 3.1 Track Target" }
            }),
        );
    }

    if let Some(ex) = extra_text {
        nodes.insert(
            "707".to_string(),
            json!({
                "inputs": { "text": ex, "clip": ["703", 1] },
                "class_type": "CLIPTextEncode",
                "_meta": { "title": format!("SAM Extra Prompt: {ex}") }
            }),
        );
        nodes.insert(
            "708".to_string(),
            json!({
                "inputs": {
                    "images": ["704", 0],
                    "model": ["703", 0],
                    "conditioning": ["707", 0],
                    "detection_threshold": thresh,
                    "max_objects": 0,
                    "detect_interval": 1
                },
                "class_type": "SAM3_VideoTrack",
                "_meta": { "title": format!("SAM 3.1 Track Extra ({ex})") }
            }),
        );
    }

    if build_edit_mask {
        // 709: Expanded mask for repainting (`headroom`, `hold_frames`, `people`)
        let mut edit_mask_inputs = Map::new();
        edit_mask_inputs.insert("track_data".to_string(), json!(["706", 0]));
        edit_mask_inputs.insert("headroom".to_string(), json!(headroom));
        edit_mask_inputs.insert("hold_frames".to_string(), json!(hold_frames));
        edit_mask_inputs.insert("people".to_string(), json!(people));
        if extra_text.is_some() {
            edit_mask_inputs.insert("track_extra".to_string(), json!(["708", 0]));
        }
        nodes.insert(
            "709".to_string(),
            json!({
                "inputs": edit_mask_inputs,
                "class_type": "NodesSwapPersonMask",
                "_meta": { "title": "Expanded Person Mask (Repaint)" }
            }),
        );
    }

    // 710: Exact mask for grey mannequin
    let mut mann_mask_inputs = Map::new();
    mann_mask_inputs.insert("track_data".to_string(), json!(["706", 0]));
    mann_mask_inputs.insert("headroom".to_string(), json!(0.0));
    mann_mask_inputs.insert("hold_frames".to_string(), json!(hold_frames.min(1)));
    mann_mask_inputs.insert("people".to_string(), json!(people));
    if extra_text.is_some() {
        mann_mask_inputs.insert("track_extra".to_string(), json!(["708", 0]));
    }
    nodes.insert(
        "710".to_string(),
        json!({
            "inputs": mann_mask_inputs,
            "class_type": "NodesSwapPersonMask",
            "_meta": { "title": "Exact Person Mask (Mannequin)" }
        }),
    );

    let mut mann_mask_id = "710".to_string();
    let mut edit_mask_id = "709".to_string();

    if let Some(ex_mask) = opts
        .exclude_mask_filename
        .as_deref()
        .map(str::trim)
        .filter(|s| !s.is_empty())
    {
        // 733: Load user-painted eraser mask (white = exclude)
        nodes.insert(
            "733".to_string(),
            json!({
                "inputs": { "image": ex_mask },
                "class_type": "LoadImage",
                "_meta": { "title": "Load Exclude Mask (Eraser)" }
            }),
        );
        // 734: Scale exclude mask to exact clip dimensions from NodesSwapPrepare ([2]=w, [3]=h)
        nodes.insert(
            "734".to_string(),
            json!({
                "inputs": {
                    "image": ["733", 0],
                    "upscale_method": "bilinear",
                    "width": ["702", 2],
                    "height": ["702", 3],
                    "crop": "disabled"
                },
                "class_type": "ImageScale",
                "_meta": { "title": "Scale Exclude Mask to Clip" }
            }),
        );
        // 735: Convert red channel of painted PNG to MASK
        nodes.insert(
            "735".to_string(),
            json!({
                "inputs": {
                    "image": ["734", 0],
                    "channel": "red"
                },
                "class_type": "ImageToMask",
                "_meta": { "title": "Exclude Mask Channel" }
            }),
        );
        // 736: Subtract eraser zone from mannequin mask
        nodes.insert(
            "736".to_string(),
            json!({
                "inputs": {
                    "destination": ["710", 0],
                    "source": ["735", 0],
                    "x": 0,
                    "y": 0,
                    "operation": "subtract"
                },
                "class_type": "MaskComposite",
                "_meta": { "title": "Subtract Eraser Zone (Mannequin)" }
            }),
        );
        mann_mask_id = "736".to_string();

        if build_edit_mask {
            // 737: Subtract eraser zone from repaint mask
            nodes.insert(
                "737".to_string(),
                json!({
                    "inputs": {
                        "destination": ["709", 0],
                        "source": ["735", 0],
                        "x": 0,
                        "y": 0,
                        "operation": "subtract"
                    },
                    "class_type": "MaskComposite",
                    "_meta": { "title": "Subtract Eraser Zone (Repaint)" }
                }),
            );
            edit_mask_id = "737".to_string();
        }
    }

    (mann_mask_id, edit_mask_id)
}

/// Parameters for fast SAM 3.1 + Grey Mannequin preview (NO MiniMax H3 UNet loaded -> runs in ~3–8s).
#[derive(Debug, Clone)]
pub struct CharacterSwapMaskPreviewParams {
    pub input_video_filename: String,
    pub megapixels: f64,
    pub start_sec: f64,
    pub duration_sec: f64,
    pub sam_threshold: f64,
    pub track_hands: bool,
    pub blur: f64,
    pub mask_options: CharacterSwapMaskOptions,
}

/// Builds a lightweight mask/mannequin preview workflow (`700–714` + `"13"/"50"`):
/// `LoadVideo -> GetVideoComponents -> NodesSwapPrepare -> SAM3_VideoTrack ("person" [+ "hand"])`
/// `-> NodesSwapPersonMask -> NodesSwapMannequin -> CreateVideo -> SaveVideo ("XAXiX_CharSwap_MaskPreview")`.
/// Lets the user scrub through the entire clip's grey mannequin in seconds before spending minutes on H3.
pub fn build_character_swap_mask_preview_workflow(
    params: &CharacterSwapMaskPreviewParams,
) -> Value {
    let mut nodes = Map::new();
    let mp = params.megapixels.clamp(0.3, 1.2);
    let start_s = params.start_sec.max(0.0);
    let dur_s = params.duration_sec.clamp(1.0, 14.0);
    let thresh = params.sam_threshold.clamp(0.10, 0.80);
    let blur = params.blur.clamp(0.0, 0.20);

    // 700: Load source video
    nodes.insert(
        "700".to_string(),
        json!({
            "inputs": { "file": params.input_video_filename.trim() },
            "class_type": "LoadVideo",
            "_meta": { "title": "Load Source Video (Swap Mask Preview)" }
        }),
    );
    // 701: Extract frames/audio/fps
    nodes.insert(
        "701".to_string(),
        json!({
            "inputs": { "video": ["700", 0] },
            "class_type": "GetVideoComponents",
            "_meta": { "title": "Get Video Components (Swap)" }
        }),
    );
    // 702: Prepare 24fps clip slice
    nodes.insert(
        "702".to_string(),
        json!({
            "inputs": {
                "images": ["701", 0],
                "fps": ["701", 2],
                "megapixels": mp,
                "start": start_s,
                "seconds": dur_s
            },
            "class_type": "NodesSwapPrepare",
            "_meta": { "title": "Prepare Clip Slice (nodesai-swap)" }
        }),
    );
    let mut effective_opts = params.mask_options.clone();
    if !params.track_hands && effective_opts.extra_prompt.as_deref() == Some("hand") {
        effective_opts.extra_prompt = None;
    }
    let (mann_mask_id, _) =
        wire_character_swap_sam3_and_masks(&mut nodes, thresh, 0.0, &effective_opts, false);

    // 712: Grey mannequin overlay directly on 32px-aligned frames from NodesSwapPrepare
    // (guarantees even width & height so SaveVideo/libx264 never fails with avcodec_open2)
    nodes.insert(
        "712".to_string(),
        json!({
            "inputs": {
                "images": ["702", 0],
                "mask": [mann_mask_id, 0],
                "size": ["710", 1],
                "blur": blur
            },
            "class_type": "NodesSwapMannequin",
            "_meta": { "title": "Grey Mannequin Preview" }
        }),
    );

    // 13 & 50: Save mannequin preview as MP4 so user can scrub the entire clip
    nodes.insert(
        "13".to_string(),
        json!({
            "inputs": {
                "images": ["712", 0],
                "fps": 24.0,
                "bit_depth": 8
            },
            "class_type": "CreateVideo",
            "_meta": { "title": "Create Mannequin Preview Video" }
        }),
    );
    nodes.insert(
        "50".to_string(),
        json!({
            "inputs": {
                "video": ["13", 0],
                "filename_prefix": "XAXiX_CharSwap_MaskPreview",
                "format": "auto",
                "codec": "auto"
            },
            "class_type": "SaveVideo",
            "_meta": { "title": "Save Mannequin Preview (MP4)" }
        }),
    );

    Value::Object(nodes)
}

/// Parameters for full Character Swap in Video (`nodesai-swap` MIT + SAM 3.1 + MiniMax H3 Singularity V2 + Pika).
#[derive(Debug, Clone)]
pub struct CharacterSwapParams {
    pub input_video_filename: String,
    /// Character sheet / portrait image (`ref_image_0`)
    pub character_image_filename: String,
    /// Optional first frame showing the hero in the source pose/scene (`ref_image_1`)
    pub first_frame_filename: Option<String>,
    pub hw_config: VideoHardwareConfig,
    /// Optional Pika 8-step HD Turbo LoRA path inside `loras/` (for Singularity V2)
    pub pika_turbo_lora: Option<String>,
    /// Enable native `BlockSparseAttention ("sol-attn")` — NVIDIA only (false on AMD for full ROCm/DirectML safety)
    pub enable_sol_attn: bool,
    /// Experimental: enable CodecOPSD reference-video compression on the grey mannequin (`ref_video_1`)
    pub enable_codecopsd: bool,
    pub megapixels: f64,
    pub start_sec: f64,
    pub duration_sec: f64,
    pub sam_threshold: f64,
    pub track_hands: bool,
    pub headroom: f64,
    pub blur: f64,
    pub grow: u32,
    /// `"moving"` | `"shot"` | `"whole"`
    pub mask_mode: String,
    pub preserve_audio: bool,
    pub has_audio: bool,
    pub character_description: String,
    pub scene_description: String,
    pub steps: u32,
    pub seed: i64,
    /// `"full"` (replace entire character: face, hair, body & outfit) | `"face"` (replace face/hair only, keep source outfit)
    pub swap_scope: String,
    /// `"mask"` (SAM 3.1 + grey mannequin) | `"ref2va_lora"` (direct Ref2VA + h3_character_swap_v1.5 LoRA without mask)
    pub swap_method: String,
    /// Relative LoRA path for `"ref2va_lora"` mode (e.g. `video_loras/h3_character_swap_v1.5.safetensors`)
    pub swap_lora_filename: Option<String>,
    pub mask_options: CharacterSwapMaskOptions,
}

/// Builds the official 6-section MiniMax H3 Character Swap prompt following OxhilDesign's verified rules:
/// 1) `<Picture 1>` defines ONLY appearance (not pose or background);
/// 2) Grey silhouette in `<Video 1>` defines ONLY motion/timing (its hair silhouette is NOT the hero's hair);
/// 3) Affirmative environment description on all sides when provided; original audio preserved.
pub fn build_character_swap_prompt(
    character_description: &str,
    scene_description: &str,
    has_first_frame: bool,
    swap_scope: &str,
) -> String {
    let is_face_only = swap_scope.trim().eq_ignore_ascii_case("face");
    let char_desc = {
        let t = character_description.trim();
        if t.is_empty() {
            if is_face_only {
                "the person whose face and hairstyle come from <Picture 1>, wearing the original outfit from the scene"
            } else {
                "the complete character shown in <Picture 1>, with exact facial features, hairstyle, body build, and full outfit/clothing from <Picture 1>"
            }
        } else {
            t
        }
    };
    let scene_desc = scene_description.trim();
    let pic2_def = if has_first_frame {
        if is_face_only {
            "\n<Picture 2> is the first frame of the scene showing <Subject 1> with the face from <Picture 1> in the exact starting pose, original clothing, and lighting."
        } else {
            "\n<Picture 2> is the first frame of the scene showing <Subject 1> already wearing the full outfit from <Picture 1> in the exact starting pose and lighting."
        }
    } else {
        ""
    };
    let shot_env = if scene_desc.is_empty() {
        "The lighting, camera framing, background environment, and natural textures match the original scene seamlessly."
            .to_string()
    } else {
        format!("{scene_desc} This environment surrounds <Subject 1> on all sides with consistent lighting and textures.")
    };
    let appearance_rule = if is_face_only {
        "<Picture 1> defines ONLY the facial identity and hairstyle of <Subject 1> — keep the original clothing from <Picture 2> / the scene."
    } else {
        "<Picture 1> defines the COMPLETE visual appearance of <Subject 1>: face, hairstyle, body build, and ENTIRE outfit/clothing — never the pose or background."
    };
    let retention_subj = if is_face_only {
        "<Subject 1>: fully_preserved — exact facial identity and hairstyle from <Picture 1>, keeping the original clothing from the scene."
    } else {
        "<Subject 1>: fully_preserved — exact facial identity, hairstyle, body proportions, and complete outfit/clothing strictly from <Picture 1>."
    };

    format!(
        "subject_definitions:\n\
<Subject 1> is {char_desc}. <Subject 1> comes from <Picture 1> and replaces the smooth grey mannequin figure in <Video 1>.\n\
{appearance_rule}{pic2_def}\n\
<Video 1> is the motion reference with a smooth grey mannequin. The grey figure provides ONLY body movement, hand gestures, camera motion, and timing; its head and hair silhouette is NOT the hairstyle of <Subject 1>.\n\n\
summary:\n\
[reference generation] An edited version of <Video 1> where the smooth grey mannequin is completely replaced by <Subject 1> from <Picture 1>, preserving exact motion, timing, camera work, and natural integration into the scene.\n\n\
retention_analysis:\n\
{retention_subj}\n\
<Video 1>: fully_preserved — exact body movement, hand gestures, camera framing, timing, and background outside the masked figure.\n\n\
detailed_description:\n\
The target video is in a cinematic live-action style with natural realistic lighting.\n\
[Shot 1] <Subject 1> performs the exact movements, posture, and hand gestures of the grey figure in <Video 1>. {shot_env}\n\n\
overall_soundscape:\n\
Preserve the exact original audio track from <Video 1> without adding new voices or altering speech.\n\n\
non_diegetic_music:\n\
N/A"
    )
}

/// Builds the prompt for maskless Ref2VA Character Swap (`h3_character_swap_v1.5.safetensors`).
/// Preserves all fine object/hand/liquid interactions from `<Video 1>` while replacing the person with `<Picture 1>`.
pub fn build_character_swap_ref2va_lora_prompt(
    character_description: &str,
    scene_description: &str,
    swap_scope: &str,
) -> String {
    let is_face_only = swap_scope.trim().eq_ignore_ascii_case("face");
    let char_desc = character_description.trim();
    let scene_desc = scene_description.trim();

    let mut prompt = if is_face_only {
        "Replace the person in <Video 1> with the character in <Picture 1>. Completely replace the original face, facial structure, eyes, eyebrows, nose, lips, skin tone, and hairstyle with the exact face and hairstyle from <Picture 1>. Keep only the original outfit, body posture, and every held or applied object and detail from <Video 1>. Follow the source performance's head pose, gaze, facial expressions, lip-sync, and movement. Preserve the scene, camera framing, lighting, and background. Do not show the reference photo or its background."
            .to_string()
    } else {
        "Replace the person in <Video 1> with the character in <Picture 1>. Keep the reference character's exact face, hairstyle, body build, and clothing from <Picture 1>. Follow the source performance's position, scale, pose, gaze, facial expressions, lip-sync, hand gestures, and all interactions with objects. Preserve the scene, camera, lighting, every held or applied object, and the other people. Do not show the reference sheet or its background."
            .to_string()
    };

    if !char_desc.is_empty() {
        prompt.push_str(&format!(" Character details: {char_desc}."));
    }
    if !scene_desc.is_empty() {
        prompt.push_str(&format!(" Scene details: {scene_desc}."));
    }
    prompt
}

/// Builds the maskless Character Swap workflow (`MiniMaxH3ReferenceToVideo` + `h3_character_swap_v1.5.safetensors`).
/// Passes `<Video 1>` directly without SAM 3.1 / grey mannequin so small objects and interactions on the body/clothes survive.
pub fn build_character_swap_ref2va_lora_workflow(params: &CharacterSwapParams) -> Value {
    let mut nodes = Map::new();
    let mp = params.megapixels.clamp(0.3, 1.2);
    let total_steps = params.steps.clamp(6, 12);
    let prompt_text = build_character_swap_ref2va_lora_prompt(
        &params.character_description,
        &params.scene_description,
        &params.swap_scope,
    );

    // 1. Base MiniMax H3 loaders
    nodes.insert("7".to_string(), build_video_unet_loader(&params.hw_config.unet_filename));
    nodes.insert(
        "8".to_string(),
        build_video_clip_loader(
            &params.hw_config.text_encoder_filename,
            params.hw_config.text_encoder_offload_cpu,
        ),
    );
    nodes.insert(
        "9".to_string(),
        json!({
            "inputs": { "vae_name": params.hw_config.video_vae_filename },
            "class_type": "VAELoader",
            "_meta": { "title": "Load MiniMax Video VAE (CharSwap Ref2VA)" }
        }),
    );
    nodes.insert(
        "19".to_string(),
        json!({
            "inputs": { "vae_name": params.hw_config.audio_vae_filename },
            "class_type": "VAELoader",
            "_meta": { "title": "Load MiniMax Audio VAE (CharSwap Ref2VA)" }
        }),
    );

    let is_face_only = params.swap_scope.trim().eq_ignore_ascii_case("face");
    let baked_turbo = is_baked_turbo_unet(&params.hw_config.unet_filename);
    let mut model_src = "7".to_string();
    if !baked_turbo {
        if let Some(pika_lora) = params
            .pika_turbo_lora
            .as_deref()
            .map(str::trim)
            .filter(|s| !s.is_empty())
        {
            nodes.insert(
                "16".to_string(),
                json!({
                    "inputs": {
                        "model": [model_src, 0],
                        "lora_name": pika_lora,
                        "strength_model": 0.85
                    },
                    "class_type": "LoraLoaderModelOnly",
                    "_meta": { "title": "Load Pika H3 Flex Turbo 8-Step HD LoRA" }
                }),
            );
            model_src = "16".to_string();
        }
    }

    // Character Swap v1.5 LoRA (official akatz-ai trigger strength: 1.0 full / 1.1 face-only)
    let swap_lora = params
        .swap_lora_filename
        .as_deref()
        .map(str::trim)
        .filter(|s| !s.is_empty())
        .unwrap_or("video_loras/h3_character_swap_v1.5.safetensors");
    nodes.insert(
        "737".to_string(),
        json!({
            "inputs": {
                "model": [model_src, 0],
                "lora_name": swap_lora,
                "strength_model": if is_face_only { 1.1 } else { 1.0 }
            },
            "class_type": "LoraLoaderModelOnly",
            "_meta": { "title": "Load Character Swap v1.5 LoRA" }
        }),
    );
    model_src = "737".to_string();

    if params.enable_codecopsd {
        nodes.insert(
            "738".to_string(),
            json!({
                "inputs": {
                    "model": [model_src, 0],
                    "lora_name": CODECOPSD_REF2VA_LORA,
                    "strength": 1.0,
                    "sage_attention": false
                },
                "class_type": "CodecOPSDLoRA",
                "_meta": { "title": "CodecOPSD Ref2VA LoRA (CharSwap Ref2VA)" }
            }),
        );
        model_src = "738".to_string();
    }

    nodes.insert(
        "20".to_string(),
        json!({
            "inputs": {
                "model": [model_src, 0],
                "shift_video": 12.0,
                "shift_audio": 3.0
            },
            "class_type": "MiniMaxH3SigmaShift",
            "_meta": { "title": "MiniMax H3 Sigma Shift (CharSwap Ref2VA)" }
        }),
    );

    // 2. Load source video segment + hero image directly (NO SAM 3.1, NO grey mannequin)
    nodes.insert(
        "700".to_string(),
        json!({
            "inputs": { "file": params.input_video_filename },
            "class_type": "LoadVideo",
            "_meta": { "title": "Load Source Video Segment" }
        }),
    );
    nodes.insert(
        "702".to_string(),
        json!({
            "inputs": { "video": ["700", 0] },
            "class_type": "GetVideoComponents",
            "_meta": { "title": "Extract Source Frames & Audio" }
        }),
    );
    nodes.insert(
        "703".to_string(),
        json!({
            "inputs": {
                "image": ["702", 0],
                "upscale_method": "lanczos",
                "megapixels": mp,
                "resolution_steps": 32
            },
            "class_type": "ImageScaleToTotalPixels",
            "_meta": { "title": "Scale Video to Target Megapixels" }
        }),
    );
    nodes.insert(
        "704".to_string(),
        json!({
            "inputs": { "image": ["703", 0] },
            "class_type": "GetImageSize",
            "_meta": { "title": "Get Video Dimensions & Frame Count" }
        }),
    );
    nodes.insert(
        "714".to_string(),
        json!({
            "inputs": { "image": params.character_image_filename },
            "class_type": "LoadImage",
            "_meta": { "title": "Load Hero Reference (<Picture 1>)" }
        }),
    );

    // 3. MiniMaxH3ReferenceToVideo (or CodecOPSDRef2VAEncode)
    let mut ref2v_inputs = Map::new();
    ref2v_inputs.insert("clip".to_string(), json!(["8", 0]));
    ref2v_inputs.insert("vae".to_string(), json!(["9", 0]));
    ref2v_inputs.insert("audio_vae".to_string(), json!(["19", 0]));
    ref2v_inputs.insert("prompt".to_string(), json!(prompt_text));
    ref2v_inputs.insert("width".to_string(), json!(["704", 0]));
    ref2v_inputs.insert("height".to_string(), json!(["704", 1]));
    ref2v_inputs.insert("length".to_string(), json!(["704", 2]));
    ref2v_inputs.insert("ref_images.ref_image_1".to_string(), json!(["714", 0]));

    if params.enable_codecopsd {
        nodes.insert(
            "739".to_string(),
            json!({
                "inputs": {
                    "images": ["703", 0],
                    "fps": 24.0,
                    "bit_depth": 8
                },
                "class_type": "CreateVideo",
                "_meta": { "title": "Pack Source Video for CodecOPSD" }
            }),
        );
        ref2v_inputs.insert("codec_pruning".to_string(), json!("default"));
        ref2v_inputs.insert("drop_rate".to_string(), json!(66));
        ref2v_inputs.insert("vlm_drop".to_string(), json!(true));
        ref2v_inputs.insert("picture_size".to_string(), json!("Adjusted (CodecOPSD)"));
        ref2v_inputs.insert("video_size".to_string(), json!("Adjusted (CodecOPSD)"));
        ref2v_inputs.insert("vlm_precision".to_string(), json!("bf16"));
        ref2v_inputs.insert("ref_videos.ref_video_1".to_string(), json!(["739", 0]));
    } else {
        ref2v_inputs.insert("ref_image_size".to_string(), json!("match"));
        ref2v_inputs.insert("ref_videos.ref_video_1".to_string(), json!(["703", 0]));
    }

    if params.preserve_audio && params.has_audio {
        ref2v_inputs.insert("ref_video_audios.ref_video_audio_1".to_string(), json!(["702", 1]));
    }

    nodes.insert(
        "716".to_string(),
        json!({
            "inputs": ref2v_inputs,
            "class_type": if params.enable_codecopsd { "CodecOPSDRef2VAEncode" } else { "MiniMaxH3ReferenceToVideo" },
            "_meta": { "title": "MiniMax H3 Ref2VA (Maskless Character Swap)" }
        }),
    );

    // 4. Single-stage sampling matching official akatz-ai recipe (er_sde + normal, 8 steps, CFG 1)
    nodes.insert(
        "720".to_string(),
        json!({
            "inputs": { "model": ["20", 0], "conditioning": ["716", 0] },
            "class_type": "BasicGuider",
            "_meta": { "title": "Basic Guider (CharSwap Ref2VA)" }
        }),
    );
    nodes.insert(
        "721".to_string(),
        json!({
            "inputs": { "noise_seed": params.seed },
            "class_type": "RandomNoise",
            "_meta": { "title": "Random Noise (CharSwap Ref2VA)" }
        }),
    );
    nodes.insert(
        "722".to_string(),
        json!({
            "inputs": { "sampler_name": "er_sde" },
            "class_type": "KSamplerSelect",
            "_meta": { "title": "KSamplerSelect (er_sde)" }
        }),
    );
    nodes.insert(
        "723".to_string(),
        json!({
            "inputs": {
                "model": ["20", 0],
                "scheduler": "normal",
                "steps": total_steps,
                "denoise": 1.0
            },
            "class_type": "BasicScheduler",
            "_meta": { "title": "BasicScheduler (normal)" }
        }),
    );
    nodes.insert(
        "11".to_string(),
        json!({
            "inputs": {
                "noise": ["721", 0],
                "guider": ["720", 0],
                "sampler": ["722", 0],
                "sigmas": ["723", 0],
                "latent_image": ["716", 1]
            },
            "class_type": "SamplerCustomAdvanced",
            "_meta": { "title": "Sample Maskless Character Swap" }
        }),
    );

    // 5. Decode & Save (use exact original audio track from "702" for crisp 1:1 speech preservation)
    nodes.insert(
        "12".to_string(),
        json!({
            "inputs": {
                "samples": ["11", 1],
                "vae": ["9", 0]
            },
            "class_type": "VAEDecode",
            "_meta": { "title": "Decode Swapped Video" }
        }),
    );

    let mut create_vid_inputs = Map::new();
    create_vid_inputs.insert("images".to_string(), json!(["12", 0]));
    create_vid_inputs.insert("fps".to_string(), json!(24.0));
    create_vid_inputs.insert("bit_depth".to_string(), json!(8));

    if params.preserve_audio && params.has_audio {
        create_vid_inputs.insert("audio".to_string(), json!(["702", 1]));
    }

    nodes.insert(
        "13".to_string(),
        json!({
            "inputs": create_vid_inputs,
            "class_type": "CreateVideo",
            "_meta": { "title": "Assemble Swapped Video" }
        }),
    );
    nodes.insert(
        "50".to_string(),
        json!({
            "inputs": {
                "video": ["13", 0],
                "filename_prefix": "XAXiX_CharSwap",
                "format": "auto",
                "codec": "auto"
            },
            "class_type": "SaveVideo",
            "_meta": { "title": "Save Character Swap Video" }
        }),
    );

    Value::Object(nodes)
}

/// Builds the full Character Swap ComfyUI workflow (`700–735` + standard MiniMax H3 nodes):
/// - SAM 3.1 tracks `"person"` (+ optional `"hand"`)
/// - Dual `NodesSwapPersonMask`: expanded mask (`headroom`, `hold_frames=2`) -> `NodesSwapEditLatent(grow, keep_audio, mask_mode)`
///   and exact mask (`headroom=0`, `hold_frames=1`) -> `NodesSwapMannequin(512px, blur)`
/// - `MiniMaxH3ReferenceToVideo` (`ref_image_1` = hero, optional `ref_image_2` = first frame, `ref_video_1` = mannequin)
/// - Two-stage sampling: `SplitSigmas(step=5)` -> `SamplerCustomAdvanced ("11")` -> `NodesSwapTail ("725")` -> `SamplerCustomAdvanced ("726")`
/// - `VAEDecode` + optional `VAEDecodeAudio` -> `CreateVideo ("13")` -> `SaveVideo ("50", "XAXiX_CharSwap")`.
pub fn build_character_swap_workflow(params: &CharacterSwapParams) -> Value {
    if params.swap_method.trim().eq_ignore_ascii_case("ref2va_lora") {
        return build_character_swap_ref2va_lora_workflow(params);
    }
    let mut nodes = Map::new();
    let mp = params.megapixels.clamp(0.3, 1.2);
    let start_s = params.start_sec.max(0.0);
    let dur_s = params.duration_sec.clamp(1.0, 14.0);
    let thresh = params.sam_threshold.clamp(0.10, 0.80);
    let headroom = params.headroom.clamp(0.0, 0.5);
    let blur = params.blur.clamp(0.0, 0.20);
    let grow = params.grow.clamp(0, 160);
    let mask_mode = match params.mask_mode.trim().to_ascii_lowercase().as_str() {
        "shot" => "shot",
        "whole" => "whole",
        _ => "moving",
    };
    let total_steps = params.steps.clamp(6, 12);
    let split_step = (total_steps.saturating_sub(2)).clamp(4, 6);
    let has_first_frame = params
        .first_frame_filename
        .as_deref()
        .map(str::trim)
        .filter(|s| !s.is_empty())
        .is_some();

    let prompt_text = build_character_swap_prompt(
        &params.character_description,
        &params.scene_description,
        has_first_frame,
        &params.swap_scope,
    );

    // 1. Base MiniMax H3 loaders (NO CodecOPSD; optional Sol-Attn on NVIDIA only)
    nodes.insert("7".to_string(), build_video_unet_loader(&params.hw_config.unet_filename));
    nodes.insert(
        "8".to_string(),
        build_video_clip_loader(
            &params.hw_config.text_encoder_filename,
            params.hw_config.text_encoder_offload_cpu,
        ),
    );
    nodes.insert(
        "9".to_string(),
        json!({
            "inputs": { "vae_name": params.hw_config.video_vae_filename },
            "class_type": "VAELoader",
            "_meta": { "title": "Load MiniMax Video VAE (CharSwap)" }
        }),
    );
    nodes.insert(
        "19".to_string(),
        json!({
            "inputs": { "vae_name": params.hw_config.audio_vae_filename },
            "class_type": "VAELoader",
            "_meta": { "title": "Load MiniMax Audio VAE (CharSwap)" }
        }),
    );

    let mut model_src = "7".to_string();
    if let Some(pika_lora) = params
        .pika_turbo_lora
        .as_deref()
        .map(str::trim)
        .filter(|s| !s.is_empty())
    {
        nodes.insert(
            "16".to_string(),
            json!({
                "inputs": {
                    "model": [model_src, 0],
                    "lora_name": pika_lora,
                    "strength_model": 1.0
                },
                "class_type": "LoraLoaderModelOnly",
                "_meta": { "title": "Load Pika H3 Flex Turbo 8-Step HD LoRA" }
            }),
        );
        model_src = "16".to_string();
    }

    if params.enable_codecopsd {
        nodes.insert(
            "738".to_string(),
            json!({
                "inputs": {
                    "model": [model_src, 0],
                    "lora_name": CODECOPSD_REF2VA_LORA,
                    "strength": 1.0,
                    "sage_attention": false
                },
                "class_type": "CodecOPSDLoRA",
                "_meta": { "title": "CodecOPSD Ref2VA LoRA (CharSwap Experimental)" }
            }),
        );
        model_src = "738".to_string();
    }

    if params.enable_sol_attn {
        nodes.insert(
            "225".to_string(),
            json!({
                "inputs": {
                    "model": [model_src, 0],
                    "selection": "sol-attn",
                    "selection.tau": 1.0,
                    "start_percent": 0.0,
                    "end_percent": 1.0,
                    "dense_blocks": "0, 1",
                    "min_tokens": 12288,
                    "extra_tokens": 0,
                    "sink_conditioning": "exact_kv_and_rows",
                    "verbose": false
                },
                "class_type": "BlockSparseAttention",
                "_meta": { "title": "Block Sparse Attention (Sol-Attn)" }
            }),
        );
        model_src = "225".to_string();
    }

    // 20: MiniMaxH3SigmaShift (shift_video=12, shift_audio=3)
    nodes.insert(
        "20".to_string(),
        json!({
            "inputs": {
                "model": [model_src, 0],
                "shift_video": 12.0,
                "shift_audio": 3.0
            },
            "class_type": "MiniMaxH3SigmaShift",
            "_meta": { "title": "MiniMax H3 Sigma Shift" }
        }),
    );

    // 2. Source video + SAM 3.1 tracking + Dual Masks + Grey Mannequin + Edit Latent (700..715)
    nodes.insert(
        "700".to_string(),
        json!({
            "inputs": { "file": params.input_video_filename.trim() },
            "class_type": "LoadVideo",
            "_meta": { "title": "Load Source Video (CharSwap)" }
        }),
    );
    nodes.insert(
        "701".to_string(),
        json!({
            "inputs": { "video": ["700", 0] },
            "class_type": "GetVideoComponents",
            "_meta": { "title": "Get Video Components (CharSwap)" }
        }),
    );
    let mut prep_inputs = Map::new();
    prep_inputs.insert("images".to_string(), json!(["701", 0]));
    prep_inputs.insert("fps".to_string(), json!(["701", 2]));
    prep_inputs.insert("megapixels".to_string(), json!(mp));
    prep_inputs.insert("start".to_string(), json!(start_s));
    prep_inputs.insert("seconds".to_string(), json!(dur_s));
    if params.has_audio {
        prep_inputs.insert("audio".to_string(), json!(["701", 1]));
    }
    nodes.insert(
        "702".to_string(),
        json!({
            "inputs": prep_inputs,
            "class_type": "NodesSwapPrepare",
            "_meta": { "title": "Prepare Clip Slice (nodesai-swap)" }
        }),
    );

    let mut effective_opts = params.mask_options.clone();
    if !params.track_hands && effective_opts.extra_prompt.as_deref() == Some("hand") {
        effective_opts.extra_prompt = None;
    }
    let (mann_mask_id, edit_mask_id) =
        wire_character_swap_sam3_and_masks(&mut nodes, thresh, headroom, &effective_opts, true);

    // 711: Scale frames to 512px for mannequin reference video
    nodes.insert(
        "711".to_string(),
        json!({
            "inputs": {
                "image": ["702", 0],
                "upscale_method": "area",
                "largest_size": 512
            },
            "class_type": "ImageScaleToMaxDimension",
            "_meta": { "title": "Scale Mannequin Reference (512px)" }
        }),
    );

    // 712: Grey mannequin video frames
    nodes.insert(
        "712".to_string(),
        json!({
            "inputs": {
                "images": ["711", 0],
                "mask": [mann_mask_id, 0],
                "size": ["710", 1],
                "blur": blur
            },
            "class_type": "NodesSwapMannequin",
            "_meta": { "title": "Grey Mannequin" }
        }),
    );

    // 713: NodesSwapEditLatent (full-res source frames + expanded mask + audio)
    let keep_audio = params.preserve_audio && params.has_audio;
    let mut edit_lat_inputs = Map::new();
    edit_lat_inputs.insert("vae".to_string(), json!(["9", 0]));
    edit_lat_inputs.insert("images".to_string(), json!(["702", 0]));
    edit_lat_inputs.insert("mask".to_string(), json!([edit_mask_id, 0]));
    edit_lat_inputs.insert("grow".to_string(), json!(grow));
    edit_lat_inputs.insert("keep_audio".to_string(), json!(keep_audio));
    edit_lat_inputs.insert("mask_mode".to_string(), json!(mask_mode));
    edit_lat_inputs.insert("audio_vae".to_string(), json!(["19", 0]));
    edit_lat_inputs.insert("audio".to_string(), json!(["702", 1]));
    nodes.insert(
        "713".to_string(),
        json!({
            "inputs": edit_lat_inputs,
            "class_type": "NodesSwapEditLatent",
            "_meta": { "title": "Edit Latent (nodesai-swap)" }
        }),
    );

    // 3. Hero image + Optional first frame + MiniMaxH3ReferenceToVideo (714..717)
    nodes.insert(
        "714".to_string(),
        json!({
            "inputs": { "image": params.character_image_filename.trim() },
            "class_type": "LoadImage",
            "_meta": { "title": "Load Hero Character Sheet" }
        }),
    );
    if let Some(ff) = params
        .first_frame_filename
        .as_deref()
        .map(str::trim)
        .filter(|s| !s.is_empty())
    {
        nodes.insert(
            "715".to_string(),
            json!({
                "inputs": { "image": ff },
                "class_type": "LoadImage",
                "_meta": { "title": "Load First Frame (Hero in Scene)" }
            }),
        );
    }

    let mut ref2v_inputs = Map::new();
    ref2v_inputs.insert("clip".to_string(), json!(["8", 0]));
    ref2v_inputs.insert("vae".to_string(), json!(["9", 0]));
    ref2v_inputs.insert("audio_vae".to_string(), json!(["19", 0]));
    ref2v_inputs.insert("prompt".to_string(), json!(prompt_text));
    ref2v_inputs.insert("width".to_string(), json!(["702", 2]));
    ref2v_inputs.insert("height".to_string(), json!(["702", 3]));
    ref2v_inputs.insert("length".to_string(), json!(["702", 4]));
    if params.enable_codecopsd {
        // CodecOPSDRef2VAEncode expects a VIDEO input on ref_video_1 -> wrap mannequin frames via CreateVideo
        nodes.insert(
            "739".to_string(),
            json!({
                "inputs": {
                    "images": ["712", 0],
                    "fps": 24.0,
                    "bit_depth": 8
                },
                "class_type": "CreateVideo",
                "_meta": { "title": "Pack Mannequin Video for CodecOPSD" }
            }),
        );
        ref2v_inputs.insert("codec_pruning".to_string(), json!("default"));
        ref2v_inputs.insert("drop_rate".to_string(), json!(66));
        ref2v_inputs.insert("vlm_drop".to_string(), json!(true));
        ref2v_inputs.insert("picture_size".to_string(), json!("Adjusted (CodecOPSD)"));
        ref2v_inputs.insert("video_size".to_string(), json!("Adjusted (CodecOPSD)"));
        ref2v_inputs.insert("vlm_precision".to_string(), json!("bf16"));
        ref2v_inputs.insert("ref_videos.ref_video_1".to_string(), json!(["739", 0]));
    } else {
        ref2v_inputs.insert("ref_image_size".to_string(), json!("match"));
        ref2v_inputs.insert("ref_videos.ref_video_1".to_string(), json!(["712", 0]));
    }
    ref2v_inputs.insert("ref_images.ref_image_1".to_string(), json!(["714", 0]));
    if has_first_frame {
        ref2v_inputs.insert("ref_images.ref_image_2".to_string(), json!(["715", 0]));
    }
    ref2v_inputs.insert("ref_video_audios.ref_video_audio_1".to_string(), json!(["702", 1]));
    nodes.insert(
        "716".to_string(),
        json!({
            "inputs": ref2v_inputs,
            "class_type": if params.enable_codecopsd { "CodecOPSDRef2VAEncode" } else { "MiniMaxH3ReferenceToVideo" },
            "_meta": {
                "title": if params.enable_codecopsd {
                    "MiniMax H3 Reference-to-Video (CharSwap + CodecOPSD)"
                } else {
                    "MiniMax H3 Reference-to-Video (CharSwap)"
                }
            }
        }),
    );

    // 4. Two-stage sampling: SplitSigmas -> Sampler 1 ("11") -> NodesSwapTail ("725") -> Sampler 2 ("726")
    nodes.insert(
        "720".to_string(),
        json!({
            "inputs": { "model": ["20", 0], "conditioning": ["716", 0] },
            "class_type": "BasicGuider",
            "_meta": { "title": "Basic Guider (CharSwap)" }
        }),
    );
    nodes.insert(
        "721".to_string(),
        json!({
            "inputs": { "noise_seed": params.seed },
            "class_type": "RandomNoise",
            "_meta": { "title": "Random Noise (CharSwap)" }
        }),
    );
    nodes.insert(
        "722".to_string(),
        json!({
            "inputs": { "sampler_name": "euler" },
            "class_type": "KSamplerSelect",
            "_meta": { "title": "KSamplerSelect (Euler)" }
        }),
    );
    nodes.insert(
        "723".to_string(),
        json!({
            "inputs": {
                "model": ["20", 0],
                "scheduler": "simple",
                "steps": total_steps,
                "denoise": 1.0
            },
            "class_type": "BasicScheduler",
            "_meta": { "title": "BasicScheduler (CharSwap)" }
        }),
    );
    nodes.insert(
        "724".to_string(),
        json!({
            "inputs": {
                "sigmas": ["723", 0],
                "step": split_step
            },
            "class_type": "SplitSigmas",
            "_meta": { "title": "SplitSigmas (Two-Stage Swap)" }
        }),
    );

    // 11: Primary SamplerCustomAdvanced (standard node ID "11" for live step progress)
    nodes.insert(
        "11".to_string(),
        json!({
            "inputs": {
                "noise": ["721", 0],
                "guider": ["720", 0],
                "sampler": ["722", 0],
                "sigmas": ["724", 0],
                "latent_image": ["713", 0]
            },
            "class_type": "SamplerCustomAdvanced",
            "_meta": { "title": "Character Swap Sampler #1" }
        }),
    );

    // 725: NodesSwapTail — restores clean original background outside mask before final steps
    nodes.insert(
        "725".to_string(),
        json!({
            "inputs": {
                "clean": ["713", 0],
                "partial": ["11", 0],
                "seed": params.seed.wrapping_add(7).abs()
            },
            "class_type": "NodesSwapTail",
            "_meta": { "title": "NodesSwapTail (Clean Background Stitch)" }
        }),
    );

    // 726: Secondary SamplerCustomAdvanced (final refinement steps)
    nodes.insert(
        "726".to_string(),
        json!({
            "inputs": {
                "noise": ["725", 0],
                "guider": ["720", 0],
                "sampler": ["722", 0],
                "sigmas": ["724", 1],
                "latent_image": ["725", 1]
            },
            "class_type": "SamplerCustomAdvanced",
            "_meta": { "title": "Character Swap Sampler #2 (Refine)" }
        }),
    );

    // 5. Decode & SaveVideo (730..731 + "13"/"50")
    nodes.insert(
        "730".to_string(),
        json!({
            "inputs": {
                "samples": ["726", 1],
                "vae": ["9", 0]
            },
            "class_type": "VAEDecode",
            "_meta": { "title": "Video VAE Decode (CharSwap)" }
        }),
    );

    let mut create_inputs = Map::new();
    create_inputs.insert("images".to_string(), json!(["730", 0]));
    create_inputs.insert("fps".to_string(), json!(24.0));
    create_inputs.insert("bit_depth".to_string(), json!(8));
    if keep_audio {
        // Use exact original prepared audio track for crisp 1:1 speech preservation
        create_inputs.insert("audio".to_string(), json!(["702", 1]));
    }
    nodes.insert(
        "13".to_string(),
        json!({
            "inputs": create_inputs,
            "class_type": "CreateVideo",
            "_meta": { "title": "Create Character Swap Video" }
        }),
    );
    nodes.insert(
        "50".to_string(),
        json!({
            "inputs": {
                "video": ["13", 0],
                "filename_prefix": "XAXiX_CharSwap",
                "format": "auto",
                "codec": "auto"
            },
            "class_type": "SaveVideo",
            "_meta": { "title": "Save Character Swap Video (MP4)" }
        }),
    );

    Value::Object(nodes)
}

fn clean_video_prompt(raw: &str) -> &str {
    let trimmed = raw.trim();
    if trimmed.is_empty() {
        DEFAULT_VIDEO_FALLBACK_PROMPT
    } else {
        trimmed
    }
}

/// Positive prompt directive injected when "No speech / silent character" is enabled.
pub const VIDEO_NO_SPEECH_DIRECTIVE: &str = "silent scene, closed mouth, no speaking, no talking, no lip movement, no singing, natural blinking and subtle head motion, ambient sound only";

/// Appends anti-speech instructions to a video prompt when `no_speech` is true, without duplicating
/// them if already present. Inserts before `overall_soundscape:` when structured sections exist.
pub fn apply_video_no_speech_prompt(prompt: &str, no_speech: bool) -> String {
    if !no_speech {
        return prompt.to_string();
    }
    let trimmed = prompt.trim();
    if trimmed.is_empty() {
        return VIDEO_NO_SPEECH_DIRECTIVE.to_string();
    }
    let lower = trimmed.to_ascii_lowercase();
    if lower.contains("no lip movement")
        && lower.contains("no speaking")
        && lower.contains("closed mouth")
    {
        return prompt.to_string();
    }
    if let Some(pos) = lower.find("overall_soundscape:") {
        let before = trimmed[..pos].trim_end();
        let after = &trimmed[pos..];
        if before.is_empty() {
            format!("{VIDEO_NO_SPEECH_DIRECTIVE}\n\n{after}")
        } else {
            format!("{before}\n\n{VIDEO_NO_SPEECH_DIRECTIVE}\n\n{after}")
        }
    } else {
        format!("{trimmed}, {VIDEO_NO_SPEECH_DIRECTIVE}")
    }
}

fn format_video_prompt_for_graph(raw: &str, no_speech: bool) -> String {
    apply_video_no_speech_prompt(clean_video_prompt(raw), no_speech)
}

/// 1. Native ComfyUI v0.47.1 graph builder for **Text-to-Video** (T2V)
/// Uses `MiniMaxH3ImageToVideo` (prompt-only) -> `SamplerCustomAdvanced` -> `VAEDecode` + `VAEDecodeAudio` -> `SaveVideo`.
pub fn build_t2v_workflow(
    params: &CommonVideoParams,
    hw_config: &VideoHardwareConfig,
) -> Value {
    let mut nodes = Map::new();
    let (model_id, clip_id, clip_slot) = attach_native_h3_core(
        &mut nodes,
        hw_config,
        &params.selected_loras,
        params.pika_turbo_lora_path.as_deref(),
        params.pih3_adapter_path.as_deref(),
    );

    let width = align_minimax_dim(params.width);
    let height = align_minimax_dim(params.height);
    let length = if let Some(exact_sec) = params.exact_duration_seconds.filter(|v| v.is_finite() && *v > 0.5) {
        align_minimax_frame_count_f64(exact_sec)
    } else {
        compute_minimax_length(params.duration_seconds)
    };

    // 36: MiniMaxH3ImageToVideo (handles T2VA when no keyframes attached)
    nodes.insert(
        "36".to_string(),
        json!({
            "inputs": {
                "clip": [clip_id, clip_slot],
                "vae": ["9", 0],
                "prompt": format_video_prompt_for_graph(&params.prompt, params.no_speech),
                "width": width,
                "height": height,
                "length": length
            },
            "class_type": "MiniMaxH3ImageToVideo",
            "_meta": {
                "title": "MiniMax H3 Text-to-Video Conditioning"
            }
        }),
    );

    attach_native_h3_sampling_and_output(
        &mut nodes,
        params,
        &model_id,
        &clip_id,
        clip_slot,
        "36",
        "XAXiX_Video_T2V",
        true,
    );

    Value::Object(nodes)
}

/// 2. Native ComfyUI v0.47.1 graph builder for **Image-to-Video** (I2V)
pub fn build_i2v_workflow(
    params: &CommonVideoParams,
    hw_config: &VideoHardwareConfig,
    first_frame: &str,
) -> Value {
    let mut nodes = Map::new();
    let (model_id, clip_id, clip_slot) = attach_native_h3_core(
        &mut nodes,
        hw_config,
        &params.selected_loras,
        params.pika_turbo_lora_path.as_deref(),
        params.pih3_adapter_path.as_deref(),
    );

    let width = align_minimax_dim(params.width);
    let height = align_minimax_dim(params.height);
    let length = if let Some(exact_sec) = params.exact_duration_seconds.filter(|v| v.is_finite() && *v > 0.5) {
        align_minimax_frame_count_f64(exact_sec)
    } else {
        compute_minimax_length(params.duration_seconds)
    };

    // 101: LoadImage for first frame
    nodes.insert(
        "101".to_string(),
        json!({
            "inputs": {
                "image": first_frame
            },
            "class_type": "LoadImage",
            "_meta": {
                "title": "Initial Start Frame"
            }
        }),
    );

    // 104: Aspect-preserving ImageScale (crop: "center") so MiniMaxH3ImageToVideo never stretches first_frame
    nodes.insert(
        "104".to_string(),
        json!({
            "inputs": {
                "image": ["101", 0],
                "upscale_method": "lanczos",
                "width": width,
                "height": height,
                "crop": "center"
            },
            "class_type": "ImageScale",
            "_meta": {
                "title": "Fit First Frame (No Stretch)"
            }
        }),
    );

    // 103: MiniMaxH3ImageToVideo with first_frame
    nodes.insert(
        "103".to_string(),
        json!({
            "inputs": {
                "clip": [clip_id, clip_slot],
                "vae": ["9", 0],
                "prompt": format_video_prompt_for_graph(&params.prompt, params.no_speech),
                "width": width,
                "height": height,
                "length": length,
                "first_frame": ["104", 0]
            },
            "class_type": "MiniMaxH3ImageToVideo",
            "_meta": {
                "title": "MiniMax H3 Image-to-Video Conditioning"
            }
        }),
    );

    attach_native_h3_sampling_and_output(
        &mut nodes,
        params,
        &model_id,
        &clip_id,
        clip_slot,
        "103",
        "XAXiX_Video_I2V",
        true,
    );

    // Optional AV-latent audio lock for Keyframe-First I2VA lipsync (or silent story shots)
    attach_av_latent_audio_lock(&mut nodes, "103", params, length);

    Value::Object(nodes)
}

/// 3. Native ComfyUI v0.47.1 graph builder for **First & Last Frame** (FL2VA)
pub fn build_fl2va_workflow(
    params: &CommonVideoParams,
    hw_config: &VideoHardwareConfig,
    first_frame: &str,
    last_frame: &str,
) -> Value {
    let mut nodes = Map::new();
    let (model_id, clip_id, clip_slot) = attach_native_h3_core(
        &mut nodes,
        hw_config,
        &params.selected_loras,
        params.pika_turbo_lora_path.as_deref(),
        params.pih3_adapter_path.as_deref(),
    );

    let width = align_minimax_dim(params.width);
    let height = align_minimax_dim(params.height);
    let length = if let Some(exact_sec) = params.exact_duration_seconds.filter(|v| v.is_finite() && *v > 0.5) {
        align_minimax_frame_count_f64(exact_sec)
    } else {
        compute_minimax_length(params.duration_seconds)
    };

    // 101: LoadImage for first frame
    nodes.insert(
        "101".to_string(),
        json!({
            "inputs": {
                "image": first_frame
            },
            "class_type": "LoadImage",
            "_meta": {
                "title": "First Frame"
            }
        }),
    );

    // 102: LoadImage for last frame
    nodes.insert(
        "102".to_string(),
        json!({
            "inputs": {
                "image": last_frame
            },
            "class_type": "LoadImage",
            "_meta": {
                "title": "Last Frame"
            }
        }),
    );

    // 104: Aspect-preserving ImageScale (crop: "center") so MiniMaxH3ImageToVideo never stretches first_frame
    nodes.insert(
        "104".to_string(),
        json!({
            "inputs": {
                "image": ["101", 0],
                "upscale_method": "lanczos",
                "width": width,
                "height": height,
                "crop": "center"
            },
            "class_type": "ImageScale",
            "_meta": {
                "title": "Fit First Frame (No Stretch)"
            }
        }),
    );

    // 105: MiniMaxH3ImageToVideo with first_frame + last_frame
    nodes.insert(
        "105".to_string(),
        json!({
            "inputs": {
                "clip": [clip_id, clip_slot],
                "vae": ["9", 0],
                "prompt": format_video_prompt_for_graph(&params.prompt, params.no_speech),
                "width": width,
                "height": height,
                "length": length,
                "first_frame": ["104", 0],
                "last_frame": ["102", 0]
            },
            "class_type": "MiniMaxH3ImageToVideo",
            "_meta": {
                "title": "MiniMax H3 First-Last Frame Conditioning"
            }
        }),
    );

    attach_native_h3_sampling_and_output(
        &mut nodes,
        params,
        &model_id,
        &clip_id,
        clip_slot,
        "105",
        "XAXiX_Video_FL2VA",
        true,
    );

    Value::Object(nodes)
}

/// Parameters for attaching the last 22 frames (and optional tail audio) of a previous
/// video segment as a continuation guide via native ComfyUI `MiniMaxH3AddGuide` (`frame_idx=0`).
#[derive(Debug, Clone, PartialEq)]
pub struct MiniMaxGuideClip {
    pub video_filename: String,
    pub prev_total_frames: u32,
    pub include_audio: bool,
    pub fps: f64,
}

/// Attaches native ComfyUI `MiniMaxH3AddGuide` (`400..404`) anchoring the last 22 frames
/// (and optionally matching `22 / fps` s audio) at `frame_idx = 0`, and re-wires guider `"21"`.
pub fn attach_minimax_h3_add_guide(
    nodes: &mut Map<String, Value>,
    cond_node_id: &str,
    guide: &MiniMaxGuideClip,
) {
    const OVERLAP: u32 = 22;
    let fps = if guide.fps.is_finite() && guide.fps > 1.0 {
        guide.fps
    } else {
        24.0
    };
    let batch_index = guide.prev_total_frames.saturating_sub(OVERLAP);

    nodes.insert(
        "400".to_string(),
        json!({
            "inputs": { "file": guide.video_filename.trim() },
            "class_type": "LoadVideo",
            "_meta": { "title": "Load Previous Segment (Seamless Guide)" }
        }),
    );
    nodes.insert(
        "401".to_string(),
        json!({
            "inputs": { "video": ["400", 0] },
            "class_type": "GetVideoComponents",
            "_meta": { "title": "Extract Guide Video Components" }
        }),
    );
    nodes.insert(
        "402".to_string(),
        json!({
            "inputs": {
                "image": ["401", 0],
                "batch_index": batch_index,
                "length": OVERLAP
            },
            "class_type": "ImageFromBatch",
            "_meta": { "title": "Last 22 Frames Guide" }
        }),
    );

    let mut guide_inputs = Map::new();
    guide_inputs.insert("positive".to_string(), json!([cond_node_id, 0]));
    guide_inputs.insert("vae".to_string(), json!(["9", 0]));
    guide_inputs.insert("latent".to_string(), json!([cond_node_id, 1]));
    guide_inputs.insert("image".to_string(), json!(["402", 0]));
    guide_inputs.insert("frame_idx".to_string(), json!(0));

    if guide.include_audio {
        let start_sec = ((batch_index as f64 / fps) * 1000.0).round() / 1000.0;
        let dur_sec = ((OVERLAP as f64 / fps) * 1000.0).round() / 1000.0;
        nodes.insert(
            "403".to_string(),
            json!({
                "inputs": {
                    "audio": ["401", 1],
                    "start_index": start_sec,
                    "duration": dur_sec
                },
                "class_type": "TrimAudioDuration",
                "_meta": { "title": "Trim Guide Tail Audio (22 frames)" }
            }),
        );
        guide_inputs.insert("audio_vae".to_string(), json!(["19", 0]));
        guide_inputs.insert("audio".to_string(), json!(["403", 0]));
    }

    nodes.insert(
        "404".to_string(),
        json!({
            "inputs": guide_inputs,
            "class_type": "MiniMaxH3AddGuide",
            "_meta": { "title": "MiniMax H3 Add Guide (Seamless 22f)" }
        }),
    );

    if let Some(n21) = nodes.get_mut("21").and_then(|v| v.get_mut("inputs")) {
        if let Some(map21) = n21.as_object_mut() {
            if map21.contains_key("conditioning") {
                map21.insert("conditioning".to_string(), json!(["404", 0]));
            }
            if map21.contains_key("positive") {
                map21.insert("positive".to_string(), json!(["404", 0]));
            }
        }
    }
}

/// Attaches AV-latent audio locking (`310..316`) onto a MiniMax H3 conditioning node
/// (`"220"` for Ref2VA or `"103"` for I2VA), optionally loading `lock_audio_latent_filename`
/// (32 kHz vocal track for lipsync) or `EmptyAudio` silence (for non-singing story shots).
fn attach_av_latent_audio_lock(
    nodes: &mut Map<String, Value>,
    cond_node_id: &str,
    params: &CommonVideoParams,
    length: u32,
) {
    let lock_audio_opt = params
        .lock_audio_latent_filename
        .as_deref()
        .map(str::trim)
        .filter(|s| !s.is_empty());
    if lock_audio_opt.is_some() || params.lock_silent_audio_latent {
        let fps = params.fps.max(1);
        let clip_dur_sec = ((length as f64 / fps as f64) * 1000.0).round() / 1000.0;
        let mask_width = ((length as f64 * 5.0 / 3.0).round() as u32).max(2);

        nodes.insert(
            "310".to_string(),
            json!({
                "inputs": {
                    "av_latent": [cond_node_id, 1]
                },
                "class_type": "LTXVSeparateAVLatent",
                "_meta": {
                    "title": "Separate AV Latent (Audio Lock)"
                }
            }),
        );

        let audio_src_node: Value = if let Some(lock_aud) = lock_audio_opt {
            nodes.insert(
                "311".to_string(),
                json!({
                    "inputs": {
                        "audio": lock_aud
                    },
                    "class_type": "LoadAudio",
                    "_meta": {
                        "title": "Load Driving Audio (Lipsync Lock)"
                    }
                }),
            );
            let start_idx = params
                .lock_audio_start_sec
                .filter(|v| v.is_finite() && *v >= 0.0)
                .unwrap_or(0.0);
            let start_idx_rounded = (start_idx * 1000.0).round() / 1000.0;
            nodes.insert(
                "312".to_string(),
                json!({
                    "inputs": {
                        "audio": ["311", 0],
                        "start_index": start_idx_rounded,
                        "duration": clip_dur_sec
                    },
                    "class_type": "TrimAudioDuration",
                    "_meta": {
                        "title": "Trim Driving Audio to Clip Length"
                    }
                }),
            );
            json!(["312", 0])
        } else {
            nodes.insert(
                "312".to_string(),
                json!({
                    "inputs": {
                        "duration": clip_dur_sec,
                        "sample_rate": 48000,
                        "channels": 2
                    },
                    "class_type": "EmptyAudio",
                    "_meta": {
                        "title": "Silent Audio (Story Shot Lock)"
                    }
                }),
            );
            json!(["312", 0])
        };

        nodes.insert(
            "313".to_string(),
            json!({
                "inputs": {
                    "audio": audio_src_node,
                    "vae": ["19", 0]
                },
                "class_type": "VAEEncodeAudio",
                "_meta": {
                    "title": "Encode Driving Audio Latent"
                }
            }),
        );
        nodes.insert(
            "314".to_string(),
            json!({
                "inputs": {
                    "value": 0.0,
                    "width": mask_width,
                    "height": 2
                },
                "class_type": "SolidMask",
                "_meta": {
                    "title": "Freeze Audio Latent Mask (0.0)"
                }
            }),
        );
        nodes.insert(
            "315".to_string(),
            json!({
                "inputs": {
                    "samples": ["313", 0],
                    "mask": ["314", 0]
                },
                "class_type": "SetLatentNoiseMask",
                "_meta": {
                    "title": "Apply Audio Lock Noise Mask"
                }
            }),
        );
        nodes.insert(
            "316".to_string(),
            json!({
                "inputs": {
                    "video_latent": ["310", 0],
                    "audio_latent": ["315", 0]
                },
                "class_type": "LTXVConcatAVLatent",
                "_meta": {
                    "title": "Recombine Locked AV Latent"
                }
            }),
        );
        if let Some(n11) = nodes.get_mut("11").and_then(|v| v.get_mut("inputs")) {
            if let Some(map11) = n11.as_object_mut() {
                map11.insert("latent_image".to_string(), json!(["316", 0]));
            }
        }
    }

    // Direct original reference audio into CreateVideo for Music Clip lipsync takes
    // (node "300" for Ref2VA, or node "312"/"311" for I2VA audio-locked lipsync)
    if params.use_ref_audio_direct_output {
        let direct_aud = if nodes.contains_key("300") {
            Some("300")
        } else if nodes.contains_key("311") {
            Some("311")
        } else {
            None
        };
        if let Some(aud_node) = direct_aud {
            nodes.remove("14");
            nodes.remove("14a");
            if let Some(n13) = nodes.get_mut("13").and_then(|v| v.get_mut("inputs")) {
                if let Some(map13) = n13.as_object_mut() {
                    map13.insert("audio".to_string(), json!([aud_node, 0]));
                }
            }
        }
    }
}

/// Hard slot limit for `MiniMaxH3ReferenceToVideo` `ref_images`.
/// ComfyUI's `Autogrow.TemplatePrefix(prefix="ref_image_", min=0, max=9)` creates indices `0..=8`,
/// so 1-based dotted keys `ref_images.ref_image_1..8` are valid and `ref_image_9` raises `TypeError`.
pub const MAX_MINIMAX_H3_REF_IMAGES: usize = 8;

/// 4. Native ComfyUI v0.47.1 graph builder for **Reference-to-Video** (Ref2VA)
/// Supports up to 8 image references (`<Picture 1..8>`), up to 3 video references
/// (`<Video 1..3>` with optional paired `ref_video_audio_1..3`), and up to 3 standalone
/// audio references (`ref_audio_1..3`) via `MiniMaxH3ReferenceToVideo`.
pub fn build_ref2va_workflow(
    params: &CommonVideoParams,
    hw_config: &VideoHardwareConfig,
    references: &[String],
    reference_videos: &[(String, bool)],
    reference_audios: &[String],
) -> Value {
    let mut nodes = Map::new();

    let clamped_refs = if references.len() > MAX_MINIMAX_H3_REF_IMAGES {
        &references[..MAX_MINIMAX_H3_REF_IMAGES]
    } else {
        references
    };
    let valid_ref_videos: Vec<&(String, bool)> = reference_videos
        .iter()
        .filter(|(p, _)| !p.trim().is_empty())
        .take(3)
        .collect();
    // CodecOPSD is strictly for accelerating video references (codec pruning + TAEH3).
    // When NO video references are attached (photo-only Ref2VA), always use native
    // MiniMaxH3ReferenceToVideo + full 4.85 GB Video VAE without TAEH3/BlockSparse/CodecOPSDLoRA
    // so faces and fine textures stay razor-sharp.
    let has_ref_videos = !valid_ref_videos.is_empty();

    let codecopsd_mode = if has_ref_videos {
        match params
            .codec_opsd_mode
            .as_deref()
            .map(str::trim)
            .map(str::to_ascii_lowercase)
            .as_deref()
        {
            Some("extra") => Some("extra"),
            Some("standard") => Some("standard"),
            _ => None,
        }
    } else {
        None
    };
    let use_codecopsd = codecopsd_mode.is_some();
    let is_extra = codecopsd_mode == Some("extra");

    let (model_id, clip_id, clip_slot) = attach_native_h3_core_with_codecopsd(
        &mut nodes,
        hw_config,
        &params.selected_loras,
        codecopsd_mode,
        params.pika_turbo_lora_path.as_deref(),
    );

    let width = align_minimax_dim(params.width);
    let height = align_minimax_dim(params.height);
    let length = if let Some(exact_sec) = params.exact_duration_seconds.filter(|v| v.is_finite() && *v > 0.5) {
        align_minimax_frame_count_f64(exact_sec)
    } else {
        compute_minimax_length(params.duration_seconds)
    };

    let ref_vae_id = if use_codecopsd && is_extra && params.codec_opsd_use_taeh3 {
        nodes.insert(
            "227".to_string(),
            json!({
                "inputs": {
                    "vae_name": TAEH3_VAE_APPROX
                },
                "class_type": "VAELoader",
                "_meta": {
                    "title": "Load TAEH3 Fast Reference Encoder"
                }
            }),
        );
        "227"
    } else {
        "9"
    };

    let ref_image_size = if params.ref_image_size.trim().eq_ignore_ascii_case("max") {
        "max"
    } else {
        "match"
    };

    let mut ref_inputs = Map::new();
    ref_inputs.insert("clip".to_string(), json!([clip_id, clip_slot]));
    ref_inputs.insert("vae".to_string(), json!([ref_vae_id, 0]));
    ref_inputs.insert("audio_vae".to_string(), json!(["19", 0]));
    ref_inputs.insert("prompt".to_string(), json!(format_video_prompt_for_graph(&params.prompt, params.no_speech)));
    ref_inputs.insert("width".to_string(), json!(width));
    ref_inputs.insert("height".to_string(), json!(height));
    ref_inputs.insert("length".to_string(), json!(length));

    if use_codecopsd {
        ref_inputs.insert("codec_pruning".to_string(), json!("default"));
        ref_inputs.insert("drop_rate".to_string(), json!(66));
        ref_inputs.insert("vlm_drop".to_string(), json!(true));
        ref_inputs.insert("picture_size".to_string(), json!("Adjusted (CodecOPSD)"));
        ref_inputs.insert("video_size".to_string(), json!("Adjusted (CodecOPSD)"));
        ref_inputs.insert("vlm_precision".to_string(), json!("bf16"));
    } else {
        ref_inputs.insert("ref_image_size".to_string(), json!(ref_image_size));
    }

    for (idx, ref_img) in clamped_refs.iter().enumerate() {
        let node_id = format!("{}", 201 + idx);
        nodes.insert(
            node_id.clone(),
            json!({
                "inputs": {
                    "image": ref_img
                },
                "class_type": "LoadImage",
                "_meta": {
                    "title": format!("Reference Image {}", idx + 1)
                }
            }),
        );
        // ComfyUI v3 io.Autogrow requires `<group>.<item>` dotted keys: `ref_images.ref_image_1..8`
        ref_inputs.insert(format!("ref_images.ref_image_{}", idx + 1), json!([node_id, 0]));
    }

    // Reference videos (up to 3):
    // - CodecOPSD accepts native `VIDEO` directly from `LoadVideo` for exact codec pruning & frame caching;
    //   when audio is requested, `GetVideoComponents` extracts only `ref_video_audio_{k}`.
    // - Standard ComfyUI `MiniMaxH3ReferenceToVideo` uses `LoadVideo` -> `GetVideoComponents`.
    for (idx, (video_file, include_audio)) in valid_ref_videos.iter().enumerate() {
        let k = idx + 1;
        let load_id = format!("{}", 241 + idx * 2);
        let comp_id = format!("{}", 242 + idx * 2);
        nodes.insert(
            load_id.clone(),
            json!({
                "inputs": {
                    "file": video_file.trim()
                },
                "class_type": "LoadVideo",
                "_meta": {
                    "title": format!("Reference Video {k}")
                }
            }),
        );
        if use_codecopsd {
            ref_inputs.insert(format!("ref_videos.ref_video_{k}"), json!([load_id, 0]));
            if *include_audio {
                nodes.insert(
                    comp_id.clone(),
                    json!({
                        "inputs": {
                            "video": [load_id, 0]
                        },
                        "class_type": "GetVideoComponents",
                        "_meta": {
                            "title": format!("Reference Video Audio {k}")
                        }
                    }),
                );
                ref_inputs.insert(format!("ref_video_audios.ref_video_audio_{k}"), json!([comp_id, 1]));
            }
        } else {
            nodes.insert(
                comp_id.clone(),
                json!({
                    "inputs": {
                        "video": [load_id, 0]
                    },
                    "class_type": "GetVideoComponents",
                    "_meta": {
                        "title": format!("Reference Video Components {k}")
                    }
                }),
            );
            ref_inputs.insert(format!("ref_videos.ref_video_{k}"), json!([comp_id, 0]));
            if *include_audio {
                ref_inputs.insert(format!("ref_video_audios.ref_video_audio_{k}"), json!([comp_id, 1]));
            }
        }
    }

    // Standalone reference audios (up to 3): LoadAudio -> ref_audio_{j}
    for (idx, audio_path) in reference_audios
        .iter()
        .filter(|s| !s.trim().is_empty())
        .take(3)
        .enumerate()
    {
        let j = idx + 1;
        let audio_node_id = format!("{}", 300 + idx);
        nodes.insert(
            audio_node_id.clone(),
            json!({
                "inputs": {
                    "audio": audio_path.trim()
                },
                "class_type": "LoadAudio",
                "_meta": {
                    "title": format!("Load Reference Audio {j}")
                }
            }),
        );
        ref_inputs.insert(format!("ref_audios.ref_audio_{j}"), json!([audio_node_id, 0]));
    }

    nodes.insert(
        "220".to_string(),
        json!({
            "inputs": ref_inputs,
            "class_type": if use_codecopsd { "CodecOPSDRef2VAEncode" } else { "MiniMaxH3ReferenceToVideo" },
            "_meta": {
                "title": if use_codecopsd {
                    "MiniMax H3 Ref2VA (CodecOPSD)"
                } else {
                    "MiniMax H3 Reference-to-Video"
                }
            }
        }),
    );

    attach_native_h3_sampling_and_output(
        &mut nodes,
        params,
        &model_id,
        &clip_id,
        clip_slot,
        "220",
        "XAXiX_Video_Ref2VA",
        false,
    );

    // True Audio-Latent Lock (adapted from Yuliya1310/minimax-h3-workspace):
    // freeze driving vocal track (or silence on non-singing story shots) at 0.0 noise
    // inside the joint AV latent so SamplerCustomAdvanced denoises video in lockstep with audio.
    attach_av_latent_audio_lock(&mut nodes, "220", params, length);

    // Extra Accelerated mode: GPU hardware MP4 encoding via FastSaveVideoCodecOPSD
    if use_codecopsd && is_extra {
        nodes.insert(
            "50".to_string(),
            json!({
                "inputs": {
                    "video": ["13", 0],
                    "filename_prefix": "XAXiX_Video_Ref2VA",
                    "encoder": "auto"
                },
                "class_type": "FastSaveVideoCodecOPSD",
                "_meta": {
                    "title": "Save Video (CodecOPSD NVENC Fast)"
                }
            }),
        );
    }

    Value::Object(nodes)
}

/// Appends a clean neutral `overall_soundscape` / `non_diegetic_music` block when audio is enabled
/// and the user sent a raw manual prompt without MiniMax H3 audio sections, preventing random music/noise hallucination.
pub fn ensure_video_ambient_prompt(prompt: &str, audio_enabled: bool) -> String {
    let trimmed = prompt.trim();
    if !audio_enabled || trimmed.is_empty() {
        return prompt.to_string();
    }
    let lower = trimmed.to_ascii_lowercase();
    if lower.contains("overall_soundscape:") || lower.contains("non_diegetic_music:") {
        return prompt.to_string();
    }
    format!(
        "{trimmed}\n\noverall_soundscape: Natural ambient room tone and subtle realistic physical Foley matching the scene.\n\nnon_diegetic_music: N/A"
    )
}

/// Checks whether dialogue inside `<d>...</d>` tags exceeds ~3.4 words/sec for `duration_sec`,
/// returning a Russian warning string when speech is likely to be rushed or truncated.
pub fn check_dialogue_speech_rate_warning(prompt: &str, duration_sec: f64) -> Option<String> {
    if duration_sec <= 0.5 || !prompt.contains("<d>") {
        return None;
    }
    let mut total_words: usize = 0;
    let mut rest = prompt;
    while let Some(start) = rest.find("<d>") {
        let after = &rest[start + 3..];
        let Some(end) = after.find("</d>") else {
            break;
        };
        let mut inner = after[..end].trim();
        // Strip leading language tag like "[Russian]" or "[English]"
        if inner.starts_with('[') {
            if let Some(close) = inner.find(']') {
                inner = inner[close + 1..].trim();
            }
        }
        total_words += inner.split_whitespace().count();
        rest = &after[end + 4..];
    }
    let max_words = (duration_sec * 3.4).floor().max(4.0) as usize;
    if total_words > max_words {
        Some(format!(
            "В диалогах <d>...</d> обнаружено {total_words} слов для клипа {:.1}с (рекомендуется ≤ {max_words} слов, ~3.4 сл/с) — речь может ускориться или обрезаться.",
            duration_sec
        ))
    } else {
        None
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_video_hardware_preset_resolution() {
        // 1. 8 GB VRAM Tier
        let hw_8gb = resolve_video_hardware_config(8.0, true, false);
        assert_eq!(hw_8gb.unet_filename, UNET_10EROS_TURBO_Q3_K_M);
        assert_eq!(hw_8gb.text_encoder_filename, TEXT_ENCODER_QWEN3_VL_Q2_K);
        assert_eq!(hw_8gb.video_vae_filename, VIDEO_VAE_INT8);
        assert_eq!(hw_8gb.audio_vae_filename, AUDIO_VAE_FP32);
        assert!(hw_8gb.text_encoder_offload_cpu);

        // 2. 12 GB VRAM Tier
        let hw_12gb = resolve_video_hardware_config(12.0, true, false);
        assert_eq!(hw_12gb.unet_filename, UNET_10EROS_TURBO_Q4_K_M);
        assert_eq!(hw_12gb.text_encoder_filename, TEXT_ENCODER_QWEN3_VL_Q4_K);
        assert_eq!(hw_12gb.video_vae_filename, VIDEO_VAE_INT8);
        assert!(!hw_12gb.text_encoder_offload_cpu);

        // 3. 16 GB VRAM Tier (RTX 50xx Blackwell)
        let hw_16gb_rtx50 = resolve_video_hardware_config(16.0, true, true);
        assert_eq!(hw_16gb_rtx50.unet_filename, UNET_10EROS_TURBO_Q5_K_M);
        assert_eq!(hw_16gb_rtx50.text_encoder_filename, TEXT_ENCODER_QWEN3_VL_NVFP4);
        assert_eq!(hw_16gb_rtx50.video_vae_filename, VIDEO_VAE_FP16);
        assert!(hw_16gb_rtx50.use_sage_attention);

        // 4. 16 GB VRAM Tier (AMD / pre-RTX50)
        let hw_16gb_other = resolve_video_hardware_config(16.0, false, false);
        assert_eq!(hw_16gb_other.unet_filename, UNET_10EROS_TURBO_Q5_K_M);
        assert_eq!(hw_16gb_other.text_encoder_filename, TEXT_ENCODER_QWEN3_VL_Q4_K);
        assert!(!hw_16gb_other.use_sage_attention);
        assert!(!hw_16gb_other.text_encoder_offload_cpu);

        // AMD 12 GB must also stay on GPU default device
        let hw_12gb_amd = resolve_video_hardware_config(12.0, false, false);
        assert!(!hw_12gb_amd.text_encoder_offload_cpu);

        // int8_convrot / Qwen3-VL / NVFP4 encoders must never be forced to CPU
        for fname in [
            "qwen3vl_8b_int8_convrot.safetensors",
            "qwen3vl_32b_minimax_h3_nvfp4_awq.safetensors",
            "qwen3_vl_clip.safetensors",
        ] {
            let loader = build_video_clip_loader(fname, true);
            assert_eq!(loader["inputs"]["device"], "default", "must keep {fname} on GPU");
        }

        // 5. 24-32+ GB VRAM Tier
        let hw_24gb = resolve_video_hardware_config(24.0, true, true);
        assert_eq!(hw_24gb.unet_filename, UNET_10EROS_TURBO_INT8);
        assert_eq!(hw_24gb.text_encoder_filename, TEXT_ENCODER_QWEN3_VL_NVFP4);
        assert_eq!(hw_24gb.video_vae_filename, VIDEO_VAE_FP16);
    }

    #[test]
    fn test_build_power_lora_loader_video() {
        let user_lora = LoraSlot::new("my_custom_video_style.safetensors", 0.65);
        let node = build_power_lora_loader_video("7", "8", &[user_lora]);

        assert_eq!(node["class_type"], "Power Lora Loader (rgthree)");
        let inputs = &node["inputs"];
        assert_eq!(inputs["lora_1"]["lora"], "my_custom_video_style.safetensors");
        assert_eq!(inputs["lora_1"]["strength"], 0.65);
        assert_eq!(inputs["lora_1"]["on"], true);
        assert!(inputs.get("lora_2").is_none());
        assert_eq!(inputs["➕ Add Lora"], "");
    }

    #[test]
    fn test_build_power_lora_loader_video_empty_produces_no_lora_slots() {
        let node = build_power_lora_loader_video("7", "8", &[]);
        let inputs = node["inputs"].as_object().expect("inputs must be an object");
        assert!(inputs.get("lora_1").is_none());
    }

    #[test]
    fn test_build_t2v_workflow_validity() {
        let params = CommonVideoParams {
            prompt: "cyberpunk drone flying through neon rain".to_string(),
            selected_loras: vec![
                LoraSlot::new("minimax_h3_turbo_v4_step600_pruned_comfyui.safetensors", 1.0),
                LoraSlot::new(ALWAYS_ON_LORA_MYSTIC, 0.75),
            ],
            enable_audio: true,
            ..Default::default()
        };
        let hw_config = resolve_video_hardware_config(16.0, true, true);
        let wf = build_t2v_workflow(&params, &hw_config);

        let nodes = wf.as_object().expect("workflow must be json object");
        assert_eq!(nodes["7"]["class_type"], "UnetLoaderGGUF");
        assert_eq!(nodes["8"]["class_type"], "CLIPLoader");
        assert_eq!(nodes["8"]["inputs"]["type"], "minimax");
        assert_eq!(nodes["9"]["class_type"], "VAELoader");
        assert_eq!(nodes["19"]["class_type"], "VAELoader");
        assert_eq!(nodes["20"]["class_type"], "MiniMaxH3SigmaShift");
        assert_eq!(nodes["36"]["class_type"], "MiniMaxH3ImageToVideo");
        assert_eq!(nodes["21"]["class_type"], "BasicGuider");
        assert_eq!(nodes["11"]["class_type"], "SamplerCustomAdvanced");
        assert_eq!(nodes["12"]["class_type"], "VAEDecode");
        assert_eq!(nodes["14"]["class_type"], "VAEDecodeAudio");
        assert_eq!(nodes["13"]["class_type"], "CreateVideo");
        assert_eq!(nodes["50"]["class_type"], "SaveVideo");

        // Built-in Turbo UNET filters out external minimax_h3_turbo LoRA, keeps Mystic
        assert_eq!(nodes["18"]["inputs"]["lora_1"]["lora"], ALWAYS_ON_LORA_MYSTIC);
        assert!(nodes["18"]["inputs"].get("lora_2").is_none());
        assert_eq!(nodes["14a"]["class_type"], "AudioAdjustVolume");
        assert_eq!(nodes["14a"]["inputs"]["volume"], json!(-4));
        assert_eq!(nodes["13"]["inputs"]["audio"], json!(["14a", 0]));
    }

    #[test]
    fn test_build_i2v_workflow_validity() {
        let params = CommonVideoParams {
            prompt: "animate character breathing gently".to_string(),
            ..Default::default()
        };
        let hw_config = resolve_video_hardware_config(12.0, true, false);
        let wf = build_i2v_workflow(&params, &hw_config, "start.png");

        let nodes = wf.as_object().unwrap();
        assert_eq!(nodes["8"]["class_type"], "CLIPLoaderGGUF");
        assert!(nodes["8"]["inputs"].get("device").is_none());
        assert_eq!(nodes["101"]["class_type"], "LoadImage");
        assert_eq!(nodes["104"]["class_type"], "ImageScale");
        assert_eq!(nodes["104"]["inputs"]["crop"], "center");
        assert_eq!(nodes["103"]["class_type"], "MiniMaxH3ImageToVideo");
        assert_eq!(nodes["103"]["inputs"]["first_frame"], json!(["104", 0]));
        assert_eq!(nodes["50"]["class_type"], "SaveVideo");
    }

    #[test]
    fn test_build_fl2va_workflow_validity() {
        let params = CommonVideoParams {
            prompt: "smooth keyframe transition between poses".to_string(),
            ..Default::default()
        };
        let hw_config = resolve_video_hardware_config(12.0, true, false);
        let wf = build_fl2va_workflow(&params, &hw_config, "frame1.png", "frame2.png");

        let nodes = wf.as_object().unwrap();
        assert_eq!(nodes["101"]["inputs"]["image"], "frame1.png");
        assert_eq!(nodes["102"]["inputs"]["image"], "frame2.png");
        assert_eq!(nodes["104"]["class_type"], "ImageScale");
        assert_eq!(nodes["105"]["class_type"], "MiniMaxH3ImageToVideo");
        assert_eq!(nodes["105"]["inputs"]["first_frame"], json!(["104", 0]));
        assert_eq!(nodes["105"]["inputs"]["last_frame"], json!(["102", 0]));
        assert_eq!(nodes["50"]["class_type"], "SaveVideo");
    }

    #[test]
    fn test_align_minimax_frame_count_and_duration() {
        assert_eq!(align_minimax_frame_count(5), 124);
        assert_eq!(align_minimax_frame_count(8), 192);
        assert_eq!(align_minimax_frame_count(10), 243);
        assert_eq!(align_minimax_frame_count(15), 362);
        // Clamping beyond 15s stays on 362 (17*21 + 5)
        assert_eq!(align_minimax_frame_count(30), 362);
        // All snapped values satisfy (frames - 5) % 17 == 0
        for s in 1..=15 {
            let f = align_minimax_frame_count(s);
            assert!((5..=362).contains(&f));
            assert_eq!((f - 5) % 17, 0);
        }
        assert!((exact_minimax_duration_sec(5) - (124.0 / 24.0)).abs() < 1e-9);
        assert!((exact_minimax_duration_sec(8) - 8.0).abs() < 1e-9);
        assert!((exact_minimax_duration_sec(10) - (243.0 / 24.0)).abs() < 1e-9);
        assert!((exact_minimax_duration_sec(15) - (362.0 / 24.0)).abs() < 1e-9);
    }

    #[test]
    fn test_build_ref2va_workflow_with_references() {
        let params = CommonVideoParams {
            prompt: "character <Picture 1> walking in room".to_string(),
            ref_image_size: "max".to_string(),
            duration_seconds: 10,
            ..Default::default()
        };
        let hw_config = resolve_video_hardware_config(12.0, true, false);
        let refs = vec![
            "ref1.png".to_string(),
            "ref2.png".to_string(),
            "ref3.png".to_string(),
        ];
        let ref_videos = vec![
            ("clip1.mp4".to_string(), true),
            ("clip2.mp4".to_string(), false),
            ("clip3.mp4".to_string(), true),
            ("clip4_ignored.mp4".to_string(), true),
        ];
        let ref_audios = vec![
            "audio1.wav".to_string(),
            "audio2.mp3".to_string(),
            "audio3.flac".to_string(),
            "audio4_ignored.wav".to_string(),
        ];
        let wf = build_ref2va_workflow(&params, &hw_config, &refs, &ref_videos, &ref_audios);

        let nodes = wf.as_object().unwrap();
        assert_eq!(nodes["201"]["inputs"]["image"], "ref1.png");
        assert_eq!(nodes["202"]["inputs"]["image"], "ref2.png");
        assert_eq!(nodes["203"]["inputs"]["image"], "ref3.png");
        assert_eq!(nodes["220"]["class_type"], "MiniMaxH3ReferenceToVideo");
        assert_eq!(nodes["220"]["inputs"]["ref_image_size"], "max");
        assert_eq!(nodes["220"]["inputs"]["length"], 243);
        assert_eq!(nodes["220"]["inputs"]["ref_images.ref_image_1"], json!(["201", 0]));
        assert_eq!(nodes["220"]["inputs"]["ref_images.ref_image_3"], json!(["203", 0]));

        // Video refs 1..3 via LoadVideo -> GetVideoComponents
        assert_eq!(nodes["241"]["class_type"], "LoadVideo");
        assert_eq!(nodes["241"]["inputs"]["file"], "clip1.mp4");
        assert_eq!(nodes["242"]["class_type"], "GetVideoComponents");
        assert_eq!(nodes["242"]["inputs"]["video"], json!(["241", 0]));
        assert_eq!(nodes["220"]["inputs"]["ref_videos.ref_video_1"], json!(["242", 0]));
        assert_eq!(nodes["220"]["inputs"]["ref_video_audios.ref_video_audio_1"], json!(["242", 1]));

        assert_eq!(nodes["243"]["inputs"]["file"], "clip2.mp4");
        assert_eq!(nodes["220"]["inputs"]["ref_videos.ref_video_2"], json!(["244", 0]));
        assert!(nodes["220"]["inputs"].get("ref_video_audios.ref_video_audio_2").is_none());

        assert_eq!(nodes["245"]["inputs"]["file"], "clip3.mp4");
        assert_eq!(nodes["220"]["inputs"]["ref_videos.ref_video_3"], json!(["246", 0]));
        assert_eq!(nodes["220"]["inputs"]["ref_video_audios.ref_video_audio_3"], json!(["246", 1]));
        assert!(nodes["220"]["inputs"].get("ref_videos.ref_video_4").is_none());

        // Standalone audios 1..3
        assert_eq!(nodes["300"]["class_type"], "LoadAudio");
        assert_eq!(nodes["300"]["inputs"]["audio"], "audio1.wav");
        assert_eq!(nodes["220"]["inputs"]["ref_audios.ref_audio_1"], json!(["300", 0]));
        assert_eq!(nodes["301"]["inputs"]["audio"], "audio2.mp3");
        assert_eq!(nodes["220"]["inputs"]["ref_audios.ref_audio_2"], json!(["301", 0]));
        assert_eq!(nodes["302"]["inputs"]["audio"], "audio3.flac");
        assert_eq!(nodes["220"]["inputs"]["ref_audios.ref_audio_3"], json!(["302", 0]));
        assert!(nodes["220"]["inputs"].get("ref_audios.ref_audio_4").is_none());
    }

    #[test]
    fn test_edge_case_empty_prompt_and_max_references() {
        let params = CommonVideoParams {
            prompt: "   ".to_string(),
            cfg: 2.0,
            negative_prompt: None,
            ref_image_size: "invalid_mode".to_string(),
            ..Default::default()
        };
        let hw_config = resolve_video_hardware_config(12.0, true, false);
        let refs: Vec<String> = (1..=11).map(|i| format!("ref_{i}.png")).collect();

        let wf = build_ref2va_workflow(&params, &hw_config, &refs, &[], &[]);
        let nodes = wf.as_object().unwrap();

        assert_eq!(nodes["220"]["inputs"]["prompt"], DEFAULT_VIDEO_FALLBACK_PROMPT);
        assert_eq!(nodes["220"]["inputs"]["ref_image_size"], "match");
        assert_eq!(nodes["5"]["inputs"]["text"], DEFAULT_VIDEO_NEGATIVE_PROMPT);
        assert_eq!(nodes["21"]["class_type"], "CFGGuider");
        assert!(nodes.contains_key("201"));
        assert!(nodes.contains_key("208"));
        assert!(!nodes.contains_key("209"));
        assert!(!nodes["220"]["inputs"].as_object().unwrap().contains_key("ref_images.ref_image_9"));
    }

    #[test]
    fn test_video_upscale_modes_fast_quality_rtx_vsr() {
        let hw_config = resolve_video_hardware_config(16.0, true, true);

        // 1. Fast mode (Nomos)
        let fast_params = CommonVideoParams {
            width: 896,
            height: 512,
            enable_upscaler: true,
            upscale_mode: Some("fast".to_string()),
            target_width: Some(1920),
            target_height: Some(1080),
            upscaler_model_name: Some("4xNomosWebPhoto_RealPLKSR.pth".to_string()),
            ..Default::default()
        };
        let wf_fast = build_t2v_workflow(&fast_params, &hw_config);
        let n_fast = wf_fast.as_object().unwrap();
        assert_eq!(n_fast["60"]["class_type"], "UpscaleModelLoader");
        assert_eq!(n_fast["61"]["class_type"], "ImageUpscaleWithModel");
        assert_eq!(n_fast["62"]["class_type"], "ImageScale");
        assert_eq!(n_fast["62"]["inputs"]["width"], 1920);
        assert_eq!(n_fast["62"]["inputs"]["height"], 1080);
        assert_eq!(n_fast["13"]["inputs"]["images"], json!(["62", 0]));

        // 2. Quality mode (SeedVR2 TemporalChunk/Merge)
        let qual_params = CommonVideoParams {
            width: 896,
            height: 512,
            enable_upscaler: true,
            upscale_mode: Some("quality".to_string()),
            target_width: Some(1920),
            target_height: Some(1080),
            seedvr2_unet: Some("seedvr2_7b_sharp_fp8_e4m3fn.safetensors".to_string()),
            ..Default::default()
        };
        let wf_qual = build_t2v_workflow(&qual_params, &hw_config);
        let n_qual = wf_qual.as_object().unwrap();
        assert_eq!(n_qual["75"]["class_type"], "SeedVR2TemporalChunk");
        assert_eq!(n_qual["78"]["class_type"], "SeedVR2TemporalMerge");
        assert_eq!(n_qual["80"]["class_type"], "SeedVR2PostProcessing");
        assert_eq!(n_qual["13"]["inputs"]["images"], json!(["80", 0]));

        // 3. RTX VSR mode
        let rtx_params = CommonVideoParams {
            width: 896,
            height: 512,
            enable_upscaler: true,
            upscale_mode: Some("rtx_vsr".to_string()),
            target_width: Some(1920),
            target_height: Some(1080),
            ..Default::default()
        };
        let wf_rtx = build_t2v_workflow(&rtx_params, &hw_config);
        let n_rtx = wf_rtx.as_object().unwrap();
        assert_eq!(n_rtx["60"]["class_type"], "RTXVideoSuperResolution");
        assert_eq!(n_rtx["60"]["inputs"]["resize_type"], "target dimensions");
        assert_eq!(n_rtx["60"]["inputs"]["resize_type.width"], 1920);
        assert_eq!(n_rtx["60"]["inputs"]["resize_type.height"], 1080);
        assert_eq!(n_rtx["13"]["inputs"]["images"], json!(["60", 0]));
    }

    #[test]
    fn test_ref2va_codecopsd_standard_and_extra_wiring() {
        let hw_config = resolve_video_hardware_config(16.0, true, true);
        let refs = vec!["hero.png".to_string()];
        let videos = vec![("dance_24fps.mp4".to_string(), true)];
        let audios = vec!["voice.wav".to_string()];

        // 1. Standard CodecOPSD mode
        let std_params = CommonVideoParams {
            prompt: "Hero dances".to_string(),
            width: 512,
            height: 896,
            duration_seconds: 8,
            codec_opsd_mode: Some("standard".to_string()),
            codec_opsd_use_taeh3: false,
            selected_loras: vec![
                LoraSlot {
                    on: true,
                    name: ALWAYS_ON_LORA_REALISM.to_string(),
                    weight: 1.0,
                },
                LoraSlot {
                    on: true,
                    name: CODECOPSD_REF2VA_LORA.to_string(),
                    weight: 1.0,
                },
            ],
            ..Default::default()
        };
        let wf_std = build_ref2va_workflow(&std_params, &hw_config, &refs, &videos, &audios);
        let n_std = wf_std.as_object().unwrap();

        // System CodecOPSD LoRA must NOT leak into Power Lora Loader ("18")
        assert!(n_std["18"]["inputs"].get("lora_1").is_some());
        assert!(n_std["18"]["inputs"].get("lora_2").is_none());

        // CodecOPSDLoRA ("226") placed after Power Lora Loader ("18") and before MiniMaxH3SigmaShift ("20")
        assert!(!n_std.contains_key("225"));
        assert_eq!(n_std["226"]["class_type"], "CodecOPSDLoRA");
        assert_eq!(n_std["226"]["inputs"]["model"], json!(["18", 0]));
        assert_eq!(n_std["226"]["inputs"]["lora_name"], CODECOPSD_REF2VA_LORA);
        assert_eq!(n_std["226"]["inputs"]["sage_attention"], false);
        assert_eq!(n_std["20"]["inputs"]["model"], json!(["226", 0]));

        // CodecOPSDRef2VAEncode ("220") receives VIDEO directly from LoadVideo ("241") and audio from GetVideoComponents ("242")
        assert_eq!(n_std["220"]["class_type"], "CodecOPSDRef2VAEncode");
        assert_eq!(n_std["220"]["inputs"]["vae"], json!(["9", 0]));
        assert_eq!(n_std["220"]["inputs"]["codec_pruning"], "default");
        assert_eq!(n_std["220"]["inputs"]["vlm_precision"], "bf16");
        assert_eq!(n_std["220"]["inputs"]["ref_videos.ref_video_1"], json!(["241", 0]));
        assert_eq!(n_std["220"]["inputs"]["ref_video_audios.ref_video_audio_1"], json!(["242", 1]));
        assert_eq!(n_std["220"]["inputs"]["ref_images.ref_image_1"], json!(["201", 0]));
        assert_eq!(n_std["220"]["inputs"]["ref_audios.ref_audio_1"], json!(["300", 0]));
        assert_eq!(n_std["50"]["class_type"], "SaveVideo");

        // 2. Extra Accelerated CodecOPSD mode (+ BlockSparseAttention + sage_attention + TAEH3 + FastSaveVideoCodecOPSD)
        let extra_params = CommonVideoParams {
            codec_opsd_mode: Some("extra".to_string()),
            codec_opsd_use_taeh3: true,
            ..std_params
        };
        let wf_ext = build_ref2va_workflow(&extra_params, &hw_config, &refs, &videos, &audios);
        let n_ext = wf_ext.as_object().unwrap();

        assert_eq!(n_ext["225"]["class_type"], "BlockSparseAttention");
        assert_eq!(n_ext["225"]["inputs"]["model"], json!(["18", 0]));
        assert_eq!(n_ext["225"]["inputs"]["selection"], "sol-attn");
        assert_eq!(n_ext["226"]["class_type"], "CodecOPSDLoRA");
        assert_eq!(n_ext["226"]["inputs"]["model"], json!(["225", 0]));
        assert_eq!(n_ext["226"]["inputs"]["sage_attention"], true);
        assert_eq!(n_ext["20"]["inputs"]["model"], json!(["226", 0]));
        assert_eq!(n_ext["227"]["class_type"], "VAELoader");
        assert_eq!(n_ext["227"]["inputs"]["vae_name"], TAEH3_VAE_APPROX);
        assert_eq!(n_ext["220"]["inputs"]["vae"], json!(["227", 0]));
        assert_eq!(n_ext["12"]["inputs"]["vae"], json!(["9", 0]));
        assert_eq!(n_ext["50"]["class_type"], "FastSaveVideoCodecOPSD");
    }

    #[test]
    fn test_standalone_video_upscale_workflows() {
        // 1. RTX VSR FullHD with audio
        let rtx_params = StandaloneVideoUpscaleParams {
            input_video_filename: "clip_src.mp4".to_string(),
            method: "rtx_vsr".to_string(),
            target_preset: "fullhd".to_string(),
            src_width: 1280,
            src_height: 720,
            fps: 24.0,
            has_audio: true,
            upscaler_model_name: None,
            seedvr2_unet: None,
            max_long_side: Some(2560),
            seed: 42,
        };
        let (wf_rtx, tw, th) = build_standalone_video_upscale_workflow(&rtx_params);
        assert_eq!((tw, th), (1920, 1080));
        let n_rtx = wf_rtx.as_object().unwrap();
        assert_eq!(n_rtx["1"]["class_type"], "LoadVideo");
        assert_eq!(n_rtx["2"]["class_type"], "GetVideoComponents");
        assert_eq!(n_rtx["60"]["class_type"], "RTXVideoSuperResolution");
        assert_eq!(n_rtx["13"]["inputs"]["images"], json!(["60", 0]));
        assert_eq!(n_rtx["13"]["inputs"]["audio"], json!(["2", 1]));
        assert_eq!(n_rtx["50"]["class_type"], "SaveVideo");

        // 2. Fast (4xNomos) 2x without audio, capped at 2560
        let nomos_params = StandaloneVideoUpscaleParams {
            input_video_filename: "clip_src.mp4".to_string(),
            method: "fast".to_string(),
            target_preset: "2x".to_string(),
            src_width: 736,
            src_height: 1280,
            fps: 30.0,
            has_audio: false,
            upscaler_model_name: Some("4xNomosWebPhoto_RealPLKSR.pth".to_string()),
            seedvr2_unet: None,
            max_long_side: Some(2560),
            seed: 42,
        };
        let (wf_nomos, nw, nh) = build_standalone_video_upscale_workflow(&nomos_params);
        assert_eq!((nw, nh), (1472, 2560));
        let n_nomos = wf_nomos.as_object().unwrap();
        assert_eq!(n_nomos["60"]["class_type"], "UpscaleModelLoader");
        assert_eq!(n_nomos["61"]["class_type"], "ImageUpscaleWithModel");
        assert_eq!(n_nomos["62"]["class_type"], "ImageScale");
        assert!(n_nomos["13"]["inputs"].get("audio").is_none());
        assert_eq!(n_nomos["13"]["inputs"]["fps"], json!(30.0));

        // 3. Quality (SeedVR2 Video) FullHD with temporal chunking
        let sv_params = StandaloneVideoUpscaleParams {
            input_video_filename: "clip_src.mp4".to_string(),
            method: "quality".to_string(),
            target_preset: "fullhd".to_string(),
            src_width: 896,
            src_height: 512,
            fps: 24.0,
            has_audio: true,
            upscaler_model_name: None,
            seedvr2_unet: Some("seedvr2_7b_sharp_fp8_e4m3fn.safetensors".to_string()),
            max_long_side: Some(1920),
            seed: 99,
        };
        let (wf_sv, sw, sh) = build_standalone_video_upscale_workflow(&sv_params);
        assert_eq!((sw, sh), (1888, 1080));
        let n_sv = wf_sv.as_object().unwrap();
        assert_eq!(n_sv["75"]["class_type"], "SeedVR2TemporalChunk");
        assert_eq!(n_sv["78"]["class_type"], "SeedVR2TemporalMerge");
        assert_eq!(n_sv["80"]["class_type"], "SeedVR2PostProcessing");
        assert_eq!(n_sv["13"]["inputs"]["images"], json!(["80", 0]));
    }

    #[test]
    fn test_build_regenerate_2k_workflow_presets_and_isolation() {
        let hw = VideoHardwareConfig {
            unet_filename: UNET_SINGULARITY_V2_Q5_K_M.to_string(),
            text_encoder_filename: TEXT_ENCODER_QWEN3_VL_Q4_K.to_string(),
            text_encoder_offload_cpu: true,
            auto_unload_text_encoder: true,
            video_vae_filename: VIDEO_VAE_FP16.to_string(),
            audio_vae_filename: AUDIO_VAE_FP32.to_string(),
            supports_latent_upscaler: true,
            use_sage_attention: false,
        };

        // 1. 2K Balanced landscape with audio
        let p2k = Regenerate2kParams {
            input_video_filename: "remaster_src.mp4".to_string(),
            hw_config: hw.clone(),
            regenerate_lora_path: format!("video_loras/Open-H3-Regenerate-2K/{REGENERATE_2K_LORA}"),
            target_resolution: "2k".to_string(),
            detail_preset: "balanced".to_string(),
            prompt: "Cinematic portrait in modern kitchen".to_string(),
            preserve_audio: true,
            has_audio: true,
            src_width: 1280,
            src_height: 736,
            is_h3_draft: true,
            low_vram_tiling: false,
            seed: 12345,
            filename_prefix: None,
        };
        let (wf, w, h) = build_regenerate_2k_workflow(&p2k);
        assert_eq!((w, h), (2560, 1440));
        let n = wf.as_object().unwrap();
        assert_eq!(n["260"]["class_type"], "LoadVideo");
        assert_eq!(n["262"]["class_type"], "OpenH3RegenPrepareDraft");
        assert_eq!(n["262"]["inputs"]["size"], "768p (1344x768)");
        assert_eq!(n["264"]["class_type"], "OpenH3RegenUpscale");
        assert_eq!(n["264"]["inputs"]["resolution"], "2k (2560x1440)");
        assert_eq!(n["264"]["inputs"]["temporal_chunking"], true);
        assert_eq!(n["265"]["class_type"], "OpenH3RegenRefineLatent");
        assert_eq!(n["265"]["inputs"]["audio_mode"], "draft audio (AUDIO input)");
        assert_eq!(n["265"]["inputs"]["audio"], json!(["261", 1]));
        assert_eq!(n["266"]["class_type"], "LoraLoaderModelOnly");
        assert_eq!(n["273"]["class_type"], "BlockSparseAttention");
        assert_eq!(n["273"]["inputs"]["selection"], "sol-attn");
        assert_eq!(n["268"]["inputs"]["model"], json!(["273", 0]));
        assert_eq!(n["267"]["class_type"], "OpenH3RegenSigmas");
        assert_eq!(n["267"]["inputs"]["steps"], 3);
        assert_eq!(n["267"]["inputs"]["start_sigma"], 0.8);
        assert_eq!(n["11"]["class_type"], "SamplerCustomAdvanced");
        assert_eq!(n["271"]["class_type"], "VAEDecodeTiled");
        assert_eq!(n["271"]["inputs"]["samples"], json!(["11", 1]));
        assert_eq!(n["271"]["inputs"]["tile_size"], 1024);
        assert_eq!(n["272"]["class_type"], "OpenH3RegenFinish");
        assert_eq!(n["272"]["inputs"]["audio"], json!(["261", 1]));
        assert_eq!(n["13"]["inputs"]["audio"], json!(["272", 1]));
        assert_eq!(n["50"]["inputs"]["filename_prefix"], "XAXiX_Remaster_2K");
        // Verify strict isolation: NO Pika Flex Turbo LoRA, NO CodecOPSD
        let wf_str = wf.to_string();
        assert!(!wf_str.contains("pika_h3_flex_turbo"));
        assert!(!wf_str.contains("CodecOPSD"));

        // 2. 1080p Gentle portrait without audio, external draft, low-VRAM tiling
        let p1080 = Regenerate2kParams {
            input_video_filename: "ext_clip.mp4".to_string(),
            hw_config: hw,
            regenerate_lora_path: format!("video_loras/Open-H3-Regenerate-2K/{REGENERATE_2K_LORA}"),
            target_resolution: "1080p".to_string(),
            detail_preset: "gentle".to_string(),
            prompt: String::new(),
            preserve_audio: false,
            has_audio: true,
            src_width: 720,
            src_height: 1280,
            is_h3_draft: false,
            low_vram_tiling: true,
            seed: 77,
            filename_prefix: None,
        };
        let (wf2, w2, h2) = build_regenerate_2k_workflow(&p1080);
        assert_eq!((w2, h2), (1080, 1920));
        let n2 = wf2.as_object().unwrap();
        assert_eq!(n2["262"]["inputs"]["size"], "576p (1024x576)");
        assert_eq!(n2["264"]["inputs"]["resolution"], "1080p (1920x1080)");
        assert_eq!(n2["267"]["inputs"]["steps"], 2);
        assert_eq!(n2["267"]["inputs"]["start_sigma"], 0.0);
        assert_eq!(n2["271"]["inputs"]["tile_size"], 512);
        assert!(n2["272"]["inputs"].get("audio").is_none());
        assert!(n2["13"]["inputs"].get("audio").is_none());

        // 3. Ensure REGENERATE_2K_LORA is filtered out from standard video workflows
        let filtered = filter_video_loras(
            &[
                LoraSlot {
                    name: REGENERATE_2K_LORA.to_string(),
                    weight: 1.0,
                    on: true,
                },
                LoraSlot {
                    name: ALWAYS_ON_LORA_REALISM.to_string(),
                    weight: 0.7,
                    on: true,
                },
            ],
            UNET_SINGULARITY_V2_Q5_K_M,
        );
        assert_eq!(filtered.len(), 1);
        assert_eq!(filtered[0].name, ALWAYS_ON_LORA_REALISM);
    }

    #[test]
    fn test_build_character_swap_mask_preview_and_full_workflows() {
        // 1. Mask preview must NOT load MiniMax H3 UNet/CLIP/VAE
        let preview = build_character_swap_mask_preview_workflow(&CharacterSwapMaskPreviewParams {
            input_video_filename: "dance.mp4".to_string(),
            megapixels: 0.6,
            start_sec: 1.0,
            duration_sec: 5.0,
            sam_threshold: 0.35,
            track_hands: true,
            blur: 0.04,
            mask_options: CharacterSwapMaskOptions {
                positive_coords_json: Some(r#"[{"x":320,"y":240}]"#.to_string()),
                exclude_mask_filename: Some("eraser.png".to_string()),
                ..Default::default()
            },
        });
        let pn = preview.as_object().unwrap();
        assert!(!pn.contains_key("7"));
        assert_eq!(pn["703"]["class_type"], "CheckpointLoaderSimple");
        assert_eq!(pn["703"]["inputs"]["ckpt_name"], SAM31_MULTIPLEX_CHECKPOINT);
        assert_eq!(pn["732"]["class_type"], "SAM3_Detect");
        assert_eq!(pn["706"]["class_type"], "SAM3_VideoTrack");
        assert_eq!(pn["706"]["inputs"]["initial_mask"], json!(["732", 0]));
        assert_eq!(pn["736"]["class_type"], "MaskComposite");
        assert_eq!(pn["736"]["inputs"]["operation"], "subtract");
        assert_eq!(pn["712"]["inputs"]["mask"], json!(["736", 0]));
        assert_eq!(pn["708"]["class_type"], "SAM3_VideoTrack");
        assert_eq!(pn["712"]["class_type"], "NodesSwapMannequin");
        assert_eq!(pn["50"]["inputs"]["filename_prefix"], "XAXiX_CharSwap_MaskPreview");

        // 2. Full swap on NVIDIA (Sol-Attn enabled, Pika LoRA attached, 2-stage SplitSigmas + NodesSwapTail)
        let hw = VideoHardwareConfig {
            unet_filename: UNET_SINGULARITY_V2_Q6_K.to_string(),
            text_encoder_filename: TEXT_ENCODER_QWEN3_VL_NVFP4.to_string(),
            text_encoder_offload_cpu: false,
            auto_unload_text_encoder: true,
            video_vae_filename: VIDEO_VAE_INT8.to_string(),
            audio_vae_filename: AUDIO_VAE_FP32.to_string(),
            supports_latent_upscaler: true,
            use_sage_attention: true,
        };
        let wf_nv = build_character_swap_workflow(&CharacterSwapParams {
            input_video_filename: "dance.mp4".to_string(),
            character_image_filename: "hero_sheet.png".to_string(),
            first_frame_filename: Some("first_frame.png".to_string()),
            hw_config: hw.clone(),
            pika_turbo_lora: Some(PIKA_FLEX_TURBO_8STEP_HD_LORA.to_string()),
            enable_sol_attn: true,
            enable_codecopsd: false,
            megapixels: 1.0,
            start_sec: 0.0,
            duration_sec: 6.0,
            sam_threshold: 0.35,
            track_hands: true,
            headroom: 0.1,
            blur: 0.04,
            grow: 40,
            mask_mode: "moving".to_string(),
            preserve_audio: true,
            has_audio: true,
            character_description: "pale aristocrat with long black hair".to_string(),
            scene_description: String::new(),
            steps: 8,
            seed: 42,
            swap_scope: "full".to_string(),
            swap_method: "mask".to_string(),
            swap_lora_filename: None,
            mask_options: CharacterSwapMaskOptions::default(),
        });
        let nn = wf_nv.as_object().unwrap();
        assert_eq!(nn["16"]["class_type"], "LoraLoaderModelOnly");
        assert_eq!(nn["225"]["class_type"], "BlockSparseAttention");
        assert_eq!(nn["20"]["inputs"]["model"], json!(["225", 0]));
        assert_eq!(nn["713"]["class_type"], "NodesSwapEditLatent");
        assert_eq!(nn["716"]["class_type"], "MiniMaxH3ReferenceToVideo");
        assert_eq!(nn["716"]["inputs"]["ref_images.ref_image_1"], json!(["714", 0]));
        assert_eq!(nn["716"]["inputs"]["ref_images.ref_image_2"], json!(["715", 0]));
        assert_eq!(nn["724"]["class_type"], "SplitSigmas");
        assert_eq!(nn["11"]["class_type"], "SamplerCustomAdvanced");
        assert_eq!(nn["725"]["class_type"], "NodesSwapTail");
        assert_eq!(nn["726"]["class_type"], "SamplerCustomAdvanced");
        assert_eq!(nn["50"]["inputs"]["filename_prefix"], "XAXiX_CharSwap");
        assert!(!wf_nv.to_string().contains("CodecOPSD"));
        let prompt_str = nn["716"]["inputs"]["prompt"].as_str().unwrap();
        assert!(prompt_str.contains("subject_definitions:"));
        assert!(prompt_str.contains("NOT the hairstyle"));

        // 3. AMD mode: enable_sol_attn=false must omit BlockSparseAttention ("225")
        let wf_amd = build_character_swap_workflow(&CharacterSwapParams {
            input_video_filename: "dance.mp4".to_string(),
            character_image_filename: "hero_sheet.png".to_string(),
            first_frame_filename: None,
            hw_config: hw,
            pika_turbo_lora: None,
            enable_sol_attn: false,
            enable_codecopsd: false,
            megapixels: 0.6,
            start_sec: 0.0,
            duration_sec: 5.0,
            sam_threshold: 0.35,
            track_hands: false,
            headroom: 0.1,
            blur: 0.04,
            grow: 40,
            mask_mode: "shot".to_string(),
            preserve_audio: false,
            has_audio: false,
            character_description: String::new(),
            scene_description: String::new(),
            steps: 8,
            seed: 42,
            swap_scope: "full".to_string(),
            swap_method: "mask".to_string(),
            swap_lora_filename: None,
            mask_options: CharacterSwapMaskOptions::default(),
        });
        let na = wf_amd.as_object().unwrap();
        assert!(!na.contains_key("225"));
        assert!(!na.contains_key("708"));
        assert_eq!(na["20"]["inputs"]["model"], json!(["7", 0]));
        assert!(na["13"]["inputs"].get("audio").is_none());

        // Maskless Ref2VA LoRA swap mode (preserves fine interactions, no SAM 3.1 / grey mannequin)
        let wf_ref2va = build_character_swap_workflow(&CharacterSwapParams {
            input_video_filename: "iodine.mp4".to_string(),
            character_image_filename: "hero.png".to_string(),
            first_frame_filename: None,
            hw_config: resolve_video_hardware_config(16.0, true, true),
            pika_turbo_lora: Some(PIKA_FLEX_TURBO_8STEP_HD_LORA.to_string()),
            enable_sol_attn: true,
            enable_codecopsd: false,
            megapixels: 0.8,
            start_sec: 0.0,
            duration_sec: 5.0,
            sam_threshold: 0.35,
            track_hands: false,
            headroom: 0.1,
            blur: 0.04,
            grow: 40,
            mask_mode: "moving".to_string(),
            preserve_audio: true,
            has_audio: true,
            character_description: String::new(),
            scene_description: String::new(),
            steps: 8,
            seed: 99,
            swap_scope: "full".to_string(),
            swap_method: "ref2va_lora".to_string(),
            swap_lora_filename: Some("video_loras/h3_character_swap_v1.5.safetensors".to_string()),
            mask_options: CharacterSwapMaskOptions::default(),
        });
        let nr = wf_ref2va.as_object().unwrap();
        assert_eq!(nr["737"]["class_type"], "LoraLoaderModelOnly");
        assert_eq!(nr["737"]["inputs"]["lora_name"], "video_loras/h3_character_swap_v1.5.safetensors");
        assert_eq!(nr["716"]["class_type"], "MiniMaxH3ReferenceToVideo");
        assert_eq!(nr["716"]["inputs"]["ref_videos.ref_video_1"], json!(["703", 0]));
        assert!(!nr.contains_key("712"), "maskless mode must not include grey mannequin node");
        assert!(!nr.contains_key("713"), "maskless mode must not include NodesSwapEditLatent");
        assert!(!nr.contains_key("225"), "maskless mode must not include sol-attn");
    }

    #[test]
    fn test_pih3_t2v_i2v_fl2va_workflow_wiring() {
        let mut hw = resolve_video_hardware_config(16.0, true, true);
        hw.unet_filename = UNET_SINGULARITY_V2_Q5_K_M.to_string();
        let mut params = CommonVideoParams {
            prompt: "Cyberpunk mechanic in rainy garage".to_string(),
            width: 1280,
            height: 736,
            duration_seconds: 5,
            steps: 4,
            cfg: 1.5, // should still force BasicGuider in pi-H3 mode
            model_filename: UNET_SINGULARITY_V2_Q5_K_M.to_string(),
            enable_audio: true,
            pika_turbo_lora_path: Some(PIKA_FLEX_TURBO_8STEP_HD_LORA.to_string()),
            pih3_adapter_path: Some("video_loras\\pi_h3_1_5_4step_dwd_adapter_int8_convrot.safetensors".to_string()),
            pih3_use_dwd: true,
            selected_loras: vec![LoraSlot {
                name: "video_loras\\realism.safetensors".to_string(),
                weight: 0.8,
                on: true,
            }],
            ..Default::default()
        };

        let wf = build_t2v_workflow(&params, &hw);
        let n = wf.as_object().unwrap();
        assert!(!n.contains_key("16"), "pi-H3 must NOT attach Pika Turbo LoRA");
        assert!(!n.contains_key("225"), "pi-H3 must NOT attach sol-attn");
        assert_eq!(n["18"]["class_type"], "Power Lora Loader (rgthree)");
        assert_eq!(n["18"]["inputs"]["model"], json!(["7", 0]));
        assert_eq!(n["25"]["class_type"], "Load LakonLab Adapter");
        assert_eq!(n["25"]["inputs"]["model"], json!(["18", 0]), "user LoRAs must sit BEFORE Load LakonLab Adapter");
        assert_eq!(n["20"]["inputs"]["model"], json!(["25", 0]));
        assert_eq!(n["21"]["class_type"], "BasicGuider");
        assert_eq!(n["23"]["class_type"], "pi-Flow Scheduler");
        assert_eq!(n["23"]["inputs"]["steps"], 4);
        assert_eq!(n["23"]["inputs"]["final_step_size_scale"], 0.5);
        assert_eq!(n["12"]["class_type"], "DWD Decode");
        assert_eq!(n["12"]["inputs"]["samples"], json!(["11", 0]));
        assert_eq!(n["14"]["class_type"], "VAEDecodeAudio");
        assert_eq!(n["14"]["inputs"]["samples"], json!(["11", 0]));

        // Non-DWD (AMD ROCm) uses VAEDecode instead of DWD Decode
        params.pih3_use_dwd = false;
        params.steps = 2;
        let wf_amd = build_i2v_workflow(&params, &hw, "start.png");
        let na = wf_amd.as_object().unwrap();
        assert_eq!(na["23"]["inputs"]["steps"], 2);
        assert_eq!(na["12"]["class_type"], "VAEDecode");

        // Ref2VA must ignore pih3_adapter_path (keep standard Pika/BasicScheduler)
        let wf_r2v = build_ref2va_workflow(&params, &hw, &["hero.png".to_string()], &[], &[]);
        let nr = wf_r2v.as_object().unwrap();
        assert!(!nr.contains_key("25"), "Ref2VA must not attach pi-H3 adapter");
    }

    #[test]
    fn test_character_swap_codecopsd_uses_codecopsd_lora_node() {
        let hw = resolve_video_hardware_config(16.0, false, false);
        let base_params = CharacterSwapParams {
            input_video_filename: "clip.mp4".to_string(),
            character_image_filename: "hero.png".to_string(),
            first_frame_filename: None,
            character_description: "Hero".to_string(),
            scene_description: "Room".to_string(),
            megapixels: 0.6,
            start_sec: 0.0,
            duration_sec: 4.0,
            sam_threshold: 0.4,
            track_hands: false,
            headroom: 0.1,
            blur: 0.04,
            grow: 40,
            mask_mode: "moving".to_string(),
            preserve_audio: true,
            has_audio: true,
            steps: 8,
            seed: 42,
            pika_turbo_lora: Some(PIKA_FLEX_TURBO_8STEP_HD_LORA.to_string()),
            enable_sol_attn: false,
            enable_codecopsd: true,
            hw_config: hw,
            swap_scope: "full".to_string(),
            swap_method: "mask".to_string(),
            swap_lora_filename: None,
            mask_options: CharacterSwapMaskOptions::default(),
        };

        let wf_mask = build_character_swap_workflow(&base_params);
        let nm = wf_mask.as_object().unwrap();
        assert_eq!(nm["738"]["class_type"], "CodecOPSDLoRA");
        assert_eq!(nm["738"]["inputs"]["lora_name"], CODECOPSD_REF2VA_LORA);
        assert_eq!(nm["738"]["inputs"]["strength"], 1.0);
        assert_eq!(nm["738"]["inputs"]["sage_attention"], false);

        let mut ref2va_params = base_params;
        ref2va_params.swap_method = "ref2va_lora".to_string();
        ref2va_params.swap_lora_filename = Some("video_loras/h3_character_swap_v1.5.safetensors".to_string());
        let wf_ref2va = build_character_swap_workflow(&ref2va_params);
        let nr = wf_ref2va.as_object().unwrap();
        assert_eq!(nr["738"]["class_type"], "CodecOPSDLoRA");
        assert_eq!(nr["738"]["inputs"]["lora_name"], CODECOPSD_REF2VA_LORA);
        assert_eq!(nr["738"]["inputs"]["strength"], 1.0);
        assert_eq!(nr["738"]["inputs"]["sage_attention"], false);
    }

    fn mk_test_gpu(name: &str, vram_gb: f64, is_nvidia: bool, is_amd: bool, nvfp4: bool) -> crate::hardware::GpuInfo {
        crate::hardware::GpuInfo {
            name: name.to_string(),
            vram_gb,
            is_nvidia,
            is_amd,
            is_rtx_20_plus: is_nvidia && name.to_ascii_lowercase().contains("rtx"),
            supports_nvfp4: nvfp4,
            supports_sage_attention: is_nvidia && !name.to_ascii_lowercase().contains("rtx 20"),
            vendor_id: if is_nvidia { 0x10DE } else if is_amd { 0x1002 } else { 0 },
            device_id: 0,
        }
    }

    #[test]
    fn test_video_model_selection_by_hardware_preset() {
        let rtx5060ti = mk_test_gpu("NVIDIA GeForce RTX 5060 Ti", 16.0, true, false, true);
        let rtx4070 = mk_test_gpu("NVIDIA GeForce RTX 4070", 12.0, true, false, false);
        let rtx3060 = mk_test_gpu("NVIDIA GeForce RTX 3060", 12.0, true, false, false);
        let rx9070 = mk_test_gpu("AMD Radeon RX 9070", 16.0, false, true, false);
        let rx7900xtx = mk_test_gpu("AMD Radeon RX 7900 XTX", 24.0, false, true, false);

        for g in [&rtx5060ti, &rtx4070, &rtx3060, &rx9070, &rx7900xtx] {
            assert!(supports_v3_prism_video_models(g), "expected V3/PRISM for {}", g.name);
            assert_eq!(resolve_primary_video_unet_for_gpu(g).0, UNET_SINGULARITY_V3_W4A8);
            assert_eq!(resolve_adult_video_unet_for_gpu(g).0, UNET_PRISM_DMAD_W6A8);
        }

        let rtx4060_8 = mk_test_gpu("NVIDIA GeForce RTX 4060", 8.0, true, false, false);
        let rtx2080ti = mk_test_gpu("NVIDIA GeForce RTX 2080 Ti", 11.0, true, false, false);
        let rx6800 = mk_test_gpu("AMD Radeon RX 6800", 16.0, false, true, false);
        let rx7700xt = mk_test_gpu("AMD Radeon RX 7700 XT", 12.0, false, true, false);
        let cpu = mk_test_gpu("CPU Fallback", 0.0, false, false, false);

        for g in [&rtx4060_8, &rtx2080ti, &rx6800, &rx7700xt, &cpu] {
            assert!(!supports_v3_prism_video_models(g), "expected legacy GGUF for {}", g.name);
            assert!(resolve_primary_video_unet_for_gpu(g).0.ends_with(".gguf"));
            assert!(resolve_adult_video_unet_for_gpu(g).0.ends_with(".gguf"));
        }
    }

    #[test]
    fn test_video_model_fallback_to_v2_and_10eros_when_v3_missing() {
        let dir = std::env::temp_dir().join(format!("xaxix_v3_fb_{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).unwrap();
        let gpu = mk_test_gpu("NVIDIA GeForce RTX 5060 Ti", 16.0, true, false, true);

        std::fs::write(dir.join(UNET_SINGULARITY_V2_Q6_K), b"v2").unwrap();
        std::fs::write(dir.join(UNET_10EROS_TURBO_Q5_K_M), b"eros").unwrap();

        assert_eq!(resolve_active_video_unet(&dir, &gpu, None), ("singularity_v2", UNET_SINGULARITY_V2_Q6_K));
        assert_eq!(resolve_active_video_unet(&dir, &gpu, Some("10eros_turbo")), ("10eros_turbo", UNET_10EROS_TURBO_Q5_K_M));

        std::fs::write(dir.join(UNET_SINGULARITY_V3_W4A8), b"v3").unwrap();
        std::fs::write(dir.join(UNET_PRISM_DMAD_W6A8), b"prism").unwrap();

        assert_eq!(resolve_active_video_unet(&dir, &gpu, None), ("singularity_v3", UNET_SINGULARITY_V3_W4A8));
        assert_eq!(resolve_active_video_unet(&dir, &gpu, Some("10eros_turbo")), ("prism_dmad", UNET_PRISM_DMAD_W6A8));

        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn test_remaster_2k_forces_clean_base_when_prism_installed() {
        let dir = std::env::temp_dir().join(format!("xaxix_remaster_clean_{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).unwrap();
        let gpu = mk_test_gpu("NVIDIA GeForce RTX 5060 Ti", 16.0, true, false, true);

        // PRISM + Singularity V2 -> must force V2 clean base
        std::fs::write(dir.join(UNET_PRISM_DMAD_W6A8), b"prism").unwrap();
        std::fs::write(dir.join(UNET_SINGULARITY_V2_Q5_K_M), b"v2").unwrap();
        assert_eq!(
            resolve_clean_base_video_unet_for_remaster(&dir, &gpu),
            Some((UNET_SINGULARITY_V2_Q5_K_M, true))
        );

        // Adding Singularity V3 -> must prefer V3 clean base
        std::fs::write(dir.join(UNET_SINGULARITY_V3_W4A8), b"v3").unwrap();
        assert_eq!(
            resolve_clean_base_video_unet_for_remaster(&dir, &gpu),
            Some((UNET_SINGULARITY_V3_W4A8, true))
        );

        // Only PRISM left -> falls back with is_clean = false
        std::fs::remove_file(dir.join(UNET_SINGULARITY_V2_Q5_K_M)).unwrap();
        std::fs::remove_file(dir.join(UNET_SINGULARITY_V3_W4A8)).unwrap();
        assert_eq!(
            resolve_clean_base_video_unet_for_remaster(&dir, &gpu),
            Some((UNET_PRISM_DMAD_W6A8, false))
        );

        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn test_baked_turbo_unet_blocks_pika_pih3_and_caps_realism_slider() {
        assert!(is_baked_turbo_unet(UNET_PRISM_DMAD_W6A8));
        assert!(is_baked_turbo_unet(UNET_10EROS_TURBO_Q5_K_M));
        assert!(is_baked_turbo_unet("Minimax-h3_TurboFusion8s_pruned_int8_convrot.safetensors"));
        assert!(is_baked_turbo_unet("10Eros_Max_PikaFlex_0.85_int8HQ.safetensors"));
        assert!(!is_baked_turbo_unet(UNET_SINGULARITY_V3_W4A8));
        assert!(!is_baked_turbo_unet(UNET_SINGULARITY_V2_Q5_K_M));

        let loras = vec![
            LoraSlot {
                name: PIKA_FLEX_TURBO_8STEP_HD_LORA.to_string(),
                weight: 1.0,
                on: true,
            },
            LoraSlot {
                name: ALWAYS_ON_LORA_REALISM.to_string(),
                weight: 1.0,
                on: true,
            },
        ];
        let filtered_prism = filter_video_loras(&loras, UNET_PRISM_DMAD_W6A8);
        assert_eq!(filtered_prism.len(), 1);
        assert!((filtered_prism[0].weight - 0.35).abs() < 1e-6);

        let filtered_v3 = filter_video_loras(&loras, UNET_SINGULARITY_V3_W4A8);
        assert_eq!(filtered_v3.len(), 2);
        assert!((filtered_v3[1].weight - 1.0).abs() < 1e-6);

        let mut hw = resolve_video_hardware_config(16.0, true, true);
        hw.unet_filename = UNET_PRISM_DMAD_W6A8.to_string();
        let params = CommonVideoParams {
            prompt: "test".to_string(),
            steps: 4,
            cfg: 1.0,
            sampler: "euler".to_string(),
            scheduler: "beta57".to_string(),
            model_filename: UNET_PRISM_DMAD_W6A8.to_string(),
            pika_turbo_lora_path: Some(PIKA_FLEX_TURBO_8STEP_HD_LORA.to_string()),
            pih3_adapter_path: Some("pih3_4step.safetensors".to_string()),
            selected_loras: loras,
            ..Default::default()
        };
        let wf = build_t2v_workflow(&params, &hw);
        let nodes = wf.as_object().unwrap();
        assert!(!nodes.contains_key("16"), "node 16 (Pika) must be omitted on PRISM");
        assert!(!nodes.contains_key("25"), "node 25 (pi-H3) must be omitted on PRISM");
        assert_eq!(nodes["23"]["inputs"]["scheduler"], "beta57");

        let swap_params = CharacterSwapParams {
            input_video_filename: "in.mp4".to_string(),
            character_image_filename: "hero.png".to_string(),
            first_frame_filename: None,
            character_description: "Hero".to_string(),
            scene_description: "Room".to_string(),
            megapixels: 0.6,
            start_sec: 0.0,
            duration_sec: 4.0,
            sam_threshold: 0.4,
            track_hands: false,
            headroom: 0.1,
            blur: 0.04,
            grow: 40,
            mask_mode: "moving".to_string(),
            preserve_audio: true,
            has_audio: true,
            steps: 8,
            seed: 42,
            pika_turbo_lora: Some(PIKA_FLEX_TURBO_8STEP_HD_LORA.to_string()),
            enable_sol_attn: false,
            enable_codecopsd: false,
            hw_config: hw,
            swap_scope: "full".to_string(),
            swap_method: "ref2va_lora".to_string(),
            swap_lora_filename: Some("video_loras/h3_character_swap_v1.5.safetensors".to_string()),
            mask_options: CharacterSwapMaskOptions::default(),
        };
        let swap_wf = build_character_swap_ref2va_lora_workflow(&swap_params);
        assert!(
            !swap_wf.as_object().unwrap().contains_key("16"),
            "char_swap ref2va_lora must omit Pika node 16 on PRISM"
        );
    }

    #[test]
    fn test_safetensors_video_unet_uses_native_unet_loader() {
        let v3_loader = build_video_unet_loader(UNET_SINGULARITY_V3_W4A8);
        assert_eq!(v3_loader["class_type"], "UNETLoader");
        assert_eq!(v3_loader["inputs"]["unet_name"], UNET_SINGULARITY_V3_W4A8);

        let prism_loader = build_video_unet_loader(UNET_PRISM_DMAD_W6A8);
        assert_eq!(prism_loader["class_type"], "UNETLoader");
        assert_eq!(prism_loader["inputs"]["unet_name"], UNET_PRISM_DMAD_W6A8);

        let v2_loader = build_video_unet_loader(UNET_SINGULARITY_V2_Q5_K_M);
        assert_eq!(v2_loader["class_type"], "UnetLoaderGGUF");
    }

    #[test]
    fn test_video_no_speech_prompt_injection_and_dedup() {
        let raw = "A woman standing by a rainy window";
        assert_eq!(apply_video_no_speech_prompt(raw, false), raw);

        let once = apply_video_no_speech_prompt(raw, true);
        assert!(once.contains("silent scene, closed mouth, no speaking"));
        assert!(once.contains("no lip movement"));
        assert!(once.contains("ambient sound only"));

        // Must not duplicate when called again
        let twice = apply_video_no_speech_prompt(&once, true);
        assert_eq!(twice, once);

        // Structured prompt: directive placed before overall_soundscape
        let structured = "Close-up portrait\n\noverall_soundscape: soft rain";
        let with_ns = apply_video_no_speech_prompt(structured, true);
        let dir_pos = with_ns.find("no lip movement").unwrap();
        let snd_pos = with_ns.find("overall_soundscape:").unwrap();
        assert!(dir_pos < snd_pos);

        // Graph builders inject directive into node prompt
        let mut hw = resolve_video_hardware_config(16.0, true, true);
        hw.unet_filename = UNET_SINGULARITY_V3_W4A8.to_string();
        let params = CommonVideoParams {
            prompt: "Portrait in warm sunlight".to_string(),
            no_speech: true,
            ..Default::default()
        };
        let t2v = build_t2v_workflow(&params, &hw);
        let t2v_p = t2v["36"]["inputs"]["prompt"].as_str().unwrap();
        assert!(t2v_p.contains("no lip movement"));
        assert!(t2v_p.contains("no speaking"));

        let i2v = build_i2v_workflow(&params, &hw, "start.png");
        let i2v_p = i2v["103"]["inputs"]["prompt"].as_str().unwrap();
        assert!(i2v_p.contains("no lip movement"));
        assert!(i2v_p.contains("closed mouth"));
    }
}
