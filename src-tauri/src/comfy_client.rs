use std::collections::HashMap;
use std::path::{Path, PathBuf};
use std::sync::atomic::Ordering;
use std::time::Duration;

use base64::prelude::*;
use futures_util::StreamExt;
use reqwest::multipart::{Form, Part};
use serde::{Deserialize, Serialize};
use serde_json::{json, Value};
use tauri::{AppHandle, Emitter, Manager};
use tokio_tungstenite::connect_async;
use tokio_tungstenite::tungstenite::Message;

use crate::llama::LlamaManager;
use crate::process_manager::ProcessRegistry;

pub const DEFAULT_COMFY_URL: &str = "http://127.0.0.1:8188";
pub const DEFAULT_COMFY_WS_URL: &str = "ws://127.0.0.1:8188/ws";

/// Output image reference returned by ComfyUI
#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
pub struct ComfyOutputImage {
    pub filename: String,
    #[serde(default)]
    pub subfolder: String,
    #[serde(default = "default_image_type")]
    pub r#type: String,
    #[serde(default)]
    pub format: Option<String>,
}

fn default_image_type() -> String {
    "output".to_string()
}

/// Response returned by POST /prompt
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct PromptResponse {
    pub prompt_id: String,
    pub number: Option<i64>,
    pub node_errors: Option<Value>,
}

/// Response returned by POST /upload/image
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct UploadImageResponse {
    pub name: String,
    #[serde(default)]
    pub subfolder: String,
    #[serde(default)]
    pub r#type: String,
}

/// Structure of execution history items returned by GET /history/{prompt_id}
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ComfyHistoryStatus {
    pub status_str: Option<String>,
    pub completed: Option<bool>,
    pub messages: Option<Vec<Value>>,
}

#[derive(Debug, Clone, Serialize, Deserialize, Default)]
pub struct ComfyHistoryOutput {
    #[serde(default)]
    pub images: Option<Vec<ComfyOutputImage>>,
    #[serde(default)]
    pub gifs: Option<Vec<ComfyOutputImage>>,
    #[serde(default)]
    pub videos: Option<Vec<ComfyOutputImage>>,
}

