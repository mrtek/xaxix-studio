import React, { useEffect } from "react";
import {
  ArrowUpToLine,
  CheckCircle2,
  FolderOpen,
  ListOrdered,
  Loader2,
  Pause,
  Play,
  Trash2,
  X,
  AlertTriangle,
} from "lucide-react";
import type { PersistentQueueJob } from "../../utils/tauri";
import { useI18n } from "../../i18n";

interface JobQueueDrawerProps {
  isOpen: boolean;
  onClose: () => void;
  jobs: PersistentQueueJob[];
  isRunnerActive: boolean;
  recoveredCount: number;
  onToggleRunner: () => void;
  onPromoteJob: (jobId: string) => void;
  onRemoveJob: (jobId: string) => void;
  onClearFinished: () => void;
  onOpenInExplorer?: (path: string) => void;
}

const STATUS_STYLE: Record<PersistentQueueJob["status"], string> = {
  running: "bg-brand-accent/20 text-brand-accent border-brand-accent/60",
  queued: "bg-brand-input text-white border-brand-border",
  completed: "bg-emerald-500/15 text-emerald-300 border-emerald-500/40",
  failed: "bg-rose-500/15 text-rose-300 border-rose-500/40",
  cancelled: "bg-zinc-500/15 text-zinc-300 border-zinc-500/40",
};

