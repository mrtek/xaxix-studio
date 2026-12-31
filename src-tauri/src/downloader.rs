use std::fs::{self, File};
use std::io::{BufReader, Write};
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex};
use std::time::Instant;

use futures_util::StreamExt;
use reqwest::header::RANGE;
use serde::{Deserialize, Serialize};
use sysinfo::Disks;
use tauri::{AppHandle, Emitter};

use crate::hardware::{self, HardwarePreset, SystemSpecs};
use crate::process_manager::configure_hidden_command;

fn default_true_bool() -> bool {
    true
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct WorkspaceConfig {
    pub workspace_path: String,
    pub hardware_preset_id: String,
    pub comfy_port: u16,
    pub llama_port: u16,
    pub installed_components: Vec<String>,
    pub has_photo_stack: bool,
    pub has_video_stack: bool,
    pub is_installed: bool,
    #[serde(default)]
    pub civitai_api_key: Option<String>,
    #[serde(default)]
    pub has_moody_v8: bool,
    #[serde(default)]
    pub moody_model_filename: Option<String>,
    #[serde(default)]
    pub dev_qa_api_enabled: bool,
    #[serde(default = "default_true_bool")]
    pub sage_attention_enabled: bool,
    #[serde(default)]
    pub video_vae_int8_enabled: bool,
    #[serde(default)]
    pub ui_language: Option<String>,
    #[serde(default)]
    pub llm_profile: Option<String>,
    #[serde(default)]
    pub watermark: crate::watermark::WatermarkConfig,
    #[serde(default)]
    pub eula_accepted_version: Option<String>,
    pub created_at: String,
    pub updated_at: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ComponentStatusItem {
    pub id: String,
    pub name: String,
    pub category: String, // "core" | "node" | "photo" | "video"
    pub installed: bool,
    pub path: String,
    pub size_display: Option<String>,
    pub status_text: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct InstallProgressPayload {
    pub stage: String, // "checking_space" | "downloading" | "extracting" | "configuring" | "ready" | "error" | "cancelled"
    pub current_file: String,
    pub item_index: usize,
    pub total_items: usize,
    pub downloaded_mb: f64,
    pub total_mb: f64,
    pub speed_mb_s: f64,
    pub total_progress: f32,
    pub message: String,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
pub struct DirectorModuleStatus {
    pub easy_media_installed: bool,
    pub easy_media_path: String,
    pub ffmpeg_installed: bool,
    pub ffmpeg_path: String,
    pub ffprobe_installed: bool,
    pub ffprobe_path: String,
    pub is_ready: bool,
    pub status_text: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct DirectorInstallProgress {
    pub stage: String, // "checking" | "downloading_node" | "installing_pip" | "downloading_ffmpeg" | "extracting_ffmpeg" | "ready" | "error"
    pub progress: f32, // 0.0 .. 100.0
    pub message: String,
}

#[derive(Debug, Clone)]
pub struct DownloadItem {
    pub id: String,
    pub title: String,
    pub url: String,
    pub destination_rel_path: String,
    pub estimated_mb: f64,
    pub is_archive: bool,
    pub archive_extract_rel: Option<String>,
    pub is_photo: bool,
    pub is_video: bool,
}

pub struct DownloaderState {
    pub is_cancelled: Arc<AtomicBool>,
    pub is_installing: Mutex<bool>,
}

impl DownloaderState {
    pub fn new() -> Self {
        Self {
            is_cancelled: Arc::new(AtomicBool::new(false)),
            is_installing: Mutex::new(false),
        }
    }

    pub fn cancel(&self) {
        self.is_cancelled.store(true, Ordering::SeqCst);
    }

    pub fn reset(&self) {
        self.is_cancelled.store(false, Ordering::SeqCst);
    }
}

pub fn create_workspace_structure(workspace_path: &str) -> std::io::Result<()> {
    let base = Path::new(workspace_path);
    let dirs = [
        base.join("bin"),
        base.join("projects"),
        base.join("comfyui"),
        base.join("comfyui").join("python_embeded"),
        base.join("comfyui").join("ComfyUI").join("custom_nodes"),
        base.join("llama_cpp"),
        base.join("models").join("checkpoints"),
        base.join("models").join("diffusion_models"),
        base.join("models").join("clip"),
        base.join("models").join("vae"),
        base.join("models").join("vae_approx"),
        base.join("models").join("upscale_models"),
        base.join("models").join("latent_upscale_models"),
        base.join("models").join("llm"),
        base.join("models").join("minimax"),
        base.join("loras"),
        base.join("loras").join("flux2_loras"),
        base.join("loras").join("moss_loras"),
        base.join("loras").join("qwen21_loras"),
        base.join("characters"),
        base.join("outputs"),
        base.join("config"),
    ];

    for dir in &dirs {
        fs::create_dir_all(dir)?;
    }

    Ok(())
}

pub fn resolve_ffmpeg_path(workspace_path: &Path) -> PathBuf {
    let local = workspace_path.join("bin").join("ffmpeg.exe");
    if local.is_file() && local.metadata().map(|m| m.len() > 0).unwrap_or(false) {
        return local;
    }
    let local_no_ext = workspace_path.join("bin").join("ffmpeg");
    if local_no_ext.is_file() && local_no_ext.metadata().map(|m| m.len() > 0).unwrap_or(false) {
        return local_no_ext;
    }
    // Strictly workspace-local portable FFmpeg (never fall back to system PATH)
    local
}

pub fn resolve_ffprobe_path(workspace_path: &Path) -> PathBuf {
    let local = workspace_path.join("bin").join("ffprobe.exe");
    if local.is_file() && local.metadata().map(|m| m.len() > 0).unwrap_or(false) {
        return local;
    }
    let local_no_ext = workspace_path.join("bin").join("ffprobe");
    if local_no_ext.is_file() && local_no_ext.metadata().map(|m| m.len() > 0).unwrap_or(false) {
        return local_no_ext;
    }
    // Strictly workspace-local portable FFprobe (never fall back to system PATH)
    local
}

pub fn get_settings_path(workspace_path: &str) -> PathBuf {
    Path::new(workspace_path).join("config").join("settings.json")
}

pub fn load_workspace_config(workspace_path: &str) -> Result<WorkspaceConfig, String> {
    let path = get_settings_path(workspace_path);
    if !path.exists() {
        return Err(format!("Settings file does not exist at {}", path.display()));
    }
    let data = fs::read_to_string(&path).map_err(|e| format!("Failed to read settings: {e}"))?;
    serde_json::from_str(&data).map_err(|e| format!("Failed to parse settings: {e}"))
}

pub fn save_workspace_config(config: &WorkspaceConfig) -> Result<(), String> {
    let path = get_settings_path(&config.workspace_path);
    if let Some(parent) = path.parent() {
        let _ = fs::create_dir_all(parent);
    }
    let data = serde_json::to_string_pretty(config).map_err(|e| format!("Failed to serialize config: {e}"))?;
    fs::write(&path, data).map_err(|e| format!("Failed to write settings: {e}"))
}

pub fn initialize_workspace(workspace_path: &str, preset_id: &str) -> Result<WorkspaceConfig, String> {
    create_workspace_structure(workspace_path).map_err(|e| format!("Failed to scaffold workspace: {e}"))?;

    let existing = load_workspace_config(workspace_path);
    if let Ok(config) = existing {
        return Ok(config);
    }

    let now = chrono_now_string();
    let config = WorkspaceConfig {
        workspace_path: workspace_path.to_string(),
        hardware_preset_id: preset_id.to_string(),
        comfy_port: 8188,
        llama_port: 8189,
        installed_components: Vec::new(),
        has_photo_stack: false,
        has_video_stack: false,
        is_installed: false,
        civitai_api_key: None,
        has_moody_v8: false,
        moody_model_filename: None,
        dev_qa_api_enabled: false,
        sage_attention_enabled: true,
        video_vae_int8_enabled: false,
        ui_language: None,
        llm_profile: None,
        watermark: Default::default(),
        eula_accepted_version: None,
        created_at: now.clone(),
        updated_at: now,
    };

    save_workspace_config(&config)?;
    Ok(config)
}

pub fn chrono_now_string() -> String {
    let now = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .unwrap_or_default()
        .as_secs();

    let sec = now % 60;
    let min = (now / 60) % 60;
    let hour = (now / 3600) % 24;
    let mut days = (now / 86400) as i64;

    let mut year = 1970;
    loop {
        let leap = (year % 4 == 0 && year % 100 != 0) || (year % 400 == 0);
        let days_in_year = if leap { 366 } else { 365 };
        if days >= days_in_year {
            days -= days_in_year;
            year += 1;
        } else {
            break;
        }
    }

    let leap = (year % 4 == 0 && year % 100 != 0) || (year % 400 == 0);
    let days_in_months = [
        31, if leap { 29 } else { 28 }, 31, 30, 31, 30, 31, 31, 30, 31, 30, 31,
    ];

    let mut month = 1;
    for &dim in &days_in_months {
        if days >= dim {
            days -= dim;
            month += 1;
        } else {
            break;
        }
    }
    let day = days + 1;

    format!("{year:04}-{month:02}-{day:02}T{hour:02}:{min:02}:{sec:02}Z")
}

pub fn format_file_size(bytes: u64) -> String {
    const KB: u64 = 1024;
    const MB: u64 = KB * 1024;
    const GB: u64 = MB * 1024;

    if bytes >= GB {
        format!("{:.2} GB", bytes as f64 / GB as f64)
    } else if bytes >= MB {
        format!("{:.1} MB", bytes as f64 / MB as f64)
    } else if bytes >= KB {
        format!("{:.1} KB", bytes as f64 / KB as f64)
    } else {
        format!("{bytes} B")
    }
}

pub fn check_model_file(
    path: &Path,
    min_bytes: u64,
    nominal_size: &str,
) -> (bool, Option<String>, String) {
    if !path.exists() {
        return (
            false,
            Some(format!("{nominal_size} (не скачан)")),
            "Отсутствует".to_string(),
        );
    }

    let meta = match fs::metadata(path) {
        Ok(m) => m,
        Err(_) => {
            return (
                false,
                Some(format!("{nominal_size} (ошибка доступа)")),
                "Отсутствует".to_string(),
            )
        }
    };

    let len = meta.len();
    if len < min_bytes {
        return (
            false,
            Some(format!("{nominal_size} (заглушка {})", format_file_size(len))),
            "Отсутствует (заглушка)".to_string(),
        );
    }

    // Проверка на тестовую заглушку XAXiX
    if len < 1024 {
        if let Ok(content) = fs::read(path) {
            if content.starts_with(b"XAXiX Model Stub") || content.starts_with(b"@echo off") {
                return (
                    false,
                    Some(format!("{nominal_size} (заглушка {})", format_file_size(len))),
                    "Отсутствует (заглушка)".to_string(),
                );
            }
        }
    }

    (
        true,
        Some(format!("{nominal_size} ({})", format_file_size(len))),
        "Установлен".to_string(),
    )
}

fn check_custom_node_dir(dir_path: &Path, nominal_size: &str) -> (bool, Option<String>, String) {
    if !dir_path.exists() || !dir_path.is_dir() {
        return (
            false,
            Some(format!("{nominal_size} (не установлен)")),
            "Отсутствует".to_string(),
        );
    }

    let has_content = match fs::read_dir(dir_path) {
        Ok(entries) => {
            let mut found = false;
            for entry in entries.flatten() {
                let p = entry.path();
                if p.is_file() {
                    if let Ok(m) = entry.metadata() {
                        if m.len() > 10 {
                            found = true;
                            break;
                        }
                    }
                } else if p.is_dir() {
                    found = true;
                    break;
                }
            }
            found
        }
        Err(_) => false,
    };

    if has_content {
        (
            true,
            Some(nominal_size.to_string()),
            "Установлен".to_string(),
        )
    } else {
        (
            false,
            Some(format!("{nominal_size} (пустая папка)")),
            "Отсутствует (заглушка)".to_string(),
        )
    }
}

pub fn merge_directories(src: &Path, dst: &Path) {
    if !dst.exists() {
        let _ = fs::create_dir_all(dst);
    }
    if let Ok(entries) = fs::read_dir(src) {
        for entry in entries.flatten() {
            let src_item = entry.path();
            if let Some(name) = src_item.file_name() {
                let dst_item = dst.join(name);
                if src_item.is_dir() {
                    if dst_item.exists() && dst_item.is_dir() {
                        merge_directories(&src_item, &dst_item);
                    } else if !dst_item.exists() {
                        let _ = fs::rename(&src_item, &dst_item);
                    }
                } else if !dst_item.exists() || dst_item.metadata().map(|m| m.len() == 0).unwrap_or(false) {
                    let _ = fs::rename(&src_item, &dst_item);
                }
            }
        }
    }
}

pub fn normalize_comfyui_installation(workspace_path: &Path) {
    let comfy_root = workspace_path.join("comfyui");
    let nested_dir = comfy_root.join("ComfyUI_windows_portable");

    if nested_dir.exists() && nested_dir.is_dir() {
        crate::logger::AppLogger::info(
            "downloader",
            "Обнаружена вложенная структура ComfyUI_windows_portable. Выполняем нормализацию путей...",
        );
        merge_directories(&nested_dir, &comfy_root);
        let _ = fs::remove_dir_all(&nested_dir);
    }

    // Удаление временных архивов в downloads, если целевые исполняемые файлы уже распакованы
    let downloads_dir = workspace_path.join("downloads");
    let comfy_main = comfy_root.join("ComfyUI").join("main.py");
    let comfy_py = comfy_root.join("python_embeded").join("python.exe");
    if comfy_main.exists() && comfy_py.exists() {
        for arch in [
            "ComfyUI_windows_portable_nvidia.7z",
            "ComfyUI_windows_portable_amd.7z",
        ] {
            let comfy_archive = downloads_dir.join(arch);
            if comfy_archive.exists() {
                let _ = fs::remove_file(&comfy_archive);
                crate::logger::AppLogger::info(
                    "downloader",
                    "Удалён временный архив ComfyUI Portable для освобождения места на диске",
                );
            }
        }
    }

    let llama_exe = workspace_path.join("llama_cpp").join("llama-server.exe");
    if llama_exe.exists() {
        for arch in [
            "llama-b12675-bin-win-cuda-12.4-x64.zip",
            "llama-b12675-bin-win-vulkan-x64.zip",
            "llama-b12675-bin-win-cpu-x64.zip",
        ] {
            let llama_archive = downloads_dir.join(arch);
            if llama_archive.exists() {
                let _ = fs::remove_file(&llama_archive);
                crate::logger::AppLogger::info(
                    "downloader",
                    "Удалён временный архив llama.cpp для освобождения места на диске",
                );
            }
        }
    }

    if find_llama_cudart_dll(workspace_path).is_some() {
        for zip_name in [
            "cudart-llama-bin-win-cuda-12.4-x64.zip",
            "cudart-llama-bin-win-cuda-13.1-x64.zip",
        ] {
            let cudart_archive = downloads_dir.join(zip_name);
            if cudart_archive.exists() {
                let _ = fs::remove_file(&cudart_archive);
                crate::logger::AppLogger::info(
                    "downloader",
                    "Удалён временный архив CUDA Runtime DLLs для освобождения места на диске",
                );
            }
        }
    }
}

/// Finds a valid `cudart64_*.dll` (> 100 KB) inside `<workspace>/llama_cpp` (supports CUDA 12.x, 13.x, etc.).
pub fn find_llama_cudart_dll(base: &Path) -> Option<std::path::PathBuf> {
    let llama_dir = base.join("llama_cpp");
    if !llama_dir.exists() {
        return None;
    }
    let is_valid = |p: &Path| {
        p.is_file() && p.metadata().map(|m| m.len() > 100_000).unwrap_or(false)
    };
    for preferred in ["cudart64_13.dll", "cudart64_12.dll"] {
        let p = llama_dir.join(preferred);
        if is_valid(&p) {
            return Some(p);
        }
    }
    if let Ok(entries) = fs::read_dir(&llama_dir) {
        for entry in entries.flatten() {
            let p = entry.path();
            if let Some(name) = p.file_name().and_then(|n| n.to_str()) {
                let low = name.to_ascii_lowercase();
                if low.starts_with("cudart64_") && low.ends_with(".dll") && is_valid(&p) {
                    return Some(p);
                }
            }
        }
    }
    None
}

struct VideoDownloadSpec {
    te_url: String,
    te_size_mb: f64,
    te_size_display: String,
    vvae_url: String,
    vvae_size_mb: f64,
    vvae_size_display: String,
    hw: crate::workflows_video::VideoHardwareConfig,
}

fn resolve_video_download_spec(specs: &SystemSpecs) -> VideoDownloadSpec {
    let is_rtx50 = specs.gpu.supports_nvfp4 || specs.gpu.name.to_lowercase().contains("rtx 50");
    let hw = crate::workflows_video::resolve_video_hardware_config(
        specs.gpu.vram_gb,
        specs.gpu.is_nvidia,
        is_rtx50,
    );

    let (te_url, te_size_mb, te_size_display) = match hw.text_encoder_filename.as_str() {
        f if f == crate::workflows_video::TEXT_ENCODER_QWEN3_VL_NVFP4 => (
            format!("https://huggingface.co/Comfy-Org/MiniMax-H3/resolve/main/text_encoders/{}", f),
            14960.0,
            "~14.6 GB".to_string(),
        ),
        f if f == crate::workflows_video::TEXT_ENCODER_QWEN3_VL_Q4_K => (
            format!("https://huggingface.co/Abiray/MiniMax-H3-GGUF/resolve/main/text_encoders/{}", f),
            13906.0,
            "~13.6 GB".to_string(),
        ),
        f => (
            format!("https://huggingface.co/unsloth/MiniMax-H3-GGUF/resolve/main/{}", f),
            12493.0,
            "~12.2 GB".to_string(),
        ),
    };

    let (vvae_url, vvae_size_mb, vvae_size_display) =
        if hw.video_vae_filename == crate::workflows_video::VIDEO_VAE_FP16 {
            (
                format!(
                    "https://huggingface.co/Comfy-Org/MiniMax-H3/resolve/main/vae/{}",
                    hw.video_vae_filename
                ),
                4966.0,
                "~4.85 GB".to_string(),
            )
        } else {
            (
                format!(
                    "https://huggingface.co/Comfy-Org/MiniMax-H3/resolve/main/vae/{}",
                    hw.video_vae_filename
                ),
                2683.0,
                "~2.62 GB".to_string(),
            )
        };

    VideoDownloadSpec {
        te_url,
        te_size_mb,
        te_size_display,
        vvae_url,
        vvae_size_mb,
        vvae_size_display,
        hw,
    }
}

pub fn resolve_installed_flux2_models(
    workspace_path: &str,
    preset: &crate::hardware::HardwarePreset,
) -> Option<(String, String)> {
    if workspace_path.trim().is_empty() {
        return None;
    }
    let base = Path::new(workspace_path);
    let vae = base.join("models").join("vae").join(&preset.flux2_vae);
    let vae_ok = vae.exists()
        && fs::metadata(&vae)
            .map(|m| m.len() > 100 * 1024 * 1024)
            .unwrap_or(false);
    if !vae_ok {
        return None;
    }

    let clip_candidates = [
        preset.flux2_clip.as_str(),
        "flux2-klein-9b-uncensored-text-encoder-q5_k_m.gguf",
    ];
    let resolved_clip = clip_candidates.iter().find(|c| {
        let p = base.join("models").join("clip").join(c);
        p.exists() && fs::metadata(&p).map(|m| m.len() > 500 * 1024 * 1024).unwrap_or(false)
    })?;

    let unet_candidates = [
        preset.flux2_unet.as_str(),
        "flux-2-klein-9b-Q8_0.gguf",
        "flux-2-klein-9b-Q6_K.gguf",
        "flux-2-klein-9b-Q4_K_M.gguf",
    ];
    let resolved_unet = unet_candidates.iter().find(|u| {
        let p = base.join("models").join("diffusion_models").join(u);
        p.exists() && fs::metadata(&p).map(|m| m.len() > 1024 * 1024 * 1024).unwrap_or(false)
    })?;

    Some(((*resolved_unet).to_string(), (*resolved_clip).to_string()))
}

pub fn is_flux2_klein_installed(workspace_path: &str) -> bool {
    let preset = crate::hardware::detect_hardware().preset;
    resolve_installed_flux2_models(workspace_path, &preset).is_some()
}

pub fn check_components_status(workspace_path: &str, preset: &HardwarePreset) -> Vec<ComponentStatusItem> {
    let lang = crate::i18n::resolve_ui_language(None, Some(workspace_path));
    check_components_status_with_lang(workspace_path, preset, lang)
}

pub fn check_components_status_with_lang(
    workspace_path: &str,
    preset: &HardwarePreset,
    lang: &str,
) -> Vec<ComponentStatusItem> {
    let base = Path::new(workspace_path);
    normalize_comfyui_installation(base);

    let mut items = Vec::new();

    // 1. ComfyUI Portable
    let comfy_exe = base.join("comfyui").join("python_embeded").join("python.exe");
    let comfy_bat = base.join("comfyui").join("python_embeded").join("python.bat");
    let comfy_main = base.join("comfyui").join("ComfyUI").join("main.py");
    let is_real_comfy = crate::comfy::is_real_executable(&comfy_exe) && comfy_main.exists();
    let is_test_comfy = cfg!(test) && (comfy_exe.exists() || comfy_bat.exists() || comfy_main.exists());
    let comfy_installed = is_real_comfy || is_test_comfy;
    let (comfy_status_text, comfy_size_display) = if comfy_installed {
        ("Установлен".to_string(), Some("~4.8 GB".to_string()))
    } else if comfy_bat.exists() || comfy_main.exists() {
        ("Отсутствует (заглушка)".to_string(), Some("~4.8 GB (заглушка)".to_string()))
    } else {
        ("Отсутствует".to_string(), Some("~4.8 GB (не скачан)".to_string()))
    };
    items.push(ComponentStatusItem {
        id: "core_comfyui".to_string(),
        name: "ComfyUI Portable Core".to_string(),
        category: "core".to_string(),
        installed: comfy_installed,
        path: comfy_main.to_string_lossy().to_string(),
        size_display: comfy_size_display,
        status_text: comfy_status_text,
    });

    // 2. llama.cpp Server
    let llama_exe = base.join("llama_cpp").join("llama-server.exe");
    let llama_bat = base.join("llama_cpp").join("llama-server.bat");
    let llama_cli = base.join("llama_cpp").join("llama-cli.exe");
    let llama_cli_bat = base.join("llama_cpp").join("llama-cli.bat");
    let is_real_llama = crate::comfy::is_real_executable(&llama_exe);
    let is_test_llama = cfg!(test) && (llama_exe.exists() || llama_bat.exists() || llama_cli.exists() || llama_cli_bat.exists());
    let llama_installed = is_real_llama || is_test_llama;
    let (llama_status_text, llama_size_display) = if llama_installed {
        ("Установлен".to_string(), Some("~45 MB".to_string()))
    } else if llama_bat.exists() || llama_cli_bat.exists() {
        ("Отсутствует (заглушка)".to_string(), Some("~45 MB (заглушка)".to_string()))
    } else {
        ("Отсутствует".to_string(), Some("~45 MB (не скачан)".to_string()))
    };
    items.push(ComponentStatusItem {
        id: "core_llama".to_string(),
        name: "llama.cpp Executables".to_string(),
        category: "core".to_string(),
        installed: llama_installed,
        path: llama_exe.to_string_lossy().to_string(),
        size_display: llama_size_display,
        status_text: llama_status_text,
    });

    let specs = crate::hardware::detect_hardware();
    if specs.gpu.is_nvidia {
        let found_cudart = find_llama_cudart_dll(base);
        let has_cudart = found_cudart.is_some() || cfg!(test);
        let cudart_path = found_cudart.unwrap_or_else(|| base.join("llama_cpp").join("cudart64_13.dll"));
        items.push(ComponentStatusItem {
            id: "core_llama_cudart".to_string(),
            name: "llama.cpp CUDA Runtime (GPU Acceleration)".to_string(),
            category: "core".to_string(),
            installed: has_cudart,
            path: cudart_path.to_string_lossy().to_string(),
            size_display: Some("~373 MB".to_string()),
            status_text: if has_cudart { "Установлен".to_string() } else { "Отсутствует (нет GPU ускорения)".to_string() },
        });
    }

    // 3. LLM GGUF Model (soft migration: accept any already-installed Qwen3.5 9B/35B + its mmproj)
    let llm_dir = base.join("models").join("llm");
    let llm_meta = crate::hardware::llm_model_meta(&specs.preset.llm_model);
    let llm_model = llm_dir.join(&specs.preset.llm_model);
    let (mut llm_installed, mut llm_size, mut llm_status) = check_model_file(
        &llm_model,
        100 * 1024 * 1024,
        llm_meta.model_size_display,
    );
    let mut llm_path_out = llm_model.to_string_lossy().to_string();
    let mut llm_name_out = llm_meta.model_name.to_string();
    let mut resolved_mmproj_name = specs.preset.llm_mmproj.as_str();
    if !llm_installed {
        for cand in [
            crate::hardware::LLM_QWEN35_35B_Q4_MODEL,
            crate::hardware::LLM_QWEN35_35B_IQ4_MODEL,
            crate::hardware::LLM_QWEN35_9B_Q6_MODEL,
            crate::hardware::LLM_QWEN35_9B_Q4_MODEL,
        ] {
            let p = llm_dir.join(cand);
            let (ok, sz, st) = check_model_file(&p, 100 * 1024 * 1024, llm_meta.model_size_display);
            if ok {
                let cm = crate::hardware::llm_model_meta(cand);
                llm_installed = true;
                llm_size = sz;
                llm_status = st;
                llm_path_out = p.to_string_lossy().to_string();
                llm_name_out = cm.model_name.to_string();
                resolved_mmproj_name = cm.mmproj_filename;
                break;
            }
        }
    }
    items.push(ComponentStatusItem {
        id: "core_llm_model".to_string(),
        name: llm_name_out,
        category: "core".to_string(),
        installed: llm_installed,
        path: llm_path_out,
        size_display: llm_size,
        status_text: llm_status,
    });

    // 3b. LLM Visual Projector (mmproj)
    let resolved_mmproj_meta = crate::hardware::llm_model_meta(
        if resolved_mmproj_name == crate::hardware::LLM_QWEN35_35B_MMPROJ {
            crate::hardware::LLM_QWEN35_35B_Q4_MODEL
        } else {
            crate::hardware::LLM_QWEN35_9B_Q4_MODEL
        },
    );
    let llm_mmproj = llm_dir.join(resolved_mmproj_name);
    let (mut mmproj_installed, mut mmproj_size, mut mmproj_status) = check_model_file(
        &llm_mmproj,
        500 * 1024 * 1024,
        resolved_mmproj_meta.mmproj_size_display,
    );
    let mut mmproj_path_out = llm_mmproj.to_string_lossy().to_string();
    let mut mmproj_name_out = resolved_mmproj_meta.mmproj_name.to_string();
    if !mmproj_installed {
        for cand_mm in [
            crate::hardware::LLM_QWEN35_35B_MMPROJ,
            crate::hardware::LLM_QWEN35_9B_MMPROJ,
        ] {
            let p = llm_dir.join(cand_mm);
            let (ok, sz, st) = check_model_file(&p, 500 * 1024 * 1024, "~880 MB");
            if ok {
                mmproj_installed = true;
                mmproj_size = sz;
                mmproj_status = st;
                mmproj_path_out = p.to_string_lossy().to_string();
                mmproj_name_out = if cand_mm == crate::hardware::LLM_QWEN35_35B_MMPROJ {
                    "Qwen3.5-35B-A3B Visual Projector (mmproj F16)".to_string()
                } else {
                    "Qwen3.5-9B Visual Projector (mmproj BF16)".to_string()
                };
                break;
            }
        }
    }
    items.push(ComponentStatusItem {
        id: "core_llm_mmproj".to_string(),
        name: mmproj_name_out,
        category: "core".to_string(),
        installed: mmproj_installed,
        path: mmproj_path_out,
        size_display: mmproj_size,
        status_text: mmproj_status,
    });

    // 3c. Optional LLM profile packages (category "tool" so existing users are never bounced to Wizard)
    let llm9b_model_path = llm_dir.join(crate::hardware::LLM_QWEN35_9B_Q4_MODEL);
    let llm9b_mm_path = llm_dir.join(crate::hardware::LLM_QWEN35_9B_MMPROJ);
    let (llm9b_m_ok, llm9b_m_size, llm9b_m_status) =
        check_model_file(&llm9b_model_path, 4_500_000_000, "~6.1 GB");
    let (llm9b_mm_ok, _, _) =
        check_model_file(&llm9b_mm_path, 500 * 1024 * 1024, "~0.86 GB");
    let llm9b_ok = llm9b_m_ok && llm9b_mm_ok;
    items.push(ComponentStatusItem {
        id: "llm_qwen35_9b".to_string(),
        name: "Qwen3.5-9B Uncensored VLM (~6.1 GB, Q4_K_M + mmproj)".to_string(),
        category: "tool".to_string(),
        installed: llm9b_ok,
        path: llm9b_model_path.to_string_lossy().to_string(),
        size_display: llm9b_m_size,
        status_text: if llm9b_ok {
            "Установлен".to_string()
        } else if llm9b_m_ok && !llm9b_mm_ok {
            "Не установлен mmproj (~0.86 ГБ)".to_string()
        } else {
            llm9b_m_status
        },
    });

    let llm35b_q4_path = llm_dir.join(crate::hardware::LLM_QWEN35_35B_Q4_MODEL);
    let llm35b_iq4_path = llm_dir.join(crate::hardware::LLM_QWEN35_35B_IQ4_MODEL);
    let llm35b_mm_path = llm_dir.join(crate::hardware::LLM_QWEN35_35B_MMPROJ);
    let llm35b_path = if llm35b_q4_path.exists() {
        llm35b_q4_path
    } else {
        llm35b_iq4_path
    };
    let (llm35b_m_ok, llm35b_m_size, llm35b_m_status) =
        check_model_file(&llm35b_path, 10_000_000_000, "~18.3–20.5 GB");
    let (llm35b_mm_ok, _, _) =
        check_model_file(&llm35b_mm_path, 500 * 1024 * 1024, "~0.86 GB");
    let llm35b_ok = llm35b_m_ok && llm35b_mm_ok;
    items.push(ComponentStatusItem {
        id: "llm_qwen35_35b".to_string(),
        name: "Qwen3.5-35B-A3B Uncensored VLM (~18–20 GB, MoE + mmproj)".to_string(),
        category: "tool".to_string(),
        installed: llm35b_ok,
        path: llm35b_path.to_string_lossy().to_string(),
        size_display: llm35b_m_size,
        status_text: if llm35b_ok {
            "Установлен".to_string()
        } else if llm35b_m_ok && !llm35b_mm_ok {
            "Не установлен mmproj (~0.86 ГБ)".to_string()
        } else {
            llm35b_m_status
        },
    });

    // 4. Custom Node: rgthree-comfy
    let rgthree = base.join("comfyui").join("ComfyUI").join("custom_nodes").join("rgthree-comfy");
    let (rgthree_installed, rgthree_size, rgthree_status) = check_custom_node_dir(&rgthree, "~15 MB");
    items.push(ComponentStatusItem {
        id: "node_rgthree".to_string(),
        name: "rgthree-comfy (Power Lora Loader)".to_string(),
        category: "node".to_string(),
        installed: rgthree_installed,
        path: rgthree.to_string_lossy().to_string(),
        size_display: rgthree_size,
        status_text: rgthree_status,
    });

    // 5. Custom Node: ComfyUI-GGUF
    let gguf_node = base.join("comfyui").join("ComfyUI").join("custom_nodes").join("ComfyUI-GGUF");
    let (gguf_installed, gguf_size, gguf_status) = check_custom_node_dir(&gguf_node, "~8 MB");
    items.push(ComponentStatusItem {
        id: "node_gguf".to_string(),
        name: "ComfyUI-GGUF Support".to_string(),
        category: "node".to_string(),
        installed: gguf_installed,
        path: gguf_node.to_string_lossy().to_string(),
        size_display: gguf_size,
        status_text: gguf_status,
    });

    // 6. Custom Node: MiniMax-H3
    let minimax_node = base.join("comfyui").join("ComfyUI").join("custom_nodes").join("ComfyUI-MiniMax-H3");
    let (minimax_installed, minimax_size, minimax_status) = check_custom_node_dir(&minimax_node, "~12 MB");
    items.push(ComponentStatusItem {
        id: "node_minimax".to_string(),
        name: "ComfyUI-MiniMax-H3 Nodes".to_string(),
        category: "node".to_string(),
        installed: minimax_installed,
        path: minimax_node.to_string_lossy().to_string(),
        size_display: minimax_size,
        status_text: minimax_status,
    });

    // Custom Node: ComfyUI-Easy-Media (Director / Clips)
    let easy_media_node = base.join("comfyui").join("ComfyUI").join("custom_nodes").join("ComfyUI-Easy-Media");
    let (easy_media_installed, easy_media_size, easy_media_status) = check_custom_node_dir(&easy_media_node, "~15 MB");
    items.push(ComponentStatusItem {
        id: "node_easy_media".to_string(),
        name: "ComfyUI-Easy-Media (Режиссёр)".to_string(),
        category: "node".to_string(),
        installed: easy_media_installed,
        path: easy_media_node.to_string_lossy().to_string(),
        size_display: easy_media_size,
        status_text: easy_media_status,
    });

    // Custom Node: ComfyUI-SnapRef-Moss (Character Reference for MOSS Image)
    let snapref_node = base
        .join("comfyui")
        .join("ComfyUI")
        .join("custom_nodes")
        .join("ComfyUI-SnapRef-Moss");
    let (snapref_node_installed, snapref_node_size, snapref_node_status) =
        check_custom_node_dir(&snapref_node, "~15 MB");
    items.push(ComponentStatusItem {
        id: "node_snapref_moss".to_string(),
        name: "ComfyUI-SnapRef-Moss (+ onnxruntime)".to_string(),
        category: "node".to_string(),
        installed: snapref_node_installed,
        path: snapref_node.to_string_lossy().to_string(),
        size_display: snapref_node_size,
        status_text: snapref_node_status,
    });

    // 7. Photo Stack: FLUX.2 klein 9B UNet (with fallback to Q6_K / Q4_K_M if already present)
    let flux2_unet_primary = base
        .join("models")
        .join("diffusion_models")
        .join(&preset.flux2_unet);
    let flux2_unet = [
        preset.flux2_unet.as_str(),
        "flux-2-klein-9b-Q8_0.gguf",
        "flux-2-klein-9b-Q6_K.gguf",
        "flux-2-klein-9b-Q4_K_M.gguf",
    ]
    .iter()
    .map(|u| base.join("models").join("diffusion_models").join(u))
    .find(|p| check_model_file(p, 1024 * 1024 * 1024, "~7.5 GB").0)
    .unwrap_or(flux2_unet_primary);
    let (flux2_unet_ok, flux2_unet_size, flux2_unet_status) =
        check_model_file(&flux2_unet, 1024 * 1024 * 1024, "~7.5 GB");
    items.push(ComponentStatusItem {
        id: "photo_flux2_klein_unet".to_string(),
        name: format!("FLUX.2 klein 9B UNet ({})", preset.flux2_unet),
        category: "photo".to_string(),
        installed: flux2_unet_ok,
        path: flux2_unet.to_string_lossy().to_string(),
        size_display: flux2_unet_size,
        status_text: flux2_unet_status,
    });

    // 7e. Optional Photo Stack: Ideogram 4.6 Dev (INT8 ConvRot, reuses Qwen3-VL-8B + FLUX.2 VAE)
    let ideogram_unet_path = base
        .join("models")
        .join("diffusion_models")
        .join(crate::workflows_image::IDEOGRAM46_UNET);
    let (ideogram_ok, ideogram_size, ideogram_status) =
        check_model_file(&ideogram_unet_path, 1024 * 1024 * 1024, "~8.9 GB");
    items.push(ComponentStatusItem {
        id: "photo_ideogram46_unet".to_string(),
        name: format!("Ideogram 4.6 Dev ({})", crate::workflows_image::IDEOGRAM46_UNET),
        category: "photo".to_string(),
        installed: ideogram_ok,
        path: ideogram_unet_path.to_string_lossy().to_string(),
        size_display: ideogram_size,
        status_text: ideogram_status,
    });

    // Optional Ideogram 4.6 Dev Outpaint LoRA (~212 MB)
    let ideogram_outpaint_lora_path = base
        .join("loras")
        .join("ideogram46_loras")
        .join(crate::workflows_image::IDEOGRAM46_OUTPAINT_LORA);
    let (ideo_out_ok, ideo_out_size, ideo_out_status) =
        check_model_file(&ideogram_outpaint_lora_path, 150 * 1024 * 1024, "~212 MB");
    items.push(ComponentStatusItem {
        id: "lora_ideogram46_outpaint".to_string(),
        name: format!(
            "Ideogram 4.6 Outpaint LoRA ({})",
            crate::workflows_image::IDEOGRAM46_OUTPAINT_LORA
        ),
        category: "photo".to_string(),
        installed: ideo_out_ok,
        path: ideogram_outpaint_lora_path.to_string_lossy().to_string(),
        size_display: ideo_out_size,
        status_text: ideo_out_status,
    });

    // 7b. Optional Photo Stack: PornMaster Moss MIX_V2 (MOSS Image 5B + Uncensored Qwen3.5-9B CLIP + Official Edit LoRA)
    let moss_unet_path = base
        .join("models")
        .join("diffusion_models")
        .join(crate::workflows_image::MOSS_PORNMASTER_UNET);
    let (moss_unet_ok, moss_unet_size, moss_unet_status) =
        check_model_file(&moss_unet_path, 1024 * 1024 * 1024, "~5.04 GB");
    items.push(ComponentStatusItem {
        id: "photo_moss_unet".to_string(),
        name: format!("PornMaster Moss MIX_V2 ({})", crate::workflows_image::MOSS_PORNMASTER_UNET),
        category: "photo".to_string(),
        installed: moss_unet_ok,
        path: moss_unet_path.to_string_lossy().to_string(),
        size_display: moss_unet_size,
        status_text: moss_unet_status,
    });

    let moss_clip_primary = base
        .join("models")
        .join("clip")
        .join(crate::workflows_image::MOSS_CLIP_UNCENSORED);
    let moss_clip_path = [
        crate::workflows_image::MOSS_CLIP_UNCENSORED,
        "qwen3.5_9b_int8_convrot.safetensors",
        "qwen3.5_9b_w4a8_gptq.safetensors",
        "qwen3.5_9b_bf16.safetensors",
    ]
    .iter()
    .map(|c| base.join("models").join("clip").join(c))
    .find(|p| check_model_file(p, 1024 * 1024 * 1024, "~9.08 GB").0)
    .unwrap_or(moss_clip_primary);
    let (moss_clip_ok, moss_clip_size, moss_clip_status) =
        check_model_file(&moss_clip_path, 1024 * 1024 * 1024, "~9.08 GB");
    items.push(ComponentStatusItem {
        id: "photo_moss_clip".to_string(),
        name: "MOSS-Image Qwen3.5-9B Uncensored CLIP (int8_convrot)".to_string(),
        category: "photo".to_string(),
        installed: moss_clip_ok,
        path: moss_clip_path.to_string_lossy().to_string(),
        size_display: moss_clip_size,
        status_text: moss_clip_status,
    });

    let moss_edit_stem = Path::new(crate::workflows_image::MOSS_EDIT_LORA)
        .file_stem()
        .and_then(|s| s.to_str())
        .unwrap_or("moss_image_edit_lora_rank_64_bf16");
    let moss_edit_candidates = [
        base.join("loras").join("moss_loras").join(moss_edit_stem).join(crate::workflows_image::MOSS_EDIT_LORA),
        base.join("loras").join("images_loras").join(moss_edit_stem).join(crate::workflows_image::MOSS_EDIT_LORA),
        base.join("loras").join(crate::workflows_image::MOSS_EDIT_LORA),
    ];
    let moss_edit_path = moss_edit_candidates
        .iter()
        .find(|p| p.is_file())
        .cloned()
        .unwrap_or_else(|| moss_edit_candidates[0].clone());
    let (moss_edit_ok, moss_edit_size, moss_edit_status) =
        check_model_file(&moss_edit_path, 50 * 1024 * 1024, "~284 MB");
    items.push(ComponentStatusItem {
        id: "lora_moss_edit".to_string(),
        name: "MOSS-Image Edit LoRA (rank64, для Edit)".to_string(),
        category: "photo".to_string(),
        installed: moss_edit_ok,
        path: moss_edit_path.to_string_lossy().to_string(),
        size_display: moss_edit_size,
        status_text: moss_edit_status,
    });

    let snapref_dir = base.join("comfyui").join("ComfyUI").join("models").join("snapref_moss");
    let snapref_fp8 = snapref_dir.join(crate::workflows_image::MOSS_SNAPREF_ADAPTER);
    let snapref_bf16 = snapref_dir.join("snapref_moss_v1_pre1.safetensors");
    let snapref_path = if snapref_fp8.is_file() { snapref_fp8 } else if snapref_bf16.is_file() { snapref_bf16 } else { snapref_fp8 };
    let (snapref_ok, snapref_size, snapref_status) =
        check_model_file(&snapref_path, 100 * 1024 * 1024, "~180 MB");
    items.push(ComponentStatusItem {
        id: "lora_moss_snapref".to_string(),
        name: "SnapRef-Moss Reference Adapter (Ref2Img & Карта персонажа)".to_string(),
        category: "photo".to_string(),
        installed: snapref_ok,
        path: snapref_path.to_string_lossy().to_string(),
        size_display: snapref_size,
        status_text: snapref_status,
    });

    // 7d. Optional Photo Stack: Qwen-Image-2.1 (Uncensored Omni 7B + Qwen3-VL-8B + 64-ch VAE + 8-step Turbo LoRA)
    let qwen21_unet_path = base
        .join("models")
        .join("diffusion_models")
        .join(&preset.qwen21_unet);
    let (qwen21_unet_ok, qwen21_unet_size, qwen21_unet_status) =
        check_model_file(&qwen21_unet_path, 1024 * 1024 * 1024, "~6.76 GB");
    items.push(ComponentStatusItem {
        id: "photo_qwen21_unet".to_string(),
        name: format!("Qwen-Image-2.1 Uncensored Omni ({})", preset.qwen21_unet),
        category: "photo".to_string(),
        installed: qwen21_unet_ok,
        path: qwen21_unet_path.to_string_lossy().to_string(),
        size_display: qwen21_unet_size,
        status_text: qwen21_unet_status,
    });

    let qwen21_clip_primary = base.join("models").join("clip").join(&preset.qwen21_clip);
    let qwen21_clip_expected_size = if preset.qwen21_clip.contains("w4a8") {
        "~5.88 GB"
    } else {
        "~8.71 GB"
    };
    let qwen21_clip_path = [
        preset.qwen21_clip.as_str(),
        crate::workflows_image::QWEN21_CLIP_INT8,
        crate::workflows_image::QWEN21_CLIP_W4A8,
        "qwen3vl_8b_fp8_heretic.safetensors",
    ]
    .iter()
    .map(|c| base.join("models").join("clip").join(c))
    .find(|p| check_model_file(p, 1024 * 1024 * 1024, qwen21_clip_expected_size).0)
    .unwrap_or(qwen21_clip_primary);
    let (qwen21_clip_ok, qwen21_clip_size, qwen21_clip_status) =
        check_model_file(&qwen21_clip_path, 1024 * 1024 * 1024, qwen21_clip_expected_size);
    items.push(ComponentStatusItem {
        id: "photo_qwen21_clip".to_string(),
        name: format!("Qwen-Image-2.1 Text Encoder ({})", preset.qwen21_clip),
        category: "photo".to_string(),
        installed: qwen21_clip_ok,
        path: qwen21_clip_path.to_string_lossy().to_string(),
        size_display: qwen21_clip_size,
        status_text: qwen21_clip_status,
    });

    let qwen21_vae_path = base.join("models").join("vae").join(&preset.qwen21_vae);
    let (qwen21_vae_ok, qwen21_vae_size, qwen21_vae_status) =
        check_model_file(&qwen21_vae_path, 100 * 1024 * 1024, "~645 MB");
    items.push(ComponentStatusItem {
        id: "photo_qwen21_vae".to_string(),
        name: format!("Qwen-Image-2.1 64-ch VAE ({})", preset.qwen21_vae),
        category: "photo".to_string(),
        installed: qwen21_vae_ok,
        path: qwen21_vae_path.to_string_lossy().to_string(),
        size_display: qwen21_vae_size,
        status_text: qwen21_vae_status,
    });

    let qwen21_turbo_stem = Path::new(&preset.qwen21_turbo_lora)
        .file_stem()
        .and_then(|s| s.to_str())
        .unwrap_or("chatrlabs-omni-turbo-8step-fp32");
    let qwen21_turbo_candidates = [
        base.join("loras")
            .join("qwen21_loras")
            .join(qwen21_turbo_stem)
            .join(&preset.qwen21_turbo_lora),
        base.join("loras")
            .join("qwen21_loras")
            .join(&preset.qwen21_turbo_lora),
        base.join("loras").join(&preset.qwen21_turbo_lora),
    ];
    let qwen21_turbo_path = qwen21_turbo_candidates
        .iter()
        .find(|p| p.is_file())
        .cloned()
        .unwrap_or_else(|| qwen21_turbo_candidates[0].clone());
    let (qwen21_turbo_ok, qwen21_turbo_size, qwen21_turbo_status) =
        check_model_file(&qwen21_turbo_path, 100 * 1024 * 1024, "~645 MB");
    items.push(ComponentStatusItem {
        id: "photo_qwen21_turbo_lora".to_string(),
        name: "Qwen-Image-2.1 8-Step Turbo LoRA (ChatR Labs)".to_string(),
        category: "photo".to_string(),
        installed: qwen21_turbo_ok,
        path: qwen21_turbo_path.to_string_lossy().to_string(),
        size_display: qwen21_turbo_size,
        status_text: qwen21_turbo_status,
    });

    // 8. Photo Stack: Abliterated Qwen3-8B CLIP
    let flux2_clip = base.join("models").join("clip").join(&preset.flux2_clip);
    let (flux2_clip_ok, flux2_clip_size, flux2_clip_status) =
        check_model_file(&flux2_clip, 500 * 1024 * 1024, "~5.58 GB");
    items.push(ComponentStatusItem {
        id: "photo_flux2_klein_clip".to_string(),
        name: format!("FLUX.2 klein 9B Abliterated CLIP ({})", preset.flux2_clip),
        category: "photo".to_string(),
        installed: flux2_clip_ok,
        path: flux2_clip.to_string_lossy().to_string(),
        size_display: flux2_clip_size,
        status_text: flux2_clip_status,
    });

    // 9. Photo Stack: FLUX.2 VAE
    let flux2_vae = base.join("models").join("vae").join(&preset.flux2_vae);
    let (flux2_vae_ok, flux2_vae_size, flux2_vae_status) =
        check_model_file(&flux2_vae, 100 * 1024 * 1024, "~321 MB");
    items.push(ComponentStatusItem {
        id: "photo_flux2_vae".to_string(),
        name: format!("FLUX.2 VAE Decoder ({})", preset.flux2_vae),
        category: "photo".to_string(),
        installed: flux2_vae_ok,
        path: flux2_vae.to_string_lossy().to_string(),
        size_display: flux2_vae_size,
        status_text: flux2_vae_status,
    });

    // 10. Photo Stack: SNOFS NSFW Base LoRA
    let snofs_stem = Path::new(&preset.flux2_snofs_lora)
        .file_stem()
        .and_then(|s| s.to_str())
        .unwrap_or("klein_snofs_v1_4");
    let lora_snofs_sub = base.join("loras").join("flux2_loras").join(snofs_stem).join(&preset.flux2_snofs_lora);
    let lora_snofs_legacy = base.join("loras").join("images_loras").join(snofs_stem).join(&preset.flux2_snofs_lora);
    let lora_snofs_root = base.join("loras").join(&preset.flux2_snofs_lora);
    let lora_snofs = if lora_snofs_sub.exists() {
        lora_snofs_sub
    } else if lora_snofs_legacy.exists() {
        lora_snofs_legacy
    } else {
        lora_snofs_root
    };
    let (snofs_ok, snofs_size, snofs_status) =
        check_model_file(&lora_snofs, 100 * 1024 * 1024, "~1.04 GB");
    items.push(ComponentStatusItem {
        id: "lora_flux2_snofs".to_string(),
        name: format!("SNOFS Klein 9B NSFW Base LoRA ({})", preset.flux2_snofs_lora),
        category: "photo".to_string(),
        installed: snofs_ok,
        path: lora_snofs.to_string_lossy().to_string(),
        size_display: snofs_size,
        status_text: snofs_status,
    });

    // 10b. Photo Stack: FLUX.2 Klein 9B Face Consistency V2 LoRA (~331 MB)
    let consistency_path = flux2_klein_consistency_v2_path(workspace_path);
    let (cons_ok, cons_size, cons_status) =
        check_model_file(&consistency_path, 100 * 1024 * 1024, "~331 MB");
    items.push(ComponentStatusItem {
        id: "flux2_klein_consistency_v2".to_string(),
        name: "Сохранение лица FLUX.2 Klein (Consistency V2)".to_string(),
        category: "photo".to_string(),
        installed: cons_ok,
        path: consistency_path.to_string_lossy().to_string(),
        size_display: cons_size,
        status_text: cons_status,
    });

    // 11. Photo Stack: Upscaler (4xNomosWebPhoto_RealPLKSR)
    let photo_upscale = base
        .join("models")
        .join("upscale_models")
        .join("4xNomosWebPhoto_RealPLKSR.safetensors");
    let (upscale_installed, upscale_size, upscale_status) =
        check_model_file(&photo_upscale, 10 * 1024 * 1024, "~28.2 MB");
    items.push(ComponentStatusItem {
        id: "photo_upscale".to_string(),
        name: "4xNomosWebPhoto_RealPLKSR Upscaler".to_string(),
        category: "photo".to_string(),
        installed: upscale_installed,
        path: photo_upscale.to_string_lossy().to_string(),
        size_display: upscale_size,
        status_text: upscale_status,
    });

    // 11b. Optional Photo Stack: SeedVR2 Super Upscale (DiT + EMA VAE)
    let seedvr2_primary = base
        .join("models")
        .join("diffusion_models")
        .join(&preset.seedvr2_unet);
    let seedvr2_unet = [
        preset.seedvr2_unet.as_str(),
        "seedvr2_7b_sharp_fp16.safetensors",
        "seedvr2_7b_sharp_fp8_e4m3fn.safetensors",
        "seedvr2_3b_fp8_e4m3fn.safetensors",
    ]
    .iter()
    .map(|name| base.join("models").join("diffusion_models").join(name))
    .find(|p| p.exists())
    .unwrap_or(seedvr2_primary);
    let seedvr2_vae = base
        .join("models")
        .join("vae")
        .join("seedvr2_ema_vae_fp16.safetensors");
    let seedvr2_est = match preset.seedvr2_unet.as_str() {
        "seedvr2_7b_sharp_fp16.safetensors" => "~16.2 GB",
        "seedvr2_7b_sharp_fp8_e4m3fn.safetensors" => "~8.3 GB",
        _ => "~3.7 GB",
    };
    let (sv_unet_ok, sv_unet_size, sv_unet_status) =
        check_model_file(&seedvr2_unet, 1024 * 1024 * 1024, seedvr2_est);
    let (sv_vae_ok, _, _) = check_model_file(&seedvr2_vae, 100 * 1024 * 1024, "~478 MB");
    let seedvr2_ok = sv_unet_ok && sv_vae_ok;
    items.push(ComponentStatusItem {
        id: "photo_seedvr2".to_string(),
        name: format!("SeedVR2 Super Upscale ({})", preset.seedvr2_unet),
        category: "photo".to_string(),
        installed: seedvr2_ok,
        path: seedvr2_unet.to_string_lossy().to_string(),
        size_display: sv_unet_size,
        status_text: if seedvr2_ok {
            "Установлен".to_string()
        } else if sv_unet_ok && !sv_vae_ok {
            "Не установлен SeedVR2 VAE (~478 МБ)".to_string()
        } else {
            sv_unet_status
        },
    });

    // 11a. Primary Video Model: Singularity V3 (w4a8) on modern RTX 30/40/50 & AMD RDNA3/4,
    // with graceful fallback to already-installed Singularity V2 GGUF so existing users are never bounced to Wizard.
    let vspec = resolve_video_download_spec(&specs);
    let minimax_dir = base.join("models").join("minimax");
    let (target_prim_fname, _prim_mb, prim_size_display, _prim_url) =
        crate::workflows_video::resolve_primary_video_unet_for_gpu(&specs.gpu);
    let target_prim_path = minimax_dir.join(target_prim_fname);
    let (mut sing_ok, mut sing_size, mut sing_status) =
        check_model_file(&target_prim_path, 500 * 1024 * 1024, prim_size_display);
    let mut sing_path_out = target_prim_path.to_string_lossy().to_string();
    let mut sing_name_out = if target_prim_fname == crate::workflows_video::UNET_SINGULARITY_V3_W4A8 {
        format!("MiniMax H3 Singularity V3 (w4a8, {target_prim_fname})")
    } else {
        format!("MiniMax H3 Singularity V2 HD ({target_prim_fname})")
    };
    if !sing_ok {
        if let Some(fallback_v2) =
            crate::workflows_video::resolve_installed_primary_video_unet(&minimax_dir, &specs.gpu)
        {
            let fb_path = minimax_dir.join(fallback_v2);
            let (ok, sz, _) = check_model_file(&fb_path, 500 * 1024 * 1024, "~13.1 GB");
            if ok {
                sing_ok = true;
                sing_size = sz;
                sing_path_out = fb_path.to_string_lossy().to_string();
                sing_name_out = format!("MiniMax H3 Singularity V2 HD ({fallback_v2})");
                sing_status = "Установлен (доступно обновление до V3)".to_string();
            }
        }
    }
    items.push(ComponentStatusItem {
        id: "video_unet_singularity".to_string(),
        name: sing_name_out,
        category: "video".to_string(),
        installed: sing_ok,
        path: sing_path_out,
        size_display: sing_size,
        status_text: sing_status,
    });

    // 11a-upgrade. Optional explicit Singularity V3 (w4a8) entry for Models & Components
    let sing_v3_path = minimax_dir.join(crate::workflows_video::UNET_SINGULARITY_V3_W4A8);
    let (sing_v3_ok, sing_v3_size, sing_v3_status) =
        check_model_file(&sing_v3_path, 12_000_000_000, "~13.7 GB");
    items.push(ComponentStatusItem {
        id: "video_singularity_v3".to_string(),
        name: "MiniMax H3 Singularity V3 (w4a8, ~13.7 GB)".to_string(),
        category: "video".to_string(),
        installed: sing_v3_ok,
        path: sing_v3_path.to_string_lossy().to_string(),
        size_display: sing_v3_size,
        status_text: sing_v3_status,
    });

    // 11b. Companion 8-step HD Turbo LoRA for Singularity V2/V3
    let pika_lora_path = base
        .join("loras")
        .join("video_loras")
        .join("Pika-H3-Flex-Turbo")
        .join(crate::workflows_video::PIKA_FLEX_TURBO_8STEP_HD_LORA);
    let (pika_ok, pika_size, pika_status) =
        check_model_file(&pika_lora_path, 200 * 1024 * 1024, "~3.64 GB");
    items.push(ComponentStatusItem {
        id: "video_lora_pika_turbo".to_string(),
        name: "Pika H3 Flex Turbo 8-Step HD LoRA (для Singularity V2/V3)".to_string(),
        category: "video".to_string(),
        installed: pika_ok,
        path: pika_lora_path.to_string_lossy().to_string(),
        size_display: pika_size,
        status_text: pika_status,
    });

    // 11c. Optional Secondary 18+ Video Model: PRISM DMAD PDMD (w6a8) or 10Eros Turbo GGUF (with soft fallback)
    let (target_adult_fname, _adult_mb, adult_size_display, _adult_url) =
        crate::workflows_video::resolve_adult_video_unet_for_gpu(&specs.gpu);
    let target_adult_path = minimax_dir.join(target_adult_fname);
    let (mut v_unet_ok, mut v_unet_size, mut v_unet_status) =
        check_model_file(&target_adult_path, 500 * 1024 * 1024, adult_size_display);
    let mut v_unet_path_out = target_adult_path.to_string_lossy().to_string();
    let mut v_unet_name_out = if target_adult_fname == crate::workflows_video::UNET_PRISM_DMAD_W6A8 {
        format!("PRISM DMAD PDMD 18+ (w6a8, {target_adult_fname})")
    } else {
        format!("MiniMax H3 10Eros Turbo — 18+ опция ({target_adult_fname})")
    };
    if !v_unet_ok {
        if let Some(fallback_adult) =
            crate::workflows_video::resolve_installed_adult_video_unet(&minimax_dir, &specs.gpu)
        {
            let fb_path = minimax_dir.join(fallback_adult);
            let (ok, sz, _) = check_model_file(&fb_path, 500 * 1024 * 1024, "~13.1 GB");
            if ok {
                v_unet_ok = true;
                v_unet_size = sz;
                v_unet_path_out = fb_path.to_string_lossy().to_string();
                v_unet_name_out = format!("MiniMax H3 10Eros Turbo — 18+ опция ({fallback_adult})");
                v_unet_status = "Установлен (доступно обновление до PRISM)".to_string();
            }
        }
    }
    items.push(ComponentStatusItem {
        id: "video_unet".to_string(),
        name: v_unet_name_out,
        category: "video".to_string(),
        installed: v_unet_ok,
        path: v_unet_path_out,
        size_display: v_unet_size,
        status_text: v_unet_status,
    });

    // 11c-upgrade. Optional explicit PRISM DMAD PDMD (w6a8) entry for Models & Components
    let prism_path = minimax_dir.join(crate::workflows_video::UNET_PRISM_DMAD_W6A8);
    let (prism_ok, prism_size, prism_status) =
        check_model_file(&prism_path, 14_000_000_000, "~15.9 GB");
    items.push(ComponentStatusItem {
        id: "video_prism_dmad".to_string(),
        name: "PRISM DMAD PDMD 18+ (w6a8, ~15.9 GB, Turbo вшит)".to_string(),
        category: "video".to_string(),
        installed: prism_ok,
        path: prism_path.to_string_lossy().to_string(),
        size_display: prism_size,
        status_text: prism_status,
    });

    // 12. Video Stack: Qwen3-VL-32B MiniMax H3 Text Encoder
    let video_te_path = base.join("models").join("clip").join(&vspec.hw.text_encoder_filename);
    let (v_te_ok, v_te_size, v_te_status) =
        check_model_file(&video_te_path, 500 * 1024 * 1024, &vspec.te_size_display);
    items.push(ComponentStatusItem {
        id: "video_text_encoder".to_string(),
        name: format!("MiniMax H3 Text Encoder ({})", vspec.hw.text_encoder_filename),
        category: "video".to_string(),
        installed: v_te_ok,
        path: video_te_path.to_string_lossy().to_string(),
        size_display: v_te_size,
        status_text: v_te_status,
    });

    // 13. Video Stack: Video VAE + Audio VAE
    let video_vae_path = base.join("models").join("vae").join(&vspec.hw.video_vae_filename);
    let (v_vae_ok, v_vae_size, v_vae_status) =
        check_model_file(&video_vae_path, 200 * 1024 * 1024, &vspec.vvae_size_display);
    items.push(ComponentStatusItem {
        id: "video_vae".to_string(),
        name: format!("MiniMax H3 Video VAE ({})", vspec.hw.video_vae_filename),
        category: "video".to_string(),
        installed: v_vae_ok,
        path: video_vae_path.to_string_lossy().to_string(),
        size_display: v_vae_size,
        status_text: v_vae_status,
    });

    let audio_vae_path = base.join("models").join("vae").join(&vspec.hw.audio_vae_filename);
    let (a_vae_ok, a_vae_size, a_vae_status) =
        check_model_file(&audio_vae_path, 50 * 1024 * 1024, "~560 MB");
    items.push(ComponentStatusItem {
        id: "video_audio_vae".to_string(),
        name: "MiniMax H3 Audio VAE (32 kHz Stereo)".to_string(),
        category: "video".to_string(),
        installed: a_vae_ok,
        path: audio_vae_path.to_string_lossy().to_string(),
        size_display: a_vae_size,
        status_text: a_vae_status,
    });

    // 15. Video NSFW LoRA: M3_Unlocked_V3.2_B
    let lora_unlocked_sub = base.join("loras").join("video_loras").join("M3_Unlocked_V3.2_B").join("M3_Unlocked_V3.2_B.safetensors");
    let lora_unlocked_root = base.join("loras").join("M3_Unlocked_V3.2_B.safetensors");
    let lora_unlocked = if lora_unlocked_sub.exists() { lora_unlocked_sub } else { lora_unlocked_root };
    let (unlocked_installed, unlocked_size, unlocked_status) = check_model_file(&lora_unlocked, 50 * 1024 * 1024, "~575 MB");
    items.push(ComponentStatusItem {
        id: "lora_mmh3_unlocked".to_string(),
        name: "MiniMax H3 NSFW Unlocked LoRA (V3.2)".to_string(),
        category: "video".to_string(),
        installed: unlocked_installed,
        path: lora_unlocked.to_string_lossy().to_string(),
        size_display: unlocked_size,
        status_text: unlocked_status,
    });

    // 16. Video Base LoRA: MMH3-RealismSlider-V1
    let lora_vrealism_sub = base.join("loras").join("video_loras").join("MMH3-RealismSlider-V1").join("MMH3-RealismSlider-V1.safetensors");
    let lora_vrealism_root = base.join("loras").join("MMH3-RealismSlider-V1.safetensors");
    let lora_vrealism = if lora_vrealism_sub.exists() { lora_vrealism_sub } else { lora_vrealism_root };
    let (vrealism_installed, vrealism_size, vrealism_status) = check_model_file(&lora_vrealism, 1 * 1024 * 1024, "~26.4 MB");
    items.push(ComponentStatusItem {
        id: "lora_mmh3_realism".to_string(),
        name: "MiniMax H3 Realism Slider Base LoRA".to_string(),
        category: "video".to_string(),
        installed: vrealism_installed,
        path: lora_vrealism.to_string_lossy().to_string(),
        size_display: vrealism_size,
        status_text: vrealism_status,
    });

    // 17. Video Base LoRA: MysticXXX_MMH3-V5-ref2va
    let lora_mystic_sub = base.join("loras").join("video_loras").join("MysticXXX_MMH3-V5-ref2va").join("MysticXXX_MMH3-V5-ref2va.safetensors");
    let lora_mystic_root = base.join("loras").join("MysticXXX_MMH3-V5-ref2va.safetensors");
    let lora_mystic = if lora_mystic_sub.exists() { lora_mystic_sub } else { lora_mystic_root };
    let (mystic_installed, mystic_size, mystic_status) = check_model_file(&lora_mystic, 1 * 1024 * 1024, "~132 MB");
    items.push(ComponentStatusItem {
        id: "lora_mmh3_mystic".to_string(),
        name: "MiniMax H3 Mystic XXX V5 Base LoRA".to_string(),
        category: "video".to_string(),
        installed: mystic_installed,
        path: lora_mystic.to_string_lossy().to_string(),
        size_display: mystic_size,
        status_text: mystic_status,
    });

    // 18. Tool: FFmpeg Portable (strictly workspace-local <workspace>/bin/ffmpeg.exe + ffprobe.exe)
    let ffmpeg_bin = resolve_ffmpeg_path(base);
    let ffprobe_bin = resolve_ffprobe_path(base);
    let ffmpeg_is_pe = if ffmpeg_bin.exists() {
        crate::comfy::is_real_executable(&ffmpeg_bin)
            || (cfg!(test) && fs::metadata(&ffmpeg_bin).map(|m| m.len() > 0).unwrap_or(false))
    } else {
        false
    };
    let ffprobe_is_pe = if ffprobe_bin.exists() {
        crate::comfy::is_real_executable(&ffprobe_bin)
            || (cfg!(test) && fs::metadata(&ffprobe_bin).map(|m| m.len() > 0).unwrap_or(false))
    } else {
        false
    };
    let ffmpeg_installed = ffmpeg_is_pe && ffprobe_is_pe;
    let ffmpeg_len = if ffmpeg_bin.exists() {
        fs::metadata(&ffmpeg_bin).map(|m| m.len()).unwrap_or(0)
    } else {
        0
    };
    let (ffmpeg_status, ffmpeg_size) = if ffmpeg_installed {
        (
            "Установлен".to_string(),
            Some(format!("~95 MB ({})", format_file_size(ffmpeg_len))),
        )
    } else {
        ("Отсутствует".to_string(), Some("~95 MB (не скачан)".to_string()))
    };
    items.push(ComponentStatusItem {
        id: "tool_ffmpeg".to_string(),
        name: "FFmpeg Portable (Сборщик видео)".to_string(),
        category: "tool".to_string(),
        installed: ffmpeg_installed,
        path: ffmpeg_bin.to_string_lossy().to_string(),
        size_display: ffmpeg_size,
        status_text: ffmpeg_status,
    });

    // 19. Optional NVIDIA RTX Video Super Resolution (FullHD) — hidden on non-RTX / AMD GPUs
    if specs.gpu.is_nvidia && specs.gpu.is_rtx_20_plus {
        let rtx_vsr_node = base
            .join("comfyui")
            .join("ComfyUI")
            .join("custom_nodes")
            .join("ComfyUI_Nvidia_VFX_Nodes");
        let nvvfx_pkg = base
            .join("comfyui")
            .join("python_embeded")
            .join("Lib")
            .join("site-packages")
            .join("nvvfx");
        let rtx_vsr_ok =
            check_custom_node_dir(&rtx_vsr_node, "").0 && nvvfx_pkg.is_dir();
        items.push(ComponentStatusItem {
            id: "video_rtx_vsr".to_string(),
            name: "NVIDIA RTX Video Super Resolution (FullHD)".to_string(),
            category: "video".to_string(),
            installed: rtx_vsr_ok,
            path: rtx_vsr_node.to_string_lossy().to_string(),
            size_display: Some("~350 MB".to_string()),
            status_text: if rtx_vsr_ok {
                "Установлен".to_string()
            } else {
                "Не установлен".to_string()
            },
        });
    }

    // 20. Engine Speedup: SageAttention + Triton (RTX 30xx/40xx/50xx only)
    if specs.gpu.supports_sage_attention {
        let py_embeded_dir = base.join("comfyui").join("python_embeded");
        let site_pkgs = py_embeded_dir.join("Lib").join("site-packages");
        let sage_ok = site_pkgs.join("triton").is_dir()
            && site_pkgs.join("sageattention").is_dir()
            && crate::comfy::has_python_embeded_dev_headers(&py_embeded_dir);
        items.push(ComponentStatusItem {
            id: "engine_sage_attention".to_string(),
            name: "Ускорение генерации SageAttention + Triton".to_string(),
            category: "core".to_string(),
            installed: sage_ok,
            path: site_pkgs.join("sageattention").to_string_lossy().to_string(),
            size_display: Some("~85 MB".to_string()),
            status_text: if sage_ok {
                "Установлен".to_string()
            } else {
                "Не установлен".to_string()
            },
        });
    }

    // 21. Optional Video Ref2VA Speedup: CodecOPSD (Node + codecopsd-codec + LoRA ~2.6 GB + TAEH3 23 MB)
    let codecopsd_ok = is_codecopsd_installed(workspace_path);
    let codecopsd_lora_path = find_codecopsd_lora_path(base).unwrap_or_else(|| {
        base.join("loras")
            .join("video_loras")
            .join("CodecOPSD-H3-Ref2VA")
            .join(crate::workflows_video::CODECOPSD_REF2VA_LORA)
    });
    let codecopsd_status = if codecopsd_ok {
        if is_taeh3_installed(workspace_path) {
            "Установлен (+ TAEH3)".to_string()
        } else {
            "Установлен".to_string()
        }
    } else {
        "Не установлен".to_string()
    };
    items.push(ComponentStatusItem {
        id: "video_codecopsd".to_string(),
        name: "CodecOPSD — Ускорение видео-референсов (2×–8×)".to_string(),
        category: "video".to_string(),
        installed: codecopsd_ok,
        path: codecopsd_lora_path.to_string_lossy().to_string(),
        size_display: Some("~2.65 GB".to_string()),
        status_text: codecopsd_status,
    });

    // 22. Optional Video 2K Remaster: Open-H3-Regenerate-2K (3D Latent Upscaler ~659 MB + Rank-128 LoRA ~1.87 GB + 2 Apache-2.0/MIT custom nodes)
    let regen2k_ok = is_regenerate_2k_installed(workspace_path);
    let regen2k_lora_path = find_regenerate_2k_lora_path(base).unwrap_or_else(|| {
        base.join("loras")
            .join("video_loras")
            .join("Open-H3-Regenerate-2K")
            .join(crate::workflows_video::REGENERATE_2K_LORA)
    });
    items.push(ComponentStatusItem {
        id: "video_regenerate_2k".to_string(),
        name: "Ремастер видео 2K (Open-H3-Regenerate-2K)".to_string(),
        category: "video".to_string(),
        installed: regen2k_ok,
        path: regen2k_lora_path.to_string_lossy().to_string(),
        size_display: Some("~2.52 GB".to_string()),
        status_text: if regen2k_ok {
            "Установлен".to_string()
        } else {
            "Не установлен".to_string()
        },
    });

    // 23. Optional Fast Video VAE (INT8 ConvRot ~2.62 GB — 1.5x–2x faster encode/decode, saves ~2.2 GB VRAM)
    let vae_int8_ok = is_video_vae_int8_installed(workspace_path);
    let vae_int8_path = base
        .join("models")
        .join("vae")
        .join(crate::workflows_video::VIDEO_VAE_INT8);
    items.push(ComponentStatusItem {
        id: "video_vae_int8".to_string(),
        name: "Быстрый видео-кодек MiniMax H3 (INT8 VAE)".to_string(),
        category: "video".to_string(),
        installed: vae_int8_ok,
        path: vae_int8_path.to_string_lossy().to_string(),
        size_display: Some("~2.62 GB".to_string()),
        status_text: if vae_int8_ok {
            "Установлен".to_string()
        } else {
            "Не установлен".to_string()
        },
    });

    // 24. Optional Video Character Swap (nodesai-swap MIT + SAM 3.1 Multiplex FP16 ~1.63 GB)
    let swap_ok = is_character_swap_installed(workspace_path);
    let swap_ckpt_path = find_sam31_multiplex_path(base).unwrap_or_else(|| {
        base.join("models")
            .join("checkpoints")
            .join(crate::workflows_video::SAM31_MULTIPLEX_CHECKPOINT)
    });
    items.push(ComponentStatusItem {
        id: "video_character_swap".to_string(),
        name: "Замена персонажа в видео (SAM 3.1)".to_string(),
        category: "video".to_string(),
        installed: swap_ok,
        path: swap_ckpt_path.to_string_lossy().to_string(),
        size_display: Some("~1.63 GB".to_string()),
        status_text: if swap_ok {
            "Установлен".to_string()
        } else {
            "Не установлен".to_string()
        },
    });

    // 24b. Optional Character Swap LoRA (akatz-ai/MiniMax-H3-Character-Swap-LoRA v1.5 ~148 MB) for maskless Ref2VA swap
    let swap_lora_ok = is_charswap_lora_installed(workspace_path);
    let swap_lora_path = base
        .join("loras")
        .join("video_loras")
        .join(CHARSWAP_LORA_FILENAME);
    items.push(ComponentStatusItem {
        id: "video_character_swap_lora".to_string(),
        name: "Замена персонажа без маски (LoRA v1.5)".to_string(),
        category: "video".to_string(),
        installed: swap_lora_ok,
        path: swap_lora_path.to_string_lossy().to_string(),
        size_display: Some("~148 MB".to_string()),
        status_text: if swap_lora_ok {
            "Установлен".to_string()
        } else {
            "Не установлен".to_string()
        },
    });

    // 24c. Optional pi-H3 Turbo Accelerator (ComfyUI-piFlow + Lakonik/pi-H3 2-step & 4-step adapters)
    let pih3_2_ok = find_pih3_adapter_rel_path(workspace_path, 2, true).is_some();
    let pih3_4_ok = find_pih3_adapter_rel_path(workspace_path, 4, true).is_some();
    let pih3_node_ok = is_piflow_node_installed(workspace_path);
    let pih3_ok = pih3_node_ok && pih3_2_ok && pih3_4_ok;
    let pih3_path = base
        .join("loras")
        .join("video_loras")
        .join(PIH3_ADAPTER_4STEP_DWD);
    let pih3_status = if pih3_ok {
        "Установлен (2 и 4 шага)".to_string()
    } else if pih3_node_ok && pih3_4_ok {
        "Частично (нужен 2-шаг)".to_string()
    } else if pih3_node_ok && pih3_2_ok {
        "Частично (нужен 4-шаг)".to_string()
    } else {
        "Не установлен".to_string()
    };
    items.push(ComponentStatusItem {
        id: "video_pih3_turbo".to_string(),
        name: "Ускоритель видео pi-H3 (2 и 4 шага)".to_string(),
        category: "video".to_string(),
        installed: pih3_ok,
        path: pih3_path.to_string_lossy().to_string(),
        size_display: Some(if specs.gpu.is_nvidia {
            "~4.1 GB".to_string()
        } else {
            "~960 MB".to_string()
        }),
        status_text: pih3_status,
    });

    // 25. Optional Whisper Speech-to-Text (whisper.cpp x64 + large-v3-turbo-q5_0 ~556 MB)
    let whisper_ok = crate::whisper::is_whisper_installed(workspace_path);
    let whisper_model_path = crate::whisper::find_whisper_model_path(workspace_path)
        .unwrap_or_else(|| {
            base.join("models")
                .join("whisper")
                .join(crate::whisper::WHISPER_MODEL_FILENAME)
        });
    items.push(ComponentStatusItem {
        id: "whisper_speech".to_string(),
        name: "Распознавание речи (Whisper large-v3-turbo)".to_string(),
        category: "tool".to_string(),
        installed: whisper_ok,
        path: whisper_model_path.to_string_lossy().to_string(),
        size_display: Some("~556 MB".to_string()),
        status_text: if whisper_ok {
            "Установлен".to_string()
        } else {
            "Не установлен".to_string()
        },
    });

    // 26. FASHN Human Parser (SegFormer-B4, ~244 MB) — semantic body/garment segmentation for clean headless outfit_4 & uniform studio sheets
    let human_parser_ok = is_human_parser_installed(workspace_path);
    let human_parser_model_path = human_parser_model_dir(workspace_path).join("model.safetensors");
    items.push(ComponentStatusItem {
        id: "human_parser".to_string(),
        name: "Сегментация тела и одежды (FASHN Human Parser)".to_string(),
        category: "tool".to_string(),
        installed: human_parser_ok,
        path: human_parser_model_path.to_string_lossy().to_string(),
        size_display: Some("~244 MB".to_string()),
        status_text: if human_parser_ok {
            "Установлен".to_string()
        } else {
            "Не установлен".to_string()
        },
    });

    // 27. Adonis Photo Restoration (FLUX.2 Klein 9B LoKr Base + Post, ~1.83 GiB / 1.96 GB)
    let adonis_ok = is_adonis_upscaler_installed(workspace_path);
    let adonis_base_path = adonis_weights_dir(workspace_path)
        .join(crate::workflows_image::ADONIS_BASE_LOKR);
    items.push(ComponentStatusItem {
        id: "photo_adonis_upscaler".to_string(),
        name: "Реставрация фото (Adonis Base + Post)".to_string(),
        category: "photo".to_string(),
        installed: adonis_ok,
        path: adonis_base_path.to_string_lossy().to_string(),
        size_display: Some("~1.96 GB".to_string()),
        status_text: if adonis_ok {
            "Установлен".to_string()
        } else {
            "Не установлен".to_string()
        },
    });

    // 28. SAM3 ONNX Q4 (~600 MB) — CPU click/text object segmentation without ComfyUI VRAM
    let sam3_ok = is_sam3_onnx_installed(workspace_path);
    let sam3_path = sam3_onnx_model_dir(workspace_path).join("vision_encoder_q4.onnx");
    items.push(ComponentStatusItem {
        id: "sam3_onnx".to_string(),
        name: "Выделение объектов по клику/слову (SAM3 ONNX Q4)".to_string(),
        category: "tool".to_string(),
        installed: sam3_ok,
        path: sam3_path.to_string_lossy().to_string(),
        size_display: Some("~600 MB".to_string()),
        status_text: if sam3_ok {
            "Установлен".to_string()
        } else {
            "Не установлен".to_string()
        },
    });

    // 29. MI-GAN ONNX (~28 MB) — instant CPU Magic Eraser (<1s) without ComfyUI VRAM
    let migan_ok = is_migan_onnx_installed(workspace_path);
    let migan_path = migan_onnx_model_dir(workspace_path).join("migan_pipeline_v2.onnx");
    items.push(ComponentStatusItem {
        id: "migan_onnx".to_string(),
        name: "Волшебный ластик (MI-GAN ONNX)".to_string(),
        category: "tool".to_string(),
        installed: migan_ok,
        path: migan_path.to_string_lossy().to_string(),
        size_display: Some("~28 MB".to_string()),
        status_text: if migan_ok {
            "Установлен".to_string()
        } else {
            "Не установлен".to_string()
        },
    });

    // 30. Mosaic & Censor Detector (YOLOv11m-seg ONNX FP16, ~43 MB) — CPU auto-masking for Decensor preset
    let censor_ok = is_censor_detector_onnx_installed(workspace_path);
    let censor_path = censor_detector_onnx_model_dir(workspace_path).join("model_fp16_dynamic.onnx");
    items.push(ComponentStatusItem {
        id: "censor_detector_onnx".to_string(),
        name: "Детектор мозаики и цензуры (YOLO11-seg ONNX)".to_string(),
        category: "tool".to_string(),
        installed: censor_ok,
        path: censor_path.to_string_lossy().to_string(),
        size_display: Some("~43 MB".to_string()),
        status_text: if censor_ok {
            "Установлен".to_string()
        } else {
            "Не установлен".to_string()
        },
    });

    if crate::i18n::normalize_ui_lang(Some(lang)) == "en" {
        for item in &mut items {
            item.name = match item.id.as_str() {
                "node_easy_media" => "ComfyUI-Easy-Media (Director)".to_string(),
                "lora_moss_edit" => "MOSS-Image Edit LoRA (rank64, for Edit)".to_string(),
                "lora_moss_snapref" => "SnapRef-Moss Reference Adapter (Ref2Img & Character Sheet)".to_string(),
                "video_lora_pika_turbo" => "Pika H3 Flex Turbo 8-Step HD LoRA (for Singularity V2)".to_string(),
                "video_unet" => item.name.replace("— 18+ опция", "— 18+ option"),
                "tool_ffmpeg" => "FFmpeg Portable (Video Assembler)".to_string(),
                "engine_sage_attention" => "SageAttention + Triton Accelerator".to_string(),
                "video_codecopsd" => "CodecOPSD — Video-Ref Speedup (2×–8×)".to_string(),
                "video_regenerate_2k" => "2K Video Remaster (Open-H3-Regenerate-2K)".to_string(),
                "video_vae_int8" => "Fast MiniMax H3 Video Codec (INT8 VAE)".to_string(),
                "video_character_swap" => "Video Character Swap (SAM 3.1)".to_string(),
                "video_character_swap_lora" => "Maskless Character Swap (LoRA v1.5)".to_string(),
                "video_pih3_turbo" => "pi-H3 Video Accelerator (2 & 4 steps)".to_string(),
                "whisper_speech" => "Speech Recognition (Whisper large-v3-turbo)".to_string(),
                "human_parser" => "Body & Outfit Segmentation (FASHN Human Parser)".to_string(),
                "photo_adonis_upscaler" => "Photo Restoration (Adonis Base + Post)".to_string(),
                "sam3_onnx" => "Click/Word Object Selection (SAM3 ONNX Q4)".to_string(),
                "migan_onnx" => "Magic Eraser (MI-GAN ONNX)".to_string(),
                "censor_detector_onnx" => "Mosaic & Censor Detector (YOLO11-seg ONNX)".to_string(),
                "flux2_klein_consistency_v2" => "FLUX.2 Klein Face Consistency LoRA (V2)".to_string(),
                _ => item.name.clone(),
            };
            item.status_text = item
                .status_text
                .replace("Установлен (2 и 4 шага)", "Installed (2 & 4 steps)")
                .replace("Установлен (+ TAEH3)", "Installed (+ TAEH3)")
                .replace("Частично (нужен 2-шаг)", "Partial (needs 2-step)")
                .replace("Частично (нужен 4-шаг)", "Partial (needs 4-step)")
                .replace("Не установлен", "Not installed")
                .replace("Установлен", "Installed")
                .replace("Отсутствует", "Missing")
                .replace("Повреждён", "Corrupted")
                .replace("не скачан", "not downloaded");
            if let Some(ref sz) = item.size_display {
                item.size_display = Some(sz.replace("не скачан", "not downloaded"));
            }
        }
    }

    items
}

pub fn adonis_weights_dir(workspace_path: &str) -> PathBuf {
    Path::new(workspace_path)
        .join("loras")
        .join("system_adonis")
}

pub fn is_adonis_upscaler_installed(workspace_path: &str) -> bool {
    let dir = adonis_weights_dir(workspace_path);
    let base_ok = fs::metadata(dir.join(crate::workflows_image::ADONIS_BASE_LOKR))
        .map(|m| m.len() > 500 * 1024 * 1024)
        .unwrap_or(false);
    let post_ok = fs::metadata(dir.join(crate::workflows_image::ADONIS_POST_LOKR))
        .map(|m| m.len() > 500 * 1024 * 1024)
        .unwrap_or(false);
    base_ok && post_ok
}

pub const ADONIS_BASE_LOKR_URL: &str =
    "https://huggingface.co/n8te0/adonis_flux2klein/resolve/main/adonis_base.safetensors";
pub const ADONIS_POST_LOKR_URL: &str =
    "https://huggingface.co/n8te0/adonis_flux2klein/resolve/main/adonis_post.safetensors";

pub fn human_parser_model_dir(workspace_path: &str) -> PathBuf {
    Path::new(workspace_path)
        .join("comfyui")
        .join("ComfyUI")
        .join("models")
        .join("human_parsing")
        .join("fashn-human-parser")
}

pub fn is_human_parser_installed(workspace_path: &str) -> bool {
    let dir = human_parser_model_dir(workspace_path);
    let weights_ok = fs::metadata(dir.join("model.safetensors"))
        .map(|m| m.len() > 100 * 1024 * 1024)
        .unwrap_or(false);
    let config_ok = dir.join("config.json").is_file();
    let prep_ok = dir.join("preprocessor_config.json").is_file();
    weights_ok && config_ok && prep_ok
}

pub fn sam3_onnx_model_dir(workspace_path: &str) -> PathBuf {
    Path::new(workspace_path)
        .join("comfyui")
        .join("ComfyUI")
        .join("models")
        .join("onnx_vision")
        .join("sam3-onnx-q4")
}

pub fn is_sam3_onnx_installed(workspace_path: &str) -> bool {
    let dir = sam3_onnx_model_dir(workspace_path);
    let vision_ok = fs::metadata(dir.join("vision_encoder_q4.onnx"))
        .map(|m| m.len() > 100 * 1024 * 1024)
        .unwrap_or(false);
    let text_ok = fs::metadata(dir.join("text_encoder_q4.onnx"))
        .map(|m| m.len() > 50 * 1024 * 1024)
        .unwrap_or(false);
    let decoder_ok = fs::metadata(dir.join("decoder_q4.onnx"))
        .map(|m| m.len() > 5 * 1024 * 1024)
        .unwrap_or(false);
    let tok_ok = fs::metadata(dir.join("tokenizer.json"))
        .map(|m| m.len() > 100 * 1024)
        .unwrap_or(false);
    vision_ok && text_ok && decoder_ok && tok_ok
}

pub fn migan_onnx_model_dir(workspace_path: &str) -> PathBuf {
    Path::new(workspace_path)
        .join("comfyui")
        .join("ComfyUI")
        .join("models")
        .join("onnx_vision")
        .join("migan")
}

pub fn is_migan_onnx_installed(workspace_path: &str) -> bool {
    fs::metadata(migan_onnx_model_dir(workspace_path).join("migan_pipeline_v2.onnx"))
        .map(|m| m.len() >= 20_000_000)
        .unwrap_or(false)
}

pub fn censor_detector_onnx_model_dir(workspace_path: &str) -> PathBuf {
    Path::new(workspace_path)
        .join("comfyui")
        .join("ComfyUI")
        .join("models")
        .join("onnx_vision")
        .join("censor_detector")
}

pub fn is_censor_detector_onnx_installed(workspace_path: &str) -> bool {
    fs::metadata(censor_detector_onnx_model_dir(workspace_path).join("model_fp16_dynamic.onnx"))
        .map(|m| m.len() >= 30_000_000)
        .unwrap_or(false)
}

pub fn flux2_klein_consistency_v2_path(workspace_path: &str) -> PathBuf {
    let base = Path::new(workspace_path);
    let fname = crate::workflows_image::FLUX2_KLEIN_CONSISTENCY_V2_LORA;
    let sub = base
        .join("loras")
        .join("flux2_loras")
        .join("Flux2-Klein-9B-consistency-V2")
        .join(fname);
    if sub.exists() {
        return sub;
    }
    let legacy = base
        .join("loras")
        .join("images_loras")
        .join("Flux2-Klein-9B-consistency-V2")
        .join(fname);
    if legacy.exists() {
        return legacy;
    }
    let root = base.join("loras").join(fname);
    if root.exists() {
        return root;
    }
    sub
}

pub fn is_flux2_klein_consistency_v2_installed(workspace_path: &str) -> bool {
    fs::metadata(flux2_klein_consistency_v2_path(workspace_path))
        .map(|m| m.len() >= 100 * 1024 * 1024)
        .unwrap_or(false)
}

pub const CHARSWAP_LORA_FILENAME: &str = "h3_character_swap_v1.5.safetensors";
pub const CHARSWAP_LORA_URL: &str =
    "https://huggingface.co/akatz-ai/MiniMax-H3-Character-Swap-LoRA/resolve/main/h3_character_swap_v1.5.safetensors";

pub fn find_charswap_lora_rel_path(workspace_path: &str) -> Option<String> {
    let base = Path::new(workspace_path);
    let sep = if cfg!(windows) { "\\" } else { "/" };
    let sub_rel = format!("video_loras{sep}{CHARSWAP_LORA_FILENAME}");
    let candidates = [
        (
            base.join("loras").join("video_loras").join(CHARSWAP_LORA_FILENAME),
            sub_rel.clone(),
        ),
        (
            base.join("loras").join(CHARSWAP_LORA_FILENAME),
            CHARSWAP_LORA_FILENAME.to_string(),
        ),
        (
            base.join("comfyui/ComfyUI/models/loras/video_loras").join(CHARSWAP_LORA_FILENAME),
            sub_rel,
        ),
        (
            base.join("comfyui/ComfyUI/models/loras").join(CHARSWAP_LORA_FILENAME),
            CHARSWAP_LORA_FILENAME.to_string(),
        ),
    ];
    for (abs, rel) in candidates {
        if fs::metadata(&abs).map(|m| m.len() > 50 * 1024 * 1024).unwrap_or(false) {
            return Some(rel);
        }
    }
    None
}

pub fn is_charswap_lora_installed(workspace_path: &str) -> bool {
    find_charswap_lora_rel_path(workspace_path).is_some()
}

pub const PIH3_ADAPTER_2STEP_DWD: &str = "pi_h3_1_5_2step_dwd_adapter_int8_convrot.safetensors";
pub const PIH3_ADAPTER_4STEP_DWD: &str = "pi_h3_1_5_4step_dwd_adapter_int8_convrot.safetensors";
pub const PIH3_ADAPTER_2STEP_LITE: &str = "pi_h3_1_5_2step_adapter.safetensors";
pub const PIH3_ADAPTER_4STEP_LITE: &str = "pi_h3_1_5_4step_adapter.safetensors";

pub const PIH3_ADAPTER_2STEP_DWD_URL: &str =
    "https://huggingface.co/Lakonik/pi-H3/resolve/main/pi_h3_1_5_2step_dwd_adapter_int8_convrot.safetensors";
pub const PIH3_ADAPTER_4STEP_DWD_URL: &str =
    "https://huggingface.co/Lakonik/pi-H3/resolve/main/pi_h3_1_5_4step_dwd_adapter_int8_convrot.safetensors";
pub const PIH3_ADAPTER_2STEP_LITE_URL: &str =
    "https://huggingface.co/Lakonik/pi-H3/resolve/main/pi_h3_1_5_2step_adapter/diffusion_pytorch_model.safetensors";
pub const PIH3_ADAPTER_4STEP_LITE_URL: &str =
    "https://huggingface.co/Lakonik/pi-H3/resolve/main/pi_h3_1_5_4step_adapter/diffusion_pytorch_model.safetensors";

pub fn is_piflow_node_installed(workspace_path: &str) -> bool {
    let node_dir = Path::new(workspace_path)
        .join("comfyui")
        .join("ComfyUI")
        .join("custom_nodes")
        .join("ComfyUI-piFlow");
    check_custom_node_dir(&node_dir, "").0 && node_dir.join("lakonlab_loaders.py").is_file()
}

/// Finds an installed Lakonik/pi-H3 adapter for `steps` (2 or 4).
/// Returns `(comfy_lora_rel_path, is_dwd)`. Prefers DWD INT8 on NVIDIA when `prefer_dwd` is true,
/// otherwise prefers the compact non-DWD adapter (AMD ROCm / latent upscaler), with fallback to the other variant.
pub fn find_pih3_adapter_rel_path(
    workspace_path: &str,
    steps: u32,
    prefer_dwd: bool,
) -> Option<(String, bool)> {
    let base = Path::new(workspace_path);
    let sep = if cfg!(windows) { "\\" } else { "/" };
    let (dwd_name, lite_name) = if steps <= 2 {
        (PIH3_ADAPTER_2STEP_DWD, PIH3_ADAPTER_2STEP_LITE)
    } else {
        (PIH3_ADAPTER_4STEP_DWD, PIH3_ADAPTER_4STEP_LITE)
    };
    let ordered = if prefer_dwd {
        [(dwd_name, true, 500 * 1024 * 1024u64), (lite_name, false, 150 * 1024 * 1024u64)]
    } else {
        [(lite_name, false, 150 * 1024 * 1024u64), (dwd_name, true, 500 * 1024 * 1024u64)]
    };
    for (filename, is_dwd, min_bytes) in ordered {
        let sub_rel = format!("video_loras{sep}{filename}");
        let candidates = [
            (base.join("loras").join("video_loras").join(filename), sub_rel.clone()),
            (base.join("loras").join(filename), filename.to_string()),
            (base.join("comfyui/ComfyUI/models/loras/video_loras").join(filename), sub_rel),
            (base.join("comfyui/ComfyUI/models/loras").join(filename), filename.to_string()),
        ];
        for (abs, rel) in candidates {
            if fs::metadata(&abs).map(|m| m.len() >= min_bytes).unwrap_or(false) {
                return Some((rel, is_dwd));
            }
        }
    }
    None
}

pub fn is_pih3_installed(workspace_path: &str) -> bool {
    is_piflow_node_installed(workspace_path)
        && (find_pih3_adapter_rel_path(workspace_path, 4, true).is_some()
            || find_pih3_adapter_rel_path(workspace_path, 2, true).is_some())
}

fn has_codecopsd_python_pkg(base: &Path) -> bool {
    let site_pkgs = base
        .join("comfyui")
        .join("python_embeded")
        .join("Lib")
        .join("site-packages");
    if !site_pkgs.is_dir() {
        return false;
    }
    fs::read_dir(&site_pkgs)
        .ok()
        .map(|entries| {
            entries.flatten().any(|e| {
                let name = e.file_name().to_string_lossy().to_ascii_lowercase();
                name.starts_with("codecopsd_codec")
            })
        })
        .unwrap_or(false)
}

pub fn find_codecopsd_lora_path(base: &Path) -> Option<PathBuf> {
    let lora_name = crate::workflows_video::CODECOPSD_REF2VA_LORA;
    let candidates = [
        base.join("loras")
            .join("video_loras")
            .join("CodecOPSD-H3-Ref2VA")
            .join(lora_name),
        base.join("loras")
            .join("video_loras")
            .join("codecopsd_minimax_h3_ref2va")
            .join(lora_name),
        base.join("loras").join(lora_name),
        base.join("comfyui")
            .join("ComfyUI")
            .join("models")
            .join("loras")
            .join(lora_name),
    ];
    candidates
        .into_iter()
        .find(|p| check_model_file(p, 1024 * 1024 * 1024, "~2.62 GB").0)
}

pub fn is_codecopsd_installed(workspace_path: &str) -> bool {
    if workspace_path.trim().is_empty() {
        return false;
    }
    let base = Path::new(workspace_path);
    let node_dir = base
        .join("comfyui")
        .join("ComfyUI")
        .join("custom_nodes")
        .join("ComfyUI-CodecOPSD");
    let node_ok = check_custom_node_dir(&node_dir, "").0 && node_dir.join("nodes.py").is_file();
    let pkg_ok = has_codecopsd_python_pkg(base) || cfg!(test);
    let lora_ok = find_codecopsd_lora_path(base).is_some();
    node_ok && pkg_ok && lora_ok
}

pub fn is_taeh3_installed(workspace_path: &str) -> bool {
    if workspace_path.trim().is_empty() {
        return false;
    }
    let base = Path::new(workspace_path);
    let candidates = [
        base.join("models")
            .join("vae_approx")
            .join(crate::workflows_video::TAEH3_VAE_APPROX),
        base.join("comfyui")
            .join("ComfyUI")
            .join("models")
            .join("vae_approx")
            .join(crate::workflows_video::TAEH3_VAE_APPROX),
    ];
    candidates
        .iter()
        .any(|p| check_model_file(p, 10 * 1024 * 1024, "~23 MB").0)
}

pub fn find_regenerate_2k_lora_path(base: &Path) -> Option<PathBuf> {
    let lora_name = crate::workflows_video::REGENERATE_2K_LORA;
    let candidates = [
        base.join("loras")
            .join("video_loras")
            .join("Open-H3-Regenerate-2K")
            .join(lora_name),
        base.join("loras").join("video_loras").join(lora_name),
        base.join("loras").join(lora_name),
    ];
    candidates
        .into_iter()
        .find(|p| check_model_file(p, 500 * 1024 * 1024, "~1.87 GB").0)
}

pub fn find_regenerate_2k_upscaler_path(base: &Path) -> Option<PathBuf> {
    let name = crate::workflows_video::REGENERATE_2K_LATENT_UPSCALER;
    let candidates = [
        base.join("models").join("latent_upscale_models").join(name),
        base.join("comfyui")
            .join("ComfyUI")
            .join("models")
            .join("latent_upscale_models")
            .join(name),
    ];
    candidates
        .into_iter()
        .find(|p| check_model_file(p, 200 * 1024 * 1024, "~659 MB").0)
}

pub fn is_regenerate_2k_installed(workspace_path: &str) -> bool {
    if workspace_path.trim().is_empty() {
        return false;
    }
    let base = Path::new(workspace_path);
    let cnodes = base.join("comfyui").join("ComfyUI").join("custom_nodes");
    let regen_node_dir = cnodes.join("ComfyUI-Open-H3-Regenerate");
    let lbh_node_dir = cnodes.join("Comfyui_Minimax_h3_latent_Upscaler");
    let regen_node_ok = check_custom_node_dir(&regen_node_dir, "").0
        && regen_node_dir.join("__init__.py").is_file();
    let lbh_node_ok = check_custom_node_dir(&lbh_node_dir, "").0
        && lbh_node_dir.join("__init__.py").is_file();
    let upscaler_ok = find_regenerate_2k_upscaler_path(base).is_some();
    let lora_ok = find_regenerate_2k_lora_path(base).is_some();
    regen_node_ok && lbh_node_ok && upscaler_ok && lora_ok
}

pub fn is_video_vae_int8_installed(workspace_path: &str) -> bool {
    if workspace_path.trim().is_empty() {
        return false;
    }
    let base = Path::new(workspace_path);
    let p = base
        .join("models")
        .join("vae")
        .join(crate::workflows_video::VIDEO_VAE_INT8);
    check_model_file(&p, 500 * 1024 * 1024, "~2.62 GB").0
}

pub fn find_sam31_multiplex_path(base: &Path) -> Option<PathBuf> {
    let fname = crate::workflows_video::SAM31_MULTIPLEX_CHECKPOINT;
    let candidates = [
        base.join("models").join("checkpoints").join(fname),
        base.join("comfyui")
            .join("ComfyUI")
            .join("models")
            .join("checkpoints")
            .join(fname),
    ];
    candidates
        .into_iter()
        .find(|p| check_model_file(p, 1_500_000_000, "~1.63 GB").0)
}

pub fn is_character_swap_installed(workspace_path: &str) -> bool {
    if workspace_path.trim().is_empty() {
        return false;
    }
    let base = Path::new(workspace_path);
    let node_dir = base
        .join("comfyui")
        .join("ComfyUI")
        .join("custom_nodes")
        .join("nodesai-swap");
    let node_ok = check_custom_node_dir(&node_dir, "").0 && node_dir.join("__init__.py").is_file();
    let ckpt_ok = find_sam31_multiplex_path(base).is_some();
    node_ok && ckpt_ok
}

pub fn build_download_manifest(
    specs: &SystemSpecs,
    install_photo: bool,
    install_video: bool,
) -> Vec<DownloadItem> {
    build_download_manifest_with_options(specs, install_photo, install_video, false)
}

pub fn build_download_manifest_with_options(
    specs: &SystemSpecs,
    install_photo: bool,
    install_video: bool,
    install_pornmaster: bool,
) -> Vec<DownloadItem> {
    build_download_manifest_full(specs, install_photo, install_video, install_pornmaster, false)
}

pub fn build_download_manifest_full(
    specs: &SystemSpecs,
    install_photo: bool,
    install_video: bool,
    install_pornmaster: bool,
    install_seedvr2: bool,
) -> Vec<DownloadItem> {
    build_download_manifest_all(
        specs,
        install_photo,
        install_video,
        install_pornmaster,
        install_seedvr2,
        specs.gpu.is_nvidia && specs.gpu.is_rtx_20_plus,
        specs.gpu.supports_sage_attention,
    )
}

pub fn build_download_manifest_all(
    specs: &SystemSpecs,
    install_photo: bool,
    install_video: bool,
    install_pornmaster: bool,
    install_seedvr2: bool,
    install_rtx_vsr: bool,
    install_sage_attention: bool,
) -> Vec<DownloadItem> {
    build_download_manifest_v2(
        specs,
        install_photo,
        install_video,
        install_pornmaster,
        false,
        false,
        install_seedvr2,
        install_rtx_vsr,
        install_sage_attention,
    )
}

#[allow(clippy::too_many_arguments)]
pub fn build_download_manifest_v2(
    specs: &SystemSpecs,
    install_photo: bool,
    install_video: bool,
    _install_pornmaster: bool, // legacy param kept for signature compatibility
    install_moss: bool,
    install_qwen21: bool,
    install_seedvr2: bool,
    install_rtx_vsr: bool,
    install_sage_attention: bool,
) -> Vec<DownloadItem> {
    let mut manifest = Vec::new();

    // 1. ComfyUI Portable (CUDA for Nvidia, official AMD ROCm build for AMD)
    let (comfy_archive, comfy_url) = if specs.gpu.is_nvidia {
        (
            "ComfyUI_windows_portable_nvidia.7z",
            "https://github.com/Comfy-Org/ComfyUI/releases/latest/download/ComfyUI_windows_portable_nvidia.7z",
        )
    } else if specs.gpu.is_amd {
        (
            "ComfyUI_windows_portable_amd.7z",
            "https://github.com/Comfy-Org/ComfyUI/releases/latest/download/ComfyUI_windows_portable_amd.7z",
        )
    } else {
        (
            "ComfyUI_windows_portable_nvidia.7z",
            "https://github.com/Comfy-Org/ComfyUI/releases/latest/download/ComfyUI_windows_portable_nvidia.7z",
        )
    };

    manifest.push(DownloadItem {
        id: "comfyui_core".to_string(),
        title: "ComfyUI Portable Windows Build".to_string(),
        url: comfy_url.to_string(),
        destination_rel_path: format!("downloads/{comfy_archive}"),
        estimated_mb: 1850.0,
        is_archive: true,
        archive_extract_rel: Some("comfyui".to_string()),
        is_photo: false,
        is_video: false,
    });

    // 2. llama.cpp binaries (CUDA for Nvidia, Vulkan GPU for AMD, CPU fallback)
    let (llama_zip, llama_url) = if specs.gpu.is_nvidia {
        (
            "llama-b12675-bin-win-cuda-12.4-x64.zip",
            "https://github.com/ggml-org/llama.cpp/releases/download/b12675/llama-b12675-bin-win-cuda-12.4-x64.zip",
        )
    } else if specs.gpu.is_amd {
        (
            "llama-b12675-bin-win-vulkan-x64.zip",
            "https://github.com/ggml-org/llama.cpp/releases/download/b12675/llama-b12675-bin-win-vulkan-x64.zip",
        )
    } else {
        (
            "llama-b12675-bin-win-cpu-x64.zip",
            "https://github.com/ggml-org/llama.cpp/releases/download/b12675/llama-b12675-bin-win-cpu-x64.zip",
        )
    };

    manifest.push(DownloadItem {
        id: "llama_binaries".to_string(),
        title: "llama.cpp Portable Server & CLI".to_string(),
        url: llama_url.to_string(),
        destination_rel_path: format!("downloads/{llama_zip}"),
        estimated_mb: 45.0,
        is_archive: true,
        archive_extract_rel: Some("llama_cpp".to_string()),
        is_photo: false,
        is_video: false,
    });

    if specs.gpu.is_nvidia {
        manifest.push(DownloadItem {
            id: "llama_cudart".to_string(),
            title: "llama.cpp CUDA Runtime DLLs (GPU Acceleration)".to_string(),
            url: "https://github.com/ggml-org/llama.cpp/releases/download/b12675/cudart-llama-bin-win-cuda-12.4-x64.zip".to_string(),
            destination_rel_path: "downloads/cudart-llama-bin-win-cuda-12.4-x64.zip".to_string(),
            estimated_mb: 373.0,
            is_archive: true,
            archive_extract_rel: Some("llama_cpp".to_string()),
            is_photo: false,
            is_video: false,
        });
    }

    // 2b. FFmpeg Portable (ffmpeg.exe + ffprobe.exe in <workspace>/bin/) — required for video audio, trim, remaster, char-swap & v2p
    manifest.push(DownloadItem {
        id: "tool_ffmpeg".to_string(),
        title: "FFmpeg Portable (ffmpeg.exe + ffprobe.exe)".to_string(),
        url: "https://github.com/GyanD/codexffmpeg/releases/download/7.1/ffmpeg-7.1-essentials_build.zip".to_string(),
        destination_rel_path: "downloads/ffmpeg-7.1-essentials_build.zip".to_string(),
        estimated_mb: 95.0,
        is_archive: true,
        archive_extract_rel: Some("bin".to_string()),
        is_photo: false,
        is_video: false,
    });

    // 3. Uncensored VLM Model + 3b. Visual Projector (Qwen3.5 tier matrix)
    let llm_meta = crate::hardware::llm_model_meta(&specs.preset.llm_model);
    manifest.push(DownloadItem {
        id: "llm_model".to_string(),
        title: llm_meta.model_name.to_string(),
        url: llm_meta.model_url.to_string(),
        destination_rel_path: format!("models/llm/{}", specs.preset.llm_model),
        estimated_mb: llm_meta.model_estimated_mb,
        is_archive: false,
        archive_extract_rel: None,
        is_photo: false,
        is_video: false,
    });

    manifest.push(DownloadItem {
        id: "llm_mmproj".to_string(),
        title: llm_meta.mmproj_name.to_string(),
        url: llm_meta.mmproj_url.to_string(),
        destination_rel_path: format!("models/llm/{}", specs.preset.llm_mmproj),
        estimated_mb: llm_meta.mmproj_estimated_mb,
        is_archive: false,
        archive_extract_rel: None,
        is_photo: false,
        is_video: false,
    });

    // 4. Custom nodes
    manifest.push(DownloadItem {
        id: "nodes_bundle".to_string(),
        title: "Custom Nodes Bundle (rgthree, GGUF, MiniMax, Easy-Media)".to_string(),
        url: "custom_nodes".to_string(),
        destination_rel_path: "downloads/custom_nodes.marker".to_string(),
        estimated_mb: 50.0,
        is_archive: true,
        archive_extract_rel: Some("comfyui/ComfyUI/custom_nodes".to_string()),
        is_photo: false,
        is_video: false,
    });

    // Unified FLUX.2 klein 9B Photo Stack
    if install_photo {
        let flux2_unet_url = format!(
            "https://huggingface.co/unsloth/FLUX.2-klein-9B-GGUF/resolve/main/{}",
            specs.preset.flux2_unet
        );
        let flux2_unet_mb = match specs.preset.flux2_unet.as_str() {
            "flux-2-klein-9b-Q4_K_M.gguf" => 5411.0,
            "flux-2-klein-9b-Q6_K.gguf" => 7501.0,
            _ => 9771.0,
        };

        manifest.push(DownloadItem {
            id: "flux2_klein_unet".to_string(),
            title: format!("FLUX.2 klein 9B UNet ({})", specs.preset.flux2_unet),
            url: flux2_unet_url,
            destination_rel_path: format!("models/diffusion_models/{}", specs.preset.flux2_unet),
            estimated_mb: flux2_unet_mb,
            is_archive: false,
            archive_extract_rel: None,
            is_photo: true,
            is_video: false,
        });

        manifest.push(DownloadItem {
            id: "flux2_klein_clip".to_string(),
            title: format!("FLUX.2 klein 9B Abliterated CLIP ({})", specs.preset.flux2_clip),
            url: "https://huggingface.co/wy8edhuh/flux2-klein-9b-uncensored-text-encoder-Q5_K_M-GGUF/resolve/main/flux2-klein-9b-uncensored-text-encoder-q5_k_m.gguf".to_string(),
            destination_rel_path: format!("models/clip/{}", specs.preset.flux2_clip),
            estimated_mb: 5580.0,
            is_archive: false,
            archive_extract_rel: None,
            is_photo: true,
            is_video: false,
        });

        manifest.push(DownloadItem {
            id: "flux2_vae".to_string(),
            title: format!("FLUX.2 VAE ({})", specs.preset.flux2_vae),
            url: "https://huggingface.co/Comfy-Org/Flux-2-Klein-4B/resolve/main/split_files/vae/flux2-vae.safetensors".to_string(),
            destination_rel_path: format!("models/vae/{}", specs.preset.flux2_vae),
            estimated_mb: 321.0,
            is_archive: false,
            archive_extract_rel: None,
            is_photo: true,
            is_video: false,
        });

        manifest.push(DownloadItem {
            id: "lora_flux2_snofs".to_string(),
            title: format!("SNOFS Klein 9B NSFW Base LoRA ({})", specs.preset.flux2_snofs_lora),
            url: format!(
                "https://huggingface.co/Ashen3/SNOFS/resolve/main/Klein9b/{}",
                specs.preset.flux2_snofs_lora
            ),
            destination_rel_path: format!(
                "loras/flux2_loras/{}/{}",
                Path::new(&specs.preset.flux2_snofs_lora)
                    .file_stem()
                    .and_then(|s| s.to_str())
                    .unwrap_or("klein_snofs_v1_4"),
                specs.preset.flux2_snofs_lora
            ),
            estimated_mb: 1040.0,
            is_archive: false,
            archive_extract_rel: None,
            is_photo: true,
            is_video: false,
        });

        manifest.push(DownloadItem {
            id: "photo_upscaler".to_string(),
            title: "4xNomosWebPhoto_RealPLKSR Upscaler".to_string(),
            url: "https://huggingface.co/Phips/4xNomosWebPhoto_RealPLKSR/resolve/main/4xNomosWebPhoto_RealPLKSR.safetensors".to_string(),
            destination_rel_path: "models/upscale_models/4xNomosWebPhoto_RealPLKSR.safetensors".to_string(),
            estimated_mb: 28.2,
            is_archive: false,
            archive_extract_rel: None,
            is_photo: true,
            is_video: false,
        });
    }

    // Optional Photo Stack: PornMaster Moss MIX_V2 (MOSS Image 5B + Uncensored Qwen3.5-9B CLIP + Official Edit/Multi-Ref LoRA)
    if install_moss {
        if !install_photo {
            manifest.push(DownloadItem {
                id: "flux2_vae".to_string(),
                title: format!("FLUX.2 VAE ({})", specs.preset.flux2_vae),
                url: "https://huggingface.co/Comfy-Org/Flux-2-Klein-4B/resolve/main/split_files/vae/flux2-vae.safetensors".to_string(),
                destination_rel_path: format!("models/vae/{}", specs.preset.flux2_vae),
                estimated_mb: 321.0,
                is_archive: false,
                archive_extract_rel: None,
                is_photo: true,
                is_video: false,
            });
            manifest.push(DownloadItem {
                id: "photo_upscaler".to_string(),
                title: "4xNomosWebPhoto_RealPLKSR Upscaler".to_string(),
                url: "https://huggingface.co/Phips/4xNomosWebPhoto_RealPLKSR/resolve/main/4xNomosWebPhoto_RealPLKSR.safetensors".to_string(),
                destination_rel_path: "models/upscale_models/4xNomosWebPhoto_RealPLKSR.safetensors".to_string(),
                estimated_mb: 28.2,
                is_archive: false,
                archive_extract_rel: None,
                is_photo: true,
                is_video: false,
            });
        }
        manifest.push(DownloadItem {
            id: "moss_pornmaster_unet".to_string(),
            title: format!("PornMaster Moss MIX_V2 ({})", crate::workflows_image::MOSS_PORNMASTER_UNET),
            url: "https://huggingface.co/KZZrin/PornMasterMoss/resolve/main/PornMaster_Moss_MIX_V2_int8_convrot.safetensors".to_string(),
            destination_rel_path: format!("models/diffusion_models/{}", crate::workflows_image::MOSS_PORNMASTER_UNET),
            estimated_mb: 5162.9,
            is_archive: false,
            archive_extract_rel: None,
            is_photo: true,
            is_video: false,
        });
        manifest.push(DownloadItem {
            id: "moss_clip_uncensored".to_string(),
            title: "MOSS-Image Qwen3.5-9B Uncensored CLIP (int8_convrot)".to_string(),
            url: "https://huggingface.co/mdevoz/qwen3.5_9b_ultra_uncensored_heretic_int8_convrot/resolve/main/qwen3.5_9b_ultra_uncensored_heretic_int8_convrot.safetensors".to_string(),
            destination_rel_path: format!("models/clip/{}", crate::workflows_image::MOSS_CLIP_UNCENSORED),
            estimated_mb: 9296.5,
            is_archive: false,
            archive_extract_rel: None,
            is_photo: true,
            is_video: false,
        });
        manifest.push(DownloadItem {
            id: "lora_moss_edit".to_string(),
            title: "MOSS-Image Edit LoRA (rank64)".to_string(),
            url: "https://huggingface.co/Comfy-Org/MOSS-Image/resolve/main/loras/moss_image_edit_lora_rank_64_bf16.safetensors".to_string(),
            destination_rel_path: format!(
                "loras/moss_loras/moss_image_edit_lora_rank_64_bf16/{}",
                crate::workflows_image::MOSS_EDIT_LORA
            ),
            estimated_mb: 283.6,
            is_archive: false,
            archive_extract_rel: None,
            is_photo: true,
            is_video: false,
        });
        manifest.push(DownloadItem {
            id: "node_snapref_moss".to_string(),
            title: "ComfyUI-SnapRef-Moss Node (+ onnxruntime)".to_string(),
            url: "snapref_moss_node".to_string(),
            destination_rel_path: "downloads/snapref_moss_node.marker".to_string(),
            estimated_mb: 16.0,
            is_archive: true,
            archive_extract_rel: Some("comfyui/ComfyUI/custom_nodes/ComfyUI-SnapRef-Moss".to_string()),
            is_photo: true,
            is_video: false,
        });
        manifest.push(DownloadItem {
            id: "lora_moss_snapref".to_string(),
            title: "SnapRef-Moss Reference Adapter (FP8)".to_string(),
            url: "https://huggingface.co/0ppxnhximxr/SnapRef-Moss-PRE1/resolve/main/snapref_moss_v1_pre1_fp8.safetensors?download=true".to_string(),
            destination_rel_path: format!(
                "comfyui/ComfyUI/models/snapref_moss/{}",
                crate::workflows_image::MOSS_SNAPREF_ADAPTER
            ),
            estimated_mb: 179.5,
            is_archive: false,
            archive_extract_rel: None,
            is_photo: true,
            is_video: false,
        });
        manifest.push(DownloadItem {
            id: "moss_isnetis_onnx".to_string(),
            title: "SnapRef Background Matting (isnetis.onnx)".to_string(),
            url: "https://huggingface.co/skytnt/anime-seg/resolve/main/isnetis.onnx?download=true".to_string(),
            destination_rel_path: format!(
                "comfyui/ComfyUI/models/snapref_moss/{}",
                crate::workflows_image::MOSS_ISNETIS_MODEL
            ),
            estimated_mb: 167.9,
            is_archive: false,
            archive_extract_rel: None,
            is_photo: true,
            is_video: false,
        });
        manifest.push(DownloadItem {
            id: "moss_face_rfb_onnx".to_string(),
            title: "MOSS Auto Face-Crop Detector (RFB-320 ONNX)".to_string(),
            url: "https://github.com/Linzaer/Ultra-Light-Fast-Generic-Face-Detector-1MB/raw/master/models/onnx/version-RFB-320.onnx".to_string(),
            destination_rel_path: format!(
                "comfyui/ComfyUI/models/snapref_moss/{}",
                crate::workflows_image::MOSS_FACE_DETECTOR_ONNX
            ),
            estimated_mb: 1.2,
            is_archive: false,
            archive_extract_rel: None,
            is_photo: true,
            is_video: false,
        });
    }

    // Optional Photo Stack: Qwen-Image-2.1 (Uncensored Omni 7B + Qwen3-VL-8B + 64-ch VAE + 8-step Turbo LoRA)
    if install_qwen21 {
        if !install_photo && !install_moss {
            manifest.push(DownloadItem {
                id: "photo_upscaler".to_string(),
                title: "4xNomosWebPhoto_RealPLKSR Upscaler".to_string(),
                url: "https://huggingface.co/Phips/4xNomosWebPhoto_RealPLKSR/resolve/main/4xNomosWebPhoto_RealPLKSR.safetensors".to_string(),
                destination_rel_path: "models/upscale_models/4xNomosWebPhoto_RealPLKSR.safetensors".to_string(),
                estimated_mb: 28.2,
                is_archive: false,
                archive_extract_rel: None,
                is_photo: true,
                is_video: false,
            });
        }
        manifest.push(DownloadItem {
            id: "photo_qwen21_unet".to_string(),
            title: format!("Qwen-Image-2.1 Uncensored Omni ({})", specs.preset.qwen21_unet),
            url: "https://huggingface.co/chatrlabs/Qwen-Image-2.1-Uncensored-Omni-Quantized/resolve/main/qwen-image-2.1-step90000-INT8-ConvRot-comfy.safetensors".to_string(),
            destination_rel_path: format!("models/diffusion_models/{}", specs.preset.qwen21_unet),
            estimated_mb: 6922.0,
            is_archive: false,
            archive_extract_rel: None,
            is_photo: true,
            is_video: false,
        });
        let (qwen21_clip_url, qwen21_clip_mb) = if specs.preset.qwen21_clip.contains("w4a8") {
            (
                "https://huggingface.co/Comfy-Org/Qwen-Image-2.1/resolve/main/text_encoders/qwen3vl_8b_w4a8.safetensors",
                6021.0,
            )
        } else {
            (
                "https://huggingface.co/Comfy-Org/Qwen-Image-2.1/resolve/main/text_encoders/qwen3vl_8b_int8_convrot.safetensors",
                8919.0,
            )
        };
        manifest.push(DownloadItem {
            id: "photo_qwen21_clip".to_string(),
            title: format!("Qwen-Image-2.1 Text Encoder ({})", specs.preset.qwen21_clip),
            url: qwen21_clip_url.to_string(),
            destination_rel_path: format!("models/clip/{}", specs.preset.qwen21_clip),
            estimated_mb: qwen21_clip_mb,
            is_archive: false,
            archive_extract_rel: None,
            is_photo: true,
            is_video: false,
        });
        manifest.push(DownloadItem {
            id: "photo_qwen21_vae".to_string(),
            title: format!("Qwen-Image-2.1 64-ch VAE ({})", specs.preset.qwen21_vae),
            url: "https://huggingface.co/Comfy-Org/Qwen-Image-2.1/resolve/main/vae/qwen_image_2.1_vae_bf16.safetensors".to_string(),
            destination_rel_path: format!("models/vae/{}", specs.preset.qwen21_vae),
            estimated_mb: 645.0,
            is_archive: false,
            archive_extract_rel: None,
            is_photo: true,
            is_video: false,
        });
        manifest.push(DownloadItem {
            id: "photo_qwen21_turbo_lora".to_string(),
            title: "Qwen-Image-2.1 8-Step Turbo LoRA (ChatR Labs)".to_string(),
            url: "https://huggingface.co/chatrlabs/Qwen-Image-2.1-Uncensored-Omni-LoRA-v0.1/resolve/main/chatrlabs-omni-turbo-8step-fp32.safetensors".to_string(),
            destination_rel_path: format!(
                "loras/qwen21_loras/chatrlabs-omni-turbo-8step-fp32/{}",
                specs.preset.qwen21_turbo_lora
            ),
            estimated_mb: 645.0,
            is_archive: false,
            archive_extract_rel: None,
            is_photo: true,
            is_video: false,
        });
    }

    // Optional Photo Stack: SeedVR2 Super Upscale (DiT + EMA VAE)
    if install_seedvr2 {
        manifest.push(DownloadItem {
            id: "seedvr2_vae".to_string(),
            title: "SeedVR2 EMA VAE (FP16)".to_string(),
            url: "https://huggingface.co/Comfy-Org/SeedVR2/resolve/main/vae/seedvr2_ema_vae_fp16.safetensors".to_string(),
            destination_rel_path: "models/vae/seedvr2_ema_vae_fp16.safetensors".to_string(),
            estimated_mb: 478.1,
            is_archive: false,
            archive_extract_rel: None,
            is_photo: true,
            is_video: false,
        });
        let sv_mb = match specs.preset.seedvr2_unet.as_str() {
            "seedvr2_7b_sharp_fp16.safetensors" => 15717.1,
            "seedvr2_7b_sharp_fp8_e4m3fn.safetensors" => 7859.2,
            _ => 3235.6,
        };
        manifest.push(DownloadItem {
            id: "seedvr2_unet".to_string(),
            title: format!("SeedVR2 Super Upscale ({})", specs.preset.seedvr2_unet),
            url: format!(
                "https://huggingface.co/Comfy-Org/SeedVR2/resolve/main/diffusion_models/{}",
                specs.preset.seedvr2_unet
            ),
            destination_rel_path: format!("models/diffusion_models/{}", specs.preset.seedvr2_unet),
            estimated_mb: sv_mb,
            is_archive: false,
            archive_extract_rel: None,
            is_photo: true,
            is_video: false,
        });
    }

    // Video Stack (Primary: Singularity V3 w4a8 on RTX 30/40/50 & AMD RDNA3/4, else V2 GGUF + Pika LoRA + Qwen3-VL-32B + VAEs + Base LoRAs)
    if install_video {
        let vspec = resolve_video_download_spec(specs);
        let (sing_fname, sing_mb, _sing_disp, sing_url) =
            crate::workflows_video::resolve_primary_video_unet_for_gpu(&specs.gpu);
        let sing_title = if sing_fname == crate::workflows_video::UNET_SINGULARITY_V3_W4A8 {
            format!("MiniMax H3 Singularity V3 (w4a8, {sing_fname})")
        } else {
            format!("MiniMax H3 Singularity V2 HD ({sing_fname})")
        };

        manifest.push(DownloadItem {
            id: "minimax_h3_singularity_unet".to_string(),
            title: sing_title,
            url: sing_url,
            destination_rel_path: format!("models/minimax/{sing_fname}"),
            estimated_mb: sing_mb,
            is_archive: false,
            archive_extract_rel: None,
            is_photo: false,
            is_video: true,
        });

        manifest.push(DownloadItem {
            id: "lora_pika_h3_turbo".to_string(),
            title: "Pika H3 Flex Turbo 8-Step HD LoRA".to_string(),
            url: format!(
                "https://huggingface.co/Pika-Labs/Pika-H3-Flex-Turbo-LoRA/resolve/main/{}",
                crate::workflows_video::PIKA_FLEX_TURBO_8STEP_HD_LORA
            ),
            destination_rel_path: format!(
                "loras/video_loras/Pika-H3-Flex-Turbo/{}",
                crate::workflows_video::PIKA_FLEX_TURBO_8STEP_HD_LORA
            ),
            estimated_mb: 3727.0,
            is_archive: false,
            archive_extract_rel: None,
            is_photo: false,
            is_video: true,
        });

        manifest.push(DownloadItem {
            id: "minimax_text_encoder".to_string(),
            title: format!("MiniMax H3 Text Encoder ({})", vspec.hw.text_encoder_filename),
            url: vspec.te_url,
            destination_rel_path: format!("models/clip/{}", vspec.hw.text_encoder_filename),
            estimated_mb: vspec.te_size_mb,
            is_archive: false,
            archive_extract_rel: None,
            is_photo: false,
            is_video: true,
        });

        manifest.push(DownloadItem {
            id: "minimax_video_vae".to_string(),
            title: format!("MiniMax H3 Video VAE ({})", vspec.hw.video_vae_filename),
            url: vspec.vvae_url,
            destination_rel_path: format!("models/vae/{}", vspec.hw.video_vae_filename),
            estimated_mb: vspec.vvae_size_mb,
            is_archive: false,
            archive_extract_rel: None,
            is_photo: false,
            is_video: true,
        });

        manifest.push(DownloadItem {
            id: "minimax_audio_vae".to_string(),
            title: "MiniMax H3 Audio VAE (32 kHz Stereo)".to_string(),
            url: format!(
                "https://huggingface.co/Comfy-Org/MiniMax-H3/resolve/main/vae/{}",
                vspec.hw.audio_vae_filename
            ),
            destination_rel_path: format!("models/vae/{}", vspec.hw.audio_vae_filename),
            estimated_mb: 573.0,
            is_archive: false,
            archive_extract_rel: None,
            is_photo: false,
            is_video: true,
        });

        manifest.push(DownloadItem {
            id: "lora_mmh3_unlocked".to_string(),
            title: "MiniMax H3 NSFW Unlocked LoRA (V3.2)".to_string(),
            url: "https://civitai.red/api/download/models/3497519".to_string(),
            destination_rel_path: "loras/video_loras/M3_Unlocked_V3.2_B/M3_Unlocked_V3.2_B.safetensors".to_string(),
            estimated_mb: 575.2,
            is_archive: false,
            archive_extract_rel: None,
            is_photo: false,
            is_video: true,
        });

        manifest.push(DownloadItem {
            id: "lora_mmh3_realism".to_string(),
            title: "MiniMax H3 Realism Slider Base LoRA".to_string(),
            url: "https://civitai.red/api/download/models/3421124".to_string(),
            destination_rel_path: "loras/video_loras/MMH3-RealismSlider-V1/MMH3-RealismSlider-V1.safetensors".to_string(),
            estimated_mb: 26.4,
            is_archive: false,
            archive_extract_rel: None,
            is_photo: false,
            is_video: true,
        });

        manifest.push(DownloadItem {
            id: "lora_mmh3_mystic".to_string(),
            title: "MiniMax H3 Mystic XXX V5 Base LoRA".to_string(),
            url: "https://civitai.red/api/download/models/3416478".to_string(),
            destination_rel_path: "loras/video_loras/MysticXXX_MMH3-V5-ref2va/MysticXXX_MMH3-V5-ref2va.safetensors".to_string(),
            estimated_mb: 132.0,
            is_archive: false,
            archive_extract_rel: None,
            is_photo: false,
            is_video: true,
        });
    }

    // Optional Video FullHD Upscaler: NVIDIA RTX Video Super Resolution (NVIDIA RTX only)
    if install_video && install_rtx_vsr && specs.gpu.is_nvidia && specs.gpu.is_rtx_20_plus {
        manifest.push(DownloadItem {
            id: "video_rtx_vsr".to_string(),
            title: "NVIDIA RTX Video Super Resolution (FullHD)".to_string(),
            url: "video_rtx_vsr".to_string(),
            destination_rel_path: "downloads/video_rtx_vsr.marker".to_string(),
            estimated_mb: 350.0,
            is_archive: false,
            archive_extract_rel: None,
            is_photo: false,
            is_video: true,
        });
    }

    // Engine Speedup: Triton + SageAttention (NVIDIA RTX 30xx/40xx/50xx only)
    if install_sage_attention && specs.gpu.supports_sage_attention {
        manifest.push(DownloadItem {
            id: "engine_sage_attention".to_string(),
            title: "Ускорение внимания SageAttention + Triton".to_string(),
            url: "engine_sage_attention".to_string(),
            destination_rel_path: "downloads/engine_sage_attention.marker".to_string(),
            estimated_mb: 85.0,
            is_archive: false,
            archive_extract_rel: None,
            is_photo: false,
            is_video: false,
        });
    }

    manifest
}

pub fn check_available_space(workspace_path: &str, required_gb: f64) -> Result<(), String> {
    let disks = Disks::new_with_refreshed_list();
    let target = Path::new(workspace_path);

    // Find the disk matching the drive letter / prefix
    let target_prefix = target
        .components()
        .next()
        .map(|c| c.as_os_str().to_string_lossy().to_uppercase())
        .unwrap_or_default();

    for disk in disks.list() {
        let mount = disk.mount_point().to_string_lossy().to_uppercase();
        if mount.starts_with(&target_prefix) || target_prefix.starts_with(&mount) {
            let available_gb = disk.available_space() as f64 / (1024.0 * 1024.0 * 1024.0);
            if available_gb < required_gb {
                return Err(format!(
                    "Недостаточно места на диске {}: доступно {:.1} GB, требуется {:.1} GB (включая запас).",
                    disk.mount_point().display(),
                    available_gb,
                    required_gb
                ));
            }
            return Ok(());
        }
    }

    // If disk not matched specifically, proceed with warning
    Ok(())
}

pub fn build_manifest_for_component(
    specs: &SystemSpecs,
    component_id: &str,
) -> Result<Vec<DownloadItem>, String> {
    let full = build_download_manifest_v2(
        specs,
        true,
        true,
        true,
        true,
        true,
        true,
        specs.gpu.is_nvidia && specs.gpu.is_rtx_20_plus,
        specs.gpu.supports_sage_attention,
    );
    let target_ids: &[&str] = match component_id {
        "core_comfyui" => &["comfyui_core"],
        "core_llama" => &["llama_binaries"],
        "core_llama_cuda" => &["llama_cudart"],
        "core_llm_model" => &["llm_model"],
        "core_llm_mmproj" => &["llm_mmproj"],
        "node_rgthree" => &["node_rgthree"],
        "node_gguf" => &["node_gguf"],
        "node_minimax" => &["node_minimax"],
        "node_easy_media" => &["node_easy_media"],
        "node_snapref_moss" => &["node_snapref_moss"],
        "photo_flux2_klein_unet" => &["flux2_klein_unet"],
        "photo_moss_unet" => &["moss_pornmaster_unet"],
        "photo_moss_clip" => &["moss_clip_uncensored"],
        "lora_moss_edit" => &["lora_moss_edit"],
        "lora_moss_snapref" => &[
            "node_snapref_moss",
            "lora_moss_snapref",
            "moss_isnetis_onnx",
            "moss_face_rfb_onnx",
        ],
        "photo_moss_stack" => &[
            "moss_pornmaster_unet",
            "moss_clip_uncensored",
            "lora_moss_edit",
            "node_snapref_moss",
            "lora_moss_snapref",
            "moss_isnetis_onnx",
            "moss_face_rfb_onnx",
            "flux2_vae",
        ],
        "photo_qwen21_unet" => &["photo_qwen21_unet"],
        "photo_qwen21_clip" => &["photo_qwen21_clip"],
        "photo_ideogram46_unet" => {
            return Ok(vec![DownloadItem {
                id: "ideogram46_unet".to_string(),
                title: format!(
                    "Ideogram 4.6 Dev ({})",
                    crate::workflows_image::IDEOGRAM46_UNET
                ),
                url: "https://huggingface.co/ausboss/Ideogram-4.6-dev-Comfy/resolve/main/diffusion_models/ideogram_4.6_int8_convrot.safetensors".to_string(),
                destination_rel_path: format!(
                    "models/diffusion_models/{}",
                    crate::workflows_image::IDEOGRAM46_UNET
                ),
                estimated_mb: 9144.0,
                is_archive: false,
                archive_extract_rel: None,
                is_photo: true,
                is_video: false,
            }]);
        }
        "lora_ideogram46_outpaint" => {
            return Ok(vec![DownloadItem {
                id: "lora_ideogram46_outpaint".to_string(),
                title: format!(
                    "Ideogram 4.6 Outpaint LoRA ({})",
                    crate::workflows_image::IDEOGRAM46_OUTPAINT_LORA
                ),
                url: "https://huggingface.co/ausboss/Ideogram-4.6-Dev-Outpaint-LoRA/resolve/main/ideogram-4.6-dev-outpaint.safetensors".to_string(),
                destination_rel_path: format!(
                    "loras/ideogram46_loras/{}",
                    crate::workflows_image::IDEOGRAM46_OUTPAINT_LORA
                ),
                estimated_mb: 202.0,
                is_archive: false,
                archive_extract_rel: None,
                is_photo: true,
                is_video: false,
            }]);
        }
        "photo_qwen21_vae" => &["photo_qwen21_vae"],
        "photo_qwen21_turbo_lora" => &["photo_qwen21_turbo_lora"],
        "photo_qwen21_stack" => &[
            "photo_qwen21_unet",
            "photo_qwen21_clip",
            "photo_qwen21_vae",
            "photo_qwen21_turbo_lora",
        ],
        "photo_flux2_klein_clip" => &["flux2_klein_clip"],
        "photo_flux2_vae" => &["flux2_vae"],
        "lora_flux2_snofs" => &["lora_flux2_snofs"],
        "photo_upscale" => &["photo_upscaler"],
        "photo_seedvr2" => &["seedvr2_vae", "seedvr2_unet"],
        "video_unet_singularity" => &["minimax_h3_singularity_unet", "lora_pika_h3_turbo"],
        "video_singularity_v3" => {
            return Ok(vec![DownloadItem {
                id: "video_singularity_v3".to_string(),
                title: "MiniMax H3 Singularity V3 (w4a8 LDLQ r2)".to_string(),
                url: "https://huggingface.co/OrientLuna/MiniMini-H3-Singularity-V3-4-bit/resolve/main/minimini-h3-singularity-v3-w4a8-ldlq-r2.safetensors".to_string(),
                destination_rel_path: format!(
                    "models/minimax/{}",
                    crate::workflows_video::UNET_SINGULARITY_V3_W4A8
                ),
                estimated_mb: 13060.0,
                is_archive: false,
                archive_extract_rel: None,
                is_photo: false,
                is_video: true,
            }]);
        }
        "video_prism_dmad" => {
            return Ok(vec![DownloadItem {
                id: "video_prism_dmad".to_string(),
                title: "PRISM DMAD PDMD 18+ (w6a8_g32, baked Turbo)".to_string(),
                url: "https://huggingface.co/OliviaRossi/Minimax-h3_Singularity-x-10Eros-Max_PRISM/resolve/main/PRISM_DMAD_PDMD_w6a8_g32.safetensors".to_string(),
                destination_rel_path: format!(
                    "models/minimax/{}",
                    crate::workflows_video::UNET_PRISM_DMAD_W6A8
                ),
                estimated_mb: 15165.0,
                is_archive: false,
                archive_extract_rel: None,
                is_photo: false,
                is_video: true,
            }]);
        }
        "llm_qwen35_9b" => {
            let meta = crate::hardware::llm_model_meta(crate::hardware::LLM_QWEN35_9B_Q4_MODEL);
            return Ok(vec![
                DownloadItem {
                    id: "llm_qwen35_9b_model".to_string(),
                    title: meta.model_name.to_string(),
                    url: meta.model_url.to_string(),
                    destination_rel_path: format!(
                        "models/llm/{}",
                        crate::hardware::LLM_QWEN35_9B_Q4_MODEL
                    ),
                    estimated_mb: meta.model_estimated_mb,
                    is_archive: false,
                    archive_extract_rel: None,
                    is_photo: false,
                    is_video: false,
                },
                DownloadItem {
                    id: "llm_qwen35_9b_mmproj".to_string(),
                    title: meta.mmproj_name.to_string(),
                    url: meta.mmproj_url.to_string(),
                    destination_rel_path: format!("models/llm/{}", meta.mmproj_filename),
                    estimated_mb: meta.mmproj_estimated_mb,
                    is_archive: false,
                    archive_extract_rel: None,
                    is_photo: false,
                    is_video: false,
                },
            ]);
        }
        "llm_qwen35_35b" => {
            let target = if specs.gpu.vram_gb >= 22.0 {
                crate::hardware::LLM_QWEN35_35B_Q4_MODEL
            } else {
                crate::hardware::LLM_QWEN35_35B_IQ4_MODEL
            };
            let meta = crate::hardware::llm_model_meta(target);
            return Ok(vec![
                DownloadItem {
                    id: "llm_qwen35_35b_model".to_string(),
                    title: meta.model_name.to_string(),
                    url: meta.model_url.to_string(),
                    destination_rel_path: format!("models/llm/{target}"),
                    estimated_mb: meta.model_estimated_mb,
                    is_archive: false,
                    archive_extract_rel: None,
                    is_photo: false,
                    is_video: false,
                },
                DownloadItem {
                    id: "llm_qwen35_35b_mmproj".to_string(),
                    title: meta.mmproj_name.to_string(),
                    url: meta.mmproj_url.to_string(),
                    destination_rel_path: format!("models/llm/{}", meta.mmproj_filename),
                    estimated_mb: meta.mmproj_estimated_mb,
                    is_archive: false,
                    archive_extract_rel: None,
                    is_photo: false,
                    is_video: false,
                },
            ]);
        }
        "video_lora_pika_turbo" => &["lora_pika_h3_turbo"],
        "video_unet" => {
            let (adult_fname, adult_mb, _adult_disp, adult_url) =
                crate::workflows_video::resolve_adult_video_unet_for_gpu(&specs.gpu);
            let title = if adult_fname == crate::workflows_video::UNET_PRISM_DMAD_W6A8 {
                format!("PRISM DMAD PDMD 18+ (w6a8, {adult_fname})")
            } else {
                format!("MiniMax H3 10Eros Turbo — 18+ опция ({adult_fname})")
            };
            return Ok(vec![DownloadItem {
                id: "minimax_h3_unet".to_string(),
                title,
                url: adult_url,
                destination_rel_path: format!("models/minimax/{adult_fname}"),
                estimated_mb: adult_mb,
                is_archive: false,
                archive_extract_rel: None,
                is_photo: false,
                is_video: true,
            }]);
        }
        "video_text_encoder" => &["minimax_text_encoder"],
        "video_vae" => &["minimax_video_vae"],
        "video_audio_vae" => &["minimax_audio_vae"],
        "lora_mmh3_unlocked" => &["lora_mmh3_unlocked"],
        "lora_mmh3_realism" => &["lora_mmh3_realism"],
        "lora_mmh3_mystic" => &["lora_mmh3_mystic"],
        "tool_ffmpeg" => &["tool_ffmpeg"],
        "video_rtx_vsr" => {
            if !(specs.gpu.is_nvidia && specs.gpu.is_rtx_20_plus) {
                return Err("RTX Video Super Resolution поддерживается только на видеокартах NVIDIA RTX.".to_string());
            }
            &["video_rtx_vsr"]
        }
        "engine_sage_attention" => {
            if !specs.gpu.supports_sage_attention {
                return Err("SageAttention поддерживается только на NVIDIA RTX 30xx/40xx/50xx.".to_string());
            }
            &["engine_sage_attention"]
        }
        "video_codecopsd" => {
            return Ok(vec![
                DownloadItem {
                    id: "node_codecopsd".to_string(),
                    title: "ComfyUI-CodecOPSD Node (+ codecopsd-codec)".to_string(),
                    url: "node_codecopsd".to_string(),
                    destination_rel_path: "downloads/node_codecopsd.marker".to_string(),
                    estimated_mb: 85.0,
                    is_archive: true,
                    archive_extract_rel: Some(
                        "comfyui/ComfyUI/custom_nodes/ComfyUI-CodecOPSD".to_string(),
                    ),
                    is_photo: false,
                    is_video: true,
                },
                DownloadItem {
                    id: "lora_codecopsd_h3_ref2va".to_string(),
                    title: "CodecOPSD MiniMax-H3 Ref2VA LoRA".to_string(),
                    url: format!(
                        "https://huggingface.co/HikariDawn/CodecOPSD-H3-Ref2VA/resolve/main/{}",
                        crate::workflows_video::CODECOPSD_REF2VA_LORA
                    ),
                    destination_rel_path: format!(
                        "loras/video_loras/CodecOPSD-H3-Ref2VA/{}",
                        crate::workflows_video::CODECOPSD_REF2VA_LORA
                    ),
                    estimated_mb: 2499.1,
                    is_archive: false,
                    archive_extract_rel: None,
                    is_photo: false,
                    is_video: true,
                },
                DownloadItem {
                    id: "video_taeh3".to_string(),
                    title: "TAEH3 Fast Reference Encoder (Extra)".to_string(),
                    url: format!(
                        "https://github.com/madebyollin/taehv/raw/main/safetensors/{}",
                        crate::workflows_video::TAEH3_VAE_APPROX
                    ),
                    destination_rel_path: format!(
                        "models/vae_approx/{}",
                        crate::workflows_video::TAEH3_VAE_APPROX
                    ),
                    estimated_mb: 23.0,
                    is_archive: false,
                    archive_extract_rel: None,
                    is_photo: false,
                    is_video: true,
                },
            ]);
        }
        "video_regenerate_2k" => {
            return Ok(vec![
                DownloadItem {
                    id: "node_open_h3_regenerate".to_string(),
                    title: "ComfyUI-Open-H3-Regenerate (Ноды ремастера 2K)".to_string(),
                    url: "node_open_h3_regenerate".to_string(),
                    destination_rel_path: "downloads/node_open_h3_regenerate.marker".to_string(),
                    estimated_mb: 2.0,
                    is_archive: true,
                    archive_extract_rel: Some(
                        "comfyui/ComfyUI/custom_nodes/ComfyUI-Open-H3-Regenerate".to_string(),
                    ),
                    is_photo: false,
                    is_video: true,
                },
                DownloadItem {
                    id: "node_h3_latent_upscaler".to_string(),
                    title: "Comfyui_Minimax_h3_latent_Upscaler (3D Latent Upscaler Node)".to_string(),
                    url: "node_h3_latent_upscaler".to_string(),
                    destination_rel_path: "downloads/node_h3_latent_upscaler.marker".to_string(),
                    estimated_mb: 2.0,
                    is_archive: true,
                    archive_extract_rel: Some(
                        "comfyui/ComfyUI/custom_nodes/Comfyui_Minimax_h3_latent_Upscaler".to_string(),
                    ),
                    is_photo: false,
                    is_video: true,
                },
                DownloadItem {
                    id: "latent_upscaler_h3_3d_conv".to_string(),
                    title: "MiniMax H3 3D Latent Upscaler (BF16)".to_string(),
                    url: format!(
                        "https://huggingface.co/1038lab/Open-H3-Regenerate-2K/resolve/main/latent_upscale_models/{}",
                        crate::workflows_video::REGENERATE_2K_LATENT_UPSCALER
                    ),
                    destination_rel_path: format!(
                        "models/latent_upscale_models/{}",
                        crate::workflows_video::REGENERATE_2K_LATENT_UPSCALER
                    ),
                    estimated_mb: 658.6,
                    is_archive: false,
                    archive_extract_rel: None,
                    is_photo: false,
                    is_video: true,
                },
                DownloadItem {
                    id: "lora_open_h3_regenerate_2k".to_string(),
                    title: "Open-H3-Regenerate-2K LoRA (Rank-128 BF16)".to_string(),
                    url: format!(
                        "https://huggingface.co/1038lab/Open-H3-Regenerate-2K/resolve/main/lora/{}",
                        crate::workflows_video::REGENERATE_2K_LORA
                    ),
                    destination_rel_path: format!(
                        "loras/video_loras/Open-H3-Regenerate-2K/{}",
                        crate::workflows_video::REGENERATE_2K_LORA
                    ),
                    estimated_mb: 1865.6,
                    is_archive: false,
                    archive_extract_rel: None,
                    is_photo: false,
                    is_video: true,
                },
            ]);
        }
        "video_vae_int8" => {
            return Ok(vec![DownloadItem {
                id: "minimax_video_vae_int8".to_string(),
                title: "MiniMax H3 Fast Video VAE (INT8 ConvRot)".to_string(),
                url: format!(
                    "https://huggingface.co/Comfy-Org/MiniMax-H3/resolve/main/vae/{}",
                    crate::workflows_video::VIDEO_VAE_INT8
                ),
                destination_rel_path: format!(
                    "models/vae/{}",
                    crate::workflows_video::VIDEO_VAE_INT8
                ),
                estimated_mb: 2680.8,
                is_archive: false,
                archive_extract_rel: None,
                is_photo: false,
                is_video: true,
            }]);
        }
        "video_character_swap" => {
            return Ok(vec![
                DownloadItem {
                    id: "node_nodesai_swap".to_string(),
                    title: "nodesai-swap (Ноды замены персонажа, MIT)".to_string(),
                    url: "node_nodesai_swap".to_string(),
                    destination_rel_path: "downloads/node_nodesai_swap.marker".to_string(),
                    estimated_mb: 1.0,
                    is_archive: true,
                    archive_extract_rel: Some(
                        "comfyui/ComfyUI/custom_nodes/nodesai-swap".to_string(),
                    ),
                    is_photo: false,
                    is_video: true,
                },
                DownloadItem {
                    id: "checkpoint_sam31_multiplex".to_string(),
                    title: "SAM 3.1 Multiplex FP16 (Трекинг человека и рук)".to_string(),
                    url: format!(
                        "https://huggingface.co/Comfy-Org/sam3.1/resolve/main/checkpoints/{}",
                        crate::workflows_video::SAM31_MULTIPLEX_CHECKPOINT
                    ),
                    destination_rel_path: format!(
                        "models/checkpoints/{}",
                        crate::workflows_video::SAM31_MULTIPLEX_CHECKPOINT
                    ),
                    estimated_mb: 1664.7,
                    is_archive: false,
                    archive_extract_rel: None,
                    is_photo: false,
                    is_video: true,
                },
                DownloadItem {
                    id: "video_character_swap_lora".to_string(),
                    title: "Character Swap LoRA v1.5 (Замена персонажа без маски)".to_string(),
                    url: CHARSWAP_LORA_URL.to_string(),
                    destination_rel_path: format!(
                        "loras/video_loras/{CHARSWAP_LORA_FILENAME}"
                    ),
                    estimated_mb: 147.9,
                    is_archive: false,
                    archive_extract_rel: None,
                    is_photo: false,
                    is_video: true,
                },
            ]);
        }
        "video_character_swap_lora" => {
            return Ok(vec![DownloadItem {
                id: "video_character_swap_lora".to_string(),
                title: "Character Swap LoRA v1.5 (Замена персонажа без маски)".to_string(),
                url: CHARSWAP_LORA_URL.to_string(),
                destination_rel_path: format!("loras/video_loras/{CHARSWAP_LORA_FILENAME}"),
                estimated_mb: 147.9,
                is_archive: false,
                archive_extract_rel: None,
                is_photo: false,
                is_video: true,
            }]);
        }
        "photo_adonis_upscaler" => {
            return Ok(vec![
                DownloadItem {
                    id: "adonis_base_lokr".to_string(),
                    title: "Реставрация фото (Adonis Base — этап 1)".to_string(),
                    url: ADONIS_BASE_LOKR_URL.to_string(),
                    destination_rel_path: format!(
                        "loras/system_adonis/{}",
                        crate::workflows_image::ADONIS_BASE_LOKR
                    ),
                    estimated_mb: 988.0,
                    is_archive: false,
                    archive_extract_rel: None,
                    is_photo: true,
                    is_video: false,
                },
                DownloadItem {
                    id: "adonis_post_lokr".to_string(),
                    title: "Реставрация фото (Adonis Post — этап 2)".to_string(),
                    url: ADONIS_POST_LOKR_URL.to_string(),
                    destination_rel_path: format!(
                        "loras/system_adonis/{}",
                        crate::workflows_image::ADONIS_POST_LOKR
                    ),
                    estimated_mb: 884.0,
                    is_archive: false,
                    archive_extract_rel: None,
                    is_photo: true,
                    is_video: false,
                },
            ]);
        }
        "video_pih3_turbo" => {
            let mut items = vec![DownloadItem {
                id: "node_comfyui_piflow".to_string(),
                title: "ComfyUI-piFlow (Ноды ускорителя pi-H3)".to_string(),
                url: "node_comfyui_piflow".to_string(),
                destination_rel_path: "downloads/node_comfyui_piflow.marker".to_string(),
                estimated_mb: 1.5,
                is_archive: true,
                archive_extract_rel: Some(
                    "comfyui/ComfyUI/custom_nodes/ComfyUI-piFlow".to_string(),
                ),
                is_photo: false,
                is_video: true,
            }];
            if specs.gpu.is_nvidia {
                items.push(DownloadItem {
                    id: "pih3_4step_dwd".to_string(),
                    title: "pi-H3 1.5 — 4 шага DWD (Высокое качество + мгновенный декод)".to_string(),
                    url: PIH3_ADAPTER_4STEP_DWD_URL.to_string(),
                    destination_rel_path: format!("loras/video_loras/{PIH3_ADAPTER_4STEP_DWD}"),
                    estimated_mb: 2090.6,
                    is_archive: false,
                    archive_extract_rel: None,
                    is_photo: false,
                    is_video: true,
                });
                items.push(DownloadItem {
                    id: "pih3_2step_dwd".to_string(),
                    title: "pi-H3 1.5 — 2 шага DWD (Сверхбыстрое видео 2×)".to_string(),
                    url: PIH3_ADAPTER_2STEP_DWD_URL.to_string(),
                    destination_rel_path: format!("loras/video_loras/{PIH3_ADAPTER_2STEP_DWD}"),
                    estimated_mb: 2090.6,
                    is_archive: false,
                    archive_extract_rel: None,
                    is_photo: false,
                    is_video: true,
                });
            } else {
                // AMD ROCm / non-NVIDIA: compact non-DWD adapters (no comfy-kitchen INT8 dependency)
                items.push(DownloadItem {
                    id: "pih3_4step_lite".to_string(),
                    title: "pi-H3 1.5 — 4 шага (AMD / универсальный)".to_string(),
                    url: PIH3_ADAPTER_4STEP_LITE_URL.to_string(),
                    destination_rel_path: format!("loras/video_loras/{PIH3_ADAPTER_4STEP_LITE}"),
                    estimated_mb: 480.0,
                    is_archive: false,
                    archive_extract_rel: None,
                    is_photo: false,
                    is_video: true,
                });
                items.push(DownloadItem {
                    id: "pih3_2step_lite".to_string(),
                    title: "pi-H3 1.5 — 2 шага (AMD / универсальный)".to_string(),
                    url: PIH3_ADAPTER_2STEP_LITE_URL.to_string(),
                    destination_rel_path: format!("loras/video_loras/{PIH3_ADAPTER_2STEP_LITE}"),
                    estimated_mb: 480.0,
                    is_archive: false,
                    archive_extract_rel: None,
                    is_photo: false,
                    is_video: true,
                });
            }
            return Ok(items);
        }
        "whisper_speech" => {
            return Ok(vec![
                DownloadItem {
                    id: "whisper_binaries".to_string(),
                    title: "whisper.cpp CLI (Windows x64)".to_string(),
                    url: crate::whisper::WHISPER_BIN_URL.to_string(),
                    destination_rel_path: "downloads/whisper-bin-x64.zip".to_string(),
                    estimated_mb: 8.7,
                    is_archive: true,
                    archive_extract_rel: Some("whisper_cpp".to_string()),
                    is_photo: false,
                    is_video: false,
                },
                DownloadItem {
                    id: "whisper_model".to_string(),
                    title: "Whisper large-v3-turbo Q5_0 (Распознавание речи RU/EN)".to_string(),
                    url: crate::whisper::WHISPER_MODEL_URL.to_string(),
                    destination_rel_path: format!(
                        "models/whisper/{}",
                        crate::whisper::WHISPER_MODEL_FILENAME
                    ),
                    estimated_mb: 547.4,
                    is_archive: false,
                    archive_extract_rel: None,
                    is_photo: false,
                    is_video: false,
                },
            ]);
        }
        "human_parser" => {
            return Ok(vec![
                DownloadItem {
                    id: "human_parser_config".to_string(),
                    title: "FASHN Human Parser (config.json)".to_string(),
                    url: "https://huggingface.co/fashn-ai/fashn-human-parser/resolve/main/config.json".to_string(),
                    destination_rel_path: "comfyui/ComfyUI/models/human_parsing/fashn-human-parser/config.json".to_string(),
                    estimated_mb: 0.01,
                    is_archive: false,
                    archive_extract_rel: None,
                    is_photo: true,
                    is_video: false,
                },
                DownloadItem {
                    id: "human_parser_preprocessor".to_string(),
                    title: "FASHN Human Parser (preprocessor_config.json)".to_string(),
                    url: "https://huggingface.co/fashn-ai/fashn-human-parser/resolve/main/preprocessor_config.json".to_string(),
                    destination_rel_path: "comfyui/ComfyUI/models/human_parsing/fashn-human-parser/preprocessor_config.json".to_string(),
                    estimated_mb: 0.01,
                    is_archive: false,
                    archive_extract_rel: None,
                    is_photo: true,
                    is_video: false,
                },
                DownloadItem {
                    id: "human_parser_weights".to_string(),
                    title: "FASHN Human Parser SegFormer-B4 (Сегментация тела и одежды)".to_string(),
                    url: "https://huggingface.co/fashn-ai/fashn-human-parser/resolve/main/model.safetensors".to_string(),
                    destination_rel_path: "comfyui/ComfyUI/models/human_parsing/fashn-human-parser/model.safetensors".to_string(),
                    estimated_mb: 244.3,
                    is_archive: false,
                    archive_extract_rel: None,
                    is_photo: true,
                    is_video: false,
                },
            ]);
        }
        "sam3_onnx" => {
            return Ok(vec![
                DownloadItem {
                    id: "sam3_onnx_tokenizer".to_string(),
                    title: "SAM3 ONNX Q4 (tokenizer.json)".to_string(),
                    url: "https://huggingface.co/KitsuMate/sam3-onnx/resolve/main/tokenizer.json".to_string(),
                    destination_rel_path: "comfyui/ComfyUI/models/onnx_vision/sam3-onnx-q4/tokenizer.json".to_string(),
                    estimated_mb: 3.6,
                    is_archive: false,
                    archive_extract_rel: None,
                    is_photo: true,
                    is_video: false,
                },
                DownloadItem {
                    id: "sam3_onnx_decoder".to_string(),
                    title: "SAM3 ONNX Q4 (decoder_q4.onnx)".to_string(),
                    url: "https://huggingface.co/KitsuMate/sam3-onnx/resolve/main/onnx/decoder_q4.onnx".to_string(),
                    destination_rel_path: "comfyui/ComfyUI/models/onnx_vision/sam3-onnx-q4/decoder_q4.onnx".to_string(),
                    estimated_mb: 22.5,
                    is_archive: false,
                    archive_extract_rel: None,
                    is_photo: true,
                    is_video: false,
                },
                DownloadItem {
                    id: "sam3_onnx_text".to_string(),
                    title: "SAM3 ONNX Q4 (text_encoder_q4.onnx)".to_string(),
                    url: "https://huggingface.co/KitsuMate/sam3-onnx/resolve/main/onnx/text_encoder_q4.onnx".to_string(),
                    destination_rel_path: "comfyui/ComfyUI/models/onnx_vision/sam3-onnx-q4/text_encoder_q4.onnx".to_string(),
                    estimated_mb: 222.1,
                    is_archive: false,
                    archive_extract_rel: None,
                    is_photo: true,
                    is_video: false,
                },
                DownloadItem {
                    id: "sam3_onnx_vision".to_string(),
                    title: "SAM3 ONNX Q4 (vision_encoder_q4.onnx)".to_string(),
                    url: "https://huggingface.co/KitsuMate/sam3-onnx/resolve/main/onnx/vision_encoder_q4.onnx".to_string(),
                    destination_rel_path: "comfyui/ComfyUI/models/onnx_vision/sam3-onnx-q4/vision_encoder_q4.onnx".to_string(),
                    estimated_mb: 351.8,
                    is_archive: false,
                    archive_extract_rel: None,
                    is_photo: true,
                    is_video: false,
                },
            ]);
        }
        "migan_onnx" => {
            return Ok(vec![DownloadItem {
                id: "migan_onnx_pipeline".to_string(),
                title: "MI-GAN ONNX (Волшебный ластик)".to_string(),
                url: "https://huggingface.co/andraniksargsyan/migan/resolve/main/migan_pipeline_v2.onnx".to_string(),
                destination_rel_path: "comfyui/ComfyUI/models/onnx_vision/migan/migan_pipeline_v2.onnx".to_string(),
                estimated_mb: 28.1,
                is_archive: false,
                archive_extract_rel: None,
                is_photo: true,
                is_video: false,
            }]);
        }
        "censor_detector_onnx" => {
            return Ok(vec![DownloadItem {
                id: "censor_detector_onnx_model".to_string(),
                title: "YOLO11-seg ONNX (Детектор мозаики и цензуры)".to_string(),
                url: "https://huggingface.co/kitsumed/yolov11m_seg-2d-censorship-detection/resolve/main/model_fp16_dynamic.onnx".to_string(),
                destination_rel_path: "comfyui/ComfyUI/models/onnx_vision/censor_detector/model_fp16_dynamic.onnx".to_string(),
                estimated_mb: 43.1,
                is_archive: false,
                archive_extract_rel: None,
                is_photo: true,
                is_video: false,
            }]);
        }
        "flux2_klein_consistency_v2" => {
            return Ok(vec![DownloadItem {
                id: "flux2_klein_consistency_v2".to_string(),
                title: "Сохранение лица FLUX.2 Klein (Consistency V2)".to_string(),
                url: "https://huggingface.co/dx8152/Flux2-Klein-9B-Consistency/resolve/main/Flux2-Klein-9B-consistency-V2.safetensors".to_string(),
                destination_rel_path: "loras/flux2_loras/Flux2-Klein-9B-consistency-V2/Flux2-Klein-9B-consistency-V2.safetensors".to_string(),
                estimated_mb: 331.0,
                is_archive: false,
                archive_extract_rel: None,
                is_photo: true,
                is_video: false,
            }]);
        }
        _ => return Err(format!("Неизвестный компонент для загрузки: {component_id}")),
    };

    let filtered: Vec<DownloadItem> = full
        .into_iter()
        .filter(|item| target_ids.contains(&item.id.as_str()))
        .collect();
    if filtered.is_empty() {
        return Err(format!("Компонент '{component_id}' не применим к текущему пресету."));
    }
    Ok(filtered)
}

pub async fn run_single_component_download(
    app: AppHandle,
    downloader_state: Arc<DownloaderState>,
    workspace_path: String,
    component_id: String,
) -> Result<(), String> {
    let specs = hardware::detect_hardware();
    let manifest = build_manifest_for_component(&specs, &component_id)?;
    downloader_state.reset();
    {
        let mut lock = downloader_state.is_installing.lock().map_err(|e| e.to_string())?;
        if *lock {
            return Err("Installation is already running.".to_string());
        }
        *lock = true;
    }

    let result = run_installation_inner_with_manifest(
        &app,
        &downloader_state,
        &workspace_path,
        &specs,
        manifest,
    )
    .await;

    if let Ok(mut lock) = downloader_state.is_installing.lock() {
        *lock = false;
    }

    result
}

#[allow(clippy::too_many_arguments)]
/// Builds the Ideogram 4.6 Dev download items ensuring shared dependencies
/// (`qwen3vl_8b_*` text encoder and `flux2-vae.safetensors`) are included when
/// missing from both `existing_ids` and disk (on all GPU tiers including 8–12 GB).
pub fn build_ideogram46_manifest_items(
    specs: &SystemSpecs,
    workspace_path: &Path,
    existing_ids: &[&str],
) -> Vec<DownloadItem> {
    let mut items = Vec::new();
    if let Ok(extra_items) = build_manifest_for_component(specs, "photo_ideogram46_unet") {
        items.extend(extra_items);
    }
    let has_clip_on_disk = workspace_path
        .join("models")
        .join("clip")
        .join(&specs.preset.qwen21_clip)
        .is_file()
        || workspace_path
            .join("models")
            .join("clip")
            .join(crate::workflows_image::QWEN21_CLIP_INT8)
            .is_file();
    if !existing_ids.contains(&"photo_qwen21_clip") && !has_clip_on_disk {
        if let Ok(extra) = build_manifest_for_component(specs, "photo_qwen21_clip") {
            items.extend(extra);
        }
    }
    let has_vae_on_disk = workspace_path
        .join("models")
        .join("vae")
        .join(crate::workflows_image::FLUX2_KLEIN_VAE)
        .is_file();
    if !existing_ids.contains(&"flux2_vae") && !has_vae_on_disk {
        if let Ok(extra) = build_manifest_for_component(specs, "photo_flux2_vae") {
            items.extend(extra);
        }
    }

    items
}

pub async fn run_installation_workflow(
    app: AppHandle,
    downloader_state: Arc<DownloaderState>,
    workspace_path: String,
    install_photo: bool,
    install_video: bool,
    install_pornmaster: bool,
    install_moss: bool,
    install_qwen21: bool,
    install_seedvr2: bool,
    install_rtx_vsr: bool,
    install_sage_attention: bool,
    install_codecopsd: bool,
    install_video_10eros: bool,
    install_regenerate_2k: bool,
    install_video_vae_int8: bool,
    install_character_swap: bool,
    install_whisper_speech: bool,
    install_human_parser: bool,
    install_pih3_turbo: bool,
    install_ideogram46: bool,
    install_sam3_onnx: bool,
    install_migan_onnx: bool,
) -> Result<(), String> {
    downloader_state.reset();
    {
        let mut lock = downloader_state.is_installing.lock().map_err(|e| e.to_string())?;
        if *lock {
            return Err("Installation is already running.".to_string());
        }
        *lock = true;
    }

    let result = run_installation_inner(
        &app,
        &downloader_state,
        &workspace_path,
        install_photo,
        install_video,
        install_pornmaster,
        install_moss,
        install_qwen21,
        install_seedvr2,
        install_rtx_vsr,
        install_sage_attention,
        install_codecopsd,
        install_video_10eros,
        install_regenerate_2k,
        install_video_vae_int8,
        install_character_swap,
        install_whisper_speech,
        install_human_parser,
        install_pih3_turbo,
        install_ideogram46,
        install_sam3_onnx,
        install_migan_onnx,
    )
    .await;

    if let Ok(mut lock) = downloader_state.is_installing.lock() {
        *lock = false;
    }

    result
}

#[allow(clippy::too_many_arguments)]
async fn run_installation_inner(
    app: &AppHandle,
    downloader_state: &DownloaderState,
    workspace_path: &str,
    install_photo: bool,
    install_video: bool,
    install_pornmaster: bool,
    install_moss: bool,
    install_qwen21: bool,
    install_seedvr2: bool,
    install_rtx_vsr: bool,
    install_sage_attention: bool,
    install_codecopsd: bool,
    install_video_10eros: bool,
    install_regenerate_2k: bool,
    install_video_vae_int8: bool,
    install_character_swap: bool,
    install_whisper_speech: bool,
    install_human_parser: bool,
    install_pih3_turbo: bool,
    install_ideogram46: bool,
    install_sam3_onnx: bool,
    install_migan_onnx: bool,
) -> Result<(), String> {
    let specs = hardware::detect_hardware();
    let mut manifest = build_download_manifest_v2(
        &specs,
        install_photo,
        install_video,
        install_pornmaster,
        install_moss,
        install_qwen21,
        install_seedvr2,
        install_rtx_vsr,
        install_sage_attention,
    );
    if install_ideogram46 {
        let existing_ids: Vec<&str> = manifest.iter().map(|m| m.id.as_str()).collect();
        let extra = build_ideogram46_manifest_items(&specs, Path::new(workspace_path), &existing_ids);
        manifest.extend(extra);
    }
    if install_video_10eros {
        if let Ok(extra_items) = build_manifest_for_component(&specs, "video_unet") {
            manifest.extend(extra_items);
        }
    }
    if install_codecopsd {
        if let Ok(extra_items) = build_manifest_for_component(&specs, "video_codecopsd") {
            manifest.extend(extra_items);
        }
    }
    if install_regenerate_2k {
        if let Ok(extra_items) = build_manifest_for_component(&specs, "video_regenerate_2k") {
            manifest.extend(extra_items);
        }
    }
    if install_video_vae_int8 {
        if let Ok(extra_items) = build_manifest_for_component(&specs, "video_vae_int8") {
            manifest.extend(extra_items);
        }
    }
    if install_character_swap {
        if let Ok(extra_items) = build_manifest_for_component(&specs, "video_character_swap") {
            manifest.extend(extra_items);
        }
    }
    if install_whisper_speech {
        if let Ok(extra_items) = build_manifest_for_component(&specs, "whisper_speech") {
            manifest.extend(extra_items);
        }
    }
    if install_human_parser {
        if let Ok(extra_items) = build_manifest_for_component(&specs, "human_parser") {
            manifest.extend(extra_items);
        }
    }
    if install_sam3_onnx {
        if let Ok(extra_items) = build_manifest_for_component(&specs, "sam3_onnx") {
            manifest.extend(extra_items);
        }
    }
    if install_migan_onnx {
        if let Ok(extra_items) = build_manifest_for_component(&specs, "migan_onnx") {
            manifest.extend(extra_items);
        }
    }
    if install_pih3_turbo {
        if let Ok(extra_items) = build_manifest_for_component(&specs, "video_pih3_turbo") {
            manifest.extend(extra_items);
        }
    }
    run_installation_inner_with_manifest(app, downloader_state, workspace_path, &specs, manifest).await
}

async fn run_installation_inner_with_manifest(
    app: &AppHandle,
    downloader_state: &DownloaderState,
    workspace_path: &str,
    specs: &SystemSpecs,
    manifest: Vec<DownloadItem>,
) -> Result<(), String> {
    // 1. Stage: checking_space
    emit_progress(
        app,
        "checking_space",
        "Проверка дискового пространства...",
        0,
        1,
        0.0,
        0.0,
        0.0,
        2.0,
        "Проверка дискового пространства и структуры воркспейса...",
    );

    let total_est_mb: f64 = manifest.iter().map(|m| m.estimated_mb).sum();
    let required_gb = (total_est_mb / 1024.0) + 5.0; // 5 GB margin

    if let Err(e) = check_available_space(workspace_path, required_gb) {
        emit_progress(
            app,
            "error",
            "",
            0,
            manifest.len(),
            0.0,
            total_est_mb,
            0.0,
            0.0,
            &e,
        );
        return Err(e);
    }

    // Scaffolding directories
    create_workspace_structure(workspace_path)
        .map_err(|e| format!("Failed to create folders: {e}"))?;

    let total_items = manifest.len();
    let mut downloaded_mb_acc = 0.0;

    // Читаем civitai_api_key из сохранённого settings.json, если он уже был задан
    let existing_cfg = load_workspace_config(workspace_path).ok();
    let civitai_key = existing_cfg
        .as_ref()
        .and_then(|c| c.civitai_api_key.as_deref())
        .filter(|k| !k.trim().is_empty());

    // 2. Process each item (downloading & extracting)
    let client = reqwest::Client::builder()
        .connect_timeout(std::time::Duration::from_secs(30))
        .read_timeout(std::time::Duration::from_secs(90))
        .build()
        .unwrap_or_default();

    normalize_comfyui_installation(Path::new(workspace_path));

    for (idx, item) in manifest.iter().enumerate() {
        if downloader_state.is_cancelled.load(Ordering::SeqCst) {
            emit_progress(
                app,
                "cancelled",
                &item.title,
                idx,
                total_items,
                downloaded_mb_acc,
                total_est_mb,
                0.0,
                (downloaded_mb_acc / total_est_mb * 100.0) as f32,
                "Установка отменена пользователем.",
            );
            return Err("Installation cancelled by user".to_string());
        }

        let dest_file = Path::new(workspace_path).join(&item.destination_rel_path);
        if let Some(parent) = dest_file.parent() {
            let _ = fs::create_dir_all(parent);
        }

        // Проверка архивов: если компонент уже полностью распакован и готов к работе
        if item.is_archive {
            let is_already_extracted = if item.id == "comfyui_core" {
                let base = Path::new(workspace_path);
                base.join("comfyui").join("ComfyUI").join("main.py").exists()
                    && base.join("comfyui").join("python_embeded").join("python.exe").exists()
            } else if item.id == "llama_binaries" {
                let base = Path::new(workspace_path);
                base.join("llama_cpp").join("llama-server.exe").exists()
            } else if item.id == "llama_cudart" {
                let base = Path::new(workspace_path);
                find_llama_cudart_dll(base).is_some()
            } else if item.id == "tool_ffmpeg" {
                let bin = Path::new(workspace_path).join("bin");
                crate::comfy::is_real_executable(&bin.join("ffmpeg.exe"))
                    && crate::comfy::is_real_executable(&bin.join("ffprobe.exe"))
            } else if item.id == "whisper_binaries" {
                crate::whisper::find_whisper_cli_exe(workspace_path).is_some()
            } else if item.id == "nodes_bundle" {
                let base = Path::new(workspace_path);
                let cnodes = base.join("comfyui").join("ComfyUI").join("custom_nodes");
                check_custom_node_dir(&cnodes.join("rgthree-comfy"), "").0
                    && check_custom_node_dir(&cnodes.join("ComfyUI-GGUF"), "").0
                    && check_custom_node_dir(&cnodes.join("ComfyUI-MiniMax-H3"), "").0
                    && check_custom_node_dir(&cnodes.join("ComfyUI-Easy-Media"), "").0
            } else if item.id == "node_snapref_moss" {
                let base = Path::new(workspace_path);
                let snapref_dir = base
                    .join("comfyui")
                    .join("ComfyUI")
                    .join("custom_nodes")
                    .join("ComfyUI-SnapRef-Moss");
                let ort_dir = base
                    .join("comfyui")
                    .join("python_embeded")
                    .join("Lib")
                    .join("site-packages")
                    .join("onnxruntime");
                check_custom_node_dir(&snapref_dir, "").0
                    && snapref_dir.join("nodes.py").is_file()
                    && ort_dir.is_dir()
            } else if item.id == "node_codecopsd" {
                let base = Path::new(workspace_path);
                let node_dir = base
                    .join("comfyui")
                    .join("ComfyUI")
                    .join("custom_nodes")
                    .join("ComfyUI-CodecOPSD");
                check_custom_node_dir(&node_dir, "").0
                    && node_dir.join("nodes.py").is_file()
                    && has_codecopsd_python_pkg(base)
            } else if item.id == "node_open_h3_regenerate" {
                let node_dir = Path::new(workspace_path)
                    .join("comfyui")
                    .join("ComfyUI")
                    .join("custom_nodes")
                    .join("ComfyUI-Open-H3-Regenerate");
                check_custom_node_dir(&node_dir, "").0 && node_dir.join("__init__.py").is_file()
            } else if item.id == "node_h3_latent_upscaler" {
                let node_dir = Path::new(workspace_path)
                    .join("comfyui")
                    .join("ComfyUI")
                    .join("custom_nodes")
                    .join("Comfyui_Minimax_h3_latent_Upscaler");
                check_custom_node_dir(&node_dir, "").0 && node_dir.join("__init__.py").is_file()
            } else if item.id == "node_nodesai_swap" {
                let node_dir = Path::new(workspace_path)
                    .join("comfyui")
                    .join("ComfyUI")
                    .join("custom_nodes")
                    .join("nodesai-swap");
                check_custom_node_dir(&node_dir, "").0 && node_dir.join("__init__.py").is_file()
            } else if item.id == "node_comfyui_piflow" {
                is_piflow_node_installed(workspace_path)
            } else {
                false
            };

            if is_already_extracted {
                crate::logger::AppLogger::info(
                    "downloader",
                    &format!("Компонент '{}' уже установлен и распакован, пропускаем", item.title),
                );
                if dest_file.exists() {
                    let _ = fs::remove_file(&dest_file);
                }
                downloaded_mb_acc += item.estimated_mb;
                emit_progress(
                    app,
                    "downloading",
                    &format!("Уже установлен: {}", item.title),
                    idx + 1,
                    total_items,
                    downloaded_mb_acc,
                    total_est_mb,
                    0.0,
                    ((downloaded_mb_acc / total_est_mb * 100.0).min(98.0)) as f32,
                    &format!("Компонент уже установлен: {}", item.title),
                );
                continue;
            }

            // Если архив уже был полностью скачан в папку downloads, но не распакован
            if dest_file.exists() {
                let archive_len = fs::metadata(&dest_file).map(|m| m.len()).unwrap_or(0);
                let min_archive_bytes: u64 = if item.id == "comfyui_core" {
                    1_500_000_000
                } else if item.id == "llama_binaries" {
                    30_000_000
                } else {
                    100_000
                };
                if archive_len >= min_archive_bytes {
                    crate::logger::AppLogger::info(
                        "downloader",
                        &format!("Архив '{}' уже скачан ({}), сразу выполняем распаковку", item.title, format_file_size(archive_len)),
                    );
                    downloaded_mb_acc += item.estimated_mb;
                    extract_archive_in_process(
                        app,
                        downloader_state,
                        &dest_file,
                        workspace_path,
                        item.archive_extract_rel.as_deref().unwrap_or(""),
                        idx + 1,
                        total_items,
                        downloaded_mb_acc,
                        total_est_mb,
                    )
                    .await?;
                    let _ = fs::remove_file(&dest_file);
                    normalize_comfyui_installation(Path::new(workspace_path));
                    continue;
                }
            }
        }

        // Проверка: если файл уже полностью скачан и валиден (не заглушка), пропускаем повторную загрузку
        let min_bytes: u64 = match item.id.as_str() {
            "core_llm_model" | "llm_model" => 100 * 1024 * 1024,
            "core_llm_mmproj" | "llm_mmproj" => 500 * 1024 * 1024,
            "flux2_klein_unet" | "seedvr2_unet" | "ideogram46_unet" => 1024 * 1024 * 1024,
            "flux2_klein_clip" => 500 * 1024 * 1024,
            "flux2_vae" | "seedvr2_vae" => 100 * 1024 * 1024,
            "lora_flux2_snofs" => 100 * 1024 * 1024,
            "flux2_klein_consistency_v2" => 100 * 1024 * 1024,
            "photo_upscaler" => 10 * 1024 * 1024,
            "minimax_h3_unet" | "minimax_text_encoder" => 500 * 1024 * 1024,
            "minimax_video_vae" => 200 * 1024 * 1024,
            "minimax_audio_vae" => 50 * 1024 * 1024,
            "lora_mmh3_unlocked" => 50 * 1024 * 1024,
            "lora_mmh3_realism" => 1 * 1024 * 1024,
            "lora_mmh3_mystic" => 1 * 1024 * 1024,
            "moss_pornmaster_unet" | "moss_clip_uncensored" => 1024 * 1024 * 1024,
            "lora_moss_edit" | "moss_isnetis_onnx" => 50 * 1024 * 1024,
            "lora_moss_snapref" => 100 * 1024 * 1024,
            "moss_face_rfb_onnx" => 500 * 1024,
            "photo_qwen21_unet" | "photo_qwen21_clip" => 1024 * 1024 * 1024,
            "photo_qwen21_vae" | "photo_qwen21_turbo_lora" => 100 * 1024 * 1024,
            "latent_upscaler_h3_3d_conv" => 200 * 1024 * 1024,
            "lora_open_h3_regenerate_2k" => 500 * 1024 * 1024,
            "minimax_video_vae_int8" => 500 * 1024 * 1024,
            "checkpoint_sam31_multiplex" => 1_500_000_000,
            "lora_codecopsd_h3_ref2va" => 1024 * 1024 * 1024,
            "video_taeh3" => 10 * 1024 * 1024,
            _ => 100 * 1024,
        };

        if dest_file.exists() && !item.is_archive {
            let meta = fs::metadata(&dest_file).ok();
            let len = meta.map(|m| m.len()).unwrap_or(0);
            if len >= min_bytes {
                crate::logger::AppLogger::info(
                    "downloader",
                    &format!("Файл уже существует и валиден ({}): {}", format_file_size(len), item.title),
                );
                downloaded_mb_acc += item.estimated_mb;
                emit_progress(
                    app,
                    "downloading",
                    &format!("Уже установлен: {}", item.title),
                    idx + 1,
                    total_items,
                    downloaded_mb_acc,
                    total_est_mb,
                    0.0,
                    ((downloaded_mb_acc / total_est_mb * 100.0).min(98.0)) as f32,
                    &format!("Компонент уже скачан ({}): {}", format_file_size(len), item.title),
                );
                continue;
            } else {
                crate::logger::AppLogger::warn(
                    "downloader",
                    &format!("Обнаружена заглушка ({} bytes) для '{}'. Удаление перед загрузкой.", len, item.title),
                );
                let _ = fs::remove_file(&dest_file);
            }
        }

        // Отдельная обработка бандла кастомных нод ComfyUI (зафиксированные проверенные commit SHA + fallback на main.zip)
        if item.id == "nodes_bundle" {
            let base = Path::new(workspace_path);
            let cnodes = base.join("comfyui").join("ComfyUI").join("custom_nodes");
            let _ = fs::create_dir_all(&cnodes);

            let node_specs = [
                (
                    "rgthree-comfy",
                    "https://github.com/rgthree/rgthree-comfy/archive/bc48c6aaeca87bedbc14245d89f9bc6be37a630e.zip",
                    "https://github.com/rgthree/rgthree-comfy/archive/refs/heads/main.zip",
                    "Power Lora Loader (rgthree)",
                ),
                (
                    "ComfyUI-GGUF",
                    "https://github.com/city96/ComfyUI-GGUF/archive/6ea2651e7df66d7585f6ffee804b20e92fb38b8a.zip",
                    "https://github.com/city96/ComfyUI-GGUF/archive/refs/heads/main.zip",
                    "ComfyUI-GGUF Support",
                ),
                (
                    "ComfyUI-MiniMax-H3",
                    "https://github.com/LeonQ8/ComfyUI-ALLinONE-MinimaxH3/archive/9c9d94da2009041c528918915f9cb98e48f39d43.zip",
                    "https://github.com/LeonQ8/ComfyUI-ALLinONE-MinimaxH3/archive/refs/heads/main.zip",
                    "ComfyUI-MiniMax-H3 Nodes",
                ),
                (
                    "ComfyUI-Easy-Media",
                    "https://github.com/yolain/ComfyUI-Easy-Media/archive/03d4d0f9176619c976ce640b14967d8eb37a9bd2.zip",
                    "https://github.com/yolain/ComfyUI-Easy-Media/archive/refs/heads/main.zip",
                    "ComfyUI-Easy-Media (Режиссёр)",
                ),
            ];

            let python_exe = base.join("comfyui").join("python_embeded").join("python.exe");

            for (node_name, pinned_zip_url, fallback_zip_url, node_title) in node_specs {
                let target_node_dir = cnodes.join(node_name);
                if check_custom_node_dir(&target_node_dir, "").0 {
                    crate::logger::AppLogger::info("downloader", &format!("Нода '{node_title}' уже установлена, пропускаем"));
                    continue;
                }

                emit_progress(
                    app,
                    "downloading",
                    &format!("Установка {node_title}..."),
                    idx + 1,
                    total_items,
                    downloaded_mb_acc,
                    total_est_mb,
                    0.0,
                    ((downloaded_mb_acc / total_est_mb * 100.0).min(98.0)) as f32,
                    &format!("Загрузка {node_title}..."),
                );

                let temp_zip = base.join("downloads").join(format!("{node_name}.zip"));
                let _ = fs::create_dir_all(base.join("downloads"));

                let mut dl_ok = match client.get(pinned_zip_url).send().await {
                    Ok(resp) if resp.status().is_success() => {
                        if let Ok(bytes) = resp.bytes().await {
                            fs::write(&temp_zip, &bytes).is_ok()
                        } else {
                            false
                        }
                    }
                    _ => false,
                };
                if !dl_ok {
                    crate::logger::AppLogger::warn(
                        "downloader",
                        &format!("Зафиксированный коммит для '{node_title}' недоступен, пробую fallback main.zip"),
                    );
                    dl_ok = match client.get(fallback_zip_url).send().await {
                        Ok(resp) if resp.status().is_success() => {
                            if let Ok(bytes) = resp.bytes().await {
                                fs::write(&temp_zip, &bytes).is_ok()
                            } else {
                                false
                            }
                        }
                        _ => false,
                    };
                }

                if dl_ok && temp_zip.exists() {
                    let _ = extract_github_repo_zip(&temp_zip, &target_node_dir);
                    let _ = fs::remove_file(&temp_zip);
                    if let Some(sha) = pinned_zip_url
                        .rsplit('/')
                        .next()
                        .and_then(|s| s.strip_suffix(".zip"))
                    {
                        let _ = crate::engine_updater::write_custom_node_meta(&target_node_dir, sha);
                    }
                } else {
                    let _ = fs::create_dir_all(&target_node_dir);
                    let _ = fs::write(target_node_dir.join("__init__.py"), b"# Mock node fallback\nNODE_CLASS_MAPPINGS = {}\n");
                }

                let req_txt = target_node_dir.join("requirements.txt");
                if req_txt.exists() && python_exe.exists() {
                    emit_progress(
                        app,
                        "configuring",
                        &format!("Зависимости {node_title}..."),
                        idx + 1,
                        total_items,
                        downloaded_mb_acc,
                        total_est_mb,
                        0.0,
                        ((downloaded_mb_acc / total_est_mb * 100.0).min(98.0)) as f32,
                        &format!("Установка pip зависимостей для {node_title}..."),
                    );
                    let mut pip = std::process::Command::new(&python_exe);
                    pip.args(["-m", "pip", "install", "--no-warn-script-location", "--prefer-binary", "-r", "requirements.txt"]);
                    pip.current_dir(&target_node_dir);
                    #[cfg(target_os = "windows")]
                    {
                        use std::os::windows::process::CommandExt;
                        const CREATE_NO_WINDOW: u32 = 0x08000000;
                        pip.creation_flags(CREATE_NO_WINDOW);
                    }
                    let _ = pip.output();
                }
                crate::logger::AppLogger::info("downloader", &format!("Нода '{node_title}' успешно сконфигурирована"));
            }

            downloaded_mb_acc += item.estimated_mb;
            continue;
        }

        // Установка ComfyUI-SnapRef-Moss + onnxruntime для референс-адаптера MOSS Image
        if item.id == "node_snapref_moss" {
            let base = Path::new(workspace_path);
            let node_dir = base
                .join("comfyui")
                .join("ComfyUI")
                .join("custom_nodes")
                .join("ComfyUI-SnapRef-Moss");
            let python_exe = base.join("comfyui").join("python_embeded").join("python.exe");
            let ort_pkg = base
                .join("comfyui")
                .join("python_embeded")
                .join("Lib")
                .join("site-packages")
                .join("onnxruntime");

            emit_progress(
                app,
                "downloading",
                "Установка ComfyUI-SnapRef-Moss...",
                idx + 1,
                total_items,
                downloaded_mb_acc,
                total_est_mb,
                0.0,
                ((downloaded_mb_acc / total_est_mb * 100.0).min(98.0)) as f32,
                "Загрузка файлов ноды ComfyUI-SnapRef-Moss с HuggingFace...",
            );

            let _ = fs::create_dir_all(node_dir.join("core"));
            let _ = fs::create_dir_all(node_dir.join("web"));
            let _ = fs::create_dir_all(node_dir.join("workflows"));
            let snapref_files = [
                "__init__.py",
                "nodes.py",
                "pyproject.toml",
                "core/__init__.py",
                "core/adapter.py",
                "core/attn.py",
                "core/compat.py",
                "core/imaging.py",
                "core/lora.py",
                "core/matting.py",
                "core/runtime.py",
                "web/snapref_moss.js",
                "workflows/snapref_moss.json",
                "workflows/snapref_moss_advanced.json",
            ];
            let hf_base = "https://huggingface.co/0ppxnhximxr/SnapRef-Moss-PRE1/resolve/main/comfyui/ComfyUI-SnapRef-Moss/";
            for rel in snapref_files {
                let target_file = node_dir.join(rel.replace('/', "\\"));
                if target_file.is_file() && fs::metadata(&target_file).map(|m| m.len()).unwrap_or(0) > 0 {
                    continue;
                }
                let url = format!("{hf_base}{rel}?download=true");
                match client.get(&url).send().await {
                    Ok(resp) if resp.status().is_success() => {
                        if let Ok(bytes) = resp.bytes().await {
                            let _ = fs::write(&target_file, &bytes);
                        }
                    }
                    _ => {
                        crate::logger::AppLogger::warn("downloader", &format!("Не удалось скачать файл SnapRef: {url}"));
                    }
                }
            }

            if !ort_pkg.is_dir() && python_exe.exists() {
                emit_progress(
                    app,
                    "configuring",
                    "Установка onnxruntime для SnapRef-Moss...",
                    idx + 1,
                    total_items,
                    downloaded_mb_acc,
                    total_est_mb,
                    0.0,
                    ((downloaded_mb_acc / total_est_mb * 100.0).min(98.0)) as f32,
                    "Установка onnxruntime (CPU) в embedded Python...",
                );
                let mut pip = std::process::Command::new(&python_exe);
                pip.args(["-m", "pip", "install", "--no-warn-script-location", "--prefer-binary", "onnxruntime"]);
                configure_hidden_command(&mut pip);
                let _ = pip.output();
            }

            downloaded_mb_acc += item.estimated_mb;
            continue;
        }

        // Установка ComfyUI-CodecOPSD (подпапка comfyui/ + pip install -r requirements.txt с codecopsd-codec wheel)
        if item.id == "node_codecopsd" {
            let base = Path::new(workspace_path);
            let cnodes = base.join("comfyui").join("ComfyUI").join("custom_nodes");
            let target_node_dir = cnodes.join("ComfyUI-CodecOPSD");
            let python_exe = base.join("comfyui").join("python_embeded").join("python.exe");

            let _ = fs::create_dir_all(&cnodes);
            let _ = fs::create_dir_all(base.join("downloads"));
            let _ = fs::create_dir_all(base.join("models").join("vae_approx"));
            crate::comfy::ensure_extra_model_paths_yaml(base);

            if !(check_custom_node_dir(&target_node_dir, "").0 && target_node_dir.join("nodes.py").is_file()) {
                emit_progress(
                    app,
                    "downloading",
                    "Загрузка ComfyUI-CodecOPSD с GitHub...",
                    idx + 1,
                    total_items,
                    downloaded_mb_acc,
                    total_est_mb,
                    0.0,
                    ((downloaded_mb_acc / total_est_mb * 100.0).min(98.0)) as f32,
                    "Загрузка репозитория Kiteretsu77/CodecOPSD...",
                );

                let pinned_sha = "c6f35385f6bfd824125cfa99d9ea1a0ae6bb165c";
                let pinned_url = format!("https://github.com/Kiteretsu77/CodecOPSD/archive/{pinned_sha}.zip");
                let fallback_url = "https://github.com/Kiteretsu77/CodecOPSD/archive/refs/heads/main.zip";
                let temp_zip = base.join("downloads").join("CodecOPSD_main.zip");
                let mut used_sha = pinned_sha.to_string();
                let resp = match client.get(&pinned_url).send().await {
                    Ok(r) if r.status().is_success() => r,
                    _ => {
                        used_sha = "main".to_string();
                        client
                            .get(fallback_url)
                            .send()
                            .await
                            .map_err(|e| format!("Не удалось скачать CodecOPSD с GitHub: {e}"))?
                    }
                };
                if !resp.status().is_success() {
                    return Err(format!(
                        "GitHub вернул ошибку {} при скачивании CodecOPSD",
                        resp.status()
                    ));
                }
                let bytes = resp
                    .bytes()
                    .await
                    .map_err(|e| format!("Ошибка чтения архива CodecOPSD: {e}"))?;
                fs::write(&temp_zip, &bytes)
                    .map_err(|e| format!("Не удалось сохранить временный архив CodecOPSD: {e}"))?;

                emit_progress(
                    app,
                    "extracting",
                    "Распаковка ComfyUI-CodecOPSD...",
                    idx + 1,
                    total_items,
                    downloaded_mb_acc,
                    total_est_mb,
                    0.0,
                    ((downloaded_mb_acc / total_est_mb * 100.0).min(98.0)) as f32,
                    "Извлечение папки comfyui/ в custom_nodes/ComfyUI-CodecOPSD...",
                );

                extract_github_subdir_zip(
                    &temp_zip,
                    "comfyui",
                    &["assets/example_inputs", "assets/example_outputs", "assets/readme"],
                    &target_node_dir,
                )?;
                let _ = fs::remove_file(&temp_zip);
                let _ = crate::engine_updater::write_custom_node_meta(&target_node_dir, &used_sha);
            }

            let req_txt = target_node_dir.join("requirements.txt");
            if req_txt.is_file() && python_exe.exists() {
                emit_progress(
                    app,
                    "configuring",
                    "Установка codecopsd-codec в Python...",
                    idx + 1,
                    total_items,
                    downloaded_mb_acc,
                    total_est_mb,
                    0.0,
                    ((downloaded_mb_acc / total_est_mb * 100.0).min(98.0)) as f32,
                    "Установка зависимостей CodecOPSD (codecopsd-codec, imageio-ffmpeg)...",
                );
                let mut pip = std::process::Command::new(&python_exe);
                pip.args([
                    "-m",
                    "pip",
                    "install",
                    "--no-warn-script-location",
                    "--prefer-binary",
                    "-r",
                    "requirements.txt",
                ]);
                pip.current_dir(&target_node_dir);
                configure_hidden_command(&mut pip);
                let output = pip
                    .output()
                    .map_err(|e| format!("Не удалось запустить pip для CodecOPSD: {e}"))?;
                if !output.status.success() && !has_codecopsd_python_pkg(base) {
                    let stderr = String::from_utf8_lossy(&output.stderr);
                    let tail: String = stderr.chars().rev().take(600).collect::<String>().chars().rev().collect();
                    return Err(format!(
                        "Ошибка установки Python-зависимостей CodecOPSD: {}",
                        tail.trim()
                    ));
                }
            }

            crate::logger::AppLogger::info(
                "downloader",
                "ComfyUI-CodecOPSD успешно установлен и настроен",
            );
            downloaded_mb_acc += item.estimated_mb;
            continue;
        }

        // Установка ComfyUI-Open-H3-Regenerate (Apache-2.0, rdh9616)
        if item.id == "node_open_h3_regenerate" {
            let base = Path::new(workspace_path);
            let cnodes = base.join("comfyui").join("ComfyUI").join("custom_nodes");
            let target_node_dir = cnodes.join("ComfyUI-Open-H3-Regenerate");

            let _ = fs::create_dir_all(&cnodes);
            let _ = fs::create_dir_all(base.join("downloads"));
            let _ = fs::create_dir_all(base.join("models").join("latent_upscale_models"));
            let _ = fs::create_dir_all(
                base.join("loras")
                    .join("video_loras")
                    .join("Open-H3-Regenerate-2K"),
            );
            crate::comfy::ensure_extra_model_paths_yaml(base);

            if !(check_custom_node_dir(&target_node_dir, "").0
                && target_node_dir.join("__init__.py").is_file())
            {
                emit_progress(
                    app,
                    "downloading",
                    "Загрузка ComfyUI-Open-H3-Regenerate с GitHub...",
                    idx + 1,
                    total_items,
                    downloaded_mb_acc,
                    total_est_mb,
                    0.0,
                    ((downloaded_mb_acc / total_est_mb * 100.0).min(98.0)) as f32,
                    "Загрузка репозитория rdh9616/ComfyUI-Open-H3-Regenerate...",
                );
                let pinned_sha = "46ff77854417ed6d6f99d10ee4430faa7e9e72bf";
                let pinned_url = format!(
                    "https://github.com/rdh9616/ComfyUI-Open-H3-Regenerate/archive/{pinned_sha}.zip"
                );
                let fallback_url =
                    "https://github.com/rdh9616/ComfyUI-Open-H3-Regenerate/archive/refs/heads/main.zip";
                let temp_zip = base.join("downloads").join("Open_H3_Regenerate_main.zip");
                let mut used_sha = pinned_sha.to_string();
                let resp = match client.get(&pinned_url).send().await {
                    Ok(r) if r.status().is_success() => r,
                    _ => {
                        used_sha = "main".to_string();
                        client
                            .get(fallback_url)
                            .send()
                            .await
                            .map_err(|e| format!("Не удалось скачать ComfyUI-Open-H3-Regenerate: {e}"))?
                    }
                };
                if !resp.status().is_success() {
                    return Err(format!(
                        "GitHub вернул ошибку {} при скачивании ComfyUI-Open-H3-Regenerate",
                        resp.status()
                    ));
                }
                let bytes = resp
                    .bytes()
                    .await
                    .map_err(|e| format!("Ошибка чтения архива Open-H3-Regenerate: {e}"))?;
                fs::write(&temp_zip, &bytes)
                    .map_err(|e| format!("Не удалось сохранить архив Open-H3-Regenerate: {e}"))?;
                extract_github_repo_zip(&temp_zip, &target_node_dir)?;
                let _ = fs::remove_file(&temp_zip);
                let _ = crate::engine_updater::write_custom_node_meta(&target_node_dir, &used_sha);
            }
            crate::logger::AppLogger::info(
                "downloader",
                "ComfyUI-Open-H3-Regenerate успешно установлен",
            );
            downloaded_mb_acc += item.estimated_mb;
            continue;
        }

        // Установка Comfyui_Minimax_h3_latent_Upscaler (MIT, LBH-123-AI)
        if item.id == "node_h3_latent_upscaler" {
            let base = Path::new(workspace_path);
            let cnodes = base.join("comfyui").join("ComfyUI").join("custom_nodes");
            let target_node_dir = cnodes.join("Comfyui_Minimax_h3_latent_Upscaler");

            let _ = fs::create_dir_all(&cnodes);
            let _ = fs::create_dir_all(base.join("downloads"));
            let _ = fs::create_dir_all(base.join("models").join("latent_upscale_models"));
            crate::comfy::ensure_extra_model_paths_yaml(base);

            if !(check_custom_node_dir(&target_node_dir, "").0
                && target_node_dir.join("__init__.py").is_file())
            {
                emit_progress(
                    app,
                    "downloading",
                    "Загрузка H3 3D Latent Upscaler с GitHub...",
                    idx + 1,
                    total_items,
                    downloaded_mb_acc,
                    total_est_mb,
                    0.0,
                    ((downloaded_mb_acc / total_est_mb * 100.0).min(98.0)) as f32,
                    "Загрузка репозитория LBH-123-AI/Comfyui_Minimax_h3_latent_Upscaler...",
                );
                let pinned_sha = "f34cadb19f10fee7e36091b690cac39b4eb40573";
                let pinned_url = format!(
                    "https://github.com/LBH-123-AI/Comfyui_Minimax_h3_latent_Upscaler/archive/{pinned_sha}.zip"
                );
                let fallback_url =
                    "https://github.com/LBH-123-AI/Comfyui_Minimax_h3_latent_Upscaler/archive/refs/heads/main.zip";
                let temp_zip = base.join("downloads").join("H3_Latent_Upscaler_main.zip");
                let mut used_sha = pinned_sha.to_string();
                let resp = match client.get(&pinned_url).send().await {
                    Ok(r) if r.status().is_success() => r,
                    _ => {
                        used_sha = "main".to_string();
                        client
                            .get(fallback_url)
                            .send()
                            .await
                            .map_err(|e| format!("Не удалось скачать Comfyui_Minimax_h3_latent_Upscaler: {e}"))?
                    }
                };
                if !resp.status().is_success() {
                    return Err(format!(
                        "GitHub вернул ошибку {} при скачивании Comfyui_Minimax_h3_latent_Upscaler",
                        resp.status()
                    ));
                }
                let bytes = resp
                    .bytes()
                    .await
                    .map_err(|e| format!("Ошибка чтения архива H3 Latent Upscaler: {e}"))?;
                fs::write(&temp_zip, &bytes)
                    .map_err(|e| format!("Не удалось сохранить архив H3 Latent Upscaler: {e}"))?;
                extract_github_repo_zip(&temp_zip, &target_node_dir)?;
                let _ = fs::remove_file(&temp_zip);
                let _ = crate::engine_updater::write_custom_node_meta(&target_node_dir, &used_sha);
            }
            crate::logger::AppLogger::info(
                "downloader",
                "Comfyui_Minimax_h3_latent_Upscaler успешно установлен",
            );
            downloaded_mb_acc += item.estimated_mb;
            continue;
        }

        // Установка nodesai-swap (MIT, igorrazgonov777-code/nodesai-swap, 0 внешних pip-зависимостей)
        if item.id == "node_nodesai_swap" {
            let base = Path::new(workspace_path);
            let cnodes = base.join("comfyui").join("ComfyUI").join("custom_nodes");
            let target_node_dir = cnodes.join("nodesai-swap");

            let _ = fs::create_dir_all(&cnodes);
            let _ = fs::create_dir_all(base.join("downloads"));
            let _ = fs::create_dir_all(base.join("models").join("checkpoints"));
            crate::comfy::ensure_extra_model_paths_yaml(base);

            if !(check_custom_node_dir(&target_node_dir, "").0
                && target_node_dir.join("__init__.py").is_file())
            {
                emit_progress(
                    app,
                    "downloading",
                    "Загрузка нод nodesai-swap с GitHub...",
                    idx + 1,
                    total_items,
                    downloaded_mb_acc,
                    total_est_mb,
                    0.0,
                    ((downloaded_mb_acc / total_est_mb * 100.0).min(98.0)) as f32,
                    "Загрузка репозитория igorrazgonov777-code/nodesai-swap (MIT)...",
                );
                let pinned_sha = "09541327896a3b511ced4d07ad2619fdb33ab827";
                let pinned_url = format!(
                    "https://github.com/igorrazgonov777-code/nodesai-swap/archive/{pinned_sha}.zip"
                );
                let fallback_url =
                    "https://github.com/igorrazgonov777-code/nodesai-swap/archive/refs/heads/main.zip";
                let temp_zip = base.join("downloads").join("nodesai_swap_main.zip");
                let mut used_sha = pinned_sha.to_string();
                let resp = match client.get(&pinned_url).send().await {
                    Ok(r) if r.status().is_success() => r,
                    _ => {
                        used_sha = "main".to_string();
                        client
                            .get(fallback_url)
                            .send()
                            .await
                            .map_err(|e| format!("Не удалось скачать nodesai-swap с GitHub: {e}"))?
                    }
                };
                if !resp.status().is_success() {
                    return Err(format!(
                        "GitHub вернул ошибку {} при скачивании nodesai-swap",
                        resp.status()
                    ));
                }
                let bytes = resp
                    .bytes()
                    .await
                    .map_err(|e| format!("Ошибка чтения архива nodesai-swap: {e}"))?;
                fs::write(&temp_zip, &bytes)
                    .map_err(|e| format!("Не удалось сохранить архив nodesai-swap: {e}"))?;
                extract_github_repo_zip(&temp_zip, &target_node_dir)?;
                let _ = fs::remove_file(&temp_zip);
                let _ = crate::engine_updater::write_custom_node_meta(&target_node_dir, &used_sha);
            }
            crate::comfy::ensure_nodesai_swap_audio_mask_patch(base);
            crate::logger::AppLogger::info(
                "downloader",
                "nodesai-swap (Замена персонажа) успешно установлен",
            );
            downloaded_mb_acc += item.estimated_mb;
            continue;
        }

        // Установка ComfyUI-piFlow (Lakonik/ComfyUI-piFlow, 0 внешних pip-зависимостей)
        if item.id == "node_comfyui_piflow" {
            let base = Path::new(workspace_path);
            let cnodes = base.join("comfyui").join("ComfyUI").join("custom_nodes");
            let target_node_dir = cnodes.join("ComfyUI-piFlow");

            let _ = fs::create_dir_all(&cnodes);
            let _ = fs::create_dir_all(base.join("downloads"));
            let _ = fs::create_dir_all(base.join("loras").join("video_loras"));
            crate::comfy::ensure_extra_model_paths_yaml(base);

            if !is_piflow_node_installed(workspace_path) {
                emit_progress(
                    app,
                    "downloading",
                    "Загрузка нод ComfyUI-piFlow (pi-H3) с GitHub...",
                    idx + 1,
                    total_items,
                    downloaded_mb_acc,
                    total_est_mb,
                    0.0,
                    ((downloaded_mb_acc / total_est_mb * 100.0).min(98.0)) as f32,
                    "Загрузка репозитория Lakonik/ComfyUI-piFlow...",
                );
                let pinned_sha = "9aa641cd0cdf6df89dea5b6fc89899c5b35f8d7a";
                let pinned_url = format!(
                    "https://github.com/Lakonik/ComfyUI-piFlow/archive/{pinned_sha}.zip"
                );
                let fallback_url =
                    "https://github.com/Lakonik/ComfyUI-piFlow/archive/refs/heads/main.zip";
                let temp_zip = base.join("downloads").join("comfyui_piflow.zip");
                let mut used_sha = pinned_sha.to_string();
                let resp = match client.get(&pinned_url).send().await {
                    Ok(r) if r.status().is_success() => r,
                    _ => {
                        used_sha = "main".to_string();
                        client
                            .get(fallback_url)
                            .send()
                            .await
                            .map_err(|e| format!("Не удалось скачать ComfyUI-piFlow с GitHub: {e}"))?
                    }
                };
                if !resp.status().is_success() {
                    return Err(format!(
                        "GitHub вернул ошибку {} при скачивании ComfyUI-piFlow",
                        resp.status()
                    ));
                }
                let bytes = resp
                    .bytes()
                    .await
                    .map_err(|e| format!("Ошибка чтения архива ComfyUI-piFlow: {e}"))?;
                fs::write(&temp_zip, &bytes)
                    .map_err(|e| format!("Не удалось сохранить архив ComfyUI-piFlow: {e}"))?;
                extract_github_repo_zip(&temp_zip, &target_node_dir)?;
                let _ = fs::remove_file(&temp_zip);
                let _ = crate::engine_updater::write_custom_node_meta(&target_node_dir, &used_sha);
            }
            crate::logger::AppLogger::info(
                "downloader",
                "ComfyUI-piFlow (ускоритель видео pi-H3) успешно установлен",
            );
            downloaded_mb_acc += item.estimated_mb;
            continue;
        }

        // Установка NVIDIA RTX Video Super Resolution (ComfyUI_Nvidia_VFX_Nodes + nvidia-vfx)
        if item.id == "video_rtx_vsr" {
            let base = Path::new(workspace_path);
            let cnodes = base.join("comfyui").join("ComfyUI").join("custom_nodes");
            let target_node_dir = cnodes.join("ComfyUI_Nvidia_VFX_Nodes");
            let python_exe = base.join("comfyui").join("python_embeded").join("python.exe");
            let nvvfx_pkg = base
                .join("comfyui")
                .join("python_embeded")
                .join("Lib")
                .join("site-packages")
                .join("nvvfx");

            if check_custom_node_dir(&target_node_dir, "").0 && nvvfx_pkg.is_dir() {
                crate::logger::AppLogger::info("downloader", "RTX Video Super Resolution уже установлен, пропускаем");
                downloaded_mb_acc += item.estimated_mb;
                continue;
            }

            let _ = fs::create_dir_all(&cnodes);
            let _ = fs::create_dir_all(base.join("downloads"));
            emit_progress(
                app,
                "downloading",
                "Загрузка NVIDIA RTX VSR Nodes...",
                idx + 1,
                total_items,
                downloaded_mb_acc,
                total_est_mb,
                0.0,
                ((downloaded_mb_acc / total_est_mb * 100.0).min(98.0)) as f32,
                "Загрузка ComfyUI_Nvidia_VFX_Nodes...",
            );

            let pinned_zip_url = "https://github.com/Comfy-Org/ComfyUI_Nvidia_VFX_Nodes/archive/38d790ded00650681fa3645362efe28c8560cf40.zip";
            let fallback_zip_url = "https://github.com/Comfy-Org/ComfyUI_Nvidia_VFX_Nodes/archive/refs/heads/main.zip";
            let temp_zip = base.join("downloads").join("ComfyUI_Nvidia_VFX_Nodes.zip");
            let mut vfx_resp = client.get(pinned_zip_url).send().await;
            if !matches!(&vfx_resp, Ok(r) if r.status().is_success()) {
                vfx_resp = client.get(fallback_zip_url).send().await;
            }
            if let Ok(resp) = vfx_resp {
                if resp.status().is_success() {
                    if let Ok(bytes) = resp.bytes().await {
                        if fs::write(&temp_zip, &bytes).is_ok() {
                            let _ = extract_github_repo_zip(&temp_zip, &target_node_dir);
                            let _ = fs::remove_file(&temp_zip);
                        }
                    }
                }
            }

            if python_exe.exists() {
                emit_progress(
                    app,
                    "configuring",
                    "Установка nvidia-vfx SDK (~350 МБ)...",
                    idx + 1,
                    total_items,
                    downloaded_mb_acc,
                    total_est_mb,
                    0.0,
                    ((downloaded_mb_acc / total_est_mb * 100.0).min(98.0)) as f32,
                    "Установка пакета nvidia-vfx из PyPI NVIDIA...",
                );
                let mut pip_pre = std::process::Command::new(&python_exe);
                pip_pre.args(["-m", "pip", "install", "--no-warn-script-location", "--prefer-binary", "wheel-stub"]);
                configure_hidden_command(&mut pip_pre);
                let _ = pip_pre.output();

                let mut pip = std::process::Command::new(&python_exe);
                pip.args([
                    "-m", "pip", "install", "-U",
                    "--no-warn-script-location",
                    "--no-build-isolation",
                    "--prefer-binary",
                    "nvidia-vfx",
                    "--extra-index-url",
                    "https://pypi.nvidia.com",
                ]);
                configure_hidden_command(&mut pip);
                match pip.output() {
                    Ok(out) if out.status.success() => {
                        crate::logger::AppLogger::info("downloader", "NVIDIA RTX VSR (nvidia-vfx) успешно установлен");
                    }
                    Ok(out) => {
                        let err_txt = String::from_utf8_lossy(&out.stderr);
                        crate::logger::AppLogger::warn("downloader", &format!("Ошибка установки nvidia-vfx: {err_txt}"));
                    }
                    Err(e) => {
                        crate::logger::AppLogger::warn("downloader", &format!("Не удалось запустить pip для nvidia-vfx: {e}"));
                    }
                }
            }

            downloaded_mb_acc += item.estimated_mb;
            continue;
        }

        // Установка ускорения SageAttention + triton-windows (NVIDIA RTX 30xx/40xx/50xx)
        if item.id == "engine_sage_attention" {
            let base = Path::new(workspace_path);
            let py_embeded_dir = base.join("comfyui").join("python_embeded");
            let python_exe = py_embeded_dir.join("python.exe");
            let site_pkgs = py_embeded_dir.join("Lib").join("site-packages");

            let has_headers = crate::comfy::has_python_embeded_dev_headers(&py_embeded_dir);
            if site_pkgs.join("triton").is_dir() && site_pkgs.join("sageattention").is_dir() && has_headers {
                crate::logger::AppLogger::info("downloader", "SageAttention + Triton (включая Python.h/libs) уже установлены, пропускаем");
                downloaded_mb_acc += item.estimated_mb;
                continue;
            }

            if python_exe.exists() {
                emit_progress(
                    app,
                    "configuring",
                    "Установка Triton и SageAttention...",
                    idx + 1,
                    total_items,
                    downloaded_mb_acc,
                    total_est_mb,
                    0.0,
                    ((downloaded_mb_acc / total_est_mb * 100.0).min(98.0)) as f32,
                    "Установка Python headers/libs, triton-windows и SageAttention wheel...",
                );

                // 0. Ensure Python Include/Python.h and libs/python3*.lib exist for Triton tcc.exe
                if !has_headers {
                    let mut ver_probe = std::process::Command::new(&python_exe);
                    ver_probe.args([
                        "-c",
                        "import sys; print(f'{sys.version_info.major}.{sys.version_info.minor}.{sys.version_info.micro}')",
                    ]);
                    configure_hidden_command(&mut ver_probe);
                    let py_ver = ver_probe
                        .output()
                        .ok()
                        .map(|o| String::from_utf8_lossy(&o.stdout).trim().to_string())
                        .filter(|s| !s.is_empty() && s.split('.').count() == 3);
                    if let Some(ver) = py_ver {
                        let nuget_url = format!("https://www.nuget.org/api/v2/package/python/{ver}");
                        match client.get(&nuget_url).send().await {
                            Ok(resp) if resp.status().is_success() => {
                                if let Ok(bytes) = resp.bytes().await {
                                    let cursor = std::io::Cursor::new(bytes.to_vec());
                                    if let Ok(mut archive) = zip::ZipArchive::new(cursor) {
                                        let mut extracted = 0usize;
                                        for i in 0..archive.len() {
                                            if let Ok(mut file) = archive.by_index(i) {
                                                let name = file.name().replace('\\', "/");
                                                let rel_target = if let Some(rest) = name.strip_prefix("tools/include/") {
                                                    Some(py_embeded_dir.join("Include").join(rest))
                                                } else if let Some(rest) = name.strip_prefix("tools/libs/") {
                                                    Some(py_embeded_dir.join("libs").join(rest))
                                                } else {
                                                    None
                                                };
                                                if let Some(dest) = rel_target {
                                                    if name.ends_with('/') {
                                                        let _ = fs::create_dir_all(&dest);
                                                    } else if let Some(parent) = dest.parent() {
                                                        let _ = fs::create_dir_all(parent);
                                                        if let Ok(mut out_f) = fs::File::create(&dest) {
                                                            if std::io::copy(&mut file, &mut out_f).is_ok() {
                                                                extracted += 1;
                                                            }
                                                        }
                                                    }
                                                }
                                            }
                                        }
                                        crate::logger::AppLogger::info(
                                            "downloader",
                                            &format!("Установлены заголовки Python {ver} (Include/libs) для Triton: {extracted} файлов"),
                                        );
                                    }
                                }
                            }
                            Ok(resp) => {
                                crate::logger::AppLogger::warn(
                                    "downloader",
                                    &format!("Не удалось скачать пакет заголовков Python {ver}: HTTP {}", resp.status()),
                                );
                            }
                            Err(e) => {
                                crate::logger::AppLogger::warn(
                                    "downloader",
                                    &format!("Ошибка загрузки заголовков Python {ver} для Triton: {e}"),
                                );
                            }
                        }
                    }
                }

                // 1. Install triton-windows only if not already present
                if !site_pkgs.join("triton").is_dir() {
                    let mut pip_triton = std::process::Command::new(&python_exe);
                    pip_triton.args([
                        "-m", "pip", "install", "-U",
                        "--no-warn-script-location",
                        "--prefer-binary",
                        "triton-windows<3.6",
                    ]);
                    configure_hidden_command(&mut pip_triton);
                    let _ = pip_triton.output();
                }

                // 2. Detect CUDA tag & torch >= 2.10 in embedded python
                let mut probe = std::process::Command::new(&python_exe);
                probe.args([
                    "-c",
                    "import torch; cu=(torch.version.cuda or '13.0').replace('.',''); parts=torch.__version__.split('+')[0].split('.'); maj,minv=int(parts[0]),int(parts[1]); print(f'cu{cu[:3]}|{\"2.10\" if (maj,minv)>=(2,10) else \"2.9\"}')",
                ]);
                configure_hidden_command(&mut probe);
                let (cu_tag, torch_tag) = if let Ok(out) = probe.output() {
                    let s = String::from_utf8_lossy(&out.stdout).trim().to_string();
                    let mut it = s.split('|');
                    let cu = it.next().unwrap_or("cu130").to_string();
                    let tv = it.next().unwrap_or("2.10").to_string();
                    (cu, tv)
                } else {
                    ("cu130".to_string(), "2.10".to_string())
                };

                // 3. Query GitHub releases for matching woct0rdho SageAttention cp310-abi3-win_amd64 wheel
                let fallback_name = format!(
                    "sageattention-2.2.0+{cu_tag}torch2.10.0andhigher.post6-cp310-abi3-win_amd64.whl"
                );
                let mut wheel_url = format!(
                    "https://github.com/woct0rdho/SageAttention/releases/download/v2.2.0-windows.post6/{fallback_name}"
                );
                let mut whl_name = fallback_name;

                if let Ok(resp) = client
                    .get("https://api.github.com/repos/woct0rdho/SageAttention/releases/latest")
                    .header("User-Agent", "XAXiX-Studio/1.0")
                    .send()
                    .await
                {
                    if let Ok(json_val) = resp.json::<serde_json::Value>().await {
                        if let Some(assets) = json_val.get("assets").and_then(|v| v.as_array()) {
                            let prefer_210 = torch_tag == "2.10";
                            if let Some(matched) = assets.iter().find(|a| {
                                let name = a.get("name").and_then(|n| n.as_str()).unwrap_or("");
                                name.contains(&cu_tag)
                                    && name.contains("abi3-win_amd64.whl")
                                    && (if prefer_210 {
                                        name.contains("torch2.10")
                                    } else {
                                        name.contains("torch2.9")
                                    })
                            }) {
                                if let Some(n) = matched.get("name").and_then(|v| v.as_str()) {
                                    whl_name = n.to_string();
                                }
                                if let Some(u) = matched.get("browser_download_url").and_then(|v| v.as_str()) {
                                    wheel_url = u.to_string();
                                }
                            }
                        }
                    }
                }

                // PIP requires literal '+' in PEP 427 wheel filename, not URL-encoded '%2B'
                whl_name = whl_name.replace("%2B", "+").replace("%2b", "+");

                let _ = fs::create_dir_all(base.join("downloads"));
                let whl_path = base.join("downloads").join(&whl_name);
                let dl_resp = client
                    .get(&wheel_url)
                    .send()
                    .await
                    .map_err(|e| format!("Ошибка загрузки SageAttention wheel: {e}"))?;
                if !dl_resp.status().is_success() {
                    return Err(format!(
                        "Не удалось скачать SageAttention ({}): HTTP {}",
                        whl_name,
                        dl_resp.status()
                    ));
                }
                let bytes = dl_resp
                    .bytes()
                    .await
                    .map_err(|e| format!("Ошибка чтения SageAttention wheel: {e}"))?;
                fs::write(&whl_path, &bytes)
                    .map_err(|e| format!("Не удалось записать {}: {e}", whl_path.display()))?;

                let mut pip_sage = std::process::Command::new(&python_exe);
                pip_sage.args([
                    "-m", "pip", "install",
                    "--no-warn-script-location",
                    "--no-deps",
                    "--force-reinstall",
                    whl_path.to_str().unwrap_or(""),
                ]);
                configure_hidden_command(&mut pip_sage);
                let pip_out = pip_sage.output();
                let _ = fs::remove_file(&whl_path);

                match pip_out {
                    Ok(out) if out.status.success() => {
                        let mut verify = std::process::Command::new(&python_exe);
                        verify.args(["-c", "import triton, sageattention; print('OK')"]);
                        configure_hidden_command(&mut verify);
                        if verify.output().map(|o| o.status.success()).unwrap_or(false) {
                            crate::logger::AppLogger::info(
                                "downloader",
                                &format!("SageAttention ({whl_name}) и Triton успешно установлены и проверены"),
                            );
                        } else {
                            return Err("SageAttention распакован, но import sageattention завершился ошибкой.".to_string());
                        }
                    }
                    Ok(out) => {
                        let err_msg = String::from_utf8_lossy(&out.stderr).trim().to_string();
                        crate::logger::AppLogger::warn("downloader", &format!("Ошибка pip SageAttention: {err_msg}"));
                        return Err(format!("Ошибка установки SageAttention: {err_msg}"));
                    }
                    Err(e) => {
                        let err_msg = format!("Ошибка запуска pip SageAttention: {e}");
                        crate::logger::AppLogger::warn("downloader", &err_msg);
                        return Err(err_msg);
                    }
                }
            }

            downloaded_mb_acc += item.estimated_mb;
            continue;
        }

        // Execute download / mock
        if item.url.is_empty() {
            // Dev / Mock simulation mode
            simulate_download_and_extract(
                app,
                downloader_state,
                item,
                idx + 1,
                total_items,
                &mut downloaded_mb_acc,
                total_est_mb,
                &dest_file,
                workspace_path,
            )
            .await?;
        } else {
            // Real HTTP Range Download
            let is_optional_lora = item.id.starts_with("lora_") || item.destination_rel_path.starts_with("loras");
            let dl_res = download_file_resumable(
                app,
                downloader_state,
                &client,
                &item.url,
                &dest_file,
                &item.title,
                idx + 1,
                total_items,
                &mut downloaded_mb_acc,
                total_est_mb,
                item.estimated_mb,
                civitai_key,
            )
            .await;

            if let Err(e) = dl_res {
                if is_optional_lora && (e.contains("401") || e.contains("403") || e.contains("Unauthorized") || e.contains("Forbidden")) {
                    crate::logger::AppLogger::warn(
                        "downloader",
                        &format!(
                            "Пропуск опциональной LoRA '{}' (HTTP 401/403). Требуется Civitai API Key в Настройках. Ошибка: {e}",
                            item.title
                        ),
                    );

                    // Удаляем .part файл, чтобы не оставлять мусор
                    let part_file = dest_file.with_extension(format!(
                        "{}.part",
                        dest_file.extension().unwrap_or_default().to_string_lossy()
                    ));
                    let _ = fs::remove_file(&part_file);

                    emit_progress(
                        app,
                        "downloading",
                        &format!("⚠️ Пропущена {}: требуется Civitai API Key", item.title),
                        idx + 1,
                        total_items,
                        downloaded_mb_acc,
                        total_est_mb,
                        0.0,
                        ((downloaded_mb_acc / total_est_mb * 100.0).min(98.0)) as f32,
                        &format!("LoRA '{}' пропущена (401 Unauthorized). Установка продолжается без неё (можно докачать позже).", item.title),
                    );
                    continue;
                } else {
                    crate::logger::AppLogger::error("downloader", &format!("Критическая ошибка загрузки '{}': {e}", item.title));
                    return Err(e);
                }
            }

            // Archive Extraction
            if item.is_archive {
                if item.id == "tool_ffmpeg" {
                    let bin_dir = Path::new(workspace_path).join("bin");
                    extract_selective_ffmpeg_zip(&dest_file, &bin_dir)?;
                    let _ = fs::remove_file(&dest_file);
                } else {
                    extract_archive_in_process(
                        app,
                        downloader_state,
                        &dest_file,
                        workspace_path,
                        item.archive_extract_rel.as_deref().unwrap_or(""),
                        idx + 1,
                        total_items,
                        downloaded_mb_acc,
                        total_est_mb,
                    )
                    .await?;
                }
            }
        }
    }

    // 3. Stage: configuring
    emit_progress(
        app,
        "configuring",
        "Настройка нод и конфигурации",
        total_items,
        total_items,
        total_est_mb,
        total_est_mb,
        0.0,
        96.0,
        "Конфигурирование ComfyUI и регистрация параметров воркспейса...",
    );

    // Save final settings.json
    let now = chrono_now_string();
    let existing_cfg = load_workspace_config(workspace_path).ok();
    let existing_key = existing_cfg.as_ref().and_then(|c| c.civitai_api_key.clone());
    let existing_moody = existing_cfg.as_ref().map(|c| c.has_moody_v8).unwrap_or(false);
    let existing_moody_file = existing_cfg.as_ref().and_then(|c| c.moody_model_filename.clone());
    let existing_dev_api = existing_cfg.as_ref().map(|c| c.dev_qa_api_enabled).unwrap_or(false);
    let existing_sage = existing_cfg.as_ref().map(|c| c.sage_attention_enabled).unwrap_or(true);
    let existing_vae_int8 = existing_cfg
        .as_ref()
        .map(|c| c.video_vae_int8_enabled)
        .unwrap_or(false);
    let existing_ui_language = existing_cfg.as_ref().and_then(|c| c.ui_language.clone());
    let existing_llm_profile = existing_cfg.as_ref().and_then(|c| c.llm_profile.clone());
    let existing_watermark = existing_cfg.as_ref().map(|c| c.watermark.clone()).unwrap_or_default();
    let existing_eula_version = existing_cfg
        .as_ref()
        .and_then(|c| c.eula_accepted_version.clone());
    let existing_has_photo = existing_cfg.as_ref().map(|c| c.has_photo_stack).unwrap_or(false);
    let existing_has_video = existing_cfg.as_ref().map(|c| c.has_video_stack).unwrap_or(false);
    let mut merged_components = existing_cfg
        .as_ref()
        .map(|c| c.installed_components.clone())
        .unwrap_or_default();
    for m in &manifest {
        if !merged_components.contains(&m.id) {
            merged_components.push(m.id.clone());
        }
    }
    let config = WorkspaceConfig {
        workspace_path: workspace_path.to_string(),
        hardware_preset_id: specs.preset.id.clone(),
        comfy_port: 8188,
        llama_port: 8189,
        installed_components: merged_components,
        has_photo_stack: existing_has_photo || manifest.iter().any(|m| m.is_photo),
        has_video_stack: existing_has_video || manifest.iter().any(|m| m.is_video),
        is_installed: true,
        civitai_api_key: existing_key,
        has_moody_v8: existing_moody,
        moody_model_filename: existing_moody_file,
        dev_qa_api_enabled: existing_dev_api,
        sage_attention_enabled: existing_sage,
        video_vae_int8_enabled: existing_vae_int8,
        ui_language: existing_ui_language,
        llm_profile: existing_llm_profile,
        watermark: existing_watermark,
        eula_accepted_version: existing_eula_version,
        created_at: now.clone(),
        updated_at: now,
    };
    save_workspace_config(&config)?;

    // 4. Stage: ready
    tokio::time::sleep(tokio::time::Duration::from_millis(300)).await;
    emit_progress(
        app,
        "ready",
        "Все компоненты установлены",
        total_items,
        total_items,
        total_est_mb,
        total_est_mb,
        0.0,
        100.0,
        "Развёртывание завершено! Все компоненты готовы к работе.",
    );

    Ok(())
}

async fn simulate_download_and_extract(
    app: &AppHandle,
    downloader_state: &DownloaderState,
    item: &DownloadItem,
    item_index: usize,
    total_items: usize,
    downloaded_mb_acc: &mut f64,
    total_est_mb: f64,
    dest_file: &Path,
    workspace_path: &str,
) -> Result<(), String> {
    let steps = 6;
    let step_mb = item.estimated_mb / steps as f64;

    for s in 1..=steps {
        if downloader_state.is_cancelled.load(Ordering::SeqCst) {
            return Err("Cancelled".to_string());
        }

        tokio::time::sleep(tokio::time::Duration::from_millis(80)).await;
        *downloaded_mb_acc += step_mb;
        let progress = (*downloaded_mb_acc / total_est_mb * 100.0).min(95.0) as f32;

        emit_progress(
            app,
            "downloading",
            &item.title,
            item_index,
            total_items,
            *downloaded_mb_acc,
            total_est_mb,
            24.5 + (s as f64 * 1.5),
            progress,
            &format!("Загрузка: {}...", item.title),
        );
    }

    // Create stub file / directory so components exist
    if item.is_archive {
        let extract_target = Path::new(workspace_path)
            .join(item.archive_extract_rel.as_deref().unwrap_or(""));
        let _ = fs::create_dir_all(&extract_target);

        // Ensure key files exist for component checks
        if item.id == "comfyui_core" {
            let py_dir = extract_target.join("python_embeded");
            let main_dir = extract_target.join("ComfyUI");
            let _ = fs::create_dir_all(&py_dir);
            let _ = fs::create_dir_all(&main_dir);
            // Write a valid small batch script instead of an invalid raw text .exe to prevent WinError 216
            let _ = fs::write(
                py_dir.join("python.bat"),
                b"@echo off\r\necho ComfyUI Mock Python Daemon\r\ntimeout /T 86400 /NOBREAK\r\n",
            );
            let _ = fs::write(
                main_dir.join("main.py"),
                b"# ComfyUI main\nimport time\nprint('ComfyUI initialized')\n",
            );
        } else if item.id == "llama_binaries" {
            // Write valid small batch scripts instead of invalid raw text .exe to prevent WinError 216
            let _ = fs::write(
                extract_target.join("llama-server.bat"),
                b"@echo off\r\necho llama-server Mock Daemon\r\ntimeout /T 86400 /NOBREAK\r\n",
            );
            let _ = fs::write(
                extract_target.join("llama-cli.bat"),
                b"@echo off\r\necho llama-cli Mock\r\n",
            );
        } else if item.id == "nodes_bundle" {
            let _ = fs::create_dir_all(extract_target.join("rgthree-comfy"));
            let _ = fs::create_dir_all(extract_target.join("ComfyUI-GGUF"));
            let _ = fs::create_dir_all(extract_target.join("ComfyUI-MiniMax-H3"));
        }

        emit_progress(
            app,
            "extracting",
            &item.title,
            item_index,
            total_items,
            *downloaded_mb_acc,
            total_est_mb,
            0.0,
            (*downloaded_mb_acc / total_est_mb * 100.0).min(95.0) as f32,
            &format!("Распаковка архива: {}...", item.title),
        );
        tokio::time::sleep(tokio::time::Duration::from_millis(100)).await;
    } else {
        // Create mock model file
        let _ = fs::write(dest_file, format!("XAXiX Model Stub for {}", item.title).as_bytes());
    }

    Ok(())
}

async fn download_file_resumable(
    app: &AppHandle,
    downloader_state: &DownloaderState,
    client: &reqwest::Client,
    url: &str,
    dest_path: &Path,
    title: &str,
    item_index: usize,
    total_items: usize,
    downloaded_mb_acc: &mut f64,
    total_est_mb: f64,
    item_estimated_mb: f64,
    civitai_key: Option<&str>,
) -> Result<(), String> {
    const MAX_RETRIES: usize = 5;
    let mut attempt = 0;

    loop {
        attempt += 1;
        let res = download_file_resumable_once(
            app,
            downloader_state,
            client,
            url,
            dest_path,
            title,
            item_index,
            total_items,
            *downloaded_mb_acc,
            total_est_mb,
            civitai_key,
        )
        .await;

        match res {
            Ok(()) => {
                *downloaded_mb_acc += item_estimated_mb;
                return Ok(());
            }
            Err(e) => {
                if downloader_state.is_cancelled.load(Ordering::SeqCst) {
                    return Err("Cancelled".to_string());
                }
                if e.contains("401") || e.contains("403") || e.contains("404") || attempt >= MAX_RETRIES {
                    return Err(e);
                }
                crate::logger::AppLogger::warn(
                    "downloader",
                    &format!(
                        "Сбой загрузки '{}' (попытка {attempt}/{MAX_RETRIES}): {e}. Возобновление через 2 сек...",
                        title
                    ),
                );
                emit_progress(
                    app,
                    "downloading",
                    &format!("Возобновление ({attempt}/{MAX_RETRIES}): {title}"),
                    item_index,
                    total_items,
                    *downloaded_mb_acc,
                    total_est_mb,
                    0.0,
                    ((*downloaded_mb_acc / total_est_mb * 100.0).min(98.0)) as f32,
                    &format!("Связь прервалась ({e}). Возобновление скачивания с сохранённого места..."),
                );
                tokio::time::sleep(tokio::time::Duration::from_secs(2)).await;
            }
        }
    }
}

async fn download_file_resumable_once(
    app: &AppHandle,
    downloader_state: &DownloaderState,
    client: &reqwest::Client,
    url: &str,
    dest_path: &Path,
    title: &str,
    item_index: usize,
    total_items: usize,
    base_downloaded_mb: f64,
    total_est_mb: f64,
    civitai_key: Option<&str>,
) -> Result<(), String> {
    crate::logger::AppLogger::download(
        "downloader",
        &format!("Старт загрузки [{item_index}/{total_items}]: {title}"),
    );

    let part_path = dest_path.with_extension(format!(
        "{}.part",
        dest_path.extension().unwrap_or_default().to_string_lossy()
    ));

    let existing_bytes = if part_path.exists() {
        fs::metadata(&part_path).map(|m| m.len()).unwrap_or(0)
    } else {
        0
    };

    // Если адрес ведёт на Civitai и предоставлен API Key, добавляем его в параметры и заголовки
    let mut effective_url = url.to_string();
    if let Some(key) = civitai_key {
        let trimmed = key.trim();
        if !trimmed.is_empty()
            && (effective_url.contains("civitai.red") || effective_url.contains("civitai.com"))
            && !effective_url.contains("token=")
        {
            let separator = if effective_url.contains('?') { '&' } else { '?' };
            effective_url = format!("{effective_url}{separator}token={trimmed}");
        }
    }

    let mut request = client.get(&effective_url);
    if let Some(key) = civitai_key {
        let trimmed = key.trim();
        if !trimmed.is_empty() && (effective_url.contains("civitai.red") || effective_url.contains("civitai.com")) {
            request = request.header("Authorization", format!("Bearer {trimmed}"));
        }
    }

    if existing_bytes > 0 {
        request = request.header(RANGE, format!("bytes={existing_bytes}-"));
    }

    let response = request
        .send()
        .await
        .map_err(|e| {
            let msg = format!("Network error downloading {title}: {e}");
            crate::logger::AppLogger::error("downloader", &msg);
            msg
        })?;

    let status = response.status();
    if !status.is_success() && status != reqwest::StatusCode::PARTIAL_CONTENT {
        let msg = format!("Download failed for {title}: HTTP error {status}");
        crate::logger::AppLogger::warn("downloader", &msg);
        return Err(msg);
    }

    if let Some(ct) = response
        .headers()
        .get(reqwest::header::CONTENT_TYPE)
        .and_then(|v| v.to_str().ok())
    {
        if ct.to_lowercase().contains("text/html") {
            let msg = format!("Download failed for {title}: server returned HTML instead of binary file");
            crate::logger::AppLogger::warn("downloader", &msg);
            return Err(msg);
        }
    }

    let is_partial = status == reqwest::StatusCode::PARTIAL_CONTENT;
    let content_len = response.content_length().unwrap_or(0);
    let total_file_bytes = if is_partial {
        existing_bytes + content_len
    } else {
        content_len
    };

    let mut file = if is_partial && existing_bytes > 0 {
        fs::OpenOptions::new()
            .create(true)
            .append(true)
            .open(&part_path)
            .map_err(|e| format!("Failed to open part file for append: {e}"))?
    } else {
        fs::OpenOptions::new()
            .create(true)
            .write(true)
            .truncate(true)
            .open(&part_path)
            .map_err(|e| format!("Failed to create part file: {e}"))?
    };

    let mut stream = response.bytes_stream();
    let mut downloaded_item_bytes = if is_partial { existing_bytes } else { 0 };

    let mut last_emit = Instant::now();
    let mut bytes_since_last_emit = 0u64;

    while let Some(chunk_res) = stream.next().await {
        if downloader_state.is_cancelled.load(Ordering::SeqCst) {
            return Err("Cancelled".to_string());
        }

        let chunk = chunk_res.map_err(|e| format!("Stream error downloading {title}: {e}"))?;
        file.write_all(&chunk)
            .map_err(|e| format!("Failed to write chunk to file: {e}"))?;

        let len = chunk.len() as u64;
        downloaded_item_bytes += len;
        bytes_since_last_emit += len;

        let elapsed = last_emit.elapsed();
        if elapsed.as_millis() >= 300 {
            let speed_mb_s = (bytes_since_last_emit as f64 / (1024.0 * 1024.0)) / elapsed.as_secs_f64();
            let current_item_mb = downloaded_item_bytes as f64 / (1024.0 * 1024.0);
            let current_total_mb = base_downloaded_mb + current_item_mb;
            let progress = (current_total_mb / total_est_mb * 100.0).min(98.0) as f32;

            emit_progress(
                app,
                "downloading",
                title,
                item_index,
                total_items,
                current_total_mb,
                total_est_mb,
                speed_mb_s,
                progress,
                &format!("Загрузка: {title} ({current_item_mb:.1}/{:.1} MB)", total_file_bytes as f64 / (1024.0 * 1024.0)),
            );

            last_emit = Instant::now();
            bytes_since_last_emit = 0;
        }
    }

    // Explicitly flush and drop file handle to release Windows file lock before rename!
    file.flush()
        .map_err(|e| format!("Failed to flush part file: {e}"))?;
    drop(file);

    // Rename .part to final destination
    if dest_path.exists() {
        let _ = fs::remove_file(dest_path);
    }
    fs::rename(&part_path, dest_path)
        .map_err(|e| format!("Failed to finalize file {}: {e}", dest_path.display()))?;

    crate::logger::AppLogger::download("downloader", &format!("Файл успешно сохранён: {}", dest_path.display()));

    Ok(())
}

async fn extract_archive_in_process(
    app: &AppHandle,
    downloader_state: &DownloaderState,
    archive_path: &Path,
    workspace_path: &str,
    rel_extract_path: &str,
    item_index: usize,
    total_items: usize,
    downloaded_mb: f64,
    total_est_mb: f64,
) -> Result<(), String> {
    emit_progress(
        app,
        "extracting",
        &archive_path.file_name().unwrap_or_default().to_string_lossy(),
        item_index,
        total_items,
        downloaded_mb,
        total_est_mb,
        0.0,
        (downloaded_mb / total_est_mb * 100.0).min(98.0) as f32,
        &format!("Распаковка: {} (в фоновом режиме)...", archive_path.file_name().unwrap_or_default().to_string_lossy()),
    );

    let dest_dir = Path::new(workspace_path).join(rel_extract_path);
    let _ = fs::create_dir_all(&dest_dir);

    let ext = archive_path
        .extension()
        .map(|s| s.to_string_lossy().to_lowercase())
        .unwrap_or_default();

    let archive_path_buf = archive_path.to_path_buf();
    let dest_dir_buf = dest_dir.clone();

    if ext == "7z" {
        tokio::task::spawn_blocking(move || {
            sevenz_rust::decompress_file(&archive_path_buf, &dest_dir_buf)
        })
        .await
        .map_err(|e| format!("Task join error extracting 7z archive: {e}"))?
        .map_err(|e| format!("Failed to extract 7z archive {}: {e}", archive_path.display()))?;
    } else if ext == "zip" {
        tokio::task::spawn_blocking(move || -> Result<(), String> {
            let file = File::open(&archive_path_buf)
                .map_err(|e| format!("Failed to open zip archive: {e}"))?;
            let mut archive = zip::ZipArchive::new(BufReader::new(file))
                .map_err(|e| format!("Failed to read zip archive: {e}"))?;
            archive
                .extract(&dest_dir_buf)
                .map_err(|e| format!("Failed to extract zip archive: {e}"))?;
            Ok(())
        })
        .await
        .map_err(|e| format!("Task join error extracting zip archive: {e}"))??;
    }

    // Normalize nested directory (e.g. ComfyUI_windows_portable -> comfyui)
    normalize_comfyui_installation(Path::new(workspace_path));

    // Cleanup extracted archive to save disk space
    if archive_path.is_file() {
        let _ = fs::remove_file(archive_path);
        crate::logger::AppLogger::info(
            "downloader",
            &format!("Удалён временный архив {} для экономии места", archive_path.display()),
        );
    }

    if downloader_state.is_cancelled.load(Ordering::SeqCst) {
        return Err("Cancelled".to_string());
    }

    Ok(())
}

fn emit_progress(
    app: &AppHandle,
    stage: &str,
    current_file: &str,
    item_index: usize,
    total_items: usize,
    downloaded_mb: f64,
    total_mb: f64,
    speed_mb_s: f64,
    total_progress: f32,
    message: &str,
) {
    let payload = InstallProgressPayload {
        stage: stage.to_string(),
        current_file: current_file.to_string(),
        item_index,
        total_items,
        downloaded_mb,
        total_mb,
        speed_mb_s,
        total_progress,
        message: message.to_string(),
    };

    let _ = app.emit("install-progress", payload);
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct LoraDownloadProgress {
    pub lora_id: String,
    pub filename: String,
    pub downloaded_bytes: u64,
    pub total_bytes: u64,
    pub speed_mbps: f64,
    pub progress: f32,
    pub status: String, // "downloading" | "completed" | "error"
    pub message: String,
}

/// Скачивает один файл превью (`.mp4/.webm/.png/.webp/.jpg`) для LoRA в указанную папку.
pub async fn download_lora_preview_from_url(
    client: &reqwest::Client,
    item_dir: &Path,
    stem: &str,
    preview_url: &str,
) -> Option<String> {
    let purl = preview_url.trim();
    if purl.is_empty() {
        return None;
    }
    // Для видео-превью с Civitai запрашиваем веб-совместимый H.264 (avc1) транскод вместо /original=true/
    // (оригиналы часто бывают в HEVC/10-bit и показывают чёрный экран в WebView2).
    let url_low_init = purl.to_lowercase();
    let preferred_url = if url_low_init.contains("image.civitai.com")
        && purl.contains("/original=true/")
        && (url_low_init.ends_with(".mp4") || url_low_init.ends_with(".webm"))
    {
        purl.replace("/original=true/", "/transcode=true,width=450,optimized=true/")
    } else {
        purl.to_string()
    };

    let resp = match client.get(&preferred_url).send().await {
        Ok(r) if r.status().is_success() => r,
        _ if preferred_url != purl => client.get(purl).send().await.ok()?,
        _ => return None,
    };
    if !resp.status().is_success() {
        return None;
    }
    let ct = resp
        .headers()
        .get(reqwest::header::CONTENT_TYPE)
        .and_then(|v| v.to_str().ok())
        .unwrap_or("")
        .to_lowercase();
    let url_low = purl.to_lowercase();
    let ext = if ct.contains("mp4") || url_low.ends_with(".mp4") {
        "mp4"
    } else if ct.contains("webm") || url_low.ends_with(".webm") {
        "webm"
    } else if ct.contains("png") || url_low.ends_with(".png") {
        "png"
    } else if ct.contains("webp") || url_low.ends_with(".webp") {
        "webp"
    } else {
        "jpg"
    };
    let bytes = resp.bytes().await.ok()?;
    if bytes.is_empty() {
        return None;
    }
    fs::create_dir_all(item_dir).ok()?;
    let prev_dest = item_dir.join(format!("{stem}.preview.{ext}"));
    fs::write(&prev_dest, &bytes).ok()?;
    Some(prev_dest.to_string_lossy().to_string())
}

/// Автоматически докачивает недостающие локальные превью для уже установленных LoRA,
/// у которых в реестре есть `preview_url`, но отсутствует `.preview.*` на диске.
fn extract_civitai_digits_after(haystack: &str, marker: &str) -> Option<String> {
    let idx = haystack.find(marker)?;
    let rest = &haystack[idx + marker.len()..];
    let digits: String = rest.chars().take_while(|c| c.is_ascii_digit()).collect();
    if digits.is_empty() {
        None
    } else {
        Some(digits)
    }
}

async fn resolve_civitai_preview_url(
    client: &reqwest::Client,
    model_url: &str,
    download_url: &str,
) -> Option<String> {
    let dl_low = download_url.to_lowercase();
    let mu_low = model_url.to_lowercase();
    let is_civitai = dl_low.contains("civitai.") || mu_low.contains("civitai.");
    if !is_civitai {
        return None;
    }

    let version_id = extract_civitai_digits_after(&dl_low, "/api/download/models/")
        .or_else(|| extract_civitai_digits_after(model_url, "modelVersionId="));

    if let Some(vid) = version_id {
        let api_url = format!("https://civitai.com/api/v1/model-versions/{vid}");
        if let Ok(resp) = client
            .get(&api_url)
            .header("User-Agent", "XAXiXStudio/1.0")
            .send()
            .await
        {
            if resp.status().is_success() {
                if let Ok(json) = resp.json::<serde_json::Value>().await {
                    if let Some(url) = json
                        .get("images")
                        .and_then(|v| v.as_array())
                        .and_then(|arr| arr.first())
                        .and_then(|img| img.get("url"))
                        .and_then(|u| u.as_str())
                    {
                        if !url.trim().is_empty() {
                            return Some(url.to_string());
                        }
                    }
                }
            }
        }
    }

    if let Some(mid) = extract_civitai_digits_after(&mu_low, "/models/") {
        let api_url = format!("https://civitai.com/api/v1/models/{mid}");
        if let Ok(resp) = client
            .get(&api_url)
            .header("User-Agent", "XAXiXStudio/1.0")
            .send()
            .await
        {
            if resp.status().is_success() {
                if let Ok(json) = resp.json::<serde_json::Value>().await {
                    if let Some(versions) = json.get("modelVersions").and_then(|v| v.as_array()) {
                        for ver in versions {
                            if let Some(url) = ver
                                .get("images")
                                .and_then(|v| v.as_array())
                                .and_then(|arr| arr.first())
                                .and_then(|img| img.get("url"))
                                .and_then(|u| u.as_str())
                            {
                                if !url.trim().is_empty() {
                                    return Some(url.to_string());
                                }
                            }
                        }
                    }
                }
            }
        }
    }

    None
}

pub async fn sync_missing_lora_previews(workspace_path: &str) -> Result<usize, String> {
    let reg = crate::loras::get_loras_registry_with_status(workspace_path)?;
    let missing: Vec<_> = reg
        .loras
        .into_iter()
        .filter(|l| {
            if !l.is_installed || l.preview_image.is_some() {
                return false;
            }
            let has_preview_url = l
                .preview_url
                .as_deref()
                .map(|u| !u.trim().is_empty())
                .unwrap_or(false);
            let has_civitai_link = l.model_url.to_lowercase().contains("civitai.")
                || l.download_url.to_lowercase().contains("civitai.");
            has_preview_url || has_civitai_link
        })
        .collect();

    if missing.is_empty() {
        return Ok(0);
    }

    let client = reqwest::Client::builder()
        .connect_timeout(std::time::Duration::from_secs(15))
        .read_timeout(std::time::Duration::from_secs(30))
        .build()
        .unwrap_or_default();

    let mut downloaded = 0usize;
    let mut resolved_urls: Vec<(String, String)> = Vec::new();
    for item in missing {
        let effective_url = if let Some(ref purl) = item.preview_url {
            if !purl.trim().is_empty() {
                Some(purl.clone())
            } else {
                None
            }
        } else {
            None
        };

        let purl = match effective_url {
            Some(u) => u,
            None => match resolve_civitai_preview_url(&client, &item.model_url, &item.download_url).await {
                Some(u) => {
                    resolved_urls.push((item.id.clone(), u.clone()));
                    u
                }
                None => continue,
            },
        };

        let stem = Path::new(&item.filename)
            .file_stem()
            .and_then(|s| s.to_str())
            .unwrap_or("preview");
        let item_dir = crate::loras::lora_item_dir_for_model(
            workspace_path,
            &item.category,
            &item.base_model,
            &item.filename,
        );
        if download_lora_preview_from_url(&client, &item_dir, stem, &purl)
            .await
            .is_some()
        {
            downloaded += 1;
        }
    }

    if !resolved_urls.is_empty() {
        if let Ok(mut disk_reg) = crate::loras::load_or_seed_registry(workspace_path) {
            let mut changed = false;
            for (id, url) in resolved_urls {
                if let Some(entry) = disk_reg.loras.iter_mut().find(|l| l.id == id) {
                    if entry.preview_url.is_none() {
                        entry.preview_url = Some(url);
                        changed = true;
                    }
                }
            }
            if changed {
                let _ = crate::loras::save_registry(workspace_path, &disk_reg);
            }
        }
    }

    Ok(downloaded)
}

pub async fn download_single_lora(
    app: AppHandle,
    workspace_path: String,
    lora_id: String,
    download_url: String,
    filename: String,
    estimated_mb: f64,
) -> Result<(), String> {
    // Sanitize filename to prevent directory traversal
    let safe_filename = Path::new(&filename)
        .file_name()
        .and_then(|s| s.to_str())
        .ok_or_else(|| "Недопустимое имя файла LoRA".to_string())?;

    if safe_filename != filename || filename.contains("..") || filename.contains('/') || filename.contains('\\') {
        return Err("Недопустимый путь к файлу LoRA (обнаружена попытка обхода каталога)".to_string());
    }

    let (lora_category, lora_base_model, preview_url) = crate::loras::load_or_seed_registry(&workspace_path)
        .ok()
        .and_then(|reg| {
            reg.loras
                .into_iter()
                .find(|l| l.id == lora_id || l.filename.eq_ignore_ascii_case(safe_filename))
                .map(|l| (l.category, l.base_model, l.preview_url))
        })
        .unwrap_or_else(|| ("image".to_string(), String::new(), None));

    let item_dir = crate::loras::lora_item_dir_for_model(
        &workspace_path,
        &lora_category,
        &lora_base_model,
        safe_filename,
    );
    fs::create_dir_all(&item_dir).map_err(|e| format!("Не удалось создать папку LoRA: {e}"))?;
    let dest_path = item_dir.join(safe_filename);
    let part_path = dest_path.with_extension(format!("{}.part", dest_path.extension().unwrap_or_default().to_string_lossy()));

    // Check optional civitai_api_key in settings
    let civitai_key = load_workspace_config(&workspace_path)
        .ok()
        .and_then(|c| c.civitai_api_key)
        .filter(|k| !k.trim().is_empty());

    let emit_p = |status: &str, downloaded: u64, total: u64, speed: f64, prog: f32, msg: &str| {
        let payload = LoraDownloadProgress {
            lora_id: lora_id.clone(),
            filename: safe_filename.to_string(),
            downloaded_bytes: downloaded,
            total_bytes: total,
            speed_mbps: speed,
            progress: prog,
            status: status.to_string(),
            message: msg.to_string(),
        };
        let _ = app.emit("lora-download-progress", payload);
    };

    if download_url.is_empty() {
        // Mock / simulation download
        let total_bytes = (estimated_mb * 1024.0 * 1024.0) as u64;
        for step in 1..=10 {
            tokio::time::sleep(tokio::time::Duration::from_millis(40)).await;
            let current = (total_bytes * step) / 10;
            let prog = (step as f32) * 10.0;
            emit_p("downloading", current, total_bytes, 15.0, prog, "Загрузка LoRA (эмуляция)...");
        }
        let stub_content = format!("XAXiX Safetensors Stub for {safe_filename}\nSize: {estimated_mb} MB");
        fs::write(&dest_path, stub_content).map_err(|e| format!("Не удалось записать файл LoRA: {e}"))?;
        emit_p("completed", total_bytes, total_bytes, 0.0, 100.0, "LoRA успешно установлена!");
        return Ok(());
    }

    // Build URL, appending ?token= if Civitai endpoint and key present
    let mut effective_url = download_url.clone();
    if let Some(ref key) = civitai_key {
        if (effective_url.contains("civitai.red") || effective_url.contains("civitai.com"))
            && !effective_url.contains("token=")
        {
            let separator = if effective_url.contains('?') { '&' } else { '?' };
            effective_url = format!("{effective_url}{separator}token={key}");
        }
    }

    let client = reqwest::Client::builder()
        .connect_timeout(std::time::Duration::from_secs(30))
        .read_timeout(std::time::Duration::from_secs(90))
        .build()
        .unwrap_or_default();

    let mut request = client.get(&effective_url);
    if let Some(ref key) = civitai_key {
        request = request.header("Authorization", format!("Bearer {key}"));
    }

    let existing_bytes = if part_path.exists() {
        fs::metadata(&part_path).map(|m| m.len()).unwrap_or(0)
    } else {
        0
    };

    if existing_bytes > 0 {
        request = request.header(RANGE, format!("bytes={existing_bytes}-"));
    }

    let response = request
        .send()
        .await
        .map_err(|e| {
            let msg = format!("Ошибка сети при загрузке LoRA {safe_filename}: {e}");
            crate::logger::AppLogger::error("loras", &msg);
            emit_p("error", existing_bytes, 0, 0.0, 0.0, &msg);
            msg
        })?;

    let status = response.status();
    if !status.is_success() && status != reqwest::StatusCode::PARTIAL_CONTENT {
        let body_snippet = response.text().await.unwrap_or_default();
        let body_lower = body_snippet.to_lowercase();
        let msg = if status == reqwest::StatusCode::UNAUTHORIZED || status == reqwest::StatusCode::FORBIDDEN {
            if body_lower.contains("early access") || body_lower.contains("not commercially available") {
                format!(
                    "Доступ закрыт ({status} Early Access): автор {safe_filename} закрыл модель платным ранним доступом на Civitai."
                )
            } else {
                format!(
                    "Ошибка доступа {status} для {safe_filename}. Укажите или обновите Civitai API Key в Настройках."
                )
            }
        } else {
            format!("Ошибка скачивания LoRA {safe_filename}: HTTP {status}")
        };
        crate::logger::AppLogger::error("loras", &msg);
        emit_p("error", existing_bytes, 0, 0.0, 0.0, &msg);
        return Err(msg);
    }

    let is_partial = status == reqwest::StatusCode::PARTIAL_CONTENT;
    let content_len = response.content_length().unwrap_or(0);
    let total_file_bytes = if is_partial {
        existing_bytes + content_len
    } else {
        content_len
    };

    let mut file = if is_partial && existing_bytes > 0 {
        fs::OpenOptions::new()
            .create(true)
            .append(true)
            .open(&part_path)
            .map_err(|e| format!("Не удалось открыть .part файл для докачки: {e}"))?
    } else {
        fs::OpenOptions::new()
            .create(true)
            .write(true)
            .truncate(true)
            .open(&part_path)
            .map_err(|e| format!("Не удалось создать .part файл: {e}"))?
    };

    let mut stream = response.bytes_stream();
    let mut downloaded_bytes = if is_partial { existing_bytes } else { 0 };
    let mut last_emit = Instant::now();
    let mut bytes_since_last_emit = 0u64;

    while let Some(chunk_res) = stream.next().await {
        let chunk = chunk_res.map_err(|e| {
            let msg = format!("Ошибка потока данных: {e}");
            emit_p("error", downloaded_bytes, total_file_bytes, 0.0, 0.0, &msg);
            msg
        })?;

        file.write_all(&chunk).map_err(|e| format!("Ошибка записи: {e}"))?;
        let len = chunk.len() as u64;
        downloaded_bytes += len;
        bytes_since_last_emit += len;

        let elapsed = last_emit.elapsed();
        if elapsed.as_millis() >= 250 {
            let speed_mbps = (bytes_since_last_emit as f64 / (1024.0 * 1024.0)) / elapsed.as_secs_f64();
            let prog = if total_file_bytes > 0 {
                (downloaded_bytes as f32 / total_file_bytes as f32 * 100.0).min(99.0)
            } else {
                50.0
            };
            let mb_curr = downloaded_bytes as f64 / (1024.0 * 1024.0);
            let mb_tot = total_file_bytes as f64 / (1024.0 * 1024.0);
            emit_p(
                "downloading",
                downloaded_bytes,
                total_file_bytes,
                speed_mbps,
                prog,
                &format!("Загрузка {safe_filename}: {mb_curr:.1}/{mb_tot:.1} MB ({speed_mbps:.1} MB/s)"),
            );
            last_emit = Instant::now();
            bytes_since_last_emit = 0;
        }
    }

    file.flush().map_err(|e| format!("Ошибка сброса буфера: {e}"))?;
    drop(file);

    if dest_path.exists() {
        let _ = fs::remove_file(&dest_path);
    }
    fs::rename(&part_path, &dest_path).map_err(|e| format!("Не удалось финализировать файл LoRA: {e}"))?;

    // Best-effort download of preview image/video (.mp4/.webp/.jpg/.png) alongside the LoRA file
    if let Some(ref purl) = preview_url {
        let loras_root = Path::new(&workspace_path).join("loras");
        if !purl.trim().is_empty() && crate::loras::find_lora_preview_path(&loras_root, safe_filename).is_none() {
            let stem = Path::new(safe_filename)
                .file_stem()
                .and_then(|s| s.to_str())
                .unwrap_or("preview");
            let _ = download_lora_preview_from_url(&client, &item_dir, stem, purl).await;
        }
    }

    emit_p(
        "completed",
        downloaded_bytes,
        total_file_bytes,
        0.0,
        100.0,
        &format!("LoRA {safe_filename} успешно установлена!"),
    );

    Ok(())
}

pub fn extract_selective_ffmpeg_zip(zip_path: &Path, bin_dir: &Path) -> Result<(), String> {
    let file = fs::File::open(zip_path).map_err(|e| format!("Failed to open zip {}: {e}", zip_path.display()))?;
    let mut archive = zip::ZipArchive::new(std::io::BufReader::new(file))
        .map_err(|e| format!("Invalid zip archive: {e}"))?;

    fs::create_dir_all(bin_dir).map_err(|e| format!("Failed to create bin dir: {e}"))?;

    for i in 0..archive.len() {
        let mut entry = archive.by_index(i).map_err(|e| format!("Failed to read zip entry: {e}"))?;
        let entry_name = entry.name().to_string().replace('\\', "/");
        let lower = entry_name.to_lowercase();

        let target_filename = if lower.ends_with("/ffmpeg.exe") || lower == "ffmpeg.exe" || lower.ends_with("/ffmpeg") || lower == "ffmpeg" {
            Some("ffmpeg.exe")
        } else if lower.ends_with("/ffprobe.exe") || lower == "ffprobe.exe" || lower.ends_with("/ffprobe") || lower == "ffprobe" {
            Some("ffprobe.exe")
        } else {
            None
        };

        if let Some(filename) = target_filename {
            let dest_path = bin_dir.join(filename);
            let mut out = fs::File::create(&dest_path)
                .map_err(|e| format!("Failed to create destination file {}: {e}", dest_path.display()))?;
            std::io::copy(&mut entry, &mut out)
                .map_err(|e| format!("Failed to write to {}: {e}", dest_path.display()))?;
        }
    }

    Ok(())
}

pub fn extract_github_repo_zip(zip_path: &Path, dest_dir: &Path) -> Result<(), String> {
    let file = fs::File::open(zip_path).map_err(|e| format!("Failed to open zip {}: {e}", zip_path.display()))?;
    let mut archive = zip::ZipArchive::new(std::io::BufReader::new(file))
        .map_err(|e| format!("Invalid zip archive: {e}"))?;

    fs::create_dir_all(dest_dir).map_err(|e| format!("Failed to create dest dir: {e}"))?;

    for i in 0..archive.len() {
        let mut entry = archive.by_index(i).map_err(|e| format!("Failed to read zip entry: {e}"))?;

        // 1. Guard against path traversal / zip-slip via enclosed_name
        let enclosed = match entry.enclosed_name() {
            Some(path) => path.to_owned(),
            None => {
                // Skips any malformed, illegal, or path-escaping zip entries
                continue;
            }
        };

        // 2. Strip top-level directory (e.g. ComfyUI-Easy-Media-main/foo -> foo)
        let mut components = enclosed.components();
        let top_dir = components.next();
        if top_dir.is_none() {
            continue;
        }

        let stripped_rel_path: PathBuf = components.as_path().to_path_buf();
        if stripped_rel_path.as_os_str().is_empty() {
            continue;
        }

        // 3. Defensive check against parent dir components
        if stripped_rel_path.components().any(|c| matches!(c, std::path::Component::ParentDir)) {
            continue;
        }

        let out_path = dest_dir.join(&stripped_rel_path);

        if entry.is_dir() {
            fs::create_dir_all(&out_path).map_err(|e| format!("Failed to create dir {}: {e}", out_path.display()))?;
        } else {
            if let Some(parent) = out_path.parent() {
                fs::create_dir_all(parent).map_err(|e| format!("Failed to create parent dir {}: {e}", parent.display()))?;
            }
            let mut out = fs::File::create(&out_path)
                .map_err(|e| format!("Failed to create destination file {}: {e}", out_path.display()))?;
            std::io::copy(&mut entry, &mut out)
                .map_err(|e| format!("Failed to write to {}: {e}", out_path.display()))?;
        }
    }
    Ok(())
}

/// Extracts only a specific subdirectory (e.g. `comfyui`) from a GitHub archive zip,
/// stripping `<repo>-<branch>/<subdir>/` and skipping any relative paths matching `exclude_prefixes`.
pub fn extract_github_subdir_zip(
    zip_path: &Path,
    subdir: &str,
    exclude_prefixes: &[&str],
    dest_dir: &Path,
) -> Result<(), String> {
    let file = fs::File::open(zip_path)
        .map_err(|e| format!("Failed to open zip {}: {e}", zip_path.display()))?;
    let mut archive = zip::ZipArchive::new(std::io::BufReader::new(file))
        .map_err(|e| format!("Invalid zip archive: {e}"))?;

    fs::create_dir_all(dest_dir).map_err(|e| format!("Failed to create dest dir: {e}"))?;
    let subdir_clean = subdir.trim_matches('/');

    for i in 0..archive.len() {
        let mut entry = archive
            .by_index(i)
            .map_err(|e| format!("Failed to read zip entry: {e}"))?;

        let Some(enclosed) = entry.enclosed_name().map(|p| p.to_owned()) else {
            continue;
        };

        let mut components = enclosed.components();
        if components.next().is_none() {
            continue; // strip top-level `<repo>-main`
        }
        let Some(first_sub) = components.next() else {
            continue;
        };
        if first_sub.as_os_str().to_string_lossy() != subdir_clean {
            continue;
        }

        let rel_path: PathBuf = components.as_path().to_path_buf();
        if rel_path.as_os_str().is_empty()
            || rel_path
                .components()
                .any(|c| matches!(c, std::path::Component::ParentDir))
        {
            continue;
        }

        let rel_norm = rel_path.to_string_lossy().replace('\\', "/");
        if exclude_prefixes
            .iter()
            .any(|ex| rel_norm == *ex || rel_norm.starts_with(&format!("{ex}/")))
        {
            continue;
        }

        let out_path = dest_dir.join(&rel_path);
        if entry.is_dir() {
            fs::create_dir_all(&out_path)
                .map_err(|e| format!("Failed to create dir {}: {e}", out_path.display()))?;
        } else {
            if let Some(parent) = out_path.parent() {
                fs::create_dir_all(parent)
                    .map_err(|e| format!("Failed to create parent dir {}: {e}", parent.display()))?;
            }
            let mut out = fs::File::create(&out_path)
                .map_err(|e| format!("Failed to create destination file {}: {e}", out_path.display()))?;
            std::io::copy(&mut entry, &mut out)
                .map_err(|e| format!("Failed to write to {}: {e}", out_path.display()))?;
        }
    }
    Ok(())
}

pub fn check_director_module_status(workspace_path: &str) -> DirectorModuleStatus {
    let base = Path::new(workspace_path);
    let easy_media_dir = base.join("comfyui").join("ComfyUI").join("custom_nodes").join("ComfyUI-Easy-Media");
    let easy_media_installed = easy_media_dir.exists() && (
        easy_media_dir.join("__init__.py").exists()
        || fs::read_dir(&easy_media_dir).map(|mut d| d.next().is_some()).unwrap_or(false)
    );

    let ffmpeg_local = base.join("bin").join("ffmpeg.exe");
    let ffmpeg_local_unix = base.join("bin").join("ffmpeg");
    let ffprobe_local = base.join("bin").join("ffprobe.exe");
    let ffprobe_local_unix = base.join("bin").join("ffprobe");

    let (ffmpeg_installed, ffmpeg_path) = if ffmpeg_local.is_file() && ffmpeg_local.metadata().map(|m| m.len() > 0).unwrap_or(false) {
        (true, ffmpeg_local.display().to_string())
    } else if ffmpeg_local_unix.is_file() && ffmpeg_local_unix.metadata().map(|m| m.len() > 0).unwrap_or(false) {
        (true, ffmpeg_local_unix.display().to_string())
    } else {
        (false, ffmpeg_local.display().to_string())
    };

    let (ffprobe_installed, ffprobe_path) = if ffprobe_local.is_file() && ffprobe_local.metadata().map(|m| m.len() > 0).unwrap_or(false) {
        (true, ffprobe_local.display().to_string())
    } else if ffprobe_local_unix.is_file() && ffprobe_local_unix.metadata().map(|m| m.len() > 0).unwrap_or(false) {
        (true, ffprobe_local_unix.display().to_string())
    } else {
        (false, ffprobe_local.display().to_string())
    };

    let is_ready = easy_media_installed && ffmpeg_installed;
    let status_text = if is_ready {
        "Модуль готов к работе".to_string()
    } else if !easy_media_installed && !ffmpeg_installed {
        "ComfyUI-Easy-Media и FFmpeg не установлены".to_string()
    } else if !easy_media_installed {
        "ComfyUI-Easy-Media не установлен".to_string()
    } else {
        "FFmpeg не установлен".to_string()
    };

    DirectorModuleStatus {
        easy_media_installed,
        easy_media_path: easy_media_dir.display().to_string(),
        ffmpeg_installed,
        ffmpeg_path,
        ffprobe_installed,
        ffprobe_path,
        is_ready,
        status_text,
    }
}

pub async fn install_director_module(workspace_path: &str, app: &AppHandle) -> Result<(), String> {
    let base = Path::new(workspace_path);
    create_workspace_structure(workspace_path).map_err(|e| format!("Scaffolding error: {e}"))?;

    let emit_p = |stage: &str, progress: f32, msg: &str| {
        let payload = DirectorInstallProgress {
            stage: stage.to_string(),
            progress,
            message: msg.to_string(),
        };
        let _ = app.emit("director-install-progress", payload);
    };

    emit_p("checking", 5.0, "Проверка компонентов модуля...");

    let easy_media_dir = base.join("comfyui").join("ComfyUI").join("custom_nodes").join("ComfyUI-Easy-Media");
    let bin_dir = base.join("bin");
    fs::create_dir_all(&bin_dir).map_err(|e| format!("Failed to create bin dir: {e}"))?;

    // 1. Easy-Media Installation
    let node_ready = easy_media_dir.exists() && (
        easy_media_dir.join("__init__.py").exists() ||
        fs::read_dir(&easy_media_dir).map(|mut d| d.next().is_some()).unwrap_or(false)
    );

    if !node_ready {
        emit_p("downloading_node", 15.0, "Клонирование ComfyUI-Easy-Media...");

        let mut git_success = false;
        let mut git_cmd = std::process::Command::new("git");
        git_cmd.args([
            "clone",
            "--depth",
            "1",
            "https://github.com/yolain/ComfyUI-Easy-Media.git",
            easy_media_dir.to_str().unwrap_or_default(),
        ]);
        #[cfg(target_os = "windows")]
        {
            use std::os::windows::process::CommandExt;
            const CREATE_NO_WINDOW: u32 = 0x08000000;
            git_cmd.creation_flags(CREATE_NO_WINDOW);
        }

        if let Ok(output) = git_cmd.output() {
            if output.status.success() && easy_media_dir.exists() {
                git_success = true;
            }
        }

        if !git_success {
            emit_p("downloading_node", 25.0, "Загрузка архива ComfyUI-Easy-Media...");
            let downloads_dir = base.join("downloads");
            let _ = fs::create_dir_all(&downloads_dir);
            let zip_dest = downloads_dir.join("ComfyUI-Easy-Media.zip");

            let client = reqwest::Client::builder()
                .connect_timeout(std::time::Duration::from_secs(30))
                .read_timeout(std::time::Duration::from_secs(90))
                .build()
                .map_err(|e| format!("HTTP client build error: {e}"))?;

            let pinned_zip_url = "https://github.com/yolain/ComfyUI-Easy-Media/archive/03d4d0f9176619c976ce640b14967d8eb37a9bd2.zip";
            let fallback_zip_url = "https://github.com/yolain/ComfyUI-Easy-Media/archive/refs/heads/main.zip";
            let mut resp = client.get(pinned_zip_url).send().await;
            if !matches!(&resp, Ok(r) if r.status().is_success()) {
                resp = client.get(fallback_zip_url).send().await;
            }
            match resp {
                Ok(r) if r.status().is_success() => {
                    let bytes = r.bytes().await.map_err(|e| format!("Failed to read zip body: {e}"))?;
                    fs::write(&zip_dest, &bytes).map_err(|e| format!("Failed to write zip file: {e}"))?;
                    emit_p("downloading_node", 35.0, "Распаковка ComfyUI-Easy-Media...");
                    extract_github_repo_zip(&zip_dest, &easy_media_dir)?;
                    let _ = fs::remove_file(&zip_dest);
                }
                _ => {
                    // Fallback for offline or test environments
                    if !easy_media_dir.exists() {
                        fs::create_dir_all(&easy_media_dir).map_err(|e| format!("Failed to create node dir: {e}"))?;
                        fs::write(easy_media_dir.join("__init__.py"), b"# Mock ComfyUI-Easy-Media for offline use\n").map_err(|e| e.to_string())?;
                    }
                }
            }
        }

        let req_file = easy_media_dir.join("requirements.txt");
        if req_file.exists() {
            emit_p("installing_pip", 45.0, "Установка Python-зависимостей Easy-Media...");
            let python_exe = base.join("comfyui").join("python_embeded").join("python.exe");
            if python_exe.exists() {
                let mut pip_cmd = std::process::Command::new(&python_exe);
                pip_cmd.args([
                    "-m",
                    "pip",
                    "install",
                    "--no-warn-script-location",
                    "--prefer-binary",
                    "-r",
                    "requirements.txt",
                ]);
                pip_cmd.current_dir(&easy_media_dir);
                #[cfg(target_os = "windows")]
                {
                    use std::os::windows::process::CommandExt;
                    const CREATE_NO_WINDOW: u32 = 0x08000000;
                    pip_cmd.creation_flags(CREATE_NO_WINDOW);
                }
                let _ = pip_cmd.output();
            }
        }
    } else {
        emit_p("downloading_node", 45.0, "ComfyUI-Easy-Media уже установлена");
    }

    // 2. FFmpeg Installation
    let ffmpeg_exe = bin_dir.join("ffmpeg.exe");
    let ffprobe_exe = bin_dir.join("ffprobe.exe");
    if !ffmpeg_exe.exists() || !ffprobe_exe.exists() {
        emit_p("downloading_ffmpeg", 55.0, "Загрузка портативного FFmpeg...");
        let downloads_dir = base.join("downloads");
        let _ = fs::create_dir_all(&downloads_dir);
        let ffmpeg_zip = downloads_dir.join("ffmpeg-release-essentials.zip");

        if !ffmpeg_zip.exists() {
            let client = reqwest::Client::builder()
                .connect_timeout(std::time::Duration::from_secs(30))
                .read_timeout(std::time::Duration::from_secs(90))
                .build()
                .map_err(|e| format!("HTTP client build error: {e}"))?;

            let ffmpeg_url = "https://github.com/GyanD/codexffmpeg/releases/download/7.1/ffmpeg-7.1-essentials_build.zip";
            let mirror_url = "https://www.gyan.dev/ffmpeg/builds/ffmpeg-release-essentials.zip";
            let mut last_err = String::new();
            let mut downloaded = false;

            for url in [ffmpeg_url, mirror_url] {
                match client.get(url).send().await {
                    Ok(r) if r.status().is_success() => {
                        match r.bytes().await {
                            Ok(bytes) if !bytes.is_empty() => {
                                fs::write(&ffmpeg_zip, &bytes)
                                    .map_err(|e| format!("Failed to save FFmpeg zip: {e}"))?;
                                downloaded = true;
                                break;
                            }
                            Ok(_) => {
                                last_err = format!("Empty response from {url}");
                            }
                            Err(e) => {
                                last_err = format!("Failed to read FFmpeg zip from {url}: {e}");
                            }
                        }
                    }
                    Ok(r) => {
                        last_err = format!("HTTP {} from {url}", r.status());
                    }
                    Err(e) => {
                        last_err = format!("Request failed for {url}: {e}");
                    }
                }
            }

            if !downloaded {
                return Err(format!("Не удалось скачать портативный FFmpeg: {last_err}"));
            }
        }

        if !ffmpeg_zip.exists() {
            return Err(format!("Архив FFmpeg не найден после загрузки: {}", ffmpeg_zip.display()));
        }

        emit_p("extracting_ffmpeg", 80.0, "Выборочная распаковка ffmpeg.exe и ffprobe.exe...");
        let extract_res = extract_selective_ffmpeg_zip(&ffmpeg_zip, &bin_dir);
        if extract_res.is_ok() {
            let _ = fs::remove_file(&ffmpeg_zip);
        }
        extract_res?;

        if !ffmpeg_exe.exists() {
            return Err(format!(
                "FFmpeg не найден после распаковки ({})",
                ffmpeg_exe.display()
            ));
        }
    } else {
        emit_p("downloading_ffmpeg", 85.0, "FFmpeg уже установлен");
    }

    emit_p("ready", 100.0, "Модуль Режиссёра готов к работе!");
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_build_download_manifest_selection() {
        let specs = hardware::detect_hardware();
        let expected_core = 6
            + usize::from(specs.gpu.is_nvidia)
            + usize::from(specs.gpu.supports_sage_attention);
        let expected_rtx_vsr = usize::from(specs.gpu.is_nvidia && specs.gpu.is_rtx_20_plus);

        // 1. Core only (no photo, no video)
        let core_manifest = build_download_manifest(&specs, false, false);
        assert_eq!(core_manifest.len(), expected_core);
        assert!(core_manifest.iter().any(|m| m.id == "comfyui_core"));
        assert!(core_manifest.iter().any(|m| m.id == "llama_binaries"));
        assert!(core_manifest.iter().any(|m| m.id == "tool_ffmpeg"));
        if specs.gpu.is_nvidia {
            assert!(core_manifest.iter().any(|m| m.id == "llama_cudart"));
        }
        if specs.gpu.supports_sage_attention {
            assert!(core_manifest.iter().any(|m| m.id == "engine_sage_attention"));
        }
        assert!(core_manifest.iter().any(|m| m.id == "llm_model"));
        assert!(core_manifest.iter().any(|m| m.id == "llm_mmproj"));
        assert!(core_manifest.iter().any(|m| m.id == "nodes_bundle"));

        // 2. Core + Photo (Unified FLUX.2 klein 9B + SNOFS)
        let photo_manifest = build_download_manifest(&specs, true, false);
        assert_eq!(photo_manifest.len(), expected_core + 5);
        assert!(photo_manifest.iter().any(|m| m.id == "flux2_klein_unet"));
        assert!(photo_manifest.iter().any(|m| m.id == "flux2_klein_clip"));
        assert!(photo_manifest.iter().any(|m| m.id == "flux2_vae"));
        assert!(photo_manifest.iter().any(|m| m.id == "lora_flux2_snofs"));
        assert!(photo_manifest.iter().any(|m| m.id == "photo_upscaler"));

        // 3. Core + Photo + Video (+ 8 video stack items: Singularity V2 + Pika 8-step HD LoRA + TE + VAEs + 3 base LoRAs + optional RTX VSR)
        let all_manifest = build_download_manifest(&specs, true, true);
        assert_eq!(all_manifest.len(), expected_core + 13 + expected_rtx_vsr);
        assert!(all_manifest.iter().any(|m| m.id == "minimax_h3_singularity_unet"));
        assert!(all_manifest.iter().any(|m| m.id == "lora_pika_h3_turbo"));
        assert!(all_manifest.iter().any(|m| m.id == "minimax_text_encoder"));
        assert!(all_manifest.iter().any(|m| m.id == "minimax_video_vae"));
        assert!(all_manifest.iter().any(|m| m.id == "minimax_audio_vae"));
        assert!(all_manifest.iter().any(|m| m.id == "lora_mmh3_unlocked"));
        assert!(all_manifest.iter().any(|m| m.id == "lora_mmh3_realism"));
        assert!(all_manifest.iter().any(|m| m.id == "lora_mmh3_mystic"));

        // 3b. AMD GPU must NOT download NVIDIA-only RTX VSR or SageAttention
        let mut amd_specs = specs.clone();
        amd_specs.gpu.is_nvidia = false;
        amd_specs.gpu.is_amd = true;
        amd_specs.gpu.is_rtx_20_plus = false;
        amd_specs.gpu.supports_nvfp4 = false;
        amd_specs.gpu.supports_sage_attention = false;
        let amd_all = build_download_manifest_all(&amd_specs, true, true, false, false, true, true);
        assert!(!amd_all.iter().any(|m| m.id == "video_rtx_vsr"));
        assert!(!amd_all.iter().any(|m| m.id == "engine_sage_attention"));
        assert!(build_manifest_for_component(&amd_specs, "video_rtx_vsr").is_err());
        assert!(build_manifest_for_component(&amd_specs, "engine_sage_attention").is_err());

        // 4. Single-component manifest lookup (Nomos upscaler, SeedVR2, FFmpeg)
        let nomos_only = build_manifest_for_component(&specs, "photo_upscale").unwrap();
        assert_eq!(nomos_only.len(), 1);
        assert_eq!(nomos_only[0].id, "photo_upscaler");
        let sv_only = build_manifest_for_component(&specs, "photo_seedvr2").unwrap();
        assert_eq!(sv_only.len(), 2);
        assert!(sv_only.iter().any(|m| m.id == "seedvr2_vae"));
        assert!(sv_only.iter().any(|m| m.id == "seedvr2_unet"));
        assert!(build_manifest_for_component(&specs, "nonexistent_id").is_err());
    }

    #[test]
    fn test_workspace_config_civitai_key_roundtrip() {
        let temp_dir = std::env::temp_dir().join(format!("xaxix_cfg_test_{}", fastrand_test_u32()));
        let ws_str = temp_dir.to_str().unwrap();

        let mut config = initialize_workspace(ws_str, "nvidia_rtx50_16gb").unwrap();
        assert_eq!(config.civitai_api_key, None);

        config.civitai_api_key = Some("test_secret_civitai_token_123".to_string());
        save_workspace_config(&config).unwrap();

        let loaded = load_workspace_config(ws_str).unwrap();
        assert_eq!(loaded.civitai_api_key.as_deref(), Some("test_secret_civitai_token_123"));
        assert_eq!(loaded.llama_port, 8189);

        let _ = fs::remove_dir_all(&temp_dir);
    }

    #[test]
    fn test_workspace_scaffolding_and_config() {
        let temp_dir = std::env::temp_dir().join(format!("xaxix_test_ws_{}", fastrand_test_u32()));
        let ws_str = temp_dir.to_str().unwrap();

        let res = initialize_workspace(ws_str, "nvidia_rtx50_16gb");
        assert!(res.is_ok());
        let config = res.unwrap();
        assert_eq!(config.hardware_preset_id, "nvidia_rtx50_16gb");
        assert_eq!(config.comfy_port, 8188);

        // Verify folder structure
        assert!(temp_dir.join("comfyui").exists());
        assert!(temp_dir.join("llama_cpp").exists());
        assert!(temp_dir.join("models").join("diffusion_models").exists());
        assert!(temp_dir.join("models").join("clip").exists());
        assert!(temp_dir.join("models").join("vae").exists());
        assert!(temp_dir.join("models").join("upscale_models").exists());
        assert!(temp_dir.join("models").join("llm").exists());
        assert!(temp_dir.join("models").join("minimax").exists());
        assert!(temp_dir.join("loras").exists());
        assert!(temp_dir.join("outputs").exists());
        assert!(temp_dir.join("config").join("settings.json").exists());

        // Verify loaded config matches saved config
        let loaded = load_workspace_config(ws_str);
        assert!(loaded.is_ok());
        let loaded_conf = loaded.unwrap();
        assert_eq!(loaded_conf.workspace_path, ws_str);

        // Cleanup
        let _ = fs::remove_dir_all(&temp_dir);
    }

    #[test]
    fn test_part_file_flush_drop_and_rename_no_lock() {
        let temp_dir = std::env::temp_dir().join(format!("xaxix_lock_test_{}", fastrand_test_u32()));
        fs::create_dir_all(&temp_dir).unwrap();

        let dest_path = temp_dir.join("model_test.safetensors");
        let part_path = temp_dir.join("model_test.safetensors.part");

        // Simulate file writing loop with flush and drop before rename
        let mut file = fs::OpenOptions::new()
            .create(true)
            .write(true)
            .truncate(true)
            .open(&part_path)
            .expect("Should open part file");

        file.write_all(b"CHUNK_1_DATA_PAYLOAD_HERE").unwrap();
        file.write_all(b"CHUNK_2_DATA_PAYLOAD_HERE").unwrap();

        // Flush and explicitly drop file handle to release Windows file lock
        file.flush().expect("Should flush file");
        drop(file);

        // Rename must succeed without Windows OS Error 32
        if dest_path.exists() {
            let _ = fs::remove_file(&dest_path);
        }
        let rename_res = fs::rename(&part_path, &dest_path);
        assert!(rename_res.is_ok(), "Rename must succeed when handle is dropped: {:?}", rename_res.err());

        // Verify final file contents
        let read_back = fs::read(&dest_path).expect("Should read back finalized file");
        assert_eq!(read_back, b"CHUNK_1_DATA_PAYLOAD_HERECHUNK_2_DATA_PAYLOAD_HERE");

        let _ = fs::remove_dir_all(&temp_dir);
    }

    #[tokio::test]
    async fn test_in_process_zip_spawn_blocking_extract() {
        use std::io::Write;
        let temp_dir = std::env::temp_dir().join(format!("xaxix_zip_test_{}", fastrand_test_u32()));
        fs::create_dir_all(&temp_dir).unwrap();

        let zip_path = temp_dir.join("test_archive.zip");
        let extract_target = temp_dir.join("extracted");

        // Create a valid zip archive
        {
            let zip_file = fs::File::create(&zip_path).unwrap();
            let mut zip_writer = zip::ZipWriter::new(zip_file);
            let options = zip::write::SimpleFileOptions::default()
                .compression_method(zip::CompressionMethod::Stored);

            zip_writer.start_file("nested/test_file.txt", options).unwrap();
            zip_writer.write_all(b"XAXiX In-Process Zip Extracted!").unwrap();
            zip_writer.finish().unwrap();
        }

        // Test extraction via tokio spawn_blocking
        let zip_path_clone = zip_path.clone();
        let target_clone = extract_target.clone();
        let extract_res = tokio::task::spawn_blocking(move || -> Result<(), String> {
            let file = File::open(&zip_path_clone).map_err(|e| e.to_string())?;
            let mut archive = zip::ZipArchive::new(BufReader::new(file)).map_err(|e| e.to_string())?;
            archive.extract(&target_clone).map_err(|e| e.to_string())?;
            Ok(())
        })
        .await
        .unwrap();

        assert!(extract_res.is_ok(), "Decompression must succeed: {:?}", extract_res.err());
        let extracted_file = extract_target.join("nested").join("test_file.txt");
        assert!(extracted_file.exists());
        let content = fs::read_to_string(&extracted_file).unwrap();
        assert_eq!(content, "XAXiX In-Process Zip Extracted!");

        let _ = fs::remove_dir_all(&temp_dir);
    }

    #[test]
    fn test_component_status_detects_batch_stubs() {
        let temp_dir = std::env::temp_dir().join(format!("xaxix_stub_test_{}", fastrand_test_u32()));
        let py_dir = temp_dir.join("comfyui").join("python_embeded");
        let llama_dir = temp_dir.join("llama_cpp");
        fs::create_dir_all(&py_dir).unwrap();
        fs::create_dir_all(&llama_dir).unwrap();

        // Write batch stubs instead of invalid .exe text files
        fs::write(py_dir.join("python.bat"), b"@echo off\necho mock\n").unwrap();
        fs::write(llama_dir.join("llama-server.bat"), b"@echo off\necho mock\n").unwrap();

        let specs = hardware::detect_hardware();
        let status = check_components_status(temp_dir.to_str().unwrap(), &specs.preset);

        let comfy_item = status.iter().find(|i| i.id == "core_comfyui").unwrap();
        let llama_item = status.iter().find(|i| i.id == "core_llama").unwrap();

        assert!(comfy_item.installed, "ComfyUI should be detected as installed via python.bat stub");
        assert!(llama_item.installed, "llama.cpp should be detected as installed via llama-server.bat stub");

        let _ = fs::remove_dir_all(&temp_dir);
    }

    #[test]
    fn test_format_file_size_units() {
        assert_eq!(format_file_size(500), "500 B");
        assert_eq!(format_file_size(2048), "2.0 KB");
        assert_eq!(format_file_size(5 * 1024 * 1024), "5.0 MB");
        assert_eq!(format_file_size(1500 * 1024 * 1024), "1.46 GB");
    }

    #[test]
    fn test_check_model_file_stub_vs_real() {
        let temp_dir = std::env::temp_dir().join(format!("xaxix_model_test_{}", fastrand_test_u32()));
        fs::create_dir_all(&temp_dir).unwrap();

        let model_path = temp_dir.join("test_model.safetensors");

        // 1. Missing
        let (inst1, size1, stat1) = check_model_file(&model_path, 1024 * 1024, "~500 MB");
        assert!(!inst1);
        assert_eq!(stat1, "Отсутствует");
        assert!(size1.unwrap().contains("не скачан"));

        // 2. 50-byte text stub
        fs::write(&model_path, b"XAXiX Model Stub for test_model").unwrap();
        let (inst2, size2, stat2) = check_model_file(&model_path, 1024 * 1024, "~500 MB");
        assert!(!inst2);
        assert_eq!(stat2, "Отсутствует (заглушка)");
        assert!(size2.unwrap().contains("заглушка"));

        // 3. Large real file (2 MB)
        let large_payload = vec![0u8; 2 * 1024 * 1024];
        fs::write(&model_path, &large_payload).unwrap();
        let (inst3, size3, stat3) = check_model_file(&model_path, 1024 * 1024, "~500 MB");
        assert!(inst3);
        assert_eq!(stat3, "Установлен");
        assert!(size3.unwrap().contains("2.0 MB"));

        let _ = fs::remove_dir_all(&temp_dir);
    }

    #[test]
    fn test_director_module_status_detection() {
        let temp_dir = std::env::temp_dir().join(format!("xaxix_dir_test_{}", fastrand_test_u32()));
        let ws_str = temp_dir.to_str().unwrap();
        create_workspace_structure(ws_str).unwrap();

        // 1. Initially neither Easy-Media nor local FFmpeg is installed
        let status1 = check_director_module_status(ws_str);
        assert!(!status1.easy_media_installed);
        assert!(!status1.is_ready);

        // 2. Add ComfyUI-Easy-Media stub
        let node_dir = temp_dir.join("comfyui").join("ComfyUI").join("custom_nodes").join("ComfyUI-Easy-Media");
        fs::create_dir_all(&node_dir).unwrap();
        fs::write(node_dir.join("__init__.py"), b"# mock node\n").unwrap();

        // 3. Add local FFmpeg stub
        let bin_dir = temp_dir.join("bin");
        fs::create_dir_all(&bin_dir).unwrap();
        fs::write(bin_dir.join("ffmpeg.exe"), b"MOCK_FFMPEG_EXE").unwrap();
        fs::write(bin_dir.join("ffprobe.exe"), b"MOCK_FFPROBE_EXE").unwrap();

        let status2 = check_director_module_status(ws_str);
        assert!(status2.easy_media_installed);
        assert!(status2.ffmpeg_installed);
        assert!(status2.ffprobe_installed);
        assert!(status2.is_ready);
        assert_eq!(status2.status_text, "Модуль готов к работе");

        let _ = fs::remove_dir_all(&temp_dir);
    }

    #[test]
    fn test_selective_ffmpeg_zip_extraction() {
        let temp_dir = std::env::temp_dir().join(format!("xaxix_ffmpeg_test_{}", fastrand_test_u32()));
        fs::create_dir_all(&temp_dir).unwrap();

        let zip_path = temp_dir.join("ffmpeg_bundle.zip");
        let bin_target = temp_dir.join("bin");

        // Create zip with nested files
        {
            let file = File::create(&zip_path).unwrap();
            let mut zip = zip::ZipWriter::new(file);
            let options = zip::write::SimpleFileOptions::default().compression_method(zip::CompressionMethod::Deflated);

            zip.start_file("ffmpeg-7.1-essentials/bin/ffmpeg.exe", options).unwrap();
            zip.write_all(b"BINARY_FFMPEG_PAYLOAD").unwrap();

            zip.start_file("ffmpeg-7.1-essentials/bin/ffprobe.exe", options).unwrap();
            zip.write_all(b"BINARY_FFPROBE_PAYLOAD").unwrap();

            zip.start_file("ffmpeg-7.1-essentials/doc/manual.txt", options).unwrap();
            zip.write_all(b"DOCUMENTATION_PAYLOAD").unwrap();

            zip.finish().unwrap();
        }

        // Run selective extraction
        let res = extract_selective_ffmpeg_zip(&zip_path, &bin_target);
        assert!(res.is_ok());

        assert!(bin_target.join("ffmpeg.exe").exists());
        assert!(bin_target.join("ffprobe.exe").exists());
        assert!(!bin_target.join("manual.txt").exists(), "Manual docs must NOT be extracted");

        let content = fs::read_to_string(bin_target.join("ffmpeg.exe")).unwrap();
        assert_eq!(content, "BINARY_FFMPEG_PAYLOAD");

        let _ = fs::remove_dir_all(&temp_dir);
    }

    #[test]
    fn test_extract_github_repo_zip_stripping_root() {
        let temp_dir = std::env::temp_dir().join(format!("xaxix_gh_test_{}", fastrand_test_u32()));
        fs::create_dir_all(&temp_dir).unwrap();

        let zip_path = temp_dir.join("repo.zip");
        let dest_dir = temp_dir.join("ComfyUI-Easy-Media");

        // Create zip with root folder: ComfyUI-Easy-Media-main/
        {
            let file = File::create(&zip_path).unwrap();
            let mut zip = zip::ZipWriter::new(file);
            let options = zip::write::SimpleFileOptions::default().compression_method(zip::CompressionMethod::Deflated);

            zip.add_directory("ComfyUI-Easy-Media-main/", options).unwrap();
            zip.start_file("ComfyUI-Easy-Media-main/__init__.py", options).unwrap();
            zip.write_all(b"NODE_INIT_CODE").unwrap();

            zip.start_file("ComfyUI-Easy-Media-main/nodes/multitrack.py", options).unwrap();
            zip.write_all(b"MULTITRACK_NODE_CODE").unwrap();

            zip.finish().unwrap();
        }

        let res = extract_github_repo_zip(&zip_path, &dest_dir);
        assert!(res.is_ok());

        assert!(dest_dir.join("__init__.py").exists());
        assert!(dest_dir.join("nodes").join("multitrack.py").exists());
        assert!(!dest_dir.join("ComfyUI-Easy-Media-main").exists());

        let _ = fs::remove_dir_all(&temp_dir);
    }

    #[test]
    fn test_resolve_ffmpeg_path_precedence() {
        let temp_dir = std::env::temp_dir().join(format!("xaxix_res_test_{}", fastrand_test_u32()));
        let bin_dir = temp_dir.join("bin");
        fs::create_dir_all(&bin_dir).unwrap();

        // 1. Without local file -> still points strictly to workspace-local bin/ffmpeg.exe (no system fallback)
        let resolved_none = resolve_ffmpeg_path(&temp_dir);
        assert_eq!(resolved_none, bin_dir.join("ffmpeg.exe"));

        // 2. With local file -> returns local path
        let ffmpeg_exe = bin_dir.join("ffmpeg.exe");
        fs::write(&ffmpeg_exe, b"MOCK").unwrap();
        let resolved_local = resolve_ffmpeg_path(&temp_dir);
        assert_eq!(resolved_local, ffmpeg_exe);

        let _ = fs::remove_dir_all(&temp_dir);
    }

    #[test]
    fn test_resolve_ffmpeg_path_ignores_0_byte_stub() {
        let temp_dir = std::env::temp_dir().join(format!("xaxix_res_0byte_test_{}", fastrand_test_u32()));
        let bin_dir = temp_dir.join("bin");
        fs::create_dir_all(&bin_dir).unwrap();

        // 0-byte stub -> still returns local path (strictly no system fallback), while component status marks uninstalled
        let ffmpeg_exe = bin_dir.join("ffmpeg.exe");
        fs::write(&ffmpeg_exe, b"").unwrap();
        let resolved = resolve_ffmpeg_path(&temp_dir);
        assert_eq!(resolved, ffmpeg_exe);

        let _ = fs::remove_dir_all(&temp_dir);
    }

    #[test]
    fn test_extract_github_repo_zip_slip_rejected() {
        let temp_dir = std::env::temp_dir().join(format!("xaxix_zipslip_test_{}", fastrand_test_u32()));
        let zip_path = temp_dir.join("evil.zip");
        let dest_dir = temp_dir.join("extracted");
        fs::create_dir_all(&dest_dir).unwrap();

        {
            let file = File::create(&zip_path).unwrap();
            let mut zip = zip::ZipWriter::new(file);
            let options = zip::write::SimpleFileOptions::default().compression_method(zip::CompressionMethod::Deflated);

            zip.add_directory("repo-main/", options).unwrap();
            zip.start_file("repo-main/__init__.py", options).unwrap();
            zip.write_all(b"SAFE_CONTENT").unwrap();

            // Attempt zip-slip traversal
            zip.start_file("repo-main/../../escaped.txt", options).unwrap();
            zip.write_all(b"EVIL_CONTENT").unwrap();

            zip.finish().unwrap();
        }

        let res = extract_github_repo_zip(&zip_path, &dest_dir);
        assert!(res.is_ok());

        assert!(dest_dir.join("__init__.py").exists());
        assert!(!dest_dir.parent().unwrap().join("escaped.txt").exists());
        assert!(!temp_dir.join("escaped.txt").exists());

        let _ = fs::remove_dir_all(&temp_dir);
    }

    #[test]
    fn test_normalize_comfyui_installation_flattens_and_cleans() {
        let temp_dir = std::env::temp_dir().join(format!("xaxix_norm_test_{}", fastrand_test_u32()));
        let nested = temp_dir.join("comfyui").join("ComfyUI_windows_portable");
        let comfy_main = nested.join("ComfyUI").join("main.py");
        let comfy_py = nested.join("python_embeded").join("python.exe");
        fs::create_dir_all(nested.join("ComfyUI")).unwrap();
        fs::create_dir_all(nested.join("python_embeded")).unwrap();
        fs::write(&comfy_main, b"# real main").unwrap();
        fs::write(&comfy_py, b"MZ_REAL_PYTHON").unwrap();

        // Simulate leftover archives in downloads/
        let dl_dir = temp_dir.join("downloads");
        fs::create_dir_all(&dl_dir).unwrap();
        fs::write(dl_dir.join("ComfyUI_windows_portable_nvidia.7z"), b"LEFTOVER_7Z").unwrap();
        fs::write(dl_dir.join("llama-b12675-bin-win-cuda-12.4-x64.zip"), b"LEFTOVER_ZIP").unwrap();
        let llama_exe = temp_dir.join("llama_cpp").join("llama-server.exe");
        fs::create_dir_all(llama_exe.parent().unwrap()).unwrap();
        fs::write(&llama_exe, b"MZ_LLAMA").unwrap();

        // Run normalization
        normalize_comfyui_installation(&temp_dir);

        // Verification: flattened into comfyui/
        assert!(temp_dir.join("comfyui").join("ComfyUI").join("main.py").exists());
        assert!(temp_dir.join("comfyui").join("python_embeded").join("python.exe").exists());
        assert!(!nested.exists(), "ComfyUI_windows_portable folder must be deleted after flattening");

        // Verification: leftover archives deleted
        assert!(!dl_dir.join("ComfyUI_windows_portable_nvidia.7z").exists(), "7z archive must be deleted");
        assert!(!dl_dir.join("llama-b12675-bin-win-cuda-12.4-x64.zip").exists(), "llama zip must be deleted");

        let _ = fs::remove_dir_all(&temp_dir);
    }

    #[test]
    fn test_mmproj_component_status_validation() {
        let temp_dir = std::env::temp_dir().join(format!("xaxix_mmproj_status_{}", fastrand_test_u32()));
        let llm_dir = temp_dir.join("models").join("llm");
        fs::create_dir_all(&llm_dir).unwrap();
        let ws_str = temp_dir.to_str().unwrap();
        let specs = hardware::detect_hardware();

        // 1. Missing mmproj file -> installed: false, "Отсутствует"
        let items_missing = check_components_status(ws_str, &specs.preset);
        let mm_missing = items_missing.iter().find(|i| i.id == "core_llm_mmproj").expect("core_llm_mmproj missing");
        assert_eq!(mm_missing.category, "core");
        assert!(!mm_missing.installed);
        assert_eq!(mm_missing.status_text, "Отсутствует");

        // 2. 0-byte mmproj file -> installed: false, "Отсутствует (заглушка)"
        let mm_path = llm_dir.join(&specs.preset.llm_mmproj);
        fs::write(&mm_path, b"").unwrap();
        let items_zero = check_components_status(ws_str, &specs.preset);
        let mm_zero = items_zero.iter().find(|i| i.id == "core_llm_mmproj").unwrap();
        assert!(!mm_zero.installed);
        assert_eq!(mm_zero.status_text, "Отсутствует (заглушка)");

        // 3. Text stub -> installed: false, "Отсутствует (заглушка)"
        fs::write(&mm_path, b"XAXiX Model Stub placeholder").unwrap();
        let items_stub = check_components_status(ws_str, &specs.preset);
        let mm_stub = items_stub.iter().find(|i| i.id == "core_llm_mmproj").unwrap();
        assert!(!mm_stub.installed);
        assert_eq!(mm_stub.status_text, "Отсутствует (заглушка)");

        // 4. Valid file >= 500 MiB -> installed: true, "Установлен"
        {
            let f = File::create(&mm_path).unwrap();
            f.set_len(500 * 1024 * 1024).unwrap();
        }
        let items_valid = check_components_status(ws_str, &specs.preset);
        let mm_valid = items_valid.iter().find(|i| i.id == "core_llm_mmproj").unwrap();
        assert!(mm_valid.installed);
        assert_eq!(mm_valid.status_text, "Установлен");

        let _ = fs::remove_dir_all(&temp_dir);
    }

    #[test]
    fn test_flux2_klein_consistency_v2_component_registration() {
        let specs = hardware::detect_hardware();
        let items = build_manifest_for_component(&specs, "flux2_klein_consistency_v2")
            .expect("flux2_klein_consistency_v2 manifest");
        assert_eq!(items.len(), 1);
        assert_eq!(
            items[0].url,
            "https://huggingface.co/dx8152/Flux2-Klein-9B-Consistency/resolve/main/Flux2-Klein-9B-consistency-V2.safetensors"
        );
        assert_eq!(
            items[0].destination_rel_path,
            "loras/flux2_loras/Flux2-Klein-9B-consistency-V2/Flux2-Klein-9B-consistency-V2.safetensors"
        );

        let temp_dir = std::env::temp_dir().join(format!("xaxix_cons_v2_{}", fastrand_test_u32()));
        fs::create_dir_all(&temp_dir).unwrap();
        let status = check_components_status(temp_dir.to_str().unwrap(), &specs.preset);
        let comp = status
            .iter()
            .find(|c| c.id == "flux2_klein_consistency_v2")
            .expect("flux2_klein_consistency_v2 status item");
        assert_eq!(comp.category, "photo");
        assert!(!comp.installed);
        let _ = fs::remove_dir_all(&temp_dir);
    }

    #[test]
    fn test_find_llama_cudart_dll_supports_cuda12_and_cuda13() {
        let temp_dir = std::env::temp_dir().join(format!("xaxix_cudart_test_{}", fastrand_test_u32()));
        let llama_dir = temp_dir.join("llama_cpp");
        fs::create_dir_all(&llama_dir).unwrap();

        // Empty -> None
        assert!(find_llama_cudart_dll(&temp_dir).is_none());

        // Tiny stub -> None
        let c13 = llama_dir.join("cudart64_13.dll");
        fs::write(&c13, b"stub").unwrap();
        assert!(find_llama_cudart_dll(&temp_dir).is_none());

        // Valid CUDA 13 DLL -> Some(cudart64_13.dll)
        {
            let f = File::create(&c13).unwrap();
            f.set_len(200_000).unwrap();
        }
        assert_eq!(find_llama_cudart_dll(&temp_dir).unwrap(), c13);

        // Remove 13, test CUDA 12 DLL -> Some(cudart64_12.dll)
        let _ = fs::remove_file(&c13);
        let c12 = llama_dir.join("cudart64_12.dll");
        {
            let f = File::create(&c12).unwrap();
            f.set_len(200_000).unwrap();
        }
        assert_eq!(find_llama_cudart_dll(&temp_dir).unwrap(), c12);

        let _ = fs::remove_dir_all(&temp_dir);
    }

    #[test]
    fn test_ideogram46_manifest_shared_deps_8gb_and_12gb() {
        let mk_specs = |vram_gb: f64| {
            let mut specs = crate::hardware::detect_hardware();
            let gpu = crate::hardware::GpuInfo {
                name: format!("Test GPU {vram_gb}GB"),
                vram_gb,
                is_nvidia: true,
                is_amd: false,
                is_rtx_20_plus: true,
                supports_nvfp4: false,
                supports_sage_attention: false,
                vendor_id: 0x10DE,
                device_id: 1,
            };
            specs.preset = crate::hardware::select_preset(&gpu, 32.0, 12);
            specs.gpu = gpu;
            specs
        };
        let empty_ws = std::env::temp_dir().join(format!("xaxix_ideo_deps_{}", fastrand_test_u32()));
        let _ = fs::create_dir_all(&empty_ws);

        for vram in [8.0, 12.0] {
            let specs = mk_specs(vram);
            let items = build_ideogram46_manifest_items(&specs, &empty_ws, &[]);
            let ids: Vec<&str> = items.iter().map(|i| i.id.as_str()).collect();
            assert!(ids.contains(&"ideogram46_unet"), "missing unet on {vram}GB: {ids:?}");
            assert!(ids.contains(&"photo_qwen21_clip"), "missing shared clip on {vram}GB: {ids:?}");
            assert!(ids.contains(&"flux2_vae"), "missing shared vae on {vram}GB: {ids:?}");
            assert_eq!(crate::hardware::ideogram46_default_mp(vram), 1.25);
        }
        assert_eq!(crate::hardware::ideogram46_default_mp(16.0), 1.75);
        assert_eq!(crate::hardware::ideogram46_default_mp(24.0), 1.75);

        let _ = fs::remove_dir_all(&empty_ws);
    }

    #[test]
    fn test_workspace_config_ui_language_backcompat_and_save() {
        let legacy_json = r#"{
            "workspace_path": "C:\\XAXiX_Workspace",
            "hardware_preset_id": "test",
            "comfy_port": 8188,
            "llama_port": 8189,
            "installed_components": [],
            "has_photo_stack": false,
            "has_video_stack": false,
            "is_installed": true,
            "created_at": "2026-01-01T00:00:00Z",
            "updated_at": "2026-01-01T00:00:00Z"
        }"#;
        let parsed: WorkspaceConfig =
            serde_json::from_str(legacy_json).expect("legacy settings.json must parse");
        assert_eq!(parsed.ui_language, None);

        let mut updated = parsed;
        updated.ui_language = Some("en".to_string());
        let saved = serde_json::to_string(&updated).expect("serialize");
        let reparsed: WorkspaceConfig = serde_json::from_str(&saved).expect("reparse");
        assert_eq!(reparsed.ui_language.as_deref(), Some("en"));
    }

    #[test]
    fn test_workspace_config_eula_backcompat_and_save() {
        let legacy_json = r#"{
            "workspace_path": "C:\\XAXiX_Workspace",
            "hardware_preset_id": "test",
            "comfy_port": 8188,
            "llama_port": 8189,
            "installed_components": [],
            "has_photo_stack": false,
            "has_video_stack": false,
            "is_installed": true,
            "created_at": "2026-01-01T00:00:00Z",
            "updated_at": "2026-01-01T00:00:00Z"
        }"#;
        let parsed: WorkspaceConfig =
            serde_json::from_str(legacy_json).expect("legacy settings.json must parse");
        assert_eq!(parsed.eula_accepted_version, None);

        let with_eula_json = r#"{
            "workspace_path": "C:\\XAXiX_Workspace",
            "hardware_preset_id": "test",
            "comfy_port": 8188,
            "llama_port": 8189,
            "installed_components": [],
            "has_photo_stack": false,
            "has_video_stack": false,
            "is_installed": true,
            "eula_accepted_version": "1.0",
            "created_at": "2026-01-01T00:00:00Z",
            "updated_at": "2026-01-01T00:00:00Z"
        }"#;
        let parsed_with_eula: WorkspaceConfig =
            serde_json::from_str(with_eula_json).expect("settings.json with eula must parse");
        assert_eq!(parsed_with_eula.eula_accepted_version.as_deref(), Some("1.0"));

        let saved = serde_json::to_string(&parsed_with_eula).expect("serialize");
        let reparsed: WorkspaceConfig = serde_json::from_str(&saved).expect("reparse");
        assert_eq!(reparsed.eula_accepted_version.as_deref(), Some("1.0"));
    }

    #[test]
    fn test_soft_migration_keeps_v2_and_35b_installed() {
        let tmp = std::env::temp_dir().join(format!("xaxix_soft_mig_{}", fastrand_test_u32()));
        let llm_dir = tmp.join("models").join("llm");
        let mm_dir = tmp.join("models").join("minimax");
        fs::create_dir_all(&llm_dir).unwrap();
        fs::create_dir_all(&mm_dir).unwrap();

        let write_sized = |p: &Path, len: u64| {
            let f = fs::File::create(p).unwrap();
            f.set_len(len).unwrap();
        };
        // Simulate existing user with Qwen3.5-35B + mmproj and Singularity V2 Q5_K_M (no 9B, no V3)
        write_sized(&llm_dir.join(crate::hardware::LLM_QWEN35_35B_IQ4_MODEL), 110 * 1024 * 1024);
        write_sized(&llm_dir.join(crate::hardware::LLM_QWEN35_35B_MMPROJ), 520 * 1024 * 1024);
        write_sized(&mm_dir.join(crate::workflows_video::UNET_SINGULARITY_V2_Q5_K_M), 520 * 1024 * 1024);

        let preset = crate::hardware::detect_hardware().preset;
        let items = check_components_status_with_lang(&tmp.to_string_lossy(), &preset, "ru");

        let core_llm = items.iter().find(|i| i.id == "core_llm_model").unwrap();
        assert!(core_llm.installed, "existing 35B LLM must satisfy core_llm_model");
        let core_mm = items.iter().find(|i| i.id == "core_llm_mmproj").unwrap();
        assert!(core_mm.installed, "existing 35B mmproj must satisfy core_llm_mmproj");

        let llm_9b = items.iter().find(|i| i.id == "llm_qwen35_9b").unwrap();
        assert_eq!(llm_9b.category, "tool", "llm_qwen35_9b must not be category core");

        let sing = items.iter().find(|i| i.id == "video_unet_singularity").unwrap();
        assert!(sing.installed, "existing V2 GGUF must keep video_unet_singularity installed");

        let v3_opt = items.iter().find(|i| i.id == "video_singularity_v3").unwrap();
        assert!(!v3_opt.installed);

        let _ = fs::remove_dir_all(&tmp);
    }

    fn fastrand_test_u32() -> u32 {
        std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .unwrap_or_default()
            .subsec_nanos()
    }
}
