import React, { useCallback, useEffect, useRef, useState } from "react";
import {
  MousePointer2,
  PlusCircle,
  MinusCircle,
  SquareDashed,
  Eraser,
  RotateCcw,
  ScanFace,
} from "lucide-react";
import { NormalizedBbox, NormalizedPoint } from "../../utils/tauri";
import { useI18n } from "../../i18n";

export type MaskToolMode = "view" | "pos" | "neg" | "bbox" | "eraser";

export interface EraserStroke {
  points: NormalizedPoint[];
  radiusNorm: number; // relative to canvas width
}

interface CharacterSwapMaskToolbarProps {
  tool: MaskToolMode;
  onToolChange: (t: MaskToolMode) => void;
  eraserSize: number;
  onEraserSizeChange: (s: number) => void;
  positiveCount: number;
  negativeCount: number;
  hasBbox: boolean;
  hasEraser: boolean;
  onClearAll: () => void;
  onReverifyMask?: () => void;
  disabled?: boolean;
}

export const CharacterSwapMaskToolbar: React.FC<CharacterSwapMaskToolbarProps> = ({
  tool,
  onToolChange,
  eraserSize,
  onEraserSizeChange,
  positiveCount,
  negativeCount,
  hasBbox,
  hasEraser,
  onClearAll,
  onReverifyMask,
  disabled = false,
}) => {
  const { t } = useI18n();
  const hasAnyEdits = positiveCount > 0 || negativeCount > 0 || hasBbox || hasEraser;

  const btn = (active: boolean, activeClass = "bg-brand-accent text-black font-semibold") =>
    `px-2 py-1 rounded-md text-[11px] flex items-center gap-1 transition-colors cursor-pointer disabled:opacity-40 ${
      active ? activeClass : "text-brand-muted hover:text-brand-text hover:bg-brand-card"
    }`;

  return (
    <div className="shrink-0 mt-2 flex flex-wrap items-center justify-between gap-2 rounded-lg bg-brand-surface border border-brand-border px-2.5 py-1.5">
      <div className="flex flex-wrap items-center gap-1">
        <button
          type="button"
          disabled={disabled}
          onClick={() => onToolChange("view")}
          className={btn(tool === "view")}
          title={t("video.charSwapMask.viewTip")}
        >
          <MousePointer2 className="w-3 h-3" />
          {t("video.charSwapMask.view")}
        </button>
        <button
          type="button"
          disabled={disabled}
          onClick={() => onToolChange("pos")}
          className={btn(
            tool === "pos",
            "bg-emerald-500/20 border border-emerald-500/50 text-emerald-400 font-semibold"
          )}
          title={t("video.charSwapMask.heroTip")}
        >
          <PlusCircle className="w-3 h-3 text-emerald-400" />
          {t("video.charSwapMask.hero")} {positiveCount > 0 ? `(${positiveCount})` : ""}
        </button>
        <button
          type="button"
          disabled={disabled}
          onClick={() => onToolChange("neg")}
          className={btn(
            tool === "neg",
            "bg-red-500/20 border border-red-500/50 text-red-400 font-semibold"
          )}
          title={t("video.charSwapMask.excludeTip")}
        >
          <MinusCircle className="w-3 h-3 text-red-400" />
          {t("video.charSwapMask.exclude")} {negativeCount > 0 ? `(${negativeCount})` : ""}
        </button>
        <button
          type="button"
          disabled={disabled}
          onClick={() => onToolChange("bbox")}
          className={btn(tool === "bbox")}
          title={t("video.charSwapMask.boxTip")}
        >
          <SquareDashed className="w-3 h-3" />
          {t("video.charSwapMask.box")} {hasBbox ? "✓" : ""}
        </button>
        <button
          type="button"
          disabled={disabled}
          onClick={() => onToolChange("eraser")}
          className={btn(
            tool === "eraser",
            "bg-amber-500/20 border border-amber-500/50 text-amber-400 font-semibold"
          )}
          title={t("video.charSwapMask.eraserTip")}
        >
          <Eraser className="w-3 h-3" />
          {t("video.charSwapMask.eraser")} {hasEraser ? "✓" : ""}
        </button>

        {tool === "eraser" && (
          <div className="flex items-center gap-1.5 pl-1.5 border-l border-brand-border">
            <span className="text-[10px] text-brand-muted">{t("video.charSwapMask.brush")}</span>
            <input
              type="range"
              min={15}
              max={90}
              step={5}
              value={eraserSize}
              onChange={(e) => onEraserSizeChange(Number(e.target.value))}
              className="w-16 accent-brand-accent cursor-pointer"
            />
          </div>
        )}
      </div>

      <div className="flex items-center gap-1.5">
        {hasAnyEdits && (
          <>
            <button
              type="button"
              disabled={disabled}
              onClick={onClearAll}
              className="px-2 py-1 rounded-md bg-brand-card hover:bg-brand-border/60 border border-brand-border text-[11px] text-brand-muted hover:text-brand-text flex items-center gap-1 cursor-pointer"
              title={t("video.charSwapMask.clearTip")}
            >
              <RotateCcw className="w-3 h-3" />
              {t("video.charSwapMask.clear")}
            </button>
            {onReverifyMask && (
              <button
                type="button"
                disabled={disabled}
                onClick={onReverifyMask}
                className="px-2.5 py-1 rounded-md bg-brand-accent hover:bg-brand-accent-hover text-black text-[11px] font-bold flex items-center gap-1 cursor-pointer disabled:opacity-40"
              >
                <ScanFace className="w-3 h-3" />
                {t("video.charSwapMask.verifyMask")}
              </button>
            )}
          </>
        )}
      </div>
    </div>
  );
};

