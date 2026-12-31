use base64::Engine;
use serde::{Deserialize, Serialize};
use std::fs;
use std::path::{Path, PathBuf};

#[derive(Debug, Clone, Default, Serialize, Deserialize, PartialEq)]
pub struct CharacterCard {
    pub id: String,
    pub handle: String,
    pub display_name: String,
    pub description_en: String,
    #[serde(default)]
    pub description_ru: String,
    pub image_path: String,
    pub created_at: String,
    #[serde(default)]
    pub panels: Vec<crate::gallery::CharacterSheetPanel>,
    #[serde(default)]
    pub outfit_sheet_path: Option<String>,
    #[serde(default)]
    pub ref2va_export_mode: Option<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize, Default)]
struct CharactersStore {
    #[serde(default)]
    pub characters: Vec<CharacterCard>,
}

#[derive(Debug, Clone, Serialize, Deserialize, Default)]
pub struct ResolvedCharacterMentions {
    pub expanded_prompt: String,
    pub matched_cards: Vec<CharacterCard>,
    pub reference_images: Vec<String>,
    #[serde(default)]
    pub reference_image_roles: Vec<String>,
}

fn characters_dir(workspace: &str) -> PathBuf {
    Path::new(workspace).join("characters")
}

fn characters_file(workspace: &str) -> PathBuf {
    characters_dir(workspace).join("characters.json")
}

fn legacy_characters_file(workspace: &str) -> PathBuf {
    Path::new(workspace).join("characters.json")
}

fn is_path_inside_dir(path: &Path, dir: &Path) -> bool {
    let norm_p = path.to_string_lossy().replace('/', "\\").to_lowercase();
    let mut norm_d = dir.to_string_lossy().replace('/', "\\").to_lowercase();
    if !norm_d.ends_with('\\') {
        norm_d.push('\\');
    }
    norm_p.starts_with(&norm_d)
}

fn sanitize_filename_token(s: &str) -> String {
    let cleaned: String = s
        .chars()
        .map(|c| {
            if c.is_alphanumeric() || c == '_' || c == '-' {
                c
            } else {
                '_'
            }
        })
        .collect();
    if cleaned.is_empty() {
        "char".to_string()
    } else {
        cleaned
    }
}

fn character_stem(handle: &str, id: &str) -> String {
    let short_id: String = id
        .trim_start_matches("char_")
        .chars()
        .filter(|c| c.is_ascii_alphanumeric())
        .take(8)
        .collect();
    let short_id = if short_id.is_empty() {
        "img".to_string()
    } else {
        short_id
    };
    format!("{}_{}", sanitize_filename_token(handle), short_id)
}

/// Copies a character's image (local file or data URL) into `<workspace>/characters/`
/// so the character card stays self-contained even if the original file is deleted from Gallery.
fn ensure_character_image_copied_with_stem(workspace: &str, stem: &str, image_path: &str) -> String {
    let trimmed = image_path.trim();
    if trimmed.is_empty() || workspace.trim().is_empty() {
        return trimmed.to_string();
    }

    let dir = characters_dir(workspace);
    let _ = fs::create_dir_all(&dir);

    // Case 1: data URL (e.g. from web file picker)
    if let Some(rest) = trimmed.strip_prefix("data:image/") {
        if let Some((mime_part, b64_part)) = rest.split_once(";base64,") {
            let ext = match mime_part.to_lowercase().as_str() {
                "jpeg" | "jpg" => "jpg",
                "webp" => "webp",
                _ => "png",
            };
            if let Ok(bytes) = base64::engine::general_purpose::STANDARD.decode(b64_part.trim()) {
                let dest = dir.join(format!("{stem}.{ext}"));
                if fs::write(&dest, bytes).is_ok() {
                    return dest.to_string_lossy().to_string();
                }
            }
        }
        return trimmed.to_string();
    }

    // Case 2: local file path
    let src = Path::new(trimmed);
    if is_path_inside_dir(src, &dir) {
        return trimmed.to_string();
    }
    if src.is_file() {
        let ext = src
            .extension()
            .and_then(|e| e.to_str())
            .filter(|e| !e.is_empty() && e.len() <= 5)
            .unwrap_or("png");
        let dest = dir.join(format!("{stem}.{ext}"));
        if fs::copy(src, &dest).is_ok() {
            return dest.to_string_lossy().to_string();
        }
    }

    trimmed.to_string()
}

