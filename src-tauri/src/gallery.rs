use std::fs;
use std::path::{Path, PathBuf};
use std::sync::Mutex;
use std::time::SystemTime;

use serde::{Deserialize, Serialize};
use uuid::Uuid;

#[cfg(target_os = "windows")]
use std::os::windows::process::CommandExt;

#[cfg(target_os = "windows")]
const CREATE_NO_WINDOW: u32 = 0x08000000;

/// Global synchronization lock protecting library database read-modify-write operations
static DB_LOCK: Mutex<()> = Mutex::new(());

/// Asset type stored in the gallery library
#[derive(Debug, Clone, Copy, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "snake_case")]
pub enum AssetType {
    Image,
    CharacterSheet,
    ImportedImage,
    Video,
    Audio,
}

impl AssetType {
    pub fn as_str(&self) -> &'static str {
        match self {
            Self::Image => "image",
            Self::CharacterSheet => "character_sheet",
            Self::ImportedImage => "imported_image",
            Self::Video => "video",
            Self::Audio => "audio",
        }
    }
}

/// A single asset record in the library index
#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
pub struct AssetRecord {
    pub id: String,
    pub filename: String,
    pub path: String,
    pub asset_type: AssetType,
    #[serde(default)]
    pub prompt_ru: Option<String>,
    #[serde(default)]
    pub prompt_en: Option<String>,
    #[serde(default)]
    pub loras: Vec<String>,
    #[serde(default)]
    pub seed: Option<i64>,
    pub width: u32,
    pub height: u32,
    #[serde(default)]
    pub is_favorite: bool,
    pub created_at: String,
    #[serde(default)]
    pub duration: Option<f64>,
    #[serde(default)]
    pub thumbnail_path: Option<String>,
    #[serde(default)]
    pub engine: Option<String>,
    #[serde(default)]
    pub has_alpha: bool,
}

/// Filter criteria for querying library assets
#[derive(Debug, Clone, Serialize, Deserialize, Default)]
pub struct AssetFilter {
    /// "all", "image", "character_sheet", "imported_image"
    pub asset_type: Option<String>,
    pub is_favorite: Option<bool>,
    pub search: Option<String>,
}

/// The persistent library database structure stored in `config/library.json`
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct LibraryDatabase {
    pub schema_version: u32,
    pub updated_at: String,
    pub assets: Vec<AssetRecord>,
}

/// Запись подключённой LoRA с точным весом для воспроизведения генерации 1-в-1.
#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
pub struct SidecarLoraEntry {
    pub filename: String,
    pub weight: f64,
}

/// Метаданные отдельного чистого кадра карты персонажа (сохраняется рядом со склеенным листом в `panels/<sheet_stem>/`).
/// Позволяет отправлять оригинальные ракурсы в MiniMax H3 (`<Picture 1..9>`), «Персонажи» и будущий RefMod без повторной нарезки.
#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
pub struct CharacterSheetPanel {
    pub role: String,
    #[serde(default)]
    pub group: String,
    #[serde(default)]
    pub label_ru: String,
    pub path: String,
    #[serde(default)]
    pub relative_path: String,
    #[serde(default)]
    pub width: u32,
    #[serde(default)]
    pub height: u32,
    #[serde(default)]
    pub headless: bool,
    #[serde(default)]
    pub order: usize,
}

/// Полный per-file конфиг генерации, сохраняемый рядом со сгенерированным файлом (`<имя>.json`).
/// Позволяет воспроизвести генерацию 1-в-1 со всеми исходными промптами, настройками и временем генерации.
#[derive(Debug, Clone, Serialize, Deserialize, Default)]
pub struct GenerationSidecarConfig {
    pub schema_version: u32,
    pub app_version: String,
    pub created_at: String,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub generation_time_sec: Option<f64>,
    pub filename: String,
    pub file_path: String,
    pub asset_type: String,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub mode: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub user_prompt: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub prompt_ru: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub prompt_en: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub negative_prompt: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub model: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub image_engine: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub seed: Option<i64>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub steps: Option<u32>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub cfg: Option<f64>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub sampler: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub scheduler: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub nag_strength: Option<String>,
    pub width: u32,
    pub height: u32,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub draft_mode: Option<bool>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub hires_fix: Option<bool>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub hires_upscale_mode: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub transparent_bg: Option<bool>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub duration_sec: Option<f64>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub fps: Option<u32>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub enable_audio: Option<bool>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub video_upscale_mode: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub target_width: Option<u32>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub target_height: Option<u32>,
    #[serde(default)]
    pub loras: Vec<SidecarLoraEntry>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub reference_images: Vec<String>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub reference_image_modes: Vec<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub first_frame: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub last_frame: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub reference_audio: Option<String>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub reference_videos: Vec<String>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub reference_video_audio_flags: Vec<bool>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub reference_audios: Vec<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub ref_image_size: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub codec_opsd_mode: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub mask_image: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub original_image: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub denoise: Option<f64>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub character_sheet_layout: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub character_sheet_clothing_mode: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub character_sheet_style: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub character_sheet_gender: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub character_sheet_expressions_mode: Option<bool>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub character_sheet_outfit_ref: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub character_sheet_outfit_mode: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub character_sheet_soften_body_faces: Option<bool>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub character_sheet_background: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub character_sheet_vram_tier: Option<String>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub character_sheet_panels: Vec<CharacterSheetPanel>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub refined: Option<bool>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub refine_mode: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub refine_faces_count: Option<u32>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub refine_source_filename: Option<String>,
}

/// Возвращает путь к sidecar JSON-конфигу рядом с медиафайлом (`file.png` -> `file.json`).
pub fn sidecar_json_path(media_path: &Path) -> PathBuf {
    media_path.with_extension("json")
}

/// Записывает подробный sidecar JSON-конфиг генерации рядом со сгенерированным файлом.
pub fn write_generation_sidecar(
    media_path: &Path,
    config: &GenerationSidecarConfig,
) -> Result<PathBuf, String> {
    let sidecar_path = sidecar_json_path(media_path);
    if let Some(parent) = sidecar_path.parent() {
        fs::create_dir_all(parent)
            .map_err(|e| format!("Не удалось создать папку для конфига генерации: {e}"))?;
    }
    let json_text = serde_json::to_string_pretty(config)
        .map_err(|e| format!("Ошибка сериализации конфига генерации: {e}"))?;
    let tmp_path = sidecar_path.with_extension("json.tmp");
    fs::write(&tmp_path, json_text)
        .map_err(|e| format!("Не удалось записать временный конфиг генерации: {e}"))?;
    fs::rename(&tmp_path, &sidecar_path)
        .map_err(|e| format!("Не удалось сохранить конфиг генерации: {e}"))?;
    Ok(sidecar_path)
}

const PNG_SIGNATURE: &[u8; 8] = b"\x89PNG\r\n\x1a\n";
const XAXIX_PNG_ITXT_KEYWORD: &[u8] = b"xaxix_metadata";

fn png_crc32(data: &[u8]) -> u32 {
    let mut crc: u32 = 0xFFFF_FFFF;
    for &byte in data {
        crc ^= byte as u32;
        for _ in 0..8 {
            if (crc & 1) != 0 {
                crc = (crc >> 1) ^ 0xEDB8_8320;
            } else {
                crc >>= 1;
            }
        }
    }
    !crc
}

fn build_png_itxt_chunk(keyword: &[u8], utf8_text: &[u8]) -> Vec<u8> {
    // PNG iTXt layout: keyword\0 + compression_flag(0) + compression_method(0) + lang_tag(\0) + translated_kw(\0) + text
    let mut data = Vec::with_capacity(keyword.len() + 5 + utf8_text.len());
    data.extend_from_slice(keyword);
    data.push(0); // NUL after keyword
    data.push(0); // compression flag = 0 (uncompressed)
    data.push(0); // compression method = 0
    data.push(0); // empty language tag NUL
    data.push(0); // empty translated keyword NUL
    data.extend_from_slice(utf8_text);

    let mut crc_buf = Vec::with_capacity(4 + data.len());
    crc_buf.extend_from_slice(b"iTXt");
    crc_buf.extend_from_slice(&data);
    let crc = png_crc32(&crc_buf);

    let mut chunk = Vec::with_capacity(12 + data.len());
    chunk.extend_from_slice(&(data.len() as u32).to_be_bytes());
    chunk.extend_from_slice(b"iTXt");
    chunk.extend_from_slice(&data);
    chunk.extend_from_slice(&crc.to_be_bytes());
    chunk
}

/// Вшивает конфиг генерации `GenerationSidecarConfig` (UTF-8 JSON) прямо внутрь PNG-файла
/// в стандартный чанк `iTXt` с ключом `xaxix_metadata` перед `IEND` без перекодирования пикселей.
pub fn embed_png_xaxix_metadata(
    png_path: &Path,
    config: &GenerationSidecarConfig,
) -> Result<(), String> {
    let raw = fs::read(png_path)
        .map_err(|e| format!("Не удалось прочитать PNG для записи метаданных: {e}"))?;
    if raw.len() < 8 || &raw[..8] != PNG_SIGNATURE {
        return Err("Файл не является корректным PNG (неверная сигнатура).".to_string());
    }

    let json_text = serde_json::to_string(config)
        .map_err(|e| format!("Ошибка сериализации метаданных PNG: {e}"))?;
    let itxt_chunk = build_png_itxt_chunk(XAXIX_PNG_ITXT_KEYWORD, json_text.as_bytes());

    let mut out = Vec::with_capacity(raw.len() + itxt_chunk.len());
    out.extend_from_slice(PNG_SIGNATURE);

    let mut pos = 8usize;
    let mut inserted = false;
    while pos + 12 <= raw.len() {
        let len = u32::from_be_bytes([raw[pos], raw[pos + 1], raw[pos + 2], raw[pos + 3]]) as usize;
        let chunk_end = pos.saturating_add(12).saturating_add(len);
        if chunk_end > raw.len() {
            return Err("Повреждённая структура чанков PNG.".to_string());
        }
        let chunk_type = &raw[pos + 4..pos + 8];
        let chunk_data = &raw[pos + 8..pos + 8 + len];

        // Skip any existing xaxix_metadata iTXt chunk to keep re-embedding idempotent
        let is_existing_xaxix_itxt = chunk_type == b"iTXt"
            && chunk_data.len() > XAXIX_PNG_ITXT_KEYWORD.len()
            && &chunk_data[..XAXIX_PNG_ITXT_KEYWORD.len()] == XAXIX_PNG_ITXT_KEYWORD
            && chunk_data[XAXIX_PNG_ITXT_KEYWORD.len()] == 0;

        if chunk_type == b"IEND" && !inserted {
            out.extend_from_slice(&itxt_chunk);
            inserted = true;
        }
        if !is_existing_xaxix_itxt {
            out.extend_from_slice(&raw[pos..chunk_end]);
        }
        pos = chunk_end;
    }

    if !inserted {
        return Err("В PNG отсутствует завершающий чанк IEND.".to_string());
    }

    let tmp_path = png_path.with_extension("png.meta.tmp");
    fs::write(&tmp_path, &out)
        .map_err(|e| format!("Не удалось записать временный PNG с метаданными: {e}"))?;
    fs::rename(&tmp_path, png_path)
        .map_err(|e| format!("Не удалось сохранить PNG с встроенными метаданными: {e}"))?;
    Ok(())
}

/// Читает встроенный чанк `iTXt` (`xaxix_metadata`) из PNG-файла, если он присутствует.
pub fn read_png_xaxix_metadata(png_path: &Path) -> Option<GenerationSidecarConfig> {
    let raw = fs::read(png_path).ok()?;
    if raw.len() < 8 || &raw[..8] != PNG_SIGNATURE {
        return None;
    }

    let mut pos = 8usize;
    while pos + 12 <= raw.len() {
        let len = u32::from_be_bytes([raw[pos], raw[pos + 1], raw[pos + 2], raw[pos + 3]]) as usize;
        let chunk_end = pos.saturating_add(12).saturating_add(len);
        if chunk_end > raw.len() {
            break;
        }
        let chunk_type = &raw[pos + 4..pos + 8];
        if chunk_type == b"iTXt" {
            let data = &raw[pos + 8..pos + 8 + len];
            if data.len() > XAXIX_PNG_ITXT_KEYWORD.len() + 4
                && &data[..XAXIX_PNG_ITXT_KEYWORD.len()] == XAXIX_PNG_ITXT_KEYWORD
                && data[XAXIX_PNG_ITXT_KEYWORD.len()] == 0
            {
                let mut cur = XAXIX_PNG_ITXT_KEYWORD.len() + 1;
                let compression_flag = *data.get(cur)?;
                cur += 2; // skip compression_flag + compression_method
                if compression_flag == 0 {
                    // Skip language tag (NUL-terminated)
                    let lang_end = data[cur..].iter().position(|&b| b == 0)?;
                    cur += lang_end + 1;
                    // Skip translated keyword (NUL-terminated)
                    let trans_end = data[cur..].iter().position(|&b| b == 0)?;
                    cur += trans_end + 1;
                    let json_str = std::str::from_utf8(&data[cur..]).ok()?;
                    if let Ok(parsed) = serde_json::from_str::<GenerationSidecarConfig>(
                        json_str.trim_start_matches('\u{feff}'),
                    ) {
                        return Some(parsed);
                    }
                }
            }
        }
        pos = chunk_end;
    }
    None
}

