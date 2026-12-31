import React, { useCallback, useEffect, useRef, useState } from "react";
import {
  UserCheck,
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
  X,
  Sparkles,
  ScanFace,
  Image as ImageIcon,
  Wand2,
  Users,
  Trash2,
  HelpCircle,
  RefreshCw,
} from "lucide-react";
import { SystemSpecs } from "../types/hardware";
import { CharacterCard } from "../types/prompt";
import {
  CharacterSwapMaskInput,
  CharSwapBatchProgressPayload,
  CharSwapSegmentState,
  controlCharacterSwapBatch,
  convertFileSrc,
  downloadSingleComponent,
  generateSwapFirstFrame,
  getComponentsStatus,
  inspectVideoForSwap,
  interruptGeneration,
  isTauri,
  listCharacters,
  NormalizedBbox,
  NormalizedPoint,
  onCharSwapBatchProgress,
  onGenerationComplete,
  onGenerationError,
  onGenerationProgress,
  openAssetInExplorer,
  pickImageFile,
  pickVideoFile,
  previewCharacterSwapMask,
  rerenderCharacterSwapSegment,
  runCharacterSwap,
  SwapVideoInfo,
} from "../utils/tauri";
import { AssetPickerModal } from "./modals/AssetPickerModal";
import { useI18n } from "../i18n";
import { CharacterSwapGuideModal } from "./charswap/CharacterSwapGuideModal";
import { CharacterSwapProgressOverlay } from "./charswap/CharacterSwapProgressOverlay";
import {
  CharacterSwapMaskOverlay,
  CharacterSwapMaskToolbar,
  EraserStroke,
  MaskToolMode,
} from "./charswap/CharacterSwapMaskTools";

export interface CharacterSwapViewProps {
  workspacePath: string;
  specs: SystemSpecs | null;
  isInstalled: boolean;
  isCodecOpsdInstalled?: boolean;
  isVideoVaeInt8Installed?: boolean;
  videoVaeInt8Enabled?: boolean;
  onToggleVideoVaeInt8?: (enabled: boolean) => Promise<void> | void;
  initialSourcePath?: string | null;
  initialCharacterId?: string | null;
  onConsumeInitialSource?: () => void;
  onConsumeInitialCharacter?: () => void;
  onInstalledChange: (installed: boolean) => void;
  onRestartComfy?: () => Promise<void> | void;
  onSendToRemaster?: (videoPath: string) => void;
  onOpenGallery?: () => void;
  onNotify?: (message: string, type?: "info" | "success" | "error") => void;
  globalBusy?: boolean;
  onActiveJobChange?: (jobId: string | null) => void;
}

type PreviewTab = "original" | "first_frame" | "mask" | "result" | "split";
type ActiveJobKind = "first_frame" | "mask" | "swap" | null;

const SMART_GATE_STORAGE_KEY = "xaxix_charswap_smart_gate";

interface CharSwapSessionCache {
  sourcePath: string;
  sourceInfo: SwapVideoInfo | null;
  startSec: number;
  durationSec: number;
  megapixels: number;
  selectedCharacterId: string | null;
  characterImagePath: string;
  characterDesc: string;
  swapScope: "full" | "face";
  swapMethod: "mask" | "ref2va_lora";
  firstFramePath: string | null;
  advancedMaskOpen: boolean;
  samThreshold: number;
  headroom: number;
  blur: number;
  grow: number;
  holdFrames: number;
  targetPrompt: string;
  peopleCount: number;
  extraPrompt: string;
  maskMode: "moving" | "shot" | "whole";
  maskPreviewPath: string | null;
  positivePoints: NormalizedPoint[];
  negativePoints: NormalizedPoint[];
  bbox: NormalizedBbox | null;
  eraserStrokes: EraserStroke[];
  eraserMaskDataUrl: string | null;
  preserveAudio: boolean;
  enableCodecopsd: boolean;
  steps: 6 | 8;
  sceneOpen: boolean;
  sceneDescription: string;
  activeJobId: string | null;
  activeJobKind: ActiveJobKind;
  progressPercent: number;
  progressPhase: string;
  runError: string | null;
  resultPath: string | null;
  elapsedSec: number;
  batchProgress: CharSwapBatchProgressPayload | null;
  progressCollapsed: boolean;
  lastCompletedBatch: CharSwapBatchProgressPayload | null;
  previewingSegmentPath: string | null;
  previewTab: PreviewTab;
}

// Preserves Character Swap state across tab/section switches within the app session
let savedCharSwapSession: CharSwapSessionCache | null = null;

export function markCharSwapJobFinished(
  jobId: string,
  outputPath: string | null,
  error?: string | null
) {
  if (!savedCharSwapSession || savedCharSwapSession.activeJobId !== jobId) return;
  const kind = savedCharSwapSession.activeJobKind;
  savedCharSwapSession = {
    ...savedCharSwapSession,
    activeJobId: null,
    activeJobKind: null,
    progressPercent: error ? savedCharSwapSession.progressPercent : 100,
    progressPhase: error ? "Error" : "Done!",
    runError: error || null,
    firstFramePath:
      !error && kind === "first_frame" && outputPath
        ? outputPath
        : savedCharSwapSession.firstFramePath,
    maskPreviewPath:
      !error && kind === "mask" && outputPath
        ? outputPath
        : savedCharSwapSession.maskPreviewPath,
    resultPath:
      !error && kind === "swap" && outputPath
        ? outputPath
        : savedCharSwapSession.resultPath,
    previewTab:
      !error && outputPath
        ? kind === "first_frame"
          ? "first_frame"
          : kind === "mask"
          ? "mask"
          : "split"
        : savedCharSwapSession.previewTab,
  };
}

function formatTimeSec(sec?: number | null): string {
  if (sec == null || !Number.isFinite(sec) || sec < 0) return "0:00";
  const m = Math.floor(sec / 60);
  const s = Math.floor(sec % 60);
  return `${m}:${String(s).padStart(2, "0")}`;
}

function getFileName(path: string): string {
  const parts = path.replace(/\\/g, "/").split("/");
  return parts[parts.length - 1] || path;
}

const TARGET_PRESETS = [
  { labelKey: "video.charSwap.targetPerson", value: "person" },
  { labelKey: "video.charSwap.targetWoman", value: "woman" },
  { labelKey: "video.charSwap.targetMan", value: "man" },
  { labelKey: "video.charSwap.targetDog", value: "dog" },
];

const EXTRA_PRESETS = [
  { labelKey: "video.charSwap.extraHand", value: "hand" },
  { labelKey: "video.charSwap.extraShoes", value: "shoes" },
  { labelKey: "video.charSwap.extraHat", value: "hat" },
  { labelKey: "video.charSwap.extraOff", value: "" },
];

