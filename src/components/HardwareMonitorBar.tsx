import React, { useEffect, useState, useRef } from "react";
import { Eraser, Loader2, Check } from "lucide-react";
import { LiveHardwareStats } from "../types/hardware";
import { LogType } from "../types/installer";
import { fetchLiveHardwareStats, freeVramAndRam } from "../utils/tauri";
import { useI18n } from "../i18n";

interface HardwareMonitorBarProps {
  disableFreeMemory?: boolean;
  onAddLog?: (
    message: string,
    type?: LogType,
    source?: "comfy" | "llama" | "downloader" | "system"
  ) => void;
}

interface MeterTileProps {
  label: string;
  valueText: string;
  percent: number;
  tooltip: string;
  className?: string;
}

const MeterTile: React.FC<MeterTileProps> = ({
  label,
  valueText,
  percent,
  tooltip,
  className = "flex",
}) => {
  const clamped = Math.max(0, Math.min(100, percent));

  return (
    <div
      className={`relative h-[26px] min-w-[66px] px-2 bg-brand-black/50 rounded-md border border-brand-border/50 overflow-hidden select-none shrink-0 items-center ${className}`}
      title={tooltip}
    >
      {/* Content overlay on high-contrast matte background */}
      <div className="relative z-10 w-full flex items-center justify-between space-x-1.5 leading-none pb-0.5">
        <span className="text-[11px] font-medium text-brand-muted">
          {label}
        </span>
        <span className="text-[11px] font-bold text-brand-text font-mono">
          {valueText}
        </span>
      </div>
      {/* Slim bottom progress hairline (keeps WCAG contrast > 12:1) */}
      <div className="absolute inset-x-0 bottom-0 h-[3px] bg-brand-border/60">
        <div
          className="h-full transition-all duration-500 ease-out bg-brand-accent"
          style={{ width: `${clamped}%` }}
        />
      </div>
    </div>
  );
};

