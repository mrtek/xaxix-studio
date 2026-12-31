// Gallery & Asset Library types matching backend in src-tauri/src/gallery.rs
import type { CharacterSheetPanel } from "./generation";

export type AssetType =
  | "image"
  | "character_sheet"
  | "imported_image"
  | "video"
  | "audio";

export type GalleryCategory =
  | "all"
  | "image"
  | "character_sheet"
  | "video"
  | "audio"
  | "favorite"
  | "imported_image";

export interface AssetRecord {
  id: string;
  filename: string;
  path: string;
  asset_type: AssetType;
  prompt_ru?: string | null;
  prompt_en?: string | null;
  loras: string[];
  seed?: number | null;
  width: number;
  height: number;
  is_favorite: boolean;
  created_at: string;
  duration?: number | null;
  thumbnail_path?: string | null;
  engine?: string | null;
  has_alpha?: boolean;
}

export interface AssetFilter {
  asset_type?: string | null;
  is_favorite?: boolean | null;
  search?: string | null;
}

export interface SidecarLoraEntry {
  filename: string;
  weight: number;
}

export interface GenerationSidecarConfig {
  schema_version: number;
  app_version: string;
  created_at: string;
  generation_time_sec?: number | null;
  filename: string;
  file_path: string;
  asset_type: string;
  mode?: string | null;
  user_prompt?: string | null;
  prompt_ru?: string | null;
  prompt_en?: string | null;
  negative_prompt?: string | null;
  model?: string | null;
  image_engine?: string | null;
  seed?: number | null;
  steps?: number | null;
  cfg?: number | null;
  sampler?: string | null;
  scheduler?: string | null;
  nag_strength?: string | null;
  width: number;
  height: number;
  draft_mode?: boolean | null;
  hires_fix?: boolean | null;
  hires_upscale_mode?: string | null;
  transparent_bg?: boolean | null;
  duration_sec?: number | null;
  fps?: number | null;
  enable_audio?: boolean | null;
  video_upscale_mode?: string | null;
  target_width?: number | null;
  target_height?: number | null;
  loras: SidecarLoraEntry[];
  reference_images?: string[];
  reference_image_modes?: string[];
  first_frame?: string | null;
  last_frame?: string | null;
  reference_audio?: string | null;
  mask_image?: string | null;
  original_image?: string | null;
  denoise?: number | null;
  character_sheet_layout?: string | null;
  character_sheet_clothing_mode?: string | null;
  character_sheet_style?: string | null;
  character_sheet_background?: string | null;
  character_sheet_gender?: string | null;
  character_sheet_expressions_mode?: boolean | null;
  character_sheet_soften_body_faces?: boolean | null;
  character_sheet_vram_tier?: string | null;
  character_sheet_panels?: CharacterSheetPanel[];
  character_sheet_outfit_ref?: string | null;
  character_sheet_outfit_mode?: string | null;
  refined?: boolean | null;
  refine_mode?: string | null;
  refine_faces_count?: number | null;
  refine_source_filename?: string | null;
}
