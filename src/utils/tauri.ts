import pkg from "../../package.json";
import { HardwarePreset, SystemSpecs } from "../types/hardware";
import { ComponentStatusItem, WorkspaceConfig } from "../types/installer";
import { LoraRegistryItem, LoraRegistryResponse } from "../types/lora";
import { EnhancePromptRequest, EnhancePromptResult } from "../types/prompt";
import {
  CharacterSheetPanelsResponse,
  CharacterSheetParams,
  CharacterSheetSpec,
  GenerationCompletePayload,
  GenerationErrorPayload,
  GenerationProgressPayload,
  GenerationStatus,
  ImageGenerateRequest,
  LayoutPreset,
  StylePreset,
  VideoGenerateRequest,
} from "../types/generation";
import { AssetFilter, AssetRecord, GenerationSidecarConfig } from "../types/gallery";
import {
  DirectorModuleStatus,
  DirectorProject,
  DirectorScene,
  DirectorTake,
  DirectorInstallProgress,
  DirectorRenderProgressPayload,
  DirectorMusicAnalysis,
  DirectorScriptBibleResult,
  DirectorScriptAuditResult,
  ProjectMode,
  ShotFixKind,
  SplitSceneSpec,
} from "../types/director";

export function isTauri(): boolean {
  return typeof window !== "undefined" && "__TAURI_INTERNALS__" in window;
}

export async function getAppDisplayVersion(): Promise<string> {
  if (isTauri()) {
    try {
      const { getVersion } = await import("@tauri-apps/api/app");
      const ver = await getVersion();
      if (ver) {
        return `v${ver.replace("-", "_")}`;
      }
    } catch (e) {
      console.warn("Не удалось получить версию через Tauri getVersion:", e);
    }
  }
  return `v${pkg.version.replace("-", "_")}`;
}

export const MOCK_SYSTEM_SPECS: SystemSpecs = {
  cpu_brand: "AMD Ryzen 5 7600X 6-Core Processor",
  cpu_cores: 12,
  total_ram_gb: 31.13,
  available_ram_gb: 16.45,
  disks: [
    {
      name: "Local Disk (C:)",
      mount_point: "C:\\",
      total_space_gb: 953.86,
      available_space_gb: 208.42,
      is_removable: false,
      file_system: "NTFS",
      drive_type: "NVMe SSD",
    },
    {
      name: "Samsung SSD 990 (G:)",
      mount_point: "G:\\",
      total_space_gb: 1907.71,
      available_space_gb: 277.62,
      is_removable: false,
      file_system: "NTFS",
      drive_type: "NVMe SSD",
    },
    {
      name: "SATA SSD (I:)",
      mount_point: "I:\\",
      total_space_gb: 465.76,
      available_space_gb: 255.19,
      is_removable: false,
      file_system: "NTFS",
      drive_type: "SATA SSD",
    },
    {
      name: "Archive HDD (D:)",
      mount_point: "D:\\",
      total_space_gb: 931.51,
      available_space_gb: 142.30,
      is_removable: false,
      file_system: "NTFS",
      drive_type: "HDD",
    },
    {
      name: "Media HDD (E:)",
      mount_point: "E:\\",
      total_space_gb: 3726.02,
      available_space_gb: 890.12,
      is_removable: false,
      file_system: "NTFS",
      drive_type: "HDD",
    },
  ],
  gpu: {
    name: "NVIDIA GeForce RTX 5060 Ti",
    vram_gb: 15.67,
    is_nvidia: true,
    is_amd: false,
    is_rtx_20_plus: true,
    supports_nvfp4: true,
    vendor_id: 0x10de,
    device_id: 0x2900,
  },
  all_gpus: [
    {
      name: "NVIDIA GeForce RTX 5060 Ti",
      vram_gb: 15.67,
      is_nvidia: true,
      is_amd: false,
      is_rtx_20_plus: true,
      supports_nvfp4: true,
      vendor_id: 0x10de,
      device_id: 0x2900,
    },
  ],
  recommended_path: "G:\\XAXiX_Workspace",
  preset: {
    id: "nvidia_rtx50_16gb",
    name: "NVIDIA RTX 50 (Blackwell NVFP4 + SageAttention)",
    backend: "CUDA (SageAttention + NVFP4)",
    flux2_unet: "flux-2-klein-9b-Q8_0.gguf",
    qwen21_unet: "step90000-INT8-ConvRot-comfy.safetensors",
    qwen21_clip: "qwen3vl_8b_int8_convrot.safetensors",
    qwen21_vae: "qwen_image_21_vae_bf16.safetensors",
    qwen21_turbo_lora: "chatrlabs-omni-turbo-8step-fp32.safetensors",
    ideogram46_unet: "ideogram_4.6_int8_convrot.safetensors",
    flux2_clip: "flux2-klein-9b-uncensored-text-encoder-q5_k_m.gguf",
    flux2_vae: "flux2-vae.safetensors",
    flux2_snofs_lora: "klein_snofs_v1_4.safetensors",
    minimax_h3_quant: "U16G (INT8 + Q4_0)",
    minimax_h3_text_encoder: "Qwen3-VL-32B (NVFP4, auto-unload)",
    comfy_args: ["--use-sage-attention", "--highvram"],
    description: "Максимальная скорость и качество: нативный NVFP4, SageAttention и Turbo LoRA (4-8 шагов)",
  },
};

export async function fetchSystemSpecs(): Promise<SystemSpecs> {
  if (isTauri()) {
    const { invoke } = await import("@tauri-apps/api/core");
    return await invoke<SystemSpecs>("get_system_specs");
  }
  return MOCK_SYSTEM_SPECS;
}

export async function pickWorkspaceFolder(currentPath: string): Promise<string | null> {
  if (isTauri()) {
    try {
      const { open } = await import("@tauri-apps/plugin-dialog");
      const selected = await open({
        directory: true,
        multiple: false,
        defaultPath: currentPath,
        title: "Выберите папку для XAXiX_Workspace",
      });
      return typeof selected === "string" ? selected : null;
    } catch (e) {
      console.warn("Folder dialog error:", e);
      return null;
    }
  }
  const promptVal = window.prompt("Введите путь к рабочей папке XAXiX Studio:", currentPath);
  return promptVal || null;
}

export async function getComponentsStatus(
  workspacePath: string,
  preset?: HardwarePreset
): Promise<ComponentStatusItem[]> {
  if (isTauri()) {
    const { invoke } = await import("@tauri-apps/api/core");
    return await invoke<ComponentStatusItem[]>("get_components_status", {
      workspacePath,
    });
  }

  // Browser mock fallback matching downloader.rs
  return [
    {
      id: "core_comfyui",
      name: "ComfyUI Portable Core",
      category: "core",
      installed: true,
      path: `${workspacePath}\\comfyui\\ComfyUI\\main.py`,
      size_display: "~4.8 GB",
      status_text: "Установлен",
    },
    {
      id: "core_llama",
      name: "llama.cpp Executables",
      category: "core",
      installed: true,
      path: `${workspacePath}\\llama_cpp\\llama-server.exe`,
      size_display: "~45 MB",
      status_text: "Установлен",
    },
    {
      id: "core_llama_cudart",
      name: "llama.cpp CUDA Runtime (GPU Acceleration)",
      category: "core",
      installed: true,
      path: `${workspacePath}\\llama_cpp\\cudart64_12.dll`,
      size_display: "~373 MB",
      status_text: "Установлен",
    },
    {
      id: "core_llm_model",
      name: "Qwen3.5-35B-A3B Uncensored (IQ4_XS MoE)",
      category: "core",
      installed: true,
      path: `${workspacePath}\\models\\llm\\Qwen3.5-35B-A3B-Uncensored-HauhauCS-Aggressive-IQ4_XS.gguf`,
      size_display: "~17.4 GB",
      status_text: "Установлен",
    },
    {
      id: "core_llm_mmproj",
      name: "Qwen3.5-35B-A3B Visual Projector (mmproj F16)",
      category: "core",
      installed: true,
      path: `${workspacePath}\\models\\llm\\mmproj-Qwen3.5-35B-A3B-Uncensored-HauhauCS-Aggressive-f16.gguf`,
      size_display: "~858 MB",
      status_text: "Установлен",
    },
    {
      id: "node_rgthree",
      name: "rgthree-comfy (Power Lora Loader)",
      category: "node",
      installed: true,
      path: `${workspacePath}\\comfyui\\ComfyUI\\custom_nodes\\rgthree-comfy`,
      size_display: "~15 MB",
      status_text: "Установлен",
    },
    {
      id: "node_gguf",
      name: "ComfyUI-GGUF Support",
      category: "node",
      installed: true,
      path: `${workspacePath}\\comfyui\\ComfyUI\\custom_nodes\\ComfyUI-GGUF`,
      size_display: "~8 MB",
      status_text: "Установлен",
    },
    {
      id: "node_snapref_moss",
      name: "ComfyUI-SnapRef-Moss (+ onnxruntime)",
      category: "node",
      installed: false,
      path: `${workspacePath}\\comfyui\\ComfyUI\\custom_nodes\\ComfyUI-SnapRef-Moss`,
      size_display: "~15 MB",
      status_text: "Отсутствует",
    },
    {
      id: "photo_unet",
      name: `FLUX.2 klein 9B UNet (${preset?.flux2_unet || "flux-2-klein-9b-Q8_0.gguf"})`,
      category: "photo",
      installed: true,
      path: `${workspacePath}\\models\\diffusion_models\\${preset?.flux2_unet || "flux-2-klein-9b-Q8_0.gguf"}`,
      size_display: "~9.8 GB",
      status_text: "Установлен",
    },
    {
      id: "photo_moss_unet",
      name: "PornMaster Moss MIX_V2 (PornMaster_Moss_MIX_V2_int8_convrot.safetensors)",
      category: "photo",
      installed: false,
      path: `${workspacePath}\\models\\diffusion_models\\PornMaster_Moss_MIX_V2_int8_convrot.safetensors`,
      size_display: "~5.04 GB",
      status_text: "Отсутствует",
    },
    {
      id: "photo_moss_clip",
      name: "MOSS-Image Qwen3.5-9B Uncensored CLIP (int8_convrot)",
      category: "photo",
      installed: false,
      path: `${workspacePath}\\models\\clip\\qwen3.5_9b_ultra_uncensored_heretic_int8_convrot.safetensors`,
      size_display: "~9.08 GB",
      status_text: "Отсутствует",
    },
    {
      id: "lora_moss_edit",
      name: "MOSS-Image Edit LoRA (rank64, для Edit)",
      category: "photo",
      installed: false,
      path: `${workspacePath}\\loras\\moss_loras\\moss_image_edit_lora_rank_64_bf16\\moss_image_edit_lora_rank_64_bf16.safetensors`,
      size_display: "~284 MB",
      status_text: "Отсутствует",
    },
    {
      id: "lora_moss_snapref",
      name: "SnapRef-Moss Reference Adapter (Ref2Img & Карта персонажа)",
      category: "photo",
      installed: false,
      path: `${workspacePath}\\comfyui\\ComfyUI\\models\\snapref_moss\\snapref_moss_v1_pre1_fp8.safetensors`,
      size_display: "~180 MB",
      status_text: "Отсутствует",
    },
    {
      id: "photo_ideogram46_unet",
      name: `Ideogram 4.6 Dev (${preset?.ideogram46_unet || "ideogram_4.6_int8_convrot.safetensors"})`,
      category: "photo",
      installed: false,
      path: `${workspacePath}\\models\\diffusion_models\\${preset?.ideogram46_unet || "ideogram_4.6_int8_convrot.safetensors"}`,
      size_display: "~8.9 GB",
      status_text: "Отсутствует",
    },
    {
      id: "photo_qwen21_unet",
      name: `Qwen Image 2.1 NSFW Omni UNet (${preset?.qwen21_unet || "step90000-INT8-ConvRot-comfy.safetensors"})`,
      category: "photo",
      installed: false,
      path: `${workspacePath}\\models\\diffusion_models\\${preset?.qwen21_unet || "step90000-INT8-ConvRot-comfy.safetensors"}`,
      size_display: "~6.76 GB",
      status_text: "Отсутствует",
    },
    {
      id: "photo_qwen21_clip",
      name: `Qwen3-VL 8B Text Encoder (${preset?.qwen21_clip || "qwen3vl_8b_int8_convrot.safetensors"})`,
      category: "photo",
      installed: false,
      path: `${workspacePath}\\models\\clip\\${preset?.qwen21_clip || "qwen3vl_8b_int8_convrot.safetensors"}`,
      size_display: "~8.71 GB",
      status_text: "Отсутствует",
    },
    {
      id: "photo_qwen21_vae",
      name: `Qwen Image 2.1 64-ch VAE (${preset?.qwen21_vae || "qwen_image_21_vae_bf16.safetensors"})`,
      category: "photo",
      installed: false,
      path: `${workspacePath}\\models\\vae\\${preset?.qwen21_vae || "qwen_image_21_vae_bf16.safetensors"}`,
      size_display: "~645 MB",
      status_text: "Отсутствует",
    },
    {
      id: "photo_qwen21_turbo_lora",
      name: `Qwen Image 2.1 Turbo 8-step LoRA (${preset?.qwen21_turbo_lora || "chatrlabs-omni-turbo-8step-fp32.safetensors"})`,
      category: "photo",
      installed: false,
      path: `${workspacePath}\\loras\\qwen21_loras\\${preset?.qwen21_turbo_lora || "chatrlabs-omni-turbo-8step-fp32.safetensors"}`,
      size_display: "~645 MB",
      status_text: "Отсутствует",
    },
    {
      id: "photo_clip",
      name: `CLIP Text Encoder (${preset?.flux2_clip || "Qwen3-8B Abliterated"})`,
      category: "photo",
      installed: true,
      path: `${workspacePath}\\models\\clip\\${preset?.flux2_clip || "flux2-klein-9b-uncensored-text-encoder-q5_k_m.gguf"}`,
      size_display: "~5.6 GB",
      status_text: "Установлен",
    },
    {
      id: "lora_flux2_snofs",
      name: "SNOFS v1.4 (FLUX.2 klein 9B NSFW Core)",
      category: "photo",
      installed: true,
      path: `${workspacePath}\\loras\\klein_snofs_v1_4.safetensors`,
      size_display: "~1.0 GB",
      status_text: "Установлен",
    },
    {
      id: "video_fl2va",
      name: "MiniMax H3-Base-FL2VA (T2V/I2V)",
      category: "video",
      installed: false,
      path: `${workspacePath}\\models\\minimax\\H3-Base-FL2VA.safetensors`,
      size_display: "~11.5 GB",
      status_text: "Отсутствует",
    },
    {
      id: "lora_mmh3_turbo",
      name: "MiniMax H3 Turbo V4 Base LoRA",
      category: "video",
      installed: false,
      path: `${workspacePath}\\loras\\minimax_h3_turbo_v4_step600_pruned_comfyui.safetensors`,
      size_display: "~592 MB",
      status_text: "Отсутствует",
    },
  ];
}

export async function extractPromptFromImage(
  imagePath: string,
  workspacePath: string,
  characterOnly = false,
  uiLanguage?: "ru" | "en"
): Promise<string> {
  if (isTauri()) {
    const { invoke } = await import("@tauri-apps/api/core");
    return await invoke<string>("extract_prompt_from_image", {
      imagePath,
      workspacePath,
      characterOnly,
      uiLanguage: uiLanguage ?? getStoredUiLanguage(),
    });
  }
  await new Promise((r) => setTimeout(r, 600));
  return characterOnly
    ? "Мужчина среднего возраста со светло-русыми волосами, собранными в хвост, густой бородой и спокойным взглядом."
    : "Реалистичная фотография, снятая на уровне глаз в мягком дневном свете у окна.";
}

export interface EditSmartPresetSummary {
  id: string;
  name_ru: string;
  badge_ru: string;
  description_ru: string;
  icon: string;
  mask_policy: string;
}

export type EditTextMode =
  | "preserve"
  | "clear_bubbles"
  | "remove_all_text"
  | "remove_all_and_bubbles"
  | "off";

export interface ApplyEditSmartPresetOptionsPayload {
  physique?: string;
  outfit_variant?: string;
  boost_vascularity?: boolean;
  protect_face_hair?: boolean;
  anime_style?: string;
  selfie_angle?: string;
  camera_style?: string;
  lighting_mood?: string;
  age_delta?: number;
  age_source_mode?: "auto" | "manual";
  age_source_years?: number;
  age_shift_years?: number;
  outfit_zone?: string;
  outfit_style?: string;
  use_auto_mask?: boolean;
  censor_type?: string;
  decensor_style?: string;
}

export interface ApplyEditSmartPresetRequest {
  preset_id: string;
  image_path: string;
  workspace_path: string;
  engine: string;
  user_hint?: string | null;
  has_mask?: boolean;
  text_mode?: EditTextMode;
  preset_options?: ApplyEditSmartPresetOptionsPayload | null;
  ui_language?: "ru" | "en";
}

export interface ApplyEditSmartPresetResponse {
  applied_preset_id: string;
  engine: string;
  prompt_en: string;
  prompt_ru: string;
  negative_prompt: string;
  selected_loras: Array<{
    id?: string | null;
    filename: string;
    weight: number;
    reason?: string | null;
  }>;
  recommended_params: {
    steps?: number | null;
    cfg?: number | null;
    denoise?: number | null;
  };
  vlm_used: boolean;
  is_nsfw_explicit: boolean;
  warning_ru?: string | null;
  suggested_download_lora_id?: string | null;
  suggested_download_lora_name?: string | null;
  auto_mask_data_url?: string | null;
  auto_mask_status?: string | null;
  human_parser_missing?: boolean;
  effective_engine_hint?: string | null;
}

export async function getEditSmartPresets(): Promise<EditSmartPresetSummary[]> {
  if (isTauri()) {
    const { invoke } = await import("@tauri-apps/api/core");
    return await invoke<EditSmartPresetSummary[]>("get_edit_smart_presets");
  }
  return [
    {
      id: "art2real",
      name_ru: "Арт → Фото",
      badge_ru: "Умный пресет",
      description_ru:
        "Превращает рисунок, комикс или аниме в живую фотографию с сохранением композиции, внешности, материалов и текста.",
      icon: "camera",
      mask_policy: "full_frame_warn",
    },
  ];
}

