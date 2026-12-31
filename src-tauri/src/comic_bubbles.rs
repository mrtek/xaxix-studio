use image::{imageops::FilterType, DynamicImage, GenericImageView, Rgba, RgbaImage};
use serde::{Deserialize, Serialize};
use std::collections::VecDeque;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum BubbleTextMode {
    /// Keep original speech/thought bubbles and text boxes pixel-exact from source image
    Preserve,
    /// Keep bubble outlines from source, fill interior cleanly with bubble background color (remove text inside bubbles)
    ClearBubbles,
    /// Same bubble interior clearing as ClearBubbles (combined with VLM prompt removing all outside text/SFX/watermarks)
    RemoveAllText,
    /// Remove all speech bubbles, text, and protruding gutter fragments on multi-panel pages
    RemoveAllAndBubbles,
    /// Disabled — do not touch generated image
    Off,
}

impl BubbleTextMode {
    pub fn from_opt_str(s: Option<&str>) -> Self {
        match s.map(str::trim).map(str::to_ascii_lowercase).as_deref() {
            Some("preserve") => Self::Preserve,
            Some("clear_bubbles") => Self::ClearBubbles,
            Some("remove_all_text") => Self::RemoveAllText,
            Some("remove_all_and_bubbles") => Self::RemoveAllAndBubbles,
            _ => Self::Off,
        }
    }
}

struct DetectedBubble {
    min_x: u32,
    min_y: u32,
    max_x: u32,
    max_y: u32,
    /// Local mask (`(max_x - min_x + 1) * (max_y - min_y + 1)`): true = inside filled bubble (light bg + interior text holes)
    filled_mask: Vec<bool>,
    /// Median light background color of this bubble (typically white or light cream)
    fill_color: [u8; 3],
    is_text_bubble: bool,
}

#[inline]
fn rgb_luma(r: u8, g: u8, b: u8) -> u8 {
    ((77u32 * r as u32 + 150u32 * g as u32 + 29u32 * b as u32) >> 8) as u8
}

#[inline]
fn is_light_bubble_bg(p: &Rgba<u8>) -> bool {
    let [r, g, b, _] = p.0;
    let luma = rgb_luma(r, g, b);
    let max_c = r.max(g).max(b);
    let min_c = r.min(g).min(b);
    luma >= 205 && (max_c - min_c) <= 55
}

#[inline]
fn is_dark_ink(p: &Rgba<u8>) -> bool {
    let [r, g, b, _] = p.0;
    rgb_luma(r, g, b) <= 120
}

fn analyze_interior_glyphs(
    src: &RgbaImage,
    min_x: u32,
    min_y: u32,
    bw: usize,
    bh: usize,
    filled_mask: &[bool],
    is_comp: &[bool],
    pw: usize,
) -> (usize, usize) {
    let local_len = bw * bh;
    let mut ink_map = vec![false; local_len];
    for ly in 0..bh {
        for lx in 0..bw {
            let lidx = ly * bw + lx;
            if filled_mask[lidx] && !is_comp[(ly + 1) * pw + (lx + 1)] {
                let gx = min_x + lx as u32;
                let gy = min_y + ly as u32;
                if is_dark_ink(src.get_pixel(gx, gy)) {
                    ink_map[lidx] = true;
                }
            }
        }
    }

    let mut visited = vec![false; local_len];
    let mut q: VecDeque<(usize, usize)> = VecDeque::new();
    let max_cw = (bw as f64 * 0.45).max(24.0);
    let max_ch = (bh as f64 * 0.50).max(24.0);
    let mut glyph_count = 0usize;
    let mut glyph_ink_px = 0usize;

    for sy in 0..bh {
        for sx in 0..bw {
            let sidx = sy * bw + sx;
            if !ink_map[sidx] || visited[sidx] {
                continue;
            }
            visited[sidx] = true;
            q.clear();
            q.push_back((sx, sy));

            let mut area = 0usize;
            let mut cmin_x = sx;
            let mut cmax_x = sx;
            let mut cmin_y = sy;
            let mut cmax_y = sy;

            while let Some((x, y)) = q.pop_front() {
                area += 1;
                if x < cmin_x { cmin_x = x; }
                if x > cmax_x { cmax_x = x; }
                if y < cmin_y { cmin_y = y; }
                if y > cmax_y { cmax_y = y; }

                for dy in -1isize..=1 {
                    for dx in -1isize..=1 {
                        if dx == 0 && dy == 0 {
                            continue;
                        }
                        let nx = x as isize + dx;
                        let ny = y as isize + dy;
                        if nx >= 0 && ny >= 0 && (nx as usize) < bw && (ny as usize) < bh {
                            let nidx = (ny as usize) * bw + (nx as usize);
                            if ink_map[nidx] && !visited[nidx] {
                                visited[nidx] = true;
                                q.push_back((nx as usize, ny as usize));
                            }
                        }
                    }
                }
            }

            let cw = cmax_x - cmin_x + 1;
            let ch = cmax_y - cmin_y + 1;
            if area >= 3
                && cw >= 2
                && ch >= 3
                && (cw as f64) <= max_cw
                && (ch as f64) <= max_ch
                && cw.max(ch) <= 64
            {
                glyph_count += 1;
                glyph_ink_px += area;
            }
        }
    }

    (glyph_count, glyph_ink_px)
}

