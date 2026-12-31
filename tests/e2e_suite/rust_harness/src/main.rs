use std::io::{self, Write};
use std::path::Path;

use base64::Engine as _;
use serde_json::{json, Value};
use tokio::io::{AsyncReadExt, AsyncWriteExt};
use tokio::net::{TcpListener, TcpStream};

use xaxix_studio_lib::character_sheet::{
    build_character_sheet_workflow, compile_character_sheet, CharacterSheetParams,
};
use xaxix_studio_lib::comfy_client::ComfyClient;
use xaxix_studio_lib::commands::{ImageGenerateRequest, ImageGenerationMode, VideoGenerateRequest};
use xaxix_studio_lib::director::{
    assemble_director_video, create_director_project, delete_director_project,
    get_director_project, list_director_projects, save_director_project, DirectorProject,
    DirectorScene, DirectorTake,
};
use xaxix_studio_lib::downloader::{
    check_components_status, check_director_module_status, initialize_workspace,
    load_workspace_config, save_workspace_config,
};
use xaxix_studio_lib::gallery::{
    delete_asset, extract_last_frame, import_asset, list_assets, toggle_favorite, AssetFilter,
};
use xaxix_studio_lib::hardware;
use xaxix_studio_lib::loras::{
    delete_lora_file, get_loras_registry_with_status, save_or_update_lora_card, scan_loras_folder,
    LoraRegistryItem,
};
use xaxix_studio_lib::process_manager::{JobObjectGuard, CREATE_NO_WINDOW};
use xaxix_studio_lib::prompt_agent::{
    execute_enhance_prompt, split_director_script, EnhancePromptRequest,
};
use xaxix_studio_lib::workflows_director::build_director_scene_workflow;
use xaxix_studio_lib::workflows_image::{
    build_inpaint_workflow, build_ref2img_workflow, build_txt2img_workflow, CommonGenParams,
    InpaintParams, Ref2ImgParams, Txt2ImgParams, DEFAULT_UNET_SAFESET,
};
use xaxix_studio_lib::workflows_video::{
    build_fl2va_workflow, build_i2v_workflow, build_ref2va_workflow, build_t2v_workflow,
    resolve_video_hardware_config, CommonVideoParams, VideoGenerationMode,
};

fn capabilities_json() -> Value {
    json!({
        "has_explain_failure": cfg!(has_explain_failure),
        "has_mmproj_images": cfg!(has_mmproj_images),
        "has_skills_module": cfg!(has_skills_module),
        "has_plist": cfg!(has_plist),
        "has_characters_module": cfg!(has_characters_module),
        "has_sheetsage2": cfg!(has_sheetsage2),
        "has_music_analysis_split": cfg!(has_music_analysis_split),
        // Aliases matching SCOPE.md naming
        "has_m1_explain_failure": cfg!(has_explain_failure),
        "has_m2_mmproj_images": cfg!(has_mmproj_images),
        "has_m3_skills": cfg!(has_skills_module),
        "has_m4_plist": cfg!(has_plist),
        "has_m4_characters": cfg!(has_characters_module),
        "has_m5_sheetsage2": cfg!(has_sheetsage2),
    })
}

fn ok_resp(result: Value) -> Value {
    json!({ "ok": true, "result": result })
}

fn err_resp(err: impl Into<String>) -> Value {
    json!({ "ok": false, "unimplemented": false, "error": err.into() })
}

fn unimpl_resp(feature: &str) -> Value {
    json!({
        "ok": false,
        "unimplemented": true,
        "error": format!("Unimplemented: {feature}")
    })
}

fn get_arg<'a>(args: &'a Value, snake: &str, camel: &str) -> Option<&'a Value> {
    args.get(snake).or_else(|| args.get(camel))
}

fn req_str(args: &Value, snake: &str, camel: &str) -> Result<String, String> {
    get_arg(args, snake, camel)
        .and_then(|v| v.as_str())
        .map(|s| s.to_string())
        .ok_or_else(|| format!("Missing string argument '{snake}' / '{camel}'"))
}

fn opt_str(args: &Value, snake: &str, camel: &str) -> Option<String> {
    get_arg(args, snake, camel)
        .and_then(|v| v.as_str())
        .map(|s| s.to_string())
}

fn opt_u32(args: &Value, snake: &str, camel: &str) -> Option<u32> {
    get_arg(args, snake, camel)
        .and_then(|v| v.as_u64())
        .map(|n| n as u32)
}

fn opt_u16(args: &Value, snake: &str, camel: &str) -> Option<u16> {
    get_arg(args, snake, camel)
        .and_then(|v| v.as_u64())
        .map(|n| n as u16)
}

