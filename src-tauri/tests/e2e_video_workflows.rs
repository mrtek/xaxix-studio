mod common;
use common::*;

use xaxix_studio_lib::workflows_image::LoraSlot;
use xaxix_studio_lib::workflows_video::*;

// ============================================================================
// TIER 1: FEATURE COVERAGE (Features 1 - 6, >=5 tests per feature)
// ============================================================================

// ----------------------------------------------------------------------------
// Feature 1: Singularity V2 Checkpoint & Hardware Quantization Matrix
// ----------------------------------------------------------------------------

#[test]
fn t1_f1_01_8gb_hardware_preset_resolution() {
    let hw = resolve_video_hardware_config(8.0, true, false);
    assert_eq!(hw.unet_filename, UNET_SINGULARITY_V2_Q3_K_M);
    assert_eq!(hw.text_encoder_filename, TEXT_ENCODER_QWEN3_VL_Q4_K);
    assert!(hw.text_encoder_offload_cpu, "8GB tier must offload text encoder to CPU");
    assert!(!hw.auto_unload_text_encoder);
    assert!(!hw.use_sage_attention, "8GB tier must not enable SageAttention");
    assert!(!hw.supports_latent_upscaler, "8GB tier must not enable latent upscaler");
}

#[test]
fn t1_f1_02_12gb_hardware_preset_resolution() {
    let hw = resolve_video_hardware_config(12.0, true, false);
    assert_eq!(hw.unet_filename, UNET_SINGULARITY_V2_Q4_K_M);
    assert_eq!(hw.text_encoder_filename, TEXT_ENCODER_QWEN3_VL_Q4_K);
    assert!(!hw.text_encoder_offload_cpu, "12GB tier should not offload to CPU");
    assert!(hw.auto_unload_text_encoder, "12GB tier must auto-unload text encoder");
    assert!(!hw.use_sage_attention);
    assert!(!hw.supports_latent_upscaler);
}

#[test]
fn t1_f1_03_16gb_rtx50_hardware_preset_resolution() {
    let hw = resolve_video_hardware_config(16.0, true, true);
    assert_eq!(hw.unet_filename, UNET_SINGULARITY_V2_Q5_K_M);
    assert_eq!(hw.text_encoder_filename, TEXT_ENCODER_QWEN3_VL_NVFP4);
    assert!(!hw.text_encoder_offload_cpu);
    assert!(hw.auto_unload_text_encoder);
    assert!(hw.use_sage_attention, "RTX 50 must enable SageAttention");
    assert!(hw.supports_latent_upscaler, "16GB RTX 50 must support Latent Upscaler");
}

#[test]
fn t1_f1_04_16gb_amd_hardware_preset_resolution() {
    let hw = resolve_video_hardware_config(16.0, false, false);
    assert_eq!(hw.unet_filename, UNET_SINGULARITY_V2_Q5_K_M);
    assert_eq!(
        hw.text_encoder_filename, TEXT_ENCODER_QWEN3_VL_Q4_K,
        "AMD GPUs must strictly use Q4_K, never NVFP4"
    );
    assert!(!hw.text_encoder_offload_cpu);
    assert!(hw.auto_unload_text_encoder);
    assert!(
        !hw.use_sage_attention,
        "AMD GPUs must strictly disable SageAttention"
    );
    assert!(!hw.supports_latent_upscaler);
}

#[test]
fn t1_f1_05_16gb_pre_rtx50_nvidia_hardware_preset_resolution() {
    let hw = resolve_video_hardware_config(16.0, true, false);
    assert_eq!(hw.unet_filename, UNET_SINGULARITY_V2_Q5_K_M);
    assert_eq!(
        hw.text_encoder_filename, TEXT_ENCODER_QWEN3_VL_Q4_K,
        "Pre-RTX 50 NVIDIA GPUs must use Q4_K rather than NVFP4"
    );
    assert!(!hw.use_sage_attention);
    assert!(!hw.supports_latent_upscaler);
}

#[test]
fn t1_f1_06_24gb_high_vram_hardware_preset_resolution() {
    // 24GB on RTX 50
    let hw_rtx50 = resolve_video_hardware_config(24.0, true, true);
    assert_eq!(hw_rtx50.unet_filename, UNET_SINGULARITY_V2_INT8);
    assert_eq!(hw_rtx50.text_encoder_filename, TEXT_ENCODER_QWEN3_VL_NVFP4);
    assert!(hw_rtx50.supports_latent_upscaler);
    assert!(hw_rtx50.use_sage_attention);

    // 24GB on AMD or older NVIDIA
    let hw_other = resolve_video_hardware_config(32.0, false, false);
    assert_eq!(hw_other.unet_filename, UNET_SINGULARITY_V2_INT8);
    assert_eq!(hw_other.text_encoder_filename, TEXT_ENCODER_QWEN3_VL_FP8);
    assert!(hw_other.supports_latent_upscaler);
    assert!(!hw_other.use_sage_attention);
}

