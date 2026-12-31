#!/usr/bin/env python3
"""
XAXiX Studio — Persistent JSONL ONNX Vision Worker (CPU only, 0 MB ComfyUI VRAM).

Supports:
  - sam3_segment: SAM3 ONNX Q4 (text and/or point segmentation with RAM FPN embedding cache)
  - migan_erase:  MI-GAN ONNX v2 (instant object/defect erasure)
  - ping
  - shutdown

Stdout is strictly reserved for JSONL responses; all logs go to stderr.
"""

import argparse
from collections import OrderedDict
import hashlib
import json
import os
import sys
import time
import warnings

os.environ.setdefault("TOKENIZERS_PARALLELISM", "false")
warnings.filterwarnings("ignore")

import numpy as np
import onnxruntime as ort
from PIL import Image, ImageFilter

IMAGE_SIZE = 1008
TEXT_LEN = 32
MAX_CACHE_FRAMES = 4
MAX_MIGAN_SIDE = 2048

RU_TO_EN = {
    "фон": "background",
    "задний фон": "background",
    "куртка": "jacket",
    "пиджак": "jacket",
    "пальто": "coat",
    "вывеска": "sign",
    "табличка": "sign",
    "лицо": "face",
    "волосы": "hair",
    "голова": "head",
    "платье": "dress",
    "рубашка": "shirt",
    "футболка": "t-shirt",
    "кофта": "sweater",
    "свитер": "sweater",
    "штаны": "pants",
    "брюки": "pants",
    "джинсы": "jeans",
    "юбка": "skirt",
    "очки": "glasses",
    "машина": "car",
    "авто": "car",
    "автомобиль": "car",
    "человек": "person",
    "девушка": "woman",
    "мужчина": "man",
    "логотип": "logo",
    "лого": "logo",
    "текст": "text",
    "надпись": "text",
    "слова": "text",
    "провода": "wires",
    "провод": "wire",
    "кабель": "cable",
    "окно": "window",
    "дверь": "door",
    "стол": "table",
    "стул": "chair",
    "кресло": "armchair",
    "диван": "sofa",
    "сумка": "bag",
    "рюкзак": "backpack",
    "обувь": "shoes",
    "туфли": "shoes",
    "ботинки": "boots",
    "сапоги": "boots",
    "босоножки": "sandals",
    "кроссовки": "sneakers",
    "костюм": "suit",
    "блузка": "blouse",
    "галстук": "tie",
    "ремень": "belt",
    "шарф": "scarf",
    "перчатки": "gloves",
    "купальник": "swimsuit",
    "белье": "lingerie",
    "бельё": "lingerie",
    "шапка": "hat",
    "кепка": "cap",
    "шляпа": "hat",
    "небо": "sky",
    "облака": "clouds",
    "дерево": "tree",
    "деревья": "trees",
    "дом": "building",
    "здание": "building",
    "стена": "wall",
    "пол": "floor",
    "кот": "cat",
    "кошка": "cat",
    "собака": "dog",
    "рука": "hand",
    "руки": "hands",
    "нога": "leg",
    "ноги": "legs",
    "глаза": "eyes",
    "глаз": "eye",
    "рот": "mouth",
    "губы": "lips",
    "нос": "nose",
    "сфера": "sphere",
    "шар": "sphere",
    "куб": "cube",
    "объект": "object",
    "предмет": "object",
    "одежда": "clothes",
    "серьги": "earrings",
    "украшение": "jewelry",
    "ожерелье": "necklace",
    "часы": "watch",
    "телефон": "phone",
    "бутылка": "bottle",
    "чашка": "cup",
    "кружка": "mug",
    "цветок": "flower",
    "цветы": "flowers",
    "растение": "plant",
    "лампа": "lamp",
    "свет": "light",
    "тень": "shadow",
    "водяной знак": "watermark",
}


def write_json(obj: dict) -> None:
    sys.stdout.write(json.dumps(obj, ensure_ascii=False) + "\n")
    sys.stdout.flush()


def has_cyrillic(text: str) -> bool:
    return any("\u0400" <= ch <= "\u04ff" for ch in text)


def translate_ru_if_needed(text: str) -> str:
    raw = (text or "").strip()
    if not raw:
        return "object"
    # Fast path: English / non-Cyrillic queries go straight to SAM3 untouched.
    if not has_cyrillic(raw):
        return raw
    low = raw.lower()
    if low in RU_TO_EN:
        return RU_TO_EN[low]
    # Support comma-separated phrases like "куртка, шапка"
    parts = [p.strip() for p in low.split(",") if p.strip()]
    if len(parts) > 1:
        mapped = [RU_TO_EN.get(p, p) for p in parts]
        return ", ".join(mapped)
    return raw


