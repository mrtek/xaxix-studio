import React, { useState, useEffect, useCallback, useRef } from "react";
import {
  X,
  ChevronLeft,
  ChevronRight,
  ZoomIn,
  ZoomOut,
  Copy,
  Check,
  Star,
  FolderOpen,
  Trash2,
  Stamp,
  Layers,
  Scissors,
  Users,
  Sparkles,
  Film,
  Camera,
  RotateCcw,
  Sliders,
  Calendar,
  Image as ImageIcon,
  Upload,
  Video as VideoIcon,
  Play,
  Pause,
  Volume2,
  VolumeX,
  Repeat,
  Maximize2,
  FastForward,
  Download,
  UserCheck,
  Focus,
  ArrowLeft,
} from "lucide-react";
import { useI18n } from "../../i18n";
import { AssetRecord, AssetType, GenerationSidecarConfig } from "../../types/gallery";
import type { CharacterSheetPanel, CharacterSheetPanelsResponse } from "../../types/generation";
import { convertFileSrc, getAssetGenerationConfig, getCharacterSheetPanels } from "../../utils/tauri";
import { UpscalePopoverButton } from "../generation/UpscalePopoverButton";
import {
  VideoUpscalePopoverButton,
  type VideoUpscaleMethod,
  type VideoUpscaleTarget,
} from "../generation/VideoUpscalePopoverButton";

function formatGenerationDuration(sec: number, t: (k: any, p?: any) => string): string {
  if (!Number.isFinite(sec) || sec < 0) return "—";
  if (sec < 60) return t("assets.lightbox.durSec", { s: sec.toFixed(1) });
  const mins = Math.floor(sec / 60);
  const rem = Math.round(sec % 60);
  return t("assets.lightbox.durMinSec", { m: mins, s: rem });
}

function formatModeLabel(mode: string | null | undefined, t: (k: any) => string): string | null {
  if (!mode) return null;
  const map: Record<string, string> = {
    txt2img: "assets.lightbox.modeTxt2Img",
    ref2img: "assets.lightbox.modeRef2Img",
    edit: "assets.lightbox.modeEdit",
    character_sheet: "assets.lightbox.modeSheet",
    adonis_restore: "assets.lightbox.modeAdonis",
    txt2vid: "assets.lightbox.modeTxt2Vid",
    img2vid: "assets.lightbox.modeImg2Vid",
    flf2vid: "assets.lightbox.modeFlf2Vid",
    ref2vid: "assets.lightbox.modeRef2Vid",
  };
  const key = map[mode.toLowerCase()];
  return key ? t(key) : mode;
}

function formatUpscaleLabel(sidecar: GenerationSidecarConfig, t: (k: any) => string): string | null {
  if (sidecar.video_upscale_mode) {
    const vMap: Record<string, string> = {
      fast: "FullHD Fast (Nomos)",
      fast_2x: t("assets.lightbox.upFast2x"),
      quality: "FullHD Quality (SeedVR2)",
      quality_2x: t("assets.lightbox.upQuality2x"),
      rtx_vsr: "FullHD RTX VSR",
      rtx_vsr_2x: t("assets.lightbox.upRtxVsr2x"),
      regenerate_1080p: t("assets.lightbox.upRegen1080p"),
      regenerate_2k: t("assets.lightbox.upRegen2k"),
    };
    return vMap[sidecar.video_upscale_mode] || `FullHD (${sidecar.video_upscale_mode})`;
  }
  if (sidecar.hires_fix) {
    const mode = (sidecar.hires_upscale_mode || "").toLowerCase();
    if (mode === "seedvr2_4x") return t("assets.lightbox.upSeedvr2_4x");
    if (mode === "seedvr2_2x" || mode === "seedvr2") return t("assets.lightbox.upSeedvr2_2x");
    if (mode === "nomos_4x") return t("assets.lightbox.upNomos4x");
    return t("assets.lightbox.upNomos2x");
  }
  return null;
}

export interface AssetLightboxModalProps {
  workspacePath?: string;
  asset: AssetRecord | null;
  assets?: AssetRecord[];
  onClose: () => void;
  onNavigate?: (asset: AssetRecord) => void;
  onToggleFavorite?: (asset: AssetRecord) => void;
  onDelete?: (asset: AssetRecord) => void;
  onOpenInExplorer?: (path: string) => void;
  // Cross-tab actions
  onSendToRef2Img?: (asset: AssetRecord) => void;
  onSendToEdit?: (asset: AssetRecord) => void;
  onSendToCharSheet?: (asset: AssetRecord) => void;
  onSendToRestore?: (asset: AssetRecord) => void;
  onSendToVideoI2V?: (asset: AssetRecord) => void;
  onSendToVideoRef2VA?: (asset: AssetRecord) => void;
  onRepeatPrompt?: (asset: AssetRecord) => void;
  // Milestone 4 1-click actions:
  onContinueWithLastFrame?: (asset: AssetRecord) => void;
  onUseAsReference?: (asset: AssetRecord) => void;
  onOpenInFolder?: (asset: AssetRecord) => void;
  onApplyWatermark?: (asset: AssetRecord) => void;
  // Post-generation standalone upscale
  isSeedvr2Installed?: boolean;
  isRtxVsrInstalled?: boolean;
  supportsRtxVsr?: boolean;
  isUpscaling?: boolean;
  upscaleStatusText?: string | null;
  upscaleError?: string | null;
  onUpscaleAsset?: (
    asset: AssetRecord,
    scale: 2 | 4,
    method: "nomos" | "seedvr2"
  ) => Promise<void> | void;
  onRefineDetailsAsset?: (asset: AssetRecord) => Promise<void> | void;
  refineOriginAsset?: AssetRecord | null;
  onBackToRefineOrigin?: () => void;
  onUpscaleVideoAsset?: (
    asset: AssetRecord,
    method: VideoUpscaleMethod,
    targetPreset: VideoUpscaleTarget
  ) => Promise<void> | void;
  onSendToRemaster2k?: (asset: AssetRecord) => void;
  onSendToCharSwap?: (asset: AssetRecord) => void;
  onCancelUpscale?: () => void;
  onSaveAsCharacter?: (
    asset: AssetRecord,
    panels?: CharacterSheetPanel[],
    sidecar?: GenerationSidecarConfig | null
  ) => void;
  onSendPanelsToVideoRef2VA?: (
    panels: CharacterSheetPanel[],
    append?: boolean,
    asset?: AssetRecord
  ) => void;
  onSaveWithoutMetadata?: (asset: AssetRecord) => Promise<string | null> | void;
  isGenerationBusy?: boolean;
}

