#!/usr/bin/env python3
"""
Lightweight YuNet (face_detection_yunet_2023mar.onnx) CPU face + 5-point landmark detector.
Uses only onnxruntime (CPUExecutionProvider), numpy, and Pillow (all bundled in ComfyUI python_embeded).
Zero VRAM usage — safe on NVIDIA and AMD ROCm alike.

Usage:
    python yunet_detect.py <model_path> <image_path> [score_threshold]

Prints JSON to stdout:
    {
      "ok": true,
      "width": 2048,
      "height": 1536,
      "faces": [
        {
          "x": 380.2, "y": 290.1, "w": 520.5, "h": 640.0,
          "score": 0.94,
          "landmarks": [[re_x, re_y], [le_x, le_y], [nose_x, nose_y], [rm_x, rm_y], [lm_x, lm_y]]
        }
      ]
    }
"""

import json
import sys
import numpy as np
from PIL import Image
import onnxruntime as ort


INPUT_SIZE = 640
STRIDES = (8, 16, 32)


def nms(boxes: np.ndarray, scores: np.ndarray, iou_thresh: float = 0.3) -> list:
    if len(boxes) == 0:
        return []
    x1 = boxes[:, 0]
    y1 = boxes[:, 1]
    x2 = boxes[:, 0] + boxes[:, 2]
    y2 = boxes[:, 1] + boxes[:, 3]
    areas = np.maximum(0.0, x2 - x1) * np.maximum(0.0, y2 - y1)
    order = scores.argsort()[::-1]
    keep = []
    while order.size > 0:
        i = int(order[0])
        keep.append(i)
        if order.size == 1:
            break
        xx1 = np.maximum(x1[i], x1[order[1:]])
        yy1 = np.maximum(y1[i], y1[order[1:]])
        xx2 = np.minimum(x2[i], x2[order[1:]])
        yy2 = np.minimum(y2[i], y2[order[1:]])
        w = np.maximum(0.0, xx2 - xx1)
        h = np.maximum(0.0, yy2 - yy1)
        inter = w * h
        denom = areas[i] + areas[order[1:]] - inter
        iou = np.where(denom > 0.0, inter / denom, 0.0)
        inds = np.where(iou <= iou_thresh)[0]
        order = order[inds + 1]
    return keep


