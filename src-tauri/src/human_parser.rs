use base64::Engine;
use image::{imageops, GrayImage, ImageFormat, Luma, Rgba, RgbaImage};
use serde::{Deserialize, Serialize};
use std::collections::VecDeque;
use std::fs;
use std::io::{BufRead, BufReader, BufWriter, Cursor, Write};
use std::path::{Path, PathBuf};
use std::process::{Child, ChildStdin, ChildStdout, Command, Stdio};
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant, SystemTime};

use crate::process_manager::ProcessRegistry;

const HUMAN_PARSER_WORKER_SCRIPT: &str =
    include_str!("../../resources/scripts/human_parser_worker.py");
const CACHE_MODEL_TAG: &str = "v1_fashn_b4";
const L1_CACHE_CAPACITY: usize = 16;
const L2_MAX_ENTRIES: usize = 200;
const L2_MAX_BYTES: u64 = 50 * 1024 * 1024;
const L2_TTL_SECS: u64 = 24 * 3600;
const GPU_COOLDOWN_SECS: u64 = 120;

// fashn-ai/fashn-human-parser 18 semantic classes
pub const CLS_BG: u8 = 0;
pub const CLS_FACE: u8 = 1;
pub const CLS_HAIR: u8 = 2;
pub const CLS_TOP: u8 = 3;
pub const CLS_DRESS: u8 = 4;
pub const CLS_SKIRT: u8 = 5;
pub const CLS_PANTS: u8 = 6;
pub const CLS_BELT: u8 = 7;
pub const CLS_BAG: u8 = 8;
pub const CLS_HAT: u8 = 9;
pub const CLS_SCARF: u8 = 10;
pub const CLS_GLASSES: u8 = 11;
pub const CLS_ARMS: u8 = 12;
pub const CLS_HANDS: u8 = 13;
pub const CLS_LEGS: u8 = 14;
pub const CLS_FEET: u8 = 15;
pub const CLS_TORSO: u8 = 16;
pub const CLS_JEWELRY: u8 = 17;

