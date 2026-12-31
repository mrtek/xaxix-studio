import React, { useCallback, useEffect, useRef, useState } from "react";
import {
  Sparkles,
  Upload,
  FolderOpen,
  Play,
  Pause,
  Volume2,
  VolumeX,
  Download,
  Loader2,
  CheckCircle2,
  AlertTriangle,
  ChevronDown,
  ChevronUp,
  Square,
  Film,
  Columns2,
  SlidersHorizontal,
  ExternalLink,
} from "lucide-react";
import { SystemSpecs } from "../types/hardware";
import { AssetPickerModal } from "./modals/AssetPickerModal";
import { useI18n } from "../i18n";
import {
  convertFileSrc,
  downloadSingleComponent,
  inspectVideoForRemaster,
  interruptGeneration,
  onGenerationComplete,
  onGenerationError,
  onGenerationProgress,
  openAssetInExplorer,
  pickVideoFile,
  RemasterVideoInfo,
  remasterVideo2k,
  saveDroppedTempMedia,
  isTauri,
} from "../utils/tauri";

export interface VideoRemasterViewProps {
  workspacePath: string;
  specs: SystemSpecs | null;
  isInstalled: boolean;
  isVideoVaeInt8Installed?: boolean;
  videoVaeInt8Enabled?: boolean;
  onToggleVideoVaeInt8?: (enabled: boolean) => Promise<void> | void;
  initialSourcePath?: string | null;
  onConsumeInitialSource?: () => void;
  onInstalledChange: (installed: boolean) => void;
  onRestartComfy?: () => Promise<void> | void;
  onOpenGallery?: () => void;
  onNotify?: (message: string, type?: "info" | "success" | "error") => void;
  globalBusy?: boolean;
  onActiveJobChange?: (jobId: string | null) => void;
}

type TargetRes = "1080p" | "2k";
type DetailPreset = "gentle" | "balanced" | "max_detail";
type CompareMode = "result" | "original" | "split";

function formatDuration(sec?: number | null, secFmt?: (s: string) => string): string {
  if (!sec || !Number.isFinite(sec) || sec <= 0) return "—";
  const m = Math.floor(sec / 60);
  const s = Math.round(sec % 60);
  return m > 0 ? `${m}:${String(s).padStart(2, "0")}` : secFmt ? secFmt(s.toFixed(0)) : `${s.toFixed(0)}s`;
}

function getFileName(path: string): string {
  const parts = path.replace(/\\/g, "/").split("/");
  return parts[parts.length - 1] || path;
}

interface RemasterSessionCache {
  sourcePath: string;
  sourceInfo: RemasterVideoInfo | null;
  targetRes: TargetRes;
  detailPreset: DetailPreset;
  preserveAudio: boolean;
  promptOpen: boolean;
  promptText: string;
  activeJobId: string | null;
  isRunning: boolean;
  progressPercent: number;
  progressPhase: string;
  runError: string | null;
  resultPath: string | null;
  elapsedSec: number;
  compareMode: CompareMode;
}

let savedRemasterSession: RemasterSessionCache | null = null;

export function markRemasterJobFinished(
  jobId: string,
  outputPath: string | null,
  error?: string | null
) {
  if (!savedRemasterSession || savedRemasterSession.activeJobId !== jobId) return;
  savedRemasterSession = {
    ...savedRemasterSession,
    activeJobId: null,
    isRunning: false,
    progressPercent: error ? savedRemasterSession.progressPercent : 100,
    progressPhase: error ? "Error" : "Done!",
    runError: error || null,
    resultPath: outputPath || savedRemasterSession.resultPath,
    compareMode: outputPath ? "split" : savedRemasterSession.compareMode,
  };
}