fn normalize_enhance_request(args: &Value) -> Result<EnhancePromptRequest, String> {
    // Support both `{ request: { ... } }` (src/utils/tauri.ts) and flat camelCase/snake_case fields
    let src = args.get("request").unwrap_or(args);
    let mut obj = src.as_object().cloned().unwrap_or_default();

    let copy_alias = |map: &mut serde_json::Map<String, Value>, camel: &str, snake: &str| {
        if !map.contains_key(snake) {
            if let Some(v) = map.get(camel).cloned() {
                map.insert(snake.to_string(), v);
            } else if let Some(v) = args.get(camel).or_else(|| args.get(snake)).cloned() {
                map.insert(snake.to_string(), v);
            }
        }
    };

    copy_alias(&mut obj, "skillId", "skill_id");
    copy_alias(&mut obj, "loraMode", "lora_mode");
    copy_alias(&mut obj, "manualLoras", "manual_loras");
    copy_alias(&mut obj, "workspacePath", "workspace_path");
    copy_alias(&mut obj, "sceneCount", "scene_count");

    for key in ["prompt", "category", "tab", "images", "mode"] {
        if !obj.contains_key(key) {
            if let Some(v) = args.get(key).cloned() {
                obj.insert(key.to_string(), v);
            }
        }
    }
    if !obj.contains_key("prompt") {
        obj.insert("prompt".to_string(), Value::String(String::new()));
    }

    serde_json::from_value::<EnhancePromptRequest>(Value::Object(obj))
        .map_err(|e| format!("Invalid EnhancePromptRequest: {e}"))
}

fn build_image_graph_from_args(args: &Value) -> Result<Value, String> {
    let raw_req = args.get("req").unwrap_or(args);
    let mut obj = raw_req.as_object().cloned().unwrap_or_default();
    if !obj.contains_key("workspace_path") {
        obj.insert(
            "workspace_path".to_string(),
            Value::String(opt_str(raw_req, "workspace_path", "workspacePath").unwrap_or_default()),
        );
    }
    if !obj.contains_key("mode") {
        obj.insert("mode".to_string(), Value::String("txt2img".to_string()));
    }
    if !obj.contains_key("prompt") {
        obj.insert("prompt".to_string(), Value::String(String::new()));
    }

    let req: ImageGenerateRequest = serde_json::from_value(Value::Object(obj))
        .map_err(|e| format!("Invalid ImageGenerateRequest: {e}"))?;

    let resolved_seed = req.seed.unwrap_or(42);
    let resolved_model = req
        .model_filename
        .filter(|m| !m.trim().is_empty())
        .unwrap_or_else(|| DEFAULT_UNET_SAFESET.to_string());

    let common = CommonGenParams {
        prompt: req.prompt.clone(),
        negative_prompt: req.negative_prompt.clone(),
        width: req.width,
        height: req.height,
        steps: req.steps,
        cfg: req.cfg,
        sampler: req.sampler.clone(),
        scheduler: req.scheduler.clone(),
        seed: resolved_seed,
        hires_fix: req.hires_fix,
        selected_loras: req.selected_loras.clone(),
        model_filename: resolved_model,
    };

    let graph = match req.mode {
        ImageGenerationMode::Txt2img => build_txt2img_workflow(&Txt2ImgParams { common }),
        ImageGenerationMode::Ref2img => build_ref2img_workflow(&Ref2ImgParams {
            common,
            reference_images: req.reference_images.clone(),
            denoise: req.denoise.unwrap_or(0.70),
        }),
        ImageGenerationMode::Inpaint => build_inpaint_workflow(&InpaintParams {
            common,
            original_image: req.original_image.clone().unwrap_or_default(),
            mask_image: req.mask_image.clone(),
            denoise: req.denoise.unwrap_or(0.75),
        }),
        ImageGenerationMode::CharacterSheet => {
            if let Some(ref cs_params) = req.character_sheet_params {
                build_character_sheet_workflow(cs_params, Some(common))
            } else {
                build_txt2img_workflow(&Txt2ImgParams { common })
            }
        }
    };

    Ok(graph)
}

fn build_video_graph_from_args(args: &Value) -> Result<Value, String> {
    let raw_req = args.get("req").unwrap_or(args);
    let mut obj = raw_req.as_object().cloned().unwrap_or_default();
    if !obj.contains_key("workspace_path") {
        obj.insert(
            "workspace_path".to_string(),
            Value::String(opt_str(raw_req, "workspace_path", "workspacePath").unwrap_or_default()),
        );
    }
    if !obj.contains_key("mode") {
        obj.insert("mode".to_string(), Value::String("t2v".to_string()));
    }
    if !obj.contains_key("prompt") {
        obj.insert("prompt".to_string(), Value::String(String::new()));
    }

    let req: VideoGenerateRequest = serde_json::from_value(Value::Object(obj))
        .map_err(|e| format!("Invalid VideoGenerateRequest: {e}"))?;

    let specs = hardware::detect_hardware();
    let vram_gb = raw_req
        .get("vram_gb")
        .and_then(|v| v.as_f64())
        .unwrap_or(specs.gpu.vram_gb);
    let is_nvidia = raw_req
        .get("is_nvidia")
        .and_then(|v| v.as_bool())
        .unwrap_or(specs.gpu.is_nvidia);
    let is_rtx50 = raw_req
        .get("is_rtx50")
        .and_then(|v| v.as_bool())
        .unwrap_or(specs.gpu.supports_nvfp4 || specs.gpu.name.to_lowercase().contains("rtx 50"));

    let hw_config = resolve_video_hardware_config(vram_gb, is_nvidia, is_rtx50);
    let resolved_seed = req.seed.unwrap_or(42);

    let params = CommonVideoParams {
        prompt: req.prompt.clone(),
        prompt_ru: req.prompt_ru.clone(),
        negative_prompt: req.negative_prompt.clone(),
        width: req.width,
        height: req.height,
        duration_seconds: req.duration_seconds,
        fps: req.fps,
        steps: req.steps,
        cfg: req.cfg,
        sampler: req.sampler.clone(),
        scheduler: req.scheduler.clone(),
        seed: resolved_seed,
        enable_upscaler: req.enable_upscaler,
        enable_audio: req.enable_audio,
        selected_loras: req.selected_loras.clone(),
        model_filename: hw_config.unet_filename.clone(),
    };

    let graph = match req.mode {
        VideoGenerationMode::T2v => build_t2v_workflow(&params, &hw_config),
        VideoGenerationMode::I2v => {
            let first = req.first_frame.as_deref().unwrap_or_default();
            build_i2v_workflow(&params, &hw_config, first)
        }
        VideoGenerationMode::Fl2va => {
            let first = req.first_frame.as_deref().unwrap_or_default();
            let last = req.last_frame.as_deref().unwrap_or_default();
            build_fl2va_workflow(&params, &hw_config, first, last)
        }
        VideoGenerationMode::Ref2va => build_ref2va_workflow(
            &params,
            &hw_config,
            &req.reference_images,
            req.reference_audio.as_deref(),
        ),
    };

    Ok(graph)
}

