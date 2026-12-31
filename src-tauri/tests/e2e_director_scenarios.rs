mod common;
use common::*;

use std::fs;
use std::path::PathBuf;
use serde_json::Value;

use xaxix_studio_lib::director::*;
use xaxix_studio_lib::workflows_director::*;
use xaxix_studio_lib::workflows_video::resolve_video_hardware_config;
use xaxix_studio_lib::workflows_image::LoraSlot;

// ============================================================================
// TIER 1: DIRECTOR PROJECT MODEL & PERSISTENCE (6 tests)
// ============================================================================

#[test]
fn t1_01_create_director_project_defaults() {
    let (ws_path, _guard) = create_test_workspace("t1_01_defaults");
    let ws_str = ws_path.to_str().unwrap();

    let project = create_director_project(ws_str, "Epic Sci-Fi Clip", None)
        .expect("Project creation must succeed");

    assert_eq!(project.title, "Epic Sci-Fi Clip");
    assert_eq!(project.aspect_ratio, "16:9", "Default aspect ratio must be 16:9");
    assert_eq!(project.audio_mode, AudioMode::NativeSceneAudio);
    assert!(project.global_audio_path.is_none());
    assert!(!project.use_latent_upscale);
    assert!(project.global_loras.is_empty());

    // Project should initialize with 1 default scene
    assert_eq!(project.scenes.len(), 1);
    let s0 = &project.scenes[0];
    assert_eq!(s0.order, 1);
    assert_eq!(s0.continuity_mode, ContinuityMode::Shot);
    assert_eq!(s0.duration_sec, 8);
    assert!(s0.takes.is_empty());
    assert!(s0.active_take_id.is_none());
}

#[test]
fn t1_02_create_director_project_aspect_ratios() {
    let (ws_path, _guard) = create_test_workspace("t1_02_aspect");
    let ws_str = ws_path.to_str().unwrap();

    let p_vertical = create_director_project(ws_str, "TikTok Clip", Some("9:16")).unwrap();
    assert_eq!(p_vertical.aspect_ratio, "9:16");

    let p_square = create_director_project(ws_str, "Insta Square", Some("1:1")).unwrap();
    assert_eq!(p_square.aspect_ratio, "1:1");

    let p_fallback = create_director_project(ws_str, "Invalid Aspect", Some("21:9")).unwrap();
    assert_eq!(p_fallback.aspect_ratio, "16:9", "Unsupported ratio must fallback to 16:9");
}

#[test]
fn t1_03_save_and_get_director_project() {
    let (ws_path, _guard) = create_test_workspace("t1_03_save_get");
    let ws_str = ws_path.to_str().unwrap();

    let mut project = create_director_project(ws_str, "Cyberpunk Short", Some("16:9")).unwrap();
    project.use_latent_upscale = true;
    project.audio_mode = AudioMode::GlobalMusicOnly;
    project.global_audio_path = Some("C:\\music\\soundtrack.mp3".to_string());

    let new_scene = DirectorScene {
        id: "scene_two".to_string(),
        order: 2,
        title: "Сцена 2: Погоня".to_string(),
        prompt_raw: "Погоня на мотоциклах".to_string(),
        prompt_en: "Cyberpunk motorcycle chase with neon reflections".to_string(),
        prompt_ru: Some("Киберпанк погоня".to_string()),
        duration_sec: 8,
        continuity_mode: ContinuityMode::Context,
        mode: SceneMode::T2v,
        reference_assets: vec!["char_sheet_1".to_string()],
        loras: vec![LoraSlot::new("CyberNeon", 0.8)],
        takes: vec![],
        active_take_id: None,
        seed: Some(1337),
        scene_group: None,
        scene_group_title: None,
        shot_type: xaxix_studio_lib::director::ShotType::Story,
        target_duration_sec: None,
        audio_start_sec: None,
        audio_end_sec: None,
        audio_clip_path: None,
        lyrics_line: None,
        character_ids: vec![],
        location_id: None,
        prop_ids: vec![],
        shot_mood: None,
    };
    project.scenes.push(new_scene);

    save_director_project(ws_str, project.clone()).expect("Saving must succeed");

    let loaded = get_director_project(ws_str, &project.id).expect("Loading must succeed");
    assert_eq!(loaded.id, project.id);
    assert_eq!(loaded.title, "Cyberpunk Short");
    assert_eq!(loaded.use_latent_upscale, true);
    assert_eq!(loaded.audio_mode, AudioMode::GlobalMusicOnly);
    assert_eq!(loaded.global_audio_path, Some("C:\\music\\soundtrack.mp3".to_string()));
    assert_eq!(loaded.scenes.len(), 2);
    assert_eq!(loaded.scenes[1].title, "Сцена 2: Погоня");
    assert_eq!(loaded.scenes[1].continuity_mode, ContinuityMode::Context);
    assert_eq!(loaded.scenes[1].duration_sec, 8);
    assert_eq!(loaded.scenes[1].seed, Some(1337));
}