#[test]
fn t1_f1_07_unet_loader_type_distinction() {
    let gguf_loader = build_video_unet_loader(UNET_SINGULARITY_V2_Q4_K_M);
    assert_eq!(gguf_loader["class_type"], "UnetLoaderGGUF");
    assert_eq!(
        gguf_loader["inputs"]["unet_name"],
        UNET_SINGULARITY_V2_Q4_K_M
    );

    let safetensors_loader = build_video_unet_loader(UNET_SINGULARITY_V2_INT8);
    assert_eq!(safetensors_loader["class_type"], "UNETLoader");
    assert_eq!(
        safetensors_loader["inputs"]["unet_name"],
        UNET_SINGULARITY_V2_INT8
    );
    assert_eq!(safetensors_loader["inputs"]["weight_dtype"], "default");
}

// ----------------------------------------------------------------------------
// Feature 2: Dynamic Power LoRA Loader Video
// ----------------------------------------------------------------------------

#[test]
fn t1_f2_01_base_slots_always_on() {
    // No hidden always-on injection when empty slice is passed
    let empty_node = build_power_lora_loader_video("7", "8", &[]);
    assert_eq!(empty_node["class_type"], "Power Lora Loader (rgthree)");
    assert!(empty_node["inputs"].get("lora_1").is_none());

    // Explicit base LoRAs passed from UI map 1:1 to lora_1..3
    let explicit_base = vec![
        LoraSlot::new(ALWAYS_ON_LORA_TURBO, ALWAYS_ON_LORA_TURBO_WEIGHT),
        LoraSlot::new(ALWAYS_ON_LORA_REALISM, ALWAYS_ON_LORA_REALISM_WEIGHT),
        LoraSlot::new(ALWAYS_ON_LORA_MYSTIC, ALWAYS_ON_LORA_MYSTIC_WEIGHT),
    ];
    let node = build_power_lora_loader_video("7", "8", &explicit_base);
    let inputs = &node["inputs"];
    assert_eq!(inputs["lora_1"]["lora"], ALWAYS_ON_LORA_TURBO);
    assert_eq!(inputs["lora_1"]["strength"], ALWAYS_ON_LORA_TURBO_WEIGHT);
    assert_eq!(inputs["lora_1"]["on"], true);

    assert_eq!(inputs["lora_2"]["lora"], ALWAYS_ON_LORA_REALISM);
    assert_eq!(inputs["lora_2"]["strength"], ALWAYS_ON_LORA_REALISM_WEIGHT);
    assert_eq!(inputs["lora_2"]["on"], true);

    assert_eq!(inputs["lora_3"]["lora"], ALWAYS_ON_LORA_MYSTIC);
    assert_eq!(inputs["lora_3"]["strength"], ALWAYS_ON_LORA_MYSTIC_WEIGHT);
    assert_eq!(inputs["lora_3"]["on"], true);
}

#[test]
fn t1_f2_02_custom_loras_appended_to_slots() {
    let user_loras = vec![
        LoraSlot::new("video_cinematic_lut.safetensors", 0.75),
        LoraSlot::new("cyberpunk_neon_glow.safetensors", 0.85),
    ];
    let node = build_power_lora_loader_video("7", "8", &user_loras);
    let inputs = &node["inputs"];

    assert_eq!(inputs["lora_1"]["lora"], "video_cinematic_lut.safetensors");
    assert_eq!(inputs["lora_1"]["strength"], 0.75);
    assert_eq!(inputs["lora_1"]["on"], true);

    assert_eq!(inputs["lora_2"]["lora"], "cyberpunk_neon_glow.safetensors");
    assert_eq!(inputs["lora_2"]["strength"], 0.85);
    assert_eq!(inputs["lora_2"]["on"], true);
    assert!(inputs.get("lora_3").is_none());
}

#[test]
fn t1_f2_03_disabled_lora_slot_handling() {
    let mut disabled_lora = LoraSlot::new("disabled_effect.safetensors", 0.5);
    disabled_lora.on = false;

    let node = build_power_lora_loader_video("7", "8", &[disabled_lora]);
    let inputs = &node["inputs"];

    assert_eq!(inputs["lora_1"]["lora"], "disabled_effect.safetensors");
    assert_eq!(inputs["lora_1"]["on"], false);
}

