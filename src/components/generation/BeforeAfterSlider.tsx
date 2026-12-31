import React, { useRef, useState, useCallback, useEffect } from "react";
import { Minus, MoveHorizontal, Plus, RotateCcw } from "lucide-react";
import { OutpaintPad } from "../../types/generation";
import { convertFileSrc } from "../../utils/tauri";
import { useI18n } from "../../i18n";

interface BeforeAfterSliderProps {
  beforeSrc: string;
  afterSrc: string;
  beforeLabel?: string;
  afterLabel?: string;
  outpaintPad?: OutpaintPad | null;
  sourceDims?: { width: number; height: number } | null;
  className?: string;
}

const MIN_ZOOM = 1;
const MAX_ZOOM = 4;

export const BeforeAfterSlider: React.FC<BeforeAfterSliderProps> = ({
  beforeSrc,
  afterSrc,
  beforeLabel,
  afterLabel,
  outpaintPad = null,
  sourceDims = null,
  className = "",
}) => {
  const { t } = useI18n();
  const wrapperRef = useRef<HTMLDivElement>(null);
  const containerRef = useRef<HTMLDivElement>(null);
  const [position, setPosition] = useState<number>(50);
  const [isDragging, setIsDragging] = useState<boolean>(false);
  const [afterNatDims, setAfterNatDims] = useState<{ w: number; h: number } | null>(null);
  const [boxSize, setBoxSize] = useState<{ w: number; h: number } | null>(null);

  // Synchronized zoom & pan state for both Before & After layers
  const [zoom, setZoom] = useState<number>(1);
  const [pan, setPan] = useState<{ x: number; y: number }>({ x: 0, y: 0 });
  const [isSpacePressed, setIsSpacePressed] = useState<boolean>(false);
  const [isPanning, setIsPanning] = useState<boolean>(false);

  const panDragRef = useRef<{
    startX: number;
    startY: number;
    origPanX: number;
    origPanY: number;
    pointerId: number;
  } | null>(null);

  useEffect(() => {
    setZoom(1);
    setPan({ x: 0, y: 0 });
  }, [afterSrc]);

  useEffect(() => {
    const isEditable = (target: EventTarget | null) => {
      if (!(target instanceof HTMLElement)) return false;
      const tag = target.tagName;
      return (
        tag === "INPUT" ||
        tag === "TEXTAREA" ||
        tag === "SELECT" ||
        tag === "BUTTON" ||
        target.isContentEditable
      );
    };
    const onKeyDown = (e: KeyboardEvent) => {
      if (e.code === "Space" && !isEditable(e.target)) {
        e.preventDefault();
        if (!e.repeat) {
          setIsSpacePressed(true);
        }
      }
    };
    const onKeyUp = (e: KeyboardEvent) => {
      if (e.code === "Space") setIsSpacePressed(false);
    };
    const onBlur = () => {
      setIsSpacePressed(false);
      panDragRef.current = null;
      setIsPanning(false);
    };
    window.addEventListener("keydown", onKeyDown);
    window.addEventListener("keyup", onKeyUp);
    window.addEventListener("blur", onBlur);
    return () => {
      window.removeEventListener("keydown", onKeyDown);
      window.removeEventListener("keyup", onKeyUp);
      window.removeEventListener("blur", onBlur);
    };
  }, []);

  const recomputeBoxSize = useCallback(() => {
    const wrap = wrapperRef.current;
    if (!wrap || !afterNatDims || afterNatDims.w <= 0 || afterNatDims.h <= 0) return;
    const style = window.getComputedStyle(wrap);
    const padX = (parseFloat(style.paddingLeft) || 0) + (parseFloat(style.paddingRight) || 0);
    const padY = (parseFloat(style.paddingTop) || 0) + (parseFloat(style.paddingBottom) || 0);
    const availW = Math.max(64, wrap.clientWidth - padX);
    const availH = Math.max(64, wrap.clientHeight - padY);
    const scale = Math.min(availW / afterNatDims.w, availH / afterNatDims.h);
    const w = Math.max(1, Math.floor(afterNatDims.w * scale));
    const h = Math.max(1, Math.floor(afterNatDims.h * scale));
    setBoxSize((prev) => (prev && prev.w === w && prev.h === h ? prev : { w, h }));
  }, [afterNatDims]);

  useEffect(() => {
    recomputeBoxSize();
    const wrap = wrapperRef.current;
    if (!wrap || typeof ResizeObserver === "undefined") return;
    const ro = new ResizeObserver(() => recomputeBoxSize());
    ro.observe(wrap);
    return () => ro.disconnect();
  }, [recomputeBoxSize]);

  const clampZoom = (next: number) => Math.max(MIN_ZOOM, Math.min(MAX_ZOOM, next));

  const zoomIn = () => setZoom((z) => clampZoom(Number((z * 1.25).toFixed(3))));
  const zoomOut = () =>
    setZoom((z) => {
      const next = clampZoom(Number((z / 1.25).toFixed(3)));
      if (next <= 1.01) setPan({ x: 0, y: 0 });
      return next;
    });
  const resetZoom = () => {
    setZoom(1);
    setPan({ x: 0, y: 0 });
  };

  const handleWheel = (e: React.WheelEvent<HTMLDivElement>) => {
    e.preventDefault();
    const factor = e.deltaY < 0 ? 1.18 : 1 / 1.18;
    setZoom((z) => {
      const next = clampZoom(Number((z * factor).toFixed(3)));
      if (next <= 1.01) setPan({ x: 0, y: 0 });
      return next;
    });
  };

  const updatePositionFromClientX = useCallback((clientX: number) => {
    const el = containerRef.current;
    if (!el) return;
    const rect = el.getBoundingClientRect();
    if (rect.width <= 0) return;
    const pct = ((clientX - rect.left) / rect.width) * 100;
    setPosition(Math.max(0, Math.min(100, pct)));
  }, []);

  const handleWrapperPointerDown = (e: React.PointerEvent<HTMLDivElement>) => {
    const wantsPan = e.button === 1 || (isSpacePressed && e.button === 0);
    if (!wantsPan) return;
    e.preventDefault();
    e.stopPropagation();
    try {
      e.currentTarget.setPointerCapture(e.pointerId);
    } catch {
      // ignore
    }
    panDragRef.current = {
      startX: e.clientX,
      startY: e.clientY,
      origPanX: pan.x,
      origPanY: pan.y,
      pointerId: e.pointerId,
    };
    setIsPanning(true);
  };

  const handleWrapperPointerMove = (e: React.PointerEvent<HTMLDivElement>) => {
    const st = panDragRef.current;
    if (!st || st.pointerId !== e.pointerId) return;
    e.preventDefault();
    setPan({
      x: st.origPanX + (e.clientX - st.startX),
      y: st.origPanY + (e.clientY - st.startY),
    });
  };

  const handleWrapperPointerUp = (e: React.PointerEvent<HTMLDivElement>) => {
    const st = panDragRef.current;
    if (!st || st.pointerId !== e.pointerId) return;
    panDragRef.current = null;
    setIsPanning(false);
    try {
      if (e.currentTarget.hasPointerCapture(e.pointerId)) {
        e.currentTarget.releasePointerCapture(e.pointerId);
      }
    } catch {
      // ignore
    }
  };

  const handlePointerDown = (e: React.PointerEvent<HTMLDivElement>) => {
    if (e.button === 1 || (isSpacePressed && e.button === 0)) {
      return; // let wrapper handle panning
    }
    e.stopPropagation();
    e.currentTarget.setPointerCapture(e.pointerId);
    setIsDragging(true);
    updatePositionFromClientX(e.clientX);
  };

  const handlePointerMove = (e: React.PointerEvent<HTMLDivElement>) => {
    if (!isDragging) return;
    updatePositionFromClientX(e.clientX);
  };

  const handlePointerUp = (e: React.PointerEvent<HTMLDivElement>) => {
    if (!isDragging) return;
    setIsDragging(false);
    if (e.currentTarget.hasPointerCapture(e.pointerId)) {
      e.currentTarget.releasePointerCapture(e.pointerId);
    }
  };

  const handleKeyDown = (e: React.KeyboardEvent<HTMLDivElement>) => {
    if (e.key === "ArrowLeft") {
      e.preventDefault();
      setPosition((p) => Math.max(0, p - 2));
    } else if (e.key === "ArrowRight") {
      e.preventDefault();
      setPosition((p) => Math.min(100, p + 2));
    }
  };

  return (
    <div
      className={`flex-1 min-h-0 h-full w-full flex flex-col overflow-hidden rounded-2xl border border-brand-border bg-brand-black select-none ${className}`}
    >
      {/* Top compact zoom toolbar */}
      <div className="flex flex-wrap items-center justify-between gap-2 px-3 py-1.5 shrink-0 border-b border-brand-border bg-brand-card/70">
        <span className="text-[11px] text-brand-muted truncate">
          {t("images.beforeAfter.zoomHint")}
        </span>
        <div className="flex items-center gap-1.5 shrink-0">
          <div className="inline-flex items-center rounded-md border border-brand-border bg-brand-input/70 overflow-hidden">
            <button
              type="button"
              onClick={zoomOut}
              disabled={zoom <= MIN_ZOOM + 0.01}
              title={t("images.beforeAfter.zoomOut")}
              className="px-1.5 py-1 text-brand-muted hover:text-white hover:bg-brand-border/60 disabled:opacity-40 cursor-pointer"
            >
              <Minus className="w-3 h-3" />
            </button>
            <button
              type="button"
              onClick={resetZoom}
              title={t("images.beforeAfter.zoomReset100")}
              className="px-2 py-1 text-[10px] font-mono text-white hover:text-brand-accent cursor-pointer min-w-[44px]"
            >
              {Math.round(zoom * 100)}%
            </button>
            <button
              type="button"
              onClick={zoomIn}
              disabled={zoom >= MAX_ZOOM - 0.01}
              title={t("images.beforeAfter.zoomIn")}
              className="px-1.5 py-1 text-brand-muted hover:text-white hover:bg-brand-border/60 disabled:opacity-40 cursor-pointer"
            >
              <Plus className="w-3 h-3" />
            </button>
          </div>
          {zoom > 1.01 && (
            <button
              type="button"
              onClick={resetZoom}
              title={t("images.beforeAfter.resetView")}
              className="p-1 rounded-md border border-brand-border bg-brand-input text-brand-muted hover:text-white cursor-pointer"
            >
              <RotateCcw className="w-3 h-3" />
            </button>
          )}
        </div>
      </div>

      {/* Synchronized zoomed & panned comparison viewport */}
      <div
        ref={wrapperRef}
        onWheel={handleWheel}
        onAuxClick={(e) => {
          if (e.button === 1) e.preventDefault();
        }}
        onPointerDown={handleWrapperPointerDown}
        onPointerMove={handleWrapperPointerMove}
        onPointerUp={handleWrapperPointerUp}
        onPointerCancel={handleWrapperPointerUp}
        onDoubleClick={resetZoom}
        className={`relative flex-1 min-h-0 w-full flex items-center justify-center overflow-hidden p-3 bg-brand-black/60 ${
          isPanning
            ? "cursor-grabbing"
            : isSpacePressed
            ? "cursor-grab"
            : "cursor-default"
        }`}
      >
        <div
          ref={containerRef}
          role="slider"
          tabIndex={0}
          aria-label={t("images.beforeAfter.ariaLabel")}
          aria-valuemin={0}
          aria-valuemax={100}
          aria-valuenow={Math.round(position)}
          onPointerDown={handlePointerDown}
          onPointerMove={handlePointerMove}
          onPointerUp={handlePointerUp}
          onPointerCancel={handlePointerUp}
          onKeyDown={handleKeyDown}
          style={{
            ...(boxSize ? { width: `${boxSize.w}px`, height: `${boxSize.h}px` } : {}),
            transform: `translate(${pan.x}px, ${pan.y}px) scale(${zoom})`,
            transformOrigin: "center center",
          }}
          className={`relative flex items-center justify-center shrink-0 rounded-xl overflow-hidden border border-brand-border bg-brand-black shadow-2xl touch-none focus-visible:outline-none focus-visible:ring-2 focus-visible:ring-brand-accent ${
            isPanning
              ? "cursor-grabbing"
              : isSpacePressed
              ? "cursor-grab"
              : "cursor-ew-resize"
          }`}
        >
          {/* After image (base layer, determines exact aspect ratio box) */}
          <img
            src={convertFileSrc(afterSrc)}
            alt={afterLabel ?? t("images.beforeAfter.after")}
            draggable={false}
            onLoad={(e) => {
              const el = e.currentTarget;
              if (el.naturalWidth > 0 && el.naturalHeight > 0) {
                setAfterNatDims((prev) =>
                  prev && prev.w === el.naturalWidth && prev.h === el.naturalHeight
                    ? prev
                    : { w: el.naturalWidth, h: el.naturalHeight }
                );
              }
            }}
            className={
              boxSize
                ? "w-full h-full object-fill block pointer-events-none select-none"
                : "max-h-full max-w-full object-contain block pointer-events-none select-none"
            }
          />

          {/* Before image (clipped left side) */}
          {(() => {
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
              const totalW = sourceDims.width + outpaintPad.left + outpaintPad.right;
              const totalH = sourceDims.height + outpaintPad.top + outpaintPad.bottom;
              return (
                <div
                  className="absolute inset-0 overflow-hidden pointer-events-none bg-brand-card"
                  style={{ clipPath: `inset(0 ${100 - position}% 0 0)` }}
                >
                  <img
                    src={convertFileSrc(beforeSrc)}
                    alt={beforeLabel ?? t("images.beforeAfter.before")}
                    draggable={false}
                    style={{
                      left: `${(outpaintPad.left / totalW) * 100}%`,
                      top: `${(outpaintPad.top / totalH) * 100}%`,
                      width: `${(sourceDims.width / totalW) * 100}%`,
                      height: `${(sourceDims.height / totalH) * 100}%`,
                    }}
                    className="absolute object-fill block pointer-events-none select-none"
                  />
                </div>
              );
            }
            return (
              <div
                className="absolute inset-0 overflow-hidden pointer-events-none bg-brand-black"
                style={{ clipPath: `inset(0 ${100 - position}% 0 0)` }}
              >
                <img
                  src={convertFileSrc(beforeSrc)}
                  alt={beforeLabel ?? t("images.beforeAfter.before")}
                  draggable={false}
                  className="w-full h-full object-fill block pointer-events-none select-none"
                />
              </div>
            );
          })()}

          {/* Labels */}
          <div className="pointer-events-none absolute top-2.5 left-2.5 px-2 py-0.5 rounded-md bg-brand-black/80 border border-brand-border text-[11px] font-bold text-white backdrop-blur-sm">
            {beforeLabel ?? t("images.beforeAfter.before")}
          </div>
          <div className="pointer-events-none absolute top-2.5 right-2.5 px-2 py-0.5 rounded-md bg-brand-black/80 border border-brand-accent/60 text-[11px] font-bold text-brand-accent backdrop-blur-sm">
            {afterLabel ?? t("images.beforeAfter.after")}
          </div>

          {/* Vertical divider line & draggable handle */}
          <div
            className="pointer-events-none absolute top-0 bottom-0 w-0.5 bg-brand-accent shadow-[0_0_12px_rgb(var(--brand-accent)/0.8)]"
            style={{ left: `${position}%`, transform: "translateX(-50%)" }}
          >
            <div className="absolute top-1/2 left-1/2 -translate-x-1/2 -translate-y-1/2 w-8 h-8 rounded-full bg-brand-accent text-black border-2 border-brand-black shadow-lg flex items-center justify-center">
              <MoveHorizontal className="w-4 h-4" />
            </div>
          </div>
        </div>
      </div>
    </div>
  );
};
