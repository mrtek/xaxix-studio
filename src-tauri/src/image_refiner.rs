use image::{imageops::FilterType, Rgba, RgbaImage};
use serde::Deserialize;
use std::collections::VecDeque;
use std::path::{Path, PathBuf};
use std::process::Command;

use crate::human_parser::{CachedParseMap, CLS_FACE, CLS_GLASSES, CLS_HAIR};

pub const MAX_REFINE_FACES: usize = 6;
pub const YUNET_MODEL_FILENAME: &str = "face_detection_yunet_2023mar.onnx";
pub const YUNET_MODEL_URL: &str =
    "https://huggingface.co/opencv/face_detection_yunet/resolve/main/face_detection_yunet_2023mar.onnx";
const YUNET_DETECT_SCRIPT: &str = include_str!("../../resources/scripts/yunet_detect.py");

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct FaceRegion {
    pub x: u32,
    pub y: u32,
    pub width: u32,
    pub height: u32,
    pub area: u64,
    /// Roll-invariant normalized head yaw from YuNet 5-point landmarks (`0.0` = frontal, `~0.85` = 3/4, `>=1.1` = profile).
    pub yaw_score: Option<f32>,
    /// Smoothstep blend multiplier `[0.40..1.0]` protecting profiles from frontal-eye hallucinations (`1.0` if YuNet absent).
    pub yaw_blend: f32,
}

#[derive(Debug, Clone, Deserialize)]
pub struct YunetFaceDetection {
    pub x: f32,
    pub y: f32,
    pub w: f32,
    pub h: f32,
    pub score: f32,
    /// 5 landmarks: [right_eye, left_eye, nose, right_mouth, left_mouth] in original image pixels.
    pub landmarks: [[f32; 2]; 5],
}

#[derive(Debug, Deserialize)]
struct YunetDetectOutput {
    ok: bool,
    #[serde(default)]
    faces: Vec<YunetFaceDetection>,
    #[serde(default)]
    error: Option<String>,
}

pub fn yunet_model_path(workspace_path: &str) -> PathBuf {
    Path::new(workspace_path)
        .join("models")
        .join("face_detection")
        .join(YUNET_MODEL_FILENAME)
}

/// Ensures the tiny 230 KB YuNet ONNX model exists locally; downloads once if missing.
/// Fails softly (returns Err) when offline so Detail Refiner gracefully falls back to FASHN-only.
pub async fn ensure_yunet_model_available(workspace_path: &str) -> Result<PathBuf, String> {
    let dst = yunet_model_path(workspace_path);
    if dst.is_file() && std::fs::metadata(&dst).map(|m| m.len() > 100_000).unwrap_or(false) {
        return Ok(dst);
    }
    if let Some(parent) = dst.parent() {
        let _ = std::fs::create_dir_all(parent);
    }
    let client = reqwest::Client::builder()
        .timeout(std::time::Duration::from_secs(20))
        .build()
        .map_err(|e| format!("YuNet HTTP client error: {e}"))?;
    let resp = client
        .get(YUNET_MODEL_URL)
        .send()
        .await
        .map_err(|e| format!("YuNet download request failed: {e}"))?;
    if !resp.status().is_success() {
        return Err(format!("YuNet download HTTP {}", resp.status()));
    }
    let bytes = resp
        .bytes()
        .await
        .map_err(|e| format!("YuNet download read failed: {e}"))?;
    if bytes.len() < 100_000 {
        return Err(format!("YuNet file too small ({} bytes)", bytes.len()));
    }
    let tmp = dst.with_extension("onnx.part");
    std::fs::write(&tmp, &bytes).map_err(|e| format!("YuNet write failed: {e}"))?;
    std::fs::rename(&tmp, &dst).map_err(|e| format!("YuNet rename failed: {e}"))?;
    Ok(dst)
}

/// Runs YuNet ONNX on CPU via ComfyUI's bundled `python_embeded` (zero VRAM, works on NVIDIA & AMD).
pub fn detect_yunet_faces(
    workspace_path: &str,
    image_path: &Path,
    model_path: &Path,
) -> Result<Vec<YunetFaceDetection>, String> {
    let ws = Path::new(workspace_path);
    let python_exe = ws.join("comfyui").join("python_embeded").join("python.exe");
    if !python_exe.is_file() {
        return Err("python_embeded/python.exe not found".to_string());
    }
    let scripts_dir = ws.join("scripts");
    let _ = std::fs::create_dir_all(&scripts_dir);
    let script_path = scripts_dir.join("yunet_detect.py");
    let needs_write = std::fs::read_to_string(&script_path)
        .map(|existing| existing != YUNET_DETECT_SCRIPT)
        .unwrap_or(true);
    if needs_write {
        std::fs::write(&script_path, YUNET_DETECT_SCRIPT)
            .map_err(|e| format!("Failed to write yunet_detect.py: {e}"))?;
    }

    let mut cmd = Command::new(&python_exe);
    cmd.arg("-s")
        .arg(&script_path)
        .arg(model_path)
        .arg(image_path)
        .arg("0.60");
    #[cfg(target_os = "windows")]
    {
        use std::os::windows::process::CommandExt;
        cmd.creation_flags(0x0800_0000); // CREATE_NO_WINDOW
    }

    let output = cmd
        .output()
        .map_err(|e| format!("Failed to spawn YuNet detector: {e}"))?;
    let stdout = String::from_utf8_lossy(&output.stdout);
    let parsed: YunetDetectOutput = serde_json::from_str(stdout.trim()).map_err(|e| {
        let stderr = String::from_utf8_lossy(&output.stderr);
        format!("YuNet JSON parse error: {e} (stderr: {})", stderr.trim())
    })?;
    if !parsed.ok {
        return Err(parsed
            .error
            .unwrap_or_else(|| "YuNet detection failed".to_string()));
    }
    Ok(parsed.faces)
}

