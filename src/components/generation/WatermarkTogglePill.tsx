import React, { useState, useRef, useEffect } from "react";
import { Stamp, Settings2 } from "lucide-react";
import { useI18n } from "../../i18n";
import { WatermarkConfig, isWatermarkConfigured } from "../../types/watermark";

interface WatermarkTogglePillProps {
  config: WatermarkConfig;
  enabled: boolean;
  onToggle: (next: boolean) => void;
  onOpenSettings: () => void;
  compact?: boolean;
}

export const WatermarkTogglePill: React.FC<WatermarkTogglePillProps> = ({
  config,
  enabled,
  onToggle,
  onOpenSettings,
  compact = false,
}) => {
  const { t } = useI18n();
  const [showEmptyPopover, setShowEmptyPopover] = useState(false);
  const rootRef = useRef<HTMLDivElement>(null);
  const configured = isWatermarkConfigured(config);

  useEffect(() => {
    if (!showEmptyPopover) return;
    const handleClickOutside = (e: MouseEvent) => {
      if (rootRef.current && !rootRef.current.contains(e.target as Node)) {
        setShowEmptyPopover(false);
      }
    };
    const handleKey = (e: KeyboardEvent) => {
      if (e.key === "Escape") setShowEmptyPopover(false);
    };
    document.addEventListener("mousedown", handleClickOutside);
    window.addEventListener("keydown", handleKey);
    return () => {
      document.removeEventListener("mousedown", handleClickOutside);
      window.removeEventListener("keydown", handleKey);
    };
  }, [showEmptyPopover]);

  const handleClick = () => {
    if (!enabled && !configured) {
      setShowEmptyPopover((prev) => !prev);
      return;
    }
    setShowEmptyPopover(false);
    onToggle(!enabled);
  };

  const active = enabled && configured;

  return (
    <div ref={rootRef} className="relative inline-flex items-center shrink-0">
      <button
        type="button"
        onClick={handleClick}
        aria-pressed={active}
        title={active ? t("watermark.toggleTipOn") : t("watermark.toggleTipOff")}
        className={`inline-flex items-center gap-1.5 rounded-lg border font-bold transition-all cursor-pointer whitespace-nowrap ${
          compact ? "px-2 py-1 text-[10px]" : "px-2.5 py-1.5 text-[11px]"
        } ${
          active
            ? "bg-brand-accent/15 border-brand-accent/60 text-brand-accent hover:bg-brand-accent/20"
            : "bg-brand-input/70 border-brand-border text-brand-muted hover:text-brand-text hover:border-brand-border-light"
        }`}
      >
        <Stamp className={compact ? "w-3 h-3 shrink-0" : "w-3.5 h-3.5 shrink-0"} />
        <span>{t("watermark.toggleLabel")}</span>
        <span
          className={`w-1.5 h-1.5 rounded-full transition-colors ${
            active ? "bg-brand-accent" : "bg-brand-muted/50"
          }`}
        />
      </button>

      {showEmptyPopover && (
        <div
          role="dialog"
          className="absolute bottom-full right-0 mb-2 w-60 max-w-[calc(100vw-2rem)] rounded-xl bg-brand-card border border-brand-border shadow-2xl p-3 z-50 space-y-2.5 text-left"
        >
          <div className="flex items-start gap-2">
            <div className="p-1.5 rounded-lg bg-brand-accent/15 text-brand-accent shrink-0 mt-0.5">
              <Stamp className="w-3.5 h-3.5" />
            </div>
            <div className="min-w-0">
              <p className="text-xs font-bold text-brand-text leading-snug">
                {t("watermark.emptyTitle")}
              </p>
              <p className="text-[11px] text-brand-muted leading-relaxed mt-0.5">
                {t("watermark.emptyDesc")}
              </p>
            </div>
          </div>
          <button
            type="button"
            onClick={() => {
              setShowEmptyPopover(false);
              onOpenSettings();
            }}
            className="w-full py-1.5 px-3 rounded-lg bg-brand-accent hover:bg-brand-accent-hover text-[var(--brand-on-accent)] text-xs font-bold flex items-center justify-center gap-1.5 transition-colors cursor-pointer"
          >
            <Settings2 className="w-3.5 h-3.5" />
            <span>{t("watermark.emptyBtn")}</span>
          </button>
        </div>
      )}
    </div>
  );
};
