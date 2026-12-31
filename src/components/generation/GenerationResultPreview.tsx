import React, { useState, useRef, useEffect } from "react";
import {
  FolderOpen,
  Star,
  Scissors,
  Film,
  Layers,
  Dices,
  Maximize2,
  X,
  Check,
  Copy,
  Sparkles,
  ImageOff,
  Play,
  Pause,
  RotateCcw,
  Volume2,
  VolumeX,
  Loader2,
  Users,
  UserCheck,
  Focus,
} from "lucide-react";
import { convertFileSrc, getCharacterSheetPanels } from "../../utils/tauri";
import type { CharacterSheetPanel, CharacterSheetPanelsResponse } from "../../types/generation";
import { UpscalePopoverButton } from "./UpscalePopoverButton";
import {
  VideoUpscalePopoverButton,
  type VideoUpscaleMethod,
  type VideoUpscaleTarget,
} from "./VideoUpscalePopoverButton";
import { useI18n } from "../../i18n";

export interface SessionFrame {
  id: string;
  url: string;
  filePath?: string;
  assetId?: string;
  isFavorite?: boolean;
  prompt?: string;
  seed?: number;
  width?: number;
  height?: number;
  isCharacterSheet?: boolean;
  isVideo?: boolean;
  engineLabel?: string;
  duration?: number;
  createdAt?: string;
  hasAlpha?: boolean;
}

export const isFrameVideo = (frame: SessionFrame): boolean => {
  if (frame.isVideo !== undefined) return frame.isVideo;
  const target = (frame.filePath || frame.url || "").toLowerCase();
  return (
    target.endsWith(".mp4") ||
    target.endsWith(".webm") ||
    target.startsWith("data:video/") ||
    target.includes("commondatastorage.googleapis.com")
  );
};

function formatDuration(sec: number): string {
  if (!sec || isNaN(sec)) return "0:00";
  const m = Math.floor(sec / 60);
  const s = Math.floor(sec % 60);
  return `${m}:${s < 10 ? "0" : ""}${s}`;
}

interface GenerationResultPreviewProps {
  currentFrame: SessionFrame | null;
  sessionFrames: SessionFrame[];
  activeEngineLabel?: string;
  onSelectFrame: (frame: SessionFrame) => void;
  onOpenInExplorer?: (filePath: string) => void;
  onToggleFavorite?: (frame: SessionFrame) => Promise<void> | void;
  onSendToEdit?: (imageUrl: string, filePath?: string) => void;
  onSendToVideoI2V?: (imageUrl: string, filePath?: string) => void;
  onSendToVideoRef2VA?: (imageUrl: string, filePath?: string) => void;
  onRetryWithNewSeed?: () => void;
  onExtractLastFrameAndContinueI2V?: (videoPath?: string) => Promise<void> | void;
  onClearCanvas?: () => void;
  onUpscaleFrame?: (
    frame: SessionFrame,
    scale: 2 | 4,
    method: "nomos" | "seedvr2"
  ) => Promise<void> | void;
  onRefineDetailsFrame?: (frame: SessionFrame) => Promise<void> | void;
  onSendToRestoreFrame?: (frame: SessionFrame) => void;
  onUpscaleVideoFrame?: (
    frame: SessionFrame,
    method: VideoUpscaleMethod,
    targetPreset: VideoUpscaleTarget
  ) => Promise<void> | void;
  onSendToRemaster2k?: (videoPath: string) => void;
  onSendToCharSwap?: (videoPath: string) => void;
  workspacePath?: string;
  onSendPanelsToVideoRef2VA?: (panels: CharacterSheetPanel[], append?: boolean) => void;
  onSaveAsCharacter?: (frame: SessionFrame, panels?: CharacterSheetPanel[]) => void;
  isSeedvr2Installed?: boolean;
  isRtxVsrInstalled?: boolean;
  supportsRtxVsr?: boolean;
  compact?: boolean;
  hideSendToEdit?: boolean;
  isGenerationBusy?: boolean;
}

