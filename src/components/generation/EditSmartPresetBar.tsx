import React, { useState } from "react";
import {
  Camera,
  CheckCircle2,
  ChevronDown,
  Download,
  Loader2,
  RefreshCw,
  Sparkles,
  Undo2,
  AlertTriangle,
  X,
} from "lucide-react";
import type { EditSmartPresetSummary, EditTextMode } from "../../utils/tauri";
import { useI18n } from "../../i18n";

const EDIT_TEXT_MODE_OPTIONS: Array<{
  id: EditTextMode;
  labelKey: string;
  titleKey: string;
}> = [
  {
    id: "preserve",
    labelKey: "presets.editBar.textPreserveLabel",
    titleKey: "presets.editBar.textPreserveTip",
  },
  {
    id: "clear_bubbles",
    labelKey: "presets.editBar.textClearLabel",
    titleKey: "presets.editBar.textClearTip",
  },
  {
    id: "remove_all_text",
    labelKey: "presets.editBar.textRemoveLabel",
    titleKey: "presets.editBar.textRemoveTip",
  },
  {
    id: "remove_all_and_bubbles",
    labelKey: "presets.editBar.textRemoveAllLabel",
    titleKey: "presets.editBar.textRemoveAllTip",
  },
];

export interface AppliedSmartPresetInfo {
  presetId: string;
  presetNameRu: string;
  engine: string;
  loraNames: string[];
  vlmUsed: boolean;
  warningRu?: string | null;
  suggestedDownloadLoraId?: string | null;
  suggestedDownloadLoraName?: string | null;
}

interface EditSmartPresetBarProps {
  presets: EditSmartPresetSummary[];
  activePresetId?: string;
  hasBaseImage: boolean;
  hasEditMask: boolean;
  currentEngine: string;
  isBusy: boolean;
  isGenerating: boolean;
  appliedInfo: AppliedSmartPresetInfo | null;
  canUndo: boolean;
  errorText: string | null;
  onApplyPreset: (presetId: string) => void;
  onUndo: () => void;
  editTextMode: EditTextMode;
  onEditTextModeChange: (mode: EditTextMode) => void;
  onClearMask?: () => void;
  onOpenLoraCatalog?: () => void;
  onDismissError?: () => void;
}

