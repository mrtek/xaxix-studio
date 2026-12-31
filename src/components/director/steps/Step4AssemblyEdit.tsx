import React, { useEffect, useMemo, useRef, useState } from "react";
import {
  Scissors,
  RefreshCw,
  FolderOpen,
  Music,
  Volume2,
  VolumeX,
  Upload,
  ArrowLeft,
  ArrowRight,
  Copy,
  Trash2,
  ZoomIn,
  ZoomOut,
  Film,
  Clapperboard,
  RotateCcw,
  Sparkles,
  FileText,
} from "lucide-react";
import {
  DirectorAudioMode,
  DirectorProject,
  DirectorTake,
  DirectorTimeline,
  TimelineAudioConfig,
  TimelineClip,
  TransitionKind,
} from "../../../types/director";
import { WatermarkConfig } from "../../../types/watermark";
import { WatermarkTogglePill } from "../../generation/WatermarkTogglePill";
import { convertFileSrc, openInExplorer } from "../../../utils/tauri";
import { useI18n } from "../../../i18n";

interface Step4AssemblyEditProps {
  project: DirectorProject;
  isAssembling: boolean;
  disabled?: boolean;
  onUpdateProject: (patch: Partial<DirectorProject>) => void;
  onPickAudio: () => Promise<void>;
  onAssemble: () => Promise<void>;
  onExportSrt?: () => Promise<void>;
  onReshootScene?: (sceneId: string) => void;
  onUpscaleTake?: (sceneId: string, takeId: string) => Promise<void>;
  watermarkConfig?: WatermarkConfig;
  onToggleWatermark?: (next: boolean) => void;
  onOpenWatermarkSettings?: () => void;
}

const DEFAULT_AUDIO: TimelineAudioConfig = {
  scene_volume: 1.0,
  music_volume: 0.65,
  music_offset_sec: 0,
  music_trim_end_sec: null,
  music_fade_in_sec: 0,
  music_fade_out_sec: 0,
  auto_ducking: true,
  auto_loudnorm: true,
};

const AUDIO_MODES: Array<{ id: DirectorAudioMode; label: string; desc: string }> = [
  {
    id: "native_scene_audio",
    label: "director.step4.audioNativeLabel",
    desc: "director.step4.audioNativeDesc",
  },
  {
    id: "global_music_only",
    label: "director.step4.audioMusicLabel",
    desc: "director.step4.audioMusicDesc",
  },
  {
    id: "mix_both",
    label: "director.step4.audioMixLabel",
    desc: "director.step4.audioMixDesc",
  },
];

const TRANSITION_LABELS: Record<TransitionKind, string> = {
  cut: "director.step4.trCut",
  crossfade: "director.step4.trCrossfade",
  fade_to_black: "director.step4.trFadeBlack",
};

const TRANSITION_BADGE: Record<TransitionKind, string> = {
  cut: "director.step4.trShortCut",
  crossfade: "director.step4.trShortCrossfade",
  fade_to_black: "director.step4.trShortFadeBlack",
};

function formatTime(sec: number): string {
  const s = Math.max(0, Number.isFinite(sec) ? sec : 0);
  const mins = Math.floor(s / 60);
  const rem = s - mins * 60;
  return `${String(mins).padStart(2, "0")}:${rem < 10 ? "0" : ""}${rem.toFixed(1)}`;
}

function buildTimelineFromScenes(
  project: DirectorProject,
  existingAudio?: TimelineAudioConfig
): DirectorTimeline {
  const clips: TimelineClip[] = [];
  const isMusicClip = project.project_mode === "music_clip";
  const defaultTransSec = isMusicClip ? 0.0 : project.transition_sec ?? 0.4;
  const defaultTransKind: TransitionKind =
    !isMusicClip && defaultTransSec > 0.05 ? "crossfade" : "cut";

  for (const scene of project.scenes) {
    const activeTake =
      scene.takes.find((t) => t.id === scene.active_take_id) ||
      scene.takes[scene.takes.length - 1];
    if (!activeTake) continue;
    const rawDur = activeTake.actual_duration_sec || activeTake.duration_sec || scene.duration_sec || 5;
    const targetDur =
      isMusicClip && scene.target_duration_sec && scene.target_duration_sec > 0.2
        ? Math.min(rawDur, scene.target_duration_sec)
        : rawDur;
    clips.push({
      id: `clip_${scene.id}_${activeTake.id}`,
      scene_id: scene.id,
      take_id: activeTake.id,
      title: scene.title || `Shot ${scene.order}`,
      trim_in_sec: 0,
      trim_out_sec: Number(targetDur.toFixed(2)),
      muted: false,
      transition_after: defaultTransKind,
      transition_after_sec: Number(defaultTransSec.toFixed(2)),
    });
  }

  return {
    clips,
    audio: existingAudio ? { ...DEFAULT_AUDIO, ...existingAudio } : { ...DEFAULT_AUDIO },
  };
}

