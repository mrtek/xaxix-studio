use serde::{Deserialize, Serialize};
use std::path::{Path, PathBuf};
use std::process::Command;

#[cfg(windows)]
use std::os::windows::process::CommandExt;

#[cfg(windows)]
const CREATE_NO_WINDOW: u32 = 0x0800_0000;

pub const WHISPER_MODEL_FILENAME: &str = "ggml-large-v3-turbo-q5_0.bin";
pub const WHISPER_BIN_URL: &str =
    "https://github.com/ggml-org/whisper.cpp/releases/download/b5907/whisper-bin-x64.zip";
pub const WHISPER_MODEL_URL: &str =
    "https://huggingface.co/ggerganov/whisper.cpp/resolve/main/ggml-large-v3-turbo-q5_0.bin";

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
pub struct TranscriptSegment {
    pub start_sec: f64,
    pub end_sec: f64,
    pub text: String,
}

#[derive(Debug, Clone, Serialize, Deserialize, Default, PartialEq)]
pub struct TranscriptResult {
    pub language: Option<String>,
    pub segments: Vec<TranscriptSegment>,
    pub full_text: String,
}

/// Recursively locate `whisper-cli.exe` (or legacy `main.exe`) inside `<workspace>/whisper_cpp`.
pub fn find_whisper_cli_exe(workspace_path: &str) -> Option<PathBuf> {
    if workspace_path.trim().is_empty() {
        return None;
    }
    let root = Path::new(workspace_path).join("whisper_cpp");
    if !root.is_dir() {
        return None;
    }

    let direct_candidates = [
        root.join("whisper-cli.exe"),
        root.join("Release").join("whisper-cli.exe"),
        root.join("bin").join("whisper-cli.exe"),
        root.join("main.exe"),
    ];
    for c in direct_candidates {
        if c.is_file() && std::fs::metadata(&c).map(|m| m.len() > 100_000).unwrap_or(false) {
            return Some(c);
        }
    }

    // Shallow recursive scan (depth <= 3)
    fn scan(dir: &Path, depth: usize) -> Option<PathBuf> {
        if depth > 3 {
            return None;
        }
        let entries = std::fs::read_dir(dir).ok()?;
        let mut subdirs = Vec::new();
        for entry in entries.flatten() {
            let p = entry.path();
            if p.is_file() {
                let name = p
                    .file_name()
                    .and_then(|n| n.to_str())
                    .unwrap_or("")
                    .to_ascii_lowercase();
                if (name == "whisper-cli.exe" || name == "whisper-cli")
                    && std::fs::metadata(&p).map(|m| m.len() > 100_000).unwrap_or(false)
                {
                    return Some(p);
                }
            } else if p.is_dir() {
                subdirs.push(p);
            }
        }
        for sub in subdirs {
            if let Some(found) = scan(&sub, depth + 1) {
                return Some(found);
            }
        }
        None
    }

    scan(&root, 0)
}

/// Locate the downloaded Whisper GGML model in `<workspace>/models/whisper/`.
pub fn find_whisper_model_path(workspace_path: &str) -> Option<PathBuf> {
    if workspace_path.trim().is_empty() {
        return None;
    }
    let dir = Path::new(workspace_path).join("models").join("whisper");
    let preferred = dir.join(WHISPER_MODEL_FILENAME);
    if preferred.is_file()
        && std::fs::metadata(&preferred)
            .map(|m| m.len() > 200_000_000)
            .unwrap_or(false)
    {
        return Some(preferred);
    }

    // Fallback: any ggml-*.bin model >= 100 MB placed manually by the user
    if let Ok(entries) = std::fs::read_dir(&dir) {
        for entry in entries.flatten() {
            let p = entry.path();
            if p.is_file() {
                let name = p
                    .file_name()
                    .and_then(|n| n.to_str())
                    .unwrap_or("")
                    .to_ascii_lowercase();
                if name.ends_with(".bin")
                    && std::fs::metadata(&p)
                        .map(|m| m.len() > 100_000_000)
                        .unwrap_or(false)
                {
                    return Some(p);
                }
            }
        }
    }
    None
}

/// Resolve the official `whisper.cpp` `-dtw` preset name from a GGML model filename.
pub fn resolve_dtw_preset(model_path: &Path) -> Option<&'static str> {
    let name = model_path
        .file_name()
        .and_then(|n| n.to_str())
        .unwrap_or("")
        .to_ascii_lowercase();
    if name.contains("large-v3-turbo") || name.contains("large_v3_turbo") || name.contains("large.v3.turbo") {
        Some("large.v3.turbo")
    } else if name.contains("large-v3") || name.contains("large_v3") {
        Some("large.v3")
    } else if name.contains("large-v2") || name.contains("large_v2") {
        Some("large.v2")
    } else if name.contains("large-v1") || name.contains("large_v1") {
        Some("large.v1")
    } else if name.contains("medium.en") || name.contains("medium-en") {
        Some("medium.en")
    } else if name.contains("medium") {
        Some("medium")
    } else if name.contains("small.en") || name.contains("small-en") {
        Some("small.en")
    } else if name.contains("small") {
        Some("small")
    } else if name.contains("base.en") || name.contains("base-en") {
        Some("base.en")
    } else if name.contains("base") {
        Some("base")
    } else if name.contains("tiny.en") || name.contains("tiny-en") {
        Some("tiny.en")
    } else if name.contains("tiny") {
        Some("tiny")
    } else {
        None
    }
}

