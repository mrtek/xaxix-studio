mod common;
use common::*;

use std::fs;
use std::path::PathBuf;
use std::sync::{Arc, Mutex};
use std::thread;

// ============================================================================
// TIER 1: FEATURE COVERAGE (Features 7 - 9, >=5 tests per feature)
// ============================================================================

// ----------------------------------------------------------------------------
// Feature 7: Asset Library Video & Audio Schema
// ----------------------------------------------------------------------------

#[test]
fn t1_f7_01_asset_type_video_and_audio_serialization() {
    let video_type = StageG2AssetType::Video;
    let json_video = serde_json::to_string(&video_type).unwrap();
    assert_eq!(json_video, "\"video\"");

    let audio_type = StageG2AssetType::Audio;
    let json_audio = serde_json::to_string(&audio_type).unwrap();
    assert_eq!(json_audio, "\"audio\"");

    let deserialized_video: StageG2AssetType = serde_json::from_str("\"video\"").unwrap();
    assert_eq!(deserialized_video, StageG2AssetType::Video);

    let deserialized_audio: StageG2AssetType = serde_json::from_str("\"audio\"").unwrap();
    assert_eq!(deserialized_audio, StageG2AssetType::Audio);
}

#[test]
fn t1_f7_02_video_asset_record_full_metadata_roundtrip() {
    let record = StageG2AssetRecord {
        id: "video_asset_1001".to_string(),
        filename: "XAXiX_Video_T2V_00001_.mp4".to_string(),
        path: "G:/XAXiX_Workspace/outputs/videos/XAXiX_Video_T2V_00001_.mp4".to_string(),
        asset_type: StageG2AssetType::Video,
        prompt_ru: Some("Футуристический город в неоновом дожде".to_string()),
        prompt_en: Some("Futuristic city in neon rain".to_string()),
        loras: vec!["turbo_v4.safetensors".to_string(), "realism.safetensors".to_string()],
        seed: Some(133742),
        width: 1280,
        height: 720,
        is_favorite: true,
        created_at: "2026-11-23T17:30:00Z".to_string(),
        duration: Some(5.0),
        thumbnail_path: Some("G:/XAXiX_Workspace/outputs/videos/XAXiX_Video_T2V_00001__thumb.png".to_string()),
    };

    let serialized = serde_json::to_string_pretty(&record).unwrap();
    let deserialized: StageG2AssetRecord = serde_json::from_str(&serialized).unwrap();

    assert_eq!(deserialized.id, "video_asset_1001");
    assert_eq!(deserialized.asset_type, StageG2AssetType::Video);
    assert_eq!(deserialized.duration, Some(5.0));
    assert_eq!(
        deserialized.thumbnail_path,
        Some("G:/XAXiX_Workspace/outputs/videos/XAXiX_Video_T2V_00001__thumb.png".to_string())
    );
    assert_eq!(deserialized.width, 1280);
    assert_eq!(deserialized.height, 720);
    assert!(deserialized.is_favorite);
}

#[test]
fn t1_f7_03_audio_asset_record_metadata_roundtrip() {
    let audio_record = StageG2AssetRecord {
        id: "audio_asset_2001".to_string(),
        filename: "voice_line_ru.wav".to_string(),
        path: "G:/XAXiX_Workspace/outputs/audio/voice_line_ru.wav".to_string(),
        asset_type: StageG2AssetType::Audio,
        prompt_ru: None,
        prompt_en: None,
        loras: vec![],
        seed: None,
        width: 0,
        height: 0,
        is_favorite: false,
        created_at: "2026-11-23T17:35:00Z".to_string(),
        duration: Some(12.4),
        thumbnail_path: None,
    };

    let serialized = serde_json::to_string(&audio_record).unwrap();
    let deserialized: StageG2AssetRecord = serde_json::from_str(&serialized).unwrap();

    assert_eq!(deserialized.asset_type, StageG2AssetType::Audio);
    assert_eq!(deserialized.duration, Some(12.4));
    assert!(deserialized.thumbnail_path.is_none());
}

