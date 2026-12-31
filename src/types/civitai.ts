import type { AspectRatio, ImageBaseModel, LoraItem } from "./prompt";

export type CivitaiModelFamily =
  | "qwen_21"
  | "flux2_klein9b"
  | "moss_mix"
  | "ideogram46"
  | "minimax_h3"
  | "all";

export type CivitaiHost = "civitai.com" | "civitai.red";
export type CivitaiSort = "Most Reactions" | "Most Comments" | "Newest";
export type CivitaiPeriod = "AllTime" | "Year" | "Month" | "Week" | "Day";
export type CivitaiMediaType = "image" | "video";

export type CivitaiLoraStatus =
  | "installed"
  | "downloadable"
  | "incompatible_or_unknown";

export interface CivitaiFamilyMapping {
  family_id: string;
  label_ru: string;
  media_type: CivitaiMediaType;
  local_base_model: string;
  civitai_base_models: string[];
}

export interface CivitaiPromptSearchRequest {
  workspace_path: string;
  model_family: CivitaiModelFamily;
  media_type?: CivitaiMediaType;
  host?: CivitaiHost;
  browsing_level: number;
  sort: CivitaiSort;
  period: CivitaiPeriod;
  query?: string | null;
  only_with_prompt: boolean;
  only_comfyui: boolean;
  cursor?: string | null;
  limit?: number;
}

export interface CivitaiLoraMatch {
  status: CivitaiLoraStatus;
  display_name: string;
  weight?: number | null;
  civitai_model_id?: number | null;
  civitai_version_id?: number | null;
  hash?: string | null;
  civitai_base_model?: string | null;
  download_url?: string | null;
  model_url?: string | null;
  filename?: string | null;
  size_mb?: number | null;
  trigger_words: string[];
  preview_url?: string | null;
  local_lora_id?: string | null;
  local_filename?: string | null;
  incompatibility_reason?: string | null;
}

export interface CivitaiPromptCard {
  id: number;
  media_type: CivitaiMediaType;
  url: string;
  thumbnail_url: string;
  width: number;
  height: number;
  browsing_level: number;
  nsfw_level: string;
  base_model: string;
  xaxix_family?: string | null;
  username?: string | null;
  created_at?: string | null;
  post_url: string;
  reactions_count: number;
  comment_count: number;
  prompt: string;
  negative_prompt?: string | null;
  steps?: number | null;
  cfg_scale?: number | null;
  sampler?: string | null;
  scheduler?: string | null;
  seed?: number | null;
  is_comfyui: boolean;
  model_version_ids: number[];
  raw_meta?: unknown;
  lora_matches: CivitaiLoraMatch[];
}

export interface CivitaiPromptSearchResponse {
  items: CivitaiPromptCard[];
  next_cursor?: string | null;
  host_used: string;
  from_cache: boolean;
}

export interface CivitaiGenerationDetails {
  card: CivitaiPromptCard;
  resolved_loras: CivitaiLoraMatch[];
  workflow_kind?: string | null;
}

export interface CivitaiFilterState {
  modelFamily: CivitaiModelFamily;
  host: CivitaiHost;
  browsingLevel: number;
  sort: CivitaiSort;
  period: CivitaiPeriod;
  query: string;
  onlyWithPrompt: boolean;
  onlyComfyui: boolean;
}

export interface CivitaiApplyPayload {
  sourceMode: "txt2img" | "txt2vid";
  cardId: number;
  postUrl: string;
  promptEn?: string;
  promptRu?: string;
  insertLang?: "en" | "ru";
  negativePrompt?: string;
  aspectRatio?: AspectRatio;
  customWidth?: number;
  customHeight?: number;
  videoAspectRatio?: AspectRatio;
  videoWidth?: number;
  videoHeight?: number;
  videoDuration?: number;
  loras?: LoraItem[];
  seed?: number;
  switchImageEngine?: ImageBaseModel;
  skippedLoraNames?: string[];
}
