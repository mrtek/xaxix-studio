import React, { useCallback, useEffect, useImperativeHandle, useRef, useState } from "react";
import {
  Brush,
  Eraser,
  Loader2,
  Minus,
  Plus,
  RotateCcw,
  Trash2,
  Undo2,
} from "lucide-react";
import type { OutpaintPad } from "../../types/generation";
import { convertFileSrc, saveDroppedTempMedia } from "../../utils/tauri";
import { useCanvasViewport } from "../../hooks/useCanvasViewport";
import { useI18n } from "../../i18n";

export interface EditLayerBlendCanvasHandle {
  applyLayer: () => Promise<void>;
  exportBlendedBytes: () => Promise<Uint8Array | null>;
}

interface EditLayerBlendCanvasProps {
  beforeSrc: string;
  afterSrc: string;
  outpaintPad?: OutpaintPad | null;
  sourceDims?: { width: number; height: number } | null;
  workspacePath?: string;
  onApplyBlendedImage: (savedPath: string) => void;
  onDirtyChange?: (dirty: boolean) => void;
  onError?: (msg: string) => void;
}

type BlendTool = "erase_to_orig" | "restore_result";
const MAX_UNDO_STEPS = 15;

async function loadCleanImage(
  pathOrUrl: string
): Promise<{ img: HTMLImageElement; objectUrl: string | null }> {
  const url = convertFileSrc(pathOrUrl);
  let objectUrl: string | null = null;
  try {
    const res = await fetch(url);
    if (res.ok) {
      const blob = await res.blob();
      objectUrl = URL.createObjectURL(blob);
    }
  } catch {
    // fallback to direct URL below
  }

  return new Promise((resolve, reject) => {
    const img = new Image();
    img.crossOrigin = "anonymous";
    img.onload = () => resolve({ img, objectUrl });
    img.onerror = (err) => {
      if (objectUrl) {
        URL.revokeObjectURL(objectUrl);
      }
      reject(err);
    };
    img.src = objectUrl || url;
  });
}

export const EditLayerBlendCanvas = React.forwardRef<
  EditLayerBlendCanvasHandle,
  EditLayerBlendCanvasProps
