use image::{Rgba, RgbaImage};
use serde::{Deserialize, Serialize};
use std::collections::HashMap;
use std::path::Path;
use std::sync::OnceLock;
use std::time::Instant;

/// Grid + palette preset for the native CPU Pixel-Art Refiner.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum PixelArtPreset {
    /// Retro 8-bit: 64 px long side, 16 colors
    Retro8Bit,
    /// Sprite 16-bit: 128 px long side, 32 colors
    Sprite16Bit,
    /// Detailed background: 256 px long side, 48 colors
    DetailedBg,
}

impl PixelArtPreset {
    pub fn from_str_key(key: &str) -> Self {
        match key.trim().to_ascii_lowercase().as_str() {
            "64" | "retro" | "retro_8bit" | "8bit" => Self::Retro8Bit,
            "256" | "bg" | "detailed" | "detailed_bg" => Self::DetailedBg,
            _ => Self::Sprite16Bit,
        }
    }

    pub fn grid_long_side(self) -> u32 {
        match self {
            Self::Retro8Bit => 64,
            Self::Sprite16Bit => 128,
            Self::DetailedBg => 256,
        }
    }

    pub fn max_colors(self) -> u32 {
        match self {
            Self::Retro8Bit => 16,
            Self::Sprite16Bit => 32,
            Self::DetailedBg => 48,
        }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct PixelArtRefineOptions {
    pub grid_long_side: u32,
    pub max_colors: u32,
    pub export_1to1: bool,
    pub auto_offset: bool,
    pub alpha_threshold: u8,
}

impl PixelArtRefineOptions {
    pub fn from_preset(preset: PixelArtPreset, export_1to1: bool) -> Self {
        Self {
            grid_long_side: preset.grid_long_side(),
            max_colors: preset.max_colors(),
            export_1to1,
            auto_offset: true,
            alpha_threshold: 128,
        }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct PixelArtRefineStats {
    pub src_width: u32,
    pub src_height: u32,
    pub grid_width: u32,
    pub grid_height: u32,
    pub out_width: u32,
    pub out_height: u32,
    pub upscale_factor: u32,
    pub offset_x: f32,
    pub offset_y: f32,
    pub palette_colors: u32,
    pub elapsed_ms: u64,
}

#[derive(Debug, Clone)]
pub struct PixelArtRefineOutput {
    pub image: RgbaImage,
    pub stats: PixelArtRefineStats,
}

#[derive(Debug, Clone, Copy, Default)]
pub(crate) struct OkLab {
    pub l: f32,
    pub a: f32,
    pub b: f32,
}

impl OkLab {
    #[inline]
    pub fn dist_sq(self, other: Self) -> f32 {
        let dl = self.l - other.l;
        let da = self.a - other.a;
        let db = self.b - other.b;
        dl * dl + da * da + db * db
    }
}

fn srgb_to_linear_lut() -> &'static [f32; 256] {
    static LUT: OnceLock<[f32; 256]> = OnceLock::new();
    LUT.get_or_init(|| {
        let mut table = [0.0f32; 256];
        for (i, slot) in table.iter_mut().enumerate() {
            let c = i as f32 / 255.0;
            *slot = if c <= 0.04045 {
                c / 12.92
            } else {
                ((c + 0.055) / 1.055).powf(2.4)
            };
        }
        table
    })
}

#[inline]
fn linear_to_srgb_u8(v: f32) -> u8 {
    let c = v.clamp(0.0, 1.0);
    let s = if c <= 0.003_130_8 {
        12.92 * c
    } else {
        1.055 * c.powf(1.0 / 2.4) - 0.055
    };
    (s * 255.0).round().clamp(0.0, 255.0) as u8
}

/// Converts sRGB `[r, g, b]` to Björn Ottosson's perceptual OKLab space.
#[inline]
pub(crate) fn srgb_to_oklab(rgb: [u8; 3]) -> OkLab {
    let lut = srgb_to_linear_lut();
    let r = lut[rgb[0] as usize];
    let g = lut[rgb[1] as usize];
    let b = lut[rgb[2] as usize];

    let l = 0.412_221_46 * r + 0.536_332_55 * g + 0.051_445_995 * b;
    let m = 0.211_903_5 * r + 0.680_699_5 * g + 0.107_396_96 * b;
    let s = 0.088_302_46 * r + 0.281_718_85 * g + 0.629_978_7 * b;

    let l_ = l.cbrt();
    let m_ = m.cbrt();
    let s_ = s.cbrt();

    OkLab {
        l: 0.210_454_26 * l_ + 0.793_617_8 * m_ - 0.004_072_047 * s_,
        a: 1.977_998_5 * l_ - 2.428_592_2 * m_ + 0.450_593_7 * s_,
        b: 0.025_904_037 * l_ + 0.782_771_77 * m_ - 0.808_675_77 * s_,
    }
}

/// Converts OKLab back to clamped sRGB `[r, g, b]`.
#[inline]
pub(crate) fn oklab_to_srgb(lab: OkLab) -> [u8; 3] {
    let l_ = lab.l + 0.396_337_78 * lab.a + 0.215_803_76 * lab.b;
    let m_ = lab.l - 0.105_561_346 * lab.a - 0.063_854_17 * lab.b;
    let s_ = lab.l - 0.089_484_18 * lab.a - 1.291_485_5 * lab.b;

    let l = l_ * l_ * l_;
    let m = m_ * m_ * m_;
    let s = s_ * s_ * s_;

    let r = 4.076_741_7 * l - 3.307_711_6 * m + 0.230_969_94 * s;
    let g = -1.268_438 * l + 2.609_757_4 * m - 0.341_319_38 * s;
    let b = -0.004_196_086_3 * l - 0.703_418_6 * m + 1.707_614_7 * s;

    [linear_to_srgb_u8(r), linear_to_srgb_u8(g), linear_to_srgb_u8(b)]
}

#[inline]
fn pack_rgb(rgb: [u8; 3]) -> u32 {
    ((rgb[0] as u32) << 16) | ((rgb[1] as u32) << 8) | (rgb[2] as u32)
}

#[inline]
fn unpack_rgb(v: u32) -> [u8; 3] {
    [((v >> 16) & 0xFF) as u8, ((v >> 8) & 0xFF) as u8, (v & 0xFF) as u8]
}

/// Computes square logical pixel dimensions `(grid_w, grid_h, cell_size)` for any aspect ratio.
pub(crate) fn compute_logical_grid(src_w: u32, src_h: u32, grid_long_side: u32) -> (u32, u32, f64) {
    let long_target = grid_long_side.clamp(8, 512);
    let max_src = src_w.max(src_h).max(1);
    let effective_long = long_target.min(max_src);
    let cell_size = (max_src as f64) / (effective_long as f64);
    let (gw, gh) = if src_w >= src_h {
        let gh = ((src_h as f64) / cell_size).round().max(1.0) as u32;
        (effective_long, gh.min(src_h.max(1)))
    } else {
        let gw = ((src_w as f64) / cell_size).round().max(1.0) as u32;
        (gw.min(src_w.max(1)), effective_long)
    };
    (gw.max(1), gh.max(1), cell_size.max(1.0))
}

/// Separable 1D OKLab gradient-energy phase detector (`auto_offset`) in `[0, cell_size)`.
/// Aligns logical grid boundaries onto the strongest color transitions in O(W*H).
pub(crate) fn detect_grid_offset(
    src: &RgbaImage,
    cell_size: f64,
    alpha_threshold: u8,
) -> (f32, f32) {
    if cell_size < 2.0 {
        return (0.0, 0.0);
    }
    let (w, h) = src.dimensions();
    if w < 4 || h < 4 {
        return (0.0, 0.0);
    }
    let wu = w as usize;
    let hu = h as usize;

    // Precompute OKLab grid once (fast via LUT)
    let mut labs = vec![OkLab::default(); wu * hu];
    let mut opaque = vec![false; wu * hu];
    for y in 0..hu {
        let row = y * wu;
        for x in 0..wu {
            let px = src.get_pixel(x as u32, y as u32).0;
            if px[3] >= alpha_threshold {
                opaque[row + x] = true;
                labs[row + x] = srgb_to_oklab([px[0], px[1], px[2]]);
            }
        }
    }

    let mut dx_profile = vec![0.0f64; wu];
    let mut dy_profile = vec![0.0f64; hu];
    for y in 0..hu {
        let row = y * wu;
        for x in 1..wu {
            if opaque[row + x] && opaque[row + x - 1] {
                dx_profile[x] += labs[row + x].dist_sq(labs[row + x - 1]) as f64;
            }
        }
    }
    for y in 1..hu {
        let row = y * wu;
        let prev_row = (y - 1) * wu;
        for x in 0..wu {
            if opaque[row + x] && opaque[prev_row + x] {
                dy_profile[y] += labs[row + x].dist_sq(labs[prev_row + x]) as f64;
            }
        }
    }

    let search_axis = |profile: &[f64], dim: usize| -> f32 {
        let steps = ((cell_size * 2.0).round() as usize).clamp(8, 64);
        let mut best_off = 0.0f64;
        let mut best_score = -1.0f64;
        for s in 0..steps {
            let off = (s as f64 / steps as f64) * cell_size;
            let mut score = 0.0f64;
            let mut pos = off;
            while pos < dim as f64 {
                let idx = pos.round() as usize;
                if idx > 0 && idx < dim {
                    score += profile[idx];
                }
                pos += cell_size;
            }
            if score > best_score + 1e-12 {
                best_score = score;
                best_off = off;
            }
        }
        best_off as f32
    };

    (search_axis(&dx_profile, wu), search_axis(&dy_profile, hu))
}

/// Deterministic Weighted OKLab k-means palette quantization (runs BEFORE grid collapse).
/// Skips work when the image already has `<= max_colors` unique opaque colors (idempotent).
pub(crate) fn reduce_palette_oklab_kmeans(
    src: &RgbaImage,
    max_colors: u32,
    alpha_threshold: u8,
) -> (RgbaImage, u32) {
    let (w, h) = src.dimensions();
    let k_target = max_colors.clamp(2, 256) as usize;

    let mut exact_hist: HashMap<u32, u64> = HashMap::new();
    for px in src.pixels() {
        if px.0[3] >= alpha_threshold {
            *exact_hist.entry(pack_rgb([px.0[0], px.0[1], px.0[2]])).or_insert(0) += 1;
        }
    }
    if exact_hist.is_empty() {
        return (src.clone(), 0);
    }
    if exact_hist.len() <= k_target {
        return (src.clone(), exact_hist.len() as u32);
    }

    // Build weighted OKLab samples (6-bit pre-binning only if >4096 unique RGB colors for speed)
    let samples: Vec<(u32, OkLab, f64)> = if exact_hist.len() > 4096 {
        let mut binned: HashMap<u32, (u64, u64, u64, u64)> = HashMap::with_capacity(4096);
        for (&packed, &cnt) in &exact_hist {
            let [r, g, b] = unpack_rgb(packed);
            let key = (((r >> 2) as u32) << 12) | (((g >> 2) as u32) << 6) | ((b >> 2) as u32);
            let entry = binned.entry(key).or_insert((0, 0, 0, 0));
            entry.0 += (r as u64) * cnt;
            entry.1 += (g as u64) * cnt;
            entry.2 += (b as u64) * cnt;
            entry.3 += cnt;
        }
        let mut v: Vec<(u32, OkLab, f64)> = binned
            .into_values()
            .map(|(sr, sg, sb, cnt)| {
                let rgb = [
                    (sr / cnt).min(255) as u8,
                    (sg / cnt).min(255) as u8,
                    (sb / cnt).min(255) as u8,
                ];
                (pack_rgb(rgb), srgb_to_oklab(rgb), cnt as f64)
            })
            .collect();
        v.sort_unstable_by_key(|x| x.0);
        v
    } else {
        let mut v: Vec<(u32, OkLab, f64)> = exact_hist
            .iter()
            .map(|(&packed, &cnt)| (packed, srgb_to_oklab(unpack_rgb(packed)), cnt as f64))
            .collect();
        v.sort_unstable_by_key(|x| x.0);
        v
    };

    let k = k_target.min(samples.len());
    let mut centroids: Vec<OkLab> = Vec::with_capacity(k);

    // Deterministic init #0: highest-weight sample (tie-break by lowest packed RGB, already sorted)
    let mut first_idx = 0usize;
    let mut best_w = -1.0f64;
    for (i, s) in samples.iter().enumerate() {
        if s.2 > best_w {
            best_w = s.2;
            first_idx = i;
        }
    }
    centroids.push(samples[first_idx].1);

    let mut min_dist = vec![f32::INFINITY; samples.len()];
    for (i, s) in samples.iter().enumerate() {
        min_dist[i] = s.1.dist_sq(centroids[0]);
    }

    // Deterministic weighted farthest-point initialization (no RNG)
    for _ in 1..k {
        let mut next_idx = 0usize;
        let mut best_score = -1.0f64;
        for (i, s) in samples.iter().enumerate() {
            let score = s.2 * (min_dist[i] as f64);
            if score > best_score {
                best_score = score;
                next_idx = i;
            }
        }
        let new_c = samples[next_idx].1;
        centroids.push(new_c);
        for (i, s) in samples.iter().enumerate() {
            let d = s.1.dist_sq(new_c);
            if d < min_dist[i] {
                min_dist[i] = d;
            }
        }
    }

    // Weighted Lloyd iterations (up to 24, early stop at 1e-7 shift)
    let mut assignments = vec![0usize; samples.len()];
    for _ in 0..24 {
        for (i, s) in samples.iter().enumerate() {
            let mut best_c = 0usize;
            let mut best_d = f32::INFINITY;
            for (ci, &c) in centroids.iter().enumerate() {
                let d = s.1.dist_sq(c);
                if d < best_d {
                    best_d = d;
                    best_c = ci;
                }
            }
            assignments[i] = best_c;
        }

        let mut acc_l = vec![0.0f64; k];
        let mut acc_a = vec![0.0f64; k];
        let mut acc_b = vec![0.0f64; k];
        let mut acc_w = vec![0.0f64; k];
        for (i, s) in samples.iter().enumerate() {
            let ci = assignments[i];
            acc_l[ci] += (s.1.l as f64) * s.2;
            acc_a[ci] += (s.1.a as f64) * s.2;
            acc_b[ci] += (s.1.b as f64) * s.2;
            acc_w[ci] += s.2;
        }

        let mut max_shift_sq = 0.0f32;
        for ci in 0..k {
            if acc_w[ci] > 0.0 {
                let next = OkLab {
                    l: (acc_l[ci] / acc_w[ci]) as f32,
                    a: (acc_a[ci] / acc_w[ci]) as f32,
                    b: (acc_b[ci] / acc_w[ci]) as f32,
                };
                let shift = centroids[ci].dist_sq(next);
                if shift > max_shift_sq {
                    max_shift_sq = shift;
                }
                centroids[ci] = next;
            }
        }
        if max_shift_sq < 1e-7 {
            break;
        }
    }

    let palette_rgb: Vec<[u8; 3]> = centroids.iter().map(|&c| oklab_to_srgb(c)).collect();
    let palette_lab: Vec<OkLab> = palette_rgb.iter().map(|&rgb| srgb_to_oklab(rgb)).collect();

    // Map each unique source RGB once for O(1) lookup per pixel
    let mut rgb_remap: HashMap<u32, [u8; 3]> = HashMap::with_capacity(exact_hist.len());
    for &packed in exact_hist.keys() {
        let lab = srgb_to_oklab(unpack_rgb(packed));
        let mut best_c = 0usize;
        let mut best_d = f32::INFINITY;
        for (ci, &pl) in palette_lab.iter().enumerate() {
            let d = lab.dist_sq(pl);
            if d < best_d {
                best_d = d;
                best_c = ci;
            }
        }
        rgb_remap.insert(packed, palette_rgb[best_c]);
    }

    let mut out = RgbaImage::new(w, h);
    let mut used_colors: HashMap<u32, ()> = HashMap::with_capacity(k);
    for (x, y, px) in src.enumerate_pixels() {
        if px.0[3] < alpha_threshold {
            out.put_pixel(x, y, Rgba([0, 0, 0, 0]));
        } else {
            let mapped = rgb_remap
                .get(&pack_rgb([px.0[0], px.0[1], px.0[2]]))
                .copied()
                .unwrap_or([px.0[0], px.0[1], px.0[2]]);
            used_colors.insert(pack_rgb(mapped), ());
            out.put_pixel(x, y, Rgba([mapped[0], mapped[1], mapped[2], 255]));
        }
    }

    (out, used_colors.len() as u32)
}

/// Modal Grid Collapse with clean RGBA alpha handling and deterministic OKLab center tie-breaking.
pub(crate) fn collapse_modal_grid(
    src: &RgbaImage,
    grid_w: u32,
    grid_h: u32,
    cell_size: f64,
    offset_x: f32,
    offset_y: f32,
    alpha_threshold: u8,
) -> (RgbaImage, u32) {
    let (w, h) = src.dimensions();
    let mut sprite = RgbaImage::new(grid_w, grid_h);
    let mut counts: HashMap<u32, u32> = HashMap::with_capacity(32);
    let mut unique_out: HashMap<u32, ()> = HashMap::new();

    for gy in 0..grid_h {
        let y0 = ((offset_y as f64) + (gy as f64) * cell_size)
            .round()
            .clamp(0.0, (h.saturating_sub(1)) as f64) as u32;
        let y1 = (((offset_y as f64) + ((gy + 1) as f64) * cell_size)
            .round()
            .clamp((y0 + 1) as f64, h as f64)) as u32;

        for gx in 0..grid_w {
            let x0 = ((offset_x as f64) + (gx as f64) * cell_size)
                .round()
                .clamp(0.0, (w.saturating_sub(1)) as f64) as u32;
            let x1 = (((offset_x as f64) + ((gx + 1) as f64) * cell_size)
                .round()
                .clamp((x0 + 1) as f64, w as f64)) as u32;

            counts.clear();
            let mut opaque_cnt = 0u32;
            let mut trans_cnt = 0u32;

            for py in y0..y1 {
                for px in x0..x1 {
                    let p = src.get_pixel(px, py).0;
                    if p[3] < alpha_threshold {
                        trans_cnt += 1;
                    } else {
                        opaque_cnt += 1;
                        *counts.entry(pack_rgb([p[0], p[1], p[2]])).or_insert(0) += 1;
                    }
                }
            }

            let cx = (x0 + x1) / 2;
            let cy = (y0 + y1) / 2;
            let center_px = src.get_pixel(cx.min(w - 1), cy.min(h - 1)).0;

            if opaque_cnt == 0
                || trans_cnt > opaque_cnt
                || (trans_cnt == opaque_cnt && center_px[3] < alpha_threshold)
            {
                sprite.put_pixel(gx, gy, Rgba([0, 0, 0, 0]));
                continue;
            }

            let max_freq = counts.values().copied().max().unwrap_or(0);
            let mut tied: Vec<u32> = counts
                .iter()
                .filter_map(|(&rgb, &c)| if c == max_freq { Some(rgb) } else { None })
                .collect();
            tied.sort_unstable();

            let chosen = if tied.len() == 1 {
                tied[0]
            } else {
                // Deterministic tie-break: closest in OKLab to the center pixel (or nearest opaque pixel to center)
                let ref_rgb = if center_px[3] >= alpha_threshold {
                    [center_px[0], center_px[1], center_px[2]]
                } else {
                    let mut best_dist = u64::MAX;
                    let mut best_rgb = unpack_rgb(tied[0]);
                    for py in y0..y1 {
                        for px in x0..x1 {
                            let p = src.get_pixel(px, py).0;
                            if p[3] >= alpha_threshold {
                                let dx = (px as i64 - cx as i64).unsigned_abs();
                                let dy = (py as i64 - cy as i64).unsigned_abs();
                                let d2 = dx * dx + dy * dy;
                                if d2 < best_dist {
                                    best_dist = d2;
                                    best_rgb = [p[0], p[1], p[2]];
                                }
                            }
                        }
                    }
                    best_rgb
                };
                let ref_lab = srgb_to_oklab(ref_rgb);
                let mut best_rgb = tied[0];
                let mut best_d = f32::INFINITY;
                for &cand in &tied {
                    let d = srgb_to_oklab(unpack_rgb(cand)).dist_sq(ref_lab);
                    if d + 1e-12 < best_d {
                        best_d = d;
                        best_rgb = cand;
                    }
                }
                best_rgb
            };

            let rgb = unpack_rgb(chosen);
            unique_out.insert(chosen, ());
            sprite.put_pixel(gx, gy, Rgba([rgb[0], rgb[1], rgb[2], 255]));
        }
    }

    (sprite, unique_out.len() as u32)
}

/// Exact integer nearest-neighbor upscale so every logical pixel is a crisp `scale × scale` block.
pub(crate) fn upscale_nearest_integer(sprite: &RgbaImage, scale: u32) -> RgbaImage {
    let s = scale.max(1);
    if s == 1 {
        return sprite.clone();
    }
    let (sw, sh) = sprite.dimensions();
    let mut out = RgbaImage::new(sw * s, sh * s);
    for sy in 0..sh {
        let base_y = sy * s;
        for sx in 0..sw {
            let px = *sprite.get_pixel(sx, sy);
            let base_x = sx * s;
            for dy in 0..s {
                for dx in 0..s {
                    out.put_pixel(base_x + dx, base_y + dy, px);
                }
            }
        }
    }
    out
}

/// Full native CPU pixel-art refinement pipeline (0 VRAM, deterministic, pure Rust).
pub fn refine_pixel_art(
    src: &RgbaImage,
    opts: &PixelArtRefineOptions,
) -> Result<PixelArtRefineOutput, String> {
    let started = Instant::now();
    let (src_w, src_h) = src.dimensions();
    if src_w < 2 || src_h < 2 {
        return Err("Изображение слишком маленькое для чистки пиксель-арта.".to_string());
    }

    let (grid_w, grid_h, cell_size) = compute_logical_grid(src_w, src_h, opts.grid_long_side);
    let (offset_x, offset_y) = if opts.auto_offset {
        detect_grid_offset(src, cell_size, opts.alpha_threshold)
    } else {
        (0.0, 0.0)
    };

    // 1. Color reduction first (prevents diffusion anti-aliasing noise from splitting modal votes)
    let (quantized, _) = reduce_palette_oklab_kmeans(src, opts.max_colors, opts.alpha_threshold);

    // 2. Modal Grid Collapse with clean RGBA alpha and deterministic OKLab center tie-break
    let (sprite, final_colors) = collapse_modal_grid(
        &quantized,
        grid_w,
        grid_h,
        cell_size,
        offset_x,
        offset_y,
        opts.alpha_threshold,
    );

    // 3. Export 1:1 sprite OR crisp integer nearest-neighbor upscale back to original scale
    let upscale_factor = if opts.export_1to1 {
        1
    } else {
        ((src_w.max(src_h) as f64) / (grid_w.max(grid_h) as f64))
            .round()
            .max(1.0) as u32
    };
    let final_img = upscale_nearest_integer(&sprite, upscale_factor);
    let (out_width, out_height) = final_img.dimensions();

    Ok(PixelArtRefineOutput {
        image: final_img,
        stats: PixelArtRefineStats {
            src_width: src_w,
            src_height: src_h,
            grid_width: grid_w,
            grid_height: grid_h,
            out_width,
            out_height,
            upscale_factor,
            offset_x,
            offset_y,
            palette_colors: final_colors,
            elapsed_ms: started.elapsed().as_millis() as u64,
        },
    })
}

pub fn refine_pixel_art_file(
    src_path: &Path,
    dst_path: &Path,
    opts: &PixelArtRefineOptions,
) -> Result<PixelArtRefineStats, String> {
    let bytes = std::fs::read(src_path)
        .map_err(|e| format!("Не удалось прочитать исходный файл: {e}"))?;
    let rgba = image::load_from_memory(&bytes)
        .map_err(|e| format!("Не удалось декодировать изображение: {e}"))?
        .to_rgba8();
    let out = refine_pixel_art(&rgba, opts)?;
    if let Some(parent) = dst_path.parent() {
        let _ = std::fs::create_dir_all(parent);
    }
    out.image
        .save(dst_path)
        .map_err(|e| format!("Не удалось сохранить очищенный пиксель-арт: {e}"))?;
    Ok(out.stats)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_srgb_oklab_roundtrip() {
        let samples = [
            [0, 0, 0],
            [255, 255, 255],
            [255, 0, 0],
            [0, 255, 0],
            [0, 0, 255],
            [128, 128, 128],
            [245, 195, 160],
            [32, 96, 184],
        ];
        for rgb in samples {
            let back = oklab_to_srgb(srgb_to_oklab(rgb));
            for c in 0..3 {
                assert!(
                    (rgb[c] as i16 - back[c] as i16).abs() <= 1,
                    "roundtrip mismatch for {:?} -> {:?}",
                    rgb,
                    back
                );
            }
        }
    }

    #[test]
    fn test_compute_logical_grid_aspect_ratios() {
        let (gw, gh, _) = compute_logical_grid(1024, 1024, 64);
        assert_eq!((gw, gh), (64, 64));

        let (gw2, gh2, _) = compute_logical_grid(1344, 768, 64);
        assert_eq!((gw2, gh2), (64, 37));

        let (gw3, gh3, _) = compute_logical_grid(768, 1344, 128);
        assert_eq!((gw3, gh3), (73, 128));

        let (gw4, gh4, _) = compute_logical_grid(1024, 4, 64);
        assert_eq!(gw4, 64);
        assert!(gh4 >= 1);
    }

    #[test]
    fn test_auto_offset_recovers_shifted_checkerboard() {
        let mut img = RgbaImage::new(128, 128);
        let shift_x = 5u32;
        let shift_y = 7u32;
        for y in 0..128 {
            for x in 0..128 {
                let cx = (x + 16 - shift_x) / 16;
                let cy = (y + 16 - shift_y) / 16;
                let color = if (cx + cy) % 2 == 0 {
                    Rgba([20, 40, 200, 255])
                } else {
                    Rgba([240, 220, 40, 255])
                };
                img.put_pixel(x, y, color);
            }
        }
        let (ox, oy) = detect_grid_offset(&img, 16.0, 128);
        assert!((ox - shift_x as f32).abs() <= 1.0, "ox={ox}, expected ~{shift_x}");
        assert!((oy - shift_y as f32).abs() <= 1.0, "oy={oy}, expected ~{shift_y}");
    }

    #[test]
    fn test_modal_collapse_majority_wins() {
        let mut img = RgbaImage::from_pixel(4, 4, Rgba([20, 40, 220, 255]));
        for y in 0..2 {
            for x in 0..3 {
                img.put_pixel(x, y, Rgba([220, 30, 30, 255])); // 6 red vs 10 blue
            }
        }
        let (sprite, colors) = collapse_modal_grid(&img, 1, 1, 4.0, 0.0, 0.0, 128);
        assert_eq!(colors, 1);
        assert_eq!(sprite.get_pixel(0, 0).0, [20, 40, 220, 255]);
    }

    #[test]
    fn test_modal_collapse_tie_break_oklab_center() {
        // 4x4 cell: 8 light-green (rows 2..4, includes center (2,2)) vs 8 dark-blue (rows 0..2)
        let mut img = RgbaImage::new(4, 4);
        for y in 0..4 {
            for x in 0..4 {
                let px = if y < 2 {
                    Rgba([15, 25, 110, 255])
                } else {
                    Rgba([110, 230, 130, 255])
                };
                img.put_pixel(x, y, px);
            }
        }
        let (s1, _) = collapse_modal_grid(&img, 1, 1, 4.0, 0.0, 0.0, 128);
        let (s2, _) = collapse_modal_grid(&img, 1, 1, 4.0, 0.0, 0.0, 128);
        assert_eq!(s1.get_pixel(0, 0).0, [110, 230, 130, 255]);
        assert_eq!(s1.get_pixel(0, 0).0, s2.get_pixel(0, 0).0);
    }

    #[test]
    fn test_weighted_oklab_kmeans_reduces_to_max_colors_deterministically() {
        let mut img = RgbaImage::new(64, 64);
        for y in 0..64 {
            for x in 0..64 {
                img.put_pixel(x, y, Rgba([(x * 4) as u8, (y * 4) as u8, ((x + y) * 2) as u8, 255]));
            }
        }
        let (q1, c1) = reduce_palette_oklab_kmeans(&img, 16, 128);
        let (q2, c2) = reduce_palette_oklab_kmeans(&img, 16, 128);
        assert!(c1 <= 16 && c1 >= 2, "c1={c1}");
        assert_eq!(c1, c2);
        assert_eq!(q1.as_raw(), q2.as_raw());
    }

    #[test]
    fn test_rgba_alpha_no_color_bleeding() {
        // Transparent background has hidden magenta RGB [255, 0, 255, 0]; opaque sprite is green
        let mut img = RgbaImage::from_pixel(32, 32, Rgba([255, 0, 255, 0]));
        for y in 8..24 {
            for x in 8..24 {
                img.put_pixel(x, y, Rgba([0, 200, 40, 255]));
            }
        }
        let opts = PixelArtRefineOptions {
            grid_long_side: 8,
            max_colors: 8,
            export_1to1: true,
            auto_offset: false,
            alpha_threshold: 128,
        };
        let out = refine_pixel_art(&img, &opts).unwrap();
        assert_eq!(out.image.dimensions(), (8, 8));
        for px in out.image.pixels() {
            if px.0[3] == 0 {
                assert_eq!(px.0, [0, 0, 0, 0], "transparent cell must be clean zero RGBA");
            } else {
                assert_eq!(px.0[3], 255);
                assert!(px.0[1] > 150 && px.0[0] < 50, "no magenta bleeding: {:?}", px.0);
            }
        }
    }

    #[test]
    fn test_export_1to1_vs_integer_upscale() {
        let mut img = RgbaImage::new(256, 256);
        for y in 0..256 {
            for x in 0..256 {
                let c = if (x / 16 + y / 16) % 2 == 0 {
                    Rgba([240, 80, 40, 255])
                } else {
                    Rgba([30, 30, 50, 255])
                };
                img.put_pixel(x, y, c);
            }
        }
        let o1 = refine_pixel_art(
            &img,
            &PixelArtRefineOptions {
                grid_long_side: 16,
                max_colors: 8,
                export_1to1: true,
                auto_offset: false,
                alpha_threshold: 128,
            },
        )
        .unwrap();
        assert_eq!(o1.image.dimensions(), (16, 16));
        assert_eq!(o1.stats.upscale_factor, 1);

        let o2 = refine_pixel_art(
            &img,
            &PixelArtRefineOptions {
                grid_long_side: 16,
                max_colors: 8,
                export_1to1: false,
                auto_offset: false,
                alpha_threshold: 128,
            },
        )
        .unwrap();
        assert_eq!(o2.image.dimensions(), (256, 256));
        assert_eq!(o2.stats.upscale_factor, 16);
        // Every 16x16 block in the integer upscale must be uniform
        let ref_px = o2.image.get_pixel(0, 0).0;
        for dy in 0..16 {
            for dx in 0..16 {
                assert_eq!(o2.image.get_pixel(dx, dy).0, ref_px);
            }
        }
    }

    #[test]
    fn test_idempotency_clean_sprite() {
        let mut sprite = RgbaImage::new(16, 16);
        let pal = [
            Rgba([10, 10, 20, 255]),
            Rgba([220, 60, 60, 255]),
            Rgba([60, 180, 90, 255]),
            Rgba([240, 210, 80, 255]),
        ];
        for y in 0..16 {
            for x in 0..16 {
                sprite.put_pixel(x, y, pal[((x + y * 3) as usize) % pal.len()]);
            }
        }
        let upscaled = upscale_nearest_integer(&sprite, 8);
        let out = refine_pixel_art(
            &upscaled,
            &PixelArtRefineOptions {
                grid_long_side: 16,
                max_colors: 16,
                export_1to1: false,
                auto_offset: false,
                alpha_threshold: 128,
            },
        )
        .unwrap();
        assert_eq!(out.image.as_raw(), upscaled.as_raw());
    }

    #[test]
    fn test_presets_configuration() {
        assert_eq!(
            (PixelArtPreset::Retro8Bit.grid_long_side(), PixelArtPreset::Retro8Bit.max_colors()),
            (64, 16)
        );
        assert_eq!(
            (PixelArtPreset::Sprite16Bit.grid_long_side(), PixelArtPreset::Sprite16Bit.max_colors()),
            (128, 32)
        );
        assert_eq!(
            (PixelArtPreset::DetailedBg.grid_long_side(), PixelArtPreset::DetailedBg.max_colors()),
            (256, 48)
        );
    }
}