#[test]
fn t1_f2_04_override_always_on_lora_weight() {
    let custom_turbo = LoraSlot::new(ALWAYS_ON_LORA_TURBO, 0.6);
    let node = build_power_lora_loader_video("7", "8", &[custom_turbo]);
    let inputs = &node["inputs"];

    assert_eq!(inputs["lora_1"]["lora"], ALWAYS_ON_LORA_TURBO);
    assert_eq!(inputs["lora_1"]["strength"], 0.6);
    assert!(inputs.get("lora_2").is_none());
}

#[test]
fn t1_f2_05_widget_and_terminal_add_lora() {
    let node = build_power_lora_loader_video("7", "8", &[]);
    let inputs = &node["inputs"];
    assert!(inputs.get("PowerLoraLoaderHeaderWidget").is_some());
    assert_eq!(inputs["➕ Add Lora"], "");
}

#[test]
fn t1_f2_06_power_lora_model_and_clip_wiring() {
    let node = build_power_lora_loader_video("custom_model_node", "custom_clip_node", &[]);
    let inputs = &node["inputs"];
    assert_eq!(inputs["model"][0], "custom_model_node");
    assert_eq!(inputs["model"][1], 0);
    assert_eq!(inputs["clip"][0], "custom_clip_node");
    assert_eq!(inputs["clip"][1], 0);
}

// ----------------------------------------------------------------------------
// Feature 3: Text-to-Video (T2V) Pipeline
// ----------------------------------------------------------------------------

#[test]
fn t1_f3_01_t2v_graph_structural_validity() {
    let params = CommonVideoParams {
        prompt: "Cinematic drone shot flying through a stormy neon cityscape".to_string(),
        negative_prompt: Some("blurry, low quality".to_string()),
        duration_seconds: 5,
        fps: 25,
        ..Default::default()
    };
    let hw = resolve_video_hardware_config(12.0, true, false);
    let graph = build_t2v_workflow(&params, &hw);

    assert_comfy_graph_valid(&graph);
}

#[test]
fn t1_f3_02_t2v_empty_latent_dimensions() {
    let params = CommonVideoParams {
        prompt: "A majestic dragon soaring above clouds".to_string(),
        width: 1280,
        height: 720,
        duration_seconds: 10,
        fps: 25,
        ..Default::default()
    };
    let hw = resolve_video_hardware_config(12.0, true, false);
    let graph = build_t2v_workflow(&params, &hw);
    let nodes = graph.as_object().unwrap();

    let latent_node = &nodes["36"]["inputs"];
    assert_eq!(latent_node["width"], 1280);
    assert_eq!(latent_node["height"], 720);
    assert_eq!(
        latent_node["length"], 250,
        "Total latent frames must equal duration_seconds * fps (10 * 25 = 250)"
    );
    assert_eq!(latent_node["batch_size"], 1);
}

#[test]
fn t1_f3_03_t2v_audio_settings_in_video_combine() {
    let params = CommonVideoParams {
        prompt: "Concert stage with flashing lights and cheering crowd".to_string(),
        enable_audio: true,
        fps: 30,
        ..Default::default()
    };
    let hw = resolve_video_hardware_config(12.0, true, false);
    let graph = build_t2v_workflow(&params, &hw);
    let nodes = graph.as_object().unwrap();

    let combine = &nodes["50"]["inputs"];
    assert_eq!(combine["format"], "video/h264-mp4");
    assert_eq!(combine["frame_rate"], 30);
    assert_eq!(combine["audio_sample_rate"], 32000);
    assert_eq!(combine["audio_channels"], "stereo");
}

#[test]
fn t1_f3_04_t2v_latent_upscaler_enabled_on_supported_gpu() {
    let params = CommonVideoParams {
        prompt: "Hyperrealistic crystal palace gleaming in sunlight".to_string(),
        enable_upscaler: true,
        ..Default::default()
    };
    let hw = resolve_video_hardware_config(16.0, true, true); // RTX 50 supports upscaler
    let graph = build_t2v_workflow(&params, &hw);
    let nodes = graph.as_object().unwrap();

    assert!(nodes.contains_key("40"), "LatentUpscaleBy node 40 must exist");
    assert_eq!(nodes["40"]["class_type"], "LatentUpscaleBy");
    assert!(nodes.contains_key("41"), "Refinement KSampler node 41 must exist");

    // VAEDecode node 12 receives samples from refinement KSampler 41
    assert_eq!(nodes["12"]["inputs"]["samples"][0], "41");
    assert_comfy_graph_valid(&graph);
}