async fn dispatch_command(cmd: &str, args: Value) -> Value {
    match cmd {
        // Hardware & workspace
        "get_system_specs" => {
            let specs = hardware::detect_hardware();
            match serde_json::to_value(specs) {
                Ok(v) => ok_resp(v),
                Err(e) => err_resp(e.to_string()),
            }
        }
        "get_recommended_workspace" => {
            let specs = hardware::detect_hardware();
            ok_resp(Value::String(specs.recommended_path))
        }
        "get_workspace_config" => {
            let ws = match req_str(&args, "workspace_path", "workspacePath") {
                Ok(v) => v,
                Err(e) => return err_resp(e),
            };
            match load_workspace_config(&ws) {
                Ok(cfg) => ok_resp(serde_json::to_value(cfg).unwrap_or(Value::Null)),
                Err(e) => err_resp(e),
            }
        }
        "initialize_workspace" => {
            let ws = match req_str(&args, "workspace_path", "workspacePath") {
                Ok(v) => v,
                Err(e) => return err_resp(e),
            };
            let specs = hardware::detect_hardware();
            match initialize_workspace(&ws, &specs.preset.id) {
                Ok(cfg) => ok_resp(serde_json::to_value(cfg).unwrap_or(Value::Null)),
                Err(e) => err_resp(e),
            }
        }
        "get_components_status" => {
            let ws = match req_str(&args, "workspace_path", "workspacePath") {
                Ok(v) => v,
                Err(e) => return err_resp(e),
            };
            let specs = hardware::detect_hardware();
            let items = check_components_status(&ws, &specs.preset);
            ok_resp(serde_json::to_value(items).unwrap_or(Value::Null))
        }
        "save_civitai_key" => {
            let ws = match req_str(&args, "workspace_path", "workspacePath") {
                Ok(v) => v,
                Err(e) => return err_resp(e),
            };
            let key = opt_str(&args, "civitai_api_key", "civitaiApiKey").unwrap_or_default();
            match load_workspace_config(&ws) {
                Ok(mut cfg) => {
                    cfg.civitai_api_key = if key.trim().is_empty() {
                        None
                    } else {
                        Some(key.trim().to_string())
                    };
                    match save_workspace_config(&cfg) {
                        Ok(()) => ok_resp(Value::Null),
                        Err(e) => err_resp(e),
                    }
                }
                Err(e) => err_resp(e),
            }
        }

        // Prompt & LoRAs
        "enhance_prompt" => {
            let req = match normalize_enhance_request(&args) {
                Ok(r) => r,
                Err(e) => return err_resp(e),
            };
            match execute_enhance_prompt(req).await {
                Ok(res) => ok_resp(serde_json::to_value(res).unwrap_or(Value::Null)),
                Err(e) => err_resp(e),
            }
        }
        "get_loras_registry" => {
            let ws = match req_str(&args, "workspace_path", "workspacePath") {
                Ok(v) => v,
                Err(e) => return err_resp(e),
            };
            match get_loras_registry_with_status(&ws) {
                Ok(res) => ok_resp(serde_json::to_value(res).unwrap_or(Value::Null)),
                Err(e) => err_resp(e),
            }
        }
        "scan_loras_folder" => {
            let ws = match req_str(&args, "workspace_path", "workspacePath") {
                Ok(v) => v,
                Err(e) => return err_resp(e),
            };
            match scan_loras_folder(&ws) {
                Ok(files) => ok_resp(serde_json::to_value(files).unwrap_or(Value::Null)),
                Err(e) => err_resp(e),
            }
        }
        "save_lora_card" => {
            let ws = match req_str(&args, "workspace_path", "workspacePath") {
                Ok(v) => v,
                Err(e) => return err_resp(e),
            };
            let item_val = match args.get("item") {
                Some(v) => v.clone(),
                None => return err_resp("Missing 'item' argument"),
            };
            let item: LoraRegistryItem = match serde_json::from_value(item_val) {
                Ok(i) => i,
                Err(e) => return err_resp(format!("Invalid LoraRegistryItem: {e}")),
            };
            match save_or_update_lora_card(&ws, item) {
                Ok(()) => ok_resp(Value::Null),
                Err(e) => err_resp(e),
            }
        }
        "delete_lora_file" => {
            let ws = match req_str(&args, "workspace_path", "workspacePath") {
                Ok(v) => v,
                Err(e) => return err_resp(e),
            };
            let filename = match req_str(&args, "filename", "filename") {
                Ok(v) => v,
                Err(e) => return err_resp(e),
            };
            match delete_lora_file(&ws, &filename) {
                Ok(()) => ok_resp(Value::Null),
                Err(e) => err_resp(e),
            }
        }

        // Workflows & ComfyClient
        "build_image_workflow" | "generate_image_graph" => match build_image_graph_from_args(&args) {
            Ok(graph) => ok_resp(graph),
            Err(e) => err_resp(e),
        },
        "build_video_workflow" | "generate_video_graph" => match build_video_graph_from_args(&args) {
            Ok(graph) => ok_resp(graph),
            Err(e) => err_resp(e),
        },
        "compile_character_sheet" => {
            let p_val = args.get("params").unwrap_or(&args).clone();
            let params: CharacterSheetParams = match serde_json::from_value(p_val) {
                Ok(p) => p,
                Err(e) => return err_resp(format!("Invalid CharacterSheetParams: {e}")),
            };
            let spec = compile_character_sheet(&params);
            ok_resp(serde_json::to_value(spec).unwrap_or(Value::Null))
        }
        "build_character_sheet_workflow" => {
            let p_val = args.get("params").unwrap_or(&args).clone();
            let params: CharacterSheetParams = match serde_json::from_value(p_val) {
                Ok(p) => p,
                Err(e) => return err_resp(format!("Invalid CharacterSheetParams: {e}")),
            };
            let common: Option<CommonGenParams> = args
                .get("common")
                .and_then(|v| serde_json::from_value(v.clone()).ok());
            ok_resp(build_character_sheet_workflow(&params, common))
        }
        "comfy_submit_test" => {
            let base_url = match req_str(&args, "base_url", "baseUrl") {
                Ok(v) => v,
                Err(e) => return err_resp(e),
            };
            let graph = match args.get("graph") {
                Some(g) => g.clone(),
                None => return err_resp("Missing 'graph' argument"),
            };
            let client_id = opt_str(&args, "client_id", "clientId")
                .unwrap_or_else(|| uuid::Uuid::new_v4().to_string());
            let client = ComfyClient::new(Some(&base_url));
            let available = client.is_server_available().await;
            if !available {
                return err_resp(format!("ComfyUI server not available at {base_url}"));
            }

            let mut upload_res = Value::Null;
            if let Some(fname) = opt_str(&args, "upload_filename", "uploadFilename") {
                let b64 = opt_str(&args, "upload_bytes_base64", "uploadBytesBase64")
                    .unwrap_or_default();
                let bytes = match base64::engine::general_purpose::STANDARD.decode(b64.as_bytes()) {
                    Ok(b) => b,
                    Err(e) => return err_resp(format!("Invalid upload base64: {e}")),
                };
                match client.upload_image(&fname, bytes, Some("image/png"), None).await {
                    Ok(u) => upload_res = serde_json::to_value(u).unwrap_or(Value::Null),
                    Err(e) => return err_resp(e),
                }
            }

            match client.queue_prompt(&client_id, graph).await {
                Ok(res) => ok_resp(json!({
                    "available": available,
                    "upload": upload_res,
                    "prompt": res,
                })),
                Err(e) => err_resp(e),
            }
        }

        // Gallery & Media
        "list_library_assets" => {
            let ws = match req_str(&args, "workspace_path", "workspacePath") {
                Ok(v) => v,
                Err(e) => return err_resp(e),
            };
            let filter: Option<AssetFilter> = args
                .get("filter")
                .and_then(|v| serde_json::from_value(v.clone()).ok());
            match list_assets(Path::new(&ws), filter) {
                Ok(assets) => ok_resp(serde_json::to_value(assets).unwrap_or(Value::Null)),
                Err(e) => err_resp(e),
            }
        }
        "import_library_asset" => {
            let ws = match req_str(&args, "workspace_path", "workspacePath") {
                Ok(v) => v,
                Err(e) => return err_resp(e),
            };
            let src = match req_str(&args, "source_path", "sourcePath") {
                Ok(v) => v,
                Err(e) => return err_resp(e),
            };
            match import_asset(Path::new(&ws), &src) {
                Ok(rec) => ok_resp(serde_json::to_value(rec).unwrap_or(Value::Null)),
                Err(e) => err_resp(e),
            }
        }
        "toggle_favorite_asset" => {
            let ws = match req_str(&args, "workspace_path", "workspacePath") {
                Ok(v) => v,
                Err(e) => return err_resp(e),
            };
            let id = match req_str(&args, "id", "id") {
                Ok(v) => v,
                Err(e) => return err_resp(e),
            };
            match toggle_favorite(Path::new(&ws), &id) {
                Ok(fav) => ok_resp(Value::Bool(fav)),
                Err(e) => err_resp(e),
            }
        }
        "delete_library_asset" => {
            let ws = match req_str(&args, "workspace_path", "workspacePath") {
                Ok(v) => v,
                Err(e) => return err_resp(e),
            };
            let id = match req_str(&args, "id", "id") {
                Ok(v) => v,
                Err(e) => return err_resp(e),
            };
            match delete_asset(Path::new(&ws), &id) {
                Ok(()) => ok_resp(Value::Null),
                Err(e) => err_resp(e),
            }
        }
        "extract_last_frame" => {
            let ws = match req_str(&args, "workspace_path", "workspacePath") {
                Ok(v) => v,
                Err(e) => return err_resp(e),
            };
            let video_path = match req_str(&args, "video_path", "videoPath") {
                Ok(v) => v,
                Err(e) => return err_resp(e),
            };
            match extract_last_frame(Path::new(&ws), &video_path) {
                Ok(rec) => ok_resp(serde_json::to_value(rec).unwrap_or(Value::Null)),
                Err(e) => err_resp(e),
            }
        }

        // Director
        "get_director_module_status" => {
            let ws = match req_str(&args, "workspace_path", "workspacePath") {
                Ok(v) => v,
                Err(e) => return err_resp(e),
            };
            let status = check_director_module_status(&ws);
            ok_resp(serde_json::to_value(status).unwrap_or(Value::Null))
        }
        "list_director_projects" => {
            let ws = match req_str(&args, "workspace_path", "workspacePath") {
                Ok(v) => v,
                Err(e) => return err_resp(e),
            };
            match list_director_projects(&ws) {
                Ok(p) => ok_resp(serde_json::to_value(p).unwrap_or(Value::Null)),
                Err(e) => err_resp(e),
            }
        }
        "get_director_project" => {
            let ws = match req_str(&args, "workspace_path", "workspacePath") {
                Ok(v) => v,
                Err(e) => return err_resp(e),
            };
            let pid = match req_str(&args, "project_id", "projectId") {
                Ok(v) => v,
                Err(e) => return err_resp(e),
            };
            match get_director_project(&ws, &pid) {
                Ok(p) => ok_resp(serde_json::to_value(p).unwrap_or(Value::Null)),
                Err(e) => err_resp(e),
            }
        }
        "create_director_project" => {
            let ws = match req_str(&args, "workspace_path", "workspacePath") {
                Ok(v) => v,
                Err(e) => return err_resp(e),
            };
            let title = opt_str(&args, "title", "title").unwrap_or_else(|| "Новый проект".to_string());
            let aspect = opt_str(&args, "aspect_ratio", "aspectRatio");
            match create_director_project(&ws, &title, aspect.as_deref()) {
                Ok(p) => ok_resp(serde_json::to_value(p).unwrap_or(Value::Null)),
                Err(e) => err_resp(e),
            }
        }
        "save_director_project" => {
            let ws = match req_str(&args, "workspace_path", "workspacePath") {
                Ok(v) => v,
                Err(e) => return err_resp(e),
            };
            let proj_val = match args.get("project") {
                Some(v) => v.clone(),
                None => return err_resp("Missing 'project' argument"),
            };
            let project: DirectorProject = match serde_json::from_value(proj_val) {
                Ok(p) => p,
                Err(e) => return err_resp(format!("Invalid DirectorProject: {e}")),
            };
            match save_director_project(&ws, project) {
                Ok(p) => ok_resp(serde_json::to_value(p).unwrap_or(Value::Null)),
                Err(e) => err_resp(e),
            }
        }
        "delete_director_project" => {
            let ws = match req_str(&args, "workspace_path", "workspacePath") {
                Ok(v) => v,
                Err(e) => return err_resp(e),
            };
            let pid = match req_str(&args, "project_id", "projectId") {
                Ok(v) => v,
                Err(e) => return err_resp(e),
            };
            match delete_director_project(&ws, &pid) {
                Ok(()) => ok_resp(Value::Null),
                Err(e) => err_resp(e),
            }
        }
        "director_split_script" => dispatch_split_script(&args).await,
        "build_director_workflow" => {
            let proj_val = match args.get("project") {
                Some(v) => v.clone(),
                None => return err_resp("Missing 'project' argument"),
            };
            let scene_val = match args.get("scene") {
                Some(v) => v.clone(),
                None => return err_resp("Missing 'scene' argument"),
            };
            let project: DirectorProject = match serde_json::from_value(proj_val) {
                Ok(p) => p,
                Err(e) => return err_resp(format!("Invalid DirectorProject: {e}")),
            };
            let scene: DirectorScene = match serde_json::from_value(scene_val) {
                Ok(s) => s,
                Err(e) => return err_resp(format!("Invalid DirectorScene: {e}")),
            };
            let prev_take: Option<DirectorTake> = get_arg(&args, "previous_take", "previousTake")
                .and_then(|v| serde_json::from_value(v.clone()).ok());
            let specs = hardware::detect_hardware();
            let vram_gb = args
                .get("vram_gb")
                .and_then(|v| v.as_f64())
                .unwrap_or(specs.gpu.vram_gb);
            let is_nvidia = args
                .get("is_nvidia")
                .and_then(|v| v.as_bool())
                .unwrap_or(specs.gpu.is_nvidia);
            let is_rtx50 = args
                .get("is_rtx50")
                .and_then(|v| v.as_bool())
                .unwrap_or(specs.gpu.supports_nvfp4);
            let hw = resolve_video_hardware_config(vram_gb, is_nvidia, is_rtx50);
            let graph = build_director_scene_workflow(&project, &scene, prev_take.as_ref(), &hw);
            ok_resp(graph)
        }
        "assemble_director_video" => {
            let ws = match req_str(&args, "workspace_path", "workspacePath") {
                Ok(v) => v,
                Err(e) => return err_resp(e),
            };
            let pid = match req_str(&args, "project_id", "projectId") {
                Ok(v) => v,
                Err(e) => return err_resp(e),
            };
            match assemble_director_video(&ws, &pid) {
                Ok(out) => ok_resp(Value::String(out)),
                Err(e) => err_resp(e),
            }
        }

        // M1-M5 adaptive endpoints
        "explain_llama_failure" => dispatch_explain_failure(&args),
        "list_ai_skills" | "set_ai_skill_mode" | "import_ai_skill" | "delete_ai_skill" => {
            dispatch_skills_cmd(cmd, &args)
        }
        "list_characters" | "save_character" | "delete_character" => {
            dispatch_characters_cmd(cmd, &args)
        }
        "analyze_director_audio" => dispatch_analyze_director_audio(&args),

        // Opaque-box process/policy probes
        "probe_no_console_policy" => {
            let guard = JobObjectGuard::new();
            drop(guard);
            ok_resp(json!({
                "create_no_window_flag": CREATE_NO_WINDOW,
                "create_no_window_is_0x08000000": CREATE_NO_WINDOW == 0x0800_0000,
                "job_object_initialized": true
            }))
        }
        "get_llama_config_info" => {
            let ws = opt_str(&args, "workspace_path", "workspacePath").unwrap_or_default();
            let cfg = if !ws.is_empty() {
                load_workspace_config(&ws).ok()
            } else {
                None
            };
            let mmproj_path = if !ws.is_empty() {
                let llm_dir = Path::new(&ws).join("models").join("llm");
                let candidates = [
                    "mmproj-F16.gguf",
                    "mmproj-BF16.gguf",
                    "mmproj-gemma-4-E4B-F16.gguf",
                    "mmproj-model-f16.gguf",
                ];
                candidates
                    .iter()
                    .map(|c| llm_dir.join(c))
                    .find(|p| p.exists())
                    .map(|p| p.to_string_lossy().to_string())
            } else {
                None
            };
            ok_resp(json!({
                "workspace_path": ws,
                "llama_port": cfg.as_ref().map(|c| c.llama_port).unwrap_or(8189),
                "mmproj_found": mmproj_path.is_some(),
                "mmproj_path": mmproj_path,
                "capabilities": capabilities_json(),
            }))
        }

        other => err_resp(format!("Unknown rust_harness command: {other}")),
    }
}