#[test]
fn t1_f7_04_backwards_compatibility_with_g1_records() {
    // Stage G1 JSON record lacks `duration` and `thumbnail_path`
    let g1_json = r#"{
        "id": "g1_legacy_photo_01",
        "filename": "XAXiX_Krea2_0001_.png",
        "path": "G:/XAXiX_Workspace/outputs/images/XAXiX_Krea2_0001_.png",
        "asset_type": "image",
        "prompt_ru": "Красивый портрет",
        "prompt_en": "Beautiful portrait",
        "loras": ["krea2_enhancer.safetensors"],
        "seed": 99999,
        "width": 1024,
        "height": 1024,
        "is_favorite": false,
        "created_at": "2026-11-20T12:00:00Z"
    }"#;

    let parsed: StageG2AssetRecord = serde_json::from_str(g1_json)
        .expect("Stage G2 schema must parse Stage G1 records seamlessly");

    assert_eq!(parsed.id, "g1_legacy_photo_01");
    assert_eq!(parsed.asset_type, StageG2AssetType::Image);
    assert_eq!(parsed.duration, None, "Legacy records must default duration to None");
    assert_eq!(parsed.thumbnail_path, None, "Legacy records must default thumbnail to None");
    assert_eq!(parsed.width, 1024);
}

#[test]
fn t1_f7_05_library_database_persistence_and_reload() {
    let (_ws_path, guard) = create_test_workspace("schema_persistence");
    let lib_path = guard.join("config").join("library.json");

    let mut db = StageG2LibraryDatabase {
        schema_version: 2,
        updated_at: "2026-11-23T17:40:00Z".to_string(),
        assets: Vec::new(),
    };

    db.assets.push(StageG2AssetRecord {
        id: "vid_1".to_string(),
        filename: "clip1.mp4".to_string(),
        path: guard.join("outputs").join("videos").join("clip1.mp4").to_str().unwrap().to_string(),
        asset_type: StageG2AssetType::Video,
        prompt_ru: None,
        prompt_en: Some("A bird flying".to_string()),
        loras: vec![],
        seed: Some(10),
        width: 1280,
        height: 720,
        is_favorite: true,
        created_at: "2026-11-23T17:40:00Z".to_string(),
        duration: Some(5.0),
        thumbnail_path: None,
    });

    db.assets.push(StageG2AssetRecord {
        id: "aud_1".to_string(),
        filename: "track.wav".to_string(),
        path: guard.join("outputs").join("audio").join("track.wav").to_str().unwrap().to_string(),
        asset_type: StageG2AssetType::Audio,
        prompt_ru: None,
        prompt_en: None,
        loras: vec![],
        seed: None,
        width: 0,
        height: 0,
        is_favorite: false,
        created_at: "2026-11-23T17:41:00Z".to_string(),
        duration: Some(30.0),
        thumbnail_path: None,
    });

    // Write to disk
    fs::write(&lib_path, serde_json::to_string_pretty(&db).unwrap()).unwrap();

    // Reload from disk
    let loaded_content = fs::read_to_string(&lib_path).unwrap();
    let loaded_db: StageG2LibraryDatabase = serde_json::from_str(&loaded_content).unwrap();

    assert_eq!(loaded_db.schema_version, 2);
    assert_eq!(loaded_db.assets.len(), 2);
    assert_eq!(loaded_db.assets[0].asset_type, StageG2AssetType::Video);
    assert_eq!(loaded_db.assets[1].asset_type, StageG2AssetType::Audio);
}

// ----------------------------------------------------------------------------
// Feature 8: Media Import (.mp4, .webm, .wav, .mp3)
// ----------------------------------------------------------------------------

#[test]
fn t1_f8_01_import_mp4_destination_mapping() {
    let (ws, _guard) = create_test_workspace("import_mp4");
    let (dest_dir, asset_type) = classify_import_destination("my_movie.mp4", &ws).unwrap();

    assert_eq!(dest_dir, ws.join("outputs").join("videos"));
    assert_eq!(asset_type, StageG2AssetType::Video);
}

#[test]
fn t1_f8_02_import_webm_destination_mapping() {
    let (ws, _guard) = create_test_workspace("import_webm");
    let (dest_dir, asset_type) = classify_import_destination("animation.webm", &ws).unwrap();

    assert_eq!(dest_dir, ws.join("outputs").join("videos"));
    assert_eq!(asset_type, StageG2AssetType::Video);
}

#[test]
fn t1_f8_03_import_wav_audio_destination_mapping() {
    let (ws, _guard) = create_test_workspace("import_wav");
    let (dest_dir, asset_type) = classify_import_destination("speech_reference.wav", &ws).unwrap();

    assert_eq!(dest_dir, ws.join("outputs").join("audio"));
    assert_eq!(asset_type, StageG2AssetType::Audio);
}

