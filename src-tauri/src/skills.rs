use serde::{Deserialize, Serialize};
use std::collections::HashMap;
use std::fs;
use std::io::Read;
use std::path::{Path, PathBuf};

use crate::prompt_agent::{
    SKILL_IMAGE_CHARSHEET, SKILL_IMAGE_EDIT, SKILL_IMAGE_REF, SKILL_IMAGE_TXT2IMG,
    SKILL_MOSS_EDIT, SKILL_MOSS_REF, SKILL_MOSS_TXT2IMG,
    SKILL_QWEN21_CHARSHEET, SKILL_QWEN21_EDIT, SKILL_QWEN21_REF, SKILL_QWEN21_TXT2IMG,
    SKILL_VIDEO_FLF2VID, SKILL_VIDEO_IMG2VID, SKILL_VIDEO_REF2VID, SKILL_VIDEO_TXT2VID,
};

const SKILL_AUTO_ACTING: &str = r#"# Скилл «Актёрская игра и диалоги»
- Описывай мимику и эмоции через конкретные физические проявления: суженные или широко раскрытые глаза, дрожание нижней губы, лёгкий наклон головы, напряжённые скулы, прерывистое дыхание.
- Если в сцене есть речь, оформляй её в формате `<d>[Russian] ... </d>` (или соответствующий язык оригинала), избегая шёпота, если речь должна быть отчётливо слышна.
- Камера должна акцентировать крупный или средний план лица в моменты ключевых эмоций."#;

