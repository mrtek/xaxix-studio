import React from "react";
import { Download, Loader2, Sparkles, AlertTriangle, Check } from "lucide-react";
import { useI18n } from "../../i18n";
import type {
  AdonisRestoreMode,
  AdonisRestoreSettings,
  AdonisTargetSize,
} from "../../types/generation";

interface AdonisRestorePanelProps {
  isInstalled: boolean;
  isInstalling: boolean;
  installProgress: { message: string; percent: number } | null;
  onInstall: () => void;
  settings: AdonisRestoreSettings;
  onChange: (next: AdonisRestoreSettings) => void;
  sourceDims: { width: number; height: number } | null;
  gpuVramGb: number;
  disabled?: boolean;
}

function computeTargetDims(
  origW: number,
  origH: number,
  targetLong: number
): { width: number; height: number } {
  const scale = targetLong / Math.max(origW, origH, 64);
  const w = Math.min(2048, Math.max(512, Math.round((origW * scale) / 64) * 64));
  const h = Math.min(2048, Math.max(512, Math.round((origH * scale) / 64) * 64));
  return { width: w, height: h };
}

export const AdonisRestorePanel: React.FC<AdonisRestorePanelProps> = ({
  isInstalled,
  isInstalling,
  installProgress,
  onInstall,
  settings,
  onChange,
  sourceDims,
  gpuVramGb,
  disabled = false,
}) => {
  const { t } = useI18n();
  const targetDims = sourceDims
    ? computeTargetDims(sourceDims.width, sourceDims.height, settings.targetSize)
    : null;

  const vramThreshold =
    settings.targetSize >= 2048 ? 15.5 : settings.targetSize >= 1536 ? 11.5 : 7.5;
  const exceedsVramComfort = gpuVramGb > 0 && gpuVramGb < vramThreshold;

  const modeOptions: Array<{
    id: AdonisRestoreMode;
    title: string;
    subtitle: string;
    spanFull?: boolean;
  }> = [
    {
      id: "deep_qwen",
      title: t("presets.adonis.modeDeepTitle"),
      subtitle: t("presets.adonis.modeDeepSub"),
      spanFull: true,
    },
    {
      id: "fast",
      title: t("presets.adonis.modeFastTitle"),
      subtitle: t("presets.adonis.modeFastSub"),
    },
    {
      id: "natural",
      title: t("presets.adonis.modeNatTitle"),
      subtitle: t("presets.adonis.modeNatSub"),
    },
  ];

  const needsAdonisDownload = !isInstalled && settings.mode !== "deep_qwen";

  const sizeOptions: Array<{ size: AdonisTargetSize; vramHint: string }> = [
    { size: 1280, vramHint: t("presets.adonis.hint8") },
    { size: 1536, vramHint: t("presets.adonis.hint12") },
    { size: 2048, vramHint: t("presets.adonis.hint16") },
  ];

  return (
    <div className="rounded-xl border border-brand-border bg-brand-card p-3 space-y-3">
      {/* Mode selector */}
      <div className="space-y-1.5">
        <div className="text-[10px] font-bold uppercase tracking-wider text-brand-muted">
          {t("presets.adonis.modeHeading")}
        </div>
        <div className="grid grid-cols-2 gap-1.5">
          {modeOptions.map((opt) => {
            const active = settings.mode === opt.id;
            return (
              <button
                key={opt.id}
                type="button"
                disabled={disabled}
                onClick={() => onChange({ ...settings, mode: opt.id })}
                className={`p-2 rounded-lg border text-left transition-all cursor-pointer disabled:opacity-50 ${
                  opt.spanFull ? "col-span-2" : ""
                } ${
                  active
                    ? "bg-brand-accent/15 border-brand-accent text-brand-text"
                    : "bg-brand-input/60 border-brand-border text-brand-muted hover:border-brand-accent/50 hover:text-brand-text"
                }`}
              >
                <div className="text-[11px] font-bold leading-tight">{opt.title}</div>
                <div className="text-[10px] text-brand-muted mt-0.5 leading-tight">
                  {opt.subtitle}
                </div>
              </button>
            );
          })}
        </div>
      </div>

      {needsAdonisDownload && (
        <div className="rounded-lg border border-brand-accent/40 bg-brand-input/50 p-2.5 space-y-2">
          <div className="flex items-start gap-2">
            <Sparkles className="w-4 h-4 text-brand-accent shrink-0 mt-0.5" />
            <div className="space-y-0.5 min-w-0">
              <div className="text-[11px] font-bold text-brand-text">
                {t("presets.adonis.needModule")}
              </div>
              <p className="text-[10px] text-brand-muted leading-snug">
                {t("presets.adonis.orDeepHint")}
              </p>
            </div>
          </div>
          {isInstalling && installProgress ? (
            <div className="space-y-1">
              <div className="flex items-center justify-between text-[10px]">
                <span className="text-brand-text truncate pr-2 flex items-center gap-1.5">
                  <Loader2 className="w-3 h-3 animate-spin text-brand-accent shrink-0" />
                  <span className="truncate">{installProgress.message}</span>
                </span>
                <span className="font-mono font-bold text-brand-accent shrink-0">
                  {Math.round(installProgress.percent)}%
                </span>
              </div>
              <div className="h-1.5 w-full rounded-full bg-brand-bg overflow-hidden">
                <div
                  className="h-full bg-brand-accent transition-all duration-300"
                  style={{ width: `${Math.min(100, Math.max(2, installProgress.percent))}%` }}
                />
              </div>
            </div>
          ) : (
            <button
              type="button"
              disabled={disabled || isInstalling}
              onClick={onInstall}
              className="w-full py-1.5 px-3 rounded-lg bg-brand-accent hover:bg-brand-accent-hover text-[var(--brand-on-accent)] text-xs font-extrabold flex items-center justify-center gap-1.5 transition-colors cursor-pointer disabled:opacity-50"
            >
              <Download className="w-3.5 h-3.5" />
              <span>{t("presets.adonis.downloadBtn")}</span>
            </button>
          )}
        </div>
      )}

      {/* Target size selector */}
      <div className="space-y-1.5">
        <div className="flex items-center justify-between gap-2">
          <span className="text-[10px] font-bold uppercase tracking-wider text-brand-muted">
            {t("presets.adonis.sizeHeading")}
          </span>
          {targetDims && (
            <span className="text-[10px] font-mono text-brand-accent font-semibold">
              → {targetDims.width} × {targetDims.height} px
            </span>
          )}
        </div>
        <div className="grid grid-cols-3 gap-1.5">
          {sizeOptions.map((opt) => {
            const active = settings.targetSize === opt.size;
            return (
              <button
                key={opt.size}
                type="button"
                disabled={disabled}
                onClick={() => onChange({ ...settings, targetSize: opt.size })}
                className={`py-1.5 px-2 rounded-lg border text-center transition-all cursor-pointer disabled:opacity-50 ${
                  active
                    ? "bg-brand-accent/15 border-brand-accent text-brand-text"
                    : "bg-brand-input/60 border-brand-border text-brand-muted hover:border-brand-accent/50 hover:text-brand-text"
                }`}
              >
                <div className="text-[11px] font-bold font-mono">{opt.size} px</div>
                <div className="text-[9px] text-brand-muted">{opt.vramHint}</div>
              </button>
            );
          })}
        </div>
        {exceedsVramComfort && (
          <div className="text-[10px] text-amber-400 leading-snug">
            {t("presets.adonis.vramWarn", { vram: Math.round(gpuVramGb), size: settings.targetSize })}
          </div>
        )}
      </div>

      {/* Preserve colors toggle */}
      <button
        type="button"
        disabled={disabled}
        onClick={() => onChange({ ...settings, preserveColors: !settings.preserveColors })}
        title={t("presets.adonis.keepBwTip")}
        className="w-full flex items-center justify-between gap-2 px-2.5 py-2 rounded-lg border border-brand-border bg-brand-input/50 hover:border-brand-accent/50 transition-colors cursor-pointer disabled:opacity-50"
      >
        <div className="text-left min-w-0">
          <div className="text-[11px] font-semibold text-brand-text">
            {t("presets.adonis.keepBwTitle")}
          </div>
          <div className="text-[9px] text-brand-muted leading-tight mt-0.5">
            {settings.preserveColors
              ? t("presets.adonis.keepBwOn")
              : t("presets.adonis.keepBwOff")}
          </div>
        </div>
        <span
          className={`w-4 h-4 rounded flex items-center justify-center border transition-colors shrink-0 ${
            settings.preserveColors
              ? "bg-brand-accent border-brand-accent text-[var(--brand-on-accent)]"
              : "bg-brand-bg border-brand-border"
          }`}
        >
          {settings.preserveColors && <Check className="w-3 h-3 stroke-[3]" />}
        </span>
      </button>

      {/* Honest limitation hint */}
      <div className="flex items-start gap-2 rounded-lg border border-amber-500/30 bg-amber-500/10 px-2.5 py-2 text-[10px] text-amber-400 leading-snug">
        <AlertTriangle className="w-3.5 h-3.5 shrink-0 mt-0.5" />
        <span>
          {t("presets.adonis.bestForNote")}
        </span>
      </div>
    </div>
  );
};
