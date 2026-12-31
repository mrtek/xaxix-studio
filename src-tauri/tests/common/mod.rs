#![allow(dead_code)]

use std::fs;
use std::ops::Deref;
use std::path::{Path, PathBuf};
use serde::{Deserialize, Serialize};
use serde_json::{Map, Value};

// ============================================================================
// Stage G2 Asset Library Schema & Model Contracts
// ============================================================================

#[derive(Debug, Clone, Copy, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "snake_case")]
pub enum StageG2AssetType {
    Image,
    CharacterSheet,
    ImportedImage,
    Video,
    Audio,
}

impl StageG2AssetType {
    pub fn as_str(&self) -> &'static str {
        match self {
            Self::Image => "image",
            Self::CharacterSheet => "character_sheet",
            Self::ImportedImage => "imported_image",
            Self::Video => "video",
            Self::Audio => "audio",
        }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
pub struct StageG2AssetRecord {
    pub id: String,
    pub filename: String,
    pub path: String,
    pub asset_type: StageG2AssetType,
    #[serde(default)]
    pub prompt_ru: Option<String>,
    #[serde(default)]
    pub prompt_en: Option<String>,
    #[serde(default)]
    pub loras: Vec<String>,
    #[serde(default)]
    pub seed: Option<i64>,
    pub width: u32,
    pub height: u32,
    #[serde(default)]
    pub is_favorite: bool,
    pub created_at: String,
    // Stage G2 Extensions
    #[serde(default)]
    pub duration: Option<f64>,
    #[serde(default)]
    pub thumbnail_path: Option<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct StageG2LibraryDatabase {
    pub schema_version: u32,
    pub updated_at: String,
    pub assets: Vec<StageG2AssetRecord>,
}

impl Default for StageG2LibraryDatabase {
    fn default() -> Self {
        Self {
            schema_version: 2,
            updated_at: "2026-11-23T17:00:00Z".to_string(),
            assets: Vec::new(),
        }
    }
}

/// Helper function to classify and determine media import destination folder and asset type
pub fn classify_import_destination(
    source_filename: &str,
    workspace_path: &Path,
) -> Result<(PathBuf, StageG2AssetType), String> {
    let lower = source_filename.to_lowercase();
    let ext = lower.rsplit('.').next().unwrap_or("");

    match ext {
        "mp4" | "webm" => Ok((
            workspace_path.join("outputs").join("videos"),
            StageG2AssetType::Video,
        )),
        "wav" | "mp3" => Ok((
            workspace_path.join("outputs").join("audio"),
            StageG2AssetType::Audio,
        )),
        "png" | "jpg" | "jpeg" | "webp" => Ok((
            workspace_path.join("outputs").join("imports"),
            StageG2AssetType::ImportedImage,
        )),
        unsupported => Err(format!(
            "Неподдерживаемый формат файла: .{unsupported}. Поддерживаются: .png, .jpg, .jpeg, .webp, .mp4, .webm, .wav, .mp3"
        )),
    }
}

/// Helper representing the extract_last_frame command contract
pub fn build_extract_last_frame_command(
    video_path: &Path,
    output_image_path: &Path,
) -> std::process::Command {
    let mut cmd = std::process::Command::new("ffmpeg");
    cmd.args([
        "-y",
        "-sseof",
        "-1",
        "-i",
        video_path.to_str().unwrap_or_default(),
        "-update",
        "1",
        "-q:v",
        "1",
        output_image_path.to_str().unwrap_or_default(),
    ]);

    #[cfg(target_os = "windows")]
    {
        use std::os::windows::process::CommandExt;
        const CREATE_NO_WINDOW: u32 = 0x08000000;
        cmd.creation_flags(CREATE_NO_WINDOW);
    }

    cmd
}

/// RAII Guard that removes the temporary test directory when dropped
pub struct TempDirGuard {
    pub path: PathBuf,
}

impl TempDirGuard {
    pub fn new(path: PathBuf) -> Self {
        Self { path }
    }
}

impl Deref for TempDirGuard {
    type Target = Path;
    fn deref(&self) -> &Self::Target {
        &self.path
    }
}

impl Drop for TempDirGuard {
    fn drop(&mut self) {
        if self.path.exists() {
            let _ = fs::remove_dir_all(&self.path);
        }
    }
}

/// Creates an isolated temporary workspace directory with all required subfolders
/// and a valid initial `config/library.json` file.
/// Returns the path and an RAII cleanup guard.
fn provision_test_binary(bin_dir: &Path, exe_name: &str) {
    let dst = bin_dir.join(exe_name);
    if dst.is_file() {
        return;
    }
    let ws_candidate = Path::new("G:\\XAXiX_Workspace\\bin").join(exe_name);
    let src = if ws_candidate.is_file() {
        Some(ws_candidate)
    } else {
        std::process::Command::new("where")
            .arg(exe_name)
            .output()
            .ok()
            .filter(|o| o.status.success())
            .and_then(|o| {
                String::from_utf8_lossy(&o.stdout)
                    .lines()
                    .map(|l| l.trim().to_string())
                    .find(|l| !l.is_empty() && Path::new(l).is_file())
                    .map(PathBuf::from)
            })
    };
    if let Some(src_path) = src {
        if fs::hard_link(&src_path, &dst).is_err() {
            let _ = fs::copy(&src_path, &dst);
        }
    }
}

pub fn create_test_workspace(name: &str) -> (PathBuf, TempDirGuard) {
    let unique_id = uuid::Uuid::new_v4().to_string();
    let temp_base = std::env::temp_dir().join(format!("xaxix_test_{name}_{unique_id}"));

    // Create folders
    let bin_dir = temp_base.join("bin");
    fs::create_dir_all(&bin_dir).expect("Failed to create bin dir");
    provision_test_binary(&bin_dir, "ffmpeg.exe");
    provision_test_binary(&bin_dir, "ffprobe.exe");
    fs::create_dir_all(temp_base.join("config")).expect("Failed to create config dir");
    fs::create_dir_all(temp_base.join("outputs").join("images")).expect("Failed to create images dir");
    fs::create_dir_all(temp_base.join("outputs").join("videos")).expect("Failed to create videos dir");
    fs::create_dir_all(temp_base.join("outputs").join("audio")).expect("Failed to create audio dir");
    fs::create_dir_all(temp_base.join("outputs").join("imports")).expect("Failed to create imports dir");

    // Initial library.json
    let initial_db = serde_json::json!({
        "schema_version": 1,
        "updated_at": "2026-11-23T17:00:00Z",
        "assets": []
    });
    fs::write(
        temp_base.join("config").join("library.json"),
        serde_json::to_string_pretty(&initial_db).unwrap(),
    )
    .expect("Failed to write initial library.json");

    let guard = TempDirGuard::new(temp_base.clone());
    (temp_base, guard)
}

/// Validates that a ComfyUI workflow JSON object is structurally complete:
/// - JSON object with non-empty map
/// - Every node has `class_type` (non-empty string) and `inputs` (JSON object)
/// - Every input connection array `["target_node_id", slot_index]` points to a node that exists
/// - Asserts zero dangling connections.
pub fn assert_comfy_graph_valid(graph: &Value) {
    let nodes = graph.as_object().expect("ComfyUI workflow must be a JSON object");
    assert!(!nodes.is_empty(), "ComfyUI workflow graph cannot be empty");

    for (node_id, node_val) in nodes.iter() {
        let node_obj = node_val.as_object().unwrap_or_else(|| {
            panic!("Node '{node_id}' must be a JSON object");
        });

        assert!(
            node_obj.contains_key("class_type"),
            "Node '{node_id}' is missing mandatory 'class_type' property"
        );
        let class_type = node_obj["class_type"].as_str().unwrap_or_else(|| {
            panic!("Node '{node_id}' 'class_type' must be a valid string");
        });
        assert!(
            !class_type.trim().is_empty(),
            "Node '{node_id}' 'class_type' must not be empty"
        );

        assert!(
            node_obj.contains_key("inputs"),
            "Node '{node_id}' is missing mandatory 'inputs' property"
        );
        let inputs = node_obj["inputs"].as_object().unwrap_or_else(|| {
            panic!("Node '{node_id}' 'inputs' must be a JSON object");
        });

        for (input_key, input_val) in inputs.iter() {
            check_connections_recursive(node_id, input_key, input_val, nodes);
        }
    }
}

fn check_connections_recursive(
    source_node_id: &str,
    input_key: &str,
    val: &Value,
    nodes: &Map<String, Value>,
) {
    match val {
        Value::Array(arr) => {
            // Check if this array represents a node link: `["target_node_id", output_slot_index]`
            if arr.len() == 2 && arr[0].is_string() && arr[1].is_number() {
                let target_node_id = arr[0].as_str().unwrap();
                assert!(
                    nodes.contains_key(target_node_id),
                    "Dangling connection detected in node '{source_node_id}' (input '{input_key}'): target node '{target_node_id}' does not exist in graph!"
                );
            } else {
                for item in arr {
                    check_connections_recursive(source_node_id, input_key, item, nodes);
                }
            }
        }
        Value::Object(map) => {
            for (k, v) in map {
                check_connections_recursive(source_node_id, k, v, nodes);
            }
        }
        _ => {}
    }
}

/// Generates a valid minimal MP4 file with ISO base media file format atoms (ftyp, moov, mdat)
pub fn create_dummy_mp4(dest_path: &Path) -> std::io::Result<()> {
    if let Some(parent) = dest_path.parent() {
        fs::create_dir_all(parent)?;
    }
    let mut bytes = Vec::new();
    // ftyp atom (24 bytes): ISO Media file
    bytes.extend_from_slice(&[0x00, 0x00, 0x00, 0x18]); // size = 24
    bytes.extend_from_slice(b"ftyp");
    bytes.extend_from_slice(b"mp42"); // major brand: MP4 Base Media v2
    bytes.extend_from_slice(&[0x00, 0x00, 0x02, 0x00]); // minor version
    bytes.extend_from_slice(b"isommp42"); // compatible brands: isom, mp42
    // moov atom (container header, 8 bytes)
    bytes.extend_from_slice(&[0x00, 0x00, 0x00, 0x08]); // size = 8
    bytes.extend_from_slice(b"moov");
    // mdat atom (media data payload, 16 bytes: 8 bytes header + 8 dummy payload bytes)
    bytes.extend_from_slice(&[0x00, 0x00, 0x00, 0x10]); // size = 16
    bytes.extend_from_slice(b"mdat");
    bytes.extend_from_slice(&[0x00, 0x00, 0x00, 0x01, 0x67, 0x42, 0xc0, 0x1e]); // dummy NAL unit
    fs::write(dest_path, bytes)
}

/// Generates a valid 32 kHz stereo RIFF/WAV PCM file (16-bit signed PCM)
pub fn create_dummy_wav(dest_path: &Path) -> std::io::Result<()> {
    if let Some(parent) = dest_path.parent() {
        fs::create_dir_all(parent)?;
    }
    let sample_rate: u32 = 32000; // 32 kHz as required by MiniMax H3
    let num_channels: u16 = 2;   // Stereo
    let bits_per_sample: u16 = 16;
    let bytes_per_sample = (bits_per_sample / 8) as u32;
    let block_align = num_channels * (bits_per_sample / 8);
    let byte_rate = sample_rate * num_channels as u32 * bytes_per_sample;

    // 0.25 seconds of audio = 8000 samples per channel
    let num_frames: u32 = 8000;
    let subchunk2_size: u32 = num_frames * num_channels as u32 * bytes_per_sample;
    let chunk_size: u32 = 36 + subchunk2_size;

    let mut bytes = Vec::with_capacity((44 + subchunk2_size) as usize);
    // RIFF chunk descriptor
    bytes.extend_from_slice(b"RIFF");
    bytes.extend_from_slice(&chunk_size.to_le_bytes());
    bytes.extend_from_slice(b"WAVE");
    // "fmt " subchunk
    bytes.extend_from_slice(b"fmt ");
    bytes.extend_from_slice(&16u32.to_le_bytes()); // Subchunk1Size (16 for PCM)
    bytes.extend_from_slice(&1u16.to_le_bytes());  // AudioFormat (1 = PCM)
    bytes.extend_from_slice(&num_channels.to_le_bytes());
    bytes.extend_from_slice(&sample_rate.to_le_bytes());
    bytes.extend_from_slice(&byte_rate.to_le_bytes());
    bytes.extend_from_slice(&block_align.to_le_bytes());
    bytes.extend_from_slice(&bits_per_sample.to_le_bytes());
    // "data" subchunk
    bytes.extend_from_slice(b"data");
    bytes.extend_from_slice(&subchunk2_size.to_le_bytes());
    // PCM samples (silence)
    bytes.resize(bytes.len() + subchunk2_size as usize, 0);

    fs::write(dest_path, bytes)
}

/// Creates a valid synthetic MP4 video file with genuine H.264 video and AAC audio
/// using FFmpeg lavfi filters (takes ~30ms), or falls back to valid ISO MP4 atoms.
pub fn create_synthetic_mp4(dest_path: &Path, duration_sec: u32) -> std::io::Result<()> {
    if let Some(parent) = dest_path.parent() {
        fs::create_dir_all(parent)?;
    }
    let mut cmd = std::process::Command::new("ffmpeg");
    cmd.args([
        "-y",
        "-f", "lavfi",
        "-i", "testsrc",
        "-f", "lavfi",
        "-i", "anullsrc=r=48000:cl=stereo",
        "-t", &duration_sec.max(1).to_string(),
        "-c:v", "libx264",
        "-pix_fmt", "yuv420p",
        "-c:a", "aac",
        dest_path.to_str().unwrap_or_default(),
    ]);

    #[cfg(target_os = "windows")]
    {
        use std::os::windows::process::CommandExt;
        const CREATE_NO_WINDOW: u32 = 0x08000000;
        cmd.creation_flags(CREATE_NO_WINDOW);
    }

    match cmd.status() {
        Ok(s) if s.success() => Ok(()),
        _ => create_dummy_mp4(dest_path),
    }
}
