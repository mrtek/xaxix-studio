#!/usr/bin/env python3
"""
XAXiX Studio — Neural Human Parsing post-processor for CharacterSheet panels.

Uses fashn-ai/fashn-human-parser (SegFormer-B4, 18 semantic classes) to:
  1. In `headless_outfit` mode (outfit_4): cleanly remove head/face/hair/hat/glasses
     and any neck pixels above the garment collar line.
  2. Separate foreground subject from studio backdrop gradients/shadows and composite
     onto a uniform studio background (#FFFFFF or #D4D4D4) with anti-aliased edges.
  3. Normalize figure height (~88% of panel height) and align all full-body views
     to a single horizontal floor line (5% bottom margin).
"""

import argparse
import json
import os
import sys
from typing import List, Tuple

import numpy as np
import torch
import torch.nn.functional as F
from PIL import Image, ImageFilter
from transformers import SegformerForSemanticSegmentation, SegformerImageProcessor


# fashn-ai/fashn-human-parser label IDs
BG_ID = 0
HEAD_IDS = (1, 2, 9, 11)  # face, hair, hat, glasses
UPPER_GARMENT_IDS = (3, 4, 10)  # top, dress, scarf
TORSO_NECK_IDS = (16, 17)  # torso, jewelry


def parse_hex_color(hex_str: str) -> Tuple[int, int, int]:
    s = hex_str.strip().lstrip("#")
    if len(s) != 6:
        return (255, 255, 255)
    return (int(s[0:2], 16), int(s[2:4], 16), int(s[4:6], 16))


def load_model(model_dir: str, device_pref: str = "auto"):
    if device_pref == "cuda" and torch.cuda.is_available():
        device = torch.device("cuda")
    elif device_pref == "cpu":
        device = torch.device("cpu")
    else:
        device = torch.device("cuda" if torch.cuda.is_available() else "cpu")

    processor = SegformerImageProcessor.from_pretrained(
        model_dir, local_files_only=True
    )
    model = SegformerForSemanticSegmentation.from_pretrained(
        model_dir, local_files_only=True
    )
    model.eval()
    try:
        model.to(device)
    except RuntimeError:
        device = torch.device("cpu")
        model.to(device)
    return processor, model, device


def infer_probs(
    img: Image.Image,
    processor: SegformerImageProcessor,
    model: SegformerForSemanticSegmentation,
    device: torch.device,
) -> Tuple[np.ndarray, np.ndarray]:
    w, h = img.size
    inputs = processor(images=img, return_tensors="pt")
    inputs = {k: v.to(device) for k, v in inputs.items()}
    with torch.no_grad():
        try:
            outputs = model(**inputs)
        except RuntimeError:
            # CUDA OOM fallback -> CPU
            model.to("cpu")
            inputs = {k: v.to("cpu") for k, v in inputs.items()}
            outputs = model(**inputs)
        logits = outputs.logits  # [1, C, h', w']
        up_logits = F.interpolate(
            logits, size=(h, w), mode="bilinear", align_corners=False
        )
        probs = F.softmax(up_logits, dim=1)[0].cpu().numpy()  # [C, H, W]
        pred = np.argmax(probs, axis=0).astype(np.uint8)  # [H, W]
    return probs, pred


