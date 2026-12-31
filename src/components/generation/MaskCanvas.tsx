import React, { useRef, useState, useEffect, useCallback } from "react";
import {
  Paintbrush,
  Eraser,
  Trash2,
  Upload,
  FolderOpen,
  RefreshCw,
  AlertCircle,
  X,
  History,
  Undo2,
  Contrast,
  Eye,
  EyeOff,
  Move,
  ZoomIn,
  ZoomOut,
  Sparkles,
  ChevronDown,
  Loader2,
  Download,
  MousePointerClick,
  Wand2,
} from "lucide-react";
import { OutpaintPad } from "../../types/generation";
import {
  AutoMaskPreset,
  buildHumanParseMask,
  convertFileSrc,
  isTauri,
  pickImageFile,
  sam3SegmentImage,
} from "../../utils/tauri";
import { readImageFileAsDataUrl } from "../../utils/imageFile";
import { useI18n } from "../../i18n";

const AUTO_MASK_OPTIONS: Array<{ id: AutoMaskPreset; label: string }> = [
  { id: "clothes", label: "images.maskCanvas.partClothes" },
  { id: "top", label: "images.maskCanvas.partTop" },
  { id: "bottom", label: "images.maskCanvas.partBottom" },
  { id: "face", label: "images.maskCanvas.partFace" },
  { id: "hair", label: "images.maskCanvas.partHair" },
  { id: "background", label: "images.maskCanvas.partBackground" },
];

const MAX_UNDO_STEPS = 20;

function getAccentRgba(alpha = 0.5): { css: string; r: number; g: number; b: number } {
  if (typeof window !== "undefined") {
    const raw = getComputedStyle(document.documentElement)
      .getPropertyValue("--brand-accent")
      .trim();
    const parts = raw.split(/\s+/).map((n) => parseInt(n, 10));
    if (parts.length >= 3 && parts.every((n) => Number.isFinite(n))) {
      const [r, g, b] = parts;
      return { css: `rgba(${r}, ${g}, ${b}, ${alpha})`, r, g, b };
    }
  }
  return { css: `rgba(255, 163, 26, ${alpha})`, r: 255, g: 163, b: 26 };
}

interface MaskCanvasProps {
  baseImage: string | null;
  onBaseImageChange: (url: string | null) => void;
  maskDataUrl?: string | null;
  onMaskChange: (maskDataUrl: string | null) => void;
  lastMaskDataUrl?: string | null;
  onRestoreLastMask?: () => void;
  denoise?: number;
  onDenoiseChange?: (denoise: number) => void;
  expandMode?: boolean;
  compact?: boolean;
  outpaintPad?: OutpaintPad | null;
  onOutpaintPadChange?: (pad: OutpaintPad) => void;
  onOpenGallery?: () => void;
  onClearResult?: () => void;
  onError?: (msg: string) => void;
  workspacePath?: string;
  isHumanParserInstalled?: boolean;
  isGenerationBusy?: boolean;
  onAutoMaskBusyChange?: (busy: boolean) => void;
  onRequestDownloadHumanParser?: () => void;
  isSam3Installed?: boolean;
  isMiganInstalled?: boolean;
  isDownloadingSam3?: boolean;
  isDownloadingMigan?: boolean;
  isMagicErasing?: boolean;
  onDownloadSam3?: () => void;
  onDownloadMigan?: () => void;
  onMagicErase?: (maskDataUrl: string) => Promise<void> | void;
}

type OutpaintDragEdge =
  | "move"
  | "top"
  | "bottom"
  | "left"
  | "right"
  | "top-left"
  | "top-right"
  | "bottom-left"
  | "bottom-right";

