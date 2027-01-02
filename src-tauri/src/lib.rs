use std::sync::Arc;
use tauri::{Emitter, Manager};

pub mod assistant;
pub mod character_sheet;
pub mod characters;
pub mod civitai_prompts;
pub mod comfy;
pub mod comfy_client;
pub mod comic_bubbles;
pub mod commands;
#[cfg(feature = "qa-api")]
pub mod dev_api;
pub mod director;
pub mod director_planner;
pub mod downloader;
pub mod edit_presets;
pub mod engine_updater;
pub mod gallery;
pub mod hardware;
pub mod human_parser;
pub mod i18n;
pub mod image_refiner;
pub mod job_queue;
pub mod pixel_art_refiner;
pub mod llama;
pub mod loras;
pub mod onnx_vision;
pub mod process_manager;
pub mod prompt_agent;
pub mod sheetsage;
pub mod skills;
pub mod updater;
pub mod whisper;
pub mod vram_arbiter;
pub mod watermark;
pub mod workflows_image;
pub mod workflows_video;
pub mod workflows_director;
pub mod app_state;
pub mod logger;

pub use app_state::AppState;

use comfy::{ComfyManager, EngineState};
use downloader::DownloaderState;
use human_parser::HumanParserManager;
use llama::LlamaManager;
use onnx_vision::OnnxVisionManager;
use process_manager::ProcessRegistry;