export const CharacterSwapView: React.FC<CharacterSwapViewProps> = ({
  workspacePath,
  specs,
  isInstalled,
  isCodecOpsdInstalled = false,
  isVideoVaeInt8Installed = false,
  videoVaeInt8Enabled = false,
  onToggleVideoVaeInt8,
  initialSourcePath,
  initialCharacterId,
  onConsumeInitialSource,
  onConsumeInitialCharacter,
  onInstalledChange,
  onRestartComfy,
  onSendToRemaster,
  onOpenGallery,
  onNotify,
  globalBusy = false,
  onActiveJobChange,
}) => {
  const { t } = useI18n();
  const vramGb = specs?.gpu?.vram_gb ?? 16;
  const isNvidia = specs?.gpu?.is_nvidia ?? true;
  const cached = savedCharSwapSession;

  // Step 1: Source video & trim (unlocked to full video duration!)
  const [sourcePath, setSourcePath] = useState<string>(cached?.sourcePath ?? "");
  const [sourceInfo, setSourceInfo] = useState<SwapVideoInfo | null>(cached?.sourceInfo ?? null);
  const [isInspecting, setIsInspecting] = useState(false);
  const [startSec, setStartSec] = useState<number>(cached?.startSec ?? 0);
  const [durationSec, setDurationSec] = useState<number>(cached?.durationSec ?? 8);
  const [megapixels, setMegapixels] = useState<number>(
    cached?.megapixels ?? (vramGb >= 22 ? 1.0 : !isNvidia && vramGb >= 15 ? 0.4 : 0.6)
  );

  // Smart Gate toggle (persisted)
  const [pauseAfterFirst, setPauseAfterFirst] = useState<boolean>(() => {
    try {
      const saved = localStorage.getItem(SMART_GATE_STORAGE_KEY);
      return saved === null ? true : saved === "true";
    } catch {
      return true;
    }
  });
  const handleTogglePauseAfterFirst = (val: boolean) => {
    setPauseAfterFirst(val);
    try {
      localStorage.setItem(SMART_GATE_STORAGE_KEY, String(val));
    } catch {
      // ignore
    }
  };

  // Guide modal & native AssetPickerModal target (video / character image / first frame)
  const [showGuide, setShowGuide] = useState(false);
  const [galleryPickerTarget, setGalleryPickerTarget] = useState<
    "video" | "character" | "first_frame" | null
  >(null);

  // Step 2: Target character
  const [characters, setCharacters] = useState<CharacterCard[]>([]);
  const [selectedCharacterId, setSelectedCharacterId] = useState<string | null>(
    cached?.selectedCharacterId ?? null
  );
  const [characterImagePath, setCharacterImagePath] = useState<string>(
    cached?.characterImagePath ?? ""
  );
  const [characterDesc, setCharacterDesc] = useState<string>(cached?.characterDesc ?? "");
  const [swapScope, setSwapScope] = useState<"full" | "face">(cached?.swapScope ?? "full");
  const [swapMethod, setSwapMethod] = useState<"mask" | "ref2va_lora">(cached?.swapMethod ?? "mask");
  const [isSwapLoraInstalled, setIsSwapLoraInstalled] = useState<boolean>(true);
  const [isDownloadingSwapLora, setIsDownloadingSwapLora] = useState<boolean>(false);

  useEffect(() => {
    if (!workspacePath) return;
    let cancelled = false;
    void getComponentsStatus(workspacePath)
      .then((items) => {
        if (cancelled) return;
        const loraItem = items.find((c) => c.id === "video_character_swap_lora");
        setIsSwapLoraInstalled(Boolean(loraItem?.installed));
      })
      .catch(() => {});
    return () => {
      cancelled = true;
    };
  }, [workspacePath, isInstalled]);

  const handleDownloadSwapLora = async () => {
    if (!workspacePath || isDownloadingSwapLora) return;
    setIsDownloadingSwapLora(true);
    try {
      await downloadSingleComponent(workspacePath, "video_character_swap_lora");
      setIsSwapLoraInstalled(true);
      onNotify?.(t("video.charSwap.loraInstalled"), "info");
    } catch (e) {
      onNotify?.(t("video.charSwap.loraErr", { err: String(e) }), "error");
    } finally {
      setIsDownloadingSwapLora(false);
    }
  };

  // Step 3: First frame
  const [firstFramePath, setFirstFramePath] = useState<string | null>(
    cached?.firstFramePath ?? null
  );

  // Step 4: Full SAM 3.1 + nodesai-swap mask controls
  const [advancedMaskOpen, setAdvancedMaskOpen] = useState(cached?.advancedMaskOpen ?? false);
  const [samThreshold, setSamThreshold] = useState<number>(cached?.samThreshold ?? 0.35);
  const [headroom, setHeadroom] = useState<number>(cached?.headroom ?? 0.15);
  const [blur, setBlur] = useState<number>(cached?.blur ?? 0.05);
  const [grow, setGrow] = useState<number>(cached?.grow ?? 40);
  const [holdFrames, setHoldFrames] = useState<number>(cached?.holdFrames ?? 2);
  const [targetPrompt, setTargetPrompt] = useState<string>(cached?.targetPrompt ?? "person");
  const [peopleCount, setPeopleCount] = useState<number>(cached?.peopleCount ?? 1);
  const [extraPrompt, setExtraPrompt] = useState<string>(cached?.extraPrompt ?? "hand");
  const [maskMode, setMaskMode] = useState<"moving" | "shot" | "whole">(
    cached?.maskMode ?? "moving"
  );
  const [maskPreviewPath, setMaskPreviewPath] = useState<string | null>(
    cached?.maskPreviewPath ?? null
  );

  // Interactive mask tools (points / bbox / eraser)
  const [maskTool, setMaskTool] = useState<MaskToolMode>("view");
  const [eraserSize, setEraserSize] = useState<number>(40);
  const [positivePoints, setPositivePoints] = useState<NormalizedPoint[]>(
    cached?.positivePoints ?? []
  );
  const [negativePoints, setNegativePoints] = useState<NormalizedPoint[]>(
    cached?.negativePoints ?? []
  );
  const [bbox, setBbox] = useState<NormalizedBbox | null>(cached?.bbox ?? null);
  const [eraserStrokes, setEraserStrokes] = useState<EraserStroke[]>(cached?.eraserStrokes ?? []);
  const [eraserMaskDataUrl, setEraserMaskDataUrl] = useState<string | null>(
    cached?.eraserMaskDataUrl ?? null
  );

  // Step 5: Audio, speed & optional scene prompt
  const [preserveAudio, setPreserveAudio] = useState<boolean>(cached?.preserveAudio ?? true);
  const [enableCodecopsd, setEnableCodecopsd] = useState<boolean>(cached?.enableCodecopsd ?? false);
  const [steps, setSteps] = useState<6 | 8>(cached?.steps ?? 8);
  const [sceneOpen, setSceneOpen] = useState<boolean>(cached?.sceneOpen ?? false);
  const [sceneDescription, setSceneDescription] = useState<string>(cached?.sceneDescription ?? "");

  // Module installer state
  const [isDownloadingModule, setIsDownloadingModule] = useState(false);
  const [downloadPercent, setDownloadPercent] = useState(0);
  const [downloadLabel, setDownloadLabel] = useState("");
  const [installError, setInstallError] = useState<string | null>(null);

  // Active job & batch progress state
  const [activeJobId, setActiveJobId] = useState<string | null>(cached?.activeJobId ?? null);
  const [activeJobKind, setActiveJobKind] = useState<ActiveJobKind>(cached?.activeJobKind ?? null);
  const [progressPercent, setProgressPercent] = useState(cached?.progressPercent ?? 0);
  const [progressPhase, setProgressPhase] = useState(cached?.progressPhase ?? "");
  const [runError, setRunError] = useState<string | null>(cached?.runError ?? null);
  const [resultPath, setResultPath] = useState<string | null>(cached?.resultPath ?? null);
  const [elapsedSec, setElapsedSec] = useState(cached?.elapsedSec ?? 0);

  const [batchProgress, setBatchProgress] = useState<CharSwapBatchProgressPayload | null>(
    cached?.batchProgress ?? null
  );
  const [progressCollapsed, setProgressCollapsed] = useState(cached?.progressCollapsed ?? false);
  const [lastCompletedBatch, setLastCompletedBatch] = useState<CharSwapBatchProgressPayload | null>(
    cached?.lastCompletedBatch ?? null
  );
  const [previewingSegmentPath, setPreviewingSegmentPath] = useState<string | null>(
    cached?.previewingSegmentPath ?? null
  );

  const activeJobRef = useRef<string | null>(null);
  const activeKindRef = useRef<ActiveJobKind>(null);
  activeJobRef.current = activeJobId;
  activeKindRef.current = activeJobKind;

  // Player / Before-After comparison state
  const [previewTab, setPreviewTab] = useState<PreviewTab>(cached?.previewTab ?? "original");
  const [isPlaying, setIsPlaying] = useState(false);
  const [isMuted, setIsMuted] = useState(false);
  const [currentTime, setCurrentTime] = useState(0);
  const [duration, setDuration] = useState(0);
  const [splitPercent, setSplitPercent] = useState(50);
  const [isDraggingSplit, setIsDraggingSplit] = useState(false);
  const splitContainerRef = useRef<HTMLDivElement | null>(null);
  const videoStageContainerRef = useRef<HTMLDivElement | null>(null);
  const [videoFitSize, setVideoFitSize] = useState<{ w: number; h: number } | null>(null);
  const [videoNatDims, setVideoNatDims] = useState<{ w: number; h: number } | null>(null);
  const primaryVideoRef = useRef<HTMLVideoElement | null>(null);
  const splitOrigVideoRef = useRef<HTMLVideoElement | null>(null);
  const splitResVideoRef = useRef<HTMLVideoElement | null>(null);

  // Compute exact fitted video box so mask overlay coordinates match visible pixels (<= 1px)
  useEffect(() => {
    const wrap = videoStageContainerRef.current;
    if (!wrap) return;
    const srcW = videoNatDims?.w || sourceInfo?.width || 16;
    const srcH = videoNatDims?.h || sourceInfo?.height || 9;
    if (srcW <= 0 || srcH <= 0) return;
    const recompute = () => {
      const cw = wrap.clientWidth;
      const ch = wrap.clientHeight;
      if (cw <= 0 || ch <= 0) return;
      const scale = Math.min(cw / srcW, ch / srcH);
      setVideoFitSize({
        w: Math.max(1, Math.round(srcW * scale)),
        h: Math.max(1, Math.round(srcH * scale)),
      });
    };
    recompute();
    if (typeof ResizeObserver === "undefined") return;
    const ro = new ResizeObserver(recompute);
    ro.observe(wrap);
    return () => ro.disconnect();
  }, [videoNatDims?.w, videoNatDims?.h, sourceInfo?.width, sourceInfo?.height, previewTab, previewingSegmentPath]);

  // Sync live state to module session cache so switching tabs/sections preserves all progress
  useEffect(() => {
    savedCharSwapSession = {
      sourcePath,
      sourceInfo,
      startSec,
      durationSec,
      megapixels,
      selectedCharacterId,
      characterImagePath,
      characterDesc,
      swapScope,
      swapMethod,
      firstFramePath,
      advancedMaskOpen,
      samThreshold,
      headroom,
      blur,
      grow,
      holdFrames,
      targetPrompt,
      peopleCount,
      extraPrompt,
      maskMode,
      maskPreviewPath,
      positivePoints,
      negativePoints,
      bbox,
      eraserStrokes,
      eraserMaskDataUrl,
      preserveAudio,
      enableCodecopsd,
      steps,
      sceneOpen,
      sceneDescription,
      activeJobId,
      activeJobKind,
      progressPercent,
      progressPhase,
      runError,
      resultPath,
      elapsedSec,
      batchProgress,
      progressCollapsed,
      lastCompletedBatch,
      previewingSegmentPath,
      previewTab,
    };
  }, [
    sourcePath,
    sourceInfo,
    startSec,
    durationSec,
    megapixels,
    selectedCharacterId,
    characterImagePath,
    characterDesc,
    swapScope,
    swapMethod,
    firstFramePath,
    advancedMaskOpen,
    samThreshold,
    headroom,
    blur,
    grow,
    holdFrames,
    targetPrompt,
    peopleCount,
    extraPrompt,
    maskMode,
    maskPreviewPath,
    positivePoints,
    negativePoints,
    bbox,
    eraserStrokes,
    eraserMaskDataUrl,
    preserveAudio,
    enableCodecopsd,
    steps,
    sceneOpen,
    sceneDescription,
    activeJobId,
    activeJobKind,
    progressPercent,
    progressPhase,
    runError,
    resultPath,
    elapsedSec,
    batchProgress,
    progressCollapsed,
    lastCompletedBatch,
    previewingSegmentPath,
    previewTab,
  ]);

  // Pause video players cleanly on unmount
  useEffect(() => {
    return () => {
      primaryVideoRef.current?.pause();
      splitOrigVideoRef.current?.pause();
      splitResVideoRef.current?.pause();
    };
  }, []);

  const isBusy = activeJobId !== null;
  const isOtherBusy = Boolean(globalBusy && !isBusy && !isDownloadingModule);
  const isActionLocked = isBusy || isOtherBusy;

  useEffect(() => {
    onActiveJobChange?.(
      activeJobId || (isDownloadingModule ? "__charswap_download__" : null)
    );
  }, [activeJobId, isDownloadingModule, onActiveJobChange]);

  // Compute chunk size & estimated segments for current VRAM + MP
  const chunkSec = (() => {
    const lim = sourceInfo?.limits;
    let baseSec: number;
    if (lim) {
      baseSec = megapixels >= 0.9 ? lim.chunk_sec_10mp : lim.chunk_sec_06mp;
    } else if (!isNvidia) {
      if (vramGb >= 22) baseSec = megapixels >= 0.9 ? 5.88 : 8.0;
      else if (vramGb >= 15) baseSec = megapixels >= 0.9 ? 3.75 : 5.88;
      else if (vramGb >= 11) baseSec = megapixels >= 0.9 ? 3.04 : 4.46;
      else baseSec = megapixels >= 0.9 ? 2.33 : 3.04;
    } else if (vramGb >= 30) {
      baseSec = megapixels >= 0.9 ? 11.54 : 12.96;
    } else if (vramGb >= 22) {
      baseSec = megapixels >= 0.9 ? 9.42 : 11.54;
    } else if (vramGb >= 15) {
      baseSec = megapixels >= 0.9 ? 6.58 : 9.42;
    } else if (vramGb >= 11) {
      baseSec = megapixels >= 0.9 ? 4.46 : 6.58;
    } else if (vramGb >= 9.5) {
      baseSec = megapixels >= 0.9 ? 3.04 : 5.17;
    } else {
      baseSec = megapixels >= 0.9 ? 2.33 : 3.75;
    }
    // Maskless Ref2VA caps to official 124-frame (~5.17s) window on <=20 GB VRAM (158 frames / ~6.58s on 24+ GB)
    if (swapMethod === "ref2va_lora") {
      const capSec = vramGb >= 22 ? 6.58 : 5.17;
      return Math.min(baseSec, capSec);
    }
    return baseSec;
  })();

  const totalVideoDuration = sourceInfo?.duration_sec ?? 0;
  const maxSelectableDuration =
    totalVideoDuration > 0 ? Math.max(1, totalVideoDuration - startSec) : 30;
  const plannedSegmentsCount = Math.max(1, Math.ceil(durationSec / Math.max(1, chunkSec)));

  useEffect(() => {
    if (totalVideoDuration > 0 && durationSec > maxSelectableDuration) {
      setDurationSec(Math.max(1, Math.round(maxSelectableDuration * 2) / 2));
    }
  }, [maxSelectableDuration, durationSec, totalVideoDuration]);

  // Build mask_input payload from current UI state
  const buildMaskInput = (): CharacterSwapMaskInput => ({
    target_prompt: targetPrompt.trim() || "person",
    people: peopleCount,
    hold_frames: holdFrames,
    extra_prompt: extraPrompt.trim() || "none",
    positive_points: positivePoints,
    negative_points: negativePoints,
    bbox,
    exclude_mask_data_url: eraserMaskDataUrl,
  });

  const handleClearMaskEdits = () => {
    setPositivePoints([]);
    setNegativePoints([]);
    setBbox(null);
    setEraserStrokes([]);
    setEraserMaskDataUrl(null);
  };

  // Load saved characters from Character Manager
  const refreshCharacters = useCallback(async () => {
    if (!workspacePath) return;
    try {
      const list = await listCharacters(workspacePath);
      setCharacters(list);
    } catch {
      setCharacters([]);
    }
  }, [workspacePath]);

  useEffect(() => {
    refreshCharacters();
  }, [refreshCharacters]);

  // Apply initial character if passed from Character Manager
  useEffect(() => {
    if (initialCharacterId && characters.length > 0) {
      const found = characters.find((c) => c.id === initialCharacterId);
      if (found) {
        setSelectedCharacterId(found.id);
        setCharacterImagePath(found.image_path);
        setCharacterDesc(found.description_en || found.description_ru || found.display_name);
      }
      onConsumeInitialCharacter?.();
    }
  }, [initialCharacterId, characters, onConsumeInitialCharacter]);

  // Load & inspect source video
  const loadSourceVideo = useCallback(
    async (path: string) => {
      if (!path) return;
      setSourcePath(path);
      setResultPath(null);
      setMaskPreviewPath(null);
      setPreviewingSegmentPath(null);
      setLastCompletedBatch(null);
      setRunError(null);
      setPreviewTab("original");
      setStartSec(0);
      handleClearMaskEdits();
      setIsInspecting(true);
      try {
        const info = await inspectVideoForSwap(workspacePath, path);
        setSourceInfo(info);
        setMegapixels(info.limits.default_megapixels);
        const total = info.duration_sec ?? info.limits.default_duration_sec;
        // Unlock full video duration right away!
        setDurationSec(Math.max(1, Math.round(total * 2) / 2));
        setPreserveAudio(info.has_audio);
      } catch (err) {
        setSourceInfo(null);
        onNotify?.(t("video.charSwap.errReadVideo", { err: String(err) }), "error");
      } finally {
        setIsInspecting(false);
      }
    },
    [workspacePath, onNotify]
  );

  // Consume initial source video sent from Gallery / Lightbox / Result Preview
  useEffect(() => {
    if (initialSourcePath && initialSourcePath.trim()) {
      loadSourceVideo(initialSourcePath.trim());
      onConsumeInitialSource?.();
    }
  }, [initialSourcePath, loadSourceVideo, onConsumeInitialSource]);

  // Elapsed timer for non-batch jobs (first frame / mask preview)
  useEffect(() => {
    if (!isBusy) {
      setElapsedSec(0);
      return;
    }
    const started = Date.now();
    const id = window.setInterval(() => {
      setElapsedSec(Math.floor((Date.now() - started) / 1000));
    }, 1000);
    return () => window.clearInterval(id);
  }, [isBusy]);

  // Listen to install-progress while installing module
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

  // Listen to batch progress telemetry (`charswap-batch-progress`)
  useEffect(() => {
    let cancelled = false;
    let unBatch: (() => void) | null = null;
    onCharSwapBatchProgress((payload) => {
      if (!activeJobRef.current || payload.job_id !== activeJobRef.current) return;
      setBatchProgress(payload);
      setProgressPhase(payload.phase || t("video.charSwap.phaseProcessing"));
      setProgressPercent(Math.min(100, Math.max(0, Math.round(payload.overall_percent))));
      if (payload.status === "awaiting_checkpoint") {
        const firstDone = payload.segments.find((s) => s.status === "done" && s.output_path);
        if (firstDone?.output_path) {
          setPreviewingSegmentPath(firstDone.output_path);
          setProgressCollapsed(true);
        }
      } else if (payload.status === "completed") {
        setLastCompletedBatch(payload);
        setBatchProgress(null);
        setPreviewingSegmentPath(null);
        activeJobRef.current = null;
        setActiveJobId(null);
        setActiveJobKind(null);
        if (payload.final_output_path) {
          setResultPath(payload.final_output_path);
          setPreviewTab("split");
        }
        onNotify?.(payload.phase || t("video.charSwap.notifyDone"), "success");
      } else if (payload.status === "cancelled") {
        setBatchProgress(null);
        activeJobRef.current = null;
        setActiveJobId(null);
        setActiveJobKind(null);
        onNotify?.(t("video.charSwap.notifyCancelled"), "info");
      } else if (payload.status === "failed") {
        setBatchProgress(null);
        activeJobRef.current = null;
        setActiveJobId(null);
        setActiveJobKind(null);
        setRunError(payload.error || t("video.charSwap.errSwap"));
        onNotify?.(t("video.charSwap.notifyErr", { err: payload.error || t("video.charSwap.errGeneric") }), "error");
      }
    }).then((fn) => {
      if (cancelled) {
        fn();
      } else {
        unBatch = fn;
      }
    });

    return () => {
      cancelled = true;
      unBatch?.();
    };
  }, [onNotify]);

  // Listen to ComfyUI generation progress / complete / error for first-frame & mask preview jobs
  useEffect(() => {
    let cancelled = false;
    let unProg: (() => void) | null = null;
    let unComp: (() => void) | null = null;
    let unErr: (() => void) | null = null;

    onGenerationProgress((p) => {
      if (!activeJobRef.current || p.job_id !== activeJobRef.current) return;
      if (activeKindRef.current === "swap") return; // handled by charswap-batch-progress
      setProgressPhase(p.phase || t("video.charSwap.phaseProcessing"));
      if (typeof p.percent === "number") {
        setProgressPercent(Math.min(99, Math.max(0, Math.round(p.percent))));
      }
    }).then((fn) => {
      if (cancelled) fn();
      else unProg = fn;
    });

    onGenerationComplete((p) => {
      if (!activeJobRef.current || p.job_id !== activeJobRef.current) return;
      const kind = activeKindRef.current;
      if (kind === "swap") return; // handled by charswap-batch-progress
      const outPath = p.output_path || null;
      activeJobRef.current = null;
      setActiveJobId(null);
      setActiveJobKind(null);
      setProgressPercent(100);
      setProgressPhase(t("video.charSwap.statusDone"));

      if (kind === "first_frame") {
        if (outPath) {
          setFirstFramePath(outPath);
          setPreviewTab("first_frame");
          onNotify?.(t("video.charSwap.notifyFirstFrameReady"), "success");
        }
      } else if (kind === "mask") {
        if (outPath) {
          setMaskPreviewPath(outPath);
          setPreviewTab("mask");
          onNotify?.(t("video.charSwap.notifyMaskReady"), "success");
        }
      }
    }).then((fn) => {
      if (cancelled) fn();
      else unComp = fn;
    });

    onGenerationError((p) => {
      if (!activeJobRef.current || p.job_id !== activeJobRef.current) return;
      if (activeKindRef.current === "swap") return;
      activeJobRef.current = null;
      setActiveJobId(null);
      setActiveJobKind(null);
      setRunError(p.error || t("video.charSwap.errTask"));
      onNotify?.(t("video.charSwap.notifyErr", { err: p.error || "" }), "error");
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

  // Drag handler for interactive Before / After split-slider
  useEffect(() => {
    if (!isDraggingSplit) return;
    const onMove = (e: MouseEvent) => {
      const rect = splitContainerRef.current?.getBoundingClientRect();
      if (!rect || rect.width <= 0) return;
      const pct = ((e.clientX - rect.left) / rect.width) * 100;
      setSplitPercent(Math.max(4, Math.min(96, pct)));
    };
    const onUp = () => setIsDraggingSplit(false);
    window.addEventListener("mousemove", onMove);
    window.addEventListener("mouseup", onUp);
    return () => {
      window.removeEventListener("mousemove", onMove);
      window.removeEventListener("mouseup", onUp);
    };
  }, [isDraggingSplit]);

  // 1-click module install
  const handleInstallModule = async () => {
    setInstallError(null);
    setIsDownloadingModule(true);
    setDownloadPercent(2);
    setDownloadLabel(t("video.charSwap.downloadPrep"));
    try {
      await downloadSingleComponent(workspacePath, "video_character_swap");
      onInstalledChange(true);
      onNotify?.(t("video.charSwap.downloadRestart"), "info");
      if (onRestartComfy) {
        await onRestartComfy();
      }
      onNotify?.(t("video.charSwap.downloadReady"), "success");
    } catch (err) {
      setInstallError(String(err));
      onNotify?.(t("video.charSwap.downloadErr", { err: String(err) }), "error");
    } finally {
      setIsDownloadingModule(false);
    }
  };

  // Pickers
  const handlePickDiskVideo = async () => {
    const picked = await pickVideoFile();
    if (picked) await loadSourceVideo(picked);
  };

  const handleOpenGalleryPicker = (target: "video" | "character" | "first_frame") => {
    setGalleryPickerTarget(target);
  };

  const handlePickCharacterImage = async () => {
    const picked = await pickImageFile();
    if (picked) {
      setSelectedCharacterId(null);
      setCharacterImagePath(picked);
    }
  };

  const handleSelectSavedCharacter = (card: CharacterCard) => {
    setSelectedCharacterId(card.id);
    setCharacterImagePath(card.image_path);
    setCharacterDesc(card.description_en || card.description_ru || card.display_name);
  };

  const handlePickFirstFrame = async () => {
    const picked = await pickImageFile();
    if (picked) setFirstFramePath(picked);
  };

  // Auto-generate pose-locked First Frame
  const handleAutoFirstFrame = async () => {
    if (!sourcePath || !characterImagePath || isBusy) return;
    setRunError(null);
    setProgressPercent(3);
    setProgressPhase(t("video.charSwap.phaseFirstFrame"));
    setActiveJobKind("first_frame");
    try {
      const jobId = await generateSwapFirstFrame({
        workspace_path: workspacePath,
        source_video_path: sourcePath,
        start_sec: startSec,
        character_image_path: characterImagePath,
        character_description: characterDesc.trim() || null,
        scene_description: sceneDescription.trim() || null,
        swap_scope: swapScope,
        seed: null,
      });
      activeJobRef.current = jobId;
      setActiveJobId(jobId);
    } catch (err) {
      setActiveJobKind(null);
      setRunError(String(err));
      onNotify?.(String(err), "error");
    }
  };

  // Fast ~5s Mask / Mannequin preview (covers 1st segment up to chunkSec so it stays fast!)
  const handlePreviewMask = async () => {
    if (!sourcePath || isBusy) return;
    setRunError(null);
    setProgressPercent(5);
    setProgressPhase(t("video.charSwap.phaseMaskSearch"));
    setActiveJobKind("mask");
    try {
      const previewDur = Math.min(durationSec, Math.max(4, chunkSec));
      const jobId = await previewCharacterSwapMask({
        workspace_path: workspacePath,
        source_video_path: sourcePath,
        megapixels,
        start_sec: startSec,
        duration_sec: previewDur,
        sam_threshold: samThreshold,
        track_hands: extraPrompt === "hand",
        blur,
        mask_input: buildMaskInput(),
      });
      activeJobRef.current = jobId;
      setActiveJobId(jobId);
    } catch (err) {
      setActiveJobKind(null);
      setRunError(String(err));
      onNotify?.(String(err), "error");
    }
  };

  // Full Character Swap (auto-chunks seamlessly if durationSec > chunkSec)
  const handleRunSwap = async () => {
    if (!sourcePath || !characterImagePath || isBusy) return;
    setRunError(null);
    setResultPath(null);
    setPreviewingSegmentPath(null);
    setProgressCollapsed(false);
    setMaskTool("view");
    setProgressPercent(2);
    setProgressPhase(t("video.charSwap.phaseSwapPrep"));
    setActiveJobKind("swap");
    try {
      const jobId = await runCharacterSwap({
        workspace_path: workspacePath,
        source_video_path: sourcePath,
        character_image_path: characterImagePath,
        first_frame_path: firstFramePath,
        megapixels,
        start_sec: startSec,
        duration_sec: durationSec,
        sam_threshold: samThreshold,
        track_hands: extraPrompt === "hand",
        headroom,
        blur,
        grow,
        mask_mode: maskMode,
        preserve_audio: preserveAudio,
        character_description: characterDesc.trim() || null,
        scene_description: sceneDescription.trim() || null,
        steps,
        seed: null,
        mask_input: buildMaskInput(),
        swap_scope: swapScope,
        swap_method: swapMethod,
        enable_codecopsd: isCodecOpsdInstalled && enableCodecopsd,
        pause_after_first_segment: plannedSegmentsCount > 1 && pauseAfterFirst,
      });
      activeJobRef.current = jobId;
      setActiveJobId(jobId);
    } catch (err) {
      setActiveJobKind(null);
      setRunError(String(err));
      onNotify?.(String(err), "error");
    }
  };

  // Re-render a single segment from the completed batch
  const handleRerenderSegment = async (seg: CharSwapSegmentState) => {
    if (!lastCompletedBatch || isBusy) return;
    setRunError(null);
    setProgressCollapsed(false);
    setActiveJobKind("swap");
    setProgressPhase(t("video.charSwap.phaseRetrySeg", { idx: seg.index }));
    try {
      const jobId = await rerenderCharacterSwapSegment(
        workspacePath,
        lastCompletedBatch.batch_id,
        seg.index,
        null
      );
      activeJobRef.current = jobId;
      setActiveJobId(jobId);
    } catch (err) {
      setActiveJobKind(null);
      setRunError(String(err));
      onNotify?.(String(err), "error");
    }
  };

  const handleStopJob = async () => {
    if (batchProgress) {
      await controlCharacterSwapBatch(batchProgress.batch_id, "cancel");
    } else {
      await interruptGeneration();
    }
    activeJobRef.current = null;
    setActiveJobId(null);
    setActiveJobKind(null);
    setBatchProgress(null);
    setProgressPhase(t("video.charSwap.phaseStopped"));
    onNotify?.(t("video.charSwap.notifyStopped"), "info");
  };

  // Synchronized playback controls
  const togglePlay = () => {
    if (previewTab === "split") {
      const v1 = splitOrigVideoRef.current;
      const v2 = splitResVideoRef.current;
      if (!v1 || !v2) return;
      if (v1.paused) {
        v1.currentTime = startSec + v2.currentTime;
        v1.play().catch(() => {});
        v2.play().catch(() => {});
        setIsPlaying(true);
      } else {
        v1.pause();
        v2.pause();
        setIsPlaying(false);
      }
      return;
    }
    const v = primaryVideoRef.current;
    if (!v) return;
    if (v.paused) {
      v.play().catch(() => {});
      setIsPlaying(true);
    } else {
      v.pause();
      setIsPlaying(false);
    }
  };

  const handleSeek = (t: number) => {
    setCurrentTime(t);
    if (previewTab === "split") {
      if (splitResVideoRef.current) splitResVideoRef.current.currentTime = t;
      if (splitOrigVideoRef.current) splitOrigVideoRef.current.currentTime = startSec + t;
    } else if (primaryVideoRef.current) {
      primaryVideoRef.current.currentTime = t;
    }
  };

  // Onboarding screen if module is not installed yet
  if (!isInstalled) {
    return (
      <div className="flex-1 flex items-center justify-center p-6 overflow-y-auto">
        <div className="max-w-xl w-full rounded-2xl bg-brand-card border border-brand-border p-6 space-y-5 shadow-xl">
          <div className="flex items-start gap-4">
            <div className="w-12 h-12 rounded-xl bg-brand-accent/15 border border-brand-accent/30 flex items-center justify-center shrink-0">
              <UserCheck className="w-6 h-6 text-brand-accent" />
            </div>
            <div>
              <h2 className="text-lg font-bold text-brand-text">{t("video.charSwap.installTitle")}</h2>
              <p className="text-xs text-brand-muted mt-1 leading-relaxed">
                {t("video.charSwap.installDesc")}
                </p>
            </div>
          </div>

          <div className="rounded-xl bg-brand-surface/70 border border-brand-border p-4 space-y-2 text-xs text-brand-muted">
            <div className="flex items-center justify-between">
              <span>{t("video.charSwap.installModName")}</span>
              <span className="font-semibold text-brand-text">{t("video.charSwap.installModSize")}</span>
            </div>
            <div className="text-[11px] opacity-80">
              {t("video.charSwap.installModNote")}
            </div>
          </div>

          {installError && (
            <div className="rounded-xl bg-red-500/10 border border-red-500/30 p-3 text-xs text-red-400 flex items-start gap-2">
              <AlertTriangle className="w-4 h-4 shrink-0 mt-0.5" />
              <span>{installError}</span>
            </div>
          )}

          {isDownloadingModule ? (
            <div className="space-y-2">
              <div className="flex items-center justify-between text-xs">
                <span className="text-brand-text flex items-center gap-2">
                  <Loader2 className="w-3.5 h-3.5 animate-spin text-brand-accent" />
                  {downloadLabel || t("video.charSwap.installingFallback")}
                </span>
                <span className="font-mono text-brand-accent">{downloadPercent}%</span>
              </div>
              <div className="h-2 rounded-full bg-brand-surface overflow-hidden">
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
              className="w-full py-3 rounded-xl bg-brand-accent hover:bg-brand-accent-hover text-black font-bold text-sm flex items-center justify-center gap-2 transition-colors cursor-pointer"
            >
              <Download className="w-4 h-4" />
              {t("video.charSwap.installBtn")}
            </button>
          )}
        </div>
      </div>
    );
  }

  const activePreviewSrc = previewingSegmentPath
    ? convertFileSrc(previewingSegmentPath)
    : previewTab === "mask" && maskPreviewPath
    ? convertFileSrc(maskPreviewPath)
    : previewTab === "result" && resultPath
    ? convertFileSrc(resultPath)
    : sourcePath
    ? convertFileSrc(sourcePath)
    : "";

  const sourceLowMpNotice =
    sourceInfo && megapixels >= 0.9 && sourceInfo.megapixels > 0 && sourceInfo.megapixels < 0.95;

  const showMaskToolsBar =
    Boolean(sourcePath) &&
    !previewingSegmentPath &&
    swapMethod === "mask" &&
    (previewTab === "original" || previewTab === "mask");

  return (
    <div className="flex-1 min-h-0 flex flex-col lg:flex-row gap-4 p-4 overflow-hidden">
      {/* LEFT COLUMN: Independently scrollable 5-step controls + sticky launch footer */}
      <div className="w-full lg:w-[410px] xl:w-[440px] shrink-0 min-h-0 flex flex-col overflow-hidden">
        <div className="flex-1 min-h-0 overflow-y-auto pr-1.5 space-y-3 pb-2">
          {/* Step 1: Source video & unlocked full-duration trim */}
          <div className="rounded-xl bg-brand-card border border-brand-border p-3.5 space-y-3">
            <div className="flex items-center justify-between">
              <span className="text-xs font-bold uppercase tracking-wide text-brand-text flex items-center gap-1.5">
                <Film className="w-3.5 h-3.5 text-brand-accent" />
                {t("video.charSwap.step1Heading")}
              </span>
              {sourceInfo && (
                <span className="text-[11px] text-brand-muted font-mono">
                  {sourceInfo.width}×{sourceInfo.height} · {Math.round(sourceInfo.fps)} fps ·{" "}
                  {formatTimeSec(sourceInfo.duration_sec)}
                </span>
              )}
            </div>

            <div className="grid grid-cols-2 gap-2">
              <button
                type="button"
                disabled={isBusy}
                onClick={handlePickDiskVideo}
                className="py-2 px-3 rounded-lg bg-brand-surface hover:bg-brand-border/60 border border-brand-border text-xs font-medium text-brand-text flex items-center justify-center gap-1.5 transition-colors cursor-pointer disabled:opacity-50"
              >
                <Upload className="w-3.5 h-3.5 text-brand-accent" />
                {t("video.charSwap.pickFile")}
              </button>
              <button
                type="button"
                disabled={isBusy}
                onClick={() => handleOpenGalleryPicker("video")}
                className="py-2 px-3 rounded-lg bg-brand-surface hover:bg-brand-border/60 border border-brand-border text-xs font-medium text-brand-text flex items-center justify-center gap-1.5 transition-colors cursor-pointer disabled:opacity-50"
              >
                <FolderOpen className="w-3.5 h-3.5 text-brand-accent" />
                {t("video.charSwap.fromGallery")}
              </button>
            </div>

            {sourcePath && (
              <div className="text-[11px] text-brand-muted truncate flex items-center gap-1.5 bg-brand-surface/60 rounded-lg px-2.5 py-1.5 border border-brand-border/60">
                {isInspecting ? (
                  <Loader2 className="w-3 h-3 animate-spin text-brand-accent shrink-0" />
                ) : (
                  <CheckCircle2 className="w-3 h-3 text-emerald-400 shrink-0" />
                )}
                <span className="truncate">{getFileName(sourcePath)}</span>
              </div>
            )}

            {sourcePath && (
              <div className="space-y-2.5 pt-1">
                {totalVideoDuration > 1 && (
                  <div className="space-y-1">
                    <div className="flex justify-between text-[11px]">
                      <span className="text-brand-muted">{t("video.charSwap.startSecLabel")}</span>
                      <span className="font-mono text-brand-text">{t("video.charSwap.secVal", { s: startSec.toFixed(1) })}</span>
                    </div>
                    <input
                      type="range"
                      min={0}
                      max={Math.max(0, totalVideoDuration - 1)}
                      step={0.5}
                      value={startSec}
                      disabled={isBusy}
                      onChange={(e) => setStartSec(parseFloat(e.target.value))}
                      className="w-full accent-brand-accent cursor-pointer"
                    />
                  </div>
                )}

                <div className="space-y-1">
                  <div className="flex justify-between text-[11px]">
                    <span className="text-brand-muted">{t("video.charSwap.durationLabel")}</span>
                    <span className="font-mono text-brand-text">
                      {t("video.charSwap.secVal", { s: durationSec.toFixed(1) })}
                      {totalVideoDuration > 0 && (
                        <span className="text-brand-muted">
                          {" "}
                          {t("video.charSwap.ofTotalSec", { s: totalVideoDuration.toFixed(1) })}
                        </span>
                      )}
                    </span>
                  </div>
                  <input
                    type="range"
                    min={1}
                    max={Math.max(1, maxSelectableDuration)}
                    step={0.5}
                    value={durationSec}
                    disabled={isBusy}
                    onChange={(e) => setDurationSec(parseFloat(e.target.value))}
                    className="w-full accent-brand-accent cursor-pointer"
                  />
                </div>

                {/* Multi-segment info pill & Smart Gate toggle */}
                {plannedSegmentsCount > 1 && (
                  <div className="rounded-lg bg-brand-accent/10 border border-brand-accent/30 p-2.5 space-y-2">
                    <div className="text-[11px] text-brand-text leading-snug">
                      <span className="font-semibold text-brand-accent">{t("video.charSwap.longVideoLabel")}</span>{" "}
                      {t("video.charSwap.longVideoDesc", { count: plannedSegmentsCount, chunk: chunkSec.toFixed(1) })}
                    </div>
                    <label className="flex items-center justify-between gap-2 text-[11px] text-brand-text cursor-pointer pt-1 border-t border-brand-accent/20">
                      <span>{t("video.charSwap.pauseFirstSeg")}</span>
                      <input
                        type="checkbox"
                        checked={pauseAfterFirst}
                        disabled={isBusy}
                        onChange={(e) => handleTogglePauseAfterFirst(e.target.checked)}
                        className="accent-brand-accent cursor-pointer"
                      />
                    </label>
                  </div>
                )}

                <div className={`grid ${!isNvidia ? "grid-cols-3" : "grid-cols-2"} gap-1.5`}>
                  {!isNvidia && (
                    <button
                      type="button"
                      disabled={isBusy}
                      onClick={() => setMegapixels(0.4)}
                      className={`py-1.5 px-2 rounded-lg text-[11px] font-semibold border transition-colors cursor-pointer ${
                        megapixels <= 0.45
                          ? "bg-brand-accent/15 border-brand-accent text-brand-accent"
                          : "bg-brand-surface border-brand-border text-brand-muted hover:text-brand-text"
                      }`}
                    >
                      {t("video.charSwap.res04")}
                    </button>
                  )}
                  <button
                    type="button"
                    disabled={isBusy}
                    onClick={() => setMegapixels(0.6)}
                    className={`py-1.5 px-2 rounded-lg text-[11px] font-semibold border transition-colors cursor-pointer ${
                      megapixels > 0.45 && megapixels < 0.9
                        ? "bg-brand-accent/15 border-brand-accent text-brand-accent"
                        : "bg-brand-surface border-brand-border text-brand-muted hover:text-brand-text"
                    }`}
                  >
                    {t("video.charSwap.res06")}
                  </button>
                  <button
                    type="button"
                    disabled={isBusy}
                    onClick={() => setMegapixels(1.0)}
                    className={`py-1.5 px-2 rounded-lg text-[11px] font-semibold border transition-colors cursor-pointer ${
                      megapixels >= 0.9
                        ? "bg-brand-accent/15 border-brand-accent text-brand-accent"
                        : "bg-brand-surface border-brand-border text-brand-muted hover:text-brand-text"
                    }`}
                  >
                    {t("video.charSwap.res10")}
                  </button>
                </div>

                {sourceLowMpNotice && (
                  <div className="text-[11px] text-amber-400 bg-amber-500/10 border border-amber-500/25 rounded-lg px-2.5 py-1.5">
                    {t("video.charSwap.nativeResHint", { w: sourceInfo.width, h: sourceInfo.height, mp: sourceInfo.megapixels })}
                  </div>
                )}
              </div>
            )}
          </div>

          {/* Step 2: Target character */}
          <div className="rounded-xl bg-brand-card border border-brand-border p-3.5 space-y-2.5">
            <div className="flex items-center justify-between gap-2">
              <span className="text-xs font-bold uppercase tracking-wide text-brand-text flex items-center gap-1.5">
                <Users className="w-3.5 h-3.5 text-brand-accent" />
                {t("video.charSwap.step2Heading")}
              </span>
              <div className="flex items-center gap-2.5">
                <button
                  type="button"
                  disabled={isBusy}
                  onClick={() => handleOpenGalleryPicker("character")}
                  className="text-[11px] text-brand-accent hover:underline cursor-pointer disabled:opacity-50"
                >
                  {t("video.charSwap.fromGallery")}
                </button>
                <button
                  type="button"
                  disabled={isBusy}
                  onClick={handlePickCharacterImage}
                  className="text-[11px] text-brand-muted hover:text-brand-text hover:underline cursor-pointer disabled:opacity-50"
                >
                  {t("video.charSwap.fromDisk")}
                </button>
              </div>
            </div>

            {characters.length > 0 && (
              <div className="flex gap-2 overflow-x-auto pb-1">
                {characters.map((c) => {
                  const selected = selectedCharacterId === c.id;
                  return (
                    <button
                      key={c.id}
                      type="button"
                      disabled={isBusy}
                      onClick={() => handleSelectSavedCharacter(c)}
                      className={`shrink-0 w-16 flex flex-col items-center gap-1 p-1 rounded-lg border transition-colors cursor-pointer ${
                        selected
                          ? "border-brand-accent bg-brand-accent/15"
                          : "border-brand-border bg-brand-surface hover:border-brand-muted"
                      }`}
                    >
                      <img
                        src={convertFileSrc(c.image_path)}
                        alt={c.display_name}
                        className="w-12 h-12 rounded object-cover"
                      />
                      <span className="text-[10px] text-brand-text truncate w-full text-center">
                        {c.display_name}
                      </span>
                    </button>
                  );
                })}
              </div>
            )}

            {characterImagePath ? (
              <div className="flex items-center gap-2.5 bg-brand-surface/70 rounded-lg p-2 border border-brand-border">
                <img
                  src={convertFileSrc(characterImagePath)}
                  alt={t("video.charSwap.charAlt")}
                  className="w-12 h-12 rounded-lg object-cover border border-brand-border shrink-0"
                />
                <div className="min-w-0 flex-1">
                  <div className="text-xs font-semibold text-brand-text truncate">
                    {selectedCharacterId
                      ? characters.find((c) => c.id === selectedCharacterId)?.display_name ||
                        getFileName(characterImagePath)
                      : getFileName(characterImagePath)}
                  </div>
                  <input
                    type="text"
                    value={characterDesc}
                    disabled={isBusy}
                    onChange={(e) => setCharacterDesc(e.target.value)}
                    placeholder={t("video.charSwap.charHintPlaceholder")}
                    className="mt-1 w-full bg-brand-card border border-brand-border rounded px-2 py-1 text-[11px] text-brand-text placeholder:text-brand-muted/70 focus:outline-none focus:border-brand-accent"
                  />
                </div>
                <button
                  type="button"
                  disabled={isBusy}
                  onClick={() => {
                    setSelectedCharacterId(null);
                    setCharacterImagePath("");
                    setCharacterDesc("");
                  }}
                  className="p-1 text-brand-muted hover:text-red-400 cursor-pointer"
                  title={t("video.charSwap.clearCharTip")}
                >
                  <X className="w-3.5 h-3.5" />
                </button>
              </div>
            ) : characters.length === 0 ? (
              <button
                type="button"
                disabled={isBusy}
                onClick={handlePickCharacterImage}
                className="w-full py-2.5 rounded-lg border border-dashed border-brand-border hover:border-brand-accent/70 bg-brand-surface/40 text-xs text-brand-muted hover:text-brand-text flex items-center justify-center gap-2 transition-colors cursor-pointer"
              >
                <ImageIcon className="w-4 h-4 text-brand-accent" />
                {t("video.charSwap.uploadCharTitle")}
              </button>
            ) : (
              <div className="text-[11px] text-brand-muted">
                {t("video.charSwap.uploadCharSub")}
              </div>
            )}

            {/* Swap scope toggle: Full character (body + outfit) vs Face only */}
            <div className="space-y-1 pt-1">
              <div className="text-[11px] text-brand-muted">{t("video.charSwap.whatToSwap")}</div>
              <div className="grid grid-cols-2 gap-1.5">
                <button
                  type="button"
                  disabled={isBusy}
                  onClick={() => setSwapScope("full")}
                  className={`py-1.5 px-2 rounded-lg text-[11px] font-semibold border transition-colors cursor-pointer ${
                    swapScope === "full"
                      ? "bg-brand-accent/15 border-brand-accent text-brand-accent"
                      : "bg-brand-surface border-brand-border text-brand-muted hover:text-brand-text"
                  }`}
                  title={t("video.charSwap.modeFullTip")}
                >
                  {t("video.charSwap.modeFull")}
                </button>
                <button
                  type="button"
                  disabled={isBusy}
                  onClick={() => setSwapScope("face")}
                  className={`py-1.5 px-2 rounded-lg text-[11px] font-semibold border transition-colors cursor-pointer ${
                    swapScope === "face"
                      ? "bg-brand-accent/15 border-brand-accent text-brand-accent"
                      : "bg-brand-surface border-brand-border text-brand-muted hover:text-brand-text"
                  }`}
                  title={t("video.charSwap.modeFaceTip")}
                >
                  {t("video.charSwap.modeFace")}
                </button>
              </div>
            </div>

            {/* Swap method toggle: Mask (SAM 3.1 + mannequin) vs Maskless Ref2VA LoRA (fine details) */}
            <div className="space-y-1.5 pt-1">
              <div className="text-[11px] text-brand-muted">{t("video.charSwap.swapMethod")}</div>
              <div className="grid grid-cols-2 gap-1.5">
                <button
                  type="button"
                  disabled={isBusy}
                  onClick={() => setSwapMethod("mask")}
                  className={`py-1.5 px-2 rounded-lg text-[11px] font-semibold border transition-colors cursor-pointer ${
                    swapMethod === "mask"
                      ? "bg-brand-accent/15 border-brand-accent text-brand-accent"
                      : "bg-brand-surface border-brand-border text-brand-muted hover:text-brand-text"
                  }`}
                  title={t("video.charSwap.methodMaskTip")}
                >
                  {t("video.charSwap.methodMask")}
                </button>
                <button
                  type="button"
                  disabled={isBusy}
                  onClick={() => setSwapMethod("ref2va_lora")}
                  className={`py-1.5 px-2 rounded-lg text-[11px] font-semibold border transition-colors cursor-pointer ${
                    swapMethod === "ref2va_lora"
                      ? "bg-brand-accent/15 border-brand-accent text-brand-accent"
                      : "bg-brand-surface border-brand-border text-brand-muted hover:text-brand-text"
                  }`}
                  title={t("video.charSwap.methodLoraTip")}
                >
                  {t("video.charSwap.methodLora")}
                </button>
              </div>
              {swapMethod === "ref2va_lora" && !isSwapLoraInstalled && (
                <div className="flex items-center justify-between gap-2 p-2 rounded-lg bg-brand-surface border border-brand-accent/40 text-[11px]">
                  <span className="text-brand-muted leading-snug">
                    {t("video.charSwap.needSwapLora")}
                  </span>
                  <button
                    type="button"
                    disabled={isDownloadingSwapLora || isBusy}
                    onClick={handleDownloadSwapLora}
                    className="px-2.5 py-1 rounded-md bg-brand-accent hover:bg-brand-accent-hover text-black font-bold text-[11px] shrink-0 cursor-pointer disabled:opacity-50"
                  >
                    {isDownloadingSwapLora ? t("video.charSwap.downloading") : t("video.charSwap.download")}
                  </button>
                </div>
              )}
              {swapMethod === "ref2va_lora" && isSwapLoraInstalled && (
                <p className="text-[10px] text-brand-muted leading-snug">
                  {t("video.charSwap.loraInfoNote")}
                </p>
              )}
            </div>
          </div>

          {/* Step 3 & Step 4: Only shown in mask mode */}
          {swapMethod === "mask" && (
          <>
          {/* Step 3: First Frame (optional) */}
          <div className="rounded-xl bg-brand-card border border-brand-border p-3.5 space-y-2.5">
            <div className="flex items-center justify-between">
              <span className="text-xs font-bold uppercase tracking-wide text-brand-text flex items-center gap-1.5">
                <Wand2 className="w-3.5 h-3.5 text-brand-accent" />
                {t("video.charSwap.step3Heading")}
              </span>
              <span className="text-[10px] px-1.5 py-0.5 rounded bg-brand-surface border border-brand-border text-brand-muted font-medium">
                {t("video.charSwap.optionalBadge")}
              </span>
            </div>
            <p className="text-[11px] text-brand-muted leading-snug">
              {t("video.charSwap.step3Hint")}
                          </p>

            {firstFramePath ? (
              <div className="flex items-center gap-2.5 bg-brand-surface/70 rounded-lg p-2 border border-brand-border">
                <button
                  type="button"
                  onClick={() => {
                    setPreviewingSegmentPath(null);
                    setPreviewTab("first_frame");
                  }}
                  className="shrink-0 rounded overflow-hidden border border-brand-border hover:border-brand-accent transition-colors cursor-pointer"
                  title={t("video.charSwap.showFirstFrameTip")}
                >
                  <img
                    src={convertFileSrc(firstFramePath)}
                    alt={t("video.charSwap.firstFrameAlt")}
                    className="w-16 h-12 object-cover"
                  />
                </button>
                <div className="min-w-0 flex-1">
                  <div className="text-xs font-medium text-brand-text truncate">
                    {getFileName(firstFramePath)}
                  </div>
                  <button
                    type="button"
                    onClick={() => {
                      setPreviewingSegmentPath(null);
                      setPreviewTab("first_frame");
                    }}
                    className="text-[10px] text-emerald-400 hover:underline cursor-pointer"
                  >
                    {t("video.charSwap.firstFrameReady")}
                  </button>
                </div>
                <button
                  type="button"
                  disabled={isActionLocked || !sourcePath || !characterImagePath}
                  onClick={handleAutoFirstFrame}
                  className="p-1.5 text-brand-muted hover:text-brand-accent cursor-pointer disabled:opacity-40"
                  title={
                    isOtherBusy
                      ? t("video.charSwap.busyTip")
                      : t("video.charSwap.regenFirstFrameTip")
                  }
                >
                  <RefreshCw className="w-3.5 h-3.5" />
                </button>
                <button
                  type="button"
                  disabled={isBusy}
                  onClick={() => {
                    setFirstFramePath(null);
                    if (previewTab === "first_frame") setPreviewTab("original");
                  }}
                  className="p-1.5 text-brand-muted hover:text-red-400 cursor-pointer"
                  title={t("video.charSwap.removeFirstFrameTip")}
                >
                  <Trash2 className="w-3.5 h-3.5" />
                </button>
              </div>
            ) : (
              <div className="space-y-1.5">
                <button
                  type="button"
                  disabled={isActionLocked || !sourcePath || !characterImagePath}
                  onClick={handleAutoFirstFrame}
                  title={
                    isOtherBusy
                      ? t("video.charSwap.busyTip")
                      : undefined
                  }
                  className="w-full py-2 px-2.5 rounded-lg bg-brand-accent/15 hover:bg-brand-accent/25 border border-brand-accent/40 text-xs font-semibold text-brand-accent flex items-center justify-center gap-1.5 transition-colors cursor-pointer disabled:opacity-40 disabled:cursor-not-allowed"
                >
                  <Sparkles className="w-3.5 h-3.5" />
                  {t("video.charSwap.createAutoBtn")}
                </button>
                <div className="grid grid-cols-2 gap-1.5">
                  <button
                    type="button"
                    disabled={isBusy}
                    onClick={() => handleOpenGalleryPicker("first_frame")}
                    className="py-1.5 px-2 rounded-lg bg-brand-surface hover:bg-brand-border/60 border border-brand-border text-[11px] font-medium text-brand-text flex items-center justify-center gap-1.5 transition-colors cursor-pointer disabled:opacity-40"
                  >
                    <FolderOpen className="w-3 h-3 text-brand-accent" />
                    {t("video.charSwap.fromGallery")}
                  </button>
                  <button
                    type="button"
                    disabled={isBusy}
                    onClick={handlePickFirstFrame}
                    className="py-1.5 px-2 rounded-lg bg-brand-surface hover:bg-brand-border/60 border border-brand-border text-[11px] font-medium text-brand-text flex items-center justify-center gap-1.5 transition-colors cursor-pointer disabled:opacity-40"
                  >
                    <Upload className="w-3 h-3" />
                    {t("video.charSwap.fromDisk")}
                  </button>
                </div>
              </div>
            )}
          </div>

          {/* Step 4: Fast Mask Check + Full Collapsible Mask Settings */}
          <div className="rounded-xl bg-brand-card border border-brand-border p-3.5 space-y-2.5">
            <div className="flex items-center justify-between">
              <span className="text-xs font-bold uppercase tracking-wide text-brand-text flex items-center gap-1.5">
                <ScanFace className="w-3.5 h-3.5 text-brand-accent" />
                {t("video.charSwap.step4Heading")}
              </span>
              <button
                type="button"
                onClick={() => setAdvancedMaskOpen((v) => !v)}
                className="text-[11px] text-brand-muted hover:text-brand-text flex items-center gap-1 cursor-pointer"
              >
                <SlidersHorizontal className="w-3 h-3" />
                {t("video.charSwap.settingsBtn")}
                {advancedMaskOpen ? (
                  <ChevronUp className="w-3 h-3" />
                ) : (
                  <ChevronDown className="w-3 h-3" />
                )}
              </button>
            </div>

            <button
              type="button"
              disabled={isActionLocked || !sourcePath}
              onClick={handlePreviewMask}
              title={
                isOtherBusy
                  ? t("video.charSwap.busyTip")
                  : undefined
              }
              className="w-full py-2 px-3 rounded-lg bg-brand-surface hover:bg-brand-border/60 border border-brand-border text-xs font-semibold text-brand-text flex items-center justify-center gap-2 transition-colors cursor-pointer disabled:opacity-40 disabled:cursor-not-allowed"
            >
              <ScanFace className="w-3.5 h-3.5 text-brand-accent" />
              {t("video.charSwap.verifyMaskBtn")}
            </button>

            {advancedMaskOpen && (
              <div className="space-y-3 pt-2 border-t border-brand-border/60">
                {/* Target object prompt */}
                <div className="space-y-1.5">
                  <div className="text-[11px] text-brand-muted">{t("video.charSwap.whoToFind")}</div>
                  <div className="flex flex-wrap gap-1">
                    {TARGET_PRESETS.map((p) => (
                      <button
                        key={p.value}
                        type="button"
                        disabled={isBusy}
                        onClick={() => setTargetPrompt(p.value)}
                        className={`px-2 py-1 rounded text-[10px] font-semibold border cursor-pointer ${
                          targetPrompt === p.value
                            ? "bg-brand-accent/15 border-brand-accent text-brand-accent"
                            : "bg-brand-surface border-brand-border text-brand-muted hover:text-brand-text"
                        }`}
                      >
                        {t(p.labelKey as any)}
                      </button>
                    ))}
                  </div>
                  <input
                    type="text"
                    value={targetPrompt}
                    disabled={isBusy}
                    onChange={(e) => setTargetPrompt(e.target.value)}
                    placeholder="person, woman in red, dog..."
                    className="w-full bg-brand-surface border border-brand-border rounded px-2 py-1 text-[11px] text-brand-text focus:outline-none focus:border-brand-accent"
                  />
                </div>

                {/* Number of people/objects */}
                <div className="space-y-1">
                  <div className="flex justify-between text-[11px]">
                    <span className="text-brand-muted">{t("video.charSwap.howManyPeople")}</span>
                    <span className="font-mono text-brand-text">
                      {peopleCount === 0 ? t("video.charSwap.allInFrame") : peopleCount}
                    </span>
                  </div>
                  <div className="grid grid-cols-4 gap-1">
                    {[
                      { label: "1", val: 1 },
                      { label: "2", val: 2 },
                      { label: "3", val: 3 },
                      { label: t("video.charSwap.allShort"), val: 0 },
                    ].map((o) => (
                      <button
                        key={o.val}
                        type="button"
                        disabled={isBusy}
                        onClick={() => setPeopleCount(o.val)}
                        className={`py-1 rounded text-[11px] font-semibold border cursor-pointer ${
                          peopleCount === o.val
                            ? "bg-brand-accent/15 border-brand-accent text-brand-accent"
                            : "bg-brand-surface border-brand-border text-brand-muted"
                        }`}
                      >
                        {o.label}
                      </button>
                    ))}
                  </div>
                </div>

                {/* Extra tracked part */}
                <div className="space-y-1">
                  <div className="text-[11px] text-brand-muted">{t("video.charSwap.extraParts")}</div>
                  <div className="grid grid-cols-4 gap-1">
                    {EXTRA_PRESETS.map((ex) => (
                      <button
                        key={ex.value || "off"}
                        type="button"
                        disabled={isBusy}
                        onClick={() => setExtraPrompt(ex.value)}
                        className={`py-1 px-1 rounded text-[10px] font-semibold border cursor-pointer truncate ${
                          extraPrompt === ex.value
                            ? "bg-brand-accent/15 border-brand-accent text-brand-accent"
                            : "bg-brand-surface border-brand-border text-brand-muted"
                        }`}
                      >
                        {t(ex.labelKey as any)}
                      </button>
                    ))}
                  </div>
                </div>

                {/* SAM threshold */}
                <div className="space-y-1">
                  <div className="flex justify-between text-[11px]">
                    <span className="text-brand-muted">{t("video.charSwap.sensitivity")}</span>
                    <span className="font-mono text-brand-text">{samThreshold.toFixed(2)}</span>
                  </div>
                  <input
                    type="range"
                    min={0.15}
                    max={0.55}
                    step={0.05}
                    value={samThreshold}
                    disabled={isBusy}
                    onChange={(e) => setSamThreshold(parseFloat(e.target.value))}
                    className="w-full accent-brand-accent cursor-pointer"
                  />
                </div>

                {/* Grow (px) */}
                <div className="space-y-1">
                  <div className="flex justify-between text-[11px]">
                    <span className="text-brand-muted">{t("video.charSwap.blendMargin")}</span>
                    <span className="font-mono text-brand-text">{grow} px</span>
                  </div>
                  <input
                    type="range"
                    min={0}
                    max={120}
                    step={8}
                    value={grow}
                    disabled={isBusy}
                    onChange={(e) => setGrow(parseInt(e.target.value, 10))}
                    className="w-full accent-brand-accent cursor-pointer"
                  />
                </div>

                {/* Headroom */}
                <div className="space-y-1">
                  <div className="flex justify-between text-[11px]">
                    <span className="text-brand-muted">{t("video.charSwap.headMargin")}</span>
                    <span className="font-mono text-brand-text">{Math.round(headroom * 100)}%</span>
                  </div>
                  <input
                    type="range"
                    min={0.05}
                    max={0.35}
                    step={0.05}
                    value={headroom}
                    disabled={isBusy}
                    onChange={(e) => setHeadroom(parseFloat(e.target.value))}
                    className="w-full accent-brand-accent cursor-pointer"
                  />
                </div>

                {/* Hold frames */}
                <div className="space-y-1">
                  <div className="flex justify-between text-[11px]">
                    <span className="text-brand-muted">{t("video.charSwap.occlusionHold")}</span>
                    <span className="font-mono text-brand-text">{t("video.charSwap.framesShort", { n: holdFrames })}</span>
                  </div>
                  <input
                    type="range"
                    min={0}
                    max={12}
                    step={1}
                    value={holdFrames}
                    disabled={isBusy}
                    onChange={(e) => setHoldFrames(parseInt(e.target.value, 10))}
                    className="w-full accent-brand-accent cursor-pointer"
                  />
                </div>

                {/* Blur */}
                <div className="space-y-1">
                  <div className="flex justify-between text-[11px]">
                    <span className="text-brand-muted">{t("video.charSwap.maskSoftness")}</span>
                    <span className="font-mono text-brand-text">{blur.toFixed(2)}</span>
                  </div>
                  <input
                    type="range"
                    min={0}
                    max={0.12}
                    step={0.01}
                    value={blur}
                    disabled={isBusy}
                    onChange={(e) => setBlur(parseFloat(e.target.value))}
                    className="w-full accent-brand-accent cursor-pointer"
                  />
                </div>

                {/* 3 Mask modes */}
                <div className="space-y-1">
                  <div className="text-[11px] text-brand-muted">{t("video.charSwap.inpaintMode")}</div>
                  <div className="grid grid-cols-3 gap-1">
                    {(
                      [
                        { id: "moving", label: t("video.charSwap.inpaintMoving") },
                        { id: "shot", label: t("video.charSwap.inpaintShot") },
                        { id: "whole", label: t("video.charSwap.inpaintWhole") },
                      ] as const
                    ).map((m) => (
                      <button
                        key={m.id}
                        type="button"
                        disabled={isBusy}
                        onClick={() => setMaskMode(m.id)}
                        className={`py-1.5 px-1.5 rounded-lg text-[10px] font-semibold border cursor-pointer ${
                          maskMode === m.id
                            ? "bg-brand-accent/15 border-brand-accent text-brand-accent"
                            : "bg-brand-surface border-brand-border text-brand-muted"
                        }`}
                      >
                        {m.label}
                      </button>
                    ))}
                  </div>
                </div>
              </div>
            )}
          </div>
          </>
          )}

          {/* Step 5: Audio, steps, INT8 VAE, CodecOPSD & optional scene description */}
          <div className="rounded-xl bg-brand-card border border-brand-border p-3.5 space-y-2.5">
            <div className="flex flex-wrap items-center justify-between gap-2">
              <label className="flex items-center gap-2 text-xs text-brand-text cursor-pointer">
                <input
                  type="checkbox"
                  checked={preserveAudio}
                  disabled={isBusy || (sourceInfo !== null && !sourceInfo.has_audio)}
                  onChange={(e) => setPreserveAudio(e.target.checked)}
                  className="accent-brand-accent cursor-pointer"
                />
                <span>{t("video.charSwap.keepAudio")}</span>
              </label>

              <div className="flex items-center gap-2.5">
                {isCodecOpsdInstalled && (
                  <label
                    className="flex items-center gap-1.5 text-[11px] text-brand-muted cursor-pointer"
                    title={t("video.charSwap.codecOpsdTip")}
                  >
                    <input
                      type="checkbox"
                      checked={enableCodecopsd}
                      disabled={isBusy}
                      onChange={(e) => setEnableCodecopsd(e.target.checked)}
                      className="accent-brand-accent cursor-pointer"
                    />
                    <span>CodecOPSD (2×–4×)</span>
                  </label>
                )}
                {isNvidia && isVideoVaeInt8Installed && onToggleVideoVaeInt8 && (
                  <label
                    className="flex items-center gap-1.5 text-[11px] text-brand-muted cursor-pointer"
                    title={t("video.charSwap.int8Tip")}
                  >
                    <input
                      type="checkbox"
                      checked={videoVaeInt8Enabled}
                      disabled={isBusy}
                      onChange={(e) => onToggleVideoVaeInt8(e.target.checked)}
                      className="accent-brand-accent cursor-pointer"
                    />
                    <span>INT8 VAE</span>
                  </label>
                )}
              </div>
            </div>

            {/* Steps selector: 6 (faster ~25%) vs 8 (default higher precision) */}
            <div className="flex items-center justify-between gap-2 pt-0.5">
              <span className="text-[11px] text-brand-muted">{t("video.charSwap.genStepsLabel")}</span>
              <div className="grid grid-cols-2 gap-1.5 w-44">
                <button
                  type="button"
                  disabled={isBusy}
                  onClick={() => setSteps(6)}
                  className={`py-1 px-2 rounded-lg text-[11px] font-semibold border transition-colors cursor-pointer disabled:opacity-40 ${
                    steps === 6
                      ? "bg-brand-accent/15 border-brand-accent text-brand-accent"
                      : "bg-brand-surface border-brand-border text-brand-muted hover:text-brand-text"
                  }`}
                  title={t("video.charSwap.steps6Tip")}
                >
                  {t("video.charSwap.steps6")}
                </button>
                <button
                  type="button"
                  disabled={isBusy}
                  onClick={() => setSteps(8)}
                  className={`py-1 px-2 rounded-lg text-[11px] font-semibold border transition-colors cursor-pointer disabled:opacity-40 ${
                    steps === 8
                      ? "bg-brand-accent/15 border-brand-accent text-brand-accent"
                      : "bg-brand-surface border-brand-border text-brand-muted hover:text-brand-text"
                  }`}
                  title={t("video.charSwap.steps8Tip")}
                >
                  {t("video.charSwap.steps8")}
                </button>
              </div>
            </div>

            <button
              type="button"
              onClick={() => setSceneOpen((v) => !v)}
              className="w-full flex items-center justify-between text-[11px] text-brand-muted hover:text-brand-text cursor-pointer"
            >
              <span>{t("video.charSwap.sceneExtraLabel")}</span>
              {sceneOpen ? (
                <ChevronUp className="w-3.5 h-3.5" />
              ) : (
                <ChevronDown className="w-3.5 h-3.5" />
              )}
            </button>

            {sceneOpen && (
              <textarea
                rows={2}
                value={sceneDescription}
                disabled={isBusy}
                onChange={(e) => setSceneDescription(e.target.value)}
                placeholder={t("video.charSwap.sceneExtraPlaceholder")}
                className="w-full bg-brand-surface border border-brand-border rounded-lg p-2 text-xs text-brand-text placeholder:text-brand-muted/70 focus:outline-none focus:border-brand-accent resize-none"
              />
            )}

            {!isNvidia && (
              <div className="text-[10px] text-brand-muted bg-brand-surface/70 rounded-lg px-2.5 py-1.5 border border-brand-border">
                {t("video.charSwap.amdCompatNote")}
              </div>
            )}
          </div>
        </div>

        {/* Sticky Launch Footer */}
        <div className="shrink-0 pt-2.5 mt-1 border-t border-brand-border/70 space-y-2">
          {runError && (
            <div className="rounded-lg bg-red-500/10 border border-red-500/30 p-2.5 text-xs text-red-400 flex items-start gap-2">
              <AlertTriangle className="w-4 h-4 shrink-0 mt-0.5" />
              <span className="break-words">{runError}</span>
            </div>
          )}

          {isBusy ? (
            <div className="space-y-2">
              <div className="flex items-center justify-between text-xs">
                <span className="text-brand-text flex items-center gap-1.5 truncate">
                  <Loader2 className="w-3.5 h-3.5 animate-spin text-brand-accent shrink-0" />
                  <span className="truncate">{progressPhase || t("video.charSwap.phaseProcessing")}</span>
                </span>
                <span className="font-mono text-brand-accent shrink-0 ml-2">
                  {progressPercent}% · {formatTimeSec(elapsedSec)}
                </span>
              </div>
              <div className="h-2 rounded-full bg-brand-surface overflow-hidden">
                <div
                  className="h-full bg-brand-accent transition-all duration-300"
                  style={{ width: `${progressPercent}%` }}
                />
              </div>
              <button
                type="button"
                onClick={handleStopJob}
                className="w-full py-2 rounded-xl bg-red-500/15 hover:bg-red-500/25 border border-red-500/40 text-red-400 font-semibold text-xs flex items-center justify-center gap-1.5 transition-colors cursor-pointer"
              >
                <Square className="w-3.5 h-3.5 fill-current" />
                {t("video.charSwap.stopBtn")}
              </button>
            </div>
          ) : (
            <button
              type="button"
              disabled={
                !sourcePath ||
                !characterImagePath ||
                isOtherBusy ||
                (swapMethod === "ref2va_lora" && !isSwapLoraInstalled)
              }
              onClick={handleRunSwap}
              title={
                isOtherBusy
                  ? t("video.charSwap.busyTip")
                  : undefined
              }
              className="w-full py-3 rounded-xl bg-brand-accent hover:bg-brand-accent-hover text-black font-bold text-sm flex items-center justify-center gap-2 transition-colors cursor-pointer disabled:opacity-40 disabled:cursor-not-allowed"
            >
              <UserCheck className="w-4 h-4" />
              {plannedSegmentsCount > 1
                ? t("video.charSwap.startMultiBtn", { count: plannedSegmentsCount })
                : t("video.charSwap.startBtn")}
            </button>
          )}
        </div>
      </div>

      {/* RIGHT COLUMN: Fixed Preview, Mask Tools, Progress Overlay & Before/After */}
      <div className="flex-1 min-w-0 min-h-0 flex flex-col overflow-hidden">
        <div className="rounded-xl bg-brand-card border border-brand-border p-3 flex flex-col flex-1 min-h-0 overflow-hidden">
          {/* Top bar: Preview tabs + Actions + "Как пользоваться" */}
          <div className="shrink-0 flex flex-wrap items-center justify-between gap-2 pb-2.5 border-b border-brand-border">
            <div className="flex flex-wrap items-center gap-1 bg-brand-surface p-1 rounded-lg border border-brand-border">
              {(
                [
                  { id: "original", label: t("video.charSwap.tabOriginal"), disabled: false },
                  { id: "first_frame", label: t("video.charSwap.tabFirstFrame"), disabled: !firstFramePath },
                  { id: "mask", label: t("video.charSwap.tabMask"), disabled: !maskPreviewPath },
                  { id: "result", label: t("video.charSwap.tabResult"), disabled: !resultPath },
                ] as const
              ).map((tab) => (
                <button
                  key={tab.id}
                  type="button"
                  disabled={tab.disabled}
                  onClick={() => {
                    setPreviewingSegmentPath(null);
                    setPreviewTab(tab.id);
                  }}
                  className={`px-2.5 py-1 rounded-md text-xs font-medium transition-colors cursor-pointer disabled:opacity-40 disabled:cursor-not-allowed ${
                    !previewingSegmentPath && previewTab === tab.id
                      ? "bg-brand-accent text-black font-semibold"
                      : "text-brand-muted hover:text-brand-text"
                  }`}
                >
                  {tab.label}
                </button>
              ))}
              <button
                type="button"
                disabled={!resultPath || !sourcePath}
                onClick={() => {
                  setPreviewingSegmentPath(null);
                  setPreviewTab("split");
                }}
                className={`px-2.5 py-1 rounded-md text-xs font-medium flex items-center gap-1 transition-colors cursor-pointer disabled:opacity-40 disabled:cursor-not-allowed ${
                  !previewingSegmentPath && previewTab === "split"
                    ? "bg-brand-accent text-black font-semibold"
                    : "text-brand-muted hover:text-brand-text"
                }`}
              >
                <Columns2 className="w-3.5 h-3.5" />
                {t("video.charSwap.splitBtn")}
              </button>
            </div>

            <div className="flex items-center gap-1.5">
              {resultPath && (
                <>
                  {onSendToRemaster && (
                    <button
                      type="button"
                      onClick={() => onSendToRemaster(resultPath)}
                      className="px-2.5 py-1.5 rounded-lg bg-brand-surface hover:bg-brand-border/60 border border-brand-border text-brand-text text-xs font-medium flex items-center gap-1 transition-colors cursor-pointer"
                    >
                      <Sparkles className="w-3.5 h-3.5 text-brand-accent" />
                      {t("video.charSwap.remaster2kBtn")}
                    </button>
                  )}
                  <button
                    type="button"
                    onClick={() => openAssetInExplorer(resultPath)}
                    className="p-1.5 rounded-lg bg-brand-surface hover:bg-brand-border/60 border border-brand-border text-brand-muted hover:text-brand-text cursor-pointer"
                    title={t("video.charSwap.openFolderTip")}
                  >
                    <ExternalLink className="w-3.5 h-3.5" />
                  </button>
                  {onOpenGallery && (
                    <button
                      type="button"
                      onClick={onOpenGallery}
                      className="px-2.5 py-1.5 rounded-lg bg-brand-surface hover:bg-brand-border/60 border border-brand-border text-brand-muted hover:text-brand-text text-xs cursor-pointer"
                    >
                      {t("video.charSwap.toGalleryBtn")}
                    </button>
                  )}
                </>
              )}

              {/* Prominent "Как пользоваться" button */}
              <button
                type="button"
                onClick={() => setShowGuide(true)}
                className="px-2.5 py-1.5 rounded-lg bg-brand-accent/15 hover:bg-brand-accent/25 border border-brand-accent/40 text-brand-accent text-xs font-semibold flex items-center gap-1.5 transition-colors cursor-pointer"
                title={t("video.charSwap.howToUseTip")}
              >
                <HelpCircle className="w-3.5 h-3.5" />
                {t("video.charSwap.howToUseBtn")}
              </button>
            </div>
          </div>

          {/* Collapsed progress bar (when user minimizes overlay to watch player) */}
          {batchProgress && progressCollapsed && (
            <CharacterSwapProgressOverlay
              batch={batchProgress}
              collapsed={true}
              onToggleCollapse={() => setProgressCollapsed(false)}
              onContinueCheckpoint={() => {
                setPreviewingSegmentPath(null);
                setProgressCollapsed(false);
                controlCharacterSwapBatch(batchProgress.batch_id, "continue");
              }}
              onSavePartial={() =>
                controlCharacterSwapBatch(batchProgress.batch_id, "save_partial")
              }
              onCancelAll={() => controlCharacterSwapBatch(batchProgress.batch_id, "cancel")}
            />
          )}

          {/* Interactive Mask Tools toolbar (Points + / −, BBox, Eraser) */}
          {showMaskToolsBar && (
            <CharacterSwapMaskToolbar
              tool={maskTool}
              onToolChange={setMaskTool}
              eraserSize={eraserSize}
              onEraserSizeChange={setEraserSize}
              positiveCount={positivePoints.length}
              negativeCount={negativePoints.length}
              hasBbox={bbox !== null}
              hasEraser={eraserStrokes.length > 0}
              onClearAll={handleClearMaskEdits}
              onReverifyMask={handlePreviewMask}
              disabled={isBusy}
            />
          )}

          {/* Main Video / First Frame / Compare Stage */}
          <div className="flex-1 min-h-0 flex items-center justify-center bg-black/90 rounded-xl mt-2.5 relative overflow-hidden">
            {/* Full-stage Progress Overlay */}
            {batchProgress && !progressCollapsed && (
              <CharacterSwapProgressOverlay
                batch={batchProgress}
                collapsed={false}
                onToggleCollapse={() => setProgressCollapsed(true)}
                onContinueCheckpoint={() =>
                  controlCharacterSwapBatch(batchProgress.batch_id, "continue")
                }
                onSavePartial={() =>
                  controlCharacterSwapBatch(batchProgress.batch_id, "save_partial")
                }
                onCancelAll={() => controlCharacterSwapBatch(batchProgress.batch_id, "cancel")}
                onPreviewSegment={(seg) => {
                  if (seg.output_path) {
                    setPreviewingSegmentPath(seg.output_path);
                    setProgressCollapsed(true);
                  }
                }}
              />
            )}

            {previewTab === "first_frame" && firstFramePath && !previewingSegmentPath ? (
              <div className="relative w-full h-full flex items-center justify-center">
                <img
                  src={convertFileSrc(firstFramePath)}
                  alt={t("video.charSwap.firstFrameAlt")}
                  className="max-h-full max-w-full object-contain"
                />
                <span className="absolute top-3 left-3 px-2 py-0.5 rounded bg-black/75 text-white text-[11px] font-semibold pointer-events-none">
                  {t("video.charSwap.firstFrameTitle")}
                </span>
              </div>
            ) : !sourcePath ? (
              <div className="text-center p-6 space-y-3 max-w-sm">
                <UserCheck className="w-10 h-10 text-brand-muted/50 mx-auto" />
                <div className="text-sm font-semibold text-white">
                  {t("video.charSwap.emptyTitle")}
                </div>
                <p className="text-xs text-white/60 leading-relaxed">
                  {t("video.charSwap.emptyDesc")}
                </p>
                <button
                  type="button"
                  onClick={() => setShowGuide(true)}
                  className="inline-flex items-center gap-1.5 px-3 py-1.5 rounded-lg bg-brand-accent/20 hover:bg-brand-accent/30 border border-brand-accent/40 text-brand-accent text-xs font-semibold cursor-pointer"
                >
                  <HelpCircle className="w-3.5 h-3.5" />
                  {t("video.charSwap.openGuideBtn")}
                </button>
              </div>
            ) : previewTab === "split" && resultPath && !previewingSegmentPath ? (
              <div
                ref={splitContainerRef}
                className="relative w-full h-full flex items-center justify-center select-none overflow-hidden"
              >
                <video
                  ref={splitResVideoRef}
                  src={convertFileSrc(resultPath)}
                  muted={isMuted}
                  playsInline
                  loop
                  onLoadedMetadata={(e) => setDuration(e.currentTarget.duration || 0)}
                  onTimeUpdate={(e) => setCurrentTime(e.currentTarget.currentTime)}
                  className="max-h-full max-w-full object-contain"
                />
                <div
                  className="absolute inset-0 flex items-center justify-center pointer-events-none"
                  style={{ clipPath: `inset(0 ${100 - splitPercent}% 0 0)` }}
                >
                  <video
                    ref={splitOrigVideoRef}
                    src={convertFileSrc(sourcePath)}
                    muted
                    playsInline
                    loop
                    className="max-h-full max-w-full object-contain"
                  />
                </div>
                <span className="absolute top-3 left-3 px-2 py-0.5 rounded bg-black/75 text-white text-[11px] font-semibold pointer-events-none">
                  {t("video.charSwap.beforeShort")}
                </span>
                <span className="absolute top-3 right-3 px-2 py-0.5 rounded bg-black/75 text-white text-[11px] font-semibold pointer-events-none">
                  {t("video.charSwap.afterShort")}
                </span>
                <div
                  onMouseDown={() => setIsDraggingSplit(true)}
                  className="absolute top-0 bottom-0 w-1 bg-brand-accent cursor-ew-resize z-10 flex items-center justify-center"
                  style={{ left: `${splitPercent}%` }}
                >
                  <div className="w-7 h-7 rounded-full bg-brand-accent text-black flex items-center justify-center shadow-lg font-bold text-xs">
                    ↔
                  </div>
                </div>
              </div>
            ) : (
              <div
                ref={videoStageContainerRef}
                className="relative w-full h-full flex items-center justify-center"
              >
                <div
                  className="relative flex items-center justify-center"
                  style={
                    videoFitSize
                      ? { width: `${videoFitSize.w}px`, height: `${videoFitSize.h}px` }
                      : {
                          aspectRatio: `${sourceInfo?.width || 16} / ${sourceInfo?.height || 9}`,
                          maxWidth: "100%",
                          maxHeight: "100%",
                        }
                  }
                >
                  <video
                    key={activePreviewSrc}
                    ref={primaryVideoRef}
                    src={activePreviewSrc}
                    muted={isMuted}
                    playsInline
                    loop
                    onLoadedMetadata={(e) => {
                      setDuration(e.currentTarget.duration || 0);
                      setIsPlaying(false);
                      if (e.currentTarget.videoWidth > 0 && e.currentTarget.videoHeight > 0) {
                        setVideoNatDims({
                          w: e.currentTarget.videoWidth,
                          h: e.currentTarget.videoHeight,
                        });
                      }
                    }}
                    onTimeUpdate={(e) => setCurrentTime(e.currentTarget.currentTime)}
                    className="w-full h-full object-contain block"
                  />
                  {showMaskToolsBar && (
                    <CharacterSwapMaskOverlay
                      tool={maskTool}
                      eraserSize={eraserSize}
                      positivePoints={positivePoints}
                      negativePoints={negativePoints}
                      bbox={bbox}
                      eraserStrokes={eraserStrokes}
                      onPositivePointsChange={setPositivePoints}
                      onNegativePointsChange={setNegativePoints}
                      onBboxChange={setBbox}
                      onEraserStrokesChange={setEraserStrokes}
                      onEraserMaskDataUrlChange={setEraserMaskDataUrl}
                      aspectWidth={sourceInfo?.width || 768}
                      aspectHeight={sourceInfo?.height || 432}
                    />
                  )}
                </div>
                <span className="absolute top-3 left-3 px-2 py-0.5 rounded bg-black/75 text-white text-[11px] font-semibold pointer-events-none z-10">
                  {previewingSegmentPath
                    ? t("video.charSwap.previewSegment")
                    : previewTab === "mask"
                    ? t("video.charSwap.previewMask")
                    : previewTab === "result"
                    ? t("video.charSwap.previewResult")
                    : t("video.charSwap.previewOriginal")}
                </span>
                {previewingSegmentPath && (
                  <button
                    type="button"
                    onClick={() => setPreviewingSegmentPath(null)}
                    className="absolute top-3 right-3 px-2 py-0.5 rounded bg-black/75 hover:bg-black text-white text-[11px] font-semibold cursor-pointer z-10"
                  >
                    {t("video.charSwap.closePreview")}
                  </button>
                )}
              </div>
            )}
          </div>

          {/* Post-completion segment strip (allows 1-click re-render of any single segment!) */}
          {lastCompletedBatch && lastCompletedBatch.segments.length > 1 && !isBusy && (
            <div className="shrink-0 mt-2.5 pt-2 border-t border-brand-border/60 flex flex-wrap items-center justify-between gap-2">
              <span className="text-[11px] text-brand-muted">
                {t("video.charSwap.segmentsBarHeader", { count: lastCompletedBatch.segments.length })}
              </span>
              <div className="flex flex-wrap gap-1.5">
                {lastCompletedBatch.segments.map((seg) => (
                  <button
                    key={seg.index}
                    type="button"
                    onClick={() => handleRerenderSegment(seg)}
                    className="px-2 py-1 rounded-md bg-brand-surface hover:bg-brand-accent/15 border border-brand-border hover:border-brand-accent/50 text-[11px] text-brand-text flex items-center gap-1 transition-colors cursor-pointer"
                    title={t("video.charSwap.retrySegmentTip", { idx: seg.index, range: `${formatTimeSec(seg.start_sec)}–${formatTimeSec(seg.start_sec + seg.duration_sec)}` })}
                  >
                    <RefreshCw className="w-3 h-3 text-brand-accent" />
                    <span className="font-mono">
                      #{seg.index} ({formatTimeSec(seg.start_sec)}–
                      {formatTimeSec(seg.start_sec + seg.duration_sec)})
                    </span>
                  </button>
                ))}
              </div>
            </div>
          )}

          {/* Transport controls */}
          {sourcePath && (previewTab !== "first_frame" || previewingSegmentPath) && (
            <div className="shrink-0 flex items-center gap-3 pt-2.5">
              <button
                type="button"
                onClick={togglePlay}
                className="w-8 h-8 rounded-lg bg-brand-surface hover:bg-brand-border/60 border border-brand-border flex items-center justify-center text-brand-text cursor-pointer"
              >
                {isPlaying ? <Pause className="w-4 h-4" /> : <Play className="w-4 h-4" />}
              </button>
              <span className="text-[11px] font-mono text-brand-muted w-10">
                {formatTimeSec(currentTime)}
              </span>
              <input
                type="range"
                min={0}
                max={duration || 1}
                step={0.05}
                value={Math.min(currentTime, duration || 1)}
                onChange={(e) => handleSeek(parseFloat(e.target.value))}
                className="flex-1 accent-brand-accent cursor-pointer"
              />
              <span className="text-[11px] font-mono text-brand-muted w-10 text-right">
                {formatTimeSec(duration)}
              </span>
              <button
                type="button"
                onClick={() => setIsMuted((m) => !m)}
                className="w-8 h-8 rounded-lg bg-brand-surface hover:bg-brand-border/60 border border-brand-border flex items-center justify-center text-brand-muted hover:text-brand-text cursor-pointer"
              >
                {isMuted ? <VolumeX className="w-4 h-4" /> : <Volume2 className="w-4 h-4" />}
              </button>
            </div>
          )}
        </div>
      </div>

      {/* Illustrated "Как пользоваться" Guide Modal */}
      <CharacterSwapGuideModal open={showGuide} onClose={() => setShowGuide(false)} />

      {/* Native Studio AssetPickerModal (search, category tabs, crisp thumbnails) */}
      <AssetPickerModal
        isOpen={galleryPickerTarget !== null}
        onClose={() => setGalleryPickerTarget(null)}
        workspacePath={workspacePath}
        title={
          galleryPickerTarget === "video"
            ? t("video.charSwap.pickerVideo")
            : galleryPickerTarget === "character"
            ? t("video.charSwap.pickerChar")
            : t("video.charSwap.pickerFirstFrame")
        }
        initialCategory={
          galleryPickerTarget === "video"
            ? "video"
            : galleryPickerTarget === "character"
            ? "image"
            : "image"
        }
        onSelectAsset={(asset) => {
          const target = galleryPickerTarget;
          setGalleryPickerTarget(null);
          if (target === "video") {
            loadSourceVideo(asset.path);
          } else if (target === "character") {
            setSelectedCharacterId(null);
            setCharacterImagePath(asset.path);
          } else if (target === "first_frame") {
            setFirstFramePath(asset.path);
            setPreviewTab("first_frame");
          }
        }}
      />
    </div>
  );
};
