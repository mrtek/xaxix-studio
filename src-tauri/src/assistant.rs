use base64::Engine as _;
use serde::{Deserialize, Serialize};
use std::collections::{HashMap, HashSet};
use std::io::Cursor;
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicBool, AtomicU64, Ordering};
use std::sync::Arc;
use std::time::{Instant, SystemTime, UNIX_EPOCH};
use tauri::{AppHandle, Emitter};

use crate::downloader::{chrono_now_string, load_workspace_config};
use crate::edit_presets::load_edit_smart_presets;
use crate::hardware;
use crate::llama::{parse_sse_line, resolve_llm_model_and_mmproj, resolve_mmproj_path_for, LlamaManager};
use crate::logger::AppLogger;
use crate::loras::get_loras_registry_with_status;
use crate::process_manager::ProcessRegistry;
use crate::whisper;

const EMBEDDED_ASSISTANT_KB_JSON: &str = include_str!("../../resources/assistant_knowledge.json");
const EMBEDDED_PRESETS_JSON: &str = include_str!("../../resources/edit_smart_presets.json");

pub const ALLOWED_ACTION_IDS: &[&str] = &[
    "send_prompt_to_photo",
    "send_prompt_to_video",
    "open_preset",
    "open_tab",
    "open_component_manager",
    "open_watermark_settings",
];

const ALLOWED_TABS: &[&str] = &[
    "images",
    "videos",
    "director",
    "gallery",
    "characters",
    "loras",
    "settings",
];

const ALLOWED_PHOTO_MODES: &[&str] = &["txt2img", "ref2img"];
const ALLOWED_VIDEO_MODES: &[&str] = &["txt2vid", "img2vid", "flf2vid", "ref2vid"];

const IDLE_UNLOAD_SECONDS: u64 = 420; // 7 minutes of chat inactivity
const MAX_ASSISTANT_IMAGES: usize = 3;
const MAX_VLM_DIM: u32 = 1024;
const MAX_SAVED_PREVIEW_DATA_URL_LEN: usize = 48 * 1024;
const MAX_KB_CONTEXT_CHARS: usize = 5500;
const MAX_CHAT_HISTORY_MESSAGES: usize = 10;
const MAX_LOG_LINES: usize = 40;

fn now_epoch_ms() -> u64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|d| d.as_millis() as u64)
        .unwrap_or(0)
}

pub struct AssistantManager {
    abort_flag: Arc<AtomicBool>,
    last_activity_ms: Arc<AtomicU64>,
    idle_watcher_started: Arc<AtomicBool>,
}

impl Default for AssistantManager {
    fn default() -> Self {
        Self::new()
    }
}

impl AssistantManager {
    pub fn new() -> Self {
        Self {
            abort_flag: Arc::new(AtomicBool::new(false)),
            last_activity_ms: Arc::new(AtomicU64::new(now_epoch_ms())),
            idle_watcher_started: Arc::new(AtomicBool::new(false)),
        }
    }

    pub fn request_abort(&self) {
        self.abort_flag.store(true, Ordering::SeqCst);
    }

    pub fn clear_abort(&self) {
        self.abort_flag.store(false, Ordering::SeqCst);
    }

    pub fn is_aborted(&self) -> bool {
        self.abort_flag.load(Ordering::SeqCst)
    }

    pub fn touch_activity(&self) {
        self.last_activity_ms.store(now_epoch_ms(), Ordering::SeqCst);
    }

    pub fn ensure_idle_watcher(
        &self,
        llama: Arc<LlamaManager>,
        processes: Arc<ProcessRegistry>,
        app: AppHandle,
    ) {
        if self.idle_watcher_started.swap(true, Ordering::SeqCst) {
            return;
        }
        let last_activity = Arc::clone(&self.last_activity_ms);
        tauri::async_runtime::spawn(async move {
            loop {
                tokio::time::sleep(tokio::time::Duration::from_secs(30)).await;
                if !llama.is_running.load(Ordering::SeqCst) || llama.is_busy.load(Ordering::SeqCst) {
                    continue;
                }
                let idle_ms = now_epoch_ms().saturating_sub(last_activity.load(Ordering::SeqCst));
                if idle_ms >= IDLE_UNLOAD_SECONDS * 1000 {
                    AppLogger::info(
                        "assistant",
                        "ИИ-ассистент неактивен > 7 мин — автовыгрузка llama.cpp из VRAM.",
                    );
                    let _ = llama.stop(&processes, app.clone());
                }
            }
        });
    }
}