#[cfg(has_explain_failure)]
fn dispatch_explain_failure(args: &Value) -> Value {
    let lines: Vec<String> = get_arg(args, "stderr_lines", "stderrLines")
        .and_then(|v| serde_json::from_value(v.clone()).ok())
        .unwrap_or_default();
    let exit_code: Option<i32> = get_arg(args, "exit_code", "exitCode")
        .and_then(|v| v.as_i64())
        .map(|n| n as i32);
    let port: u16 = opt_u16(args, "port", "port").unwrap_or(8189);
    let msg = xaxix_studio_lib::llama::explain_failure(&lines, exit_code, port);
    ok_resp(Value::String(msg))
}

#[cfg(not(has_explain_failure))]
fn dispatch_explain_failure(_args: &Value) -> Value {
    unimpl_resp("M1 llama::explain_failure")
}

#[cfg(has_music_analysis_split)]
async fn dispatch_split_script(args: &Value) -> Value {
    let ws = opt_str(args, "workspace_path", "workspacePath").unwrap_or_default();
    let idea = opt_str(args, "idea", "idea").unwrap_or_default();
    let scene_count = opt_u32(args, "scene_count", "sceneCount");
    let style = opt_str(args, "style", "style");
    let music_duration_sec = opt_u32(args, "music_duration_sec", "musicDurationSec");
    let music_analysis = get_arg(args, "music_analysis", "musicAnalysis")
        .and_then(|v| serde_json::from_value(v.clone()).ok());
    match split_director_script(
        &ws,
        &idea,
        scene_count,
        style.as_deref(),
        music_duration_sec,
        music_analysis,
    )
    .await
    {
        Ok(scenes) => ok_resp(serde_json::to_value(scenes).unwrap_or(Value::Null)),
        Err(e) => err_resp(e),
    }
}

