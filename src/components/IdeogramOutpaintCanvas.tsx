import React, { useEffect, useRef, useState } from "react";
import { Minus, Plus, RotateCcw, Upload, X } from "lucide-react";
import { useCanvasViewport } from "../hooks/useCanvasViewport";
import { useI18n } from "../i18n";

export interface OutpaintPadState {
  pad_left: number;
  pad_right: number;
  pad_top: number;
  pad_bottom: number;
  rotate_deg: number;
}

type DragEdge =
  | "left"
  | "right"
  | "top"
  | "bottom"
  | "top-left"
  | "top-right"
  | "bottom-left"
  | "bottom-right"
  | "move";

interface IdeogramOutpaintCanvasProps {
  baseImageSrc: string;
  srcWidth: number;
  srcHeight: number;
  outCanvasW: number;
  outCanvasH: number;
  outWidth: number;
  outHeight: number;
  pad: OutpaintPadState;
  onPadChange?: (next: OutpaintPadState) => void;
  allowRotation?: boolean;
  onReplaceImage?: () => void;
  onClearImage?: () => void;
}

const MAX_PAD = 1024;
const snap8 = (val: number, maxVal = MAX_PAD) =>
  Math.max(0, Math.min(maxVal, Math.round(val / 8) * 8));

export const IdeogramOutpaintCanvas: React.FC<IdeogramOutpaintCanvasProps> = ({
  baseImageSrc,
  srcWidth,
  srcHeight,
  outCanvasW,
  outCanvasH,
  outWidth,
  outHeight,
  pad,
  onPadChange,
  allowRotation = true,
  onReplaceImage,
  onClearImage,
}) => {
  const { t } = useI18n();
  const viewport = useCanvasViewport({
    contentWidth: outCanvasW,
    contentHeight: outCanvasH,
    padding: 28,
  });

  const stageRef = useRef<HTMLDivElement | null>(null);
  const outCanvasWRef = useRef(outCanvasW);
  outCanvasWRef.current = outCanvasW;
  const [draggingEdge, setDraggingEdge] = useState<DragEdge | null>(null);
  const dragStateRef = useRef<{
    edge: DragEdge;
    startX: number;
    startY: number;
    startPad: OutpaintPadState;
    baseOutW: number;
    baseOutH: number;
    scale: number;
  } | null>(null);

  const effectiveRotate = allowRotation ? pad.rotate_deg : 0;
  const leftPct =
    ((pad.pad_left + (outCanvasW - pad.pad_left - pad.pad_right - srcWidth) / 2) /
      outCanvasW) *
    100;
  const topPct =
    ((pad.pad_top + (outCanvasH - pad.pad_top - pad.pad_bottom - srcHeight) / 2) /
      outCanvasH) *
    100;
  const widthPct = (srcWidth / outCanvasW) * 100;
  const heightPct = (srcHeight / outCanvasH) * 100;

  const hasAnyPad =
    pad.pad_left > 0 || pad.pad_right > 0 || pad.pad_top > 0 || pad.pad_bottom > 0;

  const startDrag = (edge: DragEdge) => (e: React.PointerEvent) => {
    if (!onPadChange) return;
    // Let middle-mouse and Space+LeftDrag pan the viewport instead of dragging edges.
    if (e.button !== 0 || viewport.isSpacePressed) return;
    if (edge === "move" && !hasAnyPad) return;

    e.preventDefault();
    e.stopPropagation();

    const rect = stageRef.current?.getBoundingClientRect();
    const scale = rect && rect.width > 0 ? rect.width / outCanvasW : 1;

    dragStateRef.current = {
      edge,
      startX: e.clientX,
      startY: e.clientY,
      startPad: { ...pad },
      baseOutW: outCanvasW,
      baseOutH: outCanvasH,
      scale,
    };
    setDraggingEdge(edge);
  };

  useEffect(() => {
    if (!draggingEdge || !onPadChange) return;

    const handleMove = (e: PointerEvent) => {
      const st = dragStateRef.current;
      if (!st || st.scale <= 0) return;

      const liveRect = stageRef.current?.getBoundingClientRect();
      const liveScale =
        liveRect && liveRect.width > 0 && outCanvasWRef.current > 0
          ? Math.max(0.05, liveRect.width / outCanvasWRef.current)
          : st.scale;
      const effectiveScale = (st.scale + liveScale) * 0.5;
      const dx = (e.clientX - st.startX) / effectiveScale;
      const dy = (e.clientY - st.startY) / effectiveScale;

      let pad_left = st.startPad.pad_left;
      let pad_right = st.startPad.pad_right;
      let pad_top = st.startPad.pad_top;
      let pad_bottom = st.startPad.pad_bottom;

      if (st.edge === "move") {
        const totalX = st.startPad.pad_left + st.startPad.pad_right;
        const totalY = st.startPad.pad_top + st.startPad.pad_bottom;
        if (totalX > 0) {
          pad_left = snap8(st.startPad.pad_left + dx, totalX);
          pad_right = Math.max(0, totalX - pad_left);
        }
        if (totalY > 0) {
          pad_top = snap8(st.startPad.pad_top + dy, totalY);
          pad_bottom = Math.max(0, totalY - pad_top);
        }
      } else {
        if (
          st.edge === "left" ||
          st.edge === "top-left" ||
          st.edge === "bottom-left"
        ) {
          pad_left = snap8(st.startPad.pad_left - dx);
        }
        if (
          st.edge === "right" ||
          st.edge === "top-right" ||
          st.edge === "bottom-right"
        ) {
          pad_right = snap8(st.startPad.pad_right + dx);
        }
        if (
          st.edge === "top" ||
          st.edge === "top-left" ||
          st.edge === "top-right"
        ) {
          pad_top = snap8(st.startPad.pad_top - dy);
        }
        if (
          st.edge === "bottom" ||
          st.edge === "bottom-left" ||
          st.edge === "bottom-right"
        ) {
          pad_bottom = snap8(st.startPad.pad_bottom + dy);
        }
      }

      onPadChange({
        pad_left,
        pad_right,
        pad_top,
        pad_bottom,
        rotate_deg: st.startPad.rotate_deg,
      });
    };

    const handleUp = () => {
      dragStateRef.current = null;
      setDraggingEdge(null);
    };

    window.addEventListener("pointermove", handleMove);
    window.addEventListener("pointerup", handleUp);
    window.addEventListener("pointercancel", handleUp);
    return () => {
      window.removeEventListener("pointermove", handleMove);
      window.removeEventListener("pointerup", handleUp);
      window.removeEventListener("pointercancel", handleUp);
    };
  }, [draggingEdge, onPadChange]);

  return (
    <div className="flex-1 min-h-0 flex flex-col rounded-2xl border border-brand-border bg-brand-black overflow-hidden">
      <div className="flex flex-wrap items-center justify-between gap-2 px-3 py-2 shrink-0 border-b border-brand-border bg-brand-card/70">
        <div className="flex items-center gap-2 min-w-0">
          <span
            className="text-[11px] text-brand-muted truncate"
            title={t("images.ideogramOutpaint.hintTitle")}
          >
            {t("images.ideogramOutpaint.hintShort")}
          </span>
          <span className="text-[10px] font-mono px-1.5 py-0.5 rounded bg-brand-input border border-brand-border text-brand-accent shrink-0">
            {outWidth}×{outHeight}
          </span>
        </div>

        <div className="flex items-center gap-1.5 shrink-0">
          <div className="inline-flex items-center rounded-md border border-brand-border bg-brand-input/70 overflow-hidden">
            <button
              type="button"
              onClick={viewport.zoomOut}
              title={t("images.ideogramOutpaint.zoomOut")}
              className="px-1.5 py-1 text-brand-muted hover:text-white hover:bg-brand-border/60 cursor-pointer"
            >
              <Minus className="w-3 h-3" />
            </button>
            <button
              type="button"
              onClick={viewport.resetZoom}
              title={t("images.ideogramOutpaint.zoomResetTitle")}
              className="px-2 py-1 text-[10px] font-mono text-white hover:text-brand-accent cursor-pointer min-w-[42px]"
            >
              {viewport.zoomPercent}%
            </button>
            <button
              type="button"
              onClick={viewport.zoomIn}
              title={t("images.ideogramOutpaint.zoomIn")}
              className="px-1.5 py-1 text-brand-muted hover:text-white hover:bg-brand-border/60 cursor-pointer"
            >
              <Plus className="w-3 h-3" />
            </button>
          </div>
          {viewport.zoom > 1.01 && (
            <button
              type="button"
              onClick={viewport.resetZoom}
              title={t("images.ideogramOutpaint.resetView")}
              className="p-1 rounded-md border border-brand-border bg-brand-input text-brand-muted hover:text-white cursor-pointer"
            >
              <RotateCcw className="w-3 h-3" />
            </button>
          )}
          {onReplaceImage && (
            <button
              type="button"
              onClick={onReplaceImage}
              className="px-2 py-1 rounded-md bg-brand-input hover:bg-brand-border border border-brand-border text-brand-muted hover:text-white text-[10px] font-semibold flex items-center gap-1 cursor-pointer"
            >
              <Upload className="w-3 h-3" />
              <span>{t("images.ideogramOutpaint.replace")}</span>
            </button>
          )}
          {onClearImage && (
            <button
              type="button"
              onClick={onClearImage}
              title={t("images.ideogramOutpaint.removeSourceTitle")}
              className="p-1 rounded-md bg-brand-input hover:bg-rose-500/20 border border-brand-border hover:border-rose-500/40 text-brand-muted hover:text-rose-300 cursor-pointer"
            >
              <X className="w-3.5 h-3.5" />
            </button>
          )}
        </div>
      </div>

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
        className={`relative flex-1 min-h-0 flex items-center justify-center overflow-hidden bg-brand-black/60 ${
          viewport.isPanning
            ? "cursor-grabbing"
            : viewport.isSpacePressed
            ? "cursor-grab"
            : "cursor-default"
        }`}
      >
        <div
          ref={stageRef}
          style={{
            ...viewport.stageStyle,
            backgroundColor: "#808080",
          }}
          className="relative shrink-0 rounded-xl border-2 border-dashed border-brand-accent/85 shadow-2xl select-none overflow-visible"
        >
          <div className="relative w-full h-full overflow-hidden rounded-[10px]">
            <img
              src={baseImageSrc}
              alt={t("images.ideogramOutpaint.previewAlt")}
              draggable={false}
              onPointerDown={startDrag("move")}
              style={{
                position: "absolute",
                left: `${leftPct}%`,
                top: `${topPct}%`,
                width: `${widthPct}%`,
                height: `${heightPct}%`,
                transform: `rotate(${effectiveRotate}deg)`,
                transformOrigin: "center center",
              }}
              className={`select-none object-fill ring-1 ring-dashed ring-brand-accent/80 ${
                onPadChange && hasAnyPad && !viewport.isSpacePressed
                  ? "cursor-move"
                  : "pointer-events-none"
              }`}
              title={
                onPadChange && hasAnyPad
                  ? t("images.ideogramOutpaint.dragPhotoHint")
                  : undefined
              }
            />

            {/* Padding badges on non-zero sides */}
            {pad.pad_left > 0 && (
              <span className="pointer-events-none absolute left-1.5 top-1/2 -translate-y-1/2 px-1.5 py-0.5 rounded bg-black/75 border border-brand-accent/50 text-[10px] font-mono text-brand-accent">
                +{pad.pad_left}px
              </span>
            )}
            {pad.pad_right > 0 && (
              <span className="pointer-events-none absolute right-1.5 top-1/2 -translate-y-1/2 px-1.5 py-0.5 rounded bg-black/75 border border-brand-accent/50 text-[10px] font-mono text-brand-accent">
                +{pad.pad_right}px
              </span>
            )}
            {pad.pad_top > 0 && (
              <span className="pointer-events-none absolute top-1.5 left-1/2 -translate-x-1/2 px-1.5 py-0.5 rounded bg-black/75 border border-brand-accent/50 text-[10px] font-mono text-brand-accent">
                +{pad.pad_top}px
              </span>
            )}
            {pad.pad_bottom > 0 && (
              <span className="pointer-events-none absolute bottom-1.5 left-1/2 -translate-x-1/2 px-1.5 py-0.5 rounded bg-black/75 border border-brand-accent/50 text-[10px] font-mono text-brand-accent">
                +{pad.pad_bottom}px
              </span>
            )}
          </div>

          {/* Interactive resize handles */}
          {onPadChange && !viewport.isSpacePressed && (
            <>
              <div
                onPointerDown={startDrag("top")}
                title={t("images.ideogramOutpaint.expandTop")}
                className="absolute -top-2 left-6 right-6 h-4 cursor-ns-resize flex items-center justify-center group"
              >
                <span className="w-10 h-1.5 rounded-full bg-brand-accent/90 group-hover:bg-white shadow" />
              </div>
              <div
                onPointerDown={startDrag("bottom")}
                title={t("images.ideogramOutpaint.expandBottom")}
                className="absolute -bottom-2 left-6 right-6 h-4 cursor-ns-resize flex items-center justify-center group"
              >
                <span className="w-10 h-1.5 rounded-full bg-brand-accent/90 group-hover:bg-white shadow" />
              </div>
              <div
                onPointerDown={startDrag("left")}
                title={t("images.ideogramOutpaint.expandLeft")}
                className="absolute -left-2 top-6 bottom-6 w-4 cursor-ew-resize flex items-center justify-center group"
              >
                <span className="h-10 w-1.5 rounded-full bg-brand-accent/90 group-hover:bg-white shadow" />
              </div>
              <div
                onPointerDown={startDrag("right")}
                title={t("images.ideogramOutpaint.expandRight")}
                className="absolute -right-2 top-6 bottom-6 w-4 cursor-ew-resize flex items-center justify-center group"
              >
                <span className="h-10 w-1.5 rounded-full bg-brand-accent/90 group-hover:bg-white shadow" />
              </div>

              <div
                onPointerDown={startDrag("top-left")}
                className="absolute -top-2 -left-2 w-4 h-4 rounded-full bg-brand-accent border-2 border-black cursor-nwse-resize shadow hover:bg-white"
              />
              <div
                onPointerDown={startDrag("top-right")}
                className="absolute -top-2 -right-2 w-4 h-4 rounded-full bg-brand-accent border-2 border-black cursor-nesw-resize shadow hover:bg-white"
              />
              <div
                onPointerDown={startDrag("bottom-left")}
                className="absolute -bottom-2 -left-2 w-4 h-4 rounded-full bg-brand-accent border-2 border-black cursor-nesw-resize shadow hover:bg-white"
              />
              <div
                onPointerDown={startDrag("bottom-right")}
                className="absolute -bottom-2 -right-2 w-4 h-4 rounded-full bg-brand-accent border-2 border-black cursor-nwse-resize shadow hover:bg-white"
              />
            </>
          )}
        </div>
      </div>
    </div>
  );
};
