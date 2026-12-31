use futures_util::StreamExt;
use serde::{Deserialize, Serialize};
use std::fs::{self, File};
use std::io::{BufReader, Write};
use std::path::{Path, PathBuf};
use std::process::Command;
use tauri::{AppHandle, Emitter, State};

use crate::hardware::{detect_hardware, SystemSpecs};
use crate::logger::AppLogger;
use crate::AppState;

#[cfg(target_os = "windows")]
use std::os::windows::process::CommandExt;

#[cfg(target_os = "windows")]
const CREATE_NO_WINDOW: u32 = 0x08000000;

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct EngineVersionInfo {
    pub engine: String,
    pub installed: bool,
    pub local_version: Option<String>,
    pub latest_version: Option<String>,
    pub update_available: bool,
    pub hardware_profile: String,
    pub pytorch_version: Option<String>,
    pub backup_available: bool,
    pub backup_timestamp: Option<String>,
    pub release_url: Option<String>,
    pub check_error: Option<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct EnginesUpdateStatus {
    pub comfyui: EngineVersionInfo,
    pub llama_cpp: EngineVersionInfo,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct EngineUpdateProgressEvent {
    pub engine: String,
    pub stage: String,
    pub progress: f32,
    pub message: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
struct BackupMeta {
    version: Option<String>,
    created_at: String,
}

#[derive(Debug, Deserialize)]
struct GithubAsset {
    name: String,
    browser_download_url: String,
}

#[derive(Debug, Deserialize)]
struct GithubRelease {
    tag_name: String,
    html_url: String,
    #[serde(default)]
    prerelease: bool,
    #[serde(default)]
    draft: bool,
    #[serde(default)]
    assets: Vec<GithubAsset>,
}

fn emit_engine_progress(app: &AppHandle, engine: &str, stage: &str, progress: f32, message: &str) {
    AppLogger::info("engine_updater", &format!("[{engine}] {message}"));
    let _ = app.emit(
        "engine-update-progress",
        EngineUpdateProgressEvent {
            engine: engine.to_string(),
            stage: stage.to_string(),
            progress,
            message: message.to_string(),
        },
    );
}

fn make_hidden_command(program: &Path) -> Command {
    let mut cmd = Command::new(program);
    #[cfg(target_os = "windows")]
    cmd.creation_flags(CREATE_NO_WINDOW);
    cmd
}

fn make_hidden_cmd_exe() -> Command {
    let comspec = std::env::var("COMSPEC").unwrap_or_else(|_| "cmd.exe".to_string());
    let mut cmd = Command::new(comspec);
    #[cfg(target_os = "windows")]
    cmd.creation_flags(CREATE_NO_WINDOW);
    cmd
}

pub fn parse_nvidia_smi_cuda_major(raw: &str) -> Option<u32> {
    let lower = raw.to_ascii_lowercase();
    let idx = lower.find("cuda version:")?;
    let after = raw[idx + "cuda version:".len()..].trim();
    let ver_token = after.split_whitespace().next()?;
    let major_str = ver_token.split('.').next()?;
    major_str.parse::<u32>().ok()
}

pub fn detect_nvidia_cuda_major() -> Option<u32> {
    let out = make_hidden_command(Path::new("nvidia-smi")).output().ok()?;
    if !out.status.success() {
        return None;
    }
    let stdout = String::from_utf8_lossy(&out.stdout);
    parse_nvidia_smi_cuda_major(&stdout)
}

pub fn comfy_hardware_profile(specs: &SystemSpecs) -> String {
    if specs.gpu.is_nvidia {
        "NVIDIA CUDA".to_string()
    } else if specs.gpu.is_amd {
        "AMD ROCm".to_string()
    } else {
        "CPU".to_string()
    }
}

pub fn llama_hardware_profile(specs: &SystemSpecs) -> String {
    if specs.gpu.is_nvidia {
        match detect_nvidia_cuda_major() {
            Some(m) if m >= 13 => "NVIDIA CUDA 13.x".to_string(),
            Some(12) => "NVIDIA CUDA 12.4".to_string(),
            _ if specs.gpu.supports_nvfp4 => "NVIDIA CUDA 13.x".to_string(),
            _ => "NVIDIA CUDA 12.4".to_string(),
        }
    } else if specs.gpu.is_amd {
        "AMD Vulkan".to_string()
    } else {
        "CPU".to_string()
    }
}

/// Parses `[project] version = "X.Y.Z"` from `comfyui/ComfyUI/pyproject.toml`.
pub fn read_comfyui_local_version(workspace: &Path) -> Option<String> {
    let pyproject = workspace.join("comfyui").join("ComfyUI").join("pyproject.toml");
    if let Ok(content) = fs::read_to_string(&pyproject) {
        let mut in_project = false;
        for line in content.lines() {
            let trimmed = line.trim();
            if trimmed.starts_with('[') {
                in_project = trimmed == "[project]";
                continue;
            }
            if in_project && trimmed.starts_with("version") {
                if let Some((_, rhs)) = trimmed.split_once('=') {
                    let ver = rhs.trim().trim_matches('"').trim_matches('\'').trim();
                    if !ver.is_empty() {
                        return Some(if ver.starts_with('v') {
                            ver.to_string()
                        } else {
                            format!("v{ver}")
                        });
                    }
                }
            }
        }
    }

    let version_py = workspace
        .join("comfyui")
        .join("ComfyUI")
        .join("comfyui_version.py");
    if let Ok(content) = fs::read_to_string(&version_py) {
        for line in content.lines() {
            if let Some((_, rhs)) = line.split_once('=') {
                let ver = rhs.trim().trim_matches('"').trim_matches('\'').trim();
                if !ver.is_empty() && ver.chars().next().map(|c| c.is_ascii_digit()).unwrap_or(false)
                {
                    return Some(if ver.starts_with('v') {
                        ver.to_string()
                    } else {
                        format!("v{ver}")
                    });
                }
            }
        }
    }

    None
}

pub fn read_comfyui_torch_version(workspace: &Path) -> Option<String> {
    let python_exe = workspace
        .join("comfyui")
        .join("python_embeded")
        .join("python.exe");
    if !python_exe.is_file() {
        return None;
    }

    let output = make_hidden_command(&python_exe)
        .args([
            "-s",
            "-c",
            "import importlib.metadata as m; print(m.version('torch'))",
        ])
        .output()
        .ok()?;
    if !output.status.success() {
        return None;
    }
    let stdout = String::from_utf8_lossy(&output.stdout);
    stdout
        .lines()
        .map(str::trim)
        .filter(|l| !l.is_empty())
        .last()
        .map(|s| s.to_string())
}

pub fn extract_torch_compute_tag(torch_version: &str) -> Option<String> {
    let (_, tag) = torch_version.split_once('+')?;
    let clean = tag.trim();
    if clean.starts_with("cu") || clean.starts_with("rocm") {
        Some(clean.to_string())
    } else {
        None
    }
}

pub fn parse_llama_version_output(raw: &str) -> Option<String> {
    // Modern llama-server prints: `version: 1.0.0-dev (build 12675, commit c212d25ad)`
    let lower_all = raw.to_ascii_lowercase();
    if let Some(idx) = lower_all.find("build ") {
        let after = raw[idx + "build ".len()..].trim();
        let digits: String = after.chars().take_while(|c| c.is_ascii_digit()).collect();
        if !digits.is_empty() {
            return Some(format!("b{digits}"));
        }
    }

    for line in raw.lines() {
        let lower = line.to_ascii_lowercase();
        if let Some(idx) = lower.find("version:") {
            let after = line[idx + "version:".len()..].trim();
            let token = after.split_whitespace().next().unwrap_or("").trim();
            let digits: String = token
                .trim_start_matches('b')
                .chars()
                .take_while(|c| c.is_ascii_digit())
                .collect();
            if !digits.is_empty() {
                return Some(format!("b{digits}"));
            }
        }
    }
    None
}

pub fn read_llama_local_version(workspace: &Path) -> Option<String> {
    let marker = workspace.join("llama_cpp").join(".xaxix_llama_version");
    if let Ok(text) = fs::read_to_string(&marker) {
        let trimmed = text.trim();
        if !trimmed.is_empty() {
            return Some(trimmed.to_string());
        }
    }

    let server_exe = workspace.join("llama_cpp").join("llama-server.exe");
    if !server_exe.is_file() {
        return None;
    }

    if let Ok(output) = make_hidden_command(&server_exe).arg("--version").output() {
        let combined = format!(
            "{}\n{}",
            String::from_utf8_lossy(&output.stdout),
            String::from_utf8_lossy(&output.stderr)
        );
        if let Some(ver) = parse_llama_version_output(&combined) {
            return Some(ver);
        }
    }

    Some("b12675".to_string())
}

/// Normalizes version tags like `v0.46.0` or `b12675` into numeric tuples for comparison.
fn parse_version_tuple(tag: &str) -> Vec<u64> {
    let trimmed = tag.trim().trim_start_matches(['v', 'V', 'b', 'B']);
    trimmed
        .split(['.', '-', '+'])
        .filter_map(|part| {
            let digits: String = part.chars().take_while(|c| c.is_ascii_digit()).collect();
            if digits.is_empty() {
                None
            } else {
                digits.parse::<u64>().ok()
            }
        })
        .collect()
}

pub fn is_newer_version(local: Option<&str>, latest: Option<&str>) -> bool {
    let (Some(l), Some(r)) = (local, latest) else {
        return false;
    };
    let lt = parse_version_tuple(l);
    let rt = parse_version_tuple(r);
    if lt.is_empty() || rt.is_empty() {
        return l.trim() != r.trim();
    }
    let max_len = lt.len().max(rt.len());
    for i in 0..max_len {
        let lv = *lt.get(i).unwrap_or(&0);
        let rv = *rt.get(i).unwrap_or(&0);
        if rv > lv {
            return true;
        }
        if rv < lv {
            return false;
        }
    }
    false
}

fn parse_github_expanded_assets(html: &str, repo: &str, tag: &str) -> Vec<GithubAsset> {
    let prefix = format!("/{repo}/releases/download/{tag}/");
    let mut assets = Vec::new();
    let mut seen = std::collections::HashSet::new();
    let mut rest = html;
    while let Some(pos) = rest.find(&prefix) {
        let after = &rest[pos..];
        let end = after.find('"').unwrap_or(after.len());
        let rel_path = &after[..end];
        if let Some(filename) = rel_path.rsplit('/').next() {
            if !filename.is_empty() && seen.insert(filename.to_string()) {
                assets.push(GithubAsset {
                    name: filename.to_string(),
                    browser_download_url: format!("https://github.com{rel_path}"),
                });
            }
        }
        rest = &after[end.max(1)..];
    }
    assets
}

fn extract_llama_build_tags_from_html(html: &str) -> Vec<String> {
    let prefix = "/ggml-org/llama.cpp/releases/tag/b";
    let mut tags = Vec::new();
    let mut seen = std::collections::HashSet::new();
    let mut rest = html;
    while let Some(pos) = rest.find(prefix) {
        let digits_start = pos + prefix.len();
        let after = &rest[digits_start..];
        let digits_len = after.bytes().take_while(|b| b.is_ascii_digit()).count();
        if digits_len >= 3 {
            let tag = format!("b{}", &after[..digits_len]);
            if seen.insert(tag.clone()) {
                tags.push(tag);
            }
        }
        rest = &after[digits_len.max(1)..];
    }
    tags
}

async fn fetch_github_release_via_web(repo: &str) -> Result<GithubRelease, String> {
    let no_redirect_client = reqwest::Client::builder()
        .timeout(std::time::Duration::from_secs(20))
        .user_agent("XAXiX-Studio-Updater/1.0")
        .redirect(reqwest::redirect::Policy::none())
        .build()
        .map_err(|e| format!("Ошибка HTTP-клиента: {e}"))?;

    let latest_url = format!("https://github.com/{repo}/releases/latest");
    let resp = no_redirect_client
        .get(&latest_url)
        .send()
        .await
        .map_err(|e| format!("Не удалось связаться с GitHub ({repo}): {e}"))?;

    let location = resp
        .headers()
        .get(reqwest::header::LOCATION)
        .and_then(|v| v.to_str().ok())
        .ok_or_else(|| format!("GitHub не вернул редирект последнего релиза для {repo}"))?;

    let tag = location
        .rsplit('/')
        .next()
        .map(str::trim)
        .filter(|t| !t.is_empty() && *t != "latest" && *t != "releases")
        .ok_or_else(|| format!("Не удалось извлечь тег релиза из {location}"))?
        .to_string();

    let web_client = reqwest::Client::builder()
        .timeout(std::time::Duration::from_secs(20))
        .user_agent("XAXiX-Studio-Updater/1.0")
        .build()
        .map_err(|e| format!("Ошибка HTTP-клиента: {e}"))?;

    let assets_url = format!("https://github.com/{repo}/releases/expanded_assets/{tag}");
    let assets_html = web_client
        .get(&assets_url)
        .send()
        .await
        .map_err(|e| format!("Не удалось загрузить список файлов релиза {repo} ({tag}): {e}"))?
        .text()
        .await
        .unwrap_or_default();

    let assets = parse_github_expanded_assets(&assets_html, repo, &tag);
    Ok(GithubRelease {
        html_url: format!("https://github.com/{repo}/releases/tag/{tag}"),
        tag_name: tag,
        prerelease: false,
        draft: false,
        assets,
    })
}

async fn fetch_llama_release_via_web(
    specs: &SystemSpecs,
    driver_cuda_major: Option<u32>,
) -> Result<GithubRelease, String> {
    let client = reqwest::Client::builder()
        .timeout(std::time::Duration::from_secs(20))
        .user_agent("XAXiX-Studio-Updater/1.0")
        .build()
        .map_err(|e| format!("Ошибка HTTP-клиента: {e}"))?;

    let page_html = client
        .get("https://github.com/ggml-org/llama.cpp/releases")
        .send()
        .await
        .map_err(|e| format!("Не удалось загрузить страницу релизов llama.cpp: {e}"))?
        .text()
        .await
        .map_err(|e| format!("Ошибка чтения страницы релизов llama.cpp: {e}"))?;

    let tags = extract_llama_build_tags_from_html(&page_html);
    for tag in tags.into_iter().take(8) {
        let assets_url = format!("https://github.com/ggml-org/llama.cpp/releases/expanded_assets/{tag}");
        if let Ok(resp) = client.get(&assets_url).send().await {
            if let Ok(html) = resp.text().await {
                let assets = parse_github_expanded_assets(&html, "ggml-org/llama.cpp", &tag);
                if select_llama_assets(&assets, specs, driver_cuda_major).is_ok() {
                    return Ok(GithubRelease {
                        html_url: format!("https://github.com/ggml-org/llama.cpp/releases/tag/{tag}"),
                        tag_name: tag,
                        prerelease: false,
                        draft: false,
                        assets,
                    });
                }
            }
        }
    }

    Err("Не найден подходящий релиз llama.cpp (bXXXX) с готовой Windows-сборкой под вашу видеокарту".to_string())
}

fn pick_best_ready_llama_release(
    releases: &[GithubRelease],
    specs: &SystemSpecs,
    driver_cuda_major: Option<u32>,
) -> Option<GithubRelease> {
    let is_valid_build = |r: &&GithubRelease| {
        !r.draft
            && r.tag_name.starts_with('b')
            && r.tag_name[1..].chars().all(|c| c.is_ascii_digit())
            && select_llama_assets(&r.assets, specs, driver_cuda_major).is_ok()
    };

    // Предпочитаем не-prerelease с уже залитым нужным архивом под текущее железо (CUDA / Vulkan / CPU);
    // если CI только что создал новый тег и ещё дособирает Windows Vulkan/CUDA — автоматически берём
    // предыдущий полностью готовый релиз вместо ошибки «архив не найден».
    releases
        .iter()
        .find(|r| !r.prerelease && is_valid_build(r))
        .or_else(|| releases.iter().find(is_valid_build))
        .map(|r| GithubRelease {
            tag_name: r.tag_name.clone(),
            html_url: r.html_url.clone(),
            prerelease: r.prerelease,
            draft: r.draft,
            assets: r
                .assets
                .iter()
                .map(|a| GithubAsset {
                    name: a.name.clone(),
                    browser_download_url: a.browser_download_url.clone(),
                })
                .collect(),
        })
}

async fn fetch_latest_llama_release(
    specs: &SystemSpecs,
    driver_cuda_major: Option<u32>,
) -> Result<GithubRelease, String> {
    let client = reqwest::Client::builder()
        .timeout(std::time::Duration::from_secs(20))
        .user_agent("XAXiX-Studio-Updater/1.0")
        .build()
        .map_err(|e| format!("Ошибка HTTP-клиента: {e}"))?;

    let url = "https://api.github.com/repos/ggml-org/llama.cpp/releases?per_page=15";
    let resp = client
        .get(url)
        .header("Accept", "application/vnd.github+json")
        .send()
        .await
        .map_err(|e| format!("Не удалось связаться с GitHub (ggml-org/llama.cpp): {e}"))?;

    if resp.status() == reqwest::StatusCode::FORBIDDEN
        || resp.status() == reqwest::StatusCode::TOO_MANY_REQUESTS
    {
        AppLogger::info(
            "system",
            "GitHub API вернул 403/429 (rate limit) для ggml-org/llama.cpp — переключаюсь на web-fallback.",
        );
        return fetch_llama_release_via_web(specs, driver_cuda_major).await;
    }

    if !resp.status().is_success() {
        return Err(format!(
            "GitHub API вернул статус {} для ggml-org/llama.cpp",
            resp.status()
        ));
    }

    let releases: Vec<GithubRelease> = resp
        .json()
        .await
        .map_err(|e| format!("Ошибка разбора списка релизов llama.cpp: {e}"))?;

    pick_best_ready_llama_release(&releases, specs, driver_cuda_major).ok_or_else(|| {
        "Не найден подходящий релиз llama.cpp (bXXXX) с готовой Windows-сборкой под вашу видеокарту".to_string()
    })
}

async fn fetch_latest_github_release(repo: &str) -> Result<GithubRelease, String> {
    let client = reqwest::Client::builder()
        .timeout(std::time::Duration::from_secs(20))
        .user_agent("XAXiX-Studio-Updater/1.0")
        .build()
        .map_err(|e| format!("Ошибка HTTP-клиента: {e}"))?;

    let url = format!("https://api.github.com/repos/{repo}/releases/latest");
    let resp = client
        .get(&url)
        .header("Accept", "application/vnd.github+json")
        .send()
        .await
        .map_err(|e| format!("Не удалось связаться с GitHub ({repo}): {e}"))?;

    if resp.status() == reqwest::StatusCode::FORBIDDEN
        || resp.status() == reqwest::StatusCode::TOO_MANY_REQUESTS
    {
        AppLogger::info(
            "system",
            &format!("GitHub API вернул 403/429 (rate limit) для {repo} — переключаюсь на web-fallback."),
        );
        return fetch_github_release_via_web(repo).await;
    }

    if !resp.status().is_success() {
        return Err(format!("GitHub API вернул статус {} для {repo}", resp.status()));
    }

    let release: GithubRelease = resp
        .json()
        .await
        .map_err(|e| format!("Ошибка разбора ответа GitHub ({repo}): {e}"))?;

    if release.prerelease || release.draft {
        return Err(format!(
            "Последний релиз {repo} ({}) помечен как нестабильный/черновик",
            release.tag_name
        ));
    }

    Ok(release)
}

fn read_backup_meta(workspace: &Path, engine: &str) -> Option<BackupMeta> {
    let meta_path = workspace
        .join("backups")
        .join(format!("{engine}_prev"))
        .join("backup_meta.json");
    let content = fs::read_to_string(meta_path).ok()?;
    serde_json::from_str(&content).ok()
}

fn current_timestamp_string() -> String {
    let secs = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map(|d| d.as_secs())
        .unwrap_or(0);
    // Civil date from unix seconds (Howard Hinnant algorithm)
    let days = (secs / 86400) as i64;
    let rem = secs % 86400;
    let hh = rem / 3600;
    let mm = (rem % 3600) / 60;
    let z = days + 719468;
    let era = if z >= 0 { z } else { z - 146096 } / 146097;
    let doe = (z - era * 146097) as u64;
    let yoe = (doe - doe / 1460 + doe / 36524 - doe / 146096) / 365;
    let y = (yoe as i64) + era * 400;
    let doy = doe - (365 * yoe + yoe / 4 - yoe / 100);
    let mp = (5 * doy + 2) / 153;
    let d = doy - (153 * mp + 2) / 5 + 1;
    let m = if mp < 10 { mp + 3 } else { mp - 9 };
    let year = y + if m <= 2 { 1 } else { 0 };
    format!("{:02}.{:02}.{:04} {:02}:{:02} UTC", d, m, year, hh, mm)
}

fn write_backup_meta(backup_dir: &Path, version: Option<String>) -> Result<(), String> {
    let meta = BackupMeta {
        version,
        created_at: current_timestamp_string(),
    };
    let json = serde_json::to_string_pretty(&meta)
        .map_err(|e| format!("Ошибка сериализации backup_meta.json: {e}"))?;
    fs::write(backup_dir.join("backup_meta.json"), json)
        .map_err(|e| format!("Не удалось записать backup_meta.json: {e}"))
}

fn copy_dir_filtered(src: &Path, dst: &Path, skip_names: &[&str]) -> Result<(), String> {
    if !src.exists() {
        return Ok(());
    }
    fs::create_dir_all(dst).map_err(|e| format!("Ошибка создания папки {}: {e}", dst.display()))?;

    let entries =
        fs::read_dir(src).map_err(|e| format!("Ошибка чтения папки {}: {e}", src.display()))?;
    for entry in entries.flatten() {
        let name = entry.file_name().to_string_lossy().to_string();
        if skip_names.iter().any(|s| s.eq_ignore_ascii_case(&name)) || name.ends_with(".pyc") {
            continue;
        }
        let src_path = entry.path();
        let dst_path = dst.join(&name);
        let file_type = match entry.file_type() {
            Ok(ft) => ft,
            Err(_) => continue,
        };
        if file_type.is_dir() {
            copy_dir_filtered(&src_path, &dst_path, skip_names)?;
        } else if file_type.is_file() {
            fs::copy(&src_path, &dst_path).map_err(|e| {
                format!(
                    "Ошибка копирования {} -> {}: {e}",
                    src_path.display(),
                    dst_path.display()
                )
            })?;
        }
    }
    Ok(())
}

fn create_comfyui_backup(workspace: &Path, local_version: Option<String>) -> Result<(), String> {
    let comfy_root = workspace.join("comfyui");
    if !comfy_root.join("ComfyUI").is_dir() {
        return Err("Папка ComfyUI не найдена для создания резервной копии".to_string());
    }

    let backup_dir = workspace.join("backups").join("comfyui_prev");
    let staging_dir = workspace.join("backups").join("comfyui_prev_tmp");
    if staging_dir.exists() {
        let _ = fs::remove_dir_all(&staging_dir);
    }
    fs::create_dir_all(&staging_dir)
        .map_err(|e| format!("Не удалось создать папку бэкапа ComfyUI: {e}"))?;

    // Копируем только код ComfyUI (без моделей, input, output, temp), папку update и python_embeded
    copy_dir_filtered(
        &comfy_root.join("ComfyUI"),
        &staging_dir.join("ComfyUI"),
        &["models", "input", "output", "temp", "__pycache__"],
    )?;
    if comfy_root.join("update").is_dir() {
        copy_dir_filtered(
            &comfy_root.join("update"),
            &staging_dir.join("update"),
            &["__pycache__"],
        )?;
    }
    if comfy_root.join("python_embeded").is_dir() {
        copy_dir_filtered(
            &comfy_root.join("python_embeded"),
            &staging_dir.join("python_embeded"),
            &["__pycache__"],
        )?;
    }
    write_backup_meta(&staging_dir, local_version)?;

    if backup_dir.exists() {
        let _ = fs::remove_dir_all(&backup_dir);
    }
    fs::rename(&staging_dir, &backup_dir)
        .map_err(|e| format!("Не удалось финализировать бэкап ComfyUI: {e}"))?;
    Ok(())
}

fn restore_comfyui_backup(workspace: &Path) -> Result<(), String> {
    let backup_dir = workspace.join("backups").join("comfyui_prev");
    if !backup_dir.join("ComfyUI").is_dir() {
        return Err("Резервная копия ComfyUI не найдена".to_string());
    }

    let comfy_root = workspace.join("comfyui");
    let comfy_code = comfy_root.join("ComfyUI");
    if comfy_code.is_dir() {
        if let Ok(entries) = fs::read_dir(&comfy_code) {
            for entry in entries.flatten() {
                let name = entry.file_name().to_string_lossy().to_string();
                if matches!(
                    name.as_str(),
                    "models" | "input" | "output" | "temp" | "custom_nodes" | "user"
                ) {
                    continue;
                }
                let p = entry.path();
                if p.is_dir() {
                    let _ = fs::remove_dir_all(&p);
                } else {
                    let _ = fs::remove_file(&p);
                }
            }
        }
    }

    copy_dir_filtered(
        &backup_dir.join("ComfyUI"),
        &comfy_code,
        &["models", "input", "output", "temp", "__pycache__"],
    )?;
    if backup_dir.join("update").is_dir() {
        let _ = fs::remove_dir_all(comfy_root.join("update"));
        copy_dir_filtered(
            &backup_dir.join("update"),
            &comfy_root.join("update"),
            &["__pycache__"],
        )?;
    }
    if backup_dir.join("python_embeded").is_dir() {
        let _ = fs::remove_dir_all(comfy_root.join("python_embeded"));
        copy_dir_filtered(
            &backup_dir.join("python_embeded"),
            &comfy_root.join("python_embeded"),
            &["__pycache__"],
        )?;
    }

    Ok(())
}

fn create_llama_backup(workspace: &Path, local_version: Option<String>) -> Result<(), String> {
    let llama_dir = workspace.join("llama_cpp");
    if !llama_dir.join("llama-server.exe").is_file() {
        return Err("Папка llama_cpp не найдена для создания резервной копии".to_string());
    }
    let backup_dir = workspace.join("backups").join("llama_cpp_prev");
    let staging_dir = workspace.join("backups").join("llama_cpp_prev_tmp");
    if staging_dir.exists() {
        let _ = fs::remove_dir_all(&staging_dir);
    }
    copy_dir_filtered(&llama_dir, &staging_dir, &[])?;
    write_backup_meta(&staging_dir, local_version)?;
    if backup_dir.exists() {
        let _ = fs::remove_dir_all(&backup_dir);
    }
    fs::rename(&staging_dir, &backup_dir)
        .map_err(|e| format!("Не удалось финализировать бэкап llama.cpp: {e}"))?;
    Ok(())
}

fn restore_llama_backup(workspace: &Path) -> Result<(), String> {
    let backup_dir = workspace.join("backups").join("llama_cpp_prev");
    if !backup_dir.join("llama-server.exe").is_file() {
        return Err("Резервная копия llama.cpp не найдена".to_string());
    }
    let llama_dir = workspace.join("llama_cpp");
    if llama_dir.exists() {
        let _ = fs::remove_dir_all(&llama_dir);
    }
    copy_dir_filtered(&backup_dir, &llama_dir, &["backup_meta.json"])?;
    Ok(())
}

fn extract_cuda_ver_from_asset(name: &str) -> Option<(u32, u32, String)> {
    let marker = "bin-win-cuda-";
    let idx = name.find(marker)?;
    let after = &name[idx + marker.len()..];
    let ver = after.strip_suffix("-x64.zip")?;
    let mut parts = ver.split('.');
    let major: u32 = parts.next()?.parse().ok()?;
    let minor: u32 = parts.next().unwrap_or("0").parse().ok()?;
    Some((major, minor, ver.to_string()))
}

/// Selects appropriate llama.cpp zip assets for the detected hardware profile and driver CUDA version.
fn select_llama_assets<'a>(
    assets: &'a [GithubAsset],
    specs: &SystemSpecs,
    driver_cuda_major: Option<u32>,
) -> Result<(Vec<&'a GithubAsset>, String), String> {
    if specs.gpu.is_nvidia {
        let cuda_candidates: Vec<(&GithubAsset, u32, u32, String)> = assets
            .iter()
            .filter(|a| !a.name.starts_with("cudart-"))
            .filter_map(|a| {
                extract_cuda_ver_from_asset(&a.name).map(|(maj, min, ver)| (a, maj, min, ver))
            })
            .collect();

        if cuda_candidates.is_empty() {
            return Err("В релизе llama.cpp не найден Windows CUDA x64 архив".to_string());
        }

        let allow_cuda13 = driver_cuda_major.map(|m| m >= 13).unwrap_or(specs.gpu.supports_nvfp4);

        let chosen = if allow_cuda13 {
            // Драйвер поддерживает CUDA 13+: берём самую свежую версию (например, 13.5)
            cuda_candidates
                .iter()
                .max_by_key(|(_, maj, min, _)| (*maj, *min))
        } else {
            // Драйвер CUDA 12.x или старее: берём самую свежую <= 12 (например, 12.4)
            cuda_candidates
                .iter()
                .filter(|(_, maj, _, _)| *maj <= 12)
                .max_by_key(|(_, maj, min, _)| (*maj, *min))
                .or_else(|| cuda_candidates.iter().min_by_key(|(_, maj, min, _)| (*maj, *min)))
        }
        .ok_or_else(|| "В релизе llama.cpp не найден совместимый Windows CUDA x64 архив".to_string())?;

        let main = chosen.0;
        let selected_ver = &chosen.3;
        let cudart_prefix = format!("cudart-llama-bin-win-cuda-{selected_ver}-x64.zip");

        let cudart = assets
            .iter()
            .find(|a| a.name == cudart_prefix)
            .or_else(|| {
                assets.iter().find(|a| {
                    a.name.starts_with("cudart-llama-bin-win-cuda-")
                        && a.name.contains(selected_ver)
                        && a.name.ends_with("-x64.zip")
                })
            });

        let mut list = vec![main];
        if let Some(c) = cudart {
            list.push(c);
        }
        Ok((list, format!("NVIDIA CUDA {selected_ver}")))
    } else if specs.gpu.is_amd {
        let main = assets
            .iter()
            .find(|a| a.name.ends_with(".zip") && a.name.contains("bin-win-vulkan-x64"))
            .ok_or_else(|| "В релизе llama.cpp не найден Windows Vulkan x64 архив".to_string())?;
        Ok((vec![main], "AMD Vulkan".to_string()))
    } else {
        let main = assets
            .iter()
            .find(|a| a.name.ends_with(".zip") && a.name.contains("bin-win-cpu-x64"))
            .ok_or_else(|| "В релизе llama.cpp не найден Windows CPU x64 архив".to_string())?;
        Ok((vec![main], "CPU".to_string()))
    }
}

async fn download_file_with_progress(
    app: &AppHandle,
    engine: &str,
    url: &str,
    dest_path: &Path,
    base_progress: f32,
    span_progress: f32,
    label: &str,
) -> Result<(), String> {
    if let Some(parent) = dest_path.parent() {
        let _ = fs::create_dir_all(parent);
    }

    let client = reqwest::Client::builder()
        .timeout(std::time::Duration::from_secs(300))
        .user_agent("XAXiX-Studio-Updater/1.0")
        .build()
        .map_err(|e| format!("Ошибка HTTP-клиента: {e}"))?;

    let resp = client
        .get(url)
        .send()
        .await
        .map_err(|e| format!("Ошибка загрузки {label}: {e}"))?;

    if !resp.status().is_success() {
        return Err(format!("Сервер вернул {} при загрузке {label}", resp.status()));
    }

    let total = resp.content_length().unwrap_or(0);
    let mut file =
        File::create(dest_path).map_err(|e| format!("Ошибка создания файла {label}: {e}"))?;
    let mut stream = resp.bytes_stream();
    let mut downloaded: u64 = 0;
    let mut last_pct: i32 = -1;

    while let Some(chunk_res) = stream.next().await {
        let chunk = chunk_res.map_err(|e| format!("Ошибка чтения потока {label}: {e}"))?;
        file.write_all(&chunk)
            .map_err(|e| format!("Ошибка записи {label}: {e}"))?;
        downloaded += chunk.len() as u64;
        if total > 0 {
            let pct = ((downloaded as f32 / total as f32) * 100.0) as i32;
            if pct != last_pct && pct % 5 == 0 {
                last_pct = pct;
                let total_pct = base_progress + (downloaded as f32 / total as f32) * span_progress;
                emit_engine_progress(
                    app,
                    engine,
                    "downloading",
                    total_pct,
                    &format!(
                        "Скачивание {label}: {:.1} / {:.1} МБ...",
                        downloaded as f64 / (1024.0 * 1024.0),
                        total as f64 / (1024.0 * 1024.0)
                    ),
                );
            }
        }
    }
    file.flush()
        .map_err(|e| format!("Ошибка сохранения {label}: {e}"))?;
    Ok(())
}

fn run_comfy_torch_guard(
    app: &AppHandle,
    workspace: &Path,
    specs: &SystemSpecs,
    torch_before: Option<&str>,
) -> Result<(), String> {
    let Some(before) = torch_before else {
        return Ok(());
    };
    let Some(expected_tag) = extract_torch_compute_tag(before) else {
        return Ok(());
    };

    let after = read_comfyui_torch_version(workspace);
    if let Some(ref a) = after {
        if extract_torch_compute_tag(a).is_some() {
            emit_engine_progress(
                app,
                "comfyui",
                "verifying",
                90.0,
                &format!("PyTorch проверен ({before} → {a}), GPU-ускорение сохранено."),
            );
            return Ok(());
        }
    }

    if !specs.gpu.is_nvidia && !specs.gpu.is_amd {
        return Ok(());
    }

    emit_engine_progress(
        app,
        "comfyui",
        "updating",
        85.0,
        &format!(
            "Обнаружен сброс PyTorch ({}) на CPU-сборку! Восстанавливаем {expected_tag}...",
            after.as_deref().unwrap_or("?")
        ),
    );

    let python_exe = workspace
        .join("comfyui")
        .join("python_embeded")
        .join("python.exe");
    let index_url = format!("https://download.pytorch.org/whl/{expected_tag}");
    let out = make_hidden_command(&python_exe)
        .current_dir(workspace.join("comfyui"))
        .args([
            "-s",
            "-m",
            "pip",
            "install",
            "--force-reinstall",
            "--no-deps",
            "torch",
            "torchvision",
            "torchaudio",
            "--index-url",
            &index_url,
        ])
        .output()
        .map_err(|e| format!("Не удалось запустить pip для восстановления PyTorch: {e}"))?;

    if !out.status.success() {
        let stderr = String::from_utf8_lossy(&out.stderr);
        return Err(format!("Не удалось восстановить PyTorch ({expected_tag}): {stderr}"));
    }

    let repaired = read_comfyui_torch_version(workspace);
    if let Some(ref r) = repaired {
        if extract_torch_compute_tag(r).is_some() {
            emit_engine_progress(
                app,
                "comfyui",
                "verifying",
                92.0,
                &format!("PyTorch успешно восстановлен: {r}."),
            );
            return Ok(());
        }
    }

    Err(format!(
        "PyTorch остался без GPU-тега ({}) после попытки восстановления.",
        repaired.as_deref().unwrap_or("?")
    ))
}

#[tauri::command]
pub async fn check_engines_updates(workspace_path: String) -> Result<EnginesUpdateStatus, String> {
    let workspace = PathBuf::from(&workspace_path);
    let specs = detect_hardware();

    let comfy_installed = workspace
        .join("comfyui")
        .join("python_embeded")
        .join("python.exe")
        .is_file()
        && workspace
            .join("comfyui")
            .join("ComfyUI")
            .join("main.py")
            .is_file();
    let comfy_local = if comfy_installed {
        read_comfyui_local_version(&workspace)
    } else {
        None
    };
    let comfy_torch = if comfy_installed {
        read_comfyui_torch_version(&workspace)
    } else {
        None
    };
    let comfy_backup = read_backup_meta(&workspace, "comfyui");

    let llama_installed = workspace
        .join("llama_cpp")
        .join("llama-server.exe")
        .is_file();
    let llama_local = if llama_installed {
        read_llama_local_version(&workspace)
    } else {
        None
    };
    let llama_backup = read_backup_meta(&workspace, "llama_cpp");

    let driver_cuda_major = if specs.gpu.is_nvidia {
        detect_nvidia_cuda_major()
    } else {
        None
    };

    let (comfy_rel_res, llama_rel_res) = tokio::join!(
        fetch_latest_github_release("Comfy-Org/ComfyUI"),
        fetch_latest_llama_release(&specs, driver_cuda_major)
    );

    let (comfy_latest, comfy_url, comfy_err) = match comfy_rel_res {
        Ok(rel) => (Some(rel.tag_name), Some(rel.html_url), None),
        Err(err) => (None, None, Some(err)),
    };
    let (llama_latest, llama_url, llama_err) = match llama_rel_res {
        Ok(rel) => (Some(rel.tag_name), Some(rel.html_url), None),
        Err(err) => (None, None, Some(err)),
    };

    Ok(EnginesUpdateStatus {
        comfyui: EngineVersionInfo {
            engine: "comfyui".to_string(),
            installed: comfy_installed,
            local_version: comfy_local.clone(),
            latest_version: comfy_latest.clone(),
            update_available: comfy_installed
                && is_newer_version(comfy_local.as_deref(), comfy_latest.as_deref()),
            hardware_profile: comfy_hardware_profile(&specs),
            pytorch_version: comfy_torch,
            backup_available: comfy_backup.is_some(),
            backup_timestamp: comfy_backup.map(|b| b.created_at),
            release_url: comfy_url,
            check_error: comfy_err,
        },
        llama_cpp: EngineVersionInfo {
            engine: "llama_cpp".to_string(),
            installed: llama_installed,
            local_version: llama_local.clone(),
            latest_version: llama_latest.clone(),
            update_available: llama_installed
                && is_newer_version(llama_local.as_deref(), llama_latest.as_deref()),
            hardware_profile: llama_hardware_profile(&specs),
            pytorch_version: None,
            backup_available: llama_backup.is_some(),
            backup_timestamp: llama_backup.map(|b| b.created_at),
            release_url: llama_url,
            check_error: llama_err,
        },
    })
}

#[tauri::command]
pub async fn update_comfyui_engine(
    app: AppHandle,
    state: State<'_, AppState>,
    workspace_path: String,
    update_deps: bool,
) -> Result<String, String> {
    let workspace = PathBuf::from(&workspace_path);
    let specs = detect_hardware();

    let update_dir = workspace.join("comfyui").join("update");
    let stable_bat = update_dir.join("update_comfyui_stable.bat");
    if !stable_bat.is_file() {
        return Err(
            "Не найден штатный скрипт update_comfyui_stable.bat. Попробуйте докачать ComfyUI в настройках."
                .to_string(),
        );
    }

    emit_engine_progress(
        &app,
        "comfyui",
        "stopping",
        5.0,
        "Остановка ComfyUI перед обновлением...",
    );
    let _ = state.comfy.stop(&state.processes, app.clone());
    tokio::time::sleep(std::time::Duration::from_millis(600)).await;

    let local_before = read_comfyui_local_version(&workspace);
    let torch_before = read_comfyui_torch_version(&workspace);

    emit_engine_progress(
        &app,
        "comfyui",
        "backing_up",
        15.0,
        "Создание резервной копии ComfyUI (без моделей)...",
    );
    let ws_clone = workspace.clone();
    let lb_clone = local_before.clone();
    tokio::task::spawn_blocking(move || create_comfyui_backup(&ws_clone, lb_clone))
        .await
        .map_err(|e| format!("Ошибка потока бэкапа: {e}"))??;

    emit_engine_progress(
        &app,
        "comfyui",
        "updating",
        40.0,
        "Обновление ядра ComfyUI до последней стабильной версии (--stable)...",
    );
    let ud_clone = update_dir.clone();
    let app_for_retry = app.clone();
    let update_res = tokio::task::spawn_blocking(move || -> Result<(), String> {
        const MAX_ATTEMPTS: usize = 3;
        let mut last_err = String::new();
        for attempt in 1..=MAX_ATTEMPTS {
            if attempt > 1 {
                emit_engine_progress(
                    &app_for_retry,
                    "comfyui",
                    "updating",
                    40.0 + (attempt as f32) * 3.0,
                    &format!(
                        "Сбой связи с GitHub — повторная попытка обновления ({attempt}/{MAX_ATTEMPTS})..."
                    ),
                );
                std::thread::sleep(std::time::Duration::from_secs(3));
            }
            let out = make_hidden_cmd_exe()
                .current_dir(&ud_clone)
                .args(["/d", "/c", "call update_comfyui_stable.bat nopause <nul"])
                .output()
                .map_err(|e| format!("Не удалось запустить update_comfyui_stable.bat: {e}"))?;
            if out.status.success() {
                return Ok(());
            }
            let stderr = String::from_utf8_lossy(&out.stderr).to_string();
            let stdout = String::from_utf8_lossy(&out.stdout).to_string();
            let combined_low = format!("{stderr}\n{stdout}").to_ascii_lowercase();
            let is_network_err = combined_low.contains("failed to read data")
                || combined_low.contains("timed out")
                || combined_low.contains("timeout")
                || combined_low.contains("connection")
                || combined_low.contains("could not resolve")
                || combined_low.contains("pygit2.giterror");
            if is_network_err {
                last_err = format!(
                    "Обрыв или таймаут соединения с GitHub при обновлении ComfyUI (попытка {attempt}/{MAX_ATTEMPTS}). Проверьте интернет или VPN и попробуйте ещё раз."
                );
                crate::logger::AppLogger::warn("updater", &last_err);
                if attempt < MAX_ATTEMPTS {
                    continue;
                }
                return Err(last_err);
            }
            let clean_stderr = stderr.replace('\u{FFFD}', "").trim().to_string();
            let clean_stdout = stdout.replace('\u{FFFD}', "").trim().to_string();
            return Err(format!(
                "update_comfyui_stable.bat завершился с ошибкой: {clean_stderr}\n{clean_stdout}"
            ));
        }
        Err(last_err)
    })
    .await
    .map_err(|e| format!("Ошибка потока обновления ComfyUI: {e}"))?;

    if let Err(err) = update_res {
        emit_engine_progress(
            &app,
            "comfyui",
            "rolling_back",
            60.0,
            "Ошибка обновления! Выполняем автоматический откат ComfyUI...",
        );
        let ws_rb = workspace.clone();
        let _ = tokio::task::spawn_blocking(move || restore_comfyui_backup(&ws_rb)).await;
        emit_engine_progress(&app, "comfyui", "error", 0.0, &err);
        return Err(err);
    }

    if update_deps {
        emit_engine_progress(
            &app,
            "comfyui",
            "updating",
            65.0,
            "Обновление Python-зависимостей (requirements.txt)...",
        );
        let ws_deps = workspace.clone();
        let deps_res = tokio::task::spawn_blocking(move || -> Result<(), String> {
            let python_exe = ws_deps
                .join("comfyui")
                .join("python_embeded")
                .join("python.exe");
            let req = ws_deps
                .join("comfyui")
                .join("ComfyUI")
                .join("requirements.txt");
            if req.is_file() {
                let out = make_hidden_command(&python_exe)
                    .current_dir(ws_deps.join("comfyui").join("ComfyUI"))
                    .args(["-s", "-m", "pip", "install", "-r", "requirements.txt"])
                    .output()
                    .map_err(|e| format!("Не удалось запустить pip install: {e}"))?;
                if !out.status.success() {
                    let stderr = String::from_utf8_lossy(&out.stderr);
                    return Err(format!("Ошибка pip install -r requirements.txt: {stderr}"));
                }
            }
            let manager_req = ws_deps
                .join("comfyui")
                .join("ComfyUI")
                .join("manager_requirements.txt");
            if manager_req.is_file() {
                let _ = make_hidden_command(&python_exe)
                    .current_dir(ws_deps.join("comfyui").join("ComfyUI"))
                    .args(["-s", "-m", "pip", "install", "-r", "manager_requirements.txt"])
                    .output();
            }
            Ok(())
        })
        .await
        .map_err(|e| format!("Ошибка потока зависимостей: {e}"))?;

        if let Err(err) = deps_res {
            emit_engine_progress(
                &app,
                "comfyui",
                "rolling_back",
                70.0,
                "Ошибка обновления зависимостей! Откатываем ComfyUI...",
            );
            let ws_rb = workspace.clone();
            let _ = tokio::task::spawn_blocking(move || restore_comfyui_backup(&ws_rb)).await;
            emit_engine_progress(&app, "comfyui", "error", 0.0, &err);
            return Err(err);
        }

        // PyTorch Hardware Guard
        let guard_res = run_comfy_torch_guard(&app, &workspace, &specs, torch_before.as_deref());
        if let Err(err) = guard_res {
            emit_engine_progress(
                &app,
                "comfyui",
                "rolling_back",
                88.0,
                "PyTorch Guard обнаружил критическую ошибку — откатываем...",
            );
            let ws_rb = workspace.clone();
            let _ = tokio::task::spawn_blocking(move || restore_comfyui_backup(&ws_rb)).await;
            emit_engine_progress(&app, "comfyui", "error", 0.0, &err);
            return Err(err);
        }
    }

    crate::comfy::ensure_extra_model_paths_yaml(&workspace);
    crate::comfy::ensure_comfyui_gguf_krea2_support(&workspace);

    let new_ver = read_comfyui_local_version(&workspace).unwrap_or_else(|| "stable".to_string());
    let done_msg = format!("ComfyUI обновлён до стабильной версии {new_ver}.");
    emit_engine_progress(&app, "comfyui", "done", 100.0, &done_msg);
    Ok(done_msg)
}

#[tauri::command]
pub async fn update_llama_engine(
    app: AppHandle,
    state: State<'_, AppState>,
    workspace_path: String,
) -> Result<String, String> {
    let workspace = PathBuf::from(&workspace_path);
    let specs = detect_hardware();

    emit_engine_progress(
        &app,
        "llama_cpp",
        "checking",
        5.0,
        "Проверка последнего стабильного релиза llama.cpp...",
    );
    let driver_cuda_major = if specs.gpu.is_nvidia {
        detect_nvidia_cuda_major()
    } else {
        None
    };
    let release = fetch_latest_llama_release(&specs, driver_cuda_major).await?;
    let (assets, profile) = select_llama_assets(&release.assets, &specs, driver_cuda_major)?;

    emit_engine_progress(
        &app,
        "llama_cpp",
        "stopping",
        12.0,
        &format!(
            "Остановка llama-server перед обновлением ({}, профиль: {profile})...",
            release.tag_name
        ),
    );
    let _ = state.llama.stop(&state.processes, app.clone());
    tokio::time::sleep(std::time::Duration::from_millis(500)).await;

    let local_before = read_llama_local_version(&workspace);
    if workspace.join("llama_cpp").join("llama-server.exe").is_file() {
        emit_engine_progress(
            &app,
            "llama_cpp",
            "backing_up",
            20.0,
            "Создание резервной копии текущей сборки llama.cpp...",
        );
        let ws_clone = workspace.clone();
        let lb_clone = local_before.clone();
        tokio::task::spawn_blocking(move || create_llama_backup(&ws_clone, lb_clone))
            .await
            .map_err(|e| format!("Ошибка потока бэкапа llama.cpp: {e}"))??;
    }

    let dl_dir = workspace.join("downloads").join("engine_updates");
    let mut downloaded_zips = Vec::new();
    let count = assets.len().max(1) as f32;

    for (idx, asset) in assets.iter().enumerate() {
        let base_p = 25.0 + (idx as f32 / count) * 45.0;
        let span_p = 45.0 / count;
        let zip_path = dl_dir.join(&asset.name);
        if let Err(err) = download_file_with_progress(
            &app,
            "llama_cpp",
            &asset.browser_download_url,
            &zip_path,
            base_p,
            span_p,
            &asset.name,
        )
        .await
        {
            emit_engine_progress(&app, "llama_cpp", "error", 0.0, &err);
            return Err(err);
        }
        downloaded_zips.push(zip_path);
    }

    emit_engine_progress(
        &app,
        "llama_cpp",
        "extracting",
        75.0,
        "Распаковка новой сборки llama.cpp...",
    );

    let llama_dir = workspace.join("llama_cpp");
    let staging_dir = workspace.join("llama_cpp_staging");
    let zips_clone = downloaded_zips.clone();
    let staging_clone = staging_dir.clone();

    let extract_res = tokio::task::spawn_blocking(move || -> Result<(), String> {
        if staging_clone.exists() {
            let _ = fs::remove_dir_all(&staging_clone);
        }
        fs::create_dir_all(&staging_clone)
            .map_err(|e| format!("Ошибка создания временной папки llama_cpp: {e}"))?;

        for zip_path in &zips_clone {
            let file =
                File::open(zip_path).map_err(|e| format!("Не удалось открыть архив: {e}"))?;
            let mut archive = zip::ZipArchive::new(BufReader::new(file))
                .map_err(|e| format!("Ошибка чтения ZIP: {e}"))?;
            archive
                .extract(&staging_clone)
                .map_err(|e| format!("Ошибка распаковки ZIP: {e}"))?;
        }
        Ok(())
    })
    .await
    .map_err(|e| format!("Ошибка потока распаковки: {e}"))?;

    if let Err(err) = extract_res {
        let _ = fs::remove_dir_all(&staging_dir);
        emit_engine_progress(&app, "llama_cpp", "error", 0.0, &err);
        return Err(err);
    }

    // Заменяем рабочую папку новой распакованной версией
    if llama_dir.exists() {
        let _ = fs::remove_dir_all(&llama_dir);
    }
    if let Err(err) = fs::rename(&staging_dir, &llama_dir) {
        let _ = restore_llama_backup(&workspace);
        let msg = format!("Не удалось переместить новую сборку llama.cpp: {err}");
        emit_engine_progress(&app, "llama_cpp", "error", 0.0, &msg);
        return Err(msg);
    }

    emit_engine_progress(
        &app,
        "llama_cpp",
        "verifying",
        90.0,
        "Проверка запуска llama-server.exe...",
    );
    let server_exe = llama_dir.join("llama-server.exe");
    let verify_ok = server_exe.is_file()
        && make_hidden_command(&server_exe)
            .arg("--version")
            .output()
            .map(|o| o.status.success())
            .unwrap_or(false);

    if !verify_ok {
        emit_engine_progress(
            &app,
            "llama_cpp",
            "rolling_back",
            95.0,
            "Новая сборка llama-server не запустилась! Откатываем к предыдущей версии...",
        );
        let _ = restore_llama_backup(&workspace);
        let msg = "Новая сборка llama.cpp не прошла проверку запуска — выполнен откат к предыдущей версии."
            .to_string();
        emit_engine_progress(&app, "llama_cpp", "error", 0.0, &msg);
        return Err(msg);
    }

    let _ = fs::write(llama_dir.join(".xaxix_llama_version"), &release.tag_name);
    for z in downloaded_zips {
        let _ = fs::remove_file(z);
    }

    let done_msg = format!(
        "llama.cpp обновлён до {} (профиль: {profile}).",
        release.tag_name
    );
    emit_engine_progress(&app, "llama_cpp", "done", 100.0, &done_msg);
    Ok(done_msg)
}

#[tauri::command]
pub async fn rollback_engine_update(
    app: AppHandle,
    state: State<'_, AppState>,
    workspace_path: String,
    engine: String,
) -> Result<String, String> {
    let workspace = PathBuf::from(&workspace_path);
    match engine.as_str() {
        "comfyui" => {
            emit_engine_progress(
                &app,
                "comfyui",
                "rolling_back",
                20.0,
                "Остановка ComfyUI и восстановление из резервной копии...",
            );
            let _ = state.comfy.stop(&state.processes, app.clone());
            tokio::time::sleep(std::time::Duration::from_millis(500)).await;
            let ws_clone = workspace.clone();
            tokio::task::spawn_blocking(move || restore_comfyui_backup(&ws_clone))
                .await
                .map_err(|e| format!("Ошибка потока отката: {e}"))??;
            crate::comfy::ensure_extra_model_paths_yaml(&workspace);
            let msg = "ComfyUI успешно восстановлен из резервной копии.".to_string();
            emit_engine_progress(&app, "comfyui", "done", 100.0, &msg);
            Ok(msg)
        }
        "llama_cpp" => {
            emit_engine_progress(
                &app,
                "llama_cpp",
                "rolling_back",
                20.0,
                "Остановка llama-server и восстановление из резервной копии...",
            );
            let _ = state.llama.stop(&state.processes, app.clone());
            tokio::time::sleep(std::time::Duration::from_millis(500)).await;
            let ws_clone = workspace.clone();
            tokio::task::spawn_blocking(move || restore_llama_backup(&ws_clone))
                .await
                .map_err(|e| format!("Ошибка потока отката: {e}"))??;
            let msg = "llama.cpp успешно восстановлен из резервной копии.".to_string();
            emit_engine_progress(&app, "llama_cpp", "done", 100.0, &msg);
            Ok(msg)
        }
        _ => Err(format!("Неизвестный движок для отката: {engine}")),
    }
}

// ============================================================================
// Custom Nodes Updater (Pinned Verified Commits + On-Demand Update & Rollback)
// ============================================================================

const NODE_META_FILENAME: &str = ".xaxix_node_meta.json";

#[derive(Debug, Clone, Serialize, Deserialize)]
struct CustomNodeMeta {
    commit: String,
    updated_at: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct CustomNodeUpdateInfo {
    pub id: String,
    pub name: String,
    pub dir_name: String,
    pub repo: String,
    pub installed: bool,
    pub local_commit: Option<String>,
    pub pinned_commit: String,
    pub latest_commit: Option<String>,
    pub latest_date: Option<String>,
    pub update_available: bool,
    pub backup_available: bool,
    pub backup_timestamp: Option<String>,
    pub repo_url: String,
    pub check_error: Option<String>,
}

struct CustomNodeSpec {
    id: &'static str,
    name: &'static str,
    dir_name: &'static str,
    repo: &'static str,
    pinned_commit: &'static str,
    subdir: Option<&'static str>,
    exclude_prefixes: &'static [&'static str],
}

const CUSTOM_NODE_SPECS: &[CustomNodeSpec] = &[
    CustomNodeSpec {
        id: "rgthree-comfy",
        name: "Power Lora Loader (rgthree)",
        dir_name: "rgthree-comfy",
        repo: "rgthree/rgthree-comfy",
        pinned_commit: "bc48c6aaeca87bedbc14245d89f9bc6be37a630e",
        subdir: None,
        exclude_prefixes: &[],
    },
    CustomNodeSpec {
        id: "ComfyUI-GGUF",
        name: "ComfyUI-GGUF (Квантованные модели)",
        dir_name: "ComfyUI-GGUF",
        repo: "city96/ComfyUI-GGUF",
        pinned_commit: "6ea2651e7df66d7585f6ffee804b20e92fb38b8a",
        subdir: None,
        exclude_prefixes: &[],
    },
    CustomNodeSpec {
        id: "ComfyUI-MiniMax-H3",
        name: "ComfyUI-MiniMax-H3 (Видео и звук)",
        dir_name: "ComfyUI-MiniMax-H3",
        repo: "LeonQ8/ComfyUI-ALLinONE-MinimaxH3",
        pinned_commit: "9c9d94da2009041c528918915f9cb98e48f39d43",
        subdir: None,
        exclude_prefixes: &[],
    },
    CustomNodeSpec {
        id: "ComfyUI-Easy-Media",
        name: "ComfyUI-Easy-Media (Режиссёр / Видео)",
        dir_name: "ComfyUI-Easy-Media",
        repo: "yolain/ComfyUI-Easy-Media",
        pinned_commit: "03d4d0f9176619c976ce640b14967d8eb37a9bd2",
        subdir: None,
        exclude_prefixes: &[],
    },
    CustomNodeSpec {
        id: "ComfyUI-CodecOPSD",
        name: "CodecOPSD (Ускорение видео-рефов)",
        dir_name: "ComfyUI-CodecOPSD",
        repo: "Kiteretsu77/CodecOPSD",
        pinned_commit: "c6f35385f6bfd824125cfa99d9ea1a0ae6bb165c",
        subdir: Some("comfyui"),
        exclude_prefixes: &["assets/example_inputs", "assets/example_outputs", "assets/readme"],
    },
    CustomNodeSpec {
        id: "ComfyUI-Open-H3-Regenerate",
        name: "Open-H3-Regenerate (Ремастер 2K)",
        dir_name: "ComfyUI-Open-H3-Regenerate",
        repo: "rdh9616/ComfyUI-Open-H3-Regenerate",
        pinned_commit: "46ff77854417ed6d6f99d10ee4430faa7e9e72bf",
        subdir: None,
        exclude_prefixes: &[],
    },
    CustomNodeSpec {
        id: "Comfyui_Minimax_h3_latent_Upscaler",
        name: "H3 3D Latent Upscaler",
        dir_name: "Comfyui_Minimax_h3_latent_Upscaler",
        repo: "LBH-123-AI/Comfyui_Minimax_h3_latent_Upscaler",
        pinned_commit: "f34cadb19f10fee7e36091b690cac39b4eb40573",
        subdir: None,
        exclude_prefixes: &[],
    },
    CustomNodeSpec {
        id: "nodesai-swap",
        name: "nodesai-swap (Замена персонажа)",
        dir_name: "nodesai-swap",
        repo: "igorrazgonov777-code/nodesai-swap",
        pinned_commit: "09541327896a3b511ced4d07ad2619fdb33ab827",
        subdir: None,
        exclude_prefixes: &[],
    },
    CustomNodeSpec {
        id: "ComfyUI_Nvidia_VFX_Nodes",
        name: "NVIDIA RTX Video Super Resolution",
        dir_name: "ComfyUI_Nvidia_VFX_Nodes",
        repo: "Comfy-Org/ComfyUI_Nvidia_VFX_Nodes",
        pinned_commit: "38d790ded00650681fa3645362efe28c8560cf40",
        subdir: None,
        exclude_prefixes: &[],
    },
    CustomNodeSpec {
        id: "ComfyUI-piFlow",
        name: "ComfyUI-piFlow (Ускоритель видео pi-H3 2/4 шага)",
        dir_name: "ComfyUI-piFlow",
        repo: "Lakonik/ComfyUI-piFlow",
        pinned_commit: "9aa641cd0cdf6df89dea5b6fc89899c5b35f8d7a",
        subdir: None,
        exclude_prefixes: &["workflows", "docs"],
    },
];

pub fn write_custom_node_meta(node_dir: &Path, commit: &str) -> Result<(), String> {
    if !node_dir.exists() {
        return Ok(());
    }
    let meta = CustomNodeMeta {
        commit: commit.trim().to_string(),
        updated_at: current_timestamp_string(),
    };
    let json = serde_json::to_string_pretty(&meta).map_err(|e| e.to_string())?;
    fs::write(node_dir.join(NODE_META_FILENAME), json)
        .map_err(|e| format!("Не удалось записать метаданные ноды: {e}"))
}

fn read_custom_node_meta(node_dir: &Path) -> Option<CustomNodeMeta> {
    let raw = fs::read_to_string(node_dir.join(NODE_META_FILENAME)).ok()?;
    serde_json::from_str::<CustomNodeMeta>(&raw).ok()
}

fn read_custom_node_backup_meta(workspace: &Path, node_id: &str) -> Option<BackupMeta> {
    let meta_path = workspace
        .join("backups")
        .join("custom_nodes")
        .join(node_id)
        .join("backup_meta.json");
    let raw = fs::read_to_string(meta_path).ok()?;
    serde_json::from_str::<BackupMeta>(&raw).ok()
}

fn short_sha(sha: &str) -> String {
    sha.chars().take(7).collect()
}

#[derive(Debug, Deserialize)]
struct GithubCommitResp {
    sha: String,
    commit: GithubCommitInner,
}

#[derive(Debug, Deserialize)]
struct GithubCommitInner {
    committer: Option<GithubCommitAuthor>,
}

#[derive(Debug, Deserialize)]
struct GithubCommitAuthor {
    date: Option<String>,
}

async fn fetch_latest_github_commit(
    client: &reqwest::Client,
    repo: &str,
) -> Result<(String, Option<String>), String> {
    // 1. Primary: GitHub REST API
    let api_url = format!("https://api.github.com/repos/{repo}/commits/main");
    if let Ok(resp) = client
        .get(&api_url)
        .header("Accept", "application/vnd.github+json")
        .send()
        .await
    {
        if resp.status().is_success() {
            if let Ok(parsed) = resp.json::<GithubCommitResp>().await {
                if parsed.sha.len() >= 7 {
                    let date = parsed
                        .commit
                        .committer
                        .and_then(|c| c.date)
                        .map(|d| d.chars().take(10).collect());
                    return Ok((parsed.sha, date));
                }
            }
        }
    }

    // 2. Fallback: GitHub Atom feed (not subject to 60 req/hr unauthenticated API rate limit)
    let atom_url = format!("https://github.com/{repo}/commits/main.atom");
    let resp = client
        .get(&atom_url)
        .send()
        .await
        .map_err(|e| format!("Ошибка сети GitHub: {e}"))?;
    if !resp.status().is_success() {
        return Err(format!("GitHub вернул статус {}", resp.status()));
    }
    let body = resp
        .text()
        .await
        .map_err(|e| format!("Ошибка чтения ответа GitHub: {e}"))?;
    // Extract first <id>tag:github.com,2008:Grit::Commit/<40-hex-sha></id>
    if let Some(pos) = body.find("Commit/") {
        let rest = &body[pos + "Commit/".len()..];
        let sha: String = rest
            .chars()
            .take_while(|c| c.is_ascii_hexdigit())
            .collect();
        if sha.len() >= 7 {
            let date = body
                .find("<updated>")
                .and_then(|u| body.get(u + 9..u + 19))
                .map(|s| s.to_string());
            return Ok((sha, date));
        }
    }
    Err("Не удалось определить последний коммит на GitHub".to_string())
}

fn create_custom_node_backup(
    workspace: &Path,
    node_id: &str,
    node_dir: &Path,
    local_commit: Option<String>,
) -> Result<(), String> {
    let backup_root = workspace.join("backups").join("custom_nodes").join(node_id);
    if backup_root.exists() {
        let _ = fs::remove_dir_all(&backup_root);
    }
    let data_dir = backup_root.join("data");
    copy_dir_filtered(node_dir, &data_dir, &["__pycache__", ".git"])?;
    write_backup_meta(&backup_root, local_commit)?;
    Ok(())
}

fn restore_custom_node_backup(
    workspace: &Path,
    node_id: &str,
    node_dir: &Path,
) -> Result<(), String> {
    let backup_data = workspace
        .join("backups")
        .join("custom_nodes")
        .join(node_id)
        .join("data");
    if !backup_data.is_dir() {
        return Err(format!("Резервная копия для ноды '{node_id}' не найдена."));
    }
    if node_dir.exists() {
        let _ = fs::remove_dir_all(node_dir);
    }
    copy_dir_filtered(&backup_data, node_dir, &["__pycache__"])?;
    Ok(())
}

#[tauri::command]
pub async fn check_custom_nodes_updates(
    workspace_path: String,
) -> Result<Vec<CustomNodeUpdateInfo>, String> {
    let workspace = PathBuf::from(&workspace_path);
    let cnodes = workspace.join("comfyui").join("ComfyUI").join("custom_nodes");
    let client = reqwest::Client::builder()
        .user_agent("XAXiX-Studio-Updater/1.0")
        .timeout(std::time::Duration::from_secs(15))
        .build()
        .map_err(|e| format!("HTTP client error: {e}"))?;

    let mut results = Vec::with_capacity(CUSTOM_NODE_SPECS.len());

    for spec in CUSTOM_NODE_SPECS {
        let node_dir = cnodes.join(spec.dir_name);
        let installed = node_dir.is_dir() && node_dir.join("__init__.py").is_file();
        let meta = if installed {
            read_custom_node_meta(&node_dir)
        } else {
            None
        };
        let local_commit = if installed {
            Some(
                meta.map(|m| m.commit)
                    .unwrap_or_else(|| spec.pinned_commit.to_string()),
            )
        } else {
            None
        };
        let backup_meta = read_custom_node_backup_meta(&workspace, spec.id);

        let (latest_commit, latest_date, check_error) = if installed {
            match fetch_latest_github_commit(&client, spec.repo).await {
                Ok((sha, dt)) => (Some(sha), dt, None),
                Err(e) => (None, None, Some(e)),
            }
        } else {
            (None, None, None)
        };

        let update_available = match (&local_commit, &latest_commit) {
            (Some(loc), Some(lat)) => {
                !loc.eq_ignore_ascii_case("main")
                    && !short_sha(loc).eq_ignore_ascii_case(&short_sha(lat))
            }
            _ => false,
        };

        results.push(CustomNodeUpdateInfo {
            id: spec.id.to_string(),
            name: spec.name.to_string(),
            dir_name: spec.dir_name.to_string(),
            repo: spec.repo.to_string(),
            installed,
            local_commit: local_commit.as_deref().map(short_sha),
            pinned_commit: short_sha(spec.pinned_commit),
            latest_commit: latest_commit.as_deref().map(short_sha),
            latest_date,
            update_available,
            backup_available: backup_meta.is_some(),
            backup_timestamp: backup_meta.map(|b| b.created_at),
            repo_url: format!("https://github.com/{}", spec.repo),
            check_error,
        });
    }

    Ok(results)
}

#[tauri::command]
pub async fn update_custom_node(
    app: AppHandle,
    state: State<'_, AppState>,
    workspace_path: String,
    node_id: String,
    update_deps: Option<bool>,
) -> Result<String, String> {
    let spec = CUSTOM_NODE_SPECS
        .iter()
        .find(|s| s.id == node_id)
        .ok_or_else(|| format!("Неизвестная нода: {node_id}"))?;

    let workspace = PathBuf::from(&workspace_path);
    let node_dir = workspace
        .join("comfyui")
        .join("ComfyUI")
        .join("custom_nodes")
        .join(spec.dir_name);
    if !node_dir.is_dir() {
        return Err(format!("Нода '{}' не установлена.", spec.name));
    }

    let engine_key = format!("node:{}", spec.id);
    emit_engine_progress(
        &app,
        &engine_key,
        "stopping",
        5.0,
        &format!("Остановка ComfyUI перед обновлением {}...", spec.name),
    );
    let _ = state.comfy.stop(&state.processes, app.clone());
    tokio::time::sleep(std::time::Duration::from_millis(600)).await;

    let local_commit = read_custom_node_meta(&node_dir)
        .map(|m| m.commit)
        .unwrap_or_else(|| spec.pinned_commit.to_string());

    emit_engine_progress(
        &app,
        &engine_key,
        "backing_up",
        20.0,
        &format!("Создание резервной копии {}...", spec.name),
    );
    let ws_bak = workspace.clone();
    let dir_bak = node_dir.clone();
    let id_bak = spec.id.to_string();
    let loc_bak = local_commit.clone();
    tokio::task::spawn_blocking(move || {
        create_custom_node_backup(&ws_bak, &id_bak, &dir_bak, Some(loc_bak))
    })
    .await
    .map_err(|e| format!("Ошибка потока бэкапа: {e}"))??;

    let client = reqwest::Client::builder()
        .user_agent("XAXiX-Studio-Updater/1.0")
        .timeout(std::time::Duration::from_secs(60))
        .build()
        .map_err(|e| format!("HTTP client error: {e}"))?;

    emit_engine_progress(
        &app,
        &engine_key,
        "downloading",
        40.0,
        &format!("Загрузка последней версии {} с GitHub...", spec.name),
    );

    let (target_sha, zip_url) = match fetch_latest_github_commit(&client, spec.repo).await {
        Ok((sha, _)) => (
            sha.clone(),
            format!("https://github.com/{}/archive/{sha}.zip", spec.repo),
        ),
        Err(_) => (
            "main".to_string(),
            format!("https://github.com/{}/archive/refs/heads/main.zip", spec.repo),
        ),
    };

    let downloads_dir = workspace.join("downloads");
    let _ = fs::create_dir_all(&downloads_dir);
    let temp_zip = downloads_dir.join(format!("update_{}.zip", spec.id));

    let dl_result: Result<(), String> = async {
        let resp = client
            .get(&zip_url)
            .send()
            .await
            .map_err(|e| format!("Ошибка загрузки с GitHub: {e}"))?;
        if !resp.status().is_success() {
            return Err(format!("GitHub вернул ошибку {}", resp.status()));
        }
        let bytes = resp
            .bytes()
            .await
            .map_err(|e| format!("Ошибка чтения архива: {e}"))?;
        fs::write(&temp_zip, &bytes).map_err(|e| format!("Не удалось сохранить архив: {e}"))?;
        Ok(())
    }
    .await;

    if let Err(err) = dl_result {
        emit_engine_progress(&app, &engine_key, "error", 0.0, &err);
        return Err(err);
    }

    emit_engine_progress(
        &app,
        &engine_key,
        "installing",
        65.0,
        &format!("Распаковка обновления {}...", spec.name),
    );

    let extract_res = {
        let zip_c = temp_zip.clone();
        let dir_c = node_dir.clone();
        let subdir = spec.subdir;
        let excludes = spec.exclude_prefixes;
        let sha_c = target_sha.clone();
        tokio::task::spawn_blocking(move || -> Result<(), String> {
            if dir_c.exists() {
                let _ = fs::remove_dir_all(&dir_c);
            }
            if let Some(sub) = subdir {
                crate::downloader::extract_github_subdir_zip(&zip_c, sub, excludes, &dir_c)?;
            } else {
                crate::downloader::extract_github_repo_zip(&zip_c, &dir_c)?;
            }
            let _ = fs::remove_file(&zip_c);
            write_custom_node_meta(&dir_c, &sha_c)?;
            Ok(())
        })
        .await
        .map_err(|e| format!("Ошибка потока распаковки: {e}"))?
    };

    if let Err(err) = extract_res {
        let _ = restore_custom_node_backup(&workspace, spec.id, &node_dir);
        let msg = format!("Ошибка распаковки (выполнен автооткат): {err}");
        emit_engine_progress(&app, &engine_key, "error", 0.0, &msg);
        return Err(msg);
    }

    // Optional requirements.txt update with PyTorch GPU Guard
    let req_txt = node_dir.join("requirements.txt");
    let python_exe = workspace.join("comfyui").join("python_embeded").join("python.exe");
    if update_deps.unwrap_or(true) && req_txt.is_file() && python_exe.is_file() {
        emit_engine_progress(
            &app,
            &engine_key,
            "installing_deps",
            80.0,
            &format!("Обновление зависимостей Python для {}...", spec.name),
        );
        let before_torch = read_comfyui_torch_version(&workspace);
        let py_c = python_exe.clone();
        let req_c = req_txt.clone();
        let _ = tokio::task::spawn_blocking(move || {
            let _ = make_hidden_command(&py_c)
                .args([
                    "-m",
                    "pip",
                    "install",
                    "--no-warn-script-location",
                    "-r",
                    &req_c.to_string_lossy(),
                ])
                .output();
        })
        .await;

        let specs = detect_hardware();
        if let Err(guard_err) = run_comfy_torch_guard(&app, &workspace, &specs, before_torch.as_deref()) {
            AppLogger::warn("engine_updater", &format!("PyTorch GPU Guard warning after node update: {guard_err}"));
        }
    }

    let msg = format!(
        "{} обновлён до коммита {} (бэкап сохранён).",
        spec.name,
        short_sha(&target_sha)
    );
    emit_engine_progress(&app, &engine_key, "done", 100.0, &msg);
    Ok(msg)
}

#[tauri::command]
pub async fn rollback_custom_node(
    app: AppHandle,
    state: State<'_, AppState>,
    workspace_path: String,
    node_id: String,
) -> Result<String, String> {
    let spec = CUSTOM_NODE_SPECS
        .iter()
        .find(|s| s.id == node_id)
        .ok_or_else(|| format!("Неизвестная нода: {node_id}"))?;

    let workspace = PathBuf::from(&workspace_path);
    let node_dir = workspace
        .join("comfyui")
        .join("ComfyUI")
        .join("custom_nodes")
        .join(spec.dir_name);

    let engine_key = format!("node:{}", spec.id);
    emit_engine_progress(
        &app,
        &engine_key,
        "rolling_back",
        30.0,
        &format!("Откат {} из резервной копии...", spec.name),
    );
    let _ = state.comfy.stop(&state.processes, app.clone());
    tokio::time::sleep(std::time::Duration::from_millis(500)).await;

    let ws_c = workspace.clone();
    let dir_c = node_dir.clone();
    let id_c = spec.id.to_string();
    tokio::task::spawn_blocking(move || restore_custom_node_backup(&ws_c, &id_c, &dir_c))
        .await
        .map_err(|e| format!("Ошибка потока отката: {e}"))??;

    let msg = format!("{} успешно восстановлен из резервной копии.", spec.name);
    emit_engine_progress(&app, &engine_key, "done", 100.0, &msg);
    Ok(msg)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_version_comparison() {
        assert!(is_newer_version(Some("v0.46.0"), Some("v0.47.0")));
        assert!(is_newer_version(Some("0.46.0"), Some("v0.46.1")));
        assert!(!is_newer_version(Some("v0.46.0"), Some("v0.46.0")));
        assert!(!is_newer_version(Some("v0.47.0"), Some("v0.46.0")));
        assert!(is_newer_version(Some("b12675"), Some("b12800")));
        assert!(!is_newer_version(Some("b12675"), Some("b12675")));
    }

    #[test]
    fn test_parse_llama_version_output() {
        let out = "version: 12675 (abcdef12)\nbuilt with MSVC";
        assert_eq!(parse_llama_version_output(out), Some("b12675".to_string()));
        let modern = "version: 1.0.0-dev (build 12675, commit c212d25ad)\nbuilt with Clang 22.1.8";
        assert_eq!(parse_llama_version_output(modern), Some("b12675".to_string()));
    }

    #[test]
    fn test_extract_torch_compute_tag() {
        assert_eq!(
            extract_torch_compute_tag("2.10.0+cu130"),
            Some("cu130".to_string())
        );
        assert_eq!(
            extract_torch_compute_tag("2.6.0+rocm6.2"),
            Some("rocm6.2".to_string())
        );
        assert_eq!(extract_torch_compute_tag("2.10.0"), None);
    }

    #[test]
    fn test_parse_nvidia_smi_cuda_major() {
        let sample = "| NVIDIA-SMI 580.12   Driver Version: 580.12   CUDA Version: 13.0 |";
        assert_eq!(parse_nvidia_smi_cuda_major(sample), Some(13));
        let sample_12 = "| NVIDIA-SMI 566.36   Driver Version: 566.36   CUDA Version: 12.7 |";
        assert_eq!(parse_nvidia_smi_cuda_major(sample_12), Some(12));
    }

    #[test]
    fn test_select_llama_assets_cuda_13_vs_12_4() {
        let assets = vec![
            GithubAsset {
                name: "llama-b12927-bin-win-cuda-12.4-x64.zip".to_string(),
                browser_download_url: "https://example.com/12.4.zip".to_string(),
            },
            GithubAsset {
                name: "cudart-llama-bin-win-cuda-12.4-x64.zip".to_string(),
                browser_download_url: "https://example.com/cudart-12.4.zip".to_string(),
            },
            GithubAsset {
                name: "llama-b12927-bin-win-cuda-13.5-x64.zip".to_string(),
                browser_download_url: "https://example.com/13.5.zip".to_string(),
            },
            GithubAsset {
                name: "cudart-llama-bin-win-cuda-13.5-x64.zip".to_string(),
                browser_download_url: "https://example.com/cudart-13.5.zip".to_string(),
            },
        ];

        let mut specs = detect_hardware();
        specs.gpu.is_nvidia = true;
        specs.gpu.is_amd = false;

        let (list_13, prof_13) = select_llama_assets(&assets, &specs, Some(13)).unwrap();
        assert_eq!(prof_13, "NVIDIA CUDA 13.5");
        assert_eq!(list_13[0].name, "llama-b12927-bin-win-cuda-13.5-x64.zip");
        assert_eq!(list_13[1].name, "cudart-llama-bin-win-cuda-13.5-x64.zip");

        let (list_12, prof_12) = select_llama_assets(&assets, &specs, Some(12)).unwrap();
        assert_eq!(prof_12, "NVIDIA CUDA 12.4");
        assert_eq!(list_12[0].name, "llama-b12927-bin-win-cuda-12.4-x64.zip");
        assert_eq!(list_12[1].name, "cudart-llama-bin-win-cuda-12.4-x64.zip");
    }

    #[test]
    fn test_pick_best_ready_llama_release_skips_incomplete_vulkan_release() {
        let releases = vec![
            GithubRelease {
                tag_name: "b13361".to_string(),
                html_url: "https://example.com/b13361".to_string(),
                prerelease: false,
                draft: false,
                assets: vec![GithubAsset {
                    name: "llama-b13361-bin-win-cpu-x64.zip".to_string(),
                    browser_download_url: "https://example.com/cpu.zip".to_string(),
                }],
            },
            GithubRelease {
                tag_name: "b13360".to_string(),
                html_url: "https://example.com/b13360".to_string(),
                prerelease: false,
                draft: false,
                assets: vec![
                    GithubAsset {
                        name: "llama-b13360-bin-win-cpu-x64.zip".to_string(),
                        browser_download_url: "https://example.com/cpu2.zip".to_string(),
                    },
                    GithubAsset {
                        name: "llama-b13360-bin-win-vulkan-x64.zip".to_string(),
                        browser_download_url: "https://example.com/vulkan.zip".to_string(),
                    },
                ],
            },
        ];

        let mut amd_specs = detect_hardware();
        amd_specs.gpu.is_nvidia = false;
        amd_specs.gpu.is_amd = true;

        let picked = pick_best_ready_llama_release(&releases, &amd_specs, None).unwrap();
        assert_eq!(picked.tag_name, "b13360");
    }
}