const ThumbnailItem: React.FC<{
  frame: SessionFrame;
  isSelected: boolean;
  onSelectFrame: (frame: SessionFrame) => void;
}> = ({ frame, isSelected, onSelectFrame }) => {
  const { t } = useI18n();
  const [thumbError, setThumbError] = useState(false);
  const thumbSrc = convertFileSrc(frame.url || frame.filePath || "");
  const isVid = isFrameVideo(frame);

  return (
    <button
      onClick={() => onSelectFrame(frame)}
      className={`relative w-16 h-14 rounded-lg overflow-hidden border-2 shrink-0 transition-all group/item ${
        isSelected
          ? "border-brand-accent ring-2 ring-brand-accent/30 shadow-md"
          : "border-brand-border hover:border-brand-muted opacity-70 hover:opacity-100"
      }`}
      title={
        frame.prompt ||
        (isVid ? t("prompt.preview.sessionVideoTitle") : t("prompt.preview.sessionFrameTitle"))
      }
    >
      {thumbError ? (
        <div className="w-full h-full bg-brand-input flex items-center justify-center text-brand-muted">
          {isVid ? (
            <Film className="w-4 h-4 opacity-50 text-brand-muted" />
          ) : (
            <ImageOff className="w-4 h-4 opacity-50 text-brand-muted" />
          )}
        </div>
      ) : isVid ? (
        <div className="w-full h-full relative bg-brand-black flex items-center justify-center">
          <video
            src={thumbSrc}
            muted
            preload="metadata"
            className="w-full h-full object-cover"
            onError={() => setThumbError(true)}
          />
          <div className="absolute inset-0 bg-black/25 flex items-center justify-center">
            <div className="w-5 h-5 rounded-full bg-black/70 flex items-center justify-center text-brand-accent">
              <Play className="w-2.5 h-2.5 fill-brand-accent ml-0.5" />
            </div>
          </div>
        </div>
      ) : (
        <img
          src={thumbSrc}
          alt={t("prompt.preview.frameAlt")}
          onError={() => setThumbError(true)}
          className={`w-full h-full object-cover ${frame.hasAlpha ? "xaxix-checkerboard" : ""}`}
        />
      )}
      {frame.isFavorite && (
        <div className="absolute top-0.5 right-0.5 p-0.5 bg-black/70 rounded-full z-10">
          <Star className="w-2.5 h-2.5 fill-amber-400 text-amber-400" />
        </div>
      )}
      {frame.isCharacterSheet && (
        <div className="absolute bottom-0 inset-x-0 bg-brand-accent/90 text-black text-[11px] font-extrabold text-center leading-tight z-10">
          {t("prompt.preview.badgeSheet")}
        </div>
      )}
      {isVid && (
        <div className="absolute bottom-0 inset-x-0 bg-brand-black/90 text-brand-accent text-[11px] font-mono font-bold text-center leading-tight z-10">
          {frame.duration
            ? t("prompt.preview.secShort", { sec: frame.duration })
            : t("prompt.preview.badgeVideo")}
        </div>
      )}
    </button>
  );
};

