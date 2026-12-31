// Generation type contracts matching backend in src-tauri/src/commands.rs and workflows_image.rs / workflows_video.rs

export type ImageGenerationMode = "txt2img" | "ref2img" | "inpaint" | "character_sheet";
export type VideoGenerationMode = "t2v" | "i2v" | "fl2va" | "ref2va";

export interface OutpaintPad {
  left: number;
  top: number;
  right: number;
  bottom: number;
  feather?: number;
}

export type EditPresetId =
  | "general"
  | "remove_object"
  | "add_object"
  | "faceswap"
  | "change_bg"
  | "relight"
  | "outpaint";

export type LayoutPreset =
  | "basic_4"
  | "standard_5"
  | "head_6"
  | "outfit_4"
  | "basic4"
  | "standard5"
  | "head6"
  | "outfit4";

export type ClothingMode = "clothed" | "no_clothing";

export type StylePreset =
  | "reference"
  | "photorealism"
  | "anime"
  | "3d"
  | "as_reference"
  | "three_d";

export interface LoraSlot {
  name: string;
  weight: number;
  on: boolean;
}

export type CharacterSheetGender = "auto" | "male" | "female" | "trans";

export type CharacterSheetBackground = "white" | "gray";

export type RefSlotProcessMode = "as_is" | "clothes_only" | "remove_bg";

export interface CharacterSheetParams {
  layout: LayoutPreset;
  clothing_mode?: ClothingMode;
  style?: StylePreset;
  background?: CharacterSheetBackground;
  prompt: string;
  char_ref?: string | null;
  char_refs?: string[];
  outfit_ref?: string | null;
  outfit_ref_mode?: RefSlotProcessMode;
  available_loras?: string[];
  expressions_mode?: boolean;
  gender?: CharacterSheetGender;
  soften_body_faces?: boolean;
}

export interface CharacterSheetPanel {
  role: string;
  group: string;
  label_ru: string;
  path: string;
  relative_path: string;
  width: number;
  height: number;
  headless: boolean;
  order: number;
}

export interface CharacterSheetPanelsResponse {
  source: "direct" | "cropped_fallback" | string;
  panels_dir?: string | null;
  layout?: string | null;
  panels: CharacterSheetPanel[];
}

export interface MissingLoraInfo {
  id: string;
  name: string;
  filename: string;
  download_url: string;
}

export interface CharacterSheetSpec {
  compiled_prompt: string;
  negative_prompt: string;
  width: number;
  height: number;
  loras: LoraSlot[];
  hires_fix: boolean;
  missing_loras: MissingLoraInfo[];
}

export interface ImageGenerateRequest {
  workspace_path: string;
  mode: ImageGenerationMode;
  prompt: string;
  user_prompt?: string | null;
  prompt_ru?: string | null;
  negative_prompt?: string | null;
  draft_mode?: boolean;
  width?: number;
  height?: number;
  steps?: number;
  cfg?: number;
  sampler?: string;
  scheduler?: string;
  seed?: number | null;
  hires_fix?: boolean;
  hires_upscale_mode?: "nomos" | "seedvr2";
  selected_loras?: LoraSlot[];
  model_filename?: string | null;
  image_engine?: string | null;
  nag_strength?: "soft" | "normal" | "strict";
  edit_text_mode?: "preserve" | "clear_bubbles" | "remove_all_text" | "remove_all_and_bubbles" | "off";
  ideogram_snapback?: boolean;
  ideogram_outpaint?: IdeogramOutpaintConfig | null;
  ideogram_edit_boxes?: IdeogramNormalizedBoxPayload[] | null;
  ideogram_edit_text_boxes?: import("./prompt").IdeogramTextBoxPayload[] | null;
  reference_images?: string[];
  reference_image_modes?: RefSlotProcessMode[];
  denoise?: number | null;
  original_image?: string | null;
  mask_image?: string | null;
  outpaint_pad?: OutpaintPad | null;
  edit_preset?: string | null;
  character_sheet_params?: CharacterSheetParams | null;
  apply_watermark?: boolean;
  transparent_bg?: boolean;
}

export interface IdeogramOutpaintConfig {
  pad_left: number;
  pad_right: number;
  pad_top: number;
  pad_bottom: number;
  rotate_deg: number;
}

export interface IdeogramNormalizedBoxPayload {
  x: number;
  y: number;
  w: number;
  h: number;
}