// ---------------------------------------------------------------------------
// Knowledge Base structs & routing
// ---------------------------------------------------------------------------

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct KnowledgeSection {
    pub keywords: Vec<String>,
    #[serde(default)]
    pub preset_ids: Option<Vec<String>>,
    #[serde(default)]
    pub action_ids: Option<Vec<String>>,
    pub content_ru: String,
    pub content_en: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct AssistantKnowledgeBase {
    pub version: String,
    pub max_section_chars: usize,
    pub sections: HashMap<String, KnowledgeSection>,
}

pub fn load_knowledge_base() -> Result<AssistantKnowledgeBase, String> {
    serde_json::from_str::<AssistantKnowledgeBase>(EMBEDDED_ASSISTANT_KB_JSON)
        .map_err(|e| format!("Invalid assistant_knowledge.json: {e}"))
}

/// Checks if the user's message asks about an error, crash, OOM, or log.
pub fn should_auto_include_logs(query: &str) -> bool {
    let low = query.to_lowercase();
    const TRIGGERS: &[&str] = &[
        "ошибк",
        "сбой",
        "не работает",
        "упал",
        "вылет",
        "лог",
        "чёрный экран",
        "черный экран",
        "завис",
        "error",
        "crash",
        "failed",
        "oom",
        "out of memory",
        "cuda",
        "rocm",
        "traceback",
        "exception",
        "bug",
        "log",
    ];
    TRIGGERS.iter().any(|t| low.contains(t))
}

/// Selects only the KB sections relevant to `query` (+ compact action card format)
/// so local 9B LLM context stays fast and focused.
pub fn select_relevant_kb_sections(
    kb: &AssistantKnowledgeBase,
    query: &str,
    ui_lang: &str,
    max_total_chars: usize,
) -> String {
    let is_en = crate::i18n::is_en(ui_lang);
    let q_low = query.to_lowercase();
    let candidates = ["tabs", "features", "presets", "troubleshooting"];

    let mut matched: Vec<(&str, usize)> = Vec::new();
    for key in candidates {
        if let Some(sec) = kb.sections.get(key) {
            let hits = sec
                .keywords
                .iter()
                .filter(|kw| !kw.trim().is_empty() && q_low.contains(&kw.to_lowercase()))
                .count();
            if hits > 0 {
                matched.push((key, hits));
            }
        }
    }
    matched.sort_by(|a, b| b.1.cmp(&a.1));

    let mut chosen: Vec<&str> = if matched.is_empty() {
        vec!["tabs", "features"]
    } else {
        matched.into_iter().take(2).map(|(k, _)| k).collect()
    };

    // Always append action_cards schema last so model knows valid button format.
    if kb.sections.contains_key("action_cards") && !chosen.contains(&"action_cards") {
        chosen.push("action_cards");
    }

    let mut out = String::new();
    for key in chosen {
        let Some(sec) = kb.sections.get(key) else {
            continue;
        };
        let text = if is_en {
            sec.content_en.trim()
        } else {
            sec.content_ru.trim()
        };
        let block = format!("### [KB:{key}]\n{text}\n\n");
        if out.chars().count() + block.chars().count() <= max_total_chars {
            out.push_str(&block);
        } else {
            let remaining = max_total_chars.saturating_sub(out.chars().count());
            if remaining > 120 {
                let truncated: String = block.chars().take(remaining.saturating_sub(3)).collect();
                out.push_str(&truncated);
                out.push_str("...");
            }
            break;
        }
    }
    out
}

// ---------------------------------------------------------------------------
// Public API types
// ---------------------------------------------------------------------------

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
pub struct AssistantActionCard {
    pub action_id: String,
    pub label: String,
    #[serde(default)]
    pub params: serde_json::Value,
}

#[derive(Debug, Clone, Serialize, Deserialize, Default)]
pub struct AssistantAttachment {
    #[serde(default)]
    pub path: Option<String>,
    #[serde(default)]
    pub preview_data_url: Option<String>,
    #[serde(default)]
    pub name: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct AssistantMessage {
    pub id: String,
    pub role: String, // "user" | "assistant"
    pub content: String,
    pub timestamp: String,
    #[serde(default)]
    pub attachments: Vec<AssistantAttachment>,
    #[serde(default)]
    pub actions: Vec<AssistantActionCard>,
    #[serde(default)]
    pub included_logs: bool,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct AssistantChat {
    pub id: String,
    pub title: String,
    pub created_at: String,
    pub updated_at: String,
    #[serde(default)]
    pub messages: Vec<AssistantMessage>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct AssistantChatSummary {
    pub id: String,
    pub title: String,
    pub updated_at: String,
    pub message_count: usize,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct AssistantProfileInfo {
    pub id: String,
    pub label: String,
    pub installed: bool,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct AssistantStatus {
    pub llm_status: String,
    pub active_profile: String,
    pub active_model_name: String,
    pub available_profiles: Vec<AssistantProfileInfo>,
    pub mmproj_available: bool,
    pub whisper_installed: bool,
    pub studio_version: String,
    pub gpu_summary: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct AssistantSendRequest {
    pub workspace_path: String,
    pub chat_id: String,
    pub user_text: String,
    #[serde(default)]
    pub images: Vec<String>,
    #[serde(default)]
    pub attachment_names: Vec<String>,
    #[serde(default)]
    pub include_logs: bool,
    #[serde(default)]
    pub ui_language: Option<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct AssistantTranscribeResponse {
    pub text: String,
    #[serde(default)]
    pub language: Option<String>,
    pub whisper_installed: bool,
}

#[derive(Debug, Clone, Serialize)]
pub struct AssistantTokenPayload {
    pub chat_id: String,
    pub message_id: String,
    pub delta: String,
}

#[derive(Debug, Clone, Serialize)]
pub struct AssistantDonePayload {
    pub chat_id: String,
    pub message_id: String,
    pub content: String,
    pub actions: Vec<AssistantActionCard>,
    pub elapsed_ms: u64,
    pub tokens: u32,
    pub aborted: bool,
}

#[derive(Debug, Clone, Serialize)]
pub struct AssistantErrorPayload {
    pub chat_id: String,
    pub message_id: String,
    pub error: String,
}

// ---------------------------------------------------------------------------
// Action Card parsing & strict whitelist validation
// ---------------------------------------------------------------------------

fn validate_action_value(val: &serde_json::Value) -> Option<AssistantActionCard> {
    let obj = val.as_object()?;
    let action_id = obj.get("action_id")?.as_str()?.trim();
    if !ALLOWED_ACTION_IDS.contains(&action_id) {
        return None;
    }
    let label = obj
        .get("label")
        .and_then(|v| v.as_str())
        .map(|s| s.trim().to_string())
        .filter(|s| !s.is_empty())
        .unwrap_or_else(|| action_id.to_string());
    let params = obj
        .get("params")
        .cloned()
        .unwrap_or_else(|| serde_json::json!({}));

    match action_id {
        "send_prompt_to_photo" => {
            let prompt = params.get("prompt").and_then(|v| v.as_str())?.trim();
            if prompt.is_empty() {
                return None;
            }
            let mode = params
                .get("mode")
                .and_then(|v| v.as_str())
                .map(|m| m.trim().to_ascii_lowercase())
                .filter(|m| ALLOWED_PHOTO_MODES.contains(&m.as_str()))
                .unwrap_or_else(|| "txt2img".to_string());
            Some(AssistantActionCard {
                action_id: action_id.to_string(),
                label,
                params: serde_json::json!({ "prompt": prompt, "mode": mode }),
            })
        }
        "send_prompt_to_video" => {
            let prompt = params.get("prompt").and_then(|v| v.as_str())?.trim();
            if prompt.is_empty() {
                return None;
            }
            let mode = params
                .get("mode")
                .and_then(|v| v.as_str())
                .map(|m| m.trim().to_ascii_lowercase())
                .filter(|m| ALLOWED_VIDEO_MODES.contains(&m.as_str()))
                .unwrap_or_else(|| "txt2vid".to_string());
            Some(AssistantActionCard {
                action_id: action_id.to_string(),
                label,
                params: serde_json::json!({ "prompt": prompt, "mode": mode }),
            })
        }
        "open_preset" => {
            let preset_id = params.get("preset_id").and_then(|v| v.as_str())?.trim();
            if preset_id.is_empty() {
                return None;
            }
            // Validate against known presets in edit_smart_presets.json
            let known_ids: HashSet<String> = load_edit_smart_presets()
                .into_iter()
                .map(|p| p.id)
                .collect();
            if !known_ids.is_empty() && !known_ids.contains(preset_id) {
                return None;
            }
            Some(AssistantActionCard {
                action_id: action_id.to_string(),
                label,
                params: serde_json::json!({ "preset_id": preset_id }),
            })
        }
        "open_tab" => {
            let tab = params.get("tab").and_then(|v| v.as_str())?.trim().to_ascii_lowercase();
            if !ALLOWED_TABS.contains(&tab.as_str()) {
                return None;
            }
            Some(AssistantActionCard {
                action_id: action_id.to_string(),
                label,
                params: serde_json::json!({ "tab": tab }),
            })
        }
        "open_component_manager" | "open_watermark_settings" => Some(AssistantActionCard {
            action_id: action_id.to_string(),
            label,
            params: serde_json::json!({}),
        }),
        _ => None,
    }
}

/// Extracts ```` ```xaxix-action ... ``` ```` blocks from assistant Markdown,
/// validates each item against `ALLOWED_ACTION_IDS`, strips the raw JSON blocks
/// from display text, and returns `(cleaned_markdown, valid_action_cards)`.
pub fn parse_and_validate_action_cards(raw_text: &str) -> (String, Vec<AssistantActionCard>) {
    let mut actions = Vec::new();
    let mut cleaned = String::with_capacity(raw_text.len());
    let mut rest = raw_text;

    const OPEN_TAG: &str = "```xaxix-action";
    while let Some(start) = rest.find(OPEN_TAG) {
        cleaned.push_str(&rest[..start]);
        let after_open = &rest[start + OPEN_TAG.len()..];
        let Some(end_rel) = after_open.find("```") else {
            // Unclosed block during streaming: keep hidden/raw tail safe
            rest = "";
            break;
        };
        let block = after_open[..end_rel].trim();
        if let Ok(val) = serde_json::from_str::<serde_json::Value>(block) {
            if let Some(arr) = val.as_array() {
                for item in arr {
                    if let Some(card) = validate_action_value(item) {
                        actions.push(card);
                    }
                }
            } else if let Some(card) = validate_action_value(&val) {
                actions.push(card);
            }
        }
        rest = &after_open[end_rel + 3..];
    }
    cleaned.push_str(rest);

    (cleaned.trim().to_string(), actions)
}

// ---------------------------------------------------------------------------
// Read-only studio context snapshot & status
// ---------------------------------------------------------------------------

pub fn get_assistant_status(workspace_path: &str, llama: &LlamaManager) -> AssistantStatus {
    let specs = hardware::detect_hardware();
    let gpu_summary = format!("{} ({:.0} GB VRAM)", specs.gpu.name, specs.gpu.vram_gb);
    let cfg = load_workspace_config(workspace_path).ok();
    let profile_pref = cfg
        .as_ref()
        .and_then(|c| c.llm_profile.as_deref())
        .unwrap_or("auto")
        .to_string();

    let ws_path = Path::new(workspace_path);
    let llm_dir = ws_path.join("models").join("llm");
    let has_9b = llm_dir.join(hardware::LLM_QWEN35_9B_Q4_MODEL).is_file()
        || llm_dir.join(hardware::LLM_QWEN35_9B_Q6_MODEL).is_file();
    let has_35b = llm_dir.join(hardware::LLM_QWEN35_35B_Q4_MODEL).is_file()
        || llm_dir.join(hardware::LLM_QWEN35_35B_IQ4_MODEL).is_file();

    let (preset_default, _) = hardware::select_llm_for_hardware(&specs.gpu, specs.total_ram_gb);
    let (model_path, expected_mmproj) = resolve_llm_model_and_mmproj(
        &llm_dir,
        cfg.as_ref().and_then(|c| c.llm_profile.as_deref()),
        preset_default,
    );
    let active_model_name = model_path
        .file_name()
        .and_then(|n| n.to_str())
        .unwrap_or("unknown")
        .to_string();
    let (mmproj_opt, _) = resolve_mmproj_path_for(ws_path, Some(expected_mmproj));

    let available_profiles = vec![
        AssistantProfileInfo {
            id: "auto".to_string(),
            label: "Auto".to_string(),
            installed: has_9b || has_35b || model_path.is_file(),
        },
        AssistantProfileInfo {
            id: "light_9b".to_string(),
            label: "Qwen3.5-9B".to_string(),
            installed: has_9b,
        },
        AssistantProfileInfo {
            id: "max_35b".to_string(),
            label: "Qwen3.5-35B-A3B".to_string(),
            installed: has_35b,
        },
    ];

    AssistantStatus {
        llm_status: llama.get_status(),
        active_profile: profile_pref,
        active_model_name,
        available_profiles,
        mmproj_available: mmproj_opt.is_some(),
        whisper_installed: whisper::is_whisper_installed(workspace_path),
        studio_version: env!("CARGO_PKG_VERSION").to_string(),
        gpu_summary,
    }
}

pub fn build_studio_context_snapshot(workspace_path: &str, ui_lang: &str) -> String {
    let is_en = crate::i18n::is_en(ui_lang);
    let specs = hardware::detect_hardware();
    let cfg = load_workspace_config(workspace_path).ok();
    let preset_id = cfg
        .as_ref()
        .map(|c| c.hardware_preset_id.as_str())
        .unwrap_or("unknown");

    let ws_path = Path::new(workspace_path);
    let llm_dir = ws_path.join("models").join("llm");
    let (preset_default, _) = hardware::select_llm_for_hardware(&specs.gpu, specs.total_ram_gb);
    let (model_path, expected_mmproj) = resolve_llm_model_and_mmproj(
        &llm_dir,
        cfg.as_ref().and_then(|c| c.llm_profile.as_deref()),
        preset_default,
    );
    let (mmproj_opt, _) = resolve_mmproj_path_for(ws_path, Some(expected_mmproj));
    let whisper_ok = whisper::is_whisper_installed(workspace_path);

    let lora_names: Vec<String> = get_loras_registry_with_status(workspace_path)
        .map(|reg| {
            reg.loras
                .into_iter()
                .filter(|item| item.is_installed)
                .take(15)
                .map(|item| item.name)
                .collect()
        })
        .unwrap_or_default();

    let preset_ids: Vec<String> = load_edit_smart_presets()
        .into_iter()
        .map(|p| p.id)
        .collect();

    let models_dir = ws_path.join("models").join("diffusion_models");
    let installed_engines: Vec<String> = [
        ("Qwen-Image-2.1", ws_path.join("models").join("diffusion_models").join("qwen_image_2.1")),
        ("FLUX.2 Klein 9B", models_dir.clone()),
        ("MOSS Image", models_dir.clone()),
        ("Ideogram 4.6", models_dir.clone()),
    ]
    .into_iter()
    .filter_map(|(label, path)| {
        if path.exists() {
            Some(label.to_string())
        } else {
            None
        }
    })
    .collect();

    if is_en {
        format!(
            "Studio version: v{ver}\nGPU: {gpu} ({vram:.0} GB VRAM), Hardware preset: {preset}\nActive LLM: {llm} (mmproj vision: {mmproj})\nWhisper voice input: {whisper}\nInstalled LoRAs (sample): {loras}\nAvailable Smart Preset IDs: {presets}\nDiffusion folder present: {engines}",
            ver = env!("CARGO_PKG_VERSION"),
            gpu = specs.gpu.name,
            vram = specs.gpu.vram_gb,
            preset = preset_id,
            llm = model_path.file_name().and_then(|n| n.to_str()).unwrap_or("unknown"),
            mmproj = if mmproj_opt.is_some() { "yes" } else { "no" },
            whisper = if whisper_ok { "installed" } else { "not installed" },
            loras = if lora_names.is_empty() { "none detected".to_string() } else { lora_names.join(", ") },
            presets = preset_ids.join(", "),
            engines = if installed_engines.is_empty() { "unknown".to_string() } else { installed_engines.join(", ") },
        )
    } else {
        format!(
            "Версия студии: v{ver}\nGPU: {gpu} ({vram:.0} ГБ VRAM), Пресет железа: {preset}\nАктивная LLM: {llm} (зрение mmproj: {mmproj})\nWhisper (голос): {whisper}\nУстановленные LoRA (выборка): {loras}\nДоступные ID Умных пресетов: {presets}\nОбнаруженные модели: {engines}",
            ver = env!("CARGO_PKG_VERSION"),
            gpu = specs.gpu.name,
            vram = specs.gpu.vram_gb,
            preset = preset_id,
            llm = model_path.file_name().and_then(|n| n.to_str()).unwrap_or("unknown"),
            mmproj = if mmproj_opt.is_some() { "да" } else { "нет" },
            whisper = if whisper_ok { "установлен" } else { "не установлен" },
            loras = if lora_names.is_empty() { "не найдено".to_string() } else { lora_names.join(", ") },
            presets = preset_ids.join(", "),
            engines = if installed_engines.is_empty() { "не определено".to_string() } else { installed_engines.join(", ") },
        )
    }
}

pub fn build_recent_logs_block(limit: usize) -> String {
    let entries = AppLogger::get_recent_logs(limit.min(MAX_LOG_LINES));
    if entries.is_empty() {
        return String::new();
    }
    entries
        .into_iter()
        .map(|e| format!("[{}] [{}] [{}] {}", e.timestamp, e.level, e.source, e.message))
        .collect::<Vec<_>>()
        .join("\n")
}

// ---------------------------------------------------------------------------
// Pure-Rust VLM image resizing (max 1024 px JPEG data URL)
// ---------------------------------------------------------------------------

pub fn prepare_assistant_vlm_image(input: &str) -> Result<String, String> {
    let trimmed = input.trim();
    if trimmed.is_empty() {
        return Err("Empty image input".to_string());
    }

    let img = if trimmed.starts_with("data:") {
        let Some(idx) = trimmed.find(";base64,") else {
            return Err("Invalid data URI image".to_string());
        };
        let b64 = &trimmed[idx + ";base64,".len()..];
        let bytes = base64::engine::general_purpose::STANDARD
            .decode(b64)
            .map_err(|e| format!("Base64 decode failed: {e}"))?;
        image::load_from_memory(&bytes).map_err(|e| format!("Image decode failed: {e}"))?
    } else {
        image::open(Path::new(trimmed)).map_err(|e| format!("Image read failed: {e}"))?
    };

    let resized = if img.width() > MAX_VLM_DIM || img.height() > MAX_VLM_DIM {
        img.resize(MAX_VLM_DIM, MAX_VLM_DIM, image::imageops::FilterType::Triangle)
    } else {
        img
    };

    let rgb = resized.to_rgb8();
    let mut out_bytes: Vec<u8> = Vec::new();
    let mut encoder = image::codecs::jpeg::JpegEncoder::new_with_quality(&mut out_bytes, 85);
    encoder
        .encode(
            rgb.as_raw(),
            rgb.width(),
            rgb.height(),
            image::ExtendedColorType::Rgb8,
        )
        .map_err(|e| format!("JPEG encode failed: {e}"))?;

    let b64_out = base64::engine::general_purpose::STANDARD.encode(out_bytes);
    Ok(format!("data:image/jpeg;base64,{b64_out}"))
}

// ---------------------------------------------------------------------------
// Chat history persistence (<workspace>/config/assistant_chats/<id>.json)
// ---------------------------------------------------------------------------

fn sanitize_chat_id(id: &str) -> String {
    let cleaned: String = id
        .chars()
        .filter(|c| c.is_ascii_alphanumeric() || *c == '-' || *c == '_')
        .take(64)
        .collect();
    if cleaned.is_empty() {
        format!("chat_{}", uuid::Uuid::new_v4().simple())
    } else {
        cleaned
    }
}

fn chats_dir(workspace_path: &str) -> PathBuf {
    Path::new(workspace_path).join("config").join("assistant_chats")
}

fn chat_file_path(workspace_path: &str, chat_id: &str) -> PathBuf {
    chats_dir(workspace_path).join(format!("{}.json", sanitize_chat_id(chat_id)))
}

fn auto_title_from_text(text: &str, fallback: &str) -> String {
    let single_line = text.split_whitespace().collect::<Vec<_>>().join(" ");
    if single_line.is_empty() {
        return fallback.to_string();
    }
    let count = single_line.chars().count();
    if count <= 48 {
        single_line
    } else {
        let mut s: String = single_line.chars().take(45).collect();
        s.push_str("...");
        s
    }
}

pub fn new_chat(workspace_path: &str, title: Option<&str>) -> Result<AssistantChat, String> {
    let dir = chats_dir(workspace_path);
    std::fs::create_dir_all(&dir).map_err(|e| format!("Failed to create chats dir: {e}"))?;
    let now = chrono_now_string();
    let chat = AssistantChat {
        id: format!("chat_{}", uuid::Uuid::new_v4().simple()),
        title: title.unwrap_or("Новый чат").to_string(),
        created_at: now.clone(),
        updated_at: now,
        messages: Vec::new(),
    };
    save_chat(workspace_path, &chat)?;
    Ok(chat)
}

pub fn save_chat(workspace_path: &str, chat: &AssistantChat) -> Result<(), String> {
    let dir = chats_dir(workspace_path);
    std::fs::create_dir_all(&dir).map_err(|e| format!("Failed to create chats dir: {e}"))?;
    let mut sanitized = chat.clone();
    sanitized.id = sanitize_chat_id(&chat.id);
    // Strip heavy base64 previews so history JSON files stay lightweight on disk.
    for msg in &mut sanitized.messages {
        for att in &mut msg.attachments {
            if let Some(ref url) = att.preview_data_url {
                if url.len() > MAX_SAVED_PREVIEW_DATA_URL_LEN {
                    att.preview_data_url = None;
                }
            }
        }
    }
    let path = chat_file_path(workspace_path, &sanitized.id);
    let json = serde_json::to_string_pretty(&sanitized)
        .map_err(|e| format!("Failed to serialize chat: {e}"))?;
    std::fs::write(&path, json).map_err(|e| format!("Failed to save chat: {e}"))
}

pub fn load_chat(workspace_path: &str, chat_id: &str) -> Result<AssistantChat, String> {
    let path = chat_file_path(workspace_path, chat_id);
    let raw = std::fs::read_to_string(&path)
        .map_err(|e| format!("Chat not found ({}): {e}", sanitize_chat_id(chat_id)))?;
    serde_json::from_str::<AssistantChat>(&raw).map_err(|e| format!("Failed to parse chat: {e}"))
}

pub fn delete_chat(workspace_path: &str, chat_id: &str) -> Result<(), String> {
    let path = chat_file_path(workspace_path, chat_id);
    if path.is_file() {
        std::fs::remove_file(&path).map_err(|e| format!("Failed to delete chat: {e}"))?;
    }
    Ok(())
}

pub fn list_chats(workspace_path: &str) -> Result<Vec<AssistantChatSummary>, String> {
    let dir = chats_dir(workspace_path);
    if !dir.is_dir() {
        return Ok(Vec::new());
    }
    let mut items = Vec::new();
    let entries = std::fs::read_dir(&dir).map_err(|e| format!("Failed to read chats dir: {e}"))?;
    for entry in entries.flatten() {
        let p = entry.path();
        if p.extension().and_then(|e| e.to_str()) != Some("json") {
            continue;
        }
        if let Ok(raw) = std::fs::read_to_string(&p) {
            if let Ok(chat) = serde_json::from_str::<AssistantChat>(&raw) {
                items.push(AssistantChatSummary {
                    id: chat.id,
                    title: chat.title,
                    updated_at: chat.updated_at,
                    message_count: chat.messages.len(),
                });
            }
        }
    }
    items.sort_by(|a, b| b.updated_at.cmp(&a.updated_at));
    Ok(items)
}

// ---------------------------------------------------------------------------
// Streaming chat execution
// ---------------------------------------------------------------------------

pub async fn send_message_streaming(
    req: AssistantSendRequest,
    assistant: Arc<AssistantManager>,
    llama: Arc<LlamaManager>,
    processes: Arc<ProcessRegistry>,
    app: AppHandle,
) -> Result<AssistantMessage, String> {
    assistant.clear_abort();
    assistant.touch_activity();
    assistant.ensure_idle_watcher(Arc::clone(&llama), Arc::clone(&processes), app.clone());

    let ui_lang = crate::i18n::resolve_ui_language(
        req.ui_language.as_deref(),
        Some(&req.workspace_path),
    );
    let is_en = crate::i18n::is_en(ui_lang);

    let mut chat = load_chat(&req.workspace_path, &req.chat_id).unwrap_or_else(|_| {
        let now = chrono_now_string();
        AssistantChat {
            id: sanitize_chat_id(&req.chat_id),
            title: auto_title_from_text(
                &req.user_text,
                if is_en { "New chat" } else { "Новый чат" },
            ),
            created_at: now.clone(),
            updated_at: now,
            messages: Vec::new(),
        }
    });

    if chat.messages.is_empty() {
        chat.title = auto_title_from_text(
            &req.user_text,
            if is_en { "New chat" } else { "Новый чат" },
        );
    }

    let auto_logs = should_auto_include_logs(&req.user_text);
    let attach_logs = req.include_logs || auto_logs;

    let mut attachments = Vec::new();
    for (idx, raw_img) in req.images.iter().take(MAX_ASSISTANT_IMAGES).enumerate() {
        let name = req
            .attachment_names
            .get(idx)
            .cloned()
            .unwrap_or_else(|| format!("image_{}.png", idx + 1));
        if raw_img.starts_with("data:") {
            attachments.push(AssistantAttachment {
                path: None,
                preview_data_url: None,
                name,
            });
        } else {
            attachments.push(AssistantAttachment {
                path: Some(raw_img.clone()),
                preview_data_url: None,
                name,
            });
        }
    }

    let now_str = chrono_now_string();
    let user_msg = AssistantMessage {
        id: format!("msg_{}", uuid::Uuid::new_v4().simple()),
        role: "user".to_string(),
        content: req.user_text.clone(),
        timestamp: now_str.clone(),
        attachments,
        actions: Vec::new(),
        included_logs: attach_logs,
    };
    chat.messages.push(user_msg);
    chat.updated_at = now_str;
    let _ = save_chat(&req.workspace_path, &chat);

    let assistant_msg_id = format!("msg_{}", uuid::Uuid::new_v4().simple());

    // Start llama.cpp if not running
    if let Err(err) = llama
        .ensure_started(&req.workspace_path, &processes, app.clone())
        .await
    {
        let _ = app.emit(
            "assistant:error",
            AssistantErrorPayload {
                chat_id: chat.id.clone(),
                message_id: assistant_msg_id,
                error: err.clone(),
            },
        );
        return Err(err);
    }
    llama.set_busy(true, &app);

    let port = load_workspace_config(&req.workspace_path)
        .map(|c| c.llama_port)
        .unwrap_or(8189);
    let url = format!("http://127.0.0.1:{port}/v1/chat/completions");

    let kb = load_knowledge_base()?;
    let routed_kb = select_relevant_kb_sections(&kb, &req.user_text, ui_lang, MAX_KB_CONTEXT_CHARS);
    let snapshot = build_studio_context_snapshot(&req.workspace_path, ui_lang);
    let logs_block = if attach_logs {
        let l = build_recent_logs_block(MAX_LOG_LINES);
        if l.is_empty() {
            String::new()
        } else if is_en {
            format!("\n## Recent Studio Logs (last {MAX_LOG_LINES} lines, read-only)\n```\n{l}\n```\n")
        } else {
            format!("\n## Последние логи студии (буфер в памяти, только чтение)\n```\n{l}\n```\n")
        }
    } else {
        String::new()
    };

    let system_prompt = if is_en {
        format!(
            "You are the built-in XAXiX Studio Assistant running locally inside the app.\n\
            You have READ-ONLY context about the studio. You CANNOT run shell commands, read arbitrary files, or modify settings directly.\n\
            Be concise, practical, friendly, and answer in English.\n\
            When suggesting a prompt or directing the user to a tab/preset/setting, you may append a valid `xaxix-action` block.\n\n\
            ## Live Studio Snapshot\n{snapshot}\n\n\
            ## Relevant Knowledge Base\n{routed_kb}{logs_block}"
        )
    } else {
        format!(
            "Ты — встроенный локальный Ассистент XAXiX Studio.\n\
            У тебя есть доступ ТОЛЬКО НА ЧТЕНИЕ к контексту студии. Ты НЕ можешь запускать команды терминала, читать произвольные файлы на диске или менять настройки сам.\n\
            Отвечай кратко, по делу, дружелюбно и на русском языке (промпты для генерации фото/видео пиши на английском в блоке кода, если пользователь просит готовый промпт).\n\
            Когда полезно, добавляй в конец ответа безопасную кнопку-действие в блоке `xaxix-action`.\n\n\
            ## Текущее состояние студии\n{snapshot}\n\n\
            ## Релевантная база знаний\n{routed_kb}{logs_block}"
        )
    };

    let mut api_messages: Vec<serde_json::Value> = Vec::new();
    api_messages.push(serde_json::json!({
        "role": "system",
        "content": system_prompt
    }));

    // Include recent conversation history (excluding the just-pushed user message which we format below with images)
    let hist_len = chat.messages.len().saturating_sub(1);
    let hist_start = hist_len.saturating_sub(MAX_CHAT_HISTORY_MESSAGES);
    for msg in &chat.messages[hist_start..hist_len] {
        api_messages.push(serde_json::json!({
            "role": msg.role,
            "content": msg.content
        }));
    }

    // Current user message (with optional VLM images)
    let mut prepared_urls = Vec::new();
    if !req.images.is_empty() {
        let ws_path = Path::new(&req.workspace_path);
        let llm_dir = ws_path.join("models").join("llm");
        let specs = hardware::detect_hardware();
        let (preset_default, _) = hardware::select_llm_for_hardware(&specs.gpu, specs.total_ram_gb);
        let (_, expected_mmproj) = resolve_llm_model_and_mmproj(
            &llm_dir,
            load_workspace_config(&req.workspace_path)
                .ok()
                .and_then(|c| c.llm_profile)
                .as_deref(),
            preset_default,
        );
        let (mmproj_opt, _) = resolve_mmproj_path_for(ws_path, Some(expected_mmproj));
        if mmproj_opt.is_some() {
            for raw in req.images.iter().take(MAX_ASSISTANT_IMAGES) {
                if let Ok(url) = prepare_assistant_vlm_image(raw) {
                    prepared_urls.push(url);
                }
            }
        } else {
            AppLogger::warn(
                "assistant",
                "К сообщению прикреплено изображение, но визуальный проектор mmproj не найден — запрос отправлен без картинки.",
            );
        }
    }

    if prepared_urls.is_empty() {
        api_messages.push(serde_json::json!({
            "role": "user",
            "content": req.user_text
        }));
    } else {
        let mut parts = Vec::new();
        parts.push(serde_json::json!({
            "type": "text",
            "text": req.user_text
        }));
        for url in prepared_urls {
            parts.push(serde_json::json!({
                "type": "image_url",
                "image_url": { "url": url }
            }));
        }
        api_messages.push(serde_json::json!({
            "role": "user",
            "content": parts
        }));
    }

    let payload = serde_json::json!({
        "messages": api_messages,
        "stream": true,
        "temperature": 0.45,
        "max_tokens": 1400,
    });

    let client = reqwest::Client::builder()
        .timeout(std::time::Duration::from_secs(180))
        .build()
        .unwrap_or_default();

    let start = Instant::now();
    let mut resp = match client.post(&url).json(&payload).send().await {
        Ok(r) => r,
        Err(e) => {
            llama.set_busy(false, &app);
            let msg = format!("LLM connection error: {e}");
            let _ = app.emit(
                "assistant:error",
                AssistantErrorPayload {
                    chat_id: chat.id.clone(),
                    message_id: assistant_msg_id,
                    error: msg.clone(),
                },
            );
            return Err(msg);
        }
    };

    if !resp.status().is_success() {
        let status = resp.status();
        let body = resp.text().await.unwrap_or_default();
        llama.set_busy(false, &app);
        let msg = format!("HTTP {status}: {body}");
        let _ = app.emit(
            "assistant:error",
            AssistantErrorPayload {
                chat_id: chat.id.clone(),
                message_id: assistant_msg_id,
                error: msg.clone(),
            },
        );
        return Err(msg);
    }

    let mut line_buf = String::new();
    let mut full_content = String::new();
    let mut approx_tokens: u32 = 0;
    let mut aborted = false;

    while let Some(chunk_res) = resp.chunk().await.transpose() {
        if assistant.is_aborted() {
            aborted = true;
            break;
        }
        let chunk = match chunk_res {
            Ok(c) => c,
            Err(e) => {
                llama.set_busy(false, &app);
                let msg = format!("Stream read error: {e}");
                let _ = app.emit(
                    "assistant:error",
                    AssistantErrorPayload {
                        chat_id: chat.id.clone(),
                        message_id: assistant_msg_id,
                        error: msg.clone(),
                    },
                );
                return Err(msg);
            }
        };
        line_buf.push_str(&String::from_utf8_lossy(&chunk));
        while let Some(nl_idx) = line_buf.find('\n') {
            let raw_line = line_buf[..nl_idx].to_string();
            line_buf.drain(..=nl_idx);
            if let Some(delta) = parse_sse_line(&raw_line) {
                if let Some(ut) = delta.usage_tokens {
                    approx_tokens = approx_tokens.max(ut);
                }
                if !delta.content.is_empty() {
                    full_content.push_str(&delta.content);
                    approx_tokens = approx_tokens.saturating_add(1);
                    let _ = app.emit(
                        "assistant:token",
                        AssistantTokenPayload {
                            chat_id: chat.id.clone(),
                            message_id: assistant_msg_id.clone(),
                            delta: delta.content,
                        },
                    );
                }
                if delta.done {
                    break;
                }
            }
        }
    }

    llama.set_busy(false, &app);
    assistant.touch_activity();

    let (cleaned_content, actions) = parse_and_validate_action_cards(&full_content);
    let done_msg = AssistantMessage {
        id: assistant_msg_id.clone(),
        role: "assistant".to_string(),
        content: cleaned_content.clone(),
        timestamp: chrono_now_string(),
        attachments: Vec::new(),
        actions: actions.clone(),
        included_logs: false,
    };

    if !cleaned_content.is_empty() || !actions.is_empty() {
        chat.messages.push(done_msg.clone());
        chat.updated_at = done_msg.timestamp.clone();
        let _ = save_chat(&req.workspace_path, &chat);
    }

    let _ = app.emit(
        "assistant:done",
        AssistantDonePayload {
            chat_id: chat.id.clone(),
            message_id: assistant_msg_id,
            content: cleaned_content,
            actions,
            elapsed_ms: start.elapsed().as_millis() as u64,
            tokens: approx_tokens,
            aborted,
        },
    );

    Ok(done_msg)
}

/// Transcribes a recorded 16 kHz mono WAV (base64) using local Whisper large-v3-turbo.
pub async fn transcribe_wav_base64(
    workspace_path: String,
    wav_base64: String,
    language: Option<String>,
) -> Result<AssistantTranscribeResponse, String> {
    if !whisper::is_whisper_installed(&workspace_path) {
        return Ok(AssistantTranscribeResponse {
            text: String::new(),
            language: None,
            whisper_installed: false,
        });
    }

    let wav_bytes = base64::engine::general_purpose::STANDARD
        .decode(wav_base64.trim())
        .map_err(|e| format!("Invalid WAV base64: {e}"))?;

    if wav_bytes.len() < 44 {
        return Err("Recorded audio is too short".to_string());
    }

    let tmp_dir = Path::new(&workspace_path).join("temp").join("whisper");
    std::fs::create_dir_all(&tmp_dir)
        .map_err(|e| format!("Failed to create whisper temp dir: {e}"))?;
    let wav_path = tmp_dir.join(format!("assistant_voice_{}.wav", uuid::Uuid::new_v4().simple()));
    std::fs::write(&wav_path, &wav_bytes)
        .map_err(|e| format!("Failed to write temp WAV: {e}"))?;

    let ws_clone = workspace_path.clone();
    let wav_clone = wav_path.clone();
    let res = tokio::task::spawn_blocking(move || {
        whisper::transcribe_wav_file(&ws_clone, &wav_clone, language.as_deref())
    })
    .await
    .map_err(|e| format!("Whisper task panicked: {e}"))?;

    let _ = std::fs::remove_file(&wav_path);

    let transcript = res?;
    let text = transcript.full_text.trim().to_string();
    Ok(AssistantTranscribeResponse {
        text,
        language: transcript.language,
        whisper_installed: true,
    })
}

// Keep Cursor unused warning away when image crate features change
#[allow(dead_code)]
fn _dummy_cursor(_: Cursor<Vec<u8>>) {}

// ---------------------------------------------------------------------------
// Unit tests
// ---------------------------------------------------------------------------

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_assistant_knowledge_sync_with_presets_and_actions() {
        let kb = load_knowledge_base().expect("assistant_knowledge.json must parse");
        let required = ["tabs", "features", "presets", "troubleshooting", "action_cards"];
        for sec in required {
            let entry = kb
                .sections
                .get(sec)
                .unwrap_or_else(|| panic!("Missing section '{sec}'"));
            assert!(!entry.keywords.is_empty(), "Section '{sec}' keywords empty");
            assert!(
                entry.content_ru.chars().count() <= kb.max_section_chars,
                "Section '{sec}.content_ru' exceeds max_section_chars"
            );
            assert!(
                entry.content_en.chars().count() <= kb.max_section_chars,
                "Section '{sec}.content_en' exceeds max_section_chars"
            );
        }

        // Verify every preset ID from edit_smart_presets.json is documented in KB
        let presets_val: serde_json::Value =
            serde_json::from_str(EMBEDDED_PRESETS_JSON).expect("edit_smart_presets.json valid");
        let preset_sec = kb.sections.get("presets").unwrap();
        let kb_preset_ids: HashSet<String> = preset_sec
            .preset_ids
            .clone()
            .unwrap_or_default()
            .into_iter()
            .collect();

        for p in presets_val["presets"].as_array().expect("presets array") {
            let id = p["id"].as_str().expect("preset id string");
            assert!(
                kb_preset_ids.contains(id),
                "Preset '{id}' missing from assistant_knowledge.json sections.presets.preset_ids"
            );
            assert!(
                preset_sec.content_ru.contains(id),
                "Preset '{id}' missing from sections.presets.content_ru"
            );
            assert!(
                preset_sec.content_en.contains(id),
                "Preset '{id}' missing from sections.presets.content_en"
            );
        }

        // Verify ALLOWED_ACTION_IDS matches KB
        let action_sec = kb.sections.get("action_cards").unwrap();
        let kb_actions: HashSet<String> = action_sec
            .action_ids
            .clone()
            .unwrap_or_default()
            .into_iter()
            .collect();
        for &id in ALLOWED_ACTION_IDS {
            assert!(
                kb_actions.contains(id),
                "Action '{id}' missing from sections.action_cards.action_ids"
            );
        }
        assert_eq!(
            kb_actions.len(),
            ALLOWED_ACTION_IDS.len(),
            "KB action_ids count mismatch with ALLOWED_ACTION_IDS"
        );
    }

    #[test]
    fn test_parse_and_validate_action_cards() {
        let raw = r#"Вот отличный промпт для портрета:

```xaxix-action
[
  {"action_id": "send_prompt_to_photo", "label": "В Фото", "params": {"prompt": "cinematic portrait, 85mm", "mode": "txt2img"}},
  {"action_id": "run_shell_command", "label": "Evil", "params": {"cmd": "rm -rf /"}},
  {"action_id": "open_tab", "label": "Галерея", "params": {"tab": "gallery"}},
  {"action_id": "open_tab", "label": "Bad Tab", "params": {"tab": "nonexistent"}},
  {"action_id": "open_preset", "label": "Удалить фон", "params": {"preset_id": "remove_bg"}},
  {"action_id": "open_preset", "label": "Missing", "params": {"preset_id": "fake_preset_999"}},
  {"action_id": "open_watermark_settings", "label": "Подпись", "params": {}}
]
```

Попробуйте с 8 шагами!"#;

        let (cleaned, cards) = parse_and_validate_action_cards(raw);
        assert!(!cleaned.contains("run_shell_command"));
        assert!(!cleaned.contains("xaxix-action"));
        assert!(cleaned.contains("Вот отличный промпт"));
        assert!(cleaned.contains("Попробуйте с 8 шагами!"));

        let ids: Vec<&str> = cards.iter().map(|c| c.action_id.as_str()).collect();
        assert_eq!(
            ids,
            vec![
                "send_prompt_to_photo",
                "open_tab",
                "open_preset",
                "open_watermark_settings"
            ]
        );
    }

    #[test]
    fn test_selective_kb_routing_and_context_limit() {
        let kb = load_knowledge_base().unwrap();

        let preset_ctx =
            select_relevant_kb_sections(&kb, "какой умный пресет для смены образа?", "ru", 5500);
        assert!(preset_ctx.contains("[KB:presets]"));
        assert!(preset_ctx.contains("[KB:action_cards]"));
        assert!(preset_ctx.chars().count() <= 5500);

        let err_ctx =
            select_relevant_kb_sections(&kb, "Why did ComfyUI crash with OOM error?", "en", 5500);
        assert!(err_ctx.contains("[KB:troubleshooting]"));
        assert!(should_auto_include_logs("Why did ComfyUI crash with OOM error?"));
        assert!(!should_auto_include_logs("Придумай красивый промпт с закатом"));

        let capped = select_relevant_kb_sections(&kb, "preset outfit error qwen", "en", 1000);
        assert!(capped.chars().count() <= 1000);
    }

    #[test]
    fn test_assistant_chat_history_crud() {
        let tmp_ws = std::env::temp_dir().join(format!(
            "xaxix_assistant_test_{}",
            uuid::Uuid::new_v4().simple()
        ));
        let ws = tmp_ws.to_string_lossy().to_string();

        let mut chat = new_chat(&ws, Some("Test chat")).expect("new_chat");
        let huge_preview = format!("data:image/png;base64,{}", "A".repeat(MAX_SAVED_PREVIEW_DATA_URL_LEN + 100));
        chat.messages.push(AssistantMessage {
            id: "m1".to_string(),
            role: "user".to_string(),
            content: "Hello".to_string(),
            timestamp: chrono_now_string(),
            attachments: vec![AssistantAttachment {
                path: Some("G:/test.png".to_string()),
                preview_data_url: Some(huge_preview),
                name: "test.png".to_string(),
            }],
            actions: Vec::new(),
            included_logs: false,
        });
        save_chat(&ws, &chat).expect("save_chat");

        let list = list_chats(&ws).expect("list_chats");
        assert_eq!(list.len(), 1);
        assert_eq!(list[0].message_count, 1);

        let loaded = load_chat(&ws, &chat.id).expect("load_chat");
        assert_eq!(loaded.title, "Test chat");
        assert!(
            loaded.messages[0].attachments[0].preview_data_url.is_none(),
            "Heavy base64 preview must be stripped on disk"
        );
        assert_eq!(
            loaded.messages[0].attachments[0].path.as_deref(),
            Some("G:/test.png")
        );

        delete_chat(&ws, &chat.id).expect("delete_chat");
        let list_after = list_chats(&ws).expect("list_chats after delete");
        assert!(list_after.is_empty());

        let _ = std::fs::remove_dir_all(&tmp_ws);
    }
}
