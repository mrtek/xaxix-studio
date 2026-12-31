import React, { useEffect, useRef, useState } from "react";
import { Sparkles, Loader2, X, Zap, Wand2, Cpu } from "lucide-react";
import { useI18n } from "../../i18n";

export type VideoUpscaleMethod = "rtx_vsr" | "fast" | "quality";
export type VideoUpscaleTarget = "fullhd" | "2x";

export interface VideoUpscalePopoverButtonProps {
  width?: number;
  height?: number;
  isRtxVsrInstalled?: boolean;
  supportsRtxVsr?: boolean;
  isSeedvr2Installed?: boolean;
  isUpscaling?: boolean;
  disabled?: boolean;
  /** "top" opens a floating popover above the button (Studio bar); "inline" expands in-place (Gallery panel). */
  placement?: "top" | "inline";
  onStartUpscale: (
    method: VideoUpscaleMethod,
    targetPreset: VideoUpscaleTarget
  ) => Promise<void> | void;
  /** Optional 1-click jump to the dedicated Open-H3-Regenerate-2K «Ремастер 2K» tab */
  onSendToRemaster2k?: () => void;
}

function align8(v: number): number {
  return Math.max(64, Math.floor((v + 4) / 8) * 8);
}

function calcVideoTargetDims(
  width: number | undefined,
  height: number | undefined,
  targetPreset: VideoUpscaleTarget,
  method: VideoUpscaleMethod
): { w: number; h: number; capped: boolean } | null {
  if (!width || !height || width <= 0 || height <= 0) return null;
  const cap = method === "quality" ? 1920 : 2560;

  let tw: number;
  let th: number;
  if (targetPreset === "2x") {
    tw = width * 2;
    th = height * 2;
  } else {
    const ratio = width / height;
    if (Math.abs(ratio - 1.0) < 0.08) {
      tw = Math.max(1440, width);
      th = Math.max(1440, height);
    } else if (ratio > 1.0) {
      const fhdH = 1080;
      const fhdW = Math.max(1080, align8(Math.round(1080 * ratio)));
      tw = width >= fhdW && height >= fhdH ? width : fhdW;
      th = width >= fhdW && height >= fhdH ? height : fhdH;
    } else {
      const fhdW = 1080;
      const fhdH = Math.max(1080, align8(Math.round(1080 / ratio)));
      tw = width >= fhdW && height >= fhdH ? width : fhdW;
      th = width >= fhdW && height >= fhdH ? height : fhdH;
    }
  }

  const longSide = Math.max(tw, th);
  const capped = longSide > cap;
  if (capped) {
    const scale = cap / longSide;
    tw = Math.round(tw * scale);
    th = Math.round(th * scale);
  }
  return { w: align8(tw), h: align8(th), capped };
}

