import { CharacterSheetPanel, VideoGenerationMode } from "./generation";

export type AspectRatio = "16:9" | "9:16" | "1:1" | "4:3" | "3:4" | "3:2" | "2:3" | "21:9";
export type ImageSizePreset = "standard_1mp" | "hd_1_5mp" | "custom";
export type VideoAspectRatio = AspectRatio;
export type VideoDuration = number;

export interface ResolutionOption {
  width: number;
  height: number;
  isDefault?: boolean;
}

/**
 * All resolution options are strictly multiples of 64 px for native
 * compatibility with FLUX.2 klein 9B and MiniMax H3 video pipelines.
 */
export const ASPECT_RESOLUTIONS: Record<AspectRatio, ResolutionOption[]> = {
  "16:9": [
    { width: 1024, height: 576 },
    { width: 1344, height: 768, isDefault: true },
    { width: 1600, height: 896 },
    { width: 1920, height: 1088 },
  ],
  "9:16": [
    { width: 576, height: 1024 },
    { width: 768, height: 1344, isDefault: true },
    { width: 896, height: 1600 },
    { width: 1088, height: 1920 },
  ],
  "1:1": [
    { width: 768, height: 768 },
    { width: 1024, height: 1024, isDefault: true },
    { width: 1280, height: 1280 },
    { width: 1536, height: 1536 },
  ],
  "4:3": [
    { width: 1024, height: 768 },
    { width: 1280, height: 960, isDefault: true },
    { width: 1536, height: 1152 },
  ],
  "3:4": [
    { width: 768, height: 1024 },
    { width: 960, height: 1280, isDefault: true },
    { width: 1152, height: 1536 },
  ],
  "3:2": [
    { width: 1152, height: 768 },
    { width: 1344, height: 896, isDefault: true },
    { width: 1536, height: 1024 },
  ],
  "2:3": [
    { width: 768, height: 1152 },
    { width: 896, height: 1344, isDefault: true },
    { width: 1024, height: 1536 },
  ],
  "21:9": [
    { width: 1344, height: 576 },
    { width: 1536, height: 640, isDefault: true },
    { width: 1792, height: 768 },
  ],
};

/**
 * Native 32px-aligned high-resolution presets for Ideogram 4.6 Dev:
 * ~1 MP (fast default), ~2 MP (FHD), ~4 MP (2.5K), ~8 MP (4K, auto Tiled VAE).
 */
export const IDEOGRAM46_ASPECT_RESOLUTIONS: Record<AspectRatio, ResolutionOption[]> = {
  "16:9": [
    { width: 1344, height: 768, isDefault: true },
    { width: 1920, height: 1088 },
    { width: 2560, height: 1440 },
    { width: 3840, height: 2176 },
  ],
  "9:16": [
    { width: 768, height: 1344, isDefault: true },
    { width: 1088, height: 1920 },
    { width: 1440, height: 2560 },
    { width: 2176, height: 3840 },
  ],
  "1:1": [
    { width: 1024, height: 1024, isDefault: true },
    { width: 1536, height: 1536 },
    { width: 2048, height: 2048 },
    { width: 2816, height: 2816 },
  ],
  "4:3": [
    { width: 1152, height: 864, isDefault: true },
    { width: 1600, height: 1216 },
    { width: 2304, height: 1728 },
    { width: 3264, height: 2432 },
  ],
  "3:4": [
    { width: 864, height: 1152, isDefault: true },
    { width: 1216, height: 1600 },
    { width: 1728, height: 2304 },
    { width: 2432, height: 3264 },
  ],
  "3:2": [
    { width: 1248, height: 832, isDefault: true },
    { width: 1728, height: 1152 },
    { width: 2432, height: 1632 },
    { width: 3456, height: 2304 },
  ],
  "2:3": [
    { width: 832, height: 1248, isDefault: true },
    { width: 1152, height: 1728 },
    { width: 1632, height: 2432 },
    { width: 2304, height: 3456 },
  ],
  "21:9": [
    { width: 1536, height: 640, isDefault: true },
    { width: 2176, height: 928 },
    { width: 3072, height: 1312 },
    { width: 4224, height: 1792 },
  ],
};