export const VideoRemasterView: React.FC<VideoRemasterViewProps> = ({
  workspacePath,
  specs,
  isInstalled,
  isVideoVaeInt8Installed = false,
  videoVaeInt8Enabled = false,
  onToggleVideoVaeInt8,
  initialSourcePath,
  onConsumeInitialSource,
  onInstalledChange,
  onRestartComfy,
  onOpenGallery,
  onNotify,
  globalBusy = false,
  onActiveJobChange,
}) => {
  const { t } = useI18n();
  const vramGb = specs?.gpu?.vram_gb ?? 16;
  const cached = savedRemasterSession;

  // Source video state
  const [sourcePath, setSourcePath] = useState<string>(cached?.sourcePath ?? "");
  const [sourceInfo, setSourceInfo] = useState<RemasterVideoInfo | null>(
    cached?.sourceInfo ?? null
  );
  const [isInspecting, setIsInspecting] = useState(false);

  // Gallery quick-picker modal
  const [showGalleryPicker, setShowGalleryPicker] = useState(false);

  // Remaster settings (plain Russian UX, zero technical jargon)
  const [targetRes, setTargetRes] = useState<TargetRes>(
    cached?.targetRes ?? (vramGb >= 16 ? "2k" : "1080p")
  );
  const [detailPreset, setDetailPreset] = useState<DetailPreset>(
    cached?.detailPreset ?? "balanced"
  );
  const [preserveAudio, setPreserveAudio] = useState(cached?.preserveAudio ?? true);
  const [promptOpen, setPromptOpen] = useState(cached?.promptOpen ?? false);
  const [promptText, setPromptText] = useState(cached?.promptText ?? "");

  // Module installer state
  const [isDownloadingModule, setIsDownloadingModule] = useState(false);
  const [downloadPercent, setDownloadPercent] = useState(0);
  const [downloadLabel, setDownloadLabel] = useState("");
  const [installError, setInstallError] = useState<string | null>(null);

  // Remaster job state
  const [activeJobId, setActiveJobId] = useState<string | null>(cached?.activeJobId ?? null);
  const [isRunning, setIsRunning] = useState(cached?.isRunning ?? false);
  const [progressPercent, setProgressPercent] = useState(cached?.progressPercent ?? 0);
  const [progressPhase, setProgressPhase] = useState(cached?.progressPhase ?? "");
  const [runError, setRunError] = useState<string | null>(cached?.runError ?? null);
  const [resultPath, setResultPath] = useState<string | null>(cached?.resultPath ?? null);
  const [elapsedSec, setElapsedSec] = useState(cached?.elapsedSec ?? 0);

  // Player / Before-After comparison state
  const [compareMode, setCompareMode] = useState<CompareMode>(cached?.compareMode ?? "original");
  const [isPlaying, setIsPlaying] = useState(false);
  const [isMuted, setIsMuted] = useState(false);
  const [currentTime, setCurrentTime] = useState(0);
  const [duration, setDuration] = useState(0);
  const [splitPercent, setSplitPercent] = useState(50);
  const [isDraggingSplit, setIsDraggingSplit] = useState(false);
  const [isDragOverVideo, setIsDragOverVideo] = useState(false);
  const splitContainerRef = useRef<HTMLDivElement | null>(null);
  const origVideoRef = useRef<HTMLVideoElement | null>(null);
  const resVideoRef = useRef<HTMLVideoElement | null>(null);
  const activeJobRef = useRef<string | null>(null);

  const isOtherBusy = Boolean(globalBusy && !isRunning && !isDownloadingModule);

  useEffect(() => {
    activeJobRef.current = activeJobId;
  }, [activeJobId]);

  useEffect(() => {
    onActiveJobChange?.(
      isRunning
        ? activeJobId || "__remaster_running__"
        : isDownloadingModule
        ? "__remaster_download__"
        : null
    );
  }, [isRunning, activeJobId, isDownloadingModule, onActiveJobChange]);

  useEffect(() => {
    savedRemasterSession = {
      sourcePath,
      sourceInfo,
      targetRes,
      detailPreset,
      preserveAudio,
      promptOpen,
      promptText,
      activeJobId,
      isRunning,
      progressPercent,
      progressPhase,
      runError,
      resultPath,
      elapsedSec,
      compareMode,
    };
  }, [
    sourcePath,
    sourceInfo,
    targetRes,
    detailPreset,
    preserveAudio,
    promptOpen,
    promptText,
    activeJobId,
    isRunning,
    progressPercent,
    progressPhase,
    runError,
    resultPath,
    elapsedSec,
    compareMode,
  ]);

  useEffect(() => {
    return () => {
      origVideoRef.current?.pause();
      resVideoRef.current?.pause();
    };
  }, []);

  // Inspect selected video
  const loadSourceVideo = useCallback(
    async (path: string) => {
      if (!path) return;
      setSourcePath(path);
      setResultPath(null);
      setRunError(null);
      setCompareMode("original");
      setIsInspecting(true);
      try {
        const info = await inspectVideoForRemaster(workspacePath, path);
        setSourceInfo(info);
        setPromptText(info.prompt_en || "");
        setPreserveAudio(info.has_audio);
      } catch (err) {
        setSourceInfo(null);
        setRunError(t("video.remaster.errReadMeta", { err: String(err) }));
      } finally {
        setIsInspecting(false);
      }
    },
    [workspacePath]
  );

  // Consume initial video path sent from Gallery or Studio
  useEffect(() => {
    if (initialSourcePath) {
      loadSourceVideo(initialSourcePath);
      onConsumeInitialSource?.();
    }
  }, [initialSourcePath, loadSourceVideo, onConsumeInitialSource]);

  // Timer while running
  useEffect(() => {
    if (!isRunning) return;
    const started = Date.now();
    setElapsedSec(0);
    const id = window.setInterval(() => {
      setElapsedSec(Math.floor((Date.now() - started) / 1000));
    }, 1000);
    return () => window.clearInterval(id);
  }, [isRunning]);

  // Listen to module install progress
  useEffect(() => {
    if (!isDownloadingModule || !isTauri()) return;
    let cancelled = false;
    let unlisten: (() => void) | null = null;
    import("@tauri-apps/api/event").then(({ listen }) => {
      listen<{ total_progress?: number; progress?: number; current_file?: string; message?: string }>(
        "install-progress",
        (ev) => {
          const p = ev.payload || {};
          const pct = typeof p.total_progress === "number" ? p.total_progress : p.progress;
          if (typeof pct === "number") {
            setDownloadPercent(Math.min(100, Math.max(0, Math.round(pct))));
          }
          if (p.current_file || p.message) {
            setDownloadLabel(p.current_file || p.message || "");
          }
        }
      ).then((fn) => {
        if (cancelled) {
          fn();
        } else {
          unlisten = fn;
        }
      });
    });
    return () => {
      cancelled = true;
      unlisten?.();
    };
  }, [isDownloadingModule]);

  // Listen to generation progress / complete / error for our remaster job
  useEffect(() => {
    let cancelled = false;
    let unProg: (() => void) | null = null;
    let unComp: (() => void) | null = null;
    let unErr: (() => void) | null = null;

    onGenerationProgress((p) => {
      if (!activeJobRef.current || p.job_id !== activeJobRef.current) return;
      setProgressPhase(p.phase || t("video.remaster.statusProcessing"));
      if (typeof p.percent === "number") {
        setProgressPercent(Math.min(99, Math.max(0, Math.round(p.percent))));
      }
    }).then((fn) => {
      if (cancelled) fn();
      else unProg = fn;
    });

    onGenerationComplete((p) => {
      if (!activeJobRef.current || p.job_id !== activeJobRef.current) return;
      activeJobRef.current = null;
      setIsRunning(false);
      setActiveJobId(null);
      setProgressPercent(100);
      setProgressPhase(t("video.remaster.statusDone"));
      const firstPath = p.output_path || null;
      if (firstPath) {
        setResultPath(firstPath);
        setCompareMode("split");
      }
      onNotify?.(t("video.remaster.notifyDone"), "success");
    }).then((fn) => {
      if (cancelled) fn();
      else unComp = fn;
    });

    onGenerationError((p) => {
      if (!activeJobRef.current || p.job_id !== activeJobRef.current) return;
      activeJobRef.current = null;
      setIsRunning(false);
      setActiveJobId(null);
      setRunError(p.error || t("video.remaster.errRemaster"));
      onNotify?.(t("video.remaster.notifyError", { err: p.error || "" }), "error");
    }).then((fn) => {
      if (cancelled) fn();
      else unErr = fn;
    });

    return () => {
      cancelled = true;
      unProg?.();
      unComp?.();
      unErr?.();
    };
  }, [onNotify]);

  // Install Open-H3-Regenerate-2K module in 1 click
  const handleInstallModule = async () => {
    setInstallError(null);
    setIsDownloadingModule(true);
    setDownloadPercent(2);
    setDownloadLabel(t("video.remaster.downloadPrep"));
    try {
      await downloadSingleComponent(workspacePath, "video_regenerate_2k");
      onInstalledChange(true);
      onNotify?.(t("video.remaster.downloadRestart"), "info");
      if (onRestartComfy) {
        await onRestartComfy();
      }
      onNotify?.(t("video.remaster.downloadReady"), "success");
    } catch (err) {
      setInstallError(String(err));
      onNotify?.(t("video.remaster.downloadErr", { err: String(err) }), "error");
    } finally {
      setIsDownloadingModule(false);
    }
  };

  // Pick video from disk
  const handlePickDiskVideo = async () => {
    const picked = await pickVideoFile();
    if (picked) {
      await loadSourceVideo(picked);
    }
  };

  const handleDropVideoFile = async (file: File) => {
    const lower = file.name.toLowerCase();
    const isVid =
      file.type.startsWith("video/") ||
      [".mp4", ".mov", ".mkv", ".webm", ".avi"].some((ext) => lower.endsWith(ext));
    if (!isVid) {
      onNotify?.(t("video.remaster.dropInvalid"), "info");
      return;
    }
    const nativePath = (file as File & { path?: string }).path;
    if (nativePath) {
      await loadSourceVideo(nativePath);
      return;
    }
    if (isTauri()) {
      const MAX_DND_BYTES = 50 * 1024 * 1024;
      if (file.size > MAX_DND_BYTES) {
        const msg =
          t("video.remaster.errFileTooBig");
        setRunError(msg);
        onNotify?.(msg, "info");
        return;
      }
      try {
        const bytes = new Uint8Array(await file.arrayBuffer());
        const savedPath = await saveDroppedTempMedia(workspacePath, file.name, bytes);
        await loadSourceVideo(savedPath);
      } catch (err) {
        setRunError(t("video.remaster.errSaveVideo", { err: String(err) }));
        onNotify?.(t("video.remaster.errSaveVideo", { err: String(err) }), "error");
      }
      return;
    }
    onNotify?.(t("video.remaster.notifyPickVideo"), "info");
  };

  // Open Gallery video picker
  const handleOpenGalleryPicker = () => {
    setShowGalleryPicker(true);
  };

  // Start Remaster 2K
  const handleStartRemaster = async () => {
    if (!sourcePath || isRunning) return;
    setRunError(null);
    setResultPath(null);
    setProgressPercent(2);
    setProgressPhase(t("video.remaster.statusPreparing"));
    setIsRunning(true);
    try {
      const jobId = await remasterVideo2k({
        workspace_path: workspacePath,
        source_path: sourcePath,
        target_resolution: targetRes,
        detail_preset: detailPreset,
        preserve_audio: preserveAudio,
        prompt_override: promptText.trim() || null,
        seed: null,
      });
      activeJobRef.current = jobId;
      setActiveJobId(jobId);
    } catch (err) {
      activeJobRef.current = null;
      setIsRunning(false);
      setActiveJobId(null);
      setRunError(String(err));
      onNotify?.(String(err), "error");
    }
  };

  const handleStopRemaster = async () => {
    await interruptGeneration();
    activeJobRef.current = null;
    setIsRunning(false);
    setActiveJobId(null);
    setProgressPhase(t("video.remaster.statusStopped"));
  };

  // Synchronized playback controls for Original + Result
  const togglePlay = () => {
    const v1 = origVideoRef.current;
    const v2 = resVideoRef.current;
    if (isPlaying) {
      v1?.pause();
      v2?.pause();
      setIsPlaying(false);
    } else {
      if (v1 && v2) {
        v2.currentTime = v1.currentTime;
      }
      v1?.play().catch(() => {});
      v2?.play().catch(() => {});
      setIsPlaying(true);
    }
  };

  useEffect(() => {
    if (!showGalleryPicker) return;
    const onKeyDown = (e: KeyboardEvent) => {
      if (e.key === "Escape") {
        setShowGalleryPicker(false);
      }
    };
    window.addEventListener("keydown", onKeyDown);
    return () => window.removeEventListener("keydown", onKeyDown);
  }, [showGalleryPicker]);

  const handleSeek = (t: number) => {
    setCurrentTime(t);
    if (origVideoRef.current) origVideoRef.current.currentTime = t;
    if (resVideoRef.current) resVideoRef.current.currentTime = t;
  };

  const updateSplitFromClientX = (clientX: number) => {
    const el = splitContainerRef.current;
    if (!el) return;
    const rect = el.getBoundingClientRect();
    if (rect.width <= 0) return;
    const pct = ((clientX - rect.left) / rect.width) * 100;
    setSplitPercent(Math.max(2, Math.min(98, pct)));
  };

  const sourceSrc = sourcePath ? convertFileSrc(sourcePath) : "";
  const resultSrc = resultPath ? convertFileSrc(resultPath) : "";

  const targetDimsText = (() => {
    const isPortrait = (sourceInfo?.height ?? 0) > (sourceInfo?.width ?? 1);
    if (targetRes === "2k") return isPortrait ? "1440×2560 (2K)" : "2560×1440 (2K)";
    return isPortrait ? "1080×1920 (FullHD)" : "1920×1080 (FullHD)";
  })();

  // Onboarding install state
  if (!isInstalled) {
    return (
      <div className="flex-1 flex items-center justify-center p-8 overflow-y-auto bg-brand-black">
        <div className="max-w-xl w-full bg-brand-card border border-brand-border rounded-2xl p-7 space-y-5 shadow-2xl">
          <div className="flex items-start gap-4">
            <div className="w-12 h-12 rounded-xl bg-brand-accent/15 border border-brand-accent/40 flex items-center justify-center shrink-0">
              <Sparkles className="w-6 h-6 text-brand-accent" />
            </div>
            <div className="space-y-1">
              <h2 className="text-xl font-extrabold text-white tracking-tight">
                {t("video.remaster.title")}
              </h2>
              <p className="text-xs text-brand-muted leading-relaxed">
                {t("video.remaster.installIntroPrefix")} <strong className="text-white">Open-H3-Regenerate-2K</strong>:{" "}
                {t("video.remaster.installIntroMid")}{" "}
                <span className="text-brand-accent font-semibold">FullHD 1080p</span> {t("video.remaster.installIntroOr")}{" "}
                <span className="text-brand-accent font-semibold">2K (2560×1440)</span> {t("video.remaster.installIntroEnd")}
              </p>
            </div>
          </div>

          <div className="grid grid-cols-3 gap-2.5 text-xs">
            <div className="p-3 rounded-xl bg-brand-input/70 border border-brand-border">
              <div className="text-brand-muted text-[11px]">{t("video.remaster.statSizeLabel")}</div>
              <div className="text-white font-bold mt-0.5">{t("video.remaster.statSizeVal")}</div>
            </div>
            <div className="p-3 rounded-xl bg-brand-input/70 border border-brand-border">
              <div className="text-brand-muted text-[11px]">{t("video.remaster.statCompatLabel")}</div>
              <div className="text-white font-bold mt-0.5">{t("video.remaster.statCompatVal")}</div>
            </div>
            <div className="p-3 rounded-xl bg-brand-input/70 border border-brand-border">
              <div className="text-brand-muted text-[11px]">{t("video.remaster.statBaseLabel")}</div>
              <div className="text-white font-bold mt-0.5">MiniMax H3</div>
            </div>
          </div>

          {installError && (
            <div className="p-3 rounded-xl bg-red-500/10 border border-red-500/40 text-xs text-red-300 flex items-start gap-2">
              <AlertTriangle className="w-4 h-4 shrink-0 mt-0.5" />
              <span className="break-words">{installError}</span>
            </div>
          )}

          {isDownloadingModule ? (
            <div className="space-y-2 pt-1">
              <div className="flex items-center justify-between text-xs">
                <span className="text-white font-semibold truncate pr-2 flex items-center gap-2">
                  <Loader2 className="w-3.5 h-3.5 animate-spin text-brand-accent shrink-0" />
                  <span className="truncate">{downloadLabel || t("video.remaster.installingFallback")}</span>
                </span>
                <span className="font-mono text-brand-accent font-bold shrink-0">
                  {downloadPercent}%
                </span>
              </div>
              <div className="w-full h-2 rounded-full bg-brand-input overflow-hidden">
                <div
                  className="h-full bg-brand-accent transition-all duration-300"
                  style={{ width: `${downloadPercent}%` }}
                />
              </div>
            </div>
          ) : (
            <button
              type="button"
              onClick={handleInstallModule}
              className="w-full py-3 rounded-xl bg-brand-accent hover:bg-brand-accent-hover text-black font-extrabold text-sm transition-colors flex items-center justify-center gap-2 cursor-pointer"
            >
              <Download className="w-4 h-4" />
              <span>{t("video.remaster.installBtn")}</span>
            </button>
          )}
        </div>
      </div>
    );
  }

  return (
    <div className="flex-1 flex min-h-0 overflow-hidden bg-brand-black">
      {/* Left Settings Column */}
      <div className="w-[370px] shrink-0 border-r border-brand-border bg-brand-card flex flex-col min-h-0">
        <div className="px-4 py-3 border-b border-brand-border flex items-center justify-between">
          <div className="flex items-center gap-2">
            <Sparkles className="w-4 h-4 text-brand-accent" />
            <h2 className="text-sm font-extrabold text-white tracking-tight">{t("video.remaster.title")}</h2>
          </div>
          <span className="text-[10px] font-bold uppercase tracking-wider px-2 py-0.5 rounded bg-brand-accent/15 text-brand-accent border border-brand-accent/30">
            H3-Regen
          </span>
        </div>

        <div className="flex-1 overflow-y-auto p-4 space-y-4">
          {/* 1. Source Video Picker */}
          <div className="space-y-2">
            <label className="text-[11px] font-bold uppercase tracking-wider text-brand-muted block">
              {t("video.remaster.sourceHeading")}
            </label>
            <div className="grid grid-cols-2 gap-2">
              <button
                type="button"
                onClick={handlePickDiskVideo}
                disabled={isRunning}
                className="flex items-center justify-center gap-1.5 py-2 px-3 rounded-xl bg-brand-input hover:bg-brand-border border border-brand-border text-xs font-bold text-white transition-colors cursor-pointer disabled:opacity-50"
              >
                <Upload className="w-3.5 h-3.5 text-brand-accent" />
                <span>{t("video.remaster.fromDisk")}</span>
              </button>
              <button
                type="button"
                onClick={handleOpenGalleryPicker}
                disabled={isRunning}
                className="flex items-center justify-center gap-1.5 py-2 px-3 rounded-xl bg-brand-input hover:bg-brand-border border border-brand-border text-xs font-bold text-white transition-colors cursor-pointer disabled:opacity-50"
              >
                <Film className="w-3.5 h-3.5 text-brand-accent" />
                <span>{t("video.remaster.fromGallery")}</span>
              </button>
            </div>

            {sourcePath && (
              <div className="p-2.5 rounded-xl bg-brand-black/60 border border-brand-border space-y-1">
                <div className="flex items-center justify-between gap-2">
                  <span className="text-xs font-bold text-white truncate" title={sourcePath}>
                    {getFileName(sourcePath)}
                  </span>
                  {isInspecting && <Loader2 className="w-3.5 h-3.5 animate-spin text-brand-accent shrink-0" />}
                </div>
                {sourceInfo && (
                  <div className="flex flex-wrap items-center gap-x-2.5 gap-y-0.5 text-[11px] text-brand-muted font-mono">
                    <span>
                      {sourceInfo.width}×{sourceInfo.height}
                    </span>
                    <span>•</span>
                    <span>{formatDuration(sourceInfo.duration_sec, (s) => t("video.remaster.secShort", { s }))}</span>
                    <span>•</span>
                    <span>{sourceInfo.has_audio ? t("video.remaster.withAudio") : t("video.remaster.noAudio")}</span>
                  </div>
                )}
              </div>
            )}
          </div>

          {/* 2. Target Resolution */}
          <div className="space-y-2">
            <div className="flex items-center justify-between">
              <label className="text-[11px] font-bold uppercase tracking-wider text-brand-muted">
                {t("video.remaster.targetResHeading")}
              </label>
              <span className="text-[11px] font-mono text-brand-accent font-semibold">
                {targetDimsText}
              </span>
            </div>
            <div className="grid grid-cols-2 gap-2">
              <button
                type="button"
                disabled={isRunning}
                onClick={() => setTargetRes("1080p")}
                className={`p-2.5 rounded-xl border text-left transition-colors cursor-pointer disabled:opacity-50 ${
                  targetRes === "1080p"
                    ? "bg-brand-accent/15 border-brand-accent"
                    : "bg-brand-input border-brand-border hover:border-brand-muted"
                }`}
              >
                <div
                  className={`text-xs font-extrabold ${
                    targetRes === "1080p" ? "text-brand-accent" : "text-white"
                  }`}
                >
                  FullHD 1080p
                </div>
                <div className="text-[10px] text-brand-muted mt-0.5">
                  {t("video.remaster.res1080Sub")}
                </div>
              </button>
              <button
                type="button"
                disabled={isRunning}
                onClick={() => setTargetRes("2k")}
                className={`p-2.5 rounded-xl border text-left transition-colors cursor-pointer disabled:opacity-50 ${
                  targetRes === "2k"
                    ? "bg-brand-accent/15 border-brand-accent"
                    : "bg-brand-input border-brand-border hover:border-brand-muted"
                }`}
              >
                <div
                  className={`text-xs font-extrabold ${
                    targetRes === "2k" ? "text-brand-accent" : "text-white"
                  }`}
                >
                  2K (1440p)
                </div>
                <div className="text-[10px] text-brand-muted mt-0.5">
                  {t("video.remaster.res2kSub")}
                </div>
              </button>
            </div>
            {targetRes === "2k" && vramGb < 15 && (
              <div className="p-2 rounded-lg bg-amber-500/10 border border-amber-500/30 text-[11px] text-amber-200 flex items-start gap-1.5">
                <AlertTriangle className="w-3.5 h-3.5 shrink-0 mt-0.5 text-amber-400" />
                <span>
                  {t("video.remaster.vramWarn2k", { vram: Math.round(vramGb) })}
                </span>
              </div>
            )}
          </div>

          {/* 3. Detail Level Preset */}
          <div className="space-y-2">
            <label className="text-[11px] font-bold uppercase tracking-wider text-brand-muted block">
              {t("video.remaster.detailHeading")}
            </label>
            <div className="grid grid-cols-3 gap-1.5">
              {(
                [
                  { id: "gentle", title: t("video.remaster.detailGentleTitle"), sub: t("video.remaster.detailGentleSub") },
                  { id: "balanced", title: t("video.remaster.detailBalancedTitle"), sub: t("video.remaster.detailBalancedSub") },
                  { id: "max_detail", title: t("video.remaster.detailMaxTitle"), sub: t("video.remaster.detailMaxSub") },
                ] as const
              ).map((opt) => (
                <button
                  key={opt.id}
                  type="button"
                  disabled={isRunning}
                  onClick={() => setDetailPreset(opt.id)}
                  className={`p-2 rounded-xl border text-center transition-colors cursor-pointer disabled:opacity-50 ${
                    detailPreset === opt.id
                      ? "bg-brand-accent/15 border-brand-accent"
                      : "bg-brand-input border-brand-border hover:border-brand-muted"
                  }`}
                >
                  <div
                    className={`text-xs font-bold ${
                      detailPreset === opt.id ? "text-brand-accent" : "text-white"
                    }`}
                  >
                    {opt.title}
                  </div>
                  <div className="text-[10px] text-brand-muted mt-0.5 leading-tight">{opt.sub}</div>
                </button>
              ))}
            </div>
          </div>

          {/* 4. Preserve original audio */}
          <label className="flex items-center justify-between p-3 rounded-xl bg-brand-input/70 border border-brand-border cursor-pointer select-none">
            <div>
              <div className="text-xs font-bold text-white">{t("video.remaster.keepAudioTitle")}</div>
              <div className="text-[10px] text-brand-muted">
                {t("video.remaster.keepAudioSub")}
              </div>
            </div>
            <input
              type="checkbox"
              checked={preserveAudio}
              disabled={isRunning || (sourceInfo !== null && !sourceInfo.has_audio)}
              onChange={(e) => setPreserveAudio(e.target.checked)}
              className="w-4 h-4 accent-brand-accent cursor-pointer"
            />
          </label>

          {/* 4b. Fast Video Codec (INT8 VAE) */}
          <label
            className={`flex items-center justify-between p-3 rounded-xl border select-none ${
              !isVideoVaeInt8Installed
                ? "bg-brand-input/40 border-brand-border/60 opacity-70 cursor-not-allowed"
                : "bg-brand-input/70 border-brand-border cursor-pointer"
            }`}
            title={t("video.remaster.int8Tip")}
          >
            <div className="pr-2">
              <div className="text-xs font-bold text-white">{t("video.remaster.int8Title")}</div>
              <div className="text-[10px] text-brand-muted leading-snug">
                {!isVideoVaeInt8Installed
                  ? t("video.remaster.int8Missing")
                  : videoVaeInt8Enabled
                  ? t("video.remaster.int8On")
                  : t("video.remaster.int8Off")}
              </div>
            </div>
            <input
              type="checkbox"
              checked={Boolean(videoVaeInt8Enabled && isVideoVaeInt8Installed)}
              disabled={isRunning || !isVideoVaeInt8Installed}
              onChange={(e) => void onToggleVideoVaeInt8?.(e.target.checked)}
              className="w-4 h-4 accent-brand-accent cursor-pointer disabled:cursor-not-allowed"
            />
          </label>

          {/* 5. Collapsible scene description */}
          <div className="rounded-xl border border-brand-border bg-brand-input/40 overflow-hidden">
            <button
              type="button"
              onClick={() => setPromptOpen((v) => !v)}
              className="w-full px-3 py-2.5 flex items-center justify-between text-xs font-bold text-brand-muted hover:text-white transition-colors cursor-pointer"
            >
              <span className="flex items-center gap-1.5">
                <SlidersHorizontal className="w-3.5 h-3.5 text-brand-accent" />
                <span>{t("video.remaster.scenePromptLabel")}</span>
              </span>
              {promptOpen ? <ChevronUp className="w-4 h-4" /> : <ChevronDown className="w-4 h-4" />}
            </button>
            {promptOpen && (
              <div className="px-3 pb-3 space-y-1.5">
                <textarea
                  value={promptText}
                  onChange={(e) => setPromptText(e.target.value)}
                  disabled={isRunning}
                  rows={4}
                  placeholder={t("video.remaster.scenePromptPlaceholder")}
                  className="w-full rounded-lg bg-brand-black border border-brand-border p-2 text-xs text-white placeholder-brand-muted/60 focus:outline-none focus:border-brand-accent resize-y"
                />
                <p className="text-[10px] text-brand-muted">
                  {t("video.remaster.scenePromptHint")}
                </p>
              </div>
            )}
          </div>

          {runError && (
            <div className="p-3 rounded-xl bg-red-500/10 border border-red-500/40 text-xs text-red-300 flex items-start gap-2">
              <AlertTriangle className="w-4 h-4 shrink-0 mt-0.5" />
              <span className="break-words">{runError}</span>
            </div>
          )}
        </div>

        {/* Footer Action Bar */}
        <div className="p-4 border-t border-brand-border bg-brand-card space-y-2.5">
          {isRunning && (
            <div className="space-y-1.5">
              <div className="flex items-center justify-between text-[11px]">
                <span className="text-white font-semibold truncate pr-2">{progressPhase}</span>
                <span className="font-mono text-brand-accent font-bold shrink-0">
                  {progressPercent}% · {elapsedSec}{t("video.remaster.secSuffix")}
                </span>
              </div>
              <div className="w-full h-1.5 rounded-full bg-brand-input overflow-hidden">
                <div
                  className="h-full bg-brand-accent transition-all duration-300"
                  style={{ width: `${Math.max(4, progressPercent)}%` }}
                />
              </div>
            </div>
          )}

          {isRunning ? (
            <button
              type="button"
              onClick={handleStopRemaster}
              className="w-full py-2.5 rounded-xl bg-red-600/90 hover:bg-red-600 text-white font-extrabold text-xs transition-colors flex items-center justify-center gap-2 cursor-pointer"
            >
              <Square className="w-3.5 h-3.5 fill-current" />
              <span>{t("video.remaster.stopBtn")}</span>
            </button>
          ) : (
            <button
              type="button"
              onClick={handleStartRemaster}
              disabled={!sourcePath || isInspecting || isOtherBusy}
              title={
                isOtherBusy
                  ? t("video.remaster.busyTip")
                  : undefined
              }
              className="w-full py-3 rounded-xl bg-brand-accent hover:bg-brand-accent-hover text-black font-extrabold text-sm transition-colors flex items-center justify-center gap-2 cursor-pointer disabled:opacity-40 disabled:cursor-not-allowed"
            >
              <Sparkles className="w-4 h-4" />
              <span>{t("video.remaster.startBtn", { res: targetRes === "2k" ? "2K" : "1080p" })}</span>
            </button>
          )}
        </div>
      </div>

      {/* Right Preview / Before-After Area */}
      <div className="flex-1 flex flex-col min-w-0 min-h-0 p-5 gap-4">
        {/* Top Mode Bar */}
        <div className="flex items-center justify-between gap-3 flex-wrap">
          <div className="flex items-center gap-1.5 bg-brand-card border border-brand-border rounded-xl p-1">
            <button
              type="button"
              onClick={() => setCompareMode("original")}
              disabled={!sourcePath}
              className={`px-3 py-1.5 rounded-lg text-xs font-bold transition-colors cursor-pointer disabled:opacity-40 ${
                compareMode === "original"
                  ? "bg-brand-accent text-black"
                  : "text-brand-muted hover:text-white"
              }`}
            >
              {t("video.remaster.tabOriginal")}
            </button>
            <button
              type="button"
              onClick={() => setCompareMode("result")}
              disabled={!resultPath}
              className={`px-3 py-1.5 rounded-lg text-xs font-bold transition-colors cursor-pointer disabled:opacity-40 ${
                compareMode === "result"
                  ? "bg-brand-accent text-black"
                  : "text-brand-muted hover:text-white"
              }`}
            >
              {t("video.remaster.tabResult")}
            </button>
            <button
              type="button"
              onClick={() => setCompareMode("split")}
              disabled={!resultPath}
              className={`px-3 py-1.5 rounded-lg text-xs font-bold transition-colors flex items-center gap-1.5 cursor-pointer disabled:opacity-40 ${
                compareMode === "split"
                  ? "bg-brand-accent text-black"
                  : "text-brand-muted hover:text-white"
              }`}
            >
              <Columns2 className="w-3.5 h-3.5" />
              <span>{t("video.remaster.tabSplit")}</span>
            </button>
          </div>

          {resultPath && (
            <div className="flex items-center gap-2">
              <span className="text-xs font-bold text-emerald-400 flex items-center gap-1">
                <CheckCircle2 className="w-4 h-4" />
                <span>{t("video.remaster.savedBadge")}</span>
              </span>
              <button
                type="button"
                onClick={() => openAssetInExplorer(resultPath)}
                className="px-3 py-1.5 rounded-lg bg-brand-card hover:bg-brand-input border border-brand-border text-xs font-bold text-white flex items-center gap-1.5 cursor-pointer"
              >
                <FolderOpen className="w-3.5 h-3.5 text-brand-accent" />
                <span>{t("video.remaster.openFolder")}</span>
              </button>
              {onOpenGallery && (
                <button
                  type="button"
                  onClick={onOpenGallery}
                  className="px-3 py-1.5 rounded-lg bg-brand-card hover:bg-brand-input border border-brand-border text-xs font-bold text-white flex items-center gap-1.5 cursor-pointer"
                >
                  <ExternalLink className="w-3.5 h-3.5 text-brand-accent" />
                  <span>{t("video.remaster.toGallery")}</span>
                </button>
              )}
            </div>
          )}
        </div>

        {/* Main Viewport */}
        <div
          onDragEnter={(e) => {
            e.preventDefault();
            e.stopPropagation();
            if (!isRunning && !isDragOverVideo) setIsDragOverVideo(true);
          }}
          onDragOver={(e) => {
            e.preventDefault();
            e.stopPropagation();
            if (e.dataTransfer) e.dataTransfer.dropEffect = "copy";
            if (!isRunning && !isDragOverVideo) setIsDragOverVideo(true);
          }}
          onDragLeave={(e) => {
            if (e.currentTarget.contains(e.relatedTarget as Node)) return;
            if (isDragOverVideo) setIsDragOverVideo(false);
          }}
          onDrop={async (e) => {
            e.preventDefault();
            e.stopPropagation();
            setIsDragOverVideo(false);
            if (isRunning) return;
            const file = e.dataTransfer.files?.[0];
            if (file) await handleDropVideoFile(file);
          }}
          className={`flex-1 min-h-0 rounded-2xl bg-brand-card border flex items-center justify-center overflow-hidden p-4 relative transition-colors ${
            isDragOverVideo
              ? "border-brand-accent ring-2 ring-brand-accent/40 bg-brand-accent/5"
              : "border-brand-border"
          }`}
        >
          {isDragOverVideo && (
            <div className="pointer-events-none absolute inset-0 z-30 flex items-center justify-center bg-black/60 backdrop-blur-xs">
              <div className="px-4 py-2 rounded-xl border border-brand-accent bg-brand-card text-sm font-bold text-brand-accent shadow-lg">
                {t("video.remaster.dropOverlay")}
              </div>
            </div>
          )}
          {!sourcePath ? (
            <div className="text-center space-y-3 max-w-md">
              <div className="w-14 h-14 mx-auto rounded-2xl bg-brand-input border border-brand-border flex items-center justify-center">
                <Sparkles className="w-7 h-7 text-brand-accent" />
              </div>
              <h3 className="text-base font-extrabold text-white">{t("video.remaster.emptyTitle")}</h3>
              <p className="text-xs text-brand-muted leading-relaxed">
                {t("video.remaster.emptyDesc")}
              </p>
              <div className="flex items-center justify-center gap-2 pt-1">
                <button
                  type="button"
                  onClick={handleOpenGalleryPicker}
                  className="px-4 py-2 rounded-xl bg-brand-accent hover:bg-brand-accent-hover text-black font-extrabold text-xs cursor-pointer"
                >
                  {t("video.remaster.pickFromGalleryBtn")}
                </button>
                <button
                  type="button"
                  onClick={handlePickDiskVideo}
                  className="px-4 py-2 rounded-xl bg-brand-input hover:bg-brand-border border border-brand-border text-white font-bold text-xs cursor-pointer"
                >
                  {t("video.remaster.openFromDiskBtn")}
                </button>
              </div>
            </div>
          ) : compareMode === "split" && resultPath ? (
            <div
              ref={splitContainerRef}
              onPointerDown={(e) => {
                e.currentTarget.setPointerCapture(e.pointerId);
                setIsDraggingSplit(true);
                updateSplitFromClientX(e.clientX);
              }}
              onPointerMove={(e) => {
                if (!isDraggingSplit) return;
                updateSplitFromClientX(e.clientX);
              }}
              onPointerUp={(e) => {
                if (isDraggingSplit) {
                  e.currentTarget.releasePointerCapture(e.pointerId);
                  setIsDraggingSplit(false);
                }
              }}
              onPointerCancel={() => setIsDraggingSplit(false)}
              className="relative w-full h-full bg-black rounded-xl overflow-hidden border border-brand-border select-none cursor-ew-resize"
              title={t("video.remaster.splitTitle")}
            >
              {/* Bottom layer: AFTER (Remaster 2K) */}
              <video
                ref={resVideoRef}
                src={resultSrc}
                muted={isMuted}
                playsInline
                loop
                className="absolute inset-0 w-full h-full object-contain pointer-events-none"
              />

              {/* Top layer: BEFORE (Original), clipped to left of divider */}
              <video
                ref={origVideoRef}
                src={sourceSrc}
                muted
                playsInline
                loop
                onPlay={() => {
                  const v2 = resVideoRef.current;
                  if (v2 && v2.paused) {
                    v2.currentTime = origVideoRef.current?.currentTime ?? 0;
                    v2.play().catch(() => {});
                  }
                  setIsPlaying(true);
                }}
                onPause={() => {
                  resVideoRef.current?.pause();
                  setIsPlaying(false);
                }}
                onTimeUpdate={(e) => {
                  const t = e.currentTarget.currentTime;
                  setCurrentTime(t);
                  const v2 = resVideoRef.current;
                  if (v2 && Math.abs(v2.currentTime - t) > 0.15) {
                    v2.currentTime = t;
                  }
                }}
                onLoadedMetadata={(e) => setDuration(e.currentTarget.duration || 0)}
                style={{ clipPath: `inset(0 ${100 - splitPercent}% 0 0)` }}
                className="absolute inset-0 w-full h-full object-contain pointer-events-none"
              />

              {/* Corner badges */}
              <div className="absolute top-3 left-3 px-2.5 py-1 rounded-lg bg-black/75 border border-brand-border text-[11px] font-bold text-white pointer-events-none">
                {t("video.remaster.beforeBadge", { res: sourceInfo ? `${sourceInfo.width}×${sourceInfo.height}` : t("video.remaster.beforeOriginal") })}
              </div>
              <div className="absolute top-3 right-3 px-2.5 py-1 rounded-lg bg-black/75 border border-brand-accent/60 text-[11px] font-bold text-brand-accent pointer-events-none">
                {t("video.remaster.afterBadge", { res: targetDimsText })}
              </div>

              {/* Draggable vertical divider line + center handle */}
              <div
                style={{ left: `${splitPercent}%` }}
                className="absolute top-0 bottom-0 -translate-x-1/2 w-0.5 bg-brand-accent shadow-[0_0_12px_rgba(0,0,0,0.9)] pointer-events-none"
              >
                <div className="absolute top-1/2 left-1/2 -translate-x-1/2 -translate-y-1/2 w-9 h-9 rounded-full bg-brand-accent text-black shadow-xl border-2 border-black flex items-center justify-center font-black text-xs">
                  ◀▶
                </div>
              </div>
            </div>
          ) : (
            <video
              ref={compareMode === "result" ? resVideoRef : origVideoRef}
              key={compareMode === "result" ? resultSrc : sourceSrc}
              src={compareMode === "result" && resultSrc ? resultSrc : sourceSrc}
              muted={isMuted}
              playsInline
              loop
              onTimeUpdate={(e) => setCurrentTime(e.currentTarget.currentTime)}
              onLoadedMetadata={(e) => setDuration(e.currentTarget.duration || 0)}
              onPlay={() => setIsPlaying(true)}
              onPause={() => setIsPlaying(false)}
              className="max-w-full max-h-full rounded-xl object-contain bg-black"
            />
          )}
        </div>

        {/* Synchronized Playback Scrubber */}
        {sourcePath && (
          <div className="px-4 py-2.5 rounded-xl bg-brand-card border border-brand-border flex items-center gap-3">
            <button
              type="button"
              onClick={togglePlay}
              className="w-8 h-8 rounded-lg bg-brand-accent hover:bg-brand-accent-hover text-black flex items-center justify-center cursor-pointer shrink-0"
              title={isPlaying ? t("video.remaster.pause") : t("video.remaster.play")}
            >
              {isPlaying ? <Pause className="w-4 h-4" /> : <Play className="w-4 h-4 ml-0.5" />}
            </button>
            <input
              type="range"
              min={0}
              max={duration || 1}
              step={0.05}
              value={Math.min(currentTime, duration || 1)}
              onChange={(e) => handleSeek(parseFloat(e.target.value))}
              className="flex-1 accent-brand-accent cursor-pointer"
            />
            <span className="text-[11px] font-mono text-brand-muted w-20 text-right shrink-0">
              {currentTime.toFixed(1)} / {duration.toFixed(1)}{t("video.remaster.secSuffix")}
            </span>
            <button
              type="button"
              onClick={() => setIsMuted((m) => !m)}
              className="p-1.5 rounded-lg bg-brand-input text-brand-muted hover:text-white cursor-pointer"
              title={isMuted ? t("video.remaster.unmute") : t("video.remaster.mute")}
            >
              {isMuted ? <VolumeX className="w-4 h-4" /> : <Volume2 className="w-4 h-4" />}
            </button>
          </div>
        )}
      </div>

      {/* Shared Gallery Video Picker Modal */}
      <AssetPickerModal
        isOpen={showGalleryPicker}
        onClose={() => setShowGalleryPicker(false)}
        workspacePath={workspacePath}
        initialCategory="video"
        title={t("video.remaster.pickerTitle")}
        onSelectAsset={(asset) => {
          if (asset.path) {
            loadSourceVideo(asset.path);
          }
        }}
      />
    </div>
  );
};
