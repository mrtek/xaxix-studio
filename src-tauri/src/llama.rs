use std::io::{BufRead, BufReader, Read};
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex};
use std::time::{Instant, SystemTime};

use serde::Serialize;
use tauri::{AppHandle, Emitter};

static LLAMA_EVENT_APP: Mutex<Option<AppHandle>> = Mutex::new(None);

#[derive(Debug, Clone, Serialize)]
pub struct AiAgentProgressPayload {
    pub active: bool,
    pub task: String,
    pub stage: String,
    pub tokens: u32,
    pub tokens_per_sec: f32,
    pub elapsed_ms: u64,
}

#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct SseChunkDelta {
    pub content: String,
    pub reasoning: String,
    pub done: bool,
    pub usage_tokens: Option<u32>,
}

pub fn register_llama_event_app(app: &AppHandle) {
    if let Ok(mut g) = LLAMA_EVENT_APP.lock() {
        *g = Some(app.clone());
    }
}

pub fn emit_ai_agent_progress(payload: AiAgentProgressPayload) {
    if let Ok(g) = LLAMA_EVENT_APP.lock() {
        if let Some(app) = g.as_ref() {
            let _ = app.emit("ai-agent-progress", payload);
        }
    }
}

/// Parses a single SSE line from llama.cpp / OpenAI-compatible `/v1/chat/completions` streaming.
pub fn parse_sse_line(line: &str) -> Option<SseChunkDelta> {
    let trimmed = line.trim();
    if trimmed.is_empty() || trimmed.starts_with(':') {
        return None;
    }
    let data = trimmed.strip_prefix("data:")?.trim();
    if data == "[DONE]" {
        return Some(SseChunkDelta {
            done: true,
            ..Default::default()
        });
    }
    let val: serde_json::Value = serde_json::from_str(data).ok()?;
    let delta = val.pointer("/choices/0/delta");
    let content = delta
        .and_then(|d| d.get("content"))
        .and_then(|v| v.as_str())
        .unwrap_or("")
        .to_string();
    let reasoning = delta
        .and_then(|d| d.get("reasoning_content"))
        .and_then(|v| v.as_str())
        .unwrap_or("")
        .to_string();
    let usage_tokens = val
        .pointer("/usage/completion_tokens")
        .and_then(|v| v.as_u64())
        .map(|n| n as u32);
    if content.is_empty() && reasoning.is_empty() && usage_tokens.is_none() {
        return None;
    }
    Some(SseChunkDelta {
        content,
        reasoning,
        done: false,
        usage_tokens,
    })
}

/// Calls llama.cpp `/v1/chat/completions` with `"stream": true`, emitting throttled
/// `ai-agent-progress` events (~250 ms) with stage, token count, speed, and elapsed time.
/// Falls back seamlessly if the server returns a non-SSE JSON body.
pub async fn stream_chat_completion(
    client: &reqwest::Client,
    url: &str,
    mut payload: serde_json::Value,
    task: &str,
    stage_label: &str,
    ui_lang: &str,
) -> Result<String, String> {
    if let Some(obj) = payload.as_object_mut() {
        obj.insert("stream".to_string(), serde_json::json!(true));
    }

    let start = Instant::now();
    let task_s = task.to_string();
    let stage_prep = crate::i18n::tr(ui_lang, "Анализ запроса...", "Analyzing request...").to_string();
    let stage_gen = stage_label.to_string();

    emit_ai_agent_progress(AiAgentProgressPayload {
        active: true,
        task: task_s.clone(),
        stage: stage_prep.clone(),
        tokens: 0,
        tokens_per_sec: 0.0,
        elapsed_ms: 0,
    });

    let got_first_token = Arc::new(AtomicBool::new(false));
    let done_flag = Arc::new(AtomicBool::new(false));
    let hb_first = Arc::clone(&got_first_token);
    let hb_done = Arc::clone(&done_flag);
    let hb_task = task_s.clone();
    let hb_stage = stage_prep.clone();
    let hb_handle = tokio::spawn(async move {
        while !hb_done.load(Ordering::Relaxed) && !hb_first.load(Ordering::Relaxed) {
            tokio::time::sleep(tokio::time::Duration::from_millis(250)).await;
            if hb_done.load(Ordering::Relaxed) || hb_first.load(Ordering::Relaxed) {
                break;
            }
            emit_ai_agent_progress(AiAgentProgressPayload {
                active: true,
                task: hb_task.clone(),
                stage: hb_stage.clone(),
                tokens: 0,
                tokens_per_sec: 0.0,
                elapsed_ms: start.elapsed().as_millis() as u64,
            });
        }
    });

    let finish_clear = |tokens: u32, tps: f32| {
        done_flag.store(true, Ordering::Relaxed);
        emit_ai_agent_progress(AiAgentProgressPayload {
            active: false,
            task: task_s.clone(),
            stage: stage_gen.clone(),
            tokens,
            tokens_per_sec: tps,
            elapsed_ms: start.elapsed().as_millis() as u64,
        });
    };

    let mut resp = match client.post(url).json(&payload).send().await {
        Ok(r) => r,
        Err(e) => {
            finish_clear(0, 0.0);
            let _ = hb_handle.await;
            return Err(format!("HTTP error ({url}): {e}"));
        }
    };

    if !resp.status().is_success() {
        let status = resp.status();
        let err_body = resp.text().await.unwrap_or_default();
        finish_clear(0, 0.0);
        let _ = hb_handle.await;
        return Err(format!("HTTP {status}: {err_body}"));
    }

    let content_type = resp
        .headers()
        .get(reqwest::header::CONTENT_TYPE)
        .and_then(|v| v.to_str().ok())
        .unwrap_or("")
        .to_ascii_lowercase();

    // Graceful non-SSE JSON fallback
    if content_type.contains("application/json") && !content_type.contains("event-stream") {
        let body: serde_json::Value = match resp.json().await {
            Ok(v) => v,
            Err(e) => {
                finish_clear(0, 0.0);
                let _ = hb_handle.await;
                return Err(format!("JSON parse error: {e}"));
            }
        };
        let text = body
            .pointer("/choices/0/message/content")
            .and_then(|v| v.as_str())
            .unwrap_or("")
            .to_string();
        let usage = body
            .pointer("/usage/completion_tokens")
            .and_then(|v| v.as_u64())
            .map(|n| n as u32)
            .unwrap_or(0);
        finish_clear(usage, 0.0);
        let _ = hb_handle.await;
        return Ok(text);
    }

    let mut line_buf = String::new();
    let mut full_content = String::new();
    let mut approx_tokens: u32 = 0;
    let mut last_emit = Instant::now();
    let mut gen_start: Option<Instant> = None;

    while let Some(chunk_res) = resp.chunk().await.transpose() {
        let chunk = match chunk_res {
            Ok(c) => c,
            Err(e) => {
                finish_clear(approx_tokens, 0.0);
                let _ = hb_handle.await;
                return Err(format!("Stream read error: {e}"));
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
                if !delta.content.is_empty() || !delta.reasoning.is_empty() {
                    if !got_first_token.swap(true, Ordering::Relaxed) {
                        gen_start = Some(Instant::now());
                    }
                    if !delta.content.is_empty() {
                        full_content.push_str(&delta.content);
                    }
                    approx_tokens = approx_tokens.saturating_add(1);
                    if last_emit.elapsed().as_millis() >= 250 {
                        let gen_secs = gen_start
                            .map(|g| g.elapsed().as_secs_f32())
                            .unwrap_or(0.0)
                            .max(0.1);
                        let tps = (approx_tokens as f32 / gen_secs * 10.0).round() / 10.0;
                        emit_ai_agent_progress(AiAgentProgressPayload {
                            active: true,
                            task: task_s.clone(),
                            stage: stage_gen.clone(),
                            tokens: approx_tokens,
                            tokens_per_sec: tps,
                            elapsed_ms: start.elapsed().as_millis() as u64,
                        });
                        last_emit = Instant::now();
                    }
                }
                if delta.done {
                    break;
                }
            }
        }
    }

    if !line_buf.trim().is_empty() {
        if let Some(delta) = parse_sse_line(&line_buf) {
            if !delta.content.is_empty() {
                full_content.push_str(&delta.content);
                approx_tokens = approx_tokens.saturating_add(1);
            }
        }
    }

    let gen_secs = gen_start
        .map(|g| g.elapsed().as_secs_f32())
        .unwrap_or(0.0)
        .max(0.1);
    let final_tps = if approx_tokens > 0 {
        (approx_tokens as f32 / gen_secs * 10.0).round() / 10.0
    } else {
        0.0
    };
    finish_clear(approx_tokens, final_tps);
    let _ = hb_handle.await;
    Ok(full_content)
}

