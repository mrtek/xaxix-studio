import React, { useState } from "react";
import { AlertTriangle, CheckCircle2, Download, RefreshCw, Film } from "lucide-react";
import { DirectorModuleStatus, DirectorInstallProgress } from "../../types/director";
import { installDirectorModule, onDirectorInstallProgress } from "../../utils/tauri";
import { useI18n } from "../../i18n";

interface DirectorModuleBannerProps {
  status: DirectorModuleStatus;
  workspacePath: string;
  onRefresh: () => void;
  onAddLog?: (msg: string, type?: "info" | "error" | "warning") => void;
}

export const DirectorModuleBanner: React.FC<DirectorModuleBannerProps> = ({
  status,
  workspacePath,
  onRefresh,
  onAddLog,
}) => {
  const { t } = useI18n();
  const [isInstalling, setIsInstalling] = useState(false);
  const [installProgress, setInstallProgress] = useState<DirectorInstallProgress | null>(null);

  const handleInstall = async () => {
    setIsInstalling(true);
    setInstallProgress({ stage: "checking", progress: 5, message: t("director.moduleBanner.starting") });
    onAddLog?.(t("director.moduleBanner.logStart"), "info");

    let unlisten: (() => void) | undefined;
    try {
      unlisten = await onDirectorInstallProgress((p) => {
        setInstallProgress(p);
        if (p.message) {
          onAddLog?.(t("director.moduleBanner.logProgress", { msg: p.message }), "info");
        }
      });

      await installDirectorModule(workspacePath);
      onAddLog?.(t("director.moduleBanner.logDone"), "info");
      onRefresh();
    } catch (e: any) {
      onAddLog?.(t("director.moduleBanner.logErr", { err: String(e) }), "error");
    } finally {
      unlisten?.();
      setIsInstalling(false);
    }
  };

  return (
    <div className="bg-brand-card border border-brand-accent/40 rounded-xl p-5 shadow-lg mb-4">
      <div className="flex items-start justify-between gap-4">
        <div className="flex items-start space-x-3.5">
          <div className="p-2.5 bg-brand-accent/10 border border-brand-accent/30 rounded-lg text-brand-accent shrink-0 mt-0.5">
            <Film className="w-6 h-6" />
          </div>
          <div>
            <h3 className="text-sm font-bold text-brand-text flex items-center gap-2">
              <span>{t("director.moduleBanner.title")}</span>
              <span className="px-2 py-0.5 rounded bg-brand-accent/20 border border-brand-accent/40 text-[10px] font-extrabold text-brand-accent uppercase">
                {t("director.moduleBanner.badge")}
              </span>
            </h3>
            <p className="text-xs text-brand-muted mt-1 leading-relaxed max-w-2xl">
              {t("director.moduleBanner.descPrefix")}{" "}
              <strong className="text-brand-text">{t("director.moduleBanner.descMod")}</strong>{" "}
              {t("director.moduleBanner.descAnd")}{" "}
              <strong className="text-brand-text">FFmpeg Portable</strong>.{" "}
              {t("director.moduleBanner.descSuffix")}
            </p>

            <div className="flex items-center gap-4 mt-3 text-xs">
              <div className="flex items-center space-x-1.5">
                <span className="text-brand-muted">{t("director.moduleBanner.labelMod")}</span>
                {status.easy_media_installed ? (
                  <span className="flex items-center text-emerald-500 font-semibold gap-1">
                    <CheckCircle2 className="w-3.5 h-3.5" /> {t("director.moduleBanner.installed")}
                  </span>
                ) : (
                  <span className="flex items-center text-amber-500 font-semibold gap-1">
                    <AlertTriangle className="w-3.5 h-3.5" /> {t("director.moduleBanner.missing")}
                  </span>
                )}
              </div>

              <div className="flex items-center space-x-1.5">
                <span className="text-brand-muted">FFmpeg Portable:</span>
                {status.ffmpeg_installed ? (
                  <span className="flex items-center text-emerald-500 font-semibold gap-1">
                    <CheckCircle2 className="w-3.5 h-3.5" /> {t("director.moduleBanner.installed")}
                  </span>
                ) : (
                  <span className="flex items-center text-amber-500 font-semibold gap-1">
                    <AlertTriangle className="w-3.5 h-3.5" /> {t("director.moduleBanner.missing")}
                  </span>
                )}
              </div>
            </div>
          </div>
        </div>

        <button
          onClick={handleInstall}
          disabled={isInstalling}
          className="flex items-center space-x-2 px-5 py-2.5 bg-brand-accent hover:bg-brand-accent-hover active:bg-brand-accent-active disabled:opacity-50 text-on-accent font-extrabold text-xs rounded-lg transition-all shadow-md shrink-0 cursor-pointer"
        >
          {isInstalling ? (
            <>
              <RefreshCw className="w-4 h-4 animate-spin" />
              <span>{t("director.moduleBanner.installing")}</span>
            </>
          ) : (
            <>
              <Download className="w-4 h-4" />
              <span>{t("director.moduleBanner.installBtn")}</span>
            </>
          )}
        </button>
      </div>

      {isInstalling && installProgress && (
        <div className="mt-4 pt-3 border-t border-brand-border/60">
          <div className="flex justify-between items-center text-xs mb-1.5 font-medium">
            <span className="text-brand-accent font-semibold flex items-center gap-1.5">
              <RefreshCw className="w-3 h-3 animate-spin text-brand-accent" />
              {installProgress.message}
            </span>
            <span className="font-mono text-brand-text font-bold">
              {Math.round(installProgress.progress)}%
            </span>
          </div>
          <div className="w-full bg-brand-black rounded-full h-2 overflow-hidden border border-brand-border">
            <div
              className="bg-brand-accent h-2 rounded-full transition-all duration-300"
              style={{ width: `${Math.min(100, Math.max(0, installProgress.progress))}%` }}
            />
          </div>
        </div>
      )}
    </div>
  );
};
