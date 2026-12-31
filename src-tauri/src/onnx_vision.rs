use base64::Engine;
use serde::{Deserialize, Serialize};
use std::fs;
use std::io::{BufRead, BufReader, BufWriter, Write};
use std::path::{Path, PathBuf};
use std::process::{Child, ChildStdin, ChildStdout, Command, Stdio};
use std::sync::{Arc, Mutex};
use uuid::Uuid;

use crate::process_manager::ProcessRegistry;

const ONNX_VISION_WORKER_SCRIPT: &str =
    include_str!("../../resources/scripts/onnx_vision_worker.py");

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct OnnxVisionStatus {
    pub sam3_installed: bool,
    pub migan_installed: bool,
    pub censor_detector_installed: bool,
    pub worker_running: bool,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct DetectCensorRequest {
    pub workspace_path: String,
    pub image_source: String,
    #[serde(default)]
    pub censor_type: Option<String>,
    #[serde(default)]
    pub conf_threshold: Option<f32>,
    #[serde(default)]
    pub ui_language: Option<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct DetectCensorResponse {
    pub mask_data_url: String,
    pub detector_used: String,
    pub coverage_percent: f32,
    pub is_empty: bool,
    pub elapsed_ms: u64,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Sam3SegmentRequest {
    pub workspace_path: String,
    pub image_source: String,
    #[serde(default)]
    pub text: Option<String>,
    #[serde(default)]
    pub point: Option<[f32; 2]>,
    #[serde(default)]
    pub threshold: Option<f32>,
    #[serde(default)]
    pub ui_language: Option<String>,
}

/// Returns `true` when the SAM3 query contains Cyrillic characters and needs RU→EN dictionary mapping.
pub fn sam3_needs_ru_translation(text: &str) -> bool {
    text.chars().any(|c| ('\u{0400}'..='\u{04FF}').contains(&c))
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Sam3SegmentResponse {
    pub mask_data_url: String,
    pub coverage_percent: f32,
    pub is_empty: bool,
    pub cached: bool,
    pub elapsed_ms: u64,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct MiganEraseRequest {
    pub workspace_path: String,
    pub image_source: String,
    pub mask_data_url: String,
    #[serde(default)]
    pub ui_language: Option<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct MiganEraseResponse {
    pub output_path: String,
    pub output_filename: String,
    pub asset_id: Option<String>,
    pub width: u32,
    pub height: u32,
    pub elapsed_ms: u64,
}

/// Returns the next sequential PNG path in `out_dir` using `<prefix>_00001_.png` format.
pub fn next_sequential_image_path(out_dir: &Path, prefix: &str) -> (PathBuf, String) {
    let prefix_with_sep = format!("{prefix}_");
    let mut max_idx: u32 = 0;
    if let Ok(entries) = fs::read_dir(out_dir) {
        for entry in entries.flatten() {
            let name = entry.file_name().to_string_lossy().to_string();
            if let Some(rest) = name.strip_prefix(&prefix_with_sep) {
                if let Some(num_part) = rest.strip_suffix("_.png") {
                    if !num_part.is_empty() && num_part.chars().all(|c| c.is_ascii_digit()) {
                        if let Ok(idx) = num_part.parse::<u32>() {
                            max_idx = max_idx.max(idx);
                        }
                    }
                }
            }
        }
    }
    let mut next_idx = max_idx.saturating_add(1);
    loop {
        let filename = format!("{prefix}_{next_idx:05}_.png");
        let candidate = out_dir.join(&filename);
        if !candidate.exists() {
            return (candidate, filename);
        }
        next_idx = next_idx.saturating_add(1);
    }
}

struct WorkerProc {
    child: Child,
    stdin: BufWriter<ChildStdin>,
    stdout: BufReader<ChildStdout>,
    workspace_path: String,
}

pub struct OnnxVisionManager {
    worker: Arc<Mutex<Option<WorkerProc>>>,
}

impl Default for OnnxVisionManager {
    fn default() -> Self {
        Self::new()
    }
}

impl OnnxVisionManager {
    pub fn new() -> Self {
        Self {
            worker: Arc::new(Mutex::new(None)),
        }
    }

    pub fn status(&self, workspace_path: &str) -> OnnxVisionStatus {
        let running = self
            .worker
            .lock()
            .ok()
            .map(|g| g.is_some())
            .unwrap_or(false);
        OnnxVisionStatus {
            sam3_installed: crate::downloader::is_sam3_onnx_installed(workspace_path),
            migan_installed: crate::downloader::is_migan_onnx_installed(workspace_path),
            censor_detector_installed: crate::downloader::is_censor_detector_onnx_installed(workspace_path),
            worker_running: running,
        }
    }

    fn resolve_python_exe(workspace_path: &str, ui_lang: &str) -> Result<PathBuf, String> {
        let embedded = Path::new(workspace_path)
            .join("comfyui")
            .join("python_embeded")
            .join("python.exe");
        if embedded.is_file() {
            return Ok(embedded);
        }
        Err(crate::i18n::tr(
            ui_lang,
            "Не найден embedded Python ComfyUI (comfyui/python_embeded/python.exe).",
            "Embedded ComfyUI Python not found (comfyui/python_embeded/python.exe).",
        )
        .to_string())
    }

    fn ensure_worker_script(workspace_path: &str, ui_lang: &str) -> Result<PathBuf, String> {
        let temp_dir = Path::new(workspace_path).join("temp");
        fs::create_dir_all(&temp_dir).map_err(|e| {
            format!(
                "{}: {e}",
                crate::i18n::tr(ui_lang, "Не удалось создать папку temp", "Failed to create temp folder")
            )
        })?;
        let script_path = temp_dir.join("onnx_vision_worker.py");
        let needs_write = fs::read_to_string(&script_path)
            .map(|existing| existing != ONNX_VISION_WORKER_SCRIPT)
            .unwrap_or(true);
        if needs_write {
            fs::write(&script_path, ONNX_VISION_WORKER_SCRIPT).map_err(|e| {
                format!(
                    "{}: {e}",
                    crate::i18n::tr(
                        ui_lang,
                        "Не удалось записать onnx_vision_worker.py",
                        "Failed to write onnx_vision_worker.py"
                    )
                )
            })?;
        }
        Ok(script_path)
    }

    fn ensure_worker<'a>(
        guard: &'a mut Option<WorkerProc>,
        workspace_path: &str,
        registry: &ProcessRegistry,
        ui_lang: &str,
    ) -> Result<&'a mut WorkerProc, String> {
        let need_restart = match guard.as_mut() {
            Some(proc) => {
                proc.workspace_path != workspace_path
                    || proc.child.try_wait().ok().flatten().is_some()
            }
            None => true,
        };

        if need_restart {
            if let Some(mut old) = guard.take() {
                let _ = old.child.kill();
                let _ = old.child.wait();
            }

            let python_exe = Self::resolve_python_exe(workspace_path, ui_lang)?;
            let script_path = Self::ensure_worker_script(workspace_path, ui_lang)?;
            let sam3_dir = crate::downloader::sam3_onnx_model_dir(workspace_path);
            let migan_dir = crate::downloader::migan_onnx_model_dir(workspace_path);
            let censor_dir = crate::downloader::censor_detector_onnx_model_dir(workspace_path);

            let mut cmd = Command::new(&python_exe);
            cmd.arg("-u")
                .arg(&script_path)
                .arg("--sam3-dir")
                .arg(&sam3_dir)
                .arg("--migan-dir")
                .arg(&migan_dir)
                .arg("--censor-dir")
                .arg(&censor_dir)
                .env("PYTHONUTF8", "1")
                .env("PYTHONIOENCODING", "utf-8")
                .stdin(Stdio::piped())
                .stdout(Stdio::piped())
                .stderr(Stdio::null());

            #[cfg(windows)]
            {
                use std::os::windows::process::CommandExt;
                const CREATE_NO_WINDOW: u32 = 0x0800_0000;
                cmd.creation_flags(CREATE_NO_WINDOW);
            }

            let mut child = cmd.spawn().map_err(|e| {
                format!(
                    "{}: {e}",
                    crate::i18n::tr(
                        ui_lang,
                        "Не удалось запустить ONNX Vision worker",
                        "Failed to start ONNX Vision worker"
                    )
                )
            })?;
            let pid = child.id();
            registry.register(pid);

            let stdin = child.stdin.take().ok_or_else(|| {
                crate::i18n::tr(
                    ui_lang,
                    "Не удалось открыть stdin ONNX Vision worker.",
                    "Failed to open ONNX Vision worker stdin.",
                )
                .to_string()
            })?;
            let stdout = child.stdout.take().ok_or_else(|| {
                crate::i18n::tr(
                    ui_lang,
                    "Не удалось открыть stdout ONNX Vision worker.",
                    "Failed to open ONNX Vision worker stdout.",
                )
                .to_string()
            })?;

            *guard = Some(WorkerProc {
                child,
                stdin: BufWriter::new(stdin),
                stdout: BufReader::new(stdout),
                workspace_path: workspace_path.to_string(),
            });
        }

        Ok(guard.as_mut().expect("worker initialized"))
    }

    fn call_worker(
        &self,
        workspace_path: &str,
        registry: &ProcessRegistry,
        payload: &serde_json::Value,
        ui_lang: &str,
    ) -> Result<serde_json::Value, String> {
        let mut guard = self.worker.lock().map_err(|_| {
            crate::i18n::tr(
                ui_lang,
                "Ошибка блокировки ONNX Vision worker.",
                "ONNX Vision worker lock error.",
            )
            .to_string()
        })?;
        let proc = Self::ensure_worker(&mut guard, workspace_path, registry, ui_lang)?;

        let line = serde_json::to_string(payload).map_err(|e| {
            format!(
                "{}: {e}",
                crate::i18n::tr(
                    ui_lang,
                    "Ошибка сериализации запроса ONNX Vision",
                    "Failed to serialize ONNX Vision request"
                )
            )
        })?;
        proc.stdin
            .write_all(line.as_bytes())
            .and_then(|_| proc.stdin.write_all(b"\n"))
            .and_then(|_| proc.stdin.flush())
            .map_err(|e| {
                format!(
                    "{}: {e}",
                    crate::i18n::tr(
                        ui_lang,
                        "Ошибка отправки команды ONNX Vision worker",
                        "Failed to send command to ONNX Vision worker"
                    )
                )
            })?;

        let mut resp_line = String::new();
        let n = proc.stdout.read_line(&mut resp_line).map_err(|e| {
            format!(
                "{}: {e}",
                crate::i18n::tr(
                    ui_lang,
                    "Ошибка чтения ответа ONNX Vision worker",
                    "Failed to read response from ONNX Vision worker"
                )
            )
        })?;
        if n == 0 {
            if let Some(mut dead) = guard.take() {
                let _ = dead.child.kill();
                let _ = dead.child.wait();
            }
            return Err(crate::i18n::tr(
                ui_lang,
                "ONNX Vision worker неожиданно завершился.",
                "ONNX Vision worker exited unexpectedly.",
            )
            .to_string());
        }

        let resp: serde_json::Value = serde_json::from_str(&resp_line).map_err(|e| {
            format!(
                "{}: {e}",
                crate::i18n::tr(
                    ui_lang,
                    "Некорректный JSON от ONNX Vision worker",
                    "Invalid JSON from ONNX Vision worker"
                )
            )
        })?;
        if resp.get("ok").and_then(|v| v.as_bool()) != Some(true) {
            let err_msg = resp
                .get("error")
                .and_then(|v| v.as_str())
                .unwrap_or(crate::i18n::tr(
                    ui_lang,
                    "Неизвестная ошибка ONNX Vision worker.",
                    "Unknown ONNX Vision worker error.",
                ));
            return Err(err_msg.to_string());
        }
        Ok(resp)
    }

    pub fn sam3_segment(
        &self,
        req: &Sam3SegmentRequest,
        registry: &ProcessRegistry,
    ) -> Result<Sam3SegmentResponse, String> {
        let ui_lang = crate::i18n::resolve_ui_language(
            req.ui_language.as_deref(),
            Some(&req.workspace_path),
        );
        if !crate::downloader::is_sam3_onnx_installed(&req.workspace_path) {
            return Err(crate::i18n::tr(
                ui_lang,
                "Модель SAM3 ONNX Q4 (~600 МБ) не установлена. Скачайте её в 1 клик.",
                "SAM3 ONNX Q4 model (~600 MB) is not installed. Download it in 1 click.",
            )
            .to_string());
        }
        let img_path = PathBuf::from(&req.image_source);
        if !img_path.is_file() {
            return Err(format!(
                "{}: {}",
                crate::i18n::tr(ui_lang, "Исходный файл не найден", "Source file not found"),
                req.image_source
            ));
        }

        let temp_dir = Path::new(&req.workspace_path).join("temp");
        fs::create_dir_all(&temp_dir).map_err(|e| {
            format!(
                "{}: {e}",
                crate::i18n::tr(ui_lang, "Не удалось создать папку temp", "Failed to create temp folder")
            )
        })?;
        let out_mask = temp_dir.join(format!("sam3_mask_{}.png", Uuid::new_v4().simple()));

        let text_query = req.text.as_deref().unwrap_or("");
        let _needs_ru = sam3_needs_ru_translation(text_query);

        let payload = serde_json::json!({
            "op": "sam3_segment",
            "image_path": img_path.to_string_lossy(),
            "text": text_query,
            "point": req.point,
            "threshold": req.threshold.unwrap_or(0.30),
            "out_mask_png": out_mask.to_string_lossy(),
        });

        let resp = self.call_worker(&req.workspace_path, registry, &payload, ui_lang)?;
        let mask_bytes = fs::read(&out_mask).map_err(|e| {
            format!(
                "{}: {e}",
                crate::i18n::tr(
                    ui_lang,
                    "Не удалось прочитать сгенерированную маску SAM3",
                    "Failed to read generated SAM3 mask"
                )
            )
        })?;
        let _ = fs::remove_file(&out_mask);

        let b64 = base64::engine::general_purpose::STANDARD.encode(&mask_bytes);
        Ok(Sam3SegmentResponse {
            mask_data_url: format!("data:image/png;base64,{b64}"),
            coverage_percent: resp
                .get("coverage_percent")
                .and_then(|v| v.as_f64())
                .unwrap_or(0.0) as f32,
            is_empty: resp
                .get("is_empty")
                .and_then(|v| v.as_bool())
                .unwrap_or(true),
            cached: resp
                .get("cached")
                .and_then(|v| v.as_bool())
                .unwrap_or(false),
            elapsed_ms: resp
                .get("elapsed_ms")
                .and_then(|v| v.as_u64())
                .unwrap_or(0),
        })
    }

    pub fn detect_censor(
        &self,
        req: &DetectCensorRequest,
        registry: &ProcessRegistry,
    ) -> Result<DetectCensorResponse, String> {
        let ui_lang = crate::i18n::resolve_ui_language(
            req.ui_language.as_deref(),
            Some(&req.workspace_path),
        );
        let img_path = PathBuf::from(&req.image_source);
        if !img_path.is_file() {
            return Err(format!(
                "{}: {}",
                crate::i18n::tr(ui_lang, "Исходный файл не найден", "Source file not found"),
                req.image_source
            ));
        }

        let temp_dir = Path::new(&req.workspace_path).join("temp");
        fs::create_dir_all(&temp_dir).map_err(|e| {
            format!(
                "{}: {e}",
                crate::i18n::tr(ui_lang, "Не удалось создать папку temp", "Failed to create temp folder")
            )
        })?;
        let out_mask = temp_dir.join(format!("censor_mask_{}.png", Uuid::new_v4().simple()));

        let payload = serde_json::json!({
            "op": "detect_censor",
            "image_path": img_path.to_string_lossy(),
            "censor_type": req.censor_type.as_deref().unwrap_or("auto"),
            "conf_threshold": req.conf_threshold.unwrap_or(0.25),
            "out_mask_png": out_mask.to_string_lossy(),
        });

        let resp = self.call_worker(&req.workspace_path, registry, &payload, ui_lang)?;
        let mask_bytes = fs::read(&out_mask).map_err(|e| {
            format!(
                "{}: {e}",
                crate::i18n::tr(
                    ui_lang,
                    "Не удалось прочитать сгенерированную маску цензуры",
                    "Failed to read generated censor mask"
                )
            )
        })?;
        let _ = fs::remove_file(&out_mask);

        let b64 = base64::engine::general_purpose::STANDARD.encode(&mask_bytes);
        Ok(DetectCensorResponse {
            mask_data_url: format!("data:image/png;base64,{b64}"),
            detector_used: resp
                .get("detector_used")
                .and_then(|v| v.as_str())
                .unwrap_or("cv_mosaic_grid")
                .to_string(),
            coverage_percent: resp
                .get("coverage_percent")
                .and_then(|v| v.as_f64())
                .unwrap_or(0.0) as f32,
            is_empty: resp
                .get("is_empty")
                .and_then(|v| v.as_bool())
                .unwrap_or(true),
            elapsed_ms: resp
                .get("elapsed_ms")
                .and_then(|v| v.as_u64())
                .unwrap_or(0),
        })
    }

    pub fn migan_erase(
        &self,
        req: &MiganEraseRequest,
        registry: &ProcessRegistry,
    ) -> Result<MiganEraseResponse, String> {
        let ui_lang = crate::i18n::resolve_ui_language(
            req.ui_language.as_deref(),
            Some(&req.workspace_path),
        );
        if !crate::downloader::is_migan_onnx_installed(&req.workspace_path) {
            return Err(crate::i18n::tr(
                ui_lang,
                "Модель MI-GAN ONNX (~28 МБ) не установлена. Скачайте её в 1 клик.",
                "MI-GAN ONNX model (~28 MB) is not installed. Download it in 1 click.",
            )
            .to_string());
        }
        let img_path = PathBuf::from(&req.image_source);
        if !img_path.is_file() {
            return Err(format!(
                "{}: {}",
                crate::i18n::tr(ui_lang, "Исходный файл не найден", "Source file not found"),
                req.image_source
            ));
        }
        let mask_bytes = decode_data_url_png_with_lang(&req.mask_data_url, ui_lang)?;

        let temp_dir = Path::new(&req.workspace_path).join("temp");
        fs::create_dir_all(&temp_dir).map_err(|e| {
            format!(
                "{}: {e}",
                crate::i18n::tr(ui_lang, "Не удалось создать папку temp", "Failed to create temp folder")
            )
        })?;
        let ws_root = PathBuf::from(&req.workspace_path);
        let out_dir = ws_root.join("outputs").join("images");
        fs::create_dir_all(&out_dir).map_err(|e| {
            format!(
                "{}: {e}",
                crate::i18n::tr(
                    ui_lang,
                    "Не удалось создать папку outputs/images",
                    "Failed to create outputs/images folder"
                )
            )
        })?;
        let (out_img, out_filename) = next_sequential_image_path(&out_dir, "XAXiX_Erase");
        let mask_tmp = temp_dir.join(format!("migan_mask_{}.png", Uuid::new_v4().simple()));
        fs::write(&mask_tmp, &mask_bytes).map_err(|e| {
            format!(
                "{}: {e}",
                crate::i18n::tr(
                    ui_lang,
                    "Не удалось записать временную маску",
                    "Failed to write temporary mask"
                )
            )
        })?;

        let payload = serde_json::json!({
            "op": "migan_erase",
            "image_path": img_path.to_string_lossy(),
            "mask_path": mask_tmp.to_string_lossy(),
            "out_image_png": out_img.to_string_lossy(),
            "ui_lang": ui_lang,
        });

        let result = self.call_worker(&req.workspace_path, registry, &payload, ui_lang);
        let _ = fs::remove_file(&mask_tmp);
        let resp = result?;

        let elapsed_ms = resp
            .get("elapsed_ms")
            .and_then(|v| v.as_u64())
            .unwrap_or(0);
        let (width, height) = crate::gallery::read_image_dimensions(&out_img);
        let prompt_ru = Some("Волшебный ластик (MI-GAN)".to_string());
        let prompt_en = Some("Magic Eraser (MI-GAN)".to_string());
        let sidecar = crate::gallery::GenerationSidecarConfig {
            schema_version: 1,
            app_version: env!("CARGO_PKG_VERSION").to_string(),
            created_at: crate::gallery::current_timestamp_iso(),
            generation_time_sec: Some(((elapsed_ms as f64) / 1000.0 * 100.0).round() / 100.0),
            filename: out_filename.clone(),
            file_path: out_img.to_string_lossy().to_string(),
            asset_type: "image".to_string(),
            mode: Some("magic_erase".to_string()),
            model: Some("MI-GAN Magic Eraser".to_string()),
            image_engine: Some("migan_onnx".to_string()),
            prompt_ru: prompt_ru.clone(),
            prompt_en: prompt_en.clone(),
            original_image: Some(req.image_source.clone()),
            width,
            height,
            ..Default::default()
        };
        let _ = crate::gallery::write_generation_sidecar(&out_img, &sidecar);
        let _ = crate::gallery::embed_png_xaxix_metadata(&out_img, &sidecar);

        let asset_id = crate::gallery::register_generated_image_with_engine(
            &ws_root,
            &out_filename,
            &out_img,
            crate::gallery::AssetType::Image,
            prompt_ru,
            prompt_en,
            vec![],
            None,
            width,
            height,
            Some("MI-GAN Magic Eraser".to_string()),
        )
        .ok()
        .map(|a| a.id);

        Ok(MiganEraseResponse {
            output_path: out_img.to_string_lossy().to_string(),
            output_filename: out_filename,
            asset_id,
            width,
            height,
            elapsed_ms,
        })
    }
}

pub fn decode_data_url_png(data_url: &str) -> Result<Vec<u8>, String> {
    decode_data_url_png_with_lang(data_url, "ru")
}

pub fn decode_data_url_png_with_lang(data_url: &str, ui_lang: &str) -> Result<Vec<u8>, String> {
    let trimmed = data_url.trim();
    if trimmed.is_empty() {
        return Err(crate::i18n::tr(
            ui_lang,
            "Маска пуста — сначала выделите область для стирания.",
            "Mask is empty — select an area to erase first.",
        )
        .to_string());
    }
    let b64 = trimmed
        .strip_prefix("data:image/png;base64,")
        .or_else(|| trimmed.split_once(',').map(|(_, rest)| rest))
        .unwrap_or(trimmed);
    let bytes = base64::engine::general_purpose::STANDARD
        .decode(b64)
        .map_err(|e| {
            format!(
                "{}: {e}",
                crate::i18n::tr(ui_lang, "Некорректный base64 маски", "Invalid mask base64 data")
            )
        })?;
    if bytes.is_empty() {
        return Err(crate::i18n::tr(ui_lang, "Маска пуста.", "Mask is empty.").to_string());
    }
    Ok(bytes)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_decode_data_url_png_rejects_empty() {
        assert!(decode_data_url_png("").is_err());
        assert!(decode_data_url_png("   ").is_err());
    }

    #[test]
    fn test_onnx_vision_status_missing_dir() {
        let mgr = OnnxVisionManager::new();
        let status = mgr.status("G:\\__nonexistent_xaxix_test_dir__");
        assert!(!status.sam3_installed);
        assert!(!status.migan_installed);
        assert!(!status.censor_detector_installed);
        assert!(!status.worker_running);
    }

    #[test]
    fn test_request_deserialization() {
        let raw = r#"{"workspace_path":"G:\\ws","image_source":"a.png","text":"куртка","point":[0.5,0.4]}"#;
        let req: Sam3SegmentRequest = serde_json::from_str(raw).unwrap();
        assert_eq!(req.text.as_deref(), Some("куртка"));
        assert_eq!(req.point, Some([0.5, 0.4]));
    }

    #[test]
    fn test_sam3_english_query_skips_ru_translation() {
        assert!(!sam3_needs_ru_translation("red jacket, glasses"));
        assert!(!sam3_needs_ru_translation("car"));
        assert!(!sam3_needs_ru_translation(""));
        assert!(sam3_needs_ru_translation("красная куртка"));
        assert!(sam3_needs_ru_translation("jacket, вывеска"));
    }

    #[test]
    fn test_next_sequential_image_path() {
        let dir = std::env::temp_dir().join(format!("xaxix_erase_seq_{}", Uuid::new_v4().simple()));
        fs::create_dir_all(&dir).unwrap();
        let (p1, n1) = next_sequential_image_path(&dir, "XAXiX_Erase");
        assert_eq!(n1, "XAXiX_Erase_00001_.png");
        fs::write(&p1, b"png").unwrap();

        let (p2, n2) = next_sequential_image_path(&dir, "XAXiX_Erase");
        assert_eq!(n2, "XAXiX_Erase_00002_.png");
        assert_eq!(p2, dir.join("XAXiX_Erase_00002_.png"));

        fs::write(dir.join("XAXiX_Erase_00012_.png"), b"png").unwrap();
        let (_p3, n3) = next_sequential_image_path(&dir, "XAXiX_Erase");
        assert_eq!(n3, "XAXiX_Erase_00013_.png");
        let _ = fs::remove_dir_all(&dir);
    }
}