export const MaskCanvas: React.FC<MaskCanvasProps> = ({
  baseImage,
  onBaseImageChange,
  maskDataUrl,
  onMaskChange,
  lastMaskDataUrl = null,
  onRestoreLastMask,
  denoise: _denoise,
  onDenoiseChange: _onDenoiseChange,
  expandMode = false,
  compact = false,
  outpaintPad = null,
  onOutpaintPadChange,
  onOpenGallery,
  onClearResult,
  onError,
  workspacePath = "",
  isHumanParserInstalled = false,
  isGenerationBusy = false,
  onAutoMaskBusyChange,
  onRequestDownloadHumanParser,
  isSam3Installed = false,
  isMiganInstalled = false,
  isDownloadingSam3 = false,
  isDownloadingMigan = false,
  isMagicErasing = false,
  onDownloadSam3,
  onDownloadMigan,
  onMagicErase,
}) => {
  const containerRef = useRef<HTMLDivElement>(null);
  const canvasRef = useRef<HTMLCanvasElement>(null);
  const fileInputRef = useRef<HTMLInputElement>(null);
  const replaceMenuRef = useRef<HTMLDivElement>(null);
  const autoMaskMenuRef = useRef<HTMLDivElement>(null);
  const autoMaskReqIdRef = useRef<number>(0);
  const imgRef = useRef<HTMLImageElement | null>(null);
  const historyRef = useRef<string[]>([]);
  const lastExportedMaskRef = useRef<string | null>(null);

  const { t } = useI18n();
  const [isAutoMaskOpen, setIsAutoMaskOpen] = useState<boolean>(false);
  const [autoMaskMode, setAutoMaskMode] = useState<"replace" | "add">("replace");
  const [autoMaskLoadingLabel, setAutoMaskLoadingLabel] = useState<string | null>(null);
  const [autoMaskHint, setAutoMaskHint] = useState<string | null>(null);
  const [sam3Open, setSam3Open] = useState<boolean>(false);
  const [sam3Text, setSam3Text] = useState<string>("");
  const [sam3ClickMode, setSam3ClickMode] = useState<boolean>(false);
  const [sam3AddMode, setSam3AddMode] = useState<boolean>(false);
  const [sam3Busy, setSam3Busy] = useState<boolean>(false);
  const [sam3Status, setSam3Status] = useState<string | null>(null);

  const [tool, setTool] = useState<"brush" | "eraser">("brush");
  const [brushSize, setBrushSize] = useState<number>(35);
  const [isDrawing, setIsDrawing] = useState<boolean>(false);
  const [mousePos, setMousePos] = useState<{ x: number; y: number } | null>(null);
  const [isHovering, setIsHovering] = useState<boolean>(false);
  const [hasMask, setHasMask] = useState<boolean>(Boolean(maskDataUrl));
  const [showMask, setShowMask] = useState<boolean>(true);
  const [historyCount, setHistoryCount] = useState<number>(0);
  const [isDragOver, setIsDragOver] = useState<boolean>(false);
  const [isReplaceMenuOpen, setIsReplaceMenuOpen] = useState<boolean>(false);
  const [localError, setLocalError] = useState<string | null>(null);
  const [natDims, setNatDims] = useState<{ w: number; h: number } | null>(null);
  const [containerBox, setContainerBox] = useState<{ w: number; h: number }>({ w: 0, h: 0 });
  const [draggingEdge, setDraggingEdge] = useState<OutpaintDragEdge | null>(null);
  const [expandInteraction, setExpandInteraction] = useState<"move" | "mask">("move");
  const [zoom, setZoom] = useState<number>(1);
  const [pan, setPan] = useState<{ x: number; y: number }>({ x: 0, y: 0 });
  const [isSpaceDown, setIsSpaceDown] = useState<boolean>(false);
  const [isPanning, setIsPanning] = useState<boolean>(false);
  const panStartRef = useRef<{ x: number; y: number; panX: number; panY: number } | null>(null);
  const dragStateRef = useRef<{
    edge: OutpaintDragEdge;
    startX: number;
    startY: number;
    startPad: OutpaintPad;
    scale: number;
  } | null>(null);

  // When entering Expand mode, default to moving/framing the image inside the canvas and reset zoom
  useEffect(() => {
    if (expandMode) {
      setExpandInteraction("move");
      setZoom(1);
      setPan({ x: 0, y: 0 });
    }
  }, [expandMode]);

  // Reset zoom/pan when base image changes
  useEffect(() => {
    setZoom(1);
    setPan({ x: 0, y: 0 });
  }, [baseImage]);

  // Spacebar hold to pan zoomed image (only while hovering/focused inside canvas, ignored while typing/on buttons)
  useEffect(() => {
    if (!baseImage || expandMode) return;
    const onKeyDown = (e: KeyboardEvent) => {
      if (e.code === "Space") {
        const active = document.activeElement as HTMLElement | null;
        const tag = (active?.tagName || "").toUpperCase();
        if (
          tag === "INPUT" ||
          tag === "TEXTAREA" ||
          tag === "SELECT" ||
          tag === "BUTTON" ||
          active?.isContentEditable
        ) {
          return;
        }
        const inside =
          Boolean(containerRef.current?.matches(":hover")) ||
          Boolean(active && containerRef.current?.contains(active));
        if (!inside) return;
        e.preventDefault();
        if (!e.repeat) {
          setIsSpaceDown(true);
        }
      }
    };
    const onKeyUp = (e: KeyboardEvent) => {
      if (e.code === "Space") {
        setIsSpaceDown(false);
        setIsPanning(false);
        panStartRef.current = null;
      }
    };
    const onBlur = () => {
      setIsSpaceDown(false);
      setIsPanning(false);
      panStartRef.current = null;
    };
    window.addEventListener("keydown", onKeyDown);
    window.addEventListener("keyup", onKeyUp);
    window.addEventListener("blur", onBlur);
    return () => {
      window.removeEventListener("keydown", onKeyDown);
      window.removeEventListener("keyup", onKeyUp);
      window.removeEventListener("blur", onBlur);
    };
  }, [baseImage, expandMode]);

  const applyZoom = useCallback((nextZoomRaw: number) => {
    const nextZoom = Math.max(1, Math.min(5, Math.round(nextZoomRaw * 100) / 100));
    setZoom(nextZoom);
    if (nextZoom <= 1.01) {
      setPan({ x: 0, y: 0 });
    }
  }, []);

  const hasOutpaint = Boolean(
    outpaintPad &&
      (outpaintPad.left > 0 ||
        outpaintPad.right > 0 ||
        outpaintPad.top > 0 ||
        outpaintPad.bottom > 0)
  );
  const showExpandFrame = Boolean((expandMode || hasOutpaint) && natDims);

  // Sync external mask clear & restore persisted mask onto canvas after remount (e.g. Compare -> Editor)
  useEffect(() => {
    if (!maskDataUrl) {
      lastExportedMaskRef.current = null;
      setHasMask(false);
      const canvas = canvasRef.current;
      const ctx = canvas?.getContext("2d");
      if (canvas && ctx) {
        ctx.clearRect(0, 0, canvas.width, canvas.height);
      }
      return;
    }

    setHasMask(true);
    if (maskDataUrl === lastExportedMaskRef.current) return;

    const canvas = canvasRef.current;
    if (!canvas || canvas.width <= 0 || canvas.height <= 0) return;

    let cancelled = false;
    const maskImg = new Image();
    maskImg.onload = () => {
      if (cancelled) return;
      const targetCanvas = canvasRef.current;
      if (!targetCanvas || targetCanvas.width <= 0 || targetCanvas.height <= 0) return;
      const ctx = targetCanvas.getContext("2d");
      if (!ctx) return;

      const tmp = document.createElement("canvas");
      tmp.width = targetCanvas.width;
      tmp.height = targetCanvas.height;
      const tmpCtx = tmp.getContext("2d");
      if (!tmpCtx) return;

      tmpCtx.drawImage(maskImg, 0, 0, tmp.width, tmp.height);
      const imgData = tmpCtx.getImageData(0, 0, tmp.width, tmp.height);
      const data = imgData.data;
      const { r, g, b } = getAccentRgba(0.5);

      for (let i = 0; i < data.length; i += 4) {
        const maskVal = data[i];
        if (maskVal > 64) {
          data[i] = r;
          data[i + 1] = g;
          data[i + 2] = b;
          data[i + 3] = Math.round((maskVal / 255) * 128);
        } else {
          data[i] = 0;
          data[i + 1] = 0;
          data[i + 2] = 0;
          data[i + 3] = 0;
        }
      }
      ctx.clearRect(0, 0, targetCanvas.width, targetCanvas.height);
      ctx.putImageData(imgData, 0, 0);
      lastExportedMaskRef.current = maskDataUrl;
    };
    maskImg.src = maskDataUrl;

    return () => {
      cancelled = true;
    };
  }, [maskDataUrl, natDims]);

  // Reset undo history when base image changes
  useEffect(() => {
    historyRef.current = [];
    setHistoryCount(0);
    if (!baseImage) {
      setNatDims(null);
    }
  }, [baseImage]);

  useEffect(() => {
    if (!isReplaceMenuOpen) return;
    const handleOutside = (e: MouseEvent) => {
      if (replaceMenuRef.current && !replaceMenuRef.current.contains(e.target as Node)) {
        setIsReplaceMenuOpen(false);
      }
    };
    const handleEsc = (e: KeyboardEvent) => {
      if (e.key === "Escape") setIsReplaceMenuOpen(false);
    };
    window.addEventListener("mousedown", handleOutside);
    window.addEventListener("keydown", handleEsc);
    return () => {
      window.removeEventListener("mousedown", handleOutside);
      window.removeEventListener("keydown", handleEsc);
    };
  }, [isReplaceMenuOpen]);

  useEffect(() => {
    if (!isAutoMaskOpen) return;
    const handleOutside = (e: MouseEvent) => {
      if (autoMaskMenuRef.current && !autoMaskMenuRef.current.contains(e.target as Node)) {
        setIsAutoMaskOpen(false);
      }
    };
    const handleEsc = (e: KeyboardEvent) => {
      if (e.key === "Escape") setIsAutoMaskOpen(false);
    };
    window.addEventListener("mousedown", handleOutside);
    window.addEventListener("keydown", handleEsc);
    return () => {
      window.removeEventListener("mousedown", handleOutside);
      window.removeEventListener("keydown", handleEsc);
    };
  }, [isAutoMaskOpen]);

  useEffect(() => {
    // Invalidate in-flight auto-mask when baseImage changes
    autoMaskReqIdRef.current += 1;
    setAutoMaskLoadingLabel(null);
    setAutoMaskHint(null);
    setIsAutoMaskOpen(false);
    onAutoMaskBusyChange?.(false);
  }, [baseImage]);

  useEffect(() => {
    if (!autoMaskHint) return;
    const timer = window.setTimeout(() => setAutoMaskHint(null), 5000);
    return () => window.clearTimeout(timer);
  }, [autoMaskHint]);

  const pushHistorySnapshot = useCallback(() => {
    const canvas = canvasRef.current;
    if (!canvas || canvas.width <= 0 || canvas.height <= 0) return;
    try {
      const snap = canvas.toDataURL("image/png");
      const next = [...historyRef.current, snap].slice(-MAX_UNDO_STEPS);
      historyRef.current = next;
      setHistoryCount(next.length);
    } catch {
      // ignore canvas snapshot failures
    }
  }, []);

  // Export current mask as binary B&W PNG (White = Inpaint Area, Black = Background)
  const exportBinaryMask = useCallback(() => {
    const canvas = canvasRef.current;
    if (!canvas || !imgRef.current || canvas.width <= 0 || canvas.height <= 0) return;

    const natW = imgRef.current.naturalWidth || canvas.width;
    const natH = imgRef.current.naturalHeight || canvas.height;

    const exportCanvas = document.createElement("canvas");
    exportCanvas.width = natW;
    exportCanvas.height = natH;
    const expCtx = exportCanvas.getContext("2d");
    if (!expCtx) return;

    // 1. Fill entire background with pure black
    expCtx.fillStyle = "#000000";
    expCtx.fillRect(0, 0, natW, natH);

    // 2. Draw mask from interactive canvas scaled up to original dimensions
    const tempCanvas = document.createElement("canvas");
    tempCanvas.width = canvas.width;
    tempCanvas.height = canvas.height;
    const tempCtx = tempCanvas.getContext("2d");
    if (!tempCtx) return;

    tempCtx.drawImage(canvas, 0, 0);
    const imgData = tempCtx.getImageData(0, 0, canvas.width, canvas.height);
    const data = imgData.data;

    let paintedCount = 0;
    for (let i = 0; i < data.length; i += 4) {
      if (data[i + 3] > 10) {
        data[i] = 255;
        data[i + 1] = 255;
        data[i + 2] = 255;
        data[i + 3] = 255;
        paintedCount++;
      } else {
        data[i] = 0;
        data[i + 1] = 0;
        data[i + 2] = 0;
        data[i + 3] = 0;
      }
    }
    tempCtx.putImageData(imgData, 0, 0);

    // Softly feather brush edge during export so ImageCompositeMasked blends seamlessly
    // without eroding masks painted near the outer border of the frame
    const blurRadius = Math.max(1, Math.min(4, Math.round(Math.max(natW, natH) / 512)));
    expCtx.save();
    expCtx.filter = `blur(${blurRadius}px)`;
    expCtx.drawImage(tempCanvas, 0, 0, natW, natH);
    expCtx.restore();

    if (paintedCount > 50) {
      setHasMask(true);
      const dataUrl = exportCanvas.toDataURL("image/png");
      lastExportedMaskRef.current = dataUrl;
      onMaskChange(dataUrl);
    } else {
      setHasMask(false);
      lastExportedMaskRef.current = null;
      onMaskChange(null);
    }
  }, [onMaskChange]);

  const handleApplyAutoMask = useCallback(
    async (preset: AutoMaskPreset, label: string) => {
      if (!baseImage || !workspacePath || isGenerationBusy || autoMaskLoadingLabel) return;
      const reqId = ++autoMaskReqIdRef.current;
      setIsAutoMaskOpen(false);
      setAutoMaskLoadingLabel(label);
      setAutoMaskHint(null);
      onAutoMaskBusyChange?.(true);

      try {
        const res = await buildHumanParseMask({
          workspace_path: workspacePath,
          image_source: baseImage,
          preset,
          grow_px: 2,
          feather_px: 1.5,
        });
        if (autoMaskReqIdRef.current !== reqId) return;

        if (res.is_empty) {
          setAutoMaskHint(t("images.maskCanvas.autoMaskNotFound", { label }));
          return;
        }

        const canvas = canvasRef.current;
        if (!canvas || canvas.width <= 0 || canvas.height <= 0) return;

        const maskImg = await new Promise<HTMLImageElement>((resolve, reject) => {
          const im = new Image();
          im.onload = () => resolve(im);
          im.onerror = () => reject(new Error(t("images.maskCanvas.maskLoadErr")));
          im.src = res.mask_data_url;
        });
        if (autoMaskReqIdRef.current !== reqId) return;

        pushHistorySnapshot();

        const tmp = document.createElement("canvas");
        tmp.width = canvas.width;
        tmp.height = canvas.height;
        const tctx = tmp.getContext("2d");
        const ctx = canvas.getContext("2d");
        if (!tctx || !ctx) return;

        tctx.drawImage(maskImg, 0, 0, canvas.width, canvas.height);
        const srcData = tctx.getImageData(0, 0, canvas.width, canvas.height);
        const s = srcData.data;

        const accent = getAccentRgba(0.5);
        const isMonochromeAccent =
          Math.abs(accent.r - accent.g) < 12 && Math.abs(accent.g - accent.b) < 12;
        const fillR = isMonochromeAccent ? 255 : accent.r;
        const fillG = isMonochromeAccent ? 163 : accent.g;
        const fillB = isMonochromeAccent ? 26 : accent.b;

        const existing =
          autoMaskMode === "add" && hasMask
            ? ctx.getImageData(0, 0, canvas.width, canvas.height)
            : ctx.createImageData(canvas.width, canvas.height);
        const d = existing.data;
        const cw = canvas.width;
        const ch = canvas.height;

        for (let y = 0; y < ch; y++) {
          for (let x = 0; x < cw; x++) {
            const idx = (y * cw + x) * 4;
            const m = s[idx];
            if (m > 64) {
              const isEdge =
                x === 0 ||
                y === 0 ||
                x === cw - 1 ||
                y === ch - 1 ||
                s[(y * cw + (x - 1)) * 4] <= 64 ||
                s[(y * cw + (x + 1)) * 4] <= 64 ||
                s[((y - 1) * cw + x) * 4] <= 64 ||
                s[((y + 1) * cw + x) * 4] <= 64;
              d[idx] = fillR;
              d[idx + 1] = fillG;
              d[idx + 2] = fillB;
              d[idx + 3] = isEdge ? 220 : 128;
            }
          }
        }

        ctx.putImageData(existing, 0, 0);
        setShowMask(true);
        setHasMask(true);
        exportBinaryMask();

        if (res.estimated_person_count > 1 && preset !== "background") {
          setAutoMaskHint(
            t("images.maskCanvas.multiPersonHint")
          );
        }
      } catch (err) {
        if (autoMaskReqIdRef.current !== reqId) return;
        const msg = err instanceof Error ? err.message : String(err);
        if (msg.includes("NOT_INSTALLED")) {
          onRequestDownloadHumanParser?.();
        } else {
          onError?.(msg);
        }
      } finally {
        if (autoMaskReqIdRef.current === reqId) {
          setAutoMaskLoadingLabel(null);
          onAutoMaskBusyChange?.(false);
        }
      }
    },
    [
      baseImage,
      workspacePath,
      isGenerationBusy,
      autoMaskLoadingLabel,
      autoMaskMode,
      hasMask,
      pushHistorySnapshot,
      exportBinaryMask,
      onAutoMaskBusyChange,
      onRequestDownloadHumanParser,
      onError,
    ]
  );

  const handleUndo = useCallback(() => {
    const canvas = canvasRef.current;
    if (!canvas || historyRef.current.length === 0) return;
    const prevSnap = historyRef.current.pop();
    setHistoryCount(historyRef.current.length);
    if (!prevSnap) return;

    const img = new Image();
    img.onload = () => {
      const ctx = canvas.getContext("2d");
      if (!ctx) return;
      ctx.clearRect(0, 0, canvas.width, canvas.height);
      ctx.drawImage(img, 0, 0, canvas.width, canvas.height);
      exportBinaryMask();
    };
    img.src = prevSnap;
  }, [exportBinaryMask]);

  const handleInvertMask = useCallback(() => {
    const canvas = canvasRef.current;
    if (!canvas || canvas.width <= 0 || canvas.height <= 0) return;
    const ctx = canvas.getContext("2d");
    if (!ctx) return;

    pushHistorySnapshot();
    const { r, g, b } = getAccentRgba(0.5);
    const imgData = ctx.getImageData(0, 0, canvas.width, canvas.height);
    const data = imgData.data;

    for (let i = 0; i < data.length; i += 4) {
      if (data[i + 3] > 10) {
        data[i] = 0;
        data[i + 1] = 0;
        data[i + 2] = 0;
        data[i + 3] = 0;
      } else {
        data[i] = r;
        data[i + 1] = g;
        data[i + 2] = b;
        data[i + 3] = 128;
      }
    }
    ctx.putImageData(imgData, 0, 0);
    setShowMask(true);
    exportBinaryMask();
  }, [pushHistorySnapshot, exportBinaryMask]);

  // Ctrl+Z keyboard shortcut when not typing in an input/textarea
  useEffect(() => {
    if (!baseImage) return;
    const onKeyDown = (e: KeyboardEvent) => {
      if ((e.ctrlKey || e.metaKey) && !e.shiftKey && e.key.toLowerCase() === "z") {
        const tag = (document.activeElement?.tagName || "").toUpperCase();
        if (tag === "INPUT" || tag === "TEXTAREA" || (document.activeElement as HTMLElement)?.isContentEditable) {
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
  }, [baseImage, handleUndo]);

  // Keep internal canvas buffer locked to the image's natural aspect ratio (<= 1280px long side)
  // so panel resizes, progress cards, or zoom transforms NEVER shift or distort painted masks.
  const updateCanvasDimensions = useCallback(() => {
    const img = imgRef.current;
    const canvas = canvasRef.current;
    if (!img || !canvas) return;

    const nw = img.naturalWidth;
    const nh = img.naturalHeight;
    if (nw <= 0 || nh <= 0) return;

    setNatDims((prev) => (prev && prev.w === nw && prev.h === nh ? prev : { w: nw, h: nh }));

    const maxSide = 1280;
    const scale = Math.min(1, maxSide / Math.max(nw, nh));
    const targetW = Math.max(64, Math.round(nw * scale));
    const targetH = Math.max(64, Math.round(nh * scale));

    if (canvas.width !== targetW || canvas.height !== targetH) {
      const backup = document.createElement("canvas");
      backup.width = canvas.width;
      backup.height = canvas.height;
      const bCtx = backup.getContext("2d");
      if (bCtx && canvas.width > 0 && canvas.height > 0) {
        bCtx.drawImage(canvas, 0, 0);
      }

      canvas.width = targetW;
      canvas.height = targetH;

      const ctx = canvas.getContext("2d");
      if (ctx && backup.width > 0 && backup.height > 0) {
        ctx.drawImage(backup, 0, 0, canvas.width, canvas.height);
      }
    }
  }, []);

  // ResizeObserver on container + image so mask never drifts on panel resize or outpaint toggle
  useEffect(() => {
    const container = containerRef.current;
    const img = imgRef.current;
    const syncSizes = () => {
      if (container) {
        const cr = container.getBoundingClientRect();
        const cw = Math.round(cr.width);
        const ch = Math.round(cr.height);
        if (cw > 0 && ch > 0) {
          setContainerBox((prev) =>
            prev.w === cw && prev.h === ch ? prev : { w: cw, h: ch }
          );
        }
      }
      updateCanvasDimensions();
    };
    syncSizes();
    const ro = new ResizeObserver(() => {
      requestAnimationFrame(syncSizes);
    });
    if (container) ro.observe(container);
    if (img) ro.observe(img);
    window.addEventListener("resize", syncSizes);
    return () => {
      ro.disconnect();
      window.removeEventListener("resize", syncSizes);
    };
  }, [updateCanvasDimensions, baseImage, expandMode, hasOutpaint, outpaintPad]);

  const applyExternalMaskDataUrl = useCallback(
    async (dataUrl: string, mergeWithCurrent: boolean) => {
      const canvas = canvasRef.current;
      if (!canvas || canvas.width <= 0 || canvas.height <= 0) return;
      const ctx = canvas.getContext("2d");
      if (!ctx) return;

      const img = await new Promise<HTMLImageElement>((resolve, reject) => {
        const el = new Image();
        el.onload = () => resolve(el);
        el.onerror = (err) => reject(err);
        el.src = dataUrl;
      });

      const tmp = document.createElement("canvas");
      tmp.width = canvas.width;
      tmp.height = canvas.height;
      const tctx = tmp.getContext("2d");
      if (!tctx) return;
      tctx.drawImage(img, 0, 0, canvas.width, canvas.height);
      const maskData = tctx.getImageData(0, 0, canvas.width, canvas.height);

      const overlay = mergeWithCurrent
        ? ctx.getImageData(0, 0, canvas.width, canvas.height)
        : ctx.createImageData(canvas.width, canvas.height);
      const { r, g, b } = getAccentRgba(0.55);

      for (let i = 0; i < maskData.data.length; i += 4) {
        if (maskData.data[i] >= 128) {
          overlay.data[i] = r;
          overlay.data[i + 1] = g;
          overlay.data[i + 2] = b;
          overlay.data[i + 3] = 140;
        }
      }
      pushHistorySnapshot();
      ctx.putImageData(overlay, 0, 0);
      setHasMask(true);
      setShowMask(true);
      exportBinaryMask();
    },
    [exportBinaryMask, pushHistorySnapshot]
  );

  const runSam3Segment = useCallback(
    async (text: string | null, point: [number, number] | null) => {
      if (!workspacePath || !baseImage || sam3Busy) return;
      setSam3Busy(true);
      setSam3Status(point ? t("images.maskCanvas.sam3ClickBusy") : t("images.maskCanvas.sam3TextBusy"));
      try {
        const res = await sam3SegmentImage({
          workspace_path: workspacePath,
          image_source: baseImage,
          text,
          point,
          threshold: 0.30,
        });
        if (res.is_empty) {
          setSam3Status(t("images.maskCanvas.sam3NotFound"));
          return;
        }
        await applyExternalMaskDataUrl(res.mask_data_url, sam3AddMode);
        setSam3Status(
          t("images.maskCanvas.sam3Done", { ms: res.elapsed_ms, cached: res.cached ? t("images.maskCanvas.sam3Cached") : "", pct: res.coverage_percent.toFixed(1) })
        );
      } catch (err) {
        setSam3Status(t("images.maskCanvas.sam3Err", { err: String(err) }));
      } finally {
        setSam3Busy(false);
      }
    },
    [workspacePath, baseImage, sam3Busy, sam3AddMode, applyExternalMaskDataUrl]
  );

  const handleMagicEraseClick = () => {
    if (!isMiganInstalled) {
      onDownloadMigan?.();
      return;
    }
    if (!hasMask || !maskDataUrl || isMagicErasing) return;
    void onMagicErase?.(maskDataUrl);
  };

  const clearMask = (recordHistory = true) => {
    const canvas = canvasRef.current;
    if (canvas) {
      if (recordHistory && hasMask) {
        pushHistorySnapshot();
      }
      const ctx = canvas.getContext("2d");
      if (ctx) {
        ctx.clearRect(0, 0, canvas.width, canvas.height);
      }
    }
    setHasMask(false);
    lastExportedMaskRef.current = null;
    onMaskChange(null);
  };

  const handleRemoveBaseImage = () => {
    clearMask(false);
    historyRef.current = [];
    setHistoryCount(0);
    onBaseImageChange(null);
    onClearResult?.();
    setIsReplaceMenuOpen(false);
    if (fileInputRef.current) {
      fileInputRef.current.value = "";
    }
  };

  const getCanvasCoords = (e: React.PointerEvent<HTMLCanvasElement>) => {
    const canvas = canvasRef.current;
    if (!canvas) return { x: 0, y: 0 };
    const rect = canvas.getBoundingClientRect();
    const scaleX = rect.width > 0 ? canvas.width / rect.width : 1;
    const scaleY = rect.height > 0 ? canvas.height / rect.height : 1;
    return {
      x: (e.clientX - rect.left) * scaleX,
      y: (e.clientY - rect.top) * scaleY,
    };
  };

  const updateCursorPos = (e: React.PointerEvent<HTMLCanvasElement>) => {
    const containerRect = containerRef.current?.getBoundingClientRect();
    if (!containerRect) return;
    setMousePos({
      x: e.clientX - containerRect.left,
      y: e.clientY - containerRect.top,
    });
  };

  const getBrushWidthInCanvasPx = () => {
    const canvas = canvasRef.current;
    const img = imgRef.current;
    if (!canvas || !img) return brushSize;
    const dispW = canvas.getBoundingClientRect().width || img.offsetWidth || canvas.width;
    return Math.max(1, brushSize * (canvas.width / Math.max(1, dispW)));
  };

  const handlePointerDown = (e: React.PointerEvent<HTMLCanvasElement>) => {
    // Middle-click or Space+LeftClick pans the zoomed image
    if (!showExpandFrame && (e.button === 1 || (isSpaceDown && e.button === 0))) {
      e.preventDefault();
      e.currentTarget.setPointerCapture(e.pointerId);
      setIsPanning(true);
      panStartRef.current = { x: e.clientX, y: e.clientY, panX: pan.x, panY: pan.y };
      return;
    }
    if (e.button !== 0) return;

    // SAM3 Click-to-Segment mode
    if (sam3Open && sam3ClickMode && isSam3Installed && baseImage && workspacePath && !sam3Busy) {
      e.preventDefault();
      e.stopPropagation();
      const canvasEl = canvasRef.current;
      if (!canvasEl) return;
      const rect = canvasEl.getBoundingClientRect();
      if (rect.width <= 0 || rect.height <= 0) return;
      const nx = Math.max(0, Math.min(1, (e.clientX - rect.left) / rect.width));
      const ny = Math.max(0, Math.min(1, (e.clientY - rect.top) / rect.height));
      void runSam3Segment(sam3Text.trim() || null, [nx, ny]);
      return;
    }

    const canvas = canvasRef.current;
    if (!canvas) return;
    const ctx = canvas.getContext("2d");
    if (!ctx) return;

    pushHistorySnapshot();
    if (!showMask) setShowMask(true);

    canvas.setPointerCapture(e.pointerId);
    setIsDrawing(true);

    const { x, y } = getCanvasCoords(e);
    updateCursorPos(e);

    const { css: accentCss } = getAccentRgba(0.5);
    const strokeW = getBrushWidthInCanvasPx();

    ctx.save();
    ctx.lineCap = "round";
    ctx.lineJoin = "round";
    ctx.lineWidth = strokeW;

    if (tool === "eraser") {
      ctx.globalCompositeOperation = "destination-out";
      ctx.beginPath();
      ctx.arc(x, y, strokeW / 2, 0, Math.PI * 2);
      ctx.fill();
    } else {
      ctx.globalCompositeOperation = "source-over";
      ctx.fillStyle = accentCss;
      ctx.strokeStyle = accentCss;
      ctx.beginPath();
      ctx.arc(x, y, strokeW / 2, 0, Math.PI * 2);
      ctx.fill();
    }
    ctx.beginPath();
    ctx.moveTo(x, y);
  };

  const handlePointerMove = (e: React.PointerEvent<HTMLCanvasElement>) => {
    if (isPanning && panStartRef.current) {
      const dx = e.clientX - panStartRef.current.x;
      const dy = e.clientY - panStartRef.current.y;
      setPan({ x: panStartRef.current.panX + dx, y: panStartRef.current.panY + dy });
      return;
    }

    const { x, y } = getCanvasCoords(e);
    updateCursorPos(e);

    if (!isDrawing) return;
    const canvas = canvasRef.current;
    if (!canvas) return;
    const ctx = canvas.getContext("2d");
    if (!ctx) return;

    if (tool === "eraser") {
      ctx.globalCompositeOperation = "destination-out";
    } else {
      ctx.globalCompositeOperation = "source-over";
      ctx.strokeStyle = getAccentRgba(0.5).css;
    }
    ctx.lineWidth = getBrushWidthInCanvasPx();
    ctx.lineCap = "round";
    ctx.lineJoin = "round";
    ctx.lineTo(x, y);
    ctx.stroke();
  };

  const handlePointerUp = (e: React.PointerEvent<HTMLCanvasElement>) => {
    if (isPanning) {
      setIsPanning(false);
      panStartRef.current = null;
      if (e.currentTarget.hasPointerCapture(e.pointerId)) {
        e.currentTarget.releasePointerCapture(e.pointerId);
      }
      return;
    }
    if (!isDrawing) return;
    setIsDrawing(false);
    const canvas = canvasRef.current;
    if (canvas) {
      const ctx = canvas.getContext("2d");
      if (ctx) {
        ctx.restore();
      }
      if (canvas.hasPointerCapture(e.pointerId)) {
        canvas.releasePointerCapture(e.pointerId);
      }
    }
    exportBinaryMask();
  };

  const handleSelectedFile = async (file: File) => {
    try {
      const dataUrl = await readImageFileAsDataUrl(file);
      setLocalError(null);
      onBaseImageChange(dataUrl);
      clearMask(false);
      historyRef.current = [];
      setHistoryCount(0);
    } catch (err) {
      const msg = err instanceof Error ? err.message : String(err);
      if (onError) {
        onError(msg);
      } else {
        setLocalError(msg);
      }
    }
  };

  const handleFileUpload = async (e: React.ChangeEvent<HTMLInputElement>) => {
    const file = e.target.files?.[0];
    e.target.value = "";
    if (file) {
      await handleSelectedFile(file);
    }
  };

  const handleOpenDiskPicker = async () => {
    if (isTauri()) {
      const picked = await pickImageFile();
      if (picked) {
        setLocalError(null);
        onBaseImageChange(picked);
        clearMask(false);
        historyRef.current = [];
        setHistoryCount(0);
      }
      return;
    }
    fileInputRef.current?.click();
  };

  const handleDrop = async (e: React.DragEvent<HTMLDivElement>) => {
    e.preventDefault();
    e.stopPropagation();
    setIsDragOver(false);
    const file = e.dataTransfer.files?.[0];
    if (file) {
      await handleSelectedFile(file);
    }
  };

  // Compute pixel-accurate fitted display box for standard mask mode so <img> and <canvas>
  // ALWAYS share the exact same aspect-locked pixel rect even when panels resize or toolbars wrap.
  const standardFitDims = (() => {
    if (showExpandFrame || !natDims || containerBox.w <= 0 || containerBox.h <= 0) return null;
    // Account for container p-4 padding (16px on each side = 32px)
    const availW = Math.max(64, containerBox.w - 32);
    const availH = Math.max(64, containerBox.h - 32);
    const scale = Math.min(availW / natDims.w, availH / natDims.h);
    return {
      w: Math.max(40, Math.round(natDims.w * scale)),
      h: Math.max(40, Math.round(natDims.h * scale)),
    };
  })();

  // Compute pixel-accurate scale & frame dimensions for interactive Outpaint expand frame
  const outpaintMetrics = (() => {
    if (!showExpandFrame || !natDims) return null;
    const pad: OutpaintPad = outpaintPad
      ? {
          left: Math.max(0, outpaintPad.left),
          right: Math.max(0, outpaintPad.right),
          top: Math.max(0, outpaintPad.top),
          bottom: Math.max(0, outpaintPad.bottom),
          feather: outpaintPad.feather ?? 40,
        }
      : { left: 0, right: 0, top: 0, bottom: 0, feather: 40 };

    const totalW = natDims.w + pad.left + pad.right;
    const totalH = natDims.h + pad.top + pad.bottom;

    const availW = Math.max(200, (containerBox.w || 640) - 56);
    const availH = Math.max(200, (containerBox.h || 520) - 72);
    const scale = Math.min(availW / totalW, availH / totalH);

    return {
      totalW,
      totalH,
      frameW: Math.max(80, Math.round(totalW * scale)),
      frameH: Math.max(80, Math.round(totalH * scale)),
      imgLeft: Math.round(pad.left * scale),
      imgTop: Math.round(pad.top * scale),
      imgW: Math.max(40, Math.round(natDims.w * scale)),
      imgH: Math.max(40, Math.round(natDims.h * scale)),
      scale,
      pad,
    };
  })();

  // Interactive mouse drag for Outpaint frame edges, corners & moving source inside frame
  useEffect(() => {
    if (!draggingEdge || !natDims || !onOutpaintPadChange) return;

    const maxSideX = Math.max(256, Math.round((natDims.w * 2.5) / 8) * 8);
    const maxSideY = Math.max(256, Math.round((natDims.h * 2.5) / 8) * 8);
    const maxTotalPadX = Math.max(256, Math.round((natDims.w * 3.0) / 8) * 8);
    const maxTotalPadY = Math.max(256, Math.round((natDims.h * 3.0) / 8) * 8);

    const snap8 = (val: number, maxVal: number) =>
      Math.max(0, Math.min(maxVal, Math.round(val / 8) * 8));

    const handleMove = (e: PointerEvent) => {
      const st = dragStateRef.current;
      if (!st || st.scale <= 0) return;

      const dxSrc = (e.clientX - st.startX) / st.scale;
      const dySrc = (e.clientY - st.startY) / st.scale;

      let left = st.startPad.left;
      let right = st.startPad.right;
      let top = st.startPad.top;
      let bottom = st.startPad.bottom;

      if (st.edge === "move") {
        const totalPadX = st.startPad.left + st.startPad.right;
        const totalPadY = st.startPad.top + st.startPad.bottom;
        if (totalPadX > 0) {
          left = snap8(st.startPad.left + dxSrc, totalPadX);
          right = Math.max(0, totalPadX - left);
        }
        if (totalPadY > 0) {
          top = snap8(st.startPad.top + dySrc, totalPadY);
          bottom = Math.max(0, totalPadY - top);
        }
      } else {
        if (st.edge === "left" || st.edge === "top-left" || st.edge === "bottom-left") {
          const cap = Math.min(maxSideX, Math.max(0, maxTotalPadX - right));
          left = snap8(st.startPad.left - dxSrc, cap);
        }
        if (st.edge === "right" || st.edge === "top-right" || st.edge === "bottom-right") {
          const cap = Math.min(maxSideX, Math.max(0, maxTotalPadX - left));
          right = snap8(st.startPad.right + dxSrc, cap);
        }
        if (st.edge === "top" || st.edge === "top-left" || st.edge === "top-right") {
          const cap = Math.min(maxSideY, Math.max(0, maxTotalPadY - bottom));
          top = snap8(st.startPad.top - dySrc, cap);
        }
        if (st.edge === "bottom" || st.edge === "bottom-left" || st.edge === "bottom-right") {
          const cap = Math.min(maxSideY, Math.max(0, maxTotalPadY - top));
          bottom = snap8(st.startPad.bottom + dySrc, cap);
        }
      }

      onOutpaintPadChange({
        left,
        right,
        top,
        bottom,
        feather: st.startPad.feather ?? 40,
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
  }, [draggingEdge, natDims, onOutpaintPadChange]);

  // Scale source image inside the current Outpaint frame while preserving aspect ratio & relative position
  const currentSourceScalePct = (() => {
    if (!outpaintMetrics || !natDims) return 100;
    const ratioW = natDims.w / outpaintMetrics.totalW;
    const ratioH = natDims.h / outpaintMetrics.totalH;
    return Math.max(30, Math.min(100, Math.round(Math.max(ratioW, ratioH) * 100)));
  })();

  const handleSourceScalePctChange = (pct: number) => {
    if (!outpaintMetrics || !natDims || !onOutpaintPadChange) return;
    const clampedPct = Math.max(30, Math.min(100, pct));
    const scaleFactor = clampedPct / 100;
    const frameAspect = outpaintMetrics.totalW / outpaintMetrics.totalH;

    // Determine target total canvas size so source occupies ~clampedPct along its limiting axis
    // while keeping frameAspect unchanged and totalW >= natW, totalH >= natH
    let targetTotalW = Math.round(natDims.w / scaleFactor);
    let targetTotalH = Math.round(targetTotalW / frameAspect);
    if (targetTotalH < natDims.h) {
      targetTotalH = Math.round(natDims.h / scaleFactor);
      targetTotalW = Math.round(targetTotalH * frameAspect);
    }
    if (targetTotalW < natDims.w) {
      targetTotalW = natDims.w;
    }
    if (targetTotalH < natDims.h) {
      targetTotalH = natDims.h;
    }

    const totalPadX = Math.max(0, Math.round((targetTotalW - natDims.w) / 8) * 8);
    const totalPadY = Math.max(0, Math.round((targetTotalH - natDims.h) / 8) * 8);

    const prevPadX = outpaintMetrics.pad.left + outpaintMetrics.pad.right;
    const prevPadY = outpaintMetrics.pad.top + outpaintMetrics.pad.bottom;
    const relX = prevPadX > 0 ? outpaintMetrics.pad.left / prevPadX : 0.5;
    const relY = prevPadY > 0 ? outpaintMetrics.pad.top / prevPadY : 0.5;

    const left = Math.round((totalPadX * relX) / 8) * 8;
    const right = Math.max(0, totalPadX - left);
    const top = Math.round((totalPadY * relY) / 8) * 8;
    const bottom = Math.max(0, totalPadY - top);

    onOutpaintPadChange({
      left,
      right,
      top,
      bottom,
      feather: outpaintMetrics.pad.feather ?? 40,
    });
  };

  const startOutpaintDrag = (edge: OutpaintDragEdge) => (e: React.PointerEvent) => {
    if (!outpaintMetrics || !onOutpaintPadChange) return;
    e.preventDefault();
    e.stopPropagation();
    dragStateRef.current = {
      edge,
      startX: e.clientX,
      startY: e.clientY,
      startPad: { ...outpaintMetrics.pad },
      scale: outpaintMetrics.scale,
    };
    setDraggingEdge(edge);
  };

  return (
    <div className="flex-1 min-h-0 h-full flex flex-col gap-2.5 select-none">
      {localError && !onError && (
        <div
          role="alert"
          className="flex items-center justify-between gap-2 px-3 py-2 rounded-lg bg-rose-950/60 border border-rose-500/60 text-xs text-rose-100"
        >
          <div className="flex items-center gap-2">
            <AlertCircle className="w-4 h-4 text-rose-400 shrink-0" />
            <span>{localError}</span>
          </div>
          <button
            type="button"
            onClick={() => setLocalError(null)}
            className="text-brand-muted hover:text-white"
          >
            <X className="w-3.5 h-3.5" />
          </button>
        </div>
      )}

      {/* Top Toolbar: shown only after base image is loaded */}
      {baseImage && (
        <div
          className={`${
            compact ? "px-2 py-1.5" : "p-2"
          } bg-brand-card rounded-xl border border-brand-border flex flex-wrap items-center justify-between gap-1.5 shrink-0`}
        >
          <div className="flex flex-wrap items-center gap-1">
            {/* Brush Tool Button */}
            <button
              type="button"
              onClick={() => setTool("brush")}
              className={`flex items-center space-x-1 ${
                compact ? "px-2 py-1.5" : "px-2.5 py-1.5"
              } rounded-lg text-xs font-semibold border transition-all cursor-pointer ${
                tool === "brush"
                  ? "bg-brand-accent text-black font-extrabold border-brand-accent"
                  : "bg-brand-input text-brand-muted border-brand-border hover:text-white"
              }`}
              title={t("images.maskCanvas.brushTitle")}
            >
              <Paintbrush className="w-3.5 h-3.5" />
              {!compact && <span>{t("images.maskCanvas.brush")}</span>}
            </button>

            {/* Eraser Tool Button */}
            <button
              type="button"
              onClick={() => setTool("eraser")}
              className={`flex items-center space-x-1 ${
                compact ? "px-2 py-1.5" : "px-2.5 py-1.5"
              } rounded-lg text-xs font-semibold border transition-all cursor-pointer ${
                tool === "eraser"
                  ? "bg-brand-accent text-black font-extrabold border-brand-accent"
                  : "bg-brand-input text-brand-muted border-brand-border hover:text-white"
              }`}
              title={t("images.maskCanvas.eraserTitle")}
            >
              <Eraser className="w-3.5 h-3.5" />
              {!compact && <span>{t("images.maskCanvas.eraser")}</span>}
            </button>

            {/* Auto-Mask Progressive Popover Trigger */}
            <div ref={autoMaskMenuRef} className="relative">
              <button
                type="button"
                disabled={showExpandFrame || isGenerationBusy || Boolean(autoMaskLoadingLabel)}
                onClick={() => setIsAutoMaskOpen((v) => !v)}
                className={`flex items-center gap-1 ${
                  compact ? "px-2 py-1.5" : "px-2.5 py-1.5"
                } rounded-lg text-xs font-semibold border transition-all disabled:opacity-45 disabled:cursor-not-allowed cursor-pointer ${
                  isAutoMaskOpen
                    ? "bg-brand-accent/15 text-brand-accent border-brand-accent/70"
                    : "bg-brand-input text-brand-muted border-brand-border hover:text-white hover:border-brand-accent/50"
                }`}
                title={
                  showExpandFrame
                    ? t("images.maskCanvas.autoMaskDisabledOutpaint")
                    : isGenerationBusy
                    ? t("images.maskCanvas.autoMaskDisabledBusy")
                    : t("images.maskCanvas.autoMaskTitle")
                }
                aria-label={t("images.maskCanvas.autoMaskAria")}
              >
                {autoMaskLoadingLabel ? (
                  <Loader2 className="w-3.5 h-3.5 animate-spin text-brand-accent" />
                ) : (
                  <Sparkles className="w-3.5 h-3.5 text-brand-accent" />
                )}
                {!compact && (
                  <>
                    <span>{t("images.maskCanvas.autoMaskLabel")}</span>
                    <ChevronDown className="w-3 h-3 opacity-75" />
                  </>
                )}
              </button>

              {isAutoMaskOpen && (
                <div className="absolute left-0 top-full mt-1.5 w-60 z-40 rounded-xl bg-brand-card border border-brand-border p-2.5 shadow-2xl space-y-2">
                  <div className="flex items-center justify-between">
                    <span className="text-[10px] font-bold uppercase tracking-wider text-brand-muted">
                      {t("images.maskCanvas.selectRegionHeading")}
                    </span>
                    {!isHumanParserInstalled && (
                      <span className="text-[9px] font-bold px-1.5 py-0.5 rounded bg-brand-accent/15 text-brand-accent border border-brand-accent/30">
                        {t("images.maskCanvas.downloadShort")}
                      </span>
                    )}
                  </div>

                  {!isHumanParserInstalled ? (
                    <div className="space-y-2 pt-0.5">
                      <p className="text-[11px] text-brand-muted leading-snug">
                        {t("images.maskCanvas.autoMaskModuleHint")}
                      </p>
                      <button
                        type="button"
                        onClick={() => {
                          setIsAutoMaskOpen(false);
                          onRequestDownloadHumanParser?.();
                        }}
                        className="w-full py-1.5 px-2.5 rounded-lg bg-brand-accent text-black font-bold text-xs flex items-center justify-center gap-1.5 hover:brightness-110 transition-all cursor-pointer"
                      >
                        <Download className="w-3.5 h-3.5" />
                        <span>{t("images.maskCanvas.downloadModule")}</span>
                      </button>
                    </div>
                  ) : (
                    <>
                      <div className="grid grid-cols-2 gap-1.5">
                        {AUTO_MASK_OPTIONS.map((opt) => (
                          <button
                            key={opt.id}
                            type="button"
                            onClick={() => handleApplyAutoMask(opt.id, opt.label)}
                            className="py-1.5 px-2 rounded-lg text-xs font-semibold bg-brand-input/70 hover:bg-brand-accent hover:text-black text-white border border-brand-border hover:border-brand-accent transition-all text-center cursor-pointer"
                          >
                            {opt.label}
                          </button>
                        ))}
                      </div>

                      {hasMask && (
                        <div className="pt-1.5 border-t border-brand-border flex items-center justify-between gap-2">
                          <span className="text-[10px] text-brand-muted font-medium">
                            {t("images.maskCanvas.actionLabel")}
                          </span>
                          <div className="grid grid-cols-2 gap-1 p-0.5 bg-brand-black rounded-md border border-brand-border">
                            <button
                              type="button"
                              onClick={() => setAutoMaskMode("replace")}
                              className={`px-2 py-0.5 rounded text-[10px] font-semibold transition-all cursor-pointer ${
                                autoMaskMode === "replace"
                                  ? "bg-brand-accent text-black font-bold"
                                  : "text-brand-muted hover:text-white"
                              }`}
                            >
                              {t("images.maskCanvas.actionReplace")}
                            </button>
                            <button
                              type="button"
                              onClick={() => setAutoMaskMode("add")}
                              className={`px-2 py-0.5 rounded text-[10px] font-semibold transition-all cursor-pointer ${
                                autoMaskMode === "add"
                                  ? "bg-brand-accent text-black font-bold"
                                  : "text-brand-muted hover:text-white"
                              }`}
                            >
                              {t("images.maskCanvas.actionAdd")}
                            </button>
                          </div>
                        </div>
                      )}
                    </>
                  )}
                </div>
              )}
            </div>

            {/* Undo Button */}
            <button
              type="button"
              onClick={handleUndo}
              disabled={historyCount === 0}
              className="flex items-center space-x-1 px-2 py-1.5 bg-brand-input hover:bg-brand-border text-brand-muted hover:text-white rounded-lg text-xs font-medium border border-brand-border transition-colors disabled:opacity-40 disabled:cursor-not-allowed cursor-pointer"
              title={t("images.maskCanvas.undoTitle")}
              aria-label={t("images.maskCanvas.undoAria")}
            >
              <Undo2 className="w-3.5 h-3.5" />
            </button>

            {/* Restore Last Mask Button */}
            {!hasMask && Boolean(lastMaskDataUrl) && Boolean(onRestoreLastMask) && (
              <button
                type="button"
                onClick={onRestoreLastMask}
                className="flex items-center space-x-1 px-2 py-1.5 bg-brand-accent/15 hover:bg-brand-accent/25 text-brand-accent rounded-lg text-xs font-semibold border border-brand-accent/50 transition-colors cursor-pointer"
                title={t("images.maskCanvas.restoreMaskTitle")}
              >
                <History className="w-3.5 h-3.5" />
                {!compact && <span className="hidden sm:inline">{t("images.maskCanvas.restoreMask")}</span>}
              </button>
            )}

            {/* Invert Mask Button */}
            <button
              type="button"
              onClick={handleInvertMask}
              className="flex items-center space-x-1 px-2 py-1.5 bg-brand-input hover:bg-brand-border text-brand-muted hover:text-white rounded-lg text-xs font-medium border border-brand-border transition-colors cursor-pointer"
              title={t("images.maskCanvas.invertTitle")}
              aria-label={t("images.maskCanvas.invertAria")}
            >
              <Contrast className="w-3.5 h-3.5" />
            </button>

            {/* Toggle Mask Visibility Button */}
            <button
              type="button"
              onClick={() => setShowMask((v) => !v)}
              disabled={!hasMask}
              className={`flex items-center space-x-1 px-2 py-1.5 rounded-lg text-xs font-medium border transition-colors disabled:opacity-40 disabled:cursor-not-allowed cursor-pointer ${
                !showMask && hasMask
                  ? "bg-brand-accent/15 text-brand-accent border-brand-accent/60"
                  : "bg-brand-input hover:bg-brand-border text-brand-muted hover:text-white border-brand-border"
              }`}
              title={showMask ? t("images.maskCanvas.hideMaskTitle") : t("images.maskCanvas.showMaskTitle")}
              aria-label={showMask ? t("images.maskCanvas.hideMaskAria") : t("images.maskCanvas.showMaskAria")}
            >
              {showMask ? <Eye className="w-3.5 h-3.5" /> : <EyeOff className="w-3.5 h-3.5" />}
            </button>

            {/* Clear Mask Button */}
            <button
              type="button"
              onClick={() => clearMask(true)}
              disabled={!hasMask}
              className="flex items-center space-x-1 px-2 py-1.5 bg-brand-input hover:bg-rose-950/40 text-brand-muted hover:text-rose-300 rounded-lg text-xs font-medium border border-brand-border transition-colors disabled:opacity-40 disabled:cursor-not-allowed cursor-pointer"
              title={t("images.maskCanvas.resetMaskTitle")}
            >
              <Trash2 className="w-3.5 h-3.5" />
              {!compact && <span className="hidden sm:inline">{t("images.maskCanvas.resetMask")}</span>}
            </button>

            {/* SAM3 Click / Text Segmentation Toggle */}
            <button
              type="button"
              onClick={() => setSam3Open((v) => !v)}
              className={`flex items-center space-x-1 px-2 py-1.5 rounded-lg text-xs font-semibold border transition-colors cursor-pointer ${
                sam3Open
                  ? "bg-brand-accent text-black border-brand-accent"
                  : "bg-brand-input hover:bg-brand-border text-brand-muted hover:text-white border-brand-border"
              }`}
              title={t("images.maskCanvas.sam3Title")}
            >
              <MousePointerClick className="w-3.5 h-3.5" />
              {!compact && <span className="hidden md:inline">SAM3</span>}
            </button>

            {/* Instant Magic Eraser (MI-GAN ONNX, <1s CPU) */}
            <button
              type="button"
              onClick={handleMagicEraseClick}
              disabled={isMagicErasing || isDownloadingMigan || (isMiganInstalled && !hasMask)}
              className={`flex items-center space-x-1 px-2 py-1.5 rounded-lg text-xs font-bold border transition-colors disabled:opacity-40 disabled:cursor-not-allowed cursor-pointer ${
                isMiganInstalled && hasMask
                  ? "bg-brand-accent/20 hover:bg-brand-accent/30 text-brand-accent border-brand-accent/60"
                  : "bg-brand-input hover:bg-brand-border text-brand-muted hover:text-white border-brand-border"
              }`}
              title={
                isMiganInstalled
                  ? t("images.maskCanvas.miganTitleReady")
                  : t("images.maskCanvas.miganTitleMissing")
              }
            >
              {isMagicErasing || isDownloadingMigan ? (
                <Loader2 className="w-3.5 h-3.5 animate-spin" />
              ) : isMiganInstalled ? (
                <Wand2 className="w-3.5 h-3.5" />
              ) : (
                <Download className="w-3.5 h-3.5" />
              )}
              {!compact && (
                <span className="hidden sm:inline">
                  {isDownloadingMigan
                    ? "MI-GAN…"
                    : isMagicErasing
                    ? t("images.maskCanvas.miganErasing")
                    : isMiganInstalled
                    ? t("images.maskCanvas.miganReady")
                    : t("images.maskCanvas.miganDownload")}
                </span>
              )}
            </button>

            {/* Brush Size Slider */}
            <div className="flex items-center space-x-1.5 bg-brand-input/50 px-2 py-1.5 rounded-lg border border-brand-border/60">
              <span className="text-[11px] text-brand-muted font-medium whitespace-nowrap">
                {!compact && t("images.maskCanvas.sizePrefix")}
                <span className="font-mono text-white tabular-nums">{brushSize}px</span>
              </span>
              <input
                type="range"
                min="5"
                max="120"
                value={brushSize}
                onChange={(e) => setBrushSize(Number(e.target.value))}
                className={`${compact ? "w-14" : "w-20"} accent-brand-accent cursor-pointer`}
              />
            </div>

            {/* Zoom Controls (available in standard mask mode) */}
            {!showExpandFrame && (
              <div
                className="flex items-center gap-0.5 bg-brand-input/50 px-1.5 py-1 rounded-lg border border-brand-border/60"
                title={t("images.maskCanvas.zoomTitle")}
              >
                <button
                  type="button"
                  onClick={() => applyZoom(zoom / 1.25)}
                  disabled={zoom <= 1.01}
                  className="p-0.5 rounded text-brand-muted hover:text-white disabled:opacity-35 cursor-pointer"
                  aria-label={t("images.maskCanvas.zoomOutAria")}
                >
                  <ZoomOut className="w-3.5 h-3.5" />
                </button>
                <button
                  type="button"
                  onClick={() => applyZoom(1)}
                  className="px-1.5 text-[11px] font-mono text-white hover:text-brand-accent tabular-nums cursor-pointer"
                  title={t("images.maskCanvas.zoomResetTitle")}
                >
                  {Math.round(zoom * 100)}%
                </button>
                <button
                  type="button"
                  onClick={() => applyZoom(zoom * 1.25)}
                  disabled={zoom >= 5}
                  className="p-0.5 rounded text-brand-muted hover:text-white disabled:opacity-35 cursor-pointer"
                  aria-label={t("images.maskCanvas.zoomInAria")}
                >
                  <ZoomIn className="w-3.5 h-3.5" />
                </button>
              </div>
            )}
          </div>

          {/* Base Image Actions (Replace / Remove) */}
          <div className="flex items-center gap-1.5">
            <div className="relative" ref={replaceMenuRef}>
              <button
                type="button"
                aria-expanded={isReplaceMenuOpen}
                onClick={() => setIsReplaceMenuOpen((v) => !v)}
                className={`flex items-center space-x-1.5 ${
                  compact ? "px-2 py-1.5" : "px-2.5 py-1.5"
                } bg-brand-input hover:bg-brand-border text-white hover:text-brand-accent rounded-lg text-xs font-semibold border border-brand-border hover:border-brand-accent/60 transition-colors cursor-pointer`}
                title={t("images.maskCanvas.replaceTitle")}
              >
                <RefreshCw className="w-3.5 h-3.5 text-brand-accent" />
                {!compact && <span>{t("images.maskCanvas.replace")}</span>}
              </button>

              {isReplaceMenuOpen && (
                <div className="absolute right-0 top-full mt-1.5 w-48 z-40 rounded-xl bg-brand-card border border-brand-accent/70 p-2 flex flex-col gap-1.5 shadow-2xl">
                  <button
                    type="button"
                    onClick={() => {
                      setIsReplaceMenuOpen(false);
                      void handleOpenDiskPicker();
                    }}
                    className="w-full flex items-center justify-center gap-1.5 px-2.5 py-1.5 rounded-lg bg-brand-accent hover:bg-brand-accent-hover text-black text-[11px] font-bold transition-colors cursor-pointer"
                  >
                    <Upload className="w-3.5 h-3.5" />
                    <span>{t("images.maskCanvas.pickDisk")}</span>
                  </button>
                  {onOpenGallery && (
                    <button
                      type="button"
                      onClick={() => {
                        setIsReplaceMenuOpen(false);
                        onOpenGallery();
                      }}
                      className="w-full flex items-center justify-center gap-1.5 px-2.5 py-1.5 rounded-lg bg-brand-input hover:bg-brand-border text-white text-[11px] font-semibold border border-brand-border transition-colors cursor-pointer"
                    >
                      <FolderOpen className="w-3.5 h-3.5 text-brand-accent" />
                      <span>{t("images.maskCanvas.pickGallery")}</span>
                    </button>
                  )}
                </div>
              )}
            </div>

            <button
              type="button"
              onClick={handleRemoveBaseImage}
              className="flex items-center space-x-1 px-2 py-1.5 bg-brand-input hover:bg-rose-950/60 text-brand-muted hover:text-rose-300 rounded-lg text-xs font-medium border border-brand-border hover:border-rose-500/50 transition-colors cursor-pointer"
              title={t("images.maskCanvas.removeSourceTitle")}
              aria-label={t("images.maskCanvas.removeSourceAria")}
            >
              <X className="w-3.5 h-3.5" />
            </button>
          </div>
        </div>
      )}

      {/* SAM3 ONNX Q4 Sub-bar (text / click segmentation without ComfyUI VRAM) */}
      {sam3Open && !showExpandFrame && (
        <div className="mb-2 px-2.5 py-2 rounded-xl border border-brand-border bg-brand-card/90 flex flex-wrap items-center justify-between gap-2 shrink-0">
          {!isSam3Installed ? (
            <div className="flex flex-wrap items-center justify-between gap-2 w-full text-[11px] text-amber-200">
              <span>
                {t("images.maskCanvas.sam3PanelHint")}
              </span>
              <button
                type="button"
                disabled={isDownloadingSam3}
                onClick={() => onDownloadSam3?.()}
                className="px-2.5 py-1 rounded-md bg-brand-accent hover:bg-brand-accent-hover text-black font-bold text-[11px] flex items-center gap-1.5 disabled:opacity-60 cursor-pointer shrink-0"
              >
                {isDownloadingSam3 ? (
                  <Loader2 className="w-3.5 h-3.5 animate-spin" />
                ) : (
                  <Download className="w-3.5 h-3.5" />
                )}
                <span>{isDownloadingSam3 ? t("images.maskCanvas.sam3Downloading") : t("images.maskCanvas.sam3DownloadBtn")}</span>
              </button>
            </div>
          ) : (
            <>
              <div className="flex flex-wrap items-center gap-1.5 flex-1 min-w-[220px]">
                <input
                  type="text"
                  value={sam3Text}
                  onChange={(e) => setSam3Text(e.target.value)}
                  onKeyDown={(e) => {
                    if (e.key === "Enter" && sam3Text.trim()) {
                      e.preventDefault();
                      void runSam3Segment(sam3Text.trim(), null);
                    }
                  }}
                  placeholder={t("images.maskCanvas.sam3Placeholder")}
                  className="flex-1 min-w-[160px] px-2.5 py-1 rounded-lg bg-brand-black border border-brand-border text-xs text-white placeholder:text-brand-muted/70 focus:outline-none focus:border-brand-accent"
                />
                <button
                  type="button"
                  disabled={sam3Busy || !sam3Text.trim()}
                  onClick={() => void runSam3Segment(sam3Text.trim(), null)}
                  title={t("images.maskCanvas.sam3RunTitle")}
                  className="px-2.5 py-1 rounded-lg bg-brand-accent hover:bg-brand-accent-hover text-black text-xs font-bold disabled:opacity-45 cursor-pointer"
                >
                  {sam3Busy ? t("images.maskCanvas.sam3Analyzing") : t("images.maskCanvas.sam3SelectBtn")}
                </button>
                <button
                  type="button"
                  aria-pressed={sam3ClickMode}
                  onClick={() => setSam3ClickMode((v) => !v)}
                  className={`px-2.5 py-1 rounded-lg text-xs font-semibold border flex items-center gap-1 cursor-pointer ${
                    sam3ClickMode
                      ? "bg-brand-accent/20 text-brand-accent border-brand-accent"
                      : "bg-brand-input text-brand-muted border-brand-border hover:text-white"
                  }`}
                  title={t("images.maskCanvas.sam3ClickModeTitle")}
                >
                  <MousePointerClick className="w-3.5 h-3.5" />
                  <span>{t("images.maskCanvas.sam3ClickMode")}</span>
                </button>
                <label className="inline-flex items-center gap-1 text-[11px] text-brand-muted cursor-pointer ml-1">
                  <input
                    type="checkbox"
                    checked={sam3AddMode}
                    onChange={(e) => setSam3AddMode(e.target.checked)}
                    className="accent-brand-accent cursor-pointer"
                  />
                  <span>{t("images.maskCanvas.sam3AddToMask")}</span>
                </label>
              </div>
              {sam3Status && (
                <span className="text-[10px] font-mono text-brand-accent shrink-0">
                  {sam3Status}
                </span>
              )}
            </>
          )}
        </div>
      )}

      {/* Canvas / Image Work Area */}
      <div
        ref={containerRef}
        onWheel={(e) => {
          if (!baseImage || showExpandFrame) return;
          e.preventDefault();
          const factor = e.deltaY < 0 ? 1.18 : 1 / 1.18;
          applyZoom(zoom * factor);
        }}
        onDragEnter={(e) => {
          e.preventDefault();
          e.stopPropagation();
          setIsDragOver(true);
        }}
        onDragOver={(e) => {
          e.preventDefault();
          e.stopPropagation();
          if (e.dataTransfer) e.dataTransfer.dropEffect = "copy";
          if (!isDragOver) setIsDragOver(true);
        }}
        onDragLeave={(e) => {
          if (e.currentTarget.contains(e.relatedTarget as Node)) return;
          setIsDragOver(false);
        }}
        onDrop={handleDrop}
        className={`flex-1 min-h-0 rounded-2xl border bg-brand-card/40 flex items-center justify-center relative overflow-hidden p-4 group transition-all ${
          isDragOver
            ? "border-brand-accent ring-2 ring-brand-accent/40 bg-brand-accent/5"
            : "border-brand-border"
        }`}
      >
        {autoMaskLoadingLabel && (
          <div className="pointer-events-none absolute top-3 left-1/2 -translate-x-1/2 z-30 flex items-center gap-2 px-3 py-1.5 rounded-full bg-black/85 text-white border border-brand-accent/70 shadow-lg text-xs font-semibold">
            <Loader2 className="w-3.5 h-3.5 animate-spin text-brand-accent" />
            <span>{t("images.maskCanvas.autoMaskLoading", { label: autoMaskLoadingLabel })}</span>
          </div>
        )}

        {!autoMaskLoadingLabel && autoMaskHint && (
          <div className="absolute top-3 left-1/2 -translate-x-1/2 z-30 flex items-center gap-2 px-3 py-1.5 rounded-full bg-black/85 text-amber-300 border border-amber-400/60 shadow-lg text-[11px] font-medium max-w-[90%]">
            <AlertCircle className="w-3.5 h-3.5 shrink-0" />
            <span className="truncate">{autoMaskHint}</span>
            <button
              type="button"
              onClick={() => setAutoMaskHint(null)}
              className="text-white/70 hover:text-white ml-1 cursor-pointer"
              aria-label={t("images.maskCanvas.dismissHintAria")}
            >
              <X className="w-3 h-3" />
            </button>
          </div>
        )}

      {isDragOver && baseImage && (
          <div className="pointer-events-none absolute inset-3 z-30 rounded-xl border-2 border-dashed border-brand-accent bg-brand-black/80 backdrop-blur-sm flex flex-col items-center justify-center text-center p-4">
            <Upload className="w-8 h-8 text-brand-accent mb-2" />
            <span className="text-sm font-bold text-white">{t("images.maskCanvas.dropReplaceTitle")}</span>
            <span className="text-xs text-brand-muted mt-1">
              {t("images.maskCanvas.dropReplaceSub")}
            </span>
          </div>
        )}

        {baseImage ? (
          outpaintMetrics ? (
            /* Interactive Outpaint Expand Frame around source image */
            <div className="relative flex flex-col items-center justify-center w-full h-full min-h-0">
              {/* Top status, scale slider & interaction mode bar for interactive Expand */}
              <div className="mb-2 flex flex-wrap items-center justify-center gap-2 z-20 shrink-0">
                <span className="px-2.5 py-1 rounded-lg bg-brand-black/85 border border-brand-border text-[11px] font-mono font-bold text-white">
                  {hasOutpaint
                    ? t("images.maskCanvas.outpaintDimsExpanded", { w: outpaintMetrics.totalW, h: outpaintMetrics.totalH })
                    : t("images.maskCanvas.outpaintDimsSource", { w: outpaintMetrics.totalW, h: outpaintMetrics.totalH })}
                </span>
                {onOutpaintPadChange && (
                  <>
                    {/* Scale source image inside frame */}
                    <div
                      className="flex items-center gap-1.5 px-2 py-0.5 rounded-lg bg-brand-input/70 border border-brand-border"
                      title={t("images.maskCanvas.sourceScaleTitle")}
                    >
                      <span className="text-[10px] text-brand-muted whitespace-nowrap">
                        {t("images.maskCanvas.sourceScaleLabel")} <span className="font-mono text-white">{currentSourceScalePct}%</span>
                      </span>
                      <input
                        type="range"
                        min="30"
                        max="100"
                        step="5"
                        value={currentSourceScalePct}
                        onChange={(e) => handleSourceScalePctChange(Number(e.target.value))}
                        className="w-20 accent-brand-accent cursor-pointer"
                      />
                    </div>

                    {/* Toggle drag-photo vs paint-mask */}
                    <div className="inline-flex rounded-lg border border-brand-border bg-brand-input/70 p-0.5">
                      <button
                        type="button"
                        onClick={() => setExpandInteraction("move")}
                        className={`flex items-center gap-1 px-2 py-0.5 rounded-md text-[10px] font-bold transition-colors cursor-pointer ${
                          expandInteraction === "move"
                            ? "bg-brand-accent text-black"
                            : "text-brand-muted hover:text-white"
                        }`}
                        title={t("images.maskCanvas.movePhotoTitle")}
                      >
                        <Move className="w-3 h-3" />
                        <span>{t("images.maskCanvas.movePhoto")}</span>
                      </button>
                      <button
                        type="button"
                        onClick={() => setExpandInteraction("mask")}
                        className={`flex items-center gap-1 px-2 py-0.5 rounded-md text-[10px] font-bold transition-colors cursor-pointer ${
                          expandInteraction === "mask"
                            ? "bg-brand-accent text-black"
                            : "text-brand-muted hover:text-white"
                        }`}
                        title={t("images.maskCanvas.maskToolTitle")}
                      >
                        <Paintbrush className="w-3 h-3" />
                        <span>{t("images.maskCanvas.maskTool")}</span>
                      </button>
                    </div>
                  </>
                )}
                {hasOutpaint && onOutpaintPadChange && (
                  <button
                    type="button"
                    onClick={() =>
                      onOutpaintPadChange({ left: 0, right: 0, top: 0, bottom: 0, feather: 40 })
                    }
                    className="px-2 py-0.5 rounded-md bg-brand-input hover:bg-brand-border text-[11px] text-brand-muted hover:text-white border border-brand-border transition-colors cursor-pointer"
                  >
                    {t("images.maskCanvas.resetEdges")}
                  </button>
                )}
              </div>

              <div
                className={`relative rounded-xl border-2 border-dashed shadow-2xl transition-colors ${
                  draggingEdge
                    ? "border-brand-accent bg-brand-accent/15"
                    : "border-brand-accent/75 bg-brand-accent/10"
                }`}
                style={{
                  width: `${outpaintMetrics.frameW}px`,
                  height: `${outpaintMetrics.frameH}px`,
                }}
              >
                {/* Padding hints on expanded sides */}
                {outpaintMetrics.pad.left > 0 && (
                  <span className="pointer-events-none absolute left-2 top-1/2 -translate-y-1/2 px-1.5 py-0.5 rounded bg-brand-black/85 border border-brand-accent/50 text-[10px] font-mono text-brand-accent z-20">
                    +{outpaintMetrics.pad.left}px
                  </span>
                )}
                {outpaintMetrics.pad.right > 0 && (
                  <span className="pointer-events-none absolute right-2 top-1/2 -translate-y-1/2 px-1.5 py-0.5 rounded bg-brand-black/85 border border-brand-accent/50 text-[10px] font-mono text-brand-accent z-20">
                    +{outpaintMetrics.pad.right}px
                  </span>
                )}
                {outpaintMetrics.pad.top > 0 && (
                  <span className="pointer-events-none absolute top-2 left-1/2 -translate-x-1/2 px-1.5 py-0.5 rounded bg-brand-black/85 border border-brand-accent/50 text-[10px] font-mono text-brand-accent z-20">
                    +{outpaintMetrics.pad.top}px
                  </span>
                )}
                {outpaintMetrics.pad.bottom > 0 && (
                  <span className="pointer-events-none absolute bottom-2 left-1/2 -translate-x-1/2 px-1.5 py-0.5 rounded bg-brand-black/85 border border-brand-accent/50 text-[10px] font-mono text-brand-accent z-20">
                    +{outpaintMetrics.pad.bottom}px
                  </span>
                )}

                {/* Source image positioned accurately inside the expanded canvas */}
                <div
                  className="absolute"
                  style={{
                    left: `${outpaintMetrics.imgLeft}px`,
                    top: `${outpaintMetrics.imgTop}px`,
                    width: `${outpaintMetrics.imgW}px`,
                    height: `${outpaintMetrics.imgH}px`,
                  }}
                >
                  <img
                    ref={(el) => {
                      imgRef.current = el;
                      if (el && el.complete) updateCanvasDimensions();
                    }}
                    src={convertFileSrc(baseImage)}
                    alt={t("images.maskCanvas.outpaintImgAlt")}
                    onLoad={updateCanvasDimensions}
                    className="w-full h-full object-fill rounded shadow-lg block pointer-events-none select-none"
                  />
                  <canvas
                    ref={canvasRef}
                    onPointerDown={
                      expandInteraction === "move" && onOutpaintPadChange
                        ? startOutpaintDrag("move")
                        : handlePointerDown
                    }
                    onPointerMove={
                      expandInteraction === "move" && onOutpaintPadChange
                        ? undefined
                        : handlePointerMove
                    }
                    onPointerUp={
                      expandInteraction === "move" && onOutpaintPadChange
                        ? undefined
                        : handlePointerUp
                    }
                    onPointerCancel={
                      expandInteraction === "move" && onOutpaintPadChange
                        ? undefined
                        : handlePointerUp
                    }
                    onMouseEnter={() => setIsHovering(true)}
                    onMouseLeave={() => {
                      setIsHovering(false);
                      setMousePos(null);
                    }}
                    style={{ opacity: showMask ? 1 : 0 }}
                    className={`absolute inset-0 w-full h-full touch-none rounded transition-opacity ${
                      expandInteraction === "move" && onOutpaintPadChange
                        ? draggingEdge === "move"
                          ? "cursor-grabbing"
                          : "cursor-grab"
                        : "cursor-crosshair"
                    }`}
                  />
                </div>

                {/* Interactive Drag Handles (4 edges + 4 corners) */}
                {onOutpaintPadChange && (
                  <>
                    {/* Top Edge */}
                    <div
                      onPointerDown={startOutpaintDrag("top")}
                      title={t("images.maskCanvas.expandTop")}
                      className="absolute -top-2.5 left-4 right-4 h-5 cursor-ns-resize z-30 flex items-center justify-center group/h"
                    >
                      <div className="w-12 h-1.5 rounded-full bg-brand-accent shadow border border-black/40 group-hover/h:scale-110 transition-transform" />
                    </div>
                    {/* Bottom Edge */}
                    <div
                      onPointerDown={startOutpaintDrag("bottom")}
                      title={t("images.maskCanvas.expandBottom")}
                      className="absolute -bottom-2.5 left-4 right-4 h-5 cursor-ns-resize z-30 flex items-center justify-center group/h"
                    >
                      <div className="w-12 h-1.5 rounded-full bg-brand-accent shadow border border-black/40 group-hover/h:scale-110 transition-transform" />
                    </div>
                    {/* Left Edge */}
                    <div
                      onPointerDown={startOutpaintDrag("left")}
                      title={t("images.maskCanvas.expandLeft")}
                      className="absolute -left-2.5 top-4 bottom-4 w-5 cursor-ew-resize z-30 flex items-center justify-center group/h"
                    >
                      <div className="h-12 w-1.5 rounded-full bg-brand-accent shadow border border-black/40 group-hover/h:scale-110 transition-transform" />
                    </div>
                    {/* Right Edge */}
                    <div
                      onPointerDown={startOutpaintDrag("right")}
                      title={t("images.maskCanvas.expandRight")}
                      className="absolute -right-2.5 top-4 bottom-4 w-5 cursor-ew-resize z-30 flex items-center justify-center group/h"
                    >
                      <div className="h-12 w-1.5 rounded-full bg-brand-accent shadow border border-black/40 group-hover/h:scale-110 transition-transform" />
                    </div>
                    {/* Corners */}
                    <div
                      onPointerDown={startOutpaintDrag("top-left")}
                      className="absolute -top-2 -left-2 w-4 h-4 rounded-full bg-brand-accent border-2 border-brand-black shadow cursor-nwse-resize z-30 hover:scale-125 transition-transform"
                    />
                    <div
                      onPointerDown={startOutpaintDrag("top-right")}
                      className="absolute -top-2 -right-2 w-4 h-4 rounded-full bg-brand-accent border-2 border-brand-black shadow cursor-nesw-resize z-30 hover:scale-125 transition-transform"
                    />
                    <div
                      onPointerDown={startOutpaintDrag("bottom-left")}
                      className="absolute -bottom-2 -left-2 w-4 h-4 rounded-full bg-brand-accent border-2 border-brand-black shadow cursor-nesw-resize z-30 hover:scale-125 transition-transform"
                    />
                    <div
                      onPointerDown={startOutpaintDrag("bottom-right")}
                      className="absolute -bottom-2 -right-2 w-4 h-4 rounded-full bg-brand-accent border-2 border-brand-black shadow cursor-nwse-resize z-30 hover:scale-125 transition-transform"
                    />
                  </>
                )}
              </div>
            </div>
          ) : (
            <div
              className="relative inline-block shrink-0 origin-center"
              style={{
                ...(standardFitDims
                  ? { width: `${standardFitDims.w}px`, height: `${standardFitDims.h}px` }
                  : {}),
                transform: `translate(${pan.x}px, ${pan.y}px) scale(${zoom})`,
                transition: isPanning ? "none" : "transform 60ms ease-out",
              }}
            >
              {/* Base Image Layer */}
              <img
                ref={(el) => {
                  imgRef.current = el;
                  if (el && el.complete) updateCanvasDimensions();
                }}
                src={convertFileSrc(baseImage)}
                alt={t("images.maskCanvas.editImgAlt")}
                onLoad={updateCanvasDimensions}
                className={
                  standardFitDims
                    ? "w-full h-full object-fill rounded-xl shadow-2xl block pointer-events-none select-none"
                    : "max-h-full max-w-full object-contain rounded-xl shadow-2xl block pointer-events-none select-none"
                }
              />

              {/* Interactive Drawing Canvas Layer */}
              <canvas
                ref={canvasRef}
                onPointerDown={handlePointerDown}
                onPointerMove={handlePointerMove}
                onPointerUp={handlePointerUp}
                onPointerCancel={handlePointerUp}
                onMouseEnter={() => setIsHovering(true)}
                onMouseLeave={() => {
                  setIsHovering(false);
                  setMousePos(null);
                }}
                style={{ opacity: showMask ? 1 : 0 }}
                className={`absolute inset-0 w-full h-full touch-none rounded-xl transition-opacity ${
                  isPanning
                    ? "cursor-grabbing"
                    : isSpaceDown
                    ? "cursor-grab"
                    : "cursor-crosshair"
                }`}
              />
            </div>
          )
        ) : (
          <div className="max-w-lg w-full space-y-5 text-center p-6">
            <div
              onClick={() => void handleOpenDiskPicker()}
              className="w-full py-12 px-6 rounded-2xl border-2 border-dashed border-brand-border hover:border-brand-accent/70 bg-brand-input/20 flex flex-col items-center justify-center cursor-pointer transition-colors"
            >
              <div className="w-14 h-14 rounded-2xl bg-brand-input border border-brand-border flex items-center justify-center mb-3">
                <Upload className="w-7 h-7 text-brand-muted group-hover:text-brand-accent transition-colors" />
              </div>
              <h4 className="text-base font-extrabold text-white mb-2">
                {t("images.maskCanvas.emptyTitle")}
              </h4>
              <p className="text-xs text-brand-muted leading-relaxed max-w-md">
                {t("images.maskCanvas.emptySub")}
              </p>
            </div>

            <div className="flex items-center justify-center space-x-3">
              <button
                type="button"
                onClick={() => void handleOpenDiskPicker()}
                className="px-4 py-2 bg-brand-input hover:bg-brand-border text-white text-xs font-semibold rounded-lg border border-brand-border transition-colors cursor-pointer"
              >
                {t("images.maskCanvas.browseFiles")}
              </button>

              {onOpenGallery && (
                <button
                  type="button"
                  onClick={onOpenGallery}
                  className="px-4 py-2 bg-brand-accent hover:bg-brand-accent-hover text-black text-xs font-extrabold rounded-lg shadow-sm flex items-center space-x-1.5 transition-all cursor-pointer"
                >
                  <FolderOpen className="w-3.5 h-3.5" />
                  <span>{t("images.maskCanvas.pickGallery")}</span>
                </button>
              )}
            </div>
          </div>
        )}

        {/* Circular Follower Brush Cursor Indicator (container screen space — never double-scaled by zoom) */}
        {baseImage &&
          isHovering &&
          mousePos &&
          !isSpaceDown &&
          !isPanning &&
          !(outpaintMetrics && expandInteraction === "move" && onOutpaintPadChange) && (
            <div
              className="pointer-events-none absolute z-30 rounded-full border border-brand-accent bg-brand-accent/25 -translate-x-1/2 -translate-y-1/2 transition-none"
              style={{
                left: `${mousePos.x}px`,
                top: `${mousePos.y}px`,
                width: `${brushSize}px`,
                height: `${brushSize}px`,
              }}
            />
          )}

        <input
          ref={fileInputRef}
          type="file"
          accept="image/*"
          className="hidden"
          onChange={handleFileUpload}
        />
      </div>
    </div>
  );
};
