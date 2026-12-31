import React, { useEffect, useRef, useState } from "react";
import {
  AlignCenter,
  AlignLeft,
  AlignRight,
  Eye,
  EyeOff,
  Grid,
  Magnet,
  Minus,
  Plus,
  RotateCcw,
  Trash2,
  Type,
  Upload,
  X,
} from "lucide-react";
import { describeBoxZoneRu } from "./IdeogramBoxCanvas";
import { useCanvasViewport } from "../hooks/useCanvasViewport";
import type { AspectRatio } from "../types/prompt";
import { useI18n } from "../i18n";

export type IdeogramTextAlign = "left" | "center" | "right";
export type IdeogramFontStyle =
  | "auto"
  | "sans"
  | "serif"
  | "display"
  | "script"
  | "neon"
  | "vintage"
  | "mono";
export type IdeogramFontSize = "s" | "m" | "l" | "xl";
export type IdeogramTextEffect =
  | "none"
  | "shadow"
  | "outline"
  | "neon_glow"
  | "metallic"
  | "3d";

export type IdeogramTextAction = "add" | "replace" | "remove";

export const EDIT_BOX_COLORS = ["#FF2A2A", "#00E5FF", "#00FF66", "#FFEA00"] as const;

export interface IdeogramFullTextBox {
  id: string;
  x: number;
  y: number;
  w: number;
  h: number;
  text: string;
  style: string;
  align?: IdeogramTextAlign;
  font_style?: IdeogramFontStyle;
  font_size?: IdeogramFontSize;
  color_hex?: string;
  effect?: IdeogramTextEffect;
  action?: IdeogramTextAction;
}

interface IdeogramTextLayoutEditorProps {
  aspectRatio: AspectRatio;
  boxes: IdeogramFullTextBox[];
  onChange: (next: IdeogramFullTextBox[]) => void;
  backgroundImageSrc?: string | null;
  onClose: () => void;
  mode?: "txt2img" | "edit";
  imageNaturalRatio?: number | null;
  imageNaturalDims?: { width: number; height: number } | null;
  hideCloseButton?: boolean;
  onReplaceImage?: () => void;
  onClearImage?: () => void;
}

const MAX_BOXES = 4;
const MIN_SIZE = 0.06;
const GRID_STEP = 0.05;
const SNAP_THRESHOLD = 0.018;

const FONT_OPTIONS: Array<{ value: IdeogramFontStyle; label: string }> = [
  { value: "auto", label: "images.ideogramText.fontAuto" },
  { value: "sans", label: "images.ideogramText.fontSans" },
  { value: "serif", label: "images.ideogramText.fontSerif" },
  { value: "display", label: "images.ideogramText.fontDisplay" },
  { value: "script", label: "images.ideogramText.fontScript" },
  { value: "neon", label: "images.ideogramText.fontNeon" },
  { value: "vintage", label: "images.ideogramText.fontVintage" },
  { value: "mono", label: "images.ideogramText.fontMono" },
];

const EFFECT_OPTIONS: Array<{ value: IdeogramTextEffect; label: string }> = [
  { value: "none", label: "images.ideogramText.fxNone" },
  { value: "shadow", label: "images.ideogramText.fxShadow" },
  { value: "outline", label: "images.ideogramText.fxOutline" },
  { value: "neon_glow", label: "images.ideogramText.fxNeonGlow" },
  { value: "metallic", label: "images.ideogramText.fxMetallic" },
  { value: "3d", label: "images.ideogramText.fx3d" },
];

const SIZE_OPTIONS: Array<{ value: IdeogramFontSize; label: string; title: string; cls: string }> = [
  { value: "s", label: "S", title: "images.ideogramText.sizeS", cls: "text-xs" },
  { value: "m", label: "M", title: "images.ideogramText.sizeM", cls: "text-sm" },
  { value: "l", label: "L", title: "images.ideogramText.sizeL", cls: "text-lg" },
  { value: "xl", label: "XL", title: "images.ideogramText.sizeXL", cls: "text-2xl" },
];

function aspectToNumber(ar: AspectRatio): number {
  switch (ar) {
    case "16:9":
      return 16 / 9;
    case "9:16":
      return 9 / 16;
    case "4:3":
      return 4 / 3;
    case "3:4":
      return 3 / 4;
    case "3:2":
      return 3 / 2;
    case "2:3":
      return 2 / 3;
    case "21:9":
      return 21 / 9;
    default:
      return 1;
  }
}