export async function applyEditSmartPreset(
  request: ApplyEditSmartPresetRequest
): Promise<ApplyEditSmartPresetResponse> {
  if (isTauri()) {
    const { invoke } = await import("@tauri-apps/api/core");
    const payload = { ...request, ui_language: request.ui_language ?? getStoredUiLanguage() };
    return await invoke<ApplyEditSmartPresetResponse>("apply_edit_smart_preset", { request: payload });
  }
  return {
    applied_preset_id: request.preset_id,
    engine: request.engine,
    prompt_en: "transform the image to realistic photograph, lifelike candid photo.",
    prompt_ru: "Превратить рисунок в живую фотографию.",
    negative_prompt: "2d illustration, anime, cartoon",
    selected_loras: [],
    recommended_params: { steps: 8, cfg: 1.0, denoise: 0.85 },
    vlm_used: true,
    is_nsfw_explicit: false,
    warning_ru: null,
    suggested_download_lora_id: null,
    suggested_download_lora_name: null,
  };
}

export interface VideoToPromptRequest {
  video_path: string;
  workspace_path: string;
  clip_mode?: "fit_15s" | "window";
  start_sec?: number;
  duration_sec?: number;
  output_format?: "ru_prompt" | "minimax_h3";
  omit_character_appearance?: boolean;
  transcribe_audio?: boolean;
  max_frames?: number;
  ui_language?: "ru" | "en";
}

export interface VideoToPromptResult {
  prompt: string;
  detected_shots: number;
  frames_analyzed: number;
  duration_sec: number;
  target_duration_sec: number;
  transcript?: string | null;
  note?: string | null;
}

export async function extractPromptFromVideo(
  request: VideoToPromptRequest
): Promise<VideoToPromptResult> {
  if (isTauri()) {
    const { invoke } = await import("@tauri-apps/api/core");
    const payload = { ...request, ui_language: request.ui_language ?? getStoredUiLanguage() };
    return await invoke<VideoToPromptResult>("extract_prompt_from_video", {
      request: payload,
    });
  }
  await new Promise((r) => setTimeout(r, 800));
  return {
    prompt:
      "Кинематографичный средний план, плавный наезд камеры. Персонаж оборачивается к камере в тёплом вечернем свете, улыбается и произносит короткую фразу. Мягкий боке-фон и естественные уличные звуки.",
    detected_shots: 2,
    frames_analyzed: 8,
    duration_sec: 8.5,
    target_duration_sec: 8.5,
    transcript: request.transcribe_audio ? "Привет, посмотри сюда!" : null,
    note: null,
  };
}

export async function enhancePrompt(req: EnhancePromptRequest): Promise<EnhancePromptResult> {
  if (isTauri()) {
    try {
      const { invoke } = await import("@tauri-apps/api/core");
      const reqWithLang = { ...req, ui_language: req.ui_language ?? getStoredUiLanguage() };
      return await invoke<EnhancePromptResult>("enhance_prompt", {
        request: reqWithLang,
        prompt: reqWithLang.prompt,
        category: reqWithLang.category,
        tab: reqWithLang.tab,
        skillId: reqWithLang.skill_id,
        loraMode: reqWithLang.lora_mode,
        manualLoras: reqWithLang.manual_loras,
        workspacePath: reqWithLang.workspace_path,
        images: reqWithLang.images,
        editPreset: reqWithLang.edit_preset,
        durationSeconds: reqWithLang.duration_seconds,
        refVideoCount: reqWithLang.ref_video_count,
        refVideoAudioFlags: reqWithLang.ref_video_audio_flags,
        refAudioCount: reqWithLang.ref_audio_count,
      });
    } catch (e) {
      console.error("enhance_prompt invoke error:", e);
      throw e;
    }
  }

  // Browser preview fallback
  await new Promise((r) => setTimeout(r, 600));
  const isVideo = req.category === "video";
  const imageCount = req.images?.length ?? 0;
  const vlmEnSuffix =
    imageCount > 0
      ? `, matching visual appearance, lighting and composition from ${imageCount} attached image(s)`
      : "";
  const vlmRuSuffix =
    imageCount > 0
      ? ` (с учётом VLM-анализа ${imageCount} прикреплённых изображений)`
      : "";
  const subject = req.prompt.trim() || "subject from reference image";

  const en = isVideo
    ? `cinematic slow forward tracking shot of ${subject}${vlmEnSuffix}, dynamic momentum, atmospheric volumetric lighting, reflections on wet asphalt, synchronous soundscape with natural ambient room tone and soft footsteps`
    : `photorealistic portrait of ${subject}${vlmEnSuffix}, smooth natural skin, soft studio window lighting, sharp focus, 85mm portrait lens, f/1.8 aperture, candid photography`;

  const ru = isVideo
    ? `Кинематографичная сцена (${req.prompt || "по изображению"}) с плавным движением камеры вперед, естественной динамикой, объемным светом и синхронным звуковым окружением${vlmRuSuffix}.`
    : `Фотореалистичное изображение (${req.prompt || "по изображению"}) с естественной текстурой кожи, резким фокусом, мягким студийным светом и оптикой 85мм${vlmRuSuffix}.`;

  const loras = req.lora_mode === "auto" ? [
    {
      id: isVideo ? "mmh3_turbo_v4_step600" : "flux2_klein9b_snofs",
      filename: isVideo ? "minimax_h3_turbo_v4_step600_pruned_comfyui.safetensors" : "klein_snofs_v1_4.safetensors",
      weight: 0.85,
      reason: "Базовый оптимизатор качества генерации",
    },
  ] : req.manual_loras || [];

  return {
    prompt_en: en,
    prompt_ru: ru,
    selected_loras: loras,
  };
}

export async function getLorasRegistry(workspacePath: string): Promise<LoraRegistryResponse> {
  if (isTauri()) {
    const { invoke } = await import("@tauri-apps/api/core");
    return await invoke<LoraRegistryResponse>("get_loras_registry", { workspacePath });
  }

  // Browser mock fallback
  return {
    loras: [
      {
        id: "flux2_klein9b_snofs",
        name: "SNOFS v1.4 (FLUX.2 klein 9B NSFW Core)",
        category: "image",
        group: "core",
        base_model: "FLUX.2 klein 9B",
        filename: "klein_snofs_v1_4.safetensors",
        size_mb: 1040.0,
        always_on: false,
        nsfw: true,
        default_weight: 0.7,
        recommended_range: [0.4, 1.0],
        trigger_words: [],
        tags: ["базовая", "nsfw", "snofs", "анатомия", "18+"],
        description: "Базовая uncensored/NSFW LoRA для FLUX.2 klein 9B.",
        download_url: "https://huggingface.co/Ashen3/SNOFS/resolve/main/Klein9b/klein_snofs_v1_4.safetensors",
        model_url: "https://huggingface.co/Ashen3/SNOFS",
        is_installed: true,
      },
      {
        id: "realism_slider_v1",
        name: "Klein 9B Realism Slider",
        category: "image",
        group: "core",
        base_model: "FLUX.2 klein 9B",
        filename: "RealismSlider-v1.safetensors",
        size_mb: 6.4,
        always_on: true,
        nsfw: false,
        default_weight: 0.8,
        recommended_range: [-1.5, 1.5],
        trigger_words: [],
        tags: ["базовая", "реализм", "фото", "слайдер"],
        description: "Лёгкий базовый слайдер фотореализма.",
        download_url: "https://civitai.red/api/download/models/3132956",
        model_url: "https://civitai.red/models/2781697",
        is_installed: true,
      },
      {
        id: "mmh3_turbo_v4_step600",
        name: "MiniMax H3 Turbo V4 Step600",
        category: "video",
        group: "core",
        base_model: "MiniMax H3",
        filename: "minimax_h3_turbo_v4_step600_pruned_comfyui.safetensors",
        size_mb: 591.6,
        always_on: true,
        nsfw: false,
        default_weight: 1.0,
        recommended_range: [0.75, 1.0],
        trigger_words: [],
        tags: ["базовая", "turbo", "video", "minimax"],
        description: "Базовая турбо LoRA для генерации видео за 4-8 шагов.",
        download_url: "https://civitai.red/api/download/models/3202732",
        model_url: "https://civitai.red/models/2841458",
        is_installed: true,
      },
      {
        id: "mmh3_realism_slider_v1",
        name: "MiniMax H3 Realism Slider",
        category: "video",
        group: "core",
        base_model: "MiniMax H3",
        filename: "MMH3-RealismSlider-V1.safetensors",
        size_mb: 26.4,
        always_on: true,
        nsfw: false,
        default_weight: 1.0,
        recommended_range: [0.25, 1.5],
        trigger_words: [],
        tags: ["базовая", "реализм", "видео"],
        description: "Слайдер реализма видеогенерации.",
        download_url: "https://civitai.red/api/download/models/3421124",
        model_url: "https://civitai.red/models/3028448",
        is_installed: true,
      },
      {
        id: "mmh3_mystic_xxx_v5",
        name: "MiniMax H3 Mystic XXX V5",
        category: "video",
        group: "core",
        base_model: "MiniMax H3",
        filename: "MysticXXX_MMH3-V5-ref2va.safetensors",
        size_mb: 26.4,
        always_on: true,
        nsfw: true,
        default_weight: 0.75,
        recommended_range: [0.5, 1.0],
        trigger_words: [],
        tags: ["базовая", "nsfw", "видео", "18+"],
        description: "Базовая LoRA для взрослых видеосцен в MiniMax H3.",
        download_url: "https://civitai.red/api/download/models/3416478",
        model_url: "https://civitai.red/models/3024514",
        is_installed: true,
      },
      {
        id: "cyberpunk_neon_city",
        name: "Cyberpunk Neon City",
        category: "image",
        group: "style",
        base_model: "FLUX.2 klein 9B",
        filename: "cyberpunk_neon_city_v2.safetensors",
        size_mb: 185.0,
        always_on: false,
        nsfw: false,
        default_weight: 0.8,
        recommended_range: [0.2, 1.3],
        trigger_words: ["cyberpunk_city", "neon_glow"],
        tags: ["стиль", "киберпанк", "неон", "город"],
        description: "Детализированная неоновая киберпанк-эстетика.",
        download_url: "https://civitai.red/api/download/models/123456",
        model_url: "",
        is_installed: false,
      },
    ],
    unindexed_files: [],
  };
}

export async function scanLorasFolder(workspacePath: string): Promise<string[]> {
  if (isTauri()) {
    const { invoke } = await import("@tauri-apps/api/core");
    return await invoke<string[]>("scan_loras_folder", { workspacePath });
  }
  return [];
}

export async function saveLoraCard(workspacePath: string, item: LoraRegistryItem): Promise<void> {
  if (isTauri()) {
    const { invoke } = await import("@tauri-apps/api/core");
    await invoke("save_lora_card", { workspacePath, item });
  }
}

export async function deleteLoraFile(workspacePath: string, filename: string): Promise<void> {
  if (isTauri()) {
    const { invoke } = await import("@tauri-apps/api/core");
    await invoke("delete_lora_file", { workspacePath, filename });
  }
}

export async function downloadLora(
  workspacePath: string,
  loraId: string,
  downloadUrl?: string,
  filename?: string,
  estimatedMb?: number
): Promise<void> {
  if (isTauri()) {
    const { invoke } = await import("@tauri-apps/api/core");
    await invoke("download_lora", {
      workspacePath,
      loraId,
      downloadUrl,
      filename,
      estimatedMb,
    });
  }
}

export async function syncMissingLoraPreviews(workspacePath: string): Promise<number> {
  if (isTauri()) {
    const { invoke } = await import("@tauri-apps/api/core");
    return await invoke<number>("sync_missing_lora_previews", { workspacePath });
  }
  return 0;
}

export async function saveCivitaiKey(workspacePath: string, civitaiApiKey: string): Promise<void> {
  if (isTauri()) {
    const { invoke } = await import("@tauri-apps/api/core");
    await invoke("save_civitai_key", { workspacePath, civitaiApiKey });
  }
}

export async function setSageAttentionEnabled(
  workspacePath: string,
  enabled: boolean
): Promise<WorkspaceConfig | null> {
  if (isTauri()) {
    const { invoke } = await import("@tauri-apps/api/core");
    return await invoke<WorkspaceConfig>("set_sage_attention_enabled", { workspacePath, enabled });
  }
  return null;
}

export async function setVideoVaeInt8Enabled(
  workspacePath: string,
  enabled: boolean
): Promise<WorkspaceConfig | null> {
  if (isTauri()) {
    const { invoke } = await import("@tauri-apps/api/core");
    return await invoke<WorkspaceConfig>("set_video_vae_int8_enabled", { workspacePath, enabled });
  }
  return null;
}

export async function setLlmProfile(
  workspacePath: string,
  profile: "auto" | "light_9b" | "max_35b"
): Promise<string> {
  if (isTauri()) {
    const { invoke } = await import("@tauri-apps/api/core");
    return invoke<string>("set_llm_profile", { workspacePath, profile });
  }
  return profile;
}

export async function setUiLanguage(
  workspacePath: string,
  uiLanguage: "ru" | "en"
): Promise<WorkspaceConfig | null> {
  if (isTauri()) {
    const { invoke } = await import("@tauri-apps/api/core");
    return await invoke<WorkspaceConfig>("set_ui_language", {
      workspacePath,
      uiLanguage,
    });
  }
  return null;
}

export async function downloadSingleComponent(workspacePath: string, componentId: string): Promise<void> {
  if (isTauri()) {
    const { invoke } = await import("@tauri-apps/api/core");
    await invoke("download_single_component", { workspacePath, componentId });
  }
}

export async function stopLlm(): Promise<boolean> {
  if (isTauri()) {
    try {
      const { invoke } = await import("@tauri-apps/api/core");
      return Boolean(await invoke<boolean>("stop_llm"));
    } catch (e) {
      console.warn("Failed to stop llama.cpp:", e);
    }
  }
  return false;
}

export async function appendClientLog(
  level: "info" | "warn" | "error",
  source: string,
  message: string
): Promise<void> {
  if (isTauri()) {
    try {
      const { invoke } = await import("@tauri-apps/api/core");
      await invoke("append_client_log", { level, source, message });
    } catch {
      // ignore logging transport failure
    }
  }
}

export async function ensureLlmReady(workspacePath: string): Promise<number> {
  if (isTauri()) {
    const { invoke } = await import("@tauri-apps/api/core");
    return await invoke<number>("ensure_llm_ready", { workspacePath });
  }
  return 0;
}

// -------------------------------------------------------------
// Stage Г1: Image Generation & Asset Library Tauri Bindings
// -------------------------------------------------------------

export function convertFileSrc(filePath: string): string {
  if (!filePath) return "";
  if (
    filePath.startsWith("http://") ||
    filePath.startsWith("https://") ||
    filePath.startsWith("data:") ||
    filePath.startsWith("blob:")
  ) {
    return filePath;
  }
  if (isTauri()) {
    try {
      const internals = (
        window as unknown as {
          __TAURI_INTERNALS__?: {
            convertFileSrc?: (path: string, protocol?: string) => string;
          };
        }
      ).__TAURI_INTERNALS__;
      if (internals?.convertFileSrc) {
        return internals.convertFileSrc(filePath);
      }
    } catch (e) {
      console.warn("convertFileSrc error:", e);
    }
  }
  return filePath;
}

function normalizeCsLayout(l: LayoutPreset): string {
  if (l === "basic_4" || l === "basic4") return "basic4";
  if (l === "standard_5" || l === "standard5") return "standard5";
  if (l === "head_6" || l === "head6") return "head6";
  if (l === "outfit4" || l === "outfit_4") return "outfit_4";
  return l;
}

function normalizeCsStyle(s?: StylePreset): string {
  if (!s || s === "reference" || s === "as_reference") return "as_reference";
  if (s === "3d" || s === "three_d") return "three_d";
  return s;
}

function normalizeCsParams(params: CharacterSheetParams): CharacterSheetParams {
  return {
    ...params,
    layout: normalizeCsLayout(params.layout) as LayoutPreset,
    style: normalizeCsStyle(params.style) as StylePreset,
  };
}

export async function generateImage(req: ImageGenerateRequest): Promise<string> {
  const normalizedReq: ImageGenerateRequest = {
    ...req,
    character_sheet_params: req.character_sheet_params
      ? normalizeCsParams(req.character_sheet_params)
      : req.character_sheet_params,
  };

  if (isTauri()) {
    const { invoke } = await import("@tauri-apps/api/core");
    return await invoke<string>("generate_image", { req: normalizedReq });
  }

  // Browser preview mock fallback
  const mockJobId = `job_${Math.random().toString(36).substring(2, 10)}`;
  setTimeout(() => {
    window.dispatchEvent(
      new CustomEvent("xaxix-mock-progress", {
        detail: {
          job_id: mockJobId,
          prompt_id: "mock_p1",
          step: 3,
          total_steps: 9,
          phase: "Генерация (3/9)",
          percent: 33.3,
        },
      })
    );
  }, 400);

  setTimeout(() => {
    window.dispatchEvent(
      new CustomEvent("xaxix-mock-progress", {
        detail: {
          job_id: mockJobId,
          prompt_id: "mock_p1",
          step: 9,
          total_steps: 9,
          phase: "Декодирование VAE...",
          percent: 100,
        },
      })
    );
  }, 900);

  setTimeout(() => {
    window.dispatchEvent(
      new CustomEvent("xaxix-mock-complete", {
        detail: {
          job_id: mockJobId,
          prompt_id: "mock_p1",
          output_filename: "XAXiX_00001_.png",
          output_path: "mock://outputs/images/XAXiX_00001_.png",
          asset_id: `asset_${mockJobId}`,
          images: [{ filename: "XAXiX_00001_.png", subfolder: "", type: "output" }],
        },
      })
    );
  }, 1400);

  return mockJobId;
}

