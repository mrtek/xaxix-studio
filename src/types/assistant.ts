export type AssistantActionId =
  | "send_prompt_to_photo"
  | "send_prompt_to_video"
  | "open_preset"
  | "open_tab"
  | "open_component_manager"
  | "open_watermark_settings";

export interface AssistantActionCard {
  action_id: AssistantActionId;
  label: string;
  params: Record<string, unknown>;
}

export interface AssistantAttachment {
  path?: string | null;
  preview_data_url?: string | null;
  name: string;
}

export interface AssistantMessage {
  id: string;
  role: "user" | "assistant";
  content: string;
  timestamp: string;
  attachments: AssistantAttachment[];
  actions: AssistantActionCard[];
  included_logs: boolean;
}

export interface AssistantChat {
  id: string;
  title: string;
  created_at: string;
  updated_at: string;
  messages: AssistantMessage[];
}

export interface AssistantChatSummary {
  id: string;
  title: string;
  updated_at: string;
  message_count: number;
}

export interface AssistantProfileInfo {
  id: string;
  label: string;
  installed: boolean;
}

export interface AssistantStatus {
  llm_status: "idle" | "ready" | "busy" | string;
  active_profile: string;
  active_model_name: string;
  available_profiles: AssistantProfileInfo[];
  mmproj_available: boolean;
  whisper_installed: boolean;
  studio_version: string;
  gpu_summary: string;
}

export interface AssistantSendRequest {
  workspace_path: string;
  chat_id: string;
  user_text: string;
  images: string[];
  attachment_names: string[];
  include_logs: boolean;
  ui_language?: string;
}

export interface AssistantTranscribeResponse {
  text: string;
  language?: string | null;
  whisper_installed: boolean;
}

export interface AssistantTokenPayload {
  chat_id: string;
  message_id: string;
  delta: string;
}

export interface AssistantDonePayload {
  chat_id: string;
  message_id: string;
  content: string;
  actions: AssistantActionCard[];
  elapsed_ms: number;
  tokens: number;
  aborted: boolean;
}

export interface AssistantErrorPayload {
  chat_id: string;
  message_id: string;
  error: string;
}