use crate::comfy::{classify_log_line, is_real_executable, EngineLogPayload, EngineState};
use crate::process_manager::{configure_hidden_command, ProcessRegistry};

pub struct LlamaManager {
    pub process_pid: Mutex<Option<u32>>,
    pub is_running: Arc<AtomicBool>,
    pub is_busy: Arc<AtomicBool>,
    pub engine_state: Arc<EngineState>,
    start_lock: Arc<tokio::sync::Mutex<()>>,
}

impl LlamaManager {
    pub fn new(engine_state: Arc<EngineState>) -> Self {
        Self {
            process_pid: Mutex::new(None),
            is_running: Arc::new(AtomicBool::new(false)),
            is_busy: Arc::new(AtomicBool::new(false)),
            engine_state,
            start_lock: Arc::new(tokio::sync::Mutex::new(())),
        }
    }

    pub fn get_status(&self) -> String {
        if self.is_busy.load(Ordering::SeqCst) {
            "busy".to_string()
        } else if self.is_running.load(Ordering::SeqCst) {
            "ready".to_string()
        } else {
            "idle".to_string()
        }
    }

    pub fn set_busy(&self, busy: bool, app: &AppHandle) {
        register_llama_event_app(app);
        self.is_busy.store(busy, Ordering::SeqCst);
        let status = if busy { "busy" } else if self.is_running.load(Ordering::SeqCst) { "ready" } else { "idle" };
        self.engine_state.set_llama(status, app);
    }

    pub async fn ensure_started(
        &self,
        workspace_path: &str,
        registry: &ProcessRegistry,
        app: AppHandle,
    ) -> Result<u32, String> {
        register_llama_event_app(&app);
        let _start_guard = self.start_lock.lock().await;
        let port = crate::downloader::load_workspace_config(workspace_path)
            .map(|c| c.llama_port)
            .unwrap_or(8189);
        let health_url = format!("http://127.0.0.1:{port}/health");
        let client = reqwest::Client::builder()
            .timeout(std::time::Duration::from_millis(500))
            .build()
            .unwrap_or_default();

        if self.is_running.load(Ordering::SeqCst) {
            if let Ok(resp) = client.get(&health_url).send().await {
                if resp.status().is_success() {
                    if let Ok(lock) = self.process_pid.lock() {
                        if let Some(pid) = *lock {
                            return Ok(pid);
                        }
                    }
                }
            }
            // Stale running state (process died or port unreachable): clean up before restarting
            let _ = self.stop(registry, app.clone());
        }

        let pid = self.start_unlocked(workspace_path, registry, app.clone()).await?;
        emit_llama_log(&app, "info", "ИИ-агент llama.cpp готов к приёму запросов.");
        self.set_busy(false, &app);

        Ok(pid)
    }

    pub async fn start(
        &self,
        workspace_path: &str,
        registry: &ProcessRegistry,
        app: AppHandle,
    ) -> Result<u32, String> {
        let _start_guard = self.start_lock.lock().await;
        self.start_unlocked(workspace_path, registry, app).await
    }

