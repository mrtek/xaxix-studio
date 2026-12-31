import React, { useEffect, useRef, useState } from "react";
import { Sparkles, Loader2, X, Zap, Wand2 } from "lucide-react";
import { useI18n } from "../../i18n";

export interface UpscalePopoverButtonProps {
  width?: number;
  height?: number;
  isSeedvr2Installed?: boolean;
  isUpscaling?: boolean;
  disabled?: boolean;
  /** "top" opens a floating popover above the button (Studio bar); "inline" expands in-place (Gallery panel). */
  placement?: "top" | "inline";
  compact?: boolean;
  onStartUpscale: (scale: 2 | 4, method: "nomos" | "seedvr2") => Promise<void> | void;
  /** Optional handoff to «Пресеты → Реставрация (Adonis)» */
  onSendToRestore?: () => void;
}

function calcTargetDims(
  width: number | undefined,
  height: number | undefined,
  scale: 2 | 4,
  method: "nomos" | "seedvr2"
): { w: number; h: number; capped: boolean } | null {
  if (!width || !height || width <= 0 || height <= 0) return null;
  const cap = method === "seedvr2" ? 4096 : 5376;
  const longSide = Math.max(width, height);
  const desiredLong = longSide * scale;
  const capped = desiredLong > cap;
  const effScale = Math.min(desiredLong, cap) / longSide;
  return {
    w: Math.round(width * effScale),
    h: Math.round(height * effScale),
    capped,
  };
}