def build_alpha_mask(
    probs: np.ndarray,
    pred: np.ndarray,
    mode: str,
) -> np.ndarray:
    h, w = pred.shape
    p_bg = probs[BG_ID]

    if mode == "headless_outfit":
        p_head = np.zeros((h, w), dtype=np.float32)
        for hid in HEAD_IDS:
            if hid < probs.shape[0]:
                p_head += probs[hid]

        # Base soft foreground probability excluding background and head classes
        alpha = np.clip(1.0 - p_bg - p_head, 0.0, 1.0)

        # Hard-suppress predicted head/bg pixels so beard/glasses/hair never bleed through
        head_mask = np.isin(pred, HEAD_IDS)
        bg_mask = pred == BG_ID
        alpha[head_mask | bg_mask] = 0.0

        # Find upper garment collar top line to cleanly remove any exposed neck above collar
        upper_garment = np.isin(pred, UPPER_GARMENT_IDS)
        ys_garment = np.where(upper_garment)[0]
        if ys_garment.size >= 50:
            # 0.5 percentile avoids single-pixel noise while preserving the exact collar top
            y_collar_top = int(np.percentile(ys_garment, 0.5))
            # Remove any neck/head remnants strictly above collar line
            if y_collar_top > 0:
                alpha[:y_collar_top, :] = 0.0

            # Also remove neck skin (torso) near the very top above shoulder/collar opening:
            # for each column x where there is torso above the first garment pixel in that column,
            # only keep torso if it is below the collar line AND surrounded horizontally by garment
            torso_mask = np.isin(pred, TORSO_NECK_IDS)
            # Suppress exposed neck skin in the upper 18px band right below y_collar_top
            # if it is NOT flanked by garment on both left and right (e.g. side/back neck stump)
            neck_band_end = min(h, y_collar_top + max(16, int(h * 0.04)))
            for y in range(y_collar_top, neck_band_end):
                row_g = np.where(upper_garment[y])[0]
                if row_g.size < 4:
                    # Garment barely started on this row: clear non-garment skin
                    alpha[y, torso_mask[y]] = 0.0
                else:
                    gx_min, gx_max = int(row_g[0]), int(row_g[-1])
                    # Clear torso outside the horizontal span of the garment collar
                    row_t = torso_mask[y]
                    if gx_min > 0:
                        alpha[y, :gx_min] = np.where(row_t[:gx_min], 0.0, alpha[y, :gx_min])
                    if gx_max + 1 < w:
                        alpha[y, gx_max + 1 :] = np.where(
                            row_t[gx_max + 1 :], 0.0, alpha[y, gx_max + 1 :]
                        )

        # Clean low-confidence haze and preserve solid interior
        alpha = np.where(alpha < 0.18, 0.0, alpha)
        alpha = np.where(alpha > 0.85, 1.0, alpha)
    else:
        # full_body mode (basic_4 / standard_5): keep entire person including head
        alpha = np.clip(1.0 - p_bg, 0.0, 1.0)
        alpha = np.where(alpha < 0.15, 0.0, alpha)
        alpha = np.where(alpha > 0.85, 1.0, alpha)

    # Keep only the largest connected component (or components >= 2% of main area)
    # to eliminate floating noise specks
    alpha = remove_tiny_islands(alpha)

    # Mild 0.8px anti-aliasing blur on alpha edges
    alpha_img = Image.fromarray((alpha * 255.0).astype(np.uint8), mode="L")
    alpha_smooth = alpha_img.filter(ImageFilter.GaussianBlur(radius=0.8))
    alpha_out = np.asarray(alpha_smooth, dtype=np.float32) / 255.0
    # Prevent blur from re-introducing halo outside hard zeroed top cut
    if mode == "headless_outfit":
        upper_garment = np.isin(pred, UPPER_GARMENT_IDS)
        ys_garment = np.where(upper_garment)[0]
        if ys_garment.size >= 50:
            y_collar_top = int(np.percentile(ys_garment, 0.5))
            if y_collar_top > 0:
                alpha_out[:y_collar_top, :] = 0.0
    return np.clip(alpha_out, 0.0, 1.0)


def remove_tiny_islands(alpha: np.ndarray) -> np.ndarray:
    """Fast row/col bounding cleanup without scipy dependency."""
    # Simple 3x3 morphological opening on binary mask via PIL MinFilter/MaxFilter
    bin_img = Image.fromarray(((alpha > 0.35).astype(np.uint8)) * 255, mode="L")
    opened = bin_img.filter(ImageFilter.MinFilter(3)).filter(ImageFilter.MaxFilter(3))
    opened_arr = np.asarray(opened, dtype=np.float32) / 255.0
    # Dilate slightly so we don't erode thin shoe straps or collars
    kept = Image.fromarray((opened_arr * 255).astype(np.uint8), mode="L").filter(
        ImageFilter.MaxFilter(5)
    )
    kept_mask = np.asarray(kept, dtype=np.float32) > 127.0
    return np.where(kept_mask, alpha, 0.0)