export function getImageAspectResolutions(
  aspectRatio: AspectRatio,
  engine?: ImageBaseModel
): ResolutionOption[] {
  if (engine === "ideogram46") {
    return IDEOGRAM46_ASPECT_RESOLUTIONS[aspectRatio] || IDEOGRAM46_ASPECT_RESOLUTIONS["16:9"];
  }
  return ASPECT_RESOLUTIONS[aspectRatio] || ASPECT_RESOLUTIONS["16:9"];
}

/**
 * Draft (~0.5 MP) 64px-aligned resolutions per aspect ratio for FLUX.2 klein 9B Draft Mode.
 * Since distilled FLUX.2 klein 9B already runs at 4 native steps, Draft Mode speeds up
 * generation by ~2-2.5x via ~0.5 MP resolution instead of dropping steps below 4.
 */
export const DRAFT_RESOLUTIONS: Record<AspectRatio, { width: number; height: number }> = {
  "16:9": { width: 896, height: 512 },
  "9:16": { width: 512, height: 896 },
  "1:1": { width: 704, height: 704 },
  "4:3": { width: 768, height: 576 },
  "3:4": { width: 576, height: 768 },
  "3:2": { width: 832, height: 576 },
  "2:3": { width: 576, height: 832 },
  "21:9": { width: 1024, height: 448 },
};

export function getDraftResolutionForAspect(ratio: AspectRatio): { width: number; height: number } {
  return DRAFT_RESOLUTIONS[ratio] || DRAFT_RESOLUTIONS["16:9"];
}

export function getDefaultResolutionForAspect(
  ratio: AspectRatio,
  imageBaseModel?: ImageBaseModel
): { width: number; height: number } {
  const list = getImageAspectResolutions(ratio, imageBaseModel);
  const found = list.find((item) => item.isDefault) || list[0];
  return { width: found.width, height: found.height };
}

export function clampDimension64(val: number, fallback: number): number {
  const num = Number.isFinite(val) ? val : fallback;
  const clamped = Math.max(512, Math.min(2048, num));
  return Math.round(clamped / 64) * 64;
}

export function resolveImageDimensions(state: {
  aspectRatio: AspectRatio;
  draftMode?: boolean;
  imageSizePreset?: ImageSizePreset;
  imageBaseModel?: ImageBaseModel;
  customWidth?: number;
  customHeight?: number;
}): { width: number; height: number } {
  if (state.draftMode) {
    return getDraftResolutionForAspect(state.aspectRatio);
  }
  const options = getImageAspectResolutions(state.aspectRatio, state.imageBaseModel);
  if (state.customWidth && state.customHeight) {
    const exactMatch = options.find(
      (opt) => opt.width === state.customWidth && opt.height === state.customHeight
    );
    if (exactMatch) {
      return { width: exactMatch.width, height: exactMatch.height };
    }
  }
  const def = options.find((opt) => opt.isDefault) || options[0];
  return def
    ? { width: def.width, height: def.height }
    : getDefaultResolutionForAspect(state.aspectRatio);
}

/**
 * Resolves the actual output dimensions when Hires Fix 2x is enabled.
 * - 8–12 GB VRAM (Variant A): caps long side at 2560 px when base area >= 1.8 MP to prevent OOM.
 * - 16–24+ GB VRAM (Variant B): true 2x upscale (with tiled VAE for >= 1.8 MP).
 */
export function resolveHiresOutputDimensions(
  width: number,
  height: number,
  vramGb?: number | null
): { width: number; height: number; isCapped: boolean } {
  const area = width * height;
  const isLowVram = typeof vramGb === "number" && vramGb > 0 && vramGb < 15.0;
  if (isLowVram && area >= 1_800_000) {
    const longSide = Math.max(width, height, 1);
    if (longSide * 2 > 2560) {
      const ratio = 2560 / (longSide * 2);
      return {
        width: Math.round(width * 2 * ratio),
        height: Math.round(height * 2 * ratio),
        isCapped: true,
      };
    }
  }
  return {
    width: width * 2,
    height: height * 2,
    isCapped: false,
  };
}

