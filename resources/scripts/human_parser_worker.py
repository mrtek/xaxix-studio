#!/usr/bin/env python3
"""
XAXiX Studio — Persistent JSONL Human Parser Worker (fashn-ai/fashn-human-parser).

Protocol (stdin -> stdout, one JSON object per line):
  Request:
    {"op": "parse", "image_path": "...", "out_map_png": "...", "device": "cuda"|"cpu", "release_vram_after": true|false, "max_side": 2048}
    {"op": "unload_vram"}
    {"op": "ping"}
    {"op": "shutdown"}
  Response:
    {"ok": true, ...} or {"ok": false, "error": "..."}

Stdout is strictly reserved for JSONL responses; all logs go to stderr.
"""

import argparse
import gc
import json
import os
import sys
import warnings

os.environ.setdefault("HF_HUB_OFFLINE", "1")
os.environ.setdefault("TRANSFORMERS_VERBOSITY", "error")
os.environ.setdefault("TOKENIZERS_PARALLELISM", "false")
warnings.filterwarnings("ignore")

import numpy as np
import torch
import torch.nn.functional as F
from PIL import Image
from transformers import SegformerForSemanticSegmentation, SegformerImageProcessor


# fashn-ai/fashn-human-parser 18 classes:
# 0:background, 1:face, 2:hair, 3:top, 4:dress, 5:skirt, 6:pants, 7:belt,
# 8:bag, 9:hat, 10:scarf, 11:glasses, 12:arms, 13:hands, 14:legs, 15:feet,
# 16:torso, 17:jewelry
NUM_CLASSES = 18


def write_json(obj: dict) -> None:
    sys.stdout.write(json.dumps(obj, ensure_ascii=False) + "\n")
    sys.stdout.flush()


def estimate_person_count(pred: np.ndarray) -> int:
    """Fast connected-component count on downsampled face|hair mask (no scipy needed)."""
    head = (pred == 1) | (pred == 2)
    if not np.any(head):
        return 0
    # Downsample to max 96px on longest side for instant flood-fill
    h, w = head.shape
    scale = min(1.0, 96.0 / float(max(h, w)))
    nh = max(8, int(round(h * scale)))
    nw = max(8, int(round(w * scale)))
    small = np.asarray(
        Image.fromarray((head.astype(np.uint8)) * 255, mode="L").resize(
            (nw, nh), Image.Resampling.NEAREST
        )
    ) > 127

    visited = np.zeros_like(small, dtype=bool)
    min_area = max(4, int(nh * nw * 0.0025))
    count = 0
    for y in range(nh):
        for x in range(nw):
            if small[y, x] and not visited[y, x]:
                stack = [(y, x)]
                visited[y, x] = True
                area = 0
                while stack:
                    cy, cx = stack.pop()
                    area += 1
                    for dy, dx in ((-1, 0), (1, 0), (0, -1), (0, 1)):
                        ny, nx = cy + dy, cx + dx
                        if 0 <= ny < nh and 0 <= nx < nw and small[ny, nx] and not visited[ny, nx]:
                            visited[ny, nx] = True
                            stack.append((ny, nx))
                if area >= min_area:
                    count += 1
    return max(1, count) if np.any(head) else 0