def detect_faces(model_path: str, image_path: str, score_thresh: float = 0.60) -> dict:
    im = Image.open(image_path).convert("RGB")
    orig_w, orig_h = im.size
    if orig_w <= 0 or orig_h <= 0:
        return {"ok": True, "width": orig_w, "height": orig_h, "faces": []}

    # Letterbox into 640x640 preserving aspect ratio (top-left aligned, zero-padded)
    scale = min(INPUT_SIZE / float(orig_w), INPUT_SIZE / float(orig_h))
    new_w = max(1, int(round(orig_w * scale)))
    new_h = max(1, int(round(orig_h * scale)))
    resized = im.resize((new_w, new_h), Image.Resampling.BILINEAR)

    canvas = np.zeros((INPUT_SIZE, INPUT_SIZE, 3), dtype=np.float32)
    rgb = np.asarray(resized, dtype=np.float32)
    # YuNet expects BGR float32 in [0..255]
    canvas[:new_h, :new_w, 0] = rgb[:, :, 2]
    canvas[:new_h, :new_w, 1] = rgb[:, :, 1]
    canvas[:new_h, :new_w, 2] = rgb[:, :, 0]

    blob = np.transpose(canvas, (2, 0, 1))[np.newaxis, :, :, :]

    sess_opts = ort.SessionOptions()
    sess_opts.intra_op_num_threads = 2
    sess_opts.inter_op_num_threads = 1
    sess = ort.InferenceSession(model_path, sess_options=sess_opts, providers=["CPUExecutionProvider"])
    outputs = sess.run(None, {"input": blob})
    out_map = {o.name: outputs[idx] for idx, o in enumerate(sess.get_outputs())}

    all_boxes = []
    all_scores = []
    all_kps = []

    for stride in STRIDES:
        cls = out_map[f"cls_{stride}"][0, :, 0]
        obj = out_map[f"obj_{stride}"][0, :, 0]
        bbox = out_map[f"bbox_{stride}"][0]
        kps = out_map[f"kps_{stride}"][0]

        scores = np.sqrt(np.clip(cls, 0.0, 1.0) * np.clip(obj, 0.0, 1.0))
        mask = scores >= score_thresh
        if not np.any(mask):
            continue

        grid_w = INPUT_SIZE // stride
        indices = np.nonzero(mask)[0]
        rows = (indices // grid_w).astype(np.float32)
        cols = (indices % grid_w).astype(np.float32)

        b = bbox[indices]
        k = kps[indices]
        s = scores[indices]

        cx = (cols + b[:, 0]) * stride
        cy = (rows + b[:, 1]) * stride
        bw = np.exp(np.clip(b[:, 2], -10.0, 10.0)) * stride
        bh = np.exp(np.clip(b[:, 3], -10.0, 10.0)) * stride
        x1 = (cx - bw * 0.5) / scale
        y1 = (cy - bh * 0.5) / scale
        bw_orig = bw / scale
        bh_orig = bh / scale

        # Decode 5 landmarks: right_eye, left_eye, nose, right_mouth, left_mouth
        kps_decoded = np.empty((len(indices), 5, 2), dtype=np.float32)
        for lm_idx in range(5):
            kps_decoded[:, lm_idx, 0] = ((cols + k[:, lm_idx * 2]) * stride) / scale
            kps_decoded[:, lm_idx, 1] = ((rows + k[:, lm_idx * 2 + 1]) * stride) / scale

        boxes_s = np.stack([x1, y1, bw_orig, bh_orig], axis=1)
        all_boxes.append(boxes_s)
        all_scores.append(s)
        all_kps.append(kps_decoded)

    if not all_boxes:
        return {"ok": True, "width": orig_w, "height": orig_h, "faces": []}

    boxes_cat = np.concatenate(all_boxes, axis=0)
    scores_cat = np.concatenate(all_scores, axis=0)
    kps_cat = np.concatenate(all_kps, axis=0)

    keep = nms(boxes_cat, scores_cat, iou_thresh=0.3)
    faces = []
    for idx in keep:
        bx, by, bw, bh = boxes_cat[idx].tolist()
        x0 = max(0.0, min(float(orig_w - 1), bx))
        y0 = max(0.0, min(float(orig_h - 1), by))
        w0 = max(1.0, min(float(orig_w) - x0, bw))
        h0 = max(1.0, min(float(orig_h) - y0, bh))
        lms = [[round(float(pt[0]), 2), round(float(pt[1]), 2)] for pt in kps_cat[idx]]
        faces.append(
            {
                "x": round(x0, 2),
                "y": round(y0, 2),
                "w": round(w0, 2),
                "h": round(h0, 2),
                "score": round(float(scores_cat[idx]), 4),
                "landmarks": lms,
            }
        )

    return {"ok": True, "width": orig_w, "height": orig_h, "faces": faces}


def main() -> None:
    if len(sys.argv) < 3:
        print(json.dumps({"ok": False, "error": "Usage: yunet_detect.py <model_path> <image_path> [score_thresh]"}))
        sys.exit(1)
    model_path = sys.argv[1]
    image_path = sys.argv[2]
    score_thresh = float(sys.argv[3]) if len(sys.argv) >= 4 else 0.60
    try:
        res = detect_faces(model_path, image_path, score_thresh)
        print(json.dumps(res, ensure_ascii=False))
    except Exception as exc:
        print(json.dumps({"ok": False, "error": str(exc)}, ensure_ascii=False))
        sys.exit(1)


if __name__ == "__main__":
    main()