    async fn start_unlocked(
        &self,
        workspace_path: &str,
        registry: &ProcessRegistry,
        app: AppHandle,
    ) -> Result<u32, String> {
        if self.is_running.load(Ordering::SeqCst) {
            if let Ok(lock) = self.process_pid.lock() {
                if let Some(pid) = *lock {
                    return Ok(pid);
                }
            }
            return Ok(0);
        }

        let base = Path::new(workspace_path);
        let specs = crate::hardware::detect_hardware();
        let llm_dir = base.join("models").join("llm");
        let server_exe = base.join("llama_cpp").join("llama-server.exe");

        let llm_profile = crate::downloader::load_workspace_config(workspace_path)
            .ok()
            .and_then(|c| c.llm_profile);
        let (model_path, expected_mmproj_from_profile) = resolve_llm_model_and_mmproj(
            &llm_dir,
            llm_profile.as_deref(),
            &specs.preset.llm_model,
        );
        if model_path
            .file_name()
            .and_then(|n| n.to_str())
            .is_some_and(|n| n != specs.preset.llm_model)
            && llm_profile.is_none()
        {
            emit_llama_log(
                &app,
                "warn",
                &format!(
                    "Модель пресета '{}' ещё не скачана, временно использую установленную '{}'.",
                    specs.preset.llm_model,
                    model_path.file_name().and_then(|n| n.to_str()).unwrap_or("")
                ),
            );
        }

        let ui_lang = crate::i18n::resolve_ui_language(None, Some(workspace_path));
        let is_en = crate::i18n::is_en(ui_lang);

        let port = crate::downloader::load_workspace_config(workspace_path)
            .map(|c| c.llama_port)
            .unwrap_or(8189);

        let mock_mode = std::env::var("XAXIX_MOCK_LLAMA").ok().as_deref() == Some("1");

        if !mock_mode {
            if !server_exe.exists() || !is_real_executable(&server_exe) {
                let err_msg = if is_en {
                    format!(
                        "llama-server executable not found ({}). Install or reinstall \"llama.cpp\" in Settings or the Setup Wizard.",
                        server_exe.display()
                    )
                } else {
                    format!(
                        "Не найден исполняемый файл llama-server ({}). Установите или переустановите компонент «llama.cpp» в разделе «Настройки» или Мастере настройки.",
                        server_exe.display()
                    )
                };
                emit_llama_log(&app, "error", &err_msg);
                self.is_running.store(false, Ordering::SeqCst);
                self.is_busy.store(false, Ordering::SeqCst);
                self.engine_state.set_llama("idle", &app);
                return Err(err_msg);
            }

            if !model_path.exists() {
                let err_msg = if is_en {
                    format!(
                        "GGUF language model file not found ({}). Download the model in Settings or the Setup Wizard.",
                        model_path.display()
                    )
                } else {
                    format!(
                        "Не найден файл языковой модели GGUF ({}). Скачайте модель в разделе «Настройки» или Мастере настройки.",
                        model_path.display()
                    )
                };
                emit_llama_log(&app, "error", &err_msg);
                self.is_running.store(false, Ordering::SeqCst);
                self.is_busy.store(false, Ordering::SeqCst);
                self.engine_state.set_llama("idle", &app);
                return Err(err_msg);
            }

            match std::net::TcpListener::bind(("127.0.0.1", port)) {
                Ok(listener) => {
                    drop(listener);
                }
                Err(e) => {
                    let err_msg = if is_en {
                        format!(
                            "Port 127.0.0.1:{port} is already in use by another process ({e}). Free the port before starting llama.cpp."
                        )
                    } else {
                        format!(
                            "Порт 127.0.0.1:{port} уже занят другим процессом ({e}). Освободите порт перед запуском llama.cpp."
                        )
                    };
                    emit_llama_log(&app, "error", &err_msg);
                    self.is_running.store(false, Ordering::SeqCst);
                    self.is_busy.store(false, Ordering::SeqCst);
                    self.engine_state.set_llama("idle", &app);
                    return Err(err_msg);
                }
            }
        }

        // Always release ComfyUI VRAM and pinned RAM before loading llama-server
        // (critical on 32 GB RAM / AMD systems and heavy models like Qwen3.5-35B-A3B).
        crate::comfy_client::free_comfy_memory(Some(&app), 8188, true).await;

        emit_llama_log(
            &app,
            "info",
            &format!("Инициализация сервера llama.cpp (127.0.0.1:{port})..."),
        );

        let is_real = !mock_mode && is_real_executable(&server_exe) && model_path.exists();
        let selected_name = model_path
            .file_name()
            .and_then(|n| n.to_str())
            .unwrap_or("");
        let expected_mmproj = if selected_name.is_empty() {
            expected_mmproj_from_profile
        } else {
            crate::hardware::expected_mmproj_for_model(selected_name)
        };
        let (mmproj_opt, mmproj_warn) = resolve_mmproj_path_for(base, Some(expected_mmproj));

        if is_real {
            if let Some(ref mm) = mmproj_opt {
                emit_llama_log(
                    &app,
                    "info",
                    &format!(
                        "Найден визуальный проектор mmproj ({}) — включён мультимодальный VLM-режим (-fit on).",
                        mm.display()
                    ),
                );
            } else if let Some(ref warn) = mmproj_warn {
                emit_llama_log(&app, "warn", warn);
            }
        }

        let attempt_res = self
            .spawn_and_wait_llama(
                port,
                &server_exe,
                &model_path,
                mmproj_opt.as_deref(),
                &specs.gpu,
                is_real,
                false,
                registry,
                &app,
            )
            .await;

        match attempt_res {
            Ok(pid) => Ok(pid),
            Err(first_err) => {
                let is_oom_or_mmproj = first_err.contains("VRAM")
                    || first_err.contains("mmproj")
                    || first_err.contains("видеопамяти");
                if is_real
                    && specs.gpu.is_amd
                    && specs.gpu.vram_gb <= 8.5
                    && mmproj_opt.is_some()
                    && is_oom_or_mmproj
                {
                    emit_llama_log(
                        &app,
                        "warn",
                        "AMD GPU ≤ 8.5 ГБ (WDDM): нехватка VRAM при загрузке mmproj. Повторный запуск с --no-mmproj-offload...",
                    );
                    self.spawn_and_wait_llama(
                        port,
                        &server_exe,
                        &model_path,
                        mmproj_opt.as_deref(),
                        &specs.gpu,
                        true,
                        true,
                        registry,
                        &app,
                    )
                    .await
                } else {
                    Err(first_err)
                }
            }
        }
    }