interface CharacterSwapMaskOverlayProps {
  tool: MaskToolMode;
  eraserSize: number;
  positivePoints: NormalizedPoint[];
  negativePoints: NormalizedPoint[];
  bbox: NormalizedBbox | null;
  eraserStrokes: EraserStroke[];
  onPositivePointsChange: (pts: NormalizedPoint[]) => void;
  onNegativePointsChange: (pts: NormalizedPoint[]) => void;
  onBboxChange: (b: NormalizedBbox | null) => void;
  onEraserStrokesChange: (strokes: EraserStroke[]) => void;
  onEraserMaskDataUrlChange: (dataUrl: string | null) => void;
  aspectWidth: number;
  aspectHeight: number;
}

/** Renders a pure black-and-white mask PNG (white = erased/excluded zone) from normalized strokes. */
export function renderEraserMaskDataUrl(
  strokes: EraserStroke[],
  width: number,
  height: number
): string | null {
  if (strokes.length === 0) return null;
  const w = Math.max(64, Math.min(1024, Math.round(width || 768)));
  const h = Math.max(64, Math.min(1024, Math.round(height || 432)));
  const canvas = document.createElement("canvas");
  canvas.width = w;
  canvas.height = h;
  const ctx = canvas.getContext("2d");
  if (!ctx) return null;
  ctx.fillStyle = "#000000";
  ctx.fillRect(0, 0, w, h);
  ctx.strokeStyle = "#ffffff";
  ctx.fillStyle = "#ffffff";
  ctx.lineCap = "round";
  ctx.lineJoin = "round";
  for (const s of strokes) {
    if (s.points.length === 0) continue;
    const lw = Math.max(4, s.radiusNorm * w * 2);
    ctx.lineWidth = lw;
    if (s.points.length === 1) {
      ctx.beginPath();
      ctx.arc(s.points[0].x * w, s.points[0].y * h, lw / 2, 0, Math.PI * 2);
      ctx.fill();
    } else {
      ctx.beginPath();
      ctx.moveTo(s.points[0].x * w, s.points[0].y * h);
      for (let i = 1; i < s.points.length; i++) {
        ctx.lineTo(s.points[i].x * w, s.points[i].y * h);
      }
      ctx.stroke();
    }
  }
  return canvas.toDataURL("image/png");
}