#[test]
fn t1_04_list_director_projects_ordering() {
    let (ws_path, _guard) = create_test_workspace("t1_04_list");
    let ws_str = ws_path.to_str().unwrap();

    let p1 = create_director_project(ws_str, "Project Alpha", None).unwrap();
    std::thread::sleep(std::time::Duration::from_millis(15));
    let _p2 = create_director_project(ws_str, "Project Beta", None).unwrap();
    std::thread::sleep(std::time::Duration::from_millis(15));
    let _p3 = create_director_project(ws_str, "Project Gamma", None).unwrap();

    // Re-save p1 to bump updated_at to the top
    std::thread::sleep(std::time::Duration::from_millis(20));
    p1_update_title(ws_str, &p1.id, "Project Alpha (Updated)");

    let list = list_director_projects(ws_str).unwrap();
    assert_eq!(list.len(), 3);
    // Most recently updated project should be first
    assert_eq!(list[0].id, p1.id);

    fn p1_update_title(ws_str: &str, pid: &str, title: &str) {
        let mut p = get_director_project(ws_str, pid).unwrap();
        p.title = title.to_string();
        save_director_project(ws_str, p).unwrap();
    }
}

#[test]
fn t1_05_delete_director_project() {
    let (ws_path, _guard) = create_test_workspace("t1_05_delete");
    let ws_str = ws_path.to_str().unwrap();

    let p = create_director_project(ws_str, "Temporary Project", None).unwrap();
    let p_dir = project_dir(&ws_path, &p.id);
    assert!(p_dir.exists(), "Project folder must exist");

    delete_director_project(ws_str, &p.id).expect("Delete must succeed");
    assert!(!p_dir.exists(), "Project folder must be removed after deletion");

    let list = list_director_projects(ws_str).unwrap();
    assert_eq!(list.len(), 0);
}

#[test]
fn t1_06_scene_order_reindexing() {
    let (ws_path, _guard) = create_test_workspace("t1_06_reindex");
    let ws_str = ws_path.to_str().unwrap();

    let mut project = create_director_project(ws_str, "Reindex Test", None).unwrap();
    project.scenes.push(DirectorScene {
        id: "s2".to_string(),
        order: 2,
        title: "Scene 2".to_string(),
        prompt_raw: "Two".to_string(),
        prompt_en: "Two".to_string(),
        prompt_ru: Some("Два".to_string()),
        duration_sec: 5,
        continuity_mode: ContinuityMode::Context,
        mode: SceneMode::T2v,
        reference_assets: vec![],
        loras: vec![],
        takes: vec![],
        active_take_id: None,
        seed: None,
        scene_group: None,
        scene_group_title: None,
        shot_type: xaxix_studio_lib::director::ShotType::Story,
        target_duration_sec: None,
        audio_start_sec: None,
        audio_end_sec: None,
        audio_clip_path: None,
        lyrics_line: None,
        character_ids: vec![],
        location_id: None,
        prop_ids: vec![],
        shot_mood: None,
    });
    project.scenes.push(DirectorScene {
        id: "s3".to_string(),
        order: 3,
        title: "Scene 3".to_string(),
        prompt_raw: "Three".to_string(),
        prompt_en: "Three".to_string(),
        prompt_ru: Some("Три".to_string()),
        duration_sec: 5,
        continuity_mode: ContinuityMode::Context,
        mode: SceneMode::T2v,
        reference_assets: vec![],
        loras: vec![],
        takes: vec![],
        active_take_id: None,
        seed: None,
        scene_group: None,
        scene_group_title: None,
        shot_type: xaxix_studio_lib::director::ShotType::Story,
        target_duration_sec: None,
        audio_start_sec: None,
        audio_end_sec: None,
        audio_clip_path: None,
        lyrics_line: None,
        character_ids: vec![],
        location_id: None,
        prop_ids: vec![],
        shot_mood: None,
    });

    // Reorder: Move scene 3 to first position
    let temp = project.scenes.remove(2);
    project.scenes.insert(0, temp);
    for (idx, scene) in project.scenes.iter_mut().enumerate() {
        scene.order = (idx + 1) as u32;
    }

    save_director_project(ws_str, project.clone()).unwrap();
    let reloaded = get_director_project(ws_str, &project.id).unwrap();
    assert_eq!(reloaded.scenes[0].id, "s3");
    assert_eq!(reloaded.scenes[0].order, 1);
    assert_eq!(reloaded.scenes[1].order, 2);
    assert_eq!(reloaded.scenes[2].order, 3);
}