    #[allow(clippy::too_many_arguments)]
    async fn spawn_and_wait_llama(
        &self,
        port: u16,
        server_exe: &Path,
        model_path: &Path,
        mmproj_path: Option<&Path>,
        gpu: &crate::hardware::GpuInfo,
        is_real: bool,
        force_no_mmproj_offload: bool,
        registry: &ProcessRegistry,
        app: &AppHandle,
    ) -> Result<u32, String> {
        let mut cmd = if is_real {
            let args = build_llama_server_args_with_options(
                port,
                model_path,
                mmproj_path,
                gpu,
                force_no_mmproj_offload,
            );
            let mut c = Command::new(server_exe);
            c.args(&args);
            c
        } else {
            emit_llama_log(
                app,
                "warn",
                &format!(
                    "Запуск llama-server в тестовом режиме эмуляции (XAXIX_MOCK_LLAMA=1, {}).",
                    server_exe.display()
                ),
            );
            #[cfg(target_os = "windows")]
            {
                let mut c = Command::new("cmd");
                c.args(["/C", &format!("echo llama-server Mock running on 127.0.0.1:{port} && timeout /T 86400")]);
                c
            }
            #[cfg(not(target_os = "windows"))]
            {
                let mut c = Command::new("sh");
                c.args(["-c", "echo llama-server Mock running && sleep 86400"]);
                c
            }
        };

        cmd.stdout(Stdio::piped());
        cmd.stderr(Stdio::piped());
        configure_hidden_command(&mut cmd);

        let ui_lang = crate::i18n::current_ui_language();
        let is_en = crate::i18n::is_en(ui_lang);
        let mut child = cmd.spawn().map_err(|e| {
            let msg = if is_en {
                format!("Failed to start llama-server process: {e}")
            } else {
                format!("Не удалось запустить процесс llama-server: {e}")
            };
            emit_llama_log(&app, "error", &msg);
            self.engine_state.set_llama("idle", &app);
            msg
        })?;

        let pid = child.id();
        registry.register(pid);

        if let Ok(mut lock) = self.process_pid.lock() {
            *lock = Some(pid);
        }

        let app_stdout = app.clone();
        if let Some(stdout) = child.stdout.take() {
            std::thread::spawn(move || {
                let reader = BufReader::new(stdout);
                for line in reader.lines() {
                    if let Ok(l) = line {
                        let log_type = classify_log_line(&l);
                        emit_llama_log(&app_stdout, &log_type, &l);
                    }
                }
            });
        }

        let stderr_buf: Arc<Mutex<Vec<String>>> = Arc::new(Mutex::new(Vec::new()));
        let stderr_buf_reader = Arc::clone(&stderr_buf);
        let app_stderr = app.clone();
        if let Some(stderr) = child.stderr.take() {
            std::thread::spawn(move || {
                let reader = BufReader::new(stderr);
                for line in reader.lines() {
                    if let Ok(l) = line {
                        if let Ok(mut buf) = stderr_buf_reader.lock() {
                            if buf.len() >= 120 {
                                buf.remove(0);
                            }
                            buf.push(l.clone());
                        }
                        let log_type = classify_log_line(&l);
                        emit_llama_log(&app_stderr, &log_type, &l);
                    }
                }
            });
        }

        let is_running_exit = Arc::clone(&self.is_running);
        let is_busy_exit = Arc::clone(&self.is_busy);
        let child_exited = Arc::new(AtomicBool::new(false));
        let child_exited_mon = Arc::clone(&child_exited);
        let exit_code: Arc<Mutex<Option<i32>>> = Arc::new(Mutex::new(None));
        let exit_code_mon = Arc::clone(&exit_code);
        let app_exit = app.clone();
        let engine_state_exit = Arc::clone(&self.engine_state);
        std::thread::spawn(move || {
            let status_res = child.wait();
            if let Ok(status) = status_res {
                if let Ok(mut ec) = exit_code_mon.lock() {
                    *ec = status.code();
                }
            }
            child_exited_mon.store(true, Ordering::SeqCst);
            is_running_exit.store(false, Ordering::SeqCst);
            is_busy_exit.store(false, Ordering::SeqCst);
            engine_state_exit.set_llama("idle", &app_exit);
            emit_llama_log(&app_exit, "warn", "Сервер llama.cpp остановлен.");
        });

        if is_real {
            register_llama_event_app(&app);
            self.engine_state.set_llama("busy", &app);
            emit_llama_log(&app, "info", "Ожидание готовности сервера llama.cpp (/health)...");
            let startup_stage = if is_en {
                "Loading model into VRAM..."
            } else {
                "Загрузка модели в VRAM..."
            };
            let startup_clock = Instant::now();
            emit_ai_agent_progress(AiAgentProgressPayload {
                active: true,
                task: "startup".to_string(),
                stage: startup_stage.to_string(),
                tokens: 0,
                tokens_per_sec: 0.0,
                elapsed_ms: 0,
            });

            let client = reqwest::Client::builder()
                .timeout(std::time::Duration::from_millis(500))
                .build()
                .unwrap_or_default();

            let health_url = format!("http://127.0.0.1:{port}/health");
            let mut is_healthy = false;

            // Poll up to 150 times * 400ms = 60 seconds
            for _ in 0..150 {
                if child_exited.load(Ordering::SeqCst) {
                    emit_ai_agent_progress(AiAgentProgressPayload {
                        active: false,
                        task: "startup".to_string(),
                        stage: startup_stage.to_string(),
                        tokens: 0,
                        tokens_per_sec: 0.0,
                        elapsed_ms: startup_clock.elapsed().as_millis() as u64,
                    });
                    // Brief wait so stderr reader thread finishes draining pipe
                    tokio::time::sleep(tokio::time::Duration::from_millis(80)).await;
                    if let Ok(mut lock) = self.process_pid.lock() {
                        if let Some(old_pid) = lock.take() {
                            registry.unregister(old_pid);
                        }
                    }
                    self.is_running.store(false, Ordering::SeqCst);
                    self.is_busy.store(false, Ordering::SeqCst);
                    self.engine_state.set_llama("idle", &app);

                    let lines = stderr_buf.lock().map(|b| b.clone()).unwrap_or_default();
                    let code = exit_code.lock().ok().and_then(|c| *c);
                    let explained = explain_failure(&lines, code, port);
                    emit_llama_log(&app, "error", &explained);
                    return Err(explained);
                }

                tokio::time::sleep(tokio::time::Duration::from_millis(400)).await;
                emit_ai_agent_progress(AiAgentProgressPayload {
                    active: true,
                    task: "startup".to_string(),
                    stage: startup_stage.to_string(),
                    tokens: 0,
                    tokens_per_sec: 0.0,
                    elapsed_ms: startup_clock.elapsed().as_millis() as u64,
                });

                if let Ok(resp) = client.get(&health_url).send().await {
                    if resp.status().is_success() {
                        is_healthy = true;
                        break;
                    }
                }
            }

            emit_ai_agent_progress(AiAgentProgressPayload {
                active: false,
                task: "startup".to_string(),
                stage: startup_stage.to_string(),
                tokens: 0,
                tokens_per_sec: 0.0,
                elapsed_ms: startup_clock.elapsed().as_millis() as u64,
            });

            if !is_healthy {
                let lines = stderr_buf.lock().map(|b| b.clone()).unwrap_or_default();
                let code = exit_code.lock().ok().and_then(|c| *c);
                let _ = self.stop(registry, app.clone());
                let err_msg = if lines.is_empty() {
                    if is_en {
                        format!("Timed out waiting for llama-server readiness at 127.0.0.1:{port} (/health) after 60s.")
                    } else {
                        format!("Таймаут ожидания готовности llama-server на 127.0.0.1:{port} (/health) за 60с.")
                    }
                } else {
                    let diag = explain_failure(&lines, code, port);
                    if is_en {
                        format!("Timed out waiting for llama-server readiness at 127.0.0.1:{port} (60s). {diag}")
                    } else {
                        format!("Таймаут ожидания готовности llama-server на 127.0.0.1:{port} (60с). {diag}")
                    }
                };
                emit_llama_log(&app, "error", &err_msg);
                return Err(err_msg);
            }
        }

        self.is_running.store(true, Ordering::SeqCst);
        self.engine_state.set_llama("ready", &app);
        emit_llama_log(
            &app,
            "info",
            &format!("Сервер llama.cpp готов к работе (PID: {pid}, порт {port})."),
        );

        Ok(pid)
    }

    pub fn stop(&self, registry: &ProcessRegistry, app: AppHandle) -> Result<bool, String> {
        let pid_opt = {
            let mut lock = self.process_pid.lock().map_err(|e| e.to_string())?;
            lock.take()
        };

        let had_pid = pid_opt.is_some();
        if let Some(pid) = pid_opt {
            crate::process_manager::kill_pid(pid);
            registry.unregister(pid);
        }

        let was_flag_running = self.is_running.swap(false, Ordering::SeqCst);
        let port_busy = is_llama_port_busy(8189);
        let was_active = should_log_llama_unload(had_pid, was_flag_running, port_busy);

        self.is_busy.store(false, Ordering::SeqCst);
        self.engine_state.set_llama("idle", &app);
        if was_active {
            emit_llama_log(&app, "info", "llama.cpp выгружен из памяти (VRAM освобождён).");
        }

        Ok(was_active)
    }
}

fn is_llama_port_busy(port: u16) -> bool {
    let addr: std::net::SocketAddr = format!("127.0.0.1:{port}").parse().unwrap();
    std::net::TcpStream::connect_timeout(&addr, std::time::Duration::from_millis(80)).is_ok()
}

pub fn should_log_llama_unload(had_pid: bool, was_running: bool, port_busy: bool) -> bool {
    had_pid || was_running || port_busy
}

pub fn emit_llama_log(app: &AppHandle, log_type: &str, message: &str) {
    crate::logger::AppLogger::log(log_type, "llama", message);
    let payload = EngineLogPayload {
        id: format!("{:?}_{}", SystemTime::now(), fastrand_u32()),
        timestamp: current_time_str(),
        r#type: log_type.to_string(),
        message: message.to_string(),
        source: Some("llama".to_string()),
    };
    let _ = app.emit("llama-log", payload);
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
    nanos ^ 0x6ca3b841
}

/// Minimum expected byte size for `mmproj-model-bf16.gguf` (matches `downloader.rs` `min_bytes`).
pub const MIN_MMPROJ_BYTES: u64 = 500 * 1024 * 1024;

