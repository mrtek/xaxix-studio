import React, { useEffect, useRef, useState } from "react";
import {
  Play,
  Pause,
  RefreshCw,
  Trash2,
  ArrowUp,
  ArrowDown,
  Link2,
  Scissors,
  Clock,
  Layers,
  Mic,
  MapPin,
  Upload,
  FolderOpen,
  X,
} from "lucide-react";
import {
  ContinuityMode,
  DirectorBibleAsset,
  DirectorScene,
  ProjectMode,
  ShotType,
} from "../../types/director";
import { convertFileSrc } from "../../utils/tauri";
import { LipsyncShotBadge } from "./LipsyncShotBadge";
import { useI18n } from "../../i18n";

const SHOT_SIZE_OPTIONS: Array<{ value: string; labelKey: string }> = [
  { value: "\u041a\u0440\u0443\u043f\u043d\u044b\u0439", labelKey: "director.shotCard.shotSizeClose" },
  { value: "\u0421\u0440\u0435\u0434\u043d\u0438\u0439", labelKey: "director.shotCard.shotSizeMid" },
  { value: "\u041e\u0431\u0449\u0438\u0439", labelKey: "director.shotCard.shotSizeWide" },
  { value: "\u0414\u0435\u0442\u0430\u043b\u044c", labelKey: "director.shotCard.shotSizeDetail" },
];

const CAMERA_MOVE_OPTIONS: Array<{ value: string; labelKey: string }> = [
  { value: "\u0421\u0442\u0430\u0442\u0438\u043a\u0430", labelKey: "director.shotCard.camStatic" },
  { value: "\u041d\u0430\u0435\u0437\u0434", labelKey: "director.shotCard.camPushIn" },
  { value: "\u041e\u0442\u044a\u0435\u0437\u0434", labelKey: "director.shotCard.camPullOut" },
  { value: "\u041f\u0440\u043e\u0432\u043e\u0434\u043a\u0430", labelKey: "director.shotCard.camTrack" },
  { value: "\u041f\u0430\u043d\u043e\u0440\u0430\u043c\u0430", labelKey: "director.shotCard.camPan" },
  { value: "\u041e\u0431\u043b\u0451\u0442", labelKey: "director.shotCard.camOrbit" },
  { value: "\u0420\u0443\u0447\u043d\u0430\u044f", labelKey: "director.shotCard.camHandheld" },
];

interface ShotCardCompactProps {
  scene: DirectorScene;
  index: number;
  total: number;
  projectMode: ProjectMode;
  globalAudioPath?: string | null;
  bibleAssets: DirectorBibleAsset[];
  isActive?: boolean;
  hasAudioOverlap?: boolean;
  isRenderingThis?: boolean;
  activeCardProgress?: {
    percent: number;
    step: number;
    maxSteps: number;
    stage: string;
    elapsedSec: number;
    preview?: string | null;
  } | null;
  keyframeFirstMode?: boolean;
  isGeneratingKeyframe?: boolean;
  disabled?: boolean;
  onSelect: () => void;
  onUpdate: (patch: Partial<DirectorScene>) => void;
  onChangeDuration?: (durationSec: number) => void;
  onAlignOverlaps?: () => void;
  onRender: () => void;
  onGenerateKeyframe?: () => void;
  onUploadKeyframeFromDisk?: () => void;
  onPickKeyframeFromGallery?: () => void;
  onClearKeyframe?: () => void;
  onMoveUp: () => void;
  onMoveDown: () => void;
  onDelete: () => void;
  onOpenLoraPicker?: () => void;
}

