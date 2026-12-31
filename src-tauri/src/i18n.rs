use std::sync::atomic::{AtomicU8, Ordering};

/// Cached active UI language across the running desktop process.
/// 0 = unset, 1 = "ru", 2 = "en".
static CURRENT_UI_LANG: AtomicU8 = AtomicU8::new(0);

/// Normalizes an optional language tag to either `"en"` or `"ru"` (default).
pub fn normalize_ui_lang(raw: Option<&str>) -> &'static str {
    match raw {
        Some(s) => {
            let trimmed = s.trim();
            if trimmed.len() >= 2 && trimmed[..2].eq_ignore_ascii_case("en") {
                "en"
            } else {
                "ru"
            }
        }
        None => "ru",
    }
}

/// Returns `true` when the resolved language code is English.
pub fn is_en(lang: &str) -> bool {
    lang.trim().eq_ignore_ascii_case("en")
}

/// Updates the process-wide cached UI language and returns the normalized code.
pub fn set_current_ui_language(raw: Option<&str>) -> &'static str {
    let norm = normalize_ui_lang(raw);
    let code = if norm == "en" { 2 } else { 1 };
    CURRENT_UI_LANG.store(code, Ordering::Relaxed);
    norm
}

/// Returns the cached UI language, falling back to the logger workspace config or `"ru"`.
pub fn current_ui_language() -> &'static str {
    match CURRENT_UI_LANG.load(Ordering::Relaxed) {
        2 => "en",
        1 => "ru",
        _ => {
            if let Some(ws) = crate::logger::AppLogger::get_workspace_path() {
                let ws_str = ws.to_string_lossy();
                if let Ok(cfg) = crate::downloader::load_workspace_config(&ws_str) {
                    if let Some(ref lang) = cfg.ui_language {
                        if !lang.trim().is_empty() {
                            return normalize_ui_lang(Some(lang.as_str()));
                        }
                    }
                }
            }
            "ru"
        }
    }
}

/// Resolves the UI language with strict priority:
/// 1. Explicit argument (`explicit`) if non-empty.
/// 2. `WorkspaceConfig.ui_language` loaded from `workspace_path` if provided (defaults to `"ru"` when missing).
/// 3. Process-wide cached `current_ui_language()` when neither is provided.
pub fn resolve_ui_language(explicit: Option<&str>, workspace_path: Option<&str>) -> &'static str {
    if let Some(raw) = explicit {
        if !raw.trim().is_empty() {
            return normalize_ui_lang(Some(raw));
        }
    }

    if let Some(ws) = workspace_path {
        let ws_trimmed = ws.trim();
        if !ws_trimmed.is_empty() {
            if let Ok(cfg) = crate::downloader::load_workspace_config(ws_trimmed) {
                if let Some(ref lang) = cfg.ui_language {
                    if !lang.trim().is_empty() {
                        return normalize_ui_lang(Some(lang.as_str()));
                    }
                }
            }
            // Do not mix global cached state when a specific workspace_path was given
            // (keeps tests and multi-workspace calls strictly deterministic).
            return "ru";
        }
    }

    current_ui_language()
}

/// Selects between a Russian and an English string literal based on `lang`.
pub fn tr<'a>(lang: &str, ru: &'a str, en: &'a str) -> &'a str {
    if is_en(lang) {
        en
    } else {
        ru
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::fs;
    use uuid::Uuid;

    #[test]
    fn test_normalize_ui_lang() {
        assert_eq!(normalize_ui_lang(Some("en")), "en");
        assert_eq!(normalize_ui_lang(Some("en-US")), "en");
        assert_eq!(normalize_ui_lang(Some("EN_GB")), "en");
        assert_eq!(normalize_ui_lang(Some("  en  ")), "en");
        assert_eq!(normalize_ui_lang(Some("ru")), "ru");
        assert_eq!(normalize_ui_lang(Some("ru-RU")), "ru");
        assert_eq!(normalize_ui_lang(Some("")), "ru");
        assert_eq!(normalize_ui_lang(Some("   ")), "ru");
        assert_eq!(normalize_ui_lang(None), "ru");
    }

    #[test]
    fn test_resolve_ui_language_priority() {
        let tmp = std::env::temp_dir().join(format!("xaxix_i18n_test_{}", Uuid::new_v4().simple()));
        let cfg_dir = tmp.join("config");
        fs::create_dir_all(&cfg_dir).unwrap();
        let cfg = crate::downloader::WorkspaceConfig {
            workspace_path: tmp.to_string_lossy().to_string(),
            hardware_preset_id: "test".to_string(),
            comfy_port: 8188,
            llama_port: 8189,
            installed_components: Vec::new(),
            has_photo_stack: false,
            has_video_stack: false,
            is_installed: true,
            civitai_api_key: None,
            has_moody_v8: false,
            moody_model_filename: None,
            dev_qa_api_enabled: false,
            sage_attention_enabled: false,
            video_vae_int8_enabled: false,
            ui_language: Some("en".to_string()),
            llm_profile: None,
            watermark: Default::default(),
            eula_accepted_version: None,
            created_at: "2026-12-26T00:00:00Z".to_string(),
            updated_at: "2026-12-26T00:00:00Z".to_string(),
        };
        let cfg_path = cfg_dir.join("settings.json");
        fs::write(&cfg_path, serde_json::to_string(&cfg).unwrap()).unwrap();

        let ws_str = tmp.to_string_lossy().to_string();
        // Explicit overrides workspace config
        assert_eq!(resolve_ui_language(Some("ru"), Some(&ws_str)), "ru");
        assert_eq!(resolve_ui_language(Some("en"), Some(&ws_str)), "en");
        // Falls back to workspace config
        assert_eq!(resolve_ui_language(None, Some(&ws_str)), "en");
        assert_eq!(resolve_ui_language(Some(""), Some(&ws_str)), "en");
        // Missing config file defaults to "ru" deterministically
        let missing = tmp.join("missing_ws");
        assert_eq!(
            resolve_ui_language(None, Some(&missing.to_string_lossy())),
            "ru"
        );

        let _ = fs::remove_dir_all(&tmp);
    }

    #[test]
    fn test_tr_helper() {
        assert_eq!(tr("ru", "Привет", "Hello"), "Привет");
        assert_eq!(tr("en", "Привет", "Hello"), "Hello");
        assert_eq!(tr("EN", "Да", "Yes"), "Yes");
        assert_eq!(tr("unknown", "Нет", "No"), "Нет");
        assert!(is_en("en"));
        assert!(!is_en("ru"));
    }
}