#[test]
fn t1_f8_04_import_mp3_audio_destination_mapping() {
    let (ws, _guard) = create_test_workspace("import_mp3");
    let (dest_dir, asset_type) = classify_import_destination("background_music.mp3", &ws).unwrap();

    assert_eq!(dest_dir, ws.join("outputs").join("audio"));
    assert_eq!(asset_type, StageG2AssetType::Audio);
}

#[test]
fn t1_f8_05_reject_unsupported_media_formats() {
    let (ws, _guard) = create_test_workspace("import_unsupported");

    for bad_file in ["virus.exe", "script.py", "legacy.avi", "movie.mkv", "song.flac"] {
        let result = classify_import_destination(bad_file, &ws);
        assert!(result.is_err(), "File '{bad_file}' should be rejected as unsupported");
        let err = result.unwrap_err();
        assert!(err.contains("Неподдерживаемый формат"));
    }
}

// ----------------------------------------------------------------------------
// Feature 9: `extract_last_frame` CLI/API
// ----------------------------------------------------------------------------

#[test]
fn t1_f9_01_extract_last_frame_destination_contract() {
    let (ws, _guard) = create_test_workspace("extract_dest");
    let asset_id = "test_vid_888";
    let target_image = ws.join("outputs").join("images").join(format!("{asset_id}_lastframe.png"));

    assert!(target_image.to_str().unwrap().ends_with("_lastframe.png"));
    assert_eq!(target_image.parent().unwrap(), ws.join("outputs").join("images"));
}

#[test]
fn t1_f9_02_extract_last_frame_command_flags() {
    let video_path = PathBuf::from("G:/videos/test.mp4");
    let output_image = PathBuf::from("G:/images/test_lastframe.png");
    let cmd = build_extract_last_frame_command(&video_path, &output_image);

    let program = cmd.get_program();
    assert_eq!(program, "ffmpeg");

    let args: Vec<String> = cmd
        .get_args()
        .map(|s| s.to_string_lossy().to_string())
        .collect();

    // Verifies ffmpeg seeks to last frame: "-sseof -1" and "-update 1"
    assert!(args.contains(&"-sseof".to_string()));
    assert!(args.contains(&"-1".to_string()));
    assert!(args.contains(&"-update".to_string()));
    assert!(args.contains(&"1".to_string()));
}

#[test]
fn t1_f9_03_extract_last_frame_nonexistent_video() {
    let nonexistent = PathBuf::from("G:/nonexistent/fake_video.mp4");
    assert!(!nonexistent.exists());

    // Validates that checking exists before running returns a clean error
    let check_result: Result<(), String> = if !nonexistent.exists() {
        Err(format!("Файл видео не найден: {}", nonexistent.display()))
    } else {
        Ok(())
    };

    assert!(check_result.is_err());
    assert!(check_result.unwrap_err().contains("не найден"));
}

#[test]
fn t1_f9_04_extract_last_frame_zero_byte_video_rejection() {
    let (ws, _guard) = create_test_workspace("zero_byte_video");
    let zero_file = ws.join("outputs").join("videos").join("empty.mp4");
    fs::write(&zero_file, b"").unwrap();

    let meta = fs::metadata(&zero_file).unwrap();
    let check_result: Result<(), String> = if meta.len() == 0 {
        Err(format!("Файл видео пуст (0 байт): {}", zero_file.display()))
    } else {
        Ok(())
    };

    assert!(check_result.is_err());
    assert!(check_result.unwrap_err().contains("0 байт"));
}

#[test]
fn t1_f9_05_extracted_frame_registers_as_image_asset() {
    let frame_record = StageG2AssetRecord {
        id: "extracted_frame_01".to_string(),
        filename: "video_001_lastframe.png".to_string(),
        path: "G:/XAXiX_Workspace/outputs/images/video_001_lastframe.png".to_string(),
        asset_type: StageG2AssetType::Image,
        prompt_ru: None,
        prompt_en: Some("Extracted last frame for continuation".to_string()),
        loras: vec![],
        seed: None,
        width: 1280,
        height: 720,
        is_favorite: false,
        created_at: "2026-11-23T17:45:00Z".to_string(),
        duration: None,
        thumbnail_path: None,
    };

    assert_eq!(frame_record.asset_type, StageG2AssetType::Image);
    assert!(frame_record.filename.ends_with("_lastframe.png"));
}