#[cfg(not(has_music_analysis_split))]
async fn dispatch_split_script(args: &Value) -> Value {
    let ws = opt_str(args, "workspace_path", "workspacePath").unwrap_or_default();
    let idea = opt_str(args, "idea", "idea").unwrap_or_default();
    let scene_count = opt_u32(args, "scene_count", "sceneCount");
    let style = opt_str(args, "style", "style");
    let music_duration_sec = opt_u32(args, "music_duration_sec", "musicDurationSec");
    match split_director_script(&ws, &idea, scene_count, style.as_deref(), music_duration_sec).await
    {
        Ok(scenes) => ok_resp(serde_json::to_value(scenes).unwrap_or(Value::Null)),
        Err(e) => err_resp(e),
    }
}

#[cfg(has_skills_module)]
fn dispatch_skills_cmd(cmd: &str, args: &Value) -> Value {
    use xaxix_studio_lib::prompt_agent::{
        delete_ai_skill, import_ai_skill, list_ai_skills, set_ai_skill_mode,
    };
    let ws = match req_str(args, "workspace_path", "workspacePath") {
        Ok(v) => v,
        Err(e) => return err_resp(e),
    };
    match cmd {
        "list_ai_skills" => match list_ai_skills(&ws) {
            Ok(list) => ok_resp(serde_json::to_value(list).unwrap_or(Value::Null)),
            Err(e) => err_resp(e),
        },
        "set_ai_skill_mode" => {
            let skill_id = match req_str(args, "skill_id", "skillId") {
                Ok(v) => v,
                Err(e) => return err_resp(e),
            };
            let mode = match req_str(args, "mode", "mode") {
                Ok(v) => v,
                Err(e) => return err_resp(e),
            };
            match set_ai_skill_mode(&ws, &skill_id, &mode) {
                Ok(res) => ok_resp(serde_json::to_value(res).unwrap_or(Value::Null)),
                Err(e) => err_resp(e),
            }
        }
        "import_ai_skill" => {
            let source_path = match req_str(args, "source_path", "sourcePath") {
                Ok(v) => v,
                Err(e) => return err_resp(e),
            };
            match import_ai_skill(&ws, &source_path) {
                Ok(res) => ok_resp(serde_json::to_value(res).unwrap_or(Value::Null)),
                Err(e) => err_resp(e),
            }
        }
        "delete_ai_skill" => {
            let skill_id = match req_str(args, "skill_id", "skillId") {
                Ok(v) => v,
                Err(e) => return err_resp(e),
            };
            match delete_ai_skill(&ws, &skill_id) {
                Ok(()) => ok_resp(Value::Null),
                Err(e) => err_resp(e),
            }
        }
        _ => unimpl_resp(cmd),
    }
}

