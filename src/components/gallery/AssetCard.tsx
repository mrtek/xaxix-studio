import React, { useState, useRef, useEffect } from "react";
import {
  Star,
  FolderOpen,
  Trash2,
  Users,
  Image as ImageIcon,
  Upload,
  Video as VideoIcon,
  Check,
  Play,
  Pause,
  RotateCcw,
  FastForward,
  Layers,
  Volume2,
  Scissors,
  Stamp,
} from "lucide-react";
import { AssetRecord } from "../../types/gallery";
import { convertFileSrc } from "../../utils/tauri";
import { useI18n } from "../../i18n";

export interface AssetCardProps {
  asset: AssetRecord;
  onOpenLightbox?: (asset: AssetRecord) => void;
  onToggleFavorite?: (asset: AssetRecord) => void;
  onDelete?: (asset: AssetRecord) => void;
  onOpenInExplorer?: (path: string) => void;
  isPickerMode?: boolean;
  isSelected?: boolean;
  showSelectionCheckbox?: boolean;
  onSelect?: (asset: AssetRecord) => void;
  onToggleSelect?: (asset: AssetRecord, shiftKey?: boolean) => void;
  onDoubleClick?: (asset: AssetRecord) => void;
  onSendToEdit?: (asset: AssetRecord) => void;
  onContinueWithLastFrame?: (asset: AssetRecord) => void;
  onUseAsReference?: (asset: AssetRecord) => void;
  onRepeatPrompt?: (asset: AssetRecord) => void;
  onOpenInFolder?: (asset: AssetRecord) => void;
  onApplyWatermark?: (asset: AssetRecord) => void;
}

function formatDuration(sec: number | null | undefined, secSuffixFn: (s: number) => string): string | null {
  if (sec === undefined || sec === null || isNaN(sec) || sec <= 0) return null;
  const s = Math.round(sec);
  const m = Math.floor(s / 60);
  const remS = s % 60;
  if (m > 0) {
    return `${m}:${remS < 10 ? "0" : ""}${remS}`;
  }
  return secSuffixFn(s);
}

