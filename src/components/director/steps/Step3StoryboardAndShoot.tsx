import React, { useEffect, useState } from "react";
import {
  Clapperboard,
  Plus,
  RefreshCw,
  Play,
  ArrowRight,
  Sparkles,
} from "lucide-react";
import {
  DirectorProject,
  DirectorRenderProgressPayload,
  DirectorScene,
  ShotFixKind,
} from "../../../types/director";
import { convertFileSrc } from "../../../utils/tauri";
import { AudioTimelineBar } from "../AudioTimelineBar";
import { ShotCardCompact } from "../ShotCardCompact";
import { useI18n } from "../../../i18n";

interface Step3StoryboardAndShootProps {
  project: DirectorProject;
  renderProgress: DirectorRenderProgressPayload | null;
  renderingSceneId: string | null;
  activeCardProgress?: {
    percent: number;
    step: number;
    maxSteps: number;
    stage: string;
    elapsedSec: number;
    preview?: string | null;
  } | null;
  isRenderingAll: boolean;
  generatingKeyframeSceneId?: string | null;
  isGeneratingAllKeyframes?: boolean;
  isBreakingShots: boolean;
  disabled?: boolean;
  onUpdateProject: (patch: Partial<DirectorProject>) => void;
  onRenderScene: (sceneId: string) => Promise<void>;
  onGenerateSceneKeyframe?: (sceneId: string) => Promise<void>;
  onUploadSceneKeyframeFromDisk?: (sceneId: string) => void;
  onPickSceneKeyframeFromGallery?: (sceneId: string) => void;
  onClearSceneKeyframe?: (sceneId: string) => void;
  onGenerateAllKeyframes?: () => Promise<void>;
  onApplyShotFixAndRerender: (sceneId: string, fixKind: ShotFixKind) => Promise<void>;
  onRenderAll: () => Promise<void>;
  onRegenerateStoryboard: () => Promise<void>;
  onNextStep: () => void;
  onOpenSceneLoraPicker?: (sceneId: string) => void;
  onCancelRender?: () => void;
}

