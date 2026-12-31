import React, { useEffect, useRef, useState } from "react";
import {
  Users,
  Shirt,
  Upload,
  X,
  Plus,
  Check,
  FolderOpen,
  AlertCircle,
  Loader2,
  Download,
} from "lucide-react";
import { ClothingMode, LayoutPreset, RefSlotProcessMode } from "../../types/generation";
import { ImageBaseModel } from "../../types/prompt";
import {
  convertFileSrc,
  extractHumanParseCutout,
  isTauri,
  pickImageFile,
} from "../../utils/tauri";
import { readImageFileAsDataUrl } from "../../utils/imageFile";
import { CharacterSheetPresetSvg } from "./CharacterSheetPresetSvg";
import { useI18n } from "../../i18n";

const CS_STITCH_SPACING = 6;

function resolveDynamicSheetResolutionLabel(
  preset: "basic_4" | "standard_5" | "head_6" | "outfit_4",
  vramGb: number,
  isDraft: boolean,
  isQwen21: boolean,
  t: (key: any, params?: Record<string, string | number>) => string
): string {
  const tier =
    vramGb > 0.1 && vramGb < 11.0
      ? "low"
      : vramGb >= 11.0 && vramGb < 15.0
      ? "mid"
      : "high";

  let sheetW = 2400;
  let sheetH = 1280;
  if (preset === "standard_5") {
    const [pw, ph, bw, bh] = isDraft
      ? [384, 384, 384, 768]
      : tier === "low"
      ? [512, 512, 448, 1024]
      : tier === "mid"
      ? isQwen21
        ? [608, 608, 544, 1216]
        : [576, 576, 512, 1152]
      : [640, 640, 576, 1280];
    sheetW = pw + CS_STITCH_SPACING + bw * 3 + CS_STITCH_SPACING * 2;
    sheetH = Math.max(ph * 2 + CS_STITCH_SPACING, bh);
    return `~${sheetW}×${sheetH} (2+3)`;
  }
  if (preset === "basic_4") {
    const [pw, , bw, bh] = isDraft
      ? isQwen21
        ? [512, 832, 384, 832]
        : [512, 896, 384, 896]
      : tier === "low"
      ? [640, 1024, 448, 1024]
      : tier === "mid"
      ? [704, 1152, 512, 1152]
      : isQwen21
      ? [736, 1216, 544, 1216]
      : [768, 1280, 576, 1280];
    sheetW = bw * 3 + pw + CS_STITCH_SPACING * 3;
    sheetH = bh;
    return t("images.charSheet.frameByFrame", { w: sheetW, h: sheetH });
  }
  if (preset === "head_6") {
    const [pw, ph] = isDraft
      ? [448, 512]
      : tier === "low"
      ? [512, 640]
      : tier === "mid"
      ? isQwen21
        ? [672, 800]
        : [640, 768]
      : [768, 896];
    sheetW = pw * 3 + CS_STITCH_SPACING * 2;
    sheetH = ph * 2 + CS_STITCH_SPACING;
    return `~${sheetW}×${sheetH} (3×2)`;
  }
  const [bw, bh] = isDraft
    ? [384, 768]
    : tier === "low"
    ? [448, 960]
    : tier === "mid"
    ? isQwen21
      ? [512, 1088]
      : [512, 1024]
    : isQwen21
    ? [544, 1152]
    : [576, 1152];
  sheetW = bw * 4 + CS_STITCH_SPACING * 3;
  sheetH = bh;
  return t("images.charSheet.headless", { w: sheetW, h: sheetH });
}

interface CharacterSheetSectionProps {
  layout: LayoutPreset;
  onLayoutChange: (layout: LayoutPreset) => void;
  charRef: string | null;
  onCharRefChange: (url: string | null) => void;
  charRefs?: string[];
  onCharRefsChange?: (urls: string[]) => void;
  outfitRef: string | null;
  onOutfitRefChange: (url: string | null) => void;
  outfitRefMode?: RefSlotProcessMode;
  onOutfitRefModeChange?: (mode: RefSlotProcessMode) => void;
  workspacePath?: string;
  isHumanParserInstalled?: boolean;
  isGenerationBusy?: boolean;
  onSlotCutoutBusyChange?: (busy: boolean) => void;
  onRequestDownloadHumanParser?: () => void;
  expressionsMode?: boolean;
  clothingMode?: ClothingMode;
  imageBaseModel?: ImageBaseModel;
  gpuVramGb?: number;
  draftMode?: boolean;
  onOpenGallery?: (slot: "char" | "char_0" | "char_1" | "char_2" | "outfit") => void;
  onError?: (msg: string) => void;
}

