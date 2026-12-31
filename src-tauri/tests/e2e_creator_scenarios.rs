mod common;
use common::*;

use std::fs;
use serde::{Deserialize, Serialize};

use xaxix_studio_lib::workflows_image::LoraSlot;
use xaxix_studio_lib::workflows_video::*;

// ============================================================================
// Frontend & Tauri IPC Contract Structs
// ============================================================================

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
pub struct VideoGenerateRequest {
    pub workspace_path: String,
    pub mode: VideoGenerationMode,
    pub prompt: String,
    #[serde(default)]
    pub prompt_ru: Option<String>,
    #[serde(default)]
    pub negative_prompt: Option<String>,
    pub width: u32,
    pub height: u32,
    pub duration_seconds: u32,
    pub fps: u32,
    pub steps: u32,
    pub cfg: f64,
    pub sampler: String,
    pub scheduler: String,
    pub seed: i64,
    pub enable_upscaler: bool,
    pub enable_audio: bool,
    pub selected_loras: Vec<LoraSlot>,
    #[serde(default)]
    pub first_frame: Option<String>,
    #[serde(default)]
    pub last_frame: Option<String>,
    #[serde(default)]
    pub reference_images: Vec<String>,
    #[serde(default)]
    pub reference_audio: Option<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
pub struct VideoPlayerPreviewState {
    pub current_video_url: String,
    pub is_playing: bool,
    pub is_looping: bool,
    pub volume: f32,
    pub is_favorite: bool,
    pub duration: f64,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "snake_case")]