export const Step3StoryboardAndShoot: React.FC<Step3StoryboardAndShootProps> = ({
  project,
  renderProgress,
  renderingSceneId,
  activeCardProgress = null,
  isRenderingAll,
  generatingKeyframeSceneId = null,
  isGeneratingAllKeyframes = false,
  isBreakingShots,
  disabled = false,
  onUpdateProject,
  onRenderScene,
  onGenerateSceneKeyframe,
  onUploadSceneKeyframeFromDisk,
  onPickSceneKeyframeFromGallery,
  onClearSceneKeyframe,
  onGenerateAllKeyframes,
  onApplyShotFixAndRerender,
  onRenderAll,
  onRegenerateStoryboard,
  onNextStep,
  onOpenSceneLoraPicker,
  onCancelRender,
}) => {
  const { t } = useI18n();
  const [selectedSceneId, setSelectedSceneId] = useState<string | null>(
    project.scenes[0]?.id || null
  );
  const [confirmRegenerate, setConfirmRegenerate] = useState(false);

  useEffect(() => {
    if (!confirmRegenerate) return;
    const t = window.setTimeout(() => setConfirmRegenerate(false), 4000);
    return () => window.clearTimeout(t);
  }, [confirmRegenerate]);

  const selectedScene =
    project.scenes.find((s) => s.id === selectedSceneId) || project.scenes[0] || null;
  const activeTake =
    selectedScene?.takes.find((t) => t.id === selectedScene.active_take_id) ||
    selectedScene?.takes[selectedScene.takes.length - 1] ||
    null;

  const totalShots = project.scenes.length;
  const renderedShots = project.scenes.filter(
    (s) => s.active_take_id && s.takes.some((t) => t.id === s.active_take_id)
  ).length;
  const totalDurationSec = project.scenes.reduce((acc, s) => acc + (s.duration_sec || 0), 0);

  const updateScene = (id: string, patch: Partial<DirectorScene>) => {
    const scenes = project.scenes.map((s) => (s.id === id ? { ...s, ...patch } : s));
    onUpdateProject({ scenes });
  };

  const isMusicClip = (project.project_mode || "mini_film") === "music_clip";
  const trackEndSec = project.clip_end_sec ?? project.music_analysis?.duration_sec ?? Infinity;

  const handleResizeShotBoundary = (
    leftSceneId: string,
    rightSceneId: string,
    newBoundarySec: number
  ) => {
    const round1 = (v: number) => Math.round(v * 10) / 10;
    const bound = round1(Math.max(0, Math.min(trackEndSec, newBoundarySec)));
    const scenes = project.scenes.map((s) => {
      if (s.id === leftSceneId && s.audio_start_sec != null) {
        const dur = Math.max(2, round1(bound - s.audio_start_sec));
        return {
          ...s,
          audio_end_sec: bound,
          target_duration_sec: dur,
          duration_sec: Math.min(20, Math.max(2, Math.round(dur))),
        };
      }
      if (s.id === rightSceneId && s.audio_end_sec != null) {
        const dur = Math.max(2, round1(s.audio_end_sec - bound));
        return {
          ...s,
          audio_start_sec: bound,
          target_duration_sec: dur,
          duration_sec: Math.min(20, Math.max(2, Math.round(dur))),
        };
      }
      return s;
    });
    onUpdateProject({ scenes });
  };

  const handleChangeSceneDuration = (sceneId: string, newDurationSec: number) => {
    if (!isMusicClip) {
      updateScene(sceneId, { duration_sec: newDurationSec });
      return;
    }
    const round1 = (v: number) => Math.round(v * 10) / 10;
    const scenes = project.scenes.map((s) => ({ ...s }));
    const idx = scenes.findIndex((s) => s.id === sceneId);
    if (idx < 0) return;

    const target = scenes[idx];
    target.duration_sec = newDurationSec;
    target.target_duration_sec = newDurationSec;
    if (target.audio_start_sec != null) {
      const desiredEnd = round1(Math.min(trackEndSec, target.audio_start_sec + newDurationSec));
      target.audio_end_sec = Math.max(round1(target.audio_start_sec + 2), desiredEnd);
      // Ripple-shift subsequent shots so overlaps don't pile up automatically
      let cursor = target.audio_end_sec;
      for (let i = idx + 1; i < scenes.length; i++) {
        const sc = scenes[i];
        if (sc.audio_start_sec == null || sc.audio_end_sec == null) continue;
        if (sc.audio_start_sec < cursor - 0.01) {
          const origLen = Math.max(2, round1(sc.audio_end_sec - sc.audio_start_sec));
          const nextStart = round1(Math.min(trackEndSec, cursor));
          const nextEnd = round1(Math.min(trackEndSec, nextStart + origLen));
          sc.audio_start_sec = nextStart;
          sc.audio_end_sec = Math.max(nextStart, nextEnd);
          const actualLen = round1(sc.audio_end_sec - sc.audio_start_sec);
          if (actualLen >= 1) {
            sc.target_duration_sec = actualLen;
          }
          cursor = sc.audio_end_sec;
        } else {
          break;
        }
      }
    }
    onUpdateProject({ scenes });
  };

  const handleAlignAllOverlaps = () => {
    const round1 = (v: number) => Math.round(v * 10) / 10;
    const scenes = project.scenes.map((s) => ({ ...s }));
    let prevEnd: number | null = null;
    for (let i = 0; i < scenes.length; i++) {
      const sc = scenes[i];
      if (sc.audio_start_sec == null || sc.audio_end_sec == null) continue;
      if (prevEnd != null && sc.audio_start_sec < prevEnd - 0.01) {
        const origLen = Math.max(2, round1(sc.audio_end_sec - sc.audio_start_sec));
        const nextStart = round1(Math.min(trackEndSec, prevEnd));
        const nextEnd = round1(Math.min(trackEndSec, nextStart + origLen));
        sc.audio_start_sec = nextStart;
        sc.audio_end_sec = Math.max(nextStart, nextEnd);
        const actualLen = round1(sc.audio_end_sec - sc.audio_start_sec);
        if (actualLen >= 1) {
          sc.target_duration_sec = actualLen;
        }
      }
      prevEnd = sc.audio_end_sec;
    }
    onUpdateProject({ scenes });
  };

  const addScene = () => {
    const order = project.scenes.length + 1;
    const newScene: DirectorScene = {
      id: `scene_${Date.now().toString(36)}`,
      order,
      title: t("director.step3.defaultShotTitle", { n: order }),
      duration_sec: 5,
      mode: "t2v",
      continuity_mode: order === 1 ? "shot" : "context",
      shot_type: "story",
      prompt_raw: "",
      prompt_en: "",
      prompt_ru: "",
      reference_assets: [],
      loras: [],
      seed: null,
      takes: [],
      active_take_id: null,
      character_ids: [],
      location_id: null,
      prop_ids: [],
    };
    onUpdateProject({ scenes: [...project.scenes, newScene] });
    setSelectedSceneId(newScene.id);
  };

  const moveScene = (index: number, dir: -1 | 1) => {
    const target = index + dir;
    if (target < 0 || target >= project.scenes.length) return;
    const copy = [...project.scenes];
    const [moved] = copy.splice(index, 1);
    copy.splice(target, 0, moved);
    const reindexed = copy.map((s, i) => ({ ...s, order: i + 1 }));
    onUpdateProject({ scenes: reindexed });
  };

  const deleteScene = (id: string) => {
    if (project.scenes.length <= 1) return;
    const filtered = project.scenes
      .filter((s) => s.id !== id)
      .map((s, i) => ({ ...s, order: i + 1 }));
    onUpdateProject({ scenes: filtered });
    if (selectedSceneId === id) {
      setSelectedSceneId(filtered[0]?.id || null);
    }
  };

  return (
    <div className="space-y-4">
      {/* Top action bar with live summary */}
      <div className="bg-brand-card border border-brand-border rounded-xl p-3 flex flex-wrap items-center justify-between gap-2">
        <div className="flex flex-wrap items-center gap-2.5">
          <Clapperboard className="w-4 h-4 text-brand-accent" />
          <span className="text-sm font-extrabold text-brand-text">{t("director.step3.heading")}</span>
          <span className="px-2 py-0.5 rounded-full bg-brand-black border border-brand-border text-[11px] font-mono text-brand-muted">
            {t("director.step3.shotsLabel")} <strong className="text-brand-text">{totalShots}</strong> · {t("director.step3.shotDoneLabel")}{" "}
            <strong className="text-brand-accent">
              {renderedShots}/{totalShots}
            </strong>{" "}
            · {t("director.step3.durApprox", { s: totalDurationSec })}
          </span>
        </div>

        <div className="flex flex-wrap items-center gap-2">
          <button
            type="button"
            disabled={disabled || isBreakingShots}
            onClick={() => {
              if (totalShots > 0 && !confirmRegenerate) {
                setConfirmRegenerate(true);
                return;
              }
              setConfirmRegenerate(false);
              void onRegenerateStoryboard();
            }}
            className={`inline-flex items-center gap-1.5 px-3 py-1.5 rounded-lg border text-xs font-bold cursor-pointer disabled:opacity-50 transition-colors ${
              confirmRegenerate
                ? "bg-amber-500/20 hover:bg-amber-500/30 border-amber-500/60 text-amber-300"
                : "bg-brand-input hover:bg-brand-border border-brand-border text-brand-text"
            }`}
          >
            {isBreakingShots ? (
              <RefreshCw className="w-3.5 h-3.5 animate-spin text-brand-accent" />
            ) : (
              <Sparkles className="w-3.5 h-3.5 text-brand-accent" />
            )}
            {confirmRegenerate ? t("director.step3.confirmRegen") : t("director.step3.regenBtn")}
          </button>

          <button
            type="button"
            disabled={disabled}
            onClick={addScene}
            className="inline-flex items-center gap-1.5 px-3 py-1.5 rounded-lg bg-brand-input hover:bg-brand-border border border-brand-border text-xs font-bold text-brand-text cursor-pointer"
          >
            <Plus className="w-3.5 h-3.5 text-brand-accent" />
            {t("director.step3.addShotBtn")}
          </button>

          {project.keyframe_first_mode && onGenerateAllKeyframes && (
            <button
              type="button"
              disabled={disabled || isRenderingAll || isGeneratingAllKeyframes || totalShots === 0}
              onClick={() => void onGenerateAllKeyframes()}
              className="inline-flex items-center gap-1.5 px-3 py-1.5 rounded-lg bg-brand-input hover:bg-brand-border disabled:opacity-50 border border-brand-accent/50 text-brand-accent text-xs font-extrabold cursor-pointer"
            >
              {isGeneratingAllKeyframes ? (
                <>
                  <RefreshCw className="w-3.5 h-3.5 animate-spin" />
                  <span>{t("director.step3.keyframesBusy")}</span>
                </>
              ) : (
                <>
                  <Sparkles className="w-3.5 h-3.5" />
                  <span>{t("director.step3.keyframesBtn")}</span>
                </>
              )}
            </button>
          )}

          {!project.draft_mode &&
            project.resolution_tier === "fast" &&
            !project.use_latent_upscale && (
              <button
                type="button"
                disabled={disabled || isRenderingAll}
                onClick={() =>
                  onUpdateProject({
                    resolution_tier: "standard",
                    use_latent_upscale: true,
                    upscale_mode: project.upscale_mode || "latent_2x",
                  })
                }
                title={t("director.settings.finalFastWarn")}
                className="inline-flex items-center gap-1 px-2.5 py-1.5 rounded-lg bg-amber-500/15 hover:bg-amber-500/25 border border-amber-500/50 text-amber-300 text-[11px] font-bold cursor-pointer disabled:opacity-50"
              >
                <span>{t("director.step3.finalFastBadge")}</span>
              </button>
            )}

          <button
            type="button"
            disabled={disabled || isRenderingAll || isGeneratingAllKeyframes || totalShots === 0}
            onClick={onRenderAll}
            className="inline-flex items-center gap-1.5 px-4 py-1.5 rounded-lg bg-brand-accent hover:bg-brand-accent-hover disabled:opacity-50 text-on-accent text-xs font-extrabold cursor-pointer"
          >
            {isRenderingAll ? (
              <>
                <RefreshCw className="w-3.5 h-3.5 animate-spin" />
                <span>{t("director.step3.shootBusy")}</span>
              </>
            ) : (
              <>
                <Play className="w-3.5 h-3.5" />
                <span>{t("director.step3.shootAllBtn")}</span>
              </>
            )}
          </button>

          <button
            type="button"
            onClick={onNextStep}
            className="inline-flex items-center gap-1.5 px-3 py-1.5 rounded-lg bg-brand-input hover:bg-brand-border border border-brand-border text-xs font-bold text-brand-text cursor-pointer"
          >
            <span>{t("director.step3.editBtn")}</span>
            <ArrowRight className="w-3.5 h-3.5 text-brand-accent" />
          </button>
        </div>
      </div>

      {/* Live progress */}
      {renderProgress && (
        <div className="bg-brand-card border border-brand-accent/40 rounded-xl p-3 space-y-1.5">
          <div className="flex items-center justify-between gap-2 text-xs">
            <span className="font-bold text-brand-accent flex items-center gap-1.5 min-w-0 truncate">
              <RefreshCw className="w-3.5 h-3.5 animate-spin shrink-0" />
              {renderProgress.status_text ||
                (renderProgress.phase
                  ? t("director.step3.scenePhase", { cur: Math.max(1, renderProgress.scene_index), total: renderProgress.total_scenes, phase: renderProgress.phase })
                  : t("director.step3.sceneOfTotal", { cur: Math.max(1, renderProgress.scene_index), total: renderProgress.total_scenes }))}
            </span>
            <div className="flex items-center gap-2 shrink-0">
              <span className="font-mono font-bold text-brand-text">
                {Math.round(renderProgress.percent || 0)}%
              </span>
              {onCancelRender && (
                <button
                  type="button"
                  onClick={onCancelRender}
                  className="px-2.5 py-0.5 rounded-md bg-rose-500/20 hover:bg-rose-500/30 border border-rose-500/40 text-rose-300 text-[10px] font-bold cursor-pointer transition-colors"
                >
                  {t("director.step3.stopBtn")}
                </button>
              )}
            </div>
          </div>
          <div className="w-full h-2 rounded-full bg-brand-black border border-brand-border overflow-hidden">
            <div
              className="h-2 rounded-full bg-brand-accent transition-all duration-300"
              style={{ width: `${Math.min(100, Math.max(0, renderProgress.percent || 0))}%` }}
            />
          </div>
        </div>
      )}

      {/* Music timeline in music_clip mode */}
      {project.project_mode === "music_clip" && project.music_analysis && (
        <AudioTimelineBar
          analysis={project.music_analysis}
          scenes={project.scenes}
          activeSceneId={selectedScene?.id}
          onSelectScene={(id) => setSelectedSceneId(id)}
          onResizeShotBoundary={handleResizeShotBoundary}
          onAlignOverlaps={handleAlignAllOverlaps}
          compact
        />
      )}

      {/* Two-column body: shot list + preview */}
      <div className="grid grid-cols-1 lg:grid-cols-12 gap-4 items-start">
        <div className="lg:col-span-7 space-y-3">
          {project.scenes.map((scene, idx) => {
            const nextScene = project.scenes[idx + 1];
            const hasAudioOverlap =
              (project.project_mode || "mini_film") === "music_clip" &&
              scene.audio_end_sec != null &&
              nextScene?.audio_start_sec != null &&
              scene.audio_end_sec > nextScene.audio_start_sec + 0.05;
            return (
              <ShotCardCompact
                key={scene.id}
                scene={scene}
                index={idx}
                total={totalShots}
                projectMode={project.project_mode || "mini_film"}
                globalAudioPath={project.global_audio_path}
                bibleAssets={project.bible_assets || []}
                isActive={selectedScene?.id === scene.id}
                hasAudioOverlap={hasAudioOverlap}
                isRenderingThis={renderingSceneId === scene.id}
                activeCardProgress={
                  renderingSceneId === scene.id || generatingKeyframeSceneId === scene.id
                    ? activeCardProgress
                    : null
                }
                keyframeFirstMode={Boolean(project.keyframe_first_mode)}
                isGeneratingKeyframe={generatingKeyframeSceneId === scene.id}
                disabled={disabled || isRenderingAll || isGeneratingAllKeyframes}
                onSelect={() => setSelectedSceneId(scene.id)}
                onUpdate={(patch) => updateScene(scene.id, patch)}
                onChangeDuration={(d) => handleChangeSceneDuration(scene.id, d)}
                onAlignOverlaps={handleAlignAllOverlaps}
                onRender={() => onRenderScene(scene.id)}
                onGenerateKeyframe={
                  onGenerateSceneKeyframe
                    ? () => void onGenerateSceneKeyframe(scene.id)
                    : undefined
                }
                onUploadKeyframeFromDisk={
                  onUploadSceneKeyframeFromDisk
                    ? () => onUploadSceneKeyframeFromDisk(scene.id)
                    : undefined
                }
                onPickKeyframeFromGallery={
                  onPickSceneKeyframeFromGallery
                    ? () => onPickSceneKeyframeFromGallery(scene.id)
                    : undefined
                }
                onClearKeyframe={
                  onClearSceneKeyframe
                    ? () => onClearSceneKeyframe(scene.id)
                    : undefined
                }
                onMoveUp={() => moveScene(idx, -1)}
                onMoveDown={() => moveScene(idx, 1)}
                onDelete={() => deleteScene(scene.id)}
                onOpenLoraPicker={() => onOpenSceneLoraPicker?.(scene.id)}
              />
            );
          })}
        </div>

        {/* Sticky preview player */}
        <div className="lg:col-span-5 lg:sticky lg:top-0 bg-brand-card border border-brand-border rounded-xl p-4 space-y-3">
          <div className="flex items-center justify-between">
            <h4 className="text-xs font-extrabold text-brand-text truncate">
              {selectedScene ? t("director.step3.previewTitle", { title: selectedScene.title }) : t("director.step3.previewEmpty")}
            </h4>
            {selectedScene && (
              <span className="text-[10px] font-mono text-brand-muted">
                {t("director.step3.secShort", { s: selectedScene.duration_sec })}
              </span>
            )}
          </div>

          <div className="aspect-video w-full rounded-lg bg-brand-black border border-brand-border overflow-hidden flex items-center justify-center relative">
            {activeTake?.video_path ? (
              <video
                key={activeTake.video_path}
                src={convertFileSrc(activeTake.video_path)}
                controls
                className="w-full h-full object-contain"
              />
            ) : selectedScene?.keyframe_path ? (
              <>
                <img
                  src={convertFileSrc(selectedScene.keyframe_path)}
                  alt={t("director.step3.keyframeAlt", { title: selectedScene.title })}
                  className="w-full h-full object-contain"
                />
                <span className="absolute top-2 left-2 px-2 py-0.5 rounded bg-black/75 border border-brand-accent/50 text-[10px] font-bold text-brand-accent">
                  {t("director.step3.keyframeBadge")}
                </span>
              </>
            ) : (
              <div className="text-center text-xs text-brand-muted px-4">
                {t("director.step3.previewHint")}
              </div>
            )}
          </div>

          {selectedScene?.lyrics_line && (
            <div className="text-[11px] bg-brand-black/50 border border-brand-border rounded-lg px-3 py-2 text-brand-text">
              <span className="font-bold text-brand-accent mr-1">{t("director.step3.lyricLabel")}</span>
              {selectedScene.lyrics_line}
            </div>
          )}

          {selectedScene && activeTake?.video_path && (
            <div className="pt-2 border-t border-brand-border/60 space-y-2">
              <div className="text-[11px] font-bold text-brand-muted">
                {t("director.step3.fixHeader")}
              </div>
              <div className="flex flex-wrap gap-1.5">
                {(
                  [
                    { id: "dead_eyes", label: t("director.step3.fixDeadEyes") },
                    { id: "overacting", label: t("director.step3.fixOveracting") },
                    { id: "unwanted_subtitles_music", label: t("director.step3.fixSubtitles") },
                  ] as Array<{ id: ShotFixKind; label: string }>
                ).map((fix) => (
                  <button
                    key={fix.id}
                    type="button"
                    disabled={disabled || isRenderingAll || renderingSceneId === selectedScene.id}
                    onClick={() => onApplyShotFixAndRerender(selectedScene.id, fix.id)}
                    className="px-2.5 py-1 rounded-lg bg-brand-input hover:bg-brand-border border border-brand-border hover:border-brand-accent/50 text-[10px] font-bold text-brand-text transition-all cursor-pointer disabled:opacity-50"
                  >
                    {fix.label}
                  </button>
                ))}
              </div>
            </div>
          )}
        </div>
      </div>
    </div>
  );
};