export const AssetLightboxModal: React.FC<AssetLightboxModalProps> = ({
  workspacePath,
  asset,
  assets = [],
  onClose,
  onNavigate,
  onToggleFavorite,
  onDelete,
  onOpenInExplorer,
  onSendToRef2Img,
  onSendToEdit,
  onSendToCharSheet,
  onSendToRestore,
  onSendToVideoI2V,
  onSendToVideoRef2VA,
  onRepeatPrompt,
  onContinueWithLastFrame,
  onUseAsReference,
  onOpenInFolder,
  onApplyWatermark,
  isSeedvr2Installed = true,
  isRtxVsrInstalled = false,
  supportsRtxVsr = false,
  isUpscaling = false,
  upscaleStatusText = null,
  upscaleError = null,
  onUpscaleAsset,
  onRefineDetailsAsset,
  refineOriginAsset = null,
  onBackToRefineOrigin,
  onUpscaleVideoAsset,
  onSendToRemaster2k,
  onSendToCharSwap,
  onCancelUpscale,
  onSaveAsCharacter,
  onSendPanelsToVideoRef2VA,
  onSaveWithoutMetadata,
  isGenerationBusy = false,
}) => {
  const [copiedField, setCopiedField] = useState<string | null>(null);
  const [isSavingClean, setIsSavingClean] = useState(false);
  const [savedCleanOk, setSavedCleanOk] = useState(false);
  const [zoom, setZoom] = useState(1);
  const [pan, setPan] = useState<{ x: number; y: number }>({ x: 0, y: 0 });
  const [isPanning, setIsPanning] = useState(false);
  const panDragRef = useRef<{
    startX: number;
    startY: number;
    origPanX: number;
    origPanY: number;
    pointerId: number;
    moved: boolean;
  } | null>(null);
  const [imageError, setImageError] = useState(false);
  const [sidecar, setSidecar] = useState<GenerationSidecarConfig | null>(null);
  const [sheetPanelsResp, setSheetPanelsResp] = useState<CharacterSheetPanelsResponse | null>(null);
  const [selectedPanelKeys, setSelectedPanelKeys] = useState<Set<string>>(new Set());

  // Video playback state
  const videoRef = useRef<HTMLVideoElement | null>(null);
  const { t } = useI18n();
  const [isVideoPlaying, setIsVideoPlaying] = useState(true);
  const [videoCurrentTime, setVideoCurrentTime] = useState(0);
  const [videoDuration, setVideoDuration] = useState(asset?.duration || 0);
  const [videoVolume, setVideoVolume] = useState(1);
  const [isVideoMuted, setIsVideoMuted] = useState(false);
  const [isVideoLoop, setIsVideoLoop] = useState(true);

  // Audio playback state
  const audioRef = useRef<HTMLAudioElement | null>(null);
  const [isAudioPlaying, setIsAudioPlaying] = useState(true);
  const [audioCurrentTime, setAudioCurrentTime] = useState(0);
  const [audioDuration, setAudioDuration] = useState(asset?.duration || 0);
  const [audioVolume, setAudioVolume] = useState(1);
  const [isAudioMuted, setIsAudioMuted] = useState(false);
  const [isAudioLoop, setIsAudioLoop] = useState(true);

  const isVideo = asset?.asset_type === "video";
  const isAudio = asset?.asset_type === "audio";

  // Reset states & load per-file sidecar JSON config on asset change
  useEffect(() => {
    setZoom(1);
    setPan({ x: 0, y: 0 });
    setIsPanning(false);
    panDragRef.current = null;
    setImageError(false);
    setSidecar(null);
    setIsVideoPlaying(true);
    setVideoCurrentTime(0);
    setVideoDuration(asset?.duration || 0);
    setIsAudioPlaying(true);
    setAudioCurrentTime(0);
    setAudioDuration(asset?.duration || 0);

    if (!asset?.path) return;
    let cancelled = false;
    void getAssetGenerationConfig(asset.path).then((cfg) => {
      if (!cancelled) {
        setSidecar(cfg);
      }
    });
    if (asset.asset_type === "character_sheet" && workspacePath) {
      void getCharacterSheetPanels(workspacePath, asset.path)
        .then((resp) => {
          if (cancelled) return;
          setSheetPanelsResp(resp);
          setSelectedPanelKeys(
            new Set(resp.panels.map((p, idx) => `${p.order}_${p.role}_${idx}`))
          );
        })
        .catch(() => {
          if (!cancelled) setSheetPanelsResp(null);
        });
    } else {
      setSheetPanelsResp(null);
      setSelectedPanelKeys(new Set());
    }
    return () => {
      cancelled = true;
    };
  }, [asset?.id, asset?.path, asset?.asset_type, workspacePath]);

  // Find index in list
  const currentIndex = asset && assets.length > 0 ? assets.findIndex((a) => a.id === asset.id) : -1;
  const hasPrev = currentIndex > 0;
  const hasNext = currentIndex >= 0 && currentIndex < assets.length - 1;

  const handlePrev = useCallback(() => {
    if (hasPrev && onNavigate) {
      onNavigate(assets[currentIndex - 1]);
    }
  }, [hasPrev, onNavigate, assets, currentIndex]);

  const handleNext = useCallback(() => {
    if (hasNext && onNavigate) {
      onNavigate(assets[currentIndex + 1]);
    }
  }, [hasNext, onNavigate, assets, currentIndex]);

  // Keyboard controls: Escape, ArrowLeft, ArrowRight, Space (play/pause)
  useEffect(() => {
    const handleKeyDown = (e: KeyboardEvent) => {
      if (e.key === "Escape") {
        onClose();
      } else if (e.key === "ArrowLeft") {
        handlePrev();
      } else if (e.key === "ArrowRight") {
        handleNext();
      } else if (e.key === " ") {
        if (isVideo && videoRef.current) {
          e.preventDefault();
          if (videoRef.current.paused) {
            videoRef.current.play().then(() => setIsVideoPlaying(true)).catch(() => {});
          } else {
            videoRef.current.pause();
            setIsVideoPlaying(false);
          }
        } else if (isAudio && audioRef.current) {
          e.preventDefault();
          if (audioRef.current.paused) {
            audioRef.current.play().then(() => setIsAudioPlaying(true)).catch(() => {});
          } else {
            audioRef.current.pause();
            setIsAudioPlaying(false);
          }
        }
      }
    };
    window.addEventListener("keydown", handleKeyDown);
    return () => window.removeEventListener("keydown", handleKeyDown);
  }, [handlePrev, handleNext, onClose, isVideo, isAudio]);

  if (!asset) return null;

  const copyToClipboard = (text: string, fieldKey: string) => {
    navigator.clipboard.writeText(text);
    setCopiedField(fieldKey);
    setTimeout(() => setCopiedField(null), 2000);
  };

  const displaySrc = convertFileSrc(asset.path);

  // Type badge helper
  const getTypeBadge = (type: AssetType) => {
    switch (type) {
      case "character_sheet":
        return {
          label: t("assets.lightbox.typeSheet"),
          icon: Users,
          className: "bg-purple-950/80 text-purple-300 border-purple-700/60",
        };
      case "imported_image":
        return {
          label: t("assets.lightbox.typeImport"),
          icon: Upload,
          className: "bg-sky-950/80 text-sky-300 border-sky-700/60",
        };
      case "video":
        return {
          label: t("assets.lightbox.typeVideo"),
          icon: VideoIcon,
          className: "bg-emerald-950/80 text-emerald-300 border-emerald-700/60",
        };
      case "audio":
        return {
          label: t("assets.lightbox.typeAudio"),
          icon: Volume2,
          className: "bg-amber-950/80 text-amber-300 border-amber-700/60",
        };
      case "image":
      default:
        return {
          label: t("assets.lightbox.typeImage"),
          icon: ImageIcon,
          className: "bg-[#292929]/90 text-[#FF9000] border-[#FF9000]/30",
        };
    }
  };

  const badge = getTypeBadge(asset.asset_type);
  const BadgeIcon = badge.icon;

  const formatDate = (isoString: string) => {
    try {
      const d = new Date(isoString);
      if (isNaN(d.getTime())) return isoString;
      return d.toLocaleString("ru-RU", {
        day: "numeric",
        month: "long",
        year: "numeric",
        hour: "2-digit",
        minute: "2-digit",
      });
    } catch {
      return isoString;
    }
  };

  const formatTime = (seconds: number) => {
    if (isNaN(seconds) || seconds < 0) return "0:00";
    const mins = Math.floor(seconds / 60);
    const secs = Math.floor(seconds % 60);
    return `${mins}:${secs < 10 ? "0" : ""}${secs}`;
  };

  const handleOpenFolder = () => {
    if (onOpenInFolder) {
      onOpenInFolder(asset);
    } else if (onOpenInExplorer) {
      onOpenInExplorer(asset.path);
    }
  };

  // Video Controls Handlers
  const togglePlayVideo = (e?: React.MouseEvent) => {
    e?.stopPropagation();
    if (!videoRef.current) return;
    if (videoRef.current.paused) {
      videoRef.current.play().then(() => setIsVideoPlaying(true)).catch(() => {});
    } else {
      videoRef.current.pause();
      setIsVideoPlaying(false);
    }
  };

  const handleVideoSeek = (e: React.ChangeEvent<HTMLInputElement>) => {
    const time = parseFloat(e.target.value);
    setVideoCurrentTime(time);
    if (videoRef.current) {
      videoRef.current.currentTime = time;
    }
  };

  const handleVideoVolume = (e: React.ChangeEvent<HTMLInputElement>) => {
    const vol = parseFloat(e.target.value);
    setVideoVolume(vol);
    setIsVideoMuted(vol === 0);
    if (videoRef.current) {
      videoRef.current.volume = vol;
      videoRef.current.muted = vol === 0;
    }
  };

  const toggleVideoMute = (e: React.MouseEvent) => {
    e.stopPropagation();
    if (!videoRef.current) return;
    const nextMuted = !isVideoMuted;
    setIsVideoMuted(nextMuted);
    videoRef.current.muted = nextMuted;
  };

  const toggleVideoLoop = (e: React.MouseEvent) => {
    e.stopPropagation();
    if (!videoRef.current) return;
    const nextLoop = !isVideoLoop;
    setIsVideoLoop(nextLoop);
    videoRef.current.loop = nextLoop;
  };

  const toggleFullscreen = (e: React.MouseEvent) => {
    e.stopPropagation();
    if (!videoRef.current) return;
    if (document.fullscreenElement) {
      document.exitFullscreen().catch(() => {});
    } else {
      videoRef.current.requestFullscreen().catch(() => {});
    }
  };

  // Audio Controls Handlers
  const togglePlayAudio = (e?: React.MouseEvent) => {
    e?.stopPropagation();
    if (!audioRef.current) return;
    if (audioRef.current.paused) {
      audioRef.current.play().then(() => setIsAudioPlaying(true)).catch(() => {});
    } else {
      audioRef.current.pause();
      setIsAudioPlaying(false);
    }
  };

  const handleAudioSeek = (e: React.ChangeEvent<HTMLInputElement>) => {
    const time = parseFloat(e.target.value);
    setAudioCurrentTime(time);
    if (audioRef.current) {
      audioRef.current.currentTime = time;
    }
  };

  const handleAudioVolume = (e: React.ChangeEvent<HTMLInputElement>) => {
    const vol = parseFloat(e.target.value);
    setAudioVolume(vol);
    setIsAudioMuted(vol === 0);
    if (audioRef.current) {
      audioRef.current.volume = vol;
      audioRef.current.muted = vol === 0;
    }
  };

  const toggleAudioMute = (e: React.MouseEvent) => {
    e.stopPropagation();
    if (!audioRef.current) return;
    const nextMuted = !isAudioMuted;
    setIsAudioMuted(nextMuted);
    audioRef.current.muted = nextMuted;
  };

  const toggleAudioLoop = (e: React.MouseEvent) => {
    e.stopPropagation();
    if (!audioRef.current) return;
    const nextLoop = !isAudioLoop;
    setIsAudioLoop(nextLoop);
    audioRef.current.loop = nextLoop;
  };

  return (
    <div
      role="dialog"
      aria-modal="true"
      className="fixed inset-0 z-50 flex items-stretch bg-black/95 backdrop-blur-md select-none animate-in fade-in duration-200"
      onClick={onClose}
    >
      {/* Top Floating Toolbar for modal controls */}
      <div
        className="absolute top-4 left-4 z-20 flex items-center space-x-2 bg-black/75 backdrop-blur-md p-1.5 rounded-xl border border-[#363636]"
        onClick={(e) => e.stopPropagation()}
      >
        {!isVideo && !isAudio && (
          <div className="inline-flex items-center rounded-lg border border-brand-border bg-brand-card overflow-hidden">
            <button
              type="button"
              onClick={() =>
                setZoom((z) => {
                  const next = Math.max(1, Math.min(4, Number((z / 1.25).toFixed(3))));
                  if (next <= 1.01) setPan({ x: 0, y: 0 });
                  return next;
                })
              }
              disabled={zoom <= 1.01}
              title={t("assets.lightbox.zoomOutTitle")}
              className="p-1.5 hover:bg-[#292929] text-[#999999] hover:text-white disabled:opacity-40 transition-colors cursor-pointer"
            >
              <ZoomOut className="w-4 h-4" />
            </button>
            <button
              type="button"
              onClick={() => {
                setZoom(1);
                setPan({ x: 0, y: 0 });
              }}
              title={t("assets.lightbox.zoomResetTitle")}
              className="px-2 py-1 text-[11px] font-mono text-brand-text hover:text-brand-accent transition-colors min-w-[46px] cursor-pointer"
            >
              {Math.round(zoom * 100)}%
            </button>
            <button
              type="button"
              onClick={() =>
                setZoom((z) => Math.max(1, Math.min(4, Number((z * 1.25).toFixed(3)))))
              }
              disabled={zoom >= 3.99}
              title={t("assets.lightbox.zoomInTitle")}
              className="p-1.5 hover:bg-[#292929] text-[#999999] hover:text-white disabled:opacity-40 transition-colors cursor-pointer"
            >
              <ZoomIn className="w-4 h-4" />
            </button>
          </div>
        )}
        <button
          type="button"
          onClick={() => onToggleFavorite?.(asset)}
          title={asset.is_favorite ? t("assets.lightbox.unfavorite") : t("assets.lightbox.favorite")}
          className={`p-2 rounded-lg hover:bg-[#292929] transition-colors ${
            asset.is_favorite ? "text-[#FF9000]" : "text-[#999999] hover:text-[#FF9000]"
          }`}
        >
          <Star className={`w-4 h-4 ${asset.is_favorite ? "fill-[#FF9000]" : ""}`} />
        </button>
        {refineOriginAsset && onBackToRefineOrigin && (
          <button
            type="button"
            onClick={onBackToRefineOrigin}
            title={t("assets.lightbox.backToOriginTitle", { filename: refineOriginAsset.filename })}
            className="flex items-center gap-1.5 px-2.5 py-1.5 rounded-lg bg-brand-input hover:bg-brand-border text-brand-accent border border-brand-accent/40 text-xs font-semibold transition-colors cursor-pointer"
          >
            <ArrowLeft className="w-3.5 h-3.5" />
            <span>{t("assets.lightbox.originBtn")}</span>
          </button>
        )}

        {asset.asset_type !== "audio" && onApplyWatermark && (
          <button
            type="button"
            onClick={() => onApplyWatermark(asset)}
            title={t("watermark.gallerySignTitle")}
            className="p-2 rounded-lg hover:bg-brand-input text-brand-accent transition-colors cursor-pointer"
          >
            <Stamp className="w-4 h-4" />
          </button>
        )}

        <button
          type="button"
          onClick={handleOpenFolder}
          title={t("assets.lightbox.openExplorerTitle")}
          className="p-2 rounded-lg hover:bg-[#292929] text-[#999999] hover:text-white transition-colors"
        >
          <FolderOpen className="w-4 h-4" />
        </button>
      </div>

      {/* Main Large Content Canvas (Left / Center) */}
      <div
        className="flex-1 relative flex items-center justify-center p-6 overflow-hidden"
        onClick={onClose}
      >
        {/* Previous Button */}
        {hasPrev && (
          <button
            type="button"
            onClick={(e) => {
              e.stopPropagation();
              handlePrev();
            }}
            title={t("assets.lightbox.prevTitle")}
            className="absolute left-6 top-1/2 -translate-y-1/2 z-20 p-3 rounded-full bg-black/60 hover:bg-brand-accent text-white hover:text-[var(--brand-on-accent)] border border-brand-border backdrop-blur-md transition-all shadow-xl"
          >
            <ChevronLeft className="w-6 h-6" />
          </button>
        )}

        {/* Next Button */}
        {hasNext && (
          <button
            type="button"
            onClick={(e) => {
              e.stopPropagation();
              handleNext();
            }}
            title={t("assets.lightbox.nextTitle")}
            className="absolute right-6 top-1/2 -translate-y-1/2 z-20 p-3 rounded-full bg-black/60 hover:bg-brand-accent text-white hover:text-[var(--brand-on-accent)] border border-brand-border backdrop-blur-md transition-all shadow-xl"
          >
            <ChevronRight className="w-6 h-6" />
          </button>
        )}

        {/* Main Canvas Body: Video vs Audio vs Image */}
        {isVideo ? (
          /* Full HTML5 Video Player */
          <div
            className="relative max-w-full max-h-full flex flex-col items-center justify-center"
            onClick={(e) => e.stopPropagation()}
          >
            <div className="relative group/player rounded-2xl overflow-hidden border border-[#363636] bg-black shadow-2xl flex flex-col items-center">
              <video
                ref={videoRef}
                src={displaySrc}
                autoPlay
                loop={isVideoLoop}
                playsInline
                onClick={() => togglePlayVideo()}
                onTimeUpdate={() => {
                  if (videoRef.current) setVideoCurrentTime(videoRef.current.currentTime);
                }}
                onLoadedMetadata={() => {
                  if (videoRef.current && videoRef.current.duration) {
                    setVideoDuration(videoRef.current.duration);
                  }
                }}
                onPlay={() => setIsVideoPlaying(true)}
                onPause={() => setIsVideoPlaying(false)}
                className="max-h-[calc(100vh-140px)] max-w-full object-contain cursor-pointer"
              />

              {/* Center Play Overlay Icon when paused */}
              {!isVideoPlaying && (
                <div
                  onClick={() => togglePlayVideo()}
                  className="absolute inset-0 flex items-center justify-center bg-black/40 cursor-pointer backdrop-blur-[2px]"
                >
                  <div className="w-20 h-20 rounded-full bg-[#FF9000] text-black flex items-center justify-center shadow-2xl transition-transform hover:scale-110">
                    <Play className="w-9 h-9 fill-current ml-1.5" />
                  </div>
                </div>
              )}

              {/* Bottom Video Controls Bar */}
              <div className="w-full bg-[#1B1B1B]/95 border-t border-[#363636] px-4 py-3 flex flex-col gap-2">
                {/* Progress Scrubber */}
                <div className="flex items-center space-x-3 w-full">
                  <span className="text-[11px] font-mono text-[#999999] min-w-[35px]">
                    {formatTime(videoCurrentTime)}
                  </span>
                  <input
                    type="range"
                    min={0}
                    max={videoDuration || 1}
                    step={0.05}
                    value={videoCurrentTime}
                    onChange={handleVideoSeek}
                    className="flex-1 h-1.5 bg-[#292929] rounded-lg appearance-none cursor-pointer accent-[#FF9000]"
                  />
                  <span className="text-[11px] font-mono text-white/90 min-w-[35px]">
                    {formatTime(videoDuration)}
                  </span>
                </div>

                {/* Buttons Row */}
                <div className="flex items-center justify-between">
                  <div className="flex items-center space-x-3">
                    <button
                      type="button"
                      onClick={() => togglePlayVideo()}
                      className="p-1.5 rounded-lg bg-brand-input hover:bg-brand-accent text-brand-text hover:text-[var(--brand-on-accent)] transition-colors"
                      title={isVideoPlaying ? t("assets.lightbox.videoPause") : t("assets.lightbox.videoPlay")}
                    >
                      {isVideoPlaying ? (
                        <Pause className="w-4 h-4 fill-current" />
                      ) : (
                        <Play className="w-4 h-4 fill-current ml-0.5" />
                      )}
                    </button>

                    <button
                      type="button"
                      onClick={toggleVideoLoop}
                      className={`p-1.5 rounded-lg border transition-colors ${
                        isVideoLoop
                          ? "bg-[#FF9000]/20 text-[#FF9000] border-[#FF9000]/40"
                          : "bg-[#292929] text-[#999999] border-[#363636] hover:text-white"
                      }`}
                      title={isVideoLoop ? t("assets.lightbox.loopOn") : t("assets.lightbox.loopOff")}
                    >
                      <Repeat className="w-4 h-4" />
                    </button>

                    {/* Volume Slider */}
                    <div className="flex items-center space-x-2">
                      <button
                        type="button"
                        onClick={toggleVideoMute}
                        className="p-1.5 rounded-lg text-[#999999] hover:text-white"
                        title={isVideoMuted ? t("assets.lightbox.unmute") : t("assets.lightbox.mute")}
                      >
                        {isVideoMuted || videoVolume === 0 ? (
                          <VolumeX className="w-4 h-4 text-rose-400" />
                        ) : (
                          <Volume2 className="w-4 h-4 text-[#FF9000]" />
                        )}
                      </button>
                      <input
                        type="range"
                        min={0}
                        max={1}
                        step={0.05}
                        value={isVideoMuted ? 0 : videoVolume}
                        onChange={handleVideoVolume}
                        className="w-20 h-1 bg-[#292929] rounded appearance-none cursor-pointer accent-[#FF9000]"
                      />
                    </div>
                  </div>

                  <div className="flex items-center space-x-2">
                    <button
                      type="button"
                      onClick={toggleFullscreen}
                      className="p-1.5 rounded-lg bg-[#292929] hover:bg-[#363636] text-[#999999] hover:text-white transition-colors"
                      title={t("assets.lightbox.fullscreen")}
                    >
                      <Maximize2 className="w-4 h-4" />
                    </button>
                  </div>
                </div>
              </div>
            </div>
          </div>
        ) : isAudio ? (
          /* Full HTML5 Audio Player Screen */
          <div
            className="w-full max-w-lg p-8 rounded-3xl bg-[#1B1B1B] border border-[#363636] shadow-2xl flex flex-col items-center justify-center text-center select-none"
            onClick={(e) => e.stopPropagation()}
          >
            <audio
              ref={audioRef}
              src={displaySrc}
              autoPlay
              loop={isAudioLoop}
              onTimeUpdate={() => {
                if (audioRef.current) setAudioCurrentTime(audioRef.current.currentTime);
              }}
              onLoadedMetadata={() => {
                if (audioRef.current && audioRef.current.duration) {
                  setAudioDuration(audioRef.current.duration);
                }
              }}
              onPlay={() => setIsAudioPlaying(true)}
              onPause={() => setIsAudioPlaying(false)}
            />

            {/* Glowing Audio Vinyl / Pulse Center */}
            <div className="relative w-36 h-36 rounded-full bg-brand-card border-2 border-brand-border flex items-center justify-center mb-6 shadow-inner">
              <div
                className={`absolute inset-0 rounded-full border border-[#FF9000]/30 transition-all duration-300 ${
                  isAudioPlaying ? "scale-110 opacity-70 animate-ping" : "opacity-0"
                }`}
              />
              <div className="w-24 h-24 rounded-full bg-[#292929] flex items-center justify-center text-[#FF9000] shadow-xl">
                <Volume2 className="w-10 h-10 animate-pulse" />
              </div>
            </div>

            {/* Title & Tag */}
            <h3 className="text-base font-black text-white mb-1 truncate max-w-full px-4">
              {asset.filename}
            </h3>
            <p className="text-xs text-[#999999] mb-6">
              {asset.prompt_ru || asset.prompt_en || t("assets.lightbox.audioFallbackTitle")}
            </p>

            {/* Audio Waveform visualization */}
            <div className="flex items-end justify-center space-x-1.5 mb-6 h-12 w-full px-6">
              {[25, 60, 95, 40, 80, 100, 70, 35, 90, 55, 30, 75, 45, 95, 65, 30].map((h, i) => (
                <div
                  key={i}
                  className={`flex-1 rounded-full transition-all duration-150 ${
                    isAudioPlaying ? "bg-[#FF9000] animate-pulse" : "bg-[#333333]"
                  }`}
                  style={{
                    height: isAudioPlaying ? `${Math.max(15, h * 0.9)}%` : `${h * 0.3}%`,
                    animationDelay: `${i * 60}ms`,
                  }}
                />
              ))}
            </div>

            {/* Scrubber & Timestamps */}
            <div className="w-full flex items-center space-x-3 mb-6">
              <span className="text-xs font-mono text-[#999999] min-w-[35px]">
                {formatTime(audioCurrentTime)}
              </span>
              <input
                type="range"
                min={0}
                max={audioDuration || 1}
                step={0.05}
                value={audioCurrentTime}
                onChange={handleAudioSeek}
                className="flex-1 h-1.5 bg-[#292929] rounded-lg appearance-none cursor-pointer accent-[#FF9000]"
              />
              <span className="text-xs font-mono text-white/90 min-w-[35px]">
                {formatTime(audioDuration)}
              </span>
            </div>

            {/* Controls Toolbar */}
            <div className="flex items-center justify-center space-x-6">
              <button
                type="button"
                onClick={toggleAudioLoop}
                className={`p-2 rounded-xl border transition-colors ${
                  isAudioLoop
                    ? "bg-[#FF9000]/20 text-[#FF9000] border-[#FF9000]/40"
                    : "bg-[#292929] text-[#999999] border-[#363636] hover:text-white"
                }`}
                title={isAudioLoop ? t("assets.lightbox.loopOn") : t("assets.lightbox.loopOff")}
              >
                <Repeat className="w-5 h-5" />
              </button>

              <button
                type="button"
                onClick={() => togglePlayAudio()}
                className="w-14 h-14 rounded-full bg-[#FF9000] hover:bg-[#E07E00] text-black flex items-center justify-center shadow-xl shadow-[#FF9000]/20 transition-transform active:scale-95 cursor-pointer"
                title={isAudioPlaying ? t("assets.lightbox.pause") : t("assets.lightbox.play")}
              >
                {isAudioPlaying ? (
                  <Pause className="w-6 h-6 fill-current" />
                ) : (
                  <Play className="w-6 h-6 fill-current ml-1" />
                )}
              </button>

              <div className="flex items-center space-x-2">
                <button
                  type="button"
                  onClick={toggleAudioMute}
                  className="p-2 rounded-xl bg-[#292929] border border-[#363636] text-[#999999] hover:text-white transition-colors"
                  title={isAudioMuted ? t("assets.lightbox.unmute") : t("assets.lightbox.mute")}
                >
                  {isAudioMuted || audioVolume === 0 ? (
                    <VolumeX className="w-5 h-5 text-rose-400" />
                  ) : (
                    <Volume2 className="w-5 h-5 text-[#FF9000]" />
                  )}
                </button>
                <input
                  type="range"
                  min={0}
                  max={1}
                  step={0.05}
                  value={isAudioMuted ? 0 : audioVolume}
                  onChange={handleAudioVolume}
                  className="w-20 h-1 bg-[#292929] rounded appearance-none cursor-pointer accent-[#FF9000]"
                />
              </div>
            </div>
          </div>
        ) : (
          /* Static Image Canvas with smooth 100%-400% zoom & drag pan */
          <div
            className={`relative w-full h-full flex items-center justify-center overflow-hidden ${
              isPanning
                ? "cursor-grabbing"
                : zoom > 1.01
                ? "cursor-grab"
                : "cursor-zoom-in"
            }`}
            onWheel={(e) => {
              e.preventDefault();
              e.stopPropagation();
              const factor = e.deltaY < 0 ? 1.18 : 1 / 1.18;
              setZoom((z) => {
                const next = Math.max(1, Math.min(4, Number((z * factor).toFixed(3))));
                if (next <= 1.01) setPan({ x: 0, y: 0 });
                return next;
              });
            }}
            onAuxClick={(e) => {
              if (e.button === 1) e.preventDefault();
            }}
            onPointerDown={(e) => {
              e.stopPropagation();
              if (zoom > 1.01 && (e.button === 0 || e.button === 1)) {
                try {
                  e.currentTarget.setPointerCapture(e.pointerId);
                } catch {
                  // ignore
                }
                panDragRef.current = {
                  startX: e.clientX,
                  startY: e.clientY,
                  origPanX: pan.x,
                  origPanY: pan.y,
                  pointerId: e.pointerId,
                  moved: false,
                };
                setIsPanning(true);
              }
            }}
            onPointerMove={(e) => {
              const st = panDragRef.current;
              if (!st || st.pointerId !== e.pointerId) return;
              const dx = e.clientX - st.startX;
              const dy = e.clientY - st.startY;
              if (Math.abs(dx) > 4 || Math.abs(dy) > 4) st.moved = true;
              setPan({ x: st.origPanX + dx, y: st.origPanY + dy });
            }}
            onPointerUp={(e) => {
              const st = panDragRef.current;
              if (!st || st.pointerId !== e.pointerId) return;
              panDragRef.current = null;
              setIsPanning(false);
              try {
                if (e.currentTarget.hasPointerCapture(e.pointerId)) {
                  e.currentTarget.releasePointerCapture(e.pointerId);
                }
              } catch {
                // ignore
              }
            }}
            onPointerCancel={() => {
              panDragRef.current = null;
              setIsPanning(false);
            }}
            onClick={(e) => {
              e.stopPropagation();
              if (zoom <= 1.01) {
                setZoom(2);
              }
            }}
            onDoubleClick={(e) => {
              e.stopPropagation();
              if (zoom > 1.01) {
                setZoom(1);
                setPan({ x: 0, y: 0 });
              }
            }}
          >
            {imageError ? (
              <div className="p-8 rounded-2xl bg-[#1B1B1B] border border-[#363636] text-center text-[#999999] max-w-sm">
                <ImageIcon className="w-12 h-12 mx-auto mb-2 opacity-50" />
                <p className="text-sm font-semibold text-white mb-1">{t("assets.lightbox.fileUnavailable")}</p>
                <p className="text-xs font-mono break-all text-[#999999]">{asset.path}</p>
              </div>
            ) : (
              <>
                <img
                  src={displaySrc}
                  alt={asset.filename}
                  draggable={false}
                  onError={() => setImageError(true)}
                  style={{
                    transform: `translate(${pan.x}px, ${pan.y}px) scale(${zoom})`,
                    transformOrigin: "center center",
                  }}
                  className={`max-h-[calc(100vh-60px)] max-w-full object-contain rounded-lg shadow-2xl select-none ${
                    asset.has_alpha ? "xaxix-checkerboard" : ""
                  }`}
                />
                {asset.has_alpha && (
                  <span className="pointer-events-none absolute top-16 left-4 z-20 px-1.5 py-0.5 rounded-md text-[10px] font-bold tracking-wide bg-black/75 text-brand-accent border border-brand-accent/40 backdrop-blur-sm">
                    {t("prompt.section.alphaBadge")}
                  </span>
                )}
              </>
            )}
          </div>
        )}
      </div>

      {/* Right Metadata Sidebar (~380px, #1B1B1B) */}
      <div
        className="w-[380px] shrink-0 bg-[#1B1B1B] border-l border-[#363636] flex flex-col h-full overflow-hidden z-20 shadow-2xl"
        onClick={(e) => e.stopPropagation()}
      >
        {/* Sidebar Header */}
        <div className="p-4 border-b border-[#363636] flex items-center justify-between">
          <div className="flex items-center space-x-2">
            <span
              className={`inline-flex items-center space-x-1 px-2.5 py-0.5 rounded-md text-xs font-bold border ${badge.className}`}
            >
              <BadgeIcon className="w-3.5 h-3.5" />
              <span>{badge.label}</span>
            </span>
            {asset.engine === "moody_v8" && (
              <span className="inline-flex items-center px-2 py-0.5 rounded-md text-[11px] font-bold bg-[#FFA31A]/15 text-[#FFA31A] border border-[#FFA31A]/40">
                Moody V8
              </span>
            )}
            {(asset.engine === "ideogram46" || (asset.engine || "").toLowerCase().includes("ideogram")) && (
              <span className="inline-flex items-center px-2 py-0.5 rounded-md text-[11px] font-bold bg-brand-accent/15 text-brand-accent border border-brand-accent/40">
                Ideogram 4.6
              </span>
            )}
            {(asset.engine === "qwen_21" || (asset.engine || "").toLowerCase().includes("qwen")) && (
              <span className="inline-flex items-center px-2 py-0.5 rounded-md text-[11px] font-bold bg-brand-accent/15 text-brand-accent border border-brand-accent/40">
                Qwen Image 2.1
              </span>
            )}
            {(asset.engine === "moss_mix" || (asset.engine || "").toLowerCase().includes("moss")) && (
              <span className="inline-flex items-center px-2 py-0.5 rounded-md text-[11px] font-bold bg-brand-accent/15 text-brand-accent border border-brand-accent/40">
                MOSS PM
              </span>
            )}
            {((asset.engine || "").toLowerCase() === "pornmaster_v4" || (asset.engine || "").toLowerCase() === "pornmaster") && ( // legacy fallback display
              <span className="inline-flex items-center px-2 py-0.5 rounded-md text-[11px] font-bold bg-brand-accent/15 text-brand-accent border border-brand-accent/40">
                FLUX Klein 9B PM
              </span>
            )}
            <span className="text-xs font-mono text-[#999999]">
              {isVideo || isAudio
                ? asset.duration
                  ? t("assets.lightbox.durSecRound", { s: Math.round(asset.duration) })
                  : "Auto"
                : asset.width > 0 && asset.height > 0
                ? `${asset.width}×${asset.height}`
                : "Auto"}
            </span>
          </div>

          <button
            type="button"
            onClick={onClose}
            title={t("assets.lightbox.closeEsc")}
            className="p-1.5 rounded-lg text-[#999999] hover:text-white hover:bg-[#292929] transition-colors"
          >
            <X className="w-5 h-5" />
          </button>
        </div>

        {/* Sidebar Content (Scrollable) */}
        <div className="flex-1 overflow-y-auto p-4 space-y-4">
          {/* Filename & Date */}
          <div>
            <h3
              className="text-sm font-bold text-white break-all leading-snug"
              title={asset.filename}
            >
              {asset.filename}
            </h3>
            <div className="flex items-center space-x-1.5 text-xs text-[#999999] mt-1">
              <Calendar className="w-3.5 h-3.5" />
              <span>{formatDate(asset.created_at)}</span>
            </div>
          </div>

          {/* Quick 1-Click Action Buttons Block */}
          <div className="p-3 rounded-xl bg-[#292929]/50 border border-[#363636] space-y-2">
            <div className="text-[11px] font-bold text-[#FF9000] uppercase tracking-wider mb-2">
              {t("assets.lightbox.quickActions")}
            </div>

            {/* Video-Specific Action Buttons */}
            {isVideo ? (
              <div className="space-y-2">
                {/* 1. Continue with last frame (I2V) */}
                <button
                  type="button"
                  onClick={() => {
                    if (onContinueWithLastFrame) {
                      onContinueWithLastFrame(asset);
                    } else if (onSendToVideoI2V) {
                      onSendToVideoI2V(asset);
                    }
                    onClose();
                  }}
                  className="w-full flex items-center justify-center space-x-2 px-3 py-2.5 bg-[#FF9000] hover:bg-[#E07E00] text-black font-extrabold text-xs rounded-lg transition-all shadow-md shadow-[#FF9000]/10 active:scale-95 cursor-pointer"
                >
                  <FastForward className="w-4 h-4 stroke-[2.5]" />
                  <span>{t("assets.lightbox.continueI2v")}</span>
                </button>

                {asset.asset_type === "character_sheet" &&
                  sheetPanelsResp &&
                  sheetPanelsResp.panels.length > 0 && (
                    <div className="p-2.5 rounded-xl bg-brand-black/60 border border-brand-border space-y-2">
                      <div className="flex items-center justify-between gap-2">
                        <span className="text-[11px] font-bold text-white">
                          {t("assets.lightbox.sheetAngles", { count: sheetPanelsResp.panels.length })}
                        </span>
                        <span className="text-[10px] font-mono text-brand-muted">
                          {sheetPanelsResp.source === "direct" ? t("assets.lightbox.sourceDirect") : t("assets.lightbox.sourceCrop")}
                        </span>
                      </div>
                      <div className="grid grid-cols-3 gap-1.5">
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
                              title={`${p.label_ru} (${p.width}×${p.height})${p.headless ? t("assets.lightbox.headlessSuffix") : ""}`}
                              className={`relative h-14 rounded-lg border overflow-hidden transition-all cursor-pointer ${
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
                                  checked
                                    ? "bg-brand-accent text-black"
                                    : "bg-black/75 text-brand-muted border border-brand-border"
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
                      {(() => {
                        const chosen = sheetPanelsResp.panels.filter((p, idx) =>
                          selectedPanelKeys.has(`${p.order}_${p.role}_${idx}`)
                        );
                        const isOutfit4 =
                          sheetPanelsResp.layout === "outfit_4" ||
                          sheetPanelsResp.layout === "outfit4";
                        return (
                          <div className="flex flex-wrap gap-1.5">
                            {onSendPanelsToVideoRef2VA && (
                              <button
                                type="button"
                                disabled={chosen.length === 0}
                                onClick={() => {
                                  onSendPanelsToVideoRef2VA(chosen, false, asset);
                                  onClose();
                                }}
                                className="flex-1 flex items-center justify-center space-x-1.5 px-2.5 py-1.5 bg-brand-accent hover:bg-brand-accent-hover disabled:opacity-40 text-black text-xs font-extrabold rounded-lg transition-colors cursor-pointer"
                              >
                                <Layers className="w-3.5 h-3.5" />
                                <span>{t("assets.lightbox.panelsToVideo", { count: chosen.length })}</span>
                              </button>
                            )}
                            {onSendPanelsToVideoRef2VA && isOutfit4 && (
                              <button
                                type="button"
                                disabled={chosen.length === 0}
                                onClick={() => {
                                  onSendPanelsToVideoRef2VA(chosen, true, asset);
                                  onClose();
                                }}
                                className="px-2.5 py-1.5 bg-brand-input hover:bg-brand-border disabled:opacity-40 text-white text-xs font-semibold rounded-lg border border-brand-border transition-colors cursor-pointer"
                                title={t("assets.lightbox.appendCurrentTitle")}
                              >
                                {t("assets.lightbox.appendCurrent")}
                              </button>
                            )}
                            {onOpenInExplorer && sheetPanelsResp.panels_dir && (
                              <button
                                type="button"
                                onClick={() => onOpenInExplorer(sheetPanelsResp.panels_dir!)}
                                className="px-2.5 py-1.5 bg-brand-input hover:bg-brand-border text-white text-xs font-semibold rounded-lg border border-brand-border transition-colors cursor-pointer"
                                title={t("assets.lightbox.openPanelsFolderTitle")}
                              >
                                <FolderOpen className="w-3.5 h-3.5 text-brand-accent" />
                              </button>
                            )}
                          </div>
                        );
                      })()}
                    </div>
                  )}

                <div className="grid grid-cols-2 gap-2 pt-1">
                  {/* 2. Use as Reference (Ref2VA) */}
                  <button
                    type="button"
                    onClick={() => {
                      if (onUseAsReference) {
                        onUseAsReference(asset);
                      } else if (onSendToVideoRef2VA) {
                        onSendToVideoRef2VA(asset);
                      }
                      onClose();
                    }}
                    className="flex items-center justify-center space-x-1.5 px-2.5 py-2 bg-[#292929] hover:bg-[#363636] text-white text-xs font-semibold rounded-lg border border-[#363636] transition-colors"
                    title={t("assets.lightbox.useRef2vaTitle")}
                  >
                    <Layers className="w-3.5 h-3.5 text-[#FF9000]" />
                    <span className="truncate">{t("assets.lightbox.toRef2va")}</span>
                  </button>

                  {/* 3. Repeat Prompt */}
                  {onRepeatPrompt && (
                    <button
                      type="button"
                      onClick={() => {
                        onRepeatPrompt(asset);
                        onClose();
                      }}
                      className="flex items-center justify-center space-x-1.5 px-2.5 py-2 bg-[#292929] hover:bg-[#363636] text-white text-xs font-semibold rounded-lg border border-[#363636] transition-colors"
                      title={t("assets.lightbox.repeatPromptTitle")}
                    >
                      <RotateCcw className="w-3.5 h-3.5 text-[#FF9000]" />
                      <span className="truncate">{t("assets.lightbox.repeatPrompt")}</span>
                    </button>
                  )}
                </div>

                {/* Video Upscaler */}
                {onUpscaleVideoAsset && (
                  <div className="space-y-1.5 pt-1">
                    <VideoUpscalePopoverButton
                      width={asset.width > 0 ? asset.width : sidecar?.width}
                      height={asset.height > 0 ? asset.height : sidecar?.height}
                      isRtxVsrInstalled={isRtxVsrInstalled}
                      supportsRtxVsr={supportsRtxVsr}
                      isSeedvr2Installed={isSeedvr2Installed}
                      isUpscaling={isUpscaling}
                      disabled={Boolean(isGenerationBusy && !isUpscaling)}
                      placement="inline"
                      onStartUpscale={(method, targetPreset) =>
                        onUpscaleVideoAsset(asset, method, targetPreset)
                      }
                      onSendToRemaster2k={
                        onSendToRemaster2k
                          ? () => {
                              onClose();
                              onSendToRemaster2k(asset);
                            }
                          : undefined
                      }
                    />
                    {isUpscaling && (
                      <div className="flex items-center justify-between gap-2 px-2.5 py-1.5 rounded-lg bg-brand-accent/10 border border-brand-accent/30 text-[11px]">
                        <span className="text-brand-accent font-semibold truncate">
                          {upscaleStatusText || t("assets.lightbox.upscalingVideoFallback")}
                        </span>
                        {onCancelUpscale && (
                          <button
                            type="button"
                            onClick={onCancelUpscale}
                            className="text-rose-300 hover:text-rose-200 font-bold shrink-0 cursor-pointer"
                          >
                            {t("assets.lightbox.stop")}
                          </button>
                        )}
                      </div>
                    )}
                    {upscaleError && (
                      <div className="px-2.5 py-1.5 rounded-lg bg-rose-500/10 border border-rose-500/30 text-[11px] text-rose-300">
                        {upscaleError}
                      </div>
                    )}
                  </div>
                )}

                {/* 3c. Character Swap in Video */}
                {isVideo && onSendToCharSwap && (
                  <button
                    type="button"
                    onClick={() => {
                      onClose();
                      onSendToCharSwap(asset);
                    }}
                    className="w-full flex items-center justify-center gap-2 px-3 py-2 rounded-lg bg-brand-input hover:bg-brand-accent/15 text-brand-text hover:text-brand-accent border border-brand-border hover:border-brand-accent/40 text-xs font-semibold transition-colors cursor-pointer"
                    title={t("assets.lightbox.charSwapTitle")}
                  >
                    <UserCheck className="w-3.5 h-3.5 text-brand-accent" />
                    <span>{t("assets.lightbox.charSwapBtn")}</span>
                  </button>
                )}

                {/* 4. Open in Folder */}
                <button
                  type="button"
                  onClick={handleOpenFolder}
                  className="w-full flex items-center justify-center space-x-1.5 py-2 px-3 bg-[#1B1B1B] hover:bg-[#292929] text-white text-xs font-semibold rounded-lg border border-[#363636] transition-colors"
                >
                  <FolderOpen className="w-3.5 h-3.5 text-[#FF9000]" />
                  <span>{t("assets.lightbox.openInFolder")}</span>
                </button>
              </div>
            ) : isAudio ? (
              /* Audio-Specific Actions */
              <div className="space-y-2">
                <button
                  type="button"
                  onClick={() => {
                    if (onUseAsReference) {
                      onUseAsReference(asset);
                    } else if (onSendToVideoRef2VA) {
                      onSendToVideoRef2VA(asset);
                    }
                    onClose();
                  }}
                  className="w-full flex items-center justify-center space-x-2 px-3 py-2 bg-[#FF9000] hover:bg-[#E07E00] text-black font-extrabold text-xs rounded-lg transition-all shadow-md shadow-[#FF9000]/10 active:scale-95"
                >
                  <Layers className="w-4 h-4 stroke-[2.5]" />
                  <span>{t("assets.lightbox.useAudioRef2va")}</span>
                </button>

                {asset.asset_type === "character_sheet" &&
                  sheetPanelsResp &&
                  sheetPanelsResp.panels.length > 0 && (
                    <div className="p-2.5 rounded-xl bg-brand-black/60 border border-brand-border space-y-2">
                      <div className="flex items-center justify-between gap-2">
                        <span className="text-[11px] font-bold text-white">
                          {t("assets.lightbox.sheetAngles", { count: sheetPanelsResp.panels.length })}
                        </span>
                        <span className="text-[10px] font-mono text-brand-muted">
                          {sheetPanelsResp.source === "direct" ? t("assets.lightbox.sourceDirect") : t("assets.lightbox.sourceCrop")}
                        </span>
                      </div>
                      <div className="grid grid-cols-3 gap-1.5">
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
                              title={`${p.label_ru} (${p.width}×${p.height})${p.headless ? t("assets.lightbox.headlessSuffix") : ""}`}
                              className={`relative h-14 rounded-lg border overflow-hidden transition-all cursor-pointer ${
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
                                  checked
                                    ? "bg-brand-accent text-black"
                                    : "bg-black/75 text-brand-muted border border-brand-border"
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
                      {(() => {
                        const chosen = sheetPanelsResp.panels.filter((p, idx) =>
                          selectedPanelKeys.has(`${p.order}_${p.role}_${idx}`)
                        );
                        const isOutfit4 =
                          sheetPanelsResp.layout === "outfit_4" ||
                          sheetPanelsResp.layout === "outfit4";
                        return (
                          <div className="flex flex-wrap gap-1.5">
                            {onSendPanelsToVideoRef2VA && (
                              <button
                                type="button"
                                disabled={chosen.length === 0}
                                onClick={() => {
                                  onSendPanelsToVideoRef2VA(chosen, false, asset);
                                  onClose();
                                }}
                                className="flex-1 flex items-center justify-center space-x-1.5 px-2.5 py-1.5 bg-brand-accent hover:bg-brand-accent-hover disabled:opacity-40 text-black text-xs font-extrabold rounded-lg transition-colors cursor-pointer"
                              >
                                <Layers className="w-3.5 h-3.5" />
                                <span>{t("assets.lightbox.panelsToVideo", { count: chosen.length })}</span>
                              </button>
                            )}
                            {onSendPanelsToVideoRef2VA && isOutfit4 && (
                              <button
                                type="button"
                                disabled={chosen.length === 0}
                                onClick={() => {
                                  onSendPanelsToVideoRef2VA(chosen, true, asset);
                                  onClose();
                                }}
                                className="px-2.5 py-1.5 bg-brand-input hover:bg-brand-border disabled:opacity-40 text-white text-xs font-semibold rounded-lg border border-brand-border transition-colors cursor-pointer"
                                title={t("assets.lightbox.appendCurrentTitle")}
                              >
                                {t("assets.lightbox.appendCurrent")}
                              </button>
                            )}
                            {onOpenInExplorer && sheetPanelsResp.panels_dir && (
                              <button
                                type="button"
                                onClick={() => onOpenInExplorer(sheetPanelsResp.panels_dir!)}
                                className="px-2.5 py-1.5 bg-brand-input hover:bg-brand-border text-white text-xs font-semibold rounded-lg border border-brand-border transition-colors cursor-pointer"
                                title={t("assets.lightbox.openPanelsFolderTitle")}
                              >
                                <FolderOpen className="w-3.5 h-3.5 text-brand-accent" />
                              </button>
                            )}
                          </div>
                        );
                      })()}
                    </div>
                  )}

                <div className="grid grid-cols-2 gap-2 pt-1">
                  {onRepeatPrompt && (
                    <button
                      type="button"
                      onClick={() => {
                        onRepeatPrompt(asset);
                        onClose();
                      }}
                      className="flex items-center justify-center space-x-1.5 px-2.5 py-2 bg-[#292929] hover:bg-[#363636] text-white text-xs font-semibold rounded-lg border border-[#363636] transition-colors"
                    >
                      <RotateCcw className="w-3.5 h-3.5 text-[#FF9000]" />
                      <span className="truncate">{t("assets.lightbox.repeatShort")}</span>
                    </button>
                  )}
                  <button
                    type="button"
                    onClick={handleOpenFolder}
                    className="flex items-center justify-center space-x-1.5 px-2.5 py-2 bg-[#292929] hover:bg-[#363636] text-white text-xs font-semibold rounded-lg border border-[#363636] transition-colors"
                  >
                    <FolderOpen className="w-3.5 h-3.5 text-[#FF9000]" />
                    <span className="truncate">{t("assets.lightbox.inFolderShort")}</span>
                  </button>
                </div>
              </div>
            ) : (
              /* Standard Image Actions */
              <>
                {onRepeatPrompt && (
                  <button
                    type="button"
                    onClick={() => {
                      onRepeatPrompt(asset);
                      onClose();
                    }}
                    className="w-full flex items-center justify-center space-x-2 px-3 py-2 bg-[#FF9000] hover:bg-[#E07E00] text-black font-extrabold text-xs rounded-lg transition-all shadow-md shadow-[#FF9000]/10 active:scale-95"
                  >
                    <RotateCcw className="w-4 h-4 stroke-[2.5]" />
                    <span>{t("assets.lightbox.repeatPrompt")}</span>
                  </button>
                )}

                {onUpscaleAsset && (
                  <div className="space-y-1.5 pt-1">
                    <UpscalePopoverButton
                      width={asset.width > 0 ? asset.width : sidecar?.width}
                      height={asset.height > 0 ? asset.height : sidecar?.height}
                      isSeedvr2Installed={isSeedvr2Installed}
                      isUpscaling={isUpscaling}
                      disabled={Boolean(isGenerationBusy && !isUpscaling)}
                      placement="inline"
                      onStartUpscale={(scale, method) => onUpscaleAsset(asset, scale, method)}
                    />
                    {onRefineDetailsAsset && (
                      <button
                        type="button"
                        disabled={Boolean(isUpscaling || isGenerationBusy)}
                        onClick={() => onRefineDetailsAsset(asset)}
                        className="w-full flex items-center justify-center gap-1.5 px-3 py-2 rounded-lg bg-brand-input hover:bg-brand-border text-white text-xs font-semibold border border-brand-border hover:border-brand-accent transition-all cursor-pointer disabled:opacity-50"
                        title={t("assets.lightbox.refineDetailTitle")}
                      >
                        <Focus className="w-3.5 h-3.5 text-brand-accent" />
                        <span>{t("assets.lightbox.refineDetailBtn")}</span>
                      </button>
                    )}
                    {isUpscaling && (
                      <div className="flex items-center justify-between gap-2 px-2.5 py-1.5 rounded-lg bg-brand-accent/10 border border-brand-accent/30 text-[11px]">
                        <span className="text-brand-accent font-semibold truncate">
                          {upscaleStatusText || t("assets.lightbox.upscalingFallback")}
                        </span>
                        {onCancelUpscale && (
                          <button
                            type="button"
                            onClick={onCancelUpscale}
                            className="text-rose-300 hover:text-rose-200 font-bold shrink-0 cursor-pointer"
                          >
                            {t("assets.lightbox.stop")}
                          </button>
                        )}
                      </div>
                    )}
                    {upscaleError && (
                      <div className="px-2.5 py-1.5 rounded-lg bg-rose-500/10 border border-rose-500/30 text-[11px] text-rose-300">
                        {upscaleError}
                      </div>
                    )}
                  </div>
                )}

                {asset.asset_type === "character_sheet" &&
                  sheetPanelsResp &&
                  sheetPanelsResp.panels.length > 0 && (
                    <div className="p-2.5 rounded-xl bg-brand-black/60 border border-brand-border space-y-2">
                      <div className="flex items-center justify-between gap-2">
                        <span className="text-[11px] font-bold text-white">
                          {t("assets.lightbox.sheetAngles", { count: sheetPanelsResp.panels.length })}
                        </span>
                        <span className="text-[10px] font-mono text-brand-muted">
                          {sheetPanelsResp.source === "direct" ? t("assets.lightbox.sourceDirect") : t("assets.lightbox.sourceCrop")}
                        </span>
                      </div>
                      <div className="grid grid-cols-3 gap-1.5">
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
                              title={`${p.label_ru} (${p.width}×${p.height})${p.headless ? t("assets.lightbox.headlessSuffix") : ""}`}
                              className={`relative h-14 rounded-lg border overflow-hidden transition-all cursor-pointer ${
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
                                  checked
                                    ? "bg-brand-accent text-black"
                                    : "bg-black/75 text-brand-muted border border-brand-border"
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
                      {(() => {
                        const chosen = sheetPanelsResp.panels.filter((p, idx) =>
                          selectedPanelKeys.has(`${p.order}_${p.role}_${idx}`)
                        );
                        const isOutfit4 =
                          sheetPanelsResp.layout === "outfit_4" ||
                          sheetPanelsResp.layout === "outfit4";
                        return (
                          <div className="flex flex-wrap gap-1.5">
                            {onSendPanelsToVideoRef2VA && (
                              <button
                                type="button"
                                disabled={chosen.length === 0}
                                onClick={() => {
                                  onSendPanelsToVideoRef2VA(chosen, false, asset);
                                  onClose();
                                }}
                                className="flex-1 flex items-center justify-center space-x-1.5 px-2.5 py-1.5 bg-brand-accent hover:bg-brand-accent-hover disabled:opacity-40 text-black text-xs font-extrabold rounded-lg transition-colors cursor-pointer"
                              >
                                <Layers className="w-3.5 h-3.5" />
                                <span>{t("assets.lightbox.panelsToVideo", { count: chosen.length })}</span>
                              </button>
                            )}
                            {onSendPanelsToVideoRef2VA && isOutfit4 && (
                              <button
                                type="button"
                                disabled={chosen.length === 0}
                                onClick={() => {
                                  onSendPanelsToVideoRef2VA(chosen, true, asset);
                                  onClose();
                                }}
                                className="px-2.5 py-1.5 bg-brand-input hover:bg-brand-border disabled:opacity-40 text-white text-xs font-semibold rounded-lg border border-brand-border transition-colors cursor-pointer"
                                title={t("assets.lightbox.appendCurrentTitle")}
                              >
                                {t("assets.lightbox.appendCurrent")}
                              </button>
                            )}
                            {onOpenInExplorer && sheetPanelsResp.panels_dir && (
                              <button
                                type="button"
                                onClick={() => onOpenInExplorer(sheetPanelsResp.panels_dir!)}
                                className="px-2.5 py-1.5 bg-brand-input hover:bg-brand-border text-white text-xs font-semibold rounded-lg border border-brand-border transition-colors cursor-pointer"
                                title={t("assets.lightbox.openPanelsFolderTitle")}
                              >
                                <FolderOpen className="w-3.5 h-3.5 text-brand-accent" />
                              </button>
                            )}
                          </div>
                        );
                      })()}
                    </div>
                  )}

                <div className="grid grid-cols-2 gap-2 pt-1">
                  {/* Send to Ref2Img */}
                  {onSendToRef2Img && (
                    <button
                      type="button"
                      onClick={() => {
                        onSendToRef2Img(asset);
                        onClose();
                      }}
                      className="flex items-center space-x-1.5 px-2.5 py-1.5 bg-[#292929] hover:bg-[#363636] text-white text-xs font-semibold rounded-lg border border-[#363636] transition-colors"
                      title={t("assets.lightbox.toRef2ImgTitle")}
                    >
                      <Layers className="w-3.5 h-3.5 text-[#FF9000]" />
                      <span className="truncate">{t("assets.lightbox.toRef2Img")}</span>
                    </button>
                  )}

                  {/* Send to Edit */}
                  {onSendToEdit && (
                    <button
                      type="button"
                      onClick={() => {
                        onSendToEdit(asset);
                        onClose();
                      }}
                      className="flex items-center space-x-1.5 px-2.5 py-1.5 bg-[#292929] hover:bg-[#363636] text-white text-xs font-semibold rounded-lg border border-[#363636] transition-colors"
                      title={t("assets.lightbox.toEditTitle")}
                    >
                      <Scissors className="w-3.5 h-3.5 text-[#FF9000]" />
                      <span className="truncate">{t("assets.lightbox.toEdit")}</span>
                    </button>
                  )}

                  {/* Send to CharSheet */}
                  {onSendToCharSheet && (
                    <button
                      type="button"
                      onClick={() => {
                        onSendToCharSheet(asset);
                        onClose();
                      }}
                      className="flex items-center space-x-1.5 px-2.5 py-1.5 bg-[#292929] hover:bg-[#363636] text-white text-xs font-semibold rounded-lg border border-[#363636] transition-colors"
                      title={t("assets.lightbox.toCharSheetTitle")}
                    >
                      <Users className="w-3.5 h-3.5 text-[#FF9000]" />
                      <span className="truncate">{t("assets.lightbox.toCharSheet")}</span>
                    </button>
                  )}

                  {/* Send to Adonis Restoration */}
                  {onSendToRestore && (
                    <button
                      type="button"
                      onClick={() => {
                        onSendToRestore(asset);
                        onClose();
                      }}
                      className="flex items-center space-x-1.5 px-2.5 py-1.5 bg-brand-input hover:bg-brand-border text-brand-text text-xs font-semibold rounded-lg border border-brand-border hover:border-brand-accent/60 transition-colors cursor-pointer"
                      title={t("assets.lightbox.toAdonisTitle")}
                    >
                      <Sparkles className="w-3.5 h-3.5 text-brand-accent" />
                      <span className="truncate">{t("assets.lightbox.toAdonis")}</span>
                    </button>
                  )}

                  {/* Send to Video I2V */}
                  {(onContinueWithLastFrame || onSendToVideoI2V) && (
                    <button
                      type="button"
                      onClick={() => {
                        if (onContinueWithLastFrame) onContinueWithLastFrame(asset);
                        else if (onSendToVideoI2V) onSendToVideoI2V(asset);
                        onClose();
                      }}
                      className="flex items-center space-x-1.5 px-2.5 py-1.5 bg-[#292929] hover:bg-[#363636] text-white text-xs font-semibold rounded-lg border border-[#363636] transition-colors"
                      title={t("assets.lightbox.toI2vTitle")}
                    >
                      <Film className="w-3.5 h-3.5 text-[#FF9000]" />
                      <span className="truncate">{t("assets.lightbox.toI2v")}</span>
                    </button>
                  )}

                  {/* Send to Video Ref2VA */}
                  {(onUseAsReference || onSendToVideoRef2VA) && (
                    <button
                      type="button"
                      onClick={() => {
                        if (onUseAsReference) onUseAsReference(asset);
                        else if (onSendToVideoRef2VA) onSendToVideoRef2VA(asset);
                        onClose();
                      }}
                      className="flex items-center space-x-1.5 px-2.5 py-1.5 bg-[#292929] hover:bg-[#363636] text-white text-xs font-semibold rounded-lg border border-[#363636] transition-colors"
                      title={
                        asset.asset_type === "character_sheet"
                          ? t("assets.lightbox.toRef2vaSheetTitle")
                          : t("assets.lightbox.toRef2vaTitle")
                      }
                    >
                      <Camera className="w-3.5 h-3.5 text-[#FF9000]" />
                      <span className="truncate">
                        {asset.asset_type === "character_sheet" ? t("assets.lightbox.fullSheet") : t("assets.lightbox.toRef2vaShort")}
                      </span>
                    </button>
                  )}

                  {/* Save as Character */}
                  {onSaveAsCharacter && (
                    <button
                      type="button"
                      onClick={() => {
                        onSaveAsCharacter(asset, sheetPanelsResp?.panels, sidecar);
                        onClose();
                      }}
                      className="flex items-center space-x-1.5 px-2.5 py-1.5 bg-[#292929] hover:bg-[#363636] text-white text-xs font-semibold rounded-lg border border-[#363636] transition-colors cursor-pointer"
                      title={t("assets.lightbox.toCharactersTitle")}
                    >
                      <Users className="w-3.5 h-3.5 text-[#FF9000]" />
                      <span className="truncate">{t("assets.lightbox.toCharacters")}</span>
                    </button>
                  )}

                  {/* Save clean copy without metadata (PNG/JPEG/WebP -> system Pictures folder) */}
                  {onSaveWithoutMetadata && (
                    <button
                      type="button"
                      disabled={isSavingClean}
                      onClick={async () => {
                        setIsSavingClean(true);
                        setSavedCleanOk(false);
                        try {
                          const saved = await onSaveWithoutMetadata(asset);
                          if (saved) {
                            setSavedCleanOk(true);
                            setTimeout(() => setSavedCleanOk(false), 2500);
                          }
                        } finally {
                          setIsSavingClean(false);
                        }
                      }}
                      className="col-span-2 flex items-center justify-center space-x-1.5 px-2.5 py-1.5 bg-[#292929] hover:bg-[#363636] text-white text-xs font-semibold rounded-lg border border-[#363636] transition-colors cursor-pointer disabled:opacity-50"
                      title={t("assets.lightbox.saveCleanTitle")}
                    >
                      {savedCleanOk ? (
                        <>
                          <Check className="w-3.5 h-3.5 text-emerald-400" />
                          <span className="text-emerald-300">{t("assets.lightbox.savedClean")}</span>
                        </>
                      ) : (
                        <>
                          <Download className="w-3.5 h-3.5 text-[#FF9000]" />
                          <span>
                            {isSavingClean ? t("assets.lightbox.savingClean") : t("assets.lightbox.saveCleanBtn")}
                          </span>
                        </>
                      )}
                    </button>
                  )}
                </div>
              </>
            )}
          </div>

          {/* Original User Prompt (from sidecar JSON) */}
          {sidecar?.user_prompt && (
            <div className="space-y-1.5">
              <div className="flex items-center justify-between">
                <span className="text-[11px] font-bold text-[#FF9000] uppercase tracking-wider">
                  {t("assets.lightbox.userPrompt")}
                </span>
                <button
                  type="button"
                  onClick={() => copyToClipboard(sidecar.user_prompt || "", "user_prompt")}
                  className="flex items-center space-x-1 text-[11px] text-[#FF9000] hover:underline"
                >
                  {copiedField === "user_prompt" ? (
                    <>
                      <Check className="w-3 h-3" />
                      <span>{t("assets.lightbox.copied")}</span>
                    </>
                  ) : (
                    <>
                      <Copy className="w-3 h-3" />
                      <span>{t("assets.lightbox.copy")}</span>
                    </>
                  )}
                </button>
              </div>
              <div className="p-2.5 rounded-lg bg-[#292929]/80 border border-[#FF9000]/30 text-xs text-white leading-relaxed max-h-32 overflow-y-auto">
                {sidecar.user_prompt}
              </div>
            </div>
          )}

          {/* English Prompt */}
          {(asset.prompt_en || sidecar?.prompt_en) && (
            <div className="space-y-1.5">
              <div className="flex items-center justify-between">
                <span className="text-[11px] font-bold text-white uppercase tracking-wider">
                  {t("assets.lightbox.genPromptEn")}
                </span>
                <button
                  type="button"
                  onClick={() => copyToClipboard(asset.prompt_en || sidecar?.prompt_en || "", "prompt_en")}
                  className="flex items-center space-x-1 text-[11px] text-[#FF9000] hover:underline"
                >
                  {copiedField === "prompt_en" ? (
                    <>
                      <Check className="w-3 h-3" />
                      <span>{t("assets.lightbox.copied")}</span>
                    </>
                  ) : (
                    <>
                      <Copy className="w-3 h-3" />
                      <span>{t("assets.lightbox.copy")}</span>
                    </>
                  )}
                </button>
              </div>
              <div className="p-2.5 rounded-lg bg-[#292929] border border-[#363636] text-xs text-white/90 font-mono leading-relaxed max-h-36 overflow-y-auto">
                {asset.prompt_en || sidecar?.prompt_en}
              </div>
            </div>
          )}

          {/* Russian Prompt Translation */}
          {(asset.prompt_ru || sidecar?.prompt_ru) && (
            <div className="space-y-1.5">
              <div className="flex items-center justify-between">
                <span className="text-[11px] font-bold text-[#999999] uppercase tracking-wider">
                  {t("assets.lightbox.userTranslationRu")}
                </span>
                <button
                  type="button"
                  onClick={() => copyToClipboard(asset.prompt_ru || sidecar?.prompt_ru || "", "prompt_ru")}
                  className="flex items-center space-x-1 text-[11px] text-[#FF9000] hover:underline"
                >
                  {copiedField === "prompt_ru" ? (
                    <>
                      <Check className="w-3 h-3" />
                      <span>{t("assets.lightbox.copied")}</span>
                    </>
                  ) : (
                    <>
                      <Copy className="w-3 h-3" />
                      <span>{t("assets.lightbox.copy")}</span>
                    </>
                  )}
                </button>
              </div>
              <div className="p-2.5 rounded-lg bg-[#292929]/50 border border-[#363636] text-xs text-[#999999] leading-relaxed max-h-32 overflow-y-auto">
                {asset.prompt_ru || sidecar?.prompt_ru}
              </div>
            </div>
          )}

          {/* Negative Prompt (from sidecar JSON) */}
          {sidecar?.negative_prompt && (
            <div className="space-y-1.5">
              <div className="flex items-center justify-between">
                <span className="text-[11px] font-bold text-rose-300/90 uppercase tracking-wider">
                  {t("assets.lightbox.negativePrompt")}
                </span>
                <button
                  type="button"
                  onClick={() => copyToClipboard(sidecar.negative_prompt || "", "negative_prompt")}
                  className="flex items-center space-x-1 text-[11px] text-[#FF9000] hover:underline"
                >
                  {copiedField === "negative_prompt" ? (
                    <>
                      <Check className="w-3 h-3" />
                      <span>{t("assets.lightbox.copied")}</span>
                    </>
                  ) : (
                    <>
                      <Copy className="w-3 h-3" />
                      <span>{t("assets.lightbox.copy")}</span>
                    </>
                  )}
                </button>
              </div>
              <div className="p-2.5 rounded-lg bg-[#292929]/50 border border-rose-500/20 text-[11px] text-rose-200/80 font-mono leading-relaxed max-h-24 overflow-y-auto">
                {sidecar.negative_prompt}
              </div>
            </div>
          )}

          {/* LoRA List (with exact weights when sidecar JSON is present) */}
          {((sidecar?.loras && sidecar.loras.length > 0) || (asset.loras && asset.loras.length > 0)) && (
            <div className="space-y-1.5">
              <div className="flex items-center space-x-1.5 text-[11px] font-bold text-white uppercase tracking-wider">
                <Sliders className="w-3.5 h-3.5 text-[#FF9000]" />
                <span>
                  {t("assets.lightbox.usedLoras", { count: sidecar?.loras?.length || asset.loras.length })}
                </span>
              </div>
              <div className="space-y-1">
                {sidecar?.loras && sidecar.loras.length > 0
                  ? sidecar.loras.map((lora, idx) => (
                      <div
                        key={idx}
                        className="flex items-center justify-between px-2.5 py-1.5 rounded-lg bg-[#292929] border border-[#363636] text-xs"
                      >
                        <span className="font-mono text-white/90 truncate mr-2" title={lora.filename}>
                          {lora.filename.replace(/\.safetensors$/i, "")}
                        </span>
                        <span className="text-[10px] text-[#FF9000] font-mono font-bold px-1.5 py-0.5 rounded bg-[#FF9000]/10 border border-[#FF9000]/20 shrink-0">
                          {lora.weight.toFixed(2)}
                        </span>
                      </div>
                    ))
                  : asset.loras.map((lora, idx) => (
                      <div
                        key={idx}
                        className="flex items-center justify-between px-2.5 py-1.5 rounded-lg bg-[#292929] border border-[#363636] text-xs"
                      >
                        <span className="font-mono text-white/90 truncate mr-2" title={lora}>
                          {lora.replace(/\.safetensors$/i, "")}
                        </span>
                        <span className="text-[10px] text-[#FF9000] font-bold px-1.5 py-0.5 rounded bg-[#FF9000]/10 border border-[#FF9000]/20 shrink-0">
                          Active
                        </span>
                      </div>
                    ))}
              </div>
            </div>
          )}

          {/* Parameters Table: Seed, Dimensions, Timing, Model, Sampler, Upscale */}
          <div className="p-3 rounded-xl bg-[#292929]/40 border border-[#363636] space-y-2 text-xs">
            <div className="flex items-center justify-between">
              <span className="text-[#999999]">{t("assets.lightbox.seedLabel")}</span>
              <span className="font-mono text-white font-semibold">
                {asset.seed !== undefined && asset.seed !== null
                  ? asset.seed
                  : sidecar?.seed !== undefined && sidecar?.seed !== null
                  ? sidecar.seed
                  : t("assets.lightbox.seedRandom")}
              </span>
            </div>
            <div className="flex items-center justify-between">
              <span className="text-[#999999]">
                {isVideo || isAudio ? t("assets.lightbox.durationLabel") : t("assets.lightbox.resolutionLabel")}
              </span>
              <span className="font-mono text-white font-semibold">
                {isVideo || isAudio
                  ? asset.duration || sidecar?.duration_sec
                    ? `${t("assets.lightbox.durSecRound", { s: Math.round(asset.duration || sidecar?.duration_sec || 0) })}${
                        sidecar?.fps ? ` · ${sidecar.fps} fps` : ""
                      }`
                    : t("assets.lightbox.auto")
                  : asset.width > 0 && asset.height > 0
                  ? `${asset.width} × ${asset.height}`
                  : t("assets.lightbox.auto")}
              </span>
            </div>
            {isVideo && sidecar && sidecar.width > 0 && sidecar.height > 0 && (
              <div className="flex items-center justify-between">
                <span className="text-[#999999]">{t("assets.lightbox.resolutionLabel")}</span>
                <span className="font-mono text-white font-semibold">
                  {sidecar.target_width && sidecar.target_height
                    ? `${sidecar.width}×${sidecar.height} → ${sidecar.target_width}×${sidecar.target_height}`
                    : `${sidecar.width} × ${sidecar.height}`}
                </span>
              </div>
            )}
            {sidecar?.generation_time_sec !== undefined && sidecar?.generation_time_sec !== null && (
              <div className="flex items-center justify-between">
                <span className="text-[#999999]">{t("assets.lightbox.genTimeLabel")}</span>
                <span className="font-mono text-[#FF9000] font-semibold">
                  {formatGenerationDuration(sidecar.generation_time_sec, t)}
                </span>
              </div>
            )}
            {sidecar?.mode && (
              <div className="flex items-center justify-between">
                <span className="text-[#999999]">{t("assets.lightbox.modeLabel")}</span>
                <span className="text-white font-semibold">
                  {formatModeLabel(sidecar.mode, t)}
                  {sidecar.draft_mode ? t("assets.lightbox.draftSuffix") : ""}
                </span>
              </div>
            )}
            {sidecar?.model && (
              <div className="flex items-center justify-between gap-2">
                <span className="text-[#999999] shrink-0">{t("assets.lightbox.modelLabel")}</span>
                <span className="font-mono text-[11px] text-white/90 truncate" title={sidecar.model}>
                  {sidecar.model.replace(/\.(gguf|safetensors)$/i, "")}
                </span>
              </div>
            )}
            {(sidecar?.steps || sidecar?.cfg !== undefined) && (
              <div className="flex items-center justify-between">
                <span className="text-[#999999]">{t("assets.lightbox.stepsCfgLabel")}</span>
                <span className="font-mono text-white/90">
                  {sidecar.steps ? t("assets.lightbox.stepsCount", { steps: sidecar.steps }) : ""}
                  {sidecar.steps && sidecar.cfg !== undefined && sidecar.cfg !== null ? " · " : ""}
                  {sidecar.cfg !== undefined && sidecar.cfg !== null ? `CFG ${sidecar.cfg}` : ""}
                </span>
              </div>
            )}
            {(sidecar?.sampler || sidecar?.scheduler) && (
              <div className="flex items-center justify-between">
                <span className="text-[#999999]">{t("assets.lightbox.samplerLabel")}</span>
                <span className="font-mono text-white/90">
                  {[sidecar.sampler, sidecar.scheduler].filter(Boolean).join(" / ")}
                </span>
              </div>
            )}
            {sidecar && formatUpscaleLabel(sidecar, t) && (
              <div className="flex items-center justify-between">
                <span className="text-[#999999]">{t("assets.lightbox.upscaleLabel")}</span>
                <span className="text-emerald-400 font-semibold">
                  {formatUpscaleLabel(sidecar, t)}
                </span>
              </div>
            )}
            {isVideo && sidecar?.enable_audio !== undefined && sidecar?.enable_audio !== null && (
              <div className="flex items-center justify-between">
                <span className="text-[#999999]">{t("assets.lightbox.audioStereoLabel")}</span>
                <span className="text-white font-semibold">
                  {sidecar.enable_audio ? t("assets.lightbox.on") : t("assets.lightbox.off")}
                </span>
              </div>
            )}
            {sidecar?.reference_images && sidecar.reference_images.length > 0 && (
              <div className="flex items-center justify-between">
                <span className="text-[#999999]">{t("assets.lightbox.refsCountLabel")}</span>
                <span className="font-mono text-white font-semibold">
                  {t("assets.lightbox.refsPcs", { count: sidecar.reference_images.length })}
                </span>
              </div>
            )}
            {sidecar?.app_version && (
              <div className="flex items-center justify-between pt-1 border-t border-[#363636]/70">
                <span className="text-[#999999]">{t("assets.lightbox.studioVersionLabel")}</span>
                <span className="font-mono text-[11px] text-[#999999]">v{sidecar.app_version}</span>
              </div>
            )}
          </div>

          {/* Disk Path & Explorer */}
          <div className="space-y-1.5">
            <span className="text-[11px] font-bold text-[#999999] uppercase tracking-wider">
              {t("assets.lightbox.diskPath")}
            </span>
            <div className="p-2.5 rounded-lg bg-[#292929] border border-[#363636] space-y-2">
              <p
                className="text-[11px] font-mono text-[#999999] break-all leading-tight select-all"
                title={asset.path}
              >
                {asset.path}
              </p>
              <button
                type="button"
                onClick={handleOpenFolder}
                className="w-full flex items-center justify-center space-x-1.5 py-1.5 px-3 bg-[#1B1B1B] hover:bg-[#363636] text-white text-xs font-semibold rounded border border-[#363636] transition-colors"
              >
                <FolderOpen className="w-3.5 h-3.5 text-[#FF9000]" />
                <span>{t("assets.lightbox.openInFolder")}</span>
              </button>
            </div>
          </div>

          {/* Delete Asset Section (single confirmation modal in GalleryView) */}
          {onDelete && (
            <div className="pt-2 border-t border-[#363636]">
              <button
                type="button"
                onClick={() => {
                  onDelete(asset);
                  onClose();
                }}
                className="w-full flex items-center justify-center space-x-1.5 py-2 text-rose-400 hover:text-rose-300 hover:bg-rose-950/30 rounded-lg text-xs font-semibold transition-colors"
                >
                  <Trash2 className="w-3.5 h-3.5" />
                  <span>{t("assets.lightbox.deleteAsset")}</span>
                </button>
            </div>
          )}
        </div>
      </div>
    </div>
  );
};