/// Optional Silero/GGML VAD model inside `<workspace>/models/whisper/` (enabled automatically when present).
pub fn find_whisper_vad_model_path(workspace_path: &str) -> Option<PathBuf> {
    if workspace_path.trim().is_empty() {
        return None;
    }
    let dir = Path::new(workspace_path).join("models").join("whisper");
    let entries = std::fs::read_dir(&dir).ok()?;
    for entry in entries.flatten() {
        let p = entry.path();
        if p.is_file() {
            let name = p
                .file_name()
                .and_then(|n| n.to_str())
                .unwrap_or("")
                .to_ascii_lowercase();
            if name.ends_with(".bin")
                && name.contains("vad")
                && std::fs::metadata(&p)
                    .map(|m| m.len() > 100_000)
                    .unwrap_or(false)
            {
                return Some(p);
            }
        }
    }
    None
}

/// Build FFmpeg args for preparing a vocal-emphasized 16 kHz mono WAV before Whisper.
pub fn build_whisper_ffmpeg_args(
    audio_path: &Path,
    wav_path: &Path,
    use_stereotools: bool,
) -> Vec<String> {
    let af = if use_stereotools {
        "stereotools=mlev=1.0:slev=0.05,highpass=f=180,lowpass=f=3800,dynaudnorm=f=150:g=15"
    } else {
        "highpass=f=180,lowpass=f=3800,dynaudnorm=f=150:g=15"
    };
    vec![
        "-y".to_string(),
        "-i".to_string(),
        audio_path.to_string_lossy().to_string(),
        "-vn".to_string(),
        "-af".to_string(),
        af.to_string(),
        "-ar".to_string(),
        "16000".to_string(),
        "-ac".to_string(),
        "1".to_string(),
        "-c:a".to_string(),
        "pcm_s16le".to_string(),
        wav_path.to_string_lossy().to_string(),
    ]
}

/// Build `whisper-cli` arguments with word-level alignment (`-ml 60 -sow -ojf`),
/// anti-hallucination flags, optional DTW (`-dtw <preset> -nfa`), and optional VAD.
#[allow(clippy::too_many_arguments)]
pub fn build_whisper_cli_args(
    model_path: &Path,
    wav_path: &Path,
    out_prefix: &Path,
    lang: &str,
    threads: usize,
    initial_prompt: Option<&str>,
    enable_dtw: bool,
    vad_model_path: Option<&Path>,
) -> Vec<String> {
    let mut args = vec![
        "-m".to_string(),
        model_path.to_string_lossy().to_string(),
        "-f".to_string(),
        wav_path.to_string_lossy().to_string(),
        "-l".to_string(),
        lang.to_string(),
        "-bs".to_string(),
        "2".to_string(),
        "-bo".to_string(),
        "2".to_string(),
        "-mc".to_string(),
        "0".to_string(),
        "-sns".to_string(),
        "-nth".to_string(),
        "0.55".to_string(),
        "-et".to_string(),
        "2.2".to_string(),
        "-lpt".to_string(),
        "-0.80".to_string(),
        "-ml".to_string(),
        "60".to_string(),
        "-sow".to_string(),
        "-ojf".to_string(),
        "-of".to_string(),
        out_prefix.to_string_lossy().to_string(),
        "-t".to_string(),
        threads.to_string(),
        "--no-prints".to_string(),
    ];

    if enable_dtw {
        if let Some(preset) = resolve_dtw_preset(model_path) {
            args.push("-dtw".to_string());
            args.push(preset.to_string());
            // whisper.cpp DTW requires disabling flash attention
            args.push("-nfa".to_string());
        }
    }

    if let Some(vad_model) = vad_model_path {
        args.push("--vad".to_string());
        args.push("-vm".to_string());
        args.push(vad_model.to_string_lossy().to_string());
        args.push("-vsd".to_string());
        args.push("350".to_string());
        args.push("-vp".to_string());
        args.push("200".to_string());
    }

    if let Some(prompt_clean) = initial_prompt.and_then(sanitize_whisper_initial_prompt) {
        args.push("--prompt".to_string());
        args.push(prompt_clean);
        args.push("--carry-initial-prompt".to_string());
    }

    args
}

pub fn is_whisper_installed(workspace_path: &str) -> bool {
    find_whisper_cli_exe(workspace_path).is_some()
        && find_whisper_model_path(workspace_path).is_some()
}

#[derive(Debug, Deserialize)]
struct WhisperJsonOutput {
    #[serde(default)]
    result: Option<WhisperJsonResultMeta>,
    #[serde(default)]
    transcription: Vec<WhisperJsonSegment>,
}

#[derive(Debug, Deserialize)]
struct WhisperJsonResultMeta {
    #[serde(default)]
    language: Option<String>,
}

#[derive(Debug, Deserialize)]
struct WhisperJsonSegment {
    #[serde(default)]
    offsets: Option<WhisperJsonOffsets>,
    #[serde(default)]
    text: String,
    #[serde(default)]
    tokens: Vec<WhisperJsonToken>,
}

#[derive(Debug, Deserialize)]
struct WhisperJsonToken {
    #[serde(default)]
    text: String,
    #[serde(default)]
    offsets: Option<WhisperJsonOffsets>,
    #[serde(default)]
    t_dtw: Option<i64>,
}

#[derive(Debug, Clone)]
struct WordTiming {
    text: String,
    start_sec: f64,
    end_sec: f64,
    has_dtw: bool,
}

fn is_whisper_special_token(raw_token: &str) -> bool {
    let t = raw_token.trim();
    t.is_empty()
        || (t.starts_with("[_") && t.ends_with(']'))
        || (t.starts_with("<|") && t.ends_with("|>"))
}

