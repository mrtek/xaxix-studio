import React, { useRef, useEffect } from "react";
import {
  Terminal,
  ChevronUp,
  ChevronDown,
  Trash2,
  Copy,
  Check,
  RefreshCw,
  FileText,
  FolderOpen,
  Square,
} from "lucide-react";
import { LogEntry, LogType } from "../types/installer";
import { openLogsFolder } from "../utils/tauri";
import { useI18n } from "../i18n";
import {
  LAYOUT_STORAGE_KEYS,
  readStoredSize,
  startDragResize,
  writeStoredSize,
} from "../utils/layoutStorage";

export type { LogEntry, LogType };

interface LogConsoleProps {
  isOpen: boolean;
  onToggle: () => void;
  logs: LogEntry[];
  onClearLogs: () => void;
  lastStatusText?: string;
  comfyStatus?: "running" | "stopped" | "starting";
  llamaStatus?: "ready" | "idle" | "busy";
  onRestartComfyUI?: () => void;
  isRestartingComfy?: boolean;
  isGenerationBusy?: boolean;
  onStopActiveJob?: () => void;
  onOpenDiagnosticReport?: () => void;
  workspacePath?: string;
}

export const LogConsole: React.FC<LogConsoleProps> = ({
  isOpen,
  onToggle,
  logs,
  onClearLogs,
  lastStatusText,
  comfyStatus = "stopped",
  llamaStatus: _llamaStatus = "idle",
  onRestartComfyUI,
  isRestartingComfy = false,
  isGenerationBusy = false,
  onStopActiveJob,
  onOpenDiagnosticReport,
  workspacePath,
}) => {
  const { t } = useI18n();
  const effectiveStatusText = lastStatusText || t("shell.console.defaultStatus");
  const [copied, setCopied] = React.useState(false);
  const [consoleHeight, setConsoleHeight] = React.useState<number>(() =>
    readStoredSize(LAYOUT_STORAGE_KEYS.consoleHeight, 192, 120, 560)
  );
  const scrollRef = useRef<HTMLDivElement>(null);

  useEffect(() => {
    if (isOpen && scrollRef.current) {
      scrollRef.current.scrollTop = scrollRef.current.scrollHeight;
    }
  }, [logs, isOpen]);

  const handleCopyLogs = async () => {
    const text = logs
      .map((l) => `[${l.timestamp}] [${l.type.toUpperCase()}] ${l.message}`)
      .join("\n");
    try {
      await navigator.clipboard.writeText(text);
      setCopied(true);
      setTimeout(() => setCopied(false), 2000);
    } catch (e) {
      console.warn("Failed to copy logs:", e);
    }
  };

  const getLogColorClass = (type: LogType) => {
    switch (type) {
      case "sampler":
        return "text-brand-accent font-semibold";
      case "warn":
        return "text-[#FFCC00]";
      case "error":
        return "text-[#FF4444] font-bold";
      case "download":
        return "text-cyan-400 font-medium";
      case "info":
      default:
        return "text-brand-muted";
    }
  };

  const getLogBadge = (type: LogType) => {
    switch (type) {
      case "sampler":
        return (
          <span className="px-1.5 py-0.5 bg-brand-accent/20 text-brand-accent rounded text-[11px] font-bold leading-none">
            SAMPLER
          </span>
        );
      case "warn":
        return (
          <span className="px-1.5 py-0.5 bg-amber-500/20 text-[#FFCC00] rounded text-[11px] font-bold leading-none">
            WARN
          </span>
        );
      case "error":
        return (
          <span className="px-1.5 py-0.5 bg-rose-500/20 text-[#FF4444] rounded text-[11px] font-bold leading-none">
            ERROR
          </span>
        );
      case "download":
        return (
          <span className="px-1.5 py-0.5 bg-cyan-500/20 text-cyan-400 rounded text-[11px] font-bold leading-none">
            DOWNLOAD
          </span>
        );
      case "info":
      default:
        return (
          <span className="px-1.5 py-0.5 bg-neutral-800 text-neutral-400 rounded text-[11px] leading-none">
            INFO
          </span>
        );
    }
  };

  return (
    <footer className="relative border-t border-brand-border bg-brand-black shrink-0 select-none z-20">
      {isOpen && (
        <div
          onMouseDown={(e) => {
            e.preventDefault();
            startDragResize({
              axis: "y",
              invert: true,
              initialSize: consoleHeight,
              min: 120,
              max: 560,
              startClientPos: e.clientY,
              onResize: setConsoleHeight,
              onCommit: (val) => writeStoredSize(LAYOUT_STORAGE_KEYS.consoleHeight, val),
            });
          }}
          title={t("shell.console.resizeTitle")}
          className="absolute -top-1 left-0 w-full h-2 cursor-row-resize hover:bg-brand-accent/60 active:bg-brand-accent transition-colors z-30"
        />
      )}
      {/* 28px Collapsed Toggle Bar */}
      <div
        role="button"
        tabIndex={0}
        onClick={onToggle}
        onKeyDown={(e) => {
          if (e.key === "Enter" || e.key === " ") {
            e.preventDefault();
            onToggle();
          }
        }}
        className="h-8 px-4 flex items-center justify-between bg-brand-card/95 hover:bg-brand-card cursor-pointer text-[11px] text-brand-muted transition-colors border-b border-brand-border/40 select-none"
      >
        {/* Left: Terminal Icon + Title + Active Status Line */}
        <div className="flex items-center space-x-2.5 min-w-0 truncate">
          <div className="flex items-center space-x-1.5 text-xs text-white font-mono hover:text-brand-accent shrink-0">
            <Terminal className="w-3.5 h-3.5 text-brand-accent" />
            <span className="font-bold">{t("shell.console.title")}</span>
          </div>

          <div className="h-3 w-px bg-brand-border shrink-0" />

          <span
            className={`w-2 h-2 rounded-full shrink-0 ${
              isGenerationBusy
                ? "bg-brand-accent animate-pulse"
                : comfyStatus === "running"
                ? "bg-emerald-400"
                : comfyStatus === "starting"
                ? "bg-amber-400 animate-pulse"
                : "bg-neutral-500"
            }`}
          />

          <span
            className={`truncate font-mono text-[11px] max-w-xl ${
              isGenerationBusy ? "text-brand-accent font-semibold" : "text-brand-muted/90"
            }`}
            title={effectiveStatusText}
          >
            {effectiveStatusText}
          </span>

          {isGenerationBusy && onStopActiveJob && (
            <button
              type="button"
              onClick={(e) => {
                e.stopPropagation();
                onStopActiveJob();
              }}
              className="flex items-center space-x-1 px-2 py-0.5 bg-rose-500/15 hover:bg-rose-500/25 text-rose-300 border border-rose-500/40 rounded text-[11px] font-bold transition-colors shrink-0 cursor-pointer"
              title={t("shell.console.stopTooltip")}
            >
              <Square className="w-2.5 h-2.5 fill-current" />
              <span>{t("shell.console.stop")}</span>
            </button>
          )}
        </div>

        {/* Right: Quick Restart + Clear Logs + Line Count + Collapse Toggle */}
        <div className="flex items-center space-x-2 text-[11px]">
          {/* Quick Restart ComfyUI Button */}
          {onRestartComfyUI && (
            <button
              type="button"
              onClick={(e) => {
                e.stopPropagation();
                onRestartComfyUI();
              }}
              disabled={isRestartingComfy || isGenerationBusy}
              className="flex items-center space-x-1 px-2 py-0.5 bg-brand-input hover:bg-brand-border text-brand-muted hover:text-white rounded border border-brand-border text-[11px] font-semibold transition-colors disabled:opacity-40 disabled:cursor-not-allowed"
              title={
                isGenerationBusy
                  ? t("shell.console.restartComfyBusy")
                  : t("shell.console.restartComfyTooltip")
              }
            >
              <RefreshCw
                className={`w-3 h-3 text-brand-accent ${
                  isRestartingComfy ? "animate-spin" : ""
                }`}
              />
              <span className="hidden sm:inline">{t("shell.console.restartComfy")}</span>
            </button>
          )}

          {/* 1-Click AI Diagnostic Report Button */}
          {onOpenDiagnosticReport && (
            <button
              type="button"
              onClick={(e) => {
                e.stopPropagation();
                onOpenDiagnosticReport();
              }}
              className="flex items-center space-x-1 px-2 py-0.5 bg-brand-input hover:bg-brand-border text-brand-muted hover:text-white rounded border border-brand-border text-[11px] font-semibold transition-colors"
              title={t("shell.console.aiReportTooltip")}
            >
              <FileText className="w-3 h-3 text-brand-accent" />
              <span className="hidden md:inline">{t("shell.console.aiReport")}</span>
            </button>
          )}

          {/* Clear Logs Button */}
          <button
            type="button"
            onClick={(e) => {
              e.stopPropagation();
              onClearLogs();
            }}
            className="flex items-center space-x-1 px-2 py-0.5 text-brand-muted hover:text-rose-400 text-[11px] transition-colors"
            title={t("shell.console.clearTooltip")}
          >
            <Trash2 className="w-3 h-3" />
            <span className="hidden sm:inline">{t("shell.console.clear")}</span>
          </button>

          <span className="text-[11px] text-brand-muted/70 px-1 font-mono">
            {t("shell.console.linesCount", { count: logs.length })}
          </span>

          <div className="h-3 w-px bg-brand-border" />

          <div className="flex items-center space-x-1 text-white hover:text-brand-accent transition-colors font-medium">
            <span>{isOpen ? t("shell.console.collapse") : t("shell.console.expand")}</span>
            {isOpen ? (
              <ChevronDown className="w-3.5 h-3.5" />
            ) : (
              <ChevronUp className="w-3.5 h-3.5" />
            )}
          </div>
        </div>
      </div>

      {/* Expanded Logs Panel */}
      {isOpen && (
        <div style={{ height: `${consoleHeight}px` }} className="bg-brand-black flex flex-col font-mono text-xs">
          {/* Action Toolbar */}
          <div className="h-7 px-3 bg-brand-card/50 border-b border-brand-border/50 flex items-center justify-between text-[11px] text-brand-muted">
            <span className="font-semibold text-brand-text">
              {t("shell.console.streamTitle")}
            </span>

            <div className="flex items-center space-x-3">
              {onOpenDiagnosticReport && (
                <button
                  onClick={(e) => {
                    e.stopPropagation();
                    onOpenDiagnosticReport();
                  }}
                  className="flex items-center space-x-1 text-brand-accent hover:text-brand-accent-hover font-semibold transition-colors"
                  title={t("shell.console.aiReportTooltip")}
                >
                  <FileText className="w-3 h-3" />
                  <span>{t("shell.console.aiReport")}</span>
                </button>
              )}

              <button
                onClick={async (e) => {
                  e.stopPropagation();
                  try {
                    await openLogsFolder(workspacePath);
                  } catch (err) {
                    console.warn(err);
                  }
                }}
                className="flex items-center space-x-1 hover:text-white transition-colors"
                title={t("shell.console.logsFolderTooltip")}
              >
                <FolderOpen className="w-3 h-3 text-brand-muted hover:text-white" />
                <span className="hidden sm:inline">{t("shell.console.logsFolder")}</span>
              </button>

              <button
                onClick={(e) => {
                  e.stopPropagation();
                  handleCopyLogs();
                }}
                className="flex items-center space-x-1 hover:text-white transition-colors"
                title={t("shell.console.copyTooltip")}
              >
                {copied ? (
                  <Check className="w-3 h-3 text-emerald-400" />
                ) : (
                  <Copy className="w-3 h-3 text-brand-accent" />
                )}
                <span>{copied ? t("common.copied") : t("common.copy")}</span>
              </button>
            </div>
          </div>

          {/* Logs scroll area */}
          <div
            ref={scrollRef}
            className="flex-1 p-3 overflow-y-auto space-y-1 select-text bg-[#000000]"
          >
            {logs.length === 0 ? (
              <div className="text-[#999999] italic">{t("shell.console.empty")}</div>
            ) : (
              logs.map((log) => (
                <div key={log.id} className="flex items-start space-x-2 leading-relaxed">
                  <span className="text-[#777777] shrink-0 select-none text-[11px] pt-0.5">
                    [{log.timestamp}]
                  </span>
                  <div className="shrink-0 select-none pt-0.5">
                    {getLogBadge(log.type)}
                  </div>
                  <span className={`${getLogColorClass(log.type)} break-words`}>
                    {log.message}
                  </span>
                </div>
              ))
            )}
          </div>
        </div>
      )}
    </footer>
  );
};