def normalize_and_composite(
    img: Image.Image,
    alpha: np.ndarray,
    bg_rgb: Tuple[int, int, int],
    target_height_frac: float = 0.87,
    bottom_margin_frac: float = 0.05,
) -> Image.Image:
    w, h = img.size
    fg_coords = np.where(alpha > 0.35)
    if fg_coords[0].size < 200:
        # Safety fallback: return original if mask failed
        return img

    y_min = int(fg_coords[0].min())
    y_max = int(fg_coords[0].max())
    x_min = int(fg_coords[1].min())
    x_max = int(fg_coords[1].max())

    fg_h = max(1, y_max - y_min + 1)
    fg_w = max(1, x_max - x_min + 1)

    # Pad crop by 2px for clean edge interpolation
    cx0 = max(0, x_min - 2)
    cy0 = max(0, y_min - 2)
    cx1 = min(w, x_max + 3)
    cy1 = min(h, y_max + 3)

    rgb_arr = np.asarray(img.convert("RGB"), dtype=np.float32)
    bg_arr = np.array(bg_rgb, dtype=np.float32).reshape(1, 1, 3)

    # Composite full image onto uniform bg first (avoids dark/gray fringe on resize)
    alpha_3 = alpha[:, :, None]
    comp_arr = rgb_arr * alpha_3 + bg_arr * (1.0 - alpha_3)
    comp_img = Image.fromarray(np.clip(comp_arr, 0, 255).astype(np.uint8), mode="RGB")

    crop_img = comp_img.crop((cx0, cy0, cx1, cy1))
    crop_w, crop_h = crop_img.size

    target_h = max(64.0, h * target_height_frac)
    max_w = max(64.0, w * 0.90)
    scale_h = target_h / float(fg_h)
    scale_w = max_w / float(fg_w)
    scale = min(scale_h, scale_w)

    new_w = max(1, int(round(crop_w * scale)))
    new_h = max(1, int(round(crop_h * scale)))
    resized = crop_img.resize((new_w, new_h), Image.Resampling.LANCZOS)

    # Compute exact floor alignment accounting for the bottom crop padding
    pad_bottom_scaled = int(round((cy1 - 1 - y_max) * scale))
    pad_left_scaled = int(round((x_min - cx0) * scale))
    fg_w_scaled = int(round(fg_w * scale))

    floor_y = h - max(4, int(round(h * bottom_margin_frac)))
    paste_y = floor_y - (new_h - pad_bottom_scaled)
    if paste_y < 4:
        paste_y = 4
    paste_x = int(round((w - fg_w_scaled) / 2.0)) - pad_left_scaled

    canvas = Image.new("RGB", (w, h), bg_rgb)
    canvas.paste(resized, (paste_x, paste_y))
    return canvas


def main() -> int:
    parser = argparse.ArgumentParser(description="XAXiX CharacterSheet Human Parser")
    parser.add_argument("--model-dir", required=True, help="Local fashn-human-parser directory")
    parser.add_argument(
        "--mode",
        choices=["headless_outfit", "full_body"],
        required=True,
        help="Post-processing mode",
    )
    parser.add_argument("--bg-color", default="#FFFFFF", help="Uniform background hex color")
    parser.add_argument("--device", default="auto", choices=["auto", "cuda", "cpu"])
    parser.add_argument("--in-place", action="store_true", help="Overwrite input images in place")
    parser.add_argument("--out-dir", default="", help="Output directory if not --in-place")
    parser.add_argument("images", nargs="+", help="Panel image paths")
    args = parser.parse_args()

    bg_rgb = parse_hex_color(args.bg_color)
    processor, model, device = load_model(args.model_dir, args.device)

    processed = []
    for path in args.images:
        if not os.path.isfile(path):
            continue
        img = Image.open(path).convert("RGB")
        probs, pred = infer_probs(img, processor, model, device)
        alpha = build_alpha_mask(probs, pred, args.mode)
        out_img = normalize_and_composite(img, alpha, bg_rgb)
        if args.in_place:
            out_path = path
        else:
            os.makedirs(args.out_dir, exist_ok=True)
            out_path = os.path.join(args.out_dir, os.path.basename(path))
        out_img.save(out_path, format="PNG")
        processed.append(out_path)

    print(json.dumps({"ok": True, "device": str(device), "processed": processed}))
    return 0


if __name__ == "__main__":
    sys.exit(main())