export const HardwareMonitorBar: React.FC<HardwareMonitorBarProps> = ({
  disableFreeMemory = false,
  onAddLog,
}) => {
  const { t } = useI18n();
  const [stats, setStats] = useState<LiveHardwareStats | null>(null);
  const [isFreeing, setIsFreeing] = useState(false);
  const [justFreed, setJustFreed] = useState(false);
  const isFetchingRef = useRef(false);

  const pollStats = async () => {
    if (isFetchingRef.current) return;
    isFetchingRef.current = true;
    try {
      const next = await fetchLiveHardwareStats();
      setStats(next);
    } catch {
      // Silently ignore transient telemetry read failures
    } finally {
      isFetchingRef.current = false;
    }
  };

  useEffect(() => {
    pollStats();
    const timer = setInterval(() => {
      if (typeof document !== "undefined" && document.hidden) return;
      pollStats();
    }, 2000);
    return () => clearInterval(timer);
  }, []);

  const handleFreeMemory = async () => {
    if (isFreeing || disableFreeMemory) return;
    setIsFreeing(true);
    try {
      const res = await freeVramAndRam();
      onAddLog?.(res.message, "info", "system");
      setJustFreed(true);
      setTimeout(() => setJustFreed(false), 2000);
      setTimeout(() => pollStats(), 400);
    } catch (e) {
      onAddLog?.(t("shell.monitor.clearMemoryError", { error: String(e) }), "error", "system");
    } finally {
      setIsFreeing(false);
    }
  };

  const cpuPct = stats?.cpu_usage_percent ?? 0;
  const ramPct = stats?.ram_usage_percent ?? 0;
  const gpuPct = stats?.gpu_usage_percent ?? 0;
  const vramPct = stats?.vram_usage_percent ?? 0;
  const tempC = stats?.gpu_temp_c;
  const powerW = stats?.gpu_power_w;
  const powerLimitW = stats?.gpu_power_limit_w;
  const powerPct =
    powerW != null
      ? Math.min(100, (powerW / (powerLimitW && powerLimitW > 0 ? powerLimitW : 300)) * 100)
      : 0;

  return (
    <div className="hidden lg:flex items-center space-x-1.5 min-w-0 shrink overflow-hidden">
      <MeterTile
        label="CPU"
        valueText={`${Math.round(cpuPct)}%`}
        percent={cpuPct}
        tooltip={t("shell.monitor.cpuTooltip", { pct: Math.round(cpuPct) })}
      />
      <MeterTile
        label="RAM"
        valueText={`${Math.round(ramPct)}%`}
        percent={ramPct}
        tooltip={
          stats
            ? t("shell.monitor.ramTooltip", {
                used: stats.ram_used_gb.toFixed(1),
                total: stats.ram_total_gb.toFixed(1),
                pct: Math.round(ramPct),
              })
            : t("shell.monitor.ramFallback")
        }
      />
      <MeterTile
        label="GPU"
        valueText={stats?.gpu_usage_percent != null ? `${Math.round(gpuPct)}%` : "—"}
        percent={gpuPct}
        tooltip={
          stats?.gpu_usage_percent != null
            ? t("shell.monitor.gpuTooltip", { pct: Math.round(gpuPct) })
            : t("shell.monitor.gpuUnavailable")
        }
      />
      <MeterTile
        label="VRAM"
        valueText={stats?.vram_usage_percent != null ? `${Math.round(vramPct)}%` : "—"}
        percent={vramPct}
        tooltip={
          stats?.vram_used_gb != null && stats?.vram_total_gb != null
            ? t("shell.monitor.vramTooltip", {
                used: stats.vram_used_gb.toFixed(2),
                total: stats.vram_total_gb.toFixed(2),
                pct: Math.round(vramPct),
              })
            : t("shell.monitor.vramFallback")
        }
      />
      <MeterTile
        label="Temp"
        valueText={tempC != null ? `${Math.round(tempC)}°` : "—"}
        percent={tempC != null ? Math.min(100, tempC) : 0}
        className="hidden xl:flex"
        tooltip={
          tempC != null
            ? t("shell.monitor.tempTooltip", { temp: Math.round(tempC) })
            : t("shell.monitor.tempFallback")
        }
      />
      {powerW != null && (
        <MeterTile
          label="Pwr"
          valueText={`${Math.round(powerW)}W`}
          percent={powerPct}
          className="hidden 2xl:flex"
          tooltip={
            powerLimitW != null && powerLimitW > 0
              ? t("shell.monitor.powerTooltipLimit", {
                  power: Math.round(powerW),
                  limit: Math.round(powerLimitW),
                })
              : t("shell.monitor.powerTooltip", { power: Math.round(powerW) })
          }
        />
      )}

      {/* Unload Models & Free VRAM/RAM Button */}
      <button
        onClick={handleFreeMemory}
        disabled={isFreeing || disableFreeMemory}
        title={
          disableFreeMemory
            ? t("shell.monitor.clearVramDisabled")
            : t("shell.monitor.clearVramTooltip")
        }
        className={`h-[26px] px-2.5 rounded-md border text-xs font-medium flex items-center space-x-1.5 transition-all shrink-0 ${
          justFreed
            ? "bg-emerald-500/20 border-emerald-500/50 text-emerald-400"
            : disableFreeMemory
            ? "bg-brand-input border-brand-border text-brand-muted cursor-not-allowed"
            : "bg-brand-input hover:bg-brand-accent/15 border-brand-border hover:border-brand-accent/60 text-brand-muted hover:text-brand-accent cursor-pointer"
        } disabled:opacity-45`}
      >
        {isFreeing ? (
          <Loader2 className="w-3.5 h-3.5 animate-spin text-brand-accent" />
        ) : justFreed ? (
          <Check className="w-3.5 h-3.5 text-emerald-400" />
        ) : (
          <Eraser className="w-3.5 h-3.5" />
        )}
        <span className="hidden xl:inline">
          {justFreed ? t("shell.monitor.cleared") : t("shell.monitor.clearVram")}
        </span>
      </button>
    </div>
  );
};