fn detect_comic_bubbles(src: &RgbaImage) -> Vec<DetectedBubble> {
    let (w, h) = src.dimensions();
    if w < 64 || h < 64 {
        return Vec::new();
    }
    let total_px = (w as usize) * (h as usize);
    let mut visited = vec![false; total_px];
    let mut light_map = vec![false; total_px];
    let mut light_bg_count = 0usize;
    let mut low_sat_count = 0usize;

    for y in 0..h {
        let row = (y as usize) * (w as usize);
        for x in 0..w {
            let p = src.get_pixel(x, y);
            let [r, g, b, _] = p.0;
            if r.max(g).max(b) - r.min(g).min(b) <= 28 {
                low_sat_count += 1;
            }
            if is_light_bubble_bg(p) {
                light_map[row + x as usize] = true;
                light_bg_count += 1;
            }
        }
    }

    let is_monochrome_lineart = (light_bg_count as f64 / total_px as f64) >= 0.45
        && (low_sat_count as f64 / total_px as f64) >= 0.80;

    let mut text_bubbles: Vec<DetectedBubble> = Vec::new();
    let mut small_candidates: Vec<DetectedBubble> = Vec::new();
    let mut queue: VecDeque<(u32, u32)> = VecDeque::new();

    for sy in 0..h {
        for sx in 0..w {
            let start_idx = (sy as usize) * (w as usize) + sx as usize;
            if !light_map[start_idx] || visited[start_idx] {
                continue;
            }
            visited[start_idx] = true;
            queue.clear();
            queue.push_back((sx, sy));

            let mut pixels: Vec<(u32, u32)> = Vec::new();
            let mut min_x = sx;
            let mut max_x = sx;
            let mut min_y = sy;
            let mut max_y = sy;
            let mut touches_image_edge = false;

            while let Some((x, y)) = queue.pop_front() {
                pixels.push((x, y));
                if x < min_x { min_x = x; }
                if x > max_x { max_x = x; }
                if y < min_y { min_y = y; }
                if y > max_y { max_y = y; }
                if x == 0 || y == 0 || x + 1 == w || y + 1 == h {
                    touches_image_edge = true;
                }

                let dirs: [(i32, i32); 4] = [(-1, 0), (1, 0), (0, -1), (0, 1)];
                for (dx, dy) in dirs {
                    let nx = x as i32 + dx;
                    let ny = y as i32 + dy;
                    if nx >= 0 && ny >= 0 && (nx as u32) < w && (ny as u32) < h {
                        let nidx = (ny as usize) * (w as usize) + (nx as usize);
                        if light_map[nidx] && !visited[nidx] {
                            visited[nidx] = true;
                            queue.push_back((nx as u32, ny as u32));
                        }
                    }
                }
            }

            // Skip giant background regions that touch image edges or tiny noise
            if touches_image_edge || pixels.len() < 80 {
                continue;
            }
            let bw = (max_x - min_x + 1) as usize;
            let bh = (max_y - min_y + 1) as usize;
            if bw < 12 || bh < 10 {
                continue;
            }
            let bbox_area = bw * bh;
            if bbox_area as f64 / total_px as f64 > 0.40 {
                continue;
            }

            // Build padded local map (bw+2 x bh+2) to flood-fill exterior and isolate interior text holes
            let pw = bw + 2;
            let ph = bh + 2;
            let mut is_comp = vec![false; pw * ph];
            for &(x, y) in &pixels {
                let lx = (x - min_x) as usize + 1;
                let ly = (y - min_y) as usize + 1;
                is_comp[ly * pw + lx] = true;
            }

            let mut exterior = vec![false; pw * ph];
            let mut ext_q: VecDeque<(usize, usize)> = VecDeque::new();
            exterior[0] = true;
            ext_q.push_back((0, 0));
            while let Some((lx, ly)) = ext_q.pop_front() {
                let dirs: [(isize, isize); 4] = [(-1, 0), (1, 0), (0, -1), (0, 1)];
                for (dx, dy) in dirs {
                    let nx = lx as isize + dx;
                    let ny = ly as isize + dy;
                    if nx >= 0 && ny >= 0 && (nx as usize) < pw && (ny as usize) < ph {
                        let nidx = (ny as usize) * pw + (nx as usize);
                        if !exterior[nidx] && !is_comp[nidx] {
                            exterior[nidx] = true;
                            ext_q.push_back((nx as usize, ny as usize));
                        }
                    }
                }
            }

            let mut filled_mask = vec![false; bw * bh];
            let mut filled_area = 0usize;
            let mut dark_hole_px = 0usize;
            let mut outer_boundary_total = 0usize;
            let mut outer_boundary_dark = 0usize;

            for ly in 0..bh {
                for lx in 0..bw {
                    let pidx = (ly + 1) * pw + (lx + 1);
                    if !exterior[pidx] {
                        filled_mask[ly * bw + lx] = true;
                        filled_area += 1;
                        let gx = min_x + lx as u32;
                        let gy = min_y + ly as u32;
                        if !is_comp[pidx] && is_dark_ink(src.get_pixel(gx, gy)) {
                            dark_hole_px += 1;
                        }
                        // Check if this pixel is on the outer boundary of the filled shape
                        let on_outer = exterior[ly * pw + (lx + 1)]
                            || exterior[(ly + 2) * pw + (lx + 1)]
                            || exterior[(ly + 1) * pw + lx]
                            || exterior[(ly + 1) * pw + (lx + 2)];
                        if on_outer {
                            outer_boundary_total += 1;
                            // Check dark outline within 2px outside
                            let mut has_dark_neighbor = false;
                            'outer_chk: for oy in -2i32..=2 {
                                for ox in -2i32..=2 {
                                    let nx = gx as i32 + ox;
                                    let ny = gy as i32 + oy;
                                    if nx >= 0 && ny >= 0 && (nx as u32) < w && (ny as u32) < h {
                                        if is_dark_ink(src.get_pixel(nx as u32, ny as u32)) {
                                            has_dark_neighbor = true;
                                            break 'outer_chk;
                                        }
                                    }
                                }
                            }
                            if has_dark_neighbor {
                                outer_boundary_dark += 1;
                            }
                        }
                    }
                }
            }

            if outer_boundary_total == 0 {
                continue;
            }
            let dark_border_ratio = outer_boundary_dark as f64 / outer_boundary_total as f64;
            let area_ratio = filled_area as f64 / total_px as f64;
            let solidity = filled_area as f64 / bbox_area as f64;
            let ink_ratio = dark_hole_px as f64 / filled_area.max(1) as f64;

            // Compute average light background color from component pixels (sampled for speed)
            let step = (pixels.len() / 256).max(1);
            let (mut sr, mut sg, mut sb, mut cnt) = (0u64, 0u64, 0u64, 0u64);
            for &(x, y) in pixels.iter().step_by(step) {
                let [r, g, b, _] = src.get_pixel(x, y).0;
                sr += r as u64;
                sg += g as u64;
                sb += b as u64;
                cnt += 1;
            }
            let fill_color = if cnt > 0 {
                [(sr / cnt) as u8, (sg / cnt) as u8, (sb / cnt) as u8]
            } else {
                [255, 255, 255]
            };

            let base_candidate = area_ratio >= 0.0015
                && area_ratio <= 0.35
                && dark_border_ratio >= 0.50
                && solidity >= 0.45
                && ink_ratio >= 0.012
                && ink_ratio <= 0.55;

            let is_text_bubble = if base_candidate {
                let (glyph_count, glyph_ink_px) = analyze_interior_glyphs(
                    src,
                    min_x,
                    min_y,
                    bw,
                    bh,
                    &filled_mask,
                    &is_comp,
                    pw,
                );
                let glyph_ink_ratio = glyph_ink_px as f64 / dark_hole_px.max(1) as f64;
                if is_monochrome_lineart {
                    solidity >= 0.62
                        && dark_border_ratio >= 0.65
                        && glyph_count >= 7
                        && glyph_ink_ratio >= 0.65
                } else {
                    glyph_count >= 4 && glyph_ink_ratio >= 0.50
                }
            } else {
                false
            };

            if is_text_bubble {
                text_bubbles.push(DetectedBubble {
                    min_x,
                    min_y,
                    max_x,
                    max_y,
                    filled_mask,
                    fill_color,
                    is_text_bubble: true,
                });
            } else if area_ratio >= 0.00015
                && area_ratio <= 0.012
                && dark_border_ratio >= 0.62
                && solidity >= 0.55
                && ink_ratio < 0.02
            {
                // Potential small thought-bubble trail circle
                small_candidates.push(DetectedBubble {
                    min_x,
                    min_y,
                    max_x,
                    max_y,
                    filled_mask,
                    fill_color,
                    is_text_bubble: false,
                });
            }
        }
    }

    if text_bubbles.is_empty() {
        return Vec::new();
    }

    // Keep only thought-bubble trail circles close to a confirmed text bubble
    let diag = ((w as f64).powi(2) + (h as f64).powi(2)).sqrt();
    let max_trail_dist = diag * 0.14;
    let mut result = text_bubbles;

    let mut attached_boxes: Vec<(f64, f64, f64, f64)> = result
        .iter()
        .map(|b| (b.min_x as f64, b.min_y as f64, b.max_x as f64, b.max_y as f64))
        .collect();

    // Two passes so second smaller dot in a thought trail attaches to the first dot
    for _ in 0..2 {
        let mut remaining = Vec::new();
        for cand in small_candidates {
            let cx = (cand.min_x + cand.max_x) as f64 * 0.5;
            let cy = (cand.min_y + cand.max_y) as f64 * 0.5;
            let near = attached_boxes.iter().any(|&(x0, y0, x1, y1)| {
                let dx = if cx < x0 { x0 - cx } else if cx > x1 { cx - x1 } else { 0.0 };
                let dy = if cy < y0 { y0 - cy } else if cy > y1 { cy - y1 } else { 0.0 };
                (dx * dx + dy * dy).sqrt() <= max_trail_dist
            });
            if near {
                attached_boxes.push((
                    cand.min_x as f64,
                    cand.min_y as f64,
                    cand.max_x as f64,
                    cand.max_y as f64,
                ));
                result.push(cand);
            } else {
                remaining.push(cand);
            }
        }
        small_candidates = remaining;
    }

    result
}