/// Computes a roll-invariant normalized head yaw score from YuNet 5-point landmarks
/// `[right_eye, left_eye, nose, right_mouth, left_mouth]`.
/// - `0.00..0.25`: dead frontal
/// - `0.30..0.65`: mild 3/4
/// - `0.70..1.05`: strong 3/4 to near-profile
/// - `>1.05`: full side profile
pub fn estimate_head_yaw_from_landmarks(landmarks: [[f32; 2]; 5]) -> f32 {
    let re = landmarks[0];
    let le = landmarks[1];
    let nose = landmarks[2];

    let eye_dx = le[0] - re[0];
    let eye_dy = le[1] - re[1];
    let inter_eye = (eye_dx * eye_dx + eye_dy * eye_dy).sqrt();
    if inter_eye < 2.0 {
        return 1.2;
    }

    let ux = eye_dx / inter_eye;
    let uy = eye_dy / inter_eye;
    let eye_mid_x = 0.5 * (re[0] + le[0]);
    let eye_mid_y = 0.5 * (re[1] + le[1]);

    // Projection of nose displacement from eye midpoint along the eye-to-eye axis (invariant to roll)
    let nose_proj = ((nose[0] - eye_mid_x) * ux + (nose[1] - eye_mid_y) * uy).abs();
    (nose_proj / (inter_eye * 0.5)).clamp(0.0, 1.5)
}

/// Hermite smoothstep blend factor for head yaw:
/// - `yaw <= 0.55` -> `1.0` (full frontal / mild 3/4 refinement)
/// - `0.55 < yaw < 1.15` -> smooth transition from `1.0` down to `0.40`
/// - `yaw >= 1.15` -> `0.40` (gentle texture-only polish on profiles, no frontal eye hallucination)
pub fn compute_yaw_blend_factor(yaw: f32) -> f32 {
    let edge0 = 0.55_f32;
    let edge1 = 1.15_f32;
    if yaw <= edge0 {
        return 1.0;
    }
    if yaw >= edge1 {
        return 0.40;
    }
    let t = ((yaw - edge0) / (edge1 - edge0)).clamp(0.0, 1.0);
    let smooth = t * t * (3.0 - 2.0 * t);
    1.0 - smooth * (1.0 - 0.40)
}

fn rect_iou(a: (f32, f32, f32, f32), b: (f32, f32, f32, f32)) -> f32 {
    let ix1 = a.0.max(b.0);
    let iy1 = a.1.max(b.1);
    let ix2 = (a.0 + a.2).min(b.0 + b.2);
    let iy2 = (a.1 + a.3).min(b.1 + b.3);
    let iw = (ix2 - ix1).max(0.0);
    let ih = (iy2 - iy1).max(0.0);
    let inter = iw * ih;
    let union = a.2 * a.3 + b.2 * b.3 - inter;
    if union <= 0.0 {
        0.0
    } else {
        inter / union
    }
}