export async function generateVideo(req: VideoGenerateRequest): Promise<string> {
  if (isTauri()) {
    const { invoke } = await import("@tauri-apps/api/core");
    return await invoke<string>("generate_video", { req });
  }

  // Browser preview mock fallback
  const mockJobId = `job_vid_${Math.random().toString(36).substring(2, 10)}`;
  const sampleSteps = 8;

  // Diffusion steps simulation
  for (let s = 1; s <= sampleSteps; s++) {
    const currentStep = s;
    setTimeout(() => {
      window.dispatchEvent(
        new CustomEvent("xaxix-mock-progress", {
          detail: {
            job_id: mockJobId,
            prompt_id: "mock_v1",
            step: currentStep,
            total_steps: sampleSteps,
            phase: `Генерация видео MiniMax H3 (${currentStep}/${sampleSteps})`,
            percent: (currentStep / 10) * 100,
          },
        })
      );
    }, currentStep * 150);
  }

  // Audio synthesis simulation
  setTimeout(() => {
    window.dispatchEvent(
      new CustomEvent("xaxix-mock-progress", {
        detail: {
          job_id: mockJobId,
          prompt_id: "mock_v1",
          step: 9,
          total_steps: 10,
          phase: "Синтез стереозвука 32 кГц",
          percent: 90.0,
        },
      })
    );
  }, 1400);

  // Video combine simulation
  setTimeout(() => {
    window.dispatchEvent(
      new CustomEvent("xaxix-mock-progress", {
        detail: {
          job_id: mockJobId,
          prompt_id: "mock_v1",
          step: 10,
          total_steps: 10,
          phase: "Сборка H.264 MP4 (VHS_VideoCombine)",
          percent: 100.0,
        },
      })
    );
  }, 1600);

  // Completion event with mock MP4 video and registered library asset
  setTimeout(() => {
    const videoFilename = `mock_video_${Date.now()}.mp4`;
    const mockVideoUrl =
      "https://commondatastorage.googleapis.com/gtv-videos-bucket/sample/ForBiggerBlazes.mp4";
    const posterUrl =
      "https://images.unsplash.com/photo-1518709268805-4e9042af9f23?w=1200&auto=format&fit=crop&q=80";

    const mockRecord: AssetRecord = {
      id: `asset_${mockJobId}`,
      filename: videoFilename,
      path: mockVideoUrl,
      asset_type: "video",
      prompt_ru: req.prompt_ru || "Сгенерированное тестовое видео",
      prompt_en: req.prompt || "Generated test video",
      loras: (req.selected_loras || []).map((l) => l.name),
      seed: req.seed || 42,
      width: req.width || 1280,
      height: req.height || 720,
      is_favorite: false,
      created_at: new Date().toISOString(),
      duration: req.duration_seconds || 5,
      thumbnail_path: posterUrl,
    };

    const current = getBrowserMockAssets();
    saveBrowserMockAssets([mockRecord, ...current]);

    window.dispatchEvent(
      new CustomEvent("xaxix-mock-complete", {
        detail: {
          job_id: mockJobId,
          prompt_id: "mock_v1",
          output_filename: videoFilename,
          output_path: mockVideoUrl,
          asset_id: mockRecord.id,
          images: [
            {
              filename: videoFilename,
              subfolder: "",
              type: "output",
              format: "video/h264-mp4",
            },
          ],
        },
      })
    );
  }, 1900);

  return mockJobId;
}

export interface UpscaleImageRequest {
  workspace_path: string;
  source_path: string;
  scale_factor: 2 | 4;
  method: "nomos" | "seedvr2";
}

export async function upscaleImage(req: UpscaleImageRequest): Promise<string> {
  if (isTauri()) {
    const { invoke } = await import("@tauri-apps/api/core");
    return await invoke<string>("upscale_image", { req });
  }
  return `mock_upscale_${Date.now()}`;
}

export interface RefineImageDetailsRequest {
  workspace_path: string;
  source_path: string;
}

export async function refineImageDetails(req: RefineImageDetailsRequest): Promise<string> {
  if (isTauri()) {
    const { invoke } = await import("@tauri-apps/api/core");
    return await invoke<string>("refine_image_details", { req });
  }
  return `mock_refine_${Date.now()}`;
}

export interface AdonisRestoreRequest {
  workspace_path: string;
  source_image: string;
  mode: "fast" | "natural" | "deep_qwen";
  target_size: 1280 | 1536 | 2048;
  preserve_colors: boolean;
  user_wish?: string | null;
  seed?: number | null;
}

export async function restoreImageAdonis(req: AdonisRestoreRequest): Promise<string> {
  if (isTauri()) {
    const { invoke } = await import("@tauri-apps/api/core");
    return await invoke<string>("restore_image_adonis", { req });
  }
  return `mock_adonis_${Date.now()}`;
}

export interface RefinePixelArtRequest {
  workspace_path: string;
  source_image: string;
  preset: "64" | "128" | "256";
  grid_long_side?: number | null;
  max_colors?: number | null;
  export_1to1: boolean;
  auto_offset?: boolean | null;
}

export interface PixelArtRefineStats {
  src_width: number;
  src_height: number;
  grid_width: number;
  grid_height: number;
  out_width: number;
  out_height: number;
  upscale_factor: number;
  offset_x: number;
  offset_y: number;
  palette_colors: number;
  elapsed_ms: number;
}

export interface RefinePixelArtResponse {
  output_path: string;
  output_filename: string;
  asset_id?: string | null;
  stats: PixelArtRefineStats;
}

export async function refinePixelArtImage(
  req: RefinePixelArtRequest
): Promise<RefinePixelArtResponse> {
  if (isTauri()) {
    const { invoke } = await import("@tauri-apps/api/core");
    return await invoke<RefinePixelArtResponse>("refine_pixel_art_image", { req });
  }
  return {
    output_path: req.source_image,
    output_filename: "mock_pixel_art.png",
    asset_id: null,
    stats: {
      src_width: 1024,
      src_height: 1024,
      grid_width: 128,
      grid_height: 128,
      out_width: req.export_1to1 ? 128 : 1024,
      out_height: req.export_1to1 ? 128 : 1024,
      upscale_factor: req.export_1to1 ? 1 : 8,
      offset_x: 0,
      offset_y: 0,
      palette_colors: 32,
      elapsed_ms: 42,
    },
  };
}

export interface WindowsTdrStatus {
  is_amd: boolean;
  tdr_delay_sec: number;
  recommended_sec: number;
  needs_fix: boolean;
}

export async function getWindowsTdrStatus(): Promise<WindowsTdrStatus> {
  if (isTauri()) {
    const { invoke } = await import("@tauri-apps/api/core");
    return await invoke<WindowsTdrStatus>("get_windows_tdr_status");
  }
  return { is_amd: false, tdr_delay_sec: 60, recommended_sec: 60, needs_fix: false };
}

export async function applyWindowsTdrFix(): Promise<WindowsTdrStatus> {
  if (isTauri()) {
    const { invoke } = await import("@tauri-apps/api/core");
    return await invoke<WindowsTdrStatus>("apply_windows_tdr_fix");
  }
  return { is_amd: false, tdr_delay_sec: 60, recommended_sec: 60, needs_fix: false };
}

export interface UpscaleVideoRequest {
  workspace_path: string;
  source_path: string;
  method: "rtx_vsr" | "fast" | "quality";
  target_preset: "fullhd" | "2x";
}

export async function upscaleVideo(req: UpscaleVideoRequest): Promise<string> {
  if (isTauri()) {
    const { invoke } = await import("@tauri-apps/api/core");
    return await invoke<string>("upscale_video", { req });
  }
  return `mock_upscale_video_${Date.now()}`;
}

export interface RemasterVideoInfo {
  width: number;
  height: number;
  fps: number;
  duration_sec?: number | null;
  has_audio: boolean;
  prompt_en: string;
  prompt_ru: string;
  is_h3_draft: boolean;
}

export interface RemasterVideo2kRequest {
  workspace_path: string;
  source_path: string;
  target_resolution: "1080p" | "2k";
  detail_preset: "gentle" | "balanced" | "max_detail";
  preserve_audio: boolean;
  prompt_override?: string | null;
  seed?: number | null;
}

export async function inspectVideoForRemaster(
  workspacePath: string,
  sourcePath: string
): Promise<RemasterVideoInfo> {
  if (isTauri()) {
    const { invoke } = await import("@tauri-apps/api/core");
    return await invoke<RemasterVideoInfo>("inspect_video_for_remaster", {
      workspacePath,
      sourcePath,
    });
  }
  return {
    width: 1280,
    height: 736,
    fps: 24,
    duration_sec: 10,
    has_audio: true,
    prompt_en: "",
    prompt_ru: "",
    is_h3_draft: true,
  };
}

export async function remasterVideo2k(req: RemasterVideo2kRequest): Promise<string> {
  if (isTauri()) {
    const { invoke } = await import("@tauri-apps/api/core");
    return await invoke<string>("remaster_video_2k", { req });
  }
  return `mock_remaster_2k_${Date.now()}`;
}

export interface CharacterSwapLimits {
  vram_gb: number;
  is_nvidia: boolean;
  max_duration_06mp: number;
  max_duration_10mp: number;
  default_megapixels: number;
  default_duration_sec: number;
  chunk_frames_06mp: number;
  chunk_frames_10mp: number;
  chunk_sec_06mp: number;
  chunk_sec_10mp: number;
}

export interface SwapVideoInfo {
  width: number;
  height: number;
  fps: number;
  duration_sec?: number | null;
  has_audio: boolean;
  megapixels: number;
  limits: CharacterSwapLimits;
}

export interface NormalizedPoint {
  x: number;
  y: number;
}

export interface NormalizedBbox {
  x1: number;
  y1: number;
  x2: number;
  y2: number;
}

export interface CharacterSwapMaskInput {
  target_prompt?: string | null;
  people?: number | null;
  hold_frames?: number | null;
  extra_prompt?: string | null;
  positive_points?: NormalizedPoint[];
  negative_points?: NormalizedPoint[];
  bbox?: NormalizedBbox | null;
  exclude_mask_data_url?: string | null;
}

export interface GenerateSwapFirstFrameRequest {
  workspace_path: string;
  source_video_path: string;
  start_sec: number;
  character_image_path: string;
  character_description?: string | null;
  scene_description?: string | null;
  swap_scope?: "full" | "face";
  seed?: number | null;
}

export interface CharacterSwapMaskPreviewRequest {
  workspace_path: string;
  source_video_path: string;
  megapixels: number;
  start_sec: number;
  duration_sec: number;
  sam_threshold: number;
  track_hands: boolean;
  blur: number;
  mask_input?: CharacterSwapMaskInput | null;
}

export interface CharacterSwapRequest {
  workspace_path: string;
  source_video_path: string;
  character_image_path: string;
  first_frame_path?: string | null;
  megapixels: number;
  start_sec: number;
  duration_sec: number;
  sam_threshold: number;
  track_hands: boolean;
  headroom: number;
  blur: number;
  grow?: number | null;
  mask_mode: "moving" | "shot" | "whole";
  preserve_audio: boolean;
  character_description?: string | null;
  scene_description?: string | null;
  steps?: number | null;
  seed?: number | null;
  mask_input?: CharacterSwapMaskInput | null;
  swap_scope?: "full" | "face";
  swap_method?: "mask" | "ref2va_lora";
  enable_codecopsd?: boolean;
  pause_after_first_segment?: boolean | null;
}

export interface CharSwapSegmentState {
  index: number;
  start_frame: number;
  num_frames: number;
  start_sec: number;
  duration_sec: number;
  overlap_trim_frames: number;
  is_scene_cut: boolean;
  status: "pending" | "running" | "done" | "failed" | "skipped";
  output_path?: string | null;
  elapsed_sec?: number | null;
  seed: number;
  error?: string | null;
}

export interface CharSwapBatchProgressPayload {
  batch_id: string;
  job_id: string;
  status:
    | "preparing"
    | "running"
    | "awaiting_checkpoint"
    | "concatenating"
    | "completed"
    | "cancelled"
    | "failed";
  current_segment: number;
  total_segments: number;
  phase: string;
  step: number;
  total_steps: number;
  segment_percent: number;
  overall_percent: number;
  elapsed_sec: number;
  eta_sec?: number | null;
  segments: CharSwapSegmentState[];
  final_output_path?: string | null;
  error?: string | null;
}

export async function inspectVideoForSwap(
  workspacePath: string,
  sourcePath: string
): Promise<SwapVideoInfo> {
  if (isTauri()) {
    const { invoke } = await import("@tauri-apps/api/core");
    return await invoke<SwapVideoInfo>("inspect_video_for_swap", {
      workspacePath,
      sourcePath,
    });
  }
  return {
    width: 1280,
    height: 720,
    fps: 24,
    duration_sec: 10,
    has_audio: true,
    megapixels: 0.92,
    limits: {
      vram_gb: 16,
      is_nvidia: true,
      max_duration_06mp: 12,
      max_duration_10mp: 8,
      default_megapixels: 0.6,
      default_duration_sec: 6,
      chunk_frames_06mp: 226,
      chunk_frames_10mp: 158,
      chunk_sec_06mp: 9.42,
      chunk_sec_10mp: 6.58,
    },
  };
}

export async function extractSwapFirstFrame(
  workspacePath: string,
  sourcePath: string,
  startSec: number
): Promise<string> {
  if (isTauri()) {
    const { invoke } = await import("@tauri-apps/api/core");
    return await invoke<string>("extract_swap_first_frame", {
      workspacePath,
      sourcePath,
      startSec,
    });
  }
  return "";
}

export async function generateSwapFirstFrame(
  req: GenerateSwapFirstFrameRequest
): Promise<string> {
  if (isTauri()) {
    const { invoke } = await import("@tauri-apps/api/core");
    return await invoke<string>("generate_swap_first_frame", { req });
  }
  return `mock_charswap_ff_${Date.now()}`;
}

export async function previewCharacterSwapMask(
  req: CharacterSwapMaskPreviewRequest
): Promise<string> {
  if (isTauri()) {
    const { invoke } = await import("@tauri-apps/api/core");
    return await invoke<string>("preview_character_swap_mask", { req });
  }
  return `mock_charswap_mask_${Date.now()}`;
}

export async function runCharacterSwap(req: CharacterSwapRequest): Promise<string> {
  if (isTauri()) {
    const { invoke } = await import("@tauri-apps/api/core");
    return await invoke<string>("run_character_swap", { req });
  }
  return `mock_charswap_${Date.now()}`;
}

export async function controlCharacterSwapBatch(
  batchId: string,
  action: "continue" | "save_partial" | "cancel"
): Promise<void> {
  if (isTauri()) {
    const { invoke } = await import("@tauri-apps/api/core");
    await invoke("control_character_swap_batch", { batchId, action });
  }
}

export async function rerenderCharacterSwapSegment(
  workspacePath: string,
  batchId: string,
  segmentIndex: number,
  newSeed?: number | null
): Promise<string> {
  if (isTauri()) {
    const { invoke } = await import("@tauri-apps/api/core");
    return await invoke<string>("rerender_character_swap_segment", {
      workspacePath,
      batchId,
      segmentIndex,
      newSeed: newSeed ?? null,
    });
  }
  return `mock_charswap_re_${Date.now()}`;
}

export async function onCharSwapBatchProgress(
  callback: (payload: CharSwapBatchProgressPayload) => void
): Promise<() => void> {
  if (isTauri()) {
    const { listen } = await import("@tauri-apps/api/event");
    return await listen<CharSwapBatchProgressPayload>("charswap-batch-progress", (ev) => {
      if (ev.payload) callback(ev.payload);
    });
  }
  return () => {};
}

export async function interruptGeneration(): Promise<void> {
  if (isTauri()) {
    try {
      const { invoke } = await import("@tauri-apps/api/core");
      await invoke("interrupt_generation");
    } catch (e) {
      console.warn("Failed to interrupt generation:", e);
    }
  }
}

export async function getGenerationStatus(): Promise<GenerationStatus> {
  if (isTauri()) {
    try {
      const { invoke } = await import("@tauri-apps/api/core");
      return await invoke<GenerationStatus>("get_generation_status");
    } catch (e) {
      console.warn("get_generation_status error:", e);
      return {
        is_generating: false,
        comfy_running: false,
        active_job_id: null,
      };
    }
  }
  return {
    is_generating: false,
    comfy_running: true,
    active_job_id: null,
  };
}

export async function compileCharacterSheet(
  params: CharacterSheetParams
): Promise<CharacterSheetSpec> {
  const normalized = normalizeCsParams(params);
  if (isTauri()) {
    const { invoke } = await import("@tauri-apps/api/core");
    return await invoke<CharacterSheetSpec>("compile_character_sheet", {
      params: normalized,
    });
  }

  const isHead = normalized.layout === "head_6" || normalized.layout === "head6";
  const isStd = normalized.layout === "standard_5" || normalized.layout === "standard5";
  return {
    compiled_prompt: `character turnaround model sheet of ${params.prompt}, pure white background`,
    negative_prompt: "labels, text, watermark, borders, frames, split lines",
    width: isHead ? 1536 : isStd ? 1920 : 1792,
    height: isHead ? 1024 : 768,
    loras: [],
    hires_fix: false,
    missing_loras: [],
  };
}

// In-browser mock library storage helper for non-Tauri dev testing
const MOCK_STORAGE_KEY = "xaxix_browser_library_assets";

function getBrowserMockAssets(): AssetRecord[] {
  try {
    const raw = localStorage.getItem(MOCK_STORAGE_KEY);
    if (raw) {
      return JSON.parse(raw);
    }
  } catch {
    // ignore
  }
  const defaults: AssetRecord[] = [
    {
      id: "mock_asset_1",
      filename: "XAXiX_demo_cyberpunk.png",
      path: "https://images.unsplash.com/photo-1618005182384-a83a8bd57fbe?w=1200&auto=format&fit=crop&q=80",
      asset_type: "image",
      prompt_ru: "Киберпанк девушка на неоновой ночной улице с отражениями в мокром асфальте",
      prompt_en: "cyberpunk young woman on neon rainy night city street, wet reflections, photorealistic 8k, raw masterpiece",
      loras: ["klein_snofs_v1_4.safetensors"],
      seed: 84920491,
      width: 1344,
      height: 768,
      is_favorite: true,
      created_at: new Date(Date.now() - 3600000 * 2).toISOString(),
    },
    {
      id: "mock_asset_2",
      filename: "XAXiX_charsheet_valkyrie.png",
      path: "https://images.unsplash.com/photo-1578632767115-351597cf2477?w=1200&auto=format&fit=crop&q=80",
      asset_type: "character_sheet",
      prompt_ru: "Карта персонажа валькирии: 4 ракурса на чистом белом фоне",
      prompt_en: "character turnaround model sheet of armored warrior valkyrie, 4 views, pure white background, masterpiece",
      loras: ["Flux2-Klein-9B-consistency-V2.safetensors"],
      seed: 39102482,
      width: 1792,
      height: 768,
      is_favorite: false,
      created_at: new Date(Date.now() - 3600000 * 5).toISOString(),
    },
    {
      id: "mock_asset_3",
      filename: "reference_costume_import.jpg",
      path: "https://images.unsplash.com/photo-1534528741775-53994a69daeb?w=1200&auto=format&fit=crop&q=80",
      asset_type: "imported_image",
      prompt_ru: "Импортированный референс внешности и костюма",
      prompt_en: "imported portrait costume reference",
      loras: [],
      seed: null,
      width: 1024,
      height: 1024,
      is_favorite: false,
      created_at: new Date(Date.now() - 3600000 * 24).toISOString(),
    },
    {
      id: "mock_asset_video_1",
      filename: "XAXiX_Video_CyberpunkDrive.mp4",
      path: "https://commondatastorage.googleapis.com/gtv-videos-bucket/sample/ForBiggerBlazes.mp4",
      asset_type: "video",
      prompt_ru: "Кинематографичный ночной полёт над футуристическим неоновым городом",
      prompt_en: "cinematic night flyover futuristic cyberpunk neon metropolis, wet road reflections, volumetric fog, 32khz stereo audio",
      loras: ["minimax_h3_turbo_v4_step600_pruned_comfyui.safetensors", "MMH3-RealismSlider-V1.safetensors"],
      seed: 981240182,
      width: 1280,
      height: 720,
      is_favorite: true,
      created_at: new Date(Date.now() - 3600000 * 1).toISOString(),
      duration: 5.0,
      thumbnail_path: "https://images.unsplash.com/photo-1518709268805-4e9042af9f23?w=1200&auto=format&fit=crop&q=80",
    },
    {
      id: "mock_asset_audio_1",
      filename: "ambient_cyberpunk_rain.wav",
      path: "https://actions.google.com/sounds/v1/weather/rain_heavy.ogg",
      asset_type: "audio",
      prompt_ru: "Атмосферный звук дождя и неонового города",
      prompt_en: "atmospheric heavy rain soundscape",
      loras: [],
      seed: null,
      width: 0,
      height: 0,
      is_favorite: false,
      created_at: new Date(Date.now() - 3600000 * 12).toISOString(),
      duration: 15.0,
      thumbnail_path: null,
    },
  ];
  try {
    localStorage.setItem(MOCK_STORAGE_KEY, JSON.stringify(defaults));
  } catch {
    // ignore
  }
  return defaults;
}