#[cfg(not(has_skills_module))]
fn dispatch_skills_cmd(cmd: &str, _args: &Value) -> Value {
    unimpl_resp(&format!("M3 skills::{cmd}"))
}

#[cfg(has_characters_module)]
fn dispatch_characters_cmd(cmd: &str, args: &Value) -> Value {
    use xaxix_studio_lib::characters::{
        delete_character, list_characters, save_character, CharacterCard,
    };
    let ws = match req_str(args, "workspace_path", "workspacePath") {
        Ok(v) => v,
        Err(e) => return err_resp(e),
    };
    match cmd {
        "list_characters" => match list_characters(&ws) {
            Ok(list) => ok_resp(serde_json::to_value(list).unwrap_or(Value::Null)),
            Err(e) => err_resp(e),
        },
        "save_character" => {
            let card_val = args
                .get("character")
                .or_else(|| args.get("card"))
                .unwrap_or(args)
                .clone();
            let card: CharacterCard = match serde_json::from_value(card_val) {
                Ok(c) => c,
                Err(e) => return err_resp(format!("Invalid CharacterCard: {e}")),
            };
            match save_character(&ws, card) {
                Ok(saved) => ok_resp(serde_json::to_value(saved).unwrap_or(Value::Null)),
                Err(e) => err_resp(e),
            }
        }
        "delete_character" => {
            let id = match req_str(args, "id", "characterId") {
                Ok(v) => v,
                Err(e) => return err_resp(e),
            };
            match delete_character(&ws, &id) {
                Ok(()) => ok_resp(Value::Null),
                Err(e) => err_resp(e),
            }
        }
        _ => unimpl_resp(cmd),
    }
}