const XAXIX_VIDEO_META_PREFIX: &str = "XAXIX_META_B64:";

fn resolve_ffprobe_for_video(video_path: &Path) -> PathBuf {
    // Typical layout: <workspace>/outputs/videos/<file.mp4> -> ancestor 2 levels up is <workspace>
    for ancestor in video_path.ancestors().skip(1).take(4) {
        let candidate = ancestor.join("bin").join("ffprobe.exe");
        if candidate.is_file() {
            return candidate;
        }
        let candidate_unix = ancestor.join("bin").join("ffprobe");
        if candidate_unix.is_file() {
            return candidate_unix;
        }
    }
    PathBuf::from("ffprobe")
}

/// Вшивает конфиг генерации `GenerationSidecarConfig` прямо внутрь MP4/WebM контейнера
/// (в стандартный тег `comment` с префиксом `XAXIX_META_B64:` без перекодирования `-c copy`).
pub fn embed_video_xaxix_metadata(
    workspace_path: &Path,
    video_path: &Path,
    config: &GenerationSidecarConfig,
) -> Result<(), String> {
    use base64::Engine as _;

    if !video_path.is_file() {
        return Err(format!("Видеофайл не найден: {}", video_path.display()));
    }
    let json = serde_json::to_string(config)
        .map_err(|e| format!("Ошибка сериализации метаданных видео: {e}"))?;
    let b64 = base64::engine::general_purpose::STANDARD.encode(json.as_bytes());
    let tag_value = format!("{XAXIX_VIDEO_META_PREFIX}{b64}");

    let ext = video_path
        .extension()
        .and_then(|e| e.to_str())
        .unwrap_or("mp4");
    let stem = video_path
        .file_stem()
        .and_then(|s| s.to_str())
        .unwrap_or("video");
    let tmp_path = video_path.with_file_name(format!("{stem}.xaxix_meta_tmp.{ext}"));
    let _ = fs::remove_file(&tmp_path);

    let ffmpeg_bin = crate::downloader::resolve_ffmpeg_path(workspace_path);
    let mut cmd = std::process::Command::new(&ffmpeg_bin);
    cmd.args(["-y", "-i"])
        .arg(video_path)
        .args(["-map", "0", "-c", "copy"]);
    if ext.eq_ignore_ascii_case("mp4") || ext.eq_ignore_ascii_case("mov") {
        cmd.args(["-movflags", "+faststart+use_metadata_tags"]);
    }
    cmd.args(["-metadata", &format!("comment={tag_value}")])
        .arg(&tmp_path);
    crate::process_manager::configure_hidden_command(&mut cmd);

    let output = cmd
        .output()
        .map_err(|e| format!("Не удалось запустить ffmpeg для записи метаданных видео: {e}"))?;
    if !output.status.success() || !tmp_path.is_file() || fs::metadata(&tmp_path).map(|m| m.len() == 0).unwrap_or(true) {
        let _ = fs::remove_file(&tmp_path);
        let stderr = String::from_utf8_lossy(&output.stderr);
        return Err(format!("ffmpeg не смог вшить метаданные в видео: {}", stderr.trim()));
    }

    // Replace original file safely on Windows
    let backup_path = video_path.with_file_name(format!("{stem}.xaxix_meta_bak.{ext}"));
    let _ = fs::remove_file(&backup_path);
    fs::rename(video_path, &backup_path)
        .map_err(|e| {
            let _ = fs::remove_file(&tmp_path);
            format!("Не удалось подготовить замену видеофайла: {e}")
        })?;
    if let Err(e) = fs::rename(&tmp_path, video_path) {
        let _ = fs::rename(&backup_path, video_path);
        let _ = fs::remove_file(&tmp_path);
        return Err(format!("Не удалось сохранить видеофайл с метаданными: {e}"));
    }
    let _ = fs::remove_file(&backup_path);
    Ok(())
}

/// Читает встроенные метаданные `XAXIX_META_B64:` из MP4/WebM контейнера через `ffprobe`.
pub fn read_video_xaxix_metadata(video_path: &Path) -> Option<GenerationSidecarConfig> {
    use base64::Engine as _;

    if !video_path.is_file() {
        return None;
    }
    let ffprobe_bin = resolve_ffprobe_for_video(video_path);
    let mut cmd = std::process::Command::new(&ffprobe_bin);
    cmd.args(["-v", "quiet", "-print_format", "json", "-show_format"])
        .arg(video_path);
    crate::process_manager::configure_hidden_command(&mut cmd);

    let output = cmd.output().ok()?;
    if !output.status.success() {
        return None;
    }
    let parsed: serde_json::Value = serde_json::from_slice(&output.stdout).ok()?;
    let tags = parsed.get("format")?.get("tags")?.as_object()?;
    let comment = tags
        .iter()
        .find(|(k, _)| k.eq_ignore_ascii_case("comment"))
        .and_then(|(_, v)| v.as_str())?;
    let b64 = comment.trim().strip_prefix(XAXIX_VIDEO_META_PREFIX)?;
    let bytes = base64::engine::general_purpose::STANDARD.decode(b64.trim()).ok()?;
    let json_str = std::str::from_utf8(&bytes).ok()?;
    serde_json::from_str::<GenerationSidecarConfig>(json_str.trim_start_matches('\u{feff}')).ok()
}

/// Сохраняет чистую копию изображения (PNG / JPEG / WebP) полностью без метаданных
/// (удаляются `xaxix_metadata`, ComfyUI `prompt`/`workflow`, EXIF, XMP и комментарии).
pub fn save_clean_image_copy(source_path: &Path, dest_path: &Path) -> Result<String, String> {
    if !source_path.is_file() {
        return Err(format!("Исходный файл не найден: {}", source_path.display()));
    }
    if let Some(parent) = dest_path.parent() {
        let _ = fs::create_dir_all(parent);
    }
    let img = image::open(source_path)
        .map_err(|e| format!("Не удалось открыть изображение: {e}"))?;

    let ext = dest_path
        .extension()
        .and_then(|e| e.to_str())
        .map(|s| s.to_ascii_lowercase())
        .unwrap_or_else(|| "png".to_string());

    match ext.as_str() {
        "jpg" | "jpeg" => {
            let rgb = img.to_rgb8();
            let mut file = fs::File::create(dest_path)
                .map_err(|e| format!("Не удалось создать файл {}: {e}", dest_path.display()))?;
            let mut enc = image::codecs::jpeg::JpegEncoder::new_with_quality(&mut file, 95);
            enc.encode_image(&rgb)
                .map_err(|e| format!("Ошибка кодирования JPEG: {e}"))?;
        }
        "webp" => {
            img.save_with_format(dest_path, image::ImageFormat::WebP)
                .map_err(|e| format!("Ошибка сохранения WebP: {e}"))?;
        }
        _ => {
            img.save_with_format(dest_path, image::ImageFormat::Png)
                .map_err(|e| format!("Ошибка сохранения PNG: {e}"))?;
        }
    }

    Ok(dest_path.to_string_lossy().to_string())
}

/// Читает метаданные генерации:
/// - для PNG сначала проверяет встроенный чанк `iTXt` (`xaxix_metadata`),
/// - для MP4/WebM сначала проверяет встроенный тег `comment` (`XAXIX_META_B64:`),
/// - при отсутствии (старые файлы) — классический sidecar JSON рядом (`file.json`).
pub fn read_generation_sidecar(media_path: &Path) -> Option<GenerationSidecarConfig> {
    let ext = media_path
        .extension()
        .and_then(|e| e.to_str())
        .map(|e| e.to_ascii_lowercase())
        .unwrap_or_default();
    if ext == "png" {
        if let Some(embedded) = read_png_xaxix_metadata(media_path) {
            return Some(embedded);
        }
    } else if matches!(ext.as_str(), "mp4" | "webm" | "mov") {
        if let Some(embedded) = read_video_xaxix_metadata(media_path) {
            return Some(embedded);
        }
    }
    let sidecar_path = sidecar_json_path(media_path);
    if !sidecar_path.is_file() {
        return None;
    }
    let raw = fs::read_to_string(&sidecar_path).ok()?;
    serde_json::from_str::<GenerationSidecarConfig>(raw.trim_start_matches('\u{feff}')).ok()
}

impl Default for LibraryDatabase {
    fn default() -> Self {
        Self {
            schema_version: 2,
            updated_at: current_timestamp_iso(),
            assets: Vec::new(),
        }
    }
}

fn format_system_time_iso(st: SystemTime) -> String {
    let duration = st
        .duration_since(SystemTime::UNIX_EPOCH)
        .unwrap_or_default();
    let total_secs = duration.as_secs();

    let sec = total_secs % 60;
    let min = (total_secs / 60) % 60;
    let hour = (total_secs / 3600) % 24;

    let mut days = (total_secs / 86400) as i64;
    days += 719468;
    let era = if days >= 0 { days } else { days - 146096 } / 146097;
    let doe = (days - era * 146097) as u64;
    let yoe = (doe - doe / 1460 + doe / 36524 - doe / 146096) / 365;
    let y = yoe as i64 + era * 400;
    let doy = doe - (365 * yoe + yoe / 4 - yoe / 100);
    let mp = (5 * doy + 2) / 153;
    let d = doy - (153 * mp + 2) / 5 + 1;
    let m = if mp < 10 { mp + 3 } else { mp - 9 };
    let y = if m <= 2 { y + 1 } else { y };

    format!("{y:04}-{m:02}-{d:02}T{hour:02}:{min:02}:{sec:02}Z")
}

/// Format current system time as an ISO 8601 UTC string (e.g. "2026-11-23T14:50:00Z")
pub fn current_timestamp_iso() -> String {
    format_system_time_iso(SystemTime::now())
}

/// Path to library.json inside workspace
pub fn library_json_path(workspace_path: &Path) -> PathBuf {
    workspace_path.join("config").join("library.json")
}

/// Path to output images directory
pub fn images_output_dir(workspace_path: &Path) -> PathBuf {
    workspace_path.join("outputs").join("images")
}

/// Path to output videos directory
pub fn videos_output_dir(workspace_path: &Path) -> PathBuf {
    workspace_path.join("outputs").join("videos")
}

/// Path to video preview posters directory (kept separate from `outputs/images/`)
pub fn video_posters_output_dir(workspace_path: &Path) -> PathBuf {
    workspace_path.join("outputs").join("videos").join("posters")
}

pub fn thumbnails_output_dir(workspace_path: &Path) -> PathBuf {
    workspace_path.join("outputs").join("thumbnails")
}

fn fnv1a_64(bytes: &[u8]) -> u64 {
    let mut hash: u64 = 0xcbf29ce484222325;
    for &b in bytes {
        hash ^= b as u64;
        hash = hash.wrapping_mul(0x100000001b3);
    }
    hash
}

/// Deterministic cache path for an image thumbnail inside `outputs/thumbnails/`.
/// Encodes normalized path hash + file size + mtime so edits invalidate automatically.
pub fn expected_image_thumbnail_path(workspace_path: &Path, image_path: &Path) -> Option<PathBuf> {
    let meta = fs::metadata(image_path).ok()?;
    let len = meta.len();
    let mtime = meta
        .modified()
        .ok()
        .and_then(|t| t.duration_since(std::time::UNIX_EPOCH).ok())
        .map(|d| d.as_secs())
        .unwrap_or(0);
    let key = normalize_gallery_path_key(image_path);
    let hash = fnv1a_64(key.as_bytes());
    Some(thumbnails_output_dir(workspace_path).join(format!("{hash:016x}_{len}_{mtime}.jpg")))
}

/// Generates (or reuses cached) 384px JPEG thumbnail (~15-25 KB) for fast Gallery grid rendering.
/// Returns `true` if `image_path` is a PNG whose pixels contain real transparency (`alpha < 250`).
pub fn detect_png_has_transparency(image_path: &Path) -> bool {
    let is_png = image_path
        .extension()
        .and_then(|s| s.to_str())
        .map(|s| s.eq_ignore_ascii_case("png"))
        .unwrap_or(false);
    if !is_png || !image_path.is_file() {
        return false;
    }
    let Ok(img) = image::open(image_path) else {
        return false;
    };
    if !img.color().has_alpha() {
        return false;
    }
    let rgba = img.to_rgba8();
    rgba.pixels().any(|p| p[3] < 250)
}