function saveBrowserMockAssets(assets: AssetRecord[]): void {
  try {
    localStorage.setItem(MOCK_STORAGE_KEY, JSON.stringify(assets));
  } catch {
    // ignore
  }
}

export async function pickImageFile(): Promise<string | null> {
  if (isTauri()) {
    try {
      const { open } = await import("@tauri-apps/plugin-dialog");
      const selected = await open({
        multiple: false,
        filters: [
          {
            name: "Images",
            extensions: ["png", "jpg", "jpeg", "webp"],
          },
        ],
        title: "Выберите изображение для импорта",
      });
      if (typeof selected === "string") {
        return selected;
      }
    } catch (e) {
      console.warn("pickImageFile error:", e);
    }
  }
  return null;
}

export async function pickWatermarkLogoFile(title?: string): Promise<string | null> {
  if (isTauri()) {
    try {
      const { open } = await import("@tauri-apps/plugin-dialog");
      const selected = await open({
        multiple: false,
        filters: [
          {
            name: "PNG / WebP",
            extensions: ["png", "webp"],
          },
        ],
        title: title || "Select PNG / WebP logo",
      });
      if (typeof selected === "string") {
        return selected;
      }
    } catch (e) {
      console.warn("pickWatermarkLogoFile error:", e);
    }
  }
  return null;
}

export async function pickMultipleImageFiles(): Promise<string[]> {
  if (isTauri()) {
    try {
      const { open } = await import("@tauri-apps/plugin-dialog");
      const selected = await open({
        multiple: true,
        filters: [
          {
            name: "Images",
            extensions: ["png", "jpg", "jpeg", "webp"],
          },
        ],
        title: "Выберите изображения",
      });
      if (Array.isArray(selected)) {
        return selected.filter((p): p is string => typeof p === "string");
      }
      if (typeof selected === "string") {
        return [selected];
      }
      return [];
    } catch (e) {
      console.warn("pickMultipleImageFiles error:", e);
      return [];
    }
  }
  return [];
}

export async function saveDroppedTempMedia(
  workspacePath: string,
  filename: string,
  bytes: Uint8Array
): Promise<string> {
  if (isTauri()) {
    const { invoke } = await import("@tauri-apps/api/core");
    return invoke<string>("save_dropped_temp_media", {
      workspacePath,
      filename,
      bytes: Array.from(bytes),
    });
  }
  throw new Error("saveDroppedTempMedia доступен только в desktop-приложении Tauri.");
}

export async function pickVideoFile(): Promise<string | null> {
  if (isTauri()) {
    try {
      const { open } = await import("@tauri-apps/plugin-dialog");
      const selected = await open({
        multiple: false,
        filters: [{ name: "Videos", extensions: ["mp4", "webm", "mov"] }],
        title: "Выберите видеофайл",
      });
      if (typeof selected === "string") return selected;
    } catch (e) {
      console.warn("pickVideoFile error:", e);
    }
  }
  return null;
}

export async function getCharacterSheetPanels(
  workspacePath: string,
  sheetPath: string
): Promise<CharacterSheetPanelsResponse> {
  if (isTauri()) {
    const { invoke } = await import("@tauri-apps/api/core");
    return await invoke<CharacterSheetPanelsResponse>("get_character_sheet_panels", {
      workspacePath,
      sheetPath,
    });
  }
  return {
    source: "cropped_fallback",
    panels_dir: null,
    layout: null,
    panels: [
      {
        role: "character_sheet",
        group: "sheet",
        label_ru: "Лист персонажа",
        path: sheetPath,
        relative_path: "",
        width: 0,
        height: 0,
        headless: false,
        order: 0,
      },
    ],
  };
}

export async function extractCharacterSheetPanels(
  workspacePath: string,
  sheetPath: string
): Promise<string[]> {
  if (isTauri()) {
    const { invoke } = await import("@tauri-apps/api/core");
    return await invoke<string[]>("extract_character_sheet_panels", {
      workspacePath,
      sheetPath,
    });
  }
  return [sheetPath];
}

export async function pickAudioFile(): Promise<string | null> {
  if (isTauri()) {
    try {
      const { open } = await import("@tauri-apps/plugin-dialog");
      const selected = await open({
        multiple: false,
        filters: [{ name: "Audio", extensions: ["wav", "mp3", "ogg", "flac", "m4a", "opus"] }],
        title: "Выберите аудиофайл",
      });
      if (typeof selected === "string") return selected;
    } catch (e) {
      console.warn("pickAudioFile error:", e);
    }
  }
  return null;
}

export async function pickMediaFile(): Promise<string | null> {
  if (isTauri()) {
    try {
      const { open } = await import("@tauri-apps/plugin-dialog");
      const selected = await open({
        multiple: false,
        filters: [
          {
            name: "Все поддерживаемые медиафайлы",
            extensions: [
              "png",
              "jpg",
              "jpeg",
              "webp",
              "mp4",
              "webm",
              "wav",
              "mp3",
              "ogg",
              "flac",
              "m4a",
              "opus",
            ],
          },
          {
            name: "Изображения",
            extensions: ["png", "jpg", "jpeg", "webp"],
          },
          {
            name: "Видео",
            extensions: ["mp4", "webm"],
          },
          {
            name: "Аудио",
            extensions: ["wav", "mp3", "ogg", "flac", "m4a", "opus"],
          },
        ],
        title: "Выберите файл для импорта в Галерею",
      });
      if (typeof selected === "string") return selected;
    } catch (e) {
      console.warn("pickMediaFile error:", e);
    }
  }
  return null;
}

export async function saveImageWithoutMetadata(
  sourcePath: string,
  filename: string
): Promise<string | null> {
  if (!isTauri()) return null;
  const { invoke } = await import("@tauri-apps/api/core");
  const { save } = await import("@tauri-apps/plugin-dialog");

  let picturesDir: string | null = null;
  try {
    picturesDir = await invoke<string | null>("get_system_pictures_dir");
  } catch {
    picturesDir = null;
  }

  const baseName = filename.replace(/\.[^.]+$/, "") || "image";
  const defaultFileName = `${baseName}.png`;
  const defaultPath = picturesDir
    ? `${picturesDir.replace(/[\\/]+$/, "")}\\${defaultFileName}`
    : defaultFileName;

  const destinationPath = await save({
    title: "Сохранить изображение без метаданных",
    defaultPath,
    filters: [
      { name: "PNG (без потерь)", extensions: ["png"] },
      { name: "JPEG (95%)", extensions: ["jpg", "jpeg"] },
      { name: "WebP", extensions: ["webp"] },
    ],
  });

  if (!destinationPath) return null;
  return await invoke<string>("save_clean_image_copy", {
    sourcePath,
    destinationPath,
  });
}

export async function listLibraryAssets(
  workspacePath: string,
  filter?: AssetFilter
): Promise<AssetRecord[]> {
  if (isTauri()) {
    const { invoke } = await import("@tauri-apps/api/core");
    return await invoke<AssetRecord[]>("list_library_assets", {
      workspacePath,
      filter: filter || null,
    });
  }
  // Browser dev fallback
  let items = getBrowserMockAssets();
  if (filter?.asset_type && filter.asset_type !== "all") {
    items = items.filter((a) => a.asset_type === filter.asset_type);
  }
  if (filter?.is_favorite === true) {
    items = items.filter((a) => a.is_favorite);
  }
  if (filter?.search) {
    const q = filter.search.toLowerCase();
    items = items.filter(
      (a) =>
        a.filename.toLowerCase().includes(q) ||
        (a.prompt_ru && a.prompt_ru.toLowerCase().includes(q)) ||
        (a.prompt_en && a.prompt_en.toLowerCase().includes(q))
    );
  }
  return items;
}

export async function importLibraryAsset(
  workspacePath: string,
  sourcePath: string
): Promise<AssetRecord> {
  if (isTauri()) {
    const { invoke } = await import("@tauri-apps/api/core");
    return await invoke<AssetRecord>("import_library_asset", {
      workspacePath,
      sourcePath,
    });
  }
  // Browser dev fallback
  const filename = sourcePath.split(/[/\\]/).pop() || "imported_media";
  const ext = filename.split(".").pop()?.toLowerCase();
  let assetType: AssetRecord["asset_type"] = "imported_image";
  let duration: number | null = null;
  if (ext === "mp4" || ext === "webm") {
    assetType = "video";
    duration = 5.0;
  } else if (
    ext === "wav" ||
    ext === "mp3" ||
    ext === "ogg" ||
    ext === "flac" ||
    ext === "m4a" ||
    ext === "opus"
  ) {
    assetType = "audio";
    duration = 15.0;
  }

  const newAsset: AssetRecord = {
    id: `import_${Date.now()}_${Math.random().toString(36).substring(2, 7)}`,
    filename,
    path: sourcePath,
    asset_type: assetType,
    prompt_ru: "Импортированный медиафайл",
    prompt_en: "Imported user media",
    loras: [],
    seed: null,
    width: assetType === "audio" ? 0 : 1280,
    height: assetType === "audio" ? 0 : 720,
    is_favorite: false,
    created_at: new Date().toISOString(),
    duration,
    thumbnail_path: null,
  };
  const current = getBrowserMockAssets();
  const updated = [newAsset, ...current];
  saveBrowserMockAssets(updated);
  return newAsset;
}

export async function extractLastFrame(
  workspacePath: string,
  videoPath: string
): Promise<AssetRecord> {
  if (isTauri()) {
    const { invoke } = await import("@tauri-apps/api/core");
    return await invoke<AssetRecord>("extract_last_frame", {
      workspacePath,
      videoPath,
    });
  }

  // Browser dev fallback
  const frameId = `frame_${Date.now()}_${Math.random().toString(36).substring(2, 7)}`;
  const mockLastFrame: AssetRecord = {
    id: frameId,
    filename: `extracted_last_frame_${frameId.substring(6, 12)}.png`,
    path: "https://images.unsplash.com/photo-1578632767115-351597cf2477?w=1200&auto=format&fit=crop&q=80",
    asset_type: "image",
    prompt_ru: "Извлечённый последний кадр видео для продолжения (I2V)",
    prompt_en: "Extracted last frame from video for I2V continuation",
    loras: [],
    seed: null,
    width: 1280,
    height: 720,
    is_favorite: false,
    created_at: new Date().toISOString(),
    duration: null,
    thumbnail_path: null,
  };

  const current = getBrowserMockAssets();
  saveBrowserMockAssets([mockLastFrame, ...current]);
  return mockLastFrame;
}

export async function toggleFavoriteAsset(
  workspacePath: string,
  id: string
): Promise<boolean> {
  if (isTauri()) {
    const { invoke } = await import("@tauri-apps/api/core");
    return await invoke<boolean>("toggle_favorite_asset", {
      workspacePath,
      id,
    });
  }
  // Browser dev fallback
  const current = getBrowserMockAssets();
  let result = false;
  const updated = current.map((a) => {
    if (a.id === id) {
      result = !a.is_favorite;
      return { ...a, is_favorite: result };
    }
    return a;
  });
  saveBrowserMockAssets(updated);
  return result;
}

export async function deleteLibraryAsset(
  workspacePath: string,
  id: string
): Promise<void> {
  if (isTauri()) {
    const { invoke } = await import("@tauri-apps/api/core");
    await invoke("delete_library_asset", { workspacePath, id });
    return;
  }
  // Browser dev fallback
  const current = getBrowserMockAssets();
  const updated = current.filter((a) => a.id !== id);
  saveBrowserMockAssets(updated);
}

export async function restoreLibraryAsset(
  workspacePath: string,
  id: string
): Promise<import("../types/gallery").AssetRecord> {
  if (isTauri()) {
    const { invoke } = await import("@tauri-apps/api/core");
    return await invoke<import("../types/gallery").AssetRecord>("restore_library_asset", {
      workspacePath,
      id,
    });
  }
  throw new Error("Восстановление из корзины доступно в десктопном режиме.");
}

export async function openAssetInExplorer(path: string): Promise<void> {
  if (isTauri()) {
    const { invoke } = await import("@tauri-apps/api/core");
    await invoke("open_asset_in_explorer", { path });
  } else {
    window.open(path, "_blank");
  }
}

export async function openExternalUrl(url: string): Promise<void> {
  if (isTauri()) {
    const { open } = await import("@tauri-apps/plugin-shell");
    await open(url);
  } else {
    window.open(url, "_blank", "noopener,noreferrer");
  }
}

export interface UpdateCheckResult {
  update_available: boolean;
  current_version: string;
  latest_version: string;
  tag_name: string;
  release_name: string;
  release_notes: string;
  html_url: string;
  published_at: string;
  is_prerelease: boolean;
  installer_name: string | null;
  installer_url: string | null;
  installer_size: number | null;
  checksums_url: string | null;
}

export interface UpdateDownloadProgress {
  downloaded_bytes: number;
  total_bytes: number;
  stage: "downloading" | "verifying" | "launching" | string;
}

export async function checkForUpdates(includePrereleases: boolean): Promise<UpdateCheckResult> {
  const { invoke } = await import("@tauri-apps/api/core");
  return invoke<UpdateCheckResult>("check_for_updates", { includePrereleases });
}

export async function downloadAndInstallUpdate(
  installerUrl: string,
  installerName: string,
  checksumsUrl: string | null
): Promise<void> {
  const { invoke } = await import("@tauri-apps/api/core");
  return invoke<void>("download_and_install_update", {
    installerUrl,
    installerName,
    checksumsUrl,
  });
}

export async function onUpdateDownloadProgress(
  callback: (progress: UpdateDownloadProgress) => void
): Promise<() => void> {
  if (!isTauri()) return () => {};
  const { listen } = await import("@tauri-apps/api/event");
  return listen<UpdateDownloadProgress>("update-download-progress", (ev) => {
    callback(ev.payload);
  });
}

export async function getAssetGenerationConfig(
  assetPath: string
): Promise<GenerationSidecarConfig | null> {
  if (!assetPath || !isTauri()) return null;
  try {
    const { invoke } = await import("@tauri-apps/api/core");
    return await invoke<GenerationSidecarConfig | null>("get_asset_generation_config", {
      assetPath,
    });
  } catch {
    return null;
  }
}

export const openFolder = openAssetInExplorer;
export const openInExplorer = openAssetInExplorer;

export type UnlistenFn = () => void;

export interface AiAgentProgressPayload {
  active: boolean;
  task: string;
  stage: string;
  tokens: number;
  tokens_per_sec: number;
  elapsed_ms: number;
}

export async function onAiAgentProgress(
  cb: (payload: AiAgentProgressPayload) => void
): Promise<UnlistenFn> {
  const cleanupFns: Array<() => void> = [];
  if (isTauri()) {
    try {
      const { listen } = await import("@tauri-apps/api/event");
      const un = await listen<AiAgentProgressPayload>("ai-agent-progress", (ev) =>
        cb(ev.payload)
      );
      cleanupFns.push(un);
    } catch (e) {
      console.warn("Failed to attach ai-agent-progress listener:", e);
    }
  }
  return () => {
    cleanupFns.forEach((fn) => fn());
  };
}

export async function onGenerationProgress(
  cb: (payload: GenerationProgressPayload) => void
): Promise<UnlistenFn> {
  const cleanupFns: Array<() => void> = [];

  const mockListener = (e: Event) => {
    const ce = e as CustomEvent<GenerationProgressPayload>;
    if (ce.detail) cb(ce.detail);
  };
  window.addEventListener("xaxix-mock-progress", mockListener);
  cleanupFns.push(() => window.removeEventListener("xaxix-mock-progress", mockListener));

  if (isTauri()) {
    try {
      const { listen } = await import("@tauri-apps/api/event");
      const un1 = await listen<GenerationProgressPayload>("comfy-progress", (ev) => cb(ev.payload));
      cleanupFns.push(un1);
    } catch (e) {
      console.warn("Failed to attach generation progress listener:", e);
    }
  }

  return () => {
    cleanupFns.forEach((fn) => fn());
  };
}

export async function onGenerationComplete(
  cb: (payload: GenerationCompletePayload) => void
): Promise<UnlistenFn> {
  const cleanupFns: Array<() => void> = [];

  const mockListener = (e: Event) => {
    const ce = e as CustomEvent<GenerationCompletePayload>;
    if (ce.detail) cb(ce.detail);
  };
  window.addEventListener("xaxix-mock-complete", mockListener);
  cleanupFns.push(() => window.removeEventListener("xaxix-mock-complete", mockListener));

  if (isTauri()) {
    try {
      const { listen } = await import("@tauri-apps/api/event");
      const un1 = await listen<GenerationCompletePayload>("comfy-complete", (ev) => cb(ev.payload));
      cleanupFns.push(un1);
    } catch (e) {
      console.warn("Failed to attach generation complete listener:", e);
    }
  }

  return () => {
    cleanupFns.forEach((fn) => fn());
  };
}

