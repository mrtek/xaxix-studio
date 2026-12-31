import React from "react";
import {
  CheckCircle2,
  Loader2,
  ShieldCheck,
  Minimize2,
  Maximize2,
  Play,
  Square,
  Save,
  AlertTriangle,
  Scissors,
} from "lucide-react";
import { CharSwapBatchProgressPayload, CharSwapSegmentState } from "../../utils/tauri";
import { useI18n } from "../../i18n";

interface CharacterSwapProgressOverlayProps {
  batch: CharSwapBatchProgressPayload;
  collapsed: boolean;
  onToggleCollapse: () => void;
  onContinueCheckpoint: () => void;
  onSavePartial: () => void;
  onCancelAll: () => void;
  onPreviewSegment?: (seg: CharSwapSegmentState) => void;
}

function fmtMmSs(sec?: number | null): string {
  if (sec == null || !Number.isFinite(sec) || sec < 0) return "—";
  const s = Math.max(0, Math.round(sec));
  const m = Math.floor(s / 60);
  const rem = s % 60;
  return `${String(m).padStart(2, "0")}:${String(rem).padStart(2, "0")}`;
}

export const CharacterSwapProgressOverlay: React.FC<CharacterSwapProgressOverlayProps> = ({
  batch,
  collapsed,
  onToggleCollapse,
  onContinueCheckpoint,
  onSavePartial,
  onCancelAll,
  onPreviewSegment,
}) => {
  const { t } = useI18n();
  const doneSegments = batch.segments.filter((s) => s.status === "done");
  const doneSec = doneSegments.reduce(
    (acc, s) => acc + Math.max(0, (s.num_frames - s.overlap_trim_frames) / 24),
    0
  );
  const isCheckpoint = batch.status === "awaiting_checkpoint";
  const pct = Math.min(100, Math.max(0, Math.round(batch.overall_percent)));

  // Compact top bar mode (lets user watch already-completed segments in the player!)
  if (collapsed) {
    return (
      <div className="shrink-0 mb-2 rounded-xl bg-brand-surface border border-brand-accent/40 px-3 py-2 flex items-center justify-between gap-3">
        <div className="flex items-center gap-2.5 min-w-0">
          {isCheckpoint ? (
            <CheckCircle2 className="w-4 h-4 text-emerald-400 shrink-0" />
          ) : (
            <Loader2 className="w-4 h-4 animate-spin text-brand-accent shrink-0" />
          )}
          <div className="min-w-0">
            <div className="text-xs font-semibold text-brand-text truncate">
              {batch.phase || t("video.charSwapProgress.segmentFallback", { cur: batch.current_segment, total: batch.total_segments })}
            </div>
            <div className="text-[10px] text-brand-muted font-mono">
              {pct}% · {t("video.charSwapProgress.elapsedInline", { time: fmtMmSs(batch.elapsed_sec) })}
              {batch.eta_sec != null && batch.eta_sec > 0 ? ` · ${t("video.charSwapProgress.etaInline", { time: fmtMmSs(batch.eta_sec) })}` : ""}
            </div>
          </div>
        </div>
        <div className="flex items-center gap-1.5 shrink-0">
          {isCheckpoint && (
            <>
              <button
                type="button"
                onClick={onContinueCheckpoint}
                className="px-2.5 py-1 rounded-lg bg-brand-accent hover:bg-brand-accent-hover text-black text-[11px] font-bold flex items-center gap-1 cursor-pointer"
              >
                <Play className="w-3 h-3 fill-current" />
                {t("video.charSwapProgress.continueShort", { count: batch.total_segments - 1 })}
              </button>
              <button
                type="button"
                onClick={onSavePartial}
                className="px-2 py-1 rounded-lg bg-brand-card hover:bg-brand-border/60 border border-brand-border text-brand-text text-[11px] font-semibold cursor-pointer"
              >
                {t("video.charSwapProgress.saveFirst")}
              </button>
              <button
                type="button"
                onClick={onCancelAll}
                className="px-2 py-1 rounded-lg bg-red-500/15 hover:bg-red-500/25 border border-red-500/35 text-red-400 text-[11px] font-semibold cursor-pointer"
              >
                {t("video.charSwapProgress.cancel")}
              </button>
            </>
          )}
          <button
            type="button"
            onClick={onToggleCollapse}
            className="p-1.5 rounded-lg bg-brand-card hover:bg-brand-border/60 border border-brand-border text-brand-muted hover:text-brand-text cursor-pointer"
            title={t("video.charSwapProgress.expandTip")}
          >
            <Maximize2 className="w-3.5 h-3.5" />
          </button>
        </div>
      </div>
    );
  }

  return (
    <div className="absolute inset-0 z-20 bg-black/65 backdrop-blur-sm flex items-center justify-center p-4">
      <div className="max-w-xl w-full rounded-2xl bg-brand-card/95 border border-brand-border p-5 shadow-2xl space-y-4">
        {/* Header */}
        <div className="flex items-start justify-between gap-3">
          <div className="min-w-0 space-y-1">
            <div className="flex items-center gap-2">
              <span
                className={`w-2.5 h-2.5 rounded-full shrink-0 ${
                  isCheckpoint ? "bg-emerald-400" : "bg-brand-accent animate-pulse"
                }`}
              />
              <h3 className="text-sm font-bold text-brand-text truncate">
                {batch.phase || t("video.charSwapProgress.runningFallback")}
              </h3>
            </div>
            <p className="text-[11px] text-brand-muted font-mono">
              {t("video.charSwapProgress.segmentFallback", { cur: Math.max(1, batch.current_segment), total: batch.total_segments })}
              {batch.total_steps > 0 && batch.step > 0
                ? ` · ${t("video.charSwapProgress.stepInline", { step: batch.step, total: batch.total_steps })}`
                : ""}
            </p>
          </div>

          <div className="flex items-center gap-2 shrink-0">
            <span className="text-2xl font-black font-mono text-brand-accent">{pct}%</span>
            <button
              type="button"
              onClick={onToggleCollapse}
              className="p-1.5 rounded-lg bg-brand-surface hover:bg-brand-border/60 border border-brand-border text-brand-muted hover:text-brand-text cursor-pointer"
              title={t("video.charSwapProgress.collapseTip")}
            >
              <Minimize2 className="w-3.5 h-3.5" />
            </button>
          </div>
        </div>

        {/* Main progress bar */}
        <div className="h-2.5 rounded-full bg-brand-surface overflow-hidden border border-brand-border/60">
          <div
            className="h-full bg-brand-accent transition-all duration-300"
            style={{ width: `${pct}%` }}
          />
        </div>

        {/* Segment map */}
        {batch.segments.length > 1 && (
          <div className="space-y-1.5">
            <div className="flex items-center justify-between text-[10px] text-brand-muted uppercase tracking-wide font-semibold">
              <span>{t("video.charSwapProgress.segmentsHeader")}</span>
              <span>
                {t("video.charSwapProgress.segmentsDone", { done: doneSegments.length, total: batch.segments.length })}
              </span>
            </div>
            <div className="flex flex-wrap gap-1.5">
              {batch.segments.map((seg) => {
                const isDone = seg.status === "done";
                const isRun = seg.status === "running";
                const isErr = seg.status === "failed";
                return (
                  <button
                    key={seg.index}
                    type="button"
                    disabled={!isDone || !seg.output_path || !onPreviewSegment}
                    onClick={() => isDone && onPreviewSegment?.(seg)}
                    title={
                      isDone
                        ? t("video.charSwapProgress.segDoneTip", { idx: seg.index })
                        : seg.is_scene_cut
                        ? t("video.charSwapProgress.segCutTip")
                        : t("video.charSwapProgress.segTip", { idx: seg.index })
                    }
                    className={`px-2 py-1 rounded-lg text-[11px] font-mono border flex items-center gap-1 transition-colors ${
                      isDone
                        ? "bg-emerald-500/15 border-emerald-500/35 text-emerald-400 hover:bg-emerald-500/25 cursor-pointer"
                        : isRun
                        ? "bg-brand-accent/15 border-brand-accent text-brand-accent"
                        : isErr
                        ? "bg-red-500/15 border-red-500/35 text-red-400"
                        : "bg-brand-surface border-brand-border text-brand-muted"
                    }`}
                  >
                    {isDone ? (
                      <CheckCircle2 className="w-3 h-3" />
                    ) : isRun ? (
                      <Loader2 className="w-3 h-3 animate-spin" />
                    ) : isErr ? (
                      <AlertTriangle className="w-3 h-3" />
                    ) : null}
                    <span>
                      {fmtMmSs(seg.start_sec)}–{fmtMmSs(seg.start_sec + seg.duration_sec)}
                    </span>
                    {seg.is_scene_cut && (
                      <Scissors className="w-2.5 h-2.5 opacity-75" />
                    )}
                  </button>
                );
              })}
            </div>
          </div>
        )}

        {/* Elapsed & Dynamic ETA */}
        <div className="grid grid-cols-2 gap-2">
          <div className="rounded-xl bg-brand-surface border border-brand-border p-2.5">
            <div className="text-[10px] font-bold uppercase tracking-wider text-brand-muted">
              {t("video.charSwapProgress.elapsedLabel")}
            </div>
            <div className="text-base font-mono font-bold text-brand-text mt-0.5">
              {fmtMmSs(batch.elapsed_sec)}
            </div>
          </div>
          <div className="rounded-xl bg-brand-surface border border-brand-border p-2.5">
            <div className="text-[10px] font-bold uppercase tracking-wider text-brand-muted">
              {t("video.charSwapProgress.etaLabel")}
            </div>
            <div className="text-base font-mono font-bold text-brand-accent mt-0.5">
              {batch.eta_sec != null && batch.eta_sec > 0
                ? `~${fmtMmSs(batch.eta_sec)}`
                : t("video.charSwapProgress.etaPending")}
            </div>
          </div>
        </div>

        {/* VRAM safety badge */}
        <div className="flex items-center gap-2 text-[11px] text-emerald-400 bg-emerald-500/10 border border-emerald-500/25 rounded-lg px-3 py-1.5">
          <ShieldCheck className="w-3.5 h-3.5 shrink-0" />
          <span>{t("video.charSwapProgress.vramBadge")}</span>
        </div>

        {/* Smart Gate checkpoint actions OR Safe Stop actions */}
        {isCheckpoint ? (
          <div className="space-y-2 pt-1">
            <div className="text-xs text-brand-text font-medium">
              {t("video.charSwapProgress.checkpointMsg", { total: batch.total_segments })}
            </div>
            <div className="flex flex-wrap gap-2">
              <button
                type="button"
                onClick={onContinueCheckpoint}
                className="flex-1 py-2.5 px-3 rounded-xl bg-brand-accent hover:bg-brand-accent-hover text-black font-bold text-xs flex items-center justify-center gap-1.5 transition-colors cursor-pointer"
              >
                <Play className="w-3.5 h-3.5 fill-current" />
                {t("video.charSwapProgress.continueAll", { count: batch.total_segments - 1 })}
              </button>
              <button
                type="button"
                onClick={onSavePartial}
                className="py-2.5 px-3 rounded-xl bg-brand-surface hover:bg-brand-border/60 border border-brand-border text-brand-text font-semibold text-xs flex items-center gap-1.5 cursor-pointer"
              >
                <Save className="w-3.5 h-3.5 text-brand-accent" />
                {t("video.charSwapProgress.saveFirst")}
              </button>
              <button
                type="button"
                onClick={onCancelAll}
                className="py-2.5 px-3 rounded-xl bg-red-500/10 hover:bg-red-500/20 border border-red-500/35 text-red-400 font-semibold text-xs cursor-pointer"
              >
                {t("video.charSwapProgress.cancel")}
              </button>
            </div>
          </div>
        ) : (
          <div className="flex flex-wrap gap-2 pt-1">
            {doneSegments.length > 0 && (
              <button
                type="button"
                onClick={onSavePartial}
                className="flex-1 py-2 px-3 rounded-xl bg-brand-surface hover:bg-brand-border/60 border border-brand-border text-brand-text font-semibold text-xs flex items-center justify-center gap-1.5 transition-colors cursor-pointer"
              >
                <Save className="w-3.5 h-3.5 text-brand-accent" />
                {t("video.charSwapProgress.stopAndSave", { time: fmtMmSs(doneSec) })}
              </button>
            )}
            <button
              type="button"
              onClick={onCancelAll}
              className={`${
                doneSegments.length > 0 ? "px-4" : "w-full"
              } py-2 rounded-xl bg-red-500/15 hover:bg-red-500/25 border border-red-500/40 text-red-400 font-semibold text-xs flex items-center justify-center gap-1.5 transition-colors cursor-pointer`}
            >
              <Square className="w-3.5 h-3.5 fill-current" />
              {doneSegments.length > 0 ? t("video.charSwapProgress.cancelAll") : t("video.charSwapProgress.stop")}
            </button>
          </div>
        )}
      </div>
    </div>
  );
};