#[test]
fn t1_f3_05_t2v_latent_upscaler_ignored_on_unsupported_gpu() {
    let params = CommonVideoParams {
        prompt: "Simple low-VRAM animation".to_string(),
        enable_upscaler: true,
        ..Default::default()
    };
    let hw = resolve_video_hardware_config(12.0, true, false); // 12GB does not support upscaler
    let graph = build_t2v_workflow(&params, &hw);
    let nodes = graph.as_object().unwrap();

    assert!(!nodes.contains_key("40"), "Upscaler node 40 should be absent");
    assert!(!nodes.contains_key("41"), "Upscaler node 41 should be absent");
    // VAEDecode node 12 receives samples directly from base KSampler 11
    assert_eq!(nodes["12"]["inputs"]["samples"][0], "11");
    assert_comfy_graph_valid(&graph);
}

// ----------------------------------------------------------------------------
// Feature 4: Image-to-Video (I2V) Pipeline
// ----------------------------------------------------------------------------

#[test]
fn t1_f4_01_i2v_graph_structural_validity() {
    let params = CommonVideoParams {
        prompt: "The portrait subject smiles and blinks slowly".to_string(),
        duration_seconds: 5,
        fps: 25,
        ..Default::default()
    };
    let hw = resolve_video_hardware_config(12.0, true, false);
    let graph = build_i2v_workflow(&params, &hw, "G:/XAXiX_Workspace/outputs/images/portrait.png");

    assert_comfy_graph_valid(&graph);
}

#[test]
fn t1_f4_02_i2v_start_frame_node() {
    let params = CommonVideoParams::default();
    let hw = resolve_video_hardware_config(12.0, true, false);
    let frame_path = "G:/XAXiX_Workspace/outputs/images/my_start_frame.png";
    let graph = build_i2v_workflow(&params, &hw, frame_path);
    let nodes = graph.as_object().unwrap();

    assert!(nodes.contains_key("101"), "LoadImage node 101 missing");
    assert_eq!(nodes["101"]["class_type"], "LoadImage");
    assert_eq!(nodes["101"]["inputs"]["image"], frame_path);
}

#[test]
fn t1_f4_03_i2v_vae_encode_start_frame() {
    let params = CommonVideoParams::default();
    let hw = resolve_video_hardware_config(12.0, true, false);
    let graph = build_i2v_workflow(&params, &hw, "frame.png");
    let nodes = graph.as_object().unwrap();

    assert!(nodes.contains_key("102"), "VAEEncode node 102 missing");
    assert_eq!(nodes["102"]["class_type"], "VAEEncode");
    assert_eq!(nodes["102"]["inputs"]["pixels"][0], "101");
    assert_eq!(nodes["102"]["inputs"]["vae"][0], "9");
}

#[test]
fn t1_f4_04_i2v_image_to_video_conditioning() {
    let params = CommonVideoParams {
        width: 1280,
        height: 720,
        duration_seconds: 6,
        fps: 25,
        ..Default::default()
    };
    let hw = resolve_video_hardware_config(12.0, true, false);
    let graph = build_i2v_workflow(&params, &hw, "frame.png");
    let nodes = graph.as_object().unwrap();

    assert!(nodes.contains_key("103"), "MiniMaxImageToVideo node 103 missing");
    let cond = &nodes["103"]["inputs"];
    assert_eq!(cond["positive"][0], "4");
    assert_eq!(cond["negative"][0], "5");
    assert_eq!(cond["vae"][0], "9");
    assert_eq!(cond["pixels"][0], "101");
    assert_eq!(cond["width"], 1280);
    assert_eq!(cond["height"], 720);
    assert_eq!(cond["length"], 150); // 6 * 25
}

#[test]
fn t1_f4_05_i2v_ksampler_latent_wiring() {
    let params = CommonVideoParams::default();
    let hw = resolve_video_hardware_config(12.0, true, false);
    let graph = build_i2v_workflow(&params, &hw, "frame.png");
    let nodes = graph.as_object().unwrap();

    let ksampler = &nodes["11"]["inputs"];
    assert_eq!(ksampler["positive"][0], "103");
    assert_eq!(ksampler["latent_image"][0], "103");
    assert_eq!(ksampler["latent_image"][1], 2);
}

// ----------------------------------------------------------------------------
// Feature 5: First-Last Frame (FL2VA) Pipeline
// ----------------------------------------------------------------------------