export async function onGenerationError(
  cb: (payload: GenerationErrorPayload) => void
): Promise<UnlistenFn> {
  const cleanupFns: Array<() => void> = [];

  const mockListener = (e: Event) => {
    const ce = e as CustomEvent<GenerationErrorPayload>;
    if (ce.detail) cb(ce.detail);
  };
  window.addEventListener("xaxix-mock-error", mockListener);
  cleanupFns.push(() => window.removeEventListener("xaxix-mock-error", mockListener));

  if (isTauri()) {
    try {
      const { listen } = await import("@tauri-apps/api/event");
      const un1 = await listen<GenerationErrorPayload>("comfy-error", (ev) => cb(ev.payload));
      cleanupFns.push(un1);
    } catch (e) {
      console.warn("Failed to attach generation error listener:", e);
    }
  }

  return () => {
    cleanupFns.forEach((fn) => fn());
  };
}

// ==========================================
// Director / Clips Studio IPC & Browser Mocks
// ==========================================

const MOCK_DIRECTOR_KEY = "xaxix_mock_director_projects_v1";

function getMockDirectorProjects(): DirectorProject[] {
  try {
    const raw = localStorage.getItem(MOCK_DIRECTOR_KEY);
    if (raw) return JSON.parse(raw);
  } catch {}
  const initial: DirectorProject = {
    id: "proj_cyberpunk_demo",
    title: "Киберпанк: Неоновый Горизонт",
    aspect_ratio: "16:9",
    global_audio_path: null,
    audio_mode: "native_scene_audio",
    use_latent_upscale: false,
    global_loras: [],
    scenes: [
      {
        id: "scene_init_1",
        order: 1,
        title: "Сцена 1: Панорама города",
        duration_sec: 8,
        mode: "t2v",
        continuity_mode: "shot",
        prompt_raw: "Широкий план с дрона над ночным неоновым мегаполисом под дождем",
        prompt_en: "cinematic wide drone shot ascending over a rain-slicked cyberpunk metropolis, neon reflections, anamorphic 35mm, ambient atmospheric rain audio",
        prompt_ru: "Широкий план с дрона над ночным городом под проливным дождём",
        reference_assets: [],
        loras: [],
        seed: 42,
        takes: [
          {
            id: "take_demo_1",
            scene_id: "scene_init_1",
            video_path: "G:/XAXiX_Workspace/projects/proj_cyberpunk_demo/takes/scene_init_1_demo.mp4",
            seed: 42,
            duration_sec: 8,
            created_at: new Date().toISOString(),
            thumbnail_path: null,
          },
        ],
        active_take_id: "take_demo_1",
      },
      {
        id: "scene_init_2",
        order: 2,
        title: "Сцена 2: Погоня на мотоцикле",
        duration_sec: 8,
        mode: "t2v",
        continuity_mode: "context",
        prompt_raw: "Камера плавно переходит в погоню на футуристичном мотоцикле",
        prompt_en: "continuous tracking shot following a sleek futuristic motorcycle speeding through highway, kinetic momentum, engine roar audio",
        prompt_ru: "Плавное продолжение движения: скоростная погоня на мотоцикле",
        reference_assets: [],
        loras: [],
        seed: 101,
        takes: [],
        active_take_id: null,
      },
      {
        id: "scene_init_3",
        order: 3,
        title: "Сцена 3: Взгляд сквозь дождь",
        duration_sec: 5,
        mode: "t2v",
        continuity_mode: "context_drift",
        prompt_raw: "Крупный план лица кибер-девушки в каплях дождя, взгляд в камеру",
        prompt_en: "dramatic cinematic close-up shot of cybernetic female face with rain droplets, drift-controlled facial detail integrity, intense gaze",
        prompt_ru: "Драматичный крупный план с анти-дрифтом черт лица",
        reference_assets: [],
        loras: [],
        seed: 202,
        takes: [],
        active_take_id: null,
      },
    ],
    created_at: new Date().toISOString(),
    updated_at: new Date().toISOString(),
    assembled_video_path: null,
  };
  try {
    localStorage.setItem(MOCK_DIRECTOR_KEY, JSON.stringify([initial]));
  } catch {}
  return [initial];
}

function saveMockDirectorProjects(projects: DirectorProject[]) {
  try {
    localStorage.setItem(MOCK_DIRECTOR_KEY, JSON.stringify(projects));
  } catch {}
}

export async function getDirectorModuleStatus(workspacePath: string): Promise<DirectorModuleStatus> {
  if (isTauri()) {
    const { invoke } = await import("@tauri-apps/api/core");
    return invoke<DirectorModuleStatus>("get_director_module_status", { workspacePath });
  }

  return {
    easy_media_installed: true,
    easy_media_path: `${workspacePath}/comfyui/ComfyUI/custom_nodes/ComfyUI-Easy-Media`,
    ffmpeg_installed: true,
    ffmpeg_path: `${workspacePath}/bin/ffmpeg.exe`,
    ffprobe_installed: true,
    ffprobe_path: `${workspacePath}/bin/ffprobe.exe`,
    is_ready: true,
    status_text: "Модуль готов к работе",
  };
}

export const checkDirectorModuleStatus = getDirectorModuleStatus;

export async function installDirectorModule(workspacePath: string): Promise<void> {
  if (isTauri()) {
    const { invoke } = await import("@tauri-apps/api/core");
    return invoke<void>("install_director_module", { workspacePath });
  }

  const stages = [
    { stage: "checking", progress: 10, message: "Проверка компонентов..." },
    { stage: "downloading_node", progress: 30, message: "Загрузка ComfyUI-Easy-Media..." },
    { stage: "installing_pip", progress: 50, message: "Установка Python-зависимостей..." },
    { stage: "downloading_ffmpeg", progress: 75, message: "Загрузка FFmpeg Portable..." },
    { stage: "extracting_ffmpeg", progress: 90, message: "Распаковка FFmpeg в bin/..." },
    { stage: "ready", progress: 100, message: "Модуль Режиссёра готов к работе!" },
  ];

  for (const s of stages) {
    await new Promise((r) => setTimeout(r, 300));
    window.dispatchEvent(new CustomEvent("xaxix-mock-director-install", { detail: s }));
  }
}

export async function listDirectorProjects(workspacePath: string): Promise<DirectorProject[]> {
  if (isTauri()) {
    const { invoke } = await import("@tauri-apps/api/core");
    return invoke<DirectorProject[]>("list_director_projects", { workspacePath });
  }
  return getMockDirectorProjects();
}

export async function getDirectorProject(workspacePath: string, projectId: string): Promise<DirectorProject> {
  if (isTauri()) {
    const { invoke } = await import("@tauri-apps/api/core");
    return invoke<DirectorProject>("get_director_project", { workspacePath, projectId });
  }
  const projects = getMockDirectorProjects();
  const found = projects.find((p) => p.id === projectId);
  if (found) return found;
  throw new Error(`Проект с ID ${projectId} не найден`);
}

export async function createDirectorProject(
  workspacePath: string,
  title: string,
  aspectRatio?: string
): Promise<DirectorProject> {
  if (isTauri()) {
    const { invoke } = await import("@tauri-apps/api/core");
    return invoke<DirectorProject>("create_director_project", { workspacePath, title, aspectRatio });
  }

  const projects = getMockDirectorProjects();
  const id = `proj_${Date.now()}`;
  const now = new Date().toISOString();
  const newProj: DirectorProject = {
    id,
    title: title.trim() || "Новый проект",
    aspect_ratio: (aspectRatio as any) || "16:9",
    global_audio_path: null,
    audio_mode: "native_scene_audio",
    use_latent_upscale: false,
    global_loras: [],
    scenes: [
      {
        id: `scene_${Date.now()}_1`,
        order: 1,
        title: "Сцена 1: Вступление",
        duration_sec: 8,
        mode: "t2v",
        continuity_mode: "shot",
        prompt_raw: "",
        prompt_en: "",
        prompt_ru: null,
        reference_assets: [],
        loras: [],
        seed: null,
        takes: [],
        active_take_id: null,
      },
    ],
    created_at: now,
    updated_at: now,
    assembled_video_path: null,
  };
  projects.unshift(newProj);
  saveMockDirectorProjects(projects);
  return newProj;
}

export async function saveDirectorProject(
  workspacePath: string,
  project: DirectorProject
): Promise<DirectorProject> {
  if (isTauri()) {
    const { invoke } = await import("@tauri-apps/api/core");
    return invoke<DirectorProject>("save_director_project", { workspacePath, project });
  }

  const projects = getMockDirectorProjects();
  const idx = projects.findIndex((p) => p.id === project.id);
  const updated = { ...project, updated_at: new Date().toISOString() };
  if (idx >= 0) {
    projects[idx] = updated;
  } else {
    projects.unshift(updated);
  }
  saveMockDirectorProjects(projects);
  return updated;
}

export async function deleteDirectorProject(
  workspacePath: string,
  projectId: string
): Promise<void> {
  if (isTauri()) {
    const { invoke } = await import("@tauri-apps/api/core");
    return invoke<void>("delete_director_project", { workspacePath, projectId });
  }

  let projects = getMockDirectorProjects();
  projects = projects.filter((p) => p.id !== projectId);
  saveMockDirectorProjects(projects);
}

export async function directorSplitScript(
  workspacePath: string,
  idea: string,
  sceneCount?: number,
  style?: string,
  musicDurationSec?: number,
  musicPlan?: string
): Promise<SplitSceneSpec[]> {
  if (isTauri()) {
    const { invoke } = await import("@tauri-apps/api/core");
    return invoke<SplitSceneSpec[]>("director_split_script", {
      workspacePath,
      idea,
      sceneCount,
      style,
      musicDurationSec,
      musicPlan: musicPlan ?? null,
    });
  }

  const count = Math.max(2, Math.min(12, sceneCount || 4));
  const stages = [
    { title: "Вступление: Панорама и атмосфера", mode: "shot", dur: 8 },
    { title: "Развитие: Появление главного героя", mode: "context", dur: 8 },
    { title: "Динамика: Развитие действия", mode: "context", dur: 5 },
    { title: "Кульминация: Эмоциональный пик", mode: "context_drift", dur: 10 },
  ];

  return Array.from({ length: count }).map((_, i) => {
    const st = stages[i % stages.length];
    return {
      title: `Сцена ${i + 1}: ${st.title}`,
      continuity_mode: i === 0 ? "shot" : st.mode,
      duration_sec: st.dur,
      mode: "t2v",
      prompt_en: `cinematic shot, 4k 35mm lens, atmospheric lighting, ${style || "cinematic"}: ${idea}`,
      prompt_ru: `${st.title}: ${idea}`,
    };
  });
}

export async function createDirectorProjectV2(
  workspacePath: string,
  title: string,
  aspectRatio: string | undefined,
  projectMode: ProjectMode,
  draftMode?: boolean
): Promise<DirectorProject> {
  if (isTauri()) {
    const { invoke } = await import("@tauri-apps/api/core");
    return invoke<DirectorProject>("create_director_project_v2", {
      workspacePath,
      title,
      aspectRatio: aspectRatio ?? null,
      projectMode,
      draftMode: draftMode ?? null,
    });
  }

  const base = await createDirectorProject(workspacePath, title, aspectRatio);
  const updated: DirectorProject = {
    ...base,
    project_mode: projectMode,
    draft_mode: draftMode ?? false,
    story_idea: "",
    script_ru: "",
    bible_assets: [],
    music_analysis: null,
    transition_sec: projectMode === "music_clip" ? 0.0 : 0.4,
    audio_mode: projectMode === "music_clip" ? "global_music_only" : "native_scene_audio",
  };
  return saveDirectorProject(workspacePath, updated);
}

export async function analyzeDirectorSong(
  workspacePath: string,
  projectId: string,
  audioPath: string,
  language?: string,
  lyricsHint?: string
): Promise<DirectorMusicAnalysis> {
  if (isTauri()) {
    const { invoke } = await import("@tauri-apps/api/core");
    return invoke<DirectorMusicAnalysis>("analyze_director_song", {
      workspacePath,
      projectId,
      audioPath,
      language: language ?? null,
      lyricsHint: lyricsHint?.trim() ? lyricsHint.trim() : null,
    });
  }

  await new Promise((r) => setTimeout(r, 400));
  const mock: DirectorMusicAnalysis = {
    duration_sec: 32,
    bpm: 120,
    energy_step_sec: 0.5,
    energy_curve: Array.from({ length: 64 }, (_, i) =>
      Math.round((0.25 + 0.65 * Math.abs(Math.sin(i / 6))) * 100) / 100
    ),
    sections: [
      { name: "intro", t0: 0, t1: 6 },
      { name: "verse", t0: 6, t1: 16 },
      { name: "chorus", t0: 16, t1: 27 },
      { name: "outro", t0: 27, t1: 32 },
    ],
    runs: [
      { t0: 0, t1: 6, kind: "inst", section: "intro" },
      { t0: 6, t1: 16, kind: "sing", section: "verse" },
      { t0: 16, t1: 27, kind: "sing", section: "chorus" },
      { t0: 27, t1: 32, kind: "inst", section: "outro" },
    ],
    transcript: {
      language: "ru",
      segments: [
        { start_sec: 6.5, end_sec: 11.2, text: "Огни ночного города зовут вперёд" },
        { start_sec: 16.2, end_sec: 22.0, text: "Мы летим сквозь неон и дождь" },
      ],
      full_text: "Огни ночного города зовут вперёд. Мы летим сквозь неон и дождь.",
    },
    plan_text: "Темп около 120 BPM. Общая длительность: 0:32.0 (32.0 с).",
  };
  const proj = await getDirectorProject(workspacePath, projectId);
  await saveDirectorProject(workspacePath, {
    ...proj,
    global_audio_path: audioPath,
    music_analysis: mock,
  });
  return mock;
}

export async function saveDirectorDroppedAudio(
  workspacePath: string,
  projectId: string,
  filename: string,
  bytes: Uint8Array
): Promise<string> {
  if (isTauri()) {
    const { invoke } = await import("@tauri-apps/api/core");
    return invoke<string>("save_director_dropped_audio", {
      workspacePath,
      projectId,
      filename,
      bytes: Array.from(bytes),
    });
  }
  return `${workspacePath}/projects/${projectId}/audio/${filename}`;
}

export async function sliceDirectorAudioClip(
  workspacePath: string,
  projectId: string,
  sceneId: string,
  sourceAudio: string,
  startSec: number,
  endSec: number
): Promise<string> {
  if (isTauri()) {
    const { invoke } = await import("@tauri-apps/api/core");
    return invoke<string>("slice_director_audio_clip", {
      workspacePath,
      projectId,
      sceneId,
      sourceAudio,
      startSec,
      endSec,
    });
  }
  return `${workspacePath}/projects/${projectId}/audio_clips/shot_${sceneId}.wav`;
}

export async function directorGenerateScriptAndBible(
  workspacePath: string,
  projectId: string,
  idea: string,
  style?: string,
  directorTone?: string
): Promise<DirectorScriptBibleResult> {
  if (isTauri()) {
    const { invoke } = await import("@tauri-apps/api/core");
    return invoke<DirectorScriptBibleResult>("director_generate_script_and_bible", {
      workspacePath,
      projectId,
      idea,
      style: style ?? null,
      directorTone: directorTone ?? null,
    });
  }

  await new Promise((r) => setTimeout(r, 500));
  const res: DirectorScriptBibleResult = {
    title: idea.trim().slice(0, 40) || "Новый проект",
    script_ru: `СЦЕНА 1 — ОСНОВНАЯ ЛОКАЦИЯ\n${idea.trim() || "Главный герой появляется в кадре."}\n\nСЦЕНА 2 — КУЛЬМИНАЦИЯ\nРазвитие действия и финальный акцент.`,
    bible_assets: [
      {
        id: "char_1",
        kind: "character",
        name: "Главный герой",
        handle: "@char_1",
        description_ru: "Главный персонаж истории",
        description_en: "Main protagonist, cinematic portrait, realistic lighting",
        image_paths: [],
      },
      {
        id: "loc_1",
        kind: "location",
        name: "Основная локация",
        handle: "@loc_1",
        description_ru: "Атмосферное пространство истории",
        description_en: "Wide cinematic establishing shot, dramatic lighting, no people",
        image_paths: [],
      },
    ],
    scene_groups: [
      {
        group: 1,
        title: "Сцена 1 — Завязка",
        location_handle: "@loc_1",
        summary_ru: idea.trim(),
        dialogue_hint_ru: "",
      },
    ],
    used_fallback: true,
  };
  const proj = await getDirectorProject(workspacePath, projectId);
  await saveDirectorProject(workspacePath, {
    ...proj,
    story_idea: idea,
    script_ru: res.script_ru,
    bible_assets: res.bible_assets,
  });
  return res;
}

export async function directorAuditAndImproveScript(
  workspacePath: string,
  projectId: string
): Promise<DirectorScriptAuditResult> {
  if (isTauri()) {
    const { invoke } = await import("@tauri-apps/api/core");
    return invoke<DirectorScriptAuditResult>("director_audit_and_improve_script", {
      workspacePath,
      projectId,
    });
  }
  await new Promise((r) => setTimeout(r, 400));
  const proj = await getDirectorProject(workspacePath, projectId);
  return {
    script_ru: proj.script_ru || "",
    summary_ru: "Усилены препятствие и напряжение сцены (демо-режим).",
    used_fallback: false,
  };
}

export async function directorApplyShotFix(
  workspacePath: string,
  projectId: string,
  sceneId: string,
  fixKind: ShotFixKind
): Promise<string> {
  if (isTauri()) {
    const { invoke } = await import("@tauri-apps/api/core");
    return invoke<string>("director_apply_shot_fix", {
      workspacePath,
      projectId,
      sceneId,
      fixKind,
    });
  }
  const proj = await getDirectorProject(workspacePath, projectId);
  const sc = proj.scenes.find((s) => s.id === sceneId);
  return sc?.prompt_en || "";
}