// ============================================================================
// TIER 2: WORKFLOW GRAPH STRUCTURE & CONTINUITY MODES (6 tests)
// ============================================================================

#[test]
fn t2_01_workflow_shot_continuity_structure() {
    let (ws_path, _guard) = create_test_workspace("t2_01_shot");
    let ws_str = ws_path.to_str().unwrap();

    let project = create_director_project(ws_str, "Shot Mode Project", Some("16:9")).unwrap();
    let scene = &project.scenes[0];
    let hw = resolve_video_hardware_config(16.0, true, false);

    let graph = build_director_scene_workflow(&project, scene, None, &hw);
    assert_comfy_graph_valid(&graph);

    let nodes = graph.as_object().unwrap();
    // Mandatory nodes:
    assert!(nodes.contains_key("7"), "Must have UNet loader ('7')");
    assert!(nodes.contains_key("8"), "Must have CLIP loader ('8')");
    assert!(nodes.contains_key("9"), "Must have VAE loader ('9')");
    let has_sampler = nodes
        .values()
        .any(|v| v["class_type"] == "SamplerCustomAdvanced" || v["class_type"] == "KSampler");
    assert!(has_sampler, "Must have a sampler node");
    let has_save = nodes
        .values()
        .any(|v| v["class_type"] == "SaveVideo" || v["class_type"] == "VHS_VideoCombine");
    assert!(has_save, "Must have a video save node");
}

#[test]
fn t2_02_workflow_context_continuity_bridge() {
    let (ws_path, _guard) = create_test_workspace("t2_02_context");
    let ws_str = ws_path.to_str().unwrap();

    let project = create_director_project(ws_str, "Context Bridge Project", Some("16:9")).unwrap();
    let mut scene2 = project.scenes[0].clone();
    scene2.id = "scene_two".to_string();
    scene2.order = 2;
    scene2.continuity_mode = ContinuityMode::Context;

    let prev_take = DirectorTake {
        id: "prev_take_01".to_string(),
        scene_id: project.scenes[0].id.clone(),
        video_path: "C:\\takes\\scene_1_prev.mp4".to_string(),
        seed: 42,
        duration_sec: 5,
        created_at: "2026-11-24T08:00:00Z".to_string(),
        thumbnail_path: None,
        is_draft: false,
        actual_duration_sec: None,
    };

    let hw = resolve_video_hardware_config(16.0, true, false);
    let graph = xaxix_studio_lib::workflows_director::build_director_scene_workflow_v2(
        &project,
        &scene2,
        Some(&prev_take),
        &hw,
        &[],
        &[],
        &[],
        Some("last_frame_prev.png"),
        None,
    );
    assert_comfy_graph_valid(&graph);

    let nodes = graph.as_object().unwrap();
    assert!(
        nodes
            .values()
            .any(|v| v["class_type"] == "MiniMaxH3ImageToVideo" || v["class_type"] == "LoadImage"),
        "Context mode with last frame must build I2V workflow"
    );
}

#[test]
fn t2_03_workflow_context_drift_continuity_mask() {
    let (ws_path, _guard) = create_test_workspace("t2_03_drift");
    let ws_str = ws_path.to_str().unwrap();

    let project = create_director_project(ws_str, "Drift Project", Some("16:9")).unwrap();
    let mut scene2 = project.scenes[0].clone();
    scene2.id = "scene_drift".to_string();
    scene2.order = 2;
    scene2.continuity_mode = ContinuityMode::ContextDrift;

    let prev_take = DirectorTake {
        id: "prev_take_02".to_string(),
        scene_id: project.scenes[0].id.clone(),
        video_path: "C:\\takes\\prev_scene.mp4".to_string(),
        seed: 77,
        duration_sec: 5,
        created_at: "2026-11-24T08:00:00Z".to_string(),
        thumbnail_path: None,
        is_draft: false,
        actual_duration_sec: None,
    };

    let hw = resolve_video_hardware_config(16.0, true, false);
    let graph = xaxix_studio_lib::workflows_director::build_director_scene_workflow_v2(
        &project,
        &scene2,
        Some(&prev_take),
        &hw,
        &[],
        &[],
        &[],
        Some("last_frame_drift.png"),
        None,
    );
    assert_comfy_graph_valid(&graph);

    let nodes = graph.as_object().unwrap();
    assert!(
        nodes
            .values()
            .any(|v| v["class_type"] == "MiniMaxH3ImageToVideo" || v["class_type"] == "LoadImage"),
        "ContextDrift mode with last frame must build I2V workflow"
    );
}