export const ShotCardCompact: React.FC<ShotCardCompactProps> = ({
  scene,
  index,
  total,
  projectMode,
  globalAudioPath,
  bibleAssets,
  isActive = false,
  hasAudioOverlap = false,
  isRenderingThis = false,
  activeCardProgress = null,
  keyframeFirstMode = false,
  isGeneratingKeyframe = false,
  disabled = false,
  onSelect,
  onUpdate,
  onChangeDuration,
  onAlignOverlaps,
  onRender,
  onGenerateKeyframe,
  onUploadKeyframeFromDisk,
  onPickKeyframeFromGallery,
  onClearKeyframe,
  onMoveUp,
  onMoveDown,
  onDelete,
  onOpenLoraPicker,
}) => {
  const { t, isRu } = useI18n();
  const [showEnPrompt, setShowEnPrompt] = useState(false);
  const [showDetails, setShowDetails] = useState(false);
  const [isPlayingSlice, setIsPlayingSlice] = useState(false);
  const [showKeyframeMenu, setShowKeyframeMenu] = useState(false);
  const showAdvancedControls = isActive || showDetails;
  const sliceAudioRef = useRef<HTMLAudioElement | null>(null);
  const activeTake =
    scene.takes.find((t) => t.id === scene.active_take_id) ||
    scene.takes[scene.takes.length - 1];
  const isSeamless =
    scene.continuity_mode === "context" ||
    scene.continuity_mode === "context_drift" ||
    scene.continuity_mode === "extend";
  const isExtend = scene.continuity_mode === "extend";
  const isMusicClip = projectMode === "music_clip";
  const canUseLipsync = isMusicClip || Boolean(globalAudioPath || scene.audio_clip_path);

  useEffect(() => {
    const el = sliceAudioRef.current;
    return () => {
      if (el) el.pause();
      setIsPlayingSlice(false);
    };
  }, [globalAudioPath, scene.audio_start_sec, scene.audio_end_sec]);

  const formatMmSs = (sec: number) => {
    const s = Math.max(0, Number.isFinite(sec) ? sec : 0);
    const m = Math.floor(s / 60);
    const rem = s - m * 60;
    return `${m}:${rem < 10 ? "0" : ""}${rem.toFixed(1)}`;
  };

  const togglePlaySlice = () => {
    const el = sliceAudioRef.current;
    if (!el || !globalAudioPath || scene.audio_start_sec == null) return;
    if (isPlayingSlice) {
      el.pause();
      setIsPlayingSlice(false);
    } else {
      el.currentTime = scene.audio_start_sec;
      void el.play().then(() => setIsPlayingSlice(true)).catch(() => setIsPlayingSlice(false));
    }
  };

  const allChars = bibleAssets.filter((a) => a.kind === "character");
  const allLocs = bibleAssets.filter((a) => a.kind === "location");
  const allProps = bibleAssets.filter((a) => a.kind === "prop");
  const activeCharIds = scene.character_ids || [];
  const activePropIds = scene.prop_ids || [];
  const showDuetMic = isMusicClip && scene.shot_type === "lipsync" && activeCharIds.length >= 2;
  const effectiveSpeakerId =
    scene.speaker_id && activeCharIds.includes(scene.speaker_id)
      ? scene.speaker_id
      : activeCharIds[0] || null;

  const toggleCharacter = (id: string) => {
    const exists = activeCharIds.includes(id);
    const nextIds = exists
      ? activeCharIds.filter((x) => x !== id)
      : [...activeCharIds, id];
    const nextSpeaker =
      exists && scene.speaker_id === id
        ? nextIds[0] || null
        : scene.speaker_id ?? (!exists && nextIds.length === 1 ? id : null);
    onUpdate({ character_ids: nextIds, speaker_id: nextSpeaker });
  };

  const toggleProp = (id: string) => {
    const exists = activePropIds.includes(id);
    const nextProps = exists
      ? activePropIds.filter((x) => x !== id)
      : [...activePropIds, id];
    onUpdate({ prop_ids: nextProps });
  };

  const toggleContinuity = () => {
    const next: ContinuityMode =
      scene.continuity_mode === "shot"
        ? "context"
        : scene.continuity_mode === "context" || scene.continuity_mode === "context_drift"
        ? "extend"
        : "shot";
    onUpdate({ continuity_mode: next });
  };

  const toggleShotType = () => {
    const next: ShotType = scene.shot_type === "lipsync" ? "story" : "lipsync";
    onUpdate({ shot_type: next });
  };

  return (
    <div
      onClick={onSelect}
      onFocus={onSelect}
      onMouseDownCapture={onSelect}
      className={`bg-brand-card border rounded-xl p-3 space-y-2.5 transition-all cursor-pointer ${
        isActive
          ? "border-brand-accent bg-brand-accent/5 shadow-md"
          : "border-brand-border hover:border-brand-accent/50"
      }`}
    >
      {/* Top row: order, title, actions */}
      <div className="flex flex-wrap items-center justify-between gap-2">
        <div className="flex items-center gap-2 min-w-0 flex-1">
          <span className="w-6 h-6 rounded-md bg-brand-accent/20 border border-brand-accent/40 text-brand-accent text-[11px] font-extrabold flex items-center justify-center shrink-0">
            {scene.order}
          </span>
          <input
            type="text"
            value={scene.title}
            onClick={(e) => e.stopPropagation()}
            onChange={(e) => onUpdate({ title: e.target.value })}
            className="flex-1 min-w-0 bg-transparent text-xs font-extrabold text-brand-text border-b border-transparent focus:border-brand-accent focus:outline-none truncate"
          />
        </div>

        <div className="flex items-center gap-1 shrink-0" onClick={(e) => e.stopPropagation()}>
          <button
            type="button"
            disabled={index === 0 || disabled}
            onClick={onMoveUp}
            title={t("director.shotCard.moveUpTip")}
            className="p-1 rounded bg-brand-input hover:bg-brand-border border border-brand-border text-brand-muted hover:text-brand-text disabled:opacity-30 cursor-pointer"
          >
            <ArrowUp className="w-3 h-3" />
          </button>
          <button
            type="button"
            disabled={index === total - 1 || disabled}
            onClick={onMoveDown}
            title={t("director.shotCard.moveDownTip")}
            className="p-1 rounded bg-brand-input hover:bg-brand-border border border-brand-border text-brand-muted hover:text-brand-text disabled:opacity-30 cursor-pointer"
          >
            <ArrowDown className="w-3 h-3" />
          </button>
          <button
            type="button"
            disabled={disabled || total <= 1}
            onClick={onDelete}
            title={t("director.shotCard.deleteTip")}
            className="p-1 rounded bg-brand-input hover:bg-rose-500/20 border border-brand-border text-brand-muted hover:text-rose-400 disabled:opacity-30 cursor-pointer"
          >
            <Trash2 className="w-3 h-3" />
          </button>
        </div>
      </div>

      {/* Body: preview + prompt */}
      <div className="flex gap-3">
        <div className="w-36 h-20 rounded-lg bg-brand-black border border-brand-border overflow-hidden shrink-0 relative flex items-center justify-center">
          {activeTake?.thumbnail_path ? (
            <img
              src={convertFileSrc(activeTake.thumbnail_path)}
              alt={scene.title}
              className="w-full h-full object-cover"
            />
          ) : activeTake?.video_path ? (
            <video
              src={convertFileSrc(activeTake.video_path)}
              className="w-full h-full object-cover"
              muted
            />
          ) : scene.keyframe_path ? (
            <>
              <img
                src={convertFileSrc(scene.keyframe_path)}
                alt={t("director.shotCard.keyframeAlt", { title: scene.title })}
                className="w-full h-full object-cover"
              />
              <span className="absolute top-1 left-1 px-1.5 py-0.5 rounded bg-black/75 border border-brand-accent/50 text-[9px] font-bold text-brand-accent">
                {t("director.shotCard.keyframeBadge")}
              </span>
            </>
          ) : (
            <span className="text-[10px] text-brand-muted text-center px-2">{t("director.shotCard.noTake")}</span>
          )}
          {(isRenderingThis || isGeneratingKeyframe) && (() => {
            const hasStep = Boolean(activeCardProgress && activeCardProgress.maxSteps > 0);
            const livePreview = activeCardProgress?.preview || null;
            const pct = hasStep
              ? Math.min(100, Math.max(0, Math.round(activeCardProgress!.percent)))
              : 0;
            const totalSec = activeCardProgress ? Math.max(0, Math.floor(activeCardProgress.elapsedSec)) : 0;
            const mmss = `${Math.floor(totalSec / 60)}:${(totalSec % 60).toString().padStart(2, "0")}`;
            return (
              <div className="absolute inset-0 bg-black/78 flex flex-col items-center justify-center p-1.5 text-center overflow-hidden">
                {livePreview && (
                  <img
                    src={livePreview}
                    alt="Live preview"
                    className="absolute inset-0 w-full h-full object-cover opacity-85"
                  />
                )}
                <div className={`relative z-10 flex flex-col items-center justify-center ${livePreview ? "bg-black/45 rounded-md px-2 py-1 backdrop-blur-[1px]" : ""}`}>
                {hasStep ? (
                  <div className="text-base font-extrabold text-brand-accent leading-none tabular-nums">
                    {pct}%
                  </div>
                ) : (
                  <RefreshCw className="w-4 h-4 text-brand-accent animate-spin mb-1" />
                )}
                <div className="text-[10px] font-semibold text-white/95 leading-tight mt-0.5">
                  {hasStep
                    ? t("director.workspace.cardStepShort", {
                        step: activeCardProgress!.step,
                        total: activeCardProgress!.maxSteps,
                      })
                    : t("director.workspace.cardLoading")}
                </div>
                <div className="text-[9px] text-white/75 font-mono tabular-nums mt-0.5">
                  {mmss}
                </div>
                </div>
                <div className="z-10 absolute inset-x-1.5 bottom-1.5 h-1 rounded-full bg-white/20 overflow-hidden">
                  <div
                    className={`h-full rounded-full bg-brand-accent transition-all duration-300 ${
                      hasStep ? "" : "w-1/3 animate-pulse"
                    }`}
                    style={hasStep ? { width: `${Math.max(4, pct)}%` } : undefined}
                  />
                </div>
              </div>
            );
          })()}
        </div>

        <div className="flex-1 min-w-0 space-y-2" onClick={(e) => e.stopPropagation()}>
          {isRu ? (
            <>
              <textarea
                value={scene.prompt_ru || scene.prompt_raw || scene.prompt_en}
                onChange={(e) =>
                  onUpdate({
                    prompt_ru: e.target.value,
                    prompt_raw: e.target.value,
                    prompt_en: "",
                  })
                }
                rows={3}
                placeholder={t("director.shotCard.promptPlaceholderRu")}
                className="w-full px-2 py-1.5 rounded-lg bg-brand-input border border-brand-border text-[11px] text-brand-text leading-snug focus:outline-none focus:border-brand-accent resize-y"
              />

              {(scene.prompt_ru || scene.prompt_raw || "").trim().length > 0 &&
                !scene.prompt_en.trim() && (
                  <div className="text-[10px] text-amber-400/90">
                    {t("director.shotCard.enWillUpdate")}
                  </div>
                )}

              {showAdvancedControls ? (
                <div className="space-y-1">
                  <button
                    type="button"
                    onClick={() => setShowEnPrompt((v) => !v)}
                    className="text-[10px] font-bold text-brand-muted hover:text-brand-accent cursor-pointer"
                  >
                    {showEnPrompt ? t("director.shotCard.hideEnPrompt") : t("director.shotCard.showEnPrompt")}
                  </button>
                  {showEnPrompt && (
                    <textarea
                      value={scene.prompt_en}
                      onChange={(e) => onUpdate({ prompt_en: e.target.value })}
                      rows={3}
                      placeholder={t("director.shotCard.enPromptPlaceholder")}
                      className="w-full px-2 py-1.5 rounded-lg bg-brand-black/50 border border-brand-border text-[10px] font-mono text-brand-text leading-snug focus:outline-none focus:border-brand-accent resize-y"
                    />
                  )}
                </div>
              ) : (
                <button
                  type="button"
                  onClick={() => setShowDetails(true)}
                  className="text-[10px] font-bold text-brand-muted hover:text-brand-accent cursor-pointer"
                >
                  {t("director.shotCard.showDetails")}
                </button>
              )}
            </>
          ) : (
            <>
              <textarea
                value={scene.prompt_en || scene.prompt_raw || scene.prompt_ru || ""}
                onChange={(e) =>
                  onUpdate({
                    prompt_en: e.target.value,
                    prompt_raw: e.target.value,
                    prompt_ru: e.target.value,
                  })
                }
                rows={3}
                placeholder={t("director.shotCard.promptPlaceholderEn")}
                className="w-full px-2 py-1.5 rounded-lg bg-brand-input border border-brand-border text-[11px] text-brand-text leading-snug focus:outline-none focus:border-brand-accent resize-y"
              />
              {!showAdvancedControls && (
                <button
                  type="button"
                  onClick={() => setShowDetails(true)}
                  className="text-[10px] font-bold text-brand-muted hover:text-brand-accent cursor-pointer"
                >
                  {t("director.shotCard.showDetails")}
                </button>
              )}
            </>
          )}

          <div className="flex flex-wrap items-center gap-1.5">
            {showAdvancedControls && (
              <>
                <select
                  value={scene.shot_size || ""}
                  onChange={(e) => onUpdate({ shot_size: e.target.value || null })}
                  title={t("director.shotCard.shotSizeTip")}
                  className="px-1.5 py-0.5 rounded bg-brand-accent/10 border border-brand-accent/30 text-[9px] font-bold text-brand-accent focus:outline-none cursor-pointer"
                >
                  <option value="" className="bg-brand-card text-brand-muted">
                    {t("director.shotCard.shotSizeAuto")}
                  </option>
                  {SHOT_SIZE_OPTIONS.map((opt) => (
                    <option key={opt.value} value={opt.value} className="bg-brand-card text-brand-text">
                      {t(opt.labelKey as any)}
                    </option>
                  ))}
                </select>

                <select
                  value={scene.camera_move || ""}
                  onChange={(e) => onUpdate({ camera_move: e.target.value || null })}
                  title={t("director.shotCard.cameraMoveTip")}
                  className="px-1.5 py-0.5 rounded bg-brand-accent/10 border border-brand-accent/30 text-[9px] font-bold text-brand-accent focus:outline-none cursor-pointer"
                >
                  <option value="" className="bg-brand-card text-brand-muted">
                    {t("director.shotCard.cameraMoveAuto")}
                  </option>
                  {CAMERA_MOVE_OPTIONS.map((opt) => (
                    <option key={opt.value} value={opt.value} className="bg-brand-card text-brand-text">
                      {t(opt.labelKey as any)}
                    </option>
                  ))}
                </select>
              </>
            )}

              {allChars.map((c) => {
                const isSelected = activeCharIds.includes(c.id);
                const isSinger = showDuetMic && isSelected && effectiveSpeakerId === c.id;
                return (
                  <div
                    key={c.id}
                    className={`inline-flex items-center rounded border text-[9px] font-bold transition-colors ${
                      isSelected
                        ? "bg-brand-accent/15 border-brand-accent/50 text-brand-text"
                        : "bg-brand-black/50 border-brand-border text-brand-muted hover:text-brand-text"
                    }`}
                  >
                    <button
                      type="button"
                      onClick={() => toggleCharacter(c.id)}
                      className="px-1.5 py-0.5 cursor-pointer"
                      title={isSelected ? t("director.shotCard.removeCharTip") : t("director.shotCard.addCharTip")}
                    >
                      {c.name}
                    </button>
                    {showDuetMic && isSelected && (
                      <button
                        type="button"
                        onClick={() => onUpdate({ speaker_id: c.id })}
                        title={t("director.shotCard.singerTip")}
                        className={`pr-1 pl-0.5 py-0.5 cursor-pointer transition-colors ${
                          isSinger ? "text-brand-accent" : "text-brand-muted hover:text-brand-text"
                        }`}
                      >
                        <Mic className="w-2.5 h-2.5" />
                      </button>
                    )}
                  </div>
                );
              })}

              {allLocs.length > 0 && (
                <div className="inline-flex items-center gap-0.5 px-1 py-0.5 rounded bg-brand-black/60 border border-brand-border text-[9px] text-brand-muted">
                  <MapPin className="w-2.5 h-2.5 text-brand-accent shrink-0" />
                  <select
                    value={scene.location_id || ""}
                    onChange={(e) => onUpdate({ location_id: e.target.value || null })}
                    className="bg-transparent text-[9px] text-brand-text focus:outline-none cursor-pointer max-w-[140px]"
                  >
                    <option value="" className="bg-brand-card text-brand-muted">
                      {t("director.shotCard.noLocation")}
                    </option>
                    {allLocs.map((loc) => (
                      <option key={loc.id} value={loc.id} className="bg-brand-card text-brand-text">
                        {loc.name}
                      </option>
                    ))}
                  </select>
                </div>
              )}

              {showAdvancedControls &&
                allProps.map((p) => {
                  const isSelected = activePropIds.includes(p.id);
                  return (
                    <button
                      key={p.id}
                      type="button"
                      onClick={() => toggleProp(p.id)}
                      title={isSelected ? t("director.shotCard.removePropTip") : t("director.shotCard.addPropTip")}
                      className={`px-1.5 py-0.5 rounded border text-[9px] font-semibold cursor-pointer transition-colors ${
                        isSelected
                          ? "bg-amber-500/15 border-amber-500/40 text-amber-300"
                          : "bg-brand-black/40 border-brand-border text-brand-muted hover:text-brand-text"
                      }`}
                    >
                      {p.name}
                    </button>
                  );
                })}
            </div>
        </div>
      </div>

      {/* Bottom controls row */}
      <div
        className="flex flex-wrap items-center justify-between gap-2 pt-1 border-t border-brand-border/60"
        onClick={(e) => e.stopPropagation()}
      >
        <div className="flex flex-wrap items-center gap-1.5">
          {/* Lipsync toggle: always visible so users discover it; disabled with clear tooltip when no audio track */}
          <button
            type="button"
            disabled={!canUseLipsync}
            onClick={canUseLipsync ? toggleShotType : undefined}
            title={
              canUseLipsync
                ? t("director.shotCard.toggleLipsyncTip")
                : t("director.shotCard.lipsyncDisabledTip")
            }
            className={
              canUseLipsync
                ? "cursor-pointer transition-transform active:scale-95"
                : "opacity-45 cursor-not-allowed"
            }
          >
            <LipsyncShotBadge
              shotType={canUseLipsync ? scene.shot_type : "story"}
              audioStartSec={scene.audio_start_sec}
              audioEndSec={scene.audio_end_sec}
              compact
              interactive={canUseLipsync}
            />
          </button>
          {isMusicClip && (
            <>
              {hasAudioOverlap && (
                <div className="inline-flex items-center gap-1">
                  <span
                    title={t("director.shotCard.overlapTip")}
                    className="px-1.5 py-0.5 rounded-md bg-amber-500/15 border border-amber-500/40 text-[10px] font-bold text-amber-300 whitespace-nowrap"
                  >
                    {t("director.shotCard.overlapBadge")}
                  </span>
                  {onAlignOverlaps && (
                    <button
                      type="button"
                      onClick={onAlignOverlaps}
                      title={t("director.shotCard.alignOverlapTip")}
                      className="px-1.5 py-0.5 rounded-md bg-amber-500/20 hover:bg-amber-500/35 border border-amber-500/50 text-[10px] font-bold text-amber-200 cursor-pointer whitespace-nowrap transition-colors"
                    >
                      {t("director.shotCard.alignOverlapBtn")}
                    </button>
                  )}
                </div>
              )}
              {scene.audio_start_sec != null && scene.audio_end_sec != null && (
                <div className="inline-flex items-center gap-1 px-1.5 py-0.5 rounded-md bg-brand-black border border-brand-border text-[10px] font-mono text-brand-muted">
                  <span>
                    {formatMmSs(scene.audio_start_sec)}–{formatMmSs(scene.audio_end_sec)}
                  </span>
                  {globalAudioPath && (
                    <>
                      <audio
                        ref={sliceAudioRef}
                        src={convertFileSrc(globalAudioPath)}
                        onTimeUpdate={(e) => {
                          if (
                            isPlayingSlice &&
                            scene.audio_end_sec != null &&
                            e.currentTarget.currentTime >= scene.audio_end_sec
                          ) {
                            e.currentTarget.pause();
                            setIsPlayingSlice(false);
                          }
                        }}
                        onEnded={() => setIsPlayingSlice(false)}
                      />
                      <button
                        type="button"
                        onClick={togglePlaySlice}
                        title={isPlayingSlice ? t("director.shotCard.pauseTip") : t("director.shotCard.listenSliceTip")}
                        className="text-brand-accent hover:text-brand-accent-hover cursor-pointer"
                      >
                        {isPlayingSlice ? (
                          <Pause className="w-3 h-3" />
                        ) : (
                          <Play className="w-3 h-3" />
                        )}
                      </button>
                    </>
                  )}
                </div>
              )}
            </>
          )}

          {/* Duration selector */}
          <div className="inline-flex items-center gap-0.5 bg-brand-black border border-brand-border rounded-md p-0.5">
            <Clock className="w-3 h-3 text-brand-muted ml-1 mr-0.5" />
            {[5, 8, 10, 15, 20].map((d) => (
              <button
                key={d}
                type="button"
                title={d > 10 ? t("director.shotCard.seamlessTip") : undefined}
                onClick={() =>
                  onChangeDuration
                    ? onChangeDuration(d)
                    : onUpdate(
                        isMusicClip
                          ? {
                              duration_sec: d,
                              target_duration_sec: d,
                              audio_end_sec:
                                scene.audio_start_sec != null
                                  ? Number((scene.audio_start_sec + d).toFixed(2))
                                  : scene.audio_end_sec,
                            }
                          : { duration_sec: d }
                      )
                }
                className={`px-1.5 py-0.5 rounded text-[10px] font-mono font-bold cursor-pointer ${
                  scene.duration_sec === d
                    ? "bg-brand-accent text-on-accent"
                    : "text-brand-muted hover:text-brand-text"
                }`}
              >
                {t("director.shotCard.secShort", { s: d })}
              </button>
            ))}
          </div>

          {/* Continuity toggle */}
          <button
            type="button"
            onClick={toggleContinuity}
            title={t("director.shotCard.chainCycleTip")}
            className={`inline-flex items-center gap-1 px-2 py-0.5 rounded-md border text-[10px] font-bold cursor-pointer transition-all ${
              isSeamless
                ? "bg-brand-accent/15 border-brand-accent/40 text-brand-accent"
                : "bg-brand-input border-brand-border text-brand-muted hover:text-brand-text"
            }`}
          >
            {isSeamless ? <Link2 className="w-3 h-3" /> : <Scissors className="w-3 h-3" />}
            {isExtend
              ? t("director.shotCard.chainExtend")
              : isSeamless
              ? t("director.shotCard.chainMatch")
              : t("director.shotCard.chainCut")}
          </button>

          {/* Per-shot LoRA picker button */}
          {onOpenLoraPicker && (
            <button
              type="button"
              disabled={disabled}
              onClick={onOpenLoraPicker}
              title={t("director.shotCard.shotLorasTip")}
              className={`inline-flex items-center gap-1 px-2 py-0.5 rounded-md border text-[10px] font-bold cursor-pointer transition-all disabled:opacity-50 ${
                scene.loras.length > 0
                  ? "bg-brand-accent/15 border-brand-accent/40 text-brand-accent"
                  : "bg-brand-input border-brand-border text-brand-muted hover:text-brand-text"
              }`}
            >
              <Layers className="w-3 h-3" />
              {scene.loras.length > 0 ? `LoRA (${scene.loras.length})` : "LoRA"}
            </button>
          )}

          {/* Takes switcher */}
          {scene.takes.length > 1 && (
            <select
              value={scene.active_take_id || ""}
              onChange={(e) => onUpdate({ active_take_id: e.target.value })}
              className="px-1.5 py-0.5 rounded bg-brand-input border border-brand-border text-[10px] text-brand-text"
            >
              {scene.takes.map((tTake, i) => (
                <option key={tTake.id} value={tTake.id}>
                  {t("director.shotCard.takeLabel", { n: i + 1 })}
                  {tTake.is_draft ? t("director.shotCard.draftSuffix") : ""}
                </option>
              ))}
            </select>
          )}
        </div>

        <div className="flex items-center gap-1.5 shrink-0">
          {keyframeFirstMode && onGenerateKeyframe && (
            <button
              type="button"
              disabled={disabled || isRenderingThis || isGeneratingKeyframe}
              onClick={onGenerateKeyframe}
              title={t("director.shotCard.keyframeBtnTip")}
              className="inline-flex items-center gap-1 px-2.5 py-1 rounded-lg bg-brand-input hover:bg-brand-border disabled:opacity-50 border border-brand-accent/40 text-brand-accent text-[11px] font-bold transition-all cursor-pointer shrink-0"
            >
              {isGeneratingKeyframe ? (
                <RefreshCw className="w-3 h-3 animate-spin" />
              ) : (
                <RefreshCw className="w-3 h-3" />
              )}
              <span>{scene.keyframe_path ? t("director.shotCard.keyframeReshoot") : t("director.shotCard.keyframeLabel")}</span>
            </button>
          )}
          {(onUploadKeyframeFromDisk || onPickKeyframeFromGallery) && (
            <div className="relative flex items-center gap-1 shrink-0">
              <button
                type="button"
                disabled={disabled || isRenderingThis || isGeneratingKeyframe}
                onClick={() => setShowKeyframeMenu((v) => !v)}
                title={t("director.shotCard.uploadKeyframeTip")}
                className="inline-flex items-center gap-1 px-2 py-1 rounded-lg bg-brand-input hover:bg-brand-border disabled:opacity-50 border border-brand-border text-brand-text text-[11px] font-semibold transition-all cursor-pointer shrink-0"
              >
                <Upload className="w-3 h-3" />
                <span className="hidden xl:inline">{t("director.shotCard.uploadKeyframeLabel")}</span>
              </button>
              {scene.keyframe_path && onClearKeyframe && (
                <button
                  type="button"
                  disabled={disabled || isRenderingThis || isGeneratingKeyframe}
                  onClick={onClearKeyframe}
                  title={t("director.shotCard.clearKeyframeTip")}
                  aria-label={t("director.shotCard.clearKeyframeTip")}
                  className="p-1 rounded-lg bg-brand-input hover:bg-rose-500/20 disabled:opacity-50 border border-brand-border text-brand-muted hover:text-rose-400 transition-colors cursor-pointer shrink-0"
                >
                  <X className="w-3 h-3" />
                </button>
              )}
              {showKeyframeMenu && (
                <div
                  className="absolute right-0 bottom-full mb-1 z-30 min-w-[140px] rounded-lg border border-brand-border bg-brand-card shadow-xl py-1 text-xs"
                  onMouseLeave={() => setShowKeyframeMenu(false)}
                >
                  {onUploadKeyframeFromDisk && (
                    <button
                      type="button"
                      onClick={() => {
                        setShowKeyframeMenu(false);
                        onUploadKeyframeFromDisk();
                      }}
                      className="w-full flex items-center gap-2 px-2.5 py-1.5 text-left text-brand-text hover:bg-brand-input cursor-pointer"
                    >
                      <Upload className="w-3 h-3 text-brand-accent" />
                      <span>{t("director.shotCard.uploadKeyframeDisk")}</span>
                    </button>
                  )}
                  {onPickKeyframeFromGallery && (
                    <button
                      type="button"
                      onClick={() => {
                        setShowKeyframeMenu(false);
                        onPickKeyframeFromGallery();
                      }}
                      className="w-full flex items-center gap-2 px-2.5 py-1.5 text-left text-brand-text hover:bg-brand-input cursor-pointer"
                    >
                      <FolderOpen className="w-3 h-3 text-brand-accent" />
                      <span>{t("director.shotCard.uploadKeyframeGallery")}</span>
                    </button>
                  )}
                </div>
              )}
            </div>
          )}
          <button
            type="button"
            disabled={disabled || isRenderingThis || isGeneratingKeyframe}
            onClick={onRender}
            className="inline-flex items-center gap-1.5 px-3 py-1 rounded-lg bg-brand-accent hover:bg-brand-accent-hover disabled:opacity-50 text-on-accent text-[11px] font-extrabold transition-all cursor-pointer shrink-0"
          >
            {isRenderingThis ? (
              <>
                <RefreshCw className="w-3 h-3 animate-spin" />
                <span>{t("director.shotCard.shooting")}</span>
              </>
            ) : (
              <>
                <Play className="w-3 h-3" />
                <span>{activeTake ? t("director.shotCard.reshoot") : t("director.shotCard.shootShot")}</span>
              </>
            )}
          </button>
        </div>
      </div>
    </div>
  );
};
