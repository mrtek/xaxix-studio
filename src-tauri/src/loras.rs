use std::fs;
use std::path::{Path, PathBuf};
use serde::{Deserialize, Serialize};

pub const SEED_LORAS_REGISTRY_JSON: &str = include_str!("../../resources/loras_registry.example.json");

fn default_base_model() -> String {
    "FLUX.2 klein 9B".to_string()
}

fn default_weight() -> f32 {
    0.8
}

fn default_recommended_range() -> [f32; 2] {
    [0.1, 1.5]
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct LoraRegistryItem {
    pub id: String,
    pub name: String,
    pub category: String, // "image" | "video"
    #[serde(default)]
    pub group: String, // "core" | "enhancer" | "photography" | "style" | "edit_and_sheet" | "slider" | "nsfw" | "motion_and_camera" | "edit_and_ref" | "custom"
    #[serde(default = "default_base_model")]
    pub base_model: String, // "FLUX.2 klein 9B" | "MiniMax H3"
    pub filename: String,
    #[serde(default)]
    pub size_mb: f64,
    #[serde(default)]
    pub always_on: bool,
    #[serde(default)]
    pub nsfw: bool,
    #[serde(default = "default_weight")]
    pub default_weight: f32,
    #[serde(default = "default_recommended_range")]
    pub recommended_range: [f32; 2],
    #[serde(default)]
    pub trigger_words: Vec<String>,
    #[serde(default)]
    pub tags: Vec<String>,
    #[serde(default)]
    pub modes: Vec<String>,
    #[serde(default)]
    pub description: String,
    #[serde(default)]
    pub description_en: Option<String>,
    #[serde(default)]
    pub manual_usage: String,
    #[serde(default, alias = "manual_hint_en")]
    pub manual_usage_en: Option<String>,
    #[serde(default)]
    pub download_url: String,
    #[serde(default)]
    pub model_url: String,
    #[serde(default)]
    pub preview_url: Option<String>,
    #[serde(default)]
    pub is_installed: bool,
    #[serde(default)]
    pub is_custom: bool,
    #[serde(default)]
    pub preview_image: Option<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct LoraRegistry {
    pub schema_version: u32,
    pub updated_at: String,
    pub loras: Vec<LoraRegistryItem>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct LoraRegistryResponse {
    pub loras: Vec<LoraRegistryItem>,
    pub unindexed_files: Vec<String>,
}

pub fn get_registry_path(workspace_path: &str) -> PathBuf {
    Path::new(workspace_path).join("config").join("loras_registry.json")
}

/// Разрешает путь и считывает эталонный реестр LoRA (loras_registry.example.json):
/// 1. Из app.path().resource_dir() (для собранного продакшен-бандла NSIS / portable);
/// 2. Из каталогов рядом с исполняемым файлом;
/// 3. Из локальной папки ресурсов (для режима tauri dev / cargo test);
/// 4. Из встроенного константного среза SEED_LORAS_REGISTRY_JSON (гарантированный fallback).
pub fn resolve_seed_registry_content<R: tauri::Runtime>(app: Option<&tauri::AppHandle<R>>) -> String {
    use tauri::Manager;

    // 1. Попытка через resource_dir из Tauri AppHandle
    if let Some(app) = app {
        if let Ok(res_dir) = app.path().resource_dir() {
            let candidates = [
                res_dir.join("resources").join("loras_registry.example.json"),
                res_dir.join("loras_registry.example.json"),
                res_dir.join("_up_").join("resources").join("loras_registry.example.json"),
            ];
            for path in candidates {
                if path.is_file() {
                    if let Ok(content) = fs::read_to_string(&path) {
                        if !content.trim().is_empty() {
                            return content;
                        }
                    }
                }
            }
        }
    }

    // 2. Попытка относительно директории запущенного exe
    if let Ok(exe_path) = std::env::current_exe() {
        if let Some(exe_dir) = exe_path.parent() {
            let candidates = [
                exe_dir.join("resources").join("loras_registry.example.json"),
                exe_dir.join("loras_registry.example.json"),
                exe_dir.join("..").join("resources").join("loras_registry.example.json"),
            ];
            for path in candidates {
                if path.is_file() {
                    if let Ok(content) = fs::read_to_string(&path) {
                        if !content.trim().is_empty() {
                            return content;
                        }
                    }
                }
            }
        }
    }

    // 3. Попытка из локальной рабочей папки (dev / test runner)
    let dev_candidates = [
        Path::new("resources/loras_registry.example.json").to_path_buf(),
        Path::new("../resources/loras_registry.example.json").to_path_buf(),
        Path::new("../../resources/loras_registry.example.json").to_path_buf(),
    ];
    for path in dev_candidates {
        if path.is_file() {
            if let Ok(content) = fs::read_to_string(&path) {
                if !content.trim().is_empty() {
                    return content;
                }
            }
        }
    }

    // 4. Гарантированный срез из скомпилированного бинарника
    SEED_LORAS_REGISTRY_JSON.to_string()
}

pub fn load_or_seed_registry_with_app<R: tauri::Runtime>(
    workspace_path: &str,
    app: Option<&tauri::AppHandle<R>>,
) -> Result<LoraRegistry, String> {
    let registry_file = get_registry_path(workspace_path);

    if !registry_file.exists() {
        if let Some(parent) = registry_file.parent() {
            let _ = fs::create_dir_all(parent);
        }
        let seed_content = resolve_seed_registry_content(app);
        fs::write(&registry_file, seed_content)
            .map_err(|e| format!("Не удалось инициализировать loras_registry.json: {e}"))?;
    }

    let raw = fs::read_to_string(&registry_file)
        .map_err(|e| format!("Не удалось прочитать loras_registry.json: {e}"))?;

    let mut registry = serde_json::from_str::<LoraRegistry>(raw.trim_start_matches('\u{feff}'))
        .map_err(|e| format!("Ошибка парсинга loras_registry.json: {e}"))?;

    // Миграция с Krea 2 / Moody / P-H3 на единый фото-стек FLUX.2 klein 9B:
    // скрываем/удаляем устаревшие seed-LoRA от Krea 2 (пользовательские is_custom сохраняем).
    let prev_len = registry.loras.len();
    registry.loras.retain(|item| {
        if item.is_custom {
            return true;
        }
        if item.category.eq_ignore_ascii_case("image")
            && (item.id.eq_ignore_ascii_case("moss_blacked_doggystyle")
                || item.filename.eq_ignore_ascii_case("blacked_doggystyle_moss_v1.safetensors"))
        {
            return false;
        }
        if item.category.eq_ignore_ascii_case("image")
            && !item.base_model.to_lowercase().contains("moss")
            && !item.base_model.to_lowercase().contains("qwen")
            && (item.base_model.eq_ignore_ascii_case("Krea 2")
                || item.base_model.eq_ignore_ascii_case("P-H3")
                || item.base_model.eq_ignore_ascii_case("MiniMax H3")
                || item.id.starts_with("mmh3_")
                || item.id.eq_ignore_ascii_case("klein9b_highresolution9b")
                || crate::workflows_image::is_klein9b_excluded_lora(&item.filename))
        {
            return false;
        }
        if item.category.eq_ignore_ascii_case("video")
            && (item.id.eq_ignore_ascii_case("mmh3_turbo_v4_step600")
                || item.id.eq_ignore_ascii_case("mmh3_lightx2v_turbo_8step")
                || item.id.eq_ignore_ascii_case("mmh3_crown_hyperpdmd_ref2va")
                || item.id.eq_ignore_ascii_case("mmh3_nsfw_unlocked")
                || item.id.eq_ignore_ascii_case("mmh3_motion_speed_slider"))
        {
            return false;
        }
        true
    });
    let mut needs_save = registry.loras.len() != prev_len;

    // Умное подключение SNOFS (фото) и MysticXXX (видео): always_on = false, чтобы на SFW-сценах не было 18+ артефактов
    for item in &mut registry.loras {
        if !item.is_custom && item.id.eq_ignore_ascii_case("flux2_klein9b_snofs") {
            if item.always_on {
                item.always_on = false;
                needs_save = true;
            }
            if (item.default_weight - 0.70).abs() > 0.01 {
                item.default_weight = 0.70;
                needs_save = true;
            }
            if item.recommended_range[0] > 0.4 {
                item.recommended_range[0] = 0.4;
                needs_save = true;
            }
        }
        if !item.is_custom && item.id.eq_ignore_ascii_case("mmh3_mystic_xxx_v5") {
            if item.always_on {
                item.always_on = false;
                needs_save = true;
            }
            if !item.group.eq_ignore_ascii_case("nsfw") {
                item.group = "nsfw".to_string();
                needs_save = true;
            }
            if (item.default_weight - 0.55).abs() > 0.01 {
                item.default_weight = 0.55;
                needs_save = true;
            }
        }
    }

    // Автоматическое добавление новых seed-LoRA и синхронизация modes / preview_url / manual_usage
    let seed_raw = resolve_seed_registry_content(app);
    if let Ok(seed_reg) = serde_json::from_str::<LoraRegistry>(seed_raw.trim_start_matches('\u{feff}')) {
        for seed_item in seed_reg.loras {
            if let Some(cur) = registry.loras.iter_mut().find(|cur| {
                cur.id.eq_ignore_ascii_case(&seed_item.id)
                    || cur.filename.eq_ignore_ascii_case(&seed_item.filename)
            }) {
                if !cur.is_custom {
                    if cur.modes != seed_item.modes && !seed_item.modes.is_empty() {
                        cur.modes = seed_item.modes.clone();
                        needs_save = true;
                    }
                    if cur.preview_url != seed_item.preview_url && seed_item.preview_url.is_some() {
                        cur.preview_url = seed_item.preview_url.clone();
                        needs_save = true;
                    }
                    if cur.download_url != seed_item.download_url && !seed_item.download_url.is_empty() {
                        cur.download_url = seed_item.download_url.clone();
                        needs_save = true;
                    }
                    if cur.model_url != seed_item.model_url && !seed_item.model_url.is_empty() {
                        cur.model_url = seed_item.model_url.clone();
                        needs_save = true;
                    }
                    if cur.manual_usage != seed_item.manual_usage && !seed_item.manual_usage.is_empty() {
                        cur.manual_usage = seed_item.manual_usage.clone();
                        needs_save = true;
                    }
                    if seed_item.manual_usage_en.as_deref().map(|s| !s.is_empty()).unwrap_or(false)
                        && cur.manual_usage_en != seed_item.manual_usage_en
                    {
                        cur.manual_usage_en = seed_item.manual_usage_en.clone();
                        needs_save = true;
                    }
                    if cur.description != seed_item.description && !seed_item.description.is_empty() {
                        cur.description = seed_item.description.clone();
                        needs_save = true;
                    }
                    if seed_item.description_en.as_deref().map(|s| !s.is_empty()).unwrap_or(false)
                        && cur.description_en != seed_item.description_en
                    {
                        cur.description_en = seed_item.description_en.clone();
                        needs_save = true;
                    }
                    if cur.base_model != seed_item.base_model && !seed_item.base_model.is_empty() {
                        cur.base_model = seed_item.base_model.clone();
                        needs_save = true;
                    }
                }
            } else {
                registry.loras.push(seed_item);
                needs_save = true;
            }
        }
    }

    if needs_save {
        let _ = save_registry(workspace_path, &registry);
    }

    migrate_root_loras_to_subfolders(workspace_path, &registry);

    Ok(registry)
}

pub fn load_or_seed_registry(workspace_path: &str) -> Result<LoraRegistry, String> {
    load_or_seed_registry_with_app::<tauri::Wry>(workspace_path, None)
}

pub fn lora_category_subfolder(category: &str) -> &'static str {
    if category.eq_ignore_ascii_case("video") {
        "video_loras"
    } else {
        "flux2_loras"
    }
}

pub fn lora_subfolder_for(category: &str, base_model: &str) -> &'static str {
    if category.eq_ignore_ascii_case("video") {
        "video_loras"
    } else if base_model.to_lowercase().contains("qwen") {
        "qwen21_loras"
    } else if base_model.to_lowercase().contains("moss") {
        "moss_loras"
    } else if base_model.to_lowercase().contains("ideogram") {
        "ideogram46_loras"
    } else {
        "flux2_loras"
    }
}

pub fn lora_item_dir(workspace_path: &str, category: &str, lora_filename: &str) -> PathBuf {
    lora_item_dir_for_model(workspace_path, category, "", lora_filename)
}

pub fn lora_item_dir_for_model(
    workspace_path: &str,
    category: &str,
    base_model: &str,
    lora_filename: &str,
) -> PathBuf {
    let stem = Path::new(lora_filename)
        .file_stem()
        .and_then(|s| s.to_str())
        .unwrap_or("lora");
    Path::new(workspace_path)
        .join("loras")
        .join(lora_subfolder_for(category, base_model))
        .join(stem)
}

fn infer_category_and_model_from_filename(filename: &str, registry: &LoraRegistry) -> (String, String) {
    if let Some(item) = registry
        .loras
        .iter()
        .find(|l| l.filename.eq_ignore_ascii_case(filename))
    {
        return (item.category.clone(), item.base_model.clone());
    }
    let low = filename.to_lowercase();
    if low.contains("qwen21")
        || low.contains("qwen2.1")
        || low.contains("qwen2_1")
        || low.contains("qwen_2.1")
        || low.contains("qwen-image-2.1")
        || low.contains("realstockings_qwen")
        || low.contains("thesealpacas")
        || low.contains("nsfw-posture-v3")
    {
        return ("image".to_string(), "Qwen Image 2.1".to_string());
    }
    if low.contains("moss") {
        return ("image".to_string(), "MOSS Image".to_string());
    }
    if low.contains("mmh3")
        || low.contains("minimax")
        || low.starts_with("h3_")
        || low.contains("_h3")
        || low.contains("goldenboy")
        || low.contains("plora_h3")
        || low.contains("sakuga")
        || low.contains("cum_facial")
        || low.contains("deepthroat")
        || low.contains("synthpussy")
        || low.contains("penisv2")
    {
        ("video".to_string(), "MiniMax H3".to_string())
    } else {
        ("image".to_string(), "FLUX.2 klein 9B".to_string())
    }
}

/// Одноразовая мягкая миграция:
/// 1) legacy `loras/images_loras/` -> `loras/flux2_loras/`
/// 2) файлов из корня `loras/` в `loras/{flux2_loras,qwen21_loras,moss_loras,video_loras}/<stem>/`.
pub fn migrate_root_loras_to_subfolders(workspace_path: &str, registry: &LoraRegistry) {
    let loras_dir = Path::new(workspace_path).join("loras");
    if !loras_dir.is_dir() {
        return;
    }

    // Step 1: Soft-migrate legacy `loras/images_loras` -> `loras/flux2_loras`
    let legacy_images_dir = loras_dir.join("images_loras");
    let flux2_dir = loras_dir.join("flux2_loras");
    if legacy_images_dir.is_dir() {
        if !flux2_dir.exists() {
            let _ = fs::rename(&legacy_images_dir, &flux2_dir);
        } else if let Ok(entries) = fs::read_dir(&legacy_images_dir) {
            for entry in entries.flatten() {
                let src = entry.path();
                let dst = flux2_dir.join(entry.file_name());
                if !dst.exists() {
                    let _ = fs::rename(&src, &dst);
                }
            }
            if fs::read_dir(&legacy_images_dir)
                .map(|mut it| it.next().is_none())
                .unwrap_or(false)
            {
                let _ = fs::remove_dir(&legacy_images_dir);
            }
        }
    }
    let Ok(entries) = fs::read_dir(&loras_dir) else {
        return;
    };
    let root_files: Vec<PathBuf> = entries
        .flatten()
        .map(|e| e.path())
        .filter(|p| p.is_file())
        .collect();

    for path in &root_files {
        let is_safetensors = path
            .extension()
            .and_then(|e| e.to_str())
            .map(|e| e.eq_ignore_ascii_case("safetensors"))
            .unwrap_or(false);
        if !is_safetensors {
            continue;
        }
        let Some(fname) = path.file_name().and_then(|s| s.to_str()) else {
            continue;
        };
        let Some(stem) = path.file_stem().and_then(|s| s.to_str()) else {
            continue;
        };
        let (cat, base_model) = infer_category_and_model_from_filename(fname, registry);
        let target_dir = lora_item_dir_for_model(workspace_path, &cat, &base_model, fname);
        if fs::create_dir_all(&target_dir).is_err() {
            continue;
        }
        let target_file = target_dir.join(fname);
        if !target_file.exists() {
            let _ = fs::rename(path, &target_file);
        }
        let stem_low = stem.to_lowercase();
        for p in &root_files {
            if p == path {
                continue;
            }
            let Some(p_name) = p.file_name().and_then(|s| s.to_str()) else {
                continue;
            };
            let p_low = p_name.to_lowercase();
            let is_preview_for_stem = p_low.starts_with(&format!("{stem_low}.preview."))
                || matches!(
                    p_low.strip_prefix(&format!("{stem_low}.")),
                    Some("png" | "jpg" | "jpeg" | "webp" | "mp4" | "webm")
                );
            if is_preview_for_stem {
                let target_prev = target_dir.join(p_name);
                if !target_prev.exists() {
                    let _ = fs::rename(p, &target_prev);
                }
            }
        }
    }
}

/// Разрешает относительный путь к LoRA внутри `loras/` для ComfyUI (с учётом подпапок `images_loras/<stem>/` и `video_loras/<stem>/`).
pub fn resolve_lora_comfy_path(workspace_path: &str, filename_or_rel: &str) -> String {
    let loras_dir = Path::new(workspace_path).join("loras");
    let bare_name = Path::new(filename_or_rel)
        .file_name()
        .and_then(|s| s.to_str())
        .unwrap_or(filename_or_rel);
    let stem = Path::new(bare_name)
        .file_stem()
        .and_then(|s| s.to_str())
        .unwrap_or("");

    let direct_candidates = [
        PathBuf::from("flux2_loras").join(stem).join(bare_name),
        PathBuf::from("images_loras").join(stem).join(bare_name),
        PathBuf::from("moss_loras").join(stem).join(bare_name),
        PathBuf::from("qwen21_loras").join(stem).join(bare_name),
        PathBuf::from("ideogram46_loras").join(stem).join(bare_name),
        PathBuf::from("video_loras").join("CodecOPSD-H3-Ref2VA").join(bare_name),
        PathBuf::from("video_loras").join("Pika-H3-Flex-Turbo").join(bare_name),
        PathBuf::from("video_loras").join("Open-H3-Regenerate-2K").join(bare_name),
        PathBuf::from("video_loras").join(stem).join(bare_name),
        PathBuf::from("system_adonis").join(bare_name),
        PathBuf::from(bare_name),
    ];
    for rel in direct_candidates {
        if loras_dir.join(&rel).is_file() {
            return rel.to_string_lossy().to_string();
        }
    }
    if let Ok(all_rels) = scan_loras_folder(workspace_path) {
        if let Some(found) = all_rels.into_iter().find(|rel| {
            Path::new(rel)
                .file_name()
                .and_then(|s| s.to_str())
                .map(|n| n.eq_ignore_ascii_case(bare_name))
                .unwrap_or(false)
        }) {
            return found.replace('/', std::path::MAIN_SEPARATOR_STR);
        }
    }
    filename_or_rel.to_string()
}

/// Проходит по готовому ComfyUI-графу и подставляет точные относительные пути для LoRA внутри `loras/`.
pub fn resolve_workflow_lora_paths(workspace_path: &str, graph: &mut serde_json::Value) {
    let Some(nodes) = graph.as_object_mut() else {
        return;
    };
    for node in nodes.values_mut() {
        let Some(inputs) = node.get_mut("inputs").and_then(|v| v.as_object_mut()) else {
            continue;
        };
        if let Some(lora_name) = inputs.get("lora_name").and_then(|v| v.as_str()) {
            let resolved = resolve_lora_comfy_path(workspace_path, lora_name);
            inputs.insert("lora_name".to_string(), serde_json::Value::String(resolved));
        }
        for val in inputs.values_mut() {
            if let Some(slot) = val.as_object_mut() {
                if let Some(lora_name) = slot.get("lora").and_then(|v| v.as_str()) {
                    let resolved = resolve_lora_comfy_path(workspace_path, lora_name);
                    slot.insert("lora".to_string(), serde_json::Value::String(resolved));
                }
            }
        }
    }
}

/// Returns `true` if `bare` is a system LoRA managed automatically by `downloader.rs`
/// and should NOT appear in the "Найдено N новых файлов" unregistered banner.
pub fn is_system_lora_filename(bare: &str) -> bool {
    bare.eq_ignore_ascii_case(crate::workflows_image::QWEN21_TURBO_8STEP_LORA)
        || bare.eq_ignore_ascii_case(crate::workflows_image::MOSS_EDIT_LORA)
        || bare.eq_ignore_ascii_case(crate::workflows_image::ADONIS_BASE_LOKR)
        || bare.eq_ignore_ascii_case(crate::workflows_image::ADONIS_POST_LOKR)
        || bare.eq_ignore_ascii_case(crate::workflows_image::ADONIS_REFINE_LOKR)
        || bare.eq_ignore_ascii_case(crate::workflows_image::IDEOGRAM46_OUTPAINT_LORA)
        || bare.eq_ignore_ascii_case(crate::workflows_video::CODECOPSD_REF2VA_LORA)
        || bare.eq_ignore_ascii_case(crate::workflows_video::PIKA_FLEX_TURBO_8STEP_HD_LORA)
        || bare.eq_ignore_ascii_case(crate::workflows_video::REGENERATE_2K_LORA)
        || bare.eq_ignore_ascii_case(crate::downloader::CHARSWAP_LORA_FILENAME)
        || bare.eq_ignore_ascii_case(crate::downloader::PIH3_ADAPTER_2STEP_DWD)
        || bare.eq_ignore_ascii_case(crate::downloader::PIH3_ADAPTER_4STEP_DWD)
        || bare.eq_ignore_ascii_case(crate::downloader::PIH3_ADAPTER_2STEP_LITE)
        || bare.eq_ignore_ascii_case(crate::downloader::PIH3_ADAPTER_4STEP_LITE)
}

pub fn get_loras_registry_with_status_app<R: tauri::Runtime>(
    workspace_path: &str,
    app: Option<&tauri::AppHandle<R>>,
) -> Result<LoraRegistryResponse, String> {
    let mut registry = load_or_seed_registry_with_app(workspace_path, app)?;
    let disk_files = scan_loras_folder(workspace_path)?;
    let loras_dir = Path::new(workspace_path).join("loras");

    let mut known_filenames = std::collections::HashSet::new();

    for item in &mut registry.loras {
        known_filenames.insert(item.filename.to_lowercase());
        item.is_installed = disk_files.iter().any(|rel| {
            Path::new(rel)
                .file_name()
                .and_then(|s| s.to_str())
                .map(|n| n.eq_ignore_ascii_case(&item.filename))
                .unwrap_or(false)
        });
        item.preview_image = find_lora_preview_path(&loras_dir, &item.filename);
    }

    let mut unindexed_files = Vec::new();
    for rel in &disk_files {
        let bare = Path::new(rel)
            .file_name()
            .and_then(|s| s.to_str())
            .unwrap_or(rel.as_str());
        let is_system_lora = is_system_lora_filename(bare);
        if !is_system_lora && !known_filenames.contains(&bare.to_lowercase()) {
            unindexed_files.push(bare.to_string());
        }
    }

    Ok(LoraRegistryResponse {
        loras: registry.loras,
        unindexed_files,
    })
}

fn find_preview_in_dir(dir: &Path, stem_low: &str) -> Option<String> {
    if !dir.is_dir() {
        return None;
    }
    let candidates = [
        format!("{stem_low}.preview.mp4"),
        format!("{stem_low}.preview.webm"),
        format!("{stem_low}.preview.png"),
        format!("{stem_low}.preview.jpg"),
        format!("{stem_low}.preview.jpeg"),
        format!("{stem_low}.preview.webp"),
        format!("{stem_low}.mp4"),
        format!("{stem_low}.webm"),
        format!("{stem_low}.png"),
        format!("{stem_low}.jpg"),
        format!("{stem_low}.jpeg"),
        format!("{stem_low}.webp"),
    ];
    let entries: Vec<(String, PathBuf)> = fs::read_dir(dir)
        .ok()?
        .flatten()
        .filter_map(|e| {
            let p = e.path();
            if p.is_file() {
                let name = p.file_name()?.to_str()?.to_lowercase();
                Some((name, p))
            } else {
                None
            }
        })
        .collect();

    for candidate in &candidates {
        if let Some((_, full_path)) = entries.iter().find(|(name, _)| name == candidate) {
            return Some(full_path.to_string_lossy().to_string());
        }
    }
    None
}

pub fn find_lora_preview_path(loras_dir: &Path, lora_filename: &str) -> Option<String> {
    if !loras_dir.exists() {
        return None;
    }
    let stem = Path::new(lora_filename)
        .file_stem()
        .and_then(|s| s.to_str())?;
    let stem_low = stem.to_lowercase();

    for search_dir in [
        loras_dir.join("flux2_loras").join(stem),
        loras_dir.join("images_loras").join(stem),
        loras_dir.join("moss_loras").join(stem),
        loras_dir.join("qwen21_loras").join(stem),
        loras_dir.join("ideogram46_loras").join(stem),
        loras_dir.join("video_loras").join(stem),
        loras_dir.to_path_buf(),
    ] {
        if let Some(found) = find_preview_in_dir(&search_dir, &stem_low) {
            return Some(found);
        }
    }
    None
}

pub fn save_lora_preview_file(
    workspace_path: &str,
    lora_filename: &str,
    source_image_path: &str,
) -> Result<String, String> {
    if lora_filename.contains("..") || lora_filename.contains('/') || lora_filename.contains('\\') {
        return Err("Некорректное имя файла LoRA.".to_string());
    }
    let src = Path::new(source_image_path);
    if !src.is_file() {
        return Err(format!("Файл изображения не найден: {source_image_path}"));
    }
    let ext = src
        .extension()
        .and_then(|e| e.to_str())
        .map(|e| e.to_lowercase())
        .filter(|e| matches!(e.as_str(), "png" | "jpg" | "jpeg" | "webp" | "mp4" | "webm"))
        .ok_or_else(|| "Поддерживаются только PNG, JPG, JPEG, WEBP, MP4 или WEBM.".to_string())?;

    let loras_dir = Path::new(workspace_path).join("loras");
    let stem = Path::new(lora_filename)
        .file_stem()
        .and_then(|s| s.to_str())
        .ok_or_else(|| "Некорректное имя файла LoRA.".to_string())?;

    let (cat, base_model) = load_or_seed_registry(workspace_path)
        .ok()
        .and_then(|r| {
            r.loras
                .into_iter()
                .find(|l| l.filename.eq_ignore_ascii_case(lora_filename))
                .map(|l| (l.category, l.base_model))
        })
        .unwrap_or_else(|| ("image".to_string(), String::new()));

    let dest_dir = if loras_dir.join("flux2_loras").join(stem).is_dir() {
        loras_dir.join("flux2_loras").join(stem)
    } else if loras_dir.join("images_loras").join(stem).is_dir() {
        loras_dir.join("images_loras").join(stem)
    } else if loras_dir.join("moss_loras").join(stem).is_dir() {
        loras_dir.join("moss_loras").join(stem)
    } else if loras_dir.join("qwen21_loras").join(stem).is_dir() {
        loras_dir.join("qwen21_loras").join(stem)
    } else if loras_dir.join("ideogram46_loras").join(stem).is_dir() {
        loras_dir.join("ideogram46_loras").join(stem)
    } else if loras_dir.join("video_loras").join(stem).is_dir() {
        loras_dir.join("video_loras").join(stem)
    } else {
        lora_item_dir_for_model(workspace_path, &cat, &base_model, lora_filename)
    };
    fs::create_dir_all(&dest_dir).map_err(|e| format!("Не удалось создать папку для превью: {e}"))?;

    for dir in [&dest_dir, &loras_dir] {
        for old_ext in ["png", "jpg", "jpeg", "webp", "mp4", "webm"] {
            let p1 = dir.join(format!("{stem}.preview.{old_ext}"));
            if p1.exists() {
                let _ = fs::remove_file(&p1);
            }
        }
    }

    let dest = dest_dir.join(format!("{stem}.preview.{ext}"));
    fs::copy(src, &dest).map_err(|e| format!("Ошибка копирования превью: {e}"))?;
    Ok(dest.to_string_lossy().to_string())
}

pub fn save_registry(workspace_path: &str, registry: &LoraRegistry) -> Result<(), String> {
    let registry_file = get_registry_path(workspace_path);
    if let Some(parent) = registry_file.parent() {
        let _ = fs::create_dir_all(parent);
    }
    let data = serde_json::to_string_pretty(registry)
        .map_err(|e| format!("Ошибка сериализации реестра LoRA: {e}"))?;
    fs::write(&registry_file, data)
        .map_err(|e| format!("Ошибка записи loras_registry.json: {e}"))
}

fn collect_safetensors_recursive(base: &Path, dir: &Path, out: &mut Vec<String>) {
    let Ok(entries) = fs::read_dir(dir) else {
        return;
    };
    for entry in entries.flatten() {
        let path = entry.path();
        if path.is_dir() {
            collect_safetensors_recursive(base, &path, out);
        } else if path.is_file() {
            let is_st = path
                .extension()
                .and_then(|e| e.to_str())
                .map(|e| e.eq_ignore_ascii_case("safetensors"))
                .unwrap_or(false);
            if is_st {
                if let Ok(rel) = path.strip_prefix(base) {
                    out.push(rel.to_string_lossy().replace('\\', "/"));
                }
            }
        }
    }
}

pub fn scan_loras_folder(workspace_path: &str) -> Result<Vec<String>, String> {
    let loras_dir = Path::new(workspace_path).join("loras");
    if !loras_dir.exists() {
        let _ = fs::create_dir_all(&loras_dir);
        return Ok(Vec::new());
    }

    let mut found = Vec::new();
    collect_safetensors_recursive(&loras_dir, &loras_dir, &mut found);
    found.sort();
    Ok(found)
}

pub fn get_loras_registry_with_status(workspace_path: &str) -> Result<LoraRegistryResponse, String> {
    get_loras_registry_with_status_app::<tauri::Wry>(workspace_path, None)
}

pub fn save_or_update_lora_card(workspace_path: &str, mut item: LoraRegistryItem) -> Result<(), String> {
    let mut registry = load_or_seed_registry(workspace_path)?;

    if item.id.trim().is_empty() {
        item.id = sanitize_id(&item.name);
    }

    let existing_idx = registry
        .loras
        .iter()
        .position(|l| l.id == item.id || l.filename.eq_ignore_ascii_case(&item.filename));

    if let Some(idx) = existing_idx {
        registry.loras[idx] = item;
    } else {
        registry.loras.push(item);
    }

    registry.updated_at = crate::downloader::chrono_now_string();
    save_registry(workspace_path, &registry)
}

pub fn delete_lora_file(workspace_path: &str, filename: &str) -> Result<(), String> {
    let safe_filename = Path::new(filename)
        .file_name()
        .and_then(|s| s.to_str())
        .ok_or_else(|| "Недопустимое имя файла LoRA".to_string())?;

    if safe_filename != filename || filename.contains("..") || filename.contains('/') || filename.contains('\\') {
        return Err("Попытка недопустимого доступа к пути файла (Directory Traversal)".to_string());
    }

    let loras_dir = Path::new(workspace_path).join("loras");
    let stem = Path::new(safe_filename)
        .file_stem()
        .and_then(|s| s.to_str())
        .unwrap_or("");

    let candidate_dirs = [
        loras_dir.join("flux2_loras").join(stem),
        loras_dir.join("images_loras").join(stem),
        loras_dir.join("moss_loras").join(stem),
        loras_dir.join("qwen21_loras").join(stem),
        loras_dir.join("ideogram46_loras").join(stem),
        loras_dir.join("video_loras").join(stem),
        loras_dir.clone(),
    ];

    for dir in &candidate_dirs {
        let file_path = dir.join(safe_filename);
        if file_path.exists() {
            fs::remove_file(&file_path)
                .map_err(|e| format!("Не удалось удалить файл LoRA {}: {e}", file_path.display()))?;
        }
        if !stem.is_empty() {
            for ext in ["png", "jpg", "jpeg", "webp", "mp4", "webm"] {
                let p1 = dir.join(format!("{stem}.preview.{ext}"));
                if p1.exists() {
                    let _ = fs::remove_file(&p1);
                }
            }
        }
        if dir != &loras_dir && dir.is_dir() {
            let _ = fs::remove_dir(dir);
        }
    }

    Ok(())
}

fn sanitize_id(name: &str) -> String {
    let mut res = String::new();
    for c in name.chars() {
        if c.is_alphanumeric() {
            res.push(c.to_ascii_lowercase());
        } else if c == ' ' || c == '-' || c == '_' {
            res.push('_');
        }
    }
    if res.is_empty() {
        res = format!("lora_{}", std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).unwrap_or_default().as_secs());
    }
    res
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_embedded_seed_registry_parsing() {
        let registry: LoraRegistry = serde_json::from_str(SEED_LORAS_REGISTRY_JSON)
            .expect("Embedded loras_registry.example.json must be valid JSON");

        assert_eq!(registry.schema_version, 1);
        assert_eq!(registry.loras.len(), 148, "Registry should contain 148 pre-registered LoRAs (35 FLUX.2 klein 9B + 30 MOSS Image + 19 Qwen Image 2.1 + 7 Ideogram 4.6 Dev + 57 MiniMax H3)");
        let qwen21_count = registry
            .loras
            .iter()
            .filter(|l| l.base_model.eq_ignore_ascii_case("Qwen Image 2.1"))
            .count();
        assert_eq!(qwen21_count, 19, "Registry should contain 19 Qwen Image 2.1 LoRAs");

        let always_on_count = registry.loras.iter().filter(|l| l.always_on).count();
        assert_eq!(always_on_count, 1, "There must be 1 always_on video LoRA (MMH3-RealismSlider-V1; MysticXXX is smart-NSFW only)");

        // Verify base LoRA IDs & SNOFS/MysticXXX smart defaults
        let base_ids: Vec<&str> = registry.loras.iter().filter(|l| l.always_on).map(|l| l.id.as_str()).collect();
        assert!(!base_ids.contains(&"flux2_klein9b_snofs"));
        assert!(!base_ids.contains(&"mmh3_turbo_v4_step600"));
        assert!(!base_ids.contains(&"mmh3_mystic_xxx_v5"));
        assert!(base_ids.contains(&"mmh3_realism_slider_v1"));
        let mystic = registry.loras.iter().find(|l| l.id == "mmh3_mystic_xxx_v5").expect("MysticXXX must be in registry");
        assert!(!mystic.always_on);
        assert!((mystic.default_weight - 0.55).abs() < 0.01);
        let unlocked = registry.loras.iter().find(|l| l.id == "mmh3_unlocked_v32b").expect("Unlocked V3.2 LoRA must be in registry");
        assert!(!unlocked.always_on);
        let snofs = registry.loras.iter().find(|l| l.id == "flux2_klein9b_snofs").expect("SNOFS must be in registry");
        assert!(!snofs.always_on);
        assert!((snofs.default_weight - 0.70).abs() < 0.01);
    }

    #[test]
    fn test_seed_and_scan_loras_registry() {
        let temp_dir = std::env::temp_dir().join(format!("xaxix_lora_test_{}", std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).unwrap().subsec_nanos()));
        let ws_str = temp_dir.to_str().unwrap();
        let loras_dir = temp_dir.join("loras");
        fs::create_dir_all(&loras_dir).unwrap();

        // 1. Initial seeding
        let reg_res = get_loras_registry_with_status(ws_str);
        assert!(reg_res.is_ok());
        let reg = reg_res.unwrap();
        assert_eq!(reg.loras.len(), 148);
        assert_eq!(reg.unindexed_files.len(), 0);

        // 2. Add an installed registered LoRA file and an unindexed custom LoRA file (tests migration from root into images_loras/<stem>/)
        fs::write(loras_dir.join("klein_snofs_v1_4.safetensors"), b"MOCK_LORA").unwrap();
        fs::write(loras_dir.join("my_custom_character.safetensors"), b"MOCK_CUSTOM").unwrap();

        let scanned = get_loras_registry_with_status(ws_str).unwrap();
        let snofs = scanned.loras.iter().find(|l| l.id == "flux2_klein9b_snofs").unwrap();
        assert!(
            snofs.is_installed,
            "Installed file should mark item as installed (filename={}, disk={:?})",
            snofs.filename,
            scan_loras_folder(ws_str)
        );
        assert!(loras_dir.join("flux2_loras").join("klein_snofs_v1_4").join("klein_snofs_v1_4.safetensors").is_file());
        let resolved_snofs = resolve_lora_comfy_path(ws_str, "klein_snofs_v1_4.safetensors");
        assert!(resolved_snofs.contains("flux2_loras") && resolved_snofs.ends_with("klein_snofs_v1_4.safetensors"));

        assert_eq!(scanned.unindexed_files.len(), 1);
        assert_eq!(scanned.unindexed_files[0], "my_custom_character.safetensors");

        // 3. Register custom LoRA card
        let custom_card = LoraRegistryItem {
            id: "my_custom_character".to_string(),
            name: "My Custom Character".to_string(),
            category: "image".to_string(),
            group: "custom".to_string(),
            base_model: "FLUX.2 klein 9B".to_string(),
            filename: "my_custom_character.safetensors".to_string(),
            size_mb: 150.0,
            always_on: false,
            nsfw: true,
            default_weight: 0.85,
            recommended_range: [0.2, 1.2],
            trigger_words: vec!["custom_char".to_string()],
            tags: vec!["custom".to_string(), "character".to_string()],
            modes: vec!["txt2img".to_string(), "ref2img".to_string()],
            description: "Custom user character".to_string(),
            description_en: None,
            manual_usage: "".to_string(),
            manual_usage_en: None,
            download_url: "".to_string(),
            model_url: "".to_string(),
            preview_url: None,
            is_installed: true,
            is_custom: true,
            preview_image: None,
        };
        assert!(save_or_update_lora_card(ws_str, custom_card).is_ok());

        // 3b. Preview discovery and save (including mp4 support)
        let dummy_img = temp_dir.join("sample_preview.mp4");
        fs::write(&dummy_img, b"FAKE_MP4").unwrap();
        let saved_preview = save_lora_preview_file(
            ws_str,
            "my_custom_character.safetensors",
            dummy_img.to_str().unwrap(),
        )
        .unwrap();
        assert!(Path::new(&saved_preview).exists());
        assert!(saved_preview.contains("flux2_loras") && saved_preview.ends_with(".preview.mp4"));
        let with_preview = get_loras_registry_with_status(ws_str).unwrap();
        let custom_found = with_preview
            .loras
            .iter()
            .find(|l| l.filename == "my_custom_character.safetensors")
            .unwrap();
        assert_eq!(custom_found.preview_image.as_deref(), Some(saved_preview.as_str()));

        let reg_file = temp_dir.join("config").join("loras_registry.json");
        let reg_content: LoraRegistry = serde_json::from_str(&fs::read_to_string(&reg_file).unwrap()).unwrap();
        assert!(
            reg_content.updated_at.contains('T') && reg_content.updated_at.ends_with('Z'),
            "Timestamp must be ISO 8601 UTC format, got: {}",
            reg_content.updated_at
        );

        let rescanned = get_loras_registry_with_status(ws_str).unwrap();
        assert_eq!(rescanned.loras.len(), 149);
        assert_eq!(rescanned.unindexed_files.len(), 0);

        // 3c. Qwen 2.1 LoRA subfolder migration & path resolution
        fs::write(loras_dir.join("lenovo_qwen21.safetensors"), b"MOCK_QWEN21").unwrap();
        let qwen_scanned = get_loras_registry_with_status(ws_str).unwrap();
        let qwen_item = qwen_scanned
            .loras
            .iter()
            .find(|l| l.id == "qwen21_lenovo_ultrareal")
            .expect("qwen21_lenovo_ultrareal must be in registry");
        assert!(qwen_item.is_installed);
        assert!(loras_dir
            .join("qwen21_loras")
            .join("lenovo_qwen21")
            .join("lenovo_qwen21.safetensors")
            .is_file());
        let resolved_qwen = resolve_lora_comfy_path(ws_str, "lenovo_qwen21.safetensors");
        assert!(resolved_qwen.contains("qwen21_loras") && resolved_qwen.ends_with("lenovo_qwen21.safetensors"));

        // 4. Test delete and path traversal protection
        assert!(delete_lora_file(ws_str, "../secret.txt").is_err());
        assert!(delete_lora_file(ws_str, "C:\\Windows\\System32\\calc.exe").is_err());

        assert!(delete_lora_file(ws_str, "my_custom_character.safetensors").is_ok());
        assert!(!loras_dir.join("flux2_loras").join("my_custom_character").exists());

        let _ = fs::remove_dir_all(&temp_dir);
    }

    #[test]
    fn test_system_lora_ignore_list_and_ideogram46_user_discovery() {
        assert!(is_system_lora_filename("h3_character_swap_v1.5.safetensors"));
        assert!(is_system_lora_filename("pi_h3_1_5_2step_dwd_adapter_int8_convrot.safetensors"));
        assert!(is_system_lora_filename("pi_h3_1_5_4step_dwd_adapter_int8_convrot.safetensors"));
        assert!(is_system_lora_filename("pi_h3_1_5_2step_adapter.safetensors"));
        assert!(is_system_lora_filename("pi_h3_1_5_4step_adapter.safetensors"));
        assert!(is_system_lora_filename("ideogram-4.6-dev-outpaint.safetensors"));
        assert!(is_system_lora_filename("IDEOGRAM-4.6-DEV-OUTPAINT.SAFETENSORS"));
        assert!(!is_system_lora_filename("my_ideogram_sketch.safetensors"));

        let temp_dir = std::env::temp_dir().join(format!(
            "xaxix_test_loras_sys_{}",
            uuid::Uuid::new_v4()
        ));
        let ideo_dir = temp_dir.join("loras").join("ideogram46_loras");
        let vid_dir = temp_dir.join("loras").join("video_loras");
        fs::create_dir_all(&ideo_dir).unwrap();
        fs::create_dir_all(&vid_dir).unwrap();
        fs::write(ideo_dir.join("ideogram-4.6-dev-outpaint.safetensors"), b"SYS").unwrap();
        fs::write(vid_dir.join("h3_character_swap_v1.5.safetensors"), b"SYS").unwrap();
        fs::write(vid_dir.join("pi_h3_1_5_2step_dwd_adapter_int8_convrot.safetensors"), b"SYS").unwrap();
        fs::write(ideo_dir.join("my_ideogram_sketch.safetensors"), b"USER").unwrap();

        let resp = get_loras_registry_with_status(temp_dir.to_str().unwrap()).unwrap();
        assert!(resp.unindexed_files.contains(&"my_ideogram_sketch.safetensors".to_string()));
        assert!(!resp.unindexed_files.contains(&"ideogram-4.6-dev-outpaint.safetensors".to_string()));
        assert!(!resp.unindexed_files.contains(&"h3_character_swap_v1.5.safetensors".to_string()));
        assert!(!resp.unindexed_files.contains(&"pi_h3_1_5_2step_dwd_adapter_int8_convrot.safetensors".to_string()));

        let _ = fs::remove_dir_all(&temp_dir);
    }

    #[test]
    fn test_ideogram46_curated_catalog_six_cards() {
        let reg: LoraRegistry =
            serde_json::from_str(SEED_LORAS_REGISTRY_JSON.trim_start_matches('\u{feff}'))
                .expect("seed registry must parse");
        let expected = [
            ("ideogram46_restore_4mp", "ID4.6_Up_lora.safetensors", false),
            ("ideogram46_real_skin_texture", "ID46dev_NB3_000001400.safetensors", false),
            ("ideogram46_distill_3steps_turbo", "ideogram46_3steps_edmd_ladd_rank_64_lora_comfyui.safetensors", false),
            ("ideogram46_raw_amateur_snapshot", "ideogram46_AV_aprc_irl_r32_7500_000008500.safetensors", false),
            ("ideogram46_friendly_sketch", "FriendlySketch_Ideogram4.6.safetensors", false),
            ("ideogram46_albe_v3", "ALBE_v3_3.safetensors", true),
        ];
        for (id, fname, nsfw) in expected {
            let item = reg
                .loras
                .iter()
                .find(|l| l.id == id)
                .unwrap_or_else(|| panic!("missing curated ideogram46 LoRA: {id}"));
            assert_eq!(item.filename, fname);
            assert_eq!(item.nsfw, nsfw);
            assert_eq!(item.category, "image");
            assert_eq!(lora_subfolder_for(&item.category, &item.base_model), "ideogram46_loras");
            assert!(!item.download_url.is_empty(), "empty download_url for {id}");
        }
    }

    #[test]
    fn test_lora_bilingual_fields_backward_compat_deserialization() {
        let old_json = r#"{
            "id": "legacy_lora",
            "name": "Legacy LoRA",
            "category": "image",
            "filename": "legacy.safetensors",
            "description": "Русское описание",
            "manual_usage": "Ручная подсказка"
        }"#;
        let item: LoraRegistryItem = serde_json::from_str(old_json).expect("legacy JSON must parse");
        assert_eq!(item.description, "Русское описание");
        assert_eq!(item.manual_usage, "Ручная подсказка");
        assert!(item.description_en.is_none());
        assert!(item.manual_usage_en.is_none());

        // Also accept manual_hint_en alias
        let alias_json = r#"{
            "id": "alias_lora",
            "name": "Alias LoRA",
            "category": "image",
            "filename": "alias.safetensors",
            "description_en": "English desc",
            "manual_hint_en": "English manual hint"
        }"#;
        let alias_item: LoraRegistryItem =
            serde_json::from_str(alias_json).expect("alias JSON must parse");
        assert_eq!(alias_item.description_en.as_deref(), Some("English desc"));
        assert_eq!(alias_item.manual_usage_en.as_deref(), Some("English manual hint"));
    }

    #[test]
    fn test_lora_seed_backfills_english_descriptions_preserving_custom() {
        let temp_dir = std::env::temp_dir().join(format!(
            "xaxix_test_loras_i18n_{}",
            uuid::Uuid::new_v4()
        ));
        let cfg_dir = temp_dir.join("config");
        fs::create_dir_all(&cfg_dir).unwrap();

        let seed_reg: LoraRegistry =
            serde_json::from_str(SEED_LORAS_REGISTRY_JSON.trim_start_matches('\u{feff}'))
                .expect("seed registry must parse");
        let mut seed_sample = seed_reg
            .loras
            .iter()
            .find(|l| l.id == "ideogram46_restore_4mp")
            .expect("ideogram46_restore_4mp must exist")
            .clone();
        // Simulate an older user registry missing description_en & manual_usage_en
        seed_sample.description_en = None;
        seed_sample.manual_usage_en = None;

        let mut custom = seed_sample.clone();
        custom.id = "my_custom_lora".to_string();
        custom.filename = "my_custom_lora.safetensors".to_string();
        custom.is_custom = true;
        custom.description = "Моё описание".to_string();
        custom.description_en = Some("My custom English".to_string());

        let old_user_reg = LoraRegistry {
            schema_version: 1,
            updated_at: "2026-01-01T00:00:00Z".to_string(),
            loras: vec![seed_sample, custom],
        };
        fs::write(
            cfg_dir.join("loras_registry.json"),
            serde_json::to_string_pretty(&old_user_reg).unwrap(),
        )
        .unwrap();

        let loaded = load_or_seed_registry(temp_dir.to_str().unwrap()).expect("must load & backfill");
        let restored = loaded
            .loras
            .iter()
            .find(|l| l.id == "ideogram46_restore_4mp")
            .expect("seed lora present");
        assert!(
            restored.description_en.as_deref().map(|s| !s.is_empty()).unwrap_or(false),
            "description_en must be backfilled from seed"
        );
        let kept_custom = loaded
            .loras
            .iter()
            .find(|l| l.id == "my_custom_lora")
            .expect("custom lora preserved");
        assert_eq!(kept_custom.description, "Моё описание");
        assert_eq!(kept_custom.description_en.as_deref(), Some("My custom English"));

        let _ = fs::remove_dir_all(&temp_dir);
    }
}