>(({
  beforeSrc,
  afterSrc,
  outpaintPad = null,
  sourceDims = null,
  workspacePath,
  onApplyBlendedImage,
  onDirtyChange,
  onError,
}, ref) => {
  const { t } = useI18n();
  const [tool, setTool] = useState<BlendTool>("erase_to_orig");
  const [layerOpacity, setLayerOpacity] = useState<number>(1);
  const [brushSize, setBrushSize] = useState<number>(50);
  const [softness, setSoftness] = useState<number>(0.65);
  const [natDims, setNatDims] = useState<{ w: number; h: number }>({ w: 1024, h: 1024 });
  const [isLoading, setIsLoading] = useState<boolean>(true);
  const [isSaving, setIsSaving] = useState<boolean>(false);
  const [historyCount, setHistoryCount] = useState<number>(0);
  const [hoverPos, setHoverPos] = useState<{ x: number; y: number } | null>(null);

  const displayCanvasRef = useRef<HTMLCanvasElement | null>(null);
  const maskCanvasRef = useRef<HTMLCanvasElement | null>(null);
  const tempLayerCanvasRef = useRef<HTMLCanvasElement | null>(null);
  const beforeImgRef = useRef<HTMLImageElement | null>(null);
  const afterImgRef = useRef<HTMLImageElement | null>(null);
  const historyRef = useRef<ImageData[]>([]);
  const isDrawingRef = useRef<boolean>(false);
  const lastPtRef = useRef<{ x: number; y: number } | null>(null);

  const viewport = useCanvasViewport({
    contentWidth: natDims.w,
    contentHeight: natDims.h,
    padding: 16,
    minZoom: 1,
    maxZoom: 4,
  });

  const renderComposite = useCallback(() => {
    const display = displayCanvasRef.current;
    const mask = maskCanvasRef.current;
    const beforeImg = beforeImgRef.current;
    const afterImg = afterImgRef.current;
    if (!display || !mask || !beforeImg || !afterImg) return;

    const w = display.width;
    const h = display.height;
    const ctx = display.getContext("2d");
    if (!ctx) return;

    ctx.clearRect(0, 0, w, h);

    // 1. Base ("before") image
    const hasPad = Boolean(
      outpaintPad &&
        sourceDims &&
        sourceDims.width > 0 &&
        sourceDims.height > 0 &&
        (outpaintPad.left > 0 ||
          outpaintPad.right > 0 ||
          outpaintPad.top > 0 ||
          outpaintPad.bottom > 0)
    );
    if (hasPad && outpaintPad && sourceDims) {
      ctx.fillStyle = "#1b1b1b";
      ctx.fillRect(0, 0, w, h);
      const totalW = sourceDims.width + outpaintPad.left + outpaintPad.right;
      const totalH = sourceDims.height + outpaintPad.top + outpaintPad.bottom;
      ctx.drawImage(
        beforeImg,
        (outpaintPad.left / totalW) * w,
        (outpaintPad.top / totalH) * h,
        (sourceDims.width / totalW) * w,
        (sourceDims.height / totalH) * h
      );
    } else {
      ctx.drawImage(beforeImg, 0, 0, w, h);
    }

    // 2. Mask the "after" layer into an offscreen buffer
    let temp = tempLayerCanvasRef.current;
    if (!temp) {
      temp = document.createElement("canvas");
      tempLayerCanvasRef.current = temp;
    }
    if (temp.width !== w || temp.height !== h) {
      temp.width = w;
      temp.height = h;
    }
    const tctx = temp.getContext("2d");
    if (!tctx) return;
    tctx.globalCompositeOperation = "source-over";
    tctx.clearRect(0, 0, w, h);
    tctx.drawImage(afterImg, 0, 0, w, h);
    tctx.globalCompositeOperation = "destination-in";
    tctx.drawImage(mask, 0, 0, w, h);
    tctx.globalCompositeOperation = "source-over";

    // 3. Composite masked "after" layer on top of "before" with layerOpacity
    ctx.save();
    ctx.globalAlpha = layerOpacity;
    ctx.drawImage(temp, 0, 0, w, h);
    ctx.restore();
  }, [layerOpacity, outpaintPad, sourceDims]);

  useEffect(() => {
    let cancelled = false;
    const revokeUrls: string[] = [];
    setIsLoading(true);
    historyRef.current = [];
    setHistoryCount(0);

    Promise.all([loadCleanImage(beforeSrc), loadCleanImage(afterSrc)])
      .then(([b, a]) => {
        if (b.objectUrl) revokeUrls.push(b.objectUrl);
        if (a.objectUrl) revokeUrls.push(a.objectUrl);
        if (cancelled) {
          revokeUrls.forEach((u) => URL.revokeObjectURL(u));
          return;
        }
        beforeImgRef.current = b.img;
        afterImgRef.current = a.img;

        const w = Math.max(1, a.img.naturalWidth || 1024);
        const h = Math.max(1, a.img.naturalHeight || 1024);
        setNatDims({ w, h });

        const mask = document.createElement("canvas");
        mask.width = w;
        mask.height = h;
        const mctx = mask.getContext("2d");
        if (mctx) {
          mctx.fillStyle = "#ffffff";
          mctx.fillRect(0, 0, w, h);
        }
        maskCanvasRef.current = mask;

        if (displayCanvasRef.current) {
          displayCanvasRef.current.width = w;
          displayCanvasRef.current.height = h;
        }

        setIsLoading(false);
        requestAnimationFrame(() => {
          renderComposite();
        });
      })
      .catch((err) => {
        if (!cancelled) {
          setIsLoading(false);
          onError?.(t("images.blend.loadErr", { err: String(err) }));
        }
      });

    return () => {
      cancelled = true;
      revokeUrls.forEach((u) => URL.revokeObjectURL(u));
    };
    // eslint-disable-next-line react-hooks/exhaustive-deps
  }, [beforeSrc, afterSrc]);

  useEffect(() => {
    if (!isLoading) {
      renderComposite();
    }
  }, [isLoading, layerOpacity, renderComposite]);

  const pushHistory = useCallback(() => {
    const mask = maskCanvasRef.current;
    const mctx = mask?.getContext("2d");
    if (!mask || !mctx) return;
    try {
      const snap = mctx.getImageData(0, 0, mask.width, mask.height);
      historyRef.current = [...historyRef.current, snap].slice(-MAX_UNDO_STEPS);
      setHistoryCount(historyRef.current.length);
    } catch {
      // ignore if out of memory
    }
  }, []);

  const handleUndo = useCallback(() => {
    const mask = maskCanvasRef.current;
    const mctx = mask?.getContext("2d");
    if (!mask || !mctx || historyRef.current.length === 0) return;
    const snap = historyRef.current.pop();
    setHistoryCount(historyRef.current.length);
    if (snap) {
      mctx.putImageData(snap, 0, 0);
      renderComposite();
    }
  }, [renderComposite]);

  useEffect(() => {
    const onKeyDown = (e: KeyboardEvent) => {
      if ((e.ctrlKey || e.metaKey) && !e.shiftKey && e.key.toLowerCase() === "z") {
        const el = e.target as HTMLElement | null;
        const tag = el?.tagName;
        if (tag === "INPUT" || tag === "TEXTAREA" || tag === "SELECT" || el?.isContentEditable) {
          return;
        }
        if (historyRef.current.length > 0) {
          e.preventDefault();
          handleUndo();
        }
      }
    };
    window.addEventListener("keydown", onKeyDown);
    return () => window.removeEventListener("keydown", onKeyDown);
  }, [handleUndo]);

  const handleResetLayer = () => {
    const mask = maskCanvasRef.current;
    const mctx = mask?.getContext("2d");
    if (!mask || !mctx) return;
    pushHistory();
    mctx.globalCompositeOperation = "source-over";
    mctx.fillStyle = "#ffffff";
    mctx.fillRect(0, 0, mask.width, mask.height);
    setLayerOpacity(1);
    renderComposite();
  };

  const getCanvasPoint = (e: React.PointerEvent<HTMLCanvasElement>) => {
    const canvas = displayCanvasRef.current;
    if (!canvas) return null;
    const rect = canvas.getBoundingClientRect();
    if (rect.width <= 0 || rect.height <= 0) return null;
    return {
      x: ((e.clientX - rect.left) / rect.width) * canvas.width,
      y: ((e.clientY - rect.top) / rect.height) * canvas.height,
      dispScale: rect.width / canvas.width,
    };
  };

  const stampDab = (x: number, y: number, radiusPx: number) => {
    const mask = maskCanvasRef.current;
    const mctx = mask?.getContext("2d");
    if (!mask || !mctx) return;

    mctx.save();
    mctx.globalCompositeOperation =
      tool === "erase_to_orig" ? "destination-out" : "source-over";

    const innerStop = Math.max(0, Math.min(0.95, 1 - softness));
    const grad = mctx.createRadialGradient(x, y, radiusPx * innerStop, x, y, radiusPx);
    grad.addColorStop(0, "rgba(255,255,255,1)");
    grad.addColorStop(1, "rgba(255,255,255,0)");

    mctx.fillStyle = grad;
    mctx.beginPath();
    mctx.arc(x, y, radiusPx, 0, Math.PI * 2);
    mctx.fill();
    mctx.restore();
  };

  const drawStroke = (
    from: { x: number; y: number },
    to: { x: number; y: number },
    radiusPx: number
  ) => {
    const dx = to.x - from.x;
    const dy = to.y - from.y;
    const dist = Math.hypot(dx, dy);
    const step = Math.max(2, radiusPx * 0.25);
    const steps = Math.max(1, Math.ceil(dist / step));
    for (let i = 0; i <= steps; i++) {
      const t = i / steps;
      stampDab(from.x + dx * t, from.y + dy * t, radiusPx);
    }
    renderComposite();
  };

  const handleCanvasPointerDown = (e: React.PointerEvent<HTMLCanvasElement>) => {
    if (e.button === 1 || (viewport.isSpacePressed && e.button === 0)) {
      return; // let viewport pan
    }
    if (e.button !== 0 || isLoading) return;
    const pt = getCanvasPoint(e);
    if (!pt) return;
    e.preventDefault();
    e.stopPropagation();
    pushHistory();
    isDrawingRef.current = true;
    lastPtRef.current = { x: pt.x, y: pt.y };
    const radiusNative = Math.max(4, brushSize / Math.max(0.1, pt.dispScale) / 2);
    stampDab(pt.x, pt.y, radiusNative);
    renderComposite();
    try {
      e.currentTarget.setPointerCapture(e.pointerId);
    } catch {
      // ignore
    }
  };

  const handleCanvasPointerMove = (e: React.PointerEvent<HTMLCanvasElement>) => {
    const containerRect = viewport.containerRef.current?.getBoundingClientRect();
    if (containerRect) {
      setHoverPos({
        x: e.clientX - containerRect.left,
        y: e.clientY - containerRect.top,
      });
    }
    if (!isDrawingRef.current) return;
    const pt = getCanvasPoint(e);
    if (!pt) return;
    const prev = lastPtRef.current || { x: pt.x, y: pt.y };
    const radiusNative = Math.max(4, brushSize / Math.max(0.1, pt.dispScale) / 2);
    drawStroke(prev, { x: pt.x, y: pt.y }, radiusNative);
    lastPtRef.current = { x: pt.x, y: pt.y };
  };

  const handleCanvasPointerUp = (e: React.PointerEvent<HTMLCanvasElement>) => {
    if (!isDrawingRef.current) return;
    isDrawingRef.current = false;
    lastPtRef.current = null;
    try {
      if (e.currentTarget.hasPointerCapture(e.pointerId)) {
        e.currentTarget.releasePointerCapture(e.pointerId);
      }
    } catch {
      // ignore
    }
  };

  const exportBlendedBytes = useCallback(async (): Promise<Uint8Array | null> => {
    const display = displayCanvasRef.current;
    if (!display || isLoading) return null;
    renderComposite();
    const blob = await new Promise<Blob | null>((resolve) =>
      display.toBlob((b) => resolve(b), "image/png")
    );
    if (!blob) {
      throw new Error(t("images.blend.emptyBlob"));
    }
    return new Uint8Array(await blob.arrayBuffer());
  }, [isLoading, renderComposite, t]);

  const handleApplyLayer = useCallback(async () => {
    const display = displayCanvasRef.current;
    if (!display || isSaving || isLoading) return;
    if (!workspacePath) {
      onError?.(t("images.blend.noWorkspace"));
      return;
    }
    setIsSaving(true);
    try {
      const bytes = await exportBlendedBytes();
      if (!bytes) {
        throw new Error(t("images.blend.emptyBlob"));
      }
      const savedPath = await saveDroppedTempMedia(
        workspacePath,
        `edit_blend_${Date.now()}.png`,
        bytes
      );
      onApplyBlendedImage(savedPath);
    } catch (err) {
      onError?.(t("images.blend.saveErr", { err: String(err) }));
    } finally {
      setIsSaving(false);
    }
  }, [isSaving, isLoading, workspacePath, exportBlendedBytes, onApplyBlendedImage, onError, t]);

  useEffect(() => {
    const isDirty = historyCount > 0 || layerOpacity < 0.999;
    onDirtyChange?.(isDirty);
  }, [historyCount, layerOpacity, onDirtyChange]);

  useImperativeHandle(ref, () => ({
    applyLayer: handleApplyLayer,
    exportBlendedBytes,
  }), [handleApplyLayer, exportBlendedBytes]);

  return (
    <div className="flex-1 min-h-0 h-full w-full flex flex-col rounded-2xl border border-brand-border bg-brand-black overflow-hidden select-none">
      {/* Toolbar */}
      <div className="flex flex-wrap items-center justify-between gap-2 px-3 py-2 shrink-0 border-b border-brand-border bg-brand-card/90">
        <div className="flex flex-wrap items-center gap-2">
          {/* Tool toggle */}
          <div className="inline-flex items-center p-0.5 rounded-lg bg-brand-black border border-brand-border gap-0.5">
            <button
              type="button"
              onClick={() => setTool("erase_to_orig")}
              className={`flex items-center gap-1.5 px-2.5 py-1 rounded-md text-[11px] font-bold transition-colors cursor-pointer ${
                tool === "erase_to_orig"
                  ? "bg-brand-accent text-black"
                  : "text-brand-muted hover:text-white"
              }`}
              title={t("images.blend.eraserTitle")}
            >
              <Eraser className="w-3.5 h-3.5" />
              <span>{t("images.blend.eraser")}</span>
            </button>
            <button
              type="button"
              onClick={() => setTool("restore_result")}
              className={`flex items-center gap-1.5 px-2.5 py-1 rounded-md text-[11px] font-bold transition-colors cursor-pointer ${
                tool === "restore_result"
                  ? "bg-brand-accent text-black"
                  : "text-brand-muted hover:text-white"
              }`}
              title={t("images.blend.restoreTitle")}
            >
              <Brush className="w-3.5 h-3.5" />
              <span>{t("images.blend.restore")}</span>
            </button>
          </div>

          {/* Sliders */}
          <label className="inline-flex items-center gap-1.5 bg-brand-input/50 px-2 py-1 rounded-lg border border-brand-border/60 text-[10px] text-brand-muted">
            <span>{t("images.blend.opacity")}</span>
            <input
              type="range"
              min={0}
              max={1}
              step={0.01}
              value={layerOpacity}
              onChange={(e) => setLayerOpacity(Number(e.target.value))}
              className="w-20 accent-brand-accent cursor-pointer"
            />
            <span className="font-mono text-white w-8 text-right">
              {Math.round(layerOpacity * 100)}%
            </span>
          </label>

          <label className="inline-flex items-center gap-1.5 bg-brand-input/50 px-2 py-1 rounded-lg border border-brand-border/60 text-[10px] text-brand-muted">
            <span>{t("images.blend.size")}</span>
            <input
              type="range"
              min={10}
              max={150}
              value={brushSize}
              onChange={(e) => setBrushSize(Number(e.target.value))}
              className="w-16 accent-brand-accent cursor-pointer"
            />
            <span className="font-mono text-white w-8 text-right">{brushSize}px</span>
          </label>

          <label className="inline-flex items-center gap-1.5 bg-brand-input/50 px-2 py-1 rounded-lg border border-brand-border/60 text-[10px] text-brand-muted">
            <span>{t("images.blend.softness")}</span>
            <input
              type="range"
              min={0}
              max={1}
              step={0.05}
              value={softness}
              onChange={(e) => setSoftness(Number(e.target.value))}
              className="w-14 accent-brand-accent cursor-pointer"
            />
            <span className="font-mono text-white w-7 text-right">
              {Math.round(softness * 100)}%
            </span>
          </label>
        </div>

        <div className="flex flex-wrap items-center gap-1.5">
          <button
            type="button"
            onClick={handleUndo}
            disabled={historyCount === 0}
            title={t("images.blend.undoTitle")}
            className="p-1.5 rounded-lg bg-brand-input hover:bg-brand-border text-brand-muted hover:text-white border border-brand-border disabled:opacity-40 cursor-pointer"
          >
            <Undo2 className="w-3.5 h-3.5" />
          </button>
          <button
            type="button"
            onClick={handleResetLayer}
            title={t("images.blend.resetLayerTitle")}
            className="px-2 py-1 rounded-lg bg-brand-input hover:bg-brand-border text-brand-muted hover:text-white border border-brand-border text-[11px] font-medium flex items-center gap-1 cursor-pointer"
          >
            <Trash2 className="w-3.5 h-3.5" />
            <span className="hidden xl:inline">{t("images.blend.resetLayer")}</span>
          </button>

          <div className="inline-flex items-center rounded-md border border-brand-border bg-brand-input/70 overflow-hidden">
            <button
              type="button"
              onClick={viewport.zoomOut}
              className="px-1.5 py-1 text-brand-muted hover:text-white hover:bg-brand-border/60 cursor-pointer"
              title={t("images.blend.zoomOut")}
            >
              <Minus className="w-3 h-3" />
            </button>
            <button
              type="button"
              onClick={viewport.resetZoom}
              className="px-2 py-1 text-[10px] font-mono text-white hover:text-brand-accent cursor-pointer min-w-[42px]"
              title={t("images.blend.zoomReset")}
            >
              {viewport.zoomPercent}%
            </button>
            <button
              type="button"
              onClick={viewport.zoomIn}
              className="px-1.5 py-1 text-brand-muted hover:text-white hover:bg-brand-border/60 cursor-pointer"
              title={t("images.blend.zoomIn")}
            >
              <Plus className="w-3 h-3" />
            </button>
          </div>
          {viewport.zoom > 1.01 && (
            <button
              type="button"
              onClick={viewport.resetZoom}
              className="p-1 rounded-md border border-brand-border bg-brand-input text-brand-muted hover:text-white cursor-pointer"
              title={t("images.blend.resetView")}
            >
              <RotateCcw className="w-3 h-3" />
            </button>
          )}
          {isSaving && (
            <Loader2 className="w-3.5 h-3.5 animate-spin text-brand-accent" />
          )}
        </div>
      </div>

      {/* Viewport */}
      <div
        ref={viewport.containerRef}
        onWheel={viewport.handleWheel}
        onAuxClick={viewport.handleAuxClick}
        onPointerDown={(e) => {
          viewport.handlePanPointerDown(e);
        }}
        onPointerMove={(e) => {
          viewport.handlePanPointerMove(e);
        }}
        onPointerUp={(e) => {
          viewport.handlePanPointerUp(e);
        }}
        onPointerCancel={(e) => {
          viewport.handlePanPointerUp(e);
        }}
        onPointerLeave={() => setHoverPos(null)}
        className={`relative flex-1 min-h-0 flex items-center justify-center overflow-hidden bg-brand-black/60 ${
          viewport.isPanning
            ? "cursor-grabbing"
            : viewport.isSpacePressed
            ? "cursor-grab"
            : "cursor-crosshair"
        }`}
      >
        {isLoading && (
          <div className="absolute inset-0 z-20 flex items-center justify-center bg-brand-black/70 text-brand-muted gap-2 text-xs">
            <Loader2 className="w-4 h-4 animate-spin text-brand-accent" />
            <span>{t("images.blend.preparing")}</span>
          </div>
        )}

        <div
          style={viewport.stageStyle}
          className="relative shrink-0 rounded-xl overflow-hidden border border-brand-border shadow-2xl"
        >
          <canvas
            ref={displayCanvasRef}
            onPointerDown={handleCanvasPointerDown}
            onPointerMove={handleCanvasPointerMove}
            onPointerUp={handleCanvasPointerUp}
            onPointerCancel={handleCanvasPointerUp}
            onPointerLeave={() => setHoverPos(null)}
            className={`w-full h-full block touch-none ${
              viewport.isSpacePressed || viewport.isPanning
                ? "cursor-grab"
                : "cursor-none"
            }`}
          />
        </div>

        {/* Cursor ring overlay in container screen space (never double-scaled by stageStyle zoom) */}
        {hoverPos && !viewport.isSpacePressed && !viewport.isPanning && (
          <div
            style={{
              left: `${hoverPos.x}px`,
              top: `${hoverPos.y}px`,
              width: `${brushSize}px`,
              height: `${brushSize}px`,
            }}
            className={`pointer-events-none absolute -translate-x-1/2 -translate-y-1/2 rounded-full border-2 shadow-sm ${
              tool === "erase_to_orig"
                ? "border-rose-400 bg-rose-500/15"
                : "border-brand-accent bg-brand-accent/15"
            }`}
          />
        )}
      </div>
    </div>
  );
});

EditLayerBlendCanvas.displayName = "EditLayerBlendCanvas";