/// Resolves a valid multimodal projector (`mmproj`) GGUF file in `<workspace>/models/llm/`.
/// Rejects missing, 0-byte, stub, non-GGUF (e.g. HTML 404), and truncated `< 500 MiB` files with
/// a clear Russian warning so the caller can fall back cleanly to text-only `llama-server` mode.
/// Resolves the LLM GGUF path and its strictly matching `mmproj` filename based on the user's
/// profile (`"light_9b"` | `"max_35b"` | `"auto"` / `None`). Falls back cleanly to `preset_default`
/// and then any installed supported model.
pub fn resolve_llm_model_and_mmproj(
    llm_dir: &Path,
    profile: Option<&str>,
    preset_default: &str,
) -> (PathBuf, &'static str) {
    let norm = profile.unwrap_or("auto").trim().to_ascii_lowercase();
    let ordered: Vec<&str> = match norm.as_str() {
        "light_9b" | "9b" => vec![
            crate::hardware::LLM_QWEN35_9B_Q4_MODEL,
            crate::hardware::LLM_QWEN35_9B_Q6_MODEL,
            crate::hardware::LLM_QWEN3_VL_MODEL,
            preset_default,
            crate::hardware::LLM_QWEN35_35B_Q4_MODEL,
            crate::hardware::LLM_QWEN35_35B_IQ4_MODEL,
            crate::hardware::LLM_GEMMA4_MODEL,
        ],
        "max_35b" | "35b" => vec![
            crate::hardware::LLM_QWEN35_35B_Q4_MODEL,
            crate::hardware::LLM_QWEN35_35B_IQ4_MODEL,
            preset_default,
            crate::hardware::LLM_QWEN35_9B_Q6_MODEL,
            crate::hardware::LLM_QWEN35_9B_Q4_MODEL,
            crate::hardware::LLM_QWEN3_VL_MODEL,
            crate::hardware::LLM_GEMMA4_MODEL,
        ],
        _ => vec![
            preset_default,
            crate::hardware::LLM_QWEN35_9B_Q4_MODEL,
            crate::hardware::LLM_QWEN35_9B_Q6_MODEL,
            crate::hardware::LLM_QWEN35_35B_IQ4_MODEL,
            crate::hardware::LLM_QWEN35_35B_Q4_MODEL,
            crate::hardware::LLM_QWEN3_VL_MODEL,
            crate::hardware::LLM_GEMMA4_MODEL,
        ],
    };
    let chosen_name = ordered
        .into_iter()
        .find(|name| llm_dir.join(name).is_file())
        .unwrap_or(preset_default);
    let expected_mmproj = crate::hardware::expected_mmproj_for_model(chosen_name);
    (llm_dir.join(chosen_name), expected_mmproj)
}

pub fn resolve_mmproj_path(workspace: &Path) -> (Option<PathBuf>, Option<String>) {
    resolve_mmproj_path_for(workspace, None)
}

pub fn resolve_mmproj_path_for(
    workspace: &Path,
    preferred_filename: Option<&str>,
) -> (Option<PathBuf>, Option<String>) {
    let llm_dir = workspace.join("models").join("llm");
    let preferred = llm_dir.join(preferred_filename.unwrap_or(crate::hardware::LLM_GEMMA4_MMPROJ));
    let allow_any_mmproj = preferred_filename.is_none();

    let candidate = if preferred.exists() {
        Some(preferred)
    } else if allow_any_mmproj && llm_dir.is_dir() {
        std::fs::read_dir(&llm_dir)
            .ok()
            .into_iter()
            .flatten()
            .flatten()
            .map(|e| e.path())
            .find(|p| {
                p.is_file()
                    && p.extension()
                        .and_then(|e| e.to_str())
                        .map(|e| e.eq_ignore_ascii_case("gguf"))
                        .unwrap_or(false)
                    && p.file_name()
                        .and_then(|n| n.to_str())
                        .map(|n| n.to_lowercase().contains("mmproj"))
                        .unwrap_or(false)
            })
    } else {
        None
    };

    let Some(path) = candidate else {
        return (
            None,
            Some(
                "Визуальный проектор mmproj не найден в models/llm/. ИИ-агент запущен в текстовом режиме — докачайте компонент «mmproj» в разделе «Настройки»."
                    .to_string(),
            ),
        );
    };

    let meta = match std::fs::metadata(&path) {
        Ok(m) if m.is_file() => m,
        _ => {
            return (
                None,
                Some(format!(
                    "Файл визуального проектора mmproj недоступен ({}). ИИ-агент запущен в текстовом режиме.",
                    path.display()
                )),
            );
        }
    };

    if meta.len() == 0 {
        return (
            None,
            Some(format!(
                "Файл визуального проектора mmproj повреждён (0 байт): {}. ИИ-агент запущен в текстовом режиме — переустановите компонент «mmproj» в разделе «Настройки».",
                path.display()
            )),
        );
    }

    let mut head = [0u8; 64];
    let n = match std::fs::File::open(&path).and_then(|mut f| f.read(&mut head)) {
        Ok(n) => n,
        Err(e) => {
            return (
                None,
                Some(format!(
                    "Не удалось прочитать заголовок визуального проектора mmproj ({}): {e}. ИИ-агент запущен в текстовом режиме.",
                    path.display()
                )),
            );
        }
    };
    let slice = &head[..n];
    if slice.starts_with(b"XAXiX Model Stub") || slice.starts_with(b"@echo off") {
        return (
            None,
            Some(format!(
                "Файл визуального проектора mmproj является заглушкой: {}. ИИ-агент запущен в текстовом режиме — докачайте компонент «mmproj» в разделе «Настройки».",
                path.display()
            )),
        );
    }
    if slice.len() < 4 || &slice[..4] != b"GGUF" {
        return (
            None,
            Some(format!(
                "Файл визуального проектора mmproj не является корректным GGUF (повреждённая загрузка или HTML-ответ): {}. ИИ-агент запущен в текстовом режиме — переустановите компонент «mmproj» в разделе «Настройки».",
                path.display()
            )),
        );
    }

    if meta.len() < MIN_MMPROJ_BYTES {
        let size_mb = meta.len() / (1024 * 1024);
        return (
            None,
            Some(format!(
                "Файл визуального проектора mmproj скачан не полностью ({size_mb} МБ из >= 500 МБ): {}. ИИ-агент запущен в текстовом режиме — докачайте компонент «mmproj» в разделе «Настройки».",
                path.display()
            )),
        );
    }

    (Some(path), None)
}

/// Builds `llama-server` CLI arguments with `-fit on`, VRAM-tier-aware GPU layer offloading,
/// and optional `--mmproj <path>` for multimodal VLM support (`llama.cpp b12675`).
pub fn build_llama_server_args(
    port: u16,
    model_path: &Path,
    mmproj_path: Option<&Path>,
    gpu: &crate::hardware::GpuInfo,
) -> Vec<String> {
    build_llama_server_args_with_options(port, model_path, mmproj_path, gpu, false)
}