#[test]
fn t1_f5_01_fl2va_graph_structural_validity() {
    let params = CommonVideoParams {
        prompt: "Smooth morphing transition between morning and twilight".to_string(),
        duration_seconds: 5,
        fps: 25,
        ..Default::default()
    };
    let hw = resolve_video_hardware_config(12.0, true, false);
    let graph = build_fl2va_workflow(
        &params,
        &hw,
        "G:/workspace/frame_start.png",
        "G:/workspace/frame_end.png",
    );

    assert_comfy_graph_valid(&graph);
}

#[test]
fn t1_f5_02_fl2va_dual_load_image_nodes() {
    let params = CommonVideoParams::default();
    let hw = resolve_video_hardware_config(12.0, true, false);
    let graph = build_fl2va_workflow(&params, &hw, "start.png", "end.png");
    let nodes = graph.as_object().unwrap();

    assert!(nodes.contains_key("101"), "First frame LoadImage 101 missing");
    assert_eq!(nodes["101"]["inputs"]["image"], "start.png");

    assert!(nodes.contains_key("102"), "Last frame LoadImage 102 missing");
    assert_eq!(nodes["102"]["inputs"]["image"], "end.png");
}

#[test]
fn t1_f5_03_fl2va_dual_vae_encode_nodes() {
    let params = CommonVideoParams::default();
    let hw = resolve_video_hardware_config(12.0, true, false);
    let graph = build_fl2va_workflow(&params, &hw, "start.png", "end.png");
    let nodes = graph.as_object().unwrap();

    assert!(nodes.contains_key("103"), "First frame VAEEncode 103 missing");
    assert_eq!(nodes["103"]["inputs"]["pixels"][0], "101");
    assert_eq!(nodes["103"]["inputs"]["vae"][0], "9");

    assert!(nodes.contains_key("104"), "Last frame VAEEncode 104 missing");
    assert_eq!(nodes["104"]["inputs"]["pixels"][0], "102");
    assert_eq!(nodes["104"]["inputs"]["vae"][0], "9");
}

#[test]
fn t1_f5_04_fl2va_conditioning_node() {
    let params = CommonVideoParams {
        duration_seconds: 8,
        fps: 25,
        ..Default::default()
    };
    let hw = resolve_video_hardware_config(12.0, true, false);
    let graph = build_fl2va_workflow(&params, &hw, "start.png", "end.png");
    let nodes = graph.as_object().unwrap();

    assert!(
        nodes.contains_key("105"),
        "MiniMaxFirstLastFrameConditioning 105 missing"
    );
    let cond = &nodes["105"]["inputs"];
    assert_eq!(cond["positive"][0], "4");
    assert_eq!(cond["negative"][0], "5");
    assert_eq!(cond["start_latent"][0], "103");
    assert_eq!(cond["end_latent"][0], "104");
    assert_eq!(cond["length"], 200); // 8 * 25
}

#[test]
fn t1_f5_05_fl2va_video_output_wiring() {
    let params = CommonVideoParams::default();
    let hw = resolve_video_hardware_config(12.0, true, false);
    let graph = build_fl2va_workflow(&params, &hw, "start.png", "end.png");
    let nodes = graph.as_object().unwrap();

    let combine = &nodes["50"]["inputs"];
    assert_eq!(combine["filename_prefix"], "XAXiX_Video_FL2VA");
    assert_eq!(combine["images"][0], "12"); // From VAEDecode
}

// ----------------------------------------------------------------------------
// Feature 6: Reference-to-Video (Ref2VA) Pipeline
// ----------------------------------------------------------------------------

#[test]
fn t1_f6_01_ref2va_single_reference_graph_valid() {
    let params = CommonVideoParams {
        prompt: "Character walking through futuristic market".to_string(),
        duration_seconds: 5,
        fps: 25,
        ..Default::default()
    };
    let hw = resolve_video_hardware_config(12.0, true, false);
    let refs = vec!["G:/workspace/ref1.png".to_string()];
    let graph = build_ref2va_workflow(&params, &hw, &refs, None);

    assert_comfy_graph_valid(&graph);
    let nodes = graph.as_object().unwrap();
    assert!(nodes.contains_key("201"), "Ref node 201 missing");
    assert_eq!(nodes["201"]["inputs"]["image"], "G:/workspace/ref1.png");
    assert_eq!(nodes["220"]["inputs"]["reference_images"][0], "201");
}