export const Step4AssemblyEdit: React.FC<Step4AssemblyEditProps> = ({
  project,
  isAssembling,
  disabled = false,
  onUpdateProject,
  onPickAudio,
  onAssemble,
  onExportSrt,
  onReshootScene,
  onUpscaleTake,
  watermarkConfig,
  onToggleWatermark,
  onOpenWatermarkSettings,
}) => {
  const { t } = useI18n();
  const videoRef = useRef<HTMLVideoElement | null>(null);
  const [monitorMode, setMonitorMode] = useState<"final" | "clip">(
    project.assembled_video_path ? "final" : "clip"
  );
  const [zoomPxPerSec, setZoomPxPerSec] = useState<number>(28);
  const [playheadSec, setPlayheadSec] = useState<number>(0);

  // Map scene+take lookup for thumbnails, video paths, and max duration
  const takeMap = useMemo(() => {
    const map = new Map<string, { take: DirectorTake; sceneDuration: number }>();
    for (const s of project.scenes) {
      for (const t of s.takes) {
        map.set(`${s.id}::${t.id}`, {
          take: t,
          sceneDuration: t.actual_duration_sec || t.duration_sec || s.duration_sec || 5,
        });
      }
    }
    return map;
  }, [project.scenes]);

  const readyScenesCount = useMemo(
    () =>
      project.scenes.filter(
        (s) => s.active_take_id && s.takes.some((t) => t.id === s.active_take_id)
      ).length,
    [project.scenes]
  );

  const hasStaleTakes = useMemo(() => {
    const savedClips = project.timeline?.clips;
    if (!savedClips || savedClips.length === 0) return false;
    for (const s of project.scenes) {
      if (s.takes.length === 0) continue;
      const activeTake =
        s.takes.find((t) => t.id === s.active_take_id) || s.takes[s.takes.length - 1];
      const clip = savedClips.find((c) => c.scene_id === s.id);
      if (!clip || (activeTake && clip.take_id !== activeTake.id)) {
        return true;
      }
    }
    return false;
  }, [project.scenes, project.timeline]);

  // Derived active timeline (uses saved project.timeline if non-empty, else auto-built view)
  const timeline: DirectorTimeline = useMemo(() => {
    if (project.timeline && project.timeline.clips.length > 0) {
      return {
        clips: project.timeline.clips,
        audio: { ...DEFAULT_AUDIO, ...(project.timeline.audio || {}) },
      };
    }
    return buildTimelineFromScenes(project, project.timeline?.audio);
  }, [project]);

  const [selectedClipId, setSelectedClipId] = useState<string | null>(
    timeline.clips[0]?.id || null
  );

  // Keep selection valid when clips change
  useEffect(() => {
    if (timeline.clips.length === 0) {
      setSelectedClipId(null);
      return;
    }
    if (!selectedClipId || !timeline.clips.some((c) => c.id === selectedClipId)) {
      setSelectedClipId(timeline.clips[0].id);
    }
  }, [timeline.clips, selectedClipId]);

  // Switch monitor to final automatically when assembly finishes
  useEffect(() => {
    if (project.assembled_video_path) {
      setMonitorMode("final");
    }
  }, [project.assembled_video_path]);

  const getClipMaxDuration = (clip: TimelineClip): number => {
    return takeMap.get(`${clip.scene_id}::${clip.take_id}`)?.sceneDuration ?? 5;
  };

  const getClipEffectiveDuration = (clip: TimelineClip): number => {
    const maxD = getClipMaxDuration(clip);
    const out = clip.trim_out_sec != null ? Math.min(maxD, clip.trim_out_sec) : maxD;
    return Math.max(0.2, out - Math.max(0, clip.trim_in_sec));
  };

  const totalDurationSec = useMemo(() => {
    let sum = 0;
    timeline.clips.forEach((c, idx) => {
      sum += getClipEffectiveDuration(c);
      if (idx < timeline.clips.length - 1 && c.transition_after === "crossfade") {
        sum -= Math.min(c.transition_after_sec || 0, getClipEffectiveDuration(c) * 0.4);
      }
    });
    return Math.max(0, sum);
  }, [timeline.clips, takeMap]);

  const commitTimeline = (next: DirectorTimeline) => {
    onUpdateProject({ timeline: next });
  };

  const updateClip = (clipId: string, patch: Partial<TimelineClip>) => {
    const clips = timeline.clips.map((c) => (c.id === clipId ? { ...c, ...patch } : c));
    commitTimeline({ ...timeline, clips });
  };

  const updateAudio = (patch: Partial<TimelineAudioConfig>) => {
    commitTimeline({ ...timeline, audio: { ...timeline.audio, ...patch } });
  };

  const handleSyncFromStoryboard = () => {
    const rebuilt = buildTimelineFromScenes(project, timeline.audio);
    commitTimeline(rebuilt);
    setSelectedClipId(rebuilt.clips[0]?.id || null);
  };

  const handleMoveClip = (index: number, dir: -1 | 1) => {
    const target = index + dir;
    if (target < 0 || target >= timeline.clips.length) return;
    const copy = [...timeline.clips];
    const [item] = copy.splice(index, 1);
    copy.splice(target, 0, item);
    commitTimeline({ ...timeline, clips: copy });
  };

  const handleDuplicateClip = (index: number) => {
    const orig = timeline.clips[index];
    if (!orig) return;
    const dup: TimelineClip = {
      ...orig,
      id: `clip_${orig.scene_id}_${Date.now().toString(36)}`,
      title: `${orig.title} ${t("director.step4.copySuffix")}`,
    };
    const copy = [...timeline.clips];
    copy.splice(index + 1, 0, dup);
    commitTimeline({ ...timeline, clips: copy });
    setSelectedClipId(dup.id);
  };

  const handleSplitClip = (index: number) => {
    const orig = timeline.clips[index];
    if (!orig) return;
    const maxD = getClipMaxDuration(orig);
    const tIn = Math.max(0, orig.trim_in_sec);
    const tOut = orig.trim_out_sec != null ? Math.min(maxD, orig.trim_out_sec) : maxD;
    const dur = tOut - tIn;
    if (dur < 1.0) return;

    // Split at current video playhead if inside clip bounds, else midpoint
    let splitAt = tIn + dur / 2;
    if (
      monitorMode === "clip" &&
      selectedClipId === orig.id &&
      playheadSec > tIn + 0.4 &&
      playheadSec < tOut - 0.4
    ) {
      splitAt = playheadSec;
    }
    splitAt = Number(splitAt.toFixed(2));

    const firstPart: TimelineClip = {
      ...orig,
      trim_out_sec: splitAt,
      transition_after: "cut",
    };
    const secondPart: TimelineClip = {
      ...orig,
      id: `clip_${orig.scene_id}_${Date.now().toString(36)}`,
      title: `${orig.title} ${t("director.step4.part2Suffix")}`,
      trim_in_sec: splitAt,
      trim_out_sec: tOut,
    };
    const copy = [...timeline.clips];
    copy.splice(index, 1, firstPart, secondPart);
    commitTimeline({ ...timeline, clips: copy });
    setSelectedClipId(secondPart.id);
  };

  const handleDeleteClip = (clipId: string) => {
    const filtered = timeline.clips.filter((c) => c.id !== clipId);
    commitTimeline({ ...timeline, clips: filtered });
    if (selectedClipId === clipId) {
      setSelectedClipId(filtered[0]?.id || null);
    }
  };

  const handleCycleTransition = (clip: TimelineClip) => {
    const order: TransitionKind[] = ["cut", "crossfade", "fade_to_black"];
    const next = order[(order.indexOf(clip.transition_after) + 1) % order.length];
    updateClip(clip.id, {
      transition_after: next,
      transition_after_sec:
        next === "cut" ? clip.transition_after_sec : Math.max(0.2, clip.transition_after_sec || 0.4),
    });
  };

  const selectedIndex = timeline.clips.findIndex((c) => c.id === selectedClipId);
  const selectedClip = selectedIndex >= 0 ? timeline.clips[selectedIndex] : null;
  const selectedMeta = selectedClip
    ? takeMap.get(`${selectedClip.scene_id}::${selectedClip.take_id}`)
    : undefined;
  const selectedMaxDur = selectedClip ? getClipMaxDuration(selectedClip) : 5;
  const selectedEffDur = selectedClip ? getClipEffectiveDuration(selectedClip) : 0;

  const audioName = project.global_audio_path
    ? project.global_audio_path.split(/[\\/]/).pop()
    : null;
  const musicActive = project.audio_mode !== "native_scene_audio";
  const sceneAudioActive = project.audio_mode !== "global_music_only";

  // Build ruler tick marks every 2s or 5s depending on zoom
  const rulerStep = zoomPxPerSec >= 34 ? 2 : 5;
  const rulerTicks = useMemo(() => {
    const maxSec = Math.max(15, Math.ceil(totalDurationSec / rulerStep) * rulerStep + rulerStep);
    const out: number[] = [];
    for (let t = 0; t <= maxSec; t += rulerStep) out.push(t);
    return out;
  }, [totalDurationSec, rulerStep]);

  const timelineTrackWidthPx = Math.max(
    640,
    Math.ceil(Math.max(15, totalDurationSec + 2) * zoomPxPerSec)
  );

  return (
    <div className="space-y-4">
      {/* Top Row: Monitor (left) + Clip & Audio Inspector (right) */}
      <div className="grid grid-cols-1 lg:grid-cols-12 gap-4 items-start">
        {/* Preview Monitor */}
        <div className="lg:col-span-7 bg-brand-card border border-brand-border rounded-xl p-4 space-y-3">
          <div className="flex flex-wrap items-center justify-between gap-2">
            <div className="inline-flex items-center bg-brand-black border border-brand-border rounded-lg p-0.5">
              <button
                type="button"
                onClick={() => setMonitorMode("final")}
                className={`inline-flex items-center gap-1.5 px-2.5 py-1 rounded-md text-[11px] font-bold cursor-pointer transition-all ${
                  monitorMode === "final"
                    ? "bg-brand-accent text-on-accent"
                    : "text-brand-muted hover:text-brand-text"
                }`}
              >
                <Film className="w-3.5 h-3.5" />
                {t("director.step4.badgeFinal")}
              </button>
              <button
                type="button"
                onClick={() => setMonitorMode("clip")}
                className={`inline-flex items-center gap-1.5 px-2.5 py-1 rounded-md text-[11px] font-bold cursor-pointer transition-all ${
                  monitorMode === "clip"
                    ? "bg-brand-accent text-on-accent"
                    : "text-brand-muted hover:text-brand-text"
                }`}
              >
                <Clapperboard className="w-3.5 h-3.5" />
                {t("director.step4.badgeSelectedClip")}
              </button>
            </div>

            <div className="flex items-center gap-2">
              <span className="text-[11px] font-mono text-brand-muted bg-brand-black border border-brand-border rounded-md px-2 py-1">
                {formatTime(playheadSec)} / {formatTime(totalDurationSec)}
              </span>
              {project.assembled_video_path && (
                <button
                  type="button"
                  onClick={() => openInExplorer(project.assembled_video_path!)}
                  className="inline-flex items-center gap-1.5 px-2.5 py-1 rounded-lg bg-brand-input hover:bg-brand-border border border-brand-border text-[11px] font-bold text-brand-text cursor-pointer"
                >
                  <FolderOpen className="w-3.5 h-3.5 text-brand-accent" />
                  {t("director.step4.openFolder")}
                </button>
              )}
            </div>
          </div>

          <div className="aspect-video w-full rounded-xl bg-brand-black border border-brand-border overflow-hidden flex items-center justify-center">
            {monitorMode === "final" ? (
              project.assembled_video_path ? (
                <video
                  ref={videoRef}
                  key={project.assembled_video_path}
                  src={convertFileSrc(project.assembled_video_path)}
                  controls
                  onTimeUpdate={(e) => setPlayheadSec(e.currentTarget.currentTime)}
                  className="w-full h-full object-contain"
                />
              ) : (
                <div className="text-center text-xs text-brand-muted px-6">
                  {timeline.clips.length === 0
                    ? t("director.step4.emptyNeedShot")
                    : t("director.step4.emptyNeedAssemble")}
                </div>
              )
            ) : selectedMeta?.take.video_path ? (
              <video
                ref={videoRef}
                key={`${selectedClip?.id}_${selectedMeta.take.video_path}`}
                src={convertFileSrc(selectedMeta.take.video_path)}
                controls
                onTimeUpdate={(e) => setPlayheadSec(e.currentTarget.currentTime)}
                className="w-full h-full object-contain"
              />
            ) : (
              <div className="text-center text-xs text-brand-muted px-6">
                {t("director.step4.selectClipHint")}
              </div>
            )}
          </div>

          {/* Quick In/Out markers + Primary Assemble CTA */}
          <div className="flex flex-wrap items-center justify-between gap-2 pt-1">
            {monitorMode === "clip" && selectedClip ? (
              <div className="flex items-center gap-1.5">
                <button
                  type="button"
                  disabled={disabled}
                  onClick={() => {
                    const t = Number(playheadSec.toFixed(2));
                    const maxIn = (selectedClip.trim_out_sec ?? selectedMaxDur) - 0.3;
                    updateClip(selectedClip.id, {
                      trim_in_sec: Math.max(0, Math.min(maxIn, t)),
                    });
                  }}
                  className="px-2.5 py-1.5 rounded-lg bg-brand-input hover:bg-brand-border border border-brand-border text-[11px] font-bold text-brand-text cursor-pointer"
                >
                  {t("director.step4.setIn")}
                </button>
                <button
                  type="button"
                  disabled={disabled}
                  onClick={() => {
                    const t = Number(playheadSec.toFixed(2));
                    const minOut = selectedClip.trim_in_sec + 0.3;
                    updateClip(selectedClip.id, {
                      trim_out_sec: Math.min(selectedMaxDur, Math.max(minOut, t)),
                    });
                  }}
                  className="px-2.5 py-1.5 rounded-lg bg-brand-input hover:bg-brand-border border border-brand-border text-[11px] font-bold text-brand-text cursor-pointer"
                >
                  {t("director.step4.setOut")}
                </button>
              </div>
            ) : (
              <div className="text-[11px] text-brand-muted">
                {t("director.step4.clipsOnTimeline")} <strong className="text-brand-text">{timeline.clips.length}</strong>{" "}
                · {t("director.step4.durationLabel")} <strong className="text-brand-text font-mono">{formatTime(totalDurationSec)}</strong>
              </div>
            )}

            {onExportSrt && (
              <button
                type="button"
                disabled={disabled || isAssembling}
                onClick={onExportSrt}
                title={t("director.step4.exportSrtTip")}
                className="inline-flex items-center justify-center gap-1.5 px-3 py-2.5 rounded-xl bg-brand-input hover:bg-brand-border border border-brand-border text-brand-text disabled:opacity-45 text-xs font-bold transition-all cursor-pointer"
              >
                <FileText className="w-3.5 h-3.5 text-brand-accent" />
                <span>{t("director.step4.exportSrtBtn")}</span>
              </button>
            )}

            {watermarkConfig && onToggleWatermark && onOpenWatermarkSettings && (
              <WatermarkTogglePill
                config={watermarkConfig}
                enabled={Boolean(watermarkConfig.enabled_by_default)}
                onToggle={onToggleWatermark}
                onOpenSettings={onOpenWatermarkSettings}
              />
            )}

            <button
              type="button"
              disabled={disabled || isAssembling || timeline.clips.length === 0}
              onClick={onAssemble}
              className="inline-flex items-center justify-center gap-2 px-5 py-2.5 rounded-xl bg-brand-accent hover:bg-brand-accent-hover disabled:opacity-50 text-on-accent text-xs font-extrabold transition-all cursor-pointer shadow-md"
            >
              {isAssembling ? (
                <>
                  <RefreshCw className="w-4 h-4 animate-spin" />
                  <span>{t("director.step4.assembling")}</span>
                </>
              ) : (
                <>
                  <Scissors className="w-4 h-4" />
                  <span>{t("director.step4.assembleBtn")}</span>
                </>
              )}
            </button>
          </div>
        </div>

        {/* Right Column: Selected Clip Inspector + Audio Mixer */}
        <div className="lg:col-span-5 space-y-3">
          {/* Selected Clip Inspector */}
          <div className="bg-brand-card border border-brand-border rounded-xl p-3.5 space-y-3">
            <div className="flex items-center justify-between gap-2">
              <h4 className="text-xs font-extrabold text-brand-text truncate">
                {selectedClip
                  ? t("director.step4.inspectorClip", { n: selectedIndex + 1, title: selectedClip.title })
                  : t("director.step4.inspectorEmpty")}
              </h4>
              {selectedClip && (
                <span className="px-2 py-0.5 rounded bg-brand-black border border-brand-border text-[10px] font-mono font-bold text-brand-accent shrink-0">
                  {t("director.step4.secFloat", { s: selectedEffDur.toFixed(1) })}
                </span>
              )}
            </div>

            {selectedClip ? (
              <>
                {/* Clip actions toolbar */}
                <div className="flex flex-wrap items-center gap-1.5">
                  <button
                    type="button"
                    disabled={disabled || selectedIndex <= 0}
                    onClick={() => handleMoveClip(selectedIndex, -1)}
                    title={t("director.step4.moveLeftTip")}
                    className="p-1.5 rounded-lg bg-brand-input hover:bg-brand-border border border-brand-border text-brand-text disabled:opacity-35 cursor-pointer"
                  >
                    <ArrowLeft className="w-3.5 h-3.5" />
                  </button>
                  <button
                    type="button"
                    disabled={disabled || selectedIndex >= timeline.clips.length - 1}
                    onClick={() => handleMoveClip(selectedIndex, 1)}
                    title={t("director.step4.moveRightTip")}
                    className="p-1.5 rounded-lg bg-brand-input hover:bg-brand-border border border-brand-border text-brand-text disabled:opacity-35 cursor-pointer"
                  >
                    <ArrowRight className="w-3.5 h-3.5" />
                  </button>
                  <button
                    type="button"
                    disabled={disabled}
                    onClick={() => handleDuplicateClip(selectedIndex)}
                    title={t("director.step4.dupTip")}
                    className="inline-flex items-center gap-1 px-2 py-1.5 rounded-lg bg-brand-input hover:bg-brand-border border border-brand-border text-[10px] font-bold text-brand-text cursor-pointer"
                  >
                    <Copy className="w-3 h-3" />
                    {t("director.step4.dupLabel")}
                  </button>
                  <button
                    type="button"
                    disabled={disabled || selectedEffDur < 1.0}
                    onClick={() => handleSplitClip(selectedIndex)}
                    title={t("director.step4.splitTip")}
                    className="inline-flex items-center gap-1 px-2 py-1.5 rounded-lg bg-brand-input hover:bg-brand-border border border-brand-border text-[10px] font-bold text-brand-text disabled:opacity-35 cursor-pointer"
                  >
                    <Scissors className="w-3 h-3" />
                    {t("director.step4.splitLabel")}
                  </button>
                  <button
                    type="button"
                    disabled={disabled}
                    onClick={() => updateClip(selectedClip.id, { muted: !selectedClip.muted })}
                    title={t("director.step4.muteTip")}
                    className={`inline-flex items-center gap-1 px-2 py-1.5 rounded-lg border text-[10px] font-bold cursor-pointer ${
                      selectedClip.muted
                        ? "bg-rose-500/15 border-rose-500/40 text-rose-400"
                        : "bg-brand-input border-brand-border text-brand-text hover:bg-brand-border"
                    }`}
                  >
                    {selectedClip.muted ? (
                      <VolumeX className="w-3 h-3" />
                    ) : (
                      <Volume2 className="w-3 h-3" />
                    )}
                    {selectedClip.muted ? t("director.step4.muted") : t("director.step4.soundOn")}
                  </button>
                  {onReshootScene && (
                    <button
                      type="button"
                      disabled={disabled}
                      onClick={() => onReshootScene(selectedClip.scene_id)}
                      title={t("director.step4.reshootTip")}
                      className="inline-flex items-center gap-1 px-2 py-1.5 rounded-lg bg-brand-input hover:bg-brand-border border border-brand-border text-[10px] font-bold text-brand-text disabled:opacity-35 cursor-pointer"
                    >
                      <RefreshCw className="w-3 h-3 text-brand-accent" />
                      {t("director.step4.reshootLabel")}
                    </button>
                  )}
                  {onUpscaleTake && (() => {
                    const clipScene = project.scenes.find((s) => s.id === selectedClip.scene_id);
                    const isStale = !clipScene || clipScene.active_take_id !== selectedClip.take_id;
                    return (
                      <button
                        type="button"
                        disabled={disabled || isStale}
                        onClick={() => void onUpscaleTake(selectedClip.scene_id, selectedClip.take_id)}
                        title={
                          isStale
                            ? t("director.step4.upscaleStaleTip")
                            : t("director.step4.upscaleTip")
                        }
                        className="inline-flex items-center gap-1 px-2 py-1.5 rounded-lg bg-brand-input hover:bg-brand-border border border-brand-border text-[10px] font-bold text-brand-text disabled:opacity-35 cursor-pointer"
                      >
                        <Sparkles className="w-3 h-3 text-brand-accent" />
                        {t("director.step4.upscaleLabel")}
                      </button>
                    );
                  })()}
                  <button
                    type="button"
                    disabled={disabled}
                    onClick={() => handleDeleteClip(selectedClip.id)}
                    title={t("director.step4.removeClipTip")}
                    className="ml-auto p-1.5 rounded-lg bg-brand-input hover:bg-rose-500/20 border border-brand-border text-brand-muted hover:text-rose-400 cursor-pointer"
                  >
                    <Trash2 className="w-3.5 h-3.5" />
                  </button>
                </div>

                {/* Trim In / Out sliders */}
                <div className="grid grid-cols-2 gap-2.5 pt-1">
                  <div className="space-y-1">
                    <div className="flex justify-between text-[10px]">
                      <span className="text-brand-muted font-bold">{t("director.step4.trimIn")}</span>
                      <span className="font-mono text-brand-text">
                        {t("director.step4.secShort", { s: selectedClip.trim_in_sec.toFixed(1) })}
                      </span>
                    </div>
                    <input
                      type="range"
                      min={0}
                      max={Math.max(0.1, (selectedClip.trim_out_sec ?? selectedMaxDur) - 0.3)}
                      step={0.1}
                      disabled={disabled}
                      value={selectedClip.trim_in_sec}
                      onChange={(e) =>
                        updateClip(selectedClip.id, {
                          trim_in_sec: parseFloat(e.target.value),
                        })
                      }
                      className="w-full accent-brand-accent cursor-pointer"
                    />
                  </div>
                  <div className="space-y-1">
                    <div className="flex justify-between text-[10px]">
                      <span className="text-brand-muted font-bold">{t("director.step4.trimOut")}</span>
                      <span className="font-mono text-brand-text">
                        {t("director.step4.secShort", { s: (selectedClip.trim_out_sec ?? selectedMaxDur).toFixed(1) })}
                      </span>
                    </div>
                    <input
                      type="range"
                      min={Math.min(selectedMaxDur, selectedClip.trim_in_sec + 0.3)}
                      max={selectedMaxDur}
                      step={0.1}
                      disabled={disabled}
                      value={selectedClip.trim_out_sec ?? selectedMaxDur}
                      onChange={(e) =>
                        updateClip(selectedClip.id, {
                          trim_out_sec: parseFloat(e.target.value),
                        })
                      }
                      className="w-full accent-brand-accent cursor-pointer"
                    />
                  </div>
                </div>

                {/* Transition after clip */}
                {selectedIndex < timeline.clips.length - 1 && (
                  <div className="space-y-2 pt-2 border-t border-brand-border/60">
                    <div className="flex items-center justify-between text-[10px]">
                      <span className="font-bold text-brand-muted">{t("director.step4.transitionAfter")}</span>
                      {selectedClip.transition_after !== "cut" && (
                        <span className="font-mono font-bold text-brand-accent">
                          {t("director.step4.secFloat", { s: (selectedClip.transition_after_sec || 0.4).toFixed(1) })}
                        </span>
                      )}
                    </div>
                    <div className="grid grid-cols-3 gap-1.5">
                      {(["cut", "crossfade", "fade_to_black"] as TransitionKind[]).map((kind) => (
                        <button
                          key={kind}
                          type="button"
                          disabled={disabled}
                          onClick={() => updateClip(selectedClip.id, { transition_after: kind })}
                          className={`py-1 rounded-lg border text-[10px] font-bold cursor-pointer transition-all ${
                            selectedClip.transition_after === kind
                              ? "bg-brand-accent/15 border-brand-accent text-brand-text"
                              : "bg-brand-input border-brand-border text-brand-muted hover:text-brand-text"
                          }`}
                        >
                          {t(TRANSITION_LABELS[kind] as any)}
                        </button>
                      ))}
                    </div>
                    {selectedClip.transition_after !== "cut" && (
                      <input
                        type="range"
                        min={0.1}
                        max={1.5}
                        step={0.1}
                        disabled={disabled}
                        value={selectedClip.transition_after_sec || 0.4}
                        onChange={(e) =>
                          updateClip(selectedClip.id, {
                            transition_after_sec: parseFloat(e.target.value),
                          })
                        }
                        className="w-full accent-brand-accent cursor-pointer"
                      />
                    )}
                  </div>
                )}
              </>
            ) : (
              <div className="text-[11px] text-brand-muted">
                {t("director.step4.emptyTimeline")}
              </div>
            )}
          </div>

          {/* Audio Mixer */}
          <div className="bg-brand-card border border-brand-border rounded-xl p-3.5 space-y-3">
            {/* Global transition mode for all cuts */}
            {timeline.clips.length > 1 && (
              <div className="space-y-1.5 pb-2.5 border-b border-brand-border/60">
                <div className="text-[10px] font-bold text-brand-muted">
                  {t("director.step4.globalTransitionLabel")}
                </div>
                <div className="grid grid-cols-2 gap-1.5">
                  <button
                    type="button"
                    disabled={disabled}
                    onClick={() => {
                      const nextClips = timeline.clips.map((c) => ({
                        ...c,
                        transition_after: "cut" as TransitionKind,
                        transition_after_sec: 0,
                      }));
                      onUpdateProject({
                        transition_sec: 0,
                        timeline: { ...timeline, clips: nextClips },
                      });
                    }}
                    className={`py-1.5 px-2 rounded-lg border text-[10px] font-bold cursor-pointer transition-all ${
                      (project.transition_sec ?? 0) <= 0.05 &&
                      timeline.clips.slice(0, -1).every((c) => c.transition_after === "cut")
                        ? "bg-brand-accent/15 border-brand-accent text-brand-text"
                        : "bg-brand-input border-brand-border text-brand-muted hover:text-brand-text"
                    }`}
                  >
                    {t("director.step4.globalCutBtn")}
                  </button>
                  <button
                    type="button"
                    disabled={disabled}
                    onClick={() => {
                      const nextClips = timeline.clips.map((c) => ({
                        ...c,
                        transition_after: "crossfade" as TransitionKind,
                        transition_after_sec: 0.4,
                      }));
                      onUpdateProject({
                        transition_sec: 0.4,
                        timeline: { ...timeline, clips: nextClips },
                      });
                    }}
                    className={`py-1.5 px-2 rounded-lg border text-[10px] font-bold cursor-pointer transition-all ${
                      timeline.clips.slice(0, -1).every((c) => c.transition_after === "crossfade")
                        ? "bg-brand-accent/15 border-brand-accent text-brand-text"
                        : "bg-brand-input border-brand-border text-brand-muted hover:text-brand-text"
                    }`}
                  >
                    {t("director.step4.globalCrossfadeBtn")}
                  </button>
                </div>
              </div>
            )}
            <div className="flex items-center justify-between">
              <h4 className="text-xs font-extrabold text-brand-text flex items-center gap-1.5">
                <Volume2 className="w-3.5 h-3.5 text-brand-accent" />
                {t("director.step4.audioMixerHeading")}
              </h4>
              <button
                type="button"
                disabled={disabled}
                onClick={onPickAudio}
                className="inline-flex items-center gap-1 px-2 py-1 rounded-md bg-brand-input hover:bg-brand-border border border-brand-border text-[10px] font-bold text-brand-text cursor-pointer"
              >
                <Upload className="w-3 h-3 text-brand-accent" />
                {audioName ? t("director.step4.replaceTrack") : t("director.step4.pickTrack")}
              </button>
            </div>

            <div className="grid grid-cols-1 gap-1.5">
              {AUDIO_MODES.map((m) => (
                <button
                  key={m.id}
                  type="button"
                  disabled={disabled}
                  onClick={() => onUpdateProject({ audio_mode: m.id })}
                  className={`w-full text-left px-2.5 py-1.5 rounded-lg border transition-all cursor-pointer ${
                    project.audio_mode === m.id
                      ? "bg-brand-accent/15 border-brand-accent text-brand-text"
                      : "bg-brand-input/60 border-brand-border text-brand-muted hover:text-brand-text"
                  }`}
                >
                  <div className="text-[11px] font-bold">{t(m.label as any)}</div>
                  <div className="text-[10px] opacity-80">{t(m.desc as any)}</div>
                </button>
              ))}
            </div>

            {audioName && (
              <div className="text-[10px] font-mono text-brand-muted truncate bg-brand-black/50 border border-brand-border rounded px-2 py-1 flex items-center gap-1.5">
                <Music className="w-3 h-3 text-brand-accent shrink-0" />
                <span className="truncate">{audioName}</span>
              </div>
            )}

            <div className="grid grid-cols-2 gap-2.5 pt-1">
              <div className={`space-y-1 ${sceneAudioActive ? "" : "opacity-45"}`}>
                <div className="flex justify-between text-[10px]">
                  <span className="text-brand-muted font-bold">{t("director.step4.scenesVol")}</span>
                  <span className="font-mono text-brand-text">
                    {Math.round((timeline.audio.scene_volume ?? 1) * 100)}%
                  </span>
                </div>
                <input
                  type="range"
                  min={0}
                  max={2}
                  step={0.05}
                  disabled={disabled || !sceneAudioActive}
                  value={timeline.audio.scene_volume ?? 1}
                  onChange={(e) => updateAudio({ scene_volume: parseFloat(e.target.value) })}
                  className="w-full accent-brand-accent cursor-pointer"
                />
              </div>

              <div className={`space-y-1 ${musicActive ? "" : "opacity-45"}`}>
                <div className="flex justify-between text-[10px]">
                  <span className="text-brand-muted font-bold">{t("director.step4.musicVol")}</span>
                  <span className="font-mono text-brand-text">
                    {Math.round((timeline.audio.music_volume ?? 0.65) * 100)}%
                  </span>
                </div>
                <input
                  type="range"
                  min={0}
                  max={2}
                  step={0.05}
                  disabled={disabled || !musicActive}
                  value={timeline.audio.music_volume ?? 0.65}
                  onChange={(e) => updateAudio({ music_volume: parseFloat(e.target.value) })}
                  className="w-full accent-brand-accent cursor-pointer"
                />
              </div>
            </div>

            {musicActive && (
              <div className="space-y-2 pt-2 border-t border-brand-border/60">
                <div className="grid grid-cols-3 gap-2">
                  <div className="space-y-1">
                    <label className="text-[9px] font-bold text-brand-muted block">
                      {t("director.step4.offsetSec")}
                    </label>
                    <input
                      type="number"
                      min={0}
                      step={0.5}
                      disabled={disabled}
                      value={timeline.audio.music_offset_sec ?? 0}
                      onChange={(e) =>
                        updateAudio({
                          music_offset_sec: Math.max(0, parseFloat(e.target.value) || 0),
                        })
                      }
                      className="w-full px-1.5 py-1 rounded bg-brand-input border border-brand-border text-[11px] font-mono text-brand-text"
                    />
                  </div>
                  <div className="space-y-1">
                    <label className="text-[9px] font-bold text-brand-muted block">
                      {t("director.step4.fadeInSec")}
                    </label>
                    <input
                      type="number"
                      min={0}
                      max={10}
                      step={0.2}
                      disabled={disabled}
                      value={timeline.audio.music_fade_in_sec ?? 0}
                      onChange={(e) =>
                        updateAudio({
                          music_fade_in_sec: Math.max(0, parseFloat(e.target.value) || 0),
                        })
                      }
                      className="w-full px-1.5 py-1 rounded bg-brand-input border border-brand-border text-[11px] font-mono text-brand-text"
                    />
                  </div>
                  <div className="space-y-1">
                    <label className="text-[9px] font-bold text-brand-muted block">
                      {t("director.step4.fadeOutSec")}
                    </label>
                    <input
                      type="number"
                      min={0}
                      max={10}
                      step={0.2}
                      disabled={disabled}
                      value={timeline.audio.music_fade_out_sec ?? 0}
                      onChange={(e) =>
                        updateAudio({
                          music_fade_out_sec: Math.max(0, parseFloat(e.target.value) || 0),
                        })
                      }
                      className="w-full px-1.5 py-1 rounded bg-brand-input border border-brand-border text-[11px] font-mono text-brand-text"
                    />
                  </div>
                </div>

                {project.audio_mode === "mix_both" && (
                  <label className="flex items-center justify-between text-[11px] font-bold text-brand-text cursor-pointer">
                    <span>{t("director.step4.autoDucking")}</span>
                    <input
                      type="checkbox"
                      disabled={disabled}
                      checked={Boolean(timeline.audio.auto_ducking)}
                      onChange={(e) => updateAudio({ auto_ducking: e.target.checked })}
                      className="accent-brand-accent cursor-pointer"
                    />
                  </label>
                )}
              </div>
            )}

            <label className="flex items-center justify-between text-[11px] font-bold text-brand-text cursor-pointer pt-2 border-t border-brand-border/60">
              <span>{t("director.step4.autoLoudnorm")}</span>
              <input
                type="checkbox"
                disabled={disabled}
                checked={timeline.audio.auto_loudnorm !== false}
                onChange={(e) => updateAudio({ auto_loudnorm: e.target.checked })}
                className="accent-brand-accent cursor-pointer"
              />
            </label>
          </div>
        </div>
      </div>

      {/* Bottom Full-Width Multi-Track Visual Timeline */}
      <div className="bg-brand-card border border-brand-border rounded-xl p-3.5 space-y-2.5">
        <div className="flex flex-wrap items-center justify-between gap-2">
          <div className="flex items-center gap-2">
            <h3 className="text-xs font-extrabold text-brand-text">{t("director.step4.timelineHeading")}</h3>
            <span className="text-[10px] font-mono text-brand-muted bg-brand-black border border-brand-border px-2 py-0.5 rounded-full">
              {t("director.step4.clipsShort", { count: timeline.clips.length, dur: formatTime(totalDurationSec) })}
            </span>
            {project.project_mode === "music_clip" && (
              <span className="text-[10px] font-bold text-brand-accent bg-brand-accent/15 border border-brand-accent/40 px-2 py-0.5 rounded-full">
                {t("director.step4.songSyncBadge")}
              </span>
            )}
          </div>
          <div className="flex items-center gap-2">
            <button
              type="button"
              disabled={disabled || readyScenesCount === 0}
              onClick={handleSyncFromStoryboard}
              title={
                hasStaleTakes
                  ? t("director.step4.syncStaleTip")
                  : t("director.step4.syncTip")
              }
              className={`inline-flex items-center gap-1.5 px-2.5 py-1 rounded-lg border text-[11px] font-bold cursor-pointer disabled:opacity-40 transition-colors ${
                hasStaleTakes
                  ? "bg-brand-accent/15 border-brand-accent/70 text-brand-accent hover:bg-brand-accent/25"
                  : "bg-brand-input hover:bg-brand-border border-brand-border text-brand-text"
              }`}
            >
              <RotateCcw className="w-3 h-3 text-brand-accent" />
              {hasStaleTakes ? t("director.step4.syncStaleBtn") : t("director.step4.syncBtn")}
            </button>
            <div className="inline-flex items-center gap-1 bg-brand-black border border-brand-border rounded-lg p-0.5">
              <button
                type="button"
                onClick={() => setZoomPxPerSec((z) => Math.max(14, z - 6))}
                title={t("director.step4.zoomOutTip")}
                className="p-1 text-brand-muted hover:text-brand-text cursor-pointer"
              >
                <ZoomOut className="w-3.5 h-3.5" />
              </button>
              <button
                type="button"
                onClick={() => setZoomPxPerSec((z) => Math.min(72, z + 6))}
                title={t("director.step4.zoomInTip")}
                className="p-1 text-brand-muted hover:text-brand-text cursor-pointer"
              >
                <ZoomIn className="w-3.5 h-3.5" />
              </button>
            </div>
          </div>
        </div>

        {/* Scrollable timeline tracks */}
        <div className="overflow-x-auto rounded-lg bg-brand-black border border-brand-border">
          <div style={{ width: `${timelineTrackWidthPx + 48}px` }} className="min-w-full">
            {/* Time ruler */}
            <div className="flex border-b border-brand-border/70 h-6">
              <div className="w-12 shrink-0 border-r border-brand-border/70 flex items-center justify-center text-[9px] font-mono text-brand-muted">
                t
              </div>
              <div className="relative flex-1">
                {rulerTicks.map((t) => (
                  <div
                    key={t}
                    style={{ left: `${t * zoomPxPerSec}px` }}
                    className="absolute top-0 bottom-0 border-l border-brand-border/50 pl-1 flex items-center text-[9px] font-mono text-brand-muted select-none"
                  >
                    {t}s
                  </div>
                ))}
              </div>
            </div>

            {/* Video track V1 */}
            <div className="flex border-b border-brand-border/70 min-h-[76px]">
              <div className="w-12 shrink-0 border-r border-brand-border/70 bg-brand-card/60 flex flex-col items-center justify-center text-[10px] font-mono font-extrabold text-brand-accent">
                V1
              </div>
              <div className="flex-1 flex items-center gap-1 p-1.5">
                {timeline.clips.length === 0 ? (
                  <div className="text-[11px] text-brand-muted px-3">
                    {t("director.step4.noTakes")}
                  </div>
                ) : (
                  timeline.clips.map((clip, idx) => {
                    const effDur = getClipEffectiveDuration(clip);
                    const widthPx = Math.max(82, Math.round(effDur * zoomPxPerSec));
                    const meta = takeMap.get(`${clip.scene_id}::${clip.take_id}`);
                    const isSel = clip.id === selectedClipId;
                    return (
                      <React.Fragment key={clip.id}>
                        <button
                          type="button"
                          onClick={() => {
                            setSelectedClipId(clip.id);
                            setMonitorMode("clip");
                            setPlayheadSec(clip.trim_in_sec || 0);
                          }}
                          style={{ width: `${widthPx}px` }}
                          className={`relative h-[62px] rounded-lg border overflow-hidden shrink-0 text-left transition-all cursor-pointer group ${
                            isSel
                              ? "border-brand-accent bg-brand-accent/20 ring-1 ring-brand-accent/50"
                              : "border-brand-border bg-brand-input/70 hover:border-brand-accent/50"
                          }`}
                        >
                          {meta?.take.thumbnail_path && (
                            <img
                              src={convertFileSrc(meta.take.thumbnail_path)}
                              alt={clip.title}
                              className="absolute inset-0 w-full h-full object-cover opacity-35 group-hover:opacity-45 transition-opacity"
                            />
                          )}
                          <div className="on-media-overlay relative z-10 h-full p-1.5 flex flex-col justify-between bg-gradient-to-t from-black/80 via-black/30 to-black/50">
                            <div className="flex items-center justify-between gap-1">
                              <span className="text-[10px] font-bold text-white truncate">
                                {idx + 1}. {clip.title}
                              </span>
                              {clip.muted && (
                                <VolumeX className="w-3 h-3 text-rose-400 shrink-0" />
                              )}
                            </div>
                            <div className="flex items-center justify-between text-[9px] font-mono text-white/85">
                              <span>{t("director.step4.secShort", { s: effDur.toFixed(1) })}</span>
                              {clip.trim_in_sec > 0.05 && <span>in {clip.trim_in_sec.toFixed(1)}</span>}
                            </div>
                          </div>
                        </button>

                        {idx < timeline.clips.length - 1 && (
                          <button
                            type="button"
                            disabled={disabled}
                            onClick={() => handleCycleTransition(clip)}
                            title={t("director.step4.transitionCycleTip", { label: t(TRANSITION_LABELS[clip.transition_after] as any) })}
                            className={`h-8 px-1.5 rounded border text-[9px] font-mono font-bold shrink-0 cursor-pointer transition-colors ${
                              clip.transition_after === "cut"
                                ? "bg-brand-black border-brand-border text-brand-muted hover:text-brand-text"
                                : clip.transition_after === "crossfade"
                                ? "bg-brand-accent/20 border-brand-accent/50 text-brand-accent"
                                : "bg-brand-input border-brand-border text-brand-text"
                            }`}
                          >
                            {t(TRANSITION_BADGE[clip.transition_after] as any)}
                          </button>
                        )}
                      </React.Fragment>
                    );
                  })
                )}
              </div>
            </div>

            {/* Audio track A1 (Music) */}
            <div className="flex min-h-[38px]">
              <div className="w-12 shrink-0 border-r border-brand-border/70 bg-brand-card/60 flex items-center justify-center text-[10px] font-mono font-extrabold text-brand-muted">
                A1
              </div>
              <div className="flex-1 p-1.5 flex items-center">
                {audioName && musicActive ? (
                  <div
                    style={{
                      width: `${Math.max(
                        120,
                        Math.round(Math.max(4, totalDurationSec) * zoomPxPerSec)
                      )}px`,
                    }}
                    className="h-6 rounded-md bg-brand-accent/15 border border-brand-accent/40 px-2 flex items-center justify-between gap-2 text-[10px] text-brand-text overflow-hidden"
                  >
                    <span className="inline-flex items-center gap-1 truncate font-semibold">
                      <Music className="w-3 h-3 text-brand-accent shrink-0" />
                      {audioName}
                    </span>
                    <span className="font-mono text-[9px] text-brand-muted shrink-0">
                      +{timeline.audio.music_offset_sec.toFixed(1)}s · {Math.round(timeline.audio.music_volume * 100)}%
                    </span>
                  </div>
                ) : (
                  <div className="text-[10px] text-brand-muted px-2">
                    {musicActive
                      ? t("director.step4.noTrackSelected")
                      : t("director.step4.nativeAudioMutedTrack")}
                  </div>
                )}
              </div>
            </div>
          </div>
        </div>
      </div>
    </div>
  );
};