#[test]
fn t2_04_workflow_latent_upscaler_injection() {
    let (ws_path, _guard) = create_test_workspace("t2_04_upscaler");
    let ws_str = ws_path.to_str().unwrap();

    let mut project = create_director_project(ws_str, "Upscaler Project", Some("16:9")).unwrap();
    project.use_latent_upscale = true;

    // 24GB hardware config supports latent upscaler
    let hw = resolve_video_hardware_config(24.0, true, false);
    assert!(hw.supports_latent_upscaler);

    let graph = build_director_scene_workflow(&project, &project.scenes[0], None, &hw);
    assert_comfy_graph_valid(&graph);
    assert!(graph.as_object().unwrap().len() >= 5);
}

#[test]
fn t2_05_workflow_hardware_adaptation() {
    let (ws_path, _guard) = create_test_workspace("t2_05_hw");
    let ws_str = ws_path.to_str().unwrap();
    let project = create_director_project(ws_str, "HW Adapt", Some("16:9")).unwrap();

    // 8GB
    let hw8 = resolve_video_hardware_config(8.0, true, false);
    let g8 = build_director_scene_workflow(&project, &project.scenes[0], None, &hw8);
    assert!(g8["7"]["inputs"]["unet_name"].as_str().unwrap().to_lowercase().contains("q3_k_m"));

    // 12GB
    let hw12 = resolve_video_hardware_config(12.0, true, false);
    let g12 = build_director_scene_workflow(&project, &project.scenes[0], None, &hw12);
    assert!(g12["7"]["inputs"]["unet_name"].as_str().unwrap().to_lowercase().contains("q4_k_m"));

    // 16GB
    let hw16 = resolve_video_hardware_config(16.0, true, false);
    let g16 = build_director_scene_workflow(&project, &project.scenes[0], None, &hw16);
    assert!(g16["7"]["inputs"]["unet_name"].as_str().unwrap().to_lowercase().contains("q5_k_m"));

    // 24GB RTX 50
    let hw24 = resolve_video_hardware_config(24.0, true, true);
    let g24 = build_director_scene_workflow(&project, &project.scenes[0], None, &hw24);
    assert!(g24["7"]["inputs"]["unet_name"].as_str().unwrap().to_lowercase().contains("int8") || g24["7"]["inputs"]["unet_name"].as_str().unwrap().to_lowercase().contains("fp8"));
}

#[test]
fn t2_06_workflow_lora_merging_deduplication() {
    let (ws_path, _guard) = create_test_workspace("t2_06_lora");
    let ws_str = ws_path.to_str().unwrap();

    let mut project = create_director_project(ws_str, "LoRA Merging", Some("16:9")).unwrap();
    project.global_loras = vec![
        LoraSlot::new("GlobalCyberStyle", 0.7),
        LoraSlot::new("CharA", 0.9),
    ];

    project.scenes[0].loras = vec![
        LoraSlot::new("globalcyberstyle", 0.8), // duplicate with different case
        LoraSlot::new("SceneActionLoRA", 1.0),
    ];

    let hw = resolve_video_hardware_config(16.0, true, false);
    let graph = build_director_scene_workflow(&project, &project.scenes[0], None, &hw);
    assert_comfy_graph_valid(&graph);

    let power_lora = &graph["18"]["inputs"];
    // Strictly 3 merged custom LoRAs (no hidden always-on injection)
    // Slot 1: GlobalCyberStyle
    // Slot 2: CharA
    // Slot 3: SceneActionLoRA
    assert_eq!(power_lora["lora_1"]["on"].as_bool(), Some(true));
    assert_eq!(power_lora["lora_1"]["lora"].as_str(), Some("GlobalCyberStyle"));
    assert_eq!(power_lora["lora_2"]["on"].as_bool(), Some(true));
    assert_eq!(power_lora["lora_2"]["lora"].as_str(), Some("CharA"));
    assert_eq!(power_lora["lora_3"]["on"].as_bool(), Some(true));
    assert_eq!(power_lora["lora_3"]["lora"].as_str(), Some("SceneActionLoRA"));
    // lora_4 should not exist
    assert!(power_lora.get("lora_4").is_none());
}

