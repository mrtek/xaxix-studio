import React, { useEffect, useRef, useState } from "react";
import { Minus, Plus, RotateCcw, Upload, X } from "lucide-react";
import { useCanvasViewport } from "../hooks/useCanvasViewport";
import { useI18n } from "../i18n";

export interface IdeogramNormalizedBox {
  id: string;
  x: number;
  y: number;
  w: number;
  h: number;
}

export interface IdeogramTextBox extends IdeogramNormalizedBox {
  text: string;
  style: string;
}

export function describeBoxZone(box: Pick<IdeogramNormalizedBox, "x" | "y" | "w" | "h">): string {
  const cx = box.x + box.w / 2;
  const cy = box.y + box.h / 2;
  const v = cy < 0.35 ? "top" : cy > 0.65 ? "bottom" : "middle";
  const h = cx < 0.35 ? "left" : cx > 0.65 ? "right" : "center";
  if (v === "middle" && h === "center") return "center";
  return `${v}-${h}`;
}

export function describeBoxZoneRu(
  box: Pick<IdeogramNormalizedBox, "x" | "y" | "w" | "h">,
  t?: (key: any) => string,
): string {
  const cx = box.x + box.w / 2;
  const cy = box.y + box.h / 2;
  if (!t) return describeBoxZone(box);
  const v =
    cy < 0.35
      ? t("images.ideogramBox.zoneTop")
      : cy > 0.65
      ? t("images.ideogramBox.zoneBottom")
      : t("images.ideogramBox.zoneMiddle");
  const h =
    cx < 0.35
      ? t("images.ideogramBox.zoneLeft")
      : cx > 0.65
      ? t("images.ideogramBox.zoneRight")
      : t("images.ideogramBox.zoneCenter");
  if (v === t("images.ideogramBox.zoneMiddle") && h === t("images.ideogramBox.zoneCenter")) {
    return t("images.ideogramBox.zoneCenter");
  }
  return `${v}-${h}`;
}

interface IdeogramBoxCanvasProps {
  boxes: IdeogramNormalizedBox[];
  onChange: (next: IdeogramNormalizedBox[]) => void;
  maxBoxes: number;
  borderColor?: string;
  badgePrefix?: string;
  aspectRatio?: number; // width / height when no image
  backgroundImageSrc?: string | null;
  naturalWidth?: number;
  naturalHeight?: number;
  enableViewportControls?: boolean;
  onReplaceImage?: () => void;
  onClearImage?: () => void;
  onClearBoxes?: () => void;
  className?: string;
  hintText?: string;
  onCreateBox?: (box: IdeogramNormalizedBox) => void;
}

type DragMode =
  | { kind: "draw"; startX: number; startY: number; currX: number; currY: number }
  | { kind: "move"; boxId: string; offsetX: number; offsetY: number }
  | { kind: "resize"; boxId: string; startX: number; startY: number; orig: IdeogramNormalizedBox };

const MIN_SIZE = 0.05;