fn ensure_character_image_copied(workspace: &str, handle: &str, id: &str, image_path: &str) -> String {
    let stem = character_stem(handle, id);
    ensure_character_image_copied_with_stem(workspace, &stem, image_path)
}

fn ensure_character_panels_copied(
    workspace: &str,
    handle: &str,
    id: &str,
    panels: Vec<crate::gallery::CharacterSheetPanel>,
) -> Vec<crate::gallery::CharacterSheetPanel> {
    if workspace.trim().is_empty() || panels.is_empty() {
        return panels;
    }
    let stem = character_stem(handle, id);
    let panels_folder_name = format!("{stem}_panels");
    let dir = characters_dir(workspace);
    let panels_dir = dir.join(&panels_folder_name);
    let _ = fs::create_dir_all(&panels_dir);

    let ws_root = Path::new(workspace);
    let mut out = Vec::with_capacity(panels.len());
    for (idx, mut panel) in panels.into_iter().enumerate() {
        let src_candidate = {
            let direct = PathBuf::from(panel.path.trim());
            if direct.is_file() {
                Some(direct)
            } else if !panel.relative_path.trim().is_empty() {
                let rel = ws_root.join(panel.relative_path.trim());
                if rel.is_file() { Some(rel) } else { None }
            } else {
                None
            }
        };

        if let Some(src) = src_candidate {
            if is_path_inside_dir(&src, &panels_dir) {
                if let Some(fname) = src.file_name().and_then(|s| s.to_str()) {
                    panel.relative_path = format!("characters/{panels_folder_name}/{fname}");
                }
                panel.path = src.to_string_lossy().to_string();
            } else {
                let ext = src
                    .extension()
                    .and_then(|e| e.to_str())
                    .filter(|e| !e.is_empty() && e.len() <= 5)
                    .unwrap_or("png");
                let fname = format!("{:02}_{}.{}", idx + 1, sanitize_filename_token(&panel.role), ext);
                let dest = panels_dir.join(&fname);
                if fs::copy(&src, &dest).is_ok() {
                    panel.path = dest.to_string_lossy().to_string();
                    panel.relative_path = format!("characters/{panels_folder_name}/{fname}");
                }
            }
        }
        out.push(panel);
    }
    out
}

/// One-time automatic migration from `<workspace>/characters.json` -> `<workspace>/characters/characters.json`
/// plus copying referenced character images into `<workspace>/characters/`.
fn migrate_legacy_characters_if_needed(workspace: &str) {
    if workspace.trim().is_empty() {
        return;
    }
    let new_path = characters_file(workspace);
    let old_path = legacy_characters_file(workspace);
    if new_path.exists() || !old_path.is_file() {
        return;
    }

    if let Ok(content) = fs::read_to_string(&old_path) {
        if let Ok(mut store) = serde_json::from_str::<CharactersStore>(&content) {
            for card in &mut store.characters {
                if !card.image_path.trim().is_empty() {
                    card.image_path = ensure_character_image_copied(
                        workspace,
                        &card.handle,
                        &card.id,
                        &card.image_path,
                    );
                }
            }
            if save_store(workspace, &store).is_ok() {
                let _ = fs::remove_file(&old_path);
            }
        }
    }
}

pub fn normalize_handle(raw: &str) -> String {
    let cleaned: String = raw
        .trim()
        .trim_start_matches('@')
        .chars()
        .filter(|c| c.is_alphanumeric() || *c == '_' || *c == '-')
        .collect();
    if cleaned.is_empty() {
        "Hero".to_string()
    } else {
        cleaned
    }
}

