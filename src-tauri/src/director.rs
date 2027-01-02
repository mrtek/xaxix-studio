use std::fs;
use std::path::{Path, PathBuf};
use serde::{Deserialize, Serialize};
use uuid::Uuid;

use crate::downloader::{resolve_ffmpeg_path, resolve_ffprobe_path};
use crate::gallery;
use crate::workflows_image::LoraSlot;

#[derive(Debug, Clone, Copy, Serialize, Deserialize, PartialEq, Eq, Default)]
#[serde(rename_all = "snake_case")]
pub enum ProjectMode {
    #[default]
    MiniFilm,
    MusicClip,
}

#[derive(Debug, Clone, Copy, Serialize, Deserialize, PartialEq, Eq, Default)]
#[serde(rename_all = "snake_case")]
pub enum ShotType {
    #[default]
    Story,
    Lipsync,
}

#[derive(Debug, Clone, Copy, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "snake_case")]
pub enum BibleAssetKind {
    Character,
    Location,
    Prop,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
pub struct DirectorBibleAsset {
    pub id: String,
    pub kind: BibleAssetKind,
    pub name: String,
    #[serde(default)]
    pub handle: String,
    #[serde(default)]
    pub description_ru: String,
    #[serde(default)]
    pub description_en: String,
    #[serde(default)]
    pub image_paths: Vec<String>,
    #[serde(default)]
    pub character_card_id: Option<String>,
    #[serde(default)]
    pub acting_notes_ru: String,
    #[serde(default)]
    pub voice_prompt_en: String,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Default)]
pub struct DirectorMusicAnalysis {
    #[serde(default)]
    pub duration_sec: f64,
    #[serde(default)]
    pub bpm: f64,
    #[serde(default)]
    pub energy_step_sec: f64,
    #[serde(default)]
    pub energy_curve: Vec<f32>,
    #[serde(default)]
    pub sections: Vec<crate::sheetsage::MusicSection>,
    #[serde(default)]
    pub runs: Vec<crate::sheetsage::MusicRun>,
    #[serde(default)]
    pub transcript: crate::whisper::TranscriptResult,
    #[serde(default)]
    pub plan_text: String,
}

fn default_transition_sec() -> f32 {
    0.4
}

fn default_unity_f32() -> f32 {
    1.0
}

fn default_music_vol_f32() -> f32 {
    0.65
}

fn default_true() -> bool {
    true
}