export type LoRAMode = "auto" | "manual" | "off";

export type ImageBaseModel = "base" | "moss_mix" | "qwen_21" | "ideogram46";

// legacy fallback
export function normalizeImageBaseModel(raw: unknown): ImageBaseModel {
  if (raw === "qwen_21" || raw === "moss_mix" || raw === "ideogram46" || raw === "base") return raw;
  return "base";
}
export type HiresUpscaleMode = "nomos" | "seedvr2";
export type VideoUpscaleMode = "fast" | "quality" | "rtx_vsr";
export type VideoBaseModel = "singularity_v2" | "10eros_turbo";

export interface SelectedLora {
  id?: string;
  filename: string;
  weight: number;
  reason?: string;
}

export interface LoraItem {
  id: string;
  name: string;
  filename: string;
  weight: number;
  reason?: string;
  recommendedRange?: [number, number];
  isAutoSelected?: boolean;
}

export interface EnhancePromptResult {
  prompt_en: string;
  prompt_ru: string;
  negative_prompt?: string | null;
  selected_loras: SelectedLora[];
}

export type EnhanceTemperatureMode = "strict" | "balanced" | "creative";

export interface EnhancePromptRequest {
  prompt: string;
  category: "image" | "video";
  tab?: string;
  skill_id?: string;
  lora_mode: LoRAMode;
  manual_loras?: SelectedLora[];
  workspace_path?: string;
  images?: string[];
  image_engine?: ImageBaseModel;
  user_negative_prompt?: string;
  temperature_mode?: EnhanceTemperatureMode;
  edit_preset?: string;
  duration_seconds?: number;
  ref_video_count?: number;
  ref_video_audio_flags?: boolean[];
  ref_audio_count?: number;
  charsheet_clothing_mode?: string;
  charsheet_gender?: string;
  ui_language?: "ru" | "en";
  no_speech?: boolean;
  charsheet_style?: string;
  reference_image_roles?: string[];
  ideogram_json_mode?: boolean;
  ideogram_text_boxes?: IdeogramTextBoxPayload[];
}

export interface IdeogramTextBoxPayload {
  x: number;
  y: number;
  w: number;
  h: number;
  text: string;
  style: string;
  zone: string;
  align?: "left" | "center" | "right";
  font_style?: "auto" | "sans" | "serif" | "display" | "script" | "neon" | "vintage" | "mono";
  font_size?: "s" | "m" | "l" | "xl";
  color_hex?: string;
  effect?: "none" | "shadow" | "outline" | "neon_glow" | "metallic" | "3d";
  action?: "add" | "replace" | "remove";
}

export type SkillMode = "always" | "auto" | "off";

export interface SkillEntry {
  id: string;
  name: string;
  description: string;
  mode: SkillMode;
  keywords: string[];
  category: "image" | "video" | "all";
  source: "builtin" | "custom";
  is_overridden: boolean;
  content: string;
}

export interface CharacterCard {
  id: string;
  handle: string;
  display_name: string;
  description_en: string;
  description_ru: string;
  image_path: string;
  created_at: string;
  panels?: CharacterSheetPanel[];
  outfit_sheet_path?: string | null;
  ref2va_export_mode?: "panels" | "sheet" | null;
}

export interface ResolvedCharacterMentions {
  expanded_prompt: string;
  matched_cards: CharacterCard[];
  reference_images: string[];
  reference_image_roles?: string[];
  ideogram_json_mode?: boolean;
  ideogram_text_boxes?: IdeogramTextBoxPayload[];
}