#[cfg(not(has_characters_module))]
fn dispatch_characters_cmd(cmd: &str, _args: &Value) -> Value {
    unimpl_resp(&format!("M4 characters::{cmd}"))
}

#[cfg(has_sheetsage2)]
fn dispatch_analyze_director_audio(args: &Value) -> Value {
    let ws = match req_str(args, "workspace_path", "workspacePath") {
        Ok(v) => v,
        Err(e) => return err_resp(e),
    };
    let audio_path = match req_str(args, "audio_path", "audioPath") {
        Ok(v) => v,
        Err(e) => return err_resp(e),
    };
    match xaxix_studio_lib::director::analyze_director_audio(&ws, &audio_path) {
        Ok(analysis) => ok_resp(serde_json::to_value(analysis).unwrap_or(Value::Null)),
        Err(e) => err_resp(e),
    }
}

#[cfg(not(has_sheetsage2))]
fn dispatch_analyze_director_audio(_args: &Value) -> Value {
    unimpl_resp("M5 director::analyze_director_audio")
}

async fn write_http_response(
    stream: &mut TcpStream,
    status_line: &str,
    body_json: &Value,
    keep_alive: bool,
) -> io::Result<()> {
    let body_bytes = serde_json::to_vec(body_json).unwrap_or_else(|_| b"{}".to_vec());
    let conn = if keep_alive { "keep-alive" } else { "close" };
    let header = format!(
        "HTTP/1.1 {status_line}\r\nContent-Type: application/json; charset=utf-8\r\nContent-Length: {}\r\nAccess-Control-Allow-Origin: *\r\nConnection: {conn}\r\n\r\n",
        body_bytes.len()
    );
    stream.write_all(header.as_bytes()).await?;
    stream.write_all(&body_bytes).await?;
    stream.flush().await
}