fn extract_subsegments_from_tokens(tokens: &[WhisperJsonToken]) -> Vec<TranscriptSegment> {
    let mut words: Vec<WordTiming> = Vec::new();
    for tok in tokens {
        if is_whisper_special_token(&tok.text) {
            continue;
        }
        let (tok_start, tok_end, is_dtw) = if let Some(dtw) = tok.t_dtw.filter(|&v| v >= 0) {
            let s = dtw as f64 / 100.0;
            (s, s + 0.20, true)
        } else if let Some(ref o) = tok.offsets {
            (o.from as f64 / 1000.0, o.to as f64 / 1000.0, false)
        } else {
            continue;
        };

        let starts_new_word = tok.text.starts_with(char::is_whitespace) || words.is_empty();
        let trimmed = tok.text.trim();
        if trimmed.is_empty() {
            continue;
        }

        if starts_new_word {
            words.push(WordTiming {
                text: trimmed.to_string(),
                start_sec: tok_start,
                end_sec: tok_end.max(tok_start),
                has_dtw: is_dtw,
            });
        } else if let Some(last) = words.last_mut() {
            last.text.push_str(trimmed);
            last.end_sec = last.end_sec.max(tok_end);
            last.has_dtw = last.has_dtw || is_dtw;
        }
    }

    if words.is_empty() {
        return Vec::new();
    }

    let mut groups: Vec<Vec<WordTiming>> = Vec::new();
    let mut current: Vec<WordTiming> = Vec::new();

    for w in words {
        if let Some(prev) = current.last() {
            let gap = w.start_sec - prev.end_sec;
            let sub_dur = w.end_sec - current[0].start_sec;
            let prev_punct = prev
                .text
                .chars()
                .last()
                .map(|c| matches!(c, '.' | '!' | '?' | ',' | ';'))
                .unwrap_or(false);
            let split_pause = gap >= 1.5;
            let split_long = sub_dur >= 8.0 && (gap >= 0.6 || prev_punct);
            if split_pause || split_long {
                groups.push(std::mem::take(&mut current));
            }
        }
        current.push(w);
    }
    if !current.is_empty() {
        groups.push(current);
    }

    let mut out = Vec::with_capacity(groups.len());
    for (gi, grp) in groups.iter().enumerate() {
        let raw_text = grp
            .iter()
            .map(|w| w.text.as_str())
            .collect::<Vec<_>>()
            .join(" ");
        let start_sec = grp[0].start_sec;
        let mut end_sec = grp
            .last()
            .map(|w| w.end_sec)
            .unwrap_or(start_sec)
            .max(start_sec + 0.25);
        let group_has_dtw = grp.iter().any(|w| w.has_dtw);
        if group_has_dtw {
            if let Some(next_grp) = groups.get(gi + 1) {
                let next_start = next_grp[0].start_sec;
                if next_start > start_sec + 0.1 {
                    end_sec = end_sec.min(next_start);
                }
            }
        }
        out.push(TranscriptSegment {
            start_sec: (start_sec * 100.0).round() / 100.0,
            end_sec: (end_sec * 100.0).round() / 100.0,
            text: raw_text,
        });
    }

    out
}

#[derive(Debug, Deserialize)]
struct WhisperJsonOffsets {
    #[serde(default)]
    from: u64,
    #[serde(default)]
    to: u64,
}

fn is_whisper_hallucination_phrase(text: &str) -> bool {
    let trimmed = text.trim();
    if trimmed.is_empty() {
        return true;
    }
    let lower = trimmed.to_lowercase();
    let stripped: String = lower
        .chars()
        .filter(|c| {
            !matches!(
                c,
                '♪' | '♫' | '[' | ']' | '(' | ')' | '.' | '!' | '?' | ',' | ':' | ';' | '«' | '»' | '"'
            )
        })
        .collect::<String>()
        .split_whitespace()
        .collect::<Vec<_>>()
        .join(" ");
    if stripped.is_empty() || stripped == "music" || stripped == "музыка" {
        return true;
    }

    // Any subtitle credit / YouTube outro boilerplate
    let contains_bad = [
        "субтитр",
        "dimatorzok",
        "симон",
        "корректор",
        "редактор субтитров",
        "семкин",
        "асемкин",
        "а.семкин",
        "а. семкин",
        "а семкин",
        "аегорова",
        "а.егорова",
        "а. егорова",
        "а егорова",
        "продолжение следует",
        "спасибо за просмотр",
        "подписывайтесь на канал",
        "thanks for watching",
        "subtitles by",
    ];
    if contains_bad.iter().any(|k| stripped.contains(k)) {
        return true;
    }

    // Exact / prefix boilerplate
    let exact_or_prefix = [
        "we'll be right back",
        "thank you for watching",
        "thanks for watching",
        "please subscribe",
        "продолжение следует",
        "спасибо за просмотр",
        "подписывайтесь на канал",
        "динамичная музыка",
        "мелодичная музыка",
        "спокойная музыка",
        "тревожная музыка",
        "громкая музыка",
        "тихая музыка",
        "грустная музыка",
        "весёлая музыка",
        "веселая музыка",
        "инструментальная музыка",
        "инструментал",
        "аплодисменты",
        "перевод",
        "редактор",
    ];
    if exact_or_prefix.iter().any(|p| stripped.starts_with(p)) {
        return true;
    }

    // ALL-CAPS SDH sound-effect / music annotations (e.g. "ДИНАМИЧНАЯ МУЗЫКА", "SOFT MUSIC")
    let alpha: Vec<char> = trimmed.chars().filter(|c| c.is_alphabetic()).collect();
    if alpha.len() >= 3 && alpha.iter().all(|c| c.is_uppercase()) {
        let sdh_keywords = [
            "музык",
            "мелод",
            "звук",
            "аплодисмент",
            "смех",
            "тишин",
            "инструмент",
            "пение",
            "вокал",
            "music",
            "applause",
            "instrumental",
            "laughter",
            "silence",
        ];
        if sdh_keywords.iter().any(|k| stripped.contains(k)) {
            return true;
        }
    }

    false
}