export interface IdeogramTextBoxPayload {
  x: number;
  y: number;
  w: number;
  h: number;
  text: string;
  style: string;
  zone: string;
  align?: "left" | "center" | "right";
  font_style?: "auto" | "sans" | "serif" | "display" | "script" | "neon" | "vintage" | "mono";
  font_size?: "s" | "m" | "l" | "xl";
  color_hex?: string;
  effect?: "none" | "shadow" | "outline" | "neon_glow" | "metallic" | "3d";
  action?: "add" | "replace" | "remove";
}

export type MainSection = "images" | "videos";

export type ImageTab = "txt2img" | "ref2img" | "edit" | "charsheet" | "presets";
export type VideoTab = "txt2vid" | "img2vid" | "flf2vid" | "ref2vid" | "remaster2k" | "charswap" | "director";

export type AppView = "wizard" | "studio";

export interface PromptState {
  userPrompt: string;
  promptRu: string;
  promptEn: string;
  negativePrompt?: string;
  negativePromptIsAuto?: boolean;
  enhanceTemperatureMode?: EnhanceTemperatureMode;
  imageBaseModel?: ImageBaseModel;
  videoBaseModel?: VideoBaseModel;
  /** Native RGBA transparent PNG background (Qwen-Image-2.1 only) */
  transparentBg?: boolean;
  loras: LoraItem[];
  aspectRatio: AspectRatio;
  imageSizePreset?: ImageSizePreset;
  customWidth?: number;
  customHeight?: number;
  draftMode?: boolean;
  steps?: number;
  batchCount?: 1 | 2 | 4;
  nagStrength?: "soft" | "normal" | "strict";
  ideogramSnapback?: boolean;
  ideogramJsonMode?: boolean;
  ideogramOutpaintEnabled?: boolean;
  ideogramOutpaint?: {
    pad_left: number;
    pad_right: number;
    pad_top: number;
    pad_bottom: number;
    rotate_deg: number;
  };
  ideogramEditBoxesEnabled?: boolean;
  ideogramEditBoxes?: { id: string; x: number; y: number; w: number; h: number }[];
  ideogramTextBoxesEnabled?: boolean;
  ideogramTextBoxes?: {
    id: string;
    x: number;
    y: number;
    w: number;
    h: number;
    text: string;
    style: string;
    align?: "left" | "center" | "right";
    font_style?: "auto" | "sans" | "serif" | "display" | "script" | "neon" | "vintage" | "mono";
    font_size?: "s" | "m" | "l" | "xl";
    color_hex?: string;
    effect?: "none" | "shadow" | "outline" | "neon_glow" | "metallic" | "3d";
    action?: "add" | "replace" | "remove";
  }[];
  ideogramEditTextBoxesEnabled?: boolean;
  ideogramEditTextBoxes?: {
    id: string;
    x: number;
    y: number;
    w: number;
    h: number;
    text: string;
    style: string;
    align?: "left" | "center" | "right";
    font_style?: "auto" | "sans" | "serif" | "display" | "script" | "neon" | "vintage" | "mono";
    font_size?: "s" | "m" | "l" | "xl";
    color_hex?: string;
    effect?: "none" | "shadow" | "outline" | "neon_glow" | "metallic" | "3d";
    action?: "add" | "replace" | "remove";
  }[];
  hiresFix: boolean;
  hiresUpscaleMode?: HiresUpscaleMode;
  videoDuration?: VideoDuration;
  videoEnableUpscaler?: boolean;
  videoUpscaleMode?: VideoUpscaleMode;
  videoEnableAudio?: boolean;
  videoNoSpeech?: boolean;
  videoAspectRatio?: VideoAspectRatio;
  videoWidth?: number;
  videoHeight?: number;
  loraMode: LoRAMode;
  seed: number;
  randomSeed: boolean;
  isEnhancing: boolean;
  isGenerating: boolean;
  enhanceError?: string | null;
}

export function mapVideoTabToMode(tab: VideoTab): VideoGenerationMode {
  switch (tab) {
    case "txt2vid":
      return "t2v";
    case "img2vid":
      return "i2v";
    case "flf2vid":
      return "fl2va";
    case "ref2vid":
      return "ref2va";
    case "director":
    default:
      return "t2v";
  }
}