pub fn ensure_image_thumbnail(workspace_path: &Path, image_path: &Path) -> Option<String> {
    let thumb_path = expected_image_thumbnail_path(workspace_path, image_path)?;
    let thumb_png_path = thumb_path.with_extension("png");
    if thumb_png_path.is_file() && fs::metadata(&thumb_png_path).map(|m| m.len() > 256).unwrap_or(false) {
        return Some(thumb_png_path.to_string_lossy().to_string());
    }
    if thumb_path.is_file() && fs::metadata(&thumb_path).map(|m| m.len() > 256).unwrap_or(false) {
        return Some(thumb_path.to_string_lossy().to_string());
    }
    let thumbs_dir = thumbnails_output_dir(workspace_path);
    let _ = fs::create_dir_all(&thumbs_dir);

    let img = image::open(image_path).ok()?;
    let is_png = image_path
        .extension()
        .and_then(|s| s.to_str())
        .map(|s| s.eq_ignore_ascii_case("png"))
        .unwrap_or(false);
    if is_png && img.color().has_alpha() {
        let thumb_rgba = img.thumbnail(384, 384).to_rgba8();
        if thumb_rgba.pixels().any(|p| p[3] < 250) {
            let tmp_png = thumb_png_path.with_extension("png.tmp");
            if thumb_rgba.save_with_format(&tmp_png, image::ImageFormat::Png).is_ok() {
                if fs::rename(&tmp_png, &thumb_png_path).is_ok() {
                    return Some(thumb_png_path.to_string_lossy().to_string());
                }
                let _ = fs::remove_file(&tmp_png);
            }
        }
    }
    let thumb = img.thumbnail(384, 384).to_rgb8();

    let tmp_path = thumb_path.with_extension("jpg.tmp");
    let mut out_file = fs::File::create(&tmp_path).ok()?;
    let mut encoder = image::codecs::jpeg::JpegEncoder::new_with_quality(&mut out_file, 82);
    if encoder.encode_image(&thumb).is_err() {
        let _ = fs::remove_file(&tmp_path);
        return None;
    }
    drop(out_file);
    if fs::rename(&tmp_path, &thumb_path).is_err() {
        let _ = fs::remove_file(&tmp_path);
        return None;
    }
    Some(thumb_path.to_string_lossy().to_string())
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ThumbnailReadyUpdate {
    pub id: String,
    pub thumbnail_path: String,
}

static THUMB_BACKFILL_RUNNING: std::sync::atomic::AtomicBool =
    std::sync::atomic::AtomicBool::new(false);

/// Spawns a single background worker that generates missing 384px JPEG thumbnails in batches
/// and emits `gallery-thumbnails-ready` events to update the Gallery UI smoothly without blocking.
pub fn spawn_background_thumbnail_backfill(
    workspace_path: PathBuf,
    assets: Vec<AssetRecord>,
    app: tauri::AppHandle,
) {
    use std::sync::atomic::Ordering;
    use tauri::Emitter;

    let missing: Vec<(String, PathBuf)> = assets
        .into_iter()
        .filter(|a| {
            matches!(
                a.asset_type,
                AssetType::Image | AssetType::CharacterSheet | AssetType::ImportedImage
            ) && a
                .thumbnail_path
                .as_deref()
                .map(|p| !Path::new(p).is_file())
                .unwrap_or(true)
        })
        .map(|a| (a.id, PathBuf::from(a.path)))
        .filter(|(_, p)| p.is_file())
        .collect();

    if missing.is_empty() {
        return;
    }
    if THUMB_BACKFILL_RUNNING
        .compare_exchange(false, true, Ordering::SeqCst, Ordering::SeqCst)
        .is_err()
    {
        return;
    }

    std::thread::spawn(move || {
        let mut all_updates: Vec<(String, String)> = Vec::new();
        let mut batch: Vec<ThumbnailReadyUpdate> = Vec::with_capacity(12);

        for (id, path) in missing {
            if let Some(thumb) = ensure_image_thumbnail(&workspace_path, &path) {
                all_updates.push((id.clone(), thumb.clone()));
                batch.push(ThumbnailReadyUpdate {
                    id,
                    thumbnail_path: thumb,
                });
                if batch.len() >= 12 {
                    let _ = app.emit("gallery-thumbnails-ready", &batch);
                    batch.clear();
                }
            }
        }
        if !batch.is_empty() {
            let _ = app.emit("gallery-thumbnails-ready", &batch);
        }

        // Persist newly created thumbnail paths into library.json once
        if !all_updates.is_empty() {
            let map: std::collections::HashMap<String, String> = all_updates.into_iter().collect();
            let _guard = DB_LOCK.lock().unwrap_or_else(|e| e.into_inner());
            if let Ok(mut db) = load_library_impl(&workspace_path) {
                let mut changed = false;
                for asset in &mut db.assets {
                    if let Some(t) = map.get(&asset.id) {
                        if asset.thumbnail_path.as_deref() != Some(t.as_str()) {
                            asset.thumbnail_path = Some(t.clone());
                            changed = true;
                        }
                    }
                }
                if changed {
                    db.updated_at = current_timestamp_iso();
                    let _ = save_library_impl(&workspace_path, &db);
                }
            }
        }

        THUMB_BACKFILL_RUNNING.store(false, Ordering::SeqCst);
    });
}

/// Path to output audio directory
pub fn audio_output_dir(workspace_path: &Path) -> PathBuf {
    workspace_path.join("outputs").join("audio")
}

/// Path to imported images directory
pub fn imports_output_dir(workspace_path: &Path) -> PathBuf {
    workspace_path.join("outputs").join("imports")
}

const MAX_LIBRARY_BACKUPS: usize = 5;

fn library_backups_dir(workspace_path: &Path) -> PathBuf {
    workspace_path.join("config").join("backups")
}

fn epoch_secs_now() -> u64 {
    SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map(|d| d.as_secs())
        .unwrap_or(0)
}

fn load_latest_valid_library_backup(workspace_path: &Path) -> Option<LibraryDatabase> {
    let dir = library_backups_dir(workspace_path);
    if !dir.is_dir() {
        return None;
    }
    let mut files: Vec<PathBuf> = fs::read_dir(&dir)
        .ok()?
        .flatten()
        .map(|e| e.path())
        .filter(|p| {
            p.file_name()
                .and_then(|s| s.to_str())
                .map(|n| n.starts_with("library_v") && n.ends_with(".json"))
                .unwrap_or(false)
        })
        .collect();
    files.sort_by(|a, b| b.file_name().cmp(&a.file_name()));
    for path in files {
        if let Ok(bytes) = fs::read(&path) {
            if let Ok(db) = serde_json::from_slice::<LibraryDatabase>(&bytes) {
                return Some(db);
            }
        }
    }
    None
}

fn rotate_library_backups(dir: &Path) {
    let mut files: Vec<(String, PathBuf)> = match fs::read_dir(dir) {
        Ok(rd) => rd
            .flatten()
            .filter_map(|e| {
                let name = e.file_name().to_string_lossy().to_string();
                if name.starts_with("library_v") && name.ends_with(".json") {
                    Some((name, e.path()))
                } else {
                    None
                }
            })
            .collect(),
        Err(_) => return,
    };
    files.sort_by(|a, b| a.0.cmp(&b.0));
    while files.len() > MAX_LIBRARY_BACKUPS {
        let (_, oldest) = files.remove(0);
        let _ = fs::remove_file(oldest);
    }
}

fn backup_library_before_write(workspace_path: &Path, new_db: &LibraryDatabase) {
    let lib_path = library_json_path(workspace_path);
    if !lib_path.is_file() {
        return;
    }
    let existing_bytes = match fs::read(&lib_path) {
        Ok(b) if !b.is_empty() => b,
        _ => return,
    };
    let old_db = serde_json::from_slice::<LibraryDatabase>(&existing_bytes).ok();
    let backups_dir = library_backups_dir(workspace_path);

    let should_backup = match old_db.as_ref() {
        Some(prev) => {
            let schema_changed = prev.schema_version != new_db.schema_version;
            let large_shrink = prev.assets.len() > new_db.assets.len().saturating_add(10);
            let backup_stale = match fs::read_dir(&backups_dir) {
                Ok(rd) => {
                    let newest_mtime = rd
                        .flatten()
                        .filter(|e| {
                            e.file_name()
                                .to_string_lossy()
                                .starts_with("library_v")
                        })
                        .filter_map(|e| e.metadata().ok()?.modified().ok())
                        .max();
                    match newest_mtime {
                        Some(mt) => SystemTime::now()
                            .duration_since(mt)
                            .map(|d| d.as_secs() > 6 * 3600)
                            .unwrap_or(true),
                        None => true,
                    }
                }
                Err(_) => true,
            };
            schema_changed || large_shrink || backup_stale
        }
        None => false,
    };

    if !should_backup {
        return;
    }
    let old_ver = old_db.as_ref().map(|d| d.schema_version).unwrap_or(0);
    if fs::create_dir_all(&backups_dir).is_err() {
        return;
    }
    let mut backup_path =
        backups_dir.join(format!("library_v{old_ver}_{}.json", epoch_secs_now()));
    if backup_path.exists() {
        backup_path = backups_dir.join(format!(
            "library_v{old_ver}_{}_{}.json",
            epoch_secs_now(),
            Uuid::new_v4().simple()
        ));
    }
    if fs::write(&backup_path, &existing_bytes).is_ok() {
        rotate_library_backups(&backups_dir);
    }
}

/// Internal helper: loads the library database or recovers cleanly if corrupted
fn load_library_impl(workspace_path: &Path) -> Result<LibraryDatabase, String> {
    let path = library_json_path(workspace_path);
    if !path.exists() {
        return Ok(LibraryDatabase::default());
    }

    let content = fs::read_to_string(&path)
        .map_err(|e| format!("Не удалось прочитать {}: {e}", path.display()))?;

    match serde_json::from_str::<LibraryDatabase>(&content) {
        Ok(db) => Ok(db),
        Err(e) => {
            // Corruption resilience: back up corrupted file to .corrupted.<timestamp> and recover from backup if available
            let ts = current_timestamp_iso().replace(':', "-");
            let backup_path = path.with_extension(format!("corrupted.{ts}"));
            let _ = fs::rename(&path, &backup_path);
            if let Some(restored) = load_latest_valid_library_backup(workspace_path) {
                eprintln!(
                    "[Gallery Warning] Поврежден файл библиотеки {}: {e}. Восстановлено {} записей из резервной копии.",
                    path.display(),
                    restored.assets.len()
                );
                let _ = save_library_impl(workspace_path, &restored);
                return Ok(restored);
            }
            eprintln!(
                "[Gallery Warning] Поврежден файл библиотеки {}: {e}. Создана резервная копия {}. Восстановлена пустая библиотека.",
                path.display(),
                backup_path.display()
            );
            Ok(LibraryDatabase::default())
        }
    }
}

/// Loads the library database or creates a default one if it doesn't exist (thread-safe)
pub fn load_library(workspace_path: &Path) -> Result<LibraryDatabase, String> {
    let _guard = DB_LOCK.lock().unwrap_or_else(|e| e.into_inner());
    load_library_impl(workspace_path)
}

/// Internal helper: saves the library database atomically using a unique temp file
fn save_library_impl(workspace_path: &Path, db: &LibraryDatabase) -> Result<(), String> {
    let config_dir = workspace_path.join("config");
    if !config_dir.exists() {
        fs::create_dir_all(&config_dir)
            .map_err(|e| format!("Не удалось создать папку config: {e}"))?;
    }

    backup_library_before_write(workspace_path, db);

    let path = library_json_path(workspace_path);
    let json_bytes = serde_json::to_string_pretty(db)
        .map_err(|e| format!("Ошибка сериализации библиотеки: {e}"))?;

    // Atomic write via unique temporary file
    let temp_path = path.with_extension(format!("tmp.{}", Uuid::new_v4()));
    if let Err(e) = fs::write(&temp_path, &json_bytes) {
        let _ = fs::remove_file(&temp_path);
        return Err(format!("Не удалось записать во временный файл {}: {e}", temp_path.display()));
    }

    if let Err(e) = fs::rename(&temp_path, &path) {
        let _ = fs::remove_file(&temp_path);
        return Err(format!("Не удалось сохранить {}: {e}", path.display()));
    }

    Ok(())
}

/// Saves the library database to `config/library.json` (thread-safe)
pub fn save_library(workspace_path: &Path, db: &LibraryDatabase) -> Result<(), String> {
    let _guard = DB_LOCK.lock().unwrap_or_else(|e| e.into_inner());
    save_library_impl(workspace_path, db)
}

fn normalize_gallery_path_key(path: &Path) -> String {
    path.to_string_lossy()
        .replace('/', "\\")
        .trim_end_matches('\\')
        .to_lowercase()
}

/// Двусторонняя синхронизация `config/library.json` с диском:
/// 1) Удаляет «призраков» — записи, чьи файлы были удалены через Проводник (только если родительская папка доступна).
/// 2) Находит новые изображения в `outputs/images/` и видео в `outputs/videos/`, добавленные вручную через Проводник,
///    и автоматически подтягивает их встроенные PNG-метаданные `xaxix_metadata` (или sidecar `.json`).
fn sync_library_with_disk_impl(workspace_path: &Path, db: &mut LibraryDatabase) -> bool {
    let outputs_dir = workspace_path.join("outputs");
    if !outputs_dir.is_dir() {
        return false;
    }

    let mut changed = false;

    // 1. Prune ghost records whose physical file was removed in Explorer
    let before_len = db.assets.len();
    db.assets.retain(|asset| {
        let p = Path::new(&asset.path);
        if p.is_file() {
            return true;
        }
        // Only prune if the parent folder is accessible (protects against temporarily unplugged drives)
        let parent_accessible = p.parent().map(|par| par.is_dir()).unwrap_or(false);
        !parent_accessible
    });
    if db.assets.len() != before_len {
        changed = true;
    }

    // 1b. Deduplicate records pointing to the exact same physical file (keeps newest `created_at`
    // and preserves `is_favorite` if any duplicate was favorited)
    let before_dedup = db.assets.len();
    let mut best_by_path: std::collections::HashMap<String, AssetRecord> =
        std::collections::HashMap::with_capacity(db.assets.len());
    for asset in db.assets.drain(..) {
        let key = normalize_gallery_path_key(Path::new(&asset.path));
        match best_by_path.get_mut(&key) {
            Some(existing) => {
                let any_fav = existing.is_favorite || asset.is_favorite;
                if asset.created_at > existing.created_at {
                    let mut newer = asset;
                    newer.is_favorite = any_fav;
                    *existing = newer;
                } else {
                    existing.is_favorite = any_fav;
                }
            }
            None => {
                best_by_path.insert(key, asset);
            }
        }
    }
    db.assets = best_by_path.into_values().collect();
    if db.assets.len() != before_dedup {
        changed = true;
    }

    // Build fast lookup set of normalized paths already in library.json
    let mut known_paths: std::collections::HashSet<String> = db
        .assets
        .iter()
        .map(|a| normalize_gallery_path_key(Path::new(&a.path)))
        .collect();

    // 2a. Discover newly dropped images in outputs/images/ (top-level only)
    let img_dir = images_output_dir(workspace_path);
    if img_dir.is_dir() {
        if let Ok(entries) = fs::read_dir(&img_dir) {
            for entry in entries.flatten() {
                let path = entry.path();
                if !path.is_file() {
                    continue;
                }
                let Some(fname) = path.file_name().and_then(|n| n.to_str()) else {
                    continue;
                };
                let fname_lower = fname.to_lowercase();
                if fname_lower.ends_with(".tmp")
                    || fname_lower.ends_with("_poster.png")
                    || fname_lower.starts_with("xaxix_charswap_maskpreview_")
                    || fname_lower.starts_with("xaxix_charswap_firstframe_")
                {
                    continue;
                }
                let ext = path
                    .extension()
                    .and_then(|e| e.to_str())
                    .map(|e| e.to_lowercase())
                    .unwrap_or_default();
                if !matches!(ext.as_str(), "png" | "jpg" | "jpeg" | "webp") {
                    continue;
                }
                let key = normalize_gallery_path_key(&path);
                if known_paths.contains(&key) {
                    continue;
                }

                let meta = read_generation_sidecar(&path);
                let (rw, rh) = read_image_dimensions(&path);
                let (width, height) = if rw > 0 && rh > 0 {
                    (rw, rh)
                } else if let Some(ref m) = meta {
                    (m.width, m.height)
                } else {
                    (0, 0)
                };

                let created_at = meta
                    .as_ref()
                    .map(|m| m.created_at.clone())
                    .filter(|s| !s.trim().is_empty())
                    .or_else(|| {
                        fs::metadata(&path)
                            .ok()
                            .and_then(|m| m.modified().ok())
                            .map(format_system_time_iso)
                    })
                    .unwrap_or_else(current_timestamp_iso);

                let asset_type = if meta
                    .as_ref()
                    .map(|m| m.asset_type.eq_ignore_ascii_case("character_sheet"))
                    .unwrap_or(false)
                {
                    AssetType::CharacterSheet
                } else {
                    classify_asset_type_from_filename(fname)
                };

                let loras: Vec<String> = meta
                    .as_ref()
                    .map(|m| m.loras.iter().map(|l| l.filename.clone()).collect())
                    .unwrap_or_default();

                let record = AssetRecord {
                    id: Uuid::new_v4().to_string(),
                    filename: fname.to_string(),
                    path: path.to_string_lossy().to_string(),
                    asset_type,
                    prompt_ru: meta.as_ref().and_then(|m| m.prompt_ru.clone().or_else(|| m.user_prompt.clone())),
                    prompt_en: meta.as_ref().and_then(|m| m.prompt_en.clone()),
                    loras,
                    seed: meta.as_ref().and_then(|m| m.seed),
                    width,
                    height,
                    is_favorite: false,
                    created_at,
                    duration: None,
                    thumbnail_path: None,
                    engine: meta.as_ref().and_then(|m| m.image_engine.clone().or_else(|| m.model.clone())),
                    has_alpha: detect_png_has_transparency(&path),
                };
                known_paths.insert(key);
                db.assets.push(record);
                changed = true;
            }
        }
    }

    // 2b. Discover newly dropped videos in outputs/videos/ (top-level only, skips posters/)
    let vid_dir = videos_output_dir(workspace_path);
    if vid_dir.is_dir() {
        let posters_dir = video_posters_output_dir(workspace_path);
        if let Ok(entries) = fs::read_dir(&vid_dir) {
            for entry in entries.flatten() {
                let path = entry.path();
                if !path.is_file() {
                    continue;
                }
                let Some(fname) = path.file_name().and_then(|n| n.to_str()) else {
                    continue;
                };
                let ext = path
                    .extension()
                    .and_then(|e| e.to_str())
                    .map(|e| e.to_lowercase())
                    .unwrap_or_default();
                if !matches!(ext.as_str(), "mp4" | "webm") {
                    continue;
                }
                let key = normalize_gallery_path_key(&path);
                if known_paths.contains(&key) {
                    continue;
                }

                let meta = read_generation_sidecar(&path);
                let stem = path.file_stem().and_then(|s| s.to_str()).unwrap_or("video");
                let poster_new = posters_dir.join(format!("{stem}_poster.png"));
                let poster_legacy = img_dir.join(format!("{stem}_poster.png"));
                let thumbnail_path = if poster_new.is_file() {
                    Some(poster_new.to_string_lossy().to_string())
                } else if poster_legacy.is_file() {
                    Some(poster_legacy.to_string_lossy().to_string())
                } else {
                    None
                };

                let created_at = meta
                    .as_ref()
                    .map(|m| m.created_at.clone())
                    .filter(|s| !s.trim().is_empty())
                    .or_else(|| {
                        fs::metadata(&path)
                            .ok()
                            .and_then(|m| m.modified().ok())
                            .map(format_system_time_iso)
                    })
                    .unwrap_or_else(current_timestamp_iso);

                let record = AssetRecord {
                    id: Uuid::new_v4().to_string(),
                    filename: fname.to_string(),
                    path: path.to_string_lossy().to_string(),
                    asset_type: AssetType::Video,
                    prompt_ru: meta.as_ref().and_then(|m| m.prompt_ru.clone().or_else(|| m.user_prompt.clone())),
                    prompt_en: meta.as_ref().and_then(|m| m.prompt_en.clone()),
                    loras: meta
                        .as_ref()
                        .map(|m| m.loras.iter().map(|l| l.filename.clone()).collect())
                        .unwrap_or_default(),
                    seed: meta.as_ref().and_then(|m| m.seed),
                    width: meta.as_ref().map(|m| m.width).unwrap_or(1280),
                    height: meta.as_ref().map(|m| m.height).unwrap_or(720),
                    is_favorite: false,
                    created_at,
                    duration: meta.as_ref().and_then(|m| m.duration_sec),
                    thumbnail_path,
                    engine: meta.as_ref().and_then(|m| m.model.clone()),
                    has_alpha: false,
                };
                known_paths.insert(key);
                db.assets.push(record);
                changed = true;
            }
        }
    }

    changed
}

/// Internal helper to query and filter assets
fn list_assets_impl(
    workspace_path: &Path,
    filter: Option<AssetFilter>,
) -> Result<Vec<AssetRecord>, String> {
    let mut db = load_library_impl(workspace_path)?;
    if sync_library_with_disk_impl(workspace_path, &mut db) {
        db.updated_at = current_timestamp_iso();
        let _ = save_library_impl(workspace_path, &db);
    }
    let filter = filter.unwrap_or_default();

    let mut filtered: Vec<AssetRecord> = db
        .assets
        .into_iter()
        .filter(|asset| {
            // Filter by asset_type
            if let Some(ref at) = filter.asset_type {
                let at_lower = at.trim().to_lowercase();
                if at_lower != "all" && !at_lower.is_empty() {
                    let matches = match at_lower.as_str() {
                        "image" | "photo" => {
                            asset.asset_type == AssetType::Image
                                || asset.asset_type == AssetType::ImportedImage
                        }
                        "character_sheet" | "sheet" => {
                            asset.asset_type == AssetType::CharacterSheet
                        }
                        "imported_image" | "import" => {
                            asset.asset_type == AssetType::ImportedImage
                        }
                        "video" => asset.asset_type == AssetType::Video,
                        "audio" => asset.asset_type == AssetType::Audio,
                        _ => false,
                    };
                    if !matches {
                        return false;
                    }
                }
            }

            // Filter by is_favorite: Some(true) returns only favorites, Some(false) returns non-favorites
            if let Some(fav) = filter.is_favorite {
                if asset.is_favorite != fav {
                    return false;
                }
            }

            // Search by filename, prompt_ru, prompt_en
            if let Some(ref query) = filter.search {
                let q = query.trim().to_lowercase();
                if !q.is_empty() {
                    let in_filename = asset.filename.to_lowercase().contains(&q);
                    let in_ru = asset
                        .prompt_ru
                        .as_deref()
                        .map(|s| s.to_lowercase().contains(&q))
                        .unwrap_or(false);
                    let in_en = asset
                        .prompt_en
                        .as_deref()
                        .map(|s| s.to_lowercase().contains(&q))
                        .unwrap_or(false);
                    if !in_filename && !in_ru && !in_en {
                        return false;
                    }
                }
            }

            true
        })
        .collect();

    // Sort by created_at descending (newest first)
    filtered.sort_by(|a, b| b.created_at.cmp(&a.created_at));

    // Attach already-cached 384px disk thumbnails immediately (no decoding on list path)
    for asset in &mut filtered {
        if matches!(
            asset.asset_type,
            AssetType::Image | AssetType::CharacterSheet | AssetType::ImportedImage
        ) {
            let has_valid = asset
                .thumbnail_path
                .as_deref()
                .map(|p| Path::new(p).is_file())
                .unwrap_or(false);
            if !has_valid {
                if let Some(expected) =
                    expected_image_thumbnail_path(workspace_path, Path::new(&asset.path))
                {
                    if expected.is_file() {
                        asset.thumbnail_path = Some(expected.to_string_lossy().to_string());
                    } else {
                        asset.thumbnail_path = None;
                    }
                }
            }
        }
    }

    Ok(filtered)
}

/// Query and filter assets in the library (thread-safe)
pub fn list_assets(
    workspace_path: &Path,
    filter: Option<AssetFilter>,
) -> Result<Vec<AssetRecord>, String> {
    let _guard = DB_LOCK.lock().unwrap_or_else(|e| e.into_inner());
    list_assets_impl(workspace_path, filter)
}

/// Registers an asset record in the library database (thread-safe)
pub fn register_asset(workspace_path: &Path, asset: AssetRecord) -> Result<AssetRecord, String> {
    let _guard = DB_LOCK.lock().unwrap_or_else(|e| e.into_inner());
    let mut db = load_library_impl(workspace_path)?;
    // If asset with same ID or same normalized file path already exists, replace it (never create duplicates)
    let new_path_key = normalize_gallery_path_key(Path::new(&asset.path));
    if let Some(idx) = db.assets.iter().position(|a| {
        a.id == asset.id || normalize_gallery_path_key(Path::new(&a.path)) == new_path_key
    }) {
        let was_fav = db.assets[idx].is_favorite;
        let mut updated = asset.clone();
        updated.is_favorite = updated.is_favorite || was_fav;
        db.assets[idx] = updated;
    } else {
        // Prepend new asset so it appears at top
        db.assets.insert(0, asset.clone());
    }
    db.updated_at = current_timestamp_iso();
    save_library_impl(workspace_path, &db)?;
    Ok(asset)
}

/// Helper to register a newly generated image into the gallery
pub fn register_generated_image(
    workspace_path: &Path,
    filename: &str,
    full_path: &Path,
    asset_type: AssetType,
    prompt_ru: Option<String>,
    prompt_en: Option<String>,
    loras: Vec<String>,
    seed: Option<i64>,
    width: u32,
    height: u32,
) -> Result<AssetRecord, String> {
    register_generated_image_with_engine(
        workspace_path,
        filename,
        full_path,
        asset_type,
        prompt_ru,
        prompt_en,
        loras,
        seed,
        width,
        height,
        None,
    )
}

pub fn register_generated_image_with_engine(
    workspace_path: &Path,
    filename: &str,
    full_path: &Path,
    asset_type: AssetType,
    prompt_ru: Option<String>,
    prompt_en: Option<String>,
    loras: Vec<String>,
    seed: Option<i64>,
    width: u32,
    height: u32,
    engine: Option<String>,
) -> Result<AssetRecord, String> {
    let thumbnail_path = ensure_image_thumbnail(workspace_path, full_path);
    let has_alpha = detect_png_has_transparency(full_path);
    let record = AssetRecord {
        id: Uuid::new_v4().to_string(),
        filename: filename.to_string(),
        path: full_path.to_string_lossy().to_string(),
        asset_type,
        prompt_ru,
        prompt_en,
        loras,
        seed,
        width,
        height,
        is_favorite: false,
        created_at: current_timestamp_iso(),
        duration: None,
        thumbnail_path,
        engine,
        has_alpha,
    };
    register_asset(workspace_path, record)
}

/// Helper to categorize asset type from filename
pub fn classify_asset_type_from_filename(filename: &str) -> AssetType {
    let lower = filename.to_lowercase();
    if lower.contains("charactersheet") || lower.contains("character_sheet") || lower.contains("sheet") {
        AssetType::CharacterSheet
    } else {
        AssetType::Image
    }
}

/// Helper function to parse dimensions from PNG, JPEG, or WebP headers without reading entire huge files
pub fn read_image_dimensions(file_path: &Path) -> (u32, u32) {
    use std::io::Read;
    let mut bytes = Vec::new();
    if let Ok(mut file) = fs::File::open(file_path) {
        let _ = file.by_ref().take(65536).read_to_end(&mut bytes);
    } else {
        return (1024, 1024);
    }

    // PNG check: 89 50 4E 47 0D 0A 1A 0A
    if bytes.len() >= 24 && bytes.starts_with(b"\x89PNG\r\n\x1a\n") {
        let width = u32::from_be_bytes([bytes[16], bytes[17], bytes[18], bytes[19]]);
        let height = u32::from_be_bytes([bytes[20], bytes[21], bytes[22], bytes[23]]);
        return (width, height);
    }

    // JPEG check: starts with FF D8
    if bytes.len() > 10 && bytes[0] == 0xFF && bytes[1] == 0xD8 {
        let mut offset = 2;
        while offset + 4 < bytes.len() {
            if bytes[offset] != 0xFF {
                break;
            }
            let marker = bytes[offset + 1];
            let length = u16::from_be_bytes([bytes[offset + 2], bytes[offset + 3]]) as usize;
            // SOF0 (0xC0) or SOF2 (0xC2)
            if marker == 0xC0 || marker == 0xC2 {
                if offset + 9 < bytes.len() {
                    let height = u16::from_be_bytes([bytes[offset + 5], bytes[offset + 6]]) as u32;
                    let width = u16::from_be_bytes([bytes[offset + 7], bytes[offset + 8]]) as u32;
                    return (width, height);
                }
                break;
            }
            offset += 2 + length;
        }
    }

    // WebP check: starts with RIFF .... WEBP
    if bytes.len() >= 30 && bytes.starts_with(b"RIFF") && &bytes[8..12] == b"WEBP" {
        // VP8X extended WebP
        if &bytes[12..16] == b"VP8X" && bytes.len() >= 30 {
            let width = (bytes[24] as u32) | ((bytes[25] as u32) << 8) | ((bytes[26] as u32) << 16);
            let height = (bytes[27] as u32) | ((bytes[28] as u32) << 8) | ((bytes[29] as u32) << 16);
            return (width + 1, height + 1);
        }
        // VP8L lossless WebP
        if &bytes[12..16] == b"VP8L" && bytes.len() >= 25 && bytes[20] == 0x2f {
            let b1 = bytes[21] as u32;
            let b2 = bytes[22] as u32;
            let b3 = bytes[23] as u32;
            let b4 = bytes[24] as u32;
            let width = 1 + (((b2 & 0x3f) << 8) | b1);
            let height = 1 + (((b4 & 0x0f) << 10) | (b3 << 2) | ((b2 & 0xc0) >> 6));
            return (width, height);
        }
        // VP8 lossy WebP
        if &bytes[12..16] == b"VP8 " && bytes.len() >= 30 {
            if bytes[23] == 0x9d && bytes[24] == 0x01 && bytes[25] == 0x2a {
                let width = ((bytes[26] as u32) | ((bytes[27] as u32) << 8)) & 0x3fff;
                let height = ((bytes[28] as u32) | ((bytes[29] as u32) << 8)) & 0x3fff;
                return (width, height);
            }
        }
    }

    (1024, 1024)
}

/// Helper function to classify and determine media import destination folder and asset type
pub fn classify_import_destination(
    source_filename: &str,
    workspace_path: &Path,
) -> Result<(PathBuf, AssetType), String> {
    let lower = source_filename.to_lowercase();
    let ext = lower.rsplit('.').next().unwrap_or("");

    match ext {
        "mp4" | "webm" => Ok((
            videos_output_dir(workspace_path),
            AssetType::Video,
        )),
        "wav" | "mp3" | "ogg" | "flac" | "m4a" | "opus" => Ok((
            audio_output_dir(workspace_path),
            AssetType::Audio,
        )),
        "png" | "jpg" | "jpeg" | "webp" => Ok((
            imports_output_dir(workspace_path),
            AssetType::ImportedImage,
        )),
        unsupported => Err(format!(
            "Неподдерживаемый формат файла: .{unsupported}. Поддерживаются: .png, .jpg, .jpeg, .webp, .mp4, .webm, .wav, .mp3, .ogg, .flac, .m4a, .opus"
        )),
    }
}

/// Imports a user-selected media file (.png, .jpg, .jpeg, .webp, .mp4, .webm, .wav, .mp3)
/// into the appropriate outputs directory and registers it in the library
pub fn import_asset(workspace_path: &Path, source_file_str: &str) -> Result<AssetRecord, String> {
    let source_path = Path::new(source_file_str);
    if !source_path.exists() || !source_path.is_file() {
        return Err(format!("Исходный файл не существует: {source_file_str}"));
    }

    let source_filename = source_path
        .file_name()
        .and_then(|f| f.to_str())
        .unwrap_or("import_media");

    let (dest_dir, asset_type) = classify_import_destination(source_filename, workspace_path)?;

    let ext = source_path
        .extension()
        .and_then(|e| e.to_str())
        .map(|e| e.to_lowercase())
        .unwrap_or_default();

    let orig_stem = source_path
        .file_stem()
        .and_then(|s| s.to_str())
        .unwrap_or("import");

    let unique_id = Uuid::new_v4().to_string();
    let dest_filename = format!("{orig_stem}_{}.{ext}", &unique_id[..8]);

    if !dest_dir.exists() {
        fs::create_dir_all(&dest_dir)
            .map_err(|e| format!("Не удалось создать папку назначения: {e}"))?;
    }

    let dest_path = dest_dir.join(&dest_filename);
    fs::copy(source_path, &dest_path)
        .map_err(|e| format!("Ошибка копирования файла в {}: {e}", dest_path.display()))?;

    let (width, height) = match asset_type {
        AssetType::Audio => (0, 0),
        AssetType::Video => (1280, 720),
        _ => read_image_dimensions(&dest_path),
    };

    let record = AssetRecord {
        id: unique_id,
        filename: dest_filename,
        path: dest_path.to_string_lossy().to_string(),
        asset_type,
        prompt_ru: None,
        prompt_en: None,
        loras: Vec::new(),
        seed: None,
        width,
        height,
        is_favorite: false,
        created_at: current_timestamp_iso(),
        duration: None,
        thumbnail_path: None,
        engine: None,
        has_alpha: false,
    };

    register_asset(workspace_path, record)
}

/// Helper representing the extract_last_frame command contract using ffmpeg with CREATE_NO_WINDOW
pub fn build_extract_last_frame_command_with_bin(
    ffmpeg_bin: &Path,
    video_path: &Path,
    output_image_path: &Path,
) -> std::process::Command {
    let mut cmd = std::process::Command::new(ffmpeg_bin);
    cmd.args([
        "-y",
        "-sseof",
        "-1",
        "-i",
        video_path.to_str().unwrap_or_default(),
        "-update",
        "1",
        "-q:v",
        "1",
        output_image_path.to_str().unwrap_or_default(),
    ]);

    #[cfg(target_os = "windows")]
    {
        cmd.creation_flags(CREATE_NO_WINDOW);
    }

    cmd
}

pub fn build_extract_last_frame_command(
    video_path: &Path,
    output_image_path: &Path,
) -> std::process::Command {
    build_extract_last_frame_command_with_bin(Path::new("ffmpeg"), video_path, output_image_path)
}

/// Extracts the last frame of a video into `<workspace>/outputs/images/` and registers it in the library
pub fn extract_last_frame(
    workspace_path: &Path,
    video_path: &str,
) -> Result<AssetRecord, String> {
    let v_path = Path::new(video_path);
    if !v_path.exists() {
        return Err(format!("Файл видео не найден: {}", v_path.display()));
    }

    let meta = fs::metadata(v_path)
        .map_err(|e| format!("Не удалось прочитать метаданные видео: {e}"))?;
    if meta.len() == 0 {
        return Err(format!("Файл видео пуст (0 байт): {}", v_path.display()));
    }

    let images_dir = images_output_dir(workspace_path);
    if !images_dir.exists() {
        fs::create_dir_all(&images_dir)
            .map_err(|e| format!("Не удалось создать папку images: {e}"))?;
    }

    let orig_stem = v_path
        .file_stem()
        .and_then(|s| s.to_str())
        .unwrap_or("video");
    let unique_id = Uuid::new_v4().to_string();
    let frame_filename = format!("{orig_stem}_{}_lastframe.png", &unique_id[..8]);
    let output_image_path = images_dir.join(&frame_filename);

    let ffmpeg_bin = crate::downloader::resolve_ffmpeg_path(workspace_path);
    let mut cmd = build_extract_last_frame_command_with_bin(&ffmpeg_bin, v_path, &output_image_path);
    let output = cmd
        .output()
        .map_err(|e| format!("Не удалось запустить ffmpeg: {e}. Убедитесь, что ffmpeg установлен."))?;

    if !output.status.success() {
        let stderr = String::from_utf8_lossy(&output.stderr);
        return Err(format!("Ошибка ffmpeg при извлечении последнего кадра: {stderr}"));
    }

    if !output_image_path.exists() {
        return Err(format!("Файл кадра не был создан: {}", output_image_path.display()));
    }

    let (width, height) = read_image_dimensions(&output_image_path);

    let record = AssetRecord {
        id: unique_id,
        filename: frame_filename,
        path: output_image_path.to_string_lossy().to_string(),
        asset_type: AssetType::Image,
        prompt_ru: None,
        prompt_en: Some("Extracted last frame for continuation".to_string()),
        loras: Vec::new(),
        seed: None,
        width,
        height,
        is_favorite: false,
        created_at: current_timestamp_iso(),
        duration: None,
        thumbnail_path: None,
        engine: None,
        has_alpha: false,
    };

    register_asset(workspace_path, record)
}

/// Helper to register a newly generated video into the gallery
pub fn register_generated_video(
    workspace_path: &Path,
    video_path: &str,
    prompt_ru: &str,
    prompt_en: &str,
    seed: Option<i64>,
    duration: Option<f64>,
    thumbnail_path: Option<String>,
    params: Option<serde_json::Value>,
) -> Result<AssetRecord, String> {
    let v_path = Path::new(video_path);
    let filename = v_path
        .file_name()
        .and_then(|f| f.to_str())
        .unwrap_or("video.mp4")
        .to_string();

    let unique_id = Uuid::new_v4().to_string();

    let (width, height, loras) = if let Some(ref p) = params {
        let w = p.get("width").and_then(|v| v.as_u64()).unwrap_or(1280) as u32;
        let h = p.get("height").and_then(|v| v.as_u64()).unwrap_or(720) as u32;
        let loras = p
            .get("loras")
            .and_then(|v| v.as_array())
            .map(|arr| {
                arr.iter()
                    .filter_map(|x| x.as_str().map(|s| s.to_string()))
                    .collect()
            })
            .unwrap_or_default();
        (w, h, loras)
    } else {
        (1280, 720, Vec::new())
    };

    let p_ru = if prompt_ru.trim().is_empty() {
        None
    } else {
        Some(prompt_ru.trim().to_string())
    };

    let p_en = if prompt_en.trim().is_empty() {
        None
    } else {
        Some(prompt_en.trim().to_string())
    };

    let record = AssetRecord {
        id: unique_id,
        filename,
        path: video_path.to_string(),
        asset_type: AssetType::Video,
        prompt_ru: p_ru,
        prompt_en: p_en,
        loras,
        seed,
        width,
        height,
        is_favorite: false,
        created_at: current_timestamp_iso(),
        duration,
        thumbnail_path,
        engine: None,
        has_alpha: false,
    };

    register_asset(workspace_path, record)
}

/// Toggles `is_favorite` flag for an asset and returns the new value (thread-safe)
pub fn toggle_favorite(workspace_path: &Path, asset_id: &str) -> Result<bool, String> {
    let _guard = DB_LOCK.lock().unwrap_or_else(|e| e.into_inner());
    let mut db = load_library_impl(workspace_path)?;
    let asset = db
        .assets
        .iter_mut()
        .find(|a| a.id == asset_id)
        .ok_or_else(|| format!("Ассет с ID '{asset_id}' не найден в библиотеке"))?;

    asset.is_favorite = !asset.is_favorite;
    let new_fav = asset.is_favorite;
    db.updated_at = current_timestamp_iso();
    save_library_impl(workspace_path, &db)?;
    Ok(new_fav)
}

#[cfg(all(target_os = "windows", not(test)))]
fn move_to_recycle_bin(path: &Path) -> Result<(), String> {
    use std::os::windows::ffi::OsStrExt;
    use windows::Win32::UI::Shell::{
        SHFileOperationW, FOF_ALLOWUNDO, FOF_NOCONFIRMATION, FOF_NOERRORUI, FOF_SILENT, FO_DELETE,
        SHFILEOPSTRUCTW,
    };

    let mut wide_path: Vec<u16> = path.as_os_str().encode_wide().collect();
    wide_path.push(0);
    wide_path.push(0); // Double null-terminator required by SHFileOperationW

    let mut op = SHFILEOPSTRUCTW {
        hwnd: Default::default(),
        wFunc: FO_DELETE,
        pFrom: windows::core::PCWSTR(wide_path.as_ptr()),
        pTo: windows::core::PCWSTR::null(),
        fFlags: (FOF_ALLOWUNDO | FOF_NOCONFIRMATION | FOF_NOERRORUI | FOF_SILENT).0 as u16,
        fAnyOperationsAborted: Default::default(),
        hNameMappings: std::ptr::null_mut(),
        lpszProgressTitle: windows::core::PCWSTR::null(),
    };

    let res = unsafe { SHFileOperationW(&mut op) };
    if res == 0 {
        Ok(())
    } else {
        Err(format!("SHFileOperationW вернул код {res}"))
    }
}

#[cfg(any(not(target_os = "windows"), test))]
fn move_to_recycle_bin(path: &Path) -> Result<(), String> {
    fs::remove_file(path).map_err(|e| e.to_string())
}

/// Deletes an asset record from the library and moves its file to the OS Recycle Bin (thread-safe)
pub fn delete_asset(workspace_path: &Path, asset_id: &str) -> Result<(), String> {
    let _guard = DB_LOCK.lock().unwrap_or_else(|e| e.into_inner());
    let mut db = load_library_impl(workspace_path)?;
    let pos = db
        .assets
        .iter()
        .position(|a| a.id == asset_id)
        .ok_or_else(|| format!("Ассет с ID '{asset_id}' не найден в библиотеке"))?;

    let removed = db.assets.remove(pos);
    db.updated_at = current_timestamp_iso();
    save_library_impl(workspace_path, &db)?;

    // Move physical file + sidecar JSON into soft trash (`outputs/.trash/<asset_id>/`) so user can Undo in 1 click.
    // Falls back to Windows Recycle Bin if rename fails (e.g. cross-device link).
    let trash_dir = workspace_path.join("outputs").join(".trash").join(asset_id);
    let _ = fs::create_dir_all(&trash_dir);
    let mut trashed_file_name: Option<String> = None;
    let file_path = Path::new(&removed.path);
    if file_path.exists() {
        let fname = file_path
            .file_name()
            .and_then(|s| s.to_str())
            .unwrap_or("asset.bin")
            .to_string();
        let dest = trash_dir.join(&fname);
        if fs::rename(file_path, &dest).is_ok() {
            trashed_file_name = Some(fname);
        } else {
            let _ = move_to_recycle_bin(file_path);
        }
    }
    let sidecar_path = sidecar_json_path(file_path);
    if sidecar_path.is_file() {
        if let Some(sname) = sidecar_path.file_name() {
            let dest_sc = trash_dir.join(sname);
            if fs::rename(&sidecar_path, &dest_sc).is_err() {
                let _ = move_to_recycle_bin(&sidecar_path);
            }
        }
    }
    if trashed_file_name.is_some() {
        if let Ok(meta_json) = serde_json::to_string_pretty(&removed) {
            let _ = fs::write(trash_dir.join("trash_record.json"), meta_json);
        }
    }
    if let Some(ref thumb) = removed.thumbnail_path {
        let thumb_path = Path::new(thumb);
        if thumb_path.exists() {
            let thumbs_dir = thumbnails_output_dir(workspace_path);
            if thumb_path.starts_with(&thumbs_dir) {
                let _ = fs::remove_file(thumb_path);
            } else {
                let _ = move_to_recycle_bin(thumb_path);
            }
        }
    }

    // Remove associated individual character sheet panels folder (`outputs/images/panels/<stem>/`) if present
    let panels_root = images_output_dir(workspace_path).join("panels");
    if panels_root.is_dir() {
        if let Some(raw_stem) = file_path.file_stem().and_then(|s| s.to_str()) {
            let safe_stem: String = raw_stem
                .chars()
                .map(|c| {
                    if c.is_ascii_alphanumeric() || c == '_' || c == '-' {
                        c
                    } else {
                        '_'
                    }
                })
                .collect();
            for candidate in [raw_stem, safe_stem.as_str()] {
                if !candidate.is_empty() && candidate != "_uploaded" {
                    let pdir = panels_root.join(candidate);
                    if pdir.is_dir() {
                        let _ = fs::remove_dir_all(&pdir);
                    }
                }
            }
        }
    }

    Ok(())
}

/// Restores a recently deleted asset from `outputs/.trash/<asset_id>/` back to its original path and library DB.
pub fn restore_asset(workspace_path: &Path, asset_id: &str) -> Result<AssetRecord, String> {
    let _guard = DB_LOCK.lock().unwrap_or_else(|e| e.into_inner());
    let trash_dir = workspace_path.join("outputs").join(".trash").join(asset_id);
    let record_path = trash_dir.join("trash_record.json");
    if !record_path.is_file() {
        return Err("Файл не найден в корзине или уже был удалён навсегда.".to_string());
    }
    let raw = fs::read_to_string(&record_path)
        .map_err(|e| format!("Не удалось прочитать метаданные корзины: {e}"))?;
    let record: AssetRecord = serde_json::from_str(&raw)
        .map_err(|e| format!("Повреждённые метаданные корзины: {e}"))?;

    let orig_path = Path::new(&record.path);
    if let Some(parent) = orig_path.parent() {
        let _ = fs::create_dir_all(parent);
    }
    if let Some(fname) = orig_path.file_name() {
        let trashed_file = trash_dir.join(fname);
        if trashed_file.is_file() {
            fs::rename(&trashed_file, orig_path)
                .map_err(|e| format!("Не удалось восстановить файл из корзины: {e}"))?;
        }
    }
    let orig_sidecar = sidecar_json_path(orig_path);
    if let Some(sname) = orig_sidecar.file_name() {
        let trashed_sc = trash_dir.join(sname);
        if trashed_sc.is_file() {
            let _ = fs::rename(&trashed_sc, &orig_sidecar);
        }
    }
    let _ = fs::remove_dir_all(&trash_dir);

    let mut db = load_library_impl(workspace_path)?;
    if !db.assets.iter().any(|a| a.id == record.id) {
        db.assets.insert(0, record.clone());
        db.updated_at = current_timestamp_iso();
        save_library_impl(workspace_path, &db)?;
    }

    Ok(record)
}

/// Opens Windows Explorer highlighting the file (`/select,`), or opening folder
pub fn open_in_explorer(target_path_str: &str) -> Result<(), String> {
    let target = Path::new(target_path_str);
    if !target.exists() {
        return Err(format!("Файл или папка не существует: {target_path_str}"));
    }

    #[cfg(target_os = "windows")]
    {
        if target.is_file() {
            // Highlight specific file in explorer without internal escaped quotes
            std::process::Command::new("explorer")
                .arg(format!("/select,{}", target.to_string_lossy()))
                .creation_flags(CREATE_NO_WINDOW)
                .spawn()
                .map_err(|e| format!("Не удалось открыть Проводник: {e}"))?;
        } else {
            std::process::Command::new("explorer")
                .arg(target.to_string_lossy().to_string())
                .creation_flags(CREATE_NO_WINDOW)
                .spawn()
                .map_err(|e| format!("Не удалось открыть Проводник: {e}"))?;
        }
        Ok(())
    }

    #[cfg(not(target_os = "windows"))]
    {
        let cmd = if cfg!(target_os = "macos") { "open" } else { "xdg-open" };
        std::process::Command::new(cmd)
            .arg(target_path_str)
            .spawn()
            .map_err(|e| format!("Не удалось открыть файловый менеджер: {e}"))?;
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn create_isolated_test_dir(name: &str) -> PathBuf {
        let dir = std::env::temp_dir().join(format!("xaxix_gallery_test_{}_{}", name, Uuid::new_v4()));
        let _ = fs::create_dir_all(&dir);
        dir
    }

    #[test]
    fn test_library_crud_lifecycle() {
        let ws = create_isolated_test_dir("crud");

        // 1. Initial state: empty library
        let initial = list_assets(&ws, None).expect("list empty");
        assert!(initial.is_empty());

        // 2. Register generated image
        let img_path = ws.join("test_img.png");
        let _ = fs::write(&img_path, b"dummy png");

        let registered = register_generated_image(
            &ws,
            "test_img.png",
            &img_path,
            AssetType::Image,
            Some("Красивая девушка киберпанк".to_string()),
            Some("Beautiful cyberpunk girl".to_string()),
            vec!["RealismSlider-v1.safetensors".to_string()],
            Some(42),
            1024,
            1024,
        )
        .expect("register image");

        assert_eq!(registered.filename, "test_img.png");
        assert_eq!(registered.asset_type, AssetType::Image);
        assert_eq!(registered.seed, Some(42));
        assert!(!registered.is_favorite);

        // 3. List contains the registered asset
        let list = list_assets(&ws, None).expect("list after insert");
        assert_eq!(list.len(), 1);
        assert_eq!(list[0].id, registered.id);

        // 4. Toggle favorite
        let is_fav = toggle_favorite(&ws, &registered.id).expect("toggle favorite");
        assert!(is_fav);
        let list_fav = list_assets(&ws, Some(AssetFilter { is_favorite: Some(true), ..Default::default() }))
            .expect("list fav");
        assert_eq!(list_fav.len(), 1);

        // Toggle back
        let is_fav_again = toggle_favorite(&ws, &registered.id).expect("toggle favorite back");
        assert!(!is_fav_again);

        // 5. Delete asset
        delete_asset(&ws, &registered.id).expect("delete asset");
        let list_after_del = list_assets(&ws, None).expect("list after delete");
        assert!(list_after_del.is_empty());
        assert!(!img_path.exists(), "physical file should be removed on delete");

        let _ = fs::remove_dir_all(&ws);
    }

    #[test]
    fn test_filter_and_search() {
        let ws = create_isolated_test_dir("filter");

        let img_record = AssetRecord {
            id: "id_1".to_string(),
            filename: "photo_model.png".to_string(),
            path: ws.join("photo_model.png").to_string_lossy().to_string(),
            asset_type: AssetType::Image,
            prompt_ru: Some("Портрет модели в студии".to_string()),
            prompt_en: Some("Studio portrait of a model".to_string()),
            loras: vec![],
            seed: Some(101),
            width: 1024,
            height: 1024,
            is_favorite: true,
            created_at: "2026-11-23T12:00:00Z".to_string(),
            duration: None,
            thumbnail_path: None,
            engine: None,
            has_alpha: false,
        };

        let cs_record = AssetRecord {
            id: "id_2".to_string(),
            filename: "sheet_turnaround.png".to_string(),
            path: ws.join("sheet_turnaround.png").to_string_lossy().to_string(),
            asset_type: AssetType::CharacterSheet,
            prompt_ru: Some("Карта персонажа 4 ракурса".to_string()),
            prompt_en: Some("Character sheet 4 views".to_string()),
            loras: vec![],
            seed: Some(202),
            width: 1792,
            height: 768,
            is_favorite: false,
            created_at: "2026-11-23T12:05:00Z".to_string(),
            duration: None,
            thumbnail_path: None,
            engine: None,
            has_alpha: false,
        };

        register_asset(&ws, img_record).unwrap();
        register_asset(&ws, cs_record).unwrap();

        // Filter by character_sheet
        let cs_list = list_assets(&ws, Some(AssetFilter {
            asset_type: Some("character_sheet".to_string()),
            ..Default::default()
        })).unwrap();
        assert_eq!(cs_list.len(), 1);
        assert_eq!(cs_list[0].id, "id_2");

        // Filter by favorites
        let fav_list = list_assets(&ws, Some(AssetFilter {
            is_favorite: Some(true),
            ..Default::default()
        })).unwrap();
        assert_eq!(fav_list.len(), 1);
        assert_eq!(fav_list[0].id, "id_1");

        // Filter by non-favorites (is_favorite: Some(false))
        let non_fav_list = list_assets(&ws, Some(AssetFilter {
            is_favorite: Some(false),
            ..Default::default()
        })).unwrap();
        assert_eq!(non_fav_list.len(), 1);
        assert_eq!(non_fav_list[0].id, "id_2");

        // Search by query (Russian)
        let search_ru = list_assets(&ws, Some(AssetFilter {
            search: Some("студии".to_string()),
            ..Default::default()
        })).unwrap();
        assert_eq!(search_ru.len(), 1);
        assert_eq!(search_ru[0].id, "id_1");

        // Search by query (English)
        let search_en = list_assets(&ws, Some(AssetFilter {
            search: Some("turnaround".to_string()),
            ..Default::default()
        })).unwrap();
        assert_eq!(search_en.len(), 1);
        assert_eq!(search_en[0].id, "id_2");

        let _ = fs::remove_dir_all(&ws);
    }

    #[test]
    fn test_import_asset() {
        let ws = create_isolated_test_dir("import");
        let external_file = ws.join("external_reference.png");

        // Create a minimal 8-byte PNG header + 16 bytes IHDR with 512x256 dimensions
        let png_data = vec![
            0x89, b'P', b'N', b'G', b'\r', b'\n', 0x1a, b'\n', // signature
            0x00, 0x00, 0x00, 0x0D, // IHDR chunk length 13
            b'I', b'H', b'D', b'R',
            0x00, 0x00, 0x02, 0x00, // width: 512
            0x00, 0x00, 0x01, 0x00, // height: 256
            0x08, 0x06, 0x00, 0x00, 0x00,
        ];
        let _ = fs::write(&external_file, &png_data);

        let imported = import_asset(&ws, &external_file.to_string_lossy()).expect("import asset");
        assert_eq!(imported.asset_type, AssetType::ImportedImage);
        assert_eq!(imported.width, 512);
        assert_eq!(imported.height, 256);
        assert!(imported.filename.starts_with("external_reference_"));
        assert!(Path::new(&imported.path).exists());

        // Verify it exists in library list
        let list = list_assets(&ws, Some(AssetFilter {
            asset_type: Some("imported_image".to_string()),
            ..Default::default()
        })).unwrap();
        assert_eq!(list.len(), 1);
        assert_eq!(list[0].id, imported.id);

        let _ = fs::remove_dir_all(&ws);
    }

    #[test]
    fn test_concurrent_registrations() {
        use std::sync::Arc;
        use std::thread;

        let ws = Arc::new(create_isolated_test_dir("concurrent"));
        let num_threads = 6;
        let per_thread = 4;
        let mut handles = Vec::new();

        for t_idx in 0..num_threads {
            let ws_clone = Arc::clone(&ws);
            handles.push(thread::spawn(move || {
                for i in 0..per_thread {
                    let asset_id = format!("t{t_idx}_item_{i}");
                    let rec = AssetRecord {
                        id: asset_id.clone(),
                        filename: format!("image_{asset_id}.png"),
                        path: ws_clone.join(format!("{asset_id}.png")).to_string_lossy().to_string(),
                        asset_type: AssetType::Image,
                        prompt_ru: None,
                        prompt_en: Some(format!("Prompt for {asset_id}")),
                        loras: vec![],
                        seed: Some(t_idx as i64 * 100 + i as i64),
                        width: 1024,
                        height: 1024,
                        is_favorite: i % 2 == 0,
                        created_at: current_timestamp_iso(),
                        duration: None,
                        thumbnail_path: None,
                        engine: None,
                        has_alpha: false,
                    };
                    register_asset(&ws_clone, rec).expect("concurrent registration must succeed");
                }
            }));
        }

        for handle in handles {
            handle.join().expect("thread join");
        }

        let all_assets = list_assets(&ws, None).expect("list all after concurrent insert");
        assert_eq!(all_assets.len(), num_threads * per_thread);

        // Verify favorites filter under concurrency
        let favs = list_assets(&ws, Some(AssetFilter {
            is_favorite: Some(true),
            ..Default::default()
        })).expect("list favorites");
        assert_eq!(favs.len(), (num_threads * per_thread) / 2);

        let non_favs = list_assets(&ws, Some(AssetFilter {
            is_favorite: Some(false),
            ..Default::default()
        })).expect("list non-favorites");
        assert_eq!(non_favs.len(), (num_threads * per_thread) / 2);

        let _ = fs::remove_dir_all(&*ws);
    }

    #[test]
    fn test_corruption_resilience() {
        let ws = create_isolated_test_dir("corruption");
        let cfg_dir = ws.join("config");
        fs::create_dir_all(&cfg_dir).unwrap();
        let lib_path = library_json_path(&ws);

        // Intentionally corrupted / malformed JSON
        fs::write(&lib_path, b"{\"schema_version\": 1, \"assets\": [corrupted json trailing").unwrap();

        // Calling load_library should cleanly recover with default DB instead of panicking or failing
        let recovered = load_library(&ws).expect("must recover cleanly from corruption");
        assert_eq!(recovered.assets.len(), 0);

        // Verify a .corrupted.<timestamp> backup file was created
        let entries = fs::read_dir(&cfg_dir).unwrap();
        let backup_exists = entries.filter_map(|e| e.ok()).any(|e| {
            e.file_name().to_string_lossy().contains("corrupted")
        });
        assert!(backup_exists, "a corrupted backup file must be created");

        // Verify subsequent operations work cleanly
        let rec = AssetRecord {
            id: "after_corruption".to_string(),
            filename: "clean.png".to_string(),
            path: ws.join("clean.png").to_string_lossy().to_string(),
            asset_type: AssetType::Image,
            prompt_ru: None,
            prompt_en: Some("Clean image".to_string()),
            loras: vec![],
            seed: Some(1),
            width: 512,
            height: 512,
            is_favorite: false,
            created_at: current_timestamp_iso(),
            duration: None,
            thumbnail_path: None,
            engine: None,
            has_alpha: false,
        };
        register_asset(&ws, rec).expect("register after corruption recovery");
        let list = list_assets(&ws, None).expect("list after recovery");
        assert_eq!(list.len(), 1);

        let _ = fs::remove_dir_all(&ws);
    }

    #[test]
    fn test_classify_asset_type_from_filename() {
        assert_eq!(
            classify_asset_type_from_filename("XAXiX_CharacterSheet_00001_.png"),
            AssetType::CharacterSheet
        );
        assert_eq!(
            classify_asset_type_from_filename("my_character_sheet_v2.png"),
            AssetType::CharacterSheet
        );
        assert_eq!(
            classify_asset_type_from_filename("turnaround_sheet.png"),
            AssetType::CharacterSheet
        );
        assert_eq!(
            classify_asset_type_from_filename("charactersheet.png"),
            AssetType::CharacterSheet
        );
        assert_eq!(
            classify_asset_type_from_filename("XAXiX_Image_00001_.png"),
            AssetType::Image
        );
        assert_eq!(
            classify_asset_type_from_filename("portrait_model.jpg"),
            AssetType::Image
        );
    }

    #[test]
    fn test_register_generated_image_with_full_metadata() {
        let ws = create_isolated_test_dir("metadata_full");
        let img_file = ws.join("sample_cs.png");
        let _ = fs::write(&img_file, b"test image data");

        let registered = register_generated_image(
            &ws,
            "XAXiX_CharacterSheet_00001_.png",
            &img_file,
            AssetType::CharacterSheet,
            Some("Русский промпт".to_string()),
            Some("English prompt".to_string()),
            vec![
                "Krea2_HMNSFW_AIO.safetensors".to_string(),
                "RealismSlider-v1.safetensors".to_string(),
            ],
            Some(987654),
            1792,
            768,
        )
        .expect("register asset with full metadata");

        assert_eq!(registered.asset_type, AssetType::CharacterSheet);
        assert_eq!(registered.prompt_ru.as_deref(), Some("Русский промпт"));
        assert_eq!(registered.prompt_en.as_deref(), Some("English prompt"));
        assert_eq!(registered.loras.len(), 2);
        assert_eq!(registered.seed, Some(987654));
        assert_eq!(registered.width, 1792);
        assert_eq!(registered.height, 768);

        // Verify it persists into library.json
        let list = list_assets(
            &ws,
            Some(AssetFilter {
                asset_type: Some("character_sheet".to_string()),
                ..Default::default()
            }),
        )
        .unwrap();
        assert_eq!(list.len(), 1);
        assert_eq!(list[0].id, registered.id);
        assert_eq!(list[0].seed, Some(987654));
        assert_eq!(list[0].prompt_ru.as_deref(), Some("Русский промпт"));

        let _ = fs::remove_dir_all(&ws);
    }

    #[test]
    fn test_classify_import_destination_all_media_types() {
        let ws = Path::new("G:/TestWorkspace");

        let (dest, a_type) = classify_import_destination("video.mp4", ws).unwrap();
        assert_eq!(dest, ws.join("outputs").join("videos"));
        assert_eq!(a_type, AssetType::Video);

        let (dest, a_type) = classify_import_destination("clip.WEBM", ws).unwrap();
        assert_eq!(dest, ws.join("outputs").join("videos"));
        assert_eq!(a_type, AssetType::Video);

        let (dest, a_type) = classify_import_destination("audio.wav", ws).unwrap();
        assert_eq!(dest, ws.join("outputs").join("audio"));
        assert_eq!(a_type, AssetType::Audio);

        let (dest, a_type) = classify_import_destination("voice.mp3", ws).unwrap();
        assert_eq!(dest, ws.join("outputs").join("audio"));
        assert_eq!(a_type, AssetType::Audio);

        let (dest, a_type) = classify_import_destination("photo.png", ws).unwrap();
        assert_eq!(dest, ws.join("outputs").join("imports"));
        assert_eq!(a_type, AssetType::ImportedImage);

        let err = classify_import_destination("bad.exe", ws).unwrap_err();
        assert!(err.contains("Неподдерживаемый формат файла"));
    }

    #[test]
    fn test_register_generated_video_persists() {
        let ws = create_isolated_test_dir("video_reg");
        let v_path = ws.join("sample.mp4");
        let _ = fs::write(&v_path, b"dummy video");

        let params = serde_json::json!({
            "width": 1280,
            "height": 720,
            "loras": ["turbo_v4.safetensors"]
        });

        let registered = register_generated_video(
            &ws,
            v_path.to_str().unwrap(),
            "Тестовое видео",
            "Test video",
            Some(42),
            Some(5.0),
            Some("outputs/images/sample_thumb.png".to_string()),
            Some(params),
        ).unwrap();

        assert_eq!(registered.asset_type, AssetType::Video);
        assert_eq!(registered.duration, Some(5.0));
        assert_eq!(registered.thumbnail_path.as_deref(), Some("outputs/images/sample_thumb.png"));
        assert_eq!(registered.width, 1280);
        assert_eq!(registered.height, 720);

        let list = list_assets(&ws, Some(AssetFilter {
            asset_type: Some("video".to_string()),
            ..Default::default()
        })).unwrap();
        assert_eq!(list.len(), 1);
        assert_eq!(list[0].id, registered.id);

        let _ = fs::remove_dir_all(&ws);
    }

    #[test]
    fn test_generation_sidecar_write_roundtrip_and_cleanup_on_delete() {
        let ws = create_isolated_test_dir("sidecar_cfg");
        let img_dir = images_output_dir(&ws);
        fs::create_dir_all(&img_dir).unwrap();
        let img_path = img_dir.join("XAXiX_Klein9B_Txt2Img_00099_.png");
        fs::write(&img_path, b"fake_png_bytes").unwrap();

        let cfg = GenerationSidecarConfig {
            schema_version: 1,
            app_version: "0.0.98-beta".to_string(),
            created_at: "2026-12-04T17:30:00Z".to_string(),
            generation_time_sec: Some(14.3),
            filename: "XAXiX_Klein9B_Txt2Img_00099_.png".to_string(),
            file_path: img_path.to_string_lossy().to_string(),
            asset_type: "image".to_string(),
            mode: Some("txt2img".to_string()),
            user_prompt: Some("Статичная камера, портрет девушки".to_string()),
            prompt_ru: Some("Портрет девушки".to_string()),
            prompt_en: Some("Portrait of a woman".to_string()),
            negative_prompt: Some("blurry".to_string()),
            model: Some("flux-2-klein-9b.gguf".to_string()),
            image_engine: Some("flux2_klein_9b".to_string()),
            seed: Some(123456789),
            steps: Some(6),
            cfg: Some(1.0),
            sampler: Some("euler".to_string()),
            scheduler: Some("simple".to_string()),
            width: 1344,
            height: 768,
            draft_mode: Some(false),
            hires_fix: Some(true),
            hires_upscale_mode: Some("nomos".to_string()),
            loras: vec![SidecarLoraEntry {
                filename: "klein_snofs_v1_4.safetensors".to_string(),
                weight: 0.7,
            }],
            ..Default::default()
        };

        let sidecar_path = write_generation_sidecar(&img_path, &cfg).unwrap();
        assert_eq!(sidecar_path, img_dir.join("XAXiX_Klein9B_Txt2Img_00099_.json"));
        assert!(sidecar_path.is_file());

        let parsed: GenerationSidecarConfig =
            serde_json::from_str(&fs::read_to_string(&sidecar_path).unwrap()).unwrap();
        assert_eq!(parsed.user_prompt.as_deref(), Some("Статичная камера, портрет девушки"));
        assert_eq!(parsed.generation_time_sec, Some(14.3));
        assert_eq!(parsed.seed, Some(123456789));
        assert_eq!(parsed.loras.len(), 1);
        assert_eq!(parsed.loras[0].filename, "klein_snofs_v1_4.safetensors");
        assert!((parsed.loras[0].weight - 0.7).abs() < 1e-6);

        let _ = fs::remove_dir_all(&ws);
    }

    #[test]
    fn test_build_extract_last_frame_command_structure() {
        let v = Path::new("test.mp4");
        let o = Path::new("frame.png");
        let cmd = build_extract_last_frame_command(v, o);
        assert_eq!(cmd.get_program(), "ffmpeg");
        let args: Vec<String> = cmd.get_args().map(|s| s.to_string_lossy().to_string()).collect();
        assert!(args.contains(&"-sseof".to_string()));
        assert!(args.contains(&"-1".to_string()));
        assert!(args.contains(&"-update".to_string()));
        assert!(args.contains(&"1".to_string()));
    }

    #[test]
    fn test_png_embedded_xaxix_metadata_roundtrip_and_fallback() {
        let ws = create_isolated_test_dir("png_embed_meta");
        let img_dir = images_output_dir(&ws);
        fs::create_dir_all(&img_dir).unwrap();
        let png_path = img_dir.join("XAXiX_Klein9B_Txt2Img_00999_.png");

        // Minimal valid 1x1 PNG
        let tiny_png: &[u8] = &[
            0x89, 0x50, 0x4e, 0x47, 0x0d, 0x0a, 0x1a, 0x0a, 0x00, 0x00, 0x00, 0x0d, 0x49, 0x48,
            0x44, 0x52, 0x00, 0x00, 0x00, 0x01, 0x00, 0x00, 0x00, 0x01, 0x08, 0x02, 0x00, 0x00,
            0x00, 0x90, 0x77, 0x53, 0xde, 0x00, 0x00, 0x00, 0x0c, 0x49, 0x44, 0x41, 0x54, 0x08,
            0xd7, 0x63, 0xf8, 0xcf, 0xc0, 0x00, 0x00, 0x03, 0x01, 0x01, 0x00, 0x18, 0xdd, 0x8d,
            0xb0, 0x00, 0x00, 0x00, 0x00, 0x49, 0x45, 0x4e, 0x44, 0xae, 0x42, 0x60, 0x82,
        ];
        fs::write(&png_path, tiny_png).unwrap();

        let cfg = GenerationSidecarConfig {
            schema_version: 1,
            app_version: "0.1.1-beta".to_string(),
            created_at: "2026-12-07T19:50:00Z".to_string(),
            generation_time_sec: Some(34.8),
            filename: "XAXiX_Klein9B_Txt2Img_00999_.png".to_string(),
            file_path: png_path.to_string_lossy().to_string(),
            asset_type: "image".to_string(),
            mode: Some("txt2img".to_string()),
            user_prompt: Some("Кириллический тест с ёжиком и часами".to_string()),
            prompt_ru: Some("Перевод на русском языке".to_string()),
            prompt_en: Some("Candid photograph test".to_string()),
            negative_prompt: Some("extra limbs".to_string()),
            model: Some("flux-2-klein-9b-Q8_0.gguf".to_string()),
            image_engine: Some("flux2_klein_9b".to_string()),
            seed: Some(424242),
            steps: Some(6),
            cfg: Some(1.0),
            sampler: Some("euler".to_string()),
            scheduler: Some("beta".to_string()),
            nag_strength: Some("normal".to_string()),
            width: 896,
            height: 1344,
            draft_mode: Some(false),
            hires_fix: Some(false),
            loras: vec![SidecarLoraEntry {
                filename: "klein_snofs_v1_4.safetensors".to_string(),
                weight: 0.6,
            }],
            ..Default::default()
        };

        embed_png_xaxix_metadata(&png_path, &cfg).unwrap();
        // No sidecar .json file must be created
        assert!(!sidecar_json_path(&png_path).exists());

        // Reading via read_generation_sidecar must recover full UTF-8 metadata from PNG
        let loaded = read_generation_sidecar(&png_path).expect("must read embedded PNG metadata");
        assert_eq!(loaded.user_prompt.as_deref(), Some("Кириллический тест с ёжиком и часами"));
        assert_eq!(loaded.seed, Some(424242));
        assert_eq!(loaded.loras.len(), 1);
        assert_eq!(read_image_dimensions(&png_path), (1, 1));

        // Re-embedding with updated seed must replace chunk cleanly (idempotent)
        let mut cfg2 = cfg.clone();
        cfg2.seed = Some(777777);
        embed_png_xaxix_metadata(&png_path, &cfg2).unwrap();
        let loaded2 = read_generation_sidecar(&png_path).expect("must read re-embedded PNG metadata");
        assert_eq!(loaded2.seed, Some(777777));

        // 2-way disk sync: newly dropped PNG with xaxix_metadata appears automatically in list_assets!
        let discovered = list_assets(&ws, None).expect("list with auto-discovery");
        assert_eq!(discovered.len(), 1);
        assert_eq!(discovered[0].filename, "XAXiX_Klein9B_Txt2Img_00999_.png");
        assert_eq!(discovered[0].seed, Some(777777));
        assert_eq!(discovered[0].prompt_en.as_deref(), Some("Candid photograph test"));
        assert_eq!(discovered[0].loras, vec!["klein_snofs_v1_4.safetensors".to_string()]);

        // Deleting the file directly via Explorer (fs::remove_file) automatically prunes it on next list_assets!
        fs::remove_file(&png_path).unwrap();
        let after_explorer_delete = list_assets(&ws, None).expect("list after explorer delete");
        assert!(
            after_explorer_delete.is_empty(),
            "Ghost entry must be pruned automatically when file is deleted in Explorer"
        );

        let _ = fs::remove_dir_all(&ws);
    }

    #[test]
    fn test_qwen21_sidecar_roundtrip_with_10_refs() {
        let ws = create_isolated_test_dir("qwen21_sidecar_10refs");
        let img_dir = images_output_dir(&ws);
        fs::create_dir_all(&img_dir).unwrap();
        let img_path = img_dir.join("XAXiX_Qwen21_Ref2Img_00001_.png");
        fs::write(&img_path, b"fake_png_bytes").unwrap();

        let refs: Vec<String> = (1..=10)
            .map(|i| format!("G:\\XAXiX_Workspace\\refs\\ref_{i}.png"))
            .collect();

        let cfg = GenerationSidecarConfig {
            schema_version: 1,
            app_version: "0.2.0-beta".to_string(),
            created_at: "2026-12-08T15:30:00Z".to_string(),
            generation_time_sec: Some(9.4),
            filename: "XAXiX_Qwen21_Ref2Img_00001_.png".to_string(),
            file_path: img_path.to_string_lossy().to_string(),
            asset_type: "image".to_string(),
            mode: Some("ref2img".to_string()),
            user_prompt: Some("Сцена с 10 референсами".to_string()),
            prompt_ru: Some("Сцена с 10 референсами".to_string()),
            prompt_en: Some("Combine <image1> through <image10> in cinematic studio light".to_string()),
            negative_prompt: Some("".to_string()),
            model: Some("qwen-image-2.1-step90000-INT8-ConvRot-comfy.safetensors".to_string()),
            image_engine: Some("qwen_21".to_string()),
            seed: Some(987654321),
            steps: Some(8),
            cfg: Some(1.0),
            sampler: Some("euler".to_string()),
            scheduler: Some("simple".to_string()),
            width: 1024,
            height: 1536,
            reference_images: refs.clone(),
            loras: vec![SidecarLoraEntry {
                filename: "qwen21_natural_skin_detail_v1.safetensors".to_string(),
                weight: 0.7,
            }],
            ..Default::default()
        };

        let sidecar_path = write_generation_sidecar(&img_path, &cfg).unwrap();
        assert!(sidecar_path.is_file());

        let parsed = read_generation_sidecar(&img_path).expect("must read qwen_21 sidecar");
        assert_eq!(parsed.image_engine.as_deref(), Some("qwen_21"));
        assert_eq!(parsed.mode.as_deref(), Some("ref2img"));
        assert_eq!(parsed.steps, Some(8));
        assert_eq!(parsed.reference_images.len(), 10);
        assert_eq!(parsed.reference_images, refs);
        assert_eq!(parsed.loras.len(), 1);
        assert_eq!(parsed.loras[0].filename, "qwen21_natural_skin_detail_v1.safetensors");

        let _ = fs::remove_dir_all(&ws);
    }

    #[test]
    fn test_ensure_image_thumbnail_creates_cached_384px_jpeg_and_cleans_on_delete() {
        let ws = std::env::temp_dir().join(format!(
            "xaxix_thumb_test_{}",
            std::time::SystemTime::now()
                .duration_since(std::time::UNIX_EPOCH)
                .unwrap_or_default()
                .as_nanos()
        ));
        let img_dir = images_output_dir(&ws);
        fs::create_dir_all(&img_dir).unwrap();
        let src_path = img_dir.join("big_art.png");

        // Create a synthetic 800x600 PNG
        let img_buf = image::RgbImage::from_fn(800, 600, |x, y| {
            image::Rgb([(x % 255) as u8, (y % 255) as u8, 128])
        });
        img_buf.save(&src_path).unwrap();

        let rec = register_generated_image_with_engine(
            &ws,
            "big_art.png",
            &src_path,
            AssetType::Image,
            Some("Тест".to_string()),
            Some("Test".to_string()),
            vec![],
            Some(1),
            800,
            600,
            Some("qwen_21".to_string()),
        )
        .unwrap();

        let thumb_str = rec.thumbnail_path.as_deref().expect("thumbnail must be generated");
        let thumb_path = Path::new(thumb_str);
        assert!(thumb_path.is_file());
        assert!(thumb_path.starts_with(thumbnails_output_dir(&ws)));

        // Verify thumbnail dimensions <= 384px
        let (tw, th) = read_image_dimensions(thumb_path);
        assert!(tw <= 384 && th <= 384 && tw > 0 && th > 0);

        // Cache hit returns identical path
        let second = ensure_image_thumbnail(&ws, &src_path).unwrap();
        assert_eq!(second, thumb_str);

        // Deleting asset removes cached thumbnail cleanly
        delete_asset(&ws, &rec.id).unwrap();
        assert!(!thumb_path.exists());

        let _ = fs::remove_dir_all(&ws);
    }

    #[test]
    fn test_save_clean_image_copy_strips_xaxix_metadata_and_accepts_ogg_import() {
        let ws = std::env::temp_dir().join(format!(
            "xaxix_clean_copy_{}",
            std::time::SystemTime::now()
                .duration_since(std::time::UNIX_EPOCH)
                .unwrap_or_default()
                .as_nanos()
        ));
        fs::create_dir_all(&ws).unwrap();

        // 1. Verify .ogg / .flac / .m4a / .opus audio classification
        for ext in ["ogg", "flac", "m4a", "opus"] {
            let (dir, atype) = classify_import_destination(&format!("voice.{ext}"), &ws).unwrap();
            assert_eq!(dir, audio_output_dir(&ws));
            assert_eq!(atype, AssetType::Audio);
        }

        // 2. Embed xaxix_metadata into a PNG, then save clean copy -> metadata must be stripped
        let src_png = ws.join("with_meta.png");
        let dst_png = ws.join("clean_out.png");
        let img_buf = image::RgbImage::from_fn(64, 48, |x, y| {
            image::Rgb([(x * 3) as u8, (y * 4) as u8, 99])
        });
        img_buf.save(&src_png).unwrap();

        let cfg = GenerationSidecarConfig {
            schema_version: 1,
            prompt_en: Some("secret prompt".to_string()),
            ..Default::default()
        };
        embed_png_xaxix_metadata(&src_png, &cfg).unwrap();
        assert!(read_png_xaxix_metadata(&src_png).is_some());

        save_clean_image_copy(&src_png, &dst_png).unwrap();
        assert!(dst_png.is_file());
        assert!(read_png_xaxix_metadata(&dst_png).is_none());
        assert_eq!(read_image_dimensions(&dst_png), (64, 48));

        let _ = fs::remove_dir_all(&ws);
    }

    #[test]
    fn test_sync_library_ignores_panels_subfolder_and_delete_removes_panels_dir() {
        let ws = std::env::temp_dir().join(format!(
            "xaxix_panels_gc_{}",
            std::time::SystemTime::now()
                .duration_since(std::time::UNIX_EPOCH)
                .unwrap_or_default()
                .as_nanos()
        ));
        let imgs_dir = images_output_dir(&ws);
        let panels_dir = imgs_dir.join("panels").join("XAXiX_Sheet_00001_");
        fs::create_dir_all(&panels_dir).unwrap();

        let sheet_path = imgs_dir.join("XAXiX_Sheet_00001_.png");
        let panel_path = panels_dir.join("01_face_front.png");
        let img_buf = image::RgbImage::from_fn(32, 32, |_, _| image::Rgb([120, 140, 160]));
        img_buf.save(&sheet_path).unwrap();
        img_buf.save(&panel_path).unwrap();

        let assets = list_assets(&ws, None).unwrap();
        assert_eq!(assets.len(), 1, "Panels subfolder must never be indexed in gallery");
        assert_eq!(assets[0].filename, "XAXiX_Sheet_00001_.png");

        delete_asset(&ws, &assets[0].id).unwrap();
        assert!(!sheet_path.exists());
        assert!(
            !panels_dir.exists(),
            "Deleting character sheet asset must clean up outputs/images/panels/<stem>/"
        );

        let _ = fs::remove_dir_all(&ws);
    }

    #[test]
    fn test_library_auto_backup_on_schema_migration_and_rotation() {
        let ws = create_isolated_test_dir("auto_backup");
        let mut db = LibraryDatabase::default();
        db.schema_version = 1;
        save_library(&ws, &db).unwrap();

        // Trigger 7 schema changes to verify MAX_LIBRARY_BACKUPS (5) rotation
        for v in 2..=8 {
            db.schema_version = v;
            save_library(&ws, &db).unwrap();
        }

        let bdir = library_backups_dir(&ws);
        let count = fs::read_dir(&bdir)
            .unwrap()
            .flatten()
            .filter(|e| e.file_name().to_string_lossy().starts_with("library_v"))
            .count();
        assert_eq!(count, MAX_LIBRARY_BACKUPS);
        let _ = fs::remove_dir_all(&ws);
    }

    #[test]
    fn test_library_recovers_from_latest_backup_when_corrupted() {
        let ws = create_isolated_test_dir("backup_restore");
        let mut db = LibraryDatabase::default();
        db.schema_version = 1;
        db.assets.push(AssetRecord {
            id: "keep_me".to_string(),
            filename: "keep.png".to_string(),
            path: ws.join("keep.png").to_string_lossy().to_string(),
            asset_type: AssetType::Image,
            prompt_ru: None,
            prompt_en: Some("Keep this".to_string()),
            loras: vec![],
            seed: Some(42),
            width: 512,
            height: 512,
            is_favorite: false,
            created_at: current_timestamp_iso(),
            duration: None,
            thumbnail_path: None,
            engine: None,
            has_alpha: false,
        });
        save_library(&ws, &db).unwrap();
        // Force a backup via schema bump
        let mut db_v2 = db.clone();
        db_v2.schema_version = 2;
        save_library(&ws, &db_v2).unwrap();

        // Corrupt main library.json
        fs::write(library_json_path(&ws), b"{broken json").unwrap();
        let restored = load_library(&ws).unwrap();
        assert_eq!(restored.assets.len(), 1);
        assert_eq!(restored.assets[0].id, "keep_me");
        let _ = fs::remove_dir_all(&ws);
    }
}
