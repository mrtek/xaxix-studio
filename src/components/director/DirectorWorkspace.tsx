import React, { useState, useEffect, useCallback, useRef } from "react";
import { RefreshCw, AlertCircle, X } from "lucide-react";
import {
  BibleAssetKind,
  DirectorAspectRatio,
  DirectorBibleAsset,
  DirectorModuleStatus,
  DirectorProject,
  DirectorRenderProgressPayload,
  DirectorStep,
  ProjectMode,
  ShotFixKind,
} from "../../types/director";
import { LogType } from "../../types/installer";
import { LoraRegistryItem } from "../../types/lora";
import { WatermarkConfig, isWatermarkConfigured } from "../../types/watermark";
import { LoraSlot } from "../../types/generation";
import { LoraItem } from "../../types/prompt";
import {
  checkDirectorModuleStatus,
  listDirectorProjects,
  getDirectorProject,
  createDirectorProjectV2,
  saveDirectorProject,
  analyzeDirectorSong,
  saveDirectorDroppedAudio,
  directorGenerateScriptAndBible,
  directorAuditAndImproveScript,
  directorApplyShotFix,
  directorBreakIntoShots,
  generateDirectorBibleAssetImage,
  rebuildDirectorBibleAssetPromptEn,
  directorGenerateSceneKeyframe,
  directorGenerateAllKeyframes,
  renderDirectorScene,
  renderDirectorProject,
  assembleDirectorVideo,
  exportDirectorSubtitlesSrt,
  directorUpscaleSceneTake,
  onDirectorRenderProgress,
  onGenerationProgress,
  onAiAgentProgress,
  AiAgentProgressPayload,
  interruptGeneration,
  appendClientLog,
  isTauri,
  pickAudioFile,
  pickImageFile,
} from "../../utils/tauri";
import { DirectorModuleBanner } from "./DirectorModuleBanner";
import { DirectorStepperHeader } from "./DirectorStepperHeader";
import { ProjectModeOnboarding } from "./ProjectModeOnboarding";
import { ProjectModal } from "./ProjectModal";
import { DirectorSettingsPanel } from "./DirectorSettingsPanel";
import { AssetPickerModal } from "../modals/AssetPickerModal";
import { useI18n } from "../../i18n";
import { LoraPickerModal } from "../LoraPickerModal";
import { Step1IdeaAndSong } from "./steps/Step1IdeaAndSong";
import { Step2ProjectBible } from "./steps/Step2ProjectBible";
import { Step3StoryboardAndShoot } from "./steps/Step3StoryboardAndShoot";
import { Step4AssemblyEdit } from "./steps/Step4AssemblyEdit";

function formatTauriError(e: unknown, fallback: string): string {
  if (typeof e === "string" && e.trim()) return e;
  if (e && typeof e === "object" && "message" in e && typeof (e as any).message === "string") {
    return (e as any).message;
  }
  return fallback;
}

export interface DirectorWorkspaceProps {
  workspacePath: string;
  onAddLog?: (msg: string, level?: LogType) => void;
  globalBusy?: boolean;
  onBusyChange?: (busy: boolean) => void;
  onStatusChange?: (status: string | null) => void;
  registryLoras?: LoraRegistryItem[];
  isCodecOpsdInstalled?: boolean;
  isVideoVaeInt8Installed?: boolean;
  isSingularityV2Installed?: boolean;
  is10ErosInstalled?: boolean;
  isV3VideoTier?: boolean;
  isSeedvr2Installed?: boolean;
  supportsRtxVsr?: boolean;
  isRtxVsrInstalled?: boolean;
  isQwen21Installed?: boolean;
  watermarkConfig?: WatermarkConfig;
  onToggleWatermark?: (next: boolean) => void;
  onOpenWatermarkSettings?: () => void;
}