export const UpscalePopoverButton: React.FC<UpscalePopoverButtonProps> = ({
  width,
  height,
  isSeedvr2Installed = true,
  isUpscaling = false,
  disabled = false,
  placement = "top",
  compact = false,
  onStartUpscale,
  onSendToRestore,
}) => {
  const { t } = useI18n();
  const [isOpen, setIsOpen] = useState(false);
  const [scale, setScale] = useState<2 | 4>(2);
  const [method, setMethod] = useState<"nomos" | "seedvr2">("nomos");
  const containerRef = useRef<HTMLDivElement>(null);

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

  const targetDims = calcTargetDims(width, height, scale, method);

  const handleApply = async () => {
    setIsOpen(false);
    await onStartUpscale(scale, method);
  };

  const panelContent = (
    <div className="space-y-3">
      <div className="flex items-center justify-between gap-2">
        <span className="text-xs font-bold text-white flex items-center space-x-1.5">
          <Sparkles className="w-3.5 h-3.5 text-brand-accent" />
          <span>{t("images.upscalePopover.heading")}</span>
        </span>
        <button
          type="button"
          onClick={() => setIsOpen(false)}
          className="p-0.5 rounded text-brand-muted hover:text-white cursor-pointer"
          title={t("images.upscalePopover.close")}
        >
          <X className="w-3.5 h-3.5" />
        </button>
      </div>

      {/* Scale 2x / 4x */}
      <div className="space-y-1">
        <div className="flex items-center justify-between text-[11px]">
          <span className="text-brand-muted font-semibold">{t("images.upscalePopover.scaleLabel")}</span>
          {targetDims && (
            <span className="font-mono text-brand-accent font-semibold">
              {targetDims.w}×{targetDims.h}
              {targetDims.capped ? t("images.upscalePopover.capped") : ""}
            </span>
          )}
        </div>
        <div className="grid grid-cols-2 gap-1.5">
          {([2, 4] as const).map((s) => (
            <button
              key={s}
              type="button"
              onClick={() => setScale(s)}
              className={`py-1.5 rounded-lg text-xs font-bold border transition-colors cursor-pointer ${
                scale === s
                  ? "bg-brand-accent/15 text-brand-accent border-brand-accent"
                  : "bg-brand-input text-brand-muted border-brand-border hover:text-white"
              }`}
            >
              {s}×
            </button>
          ))}
        </div>
      </div>

      {/* Method Nomos / SeedVR2 */}
      <div className="space-y-1">
        <span className="text-[11px] text-brand-muted font-semibold block">{t("images.upscalePopover.methodLabel")}</span>
        <div className="grid grid-cols-2 gap-1.5">
          <button
            type="button"
            onClick={() => setMethod("nomos")}
            className={`p-2 rounded-lg border text-left transition-colors cursor-pointer ${
              method === "nomos"
                ? "bg-brand-accent/15 border-brand-accent"
                : "bg-brand-input border-brand-border hover:border-brand-muted"
            }`}
          >
            <div
              className={`text-xs font-bold flex items-center space-x-1 ${
                method === "nomos" ? "text-brand-accent" : "text-white"
              }`}
            >
              <Zap className="w-3 h-3 shrink-0" />
              <span>Nomos</span>
            </div>
            <div className="text-[10px] text-brand-muted mt-0.5 leading-tight">
              {t("images.upscalePopover.nomosSub")}
            </div>
          </button>

          <button
            type="button"
            onClick={() => setMethod("seedvr2")}
            disabled={!isSeedvr2Installed}
            title={
              isSeedvr2Installed
                ? t("images.upscalePopover.seedvrInstalledTip")
                : t("images.upscalePopover.seedvrMissingTip")
            }
            className={`p-2 rounded-lg border text-left transition-colors ${
              !isSeedvr2Installed
                ? "bg-brand-input/40 border-brand-border/50 opacity-55 cursor-not-allowed"
                : method === "seedvr2"
                ? "bg-brand-accent/15 border-brand-accent cursor-pointer"
                : "bg-brand-input border-brand-border hover:border-brand-muted cursor-pointer"
            }`}
          >
            <div
              className={`text-xs font-bold flex items-center space-x-1 ${
                method === "seedvr2" && isSeedvr2Installed ? "text-brand-accent" : "text-white"
              }`}
            >
              <Wand2 className="w-3 h-3 shrink-0" />
              <span>SeedVR2</span>
            </div>
            <div className="text-[10px] text-brand-muted mt-0.5 leading-tight">
              {isSeedvr2Installed ? t("images.upscalePopover.maxDetail") : t("images.upscalePopover.notDownloaded")}
            </div>
          </button>
        </div>
      </div>

      <button
        type="button"
        onClick={handleApply}
        disabled={disabled || isUpscaling}
        className="w-full py-2 rounded-lg bg-brand-accent hover:bg-brand-accent-hover text-black font-extrabold text-xs transition-colors flex items-center justify-center space-x-1.5 cursor-pointer disabled:opacity-50"
      >
        {isUpscaling ? (
          <>
            <Loader2 className="w-3.5 h-3.5 animate-spin" />
            <span>{t("images.upscalePopover.processing")}</span>
          </>
        ) : (
          <>
            <Sparkles className="w-3.5 h-3.5" />
            <span>
              {t("images.upscalePopover.startBtn", { scale, method: method === "seedvr2" ? "SeedVR2" : "Nomos" })}
            </span>
          </>
        )}
      </button>

      {onSendToRestore && (
        <button
          type="button"
          disabled={disabled || isUpscaling}
          onClick={() => {
            setIsOpen(false);
            onSendToRestore();
          }}
          className="w-full py-1.5 px-2.5 rounded-lg bg-brand-input hover:bg-brand-border border border-brand-border hover:border-brand-accent/60 text-brand-text text-[11px] font-semibold transition-colors flex items-center justify-between cursor-pointer disabled:opacity-50"
          title={t("images.upscalePopover.restoreTitle")}
        >
          <span>{t("images.upscalePopover.restoreBtn")}</span>
          <span className="text-brand-accent font-bold">→</span>
        </button>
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
              : "bg-brand-input hover:bg-brand-border text-brand-text border-brand-border hover:border-brand-accent/60"
          }`}
          title={t("images.upscalePopover.btnTitle")}
        >
          {isUpscaling ? (
            <Loader2 className="w-3.5 h-3.5 animate-spin text-brand-accent" />
          ) : (
            <Sparkles className="w-3.5 h-3.5 text-brand-accent" />
          )}
          <span>{isUpscaling ? t("images.upscalePopover.btnWorking") : t("images.upscalePopover.btnLabelFull")}</span>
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
        className={`flex items-center space-x-1.5 whitespace-nowrap shrink-0 ${
          compact ? "px-2.5 py-1.5 text-[11px]" : "px-3 py-1.5 text-xs"
        } font-bold rounded-lg border transition-all cursor-pointer disabled:opacity-50 ${
          isOpen
            ? "bg-brand-accent text-black border-brand-accent"
            : "bg-brand-input hover:bg-brand-accent/15 text-brand-accent border-brand-accent/50"
        }`}
        title={t("images.upscalePopover.btnTitleCur")}
      >
        {isUpscaling ? (
          <Loader2 className="w-3.5 h-3.5 animate-spin" />
        ) : (
          <Sparkles className="w-3.5 h-3.5" />
        )}
        <span>
          {isUpscaling
            ? t("images.upscalePopover.btnWorkingShort")
            : compact
            ? t("images.upscalePopover.btnCompact")
            : t("images.upscalePopover.btnDefault")}
        </span>
      </button>

      {isOpen && !isUpscaling && (
        <div className="absolute bottom-full left-1/2 -translate-x-1/2 mb-2 w-64 bg-brand-card border border-brand-border rounded-xl p-3.5 shadow-2xl z-40">
          {panelContent}
        </div>
      )}
    </div>
  );
};
