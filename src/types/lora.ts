export type LoraCategory = "image" | "video";

export type LoraGroup =
  | "core"
  | "enhancer"
  | "photography"
  | "style"
  | "edit_and_sheet"
  | "slider"
  | "nsfw"
  | "motion_and_camera"
  | "edit_and_ref"
  | "custom";

export interface LoraRegistryItem {
  id: string;
  name: string;
  category: LoraCategory;
  group: string;
  base_model: string; // "FLUX.2 klein 9B" | "MOSS Image" | "MiniMax H3"
  filename: string;
  size_mb: number;
  always_on: boolean;
  nsfw: boolean;
  default_weight: number;
  recommended_range: [number, number];
  trigger_words: string[];
  tags: string[];
  modes?: string[];
  description: string;
  description_en?: string | null;
  manual_usage?: string;
  manual_usage_en?: string | null;
  download_url: string;
  model_url: string;
  preview_url?: string | null;
  is_installed?: boolean;
  is_custom?: boolean;
  preview_image?: string | null;
}

export interface LoraRegistryResponse {
  loras: LoraRegistryItem[];
  unindexed_files: string[];
}

export interface LoraDownloadProgress {
  lora_id: string;
  filename: string;
  downloaded_bytes: number;
  total_bytes: number;
  speed_mbps: number;
  progress: number;
  status: "downloading" | "completed" | "error";
  message: string;
}
