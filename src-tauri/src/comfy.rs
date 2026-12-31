use std::fs;
use std::io::{BufRead, BufReader};
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex};
use std::time::SystemTime;

use serde::{Deserialize, Serialize};
use tauri::{AppHandle, Emitter};

use crate::hardware;
use crate::process_manager::{configure_hidden_command, ProcessRegistry};

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct EngineLogPayload {
    pub id: String,
    pub timestamp: String,
    pub r#type: String, // "info" | "sampler" | "warn" | "error" | "download"
    pub message: String,
    pub source: Option<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct EngineStatusPayload {
    pub comfy: String, // "running" | "stopped" | "starting"
    pub llama: String, // "ready" | "idle" | "busy"
}

#[derive(Debug)]
pub struct EngineState {
    pub comfy: Mutex<String>,
    pub llama: Mutex<String>,
}

impl EngineState {
    pub fn new() -> Self {
        Self {
            comfy: Mutex::new("stopped".to_string()),
            llama: Mutex::new("idle".to_string()),
        }
    }

    pub fn set_comfy(&self, status: &str, app: &AppHandle) {
        let (c, l) = {
            if let Ok(mut lock) = self.comfy.lock() {
                *lock = status.to_string();
            }
            (
                self.comfy.lock().map(|l| l.clone()).unwrap_or_else(|_| status.to_string()),
                self.llama.lock().map(|l| l.clone()).unwrap_or_else(|_| "idle".to_string()),
            )
        };
        let _ = app.emit("engine-status", EngineStatusPayload { comfy: c, llama: l });
    }

    pub fn set_llama(&self, status: &str, app: &AppHandle) {
        let (c, l) = {
            if let Ok(mut lock) = self.llama.lock() {
                *lock = status.to_string();
            }
            (
                self.comfy.lock().map(|l| l.clone()).unwrap_or_else(|_| "stopped".to_string()),
                self.llama.lock().map(|l| l.clone()).unwrap_or_else(|_| status.to_string()),
            )
        };
        let _ = app.emit("engine-status", EngineStatusPayload { comfy: c, llama: l });
    }

    pub fn get_payload(&self) -> EngineStatusPayload {
        EngineStatusPayload {
            comfy: self.comfy.lock().map(|l| l.clone()).unwrap_or_else(|_| "stopped".to_string()),
            llama: self.llama.lock().map(|l| l.clone()).unwrap_or_else(|_| "idle".to_string()),
        }
    }
}

pub fn is_real_executable(path: &Path) -> bool {
    if !path.exists() {
        return false;
    }
    #[cfg(target_os = "windows")]
    {
        if let Ok(mut f) = std::fs::File::open(path) {
            use std::io::Read;
            let mut magic = [0u8; 2];
            if f.read_exact(&mut magic).is_ok() {
                return magic == [0x4D, 0x5A]; // Win32 PE magic "MZ"
            }
        }
        false
    }
    #[cfg(not(target_os = "windows"))]
    {
        true
    }
}

pub fn ensure_comfyui_gguf_krea2_support(base: &Path) {
    let gguf_dir = base
        .join("comfyui")
        .join("ComfyUI")
        .join("custom_nodes")
        .join("ComfyUI-GGUF");
    patch_gguf_loader_krea2(&gguf_dir);
    patch_gguf_ops_rmsnorm(&gguf_dir);
}

fn patch_gguf_loader_krea2(gguf_dir: &Path) {
    let loader_py = gguf_dir.join("loader.py");
    if !loader_py.exists() {
        return;
    }
    let Ok(content) = std::fs::read_to_string(&loader_py) else {
        return;
    };
    if content.contains("\"krea2\"") {
        return;
    }
    for line in content.lines() {
        let trimmed = line.trim();
        if trimmed.starts_with("IMG_ARCH_LIST") && trimmed.contains('{') && trimmed.contains('}') {
            if let Some(pos) = line.rfind('}') {
                let mut patched_line = String::with_capacity(line.len() + 10);
                patched_line.push_str(&line[..pos]);
                patched_line.push_str(", \"krea2\"}");
                let updated = content.replacen(line, &patched_line, 1);
                let _ = std::fs::write(&loader_py, updated);
            }
            break;
        }
    }
}

/// Injects `GGMLOps.RMSNorm` into ComfyUI-GGUF's `ops.py` so GGUF models with
/// quantized 1D RMSNorm weights (e.g. Q8_0 `query_norm`/`key_norm` in GGUF UNets)
/// dequantize cleanly instead of crashing `torch.rms_norm` with shape mismatches.
fn patch_gguf_ops_rmsnorm(gguf_dir: &Path) {
    let ops_py = gguf_dir.join("ops.py");
    if !ops_py.exists() {
        return;
    }
    let Ok(content) = std::fs::read_to_string(&ops_py) else {
        return;
    };
    if content.contains("class RMSNorm(") || !content.contains("class GGMLOps") {
        return;
    }
    let nl = if content.contains("\r\n") { "\r\n" } else { "\n" };
    let marker_crlf = "\r\ndef move_patch_to_device(";
    let marker_lf = "\ndef move_patch_to_device(";
    let marker = if content.contains(marker_crlf) {
        marker_crlf
    } else if content.contains(marker_lf) {
        marker_lf
    } else {
        return;
    };
    let rms_norm_block = format!(
        "{nl}    class RMSNorm(GGMLLayer, comfy.ops.manual_cast.RMSNorm):{nl}        def forward_ggml_cast_weights(self, input):{nl}            if self.weight is None:{nl}                return super().forward_comfy_cast_weights(input){nl}            weight, _ = self.cast_bias_weight(input){nl}            return torch.nn.functional.rms_norm(input, self.normalized_shape, weight, self.eps){nl}{nl}def move_patch_to_device("
    );
    let updated = content.replacen(marker, &rms_norm_block, 1);
    let _ = std::fs::write(&ops_py, updated);
}

pub const NODESAI_SWAP_PATCH_MARKER: &str =
    "# XAXiX patch v2: keep audio_mask=1.0 and free VRAM before MiniMaxH3";

/// Idempotently patches `nodesai-swap/__init__.py` (`NodesSwapEditLatent`) to v2:
/// keeps `audio_mask=1.0` (bypassing `comfy/ldm/minimax/model.py:808` `rows_to_mod_index`
/// `IndexError` while preserving original audio 1:1 via `CreateVideo`) and unloads
/// `SAM 3.1` / `VideoVAE` before `MiniMaxH3` loads. Supports upgrading both unpatched
/// upstream sources and legacy v1-patched files.
pub fn patch_nodesai_swap_init_source(content: &str) -> Option<String> {
    if content.contains(NODESAI_SWAP_PATCH_MARKER) {
        return None;
    }
    let nl = if content.contains("\r\n") { "\r\n" } else { "\n" };

    let old_v0 = [
        "            z = _encode_ref_audio(audio_vae, audio)[0].to(video.device)[..., :audio_t]",
        "            audio_latent[..., :z.shape[-1]] = z",
        "            audio_mask[..., :z.shape[-1]] = 0.0",
    ]
    .join(nl);

    let old_v1 = [
        "            # XAXiX patch: keep audio_mask strictly homogeneous (0.0 or 1.0) so MiniMax H3",
        "            # never enters the broken mixed-mask branch in comfy/ldm/minimax/model.py:819",
        "            z = _encode_ref_audio(audio_vae, audio)[0].to(video.device)[..., :audio_t]",
        "            z_len = z.shape[-1]",
        "            if z_len > 0:",
        "                audio_latent[..., :z_len] = z",
        "                if z_len < audio_t:",
        "                    audio_latent[..., z_len:] = z[..., -1:].expand(*z.shape[:-1], audio_t - z_len)",
        "                audio_mask.zero_()",
    ]
    .join(nl);

    let new_v2 = [
        "            # XAXiX patch v2: keep audio_mask=1.0 and free VRAM before MiniMaxH3",
        "            # Original audio is muxed 1:1 by CreateVideo; keeping audio_mask=1.0 bypasses",
        "            # comfy/ldm/minimax/model.py:808 rows_to_mod_index(audio_rows_t) completely.",
        "            z = _encode_ref_audio(audio_vae, audio)[0].to(video.device)[..., :audio_t]",
        "            z_len = z.shape[-1]",
        "            if z_len > 0:",
        "                audio_latent[..., :z_len] = z",
        "                if z_len < audio_t:",
        "                    audio_latent[..., z_len:] = z[..., -1:].expand(*z.shape[:-1], audio_t - z_len)",
    ]
    .join(nl);

    let mut updated = if content.contains(&old_v1) {
        content.replacen(&old_v1, &new_v2, 1)
    } else if content.contains(&old_v0) {
        content.replacen(&old_v0, &new_v2, 1)
    } else {
        return None;
    };

    let ret_marker = "        return ({\"samples\": comfy.nested_tensor.NestedTensor((video, audio_latent)),";
    if updated.contains(ret_marker) && !updated.contains("mm.unload_all_models()") {
        let free_block = format!(
            "        mm.unload_all_models(){nl}        mm.soft_empty_cache(){nl}{ret_marker}"
        );
        updated = updated.replacen(ret_marker, &free_block, 1);
    }

    Some(updated)
}

/// Ensures `custom_nodes/nodesai-swap/__init__.py` inside `base` has the v2
/// `audio_mask=1.0` + VRAM-free patch applied. Returns `true` if the file was modified on disk.
pub fn ensure_nodesai_swap_audio_mask_patch(base: &Path) -> bool {
    let init_py = base
        .join("comfyui")
        .join("ComfyUI")
        .join("custom_nodes")
        .join("nodesai-swap")
        .join("__init__.py");
    if !init_py.is_file() {
        return false;
    }
    let Ok(content) = std::fs::read_to_string(&init_py) else {
        return false;
    };
    let Some(updated) = patch_nodesai_swap_init_source(&content) else {
        return false;
    };
    if std::fs::write(&init_py, updated).is_ok() {
        crate::logger::AppLogger::info(
            "comfy",
            "[nodesai-swap] Применён патч v2 (audio_mask=1.0 + выгрузка SAM3/VAE перед MiniMax H3)",
        );
        true
    } else {
        false
    }
}

pub fn ensure_extra_model_paths_yaml(base: &Path) {
    let comfyui_dir = base.join("comfyui").join("ComfyUI");
    if !comfyui_dir.exists() {
        return;
    }
    let yaml_file = comfyui_dir.join("extra_model_paths.yaml");
    let ws_clean = base.to_string_lossy().replace('\\', "/");

    let content = format!(
r#"# Auto-generated by XAXiX Studio
xaxix:
    base_path: {ws_clean}
    checkpoints: models/checkpoints
    diffusion_models: |
        models/diffusion_models
        models/unet
        models/minimax
    clip: models/clip
    text_encoders: models/clip
    vae: models/vae
    vae_approx: models/vae_approx
    loras: loras
    upscale_models: models/upscale_models
    latent_upscale_models: models/latent_upscale_models
"#
    );

    let _ = std::fs::write(&yaml_file, content);
}

/// Checks whether ComfyUI `/object_info/TextEncodeQwenImage21` JSON payload reports the native Qwen 2.1 node.
pub fn is_qwen21_node_info_present(json_body: &str) -> bool {
    serde_json::from_str::<serde_json::Value>(json_body)
        .ok()
        .and_then(|v| v.as_object().map(|obj| obj.contains_key("TextEncodeQwenImage21")))
        .unwrap_or(false)
}

/// Preflight check against a running ComfyUI HTTP API to verify native Qwen-Image-2.1 node support (ComfyUI >= v0.37.0).
pub async fn ensure_qwen21_nodes_available(comfy_base_url: &str) -> Result<(), String> {
    let url = format!(
        "{}/object_info/TextEncodeQwenImage21",
        comfy_base_url.trim_end_matches('/')
    );
    let client = reqwest::Client::builder()
        .timeout(std::time::Duration::from_secs(5))
        .build()
        .unwrap_or_default();

    let resp = match client.get(&url).send().await {
        Ok(r) => r,
        Err(_) => return Ok(()),
    };

    if resp.status().is_success() {
        let body = resp.text().await.unwrap_or_default();
        if is_qwen21_node_info_present(&body) {
            return Ok(());
        }
    }

    Err(
        "Установленная версия ComfyUI не поддерживает Qwen-Image-2.1 (отсутствует нода TextEncodeQwenImage21, требуется ComfyUI v0.37.0+). Обновите «ComfyUI Core» в Настройках → Компоненты."
            .to_string(),
    )
}

/// Verifies that the running ComfyUI instance exposes native Ideogram 4.6 nodes
/// (`Ideogram4Scheduler` and `Ideogram46Snapback`, available in ComfyUI >= 0.48.0).
pub async fn ensure_ideogram46_nodes_available(comfy_base_url: &str) -> Result<(), String> {
    let base = comfy_base_url.trim_end_matches('/');
    for node_id in ["Ideogram4Scheduler", "Ideogram46Snapback"] {
        let url = format!("{base}/object_info/{node_id}");
        let client = reqwest::Client::builder()
            .timeout(std::time::Duration::from_secs(5))
            .build()
            .unwrap_or_default();
        let resp = match client.get(&url).send().await {
            Ok(r) => r,
            Err(_) => return Ok(()),
        };
        let ok = if resp.status().is_success() {
            let body = resp.text().await.unwrap_or_default();
            body.contains(&format!("\"{node_id}\""))
        } else {
            false
        };
        if !ok {
            return Err(format!(
                "Установленная версия ComfyUI не поддерживает Ideogram 4.6 Dev (отсутствует нода {node_id}, требуется ComfyUI v0.48.0+). Обновите «ComfyUI Core» в Настройках → Компоненты."
            ));
        }
    }
    Ok(())
}

/// Checks whether a specific ComfyUI node `node_id` is registered in a running ComfyUI instance.
pub async fn is_comfy_node_available(comfy_base_url: &str, node_id: &str) -> bool {
    let url = format!(
        "{}/object_info/{}",
        comfy_base_url.trim_end_matches('/'),
        node_id
    );
    let client = reqwest::Client::builder()
        .timeout(std::time::Duration::from_secs(3))
        .build()
        .unwrap_or_default();

    let Ok(resp) = client.get(&url).send().await else {
        return false;
    };
    if !resp.status().is_success() {
        return false;
    }
    let body = resp.text().await.unwrap_or_default();
    serde_json::from_str::<serde_json::Value>(&body)
        .ok()
        .and_then(|v| v.as_object().map(|obj| obj.contains_key(node_id)))
        .unwrap_or(false)
}

pub struct ComfyManager {
    pub process_pid: Mutex<Option<u32>>,
    pub is_running: Arc<AtomicBool>,
    pub is_starting: Arc<AtomicBool>,
    pub needs_restart: Arc<AtomicBool>,
    pub engine_state: Arc<EngineState>,
    lifecycle_lock: tokio::sync::Mutex<()>,
    spawn_lock: Mutex<()>,
}

impl ComfyManager {
    pub fn new(engine_state: Arc<EngineState>) -> Self {
        Self {
            process_pid: Mutex::new(None),
            is_running: Arc::new(AtomicBool::new(false)),
            is_starting: Arc::new(AtomicBool::new(false)),
            needs_restart: Arc::new(AtomicBool::new(false)),
            engine_state,
            lifecycle_lock: tokio::sync::Mutex::new(()),
            spawn_lock: Mutex::new(()),
        }
    }

    pub fn get_status(&self) -> String {
        if self.is_starting.load(Ordering::SeqCst) {
            "starting".to_string()
        } else if self.is_running.load(Ordering::SeqCst) {
            "running".to_string()
        } else {
            "stopped".to_string()
        }
    }

    /// Probe 127.0.0.1:8188 synchronously and classify whether a responding ComfyUI
    /// belongs to the current workspace or is a foreign instance.
    fn probe_comfy_port_blocking(workspace_path: &str) -> ComfyPortProbe {
        use std::io::{Read, Write};
        use std::net::{SocketAddr, TcpStream};
        let addr: SocketAddr = "127.0.0.1:8188".parse().unwrap();
        let Ok(mut stream) = TcpStream::connect_timeout(&addr, std::time::Duration::from_millis(450)) else {
            return ComfyPortProbe::NotRunning;
        };
        let _ = stream.set_read_timeout(Some(std::time::Duration::from_millis(750)));
        let _ = stream.set_write_timeout(Some(std::time::Duration::from_millis(400)));
        if stream
            .write_all(b"GET /system_stats HTTP/1.1\r\nHost: 127.0.0.1\r\nConnection: close\r\n\r\n")
            .is_err()
        {
            return ComfyPortProbe::NotRunning;
        }
        let mut raw = Vec::with_capacity(4096);
        let mut chunk = [0u8; 2048];
        while raw.len() < 65_536 {
            match stream.read(&mut chunk) {
                Ok(0) => break,
                Ok(n) => raw.extend_from_slice(&chunk[..n]),
                Err(_) => break,
            }
        }
        let text = String::from_utf8_lossy(&raw);
        let Some((headers, body)) = text.split_once("\r\n\r\n") else {
            return ComfyPortProbe::NotRunning;
        };
        let status_line = headers.lines().next().unwrap_or("");
        if !(status_line.starts_with("HTTP/1.1 200") || status_line.starts_with("HTTP/1.0 200")) {
            return ComfyPortProbe::NotRunning;
        }
        classify_system_stats_ownership(body, workspace_path)
    }

    async fn probe_comfy_port_async(
        client: &reqwest::Client,
        workspace_path: &str,
    ) -> ComfyPortProbe {
        let Ok(resp) = client.get("http://127.0.0.1:8188/system_stats").send().await else {
            return ComfyPortProbe::NotRunning;
        };
        if !resp.status().is_success() {
            return ComfyPortProbe::NotRunning;
        }
        let body = resp.text().await.unwrap_or_default();
        classify_system_stats_ownership(&body, workspace_path)
    }

    fn handle_foreign_comfy_conflict(
        &self,
        workspace_path: &str,
        detected_argv: String,
        app: &AppHandle,
    ) -> String {
        self.is_running.store(false, Ordering::SeqCst);
        self.is_starting.store(false, Ordering::SeqCst);
        self.engine_state.set_comfy("stopped", app);
        let lang = crate::i18n::resolve_ui_language(None, Some(workspace_path));
        let msg = if lang == "en" {
            format!(
                "Port 8188 is occupied by another ComfyUI instance ({detected_argv}). Close the external app or restart the engine."
            )
        } else {
            format!(
                "Порт 8188 занят другим экземпляром ComfyUI ({detected_argv}). Закройте стороннюю программу или перезапустите движок."
            )
        };
        emit_comfy_log(app, "warn", &format!("[Engine] {msg}"));
        let _ = app.emit(
            "comfy-port-conflict",
            ComfyPortConflictPayload {
                port: 8188,
                detected_argv,
                message: msg.clone(),
            },
        );
        msg
    }

    pub async fn ensure_started(
        &self,
        workspace_path: &str,
        registry: &ProcessRegistry,
        app: AppHandle,
    ) -> Result<u32, String> {
        // Serialize concurrent ensure_started / start_async / restart_async calls
        // so auto-restart and warmup never spawn two ComfyUI processes on port 8188.
        let _guard = self.lifecycle_lock.lock().await;

        let client = reqwest::Client::builder()
            .timeout(std::time::Duration::from_millis(1500))
            .build()
            .unwrap_or_default();

        let force_restart = self.needs_restart.swap(false, Ordering::SeqCst);
        if force_restart {
            emit_comfy_log(
                &app,
                "warn",
                "[Engine] Обнаружен предыдущий сбой VRAM/драйвера ComfyUI — выполняю автоматический перезапуск перед новой задачей...",
            );
            let _ = self.stop(registry, app.clone());
            let freed = wait_port_free_async(8188, std::time::Duration::from_secs(10)).await;
            if !freed {
                emit_comfy_log(
                    &app,
                    "warn",
                    "[Engine] Порт 8188 не освободился за 10 сек после остановки старого процесса.",
                );
            }
            tokio::time::sleep(std::time::Duration::from_millis(200)).await;
        } else {
            // Always probe 127.0.0.1:8188 FIRST — adopt only our own workspace ComfyUI;
            // refuse to silently attach to a foreign ComfyUI instance from another folder.
            match Self::probe_comfy_port_async(&client, workspace_path).await {
                ComfyPortProbe::OwnWorkspace => {
                    self.is_running.store(true, Ordering::SeqCst);
                    self.is_starting.store(false, Ordering::SeqCst);
                    self.engine_state.set_comfy("running", &app);
                    if let Ok(lock) = self.process_pid.lock() {
                        return Ok(lock.unwrap_or(0));
                    }
                    return Ok(0);
                }
                ComfyPortProbe::ForeignInstance { detected_argv } => {
                    return Err(self.handle_foreign_comfy_conflict(
                        workspace_path,
                        detected_argv,
                        &app,
                    ));
                }
                ComfyPortProbe::NotRunning => {}
            }
        }

        if self.is_running.load(Ordering::SeqCst) {
            // Process is marked running, yet HTTP API did not respond (e.g. crashed/hung in Windows Error Reporting).
            // Kill the zombie process before spawning a fresh instance so start() does not short-circuit.
            if !self.is_starting.load(Ordering::SeqCst) {
                emit_comfy_log(
                    &app,
                    "warn",
                    "[Engine] ComfyUI не отвечает на /system_stats — принудительно перезапускаю зависший процесс...",
                );
                let _ = self.stop(registry, app.clone());
                let _ = wait_port_free_async(8188, std::time::Duration::from_secs(10)).await;
                tokio::time::sleep(std::time::Duration::from_millis(200)).await;
            }
        }

        let pid = self.start(workspace_path, registry, app.clone())?;

        // Wait for ComfyUI HTTP server to become ready (up to 60 seconds)
        let start_time = std::time::Instant::now();
        let max_wait = std::time::Duration::from_secs(60);
        let mut ready = false;

        while start_time.elapsed() < max_wait {
            if !self.is_running.load(Ordering::SeqCst) {
                emit_comfy_log(&app, "error", "Процесс ComfyUI аварийно завершился до запуска HTTP-сервера.");
                return Err("Процесс ComfyUI завершился с ошибкой при инициализации.".to_string());
            }
            if let Ok(resp) = client.get("http://127.0.0.1:8188/system_stats").send().await {
                if resp.status().is_success() {
                    ready = true;
                    break;
                }
            }
            tokio::time::sleep(std::time::Duration::from_millis(500)).await;
        }

        if ready {
            emit_comfy_log(&app, "info", "ComfyUI готов к приёму генераций.");
            self.engine_state.set_comfy("running", &app);
            Ok(pid)
        } else {
            emit_comfy_log(&app, "error", "Таймаут ожидания ответа ComfyUI (60с) — движок не отвечает.");
            Err("ComfyUI не ответил в течение 60 секунд. Нажмите «Перезапустить ComfyUI» в нижней панели.".to_string())
        }
    }

    pub async fn start_async(
        &self,
        workspace_path: &str,
        registry: &ProcessRegistry,
        app: AppHandle,
    ) -> Result<u32, String> {
        let _guard = self.lifecycle_lock.lock().await;
        self.start(workspace_path, registry, app)
    }

    pub async fn restart_async(
        &self,
        workspace_path: &str,
        registry: &ProcessRegistry,
        app: AppHandle,
    ) -> Result<u32, String> {
        let _guard = self.lifecycle_lock.lock().await;
        let _ = self.stop(registry, app.clone());
        let freed = wait_port_free_async(8188, std::time::Duration::from_secs(10)).await;
        if !freed {
            emit_comfy_log(
                &app,
                "warn",
                "[Engine] Порт 8188 не освободился за 10 сек перед перезапуском ComfyUI.",
            );
        }
        tokio::time::sleep(std::time::Duration::from_millis(200)).await;
        self.start(workspace_path, registry, app)
    }

    pub fn start(
        &self,
        workspace_path: &str,
        registry: &ProcessRegistry,
        app: AppHandle,
    ) -> Result<u32, String> {
        let _spawn_guard = self.spawn_lock.lock().map_err(|e| e.to_string())?;
        if self.is_running.load(Ordering::SeqCst) {
            if let Ok(lock) = self.process_pid.lock() {
                if let Some(pid) = *lock {
                    return Ok(pid);
                }
            }
            return Ok(0);
        }

        // Pre-flight port check: verify 127.0.0.1:8188 is available
        match std::net::TcpListener::bind("127.0.0.1:8188") {
            Ok(listener) => {
                drop(listener);
            }
            Err(e) => {
                // If an existing ComfyUI instance is responding on 8188, verify it belongs to this workspace.
                match Self::probe_comfy_port_blocking(workspace_path) {
                    ComfyPortProbe::OwnWorkspace => {
                        self.is_running.store(true, Ordering::SeqCst);
                        self.is_starting.store(false, Ordering::SeqCst);
                        self.engine_state.set_comfy("running", &app);
                        emit_comfy_log(
                            &app,
                            "info",
                            "[Engine] Обнаружен уже запущенный ComfyUI на 127.0.0.1:8188 — статус синхронизирован.",
                        );
                        let pid = self.process_pid.lock().ok().and_then(|l| *l).unwrap_or(0);
                        return Ok(pid);
                    }
                    ComfyPortProbe::ForeignInstance { detected_argv } => {
                        return Err(self.handle_foreign_comfy_conflict(
                            workspace_path,
                            detected_argv,
                            &app,
                        ));
                    }
                    ComfyPortProbe::NotRunning => {}
                }
                let err_msg = format!("Порт 127.0.0.1:8188 уже занят другим процессом ({e}). Освободите порт перед запуском.");
                emit_comfy_log(&app, "error", &err_msg);
                self.is_starting.store(false, Ordering::SeqCst);
                self.engine_state.set_comfy("stopped", &app);
                return Err(err_msg);
            }
        }

        self.is_starting.store(true, Ordering::SeqCst);
        self.engine_state.set_comfy("starting", &app);

        let base = Path::new(workspace_path);
        crate::downloader::normalize_comfyui_installation(base);
        ensure_extra_model_paths_yaml(base);
        ensure_comfyui_gguf_krea2_support(base);
        ensure_nodesai_swap_audio_mask_patch(base);
        let python_exe = base.join("comfyui").join("python_embeded").join("python.exe");
        let main_py = base.join("comfyui").join("ComfyUI").join("main.py");
        let output_dir = base.join("outputs").join("images");
        let _ = std::fs::create_dir_all(&output_dir);

        // Detect specs to apply hardware preset args
        let specs = hardware::detect_hardware();
        let preset_args = specs.preset.comfy_args;

        emit_comfy_log(
            &app,
            "info",
            &format!("Запуск ComfyUI Portable на 127.0.0.1:8188 с пресетом [{}]...", specs.preset.id),
        );

        let is_real = is_real_executable(&python_exe) && main_py.exists();

        let mut cmd = if is_real {
            let mut c = Command::new(&python_exe);
            if let Some(comfy_dir) = main_py.parent() {
                c.current_dir(comfy_dir);
            }
            c.env("PYTHONUTF8", "1");
            c.env("PYTHONIOENCODING", "utf-8");
            c.arg(main_py.to_str().unwrap_or(""));
            // Standard flags ONLY for real python!
            c.args([
                "--listen",
                "127.0.0.1",
                "--port",
                "8188",
                "--windows-standalone-build",
                "--disable-auto-launch", // CRITICAL: Stop browser popping up
                "--output-directory",
                output_dir.to_str().unwrap_or(""),
            ]);
            for arg in &preset_args {
                c.arg(arg);
            }
            if !preset_args.iter().any(|a| a == "--preview-method") {
                c.args(["--preview-method", detect_comfy_preview_method(base)]);
            }

            // AMD ROCm stability patch (RX 7000 / RX 9070 / RDNA3-4 on Windows):
            // 1) Reserve 4 GB VRAM on 12+ GB cards (3 GB on 8-10 GB) so Windows WDDM never spills
            //    into Shared System Memory at 98% VRAM (which slows HIP kernels 10x and triggers TDR).
            // 2) Avoid experimental AOTriton on RDNA 4 (RX 9060/9070) where long video batches can hang
            //    the Windows WDDM driver; keep AOTriton only for RDNA 3.
            // 3) Bypass LLVM CachePruning.cpp crash ("LLVM ERROR: Can't get available size") on Windows profiles
            //    with Cyrillic/non-ASCII usernames by disabling COMGR cache pruning & routing TEMP/MIOpen/HIP caches
            //    into a guaranteed pure-ASCII directory.
            if specs.gpu.is_amd {
                let extra_amd_args = build_amd_rocm_extra_args(specs.gpu.vram_gb, &preset_args);
                for arg in &extra_amd_args {
                    c.arg(arg);
                }
                let reserve_log = preset_args
                    .windows(2)
                    .find(|w| w[0] == "--reserve-vram")
                    .map(|w| w[1].as_str())
                    .or_else(|| {
                        extra_amd_args
                            .windows(2)
                            .find(|w| w[0] == "--reserve-vram")
                            .map(|w| w[1].as_str())
                    })
                    .unwrap_or("2.5");
                let has_lowvram = preset_args.iter().any(|a| a == "--lowvram")
                    || extra_amd_args.iter().any(|a| a == "--lowvram");
                let gpu_low = specs.gpu.name.to_ascii_lowercase();
                let is_rdna4 = gpu_low.contains("9070")
                    || gpu_low.contains("9060")
                    || gpu_low.contains("rx 90")
                    || gpu_low.contains("gfx12");
                if !is_rdna4 {
                    c.env("TORCH_ROCM_AOTRITON_ENABLE_EXPERIMENTAL", "1");
                }
                c.env("AMD_COMGR_CACHE", "0");
                c.env("LLVM_DISABLE_CACHING", "1");

                let rocm_cache = resolve_ascii_rocm_cache_dir(base);
                let tmp_dir = rocm_cache.join("tmp");
                let miopen_dir = rocm_cache.join("miopen");
                let hip_dir = rocm_cache.join("hip");
                let _ = fs::create_dir_all(&tmp_dir);
                let _ = fs::create_dir_all(&miopen_dir);
                let _ = fs::create_dir_all(&hip_dir);

                c.env("TEMP", &tmp_dir);
                c.env("TMP", &tmp_dir);
                c.env("MIOPEN_USER_DB_PATH", &miopen_dir);
                c.env("MIOPEN_CUSTOM_CACHE_DIR", &miopen_dir);
                c.env("HIP_CACHE_DIR", &hip_dir);

                emit_comfy_log(
                    &app,
                    "info",
                    &format!(
                        "[Engine] Режим стабильности AMD ROCm: --reserve-vram {reserve_log}{} + {} + AMD_COMGR_CACHE=0 + ASCII-кэш ({}).",
                        if has_lowvram { " --lowvram" } else { "" },
                        if is_rdna4 {
                            "стандартный SDPA (RDNA 4)"
                        } else {
                            "AOTriton Flash Attention"
                        },
                        rocm_cache.display()
                    ),
                );
                let tdr_sec = crate::commands::read_windows_tdr_delay();
                if tdr_sec < 60 {
                    emit_comfy_log(
                        &app,
                        "warn",
                        &format!(
                            "[Engine] Внимание (AMD): в Windows установлен таймаут драйвера TdrDelay={tdr_sec} сек. На тяжёлом видео возможен сброс драйвера AMD — откройте «Настройки → Модели и компоненты» и увеличьте его до 60 сек."
                        ),
                    );
                }
            }

            // Enable SageAttention + Triton speedup automatically if supported, enabled, and verified
            let sage_pref = crate::downloader::load_workspace_config(workspace_path)
                .map(|cfg| cfg.sage_attention_enabled)
                .unwrap_or(true);
            let already_sage = preset_args.iter().any(|a| a == "--use-sage-attention");
            if sage_pref && specs.gpu.supports_sage_attention && !already_sage {
                let py_embeded_dir = base.join("comfyui").join("python_embeded");
                let site_pkgs = py_embeded_dir.join("Lib").join("site-packages");
                if site_pkgs.join("triton").is_dir() && site_pkgs.join("sageattention").is_dir() {
                    if !has_python_embeded_dev_headers(&py_embeded_dir) {
                        emit_comfy_log(
                            &app,
                            "warn",
                            "[Engine] SageAttention + Triton временно отключён: в python_embeded отсутствуют Include/Python.h или libs/python3*.lib. Переустановите компонент «SageAttention + Triton» в Настройках.",
                        );
                    } else {
                        let mut probe = Command::new(&python_exe);
                        probe.args(["-c", "import triton, sageattention"]);
                        crate::process_manager::configure_hidden_command(&mut probe);
                        if probe.output().map(|o| o.status.success()).unwrap_or(false) {
                            c.arg("--use-sage-attention");
                            emit_comfy_log(
                                &app,
                                "info",
                                "[Engine] Включено ускорение внимания SageAttention + Triton (RTX).",
                            );
                        }
                    }
                }
            }

            c
        } else {
            // Dev/Mock fallback
            emit_comfy_log(
                &app,
                "warn",
                &format!("Файлы ComfyUI не найдены или в режиме эмуляции в {}. Запуск режима эмуляции.", python_exe.display()),
            );
            #[cfg(target_os = "windows")]
            {
                let mut c = Command::new("cmd");
                c.args(["/C", "echo ComfyUI Mock Daemon running on 127.0.0.1:8188 && timeout /T 86400"]);
                c
            }
            #[cfg(not(target_os = "windows"))]
            {
                let mut c = Command::new("sh");
                c.args(["-c", "echo ComfyUI Mock Daemon running && sleep 86400"]);
                c
            }
        };

        cmd.stdout(Stdio::piped());
        cmd.stderr(Stdio::piped());
        configure_hidden_command(&mut cmd);

        let mut child = cmd
            .spawn()
            .map_err(|e| format!("Failed to spawn ComfyUI process: {e}"))?;

        let pid = child.id();
        registry.register(pid);

        if let Ok(mut lock) = self.process_pid.lock() {
            *lock = Some(pid);
        }
        self.is_running.store(true, Ordering::SeqCst);
        self.is_starting.store(false, Ordering::SeqCst);
        self.needs_restart.store(false, Ordering::SeqCst);
        self.engine_state.set_comfy("starting", &app);

        emit_comfy_log(
            &app,
            "info",
            &format!("ComfyUI запущен (PID: {pid}, порт 8188, флаги: {})", preset_args.join(" ")),
        );

        // Async reader threads for stdout and stderr
        let _is_running_clone = Arc::clone(&self.is_running);
        let app_stdout = app.clone();
        let needs_restart_stdout = Arc::clone(&self.needs_restart);
        if let Some(stdout) = child.stdout.take() {
            std::thread::spawn(move || {
                let reader = BufReader::new(stdout);
                for line in reader.lines() {
                    if let Ok(l) = line {
                        let clean = strip_ansi_codes(&l);
                        let log_type = classify_log_line(&clean);
                        emit_comfy_log(&app_stdout, &log_type, &clean);
                        if is_vram_corrupted_line(&clean)
                            && !needs_restart_stdout.swap(true, Ordering::SeqCst)
                        {
                            emit_comfy_log(
                                &app_stdout,
                                "warn",
                                "[Engine] Обнаружена порча состояния VRAM (0.00 MB usable, 0.00 MB loaded) — ComfyUI будет автоматически перезапущен перед следующей задачей.",
                            );
                        }
                        if is_fatal_comfy_crash_line(&clean) {
                            needs_restart_stdout.store(true, Ordering::SeqCst);
                        }
                    }
                }
            });
        }

        let app_stderr = app.clone();
        let is_running_crash = Arc::clone(&self.is_running);
        let engine_state_crash = Arc::clone(&self.engine_state);
        let needs_restart_stderr = Arc::clone(&self.needs_restart);
        if let Some(stderr) = child.stderr.take() {
            std::thread::spawn(move || {
                let reader = BufReader::new(stderr);
                let crash_triggered = Arc::new(AtomicBool::new(false));
                for line in reader.lines() {
                    if let Ok(l) = line {
                        let clean = strip_ansi_codes(&l);
                        let log_type = classify_log_line(&clean);
                        emit_comfy_log(&app_stderr, &log_type, &clean);

                        if is_vram_corrupted_line(&clean)
                            && !needs_restart_stderr.swap(true, Ordering::SeqCst)
                        {
                            emit_comfy_log(
                                &app_stderr,
                                "warn",
                                "[Engine] Обнаружена порча состояния VRAM (0.00 MB usable, 0.00 MB loaded) — ComfyUI будет автоматически перезапущен перед следующей задачей.",
                            );
                        }

                        // On Windows, native C++/LLVM aborts ("Fatal Python error: Aborted", "LLVM ERROR:")
                        // can freeze python.exe in Windows Error Reporting (WER) while keeping port 8188
                        // half-open indefinitely. Force-terminate after a short grace window so the UI
                        // never hangs for 20+ minutes on a zombie engine.
                        if is_fatal_comfy_crash_line(&clean)
                            && !crash_triggered.swap(true, Ordering::SeqCst)
                        {
                            needs_restart_stderr.store(true, Ordering::SeqCst);
                            let app_kill = app_stderr.clone();
                            let is_running_kill = Arc::clone(&is_running_crash);
                            let engine_state_kill = Arc::clone(&engine_state_crash);
                            std::thread::spawn(move || {
                                std::thread::sleep(std::time::Duration::from_millis(900));
                                if is_running_kill.load(Ordering::SeqCst) {
                                    emit_comfy_log(
                                        &app_kill,
                                        "error",
                                        "[Engine] Обнаружен критический сбой ядра ComfyUI (Python/LLVM). Завершаю зависший процесс для безопасного перезапуска.",
                                    );
                                    crate::process_manager::kill_pid(pid);
                                    is_running_kill.store(false, Ordering::SeqCst);
                                    engine_state_kill.set_comfy("stopped", &app_kill);
                                }
                            });
                        }
                    }
                }
            });
        }

        // Wait thread for cleanup on natural process exit
        let is_running_exit = Arc::clone(&self.is_running);
        let app_exit = app.clone();
        let engine_state_exit = Arc::clone(&self.engine_state);
        std::thread::spawn(move || {
            let _ = child.wait();
            is_running_exit.store(false, Ordering::SeqCst);
            engine_state_exit.set_comfy("stopped", &app_exit);
            emit_comfy_log(&app_exit, "warn", "Процесс ComfyUI завершил работу.");
        });

        // Background readiness watcher: transitions status from "starting" -> "running" as soon as 8188 responds
        let is_running_watch = Arc::clone(&self.is_running);
        let engine_state_watch = Arc::clone(&self.engine_state);
        let app_watch = app.clone();
        tauri::async_runtime::spawn(async move {
            let client = reqwest::Client::builder()
                .timeout(std::time::Duration::from_millis(500))
                .build()
                .unwrap_or_default();
            let start_time = std::time::Instant::now();
            let max_wait = std::time::Duration::from_secs(60);
            while start_time.elapsed() < max_wait && is_running_watch.load(Ordering::SeqCst) {
                if let Ok(resp) = client.get("http://127.0.0.1:8188/system_stats").send().await {
                    if resp.status().is_success() {
                        engine_state_watch.set_comfy("running", &app_watch);
                        emit_comfy_log(&app_watch, "info", "ComfyUI API (порт 8188) готов к работе.");
                        break;
                    }
                }
                tokio::time::sleep(std::time::Duration::from_millis(600)).await;
            }
        });

        Ok(pid)
    }

    pub fn stop(&self, registry: &ProcessRegistry, app: AppHandle) -> Result<(), String> {
        let pid_opt = {
            let mut lock = self.process_pid.lock().map_err(|e| e.to_string())?;
            lock.take()
        };

        if let Some(pid) = pid_opt {
            crate::process_manager::kill_pid(pid);
            registry.unregister(pid);
        }

        self.is_running.store(false, Ordering::SeqCst);
        self.is_starting.store(false, Ordering::SeqCst);
        self.needs_restart.store(false, Ordering::SeqCst);
        self.engine_state.set_comfy("stopped", &app);
        emit_comfy_log(&app, "info", "ComfyUI остановлен.");

        Ok(())
    }

    pub fn restart(
        &self,
        workspace_path: &str,
        registry: &ProcessRegistry,
        app: AppHandle,
    ) -> Result<u32, String> {
        let _ = self.stop(registry, app.clone());
        let _ = wait_port_free_blocking(8188, std::time::Duration::from_secs(10));
        std::thread::sleep(std::time::Duration::from_millis(200));
        self.start(workspace_path, registry, app)
    }
}

/// Polls `127.0.0.1:<port>` every 200ms until binding succeeds or `max_wait` elapses.
pub fn wait_port_free_blocking(port: u16, max_wait: std::time::Duration) -> bool {
    let start = std::time::Instant::now();
    loop {
        if let Ok(listener) = std::net::TcpListener::bind(("127.0.0.1", port)) {
            drop(listener);
            return true;
        }
        if start.elapsed() >= max_wait {
            return false;
        }
        std::thread::sleep(std::time::Duration::from_millis(200));
    }
}

/// Async variant of `wait_port_free_blocking` (200ms polling interval).
pub async fn wait_port_free_async(port: u16, max_wait: std::time::Duration) -> bool {
    let start = std::time::Instant::now();
    loop {
        if let Ok(listener) = std::net::TcpListener::bind(("127.0.0.1", port)) {
            drop(listener);
            return true;
        }
        if start.elapsed() >= max_wait {
            return false;
        }
        tokio::time::sleep(std::time::Duration::from_millis(200)).await;
    }
}

/// Resolves a pure-ASCII cache directory for AMD ROCm / MIOpen / LLVM on Windows.
/// Prevents `LLVM ERROR: Can't get available size` in `CachePruning.cpp` when `%USERPROFILE%`
/// or `%TEMP%` contains Cyrillic or other non-ASCII characters.
pub fn resolve_ascii_rocm_cache_dir(workspace: &Path) -> PathBuf {
    let ws_str = workspace.to_string_lossy();
    if !ws_str.is_empty() && ws_str.is_ascii() {
        workspace.join("temp").join("rocm_cache")
    } else {
        #[cfg(target_os = "windows")]
        {
            PathBuf::from(r"C:\ProgramData\XAXiX_Studio\rocm_cache")
        }
        #[cfg(not(target_os = "windows"))]
        {
            PathBuf::from("/tmp/xaxix_rocm_cache")
        }
    }
}

/// Detects VRAM allocator corruption reported by ComfyUI after a driver reset / OOM.
pub fn is_vram_corrupted_line(line: &str) -> bool {
    line.to_ascii_lowercase()
        .contains("0.00 mb usable, 0.00 mb loaded")
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum ComfyPortProbe {
    NotRunning,
    OwnWorkspace,
    ForeignInstance { detected_argv: String },
}

#[derive(Debug, Clone, serde::Serialize)]
pub struct ComfyPortConflictPayload {
    pub port: u16,
    pub detected_argv: String,
    pub message: String,
}

fn normalize_win_path_lower(s: &str) -> String {
    let mut norm = s.trim().replace('/', "\\");
    if let Some(stripped) = norm.strip_prefix(r"\\?\") {
        norm = stripped.to_string();
    }
    while norm.ends_with('\\') && norm.len() > 3 {
        norm.pop();
    }
    norm.to_ascii_lowercase()
}

/// Checks whether a ComfyUI `/system_stats` JSON response belongs to the current `workspace_path`.
pub fn classify_system_stats_ownership(body: &str, workspace_path: &str) -> ComfyPortProbe {
    let Ok(val) = serde_json::from_str::<serde_json::Value>(body) else {
        return ComfyPortProbe::NotRunning;
    };
    let Some(system_obj) = val.get("system").and_then(|v| v.as_object()) else {
        return ComfyPortProbe::NotRunning;
    };
    if workspace_path.trim().is_empty() {
        return ComfyPortProbe::OwnWorkspace;
    }

    let mut candidate_roots = vec![normalize_win_path_lower(workspace_path)];
    if let Ok(canon) = std::fs::canonicalize(workspace_path) {
        let canon_norm = normalize_win_path_lower(&canon.to_string_lossy());
        if !candidate_roots.contains(&canon_norm) {
            candidate_roots.push(canon_norm);
        }
    }

    let argv_list: Vec<&str> = system_obj
        .get("argv")
        .and_then(|v| v.as_array())
        .map(|arr| arr.iter().filter_map(|i| i.as_str()).collect())
        .unwrap_or_default();

    for arg in &argv_list {
        let norm_arg = normalize_win_path_lower(arg);
        for root in &candidate_roots {
            let main_py = format!(r"{root}\comfyui\comfyui\main.py");
            let outputs_dir = format!(r"{root}\outputs\images");
            let root_prefix = format!(r"{root}\");
            if norm_arg.contains(&main_py)
                || norm_arg.contains(&outputs_dir)
                || norm_arg.starts_with(&root_prefix)
                || norm_arg == *root
            {
                return ComfyPortProbe::OwnWorkspace;
            }
        }
    }

    let joined = if argv_list.is_empty() {
        "unknown path".to_string()
    } else {
        let mut s = argv_list
            .iter()
            .take(3)
            .copied()
            .collect::<Vec<_>>()
            .join(" ");
        if s.chars().count() > 180 {
            s = s.chars().take(177).collect::<String>() + "...";
        }
        s
    };

    ComfyPortProbe::ForeignInstance {
        detected_argv: joined,
    }
}

/// Detects fatal native/LLVM/Python crash lines in ComfyUI stderr that can leave python.exe
/// stuck in Windows Error Reporting with port 8188 half-open.
pub fn is_fatal_comfy_crash_line(line: &str) -> bool {
    let lower = line.to_ascii_lowercase();
    lower.contains("fatal python error:")
        || lower.contains("llvm error:")
        || lower.contains("windows fatal exception:")
}

/// Удаляет ANSI escape-последовательности (цветовые коды терминала) из строки лога.
pub fn strip_ansi_codes(input: &str) -> String {
    let mut out = String::with_capacity(input.len());
    let mut chars = input.chars().peekable();
    while let Some(c) = chars.next() {
        if c == '\x1b' {
            if chars.peek() == Some(&'[') {
                chars.next();
                for seq_ch in chars.by_ref() {
                    if seq_ch.is_ascii_alphabetic() {
                        break;
                    }
                }
                continue;
            }
        }
        out.push(c);
    }
    out
}

/// Verifies that embedded Python includes development headers (`Include/Python.h`)
/// and import library (`libs/python3*.lib`) required by Triton's runtime C compiler (`tcc.exe`).
pub fn has_python_embeded_dev_headers(python_embeded_dir: &Path) -> bool {
    let header_ok = python_embeded_dir.join("Include").join("Python.h").is_file();
    if !header_ok {
        return false;
    }
    let libs_dir = python_embeded_dir.join("libs");
    std::fs::read_dir(&libs_dir)
        .ok()
        .map(|entries| {
            entries.flatten().any(|e| {
                let name = e.file_name().to_string_lossy().to_ascii_lowercase();
                name.starts_with("python3") && name.ends_with(".lib") && e.path().is_file()
            })
        })
        .unwrap_or(false)
}

pub fn classify_log_line(line: &str) -> String {
    let clean = strip_ansi_codes(line);
    let lower = clean.to_lowercase();

    // Предупреждения уровня [WARNING] / WARNING: не должны помечаться как error
    // только из-за упоминания "prevent runtime OOM" и т.п.
    let is_explicit_warning =
        lower.contains("[warning]") || lower.trim_start().starts_with("warning:");
    let is_fatal_oom = lower.contains("outofmemoryerror") || lower.contains("cuda out of memory");
    if is_explicit_warning && !lower.contains("traceback") && !is_fatal_oom {
        return "warn".to_string();
    }

    // Информационные строки ComfyUI уровня [INFO] / INFO: (например, probing backend triton ImportError)
    // не должны переклассифицироваться в error.
    let trimmed_lower = lower.trim_start();
    let is_explicit_info = trimmed_lower.starts_with("[info]") || trimmed_lower.starts_with("info:");
    if is_explicit_info && !lower.contains("traceback") && !is_fatal_oom {
        return "info".to_string();
    }

    // Игнорируем нулевые счётчики вроде `enrich_failed=0`, `hash_failed=0` в INFO-логах ComfyUI
    let scrubbed_zero_counters = lower
        .replace("failed=0", "zero_ok")
        .replace("failed: 0", "zero_ok")
        .replace("errors=0", "zero_ok")
        .replace("error=0", "zero_ok");

    // Prioritize errors, failures, exceptions, and OOM over step progress!
    let has_error = scrubbed_zero_counters.contains("error")
        || scrubbed_zero_counters.contains("traceback")
        || scrubbed_zero_counters.contains("exception")
        || scrubbed_zero_counters.contains("failed")
        || scrubbed_zero_counters.contains("out of memory")
        || (scrubbed_zero_counters.contains("oom") && !lower.contains("prevent runtime oom"));

    if has_error {
        "error".to_string()
    } else if lower.contains("%|")
        || lower.contains("it/s")
        || lower.contains("step ")
        || lower.contains("step:")
        || lower.contains("sampling:")
        || lower.contains("sampling ")
    {
        "sampler".to_string()
    } else if lower.contains("warning") || lower.contains("warn") {
        "warn".to_string()
    } else {
        "info".to_string()
    }
}

/// Detects whether TAESD weights exist in `models/vae_approx/` for higher quality live previews,
/// falling back to zero-download `latent2rgb`.
pub fn detect_comfy_preview_method(base: &Path) -> &'static str {
    let dirs = [
        base.join("comfyui").join("ComfyUI").join("models").join("vae_approx"),
        base.join("models").join("vae_approx"),
    ];
    for dir in dirs {
        if let Ok(entries) = std::fs::read_dir(&dir) {
            for entry in entries.flatten() {
                let path = entry.path();
                if !path.is_file() {
                    continue;
                }
                let name = path
                    .file_name()
                    .and_then(|s| s.to_str())
                    .unwrap_or("")
                    .to_ascii_lowercase();
                if name.contains("taesd")
                    && (name.ends_with(".safetensors")
                        || name.ends_with(".pth")
                        || name.ends_with(".pt"))
                {
                    return "taesd";
                }
            }
        }
    }
    "latent2rgb"
}

pub fn emit_comfy_log(app: &AppHandle, log_type: &str, message: &str) {
    crate::logger::AppLogger::log(log_type, "comfy", message);
    let payload = EngineLogPayload {
        id: format!("{:?}_{}", SystemTime::now(), fastrand_u32()),
        timestamp: current_time_str(),
        r#type: log_type.to_string(),
        message: message.to_string(),
        source: Some("comfy".to_string()),
    };
    let _ = app.emit("comfy-log", payload);
}

pub fn emit_engine_status(app: &AppHandle, comfy: &str, llama: &str) {
    let payload = EngineStatusPayload {
        comfy: comfy.to_string(),
        llama: llama.to_string(),
    };
    let _ = app.emit("engine-status", payload);
}

fn current_time_str() -> String {
    let now = SystemTime::now()
        .duration_since(SystemTime::UNIX_EPOCH)
        .unwrap_or_default()
        .as_secs();
    let hours = (now / 3600) % 24;
    let mins = (now / 60) % 60;
    let secs = now % 60;
    format!("{hours:02}:{mins:02}:{secs:02}")
}

fn fastrand_u32() -> u32 {
    let nanos = SystemTime::now()
        .duration_since(SystemTime::UNIX_EPOCH)
        .unwrap_or_default()
        .subsec_nanos();
    nanos ^ 0x5bd1e995
}

/// Returns extra ComfyUI stability flags for AMD ROCm/HIP under Windows WDDM without duplicating preset args.
/// IMPORTANT: Never add `--lowvram` on 16+ GB AMD GPUs — in ComfyUI without NVIDIA DynamicVRAM,
/// `--lowvram` forces ALL text encoders (`Qwen3-VL-8B`, `Qwen3-VL-32B`) onto CPU (`float16`), causing 30-60 min hangs.
pub fn build_amd_rocm_extra_args(vram_gb: f64, preset_args: &[String]) -> Vec<String> {
    let mut extra = Vec::new();
    if !preset_args.iter().any(|a| a == "--reserve-vram") {
        let reserve_gb = if vram_gb >= 23.0 {
            "2.5"
        } else if vram_gb >= 15.0 {
            "3.0"
        } else {
            "2.0"
        };
        extra.push("--reserve-vram".to_string());
        extra.push(reserve_gb.to_string());
    }
    if vram_gb < 15.0 && !preset_args.iter().any(|a| a == "--lowvram") {
        extra.push("--lowvram".to_string());
    }
    extra
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_classify_log_line() {
        assert_eq!(classify_log_line(" 45%|████▍     | 4/9 [00:01<00:01,  2.85it/s]"), "sampler");
        assert_eq!(classify_log_line("Sampling: 100%"), "sampler");
        assert_eq!(classify_log_line("Step 5 of 9"), "sampler");
        assert_eq!(classify_log_line("Traceback (most recent call last):"), "error");
        assert_eq!(classify_log_line("torch.cuda.OutOfMemoryError: CUDA out of memory"), "error");
        assert_eq!(classify_log_line("WARNING: Low VRAM detected"), "warn");
        assert_eq!(classify_log_line("Loaded model weights successfully"), "info");
        // Verify error priority over step/sampler lines
        assert_eq!(classify_log_line("Step 4 failed: CUDA out of memory"), "error");
        assert_eq!(classify_log_line("Error during step: Step 3 failed"), "error");
        assert_eq!(classify_log_line("Exception on step: Failed at step 10"), "error");
        assert_eq!(classify_log_line("Sampling error: failed to allocate memory"), "error");
        // Verify zero-count asset scan INFO logs and GGUF preventive OOM warnings are not flagged as errors
        assert_eq!(
            classify_log_line("\x1b[32m[INFO]\x1b[0m [assets-event] seeder.scan_completed enrich_failed=0 hash_failed=0"),
            "info"
        );
        assert_eq!(
            classify_log_line("\x1b[1m\x1b[33m[WARNING]\x1b[0m Dequantizing token_embd.weight to prevent runtime OOM."),
            "warn"
        );
        assert_eq!(
            strip_ansi_codes("\x1b[32m[INFO]\x1b[0m Prompt executed"),
            "[INFO] Prompt executed"
        );
        assert_eq!(
            classify_log_line("[INFO] Found comfy_kitchen backend triton: available=False, error=ImportError: No module named 'triton'"),
            "info"
        );
    }

    #[test]
    fn test_has_python_embeded_dev_headers() {
        let dir = std::env::temp_dir().join(format!("xaxix_py_hdr_{}", fastrand_u32()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).unwrap();
        assert!(!has_python_embeded_dev_headers(&dir));

        std::fs::create_dir_all(dir.join("Include")).unwrap();
        std::fs::write(dir.join("Include").join("Python.h"), "// header").unwrap();
        assert!(!has_python_embeded_dev_headers(&dir));

        std::fs::create_dir_all(dir.join("libs")).unwrap();
        std::fs::write(dir.join("libs").join("python312.lib"), "lib").unwrap();
        assert!(has_python_embeded_dev_headers(&dir));

        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn test_engine_state_independent() {
        let state = EngineState::new();
        let payload = state.get_payload();
        assert_eq!(payload.comfy, "stopped");
        assert_eq!(payload.llama, "idle");

        // Simulating Comfy status update
        {
            let mut lock = state.comfy.lock().unwrap();
            *lock = "running".to_string();
        }
        let payload2 = state.get_payload();
        assert_eq!(payload2.comfy, "running");
        assert_eq!(payload2.llama, "idle"); // Llama untouched!

        // Simulating Llama status update
        {
            let mut lock = state.llama.lock().unwrap();
            *lock = "ready".to_string();
        }
        let payload3 = state.get_payload();
        assert_eq!(payload3.comfy, "running"); // Comfy untouched!
        assert_eq!(payload3.llama, "ready");
    }

    #[test]
    fn test_is_real_executable_detection() {
        let temp_dir = std::env::temp_dir().join(format!("xaxix_pe_test_{}", fastrand_u32()));
        std::fs::create_dir_all(&temp_dir).unwrap();

        let mock_file = temp_dir.join("python.exe");
        std::fs::write(&mock_file, b"MOCK_PYTHON").unwrap();
        // A raw text file must NOT be detected as a real PE executable!
        assert!(!is_real_executable(&mock_file), "Text stub must not pass as real executable");

        let pe_stub_file = temp_dir.join("real_fake.exe");
        std::fs::write(&pe_stub_file, &[0x4D, 0x5A, 0x90, 0x00]).unwrap(); // 'MZ' magic
        assert!(is_real_executable(&pe_stub_file), "MZ magic header should pass PE check");

        let non_existent = temp_dir.join("missing.exe");
        assert!(!is_real_executable(&non_existent), "Missing file must return false");

        let _ = std::fs::remove_dir_all(&temp_dir);
    }

    #[test]
    fn test_preflight_port_check_detects_collision() {
        // Bind to a random port
        let listener = std::net::TcpListener::bind("127.0.0.1:0").expect("Should bind ephemeral port");
        let port = listener.local_addr().unwrap().port();

        // Attempting to bind the same address while listener is held open must fail with AddrInUse
        let collision_attempt = std::net::TcpListener::bind(format!("127.0.0.1:{port}"));
        assert!(collision_attempt.is_err(), "Port collision should fail bind");

        drop(listener);

        // After dropping, port can be bound again
        let rebind = std::net::TcpListener::bind(format!("127.0.0.1:{port}"));
        assert!(rebind.is_ok(), "Port should be available after drop");
    }

    #[test]
    fn test_ensure_extra_model_paths_yaml_generation() {
        let temp_dir = std::env::temp_dir().join(format!("xaxix_yaml_test_{}", fastrand_u32()));
        let comfyui_dir = temp_dir.join("comfyui").join("ComfyUI");
        std::fs::create_dir_all(&comfyui_dir).unwrap();

        ensure_extra_model_paths_yaml(&temp_dir);

        let yaml_file = comfyui_dir.join("extra_model_paths.yaml");
        assert!(yaml_file.exists(), "extra_model_paths.yaml must be generated");
        let content = std::fs::read_to_string(&yaml_file).unwrap();
        assert!(content.contains("diffusion_models: |"), "Must contain diffusion_models mapping");
        assert!(content.contains("models/minimax"), "Must map models/minimax");
        assert!(content.contains("loras: loras"), "Must map loras directory");

        let _ = std::fs::remove_dir_all(&temp_dir);
    }

    #[test]
    fn test_ensure_comfyui_gguf_krea2_support() {
        let temp_dir = std::env::temp_dir().join(format!("xaxix_gguf_krea2_{}", fastrand_u32()));
        let gguf_dir = temp_dir
            .join("comfyui")
            .join("ComfyUI")
            .join("custom_nodes")
            .join("ComfyUI-GGUF");
        std::fs::create_dir_all(&gguf_dir).unwrap();
        let loader_py = gguf_dir.join("loader.py");
        std::fs::write(
            &loader_py,
            "IMG_ARCH_LIST = {\"flux\", \"sd1\", \"qwen_image\"}\nTXT_ARCH_LIST = {\"llama\"}\n",
        )
        .unwrap();
        let ops_py = gguf_dir.join("ops.py");
        std::fs::write(
            &ops_py,
            "class GGMLOps(comfy.ops.manual_cast):\n    class GroupNorm(GGMLLayer, comfy.ops.manual_cast.GroupNorm):\n        def forward_ggml_cast_weights(self, input):\n            weight, bias = self.cast_bias_weight(input)\n            return torch.nn.functional.group_norm(input, self.num_groups, weight, bias, self.eps)\n\ndef move_patch_to_device(item, device):\n    return item\n",
        )
        .unwrap();

        ensure_comfyui_gguf_krea2_support(&temp_dir);
        let updated = std::fs::read_to_string(&loader_py).unwrap();
        assert!(updated.contains("\"krea2\""), "krea2 must be added to IMG_ARCH_LIST");
        let ops_updated = std::fs::read_to_string(&ops_py).unwrap();
        assert!(
            ops_updated.contains("class RMSNorm(GGMLLayer, comfy.ops.manual_cast.RMSNorm):"),
            "GGMLOps.RMSNorm must be injected into ops.py"
        );
        assert!(
            ops_updated.contains("torch.nn.functional.rms_norm(input, self.normalized_shape, weight, self.eps)"),
            "RMSNorm forward must use torch.nn.functional.rms_norm"
        );

        // Idempotent second call (even when loader.py is already patched)
        ensure_comfyui_gguf_krea2_support(&temp_dir);
        let updated2 = std::fs::read_to_string(&loader_py).unwrap();
        assert_eq!(updated, updated2);
        let ops_updated2 = std::fs::read_to_string(&ops_py).unwrap();
        assert_eq!(ops_updated, ops_updated2);

        let _ = std::fs::remove_dir_all(&temp_dir);
    }

    #[test]
    fn test_is_qwen21_node_info_present() {
        assert!(is_qwen21_node_info_present(
            r#"{"TextEncodeQwenImage21":{"input":{"required":{}}}}"#
        ));
        assert!(!is_qwen21_node_info_present("{}"));
        assert!(!is_qwen21_node_info_present(""));
        assert!(!is_qwen21_node_info_present(r#"{"CLIPTextEncode":{}}"#));
    }

    #[test]
    fn test_resolve_ascii_rocm_cache_dir_and_fatal_crash_detection() {
        let ascii_ws = Path::new(r"E:\XAXiX_Workspace");
        let ascii_cache = resolve_ascii_rocm_cache_dir(ascii_ws);
        assert!(ascii_cache.to_string_lossy().is_ascii());
        assert!(ascii_cache.ends_with(Path::new("temp").join("rocm_cache")));

        let cyrillic_ws = Path::new(r"C:\Users\Альберт\XAXiX_Workspace");
        let fallback_cache = resolve_ascii_rocm_cache_dir(cyrillic_ws);
        assert!(fallback_cache.to_string_lossy().is_ascii());
        assert!(!fallback_cache.to_string_lossy().contains("Альберт"));

        assert!(is_fatal_comfy_crash_line("  0%|  | 0/8 [00:00<?, ?it/s]LLVM ERROR: Can't get available size"));
        assert!(is_fatal_comfy_crash_line("Fatal Python error: Aborted"));
        assert!(is_fatal_comfy_crash_line("Windows fatal exception: access violation"));
        assert!(!is_fatal_comfy_crash_line("Requested to load MiniMaxH3"));
    }

    #[test]
    fn test_is_vram_corrupted_line_detection() {
        assert!(is_vram_corrupted_line(
            "loaded partially; 0.00 MB usable, 0.00 MB loaded, 10542.00 MB offloaded, 281.25 MB buffer reserved"
        ));
        assert!(is_vram_corrupted_line("LOADED PARTIALLY; 0.00 mb usable, 0.00 mb loaded"));
        assert!(!is_vram_corrupted_line(
            "loaded partially; 6100.00 MB usable, 6050.00 MB loaded, 4492.00 MB offloaded"
        ));
    }

    #[test]
    fn test_build_amd_rocm_extra_args_16gb_and_12gb() {
        assert_eq!(
            build_amd_rocm_extra_args(15.81, &[]),
            vec!["--reserve-vram", "3.0"]
        );
        assert_eq!(
            build_amd_rocm_extra_args(12.0, &[]),
            vec!["--reserve-vram", "2.0", "--lowvram"]
        );
        assert_eq!(
            build_amd_rocm_extra_args(24.0, &[]),
            vec!["--reserve-vram", "2.5"]
        );
        assert!(build_amd_rocm_extra_args(
            15.81,
            &["--reserve-vram".into(), "3.0".into()]
        )
        .is_empty());
    }

    #[test]
    fn patch_nodesai_swap_init_source_patches_and_is_idempotent() {
        let orig_lf = concat!(
            "        if keep_audio and audio is not None and audio_vae is not None:\n",
            "            z = _encode_ref_audio(audio_vae, audio)[0].to(video.device)[..., :audio_t]\n",
            "            audio_latent[..., :z.shape[-1]] = z\n",
            "            audio_mask[..., :z.shape[-1]] = 0.0\n",
            "        return ({\"samples\": comfy.nested_tensor.NestedTensor((video, audio_latent)),\n",
        );
        let patched_lf = patch_nodesai_swap_init_source(orig_lf).expect("should patch LF source");
        assert!(patched_lf.contains(NODESAI_SWAP_PATCH_MARKER));
        assert!(patched_lf.contains("z_len = z.shape[-1]"));
        assert!(patched_lf.contains("if z_len > 0:"));
        assert!(patched_lf.contains("audio_latent[..., z_len:] = z[..., -1:].expand(*z.shape[:-1], audio_t - z_len)"));
        assert!(!patched_lf.contains("audio_mask.zero_()"));
        assert!(!patched_lf.contains("audio_mask[..., :z.shape[-1]] = 0.0"));
        assert!(patched_lf.contains("mm.unload_all_models()"));
        assert!(patched_lf.contains("mm.soft_empty_cache()"));
        assert!(patch_nodesai_swap_init_source(&patched_lf).is_none(), "second pass must be idempotent");

        let orig_crlf = orig_lf.replace('\n', "\r\n");
        let patched_crlf = patch_nodesai_swap_init_source(&orig_crlf).expect("should patch CRLF source");
        assert!(patched_crlf.contains("\r\n            z_len = z.shape[-1]\r\n"));
        assert!(patched_crlf.contains(NODESAI_SWAP_PATCH_MARKER));
        assert!(patched_crlf.contains("mm.unload_all_models()\r\n"));
        assert!(!patched_crlf.contains("audio_mask.zero_()"));
        assert!(patch_nodesai_swap_init_source(&patched_crlf).is_none());
    }

    #[test]
    fn patch_nodesai_swap_init_source_upgrades_v1_to_v2() {
        let legacy_v1 = concat!(
            "        if keep_audio and audio is not None and audio_vae is not None:\n",
            "            # XAXiX patch: keep audio_mask strictly homogeneous (0.0 or 1.0) so MiniMax H3\n",
            "            # never enters the broken mixed-mask branch in comfy/ldm/minimax/model.py:819\n",
            "            z = _encode_ref_audio(audio_vae, audio)[0].to(video.device)[..., :audio_t]\n",
            "            z_len = z.shape[-1]\n",
            "            if z_len > 0:\n",
            "                audio_latent[..., :z_len] = z\n",
            "                if z_len < audio_t:\n",
            "                    audio_latent[..., z_len:] = z[..., -1:].expand(*z.shape[:-1], audio_t - z_len)\n",
            "                audio_mask.zero_()\n",
            "        return ({\"samples\": comfy.nested_tensor.NestedTensor((video, audio_latent)),\n",
        );
        let upgraded = patch_nodesai_swap_init_source(legacy_v1).expect("should upgrade v1 to v2");
        assert!(upgraded.contains(NODESAI_SWAP_PATCH_MARKER));
        assert!(!upgraded.contains("audio_mask.zero_()"));
        assert!(!upgraded.contains("audio_mask[..., :z.shape[-1]] = 0.0"));
        assert!(upgraded.contains("mm.unload_all_models()"));
        assert!(patch_nodesai_swap_init_source(&upgraded).is_none());
    }

    #[test]
    fn patch_nodesai_swap_init_source_ignores_unmatched_content() {
        assert!(patch_nodesai_swap_init_source("def foo():\n    return 1\n").is_none());
        assert!(patch_nodesai_swap_init_source("").is_none());
    }

    #[test]
    fn ensure_nodesai_swap_audio_mask_patch_updates_file_on_disk() {
        let temp_dir = std::env::temp_dir().join(format!(
            "xaxix_nodesai_swap_patch_test_{}",
            std::process::id()
        ));
        let node_dir = temp_dir
            .join("comfyui")
            .join("ComfyUI")
            .join("custom_nodes")
            .join("nodesai-swap");
        std::fs::create_dir_all(&node_dir).unwrap();
        let init_py = node_dir.join("__init__.py");
        let orig = concat!(
            "        if keep_audio and audio is not None and audio_vae is not None:\n",
            "            z = _encode_ref_audio(audio_vae, audio)[0].to(video.device)[..., :audio_t]\n",
            "            audio_latent[..., :z.shape[-1]] = z\n",
            "            audio_mask[..., :z.shape[-1]] = 0.0\n",
            "        return ({\"samples\": comfy.nested_tensor.NestedTensor((video, audio_latent)),\n",
        );
        std::fs::write(&init_py, orig).unwrap();

        assert!(ensure_nodesai_swap_audio_mask_patch(&temp_dir));
        let updated = std::fs::read_to_string(&init_py).unwrap();
        assert!(updated.contains(NODESAI_SWAP_PATCH_MARKER));
        assert!(!updated.contains("audio_mask.zero_()"));
        assert!(updated.contains("mm.unload_all_models()"));
        assert!(!ensure_nodesai_swap_audio_mask_patch(&temp_dir));

        let _ = std::fs::remove_dir_all(&temp_dir);
    }

    #[test]
    fn test_classify_system_stats_ownership() {
        let ws = r"G:\XAXiX_Workspace";
        let own = r#"{"system":{"argv":["G:\\XAXiX_Workspace\\comfyui\\ComfyUI\\main.py","--port","8188","--output-directory","G:\\XAXiX_Workspace\\outputs\\images"]}}"#;
        assert_eq!(
            classify_system_stats_ownership(own, ws),
            ComfyPortProbe::OwnWorkspace
        );

        let foreign = r#"{"system":{"argv":["D:\\OtherComfy\\ComfyUI\\main.py","--listen","127.0.0.1","--port","8188"]}}"#;
        assert_eq!(
            classify_system_stats_ownership(foreign, ws),
            ComfyPortProbe::ForeignInstance {
                detected_argv: r"D:\OtherComfy\ComfyUI\main.py --listen 127.0.0.1".to_string()
            }
        );

        let relative = r#"{"system":{"argv":["main.py","--port","8188"]}}"#;
        assert_eq!(
            classify_system_stats_ownership(relative, ws),
            ComfyPortProbe::ForeignInstance {
                detected_argv: "main.py --port 8188".to_string()
            }
        );

        assert_eq!(
            classify_system_stats_ownership("not json at all", ws),
            ComfyPortProbe::NotRunning
        );
    }

    #[test]
    fn test_detect_comfy_preview_method_defaults_to_latent2rgb_and_detects_taesd() {
        let dir = std::env::temp_dir().join(format!("xaxix_taesd_test_{}", uuid::Uuid::new_v4()));
        std::fs::create_dir_all(&dir).unwrap();
        assert_eq!(detect_comfy_preview_method(&dir), "latent2rgb");

        let vae_approx = dir.join("comfyui").join("ComfyUI").join("models").join("vae_approx");
        std::fs::create_dir_all(&vae_approx).unwrap();
        std::fs::write(vae_approx.join("taesd_decoder.safetensors"), b"stub").unwrap();
        assert_eq!(detect_comfy_preview_method(&dir), "taesd");

        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn test_wait_port_free_detects_release() {
        let listener = std::net::TcpListener::bind("127.0.0.1:0").expect("bind ephemeral port");
        let port = listener.local_addr().expect("local addr").port();
        let handle = std::thread::spawn(move || {
            std::thread::sleep(std::time::Duration::from_millis(250));
            drop(listener);
        });
        assert!(wait_port_free_blocking(port, std::time::Duration::from_secs(3)));
        let _ = handle.join();
    }
}