export const JobQueueDrawer: React.FC<JobQueueDrawerProps> = ({
  isOpen,
  onClose,
  jobs,
  isRunnerActive,
  recoveredCount,
  onToggleRunner,
  onPromoteJob,
  onRemoveJob,
  onClearFinished,
  onOpenInExplorer,
}) => {
  const { t } = useI18n();
  useEffect(() => {
    if (!isOpen) return;
    const onKeyDown = (e: KeyboardEvent) => {
      if (e.key === "Escape") {
        onClose();
      }
    };
    window.addEventListener("keydown", onKeyDown);
    return () => window.removeEventListener("keydown", onKeyDown);
  }, [isOpen, onClose]);

  if (!isOpen) return null;

  const queuedCount = jobs.filter((j) => j.status === "queued").length;
  const finishedCount = jobs.filter(
    (j) => j.status === "completed" || j.status === "failed" || j.status === "cancelled"
  ).length;

  const statusLabel = (status: PersistentQueueJob["status"]) => {
    switch (status) {
      case "running":
        return t("shell.queue.statusRunning");
      case "completed":
        return t("shell.queue.statusCompleted");
      case "failed":
        return t("shell.queue.statusFailed");
      case "cancelled":
        return t("shell.queue.statusCancelled");
      case "queued":
      default:
        return t("shell.queue.statusQueued");
    }
  };

  return (
    <div
      role="dialog"
      aria-modal="true"
      aria-label={t("shell.queue.ariaLabel")}
      className="fixed inset-0 z-50 flex justify-end bg-black/60 backdrop-blur-[2px]"
      onClick={onClose}
    >
      <div
        className="w-full max-w-md h-full bg-brand-card border-l border-brand-border shadow-2xl flex flex-col"
        onClick={(e) => e.stopPropagation()}
      >
        {/* Header */}
        <div className="flex items-center justify-between gap-2 px-4 py-3 border-b border-brand-border bg-brand-black/70 shrink-0">
          <div className="flex items-center gap-2 min-w-0">
            <ListOrdered className="w-5 h-5 text-brand-accent shrink-0" />
            <div className="min-w-0">
              <h2 className="text-sm font-extrabold text-white truncate">
                {t("shell.queue.title", { count: queuedCount })}
              </h2>
              <p className="text-[10px] text-brand-muted">
                {t("shell.queue.subtitle")}
              </p>
            </div>
          </div>
          <button
            type="button"
            onClick={onClose}
            aria-label={t("common.close")}
            title={t("common.close")}
            className="p-1.5 rounded-lg text-brand-muted hover:text-white hover:bg-brand-input cursor-pointer"
          >
            <X className="w-4 h-4" />
          </button>
        </div>

        {/* Recovery banner */}
        {recoveredCount > 0 && (
          <div className="mx-3 mt-3 px-3 py-2 rounded-xl bg-amber-500/15 border border-amber-500/40 text-xs text-amber-200 flex items-start gap-2 shrink-0">
            <AlertTriangle className="w-4 h-4 text-amber-400 shrink-0 mt-0.5" />
            <span>
              {t("shell.queue.recoveredPrefix")} <strong>{recoveredCount}</strong>{" "}
              {t("shell.queue.recoveredSuffix")}
            </span>
          </div>
        )}

        {/* Controls */}
        <div className="flex items-center justify-between gap-2 px-3 py-2.5 border-b border-brand-border shrink-0">
          <button
            type="button"
            onClick={onToggleRunner}
            disabled={!isRunnerActive && queuedCount === 0}
            className={`px-3 py-1.5 rounded-lg text-xs font-extrabold flex items-center gap-1.5 cursor-pointer disabled:opacity-45 ${
              isRunnerActive
                ? "bg-amber-500 hover:bg-amber-400 text-black"
                : "bg-brand-accent hover:bg-brand-accent-hover text-black"
            }`}
          >
            {isRunnerActive ? (
              <>
                <Pause className="w-3.5 h-3.5" />
                <span>{t("shell.queue.pause")}</span>
              </>
            ) : (
              <>
                <Play className="w-3.5 h-3.5" />
                <span>{t("shell.queue.start")}</span>
              </>
            )}
          </button>

          <button
            type="button"
            onClick={onClearFinished}
            disabled={finishedCount === 0}
            className="px-2.5 py-1.5 rounded-lg bg-brand-input hover:bg-brand-border border border-brand-border text-xs font-semibold text-brand-muted hover:text-white disabled:opacity-40 cursor-pointer flex items-center gap-1"
          >
            <Trash2 className="w-3.5 h-3.5" />
            <span>{t("shell.queue.clearFinished")}</span>
          </button>
        </div>

        {/* Job List */}
        <div className="flex-1 min-h-0 overflow-y-auto p-3 space-y-2">
          {jobs.length === 0 ? (
            <div className="h-48 flex flex-col items-center justify-center text-brand-muted text-xs gap-2 border border-dashed border-brand-border rounded-xl text-center px-4">
              <ListOrdered className="w-7 h-7 opacity-40" />
              <span>{t("shell.queue.empty")}</span>
            </div>
          ) : (
            jobs.map((job) => {
              const cls = STATUS_STYLE[job.status] || STATUS_STYLE.queued;
              return (
                <div
                  key={job.id}
                  className="p-2.5 rounded-xl border border-brand-border bg-brand-black/60 space-y-1.5"
                >
                  <div className="flex items-start justify-between gap-2">
                    <div className="min-w-0 flex-1">
                      <div className="flex flex-wrap items-center gap-1.5 mb-1">
                        <span
                          className={`text-[10px] font-bold px-1.5 py-0.5 rounded border inline-flex items-center gap-1 ${cls}`}
                        >
                          {job.status === "running" && (
                            <Loader2 className="w-2.5 h-2.5 animate-spin" />
                          )}
                          {job.status === "completed" && (
                            <CheckCircle2 className="w-2.5 h-2.5" />
                          )}
                          {statusLabel(job.status)}
                        </span>
                        <span className="text-[10px] font-mono text-brand-muted uppercase">
                          {job.kind === "video" ? t("shell.queue.kindVideo") : t("shell.queue.kindPhoto")}
                        </span>
                        {job.priority > 0 && job.status === "queued" && (
                          <span className="text-[10px] font-bold px-1.5 py-0.5 rounded bg-brand-accent/15 text-brand-accent border border-brand-accent/50">
                            {t("shell.queue.priority")}
                          </span>
                        )}
                      </div>
                      <p className="text-xs font-semibold text-white truncate" title={job.title}>
                        {job.title}
                      </p>
                      {job.error && (
                        <p className="text-[10px] text-rose-400 mt-0.5 break-words">
                          {job.error}
                        </p>
                      )}
                    </div>
                  </div>

                  <div className="flex items-center justify-end gap-1.5">
                    {job.status === "queued" && (
                      <>
                        <button
                          type="button"
                          onClick={() => onPromoteJob(job.id)}
                          title={t("shell.queue.promoteTooltip")}
                          className="px-2 py-1 rounded bg-brand-accent/15 hover:bg-brand-accent/25 border border-brand-accent/50 text-brand-accent text-[10px] font-bold flex items-center gap-1 cursor-pointer"
                        >
                          <ArrowUpToLine className="w-3 h-3" />
                          <span>{t("shell.queue.promote")}</span>
                        </button>
                        <button
                          type="button"
                          onClick={() => onRemoveJob(job.id)}
                          title={t("shell.queue.removeTooltip")}
                          className="p-1 rounded bg-brand-input hover:bg-rose-500/20 border border-brand-border text-brand-muted hover:text-rose-300 cursor-pointer"
                        >
                          <Trash2 className="w-3 h-3" />
                        </button>
                      </>
                    )}
                    {job.status === "completed" && job.output_path && onOpenInExplorer && (
                      <button
                        type="button"
                        onClick={() => onOpenInExplorer(job.output_path!)}
                        className="px-2 py-1 rounded bg-brand-input hover:bg-brand-border border border-brand-border text-brand-accent text-[10px] font-bold flex items-center gap-1 cursor-pointer"
                      >
                        <FolderOpen className="w-3 h-3" />
                        <span>{t("shell.queue.open")}</span>
                      </button>
                    )}
                  </div>
                </div>
              );
            })
          )}
        </div>
      </div>
    </div>
  );
};