/// Applies comic speech-bubble & text-box post-processing on `generated_path` using `source_path`.
/// Returns `Ok(count_of_processed_bubbles)`.
pub fn apply_comic_bubble_postprocess(
    source_path: &std::path::Path,
    generated_path: &std::path::Path,
    mode: BubbleTextMode,
) -> Result<usize, String> {
    if mode == BubbleTextMode::Off {
        return Ok(0);
    }

    let src_dyn = image::open(source_path)
        .map_err(|e| format!("Не удалось открыть исходник для сохранения облачков: {e}"))?;
    let gen_dyn = image::open(generated_path)
        .map_err(|e| format!("Не удалось открыть результат для сохранения облачков: {e}"))?;

    let (gw, gh) = gen_dyn.dimensions();
    let src_rgba = if src_dyn.dimensions() != (gw, gh) {
        src_dyn.resize_exact(gw, gh, FilterType::Lanczos3).to_rgba8()
    } else {
        src_dyn.to_rgba8()
    };
    let mut out_rgba = gen_dyn.to_rgba8();

    // In RemoveAllAndBubbles mode, cleanly fill outer comic gutters (outside detected panels)
    // with the uniform gutter color so protruding speech-bubble edges, SFX letters, and margin
    // signatures outside cropped panels never survive on the page border.
    if mode == BubbleTextMode::RemoveAllAndBubbles {
        let panels = detect_comic_panels(&src_rgba);
        if panels.len() >= 2 {
            if let Some(kind) = detect_gutter_kind(&src_rgba) {
                let gutter_px = match kind {
                    GutterKind::Dark => Rgba([0, 0, 0, 255]),
                    GutterKind::Light => Rgba([255, 255, 255, 255]),
                };
                for y in 0..gh {
                    for x in 0..gw {
                        let inside_any = panels.iter().any(|p| {
                            x >= p.x && x < p.x + p.width && y >= p.y && y < p.y + p.height
                        });
                        if !inside_any {
                            out_rgba.put_pixel(x, y, gutter_px);
                        }
                    }
                }
                DynamicImage::ImageRgba8(out_rgba)
                    .save(generated_path)
                    .map_err(|e| format!("Не удалось сохранить очищенные рамки комикса: {e}"))?;
                return Ok(panels.len());
            }
        }
        return Ok(0);
    }

    let bubbles = detect_comic_bubbles(&src_rgba);
    if bubbles.is_empty() {
        return Ok(0);
    }

    let w = gw as usize;
    let h = gh as usize;

    // Build global masks:
    // - `core_mask`: pixels strictly inside detected bubbles
    // - `dilated_mask`: core_mask expanded by 3px (captures crisp original black bubble outline)
    // - `eroded_mask`: core_mask shrunk by 2px (strictly interior for clean text erasing without touching black border)
    let mut core_mask = vec![false; w * h];
    let mut fill_colors: Vec<[u8; 3]> = vec![[255, 255, 255]; w * h];

    for b in &bubbles {
        let bw = (b.max_x - b.min_x + 1) as usize;
        let bh = (b.max_y - b.min_y + 1) as usize;
        for ly in 0..bh {
            let gy = (b.min_y as usize) + ly;
            for lx in 0..bw {
                if b.filled_mask[ly * bw + lx] {
                    let gx = (b.min_x as usize) + lx;
                    let idx = gy * w + gx;
                    core_mask[idx] = true;
                    fill_colors[idx] = b.fill_color;
                }
            }
        }
    }

    let dilate_r: i32 = 3;
    let mut dilated = vec![0u8; w * h];
    for y in 0..h {
        for x in 0..w {
            if !core_mask[y * w + x] {
                continue;
            }
            let y0 = (y as i32 - dilate_r).max(0) as usize;
            let y1 = (y as i32 + dilate_r).min(h as i32 - 1) as usize;
            let x0 = (x as i32 - dilate_r).max(0) as usize;
            let x1 = (x as i32 + dilate_r).min(w as i32 - 1) as usize;
            for ny in y0..=y1 {
                for nx in x0..=x1 {
                    let dx = nx as i32 - x as i32;
                    let dy = ny as i32 - y as i32;
                    let d2 = dx * dx + dy * dy;
                    if d2 <= dilate_r * dilate_r {
                        // Crisp 255 inside, soft 160 on outermost 1px feather ring
                        let alpha = if d2 <= (dilate_r - 1) * (dilate_r - 1) { 255 } else { 170 };
                        let nidx = ny * w + nx;
                        if alpha > dilated[nidx] {
                            dilated[nidx] = alpha;
                        }
                    }
                }
            }
        }
    }

    let clear_interior = matches!(mode, BubbleTextMode::ClearBubbles | BubbleTextMode::RemoveAllText);

    // Erode core_mask by 1px so black outline stays sharp when clearing interior text
    let mut interior_clear = vec![false; w * h];
    if clear_interior {
        for y in 1..h.saturating_sub(1) {
            for x in 1..w.saturating_sub(1) {
                let idx = y * w + x;
                if core_mask[idx]
                    && core_mask[idx - 1]
                    && core_mask[idx + 1]
                    && core_mask[idx - w]
                    && core_mask[idx + w]
                {
                    interior_clear[idx] = true;
                }
            }
        }
    }

    for y in 0..h {
        for x in 0..w {
            let idx = y * w + x;
            let alpha_u8 = dilated[idx];
            if alpha_u8 == 0 {
                continue;
            }
            let src_px = if clear_interior && interior_clear[idx] {
                let [r, g, b] = fill_colors[idx];
                Rgba([r, g, b, 255])
            } else {
                *src_rgba.get_pixel(x as u32, y as u32)
            };

            if alpha_u8 == 255 {
                out_rgba.put_pixel(x as u32, y as u32, src_px);
            } else {
                let dst_px = *out_rgba.get_pixel(x as u32, y as u32);
                let a = alpha_u8 as f32 / 255.0;
                let inv = 1.0 - a;
                let blended = Rgba([
                    (src_px.0[0] as f32 * a + dst_px.0[0] as f32 * inv).round() as u8,
                    (src_px.0[1] as f32 * a + dst_px.0[1] as f32 * inv).round() as u8,
                    (src_px.0[2] as f32 * a + dst_px.0[2] as f32 * inv).round() as u8,
                    255,
                ]);
                out_rgba.put_pixel(x as u32, y as u32, blended);
            }
        }
    }

    DynamicImage::ImageRgba8(out_rgba)
        .save(generated_path)
        .map_err(|e| format!("Не удалось сохранить результат после обработки облачков: {e}"))?;

    let text_count = bubbles.iter().filter(|b| b.is_text_bubble).count();
    Ok(text_count)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_detect_and_clear_synthetic_comic_bubble() {
        // Create 200x200 mid-blue scene with a white oval speech bubble, black outline, and dark text strokes
        let mut src = RgbaImage::from_pixel(200, 200, Rgba([80, 130, 180, 255]));
        for y in 20..90u32 {
            for x in 40..160u32 {
                let dx = (x as f32 - 100.0) / 56.0;
                let dy = (y as f32 - 55.0) / 30.0;
                let d2 = dx * dx + dy * dy;
                if d2 <= 1.0 {
                    src.put_pixel(x, y, Rgba([255, 255, 255, 255]));
                } else if d2 <= 1.18 {
                    src.put_pixel(x, y, Rgba([15, 15, 15, 255]));
                }
            }
        }
        // Draw dark "text" bars inside the bubble
        for y in 45..52u32 {
            for x in 65..135u32 {
                if (x / 5) % 2 == 0 {
                    src.put_pixel(x, y, Rgba([10, 10, 10, 255]));
                }
            }
        }

        let detected = detect_comic_bubbles(&src);
        assert_eq!(detected.len(), 1, "should detect exactly 1 speech bubble");
        assert!(detected[0].is_text_bubble);

        // Save temp files and verify both Preserve and ClearBubbles modes
        let tmp = std::env::temp_dir().join("xaxix_comic_bubble_test");
        let _ = std::fs::create_dir_all(&tmp);
        let src_p = tmp.join("src.png");
        let gen_preserve = tmp.join("gen_preserve.png");
        let gen_clear = tmp.join("gen_clear.png");
        DynamicImage::ImageRgba8(src).save(&src_p).unwrap();

        // Simulate generated photo where bubble area got corrupted to reddish tint
        let gen_img = RgbaImage::from_pixel(200, 200, Rgba([180, 90, 90, 255]));
        DynamicImage::ImageRgba8(gen_img.clone()).save(&gen_preserve).unwrap();
        DynamicImage::ImageRgba8(gen_img).save(&gen_clear).unwrap();

        let n1 = apply_comic_bubble_postprocess(&src_p, &gen_preserve, BubbleTextMode::Preserve).unwrap();
        assert_eq!(n1, 1);
        let res1 = image::open(&gen_preserve).unwrap().to_rgba8();
        // Original dark text pixel at (70, 48) must be restored (70 / 5 == 14, even)
        assert!(rgb_luma(res1.get_pixel(70, 48).0[0], res1.get_pixel(70, 48).0[1], res1.get_pixel(70, 48).0[2]) < 40);
        // Outside background must remain generated reddish photo
        assert_eq!(res1.get_pixel(10, 10).0[0], 180);

        let n2 = apply_comic_bubble_postprocess(&src_p, &gen_clear, BubbleTextMode::ClearBubbles).unwrap();
        assert_eq!(n2, 1);
        let res2 = image::open(&gen_clear).unwrap().to_rgba8();
        // Text pixel at (70, 48) must be erased to pure white
        assert!(rgb_luma(res2.get_pixel(70, 48).0[0], res2.get_pixel(70, 48).0[1], res2.get_pixel(70, 48).0[2]) > 245);

        let _ = std::fs::remove_dir_all(&tmp);
    }

    #[test]
    fn test_monochrome_lineart_body_and_drapes_are_not_detected_as_bubbles() {
        // White 300x300 canvas with black lineart: closed "face" oval (3 broad strokes) and closed "apron/drape" trapezoid (3 tall fold lines)
        let mut src = RgbaImage::from_pixel(300, 300, Rgba([255, 255, 255, 255]));
        let black = Rgba([15, 15, 15, 255]);

        // Face oval with dark outline
        for y in 25..105u32 {
            for x in 110..190u32 {
                let dx = (x as f32 - 150.0) / 36.0;
                let dy = (y as f32 - 65.0) / 38.0;
                let d2 = dx * dx + dy * dy;
                if d2 >= 0.88 && d2 <= 1.08 {
                    src.put_pixel(x, y, black);
                }
            }
        }
        // Only 3 broad strokes inside face (eyes + mouth)
        for y in 52..57u32 {
            for x in 132..145u32 { src.put_pixel(x, y, black); }
            for x in 155..168u32 { src.put_pixel(x, y, black); }
        }
        for y in 78..83u32 {
            for x in 136..164u32 { src.put_pixel(x, y, black); }
        }

        // Closed apron/drape box (120..260 y, 100..200 x) with 3 tall vertical fold lines (>70% height)
        for x in 100..=200u32 {
            src.put_pixel(x, 120, black);
            src.put_pixel(x, 121, black);
            src.put_pixel(x, 259, black);
            src.put_pixel(x, 260, black);
        }
        for y in 120..=260u32 {
            src.put_pixel(100, y, black);
            src.put_pixel(101, y, black);
            src.put_pixel(199, y, black);
            src.put_pixel(200, y, black);
        }
        for fx in [125u32, 150u32, 175u32] {
            for y in 132..248u32 {
                src.put_pixel(fx, y, black);
                src.put_pixel(fx + 1, y, black);
            }
        }

        let detected = detect_comic_bubbles(&src);
        assert!(
            detected.is_empty(),
            "monochrome lineart face/drape must not be detected as comic bubbles, got {}",
            detected.len()
        );
    }

    #[test]
    fn test_monochrome_manga_real_speech_bubble_is_still_detected() {
        // White 300x300 manga/lineart page with a genuine oval speech bubble containing 2 lines of 5 compact glyphs (10 total)
        let mut src = RgbaImage::from_pixel(300, 300, Rgba([255, 255, 255, 255]));
        let black = Rgba([15, 15, 15, 255]);

        for y in 20..110u32 {
            for x in 20..180u32 {
                let dx = (x as f32 - 100.0) / 70.0;
                let dy = (y as f32 - 65.0) / 36.0;
                let d2 = dx * dx + dy * dy;
                if d2 >= 0.88 && d2 <= 1.06 {
                    src.put_pixel(x, y, black);
                }
            }
        }
        // Two rows of 5 compact glyphs (5x7 px)
        for row_y in [48u32, 68u32] {
            for col in 0..5u32 {
                let gx = 58 + col * 18;
                for y in row_y..(row_y + 7) {
                    for x in gx..(gx + 5) {
                        if y == row_y || y == row_y + 6 || x == gx {
                            src.put_pixel(x, y, black);
                        }
                    }
                }
            }
        }

        let detected = detect_comic_bubbles(&src);
        assert_eq!(detected.len(), 1, "genuine manga speech bubble must still be detected");
        assert!(detected[0].is_text_bubble);
    }

    #[test]
    fn test_detect_comic_panels_four_panel_page_and_single_art() {
        // 1. 4-panel dark-gutter comic page (800x1000) with small signature text in bottom margin
        let mut comic = RgbaImage::from_pixel(800, 1000, Rgba([8, 8, 8, 255]));
        let panels_def = [
            (40u32, 60u32, 420u32, 420u32, Rgba([180, 140, 90, 255])),
            (485, 60, 275, 420, Rgba([90, 150, 210, 255])),
            (40, 510, 350, 420, Rgba([160, 145, 130, 255])),
            (415, 510, 345, 420, Rgba([110, 165, 205, 255])),
        ];
        for (px, py, pw, ph, col) in panels_def {
            for y in py..(py + ph) {
                for x in px..(px + pw) {
                    comic.put_pixel(x, y, col);
                }
            }
        }
        // Tiny author signature in bottom-left margin (must be ignored)
        for y in 950..962 {
            for x in 42..110 {
                comic.put_pixel(x, y, Rgba([230, 230, 230, 255]));
            }
        }
        let detected = detect_comic_panels(&comic);
        assert_eq!(detected.len(), 4, "must detect all 4 panels, got {:?}", detected);
        assert_eq!((detected[0].x, detected[0].y, detected[0].width, detected[0].height), (40, 60, 420, 420));
        assert_eq!((detected[1].x, detected[1].y, detected[1].width, detected[1].height), (485, 60, 275, 420));
        assert_eq!((detected[2].x, detected[2].y, detected[2].width, detected[2].height), (40, 510, 350, 420));
        assert_eq!((detected[3].x, detected[3].y, detected[3].width, detected[3].height), (415, 510, 345, 420));

        // 2. Single artwork without gutters -> must return empty
        let single = RgbaImage::from_pixel(800, 1000, Rgba([120, 140, 160, 255]));
        assert!(detect_comic_panels(&single).is_empty());
    }
}