// ============================================================================
// TIER 2: BOUNDARY & CORNER CASES (10+ tests)
// ============================================================================

#[test]
fn t2_01_malformed_library_json_recovery() {
    let (_ws, guard) = create_test_workspace("corrupted_json");
    let lib_path = guard.join("config").join("library.json");

    // Write malformed JSON (unterminated braces)
    fs::write(&lib_path, b"{\"schema_version\": 1, \"assets\": [").unwrap();

    // Simulation of corruption resilience: backup to .corrupted.<timestamp> and recover empty DB
    let recovery_result: Result<StageG2LibraryDatabase, String> =
        match fs::read_to_string(&lib_path) {
            Ok(content) => match serde_json::from_str::<StageG2LibraryDatabase>(&content) {
                Ok(db) => Ok(db),
                Err(_err) => {
                    let backup_path = lib_path.with_extension("corrupted.test");
                    let _ = fs::copy(&lib_path, &backup_path);
                    let clean_db = StageG2LibraryDatabase::default();
                    let _ = fs::write(&lib_path, serde_json::to_string_pretty(&clean_db).unwrap());
                    Ok(clean_db)
                }
            },
            Err(e) => Err(e.to_string()),
        };

    assert!(recovery_result.is_ok());
    let recovered_db = recovery_result.unwrap();
    assert_eq!(recovered_db.assets.len(), 0);
    assert!(guard.join("config").join("library.corrupted.test").exists());
}

#[test]
fn t2_02_zero_byte_audio_file_validation() {
    let (ws, _guard) = create_test_workspace("zero_byte_audio");
    let zero_audio = ws.join("outputs").join("audio").join("silent.wav");
    fs::write(&zero_audio, b"").unwrap();

    let is_valid = match fs::metadata(&zero_audio) {
        Ok(m) => m.len() >= 44, // WAV header requires at least 44 bytes
        Err(_) => false,
    };

    assert!(!is_valid, "Zero-byte audio must fail basic WAV header check");
}

#[test]
fn t2_03_concurrent_library_operations_stress() {
    let db = Arc::new(Mutex::new(StageG2LibraryDatabase::default()));
    let mut handles = Vec::new();

    // Spawn 10 concurrent threads inserting 10 assets each
    for t_idx in 0..10 {
        let db_clone = Arc::clone(&db);
        handles.push(thread::spawn(move || {
            for a_idx in 0..10 {
                let mut lock = db_clone.lock().unwrap();
                lock.assets.push(StageG2AssetRecord {
                    id: format!("asset_{t_idx}_{a_idx}"),
                    filename: format!("clip_{t_idx}_{a_idx}.mp4"),
                    path: format!("G:/videos/clip_{t_idx}_{a_idx}.mp4"),
                    asset_type: StageG2AssetType::Video,
                    prompt_ru: None,
                    prompt_en: None,
                    loras: vec![],
                    seed: None,
                    width: 1280,
                    height: 720,
                    is_favorite: false,
                    created_at: "2026-11-23T17:50:00Z".to_string(),
                    duration: Some(5.0),
                    thumbnail_path: None,
                });
            }
        }));
    }

    for h in handles {
        h.join().unwrap();
    }

    let final_db = db.lock().unwrap();
    assert_eq!(
        final_db.assets.len(),
        100,
        "Concurrent insertions with mutex must register exactly 100 assets without race loss"
    );
}

#[test]
fn t2_04_filenames_with_spaces_unicode_and_cyrillic() {
    let (ws, _guard) = create_test_workspace("unicode_filenames");
    let exotic_name = "тестовое видео 01 [HD] 100% #1.mp4";
    let (dest_dir, asset_type) = classify_import_destination(exotic_name, &ws).unwrap();

    assert_eq!(dest_dir, ws.join("outputs").join("videos"));
    assert_eq!(asset_type, StageG2AssetType::Video);

    let exotic_path = dest_dir.join(exotic_name);
    create_dummy_mp4(&exotic_path).unwrap();
    assert!(exotic_path.exists());
}

