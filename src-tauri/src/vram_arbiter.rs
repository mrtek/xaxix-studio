use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct VramBudgetRequest {
    /// "images" | "videos"
    pub section: String,
    /// "ideogram46" | "qwen_21" | "flux2_klein_9b" | "moss_mix" | "singularity_v2" | "10eros_turbo" | "char_swap" | "remaster_2k"
    pub engine: String,
    pub width: u32,
    pub height: u32,
    #[serde(default)]
    pub hires_fix: bool,
    #[serde(default)]
    pub hires_mode: Option<String>,
    #[serde(default)]
    pub duration_sec: Option<f64>,
    #[serde(default)]
    pub workspace_path: Option<String>,
    #[serde(default)]
    pub ui_language: Option<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct VramBudgetEstimate {
    /// "fits" | "offload" | "oom_risk"
    pub verdict: String,
    pub label_ru: String,
    pub required_gb: f64,
    pub effective_free_gb: f64,
    pub total_vram_gb: f64,
    pub ram_free_gb: f64,
    pub is_amd: bool,
    pub hint_ru: String,
    pub suggested_width: Option<u32>,
    pub suggested_height: Option<u32>,
    pub suggested_action_label: Option<String>,
}

fn round2(v: f64) -> f64 {
    (v * 100.0).round() / 100.0
}

fn round_mult_64(val: f64) -> u32 {
    (((val / 64.0).round() as u32).max(8)) * 64
}

pub fn evaluate_vram_budget(
    req: &VramBudgetRequest,
    total_vram_gb: f64,
    used_vram_gb: f64,
    ram_free_gb: f64,
    is_amd: bool,
    own_unloadable_gb: f64,
) -> VramBudgetEstimate {
    let total = total_vram_gb.max(0.0);
    let used = used_vram_gb.clamp(0.0, total);
    let ram_free = ram_free_gb.max(0.0);
    let reserve_gb = if is_amd { 2.0 } else { 1.5 };
    let usable_cap_gb = (total - reserve_gb).max(0.0);

    // `used_vram_gb` already includes OS/desktop VRAM, so avoid subtracting `reserve_gb` twice;
    // keep a small 0.5 GB live safety margin capped at `total - reserve_gb`.
    let free_vram_gb = (total - used).max(0.0);
    let effective_free_gb = usable_cap_gb
        .min((free_vram_gb + own_unloadable_gb.max(0.0) - 0.5).max(0.0));

    let w = req.width.max(256) as f64;
    let h = req.height.max(256) as f64;
    let mp = (w * h) / 1_000_000.0;
    let engine_low = req.engine.trim().to_ascii_lowercase();
    let is_video = req.section.trim().eq_ignore_ascii_case("videos");

    let required_gb = if is_video {
        let dur = req.duration_sec.unwrap_or(5.0).clamp(2.0, 15.0);
        let base = if engine_low.contains("int8_convrot") {
            21.0
        } else if engine_low.contains("prism_dmad") || engine_low.contains("prism") {
            15.9
        } else if engine_low.contains("singularity_v3") {
            13.7
        } else if engine_low.contains("10eros") {
            10.8
        } else if engine_low.contains("char_swap") || engine_low.contains("remaster") {
            13.0
        } else {
            12.0
        };
        base + (mp - 0.4).max(0.0) * 2.8 + (dur - 5.0).max(0.0) * 0.35
    } else {
        let base = if engine_low.contains("ideogram") {
            10.4
        } else if engine_low.contains("moss") {
            10.2
        } else if engine_low.contains("qwen") {
            9.8
        } else if engine_low.contains("flux") || engine_low == "base" {
            8.2
        } else {
            9.5
        };
        let res_extra = (mp - 1.0).max(0.0) * 0.75;
        let hires_extra = if req.hires_fix {
            let hm = req
                .hires_mode
                .as_deref()
                .unwrap_or("")
                .to_ascii_lowercase();
            if hm.contains("seedvr") {
                2.4
            } else {
                1.2
            }
        } else {
            0.0
        };
        base + res_extra + hires_extra
    };

    let offload_budget = (ram_free * 0.50).min(if is_amd { 10.0 } else { 14.0 });

    let ui_lang = crate::i18n::resolve_ui_language(
        req.ui_language.as_deref(),
        req.workspace_path.as_deref(),
    );
    let is_en = crate::i18n::is_en(ui_lang);

    let (verdict, label_ru, hint_ru, suggested_width, suggested_height, suggested_action_label) =
        if required_gb <= effective_free_gb {
            (
                "fits",
                crate::i18n::tr(ui_lang, "Влезет в VRAM", "Fits in VRAM"),
                if is_en {
                    format!("Enough VRAM with {:.1} GB headroom for the system.", reserve_gb)
                } else {
                    format!("Достаточно памяти с запасом {:.1} ГБ под систему.", reserve_gb)
                },
                None,
                None,
                None,
            )
        } else if required_gb <= effective_free_gb + offload_budget {
            (
                "offload",
                crate::i18n::tr(ui_lang, "С выгрузкой в RAM", "RAM offload"),
                if is_en {
                    format!(
                        "Part of the weights will offload to RAM (~{:.1} GB free) — generation will succeed, slightly slower.",
                        ram_free
                    )
                } else {
                    format!(
                        "Часть весов уйдёт в RAM (свободно ~{:.1} ГБ) — генерация пройдёт, но немного медленнее.",
                        ram_free
                    )
                },
                None,
                None,
                None,
            )
        } else if is_video {
            let (sw, sh) = if h > w { (480, 832) } else { (832, 480) };
            (
                "oom_risk",
                crate::i18n::tr(ui_lang, "Риск OOM", "OOM risk"),
                if is_en {
                    format!(
                        "Not enough VRAM/RAM (~{:.1} GB needed). Lower resolution or duration.",
                        required_gb
                    )
                } else {
                    format!(
                        "Не хватает VRAM/RAM (нужно ~{:.1} ГБ). Снизьте разрешение или длительность.",
                        required_gb
                    )
                },
                Some(sw),
                Some(sh),
                Some(
                    crate::i18n::tr(ui_lang, "Снизить до 480p", "Lower to 480p").to_string(),
                ),
            )
        } else if req.hires_fix {
            (
                "oom_risk",
                crate::i18n::tr(ui_lang, "Риск OOM", "OOM risk"),
                if is_en {
                    format!(
                        "Not enough VRAM/RAM for 2× upscale (~{:.1} GB needed). Disable upscale.",
                        required_gb
                    )
                } else {
                    format!(
                        "Не хватает VRAM/RAM для 2× апскейла (нужно ~{:.1} ГБ). Выключите апскейл.",
                        required_gb
                    )
                },
                None,
                None,
                Some(
                    crate::i18n::tr(ui_lang, "Выключить 2× апскейл", "Disable 2× upscale")
                        .to_string(),
                ),
            )
        } else if mp > 1.5 {
            let scale = (1.05 / mp).sqrt();
            let sw = round_mult_64(w * scale);
            let sh = round_mult_64(h * scale);
            (
                "oom_risk",
                crate::i18n::tr(ui_lang, "Риск OOM", "OOM risk"),
                if is_en {
                    format!(
                        "Resolution is too high (~{:.1} GB needed). Recommended: {sw}×{sh}.",
                        required_gb
                    )
                } else {
                    format!(
                        "Слишком высокое разрешение (нужно ~{:.1} ГБ). Рекомендуется {sw}×{sh}.",
                        required_gb
                    )
                },
                Some(sw),
                Some(sh),
                Some(if is_en {
                    format!("Lower to {sw}×{sh}")
                } else {
                    format!("Снизить до {sw}×{sh}")
                }),
            )
        } else {
            (
                "oom_risk",
                crate::i18n::tr(ui_lang, "Риск OOM", "OOM risk"),
                if is_en {
                    format!(
                        "Low free memory for this model (~{:.1} GB needed). Clear VRAM first.",
                        required_gb
                    )
                } else {
                    format!(
                        "Свободной памяти мало для этой модели (нужно ~{:.1} ГБ). Освободите VRAM.",
                        required_gb
                    )
                },
                None,
                None,
                None,
            )
        };

    VramBudgetEstimate {
        verdict: verdict.to_string(),
        label_ru: label_ru.to_string(),
        required_gb: round2(required_gb),
        effective_free_gb: round2(effective_free_gb),
        total_vram_gb: round2(total),
        ram_free_gb: round2(ram_free),
        is_amd,
        hint_ru,
        suggested_width,
        suggested_height,
        suggested_action_label,
    }
}

pub fn estimate_vram_budget_live(
    req: &VramBudgetRequest,
    comfy_running: bool,
    llama_running: bool,
) -> VramBudgetEstimate {
    let specs = crate::hardware::detect_hardware();
    let live = crate::hardware::get_live_hardware_stats();

    let total_vram_gb = live.vram_total_gb.unwrap_or(specs.gpu.vram_gb);
    let used_vram_gb = live.vram_used_gb.unwrap_or(0.0);
    let ram_free_gb = (specs.total_ram_gb
        - (specs.total_ram_gb * (live.ram_usage_percent as f64 / 100.0)))
    .max(0.0);
    let is_amd = specs.gpu.is_amd;

    let own_unloadable_gb = if comfy_running || llama_running {
        (used_vram_gb - 1.2).max(0.0) * 0.90
    } else {
        0.0
    };

    evaluate_vram_budget(
        req,
        total_vram_gb,
        used_vram_gb,
        ram_free_gb,
        is_amd,
        own_unloadable_gb,
    )
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_effective_free_buffer_formula() {
        let req = VramBudgetRequest {
            section: "images".to_string(),
            engine: "flux2_klein_9b".to_string(),
            width: 1024,
            height: 1024,
            hires_fix: false,
            hires_mode: None,
            duration_sec: None,
            workspace_path: None,
            ui_language: None,
        };
        // NVIDIA: 16 - 1.5 = 14.5 max usable; free=12 + unloadable=4 - 0.5 = 15.5 => min(14.5, 15.5) = 14.5
        let est = evaluate_vram_budget(&req, 16.0, 4.0, 24.0, false, 4.0);
        assert_eq!(est.effective_free_gb, 14.5);
        assert_eq!(est.verdict, "fits");
    }

    #[test]
    fn test_16gb_720p_8s_video_never_false_oom_idle_or_cached() {
        let req = VramBudgetRequest {
            section: "videos".to_string(),
            engine: "singularity_v2".to_string(),
            width: 1280,
            height: 736,
            hires_fix: false,
            hires_mode: None,
            duration_sec: Some(8.0),
            workspace_path: None,
            ui_language: None,
        };

        // 16 GB NVIDIA idle (7% VRAM used = ~1.1 GB)
        let nv_idle = evaluate_vram_budget(&req, 16.0, 1.1, 16.0, false, 0.0);
        assert!(nv_idle.effective_free_gb >= 14.0, "got {}", nv_idle.effective_free_gb);
        assert_ne!(nv_idle.verdict, "oom_risk");

        // 16 GB NVIDIA with ComfyUI weights cached (15.1 GB used, ~90% unloadable above 1.2 GB baseline)
        let unloadable_nv = (15.1_f64 - 1.2).max(0.0) * 0.90;
        let nv_cached = evaluate_vram_budget(&req, 16.0, 15.1, 12.0, false, unloadable_nv);
        assert!(nv_cached.effective_free_gb >= 12.5, "got {}", nv_cached.effective_free_gb);
        assert_ne!(nv_cached.verdict, "oom_risk");

        // 16 GB AMD RX 9070 idle & cached
        let amd_idle = evaluate_vram_budget(&req, 16.0, 1.2, 14.0, true, 0.0);
        assert!(amd_idle.effective_free_gb >= 13.5, "got {}", amd_idle.effective_free_gb);
        assert_ne!(amd_idle.verdict, "oom_risk");

        let unloadable_amd = (14.0_f64 - 1.2).max(0.0) * 0.90;
        let amd_cached = evaluate_vram_budget(&req, 16.0, 14.0, 14.0, true, unloadable_amd);
        assert_ne!(amd_cached.verdict, "oom_risk");

        // RTX 5060 Ti 16 GB (15.9 GB reported, idle 1.1 GB used) at 5s 1280×736 must fit cleanly
        let req_5s = VramBudgetRequest {
            duration_sec: Some(5.0),
            ..req
        };
        let nv_5s = evaluate_vram_budget(&req_5s, 15.9, 1.1, 16.0, false, 0.0);
        assert_eq!(nv_5s.verdict, "fits", "expected fits, got {} ({}/{})", nv_5s.verdict, nv_5s.required_gb, nv_5s.effective_free_gb);
    }

    #[test]
    fn test_fits_on_16gb_1024x1024() {
        let req = VramBudgetRequest {
            section: "images".to_string(),
            engine: "ideogram46".to_string(),
            width: 1024,
            height: 1024,
            hires_fix: false,
            hires_mode: None,
            duration_sec: None,
            workspace_path: None,
            ui_language: None,
        };
        let est = evaluate_vram_budget(&req, 16.0, 1.5, 16.0, false, 0.0);
        assert_eq!(est.verdict, "fits");
        assert!(est.suggested_action_label.is_none());
    }

    #[test]
    fn test_oom_risk_on_8gb_8mp_seedvr2() {
        let req = VramBudgetRequest {
            section: "images".to_string(),
            engine: "ideogram46".to_string(),
            width: 2880,
            height: 2880,
            hires_fix: true,
            hires_mode: Some("seedvr2_2x".to_string()),
            duration_sec: None,
            workspace_path: None,
            ui_language: None,
        };
        let est = evaluate_vram_budget(&req, 8.0, 1.5, 8.0, false, 0.0);
        assert_eq!(est.verdict, "oom_risk");
        assert_eq!(
            est.suggested_action_label.as_deref(),
            Some("Выключить 2× апскейл")
        );
    }

    #[test]
    fn test_oom_risk_amd_16gb_heavy_video() {
        let req = VramBudgetRequest {
            section: "videos".to_string(),
            engine: "char_swap".to_string(),
            width: 1920,
            height: 1080,
            hires_fix: false,
            hires_mode: None,
            duration_sec: Some(12.0),
            workspace_path: None,
            ui_language: None,
        };
        let est = evaluate_vram_budget(&req, 16.0, 4.0, 10.0, true, 0.0);
        assert_eq!(est.verdict, "oom_risk");
        assert_eq!(est.suggested_width, Some(832));
        assert_eq!(est.suggested_height, Some(480));
        assert_eq!(
            est.suggested_action_label.as_deref(),
            Some("Снизить до 480p")
        );
    }

    #[test]
    fn test_vram_arbiter_en_labels() {
        let fits_req = VramBudgetRequest {
            section: "images".to_string(),
            engine: "flux2_klein_9b".to_string(),
            width: 1024,
            height: 1024,
            hires_fix: false,
            hires_mode: None,
            duration_sec: None,
            workspace_path: None,
            ui_language: Some("en".to_string()),
        };
        let fits = evaluate_vram_budget(&fits_req, 16.0, 2.0, 24.0, false, 0.0);
        assert_eq!(fits.label_ru, "Fits in VRAM");

        let oom_req = VramBudgetRequest {
            section: "images".to_string(),
            engine: "ideogram46".to_string(),
            width: 2880,
            height: 2880,
            hires_fix: true,
            hires_mode: Some("seedvr2_2x".to_string()),
            duration_sec: None,
            workspace_path: None,
            ui_language: Some("en".to_string()),
        };
        let oom = evaluate_vram_budget(&oom_req, 8.0, 1.5, 8.0, false, 0.0);
        assert_eq!(oom.label_ru, "OOM risk");
        assert_eq!(
            oom.suggested_action_label.as_deref(),
            Some("Disable 2× upscale")
        );
    }
}