/// Remove known Whisper music/subtitle hallucination substrings **inside** a segment
/// while keeping the real song lyric around them. Unicode-safe for Cyrillic text.
pub fn strip_whisper_hallucination_substrings(text: &str) -> String {
    let mut s = text.to_string();

    // Strip paired music-note spans like `♪ ... ♪`
    while let Some(start) = s.find('♪') {
        let after = &s[start + '♪'.len_utf8()..];
        if let Some(rel_end) = after.find('♪') {
            let end = start + '♪'.len_utf8() + rel_end + '♪'.len_utf8();
            s.replace_range(start..end, " ");
        } else {
            s.replace_range(start..start + '♪'.len_utf8(), " ");
        }
    }

    let patterns = [
        "субтитры подогнал «симон»",
        "субтитры подогнал симон",
        "субтитры создавал dimatorzok",
        "субтитры создавал",
        "субтитры делал",
        "субтитры сделал",
        "субтитры добавил",
        "субтитры подготовил",
        "редактор субтитров",
        "корректор",
        "dimatorzok",
        "а.семкин",
        "а. семкин",
        "а.егорова",
        "а. егорова",
        "продолжение следует",
        "спасибо за просмотр",
        "подписывайтесь на канал",
        "thanks for watching",
        "subtitles by",
        "динамичная музыка",
        "спокойная музыка",
        "мелодичная музыка",
        "тревожная музыка",
        "громкая музыка",
        "тихая музыка",
        "инструментальная музыка",
        "[музыка]",
        "(музыка)",
        "[music]",
        "(music)",
        "[applause]",
        "(applause)",
        "[аплодисменты]",
        "(аплодисменты)",
    ];

    for pat in patterns {
        loop {
            let mut found_range: Option<(usize, usize)> = None;
            let char_offsets: Vec<(usize, char)> = s.char_indices().collect();
            let pat_chars: Vec<char> = pat.chars().collect();
            if pat_chars.len() <= char_offsets.len() {
                for start_i in 0..=(char_offsets.len() - pat_chars.len()) {
                    let mut matched = true;
                    for (k, pc) in pat_chars.iter().enumerate() {
                        let sc = char_offsets[start_i + k].1;
                        if sc.to_lowercase().next() != Some(*pc) {
                            matched = false;
                            break;
                        }
                    }
                    if matched {
                        let byte_start = char_offsets[start_i].0;
                        let last_idx = start_i + pat_chars.len() - 1;
                        let byte_end = char_offsets[last_idx].0 + char_offsets[last_idx].1.len_utf8();
                        found_range = Some((byte_start, byte_end));
                        break;
                    }
                }
            }
            if let Some((bs, be)) = found_range {
                s.replace_range(bs..be, " ");
            } else {
                break;
            }
        }
    }

    let collapsed = s.split_whitespace().collect::<Vec<_>>().join(" ");
    collapsed
        .trim_matches(|c: char| matches!(c, ' ' | '\t' | '.' | ',' | ';' | ':' | '-' | '—' | '–' | '♪' | '♫'))
        .trim()
        .to_string()
}

/// Format transcript segments as `[mm:ss.xx] line` LRC text.
pub fn format_transcript_as_lrc(transcript: &TranscriptResult) -> String {
    transcript
        .segments
        .iter()
        .map(|s| {
            let t = s.start_sec.max(0.0);
            let mins = (t / 60.0).floor() as u32;
            let secs = t - (mins as f64) * 60.0;
            format!("[{mins:02}:{secs:05.2}] {}", s.text.trim())
        })
        .collect::<Vec<_>>()
        .join("\n")
}

/// Parse timestamped `.lrc` lyrics (`[mm:ss.xx] line` or `[mm:ss] line`).
/// Returns `Some(TranscriptResult)` when at least 1 valid lyric line with a timestamp is found.
pub fn parse_lrc_lyrics(text: &str, total_duration_sec: f64) -> Option<TranscriptResult> {
    let mut entries: Vec<(f64, String)> = Vec::new();
    for raw_line in text.lines() {
        let mut rest = raw_line.trim();
        let mut line_times: Vec<f64> = Vec::new();
        while rest.starts_with('[') {
            let Some(end_bracket) = rest.find(']') else {
                break;
            };
            let tag = &rest[1..end_bracket].trim();
            // Skip metadata tags like [ar:...], [ti:...], [al:...], [by:...]
            let parts: Vec<&str> = tag.split(':').collect();
            if parts.len() == 2 {
                if let (Ok(mins), Ok(secs)) = (parts[0].trim().parse::<f64>(), parts[1].trim().parse::<f64>()) {
                    if mins >= 0.0 && secs >= 0.0 && secs < 60.0 {
                        line_times.push(mins * 60.0 + secs);
                        rest = rest[end_bracket + 1..].trim();
                        continue;
                    }
                }
            }
            // Non-timestamp tag line — ignore
            line_times.clear();
            break;
        }
        let lyric = rest.trim();
        if !lyric.is_empty() && !line_times.is_empty() {
            for t in line_times {
                entries.push((t, lyric.to_string()));
            }
        }
    }

    if entries.is_empty() {
        return None;
    }

    entries.sort_by(|a, b| a.0.partial_cmp(&b.0).unwrap_or(std::cmp::Ordering::Equal));
    let mut segments = Vec::with_capacity(entries.len());
    for i in 0..entries.len() {
        let start = entries[i].0;
        let next_start = entries
            .get(i + 1)
            .map(|e| e.0)
            .unwrap_or_else(|| if total_duration_sec > start { total_duration_sec } else { start + 5.0 });
        let mut end = next_start.min(start + 8.0);
        if total_duration_sec > start + 0.1 {
            end = end.min(total_duration_sec);
        }
        if end <= start + 0.1 {
            end = start + 1.0;
        }
        segments.push(TranscriptSegment {
            start_sec: (start * 100.0).round() / 100.0,
            end_sec: (end * 100.0).round() / 100.0,
            text: entries[i].1.clone(),
        });
    }

    let full_text = segments
        .iter()
        .map(|s| s.text.as_str())
        .collect::<Vec<_>>()
        .join("\n");

    Some(TranscriptResult {
        language: None,
        segments,
        full_text,
    })
}