// ============================================================================
// TIER 3: SCENE RENDERING & COMFYCLIENT CONNECTION (6 tests)
// ============================================================================

static ENV_LOCK: std::sync::Mutex<()> = std::sync::Mutex::new(());

#[test]
fn t3_01_render_director_scene_offline_error() {
    let _lock = ENV_LOCK.lock().unwrap();
    let rt = tokio::runtime::Runtime::new().unwrap();
    rt.block_on(async {
        let (ws_path, _guard) = create_test_workspace("t3_01_offline");
        let ws_str = ws_path.to_str().unwrap();

        let project = create_director_project(ws_str, "Offline Project", None).unwrap();
        let scene_id = &project.scenes[0].id;

        // Explicitly unset mock mode to verify production offline error behavior
        std::env::remove_var("XAXIX_MOCK_COMFY");

        let result = render_director_scene(ws_str, &project.id, scene_id, None).await;
        assert!(result.is_err(), "Must return Err when ComfyUI is offline in production");
        let err_msg = result.err().unwrap();
        assert!(
            err_msg.contains("ComfyUI сервер недоступен по адресу 127.0.0.1:8188"),
            "Error message must be clear Russian: {err_msg}"
        );

        // Verify zero corrupt dummy files were created
        let takes_dir = project_takes_dir(&ws_path, &project.id);
        if takes_dir.exists() {
            let entries: Vec<_> = fs::read_dir(&takes_dir).unwrap().collect();
            assert_eq!(entries.len(), 0, "No corrupt take files should be written on error");
        }
    });
}

#[test]
fn t3_02_render_director_scene_mock_mode_take_creation() {
    let _lock = ENV_LOCK.lock().unwrap();
    let rt = tokio::runtime::Runtime::new().unwrap();
    rt.block_on(async {
        let (ws_path, _guard) = create_test_workspace("t3_02_mock_take");
        let ws_str = ws_path.to_str().unwrap();

        let project = create_director_project(ws_str, "Mock Take Project", None).unwrap();
        let scene_id = &project.scenes[0].id;

        std::env::set_var("XAXIX_MOCK_COMFY", "1");

        let take = render_director_scene(ws_str, &project.id, scene_id, None).await
            .expect("Mock render must succeed");

        assert_eq!(take.scene_id, *scene_id);
        assert_eq!(take.duration_sec, 8);

        let video_path = PathBuf::from(&take.video_path);
        assert!(video_path.exists(), "Take video file must exist on disk");
        let meta = fs::metadata(&video_path).expect("Must read video metadata");
        assert!(meta.len() > 100, "Synthetic MP4 file size must be > 100 bytes (got {})", meta.len());
    });
}

#[test]
fn t3_03_render_director_scene_thumbnail_generation() {
    let _lock = ENV_LOCK.lock().unwrap();
    let rt = tokio::runtime::Runtime::new().unwrap();
    rt.block_on(async {
        let (ws_path, _guard) = create_test_workspace("t3_03_thumb");
        let ws_str = ws_path.to_str().unwrap();

        let project = create_director_project(ws_str, "Thumbnail Project", None).unwrap();
        let scene_id = &project.scenes[0].id;

        std::env::set_var("XAXIX_MOCK_COMFY", "1");

        let take = render_director_scene(ws_str, &project.id, scene_id, None).await.unwrap();
        assert!(take.thumbnail_path.is_some(), "Thumbnail path must be populated");
        let thumb_file = PathBuf::from(take.thumbnail_path.unwrap());
        assert!(thumb_file.exists(), "Thumbnail PNG file must exist on disk");
        let meta = fs::metadata(&thumb_file).unwrap();
        assert!(meta.len() > 0, "Thumbnail PNG must not be 0 bytes");
    });
}

#[test]
fn t3_04_render_director_scene_active_take_pointer() {
    let _lock = ENV_LOCK.lock().unwrap();
    let rt = tokio::runtime::Runtime::new().unwrap();
    rt.block_on(async {
        let (ws_path, _guard) = create_test_workspace("t3_04_pointer");
        let ws_str = ws_path.to_str().unwrap();

        let project = create_director_project(ws_str, "Pointer Project", None).unwrap();
        let scene_id = project.scenes[0].id.clone();

        std::env::set_var("XAXIX_MOCK_COMFY", "1");

        let take = render_director_scene(ws_str, &project.id, &scene_id, None).await.unwrap();

        let reloaded = get_director_project(ws_str, &project.id).unwrap();
        assert_eq!(reloaded.scenes[0].active_take_id, Some(take.id));
        assert_eq!(reloaded.scenes[0].takes.len(), 1);
    });
}

