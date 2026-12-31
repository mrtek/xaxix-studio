use base64::Engine as _;
use image::imageops::FilterType;
use image::{ImageFormat, Rgba, RgbaImage};
use serde::{Deserialize, Serialize};
use std::collections::{BTreeSet, VecDeque};
use std::fs;
use std::path::{Path, PathBuf};
use std::process::Command;

#[cfg(target_os = "windows")]
use std::os::windows::process::CommandExt;

#[cfg(target_os = "windows")]
const CREATE_NO_WINDOW: u32 = 0x08000000;

pub const WATERMARK_RENDERED_FILENAME: &str = "watermark_rendered.png";
pub const WATERMARK_LOGO_FILENAME: &str = "watermark_logo.png";

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct WatermarkConfig {
    #[serde(default)]
    pub enabled_by_default: bool,
    #[serde(default = "default_mode")]
    pub mode: String, // "text" | "image" | "combo"
    #[serde(default)]
    pub text: String,
    #[serde(default = "default_font_family")]
    pub font_family: String,
    #[serde(default = "default_font_weight")]
    pub font_weight: String, // "normal" | "bold"
    #[serde(default = "default_text_color")]
    pub text_color: String, // hex
    #[serde(default = "default_true")]
    pub shadow_enabled: bool,
    #[serde(default)]
    pub outline_enabled: bool,
    #[serde(default = "default_combo_layout")]
    pub combo_layout: String, // "left" | "right" | "top" | "bottom"
    #[serde(default = "default_text_size_pct")]
    pub text_size_pct: f32, // 40.0..=180.0
    #[serde(default)]
    pub logo_path: Option<String>,
    #[serde(default)]
    pub rendered_png_path: Option<String>,
    #[serde(default)]
    pub active_preset_id: Option<String>,
    #[serde(default = "default_scale_pct")]
    pub scale_pct: f32, // 4.0..=40.0
    #[serde(default = "default_opacity")]
    pub opacity: f32, // 0.15..=1.0
    #[serde(default = "default_anchor")]
    pub anchor: String, // "bottom-right" | "bottom-left" | "top-right" | "top-left" | "center" | "custom"
    #[serde(default = "default_pos_pct")]
    pub pos_x_pct: f32, // 0.0..=1.0
    #[serde(default = "default_pos_pct")]
    pub pos_y_pct: f32, // 0.0..=1.0
    #[serde(default = "default_margin_pct")]
    pub margin_pct: f32,
}

fn default_mode() -> String {
    "text".to_string()
}
fn default_font_family() -> String {
    "Segoe UI".to_string()
}
fn default_font_weight() -> String {
    "bold".to_string()
}
fn default_text_color() -> String {
    "#FFFFFF".to_string()
}
fn default_true() -> bool {
    true
}
fn default_scale_pct() -> f32 {
    12.0
}
fn default_opacity() -> f32 {
    0.75
}
fn default_anchor() -> String {
    "bottom-right".to_string()
}
fn default_pos_pct() -> f32 {
    0.97
}
fn default_margin_pct() -> f32 {
    3.0
}
fn default_combo_layout() -> String {
    "right".to_string()
}
fn default_text_size_pct() -> f32 {
    100.0
}