pub const PRESET_CLOTHES_ALL: &[u8] = &[CLS_TOP, CLS_DRESS, CLS_SKIRT, CLS_PANTS, CLS_BELT, CLS_SCARF];
pub const PRESET_TOP: &[u8] = &[CLS_TOP, CLS_DRESS, CLS_SCARF];
pub const PRESET_BOTTOM: &[u8] = &[CLS_SKIRT, CLS_PANTS, CLS_BELT];
pub const PRESET_FACE: &[u8] = &[CLS_FACE, CLS_GLASSES];
pub const PRESET_FACE_HAIR: &[u8] = &[CLS_FACE, CLS_HAIR, CLS_GLASSES];
pub const PRESET_HAIR: &[u8] = &[CLS_HAIR];
pub const PRESET_BG: &[u8] = &[CLS_BG];

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct CachedParseMap {
    pub image_hash: String,
    pub width: u32,
    pub height: u32,
    pub orig_width: u32,
    pub orig_height: u32,
    #[serde(skip)]
    pub class_map: Vec<u8>,
    pub class_counts: Vec<u32>,
    pub class_bboxes: Vec<Option<[u32; 4]>>,
    pub has_human: bool,
    pub estimated_person_count: usize,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct HumanParserStatus {
    pub installed: bool,
    pub worker_running: bool,
    pub cache_entries_ram: usize,
    pub recommended_device: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct HumanParseSummary {
    pub image_hash: String,
    pub width: u32,
    pub height: u32,
    pub present_classes: Vec<u8>,
    pub has_human: bool,
    pub estimated_person_count: usize,
    pub cached: bool,
    pub elapsed_ms: u64,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct BuildParseMaskRequest {
    pub workspace_path: String,
    pub image_source: String,
    /// Preset name ("clothes", "top", "bottom", "face", "hair", "background") OR explicit class_ids
    #[serde(default)]
    pub preset: Option<String>,
    #[serde(default)]
    pub class_ids: Option<Vec<u8>>,
    #[serde(default)]
    pub invert: bool,
    #[serde(default = "default_mask_grow_px")]
    pub grow_px: u32,
    #[serde(default = "default_mask_feather_px")]
    pub feather_px: f32,
}

fn default_mask_grow_px() -> u32 {
    2
}
fn default_mask_feather_px() -> f32 {
    2.0
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct BuildParseMaskResponse {
    pub mask_data_url: String,
    pub coverage_percent: f32,
    pub has_human: bool,
    pub estimated_person_count: usize,
    pub is_empty: bool,
    pub cached: bool,
    pub elapsed_ms: u64,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum CutoutMode {
    AsIs,
    ClothesOnly,
    RemoveBg,
    HeadlessOutfit,
    FullBody,
}

impl CutoutMode {
    pub fn from_str_loose(s: &str) -> Self {
        match s.trim().to_ascii_lowercase().as_str() {
            "clothes_only" | "clothes" | "outfit" => Self::ClothesOnly,
            "remove_bg" | "no_bg" | "nobg" => Self::RemoveBg,
            "headless_outfit" | "headless" => Self::HeadlessOutfit,
            "full_body" | "fullbody" => Self::FullBody,
            _ => Self::AsIs,
        }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct HumanCutoutRequest {
    pub workspace_path: String,
    pub image_source: String,
    pub mode: String,
    #[serde(default)]
    pub transparent_preview: bool,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct HumanCutoutResponse {
    /// PNG data URL for UI WYSIWYG preview (transparent if transparent_preview=true)
    pub preview_data_url: String,
    /// True if auto-guard triggered and original image is preserved
    pub fallback_used: bool,
    pub fallback_reason: Option<String>,
    pub has_human: bool,
    pub estimated_person_count: usize,
    pub cached: bool,
    pub elapsed_ms: u64,
}

struct LiveWorker {
    child: Child,
    pid: u32,
    stdin: BufWriter<ChildStdin>,
    stdout: BufReader<ChildStdout>,
    workspace_path: String,
    last_used: Instant,
}

struct WorkerState {
    live: Option<LiveWorker>,
    gpu_cooldown_until: Option<Instant>,
}

struct LruCache {
    entries: VecDeque<Arc<CachedParseMap>>,
}

impl LruCache {
    fn new() -> Self {
        Self {
            entries: VecDeque::with_capacity(L1_CACHE_CAPACITY),
        }
    }

    fn get(&mut self, hash: &str) -> Option<Arc<CachedParseMap>> {
        if let Some(pos) = self.entries.iter().position(|e| e.image_hash == hash) {
            let item = self.entries.remove(pos)?;
            self.entries.push_front(Arc::clone(&item));
            return Some(item);
        }
        None
    }

    fn insert(&mut self, item: Arc<CachedParseMap>) {
        if let Some(pos) = self.entries.iter().position(|e| e.image_hash == item.image_hash) {
            self.entries.remove(pos);
        }
        self.entries.push_front(item);
        while self.entries.len() > L1_CACHE_CAPACITY {
            self.entries.pop_back();
        }
    }

    fn len(&self) -> usize {
        self.entries.len()
    }
}

pub struct HumanParserManager {
    worker: Mutex<WorkerState>,
    cache: Mutex<LruCache>,
}

impl HumanParserManager {
    pub fn new() -> Self {
        Self {
            worker: Mutex::new(WorkerState {
                live: None,
                gpu_cooldown_until: None,
            }),
            cache: Mutex::new(LruCache::new()),
        }
    }

    pub fn status(&self, workspace_path: &str) -> HumanParserStatus {
        let installed = crate::downloader::is_human_parser_installed(workspace_path);
        let worker_running = self
            .worker
            .lock()
            .map(|mut w| {
                if let Some(ref mut live) = w.live {
                    matches!(live.child.try_wait(), Ok(None))
                } else {
                    false
                }
            })
            .unwrap_or(false);
        let cache_entries_ram = self.cache.lock().map(|c| c.len()).unwrap_or(0);
        let (rec_dev, _) = pick_inference_device(false);
        HumanParserStatus {
            installed,
            worker_running,
            cache_entries_ram,
            recommended_device: rec_dev.to_string(),
        }
    }

    /// Releases VRAM held by the persistent worker (moves model to CPU + empty_cache)
    /// or terminates idle worker if needed. Safe to call before ComfyUI / LLM start.
    pub fn release_vram(&self, processes: &ProcessRegistry, kill_worker: bool) {
        let mut guard = match self.worker.lock() {
            Ok(g) => g,
            Err(_) => return,
        };
        if let Some(mut live) = guard.live.take() {
            if kill_worker {
                let _ = writeln!(live.stdin, "{{\"op\":\"shutdown\"}}");
                let _ = live.stdin.flush();
                let _ = live.child.kill();
                let _ = live.child.wait();
                processes.unregister(live.pid);
            } else {
                let req = "{\"op\":\"unload_vram\"}\n";
                let ok = live.stdin.write_all(req.as_bytes()).is_ok()
                    && live.stdin.flush().is_ok()
                    && {
                        let mut line = String::new();
                        live.stdout.read_line(&mut line).map(|n| n > 0).unwrap_or(false)
                    };
                if ok {
                    live.last_used = Instant::now();
                    guard.live = Some(live);
                } else {
                    let _ = live.child.kill();
                    let _ = live.child.wait();
                    processes.unregister(live.pid);
                }
            }
        }
    }

    /// Cleans staging temp folder (`<ws>/temp/human_parse_staging/`) safely outside Gallery.
    pub fn cleanup_staging_dir(workspace_path: &str) {
        let staging = Path::new(workspace_path)
            .join("temp")
            .join("human_parse_staging");
        if staging.is_dir() {
            let _ = fs::remove_dir_all(&staging);
        }
    }

    /// Parses image bytes (or loads from L1/L2 cache) and returns 18-class semantic map.
    pub fn parse_image_bytes(
        &self,
        workspace_path: &str,
        image_bytes: &[u8],
        processes: &ProcessRegistry,
    ) -> Result<(Arc<CachedParseMap>, bool, u64), String> {
        let t0 = Instant::now();
        let hash = compute_image_hash(image_bytes);

        // 1. L1 RAM cache
        if let Ok(mut cache) = self.cache.lock() {
            if let Some(hit) = cache.get(&hash) {
                return Ok((hit, true, t0.elapsed().as_millis() as u64));
            }
        }

        // 2. L2 Disk cache
        if let Some(disk_hit) = load_l2_cache(workspace_path, &hash) {
            let arc = Arc::new(disk_hit);
            if let Ok(mut cache) = self.cache.lock() {
                cache.insert(Arc::clone(&arc));
            }
            return Ok((arc, true, t0.elapsed().as_millis() as u64));
        }

        // 3. Ensure model installed
        if !crate::downloader::is_human_parser_installed(workspace_path) {
            return Err("NOT_INSTALLED: Модуль сегментации тела и одежды (FASHN Human Parser) не установлен. Установите его в Настройках → Модели и компоненты.".to_string());
        }

        // Write temp input to staging dir (RAII cleaned after inference)
        let staging_dir = Path::new(workspace_path)
            .join("temp")
            .join("human_parse_staging");
        let _ = fs::create_dir_all(&staging_dir);
        let tmp_in = staging_dir.join(format!("in_{}_{}.png", &hash[..12.min(hash.len())], uuid::Uuid::new_v4()));

        // Normalize input to RGB PNG so worker handles webp/jpg/rgba/dataurl cleanly
        let dyn_img = image::load_from_memory(image_bytes)
            .map_err(|e| format!("Не удалось декодировать изображение: {e}"))?;
        dyn_img
            .to_rgb8()
            .save(&tmp_in)
            .map_err(|e| format!("Не удалось сохранить временный файл для парсера: {e}"))?;

        let cache_dir = l2_cache_dir(workspace_path);
        let _ = fs::create_dir_all(&cache_dir);
        let out_map_png = cache_dir.join(format!("{hash}.png"));

        let res = self.run_worker_parse(workspace_path, &tmp_in, &out_map_png, processes);
        let _ = fs::remove_file(&tmp_in);

        let worker_resp = res?;

        let map_img = image::open(&out_map_png)
            .map_err(|e| format!("Не удалось прочитать карту классов из парсера: {e}"))?
            .to_luma8();
        let (mw, mh) = map_img.dimensions();
        let class_map = map_img.into_raw();

        let total_px = (mw as u64 * mh as u64).max(1);
        let human_px: u64 = worker_resp
            .class_counts
            .iter()
            .enumerate()
            .skip(1) // skip background (0)
            .map(|(_, &c)| c as u64)
            .sum();
        let has_human = human_px >= 200 && (human_px as f64 / total_px as f64) >= 0.005;

        let parsed = CachedParseMap {
            image_hash: hash.clone(),
            width: mw,
            height: mh,
            orig_width: worker_resp.orig_width,
            orig_height: worker_resp.orig_height,
            class_map,
            class_counts: worker_resp.class_counts,
            class_bboxes: worker_resp.class_bboxes,
            has_human,
            estimated_person_count: worker_resp.estimated_person_count,
        };

        // Save L2 JSON sidecar & trim L2 cache
        save_l2_meta(workspace_path, &parsed);
        trim_l2_cache(workspace_path);

        let arc = Arc::new(parsed);
        if let Ok(mut cache) = self.cache.lock() {
            cache.insert(Arc::clone(&arc));
        }

        Ok((arc, false, t0.elapsed().as_millis() as u64))
    }

    fn run_worker_parse(
        &self,
        workspace_path: &str,
        image_path: &Path,
        out_map_png: &Path,
        processes: &ProcessRegistry,
    ) -> Result<WorkerParseReply, String> {
        let mut guard = self
            .worker
            .lock()
            .map_err(|_| "Блокировка HumanParserManager повреждена".to_string())?;

        // Check idle timeout or workspace change
        let need_respawn = match guard.live.as_mut() {
            Some(live) => {
                live.workspace_path != workspace_path
                    || live.last_used.elapsed() > Duration::from_secs(90)
                    || !matches!(live.child.try_wait(), Ok(None))
            }
            None => true,
        };

        if need_respawn {
            if let Some(mut old) = guard.live.take() {
                let _ = old.child.kill();
                let _ = old.child.wait();
                processes.unregister(old.pid);
            }
            let spawned = spawn_worker(workspace_path, processes)?;
            guard.live = Some(spawned);
        }

        let gpu_cooled_down = guard
            .gpu_cooldown_until
            .map(|until| Instant::now() < until)
            .unwrap_or(false);
        let (device, release_after) = pick_inference_device(gpu_cooled_down);

        let req_json = serde_json::json!({
            "op": "parse",
            "image_path": image_path.to_string_lossy(),
            "out_map_png": out_map_png.to_string_lossy(),
            "device": device,
            "release_vram_after": release_after,
            "max_side": 2048,
        });

        let attempt = |live: &mut LiveWorker, payload: &serde_json::Value| -> Result<WorkerParseReply, String> {
            let line_str = serde_json::to_string(payload).map_err(|e| e.to_string())?;
            writeln!(live.stdin, "{line_str}")
                .and_then(|_| live.stdin.flush())
                .map_err(|e| format!("Ошибка записи в HumanParser worker: {e}"))?;

            let mut resp_line = String::new();
            let n = live
                .stdout
                .read_line(&mut resp_line)
                .map_err(|e| format!("Ошибка чтения ответа HumanParser worker: {e}"))?;
            if n == 0 {
                return Err("HumanParser worker неожиданно завершился (EOF)".to_string());
            }
            live.last_used = Instant::now();
            let reply: WorkerParseReply = serde_json::from_str(resp_line.trim())
                .map_err(|e| format!("Некорректный JSON от HumanParser worker: {e}"))?;
            if !reply.ok {
                return Err(reply
                    .error
                    .unwrap_or_else(|| "Неизвестная ошибка HumanParser worker".to_string()));
            }
            Ok(reply)
        };

        let live_ref = guard.live.as_mut().unwrap();
        match attempt(live_ref, &req_json) {
            Ok(reply) => {
                if reply.fallback_to_cpu {
                    guard.gpu_cooldown_until =
                        Some(Instant::now() + Duration::from_secs(GPU_COOLDOWN_SECS));
                }
                Ok(reply)
            }
            Err(first_err) => {
                // Kill crashed worker and do 1 clean CPU retry
                if let Some(mut dead) = guard.live.take() {
                    let _ = dead.child.kill();
                    let _ = dead.child.wait();
                    processes.unregister(dead.pid);
                }
                crate::logger::AppLogger::warn(
                    "human_parser",
                    &format!("Перезапуск воркера на CPU после сбоя: {first_err}"),
                );
                let respawned = spawn_worker(workspace_path, processes)?;
                guard.live = Some(respawned);
                guard.gpu_cooldown_until =
                    Some(Instant::now() + Duration::from_secs(GPU_COOLDOWN_SECS));
                let cpu_req = serde_json::json!({
                    "op": "parse",
                    "image_path": image_path.to_string_lossy(),
                    "out_map_png": out_map_png.to_string_lossy(),
                    "device": "cpu",
                    "release_vram_after": true,
                    "max_side": 2048,
                });
                attempt(guard.live.as_mut().unwrap(), &cpu_req)
            }
        }
    }
}

#[derive(Debug, Deserialize)]
struct WorkerParseReply {
    ok: bool,
    #[serde(default)]
    error: Option<String>,
    #[serde(default)]
    orig_width: u32,
    #[serde(default)]
    orig_height: u32,
    #[serde(default)]
    class_counts: Vec<u32>,
    #[serde(default)]
    class_bboxes: Vec<Option<[u32; 4]>>,
    #[serde(default)]
    estimated_person_count: usize,
    #[serde(default)]
    fallback_to_cpu: bool,
}

fn spawn_worker(workspace_path: &str, processes: &ProcessRegistry) -> Result<LiveWorker, String> {
    let python_exe = Path::new(workspace_path)
        .join("comfyui")
        .join("python_embeded")
        .join("python.exe");
    if !python_exe.is_file() {
        return Err(format!(
            "Не найден встроенный Python ComfyUI: {}",
            python_exe.display()
        ));
    }

    let script_dir = Path::new(workspace_path).join("scripts");
    let _ = fs::create_dir_all(&script_dir);
    let script_path = script_dir.join("human_parser_worker.py");
    let needs_write = fs::read_to_string(&script_path)
        .map(|existing| existing != HUMAN_PARSER_WORKER_SCRIPT)
        .unwrap_or(true);
    if needs_write {
        fs::write(&script_path, HUMAN_PARSER_WORKER_SCRIPT)
            .map_err(|e| format!("Не удалось записать human_parser_worker.py: {e}"))?;
    }

    let model_dir = crate::downloader::human_parser_model_dir(workspace_path);

    let mut cmd = Command::new(&python_exe);
    cmd.arg("-u")
        .arg(&script_path)
        .arg("--model-dir")
        .arg(&model_dir)
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .stderr(Stdio::null());

    #[cfg(target_os = "windows")]
    {
        use std::os::windows::process::CommandExt;
        cmd.creation_flags(0x08000000); // CREATE_NO_WINDOW
    }

    let mut child = cmd
        .spawn()
        .map_err(|e| format!("Не удалось запустить human_parser_worker.py: {e}"))?;
    let pid = child.id();
    processes.register(pid);

    let stdin = child
        .stdin
        .take()
        .ok_or_else(|| "Не удалось получить stdin HumanParser worker".to_string())?;
    let stdout = child
        .stdout
        .take()
        .ok_or_else(|| "Не удалось получить stdout HumanParser worker".to_string())?;

    let mut reader = BufReader::new(stdout);
    let mut ready_line = String::new();
    match reader.read_line(&mut ready_line) {
        Ok(n) if n > 0 && ready_line.contains("\"ready\"") => Ok(LiveWorker {
            child,
            pid,
            stdin: BufWriter::new(stdin),
            stdout: reader,
            workspace_path: workspace_path.to_string(),
            last_used: Instant::now(),
        }),
        Ok(_) => {
            let _ = child.kill();
            let _ = child.wait();
            processes.unregister(pid);
            Err(format!(
                "HumanParser worker не подтвердил готовность: {}",
                ready_line.trim()
            ))
        }
        Err(e) => {
            let _ = child.kill();
            let _ = child.wait();
            processes.unregister(pid);
            Err(format!("Ошибка ожидания готовности HumanParser worker: {e}"))
        }
    }
}

/// Hardware-aware VRAM discipline:
/// - AMD (any VRAM) or < 8 GB VRAM -> CPU (0 MB VRAM, avoids Windows ROCm TDR alongside ComfyUI)
/// - NVIDIA 8-14 GB -> GPU FP16 with immediate VRAM release if >= 2.0 GB free, else CPU
/// - NVIDIA >= 15 GB -> GPU FP16 if >= 2.5 GB free, else CPU
fn pick_inference_device(gpu_cooldown_active: bool) -> (&'static str, bool) {
    if gpu_cooldown_active {
        return ("cpu", true);
    }
    let specs = crate::hardware::detect_hardware();
    if !specs.gpu.is_nvidia || specs.gpu.vram_gb < 7.5 {
        return ("cpu", true);
    }

    // Check live free VRAM if available
    let live = crate::hardware::get_live_hardware_stats();
    let free_vram_gb = match (live.vram_total_gb, live.vram_used_gb) {
        (Some(total), Some(used)) if total > 0.0 => (total - used).max(0.0),
        _ => specs.gpu.vram_gb,
    };

    if specs.gpu.vram_gb < 15.0 {
        if free_vram_gb >= 2.0 {
            ("cuda", true) // release VRAM right after inference on 8-12GB cards
        } else {
            ("cpu", true)
        }
    } else if free_vram_gb >= 2.5 {
        ("cuda", false)
    } else {
        ("cpu", true)
    }
}

/// Deterministic 128-bit FNV-1a hash + byte length (zero extra crates).
pub fn compute_image_hash(bytes: &[u8]) -> String {
    let mut h1: u64 = 0xcbf29ce484222325;
    let mut h2: u64 = 0x84222325cbf29ce4;
    for (idx, &b) in bytes.iter().enumerate() {
        h1 ^= b as u64;
        h1 = h1.wrapping_mul(0x100000001b3);
        h2 ^= (b as u64).wrapping_add((idx as u64).wrapping_mul(31));
        h2 = h2.wrapping_mul(0x100000001b3);
    }
    format!("{CACHE_MODEL_TAG}_{h1:016x}{h2:016x}_{}", bytes.len())
}

fn l2_cache_dir(workspace_path: &str) -> PathBuf {
    Path::new(workspace_path)
        .join("temp")
        .join("human_parse_cache")
}

fn load_l2_cache(workspace_path: &str, hash: &str) -> Option<CachedParseMap> {
    let dir = l2_cache_dir(workspace_path);
    let png_path = dir.join(format!("{hash}.png"));
    let json_path = dir.join(format!("{hash}.json"));
    if !png_path.is_file() || !json_path.is_file() {
        return None;
    }
    if let Ok(meta) = fs::metadata(&png_path) {
        if let Ok(modified) = meta.modified() {
            if SystemTime::now()
                .duration_since(modified)
                .map(|d| d.as_secs() > L2_TTL_SECS)
                .unwrap_or(false)
            {
                let _ = fs::remove_file(&png_path);
                let _ = fs::remove_file(&json_path);
                return None;
            }
        }
    }
    let json_str = fs::read_to_string(&json_path).ok()?;
    let mut parsed: CachedParseMap = serde_json::from_str(&json_str).ok()?;
    let map_img = image::open(&png_path).ok()?.to_luma8();
    let (w, h) = map_img.dimensions();
    if w != parsed.width || h != parsed.height {
        return None;
    }
    parsed.class_map = map_img.into_raw();
    Some(parsed)
}

fn save_l2_meta(workspace_path: &str, parsed: &CachedParseMap) {
    let dir = l2_cache_dir(workspace_path);
    let _ = fs::create_dir_all(&dir);
    let json_path = dir.join(format!("{}.json", parsed.image_hash));
    if let Ok(text) = serde_json::to_string(parsed) {
        let _ = fs::write(json_path, text);
    }
}

fn trim_l2_cache(workspace_path: &str) {
    let dir = l2_cache_dir(workspace_path);
    let Ok(entries) = fs::read_dir(&dir) else {
        return;
    };
    let mut pngs: Vec<(PathBuf, SystemTime, u64)> = Vec::new();
    let mut total_bytes: u64 = 0;
    for entry in entries.flatten() {
        let path = entry.path();
        if path.extension().and_then(|e| e.to_str()) == Some("png") {
            if let Ok(meta) = entry.metadata() {
                let sz = meta.len();
                total_bytes += sz;
                let mtime = meta.modified().unwrap_or(SystemTime::UNIX_EPOCH);
                pngs.push((path, mtime, sz));
            }
        }
    }
    if pngs.len() <= L2_MAX_ENTRIES && total_bytes <= L2_MAX_BYTES {
        return;
    }
    // Oldest first
    pngs.sort_by_key(|(_, mtime, _)| *mtime);
    let mut count = pngs.len();
    for (png_path, _, sz) in pngs {
        if count <= L2_MAX_ENTRIES && total_bytes <= L2_MAX_BYTES {
            break;
        }
        let json_path = png_path.with_extension("json");
        let _ = fs::remove_file(&png_path);
        let _ = fs::remove_file(&json_path);
        count = count.saturating_sub(1);
        total_bytes = total_bytes.saturating_sub(sz);
    }
}

/// Decodes a local file path or `data:image/...;base64,...` URI into raw bytes.
pub fn load_image_source_bytes(source: &str) -> Result<Vec<u8>, String> {
    let trimmed = source.trim();
    if trimmed.is_empty() {
        return Err("Пустой путь к изображению".to_string());
    }
    if let Some(rest) = trimmed.strip_prefix("data:") {
        let (_, b64) = rest
            .split_once("base64,")
            .ok_or_else(|| "Некорректный data URI (ожидался base64)".to_string())?;
        return base64::engine::general_purpose::STANDARD
            .decode(b64.trim())
            .map_err(|e| format!("Ошибка декодирования base64 изображения: {e}"));
    }
    let clean_path = trimmed
        .strip_prefix("file:///")
        .or_else(|| trimmed.strip_prefix("file://"))
        .unwrap_or(trimmed);
    fs::read(clean_path)
        .map_err(|e| format!("Не удалось прочитать файл изображения '{clean_path}': {e}"))
}

pub fn resolve_preset_class_ids(preset: Option<&str>, explicit: Option<&[u8]>) -> Vec<u8> {
    if let Some(ids) = explicit {
        if !ids.is_empty() {
            return ids.to_vec();
        }
    }
    match preset.map(|s| s.trim().to_ascii_lowercase()).as_deref() {
        Some("clothes" | "clothes_all" | "outfit") => PRESET_CLOTHES_ALL.to_vec(),
        Some("top" | "upper") => PRESET_TOP.to_vec(),
        Some("bottom" | "lower" | "pants") => PRESET_BOTTOM.to_vec(),
        Some("face" | "head") => PRESET_FACE.to_vec(),
        Some("face_hair" | "head_hair") => PRESET_FACE_HAIR.to_vec(),
        Some("hair") => PRESET_HAIR.to_vec(),
        Some("background" | "bg") => PRESET_BG.to_vec(),
        _ => PRESET_CLOTHES_ALL.to_vec(),
    }
}

/// Fast separable morphological dilation on a binary 0/255 GrayImage.
fn dilate_gray(src: &GrayImage, radius: u32) -> GrayImage {
    if radius == 0 {
        return src.clone();
    }
    let (w, h) = src.dimensions();
    let r = radius as i32;
    let mut horiz = GrayImage::new(w, h);
    for y in 0..h {
        for x in 0..w {
            let mut max_v = 0u8;
            let x0 = (x as i32 - r).max(0) as u32;
            let x1 = (x as i32 + r).min(w as i32 - 1) as u32;
            for nx in x0..=x1 {
                let v = src.get_pixel(nx, y)[0];
                if v > max_v {
                    max_v = v;
                    if max_v == 255 {
                        break;
                    }
                }
            }
            horiz.put_pixel(x, y, Luma([max_v]));
        }
    }
    let mut out = GrayImage::new(w, h);
    for y in 0..h {
        let y0 = (y as i32 - r).max(0) as u32;
        let y1 = (y as i32 + r).min(h as i32 - 1) as u32;
        for x in 0..w {
            let mut max_v = 0u8;
            for ny in y0..=y1 {
                let v = horiz.get_pixel(x, ny)[0];
                if v > max_v {
                    max_v = v;
                    if max_v == 255 {
                        break;
                    }
                }
            }
            out.put_pixel(x, y, Luma([max_v]));
        }
    }
    out
}

/// Pure-Rust mask synthesis from cached 18-class map (< 25 ms).
/// Returns `(mask_data_url, coverage_percent, is_empty)`.
pub fn build_mask_from_map(
    map: &CachedParseMap,
    class_ids: &[u8],
    invert: bool,
    grow_px: u32,
    feather_px: f32,
) -> Result<(String, f32, bool), String> {
    build_mask_from_map_with_exclusions(map, class_ids, &[], invert, grow_px, feather_px)
}

/// Pure-Rust mask synthesis with optional hard exclusion classes subtracted **after** dilation
/// (e.g., protect `hair`, `face`, `hat`, `glasses` so garment dilation never eats into dark hair).
pub fn build_mask_from_map_with_exclusions(
    map: &CachedParseMap,
    class_ids: &[u8],
    exclude_after_dilate_ids: &[u8],
    invert: bool,
    grow_px: u32,
    feather_px: f32,
) -> Result<(String, f32, bool), String> {
    let mut lut = [false; 256];
    for &c in class_ids {
        lut[c as usize] = true;
    }

    let (w, h) = (map.width, map.height);
    let total = (w as usize) * (h as usize);
    let mut raw = vec![0u8; total];
    let mut count = 0usize;
    for (i, &cls) in map.class_map.iter().enumerate() {
        let hit = lut[cls as usize];
        let keep = if invert { !hit } else { hit };
        if keep {
            raw[i] = 255;
            count += 1;
        }
    }

    let coverage = if total > 0 {
        (count as f32 / total as f32) * 100.0
    } else {
        0.0
    };
    let is_empty = count < 50;

    let mut gray = GrayImage::from_raw(w, h, raw)
        .ok_or_else(|| "Не удалось собрать буфер маски".to_string())?;
    if !is_empty {
        if grow_px > 0 {
            gray = dilate_gray(&gray, grow_px.min(16));
        }
        if !invert && !exclude_after_dilate_ids.is_empty() {
            let mut excl_lut = [false; 256];
            for &c in exclude_after_dilate_ids {
                excl_lut[c as usize] = true;
            }
            let buf = gray.as_mut();
            for (i, &cls) in map.class_map.iter().enumerate() {
                if excl_lut[cls as usize] {
                    buf[i] = 0;
                }
            }
        }
        if feather_px > 0.25 {
            gray = imageops::blur(&gray, feather_px.clamp(0.5, 12.0));
        }
    }

    let mut png_bytes = Vec::new();
    gray.write_to(&mut Cursor::new(&mut png_bytes), ImageFormat::Png)
        .map_err(|e| format!("Ошибка кодирования PNG маски: {e}"))?;
    let b64 = base64::engine::general_purpose::STANDARD.encode(&png_bytes);
    Ok((format!("data:image/png;base64,{b64}"), coverage, is_empty))
}

pub struct CutoutOutput {
    pub image: RgbaImage,
    pub fallback_used: bool,
    pub fallback_reason: Option<String>,
}

/// Pure-Rust cutout synthesis from cached 18-class map with auto-guards for:
/// - `ClothesOnly` ("invisible mannequin" on white or transparent, skips flat-lay/hangers/micro-lingerie)
/// - `RemoveBg` (foreground classes 1..=17)
/// - `HeadlessOutfit` (`outfit_4` clean collar cut + height/floor normalization)
/// - `FullBody` (`basic_4` / `standard_5` seamless backdrop + height/floor normalization)
pub fn build_cutout_from_map(
    src_rgba: &RgbaImage,
    map: &CachedParseMap,
    mode: CutoutMode,
    bg_rgb: Option<[u8; 3]>,
) -> CutoutOutput {
    if mode == CutoutMode::AsIs {
        return CutoutOutput {
            image: src_rgba.clone(),
            fallback_used: false,
            fallback_reason: None,
        };
    }

    let (sw, sh) = src_rgba.dimensions();
    // Resample class_map if src dimensions differ from cached map
    let map_aligned: Vec<u8> = if map.width == sw && map.height == sh {
        map.class_map.clone()
    } else {
        let g = GrayImage::from_raw(map.width, map.height, map.class_map.clone())
            .unwrap_or_else(|| GrayImage::new(sw, sh));
        imageops::resize(&g, sw, sh, imageops::FilterType::Nearest).into_raw()
    };

    let total_px = (sw as f64 * sh as f64).max(1.0);
    let mut counts = [0u64; 18];
    for &c in &map_aligned {
        if (c as usize) < 18 {
            counts[c as usize] += 1;
        }
    }

    let human_body_px = counts[CLS_FACE as usize]
        + counts[CLS_HAIR as usize]
        + counts[CLS_ARMS as usize]
        + counts[CLS_HANDS as usize]
        + counts[CLS_LEGS as usize]
        + counts[CLS_TORSO as usize];
    let garment_px = counts[CLS_TOP as usize]
        + counts[CLS_DRESS as usize]
        + counts[CLS_SKIRT as usize]
        + counts[CLS_PANTS as usize];

    if mode == CutoutMode::ClothesOnly {
        let human_ratio = human_body_px as f64 / total_px;
        let garment_ratio = garment_px as f64 / total_px;
        let garment_share = if human_body_px + garment_px > 0 {
            garment_px as f64 / (human_body_px + garment_px) as f64
        } else {
            0.0
        };
        if human_ratio < 0.03 {
            return CutoutOutput {
                image: src_rgba.clone(),
                fallback_used: true,
                fallback_reason: Some("На фото не найден человек — используется исходник целиком".to_string()),
            };
        }
        if garment_ratio < 0.04 || garment_share < 0.12 {
            return CutoutOutput {
                image: src_rgba.clone(),
                fallback_used: true,
                fallback_reason: Some("Не удалось чётко отделить одежду — используется исходник целиком".to_string()),
            };
        }

        let mut raw_mask = vec![0u8; (sw * sh) as usize];
        for (i, &c) in map_aligned.iter().enumerate() {
            if matches!(c, CLS_TOP | CLS_DRESS | CLS_SKIRT | CLS_PANTS | CLS_BELT | CLS_SCARF) {
                raw_mask[i] = 255;
            }
        }
        fill_interior_holes(&mut raw_mask, sw, sh);
        let gray = GrayImage::from_raw(sw, sh, raw_mask).unwrap();
        let dilated = dilate_gray(&gray, 2);
        let soft = imageops::blur(&dilated, 1.2);
        let cropped = composite_and_tight_crop(src_rgba, &soft, bg_rgb, 0.09);
        return CutoutOutput {
            image: cropped,
            fallback_used: false,
            fallback_reason: None,
        };
    }

    if mode == CutoutMode::RemoveBg {
        let fg_px: u64 = counts.iter().skip(1).sum();
        if (fg_px as f64 / total_px) < 0.03 {
            return CutoutOutput {
                image: src_rgba.clone(),
                fallback_used: true,
                fallback_reason: Some("На фото не найден человек — используется исходник целиком".to_string()),
            };
        }
        let mut raw_mask = vec![0u8; (sw * sh) as usize];
        for (i, &c) in map_aligned.iter().enumerate() {
            if c != CLS_BG {
                raw_mask[i] = 255;
            }
        }
        fill_interior_holes(&mut raw_mask, sw, sh);
        let gray = GrayImage::from_raw(sw, sh, raw_mask).unwrap();
        let soft = imageops::blur(&gray, 1.0);
        let out = composite_full_frame(src_rgba, &soft, bg_rgb);
        return CutoutOutput {
            image: out,
            fallback_used: false,
            fallback_reason: None,
        };
    }

    // HeadlessOutfit (outfit_4) & FullBody (basic_4 / standard_5)
    let mut raw_mask = vec![0u8; (sw * sh) as usize];
    if mode == CutoutMode::HeadlessOutfit {
        // Collect Y coordinates of upper garments to find collar top line
        let mut upper_ys: Vec<u32> = Vec::new();
        for y in 0..sh {
            for x in 0..sw {
                let c = map_aligned[(y * sw + x) as usize];
                if matches!(c, CLS_TOP | CLS_DRESS | CLS_SCARF) {
                    upper_ys.push(y);
                }
            }
        }
        let y_collar_top = if upper_ys.len() >= 50 {
            upper_ys.sort_unstable();
            upper_ys[(upper_ys.len() as f32 * 0.005) as usize]
        } else {
            0
        };

        for y in 0..sh {
            for x in 0..sw {
                let idx = (y * sw + x) as usize;
                let c = map_aligned[idx];
                if c == CLS_BG || matches!(c, CLS_FACE | CLS_HAIR | CLS_HAT | CLS_GLASSES) {
                    continue;
                }
                if y_collar_top > 0 && y < y_collar_top {
                    continue;
                }
                raw_mask[idx] = 255;
            }
        }

        // Remove exposed neck skin outside horizontal garment span in collar band
        if y_collar_top > 0 {
            let band_end = sh.min(y_collar_top + (sh / 25).max(16));
            for y in y_collar_top..band_end {
                let mut gx_min = sw;
                let mut gx_max = 0u32;
                let mut g_cnt = 0u32;
                for x in 0..sw {
                    let c = map_aligned[(y * sw + x) as usize];
                    if matches!(c, CLS_TOP | CLS_DRESS | CLS_SCARF) {
                        gx_min = gx_min.min(x);
                        gx_max = gx_max.max(x);
                        g_cnt += 1;
                    }
                }
                for x in 0..sw {
                    let idx = (y * sw + x) as usize;
                    let c = map_aligned[idx];
                    if matches!(c, CLS_TORSO | CLS_JEWELRY) {
                        if g_cnt < 4 || x < gx_min || x > gx_max {
                            raw_mask[idx] = 0;
                        }
                    }
                }
            }
        }
    } else {
        for (i, &c) in map_aligned.iter().enumerate() {
            if c != CLS_BG {
                raw_mask[i] = 255;
            }
        }
    }

    fill_interior_holes(&mut raw_mask, sw, sh);
    let gray = GrayImage::from_raw(sw, sh, raw_mask).unwrap();
    let soft = imageops::blur(&gray, 0.9);
    let bg = bg_rgb.unwrap_or([255, 255, 255]);
    let normalized = normalize_body_on_bg(src_rgba, &soft, bg, 0.87, 0.05);
    CutoutOutput {
        image: normalized,
        fallback_used: false,
        fallback_reason: None,
    }
}

/// Fills enclosed zero-valued interior holes inside a binary mask (`0`/`255`) by BFS flood-filling
/// exterior background starting strictly from the 4 outer borders of the image.
/// Prevents FASHN Human Parser from punching solid white/grey holes inside blonde hair or dark fur.
pub fn fill_interior_holes(mask: &mut [u8], w: u32, h: u32) {
    let wu = w as usize;
    let hu = h as usize;
    if wu < 3 || hu < 3 || mask.len() != wu * hu {
        return;
    }
    let mut exterior = vec![false; wu * hu];
    let mut queue: VecDeque<usize> = VecDeque::new();

    let mut seed = |idx: usize| {
        if mask[idx] == 0 && !exterior[idx] {
            exterior[idx] = true;
            queue.push_back(idx);
        }
    };

    for x in 0..wu {
        seed(x);
        seed((hu - 1) * wu + x);
    }
    for y in 1..(hu - 1) {
        seed(y * wu);
        seed(y * wu + (wu - 1));
    }

    while let Some(idx) = queue.pop_front() {
        let x = idx % wu;
        let y = idx / wu;
        if x > 0 {
            let n = idx - 1;
            if mask[n] == 0 && !exterior[n] {
                exterior[n] = true;
                queue.push_back(n);
            }
        }
        if x + 1 < wu {
            let n = idx + 1;
            if mask[n] == 0 && !exterior[n] {
                exterior[n] = true;
                queue.push_back(n);
            }
        }
        if y > 0 {
            let n = idx - wu;
            if mask[n] == 0 && !exterior[n] {
                exterior[n] = true;
                queue.push_back(n);
            }
        }
        if y + 1 < hu {
            let n = idx + wu;
            if mask[n] == 0 && !exterior[n] {
                exterior[n] = true;
                queue.push_back(n);
            }
        }
    }

    for i in 0..(wu * hu) {
        if mask[i] == 0 && !exterior[i] {
            mask[i] = 255;
        }
    }
}

fn composite_full_frame(src: &RgbaImage, alpha: &GrayImage, bg_rgb: Option<[u8; 3]>) -> RgbaImage {
    let (w, h) = src.dimensions();
    let mut out = RgbaImage::new(w, h);
    for y in 0..h {
        for x in 0..w {
            let sp = src.get_pixel(x, y);
            let a = alpha.get_pixel(x, y)[0];
            if let Some(bg) = bg_rgb {
                let af = a as f32 / 255.0;
                let inv = 1.0 - af;
                out.put_pixel(
                    x,
                    y,
                    Rgba([
                        (sp[0] as f32 * af + bg[0] as f32 * inv).round().clamp(0.0, 255.0) as u8,
                        (sp[1] as f32 * af + bg[1] as f32 * inv).round().clamp(0.0, 255.0) as u8,
                        (sp[2] as f32 * af + bg[2] as f32 * inv).round().clamp(0.0, 255.0) as u8,
                        255,
                    ]),
                );
            } else {
                out.put_pixel(x, y, Rgba([sp[0], sp[1], sp[2], a]));
            }
        }
    }
    out
}

fn composite_and_tight_crop(
    src: &RgbaImage,
    alpha: &GrayImage,
    bg_rgb: Option<[u8; 3]>,
    pad_frac: f32,
) -> RgbaImage {
    let (w, h) = src.dimensions();
    let mut x0 = w;
    let mut y0 = h;
    let mut x1 = 0u32;
    let mut y1 = 0u32;
    let mut found = false;
    for y in 0..h {
        for x in 0..w {
            if alpha.get_pixel(x, y)[0] > 80 {
                x0 = x0.min(x);
                y0 = y0.min(y);
                x1 = x1.max(x);
                y1 = y1.max(y);
                found = true;
            }
        }
    }
    let comp = composite_full_frame(src, alpha, bg_rgb);
    if !found || x1 <= x0 || y1 <= y0 {
        return comp;
    }
    let bw = (x1 - x0 + 1) as f32;
    let bh = (y1 - y0 + 1) as f32;
    let pad = (bw.max(bh) * pad_frac).round().max(12.0) as u32;
    let cw = (x1 - x0 + 1) + pad * 2;
    let ch = (y1 - y0 + 1) + pad * 2;
    let fill = match bg_rgb {
        Some(bg) => Rgba([bg[0], bg[1], bg[2], 255]),
        None => Rgba([0, 0, 0, 0]),
    };
    let mut canvas = RgbaImage::from_pixel(cw, ch, fill);
    for y in y0..=y1 {
        for x in x0..=x1 {
            canvas.put_pixel(x - x0 + pad, y - y0 + pad, *comp.get_pixel(x, y));
        }
    }
    canvas
}

fn normalize_body_on_bg(
    src: &RgbaImage,
    alpha: &GrayImage,
    bg: [u8; 3],
    target_height_frac: f32,
    bottom_margin_frac: f32,
) -> RgbaImage {
    let (w, h) = src.dimensions();
    let mut x0 = w;
    let mut y0 = h;
    let mut x1 = 0u32;
    let mut y1 = 0u32;
    let mut count = 0usize;
    for y in 0..h {
        for x in 0..w {
            if alpha.get_pixel(x, y)[0] > 90 {
                x0 = x0.min(x);
                y0 = y0.min(y);
                x1 = x1.max(x);
                y1 = y1.max(y);
                count += 1;
            }
        }
    }
    if count < 200 || x1 <= x0 || y1 <= y0 {
        return src.clone();
    }

    let comp = composite_full_frame(src, alpha, Some(bg));
    let fg_w = (x1 - x0 + 1) as f32;
    let fg_h = (y1 - y0 + 1) as f32;
    let cx0 = x0.saturating_sub(2);
    let cy0 = y0.saturating_sub(2);
    let cx1 = (x1 + 2).min(w - 1);
    let cy1 = (y1 + 2).min(h - 1);

    let cropped = imageops::crop_imm(&comp, cx0, cy0, cx1 - cx0 + 1, cy1 - cy0 + 1).to_image();
    let target_h = (h as f32 * target_height_frac).max(64.0);
    let max_w = (w as f32 * 0.90).max(64.0);
    let scale = (target_h / fg_h).min(max_w / fg_w);

    let new_w = ((cropped.width() as f32 * scale).round() as u32).max(1);
    let new_h = ((cropped.height() as f32 * scale).round() as u32).max(1);
    let resized = imageops::resize(&cropped, new_w, new_h, imageops::FilterType::Lanczos3);

    let pad_bottom_scaled = ((cy1 - y1) as f32 * scale).round() as i32;
    let pad_left_scaled = ((x0 - cx0) as f32 * scale).round() as i32;
    let fg_w_scaled = (fg_w * scale).round() as i32;

    let floor_y = h as i32 - ((h as f32 * bottom_margin_frac).round() as i32).max(4);
    let paste_y = (floor_y - (new_h as i32 - pad_bottom_scaled)).max(4);
    let paste_x = ((w as i32 - fg_w_scaled) / 2) - pad_left_scaled;

    let mut canvas = RgbaImage::from_pixel(w, h, Rgba([bg[0], bg[1], bg[2], 255]));
    for y in 0..new_h {
        let dy = paste_y + y as i32;
        if dy < 0 || dy >= h as i32 {
            continue;
        }
        for x in 0..new_w {
            let dx = paste_x + x as i32;
            if dx < 0 || dx >= w as i32 {
                continue;
            }
            canvas.put_pixel(dx as u32, dy as u32, *resized.get_pixel(x, y));
        }
    }
    canvas
}

/// Applies precision face softening on a single body panel using `face (1) + glasses (11)` mask
/// with Y-guardrail (`y <= 0.35 * H`) to avoid blurring face prints on T-shirts.
/// Returns `true` if neural face mask was found and applied, `false` if caller should fall back to elliptical blur.
pub fn apply_soften_body_face_neural_on_panel(panel: &mut RgbaImage, map: &CachedParseMap) -> bool {
    let (pw, ph) = panel.dimensions();
    let map_aligned: Vec<u8> = if map.width == pw && map.height == ph {
        map.class_map.clone()
    } else {
        let g = GrayImage::from_raw(map.width, map.height, map.class_map.clone())
            .unwrap_or_else(|| GrayImage::new(pw, ph));
        imageops::resize(&g, pw, ph, imageops::FilterType::Nearest).into_raw()
    };

    let y_limit = ((ph as f32) * 0.35).round() as u32;
    let mut raw_mask = vec![0u8; (pw * ph) as usize];
    let mut face_px = 0usize;
    for y in 0..ph.min(y_limit) {
        for x in 0..pw {
            let idx = (y * pw + x) as usize;
            if matches!(map_aligned[idx], CLS_FACE | CLS_GLASSES) {
                raw_mask[idx] = 255;
                face_px += 1;
            }
        }
    }

    let min_face_px = ((pw as f32 * ph as f32) * 0.0015).max(30.0) as usize;
    if face_px < min_face_px {
        return false;
    }

    let gray = GrayImage::from_raw(pw, ph, raw_mask).unwrap();
    let dilated = dilate_gray(&gray, 3);
    let feathered = imageops::blur(&dilated, 5.0);
    let blurred = imageops::blur(panel, 7.0);

    for y in 0..ph {
        for x in 0..pw {
            let m = feathered.get_pixel(x, y)[0] as f32 / 255.0;
            if m <= 0.01 {
                continue;
            }
            let alpha = (m * 0.85).clamp(0.0, 0.85);
            let orig = panel.get_pixel(x, y);
            let bl = blurred.get_pixel(x, y);
            panel.put_pixel(
                x,
                y,
                Rgba([
                    (orig[0] as f32 * (1.0 - alpha) + bl[0] as f32 * alpha).round() as u8,
                    (orig[1] as f32 * (1.0 - alpha) + bl[1] as f32 * alpha).round() as u8,
                    (orig[2] as f32 * (1.0 - alpha) + bl[2] as f32 * alpha).round() as u8,
                    orig[3],
                ]),
            );
        }
    }
    true
}

#[cfg(test)]
mod tests {
    use super::*;

    fn make_synthetic_map(w: u32, h: u32, fill: impl Fn(u32, u32) -> u8) -> CachedParseMap {
        let mut class_map = vec![0u8; (w * h) as usize];
        let mut counts = vec![0u32; 18];
        for y in 0..h {
            for x in 0..w {
                let c = fill(x, y);
                class_map[(y * w + x) as usize] = c;
                if (c as usize) < 18 {
                    counts[c as usize] += 1;
                }
            }
        }
        CachedParseMap {
            image_hash: "test_hash".to_string(),
            width: w,
            height: h,
            orig_width: w,
            orig_height: h,
            class_map,
            class_counts: counts,
            class_bboxes: vec![None; 18],
            has_human: true,
            estimated_person_count: 1,
        }
    }

    #[test]
    fn test_build_mask_from_map_and_invert() {
        let map = make_synthetic_map(100, 100, |x, y| {
            if (30..70).contains(&x) && (20..60).contains(&y) {
                CLS_TOP
            } else {
                CLS_BG
            }
        });
        let (url, cov, empty) = build_mask_from_map(&map, PRESET_TOP, false, 0, 0.0).unwrap();
        assert!(url.starts_with("data:image/png;base64,"));
        assert!(!empty);
        assert!((cov - 16.0).abs() < 0.5, "expected ~16% coverage, got {cov}");

        let (_, cov_inv, empty_inv) = build_mask_from_map(&map, PRESET_TOP, true, 0, 0.0).unwrap();
        assert!(!empty_inv);
        assert!((cov_inv - 84.0).abs() < 0.5);
    }

    #[test]
    fn test_clothes_only_auto_guard_skips_flat_lay_without_human() {
        let src = RgbaImage::from_pixel(100, 100, Rgba([220, 40, 40, 255]));
        // Only garment pixels, zero human skin/face/hair -> flat-lay on hanger
        let map = make_synthetic_map(100, 100, |x, y| {
            if (20..80).contains(&x) && (20..80).contains(&y) {
                CLS_TOP
            } else {
                CLS_BG
            }
        });
        let out = build_cutout_from_map(&src, &map, CutoutMode::ClothesOnly, Some([255, 255, 255]));
        assert!(out.fallback_used, "flat-lay without human must trigger auto-guard fallback");
    }

    #[test]
    fn test_clothes_only_isolates_garment_and_strips_face() {
        let mut src = RgbaImage::from_pixel(120, 200, Rgba([180, 180, 180, 255]));
        for y in 10..45 {
            for x in 45..75 {
                src.put_pixel(x, y, Rgba([210, 160, 130, 255])); // face
            }
        }
        for y in 50..140 {
            for x in 30..90 {
                src.put_pixel(x, y, Rgba([30, 80, 200, 255])); // blue shirt
            }
        }
        let map = make_synthetic_map(120, 200, |x, y| {
            if (45..75).contains(&x) && (10..45).contains(&y) {
                CLS_FACE
            } else if (30..90).contains(&x) && (50..140).contains(&y) {
                CLS_TOP
            } else {
                CLS_BG
            }
        });
        let out = build_cutout_from_map(&src, &map, CutoutMode::ClothesOnly, Some([255, 255, 255]));
        assert!(!out.fallback_used);
        // Tight-cropped around shirt (60x90 + padding) -> much smaller than original 120x200 height
        assert!(out.image.height() < 160);
        // Top-left corner must be pure white
        assert_eq!(*out.image.get_pixel(0, 0), Rgba([255, 255, 255, 255]));
    }

    #[test]
    fn test_soften_body_face_neural_respects_y_guardrail() {
        let mut panel = RgbaImage::from_pixel(100, 200, Rgba([255, 255, 255, 255]));
        // High-contrast checkerboard in face area (top) and shirt print area (middle)
        for y in 10..40 {
            for x in 35..65 {
                let v = if (x + y) % 2 == 0 { 0 } else { 255 };
                panel.put_pixel(x, y, Rgba([v, v, v, 255]));
            }
        }
        for y in 100..130 {
            for x in 35..65 {
                let v = if (x + y) % 2 == 0 { 0 } else { 255 };
                panel.put_pixel(x, y, Rgba([v, v, v, 255]));
            }
        }
        // Mark both regions as CLS_FACE (simulating a face print on T-shirt at y=100..130)
        let map = make_synthetic_map(100, 200, |x, y| {
            if (35..65).contains(&x) && ((10..40).contains(&y) || (100..130).contains(&y)) {
                CLS_FACE
            } else {
                CLS_BG
            }
        });
        let applied = apply_soften_body_face_neural_on_panel(&mut panel, &map);
        assert!(applied);
        // Top real face must be blurred (no longer pure 0 or 255)
        let top_px = panel.get_pixel(50, 25)[0];
        assert!(top_px > 40 && top_px < 215, "real face should be softened, got {top_px}");
        // T-shirt print below 0.35*H must remain untouched (0 or 255)
        let shirt_px = panel.get_pixel(50, 115)[0];
        assert!(shirt_px == 0 || shirt_px == 255, "shirt print below 35% must stay sharp, got {shirt_px}");
    }

    #[test]
    fn test_resolve_preset_face_hair_and_inverted_mask() {
        let ids = resolve_preset_class_ids(Some("face_hair"), None);
        assert_eq!(ids, vec![CLS_FACE, CLS_HAIR, CLS_GLASSES]);
        let map = make_synthetic_map(40, 40, |x, y| {
            if (10..30).contains(&x) && (5..20).contains(&y) {
                CLS_FACE
            } else {
                CLS_BG
            }
        });
        let (data_url, coverage, is_empty) = build_mask_from_map(&map, &ids, true, 0, 0.0).unwrap();
        assert!(!is_empty);
        assert!(coverage > 0.5, "inverted face mask should cover body/outside, got {coverage}");
        assert!(data_url.starts_with("data:image/png;base64,"));
    }

    #[test]
    fn test_build_mask_from_map_excludes_hair_and_face_after_dilation() {
        let map = make_synthetic_map(60, 60, |_x, y| {
            if y < 20 {
                CLS_HAIR
            } else if y < 28 {
                CLS_FACE
            } else if y < 32 {
                CLS_HAT
            } else if y < 50 {
                CLS_TOP
            } else {
                CLS_BG
            }
        });
        let (data_url, _cov, is_empty) = build_mask_from_map_with_exclusions(
            &map,
            PRESET_CLOTHES_ALL,
            &[CLS_HAIR, CLS_FACE, CLS_HAT, CLS_GLASSES],
            false,
            12,
            0.0,
        )
        .unwrap();
        assert!(!is_empty);
        let b64 = data_url.strip_prefix("data:image/png;base64,").unwrap();
        let bytes = base64::engine::general_purpose::STANDARD.decode(b64).unwrap();
        let img = image::load_from_memory(&bytes).unwrap().to_luma8();
        // Even with grow_px = 12, hair/face/hat pixels must stay strictly 0
        assert_eq!(img.get_pixel(30, 19)[0], 0, "CLS_HAIR must remain excluded after dilation");
        assert_eq!(img.get_pixel(30, 27)[0], 0, "CLS_FACE must remain excluded after dilation");
        assert_eq!(img.get_pixel(30, 31)[0], 0, "CLS_HAT must remain excluded after dilation");
        // Clothes region must still be masked
        assert_eq!(img.get_pixel(30, 40)[0], 255, "CLS_TOP must stay masked");
        // Background below clothes gets dilated into as expected
        assert_eq!(img.get_pixel(30, 52)[0], 255, "adjacent background should be dilated");
    }
}