const SKILL_AUTO_ACTING_EN: &str = r#"# Acting & Dialogue Skill
- Describe facial expressions and emotions through concrete physical cues: narrowed or wide-open eyes, trembling lower lip, slight head tilt, tense jaw, uneven breathing.
- When a character speaks, format dialogue as `<d>[English] ... </d>` (or the scene's original spoken language), avoiding whispering when speech should be clearly audible.
- Frame close-up or medium-close-up shots of the face during key emotional beats."#;

const SKILL_AUTO_ANIME: &str = r#"# Скилл «2D Аниме и манга-стилизация»
- Начинай `prompt_en` строго со стилевых тегов: `2D anime illustration, vibrant anime art style, cel shading, clean crisp lineart, `.
- Описывай выразительные аниме-глаза, стилизованные блики на волосах, динамичные складки одежды и атмосферный свет.
- Категорически избегай терминов фотореализма (`photorealistic`, `skin pores`, `85mm lens`, `raw photo`, `DSLR`)."#;

const SKILL_AUTO_ANIME_EN: &str = r#"# 2D Anime & Manga Style Skill
- Start `prompt_en` strictly with style tags: `2D anime illustration, vibrant anime art style, cel shading, clean crisp lineart, `.
- Describe expressive anime eyes, stylized hair highlights, dynamic clothing folds, and atmospheric lighting.
- Strictly avoid photorealism terms (`photorealistic`, `skin pores`, `85mm lens`, `raw photo`, `DSLR`)."#;

const AUTO_ACTING_KEYWORDS_RU: &[&str] = &[
    "актер", "актёр", "диалог", "реплик", "эмоци", "плач", "слез", "слёз",
    "шепчет", "кричит", "разговор", "мимика",
];
const AUTO_ACTING_KEYWORDS_EN: &[&str] = &[
    "actor", "acting", "dialogue", "dialog", "line", "lines", "emotion",
    "cry", "crying", "tears", "whisper", "whispering", "shout", "shouting",
    "talking", "speech", "expression", "facial",
];
const AUTO_ANIME_KEYWORDS_RU: &[&str] = &[
    "аниме", "анимэ", "anime", "манга", "manga", "сел-шейдинг", "cel shading",
];
const AUTO_ANIME_KEYWORDS_EN: &[&str] = &[
    "anime", "manga", "cel shading", "2d", "lineart",
];

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
pub struct SkillEntry {
    pub id: String,
    pub name: String,
    pub description: String,
    pub mode: String, // "always" | "auto" | "off"
    pub keywords: Vec<String>,
    pub category: String, // "image" | "video" | "all"
    pub source: String,   // "builtin" | "custom"
    pub is_overridden: bool,
    pub content: String,
}

#[derive(Debug, Clone, Serialize, Deserialize, Default)]
struct SkillOverride {
    pub mode: String,
    #[serde(default)]
    pub keywords: Option<Vec<String>>,
}

#[derive(Debug, Clone, Serialize, Deserialize, Default)]
struct SkillsConfigFile {
    #[serde(default)]
    pub overrides: HashMap<String, SkillOverride>,
}

#[derive(Debug, Clone, Default)]
pub struct SkillFrontmatter {
    pub name: Option<String>,
    pub description: Option<String>,
    pub mode: Option<String>,
    pub category: Option<String>,
    pub keywords: Vec<String>,
}

pub fn normalize_skill_mode(mode: &str) -> Result<String, String> {
    let m = mode.trim().to_lowercase();
    match m.as_str() {
        "always" | "auto" | "off" => Ok(m),
        _ => Err(format!(
            "Недопустимый режим скилла '{mode}'. Допустимы: always, auto, off."
        )),
    }
}

pub fn sanitize_skill_id(raw: &str) -> String {
    let mut out = String::new();
    let mut last_dash = false;
    for ch in raw.trim().to_lowercase().chars() {
        if ch.is_ascii_alphanumeric() || ch == '_' {
            out.push(ch);
            last_dash = false;
        } else if !last_dash && !out.is_empty() {
            out.push('-');
            last_dash = true;
        }
    }
    let trimmed = out.trim_matches('-').to_string();
    if trimmed.is_empty() {
        "custom-skill".to_string()
    } else {
        trimmed
    }
}

pub fn parse_skill_frontmatter(raw: &str) -> (SkillFrontmatter, String) {
    let normalized = raw.replace("\r\n", "\n");
    let trimmed = normalized.trim_start_matches('\u{feff}');
    if !trimmed.starts_with("---\n") {
        return (SkillFrontmatter::default(), trimmed.trim().to_string());
    }

    let rest = &trimmed[4..];
    let Some(end_idx) = rest.find("\n---") else {
        return (SkillFrontmatter::default(), trimmed.trim().to_string());
    };

    let yaml_block = &rest[..end_idx];
    let body = rest[end_idx + 4..].trim_start_matches('\n').trim().to_string();

    let mut fm = SkillFrontmatter::default();
    let mut in_keywords_list = false;

    for line in yaml_block.lines() {
        let l = line.trim();
        if l.is_empty() || l.starts_with('#') {
            continue;
        }

        if in_keywords_list {
            if let Some(item) = l.strip_prefix("- ") {
                let kw = item.trim().trim_matches('"').trim_matches('\'').to_string();
                if !kw.is_empty() {
                    fm.keywords.push(kw);
                }
                continue;
            } else {
                in_keywords_list = false;
            }
        }

        if let Some((key, val_raw)) = l.split_once(':') {
            let key = key.trim().to_lowercase();
            let val = val_raw.trim().trim_matches('"').trim_matches('\'');
            match key.as_str() {
                "name" => fm.name = Some(val.to_string()),
                "description" => fm.description = Some(val.to_string()),
                "mode" => {
                    if let Ok(m) = normalize_skill_mode(val) {
                        fm.mode = Some(m);
                    }
                }
                "category" => {
                    let c = val.to_lowercase();
                    if matches!(c.as_str(), "image" | "video" | "all") {
                        fm.category = Some(c);
                    }
                }
                "keywords" => {
                    let raw_kw = val_raw.trim();
                    if raw_kw.is_empty() {
                        in_keywords_list = true;
                    } else if raw_kw.starts_with('[') && raw_kw.ends_with(']') {
                        let inner = &raw_kw[1..raw_kw.len() - 1];
                        for part in inner.split(',') {
                            let kw = part.trim().trim_matches('"').trim_matches('\'').to_string();
                            if !kw.is_empty() {
                                fm.keywords.push(kw);
                            }
                        }
                    } else {
                        for part in raw_kw.split(',') {
                            let kw = part.trim().trim_matches('"').trim_matches('\'').to_string();
                            if !kw.is_empty() {
                                fm.keywords.push(kw);
                            }
                        }
                    }
                }
                _ => {}
            }
        }
    }

    (fm, body)
}

fn builtin_skills_raw() -> Vec<SkillEntry> {
    builtin_skills_for_lang("ru")
}

fn builtin_skills_for_lang(lang: &str) -> Vec<SkillEntry> {
    let is_en = crate::i18n::normalize_ui_lang(Some(lang)) == "en";
    let tab_specs = [
        (
            "qwen21_txt2img",
            "Текст в изображение (Qwen Image 2.1)",
            "Text-to-Image (Qwen Image 2.1)",
            "Живые естественные описания сцен для Qwen Image 2.1 с точной анатомией и светом.",
            "Natural, vivid scene descriptions for Qwen Image 2.1 with accurate anatomy and lighting.",
            "image",
            SKILL_QWEN21_TXT2IMG,
        ),
        (
            "qwen21_ref",
            "Изображение по референсам (Qwen Image 2.1)",
            "Reference-to-Image (Qwen Image 2.1)",
            "Генерация по нескольким референсам (до 10 фото) с сохранением внешности, одежды и стиля.",
            "Multi-reference generation (up to 10 photos) preserving identity, clothing, and style.",
            "image",
            SKILL_QWEN21_REF,
        ),
        (
            "qwen21_edit",
            "Редактирование изображения (Qwen Image 2.1)",
            "Image Edit (Qwen Image 2.1)",
            "Точечная правка, замена объектов и редактирование кадра по маске или описанию.",
            "Targeted edits, object replacement, and masked inpainting from natural instructions.",
            "image",
            SKILL_QWEN21_EDIT,
        ),
        (
            "qwen21_charsheet",
            "Карта персонажа (Qwen Image 2.1)",
            "Character Sheet (Qwen Image 2.1)",
            "Пошаговая карта персонажа (4, 5 или 6 ракурсов) с единой внешностью и одеждой.",
            "Multi-angle character sheet (4, 5, or 6 views) with consistent identity and outfit.",
            "image",
            SKILL_QWEN21_CHARSHEET,
        ),
        (
            "image_txt2img",
            "Текст в изображение (FLUX Klein 9B)",
            "Text-to-Image (FLUX Klein 9B)",
            "Базовое правило генерации изображений по текстовому описанию для FLUX Klein 9B.",
            "Core text-to-image prompting rules for FLUX Klein 9B.",
            "image",
            SKILL_IMAGE_TXT2IMG,
        ),
        (
            "image_ref",
            "Изображение по референсам (FLUX Klein 9B)",
            "Reference-to-Image (FLUX Klein 9B)",
            "Генерация с опорой на прикреплённые референсы внешности, стиля и композиции.",
            "Generation guided by attached identity, style, and composition references.",
            "image",
            SKILL_IMAGE_REF,
        ),
        (
            "image_edit",
            "Редактирование изображения (FLUX Klein 9B)",
            "Image Edit (FLUX Klein 9B)",
            "Точечная правка, инпейнтинг и изменение элементов кадра по маске или описанию.",
            "Targeted editing, inpainting, and element modification by mask or instruction.",
            "image",
            SKILL_IMAGE_EDIT,
        ),
        (
            "image_charsheet",
            "Карта персонажа (FLUX Klein 9B)",
            "Character Sheet (FLUX Klein 9B)",
            "Создание листа персонажа с несколькими ракурсами и консистентной внешностью.",
            "Creates a multi-angle character sheet with consistent likeness.",
            "image",
            SKILL_IMAGE_CHARSHEET,
        ),
        (
            "moss_txt2img",
            "Текст в изображение (MOSS PM)",
            "Text-to-Image (MOSS PM)",
            "Специализированное правило для MOSS PM: точные позы, естественная анатомия и контроль деталей.",
            "Specialized MOSS PM rules: precise poses, natural anatomy, and detail control.",
            "image",
            SKILL_MOSS_TXT2IMG,
        ),
        (
            "moss_ref",
            "Изображение по референсам (MOSS PM)",
            "Reference-to-Image (MOSS PM)",
            "Работа с несколькими референсами (до 4 фото) с сохранением внешности и композиции.",
            "Multi-reference workflows (up to 4 photos) preserving likeness and composition.",
            "image",
            SKILL_MOSS_REF,
        ),
        (
            "moss_edit",
            "Редактирование изображения (MOSS PM)",
            "Image Edit (MOSS PM)",
            "Точечное редактирование и замена областей по маске или текстовой инструкции.",
            "Targeted editing and region replacement by mask or text instruction.",
            "image",
            SKILL_MOSS_EDIT,
        ),
        (
            "video_txt2vid",
            "Видео по тексту (MiniMax H3)",
            "Text-to-Video (MiniMax H3)",
            "Кинематографичные описания движения, камеры и звука для генерации видео по тексту.",
            "Cinematic motion, camera, and audio descriptions for text-to-video generation.",
            "video",
            SKILL_VIDEO_TXT2VID,
        ),
        (
            "video_img2vid",
            "Видео по изображению (MiniMax H3)",
            "Image-to-Video (MiniMax H3)",
            "Оживление стартового кадра с сохранением внешности, стиля и окружения.",
            "Animates a starting frame while preserving identity, style, and environment.",
            "video",
            SKILL_VIDEO_IMG2VID,
        ),
        (
            "video_flf2vid",
            "Первый и последний кадр (MiniMax H3)",
            "First & Last Frame (MiniMax H3)",
            "Плавный переход и естественное действие между двумя ключевыми кадрами.",
            "Smooth transition and natural motion between two key frames.",
            "video",
            SKILL_VIDEO_FLF2VID,
        ),
        (
            "video_ref2vid",
            "Видео по референсам (MiniMax H3)",
            "Reference-to-Video (MiniMax H3)",
            "Генерация видео с удержанием персонажей и объектов из референс-слотов.",
            "Video generation locking characters and objects from reference slots.",
            "video",
            SKILL_VIDEO_REF2VID,
        ),
    ];

    let mut items: Vec<SkillEntry> = tab_specs
        .into_iter()
        .map(|(id, name_ru, name_en, desc_ru, desc_en, cat, raw)| {
            let (_fm, body) = parse_skill_frontmatter(raw);
            SkillEntry {
                id: id.to_string(),
                name: if is_en { name_en } else { name_ru }.to_string(),
                description: if is_en { desc_en } else { desc_ru }.to_string(),
                mode: "off".to_string(),
                keywords: Vec::new(),
                category: cat.to_string(),
                source: "builtin".to_string(),
                is_overridden: false,
                content: body,
            }
        })
        .collect();

    // Built-in keyword-triggered auto skills
    let (_, acting_body) = parse_skill_frontmatter(if is_en {
        SKILL_AUTO_ACTING_EN
    } else {
        SKILL_AUTO_ACTING
    });
    let acting_kws = if is_en {
        AUTO_ACTING_KEYWORDS_EN
    } else {
        AUTO_ACTING_KEYWORDS_RU
    };
    items.push(SkillEntry {
        id: "auto_acting_dialogue".to_string(),
        name: if is_en {
            "Acting & Dialogue"
        } else {
            "Актёрская игра и диалоги"
        }
        .to_string(),
        description: if is_en {
            "Automatically activates when prompts mention emotions, facial expressions, or dialogue in video."
        } else {
            "Автоматически подключается при упоминании эмоций, мимики или диалогов в видео."
        }
        .to_string(),
        mode: "auto".to_string(),
        keywords: acting_kws.iter().map(|s| (*s).to_string()).collect(),
        category: "video".to_string(),
        source: "builtin".to_string(),
        is_overridden: false,
        content: acting_body,
    });

    let (_, anime_body) = parse_skill_frontmatter(if is_en {
        SKILL_AUTO_ANIME_EN
    } else {
        SKILL_AUTO_ANIME
    });
    let anime_kws = if is_en {
        AUTO_ANIME_KEYWORDS_EN
    } else {
        AUTO_ANIME_KEYWORDS_RU
    };
    items.push(SkillEntry {
        id: "auto_anime_style".to_string(),
        name: if is_en {
            "2D Anime & Manga Guide"
        } else {
            "2D Аниме и манга-гайд"
        }
        .to_string(),
        description: if is_en {
            "Automatically enforces 2D stylization and suppresses photo tags for anime prompts."
        } else {
            "Автоматически усиливает 2D-стилизацию и запрещает фото-теги при запросах про аниме."
        }
        .to_string(),
        mode: "auto".to_string(),
        keywords: anime_kws.iter().map(|s| (*s).to_string()).collect(),
        category: "image".to_string(),
        source: "builtin".to_string(),
        is_overridden: false,
        content: anime_body,
    });

    items
}

fn skills_dir(workspace: &str) -> PathBuf {
    Path::new(workspace).join("skills")
}

fn skills_config_path(workspace: &str) -> PathBuf {
    Path::new(workspace).join("skills_config.json")
}

fn load_skills_config(workspace: &str) -> SkillsConfigFile {
    let path = skills_config_path(workspace);
    if !path.exists() {
        return SkillsConfigFile::default();
    }
    fs::read_to_string(&path)
        .ok()
        .and_then(|s| serde_json::from_str::<SkillsConfigFile>(&s).ok())
        .unwrap_or_default()
}

fn save_skills_config(workspace: &str, cfg: &SkillsConfigFile) -> Result<(), String> {
    let path = skills_config_path(workspace);
    if let Some(parent) = path.parent() {
        fs::create_dir_all(parent).map_err(|e| format!("Не удалось создать папку конфига: {e}"))?;
    }
    let json = serde_json::to_string_pretty(cfg)
        .map_err(|e| format!("Ошибка сериализации skills_config.json: {e}"))?;
    fs::write(&path, json).map_err(|e| format!("Не удалось сохранить skills_config.json: {e}"))
}

fn extract_heading_or_summary(body: &str) -> (Option<String>, String) {
    let mut title = None;
    let mut summary = String::new();
    for line in body.lines() {
        let t = line.trim();
        if t.is_empty() {
            continue;
        }
        if title.is_none() && t.starts_with('#') {
            title = Some(t.trim_start_matches('#').trim().to_string());
            continue;
        }
        if summary.is_empty() && !t.starts_with('#') && !t.starts_with("---") {
            summary = t.chars().take(120).collect();
            break;
        }
    }
    (title, summary)
}

pub fn list_all_skills(workspace: &str) -> Vec<SkillEntry> {
    let lang = crate::i18n::resolve_ui_language(None, Some(workspace));
    list_all_skills_with_lang(workspace, lang)
}

pub fn list_all_skills_with_lang(workspace: &str, lang: &str) -> Vec<SkillEntry> {
    let builtins = builtin_skills_for_lang(lang);
    let mut map: HashMap<String, SkillEntry> = builtins
        .iter()
        .cloned()
        .map(|s| (s.id.clone(), s))
        .collect();
    let mut order: Vec<String> = builtins.into_iter().map(|s| s.id).collect();

    if !workspace.trim().is_empty() {
        let dir = skills_dir(workspace);
        if dir.exists() && dir.is_dir() {
            if let Ok(entries) = fs::read_dir(&dir) {
                for entry in entries.flatten() {
                    let path = entry.path();
                    let (id, skill_file) = if path.is_dir() {
                        let candidate = path.join("SKILL.md");
                        let md = if candidate.exists() {
                            candidate
                        } else {
                            continue;
                        };
                        let folder_name = path
                            .file_name()
                            .and_then(|n| n.to_str())
                            .unwrap_or("custom-skill");
                        (sanitize_skill_id(folder_name), md)
                    } else if matches!(
                        path.extension().and_then(|e| e.to_str()).map(|s| s.to_lowercase()).as_deref(),
                        Some("md") | Some("txt") | Some("markdown")
                    ) {
                        let stem = path.file_stem().and_then(|s| s.to_str()).unwrap_or("custom");
                        (sanitize_skill_id(stem), path.clone())
                    } else {
                        continue;
                    };

                    let Ok(raw) = fs::read_to_string(&skill_file) else {
                        continue;
                    };
                    let (fm, body) = parse_skill_frontmatter(&raw);
                    if body.is_empty() {
                        continue;
                    }
                    let (heading, summary) = extract_heading_or_summary(&body);
                    let default_mode = if fm.keywords.is_empty() {
                        "always".to_string()
                    } else {
                        "auto".to_string()
                    };

                    if let Some(existing) = map.get_mut(&id) {
                        // Custom override for a built-in skill
                        existing.content = body;
                        existing.is_overridden = true;
                        if let Some(n) = fm.name.or(heading) {
                            existing.name = n;
                        }
                        if let Some(d) = fm.description {
                            existing.description = d;
                        }
                        if !fm.keywords.is_empty() {
                            existing.keywords = fm.keywords;
                        }
                    } else {
                        order.push(id.clone());
                        map.insert(
                            id.clone(),
                            SkillEntry {
                                id: id.clone(),
                                name: fm.name.or(heading).unwrap_or_else(|| id.clone()),
                                description: fm
                                    .description
                                    .unwrap_or_else(|| {
                                        if summary.is_empty() {
                                            "Пользовательский скилл".to_string()
                                        } else {
                                            summary
                                        }
                                    }),
                                mode: fm.mode.unwrap_or(default_mode),
                                keywords: fm.keywords,
                                category: fm.category.unwrap_or_else(|| "all".to_string()),
                                source: "custom".to_string(),
                                is_overridden: false,
                                content: body,
                            },
                        );
                    }
                }
            }
        }

        let cfg = load_skills_config(workspace);
        for (id, ov) in cfg.overrides {
            if let Some(skill) = map.get_mut(&id) {
                if let Ok(m) = normalize_skill_mode(&ov.mode) {
                    skill.mode = m;
                }
                if let Some(kws) = ov.keywords {
                    skill.keywords = kws;
                }
            }
        }
    }

    order.into_iter().filter_map(|id| map.remove(&id)).collect()
}

pub fn set_skill_mode_and_keywords(
    workspace: &str,
    skill_id: &str,
    mode: &str,
    keywords: Option<Vec<String>>,
) -> Result<Vec<SkillEntry>, String> {
    if workspace.trim().is_empty() {
        return Err("Рабочая папка не настроена.".to_string());
    }
    let norm_mode = normalize_skill_mode(mode)?;
    let mut cfg = load_skills_config(workspace);
    cfg.overrides.insert(
        skill_id.to_string(),
        SkillOverride {
            mode: norm_mode,
            keywords,
        },
    );
    save_skills_config(workspace, &cfg)?;
    Ok(list_all_skills(workspace))
}

pub fn import_skill_from_file(workspace: &str, file_path: &str) -> Result<Vec<SkillEntry>, String> {
    if workspace.trim().is_empty() {
        return Err("Рабочая папка не настроена.".to_string());
    }
    let src = Path::new(file_path);
    if !src.exists() || !src.is_file() {
        return Err(format!("Файл скилла не найден: {file_path}"));
    }
    let meta = fs::metadata(src).map_err(|e| format!("Ошибка чтения файла: {e}"))?;
    if meta.len() > 10 * 1024 * 1024 {
        return Err("Файл скилла превышает 10 МБ.".to_string());
    }

    let ext = src
        .extension()
        .and_then(|e| e.to_str())
        .map(|s| s.to_lowercase())
        .unwrap_or_default();

    let dest_root = skills_dir(workspace);
    fs::create_dir_all(&dest_root).map_err(|e| format!("Не удалось создать папку skills: {e}"))?;

    let mut imported_ids = Vec::new();

    if matches!(ext.as_str(), "md" | "txt" | "markdown") {
        let raw = fs::read_to_string(src).map_err(|e| format!("Ошибка чтения текста: {e}"))?;
        let (fm, body) = parse_skill_frontmatter(&raw);
        if body.trim().is_empty() {
            return Err("Файл скилла пуст.".to_string());
        }
        let stem = src.file_stem().and_then(|s| s.to_str()).unwrap_or("custom-skill");
        let id = sanitize_skill_id(fm.name.as_deref().unwrap_or(stem));
        let skill_folder = dest_root.join(&id);
        fs::create_dir_all(&skill_folder).map_err(|e| format!("Ошибка создания папки скилла: {e}"))?;
        fs::write(skill_folder.join("SKILL.md"), raw)
            .map_err(|e| format!("Ошибка записи SKILL.md: {e}"))?;
        imported_ids.push(id);
    } else if matches!(ext.as_str(), "zip" | "skill") {
        let file = fs::File::open(src).map_err(|e| format!("Не удалось открыть архив: {e}"))?;
        let mut archive =
            zip::ZipArchive::new(file).map_err(|e| format!("Повреждённый ZIP-архив: {e}"))?;

        if archive.len() > 100 {
            return Err("Архив содержит слишком много файлов (максимум 100).".to_string());
        }

        let mut total_uncompressed: u64 = 0;
        let mut text_files: Vec<(PathBuf, String)> = Vec::new();

        for i in 0..archive.len() {
            let mut entry = archive
                .by_index(i)
                .map_err(|e| format!("Ошибка чтения элемента архива: {e}"))?;
            if entry.is_dir() {
                continue;
            }
            let Some(enclosed) = entry.enclosed_name().map(|p| p.to_path_buf()) else {
                return Err("Обнаружен небезопасный путь в архиве (zip-slip).".to_string());
            };
            let entry_ext = enclosed
                .extension()
                .and_then(|e| e.to_str())
                .map(|s| s.to_lowercase())
                .unwrap_or_default();
            if !matches!(entry_ext.as_str(), "md" | "txt" | "markdown") {
                continue;
            }
            total_uncompressed = total_uncompressed.saturating_add(entry.size());
            if total_uncompressed > 10 * 1024 * 1024 {
                return Err("Распакованный объём архива превышает 10 МБ.".to_string());
            }
            let mut content = String::new();
            entry
                .read_to_string(&mut content)
                .map_err(|e| format!("Файл в архиве не является валидным UTF-8 текстом: {e}"))?;
            text_files.push((enclosed, content));
        }

        if text_files.is_empty() {
            return Err("В архиве не найдено .md или .txt файлов скилла.".to_string());
        }

        // Check for SKILL.md or treat each markdown file as a skill
        let has_skill_md = text_files.iter().any(|(p, _)| {
            p.file_name()
                .and_then(|n| n.to_str())
                .map(|n| n.eq_ignore_ascii_case("SKILL.md"))
                .unwrap_or(false)
        });

        if has_skill_md {
            for (rel_path, content) in &text_files {
                let is_skill_md = rel_path
                    .file_name()
                    .and_then(|n| n.to_str())
                    .map(|n| n.eq_ignore_ascii_case("SKILL.md"))
                    .unwrap_or(false);
                if !is_skill_md {
                    continue;
                }
                let (fm, _) = parse_skill_frontmatter(content);
                let fallback_name = rel_path
                    .parent()
                    .and_then(|p| p.file_name())
                    .and_then(|n| n.to_str())
                    .or_else(|| src.file_stem().and_then(|s| s.to_str()))
                    .unwrap_or("custom-skill");
                let id = sanitize_skill_id(fm.name.as_deref().unwrap_or(fallback_name));
                let skill_folder = dest_root.join(&id);
                fs::create_dir_all(&skill_folder)
                    .map_err(|e| format!("Ошибка создания папки скилла: {e}"))?;
                fs::write(skill_folder.join("SKILL.md"), content)
                    .map_err(|e| format!("Ошибка записи SKILL.md: {e}"))?;
                imported_ids.push(id);
            }
        } else {
            for (rel_path, content) in &text_files {
                let (fm, body) = parse_skill_frontmatter(content);
                if body.trim().is_empty() {
                    continue;
                }
                let stem = rel_path
                    .file_stem()
                    .and_then(|s| s.to_str())
                    .unwrap_or("custom-skill");
                let id = sanitize_skill_id(fm.name.as_deref().unwrap_or(stem));
                let skill_folder = dest_root.join(&id);
                fs::create_dir_all(&skill_folder)
                    .map_err(|e| format!("Ошибка создания папки скилла: {e}"))?;
                fs::write(skill_folder.join("SKILL.md"), content)
                    .map_err(|e| format!("Ошибка записи SKILL.md: {e}"))?;
                imported_ids.push(id);
            }
        }
    } else {
        return Err("Поддерживаются только файлы .md, .txt, .zip и .skill.".to_string());
    }

    if imported_ids.is_empty() {
        return Err("Не удалось импортировать ни одного непустого скилла.".to_string());
    }

    Ok(list_all_skills(workspace))
}

pub fn delete_custom_skill(workspace: &str, skill_id: &str) -> Result<Vec<SkillEntry>, String> {
    if workspace.trim().is_empty() {
        return Err("Рабочая папка не настроена.".to_string());
    }
    let clean_id = sanitize_skill_id(skill_id);
    let dir = skills_dir(workspace);
    let folder = dir.join(&clean_id);
    if folder.exists() && folder.is_dir() {
        fs::remove_dir_all(&folder).map_err(|e| format!("Не удалось удалить папку скилла: {e}"))?;
    }
    for ext in ["md", "txt", "markdown"] {
        let f = dir.join(format!("{clean_id}.{ext}"));
        if f.exists() {
            let _ = fs::remove_file(&f);
        }
    }

    let mut cfg = load_skills_config(workspace);
    cfg.overrides.remove(skill_id);
    cfg.overrides.remove(&clean_id);
    let _ = save_skills_config(workspace, &cfg);

    Ok(list_all_skills(workspace))
}

fn transliterate_cyrillic_to_latin(input: &str) -> String {
    let mut out = String::with_capacity(input.len() * 2);
    for ch in input.chars() {
        let lower = ch.to_lowercase().next().unwrap_or(ch);
        let mapped = match lower {
            'а' => "a",
            'б' => "b",
            'в' => "v",
            'г' => "g",
            'д' => "d",
            'е' | 'ё' => "e",
            'ж' => "zh",
            'з' => "z",
            'и' | 'й' => "i",
            'к' => "k",
            'л' => "l",
            'м' => "m",
            'н' => "n",
            'о' => "o",
            'п' => "p",
            'р' => "r",
            'с' => "s",
            'т' => "t",
            'у' => "u",
            'ф' => "f",
            'х' => "h",
            'ц' => "ts",
            'ч' => "ch",
            'ш' => "sh",
            'щ' => "sch",
            'ы' => "y",
            'э' => "e",
            'ю' => "yu",
            'я' => "ya",
            'ъ' | 'ь' => "",
            _ => {
                out.push(lower);
                continue;
            }
        };
        out.push_str(mapped);
    }
    out
}

fn escape_yaml_scalar(s: &str) -> String {
    let cleaned = s.replace(['\r', '\n'], " ").replace('"', "'");
    format!("\"{}\"", cleaned.trim())
}

#[allow(clippy::too_many_arguments)]
pub fn save_custom_skill(
    workspace: &str,
    skill_id: Option<&str>,
    name: &str,
    description: &str,
    category: &str,
    mode: &str,
    keywords: Vec<String>,
    content: &str,
) -> Result<Vec<SkillEntry>, String> {
    if workspace.trim().is_empty() {
        return Err("Рабочая папка не настроена.".to_string());
    }
    let clean_name = name.trim();
    if clean_name.is_empty() {
        return Err("Укажите название правила.".to_string());
    }
    let clean_content = content.trim();
    if clean_content.is_empty() {
        return Err("Напишите текст инструкции для ИИ-помощника.".to_string());
    }
    let norm_mode = normalize_skill_mode(mode)?;
    let norm_cat = match category.trim().to_lowercase().as_str() {
        "image" => "image",
        "video" => "video",
        _ => "all",
    };

    let clean_keywords: Vec<String> = keywords
        .into_iter()
        .map(|k| k.trim().to_string())
        .filter(|k| !k.is_empty())
        .collect();

    let builtin_ids: std::collections::HashSet<String> = builtin_skills_raw()
        .into_iter()
        .map(|s| s.id)
        .collect();

    let dir = skills_dir(workspace);
    fs::create_dir_all(&dir).map_err(|e| format!("Не удалось создать папку правил: {e}"))?;

    let final_id = if let Some(existing_id) = skill_id.map(str::trim).filter(|s| !s.is_empty()) {
        let sanitized = sanitize_skill_id(existing_id);
        if builtin_ids.contains(&sanitized) {
            return Err("Встроенное системное правило нельзя перезаписать.".to_string());
        }
        sanitized
    } else {
        let transliterated = transliterate_cyrillic_to_latin(clean_name);
        let base = sanitize_skill_id(&transliterated);
        let mut candidate = base.clone();
        let mut idx = 2usize;
        while builtin_ids.contains(&candidate)
            || dir.join(&candidate).exists()
            || dir.join(format!("{candidate}.md")).exists()
            || dir.join(format!("{candidate}.txt")).exists()
        {
            candidate = format!("{base}-{idx}");
            idx += 1;
        }
        candidate
    };

    let clean_desc = if description.trim().is_empty() {
        clean_content
            .lines()
            .map(str::trim)
            .find(|l| !l.is_empty() && !l.starts_with('#'))
            .unwrap_or("Пользовательское правило")
            .chars()
            .take(120)
            .collect::<String>()
    } else {
        description.trim().to_string()
    };

    let mut md = String::new();
    md.push_str("---\n");
    md.push_str(&format!("name: {}\n", escape_yaml_scalar(clean_name)));
    md.push_str(&format!("description: {}\n", escape_yaml_scalar(&clean_desc)));
    md.push_str(&format!("category: {norm_cat}\n"));
    md.push_str(&format!("mode: {norm_mode}\n"));
    if !clean_keywords.is_empty() {
        md.push_str("keywords:\n");
        for kw in &clean_keywords {
            md.push_str(&format!("  - {}\n", escape_yaml_scalar(kw)));
        }
    }
    md.push_str("---\n\n");
    md.push_str(clean_content);
    md.push('\n');

    // Write into skills/<id>/SKILL.md (clean up legacy flat <id>.md if editing)
    let skill_folder = dir.join(&final_id);
    fs::create_dir_all(&skill_folder)
        .map_err(|e| format!("Не удалось создать папку правила: {e}"))?;
    fs::write(skill_folder.join("SKILL.md"), md)
        .map_err(|e| format!("Не удалось сохранить правило: {e}"))?;

    for ext in ["md", "txt", "markdown"] {
        let flat = dir.join(format!("{final_id}.{ext}"));
        if flat.exists() {
            let _ = fs::remove_file(&flat);
        }
    }

    // Clear stale override in skills_config.json so the saved mode/keywords take effect immediately
    let mut cfg = load_skills_config(workspace);
    if cfg.overrides.remove(&final_id).is_some() {
        let _ = save_skills_config(workspace, &cfg);
    }

    Ok(list_all_skills(workspace))
}

/// Composes skills for `execute_enhance_prompt` in KV-cache-friendly order:
/// - `always_prefix`: all `always` skills matching category (placed before variable target/LoRA sections)
/// - `target_and_auto`: the target tab skill + keyword-triggered `auto` skills
pub fn compose_skills_for_prompt(
    workspace: &str,
    tab_skill_id: &str,
    category: &str,
    user_prompt: &str,
) -> (String, String) {
    let lang = crate::i18n::resolve_ui_language(None, Some(workspace));
    compose_skills_for_prompt_with_lang(workspace, tab_skill_id, category, user_prompt, lang)
}

pub fn compose_skills_for_prompt_with_lang(
    workspace: &str,
    tab_skill_id: &str,
    category: &str,
    user_prompt: &str,
    lang: &str,
) -> (String, String) {
    let is_en = crate::i18n::normalize_ui_lang(Some(lang)) == "en";
    let all = list_all_skills_with_lang(workspace, lang);
    let cfg = if workspace.trim().is_empty() {
        SkillsConfigFile::default()
    } else {
        load_skills_config(workspace)
    };
    let lower_prompt = user_prompt.to_lowercase().replace('ё', "е");
    let tab_lower = tab_skill_id.to_lowercase();
    let target_norm = match tab_lower.as_str() {
        "txt2img" | "image_txt2img" => "image_txt2img",
        "ref" | "ref2img" | "image_ref2img" | "image_ref" => "image_ref",
        "edit" | "image_edit" => "image_edit",
        "charsheet" | "image_charsheet" => "image_charsheet",
        "moss_txt2img" => "moss_txt2img",
        "moss_ref" | "moss_ref2img" => "moss_ref",
        "moss_edit" => "moss_edit",
        "moss_charsheet" => "moss_charsheet",
        "qwen21_txt2img" => "qwen21_txt2img",
        "qwen21_ref" | "qwen21_ref2img" => "qwen21_ref",
        "qwen21_edit" => "qwen21_edit",
        "qwen21_charsheet" | "qwen21_char_sheet" => "qwen21_charsheet",
        "txt2vid" | "video_txt2vid" => "video_txt2vid",
        "img2vid" | "video_img2vid" => "video_img2vid",
        "flf2vid" | "video_flf2vid" => "video_flf2vid",
        "ref2vid" | "video_ref2vid" => "video_ref2vid",
        other => other,
    };

    let mut always_parts = Vec::new();
    let mut target_parts = Vec::new();
    let mut auto_parts = Vec::new();

    for skill in &all {
        let cat_matches =
            skill.category == "all" || skill.category.eq_ignore_ascii_case(category);

        if skill.id == target_norm {
            target_parts.push(skill.content.clone());
            continue;
        }
        if !cat_matches {
            continue;
        }

        if skill.mode == "always" {
            let hdr = if is_en { "Skill" } else { "Скилл" };
            always_parts.push(format!("## {hdr} «{}»\n{}", skill.name, skill.content));
        } else if skill.mode == "auto" {
            let has_user_kw_override = cfg
                .overrides
                .get(&skill.id)
                .and_then(|ov| ov.keywords.as_ref())
                .is_some();
            let extra_kws: &[&str] = if !skill.is_overridden && !has_user_kw_override {
                match skill.id.as_str() {
                    "auto_acting_dialogue" => {
                        if is_en {
                            AUTO_ACTING_KEYWORDS_RU
                        } else {
                            AUTO_ACTING_KEYWORDS_EN
                        }
                    }
                    "auto_anime_style" => {
                        if is_en {
                            AUTO_ANIME_KEYWORDS_RU
                        } else {
                            AUTO_ANIME_KEYWORDS_EN
                        }
                    }
                    _ => &[],
                }
            } else {
                &[]
            };
            let matched = skill.keywords.iter().map(String::as_str).chain(extra_kws.iter().copied()).any(|kw| {
                let k = kw.trim().to_lowercase().replace('ё', "е");
                !k.is_empty() && lower_prompt.contains(&k)
            });
            if matched {
                let hdr = if is_en { "Auto-skill" } else { "Авто-скилл" };
                auto_parts.push(format!("## {hdr} «{}»\n{}", skill.name, skill.content));
            }
        }
    }

    if target_parts.is_empty() {
        let fallback = crate::prompt_agent::resolve_skill_markdown(tab_skill_id, category);
        target_parts.push(fallback.to_string());
    }

    let mut combined_target = target_parts.join("\n\n");
    if !auto_parts.is_empty() {
        combined_target.push_str("\n\n");
        combined_target.push_str(&auto_parts.join("\n\n"));
    }

    (always_parts.join("\n\n"), combined_target)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_parse_skill_frontmatter_and_keywords() {
        let raw = "---\nname: Cyberpunk Neon\ndescription: Неоновый стиль\nmode: auto\ncategory: image\nkeywords: [неон, киберпанк, cyberpunk]\n---\n\n# Body\nUse neon reflections.";
        let (fm, body) = parse_skill_frontmatter(raw);
        assert_eq!(fm.name.as_deref(), Some("Cyberpunk Neon"));
        assert_eq!(fm.mode.as_deref(), Some("auto"));
        assert_eq!(fm.category.as_deref(), Some("image"));
        assert_eq!(fm.keywords, vec!["неон", "киберпанк", "cyberpunk"]);
        assert!(body.contains("Use neon reflections."));
    }

    #[test]
    fn test_import_md_mode_toggle_and_compose_auto_always() {
        let tmp = std::env::temp_dir().join(format!("xaxix_skills_test_{}", uuid::Uuid::new_v4()));
        fs::create_dir_all(&tmp).unwrap();
        let ws = tmp.to_string_lossy().to_string();

        let md_path = tmp.join("cyber.md");
        fs::write(
            &md_path,
            "---\nname: Cyber Rule\nmode: auto\ncategory: image\nkeywords: [киберпанк]\n---\nAdd wet neon asphalt.",
        )
        .unwrap();

        let list = import_skill_from_file(&ws, md_path.to_str().unwrap()).unwrap();
        assert!(list.iter().any(|s| s.id == "cyber-rule" && s.source == "custom"));

        // Auto-skill triggers only when keyword is present
        let (_, target_no_kw) = compose_skills_for_prompt(&ws, "txt2img", "image", "девушка в лесу");
        assert!(!target_no_kw.contains("Add wet neon asphalt."));

        let (_, target_with_kw) =
            compose_skills_for_prompt(&ws, "txt2img", "image", "девушка в стиле киберпанк");
        assert!(target_with_kw.contains("Add wet neon asphalt."));

        // Switch to always -> appears in immutable prefix
        set_skill_mode_and_keywords(&ws, "cyber-rule", "always", None).unwrap();
        let (always_prefix, _) = compose_skills_for_prompt(&ws, "txt2img", "image", "просто портрет");
        assert!(always_prefix.contains("Add wet neon asphalt."));

        // Delete custom skill
        let after_del = delete_custom_skill(&ws, "cyber-rule").unwrap();
        assert!(!after_del.iter().any(|s| s.id == "cyber-rule"));

        let _ = fs::remove_dir_all(&tmp);
    }

    #[test]
    fn test_import_zip_rejects_zip_slip_and_imports_valid_zip() {
        let tmp = std::env::temp_dir().join(format!("xaxix_zip_skill_{}", uuid::Uuid::new_v4()));
        fs::create_dir_all(&tmp).unwrap();
        let ws = tmp.to_string_lossy().to_string();

        // 1. Valid zip with SKILL.md
        let valid_zip = tmp.join("my_pack.zip");
        {
            let f = fs::File::create(&valid_zip).unwrap();
            let mut zw = zip::ZipWriter::new(f);
            let opts = zip::write::SimpleFileOptions::default();
            zw.start_file("noir_pack/SKILL.md", opts).unwrap();
            use std::io::Write;
            zw.write_all(b"---\nname: Noir Pack\nmode: always\ncategory: all\n---\nHigh contrast chiaroscuro.")
                .unwrap();
            zw.finish().unwrap();
        }
        let skills = import_skill_from_file(&ws, valid_zip.to_str().unwrap()).unwrap();
        assert!(skills.iter().any(|s| s.id == "noir-pack" && s.mode == "always"));

        // 2. Zip with traversal path must be rejected
        let bad_zip = tmp.join("evil.zip");
        {
            let f = fs::File::create(&bad_zip).unwrap();
            let mut zw = zip::ZipWriter::new(f);
            let opts = zip::write::SimpleFileOptions::default();
            zw.start_file("../escape.md", opts).unwrap();
            use std::io::Write;
            zw.write_all(b"malicious").unwrap();
            zw.finish().unwrap();
        }
        let err = import_skill_from_file(&ws, bad_zip.to_str().unwrap()).unwrap_err();
        assert!(err.contains("zip-slip") || err.contains("небезопасный"));

        let _ = fs::remove_dir_all(&tmp);
    }

    #[test]
    fn test_qwen21_builtin_skills_registered_and_composed() {
        let all = list_all_skills("");
        for id in [
            "qwen21_txt2img",
            "qwen21_ref",
            "qwen21_edit",
            "qwen21_charsheet",
        ] {
            assert!(
                all.iter().any(|s| s.id == id && s.source == "builtin"),
                "Builtin skill {id} must be registered"
            );
        }
        let (_, ref_skill) = compose_skills_for_prompt("", "qwen21_ref2img", "image", "портрет");
        assert!(ref_skill.contains("<image10>"));
        let (_, edit_skill) = compose_skills_for_prompt("", "qwen21_edit", "image", "замени фон");
        assert!(edit_skill.contains("DO NOT write `<image1>`"));
        let (_, cs_skill) =
            compose_skills_for_prompt("", "qwen21_char_sheet", "image", "карта персонажа");
        assert!(cs_skill.contains("slot-neutral Character DNA"));
    }

    #[test]
    fn test_save_custom_skill_create_edit_cyrillic_and_protect_builtin() {
        let tmp =
            std::env::temp_dir().join(format!("xaxix_save_skill_{}", uuid::Uuid::new_v4()));
        fs::create_dir_all(&tmp).unwrap();
        let ws = tmp.to_string_lossy().to_string();

        // 1. Create Russian-named skill -> transliterated slug
        let list = save_custom_skill(
            &ws,
            None,
            "Киношный стиль 35мм",
            "Мягкий плёночный свет",
            "image",
            "auto",
            vec!["кино".to_string(), "35мм".to_string()],
            "Добавляй мягкий плёночный свет Kodak Portra 400.",
        )
        .unwrap();
        let created = list
            .iter()
            .find(|s| s.name == "Киношный стиль 35мм" && s.source == "custom")
            .expect("created skill must exist");
        assert_eq!(created.id, "kinoshnyi-stil-35mm");
        assert_eq!(created.mode, "auto");
        assert_eq!(created.category, "image");
        assert_eq!(created.keywords, vec!["кино", "35мм"]);

        // 2. Duplicate name gets -2 suffix
        let list2 = save_custom_skill(
            &ws,
            None,
            "Киношный стиль 35мм",
            "Второй вариант",
            "all",
            "always",
            vec![],
            "Второй текст инструкции.",
        )
        .unwrap();
        assert!(list2.iter().any(|s| s.id == "kinoshnyi-stil-35mm-2"));

        // 3. Edit existing skill updates mode & clears stale override
        set_skill_mode_and_keywords(&ws, "kinoshnyi-stil-35mm", "off", None).unwrap();
        let list3 = save_custom_skill(
            &ws,
            Some("kinoshnyi-stil-35mm"),
            "Киношный стиль обновлённый",
            "Обновлённое описание",
            "all",
            "always",
            vec![],
            "Всегда используй киношную композицию.",
        )
        .unwrap();
        let edited = list3
            .iter()
            .find(|s| s.id == "kinoshnyi-stil-35mm")
            .expect("edited skill must exist");
        assert_eq!(edited.name, "Киношный стиль обновлённый");
        assert_eq!(edited.mode, "always");
        assert_eq!(edited.category, "all");

        // 4. Builtin skill ID cannot be overwritten
        let err = save_custom_skill(
            &ws,
            Some("qwen21_txt2img"),
            "Hack",
            "",
            "image",
            "always",
            vec![],
            "override attempt",
        )
        .unwrap_err();
        assert!(err.contains("Встроенное"));

        let _ = fs::remove_dir_all(&tmp);
    }

    #[test]
    fn test_builtin_skills_en_metadata_and_content() {
        let list = list_all_skills_with_lang("", "en");
        let acting = list
            .iter()
            .find(|s| s.id == "auto_acting_dialogue")
            .expect("acting skill must exist");
        assert_eq!(acting.name, "Acting & Dialogue");
        assert!(acting.keywords.iter().any(|k| k == "whisper"));
        assert!(acting.keywords.iter().any(|k| k == "dialogue"));
        assert!(acting.content.contains("<d>[English]"));
        assert!(!acting.content.contains("[Russian]"));

        let anime = list
            .iter()
            .find(|s| s.id == "auto_anime_style")
            .expect("anime skill must exist");
        assert_eq!(anime.name, "2D Anime & Manga Guide");
        assert!(anime.keywords.iter().any(|k| k == "anime"));
    }

    #[test]
    fn test_compose_skills_auto_acting_triggers_on_english_prompt() {
        let (_always, target) = compose_skills_for_prompt_with_lang(
            "",
            "video_txt2vid",
            "video",
            "Close-up of an actor whispering a tense dialogue line with tears",
            "en",
        );
        assert!(target.contains("Auto-skill"));
        assert!(target.contains("Acting & Dialogue"));
        assert!(target.contains("<d>[English]"));
    }
}