export async function directorBreakIntoShots(
  workspacePath: string,
  projectId: string,
  style?: string,
  startSec?: number,
  endSec?: number
): Promise<DirectorScene[]> {
  if (isTauri()) {
    const { invoke } = await import("@tauri-apps/api/core");
    return invoke<DirectorScene[]>("director_break_into_shots", {
      workspacePath,
      projectId,
      style: style ?? null,
      startSec: startSec ?? null,
      endSec: endSec ?? null,
    });
  }

  await new Promise((r) => setTimeout(r, 500));
  const proj = await getDirectorProject(workspacePath, projectId);
  const scenes: DirectorScene[] = [
    {
      id: `scene_${Date.now()}_1`,
      order: 1,
      title: "План 1 — Открытие",
      duration_sec: 5,
      mode: "ref2va",
      continuity_mode: "shot",
      shot_type: proj.project_mode === "music_clip" ? "story" : "story",
      prompt_raw: proj.story_idea || "Открывающий кадр",
      prompt_en: "[reference generation] Wide cinematic establishing shot in <Picture 2> with <Picture 1>.",
      prompt_ru: "Открывающий общий план локации",
      reference_assets: [],
      loras: [],
      seed: null,
      takes: [],
      active_take_id: null,
      character_ids: proj.bible_assets?.filter((a) => a.kind === "character").slice(0, 1).map((a) => a.id) ?? [],
      location_id: proj.bible_assets?.find((a) => a.kind === "location")?.id ?? null,
      prop_ids: [],
    },
  ];
  await saveDirectorProject(workspacePath, { ...proj, scenes });
  return scenes;
}

export async function generateDirectorBibleAssetImage(
  workspacePath: string,
  projectId: string,
  assetId: string,
  promptOverride?: string,
  imageEngine?: string
): Promise<string> {
  if (isTauri()) {
    const { invoke } = await import("@tauri-apps/api/core");
    return invoke<string>("generate_director_bible_asset_image", {
      workspacePath,
      projectId,
      assetId,
      promptOverride: promptOverride ?? null,
      imageEngine: imageEngine ?? null,
    });
  }
  await new Promise((r) => setTimeout(r, 600));
  return `${workspacePath}/projects/${projectId}/bible/${assetId}.png`;
}

export async function rebuildDirectorBibleAssetPromptEn(
  workspacePath: string,
  projectId: string,
  assetId: string,
  descriptionRu?: string,
  imageEngine?: string
): Promise<string> {
  if (isTauri()) {
    const { invoke } = await import("@tauri-apps/api/core");
    return invoke<string>("rebuild_director_bible_asset_prompt_en", {
      workspacePath,
      projectId,
      assetId,
      descriptionRu: descriptionRu ?? null,
      imageEngine: imageEngine ?? null,
    });
  }
  await new Promise((r) => setTimeout(r, 300));
  return descriptionRu?.trim() || "Photorealistic scene reference.";
}

export async function directorGenerateSceneKeyframe(
  workspacePath: string,
  projectId: string,
  sceneId: string
): Promise<string> {
  if (isTauri()) {
    const { invoke } = await import("@tauri-apps/api/core");
    return invoke<string>("director_generate_scene_keyframe", {
      workspacePath,
      projectId,
      sceneId,
    });
  }
  await new Promise((r) => setTimeout(r, 400));
  return `${workspacePath}/projects/${projectId}/keyframes/scene_${sceneId}.png`;
}

export async function directorGenerateAllKeyframes(
  workspacePath: string,
  projectId: string
): Promise<string[]> {
  if (isTauri()) {
    const { invoke } = await import("@tauri-apps/api/core");
    return invoke<string[]>("director_generate_all_keyframes", {
      workspacePath,
      projectId,
    });
  }
  await new Promise((r) => setTimeout(r, 600));
  return [];
}

export async function renderDirectorScene(
  workspacePath: string,
  projectId: string,
  sceneId: string
): Promise<DirectorTake> {
  if (isTauri()) {
    const { invoke } = await import("@tauri-apps/api/core");
    return invoke<DirectorTake>("render_director_scene", { workspacePath, projectId, sceneId });
  }

  await new Promise((r) => setTimeout(r, 1200));
  const take: DirectorTake = {
    id: `take_${Date.now()}`,
    scene_id: sceneId,
    video_path: `${workspacePath}/projects/${projectId}/takes/scene_${sceneId}_take_${Date.now()}.mp4`,
    seed: Math.floor(Math.random() * 100000),
    duration_sec: 8,
    created_at: new Date().toISOString(),
    thumbnail_path: null,
  };

  const projects = getMockDirectorProjects();
  const proj = projects.find((p) => p.id === projectId);
  if (proj) {
    const sc = proj.scenes.find((s) => s.id === sceneId);
    if (sc) {
      sc.takes.push(take);
      sc.active_take_id = take.id;
      proj.updated_at = new Date().toISOString();
      saveMockDirectorProjects(projects);
    }
  }

  return take;
}

export async function renderDirectorProject(
  workspacePath: string,
  projectId: string
): Promise<void> {
  if (isTauri()) {
    const { invoke } = await import("@tauri-apps/api/core");
    return invoke<void>("render_director_project", { workspacePath, projectId });
  }

  const proj = await getDirectorProject(workspacePath, projectId);
  const total = proj.scenes.length;

  for (let i = 0; i < total; i++) {
    const sc = proj.scenes[i];
    const progress: DirectorRenderProgressPayload = {
      project_id: projectId,
      scene_id: sc.id,
      scene_index: i + 1,
      total_scenes: total,
      phase: `Генерация сцены ${i + 1} из ${total}...`,
      step: 4,
      total_steps: 8,
      percent: ((i + 0.5) / total) * 100,
    };
    window.dispatchEvent(new CustomEvent("xaxix-mock-director-progress", { detail: progress }));
    await renderDirectorScene(workspacePath, projectId, sc.id);
  }

  const doneProgress: DirectorRenderProgressPayload = {
    project_id: projectId,
    scene_id: "",
    scene_index: total,
    total_scenes: total,
    phase: "Все сцены успешно сгенерированы!",
    step: 8,
    total_steps: 8,
    percent: 100,
  };
  window.dispatchEvent(new CustomEvent("xaxix-mock-director-progress", { detail: doneProgress }));
}

export async function assembleDirectorVideo(
  workspacePath: string,
  projectId: string,
  applyWatermark?: boolean
): Promise<string> {
  if (isTauri()) {
    const { invoke } = await import("@tauri-apps/api/core");
    return invoke<string>("assemble_director_video", {
      workspacePath,
      projectId,
      applyWatermark: Boolean(applyWatermark),
    });
  }

  await new Promise((r) => setTimeout(r, 1000));
  const outPath = `${workspacePath}/outputs/videos/director_cut_${Date.now()}.mp4`;

  const projects = getMockDirectorProjects();
  const proj = projects.find((p) => p.id === projectId);
  if (proj) {
    proj.assembled_video_path = outPath;
    proj.updated_at = new Date().toISOString();
    saveMockDirectorProjects(projects);
  }

  return outPath;
}

export async function exportDirectorSubtitlesSrt(
  workspacePath: string,
  projectId: string
): Promise<string> {
  if (isTauri()) {
    const { invoke } = await import("@tauri-apps/api/core");
    return invoke<string>("export_director_subtitles_srt", { workspacePath, projectId });
  }
  return `${workspacePath}/outputs/director/${projectId}/subtitles.srt`;
}

export async function directorUpscaleSceneTake(
  workspacePath: string,
  projectId: string,
  sceneId: string,
  takeId: string
): Promise<DirectorProject> {
  if (isTauri()) {
    const { invoke } = await import("@tauri-apps/api/core");
    return invoke<DirectorProject>("director_upscale_scene_take", {
      workspacePath,
      projectId,
      sceneId,
      takeId,
    });
  }
  throw new Error("Upscale requires Tauri desktop backend.");
}

export async function onDirectorInstallProgress(
  cb: (payload: DirectorInstallProgress) => void
): Promise<UnlistenFn> {
  const cleanupFns: Array<() => void> = [];

  const mockListener = (e: Event) => {
    const ce = e as CustomEvent<DirectorInstallProgress>;
    if (ce.detail) cb(ce.detail);
  };
  window.addEventListener("xaxix-mock-director-install", mockListener);
  cleanupFns.push(() => window.removeEventListener("xaxix-mock-director-install", mockListener));

  if (isTauri()) {
    try {
      const { listen } = await import("@tauri-apps/api/event");
      const un = await listen<DirectorInstallProgress>("director-install-progress", (ev) => cb(ev.payload));
      cleanupFns.push(un);
    } catch (e) {
      console.warn("Failed to attach director install progress listener:", e);
    }
  }

  return () => {
    cleanupFns.forEach((fn) => fn());
  };
}

export async function onDirectorRenderProgress(
  cb: (payload: DirectorRenderProgressPayload) => void
): Promise<UnlistenFn> {
  const cleanupFns: Array<() => void> = [];

  const mockListener = (e: Event) => {
    const ce = e as CustomEvent<DirectorRenderProgressPayload>;
    if (ce.detail) cb(ce.detail);
  };
  window.addEventListener("xaxix-mock-director-progress", mockListener);
  cleanupFns.push(() => window.removeEventListener("xaxix-mock-director-progress", mockListener));

  if (isTauri()) {
    try {
      const { listen } = await import("@tauri-apps/api/event");
      const un = await listen<DirectorRenderProgressPayload>("director-render-progress", (ev) => cb(ev.payload));
      cleanupFns.push(un);
    } catch (e) {
      console.warn("Failed to attach director render progress listener:", e);
    }
  }

  return () => {
    cleanupFns.forEach((fn) => fn());
  };
}

// ---------------------------------------------------------------------------
// ДИАГНОСТИКА И ЛОГИРОВАНИЕ ДЛЯ ИИ И РАЗРАБОТЧИКА В 1 КЛИК
// ---------------------------------------------------------------------------

export interface DiagnosticReport {
  timestamp: string;
  app_version: string;
  report_markdown: string;
  report_file_path: string | null;
  logs_folder_path: string | null;
}

export interface DiagnosticLogEntry {
  id: string;
  timestamp: string;
  level: string;
  source: string;
  message: string;
}

export async function generateDiagnosticReport(
  customError?: string,
  workspaceOverride?: string
): Promise<DiagnosticReport> {
  if (isTauri()) {
    const { invoke } = await import("@tauri-apps/api/core");
    return await invoke<DiagnosticReport>("generate_diagnostic_report", {
      customError: customError || null,
      workspaceOverride: workspaceOverride || null,
    });
  }

  // Fallback для браузерного режима разработки
  const now = new Date().toISOString().replace("T", " ").substring(0, 19);
  const md = `# XAXiX Studio — Диагностический отчёт об ошибках и окружении (Dev Mock)

- **Дата и время отчёта:** \`${now}\`
- **Версия студии:** \`v0.0.1-alpha\`
- **Рабочая папка (\`XAXiX_Workspace\`):** \`${workspaceOverride || "G:\\XAXiX_Workspace"}\`
- **Профиль оборудования:** \`rtx_50xx_16gb\` (в конфиге: \`rtx_50xx_16gb\`)

${
  customError
    ? `## ⚠️ Зафиксированная ошибка
\`\`\`text
${customError}
\`\`\`
`
    : ""
}

## 1. Аппаратное обеспечение (Hardware)
- **Видеокарта (GPU):** \`NVIDIA GeForce RTX 5060 Ti\`
- **Объём VRAM:** \`15.67 GB\` (NVIDIA)
- **Процессор (CPU):** \`AMD Ryzen 5 7600X 6-Core Processor\` (12 потоков)
- **Оперативная память (RAM):** \`31.1 GB\` всего (доступно \`16.5 GB\`)

## 2. Дисковая подсистема
- \`G:\\\` — свободно 277.6 GB из 1907.7 GB (ФС: NTFS)
- \`C:\\\` — свободно 208.4 GB из 953.9 GB (ФС: NTFS)

## 3. Сервисы, процессы и модули
- **ComfyUI API (порт 8188):** ⚪ Остановлен / свободен
- **llama.cpp сервер (порт 8189):** ⚪ Остановлен / свободен
- **FFmpeg (модуль Режиссёра):** Обнаружен
- **Civitai API Key:** Не указан

## 4. Состояние компонентов студии (12/16 установлено)
| Компонент | Категория | Статус | Путь к файлу |
| :--- | :--- | :---: | :--- |
| ComfyUI Portable Core | system | ✅ Установлен | \`G:\\XAXiX_Workspace\\comfyui\` |
| FLUX.2 klein 9B UNet | photo | ✅ Установлен | \`G:\\XAXiX_Workspace\\models\\diffusion_models\\flux-2-klein-9b-Q8_0.gguf\` |
| SNOFS Klein 9B NSFW Base LoRA | photo | ❌ Отсутствует | \`G:\\XAXiX_Workspace\\loras\\klein_snofs_v1_4.safetensors\` |

---
*Отчёт сформирован автоматически XAXiX Studio для передачи разработчикам или ИИ-ассистенту.*
`;

  return {
    timestamp: now,
    app_version: "0.0.1-alpha",
    report_markdown: md,
    report_file_path: "G:\\XAXiX_Workspace\\logs\\diagnostic_report_mock.md",
    logs_folder_path: "G:\\XAXiX_Workspace\\logs",
  };
}

export async function openLogsFolder(workspaceOverride?: string): Promise<string> {
  if (isTauri()) {
    try {
      const { invoke } = await import("@tauri-apps/api/core");
      return await invoke<string>("open_logs_folder", {
        workspaceOverride: workspaceOverride || null,
      });
    } catch (e) {
      console.error("Ошибка вызова open_logs_folder:", e);
      throw e;
    }
  }
  return "logs/";
}

export async function saveDiagnosticReportFile(
  content: string,
  targetPath?: string
): Promise<string> {
  if (isTauri()) {
    try {
      const { invoke } = await import("@tauri-apps/api/core");
      return await invoke<string>("save_diagnostic_report_file", {
        content,
        targetPath: targetPath || null,
      });
    } catch (e) {
      console.error("Ошибка вызова save_diagnostic_report_file:", e);
      throw e;
    }
  }
  return "logs/diagnostic_report.md";
}

export async function getRecentLogs(limit: number = 100): Promise<DiagnosticLogEntry[]> {
  if (isTauri()) {
    try {
      const { invoke } = await import("@tauri-apps/api/core");
      return await invoke<DiagnosticLogEntry[]>("get_recent_logs", { limit });
    } catch (e) {
      console.warn("Ошибка получения логов через get_recent_logs:", e);
    }
  }
  return [];
}

export async function clearBackendLogs(): Promise<void> {
  if (isTauri()) {
    try {
      const { invoke } = await import("@tauri-apps/api/core");
      await invoke("clear_logs");
    } catch (e) {
      console.warn("Ошибка очистки логов через clear_logs:", e);
    }
  }
}

export async function fetchLiveHardwareStats(): Promise<import("../types/hardware").LiveHardwareStats> {
  if (isTauri()) {
    const { invoke } = await import("@tauri-apps/api/core");
    return await invoke<import("../types/hardware").LiveHardwareStats>("get_live_hardware_stats");
  }
  return {
    cpu_usage_percent: 6,
    ram_used_gb: 15.9,
    ram_total_gb: 31.9,
    ram_usage_percent: 50,
    gpu_usage_percent: 0,
    vram_used_gb: 10.9,
    vram_total_gb: 16.0,
    vram_usage_percent: 68,
    gpu_temp_c: 34,
    gpu_power_w: 42,
    gpu_power_limit_w: 180,
  };
}

export async function freeVramAndRam(): Promise<import("../types/hardware").FreeMemoryResult> {
  if (isTauri()) {
    const { invoke } = await import("@tauri-apps/api/core");
    return await invoke<import("../types/hardware").FreeMemoryResult>("free_vram_and_ram");
  }
  return {
    comfy_freed: true,
    llama_stopped: true,
    message: "Память очищена: модели ComfyUI выгружены из VRAM, llama.cpp выгружен из памяти.",
  };
}

// ---------------------------------------------------------------------------
// МОДУЛЬНЫЕ И ПОЛЬЗОВАТЕЛЬСКИЕ СКИЛЛЫ (always / auto / off)
// ---------------------------------------------------------------------------

export async function listSkills(
  workspacePath: string
): Promise<import("../types/prompt").SkillEntry[]> {
  if (isTauri()) {
    const { invoke } = await import("@tauri-apps/api/core");
    return await invoke<import("../types/prompt").SkillEntry[]>("list_skills", {
      workspacePath,
    });
  }
  return [];
}

export async function setSkillMode(
  workspacePath: string,
  skillId: string,
  mode: import("../types/prompt").SkillMode,
  keywords?: string[]
): Promise<import("../types/prompt").SkillEntry[]> {
  if (isTauri()) {
    const { invoke } = await import("@tauri-apps/api/core");
    return await invoke<import("../types/prompt").SkillEntry[]>("set_skill_mode", {
      workspacePath,
      skillId,
      mode,
      keywords: keywords ?? null,
    });
  }
  return [];
}

export async function importSkillFile(
  workspacePath: string,
  filePath: string
): Promise<import("../types/prompt").SkillEntry[]> {
  if (isTauri()) {
    const { invoke } = await import("@tauri-apps/api/core");
    return await invoke<import("../types/prompt").SkillEntry[]>("import_skill", {
      workspacePath,
      filePath,
    });
  }
  return [];
}

export async function deleteCustomSkill(
  workspacePath: string,
  skillId: string
): Promise<import("../types/prompt").SkillEntry[]> {
  if (isTauri()) {
    const { invoke } = await import("@tauri-apps/api/core");
    return await invoke<import("../types/prompt").SkillEntry[]>("delete_custom_skill", {
      workspacePath,
      skillId,
    });
  }
  return [];
}

export interface SaveCustomSkillPayload {
  skillId?: string | null;
  name: string;
  description: string;
  category: "image" | "video" | "all";
  mode: import("../types/prompt").SkillMode;
  keywords: string[];
  content: string;
}

export async function saveCustomSkill(
  workspacePath: string,
  payload: SaveCustomSkillPayload
): Promise<import("../types/prompt").SkillEntry[]> {
  if (isTauri()) {
    const { invoke } = await import("@tauri-apps/api/core");
    return await invoke<import("../types/prompt").SkillEntry[]>("save_custom_skill", {
      workspacePath,
      skillId: payload.skillId ?? null,
      name: payload.name,
      description: payload.description,
      category: payload.category,
      mode: payload.mode,
      keywords: payload.keywords,
      content: payload.content,
    });
  }
  return [];
}

export async function pickSkillFile(): Promise<string | null> {
  if (!isTauri()) return null;
  try {
    const { open } = await import("@tauri-apps/plugin-dialog");
    const selected = await open({
      multiple: false,
      title: "Импорт скилла (.md, .txt, .zip, .skill)",
      filters: [
        { name: "Скиллы ИИ-агента", extensions: ["md", "txt", "markdown", "zip", "skill"] },
      ],
    });
    return typeof selected === "string" ? selected : null;
  } catch (e) {
    console.warn("Failed to pick skill file:", e);
    return null;
  }
}

