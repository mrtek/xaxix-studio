use std::fs;
use std::path::Path;
use std::time::Duration;
use futures_util::StreamExt;
use serde::{Deserialize, Serialize};
use serde_json::Value;
use tauri::{AppHandle, Emitter};
use tokio_tungstenite::connect_async;
use tokio_tungstenite::tungstenite::Message;
use uuid::Uuid;

use crate::comfy_client::{
    extract_video_poster_with_bin, free_comfy_if_engine_switched, prepare_for_generation_from_app,
    ComfyClient, ComfyOutputImage,
};
use crate::director::{
    get_director_project, project_takes_dir, save_director_project, BibleAssetKind,
    ContinuityMode, DirectorProject, DirectorScene, DirectorTake, ProjectMode, ShotType,
};
use crate::downloader::{find_pih3_adapter_rel_path, resolve_ffmpeg_path};
use crate::hardware;
use crate::workflows_image::LoraSlot;
use crate::workflows_video::{
    align_minimax_dim, align_minimax_frame_count, build_i2v_workflow, build_ref2va_workflow,
    build_t2v_workflow, ensure_video_ambient_prompt, resolve_video_hardware_config,
    CommonVideoParams, VideoHardwareConfig,
};

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct DirectorRenderProgressPayload {
    pub project_id: String,
    pub scene_id: String,
    pub scene_index: usize,
    pub total_scenes: usize,
    pub phase: String,
    pub step: u32,
    pub total_steps: u32,
    pub percent: f32,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub preview: Option<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
pub struct ResolvedPictureSlot {
    pub path: String,
    pub asset_id: Option<String>,
    pub kind: Option<BibleAssetKind>,
    pub handle: String,
    pub display_name: String,
    pub slot_tag: String,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
pub struct ResolvedScenePictures {
    pub paths: Vec<String>,
    pub slot_labels: Vec<String>,
    #[serde(default)]
    pub slots: Vec<ResolvedPictureSlot>,
}

fn chrono_now_string() -> String {
    let now = std::time::SystemTime::now();
    let duration = now
        .duration_since(std::time::UNIX_EPOCH)
        .unwrap_or_default();
    let secs = duration.as_secs();
    let millis = duration.subsec_millis();

    let sec = (secs % 60) as u32;
    let min = ((secs / 60) % 60) as u32;
    let hour = ((secs / 3600) % 24) as u32;
    let mut days = (secs / 86400) as i64;

    let mut year = 1970;
    loop {
        let leap = (year % 4 == 0 && year % 100 != 0) || (year % 400 == 0);
        let days_in_year = if leap { 366 } else { 365 };
        if days < days_in_year {
            break;
        }
        days -= days_in_year;
        year += 1;
    }

    let leap = (year % 4 == 0 && year % 100 != 0) || (year % 400 == 0);
    let days_in_months = [
        31,
        if leap { 29 } else { 28 },
        31,
        30,
        31,
        30,
        31,
        31,
        30,
        31,
        30,
        31,
    ];

    let mut month = 1;
    for &dim in &days_in_months {
        if days < dim {
            break;
        }
        days -= dim;
        month += 1;
    }
    let day = (days + 1) as u32;

    format!("{year:04}-{month:02}-{day:02}T{hour:02}:{min:02}:{sec:02}.{millis:03}Z")
}

/// Build a structured MiniMax H3 `subject_definitions:` manifest using exact `BibleAssetKind` metadata
/// (never guessing asset kind from Russian display words).
pub fn inject_picture_role_manifest_slots(prompt: &str, slots: &[ResolvedPictureSlot]) -> String {
    if slots.is_empty() {
        return prompt.to_string();
    }
    let lower_p = prompt.to_ascii_lowercase();
    if lower_p.contains("subject_definitions:") || lower_p.contains("show the same single person") {
        return prompt.to_string();
    }

    let mut order: Vec<String> = Vec::new();
    let mut groups: std::collections::HashMap<
        String,
        (Option<BibleAssetKind>, String, String, Vec<usize>),
    > = std::collections::HashMap::new();

    for (idx, slot) in slots.iter().enumerate() {
        let label = if !slot.handle.trim().is_empty() {
            slot.handle.trim().to_string()
        } else if !slot.display_name.trim().is_empty() {
            slot.display_name.trim().to_string()
        } else {
            String::new()
        };
        let key = match slot.kind {
            Some(BibleAssetKind::Character) => format!(
                "char:{}",
                slot.asset_id
                    .as_deref()
                    .filter(|s| !s.is_empty())
                    .unwrap_or(&label)
                    .to_lowercase()
            ),
            Some(BibleAssetKind::Location) => format!(
                "loc:{}",
                slot.asset_id
                    .as_deref()
                    .filter(|s| !s.is_empty())
                    .unwrap_or(&label)
                    .to_lowercase()
            ),
            Some(BibleAssetKind::Prop) => format!(
                "prop:{}",
                slot.asset_id
                    .as_deref()
                    .filter(|s| !s.is_empty())
                    .unwrap_or(&label)
                    .to_lowercase()
            ),
            None => format!("manual:{idx}"),
        };
        if !groups.contains_key(&key) {
            order.push(key.clone());
            groups.insert(
                key.clone(),
                (slot.kind, label, slot.display_name.trim().to_string(), Vec::new()),
            );
        }
        if let Some(entry) = groups.get_mut(&key) {
            entry.3.push(idx + 1);
        }
    }

    let mut defs: Vec<String> = Vec::new();
    let mut subject_idx = 1usize;
    for key in order {
        if let Some((kind, handle_or_label, display_name, indices)) = groups.get(&key) {
            let pic_list = indices
                .iter()
                .map(|i| format!("<Picture {i}>"))
                .collect::<Vec<_>>()
                .join(" and ");
            let label = if !handle_or_label.is_empty() {
                handle_or_label.as_str()
            } else if !display_name.is_empty() {
                display_name.as_str()
            } else {
                "ref"
            };
            match kind {
                Some(BibleAssetKind::Character) => {
                    if indices.len() >= 2 {
                        defs.push(format!(
                            "<Subject {subject_idx}> ({label}): {pic_list} show the same single person; retention: fully preserved appearance and outfit from {pic_list} across all shots; ignore studio backdrop."
                        ));
                    } else {
                        defs.push(format!(
                            "<Subject {subject_idx}> ({label}) is the single person shown in {pic_list}; retention: fully preserved appearance and outfit from {pic_list} across all shots; ignore studio backdrop."
                        ));
                    }
                    subject_idx += 1;
                }
                Some(BibleAssetKind::Location) => {
                    let verb = if indices.len() >= 2 { "show" } else { "is" };
                    defs.push(format!(
                        "{pic_list} {verb} the consistent environment/location ({label}); retention: fully preserved architecture, lighting, and palette."
                    ));
                }
                Some(BibleAssetKind::Prop) => {
                    defs.push(format!(
                        "{pic_list} is the prop ({label}); retention: fully preserved shape, materials, and details."
                    ));
                }
                None => {
                    defs.push(format!("{pic_list} is an additional visual reference."));
                }
            }
        }
    }

    if defs.is_empty() {
        prompt.to_string()
    } else {
        format!("subject_definitions: {} Narrative: {}", defs.join(" "), prompt.trim())
    }
}

/// Bind `@handle` references inside `prompt` to the resolved `<Subject K>` (for characters)
/// or `<Picture M>` (for locations and props) slots before manifest injection.
pub fn bind_scene_prompt_handles_to_pictures(
    prompt: &str,
    resolved: &ResolvedScenePictures,
) -> String {
    if resolved.slots.is_empty() || !prompt.contains('@') {
        return prompt.to_string();
    }

    // Build deterministic handle -> replacement list (longest handles first to avoid prefix collision)
    let mut replacements: Vec<(String, String)> = Vec::new();
    let mut seen_chars: Vec<String> = Vec::new();
    let mut seen_handles: std::collections::HashSet<String> = std::collections::HashSet::new();

    for (idx, slot) in resolved.slots.iter().enumerate() {
        let h = slot.handle.trim();
        if h.is_empty() {
            continue;
        }
        let normalized_handle = if h.starts_with('@') {
            h.to_string()
        } else {
            format!("@{h}")
        };
        let key_lower = normalized_handle.to_lowercase();
        match slot.kind {
            Some(BibleAssetKind::Character) => {
                let char_key = slot
                    .asset_id
                    .as_deref()
                    .filter(|s| !s.is_empty())
                    .unwrap_or(&normalized_handle)
                    .to_lowercase();
                let subj_num = if let Some(pos) = seen_chars.iter().position(|x| x == &char_key) {
                    pos + 1
                } else {
                    seen_chars.push(char_key);
                    seen_chars.len()
                };
                if seen_handles.insert(key_lower.clone()) {
                    replacements.push((key_lower, format!("<Subject {subj_num}>")));
                }
            }
            Some(BibleAssetKind::Location) | Some(BibleAssetKind::Prop) => {
                if seen_handles.insert(key_lower.clone()) {
                    replacements.push((key_lower, format!("<Picture {}>", idx + 1)));
                }
            }
            None => {}
        }
    }

    replacements.sort_by(|a, b| b.0.len().cmp(&a.0.len()));

    let mut out = prompt.to_string();
    for (needle_lower, target) in replacements {
        let needle_chars: Vec<char> = needle_lower.chars().flat_map(|c| c.to_lowercase()).collect();
        if needle_chars.is_empty() {
            continue;
        }
        let hay_chars: Vec<(usize, char)> = out.char_indices().collect();
        let mut rebuilt = String::with_capacity(out.len());
        let mut i = 0usize;

        while i < hay_chars.len() {
            let left_ok = i == 0
                || (!hay_chars[i - 1].1.is_alphanumeric() && hay_chars[i - 1].1 != '_');
            if left_ok {
                let mut j = i;
                let mut n_idx = 0usize;
                let mut ok = true;
                while j < hay_chars.len() && n_idx < needle_chars.len() {
                    for ch in hay_chars[j].1.to_lowercase() {
                        if n_idx >= needle_chars.len() || ch != needle_chars[n_idx] {
                            ok = false;
                            break;
                        }
                        n_idx += 1;
                    }
                    if !ok {
                        break;
                    }
                    j += 1;
                }
                if ok && n_idx == needle_chars.len() {
                    let right_ok = j >= hay_chars.len()
                        || (!hay_chars[j].1.is_alphanumeric() && hay_chars[j].1 != '_');
                    if right_ok {
                        rebuilt.push_str(&target);
                        i = j;
                        continue;
                    }
                }
            }
            rebuilt.push(hay_chars[i].1);
            i += 1;
        }
        out = rebuilt;
    }

    // Remove leftover raw `@handle` tokens for Bible assets that have no uploaded image slot.
    out
}

/// Replaces or strips `@handle` tokens in `prompt` for Bible assets that do not have an uploaded
/// visual reference slot (e.g. `image_paths: []`), so raw handles never leak into ComfyUI.
pub fn strip_unresolved_asset_handles(
    prompt: &str,
    bible: &[crate::director::DirectorBibleAsset],
    resolved: &ResolvedScenePictures,
) -> String {
    if !prompt.contains('@') || bible.is_empty() {
        return prompt.to_string();
    }
    let resolved_handles: std::collections::HashSet<String> = resolved
        .slots
        .iter()
        .map(|s| {
            let h = s.handle.trim().to_lowercase();
            if h.starts_with('@') {
                h
            } else {
                format!("@{h}")
            }
        })
        .collect();

    let mut replacements: Vec<(String, String)> = Vec::new();
    for asset in bible {
        let raw_h = asset.handle.trim();
        let norm_h = if raw_h.is_empty() {
            format!("@{}", asset.id)
        } else if raw_h.starts_with('@') {
            raw_h.to_string()
        } else {
            format!("@{raw_h}")
        };
        let key_lower = norm_h.to_lowercase();
        if resolved_handles.contains(&key_lower) {
            continue;
        }
        let name = asset.name.trim();
        let replacement = if !name.is_empty()
            && !name.chars().any(|c| matches!(c, '\u{0400}'..='\u{04FF}'))
            && !name.contains('@')
        {
            name.to_string()
        } else {
            match asset.kind {
                BibleAssetKind::Character => "the character".to_string(),
                BibleAssetKind::Location => "the setting".to_string(),
                BibleAssetKind::Prop => "the object".to_string(),
            }
        };
        replacements.push((key_lower, replacement));
    }
    if replacements.is_empty() {
        return prompt.to_string();
    }
    replacements.sort_by(|a, b| b.0.len().cmp(&a.0.len()));

    let mut out = prompt.to_string();
    for (needle_lower, target) in replacements {
        let needle_chars: Vec<char> = needle_lower.chars().flat_map(|c| c.to_lowercase()).collect();
        if needle_chars.is_empty() {
            continue;
        }
        let hay_chars: Vec<(usize, char)> = out.char_indices().collect();
        let mut rebuilt = String::with_capacity(out.len());
        let mut i = 0usize;
        while i < hay_chars.len() {
            let left_ok = i == 0
                || (!hay_chars[i - 1].1.is_alphanumeric() && hay_chars[i - 1].1 != '_');
            if left_ok {
                let mut j = i;
                let mut n_idx = 0usize;
                let mut ok = true;
                while j < hay_chars.len() && n_idx < needle_chars.len() {
                    for ch in hay_chars[j].1.to_lowercase() {
                        if n_idx >= needle_chars.len() || ch != needle_chars[n_idx] {
                            ok = false;
                            break;
                        }
                        n_idx += 1;
                    }
                    if !ok {
                        break;
                    }
                    j += 1;
                }
                if ok && n_idx == needle_chars.len() {
                    let right_ok = j >= hay_chars.len()
                        || (!hay_chars[j].1.is_alphanumeric() && hay_chars[j].1 != '_');
                    if right_ok {
                        rebuilt.push_str(&target);
                        i = j;
                        continue;
                    }
                }
            }
            rebuilt.push(hay_chars[i].1);
            i += 1;
        }
        out = rebuilt;
    }

    while out.contains("  ") {
        out = out.replace("  ", " ");
    }
    out.replace(" .", ".").replace(" ,", ",").trim().to_string()
}

/// Cleans leaked track-analysis tags, parenthetical Cyrillic notes, and internal `"passport"` terms
/// from English Director prompts before sending them to translation or ComfyUI.
pub fn sanitize_director_prompt_en_leaks(prompt: &str) -> String {
    let mut s = prompt.trim().to_string();
    if s.is_empty() {
        return s;
    }

    // 1. Strip internal passport references
    for bad in [
        "from her passport",
        "from his passport",
        "from their passport",
        "from the passport",
        "in her passport",
        "in his passport",
        "in their passport",
        "in the passport",
        "her passport",
        "his passport",
        "their passport",
    ] {
        loop {
            let lower = s.to_ascii_lowercase();
            let Some(pos) = lower.find(bad) else {
                break;
            };
            s.replace_range(pos..pos + bad.len(), "");
        }
    }

    // 2. Strip parenthetical chunks containing energy stats or Cyrillic (e.g. "(энергия 21%)", "(energy 27%)", "(Проводка)", "(Ручная)")
    let mut out = String::with_capacity(s.len());
    let mut rest = s.as_str();
    while let Some(open) = rest.find('(') {
        out.push_str(&rest[..open]);
        let after = &rest[open + 1..];
        if let Some(close) = after.find(')') {
            let inner = &after[..close];
            let inner_low = inner.to_lowercase();
            let has_cyrillic = inner.chars().any(|c| matches!(c, '\u{0400}'..='\u{04FF}'));
            let is_energy = inner_low.contains("энерг") || inner_low.contains("energy");
            let is_service_cam = matches!(
                inner_low.trim(),
                "проводка" | "ручная" | "статика" | "наезд" | "отъезд" | "панорама" | "облёт" | "облет"
            );
            if has_cyrillic && (is_energy || is_service_cam || inner.trim().len() <= 24) {
                rest = &after[close + 1..];
                continue;
            }
            if is_energy && inner_low.contains('%') {
                rest = &after[close + 1..];
                continue;
            }
            out.push('(');
            out.push_str(inner);
            out.push(')');
            rest = &after[close + 1..];
        } else {
            out.push_str(&rest[open..]);
            rest = "";
            break;
        }
    }
    out.push_str(rest);

    // 3. Strip dangling section labels like "verse :" / "outro " right before stripped energy tags
    for sec in ["intro:", "verse:", "chorus:", "bridge:", "outro:", "Section:"] {
        loop {
            let lower = out.to_ascii_lowercase();
            let sec_low = sec.to_ascii_lowercase();
            let Some(pos) = lower.find(&sec_low) else {
                break;
            };
            // Only strip if followed by whitespace/end/dot
            let end = pos + sec.len();
            if end <= out.len() {
                out.replace_range(pos..end, "");
            } else {
                break;
            }
        }
    }

    // Also strip standalone leading section label if the entire string is just e.g. "verse " or "outro "
    let trimmed_low = out.trim().to_ascii_lowercase();
    for sec in ["intro", "verse", "chorus", "bridge", "outro"] {
        if trimmed_low == sec {
            return String::new();
        }
    }

    while out.contains("  ") {
        out = out.replace("  ", " ");
    }
    out.replace(" .", ".")
        .replace(" ,", ",")
        .replace("..", ".")
        .trim()
        .to_string()
}

/// Filters resolved picture metadata down to only the indices that were successfully read and uploaded.
pub fn filter_resolved_pictures_by_uploaded(
    resolved: &ResolvedScenePictures,
    uploaded_indices: &[usize],
) -> ResolvedScenePictures {
    let mut paths = Vec::with_capacity(uploaded_indices.len());
    let mut slot_labels = Vec::with_capacity(uploaded_indices.len());
    let mut slots = Vec::with_capacity(uploaded_indices.len());
    for &idx in uploaded_indices {
        if let Some(p) = resolved.paths.get(idx) {
            paths.push(p.clone());
        }
        if let Some(l) = resolved.slot_labels.get(idx) {
            slot_labels.push(l.clone());
        }
        if let Some(s) = resolved.slots.get(idx) {
            slots.push(s.clone());
        }
    }
    ResolvedScenePictures {
        paths,
        slot_labels,
        slots,
    }
}

/// Resolves up to 9 `<Picture 1..9>` reference image paths using a two-pass budget:
/// - **Pass 1 (guaranteed minimum):** 1 main photo per character -> 1 main photo of location -> 1 photo per prop -> 1 manual reference.
/// - **Pass 2 (fill remaining up to 9):** round-robin extra character panels (balanced cap: 4 for 1 char, 3 for 2 chars, 2 for 3+ chars; unused quota spills over), then extra location photos, remaining props, and remaining manual references.
/// - **Output grouping:** keeps all slots of each character contiguous (`<Picture 1..k>` = Char 1, etc.), then location, then props, then manual references.
pub fn resolve_scene_bible_pictures(
    workspace_path: &Path,
    project: &DirectorProject,
    scene: &DirectorScene,
) -> ResolvedScenePictures {
    const MAX_SLOTS: usize = crate::workflows_video::MAX_MINIMAX_H3_REF_IMAGES;

    // Load character cards once if any referenced character has a `character_card_id`
    let needs_cards = scene.character_ids.iter().any(|cid| {
        project
            .bible_assets
            .iter()
            .any(|a| &a.id == cid && a.character_card_id.is_some())
    });
    let cards = if needs_cards {
        crate::characters::list_characters(workspace_path.to_str().unwrap_or_default())
    } else {
        Vec::new()
    };

    let mut seen_paths: std::collections::HashSet<String> = std::collections::HashSet::new();
    let mut make_slot_if_unique = |p: &str,
                                   asset_id: Option<String>,
                                   kind: Option<BibleAssetKind>,
                                   handle: String,
                                   display_name: String,
                                   slot_tag: String|
     -> Option<ResolvedPictureSlot> {
        let trimmed = p.trim();
        if trimmed.is_empty() {
            return None;
        }
        let lower = trimmed.replace('\\', "/").to_lowercase();
        if !seen_paths.insert(lower) {
            return None;
        }
        Some(ResolvedPictureSlot {
            path: trimmed.to_string(),
            asset_id,
            kind,
            handle,
            display_name,
            slot_tag,
        })
    };

    // Strict reference scoping safety net:
    // - Include a prop ONLY when its @handle/name/id is mentioned in the scene prompt.
    // - When prompt mentions at least one listed character, drop unmentioned extra characters
    //   while always keeping `scene.speaker_id` for lipsync.
    let scene_text = format!(
        "{} {}",
        if !scene.prompt_en.trim().is_empty() {
            scene.prompt_en.as_str()
        } else {
            scene.prompt_raw.as_str()
        },
        scene.prompt_ru.as_deref().unwrap_or("")
    );
    let has_scene_text = !scene_text.trim().is_empty();

    let mut candidate_char_ids: Vec<&String> = scene.character_ids.iter().collect();
    if has_scene_text && candidate_char_ids.len() > 1 {
        let mentioned: Vec<bool> = candidate_char_ids
            .iter()
            .map(|cid| {
                project
                    .bible_assets
                    .iter()
                    .find(|a| &a.id == *cid && a.kind == BibleAssetKind::Character)
                    .map(|a| crate::director_planner::asset_mentioned_in_prompt(&scene_text, a))
                    .unwrap_or(false)
            })
            .collect();
        if mentioned.iter().any(|&m| m) {
            let speaker_opt = scene.speaker_id.as_deref();
            candidate_char_ids = candidate_char_ids
                .into_iter()
                .zip(mentioned.into_iter())
                .filter(|(cid, is_m)| {
                    *is_m || speaker_opt.is_some_and(|sp| sp.eq_ignore_ascii_case(cid.as_str()))
                })
                .map(|(cid, _)| cid)
                .collect();
        }
    }

    // Gather candidate pools
    let mut char_pools: Vec<Vec<ResolvedPictureSlot>> = Vec::new();
    for cid in candidate_char_ids {
        let Some(asset) = project
            .bible_assets
            .iter()
            .find(|a| &a.id == cid && a.kind == BibleAssetKind::Character)
        else {
            continue;
        };
        let handle = if asset.handle.trim().is_empty() {
            format!("@{}", asset.id)
        } else {
            asset.handle.trim().to_string()
        };
        let mut pool: Vec<ResolvedPictureSlot> = Vec::new();

        let mut used_card_panels = false;
        if let Some(ref card_id) = asset.character_card_id {
            if let Some(card) = cards.iter().find(|c| &c.id == card_id) {
                // Default to max 1 primary image per character in ref2va to prevent twin/clone spawning.
                let primary_panel = card
                    .panels
                    .iter()
                    .find(|p| !p.path.trim().is_empty());
                if let Some(panel) = primary_panel {
                    let slot_tag = if !panel.role.trim().is_empty() {
                        panel.role.clone()
                    } else if !panel.label_ru.trim().is_empty() {
                        panel.label_ru.clone()
                    } else {
                        "ref".to_string()
                    };
                    if let Some(sl) = make_slot_if_unique(
                        &panel.path,
                        Some(asset.id.clone()),
                        Some(BibleAssetKind::Character),
                        handle.clone(),
                        asset.name.clone(),
                        slot_tag,
                    ) {
                        pool.push(sl);
                    }
                } else if !card.image_path.trim().is_empty() {
                    if let Some(sl) = make_slot_if_unique(
                        &card.image_path,
                        Some(asset.id.clone()),
                        Some(BibleAssetKind::Character),
                        handle.clone(),
                        asset.name.clone(),
                        "sheet".to_string(),
                    ) {
                        pool.push(sl);
                    }
                }
                used_card_panels = !pool.is_empty();
            }
        }
        // Without a linked Character Card, `asset.image_paths` accumulates regenerations at index [0]
        // (newest active preview displayed in Step2ProjectBible UI). Never leak stale regenerations [1..].
        if !used_card_panels {
            if let Some(active_img) = asset.image_paths.iter().find(|p| !p.trim().is_empty()) {
                if let Some(sl) = make_slot_if_unique(
                    active_img,
                    Some(asset.id.clone()),
                    Some(BibleAssetKind::Character),
                    handle.clone(),
                    asset.name.clone(),
                    "ref".to_string(),
                ) {
                    pool.push(sl);
                }
            }
        }
        if !pool.is_empty() {
            char_pools.push(pool);
        }
    }

    let mut loc_pool: Vec<ResolvedPictureSlot> = Vec::new();
    if let Some(ref loc_id) = scene.location_id {
        if let Some(loc) = project
            .bible_assets
            .iter()
            .find(|a| &a.id == loc_id && a.kind == BibleAssetKind::Location)
        {
            let handle = if loc.handle.trim().is_empty() {
                format!("@{}", loc.id)
            } else {
                loc.handle.trim().to_string()
            };
            // Always pick ONLY the active preview image `[0]` (never stale regenerations).
            if let Some(active_img) = loc.image_paths.iter().find(|p| !p.trim().is_empty()) {
                if let Some(sl) = make_slot_if_unique(
                    active_img,
                    Some(loc.id.clone()),
                    Some(BibleAssetKind::Location),
                    handle.clone(),
                    loc.name.clone(),
                    "loc".to_string(),
                ) {
                    loc_pool.push(sl);
                }
            }
        }
    }

    let mut prop_pools: Vec<Vec<ResolvedPictureSlot>> = Vec::new();
    for prop_id in &scene.prop_ids {
        if let Some(prop) = project
            .bible_assets
            .iter()
            .find(|a| &a.id == prop_id && a.kind == BibleAssetKind::Prop)
        {
            if has_scene_text
                && !crate::director_planner::asset_mentioned_in_prompt(&scene_text, prop)
            {
                continue;
            }
            let handle = if prop.handle.trim().is_empty() {
                format!("@{}", prop.id)
            } else {
                prop.handle.trim().to_string()
            };
            let mut pool: Vec<ResolvedPictureSlot> = Vec::new();
            // Always pick ONLY the active preview image `[0]` (never stale regenerations).
            if let Some(active_img) = prop.image_paths.iter().find(|p| !p.trim().is_empty()) {
                if let Some(sl) = make_slot_if_unique(
                    active_img,
                    Some(prop.id.clone()),
                    Some(BibleAssetKind::Prop),
                    handle.clone(),
                    prop.name.clone(),
                    "prop".to_string(),
                ) {
                    pool.push(sl);
                }
            }
            if !pool.is_empty() {
                prop_pools.push(pool);
            }
        }
    }

    let mut manual_pool: Vec<ResolvedPictureSlot> = Vec::new();
    for manual in &scene.reference_assets {
        if let Some(sl) = make_slot_if_unique(
            manual,
            None,
            None,
            String::new(),
            "Референс".to_string(),
            "manual".to_string(),
        ) {
            manual_pool.push(sl);
        }
    }

    let mut char_picked: Vec<Vec<ResolvedPictureSlot>> = vec![Vec::new(); char_pools.len()];
    let mut loc_picked: Vec<ResolvedPictureSlot> = Vec::new();
    let mut prop_picked: Vec<Vec<ResolvedPictureSlot>> = vec![Vec::new(); prop_pools.len()];
    let mut manual_picked: Vec<ResolvedPictureSlot> = Vec::new();

    let mut char_cursor: Vec<usize> = vec![0; char_pools.len()];
    let mut loc_cursor = 0usize;
    let mut prop_cursor: Vec<usize> = vec![0; prop_pools.len()];
    let mut manual_cursor = 0usize;
    let mut total = 0usize;

    // ── Pass 1: guaranteed 1 main photo for every category ──
    for i in 0..char_pools.len() {
        if total >= MAX_SLOTS {
            break;
        }
        if char_cursor[i] < char_pools[i].len() {
            char_picked[i].push(char_pools[i][char_cursor[i]].clone());
            char_cursor[i] += 1;
            total += 1;
        }
    }
    if total < MAX_SLOTS && loc_cursor < loc_pool.len() {
        loc_picked.push(loc_pool[loc_cursor].clone());
        loc_cursor += 1;
        total += 1;
    }
    for i in 0..prop_pools.len() {
        if total >= MAX_SLOTS {
            break;
        }
        if prop_cursor[i] < prop_pools[i].len() {
            prop_picked[i].push(prop_pools[i][prop_cursor[i]].clone());
            prop_cursor[i] += 1;
            total += 1;
        }
    }
    if total < MAX_SLOTS && manual_cursor < manual_pool.len() {
        manual_picked.push(manual_pool[manual_cursor].clone());
        manual_cursor += 1;
        total += 1;
    }

    // ── Pass 2a: keep max 1 primary image per character by default in ref2va ──
    let soft_char_cap = if char_pools.is_empty() { 0 } else { 1 };
    while total < MAX_SLOTS {
        let mut progressed = false;
        for i in 0..char_pools.len() {
            if total >= MAX_SLOTS {
                break;
            }
            if char_picked[i].len() < soft_char_cap && char_cursor[i] < char_pools[i].len() {
                char_picked[i].push(char_pools[i][char_cursor[i]].clone());
                char_cursor[i] += 1;
                total += 1;
                progressed = true;
            }
        }
        if !progressed {
            break;
        }
    }

    // ── Pass 2b: spill unused character quota without exceeding total_char_budget ──
    let total_char_budget = char_pools.len() * soft_char_cap;
    let mut picked_chars_total: usize = char_picked.iter().map(Vec::len).sum();
    while total < MAX_SLOTS && picked_chars_total < total_char_budget {
        let mut progressed = false;
        for i in 0..char_pools.len() {
            if total >= MAX_SLOTS || picked_chars_total >= total_char_budget {
                break;
            }
            if char_cursor[i] < char_pools[i].len() {
                char_picked[i].push(char_pools[i][char_cursor[i]].clone());
                char_cursor[i] += 1;
                total += 1;
                picked_chars_total += 1;
                progressed = true;
            }
        }
        if !progressed {
            break;
        }
    }

    // ── Pass 2c: extra location frames, remaining props, remaining manual refs ──
    while total < MAX_SLOTS && loc_cursor < loc_pool.len() {
        loc_picked.push(loc_pool[loc_cursor].clone());
        loc_cursor += 1;
        total += 1;
    }
    while total < MAX_SLOTS {
        let mut progressed = false;
        for i in 0..prop_pools.len() {
            if total >= MAX_SLOTS {
                break;
            }
            if prop_cursor[i] < prop_pools[i].len() {
                prop_picked[i].push(prop_pools[i][prop_cursor[i]].clone());
                prop_cursor[i] += 1;
                total += 1;
                progressed = true;
            }
        }
        if !progressed {
            break;
        }
    }
    while total < MAX_SLOTS && manual_cursor < manual_pool.len() {
        manual_picked.push(manual_pool[manual_cursor].clone());
        manual_cursor += 1;
        total += 1;
    }

    // ── Final contiguous grouping: Char 1..N, Location, Props, Manual ──
    let mut slots: Vec<ResolvedPictureSlot> = Vec::with_capacity(total);
    for group in char_picked {
        slots.extend(group);
    }
    slots.extend(loc_picked);
    for group in prop_picked {
        slots.extend(group);
    }
    slots.extend(manual_picked);

    let paths: Vec<String> = slots.iter().map(|s| s.path.clone()).collect();
    let slot_labels: Vec<String> = slots
        .iter()
        .map(|s| match s.kind {
            Some(BibleAssetKind::Character) => format!("{} ({})", s.handle, s.slot_tag),
            Some(BibleAssetKind::Location) | Some(BibleAssetKind::Prop) => s.display_name.clone(),
            None => "Референс".to_string(),
        })
        .collect();

    ResolvedScenePictures {
        paths,
        slot_labels,
        slots,
    }
}

/// Extra runtime options resolved from the workspace for Director scene workflow generation.
pub const SEAMLESS_OVERLAP_FRAMES: u32 = 22;

#[derive(Debug, Clone, PartialEq)]
pub struct SeamlessSegmentPlan {
    pub index: usize,
    pub new_duration_sec: f64,
    pub overlap_frames: u32,
    pub total_gen_frames: u32,
    pub total_gen_sec: f64,
}

/// Plans sequential MiniMax H3 segments for seamless scene extension (`>10s` / `15s` / `20s`).
/// Segment 0 has `overlap_frames = 0`; segments `1..N` include a 22-frame overlap aligned to `17k + 5`.
pub fn plan_seamless_extension_segments(
    total_duration_sec: u32,
    max_seg_sec: u32,
) -> Vec<SeamlessSegmentPlan> {
    let cap = max_seg_sec.clamp(5, 10);
    let total = total_duration_sec.max(1);
    if total <= cap {
        let frames = align_minimax_frame_count(total);
        return vec![SeamlessSegmentPlan {
            index: 0,
            new_duration_sec: total as f64,
            overlap_frames: 0,
            total_gen_frames: frames,
            total_gen_sec: frames as f64 / 24.0,
        }];
    }
    let count = ((total + cap - 1) / cap) as usize;
    let chunk_sec = total as f64 / count as f64;
    let mut plans = Vec::with_capacity(count);
    for i in 0..count {
        let overlap = if i == 0 { 0 } else { SEAMLESS_OVERLAP_FRAMES };
        let gen_sec = chunk_sec + (overlap as f64 / 24.0);
        let frames = crate::workflows_video::align_minimax_frame_count_f64(gen_sec);
        plans.push(SeamlessSegmentPlan {
            index: i,
            new_duration_sec: chunk_sec,
            overlap_frames: overlap,
            total_gen_frames: frames,
            total_gen_sec: frames as f64 / 24.0,
        });
    }
    plans
}

#[derive(Debug, Clone, Default)]
pub struct DirectorWorkflowExtraOptions {
    pub pika_turbo_lora_path: Option<String>,
    pub upscaler_model_name: Option<String>,
    pub seedvr2_unet_name: Option<String>,
    pub codec_opsd_use_taeh3: bool,
    pub vram_gb: f64,
    pub uploaded_slots: Vec<ResolvedPictureSlot>,
    pub guide_clip: Option<crate::workflows_video::MiniMaxGuideClip>,
    pub lock_audio_start_sec: Option<f64>,
    pub pih3_use_dwd: bool,
}

/// Honest resolution mapping for `project.resolution_tier` (`"fast" | "standard" | "hd" | "fullhd"`)
/// with legacy aliases (`"480p"`, `"720p"`, `"max"`) aligned to MiniMax H3's 32px grid.
pub fn resolve_director_dimensions(
    aspect_ratio: &str,
    resolution_tier: Option<&str>,
    draft_mode: bool,
    vram_gb: f64,
) -> (u32, u32) {
    let tier = match resolution_tier
        .map(str::trim)
        .map(str::to_ascii_lowercase)
        .as_deref()
    {
        Some("fast") => "fast",
        Some("standard" | "480p") => "standard",
        Some("native_720p") => "native_720p",
        Some("hd" | "720p") => "hd",
        Some("fullhd" | "max") => "fullhd",
        _ => {
            if draft_mode {
                "standard"
            } else {
                "hd"
            }
        }
    };

    let (raw_w, raw_h) = match tier {
        "fast" => match aspect_ratio {
            "9:16" => (352, 640),
            "1:1" => (480, 480),
            _ => (640, 352),
        },
        "standard" => match aspect_ratio {
            "9:16" => (448, 768),
            "1:1" => (576, 576),
            _ => (768, 448),
        },
        "native_720p" => match aspect_ratio {
            "9:16" => (736, 1280),
            "1:1" => (960, 960),
            _ => (1280, 736),
        },
        "fullhd" => {
            if vram_gb >= 23.0 {
                match aspect_ratio {
                    "9:16" => (736, 1280),
                    "1:1" => (960, 960),
                    _ => (1280, 736),
                }
            } else {
                // Safe base resolution for <= 16 GB VRAM (upscaler lifts to 1080p when enabled)
                match aspect_ratio {
                    "9:16" => (512, 896),
                    "1:1" => (704, 704),
                    _ => (896, 512),
                }
            }
        }
        _ => {
            // "hd" (~720p budget adapted to VRAM)
            if vram_gb >= 23.0 {
                match aspect_ratio {
                    "9:16" => (576, 1024),
                    "1:1" => (768, 768),
                    _ => (1024, 576),
                }
            } else if vram_gb >= 15.0 {
                match aspect_ratio {
                    "9:16" => (512, 896),
                    "1:1" => (704, 704),
                    _ => (896, 512),
                }
            } else {
                match aspect_ratio {
                    "9:16" => (480, 832),
                    "1:1" => (640, 640),
                    _ => (832, 480),
                }
            }
        }
    };
    (align_minimax_dim(raw_w), align_minimax_dim(raw_h))
}

/// Builds a native MiniMax H3 workflow graph (`24 fps`, `17k + 5`) for a Director 2.0 scene.
/// Supports:
/// - `Ref2VA` (up to 9 `<Picture 1..9>`, optional `<Video 1>` / `<Audio 1>` for lipsync)
/// - `I2V` (continuation via extracted last frame of previous take)
/// - `T2V` (clean shot without references)
/// - `draft_mode` (`pi-H3` adapter on `T2V`/`I2V`, reduced res + 6 steps on `Ref2VA`)
pub fn build_director_scene_workflow_v2(
    project: &DirectorProject,
    scene: &DirectorScene,
    previous_take: Option<&DirectorTake>,
    hw_config: &VideoHardwareConfig,
    ref_images: &[String],
    ref_videos: &[(String, bool)],
    ref_audios: &[String],
    last_frame_image: Option<&str>,
    pih3_adapter_path: Option<&str>,
) -> Value {
    build_director_scene_workflow_v3(
        project,
        scene,
        previous_take,
        hw_config,
        ref_images,
        ref_videos,
        ref_audios,
        last_frame_image,
        pih3_adapter_path,
        None,
        None,
        &DirectorWorkflowExtraOptions::default(),
    )
}

/// Format explicit shot framing (`scene.shot_size`) and camera motion (`scene.camera_move`, falling back to `project.lookbook_camera`).
pub fn format_shot_framing_and_camera_en(
    shot_size: Option<&str>,
    camera_move: Option<&str>,
    lookbook_camera: &str,
) -> String {
    let mut parts: Vec<&str> = Vec::new();
    match shot_size
        .map(str::trim)
        .map(str::to_lowercase)
        .as_deref()
    {
        Some("крупный" | "close_up" | "close-up") => {
            parts.push("close-up framing showing face and expressive details");
        }
        Some("средний" | "medium") => {
            parts.push("medium shot framing waist-up");
        }
        Some("общий" | "wide") => {
            parts.push("wide establishing shot showing full environment");
        }
        Some("деталь" | "detail") => {
            parts.push("tight detail insert shot");
        }
        _ => {}
    }

    let cam_override = camera_move
        .map(str::trim)
        .map(str::to_lowercase);
    let cam_phrase = match cam_override.as_deref() {
        Some("статика" | "static") => Some("locked-off static tripod camera"),
        Some("наезд" | "push_in" | "push-in") => Some("slow deliberate push-in camera move"),
        Some("отъезд" | "pull_out" | "pull-out") => Some("smooth pull-out camera move"),
        Some("проводка" | "слежение" | "tracking") => Some("smooth tracking camera following the subject"),
        Some("панорама" | "pan") => Some("smooth horizontal pan camera move"),
        Some("облёт" | "облет" | "orbit") => Some("gentle orbiting camera move around the subject"),
        Some("ручная" | "handheld") => Some("intimate organic handheld camera with natural subtle sway"),
        _ => match lookbook_camera.trim().to_ascii_lowercase().as_str() {
            "handheld_live" | "handheld" => Some("intimate organic handheld camera with natural subtle sway"),
            "static_composed" | "locked_static" => Some("locked-off static tripod camera with composed balance"),
            "smooth_cinema" | "cinema" => Some("smooth stabilized cinema camera movement"),
            "dynamic_clip" | "dynamic_music" => Some("energetic kinetic music-video camera movement"),
            _ => None,
        },
    };
    if let Some(p) = cam_phrase {
        parts.push(p);
    }

    parts.join(", ")
}

/// Strips `subject_definitions:` and `<Picture N>`/`<Subject K>` reference tags from a prompt
/// when animating an approved static keyframe via MiniMax H3 `I2VA` (preserving `<Audio 1>` and `<d>...</d>`).
pub fn strip_ref_manifest_for_i2v_prompt(prompt: &str) -> String {
    let mut s = prompt.trim().to_string();
    if let Some(pos) = s.to_ascii_lowercase().find("narrative:") {
        if s.to_ascii_lowercase().starts_with("subject_definitions:") {
            s = s[pos + "narrative:".len()..].trim().to_string();
        }
    }
    for tok in [
        "[reference generation + audio reference]",
        "[reference generation]",
    ] {
        let low = s.to_ascii_lowercase();
        if let Some(i) = low.find(tok) {
            s.replace_range(i..i + tok.len(), "");
        }
    }
    // Remove leftover `<Picture N>` and `<Subject K>` tags
    for prefix in ["<Picture ", "<Subject "] {
        loop {
            let Some(start) = s.find(prefix) else { break };
            let rest = &s[start..];
            if let Some(rel_end) = rest.find('>') {
                s.replace_range(start..start + rel_end + 1, "");
            } else {
                break;
            }
        }
    }
    while s.contains("  ") {
        s = s.replace("  ", " ");
    }
    s.replace(" .", ".").replace(" ,", ",").trim().to_string()
}

/// Converts a Director scene prompt into a clean static-image prompt for Phase A (Keyframe-First).
pub fn prepare_keyframe_image_prompt(
    prompt_en: &str,
    prompt_raw: &str,
    resolved: &ResolvedScenePictures,
    engine: &str,
) -> String {
    let source = if !prompt_en.trim().is_empty() {
        prompt_en
    } else {
        prompt_raw
    };
    let mut s = strip_ref_manifest_for_i2v_prompt(source);
    for bad in [
        "<Audio 1>",
        "<Video 1>",
        "No subtitles, no on-screen text.",
        "non_diegetic_music: N/A.",
        "Lips closed, no singing, no speaking.",
    ] {
        let lower = s.to_ascii_lowercase();
        let needle = bad.to_ascii_lowercase();
        if let Some(pos) = lower.find(&needle) {
            if let Some(slice) = s.get(pos..pos + bad.len()) {
                let _ = slice;
                s.replace_range(pos..pos + bad.len(), "");
            }
        }
    }
    // Drop `Camera & framing: ... .` motion sentence if present at start
    if s.to_ascii_lowercase().starts_with("camera & framing:") {
        if let Some(dot) = s.find('.') {
            s = s[dot + 1..].trim().to_string();
        }
    }
    // Bind `@handle` tokens to `<imageN>` for Qwen-Image-2.1, or display name for other engines
    let is_qwen = engine.to_ascii_lowercase().contains("qwen");
    for (idx, slot) in resolved.slots.iter().enumerate() {
        let h = slot.handle.trim();
        if h.is_empty() {
            continue;
        }
        let with_at = if h.starts_with('@') {
            h.to_string()
        } else {
            format!("@{h}")
        };
        let replacement = if is_qwen {
            format!("<image{}>", idx + 1)
        } else if !slot.display_name.trim().is_empty() {
            slot.display_name.trim().to_string()
        } else {
            with_at.trim_start_matches('@').to_string()
        };
        s = s.replace(&with_at, &replacement);
    }
    while s.contains("  ") {
        s = s.replace("  ", " ");
    }
    let clean = s.replace(" .", ".").replace(" ,", ",").trim().to_string();
    if clean.is_empty() {
        "Cinematic photorealistic film still, natural lighting.".to_string()
    } else {
        clean
    }
}

/// Full director workflow builder with dedicated vocal-focus audio-latent lock (`lock_audio_filename`),
/// optional pre-resolved `seed_override`, and full workspace video options.
#[allow(clippy::too_many_arguments)]
pub fn build_director_scene_workflow_v3(
    project: &DirectorProject,
    scene: &DirectorScene,
    _previous_take: Option<&DirectorTake>,
    hw_config: &VideoHardwareConfig,
    ref_images: &[String],
    ref_videos: &[(String, bool)],
    ref_audios: &[String],
    last_frame_image: Option<&str>,
    pih3_adapter_path: Option<&str>,
    lock_audio_filename: Option<&str>,
    seed_override: Option<i64>,
    extra: &DirectorWorkflowExtraOptions,
) -> Value {
    let base_vram = if extra.vram_gb > 0.1 {
        extra.vram_gb
    } else if hw_config.supports_latent_upscaler {
        24.0
    } else {
        16.0
    };
    let (width, height) = resolve_director_dimensions(
        &project.aspect_ratio,
        project.resolution_tier.as_deref(),
        project.draft_mode,
        base_vram,
    );

    let fps = 24u32;
    let clamped_dur = scene.duration_sec.clamp(5, 15);
    let _frames = align_minimax_frame_count(clamped_dur);

    // Combine and deduplicate LoRAs: Project global LoRAs + Scene LoRAs
    let mut combined_loras: Vec<LoraSlot> = project.global_loras.clone();
    for lora in &scene.loras {
        if !combined_loras
            .iter()
            .any(|cl| cl.name.eq_ignore_ascii_case(&lora.name))
        {
            combined_loras.push(lora.clone());
        }
    }

    let mut raw_prompt = if !scene.prompt_en.trim().is_empty() {
        scene.prompt_en.clone()
    } else {
        scene.prompt_raw.clone()
    };
    raw_prompt = sanitize_director_prompt_en_leaks(&raw_prompt);

    let framing_cam = format_shot_framing_and_camera_en(
        scene.shot_size.as_deref(),
        scene.camera_move.as_deref(),
        &project.lookbook_camera,
    );
    if !framing_cam.is_empty()
        && !raw_prompt.to_ascii_lowercase().contains("camera & framing:")
    {
        raw_prompt = format!("Camera & framing: {framing_cam}. {}", raw_prompt.trim());
    }

    let suppress_gaze = crate::director_planner::should_suppress_face_gaze_directive(
        scene.shot_size.as_deref(),
        &raw_prompt,
        scene.prompt_ru.as_deref(),
    );
    let suppress_detail_lipsync = crate::director_planner::should_suppress_lipsync_for_detail_shot(
        scene.shot_size.as_deref(),
        &raw_prompt,
        scene.prompt_ru.as_deref(),
    );
    if suppress_gaze {
        raw_prompt = raw_prompt
            .replace("Engaged gaze, natural blink cadence.", "")
            .replace("Engaged gaze, natural blink cadence", "");
        while raw_prompt.contains("  ") {
            raw_prompt = raw_prompt.replace("  ", " ");
        }
        raw_prompt = raw_prompt.trim().to_string();
    }

    let use_keyframe_i2v = (project.keyframe_first_mode || scene.keyframe_path.is_some())
        && last_frame_image.is_some()
        && ref_images.is_empty();
    if use_keyframe_i2v {
        raw_prompt = strip_ref_manifest_for_i2v_prompt(&raw_prompt);
    }

    let is_music_clip = project.project_mode == ProjectMode::MusicClip;
    let has_any_audio = !ref_audios.is_empty()
        || lock_audio_filename.is_some_and(|s| !s.trim().is_empty());
    let is_lipsync = is_music_clip
        && scene.shot_type == ShotType::Lipsync
        && has_any_audio
        && !suppress_detail_lipsync;
    let wants_ref2va = !use_keyframe_i2v
        && (is_music_clip
            || scene.shot_type == ShotType::Lipsync
            || !ref_images.is_empty()
            || !ref_videos.is_empty()
            || !ref_audios.is_empty());

    let wants_i2v = use_keyframe_i2v
        || (!wants_ref2va
            && matches!(
                scene.continuity_mode,
                ContinuityMode::Context | ContinuityMode::ContextDrift
            )
            && last_frame_image.is_some());

    // Seamless continuation prompt when `<Video 1>` tail clip is attached
    if !ref_videos.is_empty()
        && matches!(
            scene.continuity_mode,
            ContinuityMode::Context | ContinuityMode::ContextDrift
        )
        && !raw_prompt.to_ascii_lowercase().contains("seamless single-take continuation")
    {
        raw_prompt = format!(
            "Target video is a seamless single-take continuation of <Video 1>. The first frame directly continues the final frame of <Video 1> with identical subject position, camera trajectory, motion momentum, lighting, and acoustic ambience without any cut. {}",
            raw_prompt.trim()
        );
    }

    // Audio & prompt conditioning: NEVER apply generic ambient room tone to Music Clips!
    let (enable_audio, prompt) = if is_music_clip {
        if is_lipsync {
            raw_prompt = crate::director_planner::sanitize_lipsync_articulation_prompt(&raw_prompt);
            let clean_lyrics = strip_lrc_timestamps(scene.lyrics_line.as_deref().unwrap_or(""));
            let mut active_chars: Vec<(String, String)> = Vec::new();
            if !extra.uploaded_slots.is_empty() {
                for slot in &extra.uploaded_slots {
                    if slot.kind != Some(BibleAssetKind::Character) {
                        continue;
                    }
                    let id_key = slot
                        .asset_id
                        .as_deref()
                        .filter(|s| !s.is_empty())
                        .unwrap_or(&slot.handle)
                        .to_string();
                    if active_chars.iter().any(|(k, _)| k.eq_ignore_ascii_case(&id_key)) {
                        continue;
                    }
                    let label = if !slot.handle.trim().is_empty() {
                        slot.handle.trim().to_string()
                    } else if !slot.display_name.trim().is_empty() {
                        slot.display_name.trim().to_string()
                    } else {
                        id_key.clone()
                    };
                    active_chars.push((id_key, label));
                }
            } else {
                for cid in &scene.character_ids {
                    if let Some(asset) = project.bible_assets.iter().find(|a| {
                        &a.id == cid
                            && a.kind == BibleAssetKind::Character
                            && (a.character_card_id.is_some() || !a.image_paths.is_empty())
                    }) {
                        let label = if !asset.handle.trim().is_empty() {
                            asset.handle.trim().to_string()
                        } else {
                            asset.name.trim().to_string()
                        };
                        active_chars.push((asset.id.clone(), label));
                    }
                }
            }
            let (singer_prefix, others_suffix) = if active_chars.len() >= 2 {
                let idx = scene
                    .speaker_id
                    .as_deref()
                    .and_then(|sp| active_chars.iter().position(|(k, _)| k.eq_ignore_ascii_case(sp)))
                    .unwrap_or(0);
                (
                    format!("<Subject {}> ({})", idx + 1, active_chars[idx].1),
                    " while other people in the frame do not sing.",
                )
            } else if active_chars.len() == 1 {
                (format!("<Subject 1> ({})", active_chars[0].1), ".")
            } else {
                ("The singer".to_string(), ".")
            };
            let directive = if !clean_lyrics.is_empty() {
                format!(
                    "{singer_prefix} sings the exact Russian lyrics in frame-accurate lip-sync with <Audio 1>: <d>[Russian] {clean_lyrics}</d>. Natural articulated lip movements with crisp bilabial and consonant closures (M, B, P, V, F), natural relaxed jaw motion and clear lip articulation, singing only during audible vocals and relaxing lips during pauses{others_suffix}"
                )
            } else {
                format!(
                    "{singer_prefix} sings in frame-accurate lip-sync with <Audio 1>. Natural articulated lip movements with crisp bilabial and consonant closures (M, B, P, V, F), natural relaxed jaw motion and clear lip articulation, singing only during audible vocals and relaxing lips during pauses{others_suffix}"
                )
            };
            let p = if raw_prompt.to_ascii_lowercase().contains("frame-accurate lip-sync") {
                raw_prompt
            } else {
                format!("{} {directive}", raw_prompt.trim())
            };
            (true, p)
        } else {
            let cleaned = sanitize_non_lipsync_prompt(&raw_prompt, suppress_detail_lipsync);
            (false, cleaned)
        }
    } else {
        (true, ensure_video_ambient_prompt(&raw_prompt, true))
    };

    let requested_steps = project.steps.unwrap_or(if project.draft_mode { 6 } else { 8 });
    // Respect explicit user step selection (`6` / `8` etc.) even when `draft_mode` is enabled.
    let use_pih3 = ((project.draft_mode && project.steps.is_none()) || requested_steps <= 4)
        && !wants_ref2va
        && !crate::workflows_video::is_baked_turbo_unet(&hw_config.unet_filename)
        && pih3_adapter_path.is_some();

    let steps = if use_pih3 {
        requested_steps.clamp(2, 4)
    } else if wants_ref2va {
        // Non-distilled Ref2VA needs >= 6 steps for crisp faces and reliable lipsync
        requested_steps.clamp(6, 16)
    } else if project.draft_mode && project.steps.is_none() {
        6
    } else {
        requested_steps.clamp(4, 16)
    };

    let resolved_seed = if let Some(ov) = seed_override {
        ov
    } else if project.seed_locked {
        scene
            .seed
            .unwrap_or_else(|| project.base_seed.unwrap_or(42).saturating_add(scene.order as i64))
    } else if let Some(s) = scene.seed {
        s
    } else {
        let raw_u = Uuid::new_v4().as_u128();
        ((raw_u % 2_147_483_646) as i64).max(1)
    };

    let exact_duration_seconds = scene
        .target_duration_sec
        .filter(|v| v.is_finite() && *v > 0.5)
        .map(|v| v.clamp(2.0, 15.0));

    let lock_audio_latent_filename = if is_lipsync {
        lock_audio_filename
            .map(|s| s.to_string())
            .or_else(|| ref_audios.first().cloned())
    } else {
        None
    };
    let lock_silent_audio_latent = is_music_clip && !is_lipsync;

    // Disable CodecOPSD extra on continuity shots and continuation segments to avoid TAEH3 color/detail shift across cuts
    let is_continuity = matches!(
        scene.continuity_mode,
        ContinuityMode::Context | ContinuityMode::ContextDrift
    ) || extra.guide_clip.is_some();
    let effective_codecopsd = project
        .codec_opsd_mode
        .clone()
        .filter(|m| m == "standard" || (m == "extra" && !is_continuity));

    let mapped_upscale_mode = match project
        .upscale_mode
        .as_deref()
        .map(str::trim)
        .map(str::to_ascii_lowercase)
        .as_deref()
    {
        Some("seedvr2" | "quality") => "quality",
        Some("rtx_vsr") => "rtx_vsr",
        _ => "fast",
    };

    let params = CommonVideoParams {
        prompt,
        prompt_ru: scene.prompt_ru.clone(),
        negative_prompt: None,
        width,
        height,
        duration_seconds: clamped_dur,
        fps,
        steps,
        cfg: 1.0,
        sampler: "euler".to_string(),
        scheduler: "simple".to_string(),
        seed: resolved_seed,
        enable_upscaler: project.use_latent_upscale && !project.draft_mode,
        upscale_mode: Some(mapped_upscale_mode.to_string()),
        upscaler_model_name: extra.upscaler_model_name.clone(),
        seedvr2_unet: extra.seedvr2_unet_name.clone(),
        enable_audio,
        selected_loras: combined_loras,
        model_filename: hw_config.unet_filename.clone(),
        codec_opsd_mode: effective_codecopsd,
        codec_opsd_use_taeh3: extra.codec_opsd_use_taeh3,
        pika_turbo_lora_path: if use_pih3 {
            None
        } else {
            extra.pika_turbo_lora_path.clone()
        },
        video_base_model: project.video_base_model.clone(),
        pih3_adapter_path: if use_pih3 {
            pih3_adapter_path.map(|s| s.to_string())
        } else {
            None
        },
        pih3_use_dwd: use_pih3 && extra.pih3_use_dwd,
        use_ref_audio_direct_output: is_lipsync,
        exact_duration_seconds,
        lock_audio_latent_filename,
        lock_audio_start_sec: extra.lock_audio_start_sec,
        lock_silent_audio_latent,
        ..CommonVideoParams::default()
    };

    let (mut wf, cond_node_id) = if wants_ref2va {
        (
            build_ref2va_workflow(&params, hw_config, ref_images, ref_videos, ref_audios),
            "220",
        )
    } else if wants_i2v {
        (
            build_i2v_workflow(&params, hw_config, last_frame_image.unwrap_or_default()),
            "103",
        )
    } else {
        (build_t2v_workflow(&params, hw_config), "36")
    };

    if let Some(ref guide) = extra.guide_clip {
        let mut effective_guide = guide.clone();
        if project.audio_mode == crate::director::AudioMode::GlobalMusicOnly
            || params.lock_audio_latent_filename.is_some()
            || params.lock_silent_audio_latent
        {
            effective_guide.include_audio = false;
        }
        if let Some(map) = wf.as_object_mut() {
            crate::workflows_video::attach_minimax_h3_add_guide(map, cond_node_id, &effective_guide);
        }
    }

    wf
}

/// Strips singing/lip-sync directives from non-lipsync MusicClip prompts so MiniMax H3
/// never hallucinates a singing mouth when lipsync is turned off.
pub fn sanitize_non_lipsync_prompt(prompt: &str, is_detail_shot: bool) -> String {
    let mut s = prompt.to_string();
    // Strip <d>...</d> blocks completely
    while let Some(start) = s.to_ascii_lowercase().find("<d>") {
        if let Some(rel_end) = s[start..].to_ascii_lowercase().find("</d>") {
            s.replace_range(start..start + rel_end + 4, " ");
        } else {
            s.truncate(start);
            break;
        }
    }
    for phrase in [
        "[reference generation + audio reference]",
        "<Audio 1>",
        "<audio 1>",
        "singing passionately",
        "singing to the camera",
        "singing directly to camera",
        "singing into the microphone",
        "singing into a microphone",
        "clear lip movement",
        "clear lip articulation",
        "frame-accurate lip-sync",
        "mouthing the lyrics",
        "mouthing lyrics",
        "mouthing words",
        "vocal performance",
        "lip-syncing",
        "lip syncing",
        "lip-sync",
        "lip sync",
        "singing",
        "sings",
    ] {
        loop {
            let lower = s.to_ascii_lowercase();
            let needle = phrase.to_ascii_lowercase();
            let Some(pos) = lower.find(&needle) else {
                break;
            };
            // Avoid mangling words that happen to contain "sings" (rare) — safe replace with space
            s.replace_range(pos..pos + phrase.len(), " ");
        }
    }
    let collapsed = s
        .split_whitespace()
        .collect::<Vec<_>>()
        .join(" ")
        .replace(" ,", ",")
        .replace(" .", ".")
        .replace(", ,", ",")
        .replace("..", ".");
    let trimmed = collapsed.trim().trim_end_matches(',').trim().to_string();
    if is_detail_shot {
        trimmed
    } else if trimmed.to_ascii_lowercase().contains("lips closed") {
        trimmed
    } else if trimmed.is_empty() {
        "Calm natural expression, lips closed, no singing, no speaking, no mouthing lyrics."
            .to_string()
    } else {
        format!(
            "{trimmed} Calm natural expression, lips closed, no singing, no speaking, no mouthing lyrics."
        )
    }
}

/// Probes the actual decoded video frame count via FFmpeg so `ImageFromBatch` anchors
/// the true tail frames of the previous segment instead of guessing from planned duration.
fn probe_video_frame_count(ffmpeg_bin: &Path, path: &Path) -> Option<u32> {
    let mut cmd = std::process::Command::new(ffmpeg_bin);
    #[cfg(target_os = "windows")]
    {
        use std::os::windows::process::CommandExt;
        cmd.creation_flags(0x0800_0000);
    }
    cmd.args(["-hide_banner", "-i"])
        .arg(path)
        .args(["-map", "0:v:0", "-c", "copy", "-f", "null", "-"]);
    let out = cmd.output().ok()?;
    let stderr = String::from_utf8_lossy(&out.stderr);
    let mut last_frame: Option<u32> = None;
    for part in stderr.split("frame=") {
        let trimmed = part.trim_start();
        let digits: String = trimmed.chars().take_while(|c| c.is_ascii_digit()).collect();
        if !digits.is_empty() {
            if let Ok(n) = digits.parse::<u32>() {
                last_frame = Some(n);
            }
        }
    }
    last_frame.filter(|&n| n >= SEAMLESS_OVERLAP_FRAMES)
}

/// Checks via FFmpeg probe whether a media file contains an audio stream.
fn segment_has_audio_stream(ffmpeg_bin: &Path, path: &Path) -> bool {
    let mut cmd = std::process::Command::new(ffmpeg_bin);
    #[cfg(target_os = "windows")]
    {
        use std::os::windows::process::CommandExt;
        cmd.creation_flags(0x0800_0000);
    }
    cmd.args(["-hide_banner", "-i"]).arg(path);
    match cmd.output() {
        Ok(out) => {
            let stderr = String::from_utf8_lossy(&out.stderr);
            stderr.lines().any(|l| l.contains("Audio:"))
        }
        Err(_) => false,
    }
}

/// Builds the FFmpeg `-filter_complex` expression for concatenating seamless extension segments.
/// Supports both audio+video (`has_audio = true`) and video-only (`has_audio = false`) streams.
pub fn build_seamless_concat_filter(overlap_frames_per_seg: &[u32], has_audio: bool) -> String {
    let mut filters = Vec::new();
    let mut concat_inputs = String::new();
    for (i, &ov_frames) in overlap_frames_per_seg.iter().enumerate() {
        let trim_start = ov_frames as f64 / 24.0;
        if ov_frames > 0 {
            filters.push(format!("[{i}:v]trim=start_frame={ov_frames},setpts=PTS-STARTPTS[v{i}]"));
            if has_audio {
                filters.push(format!("[{i}:a]atrim=start={trim_start:.6},asetpts=PTS-STARTPTS[a{i}]"));
            }
        } else {
            filters.push(format!("[{i}:v]setpts=PTS-STARTPTS[v{i}]"));
            if has_audio {
                filters.push(format!("[{i}:a]asetpts=PTS-STARTPTS[a{i}]"));
            }
        }
        if has_audio {
            concat_inputs.push_str(&format!("[v{i}][a{i}]"));
        } else {
            concat_inputs.push_str(&format!("[v{i}]"));
        }
    }
    let count = overlap_frames_per_seg.len();
    if has_audio {
        filters.push(format!("{concat_inputs}concat=n={count}:v=1:a=1[vout][aout]"));
    } else {
        filters.push(format!("{concat_inputs}concat=n={count}:v=1:a=0[vout]"));
    }
    filters.join(";")
}

/// Concatenates seamless extension segments using FFmpeg, trimming the overlapping head
/// frames (`overlap_frames / 24.0` s) from segments `1..N` so transitions never duplicate frames.
/// Writes to a temporary file first and renames atomically so broken MP4s are never left behind.
pub fn concat_seamless_extension_segments(
    ffmpeg_bin: &Path,
    segment_paths: &[std::path::PathBuf],
    overlap_frames_per_seg: &[u32],
    out_path: &Path,
) -> Result<(), String> {
    if segment_paths.is_empty() {
        return Err("Нет сегментов для бесшовной склейки.".to_string());
    }
    for (i, p) in segment_paths.iter().enumerate() {
        let ok = p.is_file() && fs::metadata(p).map(|m| m.len() > 1024).unwrap_or(false);
        if !ok {
            let msg = format!(
                "Сегмент {} ({}) отсутствует или повреждён перед склейкой.",
                i,
                p.display()
            );
            crate::logger::AppLogger::error("director", &msg);
            return Err(msg);
        }
    }
    if segment_paths.len() == 1 && overlap_frames_per_seg.first().copied().unwrap_or(0) == 0 {
        fs::copy(&segment_paths[0], out_path)
            .map_err(|e| format!("Не удалось скопировать сегмент: {e}"))?;
        return Ok(());
    }

    let all_have_audio = segment_paths
        .iter()
        .all(|p| segment_has_audio_stream(ffmpeg_bin, p));
    let overlaps: Vec<u32> = (0..segment_paths.len())
        .map(|i| overlap_frames_per_seg.get(i).copied().unwrap_or(0))
        .collect();
    let filter_complex = build_seamless_concat_filter(&overlaps, all_have_audio);

    let tmp_out = out_path.with_extension("concat_tmp.mp4");
    let _ = fs::remove_file(&tmp_out);

    let mut cmd = std::process::Command::new(ffmpeg_bin);
    #[cfg(target_os = "windows")]
    {
        use std::os::windows::process::CommandExt;
        cmd.creation_flags(0x0800_0000);
    }
    cmd.arg("-y");
    for p in segment_paths {
        cmd.arg("-i").arg(p);
    }
    cmd.args(["-filter_complex", &filter_complex, "-map", "[vout]"]);
    if all_have_audio {
        cmd.args(["-map", "[aout]"]);
    }
    cmd.args([
        "-c:v",
        "libx264",
        "-crf",
        "18",
        "-preset",
        "veryfast",
        "-pix_fmt",
        "yuv420p",
    ]);
    if all_have_audio {
        cmd.args(["-c:a", "aac", "-b:a", "192k"]);
    }
    cmd.arg(&tmp_out);

    let out = cmd
        .output()
        .map_err(|e| {
            let msg = format!("Не удалось запустить ffmpeg для бесшовной склейки: {e}");
            crate::logger::AppLogger::error("director", &msg);
            msg
        })?;
    let tmp_ok = out.status.success()
        && tmp_out.is_file()
        && fs::metadata(&tmp_out).map(|m| m.len() > 1024).unwrap_or(false);
    if !tmp_ok {
        let stderr = String::from_utf8_lossy(&out.stderr);
        let tail = stderr
            .lines()
            .rev()
            .take(12)
            .collect::<Vec<_>>()
            .into_iter()
            .rev()
            .collect::<Vec<_>>()
            .join(" | ");
        let _ = fs::remove_file(&tmp_out);
        let _ = fs::remove_file(out_path);
        let msg = format!(
            "Ошибка бесшовной склейки ffmpeg (audio={all_have_audio}): {}",
            if tail.is_empty() { "unknown" } else { &tail }
        );
        crate::logger::AppLogger::error("director", &msg);
        return Err(msg);
    }
    if let Err(e) = fs::rename(&tmp_out, out_path) {
        let _ = fs::copy(&tmp_out, out_path).map_err(|ce| {
            let _ = fs::remove_file(&tmp_out);
            format!("Не удалось сохранить итоговый файл склейки ({e} / {ce})")
        })?;
        let _ = fs::remove_file(&tmp_out);
    }
    Ok(())
}

/// Backward-compatible wrapper preserving the 4-argument signature.
pub fn build_director_scene_workflow(
    project: &DirectorProject,
    scene: &DirectorScene,
    previous_take: Option<&DirectorTake>,
    hw_config: &VideoHardwareConfig,
) -> Value {
    build_director_scene_workflow_v2(
        project,
        scene,
        previous_take,
        hw_config,
        &scene.reference_assets,
        &[],
        &[],
        None,
        None,
    )
}

/// Orchestrates rendering of a single director scene:
/// ensures VRAM safety (`llama.cpp` + engine switch), builds the native MiniMax H3 workflow,
/// saves the generated take and thumbnail, updates `project.json`.
pub(crate) fn should_enable_pih3_adapter(draft_mode: bool, steps: Option<u32>) -> bool {
    steps.map_or(draft_mode, |s| s <= 4)
}

pub async fn render_director_scene(
    workspace_path: &str,
    project_id: &str,
    scene_id: &str,
    app: Option<&AppHandle>,
) -> Result<DirectorTake, String> {
    // 1. Guaranteed VRAM safety: release llama.cpp and switch ComfyUI engine cleanly
    if let Some(app_handle) = app {
        let _ = prepare_for_generation_from_app(app_handle).await;
        free_comfy_if_engine_switched(app_handle, "video").await;
    }

    let base = Path::new(workspace_path);
    let mut project = get_director_project(workspace_path, project_id)?;

    // 2. Locate scene
    let scene_idx = project
        .scenes
        .iter()
        .position(|s| s.id == scene_id)
        .ok_or_else(|| format!("Сцена {scene_id} не найдена в проекте"))?;

    // 3. Find predecessor take if continuity requires context
    let scene_order = project.scenes[scene_idx].order;
    let scene_index = scene_idx + 1;
    let total_scenes = project.scenes.len();
    let previous_take: Option<DirectorTake> = project
        .scenes
        .iter()
        .filter(|s| s.order < scene_order)
        .max_by_key(|s| s.order)
        .and_then(|prev_scene| {
            if let Some(ref active_id) = prev_scene.active_take_id {
                prev_scene.takes.iter().find(|t| &t.id == active_id).cloned()
            } else {
                prev_scene.takes.last().cloned()
            }
        });

    // 4. Hardware preset resolution (mirroring commands.rs::generate_video)
    let specs = hardware::detect_hardware();
    let vram_gb = specs.gpu.vram_gb;
    let is_nvidia = specs.gpu.is_nvidia;
    let is_rtx50 = specs.gpu.supports_nvfp4 || specs.gpu.name.to_lowercase().contains("rtx 50");
    let mut hw_config = resolve_video_hardware_config(vram_gb, is_nvidia, is_rtx50);

    // 4a. Optional Fast Video VAE (INT8 ConvRot)
    let want_int8_vae = project.use_int8_vae.unwrap_or_else(|| {
        crate::downloader::load_workspace_config(workspace_path)
            .map(|c| c.video_vae_int8_enabled)
            .unwrap_or(false)
    });
    if want_int8_vae && crate::downloader::is_video_vae_int8_installed(workspace_path) {
        hw_config.video_vae_filename = crate::workflows_video::VIDEO_VAE_INT8.to_string();
    }

    // 4b. Video base model + Pika Flex Turbo 8-Step HD LoRA (graceful V3 -> V2 / PRISM -> 10Eros fallback)
    let ws_minimax_dir = base.join("models").join("minimax");
    let requested_video_model = project
        .video_base_model
        .as_deref()
        .map(str::trim)
        .map(str::to_ascii_lowercase);
    let (_resolved_slot_id, resolved_unet_fname) =
        crate::workflows_video::resolve_active_video_unet(
            &ws_minimax_dir,
            &specs.gpu,
            requested_video_model.as_deref(),
        );
    hw_config.unet_filename = resolved_unet_fname.to_string();

    let pika_turbo_lora_path: Option<String> =
        if crate::workflows_video::is_baked_turbo_unet(&hw_config.unet_filename) {
            None
        } else {
            let pika_rel = format!(
                "video_loras\\Pika-H3-Flex-Turbo\\{}",
                crate::workflows_video::PIKA_FLEX_TURBO_8STEP_HD_LORA
            );
            let pika_abs = base
                .join("loras")
                .join("video_loras")
                .join("Pika-H3-Flex-Turbo")
                .join(crate::workflows_video::PIKA_FLEX_TURBO_8STEP_HD_LORA);
            if pika_abs.is_file() {
                Some(pika_rel)
            } else {
                None
            }
        };

    // Real `auto_unload_text_encoder`: flush cached `qwen3vl_32b` weights on <= 36.5 GB RAM systems.
    if hw_config.auto_unload_text_encoder && specs.total_ram_gb <= 36.5 {
        crate::comfy_client::free_comfy_memory(app, 8188, true).await;
    }

    // 4c. Upscaler models & CodecOPSD TAEH3
    let want_seedvr2 = project.use_latent_upscale
        && matches!(
            project.upscale_mode.as_deref(),
            Some("seedvr2" | "quality")
        );
    let (resolved_upscaler, resolved_seedvr2_unet) = crate::commands::resolve_upscaler_models(
        base,
        &specs.preset.seedvr2_unet,
        want_seedvr2,
    );
    let codec_opsd_use_taeh3 = project.codec_opsd_mode.as_deref() == Some("extra")
        && crate::downloader::is_taeh3_installed(workspace_path);

    let mut extra_opts = DirectorWorkflowExtraOptions {
        pika_turbo_lora_path,
        upscaler_model_name: Some(resolved_upscaler),
        seedvr2_unet_name: resolved_seedvr2_unet,
        codec_opsd_use_taeh3,
        vram_gb,
        uploaded_slots: Vec::new(),
        guide_clip: None,
        lock_audio_start_sec: None,
        pih3_use_dwd: false,
    };

    // 4d. If the user edited the Russian description on Step 3 (clearing prompt_en), translate it now
    //     and immediately preserve Camera & framing + lipsync tags + save prompt_en to project.json.
    if project.scenes[scene_idx].prompt_en.trim().is_empty()
        && !project.scenes[scene_idx].prompt_raw.trim().is_empty()
    {
        let raw_clean = sanitize_director_prompt_en_leaks(&project.scenes[scene_idx].prompt_raw);
        let translated = crate::commands::translate_ru_to_en_if_needed(&raw_clean).await;
        let mut rebuilt = sanitize_director_prompt_en_leaks(&translated);
        if !rebuilt.trim().is_empty() {
            let framing_cam = format_shot_framing_and_camera_en(
                project.scenes[scene_idx].shot_size.as_deref(),
                project.scenes[scene_idx].camera_move.as_deref(),
                &project.lookbook_camera,
            );
            if !framing_cam.is_empty()
                && !rebuilt.to_ascii_lowercase().contains("camera & framing:")
            {
                rebuilt = format!("Camera & framing: {framing_cam}. {}", rebuilt.trim());
            }
            let suppress_detail = crate::director_planner::should_suppress_lipsync_for_detail_shot(
                project.scenes[scene_idx].shot_size.as_deref(),
                &rebuilt,
                project.scenes[scene_idx].prompt_ru.as_deref(),
            );
            if project.project_mode == ProjectMode::MusicClip
                && project.scenes[scene_idx].shot_type == ShotType::Lipsync
                && !suppress_detail
            {
                let low = rebuilt.to_ascii_lowercase();
                if !low.contains("[reference generation + audio reference]") {
                    rebuilt = format!("[reference generation + audio reference] {}", rebuilt.trim());
                }
                if !low.contains("<audio 1>") {
                    let speaker_label = project.scenes[scene_idx]
                        .speaker_id
                        .as_deref()
                        .or_else(|| project.scenes[scene_idx].character_ids.first().map(|s| s.as_str()))
                        .and_then(|cid| {
                            project.bible_assets.iter().find(|a| {
                                a.id.eq_ignore_ascii_case(cid) && a.kind == BibleAssetKind::Character
                            })
                        })
                        .map(|a| {
                            if !a.handle.trim().is_empty() {
                                a.handle.trim().to_string()
                            } else {
                                a.name.trim().to_string()
                            }
                        })
                        .unwrap_or_else(|| "The singer".to_string());
                    rebuilt = format!(
                        "{} {speaker_label} sings in sync with <Audio 1>.",
                        rebuilt.trim()
                    );
                }
            }
            project.scenes[scene_idx].prompt_en = rebuilt;
            let _ = save_director_project(workspace_path, project.clone());
        }
    }

    // 4e. Pre-resolve real seed ONCE so ComfyUI and DirectorTake.seed always match
    let effective_seed = if project.seed_locked {
        project.scenes[scene_idx]
            .seed
            .unwrap_or_else(|| {
                project
                    .base_seed
                    .unwrap_or(42)
                    .saturating_add(project.scenes[scene_idx].order as i64)
            })
    } else if let Some(s) = project.scenes[scene_idx].seed {
        s
    } else {
        let raw_u = Uuid::new_v4().as_u128();
        ((raw_u % 2_147_483_646) as i64).max(1)
    };

    // 5. Resolve Bible pictures, optional last frame, and fresh exact audio slice for lipsync
    let resolved_pics = resolve_scene_bible_pictures(base, &project, &project.scenes[scene_idx]);
    let mut ref_audios_local: Vec<String> = Vec::new();
    let suppress_detail_lipsync = crate::director_planner::should_suppress_lipsync_for_detail_shot(
        project.scenes[scene_idx].shot_size.as_deref(),
        &project.scenes[scene_idx].prompt_en,
        project.scenes[scene_idx].prompt_ru.as_deref(),
    );
    if project.scenes[scene_idx].shot_type == ShotType::Lipsync && !suppress_detail_lipsync {
        if project.project_mode == ProjectMode::MusicClip {
            if let Some(global_audio) = project.global_audio_path.clone() {
                if Path::new(&global_audio).is_file() {
                    let raw_target = project.scenes[scene_idx]
                        .target_duration_sec
                        .filter(|v| v.is_finite() && *v > 0.5)
                        .unwrap_or(project.scenes[scene_idx].duration_sec as f64);
                    let grid_frames = crate::workflows_video::align_minimax_frame_count_f64(raw_target);
                    let exact_grid_sec = grid_frames as f64 / 24.0;

                    let start_sec = project.scenes[scene_idx]
                        .audio_start_sec
                        .filter(|v| v.is_finite() && *v >= 0.0)
                        .unwrap_or_else(|| {
                            let cur_order = project.scenes[scene_idx].order;
                            let mut acc = project.clip_start_sec.unwrap_or(0.0).max(0.0);
                            for s in &project.scenes {
                                if s.order < cur_order {
                                    acc += s
                                        .target_duration_sec
                                        .filter(|v| v.is_finite() && *v > 0.2)
                                        .unwrap_or(s.duration_sec as f64);
                                }
                            }
                            acc
                        });

                    if let Ok(fresh_wav) = crate::director::slice_vocal_lipsync_audio_clip(
                        workspace_path,
                        project_id,
                        scene_id,
                        &global_audio,
                        start_sec,
                        start_sec + exact_grid_sec,
                    ) {
                        project.scenes[scene_idx].audio_clip_path = Some(fresh_wav.clone());
                        project.scenes[scene_idx].audio_start_sec = Some((start_sec * 100.0).round() / 100.0);
                        project.scenes[scene_idx].audio_end_sec =
                            Some(((start_sec + raw_target) * 100.0).round() / 100.0);
                        ref_audios_local.push(fresh_wav);
                    }
                }
            }
        }
        if ref_audios_local.is_empty() {
            if let Some(ref ap) = project.scenes[scene_idx].audio_clip_path {
                if Path::new(ap).exists() {
                    ref_audios_local.push(ap.clone());
                }
            }
        }
    }

    let (pih3_adapter, pih3_use_dwd) = if should_enable_pih3_adapter(project.draft_mode, project.steps)
    {
        if crate::workflows_video::is_baked_turbo_unet(&hw_config.unet_filename) {
            if let Some(clean_base) =
                crate::workflows_video::resolve_installed_primary_video_unet(
                    &ws_minimax_dir,
                    &specs.gpu,
                )
            {
                hw_config.unet_filename = clean_base.to_string();
                extra_opts.pika_turbo_lora_path = None;
                match find_pih3_adapter_rel_path(workspace_path, 4, is_nvidia) {
                    Some((p, is_dwd)) => (Some(p), is_dwd),
                    None => (None, false),
                }
            } else {
                (None, false)
            }
        } else {
            match find_pih3_adapter_rel_path(workspace_path, 4, is_nvidia) {
                Some((p, is_dwd)) => (Some(p), is_dwd),
                None => (None, false),
            }
        }
    } else {
        (None, false)
    };
    extra_opts.pih3_use_dwd = pih3_use_dwd;

    // 6. Setup takes destination
    let takes_dir = project_takes_dir(base, project_id);
    fs::create_dir_all(&takes_dir)
        .map_err(|e| format!("Failed to create takes directory {}: {e}", takes_dir.display()))?;

    let take_id = Uuid::new_v4().to_string();
    let video_filename = format!(
        "scene_{}_{}.mp4",
        &scene_id[..8.min(scene_id.len())],
        &take_id[..8]
    );
    let dest_video_path = takes_dir.join(&video_filename);

    // 7. Backend Execution (Genuine ComfyClient vs Safe Test Mock)
    let client = ComfyClient::new(None);
    let server_available = client.wait_until_available(6, 1500).await;
    let is_test_mock_env = std::env::var("XAXIX_MOCK_COMFY")
        .map(|v| v == "1" || v.eq_ignore_ascii_case("true"))
        .unwrap_or(false);

    if server_available {
        // Keyframe-First Phase B: if this scene has an approved/uploaded keyframe image on disk,
        // upload ONLY that keyframe and run MiniMax H3 I2VA (even if keyframe_first_mode was off).
        let keyframe_local_path: Option<String> = project.scenes[scene_idx]
            .keyframe_path
            .as_deref()
            .filter(|p| !p.trim().is_empty() && Path::new(p).is_file())
            .map(|s| s.to_string());

        let mut uploaded_refs: Vec<String> = Vec::new();
        let mut uploaded_indices: Vec<usize> = Vec::new();
        let mut uploaded_last_frame: Option<String> = None;
        let mut uploaded_ref_videos: Vec<(String, bool)> = Vec::new();

        if let Some(ref kf_path) = keyframe_local_path {
            if let Ok(bytes) = fs::read(kf_path) {
                let ext = Path::new(kf_path)
                    .extension()
                    .and_then(|s| s.to_str())
                    .unwrap_or("png");
                let fname = format!("director_kf_{}.{}", &scene_id[..8.min(scene_id.len())], ext);
                if let Ok(up) = client.upload_image(&fname, bytes, None, None).await {
                    uploaded_last_frame = Some(up.name);
                }
            }
        } else {
            // Standard Ref2VA path: upload Bible images
            for (idx, pic_path) in resolved_pics.paths.iter().enumerate() {
                if let Ok(bytes) = fs::read(pic_path) {
                    let ext = Path::new(pic_path)
                        .extension()
                        .and_then(|s| s.to_str())
                        .unwrap_or("png");
                    let fname = format!("director_ref_{}_{}.{}", &scene_id[..8.min(scene_id.len())], idx + 1, ext);
                    if let Ok(up) = client.upload_image(&fname, bytes, None, None).await {
                        uploaded_refs.push(up.name);
                        uploaded_indices.push(idx);
                    }
                }
            }
        }
        let uploaded_pics = filter_resolved_pictures_by_uploaded(&resolved_pics, &uploaded_indices);
        extra_opts.uploaded_slots = uploaded_pics.slots.clone();

        let mut uploaded_audios: Vec<String> = Vec::new();
        let mut uploaded_lock_audio: Option<String> = None;
        let ffmpeg_bin_for_prep = resolve_ffmpeg_path(base);
        for (idx, audio_path) in ref_audios_local.iter().enumerate() {
            if let Ok(bytes) = fs::read(audio_path) {
                let fname = format!("director_aud_{}_{}.wav", &scene_id[..8.min(scene_id.len())], idx + 1);
                if let Ok(up) = client.upload_image(&fname, bytes, Some("audio/wav"), None).await {
                    uploaded_audios.push(up.name);
                }
            }
            // Prepare vocal-bandpass pre-filtered WAV for the FIRST audio clip used in AV-latent lock
            if idx == 0 {
                let scene_short = &scene_id[..8.min(scene_id.len())];
                let vocal_wav = takes_dir.join(format!("vocal_{scene_short}.wav"));
                if prepare_vocal_focus_audio(&ffmpeg_bin_for_prep, Path::new(audio_path), &vocal_wav).is_ok()
                    && vocal_wav.exists()
                {
                    if let Ok(vbytes) = fs::read(&vocal_wav) {
                        let vname = format!("director_vocal_{scene_short}.wav");
                        if let Ok(vup) = client.upload_image(&vname, vbytes, Some("audio/wav"), None).await {
                            uploaded_lock_audio = Some(vup.name);
                        }
                    }
                }
            }
        }

        // Extract last frame (for I2V without Bible refs) OR last 1.8s tail clip (for Ref2VA `<Video 1>`)
        if keyframe_local_path.is_none()
            && matches!(
                project.scenes[scene_idx].continuity_mode,
                ContinuityMode::Context | ContinuityMode::ContextDrift
            )
        {
            if let Some(ref prev) = previous_take {
                let ffmpeg_bin = resolve_ffmpeg_path(base);
                let prev_id_short = &prev.id[..8.min(prev.id.len())];
                if !uploaded_refs.is_empty() {
                    let tail_path = takes_dir.join(format!("tail_{prev_id_short}.mp4"));
                    if extract_video_tail_clip(&ffmpeg_bin, Path::new(&prev.video_path), &tail_path, 1.8).is_ok()
                        && tail_path.exists()
                    {
                        if let Ok(bytes) = fs::read(&tail_path) {
                            let fname = format!("director_tail_{prev_id_short}.mp4");
                            if let Ok(up) = client.upload_image(&fname, bytes, Some("video/mp4"), None).await {
                                uploaded_ref_videos.push((up.name, true));
                            }
                        }
                    }
                } else {
                    let lf_path = takes_dir.join(format!("last_frame_{prev_id_short}.png"));
                    if extract_video_last_frame(&ffmpeg_bin, Path::new(&prev.video_path), &lf_path).is_ok()
                        && lf_path.exists()
                    {
                        if let Ok(bytes) = fs::read(&lf_path) {
                            let fname = format!("director_lf_{prev_id_short}.png");
                            if let Ok(up) = client.upload_image(&fname, bytes, Some("image/png"), None).await {
                                uploaded_last_frame = Some(up.name);
                            }
                        }
                    }
                }
            }
        }

        // Smart sharp `look` frame selection between neighboring independent shots in the same location
        let same_location_as_prev = scene_idx > 0
            && project.scenes[scene_idx].location_id.is_some()
            && project.scenes[scene_idx - 1].location_id == project.scenes[scene_idx].location_id;
        let mut uploaded_pics_with_look = uploaded_pics;
        if keyframe_local_path.is_none()
            && project.scenes[scene_idx].continuity_mode == ContinuityMode::Shot
            && uploaded_refs.len() < 9
            && same_location_as_prev
        {
            if let Some(ref prev) = previous_take {
                let ffmpeg_bin = resolve_ffmpeg_path(base);
                let prev_id_short = &prev.id[..8.min(prev.id.len())];
                let look_path = takes_dir.join(format!("look_{prev_id_short}.png"));
                if select_best_tail_look_frame(&ffmpeg_bin, Path::new(&prev.video_path), &look_path).is_ok()
                    && look_path.exists()
                {
                    if let Ok(bytes) = fs::read(&look_path) {
                        let fname = format!("director_look_{prev_id_short}.png");
                        if let Ok(up) = client.upload_image(&fname, bytes, Some("image/png"), None).await {
                            uploaded_refs.push(up.name);
                            let slot_num = uploaded_refs.len();
                            uploaded_pics_with_look.paths.push(look_path.to_string_lossy().to_string());
                            uploaded_pics_with_look.slots.push(ResolvedPictureSlot {
                                path: look_path.to_string_lossy().to_string(),
                                asset_id: None,
                                kind: Some(BibleAssetKind::Location),
                                handle: "look_ref".to_string(),
                                display_name: "weak_reference: lighting, color palette & atmosphere continuity from previous shot ONLY (do NOT copy framing or pose)".to_string(),
                                slot_tag: format!("<Picture {slot_num}>"),
                            });
                            extra_opts.uploaded_slots = uploaded_pics_with_look.slots.clone();
                        }
                    }
                }
            }
        }
        let uploaded_pics = uploaded_pics_with_look;

        let mut scene_for_render = project.scenes[scene_idx].clone();
        if !uploaded_refs.is_empty() {
            scene_for_render.prompt_en =
                bind_scene_prompt_handles_to_pictures(&scene_for_render.prompt_en, &uploaded_pics);
            scene_for_render.prompt_en = strip_unresolved_asset_handles(
                &scene_for_render.prompt_en,
                &project.bible_assets,
                &uploaded_pics,
            );
            scene_for_render.prompt_en =
                inject_picture_role_manifest_slots(&scene_for_render.prompt_en, &uploaded_pics.slots);
        } else {
            scene_for_render.prompt_en = strip_unresolved_asset_handles(
                &scene_for_render.prompt_en,
                &project.bible_assets,
                &uploaded_pics,
            );
        }

        let mut uploaded_refs_no_look: Vec<String> = Vec::new();
        let mut uploaded_slots_no_look: Vec<ResolvedPictureSlot> = Vec::new();
        for (idx, r) in uploaded_refs.iter().enumerate() {
            let is_look = uploaded_pics
                .slots
                .get(idx)
                .map(|s| s.handle == "look_ref")
                .unwrap_or(false);
            if !is_look {
                uploaded_refs_no_look.push(r.clone());
                if let Some(slot) = uploaded_pics.slots.get(idx) {
                    uploaded_slots_no_look.push(slot.clone());
                }
            }
        }

        let max_seg_sec = if !is_nvidia || vram_gb < 15.0 { 8 } else { 10 };
        let seg_plans = plan_seamless_extension_segments(scene_for_render.duration_sec, max_seg_sec);
        let include_guide_audio = project.audio_mode != crate::director::AudioMode::GlobalMusicOnly;
        let ffmpeg_bin_ext = resolve_ffmpeg_path(base);

        if seg_plans.len() > 1 {
            let mut seg_paths: Vec<std::path::PathBuf> = Vec::with_capacity(seg_plans.len());
            let mut seg_overlaps: Vec<u32> = Vec::with_capacity(seg_plans.len());
            let mut prev_seg_uploaded: Option<(String, u32)> = None;
            let mut cum_new_sec: f64 = 0.0;

            for seg in &seg_plans {
                let mut seg_scene = scene_for_render.clone();
                seg_scene.duration_sec = (seg.total_gen_sec.ceil() as u32).clamp(5, 15);
                seg_scene.target_duration_sec = Some(seg.total_gen_sec);
                let mut seg_extra = extra_opts.clone();
                let (seg_refs, seg_ref_videos, seg_last_frame) = if seg.index > 0 {
                    let (prev_fname, prev_frames) = prev_seg_uploaded.as_ref().ok_or_else(|| {
                        let msg = format!(
                            "Не удалось подготовить хвостовой гайд от сегмента {} для продолжения сцены {}.",
                            seg.index - 1,
                            scene_id
                        );
                        crate::logger::AppLogger::error("director", &msg);
                        msg
                    })?;
                    seg_extra.uploaded_slots = uploaded_slots_no_look.clone();
                    seg_extra.guide_clip = Some(crate::workflows_video::MiniMaxGuideClip {
                        video_filename: prev_fname.clone(),
                        prev_total_frames: *prev_frames,
                        include_audio: include_guide_audio,
                        fps: 24.0,
                    });
                    seg_extra.lock_audio_start_sec =
                        Some((cum_new_sec - (seg.overlap_frames as f64 / 24.0)).max(0.0));
                    let cont_prefix = "Seamless continuous motion continuation from the exact ending pose, hand position, and framing of the anchored guide frames at frame 0; continue naturally forward without resetting to an initial pose. ";
                    if !seg_scene
                        .prompt_en
                        .to_ascii_lowercase()
                        .contains("anchored guide frames at frame 0")
                    {
                        seg_scene.prompt_en =
                            format!("{cont_prefix}{}", seg_scene.prompt_en.trim());
                    }
                    (&uploaded_refs_no_look[..], &[][..], None)
                } else {
                    (
                        &uploaded_refs[..],
                        &uploaded_ref_videos[..],
                        uploaded_last_frame.as_deref(),
                    )
                };
                let seg_out = takes_dir.join(format!(
                    "ext_{}_{}_seg{}.mp4",
                    &scene_id[..8.min(scene_id.len())],
                    &take_id[..8],
                    seg.index
                ));
                let mut seg_graph = build_director_scene_workflow_v3(
                    &project,
                    &seg_scene,
                    previous_take.as_ref(),
                    &hw_config,
                    seg_refs,
                    seg_ref_videos,
                    &uploaded_audios,
                    seg_last_frame,
                    pih3_adapter.as_deref(),
                    uploaded_lock_audio.as_deref(),
                    Some(effective_seed.saturating_add(seg.index as i64)),
                    &seg_extra,
                );
                crate::loras::resolve_workflow_lora_paths(workspace_path, &mut seg_graph);
                execute_director_comfy_workflow(
                    &client,
                    seg_graph,
                    &seg_out,
                    base,
                    app,
                    project_id,
                    scene_id,
                    scene_index,
                    total_scenes,
                )
                .await?;

                if seg.index + 1 < seg_plans.len() {
                    let bytes = fs::read(&seg_out).map_err(|e| {
                        let msg = format!(
                            "Не удалось прочитать отрендеренный сегмент {} ({}): {e}",
                            seg.index,
                            seg_out.display()
                        );
                        crate::logger::AppLogger::error("director", &msg);
                        msg
                    })?;
                    let fname = format!(
                        "director_guide_{}_{}_{}.mp4",
                        &scene_id[..8.min(scene_id.len())],
                        &take_id[..8],
                        seg.index
                    );
                    let up = client
                        .upload_image(&fname, bytes, Some("video/mp4"), None)
                        .await
                        .map_err(|e| {
                            let msg = format!(
                                "Не удалось загрузить сегмент {} в ComfyUI для продолжения сцены: {e}",
                                seg.index
                            );
                            crate::logger::AppLogger::error("director", &msg);
                            msg
                        })?;
                    let actual_frames = probe_video_frame_count(&ffmpeg_bin_ext, &seg_out)
                        .unwrap_or(seg.total_gen_frames);
                    prev_seg_uploaded = Some((up.name, actual_frames));
                }
                cum_new_sec += seg.new_duration_sec;
                seg_paths.push(seg_out);
                seg_overlaps.push(seg.overlap_frames);
            }

            concat_seamless_extension_segments(&ffmpeg_bin_ext, &seg_paths, &seg_overlaps, &dest_video_path)?;
        } else {
            let mut single_extra = extra_opts.clone();
            let mut need_head_trim = false;
            if scene_for_render.continuity_mode == ContinuityMode::Extend {
                if let Some(ref prev) = previous_take {
                    if Path::new(&prev.video_path).is_file() {
                        if let Ok(bytes) = fs::read(&prev.video_path) {
                            let prev_id_short = &prev.id[..8.min(prev.id.len())];
                            let fname = format!("director_extend_{prev_id_short}.mp4");
                            if let Ok(up) = client
                                .upload_image(&fname, bytes, Some("video/mp4"), None)
                                .await
                            {
                                let prev_frames = align_minimax_frame_count(prev.duration_sec);
                                single_extra.guide_clip = Some(crate::workflows_video::MiniMaxGuideClip {
                                    video_filename: up.name,
                                    prev_total_frames: prev_frames,
                                    include_audio: include_guide_audio,
                                    fps: 24.0,
                                });
                                need_head_trim = true;
                            }
                        }
                    }
                }
            }

            let raw_out = if need_head_trim {
                takes_dir.join(format!("ext_raw_{}.mp4", &take_id[..8]))
            } else {
                dest_video_path.clone()
            };

            let mut graph = build_director_scene_workflow_v3(
                &project,
                &scene_for_render,
                previous_take.as_ref(),
                &hw_config,
                &uploaded_refs,
                &uploaded_ref_videos,
                &uploaded_audios,
                uploaded_last_frame.as_deref(),
                pih3_adapter.as_deref(),
                uploaded_lock_audio.as_deref(),
                Some(effective_seed),
                &single_extra,
            );
            crate::loras::resolve_workflow_lora_paths(workspace_path, &mut graph);

            execute_director_comfy_workflow(
                &client,
                graph,
                &raw_out,
                base,
                app,
                project_id,
                scene_id,
                scene_index,
                total_scenes,
            )
            .await?;

            if need_head_trim {
                concat_seamless_extension_segments(
                    &ffmpeg_bin_ext,
                    &[raw_out],
                    &[SEAMLESS_OVERLAP_FRAMES],
                    &dest_video_path,
                )?;
            }
        }
    } else if is_test_mock_env {
        let duration_sec = project.scenes[scene_idx].duration_sec;
        let ffmpeg_bin = resolve_ffmpeg_path(base);
        generate_test_video_file(&ffmpeg_bin, &dest_video_path, duration_sec, &project.aspect_ratio)?;
    } else {
        return Err("ComfyUI сервер недоступен по адресу 127.0.0.1:8188. Запустите ComfyUI перед рендером сцены.".to_string());
    }

    // 8. Thumbnail extraction
    let thumb_filename = format!(
        "scene_{}_{}_thumb.png",
        &scene_id[..8.min(scene_id.len())],
        &take_id[..8]
    );
    let dest_thumb_path = takes_dir.join(&thumb_filename);
    let ffmpeg_bin = resolve_ffmpeg_path(base);
    let thumbnail_path = if extract_video_poster_with_bin(&ffmpeg_bin, &dest_video_path, &dest_thumb_path).is_ok()
        && dest_thumb_path.exists()
    {
        Some(dest_thumb_path.to_string_lossy().to_string())
    } else {
        None
    };

    let duration_sec = project.scenes[scene_idx].duration_sec;
    let seed = effective_seed;
    let (probed_dur, _) = crate::director::probe_clip_media_info(base, &dest_video_path, duration_sec as f64);

    let take = DirectorTake {
        id: take_id.clone(),
        scene_id: scene_id.to_string(),
        video_path: dest_video_path.to_string_lossy().to_string(),
        seed,
        duration_sec,
        created_at: chrono_now_string(),
        thumbnail_path,
        is_draft: project.draft_mode,
        actual_duration_sec: if probed_dur > 0.2 { Some(probed_dur) } else { None },
    };

    // 9. Update scene takes and active pointer
    project.scenes[scene_idx].takes.push(take.clone());
    project.scenes[scene_idx].active_take_id = Some(take_id);

    // 10. Save project state & notify frontend live so cards update immediately
    save_director_project(workspace_path, project)?;

    // Release ComfyUI RAM cache & history after heavy Director video render (full unload if free RAM < 8 GB)
    if !is_test_mock_env {
        let mut sys = sysinfo::System::new();
        sys.refresh_memory();
        let avail_gb = sys.available_memory() as f64 / (1024.0 * 1024.0 * 1024.0);
        ComfyClient::new(None).clear_history().await;
        crate::comfy_client::free_comfy_memory(app, 8188, avail_gb < 8.0).await;
    }

    if let Some(app_handle) = app {
        let _ = app_handle.emit(
            "director-scene-completed",
            serde_json::json!({
                "project_id": project_id,
                "scene_id": scene_id,
            }),
        );
    }

    Ok(take)
}

/// Strip LRC timestamp tags like `[00:12.40]` or `[1:05]` from a lyrics line.
pub fn strip_lrc_timestamps(text: &str) -> String {
    let mut out = String::with_capacity(text.len());
    let mut rest = text.trim();
    while let Some(open) = rest.find('[') {
        out.push_str(&rest[..open]);
        let after = &rest[open + 1..];
        if let Some(close) = after.find(']') {
            let inside = after[..close].trim();
            let looks_like_ts = inside.contains(':')
                && inside
                    .chars()
                    .all(|c| c.is_ascii_digit() || c == ':' || c == '.');
            if looks_like_ts {
                rest = &after[close + 1..];
                continue;
            }
        }
        out.push('[');
        rest = after;
    }
    out.push_str(rest);
    out.split_whitespace().collect::<Vec<_>>().join(" ")
}

/// Creates a vocal-bandpass + center-channel-focused WAV used strictly for driving
/// MiniMax H3 audio-latent lipsync lock (reduces stereo guitars & kick/bass false mouth openings).
fn prepare_vocal_focus_audio(ffmpeg_bin: &Path, src_wav: &Path, dest_wav: &Path) -> Result<(), String> {
    if !src_wav.exists() {
        return Err("Исходный аудиоклип не найден.".to_string());
    }
    let run_filter = |af: &str| -> Result<std::process::Output, String> {
        let mut cmd = std::process::Command::new(ffmpeg_bin);
        cmd.args([
            "-y",
            "-i",
            src_wav.to_str().unwrap_or_default(),
            "-af",
            af,
            "-ar",
            "48000",
            "-ac",
            "2",
            "-c:a",
            "pcm_s16le",
            dest_wav.to_str().unwrap_or_default(),
        ]);
        #[cfg(target_os = "windows")]
        {
            use std::os::windows::process::CommandExt;
            const CREATE_NO_WINDOW: u32 = 0x0800_0000;
            cmd.creation_flags(CREATE_NO_WINDOW);
        }
        cmd.output().map_err(|e| format!("Ошибка FFmpeg (vocal focus): {e}"))
    };

    let primary_af = "stereotools=mlev=1.0:slev=0.05,highpass=f=220,lowpass=f=3600,equalizer=f=1500:t=q:w=1.1:g=3,alimiter=limit=0.95";
    let out = run_filter(primary_af)?;
    if out.status.success() {
        return Ok(());
    }

    // Fallback for mono sources or FFmpeg builds without stereotools support
    let fallback_af = "pan=stereo|c0=0.5*c0+0.5*c1|c1=0.5*c0+0.5*c1,highpass=f=220,lowpass=f=3600,equalizer=f=1500:t=q:w=1.1:g=3,alimiter=limit=0.95";
    let fb_out = run_filter(fallback_af)?;
    if !fb_out.status.success() {
        let stderr = String::from_utf8_lossy(&fb_out.stderr);
        return Err(format!("FFmpeg не смог подготовить вокальный фильтр: {}", stderr.trim()));
    }
    Ok(())
}

/// Pure-Rust sharpness & exposure score for selecting the cleanest `look` continuity frame:
/// `ln(1 + Var(Laplacian(gray))) - |mean_luma - 127.5| / 127.5`.
pub fn score_look_frame_sharpness(gray: &image::GrayImage) -> f64 {
    let w = gray.width() as usize;
    let h = gray.height() as usize;
    if w < 3 || h < 3 {
        return -1e9;
    }
    let raw = gray.as_raw();
    let total_px = (w * h) as f64;
    let sum_luma: f64 = raw.iter().map(|&v| v as f64).sum();
    let mean_luma = sum_luma / total_px;

    let mut lap_sum = 0.0_f64;
    let mut lap_sq_sum = 0.0_f64;
    let mut count = 0.0_f64;
    for y in 1..(h - 1) {
        let row = y * w;
        for x in 1..(w - 1) {
            let center = raw[row + x] as f64;
            let lap = raw[row + x - 1] as f64
                + raw[row + x + 1] as f64
                + raw[row - w + x] as f64
                + raw[row + w + x] as f64
                - 4.0 * center;
            lap_sum += lap;
            lap_sq_sum += lap * lap;
            count += 1.0;
        }
    }
    let lap_mean = lap_sum / count.max(1.0);
    let lap_var = (lap_sq_sum / count.max(1.0) - lap_mean * lap_mean).max(0.0);
    (1.0 + lap_var).ln() - (mean_luma - 127.5).abs() / 127.5
}

/// Extract ~6–9 frames from the last 1.75s of `video_path` via FFmpeg, score each with
/// `score_look_frame_sharpness`, and copy the sharpest balanced frame to `out_png`.
pub fn select_best_tail_look_frame(
    ffmpeg_bin: &Path,
    video_path: &Path,
    out_png: &Path,
) -> Result<f64, String> {
    if !video_path.exists() {
        return Err("Предыдущий дубль не найден.".to_string());
    }
    let parent = out_png.parent().unwrap_or_else(|| Path::new("."));
    let tmp_dir = parent.join(format!("_look_tmp_{}", Uuid::new_v4().simple()));
    fs::create_dir_all(&tmp_dir)
        .map_err(|e| format!("Не удалось создать временную папку кадров: {e}"))?;

    let pattern = tmp_dir.join("cand_%02d.png");
    let mut cmd = std::process::Command::new(ffmpeg_bin);
    cmd.args([
        "-y",
        "-sseof",
        "-1.75",
        "-i",
        video_path.to_str().unwrap_or_default(),
        "-vf",
        "fps=5",
        "-frames:v",
        "9",
        pattern.to_str().unwrap_or_default(),
    ]);
    #[cfg(target_os = "windows")]
    {
        use std::os::windows::process::CommandExt;
        const CREATE_NO_WINDOW: u32 = 0x08000000;
        cmd.creation_flags(CREATE_NO_WINDOW);
    }
    let status = cmd.status();
    if status.map(|s| !s.success()).unwrap_or(true) {
        let _ = fs::remove_dir_all(&tmp_dir);
        return Err("FFmpeg не смог извлечь кандидаты look-кадров.".to_string());
    }

    let mut best_path: Option<std::path::PathBuf> = None;
    let mut best_score = f64::NEG_INFINITY;
    if let Ok(entries) = fs::read_dir(&tmp_dir) {
        for entry in entries.flatten() {
            let p = entry.path();
            if p.extension().and_then(|s| s.to_str()) != Some("png") {
                continue;
            }
            if let Ok(img) = image::open(&p) {
                let score = score_look_frame_sharpness(&img.to_luma8());
                if score > best_score {
                    best_score = score;
                    best_path = Some(p);
                }
            }
        }
    }

    let result = if let Some(src) = best_path {
        fs::copy(&src, out_png)
            .map(|_| best_score)
            .map_err(|e| format!("Не удалось сохранить look-кадр: {e}"))
    } else {
        Err("Не найдено ни одного пригодного look-кадра.".to_string())
    };
    let _ = fs::remove_dir_all(&tmp_dir);
    result
}

fn extract_video_last_frame(ffmpeg_bin: &Path, video_path: &Path, dest_png: &Path) -> Result<(), String> {
    if !video_path.exists() {
        return Err("Предыдущий дубль не найден.".to_string());
    }
    let mut cmd = std::process::Command::new(ffmpeg_bin);
    cmd.args([
        "-y",
        "-sseof",
        "-0.05",
        "-i",
        video_path.to_str().unwrap_or_default(),
        "-update",
        "1",
        "-frames:v",
        "1",
        "-q:v",
        "2",
        dest_png.to_str().unwrap_or_default(),
    ]);
    #[cfg(target_os = "windows")]
    {
        use std::os::windows::process::CommandExt;
        const CREATE_NO_WINDOW: u32 = 0x08000000;
        cmd.creation_flags(CREATE_NO_WINDOW);
    }
    let status = cmd
        .status()
        .map_err(|e| format!("Не удалось извлечь последний кадр: {e}"))?;
    if status.success() && dest_png.exists() {
        Ok(())
    } else {
        Err("FFmpeg не смог извлечь последний кадр.".to_string())
    }
}

/// Extract the final `tail_sec` seconds of a video clip with locked `bt709` color space
/// for seamless single-take Ref2VA `<Video 1>` continuation.
pub fn extract_video_tail_clip(
    ffmpeg_bin: &Path,
    prev_video: &Path,
    out_tail_mp4: &Path,
    tail_sec: f64,
) -> Result<(), String> {
    if !prev_video.exists() {
        return Err("Предыдущий дубль не найден.".to_string());
    }
    let dur = tail_sec.clamp(0.8, 3.0);
    let mut cmd = std::process::Command::new(ffmpeg_bin);
    cmd.args([
        "-y",
        "-sseof",
        &format!("-{dur:.2}"),
        "-i",
        prev_video.to_str().unwrap_or_default(),
        "-c:v",
        "libx264",
        "-preset",
        "fast",
        "-crf",
        "18",
        "-pix_fmt",
        "yuv420p",
        "-color_primaries",
        "bt709",
        "-color_trc",
        "bt709",
        "-colorspace",
        "bt709",
        "-c:a",
        "aac",
        "-b:a",
        "192k",
        out_tail_mp4.to_str().unwrap_or_default(),
    ]);
    #[cfg(target_os = "windows")]
    {
        use std::os::windows::process::CommandExt;
        const CREATE_NO_WINDOW: u32 = 0x08000000;
        cmd.creation_flags(CREATE_NO_WINDOW);
    }
    let status = cmd
        .status()
        .map_err(|e| format!("Не удалось извлечь хвост видео для продолжения: {e}"))?;
    if status.success() && out_tail_mp4.exists() {
        Ok(())
    } else {
        Err("FFmpeg не смог извлечь хвост видео.".to_string())
    }
}

/// Generates a genuine decodable MP4 video using FFmpeg lavfi filters (24 fps).
pub fn generate_test_video_file(
    ffmpeg_bin: &Path,
    dest_path: &Path,
    duration_sec: u32,
    aspect_ratio: &str,
) -> Result<(), String> {
    if let Some(parent) = dest_path.parent() {
        let _ = fs::create_dir_all(parent);
    }

    let (width, height) = match aspect_ratio {
        "9:16" => (720, 1280),
        "1:1" => (768, 768),
        _ => (1280, 720),
    };

    let mut cmd = std::process::Command::new(ffmpeg_bin);
    cmd.args([
        "-y",
        "-f", "lavfi",
        "-i", &format!("testsrc=duration={}:size={}x{}:rate=24", duration_sec.max(1), width, height),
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
        _ => {
            let mut mp4_bytes = Vec::new();
            mp4_bytes.extend_from_slice(&[0x00, 0x00, 0x00, 0x18]);
            mp4_bytes.extend_from_slice(b"ftyp");
            mp4_bytes.extend_from_slice(b"mp42");
            mp4_bytes.extend_from_slice(&[0x00, 0x00, 0x02, 0x00]);
            mp4_bytes.extend_from_slice(b"isommp42");
            mp4_bytes.extend_from_slice(&[0x00, 0x00, 0x00, 0x08]);
            mp4_bytes.extend_from_slice(b"moov");
            mp4_bytes.extend_from_slice(&[0x00, 0x00, 0x00, 0x10]);
            mp4_bytes.extend_from_slice(b"mdat");
            mp4_bytes.extend_from_slice(b"MOCK_DATA");
            fs::write(dest_path, mp4_bytes)
                .map_err(|e| format!("Failed to write mock MP4 file: {e}"))?;
            Ok(())
        }
    }
}

/// Executes a genuine ComfyUI workflow graph with live WebSocket progress streaming.
pub async fn execute_director_comfy_workflow(
    client: &ComfyClient,
    graph: Value,
    dest_path: &Path,
    workspace_path: &Path,
    app: Option<&AppHandle>,
    project_id: &str,
    scene_id: &str,
    scene_index: usize,
    total_scenes: usize,
) -> Result<(), String> {
    let client_id = Uuid::new_v4().to_string();

    let queued = client.queue_prompt(&client_id, graph).await?;
    let prompt_id = queued.prompt_id;

    let ws_base = client
        .base_url
        .replace("https://", "wss://")
        .replace("http://", "ws://");
    let ws_url = format!("{ws_base}/ws?clientId={client_id}");

    let mut collected_videos: Vec<ComfyOutputImage> = Vec::new();
    let mut current_phase = "Подготовка сцены...".to_string();
    let mut current_step = 0u32;
    let mut current_max = 8u32;
    let mut active_ws_prompt_id: Option<String> = None;
    let mut last_preview_emit: Option<std::time::Instant> = None;

    if let Ok((ws_stream, _)) = connect_async(&ws_url).await {
        let (_write, mut read) = ws_stream.split();
        loop {
            let msg_res = match tokio::time::timeout(Duration::from_secs(180), read.next()).await {
                Ok(Some(res)) => res,
                Ok(None) => break,
                Err(_) => {
                    crate::logger::AppLogger::warn(
                        "director",
                        "WebSocket idle timeout (180s) — switching to /history polling fallback.",
                    );
                    break;
                }
            };
            match msg_res {
                Ok(Message::Text(text)) => {
                    let Ok(parsed) = serde_json::from_str::<Value>(&text) else {
                        continue;
                    };
                    let msg_type = parsed.get("type").and_then(|t| t.as_str()).unwrap_or("");
                    let data = parsed.get("data").cloned().unwrap_or(Value::Null);

                    match msg_type {
                        "execution_start" => {
                            if let Some(p) = data.get("prompt_id").and_then(|p| p.as_str()) {
                                active_ws_prompt_id = Some(p.to_string());
                            }
                        }
                        "executing" => {
                            let target_prompt = data.get("prompt_id").and_then(|p| p.as_str());
                            if let Some(p) = target_prompt {
                                active_ws_prompt_id = Some(p.to_string());
                            }
                            let node_opt = data.get("node").and_then(|n| n.as_str());
                            let is_our_prompt = target_prompt == Some(prompt_id.as_str());

                            if is_our_prompt || (target_prompt.is_none() && node_opt.is_some()) {
                                match node_opt {
                                    Some("7") | Some("8") | Some("9") => {
                                        current_phase = "Загрузка моделей...".to_string()
                                    }
                                    Some("220") | Some("36") | Some("103") => {
                                        current_phase = "Подготовка сцены и референсов...".to_string()
                                    }
                                    Some("11") => current_phase = "Создание кадров видео".to_string(),
                                    Some("12") => current_phase = "Декодирование кадров...".to_string(),
                                    Some("14") => current_phase = "Синтез звука...".to_string(),
                                    Some("50") => current_phase = "Сохранение видео MP4".to_string(),
                                    Some(_) => current_phase = "Обработка сцены...".to_string(),
                                    None => {
                                        if is_our_prompt {
                                            break;
                                        }
                                    }
                                }

                                if let Some(app_handle) = app {
                                    let percent = if current_max > 0 {
                                        (current_step as f32 / current_max as f32) * 100.0
                                    } else {
                                        0.0
                                    };
                                    let _ = app_handle.emit(
                                        "director-render-progress",
                                        DirectorRenderProgressPayload {
                                            project_id: project_id.to_string(),
                                            scene_id: scene_id.to_string(),
                                            scene_index,
                                            total_scenes,
                                            phase: current_phase.clone(),
                                            step: current_step,
                                            total_steps: current_max,
                                            percent,
                                            preview: None,
                                        },
                                    );
                                }
                            }
                        }
                        "progress" => {
                            let target_prompt = data.get("prompt_id").and_then(|p| p.as_str());
                            if let Some(p) = target_prompt {
                                active_ws_prompt_id = Some(p.to_string());
                            }
                            if target_prompt.map(|p| p == prompt_id).unwrap_or(true) {
                                current_step = data.get("value").and_then(|v| v.as_u64()).unwrap_or(0) as u32;
                                current_max = data.get("max").and_then(|v| v.as_u64()).unwrap_or(8) as u32;
                                let percent = if current_max > 0 {
                                    (current_step as f32 / current_max as f32) * 100.0
                                } else {
                                    0.0
                                };

                                if let Some(app_handle) = app {
                                    let _ = app_handle.emit(
                                        "director-render-progress",
                                        DirectorRenderProgressPayload {
                                            project_id: project_id.to_string(),
                                            scene_id: scene_id.to_string(),
                                            scene_index,
                                            total_scenes,
                                            phase: format!("Генерация ({current_step}/{current_max})"),
                                            step: current_step,
                                            total_steps: current_max,
                                            percent,
                                            preview: None,
                                        },
                                    );
                                }
                            }
                        }
                        "executed" => {
                            let target_prompt = data.get("prompt_id").and_then(|p| p.as_str());
                            if target_prompt.map(|p| p == prompt_id).unwrap_or(true) {
                                if let Some(output) = data.get("output") {
                                    for key in ["videos", "gifs", "images"] {
                                        if let Some(items) = output.get(key).and_then(|i| i.as_array()) {
                                            for item_val in items {
                                                if let Ok(item) = serde_json::from_value::<ComfyOutputImage>(item_val.clone()) {
                                                    collected_videos.push(item);
                                                }
                                            }
                                        }
                                    }
                                }
                            }
                        }
                        "execution_interrupted" => {
                            return Err("Генерация сцены отменена пользователем".to_string());
                        }
                        "execution_error" => {
                            let err_msg = data
                                .get("exception_message")
                                .and_then(|m| m.as_str())
                                .unwrap_or("Сбой графа ComfyUI");
                            return Err(format!("Ошибка ComfyUI при рендере сцены: {err_msg}"));
                        }
                        _ => {}
                    }
                }
                Ok(Message::Binary(bin_data)) => {
                    if active_ws_prompt_id
                        .as_deref()
                        .map(|p| p != prompt_id.as_str())
                        .unwrap_or(false)
                    {
                        continue;
                    }
                    if last_preview_emit
                        .map(|t| t.elapsed() < std::time::Duration::from_millis(900))
                        .unwrap_or(false)
                    {
                        continue;
                    }
                    if let Some(preview_data_url) = crate::comfy_client::parse_binary_preview(&bin_data) {
                        last_preview_emit = Some(std::time::Instant::now());
                        if let Some(app_handle) = app {
                            let percent = if current_max > 0 {
                                (current_step as f32 / current_max as f32) * 100.0
                            } else {
                                0.0
                            };
                            let _ = app_handle.emit(
                                "director-render-progress",
                                DirectorRenderProgressPayload {
                                    project_id: project_id.to_string(),
                                    scene_id: scene_id.to_string(),
                                    scene_index,
                                    total_scenes,
                                    phase: current_phase.clone(),
                                    step: current_step,
                                    total_steps: current_max,
                                    percent,
                                    preview: Some(preview_data_url),
                                },
                            );
                        }
                    }
                }
                Ok(Message::Close(_)) => break,
                Ok(_) => {}
                Err(_) => break,
            }
        }
    } else {
        // WS connection failed — fall through to robust history polling below.
    }

    // Robust per-segment history polling fallback (handles dropped WebSockets & long 10s+ renders).
    // Timeout is 1800s (30 min) per segment so multi-segment scenes never abort at 600s total.
    if collected_videos.is_empty() {
        let max_polls = 1800u32;
        let mut completed = false;
        for _ in 0..max_polls {
            if let Ok(Some(history_item)) = client.get_history(&prompt_id).await {
                if let Some(ref st) = history_item.status {
                    if st.status_str.as_deref() == Some("error") {
                        let msg = format!(
                            "ComfyUI завершил сегмент {prompt_id} с ошибкой (см. лог ComfyUI)."
                        );
                        crate::logger::AppLogger::error("director", &msg);
                        return Err(msg);
                    }
                }
                if let Some(outputs) = history_item.outputs {
                    for output in outputs.values() {
                        for item in output.all_items() {
                            collected_videos.push(item);
                        }
                    }
                    if !collected_videos.is_empty() {
                        completed = true;
                        break;
                    }
                }
            }
            tokio::time::sleep(Duration::from_millis(1000)).await;
        }
        if !completed {
            let msg = "Превышено время ожидания ответа от ComfyUI (30 мин на сегмент)".to_string();
            crate::logger::AppLogger::error("director", &msg);
            return Err(msg);
        }
    }

    let target_video = collected_videos
        .first()
        .ok_or_else(|| "ComfyUI не вернул файл сгенерированного видео".to_string())?;

    if client.save_output_image(target_video, dest_path).await.is_err() {
        let comfy_out_file = workspace_path
            .join("comfyui")
            .join("ComfyUI")
            .join("output")
            .join(&target_video.subfolder)
            .join(&target_video.filename);

        if comfy_out_file.exists() {
            fs::copy(&comfy_out_file, dest_path).map_err(|e| {
                format!(
                    "Failed to copy video from {}: {e}",
                    comfy_out_file.display()
                )
            })?;
        } else {
            return Err(format!(
                "Не удалось сохранить видеофайл сцены в {}",
                dest_path.display()
            ));
        }
    }

    if !dest_path.exists() || fs::metadata(dest_path).map(|m| m.len() == 0).unwrap_or(true) {
        return Err("Видеофайл сцены пуст или повреждён".to_string());
    }

    // Keep outputs/images/ clean: move raw scene MP4 to <workspace>/temp/director_renders/<project_id>/
    let raw_in_images = if target_video.subfolder.is_empty() {
        workspace_path.join("outputs").join("images").join(&target_video.filename)
    } else {
        workspace_path
            .join("outputs")
            .join("images")
            .join(&target_video.subfolder)
            .join(&target_video.filename)
    };
    if raw_in_images.is_file() {
        let project_id_dir = dest_path
            .parent()
            .and_then(|p| p.parent())
            .and_then(|p| p.file_name())
            .and_then(|n| n.to_str())
            .unwrap_or("misc");
        let archive_dir = workspace_path
            .join("temp")
            .join("director_renders")
            .join(project_id_dir);
        let _ = fs::create_dir_all(&archive_dir);
        let archive_dst = archive_dir.join(&target_video.filename);
        if fs::rename(&raw_in_images, &archive_dst).is_err() {
            if fs::copy(&raw_in_images, &archive_dst).is_ok() {
                let _ = fs::remove_file(&raw_in_images);
            }
        }
    }

    Ok(())
}

/// Renders all scenes in a director project sequentially in order.
pub async fn render_director_project(
    workspace_path: &str,
    project_id: &str,
    app: Option<&AppHandle>,
) -> Result<DirectorProject, String> {
    let mut project = get_director_project(workspace_path, project_id)?;
    project.scenes.sort_by_key(|s| s.order);
    let scene_ids: Vec<String> = project.scenes.iter().map(|s| s.id.clone()).collect();
    let total = scene_ids.len();

    let start_cancel_epoch = crate::commands::GENERATION_CANCEL_EPOCH.load(std::sync::atomic::Ordering::SeqCst);
    let mut failed_scenes: Vec<(usize, String, String)> = Vec::new();
    let cleanup_client = ComfyClient::new(None);

    for (idx, scene_id) in scene_ids.into_iter().enumerate() {
        if crate::commands::GENERATION_CANCEL_EPOCH.load(std::sync::atomic::Ordering::SeqCst)
            != start_cancel_epoch
        {
            crate::logger::AppLogger::info(
                "director",
                "Пакетная съёмка сцен остановлена пользователем.",
            );
            break;
        }
        if let Some(app_handle) = app {
            let _ = app_handle.emit(
                "director-render-progress",
                DirectorRenderProgressPayload {
                    project_id: project_id.to_string(),
                    scene_id: scene_id.clone(),
                    scene_index: idx + 1,
                    total_scenes: total,
                    phase: format!("Запуск сцены {}/{}...", idx + 1, total),
                    step: 0,
                    total_steps: 8,
                    percent: (idx as f32 / total.max(1) as f32) * 100.0,
                    preview: None,
                },
            );
        }

        let first_attempt = render_director_scene(workspace_path, project_id, &scene_id, app).await;
        if let Err(first_err) = first_attempt {
            let cancelled = crate::commands::GENERATION_CANCEL_EPOCH
                .load(std::sync::atomic::Ordering::SeqCst)
                != start_cancel_epoch
                || first_err.to_lowercase().contains("отменена пользователем");
            if cancelled {
                crate::logger::AppLogger::info(
                    "director",
                    "Пакетная съёмка сцен остановлена пользователем.",
                );
                break;
            }
            crate::logger::AppLogger::warn(
                "director",
                &format!(
                    "Сцена {}/{total} ({scene_id}) завершилась ошибкой, повторная попытка через 2с: {first_err}",
                    idx + 1
                ),
            );
            cleanup_client.clear_history().await;
            tokio::time::sleep(Duration::from_secs(2)).await;

            if let Err(second_err) =
                render_director_scene(workspace_path, project_id, &scene_id, app).await
            {
                let cancelled_retry = crate::commands::GENERATION_CANCEL_EPOCH
                    .load(std::sync::atomic::Ordering::SeqCst)
                    != start_cancel_epoch
                    || second_err.to_lowercase().contains("отменена пользователем");
                if cancelled_retry {
                    crate::logger::AppLogger::info(
                        "director",
                        "Пакетная съёмка сцен остановлена пользователем.",
                    );
                    break;
                }
                crate::logger::AppLogger::error(
                    "director",
                    &format!(
                        "Сцена {}/{total} ({scene_id}) не удалась после повтора, продолжаем пакет: {second_err}",
                        idx + 1
                    ),
                );
                failed_scenes.push((idx + 1, scene_id.clone(), second_err));
            }
        }
    }

    if !failed_scenes.is_empty() {
        let summary = failed_scenes
            .iter()
            .map(|(num, _id, err)| {
                let short_err: String = err.chars().take(120).collect();
                format!("#{num} ({short_err})")
            })
            .collect::<Vec<_>>()
            .join(", ");
        return Err(format!(
            "Пакетная съёмка завершена, но не удалось снять {} сцен(ы): {summary}",
            failed_scenes.len()
        ));
    }

    get_director_project(workspace_path, project_id)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::director::{AudioMode, DirectorBibleAsset, SceneMode};
    use serde_json::json;

    fn sample_project(mode: ProjectMode, draft: bool) -> DirectorProject {
        DirectorProject {
            id: "proj_test".to_string(),
            title: "Test Project".to_string(),
            aspect_ratio: "16:9".to_string(),
            global_audio_path: None,
            audio_track_kind: None,
            audio_mode: AudioMode::NativeSceneAudio,
            use_latent_upscale: false,
            global_loras: vec![],
            scenes: vec![],
            created_at: "".to_string(),
            updated_at: "".to_string(),
            assembled_video_path: None,
            project_mode: mode,
            draft_mode: draft,
            story_idea: String::new(),
            script_ru: String::new(),
            bible_assets: vec![],
            music_analysis: None,
            transition_sec: 0.4,
            visual_style: String::new(),
            director_tone: String::new(),
            lookbook_lighting: String::new(),
            lookbook_palette: String::new(),
            lookbook_camera: String::new(),
            resolution_tier: None,
            video_base_model: None,
            steps: None,
            upscale_mode: None,
            codec_opsd_mode: None,
            use_int8_vae: None,
            seed_locked: false,
            base_seed: None,
            timeline: None,
            clip_start_sec: None,
            clip_end_sec: None,
            bible_image_engine: None,
            keyframe_first_mode: false,
        }
    }

    fn sample_scene(id: &str, dur: u32, continuity: ContinuityMode, shot_type: ShotType) -> DirectorScene {
        DirectorScene {
            id: id.to_string(),
            order: 1,
            title: "Shot".to_string(),
            duration_sec: dur,
            mode: SceneMode::T2v,
            continuity_mode: continuity,
            prompt_raw: "cinematic shot".to_string(),
            prompt_en: "cinematic shot of a futuristic city".to_string(),
            prompt_ru: None,
            reference_assets: vec![],
            loras: vec![],
            seed: Some(101),
            takes: vec![],
            active_take_id: None,
            scene_group: Some(1),
            scene_group_title: None,
            shot_type,
            target_duration_sec: None,
            audio_start_sec: None,
            audio_end_sec: None,
            audio_clip_path: None,
            lyrics_line: None,
            character_ids: vec![],
            location_id: None,
            prop_ids: vec![],
            shot_mood: None,
            shot_size: None,
            camera_move: None,
            speaker_id: None,
            keyframe_path: None,
        }
    }

    #[test]
    fn test_build_director_scene_workflow_shot_continuity() {
        let project = sample_project(ProjectMode::MiniFilm, false);
        let scene = sample_scene("scene_shot_1", 8, ContinuityMode::Shot, ShotType::Story);
        let hw = resolve_video_hardware_config(16.0, true, false);
        let workflow = build_director_scene_workflow(&project, &scene, None, &hw);
        let map = workflow.as_object().unwrap();

        assert!(map.contains_key("7"));
        assert!(map.contains_key("8"));
        assert!(map.contains_key("9"));
        let has_sampler = map
            .values()
            .any(|v| v["class_type"] == "SamplerCustomAdvanced" || v["class_type"] == "KSampler");
        assert!(has_sampler, "workflow must contain a sampler node");
        let has_save = map
            .values()
            .any(|v| v["class_type"] == "SaveVideo" || v["class_type"] == "VHS_VideoCombine");
        assert!(has_save, "workflow must contain a video save node");
    }

    #[test]
    fn test_build_director_scene_workflow_context_continuity() {
        let project = sample_project(ProjectMode::MiniFilm, false);
        let scene = sample_scene("scene_ctx_2", 5, ContinuityMode::Context, ShotType::Story);
        let hw = resolve_video_hardware_config(16.0, true, false);
        let workflow = build_director_scene_workflow_v2(
            &project,
            &scene,
            None,
            &hw,
            &[],
            &[],
            &[],
            Some("last_frame_prev.png"),
            None,
        );
        let map = workflow.as_object().unwrap();
        let has_i2v = map
            .values()
            .any(|v| v["class_type"] == "MiniMaxH3ImageToVideo" || v["class_type"] == "LoadImage");
        assert!(has_i2v, "context continuity with last frame must build I2V workflow");
    }

    #[test]
    fn test_build_director_scene_workflow_context_drift_continuity() {
        let project = sample_project(ProjectMode::MiniFilm, false);
        let scene = sample_scene("scene_drift_3", 10, ContinuityMode::ContextDrift, ShotType::Story);
        let hw = resolve_video_hardware_config(16.0, true, false);
        let workflow = build_director_scene_workflow_v2(
            &project,
            &scene,
            None,
            &hw,
            &[],
            &[],
            &[],
            Some("last_frame_2.png"),
            None,
        );
        let map = workflow.as_object().unwrap();
        assert!(map
            .values()
            .any(|v| v["class_type"] == "MiniMaxH3ImageToVideo" || v["class_type"] == "LoadImage"));
    }

    #[test]
    fn test_build_director_scene_workflow_latent_upscaler_enabled() {
        let mut project = sample_project(ProjectMode::MiniFilm, false);
        project.use_latent_upscale = true;
        let scene = sample_scene("scene_up_1", 5, ContinuityMode::Shot, ShotType::Story);
        let hw = resolve_video_hardware_config(24.0, true, false);
        assert!(hw.supports_latent_upscaler);
        let workflow = build_director_scene_workflow(&project, &scene, None, &hw);
        assert!(workflow.as_object().unwrap().len() >= 5);
    }

    #[test]
    fn test_resolve_scene_bible_pictures_9_slot_budget() {
        let mut project = sample_project(ProjectMode::MiniFilm, false);
        project.bible_assets = vec![
            DirectorBibleAsset {
                id: "c1".to_string(),
                kind: BibleAssetKind::Character,
                name: "Аня".to_string(),
                handle: "@Anya".to_string(),
                description_ru: "".to_string(),
                description_en: "".to_string(),
                image_paths: (1..=5).map(|i| format!("anya_{i}.png")).collect(),
                character_card_id: None,
                acting_notes_ru: String::new(),
                voice_prompt_en: String::new(),
            },
            DirectorBibleAsset {
                id: "c2".to_string(),
                kind: BibleAssetKind::Character,
                name: "Боб".to_string(),
                handle: "@Bob".to_string(),
                description_ru: "".to_string(),
                description_en: "".to_string(),
                image_paths: (1..=5).map(|i| format!("bob_{i}.png")).collect(),
                character_card_id: None,
                acting_notes_ru: String::new(),
                voice_prompt_en: String::new(),
            },
            DirectorBibleAsset {
                id: "l1".to_string(),
                kind: BibleAssetKind::Location,
                name: "Кафе".to_string(),
                handle: "@Cafe".to_string(),
                description_ru: "".to_string(),
                description_en: "".to_string(),
                image_paths: vec!["cafe_1.png".to_string(), "cafe_2.png".to_string(), "cafe_3.png".to_string()],
                character_card_id: None,
                acting_notes_ru: String::new(),
                voice_prompt_en: String::new(),
            },
            DirectorBibleAsset {
                id: "p1".to_string(),
                kind: BibleAssetKind::Prop,
                name: "Ключ".to_string(),
                handle: "@Key".to_string(),
                description_ru: "".to_string(),
                description_en: "".to_string(),
                image_paths: vec!["key_1.png".to_string(), "key_2.png".to_string()],
                character_card_id: None,
                acting_notes_ru: String::new(),
                voice_prompt_en: String::new(),
            },
        ];
        let mut scene = sample_scene("s1", 8, ContinuityMode::Shot, ShotType::Story);
        scene.character_ids = vec!["c1".to_string(), "c2".to_string()];
        scene.location_id = Some("l1".to_string());
        scene.prop_ids = vec!["p1".to_string()];
        scene.reference_assets = vec!["manual_1.png".to_string()];
        scene.prompt_en = "Medium shot of @Anya and @Bob inside @Cafe holding @Key.".to_string();

        let resolved = resolve_scene_bible_pictures(Path::new("."), &project, &scene);
        // Only the active preview image `[0]` per standalone Bible asset + manual reference are sent.
        assert_eq!(resolved.paths, vec!["anya_1.png", "bob_1.png", "cafe_1.png", "key_1.png", "manual_1.png"]);
        assert_eq!(resolved.slot_labels.len(), 5);
    }

    #[test]
    fn test_resolve_scene_bible_pictures_two_pass_3_chars_loc_2_props() {
        let mut project = sample_project(ProjectMode::MusicClip, false);
        let mk_char = |id: &str, name: &str, handle: &str| DirectorBibleAsset {
            id: id.to_string(),
            kind: BibleAssetKind::Character,
            name: name.to_string(),
            handle: handle.to_string(),
            description_ru: String::new(),
            description_en: String::new(),
            image_paths: (1..=4).map(|i| format!("{id}_{i}.png")).collect(),
            character_card_id: None,
            acting_notes_ru: String::new(),
            voice_prompt_en: String::new(),
        };
        project.bible_assets = vec![
            mk_char("c1", "Игорь", "@igomoto"),
            mk_char("c2", "Катя", "@katya"),
            mk_char("c3", "Марк", "@mark"),
            DirectorBibleAsset {
                id: "l1".to_string(),
                kind: BibleAssetKind::Location,
                name: "Ночной проспект".to_string(),
                handle: "@loc_avenue".to_string(),
                description_ru: String::new(),
                description_en: String::new(),
                image_paths: vec!["avenue_1.png".to_string(), "avenue_2.png".to_string()],
                character_card_id: None,
                acting_notes_ru: String::new(),
                voice_prompt_en: String::new(),
            },
            DirectorBibleAsset {
                id: "p1".to_string(),
                kind: BibleAssetKind::Prop,
                name: "Неоновая вывеска".to_string(),
                handle: "@prop_sign".to_string(),
                description_ru: String::new(),
                description_en: String::new(),
                image_paths: vec!["sign_1.png".to_string()],
                character_card_id: None,
                acting_notes_ru: String::new(),
                voice_prompt_en: String::new(),
            },
            DirectorBibleAsset {
                id: "p2".to_string(),
                kind: BibleAssetKind::Prop,
                name: "Гитара".to_string(),
                handle: "@prop_guitar".to_string(),
                description_ru: String::new(),
                description_en: String::new(),
                image_paths: vec!["guitar_1.png".to_string()],
                character_card_id: None,
                acting_notes_ru: String::new(),
                voice_prompt_en: String::new(),
            },
        ];
        let mut scene = sample_scene("s_duet3", 5, ContinuityMode::Shot, ShotType::Story);
        scene.character_ids = vec!["c1".into(), "c2".into(), "c3".into()];
        scene.location_id = Some("l1".into());
        scene.prop_ids = vec!["p1".into(), "p2".into()];
        scene.prompt_en = "Wide shot of @igomoto, @katya, and @mark on @loc_avenue near @prop_sign with @prop_guitar.".to_string();

        let resolved = resolve_scene_bible_pictures(Path::new("."), &project, &scene);
        // Each standalone Bible asset contributes ONLY its active preview image `[0]`.
        assert_eq!(
            resolved.paths,
            vec!["c1_1.png", "c2_1.png", "c3_1.png", "avenue_1.png", "sign_1.png", "guitar_1.png"]
        );
    }

    #[test]
    fn test_inject_picture_role_manifest_slots_uses_exact_asset_kind() {
        let slots = vec![
            ResolvedPictureSlot {
                path: "c1_1.png".into(),
                asset_id: Some("c1".into()),
                kind: Some(BibleAssetKind::Character),
                handle: "@igomoto".into(),
                display_name: "Игорь".into(),
                slot_tag: "face_front".into(),
            },
            ResolvedPictureSlot {
                path: "c1_2.png".into(),
                asset_id: Some("c1".into()),
                kind: Some(BibleAssetKind::Character),
                handle: "@igomoto".into(),
                display_name: "Игорь".into(),
                slot_tag: "body_front".into(),
            },
            ResolvedPictureSlot {
                path: "avenue.png".into(),
                asset_id: Some("l1".into()),
                kind: Some(BibleAssetKind::Location),
                handle: "@avenue".into(),
                display_name: "Ночной проспект".into(),
                slot_tag: "loc".into(),
            },
            ResolvedPictureSlot {
                path: "sign.png".into(),
                asset_id: Some("p1".into()),
                kind: Some(BibleAssetKind::Prop),
                handle: "@sign".into(),
                display_name: "Неоновая вывеска".into(),
                slot_tag: "prop".into(),
            },
        ];
        let out = inject_picture_role_manifest_slots("Medium shot on the wet street.", &slots);
        assert!(out.contains("<Subject 1> (@igomoto): <Picture 1> and <Picture 2> show the same single person"));
        assert!(out.contains("<Picture 3> is the consistent environment/location (@avenue)"));
        assert!(out.contains("<Picture 4> is the prop (@sign); retention: fully preserved shape, materials, and details."));
        assert!(!out.contains("<Subject 2>"));
    }

    #[test]
    fn test_bind_scene_prompt_handles_and_duet_speaker_lipsync() {
        let mut project = sample_project(ProjectMode::MusicClip, false);
        project.bible_assets = vec![
            DirectorBibleAsset {
                id: "c1".into(),
                kind: BibleAssetKind::Character,
                name: "Игорь".into(),
                handle: "@igomoto".into(),
                description_ru: String::new(),
                description_en: String::new(),
                image_paths: vec!["c1_1.png".into(), "c1_2.png".into()],
                character_card_id: None,
                acting_notes_ru: String::new(),
                voice_prompt_en: String::new(),
            },
            DirectorBibleAsset {
                id: "c2".into(),
                kind: BibleAssetKind::Character,
                name: "Катя".into(),
                handle: "@katya".into(),
                description_ru: String::new(),
                description_en: String::new(),
                image_paths: vec!["c2_1.png".into()],
                character_card_id: None,
                acting_notes_ru: String::new(),
                voice_prompt_en: String::new(),
            },
            DirectorBibleAsset {
                id: "l1".into(),
                kind: BibleAssetKind::Location,
                name: "Ночной проспект".into(),
                handle: "@avenue".into(),
                description_ru: String::new(),
                description_en: String::new(),
                image_paths: vec!["avenue.png".into()],
                character_card_id: None,
                acting_notes_ru: String::new(),
                voice_prompt_en: String::new(),
            },
        ];
        let mut scene = sample_scene("s_duet", 5, ContinuityMode::Shot, ShotType::Lipsync);
        scene.character_ids = vec!["c1".into(), "c2".into()];
        scene.location_id = Some("l1".into());
        scene.speaker_id = Some("c2".into());
        scene.lyrics_line = Some("На заре".into());
        let resolved = resolve_scene_bible_pictures(Path::new("."), &project, &scene);
        let bound = bind_scene_prompt_handles_to_pictures(
            "@igomoto stands beside @katya on @avenue.",
            &resolved,
        );
        assert!(bound.contains("<Subject 1> stands beside <Subject 2> on <Picture 3>."));

        let hw = resolve_video_hardware_config(16.0, true, false);
        let wf = build_director_scene_workflow_v3(
            &project,
            &scene,
            None,
            &hw,
            &resolved.paths,
            &[],
            &["clip.wav".into()],
            None,
            None,
            Some("clip_vocal.wav"),
            Some(99),
            &DirectorWorkflowExtraOptions {
                vram_gb: 16.0,
                ..Default::default()
            },
        );
        let prompt_text = wf["220"]["inputs"]["prompt"].as_str().unwrap();
        assert!(prompt_text.contains("<Subject 2> (@katya) sings the exact Russian lyrics"));
        assert!(prompt_text.contains("while other people in the frame do not sing"));
    }

    #[test]
    fn test_director_lipsync_ref2va_workflow_with_audio1() {
        let project = sample_project(ProjectMode::MusicClip, false);
        let scene = sample_scene("clip_1", 8, ContinuityMode::Shot, ShotType::Lipsync);
        let hw = resolve_video_hardware_config(16.0, true, false);
        let wf = build_director_scene_workflow_v3(
            &project,
            &scene,
            None,
            &hw,
            &["singer_1.png".to_string()],
            &[],
            &["shot_clip_1.wav".to_string()],
            None,
            None,
            Some("director_vocal_clip_1.wav"),
            Some(777),
            &DirectorWorkflowExtraOptions::default(),
        );
        let map = wf.as_object().unwrap();
        let ref_node = map
            .values()
            .find(|v| v["class_type"] == "MiniMaxH3ReferenceToVideo" || v["class_type"] == "LoadAudio");
        assert!(ref_node.is_some(), "lipsync workflow must build Ref2VA with audio input");
        assert_eq!(map["310"]["class_type"], "LTXVSeparateAVLatent");
        assert_eq!(map["311"]["class_type"], "LoadAudio");
        assert_eq!(map["311"]["inputs"]["audio"], "director_vocal_clip_1.wav");
        assert_eq!(map["312"]["class_type"], "TrimAudioDuration");
        assert_eq!(map["313"]["class_type"], "VAEEncodeAudio");
        assert_eq!(map["314"]["class_type"], "SolidMask");
        assert_eq!(map["314"]["inputs"]["value"], 0.0);
        assert_eq!(map["315"]["class_type"], "SetLatentNoiseMask");
        assert_eq!(map["316"]["class_type"], "LTXVConcatAVLatent");
        assert_eq!(map["11"]["inputs"]["latent_image"], json!(["316", 0]));
        assert_eq!(map["13"]["inputs"]["audio"], json!(["300", 0]));
        let serialized = serde_json::to_string(&wf).unwrap();
        assert!(serialized.contains("shot_clip_1.wav"));
        assert!(serialized.contains("singer_1.png"));
    }

    #[test]
    fn test_director_music_clip_story_locks_silent_audio_latent() {
        let project = sample_project(ProjectMode::MusicClip, false);
        let scene = sample_scene("story_1", 5, ContinuityMode::Shot, ShotType::Story);
        let hw = resolve_video_hardware_config(16.0, true, false);
        let wf = build_director_scene_workflow_v2(
            &project,
            &scene,
            None,
            &hw,
            &["singer_1.png".to_string()],
            &[],
            &[],
            None,
            None,
        );
        let map = wf.as_object().unwrap();
        assert_eq!(map["310"]["class_type"], "LTXVSeparateAVLatent");
        assert_eq!(map["312"]["class_type"], "EmptyAudio");
        assert_eq!(map["313"]["class_type"], "VAEEncodeAudio");
        assert_eq!(map["314"]["class_type"], "SolidMask");
        assert_eq!(map["314"]["inputs"]["value"], 0.0);
        assert_eq!(map["315"]["class_type"], "SetLatentNoiseMask");
        assert_eq!(map["316"]["class_type"], "LTXVConcatAVLatent");
        assert_eq!(map["11"]["inputs"]["latent_image"], json!(["316", 0]));
    }

    #[test]
    fn test_director_draft_mode_pih3_workflow() {
        let project = sample_project(ProjectMode::MiniFilm, true);
        let scene = sample_scene("draft_1", 5, ContinuityMode::Shot, ShotType::Story);
        let mut hw = resolve_video_hardware_config(16.0, true, false);
        hw.unet_filename = crate::workflows_video::UNET_SINGULARITY_V2_Q5_K_M.to_string();
        let wf = build_director_scene_workflow_v2(
            &project,
            &scene,
            None,
            &hw,
            &[],
            &[],
            &[],
            None,
            Some("pi_h3_adapter.safetensors"),
        );
        let serialized = serde_json::to_string(&wf).unwrap();
        assert!(
            serialized.contains("pi_h3_adapter.safetensors"),
            "draft_mode T2V must attach pi-H3 adapter"
        );
        let _ = json!(null);
    }

    #[test]
    fn test_inject_picture_role_manifest_deduplicates_multi_panel_character() {
        let slots = vec![
            ResolvedPictureSlot {
                path: "anya_1.png".to_string(),
                asset_id: Some("c1".to_string()),
                kind: Some(BibleAssetKind::Character),
                handle: "@Anya".to_string(),
                display_name: "Аня".to_string(),
                slot_tag: "face_front".to_string(),
            },
            ResolvedPictureSlot {
                path: "anya_2.png".to_string(),
                asset_id: Some("c1".to_string()),
                kind: Some(BibleAssetKind::Character),
                handle: "@Anya".to_string(),
                display_name: "Аня".to_string(),
                slot_tag: "body_front".to_string(),
            },
            ResolvedPictureSlot {
                path: "cafe.png".to_string(),
                asset_id: Some("l1".to_string()),
                kind: Some(BibleAssetKind::Location),
                handle: "@Cafe".to_string(),
                display_name: "Кафе".to_string(),
                slot_tag: "loc".to_string(),
            },
        ];
        let out = inject_picture_role_manifest_slots("[reference generation] Medium shot.", &slots);
        assert!(out.contains("<Subject 1> (@Anya): <Picture 1> and <Picture 2> show the same single person"));
        assert!(out.contains("ignore studio backdrop"));
        // Idempotent
        let out2 = inject_picture_role_manifest_slots(&out, &slots);
        assert_eq!(out, out2);

        // Single photo character + location + prop
        let single = vec![
            ResolvedPictureSlot {
                path: "igo.png".to_string(),
                asset_id: Some("c1".to_string()),
                kind: Some(BibleAssetKind::Character),
                handle: "IgoMoto".to_string(),
                display_name: "IgoMoto".to_string(),
                slot_tag: "ref".to_string(),
            },
            ResolvedPictureSlot {
                path: "loc.png".to_string(),
                asset_id: Some("l1".to_string()),
                kind: Some(BibleAssetKind::Location),
                handle: "@loc_main".to_string(),
                display_name: "Главная сцена".to_string(),
                slot_tag: "loc".to_string(),
            },
            ResolvedPictureSlot {
                path: "prop.png".to_string(),
                asset_id: Some("p1".to_string()),
                kind: Some(BibleAssetKind::Prop),
                handle: "@prop_1".to_string(),
                display_name: "Ключ".to_string(),
                slot_tag: "prop".to_string(),
            },
        ];
        let out_single = inject_picture_role_manifest_slots("Medium shot.", &single);
        assert!(out_single.contains("<Subject 1> (IgoMoto) is the single person shown in <Picture 1>"));
        assert!(out_single.contains("<Picture 2> is the consistent environment/location (@loc_main)"));
        assert!(out_single.contains("<Picture 3> is the prop (@prop_1)"));
    }

    #[test]
    fn test_resolve_director_dimensions_all_tiers() {
        assert_eq!(resolve_director_dimensions("16:9", Some("fast"), false, 16.0), (640, 352));
        assert_eq!(resolve_director_dimensions("9:16", Some("fast"), false, 16.0), (352, 640));
        assert_eq!(resolve_director_dimensions("1:1", Some("fast"), false, 16.0), (480, 480));

        assert_eq!(resolve_director_dimensions("16:9", Some("standard"), false, 16.0), (768, 448));
        assert_eq!(resolve_director_dimensions("9:16", None, true, 16.0), (448, 768));

        assert_eq!(resolve_director_dimensions("16:9", Some("hd"), false, 16.0), (896, 512));
        assert_eq!(resolve_director_dimensions("16:9", Some("hd"), false, 24.0), (1024, 576));
        assert_eq!(resolve_director_dimensions("16:9", Some("hd"), false, 12.0), (832, 480));

        assert_eq!(resolve_director_dimensions("16:9", Some("fullhd"), false, 16.0), (896, 512));
        assert_eq!(resolve_director_dimensions("16:9", Some("fullhd"), false, 24.0), (1280, 736));
    }

    #[test]
    fn test_director_video_base_model_pika_and_int8_vae() {
        let mut project = sample_project(ProjectMode::MiniFilm, false);
        project.video_base_model = Some("singularity_v2".to_string());
        let scene = sample_scene("m1", 5, ContinuityMode::Shot, ShotType::Story);
        let mut hw = resolve_video_hardware_config(16.0, true, false);
        hw.unet_filename = crate::workflows_video::UNET_SINGULARITY_V2_Q5_K_M.to_string();
        hw.video_vae_filename = crate::workflows_video::VIDEO_VAE_INT8.to_string();

        let opts_sing = DirectorWorkflowExtraOptions {
            pika_turbo_lora_path: Some("video_loras\\Pika-H3-Flex-Turbo\\pika_h3_flex_turbo_8step_hd_ref2va.safetensors".to_string()),
            vram_gb: 16.0,
            ..Default::default()
        };
        let wf_sing = build_director_scene_workflow_v3(
            &project,
            &scene,
            None,
            &hw,
            &[],
            &[],
            &[],
            None,
            None,
            None,
            Some(123),
            &opts_sing,
        );
        let s_sing = serde_json::to_string(&wf_sing).unwrap();
        assert!(s_sing.contains("pika_h3_flex_turbo_8step_hd_ref2va.safetensors"));
        assert!(s_sing.contains(crate::workflows_video::VIDEO_VAE_INT8));

        project.video_base_model = Some("10eros_turbo".to_string());
        let opts_10eros = DirectorWorkflowExtraOptions {
            pika_turbo_lora_path: None,
            vram_gb: 16.0,
            ..Default::default()
        };
        let wf_10eros = build_director_scene_workflow_v3(
            &project,
            &scene,
            None,
            &hw,
            &[],
            &[],
            &[],
            None,
            None,
            None,
            Some(123),
            &opts_10eros,
        );
        let s_10eros = serde_json::to_string(&wf_10eros).unwrap();
        assert!(!s_10eros.contains("pika_h3_flex_turbo_8step_hd_ref2va.safetensors"));
    }

    #[test]
    fn test_director_upscale_modes_all_variants() {
        let hw = resolve_video_hardware_config(16.0, true, false);
        let scene = sample_scene("up1", 5, ContinuityMode::Shot, ShotType::Story);

        for (mode, expect_marker) in [
            ("latent_2x", "4xNomosWebPhoto_RealPLKSR"),
            ("seedvr2", "SeedVR2"),
            ("rtx_vsr", "Nvidia"),
        ] {
            let mut project = sample_project(ProjectMode::MiniFilm, false);
            project.use_latent_upscale = true;
            project.upscale_mode = Some(mode.to_string());
            let opts = DirectorWorkflowExtraOptions {
                upscaler_model_name: Some("4xNomosWebPhoto_RealPLKSR.safetensors".to_string()),
                seedvr2_unet_name: Some("seedvr2_7b_sharp_fp8_e4m3fn.safetensors".to_string()),
                vram_gb: 16.0,
                ..Default::default()
            };
            let wf = build_director_scene_workflow_v3(
                &project,
                &scene,
                None,
                &hw,
                &[],
                &[],
                &[],
                None,
                None,
                None,
                Some(55),
                &opts,
            );
            let s = serde_json::to_string(&wf).unwrap();
            assert!(
                s.to_ascii_lowercase().contains(&expect_marker.to_ascii_lowercase()),
                "upscale_mode={mode} must wire {expect_marker}, got: {s}"
            );
        }
    }

    #[test]
    fn test_director_lipsync_injects_russian_lyrics_directive() {
        let project = sample_project(ProjectMode::MusicClip, false);
        let mut scene = sample_scene("scene_lip_ru", 5, ContinuityMode::Shot, ShotType::Lipsync);
        scene.prompt_en = "[reference generation + audio reference] Medium close-up of <Picture 1> singing.".to_string();
        scene.lyrics_line = Some("[00:12.40] На заре голоса зовут меня".to_string());
        let hw = resolve_video_hardware_config(16.0, true, false);
        let ref_audios = vec!["clip_vocal.wav".to_string()];
        let wf = build_director_scene_workflow_v3(
            &project,
            &scene,
            None,
            &hw,
            &["char.png".to_string()],
            &[],
            &ref_audios,
            None,
            None,
            Some("clip_vocal_focus.wav"),
            Some(42),
            &DirectorWorkflowExtraOptions {
                vram_gb: 16.0,
                ..Default::default()
            },
        );
        let prompt_text = wf["220"]["inputs"]["prompt"]
            .as_str()
            .expect("node 220 prompt must exist");
        assert!(prompt_text.contains("<d>[Russian] На заре голоса зовут меня</d>"));
        assert!(!prompt_text.contains("[00:12.40]"));
        assert!(prompt_text.contains("M, B, P, V, F"));
    }

    #[test]
    fn test_resolve_scene_bible_pictures_single_char_respects_4_slot_cap_and_keeps_2_loc() {
        let mut project = sample_project(ProjectMode::MiniFilm, false);
        project.bible_assets = vec![
            DirectorBibleAsset {
                id: "c1".into(),
                kind: BibleAssetKind::Character,
                name: "Аня".into(),
                handle: "@anya".into(),
                description_ru: String::new(),
                description_en: String::new(),
                image_paths: (1..=6).map(|i| format!("c1_{i}.png")).collect(),
                character_card_id: None,
                acting_notes_ru: String::new(),
                voice_prompt_en: String::new(),
            },
            DirectorBibleAsset {
                id: "l1".into(),
                kind: BibleAssetKind::Location,
                name: "Зал".into(),
                handle: "@hall".into(),
                description_ru: String::new(),
                description_en: String::new(),
                image_paths: vec!["loc_1.png".into(), "loc_2.png".into()],
                character_card_id: None,
                acting_notes_ru: String::new(),
                voice_prompt_en: String::new(),
            },
        ];
        let mut scene = sample_scene("s_cap", 5, ContinuityMode::Shot, ShotType::Story);
        scene.character_ids = vec!["c1".into()];
        scene.location_id = Some("l1".into());
        let resolved = resolve_scene_bible_pictures(Path::new("."), &project, &scene);
        assert_eq!(resolved.paths, vec!["c1_1.png", "loc_1.png"]);
    }

    #[test]
    fn test_resolve_scene_bible_pictures_takes_only_active_preview_and_dedups() {
        let mut project = sample_project(ProjectMode::MiniFilm, false);
        project.bible_assets = vec![
            DirectorBibleAsset {
                id: "c1".into(),
                kind: BibleAssetKind::Character,
                name: "Аня".into(),
                handle: "@anya".into(),
                description_ru: String::new(),
                description_en: String::new(),
                image_paths: vec!["char_latest.png".into(), "char_old1.png".into(), "char_old2.png".into()],
                character_card_id: None,
                acting_notes_ru: String::new(),
                voice_prompt_en: String::new(),
            },
            DirectorBibleAsset {
                id: "l1".into(),
                kind: BibleAssetKind::Location,
                name: "Комната".into(),
                handle: "@room".into(),
                description_ru: String::new(),
                description_en: String::new(),
                image_paths: vec!["loc_latest.png".into(), "loc_old1.png".into(), "loc_old2.png".into(), "loc_old3.png".into()],
                character_card_id: None,
                acting_notes_ru: String::new(),
                voice_prompt_en: String::new(),
            },
            DirectorBibleAsset {
                id: "p1".into(),
                kind: BibleAssetKind::Prop,
                name: "Лампа".into(),
                handle: "@lamp".into(),
                description_ru: String::new(),
                description_en: String::new(),
                image_paths: vec!["prop_latest.png".into(), "prop_old1.png".into(), "prop_old2.png".into()],
                character_card_id: None,
                acting_notes_ru: String::new(),
                voice_prompt_en: String::new(),
            },
        ];
        let mut scene = sample_scene("s_dedup", 5, ContinuityMode::Shot, ShotType::Story);
        scene.character_ids = vec!["c1".into()];
        scene.location_id = Some("l1".into());
        scene.prop_ids = vec!["p1".into()];
        scene.reference_assets = vec!["loc_latest.png".into(), "extra_ref.png".into()];
        scene.prompt_en = "Medium shot of @anya in @room with @lamp.".to_string();

        let resolved = resolve_scene_bible_pictures(Path::new("."), &project, &scene);
        assert_eq!(
            resolved.paths,
            vec!["char_latest.png", "loc_latest.png", "prop_latest.png", "extra_ref.png"]
        );
    }

    #[test]
    fn test_director_workflow_never_exceeds_8_ref_images_and_matches_picture_tags() {
        let project = sample_project(ProjectMode::MiniFilm, false);
        let mut scene = sample_scene("s_cap8", 5, ContinuityMode::Shot, ShotType::Story);
        scene.reference_assets = (1..=12).map(|i| format!("manual_{i}.png")).collect();
        scene.prompt_en = "Medium shot with references.".to_string();

        let resolved = resolve_scene_bible_pictures(Path::new("."), &project, &scene);
        assert_eq!(resolved.paths.len(), crate::workflows_video::MAX_MINIMAX_H3_REF_IMAGES);
        assert_eq!(resolved.paths.len(), 8);

        let bound = bind_scene_prompt_handles_to_pictures(&scene.prompt_en, &resolved);
        scene.prompt_en = inject_picture_role_manifest_slots(&bound, &resolved.slots);
        assert!(scene.prompt_en.contains("<Picture 8>"));
        assert!(!scene.prompt_en.contains("<Picture 9>"));

        let hw = resolve_video_hardware_config(16.0, true, false);
        let wf = build_director_scene_workflow_v3(
            &project,
            &scene,
            None,
            &hw,
            &resolved.paths,
            &[],
            &[],
            None,
            None,
            None,
            Some(42),
            &DirectorWorkflowExtraOptions::default(),
        );
        let ref_inputs = wf["220"]["inputs"].as_object().unwrap();
        assert!(ref_inputs.contains_key("ref_images.ref_image_1"));
        assert!(ref_inputs.contains_key("ref_images.ref_image_8"));
        assert!(!ref_inputs.contains_key("ref_images.ref_image_9"));
    }

    #[test]
    fn test_keyframe_first_mode_builds_i2va_without_ref2va_slots() {
        let mut project = sample_project(ProjectMode::MusicClip, false);
        project.keyframe_first_mode = true;
        let mut scene = sample_scene("s_kf", 5, ContinuityMode::Shot, ShotType::Story);
        scene.prompt_en =
            "subject_definitions: <Subject 1> (@anya) is <Picture 1>. Narrative: [reference generation] Medium shot of <Subject 1> walking in warm light."
                .to_string();
        let hw = resolve_video_hardware_config(16.0, true, false);
        let wf = build_director_scene_workflow_v3(
            &project,
            &scene,
            None,
            &hw,
            &[],
            &[],
            &[],
            Some("director_kf_s_kf.png"),
            None,
            None,
            Some(42),
            &DirectorWorkflowExtraOptions::default(),
        );
        let nodes = wf.as_object().unwrap();
        assert_eq!(nodes["103"]["class_type"], "MiniMaxH3ImageToVideo");
        assert_eq!(nodes["101"]["inputs"]["image"], "director_kf_s_kf.png");
        assert!(!nodes.contains_key("220"), "must not emit Ref2VA node 220 in Keyframe-First I2VA");
        let p = nodes["103"]["inputs"]["prompt"].as_str().unwrap();
        assert!(!p.contains("subject_definitions:"));
        assert!(!p.contains("<Picture 1>"));
        assert!(!p.contains("<Subject 1>"));
        assert!(p.contains("Medium shot of"));
    }

    #[test]
    fn test_keyframe_first_i2va_lipsync_preserves_audio_lock_and_audio1_directive() {
        let mut project = sample_project(ProjectMode::MusicClip, false);
        project.keyframe_first_mode = true;
        let mut scene = sample_scene("s_kf_lip", 5, ContinuityMode::Shot, ShotType::Lipsync);
        scene.shot_size = Some("Крупный".to_string());
        scene.lyrics_line = Some("На заре голоса".to_string());
        scene.prompt_en = "Close-up of singer singing in warm light.".to_string();
        let hw = resolve_video_hardware_config(16.0, true, false);
        let wf = build_director_scene_workflow_v3(
            &project,
            &scene,
            None,
            &hw,
            &[],
            &[],
            &["director_aud_1.wav".to_string()],
            Some("director_kf_s_kf_lip.png"),
            None,
            Some("director_vocal_s_kf_lip.wav"),
            Some(7),
            &DirectorWorkflowExtraOptions::default(),
        );
        let nodes = wf.as_object().unwrap();
        assert_eq!(nodes["103"]["class_type"], "MiniMaxH3ImageToVideo");
        assert_eq!(nodes["311"]["class_type"], "LoadAudio");
        assert_eq!(nodes["311"]["inputs"]["audio"], "director_vocal_s_kf_lip.wav");
        assert_eq!(nodes["13"]["inputs"]["audio"], json!(["311", 0]));
        let p = nodes["103"]["inputs"]["prompt"].as_str().unwrap();
        assert!(p.contains("<Audio 1>"));
        assert!(p.contains("На заре голоса"));
    }

    #[test]
    fn test_keyframe_first_disabled_or_missing_falls_back_to_ref2va() {
        let mut project = sample_project(ProjectMode::MusicClip, false);
        project.keyframe_first_mode = false;
        let scene = sample_scene("s_ref_fb", 5, ContinuityMode::Shot, ShotType::Story);
        let hw = resolve_video_hardware_config(16.0, true, false);

        let wf_disabled = build_director_scene_workflow_v3(
            &project,
            &scene,
            None,
            &hw,
            &["ref1.png".to_string()],
            &[],
            &[],
            Some("director_kf.png"),
            None,
            None,
            Some(9),
            &DirectorWorkflowExtraOptions::default(),
        );
        assert_eq!(wf_disabled["220"]["class_type"], "MiniMaxH3ReferenceToVideo");

        project.keyframe_first_mode = true;
        let wf_missing_kf = build_director_scene_workflow_v3(
            &project,
            &scene,
            None,
            &hw,
            &["ref1.png".to_string()],
            &[],
            &[],
            None,
            None,
            None,
            Some(9),
            &DirectorWorkflowExtraOptions::default(),
        );
        assert_eq!(wf_missing_kf["220"]["class_type"], "MiniMaxH3ReferenceToVideo");
    }

    #[test]
    fn test_seamless_extension_17k_plus_5_and_segment_planning() {
        let p15 = plan_seamless_extension_segments(15, 10);
        assert_eq!(p15.len(), 2);
        assert_eq!(p15[0].overlap_frames, 0);
        assert_eq!(p15[1].overlap_frames, 22);
        for seg in &p15 {
            assert_eq!((seg.total_gen_frames - 5) % 17, 0, "frames must align to 17k+5");
        }

        let p20 = plan_seamless_extension_segments(20, 8);
        assert_eq!(p20.len(), 3);
        assert_eq!(p20[0].overlap_frames, 0);
        assert_eq!(p20[1].overlap_frames, 22);
        assert_eq!(p20[2].overlap_frames, 22);
        for seg in &p20 {
            assert_eq!((seg.total_gen_frames - 5) % 17, 0);
        }

        // native_720p dimensions aligned to 32px
        assert_eq!(resolve_director_dimensions("16:9", Some("native_720p"), false, 16.0), (1280, 736));
        assert_eq!(resolve_director_dimensions("9:16", Some("native_720p"), false, 16.0), (736, 1280));
        assert_eq!(resolve_director_dimensions("1:1", Some("native_720p"), false, 16.0), (960, 960));
    }

    #[test]
    fn test_seamless_extend_workflow_attaches_minimax_add_guide_22_frames() {
        let mut project = sample_project(ProjectMode::MiniFilm, false);
        project.audio_mode = AudioMode::NativeSceneAudio;
        let scene = sample_scene("s_ext", 8, ContinuityMode::Extend, ShotType::Story);
        let hw = resolve_video_hardware_config(16.0, true, false);
        let wf = build_director_scene_workflow_v3(
            &project,
            &scene,
            None,
            &hw,
            &["ref1.png".to_string()],
            &[],
            &[],
            None,
            None,
            None,
            Some(12),
            &DirectorWorkflowExtraOptions {
                pika_turbo_lora_path: Some("pika.safetensors".to_string()),
                vram_gb: 16.0,
                guide_clip: Some(crate::workflows_video::MiniMaxGuideClip {
                    video_filename: "prev_seg.mp4".to_string(),
                    prev_total_frames: 192,
                    include_audio: true,
                    fps: 24.0,
                }),
                ..Default::default()
            },
        );
        let n = wf.as_object().unwrap();
        assert_eq!(n["400"]["class_type"], "LoadVideo");
        assert_eq!(n["401"]["class_type"], "GetVideoComponents");
        assert_eq!(n["402"]["class_type"], "ImageFromBatch");
        assert_eq!(n["402"]["inputs"]["length"], 22);
        assert_eq!(n["402"]["inputs"]["batch_index"], 170);
        assert_eq!(n["403"]["class_type"], "TrimAudioDuration");
        assert_eq!(n["404"]["class_type"], "MiniMaxH3AddGuide");
        assert_eq!(n["404"]["inputs"]["frame_idx"], 0);
        assert_eq!(n["404"]["inputs"]["audio"], json!(["403", 0]));
        assert_eq!(n["21"]["inputs"]["conditioning"], json!(["404", 0]));
    }

    #[test]
    fn test_seamless_extend_global_music_only_omits_guide_audio() {
        let mut project = sample_project(ProjectMode::MusicClip, false);
        project.audio_mode = AudioMode::GlobalMusicOnly;
        let scene = sample_scene("s_ext_mc", 8, ContinuityMode::Extend, ShotType::Story);
        let hw = resolve_video_hardware_config(16.0, true, false);
        let wf = build_director_scene_workflow_v3(
            &project,
            &scene,
            None,
            &hw,
            &["ref1.png".to_string()],
            &[],
            &[],
            None,
            None,
            None,
            Some(12),
            &DirectorWorkflowExtraOptions {
                vram_gb: 16.0,
                guide_clip: Some(crate::workflows_video::MiniMaxGuideClip {
                    video_filename: "prev_mc.mp4".to_string(),
                    prev_total_frames: 192,
                    include_audio: true,
                    fps: 24.0,
                }),
                ..Default::default()
            },
        );
        let n = wf.as_object().unwrap();
        assert_eq!(n["404"]["class_type"], "MiniMaxH3AddGuide");
        assert_eq!(n["404"]["inputs"]["frame_idx"], 0);
        assert!(!n.contains_key("403"), "GlobalMusicOnly must not attach TrimAudioDuration");
        assert!(!n["404"]["inputs"].as_object().unwrap().contains_key("audio"));
        assert!(!n["404"]["inputs"].as_object().unwrap().contains_key("audio_vae"));
    }

    #[test]
    fn test_pika_6step_uses_lcm_and_manual_sigmas() {
        let mut project = sample_project(ProjectMode::MiniFilm, false);
        project.steps = Some(6);
        let scene = sample_scene("s_pika6", 5, ContinuityMode::Shot, ShotType::Story);
        let hw = resolve_video_hardware_config(16.0, true, false);
        let wf = build_director_scene_workflow_v3(
            &project,
            &scene,
            None,
            &hw,
            &[],
            &[],
            &[],
            None,
            None,
            None,
            Some(5),
            &DirectorWorkflowExtraOptions {
                pika_turbo_lora_path: Some("pika.safetensors".to_string()),
                vram_gb: 16.0,
                ..Default::default()
            },
        );
        let n = wf.as_object().unwrap();
        assert_eq!(n["23"]["class_type"], "ManualSigmas");
        assert_eq!(
            n["23"]["inputs"]["sigmas"],
            "1.0, 0.972973, 0.923077, 0.8, 0.571429, 0.333333, 0.0"
        );
        assert_eq!(n["24"]["inputs"]["sampler_name"], "lcm");
    }

    #[test]
    fn test_duet_lipsync_missing_first_char_photo_and_none_speaker() {
        let mut project = sample_project(ProjectMode::MusicClip, false);
        project.bible_assets = vec![
            DirectorBibleAsset {
                id: "c1".into(),
                kind: BibleAssetKind::Character,
                name: "Игорь".into(),
                handle: "@igomoto".into(),
                description_ru: String::new(),
                description_en: String::new(),
                image_paths: vec![], // no photo!
                character_card_id: None,
                acting_notes_ru: String::new(),
                voice_prompt_en: String::new(),
            },
            DirectorBibleAsset {
                id: "c2".into(),
                kind: BibleAssetKind::Character,
                name: "Катя".into(),
                handle: "@katya".into(),
                description_ru: String::new(),
                description_en: String::new(),
                image_paths: vec!["katya_1.png".into()],
                character_card_id: None,
                acting_notes_ru: String::new(),
                voice_prompt_en: String::new(),
            },
        ];
        let mut scene = sample_scene("s_duet_missing", 5, ContinuityMode::Shot, ShotType::Lipsync);
        scene.character_ids = vec!["c1".into(), "c2".into()];
        scene.speaker_id = Some("c2".into());
        let hw = resolve_video_hardware_config(16.0, true, false);
        let wf_missing = build_director_scene_workflow_v3(
            &project,
            &scene,
            None,
            &hw,
            &["katya_1.png".into()],
            &[],
            &["clip.wav".into()],
            None,
            None,
            Some("clip_v.wav"),
            Some(10),
            &DirectorWorkflowExtraOptions {
                vram_gb: 16.0,
                uploaded_slots: vec![ResolvedPictureSlot {
                    path: "katya_1.png".into(),
                    asset_id: Some("c2".into()),
                    kind: Some(BibleAssetKind::Character),
                    handle: "@katya".into(),
                    display_name: "Катя".into(),
                    slot_tag: "ref".into(),
                }],
                ..Default::default()
            },
        );
        let p_missing = wf_missing["220"]["inputs"]["prompt"].as_str().unwrap();
        assert!(!p_missing.contains("<Subject 2>"));

        // Both have photos, speaker_id is None -> defaults to <Subject 1>
        project.bible_assets[0].image_paths = vec!["igor_1.png".into()];
        scene.speaker_id = None;
        let wf_none = build_director_scene_workflow_v3(
            &project,
            &scene,
            None,
            &hw,
            &["igor_1.png".into(), "katya_1.png".into()],
            &[],
            &["clip.wav".into()],
            None,
            None,
            Some("clip_v.wav"),
            Some(11),
            &DirectorWorkflowExtraOptions {
                vram_gb: 16.0,
                uploaded_slots: vec![
                    ResolvedPictureSlot {
                        path: "igor_1.png".into(),
                        asset_id: Some("c1".into()),
                        kind: Some(BibleAssetKind::Character),
                        handle: "@igomoto".into(),
                        display_name: "Игорь".into(),
                        slot_tag: "ref".into(),
                    },
                    ResolvedPictureSlot {
                        path: "katya_1.png".into(),
                        asset_id: Some("c2".into()),
                        kind: Some(BibleAssetKind::Character),
                        handle: "@katya".into(),
                        display_name: "Катя".into(),
                        slot_tag: "ref".into(),
                    },
                ],
                ..Default::default()
            },
        );
        let p_none = wf_none["220"]["inputs"]["prompt"].as_str().unwrap();
        assert!(p_none.contains("<Subject 1> (@igomoto) sings"));
        assert!(p_none.contains("while other people in the frame do not sing"));
    }

    #[test]
    fn test_bind_scene_prompt_handles_unicode_and_left_boundary() {
        let resolved = ResolvedScenePictures {
            paths: vec!["igo.png".into(), "avenue.png".into()],
            slot_labels: vec!["@igomoto".into(), "Проспект".into()],
            slots: vec![
                ResolvedPictureSlot {
                    path: "igo.png".into(),
                    asset_id: Some("c1".into()),
                    kind: Some(BibleAssetKind::Character),
                    handle: "@igomoto".into(),
                    display_name: "Игорь".into(),
                    slot_tag: "ref".into(),
                },
                ResolvedPictureSlot {
                    path: "avenue.png".into(),
                    asset_id: Some("l1".into()),
                    kind: Some(BibleAssetKind::Location),
                    handle: "@avenue".into(),
                    display_name: "Проспект".into(),
                    slot_tag: "loc".into(),
                },
            ],
        };
        let out = bind_scene_prompt_handles_to_pictures(
            "İstanbul @igomoto sends mail@igomoto to @avenue",
            &resolved,
        );
        assert_eq!(out, "İstanbul <Subject 1> sends mail@igomoto to <Picture 2>");
    }

    #[test]
    fn test_filter_resolved_pictures_by_uploaded_reindexes_cleanly() {
        let resolved = ResolvedScenePictures {
            paths: vec!["c1_1.png".into(), "c1_2_missing.png".into(), "loc_1.png".into()],
            slot_labels: vec!["@igomoto (face)".into(), "@igomoto (body)".into(), "Сцена".into()],
            slots: vec![
                ResolvedPictureSlot {
                    path: "c1_1.png".into(),
                    asset_id: Some("c1".into()),
                    kind: Some(BibleAssetKind::Character),
                    handle: "@igomoto".into(),
                    display_name: "Игорь".into(),
                    slot_tag: "face".into(),
                },
                ResolvedPictureSlot {
                    path: "c1_2_missing.png".into(),
                    asset_id: Some("c1".into()),
                    kind: Some(BibleAssetKind::Character),
                    handle: "@igomoto".into(),
                    display_name: "Игорь".into(),
                    slot_tag: "body".into(),
                },
                ResolvedPictureSlot {
                    path: "loc_1.png".into(),
                    asset_id: Some("l1".into()),
                    kind: Some(BibleAssetKind::Location),
                    handle: "@loc".into(),
                    display_name: "Сцена".into(),
                    slot_tag: "loc".into(),
                },
            ],
        };
        let filtered = filter_resolved_pictures_by_uploaded(&resolved, &[0, 2]);
        assert_eq!(filtered.paths, vec!["c1_1.png", "loc_1.png"]);
        assert_eq!(filtered.slots.len(), 2);
        let manifest = inject_picture_role_manifest_slots("Shot.", &filtered.slots);
        assert!(manifest.contains("<Subject 1> (@igomoto) is the single person shown in <Picture 1>"));
        assert!(manifest.contains("<Picture 2> is the consistent environment/location (@loc)"));
    }

    #[test]
    fn test_shot_size_camera_move_and_lookbook_camera_priority() {
        let mut project = sample_project(ProjectMode::MiniFilm, false);
        project.lookbook_camera = "handheld_live".to_string();
        let mut scene = sample_scene("s_cam_ov", 5, ContinuityMode::Shot, ShotType::Story);
        scene.shot_size = Some("Крупный".to_string());
        scene.camera_move = Some("Наезд".to_string());
        let hw = resolve_video_hardware_config(16.0, true, false);

        let wf_override = build_director_scene_workflow_v3(
            &project,
            &scene,
            None,
            &hw,
            &[],
            &[],
            &[],
            None,
            None,
            None,
            Some(7),
            &DirectorWorkflowExtraOptions::default(),
        );
        let p_ov = serde_json::to_string(&wf_override).unwrap();
        assert!(p_ov.contains("close-up framing"));
        assert!(p_ov.contains("slow deliberate push-in camera move"));
        assert!(!p_ov.contains("organic handheld camera"));

        scene.camera_move = None;
        let wf_lb = build_director_scene_workflow_v3(
            &project,
            &scene,
            None,
            &hw,
            &[],
            &[],
            &[],
            None,
            None,
            None,
            Some(8),
            &DirectorWorkflowExtraOptions::default(),
        );
        let p_lb = serde_json::to_string(&wf_lb).unwrap();
        assert!(p_lb.contains("intimate organic handheld camera"));
    }

    #[test]
    fn test_pih3_activates_for_four_steps_without_draft_mode() {
        assert!(should_enable_pih3_adapter(true, None));
        assert!(should_enable_pih3_adapter(false, Some(4)));
        assert!(should_enable_pih3_adapter(false, Some(2)));
        assert!(!should_enable_pih3_adapter(false, Some(6)));
        assert!(!should_enable_pih3_adapter(false, None));

        let mut project = sample_project(ProjectMode::MiniFilm, false);
        project.draft_mode = false;
        project.steps = Some(4);
        let scene = sample_scene("s_pih3_4", 5, ContinuityMode::Shot, ShotType::Story);
        let mut hw = resolve_video_hardware_config(16.0, true, false);
        hw.unet_filename = crate::workflows_video::UNET_SINGULARITY_V2_Q5_K_M.to_string();
        let wf = build_director_scene_workflow_v3(
            &project,
            &scene,
            None,
            &hw,
            &[],
            &[],
            &[],
            None,
            Some("pi_h3_adapter.safetensors"),
            None,
            Some(99),
            &DirectorWorkflowExtraOptions::default(),
        );
        let s = serde_json::to_string(&wf).unwrap();
        assert!(s.contains("pi_h3_adapter.safetensors"));
        let steps_found = wf.as_object().unwrap().values().any(|node| {
            node.get("inputs")
                .and_then(|inp| inp.get("steps"))
                .and_then(|v| v.as_u64())
                == Some(4)
        });
        assert!(steps_found, "Expected workflow sampler steps to be 4 when pi-H3 is active");
    }

    #[test]
    fn test_detail_shot_workflow_suppresses_lipsync_gaze_and_lips_closed() {
        let project = sample_project(ProjectMode::MusicClip, false);
        let mut scene = sample_scene("s_detail_hands", 5, ContinuityMode::Shot, ShotType::Lipsync);
        scene.shot_size = Some("Деталь".to_string());
        scene.prompt_en =
            "Tight detail shot of hands pressing synthesizer keys. Engaged gaze, natural blink cadence."
                .to_string();
        let hw = resolve_video_hardware_config(16.0, true, false);
        let wf = build_director_scene_workflow_v3(
            &project,
            &scene,
            None,
            &hw,
            &["ref1.png".to_string()],
            &[],
            &["song_slice.wav".to_string()],
            None,
            None,
            None,
            Some(123),
            &DirectorWorkflowExtraOptions::default(),
        );
        let dumped = serde_json::to_string(&wf).unwrap();
        assert!(!dumped.contains("Engaged gaze"));
        assert!(!dumped.contains("frame-accurate lip-sync"));
        assert!(!dumped.contains("Lips closed"));
    }

    #[test]
    fn test_inject_picture_role_manifest_preserves_reference_accessories() {
        let slots = vec![ResolvedPictureSlot {
            path: "zub.png".to_string(),
            asset_id: Some("zub".to_string()),
            kind: Some(BibleAssetKind::Character),
            handle: "@ZubAlians".to_string(),
            display_name: "ZubAlians".to_string(),
            slot_tag: "ref".to_string(),
        }];
        let out = inject_picture_role_manifest_slots("Medium shot.", &slots);
        assert!(out.contains("subject_definitions:"));
        assert!(out.contains(
            "retention: fully preserved appearance and outfit from <Picture 1> across all shots; ignore studio backdrop."
        ));
        assert!(out.contains("Narrative: Medium shot."));
        assert!(!out.contains("headwear"));
        assert!(!out.contains("glasses"));
    }

    #[test]
    fn test_strict_prop_scoping_drops_unused_props_and_keeps_dense_picture_tags() {
        let mut project = sample_project(ProjectMode::MusicClip, false);
        project.bible_assets = vec![
            DirectorBibleAsset {
                id: "c1".to_string(),
                kind: BibleAssetKind::Character,
                name: "Аня".to_string(),
                handle: "@anya".to_string(),
                description_ru: String::new(),
                description_en: String::new(),
                image_paths: vec!["anya.png".to_string()],
                character_card_id: None,
                acting_notes_ru: String::new(),
                voice_prompt_en: String::new(),
            },
            DirectorBibleAsset {
                id: "p1".to_string(),
                kind: BibleAssetKind::Prop,
                name: "Лампа".to_string(),
                handle: "@lamp".to_string(),
                description_ru: String::new(),
                description_en: String::new(),
                image_paths: vec!["lamp.png".to_string()],
                character_card_id: None,
                acting_notes_ru: String::new(),
                voice_prompt_en: String::new(),
            },
            DirectorBibleAsset {
                id: "p2".to_string(),
                kind: BibleAssetKind::Prop,
                name: "Ключ".to_string(),
                handle: "@key".to_string(),
                description_ru: String::new(),
                description_en: String::new(),
                image_paths: vec!["key.png".to_string()],
                character_card_id: None,
                acting_notes_ru: String::new(),
                voice_prompt_en: String::new(),
            },
        ];
        let mut scene = sample_scene("s_scope", 5, ContinuityMode::Shot, ShotType::Story);
        scene.character_ids = vec!["c1".to_string()];
        scene.prop_ids = vec!["p1".to_string(), "p2".to_string()];
        scene.prompt_en = "Medium shot of @anya holding @key on a stone table.".to_string();

        let resolved = resolve_scene_bible_pictures(Path::new("."), &project, &scene);
        assert_eq!(resolved.paths, vec!["anya.png", "key.png"]);
        let bound = bind_scene_prompt_handles_to_pictures(&scene.prompt_en, &resolved);
        let manifest = inject_picture_role_manifest_slots(&bound, &resolved.slots);
        assert!(manifest.contains("<Picture 1>"));
        assert!(manifest.contains("<Picture 2>"));
        assert!(!manifest.contains("<Picture 3>"));
        assert!(manifest.contains("(@key)"));
        assert!(!manifest.contains("(@lamp)"));
    }

    #[test]
    fn test_workflow_strips_engaged_gaze_on_wide_and_silhouette_shots() {
        let project = sample_project(ProjectMode::MusicClip, false);
        let mut scene = sample_scene("s_wide_sil", 5, ContinuityMode::Shot, ShotType::Story);
        scene.shot_size = Some("Общий".to_string());
        scene.prompt_en =
            "Backlit silhouette of @char_1 in dim lighting. Engaged gaze, natural blink cadence."
                .to_string();
        let hw = resolve_video_hardware_config(16.0, true, false);
        let wf = build_director_scene_workflow_v3(
            &project,
            &scene,
            None,
            &hw,
            &["ref1.png".to_string()],
            &[],
            &[],
            None,
            None,
            None,
            Some(7),
            &DirectorWorkflowExtraOptions::default(),
        );
        let dumped = serde_json::to_string(&wf).unwrap();
        assert!(!dumped.contains("Engaged gaze"));
        assert!(!dumped.contains("natural blink cadence"));
    }

    #[test]
    fn test_lipsync_workflow_cleans_jaw_tense_and_avoids_pursed_token() {
        let project = sample_project(ProjectMode::MusicClip, false);
        let mut scene = sample_scene("s_lip_free", 5, ContinuityMode::Shot, ShotType::Lipsync);
        scene.shot_size = Some("Крупный".to_string());
        scene.prompt_en =
            "Close-up of singer on stage, jaw tense, pursed lips, frozen face.".to_string();
        let hw = resolve_video_hardware_config(16.0, true, false);
        let wf = build_director_scene_workflow_v3(
            &project,
            &scene,
            None,
            &hw,
            &["ref1.png".to_string()],
            &[],
            &["shot_vocal.wav".to_string()],
            None,
            None,
            None,
            Some(42),
            &DirectorWorkflowExtraOptions::default(),
        );
        let dumped = serde_json::to_string(&wf).unwrap().to_ascii_lowercase();
        assert!(!dumped.contains("jaw tense"));
        assert!(!dumped.contains("pursed"));
        assert!(!dumped.contains("frozen face"));
        assert!(dumped.contains("relaxed jaw"));
        assert!(dumped.contains("clear lip articulation"));
    }

    #[test]
    fn test_build_seamless_concat_filter_video_only_and_av() {
        let av = build_seamless_concat_filter(&[0, 22], true);
        assert!(av.contains("[0:v]setpts=PTS-STARTPTS[v0]"));
        assert!(av.contains("[0:a]asetpts=PTS-STARTPTS[a0]"));
        assert!(av.contains("[1:v]trim=start_frame=22,setpts=PTS-STARTPTS[v1]"));
        assert!(av.contains("[1:a]atrim=start="));
        assert!(av.contains("concat=n=2:v=1:a=1[vout][aout]"));

        let vo = build_seamless_concat_filter(&[0, 22], false);
        assert!(vo.contains("[0:v]setpts=PTS-STARTPTS[v0]"));
        assert!(!vo.contains(":a]"));
        assert!(vo.contains("concat=n=2:v=1:a=0[vout]"));
    }

    #[test]
    fn test_ten_second_scene_second_segment_uses_seg0_guide_not_initial_frame() {
        let plans = plan_seamless_extension_segments(10, 8);
        assert_eq!(plans.len(), 2);
        assert_eq!(plans[0].overlap_frames, 0);
        assert_eq!(plans[0].total_gen_frames, 124);
        assert_eq!(plans[1].overlap_frames, 22);
        assert_eq!(plans[1].total_gen_frames, 158);

        let mut project = sample_project(ProjectMode::MiniFilm, false);
        project.keyframe_first_mode = true;
        let hw = resolve_video_hardware_config(16.0, true, false);

        // Segment 0 uses the scene's starting keyframe and exact 124 frames (not ceil=6s -> 141)
        let mut seg0_scene = sample_scene("s1", 10, ContinuityMode::Shot, ShotType::Story);
        seg0_scene.duration_sec = (plans[0].total_gen_sec.ceil() as u32).clamp(5, 15);
        seg0_scene.target_duration_sec = Some(plans[0].total_gen_sec);
        let wf0 = build_director_scene_workflow_v3(
            &project,
            &seg0_scene,
            None,
            &hw,
            &[],
            &[],
            &[],
            Some("scene_start_kf.png"),
            None,
            None,
            Some(100),
            &DirectorWorkflowExtraOptions {
                vram_gb: 16.0,
                ..Default::default()
            },
        );
        assert_eq!(wf0["103"]["inputs"]["length"], json!(124));
        assert_eq!(wf0["101"]["inputs"]["image"], json!("scene_start_kf.png"));

        // Segment 1 receives seg0 video tail as MiniMaxH3AddGuide at frame_idx=0, NEVER scene_start_kf.png
        let mut seg1_scene = sample_scene("s1", 10, ContinuityMode::Shot, ShotType::Story);
        seg1_scene.duration_sec = (plans[1].total_gen_sec.ceil() as u32).clamp(5, 15);
        seg1_scene.target_duration_sec = Some(plans[1].total_gen_sec);
        let wf1 = build_director_scene_workflow_v3(
            &project,
            &seg1_scene,
            None,
            &hw,
            &[],
            &[],
            &[],
            None,
            None,
            None,
            Some(101),
            &DirectorWorkflowExtraOptions {
                vram_gb: 16.0,
                guide_clip: Some(crate::workflows_video::MiniMaxGuideClip {
                    video_filename: "director_guide_seg0.mp4".to_string(),
                    prev_total_frames: 124,
                    include_audio: true,
                    fps: 24.0,
                }),
                ..Default::default()
            },
        );
        assert_eq!(wf1["400"]["class_type"], json!("LoadVideo"));
        assert_eq!(wf1["400"]["inputs"]["file"], json!("director_guide_seg0.mp4"));
        assert_eq!(wf1["402"]["class_type"], json!("ImageFromBatch"));
        assert_eq!(wf1["402"]["inputs"]["batch_index"], json!(102));
        assert_eq!(wf1["402"]["inputs"]["length"], json!(22));
        assert_eq!(wf1["404"]["class_type"], json!("MiniMaxH3AddGuide"));
        assert_eq!(wf1["404"]["inputs"]["frame_idx"], json!(0));
        let guider_cond = wf1["21"]["inputs"]
            .get("conditioning")
            .or_else(|| wf1["21"]["inputs"].get("positive"))
            .expect("guider must reference node 404");
        assert_eq!(guider_cond, &json!(["404", 0]));
        let wf1_str = wf1.to_string();
        assert!(!wf1_str.contains("scene_start_kf.png"));
    }

    #[test]
    fn test_sanitize_non_lipsync_prompt_strips_singing_and_locks_mouth() {
        let raw = "[reference generation + audio reference] Close-up singing passionately to the camera with clear lip movement <Audio 1> <d>[Russian] На заре</d> under neon lights.";
        let cleaned = sanitize_non_lipsync_prompt(raw, false);
        let lower = cleaned.to_ascii_lowercase();
        assert!(!lower.contains("singing passionately"));
        assert!(!lower.contains("clear lip movement"));
        assert!(!lower.contains("<audio 1>"));
        assert!(!lower.contains("<d>"));
        assert!(lower.contains("lips closed"));
        assert!(lower.contains("no singing"));
        assert!(lower.contains("under neon lights"));

        let detail = sanitize_non_lipsync_prompt("Close-up of hands singing on piano keys.", true);
        assert!(!detail.to_ascii_lowercase().contains("singing"));
        assert!(!detail.to_ascii_lowercase().contains("lips closed"));
    }

    #[test]
    fn test_score_look_frame_sharpness_prefers_sharp_balanced_frame() {
        let sharp = image::GrayImage::from_fn(32, 32, |x, y| {
            if (x + y) % 2 == 0 {
                image::Luma([210u8])
            } else {
                image::Luma([45u8])
            }
        });
        let flat_mid = image::GrayImage::from_pixel(32, 32, image::Luma([128u8]));
        let flat_black = image::GrayImage::from_pixel(32, 32, image::Luma([0u8]));

        let s_sharp = score_look_frame_sharpness(&sharp);
        let s_mid = score_look_frame_sharpness(&flat_mid);
        let s_black = score_look_frame_sharpness(&flat_black);

        assert!(s_sharp > s_mid, "sharp={s_sharp} should beat flat_mid={s_mid}");
        assert!(s_mid > s_black, "flat_mid={s_mid} should beat flat_black={s_black}");
    }

    #[test]
    fn test_director_pih3_respects_manual_steps_and_dwd_flag() {
        // Explicit 6 or 8 steps must NOT be overridden to 4-step pi-H3 even in draft_mode
        assert!(should_enable_pih3_adapter(true, None));
        assert!(!should_enable_pih3_adapter(true, Some(6)));
        assert!(!should_enable_pih3_adapter(true, Some(8)));
        assert!(should_enable_pih3_adapter(true, Some(4)));
        assert!(should_enable_pih3_adapter(false, Some(2)));

        let mut project = sample_project(ProjectMode::MiniFilm, true);
        project.steps = Some(6);
        let scene = sample_scene("s_manual6", 5, ContinuityMode::Shot, ShotType::Story);
        let mut hw = resolve_video_hardware_config(16.0, false, false);
        hw.unet_filename = crate::workflows_video::UNET_SINGULARITY_V2_Q5_K_M.to_string();

        // Manual 6 steps in draft_mode must NOT attach pi-H3 adapter
        let wf6 = build_director_scene_workflow_v3(
            &project,
            &scene,
            None,
            &hw,
            &[],
            &[],
            &[],
            None,
            Some("pi_h3_adapter_lite.safetensors"),
            None,
            Some(7),
            &DirectorWorkflowExtraOptions {
                pih3_use_dwd: false,
                ..Default::default()
            },
        );
        let s6 = serde_json::to_string(&wf6).unwrap();
        assert!(!s6.contains("pi_h3_adapter_lite.safetensors"));
        assert_eq!(wf6["12"]["class_type"], "VAEDecode");

        // Explicit 4 steps with non-DWD adapter (AMD Lite) must use VAEDecode, NOT DWD Decode
        project.steps = Some(4);
        let wf_lite = build_director_scene_workflow_v3(
            &project,
            &scene,
            None,
            &hw,
            &[],
            &[],
            &[],
            None,
            Some("pi_h3_adapter_lite.safetensors"),
            None,
            Some(7),
            &DirectorWorkflowExtraOptions {
                pih3_use_dwd: false,
                ..Default::default()
            },
        );
        assert_eq!(wf_lite["12"]["class_type"], "VAEDecode");

        // Explicit 4 steps with DWD adapter must use DWD Decode
        let wf_dwd = build_director_scene_workflow_v3(
            &project,
            &scene,
            None,
            &hw,
            &[],
            &[],
            &[],
            None,
            Some("pi_h3_adapter_dwd.safetensors"),
            None,
            Some(7),
            &DirectorWorkflowExtraOptions {
                pih3_use_dwd: true,
                ..Default::default()
            },
        );
        assert_eq!(wf_dwd["12"]["class_type"], "DWD Decode");
    }

    #[test]
    fn test_director_seg2_all_node_refs_exist() {
        let project = sample_project(ProjectMode::MiniFilm, false);
        let scene = sample_scene("s_10s_seg2", 8, ContinuityMode::Shot, ShotType::Story);
        let mut hw = resolve_video_hardware_config(16.0, false, false);
        hw.unet_filename = crate::workflows_video::UNET_SINGULARITY_V2_Q5_K_M.to_string();

        // Simulate 2nd segment of a 10s T2V scene with MiniMaxH3AddGuide ("404")
        let wf = build_director_scene_workflow_v3(
            &project,
            &scene,
            None,
            &hw,
            &[],
            &[],
            &[],
            None,
            None,
            None,
            Some(123),
            &DirectorWorkflowExtraOptions {
                guide_clip: Some(crate::workflows_video::MiniMaxGuideClip {
                    video_filename: "seg0.mp4".to_string(),
                    prev_total_frames: 124,
                    include_audio: true,
                    fps: 24.0,
                }),
                ..Default::default()
            },
        );

        let nodes = wf.as_object().expect("workflow must be object");
        assert!(nodes.contains_key("404"), "node 404 MiniMaxH3AddGuide must exist");
        assert_eq!(nodes["404"]["class_type"], "MiniMaxH3AddGuide");
        assert!(nodes.contains_key("36"), "node 36 conditioning must exist");

        // Verify EVERY [node_id, slot] reference in the entire graph points to a real node
        for (nid, node_val) in nodes {
            if let Some(inputs) = node_val.get("inputs").and_then(|v| v.as_object()) {
                for (k, val) in inputs {
                    if let Some(arr) = val.as_array() {
                        if arr.len() == 2 && arr[0].is_string() && arr[1].is_u64() {
                            let target_id = arr[0].as_str().unwrap();
                            assert!(
                                nodes.contains_key(target_id),
                                "Node #{nid} input '{k}' references missing node '{target_id}'"
                            );
                        }
                    }
                }
            }
        }
    }

    #[test]
    fn test_strip_unresolved_asset_handles_removes_raw_empty_handles() {
        let bible = vec![
            DirectorBibleAsset {
                id: "c1".into(),
                kind: BibleAssetKind::Character,
                name: "Anna".into(),
                handle: "@char_1".into(),
                description_ru: String::new(),
                description_en: String::new(),
                image_paths: vec!["anna.png".into()],
                character_card_id: None,
                acting_notes_ru: String::new(),
                voice_prompt_en: String::new(),
            },
            DirectorBibleAsset {
                id: "l1".into(),
                kind: BibleAssetKind::Location,
                name: "Комната с окном".into(),
                handle: "@loc_window_room".into(),
                description_ru: String::new(),
                description_en: String::new(),
                image_paths: vec![],
                character_card_id: None,
                acting_notes_ru: String::new(),
                voice_prompt_en: String::new(),
            },
            DirectorBibleAsset {
                id: "p1".into(),
                kind: BibleAssetKind::Prop,
                name: "Old Lantern".into(),
                handle: "@prop_1".into(),
                description_ru: String::new(),
                description_en: String::new(),
                image_paths: vec![],
                character_card_id: None,
                acting_notes_ru: String::new(),
                voice_prompt_en: String::new(),
            },
        ];
        let resolved = ResolvedScenePictures {
            paths: vec!["anna.png".into()],
            slot_labels: vec!["@char_1 (ref)".into()],
            slots: vec![ResolvedPictureSlot {
                path: "anna.png".into(),
                asset_id: Some("c1".into()),
                kind: Some(BibleAssetKind::Character),
                handle: "@char_1".into(),
                display_name: "Anna".into(),
                slot_tag: "ref".into(),
            }],
        };

        let out = strip_unresolved_asset_handles(
            "Medium shot of <Subject 1> inside @loc_window_room holding @prop_1.",
            &bible,
            &resolved,
        );
        assert!(!out.contains("@loc_window_room"));
        assert!(!out.contains("@prop_1"));
        assert!(out.contains("the setting"));
        assert!(out.contains("Old Lantern"));
    }

    #[test]
    fn test_sanitize_director_prompt_en_leaks_strips_energy_cyrillic_and_passport() {
        let raw = "verse (энергия 21%) Close-up of @char_1 smiling (Проводка) with jacket from her passport outro (energy 27%) (Ручная).";
        let cleaned = sanitize_director_prompt_en_leaks(raw);
        assert!(!cleaned.contains("энергия"));
        assert!(!cleaned.contains("energy 27%"));
        assert!(!cleaned.contains("Проводка"));
        assert!(!cleaned.contains("Ручная"));
        assert!(!cleaned.to_ascii_lowercase().contains("passport"));
        assert!(cleaned.contains("Close-up of @char_1 smiling"));
    }

    #[test]
    fn test_single_character_lipsync_binds_speaker_handle_not_the_singer() {
        let mut project = sample_project(ProjectMode::MusicClip, false);
        project.bible_assets = vec![DirectorBibleAsset {
            id: "c1".into(),
            kind: BibleAssetKind::Character,
            name: "Elena".into(),
            handle: "@char_1".into(),
            description_ru: String::new(),
            description_en: String::new(),
            image_paths: vec!["elena.png".into()],
            character_card_id: None,
            acting_notes_ru: String::new(),
            voice_prompt_en: String::new(),
        }];
        let mut scene = sample_scene("s_lip_one", 5, ContinuityMode::Shot, ShotType::Lipsync);
        scene.character_ids = vec!["c1".into()];
        scene.shot_size = Some("Крупный".into());
        scene.prompt_en = "[reference generation + audio reference] Close-up of @char_1.".into();
        let hw = resolve_video_hardware_config(16.0, true, false);
        let wf = build_director_scene_workflow_v3(
            &project,
            &scene,
            None,
            &hw,
            &["elena.png".into()],
            &[],
            &["aud.wav".into()],
            None,
            None,
            Some("aud.wav"),
            Some(7),
            &DirectorWorkflowExtraOptions {
                uploaded_slots: vec![ResolvedPictureSlot {
                    path: "elena.png".into(),
                    asset_id: Some("c1".into()),
                    kind: Some(BibleAssetKind::Character),
                    handle: "@char_1".into(),
                    display_name: "Elena".into(),
                    slot_tag: "ref".into(),
                }],
                ..Default::default()
            },
        );
        let serialized = wf.to_string();
        assert!(serialized.contains("<Subject 1> (@char_1) sings in frame-accurate lip-sync with <Audio 1>"));
        assert!(!serialized.contains("The singer sings in frame-accurate lip-sync"));
    }
}