#[test]
fn t3_05_render_director_scene_reshoot_multiple_takes() {
    let _lock = ENV_LOCK.lock().unwrap();
    let rt = tokio::runtime::Runtime::new().unwrap();
    rt.block_on(async {
        let (ws_path, _guard) = create_test_workspace("t3_05_reshoot");
        let ws_str = ws_path.to_str().unwrap();

        let project = create_director_project(ws_str, "Reshoot Project", None).unwrap();
        let scene_id = project.scenes[0].id.clone();

        std::env::set_var("XAXIX_MOCK_COMFY", "1");

        // Take 1
        let take1 = render_director_scene(ws_str, &project.id, &scene_id, None).await.unwrap();

        // Reshoot: Take 2
        let take2 = render_director_scene(ws_str, &project.id, &scene_id, None).await.unwrap();

        assert_ne!(take1.id, take2.id);
        assert_ne!(take1.video_path, take2.video_path);

        let reloaded = get_director_project(ws_str, &project.id).unwrap();
        assert_eq!(reloaded.scenes[0].takes.len(), 2, "Scene must keep both takes");
        assert_eq!(reloaded.scenes[0].active_take_id, Some(take2.id), "Active pointer must switch to take 2");
    });
}

#[test]
fn t3_06_render_director_scene_context_tail_wiring() {
    let _lock = ENV_LOCK.lock().unwrap();
    let rt = tokio::runtime::Runtime::new().unwrap();
    rt.block_on(async {
        let (ws_path, _guard) = create_test_workspace("t3_06_tail");
        let ws_str = ws_path.to_str().unwrap();

        let mut project = create_director_project(ws_str, "Context Tail Project", None).unwrap();
        let scene1_id = project.scenes[0].id.clone();

        // Add Scene 2 with Context continuity
        let scene2_id = "scene_context_2".to_string();
        project.scenes.push(DirectorScene {
            id: scene2_id.clone(),
            order: 2,
            title: "Scene 2".to_string(),
            prompt_raw: "Tail continuation".to_string(),
            prompt_en: "Seamless flow".to_string(),
            prompt_ru: Some("Стык".to_string()),
            duration_sec: 5,
            continuity_mode: ContinuityMode::Context,
            mode: SceneMode::T2v,
            reference_assets: vec![],
            loras: vec![],
            takes: vec![],
            active_take_id: None,
            seed: None,
            scene_group: None,
            scene_group_title: None,
            shot_type: xaxix_studio_lib::director::ShotType::Story,
            target_duration_sec: None,
            audio_start_sec: None,
            audio_end_sec: None,
            audio_clip_path: None,
            lyrics_line: None,
            character_ids: vec![],
            location_id: None,
            prop_ids: vec![],
            shot_mood: None,
        });
        save_director_project(ws_str, project.clone()).unwrap();

        std::env::set_var("XAXIX_MOCK_COMFY", "1");

        // Render Scene 1 first
        let take1 = render_director_scene(ws_str, &project.id, &scene1_id, None).await.unwrap();

        // Render Scene 2 (which uses previous take from Scene 1)
        let take2 = render_director_scene(ws_str, &project.id, &scene2_id, None).await.unwrap();

        assert!(PathBuf::from(&take1.video_path).exists());
        assert!(PathBuf::from(&take2.video_path).exists());

        let reloaded = get_director_project(ws_str, &project.id).unwrap();
        assert_eq!(reloaded.scenes[0].active_take_id, Some(take1.id));
        assert_eq!(reloaded.scenes[1].active_take_id, Some(take2.id));
    });
}

// ============================================================================
// TIER 4: MULTI-SCENE VIDEO ASSEMBLY VIA FFMPEG (6 tests)
// ============================================================================

#[test]
fn t4_01_assemble_director_video_empty_error() {
    let (ws_path, _guard) = create_test_workspace("t4_01_empty");
    let ws_str = ws_path.to_str().unwrap();

    let project = create_director_project(ws_str, "Empty Assembly", None).unwrap();
    let res = assemble_director_video(ws_str, &project.id);
    assert!(res.is_err());
    let err = res.err().unwrap();
    assert!(
        err.contains("нет готовых дублей для сборки видео") || err.contains("дублей для сборки"),
        "Error message must inform creator: {err}"
    );
}