pub fn build_llama_server_args_with_options(
    port: u16,
    model_path: &Path,
    mmproj_path: Option<&Path>,
    gpu: &crate::hardware::GpuInfo,
    force_no_mmproj_offload: bool,
) -> Vec<String> {
    let ctx_size = if gpu.vram_gb >= 12.0 { "12288" } else { "8192" };
    let mut args = vec![
        "--host".to_string(),
        "127.0.0.1".to_string(),
        "--port".to_string(),
        port.to_string(),
        "--model".to_string(),
        model_path.to_string_lossy().to_string(),
        "--ctx-size".to_string(),
        ctx_size.to_string(),
        "--parallel".to_string(),
        "1".to_string(),
        "--threads".to_string(),
        "6".to_string(),
        "--flash-attn".to_string(),
        "off".to_string(),
        "--reasoning".to_string(),
        "off".to_string(),
        "--reasoning-budget".to_string(),
        "0".to_string(),
        "-fit".to_string(),
        "on".to_string(),
    ];

    let model_name_lower = model_path
        .file_name()
        .and_then(|n| n.to_str())
        .unwrap_or("")
        .to_lowercase();
    let is_large_moe = model_name_lower.contains("35b") || model_name_lower.contains("a3b");

    let has_gpu = (gpu.is_nvidia || gpu.is_amd) && gpu.vram_gb >= 1.0;
    if !has_gpu {
        args.push("--n-gpu-layers".to_string());
        args.push("0".to_string());
    } else if gpu.vram_gb < 7.5 {
        args.push("--n-gpu-layers".to_string());
        args.push("auto".to_string());
        if mmproj_path.is_some() {
            args.push("--no-mmproj-offload".to_string());
        }
    } else if gpu.vram_gb < 15.0 {
        args.push("--n-gpu-layers".to_string());
        args.push("auto".to_string());
        if mmproj_path.is_some() {
            args.push("--fit-target".to_string());
            args.push("1536".to_string());
        }
    } else if is_large_moe && gpu.vram_gb < 22.0 {
        // Large MoE (e.g. Qwen3.5-35B-A3B IQ4_XS ~17.4 GB) on 16 GB VRAM:
        // leave ngl on `auto` so `-fit on` keeps attention/DeltaNet + most MoE experts in VRAM
        // and spills only the overflow experts cleanly into system RAM without OOM.
        args.push("--n-gpu-layers".to_string());
        args.push("auto".to_string());
        args.push("--fit-target".to_string());
        args.push("1024".to_string());
    } else {
        args.push("--n-gpu-layers".to_string());
        args.push("99".to_string());
    }

    if let Some(mm) = mmproj_path {
        if force_no_mmproj_offload && !args.iter().any(|a| a == "--no-mmproj-offload") {
            args.push("--no-mmproj-offload".to_string());
        }
        args.push("--mmproj".to_string());
        args.push(mm.to_string_lossy().to_string());
    }

    args
}