export async function setLoraPreview(
  workspacePath: string,
  loraFilename: string,
  sourceImagePath: string
): Promise<string> {
  if (isTauri()) {
    const { invoke } = await import("@tauri-apps/api/core");
    return await invoke<string>("set_lora_preview", {
      workspacePath,
      loraFilename,
      sourceImagePath,
    });
  }
  return sourceImagePath;
}

export async function pickLoraPreviewImage(): Promise<string | null> {
  if (!isTauri()) return null;
  try {
    const { open } = await import("@tauri-apps/plugin-dialog");
    const selected = await open({
      multiple: false,
      title: "Выбрать картинку-пример для LoRA",
      filters: [{ name: "Изображения", extensions: ["png", "jpg", "jpeg", "webp"] }],
    });
    return typeof selected === "string" ? selected : null;
  } catch {
    return null;
  }
}

export async function analyzeDirectorMusic(
  workspacePath: string,
  audioPath: string
): Promise<{
  tempo: number;
  bars: number;
  duration_sec: number;
  plan_text: string;
  sheetsage_installed: boolean;
}> {
  if (isTauri()) {
    const { invoke } = await import("@tauri-apps/api/core");
    return invoke("analyze_director_music", { workspacePath, audioPath });
  }
  return {
    tempo: 120,
    bars: 16,
    duration_sec: 32,
    plan_text: "Темп около 120 BPM. 0:00.0–0:08.0 [вступление]: инструментал; 0:08.0–0:32.0 [припев]: поёт голос.",
    sheetsage_installed: false,
  };
}

export async function listCharacters(
  workspacePath: string
): Promise<import("../types/prompt").CharacterCard[]> {
  if (isTauri()) {
    const { invoke } = await import("@tauri-apps/api/core");
    return await invoke<import("../types/prompt").CharacterCard[]>("list_characters", {
      workspacePath,
    });
  }
  return [];
}

export async function saveCharacterCard(
  workspacePath: string,
  card: import("../types/prompt").CharacterCard
): Promise<import("../types/prompt").CharacterCard[]> {
  if (isTauri()) {
    const { invoke } = await import("@tauri-apps/api/core");
    return await invoke<import("../types/prompt").CharacterCard[]>("save_character_card", {
      workspacePath,
      card,
    });
  }
  return [card];
}

export async function deleteCharacterCard(
  workspacePath: string,
  idOrHandle: string
): Promise<import("../types/prompt").CharacterCard[]> {
  if (isTauri()) {
    const { invoke } = await import("@tauri-apps/api/core");
    return await invoke<import("../types/prompt").CharacterCard[]>("delete_character_card", {
      workspacePath,
      idOrHandle,
    });
  }
  return [];
}

export async function resolveCharacterMentions(
  workspacePath: string,
  prompt: string
): Promise<import("../types/prompt").ResolvedCharacterMentions> {
  if (isTauri()) {
    const { invoke } = await import("@tauri-apps/api/core");
    return await invoke<import("../types/prompt").ResolvedCharacterMentions>(
      "resolve_character_mentions",
      { workspacePath, prompt }
    );
  }
  return { expanded_prompt: prompt, matched_cards: [], reference_images: [] };
}

export async function translateEnToRu(text: string): Promise<string> {
  if (!text.trim()) return "";
  if (isTauri()) {
    const { invoke } = await import("@tauri-apps/api/core");
    return await invoke<string>("translate_text_en_to_ru", { text });
  }
  return text;
}

export interface DevApiStatus {
  enabled: boolean;
  available?: boolean;
  bind_addr: string;
  busy: boolean;
  started_by_flag: boolean;
}

export interface QaProgressSnapshot {
  step: number;
  totalSteps: number;
  percent: number;
  phase: string;
  node?: string | null;
}

export interface QaLoraSnapshot {
  id?: string | null;
  name: string;
  filename: string;
  weight: number;
  reason?: string | null;
  isAutoSelected?: boolean | null;
}

export interface QaUiSnapshot {
  workspacePath: string;
  currentView: string;
  activeNav: string;
  section: string;
  activeImageTab: string;
  activeVideoTab: string;
  promptRaw: string;
  promptEn: string;
  promptRu: string;
  aspectRatio: string;
  width: number;
  height: number;
  resolution: string;
  draftMode: boolean;
  hiresFix: boolean;
  imageBaseModel?: string;
  seed: number;
  randomSeed: boolean;
  loraMode: string;
  activeLoras: QaLoraSnapshot[];
  refImages: string[];
  editBaseImage: string | null;
  presetBaseImage?: string | null;
  activePresetKind?: string;
  smartPresetOptions?: Record<string, unknown>;
  isApplyingSmartPreset?: boolean;
  csLayout?: string;
  csClothingMode?: string;
  csBackground?: string;
  csSoftenBodyFaces?: boolean;
  isEnhancing: boolean;
  isGenerating: boolean;
  progress: QaProgressSnapshot | null;
  lastResultPath: string | null;
  lastError: string | null;
  updatedAtMs: number;
}

export interface QaApiCommandEvent {
  requestId: string;
  action: "navigate" | "set" | "enhance" | "generate" | "stop" | string;
  payload: Record<string, unknown>;
}

export async function getDevApiStatus(workspacePath?: string): Promise<DevApiStatus> {
  if (isTauri()) {
    const { invoke } = await import("@tauri-apps/api/core");
    return await invoke<DevApiStatus>("get_dev_api_status", {
      workspacePath: workspacePath || null,
    });
  }
  return {
    enabled: false,
    bind_addr: "127.0.0.1:8190",
    busy: false,
    started_by_flag: false,
  };
}

export async function setDevApiEnabled(
  enabled: boolean,
  workspacePath?: string
): Promise<DevApiStatus> {
  if (isTauri()) {
    const { invoke } = await import("@tauri-apps/api/core");
    return await invoke<DevApiStatus>("set_dev_api_enabled", {
      enabled,
      workspacePath: workspacePath || null,
    });
  }
  return {
    enabled,
    bind_addr: "127.0.0.1:8190",
    busy: false,
    started_by_flag: false,
  };
}

export async function updateQaUiSnapshot(snapshot: QaUiSnapshot): Promise<void> {
  if (!isTauri()) return;
  try {
    const { invoke } = await import("@tauri-apps/api/core");
    await invoke("update_qa_ui_snapshot", { snapshot });
  } catch (e) {
    console.warn("updateQaUiSnapshot failed:", e);
  }
}

export async function completeQaAction(
  requestId: string,
  payload: Record<string, unknown>
): Promise<void> {
  if (!isTauri()) return;
  try {
    const { invoke } = await import("@tauri-apps/api/core");
    await invoke("complete_qa_action", { requestId, payload });
  } catch (e) {
    console.warn("completeQaAction failed:", e);
  }
}

export async function onQaApiCommand(
  cb: (event: QaApiCommandEvent) => void
): Promise<UnlistenFn> {
  if (!isTauri()) {
    return () => {};
  }
  const { listen } = await import("@tauri-apps/api/event");
  return await listen<QaApiCommandEvent>("qa-api-command", (ev) => {
    if (ev.payload) cb(ev.payload);
  });
}

export interface EngineVersionInfo {
  engine: "comfyui" | "llama_cpp" | string;
  installed: boolean;
  local_version: string | null;
  latest_version: string | null;
  update_available: boolean;
  hardware_profile: string;
  pytorch_version: string | null;
  backup_available: boolean;
  backup_timestamp: string | null;
  release_url: string | null;
  check_error: string | null;
}

export interface EnginesUpdateStatus {
  comfyui: EngineVersionInfo;
  llama_cpp: EngineVersionInfo;
}

export interface EngineUpdateProgressEvent {
  engine: string;
  stage: string;
  progress: number;
  message: string;
}

export async function checkEnginesUpdates(
  workspacePath: string
): Promise<EnginesUpdateStatus> {
  if (isTauri()) {
    const { invoke } = await import("@tauri-apps/api/core");
    return await invoke<EnginesUpdateStatus>("check_engines_updates", {
      workspacePath,
    });
  }
  return {
    comfyui: {
      engine: "comfyui",
      installed: true,
      local_version: "v0.46.0",
      latest_version: "v0.47.0",
      update_available: true,
      hardware_profile: "NVIDIA CUDA",
      pytorch_version: "2.10.0+cu130",
      backup_available: false,
      backup_timestamp: null,
      release_url: "https://github.com/Comfy-Org/ComfyUI/releases/latest",
      check_error: null,
    },
    llama_cpp: {
      engine: "llama_cpp",
      installed: true,
      local_version: "b12675",
      latest_version: "b12675",
      update_available: false,
      hardware_profile: "NVIDIA CUDA",
      pytorch_version: null,
      backup_available: false,
      backup_timestamp: null,
      release_url: "https://github.com/ggml-org/llama.cpp/releases/latest",
      check_error: null,
    },
  };
}

export async function updateComfyuiEngine(
  workspacePath: string,
  updateDeps: boolean
): Promise<string> {
  if (isTauri()) {
    const { invoke } = await import("@tauri-apps/api/core");
    return await invoke<string>("update_comfyui_engine", {
      workspacePath,
      updateDeps,
    });
  }
  return "ComfyUI обновлён (mock).";
}

export async function updateLlamaEngine(workspacePath: string): Promise<string> {
  if (isTauri()) {
    const { invoke } = await import("@tauri-apps/api/core");
    return await invoke<string>("update_llama_engine", { workspacePath });
  }
  return "llama.cpp обновлён (mock).";
}

export async function rollbackEngineUpdate(
  workspacePath: string,
  engine: "comfyui" | "llama_cpp"
): Promise<string> {
  if (isTauri()) {
    const { invoke } = await import("@tauri-apps/api/core");
    return await invoke<string>("rollback_engine_update", {
      workspacePath,
      engine,
    });
  }
  return `Выполнен откат ${engine} (mock).`;
}

export interface CustomNodeUpdateInfo {
  id: string;
  name: string;
  dir_name: string;
  repo: string;
  installed: boolean;
  local_commit: string | null;
  pinned_commit: string;
  latest_commit: string | null;
  latest_date: string | null;
  update_available: boolean;
  backup_available: boolean;
  backup_timestamp: string | null;
  repo_url: string;
  check_error: string | null;
}

export async function checkCustomNodesUpdates(
  workspacePath: string
): Promise<CustomNodeUpdateInfo[]> {
  if (isTauri()) {
    const { invoke } = await import("@tauri-apps/api/core");
    return await invoke<CustomNodeUpdateInfo[]>("check_custom_nodes_updates", {
      workspacePath,
    });
  }
  return [];
}

export async function updateCustomNode(
  workspacePath: string,
  nodeId: string,
  updateDeps = true
): Promise<string> {
  if (isTauri()) {
    const { invoke } = await import("@tauri-apps/api/core");
    return await invoke<string>("update_custom_node", {
      workspacePath,
      nodeId,
      updateDeps,
    });
  }
  return `Нода ${nodeId} обновлена (mock).`;
}

export async function rollbackCustomNode(
  workspacePath: string,
  nodeId: string
): Promise<string> {
  if (isTauri()) {
    const { invoke } = await import("@tauri-apps/api/core");
    return await invoke<string>("rollback_custom_node", {
      workspacePath,
      nodeId,
    });
  }
  return `Выполнен откат ноды ${nodeId} (mock).`;
}

export async function onEngineUpdateProgress(
  cb: (event: EngineUpdateProgressEvent) => void
): Promise<UnlistenFn> {
  if (!isTauri()) {
    return () => {};
  }
  const { listen } = await import("@tauri-apps/api/event");
  return await listen<EngineUpdateProgressEvent>(
    "engine-update-progress",
    (ev) => {
      if (ev.payload) cb(ev.payload);
    }
  );
}

// ============================================================================
// Human Parser (Auto-mask & Reference Slot Cutouts)
// ============================================================================

export type AutoMaskPreset = "clothes" | "top" | "bottom" | "face" | "hair" | "background";

export interface HumanParserStatus {
  installed: boolean;
  worker_running: boolean;
  cache_entries_ram: number;
  recommended_device: string;
}

export interface BuildParseMaskResponse {
  mask_data_url: string;
  coverage_percent: number;
  has_human: boolean;
  estimated_person_count: number;
  is_empty: boolean;
  cached: boolean;
  elapsed_ms: number;
}

export interface HumanCutoutResponse {
  preview_data_url: string;
  fallback_used: boolean;
  fallback_reason?: string | null;
  has_human: boolean;
  estimated_person_count: number;
  cached: boolean;
  elapsed_ms: number;
}

export async function getHumanParserStatus(workspacePath: string): Promise<HumanParserStatus> {
  if (isTauri()) {
    const { invoke } = await import("@tauri-apps/api/core");
    return await invoke<HumanParserStatus>("get_human_parser_status", { workspacePath });
  }
  return { installed: false, worker_running: false, cache_entries_ram: 0, recommended_device: "cpu" };
}

export async function buildHumanParseMask(req: {
  workspace_path: string;
  image_source: string;
  preset?: AutoMaskPreset;
  class_ids?: number[];
  invert?: boolean;
  grow_px?: number;
  feather_px?: number;
}): Promise<BuildParseMaskResponse> {
  if (isTauri()) {
    const { invoke } = await import("@tauri-apps/api/core");
    return await invoke<BuildParseMaskResponse>("build_human_parse_mask", { req });
  }
  throw new Error("Авто-маска доступна только в десктопном приложении.");
}

export async function extractHumanParseCutout(req: {
  workspace_path: string;
  image_source: string;
  mode: "as_is" | "clothes_only" | "remove_bg";
  transparent_preview?: boolean;
}): Promise<HumanCutoutResponse> {
  if (isTauri()) {
    const { invoke } = await import("@tauri-apps/api/core");
    return await invoke<HumanCutoutResponse>("extract_human_parse_cutout", { req });
  }
  throw new Error("Обработка фото доступна только в десктопном приложении.");
}

export async function unloadHumanParser(killWorker = false): Promise<void> {
  if (isTauri()) {
    const { invoke } = await import("@tauri-apps/api/core");
    await invoke<void>("unload_human_parser", { killWorker });
  }
}

// ─────────────────────────────────────────────────────────────────────────────
// ONNX Vision (SAM3 Q4 & MI-GAN Magic Eraser) IPC wrappers — CPU only
// ─────────────────────────────────────────────────────────────────────────────

export interface OnnxVisionStatus {
  sam3_installed: boolean;
  migan_installed: boolean;
  censor_detector_installed?: boolean;
  worker_running: boolean;
}

export interface DetectCensorRequest {
  workspace_path: string;
  image_source: string;
  censor_type?: string;
  conf_threshold?: number;
  ui_language?: string;
}

export interface DetectCensorResponse {
  mask_data_url: string;
  detector_used: string;
  coverage_percent: number;
  is_empty: boolean;
  elapsed_ms: number;
}

export interface Sam3SegmentRequest {
  workspace_path: string;
  image_source: string;
  text?: string | null;
  point?: [number, number] | null;
  threshold?: number | null;
  ui_language?: "ru" | "en";
}

export interface Sam3SegmentResponse {
  mask_data_url: string;
  coverage_percent: number;
  is_empty: boolean;
  cached: boolean;
  elapsed_ms: number;
}

export interface MiganEraseRequest {
  workspace_path: string;
  image_source: string;
  mask_data_url: string;
  ui_language?: "ru" | "en";
}

export interface MiganEraseResponse {
  output_path: string;
  output_filename: string;
  asset_id?: string | null;
  width: number;
  height: number;
  elapsed_ms: number;
}

export interface SaveEditToGalleryRequest {
  workspace_path: string;
  bytes?: number[];
  source_path?: string;
  original_image?: string;
  prompt_ru?: string;
  prompt_en?: string;
  engine_label?: string;
  prefix?: string;
  ui_language?: "ru" | "en";
}

export interface SaveEditToGalleryResponse {
  output_path: string;
  output_filename: string;
  asset_id?: string | null;
  width: number;
  height: number;
}

export async function saveEditImageToGallery(
  req: SaveEditToGalleryRequest
): Promise<SaveEditToGalleryResponse> {
  if (isTauri()) {
    const { invoke } = await import("@tauri-apps/api/core");
    const payload = { ...req, ui_language: req.ui_language ?? getStoredUiLanguage() };
    return await invoke<SaveEditToGalleryResponse>("save_edit_image_to_gallery", {
      req: payload,
    });
  }
  throw new Error("Saving to Gallery is available only in the desktop app.");
}

export async function getOnnxVisionStatus(
  workspacePath: string
): Promise<OnnxVisionStatus> {
  if (isTauri()) {
    const { invoke } = await import("@tauri-apps/api/core");
    return await invoke<OnnxVisionStatus>("get_onnx_vision_status", {
      workspacePath,
    });
  }
  return { sam3_installed: false, migan_installed: false, worker_running: false };
}

function getStoredUiLanguage(): "ru" | "en" | undefined {
  try {
    const v = window.localStorage.getItem("xaxix_ui_lang");
    if (v === "en" || v === "ru") return v;
  } catch {
    // ignore storage errors
  }
  return undefined;
}

export async function sam3SegmentImage(
  req: Sam3SegmentRequest
): Promise<Sam3SegmentResponse> {
  if (isTauri()) {
    const { invoke } = await import("@tauri-apps/api/core");
    const payload = { ...req, ui_language: req.ui_language ?? getStoredUiLanguage() };
    return await invoke<Sam3SegmentResponse>("sam3_segment_image", { req: payload });
  }
  throw new Error("SAM3 доступен только в десктопном приложении.");
}

export async function detectCensorMask(
  req: DetectCensorRequest
): Promise<DetectCensorResponse> {
  if (isTauri()) {
    const { invoke } = await import("@tauri-apps/api/core");
    const payload = { ...req, ui_language: req.ui_language ?? getStoredUiLanguage() };
    return await invoke<DetectCensorResponse>("detect_censor_mask", { req: payload });
  }
  throw new Error("Censor detector is only available in desktop app.");
}

export async function miganMagicErase(
  req: MiganEraseRequest
): Promise<MiganEraseResponse> {
  if (isTauri()) {
    const { invoke } = await import("@tauri-apps/api/core");
    const payload = { ...req, ui_language: req.ui_language ?? getStoredUiLanguage() };
    return await invoke<MiganEraseResponse>("migan_magic_erase", { req: payload });
  }
  throw new Error("Волшебный ластик доступен только в десктопном приложении.");
}


// ─────────────────────────────────────────────────────────────────────────────
// Civitai Prompt Explorer IPC wrappers
// ─────────────────────────────────────────────────────────────────────────────