function getPreviewFontStyle(font?: IdeogramFontStyle): React.CSSProperties {
  switch (font) {
    case "serif":
      return { fontFamily: "Georgia, 'Times New Roman', serif" };
    case "display":
      return { fontFamily: "Impact, 'Arial Black', sans-serif", letterSpacing: "0.04em", fontWeight: 900 };
    case "script":
      return { fontFamily: "'Segoe Script', 'Brush Script MT', cursive", fontStyle: "italic" };
    case "neon":
      return { fontFamily: "'Segoe UI', sans-serif", letterSpacing: "0.1em", fontWeight: 700, textTransform: "uppercase" };
    case "vintage":
      return { fontFamily: "Georgia, serif", letterSpacing: "0.06em", fontWeight: 700 };
    case "mono":
      return { fontFamily: "'Cascadia Code', Consolas, monospace" };
    case "sans":
    default:
      return { fontFamily: "'Segoe UI', system-ui, sans-serif", fontWeight: 700 };
  }
}

function getPreviewEffectStyle(effect?: IdeogramTextEffect, color = "#FFFFFF"): React.CSSProperties {
  switch (effect) {
    case "shadow":
      return { textShadow: "0 3px 10px rgba(0,0,0,0.9)" };
    case "outline":
      return { WebkitTextStroke: "1px #000000", textShadow: "0 1px 2px #000" };
    case "neon_glow":
      return { textShadow: `0 0 8px ${color}, 0 0 18px ${color}` };
    case "metallic":
      return {
        color: "#F6D365",
        textShadow: "0 2px 6px rgba(0,0,0,0.85), 0 0 2px #FFF3B0",
      };
    case "3d":
      return { textShadow: "1px 1px 0 #111, 2px 2px 0 #111, 3px 3px 0 #000, 4px 4px 8px rgba(0,0,0,0.75)" };
    default:
      return {};
  }
}

type DragState =
  | { kind: "draw"; startX: number; startY: number; currX: number; currY: number }
  | { kind: "move"; id: string; offsetX: number; offsetY: number }
  | { kind: "resize"; id: string; orig: IdeogramFullTextBox };

