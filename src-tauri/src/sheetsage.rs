use serde::{Deserialize, Serialize};
use std::path::Path;
use std::process::Command;

pub const SHEETSAGE2_FILENAME: &str = "sheetsage2_bf16.safetensors";
pub const SHEETSAGE2_URL: &str =
    "https://huggingface.co/Comfy-Org/YuE2/resolve/main/audio_encoders/sheetsage2_bf16.safetensors";

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
pub struct MusicRun {
    pub t0: f64,
    pub t1: f64,
    pub kind: String,    // "sing" | "inst" | "quiet"
    pub section: String, // "intro" | "verse" | "chorus" | ...
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
pub struct MusicSection {
    pub name: String,
    pub t0: f64,
    pub t1: f64,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
pub struct MusicPlan {
    pub tempo: f64,
    pub bars: usize,
    pub duration_sec: f64,
    pub runs: Vec<MusicRun>,
    pub sections: Vec<MusicSection>,
    pub plan_text: String,
    pub sheetsage_installed: bool,
}

fn ru_section_name(name: &str) -> String {
    match name.trim().to_lowercase().as_str() {
        "silence" => "тишина".to_string(),
        "intro" => "вступление".to_string(),
        "outro" => "концовка".to_string(),
        "verse" => "куплет".to_string(),
        "chorus" => "припев".to_string(),
        "bridge" => "бридж".to_string(),
        "pre-chorus" => "пред-припев".to_string(),
        "post-chorus" => "после припева".to_string(),
        "interlude" => "проигрыш".to_string(),
        "fade-out" => "затухание".to_string(),
        "rap" => "речитатив".to_string(),
        "instrumental" => "инструментал".to_string(),
        "solo" => "соло".to_string(),
        "pre-outro" => "перед концовкой".to_string(),
        "theme" => "тема".to_string(),
        "development" => "развитие".to_string(),
        "variation" => "вариация".to_string(),
        other => other.to_string(),
    }
}

pub fn format_mmss(sec: f64) -> String {
    let s = sec.max(0.0);
    let mins = (s / 60.0).floor() as u32;
    let rem = s % 60.0;
    format!("{mins}:{rem:04.1}")
}

fn bar_has_notes(bar: &str) -> bool {
    // Strip !ornaments! and {grace notes}, then check for ABC pitch letters A-G / a-g
    let mut cleaned = String::with_capacity(bar.len());
    let mut in_bang = false;
    let mut in_brace = false;
    for ch in bar.chars() {
        if ch == '!' {
            in_bang = !in_bang;
            continue;
        }
        if ch == '{' {
            in_brace = true;
            continue;
        }
        if ch == '}' {
            in_brace = false;
            continue;
        }
        if !in_bang && !in_brace {
            cleaned.push(ch);
        }
    }
    cleaned.chars().any(|c| matches!(c, 'A'..='G' | 'a'..='g'))
}

fn split_abc_bars(lines: &[String]) -> Vec<String> {
    let joined = lines.join(" ");
    // Remove quoted chord symbols "..." and inline fields [K:...]
    let mut no_quotes = String::with_capacity(joined.len());
    let mut in_q = false;
    let mut in_bracket = false;
    for ch in joined.chars() {
        if ch == '"' {
            in_q = !in_q;
            continue;
        }
        if ch == '[' && !in_q {
            in_bracket = true;
            continue;
        }
        if ch == ']' && in_bracket {
            in_bracket = false;
            continue;
        }
        if !in_q && !in_bracket {
            no_quotes.push(ch);
        }
    }

    let mut out = Vec::new();
    for part in no_quotes.split('|') {
        let p = part.trim().trim_matches(':').trim();
        if p.is_empty() {
            continue;
        }
        if let Some(rest) = p.strip_prefix('Z') {
            if rest.is_empty() || rest.chars().all(|c| c.is_ascii_digit()) {
                let count: usize = rest.parse().unwrap_or(1).max(1);
                for _ in 0..count {
                    out.push("z".to_string());
                }
                continue;
            }
        }
        out.push(p.to_string());
    }
    out
}

pub fn parse_abc_music_plan(abc: &str, total_sec: f64, sheetsage_installed: bool) -> MusicPlan {
    struct BarGroup {
        label: String,
        meter: (u32, u32),
        vocal_lines: Vec<String>,
        ins_lines: Vec<String>,
    }

    let mut tempo = 120.0_f64;
    let mut meter = (4_u32, 4_u32);
    let mut groups: Vec<BarGroup> = Vec::new();
    let mut current_voice = String::new();

    for raw in abc.lines() {
        let ln = raw.trim();
        if ln.is_empty() {
            continue;
        }
        if let Some(q_part) = ln.strip_prefix("Q:") {
            if groups.is_empty() {
                if let Some(eq_idx) = q_part.find('=') {
                    let num_str = q_part[eq_idx + 1..].trim();
                    if let Ok(bpm) = num_str.parse::<f64>() {
                        tempo = bpm.max(30.0);
                    }
                }
            }
            continue;
        }
        if let Some(m_part) = ln.strip_prefix("M:") {
            if let Some((num_s, den_s)) = m_part.trim().split_once('/') {
                if let (Ok(num), Ok(den)) = (num_s.trim().parse::<u32>(), den_s.trim().parse::<u32>()) {
                    if num > 0 && den > 0 {
                        meter = (num, den);
                        if let Some(g) = groups.last_mut() {
                            g.meter = meter;
                        }
                    }
                }
            }
            continue;
        }
        if ln.starts_with('%') {
            let label = ln.trim_start_matches('%').trim().to_string();
            current_voice.clear();
            groups.push(BarGroup {
                label,
                meter,
                vocal_lines: Vec::new(),
                ins_lines: Vec::new(),
            });
            continue;
        }
        if let Some(v_part) = ln.strip_prefix("V:") {
            let v = v_part.trim().to_string();
            let need_new = match groups.last() {
                None => true,
                Some(g) => {
                    (v.eq_ignore_ascii_case("Vocal") && !g.vocal_lines.is_empty())
                        || (v.eq_ignore_ascii_case("Ins") && !g.ins_lines.is_empty())
                }
            };
            if need_new {
                groups.push(BarGroup {
                    label: String::new(),
                    meter,
                    vocal_lines: Vec::new(),
                    ins_lines: Vec::new(),
                });
            }
            current_voice = v;
            continue;
        }
        if ln.len() >= 2 && ln.as_bytes()[1] == b':' && ln.as_bytes()[0].is_ascii_alphabetic() {
            continue;
        }
        if !current_voice.is_empty() {
            if let Some(g) = groups.last_mut() {
                if current_voice.eq_ignore_ascii_case("Vocal") {
                    g.vocal_lines.push(ln.to_string());
                } else if current_voice.eq_ignore_ascii_case("Ins") {
                    g.ins_lines.push(ln.to_string());
                }
            }
        }
    }

    #[derive(Clone)]
    struct BarEvent {
        t0: f64,
        t1: f64,
        vocal: bool,
        inst: bool,
        section: String,
    }

    let mut t = 0.0_f64;
    let mut bars: Vec<BarEvent> = Vec::new();
    let mut current_sec = String::new();

    for g in groups {
        if !g.label.is_empty() {
            current_sec = g.label;
        }
        let voc = split_abc_bars(&g.vocal_lines);
        let ins = split_abc_bars(&g.ins_lines);
        let n = voc.len().max(ins.len());
        if n == 0 {
            continue;
        }
        let dur = (g.meter.0 as f64) * (4.0 / g.meter.1 as f64) * 60.0 / tempo;
        for i in 0..n {
            let v_has = voc.get(i).map(|b| bar_has_notes(b)).unwrap_or(false);
            let i_has = ins.get(i).map(|b| bar_has_notes(b)).unwrap_or(false);
            bars.push(BarEvent {
                t0: t,
                t1: t + dur,
                vocal: v_has,
                inst: i_has,
                section: current_sec.clone(),
            });
            t += dur;
        }
    }

    if !bars.is_empty() && total_sec > 0.0 {
        let ratio = t / total_sec;
        if ratio > 0.8 && ratio < 1.2 {
            let k = total_sec / t;
            for b in &mut bars {
                b.t0 *= k;
                b.t1 *= k;
            }
            t = total_sec;
        }
    }

    let mut runs: Vec<MusicRun> = Vec::new();
    for b in &bars {
        let kind = if b.vocal {
            "sing"
        } else if b.inst {
            "inst"
        } else {
            "quiet"
        };
        if let Some(last) = runs.last_mut() {
            if last.kind == kind && last.section == b.section {
                last.t1 = b.t1;
                continue;
            }
        }
        runs.push(MusicRun {
            t0: b.t0,
            t1: b.t1,
            kind: kind.to_string(),
            section: b.section.clone(),
        });
    }

    let mut sections: Vec<MusicSection> = Vec::new();
    for r in &runs {
        if let Some(last) = sections.last_mut() {
            if last.name == r.section {
                last.t1 = r.t1;
                continue;
            }
        }
        sections.push(MusicSection {
            name: r.section.clone(),
            t0: r.t0,
            t1: r.t1,
        });
    }

    let mut plan = MusicPlan {
        tempo,
        bars: bars.len(),
        duration_sec: if t > 0.0 { t } else { total_sec },
        runs,
        sections,
        plan_text: String::new(),
        sheetsage_installed,
    };
    plan.plan_text = format_music_plan_text(&plan);
    plan
}

pub fn format_music_plan_text(plan: &MusicPlan) -> String {
    let mut lines = vec![format!(
        "Темп около {:.0} BPM. Общая длительность: {} ({:.1} с).",
        plan.tempo,
        format_mmss(plan.duration_sec),
        plan.duration_sec
    )];
    for r in &plan.runs {
        let kind_ru = match r.kind.as_str() {
            "sing" => "поёт голос",
            "inst" => "только инструменты (проигрыш)",
            _ => "тихо / пауза",
        };
        let sec_ru = if r.section.is_empty() {
            String::new()
        } else {
            format!(" [{}]", ru_section_name(&r.section))
        };
        lines.push(format!(
            "- {}–{}{}: {}",
            format_mmss(r.t0),
            format_mmss(r.t1),
            sec_ru,
            kind_ru
        ));
    }
    lines.join("\n")
}

pub fn is_sheetsage_installed(workspace: &str) -> bool {
    if workspace.trim().is_empty() {
        return false;
    }
    let p = Path::new(workspace)
        .join("ComfyUI")
        .join("models")
        .join("audio_encoders")
        .join(SHEETSAGE2_FILENAME);
    let alt = Path::new(workspace)
        .join("audio_encoders")
        .join(SHEETSAGE2_FILENAME);
    (p.exists() && p.metadata().map(|m| m.len() > 1_000_000).unwrap_or(false))
        || (alt.exists() && alt.metadata().map(|m| m.len() > 1_000_000).unwrap_or(false))
}

fn probe_audio_duration(workspace: &str, audio_path: &str) -> Option<f64> {
    let exe = crate::downloader::resolve_ffprobe_path(Path::new(workspace));

    let mut cmd = Command::new(&exe);
    cmd.args([
        "-v",
        "error",
        "-show_entries",
        "format=duration",
        "-of",
        "default=noprint_wrappers=1:nokey=1",
        audio_path,
    ]);
    #[cfg(target_os = "windows")]
    {
        use std::os::windows::process::CommandExt;
        cmd.creation_flags(0x08000000);
    }

    let out = cmd.output().ok()?;
    if !out.status.success() {
        return None;
    }
    String::from_utf8_lossy(&out.stdout).trim().parse::<f64>().ok()
}

pub fn analyze_audio_track(
    workspace: &str,
    audio_path: &str,
) -> Result<MusicPlan, String> {
    let installed = is_sheetsage_installed(workspace);
    let path = Path::new(audio_path);
    if !path.exists() || !path.is_file() {
        return Err(format!("Аудиофайл не найден: {audio_path}"));
    }

    let total_sec = probe_audio_duration(workspace, audio_path).unwrap_or(30.0);

    // Check if companion .abc score exists next to the audio file
    let abc_companion = path.with_extension("abc");
    if abc_companion.exists() {
        if let Ok(abc_text) = std::fs::read_to_string(&abc_companion) {
            let plan = parse_abc_music_plan(&abc_text, total_sec, installed);
            if !plan.runs.is_empty() {
                return Ok(plan);
            }
        }
    }

    // Structural beat-grid fallback based on exact track duration (120 BPM, 4/4 bars = 2.0s/bar)
    let tempo = 120.0;
    let bar_sec = 2.0;
    let total_bars = ((total_sec / bar_sec).round() as usize).max(4);
    let mut runs = Vec::new();
    let mut sections = Vec::new();

    if total_sec <= 12.0 {
        runs.push(MusicRun {
            t0: 0.0,
            t1: total_sec,
            kind: "sing".to_string(),
            section: "chorus".to_string(),
        });
        sections.push(MusicSection {
            name: "chorus".to_string(),
            t0: 0.0,
            t1: total_sec,
        });
    } else {
        let intro_end = (total_sec * 0.18).min(8.0);
        let verse_end = total_sec * 0.52;
        let chorus_end = total_sec * 0.85;
        let segments = [
            (0.0, intro_end, "inst", "intro"),
            (intro_end, verse_end, "sing", "verse"),
            (verse_end, chorus_end, "sing", "chorus"),
            (chorus_end, total_sec, "inst", "outro"),
        ];
        for (t0, t1, kind, sec) in segments {
            if t1 > t0 + 0.5 {
                runs.push(MusicRun {
                    t0,
                    t1,
                    kind: kind.to_string(),
                    section: sec.to_string(),
                });
                sections.push(MusicSection {
                    name: sec.to_string(),
                    t0,
                    t1,
                });
            }
        }
    }

    let mut plan = MusicPlan {
        tempo,
        bars: total_bars,
        duration_sec: total_sec,
        runs,
        sections,
        plan_text: String::new(),
        sheetsage_installed: installed,
    };
    plan.plan_text = format_music_plan_text(&plan);
    Ok(plan)
}

/// Estimate BPM and normalized RMS energy curve from raw mono `f32` PCM samples.
/// Uses short-window RMS energy + positive onset flux autocorrelation over 70..=180 BPM.
pub fn detect_bpm_and_energy_from_pcm(
    samples: &[f32],
    sample_rate: u32,
    energy_step_sec: f64,
) -> (f64, Vec<f32>) {
    if samples.is_empty() || sample_rate == 0 {
        return (120.0, Vec::new());
    }

    let step_sec = if energy_step_sec.is_finite() && energy_step_sec > 0.02 {
        energy_step_sec
    } else {
        0.5
    };
    let win_len = ((sample_rate as f64) * step_sec).round().max(1.0) as usize;
    let mut rms_curve: Vec<f32> = Vec::with_capacity((samples.len() / win_len) + 1);
    let mut max_rms = 0.0_f32;

    for chunk in samples.chunks(win_len) {
        let sum_sq: f64 = chunk.iter().map(|&v| (v as f64) * (v as f64)).sum();
        let rms = (sum_sq / (chunk.len() as f64)).sqrt() as f32;
        if rms > max_rms {
            max_rms = rms;
        }
        rms_curve.push(rms);
    }

    let energy_curve: Vec<f32> = if max_rms > 1e-6 {
        rms_curve
            .iter()
            .map(|&v| ((v / max_rms).clamp(0.0, 1.0) * 1000.0).round() / 1000.0)
            .collect()
    } else {
        vec![0.0; rms_curve.len()]
    };

    // High-resolution onset envelope (~20ms hop = 50 Hz) for BPM autocorrelation
    let hop = ((sample_rate as f64) * 0.02).round().max(1.0) as usize;
    let mut onset_env: Vec<f64> = Vec::with_capacity(samples.len() / hop);
    let mut prev_e = 0.0_f64;
    for chunk in samples.chunks(hop) {
        let sum_sq: f64 = chunk.iter().map(|&v| (v as f64) * (v as f64)).sum();
        let e = (sum_sq / (chunk.len() as f64)).sqrt();
        let flux = (e - prev_e).max(0.0);
        onset_env.push(flux);
        prev_e = e;
    }

    let fps = (sample_rate as f64) / (hop as f64);
    let mut best_bpm = 120.0_f64;
    let mut best_score = -1.0_f64;

    if onset_env.len() > (fps * 3.0) as usize {
        for bpm_int in 70..=180 {
            let lag_f = (60.0 / (bpm_int as f64)) * fps;
            let lag = lag_f.round() as usize;
            if lag == 0 || lag >= onset_env.len() {
                continue;
            }
            let mut corr = 0.0_f64;
            let count = onset_env.len() - lag;
            for i in 0..count {
                corr += onset_env[i] * onset_env[i + lag];
            }
            let norm = corr / (count as f64);
            // Gentle prior toward common pop/electronic range (100-135 BPM) to break octave ties
            let prior = if (95..=140).contains(&bpm_int) { 1.05 } else { 1.0 };
            let score = norm * prior;
            if score > best_score {
                best_score = score;
                best_bpm = bpm_int as f64;
            }
        }
    }

    (best_bpm, energy_curve)
}

/// Decode any audio file to 8 kHz mono `f32le` via portable FFmpeg (`pipe:1`, `CREATE_NO_WINDOW`)
/// and return `(duration_sec, bpm, energy_step_sec, energy_curve)`.
pub fn analyze_song_energy_and_bpm(
    workspace: &str,
    audio_path: &str,
) -> Result<(f64, f64, f64, Vec<f32>), String> {
    let path = Path::new(audio_path);
    if !path.is_file() {
        return Err(format!("Аудиофайл не найден: {audio_path}"));
    }
    let ffmpeg = crate::downloader::resolve_ffmpeg_path(Path::new(workspace));
    let sample_rate: u32 = 8000;
    let energy_step_sec = 0.5_f64;

    let mut cmd = Command::new(&ffmpeg);
    cmd.args([
        "-v",
        "error",
        "-i",
        audio_path,
        "-vn",
        "-ac",
        "1",
        "-ar",
        &sample_rate.to_string(),
        "-f",
        "f32le",
        "pipe:1",
    ]);
    #[cfg(target_os = "windows")]
    {
        use std::os::windows::process::CommandExt;
        cmd.creation_flags(0x0800_0000);
    }

    let out = cmd
        .output()
        .map_err(|e| format!("Не удалось запустить FFmpeg для анализа аудио: {e}"))?;
    if !out.status.success() {
        return Err(format!(
            "FFmpeg не смог декодировать аудио: {}",
            String::from_utf8_lossy(&out.stderr).trim()
        ));
    }

    let mut samples = Vec::with_capacity(out.stdout.len() / 4);
    for chunk in out.stdout.chunks_exact(4) {
        samples.push(f32::from_le_bytes([chunk[0], chunk[1], chunk[2], chunk[3]]));
    }
    let duration_sec = probe_audio_duration(workspace, audio_path)
        .unwrap_or_else(|| (samples.len() as f64) / (sample_rate as f64));
    let (bpm, energy_curve) = detect_bpm_and_energy_from_pcm(&samples, sample_rate, energy_step_sec);
    Ok((duration_sec, bpm, energy_step_sec, energy_curve))
}

/// Merge Whisper transcript + CPU BPM/RMS curve into `DirectorMusicAnalysis`.
pub fn merge_whisper_and_energy_to_music_analysis(
    duration_sec: f64,
    bpm: f64,
    energy_step_sec: f64,
    energy_curve: Vec<f32>,
    transcript: crate::whisper::TranscriptResult,
) -> crate::director::DirectorMusicAnalysis {
    let mut sections: Vec<MusicSection> = Vec::new();
    let mut runs: Vec<MusicRun> = Vec::new();

    if duration_sec <= 12.0 {
        let kind = if transcript.segments.is_empty() { "inst" } else { "sing" };
        sections.push(MusicSection {
            name: "chorus".to_string(),
            t0: 0.0,
            t1: duration_sec,
        });
        runs.push(MusicRun {
            t0: 0.0,
            t1: duration_sec,
            kind: kind.to_string(),
            section: "chorus".to_string(),
        });
    } else {
        // Divide song into intro / verse / chorus / outro while labeling runs from Whisper activity
        let intro_end = (duration_sec * 0.16).min(10.0);
        let verse_end = duration_sec * 0.50;
        let chorus_end = duration_sec * 0.84;
        let bounds = [
            (0.0, intro_end, "intro"),
            (intro_end, verse_end, "verse"),
            (verse_end, chorus_end, "chorus"),
            (chorus_end, duration_sec, "outro"),
        ];
        for (t0, t1, name) in bounds {
            if t1 <= t0 + 0.5 {
                continue;
            }
            sections.push(MusicSection {
                name: name.to_string(),
                t0,
                t1,
            });
            let has_vocal = transcript
                .segments
                .iter()
                .any(|s| (s.end_sec.min(t1) - s.start_sec.max(t0)) >= 0.45);
            let kind = if has_vocal {
                "sing"
            } else if name == "intro" || name == "outro" {
                "inst"
            } else if !transcript.segments.is_empty() {
                "inst"
            } else {
                // No Whisper available -> heuristic vocal on verse/chorus
                "sing"
            };
            runs.push(MusicRun {
                t0,
                t1,
                kind: kind.to_string(),
                section: name.to_string(),
            });
        }
    }

    let plan_tmp = MusicPlan {
        tempo: bpm,
        bars: ((duration_sec / (240.0 / bpm.max(30.0))).round() as usize).max(1),
        duration_sec,
        runs: runs.clone(),
        sections: sections.clone(),
        plan_text: String::new(),
        sheetsage_installed: false,
    };
    let plan_text = format_music_plan_text(&plan_tmp);

    crate::director::DirectorMusicAnalysis {
        duration_sec,
        bpm,
        energy_step_sec,
        energy_curve,
        sections,
        runs,
        transcript,
        plan_text,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_parse_abc_music_plan_sections_and_scaling() {
        let abc = "\
Q: 1/4=120
M: 4/4
% intro
V: Ins
CDEF | GABC |
% verse
V: Vocal
cdef | gabc | cdef | gabc |
% chorus
V: Vocal
C2E2 G2c2 | c2G2 E2C2 |
";
        let plan = parse_abc_music_plan(abc, 16.0, false);
        assert_eq!(plan.tempo, 120.0);
        assert_eq!(plan.bars, 8);
        assert_eq!(plan.sections.len(), 3);
        assert_eq!(plan.runs[0].kind, "inst");
        assert_eq!(plan.runs[1].kind, "sing");
        assert!(plan.plan_text.contains("вступление"));
        assert!(plan.plan_text.contains("куплет"));
        assert!(plan.plan_text.contains("припев"));
    }

    #[test]
    fn test_detect_bpm_120_pulse_and_energy_curve() {
        let sr = 8000u32;
        let dur_sec = 8usize;
        let mut samples = vec![0.0_f32; (sr as usize) * dur_sec];
        // 120 BPM = pulse every 0.5s (4000 samples)
        for beat in 0..(dur_sec * 2) {
            let start = beat * (sr as usize / 2);
            for k in 0..400 {
                if start + k < samples.len() {
                    let decay = 1.0 - (k as f32 / 400.0);
                    samples[start + k] = (k as f32 * 0.2).sin() * decay;
                }
            }
        }
        let (bpm, curve) = detect_bpm_and_energy_from_pcm(&samples, sr, 0.5);
        assert!((bpm - 120.0).abs() <= 4.0, "expected ~120 BPM, got {bpm}");
        assert_eq!(curve.len(), 16);
        assert!(curve.iter().all(|&v| v >= 0.0 && v <= 1.0));
    }

    #[test]
    fn test_merge_whisper_and_energy_to_music_analysis() {
        let tr = crate::whisper::TranscriptResult {
            language: Some("ru".to_string()),
            segments: vec![crate::whisper::TranscriptSegment {
                start_sec: 10.0,
                end_sec: 14.0,
                text: "Привет мир".to_string(),
            }],
            full_text: "Привет мир".to_string(),
        };
        let analysis =
            merge_whisper_and_energy_to_music_analysis(30.0, 128.0, 0.5, vec![0.2, 0.8], tr);
        assert_eq!(analysis.bpm, 128.0);
        assert_eq!(analysis.sections.len(), 4);
        assert!(analysis.runs.iter().any(|r| r.kind == "sing"));
        assert!(analysis.runs.iter().any(|r| r.kind == "inst"));
        assert!(analysis.plan_text.contains("128 BPM"));
    }
}