/// Enriches FASHN `FaceRegion`s with YuNet 5-point head-yaw scores and filters out back-of-head /
/// non-face false positives that YuNet did not confirm.
/// Returns `(kept_count, rejected_back_of_head_count)`.
pub fn enrich_faces_with_yunet(
    faces: &mut Vec<FaceRegion>,
    yunet_faces: &[YunetFaceDetection],
) -> (usize, usize) {
    let mut kept = Vec::with_capacity(faces.len());
    let mut rejected = 0usize;

    for mut face in faces.drain(..) {
        let fr = (
            face.x as f32,
            face.y as f32,
            face.width as f32,
            face.height as f32,
        );
        let fcx = fr.0 + fr.2 * 0.5;
        let fcy = fr.1 + fr.3 * 0.5;

        let best = yunet_faces
            .iter()
            .filter_map(|yf| {
                let yr = (yf.x, yf.y, yf.w, yf.h);
                let iou = rect_iou(fr, yr);
                let ycx = yf.x + yf.w * 0.5;
                let ycy = yf.y + yf.h * 0.5;
                let center_inside = (ycx >= fr.0 && ycx <= fr.0 + fr.2 && ycy >= fr.1 && ycy <= fr.1 + fr.3)
                    || (fcx >= yf.x && fcx <= yf.x + yf.w && fcy >= yf.y && fcy <= yf.y + yf.h);
                if iou >= 0.12 || center_inside {
                    Some((iou + if center_inside { 0.5 } else { 0.0 }, yf))
                } else {
                    None
                }
            })
            .max_by(|a, b| a.0.partial_cmp(&b.0).unwrap_or(std::cmp::Ordering::Equal));

        if let Some((_, yf)) = best {
            let yaw = estimate_head_yaw_from_landmarks(yf.landmarks);
            face.yaw_score = Some(yaw);
            face.yaw_blend = compute_yaw_blend_factor(yaw);
            kept.push(face);
        } else {
            // Back-of-head or skin/neck false positive not confirmed by YuNet
            rejected += 1;
        }
    }

    let kept_count = kept.len();
    *faces = kept;
    (kept_count, rejected)
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct CropRect {
    pub x: u32,
    pub y: u32,
    pub width: u32,
    pub height: u32,
}

/// Extracts up to `MAX_REFINE_FACES` distinct face bounding boxes in original image coordinates
/// using BFS connected components on `CLS_FACE | CLS_GLASSES` from a `CachedParseMap`.
/// Returns an empty list if no valid faces exist OR if a single face already fills >= 35% of the frame
/// (in which case a gentle full-frame detail pass is superior to cropping).
pub fn extract_face_regions_from_parse_map(map: &CachedParseMap) -> Vec<FaceRegion> {
    let mw = map.width as usize;
    let mh = map.height as usize;
    if mw < 16 || mh < 16 || map.class_map.len() != mw * mh {
        return Vec::new();
    }

    // Build binary face mask (face + glasses) and dilate by 2px so glasses don't split a face in two.
    let mut raw = vec![false; mw * mh];
    for (i, &cls) in map.class_map.iter().enumerate() {
        if cls == CLS_FACE || cls == CLS_GLASSES {
            raw[i] = true;
        }
    }
    let mut dilated = vec![false; mw * mh];
    for y in 0..mh {
        let y0 = y.saturating_sub(2);
        let y1 = (y + 2).min(mh - 1);
        for x in 0..mw {
            if !raw[y * mw + x] {
                continue;
            }
            let x0 = x.saturating_sub(2);
            let x1 = (x + 2).min(mw - 1);
            for yy in y0..=y1 {
                let row = yy * mw;
                for xx in x0..=x1 {
                    dilated[row + xx] = true;
                }
            }
        }
    }

    let map_area = (mw * mh) as u64;
    let min_area = 96u64.max((map_area * 45) / 100_000); // >= 0.045% of parse map

    let mut visited = vec![false; mw * mh];
    let mut queue: VecDeque<(usize, usize)> = VecDeque::new();
    let mut raw_components: Vec<(usize, usize, usize, usize, u64)> = Vec::new();

    for sy in 0..mh {
        for sx in 0..mw {
            let idx = sy * mw + sx;
            if !dilated[idx] || visited[idx] {
                continue;
            }
            visited[idx] = true;
            queue.clear();
            queue.push_back((sx, sy));

            let mut min_x = sx;
            let mut max_x = sx;
            let mut min_y = sy;
            let mut max_y = sy;
            let mut px_count = 0u64;

            while let Some((x, y)) = queue.pop_front() {
                if raw[y * mw + x] {
                    px_count += 1;
                }
                if x < min_x {
                    min_x = x;
                }
                if x > max_x {
                    max_x = x;
                }
                if y < min_y {
                    min_y = y;
                }
                if y > max_y {
                    max_y = y;
                }
                let dirs: [(isize, isize); 4] = [(-1, 0), (1, 0), (0, -1), (0, 1)];
                for (dx, dy) in dirs {
                    let nx = x as isize + dx;
                    let ny = y as isize + dy;
                    if nx >= 0 && ny >= 0 && (nx as usize) < mw && (ny as usize) < mh {
                        let nidx = (ny as usize) * mw + (nx as usize);
                        if dilated[nidx] && !visited[nidx] {
                            visited[nidx] = true;
                            queue.push_back((nx as usize, ny as usize));
                        }
                    }
                }
            }

            if px_count < min_area {
                continue;
            }
            let bw = (max_x - min_x + 1) as f64;
            let bh = (max_y - min_y + 1) as f64;
            let aspect = bw / bh.max(1.0);
            if !(0.35..=2.4).contains(&aspect) {
                continue;
            }
            raw_components.push((min_x, min_y, max_x, max_y, px_count));
        }
    }

    if raw_components.is_empty() {
        return Vec::new();
    }

    // Scale bboxes from parse map dimensions to original image dimensions
    let sx = (map.orig_width.max(1) as f64) / (mw as f64);
    let sy = (map.orig_height.max(1) as f64) / (mh as f64);
    let orig_w = map.orig_width.max(1);
    let orig_h = map.orig_height.max(1);
    let orig_area = (orig_w as u64) * (orig_h as u64);

    let mut faces: Vec<FaceRegion> = raw_components
        .into_iter()
        .map(|(x0, y0, x1, y1, _)| {
            let ox0 = ((x0 as f64) * sx).floor().clamp(0.0, (orig_w - 1) as f64) as u32;
            let oy0 = ((y0 as f64) * sy).floor().clamp(0.0, (orig_h - 1) as f64) as u32;
            let ox1 = (((x1 + 1) as f64) * sx).ceil().clamp((ox0 + 1) as f64, orig_w as f64) as u32;
            let oy1 = (((y1 + 1) as f64) * sy).ceil().clamp((oy0 + 1) as f64, orig_h as f64) as u32;
            let fw = ox1.saturating_sub(ox0).max(1);
            let fh = oy1.saturating_sub(oy0).max(1);
            FaceRegion {
                x: ox0,
                y: oy0,
                width: fw,
                height: fh,
                area: (fw as u64) * (fh as u64),
                yaw_score: None,
                yaw_blend: 1.0,
            }
        })
        .collect();

    faces.sort_by(|a, b| b.area.cmp(&a.area));

    // Suppress false-positive fragments (neck/ear/hair skin patches) whose center lies inside
    // or immediately adjacent to an already accepted larger face's head region.
    let mut deduped: Vec<FaceRegion> = Vec::with_capacity(faces.len());
    for cand in faces {
        let cx = cand.x as f64 + cand.width as f64 * 0.5;
        let cy = cand.y as f64 + cand.height as f64 * 0.5;
        let is_fragment_of_existing = deduped.iter().any(|kept| {
            let kx = kept.x as f64 + kept.width as f64 * 0.5;
            let ky = kept.y as f64 + kept.height as f64 * 0.5;
            let k_rad = kept.width.max(kept.height) as f64 * 0.95;
            let dx = cx - kx;
            let dy = cy - ky;
            (dx * dx + dy * dy).sqrt() < k_rad && cand.area * 3 < kept.area * 2
        });
        if !is_fragment_of_existing {
            deduped.push(cand);
        }
    }
    deduped.truncate(MAX_REFINE_FACES);
    let faces = deduped;

    // If there is only one face and it already occupies >= 35% of the frame, skip cropping
    // and let the caller run a gentle full-frame detail pass instead.
    if faces.len() == 1 && faces[0].area * 100 >= orig_area * 35 {
        return Vec::new();
    }

    faces
}

/// Computes a square-ish context crop (1.8x, or 2.0x for small faces < 96px) clamped to image bounds.
pub fn compute_crop_rect(face: &FaceRegion, orig_w: u32, orig_h: u32) -> CropRect {
    let max_side = face.width.max(face.height) as f64;
    let expand = if max_side < 96.0 { 2.0 } else { 1.8 };
    let target_side = (max_side * expand).round().max(128.0);

    let crop_w = (target_side as u32).min(orig_w);
    let crop_h = (target_side as u32).min(orig_h);

    let cx = (face.x as f64) + (face.width as f64) * 0.5;
    let cy = (face.y as f64) + (face.height as f64) * 0.5;

    let mut x = (cx - (crop_w as f64) * 0.5).round() as i64;
    let mut y = (cy - (crop_h as f64) * 0.5).round() as i64;
    let max_x = (orig_w as i64) - (crop_w as i64);
    let max_y = (orig_h as i64) - (crop_h as i64);
    x = x.clamp(0, max_x.max(0));
    y = y.clamp(0, max_y.max(0));

    CropRect {
        x: x as u32,
        y: y as u32,
        width: crop_w.max(1),
        height: crop_h.max(1),
    }
}

/// Computes target ComfyUI render dimensions for a single face crop (768px on <=10GB VRAM, 1024px on 12+GB).
pub fn compute_refine_crop_dims(crop_w: u32, crop_h: u32, vram_gb: f64, align: u32) -> (u32, u32) {
    let target_long = if vram_gb >= 11.5 { 1024.0 } else { 768.0 };
    let cw = crop_w.max(64) as f64;
    let ch = crop_h.max(64) as f64;
    let scale = target_long / cw.max(ch);
    let align_f = align.max(32) as f64;
    let rw = (((cw * scale) / align_f).round() * align_f).clamp(512.0, target_long) as u32;
    let rh = (((ch * scale) / align_f).round() * align_f).clamp(512.0, target_long) as u32;
    (rw, rh)
}

/// Computes safe working dimensions for the full-frame fallback detail pass (preserves aspect, never upscales above source).
pub fn compute_full_frame_refine_dims(orig_w: u32, orig_h: u32, vram_gb: f64, align: u32) -> (u32, u32) {
    let max_long = if vram_gb >= 15.0 { 2048.0 } else { 1536.0 };
    let w = orig_w.max(256) as f64;
    let h = orig_h.max(256) as f64;
    let scale = (max_long / w.max(h)).min(1.0);
    let align_f = align.max(32) as f64;
    let rw = (((w * scale) / align_f).round() * align_f).clamp(512.0, max_long) as u32;
    let rh = (((h * scale) / align_f).round() * align_f).clamp(512.0, max_long) as u32;
    (rw, rh)
}

/// Matches the color/luminance statistics of `refined_crop` to `orig_crop` along the outer 10% border ring
/// using a gentle Reinhard transfer (strength 0.75, std_ratio clamped to 0.85..1.15) to prevent VAE tonal shift.
pub fn match_crop_color_border(orig_crop: &RgbaImage, refined_crop: &mut RgbaImage) {
    let (w, h) = orig_crop.dimensions();
    if refined_crop.dimensions() != (w, h) || w < 16 || h < 16 {
        return;
    }
    let bw = ((w as f32) * 0.10).round().max(2.0) as u32;
    let bh = ((h as f32) * 0.10).round().max(2.0) as u32;

    let mut orig_sum = [0.0f64; 3];
    let mut ref_sum = [0.0f64; 3];
    let mut orig_sq = [0.0f64; 3];
    let mut ref_sq = [0.0f64; 3];
    let mut count = 0u64;

    for y in 0..h {
        let on_y_border = y < bh || y >= h.saturating_sub(bh);
        for x in 0..w {
            if !on_y_border && x >= bw && x < w.saturating_sub(bw) {
                continue;
            }
            let op = orig_crop.get_pixel(x, y).0;
            let rp = refined_crop.get_pixel(x, y).0;
            for c in 0..3 {
                let ov = op[c] as f64;
                let rv = rp[c] as f64;
                orig_sum[c] += ov;
                ref_sum[c] += rv;
                orig_sq[c] += ov * ov;
                ref_sq[c] += rv * rv;
            }
            count += 1;
        }
    }

    if count < 16 {
        return;
    }
    let n = count as f64;
    let mut orig_mean = [0.0f64; 3];
    let mut ref_mean = [0.0f64; 3];
    let mut ratio = [1.0f64; 3];
    for c in 0..3 {
        orig_mean[c] = orig_sum[c] / n;
        ref_mean[c] = ref_sum[c] / n;
        let o_var = (orig_sq[c] / n - orig_mean[c] * orig_mean[c]).max(1.0);
        let r_var = (ref_sq[c] / n - ref_mean[c] * ref_mean[c]).max(1.0);
        ratio[c] = (o_var.sqrt() / r_var.sqrt()).clamp(0.85, 1.15);
    }

    let strength = 0.75_f64;
    for p in refined_crop.pixels_mut() {
        for c in 0..3 {
            let rv = p.0[c] as f64;
            let matched = (rv - ref_mean[c]) * ratio[c] + orig_mean[c];
            let blended = rv * (1.0 - strength) + matched * strength;
            p.0[c] = blended.round().clamp(0.0, 255.0) as u8;
        }
    }
}

/// Full-frame gentle Reinhard color match used by Adonis photo restoration when
/// "Сохранить цвета оригинала" is enabled. Matches global mean & std (clamped 0.85..1.15)
/// from `orig` onto `restored` with `strength` (default 0.70) to eliminate subtle VAE color drift.
pub fn match_full_frame_color_reinhard(
    orig: &RgbaImage,
    restored: &mut RgbaImage,
    strength: f64,
) {
    let (ow, oh) = orig.dimensions();
    let (rw, rh) = restored.dimensions();
    if ow < 8 || oh < 8 || rw < 8 || rh < 8 || strength <= 0.001 {
        return;
    }
    let s = strength.clamp(0.0, 1.0);

    // Sample up to ~256x256 evenly across both images for instant O(1) color stats (<3 ms)
    let o_step_x = (ow / 256).max(1);
    let o_step_y = (oh / 256).max(1);
    let mut o_sum = [0.0f64; 3];
    let mut o_sq = [0.0f64; 3];
    let mut o_cnt = 0u64;
    for y in (0..oh).step_by(o_step_y as usize) {
        for x in (0..ow).step_by(o_step_x as usize) {
            let px = orig.get_pixel(x, y).0;
            for c in 0..3 {
                let v = px[c] as f64;
                o_sum[c] += v;
                o_sq[c] += v * v;
            }
            o_cnt += 1;
        }
    }

    let r_step_x = (rw / 256).max(1);
    let r_step_y = (rh / 256).max(1);
    let mut r_sum = [0.0f64; 3];
    let mut r_sq = [0.0f64; 3];
    let mut r_cnt = 0u64;
    for y in (0..rh).step_by(r_step_y as usize) {
        for x in (0..rw).step_by(r_step_x as usize) {
            let px = restored.get_pixel(x, y).0;
            for c in 0..3 {
                let v = px[c] as f64;
                r_sum[c] += v;
                r_sq[c] += v * v;
            }
            r_cnt += 1;
        }
    }
    if o_cnt < 16 || r_cnt < 16 {
        return;
    }

    let on = o_cnt as f64;
    let rn = r_cnt as f64;
    let mut o_mean = [0.0f64; 3];
    let mut r_mean = [0.0f64; 3];
    let mut ratio = [1.0f64; 3];
    for c in 0..3 {
        o_mean[c] = o_sum[c] / on;
        r_mean[c] = r_sum[c] / rn;
        let o_var = (o_sq[c] / on - o_mean[c] * o_mean[c]).max(1.0);
        let r_var = (r_sq[c] / rn - r_mean[c] * r_mean[c]).max(1.0);
        ratio[c] = (o_var.sqrt() / r_var.sqrt()).clamp(0.85, 1.15);
    }

    for p in restored.pixels_mut() {
        for c in 0..3 {
            let rv = p.0[c] as f64;
            let matched = (rv - r_mean[c]) * ratio[c] + o_mean[c];
            let blended = rv * (1.0 - s) + matched * s;
            p.0[c] = blended.round().clamp(0.0, 255.0) as u8;
        }
    }
}

/// Harmonic Laplacian membrane color harmonization (`membrane()` technique):
/// computes per-channel color delta `orig - refined` along the outer boundary (`mask <= 0.05`)
/// and smoothly diffuses that delta across the interior on a coarse 64×64 grid (Gauss-Seidel, 48 iters),
/// then applies the upsampled smooth delta (clamped ±28) to `refined_crop`.
/// Preserves 100% of high-frequency facial detail while seamlessly matching directional lighting
/// across left/right/top/bottom boundaries.
pub fn harmonize_crop_membrane(
    orig_crop: &RgbaImage,
    refined_crop: &mut RgbaImage,
    mask: &[f32],
) {
    let (w, h) = orig_crop.dimensions();
    if refined_crop.dimensions() != (w, h)
        || w < 16
        || h < 16
        || mask.len() != (w as usize) * (h as usize)
    {
        return;
    }

    let gw = (w as usize).min(64).max(8);
    let gh = (h as usize).min(64).max(8);
    let n = gw * gh;

    let mut fixed = vec![false; n];
    let mut delta = vec![[0.0f32; 3]; n];

    for gy in 0..gh {
        let sy = ((gy as f32 + 0.5) * (h as f32) / (gh as f32)).floor() as usize;
        let sy = sy.min(h as usize - 1);
        for gx in 0..gw {
            let sx = ((gx as f32 + 0.5) * (w as f32) / (gw as f32)).floor() as usize;
            let sx = sx.min(w as usize - 1);
            let m = mask[sy * (w as usize) + sx];
            let idx = gy * gw + gx;
            if m <= 0.05 || gx == 0 || gy == 0 || gx + 1 == gw || gy + 1 == gh {
                fixed[idx] = true;
                let op = orig_crop.get_pixel(sx as u32, sy as u32).0;
                let rp = refined_crop.get_pixel(sx as u32, sy as u32).0;
                delta[idx] = [
                    (op[0] as f32 - rp[0] as f32).clamp(-36.0, 36.0),
                    (op[1] as f32 - rp[1] as f32).clamp(-36.0, 36.0),
                    (op[2] as f32 - rp[2] as f32).clamp(-36.0, 36.0),
                ];
            }
        }
    }

    // Gauss-Seidel harmonic relaxation (48 iterations on <=64x64 takes <1.5 ms)
    for _ in 0..48 {
        for gy in 1..(gh - 1) {
            let row = gy * gw;
            for gx in 1..(gw - 1) {
                let idx = row + gx;
                if fixed[idx] {
                    continue;
                }
                let u = delta[idx - gw];
                let d = delta[idx + gw];
                let l = delta[idx - 1];
                let r = delta[idx + 1];
                delta[idx] = [
                    0.25 * (u[0] + d[0] + l[0] + r[0]),
                    0.25 * (u[1] + d[1] + l[1] + r[1]),
                    0.25 * (u[2] + d[2] + l[2] + r[2]),
                ];
            }
        }
    }

    // Bilinearly sample smooth correction field back to full crop resolution
    let strength = 0.65_f32;
    let sx_scale = (gw - 1) as f32 / (w - 1).max(1) as f32;
    let sy_scale = (gh - 1) as f32 / (h - 1).max(1) as f32;
    for y in 0..h {
        let fy = y as f32 * sy_scale;
        let y0 = (fy.floor() as usize).min(gh - 1);
        let y1 = (y0 + 1).min(gh - 1);
        let ty = fy - y0 as f32;
        for x in 0..w {
            let fx = x as f32 * sx_scale;
            let x0 = (fx.floor() as usize).min(gw - 1);
            let x1 = (x0 + 1).min(gw - 1);
            let tx = fx - x0 as f32;

            let d00 = delta[y0 * gw + x0];
            let d10 = delta[y0 * gw + x1];
            let d01 = delta[y1 * gw + x0];
            let d11 = delta[y1 * gw + x1];

            let px = refined_crop.get_pixel_mut(x, y);
            for c in 0..3 {
                let top = d00[c] * (1.0 - tx) + d10[c] * tx;
                let bot = d01[c] * (1.0 - tx) + d11[c] * tx;
                let corr = (top * (1.0 - ty) + bot * ty).clamp(-28.0, 28.0) * strength;
                px.0[c] = (px.0[c] as f32 + corr).round().clamp(0.0, 255.0) as u8;
            }
        }
    }
}

/// Builds a seamless `[0.0..1.0]` blending mask for `crop_rect` that is guaranteed to be `0.0`
/// along all 4 outer borders. Uses a smooth elliptical cosine falloff modulated by the semantic
/// face+glasses+hair region from `parse_map` when available.
pub fn build_stitch_mask(crop_rect: &CropRect, parse_map: Option<&CachedParseMap>) -> Vec<f32> {
    let w = crop_rect.width as usize;
    let h = crop_rect.height as usize;
    let mut mask = vec![0.0f32; w * h];
    if w == 0 || h == 0 {
        return mask;
    }

    let cx = (w as f32 - 1.0) * 0.5;
    let cy = (h as f32 - 1.0) * 0.5;
    let rx = (w as f32 * 0.5).max(1.0);
    let ry = (h as f32 * 0.5).max(1.0);

    // 1. Base elliptical cosine falloff (1.0 inside inner 58% radius, smoothly drops to 0.0 at 96% radius)
    for y in 0..h {
        let dy = (y as f32 - cy) / ry;
        let row = y * w;
        for x in 0..w {
            if x == 0 || y == 0 || x + 1 == w || y + 1 == h {
                mask[row + x] = 0.0;
                continue;
            }
            let dx = (x as f32 - cx) / rx;
            let r = (dx * dx + dy * dy).sqrt();
            let alpha = if r <= 0.58 {
                1.0
            } else if r >= 0.96 {
                0.0
            } else {
                let t = (r - 0.58) / (0.96 - 0.58);
                0.5 * (1.0 + (std::f32::consts::PI * t).cos())
            };
            mask[row + x] = alpha;
        }
    }

    // 2. If semantic parse map is available, keep the mask focused around face/glasses/hair
    //    (broadly dilated + feathered so neck/ears/hairline blend naturally without altering distant background).
    if let Some(pm) = parse_map {
        let mw = pm.width as usize;
        let mh = pm.height as usize;
        if mw > 0 && mh > 0 && pm.class_map.len() == mw * mh && pm.orig_width > 0 && pm.orig_height > 0 {
            let mut sem = vec![0.0f32; w * h];
            let mut sem_hits = 0usize;
            let scale_x = (mw as f32) / (pm.orig_width as f32);
            let scale_y = (mh as f32) / (pm.orig_height as f32);
            for y in 0..h {
                let py = (((crop_rect.y as f32 + y as f32) * scale_y).floor() as usize).min(mh - 1);
                let row = y * w;
                let pm_row = py * mw;
                for x in 0..w {
                    let px = (((crop_rect.x as f32 + x as f32) * scale_x).floor() as usize).min(mw - 1);
                    let cls = pm.class_map[pm_row + px];
                    if cls == CLS_FACE || cls == CLS_GLASSES || cls == CLS_HAIR {
                        sem[row + x] = 1.0;
                        sem_hits += 1;
                    }
                }
            }
            if sem_hits > (w * h) / 200 {
                // Fast separable box blur twice (~4.5% radius) to keep blending tight to face/hairline
                // without leaking into surrounding background.
                let rad = ((w.min(h) as f32) * 0.045).round().clamp(2.0, 28.0) as usize;
                let blurred = separable_box_blur(&sem, w, h, rad);
                let blurred2 = separable_box_blur(&blurred, w, h, rad);
                for i in 0..(w * h) {
                    let s = (blurred2[i] * 2.0).clamp(0.0, 1.0);
                    mask[i] *= s;
                }
            }
        }
    }

    mask
}

fn separable_box_blur(src: &[f32], w: usize, h: usize, radius: usize) -> Vec<f32> {
    if radius == 0 || w == 0 || h == 0 {
        return src.to_vec();
    }
    let mut tmp = vec![0.0f32; w * h];
    let mut dst = vec![0.0f32; w * h];

    // Horizontal pass with running sum
    for y in 0..h {
        let row = y * w;
        let mut sum = 0.0f32;
        let mut cnt = 0usize;
        for x in 0..=radius.min(w - 1) {
            sum += src[row + x];
            cnt += 1;
        }
        for x in 0..w {
            tmp[row + x] = sum / (cnt.max(1) as f32);
            let add_x = x + radius + 1;
            if add_x < w {
                sum += src[row + add_x];
                cnt += 1;
            }
            if x >= radius {
                sum -= src[row + x - radius];
                cnt -= 1;
            }
        }
    }

    // Vertical pass with running sum
    for x in 0..w {
        let mut sum = 0.0f32;
        let mut cnt = 0usize;
        for y in 0..=radius.min(h - 1) {
            sum += tmp[y * w + x];
            cnt += 1;
        }
        for y in 0..h {
            dst[y * w + x] = sum / (cnt.max(1) as f32);
            let add_y = y + radius + 1;
            if add_y < h {
                sum += tmp[add_y * w + x];
                cnt += 1;
            }
            if y >= radius {
                sum -= tmp[(y - radius) * w + x];
                cnt -= 1;
            }
        }
    }

    dst
}

/// Resizes `refined_img` back to `(crop_rect.width, crop_rect.height)`, applies border color matching,
/// and blends it seamlessly into `canvas` using `build_stitch_mask`, keeping canvas resolution 1:1.
pub fn stitch_refined_crop(
    canvas: &mut RgbaImage,
    crop_rect: &CropRect,
    refined_img: &RgbaImage,
    parse_map: Option<&CachedParseMap>,
) {
    stitch_refined_crop_with_blend(canvas, crop_rect, refined_img, parse_map, 1.0);
}

/// Same as `stitch_refined_crop`, with an additional `yaw_blend` multiplier (`[0.40..1.0]`)
/// from YuNet 5-point head-yaw smoothstep so strong 3/4 and profile views receive gentler blending.
pub fn stitch_refined_crop_with_blend(
    canvas: &mut RgbaImage,
    crop_rect: &CropRect,
    refined_img: &RgbaImage,
    parse_map: Option<&CachedParseMap>,
    yaw_blend: f32,
) {
    let cw = crop_rect.width;
    let ch = crop_rect.height;
    if cw == 0 || ch == 0 {
        return;
    }

    let orig_crop = image::imageops::crop_imm(canvas, crop_rect.x, crop_rect.y, cw, ch).to_image();
    let mut resized_refined = if refined_img.dimensions() != (cw, ch) {
        image::imageops::resize(refined_img, cw, ch, FilterType::Lanczos3)
    } else {
        refined_img.clone()
    };

    match_crop_color_border(&orig_crop, &mut resized_refined);
    let mask = build_stitch_mask(crop_rect, parse_map);
    harmonize_crop_membrane(&orig_crop, &mut resized_refined, &mask);

    // Smooth size-based fade: tiny background faces (<56px) get gentler blend so micro-artifacts never pop
    let min_side = cw.min(ch) as f32;
    let size_fade = ((min_side - 36.0) / 48.0).clamp(0.45, 1.0);
    let total_fade = size_fade * yaw_blend.clamp(0.0, 1.0);

    let cw_usize = cw as usize;
    for dy in 0..ch {
        let row = (dy as usize) * cw_usize;
        for dx in 0..cw {
            let a = mask[row + dx as usize] * total_fade;
            if a <= 0.001 {
                continue;
            }
            let dst_px = canvas.get_pixel(crop_rect.x + dx, crop_rect.y + dy).0;
            let src_px = resized_refined.get_pixel(dx, dy).0;
            let inv = 1.0 - a;
            let out = Rgba([
                (dst_px[0] as f32 * inv + src_px[0] as f32 * a).round().clamp(0.0, 255.0) as u8,
                (dst_px[1] as f32 * inv + src_px[1] as f32 * a).round().clamp(0.0, 255.0) as u8,
                (dst_px[2] as f32 * inv + src_px[2] as f32 * a).round().clamp(0.0, 255.0) as u8,
                dst_px[3],
            ]);
            canvas.put_pixel(crop_rect.x + dx, crop_rect.y + dy, out);
        }
    }
}

pub fn build_face_refine_prompt(_source_prompt_en: Option<&str>) -> String {
    // NEVER append the scene-wide prompt here (words like "wide shot" / "five women" cause zoom-out),
    // and intentionally avoid forcing "eyes" / "iris" / "facing camera" so profiles and closed eyelids
    // stay completely faithful (`app/faces.py` technique).
    "Enhance and sharpen the fine photographic details of this exact portrait crop in place, pixel-for-pixel. \
Do NOT zoom out, do NOT change framing, do NOT shift head position, pose, gaze, or scale, and do NOT add any people or objects. \
Keep the exact same person, silhouette, facial angle, expression, hairstyle, lighting, color tone, and background completely unchanged. \
Only restore natural photographic clarity, authentic skin texture with subtle pores, fine natural hair strands, and crisp lifelike facial detail where already visible.".to_string()
}

pub fn build_full_frame_refine_prompt(source_prompt_en: Option<&str>) -> String {
    let base = "Subtle high-resolution photographic detail refinement. Keep the exact composition, subjects, colors, and lighting completely unchanged while sharpening fine natural textures, surfaces, micro-details, and crisp optical clarity.";
    match source_prompt_en.map(str::trim).filter(|s| !s.is_empty()) {
        Some(orig) => {
            let snippet: String = orig.chars().take(240).collect();
            format!("{base} Scene: {snippet}")
        }
        None => base.to_string(),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn make_synthetic_parse_map(w: u32, h: u32, orig_w: u32, orig_h: u32, rects: &[(u32, u32, u32, u32, u8)]) -> CachedParseMap {
        let mut class_map = vec![0u8; (w * h) as usize];
        for &(rx, ry, rw, rh, cls) in rects {
            for y in ry..(ry + rh).min(h) {
                for x in rx..(rx + rw).min(w) {
                    class_map[(y * w + x) as usize] = cls;
                }
            }
        }
        CachedParseMap {
            image_hash: "test".to_string(),
            width: w,
            height: h,
            orig_width: orig_w,
            orig_height: orig_h,
            class_map,
            class_counts: vec![0; 18],
            class_bboxes: vec![None; 18],
            has_human: true,
            estimated_person_count: rects.len(),
        }
    }

    #[test]
    fn test_extract_single_and_multiple_faces_with_noise_filter() {
        // Two valid faces + one tiny noise speck (5x5 = 25px < min_area)
        let map = make_synthetic_parse_map(
            200,
            200,
            1000,
            1000,
            &[
                (20, 20, 30, 36, CLS_FACE),  // Face 1 (smaller)
                (110, 30, 40, 48, CLS_FACE), // Face 2 (larger)
                (5, 180, 5, 5, CLS_FACE),    // Tiny noise speck -> filtered out
            ],
        );
        let faces = extract_face_regions_from_parse_map(&map);
        assert_eq!(faces.len(), 2);
        // Sorted by area descending: Face 2 first (2px dilation expands bbox by 2*5=10px in orig coords)
        assert!(faces[0].area > faces[1].area);
        assert_eq!(faces[0].x, 540);
        assert_eq!(faces[1].x, 90);

        // Single huge close-up face (>= 35% of frame) -> returns empty to trigger full-frame fallback
        let closeup = make_synthetic_parse_map(200, 200, 1000, 1000, &[(30, 20, 130, 140, CLS_FACE)]);
        assert!(extract_face_regions_from_parse_map(&closeup).is_empty());
    }

    #[test]
    fn test_compute_crop_rect_clamps_to_image_bounds() {
        let corner_face = FaceRegion {
            x: 5,
            y: 5,
            width: 60,
            height: 70,
            area: 4200,
            yaw_score: None,
            yaw_blend: 1.0,
        };
        let crop = compute_crop_rect(&corner_face, 800, 600);
        assert_eq!(crop.x, 0);
        assert_eq!(crop.y, 0);
        assert!(crop.x + crop.width <= 800);
        assert!(crop.y + crop.height <= 600);
        assert!(crop.width >= 128);
    }

    #[test]
    fn test_stitch_refined_crop_preserves_1to1_size_zero_border_alpha_and_color_match() {
        let mut canvas = RgbaImage::from_pixel(400, 400, Rgba([100, 120, 140, 255]));
        let crop_rect = CropRect {
            x: 100,
            y: 100,
            width: 200,
            height: 200,
        };
        // Simulated refined crop with slight brightness shift (+40) and bright center feature
        let mut refined = RgbaImage::from_pixel(512, 512, Rgba([140, 160, 180, 255]));
        for y in 180..330 {
            for x in 180..330 {
                refined.put_pixel(x, y, Rgba([220, 190, 170, 255]));
            }
        }

        let mask = build_stitch_mask(&crop_rect, None);
        assert_eq!(mask[0], 0.0, "top-left border alpha must be 0.0");
        assert_eq!(mask[199], 0.0, "top-right border alpha must be 0.0");
        assert!(mask[100 * 200 + 100] > 0.99, "center alpha must be ~1.0");

        stitch_refined_crop(&mut canvas, &crop_rect, &refined, None);
        assert_eq!(canvas.dimensions(), (400, 400));
        // Border pixel outside/on edge of crop must remain untouched
        assert_eq!(canvas.get_pixel(100, 100).0, [100, 120, 140, 255]);
        // Center pixel must incorporate refined detail
        assert!(canvas.get_pixel(200, 200).0[0] > 140);
    }

    #[test]
    fn test_yunet_head_yaw_roll_invariance_smoothstep_and_back_of_head_filter() {
        // 1. Dead frontal face: nose dead-center between eyes
        let frontal = [
            [100.0, 100.0],
            [200.0, 100.0],
            [150.0, 140.0],
            [120.0, 180.0],
            [180.0, 180.0],
        ];
        let yaw_frontal = estimate_head_yaw_from_landmarks(frontal);
        assert!(yaw_frontal < 0.05, "frontal yaw={yaw_frontal}");
        assert_eq!(compute_yaw_blend_factor(yaw_frontal), 1.0);

        // 2. Roll-rotated frontal face (tilted 30 deg): yaw must still be ~0.0
        let angle = 30.0_f32.to_radians();
        let (s, c) = angle.sin_cos();
        let rotate = |[x, y]: [f32; 2]| -> [f32; 2] {
            let dx = x - 150.0;
            let dy = y - 140.0;
            [150.0 + dx * c - dy * s, 140.0 + dx * s + dy * c]
        };
        let rolled_frontal = [
            rotate(frontal[0]),
            rotate(frontal[1]),
            rotate(frontal[2]),
            rotate(frontal[3]),
            rotate(frontal[4]),
        ];
        let yaw_rolled = estimate_head_yaw_from_landmarks(rolled_frontal);
        assert!(yaw_rolled < 0.05, "rolled frontal yaw={yaw_rolled}");

        // 3. Strong 3/4 profile (real landmarks from test photo: girl facing left)
        let three_quarter = [
            [1090.18, 647.26],
            [1215.44, 650.73],
            [1099.41, 739.27],
            [1103.61, 825.92],
            [1210.54, 825.87],
        ];
        let yaw_34 = estimate_head_yaw_from_landmarks(three_quarter);
        assert!(yaw_34 > 0.75 && yaw_34 < 0.95, "3/4 yaw={yaw_34}");
        let blend_34 = compute_yaw_blend_factor(yaw_34);
        assert!(blend_34 > 0.50 && blend_34 < 0.85, "3/4 blend={blend_34}");

        // 4. Full profile -> floor at 0.40
        assert!((compute_yaw_blend_factor(1.25) - 0.40).abs() < 1e-5);

        // 5. Enrich FASHN faces with YuNet: keeps frontal & 3/4, rejects unconfirmed back-of-head
        let mut fashn_faces = vec![
            FaceRegion {
                x: 80,
                y: 80,
                width: 140,
                height: 160,
                area: 140 * 160,
                yaw_score: None,
                yaw_blend: 1.0,
            },
            FaceRegion {
                x: 500,
                y: 100,
                width: 130,
                height: 150,
                area: 130 * 150,
                yaw_score: None,
                yaw_blend: 1.0,
            },
        ];
        let yunet = vec![YunetFaceDetection {
            x: 85.0,
            y: 85.0,
            w: 130.0,
            h: 150.0,
            score: 0.94,
            landmarks: frontal,
        }];
        let (kept, rejected) = enrich_faces_with_yunet(&mut fashn_faces, &yunet);
        assert_eq!(kept, 1);
        assert_eq!(rejected, 1);
        assert_eq!(fashn_faces.len(), 1);
        assert!(fashn_faces[0].yaw_score.unwrap() < 0.05);
        assert_eq!(fashn_faces[0].yaw_blend, 1.0);
    }
}
