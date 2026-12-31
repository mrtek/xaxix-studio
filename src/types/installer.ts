export type InstallStage =
  | "idle"
  | "checking_space"
  | "downloading"
  | "extracting"
  | "configuring"
  | "ready"
  | "error"
  | "cancelled";

export type StepperStepId = "download" | "unpack" | "configure" | "ready";

export interface InstallProgressPayload {
  stage: string;
  current_file: string;
  item_index: number;
  total_items: number;
  downloaded_mb: number;
  total_mb: number;
  speed_mb_s: number;
  total_progress: number;
  message: string;
}

export interface WorkspaceConfig {
  workspace_path: string;
  hardware_preset_id: string;
  comfy_port: number;
  llama_port: number;
  installed_components: string[];
  has_photo_stack: boolean;
  has_video_stack: boolean;
  is_installed: boolean;
  sage_attention_enabled?: boolean;
  ui_language?: string | null;
  created_at: string;
  updated_at: string;
}

export interface ComponentStatusItem {
  id: string;
  name: string;
  category: "core" | "node" | "photo" | "video" | string;
  installed: boolean;
  path: string;
  size_display?: string;
  status_text: string;
}

export interface EngineStatusPayload {
  comfy: "running" | "stopped" | "starting";
  llama: "ready" | "idle" | "busy";
}

export type LogType = "info" | "sampler" | "warn" | "error" | "download";

export interface LogEntry {
  id: string;
  timestamp: string;
  type: LogType;
  message: string;
  source?: "comfy" | "llama" | "downloader" | "system";
}