pub fn list_characters(workspace: &str) -> Vec<CharacterCard> {
    if workspace.trim().is_empty() {
        return Vec::new();
    }
    migrate_legacy_characters_if_needed(workspace);
    let path = characters_file(workspace);
    if !path.exists() {
        return Vec::new();
    }
    fs::read_to_string(&path)
        .ok()
        .and_then(|s| serde_json::from_str::<CharactersStore>(&s).ok())
        .map(|st| st.characters)
        .unwrap_or_default()
}

fn save_store(workspace: &str, store: &CharactersStore) -> Result<(), String> {
    if workspace.trim().is_empty() {
        return Err("Рабочая папка не настроена.".to_string());
    }
    let path = characters_file(workspace);
    if let Some(parent) = path.parent() {
        fs::create_dir_all(parent).map_err(|e| format!("Ошибка создания папки: {e}"))?;
    }
    let json = serde_json::to_string_pretty(store)
        .map_err(|e| format!("Ошибка сериализации characters.json: {e}"))?;
    fs::write(&path, json).map_err(|e| format!("Ошибка записи characters.json: {e}"))
}

pub fn save_character_card(workspace: &str, mut card: CharacterCard) -> Result<Vec<CharacterCard>, String> {
    card.handle = normalize_handle(&card.handle);
    if card.display_name.trim().is_empty() {
        card.display_name = card.handle.clone();
    }
    if card.id.trim().is_empty() {
        card.id = format!("char_{}", uuid::Uuid::new_v4());
    }
    if card.created_at.trim().is_empty() {
        card.created_at = format!(
            "{}",
            std::time::SystemTime::now()
                .duration_since(std::time::UNIX_EPOCH)
                .unwrap_or_default()
                .as_secs()
        );
    }

    if !card.image_path.trim().is_empty() {
        card.image_path = ensure_character_image_copied(
            workspace,
            &card.handle,
            &card.id,
            &card.image_path,
        );
    }
    if let Some(ref outfit_path) = card.outfit_sheet_path {
        if !outfit_path.trim().is_empty() {
            let stem = format!("{}_outfit", character_stem(&card.handle, &card.id));
            let copied = ensure_character_image_copied_with_stem(workspace, &stem, outfit_path);
            card.outfit_sheet_path = if copied.trim().is_empty() { None } else { Some(copied) };
        }
    }
    if !card.panels.is_empty() {
        card.panels = ensure_character_panels_copied(
            workspace,
            &card.handle,
            &card.id,
            std::mem::take(&mut card.panels),
        );
    }

    let mut list = list_characters(workspace);
    if let Some(pos) = list
        .iter()
        .position(|c| c.id == card.id || c.handle.eq_ignore_ascii_case(&card.handle))
    {
        list[pos] = card;
    } else {
        list.insert(0, card);
    }
    save_store(
        workspace,
        &CharactersStore {
            characters: list.clone(),
        },
    )?;
    Ok(list)
}

pub fn delete_character_card(workspace: &str, id_or_handle: &str) -> Result<Vec<CharacterCard>, String> {
    let target = id_or_handle.trim().trim_start_matches('@');
    let mut list = list_characters(workspace);
    let dir = characters_dir(workspace);
    for c in &list {
        if c.id == target || c.handle.eq_ignore_ascii_case(target) {
            let p = Path::new(c.image_path.trim());
            if !c.image_path.trim().is_empty() && is_path_inside_dir(p, &dir) && p.is_file() {
                let _ = fs::remove_file(p);
            }
            if let Some(ref outfit_p) = c.outfit_sheet_path {
                let op = Path::new(outfit_p.trim());
                if !outfit_p.trim().is_empty() && is_path_inside_dir(op, &dir) && op.is_file() {
                    let _ = fs::remove_file(op);
                }
            }
            let panels_dir = dir.join(format!("{}_panels", character_stem(&c.handle, &c.id)));
            if panels_dir.is_dir() && is_path_inside_dir(&panels_dir, &dir) {
                let _ = fs::remove_dir_all(&panels_dir);
            }
            for panel in &c.panels {
                let pp = Path::new(panel.path.trim());
                if !panel.path.trim().is_empty() && is_path_inside_dir(pp, &dir) {
                    if let Some(parent) = pp.parent() {
                        if parent != dir && parent.is_dir() && is_path_inside_dir(parent, &dir) {
                            let _ = fs::remove_dir_all(parent);
                            break;
                        }
                    }
                    if pp.is_file() {
                        let _ = fs::remove_file(pp);
                    }
                }
            }
        }
    }
    list.retain(|c| c.id != target && !c.handle.eq_ignore_ascii_case(target));
    save_store(
        workspace,
        &CharactersStore {
            characters: list.clone(),
        },
    )?;
    Ok(list)
}