export const CharacterSheetSection: React.FC<CharacterSheetSectionProps> = ({
  layout,
  onLayoutChange,
  charRef,
  onCharRefChange,
  charRefs = ["", "", ""],
  onCharRefsChange,
  outfitRef,
  onOutfitRefChange,
  outfitRefMode = "as_is",
  onOutfitRefModeChange,
  workspacePath = "",
  isHumanParserInstalled = false,
  isGenerationBusy = false,
  onSlotCutoutBusyChange,
  onRequestDownloadHumanParser,
  expressionsMode = false,
  clothingMode = "clothed",
  imageBaseModel = "base",
  gpuVramGb = 16,
  draftMode = false,
  onOpenGallery,
  onError,
}) => {
  const { t } = useI18n();
  const charInputRef = useRef<HTMLInputElement>(null);
  const outfitInputRef = useRef<HTMLInputElement>(null);
  const [localError, setLocalError] = useState<string | null>(null);
  const [activeMenuSlot, setActiveMenuSlot] = useState<string | null>(null);
  const [targetCharSlot, setTargetCharSlot] = useState<number>(0);
  const [dragOverSlot, setDragOverSlot] = useState<string | null>(null);
  const [outfitCutoutPreview, setOutfitCutoutPreview] = useState<string | null>(null);
  const [outfitCutoutFallback, setOutfitCutoutFallback] = useState<string | null>(null);
  const [outfitCutoutBusy, setOutfitCutoutBusy] = useState<boolean>(false);
  const outfitCutoutReqRef = useRef<number>(0);

  useEffect(() => {
    const reqId = ++outfitCutoutReqRef.current;
    if (
      !outfitRef ||
      clothingMode === "no_clothing" ||
      outfitRefMode === "as_is" ||
      !workspacePath ||
      !isHumanParserInstalled
    ) {
      setOutfitCutoutPreview(null);
      setOutfitCutoutFallback(null);
      setOutfitCutoutBusy(false);
      onSlotCutoutBusyChange?.(false);
      return;
    }

    setOutfitCutoutBusy(true);
    setOutfitCutoutFallback(null);
    onSlotCutoutBusyChange?.(true);

    void extractHumanParseCutout({
      workspace_path: workspacePath,
      image_source: outfitRef,
      mode: outfitRefMode,
      transparent_preview: true,
    })
      .then((res) => {
        if (outfitCutoutReqRef.current !== reqId) return;
        if (res.fallback_used) {
          setOutfitCutoutPreview(null);
          setOutfitCutoutFallback(
            res.fallback_reason ||
              t("images.charSheet.outfitNotDetected")
          );
        } else {
          setOutfitCutoutPreview(res.preview_data_url);
          setOutfitCutoutFallback(null);
        }
      })
      .catch(() => {
        if (outfitCutoutReqRef.current !== reqId) return;
        setOutfitCutoutPreview(null);
        setOutfitCutoutFallback(null);
      })
      .finally(() => {
        if (outfitCutoutReqRef.current === reqId) {
          setOutfitCutoutBusy(false);
          onSlotCutoutBusyChange?.(false);
        }
      });
  }, [outfitRef, outfitRefMode, clothingMode, workspacePath, isHumanParserInstalled]);

  const normalizedCharRefs = [
    charRefs[0] || charRef || "",
    charRefs[1] || "",
    charRefs[2] || "",
  ];

  useEffect(() => {
    if (!activeMenuSlot) return;
    const handleOutside = (ev: MouseEvent) => {
      const target = ev.target as HTMLElement | null;
      if (target?.closest(`[data-cs-slot="${activeMenuSlot}"]`)) return;
      setActiveMenuSlot(null);
    };
    const handleEsc = (ev: KeyboardEvent) => {
      if (ev.key === "Escape") setActiveMenuSlot(null);
    };
    window.addEventListener("mousedown", handleOutside);
    window.addEventListener("keydown", handleEsc);
    return () => {
      window.removeEventListener("mousedown", handleOutside);
      window.removeEventListener("keydown", handleEsc);
    };
  }, [activeMenuSlot]);

  const updateCharSlot = (idx: number, value: string) => {
    const next = [...normalizedCharRefs];
    next[idx] = value;
    if (onCharRefsChange) {
      onCharRefsChange(next);
    }
    onCharRefChange(next.find((s) => Boolean(s.trim())) || null);
  };

  const isBasic4 = layout === "basic_4" || layout === "basic4";
  const isStandard5 = layout === "standard_5" || layout === "standard5";
  const isHead6 = layout === "head_6" || layout === "head6";
  const isOutfit4 = layout === "outfit_4" || layout === "outfit4";
  const isNoClothing = clothingMode === "no_clothing";
  const isQwen21 = imageBaseModel === "qwen_21";

  const pickDiskImage = async (
    slotIdx: number | "outfit",
    onSelect: (val: string | null) => void
  ) => {
    const pickedPath = await pickImageFile();
    if (pickedPath) {
      setLocalError(null);
      onSelect(pickedPath);
      return;
    }
    // Never fall through to hidden <input type="file"> on Cancel in Tauri WebView2
    if (isTauri()) return;
    if (slotIdx === "outfit") {
      outfitInputRef.current?.click();
    } else {
      setTargetCharSlot(slotIdx);
      charInputRef.current?.click();
    }
  };

  const handleSelectedFile = async (
    file: File,
    onSelect: (val: string | null) => void
  ) => {
    try {
      const dataUrl = await readImageFileAsDataUrl(file);
      setLocalError(null);
      onSelect(dataUrl);
    } catch (err) {
      const msg = err instanceof Error ? err.message : String(err);
      if (onError) {
        onError(msg);
      } else {
        setLocalError(msg);
      }
    }
  };

  const handleFileUpload = async (
    e: React.ChangeEvent<HTMLInputElement>,
    onSelect: (val: string | null) => void
  ) => {
    const file = e.target.files?.[0];
    e.target.value = "";
    if (file) {
      await handleSelectedFile(file, onSelect);
    }
  };

  const handleDrop = async (
    e: React.DragEvent<HTMLDivElement>,
    onSelect: (val: string | null) => void
  ) => {
    e.preventDefault();
    const file = e.dataTransfer.files?.[0];
    if (file) {
      await handleSelectedFile(file, onSelect);
    }
  };

  return (
    <div className="p-4 rounded-xl bg-brand-card border border-brand-border space-y-4 mb-4 select-none">
      {/* 1. Header Title */}
      <div className="flex items-center justify-between">
        <span className="text-xs font-bold text-white uppercase tracking-wider flex items-center space-x-2">
          <Users className="w-4 h-4 text-brand-accent" />
          <span>
            {t("images.charSheet.headingPrefix")}
            {imageBaseModel === "qwen_21"
              ? "Qwen Image 2.1 Sheet"
              : imageBaseModel === "ideogram46"
              ? "Ideogram 4.6 Sheet"
              : "FLUX.2 klein 9B Sheet"}
            )
          </span>
        </span>
        <span className="text-[11px] text-brand-muted">
          {t("images.charSheet.subheading")}
        </span>
      </div>

      {localError && !onError && (
        <div
          role="alert"
          className="flex items-center justify-between gap-2 px-3 py-2 rounded-lg bg-[#2A1215] border border-[#FF4444]/60 text-xs text-rose-100"
        >
          <div className="flex items-center gap-2">
            <AlertCircle className="w-4 h-4 text-[#FF4444] shrink-0" />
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

      {/* 2. Layout Preset Cards with Vector SVG Silhouettes */}
      <div className="grid grid-cols-1 sm:grid-cols-2 xl:grid-cols-4 gap-3">
        {(
          [
            {
              id: "basic_4" as const,
              active: isBasic4,
              disabled: false,
              title: t("images.charSheet.preset4Title"),
              resolution: resolveDynamicSheetResolutionLabel("basic_4", gpuVramGb, draftMode, isQwen21, t),
              caption: t("images.charSheet.preset4Cap"),
            },
            {
              id: "standard_5" as const,
              active: isStandard5,
              disabled: false,
              title: t("images.charSheet.preset5Title"),
              resolution: resolveDynamicSheetResolutionLabel("standard_5", gpuVramGb, draftMode, isQwen21, t),
              caption: t("images.charSheet.preset5Cap"),
            },
            {
              id: "head_6" as const,
              active: isHead6,
              disabled: false,
              title: t("images.charSheet.preset6Title"),
              resolution: resolveDynamicSheetResolutionLabel("head_6", gpuVramGb, draftMode, isQwen21, t),
              caption: t("images.charSheet.preset6Cap"),
            },
            {
              id: "outfit_4" as const,
              active: isOutfit4,
              disabled: isNoClothing,
              title: t("images.charSheet.presetOutfitTitle"),
              resolution: resolveDynamicSheetResolutionLabel("outfit_4", gpuVramGb, draftMode, isQwen21, t),
              caption: t("images.charSheet.presetOutfitCap"),
            },
          ] as const
        ).map((card) => (
          <button
            key={card.id}
            type="button"
            disabled={card.disabled}
            title={
              card.disabled
                ? t("images.charSheet.outfitClothedOnly")
                : card.caption
            }
            onClick={() => {
              if (!card.disabled) onLayoutChange(card.id);
            }}
            className={`group text-left rounded-xl p-3 border transition-all flex flex-col justify-between gap-2 focus:outline-none ${
              card.disabled
                ? "opacity-45 cursor-not-allowed bg-brand-card border-brand-border/60"
                : card.active
                ? "cursor-pointer bg-brand-accent/10 border-brand-accent shadow-[0_0_0_1px_rgb(var(--brand-accent)/0.25),0_8px_24px_-8px_rgb(var(--brand-accent)/0.18)]"
                : "cursor-pointer bg-brand-input/35 border-brand-border hover:border-brand-muted"
            }`}
          >
            <div className="flex items-start justify-between gap-1.5 w-full">
              <div className="min-w-0">
                <div className="text-xs font-bold text-white truncate">{card.title}</div>
                <div className="text-[10px] font-mono text-brand-muted mt-0.5 truncate">{card.resolution}</div>
              </div>
              <span
                className={`w-5 h-5 rounded-full bg-brand-accent/20 border border-brand-accent/60 text-brand-accent flex items-center justify-center shrink-0 transition-opacity ${
                  card.active ? "opacity-100" : "opacity-0"
                }`}
              >
                <Check className="w-3 h-3" strokeWidth={3} />
              </span>
            </div>

            <div
              className={`w-full rounded-lg bg-brand-black/80 border p-1.5 overflow-hidden transition-colors ${
                card.active
                  ? "border-brand-accent/40 text-brand-accent"
                  : "border-brand-border/80 text-zinc-400 group-hover:text-zinc-200"
              }`}
            >
              <CharacterSheetPresetSvg preset={card.id} expressionsMode={expressionsMode} />
            </div>

            <span className="text-[11px] text-brand-muted leading-tight">{card.caption}</span>
          </button>
        ))}
      </div>

      {/* 3. Reference Image Slots (3 Character Angles + 1 Outfit Ref) */}
      <div className="space-y-2">
        <div className="flex items-center justify-between">
          <span className="text-xs font-bold text-white flex items-center space-x-1.5">
            <Users className="w-3.5 h-3.5 text-brand-accent" />
            <span>{t("images.charSheet.refsHeader")}</span>
          </span>
          <span className="text-[11px] text-brand-muted">
            {t("images.charSheet.refsHint")}
          </span>
        </div>

        <div className="grid grid-cols-4 gap-3">
          {[
            { idx: 0, title: t("images.charSheet.slot0Title"), hint: t("images.charSheet.slot0Hint") },
            { idx: 1, title: t("images.charSheet.slot1Title"), hint: t("images.charSheet.slot1Hint") },
            { idx: 2, title: t("images.charSheet.slot2Title"), hint: t("images.charSheet.slot2Hint") },
          ].map(({ idx, title, hint }) => {
            const slotKey = `char_${idx}`;
            const imgUrl = normalizedCharRefs[idx];
            const hasImg = Boolean(imgUrl.trim());
            const isMenuOpen = activeMenuSlot === slotKey;
            const isDragOver = dragOverSlot === slotKey;

            return (
              <div
                key={slotKey}
                data-cs-slot={slotKey}
                onDragEnter={(e) => {
                  e.preventDefault();
                  e.stopPropagation();
                  setDragOverSlot(slotKey);
                }}
                onDragOver={(e) => {
                  e.preventDefault();
                  e.stopPropagation();
                  if (e.dataTransfer) e.dataTransfer.dropEffect = "copy";
                  if (dragOverSlot !== slotKey) setDragOverSlot(slotKey);
                }}
                onDragLeave={(e) => {
                  if (e.currentTarget.contains(e.relatedTarget as Node)) return;
                  if (dragOverSlot === slotKey) setDragOverSlot(null);
                }}
                onDrop={(e) => {
                  e.stopPropagation();
                  setDragOverSlot(null);
                  setActiveMenuSlot(null);
                  handleDrop(e, (val) => updateCharSlot(idx, val || ""));
                }}
                onClick={() => setActiveMenuSlot(isMenuOpen ? null : slotKey)}
                className={`relative h-28 rounded-lg transition-colors cursor-pointer ${
                  hasImg
                    ? `border bg-brand-bg ${
                        isDragOver
                          ? "border-brand-accent ring-2 ring-brand-accent/40"
                          : "border-brand-border hover:border-brand-accent/70"
                      }`
                    : `border-2 border-dashed flex flex-col items-center justify-center p-2 text-center ${
                        isDragOver
                          ? "border-brand-accent bg-brand-accent/10"
                          : "border-brand-border hover:border-brand-accent/70 bg-brand-input/30"
                      }`
                }`}
              >
                {hasImg ? (
                  <>
                    <img
                      src={convertFileSrc(imgUrl)}
                      alt={title}
                      className="w-full h-full object-contain rounded-lg"
                    />
                    <div className="absolute top-1 left-1 px-1.5 py-0.5 bg-black/80 rounded text-[11px] text-brand-muted font-mono">
                      #{idx + 1}
                    </div>
                    <button
                      type="button"
                      onClick={(e) => {
                        e.stopPropagation();
                        updateCharSlot(idx, "");
                        if (activeMenuSlot === slotKey) setActiveMenuSlot(null);
                      }}
                      className="absolute top-1 right-1 p-1 bg-black/80 hover:bg-rose-900 text-white rounded-md transition-colors cursor-pointer"
                      title={t("images.charSheet.removePhotoTitle")}
                      aria-label={t("images.charSheet.removeSlotAria", { title })}
                    >
                      <X className="w-3.5 h-3.5" />
                    </button>
                    {isDragOver && (
                      <div className="pointer-events-none absolute inset-0 z-20 rounded-lg bg-black/80 border-2 border-dashed border-brand-accent flex flex-col items-center justify-center text-center p-2">
                        <Upload className="w-4 h-4 text-brand-accent mb-1" />
                        <span className="text-[11px] font-bold text-white leading-tight">
                          {t("images.charSheet.dropToReplace")}
                        </span>
                      </div>
                    )}
                  </>
                ) : (
                  <>
                    <Plus className="w-4 h-4 text-brand-muted mb-1" />
                    <span className="text-[11px] text-white font-medium leading-tight">
                      {title}
                    </span>
                    <span className="text-[11px] text-brand-muted mt-0.5">{hint}</span>
                  </>
                )}

                {isMenuOpen && (
                  <div
                    onClick={(e) => {
                      e.stopPropagation();
                      setActiveMenuSlot(null);
                    }}
                    className="absolute inset-0 z-30 rounded-lg bg-black/90 backdrop-blur-sm border border-brand-accent/70 p-2 flex flex-col items-center justify-center gap-1.5 shadow-xl"
                  >
                    <button
                      type="button"
                      onClick={(e) => {
                        e.stopPropagation();
                        setActiveMenuSlot(null);
                        void pickDiskImage(idx, (val) => updateCharSlot(idx, val || ""));
                      }}
                      className="w-full flex items-center justify-center gap-1.5 px-2 py-1.5 rounded bg-brand-accent hover:bg-brand-accent-hover text-black text-[11px] font-bold transition-colors cursor-pointer"
                    >
                      <Upload className="w-3 h-3" />
                      <span>{hasImg ? t("images.charSheet.replaceDisk") : t("images.charSheet.addDisk")}</span>
                    </button>
                    {onOpenGallery && (
                      <button
                        type="button"
                        onClick={(e) => {
                          e.stopPropagation();
                          setActiveMenuSlot(null);
                          onOpenGallery(slotKey as "char_0" | "char_1" | "char_2");
                        }}
                        className="w-full flex items-center justify-center gap-1.5 px-2 py-1.5 rounded bg-brand-input hover:bg-brand-border text-white text-[11px] font-semibold border border-brand-border transition-colors cursor-pointer"
                      >
                        <FolderOpen className="w-3 h-3 text-brand-accent" />
                        <span>{hasImg ? t("images.charSheet.replaceGallery") : t("images.charSheet.addGallery")}</span>
                      </button>
                    )}
                  </div>
                )}
              </div>
            );
          })}

          {/* Slot 4: Outfit Reference (ignored/locked in no_clothing mode) */}
          {(() => {
            const slotKey = "outfit";
            const hasOutfit = Boolean(outfitRef) && !isNoClothing;
            const isMenuOpen = activeMenuSlot === slotKey && !isNoClothing;
            const isDragOver = dragOverSlot === slotKey && !isNoClothing;

            return (
              <div
                data-cs-slot={slotKey}
                onDragEnter={(e) => {
                  if (isNoClothing) return;
                  e.preventDefault();
                  e.stopPropagation();
                  setDragOverSlot(slotKey);
                }}
                onDragOver={(e) => {
                  if (isNoClothing) return;
                  e.preventDefault();
                  e.stopPropagation();
                  if (e.dataTransfer) e.dataTransfer.dropEffect = "copy";
                  if (dragOverSlot !== slotKey) setDragOverSlot(slotKey);
                }}
                onDragLeave={(e) => {
                  if (e.currentTarget.contains(e.relatedTarget as Node)) return;
                  if (dragOverSlot === slotKey) setDragOverSlot(null);
                }}
                onDrop={(e) => {
                  if (isNoClothing) return;
                  e.stopPropagation();
                  setDragOverSlot(null);
                  setActiveMenuSlot(null);
                  handleDrop(e, onOutfitRefChange);
                }}
                onClick={() => {
                  if (isNoClothing) return;
                  setActiveMenuSlot(isMenuOpen ? null : slotKey);
                }}
                title={
                  isNoClothing
                    ? t("images.charSheet.outfitDisabledTitle")
                    : t("images.charSheet.outfitTitle")
                }
                className={`relative h-28 rounded-lg transition-colors ${
                  isNoClothing
                    ? "border-2 border-dashed border-brand-border/50 bg-brand-input/15 opacity-45 cursor-not-allowed flex flex-col items-center justify-center p-2 text-center"
                    : hasOutfit
                    ? `cursor-pointer border bg-brand-bg ${
                        isDragOver
                          ? "border-brand-accent ring-2 ring-brand-accent/40"
                          : "border-brand-border hover:border-brand-accent/70"
                      }`
                    : `cursor-pointer border-2 border-dashed flex flex-col items-center justify-center p-2 text-center ${
                        isDragOver
                          ? "border-brand-accent bg-brand-accent/10"
                          : "border-brand-border hover:border-brand-accent/70 bg-brand-input/30"
                      }`
                }`}
              >
                {hasOutfit && outfitRef ? (
                  <>
                    <div
                      className={`w-full h-full rounded-lg overflow-hidden ${
                        outfitCutoutPreview ? "xaxix-checkerboard" : "bg-brand-bg"
                      }`}
                    >
                      <img
                        src={outfitCutoutPreview || convertFileSrc(outfitRef)}
                        alt={t("images.charSheet.outfitAlt")}
                        className="w-full h-full object-contain"
                      />
                    </div>
                    <div className="absolute top-1 left-1 px-1.5 py-0.5 bg-black/80 rounded text-[11px] text-brand-accent font-mono">
                      {t("images.charSheet.outfitBadge")}
                    </div>
                    {outfitCutoutBusy && (
                      <div className="absolute inset-0 z-10 rounded-lg bg-black/65 flex items-center justify-center gap-1.5 text-white text-[11px] font-semibold">
                        <Loader2 className="w-3.5 h-3.5 animate-spin text-brand-accent" />
                        <span>{t("images.charSheet.cutting")}</span>
                      </div>
                    )}
                    {!outfitCutoutBusy && outfitCutoutFallback && (
                      <div
                        className="absolute bottom-1 left-1 z-10 px-1.5 py-0.5 rounded bg-black/85 text-amber-300 border border-amber-400/60 text-[10px] font-semibold flex items-center gap-1 max-w-[90%]"
                        title={outfitCutoutFallback}
                      >
                        <AlertCircle className="w-3 h-3 shrink-0" />
                        <span className="truncate">{t("images.charSheet.notFound")}</span>
                      </div>
                    )}
                    {!outfitCutoutBusy &&
                      !outfitCutoutFallback &&
                      outfitRefMode !== "as_is" &&
                      outfitCutoutPreview && (
                        <div
                          className="absolute bottom-1 left-1 z-10 px-1.5 py-0.5 rounded bg-black/80 text-white border border-brand-accent/60 text-[10px] font-semibold flex items-center gap-1"
                          title={t("images.charSheet.outfitCutTitle")}
                        >
                          <Shirt className="w-2.5 h-2.5 text-brand-accent shrink-0" />
                          <span>{t("images.charSheet.clothesOnly")}</span>
                        </div>
                      )}
                    <button
                      type="button"
                      onClick={(e) => {
                        e.stopPropagation();
                        onOutfitRefChange(null);
                        if (activeMenuSlot === slotKey) setActiveMenuSlot(null);
                      }}
                      className="absolute top-1 right-1 z-10 p-1 bg-black/80 hover:bg-rose-900 text-white rounded-md transition-colors cursor-pointer"
                      title={t("images.charSheet.removeOutfitTitle")}
                      aria-label={t("images.charSheet.removeOutfitTitle")}
                    >
                      <X className="w-3.5 h-3.5" />
                    </button>
                    {isDragOver && (
                      <div className="pointer-events-none absolute inset-0 z-20 rounded-lg bg-black/80 border-2 border-dashed border-brand-accent flex flex-col items-center justify-center text-center p-2">
                        <Upload className="w-4 h-4 text-brand-accent mb-1" />
                        <span className="text-[11px] font-bold text-white leading-tight">
                          {t("images.charSheet.dropToReplace")}
                        </span>
                      </div>
                    )}
                  </>
                ) : (
                  <>
                    <Shirt className="w-4 h-4 text-brand-accent mb-1" />
                    <span className="text-[11px] text-white font-medium leading-tight">
                      {t("images.charSheet.outfitLabel")}
                    </span>
                    <span className="text-[11px] text-brand-muted mt-0.5">
                      {isNoClothing ? t("images.charSheet.disabledAnatomy") : t("images.charSheet.optional")}
                    </span>
                  </>
                )}

                {isMenuOpen && (
                  <div
                    onClick={(e) => {
                      e.stopPropagation();
                    }}
                    className="absolute right-0 bottom-full mb-1.5 w-52 z-40 rounded-xl bg-brand-card border border-brand-border p-2 flex flex-col gap-1.5 shadow-2xl"
                  >
                    {hasOutfit && onOutfitRefModeChange && (
                      <div className="space-y-1 pb-1.5 border-b border-brand-border">
                        <div className="text-[10px] font-bold uppercase tracking-wider text-brand-muted px-1">
                          {t("images.charSheet.photoProcessing")}
                        </div>
                        {(
                          [
                            { id: "as_is" as RefSlotProcessMode, label: t("images.charSheet.asIs") },
                            { id: "clothes_only" as RefSlotProcessMode, label: t("images.charSheet.clothesOnly") },
                          ] as const
                        ).map((opt) => {
                          const needsDownload =
                            opt.id !== "as_is" && !isHumanParserInstalled;
                          const isActive = outfitRefMode === opt.id && !needsDownload;
                          return (
                            <button
                              key={opt.id}
                              type="button"
                              disabled={isGenerationBusy}
                              onClick={(e) => {
                                e.stopPropagation();
                                setActiveMenuSlot(null);
                                if (needsDownload) {
                                  onRequestDownloadHumanParser?.();
                                } else {
                                  onOutfitRefModeChange(opt.id);
                                }
                              }}
                              title={
                                isGenerationBusy
                                  ? t("images.charSheet.busyWait")
                                  : opt.id === "clothes_only"
                                  ? t("images.charSheet.cutOutfitTip")
                                  : t("images.charSheet.keepOutfitTip")
                              }
                              className={`w-full flex items-center justify-between gap-2 px-2 py-1.5 rounded-lg text-[11px] font-semibold transition-colors disabled:opacity-45 disabled:cursor-not-allowed cursor-pointer ${
                                isActive
                                  ? "bg-brand-accent text-black font-bold"
                                  : "bg-brand-input/60 hover:bg-brand-border text-white"
                              }`}
                            >
                              <span>{opt.label}</span>
                              {needsDownload ? (
                                <span className="text-[9px] px-1.5 py-0.5 rounded bg-brand-accent/15 text-brand-accent border border-brand-accent/30 flex items-center gap-0.5">
                                  <Download className="w-2.5 h-2.5" />
                                  {t("images.charSheet.download")}
                                </span>
                              ) : isActive ? (
                                <Check className="w-3 h-3 stroke-[3]" />
                              ) : null}
                            </button>
                          );
                        })}
                      </div>
                    )}
                    <button
                      type="button"
                      onClick={(e) => {
                        e.stopPropagation();
                        setActiveMenuSlot(null);
                        void pickDiskImage("outfit", onOutfitRefChange);
                      }}
                      className="w-full flex items-center justify-center gap-1.5 px-2 py-1.5 rounded-lg bg-brand-accent hover:bg-brand-accent-hover text-black text-[11px] font-bold transition-colors cursor-pointer"
                    >
                      <Upload className="w-3 h-3" />
                      <span>{hasOutfit ? t("images.charSheet.replaceDisk") : t("images.charSheet.addDisk")}</span>
                    </button>
                    {onOpenGallery && (
                      <button
                        type="button"
                        onClick={(e) => {
                          e.stopPropagation();
                          setActiveMenuSlot(null);
                          onOpenGallery("outfit");
                        }}
                        className="w-full flex items-center justify-center gap-1.5 px-2 py-1.5 rounded-lg bg-brand-input hover:bg-brand-border text-white text-[11px] font-semibold border border-brand-border transition-colors cursor-pointer"
                      >
                        <FolderOpen className="w-3 h-3 text-brand-accent" />
                        <span>{hasOutfit ? t("images.charSheet.replaceGallery") : t("images.charSheet.addGallery")}</span>
                      </button>
                    )}
                  </div>
                )}
              </div>
            );
          })()}
        </div>

        <input
          ref={charInputRef}
          type="file"
          accept="image/*"
          className="hidden"
          onChange={(e) =>
            handleFileUpload(e, (val) => updateCharSlot(targetCharSlot, val || ""))
          }
        />
        <input
          ref={outfitInputRef}
          type="file"
          accept="image/*"
          className="hidden"
          onChange={(e) => handleFileUpload(e, onOutfitRefChange)}
        />
      </div>
    </div>
  );
};