export const GenerationResultPreview: React.FC<GenerationResultPreviewProps> = ({
  currentFrame,
  sessionFrames,
  activeEngineLabel,
  onSelectFrame,
  onOpenInExplorer,
  onToggleFavorite,
  onSendToEdit,
  onSendToVideoI2V,
  onSendToVideoRef2VA,
  onRetryWithNewSeed,
  onExtractLastFrameAndContinueI2V,
  onClearCanvas,
  onUpscaleFrame,
  onRefineDetailsFrame,
  onSendToRestoreFrame,
  onUpscaleVideoFrame,
  onSendToRemaster2k,
  onSendToCharSwap,
  workspacePath,
  onSendPanelsToVideoRef2VA,
  onSaveAsCharacter,
  isSeedvr2Installed = true,
  isRtxVsrInstalled = false,
  supportsRtxVsr = false,
  compact = false,
  hideSendToEdit = false,
  isGenerationBusy = false,
}) => {
  const { t } = useI18n();
  const [isFullscreen, setIsFullscreen] = useState(false);
  const [favoriteLoading, setFavoriteLoading] = useState(false);
  const [copiedNotification, setCopiedNotification] = useState(false);
  const [imageError, setImageError] = useState(false);

  const isVideo = currentFrame ? isFrameVideo(currentFrame) : false;
  const videoRef = useRef<HTMLVideoElement>(null);
  const fullscreenVideoRef = useRef<HTMLVideoElement>(null);
  const [isPlaying, setIsPlaying] = useState(true);
  const [isLooping, setIsLooping] = useState(true);
  const [isMuted, setIsMuted] = useState(true);
  const [volume, setVolume] = useState(0.8);
  const [currentTime, setCurrentTime] = useState(0);
  const [duration, setDuration] = useState(currentFrame?.duration || 0);
  const [isExtracting, setIsExtracting] = useState(false);
  const [sheetPanelsResp, setSheetPanelsResp] = useState<CharacterSheetPanelsResponse | null>(null);
  const [selectedPanelKeys, setSelectedPanelKeys] = useState<Set<string>>(new Set());
  const [loadingPanels, setLoadingPanels] = useState(false);

  useEffect(() => {
    setImageError(false);
    setCurrentTime(0);
    setIsPlaying(true);
    if (currentFrame?.duration) {
      setDuration(currentFrame.duration);
    }
  }, [currentFrame?.id, currentFrame?.url, currentFrame?.filePath]);

  const sheetTarget = currentFrame?.filePath || currentFrame?.url || "";
  const isSheetFrame = Boolean(
    currentFrame?.isCharacterSheet && !isVideo && workspacePath && sheetTarget
  );

  useEffect(() => {
    if (!isSheetFrame || !workspacePath || !sheetTarget) {
      setSheetPanelsResp(null);
      setSelectedPanelKeys(new Set());
      return;
    }
    let cancelled = false;
    setLoadingPanels(true);
    void getCharacterSheetPanels(workspacePath, sheetTarget)
      .then((resp) => {
        if (cancelled) return;
        setSheetPanelsResp(resp);
        setSelectedPanelKeys(
          new Set(resp.panels.map((p, idx) => `${p.order}_${p.role}_${idx}`))
        );
      })
      .catch(() => {
        if (!cancelled) setSheetPanelsResp(null);
      })
      .finally(() => {
        if (!cancelled) setLoadingPanels(false);
      });
    return () => {
      cancelled = true;
    };
  }, [isSheetFrame, workspacePath, sheetTarget]);

  useEffect(() => {
    if (!isFullscreen) return;
    const onKeyDown = (e: KeyboardEvent) => {
      if (e.key === "Escape") {
        setIsFullscreen(false);
      }
    };
    window.addEventListener("keydown", onKeyDown);
    return () => window.removeEventListener("keydown", onKeyDown);
  }, [isFullscreen]);

  if (!currentFrame) {
    return null;
  }

  const displaySrc = convertFileSrc(currentFrame.url || currentFrame.filePath || "");

  const togglePlayPause = () => {
    if (!videoRef.current) return;
    if (videoRef.current.paused) {
      videoRef.current.play().catch(() => {});
      setIsPlaying(true);
    } else {
      videoRef.current.pause();
      setIsPlaying(false);
    }
  };

  const handleVolumeChange = (newVol: number) => {
    setVolume(newVol);
    if (videoRef.current) {
      videoRef.current.volume = newVol;
      if (newVol > 0 && isMuted) {
        setIsMuted(false);
        videoRef.current.muted = false;
      }
    }
  };

  const toggleMute = () => {
    if (!videoRef.current) return;
    const nextMuted = !isMuted;
    setIsMuted(nextMuted);
    videoRef.current.muted = nextMuted;
    if (!nextMuted && videoRef.current.volume === 0) {
      videoRef.current.volume = volume || 0.8;
    }
  };

  const handleExtractLastFrame = async () => {
    if (!onExtractLastFrameAndContinueI2V) return;
    const path = currentFrame.filePath || currentFrame.url;
    if (!path) return;
    setIsExtracting(true);
    try {
      await onExtractLastFrameAndContinueI2V(path);
    } finally {
      setIsExtracting(false);
    }
  };

  const handleFavoriteClick = async () => {
    if (!onToggleFavorite) return;
    setFavoriteLoading(true);
    try {
      await onToggleFavorite(currentFrame);
    } finally {
      setFavoriteLoading(false);
    }
  };

  const handleCopyLink = () => {
    if (currentFrame.filePath) {
      navigator.clipboard.writeText(currentFrame.filePath);
      setCopiedNotification(true);
      setTimeout(() => setCopiedNotification(false), 2000);
    }
  };

  return (
    <div className="flex-1 min-h-0 flex flex-col h-full overflow-hidden select-none">
      {/* Top Action Toolbar */}
      <div className="h-12 border-b border-brand-border bg-brand-card/90 px-4 flex items-center justify-between shrink-0 backdrop-blur">
        <div className="flex items-center space-x-2">
          {isVideo ? (
            <span className="px-2.5 py-1 bg-brand-accent text-black font-extrabold text-[11px] rounded-md flex items-center space-x-1.5 shadow-sm">
              <Film className="w-3.5 h-3.5" />
              <span>{t("prompt.preview.headerVideoBadge")}</span>
            </span>
          ) : currentFrame.isCharacterSheet ? (
            <span className="px-2.5 py-1 bg-brand-accent text-black font-extrabold text-[11px] rounded-md flex items-center space-x-1.5 shadow-sm">
              <Layers className="w-3.5 h-3.5" />
              <span>
                {t("prompt.preview.headerSheetBadge")}
                {currentFrame.engineLabel || activeEngineLabel
                  ? ` · ${currentFrame.engineLabel || activeEngineLabel}`
                  : ""}
              </span>
            </span>
          ) : (
            <span className="px-2.5 py-1 bg-brand-input font-bold text-[11px] rounded-md border flex items-center space-x-1 text-brand-accent border-brand-accent/30 whitespace-nowrap shrink-0">
              <Sparkles className="w-3.5 h-3.5 shrink-0" />
              <span>{currentFrame.engineLabel || activeEngineLabel || "FLUX.2 klein 9B"}</span>
            </span>
          )}

          {currentFrame.duration !== undefined && currentFrame.duration !== null && (
            <span className="text-[11px] font-mono text-brand-accent bg-brand-black px-2 py-0.5 rounded border border-brand-border font-bold">
              {t("prompt.preview.secSpaced", { sec: currentFrame.duration })}
            </span>
          )}

          {currentFrame.seed !== undefined && (
            <span className="text-[11px] font-mono text-brand-muted bg-brand-black px-2 py-0.5 rounded border border-brand-border whitespace-nowrap">
              {t("prompt.preview.seedLabel", { seed: currentFrame.seed })}
            </span>
          )}

          {currentFrame.width && currentFrame.height && (
            <span className="text-[11px] font-mono text-brand-muted whitespace-nowrap">
              {currentFrame.width}×{currentFrame.height}
            </span>
          )}
        </div>

        {/* 1-Click Fast Action Buttons */}
        <div className="flex items-center space-x-1 shrink-0">
          {/* Favorite Toggle */}
          <button
            type="button"
            onClick={handleFavoriteClick}
            disabled={favoriteLoading}
            className={`flex items-center space-x-1.5 ${
              compact ? "p-1.5" : "px-3 py-1.5"
            } rounded-lg text-xs font-semibold border transition-all whitespace-nowrap ${
              currentFrame.isFavorite
                ? "bg-brand-accent/15 text-brand-accent border-brand-accent/50 shadow-sm"
                : "bg-brand-input text-brand-muted border-brand-border hover:text-white hover:border-brand-muted"
            }`}
            title={
              currentFrame.isFavorite
                ? t("prompt.preview.favTitleActive")
                : t("prompt.preview.favTitleInactive")
            }
          >
            <Star
              className={`w-3.5 h-3.5 ${
                currentFrame.isFavorite ? "fill-brand-accent text-brand-accent" : ""
              }`}
            />
            {!compact && (
              <span>
                {currentFrame.isFavorite
                  ? t("prompt.preview.favActive")
                  : t("prompt.preview.favInactive")}
              </span>
            )}
          </button>

          {/* Open in Windows Explorer */}
          {currentFrame.filePath && onOpenInExplorer && (
            <button
              type="button"
              onClick={() => onOpenInExplorer(currentFrame.filePath!)}
              className={`flex items-center space-x-1.5 ${
                compact ? "p-1.5" : "px-3 py-1.5"
              } bg-brand-input hover:bg-brand-border text-white rounded-lg text-xs font-semibold border border-brand-border transition-colors whitespace-nowrap`}
              title={t("prompt.preview.openFolderTitle")}
            >
              <FolderOpen className="w-3.5 h-3.5 text-brand-accent" />
              {!compact && <span>{t("prompt.preview.openFolder")}</span>}
            </button>
          )}

          {/* Fullscreen Button */}
          <button
            type="button"
            onClick={() => setIsFullscreen(true)}
            className="p-1.5 bg-brand-input hover:bg-brand-border text-brand-muted hover:text-white rounded-lg border border-brand-border transition-colors"
            title={t("prompt.preview.fullscreen")}
            aria-label={t("prompt.preview.fullscreen")}
          >
            <Maximize2 className="w-4 h-4" />
          </button>

          {/* Copy Path Button */}
          <button
            type="button"
            onClick={handleCopyLink}
            className="p-1.5 bg-brand-input hover:bg-brand-border text-brand-muted hover:text-white rounded-lg border border-brand-border transition-colors"
            title={t("prompt.preview.copyPath")}
            aria-label={t("prompt.preview.copyPath")}
          >
            <Copy className="w-4 h-4" />
          </button>

          {/* Clear Canvas Button */}
          {onClearCanvas && !compact && (
            <button
              type="button"
              onClick={onClearCanvas}
              className="flex items-center space-x-1 px-2.5 py-1.5 bg-brand-input hover:bg-rose-500/15 text-brand-muted hover:text-rose-300 rounded-lg text-xs font-semibold border border-brand-border hover:border-rose-500/40 transition-colors whitespace-nowrap"
              title={t("prompt.preview.clearCanvasTitle")}
              aria-label={t("prompt.preview.clearCanvasAria")}
            >
              <X className="w-3.5 h-3.5" />
              <span>{t("prompt.preview.clear")}</span>
            </button>
          )}
        </div>
      </div>

      {/* Main Preview Center Area */}
      <div className="flex-1 min-h-0 bg-brand-black/95 flex items-center justify-center p-3 relative overflow-hidden group">
        <div className="w-full h-full min-h-0 flex items-center justify-center relative">
          {imageError ? (
            <div className="w-[512px] h-[384px] max-w-full max-h-[calc(100vh-280px)] rounded-xl border border-dashed border-brand-border bg-brand-card/50 flex flex-col items-center justify-center p-6 text-center space-y-3 shadow-inner">
              <div className="w-14 h-14 rounded-full bg-brand-input flex items-center justify-center text-brand-muted border border-brand-border/60">
                {isVideo ? (
                  <Film className="w-7 h-7 text-brand-muted/70" />
                ) : (
                  <ImageOff className="w-7 h-7 text-brand-muted/70" />
                )}
              </div>
              <div className="space-y-1">
                <p className="text-xs font-semibold text-white">
                  {isVideo
                    ? t("prompt.preview.loadVideoError")
                    : t("prompt.preview.loadImageError")}
                </p>
                <p className="text-[11px] text-brand-muted max-w-xs truncate">
                  {currentFrame.filePath ||
                    currentFrame.url ||
                    t("prompt.preview.fileUnavailable")}
                </p>
              </div>
            </div>
          ) : isVideo ? (
            <div className="relative flex flex-col items-center justify-center w-full h-full min-h-0">
              <video
                ref={videoRef}
                src={displaySrc}
                autoPlay
                loop={isLooping}
                muted={isMuted}
                playsInline
                onTimeUpdate={() => {
                  if (videoRef.current) setCurrentTime(videoRef.current.currentTime);
                }}
                onLoadedMetadata={() => {
                  if (videoRef.current) {
                    setDuration(videoRef.current.duration || currentFrame.duration || 0);
                    videoRef.current.volume = isMuted ? 0 : volume;
                  }
                }}
                onPlay={() => setIsPlaying(true)}
                onPause={() => setIsPlaying(false)}
                onError={() => setImageError(true)}
                className="flex-1 min-h-0 max-h-full max-w-full object-contain rounded-xl shadow-2xl border border-brand-border/60"
              />

              {/* Video Playback Bar */}
              <div className="mt-3 flex items-center space-x-3 bg-brand-card/90 px-3 py-1.5 rounded-xl border border-brand-border backdrop-blur shadow-lg">
                <button
                  onClick={togglePlayPause}
                  className="p-1 hover:text-brand-accent transition-colors"
                  title={isPlaying ? t("prompt.preview.pause") : t("prompt.preview.play")}
                >
                  {isPlaying ? (
                    <Pause className="w-4 h-4 text-white" />
                  ) : (
                    <Play className="w-4 h-4 fill-white text-white ml-0.5" />
                  )}
                </button>

                <span className="text-[11px] font-mono text-brand-muted min-w-[70px]">
                  {formatDuration(currentTime)} / {formatDuration(duration)}
                </span>

                <input
                  type="range"
                  min={0}
                  max={duration || 100}
                  step={0.1}
                  value={currentTime}
                  onChange={(e) => {
                    const t = parseFloat(e.target.value);
                    if (videoRef.current) videoRef.current.currentTime = t;
                    setCurrentTime(t);
                  }}
                  className="w-32 h-1 accent-brand-accent cursor-pointer bg-brand-input rounded"
                />

                {/* Loop Toggle */}
                <button
                  onClick={() => setIsLooping(!isLooping)}
                  className={`p-1 rounded transition-colors ${
                    isLooping ? "text-brand-accent font-bold" : "text-brand-muted hover:text-white"
                  }`}
                  title={isLooping ? t("prompt.preview.loopOn") : t("prompt.preview.loopOff")}
                >
                  <RotateCcw className="w-3.5 h-3.5" />
                </button>

                {/* Volume / Mute */}
                <div className="flex items-center space-x-1.5 border-l border-brand-border/60 pl-2">
                  <button
                    onClick={toggleMute}
                    className="p-1 text-brand-muted hover:text-white transition-colors"
                    title={isMuted ? t("prompt.preview.unmute") : t("prompt.preview.mute")}
                  >
                    {isMuted || volume === 0 ? (
                      <VolumeX className="w-4 h-4 text-red-400" />
                    ) : (
                      <Volume2 className="w-4 h-4" />
                    )}
                  </button>
                  <input
                    type="range"
                    min={0}
                    max={1}
                    step={0.05}
                    value={isMuted ? 0 : volume}
                    onChange={(e) => handleVolumeChange(parseFloat(e.target.value))}
                    className="w-16 h-1 accent-brand-accent cursor-pointer bg-brand-input rounded"
                    title={t("prompt.preview.volumeTitle", {
                      pct: Math.round((isMuted ? 0 : volume) * 100),
                    })}
                  />
                </div>
              </div>
            </div>
          ) : (
            <>
              <img
                src={displaySrc}
                alt={currentFrame.prompt || t("prompt.preview.generatedImageAlt")}
                onError={() => setImageError(true)}
                className={`max-h-full max-w-full w-auto h-auto object-contain rounded-xl shadow-2xl border border-brand-border/60 transition-transform duration-200 ${
                  currentFrame.hasAlpha ? "xaxix-checkerboard" : ""
                }`}
              />
              {currentFrame.hasAlpha && (
                <span className="pointer-events-none absolute top-2.5 left-2.5 px-1.5 py-0.5 rounded-md text-[10px] font-bold tracking-wide bg-black/75 text-brand-accent border border-brand-accent/40 backdrop-blur-sm">
                  {t("prompt.section.alphaBadge")}
                </span>
              )}
            </>
          )}

          {/* Preview without obscuring hover overlay */}
        </div>

        {copiedNotification && (
          <div className="absolute top-4 right-4 bg-brand-accent text-black font-bold text-xs px-3 py-1.5 rounded-lg shadow-lg flex items-center space-x-1.5 animate-in fade-in duration-200">
            <Check className="w-3.5 h-3.5" />
            <span>{t("prompt.preview.pathCopied")}</span>
          </div>
        )}
      </div>

      {/* Persistent Cross-Mode Workflow Action Bar (always visible & keyboard accessible) */}
      {(isVideo
        ? Boolean(onExtractLastFrameAndContinueI2V || onRetryWithNewSeed)
        : Boolean(
            onUpscaleFrame ||
          onUpscaleVideoFrame ||
              onSendToEdit ||
              onSendToVideoI2V ||
              onSendToVideoRef2VA ||
              onRetryWithNewSeed
          )) && (
        <div className="border-t border-brand-border/80 bg-brand-card/90 px-4 py-2 flex flex-wrap items-center justify-center gap-2 shrink-0">
          {isVideo ? (
            <>
              {onUpscaleVideoFrame && (currentFrame.filePath || currentFrame.url) && (
                <VideoUpscalePopoverButton
                  width={currentFrame.width}
                  height={currentFrame.height}
                  isRtxVsrInstalled={isRtxVsrInstalled}
                  supportsRtxVsr={supportsRtxVsr}
                  isSeedvr2Installed={isSeedvr2Installed}
                  disabled={isGenerationBusy}
                  placement="top"
                  onStartUpscale={(method, targetPreset) =>
                    onUpscaleVideoFrame(currentFrame, method, targetPreset)
                  }
                  onSendToRemaster2k={
                    onSendToRemaster2k && currentFrame.filePath
                      ? () => onSendToRemaster2k(currentFrame.filePath!)
                      : undefined
                  }
                />
              )}

              {onSendToCharSwap && currentFrame.filePath && (
                <button
                  type="button"
                  onClick={() => onSendToCharSwap(currentFrame.filePath!)}
                  className="flex items-center space-x-1.5 px-3 py-1.5 bg-brand-input hover:bg-brand-accent/15 text-brand-text hover:text-brand-accent text-xs font-semibold rounded-lg border border-brand-border hover:border-brand-accent/50 transition-all cursor-pointer"
                  title={t("prompt.preview.swapCharTitle")}
                >
                  <UserCheck className="w-3.5 h-3.5 text-brand-accent" />
                  <span>{t("prompt.preview.swapChar")}</span>
                </button>
              )}

              {onExtractLastFrameAndContinueI2V && (
                <button
                  type="button"
                  onClick={handleExtractLastFrame}
                  disabled={isExtracting}
                  className="flex items-center space-x-1.5 px-3 py-1.5 bg-brand-input hover:bg-brand-accent/15 text-brand-accent text-xs font-bold rounded-lg border border-brand-accent/50 transition-all disabled:opacity-50"
                  title={t("prompt.preview.lastFrameTitle")}
                >
                  {isExtracting ? (
                    <Loader2 className="w-3.5 h-3.5 animate-spin" />
                  ) : (
                    <Film className="w-3.5 h-3.5" />
                  )}
                  <span>
                    {isExtracting
                      ? t("prompt.preview.extracting")
                      : t("prompt.preview.lastFrameBtn")}
                  </span>
                </button>
              )}

              {onRetryWithNewSeed && (
                <button
                  type="button"
                  disabled={isGenerationBusy}
                  onClick={onRetryWithNewSeed}
                  className="flex items-center space-x-1.5 px-3 py-1.5 bg-brand-input hover:bg-brand-border text-white text-xs font-semibold rounded-lg border border-brand-border transition-all disabled:opacity-40 disabled:cursor-not-allowed"
                  title={
                    isGenerationBusy
                      ? t("prompt.preview.retryBusyTitle")
                      : t("prompt.preview.retryVideoTitle")
                  }
                >
                  <Dices className="w-3.5 h-3.5 text-brand-accent" />
                  <span>{t("prompt.preview.retryVideo")}</span>
                </button>
              )}
            </>
          ) : (
            <>
              {onUpscaleFrame && (currentFrame.filePath || currentFrame.url) && (
                <UpscalePopoverButton
                  width={currentFrame.width}
                  height={currentFrame.height}
                  isSeedvr2Installed={isSeedvr2Installed}
                  disabled={isGenerationBusy}
                  placement="top"
                  compact={compact}
                  onStartUpscale={(scale, method) => onUpscaleFrame(currentFrame, scale, method)}
                  onSendToRestore={
                    onSendToRestoreFrame ? () => onSendToRestoreFrame(currentFrame) : undefined
                  }
                />
              )}

              {onRefineDetailsFrame && (currentFrame.filePath || currentFrame.url) && (
                <button
                  type="button"
                  disabled={isGenerationBusy}
                  onClick={() => onRefineDetailsFrame(currentFrame)}
                  className={`flex items-center space-x-1.5 whitespace-nowrap shrink-0 ${
                    compact ? "px-2.5 py-1.5 text-[11px]" : "px-3 py-1.5 text-xs"
                  } bg-brand-input hover:bg-brand-border text-white font-semibold rounded-lg border border-brand-border hover:border-brand-accent transition-all cursor-pointer disabled:opacity-50`}
                  title={t("prompt.preview.refineTitle")}
                >
                  <Focus className="w-3.5 h-3.5 text-brand-accent" />
                  <span>
                    {compact ? t("prompt.preview.refineShort") : t("prompt.preview.refineFull")}
                  </span>
                </button>
              )}

              {onSendToEdit && !hideSendToEdit && (
                <button
                  type="button"
                  onClick={() => onSendToEdit(currentFrame.url, currentFrame.filePath)}
                  className="flex items-center space-x-1.5 px-3 py-1.5 bg-brand-input hover:bg-brand-border text-white text-xs font-semibold rounded-lg border border-brand-border hover:border-brand-accent transition-all whitespace-nowrap"
                  title={t("prompt.preview.sendToEditTitle")}
                >
                  <Scissors className="w-3.5 h-3.5 text-brand-accent" />
                  <span>{t("prompt.preview.sendToEdit")}</span>
                </button>
              )}

              {onSendToVideoI2V && (
                <button
                  type="button"
                  onClick={() => onSendToVideoI2V(currentFrame.url, currentFrame.filePath)}
                  className={`flex items-center space-x-1.5 ${
                    compact ? "px-2.5 py-1.5" : "px-3 py-1.5"
                  } bg-brand-input hover:bg-brand-border text-white text-xs font-semibold rounded-lg border border-brand-border hover:border-brand-accent transition-all whitespace-nowrap`}
                  title={t("prompt.preview.sendToI2vTitle")}
                >
                  <Film className="w-3.5 h-3.5 text-brand-accent" />
                  <span>
                    {compact
                      ? t("prompt.preview.sendToI2vShort")
                      : t("prompt.preview.sendToI2vFull")}
                  </span>
                </button>
              )}

              {onSendToVideoRef2VA && !compact && (
                <button
                  type="button"
                  onClick={() => onSendToVideoRef2VA(currentFrame.url, currentFrame.filePath)}
                  className="flex items-center space-x-1.5 px-3 py-1.5 bg-brand-input hover:bg-brand-accent/15 text-brand-accent text-xs font-bold rounded-lg border border-brand-accent/50 transition-all whitespace-nowrap cursor-pointer"
                  title={t("prompt.preview.sendToRef2vaTitle")}
                >
                  <Layers className="w-3.5 h-3.5" />
                  <span>
                    {isSheetFrame
                      ? t("prompt.preview.sendSheetToVideo")
                      : t("prompt.preview.sendMapToVideo")}
                  </span>
                </button>
              )}

              {onSaveAsCharacter && (currentFrame.filePath || currentFrame.url) && (
                <button
                  type="button"
                  onClick={() => onSaveAsCharacter(currentFrame, sheetPanelsResp?.panels)}
                  className={`flex items-center space-x-1.5 ${
                    compact ? "px-2.5 py-1.5" : "px-3 py-1.5"
                  } bg-brand-input hover:bg-brand-border text-white text-xs font-semibold rounded-lg border border-brand-border hover:border-brand-accent transition-all cursor-pointer whitespace-nowrap`}
                  title={t("prompt.preview.saveCharTitle")}
                >
                  <Users className="w-3.5 h-3.5 text-brand-accent" />
                  <span>{t("prompt.preview.saveChar")}</span>
                </button>
              )}
            </>
          )}
        </div>
      )}

      {/* Individual Panels Strip for Character Sheets (MiniMax H3 Ref2VA clean frames) */}
      {isSheetFrame && !compact && (loadingPanels || (sheetPanelsResp && sheetPanelsResp.panels.length > 0)) && (
        <div className="border-t border-brand-border/80 bg-brand-black/80 px-4 py-2 flex items-center justify-between gap-3 shrink-0 overflow-x-auto">
          {loadingPanels ? (
            <div className="flex items-center space-x-2 text-[11px] text-brand-muted py-1">
              <Loader2 className="w-3.5 h-3.5 animate-spin text-brand-accent" />
              <span>{t("prompt.preview.loadingPanels")}</span>
            </div>
          ) : sheetPanelsResp ? (
            <>
              <div className="flex items-center gap-2 min-w-0 overflow-x-auto py-0.5">
                <div className="shrink-0 space-y-0.5 pr-1">
                  <div className="text-[11px] font-bold text-white whitespace-nowrap">
                    {t("prompt.preview.cleanPanelsCount", {
                      count: sheetPanelsResp.panels.length,
                    })}
                  </div>
                  <div className="text-[10px] font-mono text-brand-muted whitespace-nowrap">
                    {sheetPanelsResp.source === "direct"
                      ? t("prompt.preview.panelsDirect")
                      : t("prompt.preview.panelsCropped")}
                  </div>
                </div>
                {sheetPanelsResp.panels.map((p, idx) => {
                  const key = `${p.order}_${p.role}_${idx}`;
                  const checked = selectedPanelKeys.has(key);
                  return (
                    <button
                      key={key}
                      type="button"
                      onClick={() => {
                        setSelectedPanelKeys((prev) => {
                          const next = new Set(prev);
                          if (next.has(key)) next.delete(key);
                          else next.add(key);
                          return next;
                        });
                      }}
                      title={`${p.label_ru} (${p.width}×${p.height})${
                        p.headless ? t("prompt.preview.headlessSuffix") : ""
                      }`}
                      className={`relative shrink-0 w-14 h-14 rounded-lg border overflow-hidden transition-all cursor-pointer ${
                        checked
                          ? "border-brand-accent ring-1 ring-brand-accent/40 opacity-100"
                          : "border-brand-border opacity-45 hover:opacity-80"
                      }`}
                    >
                      <img
                        src={convertFileSrc(p.path)}
                        alt={p.label_ru}
                        className="w-full h-full object-contain bg-black"
                      />
                      <span
                        className={`absolute top-0.5 right-0.5 w-3.5 h-3.5 rounded flex items-center justify-center text-[9px] font-bold ${
                          checked ? "bg-brand-accent text-black" : "bg-black/70 text-brand-muted border border-brand-border"
                        }`}
                      >
                        {checked ? "✓" : ""}
                      </span>
                      <span className="absolute bottom-0 inset-x-0 bg-black/85 text-[9px] text-white px-0.5 truncate leading-tight">
                        {p.label_ru}
                      </span>
                    </button>
                  );
                })}
              </div>

              <div className="flex items-center gap-1.5 shrink-0">
                {onSendPanelsToVideoRef2VA && (() => {
                  const chosen = sheetPanelsResp.panels.filter((p, idx) =>
                    selectedPanelKeys.has(`${p.order}_${p.role}_${idx}`)
                  );
                  const isOutfit4 = sheetPanelsResp.layout === "outfit_4" || sheetPanelsResp.layout === "outfit4";
                  return (
                    <>
                      <button
                        type="button"
                        disabled={chosen.length === 0}
                        onClick={() => onSendPanelsToVideoRef2VA(chosen, false)}
                        className="flex items-center space-x-1.5 px-3 py-1.5 bg-brand-accent hover:bg-brand-accent-hover disabled:opacity-40 text-black text-xs font-extrabold rounded-lg transition-colors whitespace-nowrap cursor-pointer"
                        title={t("prompt.preview.sendPanelsTitle")}
                      >
                        <Layers className="w-3.5 h-3.5" />
                        <span>{t("prompt.preview.sendPanelsBtn", { count: chosen.length })}</span>
                      </button>
                      {isOutfit4 && (
                        <button
                          type="button"
                          disabled={chosen.length === 0}
                          onClick={() => onSendPanelsToVideoRef2VA(chosen, true)}
                          className="flex items-center space-x-1 px-2.5 py-1.5 bg-brand-input hover:bg-brand-border disabled:opacity-40 text-white text-xs font-semibold rounded-lg border border-brand-border transition-colors whitespace-nowrap cursor-pointer"
                          title={t("prompt.preview.appendPanelsTitle")}
                        >
                          <span>{t("prompt.preview.appendPanelsBtn")}</span>
                        </button>
                      )}
                    </>
                  );
                })()}
                {onOpenInExplorer && sheetPanelsResp.panels_dir && (
                  <button
                    type="button"
                    onClick={() => onOpenInExplorer(sheetPanelsResp.panels_dir!)}
                    className="flex items-center space-x-1 px-2.5 py-1.5 bg-brand-input hover:bg-brand-border text-brand-muted hover:text-white text-xs font-semibold rounded-lg border border-brand-border transition-colors whitespace-nowrap cursor-pointer"
                    title={t("prompt.preview.panelsFolderTitle")}
                  >
                    <FolderOpen className="w-3.5 h-3.5 text-brand-accent" />
                    <span>{t("prompt.preview.panelsFolder")}</span>
                  </button>
                )}
              </div>
            </>
          ) : null}
        </div>
      )}

      {/* Bottom Thumbnail Strip for Recent Session Frames */}
      <div className="h-20 border-t border-brand-border bg-brand-card/70 px-4 flex items-center justify-between shrink-0">
        <div className="flex items-center space-x-3 overflow-x-auto py-1">
          <span className="text-[11px] font-bold text-brand-muted uppercase tracking-wider shrink-0 mr-1">
            {t("prompt.preview.sessionFrames")}
          </span>

          {sessionFrames.map((frame) => (
            <ThumbnailItem
              key={frame.id}
              frame={frame}
              isSelected={frame.id === currentFrame.id}
              onSelectFrame={onSelectFrame}
            />
          ))}
        </div>

        {/* Global Action: Retry Button */}
        {onRetryWithNewSeed && (
          <button
            type="button"
            onClick={onRetryWithNewSeed}
            className="flex items-center space-x-1.5 px-3 py-2 bg-brand-input hover:bg-brand-border text-white text-xs font-semibold rounded-lg border border-brand-border shrink-0 ml-3 transition-colors"
          >
            <Dices className="w-3.5 h-3.5 text-brand-accent" />
            <span>{t("prompt.preview.newSeed")}</span>
          </button>
        )}
      </div>

      {/* Fullscreen Lightbox Modal */}
      {isFullscreen && (
        <div
          role="dialog"
          aria-modal="true"
          aria-label={t("prompt.preview.lightboxAria")}
          className="fixed inset-0 z-50 bg-black/95 backdrop-blur flex flex-col p-6 animate-in fade-in duration-150"
        >
          <div className="flex items-center justify-between pb-4">
            <div className="text-sm font-bold text-white flex items-center space-x-2">
              <span className="text-brand-accent">{t("prompt.preview.lightboxLabel")}</span>
              <span className="text-brand-muted font-mono text-xs truncate max-w-xl">
                {currentFrame.prompt || t("prompt.preview.untitled")}
              </span>
            </div>

            <button
              type="button"
              onClick={() => setIsFullscreen(false)}
              className="p-2 bg-brand-card hover:bg-brand-input text-brand-muted hover:text-white rounded-lg border border-brand-border flex items-center space-x-1.5"
              aria-label={t("prompt.preview.closeEscAria")}
              title={t("prompt.preview.closeEscTitle")}
            >
              <span className="text-[11px] font-mono hidden sm:inline">Esc</span>
              <X className="w-5 h-5" />
            </button>
          </div>

          <div className="flex-1 flex items-center justify-center overflow-hidden">
            {imageError ? (
              <div className="flex flex-col items-center justify-center p-8 space-y-3 bg-brand-card/60 rounded-2xl border border-brand-border text-center">
                {isVideo ? (
                  <Film className="w-12 h-12 text-brand-muted/60" />
                ) : (
                  <ImageOff className="w-12 h-12 text-brand-muted/60" />
                )}
                <span className="text-sm font-medium text-brand-muted">
                  {isVideo
                    ? t("prompt.preview.loadVideoError")
                    : t("prompt.preview.loadImageError")}
                </span>
                <span className="text-xs text-brand-muted/70 max-w-sm truncate">
                  {currentFrame.filePath || currentFrame.url || ""}
                </span>
              </div>
            ) : isVideo ? (
              <video
                ref={fullscreenVideoRef}
                src={displaySrc}
                controls
                autoPlay
                loop
                playsInline
                className="max-h-full max-w-full object-contain rounded-xl shadow-2xl"
              />
            ) : (
              <img
                src={displaySrc}
                alt={t("prompt.preview.fullscreenAlt")}
                onError={() => setImageError(true)}
                className="max-h-full max-w-full object-contain rounded-xl shadow-2xl"
              />
            )}
          </div>
        </div>
      )}
    </div>
  );
};