#[test]
fn t1_f6_02_ref2va_multi_reference_batch_chaining() {
    let params = CommonVideoParams::default();
    let hw = resolve_video_hardware_config(12.0, true, false);
    let refs = vec![
        "ref1.png".to_string(),
        "ref2.png".to_string(),
        "ref3.png".to_string(),
        "ref4.png".to_string(),
    ];
    let graph = build_ref2va_workflow(&params, &hw, &refs, None);
    let nodes = graph.as_object().unwrap();

    // 4 LoadImage nodes: 201, 202, 203, 204
    for i in 1..=4 {
        assert!(nodes.contains_key(&format!("{}", 200 + i)));
    }
    // 3 ImageBatch nodes: 211, 212, 213
    assert_eq!(nodes["211"]["inputs"]["image1"][0], "201");
    assert_eq!(nodes["211"]["inputs"]["image2"][0], "202");
    assert_eq!(nodes["212"]["inputs"]["image1"][0], "211");
    assert_eq!(nodes["212"]["inputs"]["image2"][0], "203");
    assert_eq!(nodes["213"]["inputs"]["image1"][0], "212");
    assert_eq!(nodes["213"]["inputs"]["image2"][0], "204");

    // Conditioning connects to final batch node 213
    assert_eq!(nodes["220"]["inputs"]["reference_images"][0], "213");
    assert_comfy_graph_valid(&graph);
}

#[test]
fn t1_f6_03_ref2va_max_9_references_loaded() {
    let params = CommonVideoParams::default();
    let hw = resolve_video_hardware_config(12.0, true, false);
    let refs: Vec<String> = (1..=9).map(|i| format!("char_view_{i}.png")).collect();
    let graph = build_ref2va_workflow(&params, &hw, &refs, None);
    let nodes = graph.as_object().unwrap();

    for i in 1..=9 {
        assert!(nodes.contains_key(&format!("{}", 200 + i)));
    }
    // Final batch node is 218
    assert_eq!(nodes["220"]["inputs"]["reference_images"][0], "218");
    assert_comfy_graph_valid(&graph);
}

#[test]
fn t1_f6_04_ref2va_audio_reference_sync() {
    let params = CommonVideoParams::default();
    let hw = resolve_video_hardware_config(12.0, true, false);
    let refs = vec!["character.png".to_string()];
    let audio_file = "G:/workspace/voice_speech.wav";
    let graph = build_ref2va_workflow(&params, &hw, &refs, Some(audio_file));
    let nodes = graph.as_object().unwrap();

    assert!(nodes.contains_key("300"), "VHS_LoadAudio node 300 missing");
    assert_eq!(nodes["300"]["class_type"], "VHS_LoadAudio");
    assert_eq!(nodes["300"]["inputs"]["audio"], audio_file);

    // VideoCombine node 50 receives audio from node 300 slot 0
    assert_eq!(nodes["50"]["inputs"]["audio"][0], "300");
    assert_eq!(nodes["50"]["inputs"]["audio"][1], 0);
    assert_comfy_graph_valid(&graph);
}

#[test]
fn t1_f6_05_ref2va_no_audio_reference_internal_synth() {
    let params = CommonVideoParams {
        enable_audio: true,
        ..Default::default()
    };
    let hw = resolve_video_hardware_config(12.0, true, false);
    let refs = vec!["character.png".to_string()];
    let graph = build_ref2va_workflow(&params, &hw, &refs, None);
    let nodes = graph.as_object().unwrap();

    assert!(!nodes.contains_key("300"));
    assert_eq!(nodes["50"]["inputs"]["audio_sample_rate"], 32000);
    assert_eq!(nodes["50"]["inputs"]["audio_channels"], "stereo");
    assert_comfy_graph_valid(&graph);
}

// ============================================================================
// TIER 2: BOUNDARY & CORNER CASES (20+ tests)
// ============================================================================

#[test]
fn t2_01_empty_prompt_uses_cinematic_fallback() {
    let params = CommonVideoParams {
        prompt: "".to_string(),
        ..Default::default()
    };
    let hw = resolve_video_hardware_config(12.0, true, false);
    let graph = build_t2v_workflow(&params, &hw);
    let nodes = graph.as_object().unwrap();

    assert_eq!(
        nodes["4"]["inputs"]["text"],
        DEFAULT_VIDEO_FALLBACK_PROMPT
    );
}

#[test]
fn t2_02_whitespace_prompt_uses_cinematic_fallback() {
    let params = CommonVideoParams {
        prompt: "  \t \n  \r\n ".to_string(),
        ..Default::default()
    };
    let hw = resolve_video_hardware_config(12.0, true, false);
    let graph = build_t2v_workflow(&params, &hw);
    let nodes = graph.as_object().unwrap();

    assert_eq!(
        nodes["4"]["inputs"]["text"],
        DEFAULT_VIDEO_FALLBACK_PROMPT
    );
}