export const IdeogramTextLayoutEditor: React.FC<IdeogramTextLayoutEditorProps> = ({
  aspectRatio,
  boxes,
  onChange,
  backgroundImageSrc,
  onClose,
  mode = "txt2img",
  imageNaturalRatio = null,
  imageNaturalDims = null,
  hideCloseButton = false,
  onReplaceImage,
  onClearImage,
}) => {
  const { t } = useI18n();
  const isEditMode = mode === "edit";
  const [loadedImgDims, setLoadedImgDims] = useState<{ width: number; height: number } | null>(null);
  const arFallback =
    isEditMode && imageNaturalRatio && imageNaturalRatio > 0
      ? imageNaturalRatio
      : aspectToNumber(aspectRatio);
  const effContentW =
    isEditMode && imageNaturalDims && imageNaturalDims.width > 0
      ? imageNaturalDims.width
      : isEditMode && loadedImgDims && loadedImgDims.width > 0
      ? loadedImgDims.width
      : Math.round(arFallback * 1000);
  const effContentH =
    isEditMode && imageNaturalDims && imageNaturalDims.height > 0
      ? imageNaturalDims.height
      : isEditMode && loadedImgDims && loadedImgDims.height > 0
      ? loadedImgDims.height
      : 1000;
  const viewport = useCanvasViewport({
    contentWidth: effContentW,
    contentHeight: effContentH,
    padding: 12,
  });
  const canvasRef = useRef<HTMLDivElement>(null);
  const [selectedId, setSelectedId] = useState<string | null>(() => boxes[0]?.id ?? null);
  const [showGrid, setShowGrid] = useState(true);
  const [snapEnabled, setSnapEnabled] = useState(true);
  const [showBgImage, setShowBgImage] = useState(Boolean(backgroundImageSrc));
  const prevBgRef = useRef<string | null | undefined>(backgroundImageSrc);
  useEffect(() => {
    if (backgroundImageSrc && backgroundImageSrc !== prevBgRef.current) {
      setShowBgImage(true);
    }
    prevBgRef.current = backgroundImageSrc;
  }, [backgroundImageSrc]);
  const [drag, setDrag] = useState<DragState | null>(null);
  const [guideX, setGuideX] = useState(false);
  const [guideY, setGuideY] = useState(false);

  const selectedBox = boxes.find((b) => b.id === selectedId) || boxes[0] || null;

  const snapScalar = (val: number): number => {
    if (!snapEnabled) return val;
    const grid = Math.round(val / GRID_STEP) * GRID_STEP;
    return Math.abs(val - grid) <= SNAP_THRESHOLD ? grid : val;
  };

  const getRel = (clientX: number, clientY: number) => {
    const rect = canvasRef.current?.getBoundingClientRect();
    if (!rect || rect.width <= 0 || rect.height <= 0) return { x: 0, y: 0 };
    return {
      x: Math.max(0, Math.min(1, (clientX - rect.left) / rect.width)),
      y: Math.max(0, Math.min(1, (clientY - rect.top) / rect.height)),
    };
  };

  const updateSelected = (patch: Partial<IdeogramFullTextBox>) => {
    if (!selectedBox) return;
    onChange(boxes.map((b) => (b.id === selectedBox.id ? { ...b, ...patch } : b)));
  };

  const addDefaultBox = () => {
    if (boxes.length >= MAX_BOXES) return;
    const offset = boxes.length * 0.06;
    const created: IdeogramFullTextBox = {
      id: `txt_${Date.now()}_${Math.random().toString(36).slice(2, 6)}`,
      x: 0.15,
      y: Math.min(0.75, 0.12 + offset),
      w: 0.7,
      h: 0.16,
      text: "",
      style: "",
      align: "center",
      font_style: "auto",
      font_size: boxes.length === 0 ? "xl" : "l",
      color_hex: "#FFFFFF",
      effect: "none",
    };
    onChange([...boxes, created]);
    setSelectedId(created.id);
  };

  const handlePointerDownBg = (e: React.PointerEvent<HTMLDivElement>) => {
    if (viewport.handlePanPointerDown(e)) return;
    if (e.button !== 0 || boxes.length >= MAX_BOXES) return;
    e.currentTarget.setPointerCapture(e.pointerId);
    const p = getRel(e.clientX, e.clientY);
    setDrag({ kind: "draw", startX: p.x, startY: p.y, currX: p.x, currY: p.y });
  };

  const handlePointerMove = (e: React.PointerEvent<HTMLDivElement>) => {
    if (viewport.handlePanPointerMove(e)) return;
    if (!drag) return;
    const p = getRel(e.clientX, e.clientY);
    if (drag.kind === "draw") {
      setDrag({ ...drag, currX: p.x, currY: p.y });
      return;
    }
    if (drag.kind === "move") {
      let nextGuideX = false;
      let nextGuideY = false;
      onChange(
        boxes.map((b) => {
          if (b.id !== drag.id) return b;
          let nx = Math.max(0, Math.min(1 - b.w, p.x - drag.offsetX));
          let ny = Math.max(0, Math.min(1 - b.h, p.y - drag.offsetY));
          if (snapEnabled) {
            const cx = nx + b.w / 2;
            const cy = ny + b.h / 2;
            if (Math.abs(cx - 0.5) <= SNAP_THRESHOLD) {
              nx = 0.5 - b.w / 2;
              nextGuideX = true;
            } else {
              nx = Math.max(0, Math.min(1 - b.w, snapScalar(nx)));
            }
            if (Math.abs(cy - 0.5) <= SNAP_THRESHOLD) {
              ny = 0.5 - b.h / 2;
              nextGuideY = true;
            } else {
              ny = Math.max(0, Math.min(1 - b.h, snapScalar(ny)));
            }
          }
          return { ...b, x: nx, y: ny };
        })
      );
      setGuideX(nextGuideX);
      setGuideY(nextGuideY);
      return;
    }
    if (drag.kind === "resize") {
      let nextGuideX = false;
      let nextGuideY = false;
      onChange(
        boxes.map((b) => {
          if (b.id !== drag.id) return b;
          let right = Math.max(drag.orig.x + MIN_SIZE, Math.min(1, p.x));
          let bottom = Math.max(drag.orig.y + MIN_SIZE, Math.min(1, p.y));
          if (snapEnabled) {
            if (Math.abs(right - 0.5) <= SNAP_THRESHOLD) {
              right = 0.5;
              nextGuideX = true;
            } else {
              right = snapScalar(right);
            }
            if (Math.abs(bottom - 0.5) <= SNAP_THRESHOLD) {
              bottom = 0.5;
              nextGuideY = true;
            } else {
              bottom = snapScalar(bottom);
            }
          }
          return {
            ...b,
            w: Math.max(MIN_SIZE, Math.min(1 - drag.orig.x, right - drag.orig.x)),
            h: Math.max(MIN_SIZE, Math.min(1 - drag.orig.y, bottom - drag.orig.y)),
          };
        })
      );
      setGuideX(nextGuideX);
      setGuideY(nextGuideY);
    }
  };

  const handlePointerUp = (e: React.PointerEvent<HTMLDivElement>) => {
    viewport.handlePanPointerUp(e);
    if (!drag) return;
    if (drag.kind === "draw") {
      const x = snapScalar(Math.min(drag.startX, drag.currX));
      const y = snapScalar(Math.min(drag.startY, drag.currY));
      const w = Math.abs(drag.currX - drag.startX);
      const h = Math.abs(drag.currY - drag.startY);
      if (w >= MIN_SIZE && h >= MIN_SIZE && boxes.length < MAX_BOXES) {
        const created: IdeogramFullTextBox = {
          id: `txt_${Date.now()}_${Math.random().toString(36).slice(2, 6)}`,
          x: Math.max(0, Math.min(1 - MIN_SIZE, x)),
          y: Math.max(0, Math.min(1 - MIN_SIZE, y)),
          w: Math.min(1 - x, w),
          h: Math.min(1 - y, h),
          text: "",
          style: "",
          align: "center",
          font_style: "auto",
          font_size: boxes.length === 0 ? "xl" : "l",
          color_hex: "#FFFFFF",
          effect: "none",
          action: isEditMode ? "add" : undefined,
        };
        onChange([...boxes, created]);
        setSelectedId(created.id);
      }
    }
    setDrag(null);
    setGuideX(false);
    setGuideY(false);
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

  return (
    <div className="w-full h-full flex flex-col gap-2 min-h-0 overflow-hidden bg-brand-black p-2.5 rounded-2xl border border-brand-border">
      {/* Top Toolbar */}
      <div className="flex flex-wrap items-center justify-between gap-2 shrink-0 border-b border-brand-border pb-2">
        <div className="flex flex-wrap items-center gap-1.5">
          {!isEditMode && (
            <>
              <Type className="w-4 h-4 text-brand-accent" />
              <span className="text-xs font-bold text-white">{t("images.ideogramText.heading")}</span>
              <span className="text-[10px] font-mono px-1.5 py-0.5 rounded bg-brand-input border border-brand-border text-brand-accent mr-1">
                {aspectRatio} · {boxes.length}/{MAX_BOXES}
              </span>
            </>
          )}

          <button
            type="button"
            onClick={() => setShowGrid((v) => !v)}
            className={`px-2 py-1 rounded-md text-[11px] font-semibold border flex items-center gap-1 cursor-pointer ${
              showGrid
                ? "bg-brand-accent/15 text-brand-accent border-brand-accent/50"
                : "bg-brand-input text-brand-muted border-brand-border hover:text-white"
            }`}
          >
            <Grid className="w-3.5 h-3.5" />
            <span>{t("images.ideogramText.grid")}</span>
          </button>

          <button
            type="button"
            onClick={() => setSnapEnabled((v) => !v)}
            className={`px-2 py-1 rounded-md text-[11px] font-semibold border flex items-center gap-1 cursor-pointer ${
              snapEnabled
                ? "bg-brand-accent/15 text-brand-accent border-brand-accent/50"
                : "bg-brand-input text-brand-muted border-brand-border hover:text-white"
            }`}
          >
            <Magnet className="w-3.5 h-3.5" />
            <span>{t("images.ideogramText.snap")}</span>
          </button>

          {!isEditMode && backgroundImageSrc && (
            <button
              type="button"
              onClick={() => setShowBgImage((v) => !v)}
              className={`px-2 py-1 rounded-md text-[11px] font-semibold border flex items-center gap-1 cursor-pointer ${
                showBgImage
                  ? "bg-brand-accent/15 text-brand-accent border-brand-accent/50"
                  : "bg-brand-input text-brand-muted border-brand-border hover:text-white"
              }`}
            >
              {showBgImage ? <Eye className="w-3.5 h-3.5" /> : <EyeOff className="w-3.5 h-3.5" />}
              <span>{t("images.ideogramText.overlay")}</span>
            </button>
          )}

          <button
            type="button"
            disabled={boxes.length >= MAX_BOXES}
            onClick={addDefaultBox}
            className="px-2.5 py-1 rounded-md bg-brand-accent hover:bg-brand-accent-hover disabled:opacity-40 text-black text-[11px] font-bold flex items-center gap-1 cursor-pointer"
          >
            <Plus className="w-3.5 h-3.5" />
            <span>{t("images.ideogramText.addBlock")}</span>
          </button>
        </div>

        <div className="flex flex-wrap items-center gap-1.5">
          <div className="inline-flex items-center rounded-md border border-brand-border bg-brand-input/70 overflow-hidden">
            <button
              type="button"
              onClick={viewport.zoomOut}
              title={t("images.ideogramText.zoomOut")}
              className="px-1.5 py-1 text-brand-muted hover:text-white hover:bg-brand-border/60 cursor-pointer"
            >
              <Minus className="w-3 h-3" />
            </button>
            <button
              type="button"
              onClick={viewport.resetZoom}
              title={t("images.ideogramText.zoomResetTitle")}
              className="px-2 py-1 text-[10px] font-mono text-white hover:text-brand-accent cursor-pointer min-w-[42px]"
            >
              {viewport.zoomPercent}%
            </button>
            <button
              type="button"
              onClick={viewport.zoomIn}
              title={t("images.ideogramText.zoomIn")}
              className="px-1.5 py-1 text-brand-muted hover:text-white hover:bg-brand-border/60 cursor-pointer"
            >
              <Plus className="w-3 h-3" />
            </button>
          </div>
          {viewport.zoom > 1.01 && (
            <button
              type="button"
              onClick={viewport.resetZoom}
              title={t("images.ideogramText.resetView")}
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
              <span>{t("images.ideogramText.replace")}</span>
            </button>
          )}
          {onClearImage && (
            <button
              type="button"
              onClick={onClearImage}
              title={t("images.ideogramText.removeSourceTitle")}
              className="p-1 rounded-md bg-brand-input hover:bg-rose-500/20 border border-brand-border hover:border-rose-500/40 text-brand-muted hover:text-rose-300 cursor-pointer"
            >
              <X className="w-3.5 h-3.5" />
            </button>
          )}
          {!hideCloseButton && (
            <button
              type="button"
              onClick={onClose}
              className="px-2 py-1 rounded-md bg-brand-input hover:bg-brand-border text-brand-muted hover:text-white border border-brand-border text-[11px] font-semibold flex items-center gap-1 cursor-pointer"
              title={t("images.ideogramText.hideTitle")}
            >
              <X className="w-3.5 h-3.5" />
              <span>{t("images.ideogramText.hide")}</span>
            </button>
          )}
        </div>
      </div>

      {/* Main Proportional Interactive Canvas */}
      <div
        ref={viewport.containerRef}
        onWheel={viewport.handleWheel}
        onAuxClick={viewport.handleAuxClick}
        onPointerDown={(e) => {
          viewport.handlePanPointerDown(e);
        }}
        onPointerMove={handlePointerMove}
        onPointerUp={(e) => {
          viewport.handlePanPointerUp(e);
          handlePointerUp(e);
        }}
        onPointerCancel={(e) => {
          viewport.handlePanPointerUp(e);
          setDrag(null);
          setGuideX(false);
          setGuideY(false);
        }}
        className={`relative flex-1 min-h-0 flex items-center justify-center overflow-hidden p-1 ${
          viewport.isPanning
            ? "cursor-grabbing"
            : viewport.isSpacePressed
            ? "cursor-grab"
            : ""
        }`}
      >
        <div
          ref={canvasRef}
          onPointerDown={handlePointerDownBg}
          style={viewport.stageStyle}
          className={`relative shrink-0 rounded-xl border border-brand-border bg-[#121212] overflow-hidden select-none touch-none shadow-2xl ${
            viewport.isPanning
              ? "cursor-grabbing"
              : viewport.isSpacePressed
              ? "cursor-grab"
              : boxes.length < MAX_BOXES
              ? "cursor-crosshair"
              : "cursor-default"
          }`}
        >
          {(isEditMode ? Boolean(backgroundImageSrc) : showBgImage && Boolean(backgroundImageSrc)) && (
            <img
              src={backgroundImageSrc!}
              alt={t("images.ideogramText.bgAlt")}
              draggable={false}
              onLoad={(e) => {
                const el = e.currentTarget;
                if (el.naturalWidth > 0 && el.naturalHeight > 0) {
                  setLoadedImgDims({ width: el.naturalWidth, height: el.naturalHeight });
                }
              }}
              className={`absolute inset-0 w-full h-full pointer-events-none ${
                isEditMode ? "object-fill opacity-100" : "object-cover opacity-45"
              }`}
            />
          )}

          {/* Grid & center axes rendered ABOVE image so they stay visible in Edit mode */}
          {showGrid && (
            <>
              <div
                style={{
                  backgroundImage: isEditMode
                    ? "linear-gradient(to right, rgba(255,255,255,0.22) 1px, transparent 1px), linear-gradient(to bottom, rgba(255,255,255,0.22) 1px, transparent 1px)"
                    : "linear-gradient(to right, rgba(255,255,255,0.08) 1px, transparent 1px), linear-gradient(to bottom, rgba(255,255,255,0.08) 1px, transparent 1px)",
                  backgroundSize: "5% 5%",
                }}
                className="pointer-events-none absolute inset-0 z-[5]"
              />
              <div
                className={`pointer-events-none absolute top-0 bottom-0 left-1/2 -translate-x-px w-px z-[6] ${
                  guideX
                    ? "bg-brand-accent shadow-[0_0_8px_#FFA31A]"
                    : "bg-brand-accent/65 shadow-[0_0_2px_rgba(0,0,0,0.85)]"
                }`}
              />
              <div
                className={`pointer-events-none absolute left-0 right-0 top-1/2 -translate-y-px h-px z-[6] ${
                  guideY
                    ? "bg-brand-accent shadow-[0_0_8px_#FFA31A]"
                    : "bg-brand-accent/65 shadow-[0_0_2px_rgba(0,0,0,0.85)]"
                }`}
              />
            </>
          )}

          {!isEditMode && boxes.length === 0 && !draftRect && (
            <div className="pointer-events-none absolute inset-0 flex items-center justify-center p-6 text-center z-10">
              <div className="px-4 py-2.5 rounded-xl bg-black/75 border border-brand-border text-xs text-brand-muted space-y-1">
                <div className="text-white font-bold">{t("images.ideogramText.emptyTitle")}</div>
                <div>{t("images.ideogramText.emptySub")}</div>
              </div>
            </div>
          )}

          {boxes.map((b, idx) => {
            const isSel = selectedBox?.id === b.id;
            const boxColor = isEditMode ? EDIT_BOX_COLORS[idx % EDIT_BOX_COLORS.length] : "#FFA31A";
            const isRemove = isEditMode && b.action === "remove";
            const sizeMeta = SIZE_OPTIONS.find((s) => s.value === (b.font_size || "l")) || SIZE_OPTIONS[2];
            const color = b.color_hex || "#FFFFFF";
            const alignCls =
              b.align === "left"
                ? "text-left items-start"
                : b.align === "right"
                ? "text-right items-end"
                : "text-center items-center";
            return (
              <div
                key={b.id}
                onPointerDown={(e) => {
                  if (viewport.handlePanPointerDown(e)) return;
                  e.stopPropagation();
                  setSelectedId(b.id);
                  if (e.button !== 0) return;
                  canvasRef.current?.setPointerCapture(e.pointerId);
                  const p = getRel(e.clientX, e.clientY);
                  setDrag({ kind: "move", id: b.id, offsetX: p.x - b.x, offsetY: p.y - b.y });
                }}
                style={{
                  left: `${b.x * 100}%`,
                  top: `${b.y * 100}%`,
                  width: `${b.w * 100}%`,
                  height: `${b.h * 100}%`,
                  borderColor: isEditMode ? boxColor : isSel ? "#FFA31A" : "rgba(255,255,255,0.5)",
                  backgroundColor: isEditMode
                    ? isRemove
                      ? `${boxColor}28`
                      : `${boxColor}18`
                    : undefined,
                }}
                className={`absolute flex flex-col justify-center px-2 py-1 border-2 cursor-move transition-colors ${alignCls} ${
                  isSel
                    ? isEditMode
                      ? "z-20 ring-2 ring-white/50"
                      : "bg-brand-accent/15 z-20"
                    : isEditMode
                    ? "z-10"
                    : "bg-black/35 z-10"
                }`}
              >
                <span
                  style={{ backgroundColor: boxColor }}
                  className="absolute -top-5 left-0 px-1.5 py-0.5 rounded-t text-black text-[9px] font-black leading-none whitespace-nowrap"
                >
                  #{idx + 1} · {describeBoxZoneRu(b, t)}
                  {isRemove ? t("images.ideogramText.removeSuffix") : ""}
                </span>
                <button
                  type="button"
                  onPointerDown={(e) => e.stopPropagation()}
                  onClick={(e) => {
                    e.stopPropagation();
                    const rest = boxes.filter((item) => item.id !== b.id);
                    onChange(rest);
                    if (selectedId === b.id) setSelectedId(rest[0]?.id ?? null);
                  }}
                  title={t("images.ideogramText.deleteBlockTitle")}
                  className="absolute -top-5 right-0 px-1 py-0.5 rounded-t bg-black/85 hover:bg-rose-600 text-white cursor-pointer"
                >
                  <Trash2 className="w-2.5 h-2.5" />
                </button>

                {isRemove ? (
                  <div className="w-full text-center text-[11px] font-bold text-white bg-black/65 px-2 py-0.5 rounded pointer-events-none">
                    {t("images.ideogramText.removeTextTag")}
                  </div>
                ) : (
                  <div
                    style={{
                      color,
                      ...getPreviewFontStyle(b.font_style),
                      ...getPreviewEffectStyle(b.effect, color),
                    }}
                    className={`w-full whitespace-pre-wrap break-words leading-tight pointer-events-none ${sizeMeta.cls}`}
                  >
                    {b.text.trim() || t("images.ideogramText.defaultBlockLabel", { idx: idx + 1 })}
                  </div>
                )}

                <div
                  onPointerDown={(e) => {
                    if (viewport.handlePanPointerDown(e)) return;
                    e.stopPropagation();
                    setSelectedId(b.id);
                    if (e.button !== 0) return;
                    canvasRef.current?.setPointerCapture(e.pointerId);
                    setDrag({ kind: "resize", id: b.id, orig: b });
                  }}
                  style={{ backgroundColor: boxColor }}
                  title={t("images.ideogramText.resizeTitle")}
                  className="absolute bottom-0 right-0 w-3 h-3 cursor-nwse-resize"
                />
              </div>
            );
          })}

          {draftRect && draftRect.w > 0.005 && draftRect.h > 0.005 && (
            <div
              style={{
                left: `${draftRect.x * 100}%`,
                top: `${draftRect.y * 100}%`,
                width: `${draftRect.w * 100}%`,
                height: `${draftRect.h * 100}%`,
              }}
              className="absolute border-2 border-dashed border-brand-accent bg-brand-accent/15 pointer-events-none z-20"
            />
          )}
        </div>

        {isEditMode && boxes.length === 0 && !draftRect && (
          <div className="pointer-events-none absolute bottom-3 left-1/2 -translate-x-1/2 max-w-[90%] z-20">
            <span className="inline-block text-[11px] text-white/90 bg-black/75 backdrop-blur-sm px-3 py-1 rounded-full border border-brand-border/80 whitespace-nowrap">
              {t("images.ideogramText.hintBar")}
            </span>
          </div>
        )}
      </div>

      {/* Bottom Inspector for Selected Block */}
      {selectedBox ? (
        <div className="shrink-0 rounded-xl border border-brand-border bg-brand-card p-3 space-y-2.5 text-[11px]">
          {isEditMode && (
            <div className="flex flex-wrap items-center justify-between gap-2 pb-2 border-b border-brand-border/70">
              <span className="font-bold text-white flex items-center gap-1.5">
                <span
                  style={{
                    backgroundColor:
                      EDIT_BOX_COLORS[Math.max(0, boxes.findIndex((b) => b.id === selectedBox.id)) % 4],
                  }}
                  className="w-2.5 h-2.5 rounded-full inline-block"
                />
                <span>{t("images.ideogramText.blockActionLabel", { idx: boxes.findIndex((b) => b.id === selectedBox.id) + 1 })}</span>
              </span>
              <div className="inline-flex rounded-lg bg-brand-black border border-brand-border p-0.5 gap-0.5">
                {(
                  [
                    { val: "add", label: t("images.ideogramText.actionAdd") },
                    { val: "replace", label: t("images.ideogramText.actionReplace") },
                    { val: "remove", label: t("images.ideogramText.actionRemove") },
                  ] as const
                ).map((act) => (
                  <button
                    key={act.val}
                    type="button"
                    onClick={() => updateSelected({ action: act.val })}
                    className={`px-2.5 py-1 rounded-md text-[10px] font-bold transition-colors cursor-pointer ${
                      (selectedBox.action || "add") === act.val
                        ? act.val === "remove"
                          ? "bg-rose-500 text-white"
                          : "bg-brand-accent text-black"
                        : "text-brand-muted hover:text-white"
                    }`}
                  >
                    {act.label}
                  </button>
                ))}
              </div>
            </div>
          )}

          {isEditMode && selectedBox.action === "remove" ? (
            <div className="py-2 text-xs text-brand-muted">
              {t("images.ideogramText.removeInfo")}
            </div>
          ) : (
        <div className="grid grid-cols-1 lg:grid-cols-[1.4fr_1fr_1fr] gap-3">
          <label className="space-y-1">
            <span className="font-bold text-white block">
              {t("images.ideogramText.blockTextLabel", { idx: boxes.findIndex((b) => b.id === selectedBox.id) + 1 })}
            </span>
            <textarea
              rows={2}
              value={selectedBox.text}
              onChange={(e) => updateSelected({ text: e.target.value })}
              placeholder={t("images.ideogramText.blockTextPlaceholder")}
              className="w-full rounded-lg bg-brand-input border border-brand-border px-2.5 py-1.5 text-white placeholder-brand-muted focus:outline-none focus:border-brand-accent resize-none"
            />
          </label>

          <div className="space-y-2">
            <div className="grid grid-cols-[auto_1fr] gap-2 items-center">
              <span className="font-semibold text-brand-muted">{t("images.ideogramText.alignLabel")}</span>
              <div className="grid grid-cols-3 gap-1">
                {(
                  [
                    { val: "left", Icon: AlignLeft, title: t("images.ideogramText.alignLeft") },
                    { val: "center", Icon: AlignCenter, title: t("images.ideogramText.alignCenter") },
                    { val: "right", Icon: AlignRight, title: t("images.ideogramText.alignRight") },
                  ] as const
                ).map(({ val, Icon, title }) => (
                  <button
                    key={val}
                    type="button"
                    title={title}
                    onClick={() => updateSelected({ align: val })}
                    className={`py-1 rounded border flex items-center justify-center cursor-pointer ${
                      (selectedBox.align || "center") === val
                        ? "bg-brand-accent text-black border-brand-accent font-bold"
                        : "bg-brand-input text-brand-muted border-brand-border hover:text-white"
                    }`}
                  >
                    <Icon className="w-3.5 h-3.5" />
                  </button>
                ))}
              </div>
            </div>

            <div className="grid grid-cols-[auto_1fr] gap-2 items-center">
              <span className="font-semibold text-brand-muted">{t("images.ideogramText.sizeLabel")}</span>
              <div className="grid grid-cols-4 gap-1">
                {SIZE_OPTIONS.map((s) => (
                  <button
                    key={s.value}
                    type="button"
                    title={t(s.title as any)}
                    onClick={() => updateSelected({ font_size: s.value })}
                    className={`py-1 rounded border text-[10px] font-bold cursor-pointer ${
                      (selectedBox.font_size || "l") === s.value
                        ? "bg-brand-accent text-black border-brand-accent"
                        : "bg-brand-input text-brand-muted border-brand-border hover:text-white"
                    }`}
                  >
                    {s.label}
                  </button>
                ))}
              </div>
            </div>

            <div className="grid grid-cols-[auto_1fr] gap-2 items-center">
              <span className="font-semibold text-brand-muted">{t("images.ideogramText.colorLabel")}</span>
              <div className="flex items-center gap-1.5">
                <input
                  type="color"
                  value={selectedBox.color_hex || "#FFFFFF"}
                  onChange={(e) => updateSelected({ color_hex: e.target.value.toUpperCase() })}
                  className="w-7 h-6 rounded border border-brand-border bg-brand-input cursor-pointer"
                />
                <input
                  type="text"
                  value={selectedBox.color_hex || "#FFFFFF"}
                  onChange={(e) => updateSelected({ color_hex: e.target.value })}
                  placeholder="#FFFFFF"
                  className="flex-1 min-w-0 font-mono rounded bg-brand-input border border-brand-border px-2 py-0.5 text-white focus:outline-none focus:border-brand-accent"
                />
              </div>
            </div>
          </div>

          <div className="space-y-2">
            <label className="block space-y-0.5">
              <span className="font-semibold text-brand-muted text-[10px]">{t("images.ideogramText.fontStyleLabel")}</span>
              <select
                value={selectedBox.font_style || "auto"}
                onChange={(e) =>
                  updateSelected({ font_style: e.target.value as IdeogramFontStyle })
                }
                className="w-full rounded bg-brand-input border border-brand-border px-2 py-1 text-white focus:outline-none focus:border-brand-accent"
              >
                {FONT_OPTIONS.map((f) => (
                  <option key={f.value} value={f.value}>
                    {t(f.label as any)}
                  </option>
                ))}
              </select>
            </label>

            <div className="grid grid-cols-2 gap-1.5">
              <label className="block space-y-0.5">
                <span className="font-semibold text-brand-muted text-[10px]">{t("images.ideogramText.effectLabel")}</span>
                <select
                  value={selectedBox.effect || "none"}
                  onChange={(e) =>
                    updateSelected({ effect: e.target.value as IdeogramTextEffect })
                  }
                  className="w-full rounded bg-brand-input border border-brand-border px-1.5 py-1 text-white focus:outline-none focus:border-brand-accent"
                >
                  {EFFECT_OPTIONS.map((ef) => (
                    <option key={ef.value} value={ef.value}>
                      {t(ef.label as any)}
                    </option>
                  ))}
                </select>
              </label>

              <label className="block space-y-0.5">
                <span className="font-semibold text-brand-muted text-[10px]">{t("images.ideogramText.extraStyleLabel")}</span>
                <input
                  type="text"
                  value={selectedBox.style}
                  onChange={(e) => updateSelected({ style: e.target.value })}
                  placeholder={t("images.ideogramText.extraStylePlaceholder")}
                  className="w-full rounded bg-brand-input border border-brand-border px-2 py-1 text-white placeholder-brand-muted focus:outline-none focus:border-brand-accent"
                />
              </label>
            </div>
          </div>
        </div>
          )}
        </div>
      ) : (
        <div className="shrink-0 text-center text-[11px] text-brand-muted py-1">
          {t("images.ideogramText.inspectorEmpty")}
        </div>
      )}
    </div>
  );
};
