import React, { useEffect, useState } from "react";
import { Download, Loader2, Maximize2, RotateCcw, Square, Type, Brush } from "lucide-react";
import type { PromptState } from "../types/prompt";
import type { OutpaintPad } from "../types/generation";
import type { OutpaintPadState } from "./IdeogramOutpaintCanvas";
import { useI18n } from "../i18n";

export type IdeogramEditSubMode = "normal" | "edit_box" | "text_edit" | "outpaint";

export function resolveIdeogramEditSubMode(promptState: PromptState): IdeogramEditSubMode {
  if (promptState.ideogramOutpaintEnabled) return "outpaint";
  if (promptState.ideogramEditBoxesEnabled) return "edit_box";
  if (promptState.ideogramEditTextBoxesEnabled) return "text_edit";
  return "normal";
}

interface IdeogramEditPanelProps {
  baseImageSrc: string | null;
  promptState: PromptState;
  onPromptStateChange: (updater: (prev: PromptState) => PromptState) => void;
  isIdeogramEngine?: boolean;
  editExpandMode?: boolean;
  onEditExpandModeChange?: (val: boolean) => void;
  editOutpaintPad?: OutpaintPad | null;
  onEditOutpaintPadChange?: (pad: OutpaintPad) => void;
  isOutpaintLoraInstalled: boolean;
  isDownloadingOutpaintLora: boolean;
  onDownloadOutpaintLora?: () => void;
  hideOutpaintPreview?: boolean;
}

const DEFAULT_OUTPAINT: OutpaintPadState = {
  pad_left: 0,
  pad_right: 0,
  pad_top: 0,
  pad_bottom: 0,
  rotate_deg: 0,
};

const RATIO_PRESETS: Array<{ label: string; ratio: number }> = [
  { label: "16:9", ratio: 16 / 9 },
  { label: "9:16", ratio: 9 / 16 },
  { label: "1:1", ratio: 1 },
  { label: "4:3", ratio: 4 / 3 },
  { label: "3:4", ratio: 3 / 4 },
  { label: "3:2", ratio: 3 / 2 },
  { label: "2:3", ratio: 2 / 3 },
  { label: "21:9", ratio: 21 / 9 },
];

export function computeIdeogramOutpaintDims(
  sw: number,
  sh: number,
  pad: OutpaintPadState,
  allowRotation = true
): { w: number; h: number; mp: number; canvasW: number; canvasH: number } {
  const deg = allowRotation ? Math.max(-25, Math.min(25, pad.rotate_deg)) : 0;
  const rad = (deg * Math.PI) / 180;
  const absC = Math.abs(Math.cos(rad));
  const absS = Math.abs(Math.sin(rad));
  const rw = Math.max(1, Math.ceil(sw * absC + sh * absS));
  const rh = Math.max(1, Math.ceil(sw * absS + sh * absC));
  const cw = Math.max(1, rw + pad.pad_left + pad.pad_right);
  const ch = Math.max(1, rh + pad.pad_top + pad.pad_bottom);

  const area = cw * ch;
  let scale = Math.sqrt(1_400_000 / area);
  let outW = Math.max(512, Math.round((cw * scale) / 32) * 32);
  let outH = Math.max(512, Math.round((ch * scale) / 32) * 32);
  if (outW * outH > 1_500_000) {
    scale *= Math.sqrt(1_450_000 / (outW * outH));
    outW = Math.max(512, Math.floor((cw * scale) / 32) * 32);
    outH = Math.max(512, Math.floor((ch * scale) / 32) * 32);
  }
  return { w: outW, h: outH, mp: (outW * outH) / 1_000_000, canvasW: cw, canvasH: ch };
}