#[test]
fn t4_02_assemble_director_video_native_audio() {
    let (ws_path, _guard) = create_test_workspace("t4_02_native");
    let ws_str = ws_path.to_str().unwrap();

    let mut project = create_director_project(ws_str, "Native Audio Film", Some("16:9")).unwrap();
    let takes_dir = project_takes_dir(&ws_path, &project.id);

    // Create 2 synthetic MP4 takes
    let take1_path = takes_dir.join("scene1_take.mp4");
    create_synthetic_mp4(&take1_path, 1).unwrap();
    let s0_id = project.scenes[0].id.clone();
    project.scenes[0].takes.push(DirectorTake {
        id: "t1".to_string(),
        scene_id: s0_id,
        video_path: take1_path.to_string_lossy().to_string(),
        seed: 1,
        duration_sec: 5,
        created_at: "2026-11-24T08:00:00Z".to_string(),
        thumbnail_path: None,
        is_draft: false,
        actual_duration_sec: None,
    });
    project.scenes[0].active_take_id = Some("t1".to_string());

    let take2_path = takes_dir.join("scene2_take.mp4");
    create_synthetic_mp4(&take2_path, 1).unwrap();
    project.scenes.push(DirectorScene {
        id: "s2".to_string(),
        order: 2,
        title: "Scene 2".to_string(),
        prompt_raw: "".to_string(),
        prompt_en: "".to_string(),
        prompt_ru: Some("".to_string()),
        duration_sec: 5,
        continuity_mode: ContinuityMode::Shot,
        mode: SceneMode::T2v,
        reference_assets: vec![],
        loras: vec![],
        takes: vec![DirectorTake {
            id: "t2".to_string(),
            scene_id: "s2".to_string(),
            video_path: take2_path.to_string_lossy().to_string(),
            seed: 2,
            duration_sec: 5,
            created_at: "2026-11-24T08:00:00Z".to_string(),
            thumbnail_path: None,
        is_draft: false,
        actual_duration_sec: None,
        }],
        active_take_id: Some("t2".to_string()),
        seed: None,
        scene_group: None,
        scene_group_title: None,
        shot_type: xaxix_studio_lib::director::ShotType::Story,
        target_duration_sec: None,
        audio_start_sec: None,
        audio_end_sec: None,
        audio_clip_path: None,
        lyrics_line: None,
        character_ids: vec![],
        location_id: None,
        prop_ids: vec![],
        shot_mood: None,
    });
    save_director_project(ws_str, project.clone()).unwrap();

    let assembled_path_str = assemble_director_video(ws_str, &project.id)
        .expect("FFmpeg assembly must succeed");

    let assembled_path = PathBuf::from(&assembled_path_str);
    assert!(assembled_path.exists(), "Assembled video must exist on disk");
    let meta = fs::metadata(&assembled_path).unwrap();
    assert!(meta.len() > 100, "Assembled video file must be > 100 bytes");
}

#[test]
fn t4_03_assemble_director_video_global_music() {
    let (ws_path, _guard) = create_test_workspace("t4_03_music");
    let ws_str = ws_path.to_str().unwrap();

    let mut project = create_director_project(ws_str, "Music Clip", Some("16:9")).unwrap();
    let takes_dir = project_takes_dir(&ws_path, &project.id);

    let take1_path = takes_dir.join("scene1_take.mp4");
    create_synthetic_mp4(&take1_path, 1).unwrap();
    let s0_id = project.scenes[0].id.clone();
    project.scenes[0].takes.push(DirectorTake {
        id: "t1".to_string(),
        scene_id: s0_id,
        video_path: take1_path.to_string_lossy().to_string(),
        seed: 1,
        duration_sec: 5,
        created_at: "2026-11-24T08:00:00Z".to_string(),
        thumbnail_path: None,
        is_draft: false,
        actual_duration_sec: None,
    });
    project.scenes[0].active_take_id = Some("t1".to_string());

    // Generate synthetic music track
    let music_path = ws_path.join("bg_music.wav");
    create_dummy_wav(&music_path).unwrap();

    project.audio_mode = AudioMode::GlobalMusicOnly;
    project.global_audio_path = Some(music_path.to_string_lossy().to_string());
    save_director_project(ws_str, project.clone()).unwrap();

    let assembled_path_str = assemble_director_video(ws_str, &project.id)
        .expect("Assembly with global music must succeed");

    assert!(PathBuf::from(&assembled_path_str).exists());
}