#[test]
fn t2_03_empty_negative_prompt_uses_default_negative() {
    let params = CommonVideoParams {
        negative_prompt: None,
        ..Default::default()
    };
    let hw = resolve_video_hardware_config(12.0, true, false);
    let graph = build_t2v_workflow(&params, &hw);
    let nodes = graph.as_object().unwrap();

    assert_eq!(
        nodes["5"]["inputs"]["text"],
        DEFAULT_VIDEO_NEGATIVE_PROMPT
    );
}

#[test]
fn t2_04_custom_negative_prompt_preserved() {
    let custom_neg = "cartoon, 3d, anime, saturated colors, text";
    let params = CommonVideoParams {
        negative_prompt: Some(custom_neg.to_string()),
        ..Default::default()
    };
    let hw = resolve_video_hardware_config(12.0, true, false);
    let graph = build_t2v_workflow(&params, &hw);
    let nodes = graph.as_object().unwrap();

    assert_eq!(nodes["5"]["inputs"]["text"], custom_neg);
}

#[test]
fn t2_05_extreme_aspect_ratio_ultrawide_21_9() {
    let params = CommonVideoParams {
        prompt: "Cinematic anamorphic wide shot".to_string(),
        width: 1344,
        height: 576,
        ..Default::default()
    };
    let hw = resolve_video_hardware_config(12.0, true, false);
    let graph = build_t2v_workflow(&params, &hw);
    assert_comfy_graph_valid(&graph);

    let nodes = graph.as_object().unwrap();
    assert_eq!(nodes["36"]["inputs"]["width"], 1344);
    assert_eq!(nodes["36"]["inputs"]["height"], 576);
}

#[test]
fn t2_06_extreme_aspect_ratio_ultratall_9_21() {
    let params = CommonVideoParams {
        prompt: "Vertical mobile video story".to_string(),
        width: 576,
        height: 1344,
        ..Default::default()
    };
    let hw = resolve_video_hardware_config(12.0, true, false);
    let graph = build_t2v_workflow(&params, &hw);
    assert_comfy_graph_valid(&graph);

    let nodes = graph.as_object().unwrap();
    assert_eq!(nodes["36"]["inputs"]["width"], 576);
    assert_eq!(nodes["36"]["inputs"]["height"], 1344);
}

#[test]
fn t2_07_square_aspect_ratio_1_1() {
    let params = CommonVideoParams {
        prompt: "Square avatar loop".to_string(),
        width: 768,
        height: 768,
        ..Default::default()
    };
    let hw = resolve_video_hardware_config(12.0, true, false);
    let graph = build_t2v_workflow(&params, &hw);
    assert_comfy_graph_valid(&graph);

    let nodes = graph.as_object().unwrap();
    assert_eq!(nodes["36"]["inputs"]["width"], 768);
    assert_eq!(nodes["36"]["inputs"]["height"], 768);
}

#[test]
fn t2_08_zero_references_in_ref2va_fallback() {
    let params = CommonVideoParams {
        prompt: "Ref2va with no references supplied".to_string(),
        ..Default::default()
    };
    let hw = resolve_video_hardware_config(12.0, true, false);
    let graph = build_ref2va_workflow(&params, &hw, &[], None);

    // Falls back cleanly to EmptyLatentVideo node 36, zero dangling references
    assert_comfy_graph_valid(&graph);
    let nodes = graph.as_object().unwrap();
    assert!(nodes.contains_key("36"));
    assert!(!nodes.contains_key("201"));
    assert!(!nodes.contains_key("220"));
}

#[test]
fn t2_09_excessive_references_clamped_to_9() {
    let params = CommonVideoParams::default();
    let hw = resolve_video_hardware_config(12.0, true, false);
    let excessive_refs: Vec<String> = (1..=15).map(|i| format!("ref_{i}.png")).collect();
    let graph = build_ref2va_workflow(&params, &hw, &excessive_refs, None);

    assert_comfy_graph_valid(&graph);
    let nodes = graph.as_object().unwrap();
    assert!(nodes.contains_key("201"));
    assert!(nodes.contains_key("209"));
    // Reference 10 must NOT be loaded
    assert!(!nodes.contains_key("210_loadimage"));
    // Exactly 8 batch nodes: 211 through 218
    assert!(nodes.contains_key("218"));
    assert!(!nodes.contains_key("219"));
}

#[test]
fn t2_10_duration_and_fps_frame_length_calculation() {
    let params = CommonVideoParams {
        duration_seconds: 15,
        fps: 30,
        ..Default::default()
    };
    let hw = resolve_video_hardware_config(12.0, true, false);
    let graph = build_t2v_workflow(&params, &hw);
    let nodes = graph.as_object().unwrap();

    assert_eq!(nodes["36"]["inputs"]["length"], 450); // 15 * 30
}