const AssetCardInner: React.FC<AssetCardProps> = ({
  asset,
  onOpenLightbox,
  onToggleFavorite,
  onDelete,
  onOpenInExplorer,
  isPickerMode = false,
  isSelected = false,
  showSelectionCheckbox = false,
  onSelect,
  onToggleSelect,
  onDoubleClick,
  onSendToEdit,
  onContinueWithLastFrame,
  onUseAsReference,
  onRepeatPrompt,
  onOpenInFolder,
  onApplyWatermark,
}) => {
  const { t } = useI18n();
  const [imageError, setImageError] = useState(false);

  // Audio playback state (only used on audio cards)
  const [isPlayingAudio, setIsPlayingAudio] = useState(false);
  const [currentTime, setCurrentTime] = useState(0);
  const [audioDuration, setAudioDuration] = useState<number>(asset.duration || 0);
  const audioRef = useRef<HTMLAudioElement | null>(null);

  const isVideo = asset.asset_type === "video";
  const isAudio = asset.asset_type === "audio";
  const isCharSheet = asset.asset_type === "character_sheet";
  const isImported = asset.asset_type === "imported_image";

  const displaySrc = convertFileSrc(asset.path);
  const posterSrc = asset.thumbnail_path ? convertFileSrc(asset.thumbnail_path) : displaySrc;

  // Reset imageError when thumbnail_path upgrades from raw file to cached 384px thumbnail
  useEffect(() => {
    setImageError(false);
  }, [posterSrc]);

  useEffect(() => {
    return () => {
      if (audioRef.current) {
        audioRef.current.pause();
      }
    };
  }, []);

  const durationBadgeText = formatDuration(
    asset.duration || (isAudio && audioDuration ? audioDuration : null),
    (s) => t("assets.assetCard.secSuffix", { s })
  );

  const promptSnippet = asset.prompt_ru || asset.prompt_en || asset.filename;
  const dimsText =
    !isAudio && asset.width > 0 && asset.height > 0 ? `${asset.width}×${asset.height}` : null;

  const handleCardClick = (e: React.MouseEvent) => {
    e.stopPropagation();
    if (isPickerMode) {
      onSelect?.(asset);
    } else if (showSelectionCheckbox && onToggleSelect) {
      onToggleSelect(asset, e.shiftKey);
    } else {
      onOpenLightbox?.(asset);
    }
  };

  const handleCardDoubleClick = (e: React.MouseEvent) => {
    e.stopPropagation();
    if (isPickerMode) {
      onDoubleClick?.(asset);
    } else {
      onOpenLightbox?.(asset);
    }
  };

  const handleOpenFolderClick = (e: React.MouseEvent) => {
    e.stopPropagation();
    if (onOpenInFolder) {
      onOpenInFolder(asset);
    } else {
      onOpenInExplorer?.(asset.path);
    }
  };

  const handleToggleAudioPlay = (e: React.MouseEvent) => {
    e.stopPropagation();
    if (!audioRef.current) return;
    if (isPlayingAudio) {
      audioRef.current.pause();
      setIsPlayingAudio(false);
    } else {
      audioRef.current
        .play()
        .then(() => setIsPlayingAudio(true))
        .catch((err) => console.warn("Audio play failed:", err));
    }
  };

  return (
    <div
      onClick={handleCardClick}
      onDoubleClick={handleCardDoubleClick}
      style={{ contentVisibility: "auto", containIntrinsicSize: "220px 220px" }}
      className={`group relative rounded-xl overflow-hidden cursor-pointer select-none bg-brand-card border transition-colors duration-150 ${
        isSelected
          ? "border-brand-accent ring-2 ring-brand-accent/45"
          : "border-brand-border hover:border-brand-accent/75"
      }`}
    >
      {/* Square Media Frame */}
      <div
        className={`relative aspect-square w-full overflow-hidden flex items-center justify-center ${
          !isVideo && !isAudio && asset.has_alpha ? "xaxix-checkerboard" : "bg-brand-black/60"
        }`}
      >
        {isAudio ? (
          <div className="relative w-full h-full bg-brand-card flex flex-col items-center justify-center p-3 select-none">
            <audio
              ref={audioRef}
              src={displaySrc}
              preload="none"
              onTimeUpdate={() => {
                if (audioRef.current) setCurrentTime(audioRef.current.currentTime);
              }}
              onLoadedMetadata={() => {
                if (audioRef.current && audioRef.current.duration) {
                  setAudioDuration(audioRef.current.duration);
                }
              }}
              onEnded={() => {
                setIsPlayingAudio(false);
                setCurrentTime(0);
              }}
            />

            <div className="flex items-end justify-center gap-1 mb-3 h-9">
              {[35, 65, 100, 50, 85, 95, 75, 45, 80, 55, 35].map((h, i) => (
                <div
                  key={i}
                  className={`w-1 rounded-full transition-all duration-150 ${
                    isPlayingAudio ? "bg-brand-accent animate-pulse" : "bg-brand-border"
                  }`}
                  style={{
                    height: isPlayingAudio ? `${Math.max(20, h * 0.9)}%` : `${h * 0.35}%`,
                    animationDelay: `${i * 70}ms`,
                  }}
                />
              ))}
            </div>

            <button
              type="button"
              onClick={handleToggleAudioPlay}
              title={isPlayingAudio ? t("assets.assetCard.pause") : t("assets.assetCard.playAudio")}
              className="w-10 h-10 rounded-full bg-brand-accent hover:bg-brand-accent-hover text-black flex items-center justify-center shadow-md transition-transform active:scale-95 cursor-pointer"
            >
              {isPlayingAudio ? (
                <Pause className="w-4 h-4 fill-current" />
              ) : (
                <Play className="w-4 h-4 fill-current ml-0.5" />
              )}
            </button>

            <div className="w-full mt-3 px-2">
              <div className="w-full bg-brand-input h-1.5 rounded-full overflow-hidden">
                <div
                  className="bg-brand-accent h-full transition-all duration-100"
                  style={{
                    width: `${
                      audioDuration
                        ? Math.min(100, (currentTime / audioDuration) * 100)
                        : 0
                    }%`,
                  }}
                />
              </div>
            </div>
          </div>
        ) : imageError || !asset.path ? (
          <div className="flex flex-col items-center justify-center p-3 text-center text-brand-muted">
            <ImageIcon className="w-7 h-7 mb-1 opacity-50" />
            <span className="text-[11px] font-mono truncate max-w-[140px]">
              {asset.filename}
            </span>
            <span className="text-[10px] text-rose-400 mt-0.5">{t("assets.assetCard.fileUnavailable")}</span>
          </div>
        ) : (
          <img
            src={posterSrc}
            alt={asset.filename}
            loading="lazy"
            decoding="async"
            onError={() => setImageError(true)}
            className="w-full h-full object-cover transition-transform duration-200 ease-out group-hover:scale-[1.03]"
          />
        )}

        {/* Picker Mode Selected Checkmark */}
        {isPickerMode && isSelected && (
          <div className="absolute inset-0 bg-brand-accent/15 flex items-center justify-center pointer-events-none">
            <div className="w-9 h-9 rounded-full bg-brand-accent text-black flex items-center justify-center shadow-lg">
              <Check className="w-5 h-5 stroke-[3]" />
            </div>
          </div>
        )}

        {/* Top-Left: Multi-Select Checkbox + Minimal Type Pill (only for Video / Audio / CharSheet / Import) */}
        <div className="absolute top-2 left-2 z-20 flex items-center gap-1.5">
          {!isPickerMode && onToggleSelect && (
            <button
              type="button"
              onClick={(e) => {
                e.stopPropagation();
                onToggleSelect(asset, e.shiftKey);
              }}
              aria-pressed={isSelected}
              title={isSelected ? t("assets.assetCard.deselect") : t("assets.assetCard.selectShift")}
              className={`w-5 h-5 rounded-md border flex items-center justify-center transition-opacity duration-150 shrink-0 cursor-pointer ${
                isSelected
                  ? "bg-brand-accent border-brand-accent text-black opacity-100"
                  : showSelectionCheckbox
                  ? "bg-black/75 border-white/50 text-transparent hover:border-brand-accent opacity-90"
                  : "bg-black/75 border-white/40 text-transparent hover:border-brand-accent opacity-0 group-hover:opacity-100"
              }`}
            >
              <Check className="w-3.5 h-3.5 stroke-[3]" />
            </button>
          )}

          {isVideo && (
            <span className="inline-flex items-center gap-1 px-1.5 py-0.5 rounded-md text-[10px] font-bold bg-black/80 text-emerald-300 border border-emerald-500/40">
              <VideoIcon className="w-3 h-3" />
              <span>{durationBadgeText || t("assets.assetCard.video")}</span>
            </span>
          )}
          {isAudio && (
            <span className="inline-flex items-center gap-1 px-1.5 py-0.5 rounded-md text-[10px] font-bold bg-black/80 text-amber-300 border border-amber-500/40">
              <Volume2 className="w-3 h-3" />
              <span>{durationBadgeText || t("assets.assetCard.audio")}</span>
            </span>
          )}
          {isCharSheet && (
            <span className="inline-flex items-center gap-1 px-1.5 py-0.5 rounded-md text-[10px] font-bold bg-black/80 text-purple-300 border border-purple-500/40">
              <Users className="w-3 h-3" />
              <span>{t("assets.assetCard.sheet")}</span>
            </span>
          )}
          {isImported && (
            <span className="inline-flex items-center gap-1 px-1.5 py-0.5 rounded-md text-[10px] font-bold bg-black/80 text-sky-300 border border-sky-500/40">
              <Upload className="w-3 h-3" />
              <span>{t("assets.assetCard.import")}</span>
            </span>
          )}
          {!isVideo && !isAudio && asset.has_alpha && (
            <span className="inline-flex items-center px-1.5 py-0.5 rounded-md text-[10px] font-bold bg-black/75 text-brand-accent border border-brand-accent/40">
              {t("prompt.section.alphaBadge")}
            </span>
          )}
        </div>

        {/* Top-Right: Favorite Star + Delete (pure CSS hover, zero React state churn) */}
        {!isPickerMode && (
          <div className="absolute top-2 right-2 z-20 flex items-center gap-1">
            {onToggleFavorite && (
              <button
                type="button"
                onClick={(e) => {
                  e.stopPropagation();
                  onToggleFavorite(asset);
                }}
                title={asset.is_favorite ? t("assets.assetCard.unfavorite") : t("assets.assetCard.favorite")}
                className={`p-1.5 rounded-lg transition-opacity duration-150 cursor-pointer ${
                  asset.is_favorite
                    ? "bg-black/80 text-brand-accent opacity-100"
                    : "bg-black/75 text-white/75 hover:text-brand-accent opacity-0 group-hover:opacity-100"
                }`}
              >
                <Star
                  className={`w-3.5 h-3.5 ${asset.is_favorite ? "fill-current" : ""}`}
                />
              </button>
            )}
            {onDelete && (
              <button
                type="button"
                onClick={(e) => {
                  e.stopPropagation();
                  onDelete(asset);
                }}
                title={t("assets.assetCard.toTrash")}
                className="p-1.5 rounded-lg bg-black/75 hover:bg-rose-600 text-white/75 hover:text-white opacity-0 group-hover:opacity-100 transition-opacity duration-150 cursor-pointer"
              >
                <Trash2 className="w-3.5 h-3.5" />
              </button>
            )}
          </div>
        )}

        {/* Single Unified Hover Footer (Prompt + Resolution + 1-Click Actions, no duplicates) */}
        {!isPickerMode && (
          <div className="absolute inset-x-0 bottom-0 z-20 bg-gradient-to-t from-black/95 via-black/80 to-transparent pt-7 pb-2 px-2 opacity-0 group-hover:opacity-100 transition-opacity duration-150 flex flex-col gap-1.5 pointer-events-none group-hover:pointer-events-auto">
            <div className="flex items-center justify-between gap-1.5 text-[10px] text-white/90">
              <p className="truncate font-medium flex-1" title={promptSnippet}>
                {promptSnippet}
              </p>
              {dimsText && (
                <span className="font-mono text-[9px] text-white/70 shrink-0">
                  {dimsText}
                </span>
              )}
            </div>

            <div
              className="flex items-center gap-1"
              onClick={(e) => e.stopPropagation()}
            >
              {isVideo && onContinueWithLastFrame && (
                <button
                  type="button"
                  onClick={() => onContinueWithLastFrame(asset)}
                  title={t("assets.assetCard.continueI2vTitle")}
                  className="flex-1 flex items-center justify-center gap-1 px-1.5 py-1 rounded-md bg-white/15 hover:bg-brand-accent text-white hover:text-black text-[10px] font-bold transition-colors cursor-pointer"
                >
                  <FastForward className="w-3 h-3 shrink-0" />
                  <span className="truncate">I2V</span>
                </button>
              )}

              {!isVideo && !isAudio && onSendToEdit && (
                <button
                  type="button"
                  onClick={() => onSendToEdit(asset)}
                  title={t("assets.assetCard.editImageTitle")}
                  className="flex-1 flex items-center justify-center gap-1 px-1.5 py-1 rounded-md bg-white/15 hover:bg-brand-accent text-white hover:text-black text-[10px] font-bold transition-colors cursor-pointer"
                >
                  <Scissors className="w-3 h-3 shrink-0" />
                  <span className="truncate">{t("assets.assetCard.editShort")}</span>
                </button>
              )}

              {onUseAsReference && (
                <button
                  type="button"
                  onClick={() => onUseAsReference(asset)}
                  title={
                    isAudio
                      ? t("assets.assetCard.useAudioRefTitle")
                      : isVideo
                      ? t("assets.assetCard.useVideoRefTitle")
                      : t("assets.assetCard.useImageRefTitle")
                  }
                  className="flex-1 flex items-center justify-center gap-1 px-1.5 py-1 rounded-md bg-white/15 hover:bg-brand-accent text-white hover:text-black text-[10px] font-bold transition-colors cursor-pointer"
                >
                  <Layers className="w-3 h-3 shrink-0" />
                  <span className="truncate">{t("assets.assetCard.refShort")}</span>
                </button>
              )}

              {onRepeatPrompt && (
                <button
                  type="button"
                  onClick={() => onRepeatPrompt(asset)}
                  title={t("assets.assetCard.repeatTitle")}
                  className="p-1 rounded-md bg-white/15 hover:bg-brand-accent text-white hover:text-black transition-colors cursor-pointer shrink-0"
                >
                  <RotateCcw className="w-3 h-3" />
                </button>
              )}

              {!isAudio && onApplyWatermark && (
                <button
                  type="button"
                  onClick={() => onApplyWatermark(asset)}
                  title={t("watermark.gallerySignTitle")}
                  className="p-1 rounded-md bg-white/15 hover:bg-brand-accent text-white hover:text-black transition-colors cursor-pointer shrink-0"
                >
                  <Stamp className="w-3 h-3" />
                </button>
              )}

              <button
                type="button"
                onClick={handleOpenFolderClick}
                title={t("assets.assetCard.openFolderTitle")}
                className="p-1 rounded-md bg-white/15 hover:bg-brand-accent text-white hover:text-black transition-colors cursor-pointer shrink-0"
              >
                <FolderOpen className="w-3 h-3" />
              </button>
            </div>
          </div>
        )}
      </div>
    </div>
  );
};

export const AssetCard = React.memo(AssetCardInner);