export const IdeogramEditPanel: React.FC<IdeogramEditPanelProps> = ({
  baseImageSrc,
  promptState,
  onPromptStateChange,
  isIdeogramEngine = true,
  editExpandMode = false,
  onEditExpandModeChange,
  editOutpaintPad = null,
  onEditOutpaintPadChange,
  isOutpaintLoraInstalled,
  isDownloadingOutpaintLora,
  onDownloadOutpaintLora,
  hideOutpaintPreview: _hideOutpaintPreview = false,
}) => {
  const { t } = useI18n();
  const [srcDims, setSrcDims] = useState<{ w: number; h: number }>({ w: 1024, h: 1024 });

  useEffect(() => {
    if (!baseImageSrc) return;
    const img = new Image();
    img.onload = () => {
      if (img.naturalWidth > 0 && img.naturalHeight > 0) {
        setSrcDims({ w: img.naturalWidth, h: img.naturalHeight });
      }
    };
    img.src = baseImageSrc;
  }, [baseImageSrc]);

  const activeMode: IdeogramEditSubMode = isIdeogramEngine
    ? resolveIdeogramEditSubMode(promptState)
    : editExpandMode
    ? "outpaint"
    : "normal";
  const outpaintOn = activeMode === "outpaint";

  const pad: OutpaintPadState = isIdeogramEngine
    ? promptState.ideogramOutpaint ||
      (editOutpaintPad
        ? {
            pad_left: editOutpaintPad.left,
            pad_right: editOutpaintPad.right,
            pad_top: editOutpaintPad.top,
            pad_bottom: editOutpaintPad.bottom,
            rotate_deg: 0,
          }
        : DEFAULT_OUTPAINT)
    : editOutpaintPad
    ? {
        pad_left: editOutpaintPad.left,
        pad_right: editOutpaintPad.right,
        pad_top: editOutpaintPad.top,
        pad_bottom: editOutpaintPad.bottom,
        rotate_deg: 0,
      }
    : promptState.ideogramOutpaint
    ? { ...promptState.ideogramOutpaint, rotate_deg: 0 }
    : DEFAULT_OUTPAINT;

  const boxCount = promptState.ideogramEditBoxes?.length ?? 0;
  const textBoxCount = promptState.ideogramEditTextBoxes?.length ?? 0;

  const setSubMode = (mode: IdeogramEditSubMode) => {
    const isOutpaint = mode === "outpaint";
    onEditExpandModeChange?.(isOutpaint);
    onPromptStateChange((prev) => ({
      ...prev,
      ideogramOutpaintEnabled: isOutpaint,
      ideogramEditBoxesEnabled: isIdeogramEngine ? mode === "edit_box" : false,
      ideogramEditTextBoxesEnabled: isIdeogramEngine ? mode === "text_edit" : false,
    }));
  };

  const setPad = (next: Partial<OutpaintPadState>) => {
    const merged: OutpaintPadState = {
      ...pad,
      ...next,
    };
    onPromptStateChange((prev) => ({
      ...prev,
      ideogramOutpaint: merged,
    }));
    onEditOutpaintPadChange?.({
      left: merged.pad_left,
      right: merged.pad_right,
      top: merged.pad_top,
      bottom: merged.pad_bottom,
      feather: editOutpaintPad?.feather ?? 40,
    });
  };

  const snap8 = (val: number) => Math.max(0, Math.min(1024, Math.round(val / 8) * 8));

  const applyTargetRatio = (targetRatio: number) => {
    const sw = srcDims.w;
    const sh = srcDims.h;
    const currentRatio = sw / sh;
    if (targetRatio > currentRatio) {
      const targetW = Math.round(sh * targetRatio);
      const extra = Math.max(0, targetW - sw);
      const half = snap8(extra / 2);
      const other = snap8(extra - half);
      setPad({ pad_left: half, pad_right: other, pad_top: 0, pad_bottom: 0 });
    } else {
      const targetH = Math.round(sw / targetRatio);
      const extra = Math.max(0, targetH - sh);
      const half = snap8(extra / 2);
      const other = snap8(extra - half);
      setPad({ pad_left: 0, pad_right: 0, pad_top: half, pad_bottom: other });
    }
  };

  const applyMarginPct = (pct: number) => {
    const mx = snap8((srcDims.w * pct) / 100);
    const my = snap8((srcDims.h * pct) / 100);
    setPad({ pad_left: mx, pad_right: mx, pad_top: my, pad_bottom: my });
  };

  const outDims = computeIdeogramOutpaintDims(srcDims.w, srcDims.h, pad, isIdeogramEngine);

  const tabs: Array<{
    id: IdeogramEditSubMode;
    label: string;
    Icon: React.FC<{ className?: string }>;
    badge?: string;
  }> = isIdeogramEngine
    ? [
        { id: "normal", label: t("images.ideogramEdit.modeNormal"), Icon: Brush },
        { id: "edit_box", label: t("images.ideogramEdit.modeEditBox"), Icon: Square, badge: `${boxCount}/2` },
        { id: "text_edit", label: t("images.ideogramEdit.modeTextEdit"), Icon: Type, badge: `${textBoxCount}/4` },
        { id: "outpaint", label: t("images.ideogramEdit.modeOutpaint"), Icon: Maximize2 },
      ]
    : [
        { id: "normal", label: t("images.ideogramEdit.modeNormal"), Icon: Brush },
        { id: "outpaint", label: t("images.ideogramEdit.modeOutpaintShort"), Icon: Maximize2 },
      ];

  return (
    <div className="mb-2 rounded-xl border border-brand-border bg-brand-card/90 p-2 space-y-2 shrink-0">
      <div className="flex flex-wrap items-center justify-between gap-2">
        <div className="inline-flex flex-wrap items-center gap-1 p-0.5 rounded-lg bg-brand-black border border-brand-border">
          {tabs.map(({ id, label, Icon, badge }) => {
            const isAct = activeMode === id;
            return (
              <button
                key={id}
                type="button"
                aria-pressed={isAct}
                onClick={() => setSubMode(id)}
                className={`px-2.5 py-1 rounded-md text-[11px] font-bold flex items-center gap-1.5 transition-colors cursor-pointer ${
                  isAct
                    ? "bg-brand-accent text-black"
                    : "text-brand-muted hover:text-white hover:bg-brand-input/60"
                }`}
              >
                <Icon className="w-3.5 h-3.5 shrink-0" />
                <span>{label}</span>
                {badge && (
                  <span
                    className={`text-[10px] font-mono px-1 rounded leading-tight ${
                      isAct ? "bg-black/25 text-current" : "bg-brand-input text-brand-muted"
                    }`}
                  >
                    {badge}
                  </span>
                )}
              </button>
            );
          })}
        </div>

        {outpaintOn && (
          <span className="text-[10px] font-mono px-2 py-0.5 rounded bg-black/50 border border-brand-border text-brand-accent">
            {isIdeogramEngine
              ? t("images.ideogramEdit.outDimsMp", { w: outDims.w, h: outDims.h, mp: outDims.mp.toFixed(2) })
              : `${srcDims.w}×${srcDims.h} → ${outDims.canvasW}×${outDims.canvasH}`}
          </span>
        )}
      </div>

      {isIdeogramEngine && outpaintOn && !isOutpaintLoraInstalled && (
        <div className="flex flex-wrap items-center justify-between gap-2 rounded-lg bg-amber-500/10 border border-amber-500/40 px-2.5 py-1.5 text-[11px] text-amber-200">
          <span>
            {t("images.ideogramEdit.needOutpaintModule")}
          </span>
          <button
            type="button"
            disabled={isDownloadingOutpaintLora}
            onClick={onDownloadOutpaintLora}
            className="px-2.5 py-1 rounded-md bg-amber-500 hover:bg-amber-400 text-black font-bold text-[10px] flex items-center gap-1 disabled:opacity-60 cursor-pointer"
          >
            {isDownloadingOutpaintLora ? (
              <Loader2 className="w-3 h-3 animate-spin" />
            ) : (
              <Download className="w-3 h-3" />
            )}
            <span>{isDownloadingOutpaintLora ? t("images.ideogramEdit.downloading") : t("images.ideogramEdit.downloadModule")}</span>
          </button>
        </div>
      )}

      {outpaintOn && (
        <div className="space-y-1.5 pt-0.5">
          {/* Row 1: Aspect presets + % expand + reset + optional rotation (Ideogram) */}
          <div className="flex flex-wrap items-center justify-between gap-2">
            <div className="flex flex-wrap items-center gap-1">
              {RATIO_PRESETS.map((p) => (
                <button
                  key={p.label}
                  type="button"
                  onClick={() => applyTargetRatio(p.ratio)}
                  className="px-2 py-0.5 rounded bg-brand-input hover:bg-brand-border text-[10px] font-bold text-white border border-brand-border cursor-pointer"
                >
                  {p.label}
                </button>
              ))}
              <button
                type="button"
                onClick={() => applyMarginPct(20)}
                className="px-2 py-0.5 rounded bg-brand-input hover:bg-brand-border text-[10px] font-bold text-brand-accent border border-brand-accent/40 cursor-pointer"
              >
                +20%
              </button>
              <button
                type="button"
                onClick={() => applyMarginPct(50)}
                className="px-2 py-0.5 rounded bg-brand-input hover:bg-brand-border text-[10px] font-bold text-brand-accent border border-brand-accent/40 cursor-pointer"
              >
                +50%
              </button>
              <button
                type="button"
                onClick={() => setPad(DEFAULT_OUTPAINT)}
                title={t("images.ideogramEdit.resetTitle")}
                className="px-1.5 py-0.5 rounded bg-brand-input hover:bg-brand-border text-[10px] font-semibold text-brand-muted hover:text-white border border-brand-border flex items-center gap-1 cursor-pointer"
              >
                <RotateCcw className="w-3 h-3" />
                <span>{t("images.ideogramEdit.reset")}</span>
              </button>
            </div>

            {isIdeogramEngine && (
              <div className="flex items-center gap-1.5 text-[10px]">
                <span className="text-brand-muted">{t("images.ideogramEdit.rotationLabel")}</span>
                <input
                  type="range"
                  min={-25}
                  max={25}
                  step={0.5}
                  value={pad.rotate_deg}
                  onChange={(e) => setPad({ rotate_deg: Number(e.target.value) })}
                  className="w-24 accent-brand-accent cursor-pointer"
                />
                <button
                  type="button"
                  onClick={() => setPad({ rotate_deg: 0 })}
                  title={t("images.ideogramEdit.resetRotationTitle")}
                  className="font-mono text-white hover:text-brand-accent cursor-pointer min-w-[38px] text-right"
                >
                  {pad.rotate_deg.toFixed(1)}°
                </button>
              </div>
            )}
          </div>

          {/* Row 2: Compact numeric steppers for padding (px) */}
          <div className="flex flex-wrap items-center gap-2 text-[10px]">
            {(
              [
                { key: "pad_left", label: t("images.ideogramEdit.padLeft") },
                { key: "pad_right", label: t("images.ideogramEdit.padRight") },
                { key: "pad_top", label: t("images.ideogramEdit.padTop") },
                { key: "pad_bottom", label: t("images.ideogramEdit.padBottom") },
              ] as const
            ).map(({ key, label }) => (
              <label key={key} className="inline-flex items-center gap-1.5 text-brand-muted">
                <span>{label}</span>
                <input
                  type="number"
                  min={0}
                  max={1024}
                  step={16}
                  value={pad[key]}
                  onChange={(e) => {
                    const v = Math.max(0, Math.min(1024, Math.round(Number(e.target.value) || 0)));
                    setPad({ [key]: v });
                  }}
                  className="w-16 px-1.5 py-0.5 rounded bg-brand-input border border-brand-border text-white font-mono text-[10px] focus:outline-none focus:border-brand-accent"
                />
                <span className="text-[9px] text-brand-muted/70">px</span>
              </label>
            ))}
          </div>
        </div>
      )}
    </div>
  );
};