export interface VideoResolutionOption {
  width: number;
  height: number;
  label: string;
  tierLabel: string;
  minVramGb: number;
}

/**
 * 32px-aligned video resolution presets for MiniMax H3 (MAX_PIXELS = 768 * 1344 = 1,032,192).
 */
export const VIDEO_ASPECT_RESOLUTIONS: Record<VideoAspectRatio, VideoResolutionOption[]> = {
  "16:9": [
    { width: 640, height: 384, label: "640×384", tierLabel: "0.25 MP", minVramGb: 8 },
    { width: 896, height: 512, label: "896×512", tierLabel: "0.46 MP", minVramGb: 8 },
    { width: 1024, height: 576, label: "1024×576", tierLabel: "0.59 MP", minVramGb: 10 },
    { width: 1280, height: 736, label: "1280×736", tierLabel: "0.94 MP (HD)", minVramGb: 12 },
    { width: 1344, height: 768, label: "1344×768", tierLabel: "1.03 MP (~768p)", minVramGb: 15 },
  ],
  "9:16": [
    { width: 384, height: 640, label: "384×640", tierLabel: "0.25 MP", minVramGb: 8 },
    { width: 512, height: 896, label: "512×896", tierLabel: "0.46 MP", minVramGb: 8 },
    { width: 576, height: 1024, label: "576×1024", tierLabel: "0.59 MP", minVramGb: 10 },
    { width: 736, height: 1280, label: "736×1280", tierLabel: "0.94 MP (HD)", minVramGb: 12 },
    { width: 768, height: 1344, label: "768×1344", tierLabel: "1.03 MP (~768p)", minVramGb: 15 },
  ],
  "1:1": [
    { width: 512, height: 512, label: "512×512", tierLabel: "0.26 MP", minVramGb: 8 },
    { width: 640, height: 640, label: "640×640", tierLabel: "0.41 MP", minVramGb: 8 },
    { width: 768, height: 768, label: "768×768", tierLabel: "0.59 MP", minVramGb: 10 },
    { width: 896, height: 896, label: "896×896", tierLabel: "0.80 MP (HD)", minVramGb: 12 },
    { width: 992, height: 992, label: "992×992", tierLabel: "0.98 MP (~768p)", minVramGb: 15 },
  ],
  "4:3": [
    { width: 512, height: 384, label: "512×384", tierLabel: "0.20 MP", minVramGb: 8 },
    { width: 640, height: 480, label: "640×480", tierLabel: "0.31 MP", minVramGb: 8 },
    { width: 832, height: 640, label: "832×640", tierLabel: "0.53 MP", minVramGb: 10 },
    { width: 1024, height: 768, label: "1024×768", tierLabel: "0.79 MP (HD)", minVramGb: 12 },
    { width: 1152, height: 864, label: "1152×864", tierLabel: "1.00 MP (~768p)", minVramGb: 15 },
  ],
  "3:4": [
    { width: 384, height: 512, label: "384×512", tierLabel: "0.20 MP", minVramGb: 8 },
    { width: 480, height: 640, label: "480×640", tierLabel: "0.31 MP", minVramGb: 8 },
    { width: 640, height: 832, label: "640×832", tierLabel: "0.53 MP", minVramGb: 10 },
    { width: 768, height: 1024, label: "768×1024", tierLabel: "0.79 MP (HD)", minVramGb: 12 },
    { width: 864, height: 1152, label: "864×1152", tierLabel: "1.00 MP (~768p)", minVramGb: 15 },
  ],
  "3:2": [
    { width: 576, height: 384, label: "576×384", tierLabel: "0.22 MP", minVramGb: 8 },
    { width: 768, height: 512, label: "768×512", tierLabel: "0.39 MP", minVramGb: 8 },
    { width: 960, height: 640, label: "960×640", tierLabel: "0.61 MP", minVramGb: 10 },
    { width: 1152, height: 768, label: "1152×768", tierLabel: "0.88 MP (HD)", minVramGb: 12 },
    { width: 1216, height: 800, label: "1216×800", tierLabel: "0.97 MP (~768p)", minVramGb: 15 },
  ],
  "2:3": [
    { width: 384, height: 576, label: "384×576", tierLabel: "0.22 MP", minVramGb: 8 },
    { width: 512, height: 768, label: "512×768", tierLabel: "0.39 MP", minVramGb: 8 },
    { width: 640, height: 960, label: "640×960", tierLabel: "0.61 MP", minVramGb: 10 },
    { width: 768, height: 1152, label: "768×1152", tierLabel: "0.88 MP (HD)", minVramGb: 12 },
    { width: 800, height: 1216, label: "800×1216", tierLabel: "0.97 MP (~768p)", minVramGb: 15 },
  ],
  "21:9": [
    { width: 672, height: 288, label: "672×288", tierLabel: "0.19 MP", minVramGb: 8 },
    { width: 896, height: 384, label: "896×384", tierLabel: "0.34 MP", minVramGb: 8 },
    { width: 1120, height: 480, label: "1120×480", tierLabel: "0.54 MP", minVramGb: 10 },
    { width: 1344, height: 576, label: "1344×576", tierLabel: "0.77 MP (HD)", minVramGb: 12 },
    { width: 1536, height: 640, label: "1536×640", tierLabel: "0.98 MP (~768p)", minVramGb: 15 },
  ],
};