impl Default for WatermarkConfig {
    fn default() -> Self {
        Self {
            enabled_by_default: false,
            mode: default_mode(),
            text: String::new(),
            font_family: default_font_family(),
            font_weight: default_font_weight(),
            text_color: default_text_color(),
            shadow_enabled: true,
            outline_enabled: false,
            combo_layout: default_combo_layout(),
            text_size_pct: default_text_size_pct(),
            logo_path: None,
            rendered_png_path: None,
            active_preset_id: None,
            scale_pct: default_scale_pct(),
            opacity: default_opacity(),
            anchor: default_anchor(),
            pos_x_pct: default_pos_pct(),
            pos_y_pct: default_pos_pct(),
            margin_pct: default_margin_pct(),
        }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct WatermarkAssetPaths {
    pub rendered_png_path: String,
    pub logo_path: Option<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct WatermarkLogoGenResult {
    pub logo_path: String,
    pub data_url: String,
    pub has_native_alpha: bool,
    pub warning: Option<String>,
}

pub fn watermark_rendered_path(workspace_path: &str) -> PathBuf {
    Path::new(workspace_path)
        .join("config")
        .join(WATERMARK_RENDERED_FILENAME)
}

pub fn watermark_logo_path(workspace_path: &str) -> PathBuf {
    Path::new(workspace_path)
        .join("config")
        .join(WATERMARK_LOGO_FILENAME)
}

/// Computes the exact placement rectangle `(x, y, width, height)` for a watermark on a frame.
/// Scale is relative to the frame's short side (`min(frame_w, frame_h)`), capped at 85% of frame width/height.
pub fn compute_watermark_rect(
    frame_w: u32,
    frame_h: u32,
    wm_w: u32,
    wm_h: u32,
    cfg: &WatermarkConfig,
) -> (i64, i64, u32, u32) {
    let fw = frame_w.max(1) as f64;
    let fh = frame_h.max(1) as f64;
    let short_side = fw.min(fh);
    let scale = (cfg.scale_pct.clamp(4.0, 40.0) as f64) / 100.0;
    let aspect = (wm_w.max(1) as f64) / (wm_h.max(1) as f64);

    let mut target_h = (short_side * scale).max(12.0);
    let mut target_w = target_h * aspect;

    let max_w = (fw * 0.85).max(2.0);
    let max_h = (fh * 0.85).max(2.0);
    if target_w > max_w {
        let ratio = max_w / target_w;
        target_w = max_w;
        target_h *= ratio;
    }
    if target_h > max_h {
        let ratio = max_h / target_h;
        target_h = max_h;
        target_w *= ratio;
    }

    let w = target_w.round().clamp(2.0, fw) as u32;
    let h = target_h.round().clamp(2.0, fh) as u32;
    let margin_x = (short_side * (cfg.margin_pct.clamp(0.0, 20.0) as f64) / 100.0).round() as i64;
    let margin_y = margin_x;

    let (raw_x, raw_y) = match cfg.anchor.as_str() {
        "top-left" => (margin_x, margin_y),
        "top-right" => (frame_w as i64 - w as i64 - margin_x, margin_y),
        "bottom-left" => (margin_x, frame_h as i64 - h as i64 - margin_y),
        "center" => (
            (frame_w as i64 - w as i64) / 2,
            (frame_h as i64 - h as i64) / 2,
        ),
        "custom" => {
            let cx = (cfg.pos_x_pct.clamp(0.0, 1.0) as f64) * fw;
            let cy = (cfg.pos_y_pct.clamp(0.0, 1.0) as f64) * fh;
            ((cx - (w as f64) / 2.0).round() as i64, (cy - (h as f64) / 2.0).round() as i64)
        }
        _ => (
            frame_w as i64 - w as i64 - margin_x,
            frame_h as i64 - h as i64 - margin_y,
        ),
    };

    let max_x = (frame_w as i64 - w as i64).max(0);
    let max_y = (frame_h as i64 - h as i64).max(0);
    (raw_x.clamp(0, max_x), raw_y.clamp(0, max_y), w, h)
}

/// Applies the rendered watermark PNG to a photo file atomically, preserving format (PNG/JPEG/WebP).
pub fn apply_watermark_to_image(
    input_path: &Path,
    output_path: &Path,
    wm_png_path: &Path,
    cfg: &WatermarkConfig,
) -> Result<(), String> {
    if !input_path.is_file() {
        return Err(format!("Исходный файл не найден: {}", input_path.display()));
    }
    if !wm_png_path.is_file() {
        return Err(format!("Файл подписи не найден: {}", wm_png_path.display()));
    }

    let base_dyn = image::open(input_path)
        .map_err(|e| format!("Не удалось открыть изображение {}: {e}", input_path.display()))?;
    let mut base = base_dyn.to_rgba8();
    let wm_raw = image::open(wm_png_path)
        .map_err(|e| format!("Не удалось открыть PNG подписи {}: {e}", wm_png_path.display()))?
        .to_rgba8();

    let (fw, fh) = base.dimensions();
    let (wm_w, wm_h) = wm_raw.dimensions();
    let (x, y, target_w, target_h) = compute_watermark_rect(fw, fh, wm_w, wm_h, cfg);

    let mut wm = image::imageops::resize(&wm_raw, target_w, target_h, FilterType::Lanczos3);
    let opacity = cfg.opacity.clamp(0.15, 1.0);
    if (opacity - 1.0).abs() > 0.001 {
        for px in wm.pixels_mut() {
            px[3] = ((px[3] as f32) * opacity).round().clamp(0.0, 255.0) as u8;
        }
    }

    alpha_composite_rgba(&mut base, &wm, x, y);

    let ext = output_path
        .extension()
        .and_then(|s| s.to_str())
        .unwrap_or("png")
        .to_ascii_lowercase();
    let tmp_path = output_path.with_extension(format!("{ext}.wm_tmp"));
    if let Some(parent) = output_path.parent() {
        let _ = fs::create_dir_all(parent);
    }

    let save_res = match ext.as_str() {
        "jpg" | "jpeg" => {
            let rgb = image::DynamicImage::ImageRgba8(base).to_rgb8();
            rgb.save_with_format(&tmp_path, ImageFormat::Jpeg)
        }
        "webp" => base.save_with_format(&tmp_path, ImageFormat::WebP),
        _ => base.save_with_format(&tmp_path, ImageFormat::Png),
    };
    if let Err(e) = save_res {
        let _ = fs::remove_file(&tmp_path);
        return Err(format!("Не удалось сохранить подписанное изображение: {e}"));
    }

    if output_path.exists() {
        let _ = fs::remove_file(output_path);
    }
    fs::rename(&tmp_path, output_path).map_err(|e| {
        let _ = fs::remove_file(&tmp_path);
        format!("Не удалось атомарно сохранить {}: {e}", output_path.display())
    })
}

fn alpha_composite_rgba(dst: &mut RgbaImage, src: &RgbaImage, offset_x: i64, offset_y: i64) {
    let (dw, dh) = dst.dimensions();
    let (sw, sh) = src.dimensions();
    for sy in 0..sh {
        let dy = offset_y + sy as i64;
        if dy < 0 || dy >= dh as i64 {
            continue;
        }
        for sx in 0..sw {
            let dx = offset_x + sx as i64;
            if dx < 0 || dx >= dw as i64 {
                continue;
            }
            let s = src.get_pixel(sx, sy);
            let sa = s[3] as f32 / 255.0;
            if sa <= 0.0 {
                continue;
            }
            let d = dst.get_pixel(dx as u32, dy as u32);
            let da = d[3] as f32 / 255.0;
            let out_a = sa + da * (1.0 - sa);
            if out_a <= 0.0 {
                continue;
            }
            let blend = |sc: u8, dc: u8| -> u8 {
                let sf = sc as f32 / 255.0;
                let df = dc as f32 / 255.0;
                (((sf * sa + df * da * (1.0 - sa)) / out_a) * 255.0)
                    .round()
                    .clamp(0.0, 255.0) as u8
            };
            dst.put_pixel(
                dx as u32,
                dy as u32,
                Rgba([
                    blend(s[0], d[0]),
                    blend(s[1], d[1]),
                    blend(s[2], d[2]),
                    (out_a * 255.0).round().clamp(0.0, 255.0) as u8,
                ]),
            );
        }
    }
}

/// Builds the exact FFmpeg CLI argument list for overlaying a PNG watermark onto a video.
#[allow(clippy::too_many_arguments)]
pub fn build_ffmpeg_watermark_args(
    input_path: &str,
    wm_png_path: &str,
    output_path: &str,
    x: i64,
    y: i64,
    w: u32,
    h: u32,
    opacity: f32,
) -> Vec<String> {
    let op = opacity.clamp(0.15, 1.0);
    let filter = format!(
        "[1:v]scale={w}:{h},format=rgba,colorchannelmixer=aa={op:.3}[wm];[0:v][wm]overlay={x}:{y}[v]"
    );
    vec![
        "-y".to_string(),
        "-i".to_string(),
        input_path.to_string(),
        "-i".to_string(),
        wm_png_path.to_string(),
        "-filter_complex".to_string(),
        filter,
        "-map".to_string(),
        "[v]".to_string(),
        "-map".to_string(),
        "0:a?".to_string(),
        "-c:a".to_string(),
        "copy".to_string(),
        "-c:v".to_string(),
        "libx264".to_string(),
        "-crf".to_string(),
        "18".to_string(),
        "-preset".to_string(),
        "fast".to_string(),
        "-pix_fmt".to_string(),
        "yuv420p".to_string(),
        output_path.to_string(),
    ]
}

fn find_workspace_tool(workspace_path: &str, name: &str) -> PathBuf {
    let exe_name = if cfg!(target_os = "windows") && !name.ends_with(".exe") {
        format!("{name}.exe")
    } else {
        name.to_string()
    };
    let local = Path::new(workspace_path).join("bin").join(&exe_name);
    if local.is_file() {
        local
    } else {
        PathBuf::from(exe_name)
    }
}

fn probe_video_dimensions(ffprobe: &Path, input_path: &Path) -> Result<(u32, u32), String> {
    let mut cmd = Command::new(ffprobe);
    cmd.args([
        "-v",
        "error",
        "-select_streams",
        "v:0",
        "-show_entries",
        "stream=width,height",
        "-of",
        "csv=p=0:s=x",
    ])
    .arg(input_path);
    #[cfg(target_os = "windows")]
    cmd.creation_flags(CREATE_NO_WINDOW);

    let out = cmd
        .output()
        .map_err(|e| format!("Не удалось запустить ffprobe для {}: {e}", input_path.display()))?;
    if !out.status.success() {
        let stderr = String::from_utf8_lossy(&out.stderr);
        return Err(format!("ffprobe завершился с ошибкой: {}", stderr.trim()));
    }
    let text = String::from_utf8_lossy(&out.stdout);
    let first_line = text.lines().next().unwrap_or("").trim();
    let mut parts = first_line.split('x');
    let w = parts
        .next()
        .and_then(|s| s.parse::<u32>().ok())
        .filter(|&v| v > 0)
        .ok_or_else(|| format!("Не удалось определить ширину видео из '{first_line}'"))?;
    let h = parts
        .next()
        .and_then(|s| s.parse::<u32>().ok())
        .filter(|&v| v > 0)
        .ok_or_else(|| format!("Не удалось определить высоту видео из '{first_line}'"))?;
    Ok((w, h))
}

/// Applies the rendered watermark PNG to a video using the bundled FFmpeg/FFprobe binaries.
pub fn apply_watermark_to_video(
    workspace_path: &str,
    input_path: &Path,
    output_path: &Path,
    wm_png_path: &Path,
    cfg: &WatermarkConfig,
) -> Result<(), String> {
    if !input_path.is_file() {
        return Err(format!("Исходное видео не найдено: {}", input_path.display()));
    }
    if !wm_png_path.is_file() {
        return Err(format!("Файл подписи не найден: {}", wm_png_path.display()));
    }

    let ffprobe = find_workspace_tool(workspace_path, "ffprobe");
    let ffmpeg = find_workspace_tool(workspace_path, "ffmpeg");
    let (frame_w, frame_h) = probe_video_dimensions(&ffprobe, input_path)?;
    let (wm_w, wm_h) = image::image_dimensions(wm_png_path)
        .map_err(|e| format!("Не удалось прочитать размеры PNG подписи: {e}"))?;
    let (x, y, w, h) = compute_watermark_rect(frame_w, frame_h, wm_w, wm_h, cfg);

    let ext = output_path
        .extension()
        .and_then(|s| s.to_str())
        .unwrap_or("mp4");
    let tmp_path = output_path.with_extension(format!("wm_tmp.{ext}"));
    if let Some(parent) = output_path.parent() {
        let _ = fs::create_dir_all(parent);
    }

    let args = build_ffmpeg_watermark_args(
        &input_path.to_string_lossy(),
        &wm_png_path.to_string_lossy(),
        &tmp_path.to_string_lossy(),
        x,
        y,
        w,
        h,
        cfg.opacity,
    );

    let mut cmd = Command::new(&ffmpeg);
    cmd.args(&args);
    #[cfg(target_os = "windows")]
    cmd.creation_flags(CREATE_NO_WINDOW);

    let out = cmd
        .output()
        .map_err(|e| format!("Не удалось запустить ffmpeg: {e}"))?;
    if !out.status.success() {
        let _ = fs::remove_file(&tmp_path);
        let stderr = String::from_utf8_lossy(&out.stderr);
        let tail: String = stderr
            .lines()
            .rev()
            .take(6)
            .collect::<Vec<_>>()
            .into_iter()
            .rev()
            .collect::<Vec<_>>()
            .join("\n");
        return Err(format!("ffmpeg завершился с ошибкой:\n{tail}"));
    }

    if output_path.exists() {
        let _ = fs::remove_file(output_path);
    }
    fs::rename(&tmp_path, output_path).map_err(|e| {
        let _ = fs::remove_file(&tmp_path);
        format!("Не удалось атомарно сохранить {}: {e}", output_path.display())
    })
}

/// Wraps a concise English logo prompt into the official Qwen-Image-2.1 RGBA transparency template.
pub fn build_qwen21_rgba_logo_prompt(prompt_en: &str, style: Option<&str>) -> String {
    let base = prompt_en.trim().trim_end_matches('.');
    let style_part = style
        .map(str::trim)
        .filter(|s| !s.is_empty())
        .map(|s| format!(", {s} style"))
        .unwrap_or_default();
    format!(
        "This is an RGBA image with transparency. {base}{style_part}. Clean isolated emblem logo icon, centered, sharp edges, high contrast, no background. The image has alpha channel and the background is transparent."
    )
}

/// Ensures the image has genuine alpha transparency (falling back to corner-connected uniform
/// background removal if all pixels are opaque) and tightly crops transparent margins with `pad` px.
/// Returns `(cropped_image, had_native_alpha)`.
pub fn trim_transparent_and_ensure_alpha(img: &RgbaImage, pad: u32) -> (RgbaImage, bool) {
    let (w, h) = img.dimensions();
    if w == 0 || h == 0 {
        return (img.clone(), false);
    }

    let had_native_alpha = img.pixels().any(|p| p[3] < 245);
    let mut work = img.clone();

    if !had_native_alpha {
        // Flood-fill near-uniform background connected to the 4 image corners
        let corners = [(0u32, 0u32), (w - 1, 0), (0, h - 1), (w - 1, h - 1)];
        let mut sum_r = 0u32;
        let mut sum_g = 0u32;
        let mut sum_b = 0u32;
        for (cx, cy) in corners {
            let p = img.get_pixel(cx, cy);
            sum_r += p[0] as u32;
            sum_g += p[1] as u32;
            sum_b += p[2] as u32;
        }
        let bg_r = (sum_r / 4) as i32;
        let bg_g = (sum_g / 4) as i32;
        let bg_b = (sum_b / 4) as i32;

        let color_dist = |p: &Rgba<u8>| -> f32 {
            let dr = (p[0] as i32 - bg_r) as f32;
            let dg = (p[1] as i32 - bg_g) as f32;
            let db = (p[2] as i32 - bg_b) as f32;
            (dr * dr + dg * dg + db * db).sqrt()
        };

        let tol_hard = 28.0_f32;
        let tol_soft = 46.0_f32;
        let mut visited = vec![false; (w * h) as usize];
        let mut queue = VecDeque::new();
        for (cx, cy) in corners {
            let idx = (cy * w + cx) as usize;
            if !visited[idx] && color_dist(work.get_pixel(cx, cy)) <= tol_soft {
                visited[idx] = true;
                queue.push_back((cx, cy));
            }
        }
        while let Some((x, y)) = queue.pop_front() {
            let p = work.get_pixel_mut(x, y);
            let d = {
                let dr = (p[0] as i32 - bg_r) as f32;
                let dg = (p[1] as i32 - bg_g) as f32;
                let db = (p[2] as i32 - bg_b) as f32;
                (dr * dr + dg * dg + db * db).sqrt()
            };
            if d <= tol_hard {
                p[3] = 0;
            } else {
                let t = ((d - tol_hard) / (tol_soft - tol_hard)).clamp(0.0, 1.0);
                p[3] = (t * 255.0).round() as u8;
            }
            if d <= tol_soft {
                for (nx, ny) in [
                    (x.saturating_sub(1), y),
                    ((x + 1).min(w - 1), y),
                    (x, y.saturating_sub(1)),
                    (x, (y + 1).min(h - 1)),
                ] {
                    let nidx = (ny * w + nx) as usize;
                    if !visited[nidx] && color_dist(work.get_pixel(nx, ny)) <= tol_soft {
                        visited[nidx] = true;
                        queue.push_back((nx, ny));
                    }
                }
            }
        }
    }

    // Tight crop to pixels with alpha > 8
    let mut min_x = w;
    let mut min_y = h;
    let mut max_x = 0u32;
    let mut max_y = 0u32;
    let mut found = false;
    for y in 0..h {
        for x in 0..w {
            if work.get_pixel(x, y)[3] > 8 {
                found = true;
                if x < min_x {
                    min_x = x;
                }
                if y < min_y {
                    min_y = y;
                }
                if x > max_x {
                    max_x = x;
                }
                if y > max_y {
                    max_y = y;
                }
            }
        }
    }

    if !found {
        return (work, had_native_alpha);
    }

    let x0 = min_x.saturating_sub(pad);
    let y0 = min_y.saturating_sub(pad);
    let x1 = (max_x + 1 + pad).min(w);
    let y1 = (max_y + 1 + pad).min(h);
    let cw = (x1 - x0).max(1);
    let ch = (y1 - y0).max(1);

    let mut out = RgbaImage::new(cw, ch);
    for y in 0..ch {
        for x in 0..cw {
            out.put_pixel(x, y, *work.get_pixel(x0 + x, y0 + y));
        }
    }
    (out, had_native_alpha)
}

pub fn decode_base64_png(input: &str) -> Result<Vec<u8>, String> {
    let trimmed = input.trim();
    let payload = if let Some(idx) = trimmed.find("base64,") {
        &trimmed[idx + 7..]
    } else {
        trimmed
    };
    base64::engine::general_purpose::STANDARD
        .decode(payload.trim())
        .map_err(|e| format!("Некорректный base64 PNG: {e}"))
}

pub fn encode_rgba_to_png_bytes(img: &RgbaImage) -> Result<Vec<u8>, String> {
    let mut buf = Vec::new();
    let mut cursor = std::io::Cursor::new(&mut buf);
    img.write_to(&mut cursor, ImageFormat::Png)
        .map_err(|e| format!("Не удалось закодировать PNG: {e}"))?;
    Ok(buf)
}

const FALLBACK_FONTS: &[&str] = &[
    "Segoe UI",
    "Arial",
    "Verdana",
    "Georgia",
    "Impact",
    "Consolas",
    "Times New Roman",
    "Trebuchet MS",
];

fn clean_windows_font_name(raw: &str) -> Option<String> {
    let mut name = raw.trim().to_string();
    for suffix in ["(TrueType)", "(OpenType)", "(All res)"] {
        if let Some(pos) = name.find(suffix) {
            name = name[..pos].trim().to_string();
        }
    }
    if name.contains('&') {
        name = name.split('&').next().unwrap_or("").trim().to_string();
    }
    let style_suffixes = [
        " Bold Italic",
        " Bold Oblique",
        " Italic",
        " Oblique",
        " Bold",
        " Regular",
        " Light",
        " Semilight",
        " SemiLight",
        " Semibold",
        " SemiBold",
        " Medium",
        " Black",
        " Thin",
        " ExtraBold",
        " ExtraLight",
    ];
    loop {
        let mut stripped = false;
        for suf in style_suffixes {
            if name.ends_with(suf) && name.len() > suf.len() + 1 {
                name = name[..name.len() - suf.len()].trim().to_string();
                stripped = true;
                break;
            }
        }
        if !stripped {
            break;
        }
    }
    let cleaned = name.trim().to_string();
    if cleaned.is_empty() || cleaned.starts_with('@') || cleaned.len() > 64 {
        None
    } else {
        Some(cleaned)
    }
}

/// Returns a sorted, deduplicated list of system fonts merged with safe Windows fallbacks.
pub fn list_system_fonts() -> Vec<String> {
    let mut fonts: BTreeSet<String> = FALLBACK_FONTS.iter().map(|s| s.to_string()).collect();

    #[cfg(target_os = "windows")]
    {
        for key in [
            r"HKLM\SOFTWARE\Microsoft\Windows NT\CurrentVersion\Fonts",
            r"HKCU\SOFTWARE\Microsoft\Windows NT\CurrentVersion\Fonts",
        ] {
            let mut cmd = Command::new("reg");
            cmd.args(["query", key]);
            cmd.creation_flags(CREATE_NO_WINDOW);
            if let Ok(out) = cmd.output() {
                if out.status.success() {
                    let stdout = String::from_utf8_lossy(&out.stdout);
                    for line in stdout.lines() {
                        let trimmed = line.trim();
                        if let Some(pos) = trimmed.find("REG_SZ") {
                            let raw_name = trimmed[..pos].trim();
                            if let Some(clean) = clean_windows_font_name(raw_name) {
                                fonts.insert(clean);
                            }
                        }
                    }
                }
            }
        }
    }

    fonts.into_iter().collect()
}

/// Appends a unique `_wm_<run_tag>` suffix to `filename_prefix` on ComfyUI save nodes
/// (`SaveImage`, `SaveVideo`, `VHS_VideoCombine`, etc.) when watermark post-processing
/// is enabled. Upstream diffusion/VAE nodes remain cached in ComfyUI on repeated
/// fixed-seed runs, while the save node writes a fresh clean file so post-processing
/// never overwrites an unsigned original or double-stamps a cached file.
pub fn tag_workflow_save_nodes_for_watermark(graph: &mut serde_json::Value, run_tag: &str) {
    let Some(nodes) = graph.as_object_mut() else {
        return;
    };
    for node in nodes.values_mut() {
        let class_type = node
            .get("class_type")
            .and_then(|v| v.as_str())
            .unwrap_or("");
        if class_type.starts_with("Save") || class_type == "VHS_VideoCombine" {
            if let Some(inputs) = node.get_mut("inputs").and_then(|v| v.as_object_mut()) {
                if let Some(prefix_val) = inputs.get_mut("filename_prefix") {
                    if let Some(prefix) = prefix_val.as_str() {
                        *prefix_val = serde_json::Value::String(format!("{prefix}_wm_{run_tag}"));
                    }
                }
            }
        }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct WatermarkPreset {
    pub id: String,
    pub name: String,
    pub config: WatermarkConfig,
    pub created_at: String,
    pub updated_at: String,
}

pub fn watermark_presets_dir(workspace_path: &str) -> PathBuf {
    Path::new(workspace_path)
        .join("config")
        .join("watermark_presets")
}

pub fn watermark_presets_index_path(workspace_path: &str) -> PathBuf {
    watermark_presets_dir(workspace_path).join("presets.json")
}

fn sanitize_preset_id(raw: &str) -> String {
    let clean: String = raw
        .chars()
        .filter(|c| c.is_ascii_alphanumeric() || *c == '_' || *c == '-')
        .collect();
    if clean.is_empty() {
        format!("wm_{}", &uuid::Uuid::new_v4().simple().to_string()[..8])
    } else {
        clean
    }
}

pub fn watermark_preset_dir(workspace_path: &str, preset_id: &str) -> PathBuf {
    watermark_presets_dir(workspace_path).join(sanitize_preset_id(preset_id))
}

fn read_presets_index(workspace_path: &str) -> Result<Vec<WatermarkPreset>, String> {
    let path = watermark_presets_index_path(workspace_path);
    if !path.is_file() {
        return Ok(Vec::new());
    }
    let raw = fs::read_to_string(&path)
        .map_err(|e| format!("Не удалось прочитать библиотеку подписей: {e}"))?;
    let presets: Vec<WatermarkPreset> = serde_json::from_str(&raw)
        .map_err(|e| format!("Не удалось разобрать библиотеку подписей: {e}"))?;
    Ok(presets)
}

fn write_presets_index(workspace_path: &str, presets: &[WatermarkPreset]) -> Result<(), String> {
    let dir = watermark_presets_dir(workspace_path);
    fs::create_dir_all(&dir)
        .map_err(|e| format!("Не удалось создать папку watermark_presets: {e}"))?;
    let path = watermark_presets_index_path(workspace_path);
    let tmp = dir.join("presets.json.tmp");
    let json = serde_json::to_string_pretty(presets)
        .map_err(|e| format!("Ошибка сериализации библиотеки подписей: {e}"))?;
    fs::write(&tmp, json)
        .map_err(|e| format!("Не удалось записать библиотеку подписей: {e}"))?;
    fs::rename(&tmp, &path)
        .map_err(|e| format!("Не удалось сохранить библиотеку подписей: {e}"))?;
    Ok(())
}

pub fn list_watermark_presets(workspace_path: &str) -> Result<Vec<WatermarkPreset>, String> {
    let mut presets = read_presets_index(workspace_path)?;
    for p in &mut presets {
        let pdir = watermark_preset_dir(workspace_path, &p.id);
        let rendered = pdir.join("rendered.png");
        let logo = pdir.join("logo.png");
        p.config.rendered_png_path = if rendered.is_file() {
            Some(rendered.to_string_lossy().to_string())
        } else {
            None
        };
        p.config.logo_path = if logo.is_file() {
            Some(logo.to_string_lossy().to_string())
        } else {
            None
        };
    }
    presets.sort_by(|a, b| b.updated_at.cmp(&a.updated_at));
    Ok(presets)
}

pub fn save_watermark_preset(
    workspace_path: &str,
    name: &str,
    preset_id: Option<&str>,
    config: &WatermarkConfig,
) -> Result<WatermarkPreset, String> {
    let trimmed_name = name.trim();
    if trimmed_name.is_empty() {
        return Err("Введите название пресета.".to_string());
    }

    let id = match preset_id.map(str::trim).filter(|s| !s.is_empty()) {
        Some(existing) => sanitize_preset_id(existing),
        None => format!("wm_{}", &uuid::Uuid::new_v4().simple().to_string()[..8]),
    };

    let pdir = watermark_preset_dir(workspace_path, &id);
    fs::create_dir_all(&pdir)
        .map_err(|e| format!("Не удалось создать папку пресета: {e}"))?;

    let active_rendered = watermark_rendered_path(workspace_path);
    let preset_rendered = pdir.join("rendered.png");
    if active_rendered.is_file() {
        fs::copy(&active_rendered, &preset_rendered)
            .map_err(|e| format!("Не удалось скопировать слой подписи в пресет: {e}"))?;
    }

    let active_logo = watermark_logo_path(workspace_path);
    let preset_logo = pdir.join("logo.png");
    if config.logo_path.is_some() && active_logo.is_file() {
        fs::copy(&active_logo, &preset_logo)
            .map_err(|e| format!("Не удалось скопировать логотип в пресет: {e}"))?;
    } else if preset_logo.exists() {
        let _ = fs::remove_file(&preset_logo);
    }

    let mut stored_cfg = config.clone();
    stored_cfg.active_preset_id = Some(id.clone());
    stored_cfg.rendered_png_path = if preset_rendered.is_file() {
        Some(preset_rendered.to_string_lossy().to_string())
    } else {
        None
    };
    stored_cfg.logo_path = if preset_logo.is_file() {
        Some(preset_logo.to_string_lossy().to_string())
    } else {
        None
    };

    let now = crate::downloader::chrono_now_string();
    let mut presets = read_presets_index(workspace_path)?;
    let saved_preset = if let Some(existing) = presets.iter_mut().find(|p| p.id == id) {
        existing.name = trimmed_name.to_string();
        existing.config = stored_cfg;
        existing.updated_at = now;
        existing.clone()
    } else {
        let preset = WatermarkPreset {
            id: id.clone(),
            name: trimmed_name.to_string(),
            config: stored_cfg,
            created_at: now.clone(),
            updated_at: now,
        };
        presets.push(preset.clone());
        preset
    };

    write_presets_index(workspace_path, &presets)?;

    if let Ok(mut ws_cfg) = crate::downloader::load_workspace_config(workspace_path) {
        ws_cfg.watermark.active_preset_id = Some(id);
        ws_cfg.updated_at = crate::downloader::chrono_now_string();
        let _ = crate::downloader::save_workspace_config(&ws_cfg);
    }

    Ok(saved_preset)
}

pub fn activate_watermark_preset(
    workspace_path: &str,
    preset_id: &str,
) -> Result<WatermarkConfig, String> {
    let clean_id = sanitize_preset_id(preset_id);
    let presets = read_presets_index(workspace_path)?;
    let preset = presets
        .into_iter()
        .find(|p| p.id == clean_id)
        .ok_or_else(|| "Пресет подписи не найден.".to_string())?;

    let pdir = watermark_preset_dir(workspace_path, &clean_id);
    let active_rendered = watermark_rendered_path(workspace_path);
    if let Some(parent) = active_rendered.parent() {
        let _ = fs::create_dir_all(parent);
    }
    let preset_rendered = pdir.join("rendered.png");
    if preset_rendered.is_file() {
        fs::copy(&preset_rendered, &active_rendered)
            .map_err(|e| format!("Не удалось активировать файл подписи: {e}"))?;
    }

    let active_logo = watermark_logo_path(workspace_path);
    let preset_logo = pdir.join("logo.png");
    if preset_logo.is_file() {
        fs::copy(&preset_logo, &active_logo)
            .map_err(|e| format!("Не удалось активировать логотип пресета: {e}"))?;
    } else if active_logo.exists() {
        let _ = fs::remove_file(&active_logo);
    }

    let mut ws_cfg = crate::downloader::load_workspace_config(workspace_path)?;
    let prev_enabled = ws_cfg.watermark.enabled_by_default;
    let mut next_cfg = preset.config;
    next_cfg.enabled_by_default = prev_enabled;
    next_cfg.active_preset_id = Some(clean_id);
    next_cfg.rendered_png_path = if active_rendered.is_file() {
        Some(active_rendered.to_string_lossy().to_string())
    } else {
        None
    };
    next_cfg.logo_path = if active_logo.is_file() {
        Some(active_logo.to_string_lossy().to_string())
    } else {
        None
    };

    ws_cfg.watermark = next_cfg.clone();
    ws_cfg.updated_at = crate::downloader::chrono_now_string();
    crate::downloader::save_workspace_config(&ws_cfg)?;
    Ok(next_cfg)
}

pub fn delete_watermark_preset(workspace_path: &str, preset_id: &str) -> Result<(), String> {
    let clean_id = sanitize_preset_id(preset_id);
    let mut presets = read_presets_index(workspace_path)?;
    let before = presets.len();
    presets.retain(|p| p.id != clean_id);
    if presets.len() != before {
        write_presets_index(workspace_path, &presets)?;
    }

    let pdir = watermark_preset_dir(workspace_path, &clean_id);
    if let Err(e) = fs::remove_dir_all(&pdir) {
        if e.kind() != std::io::ErrorKind::NotFound {
            return Err(format!("Не удалось удалить папку пресета: {e}"));
        }
    }

    if let Ok(mut ws_cfg) = crate::downloader::load_workspace_config(workspace_path) {
        if ws_cfg.watermark.active_preset_id.as_deref() == Some(clean_id.as_str()) {
            ws_cfg.watermark.active_preset_id = None;
            ws_cfg.updated_at = crate::downloader::chrono_now_string();
            let _ = crate::downloader::save_workspace_config(&ws_cfg);
        }
    }

    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_compute_watermark_rect_all_aspects_and_anchors() {
        let formats = [(1024, 1024), (1920, 1080), (1080, 1920), (1280, 960)];
        let anchors = [
            "bottom-right",
            "bottom-left",
            "top-right",
            "top-left",
            "center",
            "custom",
        ];
        for (fw, fh) in formats {
            for anchor in anchors {
                let cfg = WatermarkConfig {
                    anchor: anchor.to_string(),
                    scale_pct: 12.0,
                    margin_pct: 3.0,
                    pos_x_pct: 0.25,
                    pos_y_pct: 0.75,
                    ..Default::default()
                };
                let (x, y, w, h) = compute_watermark_rect(fw, fh, 600, 150, &cfg);
                assert!(w >= 2 && h >= 2, "invalid dims {w}x{h}");
                assert!(x >= 0 && y >= 0, "negative origin ({x},{y}) for {fw}x{fh} {anchor}");
                assert!(
                    x + w as i64 <= fw as i64 && y + h as i64 <= fh as i64,
                    "overflow ({x},{y},{w},{h}) for {fw}x{fh} {anchor}"
                );
            }
        }
        // Custom at extreme corners must still clamp inside frame
        let edge_cfg = WatermarkConfig {
            anchor: "custom".to_string(),
            pos_x_pct: 1.0,
            pos_y_pct: 1.0,
            scale_pct: 20.0,
            ..Default::default()
        };
        let (x, y, w, h) = compute_watermark_rect(1280, 720, 400, 100, &edge_cfg);
        assert_eq!(x + w as i64, 1280);
        assert_eq!(y + h as i64, 720);
    }

    #[test]
    fn test_apply_watermark_to_image_modifies_target_corner_only() {
        let dir = std::env::temp_dir().join(format!(
            "xaxix_wm_test_{}",
            std::time::SystemTime::now()
                .duration_since(std::time::UNIX_EPOCH)
                .unwrap()
                .subsec_nanos()
        ));
        fs::create_dir_all(&dir).unwrap();
        let src_path = dir.join("src.png");
        let wm_path = dir.join("wm.png");
        let out_path = dir.join("out.png");

        let base = RgbaImage::from_pixel(400, 300, Rgba([20, 20, 20, 255]));
        base.save(&src_path).unwrap();
        let wm = RgbaImage::from_pixel(120, 40, Rgba([255, 163, 26, 255]));
        wm.save(&wm_path).unwrap();

        let cfg = WatermarkConfig {
            anchor: "bottom-right".to_string(),
            scale_pct: 15.0,
            opacity: 0.8,
            margin_pct: 3.0,
            ..Default::default()
        };
        apply_watermark_to_image(&src_path, &out_path, &wm_path, &cfg).unwrap();

        let res = image::open(&out_path).unwrap().to_rgba8();
        assert_eq!(res.dimensions(), (400, 300));
        // Top-left must remain untouched
        assert_eq!(*res.get_pixel(5, 5), Rgba([20, 20, 20, 255]));
        // Bottom-right region must be changed toward orange
        let br = res.get_pixel(370, 270);
        assert!(br[0] > 180 && br[1] > 100, "expected watermark pixel, got {br:?}");

        let _ = fs::remove_dir_all(&dir);
    }

    #[test]
    fn test_build_ffmpeg_watermark_args() {
        let args = build_ffmpeg_watermark_args(
            "in.mp4",
            "wm.png",
            "out.mp4",
            100,
            200,
            320,
            80,
            0.75,
        );
        let joined = args.join(" ");
        assert!(joined.contains("scale=320:80"));
        assert!(joined.contains("colorchannelmixer=aa=0.750"));
        assert!(joined.contains("overlay=100:200"));
        assert!(joined.contains("-c:a copy"));
        assert!(joined.contains("-c:v libx264"));
    }

    #[test]
    fn test_rgba_prompt_wrapper_and_trim_transparent() {
        let prompt = build_qwen21_rgba_logo_prompt("minimalist golden fox emblem", Some("vector"));
        assert!(prompt.starts_with("This is an RGBA image with transparency."));
        assert!(prompt.contains("minimalist golden fox emblem"));
        assert!(prompt.contains("The image has alpha channel and the background is transparent."));

        // 1) Native alpha image: tight trim to content + 4px pad
        let mut native = RgbaImage::from_pixel(100, 100, Rgba([0, 0, 0, 0]));
        for y in 40..60 {
            for x in 30..70 {
                native.put_pixel(x, y, Rgba([255, 163, 26, 255]));
            }
        }
        let (cropped, had_alpha) = trim_transparent_and_ensure_alpha(&native, 4);
        assert!(had_alpha);
        assert_eq!(cropped.dimensions(), (48, 28));

        // 2) Opaque white background fallback: removes corner-connected white and crops
        let mut opaque = RgbaImage::from_pixel(100, 100, Rgba([255, 255, 255, 255]));
        for y in 35..65 {
            for x in 35..65 {
                opaque.put_pixel(x, y, Rgba([10, 10, 10, 255]));
            }
        }
        let (fallback, had_alpha2) = trim_transparent_and_ensure_alpha(&opaque, 4);
        assert!(!had_alpha2);
        assert_eq!(fallback.dimensions(), (38, 38));
        assert_eq!(fallback.get_pixel(0, 0)[3], 0);
    }

    #[test]
    fn test_tag_workflow_save_nodes_for_watermark() {
        let mut graph = serde_json::json!({
            "11": {
                "class_type": "KSampler",
                "inputs": { "seed": 4201, "filename_prefix": "should_not_change" }
            },
            "13": {
                "class_type": "SaveImage",
                "inputs": { "filename_prefix": "XAXiX_Qwen21", "images": ["12", 0] }
            },
            "50": {
                "class_type": "SaveVideo",
                "inputs": { "filename_prefix": "XAXiX_Video", "video": ["14", 0] }
            }
        });
        tag_workflow_save_nodes_for_watermark(&mut graph, "abc123");
        assert_eq!(
            graph["11"]["inputs"]["filename_prefix"].as_str(),
            Some("should_not_change")
        );
        assert_eq!(
            graph["13"]["inputs"]["filename_prefix"].as_str(),
            Some("XAXiX_Qwen21_wm_abc123")
        );
        assert_eq!(
            graph["50"]["inputs"]["filename_prefix"].as_str(),
            Some("XAXiX_Video_wm_abc123")
        );
    }

    #[test]
    fn test_watermark_presets_crud_and_activate() {
        let dir = std::env::temp_dir().join(format!(
            "xaxix_wm_presets_{}",
            std::time::SystemTime::now()
                .duration_since(std::time::UNIX_EPOCH)
                .unwrap()
                .as_nanos()
        ));
        let ws = dir.to_string_lossy().to_string();
        let cfg_dir = dir.join("config");
        fs::create_dir_all(&cfg_dir).unwrap();

        // Seed minimal workspace config
        let ws_cfg = crate::downloader::WorkspaceConfig {
            workspace_path: ws.clone(),
            hardware_preset_id: "test".to_string(),
            comfy_port: 8188,
            llama_port: 8189,
            installed_components: Vec::new(),
            has_photo_stack: true,
            has_video_stack: true,
            is_installed: true,
            civitai_api_key: None,
            has_moody_v8: false,
            moody_model_filename: None,
            dev_qa_api_enabled: false,
            sage_attention_enabled: true,
            video_vae_int8_enabled: false,
            ui_language: None,
            llm_profile: Some("auto".to_string()),
            watermark: WatermarkConfig {
                enabled_by_default: true,
                text: "Main".to_string(),
                ..Default::default()
            },
            eula_accepted_version: None,
            created_at: "2026-12-30".to_string(),
            updated_at: "2026-12-30".to_string(),
        };
        crate::downloader::save_workspace_config(&ws_cfg).unwrap();

        // 1) Save preset #1 with logo
        let rendered1 = b"RENDERED_ONE";
        let logo1 = b"LOGO_ONE";
        fs::write(watermark_rendered_path(&ws), rendered1).unwrap();
        fs::write(watermark_logo_path(&ws), logo1).unwrap();
        let cfg1 = WatermarkConfig {
            enabled_by_default: true,
            mode: "combo".to_string(),
            text: "Main".to_string(),
            logo_path: Some(watermark_logo_path(&ws).to_string_lossy().to_string()),
            ..Default::default()
        };
        let p1 = save_watermark_preset(&ws, "Основная", None, &cfg1).unwrap();
        assert_eq!(p1.name, "Основная");

        // 2) Save preset #2 without logo
        let rendered2 = b"RENDERED_TWO";
        fs::write(watermark_rendered_path(&ws), rendered2).unwrap();
        let _ = fs::remove_file(watermark_logo_path(&ws));
        let cfg2 = WatermarkConfig {
            enabled_by_default: false,
            mode: "text".to_string(),
            text: "Holiday".to_string(),
            logo_path: None,
            ..Default::default()
        };
        let p2 = save_watermark_preset(&ws, "Новогодняя", None, &cfg2).unwrap();
        assert_eq!(list_watermark_presets(&ws).unwrap().len(), 2);

        // 3) Activate preset #1 and verify assets + enabled_by_default preserved
        let activated = activate_watermark_preset(&ws, &p1.id).unwrap();
        assert_eq!(activated.text, "Main");
        assert!(activated.enabled_by_default);
        assert_eq!(activated.active_preset_id.as_deref(), Some(p1.id.as_str()));
        assert_eq!(fs::read(watermark_rendered_path(&ws)).unwrap(), rendered1);
        assert_eq!(fs::read(watermark_logo_path(&ws)).unwrap(), logo1);

        // 4) Delete preset #2
        delete_watermark_preset(&ws, &p2.id).unwrap();
        let remaining = list_watermark_presets(&ws).unwrap();
        assert_eq!(remaining.len(), 1);
        assert_eq!(remaining[0].id, p1.id);

        let _ = fs::remove_dir_all(&dir);
    }

    #[test]
    fn test_apply_watermark_to_image_preserves_transparent_background() {
        let dir = std::env::temp_dir().join(format!(
            "xaxix_wm_alpha_{}",
            std::time::SystemTime::now()
                .duration_since(std::time::UNIX_EPOCH)
                .unwrap()
                .as_nanos()
        ));
        fs::create_dir_all(&dir).unwrap();
        let src_path = dir.join("subject.png");
        let wm_path = dir.join("wm.png");
        let out_path = dir.join("out.png");

        // Transparent canvas with opaque center square
        let mut base = RgbaImage::from_pixel(400, 300, Rgba([0, 0, 0, 0]));
        for y in 100..200 {
            for x in 150..250 {
                base.put_pixel(x, y, Rgba([40, 180, 220, 255]));
            }
        }
        base.save(&src_path).unwrap();

        let wm = RgbaImage::from_pixel(100, 40, Rgba([255, 163, 26, 255]));
        wm.save(&wm_path).unwrap();

        let cfg = WatermarkConfig {
            scale_pct: 12.0,
            opacity: 0.9,
            anchor: "bottom-right".to_string(),
            margin_pct: 3.0,
            ..Default::default()
        };
        apply_watermark_to_image(&src_path, &out_path, &wm_path, &cfg).unwrap();

        let res = image::open(&out_path).unwrap().to_rgba8();
        // Transparent background outside watermark stays alpha == 0
        assert_eq!(res.get_pixel(5, 5)[3], 0);
        // Opaque subject center stays intact
        assert_eq!(res.get_pixel(200, 150), &Rgba([40, 180, 220, 255]));
        // Bottom-right watermark area has visible alpha
        assert!(res.get_pixel(370, 275)[3] > 100);

        let _ = fs::remove_dir_all(&dir);
    }
}