export interface VideoGenerateRequest {
  workspace_path: string;
  mode: VideoGenerationMode;
  prompt: string;
  user_prompt?: string | null;
  prompt_ru?: string | null;
  negative_prompt?: string | null;
  draft_mode?: boolean;
  width?: number;
  height?: number;
  duration_seconds?: number;
  fps?: number;
  steps?: number;
  cfg?: number;
  sampler?: string;
  scheduler?: string;
  seed?: number | null;
  enable_upscaler?: boolean;
  upscale_mode?: "fast" | "quality" | "rtx_vsr";
  target_width?: number;
  target_height?: number;
  enable_audio?: boolean;
  no_speech?: boolean;
  selected_loras?: LoraSlot[];
  first_frame?: string | null;
  last_frame?: string | null;
  reference_images?: string[];
  reference_videos?: string[];
  reference_video_audio_flags?: boolean[];
  reference_audios?: string[];
  reference_audio?: string | null;
  ref_image_size?: "match" | "max";
  codec_opsd_mode?: "standard" | "extra" | null;
  video_base_model?: "singularity_v2" | "10eros_turbo" | null;
  apply_watermark?: boolean;
}

export interface GenerationStatus {
  is_generating: boolean;
  comfy_running: boolean;
  active_job_id?: string | null;
}

export interface GenerationProgressPayload {
  job_id: string;
  prompt_id: string;
  node?: string;
  step: number;
  total_steps: number;
  phase: string;
  percent: number;
  preview?: string | null;
}

export interface ComfyOutputImage {
  filename: string;
  subfolder: string;
  type: string;
}

export interface GenerationCompletePayload {
  job_id: string;
  prompt_id: string;
  output_filename?: string | null;
  output_path?: string | null;
  asset_id?: string | null;
  images: ComfyOutputImage[];
}

export interface GenerationErrorPayload {
  job_id: string;
  prompt_id: string;
  error: string;
}

export type ActivePresetKind =
  | "art2real"
  | "adonis_restore"
  | "ideogram_restore_4mp"
  | "ideogram_skin_degloss"
  | "ideogram_text_poster_edit"
  | "muscle_body"
  | "photo2anime"
  | "make_selfie"
  | "candid_film"
  | "cinema_relight"
  | "age_shift"
  | "outfit_change"
  | "pixel_art_clean"
  | "decensor"
  | "remove_bg";

export type PresetCategory = "all" | "body_outfit" | "style" | "light_photo" | "utility";

export type AdonisRestoreMode = "fast" | "natural" | "deep_qwen";
export type AdonisTargetSize = 1280 | 1536 | 2048;

export interface AdonisRestoreSettings {
  mode: AdonisRestoreMode;
  targetSize: AdonisTargetSize;
  preserveColors: boolean;
}

export type PixelArtGridPreset = "64" | "128" | "256";

export interface PixelArtCleanSettings {
  preset: PixelArtGridPreset;
  export1to1: boolean;
}

export interface SmartPresetOptionsState {
  // muscle_body
  physique: "fitness" | "bodybuilder" | "hardcore" | "super_hardcore" | "lean" | "curvy";
  outfitVariant: "keep_tight" | "gym" | "topless" | "nude_18";
  boostVascularity: boolean;
  protectFaceHair: boolean;
  // photo2anime
  animeStyle: "anime_2d" | "semi_real_25d" | "manga_lineart" | "comic_graphic";
  // make_selfie
  selfieAngle: "above" | "eye_level" | "mirror";
  // candid_film
  cameraStyle: "iphone_candid" | "analog_35mm" | "flash_90s";
  // cinema_relight
  lightingMood: "golden_hour" | "night_neon" | "rainy_overcast" | "bw_noir" | "studio_soft";
  // age_shift
  ageDelta: number; // legacy -1.5..+1.5
  ageSourceMode: "auto" | "manual";
  ageSourceYears: number; // 18..90
  ageShiftYears: number; // -50..+50 (target clamped 18..95)
  // outfit_change
  outfitZone: "clothes" | "top" | "bottom";
  outfitStyle:
    | "business"
    | "evening"
    | "sport"
    | "cyber_leather"
    | "beach"
    | "lingerie_18"
    | "sheer_18"
    | "nude_18";
  useAutoMask: boolean;
  // decensor
  censorType: "auto" | "mosaic" | "bar" | "blur";
  decensorStyle: "auto" | "anime_2d" | "realistic";
}

export const DEFAULT_SMART_PRESET_OPTIONS: SmartPresetOptionsState = {
  physique: "fitness",
  outfitVariant: "keep_tight",
  boostVascularity: false,
  protectFaceHair: false,
  animeStyle: "anime_2d",
  selfieAngle: "above",
  cameraStyle: "iphone_candid",
  lightingMood: "golden_hour",
  ageDelta: -0.4,
  ageSourceMode: "auto",
  ageSourceYears: 35,
  ageShiftYears: -10,
  outfitZone: "clothes",
  outfitStyle: "business",
  useAutoMask: false,
  censorType: "auto",
  decensorStyle: "auto",
};

export interface PresetCatalogItemMeta {
  id: ActivePresetKind;
  category: Exclude<PresetCategory, "all">;
  hasBadge?: boolean;
  usesComfy: boolean;
  isNeuralSmartPreset: boolean;
  compatibleEngines: Array<"qwen_21" | "base" | "ideogram46">;
  defaultEngine: "qwen_21" | "base" | "ideogram46";
}