export const VIDEO_DRAFT_RESOLUTIONS: Record<VideoAspectRatio, { width: number; height: number }> = {
  "16:9": { width: 640, height: 384 },
  "9:16": { width: 384, height: 640 },
  "1:1": { width: 512, height: 512 },
  "4:3": { width: 512, height: 384 },
  "3:4": { width: 384, height: 512 },
  "3:2": { width: 576, height: 384 },
  "2:3": { width: 384, height: 576 },
  "21:9": { width: 672, height: 288 },
};

/** Normalizes driver-reported VRAM (e.g. 11.7–11.99 GB on a 12 GB card) into nominal VRAM class. */
export function normalizeVramClassGb(vramGb: number): number {
  if (!Number.isFinite(vramGb) || vramGb <= 0) return 12;
  if (vramGb >= 11.5 && vramGb < 12) return 12;
  if (vramGb >= 15.3 && vramGb < 16) return 16;
  return vramGb;
}

/** Returns true when a video resolution tier exceeds the GPU's nominal VRAM class. */
export function isVideoResolutionAboveVram(
  opt: VideoResolutionOption,
  vramGb?: number
): boolean {
  const nominal = normalizeVramClassGb(vramGb && vramGb > 0 ? vramGb : 12);
  return opt.minVramGb > nominal;
}

export function getAvailableVideoResolutions(
  ratio: VideoAspectRatio,
  vramGb?: number
): VideoResolutionOption[] {
  const all = VIDEO_ASPECT_RESOLUTIONS[ratio] ?? VIDEO_ASPECT_RESOLUTIONS["16:9"];
  const nominalVram = normalizeVramClassGb(vramGb && vramGb > 0 ? vramGb : 12);
  // Always keep ~720p (minVramGb: 12) selectable instead of hard-locking to 1024×576;
  // UI shows an amber VRAM warning when opt.minVramGb > nominalVram.
  const selectableCap = Math.max(nominalVram, 12);
  const filtered = all.filter((opt) => opt.minVramGb <= selectableCap);
  return filtered.length > 0 ? filtered : all.slice(0, 2);
}

export function getDefaultVideoResolutionForAspect(
  ratio: VideoAspectRatio,
  vramGb?: number
): VideoResolutionOption {
  const available = getAvailableVideoResolutions(ratio, vramGb);
  // Prefer the HD tier (~12+ GB) by default if available, otherwise highest available
  const hd = available.find((opt) => opt.minVramGb === 12);
  return hd ?? available[available.length - 1];
}