#[test]
fn t4_04_assemble_director_video_mix_both_audio() {
    let (ws_path, _guard) = create_test_workspace("t4_04_mix");
    let ws_str = ws_path.to_str().unwrap();

    let mut project = create_director_project(ws_str, "Mix Film", Some("16:9")).unwrap();
    let takes_dir = project_takes_dir(&ws_path, &project.id);

    let take1_path = takes_dir.join("scene1_take.mp4");
    create_synthetic_mp4(&take1_path, 1).unwrap();
    let s0_id = project.scenes[0].id.clone();
    project.scenes[0].takes.push(DirectorTake {
        id: "t1".to_string(),
        scene_id: s0_id,
        video_path: take1_path.to_string_lossy().to_string(),
        seed: 1,
        duration_sec: 5,
        created_at: "2026-11-24T08:00:00Z".to_string(),
        thumbnail_path: None,
        is_draft: false,
        actual_duration_sec: None,
    });
    project.scenes[0].active_take_id = Some("t1".to_string());

    let music_path = ws_path.join("bg_music_mix.wav");
    create_dummy_wav(&music_path).unwrap();

    project.audio_mode = AudioMode::MixBoth;
    project.global_audio_path = Some(music_path.to_string_lossy().to_string());
    save_director_project(ws_str, project.clone()).unwrap();

    let assembled_path_str = assemble_director_video(ws_str, &project.id)
        .expect("Assembly with mix both audio must succeed");

    assert!(PathBuf::from(&assembled_path_str).exists());
}

#[test]
fn t4_05_assemble_director_video_vertical_9_16() {
    let (ws_path, _guard) = create_test_workspace("t4_05_vert");
    let ws_str = ws_path.to_str().unwrap();

    let mut project = create_director_project(ws_str, "Reels Cut", Some("9:16")).unwrap();
    let takes_dir = project_takes_dir(&ws_path, &project.id);

    let take1_path = takes_dir.join("scene1_take.mp4");
    create_synthetic_mp4(&take1_path, 1).unwrap();
    let s0_id = project.scenes[0].id.clone();
    project.scenes[0].takes.push(DirectorTake {
        id: "t1".to_string(),
        scene_id: s0_id,
        video_path: take1_path.to_string_lossy().to_string(),
        seed: 1,
        duration_sec: 5,
        created_at: "2026-11-24T08:00:00Z".to_string(),
        thumbnail_path: None,
        is_draft: false,
        actual_duration_sec: None,
    });
    project.scenes[0].active_take_id = Some("t1".to_string());
    save_director_project(ws_str, project.clone()).unwrap();

    let assembled_path_str = assemble_director_video(ws_str, &project.id)
        .expect("Vertical 9:16 assembly must succeed");

    assert!(PathBuf::from(&assembled_path_str).exists());
}

#[test]
fn t4_06_assemble_director_video_gallery_registration() {
    let (ws_path, _guard) = create_test_workspace("t4_06_gallery");
    let ws_str = ws_path.to_str().unwrap();

    let mut project = create_director_project(ws_str, "Final Masterpiece", Some("16:9")).unwrap();
    let takes_dir = project_takes_dir(&ws_path, &project.id);

    let take1_path = takes_dir.join("scene1_take.mp4");
    create_synthetic_mp4(&take1_path, 1).unwrap();
    let s0_id = project.scenes[0].id.clone();
    project.scenes[0].takes.push(DirectorTake {
        id: "t1".to_string(),
        scene_id: s0_id,
        video_path: take1_path.to_string_lossy().to_string(),
        seed: 1,
        duration_sec: 5,
        created_at: "2026-11-24T08:00:00Z".to_string(),
        thumbnail_path: None,
        is_draft: false,
        actual_duration_sec: None,
    });
    project.scenes[0].active_take_id = Some("t1".to_string());
    save_director_project(ws_str, project.clone()).unwrap();

    let assembled_path_str = assemble_director_video(ws_str, &project.id).unwrap();

    // Verify registration in config/library.json
    let lib_path = ws_path.join("config").join("library.json");
    assert!(lib_path.exists());
    let lib_data = fs::read_to_string(&lib_path).unwrap();
    let parsed: Value = serde_json::from_str(&lib_data).unwrap();
    let assets = parsed["assets"].as_array().expect("Assets must be an array");

    let found = assets.iter().find(|a| {
        a["path"].as_str() == Some(&assembled_path_str)
    });
    assert!(found.is_some(), "Assembled video must be registered in the Asset Library");
    let record = found.unwrap();
    assert_eq!(record["asset_type"].as_str(), Some("video"));
    assert!(record["prompt_ru"].as_str().unwrap().contains("Режиссёрский фильм: Final Masterpiece"));
}