fn sanitize_whisper_initial_prompt(hint: &str) -> Option<String> {
    let cleaned: String = hint
        .lines()
        .map(|line| line.trim())
        .filter(|line| !line.is_empty() && !line.starts_with('['))
        .collect::<Vec<_>>()
        .join(" ")
        .split_whitespace()
        .collect::<Vec<_>>()
        .join(" ");
    if cleaned.is_empty() {
        return None;
    }
    let truncated: String = cleaned.chars().take(450).collect();
    let trimmed = truncated.trim().to_string();
    if trimmed.is_empty() { None } else { Some(trimmed) }
}

/// Parse the JSON file produced by `whisper-cli -oj`, filtering common music/silence
/// hallucinations and repeated 15s+ loop hallucinations.
pub fn parse_whisper_json(raw: &str) -> Result<TranscriptResult, String> {
    let parsed: WhisperJsonOutput = serde_json::from_str(raw)
        .map_err(|e| format!("Не удалось разобрать JSON-вывод whisper.cpp: {e}"))?;

    let mut raw_segments = Vec::new();
    for seg in parsed.transcription {
        let candidates: Vec<TranscriptSegment> = if !seg.tokens.is_empty() {
            let from_tokens = extract_subsegments_from_tokens(&seg.tokens);
            if from_tokens.is_empty() {
                continue;
            }
            from_tokens
        } else {
            let (start_sec, end_sec) = seg
                .offsets
                .map(|o| (o.from as f64 / 1000.0, o.to as f64 / 1000.0))
                .unwrap_or((0.0, 0.0));
            vec![TranscriptSegment {
                start_sec: (start_sec * 100.0).round() / 100.0,
                end_sec: (end_sec * 100.0).round() / 100.0,
                text: seg.text,
            }]
        };

        for cand in candidates {
            let raw_trimmed = cand.text.trim();
            if raw_trimmed.is_empty() {
                continue;
            }
            if is_whisper_hallucination_phrase(raw_trimmed) {
                continue;
            }
            let cleaned_inline = strip_whisper_hallucination_substrings(raw_trimmed);
            if cleaned_inline.is_empty() {
                continue;
            }
            let upper = cleaned_inline.to_ascii_uppercase();
            if upper == "[BLANK_AUDIO]" || upper == "(BLANK AUDIO)" || upper == "[SILENCE]" {
                continue;
            }
            if is_whisper_hallucination_phrase(&cleaned_inline) {
                continue;
            }
            raw_segments.push(TranscriptSegment {
                start_sec: cand.start_sec,
                end_sec: cand.end_sec,
                text: cleaned_inline,
            });
        }
    }

    // Drop consecutive runs (>= 3) of identical text on long (>= 15s) windows
    let mut keep = vec![true; raw_segments.len()];
    let mut i = 0;
    while i < raw_segments.len() {
        let norm = raw_segments[i].text.trim().to_lowercase();
        let mut j = i + 1;
        while j < raw_segments.len() && raw_segments[j].text.trim().to_lowercase() == norm {
            j += 1;
        }
        let run_len = j - i;
        if run_len >= 3 {
            let all_long = (i..j).all(|k| (raw_segments[k].end_sec - raw_segments[k].start_sec) >= 15.0);
            if all_long {
                for k in i..j {
                    keep[k] = false;
                }
            }
        }
        i = j;
    }

    let segments: Vec<TranscriptSegment> = raw_segments
        .into_iter()
        .enumerate()
        .filter_map(|(idx, s)| if keep[idx] { Some(s) } else { None })
        .collect();

    let full_text = segments
        .iter()
        .map(|s| s.text.as_str())
        .collect::<Vec<_>>()
        .join(" ");

    Ok(TranscriptResult {
        language: parsed.result.and_then(|r| r.language),
        segments,
        full_text,
    })
}

/// Format transcript segments with timestamps for injection into a VLM prompt.
pub fn format_transcript_for_vlm(transcript: &TranscriptResult, time_scale: f64) -> String {
    if transcript.segments.is_empty() {
        return String::new();
    }
    let scale = if time_scale.is_finite() && time_scale > 0.0 {
        time_scale
    } else {
        1.0
    };
    transcript
        .segments
        .iter()
        .map(|s| {
            format!(
                "[{:.1}s–{:.1}s]: \"{}\"",
                s.start_sec * scale,
                s.end_sec * scale,
                s.text
            )
        })
        .collect::<Vec<_>>()
        .join("\n")
}

/// Transcribe a 16 kHz mono WAV file using local `whisper-cli.exe` (reusable for future voice dictation).
pub fn transcribe_wav_file(
    workspace_path: &str,
    wav_path: &Path,
    language: Option<&str>,
) -> Result<TranscriptResult, String> {
    transcribe_wav_file_with_prompt(workspace_path, wav_path, language, None)
}

