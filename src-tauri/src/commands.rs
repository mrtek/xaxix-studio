use serde::{Deserialize, Serialize};
use tauri::Emitter;
use tauri::{AppHandle, State};

use crate::character_sheet::{CharacterSheetParams, CharacterSheetSpec};
use crate::comfy_client::ComfyClient;
use crate::director::{DirectorProject, DirectorTake};
use crate::downloader::{ComponentStatusItem, DirectorModuleStatus, WorkspaceConfig};
use crate::gallery::{AssetFilter, AssetRecord};
use crate::hardware::{self, SystemSpecs};
use crate::loras::{LoraRegistryItem, LoraRegistryResponse};
use crate::prompt_agent::{EnhancePromptRequest, EnhancePromptResult, SelectedLora, SplitSceneSpec};
use crate::workflows_image::{
    build_inpaint_workflow_with_models, build_moss_ref2img_workflow_with_bg,
    build_ref2img_workflow_with_models, build_txt2img_workflow_with_models, is_klein9b_excluded_lora,
    is_moss_excluded_lora, is_moss_image_engine, is_qwen21_excluded_lora, is_qwen21_image_engine,
    CommonGenParams, InpaintParams, LoraSlot, Ref2ImgParams, Txt2ImgParams, FLUX2_KLEIN_CLIP,
    FLUX2_KLEIN_UNET, FLUX2_KLEIN_VAE, MOSS_CLIP_UNCENSORED, MOSS_FACE_DETECTOR_ONNX,
    MOSS_ISNETIS_MODEL, MOSS_PORNMASTER_UNET, QWEN21_CLIP_INT8, QWEN21_CLIP_W4A8, QWEN21_UNET,
    QWEN21_VAE,
};
use crate::workflows_video::{
    align_minimax_dim, build_fl2va_workflow, build_i2v_workflow, build_ref2va_workflow,
    build_t2v_workflow, exact_minimax_duration_sec, filter_video_loras,
    resolve_video_hardware_config, CommonVideoParams, VideoGenerationMode,
};
use crate::AppState;

#[tauri::command]
pub fn get_system_specs() -> SystemSpecs {
    hardware::detect_hardware()
}

#[tauri::command]
pub fn get_workspace_config(workspace_path: String) -> Result<WorkspaceConfig, String> {
    let cfg = crate::downloader::load_workspace_config(&workspace_path)?;
    crate::i18n::set_current_ui_language(cfg.ui_language.as_deref());
    Ok(cfg)
}

/// Legacy migration fallback: maps removed `PornMaster_Flux2Klein` / `pornmaster_v4`
/// identifiers to base `flux2_klein_9b` while leaving `moss_mix` / `PornMaster_Moss` untouched.
pub fn normalize_legacy_image_engine(engine: &str) -> String {
    let low = engine.trim().to_ascii_lowercase();
    if !low.contains("moss")
        && (low.contains("pornmaster")
            || low.contains("flux2klein")
            || low == "flux_pm"
            || low == "klein_pm")
    {
        return "flux2_klein_9b".to_string(); // legacy fallback
    }
    engine.trim().to_string()
}

#[tauri::command]
pub async fn start_installation(
    workspace_path: String,
    install_photo: bool,
    install_video: bool,
    install_pornmaster: Option<bool>,
    install_moss: Option<bool>,
    install_qwen21: Option<bool>,
    install_seedvr2: Option<bool>,
    install_rtx_vsr: Option<bool>,
    install_sage_attention: Option<bool>,
    install_codec_opsd: Option<bool>,
    install_video_10eros: Option<bool>,
    install_regenerate_2k: Option<bool>,
    install_video_vae_int8: Option<bool>,
    install_character_swap: Option<bool>,
    install_whisper_speech: Option<bool>,
    install_human_parser: Option<bool>,
    install_pih3_turbo: Option<bool>,
    install_ideogram46: Option<bool>,
    install_sam3_onnx: Option<bool>,
    install_migan_onnx: Option<bool>,
    state: State<'_, AppState>,
    app: AppHandle,
) -> Result<(), String> {
    let downloader = state.downloader.clone();
    crate::downloader::run_installation_workflow(
        app,
        downloader,
        workspace_path,
        install_photo,
        install_video,
        install_pornmaster.unwrap_or(false),
        install_moss.unwrap_or(false),
        install_qwen21.unwrap_or(false),
        install_seedvr2.unwrap_or(false),
        install_rtx_vsr.unwrap_or(false),
        install_sage_attention.unwrap_or(true),
        install_codec_opsd.unwrap_or(false),
        install_video_10eros.unwrap_or(false),
        install_regenerate_2k.unwrap_or(false),
        install_video_vae_int8.unwrap_or(false),
        install_character_swap.unwrap_or(false),
        install_whisper_speech.unwrap_or(false),
        install_human_parser.unwrap_or(false),
        install_pih3_turbo.unwrap_or(false),
        install_ideogram46.unwrap_or(false),
        install_sam3_onnx.unwrap_or(false),
        install_migan_onnx.unwrap_or(false),
    )
    .await
}

#[tauri::command]
pub async fn download_single_component(
    workspace_path: String,
    component_id: String,
    state: State<'_, AppState>,
    app: AppHandle,
) -> Result<(), String> {
    let downloader = state.downloader.clone();
    crate::downloader::run_single_component_download(app, downloader, workspace_path, component_id)
        .await
}

#[tauri::command]
pub fn cancel_installation(state: State<'_, AppState>) -> Result<(), String> {
    state.downloader.cancel();
    Ok(())
}

#[tauri::command]
pub fn get_components_status(workspace_path: String) -> Result<Vec<ComponentStatusItem>, String> {
    let specs = hardware::detect_hardware();
    Ok(crate::downloader::check_components_status(&workspace_path, &specs.preset))
}

#[tauri::command]
pub async fn start_comfyui(
    workspace_path: String,
    state: State<'_, AppState>,
    app: AppHandle,
) -> Result<u32, String> {
    state.comfy.start_async(&workspace_path, &state.processes, app).await
}

#[tauri::command]
pub async fn restart_comfyui(
    workspace_path: String,
    state: State<'_, AppState>,
    app: AppHandle,
) -> Result<u32, String> {
    state.comfy.restart_async(&workspace_path, &state.processes, app).await
}

#[tauri::command]
pub async fn ensure_llm_ready(
    workspace_path: String,
    state: State<'_, AppState>,
    app: AppHandle,
) -> Result<u32, String> {
    // Если llama-server ещё не запущен, предварительно освобождаем VRAM в ComfyUI,
    // чтобы Gemma-4 и mmproj полностью поместились на GPU, а не выгружались на CPU.
    if !state.llama.is_running.load(std::sync::atomic::Ordering::SeqCst) {
        let comfy_port = crate::downloader::load_workspace_config(&workspace_path)
            .map(|c| c.comfy_port)
            .unwrap_or(8188);
        let client = reqwest::Client::builder()
            .timeout(std::time::Duration::from_millis(1500))
            .build();
        if let Ok(c) = client {
            let _ = c
                .post(format!("http://127.0.0.1:{comfy_port}/free"))
                .json(&serde_json::json!({
                    "unload_models": true,
                    "free_memory": true
                }))
                .send()
                .await;
        }
    }
    state.llama.ensure_started(&workspace_path, &state.processes, app).await
}

#[tauri::command]
pub fn stop_llm(state: State<'_, AppState>, app: AppHandle) -> Result<bool, String> {
    state.llama.stop(&state.processes, app)
}

#[tauri::command]
pub fn open_in_explorer(path: String) -> Result<(), String> {
    #[cfg(target_os = "windows")]
    {
        use std::os::windows::process::CommandExt;
        const CREATE_NO_WINDOW: u32 = 0x08000000;

        let target_path = std::path::Path::new(&path);
        if !target_path.exists() {
            let _ = std::fs::create_dir_all(target_path);
        }

        std::process::Command::new("explorer")
            .arg(&path)
            .creation_flags(CREATE_NO_WINDOW)
            .spawn()
            .map_err(|e| format!("Failed to open explorer for '{path}': {e}"))?;
        Ok(())
    }
    #[cfg(not(target_os = "windows"))]
    {
        let cmd = if cfg!(target_os = "macos") { "open" } else { "xdg-open" };
        std::process::Command::new(cmd)
            .arg(&path)
            .spawn()
            .map_err(|e| format!("Failed to open file manager: {e}"))?;
        Ok(())
    }
}

#[tauri::command]
pub async fn enhance_prompt(
    request: Option<EnhancePromptRequest>,
    prompt: Option<String>,
    category: Option<String>,
    tab: Option<String>,
    skill_id: Option<String>,
    lora_mode: Option<String>,
    manual_loras: Option<Vec<SelectedLora>>,
    workspace_path: Option<String>,
    images: Option<Vec<String>>,
    state: State<'_, AppState>,
    app: AppHandle,
) -> Result<EnhancePromptResult, String> {
    let req = request.unwrap_or_else(|| {
        serde_json::from_value(serde_json::json!({
            "prompt": prompt.unwrap_or_default(),
            "category": category,
            "tab": tab,
            "skill_id": skill_id,
            "lora_mode": lora_mode,
            "manual_loras": manual_loras,
            "workspace_path": workspace_path,
            "images": images,
        }))
        .expect("legacy EnhancePromptRequest fallback must deserialize")
    });

    // Ensure llama-server is started on-demand before executing prompt enhancement
    let workspace = req.workspace_path.clone().unwrap_or_default();
    if !workspace.is_empty() {
        if !state.llama.is_running.load(std::sync::atomic::Ordering::SeqCst) {
            let comfy_port = crate::downloader::load_workspace_config(&workspace)
                .map(|c| c.comfy_port)
                .unwrap_or(8188);
            if let Ok(c) = reqwest::Client::builder()
                .timeout(std::time::Duration::from_millis(1500))
                .build()
            {
                let _ = c
                    .post(format!("http://127.0.0.1:{comfy_port}/free"))
                    .json(&serde_json::json!({
                        "unload_models": true,
                        "free_memory": true
                    }))
                    .send()
                    .await;
                tokio::time::sleep(std::time::Duration::from_millis(200)).await;
            }
        }
        if let Err(e) = state.llama.ensure_started(&workspace, &state.processes, app.clone()).await {
            crate::llama::emit_llama_log(
                &app,
                "warn",
                &format!("Не удалось запустить llama-server по требованию: {e}. Переход на офлайн-режим."),
            );
        }
    }

    state.llama.set_busy(true, &app);
    let res = crate::prompt_agent::execute_enhance_prompt(req).await;
    state.llama.set_busy(false, &app);

    // On systems with <= 36 GB total RAM or < 8 GB free RAM, unload llama-server
    // immediately after single-shot prompt enhancement so a 20 GB LLM never starves ComfyUI.
    if state.llama.is_running.load(std::sync::atomic::Ordering::SeqCst) {
        let mut sys = sysinfo::System::new();
        sys.refresh_memory();
        let total_gb = sys.total_memory() as f64 / (1024.0 * 1024.0 * 1024.0);
        let avail_gb = sys.available_memory() as f64 / (1024.0 * 1024.0 * 1024.0);
        if total_gb <= 36.5 || avail_gb < 8.0 {
            let _ = state.llama.stop(&state.processes, app.clone());
            crate::logger::AppLogger::info(
                "llama",
                &format!(
                    "Авто-выгрузка llama.cpp после улучшения промпта (RAM: {avail_gb:.1}/{total_gb:.1} ГБ)"
                ),
            );
        }
    }

    res
}

#[tauri::command]
pub async fn extract_prompt_from_image(
    image_path: String,
    workspace_path: String,
    character_only: Option<bool>,
    ui_language: Option<String>,
    state: State<'_, AppState>,
    app: AppHandle,
) -> Result<String, String> {
    let lang = crate::i18n::resolve_ui_language(
        ui_language.as_deref(),
        if workspace_path.trim().is_empty() {
            None
        } else {
            Some(workspace_path.as_str())
        },
    );
    // Free ComfyUI VRAM before starting llama-server if it is currently idle/stopped
    if !workspace_path.trim().is_empty()
        && !state.llama.is_running.load(std::sync::atomic::Ordering::SeqCst)
    {
        let comfy_port = crate::downloader::load_workspace_config(&workspace_path)
            .map(|c| c.comfy_port)
            .unwrap_or(8188);
        if let Ok(c) = reqwest::Client::builder()
            .timeout(std::time::Duration::from_millis(1500))
            .build()
        {
            let _ = c
                .post(format!("http://127.0.0.1:{comfy_port}/free"))
                .json(&serde_json::json!({
                    "unload_models": true,
                    "free_memory": true
                }))
                .send()
                .await;
        }
    }

    if !workspace_path.trim().is_empty() {
        state
            .llama
            .ensure_started(&workspace_path, &state.processes, app.clone())
            .await
            .map_err(|e| format!("{}: {e}", crate::i18n::tr(lang, "Не удалось запустить локального ИИ-агента (llama.cpp)", "Failed to start local AI agent (llama.cpp)")))?;
    }

    state.llama.set_busy(true, &app);
    let res = crate::prompt_agent::execute_extract_prompt_from_image_with_lang(
        &image_path,
        &workspace_path,
        character_only.unwrap_or(false),
        Some(lang),
    )
    .await;
    state.llama.set_busy(false, &app);
    res
}

#[tauri::command]
pub async fn extract_prompt_from_video(
    request: crate::prompt_agent::VideoToPromptRequest,
    state: State<'_, AppState>,
    app: AppHandle,
) -> Result<crate::prompt_agent::VideoToPromptResult, String> {
    let workspace_path = request.workspace_path.clone();
    // Free ComfyUI VRAM before starting llama-server if it is currently idle/stopped
    if !workspace_path.trim().is_empty()
        && !state.llama.is_running.load(std::sync::atomic::Ordering::SeqCst)
    {
        let comfy_port = crate::downloader::load_workspace_config(&workspace_path)
            .map(|c| c.comfy_port)
            .unwrap_or(8188);
        if let Ok(c) = reqwest::Client::builder()
            .timeout(std::time::Duration::from_millis(1500))
            .build()
        {
            let _ = c
                .post(format!("http://127.0.0.1:{comfy_port}/free"))
                .json(&serde_json::json!({
                    "unload_models": true,
                    "free_memory": true
                }))
                .send()
                .await;
        }
    }

    if !workspace_path.trim().is_empty() {
        state
            .llama
            .ensure_started(&workspace_path, &state.processes, app.clone())
            .await
            .map_err(|e| format!("Не удалось запустить локального ИИ-агента (llama.cpp): {e}"))?;
    }

    state.llama.set_busy(true, &app);
    let res = crate::prompt_agent::execute_extract_prompt_from_video(request).await;
    state.llama.set_busy(false, &app);
    res
}

#[tauri::command]
pub fn get_edit_smart_presets() -> Vec<crate::edit_presets::EditSmartPresetSummary> {
    crate::edit_presets::list_edit_smart_preset_summaries()
}

#[tauri::command]
pub async fn apply_edit_smart_preset(
    mut request: crate::prompt_agent::ApplyEditSmartPresetRequest,
    state: State<'_, AppState>,
    app: AppHandle,
) -> Result<crate::edit_presets::ApplyEditSmartPresetResponse, String> {
    let workspace_path = request.workspace_path.clone();

    // Direct bypass for Ideogram 4.6 Restore 4MP: exact author prompt, no JSON/VLM rewrite, Snapback OFF.
    if request.preset_id.trim().eq_ignore_ascii_case("ideogram_restore_4mp") {
        let registry_items = crate::loras::get_loras_registry_with_status(&workspace_path)
            .map(|r| r.loras)
            .unwrap_or_default();
        let restore_item = registry_items.iter().find(|l| {
            l.id == "ideogram46_restore_4mp"
                || l.filename
                    .eq_ignore_ascii_case(crate::workflows_image::IDEOGRAM46_RESTORE_LORA)
        });
        let installed = restore_item.map(|l| l.is_installed).unwrap_or(false);
        let selected_loras = if installed {
            vec![crate::prompt_agent::SelectedLora {
                id: Some("ideogram46_restore_4mp".to_string()),
                filename: restore_item
                    .map(|l| l.filename.clone())
                    .unwrap_or_else(|| crate::workflows_image::IDEOGRAM46_RESTORE_LORA.to_string()),
                weight: 1.0,
                reason: Some("Реставрация и апскейл до 4 МП (Ideogram 4.6)".to_string()),
            }]
        } else {
            Vec::new()
        };
        return Ok(crate::edit_presets::ApplyEditSmartPresetResponse {
            applied_preset_id: "ideogram_restore_4mp".to_string(),
            engine: "ideogram46".to_string(),
            prompt_en: crate::workflows_image::IDEOGRAM46_RESTORE_PROMPT.to_string(),
            prompt_ru: "Восстановить чёткость, убрать размытие, шум и артефакты сжатия, вернуть естественные мелкие детали без изменения композиции и цветов.".to_string(),
            negative_prompt: String::new(),
            selected_loras,
            recommended_params: crate::edit_presets::EditSmartPresetRecommendedParams {
                steps: Some(12),
                cfg: Some(1.0),
                denoise: Some(1.0),
            },
            vlm_used: false,
            is_nsfw_explicit: false,
            warning_ru: if installed {
                None
            } else {
                Some("Для реставрации 4 МП скачайте LoRA ID4.6_Up_lora.safetensors (~95 МБ) кнопкой ниже.".to_string())
            },
            suggested_download_lora_id: if installed {
                None
            } else {
                Some("ideogram46_restore_4mp".to_string())
            },
            suggested_download_lora_name: if installed {
                None
            } else {
                Some("Ideogram 4.6 Restore 4MP (Реставрация и апскейл)".to_string())
            },
            auto_mask_data_url: None,
            auto_mask_status: Some("skipped".to_string()),
            human_parser_missing: false,
            effective_engine_hint: Some("ideogram46".to_string()),
            transparent_bg: false,
        });
    }

    // 1. Optional auto-mask generation BEFORE starting llama-server:
    //    - `decensor`: ONNX YOLO11-seg (or instant CV mosaic-grid fallback, 0 MB VRAM)
    //    - `outfit_change` / `muscle_body`: FASHN Human Parser
    let mut auto_mask_data_url: Option<String> = None;
    let mut auto_mask_status: Option<String> = None;
    let mut human_parser_missing = false;

    if request.preset_id.trim() == "decensor" && !workspace_path.trim().is_empty() {
        let mgr = std::sync::Arc::clone(&state.onnx_vision);
        let procs = std::sync::Arc::clone(&state.processes);
        let ws_c = workspace_path.clone();
        let img_c = request.image_path.clone();
        let censor_type = request
            .preset_options
            .as_ref()
            .and_then(|o| o.censor_type.clone());
        let det_res = tokio::task::spawn_blocking(move || {
            mgr.detect_censor(
                &crate::onnx_vision::DetectCensorRequest {
                    workspace_path: ws_c,
                    image_source: img_c,
                    censor_type,
                    conf_threshold: Some(0.25),
                    ui_language: None,
                },
                &procs,
            )
        })
        .await;
        match det_res {
            Ok(Ok(res)) if !res.is_empty => {
                crate::logger::AppLogger::info(
                    "onnx_vision",
                    &format!(
                        "Авто-маска цензуры ({}): {:.2}% кадра за {} мс.",
                        res.detector_used, res.coverage_percent, res.elapsed_ms
                    ),
                );
                auto_mask_data_url = Some(res.mask_data_url);
                auto_mask_status = Some("applied".to_string());
                request.has_mask = Some(true);
            }
            Ok(Ok(_)) => {
                auto_mask_status = Some("no_target_detected".to_string());
            }
            Ok(Err(e)) => {
                crate::logger::AppLogger::warn(
                    "onnx_vision",
                    &format!("Авто-маска цензуры пропущена: {e}"),
                );
                auto_mask_status = Some("skipped".to_string());
            }
            Err(e) => {
                crate::logger::AppLogger::warn(
                    "onnx_vision",
                    &format!("Сбой задачи авто-маски цензуры: {e}"),
                );
                auto_mask_status = Some("skipped".to_string());
            }
        }
    }

    let want_auto_mask: Option<(&str, bool, u32, f32)> = match request.preset_id.trim() {
        "outfit_change" => {
            let use_mask = request
                .preset_options
                .as_ref()
                .and_then(|o| o.use_auto_mask)
                .unwrap_or(false);
            if use_mask {
                let zone = request
                    .preset_options
                    .as_ref()
                    .and_then(|o| o.outfit_zone.as_deref())
                    .unwrap_or("clothes");
                let zone_key = match zone {
                    "top" => "top",
                    "bottom" => "bottom",
                    _ => "clothes",
                };
                Some((zone_key, false, 20, 12.0))
            } else {
                auto_mask_status = Some("skipped".to_string());
                None
            }
        }
        "muscle_body" => {
            let protect = request
                .preset_options
                .as_ref()
                .and_then(|o| o.protect_face_hair)
                .unwrap_or(false);
            if protect {
                Some(("face_hair", true, 0, 10.0))
            } else {
                auto_mask_status = Some("skipped".to_string());
                None
            }
        }
        _ => None,
    };

    if let Some((mask_preset_key, invert_mask, grow_px, feather_px)) = want_auto_mask {
        if !workspace_path.trim().is_empty()
            && crate::downloader::is_human_parser_installed(&workspace_path)
        {
            let ws_c = workspace_path.clone();
            let img_c = request.image_path.clone();
            let parser = std::sync::Arc::clone(&state.human_parser);
            let procs = std::sync::Arc::clone(&state.processes);
            let preset_owned = mask_preset_key.to_string();
            let mask_res = tokio::task::spawn_blocking(move || -> Result<Option<String>, String> {
                let bytes = crate::human_parser::load_image_source_bytes(&img_c)?;
                let (map, _, _) = parser.parse_image_bytes(&ws_c, &bytes, &procs)?;
                let class_ids =
                    crate::human_parser::resolve_preset_class_ids(Some(&preset_owned), None);
                let exclude_after_dilate: &[u8] = if preset_owned == "clothes"
                    || preset_owned == "top"
                    || preset_owned == "bottom"
                {
                    &[
                        crate::human_parser::CLS_HAIR,
                        crate::human_parser::CLS_FACE,
                        crate::human_parser::CLS_HAT,
                        crate::human_parser::CLS_GLASSES,
                    ]
                } else {
                    &[]
                };
                let (data_url, _coverage, is_empty) =
                    crate::human_parser::build_mask_from_map_with_exclusions(
                        &map,
                        &class_ids,
                        exclude_after_dilate,
                        invert_mask,
                        grow_px,
                        feather_px,
                    )?;
                parser.release_vram(&procs, false);
                if !map.has_human || is_empty {
                    return Ok(None);
                }
                Ok(Some(data_url))
            })
            .await;

            match mask_res {
                Ok(Ok(Some(url))) => {
                    auto_mask_data_url = Some(url);
                    auto_mask_status = Some("applied".to_string());
                    request.has_mask = Some(true);
                }
                Ok(Ok(None)) => {
                    auto_mask_status = Some("no_target_detected".to_string());
                }
                Ok(Err(e)) => {
                    crate::logger::AppLogger::warn("human_parser", &format!("Авто-маска пресета пропущена: {e}"));
                    auto_mask_status = Some("skipped".to_string());
                }
                Err(e) => {
                    crate::logger::AppLogger::warn("human_parser", &format!("Сбой задачи авто-маски: {e}"));
                    auto_mask_status = Some("skipped".to_string());
                }
            }
        } else {
            human_parser_missing = true;
            auto_mask_status = Some("not_installed".to_string());
        }
    }

    // 2. Free ComfyUI VRAM before starting llama-server if it is currently idle/stopped
    if !workspace_path.trim().is_empty()
        && !state.llama.is_running.load(std::sync::atomic::Ordering::SeqCst)
    {
        let comfy_port = crate::downloader::load_workspace_config(&workspace_path)
            .map(|c| c.comfy_port)
            .unwrap_or(8188);
        if let Ok(c) = reqwest::Client::builder()
            .timeout(std::time::Duration::from_millis(1500))
            .build()
        {
            let _ = c
                .post(format!("http://127.0.0.1:{comfy_port}/free"))
                .json(&serde_json::json!({
                    "unload_models": true,
                    "free_memory": true
                }))
                .send()
                .await;
        }
    }

    if !workspace_path.trim().is_empty() {
        // Attempt to start llama-server; if it fails, execute_apply_edit_smart_preset gracefully falls back to template + LoRAs
        let _ = state
            .llama
            .ensure_started(&workspace_path, &state.processes, app.clone())
            .await;
    }

    state.llama.set_busy(true, &app);
    let mut res = crate::prompt_agent::execute_apply_edit_smart_preset(&request).await;
    state.llama.set_busy(false, &app);
    if let Ok(ref mut r) = res {
        r.auto_mask_data_url = auto_mask_data_url;
        r.auto_mask_status = auto_mask_status;
        r.human_parser_missing = human_parser_missing;
        r.transparent_bg = request.preset_id.trim().eq_ignore_ascii_case("remove_bg");
    }
    res
}

#[tauri::command]
pub fn get_loras_registry(app: tauri::AppHandle, workspace_path: String) -> Result<LoraRegistryResponse, String> {
    crate::loras::get_loras_registry_with_status_app(&workspace_path, Some(&app))
}

#[tauri::command]
pub fn scan_loras_folder(workspace_path: String) -> Result<Vec<String>, String> {
    crate::loras::scan_loras_folder(&workspace_path)
}

#[tauri::command]
pub fn save_lora_card(workspace_path: String, item: LoraRegistryItem) -> Result<(), String> {
    crate::loras::save_or_update_lora_card(&workspace_path, item)
}

#[tauri::command]
pub fn delete_lora_file(workspace_path: String, filename: String) -> Result<(), String> {
    crate::loras::delete_lora_file(&workspace_path, &filename)
}

#[tauri::command]
pub fn set_lora_preview(
    workspace_path: String,
    lora_filename: String,
    source_image_path: String,
) -> Result<String, String> {
    crate::loras::save_lora_preview_file(&workspace_path, &lora_filename, &source_image_path)
}

#[tauri::command]
pub async fn download_lora(
    workspace_path: String,
    lora_id: String,
    download_url: Option<String>,
    filename: Option<String>,
    estimated_mb: Option<f64>,
    app: AppHandle,
) -> Result<(), String> {
    let (url, file, mb) = if let (Some(u), Some(f), Some(m)) = (download_url, filename, estimated_mb) {
        (u, f, m)
    } else {
        let registry = crate::loras::load_or_seed_registry(&workspace_path)?;
        let item = registry
            .loras
            .into_iter()
            .find(|l| l.id == lora_id)
            .ok_or_else(|| format!("LoRA с ID '{lora_id}' не найдена в реестре"))?;
        (item.download_url, item.filename, item.size_mb)
    };

    crate::downloader::download_single_lora(
        app,
        workspace_path,
        lora_id,
        url,
        file,
        mb,
    )
    .await
}

#[tauri::command]
pub async fn sync_missing_lora_previews(workspace_path: String) -> Result<usize, String> {
    crate::downloader::sync_missing_lora_previews(&workspace_path).await
}

#[tauri::command]
pub fn save_civitai_key(workspace_path: String, civitai_api_key: String) -> Result<(), String> {
    let mut config = crate::downloader::load_workspace_config(&workspace_path)?;
    config.civitai_api_key = if civitai_api_key.trim().is_empty() {
        None
    } else {
        Some(civitai_api_key.trim().to_string())
    };
    crate::downloader::save_workspace_config(&config)
}

#[tauri::command]
pub fn set_sage_attention_enabled(
    workspace_path: String,
    enabled: bool,
) -> Result<WorkspaceConfig, String> {
    let mut config = crate::downloader::load_workspace_config(&workspace_path)?;
    config.sage_attention_enabled = enabled;
    config.updated_at = crate::downloader::chrono_now_string();
    crate::downloader::save_workspace_config(&config)?;
    Ok(config)
}

#[tauri::command]
pub fn set_video_vae_int8_enabled(
    workspace_path: String,
    enabled: bool,
) -> Result<WorkspaceConfig, String> {
    let mut config = crate::downloader::load_workspace_config(&workspace_path)?;
    config.video_vae_int8_enabled = enabled;
    config.updated_at = crate::downloader::chrono_now_string();
    crate::downloader::save_workspace_config(&config)?;
    Ok(config)
}

#[tauri::command]
pub fn set_llm_profile(
    workspace_path: String,
    profile: String,
    state: State<'_, AppState>,
    app: AppHandle,
) -> Result<String, String> {
    let norm = match profile.trim().to_ascii_lowercase().as_str() {
        "light_9b" | "9b" => "light_9b".to_string(),
        "max_35b" | "35b" => "max_35b".to_string(),
        _ => "auto".to_string(),
    };
    let mut cfg = crate::downloader::load_workspace_config(&workspace_path)?;
    cfg.llm_profile = if norm == "auto" {
        None
    } else {
        Some(norm.clone())
    };
    cfg.updated_at = crate::downloader::chrono_now_string();
    crate::downloader::save_workspace_config(&cfg)?;
    let _ = state.llama.stop(&state.processes, app);
    Ok(norm)
}

#[tauri::command]
pub fn set_ui_language(
    workspace_path: String,
    ui_language: String,
) -> Result<WorkspaceConfig, String> {
    let normalized = crate::i18n::normalize_ui_lang(Some(&ui_language));
    let mut config = crate::downloader::load_workspace_config(&workspace_path)?;
    config.ui_language = Some(normalized.to_string());
    config.updated_at = crate::downloader::chrono_now_string();
    crate::downloader::save_workspace_config(&config)?;
    crate::i18n::set_current_ui_language(Some(normalized));
    Ok(config)
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum ImageGenerationMode {
    Txt2img,
    Ref2img,
    Inpaint,
    CharacterSheet,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ImageGenerateRequest {
    pub workspace_path: String,
    pub mode: ImageGenerationMode,
    pub prompt: String,
    #[serde(default)]
    pub user_prompt: Option<String>,
    #[serde(default)]
    pub prompt_ru: Option<String>,
    #[serde(default)]
    pub negative_prompt: Option<String>,
    #[serde(default)]
    pub draft_mode: Option<bool>,
    #[serde(default = "default_1024")]
    pub width: u32,
    #[serde(default = "default_1024")]
    pub height: u32,
    #[serde(default = "default_steps")]
    pub steps: u32,
    #[serde(default = "default_cfg")]
    pub cfg: f64,
    #[serde(default = "default_sampler")]
    pub sampler: String,
    #[serde(default = "default_scheduler")]
    pub scheduler: String,
    #[serde(default)]
    pub seed: Option<i64>,
    #[serde(default)]
    pub hires_fix: bool,
    #[serde(default)]
    pub hires_upscale_mode: Option<String>,
    #[serde(default)]
    pub selected_loras: Vec<LoraSlot>,
    #[serde(default)]
    pub model_filename: Option<String>,
    // For ref2img
    #[serde(default)]
    pub reference_images: Vec<String>,
    #[serde(default)]
    pub reference_image_modes: Vec<String>,
    #[serde(default)]
    pub denoise: Option<f64>,
    // For inpaint / edit
    #[serde(default)]
    pub original_image: Option<String>,
    #[serde(default)]
    pub mask_image: Option<String>,
    #[serde(default)]
    pub outpaint_pad: Option<crate::workflows_image::OutpaintPad>,
    #[serde(default)]
    pub edit_preset: Option<String>,
    // For character_sheet
    #[serde(default)]
    pub character_sheet_params: Option<CharacterSheetParams>,
    // Image engine: "krea2_base" | "moody_v8"
    #[serde(default)]
    pub image_engine: Option<String>,
    #[serde(default)]
    pub nag_strength: Option<String>,
    /// Optional comic speech-bubble / text-box post-processing mode for Edit (`preserve` | `clear_bubbles` | `remove_all_text` | `off`)
    #[serde(default)]
    pub edit_text_mode: Option<String>,
    /// Ideogram 4.6 Edit Snapback (`true` by default): restores unchanged pixels from source image
    #[serde(default)]
    pub ideogram_snapback: Option<bool>,
    /// Optional Ideogram 4.6 Outpaint / Rotation config (`#808080` canvas + Outpaint LoRA 0.5 + Snapback).
    #[serde(default)]
    pub ideogram_outpaint: Option<crate::workflows_image::IdeogramOutpaintConfig>,
    /// Optional Ideogram 4.6 Edit in a Box rectangles (`1..=2` normalized boxes).
    #[serde(default)]
    pub ideogram_edit_boxes: Option<Vec<crate::workflows_image::IdeogramNormalizedBox>>,
    /// Optional Ideogram 4.6 Edit visual text boxes (`1..=4` normalized boxes with action add/replace/remove).
    #[serde(default)]
    pub ideogram_edit_text_boxes: Option<Vec<crate::prompt_agent::IdeogramTextBox>>,
    #[serde(default)]
    pub apply_watermark: bool,
    /// Native RGBA transparent PNG background for Qwen-Image-2.1 (safely ignored on other engines)
    #[serde(default)]
    pub transparent_bg: bool,
}

fn default_1024() -> u32 {
    1024
}
fn default_1280() -> u32 {
    1280
}
fn default_720() -> u32 {
    720
}
fn default_5() -> u32 {
    5
}
fn default_24() -> u32 {
    24
}
fn default_steps() -> u32 {
    9
}
fn default_video_steps() -> u32 {
    8
}
fn default_cfg() -> f64 {
    1.0
}
fn default_sampler() -> String {
    "euler".to_string()
}
fn default_scheduler() -> String {
    "beta".to_string()
}
fn default_true() -> bool {
    true
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct VideoGenerateRequest {
    pub workspace_path: String,
    pub mode: VideoGenerationMode,
    pub prompt: String,
    #[serde(default)]
    pub user_prompt: Option<String>,
    #[serde(default)]
    pub prompt_ru: Option<String>,
    #[serde(default)]
    pub negative_prompt: Option<String>,
    #[serde(default)]
    pub draft_mode: Option<bool>,
    #[serde(default = "default_1280")]
    pub width: u32,
    #[serde(default = "default_720")]
    pub height: u32,
    #[serde(default = "default_5")]
    pub duration_seconds: u32,
    #[serde(default = "default_24")]
    pub fps: u32,
    #[serde(default = "default_video_steps")]
    pub steps: u32,
    #[serde(default = "default_cfg")]
    pub cfg: f64,
    #[serde(default = "default_sampler")]
    pub sampler: String,
    #[serde(default = "default_scheduler")]
    pub scheduler: String,
    #[serde(default)]
    pub seed: Option<i64>,
    #[serde(default, alias = "enable_latent_upscaler")]
    pub enable_upscaler: bool,
    #[serde(default)]
    pub upscale_mode: Option<String>,
    #[serde(default)]
    pub target_width: Option<u32>,
    #[serde(default)]
    pub target_height: Option<u32>,
    #[serde(default = "default_true")]
    pub enable_audio: bool,
    #[serde(default)]
    pub no_speech: bool,
    #[serde(default)]
    pub selected_loras: Vec<LoraSlot>,
    #[serde(default, alias = "image_path", alias = "start_frame_path")]
    pub first_frame: Option<String>,
    #[serde(default, alias = "end_frame_path")]
    pub last_frame: Option<String>,
    #[serde(default, alias = "reference_paths")]
    pub reference_images: Vec<String>,
    #[serde(default, alias = "audio_path")]
    pub reference_audio: Option<String>,
    #[serde(default)]
    pub reference_videos: Vec<String>,
    #[serde(default)]
    pub reference_video_audio_flags: Vec<bool>,
    #[serde(default)]
    pub reference_audios: Vec<String>,
    #[serde(default)]
    pub ref_image_size: Option<String>,
    /// Optional CodecOPSD Ref2VA acceleration mode (`"standard"` | `"extra"` | `None`)
    #[serde(default)]
    pub codec_opsd_mode: Option<String>,
    /// Selected video base model (`"singularity_v2"` primary | `"10eros_turbo"` optional 18+)
    #[serde(default)]
    pub video_base_model: Option<String>,
    #[serde(default)]
    pub apply_watermark: bool,
    /// Native RGBA transparent PNG background for Qwen-Image-2.1 (safely ignored on other engines)
    #[serde(default)]
    pub transparent_bg: bool,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct GenerationStatusPayload {
    pub is_generating: bool,
    pub comfy_running: bool,
    pub active_job_id: Option<String>,
}

/// Resolves installed fast (`4xNomos` / `RealESRGAN`) and quality (`SeedVR2`) upscaler filenames.
pub(crate) fn resolve_upscaler_models(
    ws_root: &std::path::Path,
    preset_seedvr2_unet: &str,
    want_seedvr2: bool,
) -> (String, Option<String>) {
    let nomos_path = ws_root
        .join("models")
        .join("upscale_models")
        .join(crate::workflows_image::DEFAULT_UPSCALE_MODEL);
    let esrgan_path = ws_root
        .join("models")
        .join("upscale_models")
        .join("RealESRGAN_x4plus.pth");
    let resolved_upscaler = if nomos_path.is_file() {
        crate::workflows_image::DEFAULT_UPSCALE_MODEL.to_string()
    } else if esrgan_path.is_file() {
        "RealESRGAN_x4plus.pth".to_string()
    } else {
        crate::workflows_image::DEFAULT_UPSCALE_MODEL.to_string()
    };

    let resolved_seedvr2_unet = if want_seedvr2 {
        let sv_vae = ws_root
            .join("models")
            .join("vae")
            .join(crate::workflows_image::SEEDVR2_VAE_MODEL);
        if sv_vae.is_file() {
            [
                preset_seedvr2_unet,
                "seedvr2_7b_sharp_fp16.safetensors",
                "seedvr2_7b_sharp_fp8_e4m3fn.safetensors",
                "seedvr2_3b_fp8_e4m3fn.safetensors",
            ]
            .into_iter()
            .find(|name| {
                ws_root
                    .join("models")
                    .join("diffusion_models")
                    .join(name)
                    .is_file()
            })
            .map(str::to_string)
        } else {
            None
        }
    } else {
        None
    };

    (resolved_upscaler, resolved_seedvr2_unet)
}

fn normalize_comfy_local_path(raw: &str) -> &str {
    if raw
        .get(..8)
        .map(|p| p.eq_ignore_ascii_case("file:///"))
        .unwrap_or(false)
    {
        let rest = &raw[8..];
        if rest.as_bytes().get(1) == Some(&b':') {
            rest
        } else {
            &raw[7..]
        }
    } else {
        raw
    }
}

fn find_ascii_case_insensitive_cmd(haystack: &str, needle: &str) -> Option<usize> {
    let h_bytes = haystack.as_bytes();
    let n_bytes = needle.as_bytes();
    if n_bytes.is_empty() || h_bytes.len() < n_bytes.len() {
        return None;
    }
    h_bytes
        .windows(n_bytes.len())
        .position(|w| w.eq_ignore_ascii_case(n_bytes))
}

pub fn is_blob_url_input(raw: Option<&str>) -> bool {
    raw.map(|s| {
        let trimmed = s.trim();
        trimmed
            .get(..5)
            .map(|p| p.eq_ignore_ascii_case("blob:"))
            .unwrap_or(false)
    })
    .unwrap_or(false)
}

/// Читает исходные размеры (width, height) из заголовка PNG/JPEG/WebP/GIF/BMP.
pub fn read_image_dimensions_from_bytes(bytes: &[u8]) -> Option<(u32, u32)> {
    // PNG: 8-byte signature + IHDR chunk (width @ 16..20, height @ 20..24 BE)
    if bytes.len() >= 24 && bytes.starts_with(&[0x89, b'P', b'N', b'G', 0x0D, 0x0A, 0x1A, 0x0A]) {
        let w = u32::from_be_bytes([bytes[16], bytes[17], bytes[18], bytes[19]]);
        let h = u32::from_be_bytes([bytes[20], bytes[21], bytes[22], bytes[23]]);
        if w > 0 && h > 0 {
            return Some((w, h));
        }
    }

    // GIF: "GIF87a" / "GIF89a" (width @ 6..8, height @ 8..10 LE)
    if bytes.len() >= 10 && (bytes.starts_with(b"GIF87a") || bytes.starts_with(b"GIF89a")) {
        let w = u16::from_le_bytes([bytes[6], bytes[7]]) as u32;
        let h = u16::from_le_bytes([bytes[8], bytes[9]]) as u32;
        if w > 0 && h > 0 {
            return Some((w, h));
        }
    }

    // BMP: "BM" (width @ 18..22, height @ 22..26 LE i32)
    if bytes.len() >= 26 && bytes.starts_with(b"BM") {
        let w = i32::from_le_bytes([bytes[18], bytes[19], bytes[20], bytes[21]]).unsigned_abs();
        let h = i32::from_le_bytes([bytes[22], bytes[23], bytes[24], bytes[25]]).unsigned_abs();
        if w > 0 && h > 0 {
            return Some((w, h));
        }
    }

    // WebP: "RIFF"...."WEBP"
    if bytes.len() >= 30 && bytes.starts_with(b"RIFF") && &bytes[8..12] == b"WEBP" {
        let chunk = &bytes[12..16];
        if chunk == b"VP8X" && bytes.len() >= 30 {
            let w = 1 + (bytes[24] as u32 | ((bytes[25] as u32) << 8) | ((bytes[26] as u32) << 16));
            let h = 1 + (bytes[27] as u32 | ((bytes[28] as u32) << 8) | ((bytes[29] as u32) << 16));
            return Some((w, h));
        } else if chunk == b"VP8L" && bytes.len() >= 25 && bytes[20] == 0x2F {
            let b0 = bytes[21] as u32;
            let b1 = bytes[22] as u32;
            let b2 = bytes[23] as u32;
            let b3 = bytes[24] as u32;
            let w = 1 + (b0 | ((b1 & 0x3F) << 8));
            let h = 1 + ((b1 >> 6) | (b2 << 2) | ((b3 & 0x0F) << 10));
            return Some((w, h));
        } else if chunk == b"VP8 " && bytes.len() >= 30 {
            let w = (u16::from_le_bytes([bytes[26], bytes[27]]) & 0x3FFF) as u32;
            let h = (u16::from_le_bytes([bytes[28], bytes[29]]) & 0x3FFF) as u32;
            if w > 0 && h > 0 {
                return Some((w, h));
            }
        }
    }

    // JPEG: SOI (FF D8) -> SOF0..SOF3 / SOF5..SOF11 / SOF13..SOF15
    if bytes.len() >= 4 && bytes[0] == 0xFF && bytes[1] == 0xD8 {
        let mut i = 2usize;
        while i + 3 < bytes.len() {
            if bytes[i] != 0xFF {
                i += 1;
                continue;
            }
            while i < bytes.len() && bytes[i] == 0xFF {
                i += 1;
            }
            if i >= bytes.len() {
                break;
            }
            let marker = bytes[i];
            i += 1;
            if marker == 0xD9 || marker == 0xDA {
                break;
            }
            if marker == 0x01 || (0xD0..=0xD7).contains(&marker) {
                continue;
            }
            if i + 1 >= bytes.len() {
                break;
            }
            let seg_len = u16::from_be_bytes([bytes[i], bytes[i + 1]]) as usize;
            if seg_len < 2 || i + seg_len > bytes.len() {
                break;
            }
            let is_sof = matches!(
                marker,
                0xC0..=0xC3 | 0xC5..=0xC7 | 0xC9..=0xCB | 0xCD..=0xCF
            );
            if is_sof && seg_len >= 7 {
                let h = u16::from_be_bytes([bytes[i + 3], bytes[i + 4]]) as u32;
                let w = u16::from_be_bytes([bytes[i + 5], bytes[i + 6]]) as u32;
                if w > 0 && h > 0 {
                    return Some((w, h));
                }
            }
            i += seg_len;
        }
    }

    None
}

/// Извлекает размеры исходного изображения из data URI или локального файла.
pub fn read_image_dimensions_from_input(raw: &str) -> Option<(u32, u32)> {
    use base64::prelude::*;

    let trimmed = raw.trim();
    if trimmed.is_empty() {
        return None;
    }

    if trimmed
        .get(..5)
        .map(|p| p.eq_ignore_ascii_case("data:"))
        .unwrap_or(false)
    {
        let b64_idx = find_ascii_case_insensitive_cmd(trimmed, ";base64,")?;
        let payload = trimmed[b64_idx + ";base64,".len()..].trim();
        let bytes = BASE64_STANDARD.decode(payload).ok()?;
        return read_image_dimensions_from_bytes(&bytes);
    }

    let local = normalize_comfy_local_path(trimmed);
    let path = std::path::Path::new(local);
    if path.is_file() {
        let bytes = std::fs::read(path).ok()?;
        return read_image_dimensions_from_bytes(&bytes);
    }

    None
}

/// Decodes either a `data:image/...;base64,...` URI or a local image file path into `(bytes, stem_filename, mime, ext)`.
/// Returns `Ok(None)` when `trimmed` is already a ComfyUI `input/` filename.
fn decode_local_or_data_image_bytes(raw: &str) -> Result<Option<(Vec<u8>, String, String, String)>, String> {
    use base64::prelude::*;

    let trimmed = raw.trim();
    if trimmed.is_empty() {
        return Ok(None);
    }

    if is_blob_url_input(Some(trimmed)) {
        return Err("Некорректный blob: URL изображения — перевыберите файл или используйте Галерею.".to_string());
    }

    if trimmed
        .get(..5)
        .map(|p| p.eq_ignore_ascii_case("data:"))
        .unwrap_or(false)
    {
        let Some(b64_idx) = find_ascii_case_insensitive_cmd(trimmed, ";base64,") else {
            return Err("Некорректный data: URI изображения (ожидается base64).".to_string());
        };
        let header = &trimmed[..b64_idx];
        let b64_payload = &trimmed[b64_idx + ";base64,".len()..];
        let mime = header
            .get(5..)
            .unwrap_or("image/png")
            .split(';')
            .next()
            .unwrap_or("image/png")
            .trim()
            .to_lowercase();
        if !mime.starts_with("image/") || mime == "image/svg+xml" {
            return Err(format!("Неподдерживаемый формат изображения '{mime}' для ComfyUI."));
        }
        let payload_trimmed = b64_payload.trim();
        if payload_trimmed.is_empty() {
            return Err("Прикреплённое изображение пусто (0 байт).".to_string());
        }
        let bytes = BASE64_STANDARD
            .decode(payload_trimmed)
            .map_err(|e| format!("Не удалось декодировать изображение из base64: {e}"))?;
        if bytes.is_empty() {
            return Err("Прикреплённое изображение пусто (0 байт).".to_string());
        }
        let head_text = String::from_utf8_lossy(&bytes[..bytes.len().min(256)])
            .trim_start()
            .to_lowercase();
        if head_text.starts_with("<svg")
            || (head_text.starts_with("<?xml") && head_text.contains("<svg"))
        {
            return Err("Неподдерживаемый формат изображения 'image/svg+xml' для ComfyUI.".to_string());
        }

        let ext = match mime.as_str() {
            "image/jpeg" | "image/jpg" => "jpg",
            "image/webp" => "webp",
            "image/gif" => "gif",
            "image/bmp" => "bmp",
            _ => "png",
        };
        let id_str = uuid::Uuid::new_v4().to_string();
        let fname = format!("xaxix_input_{}.{ext}", &id_str[..8]);
        return Ok(Some((bytes, fname, mime, ext.to_string())));
    }

    let local = normalize_comfy_local_path(trimmed);
    let path = std::path::Path::new(local);
    if path.is_file() {
        let bytes = std::fs::read(path)
            .map_err(|e| format!("Не удалось прочитать файл изображения '{local}': {e}"))?;
        if bytes.is_empty() {
            return Err(format!("Файл изображения пуст (0 байт): {local}"));
        }
        let ext = path
            .extension()
            .and_then(|e| e.to_str())
            .map(|e| e.to_lowercase())
            .unwrap_or_else(|| "png".to_string());
        let mime = match ext.as_str() {
            "jpg" | "jpeg" => "image/jpeg",
            "webp" => "image/webp",
            "gif" => "image/gif",
            "bmp" => "image/bmp",
            _ => "image/png",
        };
        let id_str = uuid::Uuid::new_v4().to_string();
        let stem_name = path
            .file_name()
            .and_then(|n| n.to_str())
            .map(|n| format!("xaxix_{}_{n}", &id_str[..6]))
            .unwrap_or_else(|| format!("xaxix_input_{}.{ext}", &id_str[..8]));
        return Ok(Some((bytes, stem_name, mime.to_string(), ext)));
    }

    Ok(None)
}

async fn upload_bytes_to_comfy(
    client: &ComfyClient,
    fname: &str,
    bytes: Vec<u8>,
    mime: &str,
) -> Result<String, String> {
    match client.upload_image(fname, bytes, Some(mime), None).await {
        Ok(uploaded) => Ok(uploaded.name),
        Err(e) => {
            if cfg!(test) || std::env::var("XAXIX_MOCK_COMFY").is_ok() {
                Ok(fname.to_string())
            } else {
                Err(format!("Не удалось загрузить изображение в ComfyUI: {e}"))
            }
        }
    }
}

/// Resolves an image input (data URI, local file path, or ComfyUI `input/` filename)
/// by uploading `data:` URIs and local files into ComfyUI via `POST /upload/image`
/// so `LoadImage` / `LoadImageMask` nodes receive valid filenames.
pub async fn resolve_comfy_image_input(client: &ComfyClient, raw: &str) -> Result<String, String> {
    let trimmed = raw.trim();
    if trimmed.is_empty() {
        return Ok(String::new());
    }
    match decode_local_or_data_image_bytes(trimmed)? {
        Some((bytes, fname, mime, _ext)) => upload_bytes_to_comfy(client, &fname, bytes, &mime).await,
        None => Ok(trimmed.to_string()),
    }
}

/// Copies any local video/audio file outside `<ws_root>/comfyui/ComfyUI/input/` into `ComfyUI/input/`
/// (preserving extension and deduplicating safely) and returns the bare filename for `LoadAudio`/`LoadVideo`.
/// P1.13: Normalizes oversized or high-FPS (>25 fps) Ref2VA reference videos to 24 fps and target canvas area
/// using bundled FFmpeg (`CREATE_NO_WINDOW`) before uploading to ComfyUI, preventing multi-GB VRAM spikes.
fn preprocess_ref2va_video_if_needed(
    ws_path: &std::path::Path,
    media_input: &str,
    target_w: u32,
    target_h: u32,
) -> String {
    let trimmed = media_input.trim();
    if trimmed.is_empty() {
        return String::new();
    }
    let src_path = std::path::Path::new(trimmed);
    if !src_path.is_file() {
        return trimmed.to_string();
    }

    let ffprobe_exe = ws_path.join("bin").join("ffprobe.exe");
    let ffmpeg_exe = ws_path.join("bin").join("ffmpeg.exe");
    if !ffprobe_exe.is_file() || !ffmpeg_exe.is_file() {
        return trimmed.to_string();
    }

    let mut probe = std::process::Command::new(&ffprobe_exe);
    probe.args([
        "-v",
        "error",
        "-select_streams",
        "v:0",
        "-show_entries",
        "stream=width,height,r_frame_rate",
        "-of",
        "csv=p=0:s=,",
        trimmed,
    ]);
    crate::process_manager::configure_hidden_command(&mut probe);
    let Ok(out) = probe.output() else {
        return trimmed.to_string();
    };
    if !out.status.success() {
        return trimmed.to_string();
    }
    let csv = String::from_utf8_lossy(&out.stdout);
    let parts: Vec<&str> = csv.trim().split(',').collect();
    if parts.len() < 3 {
        return trimmed.to_string();
    }
    let src_w = parts[0].trim().parse::<u32>().unwrap_or(0);
    let src_h = parts[1].trim().parse::<u32>().unwrap_or(0);
    let fps_str = parts[2].trim();
    let src_fps = if let Some((num, den)) = fps_str.split_once('/') {
        let n = num.parse::<f64>().unwrap_or(24.0);
        let d = den.parse::<f64>().unwrap_or(1.0).max(0.001);
        n / d
    } else {
        fps_str.parse::<f64>().unwrap_or(24.0)
    };
    if src_w == 0 || src_h == 0 {
        return trimmed.to_string();
    }

    let target_area = (target_w.max(384) as f64) * (target_h.max(384) as f64);
    let src_area = (src_w as f64) * (src_h as f64);
    let needs_downscale = src_area > target_area * 1.15;
    let needs_fps = src_fps > 25.0;
    if !needs_downscale && !needs_fps {
        return trimmed.to_string();
    }

    let scale = if needs_downscale {
        (target_area / src_area).sqrt().min(1.0)
    } else {
        1.0
    };
    let dst_w = ((((src_w as f64) * scale) / 2.0).round() as u32 * 2).max(128);
    let dst_h = ((((src_h as f64) * scale) / 2.0).round() as u32 * 2).max(128);

    // Deterministic cache key by path + file size + target dims
    let fsize = std::fs::metadata(src_path).map(|m| m.len()).unwrap_or(0);
    let mut hash: u64 = 0xcbf29ce484222325;
    for b in trimmed.as_bytes() {
        hash ^= *b as u64;
        hash = hash.wrapping_mul(0x100000001b3);
    }
    hash ^= fsize ^ ((dst_w as u64) << 16) ^ (dst_h as u64);

    let cache_dir = ws_path.join("temp").join("ref2va_norm");
    let _ = std::fs::create_dir_all(&cache_dir);
    let cached_path = cache_dir.join(format!("refvid_{hash:016x}_{dst_w}x{dst_h}_24fps.mp4"));
    if cached_path.is_file() && std::fs::metadata(&cached_path).map(|m| m.len() > 1024).unwrap_or(false) {
        return cached_path.to_string_lossy().to_string();
    }

    let vf = format!("fps=24,scale={dst_w}:{dst_h}:flags=lanczos");
    let mut ff = std::process::Command::new(&ffmpeg_exe);
    ff.args([
        "-y",
        "-i",
        trimmed,
        "-vf",
        &vf,
        "-c:v",
        "libx264",
        "-preset",
        "fast",
        "-crf",
        "18",
        "-pix_fmt",
        "yuv420p",
        "-c:a",
        "aac",
        "-b:a",
        "192k",
        &cached_path.to_string_lossy(),
    ]);
    crate::process_manager::configure_hidden_command(&mut ff);
    if ff.status().map(|s| s.success()).unwrap_or(false) && cached_path.is_file() {
        crate::logger::AppLogger::info(
            "video",
            &format!(
                "[Ref2VA] Авто-нормализация видеореференса: {src_w}×{src_h} @ {:.1}fps → {dst_w}×{dst_h} @ 24fps",
                src_fps
            ),
        );
        return cached_path.to_string_lossy().to_string();
    }

    trimmed.to_string()
}

pub fn resolve_comfy_media_input(
    ws_root: &std::path::Path,
    raw_path: &str,
) -> Result<String, String> {
    let trimmed = raw_path.trim();
    if trimmed.is_empty() {
        return Ok(String::new());
    }
    if is_blob_url_input(Some(trimmed)) {
        return Err(
            "Некорректный blob: URL медиафайла — выберите локальный файл через «Обзор...» или «Из Галереи»."
                .to_string(),
        );
    }

    let normalized = normalize_comfy_local_path(trimmed);
    let src_path = std::path::Path::new(normalized);
    let has_separator = normalized.contains('/') || normalized.contains('\\') || normalized.contains(':');

    if !src_path.is_file() {
        if !has_separator {
            // Bare filename assumed to already reside in ComfyUI/input/
            return Ok(normalized.to_string());
        }
        return Err(format!("Медиафайл не найден: {normalized}"));
    }

    let input_dir = ws_root.join("comfyui").join("ComfyUI").join("input");
    std::fs::create_dir_all(&input_dir)
        .map_err(|e| format!("Не удалось создать папку ComfyUI/input: {e}"))?;

    // If the file is already inside ComfyUI/input/, return its bare filename directly.
    if let (Ok(canon_src), Ok(canon_in)) = (std::fs::canonicalize(src_path), std::fs::canonicalize(&input_dir)) {
        if canon_src.parent() == Some(canon_in.as_path()) {
            if let Some(name) = canon_src.file_name().and_then(|n| n.to_str()) {
                return Ok(name.to_string());
            }
        }
    }

    let meta = std::fs::metadata(src_path)
        .map_err(|e| format!("Не удалось прочитать метаданные медиафайла: {e}"))?;
    let file_len = meta.len();
    let modified_secs = meta
        .modified()
        .ok()
        .and_then(|t| t.duration_since(std::time::UNIX_EPOCH).ok())
        .map(|d| d.as_secs())
        .unwrap_or(0);

    // Deterministic FNV-1a hash of (path, len, mtime) so repeated runs reuse the same copy
    // while different files with the same basename never collide.
    let mut hash: u64 = 0xcbf29ce484222325;
    for b in normalized.as_bytes() {
        hash ^= *b as u64;
        hash = hash.wrapping_mul(0x100000001b3);
    }
    for b in file_len.to_le_bytes() {
        hash ^= b as u64;
        hash = hash.wrapping_mul(0x100000001b3);
    }
    for b in modified_secs.to_le_bytes() {
        hash ^= b as u64;
        hash = hash.wrapping_mul(0x100000001b3);
    }
    let short_hash = (hash & 0xffff_ffff) as u32;

    let raw_stem = src_path
        .file_stem()
        .and_then(|s| s.to_str())
        .unwrap_or("media");
    let safe_stem: String = raw_stem
        .chars()
        .map(|c| {
            if c.is_ascii_alphanumeric() || c == '_' || c == '-' {
                c
            } else {
                '_'
            }
        })
        .take(48)
        .collect();
    let safe_stem = if safe_stem.is_empty() {
        "media".to_string()
    } else {
        safe_stem
    };

    let ext = src_path
        .extension()
        .and_then(|e| e.to_str())
        .map(|e| e.trim().to_ascii_lowercase())
        .filter(|e| !e.is_empty());

    // MiniMax H3 Reference-to-Video expects 24 FPS video clips; feeding 30/60 FPS directly
    // causes ComfyUI's `MiniMaxH3ReferenceToVideo` to slice at `frame_count` (cutting the tail
    // and slowing motion by 20%+ out of sync with audio). Auto-conform non-24 FPS videos via FFmpeg.
    let is_video_ext = matches!(
        ext.as_deref(),
        Some("mp4" | "mov" | "webm" | "mkv" | "avi" | "m4v")
    );
    if is_video_ext {
        if let Some(conformed_name) =
            try_conform_ref_video_to_24fps(ws_root, src_path, &input_dir, &safe_stem, short_hash)
        {
            return Ok(conformed_name);
        }
    }

    let dest_name = match ext {
        Some(e) => format!("xaxix_{safe_stem}_{short_hash:08x}.{e}"),
        None => format!("xaxix_{safe_stem}_{short_hash:08x}"),
    };
    let dest_path = input_dir.join(&dest_name);

    let need_copy = match std::fs::metadata(&dest_path) {
        Ok(existing) => existing.len() != file_len,
        Err(_) => true,
    };
    if need_copy {
        std::fs::copy(src_path, &dest_path)
            .map_err(|e| format!("Не удалось скопировать медиафайл в ComfyUI/input: {e}"))?;
    }

    Ok(dest_name)
}

fn probe_video_fps(ws_root: &std::path::Path, src_path: &std::path::Path) -> Option<f64> {
    let ffprobe_bin = ws_root.join("bin").join("ffprobe.exe");
    if !ffprobe_bin.is_file() {
        return None;
    }
    let mut cmd = std::process::Command::new(&ffprobe_bin);
    cmd.args([
        "-v",
        "error",
        "-select_streams",
        "v:0",
        "-show_entries",
        "stream=r_frame_rate",
        "-of",
        "default=noprint_wrappers=1:nokey=1",
    ])
    .arg(src_path);
    #[cfg(target_os = "windows")]
    {
        use std::os::windows::process::CommandExt;
        cmd.creation_flags(0x0800_0000); // CREATE_NO_WINDOW
    }
    let out = cmd.output().ok()?;
    if !out.status.success() {
        return None;
    }
    let text = String::from_utf8_lossy(&out.stdout).trim().to_string();
    if let Some((num_s, den_s)) = text.split_once('/') {
        let num: f64 = num_s.trim().parse().ok()?;
        let den: f64 = den_s.trim().parse().ok()?;
        if den > 0.0 {
            return Some(num / den);
        }
    }
    text.parse::<f64>().ok()
}

fn try_conform_ref_video_to_24fps(
    ws_root: &std::path::Path,
    src_path: &std::path::Path,
    input_dir: &std::path::Path,
    safe_stem: &str,
    short_hash: u32,
) -> Option<String> {
    let fps = probe_video_fps(ws_root, src_path)?;
    if (fps - 24.0).abs() <= 0.15 {
        return None; // Already 24 FPS — plain copy suffices
    }

    let dest_name = format!("xaxix_{safe_stem}_{short_hash:08x}_24fps.mp4");
    let dest_path = input_dir.join(&dest_name);
    if let Ok(meta) = std::fs::metadata(&dest_path) {
        if meta.len() > 0 {
            return Some(dest_name);
        }
    }

    let ffmpeg_bin = crate::downloader::resolve_ffmpeg_path(ws_root);
    if !ffmpeg_bin.is_file() {
        return None;
    }
    let mut cmd = std::process::Command::new(&ffmpeg_bin);
    cmd.args(["-y", "-i"])
        .arg(src_path)
        .args([
            "-vf",
            "fps=24",
            "-c:v",
            "libx264",
            "-preset",
            "veryfast",
            "-crf",
            "18",
            "-pix_fmt",
            "yuv420p",
            "-c:a",
            "aac",
            "-b:a",
            "192k",
            "-movflags",
            "+faststart",
        ])
        .arg(&dest_path);
    #[cfg(target_os = "windows")]
    {
        use std::os::windows::process::CommandExt;
        cmd.creation_flags(0x0800_0000); // CREATE_NO_WINDOW
    }
    let status = cmd.status().ok()?;
    if status.success() && std::fs::metadata(&dest_path).map(|m| m.len() > 0).unwrap_or(false) {
        Some(dest_name)
    } else {
        let _ = std::fs::remove_file(&dest_path);
        None
    }
}

/// For MOSS `SnapRef` workflows, runs lightweight RFB-320 face detection + `isnetis` safety check:
/// - Wide human photos (`face_area < 0.14`) are cropped around face+hair+shoulders so all `0.5 MP` SnapRef tokens carry facial identity.
/// - Tight headshots where `isnetis` covers `< 18%` set `keep_bg = true` so `SnapRef` uses `background = "keep"` instead of losing 94% of the face.
async fn resolve_moss_snapref_image_input(
    client: &ComfyClient,
    workspace_path: &std::path::Path,
    raw: &str,
) -> Result<(String, bool), String> {
    let trimmed = raw.trim();
    if trimmed.is_empty() {
        return Ok((String::new(), false));
    }
    if cfg!(test) || std::env::var("XAXIX_MOCK_COMFY").is_ok() {
        return Ok((resolve_comfy_image_input(client, trimmed).await?, false));
    }

    let Some((orig_bytes, fname, mime, ext)) = decode_local_or_data_image_bytes(trimmed)? else {
        return Ok((trimmed.to_string(), false));
    };

    let python_exe = workspace_path.join("comfyui").join("python_embeded").join("python.exe");
    let snapref_models = workspace_path
        .join("comfyui")
        .join("ComfyUI")
        .join("models")
        .join("snapref_moss");
    let rfb_onnx = snapref_models.join(MOSS_FACE_DETECTOR_ONNX);
    let isnetis_onnx = snapref_models.join(MOSS_ISNETIS_MODEL);
    let snapref_node_dir = workspace_path
        .join("comfyui")
        .join("ComfyUI")
        .join("custom_nodes")
        .join("ComfyUI-SnapRef-Moss");

    let mut final_bytes = orig_bytes;
    let mut final_name = fname;
    let mut final_mime = mime;
    let mut keep_bg = false;

    if python_exe.is_file() && rfb_onnx.is_file() {
        let uid = uuid::Uuid::new_v4().to_string();
        let tmp_dir = std::env::temp_dir();
        let tmp_in = tmp_dir.join(format!("xaxix_snap_in_{}.{ext}", &uid[..8]));
        let tmp_out = tmp_dir.join(format!("xaxix_snap_crop_{}.jpg", &uid[..8]));
        if std::fs::write(&tmp_in, &final_bytes).is_ok() {
            const PY_SCRIPT: &str = r#"import json, os, sys
import numpy as np
import onnxruntime as ort
from PIL import Image, ImageOps

in_p, out_p, rfb_p, isnet_p, node_dir = sys.argv[1:6]
res = {"cropped": False, "keep_bg": False}
try:
    with Image.open(in_p) as im:
        im = ImageOps.exif_transpose(im) or im
        im = im.convert("RGB")
        w, h = im.size
        opts = ort.SessionOptions()
        opts.log_severity_level = 3
        sess = ort.InferenceSession(rfb_p, sess_options=opts, providers=["CPUExecutionProvider"])
        r = im.resize((320, 240), Image.Resampling.BILINEAR)
        x = (np.asarray(r, dtype=np.float32) - 127.0) / 128.0
        scores, boxes = sess.run(None, {sess.get_inputs()[0].name: np.transpose(x, (2, 0, 1))[None]})
        s = scores[0, :, 1]
        b = boxes[0]
        m = s > 0.65
        target = im
        if m.any():
            idx = int(np.argmax(s * ((b[:, 2] - b[:, 0]) * (b[:, 3] - b[:, 1]) + 0.05)))
            x1, y1, x2, y2 = [float(v) for v in b[idx]]
            fx1, fy1, fx2, fy2 = x1 * w, y1 * h, x2 * w, y2 * h
            fw, fh = max(1.0, fx2 - fx1), max(1.0, fy2 - fy1)
            area_ratio = (fw * fh) / float(max(1, w * h))
            if area_ratio < 0.14:
                cx = (fx1 + fx2) * 0.5
                side = max(fw * 3.05, fh * 2.45)
                cw = min(float(w), side)
                ch = min(float(h), side * 1.12)
                nx1 = max(0.0, cx - cw * 0.5)
                nx2 = min(float(w), nx1 + cw)
                if nx2 - nx1 < cw:
                    nx1 = max(0.0, nx2 - cw)
                ny1 = max(0.0, fy1 - fh * 0.65)
                ny2 = min(float(h), ny1 + ch)
                if ny2 - ny1 < ch:
                    ny1 = max(0.0, ny2 - ch)
                if int(nx2 - nx1) >= 64 and int(ny2 - ny1) >= 64:
                    target = im.crop((int(nx1), int(ny1), int(nx2), int(ny2)))
                    target.save(out_p, quality=95)
                    res["cropped"] = True
            if os.path.isfile(isnet_p) and os.path.isdir(node_dir):
                sys.path.insert(0, node_dir)
                from core import matting, imaging
                matting.search_dirs = [os.path.dirname(isnet_p)]
                fit_im, _ = imaging.fit_ref(target)
                fg = matting.isnetis_mask(fit_im)
                if float((fg >= 0.5).mean()) < 0.18:
                    res["keep_bg"] = True
            else:
                res["keep_bg"] = True
except Exception:
    pass
print(json.dumps(res))
"#;
            let mut cmd = tokio::process::Command::new(&python_exe);
            cmd.args([
                "-c",
                PY_SCRIPT,
                &tmp_in.to_string_lossy(),
                &tmp_out.to_string_lossy(),
                &rfb_onnx.to_string_lossy(),
                &isnetis_onnx.to_string_lossy(),
                &snapref_node_dir.to_string_lossy(),
            ]);
            #[cfg(target_os = "windows")]
            cmd.creation_flags(0x08000000);
            if let Ok(out) = cmd.output().await {
                if out.status.success() {
                    let stdout = String::from_utf8_lossy(&out.stdout);
                    if let Ok(parsed) = serde_json::from_str::<serde_json::Value>(stdout.trim()) {
                        let cropped = parsed.get("cropped").and_then(|v| v.as_bool()).unwrap_or(false);
                        keep_bg = parsed.get("keep_bg").and_then(|v| v.as_bool()).unwrap_or(false);
                        if cropped && tmp_out.is_file() {
                            if let Ok(cbytes) = std::fs::read(&tmp_out) {
                                if !cbytes.is_empty() {
                                    final_bytes = cbytes;
                                    let id_str = uuid::Uuid::new_v4().to_string();
                                    final_name = format!("xaxix_facecrop_{}.jpg", &id_str[..8]);
                                    final_mime = "image/jpeg".to_string();
                                }
                            }
                        }
                    }
                }
            }
        }
        let _ = std::fs::remove_file(&tmp_in);
        let _ = std::fs::remove_file(&tmp_out);
    }

    let uploaded = upload_bytes_to_comfy(client, &final_name, final_bytes, &final_mime).await?;
    Ok((uploaded, keep_bg))
}

#[tauri::command]
pub async fn generate_image(
    req: ImageGenerateRequest,
    state: State<'_, AppState>,
    app: AppHandle,
) -> Result<String, String> {
    let res = generate_image_inner(req, state, app).await;
    if let Err(ref e) = res {
        crate::logger::AppLogger::error("comfy", &format!("[generate_image] {e}"));
    }
    res
}

async fn generate_image_inner(
    req: ImageGenerateRequest,
    state: State<'_, AppState>,
    app: AppHandle,
) -> Result<String, String> {
    // 1. Detect hardware & handle CharacterSheet VLM Character DNA extraction (with strict VRAM discipline)
    let hw_specs = crate::hardware::detect_hardware();
    let vram_gb_opt = if hw_specs.gpu.vram_gb > 0.1 {
        Some(hw_specs.gpu.vram_gb as f32)
    } else {
        None
    };
    let is_amd_gpu = hw_specs.gpu.is_amd;
    let is_char_sheet = matches!(req.mode, ImageGenerationMode::CharacterSheet);

    let mut prepped_cs_params = req.character_sheet_params.clone();
    let mut ran_cs_vlm = false;
    if is_char_sheet {
        if let Some(ref mut cs_pre) = prepped_cs_params {
            cs_pre.vram_gb = vram_gb_opt;
            cs_pre.is_amd = is_amd_gpu;
            if cs_pre.clothing_mode == crate::character_sheet::ClothingMode::NoClothing {
                cs_pre.outfit_ref = None;
            }
            let raw_char_refs = crate::character_sheet::collect_char_refs(cs_pre);
            let raw_outfit_ref_orig = cs_pre
                .outfit_ref
                .as_deref()
                .map(str::trim)
                .filter(|s| !s.is_empty())
                .map(str::to_string);
            // Preprocess 4th outfit_ref slot BEFORE VLM & ComfyUI if mode is "clothes_only" or "remove_bg"
            let raw_outfit_ref = if let Some(ref orig_outfit) = raw_outfit_ref_orig {
                let outfit_mode = cs_pre
                    .outfit_ref_mode
                    .as_deref()
                    .unwrap_or("as_is");
                let (processed_src, applied) = preprocess_slot_source_if_needed(
                    &req.workspace_path,
                    orig_outfit,
                    outfit_mode,
                    &state.human_parser,
                    &state.processes,
                )
                .await;
                if applied {
                    cs_pre.outfit_ref = Some(processed_src.clone());
                }
                Some(processed_src)
            } else {
                None
            };

            if cs_pre.character_dna.is_none()
                && (!raw_char_refs.is_empty() || raw_outfit_ref.is_some())
            {
                if !req.workspace_path.trim().is_empty()
                    && !state.llama.is_running.load(std::sync::atomic::Ordering::SeqCst)
                {
                    let comfy_port = crate::downloader::load_workspace_config(&req.workspace_path)
                        .map(|c| c.comfy_port)
                        .unwrap_or(8188);
                    if let Ok(c) = reqwest::Client::builder()
                        .timeout(std::time::Duration::from_millis(1500))
                        .build()
                    {
                        let _ = c
                            .post(format!("http://127.0.0.1:{comfy_port}/free"))
                            .json(&serde_json::json!({
                                "unload_models": true,
                                "free_memory": true
                            }))
                            .send()
                            .await;
                        tokio::time::sleep(std::time::Duration::from_millis(200)).await;
                    }
                }

                let llama_ready = if !req.workspace_path.trim().is_empty() {
                    state
                        .llama
                        .ensure_started(&req.workspace_path, &state.processes, app.clone())
                        .await
                        .is_ok()
                } else {
                    state.llama.is_running.load(std::sync::atomic::Ordering::SeqCst)
                };

                if llama_ready {
                    let style_str = match cs_pre.style {
                        crate::character_sheet::StylePreset::AsReference => "reference",
                        crate::character_sheet::StylePreset::Photorealism => "photorealism",
                        crate::character_sheet::StylePreset::Anime => "anime",
                        crate::character_sheet::StylePreset::ThreeD => "3d",
                    };
                    let is_no_clothing =
                        cs_pre.clothing_mode == crate::character_sheet::ClothingMode::NoClothing;
                    state.llama.set_busy(true, &app);
                    let dna = crate::prompt_agent::extract_character_dna_vlm(
                        &raw_char_refs,
                        raw_outfit_ref.as_deref(),
                        is_no_clothing,
                        cs_pre.gender.as_deref(),
                        Some(style_str),
                        &cs_pre.prompt,
                        &req.workspace_path,
                        vram_gb_opt.unwrap_or(16.0),
                    )
                    .await;
                    state.llama.set_busy(false, &app);
                    ran_cs_vlm = true;

                    if let Some(ref extracted) = dna {
                        let dg = extracted.detected_gender.trim().to_ascii_lowercase();
                        let current_gender_unset = cs_pre
                            .gender
                            .as_deref()
                            .map(str::trim)
                            .map(|g| g.is_empty() || g.eq_ignore_ascii_case("auto"))
                            .unwrap_or(true);
                        if current_gender_unset && matches!(dg.as_str(), "male" | "female" | "trans")
                        {
                            cs_pre.gender = Some(dg);
                        }
                    }
                    cs_pre.character_dna = dna;
                }
            }
        }
    }

    // 2. Guarantee VRAM safety by unloading llama.cpp before ComfyUI generation
    let _ = crate::comfy_client::prepare_for_generation_from_app(&app).await;
    if ran_cs_vlm {
        let extra_reclaim_ms = if is_amd_gpu { 200 } else { 100 };
        tokio::time::sleep(std::time::Duration::from_millis(extra_reclaim_ms)).await;
    }

    // 3. Resolve seed & model
    let resolved_seed = req.seed.unwrap_or_else(|| {
        (std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .unwrap_or_default()
            .as_millis() as i64)
            .abs()
    });

    let preset = hw_specs.preset;
    let low_vram_tiled = hw_specs.gpu.vram_gb > 0.1 && hw_specs.gpu.vram_gb <= 12.5;
    let hires_max_long_side = if hw_specs.gpu.vram_gb >= 15.0 {
        None
    } else {
        Some(2560)
    };
    let ws_root = std::path::Path::new(&req.workspace_path);
    let model_exists_in_ws = |name: &str| -> bool {
        ws_root.join("models").join("diffusion_models").join(name).is_file()
    };

    let requested_model = req
        .model_filename
        .as_deref()
        .map(str::trim)
        .filter(|m| !m.is_empty());

    let wants_ideogram46 = crate::workflows_image::is_ideogram46_image_engine(
        requested_model.unwrap_or(""),
        req.image_engine.as_deref(),
    );

    let wants_qwen21 = !wants_ideogram46
        && is_qwen21_image_engine(
            requested_model.unwrap_or(""),
            req.image_engine.as_deref(),
        );

    let wants_moss = !is_char_sheet
        && !wants_ideogram46
        && !wants_qwen21
        && is_moss_image_engine(
            requested_model.unwrap_or(""),
            req.image_engine.as_deref(),
        );

    let effective_requested_model = requested_model.and_then(|m| {
        let low = m.to_lowercase();
        if !low.contains("moss") && (low.contains("pornmaster") || low.contains("flux2klein")) {
            None // legacy fallback -> resolve to base FLUX.2 klein 9B
        } else if is_char_sheet && low.contains("moss") {
            None
        } else {
            Some(m)
        }
    });

    let resolved_model = if wants_ideogram46 {
        if let Some(m) = effective_requested_model.filter(|m| model_exists_in_ws(m)) {
            m.to_string()
        } else if model_exists_in_ws(&preset.ideogram46_unet) {
            preset.ideogram46_unet.clone()
        } else if model_exists_in_ws(crate::workflows_image::IDEOGRAM46_UNET) {
            crate::workflows_image::IDEOGRAM46_UNET.to_string()
        } else {
            return Err(
                "Модель Ideogram 4.6 Dev не найдена. Скачайте её в Мастере установки или Настройках."
                    .to_string(),
            );
        }
    } else if wants_qwen21 {
        if let Some(m) = effective_requested_model.filter(|m| model_exists_in_ws(m)) {
            m.to_string()
        } else if model_exists_in_ws(&preset.qwen21_unet) {
            preset.qwen21_unet.clone()
        } else if model_exists_in_ws(QWEN21_UNET) {
            QWEN21_UNET.to_string()
        } else {
            return Err(
                "Модель Qwen-Image-2.1 Uncensored Omni не найдена. Скачайте её в Мастере установки или Настройках."
                    .to_string(),
            );
        }
    } else if wants_moss {
        if let Some(m) = effective_requested_model.filter(|m| model_exists_in_ws(m)) {
            m.to_string()
        } else if model_exists_in_ws(MOSS_PORNMASTER_UNET) {
            MOSS_PORNMASTER_UNET.to_string()
        } else {
            return Err(
                "Модель PornMaster Moss MIX_V2 не найдена. Скачайте её в Мастере установки или Настройках."
                    .to_string(),
            );
        }
    } else if let Some(m) = effective_requested_model.filter(|m| model_exists_in_ws(m)) {
        m.to_string()
    } else if model_exists_in_ws(&preset.flux2_unet) {
        preset.flux2_unet.clone()
    } else if model_exists_in_ws("flux-2-klein-9b-Q6_K.gguf") {
        "flux-2-klein-9b-Q6_K.gguf".to_string()
    } else if model_exists_in_ws("flux-2-klein-9b-Q4_K_M.gguf") {
        "flux-2-klein-9b-Q4_K_M.gguf".to_string()
    } else {
        requested_model
            .map(str::to_string)
            .unwrap_or_else(|| FLUX2_KLEIN_UNET.to_string())
    };

    let resolved_clip = if wants_ideogram46 || wants_qwen21 {
        [
            preset.qwen21_clip.as_str(),
            QWEN21_CLIP_INT8,
            QWEN21_CLIP_W4A8,
            "qwen3vl_8b_fp8_heretic.safetensors",
        ]
        .iter()
        .find(|cand| ws_root.join("models").join("clip").join(cand).is_file())
        .map(|s| (*s).to_string())
        .unwrap_or_else(|| preset.qwen21_clip.clone())
    } else if wants_moss {
        [
            MOSS_CLIP_UNCENSORED,
            "qwen3.5_9b_int8_convrot.safetensors",
            "qwen3.5_9b_w4a8_gptq.safetensors",
            "qwen3.5_9b_bf16.safetensors",
        ]
        .iter()
        .find(|cand| ws_root.join("models").join("clip").join(cand).is_file())
        .map(|s| (*s).to_string())
        .unwrap_or_else(|| MOSS_CLIP_UNCENSORED.to_string())
    } else if ws_root.join("models").join("clip").join(&preset.flux2_clip).is_file() {
        preset.flux2_clip.clone()
    } else {
        FLUX2_KLEIN_CLIP.to_string()
    };
    let resolved_vae = if wants_qwen21 {
        if ws_root.join("models").join("vae").join(&preset.qwen21_vae).is_file() {
            preset.qwen21_vae.clone()
        } else {
            QWEN21_VAE.to_string()
        }
    } else if ws_root.join("models").join("vae").join(&preset.flux2_vae).is_file() {
        preset.flux2_vae.clone()
    } else {
        FLUX2_KLEIN_VAE.to_string()
    };

    let resolved_steps = if wants_ideogram46 {
        if req.steps == 0 {
            12
        } else {
            req.steps.clamp(4, 40)
        }
    } else if wants_qwen21 {
        if req.steps == 0 {
            8
        } else {
            req.steps.clamp(4, 40)
        }
    } else if wants_moss {
        if req.steps == 0 {
            match req.mode {
                ImageGenerationMode::Txt2img => 25,
                ImageGenerationMode::CharacterSheet => 20,
                _ => 28,
            }
        } else {
            req.steps.clamp(8, 50)
        }
    } else if req.steps == 0 {
        4
    } else {
        req.steps.clamp(4, 8)
    };
    let mut resolved_loras = req.selected_loras.clone();

    let (effective_width, effective_height, effective_outpaint_pad) =
        if matches!(req.mode, ImageGenerationMode::Inpaint) {
            let raw_orig = req.original_image.as_deref().unwrap_or_default();
            let src_dims = read_image_dimensions_from_input(raw_orig);
            if let Some(pad) = req.outpaint_pad.as_ref().filter(|p| p.has_padding()) {
                let (src_w, src_h) = src_dims.unwrap_or((req.width.max(256), req.height.max(256)));
                let align = if wants_qwen21 { 32 } else { 64 };
                let (tw, th, scaled_pad) = crate::workflows_image::compute_outpaint_target_dimensions(
                    src_w, src_h, pad, align,
                );
                (tw, th, Some(scaled_pad))
            } else if let Some((src_w, src_h)) = src_dims {
                let (tw, th) = if wants_ideogram46
                    && req.edit_preset.as_deref() == Some("ideogram_restore_4mp")
                {
                    crate::workflows_image::compute_ideogram_restore_target_dimensions(
                        src_w,
                        src_h,
                        crate::hardware::detect_hardware().gpu.vram_gb,
                    )
                } else if req.width != 1024 || req.height != 1024 {
                    let src_ratio = src_w as f64 / src_h.max(1) as f64;
                    let req_ratio = req.width as f64 / req.height.max(1) as f64;
                    let ratio_mismatch = (src_ratio - req_ratio).abs() / src_ratio.max(0.01) > 0.08;
                    if req.edit_preset.as_deref() == Some("outfit_change") && ratio_mismatch {
                        let (tw, th) = crate::workflows_image::compute_edit_target_dimensions(src_w, src_h);
                        if wants_qwen21 {
                            (
                                crate::workflows_image::align_qwen21_dimension(tw),
                                crate::workflows_image::align_qwen21_dimension(th),
                            )
                        } else {
                            (tw, th)
                        }
                    } else if wants_qwen21 {
                        (
                            crate::workflows_image::align_qwen21_dimension(req.width),
                            crate::workflows_image::align_qwen21_dimension(req.height),
                        )
                    } else {
                        (req.width, req.height)
                    }
                } else {
                    crate::workflows_image::compute_edit_target_dimensions(src_w, src_h)
                };
                (tw, th, None)
            } else {
                (req.width, req.height, None)
            }
        } else {
            (req.width, req.height, None)
        };
    let effective_denoise = if effective_outpaint_pad.is_some() {
        Some(1.0)
    } else {
        req.denoise
    };

    let effective_transparent_bg = wants_qwen21
        && (req.transparent_bg
            || req
                .edit_preset
                .as_deref()
                .map(|p| p.eq_ignore_ascii_case("remove_bg"))
                .unwrap_or(false));

    if !wants_qwen21 && !wants_moss && !wants_ideogram46 {
        let is_portrait_preset = req
            .edit_preset
            .as_deref()
            .map(|p| {
                matches!(
                    p.trim().to_ascii_lowercase().as_str(),
                    "make_selfie" | "selfie" | "outfit_change" | "hairstyle" | "age_shift"
                )
            })
            .unwrap_or(false);
        if is_portrait_preset {
            let cons_installed =
                crate::downloader::is_flux2_klein_consistency_v2_installed(&req.workspace_path);
            if cons_installed {
                crate::workflows_image::maybe_auto_attach_flux2_consistency_lora(
                    &mut resolved_loras,
                    req.edit_preset.as_deref(),
                    true,
                );
            } else {
                crate::logger::AppLogger::info(
                    "comfy",
                    "Flux2-Klein-9B-consistency-V2 не установлена, пропуск авто-подключения.",
                );
            }
        }
    }

    let common = CommonGenParams {
        prompt: req.prompt.clone(),
        negative_prompt: req.negative_prompt.clone(),
        width: effective_width,
        height: effective_height,
        steps: resolved_steps,
        cfg: req.cfg,
        sampler: req.sampler.clone(),
        scheduler: req.scheduler.clone(),
        seed: resolved_seed,
        hires_fix: req.hires_fix && !effective_transparent_bg,
        tiled_vae: low_vram_tiled
            || (req.hires_fix
                && !effective_transparent_bg
                && (effective_width as u64) * (effective_height as u64) >= 1_800_000),
        hires_max_long_side,
        selected_loras: resolved_loras.clone(),
        model_filename: resolved_model.clone(),
        image_engine: Some(if wants_qwen21 {
            "qwen_21".to_string()
        } else if wants_moss {
            "moss_mix".to_string()
        } else {
            "flux2_klein_9b".to_string()
        }),
        nag_strength: req.nag_strength.clone(),
        transparent_bg: effective_transparent_bg,
    };

    let is_excluded_lora = |name: &str| -> bool {
        if wants_qwen21 {
            is_qwen21_excluded_lora(name)
        } else if wants_moss {
            is_moss_excluded_lora(name)
        } else {
            is_klein9b_excluded_lora(name)
        }
    };

    let (prompt_en, loras, asset_type) = match req.mode {
        ImageGenerationMode::CharacterSheet => {
            let cs_loras = if let Some(ref cs_params) = req.character_sheet_params {
                let spec = crate::character_sheet::compile_character_sheet(cs_params);
                let mut list = resolved_loras
                    .iter()
                    .filter(|l| l.on && !is_excluded_lora(&l.name))
                    .map(|l| l.name.clone())
                    .collect::<Vec<_>>();
                for spec_lora in spec.loras.iter().filter(|l| l.on && !is_excluded_lora(&l.name)) {
                    if !list.iter().any(|existing| existing.eq_ignore_ascii_case(&spec_lora.name)) {
                        list.push(spec_lora.name.clone());
                    }
                }
                list
            } else {
                resolved_loras
                    .iter()
                    .filter(|l| l.on && !is_excluded_lora(&l.name))
                    .map(|l| l.name.clone())
                    .collect()
            };
            (req.prompt.clone(), cs_loras, crate::gallery::AssetType::CharacterSheet)
        }
        _ => {
            let active_loras = resolved_loras
                .iter()
                .filter(|l| l.on && !is_excluded_lora(&l.name))
                .map(|l| l.name.clone())
                .collect();
            (req.prompt.clone(), active_loras, crate::gallery::AssetType::Image)
        }
    };

    let image_mode_str = match req.mode {
        ImageGenerationMode::Txt2img => "txt2img",
        ImageGenerationMode::Ref2img => "ref2img",
        ImageGenerationMode::Inpaint => "edit",
        ImageGenerationMode::CharacterSheet => "character_sheet",
    };
    let sidecar_loras: Vec<crate::gallery::SidecarLoraEntry> = resolved_loras
        .iter()
        .filter(|l| l.on && !is_excluded_lora(&l.name))
        .map(|l| crate::gallery::SidecarLoraEntry {
            filename: l.name.clone(),
            weight: l.weight,
        })
        .collect();
    let image_engine_label = if wants_ideogram46 {
        "ideogram46".to_string()
    } else if wants_qwen21 {
        "qwen_21".to_string()
    } else if wants_moss {
        "moss_mix".to_string()
    } else {
        "flux2_klein_9b".to_string()
    };
    let sidecar_reference_images: Vec<String> = if matches!(req.mode, ImageGenerationMode::CharacterSheet) {
        if let Some(ref cs) = req.character_sheet_params {
            let mut refs: Vec<String> = Vec::new();
            if let Some(ref single) = cs.char_ref {
                let s = single.trim();
                if !s.is_empty() && !s.starts_with("data:") {
                    refs.push(s.to_string());
                }
            }
            for r in &cs.char_refs {
                let s = r.trim();
                if !s.is_empty() && !s.starts_with("data:") && !refs.iter().any(|x| x == s) {
                    refs.push(s.to_string());
                }
            }
            refs
        } else {
            req.reference_images
                .iter()
                .filter(|s| !s.trim().is_empty() && !s.trim().starts_with("data:"))
                .cloned()
                .collect()
        }
    } else {
        req.reference_images
            .iter()
            .filter(|s| !s.trim().is_empty() && !s.trim().starts_with("data:"))
            .cloned()
            .collect()
    };
    let sidecar_original_image = req
        .original_image
        .as_ref()
        .map(|s| s.trim().to_string())
        .filter(|s| !s.is_empty() && !s.starts_with("data:"));
    let sidecar_cs_layout = prepped_cs_params.as_ref().map(|cs| match cs.layout {
        crate::character_sheet::LayoutPreset::Basic4 => "basic_4".to_string(),
        crate::character_sheet::LayoutPreset::Standard5 => "standard_5".to_string(),
        crate::character_sheet::LayoutPreset::Head6 => "head_6".to_string(),
        crate::character_sheet::LayoutPreset::Outfit4 => "outfit_4".to_string(),
    });
    let sidecar_cs_clothing = prepped_cs_params.as_ref().map(|cs| match cs.clothing_mode {
        crate::character_sheet::ClothingMode::Clothed => "clothed".to_string(),
        crate::character_sheet::ClothingMode::NoClothing => "no_clothing".to_string(),
    });
    let sidecar_cs_style = prepped_cs_params.as_ref().map(|cs| match cs.style {
        crate::character_sheet::StylePreset::AsReference => "reference".to_string(),
        crate::character_sheet::StylePreset::Photorealism => "photorealism".to_string(),
        crate::character_sheet::StylePreset::Anime => "anime".to_string(),
        crate::character_sheet::StylePreset::ThreeD => "3d".to_string(),
    });
    let sidecar_cs_gender = prepped_cs_params
        .as_ref()
        .and_then(|cs| cs.gender.clone());
    let sidecar_cs_expressions = prepped_cs_params
        .as_ref()
        .map(|cs| cs.expressions_mode);
    let sidecar_cs_soften_body_faces = prepped_cs_params
        .as_ref()
        .map(|cs| cs.soften_body_faces);
    let sidecar_cs_background = prepped_cs_params.as_ref().map(|cs| match cs.background {
        crate::character_sheet::BackgroundPreset::White => "white".to_string(),
        crate::character_sheet::BackgroundPreset::Gray => "gray".to_string(),
    });
    let sidecar_cs_outfit_ref = req
        .character_sheet_params
        .as_ref()
        .filter(|cs| cs.clothing_mode != crate::character_sheet::ClothingMode::NoClothing)
        .and_then(|cs| cs.outfit_ref.clone())
        .map(|s| s.trim().to_string())
        .filter(|s| !s.is_empty() && !s.starts_with("data:"));
    let sidecar_cs_outfit_mode = req
        .character_sheet_params
        .as_ref()
        .filter(|cs| cs.clothing_mode != crate::character_sheet::ClothingMode::NoClothing)
        .and_then(|cs| cs.outfit_ref_mode.clone())
        .filter(|s| !s.trim().is_empty());
    let sidecar_reference_image_modes: Vec<String> = if req
        .reference_image_modes
        .iter()
        .any(|m| !m.trim().is_empty() && m.trim() != "as_is")
    {
        req.reference_image_modes.clone()
    } else {
        Vec::new()
    };

    let image_sidecar = crate::gallery::GenerationSidecarConfig {
        schema_version: 1,
        app_version: env!("CARGO_PKG_VERSION").to_string(),
        created_at: crate::gallery::current_timestamp_iso(),
        generation_time_sec: None,
        filename: String::new(),
        file_path: String::new(),
        asset_type: match asset_type {
            crate::gallery::AssetType::CharacterSheet => "character_sheet".to_string(),
            _ => "image".to_string(),
        },
        mode: Some(image_mode_str.to_string()),
        user_prompt: req.user_prompt.clone().filter(|s| !s.trim().is_empty()),
        prompt_ru: req.prompt_ru.clone().filter(|s| !s.trim().is_empty()),
        prompt_en: if prompt_en.trim().is_empty() { None } else { Some(prompt_en.clone()) },
        negative_prompt: req.negative_prompt.clone().filter(|s| !s.trim().is_empty()),
        model: Some(resolved_model.clone()),
        image_engine: Some(image_engine_label.clone()),
        seed: Some(resolved_seed),
        steps: Some(resolved_steps),
        cfg: Some(req.cfg),
        sampler: Some(req.sampler.clone()),
        scheduler: Some(req.scheduler.clone()),
        nag_strength: req.nag_strength.clone(),
        width: effective_width,
        height: effective_height,
        draft_mode: req.draft_mode,
        hires_fix: Some(req.hires_fix),
        hires_upscale_mode: req.hires_upscale_mode.clone(),
        loras: sidecar_loras,
        reference_images: sidecar_reference_images,
        reference_image_modes: sidecar_reference_image_modes,
        mask_image: req.mask_image.clone().map(|_| "<mask_data_url>".to_string()),
        original_image: sidecar_original_image,
        denoise: effective_denoise,
        character_sheet_layout: sidecar_cs_layout,
        character_sheet_clothing_mode: sidecar_cs_clothing,
        character_sheet_style: sidecar_cs_style,
        character_sheet_gender: sidecar_cs_gender,
        character_sheet_expressions_mode: sidecar_cs_expressions,
        character_sheet_soften_body_faces: sidecar_cs_soften_body_faces,
        character_sheet_background: sidecar_cs_background,
        character_sheet_outfit_ref: sidecar_cs_outfit_ref,
        character_sheet_outfit_mode: sidecar_cs_outfit_mode,
        transparent_bg: if effective_transparent_bg { Some(true) } else { None },
        ..Default::default()
    };

    let mut meta = crate::comfy_client::GenerationMetadata {
        prompt_ru: req.prompt_ru.clone().filter(|s| !s.trim().is_empty()),
        prompt_en: if prompt_en.trim().is_empty() { None } else { Some(prompt_en) },
        loras,
        seed: Some(resolved_seed),
        asset_type: Some(asset_type),
        duration: None,
        width: Some(effective_width),
        height: Some(effective_height),
        engine: Some(image_engine_label),
        sidecar: Some(image_sidecar),
        apply_watermark: req.apply_watermark,
        transparent_bg: effective_transparent_bg,
        ..Default::default()
    };

    let client_id = uuid::Uuid::new_v4().to_string();
    let job_id = format!("job_{}", &client_id[..8]);

    let ws_path = std::path::Path::new(&req.workspace_path);
    let output_dir = crate::gallery::images_output_dir(ws_path);
    if !output_dir.exists() {
        let _ = std::fs::create_dir_all(&output_dir);
    }

    // 3. Ensure ComfyUI process is started and listening on 127.0.0.1:8188 before uploading inputs
    if let Err(e) = state.comfy.ensure_started(&req.workspace_path, &state.processes, app.clone()).await {
        return Err(format!("Не удалось запустить ComfyUI: {e}"));
    }
    let img_engine_key = if wants_ideogram46 {
        "ideogram46"
    } else if wants_qwen21 {
        "qwen_21"
    } else if wants_moss {
        "moss_pm"
    } else {
        "flux_klein"
    };
    crate::comfy_client::free_comfy_if_engine_switched(&app, img_engine_key).await;

    if wants_ideogram46 {
        crate::comfy::ensure_ideogram46_nodes_available("http://127.0.0.1:8188").await?;
    }
    if wants_qwen21 {
        crate::comfy::ensure_qwen21_nodes_available("http://127.0.0.1:8188").await?;
    }

    let client = ComfyClient::new(None);

    // 4. Upload data: URIs and local files to ComfyUI input/ and build unified workflow graph
    let mut graph = match req.mode {
        ImageGenerationMode::Txt2img => build_txt2img_workflow_with_models(
            &Txt2ImgParams { common },
            &resolved_model,
            &resolved_clip,
            &resolved_vae,
        ),
        ImageGenerationMode::Ref2img => {
            let max_refs = if wants_qwen21 {
                10
            } else if wants_ideogram46 {
                5
            } else {
                4
            };
            let mut resolved_refs = Vec::with_capacity(req.reference_images.len().min(max_refs));
            let mut any_keep_bg = false;
            for (idx, item) in req.reference_images.iter().take(max_refs).enumerate() {
                let slot_mode = req
                    .reference_image_modes
                    .get(idx)
                    .map(String::as_str)
                    .unwrap_or("as_is");
                let (uploaded, keep_bg) = if wants_moss {
                    if slot_mode.eq_ignore_ascii_case("clothes_only") {
                        let (prepped, applied) = preprocess_slot_source_if_needed(
                            &req.workspace_path,
                            item,
                            "clothes_only",
                            &state.human_parser,
                            &state.processes,
                        )
                        .await;
                        if applied {
                            // Bypass RFB-320 face crop for isolated clothes tight-crop
                            (resolve_comfy_image_input(&client, &prepped).await?, false)
                        } else {
                            resolve_moss_snapref_image_input(&client, ws_root, item).await?
                        }
                    } else {
                        // For "as_is" and "remove_bg" in MOSS, keep native SnapRef isnetis matting
                        resolve_moss_snapref_image_input(&client, ws_root, item).await?
                    }
                } else {
                    let (prepped, _) = preprocess_slot_source_if_needed(
                        &req.workspace_path,
                        item,
                        slot_mode,
                        &state.human_parser,
                        &state.processes,
                    )
                    .await;
                    (resolve_comfy_image_input(&client, &prepped).await?, false)
                };
                if !uploaded.is_empty() {
                    resolved_refs.push(uploaded);
                    if keep_bg {
                        any_keep_bg = true;
                    }
                }
            }
            // Release human parser VRAM before ComfyUI diffusion starts
            state.human_parser.release_vram(&state.processes, false);
            let ref_params = Ref2ImgParams {
                common,
                reference_images: resolved_refs,
                denoise: req.denoise.unwrap_or(0.70),
            };
            if wants_moss {
                build_moss_ref2img_workflow_with_bg(
                    &ref_params,
                    &resolved_model,
                    &resolved_clip,
                    &resolved_vae,
                    if any_keep_bg { "keep" } else { "auto" },
                )
            } else {
                build_ref2img_workflow_with_models(
                    &ref_params,
                    &resolved_model,
                    &resolved_clip,
                    &resolved_vae,
                )
            }
        }
        ImageGenerationMode::Inpaint => {
            let raw_orig = req.original_image.as_deref().unwrap_or_default();
            let resolved_orig = resolve_comfy_image_input(&client, raw_orig).await?;
            let bubble_mode = crate::comic_bubbles::BubbleTextMode::from_opt_str(
                req.edit_text_mode.as_deref(),
            );
            if bubble_mode != crate::comic_bubbles::BubbleTextMode::Off && !resolved_orig.is_empty()
            {
                let comfy_input_file = ws_path
                    .join("comfyui")
                    .join("ComfyUI")
                    .join("input")
                    .join(&resolved_orig);
                if comfy_input_file.is_file() {
                    meta.edit_bubble_source_path =
                        Some(comfy_input_file.to_string_lossy().to_string());
                    meta.edit_bubble_text_mode = req.edit_text_mode.clone();
                }
            }
            let resolved_mask = match req.mask_image.as_deref() {
                Some(m) if !m.trim().is_empty() => {
                    let up = resolve_comfy_image_input(&client, m).await?;
                    if up.is_empty() { None } else { Some(up) }
                }
                _ => None,
            };
            let max_extra_refs = if wants_qwen21 { 9 } else { 3 };
            let mut resolved_refs = Vec::with_capacity(req.reference_images.len().min(max_extra_refs));
            for (idx, item) in req.reference_images.iter().take(max_extra_refs).enumerate() {
                let slot_mode = req
                    .reference_image_modes
                    .get(idx)
                    .map(String::as_str)
                    .unwrap_or("as_is");
                let (prepped, _) = preprocess_slot_source_if_needed(
                    &req.workspace_path,
                    item,
                    slot_mode,
                    &state.human_parser,
                    &state.processes,
                )
                .await;
                let up = resolve_comfy_image_input(&client, &prepped).await?;
                if !up.is_empty() {
                    resolved_refs.push(up);
                }
            }
            state.human_parser.release_vram(&state.processes, false);
            let comic_panels = if resolved_mask.is_none()
                && effective_outpaint_pad.is_none()
                && req.edit_text_mode.is_some()
                && !resolved_orig.is_empty()
            {
                let comfy_input_file = ws_path
                    .join("comfyui")
                    .join("ComfyUI")
                    .join("input")
                    .join(&resolved_orig);
                let detected = crate::comic_bubbles::detect_comic_panels_from_path(&comfy_input_file);
                if detected.len() >= 2 {
                    crate::logger::AppLogger::info(
                        "comfy",
                        &format!(
                            "Авто-нарезка комикса: найдено {} панелей — каждая панель будет обработана отдельно с сохранением исходных рамок.",
                            detected.len()
                        ),
                    );
                }
                detected
            } else {
                Vec::new()
            };
            let mut common = common;
            // P0.1: Avoid seed collision with source image in Edit/Inpaint (`edit_plan.py:noise_seed`)
            if !resolved_orig.is_empty() {
                let comfy_input_file = ws_path
                    .join("comfyui")
                    .join("ComfyUI")
                    .join("input")
                    .join(&resolved_orig);
                if let Ok(orig_bytes) = std::fs::read(&comfy_input_file) {
                    common.seed = crate::workflows_image::derive_edit_noise_seed(common.seed, &orig_bytes);
                }
            }
            if comic_panels.len() >= 2 {
                // In multi-panel comic mode, feeding a page-wide VLM prompt (mentioning characters,
                // bikinis, hats, rocks, etc. from OTHER panels) causes cross-panel hallucination
                // (e.g. drawing a woman on an empty ocean panel or adding a hat/rocks to a sky panel).
                // Use a strictly panel-agnostic photorealism prompt so each panel faithfully converts
                // ONLY what is visually present in that panel.
                let trigger = if wants_qwen21 {
                    "transform the image to realistic photograph,"
                } else {
                    "A2R,"
                };
                let text_clause = match req
                    .edit_text_mode
                    .as_deref()
                    .map(str::trim)
                    .map(str::to_ascii_lowercase)
                    .as_deref()
                {
                    Some("preserve") | Some("clear_bubbles") | Some("remove_all_and_bubbles") => {
                        "Completely erase and remove ALL speech bubbles, thought clouds, floating red/colored comic sound effect letters (onomatopoeia), captions, watermarks, and any text, seamlessly reconstructing clean natural background behind them."
                    }
                    Some("remove_all_text") => {
                        "Completely erase and remove ALL visible text, letters, floating red/colored comic sound effects (onomatopoeia), watermarks, and signatures everywhere, seamlessly reconstructing clean natural background."
                    }
                    _ => "Keep any visible text clean and minimal.",
                };
                common.prompt = format!(
                    "{trigger} Convert this single drawn comic panel into a candid real-life 35mm DSLR photograph. \
{text_clause} \
Keep the exact pixel-for-pixel composition, framing, subjects, poses, hands, facial expression, background, and every object strictly unchanged — do NOT add or remove any person, headwear, hat, rock, island, or background element that is not in this panel; if the background is plain sky, keep it plain sky. \
Replace all 2D rendering with authentic real-world physics: natural human skin with pores and subtle imperfections, individual realistic hair strands, real fabric and authentic natural surface textures matching the source, natural sunlight matching the original shadows, subtle film grain. \
Zero 2D lineart, zero black ink outlines, zero cel shading, zero cartoon or CGI look."
                );
            }
            let inpaint_denoise = if effective_outpaint_pad.is_some() {
                1.0
            } else {
                req.denoise.unwrap_or(0.75)
            };
            let mut ideogram_outpaint_mode = false;
            let mut ideogram_outpaint_lora_rel: Option<String> = None;
            let mut ideogram_snapback_reference: Option<String> = None;
            let mut ideogram_mask_as_rgb = false;
            let mut ideogram_box_feather: Option<f32> = None;
            let mut effective_resolved_orig = resolved_orig.clone();
            let mut effective_resolved_mask = resolved_mask;
            let mut decensor_crop: Option<crate::workflows_image::DecensorCropRect> = None;

            if wants_ideogram46 {
                let comfy_input_file = ws_path
                    .join("comfyui")
                    .join("ComfyUI")
                    .join("input")
                    .join(&resolved_orig);
                let outpaint_cfg = req.ideogram_outpaint.as_ref().filter(|c| {
                    c.pad_left > 0
                        || c.pad_right > 0
                        || c.pad_top > 0
                        || c.pad_bottom > 0
                        || c.rotate_deg.abs() > 0.01
                });
                let edit_boxes = req
                    .ideogram_edit_boxes
                    .as_deref()
                    .filter(|b| !b.is_empty());
                let valid_text_boxes: Vec<crate::prompt_agent::IdeogramTextBox> = req
                    .ideogram_edit_text_boxes
                    .as_deref()
                    .map(|items| {
                        items
                            .iter()
                            .filter(|b| {
                                b.action
                                    .as_deref()
                                    .map(|a| a.trim().eq_ignore_ascii_case("remove"))
                                    .unwrap_or(false)
                                    || !b.text.trim().is_empty()
                            })
                            .take(4)
                            .cloned()
                            .collect()
                    })
                    .unwrap_or_default();

                if let Some(cfg) = outpaint_cfg {
                    let outpaint_lora_disk = ws_path
                        .join("loras")
                        .join("ideogram46_loras")
                        .join(crate::workflows_image::IDEOGRAM46_OUTPAINT_LORA);
                    if !outpaint_lora_disk.is_file() {
                        return Err(
                            "Для режима «Дорисовка / Поворот (Outpaint)» требуется системная LoRA ideogram-4.6-dev-outpaint.safetensors (~212 МБ). Нажмите «Скачать Outpaint LoRA» в панели Outpaint."
                                .to_string(),
                        );
                    }
                    let src_bytes = std::fs::read(&comfy_input_file).map_err(|e| {
                        format!("Не удалось прочитать исходник для Outpaint: {e}")
                    })?;
                    let (padded_png, mask_png, out_w, out_h) =
                        crate::workflows_image::prepare_ideogram_outpaint_canvas_and_mask(
                            &src_bytes, cfg,
                        )?;
                    let ts = uuid::Uuid::new_v4().simple();
                    let padded_name = format!("xaxix_ideo_outpaint_canvas_{ts}.png");
                    let mask_name = format!("xaxix_ideo_outpaint_mask_{ts}.png");
                    let up_canvas = client
                        .upload_image(&padded_name, padded_png, Some("image/png"), None)
                        .await
                        .map_err(|e| format!("Не удалось загрузить Outpaint-холст в ComfyUI: {e}"))?;
                    let up_mask = client
                        .upload_image(&mask_name, mask_png, Some("image/png"), None)
                        .await
                        .map_err(|e| format!("Не удалось загрузить Outpaint-маску в ComfyUI: {e}"))?;
                    effective_resolved_orig = up_canvas.name;
                    effective_resolved_mask = Some(up_mask.name);
                    common.width = out_w;
                    common.height = out_h;
                    ideogram_outpaint_mode = true;
                    ideogram_outpaint_lora_rel =
                        Some(crate::workflows_image::IDEOGRAM46_OUTPAINT_LORA_REL.to_string());
                    ideogram_mask_as_rgb = true;
                } else if let Some(boxes) = edit_boxes {
                    let src_bytes = std::fs::read(&comfy_input_file).map_err(|e| {
                        format!("Не удалось прочитать исходник для Edit in a Box: {e}")
                    })?;
                    let (marked_png, mask_png) =
                        crate::workflows_image::prepare_ideogram_edit_boxes(&src_bytes, boxes)?;
                    let ts = uuid::Uuid::new_v4().simple();
                    let marked_name = format!("xaxix_ideo_box_ref_{ts}.png");
                    let mask_name = format!("xaxix_ideo_box_mask_{ts}.png");
                    let up_marked = client
                        .upload_image(&marked_name, marked_png, Some("image/png"), None)
                        .await
                        .map_err(|e| format!("Не удалось загрузить marked-исходник в ComfyUI: {e}"))?;
                    let up_mask = client
                        .upload_image(&mask_name, mask_png, Some("image/png"), None)
                        .await
                        .map_err(|e| format!("Не удалось загрузить box-маску в ComfyUI: {e}"))?;
                    ideogram_snapback_reference = Some(resolved_orig.clone());
                    effective_resolved_orig = up_marked.name;
                    effective_resolved_mask = Some(up_mask.name);
                    ideogram_mask_as_rgb = true;
                    let box_directive = "Edit ONLY inside the red-outlined box(es), removing the red box outline completely and blending seamlessly with the surrounding untouched image.";
                    if !common
                        .prompt
                        .to_ascii_lowercase()
                        .contains("red-outlined box")
                    {
                        common.prompt = if common.prompt.trim().is_empty() {
                            box_directive.to_string()
                        } else {
                            format!("{} {box_directive}", common.prompt.trim())
                        };
                    }
                } else if !valid_text_boxes.is_empty() {
                    let src_bytes = std::fs::read(&comfy_input_file).map_err(|e| {
                        format!("Не удалось прочитать исходник для текста на фото: {e}")
                    })?;
                    let has_glow_effect = valid_text_boxes.iter().any(|b| {
                        matches!(
                            b.effect.as_deref(),
                            Some("neon_glow" | "shadow" | "3d")
                        )
                    });
                    let norm_boxes: Vec<crate::workflows_image::IdeogramNormalizedBox> =
                        valid_text_boxes
                            .iter()
                            .map(|b| crate::workflows_image::IdeogramNormalizedBox {
                                x: b.x,
                                y: b.y,
                                w: b.w,
                                h: b.h,
                            })
                            .collect();
                    let (marked_png, mask_png) =
                        crate::workflows_image::prepare_ideogram_edit_boxes_ex(
                            &src_bytes,
                            &norm_boxes,
                            true,
                            has_glow_effect,
                        )?;
                    let ts = uuid::Uuid::new_v4().simple();
                    let marked_name = format!("xaxix_ideo_textbox_ref_{ts}.png");
                    let mask_name = format!("xaxix_ideo_textbox_mask_{ts}.png");
                    let up_marked = client
                        .upload_image(&marked_name, marked_png, Some("image/png"), None)
                        .await
                        .map_err(|e| {
                            format!("Не удалось загрузить размеченный исходник в ComfyUI: {e}")
                        })?;
                    let up_mask = client
                        .upload_image(&mask_name, mask_png, Some("image/png"), None)
                        .await
                        .map_err(|e| {
                            format!("Не удалось загрузить маску текста в ComfyUI: {e}")
                        })?;
                    ideogram_snapback_reference = Some(resolved_orig.clone());
                    effective_resolved_orig = up_marked.name;
                    effective_resolved_mask = Some(up_mask.name);
                    ideogram_mask_as_rgb = true;
                    ideogram_box_feather = Some(if has_glow_effect { 28.0 } else { 20.0 });
                    if !common.prompt.to_ascii_lowercase().contains("outlined box") {
                        let text_dir =
                            crate::prompt_agent::format_ideogram_edit_text_boxes_directive(
                                &valid_text_boxes,
                                false,
                            );
                        if !text_dir.is_empty() {
                            common.prompt = if common.prompt.trim().is_empty() {
                                text_dir.trim().to_string()
                            } else {
                                format!("{}\n{}", common.prompt.trim(), text_dir.trim())
                            };
                        }
                    }
                } else if let Some(ref mask_name) = effective_resolved_mask.clone() {
                    let comfy_input_dir = ws_path
                        .join("comfyui")
                        .join("ComfyUI")
                        .join("input");
                    let comfy_input_file = comfy_input_dir.join(&resolved_orig);
                    let mask_file = comfy_input_dir.join(mask_name);
                    if let (Ok(src_bytes), Ok(mask_bytes)) =
                        (std::fs::read(&comfy_input_file), std::fs::read(&mask_file))
                    {
                        let marked_png =
                            crate::workflows_image::prepare_ideogram_brush_mask_highlight(
                                &src_bytes,
                                &mask_bytes,
                            )?;
                        let ts = uuid::Uuid::new_v4().simple();
                        let marked_name = format!("xaxix_ideo_brush_ref_{ts}.png");
                        let up_marked = client
                            .upload_image(&marked_name, marked_png, Some("image/png"), None)
                            .await
                            .map_err(|e| {
                                format!(
                                    "Не удалось загрузить исходник с контуром маски в ComfyUI: {e}"
                                )
                            })?;
                        ideogram_snapback_reference = Some(resolved_orig.clone());
                        effective_resolved_orig = up_marked.name;
                        ideogram_box_feather = Some(24.0);
                        let brush_directive = "Edit ONLY inside the red-outlined area, removing the red outline completely and keeping everything outside the red outline completely unchanged.";
                        if !common
                            .prompt
                            .to_ascii_lowercase()
                            .contains("red-outlined")
                        {
                            common.prompt = if common.prompt.trim().is_empty() {
                                brush_directive.to_string()
                            } else {
                                format!("{} {brush_directive}", common.prompt.trim())
                            };
                        }
                    }
                }
            } else if wants_qwen21
                && effective_outpaint_pad
                    .as_ref()
                    .map(|p| !p.has_padding())
                    .unwrap_or(true)
                && comic_panels.is_empty()
            {
                if let Some(ref mask_name) = effective_resolved_mask.clone() {
                    let comfy_input_dir = ws_path
                        .join("comfyui")
                        .join("ComfyUI")
                        .join("input");
                    let comfy_input_file = comfy_input_dir.join(&resolved_orig);
                    let mask_file = comfy_input_dir.join(mask_name);
                    let is_decensor = req.edit_preset.as_deref() == Some("decensor");
                    if is_decensor {
                        if let Ok(mask_bytes) = std::fs::read(&mask_file) {
                            if let Ok(mask_img) = image::load_from_memory(&mask_bytes) {
                                let mask_gray = mask_img.to_luma8();
                                if let Ok(Some((cx, cy, cw, ch, crop_mask_png))) =
                                    crate::workflows_image::compute_decensor_crop_and_mask(&mask_gray)
                                {
                                    let ts = uuid::Uuid::new_v4().simple();
                                    let cname = format!("xaxix_qwen_decensor_mask_{ts}.png");
                                    if let Ok(up) = client
                                        .upload_image(&cname, crop_mask_png, Some("image/png"), None)
                                        .await
                                    {
                                        crate::logger::AppLogger::info(
                                            "comfy",
                                            &format!(
                                                "Decensor (Qwen 2.1): локальный crop-and-paste ({cw}x{ch} @ {cx},{cy}) с 100% сохранением оригинала."
                                            ),
                                        );
                                        decensor_crop = Some(crate::workflows_image::DecensorCropRect {
                                            x: cx,
                                            y: cy,
                                            width: cw,
                                            height: ch,
                                            mask_image: up.name,
                                        });
                                    }
                                }
                            }
                        }
                    } else if let (Ok(src_bytes), Ok(mask_bytes)) =
                        (std::fs::read(&comfy_input_file), std::fs::read(&mask_file))
                    {
                        let marked_png =
                            crate::workflows_image::prepare_ideogram_brush_mask_highlight(
                                &src_bytes,
                                &mask_bytes,
                            )?;
                        let ts = uuid::Uuid::new_v4().simple();
                        let marked_name = format!("xaxix_qwen_brush_ref_{ts}.png");
                        let up_marked = client
                            .upload_image(&marked_name, marked_png, Some("image/png"), None)
                            .await
                            .map_err(|e| {
                                format!(
                                    "Не удалось загрузить исходник с контуром маски в ComfyUI: {e}"
                                )
                            })?;
                        ideogram_snapback_reference = Some(resolved_orig.clone());
                        effective_resolved_orig = up_marked.name;
                        let brush_directive = "Edit ONLY inside the red-outlined area, removing the red outline completely and keeping everything outside the red outline completely unchanged.";
                        if !common
                            .prompt
                            .to_ascii_lowercase()
                            .contains("red-outlined")
                        {
                            common.prompt = if common.prompt.trim().is_empty() {
                                brush_directive.to_string()
                            } else {
                                format!("{} {brush_directive}", common.prompt.trim())
                            };
                        }
                    }
                }
            }

            let mut effective_ideogram_snapback = req.ideogram_snapback;
            if wants_ideogram46 && req.edit_preset.as_deref() == Some("ideogram_restore_4mp") {
                effective_ideogram_snapback = Some(false);
                let restore_path = crate::loras::resolve_lora_comfy_path(
                    ws_root.to_string_lossy().as_ref(),
                    crate::workflows_image::IDEOGRAM46_RESTORE_LORA,
                );
                let restore_disk = ws_path.join("loras").join(restore_path.replace('\\', "/"));
                if !restore_disk.is_file() {
                    return Err(
                        "Для пресета «Реставрация 4 МП (Ideogram 4.6)» сначала скачайте LoRA ID4.6_Up_lora.safetensors (~95 МБ) из каталога LoRA или по кнопке в пресете."
                            .to_string(),
                    );
                }
                if !common.selected_loras.iter().any(|l| {
                    l.name
                        .to_ascii_lowercase()
                        .contains("id4.6_up_lora")
                }) {
                    common.selected_loras.push(crate::workflows_image::LoraSlot {
                        on: true,
                        name: restore_path,
                        weight: 1.0,
                    });
                }
            }

            let inpaint_params = InpaintParams {
                common,
                original_image: effective_resolved_orig,
                mask_image: effective_resolved_mask,
                denoise: inpaint_denoise,
                reference_images: resolved_refs,
                outpaint_pad: effective_outpaint_pad,
                edit_preset: req.edit_preset.clone(),
                comic_panels,
                decensor_crop,
                ideogram_snapback: effective_ideogram_snapback,
                ideogram_outpaint_mode,
                ideogram_outpaint_lora_rel,
                ideogram_snapback_reference,
                ideogram_mask_as_rgb,
                ideogram_box_feather,
            };
            build_inpaint_workflow_with_models(
                &inpaint_params,
                &resolved_model,
                &resolved_clip,
                &resolved_vae,
            )
        }
        ImageGenerationMode::CharacterSheet => {
            if let Some(mut cs_params) = prepped_cs_params.take() {
                let mut any_keep_bg = false;
                if let Some(ref cr) = cs_params.char_ref {
                    let (up, keep_bg) = if wants_moss {
                        resolve_moss_snapref_image_input(&client, ws_root, cr).await?
                    } else {
                        (resolve_comfy_image_input(&client, cr).await?, false)
                    };
                    if keep_bg {
                        any_keep_bg = true;
                    }
                    cs_params.char_ref = if up.is_empty() { None } else { Some(up) };
                }
                let mut uploaded_char_refs: Vec<String> = Vec::new();
                for extra_cr in &cs_params.char_refs {
                    if !extra_cr.trim().is_empty() {
                        let (up, keep_bg) = if wants_moss {
                            resolve_moss_snapref_image_input(&client, ws_root, extra_cr).await?
                        } else {
                            (resolve_comfy_image_input(&client, extra_cr).await?, false)
                        };
                        if !up.is_empty() {
                            uploaded_char_refs.push(up);
                            if keep_bg {
                                any_keep_bg = true;
                            }
                        }
                    }
                }
                cs_params.char_refs = uploaded_char_refs;
                if cs_params.clothing_mode != crate::character_sheet::ClothingMode::NoClothing {
                    if let Some(ref orr) = cs_params.outfit_ref {
                        let up = resolve_comfy_image_input(&client, orr).await?;
                        cs_params.outfit_ref = if up.is_empty() { None } else { Some(up) };
                    }
                } else {
                    cs_params.outfit_ref = None;
                }
                if !cs_params.prompt.trim().is_empty() {
                    cs_params.prompt = translate_ru_to_en_if_needed(&cs_params.prompt).await;
                }
                let mut refs = crate::character_sheet::collect_char_refs(&cs_params);
                if cs_params.clothing_mode != crate::character_sheet::ClothingMode::NoClothing {
                    if let Some(ref orr) = cs_params.outfit_ref {
                        if !orr.trim().is_empty() && !refs.iter().any(|x| x == orr) {
                            refs.push(orr.clone());
                        }
                    }
                }
                let cs_out = if wants_ideogram46 {
                    crate::character_sheet::build_ideogram46_frame_by_frame_character_sheet_workflow_v2(
                        &cs_params,
                        &common,
                        &resolved_model,
                        &resolved_clip,
                        &resolved_vae,
                        &refs,
                    )
                } else if wants_qwen21 {
                    crate::character_sheet::build_qwen21_frame_by_frame_character_sheet_workflow_v2(
                        &cs_params,
                        &common,
                        &resolved_model,
                        &resolved_clip,
                        &resolved_vae,
                        &refs,
                    )
                } else if wants_moss {
                    crate::character_sheet::build_moss_frame_by_frame_character_sheet_workflow_with_bg_v2(
                        &cs_params,
                        &common,
                        &resolved_model,
                        &resolved_clip,
                        &refs,
                        if any_keep_bg { "keep" } else { "auto" },
                    )
                } else {
                    crate::character_sheet::build_frame_by_frame_character_sheet_workflow_v2(
                        &cs_params,
                        &common,
                        &resolved_model,
                        &resolved_clip,
                        &refs,
                    )
                };

                let clothed =
                    cs_params.clothing_mode != crate::character_sheet::ClothingMode::NoClothing;
                let dna_summary = cs_params
                    .character_dna
                    .as_ref()
                    .map(|d| d.summary_en(clothed))
                    .filter(|s| !s.trim().is_empty());

                let active_cs_lora_names: Vec<String> = cs_out
                    .effective_loras
                    .iter()
                    .filter(|l| l.on)
                    .map(|l| l.name.clone())
                    .collect();
                let active_cs_sidecar_loras: Vec<crate::gallery::SidecarLoraEntry> = cs_out
                    .effective_loras
                    .iter()
                    .filter(|l| l.on)
                    .map(|l| crate::gallery::SidecarLoraEntry {
                        filename: l.name.clone(),
                        weight: l.weight,
                    })
                    .collect();

                meta.expected_panels = cs_out.expected_panels;
                meta.soften_body_faces = cs_params.soften_body_faces;
                meta.body_face_blur_rects = cs_out.body_face_blur_rects;
                meta.panel_node_labels = cs_out.panel_node_labels;
                meta.width = Some(cs_out.sheet_width);
                meta.height = Some(cs_out.sheet_height);
                meta.loras = active_cs_lora_names;
                if meta.prompt_en.is_none() {
                    if let Some(ref summary) = dna_summary {
                        meta.prompt_en = Some(summary.clone());
                    }
                }
                if let Some(ref mut sc) = meta.sidecar {
                    sc.width = cs_out.sheet_width;
                    sc.height = cs_out.sheet_height;
                    sc.loras = active_cs_sidecar_loras;
                    sc.character_sheet_soften_body_faces = Some(cs_params.soften_body_faces);
                    sc.character_sheet_vram_tier = Some(cs_out.vram_tier);
                    if !clothed {
                        sc.character_sheet_outfit_ref = None;
                    }
                    if cs_params.gender.is_some() {
                        sc.character_sheet_gender = cs_params.gender.clone();
                    }
                    if sc.prompt_en.is_none() {
                        if let Some(summary) = dna_summary {
                            sc.prompt_en = Some(summary);
                        }
                    }
                }

                cs_out.graph
            } else {
                build_txt2img_workflow_with_models(
                    &Txt2ImgParams { common },
                    &resolved_model,
                    &resolved_clip,
                    &resolved_vae,
                )
            }
        }
    };

    if req.hires_fix && !matches!(req.mode, ImageGenerationMode::CharacterSheet) {
        let (resolved_upscaler, resolved_seedvr2_unet) = resolve_upscaler_models(
            ws_root,
            &preset.seedvr2_unet,
            req.hires_upscale_mode.as_deref() == Some("seedvr2"),
        );

        crate::workflows_image::apply_upscale_options_to_workflow(
            &mut graph,
            true,
            req.hires_upscale_mode.as_deref(),
            Some(&resolved_upscaler),
            resolved_seedvr2_unet.as_deref(),
            hires_max_long_side,
            effective_width,
            effective_height,
            resolved_seed,
            if wants_qwen21 { "XAXiX_Qwen21" } else if wants_moss { "XAXiX_MossMix" } else { "XAXiX_Klein9B" },
        );
    }

    let mut graph = graph;
    crate::loras::resolve_workflow_lora_paths(&req.workspace_path, &mut graph);
    if req.apply_watermark {
        let tag: String = client_id.chars().take(6).collect();
        crate::watermark::tag_workflow_save_nodes_for_watermark(&mut graph, &tag);
    }

    match client.queue_prompt(&client_id, graph).await {
        Ok(prompt_res) => {
            crate::comfy_client::spawn_comfy_ws_listener(
                app,
                client,
                client_id,
                job_id.clone(),
                prompt_res.prompt_id,
                Some(output_dir),
                Some(meta),
                if matches!(req.mode, ImageGenerationMode::Inpaint) {
                    crate::comfy_client::ComfyJobKind::ImageEdit
                } else {
                    crate::comfy_client::ComfyJobKind::ImageGen
                },
            );
        }
        Err(e) => {
            if cfg!(test) || std::env::var("XAXIX_MOCK_COMFY").is_ok() {
                eprintln!("[ComfyClient] queue_prompt failed ({e}), starting mock generation for testing");
                crate::comfy_client::run_mock_generation(
                    app,
                    job_id.clone(),
                    format!("mock_{}", &client_id[..8]),
                    output_dir,
                    req.hires_fix,
                    Some(meta),
                );
            } else {
                return Err(format!("Ошибка отправки задания в ComfyUI: {e}"));
            }
        }
    }

    Ok(job_id)
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct UpscaleImageRequest {
    pub workspace_path: String,
    pub source_path: String,
    /// 2 or 4
    pub scale_factor: u32,
    /// "nomos" or "seedvr2"
    pub method: String,
}

pub static GENERATION_CANCEL_EPOCH: std::sync::atomic::AtomicU64 =
    std::sync::atomic::AtomicU64::new(0);

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct RefineImageDetailsRequest {
    pub workspace_path: String,
    pub source_path: String,
}

fn resolve_refine_engine_and_models(
    ws_root: &std::path::Path,
    preset: &crate::hardware::HardwarePreset,
    preferred_engine: Option<&str>,
) -> Result<(String, String, String, String, String, u32), String> {
    let model_exists = |name: &str| -> bool {
        !name.trim().is_empty()
            && ws_root
                .join("models")
                .join("diffusion_models")
                .join(name)
                .is_file()
    };

    let qwen_unet = [preset.qwen21_unet.as_str(), QWEN21_UNET]
        .iter()
        .find(|m| model_exists(m))
        .map(|s| (*s).to_string());
    let klein_unet = [
        preset.flux2_unet.as_str(),
        FLUX2_KLEIN_UNET,
        "flux-2-klein-9b-Q6_K.gguf",
        "flux-2-klein-9b-Q4_K_M.gguf",
    ]
    .iter()
    .find(|m| model_exists(m))
    .map(|s| (*s).to_string());
    let moss_unet = [MOSS_PORNMASTER_UNET]
        .iter()
        .find(|m| model_exists(m))
        .map(|s| (*s).to_string());

    let pref = normalize_legacy_image_engine(preferred_engine.unwrap_or(""))
        .to_ascii_lowercase();

    let chosen = if pref.contains("qwen") && qwen_unet.is_some() {
        "qwen_21"
    } else if pref.contains("moss") && moss_unet.is_some() {
        "moss_mix"
    } else if (pref.contains("klein") || pref.contains("flux")) && klein_unet.is_some() {
        "flux2_klein_9b"
    } else if qwen_unet.is_some() {
        "qwen_21"
    } else if klein_unet.is_some() {
        "flux2_klein_9b"
    } else if moss_unet.is_some() {
        "moss_mix"
    } else {
        return Err(
            "Не найдена ни одна установленная модель изображений (Qwen Image 2.1 / FLUX Klein 9B / MOSS PM). Установите модель в Мастере установки."
                .to_string(),
        );
    };

    let clip_dir = ws_root.join("models").join("clip");
    let vae_dir = ws_root.join("models").join("vae");

    match chosen {
        "qwen_21" => {
            let unet = qwen_unet.unwrap_or_else(|| QWEN21_UNET.to_string());
            let clip = [
                preset.qwen21_clip.as_str(),
                QWEN21_CLIP_INT8,
                QWEN21_CLIP_W4A8,
                "qwen3vl_8b_fp8_heretic.safetensors",
            ]
            .iter()
            .find(|c| clip_dir.join(c).is_file())
            .map(|s| (*s).to_string())
            .unwrap_or_else(|| preset.qwen21_clip.clone());
            let vae = if vae_dir.join(&preset.qwen21_vae).is_file() {
                preset.qwen21_vae.clone()
            } else {
                QWEN21_VAE.to_string()
            };
            Ok(("qwen_21".to_string(), "Qwen Image 2.1".to_string(), unet, clip, vae, 32))
        }
        "moss_mix" => {
            let unet = moss_unet.unwrap_or_else(|| MOSS_PORNMASTER_UNET.to_string());
            let clip = [
                MOSS_CLIP_UNCENSORED,
                "qwen3.5_9b_int8_convrot.safetensors",
                "qwen3.5_9b_w4a8_gptq.safetensors",
                "qwen3.5_9b_bf16.safetensors",
            ]
            .iter()
            .find(|c| clip_dir.join(c).is_file())
            .map(|s| (*s).to_string())
            .unwrap_or_else(|| MOSS_CLIP_UNCENSORED.to_string());
            let vae = if vae_dir.join(&preset.flux2_vae).is_file() {
                preset.flux2_vae.clone()
            } else {
                FLUX2_KLEIN_VAE.to_string()
            };
            Ok(("moss_mix".to_string(), "MOSS PM".to_string(), unet, clip, vae, 64))
        }
        _ => {
            let unet = klein_unet.unwrap_or_else(|| FLUX2_KLEIN_UNET.to_string());
            let clip = if clip_dir.join(&preset.flux2_clip).is_file() {
                preset.flux2_clip.clone()
            } else {
                FLUX2_KLEIN_CLIP.to_string()
            };
            let vae = if vae_dir.join(&preset.flux2_vae).is_file() {
                preset.flux2_vae.clone()
            } else {
                FLUX2_KLEIN_VAE.to_string()
            };
            Ok(("flux2_klein_9b".to_string(), "FLUX Klein 9B".to_string(), unet, clip, vae, 64))
        }
    }
}

/// 1-click Auto Detail Refiner: detects faces via built-in `fashn-human-parser` (BFS connected components),
/// runs high-res low-denoise img2img per face crop with seamless feathered + border-color-matched stitching
/// back into the original 1:1 image (or gentle full-frame fallback if no faces are found).
#[tauri::command]
pub async fn refine_image_details(
    req: RefineImageDetailsRequest,
    state: State<'_, AppState>,
    app: AppHandle,
) -> Result<String, String> {
    let clean_source = normalize_comfy_local_path(req.source_path.trim()).to_string();
    let src_path = std::path::PathBuf::from(&clean_source);
    if !src_path.is_file() {
        return Err(format!("Исходный файл не найден: {clean_source}"));
    }

    let ws_path_str = req.workspace_path.clone();
    let ws_root = std::path::PathBuf::from(&ws_path_str);
    let hw_specs = crate::hardware::detect_hardware();
    let prev_sidecar = crate::gallery::read_generation_sidecar(&src_path);
    let pref_engine = prev_sidecar
        .as_ref()
        .and_then(|s| s.image_engine.as_deref())
        .or_else(|| prev_sidecar.as_ref().and_then(|s| s.model.as_deref()));

    let (engine_key, engine_display, unet, clip, vae, align) =
        resolve_refine_engine_and_models(&ws_root, &hw_specs.preset, pref_engine)?;

    let job_id = format!("refine_{}", uuid::Uuid::new_v4().simple());
    let cancel_epoch_start =
        GENERATION_CANCEL_EPOCH.load(std::sync::atomic::Ordering::SeqCst);

    let human_parser = state.human_parser.clone();
    let processes = state.processes.clone();
    let comfy_mgr = state.comfy.clone();
    let app_clone = app.clone();
    let job_id_bg = job_id.clone();

    tokio::spawn(async move {
        let emit_progress = |phase: &str, percent: f32, step: u32, total_steps: u32| {
            let _ = app_clone.emit(
                "comfy-progress",
                crate::comfy_client::ComfyProgressPayload {
                    job_id: job_id_bg.clone(),
                    prompt_id: job_id_bg.clone(),
                    node: None,
                    step,
                    total_steps,
                    phase: phase.to_string(),
                    percent,
                    preview: None,
                },
            );
        };
        let emit_error = |msg: String| {
            crate::logger::AppLogger::error("refine", &msg);
            let _ = app_clone.emit(
                "comfy-error",
                crate::comfy_client::ComfyErrorPayload {
                    job_id: job_id_bg.clone(),
                    prompt_id: job_id_bg.clone(),
                    error: msg,
                },
            );
        };
        let is_cancelled = || {
            GENERATION_CANCEL_EPOCH.load(std::sync::atomic::Ordering::SeqCst)
                != cancel_epoch_start
        };

        let started_at = std::time::Instant::now();
        emit_progress("Анализ деталей…", 5.0, 0, 100);

        // 1. Strict VRAM discipline: unload llama.cpp first
        let _ = crate::comfy_client::prepare_for_generation_from_app(&app_clone).await;
        if is_cancelled() {
            emit_error("Детализация отменена пользователем.".to_string());
            return;
        }

        // 2. Load source image
        let src_bytes = match std::fs::read(&src_path) {
            Ok(b) => b,
            Err(e) => {
                emit_error(format!("Не удалось прочитать исходное изображение: {e}"));
                return;
            }
        };
        let src_dyn = match image::load_from_memory(&src_bytes) {
            Ok(im) => im,
            Err(e) => {
                emit_error(format!("Не удалось декодировать изображение: {e}"));
                return;
            }
        };
        let mut canvas = src_dyn.to_rgba8();
        let (orig_w, orig_h) = canvas.dimensions();

        // 3. Detect faces using built-in HumanParserManager (if installed), then release its VRAM
        let mut parse_map_opt = None;
        let mut faces = Vec::new();
        if crate::downloader::is_human_parser_installed(&ws_path_str) {
            match human_parser.parse_image_bytes(&ws_path_str, &src_bytes, &processes) {
                Ok((pm, _cached, _ms)) => {
                    faces = crate::image_refiner::extract_face_regions_from_parse_map(&pm);
                    parse_map_opt = Some(pm);
                }
                Err(e) => {
                    crate::logger::AppLogger::warn(
                        "refine",
                        &format!("FASHN Human Parser недоступен, переход в общий режим: {e}"),
                    );
                }
            }
            human_parser.release_vram(&processes, false);
        }

        // P2.15: Lightweight YuNet ONNX (230 KB, CPU-only) 5-point landmark head-yaw check
        // to filter out back-of-head false positives and gently soften blending on side profiles.
        if !faces.is_empty() {
            match crate::image_refiner::ensure_yunet_model_available(&ws_path_str).await {
                Ok(yunet_model) => {
                    let ws_for_yunet = ws_path_str.clone();
                    let src_for_yunet = src_path.clone();
                    match tokio::task::spawn_blocking(move || {
                        crate::image_refiner::detect_yunet_faces(
                            &ws_for_yunet,
                            &src_for_yunet,
                            &yunet_model,
                        )
                    })
                    .await
                    {
                        Ok(Ok(yunet_faces)) => {
                            let (kept, rejected) =
                                crate::image_refiner::enrich_faces_with_yunet(&mut faces, &yunet_faces);
                            crate::logger::AppLogger::info(
                                "refine",
                                &format!(
                                    "YuNet 5-point yaw: подтверждено {kept} лиц, отфильтровано {rejected} затылков/ложных областей"
                                ),
                            );
                        }
                        Ok(Err(e)) => {
                            crate::logger::AppLogger::warn(
                                "refine",
                                &format!("YuNet ONNX пропущен (fallback на FASHN): {e}"),
                            );
                        }
                        Err(e) => {
                            crate::logger::AppLogger::warn(
                                "refine",
                                &format!("YuNet ONNX задача прервана (fallback на FASHN): {e}"),
                            );
                        }
                    }
                }
                Err(e) => {
                    crate::logger::AppLogger::warn(
                        "refine",
                        &format!("YuNet ONNX недоступен офлайн (fallback на FASHN): {e}"),
                    );
                }
            }
        }

        if is_cancelled() {
            emit_error("Детализация отменена пользователем.".to_string());
            return;
        }

        // 4. Ensure ComfyUI is running
        if let Err(e) = comfy_mgr.start(&ws_path_str, &processes, app_clone.clone()) {
            emit_error(format!("Не удалось запустить ComfyUI: {e}"));
            return;
        }

        let client = ComfyClient::new(None);
        let comfy_input_dir = ws_root.join("comfyui").join("ComfyUI").join("input");
        let raw_seed = (std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .unwrap_or_default()
            .as_millis() as i64)
            .abs();
        let base_seed = crate::workflows_image::derive_edit_noise_seed(raw_seed, &src_bytes);
        let src_prompt_en = prev_sidecar.as_ref().and_then(|s| s.prompt_en.as_deref());
        let vram_gb = hw_specs.gpu.vram_gb;
        let mut temp_uploaded_files: Vec<String> = Vec::new();
        let refine_mode_tag: String;
        let refine_faces_count: u32;

        if !faces.is_empty() {
            refine_mode_tag = "face_crop".to_string();
            refine_faces_count = faces.len() as u32;
            let total_faces = faces.len();
            let face_prompt = crate::image_refiner::build_face_refine_prompt(src_prompt_en);

            for (idx, face) in faces.iter().enumerate() {
                if is_cancelled() {
                    for f in &temp_uploaded_files {
                        let _ = std::fs::remove_file(comfy_input_dir.join(f));
                    }
                    emit_error("Детализация отменена пользователем.".to_string());
                    return;
                }

                let phase_label = if total_faces == 1 {
                    "Проработка лица…".to_string()
                } else {
                    format!("Проработка лица {}/{}…", idx + 1, total_faces)
                };
                let base_pct = 12.0 + (idx as f32 / total_faces as f32) * 78.0;
                emit_progress(&phase_label, base_pct, idx as u32, total_faces as u32);

                let crop_rect = crate::image_refiner::compute_crop_rect(face, orig_w, orig_h);
                let crop_img = image::imageops::crop_imm(
                    &canvas,
                    crop_rect.x,
                    crop_rect.y,
                    crop_rect.width,
                    crop_rect.height,
                )
                .to_image();

                let mut png_buf: Vec<u8> = Vec::new();
                if let Err(e) = image::DynamicImage::ImageRgba8(crop_img)
                    .write_to(&mut std::io::Cursor::new(&mut png_buf), image::ImageFormat::Png)
                {
                    emit_error(format!("Ошибка кодирования кропа лица: {e}"));
                    return;
                }

                let upload_name = format!("xaxix_refine_{}_{}.png", job_id_bg, idx);
                let uploaded = match client
                    .upload_image(&upload_name, png_buf, Some("image/png"), None)
                    .await
                {
                    Ok(u) => u.name,
                    Err(e) => {
                        emit_error(format!("Ошибка загрузки кропа в ComfyUI: {e}"));
                        return;
                    }
                };
                temp_uploaded_files.push(uploaded.clone());

                let (rw, rh) = crate::image_refiner::compute_refine_crop_dims(
                    crop_rect.width,
                    crop_rect.height,
                    vram_gb,
                    align,
                );
                let face_denoise = if engine_key == "qwen_21" {
                    1.0
                } else {
                    0.48 * (0.65 + 0.35 * (face.yaw_blend as f64))
                };
                let params = crate::workflows_image::DetailRefineParams {
                    input_image: uploaded,
                    prompt: face_prompt.clone(),
                    negative_prompt: "blurry, deformed eyes, asymmetrical pupils, plastic skin, waxy face, artifacts".to_string(),
                    width: rw,
                    height: rh,
                    denoise: face_denoise,
                    seed: base_seed.wrapping_add(idx as i64),
                    tiled_vae: vram_gb < 10.5,
                    image_engine: Some(engine_key.clone()),
                    selected_loras: vec![],
                };
                let mut graph = crate::workflows_image::build_detail_refine_workflow(
                    &params, &unet, &clip, &vae,
                );
                crate::loras::resolve_workflow_lora_paths(&ws_path_str, &mut graph);

                let client_id = format!("xaxix_refine_{}_{}", job_id_bg, idx);
                let queued = match client.queue_prompt(&client_id, graph).await {
                    Ok(q) => q,
                    Err(e) => {
                        emit_error(format!("Ошибка постановки детализации в очередь ComfyUI: {e}"));
                        return;
                    }
                };

                let slice_span = 78.0 / (total_faces as f32);
                let out_img = match crate::comfy_client::wait_for_image_prompt_with_progress(
                    &client,
                    &client_id,
                    &queued.prompt_id,
                    |s, max_s| {
                        let frac = (s as f32) / (max_s.max(1) as f32);
                        emit_progress(&phase_label, base_pct + frac * slice_span, s, max_s);
                    },
                )
                .await
                {
                    Ok(o) => o,
                    Err(e) => {
                        for f in &temp_uploaded_files {
                            let _ = std::fs::remove_file(comfy_input_dir.join(f));
                        }
                        emit_error(e);
                        return;
                    }
                };

                let view_bytes = match client
                    .view_image(
                        &out_img.filename,
                        Some(&out_img.subfolder),
                        Some(&out_img.r#type),
                    )
                    .await
                {
                    Ok(b) => b,
                    Err(e) => {
                        emit_error(format!("Не удалось скачать результат детализации: {e}"));
                        return;
                    }
                };

                let refined_rgba = match image::load_from_memory(&view_bytes) {
                    Ok(im) => im.to_rgba8(),
                    Err(e) => {
                        emit_error(format!("Не удалось декодировать результат детализации: {e}"));
                        return;
                    }
                };

                crate::image_refiner::stitch_refined_crop_with_blend(
                    &mut canvas,
                    &crop_rect,
                    &refined_rgba,
                    parse_map_opt.as_ref().map(|v| &**v),
                    face.yaw_blend,
                );
            }
        } else {
            // Fallback for images without faces (or giant close-ups >= 35% of frame)
            refine_mode_tag = "full_frame".to_string();
            refine_faces_count = 0;
            let phase_label = "Мягкая детализация кадра…";
            emit_progress(phase_label, 15.0, 0, 100);

            let upload_name = format!("xaxix_refine_{}_full.png", job_id_bg);
            let uploaded = match client
                .upload_image(&upload_name, src_bytes, Some("image/png"), None)
                .await
            {
                Ok(u) => u.name,
                Err(e) => {
                    emit_error(format!("Ошибка загрузки кадра в ComfyUI: {e}"));
                    return;
                }
            };
            temp_uploaded_files.push(uploaded.clone());

            let (rw, rh) = crate::image_refiner::compute_full_frame_refine_dims(
                orig_w, orig_h, vram_gb, align,
            );
            let ff_prompt = crate::image_refiner::build_full_frame_refine_prompt(src_prompt_en);
            let params = crate::workflows_image::DetailRefineParams {
                input_image: uploaded,
                prompt: ff_prompt,
                negative_prompt: "blurry, oversharpened, artifacts, plastic texture".to_string(),
                width: rw,
                height: rh,
                denoise: if engine_key == "qwen_21" { 0.58 } else { 0.35 },
                seed: base_seed,
                tiled_vae: vram_gb < 15.0,
                image_engine: Some(engine_key.clone()),
                selected_loras: vec![],
            };
            let mut graph = crate::workflows_image::build_detail_refine_workflow(
                &params, &unet, &clip, &vae,
            );
            crate::loras::resolve_workflow_lora_paths(&ws_path_str, &mut graph);

            let client_id = format!("xaxix_refine_{}_full", job_id_bg);
            let queued = match client.queue_prompt(&client_id, graph).await {
                Ok(q) => q,
                Err(e) => {
                    emit_error(format!("Ошибка постановки детализации в очередь ComfyUI: {e}"));
                    return;
                }
            };

            let out_img = match crate::comfy_client::wait_for_image_prompt_with_progress(
                &client,
                &client_id,
                &queued.prompt_id,
                |s, max_s| {
                    let frac = (s as f32) / (max_s.max(1) as f32);
                    emit_progress(phase_label, 15.0 + frac * 75.0, s, max_s);
                },
            )
            .await
            {
                Ok(o) => o,
                Err(e) => {
                    for f in &temp_uploaded_files {
                        let _ = std::fs::remove_file(comfy_input_dir.join(f));
                    }
                    emit_error(e);
                    return;
                }
            };

            let view_bytes = match client
                .view_image(
                    &out_img.filename,
                    Some(&out_img.subfolder),
                    Some(&out_img.r#type),
                )
                .await
            {
                Ok(b) => b,
                Err(e) => {
                    emit_error(format!("Не удалось скачать результат детализации: {e}"));
                    return;
                }
            };

            let refined_rgba = match image::load_from_memory(&view_bytes) {
                Ok(im) => im.to_rgba8(),
                Err(e) => {
                    emit_error(format!("Не удалось декодировать результат детализации: {e}"));
                    return;
                }
            };
            let mut resized = if refined_rgba.dimensions() != (orig_w, orig_h) {
                image::imageops::resize(
                    &refined_rgba,
                    orig_w,
                    orig_h,
                    image::imageops::FilterType::Lanczos3,
                )
            } else {
                refined_rgba
            };
            crate::image_refiner::match_crop_color_border(&canvas, &mut resized);
            canvas = resized;
        }

        // Cleanup temporary uploaded crops in ComfyUI/input/
        for f in &temp_uploaded_files {
            let _ = std::fs::remove_file(comfy_input_dir.join(f));
        }

        if is_cancelled() {
            emit_error("Детализация отменена пользователем.".to_string());
            return;
        }

        // 5. Save new PNG (never overwriting original), register in Gallery, embed inherited iTXt
        emit_progress("Сборка результата…", 94.0, 94, 100);
        let out_dir = ws_root.join("outputs").join("images");
        let _ = std::fs::create_dir_all(&out_dir);

        let orig_stem = src_path
            .file_stem()
            .and_then(|s| s.to_str())
            .unwrap_or("XAXiX_Image");
        let orig_filename = src_path
            .file_name()
            .and_then(|s| s.to_str())
            .unwrap_or("image.png")
            .to_string();
        let candidate_name = format!("{orig_stem}_refined.png");
        let (dest_path, final_filename) =
            crate::comfy_client::resolve_unique_output_path(&out_dir, &candidate_name);

        if let Err(e) = image::DynamicImage::ImageRgba8(canvas).save(&dest_path) {
            emit_error(format!("Не удалось сохранить результат детализации: {e}"));
            return;
        }

        let elapsed_sec = (started_at.elapsed().as_secs_f64() * 100.0).round() / 100.0;
        let mut new_sidecar = prev_sidecar.clone().unwrap_or_else(|| {
            crate::gallery::GenerationSidecarConfig {
                schema_version: 1,
                app_version: env!("CARGO_PKG_VERSION").to_string(),
                created_at: crate::gallery::current_timestamp_iso(),
                ..Default::default()
            }
        });
        new_sidecar.filename = final_filename.clone();
        new_sidecar.file_path = dest_path.to_string_lossy().to_string();
        new_sidecar.asset_type = "image".to_string();
        new_sidecar.width = orig_w;
        new_sidecar.height = orig_h;
        new_sidecar.generation_time_sec = Some(elapsed_sec);
        new_sidecar.image_engine = Some(engine_key.clone());
        new_sidecar.refined = Some(true);
        new_sidecar.refine_mode = Some(refine_mode_tag.clone());
        new_sidecar.refine_faces_count = Some(refine_faces_count);
        new_sidecar.refine_source_filename = Some(orig_filename);

        let _ = crate::gallery::write_generation_sidecar(&dest_path, &new_sidecar);
        let _ = crate::gallery::embed_png_xaxix_metadata(&dest_path, &new_sidecar);

        let asset_id = crate::gallery::register_generated_image_with_engine(
            &ws_root,
            &final_filename,
            &dest_path,
            crate::gallery::AssetType::Image,
            new_sidecar.prompt_ru.clone(),
            new_sidecar.prompt_en.clone(),
            new_sidecar.loras.iter().map(|l| l.filename.clone()).collect(),
            new_sidecar.seed,
            orig_w,
            orig_h,
            Some(engine_display),
        )
        .ok()
        .map(|a| a.id);

        crate::logger::AppLogger::info(
            "refine",
            &format!(
                "Детализация завершена ({refine_mode_tag}, лиц: {refine_faces_count}) за {elapsed_sec:.1}с → {final_filename}"
            ),
        );

        let _ = app_clone.emit(
            "comfy-complete",
            crate::comfy_client::ComfyCompletePayload {
                job_id: job_id_bg.clone(),
                prompt_id: job_id_bg,
                output_filename: Some(final_filename.clone()),
                output_path: Some(dest_path.to_string_lossy().to_string()),
                asset_id,
                images: vec![crate::comfy_client::ComfyOutputImage {
                    filename: final_filename,
                    subfolder: String::new(),
                    r#type: "output".to_string(),
                    format: None,
                }],
            },
        );
    });

    Ok(job_id)
}

#[derive(Debug, Clone, Deserialize)]
pub struct AdonisRestoreRequest {
    pub workspace_path: String,
    pub source_image: String,
    /// "fast" (1 pass Base) or "natural" (2 passes Base + Post)
    #[serde(default = "default_adonis_mode")]
    pub mode: String,
    /// Target long side in px: 1280 | 1536 | 2048
    #[serde(default = "default_adonis_target_size")]
    pub target_size: u32,
    #[serde(default = "default_true_flag")]
    pub preserve_colors: bool,
    #[serde(default)]
    pub user_wish: Option<String>,
    #[serde(default)]
    pub seed: Option<i64>,
}

fn default_adonis_mode() -> String {
    "natural".to_string()
}

fn default_adonis_target_size() -> u32 {
    1536
}

fn default_true_flag() -> bool {
    true
}

fn detect_monochrome_and_tint(img: &image::RgbaImage) -> (bool, [f32; 3]) {
    let (w, h) = img.dimensions();
    if w == 0 || h == 0 {
        return (false, [1.0, 1.0, 1.0]);
    }
    let step_x = (w / 64).max(1);
    let step_y = (h / 64).max(1);
    let mut sum_chroma = 0.0f64;
    let mut sum_r = 0.0f64;
    let mut sum_g = 0.0f64;
    let mut sum_b = 0.0f64;
    let mut count = 0u64;
    let mut y = 0;
    while y < h {
        let mut x = 0;
        while x < w {
            let p = img.get_pixel(x, y).0;
            let r = p[0] as f64;
            let g = p[1] as f64;
            let b = p[2] as f64;
            let max_c = r.max(g).max(b);
            let min_c = r.min(g).min(b);
            sum_chroma += max_c - min_c;
            sum_r += r;
            sum_g += g;
            sum_b += b;
            count += 1;
            x += step_x;
        }
        y += step_y;
    }
    if count == 0 {
        return (false, [1.0, 1.0, 1.0]);
    }
    let mean_chroma = sum_chroma / count as f64;
    let mean_luma = (0.2126 * sum_r + 0.7152 * sum_g + 0.0722 * sum_b) / count as f64;
    let tint = if mean_luma > 10.0 {
        [
            ((sum_r / count as f64) / mean_luma).clamp(0.92, 1.08) as f32,
            ((sum_g / count as f64) / mean_luma).clamp(0.92, 1.08) as f32,
            ((sum_b / count as f64) / mean_luma).clamp(0.92, 1.08) as f32,
        ]
    } else {
        [1.0, 1.0, 1.0]
    };
    (mean_chroma < 12.0, tint)
}

fn apply_monochrome_preserve_tint(img: &mut image::RgbaImage, tint: [f32; 3]) {
    for p in img.pixels_mut() {
        let luma = 0.2126 * p.0[0] as f32 + 0.7152 * p.0[1] as f32 + 0.0722 * p.0[2] as f32;
        p.0[0] = (luma * tint[0]).round().clamp(0.0, 255.0) as u8;
        p.0[1] = (luma * tint[1]).round().clamp(0.0, 255.0) as u8;
        p.0[2] = (luma * tint[2]).round().clamp(0.0, 255.0) as u8;
    }
}

#[tauri::command]
pub async fn restore_image_adonis(
    req: AdonisRestoreRequest,
    state: State<'_, AppState>,
    app: AppHandle,
) -> Result<String, String> {
    let res = restore_image_adonis_inner(req, state, app).await;
    if let Err(ref e) = res {
        crate::logger::AppLogger::error("comfy", &format!("[restore_image_adonis] {e}"));
    }
    res
}

async fn restore_image_adonis_inner(
    req: AdonisRestoreRequest,
    state: State<'_, AppState>,
    app: AppHandle,
) -> Result<String, String> {
    let ws_root = std::path::PathBuf::from(req.workspace_path.trim());
    if !ws_root.is_dir() {
        return Err("Рабочая папка воркспейса не найдена.".to_string());
    }
    let mode_lc = req.mode.trim().to_ascii_lowercase();
    let is_deep_qwen = mode_lc == "deep_qwen";
    let two_pass = mode_lc != "fast" && !is_deep_qwen;

    if !is_deep_qwen && !crate::downloader::is_adonis_upscaler_installed(&req.workspace_path) {
        return Err(
            "Модуль реставрации (Adonis) ещё не скачан (~1.96 ГБ). Скачайте его кнопкой в панели пресета или в Настройках → Модели и компоненты."
                .to_string(),
        );
    }

    // 1. Strict VRAM discipline: unload llama.cpp & human_parser
    let _ = crate::comfy_client::prepare_for_generation_from_app(&app).await;
    state.human_parser.release_vram(&state.processes, false);

    // 2. Ensure ComfyUI is running and switch engine cleanly
    state
        .comfy
        .ensure_started(&req.workspace_path, &state.processes, app.clone())
        .await
        .map_err(|e| format!("Не удалось запустить ComfyUI: {e}"))?;
    crate::comfy_client::free_comfy_if_engine_switched(
        &app,
        if is_deep_qwen { "qwen_21" } else { "flux_klein" },
    )
    .await;

    // 3. Resolve installed engine models (Qwen 2.1 for deep_qwen, FLUX.2 Klein 9B for Adonis)
    let specs = crate::hardware::detect_hardware();
    let vram_gb = specs.gpu.vram_gb;
    let (resolved_engine, _engine_label, unet, clip, vae, _align) = if is_deep_qwen {
        resolve_refine_engine_and_models(&ws_root, &specs.preset, Some("qwen_21")).map_err(|_| {
            "Для глубокой реставрации старых фото требуется модель Qwen Image 2.1. Установите её в Мастере установки или выберите режим Adonis."
                .to_string()
        })?
    } else {
        resolve_refine_engine_and_models(&ws_root, &specs.preset, Some("flux2_klein_9b")).map_err(
            |_| {
                "Для реставрации (Adonis) требуется базовая модель FLUX.2 Klein 9B. Установите её в Мастере установки."
                    .to_string()
            },
        )?
    };
    if is_deep_qwen && resolved_engine != "qwen_21" {
        return Err(
            "Для глубокой реставрации старых фото требуется модель Qwen Image 2.1. Установите её в Мастере установки."
                .to_string(),
        );
    }
    if !is_deep_qwen && resolved_engine != "flux2_klein_9b" {
        return Err(
            "Для реставрации (Adonis) требуется базовая модель FLUX.2 Klein 9B. Установите её в Мастере установки."
                .to_string(),
        );
    }

    // 4. Load source bytes (supports local file path OR data:image/... URI)
    let trimmed_src = req.source_image.trim();
    if trimmed_src.is_empty() {
        return Err("Сначала загрузите изображение для реставрации.".to_string());
    }
    let (src_bytes, orig_stem, prev_sidecar) = if let Some(comma_idx) = trimmed_src.find(",") {
        if trimmed_src.starts_with("data:") {
            use base64::Engine as _;
            let b64 = &trimmed_src[comma_idx + 1..];
            let decoded = base64::engine::general_purpose::STANDARD
                .decode(b64)
                .map_err(|e| format!("Не удалось декодировать исходное изображение: {e}"))?;
            (decoded, "XAXiX_Adonis_Restore".to_string(), None)
        } else {
            let p = std::path::PathBuf::from(trimmed_src);
            let bytes = std::fs::read(&p)
                .map_err(|e| format!("Не удалось прочитать исходное изображение: {e}"))?;
            let stem = p
                .file_stem()
                .and_then(|s| s.to_str())
                .unwrap_or("XAXiX_Adonis_Restore")
                .to_string();
            let sc = crate::gallery::read_generation_sidecar(&p)
                .or_else(|| crate::gallery::read_png_xaxix_metadata(&p));
            (bytes, stem, sc)
        }
    } else {
        let p = std::path::PathBuf::from(trimmed_src);
        let bytes = std::fs::read(&p)
            .map_err(|e| format!("Не удалось прочитать исходное изображение: {e}"))?;
        let stem = p
            .file_stem()
            .and_then(|s| s.to_str())
            .unwrap_or("XAXiX_Adonis_Restore")
            .to_string();
        let sc = crate::gallery::read_generation_sidecar(&p)
            .or_else(|| crate::gallery::read_png_xaxix_metadata(&p));
        (bytes, stem, sc)
    };

    let orig_rgba = image::load_from_memory(&src_bytes)
        .map_err(|e| format!("Не удалось открыть исходное изображение: {e}"))?
        .to_rgba8();
    let (orig_w, orig_h) = orig_rgba.dimensions();
    let (orig_is_mono, orig_tint) = detect_monochrome_and_tint(&orig_rgba);

    let effective_target_size = if is_deep_qwen {
        req.target_size.clamp(1024, 1536)
    } else {
        req.target_size
    };
    let (target_w, target_h) =
        crate::workflows_image::compute_adonis_target_dims(orig_w, orig_h, effective_target_size);
    let use_tiled_vae =
        target_w.max(target_h) >= 1536 || (vram_gb < 11.5 && target_w.max(target_h) >= 1280);

    let raw_seed = req.seed.filter(|s| *s > 0).unwrap_or_else(|| {
        let nanos = std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .map(|d| d.as_nanos())
            .unwrap_or(42);
        ((nanos % 2_147_483_000) as i64).max(1)
    });
    let eff_seed = crate::workflows_image::derive_edit_noise_seed(raw_seed, &src_bytes);

    // Optional Russian user wish -> clean English without loading llama.cpp
    let wish_raw = req
        .user_wish
        .as_deref()
        .map(str::trim)
        .filter(|s| !s.is_empty())
        .map(str::to_string);
    let wish_en = match wish_raw.as_deref() {
        Some(w) => {
            let tr = translate_ru_to_en_if_needed(w).await;
            let t = tr.trim();
            if t.is_empty() {
                Some(w.to_string())
            } else {
                Some(t.to_string())
            }
        }
        None => None,
    };

    let base_lora_rel = format!(
        "system_adonis{}{}",
        std::path::MAIN_SEPARATOR,
        crate::workflows_image::ADONIS_BASE_LOKR
    );
    let post_lora_rel = format!(
        "system_adonis{}{}",
        std::path::MAIN_SEPARATOR,
        crate::workflows_image::ADONIS_POST_LOKR
    );

    let job_id = format!(
        "adonis_{}",
        &uuid::Uuid::new_v4().to_string().replace('-', "")[..8]
    );
    let cancel_epoch = GENERATION_CANCEL_EPOCH.load(std::sync::atomic::Ordering::SeqCst);
    let job_id_bg = job_id.clone();
    let app_clone = app.clone();
    let ws_path_str = req.workspace_path.clone();
    let preserve_colors = req.preserve_colors;
    let mode_tag = if is_deep_qwen {
        "restore_deep_qwen"
    } else if two_pass {
        "adonis_natural"
    } else {
        "adonis_fast"
    }
    .to_string();

    tauri::async_runtime::spawn(async move {
        let started_at = std::time::Instant::now();
        let emit_progress = |phase: &str, pct: f32, step: u32, max_steps: u32| {
            let _ = app_clone.emit(
                "comfy-progress",
                crate::comfy_client::ComfyProgressPayload {
                    job_id: job_id_bg.clone(),
                    prompt_id: job_id_bg.clone(),
                    node: Some("adonis_restore".to_string()),
                    step,
                    total_steps: max_steps,
                    phase: phase.to_string(),
                    percent: pct.clamp(0.0, 100.0),
                    preview: None,
                },
            );
        };
        let emit_error = |msg: String| {
            crate::logger::AppLogger::error("adonis", &msg);
            let _ = app_clone.emit(
                "comfy-error",
                crate::comfy_client::ComfyErrorPayload {
                    job_id: job_id_bg.clone(),
                    prompt_id: job_id_bg.clone(),
                    error: msg,
                },
            );
        };
        let is_cancelled =
            || GENERATION_CANCEL_EPOCH.load(std::sync::atomic::Ordering::SeqCst) != cancel_epoch;

        emit_progress(
            if is_deep_qwen {
                "Подготовка глубокой реставрации (Qwen 2.1)…"
            } else {
                "Подготовка реставрации (Adonis)…"
            },
            5.0,
            0,
            100,
        );
        let client = ComfyClient::new(None);
        let upload_name = format!("xaxix_adonis_{}.png", job_id_bg);
        let uploaded = match client
            .upload_image(&upload_name, src_bytes, Some("image/png"), None)
            .await
        {
            Ok(u) => u.name,
            Err(e) => {
                emit_error(format!("Ошибка загрузки изображения в ComfyUI: {e}"));
                return;
            }
        };

        let mut graph = if is_deep_qwen {
            let keep_bw = preserve_colors && orig_is_mono;
            let extra_wish = wish_en
                .as_deref()
                .map(|w| format!(" Additional instructions: {w}."))
                .unwrap_or_default();
            let deep_prompt = if keep_bw {
                format!(
                    "Strictly monochrome black-and-white photograph — zero color, no colorization, pure neutral grayscale tones. \
                     Professionally restore this damaged vintage photograph into a clean, crisp, spotless archival photograph. \
                     Completely eliminate all physical damage: remove liquid spills, water or coffee stains, ink/color smudges, scratches, dust specks, creases, fold marks, tears, coarse photo paper grain, and dirt blotches on the face, skin, and clothing. \
                     Cleanly reconstruct smooth natural skin texture, crisp hair strands, intact clothing fabric and knit patterns where stains were removed, and a clean spotless background. \
                     Strictly preserve 100% of the subject's original facial features, identity, age, expression, posture, clothing, and framing.{extra_wish}"
                )
            } else if orig_is_mono && !preserve_colors {
                format!(
                    "Professionally restore and naturally colorize this damaged vintage photograph into a clean, crisp, authentic full-color photograph. \
                     Completely eliminate all physical damage: remove liquid spills, water or coffee stains, yellowing, foxing, scratches, dust specks, creases, fold marks, tears, coarse photo paper grain, and dirt blotches on the face, skin, and clothing. \
                     Cleanly reconstruct smooth lifelike natural skin texture with even realistic skin tones free of muddy patches, crisp hair strands, intact clothing fabric where stains were removed, and a clean spotless background. \
                     Apply natural historically plausible colors with balanced lighting and realistic white balance. \
                     Strictly preserve 100% of the subject's original facial features, identity, age, expression, posture, clothing, and framing.{extra_wish}"
                )
            } else {
                format!(
                    "Professionally restore this damaged vintage color photograph into a clean, crisp, authentic photograph. \
                     Completely eliminate all physical damage and color cast: remove liquid spills, stains, yellowing, faded red/magenta shifts, scratches, dust specks, creases, fold marks, tears, coarse photo paper grain, and dirt blotches on the face, skin, and clothing. \
                     Cleanly reconstruct smooth lifelike natural skin texture with balanced realistic colors and white balance, crisp hair strands, intact clothing fabric where stains were removed, and a clean spotless background. \
                     Strictly preserve 100% of the subject's original facial features, identity, age, expression, posture, clothing, and framing.{extra_wish}"
                )
            };
            let deep_neg = if keep_bw {
                "color, colorized, tinted skin, blue eyes, pink lips, stains, liquid spill, scratches, dust, paper grain, blotches, muddy skin, altered face, changed identity, blurry"
            } else {
                "stains, liquid spill, scratches, dust, paper grain, blotches, muddy skin, red color cast, altered face, changed identity, plastic skin, blurry"
            };
            let inpaint_params = InpaintParams {
                common: CommonGenParams {
                    prompt: deep_prompt,
                    negative_prompt: Some(deep_neg.to_string()),
                    width: target_w,
                    height: target_h,
                    steps: 8,
                    cfg: 1.0,
                    sampler: "euler".to_string(),
                    scheduler: "simple".to_string(),
                    seed: eff_seed,
                    hires_fix: false,
                    tiled_vae: use_tiled_vae,
                    hires_max_long_side: None,
                    selected_loras: Vec::new(),
                    model_filename: unet.clone(),
                    image_engine: Some("qwen_21".to_string()),
                    nag_strength: None,
                    transparent_bg: false,
                },
                original_image: uploaded.clone(),
                mask_image: None,
                denoise: 1.0,
                reference_images: Vec::new(),
                outpaint_pad: None,
                edit_preset: None,
                comic_panels: Vec::new(),
                decensor_crop: None,
                ideogram_snapback: None,
                ideogram_outpaint_mode: false,
                ideogram_outpaint_lora_rel: None,
                ideogram_snapback_reference: None,
                ideogram_mask_as_rgb: false,
                ideogram_box_feather: None,
            };
            crate::workflows_image::build_qwen21_inpaint_workflow(
                &inpaint_params,
                &unet,
                &clip,
                &vae,
            )
        } else {
            let adonis_wish = if preserve_colors && orig_is_mono {
                match wish_en.as_deref() {
                    Some(w) => Some(format!(
                        "strictly monochrome black-and-white photograph, zero colorization, {w}"
                    )),
                    None => Some(
                        "strictly monochrome black-and-white photograph, zero colorization"
                            .to_string(),
                    ),
                }
            } else {
                wish_en.clone()
            };
            crate::workflows_image::build_adonis_upscale_workflow(
                &uploaded,
                &unet,
                &clip,
                &vae,
                &base_lora_rel,
                &post_lora_rel,
                adonis_wish.as_deref(),
                target_w,
                target_h,
                two_pass,
                use_tiled_vae,
                eff_seed,
            )
        };
        crate::loras::resolve_workflow_lora_paths(&ws_path_str, &mut graph);

        let client_id = format!("xaxix_adonis_{}", job_id_bg);
        let queued = match client.queue_prompt(&client_id, graph).await {
            Ok(q) => q,
            Err(e) => {
                let _ = std::fs::remove_file(
                    ws_root.join("comfyui").join("ComfyUI").join("input").join(&uploaded),
                );
                emit_error(format!("Ошибка запуска реставрации в ComfyUI: {e}"));
                return;
            }
        };

        let total_passes_steps = if two_pass { 16u32 } else { 8u32 };
        let pass_seen = std::sync::atomic::AtomicU32::new(0);
        let last_step_seen = std::sync::atomic::AtomicU32::new(0);
        let out_img = match crate::comfy_client::wait_for_image_prompt_with_progress(
            &client,
            &client_id,
            &queued.prompt_id,
            |s, max_s| {
                let prev = last_step_seen.swap(s, std::sync::atomic::Ordering::SeqCst);
                if two_pass && s < prev {
                    pass_seen.store(1, std::sync::atomic::Ordering::SeqCst);
                }
                let pass_idx = pass_seen.load(std::sync::atomic::Ordering::SeqCst);
                let global_step = (pass_idx * max_s.max(8) + s).min(total_passes_steps);
                let frac = (global_step as f32) / (total_passes_steps.max(1) as f32);
                let label = if is_deep_qwen {
                    "Глубокая реставрация старого фото…"
                } else if !two_pass {
                    "Реставрация фото (1 проход)…"
                } else if pass_idx == 0 {
                    "Реставрация (этап 1/2: детализация)…"
                } else {
                    "Реставрация (этап 2/2: естественный финиш)…"
                };
                emit_progress(label, 10.0 + frac * 80.0, global_step, total_passes_steps);
            },
        )
        .await
        {
            Ok(img) => img,
            Err(e) => {
                let _ = std::fs::remove_file(
                    ws_root.join("comfyui").join("ComfyUI").join("input").join(&uploaded),
                );
                if is_cancelled() {
                    emit_error("Реставрация отменена пользователем.".to_string());
                } else {
                    emit_error(format!("Ошибка реставрации Adonis: {e}"));
                }
                return;
            }
        };

        let _ = std::fs::remove_file(
            ws_root.join("comfyui").join("ComfyUI").join("input").join(&uploaded),
        );
        if is_cancelled() {
            emit_error("Реставрация отменена пользователем.".to_string());
            return;
        }

        let view_bytes = match client
            .view_image(&out_img.filename, Some(&out_img.subfolder), Some(&out_img.r#type))
            .await
        {
            Ok(b) => b,
            Err(e) => {
                emit_error(format!("Не удалось скачать результат реставрации: {e}"));
                return;
            }
        };

        let mut restored_rgba = match image::load_from_memory(&view_bytes) {
            Ok(im) => im.to_rgba8(),
            Err(e) => {
                emit_error(format!("Не удалось декодировать результат реставрации: {e}"));
                return;
            }
        };

        // Preserve exact source aspect ratio so Before/After slider aligns pixel-for-pixel
        let long_side = restored_rgba.width().max(restored_rgba.height()).max(1);
        let (exact_w, exact_h) = if orig_w >= orig_h {
            let h = ((long_side as f64 * orig_h as f64) / (orig_w.max(1) as f64))
                .round()
                .max(1.0) as u32;
            (long_side, h)
        } else {
            let w = ((long_side as f64 * orig_w as f64) / (orig_h.max(1) as f64))
                .round()
                .max(1.0) as u32;
            (w, long_side)
        };
        if restored_rgba.width().abs_diff(exact_w) > 1
            || restored_rgba.height().abs_diff(exact_h) > 1
        {
            restored_rgba = image::imageops::resize(
                &restored_rgba,
                exact_w,
                exact_h,
                image::imageops::FilterType::Lanczos3,
            );
        }

        if preserve_colors {
            if orig_is_mono {
                emit_progress("Сохранение Ч/Б тона оригинала…", 92.0, 92, 100);
                apply_monochrome_preserve_tint(&mut restored_rgba, orig_tint);
            } else if !is_deep_qwen {
                emit_progress("Выравнивание цветов оригинала…", 92.0, 92, 100);
                crate::image_refiner::match_full_frame_color_reinhard(
                    &orig_rgba,
                    &mut restored_rgba,
                    0.45,
                );
            }
        }

        let (final_w, final_h) = restored_rgba.dimensions();
        let out_dir = ws_root.join("outputs").join("images");
        let _ = std::fs::create_dir_all(&out_dir);
        let candidate_name = format!("{orig_stem}_adonis.png");
        let (dest_path, final_filename) =
            crate::comfy_client::resolve_unique_output_path(&out_dir, &candidate_name);

        if let Err(e) = image::DynamicImage::ImageRgba8(restored_rgba).save(&dest_path) {
            emit_error(format!("Не удалось сохранить результат реставрации: {e}"));
            return;
        }

        let elapsed_sec = (started_at.elapsed().as_secs_f64() * 100.0).round() / 100.0;
        let mut new_sidecar = prev_sidecar.clone().unwrap_or_else(|| {
            crate::gallery::GenerationSidecarConfig {
                schema_version: 1,
                app_version: env!("CARGO_PKG_VERSION").to_string(),
                created_at: crate::gallery::current_timestamp_iso(),
                ..Default::default()
            }
        });
        new_sidecar.filename = final_filename.clone();
        new_sidecar.file_path = dest_path.to_string_lossy().to_string();
        new_sidecar.asset_type = "image".to_string();
        new_sidecar.mode = Some("adonis_restore".to_string());
        new_sidecar.width = final_w;
        new_sidecar.height = final_h;
        new_sidecar.seed = Some(eff_seed);
        new_sidecar.generation_time_sec = Some(elapsed_sec);
        new_sidecar.image_engine = Some(if is_deep_qwen {
            "qwen_21".to_string()
        } else {
            "flux2_klein_9b".to_string()
        });
        new_sidecar.hires_upscale_mode = Some(format!("{mode_tag}_{}", req.target_size));
        if let Some(ref w) = wish_raw {
            new_sidecar.prompt_ru = Some(w.clone());
        }
        if let Some(ref w) = wish_en {
            new_sidecar.prompt_en = Some(w.clone());
        }

        let _ = crate::gallery::write_generation_sidecar(&dest_path, &new_sidecar);
        let _ = crate::gallery::embed_png_xaxix_metadata(&dest_path, &new_sidecar);

        let asset_id = crate::gallery::register_generated_image_with_engine(
            &ws_root,
            &final_filename,
            &dest_path,
            crate::gallery::AssetType::Image,
            new_sidecar.prompt_ru.clone(),
            new_sidecar.prompt_en.clone(),
            vec![],
            Some(eff_seed),
            final_w,
            final_h,
            Some("Реставрация (Adonis)".to_string()),
        )
        .ok()
        .map(|a| a.id);

        crate::logger::AppLogger::info(
            "adonis",
            &format!(
                "Реставрация Adonis завершена ({mode_tag}, {final_w}×{final_h}) за {elapsed_sec:.1}с → {final_filename}"
            ),
        );

        let _ = app_clone.emit(
            "comfy-complete",
            crate::comfy_client::ComfyCompletePayload {
                job_id: job_id_bg.clone(),
                prompt_id: job_id_bg,
                output_filename: Some(final_filename.clone()),
                output_path: Some(dest_path.to_string_lossy().to_string()),
                asset_id,
                images: vec![crate::comfy_client::ComfyOutputImage {
                    filename: final_filename,
                    subfolder: String::new(),
                    r#type: "output".to_string(),
                    format: None,
                }],
            },
        );
    });

    Ok(job_id)
}

#[derive(Debug, Clone, Deserialize)]
pub struct RefinePixelArtRequest {
    pub workspace_path: String,
    pub source_image: String,
    #[serde(default = "default_pixel_preset")]
    pub preset: String,
    pub grid_long_side: Option<u32>,
    pub max_colors: Option<u32>,
    #[serde(default)]
    pub export_1to1: bool,
    pub auto_offset: Option<bool>,
}

fn default_pixel_preset() -> String {
    "128".to_string()
}

#[derive(Debug, Clone, Serialize)]
pub struct RefinePixelArtResponse {
    pub output_path: String,
    pub output_filename: String,
    pub asset_id: Option<String>,
    pub stats: crate::pixel_art_refiner::PixelArtRefineStats,
}

#[tauri::command]
pub async fn refine_pixel_art_image(
    req: RefinePixelArtRequest,
) -> Result<RefinePixelArtResponse, String> {
    let ws_root = std::path::PathBuf::from(&req.workspace_path);
    let trimmed_src = req.source_image.trim().to_string();
    if trimmed_src.is_empty() {
        return Err("Сначала загрузите изображение для чистки пиксель-арта.".to_string());
    }

    let preset_enum = crate::pixel_art_refiner::PixelArtPreset::from_str_key(&req.preset);
    let mut opts =
        crate::pixel_art_refiner::PixelArtRefineOptions::from_preset(preset_enum, req.export_1to1);
    if let Some(g) = req.grid_long_side {
        opts.grid_long_side = g.clamp(8, 512);
    }
    if let Some(c) = req.max_colors {
        opts.max_colors = c.clamp(2, 256);
    }
    if let Some(ao) = req.auto_offset {
        opts.auto_offset = ao;
    }

    tokio::task::spawn_blocking(move || {
        let (src_bytes, orig_stem, prev_sidecar) = if let Some(comma_idx) = trimmed_src.find(',') {
            if trimmed_src.starts_with("data:") {
                use base64::Engine as _;
                let decoded = base64::engine::general_purpose::STANDARD
                    .decode(&trimmed_src[comma_idx + 1..])
                    .map_err(|e| format!("Не удалось декодировать исходное изображение: {e}"))?;
                (decoded, "XAXiX_PixelArt".to_string(), None)
            } else {
                let p = std::path::PathBuf::from(&trimmed_src);
                let bytes = std::fs::read(&p)
                    .map_err(|e| format!("Не удалось прочитать исходный файл: {e}"))?;
                let stem = p
                    .file_stem()
                    .and_then(|s| s.to_str())
                    .unwrap_or("XAXiX_PixelArt")
                    .to_string();
                let sc = crate::gallery::read_generation_sidecar(&p)
                    .or_else(|| crate::gallery::read_png_xaxix_metadata(&p));
                (bytes, stem, sc)
            }
        } else {
            let p = std::path::PathBuf::from(&trimmed_src);
            let bytes = std::fs::read(&p)
                .map_err(|e| format!("Не удалось прочитать исходный файл: {e}"))?;
            let stem = p
                .file_stem()
                .and_then(|s| s.to_str())
                .unwrap_or("XAXiX_PixelArt")
                .to_string();
            let sc = crate::gallery::read_generation_sidecar(&p)
                .or_else(|| crate::gallery::read_png_xaxix_metadata(&p));
            (bytes, stem, sc)
        };

        let rgba = image::load_from_memory(&src_bytes)
            .map_err(|e| format!("Не удалось открыть изображение: {e}"))?
            .to_rgba8();
        let refined = crate::pixel_art_refiner::refine_pixel_art(&rgba, &opts)?;

        let out_dir = ws_root.join("outputs").join("images");
        let _ = std::fs::create_dir_all(&out_dir);
        let suffix = if opts.export_1to1 { "1to1" } else { "px" };
        let candidate_name = format!(
            "{orig_stem}_pixel{}_{suffix}.png",
            refined.stats.grid_width.max(refined.stats.grid_height)
        );
        let (dest_path, final_filename) =
            crate::comfy_client::resolve_unique_output_path(&out_dir, &candidate_name);

        image::DynamicImage::ImageRgba8(refined.image)
            .save(&dest_path)
            .map_err(|e| format!("Не удалось сохранить результат пиксель-арта: {e}"))?;

        let mut new_sidecar = prev_sidecar.unwrap_or_else(|| {
            crate::gallery::GenerationSidecarConfig {
                schema_version: 1,
                app_version: env!("CARGO_PKG_VERSION").to_string(),
                created_at: crate::gallery::current_timestamp_iso(),
                ..Default::default()
            }
        });
        new_sidecar.filename = final_filename.clone();
        new_sidecar.file_path = dest_path.to_string_lossy().to_string();
        new_sidecar.asset_type = "image".to_string();
        new_sidecar.mode = Some("pixel_art_clean".to_string());
        new_sidecar.width = refined.stats.out_width;
        new_sidecar.height = refined.stats.out_height;
        new_sidecar.generation_time_sec =
            Some(((refined.stats.elapsed_ms as f64) / 1000.0 * 100.0).round() / 100.0);

        let _ = crate::gallery::write_generation_sidecar(&dest_path, &new_sidecar);
        let _ = crate::gallery::embed_png_xaxix_metadata(&dest_path, &new_sidecar);

        let asset_id = crate::gallery::register_generated_image_with_engine(
            &ws_root,
            &final_filename,
            &dest_path,
            crate::gallery::AssetType::Image,
            new_sidecar.prompt_ru.clone(),
            new_sidecar.prompt_en.clone(),
            vec![],
            new_sidecar.seed,
            refined.stats.out_width,
            refined.stats.out_height,
            Some("Пиксель-арт (CPU)".to_string()),
        )
        .ok()
        .map(|a| a.id);

        crate::logger::AppLogger::info(
            "pixel_art",
            &format!(
                "Чистка пиксель-арта (CPU): {}×{} → сетка {}×{} ({} цв.) → {}×{} за {} мс → {}",
                refined.stats.src_width,
                refined.stats.src_height,
                refined.stats.grid_width,
                refined.stats.grid_height,
                refined.stats.palette_colors,
                refined.stats.out_width,
                refined.stats.out_height,
                refined.stats.elapsed_ms,
                final_filename
            ),
        );

        Ok(RefinePixelArtResponse {
            output_path: dest_path.to_string_lossy().to_string(),
            output_filename: final_filename,
            asset_id,
            stats: refined.stats,
        })
    })
    .await
    .map_err(|e| format!("Сбой задачи чистки пиксель-арта: {e}"))?
}

#[tauri::command]
pub async fn upscale_image(
    req: UpscaleImageRequest,
    _state: State<'_, AppState>,
    app: AppHandle,
) -> Result<String, String> {
    // 1. Free VRAM from llama.cpp before running upscaler
    let _ = crate::comfy_client::prepare_for_generation_from_app(&app).await;

    let ws_root = std::path::Path::new(&req.workspace_path);
    let clean_source = normalize_comfy_local_path(req.source_path.trim());
    let src_path = std::path::Path::new(clean_source);
    if !src_path.is_file() {
        return Err(format!("Исходный файл не найден: {clean_source}"));
    }

    let (raw_w, raw_h) = crate::gallery::read_image_dimensions(src_path);
    let (src_width, src_height) = if raw_w > 0 && raw_h > 0 {
        (raw_w, raw_h)
    } else {
        (1024, 1024)
    };
    let scale = if req.scale_factor >= 4 { 4u32 } else { 2u32 };
    let want_seedvr2 = req.method.trim().eq_ignore_ascii_case("seedvr2");

    let hw_specs = crate::hardware::detect_hardware();
    let (resolved_upscaler, resolved_seedvr2_unet) = resolve_upscaler_models(
        ws_root,
        &hw_specs.preset.seedvr2_unet,
        want_seedvr2,
    );

    if want_seedvr2 && resolved_seedvr2_unet.is_none() {
        return Err(
            "Модель SeedVR2 не установлена. Скачайте «Суперапскейл SeedVR2» в Настройках → Модели и компоненты, или выберите быстрый метод Nomos."
                .to_string(),
        );
    }

    let max_long_side = if want_seedvr2 {
        if hw_specs.gpu.vram_gb >= 22.0 {
            Some(4096)
        } else if hw_specs.gpu.vram_gb >= 15.0 {
            Some(4096)
        } else {
            Some(2560)
        }
    } else {
        Some(5376)
    };

    let client = ComfyClient::new(None);
    let uploaded_name = resolve_comfy_image_input(&client, clean_source).await?;
    if uploaded_name.is_empty() {
        return Err("Не удалось загрузить изображение в ComfyUI для апскейла.".to_string());
    }

    let resolved_seed = (std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .unwrap_or_default()
        .as_millis() as i64)
        .abs();

    let (graph, target_w, target_h) = crate::workflows_image::build_standalone_upscale_workflow(
        &uploaded_name,
        if want_seedvr2 { "seedvr2" } else { "nomos" },
        scale,
        &resolved_upscaler,
        resolved_seedvr2_unet.as_deref(),
        src_width,
        src_height,
        max_long_side,
        resolved_seed,
    );

    // Inherit metadata from source image if present
    let prev_sidecar = crate::gallery::read_generation_sidecar(src_path);
    let method_tag = if want_seedvr2 { "seedvr2" } else { "nomos" };
    let upscale_mode_tag = format!("{method_tag}_{scale}x");

    let mut new_sidecar = prev_sidecar.clone().unwrap_or_else(|| {
        crate::gallery::GenerationSidecarConfig {
            schema_version: 1,
            app_version: env!("CARGO_PKG_VERSION").to_string(),
            created_at: crate::gallery::current_timestamp_iso(),
            asset_type: "image".to_string(),
            ..Default::default()
        }
    });
    new_sidecar.app_version = env!("CARGO_PKG_VERSION").to_string();
    new_sidecar.created_at = crate::gallery::current_timestamp_iso();
    new_sidecar.generation_time_sec = None;
    new_sidecar.filename = String::new();
    new_sidecar.file_path = String::new();
    new_sidecar.width = target_w;
    new_sidecar.height = target_h;
    new_sidecar.hires_fix = Some(true);
    new_sidecar.hires_upscale_mode = Some(upscale_mode_tag);

    let inherited_asset_type = match new_sidecar.asset_type.as_str() {
        "character_sheet" => crate::gallery::AssetType::CharacterSheet,
        _ => crate::gallery::AssetType::Image,
    };

    let meta = crate::comfy_client::GenerationMetadata {
        prompt_ru: new_sidecar.prompt_ru.clone(),
        prompt_en: new_sidecar.prompt_en.clone(),
        loras: new_sidecar.loras.iter().map(|l| l.filename.clone()).collect(),
        seed: new_sidecar.seed,
        asset_type: Some(inherited_asset_type),
        duration: None,
        width: Some(target_w),
        height: Some(target_h),
        sidecar: Some(new_sidecar.clone()),
        engine: new_sidecar.image_engine.clone(),
        ..Default::default()
    };

    let job_id = format!("upscale_{}", uuid::Uuid::new_v4());
    let client_id = uuid::Uuid::new_v4().to_string();
    let output_dir = ws_root.join("outputs").join("images");

    match client.queue_prompt(&client_id, graph).await {
        Ok(prompt_res) => {
            crate::comfy_client::spawn_comfy_ws_listener(
                app,
                client,
                client_id,
                job_id.clone(),
                prompt_res.prompt_id,
                Some(output_dir),
                Some(meta),
                crate::comfy_client::ComfyJobKind::Upscale,
            );
        }
        Err(e) => {
            return Err(format!("Ошибка отправки задания апскейла в ComfyUI: {e}"));
        }
    }

    Ok(job_id)
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct UpscaleVideoRequest {
    pub workspace_path: String,
    pub source_path: String,
    /// `"rtx_vsr"`, `"fast"` (Nomos), or `"quality"` (SeedVR2)
    pub method: String,
    /// `"fullhd"` (1080p) or `"2x"`
    pub target_preset: String,
}

#[derive(Debug, Default)]
struct ProbedVideoMeta {
    width: u32,
    height: u32,
    fps: f64,
    has_audio: bool,
    duration_sec: Option<f64>,
}

fn probe_video_metadata(ws_root: &std::path::Path, src_path: &std::path::Path) -> ProbedVideoMeta {
    let ffprobe_bin = crate::downloader::resolve_ffprobe_path(ws_root);
    let mut cmd = std::process::Command::new(&ffprobe_bin);
    cmd.args([
        "-v",
        "error",
        "-show_entries",
        "stream=codec_type,width,height,r_frame_rate:format=duration",
        "-of",
        "json",
    ])
    .arg(src_path);
    #[cfg(target_os = "windows")]
    {
        use std::os::windows::process::CommandExt;
        cmd.creation_flags(0x0800_0000); // CREATE_NO_WINDOW
    }

    let mut meta = ProbedVideoMeta {
        width: 1280,
        height: 720,
        fps: 24.0,
        has_audio: false,
        duration_sec: None,
    };

    let Ok(out) = cmd.output() else {
        return meta;
    };
    if !out.status.success() {
        return meta;
    }
    let Ok(val) = serde_json::from_slice::<serde_json::Value>(&out.stdout) else {
        return meta;
    };

    if let Some(dur_str) = val
        .get("format")
        .and_then(|f| f.get("duration"))
        .and_then(|d| d.as_str())
    {
        if let Ok(d) = dur_str.parse::<f64>() {
            if d.is_finite() && d > 0.0 {
                meta.duration_sec = Some(d);
            }
        }
    }

    if let Some(streams) = val.get("streams").and_then(|s| s.as_array()) {
        for s in streams {
            let ctype = s.get("codec_type").and_then(|v| v.as_str()).unwrap_or("");
            if ctype == "video" {
                if let Some(w) = s.get("width").and_then(|v| v.as_u64()) {
                    if w >= 64 {
                        meta.width = w as u32;
                    }
                }
                if let Some(h) = s.get("height").and_then(|v| v.as_u64()) {
                    if h >= 64 {
                        meta.height = h as u32;
                    }
                }
                if let Some(rate) = s.get("r_frame_rate").and_then(|v| v.as_str()) {
                    if let Some((num_s, den_s)) = rate.split_once('/') {
                        if let (Ok(n), Ok(d)) = (num_s.trim().parse::<f64>(), den_s.trim().parse::<f64>()) {
                            if d > 0.0 && (n / d).is_finite() && (n / d) > 1.0 {
                                meta.fps = n / d;
                            }
                        }
                    } else if let Ok(f) = rate.trim().parse::<f64>() {
                        if f.is_finite() && f > 1.0 {
                            meta.fps = f;
                        }
                    }
                }
            } else if ctype == "audio" {
                meta.has_audio = true;
            }
        }
    }

    meta
}

fn stage_video_for_upscale(
    ws_root: &std::path::Path,
    src_path: &std::path::Path,
) -> Result<String, String> {
    let input_dir = ws_root.join("comfyui").join("ComfyUI").join("input");
    std::fs::create_dir_all(&input_dir)
        .map_err(|e| format!("Не удалось создать папку ComfyUI input: {e}"))?;

    let ext = src_path
        .extension()
        .and_then(|e| e.to_str())
        .map(|s| s.to_ascii_lowercase())
        .filter(|s| !s.is_empty())
        .unwrap_or_else(|| "mp4".to_string());

    let mut hash: u32 = 2166136261;
    for b in src_path.to_string_lossy().as_bytes() {
        hash ^= *b as u32;
        hash = hash.wrapping_mul(16777619);
    }
    if let Ok(m) = std::fs::metadata(src_path) {
        for b in m.len().to_le_bytes() {
            hash ^= b as u32;
            hash = hash.wrapping_mul(16777619);
        }
    }

    let dest_name = format!("xaxix_upscale_video_{hash:08x}.{ext}");
    let dest_path = input_dir.join(&dest_name);
    if !dest_path.is_file() {
        std::fs::copy(src_path, &dest_path)
            .map_err(|e| format!("Не удалось подготовить видео для апскейла: {e}"))?;
    }
    Ok(dest_name)
}

#[tauri::command]
pub async fn upscale_video(
    req: UpscaleVideoRequest,
    _state: State<'_, AppState>,
    app: AppHandle,
) -> Result<String, String> {
    // 1. Free VRAM from llama.cpp before running video upscaler
    let _ = crate::comfy_client::prepare_for_generation_from_app(&app).await;

    let ws_root = std::path::Path::new(&req.workspace_path);
    let clean_source = normalize_comfy_local_path(req.source_path.trim());
    let src_path = std::path::Path::new(clean_source);
    if !src_path.is_file() {
        return Err(format!("Исходный видеофайл не найден: {clean_source}"));
    }

    let method = match req.method.trim().to_ascii_lowercase().as_str() {
        "rtx_vsr" | "rtx" => "rtx_vsr",
        "quality" | "seedvr2" => "quality",
        _ => "fast",
    };
    let target_preset = if req.target_preset.trim().eq_ignore_ascii_case("2x") {
        "2x"
    } else {
        "fullhd"
    };

    let hw_specs = crate::hardware::detect_hardware();
    if method == "rtx_vsr" {
        if !(hw_specs.gpu.is_nvidia && hw_specs.gpu.is_rtx_20_plus) {
            return Err(
                "Апскейлер NVIDIA RTX VSR требует видеокарту NVIDIA RTX 20xx или новее. Выберите Nomos или SeedVR2."
                    .to_string(),
            );
        }
        let rtx_node_dir = ws_root
            .join("comfyui")
            .join("ComfyUI")
            .join("custom_nodes")
            .join("ComfyUI_Nvidia_VFX_Nodes");
        let nvvfx_pkg = ws_root
            .join("comfyui")
            .join("python_embeded")
            .join("Lib")
            .join("site-packages")
            .join("nvvfx");
        if !rtx_node_dir.is_dir() || !nvvfx_pkg.is_dir() {
            return Err(
                "Модуль NVIDIA RTX Video Super Resolution не установлен. Скачайте его в Настройках → Модели и компоненты."
                    .to_string(),
            );
        }
    }

    let (resolved_upscaler, resolved_seedvr2_unet) = resolve_upscaler_models(
        ws_root,
        &hw_specs.preset.seedvr2_unet,
        method == "quality",
    );

    if method == "quality" && resolved_seedvr2_unet.is_none() {
        return Err(
            "Модель SeedVR2 не установлена. Скачайте «Суперапскейл SeedVR2» в Настройках → Модели и компоненты, или выберите RTX VSR / Nomos."
                .to_string(),
        );
    }

    let probed = probe_video_metadata(ws_root, src_path);
    let staged_name = stage_video_for_upscale(ws_root, src_path)?;

    let max_long_side = match method {
        "quality" => Some(1920),
        _ => Some(2560),
    };

    let resolved_seed = (std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .unwrap_or_default()
        .as_millis() as i64)
        .abs();

    let wf_params = crate::workflows_video::StandaloneVideoUpscaleParams {
        input_video_filename: staged_name,
        method: method.to_string(),
        target_preset: target_preset.to_string(),
        src_width: probed.width,
        src_height: probed.height,
        fps: probed.fps,
        has_audio: probed.has_audio,
        upscaler_model_name: Some(resolved_upscaler),
        seedvr2_unet: resolved_seedvr2_unet,
        max_long_side,
        seed: resolved_seed,
    };

    let (graph, target_w, target_h) =
        crate::workflows_video::build_standalone_video_upscale_workflow(&wf_params);

    // Inherit metadata from source video (embedded MP4 metadata or .json sidecar)
    let prev_sidecar = crate::gallery::read_generation_sidecar(src_path);
    let upscale_mode_tag = if target_preset == "2x" {
        format!("{method}_2x")
    } else {
        method.to_string()
    };

    let mut new_sidecar = prev_sidecar.clone().unwrap_or_else(|| {
        crate::gallery::GenerationSidecarConfig {
            schema_version: 1,
            app_version: env!("CARGO_PKG_VERSION").to_string(),
            created_at: crate::gallery::current_timestamp_iso(),
            asset_type: "video".to_string(),
            ..Default::default()
        }
    });
    new_sidecar.app_version = env!("CARGO_PKG_VERSION").to_string();
    new_sidecar.created_at = crate::gallery::current_timestamp_iso();
    new_sidecar.asset_type = "video".to_string();
    new_sidecar.generation_time_sec = None;
    new_sidecar.filename = String::new();
    new_sidecar.file_path = String::new();
    new_sidecar.width = target_w;
    new_sidecar.height = target_h;
    new_sidecar.video_upscale_mode = Some(upscale_mode_tag);

    let meta = crate::comfy_client::GenerationMetadata {
        prompt_ru: new_sidecar.prompt_ru.clone(),
        prompt_en: new_sidecar.prompt_en.clone(),
        loras: new_sidecar.loras.iter().map(|l| l.filename.clone()).collect(),
        seed: new_sidecar.seed,
        asset_type: Some(crate::gallery::AssetType::Video),
        duration: probed.duration_sec.or(new_sidecar.duration_sec.map(|d| d as f64)),
        width: Some(target_w),
        height: Some(target_h),
        sidecar: Some(new_sidecar.clone()),
        engine: new_sidecar.image_engine.clone().or_else(|| Some("minimax_h3".to_string())),
        ..Default::default()
    };

    let client = ComfyClient::new(None);
    let job_id = format!("upscale_video_{}", uuid::Uuid::new_v4());
    let client_id = uuid::Uuid::new_v4().to_string();
    let output_dir = ws_root.join("outputs").join("videos");

    match client.queue_prompt(&client_id, graph).await {
        Ok(prompt_res) => {
            crate::comfy_client::spawn_comfy_ws_listener(
                app,
                client,
                client_id,
                job_id.clone(),
                prompt_res.prompt_id,
                Some(output_dir),
                Some(meta),
                crate::comfy_client::ComfyJobKind::Upscale,
            );
        }
        Err(e) => {
            return Err(format!("Ошибка отправки задания апскейла видео в ComfyUI: {e}"));
        }
    }

    Ok(job_id)
}

#[derive(Debug, Clone, Serialize)]
pub struct RemasterVideoInfo {
    pub width: u32,
    pub height: u32,
    pub fps: f64,
    pub duration_sec: Option<f64>,
    pub has_audio: bool,
    pub prompt_en: String,
    pub prompt_ru: String,
    pub is_h3_draft: bool,
}

#[tauri::command]
pub async fn inspect_video_for_remaster(
    workspace_path: String,
    source_path: String,
) -> Result<RemasterVideoInfo, String> {
    let ws_root = std::path::Path::new(&workspace_path);
    let clean_source = normalize_comfy_local_path(source_path.trim());
    let src_path = std::path::Path::new(clean_source);
    if !src_path.is_file() {
        return Err(format!("Видеофайл не найден: {clean_source}"));
    }
    let probed = probe_video_metadata(ws_root, src_path);
    let sidecar = crate::gallery::read_generation_sidecar(src_path);
    let fname_low = src_path
        .file_name()
        .and_then(|s| s.to_str())
        .unwrap_or("")
        .to_ascii_lowercase();
    let is_h3_draft = sidecar
        .as_ref()
        .map(|sc| {
            sc.asset_type.eq_ignore_ascii_case("video")
                || sc
                    .image_engine
                    .as_deref()
                    .map(|e| e.to_ascii_lowercase().contains("minimax"))
                    .unwrap_or(false)
        })
        .unwrap_or(false)
        || fname_low.starts_with("xaxix_video_")
        || fname_low.starts_with("xaxix_remaster_")
        || fname_low.starts_with("xaxix_charswap_");

    Ok(RemasterVideoInfo {
        width: probed.width,
        height: probed.height,
        fps: probed.fps,
        duration_sec: probed
            .duration_sec
            .or_else(|| sidecar.as_ref().and_then(|s| s.duration_sec.map(|d| d as f64))),
        has_audio: probed.has_audio,
        prompt_en: sidecar
            .as_ref()
            .and_then(|s| s.prompt_en.clone())
            .unwrap_or_default(),
        prompt_ru: sidecar
            .as_ref()
            .and_then(|s| s.prompt_ru.clone())
            .unwrap_or_default(),
        is_h3_draft,
    })
}

#[derive(Debug, Clone, Deserialize)]
pub struct RemasterVideo2kRequest {
    pub workspace_path: String,
    pub source_path: String,
    /// `"1080p"` or `"2k"`
    pub target_resolution: String,
    /// `"gentle"` | `"balanced"` | `"max_detail"`
    pub detail_preset: String,
    pub preserve_audio: bool,
    pub prompt_override: Option<String>,
    pub seed: Option<i64>,
}

#[tauri::command]
pub async fn remaster_video_2k(
    req: RemasterVideo2kRequest,
    _state: State<'_, AppState>,
    app: AppHandle,
) -> Result<String, String> {
    // 1. Free VRAM from llama.cpp and unload any previously cached ComfyUI models before 2K Remaster
    let _ = crate::comfy_client::prepare_for_generation_from_app(&app).await;
    if let Ok(http) = reqwest::Client::builder()
        .timeout(std::time::Duration::from_secs(5))
        .build()
    {
        let _ = http
            .post("http://127.0.0.1:8188/free")
            .json(&serde_json::json!({
                "unload_models": true,
                "free_memory": true
            }))
            .send()
            .await;
    }

    let ws_root = std::path::Path::new(&req.workspace_path);
    if !crate::downloader::is_regenerate_2k_installed(&req.workspace_path) {
        return Err(
            "Модуль «Ремастер видео 2K» (Open-H3-Regenerate-2K) не установлен. Нажмите «Установить модуль» в этом разделе или скачайте его в Настройках → Модели и компоненты."
                .to_string(),
        );
    }

    let clean_source = normalize_comfy_local_path(req.source_path.trim());
    let src_path = std::path::Path::new(clean_source);
    if !src_path.is_file() {
        return Err(format!("Исходный видеофайл не найден: {clean_source}"));
    }

    // 2. Resolve MiniMax H3 hardware config — always prefer clean Singularity V2 GGUF (NO Pika LoRA, NO CodecOPSD)
    let specs = crate::hardware::detect_hardware();
    let vram_gb = specs.gpu.vram_gb;
    let is_nvidia = specs.gpu.is_nvidia;
    let is_rtx50 = specs.gpu.supports_nvfp4 || specs.gpu.name.to_lowercase().contains("rtx 50");
    let mut hw_config = resolve_video_hardware_config(vram_gb, is_nvidia, is_rtx50);
    // Optional Fast Video VAE (INT8 ConvRot): user-controlled toggle in Settings
    let use_int8_vae = crate::downloader::load_workspace_config(&req.workspace_path)
        .map(|c| c.video_vae_int8_enabled)
        .unwrap_or(false)
        && crate::downloader::is_video_vae_int8_installed(&req.workspace_path);
    if use_int8_vae {
        hw_config.video_vae_filename = crate::workflows_video::VIDEO_VAE_INT8.to_string();
        crate::logger::AppLogger::info(
            "remaster_2k",
            "Включён быстрый видео-кодек MiniMax H3 (INT8 VAE)",
        );
    }
    // Only offload non-NVFP4 text encoders to CPU on low-VRAM (<= 10 GB) GPUs;
    // NVFP4 AWQ is a Blackwell GPU format and runs 100x faster on GPU (~1-2s vs ~5 min on CPU).
    if vram_gb <= 10.5 && !hw_config.text_encoder_filename.to_ascii_lowercase().contains("nvfp4") {
        hw_config.text_encoder_offload_cpu = true;
    }

    let ws_minimax_dir = ws_root.join("models").join("minimax");
    if let Some((unet_file, is_clean)) =
        crate::workflows_video::resolve_clean_base_video_unet_for_remaster(
            &ws_minimax_dir,
            &specs.gpu,
        )
    {
        hw_config.unet_filename = unet_file.to_string();
        if !is_clean {
            crate::logger::AppLogger::warn(
                "remaster_2k",
                "Чистая база Singularity V3/V2 не найдена — используется 18+ модель (для лучшего качества ремастера рекомендуется Singularity V3/V2).",
            );
        } else {
            crate::logger::AppLogger::info(
                "remaster_2k",
                &format!("Ремастер 2K принудительно использует чистую базу: {unet_file}"),
            );
        }
    } else {
        return Err(
            "Базовая видеомодель MiniMax H3 не установлена. Установите модуль «Видео (MiniMax H3)» в Мастере установки."
                .to_string(),
        );
    }

    let probed = probe_video_metadata(ws_root, src_path);
    let staged_name = stage_video_for_upscale(ws_root, src_path)?;
    let prev_sidecar = crate::gallery::read_generation_sidecar(src_path);

    let is_2k = req.target_resolution.trim().eq_ignore_ascii_case("2k");
    let detail_preset = match req.detail_preset.trim().to_ascii_lowercase().as_str() {
        "gentle" => "gentle",
        "max_detail" => "max_detail",
        _ => "balanced",
    };

    let prompt_for_model = req
        .prompt_override
        .as_deref()
        .map(str::trim)
        .filter(|s| !s.is_empty())
        .map(str::to_string)
        .or_else(|| {
            prev_sidecar
                .as_ref()
                .and_then(|s| s.prompt_en.as_deref())
                .map(|p| p.trim().to_string())
                .filter(|s| !s.is_empty())
        })
        .unwrap_or_default();

    let fname_low = src_path
        .file_name()
        .and_then(|s| s.to_str())
        .unwrap_or("")
        .to_ascii_lowercase();
    let is_h3_draft = prev_sidecar.is_some()
        || fname_low.starts_with("xaxix_video_")
        || fname_low.starts_with("xaxix_remaster_")
        || fname_low.starts_with("xaxix_charswap_");

    let resolved_seed = req.seed.filter(|&s| s > 0).unwrap_or_else(|| {
        (std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .unwrap_or_default()
            .as_millis() as i64)
            .abs()
    });

    let regen_lora_rel = crate::loras::resolve_lora_comfy_path(
        &req.workspace_path,
        crate::workflows_video::REGENERATE_2K_LORA,
    );

    let wf_params = crate::workflows_video::Regenerate2kParams {
        input_video_filename: staged_name,
        hw_config: hw_config.clone(),
        regenerate_lora_path: regen_lora_rel.clone(),
        target_resolution: if is_2k { "2k" } else { "1080p" }.to_string(),
        detail_preset: detail_preset.to_string(),
        prompt: prompt_for_model.clone(),
        preserve_audio: req.preserve_audio,
        has_audio: probed.has_audio,
        src_width: probed.width,
        src_height: probed.height,
        is_h3_draft,
        low_vram_tiling: vram_gb <= 12.5,
        seed: resolved_seed,
        filename_prefix: None,
    };

    let (mut graph, target_w, target_h) =
        crate::workflows_video::build_regenerate_2k_workflow(&wf_params);
    crate::loras::resolve_workflow_lora_paths(&req.workspace_path, &mut graph);

    let mut new_sidecar = prev_sidecar.clone().unwrap_or_else(|| {
        crate::gallery::GenerationSidecarConfig {
            schema_version: 1,
            app_version: env!("CARGO_PKG_VERSION").to_string(),
            created_at: crate::gallery::current_timestamp_iso(),
            asset_type: "video".to_string(),
            ..Default::default()
        }
    });
    new_sidecar.app_version = env!("CARGO_PKG_VERSION").to_string();
    new_sidecar.created_at = crate::gallery::current_timestamp_iso();
    new_sidecar.asset_type = "video".to_string();
    new_sidecar.generation_time_sec = None;
    new_sidecar.filename = String::new();
    new_sidecar.file_path = String::new();
    new_sidecar.width = target_w;
    new_sidecar.height = target_h;
    new_sidecar.seed = Some(resolved_seed);
    if !prompt_for_model.is_empty() {
        new_sidecar.prompt_en = Some(prompt_for_model.clone());
    }
    new_sidecar.video_upscale_mode = Some(if is_2k {
        "regenerate_2k".to_string()
    } else {
        "regenerate_1080p".to_string()
    });

    let meta = crate::comfy_client::GenerationMetadata {
        prompt_ru: new_sidecar.prompt_ru.clone(),
        prompt_en: new_sidecar.prompt_en.clone(),
        loras: new_sidecar.loras.iter().map(|l| l.filename.clone()).collect(),
        seed: new_sidecar.seed,
        asset_type: Some(crate::gallery::AssetType::Video),
        duration: probed
            .duration_sec
            .or(new_sidecar.duration_sec.map(|d| d as f64)),
        width: Some(target_w),
        height: Some(target_h),
        sidecar: Some(new_sidecar.clone()),
        engine: Some("minimax_h3".to_string()),
        ..Default::default()
    };

    let client = ComfyClient::new(None);
    let job_id = format!("remaster_2k_{}", uuid::Uuid::new_v4());
    let output_dir = ws_root.join("outputs").join("videos");

    // Auto-segment long videos according to GPU VRAM tier (8 / 10 / 12 / 16 / 24 / 32+ GB)
    // and target resolution (1080p vs 2K) so each pass stays inside VRAM without WDDM swap.
    let total_dur = probed.duration_sec.unwrap_or(0.0);
    let (max_single_pass_sec, chunk_sec) = resolve_remaster_chunk_policy(vram_gb, is_2k);
    if total_dur > max_single_pass_sec {
        let segments = compute_remaster_segments(total_dur, chunk_sec);
        crate::logger::AppLogger::info(
            "remaster_2k",
            &format!(
                "Запуск сегментированного Ремастера 2K ({} сегм. по ~{:.1}с для {:.0} ГБ VRAM, всего {:.1}с): {}x{} -> {}x{} ({}, preset={}, audio={})",
                segments.len(),
                chunk_sec,
                vram_gb,
                total_dur,
                probed.width,
                probed.height,
                target_w,
                target_h,
                if is_2k { "2K" } else { "1080p" },
                detail_preset,
                req.preserve_audio && probed.has_audio
            ),
        );

        let app_clone = app.clone();
        let job_id_clone = job_id.clone();
        let ws_path_buf = ws_root.to_path_buf();
        let src_path_buf = src_path.to_path_buf();
        let ws_path_str = req.workspace_path.clone();
        let detail_preset_str = detail_preset.to_string();
        let preserve_audio = req.preserve_audio && probed.has_audio;
        let low_vram_tiling = vram_gb <= 12.5;
        let target_res_str = if is_2k { "2k" } else { "1080p" }.to_string();

    tauri::async_runtime::spawn(async move {
            use tauri::Emitter;
            let started_at = std::time::Instant::now();
            let job_short: String = job_id_clone
                .chars()
                .rev()
                .take(8)
                .collect::<String>()
                .chars()
                .rev()
                .collect();
            let ffmpeg_bin = crate::downloader::resolve_ffmpeg_path(&ws_path_buf);
            let input_dir = ws_path_buf.join("comfyui").join("ComfyUI").join("input");
            let comfy_out_dir = ws_path_buf.join("outputs").join("images");
            let tmp_dir = ws_path_buf
                .join("downloads")
                .join(format!("remaster_tmp_{job_short}"));
            let _ = std::fs::create_dir_all(&input_dir);
            let _ = std::fs::create_dir_all(&tmp_dir);
            let _ = std::fs::create_dir_all(&output_dir);

            let mut staged_seg_files: Vec<std::path::PathBuf> = Vec::new();
            let mut rendered_seg_files: Vec<std::path::PathBuf> = Vec::new();
            let total_segs = segments.len();

            let emit_prog = |phase: String, percent: f32, step: u32, total_steps: u32| {
                let _ = app_clone.emit(
                    "comfy-progress",
                    crate::comfy_client::ComfyProgressPayload {
                        job_id: job_id_clone.clone(),
                        prompt_id: job_id_clone.clone(),
                        node: None,
                        step,
                        total_steps,
                        phase,
                        percent,
                        preview: None,
                    },
                );
            };

            let emit_err = |msg: String| {
                crate::logger::AppLogger::error("remaster_2k", &msg);
                let _ = app_clone.emit(
                    "comfy-error",
                    crate::comfy_client::ComfyErrorPayload {
                        job_id: job_id_clone.clone(),
                        prompt_id: job_id_clone.clone(),
                        error: msg,
                    },
                );
            };

            // Step 1: Frame-accurate slice into 24fps segments via ffmpeg (-ss after -i for exact boundaries,
            // keeping segment audio when present so OpenH3RegenRefineLatent preserves lip-sync).
            emit_prog(
                format!("Нарезка видео на {total_segs} сегментов по ~{chunk_sec:.1} сек..."),
                2.0,
                0,
                0,
            );
            for (idx, (start_s, dur_s)) in segments.iter().enumerate() {
                let seg_name = format!("remaster_seg_{job_short}_{:02}.mp4", idx + 1);
                let seg_path = input_dir.join(&seg_name);
                let mut cmd = std::process::Command::new(&ffmpeg_bin);
                cmd.args(["-y", "-i"])
                    .arg(&src_path_buf)
                    .args([
                        "-ss",
                        &format!("{start_s:.3}"),
                        "-t",
                        &format!("{dur_s:.3}"),
                        "-r",
                        "24",
                        "-c:v",
                        "libx264",
                        "-crf",
                        "14",
                        "-preset",
                        "veryfast",
                        "-pix_fmt",
                        "yuv420p",
                    ]);
                if probed.has_audio {
                    cmd.args(["-c:a", "aac", "-b:a", "192k"]);
                } else {
                    cmd.arg("-an");
                }
                cmd.arg(&seg_path);
                #[cfg(target_os = "windows")]
                {
                    use std::os::windows::process::CommandExt;
                    cmd.creation_flags(0x0800_0000);
                }
                let out = cmd.output();
                if !out.as_ref().map(|o| o.status.success()).unwrap_or(false) {
                    let stderr = out
                        .map(|o| String::from_utf8_lossy(&o.stderr).to_string())
                        .unwrap_or_else(|e| e.to_string());
                    for f in &staged_seg_files {
                        let _ = std::fs::remove_file(f);
                    }
                    let _ = std::fs::remove_dir_all(&tmp_dir);
                    emit_err(format!("Ошибка нарезки сегмента {} через ffmpeg: {}", idx + 1, stderr.trim()));
                    return;
                }
                staged_seg_files.push(seg_path);
            }

            // Step 2: Run Open-H3-Regenerate-2K sequentially per 5s segment
            for (idx, seg_in_path) in staged_seg_files.iter().enumerate() {
                let seg_num = idx + 1;
                let seg_in_name = seg_in_path
                    .file_name()
                    .and_then(|s| s.to_str())
                    .unwrap_or_default()
                    .to_string();

                // Free VRAM before each segment so UNet + 5s activations fit cleanly
                if let Ok(http) = reqwest::Client::builder()
                    .timeout(std::time::Duration::from_secs(5))
                    .build()
                {
                    let _ = http
                        .post("http://127.0.0.1:8188/free")
                        .json(&serde_json::json!({
                            "unload_models": true,
                            "free_memory": true
                        }))
                        .send()
                        .await;
                }

                let seg_prefix = format!("XAXiX_Remaster_Seg_{job_short}_{seg_num:02}");
                let seg_params = crate::workflows_video::Regenerate2kParams {
                    input_video_filename: seg_in_name,
                    hw_config: hw_config.clone(),
                    regenerate_lora_path: regen_lora_rel.clone(),
                    target_resolution: target_res_str.clone(),
                    detail_preset: detail_preset_str.clone(),
                    prompt: prompt_for_model.clone(),
                    preserve_audio: false, // Full original audio muxed cleanly at the end
                    has_audio: probed.has_audio, // Feed segment audio to RefineLatent for lip-sync!
                    src_width: probed.width,
                    src_height: probed.height,
                    is_h3_draft,
                    low_vram_tiling,
                    seed: resolved_seed,
                    filename_prefix: Some(seg_prefix),
                };
                let (mut seg_graph, _, _) =
                    crate::workflows_video::build_regenerate_2k_workflow(&seg_params);
                crate::loras::resolve_workflow_lora_paths(&ws_path_str, &mut seg_graph);

                let seg_client_id = uuid::Uuid::new_v4().to_string();
                let prompt_res = match client.queue_prompt(&seg_client_id, seg_graph).await {
                    Ok(r) => r,
                    Err(e) => {
                        for f in &staged_seg_files {
                            let _ = std::fs::remove_file(f);
                        }
                        let _ = std::fs::remove_dir_all(&tmp_dir);
                        emit_err(format!("Ошибка отправки сегмента {seg_num}/{total_segs} в ComfyUI: {e}"));
                        return;
                    }
                };

                let base_pct = (idx as f32 / total_segs as f32) * 92.0 + 3.0;
                let span_pct = 92.0 / total_segs as f32;
                emit_prog(
                    format!("Сегмент {seg_num}/{total_segs} · Подготовка видео..."),
                    base_pct,
                    0,
                    0,
                );

                let outputs = match crate::comfy_client::wait_for_prompt_with_progress(
                    &client,
                    &seg_client_id,
                    &prompt_res.prompt_id,
                    Some("Ремастер 2K (генерация)"),
                    |step, total_steps, phase, frac| {
                        let pct = (base_pct + frac.clamp(0.0, 1.0) * span_pct).min(96.0);
                        let label = if total_steps > 0 && step > 0 {
                            format!("Сегмент {seg_num}/{total_segs} · {phase} ({step}/{total_steps})")
                        } else {
                            format!("Сегмент {seg_num}/{total_segs} · {phase}")
                        };
                        emit_prog(label, pct, step, total_steps);
                    },
                )
                .await
                {
                    Ok(items) => items,
                    Err(e) => {
                        for f in &staged_seg_files {
                            let _ = std::fs::remove_file(f);
                        }
                        let _ = std::fs::remove_dir_all(&tmp_dir);
                        emit_err(format!("Сегмент {seg_num}/{total_segs}: {e}"));
                        return;
                    }
                };

                let Some(first_out) = outputs.first() else {
                    for f in &staged_seg_files {
                        let _ = std::fs::remove_file(f);
                    }
                    let _ = std::fs::remove_dir_all(&tmp_dir);
                    emit_err(format!("Сегмент {seg_num}/{total_segs} не вернул видеофайл."));
                    return;
                };

                // Locate rendered segment file in ComfyUI output dir and move into tmp_dir
                let seg_out_local = tmp_dir.join(format!("seg_{seg_num:02}.mp4"));
                let direct_out = if first_out.subfolder.is_empty() {
                    comfy_out_dir.join(&first_out.filename)
                } else {
                    comfy_out_dir.join(&first_out.subfolder).join(&first_out.filename)
                };
                if direct_out.is_file() {
                    if std::fs::rename(&direct_out, &seg_out_local).is_err() {
                        match std::fs::copy(&direct_out, &seg_out_local) {
                            Ok(_) => {
                                let _ = std::fs::remove_file(&direct_out);
                            }
                            Err(copy_err) => {
                                for f in &staged_seg_files {
                                    let _ = std::fs::remove_file(f);
                                }
                                let _ = std::fs::remove_dir_all(&tmp_dir);
                                emit_err(format!(
                                    "Не удалось скопировать готовый сегмент {seg_num}/{total_segs}: {copy_err}"
                                ));
                                return;
                            }
                        }
                    }
                } else if let Ok(bytes) = client
                    .view_image(
                        &first_out.filename,
                        Some(first_out.subfolder.as_str()),
                        Some(first_out.r#type.as_str()),
                    )
                    .await
                {
                    let _ = std::fs::write(&seg_out_local, bytes);
                }

                if !seg_out_local.is_file() {
                    for f in &staged_seg_files {
                        let _ = std::fs::remove_file(f);
                    }
                    let _ = std::fs::remove_dir_all(&tmp_dir);
                    emit_err(format!("Не удалось сохранить готовый сегмент {seg_num}/{total_segs}."));
                    return;
                }
                rendered_seg_files.push(seg_out_local);
            }

            // Step 3: Lossless concat + mux original audio track via ffmpeg
            emit_prog("Склейка сегментов и наложение оригинального звука...".to_string(), 97.0, 0, 0);
            let concat_list_path = tmp_dir.join("concat.txt");
            let concat_body: String = rendered_seg_files
                .iter()
                .map(|p| {
                    let clean = p.to_string_lossy().replace('\\', "/").replace('\'', "'\\''");
                    format!("file '{clean}'\n")
                })
                .collect();
            if let Err(e) = std::fs::write(&concat_list_path, concat_body) {
                for f in &staged_seg_files {
                    let _ = std::fs::remove_file(f);
                }
                let _ = std::fs::remove_dir_all(&tmp_dir);
                emit_err(format!("Ошибка создания списка склейки ffmpeg: {e}"));
                return;
            }

            let (final_dest, final_filename) = crate::comfy_client::resolve_unique_output_path(
                &output_dir,
                "XAXiX_Remaster_2K_00001_.mp4",
            );

            let mut concat_cmd = std::process::Command::new(&ffmpeg_bin);
            concat_cmd
                .args(["-y", "-fflags", "+genpts", "-f", "concat", "-safe", "0", "-i"])
                .arg(&concat_list_path);
            if preserve_audio {
                concat_cmd
                    .arg("-i")
                    .arg(&src_path_buf)
                    .args([
                        "-map", "0:v:0", "-map", "1:a:0",
                        "-c:v", "libx264", "-crf", "16", "-preset", "fast", "-pix_fmt", "yuv420p", "-r", "24",
                        "-c:a", "aac", "-b:a", "192k", "-shortest", "-movflags", "+faststart",
                    ]);
            } else {
                concat_cmd.args([
                    "-c:v", "libx264", "-crf", "16", "-preset", "fast", "-pix_fmt", "yuv420p", "-r", "24",
                    "-an", "-movflags", "+faststart",
                ]);
            }
            concat_cmd.arg(&final_dest);
            #[cfg(target_os = "windows")]
            {
                use std::os::windows::process::CommandExt;
                concat_cmd.creation_flags(0x0800_0000);
            }
            let concat_res = concat_cmd.output();

            // Clean up all temporary segment files regardless of concat outcome
            for f in &staged_seg_files {
                let _ = std::fs::remove_file(f);
            }
            let _ = std::fs::remove_dir_all(&tmp_dir);

            if !concat_res.as_ref().map(|o| o.status.success()).unwrap_or(false)
                || !final_dest.is_file()
            {
                let stderr = concat_res
                    .map(|o| String::from_utf8_lossy(&o.stderr).to_string())
                    .unwrap_or_else(|e| e.to_string());
                emit_err(format!("Ошибка финальной склейки MP4 через ffmpeg: {}", stderr.trim()));
                return;
            }

            // Step 4: Poster, Gallery registration & embedded MP4 metadata
            let elapsed_sec = started_at.elapsed().as_secs_f64();
            let posters_dir = output_dir.join("posters");
            let _ = std::fs::create_dir_all(&posters_dir);
            let stem = final_dest
                .file_stem()
                .and_then(|s| s.to_str())
                .unwrap_or("remaster");
            let poster_path = posters_dir.join(format!("{stem}_poster.png"));
            let thumb_opt = if crate::comfy_client::extract_video_poster_with_bin(
                &ffmpeg_bin,
                &final_dest,
                &poster_path,
            )
            .is_ok()
                && poster_path.exists()
            {
                Some(poster_path.to_string_lossy().to_string())
            } else {
                None
            };

            let params_json = serde_json::json!({
                "width": target_w,
                "height": target_h,
                "loras": meta.loras,
            });
            let asset_id = crate::gallery::register_generated_video(
                &ws_path_buf,
                &final_dest.to_string_lossy(),
                meta.prompt_ru.as_deref().unwrap_or_default(),
                meta.prompt_en.as_deref().unwrap_or_default(),
                meta.seed,
                meta.duration,
                thumb_opt,
                Some(params_json),
            )
            .ok()
            .map(|r| r.id);

            if let Some(mut sidecar) = meta.sidecar {
                sidecar.filename = final_filename.clone();
                sidecar.file_path = final_dest.to_string_lossy().to_string();
                sidecar.created_at = crate::gallery::current_timestamp_iso();
                sidecar.generation_time_sec = Some(elapsed_sec);
                if let Err(e) = crate::gallery::embed_video_xaxix_metadata(
                    &ws_path_buf,
                    &final_dest,
                    &sidecar,
                ) {
                    crate::logger::AppLogger::warn(
                        "remaster_2k",
                        &format!("Не удалось вшить метаданные в MP4 ({e}), сохраняю sidecar JSON."),
                    );
                    let _ = crate::gallery::write_generation_sidecar(&final_dest, &sidecar);
                }
            }

            crate::logger::AppLogger::info(
                "remaster_2k",
                &format!(
                    "Сегментированный Ремастер 2K завершён за {:.1}с -> {}",
                    elapsed_sec,
                    final_dest.display()
                ),
            );

            let _ = app_clone.emit(
                "comfy-complete",
                crate::comfy_client::ComfyCompletePayload {
                    job_id: job_id_clone.clone(),
                    prompt_id: job_id_clone,
                    output_filename: Some(final_filename.clone()),
                    output_path: Some(final_dest.to_string_lossy().to_string()),
                    asset_id,
                    images: vec![crate::comfy_client::ComfyOutputImage {
                        filename: final_filename,
                        subfolder: String::new(),
                        r#type: "output".to_string(),
                        format: None,
                    }],
                },
            );
        });

        return Ok(job_id);
    }

    crate::logger::AppLogger::info(
        "remaster_2k",
        &format!(
            "Запуск Ремастера 2K (1 проход, {:.1}с): {}x{} -> {}x{} ({}, preset={}, audio={})",
            total_dur,
            probed.width,
            probed.height,
            target_w,
            target_h,
            if is_2k { "2K" } else { "1080p" },
            detail_preset,
            req.preserve_audio && probed.has_audio
        ),
    );

    let client_id = uuid::Uuid::new_v4().to_string();

    match client.queue_prompt(&client_id, graph).await {
        Ok(prompt_res) => {
            crate::comfy_client::spawn_comfy_ws_listener(
                app,
                client,
                client_id,
                job_id.clone(),
                prompt_res.prompt_id,
                Some(output_dir),
                Some(meta),
                crate::comfy_client::ComfyJobKind::Remaster,
            );
        }
        Err(e) => {
            return Err(format!("Ошибка отправки задания Ремастера 2K в ComfyUI: {e}"));
        }
    }

    Ok(job_id)
}

/// Resolves `(max_single_pass_sec, chunk_sec)` for Open-H3-Regenerate-2K according to
/// GPU VRAM tier (8 / 10 / 12 / 16 / 24 / 32+ GB) and target resolution (`1080p` vs `2K`).
fn resolve_remaster_chunk_policy(vram_gb: f64, is_2k: bool) -> (f64, f64) {
    if vram_gb >= 30.0 {
        // 32+ GB VRAM (RTX 5090, etc.)
        if is_2k { (10.5, 8.0) } else { (15.5, 10.0) }
    } else if vram_gb >= 22.0 {
        // 24 GB VRAM (RTX 3090 / 4090 / 7900 XTX)
        if is_2k { (6.0, 5.0) } else { (10.5, 8.0) }
    } else if vram_gb >= 15.0 {
        // 16 GB VRAM (RTX 5060 Ti / 4060 Ti / 4080 / 5070 Ti)
        if is_2k { (3.5, 3.0) } else { (5.8, 5.0) }
    } else if vram_gb >= 11.5 {
        // 12 GB VRAM (RTX 3060 / 4070 / 5070)
        if is_2k { (2.8, 2.5) } else { (4.2, 3.5) }
    } else if vram_gb >= 9.5 {
        // 10 GB VRAM (RTX 3080 10GB)
        if is_2k { (2.4, 2.0) } else { (3.5, 3.0) }
    } else {
        // 8 GB VRAM (RTX 3070 / 4060 / RX 7600)
        if is_2k { (2.2, 2.0) } else { (3.0, 2.5) }
    }
}

/// Splits a video duration into `chunk_sec` segments (merging any tiny trailing tail `< 1.5s`
/// into the previous segment so every chunk has enough frames for MiniMax H3's `17k + 5` grid).
fn compute_remaster_segments(total_duration: f64, chunk_sec: f64) -> Vec<(f64, f64)> {
    let chunk = chunk_sec.max(2.0);
    if !total_duration.is_finite() || total_duration <= chunk + 0.8 {
        return vec![(0.0, total_duration.max(0.1))];
    }
    let mut segs: Vec<(f64, f64)> = Vec::new();
    let mut cursor = 0.0;
    while cursor < total_duration {
        let remaining = total_duration - cursor;
        if remaining <= chunk + 1.5 {
            segs.push((cursor, remaining));
            break;
        }
        segs.push((cursor, chunk));
        cursor += chunk;
    }
    segs
}

/// VRAM-tiered limits and chunk sizes (`17k + 5` @ 24 fps) for Character Swap in Video.
#[derive(Debug, Clone, Serialize)]
pub struct CharacterSwapLimits {
    pub vram_gb: f64,
    pub is_nvidia: bool,
    pub max_duration_06mp: f64,
    pub max_duration_10mp: f64,
    pub default_megapixels: f64,
    pub default_duration_sec: f64,
    pub chunk_frames_06mp: u32,
    pub chunk_frames_10mp: u32,
    pub chunk_sec_06mp: f64,
    pub chunk_sec_10mp: f64,
}

/// Resolves safe clip duration, VRAM-tiered `17k + 5` chunk frames and defaults by GPU VRAM tier.
pub fn resolve_character_swap_limits(vram_gb: f64, is_nvidia: bool) -> CharacterSwapLimits {
    let (max06, max10, def_mp, def_dur, f06, f10) = if !is_nvidia {
        // AMD ROCm on Windows: tighter 17k+5 chunks and safer 0.4 MP default on 16 GB to avoid TDR timeouts
        if vram_gb >= 22.0 {
            (10.0, 8.0, 0.6, 6.0, 192u32, 141u32)
        } else if vram_gb >= 15.0 {
            (8.0, 5.0, 0.4, 5.0, 141u32, 90u32)
        } else if vram_gb >= 11.0 {
            (6.0, 4.0, 0.6, 4.0, 107u32, 73u32)
        } else {
            (4.0, 3.0, 0.6, 3.0, 73u32, 56u32)
        }
    } else if vram_gb >= 30.0 {
        (14.0, 14.0, 1.0, 10.0, 311u32, 277u32)
    } else if vram_gb >= 22.0 {
        (14.0, 12.0, 1.0, 8.0, 277u32, 226u32)
    } else if vram_gb >= 15.0 {
        (12.0, 8.0, 0.6, 6.0, 226u32, 158u32)
    } else if vram_gb >= 11.0 {
        (8.0, 5.0, 0.6, 5.0, 158u32, 107u32)
    } else if vram_gb >= 9.5 {
        (6.0, 4.0, 0.6, 5.0, 124u32, 73u32)
    } else {
        (5.0, 3.0, 0.6, 4.0, 90u32, 56u32)
    };
    CharacterSwapLimits {
        vram_gb,
        is_nvidia,
        max_duration_06mp: max06,
        max_duration_10mp: max10,
        default_megapixels: def_mp,
        default_duration_sec: def_dur,
        chunk_frames_06mp: f06,
        chunk_frames_10mp: f10,
        chunk_sec_06mp: ((f06 as f64 / 24.0) * 100.0).round() / 100.0,
        chunk_sec_10mp: ((f10 as f64 / 24.0) * 100.0).round() / 100.0,
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct NormalizedPoint {
    pub x: f64,
    pub y: f64,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct NormalizedBbox {
    pub x1: f64,
    pub y1: f64,
    pub x2: f64,
    pub y2: f64,
}

#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct CharacterSwapMaskInput {
    pub target_prompt: Option<String>,
    pub people: Option<u32>,
    pub hold_frames: Option<u32>,
    pub extra_prompt: Option<String>,
    #[serde(default)]
    pub positive_points: Vec<NormalizedPoint>,
    #[serde(default)]
    pub negative_points: Vec<NormalizedPoint>,
    pub bbox: Option<NormalizedBbox>,
    pub exclude_mask_data_url: Option<String>,
}

async fn resolve_character_swap_mask_options(
    client: &ComfyClient,
    src_w: u32,
    src_h: u32,
    megapixels: f64,
    track_hands: bool,
    input: Option<&CharacterSwapMaskInput>,
) -> Result<crate::workflows_video::CharacterSwapMaskOptions, String> {
    let mut opts = crate::workflows_video::CharacterSwapMaskOptions::default();
    if !track_hands {
        opts.extra_prompt = None;
    }
    let Some(inp) = input else {
        return Ok(opts);
    };

    if let Some(tp) = inp.target_prompt.as_deref().map(str::trim).filter(|s| !s.is_empty()) {
        opts.target_prompt = tp.to_string();
    }
    if let Some(p) = inp.people {
        opts.people = p.min(16);
    }
    if let Some(hf) = inp.hold_frames {
        opts.hold_frames = hf.min(24);
    }
    if let Some(ref ep) = inp.extra_prompt {
        let trimmed = ep.trim();
        if trimmed.is_empty() || trimmed.eq_ignore_ascii_case("none") {
            opts.extra_prompt = None;
        } else {
            opts.extra_prompt = Some(trimmed.to_string());
        }
    }

    let (sam_w, sam_h) =
        crate::workflows_video::compute_sam3_frame_dimensions(src_w, src_h, megapixels);
    let to_px = |pt: &NormalizedPoint| -> serde_json::Value {
        let x = (pt.x.clamp(0.0, 1.0) * (sam_w.saturating_sub(1) as f64)).round() as i32;
        let y = (pt.y.clamp(0.0, 1.0) * (sam_h.saturating_sub(1) as f64)).round() as i32;
        serde_json::json!({ "x": x, "y": y })
    };

    let mut pos_arr: Vec<serde_json::Value> = inp.positive_points.iter().map(to_px).collect();
    let mut neg_arr: Vec<serde_json::Value> = inp.negative_points.iter().map(to_px).collect();

    // If user drew a bounding box, convert to 5 interior positive points + 4 outer-margin negative points
    if let Some(ref b) = inp.bbox {
        let x1 = b.x1.min(b.x2).clamp(0.0, 1.0);
        let x2 = b.x1.max(b.x2).clamp(0.0, 1.0);
        let y1 = b.y1.min(b.y2).clamp(0.0, 1.0);
        let y2 = b.y1.max(b.y2).clamp(0.0, 1.0);
        if (x2 - x1) >= 0.02 && (y2 - y1) >= 0.02 {
            let cx = (x1 + x2) * 0.5;
            let cy = (y1 + y2) * 0.5;
            let dx = (x2 - x1) * 0.25;
            let dy = (y2 - y1) * 0.25;
            for (px, py) in [
                (cx, cy),
                (cx - dx, cy - dy),
                (cx + dx, cy - dy),
                (cx - dx, cy + dy),
                (cx + dx, cy + dy),
            ] {
                pos_arr.push(to_px(&NormalizedPoint { x: px, y: py }));
            }
            let mx = 0.03;
            let my = 0.03;
            for (nx, ny) in [
                ((x1 - mx).max(0.0), (y1 - my).max(0.0)),
                ((x2 + mx).min(1.0), (y1 - my).max(0.0)),
                ((x1 - mx).max(0.0), (y2 + my).min(1.0)),
                ((x2 + mx).min(1.0), (y2 + my).min(1.0)),
            ] {
                if nx < x1 || nx > x2 || ny < y1 || ny > y2 {
                    neg_arr.push(to_px(&NormalizedPoint { x: nx, y: ny }));
                }
            }
        }
    }

    if !pos_arr.is_empty() {
        opts.positive_coords_json = Some(serde_json::Value::Array(pos_arr).to_string());
    }
    if !neg_arr.is_empty() {
        opts.negative_coords_json = Some(serde_json::Value::Array(neg_arr).to_string());
    }

    if let Some(raw_mask) = inp
        .exclude_mask_data_url
        .as_deref()
        .map(str::trim)
        .filter(|s| !s.is_empty())
    {
        let uploaded = resolve_comfy_image_input(client, raw_mask).await?;
        if !uploaded.is_empty() {
            opts.exclude_mask_filename = Some(uploaded);
        }
    }

    Ok(opts)
}

#[derive(Debug, Clone, Serialize)]
pub struct SwapVideoInfo {
    pub width: u32,
    pub height: u32,
    pub fps: f64,
    pub duration_sec: Option<f64>,
    pub has_audio: bool,
    pub megapixels: f64,
    pub limits: CharacterSwapLimits,
}

#[tauri::command]
pub async fn inspect_video_for_swap(
    workspace_path: String,
    source_path: String,
) -> Result<SwapVideoInfo, String> {
    let ws_root = std::path::Path::new(&workspace_path);
    let clean_source = normalize_comfy_local_path(source_path.trim());
    let src_path = std::path::Path::new(clean_source);
    if !src_path.is_file() {
        return Err(format!("Видеофайл не найден: {clean_source}"));
    }
    let probed = probe_video_metadata(ws_root, src_path);
    let sidecar = crate::gallery::read_generation_sidecar(src_path);
    let specs = crate::hardware::detect_hardware();
    let limits = resolve_character_swap_limits(specs.gpu.vram_gb, specs.gpu.is_nvidia);
    let mp = (probed.width as f64 * probed.height as f64) / 1_000_000.0;
    Ok(SwapVideoInfo {
        width: probed.width,
        height: probed.height,
        fps: probed.fps,
        duration_sec: probed
            .duration_sec
            .or_else(|| sidecar.as_ref().and_then(|s| s.duration_sec.map(|d| d as f64))),
        has_audio: probed.has_audio,
        megapixels: (mp * 100.0).round() / 100.0,
        limits,
    })
}

/// Extracts a single PNG frame from `src_path` at `start_sec` via ffmpeg (`CREATE_NO_WINDOW`)
/// into `<workspace>/downloads/<prefix>_<uuid>.png`.
fn extract_single_video_frame(
    ws_root: &std::path::Path,
    src_path: &std::path::Path,
    start_sec: f64,
    prefix: &str,
) -> Result<String, String> {
    if !src_path.is_file() {
        return Err(format!("Видеофайл не найден: {}", src_path.display()));
    }
    let temp_dir = ws_root.join("temp").join("charswap");
    let _ = std::fs::create_dir_all(&temp_dir);
    let out_file = temp_dir.join(format!("{}_{}.png", prefix, uuid::Uuid::new_v4()));

    let ffmpeg_bin = crate::downloader::resolve_ffmpeg_path(ws_root);
    let seek_s = if start_sec.is_finite() && start_sec > 0.0 {
        start_sec
    } else {
        0.0
    };
    let mut cmd = std::process::Command::new(&ffmpeg_bin);
    #[cfg(target_os = "windows")]
    {
        use std::os::windows::process::CommandExt;
        cmd.creation_flags(0x0800_0000);
    }
    cmd.args([
        "-y",
        "-ss",
        &format!("{seek_s:.3}"),
        "-i",
        &src_path.to_string_lossy(),
        "-frames:v",
        "1",
        "-q:v",
        "2",
        &out_file.to_string_lossy(),
    ]);
    let output = cmd
        .output()
        .map_err(|e| format!("Не удалось запустить ffmpeg для извлечения кадра: {e}"))?;
    if !output.status.success() || !out_file.is_file() {
        let stderr = String::from_utf8_lossy(&output.stderr);
        return Err(format!(
            "ffmpeg не смог извлечь кадр на {seek_s:.2}с: {}",
            stderr.lines().last().unwrap_or("неизвестная ошибка")
        ));
    }
    Ok(out_file.to_string_lossy().to_string())
}

#[tauri::command]
pub async fn extract_swap_first_frame(
    workspace_path: String,
    source_path: String,
    start_sec: f64,
) -> Result<String, String> {
    let ws = workspace_path.clone();
    let src = normalize_comfy_local_path(source_path.trim()).to_string();
    tokio::task::spawn_blocking(move || {
        extract_single_video_frame(
            std::path::Path::new(&ws),
            std::path::Path::new(&src),
            start_sec,
            "charswap_frame",
        )
    })
    .await
    .map_err(|e| format!("Ошибка извлечения кадра: {e}"))?
}

/// Prioritizes `Q5_K_M` over `Q6_K` on AMD 12–16 GB GPUs to reduce VRAM offload and avoid 60s TDR timeouts.
pub fn resolve_character_swap_singularity_candidates(
    vram_gb: f64,
    is_nvidia: bool,
) -> Vec<&'static str> {
    if !is_nvidia && vram_gb >= 11.5 && vram_gb < 22.0 {
        vec![
            crate::workflows_video::UNET_SINGULARITY_V2_Q5_K_M,
            crate::workflows_video::UNET_SINGULARITY_V2_Q6_K,
            crate::workflows_video::UNET_SINGULARITY_V2_Q4_K_M,
            crate::workflows_video::UNET_SINGULARITY_V2_Q3_K_M,
        ]
    } else {
        let (rec_sing_fname, _, _) = crate::workflows_video::resolve_singularity_v2_unet(vram_gb);
        vec![
            rec_sing_fname,
            crate::workflows_video::UNET_SINGULARITY_V2_Q6_K,
            crate::workflows_video::UNET_SINGULARITY_V2_Q5_K_M,
            crate::workflows_video::UNET_SINGULARITY_V2_Q4_K_M,
            crate::workflows_video::UNET_SINGULARITY_V2_Q3_K_M,
        ]
    }
}

/// Builds a pure positive editing prompt for Character Swap Step 3 (First Frame) without
/// facial-hair words or negations that cause beard/stubble leakage from source actors.
pub fn build_swap_first_frame_prompt(
    char_desc: &str,
    scene_desc: &str,
    is_face_only: bool,
    use_qwen21: bool,
) -> String {
    let (img1, img2) = if use_qwen21 {
        ("<image1>", "<image2>")
    } else {
        ("image 1", "image 2")
    };
    let clean_char = {
        let t = char_desc.trim();
        if t.is_empty() {
            format!("the character from {img2}")
        } else {
            t.to_string()
        }
    };
    let scene_extra = {
        let t = scene_desc.trim();
        if t.is_empty() {
            String::new()
        } else {
            format!(" Scene context: {t}.")
        }
    };
    if is_face_only {
        format!(
            "Face and identity swap on {img1}. Replace the face, head, and hair of the person in {img1} strictly with {clean_char} from {img2}, transferring 100% of {img2}'s exact facial identity, bone structure, smooth or natural skin complexion, age, gender presentation, eyes, nose, lips, jawline, and hairstyle. Match {img1}'s exact head rotation (yaw, pitch, tilt), eye gaze direction, and facial expression. Keep the exact body posture, clothing, framing, background, shadows, and lighting from {img1}.{scene_extra}"
        )
    } else {
        format!(
            "Edit {img1}. Keep the exact body pose, arm positions, raised hands, finger gesture, head angle, eye gaze direction, and facial expression of the person in {img1}. Completely replace the person in {img1} — their face, hair, skin complexion, age, gender presentation, body, and entire outfit — with {clean_char} from {img2} wearing the exact clothing shown in {img2}. Keep the exact background, surrounding objects, camera framing, and natural lighting from {img1}.{scene_extra}"
        )
    }
}

/// If `src_path` looks like a 3x2 `CharacterSheet` collage (e.g. `1536x1024`), crops the top-left
/// front portrait panel (with a 2% inset margin) into `out_path` and returns `Ok(true)`.
pub fn crop_charsheet_front_portrait(
    src_path: &std::path::Path,
    out_path: &std::path::Path,
) -> Result<bool, String> {
    let fname = src_path
        .file_name()
        .and_then(|s| s.to_str())
        .unwrap_or("")
        .to_ascii_lowercase();
    if !fname.contains("charactersheet") && !fname.contains("char_sheet") {
        return Ok(false);
    }
    let img = image::open(src_path)
        .map_err(|e| format!("Не удалось открыть карту персонажа для вырезки портрета: {e}"))?;
    let w = img.width();
    let h = img.height();
    let aspect = w as f64 / h.max(1) as f64;
    if w < 900 || h < 600 || !(1.25..=1.85).contains(&aspect) {
        return Ok(false);
    }
    let cell_w = w / 3;
    let cell_h = h / 2;
    let x0 = cell_w * 2 / 100;
    let y0 = cell_h * 2 / 100;
    let cw = (cell_w * 96 / 100).max(1);
    let ch = (cell_h * 96 / 100).max(1);
    let cropped = img.crop_imm(x0, y0, cw, ch);
    if let Some(parent) = out_path.parent() {
        let _ = std::fs::create_dir_all(parent);
    }
    cropped
        .save(out_path)
        .map_err(|e| format!("Не удалось сохранить вырезанный портрет из карты персонажа: {e}"))?;
    Ok(true)
}

#[derive(Debug, Clone, Deserialize)]
pub struct GenerateSwapFirstFrameRequest {
    pub workspace_path: String,
    pub source_video_path: String,
    pub start_sec: f64,
    pub character_image_path: String,
    pub character_description: Option<String>,
    pub scene_description: Option<String>,
    /// `"full"` (replace entire character: face, hair, body & outfit) | `"face"` (face/hair only, keep original outfit)
    pub swap_scope: Option<String>,
    pub seed: Option<i64>,
}

/// Automatically creates a Pose- & Camera-locked First Frame showing the target hero inside the
/// source video's first frame using `Qwen-Image-2.1` (primary) or `FLUX Klein 9B` (fallback).
#[tauri::command]
pub async fn generate_swap_first_frame(
    req: GenerateSwapFirstFrameRequest,
    state: State<'_, AppState>,
    app: AppHandle,
) -> Result<String, String> {
    let _ = crate::comfy_client::prepare_for_generation_from_app(&app).await;
    if let Ok(http) = reqwest::Client::builder()
        .timeout(std::time::Duration::from_secs(4))
        .build()
    {
        let _ = http
            .post("http://127.0.0.1:8188/free")
            .json(&serde_json::json!({ "unload_models": true, "free_memory": true }))
            .send()
            .await;
    }

    let ws_root = std::path::Path::new(&req.workspace_path);
    let clean_video = normalize_comfy_local_path(req.source_video_path.trim()).to_string();
    let clean_char = normalize_comfy_local_path(req.character_image_path.trim()).to_string();
    if !std::path::Path::new(&clean_video).is_file() {
        return Err(format!("Исходное видео не найдено: {clean_video}"));
    }
    if !std::path::Path::new(&clean_char).is_file() {
        return Err(format!("Изображение персонажа не найдено: {clean_char}"));
    }

    // 1. Extract exact first frame of the selected segment
    let ws_for_extract = req.workspace_path.clone();
    let vid_for_extract = clean_video.clone();
    let start_s = req.start_sec;
    let extracted_frame_path = tokio::task::spawn_blocking(move || {
        extract_single_video_frame(
            std::path::Path::new(&ws_for_extract),
            std::path::Path::new(&vid_for_extract),
            start_s,
            "charswap_src_frame0",
        )
    })
    .await
    .map_err(|e| format!("Ошибка извлечения первого кадра: {e}"))??;

    // 2. Resolve image model: Qwen-Image-2.1 (best identity + pose editing) -> fallback FLUX Klein 9B
    let specs = crate::hardware::detect_hardware();
    let preset = &specs.preset;
    let model_exists_in_ws = |filename: &str| -> bool {
        let base = ws_root.join("models");
        base.join("diffusion_models").join(filename).is_file()
            || base.join("unet").join(filename).is_file()
    };

    let qwen_candidate = [&preset.qwen21_unet, QWEN21_UNET]
        .iter()
        .find(|m| model_exists_in_ws(m))
        .map(|s| (*s).to_string());

    let (use_qwen21, resolved_model, resolved_clip, resolved_vae, resolved_steps) =
        if let Some(qm) = qwen_candidate {
            let clip = [
                preset.qwen21_clip.as_str(),
                QWEN21_CLIP_INT8,
                QWEN21_CLIP_W4A8,
                "qwen3vl_8b_fp8_heretic.safetensors",
            ]
            .iter()
            .find(|c| ws_root.join("models").join("clip").join(c).is_file())
            .map(|s| (*s).to_string())
            .unwrap_or_else(|| preset.qwen21_clip.clone());
            let vae = if ws_root.join("models").join("vae").join(&preset.qwen21_vae).is_file() {
                preset.qwen21_vae.clone()
            } else {
                QWEN21_VAE.to_string()
            };
            (true, qm, clip, vae, 8u32)
        } else {
            let fm = [
                preset.flux2_unet.as_str(),
                "flux-2-klein-9b-Q6_K.gguf",
                "flux-2-klein-9b-Q4_K_M.gguf",
                FLUX2_KLEIN_UNET,
            ]
            .iter()
            .find(|m| model_exists_in_ws(m))
            .map(|s| (*s).to_string())
            .ok_or_else(|| {
                "Для автосоздания первого кадра требуется фото-модель Qwen-Image-2.1 или FLUX Klein 9B. Установите её в Мастере установки или загрузите свой первый кадр вручную.".to_string()
            })?;
            let clip = if ws_root.join("models").join("clip").join(&preset.flux2_clip).is_file() {
                preset.flux2_clip.clone()
            } else {
                FLUX2_KLEIN_CLIP.to_string()
            };
            let vae = if ws_root.join("models").join("vae").join(&preset.flux2_vae).is_file() {
                preset.flux2_vae.clone()
            } else {
                FLUX2_KLEIN_VAE.to_string()
            };
            (false, fm, clip, vae, 4u32)
        };

    // 3. Compute output dimensions matching the source video aspect ratio (~1024px long side)
    let probed = probe_video_metadata(ws_root, std::path::Path::new(&clean_video));
    let (src_w, src_h) = (probed.width.max(256), probed.height.max(256));
    let align = if use_qwen21 { 32u32 } else { 64u32 };
    let scale = 1024.0 / (src_w.max(src_h) as f64);
    let raw_w = ((src_w as f64 * scale).round() as u32).max(512);
    let raw_h = ((src_h as f64 * scale).round() as u32).max(512);
    let out_w = ((raw_w + align / 2) / align) * align;
    let out_h = ((raw_h + align / 2) / align) * align;

    // 4. Start ComfyUI & upload [extracted_frame, character_image]
    if let Err(e) = state
        .comfy
        .ensure_started(&req.workspace_path, &state.processes, app.clone())
        .await
    {
        return Err(format!("Не удалось запустить ComfyUI: {e}"));
    }
    if let Ok(http) = reqwest::Client::builder()
        .timeout(std::time::Duration::from_secs(5))
        .build()
    {
        let _ = http
            .post("http://127.0.0.1:8188/free")
            .json(&serde_json::json!({ "unload_models": true, "free_memory": true }))
            .send()
            .await;
    }
    if use_qwen21 {
        crate::comfy::ensure_qwen21_nodes_available("http://127.0.0.1:8188").await?;
    }

    let client = ComfyClient::new(None);
    let uploaded_frame = resolve_comfy_image_input(&client, &extracted_frame_path).await?;
    let cropped_portrait_path = ws_root
        .join("temp")
        .join("charswap")
        .join("charsheet_front_portrait.png");
    let char_for_first_frame = match crop_charsheet_front_portrait(
        std::path::Path::new(&clean_char),
        &cropped_portrait_path,
    ) {
        Ok(true) => {
            crate::logger::AppLogger::info(
                "char_swap",
                "[char_swap] Извлечён крупный анфас из 6-ракурсной карты персонажа для 1-го кадра",
            );
            cropped_portrait_path.to_string_lossy().to_string()
        }
        _ => clean_char.clone(),
    };
    let uploaded_char = resolve_comfy_image_input(&client, &char_for_first_frame).await?;

    let is_face_only = req
        .swap_scope
        .as_deref()
        .map(|s| s.trim().eq_ignore_ascii_case("face"))
        .unwrap_or(false);

    let edit_prompt = build_swap_first_frame_prompt(
        req.character_description.as_deref().unwrap_or(""),
        req.scene_description.as_deref().unwrap_or(""),
        is_face_only,
        use_qwen21,
    );

    let resolved_seed = req.seed.filter(|&s| s > 0).unwrap_or_else(|| {
        (std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .unwrap_or_default()
            .as_millis() as i64)
            .abs()
    });

    let common = CommonGenParams {
        prompt: edit_prompt.clone(),
        negative_prompt: None,
        width: out_w,
        height: out_h,
        steps: resolved_steps,
        cfg: 1.0,
        sampler: "euler".to_string(),
        scheduler: "simple".to_string(),
        seed: resolved_seed,
        hires_fix: false,
        tiled_vae: specs.gpu.vram_gb <= 10.5,
        hires_max_long_side: None,
        selected_loras: Vec::new(),
        model_filename: resolved_model.clone(),
        image_engine: Some(if use_qwen21 {
            "qwen_21".to_string()
        } else {
            "flux2_klein_9b".to_string()
        }),
        nag_strength: None,
        transparent_bg: false,
    };

    let ref_params = Ref2ImgParams {
        common,
        reference_images: vec![uploaded_frame, uploaded_char],
        denoise: 0.72,
    };

    let mut graph = build_ref2img_workflow_with_models(
        &ref_params,
        &resolved_model,
        &resolved_clip,
        &resolved_vae,
    );
    // Tag SaveImage filename_prefix as intermediate Character Swap first frame
    if let Some(obj) = graph.as_object_mut() {
        for node in obj.values_mut() {
            if node.get("class_type").and_then(|v| v.as_str()) == Some("SaveImage") {
                if let Some(inputs) = node.get_mut("inputs").and_then(|v| v.as_object_mut()) {
                    inputs.insert(
                        "filename_prefix".to_string(),
                        serde_json::json!("XAXiX_CharSwap_FirstFrame"),
                    );
                }
            }
        }
    }
    crate::loras::resolve_workflow_lora_paths(&req.workspace_path, &mut graph);

    let client_id = uuid::Uuid::new_v4().to_string();
    let job_id = format!("charswap_ff_{}", &client_id[..8]);
    let output_dir = ws_root.join("temp").join("charswap");
    let _ = std::fs::create_dir_all(&output_dir);

    crate::logger::AppLogger::info(
        "char_swap",
        &format!(
            "Автосоздание первого кадра ({}, {}x{}, {} шагов)",
            if use_qwen21 { "Qwen-Image-2.1" } else { "FLUX Klein 9B" },
            out_w,
            out_h,
            resolved_steps
        ),
    );

    match client.queue_prompt(&client_id, graph).await {
        Ok(prompt_res) => {
            crate::comfy_client::spawn_comfy_ws_listener(
                app,
                client,
                client_id,
                job_id.clone(),
                prompt_res.prompt_id,
                Some(output_dir),
                None,
                crate::comfy_client::ComfyJobKind::ImageEdit,
            );
        }
        Err(e) => {
            return Err(format!(
                "Ошибка отправки генерации первого кадра в ComfyUI: {e}"
            ));
        }
    }

    Ok(job_id)
}

#[derive(Debug, Clone, Deserialize)]
pub struct CharacterSwapMaskPreviewRequest {
    pub workspace_path: String,
    pub source_video_path: String,
    pub megapixels: f64,
    pub start_sec: f64,
    pub duration_sec: f64,
    pub sam_threshold: f64,
    pub track_hands: bool,
    pub blur: f64,
    pub mask_input: Option<CharacterSwapMaskInput>,
}

/// Fast (~3–8s) SAM 3.1 + Grey Mannequin preview without loading MiniMax H3 UNet.
/// Saves preview MP4 into `temp/charswap/` (`meta: None`) so it does not clutter Gallery.
#[tauri::command]
pub async fn preview_character_swap_mask(
    req: CharacterSwapMaskPreviewRequest,
    state: State<'_, AppState>,
    app: AppHandle,
) -> Result<String, String> {
    if !crate::downloader::is_character_swap_installed(&req.workspace_path) {
        return Err(
            "Модуль «Замена персонажа» (SAM 3.1 + nodesai-swap) не установлен. Нажмите «Установить модуль» в этом разделе или скачайте его в Настройках → Модели и компоненты."
                .to_string(),
        );
    }

    let ws_root = std::path::Path::new(&req.workspace_path);
    let clean_source = normalize_comfy_local_path(req.source_video_path.trim());
    let src_path = std::path::Path::new(clean_source);
    if !src_path.is_file() {
        return Err(format!("Исходный видеофайл не найден: {clean_source}"));
    }

    if let Err(e) = state
        .comfy
        .ensure_started(&req.workspace_path, &state.processes, app.clone())
        .await
    {
        return Err(format!("Не удалось запустить ComfyUI: {e}"));
    }
    if let Ok(http) = reqwest::Client::builder()
        .timeout(std::time::Duration::from_secs(5))
        .build()
    {
        let _ = http
            .post("http://127.0.0.1:8188/free")
            .json(&serde_json::json!({ "unload_models": true, "free_memory": true }))
            .send()
            .await;
    }

    let client = ComfyClient::new(None);
    let probed = probe_video_metadata(ws_root, src_path);
    let staged_video = stage_video_for_upscale(ws_root, src_path)?;
    let mask_options = resolve_character_swap_mask_options(
        &client,
        probed.width,
        probed.height,
        req.megapixels,
        req.track_hands,
        req.mask_input.as_ref(),
    )
    .await?;

    let wf_params = crate::workflows_video::CharacterSwapMaskPreviewParams {
        input_video_filename: staged_video,
        megapixels: req.megapixels,
        start_sec: req.start_sec,
        duration_sec: req.duration_sec.min(14.0),
        sam_threshold: req.sam_threshold,
        track_hands: req.track_hands,
        blur: req.blur,
        mask_options,
    };
    let graph = crate::workflows_video::build_character_swap_mask_preview_workflow(&wf_params);

    let client_id = uuid::Uuid::new_v4().to_string();
    let job_id = format!("charswap_mask_{}", &client_id[..8]);
    let output_dir = ws_root.join("temp").join("charswap");
    let _ = std::fs::create_dir_all(&output_dir);

    crate::logger::AppLogger::info(
        "char_swap",
        &format!(
            "Быстрая проверка маски SAM 3.1 (start={:.1}с, dur={:.1}с, mp={:.2}, thresh={:.2}, hands={})",
            req.start_sec, req.duration_sec, req.megapixels, req.sam_threshold, req.track_hands
        ),
    );

    match client.queue_prompt(&client_id, graph).await {
        Ok(prompt_res) => {
            crate::comfy_client::spawn_comfy_ws_listener(
                app,
                client,
                client_id,
                job_id.clone(),
                prompt_res.prompt_id,
                Some(output_dir),
                None,
                crate::comfy_client::ComfyJobKind::CharSwap,
            );
        }
        Err(e) => {
            return Err(format!("Ошибка запуска проверки маски SAM 3.1 в ComfyUI: {e}"));
        }
    }

    Ok(job_id)
}

#[derive(Debug, Clone, Deserialize)]
pub struct CharacterSwapRequest {
    pub workspace_path: String,
    pub source_video_path: String,
    pub character_image_path: String,
    pub first_frame_path: Option<String>,
    pub megapixels: f64,
    pub start_sec: f64,
    pub duration_sec: f64,
    pub sam_threshold: f64,
    pub track_hands: bool,
    pub headroom: f64,
    pub blur: f64,
    pub grow: Option<u32>,
    /// `"moving"` | `"shot"` | `"whole"`
    pub mask_mode: String,
    pub preserve_audio: bool,
    pub character_description: Option<String>,
    pub scene_description: Option<String>,
    pub steps: Option<u32>,
    pub seed: Option<i64>,
    pub mask_input: Option<CharacterSwapMaskInput>,
    /// `"full"` (entire body + outfit) | `"face"` (face & hair only)
    pub swap_scope: Option<String>,
    /// `"mask"` (SAM 3.1 + grey mannequin) | `"ref2va_lora"` (maskless Ref2VA + Character Swap v1.5 LoRA)
    pub swap_method: Option<String>,
    /// Experimental: enable CodecOPSD reference-video compression on the grey mannequin
    pub enable_codecopsd: Option<bool>,
    /// Smart Gate: pause after segment 1 so user can verify look/mask before continuing 2..N
    pub pause_after_first_segment: Option<bool>,
}

/// Planned frame-accurate segment on MiniMax H3's `17k + 5` @ 24 fps grid.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct CharSwapSegmentState {
    pub index: usize,
    pub start_frame: u32,
    pub num_frames: u32,
    pub start_sec: f64,
    pub duration_sec: f64,
    pub overlap_trim_frames: u32,
    pub is_scene_cut: bool,
    /// `"pending"` | `"running"` | `"done"` | `"failed"` | `"skipped"`
    pub status: String,
    pub output_path: Option<String>,
    pub elapsed_sec: Option<f64>,
    pub seed: i64,
    pub error: Option<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct CharSwapBatchProgressPayload {
    pub batch_id: String,
    pub job_id: String,
    /// `"preparing"` | `"running"` | `"awaiting_checkpoint"` | `"concatenating"` | `"completed"` | `"cancelled"` | `"failed"`
    pub status: String,
    pub current_segment: usize,
    pub total_segments: usize,
    pub phase: String,
    pub step: u32,
    pub total_steps: u32,
    pub segment_percent: f64,
    pub overall_percent: f64,
    pub elapsed_sec: f64,
    pub eta_sec: Option<f64>,
    pub segments: Vec<CharSwapSegmentState>,
    pub final_output_path: Option<String>,
    pub error: Option<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct CharSwapBatchManifest {
    pub batch_id: String,
    pub workspace_path: String,
    pub source_video_path: String,
    pub character_image_path: String,
    pub first_frame_path: Option<String>,
    pub megapixels: f64,
    pub start_sec: f64,
    pub duration_sec: f64,
    pub sam_threshold: f64,
    pub track_hands: bool,
    pub headroom: f64,
    pub blur: f64,
    pub grow: u32,
    pub mask_mode: String,
    pub preserve_audio: bool,
    pub has_audio: bool,
    pub character_description: String,
    pub scene_description: String,
    pub steps: u32,
    #[serde(default = "default_swap_scope")]
    pub swap_scope: String,
    #[serde(default = "default_swap_method")]
    pub swap_method: String,
    #[serde(default)]
    pub enable_codecopsd: bool,
    pub mask_input: Option<CharacterSwapMaskInput>,
    pub segments: Vec<CharSwapSegmentState>,
    pub final_output_path: Option<String>,
}

fn default_swap_scope() -> String {
    "full".to_string()
}

fn default_swap_method() -> String {
    "mask".to_string()
}

struct CharSwapBatchControl {
    /// 0 = running, 1 = continue, 2 = save_partial, 3 = cancel
    signal: std::sync::atomic::AtomicU8,
    notify: tokio::sync::Notify,
}

impl CharSwapBatchControl {
    fn new() -> Self {
        Self {
            signal: std::sync::atomic::AtomicU8::new(0),
            notify: tokio::sync::Notify::new(),
        }
    }
    fn current(&self) -> u8 {
        self.signal.load(std::sync::atomic::Ordering::SeqCst)
    }
    fn set(&self, val: u8) {
        self.signal.store(val, std::sync::atomic::Ordering::SeqCst);
        self.notify.notify_waiters();
    }
}

fn charswap_batch_controls() -> &'static std::sync::Mutex<std::collections::HashMap<String, std::sync::Arc<CharSwapBatchControl>>> {
    static CONTROLS: std::sync::OnceLock<
        std::sync::Mutex<std::collections::HashMap<String, std::sync::Arc<CharSwapBatchControl>>>,
    > = std::sync::OnceLock::new();
    CONTROLS.get_or_init(|| std::sync::Mutex::new(std::collections::HashMap::new()))
}

/// Computes exact `17k + 5` @ 24 fps segments covering `[start_sec, start_sec + duration_sec]`
/// with 0 dropped and 0 duplicated frames (uses tail-overlap trim on the final segment).
pub fn compute_charswap_segments(
    start_sec: f64,
    duration_sec: f64,
    vram_gb: f64,
    megapixels: f64,
    base_seed: i64,
) -> Vec<CharSwapSegmentState> {
    compute_charswap_segments_with_cap(start_sec, duration_sec, vram_gb, megapixels, base_seed, None)
}

/// Same as `compute_charswap_segments`, with an optional upper cap on frames per chunk
/// (used by maskless `ref2va_lora` where full ref_video + target video double attention memory).
pub fn compute_charswap_segments_with_cap(
    start_sec: f64,
    duration_sec: f64,
    vram_gb: f64,
    megapixels: f64,
    base_seed: i64,
    max_frames_cap: Option<u32>,
) -> Vec<CharSwapSegmentState> {
    let lim = resolve_character_swap_limits(vram_gb, true);
    let mut max_chunk_frames = if megapixels >= 0.9 {
        lim.chunk_frames_10mp
    } else {
        lim.chunk_frames_06mp
    }
    .max(22);
    if let Some(cap) = max_frames_cap {
        max_chunk_frames = max_chunk_frames.min(cap.max(22));
    }

    let start_frame_base = (start_sec.max(0.0) * 24.0).round() as u32;
    let total_frames = ((duration_sec.max(0.5) * 24.0).floor() as u32).max(5);

    let mut segs: Vec<CharSwapSegmentState> = Vec::new();
    let mut cursor = 0u32;
    let mut idx = 1usize;

    while cursor < total_frames {
        let rem = total_frames - cursor;
        if rem >= max_chunk_frames {
            let sf = start_frame_base + cursor;
            segs.push(CharSwapSegmentState {
                index: idx,
                start_frame: sf,
                num_frames: max_chunk_frames,
                start_sec: (sf as f64 / 24.0 * 100.0).round() / 100.0,
                duration_sec: (max_chunk_frames as f64 / 24.0 * 100.0).round() / 100.0,
                overlap_trim_frames: 0,
                is_scene_cut: false,
                status: "pending".to_string(),
                output_path: None,
                elapsed_sec: None,
                seed: base_seed.wrapping_add((idx as i64 - 1) * 1009),
                error: None,
            });
            cursor += max_chunk_frames;
            idx += 1;
        } else {
            // Tail segment: snap UP to next `17k + 5` grid (<= max_chunk_frames) and shift start back
            let snapped = if rem <= 5 {
                22u32.min(total_frames).max(5)
            } else {
                let k = (rem - 5 + 16) / 17;
                (k * 17 + 5).min(max_chunk_frames)
            };
            let snapped = if snapped > total_frames {
                // Single tiny clip: floor to largest valid `17k + 5 <= total_frames`
                if total_frames >= 5 {
                    ((total_frames - 5) / 17) * 17 + 5
                } else {
                    5
                }
            } else {
                snapped
            };
            let seg_start_rel = total_frames.saturating_sub(snapped);
            let overlap = cursor.saturating_sub(seg_start_rel);
            let sf = start_frame_base + seg_start_rel;
            segs.push(CharSwapSegmentState {
                index: idx,
                start_frame: sf,
                num_frames: snapped,
                start_sec: (sf as f64 / 24.0 * 100.0).round() / 100.0,
                duration_sec: (snapped as f64 / 24.0 * 100.0).round() / 100.0,
                overlap_trim_frames: overlap,
                is_scene_cut: false,
                status: "pending".to_string(),
                output_path: None,
                elapsed_sec: None,
                seed: base_seed.wrapping_add((idx as i64 - 1) * 1009),
                error: None,
            });
            break;
        }
    }
    segs
}

/// Fast CPU scene-cut detector via `ffmpeg` (<1s) returning cut timestamps in seconds.
fn detect_scene_cuts_ffmpeg(
    ffmpeg_bin: &std::path::Path,
    src_path: &std::path::Path,
    start_sec: f64,
    duration_sec: f64,
) -> Vec<f64> {
    let mut cmd = std::process::Command::new(ffmpeg_bin);
    #[cfg(target_os = "windows")]
    {
        use std::os::windows::process::CommandExt;
        cmd.creation_flags(0x0800_0000);
    }
    cmd.args([
        "-ss",
        &format!("{:.3}", start_sec.max(0.0)),
        "-t",
        &format!("{:.3}", duration_sec.max(1.0)),
        "-i",
        &src_path.to_string_lossy(),
        "-vf",
        "scale=320:-2,select='gt(scene,0.32)',showinfo",
        "-f",
        "null",
        "-",
    ]);
    let Ok(out) = cmd.output() else {
        return Vec::new();
    };
    let stderr = String::from_utf8_lossy(&out.stderr);
    let mut cuts = Vec::new();
    for line in stderr.lines() {
        if let Some(pos) = line.find("pts_time:") {
            let rest = &line[pos + 9..];
            let tok = rest.split_whitespace().next().unwrap_or("");
            if let Ok(t) = tok.parse::<f64>() {
                cuts.push(start_sec + t);
            }
        }
    }
    cuts
}

fn build_charswap_segment_audio_filter(start_s: f64, dur_s: f64) -> String {
    format!("atrim=start={start_s:.4}:duration={dur_s:.4},asetpts=PTS-STARTPTS,apad=whole_dur={dur_s:.4}")
}

/// Slices a single 24 fps CFR segment `[start_frame, start_frame + num_frames)` via ffmpeg.
fn slice_charswap_segment_ffmpeg(
    ffmpeg_bin: &std::path::Path,
    src_path: &std::path::Path,
    out_path: &std::path::Path,
    start_frame: u32,
    num_frames: u32,
    has_audio: bool,
) -> Result<(), String> {
    let start_s = start_frame as f64 / 24.0;
    // Pad +2 frames (+ tpad clone for the final video boundary) so LoadVideo always delivers
    // >= num_frames to NodesSwapPrepare and never rounds down by -17 frames (0.71s).
    let padded_end_frame = start_frame + num_frames + 2;
    let dur_s = (num_frames as f64 + 3.0) / 24.0;
    let mut cmd = std::process::Command::new(ffmpeg_bin);
    #[cfg(target_os = "windows")]
    {
        use std::os::windows::process::CommandExt;
        cmd.creation_flags(0x0800_0000);
    }
    cmd.args(["-y", "-i"])
        .arg(src_path)
        .args([
            "-vf",
            &format!(
                "fps=24,tpad=stop_mode=clone:stop_duration=0.15,trim=start_frame={}:end_frame={},setpts=PTS-STARTPTS",
                start_frame,
                padded_end_frame
            ),
            "-c:v",
            "libx264",
            "-crf",
            "14",
            "-preset",
            "veryfast",
            "-pix_fmt",
            "yuv420p",
        ]);
    if has_audio {
        cmd.args([
            "-af",
            &build_charswap_segment_audio_filter(start_s, dur_s),
            "-c:a",
            "aac",
            "-b:a",
            "192k",
        ]);
    } else {
        cmd.arg("-an");
    }
    cmd.arg(out_path);
    let out = cmd
        .output()
        .map_err(|e| format!("Не удалось запустить ffmpeg для нарезки сегмента: {e}"))?;
    if !out.status.success() || !out_path.is_file() {
        let stderr = String::from_utf8_lossy(&out.stderr);
        return Err(format!(
            "Ошибка нарезки сегмента ffmpeg: {}",
            stderr.lines().last().unwrap_or("unknown")
        ));
    }
    Ok(())
}

/// Concatenates completed segments (applying tail `overlap_trim_frames` if needed) and muxes
/// the original full audio track cleanly from `source_video_path`, then registers in Gallery.
fn finalize_charswap_concat_and_register(
    ws_root: &std::path::Path,
    batch_dir: &std::path::Path,
    manifest: &CharSwapBatchManifest,
    completed_segs: &[&CharSwapSegmentState],
    elapsed_total_sec: f64,
    built_prompt: &str,
) -> Result<(String, String), String> {
    if completed_segs.is_empty() {
        return Err("Нет готовых отрезков для склейки.".to_string());
    }
    let ffmpeg_bin = crate::downloader::resolve_ffmpeg_path(ws_root);
    let mut concat_inputs: Vec<std::path::PathBuf> = Vec::with_capacity(completed_segs.len());

    for seg in completed_segs {
        let Some(ref path_str) = seg.output_path else {
            continue;
        };
        let seg_path = std::path::PathBuf::from(path_str);
        if !seg_path.is_file() {
            continue;
        }
        if seg.overlap_trim_frames > 0 {
            let trimmed_path = batch_dir.join(format!("seg_{:02}_trimmed.mp4", seg.index));
            let mut trim_cmd = std::process::Command::new(&ffmpeg_bin);
            #[cfg(target_os = "windows")]
            {
                use std::os::windows::process::CommandExt;
                trim_cmd.creation_flags(0x0800_0000);
            }
            trim_cmd
                .args(["-y", "-i"])
                .arg(&seg_path)
                .args([
                    "-vf",
                    &format!("trim=start_frame={},setpts=PTS-STARTPTS", seg.overlap_trim_frames),
                    "-an",
                    "-c:v",
                    "libx264",
                    "-crf",
                    "14",
                    "-preset",
                    "veryfast",
                    "-pix_fmt",
                    "yuv420p",
                ])
                .arg(&trimmed_path);
            let out = trim_cmd
                .output()
                .map_err(|e| format!("Ошибка обрезки стыка ffmpeg: {e}"))?;
            if out.status.success() && trimmed_path.is_file() {
                concat_inputs.push(trimmed_path);
            } else {
                concat_inputs.push(seg_path);
            }
        } else {
            concat_inputs.push(seg_path);
        }
    }

    if concat_inputs.is_empty() {
        return Err("Файлы готовых отрезков не найдены на диске.".to_string());
    }

    let output_dir = ws_root.join("outputs").join("videos");
    let _ = std::fs::create_dir_all(&output_dir);
    let (final_dest, final_filename) = crate::comfy_client::resolve_unique_output_path(
        &output_dir,
        "XAXiX_CharSwap_00001_.mp4",
    );

    let concat_list_path = batch_dir.join("concat.txt");
    let concat_body: String = concat_inputs
        .iter()
        .map(|p| {
            let clean = p.to_string_lossy().replace('\\', "/").replace('\'', "'\\''");
            format!("file '{clean}'\n")
        })
        .collect();
    std::fs::write(&concat_list_path, concat_body)
        .map_err(|e| format!("Ошибка записи concat.txt: {e}"))?;

    let rendered_frames: u32 = completed_segs
        .iter()
        .map(|s| s.num_frames.saturating_sub(s.overlap_trim_frames))
        .sum();
    let rendered_dur_sec = (rendered_frames as f64 / 24.0).max(0.5);

    let mut concat_cmd = std::process::Command::new(&ffmpeg_bin);
    #[cfg(target_os = "windows")]
    {
        use std::os::windows::process::CommandExt;
        concat_cmd.creation_flags(0x0800_0000);
    }
    concat_cmd
        .args(["-y", "-fflags", "+genpts", "-f", "concat", "-safe", "0", "-i"])
        .arg(&concat_list_path);

    let use_original_audio = manifest.preserve_audio && manifest.has_audio;
    if use_original_audio {
        concat_cmd
            .args([
                "-ss",
                &format!("{:.4}", manifest.start_sec.max(0.0)),
                "-t",
                &format!("{:.4}", rendered_dur_sec + 0.1),
                "-i",
            ])
            .arg(&manifest.source_video_path)
            .args([
                "-map",
                "0:v:0",
                "-map",
                "1:a:0?",
                "-c:v",
                "libx264",
                "-crf",
                "16",
                "-preset",
                "medium",
                "-r",
                "24",
                "-pix_fmt",
                "yuv420p",
                "-c:a",
                "aac",
                "-b:a",
                "192k",
                "-shortest",
                "-movflags",
                "+faststart",
            ]);
    } else {
        concat_cmd.args([
            "-an",
            "-c:v",
            "libx264",
            "-crf",
            "16",
            "-preset",
            "medium",
            "-r",
            "24",
            "-pix_fmt",
            "yuv420p",
            "-movflags",
            "+faststart",
        ]);
    }
    concat_cmd.arg(&final_dest);

    let out = concat_cmd
        .output()
        .map_err(|e| format!("Ошибка запуска ffmpeg concat: {e}"))?;
    if !out.status.success() || !final_dest.is_file() {
        let stderr = String::from_utf8_lossy(&out.stderr);
        return Err(format!(
            "Ошибка финальной склейки ffmpeg: {}",
            stderr.lines().last().unwrap_or("unknown")
        ));
    }

    // Extract poster & register in Gallery + embed MP4 metadata
    let posters_dir = crate::gallery::video_posters_output_dir(ws_root);
    let _ = std::fs::create_dir_all(&posters_dir);
    let stem = std::path::Path::new(&final_filename)
        .file_stem()
        .and_then(|s| s.to_str())
        .unwrap_or("charswap");
    let poster_path = posters_dir.join(format!("{stem}_poster.png"));
    let thumbnail_path =
        if crate::comfy_client::extract_video_poster_with_bin(&ffmpeg_bin, &final_dest, &poster_path)
            .is_ok()
            && poster_path.is_file()
        {
            Some(poster_path.to_string_lossy().to_string())
        } else {
            None
        };

    let probed_final = probe_video_metadata(ws_root, &final_dest);
    let prompt_ru = if !manifest.scene_description.trim().is_empty() {
        manifest.scene_description.clone()
    } else {
        "Замена персонажа в видео".to_string()
    };
    let seed_first = completed_segs.first().map(|s| s.seed);
    let params_json = serde_json::json!({
        "width": probed_final.width,
        "height": probed_final.height,
        "segments": completed_segs.len(),
    });
    let _ = crate::gallery::register_generated_video(
        ws_root,
        &final_dest.to_string_lossy(),
        &prompt_ru,
        built_prompt,
        seed_first,
        Some(rendered_dur_sec),
        thumbnail_path,
        Some(params_json),
    );

    let sidecar = crate::gallery::GenerationSidecarConfig {
        schema_version: 1,
        app_version: env!("CARGO_PKG_VERSION").to_string(),
        created_at: crate::gallery::current_timestamp_iso(),
        asset_type: "video".to_string(),
        mode: Some("char_swap".to_string()),
        image_engine: Some("minimax_h3".to_string()),
        filename: final_filename.clone(),
        file_path: final_dest.to_string_lossy().to_string(),
        prompt_en: Some(built_prompt.to_string()),
        prompt_ru: Some(prompt_ru),
        seed: seed_first,
        steps: Some(manifest.steps),
        width: probed_final.width,
        height: probed_final.height,
        duration_sec: Some(rendered_dur_sec),
        generation_time_sec: Some((elapsed_total_sec * 10.0).round() / 10.0),
        reference_images: vec![manifest.character_image_path.clone()],
        reference_videos: vec![manifest.source_video_path.clone()],
        first_frame: manifest.first_frame_path.clone(),
        ..Default::default()
    };
    if let Err(e) = crate::gallery::embed_video_xaxix_metadata(ws_root, &final_dest, &sidecar) {
        crate::logger::AppLogger::warn(
            "gallery",
            &format!("Не удалось вшить метаданные в CharSwap MP4 ({e}), сохраняю sidecar JSON."),
        );
        let _ = crate::gallery::write_generation_sidecar(&final_dest, &sidecar);
    }

    Ok((final_dest.to_string_lossy().to_string(), final_filename))
}

/// Full Character Swap in Video (single-pass OR automatic VRAM-tiered multi-segment pipeline for 30s+ videos).
/// Emits `charswap-batch-progress` with live segment states, ETA, Smart Gate checkpointing, and
/// `comfy-complete` / `comfy-error` upon completion.
#[tauri::command]
pub async fn run_character_swap(
    req: CharacterSwapRequest,
    state: State<'_, AppState>,
    app: AppHandle,
) -> Result<String, String> {
    // 1. Free llama.cpp and cached ComfyUI models before heavy video swap
    let _ = crate::comfy_client::prepare_for_generation_from_app(&app).await;
    if let Ok(http) = reqwest::Client::builder()
        .timeout(std::time::Duration::from_secs(5))
        .build()
    {
        let _ = http
            .post("http://127.0.0.1:8188/free")
            .json(&serde_json::json!({ "unload_models": true, "free_memory": true }))
            .send()
            .await;
    }

    let resolved_swap_method = match req
        .swap_method
        .as_deref()
        .map(str::trim)
        .map(str::to_ascii_lowercase)
        .as_deref()
    {
        Some("ref2va_lora") => "ref2va_lora".to_string(),
        _ => "mask".to_string(),
    };

    let swap_lora_rel = if resolved_swap_method == "ref2va_lora" {
        match crate::downloader::find_charswap_lora_rel_path(&req.workspace_path) {
            Some(rel) => Some(rel),
            None => {
                return Err(
                    "LoRA «Замена персонажа без маски (v1.5, ~148 МБ)» не установлена. Нажмите «Скачать LoRA» рядом с переключателем режима или установите её в Настройках → Модели и компоненты."
                        .to_string(),
                );
            }
        }
    } else {
        if !crate::downloader::is_character_swap_installed(&req.workspace_path) {
            return Err(
                "Модуль «Замена персонажа» (SAM 3.1 + nodesai-swap) не установлен. Нажмите «Установить модуль» в этом разделе или скачайте его в Настройках → Модели и компоненты."
                    .to_string(),
            );
        }
        None
    };

    let ws_root = std::path::Path::new(&req.workspace_path);
    if crate::comfy::ensure_nodesai_swap_audio_mask_patch(ws_root) {
        state
            .comfy
            .needs_restart
            .store(true, std::sync::atomic::Ordering::SeqCst);
    }
    let clean_video = normalize_comfy_local_path(req.source_video_path.trim()).to_string();
    let src_path = std::path::Path::new(&clean_video);
    if !src_path.is_file() {
        return Err(format!("Исходный видеофайл не найден: {clean_video}"));
    }
    let clean_char = normalize_comfy_local_path(req.character_image_path.trim()).to_string();
    if !std::path::Path::new(&clean_char).is_file() {
        return Err(format!("Изображение персонажа не найдено: {clean_char}"));
    }

    // 2. Resolve MiniMax H3 Singularity V2 + Pika 8-Step HD LoRA + optional INT8 Video VAE
    let specs = crate::hardware::detect_hardware();
    let vram_gb = specs.gpu.vram_gb;
    let is_nvidia = specs.gpu.is_nvidia;
    let is_rtx50 = specs.gpu.supports_nvfp4 || specs.gpu.name.to_lowercase().contains("rtx 50");
    let mut hw_config = resolve_video_hardware_config(vram_gb, is_nvidia, is_rtx50);

    let use_int8_vae = crate::downloader::load_workspace_config(&req.workspace_path)
        .map(|c| c.video_vae_int8_enabled)
        .unwrap_or(false)
        && crate::downloader::is_video_vae_int8_installed(&req.workspace_path);
    if use_int8_vae {
        hw_config.video_vae_filename = crate::workflows_video::VIDEO_VAE_INT8.to_string();
    }
    if vram_gb <= 10.5 && !hw_config.text_encoder_filename.to_ascii_lowercase().contains("nvfp4") {
        hw_config.text_encoder_offload_cpu = true;
    }

    let ws_minimax_dir = ws_root.join("models").join("minimax");
    let using_clean_base = if let Some(clean_file) =
        crate::workflows_video::resolve_installed_primary_video_unet(&ws_minimax_dir, &specs.gpu)
    {
        hw_config.unet_filename = clean_file.to_string();
        true
    } else if let Some(adult_file) =
        crate::workflows_video::resolve_installed_adult_video_unet(&ws_minimax_dir, &specs.gpu)
    {
        hw_config.unet_filename = adult_file.to_string();
        false
    } else if ws_minimax_dir.join(&hw_config.unet_filename).is_file() {
        !crate::workflows_video::is_baked_turbo_unet(&hw_config.unet_filename)
    } else {
        return Err(
            "Базовая видеомодель MiniMax H3 не установлена. Установите модуль «Видео (MiniMax H3)» в Мастере установки."
                .to_string(),
        );
    };

    let pika_turbo_lora = if using_clean_base
        && !crate::workflows_video::is_baked_turbo_unet(&hw_config.unet_filename)
    {
        let pika_rel = format!(
            "video_loras\\Pika-H3-Flex-Turbo\\{}",
            crate::workflows_video::PIKA_FLEX_TURBO_8STEP_HD_LORA
        );
        let pika_abs = ws_root
            .join("models")
            .join("loras")
            .join("video_loras")
            .join("Pika-H3-Flex-Turbo")
            .join(crate::workflows_video::PIKA_FLEX_TURBO_8STEP_HD_LORA);
        if pika_abs.is_file() {
            Some(pika_rel)
        } else {
            None
        }
    } else {
        None
    };

    if let Err(e) = state
        .comfy
        .ensure_started(&req.workspace_path, &state.processes, app.clone())
        .await
    {
        return Err(format!("Не удалось запустить ComfyUI: {e}"));
    }
    if let Ok(http) = reqwest::Client::builder()
        .timeout(std::time::Duration::from_secs(5))
        .build()
    {
        let _ = http
            .post("http://127.0.0.1:8188/free")
            .json(&serde_json::json!({ "unload_models": true, "free_memory": true }))
            .send()
            .await;
    }

    let probed = probe_video_metadata(ws_root, src_path);
    let resolved_seed = req.seed.filter(|&s| s > 0).unwrap_or_else(|| {
        (std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .unwrap_or_default()
            .as_millis() as i64)
            .abs()
    });
    let resolved_steps = req.steps.unwrap_or(8).clamp(6, 16);
    let resolved_grow = req.grow.unwrap_or(40).min(256);
    let char_desc = req.character_description.clone().unwrap_or_default();
    let scene_desc = req.scene_description.clone().unwrap_or_default();

    // Maskless Ref2VA feeds full <Video 1> + target frames into DiT self-attention (2x tokens).
    // Cap to official akatz-ai 124-frame (~5.17s) window on <=20 GB VRAM (158 on 24+ GB) when CodecOPSD is off
    // so 16 GB cards stay in VRAM (~2-3 min/segment instead of RAM-swapping for 50+ min) and <Picture 1> keeps strong weight.
    let ref2va_chunk_cap = if resolved_swap_method == "ref2va_lora" && !req.enable_codecopsd.unwrap_or(false) {
        if vram_gb >= 22.0 {
            Some(158u32)
        } else {
            Some(124u32)
        }
    } else {
        None
    };

    let mut segments = compute_charswap_segments_with_cap(
        req.start_sec,
        req.duration_sec,
        vram_gb,
        req.megapixels,
        resolved_seed,
        ref2va_chunk_cap,
    );

    let batch_short = uuid::Uuid::new_v4().to_string();
    let batch_id = format!("csb_{}", &batch_short[..8]);
    let job_id = format!("charswap_{}", &batch_short[..8]);
    let batch_dir = ws_root.join("temp").join("charswap").join(&batch_id);
    let _ = std::fs::create_dir_all(&batch_dir);

    let control = std::sync::Arc::new(CharSwapBatchControl::new());
    if let Ok(mut map) = charswap_batch_controls().lock() {
        map.insert(batch_id.clone(), std::sync::Arc::clone(&control));
    }

    let pause_after_first = req.pause_after_first_segment.unwrap_or(false) && segments.len() > 1;
    let ws_path_str = req.workspace_path.clone();
    let ws_path_buf = ws_root.to_path_buf();
    let first_frame_init = req
        .first_frame_path
        .as_deref()
        .map(str::trim)
        .filter(|s| !s.is_empty())
        .map(|s| normalize_comfy_local_path(s).to_string());

    let resolved_swap_scope = req
        .swap_scope
        .as_deref()
        .map(|s| {
            if s.trim().eq_ignore_ascii_case("face") {
                "face".to_string()
            } else {
                "full".to_string()
            }
        })
        .unwrap_or_else(|| "full".to_string());

    let use_codecopsd = req.enable_codecopsd.unwrap_or(false)
        && crate::downloader::is_codecopsd_installed(&req.workspace_path);

    let built_prompt = crate::workflows_video::build_character_swap_prompt(
        &char_desc,
        &scene_desc,
        first_frame_init.is_some(),
        &resolved_swap_scope,
    );

    crate::logger::AppLogger::info(
        "char_swap",
        &format!(
            "Запуск Замены персонажа [{}]: {} сегм., start={:.1}с, dur={:.1}с, mp={:.2}, grow={}px, pause1={}",
            batch_id,
            segments.len(),
            req.start_sec,
            req.duration_sec,
            req.megapixels,
            resolved_grow,
            pause_after_first
        ),
    );

    let job_id_ret = job_id.clone();
    let app_clone = app.clone();
    let mask_input_clone = req.mask_input.clone();
    let mask_mode_clone = req.mask_mode.clone();

    let should_free_after_charswap = !is_nvidia || specs.total_ram_gb <= 36.5;

    tauri::async_runtime::spawn(async move {
        use tauri::Emitter;
        let started_at = std::time::Instant::now();
        let client = ComfyClient::new(None);
        let ffmpeg_bin = crate::downloader::resolve_ffmpeg_path(&ws_path_buf);
        let comfy_out_dir = crate::gallery::images_output_dir(&ws_path_buf);
        let total_segs = segments.len();

        let emit_batch = |status: &str,
                          cur_seg: usize,
                          phase: String,
                          step: u32,
                          total_steps: u32,
                          seg_pct: f64,
                          overall_pct: f64,
                          eta_sec: Option<f64>,
                          segs: &[CharSwapSegmentState],
                          final_path: Option<String>,
                          err: Option<String>| {
            let _ = app_clone.emit(
                "charswap-batch-progress",
                CharSwapBatchProgressPayload {
                    batch_id: batch_id.clone(),
                    job_id: job_id.clone(),
                    status: status.to_string(),
                    current_segment: cur_seg,
                    total_segments: total_segs,
                    phase: phase.clone(),
                    step,
                    total_steps,
                    segment_percent: seg_pct,
                    overall_percent: overall_pct,
                    elapsed_sec: started_at.elapsed().as_secs_f64(),
                    eta_sec,
                    segments: segs.to_vec(),
                    final_output_path: final_path,
                    error: err,
                },
            );
            let _ = app_clone.emit(
                "comfy-progress",
                crate::comfy_client::ComfyProgressPayload {
                    job_id: job_id.clone(),
                    prompt_id: batch_id.clone(),
                    node: None,
                    phase,
                    step,
                    total_steps,
                    percent: overall_pct as f32,
                    preview: None,
                },
            );
        };

        let emit_fatal = |msg: String, segs: &[CharSwapSegmentState]| {
            if should_free_after_charswap {
                let app_f = app_clone.clone();
                tauri::async_runtime::spawn(async move {
                    crate::comfy_client::free_comfy_memory(Some(&app_f), 8188, true).await;
                });
            }
            emit_batch(
                "failed",
                0,
                msg.clone(),
                0,
                0,
                0.0,
                0.0,
                None,
                segs,
                None,
                Some(msg.clone()),
            );
            let _ = app_clone.emit(
                "comfy-error",
                crate::comfy_client::ComfyErrorPayload {
                    job_id: job_id.clone(),
                    prompt_id: batch_id.clone(),
                    error: msg,
                },
            );
        };

        emit_batch(
            "preparing",
            1,
            "Подготовка видео, персонажа и анализ сцен...".to_string(),
            0,
            resolved_steps,
            0.0,
            2.0,
            None,
            &segments,
            None,
            None,
        );

        // Detect hard scene cuts for multi-segment videos so last-frame chaining resets cleanly at cuts
        if total_segs > 1 {
            let ff_for_cuts = ffmpeg_bin.clone();
            let src_for_cuts = std::path::PathBuf::from(&clean_video);
            let s0 = req.start_sec;
            let d0 = req.duration_sec;
            let cuts = tokio::task::spawn_blocking(move || {
                detect_scene_cuts_ffmpeg(&ff_for_cuts, &src_for_cuts, s0, d0)
            })
            .await
            .unwrap_or_default();
            for i in 1..segments.len() {
                let boundary_t = segments[i].start_sec;
                if cuts.iter().any(|&c| (c - boundary_t).abs() <= 0.35) {
                    segments[i].is_scene_cut = true;
                }
            }
        }

        // Upload character sheet & optional eraser mask once
        let staged_char = match resolve_comfy_image_input(&client, &clean_char).await {
            Ok(s) => s,
            Err(e) => {
                emit_fatal(format!("Ошибка загрузки фото персонажа: {e}"), &segments);
                return;
            }
        };
        let base_mask_opts = match resolve_character_swap_mask_options(
            &client,
            probed.width,
            probed.height,
            req.megapixels,
            req.track_hands,
            mask_input_clone.as_ref(),
        )
        .await
        {
            Ok(m) => m,
            Err(e) => {
                emit_fatal(format!("Ошибка подготовки маски: {e}"), &segments);
                return;
            }
        };

        let mut manifest = CharSwapBatchManifest {
            batch_id: batch_id.clone(),
            workspace_path: ws_path_str.clone(),
            source_video_path: clean_video.clone(),
            character_image_path: clean_char.clone(),
            first_frame_path: first_frame_init.clone(),
            megapixels: req.megapixels,
            start_sec: req.start_sec,
            duration_sec: req.duration_sec,
            sam_threshold: req.sam_threshold,
            track_hands: req.track_hands,
            headroom: req.headroom,
            blur: req.blur,
            grow: resolved_grow,
            mask_mode: mask_mode_clone.clone(),
            preserve_audio: req.preserve_audio,
            has_audio: probed.has_audio,
            character_description: char_desc.clone(),
            scene_description: scene_desc.clone(),
            steps: resolved_steps,
            swap_scope: resolved_swap_scope.clone(),
            swap_method: resolved_swap_method.clone(),
            enable_codecopsd: use_codecopsd,
            mask_input: mask_input_clone.clone(),
            segments: segments.clone(),
            final_output_path: None,
        };
        let manifest_path = batch_dir.join("manifest.json");
        let save_manifest = |m: &CharSwapBatchManifest| {
            if let Ok(s) = serde_json::to_string_pretty(m) {
                let _ = std::fs::write(&manifest_path, s);
            }
        };
        save_manifest(&manifest);

        let mut prev_last_frame_local: Option<String> = first_frame_init.clone();
        let mut completed_frames_sum: u32 = 0;
        let mut completed_elapsed_sum: f64 = 0.0;
        let total_frames_all: u32 = segments.iter().map(|s| s.num_frames).sum();
        let mut save_partial_requested = false;

        for idx in 0..total_segs {
            let sig = control.current();
            if sig == 3 {
                if should_free_after_charswap {
                    crate::comfy_client::free_comfy_memory(Some(&app_clone), 8188, true).await;
                }
                emit_batch("cancelled", idx + 1, "Отменено пользователем".to_string(), 0, 0, 0.0, 0.0, None, &segments, None, None);
                return;
            }
            if sig == 2 {
                save_partial_requested = true;
                break;
            }

            let seg_num = idx + 1;
            let seg_start_frame = segments[idx].start_frame;
            let seg_num_frames = segments[idx].num_frames;
            let seg_seed = segments[idx].seed;
            let is_cut = segments[idx].is_scene_cut;
            segments[idx].status = "running".to_string();
            manifest.segments = segments.clone();
            save_manifest(&manifest);

            let base_pct = 3.0 + (idx as f64 / total_segs as f64) * 93.0;
            let span_pct = 93.0 / (total_segs as f64);
            let cur_eta = if completed_frames_sum > 0 {
                let sec_per_frame = completed_elapsed_sum / (completed_frames_sum as f64);
                let rem_frames = total_frames_all.saturating_sub(completed_frames_sum);
                Some((sec_per_frame * (rem_frames as f64)) + 5.0)
            } else {
                None
            };

            // Free VRAM before every segment (including segment 1) to prevent Windows WDDM swap & AMD TDR
            emit_batch(
                "running",
                seg_num,
                format!("Очистка памяти видеокарты перед отрезком {seg_num} из {total_segs}..."),
                0,
                resolved_steps,
                1.0,
                base_pct,
                cur_eta,
                &segments,
                None,
                None,
            );
            if let Ok(http) = reqwest::Client::builder()
                .timeout(std::time::Duration::from_secs(5))
                .build()
            {
                let _ = http
                    .post("http://127.0.0.1:8188/free")
                    .json(&serde_json::json!({ "unload_models": true, "free_memory": true }))
                    .send()
                    .await;
            }
            tokio::time::sleep(std::time::Duration::from_millis(400)).await;

            // Slice this segment into 24fps CFR MP4 so ComfyUI LoadVideo only loads this chunk
            let seg_src_file = batch_dir.join(format!("src_seg_{seg_num:02}.mp4"));
            let ff_slice = ffmpeg_bin.clone();
            let src_p = std::path::PathBuf::from(&clean_video);
            let out_p = seg_src_file.clone();
            let has_aud = probed.has_audio;
            let slice_res = tokio::task::spawn_blocking(move || {
                slice_charswap_segment_ffmpeg(&ff_slice, &src_p, &out_p, seg_start_frame, seg_num_frames, has_aud)
            })
            .await
            .map_err(|e| format!("Ошибка потока нарезки: {e}"))
            .and_then(|r| r);

            if let Err(e) = slice_res {
                segments[idx].status = "failed".to_string();
                segments[idx].error = Some(e.clone());
                manifest.segments = segments.clone();
                save_manifest(&manifest);
                emit_fatal(e, &segments);
                return;
            }

            let staged_seg_video = match stage_video_for_upscale(&ws_path_buf, &seg_src_file) {
                Ok(n) => n,
                Err(e) => {
                    emit_fatal(format!("Ошибка копирования отрезка {seg_num}: {e}"), &segments);
                    return;
                }
            };

            // Determine first_frame for this segment (reset on hard scene cut!)
            let seg_first_frame_local = if idx == 0 {
                first_frame_init.clone()
            } else if is_cut {
                None
            } else {
                prev_last_frame_local.clone()
            };

            let staged_ff = match seg_first_frame_local.as_deref() {
                Some(p) if std::path::Path::new(p).is_file() => {
                    resolve_comfy_image_input(&client, p).await.ok()
                }
                _ => None,
            };

            // Point selection only applies on segment 1 (for segments 2..N, person may have moved)
            let mut seg_mask_opts = base_mask_opts.clone();
            if idx > 0 {
                seg_mask_opts.positive_coords_json = None;
                seg_mask_opts.negative_coords_json = None;
            }

            let wf_params = crate::workflows_video::CharacterSwapParams {
                input_video_filename: staged_seg_video,
                character_image_filename: staged_char.clone(),
                first_frame_filename: staged_ff,
                hw_config: hw_config.clone(),
                pika_turbo_lora: pika_turbo_lora.clone(),
                enable_sol_attn: is_nvidia,
                enable_codecopsd: use_codecopsd,
                megapixels: req.megapixels,
                start_sec: 0.0,
                duration_sec: (seg_num_frames as f64 + 0.5) / 24.0,
                sam_threshold: req.sam_threshold,
                track_hands: req.track_hands,
                headroom: req.headroom,
                blur: req.blur,
                grow: resolved_grow,
                mask_mode: mask_mode_clone.clone(),
                preserve_audio: req.preserve_audio,
                has_audio: probed.has_audio,
                character_description: char_desc.clone(),
                scene_description: scene_desc.clone(),
                steps: resolved_steps,
                seed: seg_seed,
                swap_scope: resolved_swap_scope.clone(),
                swap_method: resolved_swap_method.clone(),
                swap_lora_filename: swap_lora_rel.clone(),
                mask_options: seg_mask_opts,
            };

            let mut graph = crate::workflows_video::build_character_swap_workflow(&wf_params);
            crate::loras::resolve_workflow_lora_paths(&ws_path_str, &mut graph);

            let seg_client_id = uuid::Uuid::new_v4().to_string();
            let prompt_res = match client.queue_prompt(&seg_client_id, graph).await {
                Ok(r) => r,
                Err(e) => {
                    segments[idx].status = "failed".to_string();
                    segments[idx].error = Some(e.clone());
                    manifest.segments = segments.clone();
                    save_manifest(&manifest);
                    emit_fatal(format!("Ошибка отправки отрезка {seg_num}/{total_segs} в ComfyUI: {e}"), &segments);
                    return;
                }
            };

            let seg_started = std::time::Instant::now();
            let outputs = match crate::comfy_client::wait_for_prompt_with_progress(
                &client,
                &seg_client_id,
                &prompt_res.prompt_id,
                Some("Замена персонажа (генерация)"),
                |step, total_steps, phase, frac| {
                    let f64_frac = (frac as f64).clamp(0.0, 1.0);
                    let seg_p = (f64_frac * 100.0).min(99.0);
                    let ov_p = (base_pct + f64_frac * span_pct).min(96.0);
                    let label = if total_segs > 1 {
                        format!("Отрезок {seg_num} из {total_segs} · {phase}")
                    } else {
                        phase.to_string()
                    };
                    emit_batch(
                        "running",
                        seg_num,
                        label,
                        step,
                        total_steps,
                        seg_p,
                        ov_p,
                        cur_eta,
                        &segments,
                        None,
                        None,
                    );
                },
            )
            .await
            {
                Ok(items) => items,
                Err(e) => {
                    let sig_now = control.current();
                    if sig_now == 2 {
                        save_partial_requested = true;
                        segments[idx].status = "skipped".to_string();
                        break;
                    }
                    if sig_now == 3 {
                        emit_batch("cancelled", seg_num, "Отменено пользователем".to_string(), 0, 0, 0.0, 0.0, None, &segments, None, None);
                        return;
                    }
                    segments[idx].status = "failed".to_string();
                    segments[idx].error = Some(e.clone());
                    manifest.segments = segments.clone();
                    save_manifest(&manifest);
                    emit_fatal(format!("Отрезок {seg_num}/{total_segs}: {e}"), &segments);
                    return;
                }
            };

            let Some(first_out) = outputs.first() else {
                emit_fatal(format!("Отрезок {seg_num}/{total_segs} не вернул видеофайл."), &segments);
                return;
            };

            let seg_out_local = batch_dir.join(format!("seg_{seg_num:02}.mp4"));
            let direct_out = if first_out.subfolder.is_empty() {
                comfy_out_dir.join(&first_out.filename)
            } else {
                comfy_out_dir.join(&first_out.subfolder).join(&first_out.filename)
            };
            if direct_out.is_file() {
                if std::fs::rename(&direct_out, &seg_out_local).is_err() {
                    match std::fs::copy(&direct_out, &seg_out_local) {
                        Ok(_) => {
                            let _ = std::fs::remove_file(&direct_out);
                        }
                        Err(copy_err) => {
                            emit_fatal(
                                format!(
                                    "Не удалось скопировать готовый отрезок {seg_num}/{total_segs}: {copy_err}"
                                ),
                                &segments,
                            );
                            return;
                        }
                    }
                }
            } else if let Ok(bytes) = client
                .view_image(
                    &first_out.filename,
                    Some(first_out.subfolder.as_str()),
                    Some(first_out.r#type.as_str()),
                )
                .await
            {
                let _ = std::fs::write(&seg_out_local, bytes);
            }

            if !seg_out_local.is_file() {
                emit_fatal(format!("Не удалось сохранить готовый отрезок {seg_num}/{total_segs}."), &segments);
                return;
            }

            let seg_elapsed = seg_started.elapsed().as_secs_f64();
            completed_frames_sum += seg_num_frames;
            completed_elapsed_sum += seg_elapsed;
            segments[idx].status = "done".to_string();
            segments[idx].output_path = Some(seg_out_local.to_string_lossy().to_string());
            segments[idx].elapsed_sec = Some((seg_elapsed * 10.0).round() / 10.0);
            manifest.segments = segments.clone();
            save_manifest(&manifest);

            // Extract last frame of completed segment for seamless chaining into next segment
            if idx + 1 < total_segs {
                let ws_ext = ws_path_buf.clone();
                let seg_ext = seg_out_local.clone();
                let last_offset = ((seg_num_frames.saturating_sub(2)) as f64 / 24.0).max(0.0);
                if let Ok(Ok(last_png)) = tokio::task::spawn_blocking(move || {
                    extract_single_video_frame(&ws_ext, &seg_ext, last_offset, "charswap_chain")
                })
                .await
                {
                    prev_last_frame_local = Some(last_png);
                }
            }

            // Smart Gate checkpoint after segment 1
            if idx == 0 && pause_after_first {
                let rem_frames = total_frames_all.saturating_sub(completed_frames_sum);
                let eta_rem = Some((seg_elapsed / (seg_num_frames as f64)) * (rem_frames as f64) + 5.0);
                emit_batch(
                    "awaiting_checkpoint",
                    1,
                    format!("Отрезок 1 из {total_segs} готов — проверьте лицо и движения"),
                    resolved_steps,
                    resolved_steps,
                    100.0,
                    base_pct + span_pct,
                    eta_rem,
                    &segments,
                    None,
                    None,
                );
                loop {
                    let s = control.current();
                    if s == 1 {
                        control.signal.store(0, std::sync::atomic::Ordering::SeqCst);
                        break;
                    } else if s == 2 {
                        save_partial_requested = true;
                        break;
                    } else if s == 3 {
                        if should_free_after_charswap {
                            crate::comfy_client::free_comfy_memory(Some(&app_clone), 8188, true).await;
                        }
                        emit_batch("cancelled", 1, "Отменено пользователем".to_string(), 0, 0, 0.0, 0.0, None, &segments, None, None);
                        return;
                    }
                    control.notify.notified().await;
                }
                if save_partial_requested {
                    break;
                }
            }
        }

        // Final concat + original audio mux + Gallery registration
        let done_segs: Vec<&CharSwapSegmentState> = segments
            .iter()
            .filter(|s| s.status == "done" && s.output_path.is_some())
            .collect();

        if done_segs.is_empty() {
            if should_free_after_charswap {
                crate::comfy_client::free_comfy_memory(Some(&app_clone), 8188, true).await;
            }
            emit_batch("cancelled", 0, "Отменено пользователем".to_string(), 0, 0, 0.0, 0.0, None, &segments, None, None);
            return;
        }

        emit_batch(
            "concatenating",
            done_segs.len(),
            "Плавная склейка всех отрезков и оригинального звука...".to_string(),
            0,
            0,
            100.0,
            97.0,
            Some(3.0),
            &segments,
            None,
            None,
        );

        let total_elapsed = started_at.elapsed().as_secs_f64();
        let ws_fin = ws_path_buf.clone();
        let bd_fin = batch_dir.clone();
        let man_fin = manifest.clone();
        let bp_fin = built_prompt.clone();
        let concat_res = tokio::task::spawn_blocking(move || {
            let done_refs: Vec<&CharSwapSegmentState> = man_fin
                .segments
                .iter()
                .filter(|s| s.status == "done" && s.output_path.is_some())
                .collect();
            finalize_charswap_concat_and_register(
                &ws_fin,
                &bd_fin,
                &man_fin,
                &done_refs,
                total_elapsed,
                &bp_fin,
            )
        })
        .await
        .map_err(|e| format!("Ошибка потока склейки: {e}"))
        .and_then(|r| r);

        if let Ok(mut map) = charswap_batch_controls().lock() {
            map.remove(&batch_id);
        }

        // Release ComfyUI VRAM and pinned RAM on AMD / <=36.5 GB RAM systems
        // BEFORE handing the finished video to the Before/After player (prevents TDR timeout).
        if should_free_after_charswap {
            crate::comfy_client::free_comfy_memory(Some(&app_clone), 8188, true).await;
        }

        match concat_res {
            Ok((final_path, final_filename)) => {
                manifest.final_output_path = Some(final_path.clone());
                save_manifest(&manifest);
                let final_msg = if save_partial_requested {
                    format!("Готово! Сохранены первые {} из {} отрезков.", done_segs.len(), total_segs)
                } else {
                    "Готово! Полное видео сохранено в Галерее".to_string()
                };
                emit_batch(
                    "completed",
                    done_segs.len(),
                    final_msg,
                    resolved_steps,
                    resolved_steps,
                    100.0,
                    100.0,
                    Some(0.0),
                    &segments,
                    Some(final_path.clone()),
                    None,
                );
                let _ = app_clone.emit(
                    "comfy-complete",
                    crate::comfy_client::ComfyCompletePayload {
                        job_id: job_id.clone(),
                        prompt_id: batch_id.clone(),
                        output_filename: Some(final_filename),
                        output_path: Some(final_path),
                        asset_id: None,
                        images: Vec::new(),
                    },
                );
            }
            Err(e) => {
                emit_fatal(e, &segments);
            }
        }
    });

    Ok(job_id_ret)
}

/// Controls a running or paused Character Swap batch: `"continue"` | `"save_partial"` | `"cancel"`.
#[tauri::command]
pub async fn control_character_swap_batch(
    batch_id: String,
    action: String,
) -> Result<(), String> {
    let code = match action.trim().to_ascii_lowercase().as_str() {
        "continue" => 1u8,
        "save_partial" => 2u8,
        "cancel" => 3u8,
        other => return Err(format!("Неизвестное действие управления батчем: {other}")),
    };
    if let Ok(map) = charswap_batch_controls().lock() {
        if let Some(ctrl) = map.get(&batch_id) {
            ctrl.set(code);
        }
    }
    if code == 2 || code == 3 {
        let client = ComfyClient::new(None);
        let _ = client.interrupt().await;
    }
    Ok(())
}

/// Re-renders a single segment (`segment_index`, 1-based) of an existing Character Swap batch
/// with a fresh seed and immediately re-concatenates the full video with original audio.
#[tauri::command]
pub async fn rerender_character_swap_segment(
    workspace_path: String,
    batch_id: String,
    segment_index: usize,
    new_seed: Option<i64>,
    state: State<'_, AppState>,
    app: AppHandle,
) -> Result<String, String> {
    let ws_root = std::path::Path::new(&workspace_path);
    let batch_dir = ws_root.join("temp").join("charswap").join(&batch_id);
    let manifest_path = batch_dir.join("manifest.json");
    let raw = std::fs::read_to_string(&manifest_path)
        .map_err(|_| "Данные сессии отрезков не найдены — запустите замену заново.".to_string())?;
    let mut manifest: CharSwapBatchManifest =
        serde_json::from_str(&raw).map_err(|e| format!("Ошибка чтения manifest.json: {e}"))?;

    let Some(pos) = manifest.segments.iter().position(|s| s.index == segment_index) else {
        return Err(format!("Отрезок #{segment_index} не найден в сессии."));
    };

    if let Err(e) = state
        .comfy
        .ensure_started(&workspace_path, &state.processes, app.clone())
        .await
    {
        return Err(format!("Не удалось запустить ComfyUI: {e}"));
    }

    let specs = crate::hardware::detect_hardware();
    let vram_gb = specs.gpu.vram_gb;
    let is_nvidia = specs.gpu.is_nvidia;
    let is_rtx50 = specs.gpu.supports_nvfp4 || specs.gpu.name.to_lowercase().contains("rtx 50");
    let mut hw_config = resolve_video_hardware_config(vram_gb, is_nvidia, is_rtx50);
    let use_int8_vae = crate::downloader::load_workspace_config(&workspace_path)
        .map(|c| c.video_vae_int8_enabled)
        .unwrap_or(false)
        && crate::downloader::is_video_vae_int8_installed(&workspace_path);
    if use_int8_vae {
        hw_config.video_vae_filename = crate::workflows_video::VIDEO_VAE_INT8.to_string();
    }
    let ws_minimax_dir = ws_root.join("models").join("minimax");
    if let Some(clean_file) =
        crate::workflows_video::resolve_installed_primary_video_unet(&ws_minimax_dir, &specs.gpu)
    {
        hw_config.unet_filename = clean_file.to_string();
    } else if let Some(adult_file) =
        crate::workflows_video::resolve_installed_adult_video_unet(&ws_minimax_dir, &specs.gpu)
    {
        hw_config.unet_filename = adult_file.to_string();
    }
    let pika_rel = format!(
        "video_loras\\Pika-H3-Flex-Turbo\\{}",
        crate::workflows_video::PIKA_FLEX_TURBO_8STEP_HD_LORA
    );
    let pika_turbo_lora = if !crate::workflows_video::is_baked_turbo_unet(&hw_config.unet_filename)
        && ws_root
            .join("models")
            .join("loras")
            .join("video_loras")
            .join("Pika-H3-Flex-Turbo")
            .join(crate::workflows_video::PIKA_FLEX_TURBO_8STEP_HD_LORA)
            .is_file()
    {
        Some(pika_rel)
    } else {
        None
    };

    let job_id = format!("charswap_re_{}", &uuid::Uuid::new_v4().to_string()[..8]);
    let job_id_ret = job_id.clone();
    let ws_path_buf = ws_root.to_path_buf();
    let app_clone = app.clone();
    let resolved_seed = new_seed.filter(|&s| s > 0).unwrap_or_else(|| {
        (std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .unwrap_or_default()
            .as_millis() as i64)
            .abs()
    });
    manifest.segments[pos].seed = resolved_seed;
    manifest.segments[pos].status = "running".to_string();

    tauri::async_runtime::spawn(async move {
        use tauri::Emitter;
        let started_at = std::time::Instant::now();
        let client = ComfyClient::new(None);
        let ffmpeg_bin = crate::downloader::resolve_ffmpeg_path(&ws_path_buf);
        let comfy_out_dir = crate::gallery::images_output_dir(&ws_path_buf);
        let total_segs = manifest.segments.len();

        let seg_src_file = batch_dir.join(format!("src_seg_{segment_index:02}.mp4"));
        if !seg_src_file.is_file() {
            let _ = slice_charswap_segment_ffmpeg(
                &ffmpeg_bin,
                std::path::Path::new(&manifest.source_video_path),
                &seg_src_file,
                manifest.segments[pos].start_frame,
                manifest.segments[pos].num_frames,
                manifest.has_audio,
            );
        }

        let Ok(staged_seg) = stage_video_for_upscale(&ws_path_buf, &seg_src_file) else {
            return;
        };
        let Ok(staged_char) = resolve_comfy_image_input(&client, &manifest.character_image_path).await else {
            return;
        };
        let probed = probe_video_metadata(&ws_path_buf, std::path::Path::new(&manifest.source_video_path));
        let mut mask_opts = resolve_character_swap_mask_options(
            &client,
            probed.width,
            probed.height,
            manifest.megapixels,
            manifest.track_hands,
            manifest.mask_input.as_ref(),
        )
        .await
        .unwrap_or_default();
        if pos > 0 {
            mask_opts.positive_coords_json = None;
            mask_opts.negative_coords_json = None;
        }

        let ff_local = if pos == 0 {
            manifest.first_frame_path.clone()
        } else if manifest.segments[pos].is_scene_cut {
            None
        } else if let Some(prev_out) = manifest.segments[pos - 1].output_path.as_deref() {
            let prev_frames = manifest.segments[pos - 1].num_frames;
            let offset = ((prev_frames.saturating_sub(2)) as f64 / 24.0).max(0.0);
            extract_single_video_frame(&ws_path_buf, std::path::Path::new(prev_out), offset, "charswap_rechain").ok()
        } else {
            None
        };
        let staged_ff = match ff_local.as_deref() {
            Some(p) if std::path::Path::new(p).is_file() => resolve_comfy_image_input(&client, p).await.ok(),
            _ => None,
        };

        let wf_params = crate::workflows_video::CharacterSwapParams {
            input_video_filename: staged_seg,
            character_image_filename: staged_char,
            first_frame_filename: staged_ff,
            hw_config,
            pika_turbo_lora,
            enable_sol_attn: is_nvidia,
            enable_codecopsd: manifest.enable_codecopsd,
            megapixels: manifest.megapixels,
            start_sec: 0.0,
            duration_sec: (manifest.segments[pos].num_frames as f64 + 0.5) / 24.0,
            sam_threshold: manifest.sam_threshold,
            track_hands: manifest.track_hands,
            headroom: manifest.headroom,
            blur: manifest.blur,
            grow: manifest.grow,
            mask_mode: manifest.mask_mode.clone(),
            preserve_audio: manifest.preserve_audio,
            has_audio: manifest.has_audio,
            character_description: manifest.character_description.clone(),
            scene_description: manifest.scene_description.clone(),
            steps: manifest.steps,
            seed: resolved_seed,
            swap_scope: manifest.swap_scope.clone(),
            swap_method: manifest.swap_method.clone(),
            swap_lora_filename: crate::downloader::find_charswap_lora_rel_path(&manifest.workspace_path),
            mask_options: mask_opts,
        };
        let mut graph = crate::workflows_video::build_character_swap_workflow(&wf_params);
        crate::loras::resolve_workflow_lora_paths(&manifest.workspace_path, &mut graph);

        let cid = uuid::Uuid::new_v4().to_string();
        let Ok(prompt_res) = client.queue_prompt(&cid, graph).await else {
            return;
        };
        let outputs = crate::comfy_client::wait_for_prompt_with_progress(
            &client,
            &cid,
            &prompt_res.prompt_id,
            Some("Замена персонажа (генерация)"),
            |step, total_steps, phase, frac| {
                let f64_frac = (frac as f64).clamp(0.0, 1.0);
                let pct = (f64_frac * 92.0).min(92.0);
                let _ = app_clone.emit(
                    "charswap-batch-progress",
                    CharSwapBatchProgressPayload {
                        batch_id: manifest.batch_id.clone(),
                        job_id: job_id.clone(),
                        status: "running".to_string(),
                        current_segment: segment_index,
                        total_segments: total_segs,
                        phase: format!("Переделка отрезка {segment_index} из {total_segs} · {phase}"),
                        step,
                        total_steps,
                        segment_percent: f64_frac * 100.0,
                        overall_percent: pct,
                        elapsed_sec: started_at.elapsed().as_secs_f64(),
                        eta_sec: None,
                        segments: manifest.segments.clone(),
                        final_output_path: None,
                        error: None,
                    },
                );
            },
        )
        .await;

        let Ok(items) = outputs else {
            return;
        };
        let Some(first_out) = items.first() else {
            return;
        };
        let seg_out_local = batch_dir.join(format!("seg_{segment_index:02}.mp4"));
        let direct_out = if first_out.subfolder.is_empty() {
            comfy_out_dir.join(&first_out.filename)
        } else {
            comfy_out_dir.join(&first_out.subfolder).join(&first_out.filename)
        };
        if direct_out.is_file() {
            if std::fs::rename(&direct_out, &seg_out_local).is_err() {
                match std::fs::copy(&direct_out, &seg_out_local) {
                    Ok(_) => {
                        let _ = std::fs::remove_file(&direct_out);
                    }
                    Err(copy_err) => {
                        let msg = format!(
                            "Не удалось скопировать переделанный отрезок {segment_index}: {copy_err}"
                        );
                        let _ = app_clone.emit(
                            "charswap-batch-progress",
                            CharSwapBatchProgressPayload {
                                batch_id: manifest.batch_id.clone(),
                                job_id: job_id.clone(),
                                status: "failed".to_string(),
                                current_segment: segment_index,
                                total_segments: total_segs,
                                phase: msg.clone(),
                                step: 0,
                                total_steps: manifest.steps,
                                segment_percent: 0.0,
                                overall_percent: 0.0,
                                elapsed_sec: started_at.elapsed().as_secs_f64(),
                                eta_sec: None,
                                segments: manifest.segments.clone(),
                                final_output_path: None,
                                error: Some(msg.clone()),
                            },
                        );
                        let _ = app_clone.emit(
                            "comfy-error",
                            crate::comfy_client::ComfyErrorPayload {
                                job_id,
                                prompt_id: manifest.batch_id.clone(),
                                error: msg,
                            },
                        );
                        return;
                    }
                }
            }
        } else if let Ok(bytes) = client
            .view_image(&first_out.filename, Some(first_out.subfolder.as_str()), Some(first_out.r#type.as_str()))
            .await
        {
            let _ = std::fs::write(&seg_out_local, bytes);
        }

        manifest.segments[pos].status = "done".to_string();
        manifest.segments[pos].output_path = Some(seg_out_local.to_string_lossy().to_string());
        manifest.segments[pos].elapsed_sec = Some((started_at.elapsed().as_secs_f64() * 10.0).round() / 10.0);

        let built_prompt = crate::workflows_video::build_character_swap_prompt(
            &manifest.character_description,
            &manifest.scene_description,
            manifest.first_frame_path.is_some(),
            &manifest.swap_scope,
        );
        let done_refs: Vec<&CharSwapSegmentState> = manifest
            .segments
            .iter()
            .filter(|s| s.status == "done" && s.output_path.is_some())
            .collect();
        if let Ok((final_path, final_filename)) = finalize_charswap_concat_and_register(
            &ws_path_buf,
            &batch_dir,
            &manifest,
            &done_refs,
            started_at.elapsed().as_secs_f64(),
            &built_prompt,
        ) {
            manifest.final_output_path = Some(final_path.clone());
            if let Ok(s) = serde_json::to_string_pretty(&manifest) {
                let _ = std::fs::write(&manifest_path, s);
            }
            let _ = app_clone.emit(
                "charswap-batch-progress",
                CharSwapBatchProgressPayload {
                    batch_id: manifest.batch_id.clone(),
                    job_id: job_id.clone(),
                    status: "completed".to_string(),
                    current_segment: segment_index,
                    total_segments: total_segs,
                    phase: format!("Отрезок {segment_index} переделан и видео пересклеено!"),
                    step: manifest.steps,
                    total_steps: manifest.steps,
                    segment_percent: 100.0,
                    overall_percent: 100.0,
                    elapsed_sec: started_at.elapsed().as_secs_f64(),
                    eta_sec: Some(0.0),
                    segments: manifest.segments.clone(),
                    final_output_path: Some(final_path.clone()),
                    error: None,
                },
            );
            let _ = app_clone.emit(
                "comfy-complete",
                crate::comfy_client::ComfyCompletePayload {
                    job_id,
                    prompt_id: manifest.batch_id,
                    output_filename: Some(final_filename),
                    output_path: Some(final_path),
                    asset_id: None,
                    images: Vec::new(),
                },
            );
        }
    });

    Ok(job_id_ret)
}

#[tauri::command]
pub async fn interrupt_generation() -> Result<(), String> {
    GENERATION_CANCEL_EPOCH.fetch_add(1, std::sync::atomic::Ordering::SeqCst);
    let client = ComfyClient::new(None);
    let _ = client.interrupt().await;
    Ok(())
}

#[tauri::command]
pub fn get_generation_status(state: State<'_, AppState>) -> Result<GenerationStatusPayload, String> {
    let comfy_running = state.comfy.is_running.load(std::sync::atomic::Ordering::SeqCst);
    Ok(GenerationStatusPayload {
        is_generating: false,
        comfy_running,
        active_job_id: None,
    })
}

#[tauri::command]
pub fn compile_character_sheet(
    params: CharacterSheetParams,
) -> Result<CharacterSheetSpec, String> {
    Ok(crate::character_sheet::compile_character_sheet(&params))
}

#[tauri::command]
pub async fn list_library_assets(
    workspace_path: String,
    filter: Option<AssetFilter>,
    app: AppHandle,
) -> Result<Vec<AssetRecord>, String> {
    let ws = std::path::PathBuf::from(&workspace_path);
    let ws_bg = ws.clone();
    let assets = tokio::task::spawn_blocking(move || crate::gallery::list_assets(&ws, filter))
        .await
        .map_err(|e| format!("Ошибка потока Галереи: {e}"))??;
    crate::gallery::spawn_background_thumbnail_backfill(ws_bg, assets.clone(), app);
    Ok(assets)
}

#[tauri::command]
pub async fn import_library_asset(
    workspace_path: String,
    source_path: String,
) -> Result<AssetRecord, String> {
    tokio::task::spawn_blocking(move || {
        let ws = std::path::Path::new(&workspace_path);
        let mut rec = crate::gallery::import_asset(ws, &source_path)?;
        if matches!(
            rec.asset_type,
            crate::gallery::AssetType::Image
                | crate::gallery::AssetType::CharacterSheet
                | crate::gallery::AssetType::ImportedImage
        ) {
            if let Some(thumb) =
                crate::gallery::ensure_image_thumbnail(ws, std::path::Path::new(&rec.path))
            {
                rec.thumbnail_path = Some(thumb);
            }
        }
        Ok(rec)
    })
    .await
    .map_err(|e| format!("Ошибка потока импорта: {e}"))?
}

#[tauri::command]
pub async fn toggle_favorite_asset(
    workspace_path: String,
    id: String,
) -> Result<bool, String> {
    tokio::task::spawn_blocking(move || {
        crate::gallery::toggle_favorite(std::path::Path::new(&workspace_path), &id)
    })
    .await
    .map_err(|e| format!("Ошибка потока избранного: {e}"))?
}

#[tauri::command]
pub async fn delete_library_asset(
    workspace_path: String,
    id: String,
) -> Result<(), String> {
    tokio::task::spawn_blocking(move || {
        crate::gallery::delete_asset(std::path::Path::new(&workspace_path), &id)
    })
    .await
    .map_err(|e| format!("Ошибка потока удаления: {e}"))?
}

#[tauri::command]
pub async fn restore_library_asset(
    workspace_path: String,
    id: String,
) -> Result<crate::gallery::AssetRecord, String> {
    tokio::task::spawn_blocking(move || {
        crate::gallery::restore_asset(std::path::Path::new(&workspace_path), &id)
    })
    .await
    .map_err(|e| format!("Ошибка потока восстановления: {e}"))?
}

#[tauri::command]
pub fn open_asset_in_explorer(path: String) -> Result<(), String> {
    crate::gallery::open_in_explorer(&path)
}

#[tauri::command]
pub fn get_asset_generation_config(
    asset_path: String,
) -> Result<Option<crate::gallery::GenerationSidecarConfig>, String> {
    Ok(crate::gallery::read_generation_sidecar(std::path::Path::new(&asset_path)))
}

#[tauri::command]
pub fn get_system_pictures_dir(app: AppHandle) -> Option<String> {
    use tauri::Manager;
    app.path()
        .picture_dir()
        .ok()
        .map(|p| p.to_string_lossy().to_string())
}

#[tauri::command]
pub async fn save_clean_image_copy(
    source_path: String,
    destination_path: String,
) -> Result<String, String> {
    tokio::task::spawn_blocking(move || {
        crate::gallery::save_clean_image_copy(
            std::path::Path::new(&source_path),
            std::path::Path::new(&destination_path),
        )
    })
    .await
    .map_err(|e| format!("Ошибка потока сохранения: {e}"))?
}

#[tauri::command]
pub async fn generate_video(
    req: VideoGenerateRequest,
    state: State<'_, AppState>,
    app: AppHandle,
) -> Result<String, String> {
    let res = generate_video_inner(req, state, app).await;
    if let Err(ref e) = res {
        crate::logger::AppLogger::error("comfy", &format!("[generate_video] {e}"));
    }
    res
}

async fn generate_video_inner(
    req: VideoGenerateRequest,
    state: State<'_, AppState>,
    app: AppHandle,
) -> Result<String, String> {
    // 1. Guarantee VRAM safety by unloading llama.cpp
    let _ = crate::comfy_client::prepare_for_generation_from_app(&app).await;

    // 2. Resolve hardware specs & hardware quantization configuration
    let specs = crate::hardware::detect_hardware();
    let vram_gb = specs.gpu.vram_gb;
    let is_nvidia = specs.gpu.is_nvidia;
    let is_rtx50 = specs.gpu.supports_nvfp4 || specs.gpu.name.to_lowercase().contains("rtx 50");
    let mut hw_config = resolve_video_hardware_config(vram_gb, is_nvidia, is_rtx50);
    // Optional Fast Video VAE (INT8 ConvRot): user-controlled toggle in Settings
    let use_int8_vae = crate::downloader::load_workspace_config(&req.workspace_path)
        .map(|c| c.video_vae_int8_enabled)
        .unwrap_or(false)
        && crate::downloader::is_video_vae_int8_installed(&req.workspace_path);
    if use_int8_vae {
        hw_config.video_vae_filename = crate::workflows_video::VIDEO_VAE_INT8.to_string();
        crate::logger::AppLogger::info(
            "video",
            "Включён быстрый видео-кодек MiniMax H3 (INT8 VAE)",
        );
    }

    // Resolve requested video base model with graceful V3 -> V2 / PRISM -> 10Eros fallback.
    let ws_minimax_dir = std::path::Path::new(&req.workspace_path)
        .join("models")
        .join("minimax");
    let requested_video_model = req
        .video_base_model
        .as_deref()
        .map(str::trim)
        .map(str::to_ascii_lowercase);

    let (resolved_video_model_id, resolved_unet_filename) =
        crate::workflows_video::resolve_active_video_unet(
            &ws_minimax_dir,
            &specs.gpu,
            requested_video_model.as_deref(),
        );
    hw_config.unet_filename = resolved_unet_filename.to_string();

    let resolve_pika = |ws: &str| -> Option<String> {
        let pika_rel = format!(
            "video_loras\\Pika-H3-Flex-Turbo\\{}",
            crate::workflows_video::PIKA_FLEX_TURBO_8STEP_HD_LORA
        );
        let pika_abs = std::path::Path::new(ws)
            .join("loras")
            .join("video_loras")
            .join("Pika-H3-Flex-Turbo")
            .join(crate::workflows_video::PIKA_FLEX_TURBO_8STEP_HD_LORA);
        if pika_abs.is_file() {
            Some(pika_rel)
        } else {
            None
        }
    };

    let resolved_pika_turbo_lora: Option<String> =
        if crate::workflows_video::is_baked_turbo_unet(&hw_config.unet_filename) {
            None
        } else {
            let pika_opt = resolve_pika(&req.workspace_path);
            if pika_opt.is_none() {
                crate::logger::AppLogger::warn(
                    "video",
                    "Выбрана чистая видеомодель Singularity, но Pika H3 Flex Turbo 8-Step HD LoRA не найдена — генерация пойдёт без турбо-адаптера.",
                );
            }
            pika_opt
        };

    // Real `auto_unload_text_encoder`: flush cached `qwen3vl_32b` weights from RAM
    // on <= 36.5 GB RAM systems before queueing a heavy video UNet.
    if hw_config.auto_unload_text_encoder && specs.total_ram_gb <= 36.5 {
        crate::comfy_client::free_comfy_memory(Some(&app), 8188, true).await;
    }
    // P0.7: Protect against silent corruption when merging user LoRAs on top of int8_convrot weights
    let has_active_user_loras = req.selected_loras.iter().any(|l| l.on);
    if has_active_user_loras && hw_config.unet_filename.to_lowercase().contains("int8_convrot") {
        let diff_dir = std::path::Path::new(&req.workspace_path)
            .join("models")
            .join("diffusion_models");
        let gguf_fallback = [
            crate::workflows_video::UNET_10EROS_TURBO_Q5_K_M,
            crate::workflows_video::UNET_10EROS_TURBO_Q4_K_M,
            crate::workflows_video::UNET_10EROS_TURBO_Q3_K_M,
        ]
        .iter()
        .find(|cand| diff_dir.join(cand).is_file())
        .copied();
        if let Some(gguf) = gguf_fallback {
            crate::logger::AppLogger::info(
                "video",
                &format!(
                    "Подключены LoRA поверх int8_convrot — автоматическое переключение на безопасный GGUF ({gguf}) во избежание артефактов ConvRot."
                ),
            );
            hw_config.unet_filename = gguf.to_string();
        } else {
            crate::logger::AppLogger::warn(
                "video",
                "Внимание: подключение LoRA поверх int8_convrot может вызывать артефакты. Рекомендуется использовать GGUF-вариант модели.",
            );
        }
    }

    crate::logger::AppLogger::info(
        "video",
        &format!(
            "Активная видеомодель: {} ({}), Pika Turbo LoRA: {}",
            resolved_video_model_id,
            hw_config.unet_filename,
            resolved_pika_turbo_lora.as_deref().unwrap_or("нет")
        ),
    );

    // 3. Clamp duration according to VRAM tier
    let duration_seconds = if vram_gb < 10.0 {
        req.duration_seconds.min(5)
    } else if vram_gb < 15.0 {
        req.duration_seconds.min(10)
    } else {
        req.duration_seconds.min(15)
    };

    // 4. Resolve seed
    let resolved_seed = req.seed.unwrap_or_else(|| {
        (std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .unwrap_or_default()
            .as_millis() as i64)
            .abs()
    });

    let ws_root_for_upscale = std::path::Path::new(&req.workspace_path);
    let requested_upscale_mode = req.upscale_mode.as_deref().unwrap_or("fast");
    let (resolved_video_upscaler, resolved_video_seedvr2) = if req.enable_upscaler {
        resolve_upscaler_models(
            ws_root_for_upscale,
            &specs.preset.seedvr2_unet,
            requested_upscale_mode == "quality",
        )
    } else {
        (
            crate::workflows_image::DEFAULT_UPSCALE_MODEL.to_string(),
            None,
        )
    };
    let effective_video_upscale_mode = if !req.enable_upscaler {
        None
    } else if requested_upscale_mode == "rtx_vsr" {
        let rtx_vsr_dir = ws_root_for_upscale
            .join("comfyui")
            .join("ComfyUI")
            .join("custom_nodes")
            .join("ComfyUI_Nvidia_VFX_Nodes");
        if specs.gpu.is_nvidia && specs.gpu.is_rtx_20_plus && rtx_vsr_dir.is_dir() {
            Some("rtx_vsr".to_string())
        } else {
            Some("fast".to_string())
        }
    } else if requested_upscale_mode == "quality" && resolved_video_seedvr2.is_some() {
        Some("quality".to_string())
    } else {
        Some("fast".to_string())
    };

    let (aligned_width, aligned_height) = if matches!(
        req.mode,
        VideoGenerationMode::I2v | VideoGenerationMode::Fl2va
    ) {
        let src_dims = req
            .first_frame
            .as_deref()
            .map(str::trim)
            .filter(|p| !p.is_empty() && !p.starts_with("data:"))
            .map(|p| crate::gallery::read_image_dimensions(std::path::Path::new(p)));
        if let Some((sw, sh)) = src_dims.filter(|&(w, h)| w > 0 && h > 0) {
            let area = (req.width.max(256) as f64) * (req.height.max(256) as f64);
            let aspect = (sw as f64) / (sh as f64);
            let mut h = (area / aspect).sqrt();
            let mut w = h * aspect;
            let max_edge = 1344.0;
            if w > max_edge || h > max_edge {
                let s = max_edge / w.max(h);
                w *= s;
                h *= s;
            }
            (
                align_minimax_dim(w.round().max(256.0) as u32),
                align_minimax_dim(h.round().max(256.0) as u32),
            )
        } else {
            (align_minimax_dim(req.width), align_minimax_dim(req.height))
        }
    } else {
        (align_minimax_dim(req.width), align_minimax_dim(req.height))
    };
    let exact_duration_sec = exact_minimax_duration_sec(duration_seconds);
    let effective_loras = filter_video_loras(&req.selected_loras, &hw_config.unet_filename);
    let ref_image_size_str = req
        .ref_image_size
        .as_deref()
        .map(|s| {
            if s.trim().eq_ignore_ascii_case("max") {
                "max"
            } else {
                "match"
            }
        })
        .unwrap_or("match")
        .to_string();

    // Merge legacy `reference_audio` into `reference_audios` for backward compatibility
    let mut merged_reference_audios: Vec<String> = req
        .reference_audios
        .iter()
        .map(|s| s.trim().to_string())
        .filter(|s| !s.is_empty())
        .collect();
    if let Some(legacy_audio) = req
        .reference_audio
        .as_deref()
        .map(str::trim)
        .filter(|s| !s.is_empty())
    {
        if !merged_reference_audios.iter().any(|a| a == legacy_audio) {
            merged_reference_audios.push(legacy_audio.to_string());
        }
    }

    let requested_codecopsd: Option<String> = if req.mode == VideoGenerationMode::Ref2va
        && (!req.reference_images.is_empty() || !req.reference_videos.is_empty())
    {
        match req
            .codec_opsd_mode
            .as_deref()
            .map(str::trim)
            .map(str::to_ascii_lowercase)
            .as_deref()
        {
            Some("extra") => Some("extra".to_string()),
            Some("standard") => Some("standard".to_string()),
            _ => None,
        }
    } else {
        None
    };

    let effective_codecopsd = if requested_codecopsd.is_some() {
        if crate::downloader::is_codecopsd_installed(&req.workspace_path) {
            requested_codecopsd
        } else {
            crate::logger::AppLogger::warn(
                "video",
                "CodecOPSD запрошен, но не установлен на диске — используется стандартный Ref2VA",
            );
            None
        }
    } else {
        None
    };

    // Lakonik/pi-H3 2-step & 4-step accelerator (T2V / I2V / FL2VA on clean base Singularity V3/V2 only).
    // On baked-turbo models (PRISM / TurboFusion / 10Eros Turbo / PikaFlex), auto-switch to a clean base if installed;
    // otherwise block pi-H3 cleanly.
    let mut resolved_video_model_id = resolved_video_model_id;
    let mut resolved_pika_turbo_lora = resolved_pika_turbo_lora;
    let mut wants_pih3 = req.steps <= 4
        && matches!(
            req.mode,
            VideoGenerationMode::T2v | VideoGenerationMode::I2v | VideoGenerationMode::Fl2va
        );
    if wants_pih3 && crate::workflows_video::is_baked_turbo_unet(&hw_config.unet_filename) {
        if let Some(clean_base) =
            crate::workflows_video::resolve_installed_primary_video_unet(&ws_minimax_dir, &specs.gpu)
        {
            crate::logger::AppLogger::info(
                "video",
                &format!(
                    "pi-H3 ({} шага) несовместим с {} — автоматическое переключение на чистую базу {clean_base}.",
                    req.steps, hw_config.unet_filename
                ),
            );
            hw_config.unet_filename = clean_base.to_string();
            resolved_video_model_id =
                if clean_base == crate::workflows_video::UNET_SINGULARITY_V3_W4A8 {
                    "singularity_v3"
                } else {
                    "singularity_v2"
                };
            resolved_pika_turbo_lora = None;
        } else {
            crate::logger::AppLogger::warn(
                "video",
                &format!(
                    "pi-H3 ({} шага) заблокирован на {} (вшитый Turbo), чистая база не найдена.",
                    req.steps, hw_config.unet_filename
                ),
            );
            wants_pih3 = false;
        }
    }
    let (resolved_pih3_adapter, resolved_pih3_use_dwd) = if wants_pih3 {
        let pi_steps = if req.steps <= 2 { 2 } else { 4 };
        if !crate::downloader::is_piflow_node_installed(&req.workspace_path) {
            return Err(format!(
                "Ускоритель видео pi-H3 ({pi_steps} шага) не установлен (отсутствует ComfyUI-piFlow). Скачайте «Ускоритель видео pi-H3 (2 и 4 шага)» в Настройках → Модели и компоненты или выберите 6/8/12 шагов."
            ));
        }
        match crate::downloader::find_pih3_adapter_rel_path(
            &req.workspace_path,
            pi_steps,
            specs.gpu.is_nvidia,
        ) {
            Some((rel, is_dwd)) => {
                crate::logger::AppLogger::info(
                    "video",
                    &format!(
                        "Активирован ускоритель pi-H3 ({pi_steps} шага, {}): {rel}",
                        if is_dwd { "DWD Decode" } else { "VAE Decode" }
                    ),
                );
                (Some(rel), is_dwd)
            }
            None => {
                return Err(format!(
                    "Адаптер pi-H3 на {pi_steps} шага не найден на диске. Скачайте «Ускоритель видео pi-H3 (2 и 4 шага)» в Настройках → Модели и компоненты или выберите 6/8/12 шагов."
                ));
            }
        }
    } else {
        (None, false)
    };

    let effective_pika_lora = if resolved_pih3_adapter.is_some() {
        None
    } else {
        resolved_pika_turbo_lora
    };

    let mut params = CommonVideoParams {
        prompt: req.prompt.clone(),
        prompt_ru: req.prompt_ru.clone(),
        negative_prompt: req.negative_prompt.clone(),
        width: aligned_width,
        height: aligned_height,
        duration_seconds,
        fps: 24,
        steps: req.steps,
        cfg: req.cfg,
        sampler: req.sampler.clone(),
        scheduler: req.scheduler.clone(),
        seed: resolved_seed,
        enable_upscaler: req.enable_upscaler,
        upscale_mode: effective_video_upscale_mode.clone(),
        target_width: req.target_width,
        target_height: req.target_height,
        upscaler_model_name: Some(resolved_video_upscaler),
        seedvr2_unet: resolved_video_seedvr2,
        enable_audio: req.enable_audio,
        no_speech: req.no_speech,
        selected_loras: effective_loras.clone(),
        model_filename: hw_config.unet_filename.clone(),
        ref_image_size: ref_image_size_str.clone(),
        codec_opsd_mode: effective_codecopsd.clone(),
        codec_opsd_use_taeh3: effective_codecopsd.as_deref() == Some("extra")
            && crate::downloader::is_taeh3_installed(&req.workspace_path),
        video_base_model: Some(resolved_video_model_id.to_string()),
        pika_turbo_lora_path: effective_pika_lora,
        pih3_adapter_path: resolved_pih3_adapter,
        pih3_use_dwd: resolved_pih3_use_dwd,
        use_ref_audio_direct_output: false,
        lock_audio_start_sec: None,
        exact_duration_seconds: None,
        lock_audio_latent_filename: None,
        lock_silent_audio_latent: false,
    };

    // P1.13: Apply optional no-speech suppression before ambient soundscape fallback
    params.prompt = crate::workflows_video::apply_video_no_speech_prompt(&params.prompt, req.no_speech);
    params.prompt = crate::workflows_video::ensure_video_ambient_prompt(&params.prompt, req.enable_audio);
    if let Some(speech_warn) = crate::workflows_video::check_dialogue_speech_rate_warning(
        &params.prompt,
        exact_duration_sec as f64,
    ) {
        crate::logger::AppLogger::warn("video", &speech_warn);
    }

    let active_loras: Vec<String> = effective_loras.iter().map(|l| l.name.clone()).collect();

    let video_mode_str = match req.mode {
        VideoGenerationMode::T2v => "txt2vid",
        VideoGenerationMode::I2v => "img2vid",
        VideoGenerationMode::Fl2va => "flf2vid",
        VideoGenerationMode::Ref2va => "ref2vid",
    };
    let video_sidecar_loras: Vec<crate::gallery::SidecarLoraEntry> = effective_loras
        .iter()
        .map(|l| crate::gallery::SidecarLoraEntry {
            filename: l.name.clone(),
            weight: l.weight,
        })
        .collect();
    let video_sidecar = crate::gallery::GenerationSidecarConfig {
        schema_version: 1,
        app_version: env!("CARGO_PKG_VERSION").to_string(),
        created_at: crate::gallery::current_timestamp_iso(),
        generation_time_sec: None,
        filename: String::new(),
        file_path: String::new(),
        asset_type: "video".to_string(),
        mode: Some(video_mode_str.to_string()),
        user_prompt: req.user_prompt.clone().filter(|s| !s.trim().is_empty()),
        prompt_ru: req.prompt_ru.clone().filter(|s| !s.trim().is_empty()),
        prompt_en: if req.prompt.trim().is_empty() { None } else { Some(req.prompt.clone()) },
        negative_prompt: req.negative_prompt.clone().filter(|s| !s.trim().is_empty()),
        model: Some(hw_config.unet_filename.clone()),
        image_engine: None,
        seed: Some(resolved_seed),
        steps: Some(req.steps),
        cfg: Some(req.cfg),
        sampler: Some(req.sampler.clone()),
        scheduler: Some(req.scheduler.clone()),
        width: aligned_width,
        height: aligned_height,
        draft_mode: req.draft_mode,
        duration_sec: Some(exact_duration_sec),
        fps: Some(24),
        enable_audio: Some(req.enable_audio),
        video_upscale_mode: effective_video_upscale_mode.clone(),
        target_width: req.target_width,
        target_height: req.target_height,
        loras: video_sidecar_loras,
        reference_images: req.reference_images.clone(),
        first_frame: req.first_frame.clone(),
        last_frame: req.last_frame.clone(),
        reference_audio: merged_reference_audios.first().cloned(),
        reference_videos: req.reference_videos.clone(),
        reference_video_audio_flags: req.reference_video_audio_flags.clone(),
        reference_audios: merged_reference_audios.clone(),
        ref_image_size: if req.mode == VideoGenerationMode::Ref2va {
            Some(ref_image_size_str.clone())
        } else {
            None
        },
        codec_opsd_mode: effective_codecopsd.clone(),
        ..Default::default()
    };

    let mut meta = crate::comfy_client::GenerationMetadata {
        prompt_ru: req.prompt_ru.clone().filter(|s| !s.trim().is_empty()),
        prompt_en: if req.prompt.trim().is_empty() { None } else { Some(req.prompt.clone()) },
        loras: active_loras,
        seed: Some(resolved_seed),
        asset_type: Some(crate::gallery::AssetType::Video),
        duration: Some(exact_duration_sec),
        width: Some(aligned_width),
        height: Some(aligned_height),
        engine: None,
        sidecar: Some(video_sidecar),
        apply_watermark: req.apply_watermark,
        ..Default::default()
    };

    let client_id = uuid::Uuid::new_v4().to_string();
    let job_id = format!("job_{}", &client_id[..8]);

    let ws_path = std::path::Path::new(&req.workspace_path);
    let output_dir = crate::gallery::videos_output_dir(ws_path);
    if !output_dir.exists() {
        let _ = std::fs::create_dir_all(&output_dir);
    }

    // 5. Ensure ComfyUI process is started and listening on 127.0.0.1:8188 before uploading inputs
    if let Err(e) = state.comfy.ensure_started(&req.workspace_path, &state.processes, app.clone()).await {
        return Err(format!("Не удалось запустить ComfyUI: {e}"));
    }
    crate::comfy_client::free_comfy_if_engine_switched(&app, "minimax_h3").await;

    // 5b. If CodecOPSD was just installed while ComfyUI was already running, restart ComfyUI once so custom_nodes reload
    if effective_codecopsd.is_some() {
        let mut node_ok =
            crate::comfy::is_comfy_node_available("http://127.0.0.1:8188", "CodecOPSDRef2VAEncode")
                .await;
        if !node_ok {
            crate::logger::AppLogger::info(
                "video",
                "Нода CodecOPSDRef2VAEncode ещё не загружена в ComfyUI — перезапускаем ComfyUI для подхвата плагина...",
            );
            let _ = state.comfy.stop(&state.processes, app.clone());
            if let Err(e) = state
                .comfy
                .ensure_started(&req.workspace_path, &state.processes, app.clone())
                .await
            {
                return Err(format!("Не удалось перезапустить ComfyUI для CodecOPSD: {e}"));
            }
            node_ok = crate::comfy::is_comfy_node_available(
                "http://127.0.0.1:8188",
                "CodecOPSDRef2VAEncode",
            )
            .await;
        }
        if !node_ok {
            crate::logger::AppLogger::warn(
                "video",
                "CodecOPSDRef2VAEncode не найдена в ComfyUI после перезапуска — откат на стандартный MiniMaxH3ReferenceToVideo",
            );
            params.codec_opsd_mode = None;
            params.codec_opsd_use_taeh3 = false;
            if let Some(ref mut sc) = meta.sidecar {
                sc.codec_opsd_mode = None;
            }
        } else {
            crate::logger::AppLogger::info(
                "video",
                &format!(
                    "Активировано ускорение CodecOPSD (mode={}, taeh3={})",
                    effective_codecopsd.as_deref().unwrap_or("off"),
                    params.codec_opsd_use_taeh3
                ),
            );
        }
    }

    let client = ComfyClient::new(None);

    // 6. Upload data: URIs and local files to ComfyUI input/ and build ComfyUI workflow graph
    let graph = match req.mode {
        VideoGenerationMode::T2v => build_t2v_workflow(&params, &hw_config),
        VideoGenerationMode::I2v => {
            let first = resolve_comfy_image_input(
                &client,
                req.first_frame.as_deref().unwrap_or_default(),
            )
            .await?;
            build_i2v_workflow(&params, &hw_config, &first)
        }
        VideoGenerationMode::Fl2va => {
            let first = resolve_comfy_image_input(
                &client,
                req.first_frame.as_deref().unwrap_or_default(),
            )
            .await?;
            let last = resolve_comfy_image_input(
                &client,
                req.last_frame.as_deref().unwrap_or_default(),
            )
            .await?;
            build_fl2va_workflow(&params, &hw_config, &first, &last)
        }
        VideoGenerationMode::Ref2va => {
            let mut resolved_refs = Vec::with_capacity(req.reference_images.len());
            for item in &req.reference_images {
                let uploaded = resolve_comfy_image_input(&client, item).await?;
                if !uploaded.is_empty() {
                    resolved_refs.push(uploaded);
                }
            }
            let mut resolved_videos: Vec<(String, bool)> = Vec::new();
            for (idx, item) in req.reference_videos.iter().take(3).enumerate() {
                let prepped = preprocess_ref2va_video_if_needed(
                    ws_path,
                    item,
                    aligned_width,
                    aligned_height,
                );
                let resolved = resolve_comfy_media_input(ws_path, &prepped)?;
                if !resolved.is_empty() {
                    let include_audio = req
                        .reference_video_audio_flags
                        .get(idx)
                        .copied()
                        .unwrap_or(false);
                    resolved_videos.push((resolved, include_audio));
                }
            }
            let mut resolved_audios: Vec<String> = Vec::new();
            for item in merged_reference_audios.iter().take(3) {
                let resolved = resolve_comfy_media_input(ws_path, item)?;
                if !resolved.is_empty() {
                    resolved_audios.push(resolved);
                }
            }
            build_ref2va_workflow(
                &params,
                &hw_config,
                &resolved_refs,
                &resolved_videos,
                &resolved_audios,
            )
        }
    };

    let mut graph = graph;
    crate::loras::resolve_workflow_lora_paths(&req.workspace_path, &mut graph);
    if req.apply_watermark {
        let tag: String = client_id.chars().take(6).collect();
        crate::watermark::tag_workflow_save_nodes_for_watermark(&mut graph, &tag);
    }

    match client.queue_prompt(&client_id, graph).await {
        Ok(prompt_res) => {
            crate::comfy_client::spawn_comfy_ws_listener(
                app,
                client,
                client_id,
                job_id.clone(),
                prompt_res.prompt_id,
                Some(output_dir),
                Some(meta),
                crate::comfy_client::ComfyJobKind::VideoGen,
            );
        }
        Err(e) => {
            if cfg!(test) || std::env::var("XAXIX_MOCK_COMFY").is_ok() {
                eprintln!("[ComfyClient] queue_prompt failed ({e}), starting mock video generation for testing");
                crate::comfy_client::run_mock_video_generation(
                    app,
                    job_id.clone(),
                    format!("mock_{}", &client_id[..8]),
                    output_dir,
                    Some(meta),
                );
            } else {
                return Err(format!("Ошибка отправки задания видеогенерации в ComfyUI: {e}"));
            }
        }
    }

    Ok(job_id)
}

#[tauri::command]
pub async fn extract_last_frame(
    workspace_path: String,
    video_path: String,
) -> Result<AssetRecord, String> {
    crate::gallery::extract_last_frame(std::path::Path::new(&workspace_path), &video_path)
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct CharacterSheetPanelsResponse {
    pub source: String,
    pub panels_dir: Option<String>,
    pub layout: Option<String>,
    pub panels: Vec<crate::gallery::CharacterSheetPanel>,
}

fn cs_crop_role_priority(role: &str) -> usize {
    match role {
        "face_front" | "expr_neutral" => 0,
        "body_front" => 1,
        "body_side" => 2,
        "face_3q" | "face_3q_right" | "body_3q" => 3,
        "face_3q_left" => 4,
        "face_profile_left" => 5,
        "face_profile_right" => 6,
        "body_back" | "face_back" => 7,
        _ => 8,
    }
}

/// Computes deterministic crop rectangles `(panel_id, x, y, w, h)` for a character sheet collage,
/// accounting for the 6px white `ImageStitch` spacing, sorted in MiniMax H3-optimal order
/// (`face_front`, `body_front`, `body_side`/`face_3q`, `body_back`).
pub fn compute_character_sheet_crop_rects(
    width: u32,
    height: u32,
    layout_hint: Option<&str>,
) -> Vec<(&'static str, u32, u32, u32, u32)> {
    const SPACING: u32 = 6;
    let ratio = if height > 0 {
        width as f64 / height as f64
    } else {
        2.33
    };

    let layout = match layout_hint.map(|s| s.trim().to_ascii_lowercase()).as_deref() {
        Some("basic4" | "basic_4" | "4") => "basic4",
        Some("standard5" | "standard_5" | "5") => "standard5",
        Some("outfit4" | "outfit_4") => "outfit4",
        Some("grid2x2" | "2x2") => "grid2x2",
        Some("head6" | "head_6" | "6") => "head6",
        _ => {
            if (0.85..=1.12).contains(&ratio) {
                "grid2x2"
            } else if ratio < 1.55 {
                "head6"
            } else if ratio >= 2.75 || ratio < 1.92 {
                "standard5"
            } else {
                "basic4"
            }
        }
    };

    let build_horizontal = |ids: &[&'static str], weights: &[u32]| -> Vec<(&'static str, u32, u32, u32, u32)> {
        let count = ids.len() as u32;
        let total_gaps = SPACING * count.saturating_sub(1);
        let usable_w = width.saturating_sub(total_gaps).max(count);
        let weight_sum: u32 = weights.iter().sum::<u32>().max(1);
        let mut x = 0u32;
        let mut rects = Vec::with_capacity(ids.len());
        for (i, &id) in ids.iter().enumerate() {
            let cw = if i + 1 == ids.len() {
                width.saturating_sub(x).max(1)
            } else {
                ((usable_w as u64 * weights[i] as u64) / weight_sum as u64) as u32
            }
            .max(1);
            let clamped_w = cw.min(width.saturating_sub(x)).max(1);
            rects.push((id, x, 0, clamped_w, height.max(1)));
            x = x.saturating_add(clamped_w + SPACING);
        }
        rects
    };

    let raw_rects = match layout {
        "grid2x2" => {
            let ids = ["body_front", "body_back", "face_front", "face_3q"];
            let col_w = (width.saturating_sub(SPACING) / 2).max(1);
            let row_h = (height.saturating_sub(SPACING) / 2).max(1);
            let mut rects = Vec::with_capacity(4);
            for (idx, &id) in ids.iter().enumerate() {
                let col = (idx % 2) as u32;
                let row = (idx / 2) as u32;
                let x = col * (col_w + SPACING);
                let y = row * (row_h + SPACING);
                let cw = if col == 1 { width.saturating_sub(x).max(1) } else { col_w };
                let ch = if row == 1 { height.saturating_sub(y).max(1) } else { row_h };
                rects.push((id, x, y, cw, ch));
            }
            rects
        }
        "standard5" => {
            if ratio >= 2.75 {
                let ids = ["face_front", "face_3q", "body_front", "body_side", "body_back"];
                let weights = if width >= 3300 && (width as i32 - 3480).abs() <= 32 {
                    [768u32, 768, 640, 640, 640]
                } else {
                    [1u32, 1, 1, 1, 1]
                };
                build_horizontal(&ids, &weights)
            } else {
                // Compact 2-tier stitch: left column = [face_front, face_3q] stacked (square),
                // right block = [body_front, body_side, body_back] side by side.
                let row_h = (height.saturating_sub(SPACING) / 2).max(1);
                let left_w = row_h.min(width / 2).max(1);
                let bot_h = height.saturating_sub(row_h + SPACING).max(1);
                let rx = left_w + SPACING;
                let usable_rw = width.saturating_sub(rx + SPACING * 2).max(3);
                let bw = (usable_rw / 3).max(1);
                let b2_x = rx + bw + SPACING;
                let b3_x = rx + (bw + SPACING) * 2;
                let b3_w = width.saturating_sub(b3_x).max(1);
                vec![
                    ("face_front", 0, 0, left_w, row_h),
                    ("face_3q", 0, row_h + SPACING, left_w, bot_h),
                    ("body_front", rx, 0, bw, height.max(1)),
                    ("body_side", b2_x, 0, bw, height.max(1)),
                    ("body_back", b3_x, 0, b3_w, height.max(1)),
                ]
            }
        }
        "outfit4" => {
            let ids = ["body_front", "body_3q", "body_side", "body_back"];
            build_horizontal(&ids, &[1, 1, 1, 1])
        }
        "head6" => {
            let ids = [
                "face_front",
                "face_profile_left",
                "face_3q_right",
                "face_profile_right",
                "face_3q_left",
                "face_back",
            ];
            let col_w = (width.saturating_sub(SPACING * 2) / 3).max(1);
            let row_h = (height.saturating_sub(SPACING) / 2).max(1);
            let mut rects = Vec::with_capacity(6);
            for (idx, &id) in ids.iter().enumerate() {
                let col = (idx % 3) as u32;
                let row = (idx / 3) as u32;
                let x = col * (col_w + SPACING);
                let y = row * (row_h + SPACING);
                let cw = if col == 2 {
                    width.saturating_sub(x).max(1)
                } else {
                    col_w.min(width.saturating_sub(x)).max(1)
                };
                let ch = if row == 1 {
                    height.saturating_sub(y).max(1)
                } else {
                    row_h.min(height.saturating_sub(y)).max(1)
                };
                rects.push((id, x, y, cw, ch));
            }
            rects
        }
        _ => {
            // Basic4
            let ids = ["body_front", "body_side", "body_back", "face_front"];
            let weights = if width >= 2600 && (width as i32 - 2706).abs() <= 32 {
                [640u32, 640, 640, 768]
            } else {
                [1u32, 1, 1, 1]
            };
            build_horizontal(&ids, &weights)
        }
    };

    let mut ordered = raw_rects;
    ordered.sort_by_key(|(id, _, _, _, _)| cs_crop_role_priority(id));
    ordered
}

fn resolve_sheet_file_for_panels(
    workspace_path: &str,
    sheet_path: &str,
) -> Result<std::path::PathBuf, String> {
    let trimmed = sheet_path.trim();
    if trimmed.starts_with("data:") {
        let Some((bytes, _fname, _mime, ext)) = decode_local_or_data_image_bytes(trimmed)? else {
            return Err("Не удалось декодировать изображение карты персонажа (data URL).".to_string());
        };
        let staging_dir = std::path::Path::new(workspace_path)
            .join("outputs")
            .join("images")
            .join("panels")
            .join("_uploaded");
        std::fs::create_dir_all(&staging_dir)
            .map_err(|e| format!("Не удалось создать папку для ракурсов: {e}"))?;
        let mut h: u32 = 2166136261;
        for b in bytes.iter().take(4096) {
            h ^= *b as u32;
            h = h.wrapping_mul(16777619);
        }
        h ^= bytes.len() as u32;
        let materialized = staging_dir.join(format!("uploaded_sheet_{h:08x}.{ext}"));
        std::fs::write(&materialized, &bytes)
            .map_err(|e| format!("Не удалось сохранить временный файл карты персонажа: {e}"))?;
        Ok(materialized)
    } else {
        let clean_sheet = normalize_comfy_local_path(trimmed);
        let p = std::path::PathBuf::from(clean_sheet);
        if !p.is_file() {
            return Err(format!("Файл карты персонажа не найден: {}", p.display()));
        }
        Ok(p)
    }
}

#[tauri::command]
pub async fn get_character_sheet_panels(
    workspace_path: String,
    sheet_path: String,
) -> Result<CharacterSheetPanelsResponse, String> {
    let owned_sheet_path = resolve_sheet_file_for_panels(&workspace_path, &sheet_path)?;
    let sheet_file = owned_sheet_path.as_path();
    let ws_root = std::path::Path::new(&workspace_path);
    let sidecar = crate::gallery::read_generation_sidecar(sheet_file);
    let layout_hint = sidecar
        .as_ref()
        .and_then(|cfg| cfg.character_sheet_layout.clone());
    let expressions_mode = sidecar
        .as_ref()
        .and_then(|cfg| cfg.character_sheet_expressions_mode)
        .unwrap_or(false);

    // 1. Prefer direct lossless individual panel files captured from ComfyUI PreviewImage nodes
    if let Some(ref cfg) = sidecar {
        if !cfg.character_sheet_panels.is_empty() {
            let mut direct_panels = Vec::new();
            for p in &cfg.character_sheet_panels {
                let candidate = {
                    let abs = std::path::PathBuf::from(p.path.trim());
                    if abs.is_file() {
                        Some(abs)
                    } else if !p.relative_path.trim().is_empty() {
                        let rel = ws_root.join(p.relative_path.trim());
                        if rel.is_file() { Some(rel) } else { None }
                    } else {
                        None
                    }
                };
                if let Some(found) = candidate {
                    let mut cloned = p.clone();
                    cloned.path = found.to_string_lossy().to_string();
                    direct_panels.push(cloned);
                }
            }
            if !direct_panels.is_empty() {
                direct_panels.sort_by_key(|p| p.order);
                let panels_dir = std::path::Path::new(&direct_panels[0].path)
                    .parent()
                    .map(|p| p.to_string_lossy().to_string());
                return Ok(CharacterSheetPanelsResponse {
                    source: "direct".to_string(),
                    panels_dir,
                    layout: layout_hint,
                    panels: direct_panels,
                });
            }
        }
    }

    // 2. Fallback: deterministic ffmpeg crop for legacy stitched sheets
    let (width, height) = crate::gallery::read_image_dimensions(sheet_file);
    if width < 64 || height < 64 {
        return Err(format!(
            "Не удалось определить размеры изображения карты персонажа ({width}x{height})."
        ));
    }

    let mut rects = compute_character_sheet_crop_rects(width, height, layout_hint.as_deref());
    let is_head6 = matches!(
        layout_hint.as_deref().map(str::trim),
        Some("head_6" | "head6" | "6")
    );
    if is_head6 && expressions_mode {
        // Re-sort geometrically top-to-bottom, left-to-right so slots match expr_neutral..expr_fear
        rects.sort_by_key(|(_, x, y, _, _)| (*y / 32, *x));
        let expr_roles = [
            "expr_neutral",
            "expr_joy",
            "expr_surprise",
            "expr_angry",
            "expr_sad",
            "expr_fear",
        ];
        for (idx, item) in rects.iter_mut().enumerate() {
            if let Some(&er) = expr_roles.get(idx) {
                item.0 = er;
            }
        }
    }

    let raw_stem = sheet_file
        .file_stem()
        .and_then(|s| s.to_str())
        .unwrap_or("sheet");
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
    let safe_stem = if safe_stem.is_empty() {
        "sheet".to_string()
    } else {
        safe_stem
    };

    let panels_dir = ws_root
        .join("outputs")
        .join("images")
        .join("panels")
        .join(&safe_stem);
    std::fs::create_dir_all(&panels_dir)
        .map_err(|e| format!("Не удалось создать папку для панелей карты персонажа: {e}"))?;

    let ffmpeg_bin = crate::downloader::resolve_ffmpeg_path(ws_root);
    let is_outfit4 = matches!(
        layout_hint.as_deref().map(str::trim),
        Some("outfit_4" | "outfit4")
    );
    let mut out_panels = Vec::with_capacity(rects.len());

    for (idx, (panel_id, cx, cy, cw, ch)) in rects.into_iter().enumerate() {
        let fname = format!("panel_{}_{}.png", idx + 1, panel_id);
        let out_path = panels_dir.join(&fname);
        let already_exists = std::fs::metadata(&out_path)
            .map(|m| m.len() > 0)
            .unwrap_or(false);

        if !already_exists {
            let mut cmd = std::process::Command::new(&ffmpeg_bin);
            cmd.args([
                "-y",
                "-hide_banner",
                "-loglevel",
                "error",
                "-i",
                &sheet_file.to_string_lossy(),
                "-vf",
                &format!("crop={cw}:{ch}:{cx}:{cy}"),
                "-frames:v",
                "1",
                &out_path.to_string_lossy(),
            ]);
            #[cfg(windows)]
            {
                use std::os::windows::process::CommandExt;
                const CREATE_NO_WINDOW: u32 = 0x0800_0000;
                cmd.creation_flags(CREATE_NO_WINDOW);
            }
            let out = cmd.output().map_err(|e| {
                format!("Не удалось запустить ffmpeg для нарезки карты персонажа: {e}")
            })?;
            if !out.status.success() {
                let stderr = String::from_utf8_lossy(&out.stderr);
                return Err(format!(
                    "Ошибка ffmpeg при нарезке панели {panel_id}: {stderr}"
                ));
            }
        }

        out_panels.push(crate::gallery::CharacterSheetPanel {
            role: panel_id.to_string(),
            group: crate::character_sheet::cs_panel_group(panel_id).to_string(),
            label_ru: crate::character_sheet::cs_panel_role_label_ru(panel_id).to_string(),
            path: out_path.to_string_lossy().to_string(),
            relative_path: format!("outputs/images/panels/{safe_stem}/{fname}"),
            width: cw,
            height: ch,
            headless: is_outfit4,
            order: idx,
        });
    }

    Ok(CharacterSheetPanelsResponse {
        source: "cropped_fallback".to_string(),
        panels_dir: Some(panels_dir.to_string_lossy().to_string()),
        layout: layout_hint,
        panels: out_panels,
    })
}

#[tauri::command]
pub async fn extract_character_sheet_panels(
    workspace_path: String,
    sheet_path: String,
) -> Result<Vec<String>, String> {
    let mut resp = get_character_sheet_panels(workspace_path, sheet_path).await?;
    resp.panels
        .sort_by_key(|p| (cs_crop_role_priority(&p.role), p.order));
    Ok(resp.panels.into_iter().map(|p| p.path).collect())
}

#[tauri::command]
pub fn get_director_module_status(workspace_path: String) -> Result<DirectorModuleStatus, String> {
    Ok(crate::downloader::check_director_module_status(&workspace_path))
}

#[tauri::command]
pub async fn install_director_module(workspace_path: String, app: AppHandle) -> Result<(), String> {
    crate::downloader::install_director_module(&workspace_path, &app).await
}

#[tauri::command]
pub fn list_director_projects(workspace_path: String) -> Result<Vec<DirectorProject>, String> {
    crate::director::list_director_projects(&workspace_path)
}

#[tauri::command]
pub fn get_director_project(workspace_path: String, project_id: String) -> Result<DirectorProject, String> {
    crate::director::get_director_project(&workspace_path, &project_id)
}

#[tauri::command]
pub fn create_director_project(
    workspace_path: String,
    title: String,
    aspect_ratio: Option<String>,
) -> Result<DirectorProject, String> {
    crate::director::create_director_project(&workspace_path, &title, aspect_ratio.as_deref())
}

#[tauri::command]
pub fn save_director_project(
    workspace_path: String,
    project: DirectorProject,
) -> Result<DirectorProject, String> {
    crate::director::save_director_project(&workspace_path, project)
}

#[tauri::command]
pub fn delete_director_project(workspace_path: String, project_id: String) -> Result<(), String> {
    crate::director::delete_director_project(&workspace_path, &project_id)
}

#[tauri::command]
pub async fn director_split_script(
    workspace_path: String,
    idea: String,
    scene_count: Option<u32>,
    style: Option<String>,
    music_duration_sec: Option<u32>,
    music_plan: Option<String>,
) -> Result<Vec<SplitSceneSpec>, String> {
    crate::prompt_agent::split_director_script(
        &workspace_path,
        &idea,
        scene_count,
        style.as_deref(),
        music_duration_sec,
        music_plan.as_deref(),
    )
    .await
}

#[tauri::command]
pub async fn render_director_scene(
    workspace_path: String,
    project_id: String,
    scene_id: String,
    app: AppHandle,
) -> Result<DirectorTake, String> {
    let res = crate::workflows_director::render_director_scene(
        &workspace_path,
        &project_id,
        &scene_id,
        Some(&app),
    )
    .await;
    if let Err(ref e) = res {
        crate::logger::AppLogger::error("director", &format!("[render_director_scene] {e}"));
    }
    res
}

#[tauri::command]
pub async fn render_director_project(
    workspace_path: String,
    project_id: String,
    app: AppHandle,
) -> Result<(), String> {
    let res = crate::workflows_director::render_director_project(
        &workspace_path,
        &project_id,
        Some(&app),
    )
    .await
    .map(|_| ());
    if let Err(ref e) = res {
        crate::logger::AppLogger::error("director", &format!("[render_director_project] {e}"));
    }
    res
}

#[tauri::command]
pub fn assemble_director_video(
    workspace_path: String,
    project_id: String,
    apply_watermark: Option<bool>,
) -> Result<String, String> {
    let out_path = crate::director::assemble_director_video(&workspace_path, &project_id)?;
    if apply_watermark.unwrap_or(false) {
        let wm_png = crate::watermark::watermark_rendered_path(&workspace_path);
        if !wm_png.is_file() {
            crate::logger::AppLogger::warn(
                "watermark",
                "Файл подписи watermark_rendered.png не найден — итоговый клип Режиссёра сохранён без подписи.",
            );
        } else if let Ok(ws_cfg) = crate::downloader::load_workspace_config(&workspace_path) {
            let p = std::path::Path::new(&out_path);
            if let Err(e) = crate::watermark::apply_watermark_to_video(
                &workspace_path,
                p,
                p,
                &wm_png,
                &ws_cfg.watermark,
            ) {
                crate::logger::AppLogger::warn(
                    "watermark",
                    &format!("Не удалось наложить подпись на клип Режиссёра: {e}"),
                );
            }
        }
    }
    Ok(out_path)
}

#[tauri::command]
pub fn export_director_subtitles_srt(
    workspace_path: String,
    project_id: String,
) -> Result<String, String> {
    crate::director::export_director_subtitles_srt(&workspace_path, &project_id)
}

#[tauri::command]
pub async fn director_upscale_scene_take(
    workspace_path: String,
    project_id: String,
    scene_id: String,
    take_id: String,
    state: State<'_, AppState>,
    app: AppHandle,
) -> Result<DirectorProject, String> {
    let project = crate::director::get_director_project(&workspace_path, &project_id)?;
    let scene = project
        .scenes
        .iter()
        .find(|s| s.id == scene_id)
        .ok_or_else(|| "Сцена не найдена в проекте.".to_string())?;
    if scene.active_take_id.as_deref() != Some(take_id.as_str()) {
        return Err(
            "Этот дубль устарел (video_stale). Сначала синхронизируйте таймлайн с раскадровкой."
                .to_string(),
        );
    }
    let old_take = scene
        .takes
        .iter()
        .find(|t| t.id == take_id)
        .ok_or_else(|| "Дубль не найден.".to_string())?;
    let source_path = old_take.video_path.clone();
    let old_duration = old_take.duration_sec;
    let old_seed = old_take.seed;
    let old_thumb = old_take.thumbnail_path.clone();
    let method = match project.upscale_mode.as_deref() {
        Some("seedvr2") | Some("quality") => "quality",
        Some("rtx_vsr") => "rtx_vsr",
        _ => "fast",
    }
    .to_string();

    let upscaled_path = upscale_video(
        UpscaleVideoRequest {
            workspace_path: workspace_path.clone(),
            source_path,
            method,
            target_preset: "2x".to_string(),
        },
        state,
        app,
    )
    .await?;

    let mut project = crate::director::get_director_project(&workspace_path, &project_id)?;
    let new_take_id = uuid::Uuid::new_v4().to_string();
    let new_take = crate::director::DirectorTake {
        id: new_take_id.clone(),
        scene_id: scene_id.clone(),
        video_path: upscaled_path,
        seed: old_seed,
        duration_sec: old_duration,
        created_at: crate::director::chrono_now_string(),
        thumbnail_path: old_thumb,
        is_draft: false,
        actual_duration_sec: None,
    };
    if let Some(sc) = project.scenes.iter_mut().find(|s| s.id == scene_id) {
        sc.takes.push(new_take);
        sc.active_take_id = Some(new_take_id.clone());
    }
    if let Some(ref mut tl) = project.timeline {
        for clip in &mut tl.clips {
            if clip.scene_id == scene_id && clip.take_id == take_id {
                clip.take_id = new_take_id.clone();
            }
        }
    }
    project.updated_at = crate::director::chrono_now_string();
    crate::director::save_director_project(&workspace_path, project.clone())?;
    Ok(project)
}

#[tauri::command]
pub fn create_director_project_v2(
    workspace_path: String,
    title: String,
    aspect_ratio: Option<String>,
    project_mode: crate::director::ProjectMode,
    draft_mode: Option<bool>,
) -> Result<DirectorProject, String> {
    let mut project = crate::director::create_director_project_v2(
        &workspace_path,
        &title,
        aspect_ratio.as_deref(),
        project_mode,
    )?;
    if let Some(draft) = draft_mode {
        project.draft_mode = draft;
        project = crate::director::save_director_project(&workspace_path, project)?;
    }
    Ok(project)
}

#[tauri::command]
pub async fn analyze_director_song(
    workspace_path: String,
    project_id: String,
    audio_path: String,
    language: Option<String>,
    lyrics_hint: Option<String>,
) -> Result<crate::director::DirectorMusicAnalysis, String> {
    let ws = workspace_path.clone();
    let ap = audio_path.clone();
    let lang = language.clone();
    let hint = lyrics_hint.clone();

    let analysis = tauri::async_runtime::spawn_blocking(move || -> Result<crate::director::DirectorMusicAnalysis, String> {
        let t0 = std::time::Instant::now();
        let (duration_sec, bpm, energy_step_sec, energy_curve) =
            crate::sheetsage::analyze_song_energy_and_bpm(&ws, &ap)?;
        let energy_elapsed = t0.elapsed().as_secs_f32();
        crate::logger::AppLogger::info(
            "director",
            &format!(
                "Анализ BPM/энергии завершён за {:.1}с (длительность {:.1}с, {:.0} BPM)",
                energy_elapsed, duration_sec, bpm
            ),
        );

        let t1 = std::time::Instant::now();
        let transcript = if let Some(ref h) = hint {
            if let Some(mut lrc) = crate::whisper::parse_lrc_lyrics(h, duration_sec) {
                if lrc.language.is_none() {
                    lrc.language = lang.clone();
                }
                crate::logger::AppLogger::info(
                    "director",
                    &format!("Использованы точные таймкоды LRC ({} строк)", lrc.segments.len()),
                );
                lrc
            } else {
                crate::whisper::transcribe_audio_file_with_prompt(
                    &ws,
                    std::path::Path::new(&ap),
                    lang.as_deref(),
                    Some(h.as_str()),
                )
                .unwrap_or_default()
            }
        } else {
            crate::whisper::transcribe_audio_file_with_prompt(
                &ws,
                std::path::Path::new(&ap),
                lang.as_deref(),
                None,
            )
            .unwrap_or_default()
        };
        let whisper_elapsed = t1.elapsed().as_secs_f32();
        crate::logger::AppLogger::info(
            "director",
            &format!(
                "Whisper CPU завершён за {:.1}с (язык={:?}, сегментов={})",
                whisper_elapsed,
                lang.as_deref().unwrap_or("auto"),
                transcript.segments.len()
            ),
        );

        Ok(crate::sheetsage::merge_whisper_and_energy_to_music_analysis(
            duration_sec,
            bpm,
            energy_step_sec,
            energy_curve,
            transcript,
        ))
    })
    .await
    .map_err(|e| format!("Ошибка фонового анализа аудио: {e}"))??;

    // Persist on project.json
    if let Ok(mut project) = crate::director::get_director_project(&workspace_path, &project_id) {
        project.global_audio_path = Some(audio_path);
        project.music_analysis = Some(analysis.clone());
        // Suggest a fast ~28s working segment starting from first vocal on long songs (>45s)
        if analysis.duration_sec > 45.0
            && project.clip_start_sec.is_none()
            && project.clip_end_sec.is_none()
        {
            let default_start = analysis
                .transcript
                .segments
                .first()
                .map(|s| (s.start_sec - 0.5).max(0.0))
                .unwrap_or(0.0);
            let default_end = (default_start + 28.0).min(analysis.duration_sec);
            project.clip_start_sec = Some((default_start * 10.0).round() / 10.0);
            project.clip_end_sec = Some((default_end * 10.0).round() / 10.0);
        }
        crate::director::save_director_project(&workspace_path, project)
        .map_err(|e| format!("Не удалось сохранить проект после анализа трека: {e}"))?;
    }

    Ok(analysis)
}

#[tauri::command]
pub async fn save_director_dropped_audio(
    workspace_path: String,
    project_id: String,
    filename: String,
    bytes: Vec<u8>,
) -> Result<String, String> {
    if bytes.is_empty() {
        return Err("Переданный аудиофайл пуст.".to_string());
    }
    let safe_name: String = std::path::Path::new(&filename)
        .file_name()
        .and_then(|n| n.to_str())
        .unwrap_or("track.mp3")
        .chars()
        .map(|c| {
            if c.is_alphanumeric() || matches!(c, '.' | '_' | '-' | ' ') {
                c
            } else {
                '_'
            }
        })
        .collect();
    let ext = std::path::Path::new(&safe_name)
        .extension()
        .and_then(|e| e.to_str())
        .unwrap_or("")
        .to_ascii_lowercase();
    if !matches!(ext.as_str(), "mp3" | "wav" | "flac" | "m4a" | "ogg" | "aac") {
        return Err(format!(
            "Неподдерживаемый формат аудио: .{ext}. Используйте MP3, WAV, FLAC, M4A, OGG или AAC."
        ));
    }
    tauri::async_runtime::spawn_blocking(move || {
        let dir = crate::director::project_dir(std::path::Path::new(&workspace_path), &project_id)
            .join("audio");
        std::fs::create_dir_all(&dir)
            .map_err(|e| format!("Не удалось создать папку audio: {e}"))?;
        let dst = dir.join(&safe_name);
        std::fs::write(&dst, bytes)
            .map_err(|e| format!("Не удалось сохранить аудиофайл: {e}"))?;
        Ok(dst.to_string_lossy().to_string())
    })
    .await
    .map_err(|e| format!("Ошибка фоновой записи аудио: {e}"))?
}

/// Saves a dragged-and-dropped media file (image/video/audio) from WebView2 HTML5 DnD
/// into `<workspace>/temp/dropped/` and returns its absolute path on disk.
#[tauri::command]
pub async fn save_dropped_temp_media(
    workspace_path: String,
    filename: String,
    bytes: Vec<u8>,
) -> Result<String, String> {
    if bytes.is_empty() {
        return Err("Переданный файл пуст.".to_string());
    }
    let safe_name: String = std::path::Path::new(&filename)
        .file_name()
        .and_then(|n| n.to_str())
        .unwrap_or("dropped.bin")
        .chars()
        .map(|c| {
            if c.is_alphanumeric() || matches!(c, '.' | '_' | '-' | ' ') {
                c
            } else {
                '_'
            }
        })
        .collect();
    let ext = std::path::Path::new(&safe_name)
        .extension()
        .and_then(|e| e.to_str())
        .unwrap_or("")
        .to_ascii_lowercase();
    if !matches!(
        ext.as_str(),
        "png" | "jpg" | "jpeg" | "webp" | "mp4" | "webm" | "mov" | "wav" | "mp3" | "ogg" | "flac" | "m4a" | "opus" | "aac"
    ) {
        return Err(format!("Неподдерживаемый формат файла: .{ext}"));
    }
    tauri::async_runtime::spawn_blocking(move || {
        let dir = std::path::Path::new(&workspace_path)
            .join("temp")
            .join("dropped");
        std::fs::create_dir_all(&dir)
            .map_err(|e| format!("Не удалось создать папку temp/dropped: {e}"))?;
        let prefix = &uuid::Uuid::new_v4().simple().to_string()[..8];
        let dst = dir.join(format!("{prefix}_{safe_name}"));
        std::fs::write(&dst, bytes)
            .map_err(|e| format!("Не удалось сохранить перетащенный файл: {e}"))?;
        Ok(dst.to_string_lossy().to_string())
    })
    .await
    .map_err(|e| format!("Ошибка фоновой записи файла: {e}"))?
}

#[tauri::command]
pub fn slice_director_audio_clip(
    workspace_path: String,
    project_id: String,
    scene_id: String,
    source_audio: String,
    start_sec: f64,
    end_sec: f64,
) -> Result<String, String> {
    let wav_path = crate::director::slice_audio_clip(
        &workspace_path,
        &project_id,
        &scene_id,
        &source_audio,
        start_sec,
        end_sec,
    )?;

    if let Ok(mut project) = crate::director::get_director_project(&workspace_path, &project_id) {
        if let Some(scene) = project.scenes.iter_mut().find(|s| s.id == scene_id) {
            scene.audio_clip_path = Some(wav_path.clone());
            scene.audio_start_sec = Some(start_sec);
            scene.audio_end_sec = Some(end_sec);
            crate::director::save_director_project(&workspace_path, project)
        .map_err(|e| format!("Не удалось сохранить проект после генерации образа: {e}"))?;
        }
    }

    Ok(wav_path)
}

#[tauri::command]
pub async fn director_generate_script_and_bible(
    workspace_path: String,
    project_id: String,
    idea: String,
    style: Option<String>,
    director_tone: Option<String>,
    state: State<'_, AppState>,
    app: AppHandle,
) -> Result<crate::director_planner::DirectorScriptBibleResult, String> {
    // Best-effort on-demand llama.cpp startup (offline fallback handles failure)
    let _ = ensure_llm_ready(workspace_path.clone(), state, app).await;

    let mut project = crate::director::get_director_project(&workspace_path, &project_id)?;
    if crate::director_planner::ensure_bible_assets_vlm_passports(
        &workspace_path,
        &mut project.bible_assets,
    )
    .await
    {
        let _ = crate::director::save_director_project(&workspace_path, project.clone());
    }
    let music_plan_text = project
        .music_analysis
        .as_ref()
        .map(|m| m.plan_text.as_str());

    let effective_style = style
        .as_deref()
        .filter(|s| !s.trim().is_empty())
        .or_else(|| {
            if project.visual_style.trim().is_empty() {
                None
            } else {
                Some(project.visual_style.as_str())
            }
        });
    let mut lookbook_proj = project.clone();
    if let Some(st) = effective_style {
        lookbook_proj.visual_style = st.trim().to_string();
    }
    if let Some(dt) = director_tone.as_deref() {
        if !dt.trim().is_empty() {
            lookbook_proj.director_tone = dt.trim().to_string();
        }
    }
    let precast_assets: Vec<crate::director::DirectorBibleAsset> = project
        .bible_assets
        .iter()
        .filter(|a| a.character_card_id.is_some() || !a.image_paths.is_empty())
        .cloned()
        .collect();
    let lookbook_en = crate::director_planner::format_lookbook_en(&lookbook_proj);
    let mut result = crate::director_planner::generate_director_script_and_bible(
        &workspace_path,
        &idea,
        effective_style,
        project.project_mode,
        music_plan_text,
        if lookbook_en.trim().is_empty() {
            None
        } else {
            Some(lookbook_en.as_str())
        },
        &precast_assets,
        project.is_voiceover_audio(),
    )
    .await?;

    // Merge all pinned user assets (Character, Location, Prop) without overwriting their photos/cards,
    // while cleanly replacing stale AI-only drafts on regeneration.
    let merged_bible = crate::director_planner::merge_precast_and_generated_bible(
        &precast_assets,
        &result.bible_assets,
    );
    result.bible_assets = merged_bible.clone();

    let specs_bible = crate::hardware::detect_hardware();
    let ws_root_bible = std::path::PathBuf::from(&workspace_path);
    let preferred_bible_engine = project
        .bible_image_engine
        .clone()
        .filter(|s| !s.trim().is_empty());
    let active_bible_engine = resolve_refine_engine_and_models(
        &ws_root_bible,
        &specs_bible.preset,
        preferred_bible_engine.as_deref(),
    )
    .map(|(eng, ..)| eng)
    .unwrap_or_else(|_| preferred_bible_engine.unwrap_or_else(|| "qwen_21".to_string()));
    let lookbook_lp_bible = crate::director_planner::format_lookbook_lighting_palette_en(&lookbook_proj);
    for asset in &mut result.bible_assets {
        if asset.image_paths.is_empty()
            && asset.character_card_id.is_none()
            && !asset.description_ru.trim().is_empty()
        {
            asset.description_en = enhance_bible_asset_prompt_en(
                &workspace_path,
                asset.kind,
                asset.description_ru.trim(),
                asset.description_en.trim(),
                &active_bible_engine,
                &lookbook_lp_bible,
                &project.visual_style,
            )
            .await;
        }
    }

    let mut updated = project;
    updated.story_idea = idea;
    updated.script_ru = result.script_ru.clone();
    if let Some(st) = style {
        if !st.trim().is_empty() {
            updated.visual_style = st.trim().to_string();
        }
    }
    if let Some(dt) = director_tone {
        if !dt.trim().is_empty() {
            updated.director_tone = dt.trim().to_string();
        }
    }
    if !result.title.trim().is_empty() && updated.title.trim().is_empty() {
        updated.title = result.title.clone();
    }
    updated.bible_assets = result.bible_assets.clone();
    crate::director::save_director_project(&workspace_path, updated)
        .map_err(|e| format!("Не удалось сохранить проект после генерации сценария: {e}"))?;

    Ok(result)
}

#[tauri::command]
pub async fn director_audit_and_improve_script(
    workspace_path: String,
    project_id: String,
    state: State<'_, AppState>,
    app: AppHandle,
) -> Result<crate::director_planner::DirectorScriptAuditResult, String> {
    let _ = ensure_llm_ready(workspace_path.clone(), state, app).await;
    let mut project = crate::director::get_director_project(&workspace_path, &project_id)?;
    let tone = if project.director_tone.trim().is_empty() {
        None
    } else {
        Some(project.director_tone.as_str())
    };
    let res = crate::director_planner::audit_and_improve_script(
        &workspace_path,
        &project.script_ru,
        &project.story_idea,
        tone,
    )
    .await?;
    if !res.used_fallback && !res.script_ru.trim().is_empty() {
        project.script_ru = res.script_ru.clone();
        crate::director::save_director_project(&workspace_path, project)
        .map_err(|e| format!("Не удалось сохранить проект после генерации образа: {e}"))?;
    }
    Ok(res)
}

#[tauri::command]
pub fn director_apply_shot_fix(
    workspace_path: String,
    project_id: String,
    scene_id: String,
    fix_kind: String,
) -> Result<String, String> {
    let mut project = crate::director::get_director_project(&workspace_path, &project_id)?;
    let scene = project
        .scenes
        .iter_mut()
        .find(|s| s.id == scene_id)
        .ok_or_else(|| format!("План не найден: {scene_id}"))?;
    let updated_prompt =
        crate::director_planner::apply_shot_fix_to_prompt(&scene.prompt_en, &fix_kind);
    scene.prompt_en = updated_prompt.clone();
    crate::director::save_director_project(&workspace_path, project)
        .map_err(|e| format!("Не удалось сохранить проект после генерации образа: {e}"))?;
    Ok(updated_prompt)
}

#[tauri::command]
pub async fn director_break_into_shots(
    workspace_path: String,
    project_id: String,
    style: Option<String>,
    start_sec: Option<f64>,
    end_sec: Option<f64>,
    state: State<'_, AppState>,
    app: AppHandle,
) -> Result<Vec<crate::director::DirectorScene>, String> {
    // Best-effort on-demand llama.cpp startup
    let _ = ensure_llm_ready(workspace_path.clone(), state, app).await;

    let mut project = crate::director::get_director_project(&workspace_path, &project_id)?;
    if crate::director_planner::ensure_bible_assets_vlm_passports(
        &workspace_path,
        &mut project.bible_assets,
    )
    .await
    {
        let _ = crate::director::save_director_project(&workspace_path, project.clone());
    }
    let mut scenes = match project.project_mode {
        crate::director::ProjectMode::MiniFilm => {
            crate::director_planner::break_film_into_shots(
                &workspace_path,
                &project,
                style.as_deref(),
            )
            .await?
        }
        crate::director::ProjectMode::MusicClip => {
            let s0 = start_sec.unwrap_or(0.0);
            let s1 = end_sec.unwrap_or_else(|| {
                project
                    .music_analysis
                    .as_ref()
                    .map(|m| m.duration_sec)
                    .unwrap_or(30.0)
            });
            crate::director_planner::break_music_clip_into_shots(
                &workspace_path,
                &project,
                style.as_deref(),
                s0,
                s1,
            )
            .await?
        }
    };

    // Auto-slice WAV clips for Lipsync shots when global_audio_path is present
    if let Some(ref audio_src) = project.global_audio_path {
        if std::path::Path::new(audio_src).is_file() {
            for scene in &mut scenes {
                if scene.shot_type == crate::director::ShotType::Lipsync {
                    if let (Some(t0), Some(t1)) = (scene.audio_start_sec, scene.audio_end_sec) {
                        let sliced = if project.project_mode == crate::director::ProjectMode::MusicClip {
                            crate::director::slice_vocal_lipsync_audio_clip(
                                &workspace_path,
                                &project_id,
                                &scene.id,
                                audio_src,
                                t0,
                                t1,
                            )
                        } else {
                            crate::director::slice_audio_clip(
                                &workspace_path,
                                &project_id,
                                &scene.id,
                                audio_src,
                                t0,
                                t1,
                            )
                        };
                        if let Ok(wav_path) = sliced {
                            scene.audio_clip_path = Some(wav_path);
                        }
                    }
                }
            }
        }
    }

    project.scenes = scenes.clone();
    crate::director::save_director_project(&workspace_path, project)
        .map_err(|e| format!("Не удалось сохранить проект после генерации образа: {e}"))?;
    Ok(scenes)
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum BiblePromptStrategy {
    UseManual(String),
    RebuildFromRu(String),
}

/// Decides whether to preserve a manually edited EN prompt or rebuild it from RU via the Image Prompt Agent.
pub fn resolve_bible_asset_prompt_strategy(
    prompt_override: Option<&str>,
    description_en: &str,
    description_ru: &str,
    name: &str,
) -> BiblePromptStrategy {
    let has_cyrillic = |s: &str| s.chars().any(|c| matches!(c, '\u{0400}'..='\u{04FF}'));
    if let Some(ov) = prompt_override
        .map(str::trim)
        .filter(|s| !s.is_empty())
    {
        return BiblePromptStrategy::UseManual(ov.to_string());
    }
    let en = description_en.trim();
    if !en.is_empty() && !has_cyrillic(en) {
        return BiblePromptStrategy::UseManual(en.to_string());
    }
    let ru_source = if !description_ru.trim().is_empty() {
        description_ru.trim()
    } else if !en.is_empty() {
        en
    } else {
        name.trim()
    };
    BiblePromptStrategy::RebuildFromRu(ru_source.to_string())
}

/// Runs the unified Image Prompt Agent (`prompt_agent::execute_enhance_prompt`) on a Casting card's
/// Russian description using the active image engine. Safely falls back if `llama.cpp` is unavailable.
async fn enhance_bible_asset_prompt_en(
    workspace_path: &str,
    kind: crate::director::BibleAssetKind,
    ru_source: &str,
    fallback_en: &str,
    engine: &str,
    lookbook_lp: &str,
    visual_style: &str,
) -> String {
    let non_photo = crate::director_planner::is_non_photorealistic_style(visual_style);
    let non_standing = crate::director_planner::description_has_non_standing_pose(ru_source);
    let style_label = visual_style.trim();
    let framing_hint = match kind {
        crate::director::BibleAssetKind::Character => {
            if non_photo {
                if non_standing {
                    format!(
                        "Character illustration portrait in {style_label} style of a single character with a calm neutral expression against a flat neutral mid-grey backdrop, soft directional key light"
                    )
                } else {
                    format!(
                        "Character illustration portrait in {style_label} style of a single character in a neutral relaxed standing pose and calm neutral expression against a flat neutral mid-grey backdrop, soft directional key light"
                    )
                }
            } else if non_standing {
                "Studio photograph portrait of a single character with a calm neutral expression against a flat neutral mid-grey backdrop, soft directional key light, photorealistic".to_string()
            } else {
                "Studio photograph portrait of a single character in a neutral relaxed standing pose and calm neutral expression against a flat neutral mid-grey backdrop, soft directional key light, photorealistic".to_string()
            }
        }
        crate::director::BibleAssetKind::Location => {
            if non_photo {
                format!(
                    "Wide eye-level establishing 2D animation background illustration in {style_label} style of an empty deserted space with consistent materials and physically matching light sources, rule of thirds"
                )
            } else {
                "Wide eye-level establishing photograph of an empty deserted space with consistent materials and physically matching light sources, rule of thirds, photorealistic".to_string()
            }
        }
        crate::director::BibleAssetKind::Prop => {
            if non_photo {
                format!(
                    "Clean three-quarter eye-level illustration in {style_label} style of the object resting naturally on its surface or support against a neutral matte background, soft directional lighting"
                )
            } else {
                "Photorealistic three-quarter eye-level photo of the object resting naturally on its surface or support against a neutral matte background, soft directional studio lighting".to_string()
            }
        }
    };
    let mut combined = format!("{framing_hint}. Description: {}", ru_source.trim());
    if kind != crate::director::BibleAssetKind::Character && !lookbook_lp.trim().is_empty() {
        combined.push_str(&format!(". Lighting/palette hint: {}", lookbook_lp.trim()));
    }

    let req = crate::prompt_agent::EnhancePromptRequest {
        prompt: combined,
        category: Some("image".to_string()),
        tab: Some("txt2img".to_string()),
        lora_mode: Some("none".to_string()),
        workspace_path: Some(workspace_path.to_string()),
        image_engine: Some(engine.to_string()),
        ..Default::default()
    };

    match crate::prompt_agent::execute_enhance_prompt(req).await {
        Ok(res) if !res.prompt_en.trim().is_empty() => {
            crate::director_planner::sanitize_bible_image_prompt_with_style(
                &res.prompt_en,
                kind,
                visual_style,
                ru_source,
            )
        }
        Ok(_) => {
            if !fallback_en.trim().is_empty()
                && !fallback_en.chars().any(|c| matches!(c, '\u{0400}'..='\u{04FF}'))
            {
                crate::director_planner::sanitize_bible_image_prompt_with_style(
                    fallback_en,
                    kind,
                    visual_style,
                    ru_source,
                )
            } else {
                let translated = translate_ru_to_en_if_needed(ru_source).await;
                crate::director_planner::sanitize_bible_image_prompt_with_style(
                    &translated,
                    kind,
                    visual_style,
                    ru_source,
                )
            }
        }
        Err(err) => {
            crate::logger::AppLogger::warn(
                "director",
                &format!("Image prompt agent unavailable for Bible asset, using fallback: {err}"),
            );
            if !fallback_en.trim().is_empty()
                && !fallback_en.chars().any(|c| matches!(c, '\u{0400}'..='\u{04FF}'))
            {
                crate::director_planner::sanitize_bible_image_prompt_with_style(
                    fallback_en,
                    kind,
                    visual_style,
                    ru_source,
                )
            } else {
                let translated = translate_ru_to_en_if_needed(ru_source).await;
                crate::director_planner::sanitize_bible_image_prompt_with_style(
                    &translated,
                    kind,
                    visual_style,
                    ru_source,
                )
            }
        }
    }
}

#[tauri::command]
pub async fn rebuild_director_bible_asset_prompt_en(
    workspace_path: String,
    project_id: String,
    asset_id: String,
    description_ru: Option<String>,
    image_engine: Option<String>,
    state: State<'_, AppState>,
    app: AppHandle,
) -> Result<String, String> {
    let _ = ensure_llm_ready(workspace_path.clone(), state, app).await;
    let mut project = crate::director::get_director_project(&workspace_path, &project_id)?;
    let idx = project
        .bible_assets
        .iter()
        .position(|a| a.id == asset_id)
        .ok_or_else(|| format!("Элемент кастинга и декораций не найден: {asset_id}"))?;

    let asset_kind = project.bible_assets[idx].kind;
    let asset_name = project.bible_assets[idx].name.clone();
    let fallback_en = project.bible_assets[idx].description_en.clone();
    let ru_source = description_ru
        .as_deref()
        .map(str::trim)
        .filter(|s| !s.is_empty())
        .map(|s| s.to_string())
        .unwrap_or_else(|| {
            if !project.bible_assets[idx].description_ru.trim().is_empty() {
                project.bible_assets[idx].description_ru.trim().to_string()
            } else {
                asset_name.trim().to_string()
            }
        });

    let preferred_engine = image_engine
        .filter(|s| !s.trim().is_empty())
        .or_else(|| {
            project
                .bible_image_engine
                .clone()
                .filter(|s| !s.trim().is_empty())
        });
    let specs = crate::hardware::detect_hardware();
    let ws_root = std::path::PathBuf::from(&workspace_path);
    let engine = resolve_refine_engine_and_models(
        &ws_root,
        &specs.preset,
        preferred_engine.as_deref(),
    )
    .map(|(eng, ..)| eng)
    .unwrap_or_else(|_| preferred_engine.unwrap_or_else(|| "qwen_21".to_string()));
    let lookbook_lp = crate::director_planner::format_lookbook_lighting_palette_en(&project);

    let rebuilt = enhance_bible_asset_prompt_en(
        &workspace_path,
        asset_kind,
        &ru_source,
        &fallback_en,
        &engine,
        &lookbook_lp,
        &project.visual_style,
    )
    .await;

    project.bible_assets[idx].description_ru = ru_source;
    project.bible_assets[idx].description_en = rebuilt.clone();
    crate::director::save_director_project(&workspace_path, project)
        .map_err(|e| format!("Не удалось сохранить обновлённый промпт EN: {e}"))?;
    Ok(rebuilt)
}

#[tauri::command]
pub async fn generate_director_bible_asset_image(
    workspace_path: String,
    project_id: String,
    asset_id: String,
    prompt_override: Option<String>,
    image_engine: Option<String>,
    state: State<'_, AppState>,
    app: AppHandle,
) -> Result<String, String> {
    let mut project = crate::director::get_director_project(&workspace_path, &project_id)?;
    let asset = project
        .bible_assets
        .iter()
        .find(|a| a.id == asset_id)
        .cloned()
        .ok_or_else(|| format!("Элемент кастинга и декораций не найден: {asset_id}"))?;

    let preferred_engine = image_engine
        .filter(|s| !s.trim().is_empty())
        .or_else(|| {
            project
                .bible_image_engine
                .clone()
                .filter(|s| !s.trim().is_empty())
        });
    let specs = crate::hardware::detect_hardware();
    let ws_root = std::path::PathBuf::from(&workspace_path);
    let engine = resolve_refine_engine_and_models(
        &ws_root,
        &specs.preset,
        preferred_engine.as_deref(),
    )
    .map(|(eng, ..)| eng)
    .unwrap_or_else(|_| preferred_engine.unwrap_or_else(|| "qwen_21".to_string()));
    let lookbook_lp = crate::director_planner::format_lookbook_lighting_palette_en(&project);

    let mut translated_en_to_save: Option<String> = None;
    let raw_prompt = match resolve_bible_asset_prompt_strategy(
        prompt_override.as_deref(),
        &asset.description_en,
        &asset.description_ru,
        &asset.name,
    ) {
        BiblePromptStrategy::UseManual(manual) => manual,
        BiblePromptStrategy::RebuildFromRu(ru_source) => {
            let _ = ensure_llm_ready(workspace_path.clone(), state.clone(), app.clone()).await;
            let rebuilt = enhance_bible_asset_prompt_en(
                &workspace_path,
                asset.kind,
                &ru_source,
                "",
                &engine,
                &lookbook_lp,
                &project.visual_style,
            )
            .await;
            translated_en_to_save = Some(rebuilt.clone());
            rebuilt
        }
    };
    let mut prompt = crate::director_planner::sanitize_bible_image_prompt_with_style(
        &raw_prompt,
        asset.kind,
        &project.visual_style,
        &asset.description_ru,
    );
    if asset.kind != crate::director::BibleAssetKind::Character
        && !lookbook_lp.is_empty()
        && !prompt.to_lowercase().contains(&lookbook_lp.to_lowercase())
    {
        prompt = format!("{prompt}, {lookbook_lp}");
    }

    let (width, height) = match asset.kind {
        crate::director::BibleAssetKind::Location => (1280, 720),
        crate::director::BibleAssetKind::Character => (896, 1152),
        crate::director::BibleAssetKind::Prop => (1024, 1024),
    };
    let steps = if engine == "flux2_klein_9b" { 6 } else { 8 };
    let req = ImageGenerateRequest {
        workspace_path: workspace_path.clone(),
        mode: ImageGenerationMode::Txt2img,
        prompt,
        user_prompt: None,
        prompt_ru: Some(asset.description_ru.clone()),
        negative_prompt: None,
        draft_mode: Some(true),
        width,
        height,
        steps,
        cfg: 1.0,
        sampler: "euler".to_string(),
        scheduler: "simple".to_string(),
        seed: None,
        hires_fix: false,
        hires_upscale_mode: None,
        selected_loras: Vec::new(),
        model_filename: None,
        reference_images: Vec::new(),
        reference_image_modes: Vec::new(),
        denoise: None,
        original_image: None,
        mask_image: None,
        outpaint_pad: None,
        edit_preset: None,
        character_sheet_params: None,
        image_engine: Some(engine),
        nag_strength: None,
        edit_text_mode: None,
        ideogram_snapback: None,
        ideogram_outpaint: None,
        ideogram_edit_boxes: None,
        ideogram_edit_text_boxes: None,
        apply_watermark: false,
        transparent_bg: false,
    };

    let (tx, mut rx) =
        tokio::sync::mpsc::unbounded_channel::<(String, Result<String, String>)>();
    let tx_ok = tx.clone();
    let ws_for_cb = workspace_path.clone();
    let ok_id = {
        use tauri::Listener;
        app.listen("comfy-complete", move |event| {
            if let Ok(payload) =
                serde_json::from_str::<crate::comfy_client::ComfyCompletePayload>(event.payload())
            {
                let path = payload.output_path.or_else(|| {
                    payload.output_filename.map(|fname| {
                        std::path::Path::new(&ws_for_cb)
                            .join("outputs")
                            .join("images")
                            .join(fname)
                            .to_string_lossy()
                            .to_string()
                    })
                });
                if let Some(p) = path {
                    let _ = tx_ok.send((payload.job_id, Ok(p)));
                } else {
                    let _ = tx_ok.send((
                        payload.job_id,
                        Err("ComfyUI завершил задачу без пути к файлу.".to_string()),
                    ));
                }
            }
        })
    };

    let tx_err = tx.clone();
    let err_id = {
        use tauri::Listener;
        app.listen("comfy-error", move |event| {
            if let Ok(payload) =
                serde_json::from_str::<crate::comfy_client::ComfyErrorPayload>(event.payload())
            {
                let _ = tx_err.send((payload.job_id, Err(payload.error)));
            }
        })
    };

    let job_id = match generate_image(req, state, app.clone()).await {
        Ok(id) => id,
        Err(e) => {
            use tauri::Listener;
            app.unlisten(ok_id);
            app.unlisten(err_id);
            return Err(e);
        }
    };

    let wait_res = tokio::time::timeout(std::time::Duration::from_secs(240), async {
        while let Some((ev_job_id, res)) = rx.recv().await {
            if ev_job_id == job_id {
                return res;
            }
        }
        Err("Канал ожидания результата ComfyUI был закрыт.".to_string())
    })
    .await;

    {
        use tauri::Listener;
        app.unlisten(ok_id);
        app.unlisten(err_id);
    }

    let generated_path = match wait_res {
        Ok(Ok(p)) => p,
        Ok(Err(e)) => return Err(format!("Ошибка генерации образа: {e}")),
        Err(_) => {
            return Err("Истекло время ожидания генерации образа (240 с).".to_string());
        }
    };

    let bible_dir = crate::director::project_bible_dir(
        std::path::Path::new(&workspace_path),
        &project_id,
    );
    std::fs::create_dir_all(&bible_dir)
        .map_err(|e| format!("Не удалось создать папку bible: {e}"))?;
    let safe_id: String = asset_id
        .chars()
        .map(|c| if c.is_ascii_alphanumeric() || c == '_' || c == '-' { c } else { '_' })
        .collect();
    let ts = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map(|d| d.as_secs())
        .unwrap_or(0);
    let dst = bible_dir.join(format!("{safe_id}_{ts}.png"));
    std::fs::copy(&generated_path, &dst)
        .map_err(|e| format!("Не удалось сохранить изображение в библию проекта: {e}"))?;
    let dst_str = dst.to_string_lossy().to_string();

    if let Some(a) = project.bible_assets.iter_mut().find(|a| a.id == asset_id) {
        a.image_paths.retain(|p| p != &dst_str);
        a.image_paths.insert(0, dst_str.clone());
        if let Some(en) = translated_en_to_save {
            a.description_en = en;
        }
    }
    crate::director::save_director_project(&workspace_path, project)
        .map_err(|e| format!("Не удалось сохранить проект после генерации образа: {e}"))?;

    Ok(dst_str)
}

async fn generate_single_scene_keyframe_internal(
    workspace_path: &str,
    project_id: &str,
    scene_id: &str,
    state: State<'_, AppState>,
    app: AppHandle,
) -> Result<String, String> {
    let mut project = crate::director::get_director_project(workspace_path, project_id)?;
    let scene_idx = project
        .scenes
        .iter()
        .position(|s| s.id == scene_id)
        .ok_or_else(|| format!("Сцена не найдена: {scene_id}"))?;

    let ws_root = std::path::PathBuf::from(workspace_path);
    let resolved = crate::workflows_director::resolve_scene_bible_pictures(
        &ws_root,
        &project,
        &project.scenes[scene_idx],
    );
    let ref_paths: Vec<String> = resolved
        .paths
        .iter()
        .filter(|p| std::path::Path::new(p).is_file())
        .cloned()
        .collect();

    let preferred_engine = project
        .bible_image_engine
        .clone()
        .filter(|s| !s.trim().is_empty());
    let specs = crate::hardware::detect_hardware();
    let engine = resolve_refine_engine_and_models(
        &ws_root,
        &specs.preset,
        preferred_engine.as_deref(),
    )
    .map(|(eng, ..)| eng)
    .unwrap_or_else(|_| preferred_engine.unwrap_or_else(|| "qwen_21".to_string()));

    let (width, height) = match project.aspect_ratio.as_str() {
        "9:16" => (720, 1280),
        "1:1" => (1024, 1024),
        _ => (1280, 720),
    };
    let steps = if engine == "flux2_klein_9b" { 6 } else { 8 };
    let prompt = crate::workflows_director::prepare_keyframe_image_prompt(
        &project.scenes[scene_idx].prompt_en,
        &project.scenes[scene_idx].prompt_raw,
        &resolved,
        &engine,
    );
    let mode = if ref_paths.is_empty() {
        ImageGenerationMode::Txt2img
    } else {
        ImageGenerationMode::Ref2img
    };
    let ref_modes = vec!["reference".to_string(); ref_paths.len()];
    let req = ImageGenerateRequest {
        workspace_path: workspace_path.to_string(),
        mode,
        prompt,
        user_prompt: None,
        prompt_ru: project.scenes[scene_idx].prompt_ru.clone(),
        negative_prompt: None,
        draft_mode: Some(true),
        width,
        height,
        steps,
        cfg: 1.0,
        sampler: "euler".to_string(),
        scheduler: "simple".to_string(),
        seed: project.scenes[scene_idx].seed,
        hires_fix: false,
        hires_upscale_mode: None,
        selected_loras: Vec::new(),
        model_filename: None,
        reference_images: ref_paths,
        reference_image_modes: ref_modes,
        denoise: None,
        original_image: None,
        mask_image: None,
        outpaint_pad: None,
        edit_preset: None,
        character_sheet_params: None,
        image_engine: Some(engine),
        nag_strength: None,
        edit_text_mode: None,
        ideogram_snapback: None,
        ideogram_outpaint: None,
        ideogram_edit_boxes: None,
        ideogram_edit_text_boxes: None,
        apply_watermark: false,
        transparent_bg: false,
    };

    let (tx, mut rx) =
        tokio::sync::mpsc::unbounded_channel::<(String, Result<String, String>)>();
    let tx_ok = tx.clone();
    let ws_for_cb = workspace_path.to_string();
    let ok_id = {
        use tauri::Listener;
        app.listen("comfy-complete", move |event| {
            if let Ok(payload) =
                serde_json::from_str::<crate::comfy_client::ComfyCompletePayload>(event.payload())
            {
                let path = payload.output_path.or_else(|| {
                    payload.output_filename.map(|fname| {
                        std::path::Path::new(&ws_for_cb)
                            .join("outputs")
                            .join("images")
                            .join(fname)
                            .to_string_lossy()
                            .to_string()
                    })
                });
                if let Some(p) = path {
                    let _ = tx_ok.send((payload.job_id, Ok(p)));
                } else {
                    let _ = tx_ok.send((
                        payload.job_id,
                        Err("ComfyUI завершил задачу без пути к файлу.".to_string()),
                    ));
                }
            }
        })
    };
    let tx_err = tx.clone();
    let err_id = {
        use tauri::Listener;
        app.listen("comfy-error", move |event| {
            if let Ok(payload) =
                serde_json::from_str::<crate::comfy_client::ComfyErrorPayload>(event.payload())
            {
                let _ = tx_err.send((payload.job_id, Err(payload.error)));
            }
        })
    };

    let job_id = match generate_image(req, state, app.clone()).await {
        Ok(id) => id,
        Err(e) => {
            use tauri::Listener;
            app.unlisten(ok_id);
            app.unlisten(err_id);
            return Err(e);
        }
    };

    let wait_res = tokio::time::timeout(std::time::Duration::from_secs(240), async {
        while let Some((ev_job_id, res)) = rx.recv().await {
            if ev_job_id == job_id {
                return res;
            }
        }
        Err("Канал ожидания результата ComfyUI был закрыт.".to_string())
    })
    .await;

    {
        use tauri::Listener;
        app.unlisten(ok_id);
        app.unlisten(err_id);
    }

    let generated_path = match wait_res {
        Ok(Ok(p)) => p,
        Ok(Err(e)) => return Err(format!("Ошибка генерации ключевого кадра: {e}")),
        Err(_) => {
            return Err("Истекло время ожидания генерации ключевого кадра (240 с).".to_string());
        }
    };

    let kf_dir = crate::director::project_keyframes_dir(&ws_root, project_id);
    std::fs::create_dir_all(&kf_dir)
        .map_err(|e| format!("Не удалось создать папку keyframes: {e}"))?;
    let safe_id: String = scene_id
        .chars()
        .map(|c| if c.is_ascii_alphanumeric() || c == '_' || c == '-' { c } else { '_' })
        .collect();
    let ts = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map(|d| d.as_secs())
        .unwrap_or(0);
    let dst = kf_dir.join(format!("scene_{safe_id}_{ts}.png"));
    std::fs::copy(&generated_path, &dst)
        .map_err(|e| format!("Не удалось сохранить ключевой кадр: {e}"))?;
    let dst_str = dst.to_string_lossy().to_string();

    if let Some(sc) = project.scenes.iter_mut().find(|s| s.id == scene_id) {
        sc.keyframe_path = Some(dst_str.clone());
    }
    crate::director::save_director_project(workspace_path, project)
        .map_err(|e| format!("Не удалось сохранить проект после генерации ключевого кадра: {e}"))?;

    Ok(dst_str)
}

#[tauri::command]
pub async fn director_generate_scene_keyframe(
    workspace_path: String,
    project_id: String,
    scene_id: String,
    state: State<'_, AppState>,
    app: AppHandle,
) -> Result<String, String> {
    generate_single_scene_keyframe_internal(&workspace_path, &project_id, &scene_id, state, app).await
}

#[tauri::command]
pub async fn director_generate_all_keyframes(
    workspace_path: String,
    project_id: String,
    state: State<'_, AppState>,
    app: AppHandle,
) -> Result<Vec<String>, String> {
    let project = crate::director::get_director_project(&workspace_path, &project_id)?;
    let missing_ids: Vec<String> = project
        .scenes
        .iter()
        .filter(|s| {
            s.keyframe_path
                .as_deref()
                .map(|p| p.trim().is_empty() || !std::path::Path::new(p).is_file())
                .unwrap_or(true)
        })
        .map(|s| s.id.clone())
        .collect();

    let total = missing_ids.len();
    let mut created: Vec<String> = Vec::with_capacity(total);
    for (idx, scene_id) in missing_ids.into_iter().enumerate() {
        let _ = app.emit(
            "director-render-progress",
            crate::workflows_director::DirectorRenderProgressPayload {
                project_id: project_id.clone(),
                scene_id: scene_id.clone(),
                scene_index: idx + 1,
                total_scenes: total,
                phase: format!("Ключевой кадр {}/{} (фото)", idx + 1, total),
                step: idx as u32 + 1,
                total_steps: total as u32,
                percent: ((idx as f32) / total.max(1) as f32) * 100.0,
                preview: None,
            },
        );
        let kf_path = generate_single_scene_keyframe_internal(
            &workspace_path,
            &project_id,
            &scene_id,
            state.clone(),
            app.clone(),
        )
        .await?;
        created.push(kf_path);
    }
    Ok(created)
}

#[tauri::command]
pub fn generate_diagnostic_report(
    app: AppHandle,
    custom_error: Option<String>,
    workspace_override: Option<String>,
) -> Result<crate::logger::DiagnosticReport, String> {
    crate::logger::generate_diagnostic_report(Some(&app), custom_error, workspace_override)
}

#[tauri::command]
pub fn open_logs_folder(workspace_override: Option<String>) -> Result<String, String> {
    crate::logger::open_logs_folder(workspace_override)
}

#[tauri::command]
pub fn save_diagnostic_report_file(
    content: String,
    target_path: Option<String>,
) -> Result<String, String> {
    crate::logger::save_diagnostic_report_file(&content, target_path)
}

#[tauri::command]
pub fn get_recent_logs(limit: Option<usize>) -> Result<Vec<crate::logger::DiagnosticLogEntry>, String> {
    let lim = limit.unwrap_or(100);
    Ok(crate::logger::AppLogger::get_recent_logs(lim))
}

#[tauri::command]
pub fn clear_logs() -> Result<(), String> {
    crate::logger::AppLogger::clear();
    Ok(())
}

#[tauri::command]
pub fn append_client_log(level: String, source: String, message: String) -> Result<(), String> {
    let lvl = match level.to_ascii_lowercase().as_str() {
        "error" => "ERROR",
        "warn" | "warning" => "WARN",
        _ => "INFO",
    };
    let src = if source.trim().is_empty() {
        "ui"
    } else {
        source.trim()
    };
    crate::logger::AppLogger::log(lvl, src, &message);
    Ok(())
}

#[derive(Debug, Clone, serde::Serialize, serde::Deserialize)]
pub struct FreeMemoryResult {
    pub comfy_freed: bool,
    pub llama_stopped: bool,
    pub message: String,
}

#[tauri::command]
pub async fn get_live_hardware_stats() -> Result<crate::hardware::LiveHardwareStats, String> {
    tokio::task::spawn_blocking(crate::hardware::get_live_hardware_stats)
        .await
        .map_err(|e| format!("Failed to collect hardware telemetry: {e}"))
}

pub async fn free_vram_and_ram_core(
    state: &AppState,
    app: AppHandle,
) -> Result<FreeMemoryResult, String> {
    let mut actions: Vec<String> = Vec::new();
    let mut comfy_freed = false;
    let mut llama_stopped = false;

    // 1. Проверяем живой ComfyUI на 127.0.0.1:8188 (независимо от внутреннего флага),
    // прерываем активную/зависшую задачу (иначе /free отложится), чистим очередь и выгружаем модели.
    let client = reqwest::Client::builder()
        .timeout(std::time::Duration::from_secs(4))
        .build()
        .unwrap_or_default();

    let comfy_alive = client
        .get("http://127.0.0.1:8188/system_stats")
        .send()
        .await
        .map(|r| r.status().is_success())
        .unwrap_or(false);

    if comfy_alive || state.comfy.is_running.load(std::sync::atomic::Ordering::SeqCst) {
        let _ = client
            .post("http://127.0.0.1:8188/queue")
            .json(&serde_json::json!({ "clear": true }))
            .send()
            .await;
        let _ = client.post("http://127.0.0.1:8188/interrupt").send().await;
        tokio::time::sleep(std::time::Duration::from_millis(350)).await;

        if let Ok(resp) = client
            .post("http://127.0.0.1:8188/free")
            .json(&serde_json::json!({
                "unload_models": true,
                "free_memory": true
            }))
            .send()
            .await
        {
            if resp.status().is_success() {
                comfy_freed = true;
                tokio::time::sleep(std::time::Duration::from_millis(200)).await;
                if let Ok(pid_guard) = state.comfy.process_pid.lock() {
                    if let Some(pid) = *pid_guard {
                        let _ = crate::process_manager::trim_process_working_set(pid);
                    }
                }
                actions.push("модели ComfyUI выгружены из VRAM и RAM".to_string());
            }
        }
    }

    // 2. Останавливаем простаивающий сервер llama.cpp, чтобы освободить ~5.5 ГБ VRAM/RAM
    if state.llama.is_running.load(std::sync::atomic::Ordering::SeqCst)
        && !state.llama.is_busy.load(std::sync::atomic::Ordering::SeqCst)
    {
        if state.llama.stop(&state.processes, app.clone()).unwrap_or(false) {
            llama_stopped = true;
            actions.push("llama.cpp выгружен из памяти".to_string());
        }
    }

    // 3. Выгружаем FASHN Human Parser (если запущен) и чистим staging
    state.human_parser.release_vram(&state.processes, true);

    let message = if actions.is_empty() {
        "Активные модели в памяти не обнаружены.".to_string()
    } else {
        format!("Память очищена: {}.", actions.join(", "))
    };

    crate::logger::AppLogger::info("system", &message);

    Ok(FreeMemoryResult {
        comfy_freed,
        llama_stopped,
        message,
    })
}

#[tauri::command]
pub async fn free_vram_and_ram(
    state: State<'_, AppState>,
    app: AppHandle,
) -> Result<FreeMemoryResult, String> {
    free_vram_and_ram_core(&state, app).await
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct WindowsTdrStatus {
    pub is_amd: bool,
    pub tdr_delay_sec: u32,
    pub recommended_sec: u32,
    pub needs_fix: bool,
}

/// Parses a `REG_DWORD` value for `value_name` from `reg query` stdout (supports `0x...` hex and decimal).
pub fn parse_reg_query_dword(stdout: &str, value_name: &str) -> Option<u32> {
    let target = value_name.to_ascii_lowercase();
    for line in stdout.lines() {
        if line.to_ascii_lowercase().contains(&target) {
            if let Some(val_token) = line.split_whitespace().last() {
                if let Some(hex) = val_token
                    .strip_prefix("0x")
                    .or_else(|| val_token.strip_prefix("0X"))
                {
                    if let Ok(v) = u32::from_str_radix(hex, 16) {
                        return Some(v);
                    }
                } else if let Ok(v) = val_token.parse::<u32>() {
                    return Some(v);
                }
            }
        }
    }
    None
}

/// Reads `HKLM\SYSTEM\CurrentControlSet\Control\GraphicsDrivers\TdrDelay` on Windows.
/// Returns `2` (Windows default) when the registry key is absent or unreadable.
pub fn read_windows_tdr_delay() -> u32 {
    #[cfg(target_os = "windows")]
    {
        use std::os::windows::process::CommandExt;
        let out = std::process::Command::new("reg")
            .args([
                "query",
                r"HKLM\SYSTEM\CurrentControlSet\Control\GraphicsDrivers",
                "/v",
                "TdrDelay",
            ])
            .creation_flags(0x0800_0000) // CREATE_NO_WINDOW
            .output();
        if let Ok(o) = out {
            if o.status.success() {
                let text = String::from_utf8_lossy(&o.stdout);
                if let Some(v) = parse_reg_query_dword(&text, "TdrDelay") {
                    return v;
                }
            }
        }
        2
    }
    #[cfg(not(target_os = "windows"))]
    {
        60
    }
}

#[tauri::command]
pub async fn get_windows_tdr_status() -> Result<WindowsTdrStatus, String> {
    let specs = crate::hardware::detect_hardware();
    let tdr_delay_sec = read_windows_tdr_delay();
    let recommended_sec = 60;
    Ok(WindowsTdrStatus {
        is_amd: specs.gpu.is_amd,
        tdr_delay_sec,
        recommended_sec,
        needs_fix: specs.gpu.is_amd && tdr_delay_sec < 60,
    })
}

#[tauri::command]
pub async fn apply_windows_tdr_fix() -> Result<WindowsTdrStatus, String> {
    #[cfg(target_os = "windows")]
    {
        use std::os::windows::process::CommandExt;
        let ps_cmd = r#"$p = Start-Process -FilePath 'cmd.exe' -Verb RunAs -Wait -PassThru -ArgumentList '/c reg add "HKLM\SYSTEM\CurrentControlSet\Control\GraphicsDrivers" /v TdrDelay /t REG_DWORD /d 60 /f && reg add "HKLM\SYSTEM\CurrentControlSet\Control\GraphicsDrivers" /v TdrDdiDelay /t REG_DWORD /d 60 /f'; if ($null -eq $p) { exit 1 }; exit $p.ExitCode"#;
        let out = tokio::task::spawn_blocking(move || {
            std::process::Command::new("powershell")
                .args(["-NoProfile", "-ExecutionPolicy", "Bypass", "-Command", ps_cmd])
                .creation_flags(0x0800_0000)
                .output()
        })
        .await
        .map_err(|e| format!("Ошибка запуска настройки TdrDelay: {e}"))?
        .map_err(|e| format!("Не удалось запустить PowerShell: {e}"))?;

        if !out.status.success() {
            let err = String::from_utf8_lossy(&out.stderr);
            return Err(format!(
                "Запрос прав администратора отменён или завершился с ошибкой: {}",
                err.trim()
            ));
        }
    }

    let specs = crate::hardware::detect_hardware();
    let tdr_delay_sec = read_windows_tdr_delay();
    let recommended_sec = 60;
    crate::logger::AppLogger::info(
        "hardware",
        &format!("Windows TdrDelay обновлён: {tdr_delay_sec} сек (для вступления в силу перезагрузите ПК)."),
    );
    Ok(WindowsTdrStatus {
        is_amd: specs.gpu.is_amd,
        tdr_delay_sec,
        recommended_sec,
        needs_fix: specs.gpu.is_amd && tdr_delay_sec < 60,
    })
}

#[cfg(feature = "qa-api")]
#[tauri::command]
pub async fn get_dev_api_status(
    workspace_path: Option<String>,
    state: State<'_, AppState>,
    app: AppHandle,
) -> Result<crate::dev_api::DevApiStatus, String> {
    if !state.dev_api.enabled.load(std::sync::atomic::Ordering::SeqCst)
        && !state
            .dev_api
            .auto_checked_ws
            .swap(true, std::sync::atomic::Ordering::SeqCst)
    {
        if let Some(ws) = workspace_path
            .as_deref()
            .map(str::trim)
            .filter(|s| !s.is_empty())
        {
            if let Ok(cfg) = crate::downloader::load_workspace_config(ws) {
                if cfg.dev_qa_api_enabled {
                    crate::dev_api::start_dev_api_server(app).await?;
                }
            }
        }
    }
    Ok(state.dev_api.status())
}

#[cfg(not(feature = "qa-api"))]
#[tauri::command]
pub async fn get_dev_api_status(
    _workspace_path: Option<String>,
) -> Result<serde_json::Value, String> {
    Ok(serde_json::json!({
        "enabled": false,
        "available": false,
        "bind_addr": "",
        "busy": false,
        "started_by_flag": false
    }))
}

#[cfg(feature = "qa-api")]
#[tauri::command]
pub async fn set_dev_api_enabled(
    enabled: bool,
    workspace_path: Option<String>,
    state: State<'_, AppState>,
    app: AppHandle,
) -> Result<crate::dev_api::DevApiStatus, String> {
    if let Some(ws) = workspace_path
        .as_deref()
        .map(str::trim)
        .filter(|s| !s.is_empty())
    {
        if let Ok(mut cfg) = crate::downloader::load_workspace_config(ws) {
            cfg.dev_qa_api_enabled = enabled;
            let _ = crate::downloader::save_workspace_config(&cfg);
        }
    }

    if enabled {
        crate::dev_api::start_dev_api_server(app).await?;
    } else {
        crate::dev_api::stop_dev_api_server(&state.dev_api);
    }

    Ok(state.dev_api.status())
}

#[cfg(not(feature = "qa-api"))]
#[tauri::command]
pub async fn set_dev_api_enabled(
    _enabled: bool,
    _workspace_path: Option<String>,
) -> Result<serde_json::Value, String> {
    Ok(serde_json::json!({
        "enabled": false,
        "available": false,
        "bind_addr": "",
        "busy": false,
        "started_by_flag": false
    }))
}

#[cfg(feature = "qa-api")]
#[tauri::command]
pub fn update_qa_ui_snapshot(
    snapshot: crate::dev_api::QaUiSnapshot,
    state: State<'_, AppState>,
) -> Result<(), String> {
    state.dev_api.update_snapshot(snapshot);
    Ok(())
}

#[cfg(not(feature = "qa-api"))]
#[tauri::command]
pub fn update_qa_ui_snapshot(_snapshot: serde_json::Value) -> Result<(), String> {
    Ok(())
}

#[cfg(feature = "qa-api")]
#[tauri::command]
pub fn complete_qa_action(
    request_id: String,
    payload: serde_json::Value,
    state: State<'_, AppState>,
) -> Result<(), String> {
    state.dev_api.complete_action(&request_id, payload);
    Ok(())
}

#[cfg(not(feature = "qa-api"))]
#[tauri::command]
pub fn complete_qa_action(
    _request_id: String,
    _payload: serde_json::Value,
) -> Result<(), String> {
    Ok(())
}

/// Gracefully terminates all managed child processes (`ComfyUI`, `llama.cpp`) and exits the app
/// after the user confirms the close dialog.
#[tauri::command]
pub fn confirm_exit_app(state: State<'_, AppState>, app: AppHandle) -> Result<(), String> {
    state.processes.kill_all();
    app.exit(0);
    Ok(())
}

fn eula_state_path(app: &AppHandle) -> Option<std::path::PathBuf> {
    use tauri::Manager;
    app.path()
        .app_config_dir()
        .ok()
        .map(|dir| dir.join("eula.json"))
}

#[derive(Debug, Clone, serde::Serialize, serde::Deserialize)]
struct EulaConsentFile {
    accepted_version: String,
    accepted_at: String,
}

#[tauri::command]
pub fn get_eula_status(app: AppHandle, workspace_path: Option<String>) -> Option<String> {
    if let Some(ws) = workspace_path.as_deref().map(str::trim).filter(|s| !s.is_empty()) {
        if let Ok(cfg) = crate::downloader::load_workspace_config(ws) {
            if let Some(ver) = cfg.eula_accepted_version {
                if !ver.trim().is_empty() {
                    return Some(ver);
                }
            }
        }
    }
    if let Some(path) = eula_state_path(&app) {
        if let Ok(raw) = std::fs::read_to_string(&path) {
            if let Ok(data) = serde_json::from_str::<EulaConsentFile>(&raw) {
                if !data.accepted_version.trim().is_empty() {
                    return Some(data.accepted_version);
                }
            }
        }
    }
    None
}

#[tauri::command]
pub fn accept_eula(
    app: AppHandle,
    workspace_path: Option<String>,
    version: String,
) -> Result<(), String> {
    let ver = version.trim().to_string();
    if ver.is_empty() {
        return Err("EULA version must not be empty".to_string());
    }
    if let Some(path) = eula_state_path(&app) {
        if let Some(parent) = path.parent() {
            std::fs::create_dir_all(parent)
                .map_err(|e| format!("Failed to create app config dir: {e}"))?;
        }
        let payload = EulaConsentFile {
            accepted_version: ver.clone(),
            accepted_at: crate::downloader::chrono_now_string(),
        };
        let json = serde_json::to_string_pretty(&payload)
            .map_err(|e| format!("Failed to serialize eula.json: {e}"))?;
        std::fs::write(&path, json)
            .map_err(|e| format!("Failed to write eula.json: {e}"))?;
    }
    if let Some(ws) = workspace_path.as_deref().map(str::trim).filter(|s| !s.is_empty()) {
        let settings_path = crate::downloader::get_settings_path(ws);
        if settings_path.exists() {
            if let Ok(mut cfg) = crate::downloader::load_workspace_config(ws) {
                cfg.eula_accepted_version = Some(ver);
                cfg.updated_at = crate::downloader::chrono_now_string();
                let _ = crate::downloader::save_workspace_config(&cfg);
            }
        }
    }
    Ok(())
}

#[tauri::command]
pub fn exit_app(app: AppHandle) {
    app.exit(0);
}

/// Pre-processes a reference slot image (`clothes_only` / `remove_bg`) via `HumanParserManager`
/// returning `(effective_source_or_data_url, cutout_applied)`. On auto-guard fallback or error returns original.
async fn preprocess_slot_source_if_needed(
    workspace_path: &str,
    raw_source: &str,
    mode_str: &str,
    parser: &std::sync::Arc<crate::human_parser::HumanParserManager>,
    processes: &std::sync::Arc<crate::process_manager::ProcessRegistry>,
) -> (String, bool) {
    let mode = crate::human_parser::CutoutMode::from_str_loose(mode_str);
    if mode == crate::human_parser::CutoutMode::AsIs || raw_source.trim().is_empty() {
        return (raw_source.to_string(), false);
    }
    if !crate::downloader::is_human_parser_installed(workspace_path) {
        return (raw_source.to_string(), false);
    }

    let ws = workspace_path.to_string();
    let src = raw_source.to_string();
    let parser_arc = std::sync::Arc::clone(parser);
    let proc_arc = std::sync::Arc::clone(processes);

    let res = tokio::task::spawn_blocking(move || -> Result<(String, bool), String> {
        let bytes = crate::human_parser::load_image_source_bytes(&src)?;
        let (map, _, _) = parser_arc.parse_image_bytes(&ws, &bytes, &proc_arc)?;
        let rgba = image::load_from_memory(&bytes)
            .map_err(|e| format!("Decode error: {e}"))?
            .to_rgba8();
        let out = crate::human_parser::build_cutout_from_map(
            &rgba,
            &map,
            mode,
            Some([255, 255, 255]),
        );
        if out.fallback_used {
            return Ok((src, false));
        }
        let mut png_bytes = Vec::new();
        out.image
            .write_to(&mut std::io::Cursor::new(&mut png_bytes), image::ImageFormat::Png)
            .map_err(|e| format!("Encode error: {e}"))?;
        let b64 = base64::Engine::encode(&base64::engine::general_purpose::STANDARD, &png_bytes);
        Ok((format!("data:image/png;base64,{b64}"), true))
    })
    .await;

    match res {
        Ok(Ok(pair)) => pair,
        Ok(Err(e)) => {
            crate::logger::AppLogger::warn("human_parser", &format!("Пропуск препроцессинга слота: {e}"));
            (raw_source.to_string(), false)
        }
        Err(e) => {
            crate::logger::AppLogger::warn("human_parser", &format!("Сбой задачи препроцессинга слота: {e}"));
            (raw_source.to_string(), false)
        }
    }
}

#[tauri::command]
pub async fn get_human_parser_status(
    workspace_path: String,
    state: State<'_, AppState>,
) -> Result<crate::human_parser::HumanParserStatus, String> {
    Ok(state.human_parser.status(&workspace_path))
}

#[tauri::command]
pub async fn build_human_parse_mask(
    req: crate::human_parser::BuildParseMaskRequest,
    state: State<'_, AppState>,
) -> Result<crate::human_parser::BuildParseMaskResponse, String> {
    let parser = std::sync::Arc::clone(&state.human_parser);
    let processes = std::sync::Arc::clone(&state.processes);
    tokio::task::spawn_blocking(move || {
        let t0 = std::time::Instant::now();
        let bytes = crate::human_parser::load_image_source_bytes(&req.image_source)?;
        let (map, cached, _) = parser.parse_image_bytes(&req.workspace_path, &bytes, &processes)?;
        let class_ids = crate::human_parser::resolve_preset_class_ids(
            req.preset.as_deref(),
            req.class_ids.as_deref(),
        );
        let (mask_data_url, coverage_percent, is_empty) = crate::human_parser::build_mask_from_map(
            &map,
            &class_ids,
            req.invert,
            req.grow_px,
            req.feather_px,
        )?;
        Ok(crate::human_parser::BuildParseMaskResponse {
            mask_data_url,
            coverage_percent,
            has_human: map.has_human,
            estimated_person_count: map.estimated_person_count,
            is_empty,
            cached,
            elapsed_ms: t0.elapsed().as_millis() as u64,
        })
    })
    .await
    .map_err(|e| format!("Сбой задачи build_human_parse_mask: {e}"))?
}

#[tauri::command]
pub async fn extract_human_parse_cutout(
    req: crate::human_parser::HumanCutoutRequest,
    state: State<'_, AppState>,
) -> Result<crate::human_parser::HumanCutoutResponse, String> {
    let parser = std::sync::Arc::clone(&state.human_parser);
    let processes = std::sync::Arc::clone(&state.processes);
    tokio::task::spawn_blocking(move || {
        let t0 = std::time::Instant::now();
        let mode = crate::human_parser::CutoutMode::from_str_loose(&req.mode);
        let bytes = crate::human_parser::load_image_source_bytes(&req.image_source)?;
        let (map, cached, _) = parser.parse_image_bytes(&req.workspace_path, &bytes, &processes)?;
        let rgba = image::load_from_memory(&bytes)
            .map_err(|e| format!("Не удалось декодировать изображение: {e}"))?
            .to_rgba8();
        let bg = if req.transparent_preview {
            None
        } else {
            Some([255, 255, 255])
        };
        let out = crate::human_parser::build_cutout_from_map(&rgba, &map, mode, bg);
        let mut png_bytes = Vec::new();
        out.image
            .write_to(&mut std::io::Cursor::new(&mut png_bytes), image::ImageFormat::Png)
            .map_err(|e| format!("Ошибка кодирования превью PNG: {e}"))?;
        let b64 = base64::Engine::encode(&base64::engine::general_purpose::STANDARD, &png_bytes);
        Ok(crate::human_parser::HumanCutoutResponse {
            preview_data_url: format!("data:image/png;base64,{b64}"),
            fallback_used: out.fallback_used,
            fallback_reason: out.fallback_reason,
            has_human: map.has_human,
            estimated_person_count: map.estimated_person_count,
            cached,
            elapsed_ms: t0.elapsed().as_millis() as u64,
        })
    })
    .await
    .map_err(|e| format!("Сбой задачи extract_human_parse_cutout: {e}"))?
}

#[tauri::command]
pub async fn unload_human_parser(
    kill_worker: Option<bool>,
    state: State<'_, AppState>,
) -> Result<(), String> {
    state
        .human_parser
        .release_vram(&state.processes, kill_worker.unwrap_or(false));
    Ok(())
}

#[tauri::command]
pub fn get_onnx_vision_status(
    workspace_path: String,
    state: State<'_, AppState>,
) -> crate::onnx_vision::OnnxVisionStatus {
    state.onnx_vision.status(&workspace_path)
}

#[tauri::command]
pub async fn sam3_segment_image(
    req: crate::onnx_vision::Sam3SegmentRequest,
    state: State<'_, AppState>,
) -> Result<crate::onnx_vision::Sam3SegmentResponse, String> {
    let mgr = std::sync::Arc::clone(&state.onnx_vision);
    let registry = std::sync::Arc::clone(&state.processes);
    tokio::task::spawn_blocking(move || mgr.sam3_segment(&req, &registry))
        .await
        .map_err(|e| format!("Сбой задачи sam3_segment_image: {e}"))?
}

#[tauri::command]
pub async fn detect_censor_mask(
    req: crate::onnx_vision::DetectCensorRequest,
    state: State<'_, AppState>,
) -> Result<crate::onnx_vision::DetectCensorResponse, String> {
    let mgr = std::sync::Arc::clone(&state.onnx_vision);
    let registry = std::sync::Arc::clone(&state.processes);
    tokio::task::spawn_blocking(move || mgr.detect_censor(&req, &registry))
        .await
        .map_err(|e| format!("Сбой задачи detect_censor_mask: {e}"))?
}

#[tauri::command]
pub async fn migan_magic_erase(
    req: crate::onnx_vision::MiganEraseRequest,
    state: State<'_, AppState>,
) -> Result<crate::onnx_vision::MiganEraseResponse, String> {
    let mgr = std::sync::Arc::clone(&state.onnx_vision);
    let registry = std::sync::Arc::clone(&state.processes);
    tokio::task::spawn_blocking(move || mgr.migan_erase(&req, &registry))
        .await
        .map_err(|e| format!("Сбой задачи migan_magic_erase: {e}"))?
}

#[derive(Debug, Clone, serde::Deserialize)]
pub struct SaveEditToGalleryRequest {
    pub workspace_path: String,
    #[serde(default)]
    pub bytes: Option<Vec<u8>>,
    #[serde(default)]
    pub source_path: Option<String>,
    #[serde(default)]
    pub original_image: Option<String>,
    #[serde(default)]
    pub prompt_ru: Option<String>,
    #[serde(default)]
    pub prompt_en: Option<String>,
    #[serde(default)]
    pub engine_label: Option<String>,
    #[serde(default)]
    pub prefix: Option<String>,
    #[serde(default)]
    pub ui_language: Option<String>,
}

#[derive(Debug, Clone, serde::Serialize)]
pub struct SaveEditToGalleryResponse {
    pub output_path: String,
    pub output_filename: String,
    pub asset_id: Option<String>,
    pub width: u32,
    pub height: u32,
}

#[tauri::command]
pub async fn save_edit_image_to_gallery(
    req: SaveEditToGalleryRequest,
) -> Result<SaveEditToGalleryResponse, String> {
    tokio::task::spawn_blocking(move || {
        let ui_lang = crate::i18n::resolve_ui_language(
            req.ui_language.as_deref(),
            Some(&req.workspace_path),
        );
        let ws_root = std::path::PathBuf::from(&req.workspace_path);
        let out_dir = ws_root.join("outputs").join("images");
        std::fs::create_dir_all(&out_dir).map_err(|e| {
            format!(
                "{}: {e}",
                crate::i18n::tr(
                    ui_lang,
                    "Не удалось создать папку outputs/images",
                    "Failed to create outputs/images folder"
                )
            )
        })?;
        let raw_prefix = req
            .prefix
            .as_deref()
            .map(str::trim)
            .filter(|s| !s.is_empty())
            .unwrap_or("XAXiX_EditLayer");
        let safe_prefix: String = raw_prefix
            .chars()
            .map(|c| {
                if c.is_ascii_alphanumeric() || c == '_' || c == '-' {
                    c
                } else {
                    '_'
                }
            })
            .collect();
        let (dest_path, out_filename) =
            crate::onnx_vision::next_sequential_image_path(&out_dir, &safe_prefix);

        if let Some(ref png_bytes) = req.bytes {
            if png_bytes.is_empty() {
                return Err(crate::i18n::tr(
                    ui_lang,
                    "Пустой PNG для сохранения в Галерею.",
                    "Empty PNG data for saving to Gallery.",
                )
                .to_string());
            }
            std::fs::write(&dest_path, png_bytes).map_err(|e| {
                format!(
                    "{}: {e}",
                    crate::i18n::tr(
                        ui_lang,
                        "Не удалось сохранить изображение в Галерею",
                        "Failed to save image to Gallery"
                    )
                )
            })?;
        } else if let Some(ref src) = req.source_path {
            let src_path = std::path::PathBuf::from(src);
            if !src_path.is_file() {
                return Err(format!(
                    "{}: {}",
                    crate::i18n::tr(ui_lang, "Исходный файл не найден", "Source file not found"),
                    src
                ));
            }
            std::fs::copy(&src_path, &dest_path).map_err(|e| {
                format!(
                    "{}: {e}",
                    crate::i18n::tr(
                        ui_lang,
                        "Не удалось скопировать изображение в Галерею",
                        "Failed to copy image to Gallery"
                    )
                )
            })?;
        } else {
            return Err(crate::i18n::tr(
                ui_lang,
                "Не переданы данные изображения для сохранения.",
                "No image data provided to save.",
            )
            .to_string());
        }

        let (width, height) = crate::gallery::read_image_dimensions(&dest_path);
        let engine_label = req
            .engine_label
            .clone()
            .filter(|s| !s.trim().is_empty())
            .unwrap_or_else(|| "Edit Layer".to_string());
        let sidecar = crate::gallery::GenerationSidecarConfig {
            schema_version: 1,
            app_version: env!("CARGO_PKG_VERSION").to_string(),
            created_at: crate::gallery::current_timestamp_iso(),
            filename: out_filename.clone(),
            file_path: dest_path.to_string_lossy().to_string(),
            asset_type: "image".to_string(),
            mode: Some("edit_layer_save".to_string()),
            model: Some(engine_label.clone()),
            prompt_ru: req.prompt_ru.clone(),
            prompt_en: req.prompt_en.clone(),
            original_image: req.original_image.clone(),
            width,
            height,
            ..Default::default()
        };
        let _ = crate::gallery::write_generation_sidecar(&dest_path, &sidecar);
        let _ = crate::gallery::embed_png_xaxix_metadata(&dest_path, &sidecar);

        let asset_id = crate::gallery::register_generated_image_with_engine(
            &ws_root,
            &out_filename,
            &dest_path,
            crate::gallery::AssetType::Image,
            req.prompt_ru,
            req.prompt_en,
            vec![],
            None,
            width,
            height,
            Some(engine_label),
        )
        .ok()
        .map(|a| a.id);

        Ok(SaveEditToGalleryResponse {
            output_path: dest_path.to_string_lossy().to_string(),
            output_filename: out_filename,
            asset_id,
            width,
            height,
        })
    })
    .await
    .map_err(|e| format!("Сбой задачи save_edit_image_to_gallery: {e}"))?
}

#[tauri::command]
pub fn estimate_vram_budget(
    req: crate::vram_arbiter::VramBudgetRequest,
    state: State<'_, AppState>,
) -> crate::vram_arbiter::VramBudgetEstimate {
    let payload = state.engine_state.get_payload();
    let comfy_running = payload.comfy == "running" || payload.comfy == "starting";
    let llama_running = payload.llama == "ready" || payload.llama == "busy";
    crate::vram_arbiter::estimate_vram_budget_live(&req, comfy_running, llama_running)
}

#[tauri::command]
pub fn save_comparison_grid_png(
    workspace_path: String,
    filename: String,
    bytes: Vec<u8>,
) -> Result<String, String> {
    if bytes.is_empty() {
        return Err("Пустой PNG для сохранения сетки сравнения.".to_string());
    }
    let raw_name = std::path::Path::new(&filename)
        .file_name()
        .and_then(|s| s.to_str())
        .unwrap_or("XAXiX_Grid.png");
    let sanitized: String = raw_name
        .chars()
        .map(|c| {
            if c.is_ascii_alphanumeric() || c == '_' || c == '-' || c == '.' {
                c
            } else {
                '_'
            }
        })
        .collect();
    let final_name = if sanitized.to_ascii_lowercase().ends_with(".png") {
        sanitized
    } else {
        format!("{sanitized}.png")
    };
    let out_dir = std::path::Path::new(&workspace_path)
        .join("outputs")
        .join("images");
    std::fs::create_dir_all(&out_dir)
        .map_err(|e| format!("Не удалось создать папку outputs/images: {e}"))?;
    let out_path = out_dir.join(final_name);
    std::fs::write(&out_path, &bytes)
        .map_err(|e| format!("Не удалось сохранить сетку сравнения: {e}"))?;
    Ok(out_path.to_string_lossy().to_string())
}

#[tauri::command]
pub fn queue_list_jobs(
    workspace_path: String,
) -> Result<Vec<crate::job_queue::PersistentQueueJob>, String> {
    crate::job_queue::list_jobs(&workspace_path)
}

#[tauri::command]
pub fn queue_enqueue_job(
    workspace_path: String,
    job: crate::job_queue::PersistentQueueJob,
) -> Result<crate::job_queue::PersistentQueueJob, String> {
    crate::job_queue::enqueue_job(&workspace_path, job)
}

#[tauri::command]
pub fn queue_promote_job(
    workspace_path: String,
    job_id: String,
) -> Result<crate::job_queue::PersistentQueueJob, String> {
    crate::job_queue::promote_job_to_front(&workspace_path, &job_id)
}

#[tauri::command]
pub fn queue_update_job_status(
    workspace_path: String,
    job_id: String,
    status: String,
    output_path: Option<String>,
    error: Option<String>,
) -> Result<crate::job_queue::PersistentQueueJob, String> {
    crate::job_queue::update_job_status(&workspace_path, &job_id, &status, output_path, error)
}

#[tauri::command]
pub fn queue_remove_job(workspace_path: String, job_id: String) -> Result<(), String> {
    crate::job_queue::remove_job(&workspace_path, &job_id)
}

#[tauri::command]
pub fn queue_clear_finished(workspace_path: String) -> Result<usize, String> {
    crate::job_queue::clear_finished_jobs(&workspace_path)
}

#[tauri::command]
pub fn queue_recover_on_startup(
    workspace_path: String,
) -> Result<Vec<crate::job_queue::PersistentQueueJob>, String> {
    crate::job_queue::recover_interrupted_jobs(&workspace_path)
}

// ---------------------------------------------------------------------------
// Watermark / Author Signature commands
// ---------------------------------------------------------------------------

#[tauri::command]
pub fn get_watermark_config(
    workspace_path: String,
) -> Result<crate::watermark::WatermarkConfig, String> {
    let mut cfg = crate::downloader::load_workspace_config(&workspace_path)
        .map(|c| c.watermark)
        .unwrap_or_default();
    let rendered = crate::watermark::watermark_rendered_path(&workspace_path);
    cfg.rendered_png_path = if rendered.is_file() {
        Some(rendered.to_string_lossy().to_string())
    } else {
        None
    };
    let logo = crate::watermark::watermark_logo_path(&workspace_path);
    cfg.logo_path = if logo.is_file() {
        Some(logo.to_string_lossy().to_string())
    } else {
        None
    };
    Ok(cfg)
}

#[tauri::command]
pub fn save_watermark_config(
    workspace_path: String,
    config: crate::watermark::WatermarkConfig,
) -> Result<crate::watermark::WatermarkConfig, String> {
    let mut ws_cfg = crate::downloader::load_workspace_config(&workspace_path)?;
    ws_cfg.watermark = config.clone();
    ws_cfg.updated_at = crate::downloader::chrono_now_string();
    crate::downloader::save_workspace_config(&ws_cfg)?;
    Ok(config)
}

#[tauri::command]
pub fn list_system_fonts() -> Result<Vec<String>, String> {
    Ok(crate::watermark::list_system_fonts())
}

#[tauri::command]
pub fn save_watermark_asset(
    workspace_path: String,
    rendered_png_base64: String,
    logo_png_base64: Option<String>,
) -> Result<crate::watermark::WatermarkAssetPaths, String> {
    let rendered_path = crate::watermark::watermark_rendered_path(&workspace_path);
    if let Some(parent) = rendered_path.parent() {
        std::fs::create_dir_all(parent)
            .map_err(|e| format!("Не удалось создать папку config: {e}"))?;
    }
    let rendered_bytes = crate::watermark::decode_base64_png(&rendered_png_base64)?;
    std::fs::write(&rendered_path, &rendered_bytes)
        .map_err(|e| format!("Не удалось сохранить watermark_rendered.png: {e}"))?;

    let mut saved_logo: Option<String> = None;
    if let Some(logo_b64) = logo_png_base64 {
        let trimmed = logo_b64.trim();
        if trimmed.is_empty() {
            let lp = crate::watermark::watermark_logo_path(&workspace_path);
            let _ = std::fs::remove_file(&lp);
        } else {
            let logo_path = crate::watermark::watermark_logo_path(&workspace_path);
            let logo_bytes = crate::watermark::decode_base64_png(trimmed)?;
            std::fs::write(&logo_path, &logo_bytes)
                .map_err(|e| format!("Не удалось сохранить watermark_logo.png: {e}"))?;
            saved_logo = Some(logo_path.to_string_lossy().to_string());
        }
    }

    if let Ok(mut ws_cfg) = crate::downloader::load_workspace_config(&workspace_path) {
        ws_cfg.watermark.rendered_png_path = Some(rendered_path.to_string_lossy().to_string());
        if let Some(ref lp) = saved_logo {
            ws_cfg.watermark.logo_path = Some(lp.clone());
        }
        ws_cfg.updated_at = crate::downloader::chrono_now_string();
        let _ = crate::downloader::save_workspace_config(&ws_cfg);
    }

    Ok(crate::watermark::WatermarkAssetPaths {
        rendered_png_path: rendered_path.to_string_lossy().to_string(),
        logo_path: saved_logo,
    })
}

fn contains_cyrillic(s: &str) -> bool {
    s.chars().any(|c| ('\u{0400}'..='\u{04FF}').contains(&c))
}

#[tauri::command]
pub async fn generate_watermark_logo(
    workspace_path: String,
    prompt: String,
    style: Option<String>,
    state: State<'_, AppState>,
    app: AppHandle,
) -> Result<crate::watermark::WatermarkLogoGenResult, String> {
    let raw_prompt = prompt.trim().to_string();
    if raw_prompt.is_empty() {
        return Err("Введите описание логотипа.".to_string());
    }
    let specs = crate::hardware::detect_hardware();
    let ws_root = std::path::Path::new(&workspace_path);
    let (_eng, _lbl, unet, clip, vae, _align) =
        resolve_refine_engine_and_models(ws_root, &specs.preset, Some("qwen_21")).map_err(|_| {
            "Для генерации прозрачного логотипа требуется модель Qwen Image 2.1. Установите её в Мастере установки."
                .to_string()
        })?;
    if !unet.to_ascii_lowercase().contains("qwen") && _eng != "qwen_21" {
        return Err(
            "Для генерации прозрачного логотипа требуется модель Qwen Image 2.1. Установите её в Мастере установки."
                .to_string(),
        );
    }

    let prompt_en = if contains_cyrillic(&raw_prompt) {
        let mut translated = None;
        let llama_port = crate::downloader::load_workspace_config(&workspace_path)
            .map(|c| c.llama_port)
            .unwrap_or(8189);
        if let Ok(http) = reqwest::Client::builder()
            .timeout(std::time::Duration::from_secs(12))
            .build()
        {
            let body = serde_json::json!({
                "messages": [
                    { "role": "system", "content": "Translate the user's logo description from Russian to a concise English visual phrase (3-15 words). Output ONLY the English phrase, no quotes or extra commentary." },
                    { "role": "user", "content": raw_prompt }
                ],
                "temperature": 0.2,
                "max_tokens": 64
            });
            if let Ok(resp) = http
                .post(format!("http://127.0.0.1:{llama_port}/v1/chat/completions"))
                .json(&body)
                .send()
                .await
            {
                if resp.status().is_success() {
                    if let Ok(json) = resp.json::<serde_json::Value>().await {
                        if let Some(txt) = json["choices"][0]["message"]["content"].as_str() {
                            let clean = txt.trim().trim_matches('"');
                            if !clean.is_empty() {
                                translated = Some(clean.to_string());
                            }
                        }
                    }
                }
            }
        }
        translated.unwrap_or_else(|| raw_prompt.clone())
    } else {
        raw_prompt.clone()
    };

    let full_prompt = crate::watermark::build_qwen21_rgba_logo_prompt(&prompt_en, style.as_deref());
    let has_turbo = ws_root
        .join("loras")
        .join("qwen21_loras")
        .join(crate::workflows_image::QWEN21_TURBO_8STEP_LORA)
        .is_file()
        || ws_root
            .join("loras")
            .join("qwen21_loras")
            .join("chatrlabs-omni-turbo-8step-fp32")
            .join(crate::workflows_image::QWEN21_TURBO_8STEP_LORA)
            .is_file();
    let steps = if has_turbo { 8 } else { 20 };

    let seed = (std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .unwrap_or_default()
        .as_millis()
        % 2_000_000_000) as i64;

    let wf = crate::workflows_image::build_qwen21_txt2img_workflow(
        &crate::workflows_image::Txt2ImgParams {
            common: crate::workflows_image::CommonGenParams {
                prompt: full_prompt,
                negative_prompt: None,
                width: 768,
                height: 768,
                steps,
                cfg: 1.0,
                sampler: "euler".to_string(),
                scheduler: "simple".to_string(),
                seed,
                hires_fix: false,
                tiled_vae: false,
                hires_max_long_side: None,
                selected_loras: Vec::new(),
                model_filename: unet.clone(),
                image_engine: Some("qwen_21".to_string()),
                nag_strength: None,
                transparent_bg: false,
            },
        },
        &unet,
        &clip,
        &vae,
    );

    state
        .comfy
        .ensure_started(&workspace_path, &state.processes, app.clone())
        .await?;

    let comfy_port = crate::downloader::load_workspace_config(&workspace_path)
        .map(|c| c.comfy_port)
        .unwrap_or(8188);
    let comfy_url = format!("http://127.0.0.1:{comfy_port}");
    let client = crate::comfy_client::ComfyClient::new(Some(&comfy_url));
    let client_id = uuid::Uuid::new_v4().to_string();
    let queued = client.queue_prompt(&client_id, wf).await?;
    let out_img = crate::comfy_client::wait_for_image_prompt_with_progress(
        &client,
        &client_id,
        &queued.prompt_id,
        |_, _| {},
    )
    .await?;
    let view_bytes = client
        .view_image(
            &out_img.filename,
            Some(&out_img.subfolder),
            Some(&out_img.r#type),
        )
        .await
        .map_err(|e| format!("Не удалось скачать сгенерированный логотип: {e}"))?;

    let raw_img = image::load_from_memory(&view_bytes)
        .map_err(|e| format!("Не удалось декодировать сгенерированный логотип: {e}"))?
        .to_rgba8();
    let (trimmed, had_native_alpha) = crate::watermark::trim_transparent_and_ensure_alpha(&raw_img, 4);
    let png_bytes = crate::watermark::encode_rgba_to_png_bytes(&trimmed)?;

    let out_logo_path = crate::watermark::watermark_logo_path(&workspace_path);
    if let Some(parent) = out_logo_path.parent() {
        let _ = std::fs::create_dir_all(parent);
    }
    std::fs::write(&out_logo_path, &png_bytes)
        .map_err(|e| format!("Не удалось сохранить watermark_logo.png: {e}"))?;

    let warning = if had_native_alpha {
        None
    } else {
        crate::logger::AppLogger::warn(
            "watermark",
            "Модель вернула логотип без нативного альфа-канала — выполнено автоматическое удаление однотонного фона.",
        );
        Some("Модель вернула изображение без прозрачности — фон удалён автоматически.".to_string())
    };

    if let Ok(mut ws_cfg) = crate::downloader::load_workspace_config(&workspace_path) {
        ws_cfg.watermark.logo_path = Some(out_logo_path.to_string_lossy().to_string());
        ws_cfg.updated_at = crate::downloader::chrono_now_string();
        let _ = crate::downloader::save_workspace_config(&ws_cfg);
    }

    use base64::Engine as _;
    let b64 = base64::engine::general_purpose::STANDARD.encode(&png_bytes);
    Ok(crate::watermark::WatermarkLogoGenResult {
        logo_path: out_logo_path.to_string_lossy().to_string(),
        data_url: format!("data:image/png;base64,{b64}"),
        has_native_alpha: had_native_alpha,
        warning,
    })
}

#[tauri::command]
pub async fn apply_watermark_to_gallery_item(
    workspace_path: String,
    file_path: String,
    _app: AppHandle,
) -> Result<String, String> {
    let src = std::path::PathBuf::from(&file_path);
    if !src.is_file() {
        return Err(format!("Файл не найден: {}", src.display()));
    }
    let wm_png = crate::watermark::watermark_rendered_path(&workspace_path);
    if !wm_png.is_file() {
        return Err("Подпись ещё не настроена. Откройте «Настройки → Подпись» и задайте текст или логотип.".to_string());
    }
    let ws_cfg = crate::downloader::load_workspace_config(&workspace_path)?;
    let stem = src
        .file_stem()
        .and_then(|s| s.to_str())
        .unwrap_or("output");
    let ext = src
        .extension()
        .and_then(|s| s.to_str())
        .unwrap_or("png");
    let parent = src.parent().unwrap_or_else(|| std::path::Path::new("."));
    let mut dst = parent.join(format!("{stem}_signed.{ext}"));
    let mut idx = 2u32;
    while dst.exists() {
        dst = parent.join(format!("{stem}_signed_{idx}.{ext}"));
        idx += 1;
    }

    let is_video = matches!(
        ext.to_ascii_lowercase().as_str(),
        "mp4" | "webm" | "mov" | "mkv"
    );
    let src_clone = src.clone();
    let dst_clone = dst.clone();
    let wm_cfg = ws_cfg.watermark;
    let ws_str = workspace_path.clone();

    tokio::task::spawn_blocking(move || {
        if is_video {
            crate::watermark::apply_watermark_to_video(&ws_str, &src_clone, &dst_clone, &wm_png, &wm_cfg)
        } else {
            crate::watermark::apply_watermark_to_image(&src_clone, &dst_clone, &wm_png, &wm_cfg)
        }
    })
    .await
    .map_err(|e| format!("Ошибка потока наложения подписи: {e}"))??;

    // Copy sidecar JSON if present
    let src_sidecar = src.with_extension("json");
    if src_sidecar.is_file() {
        let dst_sidecar = dst.with_extension("json");
        let _ = std::fs::copy(&src_sidecar, &dst_sidecar);
    }

    Ok(dst.to_string_lossy().to_string())
}

#[tauri::command]
pub fn list_watermark_presets(
    workspace_path: String,
) -> Result<Vec<crate::watermark::WatermarkPreset>, String> {
    crate::watermark::list_watermark_presets(&workspace_path)
}

#[tauri::command]
pub fn save_watermark_preset(
    workspace_path: String,
    name: String,
    preset_id: Option<String>,
    config: crate::watermark::WatermarkConfig,
) -> Result<crate::watermark::WatermarkPreset, String> {
    crate::watermark::save_watermark_preset(&workspace_path, &name, preset_id.as_deref(), &config)
}

#[tauri::command]
pub fn activate_watermark_preset(
    workspace_path: String,
    preset_id: String,
) -> Result<crate::watermark::WatermarkConfig, String> {
    crate::watermark::activate_watermark_preset(&workspace_path, &preset_id)
}

#[tauri::command]
pub fn delete_watermark_preset(
    workspace_path: String,
    preset_id: String,
) -> Result<(), String> {
    crate::watermark::delete_watermark_preset(&workspace_path, &preset_id)
}

#[tauri::command]
pub fn assistant_get_status(
    workspace_path: String,
    state: State<'_, AppState>,
) -> crate::assistant::AssistantStatus {
    crate::assistant::get_assistant_status(&workspace_path, &state.llama)
}

#[tauri::command]
pub async fn assistant_send_message(
    request: crate::assistant::AssistantSendRequest,
    state: State<'_, AppState>,
    app: AppHandle,
) -> Result<crate::assistant::AssistantMessage, String> {
    crate::assistant::send_message_streaming(
        request,
        state.assistant.clone(),
        state.llama.clone(),
        state.processes.clone(),
        app,
    )
    .await
}

#[tauri::command]
pub fn assistant_abort(state: State<'_, AppState>) {
    state.assistant.request_abort();
}

#[tauri::command]
pub fn assistant_unload_llm(
    state: State<'_, AppState>,
    app: AppHandle,
) -> Result<bool, String> {
    state.assistant.request_abort();
    state.llama.stop(&state.processes, app)
}

#[tauri::command]
pub fn assistant_set_profile(
    workspace_path: String,
    profile: String,
    state: State<'_, AppState>,
    app: AppHandle,
) -> Result<String, String> {
    set_llm_profile(workspace_path, profile, state, app)
}

#[tauri::command]
pub async fn assistant_transcribe_audio(
    workspace_path: String,
    wav_base64: String,
    language: Option<String>,
) -> Result<crate::assistant::AssistantTranscribeResponse, String> {
    crate::assistant::transcribe_wav_base64(workspace_path, wav_base64, language).await
}

#[tauri::command]
pub fn assistant_list_chats(
    workspace_path: String,
) -> Result<Vec<crate::assistant::AssistantChatSummary>, String> {
    crate::assistant::list_chats(&workspace_path)
}

#[tauri::command]
pub fn assistant_load_chat(
    workspace_path: String,
    chat_id: String,
) -> Result<crate::assistant::AssistantChat, String> {
    crate::assistant::load_chat(&workspace_path, &chat_id)
}

#[tauri::command]
pub fn assistant_new_chat(
    workspace_path: String,
    title: Option<String>,
) -> Result<crate::assistant::AssistantChat, String> {
    crate::assistant::new_chat(&workspace_path, title.as_deref())
}

#[tauri::command]
pub fn assistant_delete_chat(
    workspace_path: String,
    chat_id: String,
) -> Result<(), String> {
    crate::assistant::delete_chat(&workspace_path, &chat_id)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[tokio::test]
    async fn test_resolve_comfy_image_input_rejects_blob_and_empty_data_uri() {
        let client = ComfyClient::new(Some("http://127.0.0.1:1"));

        let blob_err = resolve_comfy_image_input(&client, "blob:http://localhost:1420/123").await;
        assert!(blob_err.is_err());
        assert!(blob_err.unwrap_err().contains("blob:"));

        let upper_blob_err = resolve_comfy_image_input(&client, "BLOB:http://localhost:1420/123").await;
        assert!(upper_blob_err.is_err());
        assert!(upper_blob_err.unwrap_err().contains("blob:"));

        let invalid_b64_err = resolve_comfy_image_input(&client, "data:image/png;base64,NOT_VALID_BASE64!!!").await;
        assert!(invalid_b64_err.is_err());
        assert!(invalid_b64_err.unwrap_err().contains("base64"));

        let empty_data_err = resolve_comfy_image_input(&client, "data:image/png;base64,").await;
        assert!(empty_data_err.is_err());
        assert!(empty_data_err.unwrap_err().contains("0 байт"));

        assert!(is_blob_url_input(Some("BLOB:http://localhost:1420/audio.wav")));
        assert!(!is_blob_url_input(Some("C:\\audio.wav")));

        let bare = resolve_comfy_image_input(&client, "portrait.png").await.unwrap();
        assert_eq!(bare, "portrait.png");
    }

    #[tokio::test]
    async fn test_resolve_comfy_image_input_uploads_data_uri_and_local_file() {
        use tokio::io::{AsyncReadExt, AsyncWriteExt};
        use tokio::net::TcpListener;

        let listener = TcpListener::bind("127.0.0.1:0").await.expect("bind");
        let port = listener.local_addr().expect("addr").port();

        let server = tokio::spawn(async move {
            let mut requests = Vec::new();
            for idx in 0..3 {
                let (mut sock, _) = listener.accept().await.expect("accept");
                let mut data = Vec::new();
                let mut buf = [0u8; 8192];
                loop {
                    match tokio::time::timeout(std::time::Duration::from_millis(50), sock.read(&mut buf)).await {
                        Ok(Ok(0)) | Err(_) => break,
                        Ok(Ok(n)) => {
                            data.extend_from_slice(&buf[..n]);
                            let s = String::from_utf8_lossy(&data);
                            if let Some(hdr_end) = s.find("\r\n\r\n") {
                                let content_len = s[..hdr_end]
                                    .lines()
                                    .find_map(|l| {
                                        let (k, v) = l.split_once(':')?;
                                        if k.trim().eq_ignore_ascii_case("content-length") {
                                            v.trim().parse::<usize>().ok()
                                        } else {
                                            None
                                        }
                                    })
                                    .unwrap_or(0);
                                if data.len() >= hdr_end + 4 + content_len {
                                    break;
                                }
                            }
                        }
                        Ok(Err(_)) => break,
                    }
                }
                requests.push(String::from_utf8_lossy(&data).to_string());
                let body = format!(
                    r#"{{"name":"uploaded_{idx}.png","subfolder":"","type":"input"}}"#
                );
                let resp = format!(
                    "HTTP/1.1 200 OK\r\nContent-Type: application/json\r\nContent-Length: {}\r\nConnection: close\r\n\r\n{}",
                    body.len(),
                    body
                );
                sock.write_all(resp.as_bytes()).await.expect("write");
                let _ = sock.flush().await;
                let mut drain = [0u8; 16];
                let _ = tokio::time::timeout(std::time::Duration::from_millis(50), sock.read(&mut drain)).await;
            }
            requests
        });

        let url = format!("http://127.0.0.1:{port}");
        let client = ComfyClient::new(Some(&url));

        // 1. data:image/png;base64,...
        let data_uri = "data:image/png;base64,iVBORw0KGgo=";
        let uploaded_name_1 = resolve_comfy_image_input(&client, data_uri)
            .await
            .expect("upload data URI");
        assert_eq!(uploaded_name_1, "uploaded_0.png");

        // 2. Uppercase DATA:image/png;BASE64,...
        let upper_data_uri = "DATA:image/png;BASE64,iVBORw0KGgo=";
        let uploaded_name_upper = resolve_comfy_image_input(&client, upper_data_uri)
            .await
            .expect("upload uppercase data URI");
        assert_eq!(uploaded_name_upper, "uploaded_1.png");

        // 3. Local file path
        let temp_file = std::env::temp_dir().join(format!("xaxix_upload_test_{}.png", uuid::Uuid::new_v4()));
        std::fs::write(&temp_file, &[0x89u8, b'P', b'N', b'G', 0x0D, 0x0A, 0x1A, 0x0A]).expect("write temp png");
        let uploaded_name_2 = resolve_comfy_image_input(&client, &temp_file.to_string_lossy())
            .await
            .expect("upload local file");
        assert_eq!(uploaded_name_2, "uploaded_2.png");

        let reqs = server.await.expect("join server");
        assert!(reqs[0].contains("POST /upload/image"));
        assert!(reqs[1].contains("POST /upload/image"));
        assert!(reqs[2].contains("POST /upload/image"));

        let _ = std::fs::remove_file(&temp_file);
    }

    #[test]
    fn test_resolve_character_swap_limits() {
        let l8 = resolve_character_swap_limits(8.0, false);
        assert_eq!(l8.default_megapixels, 0.6);
        assert_eq!(l8.max_duration_06mp, 4.0);
        assert_eq!(l8.max_duration_10mp, 3.0);
        assert!(!l8.is_nvidia);

        let l16 = resolve_character_swap_limits(16.0, true);
        assert_eq!(l16.default_megapixels, 0.6);
        assert_eq!(l16.max_duration_06mp, 12.0);
        assert_eq!(l16.max_duration_10mp, 8.0);
        assert!(l16.is_nvidia);

        let l24 = resolve_character_swap_limits(24.0, true);
        assert_eq!(l24.default_megapixels, 1.0);
        assert_eq!(l24.max_duration_06mp, 14.0);
        assert_eq!(l24.max_duration_10mp, 12.0);

        let l32 = resolve_character_swap_limits(32.0, true);
        assert_eq!(l32.max_duration_10mp, 14.0);
        assert_eq!(l32.chunk_frames_06mp, 311);

        // Frame-accurate 30s chunking for 16 GB VRAM @ 0.6 MP (chunk = 226 = 17*13+5)
        let segs_30 = compute_charswap_segments(0.0, 30.0, 16.0, 0.6, 100);
        assert_eq!(segs_30.len(), 4);
        for s in &segs_30 {
            assert_eq!((s.num_frames - 5) % 17, 0);
        }
        let total_net: u32 = segs_30.iter().map(|s| s.num_frames - s.overlap_trim_frames).sum();
        assert_eq!(total_net, 720);
    }
}

#[tauri::command]
pub async fn list_skills(workspace_path: String) -> Result<Vec<crate::skills::SkillEntry>, String> {
    tokio::task::spawn_blocking(move || crate::skills::list_all_skills(&workspace_path))
        .await
        .map_err(|e| format!("Failed to list skills: {e}"))
}

#[tauri::command]
pub async fn set_skill_mode(
    workspace_path: String,
    skill_id: String,
    mode: String,
    keywords: Option<Vec<String>>,
) -> Result<Vec<crate::skills::SkillEntry>, String> {
    tokio::task::spawn_blocking(move || {
        crate::skills::set_skill_mode_and_keywords(&workspace_path, &skill_id, &mode, keywords)
    })
    .await
    .map_err(|e| format!("Failed to update skill mode: {e}"))?
}

#[tauri::command]
pub async fn import_skill(
    workspace_path: String,
    file_path: String,
) -> Result<Vec<crate::skills::SkillEntry>, String> {
    tokio::task::spawn_blocking(move || {
        crate::skills::import_skill_from_file(&workspace_path, &file_path)
    })
    .await
    .map_err(|e| format!("Failed to import skill: {e}"))?
}

#[tauri::command]
pub async fn delete_custom_skill(
    workspace_path: String,
    skill_id: String,
) -> Result<Vec<crate::skills::SkillEntry>, String> {
    tokio::task::spawn_blocking(move || {
        crate::skills::delete_custom_skill(&workspace_path, &skill_id)
    })
    .await
    .map_err(|e| format!("Failed to delete skill: {e}"))?
}

#[tauri::command]
#[allow(clippy::too_many_arguments)]
pub async fn save_custom_skill(
    workspace_path: String,
    skill_id: Option<String>,
    name: String,
    description: String,
    category: String,
    mode: String,
    keywords: Vec<String>,
    content: String,
) -> Result<Vec<crate::skills::SkillEntry>, String> {
    tokio::task::spawn_blocking(move || {
        crate::skills::save_custom_skill(
            &workspace_path,
            skill_id.as_deref(),
            &name,
            &description,
            &category,
            &mode,
            keywords,
            &content,
        )
    })
    .await
    .map_err(|e| format!("Failed to save custom skill: {e}"))?
}

#[tauri::command]
pub async fn list_characters(
    workspace_path: String,
) -> Result<Vec<crate::characters::CharacterCard>, String> {
    tokio::task::spawn_blocking(move || crate::characters::list_characters(&workspace_path))
        .await
        .map_err(|e| format!("Failed to list characters: {e}"))
}

#[tauri::command]
pub async fn save_character_card(
    workspace_path: String,
    card: crate::characters::CharacterCard,
) -> Result<Vec<crate::characters::CharacterCard>, String> {
    tokio::task::spawn_blocking(move || crate::characters::save_character_card(&workspace_path, card))
        .await
        .map_err(|e| format!("Failed to save character card: {e}"))?
}

#[tauri::command]
pub async fn delete_character_card(
    workspace_path: String,
    id_or_handle: String,
) -> Result<Vec<crate::characters::CharacterCard>, String> {
    tokio::task::spawn_blocking(move || {
        crate::characters::delete_character_card(&workspace_path, &id_or_handle)
    })
    .await
    .map_err(|e| format!("Failed to delete character card: {e}"))?
}

#[tauri::command]
pub async fn resolve_character_mentions(
    workspace_path: String,
    prompt: String,
) -> Result<crate::characters::ResolvedCharacterMentions, String> {
    tokio::task::spawn_blocking(move || {
        crate::characters::resolve_character_mentions(&workspace_path, &prompt)
    })
    .await
    .map_err(|e| format!("Failed to resolve character mentions: {e}"))
}

#[tauri::command]
pub async fn analyze_director_music(
    workspace_path: String,
    audio_path: String,
) -> Result<crate::sheetsage::MusicPlan, String> {
    tokio::task::spawn_blocking(move || {
        crate::sheetsage::analyze_audio_track(&workspace_path, &audio_path)
    })
    .await
    .map_err(|e| format!("Failed to analyze audio track: {e}"))?
}

/// Извлекает переведённый текст из JSON-ответа Google Translate (`translate_a/single` или `clients5/translate_a/t`).
pub fn parse_google_translate_response(json_str: &str) -> Result<String, String> {
    let val: serde_json::Value = serde_json::from_str(json_str)
        .map_err(|e| format!("Ошибка разбора ответа переводчика: {e}"))?;
    let arr = val
        .as_array()
        .ok_or_else(|| "Неожиданный формат ответа Google Translate".to_string())?;

    // Формат clients5 (`["перевод"]` или `[["перевод", "en"]]`)
    if let Some(first_str) = arr.first().and_then(|v| v.as_str()) {
        return Ok(first_str.trim().to_string());
    }

    let segments = arr
        .first()
        .and_then(|v| v.as_array())
        .ok_or_else(|| "Неожиданный формат ответа Google Translate".to_string())?;

    let mut out = String::new();
    for seg in segments {
        if let Some(part) = seg.as_str() {
            out.push_str(part);
        } else if let Some(part) = seg.get(0).and_then(|s| s.as_str()) {
            out.push_str(part);
        }
    }
    Ok(out.trim().to_string())
}

/// Извлекает переведённый текст из ответа MyMemory API (`responseData.translatedText`).
pub fn parse_mymemory_response(json_str: &str) -> Result<String, String> {
    let val: serde_json::Value = serde_json::from_str(json_str)
        .map_err(|e| format!("Ошибка разбора ответа MyMemory: {e}"))?;
    let status = val.get("responseStatus").and_then(|v| v.as_u64()).unwrap_or(200);
    if status != 200 {
        return Err(format!("MyMemory вернул статус {status}"));
    }
    val.get("responseData")
        .and_then(|d| d.get("translatedText"))
        .and_then(|t| t.as_str())
        .map(|s| s.trim().to_string())
        .filter(|s| !s.is_empty())
        .ok_or_else(|| "Пустой перевод от MyMemory".to_string())
}

pub(crate) fn preprocess_ru_for_director_translate(text: &str) -> String {
    let mut s = crate::workflows_director::sanitize_director_prompt_en_leaks(text);
    let low = s.to_lowercase();
    // Fix cinema terms that machine translators mangle ("проводка" -> "conduct", "фонарь" -> "lighthouse")
    if low.contains("проводк") {
        s = s
            .replace("Проводка", "плавное слежение камеры (tracking shot)")
            .replace("проводка", "плавное слежение камеры (tracking shot)")
            .replace("проводку", "плавное слежение камеры (tracking shot)")
            .replace("проводки", "плавного слежения камеры");
    }
    if low.contains("фонар") && !low.contains("маяк") {
        s = s
            .replace("Фонарь", "Уличный фонарь")
            .replace("фонарь", "уличный фонарь");
    }
    s
}

pub(crate) fn postprocess_en_director_translation(ru_source: &str, en_translated: &str) -> String {
    let mut s = crate::workflows_director::sanitize_director_prompt_en_leaks(en_translated);
    let ru_low = ru_source.to_lowercase();
    // Fix Google Translate artifacts for cinema terms
    if ru_low.contains("проводк") {
        for bad in ["wiring", "conduct"] {
            s = s.replace(bad, "tracking shot");
        }
    }
    if ru_low.contains("фонар") && !ru_low.contains("маяк") {
        for bad in ["lighthouse", "Lighthouse"] {
            s = s.replace(bad, "streetlamp");
        }
    }
    s
}

pub(crate) async fn translate_ru_to_en_if_needed(text: &str) -> String {
    let trimmed = text.trim();
    let has_cyrillic = trimmed.chars().any(|c| ('\u{0400}'..='\u{04FF}').contains(&c));
    if trimmed.is_empty() || !has_cyrillic {
        return trimmed.to_string();
    }
    let preprocessed = preprocess_ru_for_director_translate(trimmed);
    let Ok(client) = reqwest::Client::builder()
        .timeout(std::time::Duration::from_secs(6))
        .user_agent("Mozilla/5.0 (Windows NT 10.0; Win64; x64) AppleWebKit/537.36 (KHTML, like Gecko) Chrome/131.0.0.0 Safari/537.36")
        .build()
    else {
        return trimmed.to_string();
    };
    if let Ok(resp) = client
        .get("https://clients5.google.com/translate_a/t")
        .query(&[
            ("client", "dict-chrome-ex"),
            ("sl", "ru"),
            ("tl", "en"),
            ("q", preprocessed.as_str()),
        ])
        .send()
        .await
    {
        if resp.status().is_success() {
            if let Ok(body) = resp.text().await {
                if let Ok(translated) = parse_google_translate_response(&body) {
                    if !translated.trim().is_empty() {
                        return postprocess_en_director_translation(trimmed, &translated);
                    }
                }
            }
        }
    }
    trimmed.to_string()
}

#[tauri::command]
pub async fn translate_text_en_to_ru(text: String) -> Result<String, String> {
    let trimmed = text.trim();
    if trimmed.is_empty() {
        return Ok(String::new());
    }

    let client = reqwest::Client::builder()
        .timeout(std::time::Duration::from_secs(10))
        .user_agent("Mozilla/5.0 (Windows NT 10.0; Win64; x64) AppleWebKit/537.36 (KHTML, like Gecko) Chrome/131.0.0.0 Safari/537.36")
        .build()
        .map_err(|e| format!("Ошибка HTTP-клиента: {e}"))?;

    let mut last_err = String::new();

    // 1. Основной: Google Chrome Extension endpoint (не отдаёт 429 как gtx)
    if let Ok(resp) = client
        .get("https://clients5.google.com/translate_a/t")
        .query(&[
            ("client", "dict-chrome-ex"),
            ("sl", "en"),
            ("tl", "ru"),
            ("q", trimmed),
        ])
        .send()
        .await
    {
        if resp.status().is_success() {
            if let Ok(body) = resp.text().await {
                if let Ok(translated) = parse_google_translate_response(&body) {
                    if !translated.is_empty() {
                        return Ok(translated);
                    }
                }
            }
        } else {
            last_err = format!("clients5 статус {}", resp.status());
        }
    }

    // 2. Резерв: MyMemory API (официальный публичный безключевой API, до 500 байт на запрос)
    let mymemory_query: String = trimmed.chars().take(450).collect();
    if let Ok(resp) = client
        .get("https://api.mymemory.translated.net/get")
        .query(&[("q", mymemory_query.as_str()), ("langpair", "en|ru")])
        .send()
        .await
    {
        if resp.status().is_success() {
            if let Ok(body) = resp.text().await {
                if let Ok(translated) = parse_mymemory_response(&body) {
                    return Ok(translated);
                }
            }
        } else {
            last_err = format!("MyMemory статус {}", resp.status());
        }
    }

    // 3. Последний резерв: Google translate_a/single
    match client
        .get("https://translate.googleapis.com/translate_a/single")
        .query(&[
            ("client", "gtx"),
            ("sl", "en"),
            ("tl", "ru"),
            ("dt", "t"),
            ("q", trimmed),
        ])
        .send()
        .await
    {
        Ok(resp) if resp.status().is_success() => {
            let body = resp
                .text()
                .await
                .map_err(|e| format!("Ошибка чтения ответа переводчика: {e}"))?;
            parse_google_translate_response(&body)
        }
        Ok(resp) => Err(format!(
            "Сервисы перевода недоступны ({}, gtx: {})",
            if last_err.is_empty() { "ошибка сети" } else { &last_err },
            resp.status()
        )),
        Err(e) => Err(format!("Не удалось связаться с переводчиком: {e}")),
    }
}

#[cfg(test)]
mod translate_tests {
    use super::{parse_google_translate_response, parse_mymemory_response};

    #[test]
    fn test_parse_google_translate_response() {
        let sample = r#"[[["Фотореалистичный портрет, ", "Photorealistic portrait, ", null, null, 1],["мягкий свет.", "soft lighting.", null, null, 1]], null, "en"]"#;
        let res = parse_google_translate_response(sample).unwrap();
        assert_eq!(res, "Фотореалистичный портрет, мягкий свет.");

        let clients5_sample = r#"["Фотореалистичный широкий снимок пляжа."]"#;
        let res2 = parse_google_translate_response(clients5_sample).unwrap();
        assert_eq!(res2, "Фотореалистичный широкий снимок пляжа.");
    }

    #[test]
    fn test_parse_mymemory_response() {
        let sample = r#"{"responseData":{"translatedText":"Фотореалистичный общий план пляжа."},"responseStatus":200}"#;
        let res = parse_mymemory_response(sample).unwrap();
        assert_eq!(res, "Фотореалистичный общий план пляжа.");
    }
}

#[cfg(test)]
mod video_redesign_tests {
    use super::{
        compute_character_sheet_crop_rects, resolve_comfy_media_input, VideoGenerateRequest,
    };

    #[test]
    fn test_video_generate_request_default_fps_24_and_ref2va_fields() {
        let json = r#"{
            "workspace_path": "G:\\XAXiX_Workspace",
            "mode": "ref2va",
            "prompt": "test"
        }"#;
        let req: VideoGenerateRequest = serde_json::from_str(json).unwrap();
        assert_eq!(req.fps, 24);
        assert!(req.reference_videos.is_empty());
        assert!(req.reference_video_audio_flags.is_empty());
        assert!(req.reference_audios.is_empty());
        assert!(req.ref_image_size.is_none());
    }

    #[test]
    fn test_resolve_comfy_media_input_copies_external_file_and_deduplicates() {
        let tmp = std::env::temp_dir().join(format!(
            "xaxix_media_input_test_{}",
            uuid::Uuid::new_v4()
        ));
        std::fs::create_dir_all(&tmp).unwrap();
        let src_dir = tmp.join("external");
        std::fs::create_dir_all(&src_dir).unwrap();
        let src_file = src_dir.join("voice clip.wav");
        std::fs::write(&src_file, b"RIFFfakewavdata").unwrap();

        let name1 = resolve_comfy_media_input(&tmp, &src_file.to_string_lossy()).unwrap();
        assert!(name1.ends_with(".wav"));
        assert!(!name1.contains('\\') && !name1.contains('/'));
        let copied = tmp.join("comfyui").join("ComfyUI").join("input").join(&name1);
        assert!(copied.is_file());

        // Second call reuses same filename
        let name2 = resolve_comfy_media_input(&tmp, &src_file.to_string_lossy()).unwrap();
        assert_eq!(name1, name2);

        // File already in ComfyUI/input/ returns bare filename directly
        let name3 = resolve_comfy_media_input(&tmp, &copied.to_string_lossy()).unwrap();
        assert_eq!(name3, name1);

        // Rejects blob: URL
        assert!(resolve_comfy_media_input(&tmp, "blob:http://localhost/123").is_err());

        // Bare filename passes through
        assert_eq!(
            resolve_comfy_media_input(&tmp, "already_in_input.mp4").unwrap(),
            "already_in_input.mp4"
        );

        let _ = std::fs::remove_dir_all(&tmp);
    }

    #[test]
    fn test_compute_character_sheet_crop_rects_minimax_order() {
        // Basic4 frame-by-frame (2706x1152 = 640+6+640+6+640+6+768)
        let basic4 = compute_character_sheet_crop_rects(2706, 1152, Some("basic4"));
        assert_eq!(basic4.len(), 4);
        assert_eq!(basic4[0].0, "face_front");
        assert_eq!(basic4[1].0, "body_front");
        assert_eq!(basic4[2].0, "body_side");
        assert_eq!(basic4[3].0, "body_back");
        assert_eq!(basic4[0].3, 768);
        assert_eq!(basic4[1].3, 640);

        // Standard5 aspect ratio fallback
        let std5 = compute_character_sheet_crop_rects(3480, 1024, None);
        assert_eq!(std5.len(), 5);
        assert_eq!(std5[0].0, "face_front");
        assert_eq!(std5[1].0, "body_front");

        // Head6 3x2 grid
        let head6 = compute_character_sheet_crop_rects(1536, 1024, Some("head6"));
        assert_eq!(head6.len(), 6);
        assert_eq!(head6[0].0, "face_front");
        assert_eq!(head6[5].0, "face_back");

        // New compact 2-tier Standard5 (2 stacked square portraits + 3 full bodies)
        let std5_2tier = compute_character_sheet_crop_rects(2386, 1286, Some("standard_5"));
        assert_eq!(std5_2tier.len(), 5);
        assert_eq!(std5_2tier[0], ("face_front", 0, 0, 640, 640));
        assert_eq!(std5_2tier[1].0, "body_front");
        assert_eq!(std5_2tier[1].1, 646);
        assert_eq!(std5_2tier[2].0, "body_side");
        assert_eq!(std5_2tier[3], ("face_3q", 0, 646, 640, 640));
        assert_eq!(std5_2tier[4].0, "body_back");

        // Outfit4 1x4 headless horizontal sheet
        let outfit4 = compute_character_sheet_crop_rects(2322, 1152, Some("outfit_4"));
        assert_eq!(outfit4.len(), 4);
        assert_eq!(outfit4[0].0, "body_front");
        assert_eq!(outfit4[1].0, "body_side");
        assert_eq!(outfit4[2].0, "body_3q");
        assert_eq!(outfit4[3].0, "body_back");
    }

    #[test]
    fn test_compute_remaster_segments() {
        // Short clip <= 5.8s -> 1 segment
        let s5 = super::compute_remaster_segments(5.1, 5.0);
        assert_eq!(s5.len(), 1);
        // 15.08s clip -> 3 segments (5.0, 5.0, 5.08)
        let s15 = super::compute_remaster_segments(15.08, 5.0);
        assert_eq!(s15.len(), 3);
        assert!((s15[0].0 - 0.0).abs() < 1e-3 && (s15[0].1 - 5.0).abs() < 1e-3);
        assert!((s15[1].0 - 5.0).abs() < 1e-3 && (s15[1].1 - 5.0).abs() < 1e-3);
        assert!((s15[2].0 - 10.0).abs() < 1e-3 && (s15[2].1 - 5.08).abs() < 1e-3);
        // 10.4s clip -> merges tiny 0.4s tail into 2nd segment (5.0, 5.4)
        let s10 = super::compute_remaster_segments(10.4, 5.0);
        assert_eq!(s10.len(), 2);
        assert!((s10[1].1 - 5.4).abs() < 1e-3);
    }

    #[test]
    fn test_resolve_remaster_chunk_policy_all_vram_tiers() {
        // 8, 10, 12, 16, 24, 32 GB VRAM must monotonically increase chunk duration for both 1080p and 2K
        let tiers = [8.0, 10.0, 12.0, 16.0, 24.0, 32.0];
        let mut prev_1080 = 0.0;
        let mut prev_2k = 0.0;
        for vram in tiers {
            let (max_1080, chunk_1080) = super::resolve_remaster_chunk_policy(vram, false);
            let (max_2k, chunk_2k) = super::resolve_remaster_chunk_policy(vram, true);
            assert!(max_1080 >= chunk_1080 && max_2k >= chunk_2k);
            assert!(chunk_1080 > chunk_2k, "1080p chunk must exceed 2K chunk at {vram} GB");
            assert!(chunk_1080 >= prev_1080 && chunk_2k >= prev_2k);
            prev_1080 = chunk_1080;
            prev_2k = chunk_2k;
        }
        assert_eq!(super::resolve_remaster_chunk_policy(16.0, false), (5.8, 5.0));
        assert_eq!(super::resolve_remaster_chunk_policy(16.0, true), (3.5, 3.0));
        assert_eq!(super::resolve_remaster_chunk_policy(32.0, false), (15.5, 10.0));
    }
}




// ─────────────────────────────────────────────────────────────────────────────
// Civitai Prompt Explorer Commands
// ─────────────────────────────────────────────────────────────────────────────

#[tauri::command]
pub async fn search_civitai_prompts(
    request: crate::civitai_prompts::CivitaiPromptSearchRequest,
    state: State<'_, AppState>,
) -> Result<crate::civitai_prompts::CivitaiPromptSearchResponse, String> {
    crate::civitai_prompts::search_prompts(&request, &state.civitai_prompts_cache).await
}

#[tauri::command]
pub async fn get_civitai_prompt_details(
    workspace_path: String,
    card: crate::civitai_prompts::CivitaiPromptCard,
    host: Option<String>,
    state: State<'_, AppState>,
) -> Result<crate::civitai_prompts::CivitaiGenerationDetails, String> {
    crate::civitai_prompts::get_prompt_details(
        &workspace_path,
        card,
        host.as_deref(),
        &state.civitai_prompts_cache,
    )
    .await
}

#[tauri::command]
pub async fn get_civitai_supported_families(
    state: State<'_, AppState>,
) -> Result<Vec<crate::civitai_prompts::CivitaiFamilyMapping>, String> {
    Ok(
        crate::civitai_prompts::fetch_supported_families_with_enums(&state.civitai_prompts_cache)
            .await,
    )
}

#[tauri::command]
pub async fn install_civitai_lora(
    app: AppHandle,
    workspace_path: String,
    lora: crate::civitai_prompts::CivitaiLoraMatch,
    target_family: String,
) -> Result<crate::loras::LoraRegistryItem, String> {
    let download_url = lora
        .download_url
        .as_deref()
        .map(str::trim)
        .filter(|s| !s.is_empty())
        .ok_or_else(|| "У этой LoRA нет прямой ссылки на скачивание.".to_string())?
        .to_string();

    let raw_filename = lora
        .filename
        .as_deref()
        .or(lora.local_filename.as_deref())
        .map(str::trim)
        .filter(|s| !s.is_empty())
        .map(str::to_string)
        .unwrap_or_else(|| {
            let safe_id = lora
                .civitai_version_id
                .map(|v| format!("civitai_lora_{v}.safetensors"))
                .unwrap_or_else(|| {
                    let slug: String = lora
                        .display_name
                        .chars()
                        .map(|c| if c.is_ascii_alphanumeric() { c } else { '_' })
                        .collect();
                    format!("{slug}.safetensors")
                });
            safe_id
        });

    let (category, base_model) =
        crate::civitai_prompts::family_to_local_category_and_base(&target_family);
    let item_id = lora
        .local_lora_id
        .clone()
        .filter(|s| !s.trim().is_empty())
        .unwrap_or_else(|| {
            if let Some(vid) = lora.civitai_version_id {
                format!("civitai_{vid}")
            } else {
                raw_filename
                    .trim_end_matches(".safetensors")
                    .to_ascii_lowercase()
            }
        });

    let card = crate::loras::LoraRegistryItem {
        id: item_id.clone(),
        name: lora.display_name.clone(),
        category: category.to_string(),
        group: "custom".to_string(),
        base_model: base_model.to_string(),
        filename: raw_filename.clone(),
        size_mb: lora.size_mb.unwrap_or(0.0),
        always_on: false,
        nsfw: false,
        default_weight: lora.weight.unwrap_or(0.7),
        recommended_range: [0.0, 1.2],
        trigger_words: lora.trigger_words.clone(),
        tags: vec!["civitai".to_string()],
        modes: Vec::new(),
        description: "Добавлена из библиотеки промптов Civitai.".to_string(),
        description_en: Some("Added from Civitai Prompt Library.".to_string()),
        manual_usage: String::new(),
        manual_usage_en: None,
        download_url: download_url.clone(),
        model_url: lora.model_url.clone().unwrap_or_default(),
        preview_url: lora.preview_url.clone(),
        is_installed: false,
        is_custom: true,
        preview_image: None,
    };

    // Register card first so downloader routes file to the right subfolder (qwen21_loras / moss_loras / video_loras / flux2_loras)
    crate::loras::save_or_update_lora_card(&workspace_path, card.clone())?;

    crate::downloader::download_single_lora(
        app,
        workspace_path.clone(),
        item_id.clone(),
        download_url,
        raw_filename.clone(),
        card.size_mb,
    )
    .await?;

    let mut installed_card = card;
    installed_card.is_installed = true;
    Ok(installed_card)
}

#[cfg(test)]
mod tdr_tests {
    use super::*;

    #[test]
    fn test_parse_reg_query_dword_tdr_delay() {
        let hex_60 = "\r\nHKEY_LOCAL_MACHINE\\SYSTEM\\CurrentControlSet\\Control\\GraphicsDrivers\r\n    TdrDelay    REG_DWORD    0x3c\r\n";
        assert_eq!(parse_reg_query_dword(hex_60, "TdrDelay"), Some(60));

        let hex_2 = "    TdrDelay    REG_DWORD    0x2\r\n";
        assert_eq!(parse_reg_query_dword(hex_2, "TdrDelay"), Some(2));

        let dec_60 = "    TdrDelay    REG_DWORD    60\r\n";
        assert_eq!(parse_reg_query_dword(dec_60, "TdrDelay"), Some(60));

        assert_eq!(parse_reg_query_dword("", "TdrDelay"), None);
        assert_eq!(
            parse_reg_query_dword("ERROR: The system was unable to find the specified registry key", "TdrDelay"),
            None
        );
    }

    #[test]
    fn build_charswap_segment_audio_filter_pads_to_whole_dur() {
        let af = build_charswap_segment_audio_filter(3.5, 3.625);
        assert!(af.contains("atrim=start=3.5000:duration=3.6250"), "got: {af}");
        assert!(af.contains("asetpts=PTS-STARTPTS"), "got: {af}");
        assert!(af.contains("apad=whole_dur=3.6250"), "got: {af}");
    }

    #[test]
    fn test_resolve_bible_asset_prompt_strategy_priority() {
        assert_eq!(
            resolve_bible_asset_prompt_strategy(
                Some("manual override"),
                "existing en",
                "русское описание",
                "Комната"
            ),
            BiblePromptStrategy::UseManual("manual override".to_string())
        );
        assert_eq!(
            resolve_bible_asset_prompt_strategy(
                None,
                "Concrete enclosed interior with warm overhead light.",
                "русское описание",
                "Комната"
            ),
            BiblePromptStrategy::UseManual(
                "Concrete enclosed interior with warm overhead light.".to_string()
            )
        );
        assert_eq!(
            resolve_bible_asset_prompt_strategy(None, "", "Тёмная комната", "Комната"),
            BiblePromptStrategy::RebuildFromRu("Тёмная комната".to_string())
        );
        assert_eq!(
            resolve_bible_asset_prompt_strategy(None, "Старый кириллический EN", "Новое описание", "Комната"),
            BiblePromptStrategy::RebuildFromRu("Новое описание".to_string())
        );
    }

    #[test]
    fn test_swap_first_frame_prompt_has_no_beard_or_pink_elephant_negations() {
        for is_face_only in [true, false] {
            for use_qwen21 in [true, false] {
                let p = build_swap_first_frame_prompt("", "", is_face_only, use_qwen21);
                let low = p.to_ascii_lowercase();
                for forbidden in ["beard", "stubble", "mustache", "no beard", "without ", "no facial hair"] {
                    assert!(
                        !low.contains(forbidden),
                        "forbidden term '{forbidden}' found in prompt: {p}"
                    );
                }
                if use_qwen21 {
                    assert!(p.contains("<image1>") && p.contains("<image2>"), "expected Qwen image tags: {p}");
                }
            }
        }
    }

    #[test]
    fn test_crop_charsheet_front_portrait_crops_3x2_and_skips_regular_portrait() {
        let tmp = std::env::temp_dir().join(format!("xaxix_cs_crop_test_{}", std::process::id()));
        let _ = std::fs::create_dir_all(&tmp);

        let sheet_path = tmp.join("XAXiX_Qwen21_CharacterSheet_00001_.png");
        let out_path = tmp.join("out_front.png");
        let mut sheet = image::RgbaImage::from_pixel(1536, 1024, image::Rgba([20, 40, 60, 255]));
        // Paint top-left cell distinct color so crop verification checks location
        for y in 0..512 {
            for x in 0..512 {
                sheet.put_pixel(x, y, image::Rgba([200, 120, 80, 255]));
            }
        }
        sheet.save(&sheet_path).unwrap();

        let did_crop = crop_charsheet_front_portrait(&sheet_path, &out_path).unwrap();
        assert!(did_crop, "should crop 3x2 CharacterSheet");
        let cropped = image::open(&out_path).unwrap();
        assert!((480..=505).contains(&cropped.width()), "unexpected width {}", cropped.width());
        assert!((480..=505).contains(&cropped.height()), "unexpected height {}", cropped.height());

        let regular_path = tmp.join("portrait.png");
        image::RgbaImage::from_pixel(1024, 1024, image::Rgba([100, 100, 100, 255]))
            .save(&regular_path)
            .unwrap();
        let regular_out = tmp.join("out_regular.png");
        assert!(!crop_charsheet_front_portrait(&regular_path, &regular_out).unwrap());
        assert!(!regular_out.exists());

        let _ = std::fs::remove_dir_all(&tmp);
    }

    #[test]
    fn test_amd_16gb_charswap_defaults_and_q5_priority() {
        let l16_amd = resolve_character_swap_limits(16.0, false);
        assert_eq!(l16_amd.default_megapixels, 0.4);
        let cands = resolve_character_swap_singularity_candidates(15.81, false);
        assert_eq!(cands[0], crate::workflows_video::UNET_SINGULARITY_V2_Q5_K_M);
    }

    #[test]
    fn test_legacy_pornmaster_flux2klein_engine_fallback_and_config_deser() {
        // legacy fallback checks
        assert_eq!(normalize_legacy_image_engine("PornMaster_Flux2Klein"), "flux2_klein_9b");
        assert_eq!(normalize_legacy_image_engine("pornmaster_v4"), "flux2_klein_9b");
        assert_eq!(normalize_legacy_image_engine("pornmaster"), "flux2_klein_9b");
        assert_eq!(normalize_legacy_image_engine("flux_pm"), "flux2_klein_9b");
        assert_eq!(normalize_legacy_image_engine("klein_pm"), "flux2_klein_9b");
        // MOSS PM must stay untouched
        assert_eq!(normalize_legacy_image_engine("moss_mix"), "moss_mix");
        assert_eq!(normalize_legacy_image_engine("PornMaster_Moss_MIX_V2"), "PornMaster_Moss_MIX_V2");

        // Old HardwarePreset JSON with removed pornmaster_unet deserializes cleanly
        let old_preset_json = r#"{
            "id": "nvidia_rtx50_16gb",
            "name": "RTX 50",
            "backend": "CUDA",
            "pornmaster_unet": "PornMaster_Flux2Klein_v4_Turbo_Q8_0.gguf",
            "minimax_h3_quant": "Q5",
            "minimax_h3_text_encoder": "NVFP4",
            "comfy_args": [],
            "description": "test"
        }"#;
        let parsed_preset: crate::hardware::HardwarePreset = serde_json::from_str(old_preset_json).unwrap();
        assert_eq!(parsed_preset.flux2_unet, "flux-2-klein-9b-Q8_0.gguf");

        // Old DirectorProject JSON with legacy bible_image_engine deserializes cleanly
        let old_proj_json = r#"{
            "id": "p1",
            "title": "Test",
            "aspect_ratio": "16:9",
            "created_at": "2026-01-01T00:00:00Z",
            "updated_at": "2026-01-01T00:00:00Z",
            "bible_image_engine": "PornMaster_Flux2Klein"
        }"#;
        let parsed_proj: crate::director::DirectorProject = serde_json::from_str(old_proj_json).unwrap();
        assert_eq!(
            normalize_legacy_image_engine(parsed_proj.bible_image_engine.as_deref().unwrap()),
            "flux2_klein_9b"
        );
    }
}