fn replace_case_insensitive_unicode(haystack: &str, needle: &str, replacement: &str) -> String {
    if needle.is_empty() {
        return haystack.to_string();
    }
    let needle_chars: Vec<char> = needle.chars().flat_map(|c| c.to_lowercase()).collect();
    if needle_chars.is_empty() {
        return haystack.to_string();
    }

    let hay_chars: Vec<(usize, char)> = haystack.char_indices().collect();
    let mut out = String::with_capacity(haystack.len());
    let mut i = 0usize;

    while i < hay_chars.len() {
        let mut matched_len = None;
        let mut j = i;
        let mut n_idx = 0usize;
        while j < hay_chars.len() && n_idx < needle_chars.len() {
            let mut lc = hay_chars[j].1.to_lowercase();
            let mut ok = true;
            for ch in lc.by_ref() {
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
        if n_idx == needle_chars.len() {
            matched_len = Some(j - i);
        }

        if let Some(len) = matched_len {
            out.push_str(replacement);
            i += len;
        } else {
            out.push(hay_chars[i].1);
            i += 1;
        }
    }

    out
}

fn panel_minimax_priority(role: &str) -> usize {
    match role {
        "face_front" | "expr_neutral" => 0,
        "body_front" => 1,
        "face_3q" | "face_3q_right" | "body_3q" => 2,
        "body_side" | "face_profile_left" => 3,
        "body_back" | "face_back" => 4,
        "face_3q_left" | "face_profile_right" => 5,
        _ if role.starts_with("expr_") => 6,
        _ => 7,
    }
}

pub fn resolve_character_mentions(workspace: &str, prompt: &str) -> ResolvedCharacterMentions {
    let cards = list_characters(workspace);
    if cards.is_empty() || !prompt.contains('@') {
        return ResolvedCharacterMentions {
            expanded_prompt: prompt.to_string(),
            matched_cards: Vec::new(),
            reference_images: Vec::new(),
            reference_image_roles: Vec::new(),
        };
    }

    let mut expanded = prompt.to_string();
    let mut matched = Vec::new();
    let mut ref_imgs = Vec::new();
    let mut ref_roles = Vec::new();

    // Sort longest handles first to avoid partial prefix replacement (@Kat vs @Katya)
    let mut sorted = cards;
    sorted.sort_by(|a, b| b.handle.chars().count().cmp(&a.handle.chars().count()));

    for card in sorted {
        let token = format!("@{}", card.handle);
        let lower_exp = expanded.to_lowercase();
        let lower_tok = token.to_lowercase();
        if lower_exp.contains(&lower_tok) {
            let replacement = if !card.description_en.trim().is_empty() {
                card.description_en.trim().to_string()
            } else if !card.description_ru.trim().is_empty() {
                card.description_ru.trim().to_string()
            } else {
                card.display_name.clone()
            };
            expanded = replace_case_insensitive_unicode(&expanded, &token, &replacement);
            matched.push(card);
        }
    }

    let per_char_budget = match matched.len() {
        0 | 1 => 4,
        2 => 3,
        _ => 2,
    };
    let ws_root = Path::new(workspace);

    for card in &matched {
        if ref_imgs.len() >= 9 {
            break;
        }
        let use_panels = card.ref2va_export_mode.as_deref() != Some("sheet") && !card.panels.is_empty();
        let mut added_for_card = 0usize;

        if use_panels {
            let mut sorted_panels: Vec<&crate::gallery::CharacterSheetPanel> =
                card.panels.iter().collect();
            sorted_panels.sort_by_key(|p| (panel_minimax_priority(&p.role), p.order));

            for panel in sorted_panels {
                if added_for_card >= per_char_budget || ref_imgs.len() >= 9 {
                    break;
                }
                let resolved_path = {
                    let direct = PathBuf::from(panel.path.trim());
                    if direct.is_file() {
                        Some(direct.to_string_lossy().to_string())
                    } else if !panel.relative_path.trim().is_empty() {
                        let rel = ws_root.join(panel.relative_path.trim());
                        if rel.is_file() {
                            Some(rel.to_string_lossy().to_string())
                        } else {
                            None
                        }
                    } else {
                        None
                    }
                };
                if let Some(p_str) = resolved_path {
                    if !ref_imgs.contains(&p_str) {
                        ref_imgs.push(p_str);
                        let role_tag = if panel.headless {
                            format!("{}, headless", panel.role)
                        } else {
                            panel.role.clone()
                        };
                        ref_roles.push(role_tag);
                        added_for_card += 1;
                    }
                }
            }
        }

        if added_for_card == 0
            && !card.image_path.trim().is_empty()
            && !ref_imgs.contains(&card.image_path)
            && ref_imgs.len() < 9
        {
            ref_imgs.push(card.image_path.clone());
            ref_roles.push("character_sheet".to_string());
        }
    }

    ResolvedCharacterMentions {
        expanded_prompt: expanded,
        matched_cards: matched,
        reference_images: ref_imgs,
        reference_image_roles: ref_roles,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_character_crud_and_mention_resolution() {
        let tmp = std::env::temp_dir().join(format!("xaxix_chars_test_{}", uuid::Uuid::new_v4()));
        fs::create_dir_all(&tmp).unwrap();
        let ws = tmp.to_string_lossy().to_string();

        let card = CharacterCard {
            id: String::new(),
            handle: "@Katya".to_string(),
            display_name: "Катя".to_string(),
            description_en: "a 24-year-old woman with copper wavy hair and green eyes in a black leather jacket".to_string(),
            description_ru: "Рыжая девушка 24 лет в чёрной кожаной куртке".to_string(),
            image_path: "G:\\XAXiX_Workspace\\output\\katya_sheet.png".to_string(),
            created_at: String::new(),
            ..Default::default()
        };

        let list = save_character_card(&ws, card).unwrap();
        assert_eq!(list.len(), 1);
        assert_eq!(list[0].handle, "Katya");

        let resolved = resolve_character_mentions(&ws, "@katya walks along a rainy neon street");
        assert!(resolved.expanded_prompt.contains("copper wavy hair"));
        assert!(!resolved.expanded_prompt.to_lowercase().contains("@katya"));
        assert_eq!(resolved.matched_cards.len(), 1);
        assert_eq!(resolved.reference_images, vec!["G:\\XAXiX_Workspace\\output\\katya_sheet.png"]);

        let after_del = delete_character_card(&ws, "Katya").unwrap();
        assert!(after_del.is_empty());

        // Cyrillic handle + Russian-only description fallback
        let ru_card = CharacterCard {
            id: String::new(),
            handle: "@Аня".to_string(),
            display_name: "Аня".to_string(),
            description_en: String::new(),
            description_ru: "светло-русая девушка 25 лет с зелёными глазами".to_string(),
            image_path: "G:\\XAXiX_Workspace\\output\\anya.png".to_string(),
            created_at: String::new(),
            ..Default::default()
        };
        save_character_card(&ws, ru_card).unwrap();
        let ru_res = resolve_character_mentions(&ws, "@АНЯ пьёт кофе в кафе");
        assert!(ru_res.expanded_prompt.contains("зелёными глазами"));
        assert!(!ru_res.expanded_prompt.contains('@'));

        let _ = fs::remove_dir_all(&tmp);
    }

    #[test]
    fn test_character_panels_copy_budget_and_cleanup() {
        let tmp = std::env::temp_dir().join(format!("xaxix_chars_panels_{}", uuid::Uuid::new_v4()));
        let src_dir = tmp.join("src_panels");
        fs::create_dir_all(&src_dir).unwrap();
        let ws = tmp.to_string_lossy().to_string();

        let mk_panel = |name: &str, role: &str, headless: bool, order: usize| {
            let p = src_dir.join(format!("{name}_{role}.png"));
            fs::write(&p, b"fake_png_bytes").unwrap();
            crate::gallery::CharacterSheetPanel {
                role: role.to_string(),
                group: if role.starts_with("face") { "head".to_string() } else { "body".to_string() },
                label_ru: role.to_string(),
                path: p.to_string_lossy().to_string(),
                relative_path: String::new(),
                width: 640,
                height: 640,
                headless,
                order,
            }
        };

        for (h, n) in [("Alpha", "А"), ("Beta", "Б"), ("Gamma", "Г")] {
            let sheet = src_dir.join(format!("{h}.png"));
            fs::write(&sheet, b"sheet").unwrap();
            let panels = vec![
                mk_panel(h, "body_back", true, 3),
                mk_panel(h, "face_front", false, 0),
                mk_panel(h, "body_front", true, 1),
                mk_panel(h, "body_side", false, 2),
                mk_panel(h, "face_3q", false, 4),
            ];
            let card = CharacterCard {
                handle: format!("@{h}"),
                display_name: n.to_string(),
                description_en: format!("{h} hero"),
                image_path: sheet.to_string_lossy().to_string(),
                panels,
                ..Default::default()
            };
            save_character_card(&ws, card).unwrap();
        }

        // Verify panels copied into characters/*_panels/ and deleted cleanly later
        let cards = list_characters(&ws);
        assert_eq!(cards.len(), 3);
        let alpha = cards.iter().find(|c| c.handle == "Alpha").unwrap();
        let alpha_panels_dir = characters_dir(&ws).join(format!("{}_panels", character_stem(&alpha.handle, &alpha.id)));
        assert!(alpha_panels_dir.is_dir());

        // 1 character -> up to 4 panels sorted MiniMax priority (face_front -> body_front -> face_3q -> body_side)
        let r1 = resolve_character_mentions(&ws, "@Alpha in dark alley");
        assert_eq!(r1.reference_images.len(), 4);
        assert_eq!(r1.reference_image_roles[0], "face_front");
        assert_eq!(r1.reference_image_roles[1], "body_front, headless");

        // 2 characters -> up to 3 each (6 total)
        let r2 = resolve_character_mentions(&ws, "@Alpha meets @Beta");
        assert_eq!(r2.reference_images.len(), 6);

        // 3 characters -> up to 2 each (6 total)
        let r3 = resolve_character_mentions(&ws, "@Alpha @Beta @Gamma");
        assert_eq!(r3.reference_images.len(), 6);

        // Toggle sheet export mode falls back to full sheet
        let mut sheet_only = alpha.clone();
        sheet_only.ref2va_export_mode = Some("sheet".to_string());
        save_character_card(&ws, sheet_only).unwrap();
        let r_sheet = resolve_character_mentions(&ws, "@Alpha alone");
        assert_eq!(r_sheet.reference_images.len(), 1);
        assert_eq!(r_sheet.reference_image_roles, vec!["character_sheet"]);

        // Deleting removes *_panels directory inside characters/
        delete_character_card(&ws, "Alpha").unwrap();
        assert!(!alpha_panels_dir.exists());

        let _ = fs::remove_dir_all(&tmp);
    }
}