import type {
  CivitaiFamilyMapping,
  CivitaiGenerationDetails,
  CivitaiLoraMatch,
  CivitaiPromptCard,
  CivitaiPromptSearchRequest,
  CivitaiPromptSearchResponse,
} from "../types/civitai";

export async function searchCivitaiPrompts(
  request: CivitaiPromptSearchRequest
): Promise<CivitaiPromptSearchResponse> {
  if (isTauri()) {
    const { invoke } = await import("@tauri-apps/api/core");
    return await invoke<CivitaiPromptSearchResponse>("search_civitai_prompts", {
      request,
    });
  }
  return {
    items: [],
    next_cursor: null,
    host_used: request.host ?? "civitai.com",
    from_cache: false,
  };
}

export async function getCivitaiPromptDetails(
  workspacePath: string,
  card: CivitaiPromptCard,
  host?: string | null
): Promise<CivitaiGenerationDetails> {
  if (isTauri()) {
    const { invoke } = await import("@tauri-apps/api/core");
    return await invoke<CivitaiGenerationDetails>("get_civitai_prompt_details", {
      workspacePath,
      card,
      host: host ?? null,
    });
  }
  return {
    card,
    resolved_loras: card.lora_matches,
    workflow_kind: card.media_type === "video" ? "txt2vid" : "txt2img",
  };
}

export async function installCivitaiLora(
  workspacePath: string,
  lora: CivitaiLoraMatch,
  targetFamily: string
): Promise<LoraRegistryItem> {
  if (isTauri()) {
    const { invoke } = await import("@tauri-apps/api/core");
    return await invoke<LoraRegistryItem>("install_civitai_lora", {
      workspacePath,
      lora,
      targetFamily,
    });
  }
  throw new Error("Скачивание LoRA доступно только в десктопном приложении.");
}

export async function getCivitaiSupportedFamilies(): Promise<CivitaiFamilyMapping[]> {
  if (isTauri()) {
    const { invoke } = await import("@tauri-apps/api/core");
    return await invoke<CivitaiFamilyMapping[]>("get_civitai_supported_families");
  }
  return [];
}

// ─────────────────────────────────────────────────────────────────────────────
// VRAM Arbiter & Comparison Grid PNG Export
// ─────────────────────────────────────────────────────────────────────────────

export interface VramBudgetRequest {
  section: "images" | "videos";
  engine: string;
  width: number;
  height: number;
  hires_fix?: boolean;
  hires_mode?: string | null;
  duration_sec?: number | null;
  workspace_path?: string | null;
  ui_language?: "ru" | "en";
}

export interface VramBudgetEstimate {
  verdict: "fits" | "offload" | "oom_risk";
  label_ru: string;
  required_gb: number;
  effective_free_gb: number;
  total_vram_gb: number;
  ram_free_gb: number;
  is_amd: boolean;
  hint_ru: string;
  suggested_width?: number | null;
  suggested_height?: number | null;
  suggested_action_label?: string | null;
}

export async function estimateVramBudget(
  req: VramBudgetRequest
): Promise<VramBudgetEstimate | null> {
  if (isTauri()) {
    const { invoke } = await import("@tauri-apps/api/core");
    const payload = { ...req, ui_language: req.ui_language ?? getStoredUiLanguage() };
    return await invoke<VramBudgetEstimate>("estimate_vram_budget", { req: payload });
  }
  return null;
}

export async function saveComparisonGridPng(
  workspacePath: string,
  filename: string,
  bytes: Uint8Array
): Promise<string> {
  if (isTauri()) {
    const { invoke } = await import("@tauri-apps/api/core");
    return await invoke<string>("save_comparison_grid_png", {
      workspacePath,
      filename,
      bytes: Array.from(bytes),
    });
  }
  throw new Error("Сохранение сетки сравнения доступно только в десктопном приложении.");
}

// ─────────────────────────────────────────────────────────────────────────────
// Persistent Priority Job Queue (`<workspace>/queue/job_*.json`)
// ─────────────────────────────────────────────────────────────────────────────

export interface PersistentQueueJob {
  id: string;
  title: string;
  kind: "image" | "video";
  priority: number;
  status: "queued" | "running" | "completed" | "failed" | "cancelled";
  created_at_ms: number;
  payload: Record<string, unknown>;
  output_path?: string | null;
  error?: string | null;
}

export async function queueListJobs(workspacePath: string): Promise<PersistentQueueJob[]> {
  if (isTauri()) {
    const { invoke } = await import("@tauri-apps/api/core");
    return await invoke<PersistentQueueJob[]>("queue_list_jobs", { workspacePath });
  }
  return [];
}

export async function queueEnqueueJob(
  workspacePath: string,
  job: PersistentQueueJob
): Promise<PersistentQueueJob> {
  if (isTauri()) {
    const { invoke } = await import("@tauri-apps/api/core");
    return await invoke<PersistentQueueJob>("queue_enqueue_job", { workspacePath, job });
  }
  return job;
}

export async function queuePromoteJob(
  workspacePath: string,
  jobId: string
): Promise<PersistentQueueJob> {
  if (isTauri()) {
    const { invoke } = await import("@tauri-apps/api/core");
    return await invoke<PersistentQueueJob>("queue_promote_job", { workspacePath, jobId });
  }
  throw new Error("Очередь доступна только в десктопном приложении.");
}

export async function queueUpdateJobStatus(
  workspacePath: string,
  jobId: string,
  status: PersistentQueueJob["status"],
  outputPath?: string | null,
  error?: string | null
): Promise<PersistentQueueJob> {
  if (isTauri()) {
    const { invoke } = await import("@tauri-apps/api/core");
    return await invoke<PersistentQueueJob>("queue_update_job_status", {
      workspacePath,
      jobId,
      status,
      outputPath: outputPath ?? null,
      error: error ?? null,
    });
  }
  throw new Error("Очередь доступна только в десктопном приложении.");
}

export async function queueRemoveJob(workspacePath: string, jobId: string): Promise<void> {
  if (isTauri()) {
    const { invoke } = await import("@tauri-apps/api/core");
    await invoke<void>("queue_remove_job", { workspacePath, jobId });
  }
}

export async function queueClearFinished(workspacePath: string): Promise<number> {
  if (isTauri()) {
    const { invoke } = await import("@tauri-apps/api/core");
    return await invoke<number>("queue_clear_finished", { workspacePath });
  }
  return 0;
}

export async function queueRecoverOnStartup(
  workspacePath: string
): Promise<PersistentQueueJob[]> {
  if (isTauri()) {
    const { invoke } = await import("@tauri-apps/api/core");
    return await invoke<PersistentQueueJob[]>("queue_recover_on_startup", { workspacePath });
  }
  return [];
}

// ---------------------------------------------------------------------------
// Watermark / Author Signature wrappers
// ---------------------------------------------------------------------------

import {
  DEFAULT_WATERMARK_CONFIG,
  WatermarkAssetPaths,
  WatermarkConfig,
  WatermarkLogoGenResult,
  WatermarkPreset,
} from "../types/watermark";

export async function getWatermarkConfig(workspacePath: string): Promise<WatermarkConfig> {
  if (isTauri()) {
    const { invoke } = await import("@tauri-apps/api/core");
    return await invoke<WatermarkConfig>("get_watermark_config", { workspacePath });
  }
  try {
    const raw = localStorage.getItem("xaxix_watermark_cfg");
    if (raw) return { ...DEFAULT_WATERMARK_CONFIG, ...JSON.parse(raw) };
  } catch {
    // ignore
  }
  return { ...DEFAULT_WATERMARK_CONFIG };
}

export async function saveWatermarkConfig(
  workspacePath: string,
  config: WatermarkConfig
): Promise<WatermarkConfig> {
  if (isTauri()) {
    const { invoke } = await import("@tauri-apps/api/core");
    return await invoke<WatermarkConfig>("save_watermark_config", { workspacePath, config });
  }
  localStorage.setItem("xaxix_watermark_cfg", JSON.stringify(config));
  return config;
}

export async function listSystemFonts(): Promise<string[]> {
  if (isTauri()) {
    const { invoke } = await import("@tauri-apps/api/core");
    return await invoke<string[]>("list_system_fonts");
  }
  return [
    "Segoe UI",
    "Arial",
    "Verdana",
    "Georgia",
    "Impact",
    "Consolas",
    "Times New Roman",
    "Trebuchet MS",
  ];
}

export async function saveWatermarkAsset(
  workspacePath: string,
  renderedPngBase64: string,
  logoPngBase64?: string | null
): Promise<WatermarkAssetPaths> {
  if (isTauri()) {
    const { invoke } = await import("@tauri-apps/api/core");
    return await invoke<WatermarkAssetPaths>("save_watermark_asset", {
      workspacePath,
      renderedPngBase64,
      logoPngBase64: logoPngBase64 ?? null,
    });
  }
  return {
    rendered_png_path: `${workspacePath}/config/watermark_rendered.png`,
    logo_path: logoPngBase64 ? `${workspacePath}/config/watermark_logo.png` : null,
  };
}

export async function generateWatermarkLogo(
  workspacePath: string,
  prompt: string,
  style?: string
): Promise<WatermarkLogoGenResult> {
  if (isTauri()) {
    const { invoke } = await import("@tauri-apps/api/core");
    return await invoke<WatermarkLogoGenResult>("generate_watermark_logo", {
      workspacePath,
      prompt,
      style: style ?? null,
    });
  }
  throw new Error("Генерация логотипа доступна только в десктопном приложении.");
}

export async function applyWatermarkToGalleryItem(
  workspacePath: string,
  filePath: string
): Promise<string> {
  if (isTauri()) {
    const { invoke } = await import("@tauri-apps/api/core");
    return await invoke<string>("apply_watermark_to_gallery_item", {
      workspacePath,
      filePath,
    });
  }
  throw new Error("Наложение подписи доступно только в десктопном приложении.");
}

export async function listWatermarkPresets(workspacePath: string): Promise<WatermarkPreset[]> {
  if (isTauri()) {
    const { invoke } = await import("@tauri-apps/api/core");
    return await invoke<WatermarkPreset[]>("list_watermark_presets", { workspacePath });
  }
  try {
    const raw = localStorage.getItem("xaxix_watermark_presets");
    if (raw) return JSON.parse(raw) as WatermarkPreset[];
  } catch {
    // ignore
  }
  return [];
}

export async function saveWatermarkPreset(
  workspacePath: string,
  name: string,
  presetId: string | null,
  config: WatermarkConfig
): Promise<WatermarkPreset> {
  if (isTauri()) {
    const { invoke } = await import("@tauri-apps/api/core");
    return await invoke<WatermarkPreset>("save_watermark_preset", {
      workspacePath,
      name,
      presetId,
      config,
    });
  }
  const now = new Date().toISOString();
  const list = await listWatermarkPresets(workspacePath);
  const id = presetId || `wm_${Math.random().toString(36).slice(2, 10)}`;
  const idx = list.findIndex((p) => p.id === id);
  const saved: WatermarkPreset = {
    id,
    name: name.trim(),
    config: { ...config, active_preset_id: id },
    created_at: idx >= 0 ? list[idx].created_at : now,
    updated_at: now,
  };
  if (idx >= 0) list[idx] = saved;
  else list.unshift(saved);
  localStorage.setItem("xaxix_watermark_presets", JSON.stringify(list));
  return saved;
}

export async function activateWatermarkPreset(
  workspacePath: string,
  presetId: string
): Promise<WatermarkConfig> {
  if (isTauri()) {
    const { invoke } = await import("@tauri-apps/api/core");
    return await invoke<WatermarkConfig>("activate_watermark_preset", {
      workspacePath,
      presetId,
    });
  }
  const list = await listWatermarkPresets(workspacePath);
  const found = list.find((p) => p.id === presetId);
  if (!found) throw new Error("Preset not found");
  const current = await getWatermarkConfig(workspacePath);
  const next: WatermarkConfig = {
    ...found.config,
    enabled_by_default: current.enabled_by_default,
    active_preset_id: presetId,
  };
  await saveWatermarkConfig(workspacePath, next);
  return next;
}

export async function deleteWatermarkPreset(
  workspacePath: string,
  presetId: string
): Promise<void> {
  if (isTauri()) {
    const { invoke } = await import("@tauri-apps/api/core");
    await invoke("delete_watermark_preset", { workspacePath, presetId });
    return;
  }
  const list = (await listWatermarkPresets(workspacePath)).filter((p) => p.id !== presetId);
  localStorage.setItem("xaxix_watermark_presets", JSON.stringify(list));
}

// ---------------------------------------------------------------------------
// Built-in Local AI Assistant (llama.cpp + Whisper)
// ---------------------------------------------------------------------------

import type {
  AssistantChat,
  AssistantChatSummary,
  AssistantDonePayload,
  AssistantErrorPayload,
  AssistantMessage,
  AssistantSendRequest,
  AssistantStatus,
  AssistantTokenPayload,
  AssistantTranscribeResponse,
} from "../types/assistant";

export async function assistantGetStatus(workspacePath: string): Promise<AssistantStatus> {
  if (isTauri()) {
    const { invoke } = await import("@tauri-apps/api/core");
    return await invoke<AssistantStatus>("assistant_get_status", { workspacePath });
  }
  return {
    llm_status: "idle",
    active_profile: "auto",
    active_model_name: "Qwen3.5-9B",
    available_profiles: [
      { id: "auto", label: "Auto", installed: true },
      { id: "light_9b", label: "Qwen3.5-9B", installed: true },
      { id: "max_35b", label: "Qwen3.5-35B-A3B", installed: false },
    ],
    mmproj_available: true,
    whisper_installed: false,
    studio_version: "0.1.51-beta",
    gpu_summary: "Preview Mode",
  };
}

export async function assistantSendMessage(
  request: AssistantSendRequest
): Promise<AssistantMessage> {
  if (isTauri()) {
    const { invoke } = await import("@tauri-apps/api/core");
    return await invoke<AssistantMessage>("assistant_send_message", { request });
  }
  throw new Error("Assistant is available in the desktop Tauri app.");
}

export async function assistantAbort(): Promise<void> {
  if (isTauri()) {
    const { invoke } = await import("@tauri-apps/api/core");
    await invoke("assistant_abort");
  }
}

export async function assistantUnloadLlm(): Promise<boolean> {
  if (isTauri()) {
    const { invoke } = await import("@tauri-apps/api/core");
    return await invoke<boolean>("assistant_unload_llm");
  }
  return false;
}

export async function assistantSetProfile(
  workspacePath: string,
  profile: string
): Promise<string> {
  if (isTauri()) {
    const { invoke } = await import("@tauri-apps/api/core");
    return await invoke<string>("assistant_set_profile", { workspacePath, profile });
  }
  return profile;
}

export async function assistantTranscribeAudio(
  workspacePath: string,
  wavBase64: string,
  language?: string
): Promise<AssistantTranscribeResponse> {
  if (isTauri()) {
    const { invoke } = await import("@tauri-apps/api/core");
    return await invoke<AssistantTranscribeResponse>("assistant_transcribe_audio", {
      workspacePath,
      wavBase64,
      language: language ?? null,
    });
  }
  return { text: "", language: null, whisper_installed: false };
}

export async function assistantListChats(workspacePath: string): Promise<AssistantChatSummary[]> {
  if (isTauri()) {
    const { invoke } = await import("@tauri-apps/api/core");
    return await invoke<AssistantChatSummary[]>("assistant_list_chats", { workspacePath });
  }
  return [];
}

export async function assistantLoadChat(
  workspacePath: string,
  chatId: string
): Promise<AssistantChat> {
  if (isTauri()) {
    const { invoke } = await import("@tauri-apps/api/core");
    return await invoke<AssistantChat>("assistant_load_chat", { workspacePath, chatId });
  }
  throw new Error("Chat unavailable in browser preview");
}

export async function assistantNewChat(
  workspacePath: string,
  title?: string
): Promise<AssistantChat> {
  if (isTauri()) {
    const { invoke } = await import("@tauri-apps/api/core");
    return await invoke<AssistantChat>("assistant_new_chat", {
      workspacePath,
      title: title ?? null,
    });
  }
  const now = new Date().toISOString();
  return {
    id: `chat_${Math.random().toString(36).slice(2, 10)}`,
    title: title || "New chat",
    created_at: now,
    updated_at: now,
    messages: [],
  };
}

export async function assistantDeleteChat(
  workspacePath: string,
  chatId: string
): Promise<void> {
  if (isTauri()) {
    const { invoke } = await import("@tauri-apps/api/core");
    await invoke("assistant_delete_chat", { workspacePath, chatId });
  }
}

export async function onAssistantToken(
  cb: (payload: AssistantTokenPayload) => void
): Promise<() => void> {
  if (!isTauri()) return () => {};
  const { listen } = await import("@tauri-apps/api/event");
  return await listen<AssistantTokenPayload>("assistant:token", (event) => cb(event.payload));
}

export async function onAssistantDone(
  cb: (payload: AssistantDonePayload) => void
): Promise<() => void> {
  if (!isTauri()) return () => {};
  const { listen } = await import("@tauri-apps/api/event");
  return await listen<AssistantDonePayload>("assistant:done", (event) => cb(event.payload));
}

export async function onAssistantError(
  cb: (payload: AssistantErrorPayload) => void
): Promise<() => void> {
  if (!isTauri()) return () => {};
  const { listen } = await import("@tauri-apps/api/event");
  return await listen<AssistantErrorPayload>("assistant:error", (event) => cb(event.payload));
}

const EULA_LOCAL_STORAGE_KEY = "xaxix_eula_accepted_version";

export async function getEulaStatus(workspacePath?: string | null): Promise<string | null> {
  if (isTauri()) {
    try {
      const { invoke } = await import("@tauri-apps/api/core");
      const res = await invoke<string | null>("get_eula_status", {
        workspacePath: workspacePath || null,
      });
      return res || null;
    } catch {
      // fall through to localStorage fallback
    }
  }
  try {
    return localStorage.getItem(EULA_LOCAL_STORAGE_KEY);
  } catch {
    return null;
  }
}

export async function acceptEula(
  workspacePath: string | null | undefined,
  version: string
): Promise<void> {
  try {
    localStorage.setItem(EULA_LOCAL_STORAGE_KEY, version);
  } catch {
    // ignore storage errors
  }
  if (isTauri()) {
    const { invoke } = await import("@tauri-apps/api/core");
    await invoke("accept_eula", {
      workspacePath: workspacePath || null,
      version,
    });
  }
}

export async function exitApp(): Promise<void> {
  if (isTauri()) {
    const { invoke } = await import("@tauri-apps/api/core");
    await invoke("exit_app");
    return;
  }
  if (typeof window !== "undefined") {
    window.close();
  }
}
