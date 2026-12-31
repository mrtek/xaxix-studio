import React, { useEffect, useRef, useState } from "react";
import { convertFileSrc } from "@tauri-apps/api/core";
import { isTauri, pickImageFile } from "../../utils/tauri";
import { Columns2, Focus, FolderOpen, Image as ImageIcon, Layers, Sparkles, Trash2, Upload } from "lucide-react";
import { readImageFileAsDataUrl } from "../../utils/imageFile";
import { BeforeAfterSlider } from "./BeforeAfterSlider";
import { PRESET_CATALOG_META, type ActivePresetKind } from "../../types/generation";
import { renderPresetIcon } from "./PresetCatalogPicker";
import { useI18n } from "../../i18n";

interface PresetsCanvasSectionProps {
  activePresetKind?: ActivePresetKind;
  baseImage: string | null;
  sourceDims: { width: number; height: number } | null;
  resultSrc: string | null;
  isGenerating: boolean;
  onBaseImageChange: (src: string | null) => void;
  onSourceDimsChange: (dims: { width: number; height: number } | null) => void;
  onOpenGalleryPicker: () => void;
  onRefineDetails?: () => void;
}

function resolveImgSrc(src: string): string {
  if (
    src.startsWith("data:") ||
    src.startsWith("http://") ||
    src.startsWith("https://") ||
    src.startsWith("blob:")
  ) {
    return src;
  }
  return convertFileSrc(src);
}