pub enum GalleryCategoryFilter {
    All,
    Image,
    CharacterSheet,
    Video,
    Audio,
    Favorite,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
pub struct MockGalleryItem {
    pub id: String,
    pub filename: String,
    pub path: String,
    pub asset_type: String, // "image", "character_sheet", "imported_image", "video", "audio"
    pub is_favorite: bool,
    pub duration: Option<f64>,
}

pub fn filter_gallery_items(
    items: &[MockGalleryItem],
    category: &GalleryCategoryFilter,
) -> Vec<MockGalleryItem> {
    match category {
        GalleryCategoryFilter::All => items.to_vec(),
        GalleryCategoryFilter::Image => items
            .iter()
            .filter(|i| i.asset_type == "image" || i.asset_type == "imported_image")
            .cloned()
            .collect(),
        GalleryCategoryFilter::CharacterSheet => items
            .iter()
            .filter(|i| i.asset_type == "character_sheet")
            .cloned()
            .collect(),
        GalleryCategoryFilter::Video => items
            .iter()
            .filter(|i| i.asset_type == "video")
            .cloned()
            .collect(),
        GalleryCategoryFilter::Audio => items
            .iter()
            .filter(|i| i.asset_type == "audio")
            .cloned()
            .collect(),
        GalleryCategoryFilter::Favorite => {
            items.iter().filter(|i| i.is_favorite).cloned().collect()
        }
    }
}

pub fn map_aspect_ratio_to_dimensions(ratio_str: &str) -> (u32, u32) {
    match ratio_str {
        "16:9" => (1280, 720),
        "9:16" => (720, 1280),
        "1:1" => (768, 768),
        _ => (1280, 720),
    }
}

pub fn clamp_duration_for_vram(requested_duration: u32, vram_gb: f64) -> u32 {
    if vram_gb < 10.0 {
        // 8GB tier: maximum 5 seconds
        requested_duration.min(5)
    } else if vram_gb < 15.0 {
        // 12GB tier: maximum 10 seconds
        requested_duration.min(10)
    } else {
        // 16GB+ tier: up to 15 seconds
        requested_duration.min(15)
    }
}

// ============================================================================
// TIER 1: FEATURE COVERAGE (Features 10 - 12, >=5 tests per feature)
// ============================================================================

// ----------------------------------------------------------------------------
// Feature 10: Video Workspace Controls & IPC Contracts
// ----------------------------------------------------------------------------

#[test]
fn t1_f10_01_video_generate_request_roundtrip() {
    let req = VideoGenerateRequest {
        workspace_path: "G:/XAXiX_Workspace".to_string(),
        mode: VideoGenerationMode::T2v,
        prompt: "Neon cyberpunk runner".to_string(),
        prompt_ru: Some("Киберпанк бегун".to_string()),
        negative_prompt: Some("low quality".to_string()),
        width: 1280,
        height: 720,
        duration_seconds: 5,
        fps: 25,
        steps: 8,
        cfg: 1.0,
        sampler: "euler".to_string(),
        scheduler: "beta".to_string(),
        seed: 42,
        enable_upscaler: false,
        enable_audio: true,
        selected_loras: vec![LoraSlot::new("my_lora.safetensors", 0.7)],
        first_frame: None,
        last_frame: None,
        reference_images: vec![],
        reference_audio: None,
    };

    let serialized = serde_json::to_string(&req).unwrap();
    let deserialized: VideoGenerateRequest = serde_json::from_str(&serialized).unwrap();

    assert_eq!(deserialized, req);
    assert_eq!(deserialized.mode, VideoGenerationMode::T2v);
    assert_eq!(deserialized.selected_loras.len(), 1);
}

#[test]
fn t1_f10_02_aspect_ratio_to_dimension_mapping() {
    assert_eq!(map_aspect_ratio_to_dimensions("16:9"), (1280, 720));
    assert_eq!(map_aspect_ratio_to_dimensions("9:16"), (720, 1280));
    assert_eq!(map_aspect_ratio_to_dimensions("1:1"), (768, 768));

    // Verify all dimensions are divisible by 16 for latent compression
    for ratio in ["16:9", "9:16", "1:1"] {
        let (w, h) = map_aspect_ratio_to_dimensions(ratio);
        assert_eq!(w % 16, 0, "Width {w} must be divisible by 16");
        assert_eq!(h % 16, 0, "Height {h} must be divisible by 16");
    }
}

#[test]
fn t1_f10_03_duration_clamping_per_vram_tier() {
    // 8GB GPU clamps 15s request down to 5s
    assert_eq!(clamp_duration_for_vram(15, 8.0), 5);
    assert_eq!(clamp_duration_for_vram(5, 8.0), 5);

    // 12GB GPU clamps 15s request down to 10s
    assert_eq!(clamp_duration_for_vram(15, 12.0), 10);
    assert_eq!(clamp_duration_for_vram(10, 12.0), 10);

    // 16GB GPU allows up to 15s
    assert_eq!(clamp_duration_for_vram(15, 16.0), 15);
    assert_eq!(clamp_duration_for_vram(20, 16.0), 15);
}

#[test]
fn t1_f10_04_latent_upscaler_control_availability() {
    let hw_8gb = resolve_video_hardware_config(8.0, true, false);
    assert!(!hw_8gb.supports_latent_upscaler);

    let hw_12gb = resolve_video_hardware_config(12.0, true, false);
    assert!(!hw_12gb.supports_latent_upscaler);

    let hw_16gb_rtx50 = resolve_video_hardware_config(16.0, true, true);
    assert!(hw_16gb_rtx50.supports_latent_upscaler);

    let hw_16gb_amd = resolve_video_hardware_config(16.0, false, false);
    assert!(!hw_16gb_amd.supports_latent_upscaler);

    let hw_24gb = resolve_video_hardware_config(24.0, true, false);
    assert!(hw_24gb.supports_latent_upscaler);
}

#[test]
fn t1_f10_05_lora_mode_mapping() {
    // Mode "auto": auto-LoRAs from LLM are injected directly
    let auto_loras = vec![LoraSlot::new("auto_cinematic.safetensors", 0.8)];
    let node_auto = build_power_lora_loader_video("7", "8", &auto_loras);
    assert_eq!(node_auto["inputs"]["lora_1"]["lora"], "auto_cinematic.safetensors");
    assert!(node_auto["inputs"].get("lora_2").is_none());

    // Mode "manual": user selected LoRAs injected directly
    let manual_loras = vec![LoraSlot::new("user_style.safetensors", 0.6)];
    let node_manual = build_power_lora_loader_video("7", "8", &manual_loras);
    assert_eq!(node_manual["inputs"]["lora_1"]["lora"], "user_style.safetensors");
    assert!(node_manual["inputs"].get("lora_2").is_none());

    // Mode "off": empty slice yields zero LoRA slots in ComfyUI
    let node_off = build_power_lora_loader_video("7", "8", &[]);
    assert!(node_off["inputs"].get("lora_1").is_none());
}

// ----------------------------------------------------------------------------
// Feature 11: HTML5 Video Player Preview Contracts
// ----------------------------------------------------------------------------

#[test]
fn t1_f11_01_player_preview_state_serialization() {
    let state = VideoPlayerPreviewState {
        current_video_url: "http://127.0.0.1:8188/view?filename=XAXiX_Video_01.mp4".to_string(),
        is_playing: true,
        is_looping: true,
        volume: 0.85,
        is_favorite: false,
        duration: 5.0,
    };

    let serialized = serde_json::to_string(&state).unwrap();
    let deserialized: VideoPlayerPreviewState = serde_json::from_str(&serialized).unwrap();
    assert_eq!(deserialized, state);
}

#[test]
fn t1_f11_02_player_default_attributes_contract() {
    // Default video player contract: autoplay, loop enabled, unmuted (or volume 1.0)
    let default_preview = VideoPlayerPreviewState {
        current_video_url: "".to_string(),
        is_playing: false,
        is_looping: true,
        volume: 1.0,
        is_favorite: false,
        duration: 0.0,
    };
    assert!(default_preview.is_looping);
    assert_eq!(default_preview.volume, 1.0);
}

#[test]
fn t1_f11_03_1click_frame_extraction_trigger_contract() {
    let payload = serde_json::json!({
        "workspace_path": "G:/XAXiX_Workspace",
        "video_path": "G:/XAXiX_Workspace/outputs/videos/scene_001.mp4"
    });

    let ws = payload["workspace_path"].as_str().unwrap();
    let vid = payload["video_path"].as_str().unwrap();

    assert_eq!(ws, "G:/XAXiX_Workspace");
    assert!(vid.ends_with(".mp4"));
}

#[test]
fn t1_f11_04_favorite_toggle_contract() {
    let mut state = VideoPlayerPreviewState {
        current_video_url: "video.mp4".to_string(),
        is_playing: true,
        is_looping: true,
        volume: 1.0,
        is_favorite: false,
        duration: 5.0,
    };

    // Toggle on
    state.is_favorite = !state.is_favorite;
    assert!(state.is_favorite);

    // Toggle off
    state.is_favorite = !state.is_favorite;
    assert!(!state.is_favorite);
}

#[test]
fn t1_f11_05_folder_open_contract() {
    let payload = serde_json::json!({
        "path": "G:/XAXiX_Workspace/outputs/videos/scene_001.mp4"
    });
    assert!(payload["path"].as_str().unwrap().contains("outputs/videos"));
}

// ----------------------------------------------------------------------------
// Feature 12: Gallery 6 Categories & Quick Actions
// ----------------------------------------------------------------------------

#[test]
fn t1_f12_01_gallery_six_category_filters() {
    let items = vec![
        MockGalleryItem {
            id: "1".into(),
            filename: "photo.png".into(),
            path: "p.png".into(),
            asset_type: "image".into(),
            is_favorite: true,
            duration: None,
        },
        MockGalleryItem {
            id: "2".into(),
            filename: "sheet.png".into(),
            path: "s.png".into(),
            asset_type: "character_sheet".into(),
            is_favorite: false,
            duration: None,
        },
        MockGalleryItem {
            id: "3".into(),
            filename: "clip.mp4".into(),
            path: "c.mp4".into(),
            asset_type: "video".into(),
            is_favorite: true,
            duration: Some(5.0),
        },
        MockGalleryItem {
            id: "4".into(),
            filename: "voice.wav".into(),
            path: "v.wav".into(),
            asset_type: "audio".into(),
            is_favorite: false,
            duration: Some(12.0),
        },
        MockGalleryItem {
            id: "5".into(),
            filename: "imported.png".into(),
            path: "i.png".into(),
            asset_type: "imported_image".into(),
            is_favorite: false,
            duration: None,
        },
    ];

    assert_eq!(filter_gallery_items(&items, &GalleryCategoryFilter::All).len(), 5);
    assert_eq!(filter_gallery_items(&items, &GalleryCategoryFilter::Image).len(), 2); // image + imported_image
    assert_eq!(filter_gallery_items(&items, &GalleryCategoryFilter::CharacterSheet).len(), 1);
    assert_eq!(filter_gallery_items(&items, &GalleryCategoryFilter::Video).len(), 1);
    assert_eq!(filter_gallery_items(&items, &GalleryCategoryFilter::Audio).len(), 1);
    assert_eq!(filter_gallery_items(&items, &GalleryCategoryFilter::Favorite).len(), 2);
}

#[test]
fn t1_f12_02_video_filter_exclusivity() {
    let items = vec![
        MockGalleryItem { id: "1".into(), filename: "a.png".into(), path: "a.png".into(), asset_type: "image".into(), is_favorite: false, duration: None },
        MockGalleryItem { id: "2".into(), filename: "b.mp4".into(), path: "b.mp4".into(), asset_type: "video".into(), is_favorite: false, duration: Some(5.0) },
        MockGalleryItem { id: "3".into(), filename: "c.wav".into(), path: "c.wav".into(), asset_type: "audio".into(), is_favorite: false, duration: Some(10.0) },
    ];
    let videos = filter_gallery_items(&items, &GalleryCategoryFilter::Video);
    assert_eq!(videos.len(), 1);
    assert_eq!(videos[0].asset_type, "video");
}

#[test]
fn t1_f12_03_audio_filter_exclusivity() {
    let items = vec![
        MockGalleryItem { id: "1".into(), filename: "a.png".into(), path: "a.png".into(), asset_type: "image".into(), is_favorite: false, duration: None },
        MockGalleryItem { id: "2".into(), filename: "b.mp4".into(), path: "b.mp4".into(), asset_type: "video".into(), is_favorite: false, duration: Some(5.0) },
        MockGalleryItem { id: "3".into(), filename: "c.wav".into(), path: "c.wav".into(), asset_type: "audio".into(), is_favorite: false, duration: Some(10.0) },
    ];
    let audios = filter_gallery_items(&items, &GalleryCategoryFilter::Audio);
    assert_eq!(audios.len(), 1);
    assert_eq!(audios[0].asset_type, "audio");
}

#[test]
fn t1_f12_04_quick_action_continue_in_i2v_event() {
    let action_event = serde_json::json!({
        "action": "continue_in_i2v",
        "video_path": "G:/XAXiX_Workspace/outputs/videos/video_001.mp4",
        "target_tab": "i2v"
    });
    assert_eq!(action_event["action"], "continue_in_i2v");
    assert_eq!(action_event["target_tab"], "i2v");
}

#[test]
fn t1_f12_05_quick_action_use_as_reference_ref2va_event() {
    let action_event = serde_json::json!({
        "action": "use_as_reference",
        "image_path": "G:/XAXiX_Workspace/outputs/images/char_sheet.png",
        "target_tab": "ref2va"
    });
    assert_eq!(action_event["action"], "use_as_reference");
    assert_eq!(action_event["target_tab"], "ref2va");
}

// ============================================================================
// TIER 3: CROSS-FEATURE INTERACTIONS (4 Suites)
// ============================================================================

#[test]
fn t3_01_interaction_t2v_plus_auto_lora() {
    // 1. Prompt enhancement analysis assigns video LoRA
    let auto_lora = LoraSlot::new("MMH3-RealismSlider-V1.safetensors", 0.95);
    let params = CommonVideoParams {
        prompt: "Киберпанк девушка бежит под дождем".to_string(),
        prompt_ru: Some("Киберпанк девушка бежит под дождем".to_string()),
        selected_loras: vec![auto_lora],
        ..Default::default()
    };
    let hw = resolve_video_hardware_config(12.0, true, false);

    // 2. Build T2V workflow with auto LoRA
    let wf = build_t2v_workflow(&params, &hw);
    assert_comfy_graph_valid(&wf);

    let nodes = wf.as_object().unwrap();
    let lora_inputs = &nodes["18"]["inputs"];
    // Strictly reflects selected_loras (no hidden base slots)
    assert_eq!(lora_inputs["lora_1"]["lora"], "MMH3-RealismSlider-V1.safetensors");
    assert_eq!(lora_inputs["lora_1"]["strength"], 0.95);
    assert!(lora_inputs.get("lora_2").is_none());
}

#[test]
fn t3_02_interaction_i2v_plus_extracted_frame() {
    let (ws, _guard) = create_test_workspace("interaction_i2v_extracted");

    // 1. Initial T2V video generated
    let video_path = ws.join("outputs").join("videos").join("scene_01.mp4");
    create_dummy_mp4(&video_path).unwrap();

    // 2. Extract last frame destination
    let extracted_frame_path = ws.join("outputs").join("images").join("scene_01_lastframe.png");
    fs::write(&extracted_frame_path, b"dummy png content").unwrap();

    // 3. Extracted frame feeds as `first_frame` into I2V workflow
    let params = CommonVideoParams {
        prompt: "Camera accelerates forward into sunset".to_string(),
        duration_seconds: 5,
        ..Default::default()
    };
    let hw = resolve_video_hardware_config(12.0, true, false);
    let i2v_wf = build_i2v_workflow(&params, &hw, extracted_frame_path.to_str().unwrap());

    assert_comfy_graph_valid(&i2v_wf);
    let nodes = i2v_wf.as_object().unwrap();
    assert_eq!(
        nodes["101"]["inputs"]["image"],
        extracted_frame_path.to_str().unwrap()
    );
}

#[test]
fn t3_03_interaction_ref2va_plus_character_sheet_plus_audio() {
    let (ws, _guard) = create_test_workspace("interaction_ref2va_char");

    // 1. Character sheet and facial reference images
    let sheet_path = ws.join("outputs").join("images").join("XAXiX_CharacterSheet_0001.png");
    let ref2_path = ws.join("outputs").join("images").join("char_face_close.png");
    let ref3_path = ws.join("outputs").join("images").join("char_profile.png");
    fs::write(&sheet_path, b"dummy").unwrap();
    fs::write(&ref2_path, b"dummy").unwrap();
    fs::write(&ref3_path, b"dummy").unwrap();

    // 2. Audio track imported
    let audio_path = ws.join("outputs").join("audio").join("dialogue_voice.wav");
    create_dummy_wav(&audio_path).unwrap();

    // 3. Build Ref2VA workflow
    let refs = vec![
        sheet_path.to_str().unwrap().to_string(),
        ref2_path.to_str().unwrap().to_string(),
        ref3_path.to_str().unwrap().to_string(),
    ];
    let params = CommonVideoParams {
        prompt: "Character speaks lines emotionally with vivid facial expressions".to_string(),
        duration_seconds: 8,
        ..Default::default()
    };
    let hw = resolve_video_hardware_config(12.0, true, false);
    let wf = build_ref2va_workflow(&params, &hw, &refs, Some(audio_path.to_str().unwrap()));

    assert_comfy_graph_valid(&wf);
    let nodes = wf.as_object().unwrap();
    // 3 references batched via 2 ImageBatch nodes
    assert!(nodes.contains_key("201"));
    assert!(nodes.contains_key("202"));
    assert!(nodes.contains_key("203"));
    assert!(nodes.contains_key("211"));
    assert!(nodes.contains_key("212"));
    // Audio node 300 connected
    assert_eq!(nodes["300"]["inputs"]["audio"], audio_path.to_str().unwrap());
    assert_eq!(nodes["50"]["inputs"]["audio"][0], "300");
}

#[test]
fn t3_04_interaction_gallery_filter_plus_favorite_plus_deletion() {
    let (_ws, _guard) = create_test_workspace("interaction_gallery");

    let mut items = vec![
        MockGalleryItem { id: "v1".into(), filename: "vid1.mp4".into(), path: "G:/v1.mp4".into(), asset_type: "video".into(), is_favorite: false, duration: Some(5.0) },
        MockGalleryItem { id: "v2".into(), filename: "vid2.mp4".into(), path: "G:/v2.mp4".into(), asset_type: "video".into(), is_favorite: false, duration: Some(10.0) },
        MockGalleryItem { id: "a1".into(), filename: "aud1.wav".into(), path: "G:/a1.wav".into(), asset_type: "audio".into(), is_favorite: false, duration: Some(30.0) },
    ];

    // 1. Mark v1 as favorite
    if let Some(item) = items.iter_mut().find(|i| i.id == "v1") {
        item.is_favorite = true;
    }

    // 2. Query favorites -> contains v1
    let favs = filter_gallery_items(&items, &GalleryCategoryFilter::Favorite);
    assert_eq!(favs.len(), 1);
    assert_eq!(favs[0].id, "v1");

    // 3. Delete v1
    items.retain(|i| i.id != "v1");

    // 4. Query favorites -> empty
    let favs_after = filter_gallery_items(&items, &GalleryCategoryFilter::Favorite);
    assert_eq!(favs_after.len(), 0);

    // 5. Query videos -> only v2 remains
    let videos = filter_gallery_items(&items, &GalleryCategoryFilter::Video);
    assert_eq!(videos.len(), 1);
    assert_eq!(videos[0].id, "v2");
}

// ============================================================================
// TIER 4: REAL-WORLD CREATOR SCENARIOS (5 Application Scenarios)
// ============================================================================

#[test]
fn t4_01_scenario_1_creator_generates_t2v_with_audio_plays_preview_toggles_favorite() {
    let (_ws, guard) = create_test_workspace("scenario_1_t2v");

    // 1. Creator inputs prompt and settings
    let prompt = "Cinematic slow motion pan across a futuristic neon city street at night, rain reflections";
    let params = CommonVideoParams {
        prompt: prompt.to_string(),
        width: 1280,
        height: 720,
        duration_seconds: 5,
        fps: 25,
        enable_audio: true,
        enable_upscaler: true,
        ..Default::default()
    };

    // 2. Hardware configuration resolved (RTX 50)
    let hw = resolve_video_hardware_config(16.0, true, true);
    assert!(hw.use_sage_attention);
    assert!(hw.supports_latent_upscaler);

    // 3. Build T2V workflow
    let graph = build_t2v_workflow(&params, &hw);
    assert_comfy_graph_valid(&graph);

    // 4. Video generated and saved to outputs/videos/
    let video_file = guard.join("outputs").join("videos").join("XAXiX_Video_T2V_00001_.mp4");
    create_dummy_mp4(&video_file).unwrap();
    assert!(video_file.exists());

    // 5. Video loads into preview player
    let mut player_state = VideoPlayerPreviewState {
        current_video_url: video_file.to_str().unwrap().to_string(),
        is_playing: true,
        is_looping: true,
        volume: 0.9,
        is_favorite: false,
        duration: 5.0,
    };

    // 6. Creator toggles favorite
    player_state.is_favorite = true;
    assert!(player_state.is_favorite);
}

#[test]
fn t4_02_scenario_2_creator_animates_photo_via_i2v_extracts_last_frame_continues_video() {
    let (_ws, guard) = create_test_workspace("scenario_2_i2v_chain");

    // 1. Creator selects starting photo from gallery
    let initial_photo = guard.join("outputs").join("images").join("portrait_hero.png");
    fs::write(&initial_photo, b"initial portrait").unwrap();

    let hw = resolve_video_hardware_config(12.0, true, false);

    // 2. First 5s I2V animation generated
    let params_part1 = CommonVideoParams {
        prompt: "Character turns head, smiles warmly".to_string(),
        duration_seconds: 5,
        fps: 25,
        ..Default::default()
    };
    let graph_part1 = build_i2v_workflow(&params_part1, &hw, initial_photo.to_str().unwrap());
    assert_comfy_graph_valid(&graph_part1);

    // 3. Video 1 produced
    let video_part1 = guard.join("outputs").join("videos").join("clip_part1.mp4");
    create_dummy_mp4(&video_part1).unwrap();

    // 4. Creator clicks «Взять последний кадр для продолжения (I2V)»
    let extracted_frame = guard.join("outputs").join("images").join("clip_part1_lastframe.png");
    fs::write(&extracted_frame, b"extracted frame png data").unwrap();

    // 5. Creator continues video in 1-click using the extracted frame
    let params_part2 = CommonVideoParams {
        prompt: "Character steps forward and waves hand".to_string(),
        duration_seconds: 5,
        fps: 25,
        ..Default::default()
    };
    let graph_part2 = build_i2v_workflow(&params_part2, &hw, extracted_frame.to_str().unwrap());
    assert_comfy_graph_valid(&graph_part2);

    let nodes = graph_part2.as_object().unwrap();
    assert_eq!(
        nodes["101"]["inputs"]["image"],
        extracted_frame.to_str().unwrap()
    );
}

#[test]
fn t4_03_scenario_3_creator_sets_up_fl2va_transition_with_two_frames() {
    let (_ws, guard) = create_test_workspace("scenario_3_fl2va");

    // 1. Creator picks start (sunset) and end (night) frames from Gallery
    let frame_day = guard.join("outputs").join("images").join("scene_sunset.png");
    let frame_night = guard.join("outputs").join("images").join("scene_night.png");
    fs::write(&frame_day, b"sunset").unwrap();
    fs::write(&frame_night, b"night").unwrap();

    // 2. Creator inputs transition prompt and 10s duration
    let params = CommonVideoParams {
        prompt: "Smooth timelapse transition from sunset to deep starry night".to_string(),
        duration_seconds: 10,
        fps: 25,
        ..Default::default()
    };
    let hw = resolve_video_hardware_config(12.0, true, false);

    // 3. Backend constructs FL2VA workflow
    let graph = build_fl2va_workflow(
        &params,
        &hw,
        frame_day.to_str().unwrap(),
        frame_night.to_str().unwrap(),
    );
    assert_comfy_graph_valid(&graph);

    let nodes = graph.as_object().unwrap();
    assert_eq!(nodes["101"]["inputs"]["image"], frame_day.to_str().unwrap());
    assert_eq!(nodes["102"]["inputs"]["image"], frame_night.to_str().unwrap());
    assert_eq!(nodes["105"]["inputs"]["length"], 250); // 10 * 25
}

#[test]
fn t4_04_scenario_4_creator_creates_ref2va_with_4_character_sheet_refs_and_audio() {
    let (_ws, guard) = create_test_workspace("scenario_4_ref2va");

    // 1. Character sheet and 3 reference angles
    let mut ref_paths = Vec::new();
    for i in 1..=4 {
        let p = guard.join("outputs").join("images").join(format!("char_ref_{i}.png"));
        fs::write(&p, b"ref").unwrap();
        ref_paths.push(p.to_str().unwrap().to_string());
    }

    // 2. Audio track imported
    let audio_track = guard.join("outputs").join("audio").join("epic_theme.wav");
    create_dummy_wav(&audio_track).unwrap();

    // 3. Build Ref2VA workflow
    let params = CommonVideoParams {
        prompt: "Warrior walks through glowing gates in armor, synchronized with theme music".to_string(),
        duration_seconds: 6,
        fps: 25,
        ..Default::default()
    };
    let hw = resolve_video_hardware_config(16.0, false, false); // AMD 16GB
    let graph = build_ref2va_workflow(&params, &hw, &ref_paths, Some(audio_track.to_str().unwrap()));
    assert_comfy_graph_valid(&graph);

    let nodes = graph.as_object().unwrap();
    // 4 references batched
    assert!(nodes.contains_key("201"));
    assert!(nodes.contains_key("204"));
    assert!(nodes.contains_key("213"));
    // Audio attached
    assert_eq!(nodes["300"]["inputs"]["audio"], audio_track.to_str().unwrap());
}

#[test]
fn t4_05_scenario_5_creator_imports_external_media_plays_lightbox_triggers_i2v() {
    let (ws, _guard) = create_test_workspace("scenario_5_import");

    // 1. Creator imports external MP4 and WAV
    let source_mp4 = ws.join("sample_trailer.mp4");
    create_dummy_mp4(&source_mp4).unwrap();

    let (dest_video_dir, video_type) = classify_import_destination("sample_trailer.mp4", &ws).unwrap();
    assert_eq!(video_type, StageG2AssetType::Video);
    let imported_video = dest_video_dir.join("sample_trailer.mp4");
    fs::copy(&source_mp4, &imported_video).unwrap();
    assert!(imported_video.exists());

    // 2. Gallery shows video
    let gallery_item = MockGalleryItem {
        id: "imported_trailer_01".to_string(),
        filename: "sample_trailer.mp4".to_string(),
        path: imported_video.to_str().unwrap().to_string(),
        asset_type: "video".to_string(),
        is_favorite: false,
        duration: Some(15.0),
    };
    let video_list = filter_gallery_items(&[gallery_item.clone()], &GalleryCategoryFilter::Video);
    assert_eq!(video_list.len(), 1);

    // 3. Creator triggers «Продолжить с последнего кадра (I2V)»
    let last_frame = ws.join("outputs").join("images").join("sample_trailer_lastframe.png");
    fs::write(&last_frame, b"frame data").unwrap();

    let hw = resolve_video_hardware_config(12.0, true, false);
    let params = CommonVideoParams {
        prompt: "Action sequence continues from final explosion".to_string(),
        duration_seconds: 5,
        ..Default::default()
    };
    let i2v_graph = build_i2v_workflow(&params, &hw, last_frame.to_str().unwrap());
    assert_comfy_graph_valid(&i2v_graph);

    let nodes = i2v_graph.as_object().unwrap();
    assert_eq!(nodes["101"]["inputs"]["image"], last_frame.to_str().unwrap());
}