export const DirectorWorkspace: React.FC<DirectorWorkspaceProps> = ({
  workspacePath,
  onAddLog,
  globalBusy = false,
  onBusyChange,
  onStatusChange,
  registryLoras = [],
  isCodecOpsdInstalled = false,
  isVideoVaeInt8Installed = false,
  isSingularityV2Installed = false,
  is10ErosInstalled = false,
  isV3VideoTier = false,
  isSeedvr2Installed = false,
  supportsRtxVsr = false,
  isRtxVsrInstalled = false,
  isQwen21Installed = false,
  watermarkConfig,
  onToggleWatermark,
  onOpenWatermarkSettings,
}) => {
  const { t } = useI18n();
  const [moduleStatus, setModuleStatus] = useState<DirectorModuleStatus | null>(null);
  const [project, setProject] = useState<DirectorProject | null>(null);
  const [activeStep, setActiveStep] = useState<DirectorStep>(1);
  const [isLoadingProject, setIsLoadingProject] = useState(false);
  const [projectError, setProjectError] = useState<string | null>(null);
  const [showNewProjectView, setShowNewProjectView] = useState(false);
  const [newProjectInitialMode, setNewProjectInitialMode] = useState<ProjectMode>("mini_film");
  const [pendingSwitchMode, setPendingSwitchMode] = useState<ProjectMode | null>(null);

  // Operation flags
  const [isCreatingProject, setIsCreatingProject] = useState(false);
  const [isAnalyzingSong, setIsAnalyzingSong] = useState(false);
  const [songLanguage, setSongLanguage] = useState<string>("ru");
  const [isGeneratingScript, setIsGeneratingScript] = useState(false);
  const [isAuditingScript, setIsAuditingScript] = useState(false);
  const [auditSummaryRu, setAuditSummaryRu] = useState<string | null>(null);
  const [generatingAssetId, setGeneratingAssetId] = useState<string | null>(null);
  const [rebuildingAssetId, setRebuildingAssetId] = useState<string | null>(null);
  const [isGeneratingAllAssets, setIsGeneratingAllAssets] = useState(false);
  const [assetBatchProgress, setAssetBatchProgress] = useState<{
    current: number;
    total: number;
  } | null>(null);
  const cancelAssetBatchRef = useRef(false);
  const projectRef = useRef<DirectorProject | null>(null);
  projectRef.current = project;
  const setProjectSynced = useCallback(
    (next: DirectorProject | null | ((prev: DirectorProject | null) => DirectorProject | null)) => {
      if (typeof next === "function") {
        const resolved = next(projectRef.current);
        projectRef.current = resolved;
        setProject(resolved);
      } else {
        projectRef.current = next;
        setProject(next);
      }
    },
    []
  );
  const [isBreakingShots, setIsBreakingShots] = useState(false);
  const [renderingSceneId, setRenderingSceneId] = useState<string | null>(null);
  const [isRenderingAll, setIsRenderingAll] = useState(false);
  const [generatingKeyframeSceneId, setGeneratingKeyframeSceneId] = useState<string | null>(null);
  const [isGeneratingAllKeyframes, setIsGeneratingAllKeyframes] = useState(false);
  const [isAssembling, setIsAssembling] = useState(false);
  const [renderProgress, setRenderProgress] = useState<DirectorRenderProgressPayload | null>(null);
  const [comfyLive, setComfyLive] = useState<{
    percent: number;
    step: number;
    maxSteps: number;
    stage: string;
    preview?: string | null;
  } | null>(null);
  const [agentLive, setAgentLive] = useState<AiAgentProgressPayload | null>(null);
  const [taskStartedAtMs, setTaskStartedAtMs] = useState<number | null>(null);
  const [elapsedSec, setElapsedSec] = useState(0);
  const [isProjectModalOpen, setIsProjectModalOpen] = useState(false);
  const [isSettingsCollapsed, setIsSettingsCollapsed] = useState<boolean>(() => {
    try {
      return localStorage.getItem("xaxix_director_settings_collapsed") === "1";
    } catch {
      return false;
    }
  });

  useEffect(() => {
    try {
      localStorage.setItem("xaxix_director_settings_collapsed", isSettingsCollapsed ? "1" : "0");
    } catch {
      // ignore storage errors
    }
  }, [isSettingsCollapsed]);
  const [galleryPickerTarget, setGalleryPickerTarget] = useState<
    | null
    | { mode: "asset"; assetId: string }
    | { mode: "new_precast"; kind: BibleAssetKind }
    | { mode: "scene_keyframe"; sceneId: string }
  >(null);
  const [loraPickerTarget, setLoraPickerTarget] = useState<
    null | { kind: "global" } | { kind: "scene"; sceneId: string }
  >(null);

  const isLocalComfyBusy = Boolean(
    renderingSceneId ||
      isRenderingAll ||
      generatingKeyframeSceneId ||
      isGeneratingAllKeyframes ||
      generatingAssetId ||
      isGeneratingAllAssets ||
      isAssembling
  );
  const isLocalAiBusy = Boolean(
    isAnalyzingSong || isGeneratingScript || isAuditingScript || isBreakingShots || rebuildingAssetId
  );
  const isLocalBusy = Boolean(isLocalComfyBusy || isLocalAiBusy);

  const isOtherBusy = Boolean(globalBusy && !isLocalBusy);

  useEffect(() => {
    onBusyChange?.(isLocalBusy);
  }, [isLocalBusy, onBusyChange]);

  useEffect(() => {
    if (!isLocalBusy) {
      setTaskStartedAtMs(null);
      setElapsedSec(0);
      setComfyLive(null);
      return;
    }
    setTaskStartedAtMs((prev) => prev ?? Date.now());
  }, [isLocalBusy]);

  useEffect(() => {
    if (!taskStartedAtMs) return;
    const tick = () => {
      setElapsedSec(Math.max(0, Math.floor((Date.now() - taskStartedAtMs) / 1000)));
    };
    tick();
    const id = window.setInterval(tick, 1000);
    return () => window.clearInterval(id);
  }, [taskStartedAtMs]);

  useEffect(() => {
    let cancelled = false;
    let unComfy: (() => void) | undefined;
    let unAgent: (() => void) | undefined;
    onGenerationProgress((p) => {
      if (cancelled) return;
      const pct = Number.isFinite(p.percent) ? p.percent : (p.total_steps > 0 ? (p.step / p.total_steps) * 100 : 0);
      setComfyLive((prev) => ({
        percent: Math.min(100, Math.max(0, pct)),
        step: p.step || 0,
        maxSteps: p.total_steps || 0,
        stage: p.phase || "",
        preview: p.preview || prev?.preview || null,
      }));
    })
      .then((fn) => {
        if (cancelled) fn();
        else unComfy = fn;
      })
      .catch(() => {});

    onAiAgentProgress((p) => {
      if (cancelled) return;
      setAgentLive(p.active ? p : null);
    })
      .then((fn) => {
        if (cancelled) fn();
        else unAgent = fn;
      })
      .catch(() => {});

    return () => {
      cancelled = true;
      unComfy?.();
      unAgent?.();
    };
  }, []);

  const formatMmSs = (sec: number) => {
    const s = Math.max(0, Math.floor(sec));
    return `${Math.floor(s / 60)}:${(s % 60).toString().padStart(2, "0")}`;
  };

  const activeCardProgress = isLocalComfyBusy
    ? {
        percent: comfyLive?.percent ?? renderProgress?.percent ?? 0,
        step: comfyLive?.step ?? renderProgress?.step ?? 0,
        maxSteps: comfyLive?.maxSteps ?? renderProgress?.total_steps ?? 0,
        stage: comfyLive?.stage || renderProgress?.phase || t("director.workspace.cardLoading"),
        elapsedSec,
        preview: renderProgress?.preview ?? comfyLive?.preview ?? null,
      }
    : null;

  useEffect(() => {
    if (!onStatusChange) return;
    if (!isLocalBusy) {
      onStatusChange(null);
      return;
    }
    const mmss = formatMmSs(agentLive?.elapsed_ms ? Math.floor(agentLive.elapsed_ms / 1000) : elapsedSec);
    if (isLocalComfyBusy) {
      const assetName = generatingAssetId
        ? project?.bible_assets?.find((a) => a.id === generatingAssetId)?.name
        : undefined;
      const sceneIdx = renderingSceneId || generatingKeyframeSceneId
        ? (project?.scenes || []).findIndex((s) => s.id === (renderingSceneId || generatingKeyframeSceneId))
        : -1;
      const target = assetName || (sceneIdx >= 0 ? `#${sceneIdx + 1}` : t("director.workspace.cardLoading"));
      if (activeCardProgress && activeCardProgress.maxSteps > 0) {
        onStatusChange(
          t("director.workspace.statusComfy", {
            target,
            pct: Math.round(activeCardProgress.percent),
            step: activeCardProgress.step,
            total: activeCardProgress.maxSteps,
            elapsed: mmss,
          })
        );
      } else {
        onStatusChange(
          t("director.workspace.statusComfyPrep", {
            target,
            stage: activeCardProgress?.stage || t("director.workspace.cardLoading"),
            elapsed: mmss,
          })
        );
      }
      return;
    }
    const stage =
      agentLive?.stage ||
      (isGeneratingScript
        ? t("director.workspace.agentStepBible")
        : isBreakingShots
        ? t("director.workspace.agentStepStoryboard")
        : t("director.workspace.agentWorking"));
    if (agentLive && agentLive.tokens > 0) {
      onStatusChange(
        t("director.workspace.statusAgent", {
          stage,
          tokens: agentLive.tokens,
          tps: agentLive.tokens_per_sec.toFixed(1),
          elapsed: mmss,
        })
      );
    } else {
      onStatusChange(
        t("director.workspace.statusAgentPrep", {
          stage,
          elapsed: mmss,
        })
      );
    }
  }, [
    onStatusChange,
    isLocalBusy,
    isLocalComfyBusy,
    agentLive,
    elapsedSec,
    activeCardProgress,
    generatingAssetId,
    renderingSceneId,
    generatingKeyframeSceneId,
    isGeneratingScript,
    isBreakingShots,
    project,
    t,
  ]);

  const saveTimeoutRef = useRef<ReturnType<typeof setTimeout> | null>(null);
  const saveChainRef = useRef<Promise<unknown>>(Promise.resolve());
  const flushSaveRef = useRef<(() => Promise<void>) | null>(null);
  const loadReqIdRef = useRef<number>(0);

  useEffect(() => {
    return () => {
      if (saveTimeoutRef.current) {
        clearTimeout(saveTimeoutRef.current);
        saveTimeoutRef.current = null;
        void flushSaveRef.current?.();
      }
    };
  }, []);

  const log = useCallback(
    (msg: string, level: LogType = "info") => {
      onAddLog?.(t("director.workspace.logPrefix", { msg }), level);
    },
    [onAddLog]
  );

  const checkStatus = useCallback(async () => {
    if (!workspacePath) return;
    try {
      const status = await checkDirectorModuleStatus(workspacePath);
      setModuleStatus(status);
    } catch (e: any) {
      log(t("director.workspace.errStatus", { err: String(e?.message || e) }), "warn");
    }
  }, [workspacePath, log]);

  const loadInitialProject = useCallback(async () => {
    if (!workspacePath) return;
    const reqId = ++loadReqIdRef.current;
    setIsLoadingProject(true);
    setProjectError(null);
    try {
      const projects = await listDirectorProjects(workspacePath);
      if (reqId !== loadReqIdRef.current) return;
      if (projects.length > 0) {
        const fullProj = await getDirectorProject(workspacePath, projects[0].id);
        if (reqId !== loadReqIdRef.current) return;
        setProjectSynced(fullProj);
      } else {
        setProjectSynced(null);
      }
    } catch (e: unknown) {
      if (reqId !== loadReqIdRef.current) return;
      setProjectError(formatTauriError(e, t("director.workspace.errLoadProjects")));
    } finally {
      if (reqId === loadReqIdRef.current) {
        setIsLoadingProject(false);
      }
    }
  }, [workspacePath, setProjectSynced]);

  useEffect(() => {
    checkStatus();
  }, [checkStatus]);

  useEffect(() => {
    if (projectRef.current) return;
    loadInitialProject();
  }, [workspacePath, loadInitialProject]);

  useEffect(() => {
    let cancelled = false;
    let unlisten: (() => void) | undefined;
    onDirectorRenderProgress((p) => {
      setRenderProgress((prev) => {
        if (!prev || prev.scene_id !== p.scene_id) {
          return { ...p, preview: p.preview ?? null };
        }
        return { ...p, preview: p.preview || prev.preview || null };
      });
    })
      .then((fn) => {
        if (cancelled) fn();
        else unlisten = fn;
      })
      .catch(() => {});

    let unlistenSceneDone: (() => void) | undefined;
    if (isTauri()) {
      import("@tauri-apps/api/event")
        .then(({ listen }) =>
          listen<{ project_id?: string; scene_id?: string }>(
            "director-scene-completed",
            (ev) => {
              const pid = ev.payload?.project_id;
              if (!pid) return;
              if (projectRef.current?.id === pid) {
                void getDirectorProject(workspacePath, pid)
                  .then((fresh) => {
                    if (!cancelled && projectRef.current?.id === pid) {
                      if (saveTimeoutRef.current) {
                        clearTimeout(saveTimeoutRef.current);
                        saveTimeoutRef.current = null;
                      }
                      setProjectSynced(fresh);
                    }
                  })
                  .catch(() => {});
              }
            }
          )
        )
        .then((fn) => {
          if (cancelled) fn();
          else unlistenSceneDone = fn;
        })
        .catch(() => {});
    }

    return () => {
      cancelled = true;
      unlisten?.();
      unlistenSceneDone?.();
    };
  }, [workspacePath]);

  const flushSave = useCallback(
    (next?: DirectorProject): Promise<void> => {
      const snapshot = next ?? projectRef.current;
      if (!snapshot) return Promise.resolve();
      if (saveTimeoutRef.current) {
        clearTimeout(saveTimeoutRef.current);
        saveTimeoutRef.current = null;
      }
      const nextWrite = saveChainRef.current
        .catch(() => {})
        .then(() => saveDirectorProject(workspacePath, snapshot));
      saveChainRef.current = nextWrite;
      return nextWrite.then(() => undefined);
    },
    [workspacePath]
  );
  flushSaveRef.current = flushSave;

  const scheduleSave = useCallback(
    (next: DirectorProject) => {
      if (saveTimeoutRef.current) clearTimeout(saveTimeoutRef.current);
      saveTimeoutRef.current = setTimeout(() => {
        saveTimeoutRef.current = null;
        flushSave(next).catch((e) => {
          log(t("director.workspace.errAutosave", { err: String(e?.message || e) }), "warn");
        });
      }, 350);
    },
    [flushSave, log]
  );

  const handleUpdateProject = useCallback(
    (patch: Partial<DirectorProject>) => {
      const prev = projectRef.current;
      if (!prev) return;
      const next: DirectorProject = { ...prev, ...patch };
      setProjectSynced(next);
      scheduleSave(next);
    },
    [scheduleSave, setProjectSynced]
  );

  const applyModeSwitchInPlace = async (nextMode: ProjectMode) => {
    if (!project) return;
    const next: DirectorProject = {
      ...project,
      project_mode: nextMode,
      audio_mode: nextMode === "music_clip" ? "global_music_only" : "native_scene_audio",
      transition_sec: nextMode === "music_clip" ? 0.0 : 0.4,
    };
    setProjectSynced(next);
    setPendingSwitchMode(null);
    setActiveStep(1);
    try {
      await flushSave(next);
      log(
        nextMode === "music_clip"
          ? t("director.workspace.switchedToMusic")
          : t("director.workspace.switchedToFilm"),
        "info"
      );
    } catch (e: unknown) {
      setProjectError(formatTauriError(e, t("director.workspace.errSwitchMode")));
    }
  };

  const handleSwitchMode = (nextMode: ProjectMode) => {
    if (!project) return;
    const currentMode: ProjectMode = project.project_mode || "mini_film";
    if (currentMode === nextMode) return;
    const hasTakes = project.scenes.some((s) => s.takes.length > 0);
    if (hasTakes) {
      setPendingSwitchMode(nextMode);
    } else {
      void applyModeSwitchInPlace(nextMode);
    }
  };

  const handleCreateProjectOnboarding = async (
    title: string,
    aspectRatio: DirectorAspectRatio,
    mode: ProjectMode
  ) => {
    setIsCreatingProject(true);
    setProjectError(null);
    try {
      const created = await createDirectorProjectV2(workspacePath, title, aspectRatio, mode, false);
      setProjectSynced(created);
      setShowNewProjectView(false);
      setPendingSwitchMode(null);
      setActiveStep(1);
      log(t("director.workspace.createdProject", { title: created.title }), "info");
    } catch (e: unknown) {
      setProjectError(formatTauriError(e, t("director.workspace.errCreateProject")));
    } finally {
      setIsCreatingProject(false);
    }
  };

  const handleSelectProject = async (projectId: string) => {
    setProjectError(null);
    try {
      const loaded = await getDirectorProject(workspacePath, projectId);
      setProjectSynced(loaded);
      setShowNewProjectView(false);
      setPendingSwitchMode(null);
      setActiveStep(1);
    } catch (e: unknown) {
      setProjectError(formatTauriError(e, t("director.workspace.errOpenProject")));
    }
  };

  const handleAnalyzeSong = async (
    audioPath: string,
    langOverride?: string,
    lyricsHint?: string
  ) => {
    if (!project) return;
    setIsAnalyzingSong(true);
    setProjectError(null);
    const lang = langOverride ?? songLanguage;
    try {
      const analysis = await analyzeDirectorSong(
        workspacePath,
        project.id,
        audioPath,
        lang,
        lyricsHint
      );
      setProjectSynced((prev) => {
        if (!prev) return prev;
        let nextStart = prev.clip_start_sec;
        let nextEnd = prev.clip_end_sec;
        if (analysis.duration_sec > 45 && nextStart == null && nextEnd == null) {
          const firstVocal = analysis.transcript.segments[0]?.start_sec ?? 0;
          const s = Math.max(0, firstVocal - 0.5);
          const e = Math.min(analysis.duration_sec, s + 28);
          nextStart = Number(s.toFixed(1));
          nextEnd = Number(e.toFixed(1));
        }
        const lrcFormatted =
          analysis.transcript.segments.length > 0
            ? analysis.transcript.segments
                .map((seg) => {
                  const t = Math.max(0, seg.start_sec);
                  const mins = Math.floor(t / 60);
                  const secs = t - mins * 60;
                  return `[${String(mins).padStart(2, "0")}:${secs < 10 ? "0" : ""}${secs.toFixed(2)}] ${seg.text.trim()}`;
                })
                .join("\n")
            : analysis.transcript.full_text;
        return {
          ...prev,
          global_audio_path: audioPath,
          clip_start_sec: nextStart,
          clip_end_sec: nextEnd,
          music_analysis: {
            ...analysis,
            transcript: {
              ...analysis.transcript,
              full_text: lrcFormatted,
            },
          },
        };
      });
      log(
        lyricsHint?.trim()
          ? t("director.workspace.lyricsSynced", { count: analysis.transcript.segments.length })
          : t("director.workspace.songAnalyzed", { bpm: Math.round(analysis.bpm) }),
        "info"
      );
    } catch (e: unknown) {
      setProjectError(formatTauriError(e, t("director.workspace.errAnalyzeSong")));
    } finally {
      setIsAnalyzingSong(false);
    }
  };

  const handleDropAudioFile = async (file: File) => {
    if (!project) return;
    setProjectError(null);
    try {
      const bytes = new Uint8Array(await file.arrayBuffer());
      const savedPath = await saveDirectorDroppedAudio(
        workspacePath,
        project.id,
        file.name,
        bytes
      );
      const next = { ...project, global_audio_path: savedPath };
      setProjectSynced(next);
      await flushSave(next);
      log(t("director.workspace.audioLoaded", { name: file.name }), "info");
      if (project.project_mode === "music_clip") {
        await handleAnalyzeSong(savedPath);
      }
    } catch (e: unknown) {
      setProjectError(formatTauriError(e, t("director.workspace.errDropAudio")));
    }
  };

  const handleUpdateLyricsText = (text: string) => {
    const prev = projectRef.current;
    if (!prev || !prev.music_analysis) return;
    let nextSegments = prev.music_analysis.transcript.segments;
    // Auto-parse LRC timestamps inline when user edits `[mm:ss.xx] line` text
    if (/\[\d{1,2}:\d{2}/.test(text)) {
      const parsed: Array<{ start_sec: number; text: string }> = [];
      for (const raw of text.split(/\r?\n/)) {
        const m = raw.trim().match(/^\[(\d{1,2}):(\d{2}(?:\.\d{1,3})?)\]\s*(.+)$/);
        if (!m) continue;
        const t = parseInt(m[1], 10) * 60 + parseFloat(m[2]);
        const line = m[3].trim();
        if (Number.isFinite(t) && line) {
          parsed.push({ start_sec: Number(t.toFixed(2)), text: line });
        }
      }
      if (parsed.length > 0) {
        parsed.sort((a, b) => a.start_sec - b.start_sec);
        const totalDur = prev.music_analysis.duration_sec || 0;
        nextSegments = parsed.map((p, idx) => {
          const nextStart = parsed[idx + 1]?.start_sec ?? (totalDur > p.start_sec ? totalDur : p.start_sec + 5);
          const end = Math.max(p.start_sec + 0.5, Math.min(nextStart, p.start_sec + 8));
          return {
            start_sec: p.start_sec,
            end_sec: Number(end.toFixed(2)),
            text: p.text,
          };
        });
      }
    }
    const next: DirectorProject = {
      ...prev,
      music_analysis: {
        ...prev.music_analysis,
        transcript: {
          ...prev.music_analysis.transcript,
          segments: nextSegments,
          full_text: text,
        },
      },
    };
    setProjectSynced(next);
    scheduleSave(next);
  };

  const handlePickAudio = async () => {
    if (!project) return;
    try {
      const path = await pickAudioFile();
      if (!path) return;
      const next = { ...project, global_audio_path: path };
      setProjectSynced(next);
      await flushSave(next);
      log(t("director.workspace.audioPicked", { path }), "info");
      // Auto-analyze immediately in music_clip mode to remove extra click
      if (project.project_mode === "music_clip") {
        await handleAnalyzeSong(path);
      }
    } catch (e: unknown) {
      setProjectError(formatTauriError(e, t("director.workspace.errPickAudio")));
    }
  };

  const handleGenerateScriptAndBible = async (
    idea: string,
    style: string,
    directorTone: string
  ) => {
    if (!project) return;
    setIsGeneratingScript(true);
    setProjectError(null);
    setAuditSummaryRu(null);
    try {
      await flushSave({
        ...project,
        story_idea: idea,
        visual_style: style,
        director_tone: directorTone,
      });
      const res = await directorGenerateScriptAndBible(
        workspacePath,
        project.id,
        idea,
        style,
        directorTone
      );
      setProjectSynced((prev) =>
        prev
          ? {
              ...prev,
              story_idea: idea,
              visual_style: style,
              director_tone: directorTone,
              script_ru: res.script_ru,
              bible_assets: res.bible_assets,
              title: prev.title?.trim() ? prev.title : res.title,
            }
          : prev
      );
      log(
        res.used_fallback
          ? t("director.workspace.scriptTemplateCreated")
          : t("director.workspace.scriptCreated"),
        "info"
      );
    } catch (e: unknown) {
      setProjectError(formatTauriError(e, t("director.workspace.errGenerateScript")));
    } finally {
      setIsGeneratingScript(false);
    }
  };

  const handleAuditScript = async () => {
    if (!project) return;
    setIsAuditingScript(true);
    setProjectError(null);
    try {
      await flushSave(project);
      const res = await directorAuditAndImproveScript(workspacePath, project.id);
      if (!res.used_fallback && res.script_ru.trim()) {
        setProjectSynced((prev) => (prev ? { ...prev, script_ru: res.script_ru } : prev));
      }
      setAuditSummaryRu(res.summary_ru);
      log(res.summary_ru, "info");
    } catch (e: unknown) {
      setProjectError(formatTauriError(e, t("director.workspace.errAuditScript")));
    } finally {
      setIsAuditingScript(false);
    }
  };

  const handleApplyShotFixAndRerender = async (sceneId: string, fixKind: ShotFixKind) => {
    const current = projectRef.current;
    if (!current) return;
    setProjectError(null);
    try {
      await flushSave(current);
      const updatedPrompt = await directorApplyShotFix(
        workspacePath,
        current.id,
        sceneId,
        fixKind
      );
      const latest = projectRef.current;
      if (latest && latest.id === current.id) {
        setProjectSynced({
          ...latest,
          scenes: latest.scenes.map((s) =>
            s.id === sceneId ? { ...s, prompt_en: updatedPrompt } : s
          ),
        });
      }
      await handleRenderScene(sceneId);
    } catch (e: unknown) {
      setProjectError(formatTauriError(e, t("director.workspace.errApplyShotFix")));
    }
  };

  const handleGenerateAssetImage = async (assetId: string, promptOverride?: string) => {
    const current = projectRef.current;
    if (!current) return;
    setGeneratingAssetId(assetId);
    setProjectError(null);
    try {
      await flushSave(current);
      await generateDirectorBibleAssetImage(
        workspacePath,
        current.id,
        assetId,
        promptOverride,
        current.bible_image_engine || undefined
      );
      const fresh = await getDirectorProject(workspacePath, current.id);
      if (projectRef.current?.id === current.id) {
        setProjectSynced(fresh);
      }
      log(t("director.workspace.assetImageGenerated"), "info");
    } catch (e: unknown) {
      setProjectError(formatTauriError(e, t("director.workspace.errAssetImage")));
    } finally {
      setGeneratingAssetId(null);
    }
  };

  const handleRebuildAssetPromptEn = async (assetId: string) => {
    const current = projectRef.current;
    if (!current) return;
    const asset = (current.bible_assets || []).find((a) => a.id === assetId);
    if (!asset) return;
    setRebuildingAssetId(assetId);
    setProjectError(null);
    try {
      await flushSave(current);
      const rebuilt = await rebuildDirectorBibleAssetPromptEn(
        workspacePath,
        current.id,
        assetId,
        asset.description_ru,
        current.bible_image_engine || undefined
      );
      if (projectRef.current?.id === current.id) {
        const nextAssets = (projectRef.current.bible_assets || []).map((a) =>
          a.id === assetId ? { ...a, description_en: rebuilt } : a
        );
        handleUpdateProject({ bible_assets: nextAssets });
      }
      log(t("director.workspace.promptEnRebuilt"), "info");
    } catch (e: unknown) {
      setProjectError(formatTauriError(e, t("director.workspace.errRebuildPromptEn")));
    } finally {
      setRebuildingAssetId(null);
    }
  };

  const handleGenerateSceneKeyframe = async (sceneId: string) => {
    const current = projectRef.current;
    if (!current) return;
    setGeneratingKeyframeSceneId(sceneId);
    setProjectError(null);
    try {
      await flushSave(current);
      await directorGenerateSceneKeyframe(workspacePath, current.id, sceneId);
      const fresh = await getDirectorProject(workspacePath, current.id);
      if (projectRef.current?.id === current.id) {
        setProjectSynced(fresh);
      }
      log(t("director.workspace.keyframeGenerated"), "info");
    } catch (e: unknown) {
      setProjectError(formatTauriError(e, t("director.workspace.errKeyframe")));
    } finally {
      setGeneratingKeyframeSceneId(null);
    }
  };

  const handleGenerateAllKeyframes = async () => {
    const current = projectRef.current;
    if (!current) return;
    setIsGeneratingAllKeyframes(true);
    setProjectError(null);
    try {
      await flushSave(current);
      await directorGenerateAllKeyframes(workspacePath, current.id);
      const fresh = await getDirectorProject(workspacePath, current.id);
      if (projectRef.current?.id === current.id) {
        setProjectSynced(fresh);
      }
      log(t("director.workspace.keyframesBatchGenerated"), "info");
    } catch (e: unknown) {
      setProjectError(formatTauriError(e, t("director.workspace.errKeyframesBatch")));
    } finally {
      setIsGeneratingAllKeyframes(false);
    }
  };

  const handleCancelAssetBatch = useCallback(() => {
    cancelAssetBatchRef.current = true;
  }, []);

  const handleGenerateAllAssetImages = async () => {
    const current = projectRef.current;
    if (!current) return;
    const missing = (current.bible_assets || []).filter((a) => !a.image_paths?.[0]);
    if (missing.length === 0) return;
    cancelAssetBatchRef.current = false;
    setIsGeneratingAllAssets(true);
    setAssetBatchProgress({ current: 1, total: missing.length });
    setProjectError(null);
    let stopped = false;
    try {
      for (let i = 0; i < missing.length; i++) {
        if (cancelAssetBatchRef.current) {
          stopped = true;
          break;
        }
        const asset = missing[i];
        setAssetBatchProgress({ current: i + 1, total: missing.length });
        await handleGenerateAssetImage(
          asset.id,
          asset.description_en || undefined
        );
      }
      log(
        stopped
          ? t("director.workspace.assetsBatchStopped")
          : t("director.workspace.assetsBatchDone", { count: missing.length }),
        "info"
      );
    } finally {
      setIsGeneratingAllAssets(false);
      setAssetBatchProgress(null);
    }
  };

  const createPrecastAssetWithImage = useCallback(
    async (kind: BibleAssetKind, imagePath: string) => {
      if (!project || !imagePath) return;
      const existing = project.bible_assets || [];
      const prefix =
        kind === "character" ? "char" : kind === "location" ? "loc" : "prop";
      let n = 1;
      while (
        existing.some(
          (a) =>
            a.id.toLowerCase() === `${prefix}_${n}` ||
            a.handle.trim().toLowerCase() === `@${prefix}_${n}`
        )
      ) {
        n += 1;
      }
      const name =
        kind === "character"
          ? t("director.step1.defaultCharName", { n })
          : kind === "location"
          ? t("director.step1.defaultLocName", { n })
          : t("director.step1.defaultPropName", { n });
      const newAsset: DirectorBibleAsset = {
        id: `${prefix}_${n}`,
        kind,
        name,
        handle: `@${prefix}_${n}`,
        description_ru: "",
        description_en: "",
        image_paths: [imagePath],
        acting_notes_ru: "",
        voice_prompt_en: "",
      };
      const next = { ...project, bible_assets: [...existing, newAsset] };
      setProjectSynced(next);
      await flushSave(next);
    },
    [project, t, setProjectSynced, flushSave]
  );

  const handleAddPrecastFromDisk = useCallback(
    async (kind: BibleAssetKind) => {
      if (!project) return;
      try {
        const path = await pickImageFile();
        if (!path) return;
        await createPrecastAssetWithImage(kind, path);
      } catch (e: unknown) {
        setProjectError(formatTauriError(e, t("director.workspace.errLoadImage")));
      }
    },
    [project, createPrecastAssetWithImage, t]
  );

  const handlePickAssetImage = async (assetId: string) => {
    if (!project) return;
    try {
      const path = await pickImageFile();
      if (!path) return;
      const assets = (project.bible_assets || []).map((a) =>
        a.id === assetId
          ? { ...a, image_paths: [path, ...a.image_paths.filter((p) => p !== path)] }
          : a
      );
      const next = { ...project, bible_assets: assets };
      setProjectSynced(next);
      await flushSave(next);
    } catch (e: unknown) {
      setProjectError(formatTauriError(e, t("director.workspace.errLoadImage")));
    }
  };

  const handleBreakIntoShots = async () => {
    if (!project) return;
    setIsBreakingShots(true);
    setProjectError(null);
    try {
      await flushSave(project);
      const startSec =
        project.project_mode === "music_clip"
          ? project.clip_start_sec ?? 0
          : undefined;
      const endSec =
        project.project_mode === "music_clip"
          ? project.clip_end_sec ?? project.music_analysis?.duration_sec ?? 30
          : undefined;
      const scenes = await directorBreakIntoShots(
        workspacePath,
        project.id,
        undefined,
        startSec,
        endSec
      );
      setProjectSynced((prev) => (prev ? { ...prev, scenes } : prev));
      setActiveStep(3);
      log(t("director.workspace.storyboardReady", { count: scenes.length }), "info");
    } catch (e: unknown) {
      setProjectError(formatTauriError(e, t("director.workspace.errStoryboard")));
    } finally {
      setIsBreakingShots(false);
    }
  };

  const handleRenderScene = async (sceneId: string) => {
    const current = projectRef.current;
    if (!current) return;
    setRenderingSceneId(sceneId);
    setProjectError(null);
    try {
      await flushSave(current);
      await renderDirectorScene(workspacePath, current.id, sceneId);
      const refreshed = await getDirectorProject(workspacePath, current.id);
      if (projectRef.current?.id === current.id) {
        setProjectSynced(refreshed);
      }
      log(t("director.workspace.sceneRendered"), "info");
    } catch (e: unknown) {
      const msg = formatTauriError(e, t("director.workspace.errRenderScene"));
      setProjectError(msg);
      log(msg, "error");
      void appendClientLog("error", "director", `[render_scene] ${msg}`);
    } finally {
      setRenderingSceneId(null);
      setRenderProgress(null);
    }
  };

  const handleRenderAll = async () => {
    const current = projectRef.current;
    if (!current) return;
    const pid = current.id;
    setIsRenderingAll(true);
    setProjectError(null);
    try {
      await flushSave(current);
      await renderDirectorProject(workspacePath, pid);
      const refreshed = await getDirectorProject(workspacePath, pid);
      if (projectRef.current?.id === pid) {
        setProjectSynced(refreshed);
      }
      log(t("director.workspace.allScenesRendered"), "info");
    } catch (e: unknown) {
      const msg = formatTauriError(e, t("director.workspace.errRenderAll"));
      setProjectError(msg);
      log(msg, "error");
      void appendClientLog("error", "director", `[render_all] ${msg}`);
      try {
        const refreshed = await getDirectorProject(workspacePath, pid);
        if (projectRef.current?.id === pid) {
          setProjectSynced(refreshed);
        }
      } catch {
        // ignore refresh failure after batch error
      }
    } finally {
      setIsRenderingAll(false);
      setRenderProgress(null);
    }
  };

  const handleCancelRender = async () => {
    try {
      await interruptGeneration();
      log(t("director.workspace.stopRequested"), "info");
    } catch (e: unknown) {
      log(t("director.workspace.errStop", { err: formatTauriError(e, t("director.workspace.errGeneric")) }), "warn");
    }
  };

  const handleAssemble = async () => {
    const current = projectRef.current;
    if (!current) return;
    const pid = current.id;
    setIsAssembling(true);
    setProjectError(null);
    try {
      await flushSave(current);
      const applyWm = Boolean(
        watermarkConfig?.enabled_by_default && isWatermarkConfigured(watermarkConfig)
      );
      const outPath = await assembleDirectorVideo(workspacePath, pid, applyWm);
      try {
        const fresh = await getDirectorProject(workspacePath, pid);
        if (projectRef.current?.id === pid) {
          setProjectSynced(fresh);
        }
      } catch {
        setProjectSynced((prev) => (prev ? { ...prev, assembled_video_path: outPath } : prev));
      }
      log(t("director.workspace.assembled", { path: outPath }), "info");
    } catch (e: unknown) {
      setProjectError(formatTauriError(e, t("director.workspace.errAssemble")));
    } finally {
      setIsAssembling(false);
    }
  };

  const handleExportSrt = async () => {
    if (!project) return;
    setProjectError(null);
    try {
      await flushSave(project);
      const outPath = await exportDirectorSubtitlesSrt(workspacePath, project.id);
      log(t("director.step4.srtExported", { path: outPath }), "info");
    } catch (e: unknown) {
      setProjectError(formatTauriError(e, t("director.step4.errSrtExport")));
    }
  };

  const handleUpscaleTake = async (sceneId: string, takeId: string) => {
    if (!project) return;
    setRenderingSceneId(sceneId);
    setProjectError(null);
    try {
      await flushSave(project);
      const updated = await directorUpscaleSceneTake(workspacePath, project.id, sceneId, takeId);
      setProjectSynced(updated);
      log(t("director.step4.upscaleDone"), "info");
    } catch (e: unknown) {
      setProjectError(formatTauriError(e, t("director.step4.errUpscale")));
    } finally {
      setRenderingSceneId(null);
    }
  };

  // Helpers for LoraPickerModal mapping (LoraSlot <-> LoraItem)
  const getTargetLoraSlots = (): LoraSlot[] => {
    if (!project || !loraPickerTarget) return [];
    if (loraPickerTarget.kind === "global") return project.global_loras || [];
    const sc = project.scenes.find((s) => s.id === loraPickerTarget.sceneId);
    return sc?.loras || [];
  };

  const setTargetLoraSlots = (nextSlots: LoraSlot[]) => {
    if (!project || !loraPickerTarget) return;
    if (loraPickerTarget.kind === "global") {
      handleUpdateProject({ global_loras: nextSlots });
    } else {
      const scenes = project.scenes.map((s) =>
        s.id === loraPickerTarget.sceneId ? { ...s, loras: nextSlots } : s
      );
      handleUpdateProject({ scenes });
    }
  };

  const activePickerLoras: LoraItem[] = getTargetLoraSlots().map((slot) => ({
    id: slot.name,
    name: slot.name,
    filename: slot.name,
    weight: slot.weight,
  }));

  const isOnboardingOrLoading = isLoadingProject || !project || showNewProjectView;

  return (
    <div className="flex-1 flex min-h-0 overflow-hidden">
      {!isOnboardingOrLoading && project && (
        <DirectorSettingsPanel
          project={project}
          onUpdateProject={handleUpdateProject}
          onOpenGlobalLoraPicker={() => setLoraPickerTarget({ kind: "global" })}
          collapsed={isSettingsCollapsed}
          onToggleCollapse={() => setIsSettingsCollapsed((v) => !v)}
          isCodecOpsdInstalled={isCodecOpsdInstalled}
          isVideoVaeInt8Installed={isVideoVaeInt8Installed}
          isSingularityV2Installed={isSingularityV2Installed}
          is10ErosInstalled={is10ErosInstalled}
          isV3VideoTier={isV3VideoTier}
          isSeedvr2Installed={isSeedvr2Installed}
          supportsRtxVsr={supportsRtxVsr}
          isRtxVsrInstalled={isRtxVsrInstalled}
          isQwen21Installed={isQwen21Installed}
          disabled={isOtherBusy}
        />
      )}

      <div className="flex-1 min-w-0 overflow-y-auto p-4 space-y-4">
      {moduleStatus && !moduleStatus.is_ready && (
        <DirectorModuleBanner
          status={moduleStatus}
          workspacePath={workspacePath}
          onRefresh={checkStatus}
          onAddLog={(msg, level) => log(msg, level === "warning" ? "warn" : level)}
        />
      )}

      {projectError && (
        <div className="bg-rose-500/10 border border-rose-500/30 rounded-xl px-4 py-2.5 flex items-center justify-between gap-2 text-xs text-rose-400">
          <div className="flex items-center gap-2">
            <AlertCircle className="w-4 h-4 shrink-0" />
            <span>{projectError}</span>
          </div>
          <button
            type="button"
            onClick={() => setProjectError(null)}
            className="text-rose-400 hover:text-rose-300 cursor-pointer"
          >
            <X className="w-3.5 h-3.5" />
          </button>
        </div>
      )}

      {isLoadingProject ? (
        <div className="flex items-center justify-center py-16 text-xs text-brand-muted gap-2">
          <RefreshCw className="w-4 h-4 animate-spin text-brand-accent" />
          {t("director.workspace.loadingProjects")}
        </div>
      ) : !project || showNewProjectView ? (
        <ProjectModeOnboarding
          onCreate={handleCreateProjectOnboarding}
          onCancel={project ? () => setShowNewProjectView(false) : undefined}
          initialMode={newProjectInitialMode}
          isCreating={isCreatingProject}
        />
      ) : (
        <>
          <DirectorStepperHeader
            project={project}
            activeStep={activeStep}
            onStepChange={setActiveStep}
            onOpenProjects={() => setIsProjectModalOpen(true)}
            onNewProject={() => {
              setNewProjectInitialMode(project.project_mode || "mini_film");
              setShowNewProjectView(true);
            }}
            onSwitchMode={handleSwitchMode}
            onRenameProject={(title) => handleUpdateProject({ title })}
            disabled={isOtherBusy}
          />

          {/* Inline banner when switching mode on a project that already has rendered takes */}
          {pendingSwitchMode && (
            <div className="bg-brand-card border border-brand-accent/50 rounded-xl px-4 py-3 flex flex-wrap items-center justify-between gap-3 text-xs">
              <span className="text-brand-text">
                {t("director.workspace.switchConfirmPrefix")}{" "}
                <strong>
                  {pendingSwitchMode === "music_clip" ? t("director.workspace.switchModeMusic") : t("director.workspace.switchModeFilm")}
                </strong>{" "}
                {t("director.workspace.switchConfirmSuffix")}
              </span>
              <div className="flex items-center gap-2">
                <button
                  type="button"
                  onClick={() => applyModeSwitchInPlace(pendingSwitchMode)}
                  className="px-3 py-1.5 rounded-lg bg-brand-input hover:bg-brand-border border border-brand-border font-bold text-brand-text cursor-pointer"
                >
                  {t("director.workspace.switchThisBtn")}
                </button>
                <button
                  type="button"
                  onClick={() => {
                    setNewProjectInitialMode(pendingSwitchMode);
                    setPendingSwitchMode(null);
                    setShowNewProjectView(true);
                  }}
                  className="px-3 py-1.5 rounded-lg bg-brand-accent hover:bg-brand-accent-hover text-on-accent font-extrabold cursor-pointer"
                >
                  {t("director.workspace.createNewBtn")}
                </button>
                <button
                  type="button"
                  onClick={() => setPendingSwitchMode(null)}
                  className="p-1 text-brand-muted hover:text-brand-text cursor-pointer"
                >
                  <X className="w-4 h-4" />
                </button>
              </div>
            </div>
          )}

          {isLocalAiBusy && (
            <div className="bg-brand-card border border-brand-accent/45 rounded-xl px-4 py-2.5 flex flex-col gap-1.5">
              <div className="flex flex-wrap items-center justify-between gap-2 text-xs">
                <div className="flex items-center gap-2 min-w-0">
                  <RefreshCw className="w-3.5 h-3.5 text-brand-accent animate-spin shrink-0" />
                  <span className="font-bold text-brand-text truncate">
                    {agentLive?.stage ||
                      (isGeneratingScript
                        ? t("director.workspace.agentStepBible")
                        : isBreakingShots
                        ? t("director.workspace.agentStepStoryboard")
                        : t("director.workspace.agentWorking"))}
                  </span>
                </div>
                <div className="flex items-center gap-2 text-[11px] font-mono text-brand-muted shrink-0">
                  {agentLive && agentLive.tokens > 0 && (
                    <>
                      <span className="text-brand-accent font-semibold">
                        {t("director.workspace.agentPulseTokens", { tokens: agentLive.tokens })}
                      </span>
                      <span>·</span>
                      <span>
                        {t("director.workspace.agentPulseSpeed", { tps: agentLive.tokens_per_sec.toFixed(1) })}
                      </span>
                      <span>·</span>
                    </>
                  )}
                  <span className="tabular-nums">
                    {formatMmSs(agentLive?.elapsed_ms ? Math.floor(agentLive.elapsed_ms / 1000) : elapsedSec)}
                  </span>
                </div>
              </div>
              <div className="h-1 w-full rounded-full bg-brand-input overflow-hidden">
                <div className="h-full w-1/3 rounded-full bg-brand-accent animate-pulse" />
              </div>
            </div>
          )}

          {activeStep === 1 && (
            <Step1IdeaAndSong
              workspacePath={workspacePath}
              project={project}
              songLanguage={songLanguage}
              onSongLanguageChange={setSongLanguage}
              onUpdateProject={handleUpdateProject}
              onPickAudio={handlePickAudio}
              onDropAudioFile={handleDropAudioFile}
              onAnalyzeSong={handleAnalyzeSong}
              onUpdateLyricsText={handleUpdateLyricsText}
              onGenerateScriptAndBible={handleGenerateScriptAndBible}
              onAddPrecastFromDisk={handleAddPrecastFromDisk}
              onAddPrecastFromGallery={(kind) => setGalleryPickerTarget({ mode: "new_precast", kind })}
              onAuditScript={handleAuditScript}
              auditSummaryRu={auditSummaryRu}
              onDismissAuditSummary={() => setAuditSummaryRu(null)}
              onNextStep={() => setActiveStep(2)}
              isAnalyzingSong={isAnalyzingSong}
              isGeneratingScript={isGeneratingScript}
              isAuditingScript={isAuditingScript}
              disabled={isOtherBusy}
            />
          )}

          {activeStep === 2 && (
            <Step2ProjectBible
              workspacePath={workspacePath}
              project={project}
              onUpdateProject={handleUpdateProject}
              onGenerateAssetImage={handleGenerateAssetImage}
              onRebuildAssetPromptEn={handleRebuildAssetPromptEn}
              rebuildingAssetId={rebuildingAssetId}
              onGenerateAllAssetImages={handleGenerateAllAssetImages}
              onPickAssetImage={handlePickAssetImage}
              onPickAssetFromGallery={(assetId) =>
                setGalleryPickerTarget({ mode: "asset", assetId })
              }
              onBreakIntoShots={handleBreakIntoShots}
              generatingAssetId={generatingAssetId}
              activeCardProgress={activeCardProgress}
              isGeneratingAllAssets={isGeneratingAllAssets}
              assetBatchProgress={assetBatchProgress}
              onCancelGenerateAllAssets={handleCancelAssetBatch}
              isBreakingShots={isBreakingShots}
              disabled={isOtherBusy}
            />
          )}

          {activeStep === 3 && (
            <Step3StoryboardAndShoot
              project={project}
              renderProgress={renderProgress}
              renderingSceneId={renderingSceneId}
              activeCardProgress={activeCardProgress}
              isRenderingAll={isRenderingAll}
              generatingKeyframeSceneId={generatingKeyframeSceneId}
              isGeneratingAllKeyframes={isGeneratingAllKeyframes}
              isBreakingShots={isBreakingShots}
              disabled={isOtherBusy}
              onUpdateProject={handleUpdateProject}
              onRenderScene={handleRenderScene}
              onGenerateSceneKeyframe={handleGenerateSceneKeyframe}
              onUploadSceneKeyframeFromDisk={async (sceneId) => {
                const current = projectRef.current;
                if (!current) return;
                try {
                  const picked = await pickImageFile();
                  if (!picked) return;
                  const targetScene = current.scenes.find((s) => s.id === sceneId);
                  const nextScenes = current.scenes.map((s) =>
                    s.id === sceneId ? { ...s, keyframe_path: picked } : s
                  );
                  const next = { ...current, scenes: nextScenes };
                  setProjectSynced(next);
                  await flushSave(next);
                  log(
                    t("director.workspace.keyframeLoaded", {
                      title: targetScene?.title || sceneId,
                    }),
                    "info"
                  );
                } catch (e: unknown) {
                  const msg = formatTauriError(e, t("director.workspace.errGeneric"));
                  setProjectError(msg);
                  log(msg, "error");
                }
              }}
              onPickSceneKeyframeFromGallery={(sceneId) =>
                setGalleryPickerTarget({ mode: "scene_keyframe", sceneId })
              }
              onClearSceneKeyframe={(sceneId) => {
                const current = projectRef.current;
                if (!current) return;
                const nextScenes = current.scenes.map((s) =>
                  s.id === sceneId ? { ...s, keyframe_path: null } : s
                );
                const next = { ...current, scenes: nextScenes };
                setProjectSynced(next);
                void flushSave(next);
              }}
              onGenerateAllKeyframes={handleGenerateAllKeyframes}
              onApplyShotFixAndRerender={handleApplyShotFixAndRerender}
              onRenderAll={handleRenderAll}
              onRegenerateStoryboard={handleBreakIntoShots}
              onNextStep={() => setActiveStep(4)}
              onOpenSceneLoraPicker={(sceneId) => setLoraPickerTarget({ kind: "scene", sceneId })}
              onCancelRender={handleCancelRender}
            />
          )}

          {activeStep === 4 && (
            <Step4AssemblyEdit
              project={project}
              isAssembling={isAssembling}
              disabled={isOtherBusy}
              onUpdateProject={handleUpdateProject}
              onPickAudio={handlePickAudio}
              onAssemble={handleAssemble}
              onExportSrt={handleExportSrt}
              onReshootScene={(sceneId) => {
                void handleRenderScene(sceneId);
              }}
              onUpscaleTake={handleUpscaleTake}
              watermarkConfig={watermarkConfig}
              onToggleWatermark={onToggleWatermark}
              onOpenWatermarkSettings={onOpenWatermarkSettings}
            />
          )}

          <ProjectModal
            isOpen={isProjectModalOpen}
            onClose={() => setIsProjectModalOpen(false)}
            workspacePath={workspacePath}
            activeProjectId={project.id}
            onSelectProject={handleSelectProject}
            onProjectCreated={(created) => {
              setProjectSynced(created);
              setShowNewProjectView(false);
              setPendingSwitchMode(null);
              setActiveStep(1);
            }}
          />

          <AssetPickerModal
            isOpen={Boolean(galleryPickerTarget)}
            onClose={() => setGalleryPickerTarget(null)}
            workspacePath={workspacePath}
            title={t("director.workspace.pickerTitle")}
            initialCategory="all"
            onSelectAsset={async (asset) => {
              const target = galleryPickerTarget;
              setGalleryPickerTarget(null);
              if (!target || !project || !asset.path) return;
              if (target.mode === "new_precast") {
                await createPrecastAssetWithImage(target.kind, asset.path);
                return;
              }
              if (target.mode === "scene_keyframe") {
                const targetScene = project.scenes.find((s) => s.id === target.sceneId);
                const nextScenes = project.scenes.map((s) =>
                  s.id === target.sceneId ? { ...s, keyframe_path: asset.path } : s
                );
                const next = { ...project, scenes: nextScenes };
                setProjectSynced(next);
                await flushSave(next);
                log(
                  t("director.workspace.keyframeLoaded", {
                    title: targetScene?.title || target.sceneId,
                  }),
                  "info"
                );
                return;
              }
              const targetId = target.assetId;
              const assets = (project.bible_assets || []).map((a) =>
                a.id === targetId
                  ? {
                      ...a,
                      image_paths: [
                        asset.path,
                        ...a.image_paths.filter((p) => p !== asset.path),
                      ],
                    }
                  : a
              );
              const next = { ...project, bible_assets: assets };
              setProjectSynced(next);
              await flushSave(next);
            }}
          />

          <LoraPickerModal
            isOpen={Boolean(loraPickerTarget)}
            onClose={() => setLoraPickerTarget(null)}
            section="videos"
            activeTab="ref2vid"
            loraMode="manual"
            loras={activePickerLoras}
            registryLoras={registryLoras}
            isLoadingLoras={false}
            hideModeToggle
            onPickLora={(item) => {
              const name = item.filename || item.name;
              const current = getTargetLoraSlots();
              if (current.some((s) => s.name === name)) {
                setTargetLoraSlots(current.filter((s) => s.name !== name));
              } else {
                setTargetLoraSlots([
                  ...current,
                  { name, weight: item.default_weight ?? 0.8, on: true },
                ]);
              }
            }}
            onAddManualLora={(rawName) => {
              const name = rawName.trim();
              if (!name) return;
              const current = getTargetLoraSlots();
              if (current.some((s) => s.name === name)) return;
              setTargetLoraSlots([...current, { name, weight: 0.8, on: true }]);
            }}
            onRemoveLora={(id) => {
              const current = getTargetLoraSlots();
              setTargetLoraSlots(current.filter((s) => s.name !== id));
            }}
            onLoraWeightChange={(id, weight) => {
              const current = getTargetLoraSlots();
              setTargetLoraSlots(
                current.map((s) => (s.name === id ? { ...s, weight } : s))
              );
            }}
            onClearAllLoras={() => setTargetLoraSlots([])}
            getLoraBounds={() => ({ min: 0.1, max: 1.5, step: 0.05 })}
          />
        </>
      )}
      </div>
    </div>
  );
};
