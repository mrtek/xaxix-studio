import React, { useEffect, useState } from "react";
import { X, Download, ExternalLink, AlertTriangle, RefreshCw, ArrowRight, ShieldCheck } from "lucide-react";
import { useI18n } from "../i18n";
import {
  UpdateCheckResult,
  UpdateDownloadProgress,
  downloadAndInstallUpdate,
  onUpdateDownloadProgress,
  openExternalUrl,
} from "../utils/tauri";

interface UpdateModalProps {
  isOpen: boolean;
  onClose: () => void;
  updateInfo: UpdateCheckResult | null;
  isGenerationBusy: boolean;
  onSkipVersion: (tag: string) => void;
}

function formatBytesMb(bytes: number | null | undefined): string {
  if (!bytes || bytes <= 0) return "";
  return `${(bytes / (1024 * 1024)).toFixed(1)} MB`;
}

export const UpdateModal: React.FC<UpdateModalProps> = ({
  isOpen,
  onClose,
  updateInfo,
  isGenerationBusy,
  onSkipVersion,
}) => {
  const { t } = useI18n();
  const [isInstalling, setIsInstalling] = useState(false);
  const [progress, setProgress] = useState<UpdateDownloadProgress | null>(null);
  const [error, setError] = useState<string | null>(null);
  const [confirmBusy, setConfirmBusy] = useState(false);

  useEffect(() => {
    if (!isOpen) {
      setConfirmBusy(false);
      setError(null);
      return;
    }
    let cancelled = false;
    let unlisten: (() => void) | undefined;
    onUpdateDownloadProgress((p) => {
      if (!cancelled) setProgress(p);
    })
      .then((fn) => {
        if (cancelled) fn();
        else unlisten = fn;
      })
      .catch(() => {});
    return () => {
      cancelled = true;
      unlisten?.();
    };
  }, [isOpen]);

  useEffect(() => {
    if (!isOpen) return;
    const onKeyDown = (e: KeyboardEvent) => {
      if (e.key === "Escape" && !isInstalling) onClose();
    };
    window.addEventListener("keydown", onKeyDown);
    return () => window.removeEventListener("keydown", onKeyDown);
  }, [isOpen, isInstalling, onClose]);

  if (!isOpen || !updateInfo) return null;

  const canInstall = Boolean(updateInfo.installer_url && updateInfo.installer_name);
  const pct =
    progress && progress.total_bytes > 0
      ? Math.min(100, Math.round((progress.downloaded_bytes / progress.total_bytes) * 100))
      : 0;

  const startInstall = async () => {
    if (!updateInfo.installer_url || !updateInfo.installer_name) return;
    setConfirmBusy(false);
    setError(null);
    setIsInstalling(true);
    setProgress({ downloaded_bytes: 0, total_bytes: updateInfo.installer_size || 0, stage: "downloading" });
    try {
      await downloadAndInstallUpdate(
        updateInfo.installer_url,
        updateInfo.installer_name,
        updateInfo.checksums_url
      );
    } catch (e: unknown) {
      setError(typeof e === "string" ? e : e instanceof Error ? e.message : String(e));
      setIsInstalling(false);
      setProgress(null);
    }
  };

  const handleInstallClick = () => {
    if (!canInstall || isInstalling) return;
    if (isGenerationBusy) {
      setConfirmBusy(true);
      return;
    }
    void startInstall();
  };

  const stageLabel =
    progress?.stage === "verifying"
      ? t("modals.update.stageVerifying")
      : progress?.stage === "launching"
      ? t("modals.update.stageLaunching")
      : t("modals.update.stageDownloading");

  return (
    <div
      className="fixed inset-0 z-50 flex items-center justify-center bg-black/75 backdrop-blur-sm p-4"
      onClick={() => {
        if (!isInstalling) onClose();
      }}
      role="dialog"
      aria-modal="true"
      aria-label={t("modals.update.title")}
    >
      <div
        className="w-full max-w-lg bg-brand-card border border-brand-border rounded-2xl shadow-2xl overflow-hidden flex flex-col max-h-[85vh]"
        onClick={(e) => e.stopPropagation()}
      >
        {/* Header */}
        <div className="flex items-start justify-between gap-3 px-5 py-4 border-b border-brand-border bg-brand-black/40">
          <div className="space-y-1 min-w-0">
            <h2 className="text-base font-extrabold text-white flex items-center gap-2">
              <Download className="w-4 h-4 text-brand-accent shrink-0" />
              <span>{t("modals.update.title")}</span>
              {updateInfo.is_prerelease && (
                <span className="px-1.5 py-0.5 rounded text-[10px] font-bold bg-amber-500/20 text-amber-300 border border-amber-500/40">
                  {t("modals.update.prereleaseBadge")}
                </span>
              )}
            </h2>
            <div className="flex flex-wrap items-center gap-1.5 text-xs font-mono">
              <span className="text-brand-muted">v{updateInfo.current_version}</span>
              <ArrowRight className="w-3.5 h-3.5 text-brand-muted" />
              <span className="text-brand-accent font-bold">v{updateInfo.latest_version}</span>
              {updateInfo.installer_size ? (
                <span className="text-brand-muted">· {formatBytesMb(updateInfo.installer_size)}</span>
              ) : null}
            </div>
          </div>
          <button
            type="button"
            disabled={isInstalling}
            onClick={onClose}
            aria-label={t("modals.update.later")}
            className="p-1.5 rounded-lg text-brand-muted hover:text-white hover:bg-brand-input transition-colors cursor-pointer disabled:opacity-40"
          >
            <X className="w-4 h-4" />
          </button>
        </div>

        {/* Body */}
        <div className="p-5 space-y-4 overflow-y-auto flex-1">
          <div className="space-y-1.5">
            <div className="text-[11px] font-bold uppercase tracking-wider text-brand-muted">
              {t("modals.update.releaseNotes")}
            </div>
            <div className="rounded-xl bg-brand-black/60 border border-brand-border p-3.5 max-h-56 overflow-y-auto text-xs text-brand-text whitespace-pre-wrap leading-relaxed font-sans">
              {updateInfo.release_notes.trim() || t("modals.update.noNotes")}
            </div>
          </div>

          {updateInfo.checksums_url && (
            <div className="flex items-center gap-1.5 text-[11px] text-emerald-400">
              <ShieldCheck className="w-3.5 h-3.5 shrink-0" />
              <span>{t("modals.update.sha256Note")}</span>
            </div>
          )}

          {confirmBusy && (
            <div className="rounded-xl bg-amber-500/10 border border-amber-500/40 p-3 space-y-2">
              <div className="flex items-start gap-2 text-xs text-amber-200">
                <AlertTriangle className="w-4 h-4 text-amber-400 shrink-0 mt-0.5" />
                <span>{t("modals.update.busyWarning")}</span>
              </div>
              <div className="flex items-center gap-2 justify-end">
                <button
                  type="button"
                  onClick={() => setConfirmBusy(false)}
                  className="px-3 py-1 rounded-lg bg-brand-input hover:bg-brand-border border border-brand-border text-xs font-semibold text-white cursor-pointer"
                >
                  {t("modals.update.cancel")}
                </button>
                <button
                  type="button"
                  onClick={() => void startInstall()}
                  className="px-3 py-1 rounded-lg bg-amber-500 hover:bg-amber-400 text-black text-xs font-bold cursor-pointer"
                >
                  {t("modals.update.confirmBusyInstall")}
                </button>
              </div>
            </div>
          )}

          {isInstalling && progress && (
            <div className="space-y-1.5">
              <div className="flex items-center justify-between text-xs">
                <span className="font-semibold text-brand-accent flex items-center gap-1.5">
                  <RefreshCw className="w-3.5 h-3.5 animate-spin" />
                  <span>{stageLabel}</span>
                </span>
                <span className="font-mono text-brand-text">
                  {progress.total_bytes > 0
                    ? `${pct}% (${formatBytesMb(progress.downloaded_bytes)} / ${formatBytesMb(progress.total_bytes)})`
                    : formatBytesMb(progress.downloaded_bytes)}
                </span>
              </div>
              <div className="w-full h-2 rounded-full bg-brand-black border border-brand-border overflow-hidden">
                <div
                  className="h-full bg-brand-accent transition-all duration-200"
                  style={{ width: `${progress.stage === "downloading" ? pct : 100}%` }}
                />
              </div>
            </div>
          )}

          {error && (
            <div className="rounded-xl bg-rose-500/10 border border-rose-500/40 p-3 text-xs text-rose-300 break-words">
              {error}
            </div>
          )}
        </div>

        {/* Footer */}
        <div className="px-5 py-3.5 border-t border-brand-border bg-brand-black/40 flex flex-wrap items-center justify-between gap-2">
          <div className="flex items-center gap-2">
            <button
              type="button"
              disabled={isInstalling}
              onClick={() => {
                onSkipVersion(updateInfo.tag_name);
                onClose();
              }}
              className="px-2.5 py-1.5 rounded-lg text-[11px] font-semibold text-brand-muted hover:text-white hover:bg-brand-input transition-colors cursor-pointer disabled:opacity-40"
            >
              {t("modals.update.skipVersion")}
            </button>
            <button
              type="button"
              onClick={() => void openExternalUrl(updateInfo.html_url)}
              className="inline-flex items-center gap-1 px-2.5 py-1.5 rounded-lg text-[11px] font-semibold text-brand-muted hover:text-white hover:bg-brand-input transition-colors cursor-pointer"
            >
              <ExternalLink className="w-3.5 h-3.5" />
              <span>{t("modals.update.openGithub")}</span>
            </button>
          </div>
          <div className="flex items-center gap-2">
            <button
              type="button"
              disabled={isInstalling}
              onClick={onClose}
              className="px-3 py-1.5 rounded-lg bg-brand-input hover:bg-brand-border border border-brand-border text-xs font-semibold text-white cursor-pointer disabled:opacity-40"
            >
              {t("modals.update.later")}
            </button>
            <button
              type="button"
              disabled={!canInstall || isInstalling}
              onClick={handleInstallClick}
              className="inline-flex items-center gap-1.5 px-4 py-1.5 rounded-lg bg-brand-accent hover:bg-brand-accent-hover text-black text-xs font-extrabold cursor-pointer disabled:opacity-50"
            >
              <Download className="w-3.5 h-3.5" />
              <span>{t("modals.update.downloadInstall")}</span>
            </button>
          </div>
        </div>
      </div>
    </div>
  );
};