export const IdeogramBoxCanvas: React.FC<IdeogramBoxCanvasProps> = ({
  boxes,
  onChange,
  maxBoxes,
  borderColor = "#FFA31A",
  badgePrefix = "",
  aspectRatio = 1,
  backgroundImageSrc = null,
  naturalWidth,
  naturalHeight,
  enableViewportControls = false,
  onReplaceImage,
  onClearImage,
  onClearBoxes,
  className = "",
  hintText,
  onCreateBox,
}) => {
  const { t } = useI18n();
  const stageRef = useRef<HTMLDivElement>(null);
  const [drag, setDrag] = useState<DragMode | null>(null);
  const [imgDims, setImgDims] = useState<{ w: number; h: number }>({
    w: naturalWidth && naturalWidth > 0 ? naturalWidth : 1024,
    h: naturalHeight && naturalHeight > 0 ? naturalHeight : Math.round(1024 / Math.max(0.25, Math.min(4, aspectRatio))),
  });

  useEffect(() => {
    if (naturalWidth && naturalWidth > 0 && naturalHeight && naturalHeight > 0) {
      setImgDims({ w: naturalWidth, h: naturalHeight });
    } else if (!backgroundImageSrc) {
      const safeAr = Math.max(0.25, Math.min(4, aspectRatio));
      setImgDims({ w: Math.round(1000 * safeAr), h: 1000 });
    }
  }, [naturalWidth, naturalHeight, backgroundImageSrc, aspectRatio]);

  const viewport = useCanvasViewport({
    contentWidth: imgDims.w,
    contentHeight: imgDims.h,
    padding: 12,
  });

  const getRel = (clientX: number, clientY: number) => {
    const rect = stageRef.current?.getBoundingClientRect();
    if (!rect || rect.width <= 0 || rect.height <= 0) return { x: 0, y: 0 };
    return {
      x: Math.max(0, Math.min(1, (clientX - rect.left) / rect.width)),
      y: Math.max(0, Math.min(1, (clientY - rect.top) / rect.height)),
    };
  };

  const handleStagePointerDown = (e: React.PointerEvent<HTMLDivElement>) => {
    if (viewport.handlePanPointerDown(e)) return;
    if (e.button !== 0 || boxes.length >= maxBoxes) return;
    e.currentTarget.setPointerCapture(e.pointerId);
    const p = getRel(e.clientX, e.clientY);
    setDrag({ kind: "draw", startX: p.x, startY: p.y, currX: p.x, currY: p.y });
  };

  const handleContainerPointerMove = (e: React.PointerEvent<HTMLDivElement>) => {
    if (viewport.handlePanPointerMove(e)) return;
    if (!drag) return;
    const p = getRel(e.clientX, e.clientY);
    if (drag.kind === "draw") {
      setDrag({ ...drag, currX: p.x, currY: p.y });
    } else if (drag.kind === "move") {
      onChange(
        boxes.map((b) => {
          if (b.id !== drag.boxId) return b;
          const nx = Math.max(0, Math.min(1 - b.w, p.x - drag.offsetX));
          const ny = Math.max(0, Math.min(1 - b.h, p.y - drag.offsetY));
          return { ...b, x: nx, y: ny };
        })
      );
    } else if (drag.kind === "resize") {
      onChange(
        boxes.map((b) => {
          if (b.id !== drag.boxId) return b;
          const nw = Math.max(MIN_SIZE, Math.min(1 - drag.orig.x, p.x - drag.orig.x));
          const nh = Math.max(MIN_SIZE, Math.min(1 - drag.orig.y, p.y - drag.orig.y));
          return { ...b, w: nw, h: nh };
        })
      );
    }
  };

  const handleContainerPointerUp = (e: React.PointerEvent<HTMLDivElement>) => {
    viewport.handlePanPointerUp(e);
    if (!drag) return;
    if (drag.kind === "draw") {
      const x = Math.min(drag.startX, drag.currX);
      const y = Math.min(drag.startY, drag.currY);
      const w = Math.abs(drag.currX - drag.startX);
      const h = Math.abs(drag.currY - drag.startY);
      if (w >= MIN_SIZE && h >= MIN_SIZE && boxes.length < maxBoxes) {
        const created: IdeogramNormalizedBox = {
          id: `box_${Date.now()}_${Math.random().toString(36).slice(2, 6)}`,
          x,
          y,
          w,
          h,
        };
        if (onCreateBox) {
          onCreateBox(created);
        } else {
          onChange([...boxes, created]);
        }
      }
    }
    setDrag(null);
  };

  const draftRect =
    drag?.kind === "draw"
      ? {
          x: Math.min(drag.startX, drag.currX),
          y: Math.min(drag.startY, drag.currY),
          w: Math.abs(drag.currX - drag.startX),
          h: Math.abs(drag.currY - drag.startY),
        }
      : null;

  const canvasBody = (
    <div
      ref={viewport.containerRef}
      onWheel={viewport.handleWheel}
      onAuxClick={viewport.handleAuxClick}
      onPointerDown={(e) => {
        viewport.handlePanPointerDown(e);
      }}
      onPointerMove={handleContainerPointerMove}
      onPointerUp={handleContainerPointerUp}
      onPointerCancel={(e) => {
        viewport.handlePanPointerUp(e);
        setDrag(null);
      }}
      className={`relative flex-1 min-h-0 w-full h-full flex items-center justify-center overflow-hidden bg-brand-black/60 ${
        viewport.isPanning
          ? "cursor-grabbing"
          : viewport.isSpacePressed
          ? "cursor-grab"
          : ""
      } ${enableViewportControls ? "" : className}`}
    >
      <div
        ref={stageRef}
        onPointerDown={handleStagePointerDown}
        style={viewport.stageStyle}
        className={`relative shrink-0 select-none touch-none overflow-hidden rounded-lg border border-brand-border bg-black/50 shadow-2xl ${
          viewport.isPanning
            ? "cursor-grabbing"
            : viewport.isSpacePressed
            ? "cursor-grab"
            : boxes.length < maxBoxes
            ? "cursor-crosshair"
            : "cursor-default"
        }`}
      >
        {backgroundImageSrc && (
          <img
            src={backgroundImageSrc}
            alt={t("images.ideogramBox.imgAlt")}
            draggable={false}
            onLoad={(e) => {
              const el = e.currentTarget;
              if (el.naturalWidth > 0 && el.naturalHeight > 0) {
                setImgDims({ w: el.naturalWidth, h: el.naturalHeight });
              }
            }}
            className="w-full h-full object-fill pointer-events-none block"
          />
        )}

        {boxes.map((b, idx) => (
          <div
            key={b.id}
            onPointerDown={(e) => {
              if (viewport.handlePanPointerDown(e)) return;
              e.stopPropagation();
              if (e.button !== 0) return;
              stageRef.current?.setPointerCapture(e.pointerId);
              const p = getRel(e.clientX, e.clientY);
              setDrag({ kind: "move", boxId: b.id, offsetX: p.x - b.x, offsetY: p.y - b.y });
            }}
            style={{
              left: `${b.x * 100}%`,
              top: `${b.y * 100}%`,
              width: `${b.w * 100}%`,
              height: `${b.h * 100}%`,
              borderColor,
              backgroundColor: `${borderColor}18`,
            }}
            className="absolute border-2 cursor-move group"
          >
            <span
              style={{ backgroundColor: borderColor }}
              className="absolute -top-0.5 -left-0.5 px-1.5 py-0.5 text-[9px] font-black text-black leading-none rounded-br"
            >
              {badgePrefix}
              {idx + 1}
            </span>
            <button
              type="button"
              onPointerDown={(e) => e.stopPropagation()}
              onClick={(e) => {
                e.stopPropagation();
                onChange(boxes.filter((item) => item.id !== b.id));
              }}
              title={t("images.ideogramBox.removeBoxTitle")}
              className="absolute -top-0.5 -right-0.5 w-4 h-4 rounded-bl bg-black/80 text-white hover:bg-rose-600 flex items-center justify-center cursor-pointer"
            >
              <X className="w-2.5 h-2.5" />
            </button>
            <div
              onPointerDown={(e) => {
                if (viewport.handlePanPointerDown(e)) return;
                e.stopPropagation();
                if (e.button !== 0) return;
                stageRef.current?.setPointerCapture(e.pointerId);
                const p = getRel(e.clientX, e.clientY);
                setDrag({ kind: "resize", boxId: b.id, startX: p.x, startY: p.y, orig: b });
              }}
              style={{ backgroundColor: borderColor }}
              title={t("images.ideogramBox.resizeTitle")}
              className="absolute bottom-0 right-0 w-2.5 h-2.5 cursor-nwse-resize"
            />
          </div>
        ))}

        {draftRect && draftRect.w > 0.005 && draftRect.h > 0.005 && (
          <div
            style={{
              left: `${draftRect.x * 100}%`,
              top: `${draftRect.y * 100}%`,
              width: `${draftRect.w * 100}%`,
              height: `${draftRect.h * 100}%`,
              borderColor,
              backgroundColor: `${borderColor}20`,
            }}
            className="absolute border-2 border-dashed pointer-events-none"
          />
        )}
      </div>

      {boxes.length === 0 && !draftRect && hintText && (
        <div className="pointer-events-none absolute bottom-3 left-1/2 -translate-x-1/2 max-w-[90%]">
          <span className="inline-block text-[11px] text-white/90 bg-black/75 backdrop-blur-sm px-3 py-1 rounded-full border border-brand-border/80 whitespace-nowrap">
            {hintText}
          </span>
        </div>
      )}
    </div>
  );

  if (!enableViewportControls) {
    return canvasBody;
  }

  return (
    <div className={`flex-1 min-h-0 flex flex-col rounded-2xl border border-brand-border bg-brand-black overflow-hidden ${className}`}>
      <div className="flex flex-wrap items-center justify-between gap-2 px-3 py-2 shrink-0 border-b border-brand-border bg-brand-card/70">
        <div className="flex items-center gap-2 min-w-0">
          <span className="text-[11px] text-brand-muted truncate">
            t("images.ideogramBox.hintDefault")
          </span>
          {boxes.length > 0 && (
            <button
              type="button"
              onClick={() => (onClearBoxes ? onClearBoxes() : onChange([]))}
              className="px-2 py-0.5 rounded-md bg-brand-input hover:bg-brand-border border border-brand-border text-brand-muted hover:text-white text-[10px] font-semibold cursor-pointer shrink-0"
            >
              {t("images.ideogramBox.clearBoxes")}
            </button>
          )}
        </div>

        <div className="flex items-center gap-1.5 shrink-0">
          <div className="inline-flex items-center rounded-md border border-brand-border bg-brand-input/70 overflow-hidden">
            <button
              type="button"
              onClick={viewport.zoomOut}
              title={t("images.ideogramBox.zoomOut")}
              className="px-1.5 py-1 text-brand-muted hover:text-white hover:bg-brand-border/60 cursor-pointer"
            >
              <Minus className="w-3 h-3" />
            </button>
            <button
              type="button"
              onClick={viewport.resetZoom}
              title={t("images.ideogramBox.zoomResetTitle")}
              className="px-2 py-1 text-[10px] font-mono text-white hover:text-brand-accent cursor-pointer min-w-[42px]"
            >
              {viewport.zoomPercent}%
            </button>
            <button
              type="button"
              onClick={viewport.zoomIn}
              title={t("images.ideogramBox.zoomIn")}
              className="px-1.5 py-1 text-brand-muted hover:text-white hover:bg-brand-border/60 cursor-pointer"
            >
              <Plus className="w-3 h-3" />
            </button>
          </div>
          {viewport.zoom > 1.01 && (
            <button
              type="button"
              onClick={viewport.resetZoom}
              title={t("images.ideogramBox.resetView")}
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
              <span>{t("images.ideogramBox.replace")}</span>
            </button>
          )}
          {onClearImage && (
            <button
              type="button"
              onClick={onClearImage}
              title={t("images.ideogramBox.removeSourceTitle")}
              className="p-1 rounded-md bg-brand-input hover:bg-rose-500/20 border border-brand-border hover:border-rose-500/40 text-brand-muted hover:text-rose-300 cursor-pointer"
            >
              <X className="w-3.5 h-3.5" />
            </button>
          )}
        </div>
      </div>
      {canvasBody}
    </div>
  );
};