export const PresetsCanvasSection: React.FC<PresetsCanvasSectionProps> = ({
  activePresetKind = "art2real",
  baseImage,
  sourceDims,
  resultSrc,
  isGenerating,
  onBaseImageChange,
  onSourceDimsChange,
  onOpenGalleryPicker,
  onRefineDetails,
}) => {
  const { t } = useI18n();
  const fileInputRef = useRef<HTMLInputElement>(null);

  const handleOpenDiskPicker = async () => {
    if (isTauri()) {
      const picked = await pickImageFile();
      if (picked) {
        onBaseImageChange(picked);
      }
      return;
    }
    fileInputRef.current?.click();
  };
  const [isDragging, setIsDragging] = useState(false);
  const [viewMode, setViewMode] = useState<"compare" | "side_by_side" | "source">("compare");

  useEffect(() => {
    setViewMode("compare");
  }, [baseImage]);

  const handleFile = async (file: File) => {
    if (!file.type.startsWith("image/")) return;
    try {
      const dataUrl = await readImageFileAsDataUrl(file);
      onBaseImageChange(dataUrl);
      const img = new Image();
      img.onload = () => {
        if (img.naturalWidth > 0 && img.naturalHeight > 0) {
          onSourceDimsChange({ width: img.naturalWidth, height: img.naturalHeight });
        }
      };
      img.src = dataUrl;
    } catch (err) {
      console.warn(t("presets.canvas.loadErr"), err);
    }
  };

  return (
    <div
      className={`flex-1 min-h-0 flex flex-col rounded-2xl border bg-brand-card/40 overflow-hidden transition-colors ${
        isDragging ? "border-brand-accent bg-brand-accent/5" : "border-brand-border"
      }`}
      onDragOver={(e) => {
        e.preventDefault();
        if (!isGenerating) setIsDragging(true);
      }}
      onDragLeave={() => setIsDragging(false)}
      onDrop={(e) => {
        e.preventDefault();
        setIsDragging(false);
        if (isGenerating) return;
        const file = e.dataTransfer.files?.[0];
        if (file) void handleFile(file);
      }}
    >
      <input
        ref={fileInputRef}
        type="file"
        accept="image/png,image/jpeg,image/webp"
        className="hidden"
        onChange={(e) => {
          const file = e.target.files?.[0];
          if (file) void handleFile(file);
          e.target.value = "";
        }}
      />

      {/* Top bar when image is loaded */}
      {baseImage && (
        <div className="px-3 py-2 border-b border-brand-border bg-brand-card/80 flex flex-wrap items-center justify-between gap-2 shrink-0">
          <div className="flex items-center gap-2">
            {resultSrc ? (
              <div className="inline-flex items-center p-0.5 bg-brand-black rounded-lg border border-brand-border gap-0.5">
                <button
                  type="button"
                  onClick={() => setViewMode("compare")}
                  className={`px-2.5 py-1 rounded-md text-xs font-semibold flex items-center gap-1.5 transition-colors cursor-pointer ${
                    viewMode === "compare"
                      ? "bg-brand-accent text-black font-bold"
                      : "text-brand-muted hover:text-white"
                  }`}
                >
                  <Layers className="w-3.5 h-3.5" />
                  <span>{t("presets.canvas.viewCompare")}</span>
                </button>
                <button
                  type="button"
                  onClick={() => setViewMode("side_by_side")}
                  className={`px-2.5 py-1 rounded-md text-xs font-semibold flex items-center gap-1.5 transition-colors cursor-pointer ${
                    viewMode === "side_by_side"
                      ? "bg-brand-accent text-black font-bold"
                      : "text-brand-muted hover:text-white"
                  }`}
                >
                  <Columns2 className="w-3.5 h-3.5" />
                  <span>{t("presets.canvas.viewSide")}</span>
                </button>
                <button
                  type="button"
                  onClick={() => setViewMode("source")}
                  className={`px-2.5 py-1 rounded-md text-xs font-semibold flex items-center gap-1.5 transition-colors cursor-pointer ${
                    viewMode === "source"
                      ? "bg-brand-accent text-black font-bold"
                      : "text-brand-muted hover:text-white"
                  }`}
                >
                  <ImageIcon className="w-3.5 h-3.5" />
                  <span>{t("presets.canvas.viewSource")}</span>
                </button>
              </div>
            ) : (
              <span className="text-xs font-bold text-white flex items-center gap-1.5">
                <Sparkles className="w-3.5 h-3.5 text-brand-accent" />
                <span>{t("presets.canvas.sourceLabel")}</span>
                {sourceDims && (
                  <span className="text-[11px] font-mono text-brand-muted font-normal">
                    {sourceDims.width} × {sourceDims.height} px
                  </span>
                )}
              </span>
            )}
          </div>

          <div className="flex items-center gap-1.5">
            <button
              type="button"
              disabled={isGenerating}
              onClick={() => void handleOpenDiskPicker()}
              className="px-2.5 py-1 rounded-md border border-brand-border bg-brand-input text-xs font-semibold text-brand-muted hover:text-white hover:border-brand-muted flex items-center gap-1 cursor-pointer transition-colors disabled:opacity-50"
            >
              <Upload className="w-3.5 h-3.5" />
              <span>{t("presets.canvas.replace")}</span>
            </button>
            <button
              type="button"
              disabled={isGenerating}
              onClick={onOpenGalleryPicker}
              className="px-2.5 py-1 rounded-md border border-brand-border bg-brand-input text-xs font-semibold text-brand-muted hover:text-white hover:border-brand-muted flex items-center gap-1 cursor-pointer transition-colors disabled:opacity-50"
            >
              <FolderOpen className="w-3.5 h-3.5" />
              <span>{t("presets.canvas.fromGallery")}</span>
            </button>
            <button
              type="button"
              disabled={isGenerating}
              onClick={() => {
                onBaseImageChange(null);
                onSourceDimsChange(null);
              }}
              className="px-2.5 py-1 rounded-md border border-brand-border bg-brand-input text-xs font-semibold text-brand-muted hover:text-rose-400 hover:border-rose-500/40 hover:bg-rose-500/10 flex items-center gap-1 cursor-pointer transition-colors disabled:opacity-50"
              title={t("presets.canvas.clearTitle")}
            >
              <Trash2 className="w-3.5 h-3.5" />
              <span>{t("presets.canvas.clear")}</span>
            </button>
          </div>
        </div>
      )}

      {/* Main canvas area */}
      {!baseImage ? (
        <div className="flex-1 flex flex-col items-center justify-center p-6 text-center">
          <div className="max-w-md w-full rounded-2xl border border-dashed border-brand-border bg-brand-card/50 p-8 space-y-4 flex flex-col items-center">
            <div className="w-12 h-12 rounded-xl bg-brand-accent/15 border border-brand-accent/35 text-brand-accent flex items-center justify-center">
              {renderPresetIcon(activePresetKind, "w-6 h-6")}
            </div>
            <div className="space-y-1">
              <h3 className="text-base font-bold text-brand-text">
                {PRESET_CATALOG_META[activePresetKind]
                  ? t(`presets.catalog.${activePresetKind}.canvasTitle` as any)
                  : t("presets.canvas.defaultTitle")}
              </h3>
              <p className="text-xs text-brand-muted leading-relaxed">
                {PRESET_CATALOG_META[activePresetKind]
                  ? t(`presets.catalog.${activePresetKind}.canvasDesc` as any)
                  : t("presets.canvas.defaultSub")}
              </p>
            </div>
            <div className="flex items-center gap-2 pt-1">
              <button
                type="button"
                disabled={isGenerating}
                onClick={() => void handleOpenDiskPicker()}
                className="px-4 py-2 rounded-lg border border-brand-border bg-brand-input text-xs font-semibold text-brand-text hover:border-brand-muted transition-colors cursor-pointer disabled:opacity-50"
              >
                {t("presets.canvas.browseFiles")}
              </button>
              <button
                type="button"
                disabled={isGenerating}
                onClick={onOpenGalleryPicker}
                className="px-4 py-2 rounded-lg bg-brand-accent/15 border border-brand-accent/45 hover:bg-brand-accent text-brand-accent hover:text-[var(--brand-on-accent)] text-xs font-bold transition-colors cursor-pointer disabled:opacity-50"
              >
                {t("presets.canvas.pickFromGallery")}
              </button>
            </div>
          </div>
        </div>
      ) : resultSrc && viewMode === "compare" ? (
        <div className="flex-1 min-h-0 flex">
          <BeforeAfterSlider
            beforeSrc={baseImage}
            afterSrc={resultSrc}
            beforeLabel={t("presets.canvas.beforeLabel")}
            afterLabel={t("presets.canvas.afterLabel")}
          />
        </div>
      ) : resultSrc && viewMode === "side_by_side" ? (
        <div className="flex-1 min-h-0 grid grid-cols-1 xl:grid-cols-2 gap-3 p-3 bg-brand-bg/60 overflow-hidden">
          <div className="relative min-h-0 rounded-xl border border-brand-border bg-brand-bg flex items-center justify-center p-2 overflow-hidden">
            <span className="absolute top-2 left-2 z-10 px-2 py-0.5 rounded bg-black/75 border border-brand-border text-[10px] font-bold text-white">
              {t("presets.canvas.beforeLabel")}
            </span>
            <img
              src={resolveImgSrc(baseImage)}
              alt={t("presets.canvas.sourceAlt")}
              className="max-w-full max-h-full object-contain rounded-lg"
            />
          </div>
          <div
            className={`relative min-h-0 rounded-xl border border-brand-accent/40 bg-brand-bg flex items-center justify-center p-2 overflow-hidden ${
              activePresetKind === "pixel_art_clean" ? "xaxix-checkerboard" : ""
            }`}
          >
            <span className="absolute top-2 left-2 z-10 px-2 py-0.5 rounded bg-brand-accent text-[var(--brand-on-accent)] text-[10px] font-bold">
              {t("presets.canvas.afterLabel")}
            </span>
            <img
              src={resolveImgSrc(resultSrc)}
              alt={t("presets.canvas.resultAlt")}
              className={`max-w-full max-h-full object-contain rounded-lg ${
                activePresetKind === "pixel_art_clean" ? "[image-rendering:pixelated]" : ""
              }`}
            />
          </div>
        </div>
      ) : (
        <div className="flex-1 min-h-0 flex items-center justify-center p-4 bg-brand-bg/60 overflow-hidden">
          <img
            src={resolveImgSrc(baseImage)}
            alt={t("presets.canvas.presetImgAlt")}
            onLoad={(e) => {
              const el = e.currentTarget;
              if (el.naturalWidth > 0 && el.naturalHeight > 0) {
                if (
                  !sourceDims ||
                  sourceDims.width !== el.naturalWidth ||
                  sourceDims.height !== el.naturalHeight
                ) {
                  onSourceDimsChange({ width: el.naturalWidth, height: el.naturalHeight });
                }
              }
            }}
            className={`max-w-full max-h-full object-contain rounded-lg ${
              activePresetKind === "pixel_art_clean" ? "[image-rendering:pixelated]" : ""
            }`}
          />
        </div>
      )}

      {/* Bottom post-processing bar (hidden for pixel_art_clean — neural refiner would destroy pixel grid) */}
      {baseImage &&
        resultSrc &&
        !isGenerating &&
        onRefineDetails &&
        activePresetKind !== "pixel_art_clean" && (
        <div className="border-t border-brand-border/80 bg-brand-card/90 px-4 py-2 flex flex-wrap items-center justify-center gap-2 shrink-0">
          <button
            type="button"
            disabled={isGenerating}
            onClick={onRefineDetails}
            className="flex items-center space-x-1.5 px-3 py-1.5 bg-brand-input hover:bg-brand-border text-white text-xs font-semibold rounded-lg border border-brand-border hover:border-brand-accent transition-all whitespace-nowrap shrink-0 cursor-pointer disabled:opacity-50"
            title={t("presets.canvas.refineTitle")}
          >
            <Focus className="w-3.5 h-3.5 text-brand-accent" />
            <span>{t("presets.canvas.refineBtn")}</span>
          </button>
        </div>
      )}
    </div>
  );
};