def make_cpu_session(onnx_path: str) -> ort.InferenceSession:
    opts = ort.SessionOptions()
    opts.graph_optimization_level = ort.GraphOptimizationLevel.ORT_ENABLE_ALL
    return ort.InferenceSession(onnx_path, sess_options=opts, providers=["CPUExecutionProvider"])


def file_sha256(path: str) -> str:
    h = hashlib.sha256()
    with open(path, "rb") as f:
        for chunk in iter(lambda: f.read(1024 * 1024), b""):
            h.update(chunk)
    return h.hexdigest()


def dilate_mask_bool(mask_bool: np.ndarray, radius: int) -> np.ndarray:
    """Fast separable binary square dilation in pure numpy (no uint8 underflow)."""
    if radius <= 0 or not np.any(mask_bool):
        return mask_bool.copy()
    h, w = mask_bool.shape
    pad_y = np.pad(mask_bool, ((radius, radius), (0, 0)), mode="constant", constant_values=False)
    vert = np.zeros_like(mask_bool, dtype=bool)
    for dy in range(2 * radius + 1):
        vert |= pad_y[dy : dy + h, :]
    pad_x = np.pad(vert, ((0, 0), (radius, radius)), mode="constant", constant_values=False)
    out = np.zeros_like(mask_bool, dtype=bool)
    for dx in range(2 * radius + 1):
        out |= pad_x[:, dx : dx + w]
    return out