export const VideoUpscalePopoverButton: React.FC<VideoUpscalePopoverButtonProps> = ({
  width,
  height,
  isRtxVsrInstalled = false,
  supportsRtxVsr = false,
  isSeedvr2Installed = false,
  isUpscaling = false,
  disabled = false,
  placement = "top",
  onStartUpscale,
  onSendToRemaster2k,
}) => {
  const { t } = useI18n();
  const canUseRtx = Boolean(supportsRtxVsr && isRtxVsrInstalled);
  const [isOpen, setIsOpen] = useState(false);
  const [targetPreset, setTargetPreset] = useState<VideoUpscaleTarget>("fullhd");
  const [method, setMethod] = useState<VideoUpscaleMethod>(canUseRtx ? "rtx_vsr" : "fast");
  const containerRef = useRef<HTMLDivElement>(null);

  useEffect(() => {
    if (method === "rtx_vsr" && !canUseRtx) setMethod("fast");
    if (method === "quality" && !isSeedvr2Installed) setMethod(canUseRtx ? "rtx_vsr" : "fast");
  }, [canUseRtx, isSeedvr2Installed, method]);

  useEffect(() => {
    if (!isOpen || placement !== "top") return;
    const onOutsideClick = (e: MouseEvent) => {
      if (containerRef.current && !containerRef.current.contains(e.target as Node)) {
        setIsOpen(false);
      }
    };
    const onKeyDown = (e: KeyboardEvent) => {
      if (e.key === "Escape") setIsOpen(false);
    };
    window.addEventListener("mousedown", onOutsideClick);
    window.addEventListener("keydown", onKeyDown);
    return () => {
      window.removeEventListener("mousedown", onOutsideClick);
      window.removeEventListener("keydown", onKeyDown);
    };
  }, [isOpen, placement]);

  const targetDims = calcVideoTargetDims(width, height, targetPreset, method);

  const methodLabel =
    method === "rtx_vsr" ? "RTX VSR" : method === "quality" ? "SeedVR2" : "Nomos";

  const handleApply = async () => {
    setIsOpen(false);
    await onStartUpscale(method, targetPreset);
  };

  const panelContent = (
    <div className="space-y-3">
      <div className="flex items-center justify-between gap-2">
        <span className="text-xs font-bold text-white flex items-center space-x-1.5">
          <Sparkles className="w-3.5 h-3.5 text-brand-accent" />
          <span>{t("images.videoUpscalePopover.heading")}</span>
        </span>
        <button
          type="button"
          onClick={() => setIsOpen(false)}
          className="p-0.5 rounded text-brand-muted hover:text-white cursor-pointer"
          title={t("images.videoUpscalePopover.close")}
        >
          <X className="w-3.5 h-3.5" />
        </button>
      </div>

      {/* Target preset: FullHD / 2x */}
      <div className="space-y-1">
        <div className="flex items-center justify-between text-[11px]">
          <span className="text-brand-muted font-semibold">{t("images.videoUpscalePopover.resolutionLabel")}</span>
          {targetDims && (
            <span className="font-mono text-brand-accent font-semibold">
              {targetDims.w}×{targetDims.h}
              {targetDims.capped ? t("images.videoUpscalePopover.capped") : ""}
            </span>
          )}
        </div>
        <div className="grid grid-cols-2 gap-1.5">
          {(
            [
              { id: "fullhd", label: "FullHD (1080p)" },
              { id: "2x", label: t("images.videoUpscalePopover.scale2x") },
            ] as const
          ).map((opt) => (
            <button
              key={opt.id}
              type="button"
              onClick={() => setTargetPreset(opt.id)}
              className={`py-1.5 rounded-lg text-xs font-bold border transition-colors cursor-pointer ${
                targetPreset === opt.id
                  ? "bg-brand-accent/15 text-brand-accent border-brand-accent"
                  : "bg-brand-input text-brand-muted border-brand-border hover:text-white"
              }`}
            >
              {opt.label}
            </button>
          ))}
        </div>
      </div>

      {/* Method: RTX VSR / Nomos / SeedVR2 */}
      <div className="space-y-1">
        <span className="text-[11px] text-brand-muted font-semibold block">{t("images.videoUpscalePopover.methodLabel")}</span>
        <div className="grid grid-cols-3 gap-1.5">
          <button
            type="button"
            onClick={() => setMethod("rtx_vsr")}
            disabled={!canUseRtx}
            title={
              canUseRtx
                ? t("images.videoUpscalePopover.rtxReadyTip")
                : supportsRtxVsr
                ? t("images.videoUpscalePopover.rtxMissingTip")
                : t("images.videoUpscalePopover.rtxUnsupportedTip")
            }
            className={`p-2 rounded-lg border text-left transition-colors ${
              !canUseRtx
                ? "bg-brand-input/40 border-brand-border/50 opacity-50 cursor-not-allowed"
                : method === "rtx_vsr"
                ? "bg-brand-accent/15 border-brand-accent cursor-pointer"
                : "bg-brand-input border-brand-border hover:border-brand-muted cursor-pointer"
            }`}
          >
            <div
              className={`text-[11px] font-bold flex items-center space-x-1 ${
                method === "rtx_vsr" && canUseRtx ? "text-brand-accent" : "text-white"
              }`}
            >
              <Cpu className="w-3 h-3 shrink-0" />
              <span className="truncate">RTX VSR</span>
            </div>
            <div className="text-[10px] text-brand-muted mt-0.5 leading-tight truncate">
              {canUseRtx ? t("images.videoUpscalePopover.instant") : t("images.videoUpscalePopover.unavailable")}
            </div>
          </button>

          <button
            type="button"
            onClick={() => setMethod("fast")}
            title={t("images.videoUpscalePopover.nomosTip")}
            className={`p-2 rounded-lg border text-left transition-colors cursor-pointer ${
              method === "fast"
                ? "bg-brand-accent/15 border-brand-accent"
                : "bg-brand-input border-brand-border hover:border-brand-muted"
            }`}
          >
            <div
              className={`text-[11px] font-bold flex items-center space-x-1 ${
                method === "fast" ? "text-brand-accent" : "text-white"
              }`}
            >
              <Zap className="w-3 h-3 shrink-0" />
              <span className="truncate">Nomos</span>
            </div>
            <div className="text-[10px] text-brand-muted mt-0.5 leading-tight truncate">
              {t("images.videoUpscalePopover.fast")}
            </div>
          </button>

          <button
            type="button"
            onClick={() => setMethod("quality")}
            disabled={!isSeedvr2Installed}
            title={
              isSeedvr2Installed
                ? t("images.videoUpscalePopover.seedvrInstalledTip")
                : t("images.videoUpscalePopover.seedvrMissingTip")
            }
            className={`p-2 rounded-lg border text-left transition-colors ${
              !isSeedvr2Installed
                ? "bg-brand-input/40 border-brand-border/50 opacity-50 cursor-not-allowed"
                : method === "quality"
                ? "bg-brand-accent/15 border-brand-accent cursor-pointer"
                : "bg-brand-input border-brand-border hover:border-brand-muted cursor-pointer"
            }`}
          >
            <div
              className={`text-[11px] font-bold flex items-center space-x-1 ${
                method === "quality" && isSeedvr2Installed ? "text-brand-accent" : "text-white"
              }`}
            >
              <Wand2 className="w-3 h-3 shrink-0" />
              <span className="truncate">SeedVR2</span>
            </div>
            <div className="text-[10px] text-brand-muted mt-0.5 leading-tight truncate">
              {isSeedvr2Installed ? t("images.videoUpscalePopover.maxDetail") : t("images.videoUpscalePopover.notDownloaded")}
            </div>
          </button>
        </div>
      </div>

      <p className="text-[10px] text-brand-muted leading-snug">
        {t("images.videoUpscalePopover.keepAudioHint")}
      </p>

      <button
        type="button"
        onClick={handleApply}
        disabled={disabled || isUpscaling}
        className="w-full py-2 rounded-lg bg-brand-accent hover:bg-brand-accent-hover text-black font-extrabold text-xs transition-colors flex items-center justify-center space-x-1.5 cursor-pointer disabled:opacity-50"
      >
        {isUpscaling ? (
          <>
            <Loader2 className="w-3.5 h-3.5 animate-spin" />
            <span>{t("images.videoUpscalePopover.processing")}</span>
          </>
        ) : (
          <>
            <Sparkles className="w-3.5 h-3.5" />
            <span>
              {t("images.videoUpscalePopover.startBtn", {
                target: targetPreset === "2x" ? "2×" : "FullHD",
                method: methodLabel,
              })}
            </span>
          </>
        )}
      </button>

      {onSendToRemaster2k && (
        <div className="pt-2 border-t border-brand-border/70">
          <button
            type="button"
            onClick={() => {
              setIsOpen(false);
              onSendToRemaster2k();
            }}
            disabled={disabled || isUpscaling}
            className="w-full py-1.5 px-2.5 rounded-lg bg-brand-input hover:bg-brand-accent/15 border border-brand-accent/40 hover:border-brand-accent text-brand-accent font-bold text-[11px] transition-colors flex items-center justify-center space-x-1.5 cursor-pointer disabled:opacity-50"
            title={t("images.videoUpscalePopover.remasterTitle")}
          >
            <Sparkles className="w-3 h-3" />
            <span>{t("images.videoUpscalePopover.remasterBtn")}</span>
          </button>
        </div>
      )}
    </div>
  );

  if (placement === "inline") {
    return (
      <div className="space-y-2">
        <button
          type="button"
          disabled={disabled || isUpscaling}
          onClick={() => setIsOpen((v) => !v)}
          className={`w-full flex items-center justify-center space-x-2 px-3 py-2 text-xs font-bold rounded-lg border transition-colors cursor-pointer disabled:opacity-50 ${
            isOpen
              ? "bg-brand-accent/15 text-brand-accent border-brand-accent"
              : "bg-brand-input hover:bg-brand-border text-white border-brand-border hover:border-brand-accent/60"
          }`}
          title={t("images.videoUpscalePopover.btnTitle")}
        >
          {isUpscaling ? (
            <Loader2 className="w-3.5 h-3.5 animate-spin text-brand-accent" />
          ) : (
            <Sparkles className="w-3.5 h-3.5 text-brand-accent" />
          )}
          <span>{isUpscaling ? t("images.videoUpscalePopover.btnWorking") : t("images.videoUpscalePopover.btnFull")}</span>
        </button>

        {isOpen && !isUpscaling && (
          <div className="p-3 rounded-xl bg-brand-black/60 border border-brand-border">
            {panelContent}
          </div>
        )}
      </div>
    );
  }

  return (
    <div ref={containerRef} className="relative">
      <button
        type="button"
        disabled={disabled || isUpscaling}
        onClick={() => setIsOpen((v) => !v)}
        className={`flex items-center space-x-1.5 px-3 py-1.5 text-xs font-bold rounded-lg border transition-all cursor-pointer disabled:opacity-50 ${
          isOpen
            ? "bg-brand-accent text-black border-brand-accent"
            : "bg-brand-input hover:bg-brand-accent/15 text-brand-accent border-brand-accent/50"
        }`}
        title={t("images.videoUpscalePopover.btnTitleShort")}
      >
        {isUpscaling ? (
          <Loader2 className="w-3.5 h-3.5 animate-spin" />
        ) : (
          <Sparkles className="w-3.5 h-3.5" />
        )}
        <span>{isUpscaling ? t("images.videoUpscalePopover.btnWorkingShort") : t("images.videoUpscalePopover.btnShort")}</span>
      </button>

      {isOpen && !isUpscaling && (
        <div className="absolute bottom-full left-1/2 -translate-x-1/2 mb-2 w-72 bg-brand-card border border-brand-border rounded-xl p-3.5 shadow-2xl z-40">
          {panelContent}
        </div>
      )}
    </div>
  );
};