export function resolveVideoDimensions(
  state: Pick<PromptState, "videoAspectRatio" | "videoWidth" | "videoHeight" | "draftMode">,
  vramGb?: number
): { width: number; height: number; isDraft: boolean; steps: number } {
  const ratio: VideoAspectRatio = state.videoAspectRatio ?? "16:9";
  if (state.draftMode) {
    const draft = VIDEO_DRAFT_RESOLUTIONS[ratio] ?? VIDEO_DRAFT_RESOLUTIONS["16:9"];
    return { width: draft.width, height: draft.height, isDraft: true, steps: 6 };
  }
  const available = getAvailableVideoResolutions(ratio, vramGb);
  const matched = available.find(
    (opt) => opt.width === state.videoWidth && opt.height === state.videoHeight
  );
  if (matched) {
    return { width: matched.width, height: matched.height, isDraft: false, steps: 8 };
  }
  const def = getDefaultVideoResolutionForAspect(ratio, vramGb);
  return { width: def.width, height: def.height, isDraft: false, steps: 8 };
}

export function getMaxVideoDurationForVram(vramGb?: number): number {
  if (vramGb && vramGb > 0) {
    if (vramGb < 10) return 5;
    if (vramGb < 15) return 10;
  }
  return 15;
}

export interface VideoMemoryEstimate {
  frames: number;
  totalGb: number;
  vramGbUsed: number;
  ramSpillGb: number;
  isTight: boolean;
  exceedsVram: boolean;
}

export function snapMinimaxDuration(secs: number): { frames: number; exactSec: number } {
  const clampedSec = Math.max(1, Math.min(15, Number.isFinite(secs) ? secs : 5));
  const rawFrames = Math.max(5, Math.min(362, Math.round(clampedSec * 24)));
  const k = Math.max(0, Math.ceil((rawFrames - 5) / 17));
  const frames = Math.max(5, Math.min(362, k * 17 + 5));
  const exactSec = Number((frames / 24).toFixed(2));
  return { frames, exactSec };
}

export function estimateVideoMemoryUsage(
  width: number,
  height: number,
  durationSec: number,
  enableAudio: boolean,
  vramGb?: number
): VideoMemoryEstimate {
  const { frames, exactSec } = snapMinimaxDuration(durationSec);
  const pixelScale = (width * height) / (1280 * 736);
  const frameScale = exactSec / 5;
  const baseModelGb = 8.4;
  const activationGb = pixelScale * frameScale * 3.9;
  const audioGb = enableAudio ? 0.6 : 0;
  const totalGb = Number((baseModelGb + activationGb + audioGb).toFixed(1));
  const physicalVram = vramGb && vramGb > 0 ? vramGb : 16;
  const vramGbUsed = Number(Math.min(physicalVram, totalGb).toFixed(1));
  const ramSpillGb = Number(Math.max(0, totalGb - physicalVram).toFixed(1));
  return {
    frames,
    totalGb,
    vramGbUsed,
    ramSpillGb,
    isTight: totalGb > physicalVram * 0.9,
    exceedsVram: totalGb > physicalVram,
  };
}

/**
 * 8px-aligned FullHD (1080p short/vertical edge) target resolutions for video upscaling.
 */
export const VIDEO_FULLHD_RESOLUTIONS: Record<VideoAspectRatio, { width: number; height: number }> = {
  "16:9": { width: 1920, height: 1080 },
  "9:16": { width: 1080, height: 1920 },
  "1:1": { width: 1440, height: 1440 },
  "4:3": { width: 1440, height: 1080 },
  "3:4": { width: 1080, height: 1440 },
  "3:2": { width: 1624, height: 1080 },
  "2:3": { width: 1080, height: 1624 },
  "21:9": { width: 2520, height: 1080 },
};

export function resolveVideoFullHdDimensions(ratio: VideoAspectRatio): {
  width: number;
  height: number;
} {
  return VIDEO_FULLHD_RESOLUTIONS[ratio] ?? VIDEO_FULLHD_RESOLUTIONS["16:9"];
}