class WorkerState:
    def __init__(self, model_dir: str):
        self.model_dir = model_dir
        self.processor = None
        self.model = None
        self.current_device = "cpu"
        self.is_fp16 = False

    def ensure_loaded(self, target_device: str) -> str:
        want_cuda = target_device == "cuda" and torch.cuda.is_available()
        dev_str = "cuda" if want_cuda else "cpu"

        if self.processor is None or self.model is None:
            self.processor = SegformerImageProcessor.from_pretrained(
                self.model_dir, local_files_only=True
            )
            self.model = SegformerForSemanticSegmentation.from_pretrained(
                self.model_dir, local_files_only=True
            )
            self.model.eval()
            self.current_device = "cpu"
            self.is_fp16 = False

        if dev_str == "cuda":
            if self.current_device != "cuda" or not self.is_fp16:
                try:
                    self.model.to(device="cuda", dtype=torch.float16)
                    self.current_device = "cuda"
                    self.is_fp16 = True
                except RuntimeError:
                    self.unload_vram()
                    return "cpu"
        else:
            if self.current_device != "cpu" or self.is_fp16:
                self.model.to(device="cpu", dtype=torch.float32)
                self.current_device = "cpu"
                self.is_fp16 = False
                if torch.cuda.is_available():
                    torch.cuda.empty_cache()

        return self.current_device

    def unload_vram(self) -> None:
        if self.model is not None and (self.current_device != "cpu" or self.is_fp16):
            try:
                self.model.to(device="cpu", dtype=torch.float32)
            except Exception:
                pass
            self.current_device = "cpu"
            self.is_fp16 = False
        gc.collect()
        if torch.cuda.is_available():
            try:
                torch.cuda.empty_cache()
            except Exception:
                pass

    def handle_parse(self, req: dict) -> dict:
        image_path = req.get("image_path", "")
        out_map_png = req.get("out_map_png", "")
        target_device = req.get("device", "cpu")
        release_vram_after = bool(req.get("release_vram_after", False))
        max_side = int(req.get("max_side", 2048))

        if not image_path or not os.path.isfile(image_path):
            return {"ok": False, "error": f"Image not found: {image_path}"}
        if not out_map_png:
            return {"ok": False, "error": "Missing out_map_png"}

        img = Image.open(image_path).convert("RGB")
        orig_w, orig_h = img.size
        out_w, out_h = orig_w, orig_h
        if max(orig_w, orig_h) > max_side:
            scale = float(max_side) / float(max(orig_w, orig_h))
            out_w = max(1, int(round(orig_w * scale)))
            out_h = max(1, int(round(orig_h * scale)))

        actual_device = self.ensure_loaded(target_device)
        fallback_to_cpu = target_device == "cuda" and actual_device == "cpu"

        inputs = self.processor(images=img, return_tensors="pt")
        try:
            if actual_device == "cuda":
                inputs_dev = {
                    k: v.to(device="cuda", dtype=torch.float16 if v.is_floating_point() else v.dtype)
                    for k, v in inputs.items()
                }
            else:
                inputs_dev = {k: v.to(device="cpu") for k, v in inputs.items()}

            with torch.no_grad():
                outputs = self.model(**inputs_dev)
                logits = outputs.logits.float()
                up_logits = F.interpolate(
                    logits, size=(out_h, out_w), mode="bilinear", align_corners=False
                )
                pred = torch.argmax(up_logits, dim=1)[0].cpu().numpy().astype(np.uint8)
        except RuntimeError:
            # CUDA OOM fallback -> retry strictly on CPU
            self.unload_vram()
            actual_device = self.ensure_loaded("cpu")
            fallback_to_cpu = True
            inputs_cpu = {k: v.to(device="cpu") for k, v in inputs.items()}
            with torch.no_grad():
                outputs = self.model(**inputs_cpu)
                logits = outputs.logits.float()
                up_logits = F.interpolate(
                    logits, size=(out_h, out_w), mode="bilinear", align_corners=False
                )
                pred = torch.argmax(up_logits, dim=1)[0].cpu().numpy().astype(np.uint8)

        if release_vram_after and actual_device == "cuda":
            self.unload_vram()

        os.makedirs(os.path.dirname(os.path.abspath(out_map_png)), exist_ok=True)
        Image.fromarray(pred, mode="L").save(out_map_png, format="PNG", compress_level=1)

        counts = np.bincount(pred.ravel(), minlength=NUM_CLASSES)[:NUM_CLASSES].tolist()
        bboxes = []
        for cid in range(NUM_CLASSES):
            if counts[cid] == 0:
                bboxes.append(None)
            else:
                ys, xs = np.where(pred == cid)
                bboxes.append([int(xs.min()), int(ys.min()), int(xs.max()), int(ys.max())])

        person_count = estimate_person_count(pred)

        return {
            "ok": True,
            "width": out_w,
            "height": out_h,
            "orig_width": orig_w,
            "orig_height": orig_h,
            "class_counts": counts,
            "class_bboxes": bboxes,
            "estimated_person_count": person_count,
            "device_used": actual_device,
            "fallback_to_cpu": fallback_to_cpu,
        }


def main() -> int:
    parser = argparse.ArgumentParser(description="XAXiX Persistent Human Parser Worker")
    parser.add_argument("--model-dir", required=True)
    args = parser.parse_args()

    try:
        cpu_threads = min(max(1, os.cpu_count() or 4), 8)
        torch.set_num_threads(cpu_threads)
    except Exception:
        pass

    state = WorkerState(args.model_dir)
    # Signal readiness
    write_json({"ok": True, "ready": True, "cuda_available": bool(torch.cuda.is_available())})

    for raw_line in sys.stdin:
        line = raw_line.strip()
        if not line:
            continue
        try:
            req = json.loads(line)
        except Exception as e:
            write_json({"ok": False, "error": f"Invalid JSON: {e}"})
            continue

        op = req.get("op", "")
        if op == "shutdown":
            state.unload_vram()
            write_json({"ok": True, "shutdown": True})
            break
        elif op == "ping":
            write_json({"ok": True, "device": state.current_device})
        elif op == "unload_vram":
            state.unload_vram()
            write_json({"ok": True, "unloaded": True})
        elif op == "parse":
            try:
                resp = state.handle_parse(req)
                write_json(resp)
            except Exception as e:
                write_json({"ok": False, "error": str(e)})
        else:
            write_json({"ok": False, "error": f"Unknown op: {op}"})

    return 0


if __name__ == "__main__":
    sys.exit(main())