/// Transcribe a 16 kHz mono WAV file with hardened music anti-hallucination flags
/// and optional `initial_prompt` (user-provided lyrics to guide decoding accuracy).
pub fn transcribe_wav_file_with_prompt(
    workspace_path: &str,
    wav_path: &Path,
    language: Option<&str>,
    initial_prompt: Option<&str>,
) -> Result<TranscriptResult, String> {
    let exe = find_whisper_cli_exe(workspace_path)
        .ok_or_else(|| "Модуль Whisper (whisper-cli.exe) не установлен.".to_string())?;
    let model = find_whisper_model_path(workspace_path)
        .ok_or_else(|| "Модель Whisper (ggml-large-v3-turbo-q5_0.bin) не найдена.".to_string())?;

    if !wav_path.is_file() {
        return Err(format!(
            "Аудиофайл для распознавания не найден: {}",
            wav_path.display()
        ));
    }

    let tmp_dir = Path::new(workspace_path).join("temp").join("whisper");
    let _ = std::fs::create_dir_all(&tmp_dir);
    let out_prefix = tmp_dir.join(format!("tr_{}", uuid::Uuid::new_v4().simple()));
    let json_path = PathBuf::from(format!("{}.json", out_prefix.display()));

    let threads = std::thread::available_parallelism()
        .map(|n| n.get().clamp(2, 12))
        .unwrap_or(4);
    let lang = language
        .map(|s| s.trim())
        .filter(|s| !s.is_empty())
        .unwrap_or("auto");

    let vad_model = find_whisper_vad_model_path(workspace_path);
    let has_dtw_preset = resolve_dtw_preset(&model).is_some();

    let run_whisper = |enable_dtw: bool| -> Result<std::process::Output, String> {
        let mut cmd = Command::new(&exe);
        if let Some(parent) = exe.parent() {
            cmd.current_dir(parent);
        }
        let args = build_whisper_cli_args(
            &model,
            wav_path,
            &out_prefix,
            lang,
            threads,
            initial_prompt,
            enable_dtw,
            vad_model.as_deref(),
        );
        cmd.args(args);
        #[cfg(windows)]
        cmd.creation_flags(CREATE_NO_WINDOW);
        cmd.output()
            .map_err(|e| format!("Не удалось запустить whisper-cli: {e}"))
    };

    let mut output = run_whisper(has_dtw_preset)?;
    if (!output.status.success() || !json_path.is_file()) && has_dtw_preset {
        let _ = std::fs::remove_file(&json_path);
        // Safe fallback if the installed binary/model rejects -dtw
        output = run_whisper(false)?;
    }

    if !output.status.success() || !json_path.is_file() {
        let stderr = String::from_utf8_lossy(&output.stderr);
        let _ = std::fs::remove_file(&json_path);
        return Err(format!(
            "Whisper завершился с ошибкой (код {:?}): {}",
            output.status.code(),
            stderr.trim()
        ));
    }

    let raw_json = std::fs::read_to_string(&json_path)
        .map_err(|e| format!("Не удалось прочитать результат Whisper: {e}"))?;
    let _ = std::fs::remove_file(&json_path);

    parse_whisper_json(&raw_json)
}

/// Extract audio segment from a video file via `ffmpeg` and transcribe it with `whisper.cpp`.
/// Returns an empty `TranscriptResult` (not an error) if the video has no audio track.
pub fn transcribe_video_segment(
    workspace_path: &str,
    video_path: &Path,
    start_sec: f64,
    duration_sec: f64,
    language: Option<&str>,
) -> Result<TranscriptResult, String> {
    let ffmpeg = crate::downloader::resolve_ffmpeg_path(Path::new(workspace_path));

    let tmp_dir = Path::new(workspace_path).join("temp").join("whisper");
    let _ = std::fs::create_dir_all(&tmp_dir);
    let wav_path = tmp_dir.join(format!("seg_{}.wav", uuid::Uuid::new_v4().simple()));

    let mut cmd = Command::new(&ffmpeg);
    cmd.arg("-y");
    if start_sec > 0.01 {
        cmd.args(["-ss", &format!("{start_sec:.3}")]);
    }
    cmd.args(["-i", &video_path.to_string_lossy()]);
    if duration_sec > 0.05 {
        cmd.args(["-t", &format!("{duration_sec:.3}")]);
    }
    cmd.args([
        "-vn",
        "-ar",
        "16000",
        "-ac",
        "1",
        "-c:a",
        "pcm_s16le",
        &wav_path.to_string_lossy(),
    ]);
    #[cfg(windows)]
    cmd.creation_flags(CREATE_NO_WINDOW);

    let out = cmd
        .output()
        .map_err(|e| format!("Не удалось извлечь аудио из видео через ffmpeg: {e}"))?;

    if !out.status.success() || !wav_path.is_file() {
        let _ = std::fs::remove_file(&wav_path);
        // Video might simply have no audio stream — treat gracefully as empty transcript
        let stderr = String::from_utf8_lossy(&out.stderr).to_ascii_lowercase();
        if stderr.contains("does not contain any stream")
            || stderr.contains("matches no streams")
            || stderr.contains("output file #0 does not contain")
        {
            return Ok(TranscriptResult::default());
        }
        return Ok(TranscriptResult::default());
    }

    let wav_len = std::fs::metadata(&wav_path).map(|m| m.len()).unwrap_or(0);
    if wav_len < 1024 {
        let _ = std::fs::remove_file(&wav_path);
        return Ok(TranscriptResult::default());
    }

    let res = transcribe_wav_file(workspace_path, &wav_path, language);
    let _ = std::fs::remove_file(&wav_path);
    res
}

/// Convert any audio file (MP3/WAV/FLAC/M4A/OGG) to a temporary 16 kHz mono WAV via FFmpeg
/// and transcribe it with local `whisper.cpp` on CPU.
/// Soft fallback: if Whisper is not installed, returns an empty `TranscriptResult` without error.
pub fn transcribe_audio_file(
    workspace_path: &str,
    audio_path: &Path,
    language: Option<&str>,
) -> Result<TranscriptResult, String> {
    transcribe_audio_file_with_prompt(workspace_path, audio_path, language, None)
}