async fn handle_connection(mut stream: TcpStream) {
    let mut buf = Vec::with_capacity(4096);
    let mut tmp = [0u8; 4096];

    loop {
        let header_end = loop {
            if let Some(pos) = buf.windows(4).position(|w| w == b"\r\n\r\n") {
                break pos + 4;
            }
            match stream.read(&mut tmp).await {
                Ok(0) => {
                    let _ = stream.shutdown().await;
                    return;
                }
                Ok(n) => {
                    buf.extend_from_slice(&tmp[..n]);
                    if buf.len() > 64 * 1024 && !buf.windows(4).any(|w| w == b"\r\n\r\n") {
                        let _ = write_http_response(
                            &mut stream,
                            "431 Request Header Fields Too Large",
                            &err_resp("Headers too large"),
                            false,
                        )
                        .await;
                        let _ = stream.shutdown().await;
                        return;
                    }
                }
                Err(_) => return,
            }
        };

        let (method, path, content_length, keep_alive) = {
            let header_str = String::from_utf8_lossy(&buf[..header_end]);
            let mut lines = header_str.split("\r\n");
            let request_line = lines.next().unwrap_or("");
            let mut parts = request_line.split_whitespace();
            let method = parts.next().unwrap_or("").to_string();
            let path = parts.next().unwrap_or("/").to_string();

            let mut content_length: usize = 0;
            let mut keep_alive = true;
            for line in lines {
                if let Some((k, v)) = line.split_once(':') {
                    if k.trim().eq_ignore_ascii_case("content-length") {
                        content_length = v.trim().parse::<usize>().unwrap_or(0);
                    } else if k.trim().eq_ignore_ascii_case("connection") {
                        keep_alive = !v.trim().eq_ignore_ascii_case("close");
                    }
                }
            }
            (method, path, content_length, keep_alive)
        };

        while buf.len() < header_end + content_length {
            match stream.read(&mut tmp).await {
                Ok(0) => break,
                Ok(n) => buf.extend_from_slice(&tmp[..n]),
                Err(_) => return,
            }
        }

        let total_len = (header_end + content_length).min(buf.len());
        let body_bytes = buf[header_end..total_len].to_vec();
        buf.drain(..total_len);

        if method.eq_ignore_ascii_case("OPTIONS") {
            let conn = if keep_alive { "keep-alive" } else { "close" };
            let header = format!(
                "HTTP/1.1 204 No Content\r\nAccess-Control-Allow-Origin: *\r\nAccess-Control-Allow-Methods: GET, POST, OPTIONS\r\nAccess-Control-Allow-Headers: Content-Type\r\nContent-Length: 0\r\nConnection: {conn}\r\n\r\n"
            );
            if stream.write_all(header.as_bytes()).await.is_err() || stream.flush().await.is_err() {
                return;
            }
        } else if method.eq_ignore_ascii_case("GET") && path == "/health" {
            let resp = json!({
                "ok": true,
                "version": env!("CARGO_PKG_VERSION"),
                "capabilities": capabilities_json(),
            });
            if write_http_response(&mut stream, "200 OK", &resp, keep_alive).await.is_err() {
                return;
            }
        } else if method.eq_ignore_ascii_case("POST") && path == "/invoke" {
            let out = match serde_json::from_slice::<Value>(&body_bytes) {
                Ok(parsed) => {
                    if let Some(cmd) = parsed.get("cmd").and_then(|c| c.as_str()) {
                        let args = parsed.get("args").cloned().unwrap_or_else(|| json!({}));
                        dispatch_command(cmd, args).await
                    } else {
                        err_resp("Missing 'cmd' string field")
                    }
                }
                Err(e) => err_resp(format!("Invalid JSON body: {e}")),
            };
            if write_http_response(&mut stream, "200 OK", &out, keep_alive).await.is_err() {
                return;
            }
        } else {
            let _ = write_http_response(
                &mut stream,
                "404 Not Found",
                &err_resp(format!("Not found: {method} {path}")),
                keep_alive,
            )
            .await;
        }

        if !keep_alive {
            let _ = stream.shutdown().await;
            return;
        }
    }
}

#[tokio::main]
async fn main() {
    let mut args = std::env::args().skip(1);
    let mut serve = false;
    let mut port: u16 = 0;
    let mut one_shot_invoke: Option<String> = None;
    let mut health_only = false;

    while let Some(arg) = args.next() {
        match arg.as_str() {
            "--serve" => serve = true,
            "--port" => {
                if let Some(p) = args.next() {
                    port = p.parse::<u16>().unwrap_or(0);
                }
            }
            "--health" => health_only = true,
            "--invoke" => {
                one_shot_invoke = args.next();
            }
            _ => {}
        }
    }

    if health_only {
        println!(
            "{}",
            json!({
                "ok": true,
                "version": env!("CARGO_PKG_VERSION"),
                "capabilities": capabilities_json(),
            })
        );
        return;
    }

    if let Some(raw_json) = one_shot_invoke {
        let parsed: Value = serde_json::from_str(&raw_json).unwrap_or_else(|e| {
            eprintln!("Invalid --invoke JSON: {e}");
            std::process::exit(2);
        });
        let cmd = parsed.get("cmd").and_then(|v| v.as_str()).unwrap_or("");
        let cmd_args = parsed.get("args").cloned().unwrap_or_else(|| json!({}));
        let out = dispatch_command(cmd, cmd_args).await;
        println!("{out}");
        return;
    }

    if !serve {
        eprintln!("Usage: xaxix_e2e_harness --serve [--port <N>] | --health | --invoke '<json>'");
        std::process::exit(2);
    }

    let listener = TcpListener::bind(("127.0.0.1", port))
        .await
        .unwrap_or_else(|e| {
            eprintln!("Failed to bind 127.0.0.1:{port}: {e}");
            std::process::exit(1);
        });

    let actual_port = listener.local_addr().map(|a| a.port()).unwrap_or(port);
    println!("READY http://127.0.0.1:{actual_port}");
    let _ = io::stdout().flush();

    loop {
        match listener.accept().await {
            Ok((stream, _)) => {
                tokio::spawn(async move {
                    handle_connection(stream).await;
                });
            }
            Err(e) => {
                eprintln!("[rust_harness] accept error: {e}");
            }
        }
    }
}