#[test]
fn t2_11_minimal_duration_and_fps() {
    let params = CommonVideoParams {
        duration_seconds: 1,
        fps: 24,
        ..Default::default()
    };
    let hw = resolve_video_hardware_config(12.0, true, false);
    let graph = build_t2v_workflow(&params, &hw);
    let nodes = graph.as_object().unwrap();

    assert_eq!(nodes["36"]["inputs"]["length"], 24);
}

#[test]
fn t2_12_seed_values_boundary() {
    for test_seed in [0, 42, 999999999, -1, i64::MAX] {
        let params = CommonVideoParams {
            seed: test_seed,
            ..Default::default()
        };
        let hw = resolve_video_hardware_config(12.0, true, false);
        let graph = build_t2v_workflow(&params, &hw);
        let nodes = graph.as_object().unwrap();

        assert_eq!(nodes["11"]["inputs"]["seed"], test_seed);
    }
}

#[test]
fn t2_13_steps_and_cfg_boundary() {
    let params = CommonVideoParams {
        steps: 20,
        cfg: 2.5,
        sampler: "dpmpp_2m".to_string(),
        scheduler: "karras".to_string(),
        ..Default::default()
    };
    let hw = resolve_video_hardware_config(12.0, true, false);
    let graph = build_t2v_workflow(&params, &hw);
    let nodes = graph.as_object().unwrap();

    let ksampler = &nodes["11"]["inputs"];
    assert_eq!(ksampler["steps"], 20);
    assert_eq!(ksampler["cfg"], 2.5);
    assert_eq!(ksampler["sampler_name"], "dpmpp_2m");
    assert_eq!(ksampler["scheduler"], "karras");
}

#[test]
fn t2_14_vram_boundary_7_9gb() {
    let hw = resolve_video_hardware_config(7.9, true, false);
    assert_eq!(hw.unet_filename, UNET_SINGULARITY_V2_Q3_K_M);
    assert!(hw.text_encoder_offload_cpu);
}

#[test]
fn t2_15_vram_boundary_8_0gb() {
    let hw = resolve_video_hardware_config(8.0, true, false);
    assert_eq!(hw.unet_filename, UNET_SINGULARITY_V2_Q3_K_M);
    assert!(hw.text_encoder_offload_cpu);
}

#[test]
fn t2_16_vram_boundary_11_9gb() {
    let hw = resolve_video_hardware_config(11.9, true, false);
    assert_eq!(hw.unet_filename, UNET_SINGULARITY_V2_Q4_K_M);
    assert!(!hw.text_encoder_offload_cpu);
}

#[test]
fn t2_17_vram_boundary_12_0gb() {
    let hw = resolve_video_hardware_config(12.0, true, false);
    assert_eq!(hw.unet_filename, UNET_SINGULARITY_V2_Q4_K_M);
    assert!(hw.auto_unload_text_encoder);
}

#[test]
fn t2_18_vram_boundary_15_0gb_rtx50() {
    let hw = resolve_video_hardware_config(15.0, true, true);
    assert_eq!(hw.unet_filename, UNET_SINGULARITY_V2_Q5_K_M);
    assert_eq!(hw.text_encoder_filename, TEXT_ENCODER_QWEN3_VL_NVFP4);
    assert!(hw.use_sage_attention);
    assert!(hw.supports_latent_upscaler);
}

#[test]
fn t2_19_vram_boundary_16_0gb_amd() {
    let hw = resolve_video_hardware_config(16.0, false, false);
    assert_eq!(hw.unet_filename, UNET_SINGULARITY_V2_Q5_K_M);
    assert_eq!(hw.text_encoder_filename, TEXT_ENCODER_QWEN3_VL_Q4_K);
    assert!(!hw.use_sage_attention);
    assert!(!hw.supports_latent_upscaler);
}

#[test]
fn t2_20_vram_boundary_22_9_vs_23_0gb() {
    let hw_sub23 = resolve_video_hardware_config(22.9, true, false);
    assert_eq!(hw_sub23.unet_filename, UNET_SINGULARITY_V2_Q5_K_M);

    let hw_at23 = resolve_video_hardware_config(23.0, true, false);
    assert_eq!(hw_at23.unet_filename, UNET_SINGULARITY_V2_INT8);

    let hw_24 = resolve_video_hardware_config(24.0, true, false);
    assert_eq!(hw_24.unet_filename, UNET_SINGULARITY_V2_INT8);
}
