import { LoraSlot } from "./generation";

export type ContinuityMode = "shot" | "context" | "context_drift" | "extend";
export type DirectorAudioMode = "native_scene_audio" | "global_music_only" | "mix_both";
export type DirectorSceneMode = "t2v" | "i2v" | "ref2va";
export type DirectorAspectRatio = "16:9" | "9:16" | "1:1";

export type ProjectMode = "mini_film" | "music_clip";
export type ShotType = "story" | "lipsync";
export type BibleAssetKind = "character" | "location" | "prop";
export type DirectorStep = 1 | 2 | 3 | 4;
export type ShotFixKind = "dead_eyes" | "overacting" | "unwanted_subtitles_music";
export type TransitionKind = "cut" | "crossfade" | "fade_to_black";

export interface TimelineClip {
  id: string;
  scene_id: string;
  take_id: string;
  title: string;
  trim_in_sec: number;
  trim_out_sec?: number | null;
  muted: boolean;
  transition_after: TransitionKind;
  transition_after_sec: number;
}

export interface TimelineAudioConfig {
  scene_volume: number;
  music_volume: number;
  music_offset_sec: number;
  music_trim_end_sec?: number | null;
  music_fade_in_sec: number;
  music_fade_out_sec: number;
  auto_ducking: boolean;
  auto_loudnorm?: boolean;
}

export interface DirectorTimeline {
  clips: TimelineClip[];
  audio: TimelineAudioConfig;
}

export interface DirectorScriptAuditResult {
  script_ru: string;
  summary_ru: string;
  used_fallback: boolean;
}

export interface DirectorBibleAsset {
  id: string;
  kind: BibleAssetKind;
  name: string;
  handle: string;
  description_ru: string;
  description_en: string;
  image_paths: string[];
  character_card_id?: string | null;
  acting_notes_ru?: string;
  voice_prompt_en?: string;
}

export interface MusicSection {
  name: string;
  t0: number;
  t1: number;
}

export interface MusicRun {
  t0: number;
  t1: number;
  kind: string;
  section: string;
}

export interface TranscriptSegment {
  start_sec: number;
  end_sec: number;
  text: string;
}

export interface TranscriptResult {
  language?: string | null;
  segments: TranscriptSegment[];
  full_text: string;
}

export interface DirectorMusicAnalysis {
  duration_sec: number;
  bpm: number;
  energy_step_sec: number;
  energy_curve: number[];
  sections: MusicSection[];
  runs: MusicRun[];
  transcript: TranscriptResult;
  plan_text: string;
}

export interface PlannedSceneGroup {
  group: number;
  title: string;
  location_handle: string;
  summary_ru: string;
  dialogue_hint_ru: string;
}

export interface DirectorScriptBibleResult {
  title: string;
  script_ru: string;
  bible_assets: DirectorBibleAsset[];
  scene_groups: PlannedSceneGroup[];
  used_fallback: boolean;
}

export interface DirectorTake {
  id: string;
  scene_id: string;
  video_path: string;
  seed: number;
  duration_sec: number;
  created_at: string;
  thumbnail_path?: string | null;
  take_number?: number;
  is_draft?: boolean;
  actual_duration_sec?: number | null;
}

export interface DirectorScene {
  id: string;
  order: number;
  title: string;
  duration_sec: number; // 5 | 8 | 10
  mode: DirectorSceneMode;
  continuity_mode: ContinuityMode;
  prompt_raw: string;
  prompt_en: string;
  prompt_ru?: string | null;
  reference_assets: string[];
  loras: LoraSlot[];
  seed?: number | null;
  takes: DirectorTake[];
  active_take_id?: string | null;
  scene_group?: number | null;
  scene_group_title?: string | null;
  shot_type?: ShotType;
  target_duration_sec?: number | null;
  audio_start_sec?: number | null;
  audio_end_sec?: number | null;
  audio_clip_path?: string | null;
  lyrics_line?: string | null;
  character_ids?: string[];
  location_id?: string | null;
  prop_ids?: string[];
  shot_mood?: string | null;
  shot_size?: string | null;
  camera_move?: string | null;
  speaker_id?: string | null;
  keyframe_path?: string | null;
}

export interface DirectorProject {
  id: string;
  title: string;
  aspect_ratio: DirectorAspectRatio;
  global_audio_path?: string | null;
  audio_track_kind?: "song" | "voiceover" | null;
  audio_mode: DirectorAudioMode;
  use_latent_upscale: boolean;
  global_loras: LoraSlot[];
  scenes: DirectorScene[];
  created_at: string;
  updated_at: string;
  assembled_video_path?: string | null;
  project_mode?: ProjectMode;
  draft_mode?: boolean;
  story_idea?: string;
  script_ru?: string;
  bible_assets?: DirectorBibleAsset[];
  music_analysis?: DirectorMusicAnalysis | null;
  transition_sec?: number;
  visual_style?: string;
  director_tone?: string;
  lookbook_lighting?: string;
  lookbook_palette?: string;
  lookbook_camera?: string;
  // Stage B: Project-level video generation settings
  resolution_tier?: "fast" | "standard" | "hd" | "native_720p" | "fullhd" | string | null;
  video_base_model?: "minimax_h3" | "singularity_v2" | "10eros_turbo" | string | null;
  steps?: number | null;
  upscale_mode?: "latent_2x" | "seedvr2" | "rtx_vsr" | string | null;
  codec_opsd_mode?: "off" | "standard" | "extra" | string | null;
  use_int8_vae?: boolean | null;
  seed_locked?: boolean;
  base_seed?: number | null;
  // Stage C: NLE timeline state
  timeline?: DirectorTimeline | null;
  // Working song segment (seconds) for fast Music Clip iteration
  clip_start_sec?: number | null;
  clip_end_sec?: number | null;
  // Preferred image engine for casting & locations ("qwen_21" | "flux2_klein_9b")
  bible_image_engine?: string | null;
  // Optional two-phase batch mode: static first keyframes -> MiniMax H3 I2VA
  keyframe_first_mode?: boolean;
}

export interface SplitSceneSpec {
  title: string;
  continuity_mode: string;
  duration_sec: number;
  mode: string;
  prompt_en: string;
  prompt_ru: string;
}

export interface DirectorModuleStatus {
  easy_media_installed: boolean;
  easy_media_path: string;
  ffmpeg_installed: boolean;
  ffmpeg_path: string;
  ffprobe_installed: boolean;
  ffprobe_path: string;
  is_ready: boolean;
  status_text: string;
}

export interface DirectorInstallProgress {
  stage: string;
  progress: number;
  message: string;
}

export interface DirectorRenderProgressPayload {
  project_id: string;
  scene_id: string;
  scene_index: number;
  total_scenes: number;
  phase: string;
  step: number;
  total_steps: number;
  percent: number;
  preview?: string | null;
  status_text?: string;
  current_scene?: number;
}

export interface DirectorProjectSummary {
  id: string;
  title: string;
  aspect_ratio: DirectorAspectRatio;
  scene_count: number;
  total_duration_sec: number;
  assembled_video_path?: string | null;
  created_at: string;
  updated_at: string;
}