export const EditSmartPresetBar: React.FC<EditSmartPresetBarProps> = ({
  presets,
  activePresetId,
  hasBaseImage,
  hasEditMask,
  currentEngine,
  isBusy,
  isGenerating,
  appliedInfo,
  canUndo,
  errorText,
  onApplyPreset,
  onUndo,
  editTextMode,
  onEditTextModeChange,
  onClearMask,
  onOpenLoraCatalog,
  onDismissError,
}) => {
  const { t } = useI18n();
  const [popoverOpen, setPopoverOpen] = useState(false);
  const [activePrimaryId, setActivePrimaryId] = useState<string>(presets[0]?.id ?? "art2real");

  const effectivePresets: EditSmartPresetSummary[] =
    presets.length > 0
      ? presets
      : [
          {
            id: "art2real",
            name_ru: t("presets.editBar.defaultName"),
            badge_ru: t("presets.editBar.defaultBadge"),
            description_ru: t("presets.editBar.defaultDesc"),
            icon: "camera",
            mask_policy: "full_frame_warn",
          },
        ];

  const targetId = activePresetId || activePrimaryId;
  const primaryPreset =
    effectivePresets.find((p) => p.id === targetId) ?? effectivePresets[0];
  const hasMultiple = !activePresetId && effectivePresets.length > 1;
  const disabled = !hasBaseImage || isBusy || isGenerating;
  const engineChangedAfterApply =
    Boolean(appliedInfo) && appliedInfo!.engine !== currentEngine;

  return (
    <div className="space-y-1.5 relative">
      {/* 1-row Smart Preset Action Bar (~36px height) */}
      <div className="flex items-center gap-1.5">
        <button
          type="button"
          disabled={disabled}
          onClick={() => onApplyPreset(primaryPreset.id)}
          title={
            !hasBaseImage
              ? t("presets.editBar.uploadFirstTip")
              : t(`presets.catalog.${primaryPreset.id}.shortDesc` as any) || primaryPreset.description_ru
          }
          className={`flex-1 h-9 px-3 rounded-lg border text-xs font-bold transition-all flex items-center justify-between gap-2 ${
            isBusy
              ? "bg-brand-accent/15 border-brand-accent text-brand-accent cursor-wait"
              : disabled
              ? "bg-brand-input/50 border-brand-border/60 text-brand-muted opacity-60 cursor-not-allowed"
              : "bg-brand-accent/10 border-brand-accent/45 text-brand-accent hover:bg-brand-accent hover:text-[var(--brand-on-accent)] cursor-pointer"
          }`}
        >
          <span className="flex items-center gap-1.5 min-w-0 truncate">
            {isBusy ? (
              <Loader2 className="w-3.5 h-3.5 animate-spin shrink-0" />
            ) : primaryPreset.icon === "camera" ? (
              <Camera className="w-3.5 h-3.5 shrink-0" />
            ) : (
              <Sparkles className="w-3.5 h-3.5 shrink-0" />
            )}
            <span className="truncate">
              {isBusy
                ? t("presets.editBar.busyLabel")
                : activePresetId && activePresetId !== "art2real"
                ? t("presets.editBar.applyLabel")
                : t(`presets.catalog.${primaryPreset.id}.name` as any) || primaryPreset.name_ru}
            </span>
          </span>
          {!isBusy && (
            <span className="text-[10px] font-semibold opacity-80 shrink-0">
              {hasBaseImage ? t("presets.editBar.defaultBadge") : t("presets.editBar.uploadPhotoBadge")}
            </span>
          )}
        </button>

        {hasMultiple && (
          <button
            type="button"
            disabled={isBusy || isGenerating}
            onClick={() => setPopoverOpen((v) => !v)}
            className="h-9 px-2.5 rounded-lg border border-brand-border bg-brand-input text-brand-muted hover:text-white hover:border-brand-muted text-[11px] font-semibold flex items-center gap-1 shrink-0 cursor-pointer transition-colors disabled:opacity-50"
            title={t("presets.editBar.pickOtherTip")}
          >
            <span>{t("presets.editBar.allBtn")}</span>
            <ChevronDown className="w-3.5 h-3.5" />
          </button>
        )}
      </div>

      {/* Text & Comic Bubbles handling selector (only for art2real when base image is loaded) */}
      {hasBaseImage && primaryPreset.id === "art2real" && (
        <div className="rounded-lg border border-brand-border/80 bg-brand-input/60 p-1.5 space-y-1">
          <div className="flex items-center justify-between gap-2 px-0.5">
            <span className="text-[10px] font-semibold uppercase tracking-wide text-brand-muted">
              {t("presets.editBar.textBubblesHeading")}
            </span>
            <button
              type="button"
              disabled={isBusy || isGenerating}
              onClick={() => onEditTextModeChange("off")}
              title={t("presets.editBar.aiDecideTip")}
              className={`text-[10px] font-semibold px-1.5 py-0.5 rounded transition-colors cursor-pointer disabled:opacity-50 ${
                editTextMode === "off"
                  ? "bg-brand-accent/15 text-brand-accent"
                  : "text-brand-muted hover:text-white"
              }`}
            >
              {t("presets.editBar.aiDecideBtn")}
            </button>
          </div>
          <div className="grid grid-cols-2 gap-1">
            {EDIT_TEXT_MODE_OPTIONS.map((opt) => {
              const active = editTextMode === opt.id;
              return (
                <button
                  key={opt.id}
                  type="button"
                  disabled={isBusy || isGenerating}
                  onClick={() => onEditTextModeChange(opt.id)}
                  title={t(opt.titleKey as any)}
                  className={`px-2 py-1 rounded-md border text-[10px] font-semibold transition-all text-center truncate leading-tight ${
                    active
                      ? "bg-brand-accent/15 border-brand-accent text-brand-accent cursor-pointer"
                      : "bg-brand-card/70 border-brand-border/80 text-brand-muted hover:text-brand-text hover:border-brand-muted cursor-pointer"
                  } disabled:opacity-50 disabled:cursor-not-allowed`}
                >
                  {t(opt.labelKey as any)}
                </button>
              );
            })}
          </div>
        </div>
      )}

      {/* Popover catalog for future 2..6+ presets */}
      {hasMultiple && popoverOpen && (
        <div className="absolute right-0 top-10 z-30 w-72 rounded-xl border border-brand-border bg-brand-card shadow-2xl p-1.5 space-y-1">
          {effectivePresets.map((p) => (
            <button
              key={p.id}
              type="button"
              disabled={!hasBaseImage || isBusy || isGenerating}
              onClick={() => {
                setActivePrimaryId(p.id);
                setPopoverOpen(false);
                onApplyPreset(p.id);
              }}
              className="w-full text-left px-2.5 py-2 rounded-lg hover:bg-brand-input transition-colors flex items-start gap-2 cursor-pointer disabled:opacity-50"
            >
              <Sparkles className="w-3.5 h-3.5 text-brand-accent shrink-0 mt-0.5" />
              <div className="min-w-0">
                <div className="text-xs font-bold text-white leading-tight">
                  {t(`presets.catalog.${p.id}.name` as any) || p.name_ru}
                </div>
                <div className="text-[11px] text-brand-muted leading-snug mt-0.5">
                  {t(`presets.catalog.${p.id}.shortDesc` as any) || p.description_ru}
                </div>
              </div>
            </button>
          ))}
        </div>
      )}

      {/* Inline error banner */}
      {errorText && (
        <div className="px-2.5 py-2 rounded-lg border border-rose-500/40 bg-rose-500/10 text-rose-400 text-[11px] flex items-start justify-between gap-2">
          <span className="leading-snug">{errorText}</span>
          <div className="flex items-center gap-1 shrink-0">
            <button
              type="button"
              onClick={() => onApplyPreset(primaryPreset.id)}
              className="px-1.5 py-0.5 rounded bg-rose-500/20 hover:bg-rose-500/30 font-semibold cursor-pointer"
            >
              {t("presets.editBar.retry")}
            </button>
            {onDismissError && (
              <button
                type="button"
                onClick={onDismissError}
                className="p-0.5 hover:opacity-80 cursor-pointer"
                aria-label={t("presets.editBar.closeErrAria")}
              >
                <X className="w-3 h-3" />
              </button>
            )}
          </div>
        </div>
      )}

      {/* Compact applied summary card with 1-click Undo & actionable micro-chips */}
      {appliedInfo && !isBusy && (
        <div className="px-2.5 py-2 rounded-lg border border-emerald-500/35 bg-emerald-500/10 space-y-1.5">
          <div className="flex items-center justify-between gap-2">
            <span className="text-[11px] font-bold text-emerald-400 flex items-center gap-1.5 min-w-0 truncate">
              <CheckCircle2 className="w-3.5 h-3.5 shrink-0" />
              <span className="truncate">
                {t("presets.editBar.appliedPrefix", {
                  name: t(`presets.catalog.${appliedInfo.presetId}.name` as any) || appliedInfo.presetNameRu,
                })}
              </span>
            </span>
            {canUndo && (
              <button
                type="button"
                disabled={isGenerating}
                onClick={onUndo}
                className="px-2 py-0.5 rounded border border-brand-border bg-brand-card text-[11px] font-semibold text-brand-muted hover:text-white hover:border-brand-muted flex items-center gap-1 shrink-0 cursor-pointer transition-colors disabled:opacity-50"
                title={t("presets.editBar.undoTip")}
              >
                <Undo2 className="w-3 h-3" />
                <span>{t("presets.editBar.undo")}</span>
              </button>
            )}
          </div>

          {/* Micro-chips */}
          <div className="flex flex-wrap items-center gap-1">
            <span className="px-1.5 py-0.5 rounded bg-brand-card border border-brand-border text-[10px] font-semibold text-white">
              {t("presets.editBar.promptReady")}
            </span>
            {appliedInfo.loraNames.length > 0 ? (
              <span
                className="px-1.5 py-0.5 rounded bg-brand-card border border-brand-border text-[10px] font-semibold text-brand-accent truncate max-w-[220px]"
                title={appliedInfo.loraNames.join(", ")}
              >
                LoRA: {appliedInfo.loraNames.length === 1 ? appliedInfo.loraNames[0] : `+${appliedInfo.loraNames.length}`}
              </span>
            ) : (
              <span
                className="px-1.5 py-0.5 rounded bg-brand-card border border-brand-border text-[10px] text-brand-muted"
                title={t("presets.editBar.noLoraTip")}
              >
                {t("presets.editBar.noLora")}
              </span>
            )}

            {appliedInfo.suggestedDownloadLoraId && onOpenLoraCatalog && (
              <button
                type="button"
                disabled={isGenerating}
                onClick={onOpenLoraCatalog}
                className="px-1.5 py-0.5 rounded border border-brand-accent/45 bg-brand-accent/10 text-brand-accent hover:bg-brand-accent hover:text-[var(--brand-on-accent)] text-[10px] font-semibold flex items-center gap-1 cursor-pointer transition-colors"
                title={t("presets.editBar.downloadLoraTip", { name: appliedInfo.suggestedDownloadLoraName ?? "Anything2Real" })}
              >
                <Download className="w-2.5 h-2.5" />
                <span>{t("presets.editBar.downloadLora")}</span>
              </button>
            )}

            {engineChangedAfterApply && (
              <button
                type="button"
                disabled={isGenerating}
                onClick={() => onApplyPreset(appliedInfo.presetId)}
                className="px-1.5 py-0.5 rounded border border-amber-500/40 bg-amber-500/15 text-amber-400 hover:bg-amber-500/25 text-[10px] font-semibold flex items-center gap-1 cursor-pointer transition-colors"
                title={t("presets.editBar.refreshEngineTip")}
              >
                <RefreshCw className="w-2.5 h-2.5" />
                <span>{t("presets.editBar.refreshEngine")}</span>
              </button>
            )}
          </div>

          {/* Active mask warning */}
          {hasEditMask && (
            <div className="flex items-center justify-between gap-2 pt-1 border-t border-emerald-500/20 text-[10px] text-amber-400">
              <span className="flex items-center gap-1 min-w-0 truncate">
                <AlertTriangle className="w-3 h-3 shrink-0" />
                <span className="truncate">{t("presets.editBar.maskActive")}</span>
              </span>
              {onClearMask && (
                <button
                  type="button"
                  disabled={isGenerating}
                  onClick={onClearMask}
                  className="px-1.5 py-0.5 rounded border border-amber-500/40 bg-amber-500/10 hover:bg-amber-500/20 font-semibold shrink-0 cursor-pointer"
                >
                  {t("presets.editBar.clearMask")}
                </button>
              )}
            </div>
          )}

          {/* Fallback warning (e.g. visual projector missing) */}
          {appliedInfo.warningRu && (
            <div className="text-[10px] text-amber-400/90 leading-snug pt-0.5">
              {appliedInfo.warningRu}
            </div>
          )}
        </div>
      )}
    </div>
  );
};