// =============================================================================
// Multi-panel comic page detector (XY-Cut, pure Rust CPU, 0 VRAM)
// =============================================================================

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub struct ComicPanelRect {
    pub x: u32,
    pub y: u32,
    pub width: u32,
    pub height: u32,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum GutterKind {
    Dark,
    Light,
}

#[inline]
fn is_gutter_pixel(p: &Rgba<u8>, kind: GutterKind) -> bool {
    let [r, g, b, _] = p.0;
    let luma = rgb_luma(r, g, b);
    let sat = r.max(g).max(b) - r.min(g).min(b);
    match kind {
        GutterKind::Dark => luma <= 38 && sat <= 40,
        GutterKind::Light => luma >= 224 && sat <= 36,
    }
}

fn detect_gutter_kind(img: &RgbaImage) -> Option<GutterKind> {
    let (w, h) = img.dimensions();
    if w < 256 || h < 256 {
        return None;
    }
    let mut total = 0u64;
    let mut dark = 0u64;
    let mut light = 0u64;
    let step_x = (w / 120).max(1);
    let step_y = (h / 120).max(1);
    for x in (0..w).step_by(step_x as usize) {
        for &y in &[0, 1.min(h - 1), h - 1, h.saturating_sub(2)] {
            let p = img.get_pixel(x, y);
            total += 1;
            if is_gutter_pixel(p, GutterKind::Dark) {
                dark += 1;
            } else if is_gutter_pixel(p, GutterKind::Light) {
                light += 1;
            }
        }
    }
    for y in (0..h).step_by(step_y as usize) {
        for &x in &[0, 1.min(w - 1), w - 1, w.saturating_sub(2)] {
            let p = img.get_pixel(x, y);
            total += 1;
            if is_gutter_pixel(p, GutterKind::Dark) {
                dark += 1;
            } else if is_gutter_pixel(p, GutterKind::Light) {
                light += 1;
            }
        }
    }
    if total == 0 {
        return None;
    }
    if dark * 100 >= total * 65 {
        Some(GutterKind::Dark)
    } else if light * 100 >= total * 65 {
        Some(GutterKind::Light)
    } else {
        None
    }
}

fn trim_gutter_margins(
    gutter_map: &[bool],
    img_w: u32,
    mut x0: u32,
    mut y0: u32,
    mut x1: u32,
    mut y1: u32,
) -> Option<(u32, u32, u32, u32)> {
    let w_usize = img_w as usize;
    let row_is_gutter = |y: u32, lx: u32, rx: u32| -> bool {
        let len = rx.saturating_sub(lx);
        if len == 0 {
            return true;
        }
        let base = (y as usize) * w_usize;
        let mut g = 0u32;
        for x in lx..rx {
            if gutter_map[base + x as usize] {
                g += 1;
            }
        }
        g * 100 >= len * 95
    };
    let col_is_gutter = |x: u32, ty: u32, by: u32| -> bool {
        let len = by.saturating_sub(ty);
        if len == 0 {
            return true;
        }
        let mut g = 0u32;
        for y in ty..by {
            if gutter_map[(y as usize) * w_usize + x as usize] {
                g += 1;
            }
        }
        g * 100 >= len * 95
    };

    while y0 < y1 && row_is_gutter(y0, x0, x1) {
        y0 += 1;
    }
    while y1 > y0 && row_is_gutter(y1 - 1, x0, x1) {
        y1 -= 1;
    }
    while x0 < x1 && col_is_gutter(x0, y0, y1) {
        x0 += 1;
    }
    while x1 > x0 && col_is_gutter(x1 - 1, y0, y1) {
        x1 -= 1;
    }
    if x1 > x0 && y1 > y0 {
        Some((x0, y0, x1, y1))
    } else {
        None
    }
}

fn find_widest_gutter_band(is_gutter_line: &[bool], min_band: usize) -> Option<(usize, usize)> {
    let mut best: Option<(usize, usize)> = None;
    let mut best_len = 0usize;
    let mut i = 0usize;
    while i < is_gutter_line.len() {
        if !is_gutter_line[i] {
            i += 1;
            continue;
        }
        let start = i;
        while i < is_gutter_line.len() && is_gutter_line[i] {
            i += 1;
        }
        let len = i - start;
        // Must actually split interior (not at index 0 or end)
        if start > 0 && i < is_gutter_line.len() && len >= min_band && len > best_len {
            best_len = len;
            best = Some((start, i));
        }
    }
    best
}

fn xy_cut_panels(
    gutter_map: &[bool],
    img_w: u32,
    img_h: u32,
    x0: u32,
    y0: u32,
    x1: u32,
    y1: u32,
    depth: u32,
    out: &mut Vec<ComicPanelRect>,
) {
    if depth > 6 {
        return;
    }
    let Some((tx0, ty0, tx1, ty1)) = trim_gutter_margins(gutter_map, img_w, x0, y0, x1, y1) else {
        return;
    };
    let rw = tx1 - tx0;
    let rh = ty1 - ty0;
    let min_panel_w = (img_w * 12 / 100).max(64);
    let min_panel_h = (img_h * 12 / 100).max(64);
    if rw < min_panel_w || rh < min_panel_h {
        return;
    }

    let w_usize = img_w as usize;
    let min_h_gap = ((img_h / 200) as usize).max(4);
    let min_v_gap = ((img_w / 200) as usize).max(4);

    // 1. Try horizontal split first (reading order: top row -> bottom row)
    let mut h_lines = vec![false; rh as usize];
    for dy in 0..rh {
        let base = ((ty0 + dy) as usize) * w_usize;
        let mut g = 0u32;
        for x in tx0..tx1 {
            if gutter_map[base + x as usize] {
                g += 1;
            }
        }
        if g * 100 >= rw * 90 {
            h_lines[dy as usize] = true;
        }
    }
    if let Some((gs, ge)) = find_widest_gutter_band(&h_lines, min_h_gap) {
        let split_top_end = ty0 + gs as u32;
        let split_bot_start = ty0 + ge as u32;
        xy_cut_panels(gutter_map, img_w, img_h, tx0, ty0, tx1, split_top_end, depth + 1, out);
        xy_cut_panels(gutter_map, img_w, img_h, tx0, split_bot_start, tx1, ty1, depth + 1, out);
        return;
    }

    // 2. Try vertical split (left panel -> right panel)
    let mut v_lines = vec![false; rw as usize];
    for dx in 0..rw {
        let x = (tx0 + dx) as usize;
        let mut g = 0u32;
        for y in ty0..ty1 {
            if gutter_map[(y as usize) * w_usize + x] {
                g += 1;
            }
        }
        if g * 100 >= rh * 76 {
            v_lines[dx as usize] = true;
        }
    }
    if let Some((gs, ge)) = find_widest_gutter_band(&v_lines, min_v_gap) {
        let split_left_end = tx0 + gs as u32;
        let split_right_start = tx0 + ge as u32;
        xy_cut_panels(gutter_map, img_w, img_h, tx0, ty0, split_left_end, ty1, depth + 1, out);
        xy_cut_panels(gutter_map, img_w, img_h, split_right_start, ty0, tx1, ty1, depth + 1, out);
        return;
    }

    // Leaf panel
    out.push(ComicPanelRect {
        x: tx0,
        y: ty0,
        width: rw,
        height: rh,
    });
}

/// Detects rectangular panels on a multi-panel comic page (2..=9 panels separated by uniform dark or light gutters).
/// Returns an empty vector for single illustrations, photos, or ambiguous layouts.
pub fn detect_comic_panels(img: &RgbaImage) -> Vec<ComicPanelRect> {
    let (w, h) = img.dimensions();
    let Some(kind) = detect_gutter_kind(img) else {
        return Vec::new();
    };
    let mut gutter_map = vec![false; (w as usize) * (h as usize)];
    for y in 0..h {
        let base = (y as usize) * (w as usize);
        for x in 0..w {
            if is_gutter_pixel(img.get_pixel(x, y), kind) {
                gutter_map[base + x as usize] = true;
            }
        }
    }

    let mut panels: Vec<ComicPanelRect> = Vec::new();
    xy_cut_panels(&gutter_map, w, h, 0, 0, w, h, 0, &mut panels);

    // Keep only genuine panels (>= 14% of width and height)
    let min_w = (w * 14 / 100).max(80);
    let min_h = (h * 14 / 100).max(80);
    panels.retain(|p| p.width >= min_w && p.height >= min_h);

    if panels.len() < 2 || panels.len() > 9 {
        return Vec::new();
    }

    let total_area: u64 = panels.iter().map(|p| (p.width as u64) * (p.height as u64)).sum();
    let page_area = (w as u64) * (h as u64);
    if total_area * 100 < page_area * 38 {
        return Vec::new();
    }

    let row_tol = (h / 20).max(16);
    panels.sort_by(|a, b| {
        if a.y.abs_diff(b.y) <= row_tol {
            a.x.cmp(&b.x)
        } else {
            a.y.cmp(&b.y)
        }
    });
    panels
}

pub fn detect_comic_panels_from_path(path: &std::path::Path) -> Vec<ComicPanelRect> {
    let Ok(img) = image::open(path) else {
        return Vec::new();
    };
    detect_comic_panels(&img.to_rgba8())
}