#[cfg_attr(mobile, tauri::mobile_entry_point)]
pub fn run() {
    let processes = Arc::new(ProcessRegistry::new());
    let engine_state = Arc::new(EngineState::new());
    let comfy = Arc::new(ComfyManager::new(Arc::clone(&engine_state)));
    let llama = Arc::new(LlamaManager::new(Arc::clone(&engine_state)));
    let assistant = Arc::new(assistant::AssistantManager::new());
    let downloader = Arc::new(DownloaderState::new());
    #[cfg(feature = "qa-api")]
    let dev_api = Arc::new(dev_api::DevApiState::new());
    let human_parser = Arc::new(HumanParserManager::new());
    let onnx_vision = Arc::new(OnnxVisionManager::new());
    let civitai_prompts_cache = Arc::new(civitai_prompts::CivitaiPromptsCache::new());

    let proc_window_destroy = Arc::clone(&processes);
    let proc_app_exit = Arc::clone(&processes);

    let app = tauri::Builder::default()
        .plugin(tauri_plugin_shell::init())
        .plugin(tauri_plugin_dialog::init())
        .plugin(tauri_plugin_fs::init())
        .manage(AppState {
            processes: Arc::clone(&processes),
            comfy: Arc::clone(&comfy),
            llama: Arc::clone(&llama),
            assistant: Arc::clone(&assistant),
            downloader: Arc::clone(&downloader),
            engine_state: Arc::clone(&engine_state),
            #[cfg(feature = "qa-api")]
            dev_api: Arc::clone(&dev_api),
            human_parser: Arc::clone(&human_parser),
            onnx_vision: Arc::clone(&onnx_vision),
            civitai_prompts_cache: Arc::clone(&civitai_prompts_cache),
        })
        .invoke_handler(tauri::generate_handler![
            commands::get_system_specs,
            commands::get_workspace_config,
            commands::start_installation,
            commands::download_single_component,
            commands::cancel_installation,
            commands::get_components_status,
            engine_updater::check_engines_updates,
            engine_updater::update_comfyui_engine,
            engine_updater::update_llama_engine,
            engine_updater::rollback_engine_update,
            engine_updater::check_custom_nodes_updates,
            engine_updater::update_custom_node,
            engine_updater::rollback_custom_node,
            commands::start_comfyui,
            commands::restart_comfyui,
            commands::ensure_llm_ready,
            commands::stop_llm,
            commands::enhance_prompt,
            commands::extract_prompt_from_image,
            commands::extract_prompt_from_video,
            commands::get_edit_smart_presets,
            commands::apply_edit_smart_preset,
            commands::open_in_explorer,
            commands::get_loras_registry,
            commands::scan_loras_folder,
            commands::save_lora_card,
            commands::delete_lora_file,
            commands::set_lora_preview,
            commands::download_lora,
            commands::sync_missing_lora_previews,
            commands::save_civitai_key,
            commands::set_sage_attention_enabled,
            commands::set_video_vae_int8_enabled,
            commands::set_llm_profile,
            commands::set_ui_language,
            commands::generate_image,
            commands::refine_image_details,
            commands::restore_image_adonis,
            commands::refine_pixel_art_image,
            commands::upscale_image,
            commands::upscale_video,
            commands::inspect_video_for_remaster,
            commands::remaster_video_2k,
            commands::inspect_video_for_swap,
            commands::extract_swap_first_frame,
            commands::generate_swap_first_frame,
            commands::preview_character_swap_mask,
            commands::run_character_swap,
            commands::control_character_swap_batch,
            commands::rerender_character_swap_segment,
            commands::interrupt_generation,
            commands::get_generation_status,
            commands::compile_character_sheet,
            commands::list_library_assets,
            commands::import_library_asset,
            commands::toggle_favorite_asset,
            commands::delete_library_asset,
            commands::restore_library_asset,
            commands::open_asset_in_explorer,
            commands::get_asset_generation_config,
            commands::get_system_pictures_dir,
            commands::save_clean_image_copy,
            commands::generate_video,
            commands::extract_last_frame,
            commands::extract_character_sheet_panels,
            commands::get_character_sheet_panels,
            commands::get_director_module_status,
            commands::install_director_module,
            commands::list_director_projects,
            commands::get_director_project,
            commands::create_director_project,
            commands::save_director_project,
            commands::delete_director_project,
            commands::director_split_script,
            commands::render_director_scene,
            commands::render_director_project,
            commands::assemble_director_video,
            commands::export_director_subtitles_srt,
            commands::director_upscale_scene_take,
            commands::create_director_project_v2,
            commands::analyze_director_song,
            commands::save_director_dropped_audio,
            commands::save_dropped_temp_media,
            commands::slice_director_audio_clip,
            commands::director_generate_script_and_bible,
            commands::director_audit_and_improve_script,
            commands::director_apply_shot_fix,
            commands::director_break_into_shots,
            commands::rebuild_director_bible_asset_prompt_en,
            commands::generate_director_bible_asset_image,
            commands::director_generate_scene_keyframe,
            commands::director_generate_all_keyframes,
            commands::generate_diagnostic_report,
            commands::open_logs_folder,
            commands::save_diagnostic_report_file,
            commands::get_recent_logs,
            commands::clear_logs,
            commands::append_client_log,
            commands::get_live_hardware_stats,
            commands::free_vram_and_ram,
            commands::get_windows_tdr_status,
            commands::apply_windows_tdr_fix,
            commands::list_skills,
            commands::set_skill_mode,
            commands::import_skill,
            commands::delete_custom_skill,
            commands::save_custom_skill,
            commands::list_characters,
            commands::save_character_card,
            commands::delete_character_card,
            commands::resolve_character_mentions,
            commands::analyze_director_music,
            commands::translate_text_en_to_ru,
            commands::get_dev_api_status,
            commands::set_dev_api_enabled,
            commands::update_qa_ui_snapshot,
            commands::complete_qa_action,
            commands::confirm_exit_app,
            updater::check_for_updates,
            updater::download_and_install_update,
            commands::get_eula_status,
            commands::accept_eula,
            commands::exit_app,
            commands::get_human_parser_status,
            commands::build_human_parse_mask,
            commands::extract_human_parse_cutout,
            commands::unload_human_parser,
            commands::get_onnx_vision_status,
            commands::sam3_segment_image,
            commands::detect_censor_mask,
            commands::migan_magic_erase,
            commands::save_edit_image_to_gallery,
            commands::estimate_vram_budget,
            commands::save_comparison_grid_png,
            commands::queue_list_jobs,
            commands::queue_enqueue_job,
            commands::queue_promote_job,
            commands::queue_update_job_status,
            commands::queue_remove_job,
            commands::queue_clear_finished,
            commands::queue_recover_on_startup,
            commands::search_civitai_prompts,
            commands::get_civitai_prompt_details,
            commands::install_civitai_lora,
            commands::get_civitai_supported_families,
            commands::get_watermark_config,
            commands::save_watermark_config,
            commands::list_system_fonts,
            commands::save_watermark_asset,
            commands::generate_watermark_logo,
            commands::apply_watermark_to_gallery_item,
            commands::list_watermark_presets,
            commands::save_watermark_preset,
            commands::activate_watermark_preset,
            commands::delete_watermark_preset,
            commands::assistant_get_status,
            commands::assistant_send_message,
            commands::assistant_abort,
            commands::assistant_unload_llm,
            commands::assistant_set_profile,
            commands::assistant_transcribe_audio,
            commands::assistant_list_chats,
            commands::assistant_load_chat,
            commands::assistant_new_chat,
            commands::assistant_delete_chat
        ])
        .setup(|app| {
            if let Some(window) = app.get_webview_window("main") {
                let _ = window.center();
                let _ = window.maximize();
            }
            #[cfg(feature = "qa-api")]
            if dev_api::parse_dev_api_env_or_cli() {
                let state = app.state::<AppState>();
                state
                    .dev_api
                    .started_by_flag
                    .store(true, std::sync::atomic::Ordering::SeqCst);
                let app_handle = app.handle().clone();
                tauri::async_runtime::spawn(async move {
                    if let Err(err) = dev_api::start_dev_api_server(app_handle).await {
                        logger::AppLogger::error("qa-api", &err);
                    }
                });
            }
            Ok(())
        })
        .on_window_event(move |window, event| {
            match event {
                tauri::WindowEvent::CloseRequested { api, .. } => {
                    api.prevent_close();
                    let _ = window.emit("app-close-requested", ());
                }
                tauri::WindowEvent::Destroyed => {
                    proc_window_destroy.kill_all();
                }
                _ => {}
            }
        })
        .build(tauri::generate_context!())
        .expect("error while building tauri application");

    app.run(move |_app_handle, event| {
        if let tauri::RunEvent::Exit = event {
            println!("[Tauri Lifecycle] RunEvent::Exit triggered, terminating all child processes...");
            proc_app_exit.kill_all();
        }
    });
}