#[derive(Debug, Clone, Copy, Serialize, Deserialize, PartialEq, Eq, Default)]
#[serde(rename_all = "snake_case")]
pub enum TransitionKind {
    #[default]
    Cut,
    Crossfade,
    FadeToBlack,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
pub struct TimelineClip {
    pub id: String,
    pub scene_id: String,
    pub take_id: String,
    #[serde(default)]
    pub title: String,
    #[serde(default)]
    pub trim_in_sec: f64,
    #[serde(default)]
    pub trim_out_sec: Option<f64>,
    #[serde(default)]
    pub muted: bool,
    #[serde(default)]
    pub transition_after: TransitionKind,
    #[serde(default = "default_transition_sec")]
    pub transition_after_sec: f32,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
pub struct TimelineAudioConfig {
    #[serde(default = "default_unity_f32")]
    pub scene_volume: f32,
    #[serde(default = "default_music_vol_f32")]
    pub music_volume: f32,
    #[serde(default)]
    pub music_offset_sec: f64,
    #[serde(default)]
    pub music_trim_end_sec: Option<f64>,
    #[serde(default)]
    pub music_fade_in_sec: f32,
    #[serde(default)]
    pub music_fade_out_sec: f32,
    #[serde(default = "default_true")]
    pub auto_ducking: bool,
    #[serde(default = "default_true")]
    pub auto_loudnorm: bool,
}

impl Default for TimelineAudioConfig {
    fn default() -> Self {
        Self {
            scene_volume: 1.0,
            music_volume: 0.65,
            music_offset_sec: 0.0,
            music_trim_end_sec: None,
            music_fade_in_sec: 0.0,
            music_fade_out_sec: 0.0,
            auto_ducking: true,
            auto_loudnorm: true,
        }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Default)]
pub struct DirectorTimeline {
    #[serde(default)]
    pub clips: Vec<TimelineClip>,
    #[serde(default)]
    pub audio: TimelineAudioConfig,
}

#[derive(Debug, Clone, Copy, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "snake_case")]
pub enum ContinuityMode {
    Shot,         // "Новая сцена" (независимый план)
    Context,      // "Продолжить бесшовно" (передача хвоста латентов)
    ContextDrift, // "Бесшовно + анти-дрифт" (контроль дрифта)
    Extend,       // "Бесшовное продолжение (22 кадра)" (MiniMaxH3AddGuide)
}

impl Default for ContinuityMode {
    fn default() -> Self {
        ContinuityMode::Shot
    }
}

#[derive(Debug, Clone, Copy, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "snake_case")]
pub enum AudioMode {
    NativeSceneAudio, // Использовать только родной звук сцен
    GlobalMusicOnly,  // Заменить звук сцен на общий музыкальный трек
    MixBoth,          // Смикшировать родной звук сцен и музыку
}

impl Default for AudioMode {
    fn default() -> Self {
        AudioMode::NativeSceneAudio
    }
}

fn default_audio_mode() -> AudioMode {
    AudioMode::NativeSceneAudio
}

#[derive(Debug, Clone, Copy, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "snake_case")]
pub enum SceneMode {
    T2v,
    I2v,
    Ref2va,
}

impl Default for SceneMode {
    fn default() -> Self {
        SceneMode::T2v
    }
}

fn default_scene_mode() -> SceneMode {
    SceneMode::T2v
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
pub struct DirectorTake {
    pub id: String,
    pub scene_id: String,
    pub video_path: String,
    pub seed: i64,
    pub duration_sec: u32,
    pub created_at: String,
    #[serde(default)]
    pub thumbnail_path: Option<String>,
    #[serde(default)]
    pub is_draft: bool,
    #[serde(default)]
    pub actual_duration_sec: Option<f64>,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
pub struct DirectorScene {
    pub id: String,
    pub order: u32,
    pub title: String,
    pub duration_sec: u32, // 5, 8, 10
    #[serde(default = "default_scene_mode")]
    pub mode: SceneMode,
    #[serde(default)]
    pub continuity_mode: ContinuityMode,
    #[serde(default)]
    pub prompt_raw: String,
    #[serde(default)]
    pub prompt_en: String,
    #[serde(default)]
    pub prompt_ru: Option<String>,
    #[serde(default)]
    pub reference_assets: Vec<String>,
    #[serde(default)]
    pub loras: Vec<LoraSlot>,
    #[serde(default)]
    pub seed: Option<i64>,
    #[serde(default)]
    pub takes: Vec<DirectorTake>,
    #[serde(default)]
    pub active_take_id: Option<String>,
    #[serde(default)]
    pub scene_group: Option<u32>,
    #[serde(default)]
    pub scene_group_title: Option<String>,
    #[serde(default)]
    pub shot_type: ShotType,
    #[serde(default)]
    pub target_duration_sec: Option<f64>,
    #[serde(default)]
    pub audio_start_sec: Option<f64>,
    #[serde(default)]
    pub audio_end_sec: Option<f64>,
    #[serde(default)]
    pub audio_clip_path: Option<String>,
    #[serde(default)]
    pub lyrics_line: Option<String>,
    #[serde(default)]
    pub character_ids: Vec<String>,
    #[serde(default)]
    pub location_id: Option<String>,
    #[serde(default)]
    pub prop_ids: Vec<String>,
    #[serde(default)]
    pub shot_mood: Option<String>,
    #[serde(default)]
    pub shot_size: Option<String>,
    #[serde(default)]
    pub camera_move: Option<String>,
    #[serde(default)]
    pub speaker_id: Option<String>,
    #[serde(default)]
    pub keyframe_path: Option<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
pub struct DirectorProject {
    pub id: String,
    pub title: String,
    pub aspect_ratio: String, // "16:9", "9:16", "1:1"
    #[serde(default)]
    pub global_audio_path: Option<String>,
    #[serde(default)]
    pub audio_track_kind: Option<String>, // "song" (default) | "voiceover"
    #[serde(default = "default_audio_mode")]
    pub audio_mode: AudioMode,
    #[serde(default)]
    pub use_latent_upscale: bool,
    #[serde(default)]
    pub global_loras: Vec<LoraSlot>,
    #[serde(default)]
    pub scenes: Vec<DirectorScene>,
    pub created_at: String,
    pub updated_at: String,
    #[serde(default)]
    pub assembled_video_path: Option<String>,
    #[serde(default)]
    pub project_mode: ProjectMode,
    #[serde(default)]
    pub draft_mode: bool,
    #[serde(default)]
    pub story_idea: String,
    #[serde(default)]
    pub script_ru: String,
    #[serde(default)]
    pub bible_assets: Vec<DirectorBibleAsset>,
    #[serde(default)]
    pub music_analysis: Option<DirectorMusicAnalysis>,
    #[serde(default = "default_transition_sec")]
    pub transition_sec: f32,
    #[serde(default)]
    pub visual_style: String,
    #[serde(default)]
    pub director_tone: String,
    #[serde(default)]
    pub lookbook_lighting: String,
    #[serde(default)]
    pub lookbook_palette: String,
    #[serde(default)]
    pub lookbook_camera: String,
    // Stage B: Project-level video generation settings
    #[serde(default)]
    pub resolution_tier: Option<String>,
    #[serde(default)]
    pub video_base_model: Option<String>,
    #[serde(default)]
    pub steps: Option<u32>,
    #[serde(default)]
    pub upscale_mode: Option<String>,
    #[serde(default)]
    pub codec_opsd_mode: Option<String>,
    #[serde(default)]
    pub use_int8_vae: Option<bool>,
    #[serde(default)]
    pub seed_locked: bool,
    #[serde(default)]
    pub base_seed: Option<i64>,
    // Stage C: NLE timeline state
    #[serde(default)]
    pub timeline: Option<DirectorTimeline>,
    // Working song segment (seconds) for fast Music Clip iteration
    #[serde(default)]
    pub clip_start_sec: Option<f64>,
    #[serde(default)]
    pub clip_end_sec: Option<f64>,
    // Preferred image engine for casting & locations ("qwen_21" | "flux2_klein_9b")
    #[serde(default)]
    pub bible_image_engine: Option<String>,
    // Optional two-phase batch mode: generate static first keyframes -> animate via I2VA
    #[serde(default)]
    pub keyframe_first_mode: bool,
}

impl DirectorProject {
    pub fn is_voiceover_audio(&self) -> bool {
        self.audio_track_kind.as_deref() == Some("voiceover")
    }
}

pub fn projects_base_dir(workspace_path: &Path) -> PathBuf {
    workspace_path.join("projects")
}

pub fn project_dir(workspace_path: &Path, project_id: &str) -> PathBuf {
    projects_base_dir(workspace_path).join(project_id)
}

pub fn project_json_path(workspace_path: &Path, project_id: &str) -> PathBuf {
    project_dir(workspace_path, project_id).join("project.json")
}

pub fn project_takes_dir(workspace_path: &Path, project_id: &str) -> PathBuf {
    project_dir(workspace_path, project_id).join("takes")
}

pub fn project_audio_clips_dir(workspace_path: &Path, project_id: &str) -> PathBuf {
    project_dir(workspace_path, project_id).join("audio_clips")
}

pub fn project_bible_dir(workspace_path: &Path, project_id: &str) -> PathBuf {
    project_dir(workspace_path, project_id).join("bible")
}

pub fn project_keyframes_dir(workspace_path: &Path, project_id: &str) -> PathBuf {
    project_dir(workspace_path, project_id).join("keyframes")
}

/// Build FFmpeg arguments to slice a song segment into a 44.1kHz stereo WAV clip.
/// Duration is clamped to `1.0..=15.08` seconds for MiniMax H3 audio conditioning.
pub fn build_slice_audio_clip_args(
    source_audio: &Path,
    out_wav: &Path,
    start_sec: f64,
    end_sec: f64,
) -> Vec<String> {
    let safe_start = if start_sec.is_finite() {
        start_sec.max(0.0)
    } else {
        0.0
    };
    let raw_dur = if end_sec.is_finite() {
        end_sec - safe_start
    } else {
        5.0
    };
    let safe_dur = raw_dur.clamp(1.0, 15.08);
    vec![
        "-y".to_string(),
        "-ss".to_string(),
        format!("{safe_start:.3}"),
        "-i".to_string(),
        source_audio.to_string_lossy().to_string(),
        "-vn".to_string(),
        "-af".to_string(),
        format!("apad=whole_dur={safe_dur:.3}"),
        "-t".to_string(),
        format!("{safe_dur:.3}"),
        "-ac".to_string(),
        "2".to_string(),
        "-ar".to_string(),
        "44100".to_string(),
        "-c:a".to_string(),
        "pcm_s16le".to_string(),
        out_wav.to_string_lossy().to_string(),
    ]
}

/// Build FFmpeg arguments to slice a **vocal-isolated** 32 kHz stereo WAV clip for MiniMax H3 AudioVAE
/// lipsync conditioning in `MusicClip` mode (reduces stereo instruments and sub-bass rumble).
/// Duration is clamped to `1.0..=15.08` seconds.
pub fn build_vocal_lipsync_clip_args(
    source_audio: &Path,
    out_wav: &Path,
    start_sec: f64,
    end_sec: f64,
    use_stereotools: bool,
) -> Vec<String> {
    let safe_start = if start_sec.is_finite() {
        start_sec.max(0.0)
    } else {
        0.0
    };
    let raw_dur = if end_sec.is_finite() {
        end_sec - safe_start
    } else {
        5.0
    };
    let safe_dur = raw_dur.clamp(1.0, 15.08);
    let af = if use_stereotools {
        format!("stereotools=mlev=1.0:slev=0.08,highpass=f=180,lowpass=f=4500,dynaudnorm=f=150:g=12,apad=whole_dur={safe_dur:.3}")
    } else {
        format!("highpass=f=180,lowpass=f=4500,dynaudnorm=f=150:g=12,apad=whole_dur={safe_dur:.3}")
    };
    vec![
        "-y".to_string(),
        "-ss".to_string(),
        format!("{safe_start:.3}"),
        "-i".to_string(),
        source_audio.to_string_lossy().to_string(),
        "-vn".to_string(),
        "-af".to_string(),
        af,
        "-t".to_string(),
        format!("{safe_dur:.3}"),
        "-ac".to_string(),
        "2".to_string(),
        "-ar".to_string(),
        "32000".to_string(),
        "-c:a".to_string(),
        "pcm_s16le".to_string(),
        out_wav.to_string_lossy().to_string(),
    ]
}

/// Slice `[start_sec, end_sec]` from `source_audio` into a fresh vocal-filtered
/// `<ws>/projects/<id>/audio_clips/shot_<scene_id>_vocal.wav` (32 kHz stereo) for MiniMax H3 lipsync.
pub fn slice_vocal_lipsync_audio_clip(
    workspace_path: &str,
    project_id: &str,
    scene_id: &str,
    source_audio: &str,
    start_sec: f64,
    end_sec: f64,
) -> Result<String, String> {
    let src = Path::new(source_audio);
    if !src.is_file() {
        return Err(format!("Исходный аудиофайл не найден: {source_audio}"));
    }
    let dir = project_audio_clips_dir(Path::new(workspace_path), project_id);
    fs::create_dir_all(&dir)
        .map_err(|e| format!("Не удалось создать папку audio_clips: {e}"))?;
    let safe_id: String = scene_id
        .chars()
        .map(|c| if c.is_ascii_alphanumeric() || c == '_' || c == '-' { c } else { '_' })
        .collect();
    let out_wav = dir.join(format!("shot_{safe_id}_vocal.wav"));
    let _ = fs::remove_file(&out_wav);

    let ffmpeg = resolve_ffmpeg_path(Path::new(workspace_path));
    let run_filter = |use_stereotools: bool| -> Result<std::process::Output, String> {
        let mut cmd = std::process::Command::new(&ffmpeg);
        cmd.args(build_vocal_lipsync_clip_args(
            src,
            &out_wav,
            start_sec,
            end_sec,
            use_stereotools,
        ));
        #[cfg(windows)]
        {
            use std::os::windows::process::CommandExt;
            cmd.creation_flags(0x0800_0000);
        }
        cmd.output()
            .map_err(|e| format!("Не удалось запустить FFmpeg для вокальной нарезки: {e}"))
    };

    let mut out = run_filter(true)?;
    if !out.status.success() || !out_wav.is_file() {
        let _ = fs::remove_file(&out_wav);
        out = run_filter(false)?;
    }
    if !out.status.success() || !out_wav.is_file() {
        return Err(format!(
            "Ошибка вокальной нарезки аудио FFmpeg: {}",
            String::from_utf8_lossy(&out.stderr).trim()
        ));
    }
    Ok(out_wav.to_string_lossy().to_string())
}

/// Slice `[start_sec, end_sec]` from `source_audio` into `<ws>/projects/<id>/audio_clips/shot_<scene_id>.wav`.
pub fn slice_audio_clip(
    workspace_path: &str,
    project_id: &str,
    scene_id: &str,
    source_audio: &str,
    start_sec: f64,
    end_sec: f64,
) -> Result<String, String> {
    let src = Path::new(source_audio);
    if !src.is_file() {
        return Err(format!("Исходный аудиофайл не найден: {source_audio}"));
    }
    let dir = project_audio_clips_dir(Path::new(workspace_path), project_id);
    fs::create_dir_all(&dir)
        .map_err(|e| format!("Не удалось создать папку audio_clips: {e}"))?;
    let safe_id: String = scene_id
        .chars()
        .map(|c| if c.is_ascii_alphanumeric() || c == '_' || c == '-' { c } else { '_' })
        .collect();
    let out_wav = dir.join(format!("shot_{safe_id}.wav"));

    let ffmpeg = resolve_ffmpeg_path(Path::new(workspace_path));
    let args = build_slice_audio_clip_args(src, &out_wav, start_sec, end_sec);

    let mut cmd = std::process::Command::new(&ffmpeg);
    cmd.args(&args);
    #[cfg(windows)]
    {
        use std::os::windows::process::CommandExt;
        cmd.creation_flags(0x0800_0000);
    }

    let out = cmd
        .output()
        .map_err(|e| format!("Не удалось запустить FFmpeg для нарезки аудио: {e}"))?;
    if !out.status.success() || !out_wav.is_file() {
        return Err(format!(
            "Ошибка нарезки аудио FFmpeg: {}",
            String::from_utf8_lossy(&out.stderr).trim()
        ));
    }
    Ok(out_wav.to_string_lossy().to_string())
}

pub fn chrono_now_string() -> String {
    let now = std::time::SystemTime::now();
    let duration = now
        .duration_since(std::time::UNIX_EPOCH)
        .unwrap_or_default();
    let secs = duration.as_secs();
    let millis = duration.subsec_millis();

    let sec = (secs % 60) as u32;
    let min = ((secs / 60) % 60) as u32;
    let hour = ((secs / 3600) % 24) as u32;
    let mut days = (secs / 86400) as i64;

    let mut year = 1970;
    loop {
        let leap = (year % 4 == 0 && year % 100 != 0) || (year % 400 == 0);
        let days_in_year = if leap { 366 } else { 365 };
        if days < days_in_year {
            break;
        }
        days -= days_in_year;
        year += 1;
    }

    let leap = (year % 4 == 0 && year % 100 != 0) || (year % 400 == 0);
    let days_in_months = [
        31,
        if leap { 29 } else { 28 },
        31,
        30,
        31,
        30,
        31,
        31,
        30,
        31,
        30,
        31,
    ];

    let mut month = 1;
    for &dim in &days_in_months {
        if days < dim {
            break;
        }
        days -= dim;
        month += 1;
    }
    let day = (days + 1) as u32;

    format!("{year:04}-{month:02}-{day:02}T{hour:02}:{min:02}:{sec:02}.{millis:03}Z")
}

/// Lists all director projects in the workspace sorted by updated_at descending
pub fn list_director_projects(workspace_path: &str) -> Result<Vec<DirectorProject>, String> {
    let base = Path::new(workspace_path);
    let p_dir = projects_base_dir(base);
    if !p_dir.exists() {
        return Ok(Vec::new());
    }

    let mut projects = Vec::new();
    let entries = fs::read_dir(&p_dir)
        .map_err(|e| format!("Failed to read projects directory {}: {e}", p_dir.display()))?;

    for entry in entries.flatten() {
        let path = entry.path();
        if path.is_dir() {
            let json_file = path.join("project.json");
            if json_file.exists() {
                if let Ok(content) = fs::read_to_string(&json_file) {
                    if let Ok(project) = serde_json::from_str::<DirectorProject>(&content) {
                        projects.push(project);
                    }
                }
            }
        }
    }

    projects.sort_by(|a, b| b.updated_at.cmp(&a.updated_at));
    Ok(projects)
}

/// Retrieves a specific director project by ID
pub fn get_director_project(workspace_path: &str, project_id: &str) -> Result<DirectorProject, String> {
    let base = Path::new(workspace_path);
    let json_file = project_json_path(base, project_id);
    if !json_file.exists() {
        return Err(format!("Проект с ID {project_id} не найден по пути {}", json_file.display()));
    }

    let content = fs::read_to_string(&json_file)
        .map_err(|e| format!("Failed to read project.json: {e}"))?;
    serde_json::from_str::<DirectorProject>(&content)
        .map_err(|e| format!("Failed to parse project.json: {e}"))
}

/// Creates a new director project with default initial scene and folder scaffolding
pub fn create_director_project(
    workspace_path: &str,
    title: &str,
    aspect_ratio: Option<&str>,
) -> Result<DirectorProject, String> {
    create_director_project_v2(workspace_path, title, aspect_ratio, ProjectMode::MiniFilm)
}

pub fn create_director_project_v2(
    workspace_path: &str,
    title: &str,
    aspect_ratio: Option<&str>,
    project_mode: ProjectMode,
) -> Result<DirectorProject, String> {
    let base = Path::new(workspace_path);
    let project_id = Uuid::new_v4().to_string();
    let takes_dir = project_takes_dir(base, &project_id);
    fs::create_dir_all(&takes_dir)
        .map_err(|e| format!("Failed to create project directory: {e}"))?;

    let now = chrono_now_string();
    let initial_scene = DirectorScene {
        id: Uuid::new_v4().to_string(),
        order: 1,
        title: if project_mode == ProjectMode::MusicClip {
            "Шот 1: Вступление".to_string()
        } else {
            "Сцена 1: Вступление".to_string()
        },
        duration_sec: 8,
        mode: SceneMode::T2v,
        continuity_mode: ContinuityMode::Shot,
        prompt_raw: "".to_string(),
        prompt_en: "".to_string(),
        prompt_ru: None,
        reference_assets: Vec::new(),
        loras: Vec::new(),
        seed: None,
        takes: Vec::new(),
        active_take_id: None,
        scene_group: Some(1),
        scene_group_title: None,
        shot_type: ShotType::Story,
        target_duration_sec: None,
        audio_start_sec: None,
        audio_end_sec: None,
        audio_clip_path: None,
        lyrics_line: None,
        character_ids: Vec::new(),
        location_id: None,
        prop_ids: Vec::new(),
        shot_mood: None,
        shot_size: None,
        camera_move: None,
        speaker_id: None,
        keyframe_path: None,
    };

    let (audio_mode, transition_sec) = match project_mode {
        ProjectMode::MusicClip => (AudioMode::GlobalMusicOnly, 0.0),
        ProjectMode::MiniFilm => (AudioMode::NativeSceneAudio, 0.4),
    };

    let project = DirectorProject {
        id: project_id,
        title: if title.trim().is_empty() {
            "Новый проект".to_string()
        } else {
            title.trim().to_string()
        },
        aspect_ratio: match aspect_ratio.unwrap_or("16:9") {
            "9:16" => "9:16".to_string(),
            "1:1" => "1:1".to_string(),
            _ => "16:9".to_string(),
        },
        global_audio_path: None,
        audio_track_kind: None,
        audio_mode,
        use_latent_upscale: false,
        global_loras: Vec::new(),
        scenes: vec![initial_scene],
        created_at: now.clone(),
        updated_at: now,
        assembled_video_path: None,
        project_mode,
        draft_mode: false,
        story_idea: String::new(),
        script_ru: String::new(),
        bible_assets: Vec::new(),
        music_analysis: None,
        transition_sec,
        visual_style: String::new(),
        director_tone: String::new(),
        lookbook_lighting: String::new(),
        lookbook_palette: String::new(),
        lookbook_camera: String::new(),
        resolution_tier: None,
        video_base_model: None,
        steps: None,
        upscale_mode: None,
        codec_opsd_mode: None,
        use_int8_vae: None,
        seed_locked: false,
        base_seed: None,
        timeline: None,
        clip_start_sec: None,
        clip_end_sec: None,
        bible_image_engine: None,
        keyframe_first_mode: false,
    };

    save_director_project(workspace_path, project)
}

static DIRECTOR_PROJECT_SAVE_LOCK: std::sync::Mutex<()> = std::sync::Mutex::new(());

/// Saves and updates a director project state atomically under a mutex
pub fn save_director_project(
    workspace_path: &str,
    mut project: DirectorProject,
) -> Result<DirectorProject, String> {
    let _guard = DIRECTOR_PROJECT_SAVE_LOCK
        .lock()
        .unwrap_or_else(|e| e.into_inner());
    let base = Path::new(workspace_path);
    let takes_dir = project_takes_dir(base, &project.id);
    if !takes_dir.exists() {
        fs::create_dir_all(&takes_dir)
            .map_err(|e| format!("Failed to create takes directory {}: {e}", takes_dir.display()))?;
    }

    project.updated_at = chrono_now_string();
    let json_file = project_json_path(base, &project.id);
    let tmp_file = json_file.with_extension("json.tmp");
    let json_str = serde_json::to_string_pretty(&project)
        .map_err(|e| format!("Failed to serialize project: {e}"))?;

    fs::write(&tmp_file, json_str)
        .map_err(|e| format!("Failed to write temp file {}: {e}", tmp_file.display()))?;

    if let Err(rename_err) = fs::rename(&tmp_file, &json_file) {
        if let Err(copy_err) = fs::copy(&tmp_file, &json_file) {
            let _ = fs::remove_file(&tmp_file);
            return Err(format!(
                "Failed to replace {} (rename: {rename_err}; copy: {copy_err})",
                json_file.display()
            ));
        }
        let _ = fs::remove_file(&tmp_file);
    }

    Ok(project)
}

/// Deletes a director project and its takes
pub fn delete_director_project(workspace_path: &str, project_id: &str) -> Result<(), String> {
    let base = Path::new(workspace_path);
    let p_dir = project_dir(base, project_id);
    if p_dir.exists() {
        fs::remove_dir_all(&p_dir)
            .map_err(|e| format!("Failed to remove project dir {}: {e}", p_dir.display()))?;
    }
    Ok(())
}

/// Formulates FFmpeg command-line arguments for multi-take concatenation with resolution normalization
/// and audio synchronization according to AudioMode.
pub fn build_ffmpeg_concat_args(
    take_paths: &[PathBuf],
    aspect_ratio: &str,
    audio_mode: AudioMode,
    global_audio_path: Option<&Path>,
    output_path: &Path,
) -> Vec<String> {
    let (width, height) = match aspect_ratio {
        "9:16" => (720, 1280),
        "1:1" => (768, 768),
        _ => (1280, 720),
    };

    let n = take_paths.len();
    let mut args = Vec::new();
    args.push("-y".to_string());

    // Input takes
    for take in take_paths {
        args.push("-i".to_string());
        args.push(take.to_string_lossy().to_string());
    }

    // Optional music input
    let has_music = global_audio_path.is_some()
        && (audio_mode == AudioMode::GlobalMusicOnly || audio_mode == AudioMode::MixBoth);
    if has_music {
        if let Some(music) = global_audio_path {
            args.push("-i".to_string());
            args.push(music.to_string_lossy().to_string());
        }
    }

    // Build filter_complex
    let mut filter = String::new();
    let mut maps = Vec::new();
    let mut extra_flags = Vec::new();

    if audio_mode == AudioMode::GlobalMusicOnly && has_music {
        // Mode 1: GlobalMusicOnly with valid music file
        // Normalize ONLY video; omit audio from scene takes to prevent crashes on silent takes
        for i in 0..n {
            filter.push_str(&format!(
                "[{i}:v]fps=24,scale={width}:{height}:force_original_aspect_ratio=decrease,pad={width}:{height}:(ow-iw)/2:(oh-ih)/2,setsar=1[v{i}];"
            ));
        }

        // Concat video only (a=0): no unconnected [aconcat] pad is ever generated
        for i in 0..n {
            filter.push_str(&format!("[v{i}]"));
        }
        filter.push_str(&format!("concat=n={n}:v=1:a=0[vconcat]"));

        // Global music audio formatting with true-peak limiter (-1 dBFS)
        let music_idx = n;
        filter.push_str(&format!(
            ";[{music_idx}:a]aformat=sample_rates=48000:channel_layouts=stereo,alimiter=limit=0.89:level=disabled:attack=2:release=40[bgmusic]"
        ));

        maps.push("-map".to_string());
        maps.push("[vconcat]".to_string());
        maps.push("-map".to_string());
        maps.push("[bgmusic]".to_string());
        extra_flags.push("-shortest".to_string());
    } else {
        // Modes 2 & 3: NativeSceneAudio, MixBoth, or GlobalMusicOnly without music
        // 1. Video & Audio normalization for each take
        for i in 0..n {
            filter.push_str(&format!(
                "[{i}:v]fps=24,scale={width}:{height}:force_original_aspect_ratio=decrease,pad={width}:{height}:(ow-iw)/2:(oh-ih)/2,setsar=1[v{i}];"
            ));
            filter.push_str(&format!(
                "[{i}:a]aformat=sample_rates=48000:channel_layouts=stereo[a{i}];"
            ));
        }

        // 2. Concat takes (both video and audio)
        for i in 0..n {
            filter.push_str(&format!("[v{i}][a{i}]"));
        }
        filter.push_str(&format!("concat=n={n}:v=1:a=1[vconcat][aconcat]"));

        // 3. Audio mapping
        match audio_mode {
            AudioMode::NativeSceneAudio | AudioMode::GlobalMusicOnly => {
                // If GlobalMusicOnly had no music, cleanly fall back to native scene audio + anti-clipping limiter
                filter.push_str(
                    ";[aconcat]alimiter=limit=0.89:level=disabled:attack=2:release=40[alimited]",
                );
                maps.push("-map".to_string());
                maps.push("[vconcat]".to_string());
                maps.push("-map".to_string());
                maps.push("[alimited]".to_string());
            }
            AudioMode::MixBoth => {
                if has_music {
                    let music_idx = n;
                    // Sidechain-duck background music under scene speech/dialogue + true-peak limiter (-1.5 dBFS)
                    filter.push_str(&format!(
                        ";[{music_idx}:a]aformat=sample_rates=48000:channel_layouts=stereo,volume=0.55[bgraw];\
[aconcat]asplit=2[scenemic][scenedet];\
[bgraw][scenedet]sidechaincompress=threshold=0.04:ratio=6:attack=40:release=350[bgducked];\
[scenemic][bgducked]amix=inputs=2:duration=first:dropout_transition=2:normalize=0,\
alimiter=limit=0.84:level=disabled:attack=2:release=40[mixedaudio]"
                    ));
                    maps.push("-map".to_string());
                    maps.push("[vconcat]".to_string());
                    maps.push("-map".to_string());
                    maps.push("[mixedaudio]".to_string());
                    extra_flags.push("-shortest".to_string());
                } else {
                    filter.push_str(
                        ";[aconcat]alimiter=limit=0.89:level=disabled:attack=2:release=40[alimited]",
                    );
                    maps.push("-map".to_string());
                    maps.push("[vconcat]".to_string());
                    maps.push("-map".to_string());
                    maps.push("[alimited]".to_string());
                }
            }
        }
    }

    args.push("-filter_complex".to_string());
    args.push(filter);

    args.extend(maps);

    // Encoding parameters
    args.push("-c:v".to_string());
    args.push("libx264".to_string());
    args.push("-preset".to_string());
    args.push("fast".to_string());
    args.push("-crf".to_string());
    args.push("19".to_string());
    args.push("-pix_fmt".to_string());
    args.push("yuv420p".to_string());
    args.push("-c:a".to_string());
    args.push("aac".to_string());
    args.push("-b:a".to_string());
    args.push("192k".to_string());

    args.extend(extra_flags);

    args.push(output_path.to_string_lossy().to_string());

    args
}

#[derive(Debug, Clone)]
pub struct AssemblyClipSpec {
    pub path: PathBuf,
    pub target_duration_sec: Option<f64>,
    pub actual_duration_sec: f64,
    pub continuity_mode: ContinuityMode,
    pub has_audio: bool,
}

/// Probes a video take using portable `ffprobe` to get `(actual_duration_sec, has_audio)`.
pub(crate) fn probe_clip_media_info(workspace_path: &Path, clip_path: &Path, fallback_dur: f64) -> (f64, bool) {
    let ffprobe_bin = resolve_ffprobe_path(workspace_path);
    let mut cmd = std::process::Command::new(&ffprobe_bin);
    cmd.args([
        "-v",
        "error",
        "-show_entries",
        "format=duration:stream=codec_type",
        "-of",
        "json",
        &clip_path.to_string_lossy(),
    ]);
    #[cfg(target_os = "windows")]
    {
        use std::os::windows::process::CommandExt;
        const CREATE_NO_WINDOW: u32 = 0x08000000;
        cmd.creation_flags(CREATE_NO_WINDOW);
    }
    let Ok(output) = cmd.output() else {
        return (fallback_dur, true);
    };
    if !output.status.success() {
        return (fallback_dur, true);
    }
    let Ok(val) = serde_json::from_slice::<serde_json::Value>(&output.stdout) else {
        return (fallback_dur, true);
    };
    let dur = val
        .get("format")
        .and_then(|f| f.get("duration"))
        .and_then(|d| d.as_str())
        .and_then(|s| s.parse::<f64>().ok())
        .filter(|d| d.is_finite() && *d > 0.1)
        .unwrap_or(fallback_dur);
    let has_audio = val
        .get("streams")
        .and_then(|s| s.as_array())
        .map(|arr| {
            arr.iter()
                .any(|st| st.get("codec_type").and_then(|c| c.as_str()) == Some("audio"))
        })
        .unwrap_or(false);
    (dur, has_audio)
}

/// Director 2.0 FFmpeg assembly builder (native `24 fps`, `loudnorm`, conditional `xfade`/`acrossfade`,
/// hard cut on `Context`/`ContextDrift`, exact `trim` to `target_duration_sec` for music clips, and `anullsrc` fallback).
pub fn build_director_assembly_args(
    clips: &[AssemblyClipSpec],
    aspect_ratio: &str,
    project_mode: ProjectMode,
    audio_mode: AudioMode,
    global_audio_path: Option<&Path>,
    transition_sec: f32,
    output_path: &Path,
) -> Vec<String> {
    build_director_assembly_args_with_offset(
        clips,
        aspect_ratio,
        project_mode,
        audio_mode,
        global_audio_path,
        transition_sec,
        0.0,
        output_path,
    )
}

/// Resolves `(music_start_sec, music_end_sec)` for final assembly.
/// Preserves explicit `0.0` start values (`>= 0.0`) so Scene 1 starting at `0:00` is never skipped.
pub fn resolve_assembly_music_range(project: &DirectorProject) -> (f64, Option<f64>) {
    let music_start_sec = project
        .clip_start_sec
        .filter(|v| v.is_finite() && *v >= 0.0)
        .or_else(|| {
            project
                .scenes
                .iter()
                .filter(|s| s.active_take_id.is_some() || !s.takes.is_empty())
                .find_map(|s| s.audio_start_sec.filter(|v| v.is_finite() && *v >= 0.0))
        })
        .unwrap_or(0.0);

    let music_end_sec = project
        .clip_end_sec
        .filter(|v| v.is_finite() && *v > music_start_sec + 0.1)
        .or_else(|| {
            if project.project_mode == ProjectMode::MusicClip {
                project
                    .scenes
                    .iter()
                    .rev()
                    .filter(|s| s.active_take_id.is_some() || !s.takes.is_empty())
                    .find_map(|s| s.audio_end_sec.filter(|v| v.is_finite() && *v > music_start_sec + 0.1))
            } else {
                None
            }
        });

    (music_start_sec, music_end_sec)
}

/// Resolves the exact target duration (seconds) for a scene.
/// Prefers `audio_end_sec - audio_start_sec` when both are valid so Music Clip cuts stay locked to the track.
pub fn resolve_scene_target_duration(scene: &DirectorScene) -> Option<f64> {
    if let (Some(start), Some(end)) = (scene.audio_start_sec, scene.audio_end_sec) {
        if start.is_finite() && end.is_finite() && end - start > 0.2 {
            return Some(((end - start) * 1000.0).round() / 1000.0);
        }
    }
    scene
        .target_duration_sec
        .filter(|d| d.is_finite() && *d > 0.2)
}

#[allow(clippy::too_many_arguments)]
pub fn build_director_assembly_args_with_offset(
    clips: &[AssemblyClipSpec],
    aspect_ratio: &str,
    project_mode: ProjectMode,
    audio_mode: AudioMode,
    global_audio_path: Option<&Path>,
    transition_sec: f32,
    music_start_sec: f64,
    output_path: &Path,
) -> Vec<String> {
    build_director_assembly_args_with_range(
        clips,
        aspect_ratio,
        project_mode,
        audio_mode,
        global_audio_path,
        transition_sec,
        music_start_sec,
        None,
        output_path,
    )
}

#[allow(clippy::too_many_arguments)]
pub fn build_director_assembly_args_with_range(
    clips: &[AssemblyClipSpec],
    aspect_ratio: &str,
    project_mode: ProjectMode,
    audio_mode: AudioMode,
    global_audio_path: Option<&Path>,
    transition_sec: f32,
    music_start_sec: f64,
    music_end_sec: Option<f64>,
    output_path: &Path,
) -> Vec<String> {
    let (width, height) = match aspect_ratio {
        "9:16" => (720, 1280),
        "1:1" => (768, 768),
        _ => (1280, 720),
    };

    let mut args = vec!["-y".to_string()];
    for clip in clips {
        args.push("-i".to_string());
        args.push(clip.path.to_string_lossy().to_string());
    }

    let has_music = global_audio_path.is_some();
    let music_idx = clips.len();
    if let Some(music_p) = global_audio_path {
        args.push("-i".to_string());
        args.push(music_p.to_string_lossy().to_string());
    }

    let effective_mode = match (audio_mode, has_music) {
        (AudioMode::GlobalMusicOnly, true) => AudioMode::GlobalMusicOnly,
        (AudioMode::MixBoth, true) => AudioMode::MixBoth,
        _ => AudioMode::NativeSceneAudio,
    };

    let mut filters: Vec<String> = Vec::new();
    let mut eff_durs: Vec<f64> = Vec::with_capacity(clips.len());

    for (i, clip) in clips.iter().enumerate() {
        let actual = clip.actual_duration_sec.max(0.2);
        let target = clip
            .target_duration_sec
            .filter(|t| t.is_finite() && *t > 0.2);
        let eff_dur = target.unwrap_or(actual);
        eff_durs.push(eff_dur);

        let mut vf = format!(
            "[{i}:v]fps=24,scale={width}:{height}:force_original_aspect_ratio=decrease,pad={width}:{height}:(ow-iw)/2:(oh-ih)/2,setsar=1,format=yuv420p"
        );
        if let Some(t) = target {
            if actual > t + 0.005 {
                vf.push_str(&format!(",trim=duration={t:.3},setpts=PTS-STARTPTS"));
            } else if actual < t - 0.005 {
                if actual >= t * 0.95 {
                    let stretch = t / actual;
                    vf.push_str(&format!(
                        ",setpts={stretch:.6}*PTS,fps=24,tpad=stop_mode=clone:stop_duration=0.100,trim=duration={t:.3},setpts=PTS-STARTPTS"
                    ));
                } else {
                    let pad = (t - actual) + 0.100;
                    vf.push_str(&format!(
                        ",tpad=stop_mode=clone:stop_duration={pad:.3},trim=duration={t:.3},setpts=PTS-STARTPTS"
                    ));
                }
            } else {
                vf.push_str(&format!(
                    ",tpad=stop_mode=clone:stop_duration=0.080,trim=duration={t:.3},setpts=PTS-STARTPTS"
                ));
            }
        } else {
            vf.push_str(",setpts=PTS-STARTPTS");
        }
        vf.push_str(&format!("[v{i}]"));
        filters.push(vf);

        if effective_mode != AudioMode::GlobalMusicOnly {
            if clip.has_audio {
                let mut af = format!(
                    "[{i}:a]aformat=sample_rates=48000:channel_layouts=stereo"
                );
                if let Some(t) = target {
                    if actual < t - 0.005 {
                        af.push_str(&format!(
                            ",apad=whole_dur={t:.3},atrim=duration={t:.3},asetpts=PTS-STARTPTS"
                        ));
                    } else {
                        af.push_str(&format!(",atrim=duration={t:.3},asetpts=PTS-STARTPTS"));
                    }
                } else {
                    af.push_str(",asetpts=PTS-STARTPTS");
                }
                af.push_str(&format!("[a{i}]"));
                filters.push(af);
            } else {
                filters.push(format!(
                    "anullsrc=r=48000:cl=stereo,atrim=duration={eff_dur:.3},asetpts=PTS-STARTPTS[a{i}]"
                ));
            }
        }
    }

    let music_trim = {
        let start = if music_start_sec.is_finite() && music_start_sec > 0.01 {
            music_start_sec
        } else {
            0.0
        };
        let valid_end = music_end_sec.filter(|e| e.is_finite() && *e > start + 0.1);
        if let Some(end) = valid_end {
            format!("atrim=start={start:.3}:end={end:.3},asetpts=PTS-STARTPTS,")
        } else if start > 0.01 {
            format!("atrim=start={start:.3},asetpts=PTS-STARTPTS,")
        } else {
            String::new()
        }
    };

    let mut maps: Vec<String> = Vec::new();
    let mut extra_flags: Vec<String> = Vec::new();
    let n = clips.len();

    if effective_mode == AudioMode::GlobalMusicOnly {
        let mut concat_in = String::new();
        for i in 0..n {
            concat_in.push_str(&format!("[v{i}]"));
        }
        filters.push(format!("{concat_in}concat=n={n}:v=1:a=0[vconcat]"));
        filters.push(format!(
            "[{music_idx}:a]{music_trim}aformat=sample_rates=48000:channel_layouts=stereo,alimiter=limit=0.89:level=disabled:attack=2:release=40[bgmusic]"
        ));
        maps.extend(["-map".to_string(), "[vconcat]".to_string(), "-map".to_string(), "[bgmusic]".to_string()]);
        extra_flags.push("-shortest".to_string());
    } else {
        // Group consecutive clips linked by Context / ContextDrift into hard-cut blocks
        let mut groups: Vec<Vec<usize>> = Vec::new();
        for i in 0..n {
            let join_prev = i > 0
                && matches!(
                    clips[i].continuity_mode,
                    ContinuityMode::Context | ContinuityMode::ContextDrift
                );
            if join_prev {
                if let Some(last) = groups.last_mut() {
                    last.push(i);
                }
            } else {
                groups.push(vec![i]);
            }
        }

        let mut group_labels: Vec<(String, String, f64)> = Vec::new();
        for (gi, grp) in groups.iter().enumerate() {
            if grp.len() == 1 {
                let idx = grp[0];
                group_labels.push((format!("[v{idx}]"), format!("[a{idx}]"), eff_durs[idx]));
            } else {
                let mut cin = String::new();
                let mut gdur = 0.0;
                for &idx in grp {
                    cin.push_str(&format!("[v{idx}][a{idx}]"));
                    gdur += eff_durs[idx];
                }
                let gv = format!("[gv{gi}]");
                let ga = format!("[ga{gi}]");
                filters.push(format!("{cin}concat=n={}:v=1:a=1{gv}{ga}", grp.len()));
                group_labels.push((gv, ga, gdur));
            }
        }

        let xfade_dur = if project_mode == ProjectMode::MusicClip && transition_sec <= 0.01 {
            0.0
        } else {
            (transition_sec as f64).clamp(0.0, 1.0)
        };
        let (final_v, final_a) = if group_labels.len() == 1 {
            (group_labels[0].0.clone(), group_labels[0].1.clone())
        } else {
            let mut cur_v = group_labels[0].0.clone();
            let mut cur_a = group_labels[0].1.clone();
            let mut timeline_len = group_labels[0].2;

            for (step_idx, (nv, na, ndur)) in group_labels.iter().skip(1).enumerate() {
                let out_v = format!("[xv{step_idx}]");
                let out_a = format!("[xa{step_idx}]");
                let can_xfade = xfade_dur > 0.05 && timeline_len >= 1.2 && *ndur >= 1.2;
                if can_xfade {
                    let offset = (timeline_len - xfade_dur).max(0.0);
                    filters.push(format!(
                        "{cur_v}{nv}xfade=transition=fade:duration={xfade_dur:.2}:offset={offset:.3}{out_v}"
                    ));
                    filters.push(format!(
                        "{cur_a}{na}acrossfade=d={xfade_dur:.2}:c1=tri:c2=tri{out_a}"
                    ));
                    timeline_len = timeline_len + *ndur - xfade_dur;
                } else {
                    filters.push(format!("{cur_v}{cur_a}{nv}{na}concat=n=2:v=1:a=1{out_v}{out_a}"));
                    timeline_len += *ndur;
                }
                cur_v = out_v;
                cur_a = out_a;
            }
            (cur_v, cur_a)
        };

        if effective_mode == AudioMode::MixBoth {
            filters.push(format!(
                "{final_a}loudnorm=I=-16:TP=-1.5:LRA=11,asplit=2[scenemic][scenedet]"
            ));
            filters.push(format!(
                "[{music_idx}:a]{music_trim}aformat=sample_rates=48000:channel_layouts=stereo,volume=0.55[bgraw]"
            ));
            filters.push(
                "[bgraw][scenedet]sidechaincompress=threshold=0.04:ratio=6:attack=40:release=350[bgducked]".to_string()
            );
            filters.push(
                "[scenemic][bgducked]amix=inputs=2:duration=first:dropout_transition=2:normalize=0,alimiter=limit=0.84:level=disabled:attack=2:release=40[mixedaudio]".to_string()
            );
            maps.extend(["-map".to_string(), final_v, "-map".to_string(), "[mixedaudio]".to_string()]);
            extra_flags.push("-shortest".to_string());
        } else {
            filters.push(format!(
                "{final_a}loudnorm=I=-16:TP=-1.5:LRA=11,alimiter=limit=0.89:level=disabled:attack=2:release=40[alimited]"
            ));
            maps.extend(["-map".to_string(), final_v, "-map".to_string(), "[alimited]".to_string()]);
        }
    }

    args.push("-filter_complex".to_string());
    args.push(filters.join(";"));
    args.extend(maps);

    args.extend([
        "-c:v".to_string(),
        "libx264".to_string(),
        "-preset".to_string(),
        "fast".to_string(),
        "-crf".to_string(),
        "19".to_string(),
        "-pix_fmt".to_string(),
        "yuv420p".to_string(),
        "-c:a".to_string(),
        "aac".to_string(),
        "-b:a".to_string(),
        "192k".to_string(),
    ]);
    args.extend(extra_flags);
    args.push(output_path.to_string_lossy().to_string());

    args
}

#[derive(Debug, Clone)]
pub struct ResolvedTimelineClipSpec {
    pub path: PathBuf,
    pub actual_duration_sec: f64,
    pub has_audio: bool,
    pub trim_in_sec: f64,
    pub trim_out_sec: Option<f64>,
    pub muted: bool,
    pub transition_after: TransitionKind,
    pub transition_after_sec: f32,
    pub target_duration_sec: Option<f64>,
}

/// Builds a complete FFmpeg filtergraph from an explicit NLE `DirectorTimeline`.
/// Supports per-clip trim in/out, mute, per-cut `Cut` / `Crossfade` / `FadeToBlack`,
/// `bt709` color stability, music offset/trim/fade-in/fade-out, volume mixing, and `auto_ducking`.
pub fn build_director_timeline_assembly_args(
    clips: &[ResolvedTimelineClipSpec],
    aspect_ratio: &str,
    audio_mode: AudioMode,
    global_audio_path: Option<&Path>,
    audio_cfg: &TimelineAudioConfig,
    output_path: &Path,
) -> Vec<String> {
    let (width, height) = match aspect_ratio {
        "9:16" => (720, 1280),
        "1:1" => (1080, 1080),
        _ => (1280, 720),
    };

    let mut args = vec!["-y".to_string()];
    for clip in clips {
        args.push("-i".to_string());
        args.push(clip.path.to_string_lossy().to_string());
    }

    let wants_music = matches!(audio_mode, AudioMode::GlobalMusicOnly | AudioMode::MixBoth);
    let has_music = wants_music && global_audio_path.is_some();
    let music_idx = clips.len();
    if has_music {
        if let Some(music_p) = global_audio_path {
            args.push("-i".to_string());
            args.push(music_p.to_string_lossy().to_string());
        }
    }

    let effective_mode = match (audio_mode, has_music) {
        (AudioMode::GlobalMusicOnly, true) => AudioMode::GlobalMusicOnly,
        (AudioMode::MixBoth, true) => AudioMode::MixBoth,
        _ => AudioMode::NativeSceneAudio,
    };

    let mut filters: Vec<String> = Vec::new();
    let mut eff_durs: Vec<f64> = Vec::with_capacity(clips.len());

    for (i, clip) in clips.iter().enumerate() {
        let actual = clip.actual_duration_sec.max(0.25);
        let t_in = if clip.trim_in_sec.is_finite() {
            clip.trim_in_sec.clamp(0.0, (actual - 0.2).max(0.0))
        } else {
            0.0
        };
        let t_out = clip
            .trim_out_sec
            .filter(|v| v.is_finite())
            .unwrap_or(actual)
            .clamp(t_in + 0.2, actual);
        let target_override = clip
            .target_duration_sec
            .filter(|t| t.is_finite() && *t > 0.2)
            .filter(|&target| {
                t_in <= 0.01
                    && clip
                        .trim_out_sec
                        .map_or(true, |o| (o - target).abs() <= 0.05 || o >= actual - 0.05)
            });

        let eff = if let Some(t) = target_override {
            t
        } else {
            (t_out - t_in).max(0.2)
        };
        eff_durs.push(eff);

        if let Some(t) = target_override {
            let mut vf = format!(
                "[{i}:v]fps=24,scale={width}:{height}:force_original_aspect_ratio=decrease,pad={width}:{height}:(ow-iw)/2:(oh-ih)/2,setsar=1,format=yuv420p"
            );
            if actual > t + 0.005 {
                vf.push_str(&format!(",trim=duration={t:.3},setpts=PTS-STARTPTS"));
            } else if actual < t - 0.005 {
                if actual >= t * 0.95 {
                    let stretch = t / actual;
                    vf.push_str(&format!(
                        ",setpts={stretch:.6}*PTS,fps=24,tpad=stop_mode=clone:stop_duration=0.100,trim=duration={t:.3},setpts=PTS-STARTPTS"
                    ));
                } else {
                    let pad = (t - actual) + 0.100;
                    vf.push_str(&format!(
                        ",tpad=stop_mode=clone:stop_duration={pad:.3},trim=duration={t:.3},setpts=PTS-STARTPTS"
                    ));
                }
            } else {
                vf.push_str(&format!(
                    ",tpad=stop_mode=clone:stop_duration=0.080,trim=duration={t:.3},setpts=PTS-STARTPTS"
                ));
            }
            vf.push_str(&format!("[v{i}]"));
            filters.push(vf);
        } else {
            filters.push(format!(
                "[{i}:v]trim=start={t_in:.3}:end={t_out:.3},setpts=PTS-STARTPTS,fps=24,scale={width}:{height}:force_original_aspect_ratio=decrease,pad={width}:{height}:(ow-iw)/2:(oh-ih)/2,setsar=1,format=yuv420p[v{i}]"
            ));
        }

        if effective_mode != AudioMode::GlobalMusicOnly {
            if clip.has_audio && !clip.muted {
                if let Some(t) = target_override {
                    if actual < t - 0.005 {
                        filters.push(format!(
                            "[{i}:a]aformat=sample_rates=48000:channel_layouts=stereo,apad=whole_dur={t:.3},atrim=duration={t:.3},asetpts=PTS-STARTPTS[a{i}]"
                        ));
                    } else {
                        filters.push(format!(
                            "[{i}:a]aformat=sample_rates=48000:channel_layouts=stereo,atrim=duration={t:.3},asetpts=PTS-STARTPTS[a{i}]"
                        ));
                    }
                } else {
                    filters.push(format!(
                        "[{i}:a]atrim=start={t_in:.3}:end={t_out:.3},asetpts=PTS-STARTPTS,aformat=sample_rates=48000:channel_layouts=stereo[a{i}]"
                    ));
                }
            } else {
                filters.push(format!(
                    "anullsrc=r=48000:cl=stereo,atrim=duration={eff:.3},asetpts=PTS-STARTPTS[a{i}]"
                ));
            }
        }
    }

    let n = clips.len();
    let include_scene_audio = effective_mode != AudioMode::GlobalMusicOnly;
    let mut cur_v = "[v0]".to_string();
    let mut cur_a = "[a0]".to_string();
    let mut timeline_len = eff_durs[0];

    for i in 0..n.saturating_sub(1) {
        let next_v = format!("[v{}]", i + 1);
        let next_a = format!("[a{}]", i + 1);
        let out_v = format!("[xv{i}]");
        let out_a = format!("[xa{i}]");
        let kind = clips[i].transition_after;
        let d = (clips[i].transition_after_sec as f64).clamp(0.0, 2.0);
        let can_xfade = kind != TransitionKind::Cut
            && d >= 0.05
            && timeline_len >= 1.0
            && eff_durs[i + 1] >= 1.0
            && timeline_len >= d + 0.2
            && eff_durs[i + 1] >= d + 0.2;

        if can_xfade {
            let xname = match kind {
                TransitionKind::FadeToBlack => "fadeblack",
                _ => "fade",
            };
            let offset = (timeline_len - d).max(0.0);
            filters.push(format!(
                "{cur_v}{next_v}xfade=transition={xname}:duration={d:.3}:offset={offset:.3}{out_v}"
            ));
            if include_scene_audio {
                filters.push(format!(
                    "{cur_a}{next_a}acrossfade=d={d:.3}:c1=tri:c2=tri{out_a}"
                ));
            }
            timeline_len += eff_durs[i + 1] - d;
        } else {
            if include_scene_audio {
                filters.push(format!(
                    "{cur_v}{cur_a}{next_v}{next_a}concat=n=2:v=1:a=1{out_v}{out_a}"
                ));
            } else {
                filters.push(format!("{cur_v}{next_v}concat=n=2:v=1:a=0{out_v}"));
            }
            timeline_len += eff_durs[i + 1];
        }
        cur_v = out_v;
        cur_a = out_a;
    }

    let scene_vol = audio_cfg.scene_volume.clamp(0.0, 1.5);
    let music_vol = audio_cfg.music_volume.clamp(0.0, 1.5);

    if has_music {
        let m_start = if audio_cfg.music_offset_sec.is_finite() {
            audio_cfg.music_offset_sec.max(0.0)
        } else {
            0.0
        };
        let mut bg = format!("[{music_idx}:a]atrim=start={m_start:.3}");
        if let Some(m_end) = audio_cfg.music_trim_end_sec.filter(|v| v.is_finite() && *v > m_start + 0.2) {
            bg.push_str(&format!(":end={m_end:.3}"));
        }
        bg.push_str(&format!(
            ",asetpts=PTS-STARTPTS,aformat=sample_rates=48000:channel_layouts=stereo,volume={music_vol:.3}"
        ));
        let fi = audio_cfg.music_fade_in_sec.clamp(0.0, 10.0) as f64;
        if fi >= 0.05 {
            bg.push_str(&format!(",afade=t=in:st=0:d={fi:.3}"));
        }
        let fo = audio_cfg.music_fade_out_sec.clamp(0.0, 10.0) as f64;
        if fo >= 0.05 && timeline_len > fo + 0.1 {
            let fo_st = (timeline_len - fo).max(0.0);
            bg.push_str(&format!(",afade=t=out:st={fo_st:.3}:d={fo:.3}"));
        }
        bg.push_str("[bgprep]");
        filters.push(bg);
    }

    let ln = if audio_cfg.auto_loudnorm {
        "loudnorm=I=-16:TP=-1.5:LRA=11,"
    } else {
        ""
    };
    match effective_mode {
        AudioMode::GlobalMusicOnly => {
            filters.push(format!(
                "[bgprep]{ln}alimiter=limit=0.89:level=disabled:attack=2:release=40[aout]"
            ));
        }
        AudioMode::NativeSceneAudio => {
            filters.push(format!(
                "{cur_a}{ln}volume={scene_vol:.3},alimiter=limit=0.89:level=disabled:attack=2:release=40[aout]"
            ));
        }
        AudioMode::MixBoth => {
            filters.push(format!(
                "{cur_a}{ln}volume={scene_vol:.3}[sceneraw]"
            ));
            if audio_cfg.auto_ducking {
                filters.push("[sceneraw]asplit=2[scduck][scmix]".to_string());
                filters.push(
                    "[bgprep][scduck]sidechaincompress=threshold=0.03:ratio=6:attack=20:release=250[bgduck]"
                        .to_string(),
                );
                filters.push(
                    "[scmix][bgduck]amix=inputs=2:duration=first:dropout_transition=2:normalize=0,alimiter=limit=0.84:level=disabled:attack=2:release=40[aout]"
                        .to_string(),
                );
            } else {
                filters.push(
                    "[sceneraw][bgprep]amix=inputs=2:duration=first:dropout_transition=2:normalize=0,alimiter=limit=0.84:level=disabled:attack=2:release=40[aout]"
                        .to_string(),
                );
            }
        }
    }

    let filter_complex = filters.join(";");
    args.push("-filter_complex".to_string());
    args.push(filter_complex);
    args.push("-map".to_string());
    args.push(cur_v);
    args.push("-map".to_string());
    args.push("[aout]".to_string());

    if effective_mode == AudioMode::GlobalMusicOnly {
        args.push("-shortest".to_string());
    }

    args.extend([
        "-c:v".to_string(),
        "libx264".to_string(),
        "-preset".to_string(),
        "fast".to_string(),
        "-crf".to_string(),
        "19".to_string(),
        "-pix_fmt".to_string(),
        "yuv420p".to_string(),
        "-color_primaries".to_string(),
        "bt709".to_string(),
        "-color_trc".to_string(),
        "bt709".to_string(),
        "-colorspace".to_string(),
        "bt709".to_string(),
        "-movflags".to_string(),
        "+faststart".to_string(),
        "-c:a".to_string(),
        "aac".to_string(),
        "-b:a".to_string(),
        "192k".to_string(),
        output_path.to_string_lossy().to_string(),
    ]);

    args
}

/// Formats seconds as standard SubRip timestamp `HH:MM:SS,mmm`.
pub fn format_srt_timestamp(sec: f64) -> String {
    let clamped = sec.max(0.0);
    let total_ms = (clamped * 1000.0).round() as u64;
    let ms = total_ms % 1000;
    let total_s = total_ms / 1000;
    let s = total_s % 60;
    let total_m = total_s / 60;
    let m = total_m % 60;
    let h = total_m / 60;
    format!("{h:02}:{m:02}:{s:02},{ms:03}")
}

fn extract_scene_subtitle_text(scene: &DirectorScene) -> Option<String> {
    if let Some(ref lyr) = scene.lyrics_line {
        let t = lyr.trim();
        if !t.is_empty() {
            return Some(t.to_string());
        }
    }
    // Check explicit MiniMax <d>...</d> dialogue tags in prompt_en / prompt_ru
    for src in [scene.prompt_ru.as_deref().unwrap_or(""), scene.prompt_en.as_str()] {
        if let Some(start) = src.find("<d>") {
            let after = &src[start + 3..];
            if let Some(end) = after.find("</d>") {
                let mut inner = after[..end].trim();
                if let Some(bracket_end) = inner.find(']') {
                    if inner.starts_with('[') {
                        inner = inner[bracket_end + 1..].trim();
                    }
                }
                if !inner.is_empty() {
                    return Some(inner.to_string());
                }
            }
        }
    }
    None
}

/// Builds UTF-8 SubRip (`.srt`) content from timeline clips, scene lyrics/dialogue,
/// or fallback music transcript segments.
pub fn build_director_srt(project: &DirectorProject) -> Result<String, String> {
    let mut cues: Vec<(f64, f64, String)> = Vec::new();

    if let Some(ref tl) = project.timeline {
        if !tl.clips.is_empty() {
            let mut cursor = 0.0_f64;
            for clip in &tl.clips {
                let scene_opt = project.scenes.iter().find(|s| s.id == clip.scene_id);
                let dur = if let Some(out) = clip.trim_out_sec {
                    (out - clip.trim_in_sec).max(0.2)
                } else if let Some(sc) = scene_opt {
                    let take = sc
                        .takes
                        .iter()
                        .find(|t| t.id == clip.take_id)
                        .or_else(|| sc.takes.last());
                    let max_d = take
                        .map(|t| t.duration_sec as f64)
                        .or(sc.target_duration_sec)
                        .unwrap_or(sc.duration_sec as f64);
                    (max_d - clip.trim_in_sec).max(0.2)
                } else {
                    5.0
                };
                if let Some(sc) = scene_opt {
                    if let Some(text) = extract_scene_subtitle_text(sc) {
                        cues.push((cursor, cursor + dur, text));
                    }
                }
                cursor += dur;
            }
        }
    }

    if cues.is_empty() {
        let mut cursor = 0.0_f64;
        for sc in &project.scenes {
            let dur = sc.target_duration_sec.unwrap_or(sc.duration_sec as f64).max(0.5);
            let t0 = sc.audio_start_sec.unwrap_or(cursor);
            let t1 = sc.audio_end_sec.unwrap_or(t0 + dur).max(t0 + 0.2);
            if let Some(text) = extract_scene_subtitle_text(sc) {
                cues.push((t0, t1, text));
            }
            cursor = t1;
        }
    }

    if cues.is_empty() {
        if let Some(ref ma) = project.music_analysis {
            for seg in &ma.transcript.segments {
                let txt = seg.text.trim();
                if !txt.is_empty() && seg.end_sec > seg.start_sec {
                    cues.push((seg.start_sec, seg.end_sec, txt.to_string()));
                }
            }
        }
    }

    if cues.is_empty() {
        return Err(
            "В проекте нет строк диалогов, текста песни или транскрипта для экспорта .srt."
                .to_string(),
        );
    }

    let mut out = String::new();
    for (i, (t0, t1, text)) in cues.iter().enumerate() {
        out.push_str(&format!(
            "{}\n{} --> {}\n{}\n\n",
            i + 1,
            format_srt_timestamp(*t0),
            format_srt_timestamp(*t1),
            text.trim()
        ));
    }
    Ok(out)
}

/// Writes `<workspace>/outputs/director/<project_id>/subtitles.srt` and returns the path.
pub fn export_director_subtitles_srt(
    workspace_path: &str,
    project_id: &str,
) -> Result<String, String> {
    let project = get_director_project(workspace_path, project_id)?;
    let srt = build_director_srt(&project)?;
    let out_dir = Path::new(workspace_path)
        .join("outputs")
        .join("director")
        .join(project_id);
    fs::create_dir_all(&out_dir)
        .map_err(|e| format!("Не удалось создать папку экспорта .srt: {e}"))?;
    let out_path = out_dir.join("subtitles.srt");
    fs::write(&out_path, srt)
        .map_err(|e| format!("Не удалось сохранить subtitles.srt: {e}"))?;
    Ok(out_path.to_string_lossy().to_string())
}

/// Assembles active takes of all scenes in a director project into a single final MP4,
/// normalizes A/V streams to prevent drift, runs FFmpeg with CREATE_NO_WINDOW,
/// and automatically registers the assembled video in the Asset Library.
pub fn assemble_director_video(workspace_path: &str, project_id: &str) -> Result<String, String> {
    let base = Path::new(workspace_path);
    let mut project = get_director_project(workspace_path, project_id)?;

    // 1. Sort scenes by order
    project.scenes.sort_by_key(|s| s.order);

    // 2. Collect active take specs in order
    let mut clip_specs: Vec<AssemblyClipSpec> = Vec::new();
    let mut total_duration = 0.0f64;
    let mut first_thumb: Option<String> = None;

    for scene in &project.scenes {
        let chosen_take = if let Some(ref active_id) = scene.active_take_id {
            scene.takes.iter().find(|t| &t.id == active_id)
        } else {
            scene.takes.last()
        };
        if let Some(take) = chosen_take {
            let p = PathBuf::from(&take.video_path);
            if p.exists() {
                let fallback_dur = take
                    .actual_duration_sec
                    .unwrap_or(take.duration_sec as f64)
                    .max(0.5);
                let (actual_dur, has_audio) = probe_clip_media_info(base, &p, fallback_dur);
                let target_dur = if project.project_mode == ProjectMode::MusicClip {
                    resolve_scene_target_duration(scene)
                } else {
                    scene.target_duration_sec.filter(|d| d.is_finite() && *d > 0.2)
                };
                total_duration += target_dur.unwrap_or(actual_dur);
                if first_thumb.is_none() && take.thumbnail_path.is_some() {
                    first_thumb = take.thumbnail_path.clone();
                }
                clip_specs.push(AssemblyClipSpec {
                    path: p,
                    target_duration_sec: target_dur,
                    actual_duration_sec: actual_dur,
                    continuity_mode: scene.continuity_mode,
                    has_audio,
                });
            }
        }
    }

    if clip_specs.is_empty() {
        return Err("В проекте нет готовых дублей для сборки видео. Сначала сгенерируйте хотя бы одну сцену.".to_string());
    }

    // 3. Resolve FFmpeg executable
    let ffmpeg_bin = resolve_ffmpeg_path(base);

    // 4. Determine output destination
    let videos_dir = base.join("outputs").join("videos");
    let _ = fs::create_dir_all(&videos_dir);

    let clean_title: String = project
        .title
        .chars()
        .map(|c| if c.is_alphanumeric() || c == '_' || c == '-' { c } else { '_' })
        .collect();
    let unique_id = Uuid::new_v4().to_string();
    let filename = format!("{clean_title}_{}.mp4", &unique_id[..8]);
    let output_path = videos_dir.join(&filename);

    // 5. Build FFmpeg command arguments with defensive path validation
    let global_audio_path_buf = if project.audio_mode == AudioMode::NativeSceneAudio {
        None
    } else if let Some(ref p_str) = project.global_audio_path {
        let trimmed = p_str.trim();
        if trimmed.is_empty() {
            None
        } else {
            let p = PathBuf::from(trimmed);
            if !p.exists() || !p.is_file() {
                return Err(format!(
                    "Выбранный аудиофайл фоновой музыки не найден на диске: {}. Проверьте путь в настройках проекта или переключите режим звука на «Родной звук сцен».",
                    p.display()
                ));
            } else if p.metadata().map(|m| m.len() == 0).unwrap_or(true) {
                return Err(format!(
                    "Выбранный аудиофайл фоновой музыки повреждён или пуст (0 байт): {}. Выберите корректный аудиофайл.",
                    p.display()
                ));
            } else {
                Some(p)
            }
        }
    } else {
        None
    };

    let (music_start_sec, music_end_sec) = resolve_assembly_music_range(&project);

    let args = if let Some(ref tl) = project.timeline {
        if !tl.clips.is_empty() {
            let mut tl_specs: Vec<ResolvedTimelineClipSpec> = Vec::new();
            for clip in &tl.clips {
                let scene_take_opt = project
                    .scenes
                    .iter()
                    .find_map(|s| s.takes.iter().find(|t| t.id == clip.take_id).map(|t| (s, t)));
                if let Some((scene, take)) = scene_take_opt {
                    let tp = PathBuf::from(&take.video_path);
                    if tp.exists() && tp.is_file() {
                        let fallback_dur = take.actual_duration_sec.unwrap_or(take.duration_sec as f64);
                        let (actual_dur, has_audio) = probe_clip_media_info(base, &tp, fallback_dur);
                        let target_duration_sec = if project.project_mode == ProjectMode::MusicClip
                            && clip.trim_in_sec <= 0.01
                        {
                            resolve_scene_target_duration(scene)
                        } else {
                            None
                        };
                        tl_specs.push(ResolvedTimelineClipSpec {
                            path: tp,
                            actual_duration_sec: actual_dur,
                            has_audio,
                            trim_in_sec: clip.trim_in_sec,
                            trim_out_sec: clip.trim_out_sec,
                            muted: clip.muted,
                            transition_after: clip.transition_after,
                            transition_after_sec: clip.transition_after_sec,
                            target_duration_sec,
                        });
                    }
                }
            }
            if !tl_specs.is_empty() {
                let mut audio_cfg = tl.audio.clone();
                if audio_cfg.music_offset_sec <= 0.01 && music_start_sec > 0.01 {
                    audio_cfg.music_offset_sec = music_start_sec;
                }
                if audio_cfg.music_trim_end_sec.is_none() {
                    audio_cfg.music_trim_end_sec = music_end_sec;
                }
                build_director_timeline_assembly_args(
                    &tl_specs,
                    &project.aspect_ratio,
                    project.audio_mode,
                    global_audio_path_buf.as_deref(),
                    &audio_cfg,
                    &output_path,
                )
            } else {
                build_director_assembly_args_with_range(
                    &clip_specs,
                    &project.aspect_ratio,
                    project.project_mode,
                    project.audio_mode,
                    global_audio_path_buf.as_deref(),
                    project.transition_sec,
                    music_start_sec,
                    music_end_sec,
                    &output_path,
                )
            }
        } else {
            build_director_assembly_args_with_range(
                &clip_specs,
                &project.aspect_ratio,
                project.project_mode,
                project.audio_mode,
                global_audio_path_buf.as_deref(),
                project.transition_sec,
                music_start_sec,
                music_end_sec,
                &output_path,
            )
        }
    } else {
        build_director_assembly_args_with_range(
            &clip_specs,
            &project.aspect_ratio,
            project.project_mode,
            project.audio_mode,
            global_audio_path_buf.as_deref(),
            project.transition_sec,
            music_start_sec,
            music_end_sec,
            &output_path,
        )
    };

    // 6. Execute FFmpeg with CREATE_NO_WINDOW
    let mut cmd = std::process::Command::new(&ffmpeg_bin);
    cmd.args(&args);

    #[cfg(target_os = "windows")]
    {
        use std::os::windows::process::CommandExt;
        const CREATE_NO_WINDOW: u32 = 0x08000000;
        cmd.creation_flags(CREATE_NO_WINDOW);
    }

    let output = cmd.output().map_err(|e| {
        format!(
            "Не удалось запустить FFmpeg ({}): {e}. Убедитесь, что модуль Режиссёра установлен.",
            ffmpeg_bin.display()
        )
    })?;

    if !output.status.success() {
        let stderr = String::from_utf8_lossy(&output.stderr);
        return Err(format!("Ошибка FFmpeg при сборке фильма: {stderr}"));
    }

    if !output_path.exists() {
        return Err("Файл собранного фильма не был создан на диске".to_string());
    }

    let out_str = output_path.to_string_lossy().to_string();

    // 7. Auto-register in Asset Library (gallery.rs)
    let params = serde_json::json!({
        "project_id": project.id,
        "project_title": project.title,
        "project_mode": format!("{:?}", project.project_mode),
        "scenes_count": clip_specs.len(),
        "aspect_ratio": project.aspect_ratio,
        "audio_mode": format!("{:?}", project.audio_mode),
    });

    if let Err(e) = gallery::register_generated_video(
        base,
        &out_str,
        &format!("Режиссёрский фильм: {}", project.title),
        &format!("Director cut: {}", project.title),
        Some(42),
        Some(total_duration),
        first_thumb,
        Some(params),
    ) {
        eprintln!("[Director] WARN: failed to register assembled video in gallery: {e}");
    }

    // 8. Update project state (initialize timeline if empty so assembled projects never save timeline: null)
    if project.timeline.as_ref().map_or(true, |tl| tl.clips.is_empty()) {
        project.timeline = Some(build_default_timeline_from_project(&project));
    }
    project.assembled_video_path = Some(out_str.clone());
    save_director_project(workspace_path, project)?;

    Ok(out_str)
}

/// Builds a default `DirectorTimeline` from the project's sorted scenes and existing active takes,
/// initializing audio range config from `resolve_assembly_music_range`.
pub fn build_default_timeline_from_project(project: &DirectorProject) -> DirectorTimeline {
    let mut sorted_scenes = project.scenes.clone();
    sorted_scenes.sort_by_key(|s| s.order);

    let mut clips: Vec<TimelineClip> = Vec::new();
    for scene in &sorted_scenes {
        let chosen_take = if let Some(ref active_id) = scene.active_take_id {
            scene.takes.iter().find(|t| &t.id == active_id)
        } else {
            scene.takes.last()
        };
        if let Some(take) = chosen_take {
            let p = Path::new(&take.video_path);
            if p.exists() {
                let transition_after = if project.project_mode == ProjectMode::MusicClip
                    || matches!(
                        scene.continuity_mode,
                        ContinuityMode::Context
                            | ContinuityMode::ContextDrift
                            | ContinuityMode::Extend
                    ) {
                    TransitionKind::Cut
                } else {
                    TransitionKind::Crossfade
                };
                clips.push(TimelineClip {
                    id: format!("clip_{}_{}", scene.id, take.id),
                    scene_id: scene.id.clone(),
                    take_id: take.id.clone(),
                    title: scene.title.clone(),
                    trim_in_sec: 0.0,
                    trim_out_sec: None,
                    muted: false,
                    transition_after,
                    transition_after_sec: project.transition_sec,
                });
            }
        }
    }

    let (music_start_sec, music_end_sec) = resolve_assembly_music_range(project);
    let audio = TimelineAudioConfig {
        music_offset_sec: music_start_sec,
        music_trim_end_sec: music_end_sec,
        ..TimelineAudioConfig::default()
    };

    DirectorTimeline { clips, audio }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn fastrand_u32() -> u32 {
        std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .unwrap_or_default()
            .subsec_nanos()
    }

    #[test]
    fn test_director_project_serialization_roundtrip() {
        let project = DirectorProject {
            id: "proj_test_123".to_string(),
            title: "Киберпанк Клип 2026".to_string(),
            aspect_ratio: "16:9".to_string(),
            global_audio_path: Some("C:/music/track.mp3".to_string()),
            audio_track_kind: None,
            audio_mode: AudioMode::MixBoth,
            use_latent_upscale: true,
            global_loras: vec![LoraSlot {
                name: "CyberpunkCity.safetensors".to_string(),
                weight: 0.85,
                on: true,
            }],
            scenes: vec![
                DirectorScene {
                    id: "scene_1".to_string(),
                    order: 1,
                    title: "Establishing Shot".to_string(),
                    duration_sec: 8,
                    mode: SceneMode::T2v,
                    continuity_mode: ContinuityMode::Shot,
                    prompt_raw: "Город будущего в неоновых огнях".to_string(),
                    prompt_en: "futuristic city in neon lights".to_string(),
                    prompt_ru: Some("Город будущего в неоновых огнях".to_string()),
                    reference_assets: vec!["asset_char_1".to_string()],
                    loras: vec![],
                    seed: Some(1337),
                    takes: vec![DirectorTake {
                        id: "take_1_1".to_string(),
                        scene_id: "scene_1".to_string(),
                        video_path: "C:/workspace/projects/proj_test_123/takes/scene_1_take_1.mp4".to_string(),
                        seed: 1337,
                        duration_sec: 8,
                        created_at: "2026-11-24T06:00:00Z".to_string(),
                        thumbnail_path: None,
                        is_draft: false,
                        actual_duration_sec: None,
                    }],
                    active_take_id: Some("take_1_1".to_string()),
                    scene_group: None,
                    scene_group_title: None,
                    shot_type: ShotType::Story,
                    target_duration_sec: None,
                    audio_start_sec: None,
                    audio_end_sec: None,
                    audio_clip_path: None,
                    lyrics_line: None,
                    character_ids: vec![],
                    location_id: None,
                    prop_ids: vec![],
                    shot_mood: None,
                    shot_size: None,
                    camera_move: None,
                    speaker_id: None,
                    keyframe_path: None,
                },
                DirectorScene {
                    id: "scene_2".to_string(),
                    order: 2,
                    title: "Action Chase".to_string(),
                    duration_sec: 5,
                    mode: SceneMode::T2v,
                    continuity_mode: ContinuityMode::ContextDrift,
                    prompt_raw: "Погоня на мотоцикле".to_string(),
                    prompt_en: "motorcycle chase scene".to_string(),
                    prompt_ru: Some("Погоня на мотоцикле".to_string()),
                    reference_assets: vec![],
                    loras: vec![],
                    seed: Some(42),
                    takes: vec![],
                    active_take_id: None,
                    scene_group: None,
                    scene_group_title: None,
                    shot_type: ShotType::Story,
                    target_duration_sec: None,
                    audio_start_sec: None,
                    audio_end_sec: None,
                    audio_clip_path: None,
                    lyrics_line: None,
                    character_ids: vec![],
                    location_id: None,
                    prop_ids: vec![],
                    shot_mood: None,
                    shot_size: None,
                    camera_move: None,
                    speaker_id: None,
                    keyframe_path: None,
                },
            ],
            created_at: "2026-11-24T06:00:00Z".to_string(),
            updated_at: "2026-11-24T06:10:00Z".to_string(),
            assembled_video_path: None,
            project_mode: ProjectMode::MiniFilm,
            draft_mode: false,
            story_idea: String::new(),
            script_ru: String::new(),
            bible_assets: vec![],
            music_analysis: None,
            transition_sec: 0.4,
            visual_style: String::new(),
            director_tone: String::new(),
            lookbook_lighting: String::new(),
            lookbook_palette: String::new(),
            lookbook_camera: String::new(),
            resolution_tier: None,
            video_base_model: None,
            steps: None,
            upscale_mode: None,
            codec_opsd_mode: None,
            use_int8_vae: None,
            seed_locked: false,
            base_seed: None,
            timeline: None,
            clip_start_sec: None,
            clip_end_sec: None,
            bible_image_engine: None,
            keyframe_first_mode: false,
        };

        let json = serde_json::to_string_pretty(&project).unwrap();
        let deserialized: DirectorProject = serde_json::from_str(&json).unwrap();
        assert_eq!(project, deserialized);
        assert_eq!(deserialized.scenes.len(), 2);
        assert_eq!(deserialized.scenes[1].continuity_mode, ContinuityMode::ContextDrift);
        assert_eq!(deserialized.audio_mode, AudioMode::MixBoth);
    }

    #[test]
    fn test_director_project_legacy_json_without_lookbook_and_shot_meta() {
        let legacy_json = r#"{
            "id": "legacy_1",
            "title": "Старый проект",
            "aspect_ratio": "16:9",
            "created_at": "2026-01-01T00:00:00Z",
            "updated_at": "2026-01-01T00:00:00Z",
            "scenes": [
                {
                    "id": "s1",
                    "order": 1,
                    "title": "Шот 1",
                    "duration_sec": 5
                }
            ]
        }"#;
        let parsed: DirectorProject =
            serde_json::from_str(legacy_json).expect("legacy project.json must deserialize");
        assert_eq!(parsed.lookbook_lighting, "");
        assert_eq!(parsed.lookbook_palette, "");
        assert_eq!(parsed.lookbook_camera, "");
        assert_eq!(parsed.bible_image_engine, None);
        assert_eq!(parsed.scenes[0].shot_size, None);
        assert_eq!(parsed.scenes[0].camera_move, None);
    }

    #[test]
    fn test_director_project_crud_lifecycle() {
        let temp_dir = std::env::temp_dir().join(format!("xaxix_director_crud_{}", fastrand_u32()));
        let ws_str = temp_dir.to_str().unwrap();

        // 1. Create project
        let project = create_director_project(ws_str, "Мой Первый Фильм", Some("9:16")).unwrap();
        assert_eq!(project.title, "Мой Первый Фильм");
        assert_eq!(project.aspect_ratio, "9:16");
        assert_eq!(project.scenes.len(), 1);

        let p_id = project.id.clone();
        assert!(project_dir(Path::new(ws_str), &p_id).exists());
        assert!(project_json_path(Path::new(ws_str), &p_id).exists());

        // 2. Read project
        let loaded = get_director_project(ws_str, &p_id).unwrap();
        assert_eq!(loaded.id, p_id);
        assert_eq!(loaded.title, "Мой Первый Фильм");

        // 3. Update project
        let mut updated = loaded;
        updated.title = "Мой Первый Фильм (Режиссёрская версия)".to_string();
        updated.scenes.push(DirectorScene {
            id: "scene_custom".to_string(),
            order: 2,
            title: "Кульминация".to_string(),
            duration_sec: 10,
            mode: SceneMode::T2v,
            continuity_mode: ContinuityMode::Context,
            prompt_raw: "Взрыв на горизонте".to_string(),
            prompt_en: "explosion on the horizon".to_string(),
            prompt_ru: None,
            reference_assets: vec![],
            loras: vec![],
            seed: None,
            takes: vec![],
            active_take_id: None,
            scene_group: None,
            scene_group_title: None,
            shot_type: ShotType::Story,
            target_duration_sec: None,
            audio_start_sec: None,
            audio_end_sec: None,
            audio_clip_path: None,
            lyrics_line: None,
            character_ids: vec![],
            location_id: None,
            prop_ids: vec![],
            shot_mood: None,
            shot_size: None,
            camera_move: None,
            speaker_id: None,
            keyframe_path: None,
        });

        save_director_project(ws_str, updated).unwrap();

        let reloaded = get_director_project(ws_str, &p_id).unwrap();
        assert_eq!(reloaded.title, "Мой Первый Фильм (Режиссёрская версия)");
        assert_eq!(reloaded.scenes.len(), 2);

        // 4. List projects
        let list = list_director_projects(ws_str).unwrap();
        assert_eq!(list.len(), 1);
        assert_eq!(list[0].id, p_id);

        // 5. Delete project
        delete_director_project(ws_str, &p_id).unwrap();
        assert!(!project_dir(Path::new(ws_str), &p_id).exists());

        let list_after = list_director_projects(ws_str).unwrap();
        assert_eq!(list_after.len(), 0);

        let _ = fs::remove_dir_all(&temp_dir);
    }

    #[test]
    fn test_build_ffmpeg_concat_args_native_scene_audio() {
        let takes = vec![
            PathBuf::from("take1.mp4"),
            PathBuf::from("take2.mp4"),
        ];
        let out = PathBuf::from("output.mp4");

        let args = build_ffmpeg_concat_args(
            &takes,
            "16:9",
            AudioMode::NativeSceneAudio,
            None,
            &out,
        );

        let joined = args.join(" ");
        assert!(joined.contains("-filter_complex"));
        assert!(joined.contains("[0:v]fps=24,scale=1280:720:force_original_aspect_ratio=decrease,pad=1280:720:(ow-iw)/2:(oh-ih)/2,setsar=1[v0];"));
        assert!(joined.contains("[0:a]aformat=sample_rates=48000:channel_layouts=stereo[a0];"));
        assert!(joined.contains("[v0][a0][v1][a1]concat=n=2:v=1:a=1[vconcat][aconcat]"));
        assert!(joined.contains("alimiter=limit=0.89:level=disabled:attack=2:release=40[alimited]"));
        assert!(joined.contains("-map [vconcat] -map [alimited]"));
        assert!(joined.contains("-c:v libx264"));
        assert!(joined.contains("-c:a aac"));
        assert!(!joined.contains("-shortest"));
    }

    #[test]
    fn test_build_ffmpeg_concat_args_global_music_only() {
        let takes = vec![
            PathBuf::from("take1.mp4"),
            PathBuf::from("take2.mp4"),
            PathBuf::from("take3.mp4"),
        ];
        let music = PathBuf::from("bg_track.mp3");
        let out = PathBuf::from("final_clip.mp4");

        let args = build_ffmpeg_concat_args(
            &takes,
            "9:16",
            AudioMode::GlobalMusicOnly,
            Some(&music),
            &out,
        );

        let joined = args.join(" ");
        assert!(joined.contains("-i bg_track.mp3"));
        assert!(joined.contains("scale=720:1280"));
        assert!(joined.contains("concat=n=3:v=1:a=0[vconcat]"));
        assert!(!joined.contains("[aconcat]"));
        assert!(joined.contains("[3:a]aformat=sample_rates=48000:channel_layouts=stereo,alimiter=limit=0.89:level=disabled:attack=2:release=40[bgmusic]"));
        assert!(joined.contains("-map [vconcat] -map [bgmusic]"));
        assert!(joined.contains("-shortest"));
    }

    #[test]
    fn test_build_ffmpeg_concat_args_global_music_fallback_without_audio() {
        let takes = vec![
            PathBuf::from("take1.mp4"),
            PathBuf::from("take2.mp4"),
        ];
        let out = PathBuf::from("output.mp4");

        // GlobalMusicOnly with None music track falls back cleanly to native audio
        let args = build_ffmpeg_concat_args(
            &takes,
            "16:9",
            AudioMode::GlobalMusicOnly,
            None,
            &out,
        );

        let joined = args.join(" ");
        assert!(joined.contains("concat=n=2:v=1:a=1[vconcat][aconcat]"));
        assert!(joined.contains("alimiter=limit=0.89:level=disabled:attack=2:release=40[alimited]"));
        assert!(joined.contains("-map [vconcat] -map [alimited]"));
    }

    #[test]
    fn test_assemble_director_video_rejects_missing_audio() {
        let temp_dir = std::env::temp_dir().join(format!("xaxix_audio_test_{}", fastrand_u32()));
        let ws_str = temp_dir.to_str().unwrap();

        let mut p = create_director_project(ws_str, "Test Project", Some("16:9")).unwrap();
        p.global_audio_path = Some(temp_dir.join("nonexistent_song.mp3").to_string_lossy().to_string());
        p.audio_mode = AudioMode::GlobalMusicOnly;

        // Add a mock take so it passes the take check
        let take = DirectorTake {
            id: "t1".to_string(),
            scene_id: p.scenes[0].id.clone(),
            video_path: temp_dir.join("t1.mp4").to_string_lossy().to_string(),
            seed: 42,
            duration_sec: 5,
            created_at: chrono_now_string(),
            thumbnail_path: None,
            is_draft: false,
            actual_duration_sec: None,
        };
        fs::write(temp_dir.join("t1.mp4"), b"MOCK").unwrap();
        p.scenes[0].takes.push(take);
        p.scenes[0].active_take_id = Some("t1".to_string());
        save_director_project(ws_str, p.clone()).unwrap();

        let res = assemble_director_video(ws_str, &p.id);
        assert!(res.is_err());
        let err = res.err().unwrap();
        assert!(err.contains("Выбранный аудиофайл фоновой музыки не найден на диске"));

        let _ = fs::remove_dir_all(&temp_dir);
    }

    #[test]
    fn test_build_ffmpeg_concat_args_mix_both() {
        let takes = vec![
            PathBuf::from("takeA.mp4"),
            PathBuf::from("takeB.mp4"),
        ];
        let music = PathBuf::from("soundtrack.wav");
        let out = PathBuf::from("mixed_cut.mp4");

        let args = build_ffmpeg_concat_args(
            &takes,
            "1:1",
            AudioMode::MixBoth,
            Some(&music),
            &out,
        );

        let joined = args.join(" ");
        assert!(joined.contains("-i soundtrack.wav"));
        assert!(joined.contains("scale=768:768"));
        assert!(joined.contains("sidechaincompress=threshold=0.04:ratio=6:attack=40:release=350[bgducked]"));
        assert!(joined.contains("amix=inputs=2:duration=first:dropout_transition=2:normalize=0,alimiter=limit=0.84:level=disabled:attack=2:release=40[mixedaudio]"));
        assert!(joined.contains("-map [vconcat] -map [mixedaudio]"));
        assert!(joined.contains("-shortest"));
    }

    #[test]
    fn test_legacy_project_json_backward_compat() {
        let legacy_json = r#"{
            "id": "legacy_1",
            "title": "Старый проект",
            "aspect_ratio": "16:9",
            "audio_mode": "native_scene_audio",
            "scenes": [{
                "id": "s1",
                "order": 1,
                "title": "Сцена 1",
                "duration_sec": 5,
                "takes": [{
                    "id": "t1",
                    "scene_id": "s1",
                    "video_path": "take1.mp4",
                    "seed": 123,
                    "duration_sec": 5,
                    "created_at": "2026-11-01T00:00:00Z"
                }]
            }],
            "created_at": "2026-11-01T00:00:00Z",
            "updated_at": "2026-11-01T00:00:00Z"
        }"#;
        let parsed: DirectorProject = serde_json::from_str(legacy_json).unwrap();
        assert_eq!(parsed.project_mode, ProjectMode::MiniFilm);
        assert!(!parsed.draft_mode);
        assert!(parsed.bible_assets.is_empty());
        assert!((parsed.transition_sec - 0.4).abs() < 1e-4);
        assert_eq!(parsed.scenes[0].shot_type, ShotType::Story);
        assert!(!parsed.scenes[0].takes[0].is_draft);
        assert!(parsed.scenes[0].takes[0].actual_duration_sec.is_none());
    }

    #[test]
    fn test_director_v2_bible_and_music_clip_roundtrip() {
        let temp_dir = std::env::temp_dir().join(format!("xaxix_director_v2_{}", fastrand_u32()));
        let ws_str = temp_dir.to_str().unwrap();
        let mut proj = create_director_project_v2(ws_str, "Новый Клип", Some("9:16"), ProjectMode::MusicClip).unwrap();
        assert_eq!(proj.project_mode, ProjectMode::MusicClip);
        assert_eq!(proj.audio_mode, AudioMode::GlobalMusicOnly);
        assert_eq!(proj.transition_sec, 0.0);

        proj.bible_assets.push(DirectorBibleAsset {
            id: "char_1".to_string(),
            kind: BibleAssetKind::Character,
            name: "Катя".to_string(),
            handle: "@Katya".to_string(),
            description_ru: "Вокалистка".to_string(),
            description_en: "Young female singer".to_string(),
            image_paths: vec!["katya_front.png".to_string()],
            character_card_id: Some("card_1".to_string()),
            acting_notes_ru: String::new(),
            voice_prompt_en: String::new(),
        });
        proj.scenes[0].shot_type = ShotType::Lipsync;
        proj.scenes[0].target_duration_sec = Some(4.25);
        proj.scenes[0].audio_start_sec = Some(12.0);
        proj.scenes[0].audio_end_sec = Some(16.25);
        proj.scenes[0].lyrics_line = Some("Ночной город не спит".to_string());
        proj.scenes[0].character_ids = vec!["char_1".to_string()];

        let saved = save_director_project(ws_str, proj).unwrap();
        let loaded = get_director_project(ws_str, &saved.id).unwrap();
        assert_eq!(loaded, saved);
        let _ = fs::remove_dir_all(&temp_dir);
    }

    #[test]
    fn test_build_director_assembly_args_minifilm_xfade_and_loudnorm() {
        let clips = vec![
            AssemblyClipSpec {
                path: PathBuf::from("s1.mp4"),
                target_duration_sec: None,
                actual_duration_sec: 5.17,
                continuity_mode: ContinuityMode::Shot,
                has_audio: true,
            },
            AssemblyClipSpec {
                path: PathBuf::from("s1_cont.mp4"),
                target_duration_sec: None,
                actual_duration_sec: 5.17,
                continuity_mode: ContinuityMode::Context,
                has_audio: true,
            },
            AssemblyClipSpec {
                path: PathBuf::from("s2.mp4"),
                target_duration_sec: None,
                actual_duration_sec: 8.0,
                continuity_mode: ContinuityMode::Shot,
                has_audio: true,
            },
        ];
        let args = build_director_assembly_args(
            &clips,
            "16:9",
            ProjectMode::MiniFilm,
            AudioMode::NativeSceneAudio,
            None,
            0.4,
            Path::new("film.mp4"),
        );
        let joined = args.join(" ");
        assert!(joined.contains("fps=24"));
        assert!(joined.contains("concat=n=2:v=1:a=1[gv0][ga0]"));
        assert!(joined.contains("xfade=transition=fade:duration=0.40:offset=9.940"));
        assert!(joined.contains("acrossfade=d=0.40:c1=tri:c2=tri"));
        assert!(joined.contains("loudnorm=I=-16:TP=-1.5:LRA=11"));
    }

    #[test]
    fn test_build_director_assembly_args_music_clip_trim_and_mute() {
        let clips = vec![
            AssemblyClipSpec {
                path: PathBuf::from("c1.mp4"),
                target_duration_sec: Some(4.5),
                actual_duration_sec: 5.17,
                continuity_mode: ContinuityMode::Shot,
                has_audio: true,
            },
            AssemblyClipSpec {
                path: PathBuf::from("c2.mp4"),
                target_duration_sec: Some(7.2),
                actual_duration_sec: 8.0,
                continuity_mode: ContinuityMode::Shot,
                has_audio: true,
            },
        ];
        let args = build_director_assembly_args(
            &clips,
            "16:9",
            ProjectMode::MusicClip,
            AudioMode::GlobalMusicOnly,
            Some(Path::new("song.mp3")),
            0.0,
            Path::new("clip.mp4"),
        );
        let joined = args.join(" ");
        assert!(joined.contains("trim=duration=4.500,setpts=PTS-STARTPTS[v0]"));
        assert!(joined.contains("trim=duration=7.200,setpts=PTS-STARTPTS[v1]"));
        assert!(joined.contains("concat=n=2:v=1:a=0[vconcat]"));
        assert!(joined.contains("[2:a]aformat=sample_rates=48000:channel_layouts=stereo"));
        assert!(joined.contains("-shortest"));
    }

    #[test]
    fn test_build_director_assembly_args_silent_take_fallback() {
        let clips = vec![
            AssemblyClipSpec {
                path: PathBuf::from("silent.mp4"),
                target_duration_sec: None,
                actual_duration_sec: 5.17,
                continuity_mode: ContinuityMode::Shot,
                has_audio: false,
            },
            AssemblyClipSpec {
                path: PathBuf::from("voiced.mp4"),
                target_duration_sec: None,
                actual_duration_sec: 5.17,
                continuity_mode: ContinuityMode::Context,
                has_audio: true,
            },
        ];
        let args = build_director_assembly_args(
            &clips,
            "16:9",
            ProjectMode::MiniFilm,
            AudioMode::NativeSceneAudio,
            None,
            0.4,
            Path::new("film_silent.mp4"),
        );
        let joined = args.join(" ");
        assert!(joined.contains("anullsrc=r=48000:cl=stereo,atrim=duration=5.170,asetpts=PTS-STARTPTS[a0]"));
        assert!(joined.contains("[1:a]aformat=sample_rates=48000:channel_layouts=stereo,asetpts=PTS-STARTPTS[a1]"));
        assert!(joined.contains("loudnorm=I=-16:TP=-1.5:LRA=11"));
    }

    #[test]
    fn test_slice_audio_clip_ffmpeg_args_clamping() {
        let short_args = build_slice_audio_clip_args(
            Path::new("song.mp3"),
            Path::new("out_short.wav"),
            10.0,
            10.2,
        );
        let short_t_idx = short_args.iter().position(|a| a == "-t").unwrap();
        assert_eq!(short_args[short_t_idx + 1], "1.000");

        let long_args = build_slice_audio_clip_args(
            Path::new("song.mp3"),
            Path::new("out_long.wav"),
            -5.0,
            25.0,
        );
        let long_ss_idx = long_args.iter().position(|a| a == "-ss").unwrap();
        let long_t_idx = long_args.iter().position(|a| a == "-t").unwrap();
        assert_eq!(long_args[long_ss_idx + 1], "0.000");
        assert_eq!(long_t_idx + 1 > 0 && long_args[long_t_idx + 1] == "15.080", true);
    }

    #[test]
    fn test_music_clip_respects_native_scene_audio() {
        let clips = vec![AssemblyClipSpec {
            path: PathBuf::from("clip1.mp4"),
            target_duration_sec: None,
            actual_duration_sec: 5.17,
            continuity_mode: ContinuityMode::Shot,
            has_audio: true,
        }];
        let args = build_director_assembly_args(
            &clips,
            "16:9",
            ProjectMode::MusicClip,
            AudioMode::NativeSceneAudio,
            Some(Path::new("song.mp3")),
            0.0,
            Path::new("out_native.mp4"),
        );
        let joined = args.join(" ");
        assert!(joined.contains("loudnorm=I=-16:TP=-1.5:LRA=11"));
        assert!(!joined.contains("-shortest"));
    }

    #[test]
    fn test_build_director_timeline_assembly_args_full_nle() {
        let clips = vec![
            ResolvedTimelineClipSpec {
                path: PathBuf::from("c1.mp4"),
                actual_duration_sec: 8.0,
                has_audio: true,
                trim_in_sec: 0.5,
                trim_out_sec: Some(6.0),
                muted: false,
                transition_after: TransitionKind::FadeToBlack,
                transition_after_sec: 0.5,
                target_duration_sec: None,
            },
            ResolvedTimelineClipSpec {
                path: PathBuf::from("c2.mp4"),
                actual_duration_sec: 5.17,
                has_audio: true,
                trim_in_sec: 0.0,
                trim_out_sec: None,
                muted: true,
                transition_after: TransitionKind::Cut,
                transition_after_sec: 0.0,
                target_duration_sec: None,
            },
        ];
        let audio_cfg = TimelineAudioConfig {
            scene_volume: 0.9,
            music_volume: 0.5,
            music_offset_sec: 12.0,
            music_trim_end_sec: None,
            music_fade_in_sec: 1.0,
            music_fade_out_sec: 1.5,
            auto_ducking: true,
            auto_loudnorm: true,
        };
        let args = build_director_timeline_assembly_args(
            &clips,
            "16:9",
            AudioMode::MixBoth,
            Some(Path::new("track.mp3")),
            &audio_cfg,
            Path::new("nle_out.mp4"),
        );
        let joined = args.join(" ");
        assert!(joined.contains("trim=start=0.500:end=6.000"));
        assert!(joined.contains("anullsrc=r=48000:cl=stereo"));
        assert!(joined.contains("xfade=transition=fadeblack:duration=0.500"));
        assert!(joined.contains("atrim=start=12.000"));
        assert!(joined.contains("afade=t=in:st=0:d=1.000"));
        assert!(joined.contains("afade=t=out:"));
        assert!(joined.contains("sidechaincompress"));
        assert!(joined.contains("bt709"));
    }

    #[test]
    fn test_build_director_assembly_args_music_start_offset_and_apad_slice() {
        let slice_args = build_slice_audio_clip_args(
            Path::new("song.mp3"),
            Path::new("shot.wav"),
            46.2,
            51.37,
        );
        let slice_joined = slice_args.join(" ");
        assert!(slice_joined.contains("-ss 46.200"));
        assert!(slice_joined.contains("apad=whole_dur=5.170"));
        assert!(slice_joined.contains("-t 5.170"));

        let clips = vec![AssemblyClipSpec {
            path: PathBuf::from("c1.mp4"),
            target_duration_sec: Some(5.17),
            actual_duration_sec: 5.17,
            continuity_mode: ContinuityMode::Shot,
            has_audio: true,
        }];
        let args = build_director_assembly_args_with_offset(
            &clips,
            "16:9",
            ProjectMode::MusicClip,
            AudioMode::GlobalMusicOnly,
            Some(Path::new("song.mp3")),
            0.0,
            46.2,
            Path::new("out.mp4"),
        );
        let joined = args.join(" ");
        assert!(joined.contains("atrim=start=46.200,asetpts=PTS-STARTPTS"));
    }

    #[test]
    fn test_save_director_project_atomic_write_and_overwrite() {
        let ws = std::env::temp_dir().join(format!("xaxix_dir_atomic_{}", fastrand_u32()));
        let ws_str = ws.to_string_lossy().to_string();
        let created = create_director_project_v2(
            &ws_str,
            "Atomic v1",
            Some("16:9"),
            ProjectMode::MiniFilm,
        )
        .unwrap();
        let json_path = project_json_path(&ws, &created.id);
        let tmp_path = json_path.with_extension("json.tmp");
        assert!(json_path.exists());
        assert!(!tmp_path.exists());

        let mut updated = created.clone();
        updated.title = "Atomic v2".to_string();
        save_director_project(&ws_str, updated).unwrap();
        assert!(json_path.exists());
        assert!(!tmp_path.exists());

        let loaded = get_director_project(&ws_str, &created.id).unwrap();
        assert_eq!(loaded.title, "Atomic v2");

        let _ = fs::remove_dir_all(&ws);
    }

    #[test]
    fn test_resolve_scene_target_duration_prefers_audio_window() {
        let mut scene = DirectorScene {
            id: "s1".into(),
            order: 1,
            title: "Test".into(),
            duration_sec: 5,
            mode: SceneMode::Ref2va,
            continuity_mode: ContinuityMode::Shot,
            prompt_raw: String::new(),
            prompt_en: String::new(),
            prompt_ru: None,
            reference_assets: vec![],
            loras: vec![],
            seed: None,
            takes: vec![],
            active_take_id: None,
            scene_group: None,
            scene_group_title: None,
            shot_type: ShotType::Lipsync,
            target_duration_sec: Some(5.0),
            audio_start_sec: Some(12.25),
            audio_end_sec: Some(17.90),
            audio_clip_path: None,
            lyrics_line: None,
            character_ids: vec![],
            location_id: None,
            prop_ids: vec![],
            shot_mood: None,
            shot_size: None,
            camera_move: None,
            speaker_id: None,
            keyframe_path: None,
        };
        assert_eq!(resolve_scene_target_duration(&scene), Some(5.65));

        scene.audio_start_sec = None;
        scene.audio_end_sec = None;
        assert_eq!(resolve_scene_target_duration(&scene), Some(5.0));
    }

    #[test]
    fn test_build_director_assembly_args_music_clip_exact_duration_no_drift() {
        let clips = vec![
            AssemblyClipSpec {
                path: PathBuf::from("long.mp4"),
                target_duration_sec: Some(5.0),
                actual_duration_sec: 5.5,
                continuity_mode: ContinuityMode::Shot,
                has_audio: true,
            },
            AssemblyClipSpec {
                path: PathBuf::from("slightly_short.mp4"),
                target_duration_sec: Some(8.0),
                actual_duration_sec: 7.75,
                continuity_mode: ContinuityMode::Shot,
                has_audio: true,
            },
            AssemblyClipSpec {
                path: PathBuf::from("much_short.mp4"),
                target_duration_sec: Some(10.0),
                actual_duration_sec: 8.5,
                continuity_mode: ContinuityMode::Shot,
                has_audio: true,
            },
        ];
        let args = build_director_assembly_args_with_range(
            &clips,
            "16:9",
            ProjectMode::MusicClip,
            AudioMode::GlobalMusicOnly,
            Some(Path::new("song.mp3")),
            0.0,
            10.0,
            Some(33.0),
            Path::new("out_sync.mp4"),
        );
        let joined = args.join(" ");
        assert!(joined.contains("trim=duration=5.000,setpts=PTS-STARTPTS[v0]"));
        assert!(joined.contains("setpts=") && joined.contains("tpad=stop_mode=clone:stop_duration=0.100,trim=duration=8.000,setpts=PTS-STARTPTS[v1]"));
        assert!(joined.contains("tpad=stop_mode=clone:stop_duration=1.600,trim=duration=10.000,setpts=PTS-STARTPTS[v2]"));
        assert!(!joined.contains("xfade"));
        assert!(joined.contains("atrim=start=10.000:end=33.000,asetpts=PTS-STARTPTS"));
    }

    #[test]
    fn test_resolve_assembly_music_range_preserves_zero_start_and_intro() {
        let make_scene = |id: &str, order: u32, start: f64, end: f64| DirectorScene {
            id: id.into(),
            order,
            title: id.into(),
            duration_sec: (end - start).ceil() as u32,
            mode: SceneMode::Ref2va,
            continuity_mode: ContinuityMode::Shot,
            prompt_raw: String::new(),
            prompt_en: String::new(),
            prompt_ru: None,
            reference_assets: vec![],
            loras: vec![],
            seed: None,
            takes: vec![DirectorTake {
                id: format!("t_{id}"),
                scene_id: id.into(),
                video_path: format!("{id}.mp4"),
                seed: 1,
                duration_sec: (end - start).ceil() as u32,
                created_at: String::new(),
                thumbnail_path: None,
                is_draft: false,
                actual_duration_sec: Some(end - start),
            }],
            active_take_id: Some(format!("t_{id}")),
            scene_group: None,
            scene_group_title: None,
            shot_type: ShotType::Story,
            target_duration_sec: Some(end - start),
            audio_start_sec: Some(start),
            audio_end_sec: Some(end),
            audio_clip_path: None,
            lyrics_line: None,
            character_ids: vec![],
            location_id: None,
            prop_ids: vec![],
            shot_mood: None,
            shot_size: None,
            camera_move: None,
            speaker_id: None,
            keyframe_path: None,
        };

        let mut project = DirectorProject {
            id: "p_zero".into(),
            title: "Zero Start".into(),
            aspect_ratio: "16:9".into(),
            global_audio_path: Some("song.mp3".into()),
            audio_track_kind: None,
            audio_mode: AudioMode::GlobalMusicOnly,
            use_latent_upscale: false,
            global_loras: vec![],
            scenes: vec![
                make_scene("s1", 1, 0.0, 10.0),
                make_scene("s2", 2, 10.0, 18.0),
            ],
            created_at: String::new(),
            updated_at: String::new(),
            assembled_video_path: None,
            project_mode: ProjectMode::MusicClip,
            draft_mode: false,
            story_idea: String::new(),
            script_ru: String::new(),
            bible_assets: vec![],
            music_analysis: None,
            transition_sec: 0.0,
            visual_style: String::new(),
            director_tone: String::new(),
            lookbook_lighting: String::new(),
            lookbook_palette: String::new(),
            lookbook_camera: String::new(),
            resolution_tier: None,
            video_base_model: None,
            steps: None,
            upscale_mode: None,
            codec_opsd_mode: None,
            use_int8_vae: None,
            seed_locked: false,
            base_seed: None,
            timeline: None,
            clip_start_sec: Some(0.0),
            clip_end_sec: Some(346.5),
            bible_image_engine: None,
            keyframe_first_mode: false,
        };

        let (start, end) = resolve_assembly_music_range(&project);
        assert_eq!(start, 0.0);
        assert_eq!(end, Some(346.5));

        project.clip_start_sec = None;
        let (start_no_clip, end_no_clip) = resolve_assembly_music_range(&project);
        assert_eq!(start_no_clip, 0.0);
        assert_eq!(end_no_clip, Some(346.5));

        let clips = vec![
            AssemblyClipSpec {
                path: PathBuf::from("s1.mp4"),
                target_duration_sec: Some(10.0),
                actual_duration_sec: 10.0,
                continuity_mode: ContinuityMode::Shot,
                has_audio: true,
            },
            AssemblyClipSpec {
                path: PathBuf::from("s2.mp4"),
                target_duration_sec: Some(8.0),
                actual_duration_sec: 8.0,
                continuity_mode: ContinuityMode::Shot,
                has_audio: true,
            },
        ];
        let args = build_director_assembly_args_with_range(
            &clips,
            "16:9",
            ProjectMode::MusicClip,
            AudioMode::GlobalMusicOnly,
            Some(Path::new("song.mp3")),
            0.0,
            start,
            end,
            Path::new("out_zero.mp4"),
        );
        let joined = args.join(" ");
        assert!(joined.contains("atrim=start=0.000:end=346.500,asetpts=PTS-STARTPTS"));
        assert!(!joined.contains("atrim=start=10.000"));
    }

    #[test]
    fn test_build_vocal_lipsync_clip_args_and_clean_final_assembly() {
        let primary = build_vocal_lipsync_clip_args(
            Path::new("song.mp3"),
            Path::new("shot_vocal.wav"),
            20.5,
            25.67,
            true,
        )
        .join(" ");
        assert!(primary.contains(
            "stereotools=mlev=1.0:slev=0.08,highpass=f=180,lowpass=f=4500,dynaudnorm=f=150:g=12"
        ));
        assert!(primary.contains("-ar 32000"));

        let fallback = build_vocal_lipsync_clip_args(
            Path::new("song.mp3"),
            Path::new("shot_vocal.wav"),
            20.5,
            25.67,
            false,
        )
        .join(" ");
        assert!(fallback.contains("highpass=f=180,lowpass=f=4500,dynaudnorm=f=150:g=12"));
        assert!(!fallback.contains("stereotools"));

        let clips = vec![AssemblyClipSpec {
            path: PathBuf::from("c1.mp4"),
            target_duration_sec: Some(5.0),
            actual_duration_sec: 5.0,
            continuity_mode: ContinuityMode::Shot,
            has_audio: true,
        }];
        let final_args = build_director_assembly_args_with_range(
            &clips,
            "16:9",
            ProjectMode::MusicClip,
            AudioMode::GlobalMusicOnly,
            Some(Path::new("song.mp3")),
            0.0,
            0.0,
            Some(5.0),
            Path::new("final.mp4"),
        )
        .join(" ");
        assert!(!final_args.contains("stereotools"));
        assert!(!final_args.contains("highpass"));
        assert!(!final_args.contains("dynaudnorm"));
    }

    #[test]
    fn test_build_director_srt_formatting() {
        assert_eq!(format_srt_timestamp(0.0), "00:00:00,000");
        assert_eq!(format_srt_timestamp(65.432), "00:01:05,432");
        assert_eq!(format_srt_timestamp(3723.5), "01:02:03,500");

        let s1 = DirectorScene {
            id: "sc1".to_string(),
            order: 0,
            title: "Scene 1".to_string(),
            duration_sec: 5,
            mode: SceneMode::T2v,
            continuity_mode: ContinuityMode::Shot,
            prompt_raw: String::new(),
            prompt_en: String::new(),
            prompt_ru: None,
            reference_assets: vec![],
            loras: vec![],
            seed: None,
            takes: vec![],
            active_take_id: None,
            scene_group: None,
            scene_group_title: None,
            shot_type: ShotType::Story,
            target_duration_sec: None,
            audio_start_sec: None,
            audio_end_sec: None,
            audio_clip_path: None,
            lyrics_line: Some("Hello neon world".to_string()),
            character_ids: vec![],
            location_id: None,
            prop_ids: vec![],
            shot_mood: None,
            shot_size: None,
            camera_move: None,
            speaker_id: None,
            keyframe_path: None,
        };
        let mut s2 = s1.clone();
        s2.id = "sc2".to_string();
        s2.order = 1;
        s2.duration_sec = 6;
        s2.lyrics_line = None;
        s2.prompt_en = "Woman says <d>[English] Keep moving forward</d>".to_string();

        let p = DirectorProject {
            id: "p_srt".to_string(),
            title: "SRT Test".to_string(),
            aspect_ratio: "16:9".to_string(),
            global_audio_path: None,
            audio_track_kind: None,
            audio_mode: AudioMode::NativeSceneAudio,
            use_latent_upscale: false,
            global_loras: vec![],
            scenes: vec![s1, s2],
            created_at: String::new(),
            updated_at: String::new(),
            assembled_video_path: None,
            project_mode: ProjectMode::MiniFilm,
            draft_mode: false,
            story_idea: String::new(),
            script_ru: String::new(),
            bible_assets: vec![],
            music_analysis: None,
            transition_sec: 0.35,
            visual_style: String::new(),
            director_tone: String::new(),
            lookbook_lighting: String::new(),
            lookbook_palette: String::new(),
            lookbook_camera: String::new(),
            resolution_tier: None,
            video_base_model: None,
            steps: None,
            upscale_mode: None,
            codec_opsd_mode: None,
            use_int8_vae: None,
            seed_locked: false,
            base_seed: None,
            timeline: None,
            clip_start_sec: None,
            clip_end_sec: None,
            bible_image_engine: None,
            keyframe_first_mode: false,
        };

        let srt = build_director_srt(&p).expect("srt should build");
        assert!(srt.contains("1\n00:00:00,000 --> 00:00:05,000\nHello neon world"));
        assert!(srt.contains("2\n00:00:05,000 --> 00:00:11,000\nKeep moving forward"));
    }

    #[test]
    fn test_timeline_assembly_crossfade_with_and_without_audio_and_short_clip() {
        let clips = vec![
            ResolvedTimelineClipSpec {
                path: PathBuf::from("c1.mp4"),
                actual_duration_sec: 4.0,
                has_audio: true,
                trim_in_sec: 0.0,
                trim_out_sec: Some(4.0),
                muted: false,
                transition_after: TransitionKind::Crossfade,
                transition_after_sec: 0.4,
                target_duration_sec: None,
            },
            ResolvedTimelineClipSpec {
                path: PathBuf::from("c2.mp4"),
                actual_duration_sec: 3.0,
                has_audio: false,
                trim_in_sec: 0.0,
                trim_out_sec: Some(3.0),
                muted: false,
                transition_after: TransitionKind::Crossfade,
                transition_after_sec: 0.4,
                target_duration_sec: None,
            },
            ResolvedTimelineClipSpec {
                path: PathBuf::from("c3_short.mp4"),
                actual_duration_sec: 0.8,
                has_audio: true,
                trim_in_sec: 0.0,
                trim_out_sec: Some(0.8),
                muted: false,
                transition_after: TransitionKind::Cut,
                transition_after_sec: 0.0,
                target_duration_sec: None,
            },
        ];
        let audio_cfg = TimelineAudioConfig::default();
        let args = build_director_timeline_assembly_args(
            &clips,
            "16:9",
            AudioMode::NativeSceneAudio,
            None,
            &audio_cfg,
            Path::new("out.mp4"),
        );
        let joined = args.join(" ");
        assert!(joined.contains("anullsrc="), "clip without audio must synthesize silence");
        assert!(joined.contains("xfade=transition=fade:duration=0.400"), "normal clips must crossfade 0.4s");
        assert!(joined.contains("acrossfade=d=0.400"), "audio must acrossfade 0.4s");
        assert!(joined.contains("concat=n=2:v=1:a=1"), "short clip (< 1.0s) must fall back to concat");
    }

    #[test]
    fn test_build_default_timeline_from_project_populates_clips_and_audio() {
        let tmp = std::env::temp_dir().join(format!("xaxix_tl_test_{}", fastrand_u32()));
        let _ = fs::create_dir_all(&tmp);
        let v1 = tmp.join("s1.mp4");
        let v2 = tmp.join("s2.mp4");
        fs::write(&v1, b"fake1").unwrap();
        fs::write(&v2, b"fake2").unwrap();

        let mut project = DirectorProject {
            id: "proj_tl".to_string(),
            title: "TL Test".to_string(),
            aspect_ratio: "16:9".to_string(),
            global_audio_path: None,
            audio_track_kind: None,
            audio_mode: AudioMode::GlobalMusicOnly,
            use_latent_upscale: false,
            global_loras: vec![],
            scenes: vec![
                DirectorScene {
                    id: "s2".to_string(),
                    order: 2,
                    title: "Scene 2".to_string(),
                    prompt_raw: "".to_string(),
                    prompt_en: "".to_string(),
                    duration_sec: 5,
                    target_duration_sec: None,
                    mode: SceneMode::Ref2va,
                    continuity_mode: ContinuityMode::Shot,
                    shot_type: ShotType::Story,
                    takes: vec![DirectorTake {
                        id: "t2".to_string(),
                        scene_id: "s2".to_string(),
                        video_path: v2.to_string_lossy().to_string(),
                        seed: 2,
                        duration_sec: 5,
                        created_at: "".to_string(),
                        thumbnail_path: None,
                        is_draft: false,
                        actual_duration_sec: Some(5.0),
                    }],
                    active_take_id: Some("t2".to_string()),
                    character_ids: vec![],
                    location_id: None,
                    prop_ids: vec![],
                    reference_assets: vec![],
                    audio_clip_path: None,
                    audio_start_sec: None,
                    audio_end_sec: None,
                    lyrics_line: None,
                    seed: None,
                    loras: vec![],
                    scene_group: None,
                    scene_group_title: None,
                    prompt_ru: None,
                    shot_mood: None,
                    shot_size: None,
                    camera_move: None,
                    speaker_id: None,
                    keyframe_path: None,
                },
                DirectorScene {
                    id: "s1".to_string(),
                    order: 1,
                    title: "Scene 1".to_string(),
                    prompt_raw: "".to_string(),
                    prompt_en: "".to_string(),
                    duration_sec: 5,
                    target_duration_sec: None,
                    mode: SceneMode::Ref2va,
                    continuity_mode: ContinuityMode::Shot,
                    shot_type: ShotType::Lipsync,
                    takes: vec![DirectorTake {
                        id: "t1".to_string(),
                        scene_id: "s1".to_string(),
                        video_path: v1.to_string_lossy().to_string(),
                        seed: 1,
                        duration_sec: 5,
                        created_at: "".to_string(),
                        thumbnail_path: None,
                        is_draft: false,
                        actual_duration_sec: Some(5.0),
                    }],
                    active_take_id: Some("t1".to_string()),
                    character_ids: vec![],
                    location_id: None,
                    prop_ids: vec![],
                    reference_assets: vec![],
                    audio_clip_path: None,
                    audio_start_sec: None,
                    audio_end_sec: None,
                    lyrics_line: None,
                    seed: None,
                    loras: vec![],
                    scene_group: None,
                    scene_group_title: None,
                    prompt_ru: None,
                    shot_mood: None,
                    shot_size: None,
                    camera_move: None,
                    speaker_id: None,
                    keyframe_path: None,
                },
            ],
            created_at: "".to_string(),
            updated_at: "".to_string(),
            assembled_video_path: None,
            project_mode: ProjectMode::MusicClip,
            story_idea: "".to_string(),
            visual_style: "".to_string(),
            director_tone: "".to_string(),
            script_ru: "".to_string(),
            bible_assets: vec![],
            draft_mode: false,
            transition_sec: 0.0,
            music_analysis: None,
            clip_start_sec: Some(12.5),
            clip_end_sec: Some(42.5),
            timeline: None,
            resolution_tier: Some("standard".to_string()),
            steps: None,
            video_base_model: None,
            upscale_mode: None,
            codec_opsd_mode: None,
            use_int8_vae: None,
            seed_locked: false,
            base_seed: None,
            lookbook_lighting: "".to_string(),
            lookbook_palette: "".to_string(),
            lookbook_camera: "".to_string(),
            bible_image_engine: None,
            keyframe_first_mode: false,
        };

        let tl = build_default_timeline_from_project(&project);
        assert_eq!(tl.clips.len(), 2);
        assert_eq!(tl.clips[0].scene_id, "s1");
        assert_eq!(tl.clips[0].take_id, "t1");
        assert_eq!(tl.clips[0].transition_after, TransitionKind::Cut);
        assert_eq!(tl.clips[1].scene_id, "s2");
        assert_eq!(tl.audio.music_offset_sec, 12.5);
        assert_eq!(tl.audio.music_trim_end_sec, Some(42.5));

        let _ = fs::remove_dir_all(&tmp);
    }
}
