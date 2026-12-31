import React from "react";
import {
  Cpu,
  HardDrive,
  CheckCircle2,
  Loader2,
  Circle,
  Sparkles,
  Terminal,
  ListOrdered,
  X,
} from "lucide-react";
import { SystemSpecs } from "../types/hardware";
import { AppView } from "../types/prompt";
import { LogType } from "../types/installer";
import { DevApiStatus } from "../utils/tauri";
import { HardwareMonitorBar } from "./HardwareMonitorBar";
import { BrandLogoIcon } from "./BrandLogoIcon";
import { useI18n } from "../i18n";

interface HeaderProps {
  currentView: AppView;
  onViewChange: (view: AppView) => void;
  specs: SystemSpecs | null;
  workspacePath?: string;
  onWorkspaceBadgeClick?: () => void;
  comfyStatus: string;
  llamaStatus: string;
  isBusy?: boolean;
  activeTaskLabel?: string;
  devApiStatus?: DevApiStatus | null;
  onDisableDevApi?: () => void;
  queuePendingCount?: number;
  onOpenJobQueue?: () => void;
  onAddLog?: (
    message: string,
    type?: LogType,
    source?: "comfy" | "llama" | "downloader" | "system"
  ) => void;
}

export const Header: React.FC<HeaderProps> = React.memo(({
  currentView: _currentView,
  onViewChange,
  specs,
  workspacePath,
  onWorkspaceBadgeClick,
  comfyStatus,
  llamaStatus,
  isBusy = false,
  activeTaskLabel,
  devApiStatus,
  onDisableDevApi,
  queuePendingCount = 0,
  onOpenJobQueue,
  onAddLog,
}) => {
  const { t } = useI18n();
  const gpuDisplay = specs?.gpu.name
    ? `${specs.gpu.name.replace(/NVIDIA|GeForce/gi, "").trim()} (${specs.gpu.vram_gb.toFixed(0)} GB)`
    : t("shell.header.gpuDetecting");

  const activeWorkspacePath =
    (workspacePath && workspacePath.trim()) ||
    specs?.recommended_path ||
    "C:\\XAXiX_Workspace";

  const workspaceMount =
    activeWorkspacePath.match(/^([A-Za-z]:)/)?.[1]?.toUpperCase() || "C:";

  const workspaceDrive = specs?.disks.find((d) =>
    d.mount_point.toUpperCase().startsWith(workspaceMount)
  );
  const workspaceFreeText =
    workspaceDrive && typeof workspaceDrive.available_space_gb === "number"
      ? ` · ${workspaceDrive.available_space_gb.toFixed(1)} GB`
      : "";

  const isComfyRunning = comfyStatus === "running";
  const isComfyStarting = comfyStatus === "starting";
  const comfyLabel = isComfyRunning
    ? t("common.statusReady")
    : isComfyStarting
    ? t("common.statusStarting")
    : t("common.statusStopped");

  const llamaLabel =
    llamaStatus === "ready"
      ? t("common.statusReady")
      : llamaStatus === "busy"
      ? t("common.statusRunning")
      : t("common.statusIdle");

  return (
    <header className="relative h-14 border-b border-brand-border bg-brand-card px-3 xl:px-4 flex items-center justify-between gap-2 xl:gap-3 shrink-0 select-none z-20 overflow-hidden">
      {/* Brand Logo & Resource Monitor */}
      <div className="flex items-center gap-3 xl:gap-5 min-w-0 shrink overflow-hidden">
        <button
          type="button"
          onClick={() => onViewChange("studio")}
          className="flex items-center tracking-wider text-left focus:outline-none group shrink-0"
          title={t("shell.header.brandTitle")}
        >
          <BrandLogoIcon className="w-9 h-9 mr-2 shrink-0 group-hover:scale-105 transition-transform" />
          <span className="font-black text-2xl text-white group-hover:text-gray-200 transition-colors">
            XAXiX
          </span>
          <span className="ml-1.5 px-2 py-0.5 bg-brand-accent text-black font-extrabold text-xl rounded-md shadow-sm group-hover:bg-brand-accent-hover transition-colors">
            Studio
          </span>
        </button>

        <HardwareMonitorBar
          disableFreeMemory={isBusy || llamaStatus === "busy"}
          onAddLog={onAddLog}
        />
      </div>

      {/* Live System & Hardware Status Chips */}
      <div className="flex items-center space-x-1.5 xl:space-x-2 text-xs shrink-0">
        {onOpenJobQueue && (
          <button
            type="button"
            onClick={onOpenJobQueue}
            title={t("shell.header.queueTooltip")}
            className="flex items-center space-x-1.5 px-2.5 py-1 bg-brand-input hover:bg-brand-border rounded-md border border-brand-border text-white font-semibold cursor-pointer transition-colors shrink-0"
          >
            <ListOrdered className="w-3.5 h-3.5 text-brand-accent" />
            <span className="hidden sm:inline">{t("shell.header.queue")}</span>
            {queuePendingCount > 0 && (
              <span className="px-1.5 py-0.5 rounded-full bg-brand-accent text-black text-[10px] font-extrabold font-mono leading-tight">
                {queuePendingCount}
              </span>
            )}
          </button>
        )}
        {/* GPU Chip */}
        <div
          className="flex items-center space-x-1.5 px-2 xl:px-2.5 py-1 bg-brand-input rounded-md border border-brand-border text-white font-medium shrink-0"
          title={t("shell.header.gpuTooltip", {
            name: specs?.gpu.name || t("shell.header.gpuDetectFallback"),
            vram: specs?.gpu.vram_gb || 0,
            nvfp4: specs?.gpu.supports_nvfp4 ? t("shell.header.yes") : t("shell.header.no"),
          })}
        >
          <Cpu className="w-3.5 h-3.5 text-brand-accent shrink-0" />
          <span className="max-w-[125px] xl:max-w-[160px] truncate">{gpuDisplay}</span>
          {specs?.gpu.supports_nvfp4 && (
            <span className="hidden xl:inline text-[11px] px-1.5 py-0.5 bg-brand-accent/15 text-brand-accent font-bold rounded leading-none">
              NVFP4
            </span>
          )}
        </div>

        {/* Workspace Storage Chip */}
        <button
          type="button"
          onClick={onWorkspaceBadgeClick}
          className="hidden 2xl:flex items-center space-x-1.5 px-2.5 py-1 bg-brand-input hover:bg-brand-border rounded-md border border-brand-border text-white font-medium shrink-0 cursor-pointer transition-colors"
          title={t("shell.header.workspaceTooltip", {
            path: activeWorkspacePath,
            driveType: workspaceDrive?.drive_type || "SSD",
            free: workspaceFreeText,
          })}
        >
          <HardDrive className="w-3.5 h-3.5 text-brand-accent shrink-0" />
          <span className="truncate">
            {workspaceMount}\
            <span className="text-brand-muted text-[11px] ml-1">
              {workspaceDrive ? workspaceDrive.drive_type : t("shell.header.diskFallback")}
            </span>
          </span>
        </button>

        {/* ComfyUI Service Status (dynamic color & icon) */}
        <div
          className={`flex items-center space-x-1.5 px-2.5 py-1 rounded-md border font-medium ${
            isBusy
              ? "bg-amber-500/10 border-amber-500/50 text-amber-400"
              : isComfyRunning
              ? "bg-brand-input border-emerald-500/40 text-emerald-400"
              : isComfyStarting
              ? "bg-brand-input border-amber-500/40 text-amber-400"
              : "bg-brand-input border-brand-border text-brand-muted"
          }`}
          title={t("shell.header.engineTooltip", {
            status: comfyStatus,
            extra: activeTaskLabel ? ` (${activeTaskLabel})` : "",
          })}
        >
          {isBusy ? (
            <Loader2 className="w-3.5 h-3.5 shrink-0 animate-spin" />
          ) : isComfyRunning ? (
            <CheckCircle2 className="w-3.5 h-3.5 shrink-0" />
          ) : isComfyStarting ? (
            <Loader2 className="w-3.5 h-3.5 shrink-0 animate-spin" />
          ) : (
            <Circle className="w-3 h-3 shrink-0" />
          )}
          <span className="max-w-[180px] truncate">
            {isBusy
              ? activeTaskLabel || t("shell.header.engineBusyFallback")
              : t("shell.header.engineLabel", { status: comfyLabel })}
          </span>
        </div>

        {/* LLM Helper Status */}
        <div
          className={`hidden xl:flex items-center space-x-1.5 px-2.5 py-1 bg-brand-input rounded-md border shrink-0 ${
            llamaStatus === "busy"
              ? "border-brand-accent/40 text-brand-accent"
              : "border-brand-border text-brand-muted"
          }`}
          title={t("shell.header.agentTooltip", { status: llamaStatus })}
        >
          <Sparkles className="w-3.5 h-3.5 text-brand-accent shrink-0" />
          <span>{t("shell.header.agentLabel", { status: llamaLabel })}</span>
        </div>

        {/* Live QA Automation API Indicator Chip */}
        {devApiStatus?.enabled && devApiStatus?.available !== false && (
          <div
            className="flex items-center space-x-1.5 pl-2.5 pr-1.5 py-1 bg-brand-accent/15 rounded-md border border-brand-accent/50 text-brand-accent font-semibold"
            title={t("shell.header.qaApiTooltip", { addr: devApiStatus.bind_addr })}
          >
            <Terminal className="w-3.5 h-3.5 shrink-0" />
            <span>QA API: 8190</span>
            {onDisableDevApi && (
              <button
                type="button"
                onClick={onDisableDevApi}
                title={t("shell.header.qaApiDisableTitle")}
                aria-label={t("shell.header.qaApiDisableAria")}
                className="ml-0.5 p-0.5 rounded hover:bg-brand-accent hover:text-black transition-colors cursor-pointer"
              >
                <X className="w-3 h-3" />
              </button>
            )}
          </div>
        )}
      </div>
    </header>
  );
});