export const CharacterSwapMaskOverlay: React.FC<CharacterSwapMaskOverlayProps> = ({
  tool,
  eraserSize,
  positivePoints,
  negativePoints,
  bbox,
  eraserStrokes,
  onPositivePointsChange,
  onNegativePointsChange,
  onBboxChange,
  onEraserStrokesChange,
  onEraserMaskDataUrlChange,
  aspectWidth,
  aspectHeight,
}) => {
  const { t } = useI18n();
  const overlayRef = useRef<HTMLDivElement | null>(null);
  const canvasRef = useRef<HTMLCanvasElement | null>(null);
  const [drawingBboxStart, setDrawingBboxStart] = useState<NormalizedPoint | null>(null);
  const [activeStroke, setActiveStroke] = useState<EraserStroke | null>(null);

  // Redraw visible translucent eraser overlay (including on element resize)
  const redrawOverlayCanvas = useCallback(() => {
    const canvas = canvasRef.current;
    const box = overlayRef.current;
    if (!canvas || !box) return;
    const rect = box.getBoundingClientRect();
    const w = Math.max(1, Math.round(rect.width));
    const h = Math.max(1, Math.round(rect.height));
    if (canvas.width !== w || canvas.height !== h) {
      canvas.width = w;
      canvas.height = h;
    }
    const ctx = canvas.getContext("2d");
    if (!ctx) return;
    ctx.clearRect(0, 0, w, h);
    const all = activeStroke ? [...eraserStrokes, activeStroke] : eraserStrokes;
    ctx.strokeStyle = "rgba(239, 68, 68, 0.55)";
    ctx.fillStyle = "rgba(239, 68, 68, 0.55)";
    ctx.lineCap = "round";
    ctx.lineJoin = "round";
    for (const s of all) {
      if (s.points.length === 0) continue;
      const lw = Math.max(4, s.radiusNorm * w * 2);
      ctx.lineWidth = lw;
      if (s.points.length === 1) {
        ctx.beginPath();
        ctx.arc(s.points[0].x * w, s.points[0].y * h, lw / 2, 0, Math.PI * 2);
        ctx.fill();
      } else {
        ctx.beginPath();
        ctx.moveTo(s.points[0].x * w, s.points[0].y * h);
        for (let i = 1; i < s.points.length; i++) {
          ctx.lineTo(s.points[i].x * w, s.points[i].y * h);
        }
        ctx.stroke();
      }
    }
  }, [eraserStrokes, activeStroke]);

  useEffect(() => {
    redrawOverlayCanvas();
  }, [redrawOverlayCanvas]);

  useEffect(() => {
    const box = overlayRef.current;
    if (!box || typeof ResizeObserver === "undefined") return;
    const ro = new ResizeObserver(() => {
      redrawOverlayCanvas();
    });
    ro.observe(box);
    return () => ro.disconnect();
  }, [redrawOverlayCanvas]);

  const getNormPoint = (e: React.MouseEvent): NormalizedPoint | null => {
    const rect = overlayRef.current?.getBoundingClientRect();
    if (!rect || rect.width <= 0 || rect.height <= 0) return null;
    return {
      x: Math.max(0, Math.min(1, (e.clientX - rect.left) / rect.width)),
      y: Math.max(0, Math.min(1, (e.clientY - rect.top) / rect.height)),
    };
  };

  const handleMouseDown = (e: React.MouseEvent) => {
    if (tool === "view" || e.button !== 0) return;
    const pt = getNormPoint(e);
    if (!pt) return;
    if (tool === "pos") {
      onPositivePointsChange([...positivePoints, pt]);
    } else if (tool === "neg") {
      onNegativePointsChange([...negativePoints, pt]);
    } else if (tool === "bbox") {
      setDrawingBboxStart(pt);
      onBboxChange({ x1: pt.x, y1: pt.y, x2: pt.x, y2: pt.y });
    } else if (tool === "eraser") {
      const rect = overlayRef.current?.getBoundingClientRect();
      const rNorm = rect && rect.width > 0 ? eraserSize / 2 / rect.width : 0.03;
      setActiveStroke({ points: [pt], radiusNorm: rNorm });
    }
  };

  const handleMouseMove = (e: React.MouseEvent) => {
    if (tool === "bbox" && drawingBboxStart) {
      const pt = getNormPoint(e);
      if (!pt) return;
      onBboxChange({ x1: drawingBboxStart.x, y1: drawingBboxStart.y, x2: pt.x, y2: pt.y });
    } else if (tool === "eraser" && activeStroke) {
      const pt = getNormPoint(e);
      if (!pt) return;
      setActiveStroke((prev) =>
        prev ? { ...prev, points: [...prev.points, pt] } : null
      );
    }
  };

  const finishDrag = () => {
    if (drawingBboxStart) {
      setDrawingBboxStart(null);
    }
    if (activeStroke) {
      const next = [...eraserStrokes, activeStroke];
      setActiveStroke(null);
      onEraserStrokesChange(next);
      onEraserMaskDataUrlChange(renderEraserMaskDataUrl(next, aspectWidth, aspectHeight));
    }
  };

  const interactive = tool !== "view";

  return (
    <div
      ref={overlayRef}
      onMouseDown={handleMouseDown}
      onMouseMove={handleMouseMove}
      onMouseUp={finishDrag}
      onMouseLeave={finishDrag}
      className={`absolute inset-0 z-10 select-none ${
        interactive ? "cursor-crosshair" : "pointer-events-none"
      }`}
    >
      {/* Eraser canvas */}
      <canvas ref={canvasRef} className="absolute inset-0 w-full h-full pointer-events-none" />

      {/* Bounding box */}
      {bbox && (
        <div
          className="absolute border-2 border-brand-accent bg-brand-accent/15 pointer-events-none rounded"
          style={{
            left: `${Math.min(bbox.x1, bbox.x2) * 100}%`,
            top: `${Math.min(bbox.y1, bbox.y2) * 100}%`,
            width: `${Math.abs(bbox.x2 - bbox.x1) * 100}%`,
            height: `${Math.abs(bbox.y2 - bbox.y1) * 100}%`,
          }}
        />
      )}

      {/* Positive (green) points */}
      {positivePoints.map((pt, idx) => (
        <div
          key={`pos-${idx}`}
          onContextMenu={(e) => {
            e.preventDefault();
            onPositivePointsChange(positivePoints.filter((_, i) => i !== idx));
          }}
          title={t("video.charSwapMask.heroPointTip")}
          className="absolute -translate-x-1/2 -translate-y-1/2 w-5 h-5 rounded-full bg-emerald-500 border-2 border-white text-black font-bold text-[11px] flex items-center justify-center shadow-lg pointer-events-auto cursor-pointer"
          style={{ left: `${pt.x * 100}%`, top: `${pt.y * 100}%` }}
        >
          +
        </div>
      ))}

      {/* Negative (red) points */}
      {negativePoints.map((pt, idx) => (
        <div
          key={`neg-${idx}`}
          onContextMenu={(e) => {
            e.preventDefault();
            onNegativePointsChange(negativePoints.filter((_, i) => i !== idx));
          }}
          title={t("video.charSwapMask.excludePointTip")}
          className="absolute -translate-x-1/2 -translate-y-1/2 w-5 h-5 rounded-full bg-red-500 border-2 border-white text-white font-bold text-[11px] flex items-center justify-center shadow-lg pointer-events-auto cursor-pointer"
          style={{ left: `${pt.x * 100}%`, top: `${pt.y * 100}%` }}
        >
          −
        </div>
      ))}
    </div>
  );
};