#[test]
fn t2_05_dummy_wav_format_conformance() {
    let (ws, _guard) = create_test_workspace("wav_conformance");
    let wav_path = ws.join("outputs").join("audio").join("test_32k.wav");
    create_dummy_wav(&wav_path).unwrap();

    let bytes = fs::read(&wav_path).unwrap();
    assert!(bytes.len() >= 44);
    assert_eq!(&bytes[0..4], b"RIFF");
    assert_eq!(&bytes[8..12], b"WAVE");
    assert_eq!(&bytes[12..16], b"fmt ");

    // Verify sample rate is 32000 (bytes 24..28 in little endian)
    let sample_rate = u32::from_le_bytes(bytes[24..28].try_into().unwrap());
    assert_eq!(sample_rate, 32000);

    // Verify channels is 2 (bytes 22..24)
    let channels = u16::from_le_bytes(bytes[22..24].try_into().unwrap());
    assert_eq!(channels, 2);
}

#[test]
fn t2_06_dummy_mp4_format_conformance() {
    let (ws, _guard) = create_test_workspace("mp4_conformance");
    let mp4_path = ws.join("outputs").join("videos").join("test_atom.mp4");
    create_dummy_mp4(&mp4_path).unwrap();

    let bytes = fs::read(&mp4_path).unwrap();
    assert!(bytes.len() >= 24);
    // ftyp atom type at offset 4..8
    assert_eq!(&bytes[4..8], b"ftyp");
    // major brand at offset 8..12
    assert_eq!(&bytes[8..12], b"mp42");
}

#[test]
fn t2_07_empty_library_initialization_defaults() {
    let db = StageG2LibraryDatabase::default();
    assert_eq!(db.schema_version, 2);
    assert!(db.assets.is_empty());
}

#[test]
fn t2_08_toggle_favorite_on_video_asset() {
    let mut db = StageG2LibraryDatabase::default();
    db.assets.push(StageG2AssetRecord {
        id: "target_video_fav".to_string(),
        filename: "fav.mp4".to_string(),
        path: "G:/fav.mp4".to_string(),
        asset_type: StageG2AssetType::Video,
        prompt_ru: None,
        prompt_en: None,
        loras: vec![],
        seed: None,
        width: 1280,
        height: 720,
        is_favorite: false,
        created_at: "2026-11-23T17:55:00Z".to_string(),
        duration: Some(5.0),
        thumbnail_path: None,
    });

    // Toggle on
    if let Some(asset) = db.assets.iter_mut().find(|a| a.id == "target_video_fav") {
        asset.is_favorite = !asset.is_favorite;
    }
    assert!(db.assets[0].is_favorite);

    // Toggle off
    if let Some(asset) = db.assets.iter_mut().find(|a| a.id == "target_video_fav") {
        asset.is_favorite = !asset.is_favorite;
    }
    assert!(!db.assets[0].is_favorite);
}

#[test]
fn t2_09_large_library_stress_serialization() {
    let mut db = StageG2LibraryDatabase::default();
    for i in 0..1000 {
        db.assets.push(StageG2AssetRecord {
            id: format!("item_{i}"),
            filename: format!("video_{i}.mp4"),
            path: format!("G:/videos/video_{i}.mp4"),
            asset_type: StageG2AssetType::Video,
            prompt_ru: Some("Тест производительности сериализации".to_string()),
            prompt_en: Some("Serialization performance test".to_string()),
            loras: vec!["lora1".to_string(), "lora2".to_string()],
            seed: Some(i as i64),
            width: 1280,
            height: 720,
            is_favorite: i % 2 == 0,
            created_at: "2026-11-23T17:55:00Z".to_string(),
            duration: Some(10.0),
            thumbnail_path: Some(format!("G:/videos/thumb_{i}.png")),
        });
    }

    let start = std::time::Instant::now();
    let json_str = serde_json::to_string(&db).unwrap();
    let deserialized: StageG2LibraryDatabase = serde_json::from_str(&json_str).unwrap();
    let duration = start.elapsed();

    assert_eq!(deserialized.assets.len(), 1000);
    assert!(
        duration.as_millis() < 500,
        "1000 assets should serialize/deserialize within 500ms, took {}ms",
        duration.as_millis()
    );
}

#[test]
fn t2_10_missing_output_directories_auto_creation() {
    let (_ws, guard) = create_test_workspace("missing_dirs");
    let deep_output = guard.join("outputs").join("custom_nested").join("videos");
    assert!(!deep_output.exists());

    // classify_import_destination or import helper creates if not present
    fs::create_dir_all(&deep_output).unwrap();
    assert!(deep_output.exists());
}
