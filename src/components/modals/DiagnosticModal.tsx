import React, { useState, useEffect, useCallback } from "react";
import {
  X,
  Copy,
  Check,
  FolderOpen,
  Save,
  AlertTriangle,
  Cpu,
  HardDrive,
  RefreshCw,
  FileText,
  Activity,
  Terminal,
} from "lucide-react";
import {
  DiagnosticReport,
  generateDiagnosticReport,
  openLogsFolder,
  saveDiagnosticReportFile,
} from "../../utils/tauri";
import { useI18n } from "../../i18n";

export interface DiagnosticModalProps {
  isOpen: boolean;
  onClose: () => void;
  customError?: string;
  workspacePath?: string;
}

export const DiagnosticModal: React.FC<DiagnosticModalProps> = ({
  isOpen,
  onClose,
  customError,
  workspacePath,
}) => {
  const { t } = useI18n();
  const [report, setReport] = useState<DiagnosticReport | null>(null);
  const [isLoading, setIsLoading] = useState(false);
  const [copied, setCopied] = useState(false);
  const [saveSuccessMsg, setSaveSuccessMsg] = useState<string | null>(null);
  const [activeTab, setActiveTab] = useState<"preview" | "raw">("preview");

  const loadReport = useCallback(async () => {
    setIsLoading(true);
    setSaveSuccessMsg(null);
    try {
      const rep = await generateDiagnosticReport(customError, workspacePath);
      setReport(rep);
    } catch (err) {
      console.error("Failed to generate diagnostic report:", err);
    } finally {
      setIsLoading(false);
    }
  }, [customError, workspacePath]);

  useEffect(() => {
    if (isOpen) {
      loadReport();
      setCopied(false);
    } else {
      setReport(null);
    }
  }, [isOpen, loadReport]);

  // Escape key handler
  useEffect(() => {
    const handleKeyDown = (e: KeyboardEvent) => {
      if (e.key === "Escape" && isOpen) {
        onClose();
      }
    };
    window.addEventListener("keydown", handleKeyDown);
    return () => window.removeEventListener("keydown", handleKeyDown);
  }, [isOpen, onClose]);

  const handleCopy = async () => {
    if (!report) return;
    try {
      await navigator.clipboard.writeText(report.report_markdown);
      setCopied(true);
      setTimeout(() => setCopied(false), 3000);
    } catch (err) {
      console.error("Clipboard copy failed:", err);
    }
  };

  const handleOpenFolder = async () => {
    try {
      await openLogsFolder(workspacePath);
    } catch (err) {
      console.error("Open logs folder failed:", err);
    }
  };

  const handleSaveFile = async () => {
    if (!report) return;
    try {
      const savedPath = await saveDiagnosticReportFile(report.report_markdown);
      setSaveSuccessMsg(t("shell.diagnostic.savedPrefix", { path: savedPath }));
      setTimeout(() => setSaveSuccessMsg(null), 4000);
    } catch (err) {
      console.error("Save report file failed:", err);
    }
  };

  if (!isOpen) return null;

  return (
    <div
      role="dialog"
      aria-modal="true"
      aria-label={t("shell.diagnostic.ariaLabel")}
      onClick={onClose}
      className="fixed inset-0 z-[60] flex items-center justify-center p-4 bg-black/80 backdrop-blur-sm animate-fade-in"
    >
      <div
        className="relative w-full max-w-4xl bg-brand-bg border border-brand-border rounded-xl shadow-2xl flex flex-col max-h-[90vh] overflow-hidden"
        onClick={(e) => e.stopPropagation()}
      >
        {/* Header */}
        <div className="flex items-center justify-between px-6 py-4 border-b border-brand-border bg-brand-surface/70 shrink-0">
          <div className="flex items-center space-x-3">
            <div className="p-2 rounded-lg bg-brand-accent/15 text-brand-accent border border-brand-accent/30">
              <FileText className="w-5 h-5" />
            </div>
            <div>
              <h3 className="text-base font-bold text-white flex items-center gap-2">
                {t("shell.diagnostic.title")}
                <span className="text-[11px] font-normal px-2 py-0.5 rounded bg-brand-input border border-brand-border text-brand-muted">
                  1-Click Report
                </span>
              </h3>
              <p className="text-xs text-brand-muted">
                {t("shell.diagnostic.subtitle")}
              </p>
            </div>
          </div>
          <div className="flex items-center space-x-2">
            <button
              onClick={loadReport}
              disabled={isLoading}
              title={t("shell.diagnostic.refreshTooltip")}
              className="p-1.5 rounded-lg text-brand-muted hover:text-white hover:bg-brand-card transition-colors disabled:opacity-50"
            >
              <RefreshCw className={`w-4 h-4 ${isLoading ? "animate-spin text-brand-accent" : ""}`} />
            </button>
            <button
              onClick={onClose}
              aria-label={t("common.close")}
              title={t("common.close")}
              className="p-1.5 rounded-lg text-brand-muted hover:text-white hover:bg-brand-card transition-colors"
            >
              <X className="w-5 h-5" />
            </button>
          </div>
        </div>

        {/* Tab Controls & File info bar */}
        <div className="flex items-center justify-between px-6 py-2 border-b border-brand-border/60 bg-brand-surface/40 text-xs shrink-0">
          <div className="flex items-center space-x-2">
            <button
              onClick={() => setActiveTab("preview")}
              className={`px-3 py-1 rounded font-medium transition-colors ${
                activeTab === "preview"
                  ? "bg-brand-accent text-black font-bold"
                  : "text-brand-muted hover:text-white hover:bg-brand-card"
              }`}
            >
              {t("shell.diagnostic.tabPreview")}
            </button>
            <button
              onClick={() => setActiveTab("raw")}
              className={`px-3 py-1 rounded font-medium transition-colors ${
                activeTab === "raw"
                  ? "bg-brand-accent text-black font-bold"
                  : "text-brand-muted hover:text-white hover:bg-brand-card"
              }`}
            >
              {t("shell.diagnostic.tabRaw")}
            </button>
          </div>

          {report?.report_file_path && (
            <div className="hidden sm:flex items-center text-[11px] text-brand-muted truncate max-w-md">
              <span className="shrink-0 mr-1.5">{t("shell.diagnostic.fileOnDisk")}</span>
              <code className="text-brand-accent truncate">{report.report_file_path}</code>
            </div>
          )}
        </div>

        {/* Body */}
        <div className="flex-1 overflow-y-auto p-6 space-y-4">
          {isLoading ? (
            <div className="flex flex-col items-center justify-center py-16 space-y-3 text-brand-muted">
              <RefreshCw className="w-8 h-8 animate-spin text-brand-accent" />
              <p className="text-sm font-medium">{t("shell.diagnostic.loading")}</p>
            </div>
          ) : report ? (
            <>
              {/* Error banner if present */}
              {customError && (
                <div className="p-4 rounded-lg bg-rose-500/10 border border-rose-500/30 text-xs space-y-1">
                  <div className="flex items-center space-x-2 text-rose-400 font-bold">
                    <AlertTriangle className="w-4 h-4 shrink-0" />
                    <span>{t("shell.diagnostic.errorTitle")}</span>
                  </div>
                  <pre className="font-mono text-[11px] text-rose-300 whitespace-pre-wrap break-all bg-black/40 p-2.5 rounded border border-rose-500/20">
                    {customError}
                  </pre>
                  {(customError.includes("401") ||
                    customError.toLowerCase().includes("civitai") ||
                    customError.toLowerCase().includes("unauthorized")) && (
                    <p className="text-brand-muted pt-1">
                      <strong className="text-white">{t("shell.diagnostic.civitaiTipPrefix")}</strong>{" "}
                      {t("shell.diagnostic.civitaiTipBody")}
                    </p>
                  )}
                </div>
              )}

              {activeTab === "raw" ? (
                <div className="relative">
                  <textarea
                    readOnly
                    value={report.report_markdown}
                    rows={18}
                    className="w-full p-4 font-mono text-xs bg-black/70 border border-brand-border rounded-lg text-emerald-400 focus:outline-none focus:border-brand-accent selection:bg-brand-accent selection:text-black resize-y"
                    onClick={(e) => (e.target as HTMLTextAreaElement).select()}
                  />
                  <div className="text-[11px] text-brand-muted text-right mt-1">
                    {t("shell.diagnostic.selectAllHint")}
                  </div>
                </div>
              ) : (
                <div className="space-y-4 text-xs leading-relaxed text-gray-200">
                  {/* Quick Cards Grid */}
                  <div className="grid grid-cols-2 sm:grid-cols-4 gap-3">
                    <div className="p-3 bg-brand-surface rounded-lg border border-brand-border">
                      <div className="text-[10px] text-brand-muted flex items-center gap-1.5 uppercase font-bold tracking-wider">
                        <Cpu className="w-3.5 h-3.5 text-brand-accent" />
                        {t("shell.diagnostic.cardVersion")}
                      </div>
                      <div className="text-sm font-bold text-white mt-1">
                        v{report.app_version}
                      </div>
                    </div>

                    <div className="p-3 bg-brand-surface rounded-lg border border-brand-border">
                      <div className="text-[10px] text-brand-muted flex items-center gap-1.5 uppercase font-bold tracking-wider">
                        <Activity className="w-3.5 h-3.5 text-emerald-400" />
                        ComfyUI (8188)
                      </div>
                      <div className="text-sm font-bold text-white mt-1">
                        {report.report_markdown.includes("ComfyUI API (порт 8188):** 🟢") || // i18n-ignore
                        report.report_markdown.includes("ComfyUI API (порт 8188): 🟢") || // i18n-ignore
                        report.report_markdown.includes("ComfyUI API (port 8188):** 🟢") ||
                        report.report_markdown.includes("ComfyUI API (port 8188): 🟢")
                          ? t("shell.diagnostic.statusActive")
                          : t("shell.diagnostic.statusStopped")}
                      </div>
                    </div>

                    <div className="p-3 bg-brand-surface rounded-lg border border-brand-border">
                      <div className="text-[10px] text-brand-muted flex items-center gap-1.5 uppercase font-bold tracking-wider">
                        <Terminal className="w-3.5 h-3.5 text-indigo-400" />
                        llama.cpp (8189)
                      </div>
                      <div className="text-sm font-bold text-white mt-1">
                        {report.report_markdown.includes("llama.cpp сервер (порт 8189):** 🟢") || // i18n-ignore
                        report.report_markdown.includes("llama.cpp сервер (порт 8189): 🟢") || // i18n-ignore
                        report.report_markdown.includes("llama.cpp server (port 8189):** 🟢") ||
                        report.report_markdown.includes("llama.cpp server (port 8189): 🟢")
                          ? t("shell.diagnostic.statusActive")
                          : t("shell.diagnostic.statusStopped")}
                      </div>
                    </div>

                    <div className="p-3 bg-brand-surface rounded-lg border border-brand-border">
                      <div className="text-[10px] text-brand-muted flex items-center gap-1.5 uppercase font-bold tracking-wider">
                        <HardDrive className="w-3.5 h-3.5 text-amber-400" />
                        {t("shell.diagnostic.cardLogsFolder")}
                      </div>
                      <div className="text-xs font-semibold text-white mt-1 truncate" title={report.logs_folder_path || ""}>
                        {report.logs_folder_path ? t("shell.diagnostic.logsAvailable") : t("shell.diagnostic.logsPending")}
                      </div>
                    </div>
                  </div>

                  {/* Rendered Markdown representation */}
                  <div className="p-4 bg-brand-card/70 border border-brand-border rounded-lg space-y-3 font-mono text-[11px] text-gray-300 whitespace-pre-wrap select-text max-h-[360px] overflow-y-auto">
                    {report.report_markdown}
                  </div>
                </div>
              )}
            </>
          ) : (
            <div className="text-center py-12 text-rose-400 text-sm">
              {t("shell.diagnostic.loadFailed")}
            </div>
          )}
        </div>

        {/* Footer */}
        <div className="flex flex-col sm:flex-row items-center justify-between gap-3 px-6 py-4 border-t border-brand-border bg-brand-surface/80 shrink-0">
          <div className="text-xs text-brand-muted">
            {saveSuccessMsg ? (
              <span className="text-emerald-400 font-medium animate-fade-in flex items-center gap-1.5">
                <Check className="w-3.5 h-3.5" />
                {saveSuccessMsg}
              </span>
            ) : (
              <span>{t("shell.diagnostic.footerHint")}</span>
            )}
          </div>

          <div className="flex items-center space-x-2.5 w-full sm:w-auto justify-end">
            <button
              onClick={handleOpenFolder}
              className="px-3 py-2 bg-brand-input hover:bg-brand-card text-gray-200 hover:text-white rounded-lg border border-brand-border text-xs font-semibold transition-colors flex items-center space-x-1.5"
            >
              <FolderOpen className="w-3.5 h-3.5" />
              <span>{t("shell.diagnostic.logsFolderBtn")}</span>
            </button>

            <button
              onClick={handleSaveFile}
              disabled={!report}
              className="px-3 py-2 bg-brand-input hover:bg-brand-card text-gray-200 hover:text-white rounded-lg border border-brand-border text-xs font-semibold transition-colors flex items-center space-x-1.5 disabled:opacity-50"
            >
              <Save className="w-3.5 h-3.5" />
              <span>{t("shell.diagnostic.saveFileBtn")}</span>
            </button>

            <button
              onClick={handleCopy}
              disabled={!report}
              className={`px-4 py-2 rounded-lg font-bold text-xs transition-all flex items-center space-x-1.5 shadow-md ${
                copied
                  ? "bg-emerald-500 text-white"
                  : "bg-brand-accent hover:bg-brand-accent-hover text-black"
              }`}
            >
              {copied ? (
                <>
                  <Check className="w-4 h-4" />
                  <span>{t("shell.diagnostic.copiedBtn")}</span>
                </>
              ) : (
                <>
                  <Copy className="w-4 h-4" />
                  <span>{t("shell.diagnostic.copyBtn")}</span>
                </>
              )}
            </button>
          </div>
        </div>
      </div>
    </div>
  );
};