/// Convert any audio file (MP3/WAV/FLAC/M4A/OGG) to a vocal-emphasized 16 kHz mono WAV
/// via FFmpeg and transcribe it with local `whisper.cpp` on CPU, optionally guided by `initial_prompt`.
pub fn transcribe_audio_file_with_prompt(
    workspace_path: &str,
    audio_path: &Path,
    language: Option<&str>,
    initial_prompt: Option<&str>,
) -> Result<TranscriptResult, String> {
    if !is_whisper_installed(workspace_path) {
        return Ok(TranscriptResult::default());
    }
    if !audio_path.is_file() {
        return Err(format!("Аудиофайл не найден: {}", audio_path.display()));
    }

    let ffmpeg = crate::downloader::resolve_ffmpeg_path(Path::new(workspace_path));
    let tmp_dir = Path::new(workspace_path).join("temp").join("whisper");
    let _ = std::fs::create_dir_all(&tmp_dir);
    let wav_path = tmp_dir.join(format!("song_{}.wav", uuid::Uuid::new_v4().simple()));

    let run_ffmpeg_filter = |use_stereotools: bool| -> Result<std::process::Output, String> {
        let mut cmd = Command::new(&ffmpeg);
        cmd.args(build_whisper_ffmpeg_args(audio_path, &wav_path, use_stereotools));
        #[cfg(windows)]
        cmd.creation_flags(CREATE_NO_WINDOW);
        cmd.output()
            .map_err(|e| format!("Не удалось конвертировать аудио для Whisper: {e}"))
    };

    let mut out = run_ffmpeg_filter(true)?;
    if !out.status.success() || !wav_path.is_file() {
        let _ = std::fs::remove_file(&wav_path);
        // Safe fallback for mono sources or FFmpeg builds without stereotools
        out = run_ffmpeg_filter(false)?;
    }

    if !out.status.success() || !wav_path.is_file() {
        let _ = std::fs::remove_file(&wav_path);
        return Ok(TranscriptResult::default());
    }

    let res = transcribe_wav_file_with_prompt(workspace_path, &wav_path, language, initial_prompt);
    let _ = std::fs::remove_file(&wav_path);
    res
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_parse_whisper_json_and_format_scaled() {
        let sample = r#"{
            "result": { "language": "ru" },
            "transcription": [
                { "offsets": { "from": 0, "to": 1200 }, "text": " [BLANK_AUDIO] " },
                { "offsets": { "from": 1500, "to": 4200 }, "text": " Привет, как дела? " },
                { "offsets": { "from": 4500, "to": 7000 }, "text": "Пойдём гулять!" }
            ]
        }"#;

        let parsed = parse_whisper_json(sample).expect("must parse whisper json");
        assert_eq!(parsed.language.as_deref(), Some("ru"));
        assert_eq!(parsed.segments.len(), 2);
        assert_eq!(parsed.segments[0].start_sec, 1.5);
        assert_eq!(parsed.segments[0].end_sec, 4.2);
        assert_eq!(parsed.segments[0].text, "Привет, как дела?");
        assert_eq!(parsed.full_text, "Привет, как дела? Пойдём гулять!");

        let formatted = format_transcript_for_vlm(&parsed, 0.5);
        assert!(formatted.contains("[0.8s–2.1s]: \"Привет, как дела?\""));
        assert!(formatted.contains("[2.2s–3.5s]: \"Пойдём гулять!\""));
    }

    #[test]
    fn test_parse_whisper_json_filters_hallucinations_and_loops() {
        let sample = r#"{
            "result": { "language": "ru" },
            "transcription": [
                { "offsets": { "from": 0, "to": 29000 }, "text": "We'll be right back." },
                { "offsets": { "from": 29000, "to": 58000 }, "text": " ♪ [music] ♪ " },
                { "offsets": { "from": 58000, "to": 80000 }, "text": "Странное эхо" },
                { "offsets": { "from": 80000, "to": 102000 }, "text": "Странное эхо" },
                { "offsets": { "from": 102000, "to": 124000 }, "text": "Странное эхо" },
                { "offsets": { "from": 124000, "to": 128000 }, "text": "Настоящая строка песни" },
                { "offsets": { "from": 128000, "to": 131000 }, "text": "Субтитры создавал DimaTorzok" },
                { "offsets": { "from": 131000, "to": 134000 }, "text": "Субтитры подогнал «Симон»" },
                { "offsets": { "from": 134000, "to": 137000 }, "text": "ДИНАМИЧНАЯ МУЗЫКА" },
                { "offsets": { "from": 137000, "to": 140000 }, "text": "Спокойная музыка" }
            ]
        }"#;
        let parsed = parse_whisper_json(sample).expect("must parse");
        assert_eq!(parsed.segments.len(), 1);
        assert_eq!(parsed.segments[0].text, "Настоящая строка песни");
    }

    #[test]
    fn test_parse_lrc_lyrics() {
        let lrc = r#"
[ar:Альянс]
[ti:На заре]
[00:46.20] Ровный бег моей судьбы
[00:51.00] Ночь, печаль и блеск души
[00:55.50] Лунный свет и майский дождь в небесах
"#;
        let res = parse_lrc_lyrics(lrc, 346.0).expect("must parse lrc");
        assert_eq!(res.segments.len(), 3);
        assert_eq!(res.segments[0].start_sec, 46.2);
        assert_eq!(res.segments[0].end_sec, 51.0);
        assert_eq!(res.segments[0].text, "Ровный бег моей судьбы");
        assert_eq!(res.segments[2].start_sec, 55.5);
        assert!(res.full_text.contains("Лунный свет и майский дождь в небесах"));
    }

    #[test]
    fn test_strip_whisper_hallucination_substrings_and_single_line_lrc() {
        assert_eq!(
            strip_whisper_hallucination_substrings("На заре голоса зовут меня. ДИНАМИЧНАЯ МУЗЫКА"),
            "На заре голоса зовут меня"
        );
        assert_eq!(
            strip_whisper_hallucination_substrings("Лунный свет. Субтитры подогнал «Симон»"),
            "Лунный свет"
        );
        let one_line = parse_lrc_lyrics("[00:12.50] Одна строка припева", 30.0)
            .expect("single-line LRC must parse");
        assert_eq!(one_line.segments.len(), 1);
        assert_eq!(one_line.segments[0].start_sec, 12.5);
        assert_eq!(one_line.segments[0].text, "Одна строка припева");
        assert_eq!(
            format_transcript_as_lrc(&one_line),
            "[00:12.50] Одна строка припева"
        );
    }

    #[test]
    fn test_whisper_filters_semkin_egorova_and_keeps_lyrics() {
        let sample = r#"{
            "result": { "language": "ru" },
            "transcription": [
                { "offsets": { "from": 60000, "to": 63000 }, "text": "А.Семкин" },
                { "offsets": { "from": 63000, "to": 66000 }, "text": "А. Егорова" },
                { "offsets": { "from": 66000, "to": 69000 }, "text": "Редактор субтитров" },
                { "offsets": { "from": 69000, "to": 72000 }, "text": "Продолжение следует..." },
                { "offsets": { "from": 72000, "to": 75000 }, "text": "Subtitles by Alex" },
                { "offsets": { "from": 75000, "to": 78000 }, "text": "Thanks for watching!" },
                { "offsets": { "from": 78000, "to": 82000 }, "text": "Ровный бег моей судьбы" }
            ]
        }"#;
        let parsed = parse_whisper_json(sample).expect("must parse");
        assert_eq!(parsed.segments.len(), 1);
        assert_eq!(parsed.segments[0].text, "Ровный бег моей судьбы");
    }

    #[test]
    fn test_build_whisper_cli_args_includes_dtw_sow_ojf_and_anti_hallucination() {
        assert_eq!(
            resolve_dtw_preset(Path::new("ggml-large-v3-turbo-q5_0.bin")),
            Some("large.v3.turbo")
        );
        assert_eq!(resolve_dtw_preset(Path::new("ggml-medium.bin")), Some("medium"));
        assert_eq!(resolve_dtw_preset(Path::new("custom.bin")), None);

        let args = build_whisper_cli_args(
            Path::new("ggml-large-v3-turbo-q5_0.bin"),
            Path::new("song.wav"),
            Path::new("out"),
            "ru",
            8,
            Some("На заре"),
            true,
            Some(Path::new("ggml-silero-vad.bin")),
        );
        let joined = args.join(" ");
        assert!(joined.contains("-ojf"));
        assert!(joined.contains("-ml 60"));
        assert!(joined.contains("-sow"));
        assert!(joined.contains("-dtw large.v3.turbo"));
        assert!(joined.contains("-nfa"));
        assert!(joined.contains("-mc 0"));
        assert!(joined.contains("-sns"));
        assert!(joined.contains("-nth 0.55"));
        assert!(joined.contains("--vad -vm ggml-silero-vad.bin -vsd 350 -vp 200"));

        let ff_primary = build_whisper_ffmpeg_args(Path::new("song.mp3"), Path::new("out.wav"), true).join(" ");
        assert!(ff_primary.contains("stereotools=mlev=1.0:slev=0.05,highpass=f=180,lowpass=f=3800,dynaudnorm=f=150:g=15"));
        let ff_fb = build_whisper_ffmpeg_args(Path::new("song.mp3"), Path::new("out.wav"), false).join(" ");
        assert!(ff_fb.contains("highpass=f=180,lowpass=f=3800,dynaudnorm=f=150:g=15"));
        assert!(!ff_fb.contains("stereotools"));
    }

    #[test]
    fn test_parse_whisper_json_word_timestamps_and_pause_split() {
        let sample = r#"{
            "result": { "language": "ru" },
            "transcription": [
                {
                    "offsets": { "from": 30000, "to": 45000 },
                    "text": "Ровный бег судьбы",
                    "tokens": [
                        { "text": "[_BEG_]", "t_dtw": -1, "offsets": { "from": 30000, "to": 30000 } },
                        { "text": " Ров", "t_dtw": 2050, "offsets": { "from": 30000, "to": 30500 } },
                        { "text": "ный", "t_dtw": 2080, "offsets": { "from": 30500, "to": 31000 } },
                        { "text": " бег", "t_dtw": 2120, "offsets": { "from": 31000, "to": 31500 } },
                        { "text": " На", "t_dtw": 2600, "offsets": { "from": 36000, "to": 36500 } },
                        { "text": " заре", "t_dtw": 2640, "offsets": { "from": 36500, "to": 37000 } },
                        { "text": "[_TT_100]", "t_dtw": -1, "offsets": { "from": 45000, "to": 45000 } }
                    ]
                }
            ]
        }"#;
        let parsed = parse_whisper_json(sample).expect("must parse word-level whisper json");
        assert_eq!(parsed.segments.len(), 2);
        assert_eq!(parsed.segments[0].start_sec, 20.5);
        assert_eq!(parsed.segments[0].text, "Ровный бег");
        assert_eq!(parsed.segments[1].start_sec, 26.0);
        assert_eq!(parsed.segments[1].text, "На заре");
    }
}
