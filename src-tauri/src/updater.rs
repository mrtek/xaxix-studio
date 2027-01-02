use std::cmp::Ordering;
use std::path::{Path, PathBuf};
use std::time::{Duration, Instant};

use futures_util::StreamExt;
use serde::{Deserialize, Serialize};
use sha2::{Digest, Sha256};
use tauri::{AppHandle, Emitter, State};
use tokio::io::AsyncWriteExt;

use crate::app_state::AppState;
use crate::logger::AppLogger;

pub const GITHUB_RELEASES_API_URL: &str =
    "https://api.github.com/repos/mrtek/xaxix-studio/releases?per_page=10";
pub const CURRENT_APP_VERSION: &str = env!("CARGO_PKG_VERSION");

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
pub struct UpdateCheckResult {
    pub update_available: bool,
    pub current_version: String,
    pub latest_version: String,
    pub tag_name: String,
    pub release_name: String,
    pub release_notes: String,
    pub html_url: String,
    pub published_at: String,
    pub is_prerelease: bool,
    pub installer_name: Option<String>,
    pub installer_url: Option<String>,
    pub installer_size: Option<u64>,
    pub checksums_url: Option<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct UpdateDownloadProgress {
    pub downloaded_bytes: u64,
    pub total_bytes: u64,
    pub stage: String, // "downloading" | "verifying" | "launching"
}

#[derive(Debug, Clone, Deserialize)]
struct GitHubRelease {
    tag_name: String,
    #[serde(default)]
    name: Option<String>,
    #[serde(default)]
    body: Option<String>,
    #[serde(default)]
    html_url: String,
    #[serde(default)]
    published_at: Option<String>,
    #[serde(default)]
    draft: bool,
    #[serde(default)]
    prerelease: bool,
    #[serde(default)]
    assets: Vec<GitHubAsset>,
}

#[derive(Debug, Clone, Deserialize)]
struct GitHubAsset {
    name: String,
    browser_download_url: String,
    #[serde(default)]
    size: u64,
}

#[derive(Debug, Clone, PartialEq, Eq)]
enum PreIdent {
    Num(u64),
    Alpha(String),
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ParsedVersion {
    pub major: u64,
    pub minor: u64,
    pub patch: u64,
    pre: Vec<PreIdent>,
}

/// Parses versions like `"v0.1.51-beta"`, `"0.1.51_beta"`, `"0.1.52-beta.1"`, `"0.1.52"`.
pub fn parse_version(raw: &str) -> Option<ParsedVersion> {
    let trimmed = raw
        .trim()
        .trim_start_matches('v')
        .trim_start_matches('V')
        .trim();
    if trimmed.is_empty() {
        return None;
    }

    // Drop optional build metadata (`+...`)
    let no_build = trimmed.split('+').next().unwrap_or(trimmed).trim();
    // Normalize `_` to `-` so `0.1.51_beta` compares identically to `0.1.51-beta`
    let normalized = no_build.replace('_', "-");

    let (core, pre_str) = match normalized.split_once('-') {
        Some((c, p)) => (c, Some(p)),
        None => (normalized.as_str(), None),
    };

    let mut nums = core.split('.');
    let major: u64 = nums.next()?.parse().ok()?;
    let minor: u64 = nums.next().unwrap_or("0").parse().ok()?;
    let patch: u64 = nums.next().unwrap_or("0").parse().ok()?;

    let pre = match pre_str {
        Some(p) if !p.trim().is_empty() => p
            .split(['.', '-'])
            .filter(|s| !s.is_empty())
            .map(|seg| match seg.parse::<u64>() {
                Ok(n) => PreIdent::Num(n),
                Err(_) => PreIdent::Alpha(seg.to_ascii_lowercase()),
            })
            .collect(),
        _ => Vec::new(),
    };

    Some(ParsedVersion {
        major,
        minor,
        patch,
        pre,
    })
}

/// SemVer comparator:
/// - `0.1.51-beta` < `0.1.52-beta` < `0.1.52-beta.1` < `0.1.52`
/// - `0.1.51_beta` == `0.1.51-beta`
pub fn compare_versions(a: &str, b: &str) -> Option<Ordering> {
    let va = parse_version(a)?;
    let vb = parse_version(b)?;

    match (va.major, va.minor, va.patch).cmp(&(vb.major, vb.minor, vb.patch)) {
        Ordering::Equal => {}
        ord => return Some(ord),
    }

    match (va.pre.is_empty(), vb.pre.is_empty()) {
        (true, true) => Some(Ordering::Equal),
        (true, false) => Some(Ordering::Greater), // stable > prerelease
        (false, true) => Some(Ordering::Less),    // prerelease < stable
        (false, false) => {
            let max_len = va.pre.len().max(vb.pre.len());
            for i in 0..max_len {
                match (va.pre.get(i), vb.pre.get(i)) {
                    (Some(x), Some(y)) => {
                        let ord = match (x, y) {
                            (PreIdent::Num(nx), PreIdent::Num(ny)) => nx.cmp(ny),
                            (PreIdent::Alpha(ax), PreIdent::Alpha(ay)) => ax.cmp(ay),
                            (PreIdent::Num(_), PreIdent::Alpha(_)) => Ordering::Less,
                            (PreIdent::Alpha(_), PreIdent::Num(_)) => Ordering::Greater,
                        };
                        if ord != Ordering::Equal {
                            return Some(ord);
                        }
                    }
                    (Some(_), None) => return Some(Ordering::Greater),
                    (None, Some(_)) => return Some(Ordering::Less),
                    (None, None) => break,
                }
            }
            Some(Ordering::Equal)
        }
    }
}

fn select_release_assets(assets: &[GitHubAsset]) -> (Option<&GitHubAsset>, Option<&GitHubAsset>) {
    let preferred_exe = assets.iter().find(|a| {
        let low = a.name.to_ascii_lowercase();
        low.starts_with("xaxix_studio_") && low.ends_with(".exe")
    });
    let installer = preferred_exe.or_else(|| {
        assets
            .iter()
            .find(|a| a.name.to_ascii_lowercase().ends_with(".exe"))
    });
    let checksums = assets
        .iter()
        .find(|a| a.name.eq_ignore_ascii_case("SHA256SUMS.txt"));
    (installer, checksums)
}

/// Parses a `SHA256SUMS.txt` file and returns the lowercased 64-char hex digest for `target_filename`.
/// Handles UTF-8 BOM, spaces/tabs, `*` binary flag, `./` or `.\` prefixes, quotes, and mixed case.
pub fn parse_sha256_for_filename(content: &str, target_filename: &str) -> Option<String> {
    let target_base = Path::new(target_filename)
        .file_name()
        .and_then(|s| s.to_str())
        .unwrap_or(target_filename)
        .trim()
        .to_ascii_lowercase();

    let clean_content = content.trim_start_matches('\u{feff}');
    for raw_line in clean_content.lines() {
        let line = raw_line.trim_start_matches('\u{feff}').trim();
        if line.is_empty() || line.starts_with('#') {
            continue;
        }
        let mut parts = line.splitn(2, |c: char| c.is_whitespace());
        let hash_raw = parts.next()?.trim();
        let rest_raw = parts.next()?.trim();
        if hash_raw.len() != 64 || !hash_raw.chars().all(|c| c.is_ascii_hexdigit()) {
            continue;
        }
        let file_clean = rest_raw
            .trim_start_matches('*')
            .trim()
            .trim_matches('"')
            .trim_matches('\'')
            .trim_start_matches("./")
            .trim_start_matches(".\\")
            .trim();
        let file_base = file_clean
            .rsplit(['/', '\\'])
            .next()
            .unwrap_or(file_clean)
            .to_ascii_lowercase();
        if file_base == target_base {
            return Some(hash_raw.to_ascii_lowercase());
        }
    }
    None
}

fn is_allowed_download_url(url: &str) -> bool {
    let low = url.trim().to_ascii_lowercase();
    low.starts_with("https://github.com/")
        || low.starts_with("https://objects.githubusercontent.com/")
        || low.starts_with("https://release-assets.githubusercontent.com/")
}

fn sanitize_installer_filename(name: &str) -> String {
    let base = name
        .rsplit(['/', '\\'])
        .next()
        .unwrap_or("XAXiX_Studio_Update.exe")
        .trim();
    let cleaned: String = base
        .chars()
        .filter(|c| c.is_ascii_alphanumeric() || matches!(c, '.' | '_' | '-'))
        .collect();
    if cleaned.is_empty() || !cleaned.to_ascii_lowercase().ends_with(".exe") {
        "XAXiX_Studio_Update.exe".to_string()
    } else {
        cleaned
    }
}

fn bytes_to_hex(bytes: &[u8]) -> String {
    let mut out = String::with_capacity(bytes.len() * 2);
    for b in bytes {
        use std::fmt::Write;
        let _ = write!(&mut out, "{b:02x}");
    }
    out
}

#[tauri::command]
pub async fn check_for_updates(include_prereleases: bool) -> Result<UpdateCheckResult, String> {
    let current = CURRENT_APP_VERSION.to_string();
    let client = reqwest::Client::builder()
        .timeout(Duration::from_secs(7))
        .user_agent(format!("XAXiX-Studio/{current}"))
        .build()
        .map_err(|e| format!("Failed to initialize HTTP client: {e}"))?;

    let resp = client
        .get(GITHUB_RELEASES_API_URL)
        .header("Accept", "application/vnd.github+json")
        .send()
        .await
        .map_err(|e| format!("GitHub API request failed: {e}"))?;

    if !resp.status().is_success() {
        return Err(format!("GitHub API returned HTTP {}", resp.status()));
    }

    let releases: Vec<GitHubRelease> = resp
        .json()
        .await
        .map_err(|e| format!("Failed to parse GitHub releases JSON: {e}"))?;

    let mut best: Option<(&GitHubRelease, ParsedVersion)> = None;
    for rel in &releases {
        if rel.draft {
            continue;
        }
        if !include_prereleases && rel.prerelease {
            continue;
        }
        let Some(parsed) = parse_version(&rel.tag_name) else {
            continue;
        };
        let is_newer = match &best {
            None => true,
            Some((prev_rel, _)) => {
                compare_versions(&rel.tag_name, &prev_rel.tag_name) == Some(Ordering::Greater)
            }
        };
        if is_newer {
            best = Some((rel, parsed));
        }
    }

    let Some((latest_rel, _)) = best else {
        return Ok(UpdateCheckResult {
            update_available: false,
            current_version: current.clone(),
            latest_version: current,
            tag_name: String::new(),
            release_name: String::new(),
            release_notes: String::new(),
            html_url: "https://github.com/mrtek/xaxix-studio/releases".to_string(),
            published_at: String::new(),
            is_prerelease: false,
            installer_name: None,
            installer_url: None,
            installer_size: None,
            checksums_url: None,
        });
    };

    let latest_version = latest_rel
        .tag_name
        .trim()
        .trim_start_matches('v')
        .trim_start_matches('V')
        .to_string();
    let update_available =
        compare_versions(&latest_rel.tag_name, &current) == Some(Ordering::Greater);
    let (installer_asset, checksums_asset) = select_release_assets(&latest_rel.assets);

    Ok(UpdateCheckResult {
        update_available,
        current_version: current,
        latest_version,
        tag_name: latest_rel.tag_name.clone(),
        release_name: latest_rel
            .name
            .clone()
            .filter(|s| !s.trim().is_empty())
            .unwrap_or_else(|| latest_rel.tag_name.clone()),
        release_notes: latest_rel.body.clone().unwrap_or_default(),
        html_url: latest_rel.html_url.clone(),
        published_at: latest_rel.published_at.clone().unwrap_or_default(),
        is_prerelease: latest_rel.prerelease,
        installer_name: installer_asset.map(|a| a.name.clone()),
        installer_url: installer_asset.map(|a| a.browser_download_url.clone()),
        installer_size: installer_asset.map(|a| a.size),
        checksums_url: checksums_asset.map(|a| a.browser_download_url.clone()),
    })
}

fn emit_progress(app: &AppHandle, downloaded_bytes: u64, total_bytes: u64, stage: &str) {
    let _ = app.emit(
        "update-download-progress",
        UpdateDownloadProgress {
            downloaded_bytes,
            total_bytes,
            stage: stage.to_string(),
        },
    );
}

#[tauri::command]
pub async fn download_and_install_update(
    installer_url: String,
    installer_name: String,
    checksums_url: Option<String>,
    state: State<'_, AppState>,
    app: AppHandle,
) -> Result<(), String> {
    if !is_allowed_download_url(&installer_url) {
        return Err("Blocked update download URL (only official GitHub Releases allowed).".to_string());
    }
    if let Some(ref c_url) = checksums_url {
        if !c_url.trim().is_empty() && !is_allowed_download_url(c_url) {
            return Err("Blocked checksums URL (only official GitHub Releases allowed).".to_string());
        }
    }

    let safe_name = sanitize_installer_filename(&installer_name);
    let updates_dir: PathBuf = std::env::temp_dir().join("XAXiX_Studio_Updates");
    tokio::fs::create_dir_all(&updates_dir)
        .await
        .map_err(|e| format!("Failed to create updates temp folder: {e}"))?;
    let dest_path = updates_dir.join(&safe_name);

    let client = reqwest::Client::builder()
        .timeout(Duration::from_secs(300))
        .user_agent(format!("XAXiX-Studio/{CURRENT_APP_VERSION}"))
        .build()
        .map_err(|e| format!("Failed to initialize download client: {e}"))?;

    AppLogger::info(
        "updater",
        &format!("Starting update download: {safe_name} from {installer_url}"),
    );
    let resp = client
        .get(&installer_url)
        .send()
        .await
        .map_err(|e| format!("Failed to download installer: {e}"))?;

    if !resp.status().is_success() {
        return Err(format!("Installer download failed with HTTP {}", resp.status()));
    }

    let total_bytes = resp.content_length().unwrap_or(0);
    let mut file = tokio::fs::File::create(&dest_path)
        .await
        .map_err(|e| format!("Failed to create temp installer file: {e}"))?;

    let mut hasher = Sha256::new();
    let mut downloaded: u64 = 0;
    let mut last_emit = Instant::now();
    let mut stream = resp.bytes_stream();

    emit_progress(&app, 0, total_bytes, "downloading");

    while let Some(chunk_res) = stream.next().await {
        let chunk = match chunk_res {
            Ok(c) => c,
            Err(e) => {
                drop(file);
                let _ = tokio::fs::remove_file(&dest_path).await;
                return Err(format!("Network error while downloading installer: {e}"));
            }
        };
        if let Err(e) = file.write_all(&chunk).await {
            drop(file);
            let _ = tokio::fs::remove_file(&dest_path).await;
            return Err(format!("Failed to write installer chunk: {e}"));
        }
        hasher.update(&chunk);
        downloaded += chunk.len() as u64;

        if last_emit.elapsed() >= Duration::from_millis(120) {
            emit_progress(&app, downloaded, total_bytes, "downloading");
            last_emit = Instant::now();
        }
    }

    file.flush()
        .await
        .map_err(|e| format!("Failed to flush installer file: {e}"))?;
    drop(file);

    emit_progress(&app, downloaded, total_bytes.max(downloaded), "verifying");

    // Optional SHA-256 verification via SHA256SUMS.txt
    if let Some(c_url) = checksums_url.as_deref().map(str::trim).filter(|s| !s.is_empty()) {
        let c_resp = client
            .get(c_url)
            .timeout(Duration::from_secs(15))
            .send()
            .await
            .map_err(|e| format!("Failed to download SHA256SUMS.txt: {e}"))?;

        if !c_resp.status().is_success() {
            let _ = tokio::fs::remove_file(&dest_path).await;
            return Err(format!("SHA256SUMS.txt download failed with HTTP {}", c_resp.status()));
        }

        let sums_text = c_resp
            .text()
            .await
            .map_err(|e| format!("Failed to read SHA256SUMS.txt: {e}"))?;

        let actual_hex = bytes_to_hex(&hasher.finalize());
        if let Some(expected_hex) = parse_sha256_for_filename(&sums_text, &safe_name) {
            if !actual_hex.eq_ignore_ascii_case(&expected_hex) {
                let _ = tokio::fs::remove_file(&dest_path).await;
                let msg = format!(
                    "SHA-256 mismatch for {safe_name}! Expected {expected_hex}, got {actual_hex}. Corrupted installer deleted."
                );
                AppLogger::error("updater", &msg);
                return Err(msg);
            }
            AppLogger::info("updater", &format!("SHA-256 verified OK for {safe_name}"));
        } else {
            AppLogger::warn(
                "updater",
                &format!("No SHA-256 entry found for {safe_name} in SHA256SUMS.txt — proceeding without hash check."),
            );
        }
    }

    emit_progress(&app, downloaded, total_bytes.max(downloaded), "launching");
    AppLogger::info(
        "updater",
        &format!("Stopping background processes and launching installer: {}", dest_path.display()),
    );

    // Gracefully stop all managed child processes (ComfyUI, llama.cpp, etc.)
    state.processes.kill_all();
    tokio::time::sleep(Duration::from_millis(250)).await;

    std::process::Command::new(&dest_path)
        .spawn()
        .map_err(|e| format!("Failed to launch installer {}: {e}", dest_path.display()))?;

    app.exit(0);
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_version_parsing_and_comparison() {
        assert_eq!(
            compare_versions("0.1.51-beta", "0.1.52-beta"),
            Some(Ordering::Less)
        );
        assert_eq!(
            compare_versions("v0.1.52-beta", "0.1.52"),
            Some(Ordering::Less)
        );
        assert_eq!(
            compare_versions("0.1.52-beta", "0.1.52-beta.1"),
            Some(Ordering::Less)
        );
        assert_eq!(
            compare_versions("v0.1.51_beta", "0.1.51-beta"),
            Some(Ordering::Equal)
        );
        assert_eq!(
            compare_versions("0.2.0", "0.1.99-beta"),
            Some(Ordering::Greater)
        );
        assert_eq!(parse_version("not-a-version"), None);
    }

    #[test]
    fn test_parse_sha256sums_formats() {
        let sample = "\u{feff}# release checksums\n\
            AA11BB22CC33DD44EE55FF6600112233445566778899AABBCCDDEEFF00112233  ./XAXiX_Studio_v0.1.52_beta.exe\n\
            11223344556677889900aabbccddeeff11223344556677889900aabbccddeeff\t*other.exe\n\
            abcdef0123456789abcdef0123456789abcdef0123456789abcdef0123456789 *XAXiX_Studio_Manual_RU.pdf\n";

        assert_eq!(
            parse_sha256_for_filename(sample, "XAXiX_Studio_v0.1.52_beta.exe"),
            Some("aa11bb22cc33dd44ee55ff6600112233445566778899aabbccddeeff00112233".to_string())
        );
        assert_eq!(
            parse_sha256_for_filename(sample, "other.exe"),
            Some("11223344556677889900aabbccddeeff11223344556677889900aabbccddeeff".to_string())
        );
        assert_eq!(parse_sha256_for_filename(sample, "missing.exe"), None);
    }

    #[test]
    fn test_select_release_assets() {
        let assets = vec![
            GitHubAsset {
                name: "helper.exe".into(),
                browser_download_url: "https://github.com/a/helper.exe".into(),
                size: 100,
            },
            GitHubAsset {
                name: "XAXiX_Studio_v0.1.52_beta.exe".into(),
                browser_download_url: "https://github.com/a/XAXiX_Studio_v0.1.52_beta.exe".into(),
                size: 10_000_000,
            },
            GitHubAsset {
                name: "SHA256SUMS.txt".into(),
                browser_download_url: "https://github.com/a/SHA256SUMS.txt".into(),
                size: 256,
            },
        ];

        let (installer, checksums) = select_release_assets(&assets);
        assert_eq!(
            installer.map(|a| a.name.as_str()),
            Some("XAXiX_Studio_v0.1.52_beta.exe")
        );
        assert_eq!(checksums.map(|a| a.name.as_str()), Some("SHA256SUMS.txt"));
    }
}