export const PRESET_CATALOG_META: Record<ActivePresetKind, PresetCatalogItemMeta> = {
  art2real: {
    id: "art2real",
    category: "style",
    usesComfy: true,
    isNeuralSmartPreset: true,
    compatibleEngines: ["qwen_21"],
    defaultEngine: "qwen_21",
  },
  adonis_restore: {
    id: "adonis_restore",
    category: "utility",
    hasBadge: true,
    usesComfy: true,
    isNeuralSmartPreset: false,
    compatibleEngines: ["base"],
    defaultEngine: "base",
  },
  ideogram_restore_4mp: {
    id: "ideogram_restore_4mp",
    category: "utility",
    hasBadge: true,
    usesComfy: true,
    isNeuralSmartPreset: true,
    compatibleEngines: ["ideogram46"],
    defaultEngine: "ideogram46",
  },
  ideogram_skin_degloss: {
    id: "ideogram_skin_degloss",
    category: "light_photo",
    hasBadge: true,
    usesComfy: true,
    isNeuralSmartPreset: true,
    compatibleEngines: ["ideogram46", "qwen_21"],
    defaultEngine: "ideogram46",
  },
  ideogram_text_poster_edit: {
    id: "ideogram_text_poster_edit",
    category: "style",
    hasBadge: true,
    usesComfy: true,
    isNeuralSmartPreset: true,
    compatibleEngines: ["ideogram46", "qwen_21"],
    defaultEngine: "ideogram46",
  },
  muscle_body: {
    id: "muscle_body",
    category: "body_outfit",
    usesComfy: true,
    isNeuralSmartPreset: true,
    compatibleEngines: ["qwen_21", "base"],
    defaultEngine: "qwen_21",
  },
  photo2anime: {
    id: "photo2anime",
    category: "style",
    usesComfy: true,
    isNeuralSmartPreset: true,
    compatibleEngines: ["qwen_21", "base"],
    defaultEngine: "qwen_21",
  },
  make_selfie: {
    id: "make_selfie",
    category: "light_photo",
    usesComfy: true,
    isNeuralSmartPreset: true,
    compatibleEngines: ["base", "qwen_21", "ideogram46"],
    defaultEngine: "base",
  },
  candid_film: {
    id: "candid_film",
    category: "light_photo",
    usesComfy: true,
    isNeuralSmartPreset: true,
    compatibleEngines: ["qwen_21", "base"],
    defaultEngine: "qwen_21",
  },
  cinema_relight: {
    id: "cinema_relight",
    category: "light_photo",
    usesComfy: true,
    isNeuralSmartPreset: true,
    compatibleEngines: ["qwen_21", "base"],
    defaultEngine: "qwen_21",
  },
  age_shift: {
    id: "age_shift",
    category: "body_outfit",
    usesComfy: true,
    isNeuralSmartPreset: true,
    compatibleEngines: ["qwen_21", "base"],
    defaultEngine: "qwen_21",
  },
  outfit_change: {
    id: "outfit_change",
    category: "body_outfit",
    usesComfy: true,
    isNeuralSmartPreset: true,
    compatibleEngines: ["qwen_21", "base"],
    defaultEngine: "qwen_21",
  },
  pixel_art_clean: {
    id: "pixel_art_clean",
    category: "utility",
    hasBadge: true,
    usesComfy: false,
    isNeuralSmartPreset: false,
    compatibleEngines: [],
    defaultEngine: "qwen_21",
  },
  decensor: {
    id: "decensor",
    category: "utility",
    hasBadge: true,
    usesComfy: true,
    isNeuralSmartPreset: true,
    compatibleEngines: ["qwen_21", "base", "ideogram46"],
    defaultEngine: "qwen_21",
  },
  remove_bg: {
    id: "remove_bg",
    category: "utility",
    hasBadge: true,
    usesComfy: true,
    isNeuralSmartPreset: true,
    compatibleEngines: ["qwen_21"],
    defaultEngine: "qwen_21",
  },
};

export const PRESET_CATALOG_LIST: PresetCatalogItemMeta[] = [
  PRESET_CATALOG_META.art2real,
  PRESET_CATALOG_META.adonis_restore,
  PRESET_CATALOG_META.ideogram_restore_4mp,
  PRESET_CATALOG_META.ideogram_skin_degloss,
  PRESET_CATALOG_META.ideogram_text_poster_edit,
  PRESET_CATALOG_META.muscle_body,
  PRESET_CATALOG_META.outfit_change,
  PRESET_CATALOG_META.age_shift,
  PRESET_CATALOG_META.photo2anime,
  PRESET_CATALOG_META.make_selfie,
  PRESET_CATALOG_META.candid_film,
  PRESET_CATALOG_META.cinema_relight,
  PRESET_CATALOG_META.decensor,
  PRESET_CATALOG_META.remove_bg,
  PRESET_CATALOG_META.pixel_art_clean,
];