def compute_migan_crop(
    mask_bool: np.ndarray,
    orig_w: int,
    orig_h: int,
    dilate_px: int,
) -> tuple[int, int, int, int, bool]:
    """Compute a square context crop around the mask bbox (2.5x, >=512px) or full-frame fallback."""
    ys, xs = np.where(mask_bool)
    bx0, bx1 = int(xs.min()), int(xs.max()) + 1
    by0, by1 = int(ys.min()), int(ys.max()) + 1
    dw = (bx1 - bx0) + 2 * dilate_px
    dh = (by1 - by0) + 2 * dilate_px
    mask_area_ratio = float(mask_bool.mean())
    desired_side = max(512, int(round(max(dw, dh) * 2.5)))

    use_full_frame = (
        mask_area_ratio >= 0.65
        or desired_side >= int(round(max(orig_w, orig_h) * 0.90))
    )
    if use_full_frame:
        return 0, 0, orig_w, orig_h, True

    crop_w = min(desired_side, orig_w)
    crop_h = min(desired_side, orig_h)
    cx = (bx0 + bx1) // 2
    cy = (by0 + by1) // 2
    cx0 = max(0, min(orig_w - crop_w, cx - crop_w // 2))
    cy0 = max(0, min(orig_h - crop_h, cy - crop_h // 2))
    return cx0, cy0, cx0 + crop_w, cy0 + crop_h, False


def build_feathered_alpha(
    dilated_mask_bool: np.ndarray,
    core_mask_bool: np.ndarray,
    feather_radius: float = 5.0,
) -> np.ndarray:
    """Create a smooth float32 alpha mask [0, 1] with opaque core and zeroed tails."""
    mask_u8 = (dilated_mask_bool.astype(np.uint8)) * 255
    blurred = Image.fromarray(mask_u8, mode="L").filter(ImageFilter.GaussianBlur(radius=feather_radius))
    alpha = np.asarray(blurred, dtype=np.float32) / 255.0
    alpha = np.where(core_mask_bool, 1.0, alpha)
    alpha = np.where(alpha < (1.0 / 255.0), 0.0, alpha)
    return alpha


def sigmoid(x: np.ndarray) -> np.ndarray:
    x_clip = np.clip(x, -40.0, 40.0)
    return 1.0 / (1.0 + np.exp(-x_clip))


class OnnxVisionState:
    def __init__(self, sam3_dir: str, migan_dir: str, censor_dir: str = "") -> None:
        self.sam3_dir = sam3_dir
        self.migan_dir = migan_dir
        self.censor_dir = censor_dir
        self.sam3_vision = None
        self.sam3_text = None
        self.sam3_decoder = None
        self.sam3_tokenizer = None
        self.migan_session = None
        self.censor_session = None
        self.fpn_cache: OrderedDict[str, tuple[int, int, list[np.ndarray]]] = OrderedDict()

    def ensure_censor_loaded(self) -> bool:
        if self.censor_session is not None:
            return True
        if not self.censor_dir:
            return False
        c_path = os.path.join(self.censor_dir, "model_fp16_dynamic.onnx")
        if not os.path.isfile(c_path):
            return False
        self.censor_session = make_cpu_session(c_path)
        return True

    def ensure_sam3_loaded(self) -> None:
        if self.sam3_vision is None:
            v_path = os.path.join(self.sam3_dir, "vision_encoder_q4.onnx")
            self.sam3_vision = make_cpu_session(v_path)
        if self.sam3_text is None:
            t_path = os.path.join(self.sam3_dir, "text_encoder_q4.onnx")
            self.sam3_text = make_cpu_session(t_path)
        if self.sam3_decoder is None:
            d_path = os.path.join(self.sam3_dir, "decoder_q4.onnx")
            self.sam3_decoder = make_cpu_session(d_path)
        if self.sam3_tokenizer is None:
            from tokenizers import Tokenizer
            tok_path = os.path.join(self.sam3_dir, "tokenizer.json")
            self.sam3_tokenizer = Tokenizer.from_file(tok_path)

    def ensure_migan_loaded(self) -> None:
        if self.migan_session is None:
            m_path = os.path.join(self.migan_dir, "migan_pipeline_v2.onnx")
            self.migan_session = make_cpu_session(m_path)

    def encode_text(self, text: str) -> tuple[np.ndarray, np.ndarray]:
        enc = self.sam3_tokenizer.encode(text)
        ids = list(enc.ids)
        if len(ids) > TEXT_LEN:
            ids = ids[:TEXT_LEN]
        pad_id = 0
        # Some CLIP tokenizers use <|endoftext|> (49407) as pad id; check vocab if present
        vocab = self.sam3_tokenizer.get_vocab() if hasattr(self.sam3_tokenizer, "get_vocab") else {}
        if "<|endoftext|>" in vocab and 0 not in ids:
            pad_id = int(vocab["<|endoftext|>"])
        attn = [1] * len(ids)
        while len(ids) < TEXT_LEN:
            ids.append(pad_id)
            attn.append(0)
        input_ids = np.asarray([ids], dtype=np.int64)
        attention_mask = np.asarray([attn], dtype=np.int64)
        return input_ids, attention_mask

    def get_vision_features(self, image_path: str) -> tuple[int, int, list[np.ndarray], bool]:
        digest = file_sha256(image_path)
        if digest in self.fpn_cache:
            self.fpn_cache.move_to_end(digest)
            orig_w, orig_h, feats = self.fpn_cache[digest]
            return orig_w, orig_h, feats, True

        img = Image.open(image_path).convert("RGB")
        orig_w, orig_h = img.size
        resized = img.resize((IMAGE_SIZE, IMAGE_SIZE), Image.Resampling.BILINEAR)
        arr = np.asarray(resized, dtype=np.float32)
        arr = (arr / 255.0 - 0.5) / 0.5
        nchw = np.transpose(arr, (2, 0, 1))[np.newaxis, ...]

        in_name = self.sam3_vision.get_inputs()[0].name
        in_dtype = self.sam3_vision.get_inputs()[0].type
        if "uint8" in in_dtype:
            nchw = np.asarray(resized, dtype=np.uint8)
            nchw = np.transpose(nchw, (2, 0, 1))[np.newaxis, ...]

        outputs = self.sam3_vision.run(None, {in_name: nchw})
        feats = [np.asarray(o) for o in outputs[:4]]

        self.fpn_cache[digest] = (orig_w, orig_h, feats)
        while len(self.fpn_cache) > MAX_CACHE_FRAMES:
            self.fpn_cache.popitem(last=False)
        return orig_w, orig_h, feats, False

    def sam3_segment(self, req: dict) -> dict:
        t0 = time.perf_counter()
        self.ensure_sam3_loaded()

        image_path = req["image_path"]
        out_mask_png = req["out_mask_png"]
        raw_text = req.get("text") or ""
        point = req.get("point")  # [nx, ny] in 0..1 or None
        threshold = float(req.get("threshold", 0.30))

        query_text = translate_ru_if_needed(raw_text)
        orig_w, orig_h, fpn_feats, cached = self.get_vision_features(image_path)

        # Text encoder
        input_ids, attention_mask = self.encode_text(query_text)
        t_inputs = {}
        for inp in self.sam3_text.get_inputs():
            name_low = inp.name.lower()
            if "attn" in name_low or "mask" in name_low:
                t_inputs[inp.name] = attention_mask
            else:
                t_inputs[inp.name] = input_ids
        text_outputs = self.sam3_text.run(None, t_inputs)
        text_features = np.asarray(text_outputs[0])

        # Flexible decoder input binding
        fpn_names = [
            "fpn_hidden_state_0",
            "fpn_hidden_state_1",
            "fpn_hidden_state_2",
            "fpn_position_encoding_2",
        ]
        fpn_out_names = [o.name for o in self.sam3_vision.get_outputs()[:4]]
        feat_by_name = {}
        for i, feat in enumerate(fpn_feats):
            if i < len(fpn_out_names):
                feat_by_name[fpn_out_names[i]] = feat
            if i < len(fpn_names):
                feat_by_name[fpn_names[i]] = feat

        dec_inputs = {}
        fpn_idx = 0
        for inp in self.sam3_decoder.get_inputs():
            nm = inp.name
            nl = nm.lower()
            if nm in feat_by_name:
                dec_inputs[nm] = feat_by_name[nm]
            elif "text" in nl and "mask" not in nl:
                dec_inputs[nm] = text_features
            elif "mask" in nl or "attn" in nl:
                dec_inputs[nm] = attention_mask
            elif "fpn" in nl and fpn_idx < len(fpn_feats):
                dec_inputs[nm] = fpn_feats[fpn_idx]
                fpn_idx += 1
            elif fpn_idx < len(fpn_feats):
                dec_inputs[nm] = fpn_feats[fpn_idx]
                fpn_idx += 1

        dec_out_names = [o.name.lower() for o in self.sam3_decoder.get_outputs()]
        dec_outputs = self.sam3_decoder.run(None, dec_inputs)

        scores = None
        logits = None
        for name, arr in zip(dec_out_names, dec_outputs):
            if arr.ndim == 2 or "score" in name:
                scores = np.asarray(arr, dtype=np.float32)
            elif arr.ndim == 4 or "mask" in name or "logit" in name:
                logits = np.asarray(arr, dtype=np.float32)
        if scores is None:
            scores = np.asarray(dec_outputs[0], dtype=np.float32)
        if logits is None:
            logits = np.asarray(dec_outputs[1], dtype=np.float32)

        # Normalize shapes: scores -> (Q,), logits -> (Q, H, W)
        scores_1d = scores.reshape(-1)
        if logits.ndim == 4:
            logits_3d = logits[0]
        else:
            logits_3d = logits
        if scores_1d.size > 0 and float(scores_1d.min()) >= -1e-4 and float(scores_1d.max()) <= 1.0001:
            probs = np.clip(scores_1d, 0.0, 1.0)
        else:
            probs = sigmoid(scores_1d)
        _, mh, mw = logits_3d.shape

        combined = np.zeros((mh, mw), dtype=bool)
        if point is not None and len(point) == 2:
            nx = max(0.0, min(1.0, float(point[0])))
            ny = max(0.0, min(1.0, float(point[1])))
            px = min(mw - 1, max(0, int(round(nx * (mw - 1)))))
            py = min(mh - 1, max(0, int(round(ny * (mh - 1)))))

            # Candidates covering the clicked point
            candidates = []
            for q in range(logits_3d.shape[0]):
                if probs[q] >= 0.15 and logits_3d[q, py, px] > 0.0:
                    area = float(np.mean(logits_3d[q] > 0.0))
                    # Slightly prefer tighter local objects over full-frame background masks
                    rank = float(probs[q]) * (1.15 - 0.5 * area)
                    candidates.append((rank, q))

            if candidates:
                candidates.sort(key=lambda item: item[0], reverse=True)
                best_q = candidates[0][1]
                combined = logits_3d[best_q] > 0.0
            else:
                # Fallback: pick query with highest logit at clicked point weighted by confidence
                point_logits = logits_3d[:, py, px]
                best_q = int(np.argmax(point_logits + np.log(np.clip(probs, 1e-4, 1.0)) * 0.5))
                if probs[best_q] >= 0.05 or point_logits[best_q] > -1.0:
                    combined = logits_3d[best_q] > 0.0
        else:
            idxs = np.where(probs >= threshold)[0]
            if len(idxs) == 0 and len(probs) > 0:
                best_q = int(np.argmax(probs))
                area = float(np.mean(logits_3d[best_q] > 0.0))
                if probs[best_q] >= 0.12 and 0.0005 <= area <= 0.85:
                    idxs = np.array([best_q])
            for q in idxs:
                combined |= logits_3d[q] > 0.0

        mask_u8 = (combined.astype(np.uint8)) * 255
        mask_raw = Image.fromarray(mask_u8, mode="L")
        # Morphological closing (5x5) to fill INT4 holes inside the segmented object,
        # followed by light opening (3x3) to strip isolated salt specks.
        mask_clean = (
            mask_raw
            .filter(ImageFilter.MaxFilter(5))
            .filter(ImageFilter.MinFilter(5))
            .filter(ImageFilter.MinFilter(3))
            .filter(ImageFilter.MaxFilter(3))
        )
        mask_img = mask_clean.resize((orig_w, orig_h), Image.Resampling.BILINEAR)
        mask_bin = (np.asarray(mask_img, dtype=np.uint8) >= 128).astype(np.uint8) * 255
        Image.fromarray(mask_bin, mode="L").save(out_mask_png, format="PNG")

        coverage = float(np.mean(mask_bin > 0) * 100.0)
        elapsed_ms = int((time.perf_counter() - t0) * 1000)
        return {
            "ok": True,
            "cached": cached,
            "query_en": query_text,
            "coverage_percent": round(coverage, 2),
            "is_empty": bool(coverage < 0.05),
            "elapsed_ms": elapsed_ms,
        }

    def migan_erase(self, req: dict) -> dict:
        t0 = time.perf_counter()
        self.ensure_migan_loaded()

        image_path = req["image_path"]
        mask_path = req["mask_path"]
        out_image_png = req["out_image_png"]
        ui_lang = str(req.get("ui_lang") or "ru").lower()

        img = Image.open(image_path).convert("RGB")
        orig_w, orig_h = img.size
        mask_img = Image.open(mask_path).convert("L")
        if mask_img.size != (orig_w, orig_h):
            mask_img = mask_img.resize((orig_w, orig_h), Image.Resampling.NEAREST)

        orig_arr = np.asarray(img, dtype=np.uint8)
        mask_bool = np.asarray(mask_img, dtype=np.uint8) >= 128
        if not np.any(mask_bool):
            msg = (
                "Mask is empty — select an area to erase first."
                if ui_lang.startswith("en")
                else "Маска пуста — сначала выделите область для стирания."
            )
            return {"ok": False, "error": msg}

        dilate_px = max(10, min(14, int(round(max(orig_w, orig_h) * 0.01))))
        cx0, cy0, cx1, cy1, use_full_frame = compute_migan_crop(mask_bool, orig_w, orig_h, dilate_px)
        crop_w = cx1 - cx0
        crop_h = cy1 - cy0

        orig_crop = orig_arr[cy0:cy1, cx0:cx1]
        mask_crop_bool = mask_bool[cy0:cy1, cx0:cx1]
        dilated_crop_bool = dilate_mask_bool(mask_crop_bool, dilate_px)

        scale_back = False
        if max(crop_w, crop_h) > MAX_MIGAN_SIDE:
            scale = MAX_MIGAN_SIDE / float(max(crop_w, crop_h))
            nw = max(64, int(round(crop_w * scale)))
            nh = max(64, int(round(crop_h * scale)))
            work_img = Image.fromarray(orig_crop, mode="RGB").resize((nw, nh), Image.Resampling.LANCZOS)
            work_mask_img = Image.fromarray((dilated_crop_bool.astype(np.uint8)) * 255, mode="L").resize(
                (nw, nh), Image.Resampling.NEAREST
            )
            img_work_arr = np.asarray(work_img, dtype=np.uint8)
            mask_work_bool = np.asarray(work_mask_img, dtype=np.uint8) >= 128
            scale_back = True
        else:
            img_work_arr = orig_crop
            mask_work_bool = dilated_crop_bool

        img_nchw = np.transpose(img_work_arr, (2, 0, 1))[np.newaxis, ...]
        # Public API: white (>=128) = erase. MI-GAN pipeline v2: 0 = hole, 255 = context.
        migan_mask = np.where(mask_work_bool, 0, 255).astype(np.uint8)
        mask_nchw = migan_mask[np.newaxis, np.newaxis, ...]

        in_names = [i.name for i in self.migan_session.get_inputs()]
        feed = {}
        for nm in in_names:
            if "mask" in nm.lower():
                feed[nm] = mask_nchw
            else:
                feed[nm] = img_nchw

        outputs = self.migan_session.run(None, feed)
        out = np.asarray(outputs[0])
        if out.ndim == 4:
            out = out[0]
        if out.shape[0] == 3:
            out_hwc = np.transpose(out, (1, 2, 0))
        else:
            out_hwc = out
        if out_hwc.dtype != np.uint8:
            out_hwc = np.clip(out_hwc, 0, 255).astype(np.uint8)

        if scale_back:
            out_hwc = np.asarray(
                Image.fromarray(out_hwc, mode="RGB").resize((crop_w, crop_h), Image.Resampling.LANCZOS),
                dtype=np.uint8,
            )

        alpha = build_feathered_alpha(dilated_crop_bool, mask_crop_bool, feather_radius=5.0)
        alpha_3 = alpha[..., np.newaxis]
        blended_crop = np.clip(
            orig_crop.astype(np.float32) * (1.0 - alpha_3)
            + out_hwc.astype(np.float32) * alpha_3
            + 0.5,
            0.0,
            255.0,
        ).astype(np.uint8)

        result_arr = orig_arr.copy()
        result_arr[cy0:cy1, cx0:cx1] = blended_crop
        Image.fromarray(result_arr, mode="RGB").save(out_image_png, format="PNG")

        elapsed_ms = int((time.perf_counter() - t0) * 1000)
        return {
            "ok": True,
            "elapsed_ms": elapsed_ms,
            "used_crop": not use_full_frame,
            "crop_size": [crop_w, crop_h],
            "dilate_px": dilate_px,
        }

    @staticmethod
    def _detect_mosaic_grid_cv(img_rgb: Image.Image) -> np.ndarray:
        """Pure NumPy/PIL periodic mosaic-grid detector (0 MB weights, ~15-40 ms CPU).
        Detects uniform k×k pixelation blocks where gradient energy peaks sharply along stride k
        boundaries relative to flat block interiors."""
        orig_w, orig_h = img_rgb.size
        gray = np.asarray(img_rgb.convert("L"), dtype=np.float32)
        h, w = gray.shape
        if h < 32 or w < 32:
            return np.zeros((orig_h, orig_w), dtype=np.uint8)

        # Simple forward finite differences
        dx = np.abs(gray[:, 1:] - gray[:, :-1])
        dy = np.abs(gray[1:, :] - gray[:-1, :])
        dx_pad = np.pad(dx, ((0, 0), (0, 1)), mode="edge")
        dy_pad = np.pad(dy, ((0, 1), (0, 0)), mode="edge")

        win = 32
        step = 16
        mask = np.zeros((h, w), dtype=np.uint8)
        strides = (6, 8, 10, 12, 16, 20, 24)

        for y0 in range(0, max(1, h - win + 1), step):
            y1 = min(h, y0 + win)
            for x0 in range(0, max(1, w - win + 1), step):
                x1 = min(w, x0 + win)
                wx = dx_pad[y0:y1, x0:x1]
                wy = dy_pad[y0:y1, x0:x1]
                mean_g = float(wx.mean() + wy.mean())
                if mean_g < 2.2:
                    continue
                best_ratio = 0.0
                for k in strides:
                    if y1 - y0 < k * 2 or x1 - x0 < k * 2:
                        continue
                    # Find best grid phase alignment for stride k inside the window
                    px_best = 0.0
                    col_means = wx.mean(axis=0)
                    for off in range(k):
                        b_idx = np.arange(off, col_means.size, k)
                        if b_idx.size < 2:
                            continue
                        b_val = float(col_means[b_idx].mean())
                        i_val = float((col_means.sum() - col_means[b_idx].sum()) / max(1, col_means.size - b_idx.size))
                        ratio_x = b_val / (i_val + 0.75)
                        if ratio_x > px_best:
                            px_best = ratio_x
                    py_best = 0.0
                    row_means = wy.mean(axis=1)
                    for off in range(k):
                        b_idx = np.arange(off, row_means.size, k)
                        if b_idx.size < 2:
                            continue
                        b_val = float(row_means[b_idx].mean())
                        i_val = float((row_means.sum() - row_means[b_idx].sum()) / max(1, row_means.size - b_idx.size))
                        ratio_y = b_val / (i_val + 0.75)
                        if ratio_y > py_best:
                            py_best = ratio_y
                    score = min(px_best, py_best)
                    if score > best_ratio:
                        best_ratio = score
                if best_ratio >= 2.25:
                    mask[y0:y1, x0:x1] = 255

        # Morphological closing to join adjacent mosaic tiles, then drop tiny specks
        if np.any(mask):
            m_img = Image.fromarray(mask, mode="L").filter(ImageFilter.MaxFilter(5)).filter(ImageFilter.MinFilter(5))
            mask = np.asarray(m_img, dtype=np.uint8)
            area_ratio = float(np.mean(mask >= 128))
            if area_ratio < 0.001:
                mask.fill(0)
        return mask

    @staticmethod
    def _nms_xyxy(boxes: np.ndarray, scores: np.ndarray, iou_thr: float = 0.45) -> list[int]:
        if boxes.shape[0] == 0:
            return []
        order = scores.argsort()[::-1]
        keep: list[int] = []
        while order.size > 0:
            i = int(order[0])
            keep.append(i)
            if order.size == 1:
                break
            rest = order[1:]
            xx1 = np.maximum(boxes[i, 0], boxes[rest, 0])
            yy1 = np.maximum(boxes[i, 1], boxes[rest, 1])
            xx2 = np.minimum(boxes[i, 2], boxes[rest, 2])
            yy2 = np.minimum(boxes[i, 3], boxes[rest, 3])
            inter = np.maximum(0.0, xx2 - xx1) * np.maximum(0.0, yy2 - yy1)
            area_i = max(0.0, boxes[i, 2] - boxes[i, 0]) * max(0.0, boxes[i, 3] - boxes[i, 1])
            area_r = np.maximum(0.0, boxes[rest, 2] - boxes[rest, 0]) * np.maximum(0.0, boxes[rest, 3] - boxes[rest, 1])
            iou = inter / (area_i + area_r - inter + 1e-6)
            order = rest[iou <= iou_thr]
        return keep

    def _detect_censor_yolo_seg(self, img_rgb: Image.Image, conf_thr: float = 0.25) -> np.ndarray:
        orig_w, orig_h = img_rgb.size
        size = 640
        scale = min(size / float(orig_w), size / float(orig_h))
        nw = max(1, int(round(orig_w * scale)))
        nh = max(1, int(round(orig_h * scale)))
        pad_x = (size - nw) // 2
        pad_y = (size - nh) // 2

        canvas = Image.new("RGB", (size, size), (114, 114, 114))
        canvas.paste(img_rgb.resize((nw, nh), Image.Resampling.BILINEAR), (pad_x, pad_y))
        arr = np.asarray(canvas, dtype=np.float32) / 255.0
        inp_meta = self.censor_session.get_inputs()[0]
        nchw = np.transpose(arr, (2, 0, 1))[np.newaxis, ...]
        if "float16" in inp_meta.type:
            nchw = nchw.astype(np.float16)

        outputs = self.censor_session.run(None, {inp_meta.name: nchw})
        pred = np.asarray(outputs[0], dtype=np.float32)
        protos = np.asarray(outputs[1], dtype=np.float32)
        if pred.ndim == 3:
            pred = pred[0]  # (4 + nc + 32, N)
        if protos.ndim == 4:
            protos = protos[0]  # (32, ph, pw)
        if pred.shape[0] < pred.shape[1]:
            pred = pred.T  # (N, 4 + nc + 32)

        n_proto = protos.shape[0]
        nc = max(1, pred.shape[1] - 4 - n_proto)
        boxes_xywh = pred[:, :4]
        cls_scores = pred[:, 4 : 4 + nc]
        mask_coeffs = pred[:, 4 + nc :]
        scores = cls_scores.max(axis=1)
        keep_mask = scores >= conf_thr
        if not np.any(keep_mask):
            return np.zeros((orig_h, orig_w), dtype=np.uint8)

        boxes_xywh = boxes_xywh[keep_mask]
        scores = scores[keep_mask]
        mask_coeffs = mask_coeffs[keep_mask]

        x1 = boxes_xywh[:, 0] - boxes_xywh[:, 2] * 0.5
        y1 = boxes_xywh[:, 1] - boxes_xywh[:, 3] * 0.5
        x2 = boxes_xywh[:, 0] + boxes_xywh[:, 2] * 0.5
        y2 = boxes_xywh[:, 1] + boxes_xywh[:, 3] * 0.5
        boxes_xyxy = np.stack([x1, y1, x2, y2], axis=1)
        keep_idxs = self._nms_xyxy(boxes_xyxy, scores, iou_thr=0.45)

        ph, pw = protos.shape[1], protos.shape[2]
        proto_flat = protos.reshape(n_proto, -1)
        combined = np.zeros((ph, pw), dtype=bool)
        sx = pw / float(size)
        sy = ph / float(size)

        for idx in keep_idxs[:20]:
            m_logits = (mask_coeffs[idx : idx + 1] @ proto_flat).reshape(ph, pw)
            m_prob = sigmoid(m_logits)
            bx1 = max(0, min(pw, int(np.floor(boxes_xyxy[idx, 0] * sx))))
            by1 = max(0, min(ph, int(np.floor(boxes_xyxy[idx, 1] * sy))))
            bx2 = max(0, min(pw, int(np.ceil(boxes_xyxy[idx, 2] * sx))))
            by2 = max(0, min(ph, int(np.ceil(boxes_xyxy[idx, 3] * sy))))
            if bx2 > bx1 and by2 > by1:
                sub = np.zeros((ph, pw), dtype=bool)
                sub[by1:by2, bx1:bx2] = m_prob[by1:by2, bx1:bx2] >= 0.45
                combined |= sub

        # Unpad from 640 letterbox back to original image dimensions
        full_640 = Image.fromarray((combined.astype(np.uint8)) * 255, mode="L").resize(
            (size, size), Image.Resampling.BILINEAR
        )
        cropped = full_640.crop((pad_x, pad_y, pad_x + nw, pad_y + nh)).resize(
            (orig_w, orig_h), Image.Resampling.BILINEAR
        )
        out = (np.asarray(cropped, dtype=np.uint8) >= 128).astype(np.uint8) * 255
        return out

    def detect_censor(self, req: dict) -> dict:
        t0 = time.perf_counter()
        image_path = req["image_path"]
        out_mask_png = req["out_mask_png"]
        censor_type = str(req.get("censor_type") or "auto").lower()
        conf_thr = float(req.get("conf_threshold", 0.25))

        img = Image.open(image_path).convert("RGB")
        detector_used = "cv_mosaic_grid"
        mask_bin = None

        if self.ensure_censor_loaded():
            try:
                mask_bin = self._detect_censor_yolo_seg(img, conf_thr=conf_thr)
                detector_used = "yolo_seg_onnx"
            except Exception:
                mask_bin = None

        if (mask_bin is None or float(np.mean(mask_bin > 0)) < 0.0005) and censor_type in ("auto", "mosaic"):
            cv_mask = self._detect_mosaic_grid_cv(img)
            if float(np.mean(cv_mask > 0)) >= 0.0005 or mask_bin is None:
                mask_bin = cv_mask
                detector_used = "cv_mosaic_grid"

        if mask_bin is None:
            mask_bin = np.zeros((img.size[1], img.size[0]), dtype=np.uint8)

        Image.fromarray(mask_bin, mode="L").save(out_mask_png, format="PNG")
        coverage = float(np.mean(mask_bin > 0) * 100.0)
        elapsed_ms = int((time.perf_counter() - t0) * 1000)
        return {
            "ok": True,
            "detector_used": detector_used,
            "coverage_percent": round(coverage, 2),
            "is_empty": bool(coverage < 0.05),
            "elapsed_ms": elapsed_ms,
        }


def main() -> None:
    try:
        sys.stdin.reconfigure(encoding="utf-8", errors="replace")
        sys.stdout.reconfigure(encoding="utf-8", errors="replace")
    except Exception:
        pass

    parser = argparse.ArgumentParser()
    parser.add_argument("--sam3-dir", required=True)
    parser.add_argument("--migan-dir", required=True)
    parser.add_argument("--censor-dir", default="")
    args = parser.parse_args()

    state = OnnxVisionState(args.sam3_dir, args.migan_dir, args.censor_dir)
    for line in sys.stdin:
        line = line.strip()
        if not line:
            continue
        try:
            req = json.loads(line)
        except Exception as e:
            write_json({"ok": False, "error": f"bad json: {e}"})
            continue
        op = req.get("op")
        try:
            if op == "ping":
                write_json({"ok": True})
            elif op == "shutdown":
                write_json({"ok": True})
                break
            elif op == "sam3_segment":
                write_json(state.sam3_segment(req))
            elif op == "migan_erase":
                write_json(state.migan_erase(req))
            elif op == "detect_censor":
                write_json(state.detect_censor(req))
            else:
                write_json({"ok": False, "error": f"unknown op: {op}"})
        except Exception as e:
            write_json({"ok": False, "error": str(e)})


if __name__ == "__main__":
    main()