/// Translates raw `llama-server` stderr output and exit status into clear,
/// actionable Russian diagnostics for the UI banner and logs.
pub fn explain_failure(stderr_lines: &[String], exit_code: Option<i32>, port: u16) -> String {
    let joined = stderr_lines.join("\n").to_lowercase();

    // 1. VRAM Out-Of-Memory
    let oom_markers = [
        "out of memory",
        "cuda error: out of memory",
        "hipmalloc",
        "failed to allocate",
        "cudamalloc",
        "vk_error_out_of_device_memory",
        "ggml_backend_cuda_buffer_type_alloc_buffer",
        "not enough vram",
    ];
    if oom_markers.iter().any(|m| joined.contains(m)) {
        return "Недостаточно видеопамяти (VRAM) для запуска ИИ-агента llama.cpp. Нажмите «Очистить память» в шапке или остановите генерацию в ComfyUI и повторите попытку.".to_string();
    }

    // 2. Unsupported model architecture / tokenizer / tensor type
    let arch_markers = [
        "unknown model architecture",
        "unsupported",
        "unknown architecture",
        "unsupported tensor type",
        "unknown pre-tokenizer",
    ];
    if arch_markers.iter().any(|m| joined.contains(m)) {
        return "Текущая версия llama.cpp не поддерживает архитектуру этой модели GGUF. Обновите бинарники «llama.cpp» в разделе «Настройки».".to_string();
    }

    // 3. Missing CUDA Runtime DLLs (Windows STATUS_DLL_NOT_FOUND = 0xC0000135 / -1073741515)
    let dll_markers = [
        "cudart64",
        "cublas",
        "0xc0000135",
        "specified module could not be found",
    ];
    if exit_code == Some(-1073741515) || dll_markers.iter().any(|m| joined.contains(m)) {
        return "Отсутствуют системные библиотеки CUDA Runtime для llama.cpp (cudart64/cublas). Доустановите «llama.cpp CUDA Runtime» в разделе «Настройки».".to_string();
    }

    // 4. Port conflict
    let port_markers = [
        "address already in use",
        "failed to bind",
        "couldn't bind",
        "only one usage of each socket address",
    ];
    if port_markers.iter().any(|m| joined.contains(m)) {
        return format!(
            "Порт 127.0.0.1:{port} уже занят другим процессом. Закройте конфликтующее приложение или перезапустите студию."
        );
    }

    // 4b. Visual projector (mmproj / mtmd) failure
    let mmproj_markers = [
        "mmproj",
        "mtmd",
        "clip_model_load",
        "failed to load projector",
    ];
    if mmproj_markers.iter().any(|m| joined.contains(m)) {
        return "Не удалось загрузить визуальный проектор mmproj. Проверьте или переустановите компонент «mmproj» в разделе «Настройки».".to_string();
    }

    // 5. Missing model/file reported by llama-server itself
    let file_markers = [
        "no such file",
        "cannot open",
        "failed to open",
        "file not found",
    ];
    if file_markers.iter().any(|m| joined.contains(m)) {
        return "Не удалось открыть файл языковой модели в папке models/llm/. Проверьте наличие GGUF-файла или скачайте его заново в «Настройках».".to_string();
    }

    // 6. Corrupt or invalid GGUF file
    let corrupt_markers = [
        "invalid magic",
        "gguf_init_from_file",
        "not a gguf file",
        "bad magic",
        "unexpected eof",
        "truncated",
        "corrupt",
    ];
    if corrupt_markers.iter().any(|m| joined.contains(m)) {
        return "Файл языковой модели GGUF повреждён или неполный. Переустановите модель в разделе «Настройки» или через Мастер настройки.".to_string();
    }

    // 7. Generic model load failure fallback (after all specific causes above)
    if joined.contains("failed to load model") {
        return "Не удалось загрузить файл языковой модели GGUF. Проверьте целостность и совместимость модели в разделе «Настройки» или переустановите её через Мастер настройки.".to_string();
    }

    // 8. Fallback with last non-empty stderr line and exit code
    let last_line = stderr_lines
        .iter()
        .rev()
        .map(|s| s.trim())
        .find(|s| !s.is_empty())
        .map(|s| {
            let truncated: String = s.chars().take(240).collect();
            truncated
        });

    match (last_line, exit_code) {
        (Some(line), Some(code)) => format!(
            "Сервер llama-server завершился с ошибкой (код {code}): {line}"
        ),
        (Some(line), None) => format!(
            "Сервер llama-server завершился аварийно: {line}"
        ),
        (None, Some(code)) => format!(
            "Процесс llama-server завершился аварийно во время инициализации (код выхода: {code}). Подробности в консоли логов."
        ),
        (None, None) => {
            "Процесс llama-server завершился аварийно во время инициализации. Проверьте консоль логов для деталей.".to_string()
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_explain_failure_vram_oom() {
        let lines = vec![
            "llama_model_load: loading model".to_string(),
            "ggml_backend_cuda_buffer_type_alloc_buffer: allocating 4096.00 MiB failed".to_string(),
            "CUDA error: out of memory".to_string(),
        ];
        let msg = explain_failure(&lines, Some(1), 8189);
        assert!(msg.contains("VRAM"), "Expected VRAM mention, got: {msg}");
        assert!(msg.contains("Очистить память"), "Expected UI hint, got: {msg}");
    }

    #[test]
    fn test_explain_failure_corrupt_gguf() {
        let lines = vec![
            "gguf_init_from_file: invalid magic characters".to_string(),
            "llama_model_load: failed to load model from file".to_string(),
        ];
        let msg = explain_failure(&lines, Some(1), 8189);
        assert!(msg.contains("GGUF"), "Expected GGUF mention, got: {msg}");
        assert!(msg.contains("повреждён"), "Expected corrupt mention, got: {msg}");
    }

    #[test]
    fn test_explain_failure_unsupported_arch() {
        let lines = vec![
            "llama_model_load_from_file: error loading model: unknown model architecture: 'gemma4_future'".to_string(),
        ];
        let msg = explain_failure(&lines, Some(1), 8189);
        assert!(msg.contains("не поддерживает архитектуру"), "Expected arch mention, got: {msg}");
        assert!(msg.contains("Обновите"), "Expected update hint, got: {msg}");
    }

    #[test]
    fn test_explain_failure_port_conflict_and_missing_cudart() {
        let port_lines = vec!["srv_bind: failed to bind HTTP server: address already in use".to_string()];
        let port_msg = explain_failure(&port_lines, Some(1), 8189);
        assert!(port_msg.contains("8189"), "Expected port in message: {port_msg}");
        assert!(port_msg.contains("занят"), "Expected busy port message: {port_msg}");

        let dll_lines = vec!["error while loading shared libraries: cudart64_12.dll".to_string()];
        let dll_msg = explain_failure(&dll_lines, Some(-1073741515), 8189);
        assert!(dll_msg.contains("CUDA Runtime"), "Expected CUDA Runtime hint: {dll_msg}");

        // Pure exit code -1073741515 without stderr should also diagnose missing DLL
        let code_only_msg = explain_failure(&[], Some(-1073741515), 8189);
        assert!(code_only_msg.contains("CUDA Runtime"));
    }

    #[test]
    fn test_explain_failure_fallback() {
        let lines = vec![
            "some detail".to_string(),
            "unexpected internal assertion failed".to_string(),
            "   ".to_string(),
        ];
        let msg = explain_failure(&lines, Some(42), 8189);
        assert!(msg.contains("42"));
        assert!(msg.contains("unexpected internal assertion failed"));

        let empty_msg = explain_failure(&[], None, 8189);
        assert!(empty_msg.contains("аварийно"));
    }

    #[test]
    fn test_explain_failure_specific_causes_precede_generic_failed_to_load_model() {
        let arch_with_load_err = vec![
            "llama_model_load_from_file: failed to load model: unknown model architecture: 'gemma4'".to_string(),
        ];
        let arch_msg = explain_failure(&arch_with_load_err, Some(1), 8189);
        assert!(
            arch_msg.contains("не поддерживает архитектуру"),
            "Expected unsupported architecture diagnosis, got: {arch_msg}"
        );

        let missing_with_load_err = vec![
            "llama_model_load: failed to load model: no such file or directory".to_string(),
        ];
        let missing_msg = explain_failure(&missing_with_load_err, Some(1), 8189);
        assert!(
            missing_msg.contains("Не удалось открыть файл языковой модели"),
            "Expected missing file diagnosis, got: {missing_msg}"
        );

        let gguf_missing = vec![
            "gguf_init_from_file: failed to open model.gguf: no such file or directory".to_string(),
        ];
        let gguf_missing_msg = explain_failure(&gguf_missing, Some(1), 8189);
        assert!(
            gguf_missing_msg.contains("Не удалось открыть файл языковой модели"),
            "Expected missing file diagnosis over gguf_init_from_file, got: {gguf_missing_msg}"
        );

        let generic_load_err = vec![
            "llama_model_load: failed to load model: unknown internal error".to_string(),
        ];
        let generic_msg = explain_failure(&generic_load_err, Some(1), 8189);
        assert!(
            generic_msg.contains("Не удалось загрузить файл языковой модели GGUF"),
            "Expected generic GGUF load error fallback, got: {generic_msg}"
        );
    }

    #[test]
    fn test_explain_failure_mmproj_diagnostics() {
        for sample in [
            "mtmd_init_from_file: failed to load projector mmproj-model-bf16.gguf",
            "clip_model_load: invalid magic in mmproj",
            "failed to load projector model",
        ] {
            let msg = explain_failure(&[sample.to_string()], Some(1), 8189);
            assert!(
                msg.contains("mmproj"),
                "Expected mmproj diagnostic for '{sample}', got: {msg}"
            );
        }
    }

    #[test]
    fn test_resolve_mmproj_path_handles_missing_zero_stub_and_valid() {
        use std::io::Write;

        let temp_dir = std::env::temp_dir().join(format!("xaxix_mmproj_res_{}", fastrand_u32()));
        let llm_dir = temp_dir.join("models").join("llm");
        std::fs::create_dir_all(&llm_dir).unwrap();

        // 1. Missing
        let (p1, w1) = resolve_mmproj_path(&temp_dir);
        assert!(p1.is_none());
        assert!(w1.unwrap().contains("mmproj"));

        // 2. 0-byte preferred file
        let pref = llm_dir.join("mmproj-model-bf16.gguf");
        std::fs::write(&pref, b"").unwrap();
        let (p2, w2) = resolve_mmproj_path(&temp_dir);
        assert!(p2.is_none());
        assert!(w2.unwrap().contains("0 байт"));

        // 3. Stub file
        std::fs::write(&pref, b"XAXiX Model Stub data").unwrap();
        let (p3, w3) = resolve_mmproj_path(&temp_dir);
        assert!(p3.is_none());
        assert!(w3.unwrap().contains("заглушк"));

        // 3b. HTML 404 stub (non-GGUF magic header)
        std::fs::write(&pref, b"<html><body>404 Not Found</body></html>").unwrap();
        let (p_html, w_html) = resolve_mmproj_path(&temp_dir);
        assert!(p_html.is_none());
        assert!(w_html.unwrap().contains("GGUF"));

        // 3c. Truncated < 500 MiB GGUF file
        {
            let mut f = std::fs::File::create(&pref).unwrap();
            f.write_all(b"GGUF\x03\x00\x00\x00truncated").unwrap();
            f.set_len(1024 * 1024).unwrap();
        }
        let (p_trunc, w_trunc) = resolve_mmproj_path(&temp_dir);
        assert!(p_trunc.is_none());
        assert!(w_trunc.unwrap().contains("500 МБ"));

        // 4. Valid preferred file (GGUF magic + >= 500 MiB)
        {
            let mut f = std::fs::File::create(&pref).unwrap();
            f.write_all(b"GGUF\x03\x00\x00\x00valid_projector_bytes").unwrap();
            f.set_len(MIN_MMPROJ_BYTES).unwrap();
        }
        let (p4, w4) = resolve_mmproj_path(&temp_dir);
        assert_eq!(p4.as_deref(), Some(pref.as_path()));
        assert!(w4.is_none());

        // 5. Fallback *mmproj*.gguf when preferred name absent
        std::fs::remove_file(&pref).unwrap();
        let alt = llm_dir.join("custom-gemma4-mmproj-f16.gguf");
        {
            let mut f = std::fs::File::create(&alt).unwrap();
            f.write_all(b"GGUF\x03\x00\x00\x00alt_projector").unwrap();
            f.set_len(MIN_MMPROJ_BYTES).unwrap();
        }
        let (p5, w5) = resolve_mmproj_path(&temp_dir);
        assert_eq!(p5.as_deref(), Some(alt.as_path()));
        assert!(w5.is_none());

        let _ = std::fs::remove_dir_all(&temp_dir);
    }

    #[test]
    fn test_build_llama_server_args_vram_tiers_and_mmproj() {
        let model = Path::new("models/llm/model.gguf");
        let mm = Path::new("models/llm/mmproj-model-bf16.gguf");
        let mk_gpu = |is_nvidia: bool, vram_gb: f64| crate::hardware::GpuInfo {
            name: "Test GPU".to_string(),
            vram_gb,
            is_nvidia,
            is_amd: false,
            is_rtx_20_plus: is_nvidia,
            supports_nvfp4: false,
            supports_sage_attention: is_nvidia,
            vendor_id: 0,
            device_id: 0,
        };

        // CPU-only -> ngl 0, -fit on, no --mmproj when None
        let cpu_args = build_llama_server_args(8189, model, None, &mk_gpu(false, 0.0));
        assert!(cpu_args.windows(2).any(|w| w == ["-fit", "on"]));
        assert!(cpu_args.windows(2).any(|w| w == ["--n-gpu-layers", "0"]));
        assert!(!cpu_args.contains(&"--mmproj".to_string()));

        // < 7.5 GB GPU with mmproj -> auto + --no-mmproj-offload + --mmproj
        let low_args = build_llama_server_args(8189, model, Some(mm), &mk_gpu(true, 6.0));
        assert!(low_args.windows(2).any(|w| w == ["--n-gpu-layers", "auto"]));
        assert!(low_args.contains(&"--no-mmproj-offload".to_string()));
        assert!(low_args.windows(2).any(|w| w[0] == "--mmproj" && w[1].contains("mmproj-model-bf16.gguf")));

        // 8-12 GB GPU with mmproj -> auto + --fit-target 1536
        let mid_args = build_llama_server_args(8189, model, Some(mm), &mk_gpu(true, 8.0));
        assert!(mid_args.windows(2).any(|w| w == ["--n-gpu-layers", "auto"]));
        assert!(mid_args.windows(2).any(|w| w == ["--fit-target", "1536"]));

        // >= 15 GB GPU with standard dense model + mmproj -> 99 + --mmproj + --parallel 1
        let high_args = build_llama_server_args(8189, model, Some(mm), &mk_gpu(true, 16.0));
        assert!(high_args.windows(2).any(|w| w == ["--n-gpu-layers", "99"]));
        assert!(high_args.windows(2).any(|w| w[0] == "--mmproj"));
        assert!(high_args.windows(2).any(|w| w == ["--parallel", "1"]));

        // 16 GB GPU with Qwen3.5-35B-A3B MoE -> auto + --fit-target 1024 (no OOM)
        let moe_model = Path::new("models/llm/Qwen3.5-35B-A3B-Uncensored-HauhauCS-Aggressive-IQ4_XS.gguf");
        let moe_16_args = build_llama_server_args(8189, moe_model, Some(mm), &mk_gpu(true, 15.67));
        assert!(moe_16_args.windows(2).any(|w| w == ["--n-gpu-layers", "auto"]));
        assert!(moe_16_args.windows(2).any(|w| w == ["--fit-target", "1024"]));

        // 24 GB GPU with Qwen3.5-35B-A3B MoE -> 99 (full GPU offload)
        let moe_24_args = build_llama_server_args(8189, moe_model, Some(mm), &mk_gpu(true, 24.0));
        assert!(moe_24_args.windows(2).any(|w| w == ["--n-gpu-layers", "99"]));
    }

    #[test]
    fn test_parse_sse_line_content_reasoning_and_done() {
        let c = parse_sse_line(
            r#"data: {"choices":[{"delta":{"content":"Hello ","reasoning_content":"think"}}],"usage":{"completion_tokens":42}}"#,
        )
        .unwrap();
        assert_eq!(c.content, "Hello ");
        assert_eq!(c.reasoning, "think");
        assert!(!c.done);
        assert_eq!(c.usage_tokens, Some(42));

        let done = parse_sse_line("data: [DONE]").unwrap();
        assert!(done.done);
        assert!(done.content.is_empty());
    }

    #[test]
    fn test_parse_sse_line_ignores_comments_and_invalid_json() {
        assert!(parse_sse_line("").is_none());
        assert!(parse_sse_line("   ").is_none());
        assert!(parse_sse_line(": keep-alive").is_none());
        assert!(parse_sse_line("event: message").is_none());
        assert!(parse_sse_line("data: {not valid json").is_none());
        assert!(parse_sse_line(r#"data: {"choices":[{"delta":{}}]}"#).is_none());
    }

    #[test]
    fn test_should_log_llama_unload_only_when_active() {
        assert!(!should_log_llama_unload(false, false, false));
        assert!(should_log_llama_unload(true, false, false));
        assert!(should_log_llama_unload(false, true, false));
        assert!(should_log_llama_unload(false, false, true));
    }

    #[test]
    fn test_llm_profile_9b_and_35b_resolves_model_and_mmproj() {
        let dir = std::env::temp_dir().join(format!("xaxix_llm_prof_{}", fastrand_u32()));
        let llm_dir = dir.join("models").join("llm");
        std::fs::create_dir_all(&llm_dir).unwrap();
        let default_35b = crate::hardware::LLM_QWEN35_35B_IQ4_MODEL;

        let (missing_p, missing_mm) =
            resolve_llm_model_and_mmproj(&llm_dir, Some("light_9b"), default_35b);
        assert_eq!(missing_p, llm_dir.join(default_35b));
        assert_eq!(missing_mm, crate::hardware::LLM_QWEN35_35B_MMPROJ);

        let f9 = crate::hardware::LLM_QWEN35_9B_Q4_MODEL;
        let f35 = crate::hardware::LLM_QWEN35_35B_Q4_MODEL;
        std::fs::write(llm_dir.join(f9), b"stub9").unwrap();
        std::fs::write(llm_dir.join(f35), b"stub35").unwrap();

        let (p9, mm9) = resolve_llm_model_and_mmproj(&llm_dir, Some("light_9b"), f35);
        assert_eq!(p9, llm_dir.join(f9));
        assert_eq!(mm9, crate::hardware::LLM_QWEN35_9B_MMPROJ);

        let (p35, mm35) = resolve_llm_model_and_mmproj(&llm_dir, Some("max_35b"), f9);
        assert_eq!(p35, llm_dir.join(f35));
        assert_eq!(mm35, crate::hardware::LLM_QWEN35_35B_MMPROJ);

        let _ = std::fs::remove_dir_all(&dir);
    }
}