impl ComfyHistoryOutput {
    pub fn all_items(&self) -> Vec<ComfyOutputImage> {
        let mut items = Vec::new();
        if let Some(ref list) = self.images {
            items.extend(list.clone());
        }
        if let Some(ref list) = self.gifs {
            items.extend(list.clone());
        }
        if let Some(ref list) = self.videos {
            items.extend(list.clone());
        }
        items
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ComfyHistoryItem {
    pub prompt: Option<Value>,
    pub outputs: Option<HashMap<String, ComfyHistoryOutput>>,
    pub status: Option<ComfyHistoryStatus>,
}

/// Progress event emitted to the frontend
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ComfyProgressPayload {
    pub job_id: String,
    pub prompt_id: String,
    pub node: Option<String>,
    pub step: u32,
    pub total_steps: u32,
    pub phase: String,
    pub percent: f32,
    pub preview: Option<String>,
}

/// Completion event emitted to the frontend
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ComfyCompletePayload {
    pub job_id: String,
    pub prompt_id: String,
    pub output_filename: Option<String>,
    pub output_path: Option<String>,
    #[serde(default)]
    pub asset_id: Option<String>,
    pub images: Vec<ComfyOutputImage>,
}

/// Error event emitted to the frontend
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ComfyErrorPayload {
    pub job_id: String,
    pub prompt_id: String,
    pub error: String,
}

/// ComfyUI HTTP and WebSocket API Client
#[derive(Clone)]
pub struct ComfyClient {
    pub base_url: String,
    pub client: reqwest::Client,
}

impl Default for ComfyClient {
    fn default() -> Self {
        Self::new(None)
    }
}

impl ComfyClient {
    pub fn new(base_url: Option<&str>) -> Self {
        let base = base_url.unwrap_or(DEFAULT_COMFY_URL).trim_end_matches('/');
        let client = reqwest::Client::builder()
            .timeout(Duration::from_secs(120))
            .build()
            .unwrap_or_default();

        Self {
            base_url: base.to_string(),
            client,
        }
    }

    /// Check if ComfyUI HTTP server is responsive
    pub async fn is_server_available(&self) -> bool {
        let url = format!("{}/system_stats", self.base_url);
        match self.client.get(&url).timeout(Duration::from_millis(1500)).send().await {
            Ok(resp) => resp.status().is_success(),
            Err(_) => false,
        }
    }

    /// Retry checking if ComfyUI HTTP server is responsive (tolerates brief GC/model-unload pauses).
    pub async fn wait_until_available(&self, max_attempts: u32, delay_ms: u64) -> bool {
        let attempts = max_attempts.max(1);
        let url = format!("{}/system_stats", self.base_url);
        for attempt in 0..attempts {
            if let Ok(resp) = self
                .client
                .get(&url)
                .timeout(Duration::from_millis(3000))
                .send()
                .await
            {
                if resp.status().is_success() {
                    return true;
                }
            }
            if attempt + 1 < attempts {
                tokio::time::sleep(Duration::from_millis(delay_ms)).await;
            }
        }
        false
    }

    /// Best-effort `POST /history {"clear": true}` so long batches don't accumulate history in RAM.
    pub async fn clear_history(&self) {
        let url = format!("{}/history", self.base_url);
        let _ = self
            .client
            .post(&url)
            .timeout(Duration::from_secs(4))
            .json(&json!({ "clear": true }))
            .send()
            .await;
    }

    /// POST /prompt: submit workflow JSON graph with a client_id
    pub async fn queue_prompt(
        &self,
        client_id: &str,
        graph: Value,
    ) -> Result<PromptResponse, String> {
        let url = format!("{}/prompt", self.base_url);
        let payload = json!({
            "prompt": graph,
            "client_id": client_id,
        });

        let resp = self
            .client
            .post(&url)
            .json(&payload)
            .send()
            .await
            .map_err(|e| format!("Failed to send prompt to ComfyUI: {e}"))?;

        if !resp.status().is_success() {
            let status = resp.status();
            let text = resp.text().await.unwrap_or_default();
            return Err(format_comfy_prompt_error(status.as_u16(), &text));
        }

        let body: PromptResponse = resp
            .json()
            .await
            .map_err(|e| format!("Failed to parse ComfyUI prompt response: {e}"))?;

        Ok(body)
    }

    /// POST /upload/image: upload image bytes via multipart/form-data
    pub async fn upload_image(
        &self,
        filename: &str,
        image_bytes: Vec<u8>,
        mime_type: Option<&str>,
        subfolder: Option<&str>,
    ) -> Result<UploadImageResponse, String> {
        let url = format!("{}/upload/image", self.base_url);
        let mime = mime_type.unwrap_or("image/png");

        let part = Part::bytes(image_bytes)
            .file_name(filename.to_string())
            .mime_str(mime)
            .map_err(|e| format!("Invalid mime type {mime}: {e}"))?;

        let form = Form::new()
            .part("image", part)
            .text("overwrite", "true")
            .text("subfolder", subfolder.unwrap_or("").to_string())
            .text("type", "input");

        let resp = self
            .client
            .post(&url)
            .multipart(form)
            .send()
            .await
            .map_err(|e| format!("Failed to upload image to ComfyUI: {e}"))?;

        if !resp.status().is_success() {
            let status = resp.status();
            let text = resp.text().await.unwrap_or_default();
            return Err(format!("ComfyUI upload error {status}: {text}"));
        }

        let body: UploadImageResponse = resp
            .json()
            .await
            .map_err(|e| format!("Failed to parse upload response: {e}"))?;

        Ok(body)
    }

    /// POST /interrupt: interrupt current generation queue
    pub async fn interrupt(&self) -> Result<(), String> {
        let url = format!("{}/interrupt", self.base_url);
        let resp = self
            .client
            .post(&url)
            .send()
            .await
            .map_err(|e| format!("Failed to send interrupt to ComfyUI: {e}"))?;

        if !resp.status().is_success() {
            let status = resp.status();
            let text = resp.text().await.unwrap_or_default();
            return Err(format!("ComfyUI interrupt error {status}: {text}"));
        }

        Ok(())
    }

    /// GET /history/{prompt_id}: fetch execution history and output filenames
    pub async fn get_history(
        &self,
        prompt_id: &str,
    ) -> Result<Option<ComfyHistoryItem>, String> {
        let url = format!("{}/history/{prompt_id}", self.base_url);
        let resp = self
            .client
            .get(&url)
            .send()
            .await
            .map_err(|e| format!("Failed to fetch history from ComfyUI: {e}"))?;

        if !resp.status().is_success() {
            return Ok(None);
        }

        let history_map: HashMap<String, ComfyHistoryItem> = resp
            .json()
            .await
            .map_err(|e| format!("Failed to parse history JSON: {e}"))?;

        Ok(history_map.get(prompt_id).cloned())
    }

    /// GET /view: download image bytes by filename and subfolder/type
    pub async fn view_image(
        &self,
        filename: &str,
        subfolder: Option<&str>,
        image_type: Option<&str>,
    ) -> Result<Vec<u8>, String> {
        let url = format!("{}/view", self.base_url);
        let mut query = vec![("filename", filename)];
        let sub = subfolder.unwrap_or("");
        if !sub.is_empty() {
            query.push(("subfolder", sub));
        }
        let itype = image_type.unwrap_or("output");
        query.push(("type", itype));

        let resp = self
            .client
            .get(&url)
            .query(&query)
            .send()
            .await
            .map_err(|e| format!("Failed to download image from ComfyUI: {e}"))?;

        if !resp.status().is_success() {
            let status = resp.status();
            return Err(format!("ComfyUI /view returned status {status} for {filename}"));
        }

        let bytes = resp
            .bytes()
            .await
            .map_err(|e| format!("Failed to read image bytes: {e}"))?;

        Ok(bytes.to_vec())
    }

    /// Helper to download and save an output image to the destination path
    pub async fn save_output_image(
        &self,
        output_image: &ComfyOutputImage,
        dest_path: &Path,
    ) -> Result<(), String> {
        let bytes = self
            .view_image(
                &output_image.filename,
                Some(&output_image.subfolder),
                Some(&output_image.r#type),
            )
            .await?;

        if let Some(parent) = dest_path.parent() {
            std::fs::create_dir_all(parent)
                .map_err(|e| format!("Failed to create destination dir: {e}"))?;
        }

        std::fs::write(dest_path, bytes)
            .map_err(|e| format!("Failed to save output image to {:?}: {e}", dest_path))?;

        Ok(())
    }
}

/// Formats ComfyUI `/prompt` HTTP error JSON (`error.message` + `node_errors`) into a concise,
/// human-readable string so missing nodes/models immediately stand out in UI & diagnostics.
pub fn format_comfy_prompt_error(status: u16, body: &str) -> String {
    if let Ok(val) = serde_json::from_str::<Value>(body) {
        let mut parts: Vec<String> = Vec::new();
        if let Some(err_msg) = val
            .get("error")
            .and_then(|e| e.get("message"))
            .and_then(|m| m.as_str())
            .filter(|s| !s.trim().is_empty())
        {
            parts.push(err_msg.trim().to_string());
        }
        if let Some(details) = val
            .get("error")
            .and_then(|e| e.get("details"))
            .and_then(|m| m.as_str())
            .filter(|s| !s.trim().is_empty())
        {
            parts.push(details.trim().to_string());
        }
        if let Some(node_errs) = val.get("node_errors").and_then(|v| v.as_object()) {
            let mut node_summaries: Vec<String> = Vec::new();
            for (node_id, info) in node_errs.iter().take(4) {
                let class_type = info
                    .get("class_type")
                    .and_then(|c| c.as_str())
                    .unwrap_or("node");
                let first_msg = info
                    .get("errors")
                    .and_then(|arr| arr.as_array())
                    .and_then(|arr| arr.first())
                    .and_then(|e| {
                        let msg = e.get("message").and_then(|v| v.as_str()).unwrap_or("");
                        let det = e.get("details").and_then(|v| v.as_str()).unwrap_or("");
                        if !det.is_empty() && !msg.is_empty() {
                            Some(format!("{msg} ({det})"))
                        } else if !msg.is_empty() {
                            Some(msg.to_string())
                        } else if !det.is_empty() {
                            Some(det.to_string())
                        } else {
                            None
                        }
                    })
                    .unwrap_or_else(|| "validation error".to_string());
                node_summaries.push(format!("#{node_id} {class_type}: {first_msg}"));
            }
            if !node_summaries.is_empty() {
                parts.push(node_summaries.join("; "));
            }
        }
        if !parts.is_empty() {
            return format!("ComfyUI error {status}: {}", parts.join(" — "));
        }
    }
    let trimmed = body.trim();
    if trimmed.is_empty() {
        format!("ComfyUI returned error {status}")
    } else {
        format!("ComfyUI returned error {status}: {trimmed}")
    }
}

/// Free GPU VRAM before starting ComfyUI generation by unloading llama.cpp
pub async fn prepare_for_generation(
    app: &AppHandle,
    processes: &ProcessRegistry,
    llama: &LlamaManager,
) -> Result<(), String> {
    if llama.is_running.load(Ordering::SeqCst) {
        println!("[VRAM Safety] Unloading llama.cpp before ComfyUI generation...");
        let _ = llama.stop(processes, app.clone())?;
        // Allow GPU driver ~200ms to reclaim VRAM
        tokio::time::sleep(Duration::from_millis(200)).await;
    }
    Ok(())
}

/// Convenience wrapper for prepare_for_generation using AppHandle's state
pub async fn prepare_for_generation_from_app(app: &AppHandle) -> Result<(), String> {
    if let Some(state) = app.try_state::<crate::app_state::AppState>() {
        prepare_for_generation(app, &state.processes, &state.llama).await
    } else {
        Ok(())
    }
}

static LAST_COMFY_ENGINE_KEY: std::sync::OnceLock<std::sync::Mutex<String>> =
    std::sync::OnceLock::new();

/// Calls ComfyUI `POST /free` (`free_memory: true`, optional `unload_models`) and on Windows trims
/// the ComfyUI process working set when unloading models to release pinned/cached RAM.
pub async fn free_comfy_memory(app: Option<&AppHandle>, comfy_port: u16, unload_models: bool) {
    let client = reqwest::Client::builder()
        .timeout(Duration::from_secs(4))
        .build()
        .unwrap_or_default();
    let _ = client
        .post(format!("http://127.0.0.1:{comfy_port}/free"))
        .json(&serde_json::json!({
            "unload_models": unload_models,
            "free_memory": true
        }))
        .send()
        .await;
    if unload_models {
        tokio::time::sleep(Duration::from_millis(200)).await;
        if let Some(app_handle) = app {
            if let Some(state) = app_handle.try_state::<crate::app_state::AppState>() {
                if let Ok(pid_guard) = state.comfy.process_pid.lock() {
                    if let Some(pid) = *pid_guard {
                        let _ = crate::process_manager::trim_process_working_set(pid);
                    }
                }
            }
        }
    }
}

/// When switching between heavy model families (e.g. Qwen 2.1 ↔ FLUX Klein ↔ MOSS ↔ MiniMax H3),
/// proactively calls ComfyUI `/free` (`unload_models + free_memory`) and trims the ComfyUI
/// process working set on Windows (`EmptyWorkingSet`) to prevent RAM/pagefile exhaustion on 16–32 GB systems.
pub async fn free_comfy_if_engine_switched(app: &AppHandle, engine_key: &str) {
    let key = engine_key.trim().to_ascii_lowercase();
    if key.is_empty() {
        return;
    }
    let lock_cell = LAST_COMFY_ENGINE_KEY.get_or_init(|| std::sync::Mutex::new(String::new()));
    let prev = {
        let Ok(mut guard) = lock_cell.lock() else {
            return;
        };
        let old = guard.clone();
        *guard = key.clone();
        old
    };
    if prev.is_empty() || prev == key {
        return;
    }

    let client = reqwest::Client::builder()
        .timeout(Duration::from_secs(4))
        .build()
        .unwrap_or_default();
    let _ = client
        .post("http://127.0.0.1:8188/free")
        .json(&serde_json::json!({
            "unload_models": true,
            "free_memory": true
        }))
        .send()
        .await;
    tokio::time::sleep(Duration::from_millis(250)).await;

    let mut trimmed = false;
    if let Some(state) = app.try_state::<crate::app_state::AppState>() {
        if let Ok(pid_guard) = state.comfy.process_pid.lock() {
            if let Some(pid) = *pid_guard {
                trimmed = crate::process_manager::trim_process_working_set(pid);
            }
        }
    }
    crate::logger::AppLogger::info(
        "system",
        &format!(
            "[RAM/VRAM] Смена движка ({prev} → {key}): модели выгружены{}",
            if trimmed { ", RAM сжата (EmptyWorkingSet)." } else { "." }
        ),
    );
}

/// Parse binary preview frames sent by ComfyUI
/// Byte 0..4: Event type (1 = PREVIEW_IMAGE)
/// Byte 4..8: Format (1 = JPEG, 2 = PNG)
/// Byte 8..: Binary image data
pub(crate) fn parse_binary_preview(bytes: &[u8]) -> Option<String> {
    if bytes.len() <= 8 {
        return None;
    }

    let event_type = u32::from_be_bytes([bytes[0], bytes[1], bytes[2], bytes[3]]);
    let image_format = u32::from_be_bytes([bytes[4], bytes[5], bytes[6], bytes[7]]);

    if event_type != 1 {
        return None;
    }

    let mime = if image_format == 2 {
        "image/png"
    } else {
        "image/jpeg"
    };

    let encoded = BASE64_STANDARD.encode(&bytes[8..]);
    Some(format!("data:{mime};base64,{encoded}"))
}

/// Extracts a poster thumbnail from a video file using ffmpeg with CREATE_NO_WINDOW
pub fn extract_video_poster_with_bin(
    ffmpeg_bin: &Path,
    video_path: &Path,
    poster_path: &Path,
) -> Result<(), String> {
    let mut cmd = std::process::Command::new(ffmpeg_bin);
    cmd.args([
        "-y",
        "-ss",
        "00:00:00.500",
        "-i",
        video_path.to_str().unwrap_or_default(),
        "-vframes",
        "1",
        "-q:v",
        "2",
        poster_path.to_str().unwrap_or_default(),
    ]);

    #[cfg(target_os = "windows")]
    {
        use std::os::windows::process::CommandExt;
        const CREATE_NO_WINDOW: u32 = 0x08000000;
        cmd.creation_flags(CREATE_NO_WINDOW);
    }

    let status = cmd
        .status()
        .map_err(|e| format!("FFmpeg execution error: {e}"))?;
    if !status.success() {
        return Err(format!("FFmpeg exited with error status: {status}"));
    }
    Ok(())
}

pub fn extract_video_poster(video_path: &Path, poster_path: &Path) -> Result<(), String> {
    extract_video_poster_with_bin(Path::new("ffmpeg"), video_path, poster_path)
}

/// Metadata preserved across generation requests and recorded into the library
#[derive(Debug, Clone, Default)]
pub struct GenerationMetadata {
    pub prompt_ru: Option<String>,
    pub prompt_en: Option<String>,
    pub loras: Vec<String>,
    pub seed: Option<i64>,
    pub asset_type: Option<crate::gallery::AssetType>,
    pub duration: Option<f64>,
    pub width: Option<u32>,
    pub height: Option<u32>,
    pub engine: Option<String>,
    pub sidecar: Option<crate::gallery::GenerationSidecarConfig>,
    pub expected_panels: Vec<crate::character_sheet::ExpectedPanelMeta>,
    pub soften_body_faces: bool,
    pub body_face_blur_rects: Vec<(u32, u32, u32, u32)>,
    pub panel_node_labels: HashMap<String, String>,
    pub edit_bubble_source_path: Option<String>,
    pub edit_bubble_text_mode: Option<String>,
    pub apply_watermark: bool,
    pub transparent_bg: bool,
}

/// Определяет реальный цвет студийного фона по медиане краевых пикселей панели
/// (работает одинаково точно и для белого `#FFFFFF`, и для нейтрального серого `#D4D4D4`).
fn sample_border_bg_color(img: &image::RgbaImage) -> [u8; 3] {
    let w = img.width();
    let h = img.height();
    if w < 4 || h < 4 {
        return [255, 255, 255];
    }
    let mut rs = Vec::with_capacity(256);
    let mut gs = Vec::with_capacity(256);
    let mut bs = Vec::with_capacity(256);
    let step_y = (h / 48).max(1);
    for y in (0..h).step_by(step_y as usize) {
        for x in [0, 1, w - 2, w - 1] {
            let p = img.get_pixel(x, y);
            if p[3] >= 200 {
                rs.push(p[0]);
                gs.push(p[1]);
                bs.push(p[2]);
            }
        }
    }
    if rs.is_empty() {
        return [255, 255, 255];
    }
    rs.sort_unstable();
    gs.sort_unstable();
    bs.sort_unstable();
    let mid = rs.len() / 2;
    [rs[mid], gs[mid], bs[mid]]
}

#[inline]
fn is_fg_pixel_against_bg(px: &image::Rgba<u8>, bg: [u8; 3]) -> bool {
    if px[3] < 20 {
        return false;
    }
    let dr = (px[0] as i32 - bg[0] as i32).abs();
    let dg = (px[1] as i32 - bg[1] as i32).abs();
    let db = (px[2] as i32 - bg[2] as i32).abs();
    dr.max(dg).max(db) >= 18 || (dr + dg + db) >= 32
}

fn measure_fg_rows(img: &image::RgbaImage, bg: [u8; 3]) -> Vec<(u32, u32, u32)> {
    let w = img.width();
    let h = img.height();
    let min_row_fg = (w / 100).max(2);
    let mut rows = Vec::with_capacity(h as usize);
    for y in 0..h {
        let mut min_x = u32::MAX;
        let mut max_x = 0u32;
        let mut cnt = 0u32;
        for x in 0..w {
            if is_fg_pixel_against_bg(img.get_pixel(x, y), bg) {
                min_x = min_x.min(x);
                max_x = max_x.max(x);
                cnt += 1;
            }
        }
        if cnt >= min_row_fg && max_x >= min_x {
            rows.push((min_x, max_x, max_x - min_x + 1));
        } else {
            rows.push((0, 0, 0));
        }
    }
    rows
}

fn smoothed_row_widths(rows: &[(u32, u32, u32)]) -> Vec<u32> {
    let n = rows.len();
    let mut out = vec![0u32; n];
    for y in 0..n {
        if rows[y].2 == 0 {
            continue;
        }
        let mut sum = 0u64;
        let mut cnt = 0u64;
        let y0 = y.saturating_sub(2);
        let y1 = (y + 2).min(n - 1);
        for k in y0..=y1 {
            if rows[k].2 > 0 {
                sum += rows[k].2 as u64;
                cnt += 1;
            }
        }
        if cnt > 0 {
            out[y] = (sum / cnt) as u32;
        }
    }
    out
}

/// Детектирует голову, подбородок/бороду или выступающую шею/затылок в верхней части панели `outfit_4`
/// по резкому расширению силуэта на линии воротника/плеч (`collar_ratio * w_max_upper`)
/// и маскирует всё выше воротника точным цветом фона панели `bg` (без прямоугольных стыков).
pub fn enforce_outfit4_headless_cut(
    img: &image::RgbaImage,
    is_side: bool,
    sibling_cut_frac_hint: Option<f32>,
) -> (image::RgbaImage, Option<f32>) {
    let w = img.width();
    let h = img.height();
    if w < 32 || h < 64 {
        return (img.clone(), None);
    }

    let bg = sample_border_bg_color(img);
    let rows = measure_fg_rows(img, bg);
    let smooth_w = smoothed_row_widths(&rows);
    let Some(fg_top) = rows.iter().position(|r| r.2 > 0) else {
        return (img.clone(), None);
    };
    let Some(fg_bottom) = rows.iter().rposition(|r| r.2 > 0) else {
        return (img.clone(), None);
    };
    let fg_h = fg_bottom.saturating_sub(fg_top) + 1;
    if fg_h < (h as usize / 5).max(32) {
        return (img.clone(), None);
    }

    let upper_limit = (fg_top + ((fg_h as f32 * 0.38).round() as usize)).min(fg_bottom);
    if upper_limit <= fg_top + 6 {
        return (img.clone(), None);
    }

    let mut w_max_upper = 0u32;
    for y in fg_top..=upper_limit {
        if smooth_w[y] > w_max_upper {
            w_max_upper = smooth_w[y];
        }
    }
    if w_max_upper < 16 {
        return (img.clone(), None);
    }

    // Порог перехода от головы/бороды/шеи к верхней линии плеч и воротника:
    // - front / 3/4 / back: плечи минимум в 1.8× шире шеи/бороды -> стабильный переход на 56% от w_max_upper
    // - side (профиль 90°): корпус в профиль уже -> переход на 72% от w_max_upper
    let collar_ratio = if is_side { 0.72_f32 } else { 0.56_f32 };
    let collar_thresh = ((w_max_upper as f32) * collar_ratio).round() as u32;
    let stable_thresh = ((collar_thresh as f32) * 0.92).round() as u32;

    let mut y_collar: Option<usize> = None;
    for y in fg_top..=upper_limit {
        if smooth_w[y] >= collar_thresh {
            let y_next_end = (y + 3).min(upper_limit);
            let stable = (y..=y_next_end).all(|k| smooth_w[k] >= stable_thresh);
            if stable {
                y_collar = Some(y);
                break;
            }
        }
    }

    let mut detected_cut_y: Option<usize> = None;
    let mut detected_frac: Option<f32> = None;

    if let Some(yc) = y_collar {
        let above_h = yc.saturating_sub(fg_top);
        let max_safe_above = ((fg_h as f32) * 0.24).round() as usize;
        if above_h >= 4 && above_h <= max_safe_above {
            detected_cut_y = Some(yc);
            detected_frac = Some(above_h as f32 / fg_h as f32);
        }
    }

    // Резерв для узкого профиля (если силуэт с головой не пересёк порог, а соседние ракурсы нашли срез)
    if detected_cut_y.is_none() {
        if let Some(hint_frac) = sibling_cut_frac_hint {
            if fg_top > (h as usize / 35).max(3) && fg_h > (h as usize * 55 / 100) {
                let cy = (fg_top + (fg_h as f32 * hint_frac.clamp(0.10, 0.18)).round() as usize)
                    .min(fg_bottom.saturating_sub(h as usize / 3));
                detected_cut_y = Some(cy);
            }
        }
    }

    let Some(cut_y) = detected_cut_y else {
        return (img.clone(), None);
    };

    let mut out = img.clone();
    let bg_px = image::Rgba([bg[0], bg[1], bg[2], 255]);
    let cut_u = (cut_y as u32).min(h);
    for y in 0..cut_u {
        for x in 0..w {
            out.put_pixel(x, y, bg_px);
        }
    }
    // 2px мягкий антиалиасинг на линии среза цветом фона панели
    for offset in 0..2u32 {
        let yy = cut_u + offset;
        if yy >= h {
            break;
        }
        let blend = if offset == 0 { 0.55_f32 } else { 0.20_f32 };
        let inv = 1.0 - blend;
        for x in 0..w {
            let p = out.get_pixel(x, yy);
            out.put_pixel(
                x,
                yy,
                image::Rgba([
                    (p[0] as f32 * inv + bg[0] as f32 * blend).round().min(255.0) as u8,
                    (p[1] as f32 * inv + bg[1] as f32 * blend).round().min(255.0) as u8,
                    (p[2] as f32 * inv + bg[2] as f32 * blend).round().min(255.0) as u8,
                    255,
                ]),
            );
        }
    }

    (out, detected_frac)
}

/// Нормализует масштаб и линию пола полноростовой фигуры (`body_*`) на однородном студийном фоне
/// (автоматически подхватывает белый или серый цвет фона самой панели, без стыков):
/// находит bounding box фигуры относительно фона, масштабирует до ~87% высоты панели с сохранением
/// пропорций и выравнивает стопы/обувь по единому нижнему отступу ~5.5%.
pub fn normalize_full_body_panel(img: &image::RgbaImage) -> image::RgbaImage {
    let w = img.width();
    let h = img.height();
    if w < 32 || h < 64 {
        return img.clone();
    }

    let bg = sample_border_bg_color(img);
    let min_row_fg = (w / 100).max(2);
    let min_col_fg = (h / 100).max(2);

    let mut by0 = u32::MAX;
    let mut by1 = 0u32;
    for y in 0..h {
        let mut cnt = 0u32;
        for x in 0..w {
            if is_fg_pixel_against_bg(img.get_pixel(x, y), bg) {
                cnt += 1;
            }
        }
        if cnt >= min_row_fg {
            by0 = by0.min(y);
            by1 = by1.max(y);
        }
    }
    if by0 >= by1 {
        return img.clone();
    }

    let mut bx0 = u32::MAX;
    let mut bx1 = 0u32;
    for x in 0..w {
        let mut cnt = 0u32;
        for y in by0..=by1 {
            if is_fg_pixel_against_bg(img.get_pixel(x, y), bg) {
                cnt += 1;
            }
        }
        if cnt >= min_col_fg {
            bx0 = bx0.min(x);
            bx1 = bx1.max(x);
        }
    }
    if bx0 >= bx1 {
        return img.clone();
    }

    let bbox_w = bx1 - bx0 + 1;
    let bbox_h = by1 - by0 + 1;
    if bbox_h < (h / 5).max(16) || bbox_w < 8 {
        return img.clone();
    }

    let target_h = (h as f32 * 0.87).round();
    let bottom_margin = (h as f32 * 0.055).round() as i32;
    let max_target_w = (w as f32 * 0.94).round();
    let scale = (target_h / bbox_h as f32).min(max_target_w / bbox_w as f32);

    let new_w = ((bbox_w as f32 * scale).round() as u32).clamp(1, w);
    let new_h = ((bbox_h as f32 * scale).round() as u32).clamp(1, h);

    let cropped = image::imageops::crop_imm(img, bx0, by0, bbox_w, bbox_h).to_image();
    let resized = image::imageops::resize(&cropped, new_w, new_h, image::imageops::FilterType::Lanczos3);

    let bg_px = image::Rgba([bg[0], bg[1], bg[2], 255]);
    let mut canvas = image::RgbaImage::from_pixel(w, h, bg_px);
    let dst_x = ((w as i32 - new_w as i32) / 2).clamp(0, (w - new_w) as i32) as u32;
    let dst_y = (h as i32 - bottom_margin - new_h as i32).clamp(0, (h - new_h) as i32) as u32;

    for sy in 0..new_h {
        for sx in 0..new_w {
            let src_px = resized.get_pixel(sx, sy);
            if src_px[3] >= 250 {
                canvas.put_pixel(dst_x + sx, dst_y + sy, *src_px);
            } else if src_px[3] > 0 {
                let a = src_px[3] as f32 / 255.0;
                let inv = 1.0 - a;
                canvas.put_pixel(
                    dst_x + sx,
                    dst_y + sy,
                    image::Rgba([
                        (src_px[0] as f32 * a + bg[0] as f32 * inv).round().min(255.0) as u8,
                        (src_px[1] as f32 * a + bg[1] as f32 * inv).round().min(255.0) as u8,
                        (src_px[2] as f32 * a + bg[2] as f32 * inv).round().min(255.0) as u8,
                        255,
                    ]),
                );
            }
        }
    }

    canvas
}

/// Запускает нейросетевую постобработку панелей через единый `HumanParserManager`
/// (долгоживущий JSONL-воркер, `CREATE_NO_WINDOW`, `ProcessRegistry` / `JobObjectGuard`, L1/L2 кэш и VRAM-дисциплина).
async fn run_neural_human_parse_postprocess(
    app: &AppHandle,
    workspace_path: String,
    panel_paths: Vec<String>,
    headless_outfit: bool,
    bg_is_gray: bool,
) -> Result<(), String> {
    if panel_paths.is_empty() {
        return Ok(());
    }
    let state = app.state::<crate::AppState>();
    let parser = std::sync::Arc::clone(&state.human_parser);
    let processes = std::sync::Arc::clone(&state.processes);

    tokio::task::spawn_blocking(move || {
        let mode = if headless_outfit {
            crate::human_parser::CutoutMode::HeadlessOutfit
        } else {
            crate::human_parser::CutoutMode::FullBody
        };
        let bg_rgb = if bg_is_gray {
            [212u8, 212u8, 212u8]
        } else {
            [255u8, 255u8, 255u8]
        };

        for p in &panel_paths {
            let bytes = std::fs::read(p)
                .map_err(|e| format!("Не удалось прочитать панель {p}: {e}"))?;
            let (map, _, _) = parser.parse_image_bytes(&workspace_path, &bytes, &processes)?;
            let rgba = image::load_from_memory(&bytes)
                .map_err(|e| format!("Не удалось декодировать панель {p}: {e}"))?
                .to_rgba8();
            let out = crate::human_parser::build_cutout_from_map(&rgba, &map, mode, Some(bg_rgb));
            out.image
                .save(p)
                .map_err(|e| format!("Не удалось сохранить обработанную панель {p}: {e}"))?;
        }
        Ok(())
    })
    .await
    .map_err(|e| format!("Сбой задачи HumanParser: {e}"))?
}

/// Нейронное смягчение лиц на полноростовых панелях (`face + glasses` с Y-guardrail `y <= 0.35 * H`),
/// с автоматическим fallback на `apply_soften_body_faces_elliptical` для панелей без найденного лица или без модели.
async fn apply_soften_body_faces_neural_or_elliptical(
    app: &AppHandle,
    workspace_path: String,
    sheet_path: PathBuf,
    blur_rects: Vec<(u32, u32, u32, u32)>,
    expected_w: u32,
    expected_h: u32,
) -> Result<(), String> {
    if blur_rects.is_empty() {
        return Ok(());
    }
    if !crate::downloader::is_human_parser_installed(&workspace_path) {
        return apply_soften_body_faces_elliptical(&sheet_path, &blur_rects, expected_w, expected_h);
    }

    let state = app.state::<crate::AppState>();
    let parser = std::sync::Arc::clone(&state.human_parser);
    let processes = std::sync::Arc::clone(&state.processes);

    tokio::task::spawn_blocking(move || {
        let mut sheet = image::open(&sheet_path)
            .map_err(|e| format!("Не удалось открыть лист для смягчения лиц: {e}"))?
            .to_rgba8();
        let (sw, sh) = sheet.dimensions();
        let sx = if expected_w > 0 { sw as f32 / expected_w as f32 } else { 1.0 };
        let sy = if expected_h > 0 { sh as f32 / expected_h as f32 } else { 1.0 };

        let mut fallback_rects: Vec<(u32, u32, u32, u32)> = Vec::new();
        let mut any_neural = false;

        for &(rx, ry, rw, rh) in &blur_rects {
            let x0 = ((rx as f32) * sx).round().max(0.0) as u32;
            let y0 = ((ry as f32) * sy).round().max(0.0) as u32;
            let pw = (((rw as f32) * sx).round().max(1.0) as u32).min(sw.saturating_sub(x0));
            let ph = (((rh as f32) * sy).round().max(1.0) as u32).min(sh.saturating_sub(y0));
            if pw < 32 || ph < 32 {
                continue;
            }
            let mut panel = image::imageops::crop_imm(&sheet, x0, y0, pw, ph).to_image();
            let mut buf = Vec::new();
            let encode_ok = panel
                .write_to(&mut std::io::Cursor::new(&mut buf), image::ImageFormat::Png)
                .is_ok();
            let applied = if encode_ok {
                match parser.parse_image_bytes(&workspace_path, &buf, &processes) {
                    Ok((map, _, _)) => {
                        crate::human_parser::apply_soften_body_face_neural_on_panel(&mut panel, &map)
                    }
                    Err(_) => false,
                }
            } else {
                false
            };

            if applied {
                any_neural = true;
                for y in 0..ph {
                    for x in 0..pw {
                        sheet.put_pixel(x0 + x, y0 + y, *panel.get_pixel(x, y));
                    }
                }
            } else {
                fallback_rects.push((rx, ry, rw, rh));
            }
        }

        if any_neural {
            sheet
                .save(&sheet_path)
                .map_err(|e| format!("Не удалось сохранить лист после нейронного смягчения лиц: {e}"))?;
        }
        if !fallback_rects.is_empty() {
            apply_soften_body_faces_elliptical(&sheet_path, &fallback_rects, expected_w, expected_h)?;
        }
        Ok(())
    })
    .await
    .map_err(|e| format!("Сбой задачи soften_body_faces: {e}"))?
}

/// Пересобирает склеенный лист `sheet_path` из постобработанных панелей `panels` (`basic_4`, `standard_5`, `outfit_4`)
/// с 6px разделителями в цвет фона (белый или серый), чтобы итог в Галерее на 100% совпадал с `panels/*.png`.
pub fn restitch_character_sheet_from_panels(
    sheet_path: &Path,
    layout: Option<&str>,
    background: Option<&str>,
    panels: &[crate::gallery::CharacterSheetPanel],
) -> Result<(u32, u32), String> {
    const SPACING: u32 = 6;
    if panels.is_empty() || !panels.iter().any(|p| p.role.starts_with("body_")) {
        let (w, h) = crate::gallery::read_image_dimensions(sheet_path);
        return Ok((w, h));
    }

    let mut sorted: Vec<&crate::gallery::CharacterSheetPanel> = panels.iter().collect();
    sorted.sort_by_key(|p| p.order);

    let mut imgs: Vec<image::RgbaImage> = Vec::with_capacity(sorted.len());
    for p in &sorted {
        let im = image::open(&p.path)
            .map_err(|e| format!("Не удалось открыть панель {} для пересборки: {e}", p.path))?
            .to_rgba8();
        imgs.push(im);
    }

    let spacer_px = if matches!(background.map(|s| s.trim().to_ascii_lowercase()).as_deref(), Some("gray" | "grey")) {
        let bg = imgs.first().map(sample_border_bg_color).unwrap_or([212, 212, 212]);
        image::Rgba([bg[0], bg[1], bg[2], 255])
    } else {
        image::Rgba([255, 255, 255, 255])
    };

    let copy_into = |dst: &mut image::RgbaImage, src: &image::RgbaImage, ox: u32, oy: u32| {
        for y in 0..src.height() {
            if oy + y >= dst.height() {
                break;
            }
            for x in 0..src.width() {
                if ox + x >= dst.width() {
                    break;
                }
                dst.put_pixel(ox + x, oy + y, *src.get_pixel(x, y));
            }
        }
    };

    let is_standard5 = matches!(
        layout.map(|s| s.trim().to_ascii_lowercase()).as_deref(),
        Some("standard_5" | "standard5" | "5")
    );

    let canvas = if is_standard5 && imgs.len() == 5 {
        let p0 = &imgs[0];
        let p1 = &imgs[1];
        let left_w = p0.width().max(p1.width());
        let left_h = p0.height() + SPACING + p1.height();

        let mut scaled_bodies: Vec<image::RgbaImage> = Vec::with_capacity(3);
        let mut right_w = 0u32;
        for (idx, body) in imgs.iter().skip(2).enumerate() {
            let scaled = if body.height() != left_h && body.height() > 0 {
                let tw = ((body.width() as f64) * (left_h as f64) / (body.height() as f64))
                    .round()
                    .max(1.0) as u32;
                image::imageops::resize(body, tw, left_h, image::imageops::FilterType::Lanczos3)
            } else {
                body.clone()
            };
            if idx > 0 {
                right_w += SPACING;
            }
            right_w += scaled.width();
            scaled_bodies.push(scaled);
        }

        let sheet_w = left_w + SPACING + right_w;
        let sheet_h = left_h;
        let mut out = image::RgbaImage::from_pixel(sheet_w, sheet_h, spacer_px);
        copy_into(&mut out, p0, 0, 0);
        copy_into(&mut out, p1, 0, p0.height() + SPACING);
        let mut rx = left_w + SPACING;
        for b in &scaled_bodies {
            copy_into(&mut out, b, rx, 0);
            rx += b.width() + SPACING;
        }
        out
    } else {
        let sheet_h = imgs.iter().map(|i| i.height()).max().unwrap_or(1024);
        let mut scaled_all: Vec<image::RgbaImage> = Vec::with_capacity(imgs.len());
        let mut sheet_w = 0u32;
        for (idx, panel_img) in imgs.iter().enumerate() {
            let scaled = if panel_img.height() != sheet_h && panel_img.height() > 0 {
                let tw = ((panel_img.width() as f64) * (sheet_h as f64) / (panel_img.height() as f64))
                    .round()
                    .max(1.0) as u32;
                image::imageops::resize(panel_img, tw, sheet_h, image::imageops::FilterType::Lanczos3)
            } else {
                panel_img.clone()
            };
            if idx > 0 {
                sheet_w += SPACING;
            }
            sheet_w += scaled.width();
            scaled_all.push(scaled);
        }
        let mut out = image::RgbaImage::from_pixel(sheet_w, sheet_h, spacer_px);
        let mut cx = 0u32;
        for item in &scaled_all {
            copy_into(&mut out, item, cx, 0);
            cx += item.width() + SPACING;
        }
        out
    };

    let (sw, sh) = (canvas.width(), canvas.height());
    canvas
        .save(sheet_path)
        .map_err(|e| format!("Не удалось пересохранить склеенный лист: {e}"))?;
    Ok((sw, sh))
}

/// Применяет мягкое эллиптическое размытие с плавными краями (smoothstep) к зоне лиц на
/// полноростовых фигурах прямо на итоговом склеенном PNG-листе (`local_dest`),
/// оставляя сохранённые отдельные кадры `panels/*.png` 100% чёткими.
pub fn apply_soften_body_faces_elliptical(
    sheet_path: &Path,
    blur_rects: &[(u32, u32, u32, u32)],
    expected_w: u32,
    expected_h: u32,
) -> Result<(), String> {
    if blur_rects.is_empty() {
        return Ok(());
    }
    let dyn_img = image::open(sheet_path)
        .map_err(|e| format!("Не удалось открыть лист для смягчения лиц: {e}"))?;
    let mut img = dyn_img.to_rgba8();
    let img_w = img.width();
    let img_h = img.height();
    if img_w == 0 || img_h == 0 {
        return Ok(());
    }
    let sx = if expected_w > 0 {
        img_w as f32 / expected_w as f32
    } else {
        1.0
    };
    let sy = if expected_h > 0 {
        img_h as f32 / expected_h as f32
    } else {
        1.0
    };

    for &(rx, ry, rw, rh) in blur_rects {
        let px = (rx as f32) * sx;
        let py = (ry as f32) * sy;
        let pw = (rw as f32) * sx;
        let ph = (rh as f32) * sy;
        if pw < 32.0 || ph < 32.0 {
            continue;
        }

        // Эллиптическая зона головы на полноростовой фигуре: центр и полуоси с плавным переходом
        let cx = px + pw * 0.50;
        let cy = py + ph * 0.105;
        let erx = (pw * 0.17).max(16.0);
        let ery = (ph * 0.068).max(18.0);
        let pad = 24.0_f32;

        let x0 = ((cx - erx - pad).floor() as i64).clamp(0, (img_w - 1) as i64) as u32;
        let y0 = ((cy - ery - pad).floor() as i64).clamp(0, (img_h - 1) as i64) as u32;
        let x1 = ((cx + erx + pad).ceil() as i64).clamp(0, img_w as i64) as u32;
        let y1 = ((cy + ery + pad).ceil() as i64).clamp(0, img_h as i64) as u32;
        if x1 <= x0 || y1 <= y0 {
            continue;
        }

        let roi_w = x1 - x0;
        let roi_h = y1 - y0;
        let roi = image::imageops::crop_imm(&img, x0, y0, roi_w, roi_h).to_image();
        let blurred = image::imageops::blur(&roi, 7.0);

        for ly in 0..roi_h {
            let gy = (y0 + ly) as f32 + 0.5;
            let dy = (gy - cy) / ery;
            for lx in 0..roi_w {
                let gx = (x0 + lx) as f32 + 0.5;
                let dx = (gx - cx) / erx;
                let dist = (dx * dx + dy * dy).sqrt();
                if dist >= 1.0 {
                    continue;
                }
                let alpha = if dist <= 0.55 {
                    0.85
                } else {
                    let t = ((1.0 - dist) / (1.0 - 0.55)).clamp(0.0, 1.0);
                    0.85 * t * t * (3.0 - 2.0 * t)
                };
                let orig_px = img.get_pixel(x0 + lx, y0 + ly);
                let blur_px = blurred.get_pixel(lx, ly);
                let inv = 1.0 - alpha;
                let blended = image::Rgba([
                    (orig_px[0] as f32 * inv + blur_px[0] as f32 * alpha).round().clamp(0.0, 255.0) as u8,
                    (orig_px[1] as f32 * inv + blur_px[1] as f32 * alpha).round().clamp(0.0, 255.0) as u8,
                    (orig_px[2] as f32 * inv + blur_px[2] as f32 * alpha).round().clamp(0.0, 255.0) as u8,
                    orig_px[3],
                ]);
                img.put_pixel(x0 + lx, y0 + ly, blended);
            }
        }
    }

    img.save(sheet_path)
        .map_err(|e| format!("Не удалось сохранить лист после смягчения лиц: {e}"))
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ComfyJobKind {
    ImageGen,
    ImageEdit,
    VideoGen,
    Upscale,
    AdonisRestore,
    Director,
    Remaster,
    CharSwap,
}

pub(crate) fn resolve_ws_node_phase(
    job_kind: ComfyJobKind,
    node_id: &str,
    panel_node_labels: &HashMap<String, String>,
) -> Option<String> {
    let lang = crate::i18n::current_ui_language();
    let phase = match node_id {
        "1" | "2" | "3" | "4" | "14" | "15" | "16" | "17" | "18" | "19" | "20" => {
            crate::i18n::tr(lang, "Подготовка модели...", "Preparing model...").to_string()
        }
        "5" | "6" | "7" | "8" | "9" | "10" => {
            crate::i18n::tr(lang, "Анализ запроса...", "Encoding prompt...").to_string()
        }
        "11" => match job_kind {
            ComfyJobKind::Remaster => {
                crate::i18n::tr(lang, "Ремастер 2K (генерация)", "2K Remaster (generating)").to_string()
            }
            ComfyJobKind::CharSwap => {
                crate::i18n::tr(lang, "Замена персонажа (генерация)", "Character swap (generating)").to_string()
            }
            _ => crate::i18n::tr(lang, "Генерация", "Generating").to_string(),
        },
        "12" | "39" | "77" => {
            crate::i18n::tr(lang, "Финальная обработка...", "Finalizing...").to_string()
        }
        "13" => crate::i18n::tr(lang, "Сохранение результата", "Saving result").to_string(),
        "28" => crate::i18n::tr(lang, "Создание базового портрета", "Generating base portrait").to_string(),
        "220" => crate::i18n::tr(lang, "Анализ референсов...", "Analyzing references...").to_string(),
        "225" => crate::i18n::tr(lang, "Подготовка ускорения Sol-Attn...", "Preparing Sol-Attn acceleration...").to_string(),
        "226" | "227" => crate::i18n::tr(lang, "Подготовка ускорения CodecOPSD...", "Preparing CodecOPSD acceleration...").to_string(),
        "50" => match job_kind {
            ComfyJobKind::VideoGen
            | ComfyJobKind::Director
            | ComfyJobKind::Remaster
            | ComfyJobKind::CharSwap
            | ComfyJobKind::Upscale => crate::i18n::tr(lang, "Сборка видео MP4", "Encoding MP4 video").to_string(),
            ComfyJobKind::ImageGen | ComfyJobKind::ImageEdit | ComfyJobKind::AdonisRestore => {
                crate::i18n::tr(lang, "Загрузка изображения...", "Loading image...").to_string()
            }
        },
        "40" | "41" => match job_kind {
            ComfyJobKind::VideoGen
            | ComfyJobKind::Director
            | ComfyJobKind::Remaster
            | ComfyJobKind::CharSwap => crate::i18n::tr(lang, "Улучшение видео", "Enhancing video").to_string(),
            ComfyJobKind::Upscale => crate::i18n::tr(lang, "Повышение чёткости...", "Upscaling details...").to_string(),
            ComfyJobKind::ImageGen | ComfyJobKind::ImageEdit | ComfyJobKind::AdonisRestore => {
                crate::i18n::tr(lang, "Подготовка промпта...", "Encoding prompt...").to_string()
            }
        },
        "60" | "61" | "62" => match job_kind {
            ComfyJobKind::ImageEdit => crate::i18n::tr(lang, "Обработка маски...", "Processing mask...").to_string(),
            _ => crate::i18n::tr(lang, "Повышение чёткости...", "Upscaling details...").to_string(),
        },
        "36" => match job_kind {
            ComfyJobKind::VideoGen | ComfyJobKind::Director => {
                crate::i18n::tr(lang, "Подготовка видео-латента...", "Preparing video latent...").to_string()
            }
            _ => crate::i18n::tr(lang, "Повышение чёткости...", "Upscaling details...").to_string(),
        },
        "32" | "34" | "35" | "37" | "38" | "70" | "71" | "72" | "73" | "74" | "75" | "76"
        | "78" | "79" | "80" => crate::i18n::tr(lang, "Повышение чёткости...", "Upscaling details...").to_string(),
        "260" | "261" | "262" | "263" => crate::i18n::tr(lang, "Подготовка видео...", "Preparing video...").to_string(),
        "264" | "265" => crate::i18n::tr(lang, "Увеличение кадра...", "Upscaling frame...").to_string(),
        "266" | "267" | "268" | "269" | "270" | "273" => crate::i18n::tr(lang, "Подготовка ремастера 2K...", "Preparing 2K remaster...").to_string(),
        "271" | "272" => crate::i18n::tr(lang, "Декодирование и финальная сборка...", "Decoding and finalizing...").to_string(),
        "700" | "701" | "702" | "703" | "704" => crate::i18n::tr(lang, "Подготовка видео для замены...", "Preparing video for swap...").to_string(),
        "705" | "706" | "707" | "708" => crate::i18n::tr(lang, "Поиск персонажа и рук (SAM 3.1)...", "Detecting character & hands (SAM 3.1)...").to_string(),
        "709" | "710" | "711" | "712" | "713" => {
            crate::i18n::tr(lang, "Построение маски и серого манекена...", "Building mask & grey mannequin...").to_string()
        }
        "714" | "715" | "716" | "720" | "721" | "722" | "723" | "724" => {
            crate::i18n::tr(lang, "Подготовка модели и персонажа...", "Preparing model & character...").to_string()
        }
        "725" | "726" => crate::i18n::tr(lang, "Уточнение деталей и чистого фона...", "Refining details & background...").to_string(),
        "730" => crate::i18n::tr(lang, "Декодирование видео...", "Decoding video...").to_string(),
        "731" | "732" => crate::i18n::tr(lang, "Выбор героя по точкам (SAM 3.1)...", "Selecting character by points (SAM 3.1)...").to_string(),
        "733" | "734" | "735" | "736" | "737" => crate::i18n::tr(lang, "Применение ластика маски...", "Applying mask eraser...").to_string(),
        other => {
            if let Some(panel_label) = panel_node_labels.get(other) {
                if crate::i18n::is_en(lang) {
                    format!("Angle: {panel_label}")
                } else {
                    format!("Ракурс: {panel_label}")
                }
            } else if let Ok(nid) = other.parse::<usize>() {
                if (200..=440).contains(&nid) {
                    let idx = (nid - 200) / 40 + 1;
                    if crate::i18n::is_en(lang) {
                        format!("Angle {idx}")
                    } else {
                        format!("Ракурс {idx}")
                    }
                } else if (600..=615).contains(&nid) {
                    crate::i18n::tr(lang, "Склейка карты персонажа", "Stitching character sheet").to_string()
                } else if (650..=665).contains(&nid) {
                    crate::i18n::tr(lang, "Подготовка отдельных кадров", "Preparing individual frames").to_string()
                } else if (100..=199).contains(&nid) {
                    crate::i18n::tr(lang, "Анализ референсов...", "Analyzing references...").to_string()
                } else {
                    return None;
                }
            } else {
                return None;
            }
        }
    };
    Some(phase)
}

pub(crate) fn resolve_wait_node_phase(
    node_opt: Option<&str>,
    primary_node_label: Option<&str>,
) -> (Option<String>, f32) {
    let lang = crate::i18n::current_ui_language();
    match node_opt {
        Some("260") | Some("261") | Some("262") | Some("263") => {
            (Some(crate::i18n::tr(lang, "Подготовка видео...", "Preparing video...").to_string()), 0.12)
        }
        Some("264") | Some("265") => (Some(crate::i18n::tr(lang, "Увеличение кадра...", "Upscaling frame...").to_string()), 0.25),
        Some("4") | Some("5") | Some("7") | Some("8") | Some("9") | Some("16") | Some("19")
        | Some("20") | Some("225") => (Some(crate::i18n::tr(lang, "Загрузка видеомодели MiniMax H3...", "Loading MiniMax H3 video model...").to_string()), 0.12),
        Some("266") | Some("267") | Some("268") | Some("269") | Some("270") | Some("273") => {
            (Some(crate::i18n::tr(lang, "Подготовка ремастера 2K...", "Preparing 2K remaster...").to_string()), 0.30)
        }
        Some("700") | Some("701") | Some("702") | Some("703") | Some("704") => {
            (Some(crate::i18n::tr(lang, "Подготовка видео...", "Preparing video...").to_string()), 0.16)
        }
        Some("705") | Some("706") | Some("707") | Some("708") | Some("731") | Some("732") => {
            (Some(crate::i18n::tr(lang, "Поиск персонажа в кадре...", "Detecting character in frame...").to_string()), 0.24)
        }
        Some("709") | Some("710") | Some("711") | Some("712") | Some("713") | Some("733")
        | Some("734") | Some("735") | Some("736") | Some("737") => {
            (Some(crate::i18n::tr(lang, "Построение маски и силуэта...", "Building mask & silhouette...").to_string()), 0.30)
        }
        Some("714") | Some("715") | Some("716") | Some("720") | Some("721") | Some("722")
        | Some("723") | Some("724") => (Some(crate::i18n::tr(lang, "Подготовка персонажа и сцены...", "Preparing character & scene...").to_string()), 0.34),
        Some("11") => (Some(primary_node_label.unwrap_or(crate::i18n::tr(lang, "Генерация", "Generating")).to_string()), 0.38),
        Some("725") | Some("726") => (
            Some(crate::i18n::tr(lang, "Уточнение деталей и чистого фона...", "Refining details & background...").to_string()),
            0.78,
        ),
        Some("271") | Some("272") | Some("730") => {
            (Some(crate::i18n::tr(lang, "Декодирование видео...", "Decoding video...").to_string()), 0.88)
        }
        Some("13") | Some("50") => (Some(crate::i18n::tr(lang, "Сборка сегмента MP4...", "Encoding MP4 segment...").to_string()), 0.95),
        _ => (None, 0.20),
    }
}

/// Connects to ComfyUI WebSocket, reads live events, translates them,
/// and emits `comfy-progress`, `comfy-complete`, `comfy-error` to Tauri.
#[allow(clippy::too_many_arguments)]
pub fn spawn_comfy_ws_listener(
    app: AppHandle,
    client: ComfyClient,
    client_id: String,
    job_id: String,
    prompt_id: String,
    output_dir: Option<PathBuf>,
    metadata: Option<GenerationMetadata>,
    job_kind: ComfyJobKind,
) -> tokio::task::JoinHandle<()> {
    tokio::spawn(async move {
        let generation_started_at = std::time::Instant::now();
        let ws_url = format!(
            "{}/ws?clientId={}",
            client.base_url.replace("http://", "ws://").replace("https://", "wss://"),
            client_id
        );

        let ws_stream_res = connect_async(&ws_url).await;
        let mut ws_stream = match ws_stream_res {
            Ok((stream, _)) => stream,
            Err(e) => {
                let err_msg = format!("Failed to connect to ComfyUI WebSocket ({ws_url}): {e}");
                eprintln!("[ComfyClient WS] {err_msg}");
                let _ = app.emit(
                    "comfy-error",
                    ComfyErrorPayload {
                        job_id: job_id.clone(),
                        prompt_id: prompt_id.clone(),
                        error: err_msg,
                    },
                );
                return;
            }
        };

        let mut current_node: Option<String> = None;
        let mut current_phase = crate::i18n::tr(
            crate::i18n::current_ui_language(),
            "Подготовка графа",
            "Preparing graph",
        )
        .to_string();
        let mut current_preview: Option<String> = None;
        let mut current_step: u32 = 0;
        let mut current_total_steps: u32 = 0;
        let mut current_percent: f32 = 0.0;
        let mut active_ws_prompt_id: Option<String> = None;
        let mut last_preview_emit: Option<std::time::Instant> = None;
        let mut collected_node_outputs: Vec<(Option<String>, ComfyOutputImage)> = Vec::new();
        let panel_node_labels: HashMap<String, String> = metadata
            .as_ref()
            .map(|m| m.panel_node_labels.clone())
            .unwrap_or_default();

        while let Some(msg_result) = ws_stream.next().await {
            match msg_result {
                Ok(Message::Text(text)) => {
                    let parsed: Value = match serde_json::from_str(&text) {
                        Ok(v) => v,
                        Err(_) => continue,
                    };

                    let msg_type = parsed.get("type").and_then(|t| t.as_str()).unwrap_or("");
                    let data = parsed.get("data").cloned().unwrap_or(Value::Null);

                    match msg_type {
                        "status" => {
                            // Queue status update
                        }
                        "execution_start" => {
                            if let Some(p) = data.get("prompt_id").and_then(|p| p.as_str()) {
                                active_ws_prompt_id = Some(p.to_string());
                            }
                        }
                        "executing" => {
                            let target_prompt = data.get("prompt_id").and_then(|p| p.as_str());
                            if let Some(p) = target_prompt {
                                active_ws_prompt_id = Some(p.to_string());
                            }
                            let node_opt = data.get("node").and_then(|n| n.as_str()).map(|s| s.to_string());
                            let is_our_prompt = target_prompt == Some(prompt_id.as_str());

                            // Only process executing if this matches our prompt or is an active node execution
                            if is_our_prompt || (target_prompt.is_none() && node_opt.is_some()) {
                                current_node = node_opt.clone();

                                match node_opt.as_deref() {
                                    Some(node_id) => {
                                        if let Some(phase) = resolve_ws_node_phase(
                                            job_kind,
                                            node_id,
                                            &panel_node_labels,
                                        ) {
                                            current_phase = phase;
                                        } else if current_step == 0 {
                                            current_phase = "Подготовка модели...".to_string();
                                        } else {
                                            current_phase = "Обработка...".to_string();
                                        }
                                    }
                                    None => {
                                        // Only break on null node if prompt_id explicitly matches our prompt_id
                                        // to avoid premature exit on initial server idle state
                                        if is_our_prompt {
                                            break;
                                        }
                                    }
                                }

                                let _ = app.emit(
                                    "comfy-progress",
                                    ComfyProgressPayload {
                                        job_id: job_id.clone(),
                                        prompt_id: prompt_id.clone(),
                                        node: current_node.clone(),
                                        step: current_step,
                                        total_steps: current_total_steps,
                                        phase: current_phase.clone(),
                                        percent: current_percent,
                                        preview: current_preview.clone(),
                                    },
                                );
                            }
                        }
                        "progress" => {
                            let target_prompt = data.get("prompt_id").and_then(|p| p.as_str());
                            if let Some(p) = target_prompt {
                                active_ws_prompt_id = Some(p.to_string());
                            }
                            if target_prompt.map(|p| p == prompt_id).unwrap_or(true) {
                                let step = data.get("value").and_then(|v| v.as_u64()).unwrap_or(0) as u32;
                                let max = data.get("max").and_then(|v| v.as_u64()).unwrap_or(1) as u32;
                                let percent = if max > 0 { (step as f32 / max as f32) * 100.0 } else { 0.0 };

                                current_step = step;
                                current_total_steps = max;
                                current_percent = percent;

                                let phase_text = match current_node.as_deref() {
                                    Some("11") => format!("Генерация ({step}/{max})"),
                                    Some("38") => format!("Улучшение деталей 2x ({step}/{max})"),
                                    Some("40") | Some("41") => format!("Масштабирование видео ({step}/{max})"),
                                    _ => format!("{current_phase} ({step}/{max})"),
                                };

                                let _ = app.emit(
                                    "comfy-progress",
                                    ComfyProgressPayload {
                                        job_id: job_id.clone(),
                                        prompt_id: prompt_id.clone(),
                                        node: current_node.clone(),
                                        step,
                                        total_steps: max,
                                        phase: phase_text,
                                        percent,
                                        preview: current_preview.clone(),
                                    },
                                );
                            }
                        }
                        "executed" => {
                            let target_prompt = data.get("prompt_id").and_then(|p| p.as_str());
                            if target_prompt.map(|p| p == prompt_id).unwrap_or(true) {
                                let node_id = data
                                    .get("node")
                                    .and_then(|n| n.as_str())
                                    .map(|s| s.to_string());
                                if let Some(output) = data.get("output") {
                                    for key in ["images", "gifs", "videos"] {
                                        if let Some(items) = output.get(key).and_then(|i| i.as_array()) {
                                            for item_val in items {
                                                if let Ok(item) = serde_json::from_value::<ComfyOutputImage>(item_val.clone()) {
                                                    if !item.r#type.eq_ignore_ascii_case("input") {
                                                        collected_node_outputs.push((node_id.clone(), item));
                                                    }
                                                }
                                            }
                                        }
                                    }
                                }
                            }
                        }
                        "execution_interrupted" => {
                            let target_prompt = data.get("prompt_id").and_then(|p| p.as_str());
                            if target_prompt.map(|p| p == prompt_id).unwrap_or(true) {
                                let _ = app.emit(
                                    "comfy-error",
                                    ComfyErrorPayload {
                                        job_id: job_id.clone(),
                                        prompt_id: prompt_id.clone(),
                                        error: "Генерация отменена пользователем".to_string(),
                                    },
                                );
                                return;
                            }
                        }
                        "execution_error" => {
                            let target_prompt = data.get("prompt_id").and_then(|p| p.as_str());
                            if target_prompt.map(|p| p == prompt_id).unwrap_or(true) {
                                let err_msg = data
                                    .get("exception_message")
                                    .and_then(|m| m.as_str())
                                    .unwrap_or("Неизвестная ошибка выполнения графа в ComfyUI");
                                let _ = app.emit(
                                    "comfy-error",
                                    ComfyErrorPayload {
                                        job_id: job_id.clone(),
                                        prompt_id: prompt_id.clone(),
                                        error: err_msg.to_string(),
                                    },
                                );
                                return;
                            }
                        }
                        _ => {}
                    }
                }
                Ok(Message::Binary(bin_data)) => {
                    // Ignore binary preview frames belonging to a different prompt_id.
                    if active_ws_prompt_id
                        .as_deref()
                        .map(|p| p != prompt_id.as_str())
                        .unwrap_or(false)
                    {
                        continue;
                    }
                    // Throttle live preview frames to ~1 fps so UI stays responsive.
                    if last_preview_emit
                        .map(|t| t.elapsed() < std::time::Duration::from_millis(900))
                        .unwrap_or(false)
                    {
                        continue;
                    }
                    if let Some(preview_data_url) = parse_binary_preview(&bin_data) {
                        last_preview_emit = Some(std::time::Instant::now());
                        current_preview = Some(preview_data_url.clone());
                        let _ = app.emit(
                            "comfy-progress",
                            ComfyProgressPayload {
                                job_id: job_id.clone(),
                                prompt_id: prompt_id.clone(),
                                node: current_node.clone(),
                                step: current_step,
                                total_steps: current_total_steps,
                                phase: current_phase.clone(),
                                percent: current_percent,
                                preview: Some(preview_data_url),
                            },
                        );
                    }
                }
                Ok(Message::Close(_)) => {
                    break;
                }
                Err(e) => {
                    eprintln!("[ComfyClient WS] Error reading frame: {e}");
                    break;
                }
                _ => {}
            }
        }

        // Execution completed. Retrieve history if no real "output" items were caught over WS
        // OR if any expected PreviewImage panel ("650".."659") is missing (e.g. ComfyUI cached node outputs).
        let expected_panels_list: Vec<crate::character_sheet::ExpectedPanelMeta> = metadata
            .as_ref()
            .map(|m| m.expected_panels.clone())
            .unwrap_or_default();
        let has_ws_real_output = collected_node_outputs
            .iter()
            .any(|(_, item)| item.r#type.eq_ignore_ascii_case("output"));
        let has_missing_panels = expected_panels_list.iter().any(|ep| {
            !collected_node_outputs
                .iter()
                .any(|(nid, _)| nid.as_deref() == Some(ep.node_id.as_str()))
        });
        if !has_ws_real_output || has_missing_panels {
            if let Ok(Some(history_item)) = client.get_history(&prompt_id).await {
                if let Some(outputs) = history_item.outputs {
                    for (node_id, output) in outputs {
                        for item in output.all_items() {
                            if !item.r#type.eq_ignore_ascii_case("input") {
                                let already_has = collected_node_outputs.iter().any(|(nid, existing)| {
                                    nid.as_deref() == Some(node_id.as_str())
                                        && existing.filename == item.filename
                                });
                                if !already_has {
                                    collected_node_outputs.push((Some(node_id.clone()), item));
                                }
                            }
                        }
                    }
                }
            }
        }

        let final_images = select_final_comfy_outputs(&collected_node_outputs);

        // If no output images were collected or retrieved from history, emit error
        if final_images.is_empty() {
            let _ = app.emit(
                "comfy-error",
                ComfyErrorPayload {
                    job_id,
                    prompt_id,
                    error: "Не удалось получить результат генерации (соединение прервано или сбой ComfyUI)".to_string(),
                },
            );
            return;
        }

        let first_image = final_images.first().cloned();
        let mut saved_local_path: Option<String> = None;
        let mut saved_output_filename: Option<String> = first_image.as_ref().map(|i| i.filename.clone());
        let mut registered_asset_id: Option<String> = None;

        // If an output directory was specified, download and save the output image locally
        if let (Some(out_dir), Some(img)) = (&output_dir, &first_image) {
            let is_ephemeral_intermediate = metadata.is_none();
            let meta_preview = metadata.clone().unwrap_or_default();
            let is_video_early = {
                let lower = img.filename.to_lowercase();
                lower.ends_with(".mp4")
                    || lower.ends_with(".webm")
                    || meta_preview.asset_type == Some(crate::gallery::AssetType::Video)
            };
            // ComfyUI writes raw outputs to `outputs/images/` and we remove raw copies there
            // when saving to `outputs/videos/` or `temp/charswap/`, so ComfyUI resets its counter.
            // Never overwrite an existing file — allocate the next free counter!
            let (local_dest, effective_filename) = if is_video_early || is_ephemeral_intermediate {
                resolve_unique_output_path(out_dir, &img.filename)
            } else {
                (out_dir.join(&img.filename), img.filename.clone())
            };
            if let Ok(()) = client.save_output_image(img, &local_dest).await {
                saved_local_path = Some(local_dest.to_string_lossy().to_string());
                saved_output_filename = Some(effective_filename.clone());

                // Find workspace root robustly (supports `outputs/videos`, `temp/charswap`, `downloads`, etc.)
                let resolved_workspace_dir: Option<PathBuf> = {
                    let mut cur: Option<&Path> = Some(out_dir.as_path());
                    let mut found = None;
                    for _ in 0..4 {
                        if let Some(p) = cur {
                            if p.join("outputs").join("images").is_dir() {
                                found = Some(p.to_path_buf());
                                break;
                            }
                            cur = p.parent();
                        } else {
                            break;
                        }
                    }
                    found.or_else(|| out_dir.parent().and_then(|p| p.parent()).map(Path::to_path_buf))
                };

                // Always clean up ComfyUI's raw copy inside `outputs/images/` when the destination
                // is a different folder (e.g. `outputs/videos/` or `temp/charswap/`), so intermediate
                // mask previews and first frames never leak into `outputs/images/` or Gallery.
                if let Some(ref workspace_dir) = resolved_workspace_dir {
                    let images_dir = crate::gallery::images_output_dir(workspace_dir);
                    let raw_comfy_copy = if img.subfolder.trim().is_empty() {
                        images_dir.join(&img.filename)
                    } else {
                        images_dir.join(&img.subfolder).join(&img.filename)
                    };
                    if raw_comfy_copy != local_dest && raw_comfy_copy.is_file() {
                        let _ = std::fs::remove_file(&raw_comfy_copy);
                    }
                }

                // Direct Panel Saving + Soften Body Faces:
                // Строго ДО любых очисток и ДО `embed_png_xaxix_metadata`:
                // 1) скачиваем отдельные чистые кадры PreviewImage ("650".."659") через /view?type=temp в `outputs/images/panels/<sheet_stem>/`
                // 2) при `soften_body_faces == true` применяем мягкий эллиптический blur только к склеенному листу `local_dest`.
                if !is_ephemeral_intermediate {
                    if let Some(ref workspace_dir) = resolved_workspace_dir {
                        let mut meta = meta_preview;
                        let is_video = is_video_early;
                        let elapsed_sec =
                            (generation_started_at.elapsed().as_secs_f64() * 10.0).round() / 10.0;

                        let mut saved_panels: Vec<crate::gallery::CharacterSheetPanel> = Vec::new();
                        if !is_video && !meta.expected_panels.is_empty() {
                            let sheet_stem = local_dest
                                .file_stem()
                                .and_then(|s| s.to_str())
                                .unwrap_or("sheet");
                            let panels_dir = crate::gallery::images_output_dir(workspace_dir)
                                .join("panels")
                                .join(sheet_stem);
                            let _ = std::fs::create_dir_all(&panels_dir);

                            for ep in &meta.expected_panels {
                                let matched_item = collected_node_outputs
                                    .iter()
                                    .find(|(nid, _)| nid.as_deref() == Some(ep.node_id.as_str()))
                                    .map(|(_, item)| item);
                                let Some(raw_item) = matched_item else {
                                    crate::logger::AppLogger::warn(
                                        "charsheet",
                                        &format!(
                                            "Не найден PreviewImage выход узла {} ({}) для сохранения отдельного кадра.",
                                            ep.node_id, ep.role
                                        ),
                                    );
                                    continue;
                                };
                                let fetch_item = ComfyOutputImage {
                                    filename: raw_item.filename.clone(),
                                    subfolder: raw_item.subfolder.clone(),
                                    r#type: if raw_item.r#type.trim().is_empty() {
                                        "temp".to_string()
                                    } else {
                                        raw_item.r#type.clone()
                                    },
                                    format: raw_item.format.clone(),
                                };
                                let panel_filename = format!("{:02}_{}.png", ep.order + 1, ep.role);
                                let panel_dest = panels_dir.join(&panel_filename);
                                match client.save_output_image(&fetch_item, &panel_dest).await {
                                    Ok(()) => {
                                        let (pw, ph) = crate::gallery::read_image_dimensions(&panel_dest);
                                        saved_panels.push(crate::gallery::CharacterSheetPanel {
                                            role: ep.role.clone(),
                                            group: ep.group.clone(),
                                            label_ru: ep.label_ru.clone(),
                                            path: panel_dest.to_string_lossy().to_string(),
                                            relative_path: format!("panels/{sheet_stem}/{panel_filename}"),
                                            width: if pw > 0 { pw } else { ep.width },
                                            height: if ph > 0 { ph } else { ep.height },
                                            headless: ep.headless,
                                            order: ep.order,
                                        });
                                    }
                                    Err(e) => {
                                        crate::logger::AppLogger::warn(
                                            "charsheet",
                                            &format!(
                                                "Не удалось скачать отдельный кадр {} ({}): {e}",
                                                ep.role, ep.node_id
                                            ),
                                        );
                                    }
                                }
                            }
                            if !saved_panels.is_empty() {
                                let has_any_body =
                                    saved_panels.iter().any(|p| p.role.starts_with("body_"));
                                let is_outfit4_sheet = saved_panels.iter().any(|p| p.headless)
                                    || matches!(
                                        meta.sidecar
                                            .as_ref()
                                            .and_then(|s| s.character_sheet_layout.as_deref()),
                                        Some("outfit_4" | "outfit4")
                                    );

                                if has_any_body {
                                    let layout_hint = meta
                                        .sidecar
                                        .as_ref()
                                        .and_then(|s| s.character_sheet_layout.as_deref());
                                    let bg_hint = meta
                                        .sidecar
                                        .as_ref()
                                        .and_then(|s| s.character_sheet_background.as_deref());
                                    let bg_is_gray = matches!(
                                        bg_hint.map(|s| s.trim().to_ascii_lowercase()).as_deref(),
                                        Some("gray" | "grey")
                                    );

                                    let body_panel_paths: Vec<String> = saved_panels
                                        .iter()
                                        .filter(|p| p.role.starts_with("body_"))
                                        .map(|p| p.path.clone())
                                        .collect();

                                    // Primary path: run neural semantic segmentation (fashn-ai/fashn-human-parser)
                                    // ONLY for `outfit_4` ("Одежда 4 ракурса"), where cleanly stripping head/neck is required.
                                    // For `basic_4` / `standard_5`, ComfyUI already renders a clean studio backdrop — running
                                    // FASHN FullBody cutout on `body_back` risks punching background holes into blonde hair/dark fur,
                                    // so we use non-destructive `normalize_full_body_panel` directly.
                                    let workspace_path_str = workspace_dir.to_string_lossy().to_string();
                                    let neural_ok = if is_outfit4_sheet {
                                        match run_neural_human_parse_postprocess(
                                            &app,
                                            workspace_path_str,
                                            body_panel_paths.clone(),
                                            true,
                                            bg_is_gray,
                                        )
                                        .await
                                        {
                                            Ok(()) => {
                                                for sp in saved_panels.iter_mut() {
                                                    if sp.role.starts_with("body_") {
                                                        let (pw, ph) = crate::gallery::read_image_dimensions(
                                                            Path::new(&sp.path),
                                                        );
                                                        if pw > 0 && ph > 0 {
                                                            sp.width = pw;
                                                            sp.height = ph;
                                                        }
                                                    }
                                                }
                                                crate::logger::AppLogger::info(
                                                    "charsheet",
                                                    &format!(
                                                        "FASHN Human Parser обработал {} панелей «Одежда 4 ракурса» (фон: {}).",
                                                        body_panel_paths.len(),
                                                        if bg_is_gray { "серый #D4D4D4" } else { "белый #FFFFFF" },
                                                    ),
                                                );
                                                true
                                            }
                                            Err(e) => {
                                                crate::logger::AppLogger::warn(
                                                    "charsheet",
                                                    &format!(
                                                        "FASHN Human Parser недоступен ({e}) — применён базовый резервный алгоритм. Установите «Сегментация тела и одежды (FASHN Human Parser)» в Настройках → Модели и компоненты."
                                                    ),
                                                );
                                                false
                                            }
                                        }
                                    } else {
                                        false
                                    };

                                    if !neural_ok {
                                        // Fallback path (when FASHN Human Parser is not yet installed):
                                        let mut head_hint_frac: Option<f32> = None;
                                        let mut panel_images: Vec<Option<image::RgbaImage>> =
                                            vec![None; saved_panels.len()];
                                        for (idx, sp) in saved_panels.iter().enumerate() {
                                            if sp.role.starts_with("body_") {
                                                if let Ok(dyn_im) = image::open(&sp.path) {
                                                    let mut rgba = dyn_im.to_rgba8();
                                                    if is_outfit4_sheet && sp.role != "body_side" {
                                                        let (cut_im, frac) =
                                                            enforce_outfit4_headless_cut(&rgba, false, None);
                                                        rgba = cut_im;
                                                        if head_hint_frac.is_none() && frac.is_some() {
                                                            head_hint_frac = frac;
                                                        }
                                                    }
                                                    panel_images[idx] = Some(rgba);
                                                }
                                            }
                                        }
                                        for (idx, sp) in saved_panels.iter_mut().enumerate() {
                                            if let Some(mut rgba) = panel_images[idx].take() {
                                                if is_outfit4_sheet && sp.role == "body_side" {
                                                    let (cut_im, _) = enforce_outfit4_headless_cut(
                                                        &rgba,
                                                        true,
                                                        head_hint_frac,
                                                    );
                                                    rgba = cut_im;
                                                }
                                                let norm = normalize_full_body_panel(&rgba);
                                                if norm.save(&sp.path).is_ok() {
                                                    sp.width = norm.width();
                                                    sp.height = norm.height();
                                                }
                                            }
                                        }
                                    }

                                    match restitch_character_sheet_from_panels(
                                        &local_dest,
                                        layout_hint,
                                        bg_hint,
                                        &saved_panels,
                                    ) {
                                        Ok((new_sw, new_sh)) => {
                                            if new_sw > 0 && new_sh > 0 {
                                                meta.width = Some(new_sw);
                                                meta.height = Some(new_sh);
                                            }
                                        }
                                        Err(e) => {
                                            crate::logger::AppLogger::warn("charsheet", &e);
                                        }
                                    }
                                }

                                crate::logger::AppLogger::info(
                                    "charsheet",
                                    &format!(
                                        "Сохранено {} чистых отдельных кадров карты в panels/{}/.",
                                        saved_panels.len(),
                                        sheet_stem
                                    ),
                                );
                            }
                        }

                        if !is_video && meta.soften_body_faces && !meta.body_face_blur_rects.is_empty() {
                            if let Err(e) = apply_soften_body_faces_neural_or_elliptical(
                                &app,
                                workspace_dir.to_string_lossy().to_string(),
                                local_dest.clone(),
                                meta.body_face_blur_rects.clone(),
                                meta.width.unwrap_or(0),
                                meta.height.unwrap_or(0),
                            )
                            .await
                            {
                                crate::logger::AppLogger::warn("charsheet", &e);
                            }
                        }

                        if !is_video {
                            let b_mode = crate::comic_bubbles::BubbleTextMode::from_opt_str(
                                meta.edit_bubble_text_mode.as_deref(),
                            );
                            if b_mode != crate::comic_bubbles::BubbleTextMode::Off {
                                if let Some(ref src_str) = meta.edit_bubble_source_path {
                                    let src_pb = PathBuf::from(src_str);
                                    let dst_pb = local_dest.clone();
                                    match tokio::task::spawn_blocking(move || {
                                        crate::comic_bubbles::apply_comic_bubble_postprocess(
                                            &src_pb, &dst_pb, b_mode,
                                        )
                                    })
                                    .await
                                    {
                                        Ok(Ok(cnt)) if cnt > 0 => {
                                            crate::logger::AppLogger::info(
                                                "comfy",
                                                &format!(
                                                    "Обработка текстовых облачков ({:?}): применено к {} облачкам/табличкам.",
                                                    b_mode, cnt
                                                ),
                                            );
                                        }
                                        Ok(Err(e)) => {
                                            crate::logger::AppLogger::warn("comfy", &e);
                                        }
                                        _ => {}
                                    }
                                }
                            }
                        }

                        if !saved_panels.is_empty() {
                            if let Some(ref mut sidecar) = meta.sidecar {
                                sidecar.character_sheet_panels = saved_panels;
                            }
                        }

                        if meta.apply_watermark {
                            let ws_str = workspace_dir.to_string_lossy().to_string();
                            let wm_png = crate::watermark::watermark_rendered_path(&ws_str);
                            if !wm_png.is_file() {
                                crate::logger::AppLogger::warn(
                                    "watermark",
                                    "Файл подписи watermark_rendered.png не найден — генерация сохранена без подписи.",
                                );
                            } else if let Ok(ws_cfg) = crate::downloader::load_workspace_config(&ws_str) {
                                let wm_cfg = ws_cfg.watermark;
                                let dst_pb = local_dest.clone();
                                let wm_res = tokio::task::spawn_blocking(move || {
                                    if is_video {
                                        crate::watermark::apply_watermark_to_video(&ws_str, &dst_pb, &dst_pb, &wm_png, &wm_cfg)
                                    } else {
                                        crate::watermark::apply_watermark_to_image(&dst_pb, &dst_pb, &wm_png, &wm_cfg)
                                    }
                                })
                                .await;
                                match wm_res {
                                    Ok(Ok(())) => {
                                        crate::logger::AppLogger::info("watermark", "Авторская подпись успешно наложена на финальный файл.");
                                    }
                                    Ok(Err(e)) => {
                                        crate::logger::AppLogger::warn("watermark", &format!("Не удалось наложить подпись: {e}"));
                                    }
                                    Err(e) => {
                                        crate::logger::AppLogger::warn("watermark", &format!("Ошибка задачи наложения подписи: {e}"));
                                    }
                                }
                            }
                        }

                        if is_video {
                            let posters_dir = crate::gallery::video_posters_output_dir(workspace_dir);
                            let _ = std::fs::create_dir_all(&posters_dir);
                            let stem = Path::new(&effective_filename)
                                .file_stem()
                                .and_then(|s| s.to_str())
                                .unwrap_or("video");
                            let poster_path = posters_dir.join(format!("{stem}_poster.png"));
                            let ffmpeg_bin = crate::downloader::resolve_ffmpeg_path(workspace_dir);
                            let thumbnail_path = if extract_video_poster_with_bin(&ffmpeg_bin, &local_dest, &poster_path).is_ok()
                                && poster_path.exists()
                            {
                                Some(poster_path.to_string_lossy().to_string())
                            } else {
                                None
                            };

                            let params = serde_json::json!({
                                "width": meta.width.unwrap_or(1280),
                                "height": meta.height.unwrap_or(720),
                                "loras": meta.loras,
                            });

                            if let Ok(rec) = crate::gallery::register_generated_video(
                                workspace_dir,
                                &local_dest.to_string_lossy(),
                                meta.prompt_ru.as_deref().unwrap_or_default(),
                                meta.prompt_en.as_deref().unwrap_or_default(),
                                meta.seed,
                                meta.duration,
                                thumbnail_path,
                                Some(params),
                            ) {
                                registered_asset_id = Some(rec.id);
                            }

                            if let Some(mut sidecar) = meta.sidecar {
                                sidecar.filename = effective_filename.clone();
                                sidecar.file_path = local_dest.to_string_lossy().to_string();
                                sidecar.created_at = crate::gallery::current_timestamp_iso();
                                sidecar.generation_time_sec = Some(elapsed_sec);
                                if let Err(e) = crate::gallery::embed_video_xaxix_metadata(
                                    workspace_dir,
                                    &local_dest,
                                    &sidecar,
                                ) {
                                    crate::logger::AppLogger::warn(
                                        "gallery",
                                        &format!("Не удалось вшить метаданные в MP4 ({e}), сохраняю запасной sidecar JSON."),
                                    );
                                    let _ = crate::gallery::write_generation_sidecar(&local_dest, &sidecar);
                                }
                            }
                        } else {
                            let (w, h) = crate::gallery::read_image_dimensions(&local_dest);
                            let asset_type = meta.asset_type.unwrap_or_else(|| {
                                crate::gallery::classify_asset_type_from_filename(&img.filename)
                            });
                            if let Ok(rec) = crate::gallery::register_generated_image_with_engine(
                                workspace_dir,
                                &img.filename,
                                &local_dest,
                                asset_type,
                                meta.prompt_ru,
                                meta.prompt_en,
                                meta.loras,
                                meta.seed,
                                w,
                                h,
                                meta.engine.clone(),
                            ) {
                                registered_asset_id = Some(rec.id);
                            }

                            if let Some(mut sidecar) = meta.sidecar {
                                sidecar.filename = img.filename.clone();
                                sidecar.file_path = local_dest.to_string_lossy().to_string();
                                sidecar.width = if w > 0 { w } else { sidecar.width };
                                sidecar.height = if h > 0 { h } else { sidecar.height };
                                sidecar.created_at = crate::gallery::current_timestamp_iso();
                                sidecar.generation_time_sec = Some(elapsed_sec);
                                let is_png = local_dest
                                    .extension()
                                    .and_then(|e| e.to_str())
                                    .map(|e| e.eq_ignore_ascii_case("png"))
                                    .unwrap_or(false);
                                if is_png {
                                    if let Err(e) = crate::gallery::embed_png_xaxix_metadata(&local_dest, &sidecar) {
                                        crate::logger::AppLogger::warn(
                                            "gallery",
                                            &format!("Не удалось вшить метаданные в PNG ({e}), сохраняю запасной sidecar JSON."),
                                        );
                                        let _ = crate::gallery::write_generation_sidecar(&local_dest, &sidecar);
                                    }
                                } else if let Err(e) = crate::gallery::write_generation_sidecar(&local_dest, &sidecar) {
                                    crate::logger::AppLogger::warn(
                                        "gallery",
                                        &format!("Не удалось записать конфиг генерации рядом с изображением: {e}"),
                                    );
                                }
                            }
                        }
                    }
                }
            }
        }

        let is_charswap_ff = job_id.starts_with("charswap_ff_");
        let is_video_gen = matches!(job_kind, ComfyJobKind::VideoGen);
        let _ = app.emit(
            "comfy-complete",
            ComfyCompletePayload {
                job_id,
                prompt_id,
                output_filename: saved_output_filename,
                output_path: saved_local_path,
                asset_id: registered_asset_id,
                images: final_images,
            },
        );
        if is_charswap_ff {
            free_comfy_memory(Some(&app), 8188, true).await;
        } else if is_video_gen {
            let mut sys = sysinfo::System::new();
            sys.refresh_memory();
            let avail_gb = sys.available_memory() as f64 / (1024.0 * 1024.0 * 1024.0);
            free_comfy_memory(Some(&app), 8188, avail_gb < 8.0).await;
        }
    })
}

/// Allocates a non-colliding file path in `out_dir` for `original_filename`.
/// Preserves ComfyUI's `_00001_` 5-digit counter pattern when present (e.g.
/// `XAXiX_Video_Ref2VA_00001_.mp4` -> `XAXiX_Video_Ref2VA_00002_.mp4`).
pub fn resolve_unique_output_path(out_dir: &Path, original_filename: &str) -> (PathBuf, String) {
    let direct = out_dir.join(original_filename);
    if !direct.exists() {
        return (direct, original_filename.to_string());
    }

    let path = Path::new(original_filename);
    let stem = path
        .file_stem()
        .and_then(|s| s.to_str())
        .unwrap_or(original_filename);
    let ext = path.extension().and_then(|s| s.to_str());

    // Pattern: `<prefix>_<digits>_` (standard ComfyUI SaveVideo / FastSaveVideo naming)
    if let Some(stripped_trailing) = stem.strip_suffix('_') {
        if let Some((prefix, digits)) = stripped_trailing.rsplit_once('_') {
            if !digits.is_empty() && digits.chars().all(|c| c.is_ascii_digit()) {
                let width = digits.len().max(5);
                let start = digits.parse::<u32>().unwrap_or(1).saturating_add(1);
                for n in start..start.saturating_add(99_999) {
                    let candidate_name = match ext {
                        Some(e) => format!("{prefix}_{n:0width$}_.{e}"),
                        None => format!("{prefix}_{n:0width$}_"),
                    };
                    let candidate_path = out_dir.join(&candidate_name);
                    if !candidate_path.exists() {
                        return (candidate_path, candidate_name);
                    }
                }
            }
        }
    }

    // Generic fallback: `<stem>_2.<ext>`, `<stem>_3.<ext>`, ...
    for n in 2u32..100_000 {
        let candidate_name = match ext {
            Some(e) => format!("{stem}_{n}.{e}"),
            None => format!("{stem}_{n}"),
        };
        let candidate_path = out_dir.join(&candidate_name);
        if !candidate_path.exists() {
            return (candidate_path, candidate_name);
        }
    }

    (direct, original_filename.to_string())
}

/// Fallback simulation runner for offline / mock mode testing.
/// Emits live progress and generates a placeholder image file so the UI is completely testable.
pub fn run_mock_generation(
    app: AppHandle,
    job_id: String,
    prompt_id: String,
    output_dir: PathBuf,
    hires_fix: bool,
    metadata: Option<GenerationMetadata>,
) -> tokio::task::JoinHandle<()> {
    tokio::spawn(async move {
        let total_steps = 9;
        for step in 1..=total_steps {
            tokio::time::sleep(Duration::from_millis(150)).await;
            let percent = (step as f32 / total_steps as f32) * 100.0;
            let _ = app.emit(
                "comfy-progress",
                ComfyProgressPayload {
                    job_id: job_id.clone(),
                    prompt_id: prompt_id.clone(),
                    node: Some("11".to_string()),
                    step,
                    total_steps,
                    phase: format!("Генерация ({step}/{total_steps})"),
                    percent,
                    preview: None,
                },
            );
        }

        if hires_fix {
            let hires_steps = 6;
            for step in 1..=hires_steps {
                tokio::time::sleep(Duration::from_millis(150)).await;
                let percent = (step as f32 / hires_steps as f32) * 100.0;
                let _ = app.emit(
                    "comfy-progress",
                    ComfyProgressPayload {
                        job_id: job_id.clone(),
                        prompt_id: prompt_id.clone(),
                        node: Some("38".to_string()),
                        step,
                        total_steps: hires_steps,
                        phase: format!("Улучшение деталей 2x ({step}/{hires_steps})"),
                        percent,
                        preview: None,
                    },
                );
            }
        }

        let _ = std::fs::create_dir_all(&output_dir);
        let filename = format!("mock_{}_{}.png", prompt_id, fastrand_u32());
        let file_path = output_dir.join(&filename);

        // 1x1 orange pixel PNG as mock image
        let dummy_png = [
            0x89, 0x50, 0x4e, 0x47, 0x0d, 0x0a, 0x1a, 0x0a, 0x00, 0x00, 0x00, 0x0d, 0x49, 0x48,
            0x44, 0x52, 0x00, 0x00, 0x00, 0x01, 0x00, 0x00, 0x00, 0x01, 0x08, 0x02, 0x00, 0x00,
            0x00, 0x90, 0x77, 0x53, 0xde, 0x00, 0x00, 0x00, 0x0c, 0x49, 0x44, 0x41, 0x54, 0x08,
            0xd7, 0x63, 0xf8, 0xcf, 0xc0, 0x00, 0x00, 0x03, 0x01, 0x01, 0x00, 0x18, 0xdd, 0x8d,
            0xb0, 0x00, 0x00, 0x00, 0x00, 0x49, 0x45, 0x4e, 0x44, 0xae, 0x42, 0x60, 0x82,
        ];
        let _ = std::fs::write(&file_path, dummy_png);

        let mut registered_asset_id: Option<String> = None;
        if let Some(workspace_dir) = output_dir.parent().and_then(|p| p.parent()) {
            let meta = metadata.clone().unwrap_or_default();
            let asset_type = meta.asset_type.unwrap_or_else(|| {
                crate::gallery::classify_asset_type_from_filename(&filename)
            });
            let prompt_en = meta.prompt_en.or_else(|| Some("Mock generated test image".to_string()));
            let seed = meta.seed.or(Some(42));
            if let Ok(rec) = crate::gallery::register_generated_image_with_engine(
                workspace_dir,
                &filename,
                &file_path,
                asset_type,
                meta.prompt_ru,
                prompt_en,
                meta.loras,
                seed,
                1024,
                1024,
                meta.engine,
            ) {
                registered_asset_id = Some(rec.id);
            }
        }

        let _ = app.emit(
            "comfy-complete",
            ComfyCompletePayload {
                job_id,
                prompt_id,
                output_filename: Some(filename.clone()),
                output_path: Some(file_path.to_string_lossy().to_string()),
                asset_id: registered_asset_id,
                images: vec![ComfyOutputImage {
                    filename,
                    subfolder: "".to_string(),
                    r#type: "output".to_string(),
                    format: None,
                }],
            },
        );
    })
}

/// Fallback simulation runner for offline / mock video generation testing.
/// Emits live progress across video diffusion, 32kHz audio synthesis, and H.264 MP4 combine,
/// creates a valid ISO base media MP4 container and poster thumbnail, and registers into the library.
pub fn run_mock_video_generation(
    app: AppHandle,
    job_id: String,
    prompt_id: String,
    output_dir: PathBuf,
    metadata: Option<GenerationMetadata>,
) -> tokio::task::JoinHandle<()> {
    tokio::spawn(async move {
        let sample_steps = 8;
        for step in 1..=sample_steps {
            tokio::time::sleep(Duration::from_millis(150)).await;
            let percent = (step as f32 / 10.0) * 100.0;
            let _ = app.emit(
                "comfy-progress",
                ComfyProgressPayload {
                    job_id: job_id.clone(),
                    prompt_id: prompt_id.clone(),
                    node: Some("11".to_string()),
                    step,
                    total_steps: sample_steps,
                    phase: format!("Генерация видео кадров MiniMax H3 ({step}/{sample_steps})"),
                    percent,
                    preview: None,
                },
            );
        }

        // Step 9: Audio synthesis
        tokio::time::sleep(Duration::from_millis(150)).await;
        let _ = app.emit(
            "comfy-progress",
            ComfyProgressPayload {
                job_id: job_id.clone(),
                prompt_id: prompt_id.clone(),
                node: Some("45".to_string()),
                step: 9,
                total_steps: 10,
                phase: "Синтез стереозвука 32 кГц".to_string(),
                percent: 90.0,
                preview: None,
            },
        );

        // Step 10: Video combine H.264 MP4
        tokio::time::sleep(Duration::from_millis(150)).await;
        let _ = app.emit(
            "comfy-progress",
            ComfyProgressPayload {
                job_id: job_id.clone(),
                prompt_id: prompt_id.clone(),
                node: Some("50".to_string()),
                step: 10,
                total_steps: 10,
                phase: "Сборка H.264 MP4 (VHS_VideoCombine)".to_string(),
                percent: 100.0,
                preview: None,
            },
        );

        let _ = std::fs::create_dir_all(&output_dir);
        let filename = format!("mock_video_{}_{}.mp4", prompt_id, fastrand_u32());
        let file_path = output_dir.join(&filename);

        // Minimal ISO MP4 binary (ftyp + moov + mdat)
        let mut mp4_bytes = Vec::new();
        mp4_bytes.extend_from_slice(&[0x00, 0x00, 0x00, 0x18]);
        mp4_bytes.extend_from_slice(b"ftyp");
        mp4_bytes.extend_from_slice(b"mp42");
        mp4_bytes.extend_from_slice(&[0x00, 0x00, 0x02, 0x00]);
        mp4_bytes.extend_from_slice(b"isommp42");
        mp4_bytes.extend_from_slice(&[0x00, 0x00, 0x00, 0x08]);
        mp4_bytes.extend_from_slice(b"moov");
        mp4_bytes.extend_from_slice(&[0x00, 0x00, 0x00, 0x10]);
        mp4_bytes.extend_from_slice(b"mdat");
        mp4_bytes.extend_from_slice(&[0x00, 0x00, 0x00, 0x01, 0x67, 0x42, 0xc0, 0x1e]);

        let _ = std::fs::write(&file_path, &mp4_bytes);

        let mut registered_asset_id: Option<String> = None;

        if let Some(workspace_dir) = output_dir.parent().and_then(|p| p.parent()) {
            let posters_dir = crate::gallery::video_posters_output_dir(workspace_dir);
            let _ = std::fs::create_dir_all(&posters_dir);
            let poster_filename = format!("mock_poster_{}_{}.png", prompt_id, fastrand_u32());
            let poster_path = posters_dir.join(&poster_filename);

            // 1x1 orange pixel PNG as poster
            let dummy_png = [
                0x89, 0x50, 0x4e, 0x47, 0x0d, 0x0a, 0x1a, 0x0a, 0x00, 0x00, 0x00, 0x0d, 0x49, 0x48,
                0x44, 0x52, 0x00, 0x00, 0x00, 0x01, 0x00, 0x00, 0x00, 0x01, 0x08, 0x02, 0x00, 0x00,
                0x00, 0x90, 0x77, 0x53, 0xde, 0x00, 0x00, 0x00, 0x0c, 0x49, 0x44, 0x41, 0x54, 0x08,
                0xd7, 0x63, 0xf8, 0xcf, 0xc0, 0x00, 0x00, 0x03, 0x01, 0x01, 0x00, 0x18, 0xdd, 0x8d,
                0xb0, 0x00, 0x00, 0x00, 0x00, 0x49, 0x45, 0x4e, 0x44, 0xae, 0x42, 0x60, 0x82,
            ];
            let _ = std::fs::write(&poster_path, &dummy_png);
            let thumbnail_path = Some(poster_path.to_string_lossy().to_string());

            let meta = metadata.unwrap_or_default();
            let duration = meta.duration.or(Some(5.0));
            let params = serde_json::json!({
                "width": meta.width.unwrap_or(1280),
                "height": meta.height.unwrap_or(720),
                "loras": meta.loras,
            });

            if let Ok(rec) = crate::gallery::register_generated_video(
                workspace_dir,
                &file_path.to_string_lossy(),
                meta.prompt_ru.as_deref().unwrap_or_default(),
                meta.prompt_en.as_deref().unwrap_or_default(),
                meta.seed,
                duration,
                thumbnail_path,
                Some(params),
            ) {
                registered_asset_id = Some(rec.id);
            }
        }

        let comfy_output = ComfyOutputImage {
            filename: filename.clone(),
            subfolder: "".to_string(),
            r#type: "output".to_string(),
            format: Some("video/h264-mp4".to_string()),
        };

        let _ = app.emit(
            "comfy-complete",
            ComfyCompletePayload {
                job_id,
                prompt_id,
                output_filename: Some(filename),
                output_path: Some(file_path.to_string_lossy().to_string()),
                asset_id: registered_asset_id,
                images: vec![comfy_output],
            },
        );
    })
}

/// Filters and prioritizes ComfyUI node outputs so intermediate/input previews (e.g. `LoadVideo`
/// emitting `type: "input"`) are NEVER captured as final generation results.
/// Filters strictly for `item.r#type == "output"` (falling back to non-input items only if empty)
/// and prioritizes canonical save nodes `"50"` (`SaveVideo`) and `"13"` (`SaveImage`).
pub fn select_final_comfy_outputs(
    node_outputs: &[(Option<String>, ComfyOutputImage)],
) -> Vec<ComfyOutputImage> {
    let non_input: Vec<(usize, &Option<String>, &ComfyOutputImage)> = node_outputs
        .iter()
        .enumerate()
        .filter(|(_, (_, item))| !item.r#type.eq_ignore_ascii_case("input"))
        .map(|(idx, (node_id, item))| (idx, node_id, item))
        .collect();

    let has_real_output = non_input
        .iter()
        .any(|(_, _, item)| item.r#type.eq_ignore_ascii_case("output"));

    let mut selected: Vec<(u8, usize, ComfyOutputImage)> = non_input
        .into_iter()
        .filter(|(_, _, item)| !has_real_output || item.r#type.eq_ignore_ascii_case("output"))
        .map(|(idx, node_id, item)| {
            let priority = match node_id.as_deref() {
                Some("50") => 0,
                Some("13") => 1,
                _ => 2,
            };
            (priority, idx, item.clone())
        })
        .collect();

    selected.sort_by_key(|(prio, idx, _)| (*prio, *idx));
    selected.into_iter().map(|(_, _, item)| item).collect()
}

/// Awaits completion of a single queued ComfyUI `prompt_id` over WebSocket (with `/history` fallback),
/// reporting live phase & fraction `[0.0 .. 1.0]` to `on_progress`.
pub async fn wait_for_prompt_with_progress<F>(
    client: &ComfyClient,
    client_id: &str,
    prompt_id: &str,
    primary_node_label: Option<&str>,
    mut on_progress: F,
) -> Result<Vec<ComfyOutputImage>, String>
where
    F: FnMut(u32, u32, &str, f32),
{
    let ws_base = client
        .base_url
        .replace("https://", "wss://")
        .replace("http://", "ws://");
    let ws_url = format!("{ws_base}/ws?clientId={client_id}");
    let mut current_phase = "Подготовка видео...".to_string();

    if let Ok((ws_stream, _)) = connect_async(&ws_url).await {
        let (_write, mut read) = ws_stream.split();
        while let Some(msg_res) = read.next().await {
            let Ok(msg) = msg_res else {
                break;
            };
            let Message::Text(text) = msg else {
                continue;
            };
            let Ok(parsed) = serde_json::from_str::<serde_json::Value>(&text) else {
                continue;
            };
            let msg_type = parsed.get("type").and_then(|v| v.as_str()).unwrap_or("");
            let data = parsed.get("data").cloned().unwrap_or(serde_json::Value::Null);
            let target_prompt = data.get("prompt_id").and_then(|v| v.as_str());

            match msg_type {
                "executing" => {
                    let is_ours = target_prompt == Some(prompt_id);
                    let node_opt = data.get("node").and_then(|v| v.as_str());
                    if is_ours && node_opt.is_none() {
                        // Execution finished for this prompt
                        break;
                    }
                    if is_ours || (target_prompt.is_none() && node_opt.is_some()) {
                        let (next_phase, frac) =
                            resolve_wait_node_phase(node_opt, primary_node_label);
                        if let Some(p) = next_phase {
                            current_phase = p;
                        }
                        on_progress(0, 0, &current_phase, frac);
                    }
                }
                "progress" => {
                    let is_ours = target_prompt.is_none() || target_prompt == Some(prompt_id);
                    if is_ours {
                        let step = data.get("value").and_then(|v| v.as_u64()).unwrap_or(0) as u32;
                        let total = data.get("max").and_then(|v| v.as_u64()).unwrap_or(1).max(1) as u32;
                        let frac = 0.35 + (step as f32 / total as f32).clamp(0.0, 1.0) * 0.50;
                        on_progress(step, total, &current_phase, frac);
                    }
                }
                "execution_interrupted" => {
                    if target_prompt.is_none() || target_prompt == Some(prompt_id) {
                        return Err("Остановлено пользователем".to_string());
                    }
                }
                "execution_error" => {
                    if target_prompt.is_none() || target_prompt == Some(prompt_id) {
                        let err_msg = data
                            .get("exception_message")
                            .and_then(|v| v.as_str())
                            .unwrap_or("Ошибка выполнения ComfyUI");
                        return Err(err_msg.to_string());
                    }
                }
                _ => {}
            }
        }
    }

    // Fetch outputs from ComfyUI /history (short retry loop in case history flushes a moment later)
    for _ in 0..8 {
        if let Ok(Some(hist)) = client.get_history(prompt_id).await {
            let mut pairs: Vec<(Option<String>, ComfyOutputImage)> = Vec::new();
            if let Some(outputs_map) = hist.outputs {
                for (nid, out) in outputs_map {
                    for item in out.all_items() {
                        pairs.push((Some(nid.clone()), item));
                    }
                }
            }
            let selected = select_final_comfy_outputs(&pairs);
            if !selected.is_empty() {
                return Ok(selected);
            }
        }
        tokio::time::sleep(std::time::Duration::from_millis(500)).await;
    }

    Err(format!(
        "ComfyUI завершил сегмент ({prompt_id}), но выходной видеофайл не найден в истории."
    ))
}

/// Awaits completion of a single image/crop ComfyUI `prompt_id` (ending in `PreviewImage` or `SaveImage`)
/// over WebSocket with `/history` fallback, invoking `on_step(step, max_steps)` for live progress.
pub async fn wait_for_image_prompt_with_progress<F>(
    client: &ComfyClient,
    client_id: &str,
    prompt_id: &str,
    mut on_step: F,
) -> Result<ComfyOutputImage, String>
where
    F: FnMut(u32, u32),
{
    let ws_base = client
        .base_url
        .replace("https://", "wss://")
        .replace("http://", "ws://");
    let ws_url = format!("{ws_base}/ws?clientId={client_id}");

    if let Ok((ws_stream, _)) = connect_async(&ws_url).await {
        let (_write, mut read) = ws_stream.split();
        while let Some(msg_res) = read.next().await {
            let Ok(msg) = msg_res else {
                break;
            };
            let Message::Text(text) = msg else {
                continue;
            };
            let Ok(parsed) = serde_json::from_str::<serde_json::Value>(&text) else {
                continue;
            };
            let msg_type = parsed.get("type").and_then(|v| v.as_str()).unwrap_or("");
            let data = parsed.get("data").cloned().unwrap_or(serde_json::Value::Null);
            let target_prompt = data.get("prompt_id").and_then(|v| v.as_str());

            match msg_type {
                "executing" => {
                    if target_prompt == Some(prompt_id)
                        && data.get("node").and_then(|v| v.as_str()).is_none()
                    {
                        break;
                    }
                }
                "progress" => {
                    let is_ours = target_prompt == Some(prompt_id) || target_prompt.is_none();
                    if is_ours {
                        let val = data.get("value").and_then(|v| v.as_u64()).unwrap_or(0) as u32;
                        let max = data.get("max").and_then(|v| v.as_u64()).unwrap_or(1).max(1) as u32;
                        on_step(val, max);
                    }
                }
                "execution_error" => {
                    if target_prompt == Some(prompt_id) || target_prompt.is_none() {
                        let msg = data
                            .get("exception_message")
                            .and_then(|v| v.as_str())
                            .unwrap_or("Ошибка выполнения ComfyUI");
                        return Err(msg.to_string());
                    }
                }
                "execution_interrupted" => {
                    if target_prompt == Some(prompt_id) || target_prompt.is_none() {
                        return Err("Детализация отменена пользователем.".to_string());
                    }
                }
                _ => {}
            }
        }
    }

    for _ in 0..40 {
        if let Ok(Some(entry)) = client.get_history(prompt_id).await {
            if let Some(status) = entry.status.as_ref() {
                if status.status_str.as_deref() == Some("error") {
                    return Err(if crate::i18n::is_en(crate::i18n::current_ui_language()) {
                        format!("ComfyUI failed ({prompt_id}).")
                    } else {
                        format!("ComfyUI завершился с ошибкой ({prompt_id}).")
                    });
                }
            }
            if let Some(outputs) = entry.outputs.as_ref() {
                if let Some(out_13) = outputs.get("13") {
                    if let Some(img) = out_13.all_items().into_iter().next() {
                        return Ok(img);
                    }
                }
                for (_node_id, node_out) in outputs {
                    if let Some(img) = node_out.all_items().into_iter().next() {
                        return Ok(img);
                    }
                }
            }
        }
        tokio::time::sleep(std::time::Duration::from_millis(250)).await;
    }

    Err(format!(
        "ComfyUI завершил детализацию ({prompt_id}), но изображение не найдено в истории."
    ))
}

fn fastrand_u32() -> u32 {
    let now = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .unwrap_or_default();
    (now.as_nanos() & 0xFFFFFFFF) as u32
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_parse_binary_preview_invalid() {
        assert_eq!(parse_binary_preview(&[]), None);
        assert_eq!(parse_binary_preview(&[0, 1, 2]), None);
        // Event type 2 (not 1)
        let data = [0, 0, 0, 2, 0, 0, 0, 1, 10, 20, 30];
        assert_eq!(parse_binary_preview(&data), None);
    }

    #[test]
    fn test_parse_binary_preview_jpeg() {
        // Event type 1 (preview), format 1 (jpeg)
        let mut data = vec![0, 0, 0, 1, 0, 0, 0, 1];
        data.extend_from_slice(b"fake-jpeg-bytes");
        let result = parse_binary_preview(&data);
        assert!(result.is_some());
        let url = result.unwrap();
        assert!(url.starts_with("data:image/jpeg;base64,"));
    }

    #[test]
    fn test_parse_binary_preview_png() {
        // Event type 1 (preview), format 2 (png)
        let mut data = vec![0, 0, 0, 1, 0, 0, 0, 2];
        data.extend_from_slice(b"fake-png-bytes");
        let result = parse_binary_preview(&data);
        assert!(result.is_some());
        let url = result.unwrap();
        assert!(url.starts_with("data:image/png;base64,"));
    }

    #[test]
    fn test_comfy_client_url_normalization() {
        let client = ComfyClient::new(Some("http://127.0.0.1:8188/"));
        assert_eq!(client.base_url, "http://127.0.0.1:8188");

        let client_default = ComfyClient::new(None);
        assert_eq!(client_default.base_url, DEFAULT_COMFY_URL);
    }

    #[test]
    fn test_generation_metadata_struct() {
        let meta = GenerationMetadata {
            prompt_ru: Some("Портрет девушки".to_string()),
            prompt_en: Some("Portrait of a girl".to_string()),
            loras: vec!["RealismSlider-v1.safetensors".to_string()],
            seed: Some(12345),
            asset_type: Some(crate::gallery::AssetType::CharacterSheet),
            duration: Some(5.0),
            width: Some(1280),
            height: Some(720),
            engine: Some("moody_v8".to_string()),
            sidecar: None,
            ..Default::default()
        };
        assert_eq!(meta.prompt_ru.as_deref(), Some("Портрет девушки"));
        assert_eq!(meta.prompt_en.as_deref(), Some("Portrait of a girl"));
        assert_eq!(meta.loras.len(), 1);
        assert_eq!(meta.seed, Some(12345));
        assert_eq!(meta.asset_type, Some(crate::gallery::AssetType::CharacterSheet));
        assert_eq!(meta.duration, Some(5.0));
        assert_eq!(meta.width, Some(1280));
        assert_eq!(meta.height, Some(720));
    }

    #[test]
    fn test_comfy_history_output_all_items_videos_and_gifs() {
        let json_str = r#"{
            "images": [{"filename": "sample.png", "subfolder": "", "type": "output"}],
            "gifs": [{"filename": "sample.gif", "subfolder": "", "type": "output"}],
            "videos": [{"filename": "sample.mp4", "subfolder": "", "type": "output", "format": "video/h264-mp4"}]
        }"#;

        let history_out: ComfyHistoryOutput = serde_json::from_str(json_str).unwrap();
        let all = history_out.all_items();
        assert_eq!(all.len(), 3);
        assert_eq!(all[0].filename, "sample.png");
        assert_eq!(all[1].filename, "sample.gif");
        assert_eq!(all[2].filename, "sample.mp4");
        assert_eq!(all[2].format.as_deref(), Some("video/h264-mp4"));
    }

    #[test]
    fn test_select_final_comfy_outputs_ignores_load_video_input_and_prioritizes_save_nodes() {
        let input_preview = ComfyOutputImage {
            filename: "ref_clip.mp4".to_string(),
            subfolder: String::new(),
            r#type: "input".to_string(),
            format: Some("video/h264-mp4".to_string()),
        };
        let temp_preview = ComfyOutputImage {
            filename: "preview_tmp.png".to_string(),
            subfolder: String::new(),
            r#type: "temp".to_string(),
            format: None,
        };
        let other_output = ComfyOutputImage {
            filename: "aux_output.png".to_string(),
            subfolder: String::new(),
            r#type: "output".to_string(),
            format: None,
        };
        let save_video_output = ComfyOutputImage {
            filename: "XAXiX_Video_Ref2VA_00001_.mp4".to_string(),
            subfolder: String::new(),
            r#type: "output".to_string(),
            format: Some("video/h264-mp4".to_string()),
        };

        let selected = select_final_comfy_outputs(&[
            (Some("241".to_string()), input_preview.clone()),
            (Some("99".to_string()), temp_preview.clone()),
            (Some("88".to_string()), other_output.clone()),
            (Some("50".to_string()), save_video_output.clone()),
        ]);

        assert_eq!(selected.len(), 2);
        assert_eq!(selected[0].filename, "XAXiX_Video_Ref2VA_00001_.mp4");
        assert_eq!(selected[1].filename, "aux_output.png");

        // Input-only list must NEVER be returned as final output
        let only_input = select_final_comfy_outputs(&[(Some("241".to_string()), input_preview)]);
        assert!(only_input.is_empty());

        // Fallback to temp when no "output" exists
        let only_temp = select_final_comfy_outputs(&[(Some("99".to_string()), temp_preview)]);
        assert_eq!(only_temp.len(), 1);
        assert_eq!(only_temp[0].filename, "preview_tmp.png");
    }

    #[test]
    fn test_resolve_unique_output_path_increments_comfy_counter() {
        let tmp = std::env::temp_dir().join(format!(
            "xaxix_unique_out_{}",
            std::time::SystemTime::now()
                .duration_since(std::time::UNIX_EPOCH)
                .unwrap_or_default()
                .as_nanos()
        ));
        let _ = std::fs::create_dir_all(&tmp);

        // First file does not exist -> keeps original name
        let (p1, n1) = resolve_unique_output_path(&tmp, "XAXiX_Video_Ref2VA_00001_.mp4");
        assert_eq!(n1, "XAXiX_Video_Ref2VA_00001_.mp4");
        std::fs::write(&p1, b"v1").unwrap();

        // Second file with same ComfyUI name -> increments to 00002_
        let (p2, n2) = resolve_unique_output_path(&tmp, "XAXiX_Video_Ref2VA_00001_.mp4");
        assert_eq!(n2, "XAXiX_Video_Ref2VA_00002_.mp4");
        assert_eq!(p2, tmp.join("XAXiX_Video_Ref2VA_00002_.mp4"));
        std::fs::write(&p2, b"v2").unwrap();

        // Third -> 00003_
        let (_, n3) = resolve_unique_output_path(&tmp, "XAXiX_Video_Ref2VA_00001_.mp4");
        assert_eq!(n3, "XAXiX_Video_Ref2VA_00003_.mp4");

        // Non-ComfyUI filename -> generic _2 suffix
        std::fs::write(tmp.join("clip.mp4"), b"c1").unwrap();
        let (_, n4) = resolve_unique_output_path(&tmp, "clip.mp4");
        assert_eq!(n4, "clip_2.mp4");

        let _ = std::fs::remove_dir_all(&tmp);
    }

    #[test]
    fn test_apply_soften_body_faces_elliptical_smooth_mask_and_edge_preservation() {
        let tmp = std::env::temp_dir().join(format!(
            "xaxix_soften_blur_{}",
            std::time::SystemTime::now()
                .duration_since(std::time::UNIX_EPOCH)
                .unwrap_or_default()
                .as_nanos()
        ));
        let _ = std::fs::create_dir_all(&tmp);
        let sheet_path = tmp.join("sheet.png");

        // Build 400x800 checkerboard image so blur contrast is measurable
        let w = 400u32;
        let h = 800u32;
        let mut img = image::RgbaImage::new(w, h);
        for y in 0..h {
            for x in 0..w {
                let c = if ((x / 4) + (y / 4)) % 2 == 0 { 240u8 } else { 20u8 };
                img.put_pixel(x, y, image::Rgba([c, c, c, 255]));
            }
        }
        img.save(&sheet_path).unwrap();

        apply_soften_body_faces_elliptical(&sheet_path, &[(0, 0, w, h)], w, h).unwrap();

        let out = image::open(&sheet_path).unwrap().to_rgba8();
        // Outside ellipse (bottom-right corner of figure torso/legs): 100% untouched
        let untouched = out.get_pixel(350, 700);
        let expected_untouched = if ((350 / 4) + (700 / 4)) % 2 == 0 { 240u8 } else { 20u8 };
        assert_eq!(untouched[0], expected_untouched);

        // Inside core head ellipse (cx=200, cy=84): smoothed toward midpoint ~130
        let center_px = out.get_pixel(200, 84);
        assert!(
            center_px[0] > 60 && center_px[0] < 200,
            "Head ROI center must be blurred toward ~130, got {}",
            center_px[0]
        );

        let _ = std::fs::remove_dir_all(&tmp);
    }

    #[test]
    fn test_normalize_full_body_panels_scale_and_floor_alignment() {
        let w = 448u32;
        let h = 1024u32;
        let mk_figure = |top_y: u32, bot_y: u32| -> image::RgbaImage {
            let mut img = image::RgbaImage::from_pixel(w, h, image::Rgba([255, 255, 255, 255]));
            let fig_h = bot_y - top_y;
            for y in top_y..bot_y {
                let rel = (y - top_y) as f32 / fig_h as f32;
                let half_w = if rel < 0.12 {
                    28
                } else if rel < 0.17 {
                    14
                } else if rel < 0.55 {
                    62
                } else {
                    44
                };
                for x in (w / 2 - half_w)..(w / 2 + half_w) {
                    img.put_pixel(x, y, image::Rgba([45, 70, 120, 255]));
                }
            }
            img
        };

        // Tall high-margin vs small high-margin figures
        let tall_in = mk_figure(40, 990);
        let short_in = mk_figure(220, 820);

        let tall_out = normalize_full_body_panel(&tall_in);
        let short_out = normalize_full_body_panel(&short_in);

        let measure_span = |im: &image::RgbaImage| -> (u32, u32) {
            let bg = sample_border_bg_color(im);
            let mut y0 = u32::MAX;
            let mut y1 = 0u32;
            for y in 0..im.height() {
                if (0..im.width()).any(|x| is_fg_pixel_against_bg(im.get_pixel(x, y), bg)) {
                    y0 = y0.min(y);
                    y1 = y1.max(y);
                }
            }
            (y0, y1)
        };

        let (t0, t1) = measure_span(&tall_out);
        let (s0, s1) = measure_span(&short_out);

        // Both must match target height (~87% of 1024 = ~891px) and align bottom floor line within 2px
        let tall_fg_h = t1 - t0 + 1;
        let short_fg_h = s1 - s0 + 1;
        assert!((tall_fg_h as i32 - 891).abs() <= 4, "tall_fg_h={tall_fg_h}");
        assert!((short_fg_h as i32 - 891).abs() <= 4, "short_fg_h={short_fg_h}");
        assert!((t1 as i32 - s1 as i32).abs() <= 2, "Floor mismatch: t1={t1}, s1={s1}");
    }

    #[test]
    fn test_enforce_outfit4_headless_cut_removes_head_and_stump() {
        let w = 448u32;
        let h = 1024u32;

        // 1. Synthetic full figure WITH a head + neck + wide shoulders (like FLUX Klein 9B output)
        let mut with_head = image::RgbaImage::from_pixel(w, h, image::Rgba([255, 255, 255, 255]));
        for y in 80..960 {
            let rel = (y - 80) as f32 / 880.0;
            let half_w = if rel < 0.11 {
                34 // head
            } else if rel < 0.15 {
                15 // neck valley
            } else if rel < 0.55 {
                68 // broad shoulders/torso
            } else {
                46 // legs
            };
            for x in (w / 2 - half_w)..(w / 2 + half_w) {
                with_head.put_pixel(x, y, image::Rgba([60, 80, 110, 255]));
            }
        }

        let (cut_img, frac) = enforce_outfit4_headless_cut(&with_head, false, None);
        assert!(frac.is_some(), "Full figure with head must return cut fraction hint");
        let bg_w = sample_border_bg_color(&cut_img);
        // Verify head region (y = 80..200) is cleanly masked while torso (y = 260) remains intact
        let has_head_pixels = (80..200).any(|y| (0..w).any(|x| is_fg_pixel_against_bg(cut_img.get_pixel(x, y), bg_w)));
        assert!(!has_head_pixels, "Head pixels must be completely removed above collar cut");
        let has_torso_pixels = (0..w).any(|x| is_fg_pixel_against_bg(cut_img.get_pixel(x, 260), bg_w));
        assert!(has_torso_pixels, "Torso below shoulders must remain intact");

        // 2. Synthetic Qwen rear view or bearded 3/4 view on GRAY background (#D4D4D4) where beard/chin sticks up y=0..90 above wide shoulders y=90..960
        let gray_bg = [212u8, 212, 212];
        let mut rear_stump = image::RgbaImage::from_pixel(w, h, image::Rgba([gray_bg[0], gray_bg[1], gray_bg[2], 255]));
        for y in 0..960 {
            let half_w = if y < 90 { 26 } else if y < 520 { 68 } else { 46 };
            for x in (w / 2 - half_w)..(w / 2 + half_w) {
                rear_stump.put_pixel(x, y, image::Rgba([70, 55, 50, 255]));
            }
        }
        let (stump_cut, _) = enforce_outfit4_headless_cut(&rear_stump, false, frac);
        let has_stump_pixels = (0..88).any(|y| (0..w).any(|x| is_fg_pixel_against_bg(stump_cut.get_pixel(x, y), gray_bg)));
        assert!(!has_stump_pixels, "Protruding beard/neck stump must be trimmed cleanly down to collar");
        assert_eq!(stump_cut.get_pixel(w / 2, 10), &image::Rgba([212, 212, 212, 255]), "Mask must match gray studio background seamlessly");
        assert!(
            (0..w).any(|x| is_fg_pixel_against_bg(stump_cut.get_pixel(x, 220), gray_bg)),
            "Shoulders/back torso must remain intact"
        );
    }

    #[test]
    fn test_resolve_wait_node_phase_uses_primary_label() {
        let (phase_rem, frac_rem) =
            resolve_wait_node_phase(Some("11"), Some("Ремастер 2K (генерация)"));
        assert_eq!(phase_rem.as_deref(), Some("Ремастер 2K (генерация)"));
        assert!((frac_rem - 0.38).abs() < 1e-6);

        let (phase_def, _) = resolve_wait_node_phase(Some("11"), None);
        assert_eq!(phase_def.as_deref(), Some("Генерация"));
    }

    #[test]
    fn test_resolve_ws_node_phase_avoids_node_id_collisions() {
        let empty = HashMap::new();

        assert_eq!(
            resolve_ws_node_phase(ComfyJobKind::Remaster, "11", &empty).as_deref(),
            Some("Ремастер 2K (генерация)")
        );
        assert_eq!(
            resolve_ws_node_phase(ComfyJobKind::CharSwap, "11", &empty).as_deref(),
            Some("Замена персонажа (генерация)")
        );
        assert_eq!(
            resolve_ws_node_phase(ComfyJobKind::ImageGen, "11", &empty).as_deref(),
            Some("Генерация")
        );

        assert_eq!(
            resolve_ws_node_phase(ComfyJobKind::ImageEdit, "50", &empty).as_deref(),
            Some("Загрузка изображения...")
        );
        assert_eq!(
            resolve_ws_node_phase(ComfyJobKind::VideoGen, "50", &empty).as_deref(),
            Some("Сборка видео MP4")
        );

        assert_eq!(
            resolve_ws_node_phase(ComfyJobKind::ImageGen, "41", &empty).as_deref(),
            Some("Подготовка промпта...")
        );
        assert_eq!(
            resolve_ws_node_phase(ComfyJobKind::VideoGen, "41", &empty).as_deref(),
            Some("Улучшение видео")
        );

        assert_eq!(
            resolve_ws_node_phase(ComfyJobKind::ImageEdit, "60", &empty).as_deref(),
            Some("Обработка маски...")
        );
        assert_eq!(
            resolve_ws_node_phase(ComfyJobKind::ImageGen, "60", &empty).as_deref(),
            Some("Повышение чёткости...")
        );

        assert_eq!(
            resolve_ws_node_phase(ComfyJobKind::VideoGen, "36", &empty).as_deref(),
            Some("Подготовка видео-латента...")
        );
        assert_eq!(
            resolve_ws_node_phase(ComfyJobKind::Upscale, "36", &empty).as_deref(),
            Some("Повышение чёткости...")
        );
    }

    #[test]
    fn test_format_comfy_prompt_error_extracts_node_errors() {
        let json_body = r#"{
            "error": {"message": "Prompt outputs failed validation"},
            "node_errors": {
                "12": {
                    "class_type": "UNETLoader",
                    "errors": [{"message": "Value not in list", "details": "unet_name: 'qwen.safetensors' not in []"}]
                }
            }
        }"#;
        let formatted = format_comfy_prompt_error(400, json_body);
        assert!(formatted.contains("ComfyUI error 400"));
        assert!(formatted.contains("Prompt outputs failed validation"));
        assert!(formatted.contains("#12 UNETLoader"));
        assert!(formatted.contains("Value not in list"));
        assert!(formatted.contains("qwen.safetensors"));

        let plain = format_comfy_prompt_error(500, "Internal Server Error");
        assert_eq!(plain, "ComfyUI returned error 500: Internal Server Error");
    }
}
