import { useState, useEffect, useCallback, useRef } from "react";
import { AlertCircle, AlertTriangle, RotateCw, Terminal, X } from "lucide-react";
import { Header } from "./components/Header";
import { Sidebar, SidebarNavId } from "./components/Sidebar";
import { WizardScreen } from "./components/WizardScreen";
import { StudioWorkspace } from "./components/StudioWorkspace";
import { markCharSwapJobFinished } from "./components/CharacterSwapView";
import { markRemasterJobFinished } from "./components/VideoRemasterView";
import { SettingsView } from "./components/SettingsView";
import { LoraCatalogView } from "./components/LoraCatalogView";
import { GalleryView } from "./components/gallery/GalleryView";
import { CharacterManagerView } from "./components/characters/CharacterManagerView";
import { AssistantView } from "./components/assistant/AssistantView";
import type { AssistantActionCard } from "./types/assistant";
import { CharacterDraft } from "./components/modals/CharacterEditorModal";
import { CharacterCard } from "./types/prompt";
import { LogConsole } from "./components/LogConsole";
import { DiagnosticModal } from "./components/modals/DiagnosticModal";
import { GlobalTooltipHost } from "./components/GlobalTooltipHost";
import { EulaModal, CURRENT_EULA_VERSION } from "./components/EulaModal";
import { SupportModal } from "./components/SupportModal";
import { UpdateModal } from "./components/UpdateModal";
import { ComparisonGridModal } from "./components/modals/ComparisonGridModal";
import { JobQueueDrawer } from "./components/modals/JobQueueDrawer";
import {
  CommandPaletteModal,
  type CommandPaletteAction,
} from "./components/modals/CommandPaletteModal";
import { hasStoredLanguage, useI18n } from "./i18n";
import { SystemSpecs } from "./types/hardware";
import {
  DEFAULT_WATERMARK_CONFIG,
  WatermarkConfig,
  isWatermarkConfigured,
} from "./types/watermark";
import { AssetRecord, GenerationSidecarConfig } from "./types/gallery";
import { LoraRegistryItem } from "./types/lora";
import {
  AppView,
  ImageBaseModel,
  ImageTab,
  LoRAMode,
  LoraItem,
  MainSection,
  PromptState,
  VideoTab,
  getMaxVideoDurationForVram,
  snapMinimaxDuration,
  mapVideoTabToMode,
  resolveVideoDimensions,
  resolveVideoFullHdDimensions,
} from "./types/prompt";
import { buildEtaKey, saveEtaSample } from "./utils/generationEta";
import {
  LogEntry,
  LogType,
  EngineStatusPayload,
  InstallProgressPayload,
} from "./types/installer";
import {
  UpdateCheckResult,
  checkForUpdates,
  applyEditSmartPreset,
  appendClientLog,
  DevApiStatus,
  downloadSingleComponent,
  EditSmartPresetSummary,
  EditTextMode,
  enhancePrompt,
  ensureLlmReady,
  extractLastFrame,
  fetchSystemSpecs,
  generateImage,
  upscaleImage,
  refineImageDetails,
  restoreImageAdonis,
  refinePixelArtImage,
  upscaleVideo,
  generateVideo,
  getAssetGenerationConfig,
  getComponentsStatus,
  miganMagicErase,
  saveEditImageToGallery,
  queueClearFinished,
  queueEnqueueJob,
  queueListJobs,
  queuePromoteJob,
  queueRecoverOnStartup,
  queueRemoveJob,
  queueUpdateJobStatus,
  type PersistentQueueJob,
  getDevApiStatus,
  getEditSmartPresets,
  getLorasRegistry,
  syncMissingLoraPreviews,
  interruptGeneration,
  isTauri,
  listCharacters,
  onGenerationComplete,
  onGenerationError,
  onGenerationProgress,
  onAiAgentProgress,
  AiAgentProgressPayload,
  openAssetInExplorer,
  openFolder,
  resolveCharacterMentions,
  setDevApiEnabled,
  setSageAttentionEnabled,
  setUiLanguage,
  setVideoVaeInt8Enabled,
  stopLlm,
  toggleFavoriteAsset,
  getWatermarkConfig,
  saveWatermarkConfig,
  getEulaStatus,
  acceptEula,
  exitApp,
} from "./utils/tauri";
import type { AppliedSmartPresetInfo } from "./components/generation/EditSmartPresetBar";
import { useDevQaBridge } from "./hooks/useDevQaBridge";
import {
  ActivePresetKind,
  AdonisRestoreSettings,
  DEFAULT_SMART_PRESET_OPTIONS,
  PRESET_CATALOG_LIST,
  PRESET_CATALOG_META,
  PixelArtCleanSettings,
  SmartPresetOptionsState,
  CharacterSheetBackground,
  CharacterSheetPanel,
  ClothingMode,
  EditPresetId,
  GenerationProgressPayload,
  ImageGenerateRequest,
  ImageGenerationMode,
  LayoutPreset,
  OutpaintPad,
  RefSlotProcessMode,
  StylePreset,
  VideoGenerateRequest,
  VideoGenerationMode,
} from "./types/generation";
import { resolveImageDimensions } from "./types/prompt";
import { SessionFrame } from "./components/generation/GenerationResultPreview";
import { computeEditTargetDimensions, downscaleImageForVlm } from "./utils/imageFile";
import {
  playPromptReadySound,
  playGenerationCompleteSound,
} from "./utils/soundNotifications";
import { convertFileSrc } from "./utils/tauri";
import {
  normalizeCharacterSheetBackground,
  normalizeCharacterSheetClothing,
  normalizeCharacterSheetGender,
  normalizeCharacterSheetLayout,
  normalizeCharacterSheetStyle,
  normalizeRefSlotProcessMode,
  normalizeHiresUpscaleMode,
  normalizeNagStrength,
  normalizeVideoUpscaleMode,
  resolveImageResolutionFromDims,
  resolveRepeatImageEngine,
  resolveRepeatTarget,
  resolveRestoredLoras,
  resolveVideoResolutionFromDims,
} from "./utils/repeatPrompt";

type LoraFamily = "klein" | "moss" | "qwen21" | "video";

function resolveLoraFamily(
  reg: LoraRegistryItem | undefined,
  filename: string
): LoraFamily {
  if (reg) {
    if (reg.category.toLowerCase() === "video") return "video";
    const bm = (reg.base_model || "").toLowerCase();
    if (bm.includes("minimax") || bm.includes("h3")) return "video";
    if (bm.includes("moss")) return "moss";
    if (bm.includes("qwen")) return "qwen21";
    return "klein";
  }
  const fn = filename.toLowerCase();
  if (fn.includes("moss")) return "moss";
  if (fn.includes("qwen")) return "qwen21";
  return "klein";
}

function getImageEngineFamily(model?: ImageBaseModel): "klein" | "moss" | "qwen21" {
  if (model === "moss_mix") return "moss";
  if (model === "qwen_21") return "qwen21";
  return "klein";
}

export default function App() {
  const { lang, setLang, t } = useI18n();
  const [currentView, setCurrentView] = useState<AppView>("wizard");
  const [activeNav, setActiveNav] = useState<SidebarNavId>("images");
  const [isSupportModalOpen, setIsSupportModalOpen] = useState(false);
  const [isUpdateModalOpen, setIsUpdateModalOpen] = useState(false);
  const [updateCheckOnStartup, setUpdateCheckOnStartup] = useState<boolean>(() => {
    try {
      const v = localStorage.getItem("xaxix_update_check_on_startup");
      return v === null ? true : v === "1";
    } catch {
      return true;
    }
  });
  const [updateIncludePrereleases, setUpdateIncludePrereleases] = useState<boolean>(() => {
    try {
      const v = localStorage.getItem("xaxix_update_include_prereleases");
      return v === null ? true : v === "1";
    } catch {
      return true;
    }
  });
  const [skippedUpdateTag, setSkippedUpdateTag] = useState<string>(() => {
    try {
      return localStorage.getItem("xaxix_update_skipped_version") || "";
    } catch {
      return "";
    }
  });
  const [availableUpdate, setAvailableUpdate] = useState<UpdateCheckResult | null>(null);
  const [isCheckingUpdate, setIsCheckingUpdate] = useState(false);
  const [updateCheckStatus, setUpdateCheckStatus] = useState<
    "idle" | "up_to_date" | "available" | "error"
  >("idle");
  const [updateCheckError, setUpdateCheckError] = useState<string | null>(null);

  const handleToggleUpdateCheckOnStartup = useCallback((next: boolean) => {
    setUpdateCheckOnStartup(next);
    try {
      localStorage.setItem("xaxix_update_check_on_startup", next ? "1" : "0");
    } catch {
      // ignore storage errors
    }
  }, []);

  const handleToggleUpdateIncludePrereleases = useCallback((next: boolean) => {
    setUpdateIncludePrereleases(next);
    try {
      localStorage.setItem("xaxix_update_include_prereleases", next ? "1" : "0");
    } catch {
      // ignore storage errors
    }
  }, []);

  const handleSkipUpdateVersion = useCallback((tag: string) => {
    setSkippedUpdateTag(tag);
    setAvailableUpdate(null);
    setUpdateCheckStatus("idle");
    try {
      localStorage.setItem("xaxix_update_skipped_version", tag);
    } catch {
      // ignore storage errors
    }
  }, []);

  const handleCheckUpdatesManual = useCallback(async () => {
    if (!isTauri()) return;
    setIsCheckingUpdate(true);
    setUpdateCheckError(null);
    try {
      const res = await checkForUpdates(updateIncludePrereleases);
      if (res.update_available) {
        setAvailableUpdate(res);
        setUpdateCheckStatus("available");
        if (skippedUpdateTag === res.tag_name) {
          setSkippedUpdateTag("");
          try {
            localStorage.removeItem("xaxix_update_skipped_version");
          } catch {
            // ignore
          }
        }
      } else {
        setAvailableUpdate(null);
        setUpdateCheckStatus("up_to_date");
      }
    } catch (e: unknown) {
      setUpdateCheckStatus("error");
      setUpdateCheckError(e instanceof Error ? e.message : String(e));
    } finally {
      setIsCheckingUpdate(false);
    }
  }, [updateIncludePrereleases, skippedUpdateTag]);

  useEffect(() => {
    if (!isTauri() || !updateCheckOnStartup) return;
    let cancelled = false;
    const timer = window.setTimeout(() => {
      checkForUpdates(updateIncludePrereleases)
        .then((res) => {
          if (cancelled) return;
          if (res.update_available && res.tag_name !== skippedUpdateTag) {
            setAvailableUpdate(res);
            setUpdateCheckStatus("available");
          }
        })
        .catch((err) => {
          console.debug("[Updater] silent startup check failed:", err);
        });
    }, 4000);
    return () => {
      cancelled = true;
      window.clearTimeout(timer);
    };
  }, [updateCheckOnStartup, updateIncludePrereleases, skippedUpdateTag]);
  const [settingsInitialTab, setSettingsInitialTab] = useState<
    "general" | "components" | "skills" | "watermark"
  >("general");
  const [watermarkConfig, setWatermarkConfig] = useState<WatermarkConfig>(
    DEFAULT_WATERMARK_CONFIG
  );
  const [section, setSection] = useState<MainSection>("images");
  const [imageTab, setImageTab] = useState<ImageTab>("txt2img");
  const [videoTab, setVideoTab] = useState<VideoTab>("txt2vid");
  const [specs, setSpecs] = useState<SystemSpecs | null>(null);
  const [isLoadingSpecs, setIsLoadingSpecs] = useState(false);
  const [workspacePath, setWorkspacePath] = useState<string>(() => {
    try {
      const saved = localStorage.getItem("xaxix_workspace_path");
      if (saved) {
        const normalized = saved.replace(/XAXiA_Workspace/gi, "XAXiX_Workspace");
        if (normalized !== saved) {
          localStorage.setItem("xaxix_workspace_path", normalized);
        }
        return normalized;
      }
    } catch {
      // ignore storage errors
    }
    return "G:\\XAXiX_Workspace";
  });

  const [eulaAcceptedVersion, setEulaAcceptedVersion] = useState<string | null | undefined>(
    undefined
  );

  // Hydrate EULA acceptance status (avoiding flash if already accepted)
  useEffect(() => {
    let cancelled = false;
    getEulaStatus(workspacePath)
      .then((ver) => {
        if (!cancelled) setEulaAcceptedVersion(ver);
      })
      .catch(() => {
        if (!cancelled) setEulaAcceptedVersion(null);
      });
    return () => {
      cancelled = true;
    };
  }, [workspacePath]);

  const handleAcceptEula = useCallback(
    async (version: string) => {
      await acceptEula(workspacePath, version);
      setEulaAcceptedVersion(version);
    },
    [workspacePath]
  );

  const handleExitFromEula = useCallback(async () => {
    await exitApp();
  }, []);

  // Hydrate persisted watermark configuration whenever workspacePath resolves
  useEffect(() => {
    if (!workspacePath) return;
    let cancelled = false;
    getWatermarkConfig(workspacePath)
      .then((cfg) => {
        if (!cancelled && cfg) setWatermarkConfig(cfg);
      })
      .catch(() => {
        // Keep defaults
      });
    return () => {
      cancelled = true;
    };
  }, [workspacePath]);
  const langSyncMountedRef = useRef(false);
  useEffect(() => {
    if (!langSyncMountedRef.current) {
      langSyncMountedRef.current = true;
      return;
    }
    if (!workspacePath) return;
    setUiLanguage(workspacePath, lang).catch(() => {});
  }, [lang, workspacePath]);
  const [isConsoleOpen, setIsConsoleOpen] = useState(false);
  const [isDiagnosticModalOpen, setIsDiagnosticModalOpen] = useState(false);
  const [isCommandPaletteOpen, setIsCommandPaletteOpen] = useState(false);
  const currentViewRef = useRef<AppView>(currentView);
  currentViewRef.current = currentView;
  const isAnyJobRunningRef = useRef<boolean>(false);
  const isCommandPaletteOpenRef = useRef<boolean>(false);
  isCommandPaletteOpenRef.current = isCommandPaletteOpen;
  useEffect(() => {
    const onGlobalKey = (e: KeyboardEvent) => {
      if ((e.ctrlKey || e.metaKey) && e.key.toLowerCase() === "k") {
        e.preventDefault();
        if (isCommandPaletteOpenRef.current) {
          setIsCommandPaletteOpen(false);
          return;
        }
        if (
          currentViewRef.current !== "studio" ||
          isAnyJobRunningRef.current ||
          document.querySelector('[role="dialog"]')
        ) {
          return;
        }
        setIsCommandPaletteOpen(true);
      }
    };
    window.addEventListener("keydown", onGlobalKey);
    return () => window.removeEventListener("keydown", onGlobalKey);
  }, []);
  const [isCloseConfirmOpen, setIsCloseConfirmOpen] = useState(false);
  const [isExitingApp, setIsExitingApp] = useState(false);
  useEffect(() => {
    if (!isCloseConfirmOpen) return;
    const onKeyDown = (e: KeyboardEvent) => {
      if (e.key === "Escape" && !isExitingApp) {
        setIsCloseConfirmOpen(false);
      }
    };
    window.addEventListener("keydown", onKeyDown);
    return () => window.removeEventListener("keydown", onKeyDown);
  }, [isCloseConfirmOpen, isExitingApp]);
  const [devApiStatus, setDevApiStatus] = useState<DevApiStatus | null>(null);
  const [lastQaError, setLastQaError] = useState<string | null>(null);
  const [generationErrorToast, setGenerationErrorToast] = useState<{
    title: string;
    message: string;
  } | null>(null);
  const [comfyPortConflict, setComfyPortConflict] = useState<{
    port: number;
    detected_argv: string;
    message: string;
  } | null>(null);
  const [isMossInstalled, setIsMossInstalled] = useState(false);
  const [wizardPreselectMoss, setWizardPreselectMoss] = useState(false);
  const [isIdeogram46Installed, setIsIdeogram46Installed] = useState(false);
  const [isIdeogram46OutpaintLoraInstalled, setIsIdeogram46OutpaintLoraInstalled] = useState(false);
  const [isDownloadingIdeogramOutpaint, setIsDownloadingIdeogramOutpaint] = useState(false);
  const [wizardPreselectIdeogram46, setWizardPreselectIdeogram46] = useState(false);
  const [isQwen21Installed, setIsQwen21Installed] = useState(false);
  const [wizardPreselectQwen21, setWizardPreselectQwen21] = useState(false);
  const [isSeedvr2Installed, setIsSeedvr2Installed] = useState(false);
  const [wizardPreselectSeedvr2, setWizardPreselectSeedvr2] = useState(false);
  const [isRtxVsrInstalled, setIsRtxVsrInstalled] = useState(false);
  const [isSingularityV2Installed, setIsSingularityV2Installed] = useState(false);
  const [is10ErosInstalled, setIs10ErosInstalled] = useState(false);
  const [wizardPreselectRtxVsr, setWizardPreselectRtxVsr] = useState(false);
  const [isCodecOpsdInstalled, setIsCodecOpsdInstalled] = useState(false);
  const [isRegenerate2kInstalled, setIsRegenerate2kInstalled] = useState(false);
  const [isCharacterSwapInstalled, setIsCharacterSwapInstalled] = useState(false);
  const [isWhisperInstalled, setIsWhisperInstalled] = useState(false);
  const [isHumanParserInstalled, setIsHumanParserInstalled] = useState(false);
  const [isSam3Installed, setIsSam3Installed] = useState(false);
  const [isMiganInstalled, setIsMiganInstalled] = useState(false);
  const [isDownloadingSam3, setIsDownloadingSam3] = useState(false);
  const [isDownloadingMigan, setIsDownloadingMigan] = useState(false);
  const [isMagicErasing, setIsMagicErasing] = useState(false);
  const [isComparisonGridOpen, setIsComparisonGridOpen] = useState(false);
  const [isJobQueueOpen, setIsJobQueueOpen] = useState(false);
  const [queueJobs, setQueueJobs] = useState<PersistentQueueJob[]>([]);
  const [isQueueRunnerActive, setIsQueueRunnerActive] = useState(false);
  const [recoveredQueueCount, setRecoveredQueueCount] = useState(0);
  const queueActiveMapRef = useRef<Map<string, string>>(new Map()); // comfyJobId -> queueJobId
  const queueWsPathRef = useRef<string>(workspacePath);
  queueWsPathRef.current = workspacePath;

  // Recover interrupted jobs from `<workspace>/queue/job_*.json` on startup
  useEffect(() => {
    if (!workspacePath) return;
    let cancelled = false;
    void queueRecoverOnStartup(workspacePath)
      .then((queued) => {
        if (cancelled) return;
        if (queued.length > 0) {
          setRecoveredQueueCount(queued.length);
          addLog(
            t("assets.app.logQueueRestored", { count: queued.length }),
            "warn",
            "system"
          );
        }
        return queueListJobs(workspacePath).then((all) => {
          if (!cancelled) setQueueJobs(all);
        });
      })
      .catch(() => {});
    return () => {
      cancelled = true;
    };
    // eslint-disable-next-line react-hooks/exhaustive-deps
  }, [workspacePath]);
  const [isAdonisInstalled, setIsAdonisInstalled] = useState(false);
  const [hasCivitaiApiKey, setHasCivitaiApiKey] = useState(false);
  const [isInstallingAdonis, setIsInstallingAdonis] = useState(false);
  const [adonisInstallProgress, setAdonisInstallProgress] = useState<{
    percent: number;
    message: string;
  } | null>(null);
  const isInstallingAdonisRef = useRef(false);
  const [activePresetKind, setActivePresetKind] = useState<ActivePresetKind>("art2real");
  const [smartPresetOptions, setSmartPresetOptions] = useState<SmartPresetOptionsState>(
    DEFAULT_SMART_PRESET_OPTIONS
  );
  const smartPresetOptionsRef = useRef<SmartPresetOptionsState>(DEFAULT_SMART_PRESET_OPTIONS);
  smartPresetOptionsRef.current = smartPresetOptions;
  const lastAutoPresetPromptRef = useRef<string | null>(null);
  const [pixelArtSettings, setPixelArtSettings] = useState<PixelArtCleanSettings>({
    preset: "128",
    export1to1: false,
  });
  const [presetAutoMaskDataUrl, setPresetAutoMaskDataUrl] = useState<string | null>(null);
  const [isInstallingHumanParser, setIsInstallingHumanParser] = useState(false);
  const [adonisSettings, setAdonisSettings] = useState<AdonisRestoreSettings>({
    mode: "natural",
    targetSize: 1536,
    preserveColors: true,
  });
  const [isParsingBusy, setIsParsingBusy] = useState(false);
  const [isVideoVaeInt8Installed, setIsVideoVaeInt8Installed] = useState(false);
  const [videoVaeInt8Enabled, setVideoVaeInt8EnabledState] = useState(false);
  const [isPiH3Installed, setIsPiH3Installed] = useState(false);
  const [editSmartPresets, setEditSmartPresets] = useState<EditSmartPresetSummary[]>([]);
  const [isApplyingSmartPreset, setIsApplyingSmartPreset] = useState(false);
  const [appliedSmartPreset, setAppliedSmartPreset] = useState<AppliedSmartPresetInfo | null>(null);
  const [editTextMode, setEditTextMode] = useState<EditTextMode>("preserve");
  const [smartPresetError, setSmartPresetError] = useState<string | null>(null);
  const smartPresetUndoRef = useRef<{
    promptState: PromptState;
    editDenoise: number;
    editExpandMode: boolean;
  } | null>(null);
  const [isSageAttentionInstalled, setIsSageAttentionInstalled] = useState(false);
  const [sageAttentionEnabled, setSageAttentionEnabledState] = useState(true);
  const [remasterSourcePath, setRemasterSourcePath] = useState<string | null>(null);
  const [charSwapSourcePath, setCharSwapSourcePath] = useState<string | null>(null);
  const [charSwapCharacterId, setCharSwapCharacterId] = useState<string | null>(null);
  const [codecOpsdMode, setCodecOpsdMode] = useState<"off" | "standard" | "extra">("extra");
  const [isInstallingCodecOpsd, setIsInstallingCodecOpsd] = useState(false);
  const [codecOpsdInstallProgress, setCodecOpsdInstallProgress] = useState<{
    percent: number;
    message: string;
  } | null>(null);
  const isInstallingCodecOpsdRef = useRef(false);

  // Engine Statuses
  const [comfyStatus, setComfyStatus] = useState<"running" | "stopped" | "starting">("stopped");
  const [llamaStatus, setLlamaStatus] = useState<"ready" | "idle" | "busy">("idle");
  const [isRestartingComfy, setIsRestartingComfy] = useState(false);

  // Generation & Cross-Tab Shared States
  const [generationProgress, setGenerationProgress] = useState<GenerationProgressPayload | null>(null);
  const [generationStartedAtMs, setGenerationStartedAtMs] = useState<number | null>(null);
  const [generationEtaKey, setGenerationEtaKey] = useState<string | null>(null);
  const etaRunRef = useRef<{
    key: string;
    startedAt: number;
    firstStepAt?: number;
    firstStep?: number;
    lastStepAt?: number;
    lastStep?: number;
    totalSteps?: number;
  } | null>(null);
  const [currentResult, setCurrentResult] = useState<SessionFrame | null>(null);
  const [sessionFrames, setSessionFrames] = useState<SessionFrame[]>([]);

  // Reference-to-Image state
  const [refImages, setRefImages] = useState<string[]>([]);
  const [refImageModes, setRefImageModes] = useState<RefSlotProcessMode[]>([]);

  // Image Edit state
  const [editBaseImage, setEditBaseImage] = useState<string | null>(null);
  const [presetBaseImage, setPresetBaseImage] = useState<string | null>(null);
  const presetBaseImageRef = useRef<string | null>(null);
  presetBaseImageRef.current = presetBaseImage;
  const [presetSourceDims, setPresetSourceDims] = useState<{ width: number; height: number } | null>(null);
  const [editMaskDataUrl, setEditMaskDataUrl] = useState<string | null>(null);
  const [lastEditMaskDataUrl, setLastEditMaskDataUrl] = useState<string | null>(null);
  const handleEditMaskChange = useCallback((next: string | null) => {
    if (next && next.trim()) {
      setLastEditMaskDataUrl(next);
    }
    setEditMaskDataUrl(next);
  }, []);
  const handleEditBaseImageChange = useCallback((next: string | null) => {
    setEditBaseImage(next);
    setEditMaskDataUrl(null);
    setLastEditMaskDataUrl(null);
  }, []);
  const [editDenoise, setEditDenoise] = useState<number>(0.7);
  const [editSourceDims, setEditSourceDims] = useState<{ width: number; height: number } | null>(null);
  const [editRefImages, setEditRefImages] = useState<string[]>([]);
  const [editRefModes, setEditRefModes] = useState<RefSlotProcessMode[]>([]);
  const [editPreset, setEditPreset] = useState<EditPresetId>("general");
  const [editExpandMode, setEditExpandMode] = useState<boolean>(false);
  const [editOutpaintPad, setEditOutpaintPad] = useState<OutpaintPad | null>(null);

  useEffect(() => {
    if (!editBaseImage) {
      setEditSourceDims(null);
      return;
    }
    let cancelled = false;
    const img = new Image();
    img.onload = () => {
      if (!cancelled && img.naturalWidth > 0 && img.naturalHeight > 0) {
        setEditSourceDims({ width: img.naturalWidth, height: img.naturalHeight });
      }
    };
    img.onerror = () => {
      if (!cancelled) setEditSourceDims(null);
    };
    img.src = convertFileSrc(editBaseImage);
    return () => {
      cancelled = true;
    };
  }, [editBaseImage]);

  useEffect(() => {
    if (!presetBaseImage) {
      setPresetSourceDims(null);
      return;
    }
    let cancelled = false;
    const img = new Image();
    img.onload = () => {
      if (!cancelled && img.naturalWidth > 0 && img.naturalHeight > 0) {
        setPresetSourceDims({ width: img.naturalWidth, height: img.naturalHeight });
      }
    };
    img.onerror = () => {
      if (!cancelled) setPresetSourceDims(null);
    };
    const isDirectUrl =
      presetBaseImage.startsWith("data:") ||
      presetBaseImage.startsWith("http://") ||
      presetBaseImage.startsWith("https://") ||
      presetBaseImage.startsWith("blob:");
    img.src = isDirectUrl ? presetBaseImage : convertFileSrc(presetBaseImage);
    return () => {
      cancelled = true;
    };
  }, [presetBaseImage]);

  // Character Sheet state
  const [csLayout, setCsLayout] = useState<LayoutPreset>("basic_4");
  const [csClothingMode, setCsClothingMode] = useState<ClothingMode>("clothed");
  const [csGender, setCsGender] = useState<"auto" | "male" | "female" | "trans">("auto");
  const [csStyle, setCsStyle] = useState<StylePreset>("reference");
  const [csBackground, setCsBackground] = useState<CharacterSheetBackground>("white");
  const [csCharRef, setCsCharRef] = useState<string | null>(null);
  const [csCharRefs, setCsCharRefs] = useState<string[]>(["", "", ""]);
  const [csOutfitRef, setCsOutfitRef] = useState<string | null>(null);
  const [csOutfitRefMode, setCsOutfitRefMode] = useState<RefSlotProcessMode>("as_is");
  const [csExpressionsMode, setCsExpressionsMode] = useState<boolean>(false);
  const [csSoftenBodyFaces, setCsSoftenBodyFaces] = useState<boolean>(false);

  const handleCsClothingModeChange = (mode: ClothingMode) => {
    setCsClothingMode(mode);
    if (mode === "no_clothing") {
      setCsOutfitRef(null);
      if (csLayout === "outfit_4" || csLayout === "outfit4") {
        setCsLayout("basic_4");
      }
    }
  };

  const hasAnyCsRef = Boolean(
    csCharRef || csCharRefs.some((s) => Boolean(s && s.trim())) || csOutfitRef
  );

  // Video tabs state
  const [videoFirstFrame, setVideoFirstFrame] = useState<string | null>(null);
  const [videoLastFrame, setVideoLastFrame] = useState<string | null>(null);
  const [videoRefImages, setVideoRefImages] = useState<string[]>([]);
  const [videoRefImageRoles, setVideoRefImageRoles] = useState<string[]>([]);

  const handleVideoRefImagesChange = (imgs: string[]) => {
    setVideoRefImages(imgs);
    setVideoRefImageRoles((prev) => (imgs.length === prev.length ? prev : []));
  };
  const [videoRefVideos, setVideoRefVideos] = useState<string[]>([]);
  const [videoRefVideoAudioFlags, setVideoRefVideoAudioFlags] = useState<boolean[]>([]);
  const [videoRefAudios, setVideoRefAudios] = useState<string[]>([]);
  const [videoRefImageSize, setVideoRefImageSize] = useState<"match" | "max">("match");

  const [promptState, setPromptState] = useState<PromptState>({
    userPrompt: "",
    promptRu: "",
    promptEn: "",
    imageBaseModel: "qwen_21",
    loras: [],
    aspectRatio: "16:9",
    imageSizePreset: "standard_1mp",
    customWidth: 1344,
    customHeight: 768,
    draftMode: false,
    hiresFix: false,
    videoDuration: 5,
    videoEnableUpscaler: false,
    videoEnableAudio: true,
    videoAspectRatio: "16:9",
    loraMode: "auto",
    seed: 42891341,
    randomSeed: true,
    isEnhancing: false,
    isGenerating: false,
    enhanceError: null,
  });

  const [registryLoras, setRegistryLoras] = useState<LoraRegistryItem[]>([]);
  const [charSwapActiveJobId, setCharSwapActiveJobId] = useState<string | null>(null);
  const [remasterActiveJobId, setRemasterActiveJobId] = useState<string | null>(null);
  const [isGalleryUpscaling, setIsGalleryUpscaling] = useState(false);
  const [isDirectorBusy, setIsDirectorBusy] = useState(false);
  const [directorLiveStatus, setDirectorLiveStatus] = useState<string | null>(null);
  const [aiAgentProgress, setAiAgentProgress] = useState<AiAgentProgressPayload | null>(null);

  useEffect(() => {
    let cancelled = false;
    let un: (() => void) | undefined;
    onAiAgentProgress((p) => {
      if (cancelled) return;
      setAiAgentProgress(p.active ? p : null);
    })
      .then((fn) => {
        if (cancelled) fn();
        else un = fn;
      })
      .catch(() => {});
    return () => {
      cancelled = true;
      un?.();
    };
  }, []);
  const charSwapActiveJobIdRef = useRef<string | null>(null);
  const remasterActiveJobIdRef = useRef<string | null>(null);
  charSwapActiveJobIdRef.current = charSwapActiveJobId;
  remasterActiveJobIdRef.current = remasterActiveJobId;

  const handleCharSwapActiveJobChange = useCallback((jobId: string | null) => {
    charSwapActiveJobIdRef.current = jobId;
    setCharSwapActiveJobId(jobId);
  }, []);
  const handleRemasterActiveJobChange = useCallback((jobId: string | null) => {
    remasterActiveJobIdRef.current = jobId;
    setRemasterActiveJobId(jobId);
  }, []);

  const isAnyJobRunning =
    promptState.isGenerating ||
    promptState.isEnhancing ||
    isApplyingSmartPreset ||
    charSwapActiveJobId !== null ||
    remasterActiveJobId !== null ||
    isGalleryUpscaling ||
    isDirectorBusy;
  isAnyJobRunningRef.current = isAnyJobRunning;

  useEffect(() => {
    if (currentView !== "studio" || isAnyJobRunning) {
      setIsCommandPaletteOpen(false);
    }
  }, [currentView, isAnyJobRunning]);

  interface TabWorkspaceSnapshot {
    userPrompt: string;
    promptRu: string;
    promptEn: string;
    negativePrompt?: string;
    loras: LoraItem[] | null;
    loraMode: LoRAMode;
    enhanceError: string | null;
    currentResult: SessionFrame | null;
    sessionFrames: SessionFrame[];
  }

  const getTabKey = (sec: MainSection, imgTab: ImageTab, vidTab: VideoTab): string =>
    sec === "images" ? `images:${imgTab}` : `videos:${vidTab}`;

  const sectionFromTabKey = (key: string): MainSection =>
    key.startsWith("videos:") ? "videos" : "images";

  const tabSnapshotsRef = useRef<Record<string, TabWorkspaceSnapshot>>({});
  const seenAlwaysOnRef = useRef<Record<string, Set<string>>>({});
  const activeSectionRef = useRef<MainSection>(section);
  activeSectionRef.current = section;
  const imageTabRef = useRef<ImageTab>(imageTab);
  imageTabRef.current = imageTab;
  const videoTabRef = useRef<VideoTab>(videoTab);
  videoTabRef.current = videoTab;
  const promptStateRef = useRef(promptState);
  promptStateRef.current = promptState;
  const currentResultRef = useRef<SessionFrame | null>(currentResult);
  currentResultRef.current = currentResult;
  const sessionFramesRef = useRef<SessionFrame[]>(sessionFrames);
  sessionFramesRef.current = sessionFrames;
  const generatingTabKeyRef = useRef<string | null>(null);
  const lastEnhancedCharsheetRawRef = useRef<string>("");
  const lastEnhancedCharsheetEngineRef = useRef<ImageBaseModel>("base");
  const batchQueueRef = useRef<{
    remaining: number;
    total: number;
    completed: number;
    promptText: string;
    nextSeed: number;
  } | null>(null);
  const executeGenerationRef = useRef<
    ((promptText: string, overrideSeed?: number, isBatchContinuation?: boolean) => Promise<void>) | null
  >(null);
  const prevWorkspaceRef = useRef<string>(workspacePath);

  const getSeenSet = (tabKey: string): Set<string> => {
    if (!seenAlwaysOnRef.current[tabKey]) {
      seenAlwaysOnRef.current[tabKey] = new Set();
    }
    return seenAlwaysOnRef.current[tabKey];
  };

  const toDefaultLoraItems = useCallback(
    (items: LoraRegistryItem[], targetSection: MainSection): LoraItem[] => {
      const targetCategory = targetSection === "videos" ? "video" : "image";
      return items
        .filter(
          (l) =>
            l.category.toLowerCase() === targetCategory &&
            l.always_on &&
            Boolean(l.is_installed)
        )
        .map((l) => ({
          id: l.id,
          name: l.name,
          filename: l.filename,
          weight: l.default_weight,
          reason: l.description || t("assets.app.baseLoraReason"),
          recommendedRange: l.recommended_range,
          isAutoSelected: false,
        }));
    },
    []
  );

  const handlePromptStateChange = useCallback(
    (updater: (prev: PromptState) => PromptState) => {
      const curKey = getTabKey(
        activeSectionRef.current,
        imageTabRef.current,
        videoTabRef.current
      );
      setPromptState((prev) => {
        const next = updater(prev);
        if (next.loraMode === "off" && prev.loraMode !== "off") {
          next.loras = [];
        } else if (
          prev.loraMode === "manual" &&
          next.loraMode === "auto" &&
          next.loras === prev.loras
        ) {
          next.loras = toDefaultLoraItems(registryLoras, activeSectionRef.current);
        }
        tabSnapshotsRef.current[curKey] = {
          userPrompt: next.userPrompt,
          promptRu: next.promptRu,
          promptEn: next.promptEn,
          negativePrompt: next.negativePrompt,
          loras: next.loras,
          loraMode: next.loraMode,
          enhanceError: next.enhanceError ?? null,
          currentResult: currentResultRef.current,
          sessionFrames: sessionFramesRef.current,
        };
        promptStateRef.current = next;
        return next;
      });
    },
    [registryLoras, toDefaultLoraItems]
  );

  // Load declarative Edit Smart Presets once at startup
  useEffect(() => {
    getEditSmartPresets()
      .then((list) => {
        if (Array.isArray(list) && list.length > 0) {
          setEditSmartPresets(list);
        }
      })
      .catch(() => {});
  }, []);

  // Centralized handler for changing or clearing the Presets base image:
  // resets previous result, prompt, negative prompt, auto-LoRAs, and preset state
  // so old image context never leaks into a newly loaded frame.
  const handlePresetBaseImageChange = useCallback(
    (nextImage: string | null) => {
      if (nextImage === presetBaseImageRef.current) return;
      presetBaseImageRef.current = nextImage;
      setPresetBaseImage(nextImage);
      setPresetSourceDims(null);
      setCurrentResult(null);
      setAppliedSmartPreset(null);
      setSmartPresetError(null);
      smartPresetUndoRef.current = null;
      handlePromptStateChange((prev) => {
        const manualLoras = prev.loras.filter((l) => !l.isAutoSelected);
        return {
          ...prev,
          userPrompt: "",
          promptRu: "",
          promptEn: "",
          enhanceError: null,
          negativePrompt:
            nextImage === null || prev.negativePromptIsAuto ? "" : prev.negativePrompt,
          negativePromptIsAuto: false,
          loras: manualLoras,
          loraMode: manualLoras.length > 0 ? prev.loraMode : "auto",
        };
      });
    },
    [handlePromptStateChange]
  );

  // Auto-select a compatible engine when switching presets (no longer locked to qwen_21-only)
  useEffect(() => {
    if (promptState.transparentBg && promptState.imageBaseModel !== "qwen_21") {
      handlePromptStateChange((prev) =>
        prev.transparentBg ? { ...prev, transparentBg: false } : prev
      );
    }
  }, [promptState.imageBaseModel, promptState.transparentBg, handlePromptStateChange]);

  useEffect(() => {
    if (activeNav !== "images" || imageTab !== "presets") return;
    const meta = PRESET_CATALOG_META[activePresetKind];
    if (!meta || meta.compatibleEngines.length === 0) return;
    const cur = (promptState.imageBaseModel || "qwen_21") as
      | "qwen_21"
      | "base"
      | "moss_mix";
    if (!(meta.compatibleEngines as readonly string[]).includes(cur)) {
      const isAvail = (eng: string) =>
        eng === "base" ||
        (eng === "qwen_21" && isQwen21Installed);
      const preferred = isAvail(meta.defaultEngine)
        ? meta.defaultEngine
        : meta.compatibleEngines.find(isAvail) || meta.defaultEngine;
      handlePromptStateChange((prev) => ({
        ...prev,
        imageBaseModel: preferred,
        loras: prev.imageBaseModel === "moss_mix" ? [] : prev.loras,
      }));
    }
  }, [
    activeNav,
    imageTab,
    activePresetKind,
    promptState.imageBaseModel,
    isQwen21Installed,
    handlePromptStateChange,
  ]);

  const handleActivePresetKindChange = useCallback((nextKind: ActivePresetKind) => {
    setActivePresetKind(nextKind);
    setAppliedSmartPreset(null);
    setSmartPresetError(null);
    setPresetAutoMaskDataUrl(null);
    if (nextKind === "remove_bg") {
      handlePromptStateChange((prev) => ({
        ...prev,
        ...(isQwen21Installed ? { imageBaseModel: "qwen_21" as const } : {}),
        transparentBg: isQwen21Installed,
      }));
    }
  }, [handlePromptStateChange, isQwen21Installed]);

  const switchWorkspaceTab = useCallback(
    (nextSection: MainSection, nextImageTab: ImageTab, nextVideoTab: VideoTab) => {
      const curSection = activeSectionRef.current;
      const curImgTab = imageTabRef.current;
      const curVidTab = videoTabRef.current;
      const curKey = getTabKey(curSection, curImgTab, curVidTab);
      const nextKey = getTabKey(nextSection, nextImageTab, nextVideoTab);

      if (curKey === nextKey) return;

      const curPrompt = promptStateRef.current;
      tabSnapshotsRef.current[curKey] = {
        userPrompt: curPrompt.userPrompt,
        promptRu: curPrompt.promptRu,
        promptEn: curPrompt.promptEn,
        negativePrompt: curPrompt.negativePrompt,
        loras: curPrompt.loras,
        loraMode: curPrompt.loraMode,
        enhanceError: curPrompt.enhanceError ?? null,
        currentResult: currentResultRef.current,
        sessionFrames: sessionFramesRef.current,
      };

      const existing = tabSnapshotsRef.current[nextKey];
      let nextLoras: LoraItem[];
      if (existing && existing.loras !== null) {
        nextLoras = existing.loras;
      } else {
        nextLoras = toDefaultLoraItems(registryLoras, nextSection);
        if (registryLoras.length > 0) {
          const seen = getSeenSet(nextKey);
          for (const item of nextLoras) {
            seen.add(item.id);
          }
        }
      }

      const nextImageBaseModel: ImageBaseModel =
        nextSection === "images" && nextImageTab === "charsheet"
          ? curPrompt.imageBaseModel === "qwen_21"
            ? "qwen_21"
            : "base"
          : curPrompt.imageBaseModel || "base";

      let filteredNextLoras = nextLoras;
      let nextLoraMode: LoRAMode = existing ? existing.loraMode : "auto";
      if (nextSection === "images") {
        const nextFamily = getImageEngineFamily(nextImageBaseModel);
        filteredNextLoras = nextLoras.filter((l) => {
          const reg = registryLoras.find(
            (r) => r.id === l.id || r.filename.toLowerCase() === l.filename.toLowerCase()
          );
          return resolveLoraFamily(reg, l.filename) === nextFamily;
        });
        if (nextLoraMode === "manual" && filteredNextLoras.length === 0) {
          nextLoraMode = "auto";
        }
      } else if (nextSection === "videos") {
        filteredNextLoras = nextLoras.filter((l) => {
          const reg = registryLoras.find(
            (r) => r.id === l.id || r.filename.toLowerCase() === l.filename.toLowerCase()
          );
          return reg ? resolveLoraFamily(reg, l.filename) === "video" : true;
        });
        if (nextLoraMode === "manual" && filteredNextLoras.length === 0) {
          nextLoraMode = "auto";
        }
      }

      const nextSnap: TabWorkspaceSnapshot = existing
        ? { ...existing, loras: filteredNextLoras, loraMode: nextLoraMode }
        : {
            userPrompt: "",
            promptRu: "",
            promptEn: "",
            negativePrompt: "",
            loras: filteredNextLoras,
            loraMode: nextLoraMode,
            enhanceError: null,
            currentResult: null,
            sessionFrames: [],
          };
      tabSnapshotsRef.current[nextKey] = nextSnap;

      activeSectionRef.current = nextSection;
      imageTabRef.current = nextImageTab;
      videoTabRef.current = nextVideoTab;
      currentResultRef.current = nextSnap.currentResult;
      sessionFramesRef.current = nextSnap.sessionFrames;

      const nextPrompt: PromptState = {
        ...curPrompt,
        userPrompt: nextSnap.userPrompt,
        promptRu: nextSnap.promptRu,
        promptEn: nextSnap.promptEn,
        negativePrompt: nextSnap.negativePrompt,
        loras: filteredNextLoras,
        loraMode: nextLoraMode,
        enhanceError: nextSnap.enhanceError,
        imageBaseModel: nextImageBaseModel,
      };
      promptStateRef.current = nextPrompt;

      setSection(nextSection);
      setImageTab(nextImageTab);
      setVideoTab(nextVideoTab);
      setPromptState(nextPrompt);
      setCurrentResult(nextSnap.currentResult);
      setSessionFrames(nextSnap.sessionFrames);
    },
    [registryLoras, toDefaultLoraItems]
  );

  const handleSwitchSection = useCallback(
    (nextSection: MainSection) => {
      switchWorkspaceTab(nextSection, imageTabRef.current, videoTabRef.current);
    },
    [switchWorkspaceTab]
  );

  const handleImageTabChange = useCallback(
    (nextTab: ImageTab) => {
      switchWorkspaceTab("images", nextTab, videoTabRef.current);
    },
    [switchWorkspaceTab]
  );

  const handleVideoTabChange = useCallback(
    (nextTab: VideoTab) => {
      switchWorkspaceTab("videos", imageTabRef.current, nextTab);
    },
    [switchWorkspaceTab]
  );

  // Global Log Stream
  const [logs, setLogs] = useState<LogEntry[]>([
    {
      id: "log_init",
      timestamp: new Date().toLocaleTimeString(),
      type: "info",
      message: t("assets.app.logShellInit"),
    },
  ]);

  const addLog = useCallback(
    (message: string, type: LogType = "info", source?: "comfy" | "llama" | "downloader" | "system") => {
      const entry: LogEntry = {
        id: `log_${Date.now()}_${Math.random().toString(36).substring(2, 6)}`,
        timestamp: new Date().toLocaleTimeString(),
        type,
        message,
        source,
      };
      setLogs((prev) => [...prev.slice(-300), entry]);
    },
    []
  );

  const reportGenerationError = useCallback(
    (
      rawError: unknown,
      source: "comfy" | "llama" | "system" = "comfy",
      formattedLogMessage?: string
    ) => {
      const msg = rawError instanceof Error ? rawError.message : String(rawError);
      const logMsg = formattedLogMessage || msg;
      setLastQaError(msg);
      addLog(logMsg, "error", source);
      void appendClientLog("error", source, logMsg);
      setGenerationErrorToast({
        title: t("assets.app.genErrorTitle"),
        message: msg,
      });
    },
    [addLog, t]
  );

  const handleRequestInstallHumanParser = useCallback(async () => {
    if (isInstallingHumanParser || !workspacePath) return;
    setIsInstallingHumanParser(true);
    addLog(t("assets.app.logHumanParserDl"), "info", "comfy");
    try {
      await downloadSingleComponent(workspacePath, "human_parser");
      setIsHumanParserInstalled(true);
      addLog(t("assets.app.logHumanParserOk"), "info", "comfy");
    } catch (e) {
      addLog(t("assets.app.logHumanParserErr", { error: String(e) }), "error", "comfy");
    } finally {
      setIsInstallingHumanParser(false);
    }
  }, [isInstallingHumanParser, workspacePath, addLog]);

  const handleApplyEditSmartPreset = useCallback(
    async (presetId: string) => {
      if (!presetBaseImage || isApplyingSmartPreset || promptState.isGenerating) return;
      setSmartPresetError(null);
      setIsApplyingSmartPreset(true);

      // Save undo snapshot before the first preset application on this image
      if (!smartPresetUndoRef.current) {
        smartPresetUndoRef.current = {
          promptState: { ...promptStateRef.current, loras: [...promptStateRef.current.loras] },
          editDenoise,
          editExpandMode,
        };
      }

      const rawEngine = promptStateRef.current.imageBaseModel ?? "qwen_21";
      const catalogMeta = PRESET_CATALOG_META[presetId as ActivePresetKind];
      const engine =
        catalogMeta &&
        catalogMeta.compatibleEngines.length > 0 &&
        !catalogMeta.compatibleEngines.includes(rawEngine as any)
          ? catalogMeta.defaultEngine
          : rawEngine;
      const presetMeta = editSmartPresets.find((p) => p.id === presetId);
      const trimmedUserPrompt = promptStateRef.current.userPrompt.trim();
      const isStaleAutoPrompt = Boolean(
        lastAutoPresetPromptRef.current &&
          trimmedUserPrompt === lastAutoPresetPromptRef.current
      );
      const userHint =
        appliedSmartPreset?.presetId === presetId || isStaleAutoPrompt
          ? undefined
          : trimmedUserPrompt || undefined;

      const optsSnap = smartPresetOptionsRef.current;
      const targetImage = presetBaseImage;
      const originTabKey = getTabKey(
        activeSectionRef.current,
        imageTabRef.current,
        videoTabRef.current
      );
      try {
        addLog(
          t("assets.app.logPresetStart", {
            name: catalogMeta ? t(`presets.catalog.${catalogMeta.id}.name` as any) : (presetMeta?.name_ru ?? presetId),
            engine,
          }),
          "info",
          "llama"
        );
        const res = await applyEditSmartPreset({
          preset_id: presetId,
          image_path: targetImage,
          workspace_path: workspacePath,
          engine,
          user_hint: userHint,
          has_mask: false,
          text_mode: presetId === "art2real" ? editTextMode : "off",
          preset_options: {
            physique: optsSnap.physique,
            outfit_variant: optsSnap.outfitVariant,
            boost_vascularity: optsSnap.boostVascularity,
            protect_face_hair: optsSnap.protectFaceHair,
            anime_style: optsSnap.animeStyle,
            selfie_angle: optsSnap.selfieAngle,
            camera_style: optsSnap.cameraStyle,
            lighting_mood: optsSnap.lightingMood,
            age_delta: optsSnap.ageDelta,
            age_source_mode: optsSnap.ageSourceMode,
            age_source_years: optsSnap.ageSourceYears,
            age_shift_years: optsSnap.ageShiftYears,
            outfit_zone: optsSnap.outfitZone,
            outfit_style: optsSnap.outfitStyle,
            use_auto_mask: optsSnap.useAutoMask,
            censor_type: optsSnap.censorType,
            decensor_style: optsSnap.decensorStyle,
          },
        });

        // Guard against race condition if the user cleared or replaced the image while VLM was running
        if (presetBaseImageRef.current !== targetImage) {
          return;
        }

        setPresetAutoMaskDataUrl(res.auto_mask_data_url || null);
        if (res.auto_mask_status === "applied") {
          addLog(t("assets.app.logPresetMaskOk"), "info", "comfy");
        } else if (res.human_parser_missing) {
          addLog(
            t("assets.app.logPresetNoMask"),
            "warn",
            "comfy"
          );
        }

        const mappedLoras: LoraItem[] = res.selected_loras.map((sl) => {
          const reg = registryLoras.find(
            (r) => r.filename.toLowerCase() === sl.filename.toLowerCase()
          );
          return {
            id: sl.id || reg?.id || sl.filename,
            name: reg?.name || sl.filename.replace(/\.safetensors$/i, ""),
            filename: sl.filename,
            weight: sl.weight,
            reason: sl.reason || reg?.description || t("assets.app.presetLoraReason"),
            recommendedRange: reg?.recommended_range,
            isAutoSelected: true,
          };
        });

        const displayPrompt = (res.prompt_ru || res.prompt_en || "").trim();
        lastAutoPresetPromptRef.current = displayPrompt || null;

        const currentTabKeyNow = getTabKey(
          activeSectionRef.current,
          imageTabRef.current,
          videoTabRef.current
        );
        if (currentTabKeyNow !== originTabKey) {
          const snap = tabSnapshotsRef.current[originTabKey];
          if (snap) {
            tabSnapshotsRef.current[originTabKey] = {
              ...snap,
              userPrompt: res.prompt_ru || res.prompt_en,
              promptRu: res.prompt_ru || res.prompt_en,
              promptEn: res.prompt_en,
              negativePrompt: res.negative_prompt || snap.negativePrompt,
              loraMode: mappedLoras.length > 0 ? "auto" : snap.loraMode,
              loras: mappedLoras,
            };
          }
          addLog(
            t("assets.app.logPresetTabSwitched"),
            "info",
            "llama"
          );
          return;
        }

        handlePromptStateChange((prev) => ({
          ...prev,
          userPrompt: res.prompt_ru || res.prompt_en,
          promptRu: res.prompt_ru || res.prompt_en,
          promptEn: res.prompt_en,
          negativePrompt: res.negative_prompt || prev.negativePrompt,
          negativePromptIsAuto: true,
          loraMode: mappedLoras.length > 0 ? "auto" : prev.loraMode,
          loras: mappedLoras,
          steps: res.recommended_params?.steps ?? prev.steps,
          ...(res.applied_preset_id === "ideogram_restore_4mp"
            ? { ideogramSnapback: false, ideogramJsonMode: false }
            : {}),
        }));

        if (typeof res.recommended_params?.denoise === "number") {
          setEditDenoise(res.recommended_params.denoise);
        }

        setAppliedSmartPreset({
          presetId: res.applied_preset_id,
          presetNameRu: presetMeta?.name_ru ?? t("assets.app.presetArtToPhoto"),
          engine: res.engine,
          loraNames: mappedLoras.map((l) => l.name),
          vlmUsed: res.vlm_used,
          warningRu: res.warning_ru ?? null,
          suggestedDownloadLoraId: res.suggested_download_lora_id ?? null,
          suggestedDownloadLoraName: res.suggested_download_lora_name ?? null,
        });

        addLog(
          t("assets.app.logPresetApplied", { name: presetMeta?.name_ru ?? presetId, count: mappedLoras.length }),
          "info",
          "llama"
        );
        playPromptReadySound();
      } catch (err) {
        const msg = err instanceof Error ? err.message : String(err);
        setSmartPresetError(msg);
        addLog(t("assets.app.logPresetErr", { id: presetId, error: msg }), "error", "llama");
      } finally {
        setIsApplyingSmartPreset(false);
      }
    },
    [
      presetBaseImage,
      isApplyingSmartPreset,
      promptState.isGenerating,
      editDenoise,
      editExpandMode,
      editSmartPresets,
      appliedSmartPreset,
      workspacePath,
      editTextMode,
      registryLoras,
      handlePromptStateChange,
      addLog,
    ]
  );

  const handleUndoEditSmartPreset = useCallback(() => {
    const snap = smartPresetUndoRef.current;
    if (!snap) return;
    handlePromptStateChange(() => snap.promptState);
    setEditDenoise(snap.editDenoise);
    setEditExpandMode(snap.editExpandMode);
    smartPresetUndoRef.current = null;
    setAppliedSmartPreset(null);
    setSmartPresetError(null);
  }, [handlePromptStateChange]);

  const handleWorkspacePathChange = useCallback((newPath: string) => {
    setWorkspacePath(newPath);
    try {
      localStorage.setItem("xaxix_workspace_path", newPath);
    } catch {
      // localStorage may fail in restricted webview contexts
    }
  }, []);

  const loadSpecs = useCallback(async () => {
    setIsLoadingSpecs(true);
    try {
      const detected = await fetchSystemSpecs();
      setSpecs(detected);
      const rawSavedPath = localStorage.getItem("xaxix_workspace_path");
      const savedPath = rawSavedPath
        ? rawSavedPath.replace(/XAXiA_Workspace/gi, "XAXiX_Workspace")
        : null;
      if (detected.is_existing_workspace && detected.recommended_path) {
        setWorkspacePath(detected.recommended_path);
        localStorage.setItem("xaxix_workspace_path", detected.recommended_path);
        addLog(t("assets.app.logExistingWorkspace", { path: detected.recommended_path }), "info");
      } else if (savedPath) {
        setWorkspacePath(savedPath);
        if (rawSavedPath && savedPath !== rawSavedPath) {
          localStorage.setItem("xaxix_workspace_path", savedPath);
        }
      } else if (detected.recommended_path) {
        setWorkspacePath(detected.recommended_path);
        localStorage.setItem("xaxix_workspace_path", detected.recommended_path);
      }
      addLog(t("assets.app.logHardwareDetected", { gpu: detected.gpu.name, vram: detected.gpu.vram_gb.toFixed(1) }), "info");
    } catch (e) {
      addLog(t("assets.app.logHardwareErr", { error: String(e) }), "error");
    } finally {
      setIsLoadingSpecs(false);
    }
  }, [addLog]);

  useEffect(() => {
    loadSpecs();
  }, [loadSpecs]);

  // Intercept window close button (X) via Tauri event and show confirmation dialog
  useEffect(() => {
    if (!isTauri()) return;
    let disposed = false;
    let unlisten: (() => void) | null = null;
    import("@tauri-apps/api/event").then(({ listen }) => {
      listen("app-close-requested", () => {
        if (!disposed) setIsCloseConfirmOpen(true);
      }).then((fn) => {
        if (disposed) fn();
        else unlisten = fn;
      });
    });
    return () => {
      disposed = true;
      unlisten?.();
    };
  }, []);

  useEffect(() => {
    if (!isCloseConfirmOpen) return;
    const onKey = (e: KeyboardEvent) => {
      if (e.key === "Escape" && !isExitingApp) {
        setIsCloseConfirmOpen(false);
      }
    };
    window.addEventListener("keydown", onKey);
    return () => window.removeEventListener("keydown", onKey);
  }, [isCloseConfirmOpen, isExitingApp]);

  const handleConfirmExitApp = async () => {
    if (isExitingApp) return;
    setIsExitingApp(true);
    try {
      if (isTauri()) {
        const { invoke } = await import("@tauri-apps/api/core");
        await invoke("confirm_exit_app");
      } else {
        window.close();
      }
    } catch {
      setIsExitingApp(false);
    }
  };

  useEffect(() => {
    getDevApiStatus(workspacePath)
      .then(setDevApiStatus)
      .catch(() => {});
  }, [workspacePath]);

  const handleToggleDevApi = useCallback(
    async (enabled: boolean) => {
      try {
        const updated = await setDevApiEnabled(enabled, workspacePath);
        setDevApiStatus(updated);
        addLog(
          enabled
            ? t("assets.app.logQaStarted", { addr: updated.bind_addr })
            : t("assets.app.logQaStopped"),
          "info",
          "system"
        );
      } catch (e) {
        const msg = e instanceof Error ? e.message : String(e);
        addLog(t("assets.app.logQaErr", { error: msg }), "error", "system");
        throw e;
      }
    },
    [workspacePath, addLog]
  );

  // Pure registry refresh (never overwrites user's active promptState.loras)
  const refreshLorasRegistry = useCallback(async () => {
    if (!workspacePath) return;
    try {
      const res = await getLorasRegistry(workspacePath);
      setRegistryLoras(res.loras || []);
    } catch {
      // ignore transient registry read failures
    }
  }, [workspacePath]);

  // Check if Civitai API key is configured & refresh registry whenever a LoRA finishes downloading
  useEffect(() => {
    if (!workspacePath || !isTauri()) return;
    let cancelled = false;
    import("@tauri-apps/api/core")
      .then(({ invoke }) =>
        invoke<{ civitai_api_key?: string | null }>("get_workspace_config", {
          workspacePath,
        })
      )
      .then((cfg) => {
        if (!cancelled) {
          setHasCivitaiApiKey(Boolean(cfg?.civitai_api_key?.trim()));
        }
      })
      .catch(() => {});

    let unlisten: (() => void) | null = null;
    import("@tauri-apps/api/event")
      .then(({ listen }) =>
        listen<{ status?: string }>("lora-download-progress", (ev) => {
          if (ev.payload?.status === "completed") {
            void refreshLorasRegistry();
          }
        })
      )
      .then((fn) => {
        if (cancelled) fn();
        else unlisten = fn;
      })
      .catch(() => {});

    return () => {
      cancelled = true;
      if (unlisten) unlisten();
    };
  }, [workspacePath, refreshLorasRegistry]);

  // Synchronize installed always-on LoRAs and recommended ranges from registry
  useEffect(() => {
    if (prevWorkspaceRef.current !== workspacePath) {
      prevWorkspaceRef.current = workspacePath;
      tabSnapshotsRef.current = {};
      seenAlwaysOnRef.current = {};
    }

    if (!workspacePath) return;
    let cancelled = false;

    const reconcileTab = (
      items: LoraRegistryItem[],
      tabKey: string,
      currentList: LoraItem[] | null
    ): LoraItem[] => {
      const targetSection = sectionFromTabKey(tabKey);
      const targetCategory = targetSection === "videos" ? "video" : "image";
      const categoryItems = items.filter(
        (l) => l.category.toLowerCase() === targetCategory
      );
      const byFilename = new Map<string, LoraRegistryItem>();
      for (const item of categoryItems) {
        byFilename.set(item.filename.toLowerCase(), item);
      }

      const seenSet = getSeenSet(tabKey);
      if (currentList === null) {
        const defaults = toDefaultLoraItems(items, targetSection);
        for (const d of defaults) {
          seenSet.add(d.id);
        }
        return defaults;
      }

      const nextList: LoraItem[] = [];
      for (const existing of currentList) {
        const match = byFilename.get(existing.filename.toLowerCase());
        if (match && !match.is_installed) {
          continue;
        }
        nextList.push(
          match
            ? {
                ...existing,
                recommendedRange: existing.recommendedRange ?? match.recommended_range,
              }
            : existing
        );
      }

      for (const item of categoryItems) {
        if (item.always_on && item.is_installed && !seenSet.has(item.id)) {
          seenSet.add(item.id);
          if (!nextList.some((l) => l.filename.toLowerCase() === item.filename.toLowerCase())) {
            nextList.push({
              id: item.id,
              name: item.name,
              filename: item.filename,
              weight: item.default_weight,
              reason: item.description || t("assets.app.baseLoraReason"),
              recommendedRange: item.recommended_range,
              isAutoSelected: false,
            });
          }
        }
      }
      return nextList;
    };

    getLorasRegistry(workspacePath)
      .then((res) => {
        if (cancelled) return;
        const items = res.loras || [];
        setRegistryLoras(items);

        if (items.some((l) => l.is_installed && !l.preview_image && Boolean(l.preview_url))) {
          void syncMissingLoraPreviews(workspacePath)
            .then((count) => {
              if (cancelled || count <= 0) return;
              return getLorasRegistry(workspacePath).then((updated) => {
                if (!cancelled) {
                  setRegistryLoras(updated.loras || []);
                }
              });
            })
            .catch(() => {});
        }

        const curKey = getTabKey(
          activeSectionRef.current,
          imageTabRef.current,
          videoTabRef.current
        );

        for (const key of Object.keys(tabSnapshotsRef.current)) {
          if (key === curKey) continue;
          const snap = tabSnapshotsRef.current[key];
          tabSnapshotsRef.current[key] = {
            ...snap,
            loras: reconcileTab(items, key, snap.loras),
          };
        }

        setPromptState((prev) => {
          const existingSnap = tabSnapshotsRef.current[curKey];
          const reconciled = reconcileTab(
            items,
            curKey,
            existingSnap ? existingSnap.loras : null
          );
          tabSnapshotsRef.current[curKey] = {
            userPrompt: prev.userPrompt,
            promptRu: prev.promptRu,
            promptEn: prev.promptEn,
            negativePrompt: prev.negativePrompt,
            loras: reconciled,
            loraMode: prev.loraMode,
            enhanceError: prev.enhanceError ?? null,
            currentResult: currentResultRef.current,
            sessionFrames: sessionFramesRef.current,
          };
          return { ...prev, loras: reconciled };
        });
      })
      .catch(() => {
        // Workspace might not be initialized yet
      });

    getComponentsStatus(workspacePath, specs?.preset)
      .then((compItems) => {
        if (cancelled) return;
        const mossUnet = compItems.find((c) => c.id === "photo_moss_unet");
        const mossClip = compItems.find((c) => c.id === "photo_moss_clip");
        const mossEdit = compItems.find((c) => c.id === "lora_moss_edit");
        const mossInstalled =
          Boolean(mossUnet?.installed) &&
          Boolean(mossClip?.installed) &&
          Boolean(mossEdit?.installed);
        setIsMossInstalled(mossInstalled);
        const qwenUnet = compItems.find((c) => c.id === "photo_qwen21_unet");
        const qwenClip = compItems.find((c) => c.id === "photo_qwen21_clip");
        const qwenVae = compItems.find((c) => c.id === "photo_qwen21_vae");
        const qwenTurbo = compItems.find((c) => c.id === "photo_qwen21_turbo_lora");
        const qwen21Installed =
          Boolean(qwenUnet?.installed) &&
          Boolean(qwenClip?.installed) &&
          Boolean(qwenVae?.installed) &&
          Boolean(qwenTurbo?.installed);
        setIsQwen21Installed(qwen21Installed);
        const ideogramItem = compItems.find((c) => c.id === "photo_ideogram46_unet");
        const ideogram46Installed = Boolean(ideogramItem?.installed);
        setIsIdeogram46Installed(ideogram46Installed);
        const ideogramOutpaintItem = compItems.find((c) => c.id === "lora_ideogram46_outpaint");
        setIsIdeogram46OutpaintLoraInstalled(Boolean(ideogramOutpaintItem?.installed));
        const sam3Item = compItems.find((c) => c.id === "sam3_onnx");
        setIsSam3Installed(Boolean(sam3Item?.installed));
        const miganItem = compItems.find((c) => c.id === "migan_onnx");
        setIsMiganInstalled(Boolean(miganItem?.installed));
        const svItem = compItems.find((c) => c.id === "photo_seedvr2");
        const svInstalled = Boolean(svItem?.installed);
        setIsSeedvr2Installed(svInstalled);
        const rtxItem = compItems.find((c) => c.id === "video_rtx_vsr");
        const rtxInstalled = Boolean(rtxItem?.installed);
        setIsRtxVsrInstalled(rtxInstalled);
        const codecOpsdItem = compItems.find((c) => c.id === "video_codecopsd");
        setIsCodecOpsdInstalled(Boolean(codecOpsdItem?.installed));
        const regen2kItem = compItems.find((c) => c.id === "video_regenerate_2k");
        setIsRegenerate2kInstalled(Boolean(regen2kItem?.installed));
        const charSwapItem = compItems.find((c) => c.id === "video_character_swap");
        setIsCharacterSwapInstalled(Boolean(charSwapItem?.installed));
        const whisperItem = compItems.find((c) => c.id === "whisper_speech");
        setIsWhisperInstalled(Boolean(whisperItem?.installed));
        const humanParserItem = compItems.find((c) => c.id === "human_parser");
        setIsHumanParserInstalled(Boolean(humanParserItem?.installed));
        const adonisItem = compItems.find((c) => c.id === "photo_adonis_upscaler");
        setIsAdonisInstalled(Boolean(adonisItem?.installed));
        const vaeInt8Item = compItems.find((c) => c.id === "video_vae_int8");
        setIsVideoVaeInt8Installed(Boolean(vaeInt8Item?.installed));
        const pih3Item = compItems.find((c) => c.id === "video_pih3_turbo");
        setIsPiH3Installed(Boolean(pih3Item?.installed));
        const sageItem = compItems.find((c) => c.id === "engine_sage_attention");
        setIsSageAttentionInstalled(Boolean(sageItem?.installed));
        if (isTauri()) {
          import("@tauri-apps/api/core")
            .then(({ invoke }) =>
              invoke<{
                video_vae_int8_enabled?: boolean;
                sage_attention_enabled?: boolean;
                ui_language?: string | null;
              }>(
                "get_workspace_config",
                { workspacePath }
              )
            )
            .then((cfg) => {
              setVideoVaeInt8EnabledState(Boolean(cfg?.video_vae_int8_enabled));
              setSageAttentionEnabledState(cfg?.sage_attention_enabled ?? true);
              if (!hasStoredLanguage() && (cfg?.ui_language === "ru" || cfg?.ui_language === "en")) {
                setLang(cfg.ui_language);
              }
            })
            .catch(() => {});
        }
        const singUnetItem = compItems.find((c) => c.id === "video_unet_singularity");
        const pikaLoraItem = compItems.find((c) => c.id === "video_lora_pika_turbo");
        const singV2Installed = Boolean(singUnetItem?.installed) && Boolean(pikaLoraItem?.installed);
        const tenErosInstalled = Boolean(compItems.find((c) => c.id === "video_unet")?.installed);
        setIsSingularityV2Installed(singV2Installed);
        setIs10ErosInstalled(tenErosInstalled);
        setPromptState((prev) => {
          const curVidModel = prev.videoBaseModel;
          const nextVidModel =
            curVidModel === "singularity_v2" && !singV2Installed && tenErosInstalled
              ? "10eros_turbo"
              : curVidModel === "10eros_turbo" && !tenErosInstalled && singV2Installed
              ? "singularity_v2"
              : !curVidModel
              ? singV2Installed
                ? "singularity_v2"
                : tenErosInstalled
                ? "10eros_turbo"
                : "singularity_v2"
              : curVidModel;
          if (nextVidModel === prev.videoBaseModel) return prev;
          return { ...prev, videoBaseModel: nextVidModel };
        });
        if (!mossInstalled || !qwen21Installed || !ideogram46Installed || !svInstalled || !rtxInstalled) {
          setPromptState((prev) => ({
            ...prev,
            imageBaseModel:
              !mossInstalled && prev.imageBaseModel === "moss_mix"
                ? "base"
                : !qwen21Installed && prev.imageBaseModel === "qwen_21"
                ? "base"
                : !ideogram46Installed && prev.imageBaseModel === "ideogram46"
                ? "base"
                : prev.imageBaseModel,
            hiresUpscaleMode: !svInstalled && prev.hiresUpscaleMode === "seedvr2" ? "nomos" : prev.hiresUpscaleMode,
            videoUpscaleMode:
              !rtxInstalled && prev.videoUpscaleMode === "rtx_vsr"
                ? "fast"
                : !svInstalled && prev.videoUpscaleMode === "quality"
                ? "fast"
                : prev.videoUpscaleMode,
          }));
        }
      })
      .catch(() => {});

    return () => {
      cancelled = true;
    };
  }, [workspacePath, activeNav, currentView, toDefaultLoraItems, specs?.preset]);

  // Listen to background backend events if running under Tauri
  useEffect(() => {
    if (!isTauri()) return;

    const unlistenList: Array<() => void> = [];

    import("@tauri-apps/api/event").then(({ listen }) => {
      // 1. ComfyUI logs
      listen<{ id: string; timestamp: string; type: string; message: string; source?: string }>("comfy-log", (event) => {
        const payload = event.payload;
        addLog(payload.message, (payload.type as LogType) || "info", "comfy");
      }).then((fn) => unlistenList.push(fn));

      // 2. llama.cpp logs
      listen<{ id: string; timestamp: string; type: string; message: string; source?: string }>("llama-log", (event) => {
        const payload = event.payload;
        addLog(payload.message, (payload.type as LogType) || "info", "llama");
      }).then((fn) => unlistenList.push(fn));

      // 3. Engine status sync
      listen<EngineStatusPayload>("engine-status", (event) => {
        const status = event.payload;
        if (status.comfy) {
          setComfyStatus(status.comfy);
          if (status.comfy === "running") {
            setComfyPortConflict(null);
          }
        }
        if (status.llama) {
          setLlamaStatus(status.llama);
        }
      }).then((fn) => unlistenList.push(fn));

      // 3b. Foreign ComfyUI occupying port 8188
      listen<{ port: number; detected_argv: string; message: string }>(
        "comfy-port-conflict",
        (event) => {
          setComfyPortConflict(event.payload);
        }
      ).then((fn) => unlistenList.push(fn));

      // 4. Downloader progress (throttled log emission to avoid excessive React re-renders)
      let lastDownloadLogAt = 0;
      let lastDownloadFile = "";
      let lastDownloadPct = -10;
      listen<InstallProgressPayload>("install-progress", (event) => {
        const p = event.payload;
        if (isInstallingCodecOpsdRef.current) {
          setCodecOpsdInstallProgress({
            percent: Math.max(0, Math.min(100, Math.round(p.total_progress))),
            message: p.current_file || p.message || t("assets.app.dlCodecOpsdFallback"),
          });
        }
        if (isInstallingAdonisRef.current) {
          setAdonisInstallProgress({
            percent: Math.max(0, Math.min(100, Math.round(p.total_progress))),
            message: p.current_file || p.message || t("assets.app.dlAdonisFallback"),
          });
        }
        if (p.stage === "downloading") {
          const now = Date.now();
          const pct = Math.floor(p.total_progress);
          const fileChanged = p.current_file !== lastDownloadFile;
          if (fileChanged || pct - lastDownloadPct >= 5 || now - lastDownloadLogAt >= 2000) {
            lastDownloadLogAt = now;
            lastDownloadFile = p.current_file;
            lastDownloadPct = pct;
            addLog(
              t("assets.app.logDlProgress", { file: p.current_file, speed: p.speed_mb_s.toFixed(1), pct: p.total_progress.toFixed(0) }),
              "download",
              "downloader"
            );
          }
        } else if (p.stage === "extracting") {
          addLog(t("assets.app.logExtract", { msg: p.message }), "info", "downloader");
        } else if (p.stage === "ready") {
          addLog(t("assets.app.logInstaller", { msg: p.message }), "info", "downloader");
        } else if (p.stage === "error") {
          addLog(t("assets.app.logInstallerErr", { msg: p.message }), "error", "downloader");
        }
      }).then((fn) => unlistenList.push(fn));
    });

    return () => {
      unlistenList.forEach((fn) => fn());
    };
  }, [addLog]);

  // Warm up ComfyUI in the background when entering Studio
  useEffect(() => {
    if (currentView === "studio" && comfyStatus === "stopped" && isTauri() && workspacePath) {
      import("@tauri-apps/api/core").then(({ invoke }) => {
        invoke("start_comfyui", { workspacePath }).catch((e) => {
          const msg = String(e);
          addLog(`[ComfyUI] ${msg}`, "warn", "comfy");
          void appendClientLog("warn", "comfy", `[warmup] ${msg}`);
        });
      });
    }
  }, [currentView, comfyStatus, workspacePath, addLog]);

  const handleAssistantAction = useCallback(
    (action: AssistantActionCard) => {
      switch (action.action_id) {
        case "send_prompt_to_photo": {
          const prompt = typeof action.params?.prompt === "string" ? action.params.prompt.trim() : "";
          const mode = action.params?.mode === "ref2img" ? "ref2img" : "txt2img";
          setActiveNav("images");
          setSection("images");
          setImageTab(mode);
          if (prompt) {
            setPromptState((prev) => ({
              ...prev,
              userPrompt: prompt,
            }));
          }
          break;
        }
        case "send_prompt_to_video": {
          const prompt = typeof action.params?.prompt === "string" ? action.params.prompt.trim() : "";
          const rawMode = typeof action.params?.mode === "string" ? action.params.mode : "txt2vid";
          const mode: VideoTab =
            rawMode === "img2vid" || rawMode === "flf2vid" || rawMode === "ref2vid"
              ? rawMode
              : "txt2vid";
          setActiveNav("videos");
          setSection("videos");
          setVideoTab(mode);
          if (prompt) {
            setPromptState((prev) => ({
              ...prev,
              userPrompt: prompt,
            }));
          }
          break;
        }
        case "open_preset": {
          const presetId = typeof action.params?.preset_id === "string" ? action.params.preset_id : "";
          setActiveNav("images");
          setSection("images");
          setImageTab("presets");
          if (presetId) {
            setActivePresetKind(presetId as ActivePresetKind);
          }
          break;
        }
        case "open_tab": {
          const tab = typeof action.params?.tab === "string" ? action.params.tab : "";
          if (
            tab === "images" ||
            tab === "videos" ||
            tab === "director" ||
            tab === "assistant" ||
            tab === "gallery" ||
            tab === "characters" ||
            tab === "loras" ||
            tab === "settings"
          ) {
            setActiveNav(tab);
            if (tab === "images" || tab === "videos") {
              setSection(tab);
            }
          }
          break;
        }
        case "open_component_manager": {
          setSettingsInitialTab("components");
          setActiveNav("settings");
          break;
        }
        case "open_watermark_settings": {
          setSettingsInitialTab("watermark");
          setActiveNav("settings");
          break;
        }
        default:
          break;
      }
    },
    []
  );

  const handleNavChange = (nav: SidebarNavId) => {
    setActiveNav(nav);
    if (nav === "images") {
      handleSwitchSection("images");
    } else if (nav === "videos") {
      if (videoTabRef.current === "director") {
        switchWorkspaceTab("videos", imageTabRef.current, "txt2vid");
      } else {
        handleSwitchSection("videos");
      }
    } else if (nav === "director") {
      switchWorkspaceTab("videos", imageTabRef.current, "director");
    }
  };

  const handleRestartComfyUI = async () => {
    setIsRestartingComfy(true);
    addLog(t("assets.app.logComfyRestartReq"), "info");
    if (isTauri()) {
      try {
        const { invoke } = await import("@tauri-apps/api/core");
        await invoke("restart_comfyui", { workspacePath });
        addLog(t("assets.app.logComfyRestartOk"), "info");
      } catch (err) {
        addLog(t("assets.app.logComfyRestartErr", { error: String(err) }), "error");
      }
    } else {
      setTimeout(() => {
        addLog(t("assets.app.logComfyRestartMock"), "info");
        setIsRestartingComfy(false);
      }, 800);
      return;
    }
    setIsRestartingComfy(false);
  };

  const handleEnhancePrompt = async (
    promptOverride?: string,
    internalVlmInstruction?: string,
    temperatureModeOverride?: PromptState["enhanceTemperatureMode"]
  ): Promise<string | null> => {
    const effectiveTemperatureMode =
      temperatureModeOverride ||
      promptStateRef.current.enhanceTemperatureMode ||
      (section === "images" && imageTab === "edit" ? "strict" : "balanced");
    if (temperatureModeOverride) {
      setPromptState((prev) => ({ ...prev, enhanceTemperatureMode: temperatureModeOverride }));
    }
    const raw = (
      typeof promptOverride === "string" ? promptOverride : promptStateRef.current.userPrompt
    ).trim();
    const llmInputPrompt = (internalVlmInstruction || raw).trim();
    const reqSection = section;
    const category = reqSection === "images" ? "image" : "video";
    const tab = reqSection === "images" ? imageTab : videoTab;
    const targetTabKey = getTabKey(reqSection, imageTab, videoTab);

    // Collect attached images STRICTLY for the active visual tab (never leak stale attachments to text tabs)
    const activeImages: string[] = (() => {
      if (reqSection === "images") {
        if (imageTab === "ref2img") {
          const maxVlmRefs = promptStateRef.current.imageBaseModel === "qwen_21" ? 10 : 4;
          return refImages.slice(0, maxVlmRefs).filter((s) => Boolean(s && s.trim()));
        }
        if (imageTab === "edit") {
          return [editBaseImage, ...editRefImages]
            .filter((s): s is string => Boolean(s && s.trim()))
            .slice(0, 4);
        }
        if (imageTab === "charsheet") {
          const allCharRefs = Array.from(
            new Set([csCharRef, ...csCharRefs].filter((x): x is string => Boolean(x && x.trim())))
          ).slice(0, 3);
          return [...allCharRefs, csOutfitRef].filter((x): x is string => Boolean(x));
        }
        return [];
      }
      if (videoTab === "img2vid") return videoFirstFrame ? [videoFirstFrame] : [];
      if (videoTab === "flf2vid") {
        return [videoFirstFrame, videoLastFrame].filter((x): x is string => Boolean(x));
      }
      if (videoTab === "ref2vid") return [...videoRefImages];
      return [];
    })();

    // Auto-bind @Character mentions to reference slots in Ref2Img / Edit / Ref2VA
    let effectiveLlmPrompt = llmInputPrompt;
    const activeImageRoles: string[] =
      reqSection === "videos" && videoTab === "ref2vid"
        ? activeImages.map((_, i) => videoRefImageRoles[i] || "")
        : [];
    const isRefMode =
      (reqSection === "images" && (imageTab === "ref2img" || imageTab === "edit")) ||
      (reqSection === "videos" && videoTab === "ref2vid");
    if (isRefMode && workspacePath && effectiveLlmPrompt.includes("@")) {
      try {
        const cards = await listCharacters(workspacePath);
        const lowPrompt = effectiveLlmPrompt.toLowerCase();
        const maxRefs =
          reqSection === "images"
            ? imageTab === "edit"
              ? 4
              : promptStateRef.current.imageBaseModel === "qwen_21"
              ? 10
              : 4
            : 9;
        const isQwen21 =
          reqSection === "images" && promptStateRef.current.imageBaseModel === "qwen_21";
        const isVideoRef2VA = reqSection === "videos" && videoTab === "ref2vid";
        const bindingNotes: string[] = [];
        const newlyAddedRefs: string[] = [];
        const newlyAddedRoles: string[] = [];

        const matchedCards = cards.filter((card) =>
          lowPrompt.includes(`@${card.handle}`.toLowerCase())
        );
        const perCharPanelBudget =
          matchedCards.length <= 1 ? 4 : matchedCards.length === 2 ? 3 : 2;
        const panelPriority = (role: string): number => {
          switch (role) {
            case "face_front":
            case "expr_neutral":
              return 0;
            case "body_front":
              return 1;
            case "face_3q":
            case "face_3q_right":
            case "body_3q":
              return 2;
            case "body_side":
            case "face_profile_left":
              return 3;
            case "body_back":
            case "face_back":
              return 4;
            default:
              return 5;
          }
        };

        for (const card of matchedCards) {
          const token = `@${card.handle}`;
          const usePanels =
            isVideoRef2VA &&
            card.ref2va_export_mode !== "sheet" &&
            Array.isArray(card.panels) &&
            card.panels.length > 0;

          const cardSlots: { slotNum: number; tag: string }[] = [];

          if (usePanels && card.panels) {
            const sortedPanels = [...card.panels].sort(
              (a, b) => panelPriority(a.role) - panelPriority(b.role) || a.order - b.order
            );
            let taken = 0;
            for (const p of sortedPanels) {
              if (taken >= perCharPanelBudget) break;
              const pPath = p.path?.trim();
              if (!pPath) continue;
              let slotIdx = activeImages.findIndex(
                (x) => x.trim().toLowerCase() === pPath.toLowerCase()
              );
              const roleTag = p.headless ? `${p.role}, headless` : p.role;
              if (slotIdx === -1 && activeImages.length < maxRefs) {
                activeImages.push(pPath);
                activeImageRoles.push(roleTag);
                newlyAddedRefs.push(pPath);
                newlyAddedRoles.push(roleTag);
                slotIdx = activeImages.length - 1;
              } else if (slotIdx >= 0 && !activeImageRoles[slotIdx]) {
                activeImageRoles[slotIdx] = roleTag;
              }
              if (slotIdx >= 0) {
                const slotNum = slotIdx + 1;
                cardSlots.push({ slotNum, tag: `<Picture ${slotNum}>` });
                taken += 1;
              }
            }
          }

          if (cardSlots.length === 0) {
            const imgPath = card.image_path?.trim();
            if (!imgPath) continue;

            let slotIdx = activeImages.findIndex(
              (p) => p.trim().toLowerCase() === imgPath.toLowerCase()
            );
            if (slotIdx === -1 && activeImages.length < maxRefs) {
              activeImages.push(imgPath);
              if (isVideoRef2VA) activeImageRoles.push("character_sheet");
              newlyAddedRefs.push(imgPath);
              newlyAddedRoles.push("character_sheet");
              slotIdx = activeImages.length - 1;
            }
            if (slotIdx >= 0) {
              const slotNum = slotIdx + 1;
              const tag = isQwen21
                ? `<image${slotNum}>`
                : isVideoRef2VA
                ? `<Picture ${slotNum}>`
                : `Picture ${slotNum}`;
              cardSlots.push({ slotNum, tag });
            }
          }

          if (cardSlots.length > 0) {
            const primary = cardSlots[0];
            const tagList = cardSlots.map((s) => s.tag).join(", ");
            const escapedToken = token.replace(/[.*+?^${}()|[\]\\]/g, "\\$&");
            effectiveLlmPrompt = effectiveLlmPrompt.replace(
              new RegExp(escapedToken, "gi"),
              cardSlots.length > 1
                ? `персонаж с референсов ${tagList}` // i18n-ignore
                : `персонаж с референса ${primary.slotNum} (${primary.tag})` // i18n-ignore
            );
            bindingNotes.push(
              cardSlots.length > 1
                ? `Референсы ${tagList} — чистые ракурсы персонажа (@${card.handle}). НЕ описывай заново лицо и волосы текстом — ссылайся на ${primary.tag} (или указанные ракурсы), описывай действие, одежду (если безликий headless-слот — бери одежду оттуда, лицо только из face_front) и окружение.` // i18n-ignore
                : `Референс ${primary.slotNum} (${primary.tag}) — источник внешности персонажа. В "prompt_en" НЕ расписывай текстом его лицо, возраст, глаза, волосы, бороду или телосложение — просто ссылайся на ${primary.tag} (например, "the person from ${primary.tag}, preserving their exact face, hair, and build") и подробно описывай только позу, действие, одежду, взаимодействие с другими референсами, окружение и свет. Категорически НЕ копируй коллаж, несколько ракурсов или белый фон.` // i18n-ignore
            );
          }
        }

        if (newlyAddedRefs.length > 0) {
          if (reqSection === "images" && imageTab === "ref2img") {
            setRefImages((prev) => {
              const merged = [...prev];
              for (const p of newlyAddedRefs) {
                if (!merged.includes(p) && merged.length < maxRefs) merged.push(p);
              }
              return merged;
            });
          } else if (reqSection === "images" && imageTab === "edit") {
            setEditRefImages((prev) => {
              const merged = [...prev];
              for (const p of newlyAddedRefs) {
                if (p !== editBaseImage && !merged.includes(p) && merged.length < 3) {
                  merged.push(p);
                }
              }
              return merged;
            });
          } else if (reqSection === "videos" && videoTab === "ref2vid") {
            setVideoRefImages((prev) => {
              const merged = [...prev];
              for (const p of newlyAddedRefs) {
                if (!merged.includes(p) && merged.length < 9) merged.push(p);
              }
              return merged;
            });
            setVideoRefImageRoles((prev) => {
              const merged = [...prev];
              for (let i = 0; i < newlyAddedRefs.length; i++) {
                if (merged.length < 9) merged.push(newlyAddedRoles[i] || "");
              }
              return merged;
            });
          }
        }

        if (bindingNotes.length > 0) {
          effectiveLlmPrompt = `${effectiveLlmPrompt}\n\n[ПРИВЯЗКА ПЕРСОНАЖЕЙ К РЕФЕРЕНСАМ: ${bindingNotes.join(" ")}]`; // i18n-ignore
        }
      } catch {
        // ignore character lookup failures
      }
    }

    if (!llmInputPrompt && activeImages.length === 0) {
      const warnMsg = t("assets.app.warnEmptyPromptOrImg");
      setLastQaError(warnMsg);
      addLog(warnMsg, "warn");
      return null;
    }

    const wasIdle = llamaStatus === "idle";
    const formatErr = (err: unknown): string =>
      typeof err === "string" ? err : err instanceof Error ? err.message : String(err);

    setLastQaError(null);
    setPromptState((prev) => ({ ...prev, isEnhancing: true, enhanceError: null }));
    setLlamaStatus("busy");

    if (workspacePath && wasIdle) {
      addLog(t("assets.app.logLlamaStart"), "info", "llama");
      try {
        await ensureLlmReady(workspacePath);
      } catch (e) {
        const errMsg = formatErr(e);
        addLog(t("assets.app.logLlamaStartErr", { error: errMsg }), "error", "llama");
        setLastQaError(errMsg);
        setPromptState((prev) => ({ ...prev, isEnhancing: false, enhanceError: errMsg }));
        setLlamaStatus("idle");
        return null;
      }
    }

    addLog(
      activeImages.length > 0
        ? t("assets.app.logLlamaVlm", { count: activeImages.length, text: raw || t("assets.app.byImageFallback") })
        : t("assets.app.logLlamaText", { text: raw }),
      "info",
      "llama"
    );

    try {
      const skillId = tab === "ref2img" ? "image_ref" : `${category}_${tab}`;

      const vlmMaxDim =
        activeImages.length >= 7 ? 384 : activeImages.length >= 5 ? 448 : 512;
      const vlmImages =
        activeImages.length > 0
          ? await Promise.all(
              activeImages.map((src) => downscaleImageForVlm(convertFileSrc(src), vlmMaxDim))
            )
          : [];

      const effectiveLoraMode: LoRAMode =
        promptState.loraMode === "manual" && promptState.loras.length === 0
          ? "auto"
          : promptState.loraMode;

      const effectiveEnhanceImageEngine: ImageBaseModel | undefined =
        category === "image"
          ? tab === "charsheet"
            ? promptStateRef.current.imageBaseModel === "qwen_21"
              ? "qwen_21"
              : "base"
            : promptStateRef.current.imageBaseModel
          : undefined;

      const maxVideoDurForEnhance = getMaxVideoDurationForVram(specs?.gpu.vram_gb);
      const clampedVideoDurForEnhance = Math.max(
        5,
        Math.min(promptStateRef.current.videoDuration ?? 5, maxVideoDurForEnhance)
      );

      const res = await enhancePrompt({
        prompt: effectiveLlmPrompt,
        category,
        tab,
        skill_id: skillId,
        lora_mode: effectiveLoraMode,
        manual_loras:
          effectiveLoraMode === "off"
            ? []
            : promptState.loras.map((l) => ({
                id: l.id,
                filename: l.filename,
                weight: l.weight,
                reason: l.reason,
              })),
        workspace_path: workspacePath,
        images: vlmImages.length > 0 ? vlmImages : undefined,
        image_engine: effectiveEnhanceImageEngine,
        user_negative_prompt:
          category === "video" || promptState.negativePromptIsAuto
            ? undefined
            : promptState.negativePrompt?.trim() || undefined,
        temperature_mode: effectiveTemperatureMode,
        edit_preset: reqSection === "images" && imageTab === "edit" ? editPreset : undefined,
        duration_seconds: category === "video" ? clampedVideoDurForEnhance : undefined,
        no_speech: category === "video" ? Boolean(promptState.videoNoSpeech) : undefined,
        ref_video_count:
          category === "video" && tab === "ref2vid" ? videoRefVideos.length : undefined,
        ref_video_audio_flags:
          category === "video" && tab === "ref2vid" && videoRefVideos.length > 0
            ? videoRefVideos.map((_, i) => Boolean(videoRefVideoAudioFlags[i]))
            : undefined,
        ref_audio_count:
          category === "video" && tab === "ref2vid" ? videoRefAudios.length : undefined,
        charsheet_clothing_mode:
          category === "image" && tab === "charsheet" ? csClothingMode : undefined,
        charsheet_gender:
          category === "image" && tab === "charsheet" ? csGender : undefined,
        charsheet_style:
          category === "image" && tab === "charsheet" ? csStyle : undefined,
        reference_image_roles:
          category === "video" &&
          tab === "ref2vid" &&
          activeImageRoles.some((r) => Boolean(r && r.trim()))
            ? activeImageRoles
            : undefined,
        ideogram_json_mode:
          category === "image" && effectiveEnhanceImageEngine === "ideogram46"
            ? tab === "edit" && promptStateRef.current.ideogramOutpaintEnabled
              ? false
              : promptStateRef.current.ideogramJsonMode ?? true
            : undefined,
        ideogram_text_boxes: (() => {
          if (category !== "image" || effectiveEnhanceImageEngine !== "ideogram46") {
            return undefined;
          }
          const rawBoxes =
            tab === "txt2img" && promptStateRef.current.ideogramTextBoxesEnabled
              ? promptStateRef.current.ideogramTextBoxes || []
              : tab === "edit" && promptStateRef.current.ideogramEditTextBoxesEnabled
              ? promptStateRef.current.ideogramEditTextBoxes || []
              : [];
          const filtered = rawBoxes.filter((b) =>
            tab === "edit" && b.action === "remove"
              ? true
              : b.text.trim().length > 0
          );
          if (filtered.length === 0) return undefined;
          return filtered.map((b) => {
            const cx = b.x + b.w / 2;
            const cy = b.y + b.h / 2;
            const v = cy < 0.35 ? "top" : cy > 0.65 ? "bottom" : "middle";
            const h = cx < 0.35 ? "left" : cx > 0.65 ? "right" : "center";
            const zone = v === "middle" && h === "center" ? "center" : `${v}-${h}`;
            return {
              x: b.x,
              y: b.y,
              w: b.w,
              h: b.h,
              text: b.text.trim(),
              style: b.style.trim(),
              zone,
              align: b.align || "center",
              font_style: b.font_style || "auto",
              font_size: b.font_size || "l",
              color_hex: b.color_hex || "#FFFFFF",
              effect: b.effect || "none",
              action: tab === "edit" ? b.action || "add" : undefined,
            };
          });
        })(),
      });

      const mappedLoras: LoraItem[] = res.selected_loras.map((sl) => {
        const regMatch = registryLoras.find(
          (r) =>
            (sl.id && r.id === sl.id) ||
            r.filename.toLowerCase() === sl.filename.toLowerCase()
        );
        return {
          id: sl.id || regMatch?.id || sl.filename,
          name: regMatch?.name || sl.filename.replace(/\.safetensors$/i, "").replace(/[_-]+/g, " "),
          filename: sl.filename,
          weight: sl.weight,
          reason: sl.reason || regMatch?.description,
          recommendedRange: regMatch?.recommended_range,
          isAutoSelected: !regMatch?.always_on,
        };
      });

      const wantsAnime =
        /(аним[еэ]|anime|манга|manga|2d|cel shading|хентай|hentai)/i.test(raw) || // i18n-ignore
        mappedLoras.some(
          (l) =>
            /(anime|inkriot|pixar|arcane|niji)/i.test(l.filename) &&
            !/(2real|to_real|art2photo)/i.test(l.filename)
        );
      const wantsConcealed =
        (/(скрыт|прикрыт|без обнаж|без порно|не видно|спрятан|concealed|covered|hidden|not nude|no nudity)/i.test( // i18n-ignore
          raw
        ) ||
          (/эротик/i.test(raw) && /(трусик|бель|пеньюар|panties|lingerie)/i.test(raw))) && // i18n-ignore
        !/(полностью гол|полностью обнаж|completely nude|fully naked)/i.test(raw); // i18n-ignore

      setPromptState((prev) => {
        const curActiveKey = getTabKey(
          activeSectionRef.current,
          imageTabRef.current,
          videoTabRef.current
        );
        const computeNextLoras = (
          mode: LoRAMode,
          currentLoras: LoraItem[],
          _baseModel: PromptState["imageBaseModel"]
        ) => {
          if (mode === "auto") {
            const baseLoras = currentLoras.filter((l) => {
              if (l.isAutoSelected) return false;
              const lf = l.filename.toLowerCase();
              if (reqSection === "images" && wantsAnime && lf.includes("realismslider")) {
                return false;
              }
              if (reqSection === "images" && wantsConcealed && lf.includes("hmnsfw")) {
                return false;
              }
              return true;
            });

            const merged: LoraItem[] = [...baseLoras];
            for (const ml of mappedLoras) {
              const idx = merged.findIndex(
                (existing) => existing.filename.toLowerCase() === ml.filename.toLowerCase()
              );
              if (idx >= 0) {
                merged[idx] = {
                  ...merged[idx],
                  recommendedRange: merged[idx].recommendedRange ?? ml.recommendedRange,
                  reason: merged[idx].reason || ml.reason,
                };
              } else {
                merged.push(ml);
              }
            }
            return merged;
          }
          if (mode === "off") return [];
          return currentLoras;
        };

        if (curActiveKey === targetTabKey) {
          const nextMode =
            prev.loraMode === "manual" && prev.loras.length === 0 ? "auto" : prev.loraMode;
          const nextLoras = computeNextLoras(nextMode, prev.loras, prev.imageBaseModel);
          const nextState: PromptState = {
            ...prev,
            promptEn: res.prompt_en,
            promptRu: res.prompt_ru,
            negativePrompt: res.negative_prompt ?? "",
            negativePromptIsAuto: prev.negativePromptIsAuto !== false || !prev.negativePrompt?.trim(),
            loras: nextLoras,
            loraMode: nextMode,
            isEnhancing: false,
            enhanceError: null,
          };
          tabSnapshotsRef.current[targetTabKey] = {
            userPrompt: nextState.userPrompt,
            promptRu: nextState.promptRu,
            promptEn: nextState.promptEn,
            negativePrompt: nextState.negativePrompt,
            loras: nextState.loras,
            loraMode: nextState.loraMode,
            enhanceError: null,
            currentResult: currentResultRef.current,
            sessionFrames: sessionFramesRef.current,
          };
          promptStateRef.current = nextState;
          return nextState;
        }

        const cached = tabSnapshotsRef.current[targetTabKey];
        if (cached) {
          const cachedLoras = computeNextLoras(
            cached.loraMode,
            cached.loras || [],
            prev.imageBaseModel
          );
          tabSnapshotsRef.current[targetTabKey] = {
            ...cached,
            promptEn: res.prompt_en,
            promptRu: res.prompt_ru,
            negativePrompt: res.negative_prompt ?? "",
            loras: cachedLoras,
            enhanceError: null,
          };
        }
        return { ...prev, isEnhancing: false };
      });
      setLlamaStatus("ready");
      if (reqSection === "images" && tab === "charsheet") {
        lastEnhancedCharsheetRawRef.current = raw;
        lastEnhancedCharsheetEngineRef.current =
          effectiveEnhanceImageEngine === "qwen_21" ? "qwen_21" : "base";
      }
      addLog(
        t("assets.app.logLlamaEnhanced", { count: mappedLoras.length }),
        "info",
        "llama"
      );
      playPromptReadySound();
      return res.prompt_en;
    } catch (e) {
      const errMsg = formatErr(e);
      addLog(t("assets.app.logLlamaEnhanceErr", { error: errMsg }), "error", "llama");
      setLastQaError(errMsg);
      setPromptState((prev) => ({ ...prev, isEnhancing: false, enhanceError: errMsg }));
      setLlamaStatus("idle");
      return null;
    }
  };

  const videoDurationRef = useRef(promptState.videoDuration ?? 5);
  videoDurationRef.current = promptState.videoDuration ?? 5;

  // Listen to ComfyUI generation events
  const galleryUpscaleJobIdsRef = useRef<Set<string>>(new Set());
  const comparisonGridJobIdsRef = useRef<Set<string>>(new Set());
  const studioUpscaleMetaRef = useRef<{
    jobId: string;
    engineLabel: string;
    prompt?: string;
    seed?: number;
    isCharacterSheet?: boolean;
  } | null>(null);

  useEffect(() => {
    let disposed = false;
    let unlistenProgress: (() => void) | undefined;
    let unlistenComplete: (() => void) | undefined;
    let unlistenError: (() => void) | undefined;

    onGenerationProgress((p) => {
      if (disposed) return;
      if (
        p.job_id &&
        ((charSwapActiveJobIdRef.current && p.job_id === charSwapActiveJobIdRef.current) ||
          (remasterActiveJobIdRef.current && p.job_id === remasterActiveJobIdRef.current) ||
          galleryUpscaleJobIdsRef.current.has(p.job_id) ||
          comparisonGridJobIdsRef.current.has(p.job_id))
      ) {
        return;
      }
      setGenerationProgress(p);
      if (p.step > 0) {
        const now = Date.now();
        const run = etaRunRef.current;
        if (run) {
          if (run.firstStepAt === undefined || p.step < (run.lastStep ?? 0)) {
            run.firstStepAt = now;
            run.firstStep = p.step;
          }
          run.lastStepAt = now;
          run.lastStep = p.step;
          run.totalSteps = p.total_steps;
        }
        addLog(`[Sampler] ${p.phase} — ${p.percent.toFixed(0)}%`, "sampler", "comfy");
      }
    }).then((fn) => {
      if (disposed) {
        fn();
      } else {
        unlistenProgress = fn;
      }
    });

    onGenerationComplete((payload) => {
      if (disposed) return;
      if (
        payload.job_id &&
        charSwapActiveJobIdRef.current &&
        payload.job_id === charSwapActiveJobIdRef.current
      ) {
        markCharSwapJobFinished(payload.job_id, payload.output_path || null, null);
        charSwapActiveJobIdRef.current = null;
        setCharSwapActiveJobId(null);
        return;
      }
      if (
        payload.job_id &&
        remasterActiveJobIdRef.current &&
        payload.job_id === remasterActiveJobIdRef.current
      ) {
        markRemasterJobFinished(payload.job_id, payload.output_path || null, null);
        remasterActiveJobIdRef.current = null;
        setRemasterActiveJobId(null);
        return;
      }
      if (payload.job_id && queueActiveMapRef.current.has(payload.job_id)) {
        const qId = queueActiveMapRef.current.get(payload.job_id)!;
        queueActiveMapRef.current.delete(payload.job_id);
        if (queueWsPathRef.current) {
          void queueUpdateJobStatus(
            queueWsPathRef.current,
            qId,
            "completed",
            payload.output_path || null,
            null
          ).then(() => queueListJobs(queueWsPathRef.current).then(setQueueJobs));
        }
      }
      if (payload.job_id && comparisonGridJobIdsRef.current.has(payload.job_id)) {
        return;
      }
      if (payload.job_id && galleryUpscaleJobIdsRef.current.has(payload.job_id)) {
        galleryUpscaleJobIdsRef.current.delete(payload.job_id);
        if (galleryUpscaleJobIdsRef.current.size === 0) {
          setIsGalleryUpscaling(false);
        }
        if (!promptStateRef.current.isGenerating) {
          setGenerationProgress(null);
        }
        const outPath = payload.output_path || payload.output_filename || "";
        addLog(t("assets.app.logUpscaleGalleryDone", { file: payload.output_filename || outPath }), "info", "comfy");
        playGenerationCompleteSound();
        return;
      }
      setLastQaError(null);
      const run = etaRunRef.current;
      if (run) {
        const now = Date.now();
        const warmupMs = run.firstStepAt ? run.firstStepAt - run.startedAt : undefined;
        const stepDelta = (run.lastStep ?? 0) - (run.firstStep ?? 0);
        const stepMs =
          run.firstStepAt && run.lastStepAt && stepDelta > 0
            ? (run.lastStepAt - run.firstStepAt) / stepDelta
            : undefined;
        const tailMs = run.lastStepAt ? now - run.lastStepAt : undefined;
        saveEtaSample(run.key, { warmupMs, stepMs, tailMs });
        etaRunRef.current = null;
      }
      const pendingBatch = batchQueueRef.current;
      const hasMoreInBatch = Boolean(pendingBatch && pendingBatch.remaining > 0);
      if (!hasMoreInBatch) {
        batchQueueRef.current = null;
        setPromptState((prev) => ({ ...prev, isGenerating: false }));
        playGenerationCompleteSound();
      }
      const outPath = payload.output_path || payload.output_filename || "";
      addLog(
        t("assets.app.logGenDone", { file: payload.output_filename || outPath }),
        "info",
        "comfy"
      );

      const targetKey =
        generatingTabKeyRef.current ||
        getTabKey(activeSectionRef.current, imageTabRef.current, videoTabRef.current);
      const curKey = getTabKey(
        activeSectionRef.current,
        imageTabRef.current,
        videoTabRef.current
      );
      generatingTabKeyRef.current = null;

      const isTargetCurrent = targetKey === curKey;
      const targetSnap = !isTargetCurrent ? tabSnapshotsRef.current[targetKey] : undefined;
      const framePrompt = isTargetCurrent
        ? promptStateRef.current.promptEn || promptStateRef.current.userPrompt
        : targetSnap?.promptEn || targetSnap?.userPrompt || "";
      const isCs = targetKey === "images:charsheet";
      const isVid =
        targetKey.startsWith("videos:") ||
        outPath.toLowerCase().endsWith(".mp4") ||
        outPath.toLowerCase().endsWith(".webm");

      const studioUpscaleMeta =
        studioUpscaleMetaRef.current &&
        (!payload.job_id || studioUpscaleMetaRef.current.jobId === payload.job_id)
          ? studioUpscaleMetaRef.current
          : null;
      if (studioUpscaleMeta) {
        studioUpscaleMetaRef.current = null;
      }

      const frameEngineLabel = studioUpscaleMeta
        ? studioUpscaleMeta.engineLabel
        : isVid
        ? "MiniMax H3"
        : outPath.toLowerCase().includes("moss") ||
          promptStateRef.current.imageBaseModel === "moss_mix"
        ? "MOSS PM"
        : outPath.toLowerCase().includes("ideogram") ||
          promptStateRef.current.imageBaseModel === "ideogram46"
        ? "Ideogram 4.6"
        : outPath.toLowerCase().includes("qwen") ||
          promptStateRef.current.imageBaseModel === "qwen_21"
        ? "Qwen Image 2.1"
        : "FLUX Klein 9B";

      const newFrame: SessionFrame = {
        id: `frame_${Date.now()}`,
        url: outPath,
        filePath: payload.output_path || undefined,
        assetId: payload.asset_id || undefined,
        isFavorite: false,
        prompt: studioUpscaleMeta?.prompt || framePrompt,
        seed: studioUpscaleMeta?.seed ?? promptStateRef.current.seed,
        isCharacterSheet: studioUpscaleMeta?.isCharacterSheet ?? isCs,
        isVideo: isVid,
        engineLabel: frameEngineLabel,
        duration: isVid ? videoDurationRef.current : undefined,
        createdAt: new Date().toISOString(),
        hasAlpha: Boolean(
          !isVid &&
            ((promptStateRef.current.imageBaseModel === "qwen_21" &&
              promptStateRef.current.transparentBg) ||
              (imageTabRef.current === "presets" &&
                (payload.output_path || "").toLowerCase().endsWith(".png") &&
                activePresetKind === "remove_bg"))
        ),
      };

      if (isTargetCurrent) {
        setCurrentResult(newFrame);
        setSessionFrames((prev) => {
          const deduped = prev.filter(
            (f) => !(newFrame.filePath && f.filePath === newFrame.filePath) && f.url !== newFrame.url
          );
          return [newFrame, ...deduped.slice(0, 19)];
        });
      } else if (targetSnap) {
        const deduped = targetSnap.sessionFrames.filter(
          (f) => !(newFrame.filePath && f.filePath === newFrame.filePath) && f.url !== newFrame.url
        );
        tabSnapshotsRef.current[targetKey] = {
          ...targetSnap,
          currentResult: newFrame,
          sessionFrames: [newFrame, ...deduped.slice(0, 19)],
        };
      } else {
        tabSnapshotsRef.current[targetKey] = {
          userPrompt: "",
          promptRu: "",
          promptEn: "",
          negativePrompt: "",
          loras: null,
          loraMode: "auto",
          enhanceError: null,
          currentResult: newFrame,
          sessionFrames: [newFrame],
        };
      }

      if (hasMoreInBatch && pendingBatch) {
        const nextIdx = pendingBatch.completed + 2;
        const total = pendingBatch.total;
        const nextSeed = promptStateRef.current.randomSeed
          ? Math.floor(Math.random() * 1000000000)
          : pendingBatch.nextSeed;
        batchQueueRef.current = {
          ...pendingBatch,
          remaining: pendingBatch.remaining - 1,
          completed: pendingBatch.completed + 1,
          nextSeed: nextSeed + 1,
        };
        addLog(t("assets.app.logBatchStart", { idx: nextIdx, total, seed: nextSeed }), "info", "comfy");
        void executeGenerationRef.current?.(pendingBatch.promptText, nextSeed, true);
      }
    }).then((fn) => {
      if (disposed) {
        fn();
      } else {
        unlistenComplete = fn;
      }
    });

    onGenerationError((payload) => {
      if (disposed) return;
      if (
        payload.job_id &&
        charSwapActiveJobIdRef.current &&
        payload.job_id === charSwapActiveJobIdRef.current
      ) {
        markCharSwapJobFinished(payload.job_id, null, payload.error || t("assets.app.errGenFailed"));
        charSwapActiveJobIdRef.current = null;
        setCharSwapActiveJobId(null);
        return;
      }
      if (
        payload.job_id &&
        remasterActiveJobIdRef.current &&
        payload.job_id === remasterActiveJobIdRef.current
      ) {
        markRemasterJobFinished(payload.job_id, null, payload.error || t("assets.app.errRemasterFailed"));
        remasterActiveJobIdRef.current = null;
        setRemasterActiveJobId(null);
        return;
      }
      if (payload.job_id && queueActiveMapRef.current.has(payload.job_id)) {
        const qId = queueActiveMapRef.current.get(payload.job_id)!;
        queueActiveMapRef.current.delete(payload.job_id);
        if (queueWsPathRef.current) {
          void queueUpdateJobStatus(
            queueWsPathRef.current,
            qId,
            "failed",
            null,
            payload.error || t("assets.app.errGenFailed")
          ).then(() => queueListJobs(queueWsPathRef.current).then(setQueueJobs));
        }
      }
      if (payload.job_id && comparisonGridJobIdsRef.current.has(payload.job_id)) {
        return;
      }
      if (payload.job_id && galleryUpscaleJobIdsRef.current.has(payload.job_id)) {
        galleryUpscaleJobIdsRef.current.delete(payload.job_id);
        if (galleryUpscaleJobIdsRef.current.size === 0) {
          setIsGalleryUpscaling(false);
        }
        if (!promptStateRef.current.isGenerating) {
          setGenerationProgress(null);
        }
        addLog(t("assets.app.logUpscaleErr", { error: payload.error }), "error", "comfy");
        return;
      }
      batchQueueRef.current = null;
      generatingTabKeyRef.current = null;
      setPromptState((prev) => ({ ...prev, isGenerating: false }));
      reportGenerationError(
        payload.error,
        "comfy",
        t("assets.app.logComfyErr", { error: payload.error })
      );
    }).then((fn) => {
      if (disposed) {
        fn();
      } else {
        unlistenError = fn;
      }
    });

    return () => {
      disposed = true;
      if (unlistenProgress) unlistenProgress();
      if (unlistenComplete) unlistenComplete();
      if (unlistenError) unlistenError();
    };
  }, [addLog]);

  const executeGeneration = async (
    promptText: string,
    overrideSeed?: number,
    isBatchContinuation = false
  ) => {
    const trimmed = promptText.trim();
    const isAdonisRestoreMode =
      section === "images" &&
      imageTab === "presets" &&
      activePresetKind === "adonis_restore";
    const isPixelArtCleanMode =
      section === "images" &&
      imageTab === "presets" &&
      activePresetKind === "pixel_art_clean";
    const isCharSheetWithRef =
      section === "images" && imageTab === "charsheet" && hasAnyCsRef;
    if (!trimmed && !isCharSheetWithRef && !isAdonisRestoreMode && !isPixelArtCleanMode) {
      const warnMsg = t("assets.app.warnEmptyPrompt");
      setLastQaError(warnMsg);
      addLog(warnMsg, "warn");
      return;
    }

    if (isPixelArtCleanMode) {
      if (!presetBaseImage) {
        addLog(t("assets.app.warnLoadPixelArt"), "warn");
        return;
      }
      setLastQaError(null);
      setPromptState((prev) => ({ ...prev, isGenerating: true }));
      addLog(
        t("assets.app.logPixelArtStart", { preset: pixelArtSettings.preset, export1to1: pixelArtSettings.export1to1 ? t("assets.app.yes") : t("assets.app.no") }),
        "info",
        "comfy"
      );
      try {
        const res = await refinePixelArtImage({
          workspace_path: workspacePath,
          source_image: presetBaseImage,
          preset: pixelArtSettings.preset,
          export_1to1: pixelArtSettings.export1to1,
        });
        const pixelFrame: SessionFrame = {
          id: `pixel_${Date.now()}`,
          url: convertFileSrc(res.output_path),
          filePath: res.output_path,
          assetId: res.asset_id ?? undefined,
          isFavorite: false,
          prompt: t("assets.app.pixelArtPrompt", { w: res.stats.grid_width, h: res.stats.grid_height, colors: res.stats.palette_colors }),
          seed: 0,
          isCharacterSheet: false,
          isVideo: false,
          engineLabel: t("assets.app.pixelArtEngineLabel"),
        };
        setCurrentResult(pixelFrame);
        setSessionFrames((prev) => [pixelFrame, ...prev.slice(0, 29)]);
        playGenerationCompleteSound();
        addLog(
          t("assets.app.logPixelArtDone", { ms: res.stats.elapsed_ms, gw: res.stats.grid_width, gh: res.stats.grid_height, colors: res.stats.palette_colors, ow: res.stats.out_width, oh: res.stats.out_height }),
          "info",
          "comfy"
        );
      } catch (err) {
        const errMsg = t("assets.app.errPixelArt", { error: String(err) });
        reportGenerationError(errMsg, "comfy", errMsg);
      } finally {
        setPromptState((prev) => ({ ...prev, isGenerating: false }));
      }
      return;
    }

    if (isAdonisRestoreMode) {
      if (!presetBaseImage) {
        addLog(t("assets.app.warnLoadRestore"), "warn");
        return;
      }
      generatingTabKeyRef.current = getTabKey(section, imageTab, videoTab);
      setLastQaError(null);
      setPromptState((prev) => ({ ...prev, isGenerating: true }));
      setGenerationProgress(null);
      setGenerationStartedAtMs(Date.now());
      setGenerationEtaKey(`adonis_restore_${adonisSettings.mode}`);
      try {
        await stopLlm();
        setLlamaStatus("idle");
      } catch {
        // ignore
      }
      const adonisSeed =
        overrideSeed ??
        (promptState.seed === -1 ? Math.floor(Math.random() * 1000000000) : promptState.seed);
      addLog(
        t("assets.app.logAdonisStart", { mode: adonisSettings.mode === "deep_qwen" ? t("assets.app.adonisDeepLabel") : adonisSettings.mode === "fast" ? t("assets.app.adonisFastLabel") : t("assets.app.adonisTwoPassLabel"), size: adonisSettings.targetSize, colors: adonisSettings.preserveColors ? t("assets.app.preserveColorsYes") : t("assets.app.preserveColorsNo") }),
        "info",
        "comfy"
      );
      try {
        const jobId = await restoreImageAdonis({
          workspace_path: workspacePath,
          source_image: presetBaseImage,
          mode: adonisSettings.mode,
          target_size: adonisSettings.targetSize,
          preserve_colors: adonisSettings.preserveColors,
          user_wish: trimmed || null,
          seed: adonisSeed,
        });
        addLog(t("assets.app.logAdonisQueued", { jobId }), "info", "comfy");
      } catch (err) {
        const errMsg = t("assets.app.errAdonisStart", { error: String(err) });
        reportGenerationError(errMsg, "comfy", errMsg);
        setPromptState((prev) => ({ ...prev, isGenerating: false }));
      }
      return;
    }

    generatingTabKeyRef.current = getTabKey(section, imageTab, videoTab);
    setLastQaError(null);
    setGenerationErrorToast(null);
    setPromptState((prev) => ({ ...prev, isGenerating: true }));
    setGenerationProgress(null);
    const startNow = Date.now();
    setGenerationStartedAtMs(startNow);

    try {
      // Release VRAM from llama-server before starting heavy generation
      try {
        const unloaded = await stopLlm();
        setLlamaStatus("idle");
        if (unloaded) {
          addLog(t("assets.app.logVramFreed"), "info");
        }
      } catch (e) {
        console.warn("stopLlm error:", e);
      }

    // Determine mode
    let genMode: ImageGenerationMode = "txt2img";
    if (section === "images") {
      if (imageTab === "ref2img") genMode = "ref2img";
      else if (imageTab === "edit" || imageTab === "presets") genMode = "inpaint";
      else if (imageTab === "charsheet") genMode = "character_sheet";
    }

    // Determine dimensions
    let width = 1024;
    let height = 1024;
    if (genMode === "character_sheet") {
      if (csLayout === "head_6" || csLayout === "head6") {
        width = 2316;
        height = 1798;
      } else if (csLayout === "standard_5" || csLayout === "standard5") {
        width = 2386;
        height = 1286;
      } else if (csLayout === "outfit_4" || csLayout === "outfit4") {
        width = 2322;
        height = 1152;
      } else {
        width = 2514;
        height = 1280;
      }
    } else if (genMode === "inpaint" && imageTab === "presets" && presetSourceDims) {
      const vramGb = specs?.gpu?.vram_gb ?? 12;
      const isQwenPreset = (promptState.imageBaseModel ?? "qwen_21") === "qwen_21";
      const srcAspect =
        Math.max(presetSourceDims.width, presetSourceDims.height) /
        Math.max(1, Math.min(presetSourceDims.width, presetSourceDims.height));
      const isUltraWide = srcAspect >= 1.95;
      const presetMaxArea =
        vramGb >= 23 ? 1792 * 1536 : vramGb >= 15 ? 1536 * 1536 : 1280 * 1024;
      const presetMaxLong = isUltraWide
        ? vramGb >= 23
          ? 2560
          : vramGb >= 15
          ? 2304
          : 1920
        : vramGb >= 23
        ? 2048
        : vramGb >= 15
        ? 1920
        : 1536;
      const dims = computeEditTargetDimensions(
        presetSourceDims.width,
        presetSourceDims.height,
        {
          maxArea: presetMaxArea,
          maxLong: presetMaxLong,
          align: isQwenPreset ? 32 : 64,
        }
      );
      width = dims.width;
      height = dims.height;
    } else if (genMode === "inpaint" && editSourceDims) {
      const targetSrcW =
        editExpandMode && editOutpaintPad
          ? editSourceDims.width + editOutpaintPad.left + editOutpaintPad.right
          : editSourceDims.width;
      const targetSrcH =
        editExpandMode && editOutpaintPad
          ? editSourceDims.height + editOutpaintPad.top + editOutpaintPad.bottom
          : editSourceDims.height;
      const dims = computeEditTargetDimensions(targetSrcW, targetSrcH);
      width = dims.width;
      height = dims.height;
    } else {
      const dims = resolveImageDimensions(promptState);
      width = dims.width;
      height = dims.height;
    }

    const resolvedSeed =
      overrideSeed !== undefined
        ? overrideSeed
        : promptState.randomSeed
        ? Math.floor(Math.random() * 1000000000)
        : promptState.seed;

    if (overrideSeed !== undefined || promptState.randomSeed) {
      setPromptState((prev) => ({ ...prev, seed: resolvedSeed }));
    }

    let resolvedPromptText = trimmed;
    let resolvedCharRefImages: string[] = [];
    if (workspacePath && trimmed.includes("@")) {
      try {
        const resMentions = await resolveCharacterMentions(workspacePath, trimmed);
        if (resMentions.matched_cards.length > 0) {
          resolvedPromptText = resMentions.expanded_prompt;
          resolvedCharRefImages = resMentions.reference_images;
          addLog(
            `${t("assets.app.logRefMentions", { names: "" })}${resMentions.matched_cards
              .map((c) => `@${c.handle}`)
              .join(", ")}`,
            "info"
          );
        }
      } catch (e) {
        console.warn("resolveCharacterMentions failed:", e);
      }
    }

    const activeLoras =
      promptState.loraMode === "off"
        ? []
        : promptState.loras.map((l) => ({
            name: l.filename,
            weight: l.weight,
            on: true,
          }));

    if (section === "videos") {
      const vMode: VideoGenerationMode = mapVideoTabToMode(videoTab);
      const vRatio = promptState.videoAspectRatio || "16:9";
      const vDims = resolveVideoDimensions(promptState, specs?.gpu.vram_gb);
      const fullHdDims = resolveVideoFullHdDimensions(vRatio);
      const maxDur = getMaxVideoDurationForVram(specs?.gpu.vram_gb);
      const requestedDur = promptState.videoDuration ?? 5;
      const clampedDur = Math.max(5, Math.min(requestedDur, maxDur));
      const snappedDur = snapMinimaxDuration(clampedDur);
      const supportsPiH3 =
        vMode !== "ref2va" &&
        (promptState.videoBaseModel ?? "singularity_v2") !== "10eros_turbo" &&
        isPiH3Installed;
      const validVideoSteps = supportsPiH3 ? [2, 4, 6, 8, 12] : [6, 8, 12];
      const resolvedVideoSteps = vDims.isDraft
        ? 6
        : promptState.steps && validVideoSteps.includes(promptState.steps)
        ? promptState.steps
        : vDims.steps;

      const supportsRtxVsr = Boolean(specs?.gpu?.is_nvidia && specs?.gpu?.is_rtx_20_plus);
      const videoUpscaleActive = !vDims.isDraft && Boolean(promptState.videoEnableUpscaler);
      const reqUpscaleMode = promptState.videoUpscaleMode ?? "fast";
      const resolvedVideoUpscaleMode =
        reqUpscaleMode === "rtx_vsr" && (!supportsRtxVsr || !isRtxVsrInstalled)
          ? "fast"
          : reqUpscaleMode === "quality" && !isSeedvr2Installed
          ? "fast"
          : reqUpscaleMode;

      const vEtaKey = buildEtaKey({
        section: "videos",
        tab: videoTab,
        width: vDims.width,
        height: vDims.height,
        durationSec: clampedDur,
        draftMode: vDims.isDraft,
        upscaleKey: videoUpscaleActive ? resolvedVideoUpscaleMode : "base",
      });
      setGenerationEtaKey(vEtaKey);
      etaRunRef.current = { key: vEtaKey, startedAt: startNow };

      const refVideosSlice = videoTab === "ref2vid" ? videoRefVideos.slice(0, 3) : [];
      const refVideoAudioFlagsSlice = refVideosSlice.map((_, i) =>
        Boolean(videoRefVideoAudioFlags[i])
      );
      const refAudiosSlice = videoTab === "ref2vid" ? videoRefAudios.slice(0, 3) : [];

      const videoReq: VideoGenerateRequest = {
        workspace_path: workspacePath,
        mode: vMode,
        prompt: resolvedPromptText,
        user_prompt: promptState.userPrompt.trim() || undefined,
        prompt_ru: promptState.promptRu || undefined,
        // MiniMax H3 Turbo (CFG = 1.0, BasicGuider) ignores negative prompts
        negative_prompt: undefined,
        draft_mode: vDims.isDraft,
        width: vDims.width,
        height: vDims.height,
        duration_seconds: clampedDur,
        fps: 24,
        steps: resolvedVideoSteps,
        cfg: 1.0,
        sampler: "euler",
        scheduler: "simple",
        seed: resolvedSeed,
        apply_watermark: Boolean(
          watermarkConfig.enabled_by_default && isWatermarkConfigured(watermarkConfig)
        ),
        enable_upscaler: videoUpscaleActive,
        upscale_mode: videoUpscaleActive ? resolvedVideoUpscaleMode : undefined,
        target_width: videoUpscaleActive ? fullHdDims.width : undefined,
        target_height: videoUpscaleActive ? fullHdDims.height : undefined,
        enable_audio: promptState.videoEnableAudio ?? true,
        no_speech: Boolean(promptState.videoNoSpeech),
        selected_loras: activeLoras,
        first_frame:
          videoTab === "img2vid" || videoTab === "flf2vid"
            ? videoFirstFrame || undefined
            : undefined,
        last_frame: videoTab === "flf2vid" ? videoLastFrame || undefined : undefined,
        reference_images:
          videoTab === "ref2vid"
            ? Array.from(new Set([...videoRefImages, ...resolvedCharRefImages])).slice(0, 9)
            : [],
        reference_videos: refVideosSlice,
        reference_video_audio_flags: refVideoAudioFlagsSlice,
        reference_audios: refAudiosSlice,
        ref_image_size: videoTab === "ref2vid" ? videoRefImageSize : undefined,
        codec_opsd_mode:
          videoTab === "ref2vid" &&
          isCodecOpsdInstalled &&
          codecOpsdMode !== "off" &&
          refVideosSlice.length > 0
            ? codecOpsdMode
            : undefined,
        video_base_model:
          promptState.videoBaseModel ??
          (isSingularityV2Installed ? "singularity_v2" : "10eros_turbo"),
      };

      addLog(
        t("assets.app.logVideoSubmit", {
          mode: vMode,
          w: vDims.width,
          h: vDims.height,
          extra: videoUpscaleActive
            ? ` → FullHD ${fullHdDims.width}×${fullHdDims.height} [${resolvedVideoUpscaleMode}]`
            : "",
          dur: snappedDur.exactSec.toFixed(2),
          frames: snappedDur.frames,
          steps: `${resolvedVideoSteps}${resolvedVideoSteps <= 4 ? " (pi-H3)" : ""}`,
          draft: vDims.isDraft ? t("assets.app.draftTag") : "",
          codec: videoReq.codec_opsd_mode
            ? t("assets.app.codecOpsdTag", {
                mode: videoReq.codec_opsd_mode === "extra" ? t("assets.app.codecExtra") : t("assets.app.codecStandard"),
              })
            : "",
          audio: promptState.videoEnableAudio ?? true ? t("assets.app.on") : t("assets.app.off"),
          seed: resolvedSeed,
        }),
        "info",
        "comfy"
      );

      try {
        const jobId = await generateVideo(videoReq);
        addLog(t("assets.app.logVideoQueued", { jobId }), "info", "comfy");
      } catch (err) {
        const msg = String(err);
        reportGenerationError(
          msg,
          "comfy",
          t("assets.app.logVideoSubmitErr", { error: msg })
        );
        setPromptState((prev) => ({ ...prev, isGenerating: false }));
      }
      return;
    }

    const isCharSheetTab = imageTab === "charsheet";
    const useMoss = !isCharSheetTab && promptState.imageBaseModel === "moss_mix" && isMossInstalled;
    const useIdeogram46 =
      !isCharSheetTab &&
      !useMoss &&
      promptState.imageBaseModel === "ideogram46" &&
      isIdeogram46Installed;
    const useQwen21 =
      !useMoss && !useIdeogram46 && promptState.imageBaseModel === "qwen_21" && isQwen21Installed;
    const isDraft = Boolean(promptState.draftMode);
    const activeFamily: "klein" | "moss" | "qwen21" | "ideogram46" = useMoss
      ? "moss"
      : useIdeogram46
      ? "ideogram46"
      : useQwen21
      ? "qwen21"
      : "klein";
    let finalSelectedLoras = activeLoras.filter((l) => {
      const reg = registryLoras.find(
        (r) => r.filename.toLowerCase() === l.name.toLowerCase()
      );
      return resolveLoraFamily(reg, l.name) === activeFamily;
    });
    if (promptState.loraMode === "auto" && !useMoss && !useQwen21 && !useIdeogram46) {
      const lowerCombined = `${trimmed} ${resolvedPromptText}`.toLowerCase();
      const hasConcealed =
        /(без обнаж|без голы|не обнаж|no nudity|without nudity|в трусиках|в купальнике|в бикини|lingerie|bikini|panties|скрыт)/.test( // i18n-ignore
          lowerCombined
        );
      const hasExplicitNsfw =
        /(голая|голый|обнаж|раздеть|раздень|без одежды|соски|вульва|грудь|секс|порно|эротик|nude|naked|unclothed|topless|nipple|vulva|pussy|vagina|genital|nsfw|erotic|explicit)/.test( // i18n-ignore
          lowerCombined
        );
      if (hasExplicitNsfw && !hasConcealed) {
        const snofsReg = registryLoras.find(
          (l) =>
            l.category.toLowerCase() === "image" &&
            l.is_installed &&
            resolveLoraFamily(l, l.filename) === "klein" &&
            l.filename.toLowerCase().includes("snofs")
        );
        if (
          snofsReg &&
          !finalSelectedLoras.some(
            (l) => l.name.toLowerCase() === snofsReg.filename.toLowerCase()
          )
        ) {
          finalSelectedLoras = [
            {
              name: snofsReg.filename,
              weight: 0.7,
              on: true,
            },
            ...finalSelectedLoras,
          ];
        }
      }
    }

    const targetModelFilename = useMoss
      ? "PornMaster_Moss_MIX_V2_int8_convrot.safetensors"
      : useIdeogram46
      ? specs?.preset?.ideogram46_unet || "ideogram_4.6_int8_convrot.safetensors"
      : useQwen21
      ? specs?.preset?.qwen21_unet || "step90000-INT8-ConvRot-comfy.safetensors"
      : specs?.preset?.flux2_unet || undefined;

    const qwen21Steps = isDraft
      ? 4
      : isCharSheetTab
      ? 8
      : Math.min(24, Math.max(4, promptState.steps ?? 8));

    const imgUpscaleKey =
      !isDraft && promptState.hiresFix
        ? promptState.hiresUpscaleMode === "seedvr2" && isSeedvr2Installed
          ? "seedvr2"
          : "nomos"
        : useQwen21 && qwen21Steps > 12
        ? "base24"
        : "base";
    const imgEtaKey = buildEtaKey({
      section: "images",
      tab: imageTab,
      width,
      height,
      draftMode: isDraft,
      upscaleKey: imgUpscaleKey,
    });
    setGenerationEtaKey(imgEtaKey);
    etaRunRef.current = { key: imgEtaKey, startedAt: startNow };

    const req: ImageGenerateRequest = {
      workspace_path: workspacePath,
      mode: genMode,
      prompt: resolvedPromptText,
      prompt_ru: promptState.promptRu || undefined,
      apply_watermark: Boolean(
        watermarkConfig.enabled_by_default && isWatermarkConfigured(watermarkConfig)
      ),
      transparent_bg: Boolean(
        useQwen21 &&
          (promptState.transparentBg ||
            (imageTab === "presets" && activePresetKind === "remove_bg"))
      ),
      negative_prompt:
        isDraft && !useMoss && !useQwen21
          ? undefined
          : promptState.negativePrompt?.trim() || undefined,
      width,
      height,
      steps: useMoss
        ? isDraft
          ? 12
          : promptState.steps && promptState.steps >= 16
          ? promptState.steps
          : imageTab === "txt2img"
          ? 25
          : 28
        : useIdeogram46
        ? promptState.steps && promptState.steps >= 4
          ? promptState.steps
          : 12
        : useQwen21
        ? qwen21Steps
        : isDraft
        ? 4
        : promptState.steps ??
          (imageTab === "ref2img" || imageTab === "charsheet" ? 6 : 4),
      cfg: useMoss
        ? imageTab === "txt2img"
          ? 2.5
          : 4.0
        : useQwen21
        ? 1.0
        : 1.0,
      sampler: useMoss
        ? imageTab === "txt2img"
          ? "er_sde"
          : "euler"
        : "euler",
      scheduler: useMoss
        ? imageTab === "edit"
          ? "normal"
          : "simple"
        : useQwen21
        ? "simple"
        : "beta",
      seed: resolvedSeed,
      hires_fix: isDraft ? false : promptState.hiresFix,
      hires_upscale_mode:
        !isDraft && promptState.hiresFix
          ? promptState.hiresUpscaleMode === "seedvr2" && isSeedvr2Installed
            ? "seedvr2"
            : "nomos"
          : undefined,
      user_prompt: promptState.userPrompt.trim() || undefined,
      draft_mode: isDraft,
      selected_loras: finalSelectedLoras,
      model_filename: targetModelFilename,
      image_engine: useMoss
        ? "moss_mix"
        : useIdeogram46
        ? "ideogram46"
        : useQwen21
        ? "qwen_21"
        : "flux2_klein_9b",
      ideogram_snapback:
        useIdeogram46 && imageTab === "edit"
          ? promptState.ideogramSnapback ?? true
          : undefined,
      ideogram_outpaint:
        useIdeogram46 && imageTab === "edit" && promptState.ideogramOutpaintEnabled
          ? promptState.ideogramOutpaint || {
              pad_left: 0,
              pad_right: 0,
              pad_top: 0,
              pad_bottom: 0,
              rotate_deg: 0,
            }
          : undefined,
      ideogram_edit_boxes:
        useIdeogram46 &&
        imageTab === "edit" &&
        !promptState.ideogramOutpaintEnabled &&
        promptState.ideogramEditBoxesEnabled &&
        (promptState.ideogramEditBoxes?.length ?? 0) > 0
          ? (promptState.ideogramEditBoxes || []).map((b) => ({
              x: b.x,
              y: b.y,
              w: b.w,
              h: b.h,
            }))
          : undefined,
      ideogram_edit_text_boxes:
        useIdeogram46 &&
        imageTab === "edit" &&
        !promptState.ideogramOutpaintEnabled &&
        !promptState.ideogramEditBoxesEnabled &&
        promptState.ideogramEditTextBoxesEnabled
          ? (() => {
              const valid = (promptState.ideogramEditTextBoxes || []).filter(
                (b) => b.action === "remove" || b.text.trim().length > 0
              );
              if (valid.length === 0) return undefined;
              return valid.slice(0, 4).map((b) => {
                const cx = b.x + b.w / 2;
                const cy = b.y + b.h / 2;
                const v = cy < 0.35 ? "top" : cy > 0.65 ? "bottom" : "middle";
                const h = cx < 0.35 ? "left" : cx > 0.65 ? "right" : "center";
                const zone = v === "middle" && h === "center" ? "center" : `${v}-${h}`;
                return {
                  x: b.x,
                  y: b.y,
                  w: b.w,
                  h: b.h,
                  text: b.text.trim(),
                  style: b.style.trim(),
                  zone,
                  align: b.align || "center",
                  font_style: b.font_style || "auto",
                  font_size: b.font_size || "l",
                  color_hex: b.color_hex || "#FFFFFF",
                  effect: b.effect || "none",
                  action: b.action || "add",
                };
              });
            })()
          : undefined,
      nag_strength: promptState.nagStrength ?? "normal",
      ...(() => {
        if (imageTab === "ref2img") {
          const maxSlots = useQwen21 ? 10 : useIdeogram46 ? 5 : 4;
          const outImgs: string[] = [];
          const outModes: RefSlotProcessMode[] = [];
          const seen = new Set<string>();
          for (let i = 0; i < Math.min(maxSlots, refImages.length); i++) {
            const s = (refImages[i] || "").trim();
            if (s && !seen.has(s)) {
              seen.add(s);
              outImgs.push(s);
              outModes.push(refImageModes[i] || "as_is");
            }
          }
          for (const s of resolvedCharRefImages) {
            const t = s.trim();
            if (t && !seen.has(t) && outImgs.length < maxSlots) {
              seen.add(t);
              outImgs.push(t);
              outModes.push("as_is");
            }
          }
          return {
            reference_images: outImgs,
            reference_image_modes: outModes,
          };
        }
        if (imageTab === "edit") {
          const outImgs: string[] = [];
          const outModes: RefSlotProcessMode[] = [];
          const seen = new Set<string>();
          for (let i = 0; i < editRefImages.length; i++) {
            const s = (editRefImages[i] || "").trim();
            if (s && s !== editBaseImage && !seen.has(s) && outImgs.length < 3) {
              seen.add(s);
              outImgs.push(s);
              outModes.push(editRefModes[i] || "as_is");
            }
          }
          for (const s of resolvedCharRefImages) {
            const t = s.trim();
            if (t && t !== editBaseImage && !seen.has(t) && outImgs.length < 3) {
              seen.add(t);
              outImgs.push(t);
              outModes.push("as_is");
            }
          }
          return {
            reference_images: outImgs,
            reference_image_modes: outModes,
          };
        }
        return {
          reference_images: undefined,
          reference_image_modes: undefined,
        };
      })(),
      denoise:
        imageTab === "presets"
          ? 1.0
          : imageTab === "edit"
          ? editExpandMode && editOutpaintPad
            ? 1.0
            : editDenoise
          : imageTab === "ref2img"
          ? 0.70
          : undefined,
      original_image:
        imageTab === "presets"
          ? presetBaseImage || undefined
          : imageTab === "edit"
          ? editBaseImage || undefined
          : undefined,
      mask_image:
        imageTab === "edit"
          ? editMaskDataUrl || undefined
          : imageTab === "presets"
          ? presetAutoMaskDataUrl || undefined
          : undefined,
      edit_text_mode:
        imageTab === "presets" && activePresetKind === "art2real" ? editTextMode : undefined,
      outpaint_pad:
        imageTab === "edit" && editExpandMode ? editOutpaintPad || null : null,
      edit_preset: imageTab === "edit" ? editPreset : null,
      character_sheet_params:
        imageTab === "charsheet"
          ? {
              layout: csLayout,
              clothing_mode: csClothingMode,
              style: csStyle,
              background: csBackground,
              prompt: trimmed,
              char_ref:
                csCharRefs.find((s) => Boolean(s && s.trim())) || csCharRef || null,
              char_refs: Array.from(
                new Set(
                  [csCharRef, ...csCharRefs].filter((x): x is string => Boolean(x && x.trim()))
                )
              ).slice(0, 3),
              outfit_ref: csClothingMode === "no_clothing" ? null : csOutfitRef,
              outfit_ref_mode:
                csClothingMode === "no_clothing"
                  ? "as_is"
                  : isHumanParserInstalled
                  ? csOutfitRefMode
                  : "as_is",
              expressions_mode: csExpressionsMode,
              soften_body_faces: csSoftenBodyFaces,
              gender: csGender,
              available_loras:
                promptState.loraMode === "off"
                  ? []
                  : registryLoras
                      .filter((l) => {
                        if (l.category.toLowerCase() !== "image" || !l.is_installed) {
                          return false;
                        }
                        return resolveLoraFamily(l, l.filename) === activeFamily;
                      })
                      .map((l) => l.filename),
            }
          : undefined,
    };

    addLog(
      t("assets.app.logImgSubmit", { mode: genMode, w: width, h: height, draft: isDraft ? t("assets.app.imgDraftTag") : "", seed: resolvedSeed }),
      "info",
      "comfy"
    );

    if (!isBatchContinuation && overrideSeed === undefined && section === "images") {
      const batchTotal = promptState.batchCount ?? 1;
      if (batchTotal > 1) {
        batchQueueRef.current = {
          remaining: batchTotal - 1,
          total: batchTotal,
          completed: 0,
          promptText: trimmed,
          nextSeed: resolvedSeed + 1,
        };
      } else {
        batchQueueRef.current = null;
      }
    }

    try {
      const jobId = await generateImage(req);
      addLog(t("assets.app.logImgQueued", { jobId }), "info", "comfy");
    } catch (err) {
      batchQueueRef.current = null;
      const msg = String(err);
      reportGenerationError(
        msg,
        "comfy",
        t("assets.app.logImgSubmitErr", { error: msg })
      );
      setPromptState((prev) => ({ ...prev, isGenerating: false }));
    }
    } catch (unexpectedErr) {
      batchQueueRef.current = null;
      const msg =
        unexpectedErr instanceof Error ? unexpectedErr.message : String(unexpectedErr);
      reportGenerationError(
        msg,
        "system",
        t("assets.app.logImgSubmitErr", { error: msg })
      );
      setPromptState((prev) => ({ ...prev, isGenerating: false }));
    }
  };
  executeGenerationRef.current = executeGeneration;

  const handleSendDirect = (promptOverride?: string) => {
    const hasOverride = typeof promptOverride === "string";
    const enCandidate = promptStateRef.current.promptEn.trim();
    const userCandidate = promptStateRef.current.userPrompt.trim();
    const text = (
      hasOverride ? promptOverride : enCandidate || userCandidate
    ).trim();
    if (!text) {
      const warnMsg = t("assets.app.warnEmptyPrompt");
      setLastQaError(warnMsg);
      addLog(warnMsg, "warn");
      return;
    }
    setPromptState((prev) => ({
      ...prev,
      userPrompt: hasOverride ? text : prev.userPrompt,
      promptEn: text,
      promptRu:
        !hasOverride && enCandidate && prev.promptRu.trim()
          ? prev.promptRu
          : t("assets.app.directSendLabel", { text }),
    }));
    addLog(t("assets.app.logDirectSent", { text }), "info");
    executeGeneration(text);
  };

  const handleGenerate = async (promptOverride?: string) => {
    const isCharSheet = section === "images" && imageTab === "charsheet";
    const rawUser = promptStateRef.current.userPrompt.trim();
    let enhancedPromptResult: string | null = null;

    const activeCsEngine: ImageBaseModel =
      promptStateRef.current.imageBaseModel === "qwen_21" ? "qwen_21" : "base";
    if (
      isCharSheet &&
      typeof promptOverride !== "string" &&
      rawUser.length > 0 &&
      (!promptStateRef.current.promptEn.trim() ||
        lastEnhancedCharsheetRawRef.current !== rawUser ||
        lastEnhancedCharsheetEngineRef.current !== activeCsEngine)
    ) {
      addLog(t("assets.app.logCharSheetAdapt"), "info", "llama");
      enhancedPromptResult = await handleEnhancePrompt(rawUser);
    }

    const isAdonisRestore =
      section === "images" &&
      imageTab === "presets" &&
      activePresetKind === "adonis_restore";
    const isPixelArtClean =
      section === "images" &&
      imageTab === "presets" &&
      activePresetKind === "pixel_art_clean";
    const currentPrompt =
      typeof promptOverride === "string"
        ? promptOverride
        : isAdonisRestore || isPixelArtClean
        ? promptStateRef.current.userPrompt
        : enhancedPromptResult !== null
        ? enhancedPromptResult
        : isCharSheet && !promptStateRef.current.userPrompt.trim()
        ? ""
        : promptStateRef.current.promptEn || promptStateRef.current.userPrompt;
    const isCharSheetWithRef = isCharSheet && hasAnyCsRef;
    const isEditOutpaint =
      section === "images" && imageTab === "edit" && editExpandMode;
    const isIdeogramEdit =
      section === "images" &&
      imageTab === "edit" &&
      (promptStateRef.current.imageBaseModel || "base") === "ideogram46";
    const isIdeogramOutpaint =
      isIdeogramEdit && Boolean(promptStateRef.current.ideogramOutpaintEnabled);
    const isIdeogramTextEdit =
      isIdeogramEdit &&
      Boolean(promptStateRef.current.ideogramEditTextBoxesEnabled) &&
      (promptStateRef.current.ideogramEditTextBoxes || []).some(
        (b) => b.action === "remove" || b.text.trim().length > 0
      );
    if (isIdeogramOutpaint) {
      const op = promptStateRef.current.ideogramOutpaint;
      const hasTransform = Boolean(
        op &&
          (op.pad_left > 0 ||
            op.pad_right > 0 ||
            op.pad_top > 0 ||
            op.pad_bottom > 0 ||
            Math.abs(op.rotate_deg || 0) > 0.01)
      );
      if (!hasTransform) {
        const warnMsg = t("assets.app.warnOutpaintMarginsOrRot");
        setLastQaError(warnMsg);
        addLog(warnMsg, "warn");
        return;
      }
      if (!currentPrompt.trim()) {
        executeGeneration(
          "Outpaint the image: replace the solid gray areas with a seamless continuation of the scene, keeping the existing picture unchanged."
        );
        return;
      }
    }
    if (isEditOutpaint && !isIdeogramEdit) {
      const hasNonZeroPad = Boolean(
        editOutpaintPad &&
          (editOutpaintPad.left > 0 ||
            editOutpaintPad.right > 0 ||
            editOutpaintPad.top > 0 ||
            editOutpaintPad.bottom > 0)
      );
      if (!hasNonZeroPad) {
        const warnMsg = t("assets.app.warnOutpaintMargins");
        setLastQaError(warnMsg);
        addLog(warnMsg, "warn");
        return;
      }
    }
    if (!currentPrompt.trim() && !isCharSheetWithRef && !isAdonisRestore && !isPixelArtClean) {
      if (isEditOutpaint) {
        executeGeneration(
          "Outpaint and expand the image: completely replace the solid gray empty border areas with a seamless, natural continuation of the scene, matching original lighting, style, perspective, and details."
        );
        return;
      }
      if (isIdeogramTextEdit) {
        executeGeneration("");
        return;
      }
      const isEditRemoveWithMask =
        section === "images" &&
        imageTab === "edit" &&
        editPreset === "remove_object" &&
        Boolean(editMaskDataUrl && editMaskDataUrl.trim());
      if (isEditRemoveWithMask) {
        executeGeneration(
          "Remove the masked object seamlessly and fill the area with natural matching background, keeping the rest of the image unchanged"
        );
        return;
      }
      const warnMsg = t("assets.app.warnNoPromptForGen");
      setLastQaError(warnMsg);
      addLog(warnMsg, "warn");
      return;
    }
    executeGeneration(currentPrompt);
  };

  const handleCancelGeneration = async () => {
    batchQueueRef.current = null;
    addLog(t("assets.app.logStopReq"), "warn", "comfy");
    try {
      await interruptGeneration();
    } catch (e) {
      console.warn("interruptGeneration error:", e);
    }
    setPromptState((prev) => ({ ...prev, isGenerating: false }));
    addLog(t("assets.app.logStoppedByUser"), "info", "comfy");
  };

  const handleRetryWithNewSeed = () => {
    const newSeed = Math.floor(Math.random() * 1000000000);
    const currentPrompt = promptState.promptEn || promptState.userPrompt;
    executeGeneration(currentPrompt, newSeed);
  };

  const handleToggleFavorite = async (frame: SessionFrame) => {
    const targetId = frame.assetId || frame.id;
    try {
      const isFav = await toggleFavoriteAsset(workspacePath, targetId);
      const updatedFav = isFav ?? !frame.isFavorite;
      setCurrentResult((prev) =>
        prev && prev.id === frame.id ? { ...prev, isFavorite: updatedFav } : prev
      );
      setSessionFrames((prev) =>
        prev.map((f) => (f.id === frame.id ? { ...f, isFavorite: updatedFav } : f))
      );
    } catch {
      const updatedFav = !frame.isFavorite;
      setCurrentResult((prev) =>
        prev && prev.id === frame.id ? { ...prev, isFavorite: updatedFav } : prev
      );
      setSessionFrames((prev) =>
        prev.map((f) => (f.id === frame.id ? { ...f, isFavorite: updatedFav } : f))
      );
    }
  };

  const handleOpenInExplorer = async (path: string) => {
    try {
      await openAssetInExplorer(path);
      addLog(t("assets.app.logExplorerOpen", { path }), "info", "system");
    } catch (e) {
      addLog(t("assets.app.logExplorerErr", { error: String(e) }), "error", "system");
    }
  };

  const handleSendToEdit = (imageUrl: string, filePath?: string) => {
    const target = filePath || imageUrl;
    setEditBaseImage(target);
    setEditMaskDataUrl(null);
    setLastEditMaskDataUrl(null);
    setActiveNav("images");
    handleImageTabChange("edit");
    addLog(t("assets.app.logNavEdit"), "info");
  };

  const handleSendToVideoI2V = (imageUrl: string, filePath?: string) => {
    const target = filePath || imageUrl;
    setVideoFirstFrame(target);
    setActiveNav("videos");
    handleVideoTabChange("img2vid");
    addLog(t("assets.app.logNavI2v"), "info");
  };

  const handleSendToVideoRef2VA = (imageUrl: string, filePath?: string) => {
    const target = filePath || imageUrl;
    setVideoRefImages((prev) => (prev.length < 9 ? [...prev, target] : prev));
    setVideoRefImageRoles((prev) => (prev.length < 9 ? [...prev, ""] : prev));
    setActiveNav("videos");
    handleVideoTabChange("ref2vid");
    addLog(t("assets.app.logNavRef2va"), "info");
  };

  const handleSendPanelsToVideoRef2VA = (
    panels: CharacterSheetPanel[],
    append = false
  ) => {
    const valid = panels.filter((p) => Boolean(p.path && p.path.trim()));
    if (valid.length === 0) return;

    const toRole = (p: CharacterSheetPanel) =>
      p.headless ? `${p.role}, headless` : p.role;

    if (append) {
      const nextImgs = [...videoRefImages];
      const nextRoles = nextImgs.map((_, i) => videoRefImageRoles[i] || "");
      let addedCount = 0;
      for (const p of valid) {
        if (nextImgs.length >= 9) break;
        if (!nextImgs.includes(p.path)) {
          nextImgs.push(p.path);
          nextRoles.push(toRole(p));
          addedCount += 1;
        }
      }
      setVideoRefImages(nextImgs);
      setVideoRefImageRoles(nextRoles);
      addLog(
        t("assets.app.logRef2vaAddedPanels", { count: addedCount, total: nextImgs.length }),
        "info"
      );
    } else {
      const sliced = valid.slice(0, 9);
      setVideoRefImages(sliced.map((p) => p.path));
      setVideoRefImageRoles(sliced.map(toRole));
      addLog(
        t("assets.app.logRef2vaSentPanels", { count: sliced.length }),
        "info"
      );
    }
    setActiveNav("videos");
    handleVideoTabChange("ref2vid");
  };

  const handleExtractLastFrameAndContinueI2V = async (videoPath?: string) => {
    const targetPath =
      videoPath || (currentResult?.filePath || currentResult?.url);

    if (!targetPath) {
      addLog(t("assets.app.logI2vNoVideo"), "warn");
      return;
    }

    addLog(t("assets.app.logI2vExtracting", { path: targetPath }), "info");
    try {
      const asset = await extractLastFrame(workspacePath, targetPath);
      setVideoFirstFrame(asset.path);
      setActiveNav("videos");
      handleVideoTabChange("img2vid");
      addLog(
        t("assets.app.logI2vExtracted", { filename: asset.filename }),
        "info"
      );
    } catch (err) {
      addLog(t("assets.app.logI2vExtractErr", { error: String(err) }), "error");
    }
  };

  const handleSendToRef2Img = (asset: AssetRecord) => {
    const target = asset.path;
    const maxSlots = promptStateRef.current.imageBaseModel === "qwen_21" ? 10 : 4;
    setRefImages((prev) => {
      const len = Math.max(maxSlots, prev.length);
      const next = Array.from({ length: len }, (_, i) => prev[i] || "");
      const emptyIdx = next.slice(0, maxSlots).findIndex((s) => !s.trim());
      if (emptyIdx !== -1) {
        next[emptyIdx] = target;
      } else {
        next[0] = target;
      }
      return next;
    });
    setActiveNav("images");
    handleImageTabChange("ref2img");
    addLog(t("assets.app.logNavAddRef", { filename: asset.filename }), "info");
  };

  const handleSendToEditFromAsset = (asset: AssetRecord) => {
    handleSendToEdit(asset.path, asset.path);
  };

  const handleSendToCharSheetFromAsset = (asset: AssetRecord) => {
    const target = asset.path;
    setCsCharRef(target);
    setCsCharRefs((prev) => {
      const next = [prev[0] || "", prev[1] || "", prev[2] || ""];
      const emptyIdx = next.findIndex((s) => !s.trim());
      if (emptyIdx !== -1) {
        next[emptyIdx] = target;
      } else {
        next[0] = target;
      }
      return next;
    });
    setActiveNav("images");
    handleImageTabChange("charsheet");
    addLog(t("assets.app.logNavSetCharRef", { filename: asset.filename }), "info");
  };

  const handleSendToVideoI2VFromAsset = (asset: AssetRecord) => {
    handleSendToVideoI2V(asset.path, asset.path);
  };

  const handleSendToVideoRef2VAFromAsset = (asset: AssetRecord) => {
    handleSendToVideoRef2VA(asset.path, asset.path);
  };

  const handleContinueWithLastFrame = async (asset: AssetRecord) => {
    const isVideoAsset =
      asset.asset_type === "video" ||
      asset.path.toLowerCase().endsWith(".mp4") ||
      asset.path.toLowerCase().endsWith(".webm");

    if (isVideoAsset) {
      addLog(t("assets.app.logI2vExtracting", { path: asset.filename }), "info");
      try {
        const frameAsset = await extractLastFrame(workspacePath, asset.path);
        setVideoFirstFrame(frameAsset.path);
        setActiveNav("videos");
        handleVideoTabChange("img2vid");
        addLog(
          t("assets.app.logI2vAssetExtracted", { filename: frameAsset.filename }),
          "info"
        );
      } catch (err) {
        addLog(t("assets.app.logI2vExtractErr", { error: String(err) }), "error");
      }
    } else {
      setVideoFirstFrame(asset.path);
      setActiveNav("videos");
      handleVideoTabChange("img2vid");
      addLog(t("assets.app.logI2vSetFirst", { filename: asset.filename }), "info");
    }
  };

  const handleUseAsReference = (asset: AssetRecord) => {
    const isAudio =
      asset.asset_type === "audio" ||
      /\.(wav|mp3|ogg|flac|m4a)$/i.test(asset.path);
    const isVideo =
      asset.asset_type === "video" ||
      /\.(mp4|webm|mov|mkv)$/i.test(asset.path);

    if (isAudio) {
      setVideoRefAudios((prev) =>
        prev.includes(asset.path) || prev.length >= 3 ? prev : [...prev, asset.path]
      );
      addLog(t("assets.app.logRef2vaAddAudio", { filename: asset.filename }), "info");
    } else if (isVideo) {
      if (!videoRefVideos.includes(asset.path) && videoRefVideos.length < 3) {
        setVideoRefVideos((prev) =>
          prev.includes(asset.path) || prev.length >= 3 ? prev : [...prev, asset.path]
        );
        setVideoRefVideoAudioFlags((flags) => [...flags, false]);
      }
      addLog(t("assets.app.logRef2vaAddVideo", { filename: asset.filename }), "info");
    } else {
      setVideoRefImages((prev) => (prev.length < 9 ? [...prev, asset.path] : prev));
      addLog(
        t("assets.app.logRef2vaAddImg", { filename: asset.filename }),
        "info"
      );
    }
    setActiveNav("videos");
    handleVideoTabChange("ref2vid");
  };

  const handleRepeatPrompt = async (asset: AssetRecord) => {
    const sidecar = await getAssetGenerationConfig(asset.path).catch(() => null);
    const target = resolveRepeatTarget(
      asset,
      sidecar,
      imageTabRef.current,
      videoTabRef.current
    );

    const promptRu = sidecar?.prompt_ru || asset.prompt_ru || "";
    const promptEn = sidecar?.prompt_en || asset.prompt_en || "";
    const displayUserPrompt = sidecar?.user_prompt || promptRu || promptEn || "";
    const negativePrompt = sidecar?.negative_prompt || "";
    const restoredSeed =
      sidecar?.seed !== undefined && sidecar?.seed !== null
        ? Number(sidecar.seed)
        : asset.seed !== undefined && asset.seed !== null
        ? Number(asset.seed)
        : null;

    // 1. Switch to exact original section and mode/tab first
    switchWorkspaceTab(target.section, target.imageTab, target.videoTab);
    setCurrentView("studio");
    setActiveNav(target.section);

    // Prevent async registry effect from injecting unrelated always-on LoRAs over restored settings
    const targetKey = getTabKey(target.section, target.imageTab, target.videoTab);
    const seenSet = getSeenSet(targetKey);
    for (const item of registryLoras) {
      if (item.always_on) {
        seenSet.add(item.id);
      }
    }

    if (target.section === "videos") {
      const restoredLoras = resolveRestoredLoras(
        asset,
        sidecar,
        registryLoras,
        target.section
      );
      // Restore mode-specific video inputs from sidecar
      if (target.videoTab === "img2vid") {
        if (sidecar?.first_frame) {
          setVideoFirstFrame(sidecar.first_frame);
        }
      } else if (target.videoTab === "flf2vid") {
        if (sidecar?.first_frame) {
          setVideoFirstFrame(sidecar.first_frame);
        }
        if (sidecar?.last_frame) {
          setVideoLastFrame(sidecar.last_frame);
        }
      } else if (target.videoTab === "ref2vid") {
        if (sidecar?.reference_images && sidecar.reference_images.length > 0) {
          setVideoRefImages(sidecar.reference_images.slice(0, 9));
        }
        const extSidecar = sidecar as (typeof sidecar & {
          reference_videos?: string[];
          reference_video_audio_flags?: boolean[];
          reference_audios?: string[];
          ref_image_size?: "match" | "max" | null;
          codec_opsd_mode?: "standard" | "extra" | null;
        }) | null;
        if (extSidecar?.reference_videos && extSidecar.reference_videos.length > 0) {
          const vids = extSidecar.reference_videos.slice(0, 3);
          setVideoRefVideos(vids);
          setVideoRefVideoAudioFlags(
            vids.map((_, i) => Boolean(extSidecar.reference_video_audio_flags?.[i]))
          );
        }
        if (extSidecar?.reference_audios && extSidecar.reference_audios.length > 0) {
          setVideoRefAudios(extSidecar.reference_audios.slice(0, 3));
        } else if (sidecar?.reference_audio) {
          setVideoRefAudios([sidecar.reference_audio]);
        }
        if (extSidecar?.ref_image_size === "max" || extSidecar?.ref_image_size === "match") {
          setVideoRefImageSize(extSidecar.ref_image_size);
        }
        if (
          isCodecOpsdInstalled &&
          (extSidecar?.codec_opsd_mode === "standard" || extSidecar?.codec_opsd_mode === "extra")
        ) {
          setCodecOpsdMode(extSidecar.codec_opsd_mode);
        }
      }

      const rawWidth = sidecar?.width || asset.width;
      const rawHeight = sidecar?.height || asset.height;
      const videoDims = resolveVideoResolutionFromDims(rawWidth, rawHeight);
      const rawDur = sidecar?.duration_sec ?? asset.duration;
      const maxDur = getMaxVideoDurationForVram(specs?.gpu.vram_gb);
      const restoredDuration =
        typeof rawDur === "number" && Number.isFinite(rawDur) && rawDur > 0
          ? Math.max(5, Math.min(maxDur, Math.round(rawDur)))
          : undefined;
      const hasUpscaler = Boolean(sidecar?.video_upscale_mode);
      const upscaleMode = hasUpscaler
        ? normalizeVideoUpscaleMode(sidecar?.video_upscale_mode, {
            isSeedvr2Installed,
            isRtxVsrInstalled,
          })
        : undefined;

      handlePromptStateChange((prev) => ({
        ...prev,
        userPrompt: displayUserPrompt,
        promptEn,
        promptRu,
        negativePrompt,
        seed: restoredSeed !== null ? restoredSeed : prev.seed,
        randomSeed: restoredSeed !== null ? false : prev.randomSeed,
        draftMode:
          typeof sidecar?.draft_mode === "boolean" ? sidecar.draft_mode : prev.draftMode,
        videoDuration: restoredDuration ?? prev.videoDuration,
        videoEnableAudio:
          typeof sidecar?.enable_audio === "boolean"
            ? sidecar.enable_audio
            : prev.videoEnableAudio,
        videoEnableUpscaler: sidecar ? hasUpscaler : prev.videoEnableUpscaler,
        videoUpscaleMode: upscaleMode ?? prev.videoUpscaleMode,
        videoAspectRatio: videoDims?.videoAspectRatio ?? prev.videoAspectRatio,
        videoWidth: videoDims?.videoWidth ?? prev.videoWidth,
        videoHeight: videoDims?.videoHeight ?? prev.videoHeight,
        loras: restoredLoras ? restoredLoras.loras : prev.loras,
        loraMode: restoredLoras ? restoredLoras.loraMode : prev.loraMode,
      }));

      addLog(
        t("assets.app.logRepeatVideo", {
          filename: asset.filename,
          mode: target.modeLabelRu,
          seed: restoredSeed !== null ? t("assets.app.seedParen", { seed: restoredSeed }) : "",
        }),
        "info"
      );
      return;
    }

    // Images section: restore engine, mode-specific inputs, and all generation params
    const { engine: restoredEngine, warning: engineWarning } = resolveRepeatImageEngine(
      asset,
      sidecar,
      { isMossInstalled, isQwen21Installed, isIdeogram46Installed },
      target.imageTab
    );
    if (engineWarning) {
      addLog(t("assets.app.logRepeatWarn", { msg: engineWarning }), "warn");
    }
    const restoredLoras = resolveRestoredLoras(
      asset,
      sidecar,
      registryLoras,
      target.section,
      restoredEngine
    );

    if (target.imageTab === "ref2img") {
      if (sidecar?.reference_images && sidecar.reference_images.length > 0) {
        const refs = sidecar.reference_images;
        const modes = sidecar.reference_image_modes || [];
        const slotCount = Math.min(10, restoredEngine === "qwen_21" ? 10 : Math.max(4, refs.length));
        setRefImages(Array.from({ length: slotCount }, (_, i) => refs[i] || ""));
        setRefImageModes(
          Array.from({ length: slotCount }, (_, i) => normalizeRefSlotProcessMode(modes[i]))
        );
      }
    } else if (target.imageTab === "edit") {
      const baseImg = sidecar?.original_image || sidecar?.reference_images?.[0] || null;
      if (baseImg) {
        setEditBaseImage(baseImg);
        setEditMaskDataUrl(null);
        setLastEditMaskDataUrl(null);
      }
      if (sidecar?.reference_images && sidecar.reference_images.length > 0) {
        const extraRefs = sidecar.reference_images
          .filter((p) => p && p !== baseImg)
          .slice(0, 3);
        const rawModes = sidecar.reference_image_modes || [];
        setEditRefImages(extraRefs);
        setEditRefModes(
          extraRefs.map((_, idx) => normalizeRefSlotProcessMode(rawModes[idx]))
        );
      } else {
        setEditRefImages([]);
        setEditRefModes([]);
      }
      if (typeof sidecar?.denoise === "number" && Number.isFinite(sidecar.denoise)) {
        setEditDenoise(sidecar.denoise);
      }
    } else if (target.imageTab === "charsheet") {
      const layout = normalizeCharacterSheetLayout(sidecar?.character_sheet_layout);
      if (layout) setCsLayout(layout);
      const clothing = normalizeCharacterSheetClothing(
        sidecar?.character_sheet_clothing_mode
      );
      if (clothing) setCsClothingMode(clothing);
      const style = normalizeCharacterSheetStyle(sidecar?.character_sheet_style);
      if (style) setCsStyle(style);
      const background = normalizeCharacterSheetBackground(sidecar?.character_sheet_background);
      setCsBackground(background ?? "white");
      const gender = normalizeCharacterSheetGender(sidecar?.character_sheet_gender);
      if (gender) setCsGender(gender);
      if (typeof sidecar?.character_sheet_expressions_mode === "boolean") {
        setCsExpressionsMode(sidecar.character_sheet_expressions_mode);
      }
      setCsSoftenBodyFaces(Boolean(sidecar?.character_sheet_soften_body_faces));
      if (sidecar?.reference_images && sidecar.reference_images.length > 0) {
        const refs = sidecar.reference_images;
        setCsCharRef(refs[0] || null);
        setCsCharRefs([refs[0] || "", refs[1] || "", refs[2] || ""]);
      }
      if (sidecar && sidecar.character_sheet_outfit_ref !== undefined) {
        setCsOutfitRef(sidecar.character_sheet_outfit_ref || null);
      }
      if (sidecar?.character_sheet_outfit_mode) {
        setCsOutfitRefMode(normalizeRefSlotProcessMode(sidecar.character_sheet_outfit_mode));
      }
    }

    const isDraft = Boolean(sidecar?.draft_mode);
    const rawWidth = sidecar?.width || asset.width;
    const rawHeight = sidecar?.height || asset.height;
    const imgDims =
      target.imageTab !== "charsheet"
        ? resolveImageResolutionFromDims(rawWidth, rawHeight, isDraft, !sidecar)
        : null;
    const restoredNag = normalizeNagStrength(sidecar?.nag_strength);
    const restoredSteps: number | undefined = engineWarning
      ? undefined
      : restoredEngine === "moss_mix"
      ? typeof sidecar?.steps === "number" && sidecar.steps >= 16
        ? sidecar.steps
        : undefined
      : restoredEngine === "qwen_21"
      ? sidecar?.steps === 4 ||
        sidecar?.steps === 8 ||
        (target.imageTab !== "charsheet" && sidecar?.steps === 25)
        ? sidecar.steps
        : undefined
      : sidecar?.steps === 4 || sidecar?.steps === 6 || sidecar?.steps === 8
      ? sidecar.steps
      : undefined;

    handlePromptStateChange((prev) => ({
      ...prev,
      userPrompt: displayUserPrompt,
      promptEn,
      promptRu,
      negativePrompt,
      imageBaseModel: restoredEngine,
      seed: restoredSeed !== null ? restoredSeed : prev.seed,
      randomSeed: restoredSeed !== null ? false : prev.randomSeed,
      draftMode:
        typeof sidecar?.draft_mode === "boolean" ? sidecar.draft_mode : prev.draftMode,
      hiresFix:
        typeof sidecar?.hires_fix === "boolean" ? sidecar.hires_fix : prev.hiresFix,
      hiresUpscaleMode: sidecar?.hires_upscale_mode
        ? normalizeHiresUpscaleMode(sidecar.hires_upscale_mode, isSeedvr2Installed)
        : prev.hiresUpscaleMode,
      nagStrength: restoredNag ?? prev.nagStrength,
      steps:
        restoredSteps ??
        (engineWarning || restoredEngine === "moss_mix" || restoredEngine === "qwen_21"
          ? undefined
          : prev.steps),
      aspectRatio: imgDims?.aspectRatio ?? prev.aspectRatio,
      customWidth: imgDims?.customWidth ?? prev.customWidth,
      customHeight: imgDims?.customHeight ?? prev.customHeight,
      loras: restoredLoras ? restoredLoras.loras : prev.loras,
      loraMode: restoredLoras ? restoredLoras.loraMode : prev.loraMode,
    }));

    const engineLabel =
      restoredEngine === "moss_mix"
        ? "MOSS PM"
        : restoredEngine === "ideogram46"
        ? "Ideogram 4.6"
        : restoredEngine === "qwen_21"
        ? "Qwen Image 2.1"
        : "FLUX Klein 9B";
    addLog(
      t("assets.app.logRepeatImg", {
        filename: asset.filename,
        mode: target.modeLabelRu,
        engine: engineLabel,
        seed: restoredSeed !== null ? t("assets.app.seedSuffix", { seed: restoredSeed }) : "",
      }),
      "info"
    );
  };

  const handleRefineDetailsFrame = async (frame: SessionFrame) => {
    const sourcePath = frame.filePath || frame.url;
    if (!sourcePath || promptStateRef.current.isGenerating) return;

    addLog(t("assets.app.logDetailStart"), "info", "comfy");

    setPromptState((prev) => ({ ...prev, isGenerating: true }));
    setGenerationProgress({
      job_id: "pending_refine",
      prompt_id: "",
      node: undefined,
      step: 0,
      total_steps: 100,
      phase: t("assets.app.phaseDetail"),
      percent: 5,
    });
    const startedAt = Date.now();
    setGenerationStartedAtMs(startedAt);
    setGenerationEtaKey("refine_details");
    generatingTabKeyRef.current = getTabKey(section, imageTab, videoTab);

    try {
      const jobId = await refineImageDetails({
        workspace_path: workspacePath,
        source_path: sourcePath,
      });
      const baseLabel = (frame.engineLabel || t("assets.app.photoFallback")).replace(/\s*·\s*(?:\u0414\u0435\u0442\u0430\u043b\u0438\u0437\u0430\u0446\u0438\u044f|Detail)$/i, "");
      studioUpscaleMetaRef.current = {
        jobId,
        engineLabel: `${baseLabel}${t("assets.app.detailSuffix")}`,
        prompt: frame.prompt,
        seed: frame.seed,
        isCharacterSheet: frame.isCharacterSheet,
      };
    } catch (err) {
      studioUpscaleMetaRef.current = null;
      const detailErr = t("assets.app.errDetail", { error: String(err) });
      setPromptState((prev) => ({ ...prev, isGenerating: false, enhanceError: detailErr }));
      setGenerationProgress(null);
      reportGenerationError(
        detailErr,
        "comfy",
        t("assets.app.logDetailErr", { error: String(err) })
      );
    }
  };

  const handleUpscaleFrame = async (
    frame: SessionFrame,
    scale: 2 | 4,
    method: "nomos" | "seedvr2"
  ) => {
    const sourcePath = frame.filePath || frame.url;
    if (!sourcePath || promptStateRef.current.isGenerating) return;

    const methodName = method === "seedvr2" ? "SeedVR2" : "Nomos";
    addLog(t("assets.app.logUpscaleStart", { scale, method: methodName }), "info", "comfy");

    setPromptState((prev) => ({ ...prev, isGenerating: true }));
    setGenerationProgress({
      job_id: "pending_upscale",
      prompt_id: "",
      node: "34",
      step: 0,
      total_steps: 1,
      phase: t("assets.app.phaseUpscale", { scale }),
      percent: 5,
    });
    const startedAt = Date.now();
    setGenerationStartedAtMs(startedAt);
    setGenerationEtaKey(`upscale_${method}_${scale}x`);
    generatingTabKeyRef.current = getTabKey(section, imageTab, videoTab);

    try {
      const jobId = await upscaleImage({
        workspace_path: workspacePath,
        source_path: sourcePath,
        scale_factor: scale,
        method,
      });
      const baseLabel = (frame.engineLabel || t("assets.app.photoFallback")).replace(/\s*·\s*[24]×\s*(Nomos|SeedVR2)$/i, "");
      studioUpscaleMetaRef.current = {
        jobId,
        engineLabel: `${baseLabel} · ${scale}× ${methodName}`,
        prompt: frame.prompt,
        seed: frame.seed,
        isCharacterSheet: frame.isCharacterSheet,
      };
    } catch (err) {
      studioUpscaleMetaRef.current = null;
      const upErr = t("assets.app.errUpscale", { error: String(err) });
      setPromptState((prev) => ({ ...prev, isGenerating: false, enhanceError: upErr }));
      setGenerationProgress(null);
      reportGenerationError(
        upErr,
        "comfy",
        t("assets.app.logUpscaleErrShort", { error: String(err) })
      );
    }
  };

  const handleUpscaleVideoFrame = async (
    frame: SessionFrame,
    method: "rtx_vsr" | "fast" | "quality",
    targetPreset: "fullhd" | "2x"
  ) => {
    const sourcePath = frame.filePath || frame.url;
    if (!sourcePath || promptStateRef.current.isGenerating) return;

    const methodName =
      method === "rtx_vsr" ? "RTX VSR" : method === "quality" ? "SeedVR2" : "Nomos";
    const presetLabel = targetPreset === "2x" ? "2×" : "FullHD";
    addLog(t("assets.app.logUpscaleVidStart", { preset: presetLabel, method: methodName }), "info", "comfy");

    setPromptState((prev) => ({ ...prev, isGenerating: true }));
    setGenerationProgress({
      job_id: "pending_upscale_video",
      prompt_id: "",
      node: "60",
      step: 0,
      total_steps: 1,
      phase: t("assets.app.phaseUpscaleVid", { preset: presetLabel }),
      percent: 5,
    });
    const startedAt = Date.now();
    setGenerationStartedAtMs(startedAt);
    setGenerationEtaKey(`upscale_video_${method}_${targetPreset}`);
    generatingTabKeyRef.current = getTabKey(section, imageTab, videoTab);

    try {
      const jobId = await upscaleVideo({
        workspace_path: workspacePath,
        source_path: sourcePath,
        method,
        target_preset: targetPreset,
      });
      const baseLabel = (frame.engineLabel || "MiniMax H3").replace(
        /\s*·\s*(FullHD|2×)\s*(RTX VSR|Nomos|SeedVR2)$/i,
        ""
      );
      studioUpscaleMetaRef.current = {
        jobId,
        engineLabel: `${baseLabel} · ${presetLabel} ${methodName}`,
        prompt: frame.prompt,
        seed: frame.seed,
        isCharacterSheet: false,
      };
    } catch (err) {
      studioUpscaleMetaRef.current = null;
      const upVidErr = t("assets.app.errUpscaleVid", { error: String(err) });
      setPromptState((prev) => ({ ...prev, isGenerating: false, enhanceError: upVidErr }));
      setGenerationProgress(null);
      reportGenerationError(
        upVidErr,
        "comfy",
        t("assets.app.logUpscaleVidErr", { error: String(err) })
      );
    }
  };

  const [charactersVersion, setCharactersVersion] = useState(0);
  const [pendingCharacterDraft, setPendingCharacterDraft] = useState<CharacterDraft | null>(null);

  const handlePickCharacterInPrompt = (card: CharacterCard) => {
    setPromptState((prev) => {
      const token = `@${card.handle}`;
      if (prev.userPrompt.toLowerCase().includes(token.toLowerCase())) {
        return prev;
      }
      const sep = prev.userPrompt && !prev.userPrompt.endsWith(" ") ? " " : "";
      return { ...prev, userPrompt: `${prev.userPrompt}${sep}${token} ` };
    });

    // If character has a photo/sheet and we are in a reference/edit mode, attach it automatically
    const imgPath = card.image_path?.trim();
    if (imgPath) {
      if (section === "images" && imageTab === "ref2img") {
        setRefImages((prev) => {
          const maxRefs = promptStateRef.current.imageBaseModel === "qwen_21" ? 10 : 4;
          if (prev.includes(imgPath) || prev.length >= maxRefs) return prev;
          return [...prev, imgPath];
        });
      } else if (section === "images" && imageTab === "edit") {
        setEditRefImages((prev) => {
          if (imgPath === editBaseImage || prev.includes(imgPath) || prev.length >= 3) {
            return prev;
          }
          return [...prev, imgPath];
        });
      } else if (section === "videos" && videoTab === "ref2vid") {
        const usePanels =
          card.ref2va_export_mode !== "sheet" &&
          Array.isArray(card.panels) &&
          card.panels.length > 0;
        if (usePanels && card.panels) {
          const priority = (r: string) =>
            r === "face_front" || r === "expr_neutral"
              ? 0
              : r === "body_front"
              ? 1
              : r === "face_3q" || r === "body_3q" || r === "face_3q_right"
              ? 2
              : r === "body_side" || r === "face_profile_left"
              ? 3
              : 4;
          const picks = [...card.panels]
            .sort((a, b) => priority(a.role) - priority(b.role) || a.order - b.order)
            .slice(0, 4);
          const nextImgs = [...videoRefImages];
          const nextRoles = nextImgs.map((_, i) => videoRefImageRoles[i] || "");
          for (const p of picks) {
            if (nextImgs.length >= 9) break;
            if (p.path && !nextImgs.includes(p.path)) {
              nextImgs.push(p.path);
              nextRoles.push(p.headless ? `${p.role}, headless` : p.role);
            }
          }
          setVideoRefImages(nextImgs);
          setVideoRefImageRoles(nextRoles);
        } else {
          setVideoRefImages((prev) => {
            if (prev.includes(imgPath) || prev.length >= 9) return prev;
            setVideoRefImageRoles((rPrev) => [...rPrev, "character_sheet"].slice(0, 9));
            return [...prev, imgPath];
          });
        }
      }
    }
  };

  const handleUseCharacterInStudio = (card: CharacterCard) => {
    // Always open Image Reference-to-Image so the character's sheet/photo is actually used as a visual reference
    handleSwitchSection("images");
    handleImageTabChange("ref2img");
    setActiveNav("images");
    const token = `@${card.handle}`;
    setPromptState((prev) => {
      if (prev.userPrompt.toLowerCase().includes(token.toLowerCase())) {
        return prev;
      }
      const sep = prev.userPrompt && !prev.userPrompt.endsWith(" ") ? " " : "";
      return { ...prev, userPrompt: `${prev.userPrompt}${sep}${token} ` };
    });
    const imgPath = card.image_path?.trim();
    if (imgPath) {
      setRefImages((prev) => {
        const maxRefs = promptStateRef.current.imageBaseModel === "qwen_21" ? 10 : 4;
        if (prev.includes(imgPath) || prev.length >= maxRefs) return prev;
        return [...prev, imgPath];
      });
    }
    addLog(t("assets.app.logCharOpened", { handle: card.handle }), "info");
  };

  const handleSaveAsCharacterFromFrame = (
    frame: SessionFrame,
    panels?: CharacterSheetPanel[]
  ) => {
    const imgPath = frame.filePath || frame.url || "";
    setPendingCharacterDraft({
      handle: "",
      display_name: "",
      description: frame.prompt || "",
      image_path: imgPath,
      panels: panels && panels.length > 0 ? panels : undefined,
      ref2va_export_mode: panels && panels.length > 0 ? "panels" : undefined,
    });
    setActiveNav("characters");
  };

  const handleSaveAsCharacterFromAsset = (
    asset: AssetRecord,
    panels?: CharacterSheetPanel[],
    sidecar?: GenerationSidecarConfig | null
  ) => {
    const bestPanels =
      panels && panels.length > 0 ? panels : sidecar?.character_sheet_panels;
    setPendingCharacterDraft({
      handle: "",
      display_name: "",
      description:
        sidecar?.prompt_en ||
        sidecar?.prompt_ru ||
        asset.prompt_en ||
        asset.prompt_ru ||
        "",
      image_path: asset.path,
      panels: bestPanels && bestPanels.length > 0 ? bestPanels : undefined,
      ref2va_export_mode:
        bestPanels && bestPanels.length > 0 ? "panels" : undefined,
    });
    setActiveNav("characters");
  };

  const handleOpenInFolder = async (asset: AssetRecord) => {
    try {
      await openFolder(asset.path);
      addLog(t("assets.app.logExplorerOpenAsset", { path: asset.path }), "info", "system");
    } catch (err) {
      addLog(t("assets.app.logExplorerErrAsset", { error: String(err) }), "error", "system");
    }
  };

  const clearLastQaError = useCallback(() => setLastQaError(null), []);

  useDevQaBridge({
    workspacePath,
    currentView,
    activeNav,
    section,
    imageTab,
    videoTab,
    promptState,
    generationProgress,
    currentResult,
    lastError: lastQaError,
    clearLastError: clearLastQaError,
    refImages,
    editBaseImage,
    presetBaseImage,
    activePresetKind,
    smartPresetOptions: smartPresetOptions as unknown as Record<string, unknown>,
    isApplyingSmartPreset,
    csCharRef,
    csCharRefs,
    csOutfitRef,
    csLayout,
    csClothingMode,
    csBackground,
    csSoftenBodyFaces,
    videoFirstFrame,
    videoLastFrame,
    videoRefImages,
    registryLoras,
    onViewChange: setCurrentView,
    onNavChange: handleNavChange,
    onSectionChange: handleSwitchSection,
    onImageTabChange: handleImageTabChange,
    onVideoTabChange: handleVideoTabChange,
    onPromptStateChange: handlePromptStateChange,
    onRefImagesChange: setRefImages,
    onEditBaseImageChange: handleEditBaseImageChange,
    onPresetBaseImageChange: handlePresetBaseImageChange,
    onActivePresetKindChange: (id) => handleActivePresetKindChange(id as ActivePresetKind),
    onSmartPresetOptionsChange: (patch) => {
      setSmartPresetOptions((prev) => {
        const next = { ...prev, ...(patch as Partial<SmartPresetOptionsState>) };
        smartPresetOptionsRef.current = next;
        return next;
      });
      setAppliedSmartPreset(null);
      setPresetAutoMaskDataUrl(null);
      if (
        lastAutoPresetPromptRef.current &&
        promptStateRef.current.userPrompt.trim() === lastAutoPresetPromptRef.current
      ) {
        lastAutoPresetPromptRef.current = null;
        handlePromptStateChange((prev) => ({
          ...prev,
          userPrompt: "",
          promptRu: "",
          promptEn: "",
        }));
      }
    },
    onApplyEditSmartPreset: handleApplyEditSmartPreset,
    onCsCharRefChange: setCsCharRef,
    onCsCharRefsChange: setCsCharRefs,
    onCsOutfitRefChange: setCsOutfitRef,
    onCsLayoutChange: setCsLayout,
    onCsClothingModeChange: handleCsClothingModeChange,
    onCsBackgroundChange: setCsBackground,
    onCsSoftenBodyFacesChange: setCsSoftenBodyFaces,
    onVideoFirstFrameChange: setVideoFirstFrame,
    onVideoLastFrameChange: setVideoLastFrame,
    onVideoRefImagesChange: handleVideoRefImagesChange,
    onEnhancePrompt: async (p, mode) => {
      await handleEnhancePrompt(p, undefined, mode);
    },
    onSendDirect: handleSendDirect,
    onGenerate: handleGenerate,
    onCancelGeneration: handleCancelGeneration,
    onAddLog: addLog,
  });

  const handleGlobalStop = async () => {
    batchQueueRef.current = null;
    addLog(t("assets.app.logStopActiveReq"), "warn", "system");
    try {
      await interruptGeneration();
    } catch (e) {
      console.warn("handleGlobalStop interruptGeneration error:", e);
    }
    if (promptStateRef.current.isGenerating) {
      setPromptState((prev) => ({ ...prev, isGenerating: false }));
    }
    addLog(t("assets.app.logStopActiveSent"), "info", "system");
  };

  const activeTaskLabel = charSwapActiveJobId
    ? t("assets.app.statusCharSwap")
    : remasterActiveJobId
    ? t("assets.app.statusRemaster")
    : isDirectorBusy
    ? t("assets.app.statusDirector")
    : isGalleryUpscaling
    ? t("assets.app.statusUpscaleGallery")
    : isApplyingSmartPreset
    ? t("assets.app.statusPreset")
    : promptState.isGenerating
    ? generationEtaKey?.startsWith("upscale_")
      ? t("assets.app.statusUpscale")
      : generationEtaKey?.startsWith("adonis_restore")
      ? t("assets.app.statusAdonis")
      : section === "videos"
      ? t("assets.app.statusVideo")
      : t("assets.app.statusImage")
    : promptState.isEnhancing
    ? t("assets.app.statusAgent")
    : undefined;

  const consoleStatusText = charSwapActiveJobId
    ? t("assets.app.msgCharSwap")
    : remasterActiveJobId
    ? t("assets.app.msgRemaster")
    : isDirectorBusy
    ? directorLiveStatus || t("assets.app.msgDirector")
    : isGalleryUpscaling
    ? t("assets.app.msgUpscaleGallery")
    : isApplyingSmartPreset
    ? t("assets.app.msgPreset")
    : promptState.isGenerating
    ? generationEtaKey?.startsWith("upscale_")
      ? t("assets.app.msgUpscale")
      : generationEtaKey?.startsWith("adonis_restore")
      ? t("assets.app.msgAdonis")
      : section === "videos"
      ? t("assets.app.msgVideo")
      : t("assets.app.msgImage")
    : promptState.isEnhancing
    ? aiAgentProgress
      ? `${aiAgentProgress.stage}${
          aiAgentProgress.tokens > 0
            ? ` · ${t("prompt.section.agentPulseTokens", { tokens: aiAgentProgress.tokens })} (${t("prompt.section.agentPulseSpeed", { tps: aiAgentProgress.tokens_per_sec.toFixed(1) })})`
            : ""
        } · ${Math.floor(Math.floor(aiAgentProgress.elapsed_ms / 1000) / 60)}:${(Math.floor(aiAgentProgress.elapsed_ms / 1000) % 60).toString().padStart(2, "0")}`
      : t("assets.app.msgAgent")
    : t("assets.app.msgReady", { gpu: specs?.gpu.name || t("assets.app.gpuDetected"), preset: specs?.preset.id || "auto" });

  // Sequential priority queue runner
  useEffect(() => {
    if (!isQueueRunnerActive || !workspacePath) return;
    if (comfyStatus !== "running") return;
    if (queueActiveMapRef.current.size > 0 || promptState.isGenerating) return;
    const nextJob = queueJobs.find((j) => j.status === "queued");
    if (!nextJob) {
      setIsQueueRunnerActive(false);
      return;
    }
    let cancelled = false;
    void (async () => {
      try {
        await queueUpdateJobStatus(workspacePath, nextJob.id, "running", null, null);
        if (!cancelled) setQueueJobs(await queueListJobs(workspacePath));
        const jobId =
          nextJob.kind === "video"
            ? await generateVideo(nextJob.payload as unknown as Parameters<typeof generateVideo>[0])
            : await generateImage(nextJob.payload as unknown as Parameters<typeof generateImage>[0]);
        queueActiveMapRef.current.set(jobId, nextJob.id);
        addLog(t("assets.app.logQueueStarted", { title: nextJob.title }), "info", "system");
      } catch (e) {
        await queueUpdateJobStatus(workspacePath, nextJob.id, "failed", null, String(e));
        if (!cancelled) setQueueJobs(await queueListJobs(workspacePath));
        addLog(t("assets.app.logQueueStartErr", { title: nextJob.title, error: String(e) }), "error", "system");
      }
    })();
    return () => {
      cancelled = true;
    };
    // eslint-disable-next-line react-hooks/exhaustive-deps
  }, [isQueueRunnerActive, queueJobs, workspacePath, comfyStatus, promptState.isGenerating]);

  return (
    <div className="flex flex-col h-screen w-screen bg-brand-black text-white font-sans overflow-hidden select-none">
      {/* Brand Top Header */}
      <Header
        currentView={currentView}
        onViewChange={setCurrentView}
        specs={specs}
        workspacePath={workspacePath}
        onWorkspaceBadgeClick={() => {
          if (workspacePath) {
            void handleOpenInExplorer(workspacePath);
          } else {
            setActiveNav("settings");
          }
        }}
        comfyStatus={comfyStatus}
        llamaStatus={llamaStatus}
        isBusy={isAnyJobRunning || isQueueRunnerActive}
        activeTaskLabel={activeTaskLabel}
        devApiStatus={devApiStatus}
        queuePendingCount={
          queueJobs.filter((j) => j.status === "queued" || j.status === "running").length
        }
        onOpenJobQueue={() => {
          setIsJobQueueOpen(true);
          if (workspacePath) {
            void queueListJobs(workspacePath).then(setQueueJobs);
          }
        }}
        onDisableDevApi={() => {
          void handleToggleDevApi(false);
        }}
        onAddLog={addLog}
      />

      {/* Main Container: Sidebar + Active View */}
      <div className="flex-1 flex overflow-hidden">
        {/* Persistent Sidebar */}
        <Sidebar
          currentView={currentView}
          onViewChange={setCurrentView}
          activeNav={activeNav}
          onNavChange={handleNavChange}
          specs={specs}
          isGenerationBusy={isAnyJobRunning}
          onOpenSupport={() => setIsSupportModalOpen(true)}
          availableUpdate={availableUpdate}
          onOpenUpdateModal={() => setIsUpdateModalOpen(true)}
        />

        {/* View Switcher: Wizard vs Settings vs LoRA Manager vs Studio */}
        {currentView === "wizard" ? (
          <WizardScreen
            specs={specs}
            workspacePath={workspacePath}
            onWorkspacePathChange={handleWorkspacePathChange}
            onProceedToStudio={() => {
              setWizardPreselectMoss(false);
              setWizardPreselectIdeogram46(false);
              setWizardPreselectQwen21(false);
              setWizardPreselectSeedvr2(false);
              setWizardPreselectRtxVsr(false);
              setCurrentView("studio");
              addLog(t("assets.app.logNavStudio"), "info");
            }}
            onRefreshSpecs={loadSpecs}
            isLoadingSpecs={isLoadingSpecs}
            defaultSelectMoss={wizardPreselectMoss}
            defaultSelectIdeogram46={wizardPreselectIdeogram46}
            defaultSelectQwen21={wizardPreselectQwen21}
            defaultSelectSeedvr2={wizardPreselectSeedvr2}
            defaultSelectRtxVsr={wizardPreselectRtxVsr}
          />
        ) : activeNav === "assistant" ? (
          <AssistantView
            workspacePath={workspacePath}
            onExecuteAction={handleAssistantAction}
            onAddLog={(msg, level) => addLog(msg, level === "error" ? "error" : level === "warn" ? "warn" : "info")}
          />
        ) : activeNav === "loras" ? (
          <LoraCatalogView
            workspacePath={workspacePath}
            onAddLog={addLog}
          />
        ) : activeNav === "settings" ? (
          <SettingsView
            workspacePath={workspacePath}
            onWorkspacePathChange={handleWorkspacePathChange}
            specs={specs}
            devApiStatus={devApiStatus}
            onToggleDevApi={handleToggleDevApi}
            isGenerationBusy={isAnyJobRunning}
            initialTab={settingsInitialTab}
            watermarkConfig={watermarkConfig}
            onWatermarkConfigChange={setWatermarkConfig}
            isQwen21Installed={isQwen21Installed}
            onOpenSupport={() => setIsSupportModalOpen(true)}
            updateCheckOnStartup={updateCheckOnStartup}
            onToggleUpdateCheckOnStartup={handleToggleUpdateCheckOnStartup}
            updateIncludePrereleases={updateIncludePrereleases}
            onToggleUpdateIncludePrereleases={handleToggleUpdateIncludePrereleases}
            availableUpdate={availableUpdate}
            isCheckingUpdate={isCheckingUpdate}
            updateCheckStatus={updateCheckStatus}
            updateCheckError={updateCheckError}
            onCheckUpdatesManual={() => void handleCheckUpdatesManual()}
            onOpenUpdateModal={() => setIsUpdateModalOpen(true)}
            onTriggerInstall={() => {
              setCurrentView("wizard");
              addLog(t("assets.app.logNavWizard"), "info");
            }}
          />
        ) : activeNav === "gallery" ? (
          <GalleryView
            workspacePath={workspacePath}
            isSeedvr2Installed={isSeedvr2Installed}
            isRtxVsrInstalled={isRtxVsrInstalled}
            supportsRtxVsr={Boolean(specs?.gpu?.is_nvidia && specs?.gpu?.is_rtx_20_plus)}
            onRegisterGalleryUpscaleJob={(jobId) => {
              galleryUpscaleJobIdsRef.current.add(jobId);
            }}
            onSaveAsCharacter={handleSaveAsCharacterFromAsset}
            onSendPanelsToVideoRef2VA={handleSendPanelsToVideoRef2VA}
            onAddLog={addLog}
            onSendToRef2Img={handleSendToRef2Img}
            onSendToEdit={handleSendToEditFromAsset}
            onSendToCharSheet={handleSendToCharSheetFromAsset}
            onSendToRestore={(asset) => {
              const target = asset.path || asset.thumbnail_path;
              if (!target) return;
              setActiveNav("images");
              setSection("images");
              handleImageTabChange("presets");
              setActivePresetKind("adonis_restore");
              handlePresetBaseImageChange(target);
              addLog(t("assets.app.logGalleryToAdonis", { filename: asset.filename }), "info");
            }}
            onSendToVideoI2V={handleSendToVideoI2VFromAsset}
            onSendToVideoRef2VA={handleSendToVideoRef2VAFromAsset}
            onSendToRemaster2k={(asset) => {
              setRemasterSourcePath(asset.path);
              setSection("videos");
              setActiveNav("videos");
              handleVideoTabChange("remaster2k");
            }}
            onSendToCharSwap={(asset) => {
              setCharSwapSourcePath(asset.path);
              setSection("videos");
              setActiveNav("videos");
              handleVideoTabChange("charswap");
            }}
            onRepeatPrompt={handleRepeatPrompt}
            onContinueWithLastFrame={handleContinueWithLastFrame}
            onUseAsReference={handleUseAsReference}
            onOpenInFolder={handleOpenInFolder}
            isGenerationBusy={isAnyJobRunning}
            onUpscaleBusyChange={setIsGalleryUpscaling}
          />
        ) : activeNav === "characters" ? (
          <CharacterManagerView
            workspacePath={workspacePath}
            pendingCreateDraft={pendingCharacterDraft}
            onConsumePendingDraft={() => setPendingCharacterDraft(null)}
            onUseInStudio={handleUseCharacterInStudio}
            onSendToCharSwap={(card) => {
              setCharSwapCharacterId(card.id);
              setSection("videos");
              setActiveNav("videos");
              handleVideoTabChange("charswap");
            }}
            onCharactersChanged={() => setCharactersVersion((v) => v + 1)}
          />
        ) : (
          <StudioWorkspace
            workspacePath={workspacePath}
            section={section}
            onSectionChange={(s) => {
              handleSwitchSection(s);
              setActiveNav(s);
            }}
            imageTab={imageTab}
            onImageTabChange={handleImageTabChange}
            videoTab={videoTab}
            onVideoTabChange={handleVideoTabChange}
            promptState={promptState}
            onPromptStateChange={handlePromptStateChange}
            onSendDirect={handleSendDirect}
            onEnhancePrompt={(mode) => {
              void handleEnhancePrompt(undefined, undefined, mode);
            }}
            onGenerate={handleGenerate}
            onCancelGeneration={handleCancelGeneration}
            generationProgress={generationProgress}
            currentResult={currentResult}
            sessionFrames={sessionFrames}
            onSelectSessionFrame={setCurrentResult}
            onOpenInExplorer={handleOpenInExplorer}
            onToggleFavorite={handleToggleFavorite}
            onRetryWithNewSeed={handleRetryWithNewSeed}
            onClearResult={() => {
              currentResultRef.current = null;
              setCurrentResult(null);
            }}
            refImages={refImages}
            onRefImagesChange={setRefImages}
            refImageModes={refImageModes}
            onRefImageModesChange={setRefImageModes}
            editBaseImage={editBaseImage}
            onEditBaseImageChange={handleEditBaseImageChange}
            presetBaseImage={presetBaseImage}
            onPresetBaseImageChange={handlePresetBaseImageChange}
            presetSourceDims={presetSourceDims}
            onPresetSourceDimsChange={setPresetSourceDims}
            activePresetKind={activePresetKind}
            onActivePresetKindChange={handleActivePresetKindChange}
            smartPresetOptions={smartPresetOptions}
            onSmartPresetOptionsChange={(patch) => {
              setSmartPresetOptions((prev) => {
                const next = { ...prev, ...patch };
                smartPresetOptionsRef.current = next;
                return next;
              });
              setAppliedSmartPreset(null);
              setPresetAutoMaskDataUrl(null);
              if (
                lastAutoPresetPromptRef.current &&
                promptStateRef.current.userPrompt.trim() ===
                  lastAutoPresetPromptRef.current
              ) {
                lastAutoPresetPromptRef.current = null;
                handlePromptStateChange((prev) => ({
                  ...prev,
                  userPrompt: "",
                  promptRu: "",
                  promptEn: "",
                }));
              }
            }}
            pixelArtSettings={pixelArtSettings}
            onPixelArtSettingsChange={(patch) =>
              setPixelArtSettings((prev) => ({ ...prev, ...patch }))
            }
            onRequestInstallHumanParser={handleRequestInstallHumanParser}
            isInstallingHumanParser={isInstallingHumanParser}
            isAdonisInstalled={isAdonisInstalled}
            isInstallingAdonis={isInstallingAdonis}
            adonisInstallProgress={adonisInstallProgress}
            onInstallAdonis={async () => {
              if (!workspacePath || isInstallingAdonis) return;
              setIsInstallingAdonis(true);
              isInstallingAdonisRef.current = true;
              setAdonisInstallProgress({
                percent: 2,
                message: t("assets.app.dlAdonisPrep"),
              });
              addLog(
                t("assets.app.logAdonisDlStart"),
                "info",
                "downloader"
              );
              try {
                await downloadSingleComponent(workspacePath, "photo_adonis_upscaler");
                const compItems = await getComponentsStatus(workspacePath);
                const ok = Boolean(
                  compItems.find((c) => c.id === "photo_adonis_upscaler")?.installed
                );
                setIsAdonisInstalled(ok);
                if (ok) {
                  addLog(
                    t("assets.app.logAdonisDlOk"),
                    "info",
                    "downloader"
                  );
                }
              } catch (e) {
                addLog(
                  t("assets.app.logAdonisDlErr", { error: String(e) }),
                  "error",
                  "downloader"
                );
              } finally {
                isInstallingAdonisRef.current = false;
                setIsInstallingAdonis(false);
                setAdonisInstallProgress(null);
              }
            }}
            adonisSettings={adonisSettings}
            onAdonisSettingsChange={setAdonisSettings}
            onSendToRestoreFrame={(frame) => {
              const target = frame.filePath || frame.url;
              if (!target) return;
              setActiveNav("images");
              setSection("images");
              handleImageTabChange("presets");
              setActivePresetKind("adonis_restore");
              handlePresetBaseImageChange(target);
              addLog(t("assets.app.logStudioToAdonis"), "info");
            }}
            editMaskDataUrl={editMaskDataUrl}
            onEditMaskDataUrlChange={handleEditMaskChange}
            lastEditMaskDataUrl={lastEditMaskDataUrl}
            onRestoreLastEditMask={() => {
              if (lastEditMaskDataUrl) setEditMaskDataUrl(lastEditMaskDataUrl);
            }}
            editDenoise={editDenoise}
            onEditDenoiseChange={setEditDenoise}
            editSourceDims={editSourceDims}
            editPreset={editPreset}
            onEditPresetChange={setEditPreset}
            editRefImages={editRefImages}
            onEditRefImagesChange={setEditRefImages}
            editRefModes={editRefModes}
            onEditRefModesChange={setEditRefModes}
            editExpandMode={editExpandMode}
            onEditExpandModeChange={setEditExpandMode}
            editOutpaintPad={editOutpaintPad}
            onEditOutpaintPadChange={setEditOutpaintPad}
            onAcceptEditResult={(overrideImagePath?: string) => {
              const nextBase = overrideImagePath || currentResult?.filePath || currentResult?.url;
              if (!nextBase) return;
              if (editMaskDataUrl && editMaskDataUrl.trim()) {
                setLastEditMaskDataUrl(editMaskDataUrl);
              }
              setEditBaseImage(nextBase);
              setEditMaskDataUrl(null);
              setEditOutpaintPad(null);
              setEditExpandMode(false);
              setEditRefImages([]);
              setEditRefModes([]);
              if (editPreset === "outpaint") {
                setEditPreset("general");
              }
              setPromptState((prev) => ({
                ...prev,
                userPrompt: "",
                promptEn: "",
                promptRu: "",
              }));
              currentResultRef.current = null;
              setCurrentResult(null);
              addLog(
                overrideImagePath
                  ? t("assets.app.logEditAcceptLayer")
                  : t("assets.app.logEditAcceptResult"),
                "info"
              );
            }}
            onSaveEditToGallery={async (opts) => {
              if (!workspacePath) return false;
              try {
                const isLayer = Boolean(opts.bytes);
                const res = await saveEditImageToGallery({
                  workspace_path: workspacePath,
                  bytes: opts.bytes ? Array.from(opts.bytes) : undefined,
                  source_path: opts.sourcePath,
                  original_image: editBaseImage || undefined,
                  prompt_ru:
                    currentResult?.prompt ||
                    (isLayer ? t("images.workspace.editViewBlend") : undefined),
                  prompt_en:
                    promptState.promptEn ||
                    currentResult?.prompt ||
                    (isLayer ? "Edited layer composite" : undefined),
                  engine_label: currentResult?.engineLabel || "Edit Layer",
                  prefix: isLayer ? "XAXiX_EditLayer" : "XAXiX_Edit",
                });
                const savedFrame: SessionFrame = {
                  id: currentResult?.id && !isLayer ? currentResult.id : `edit_saved_${Date.now()}`,
                  url: convertFileSrc(res.output_path),
                  filePath: res.output_path,
                  assetId: res.asset_id ?? undefined,
                  prompt: currentResult?.prompt || t("images.workspace.editViewBlend"),
                  seed: currentResult?.seed ?? 0,
                  width: res.width || currentResult?.width,
                  height: res.height || currentResult?.height,
                  isVideo: false,
                  engineLabel: currentResult?.engineLabel || "Edit Layer",
                  createdAt: new Date().toISOString(),
                  isFavorite: false,
                };
                if (!isLayer) {
                  currentResultRef.current = savedFrame;
                  setCurrentResult(savedFrame);
                }
                setSessionFrames((prev) => [savedFrame, ...prev.slice(0, 29)]);
                addLog(
                  t("assets.app.logEditSavedToGallery", { filename: res.output_filename }),
                  "info",
                  "system"
                );
                return true;
              } catch (e) {
                addLog(
                  t("assets.app.logEditSaveToGalleryErr", { error: String(e) }),
                  "error",
                  "system"
                );
                return false;
              }
            }}
            onClearEditResult={() => {
              currentResultRef.current = null;
              setCurrentResult(null);
            }}
            csLayout={csLayout}
            onCsLayoutChange={setCsLayout}
            csClothingMode={csClothingMode}
            onCsClothingModeChange={handleCsClothingModeChange}
            csStyle={csStyle}
            onCsStyleChange={setCsStyle}
            csBackground={csBackground}
            onCsBackgroundChange={setCsBackground}
            csCharRef={csCharRef}
            onCsCharRefChange={setCsCharRef}
            csCharRefs={csCharRefs}
            onCsCharRefsChange={setCsCharRefs}
            csOutfitRef={csOutfitRef}
            onCsOutfitRefChange={setCsOutfitRef}
            csOutfitRefMode={csOutfitRefMode}
            onCsOutfitRefModeChange={setCsOutfitRefMode}
            isHumanParserInstalled={isHumanParserInstalled}
            isParsingBusy={isParsingBusy}
            onParsingBusyChange={setIsParsingBusy}
            onRequestDownloadHumanParser={() => {
              if (!workspacePath) return;
              addLog(t("assets.app.logHumanParserModDl"), "info");
              void downloadSingleComponent(workspacePath, "human_parser")
                .then(() => {
                  setIsHumanParserInstalled(true);
                  addLog(t("assets.app.logHumanParserModOk"), "info");
                })
                .catch((err) => {
                  addLog(
                    t("assets.app.logHumanParserModErr", { error: err instanceof Error ? err.message : String(err) }),
                    "error"
                  );
                });
            }}
            csExpressionsMode={csExpressionsMode}
            onCsExpressionsModeChange={setCsExpressionsMode}
            csSoftenBodyFaces={csSoftenBodyFaces}
            onCsSoftenBodyFacesChange={setCsSoftenBodyFaces}
            csGender={csGender}
            onCsGenderChange={setCsGender}
            videoFirstFrame={videoFirstFrame}
            onVideoFirstFrameChange={setVideoFirstFrame}
            videoLastFrame={videoLastFrame}
            onVideoLastFrameChange={setVideoLastFrame}
            videoRefImages={videoRefImages}
            onVideoRefImagesChange={handleVideoRefImagesChange}
            videoRefVideos={videoRefVideos}
            onVideoRefVideosChange={setVideoRefVideos}
            videoRefVideoAudioFlags={videoRefVideoAudioFlags}
            onVideoRefVideoAudioFlagsChange={setVideoRefVideoAudioFlags}
            videoRefAudios={videoRefAudios}
            onVideoRefAudiosChange={setVideoRefAudios}
            videoRefImageSize={videoRefImageSize}
            onVideoRefImageSizeChange={setVideoRefImageSize}
            isCodecOpsdInstalled={isCodecOpsdInstalled}
            codecOpsdMode={codecOpsdMode}
            onCodecOpsdModeChange={setCodecOpsdMode}
            isInstallingCodecOpsd={isInstallingCodecOpsd}
            codecOpsdInstallProgress={codecOpsdInstallProgress}
            onInstallCodecOpsd={async () => {
              if (!workspacePath || isInstallingCodecOpsd) return;
              setIsInstallingCodecOpsd(true);
              isInstallingCodecOpsdRef.current = true;
              setCodecOpsdInstallProgress({ percent: 2, message: t("assets.app.dlCodecOpsdPrep") });
              addLog(t("assets.app.logCodecOpsdDlStart"), "info", "downloader");
              try {
                await downloadSingleComponent(workspacePath, "video_codecopsd");
                const compItems = await getComponentsStatus(workspacePath);
                const ok = Boolean(compItems.find((c) => c.id === "video_codecopsd")?.installed);
                setIsCodecOpsdInstalled(ok);
                if (ok) {
                  setCodecOpsdMode("extra");
                  addLog(
                    t("assets.app.logCodecOpsdDlOk"),
                    "info",
                    "downloader"
                  );
                }
              } catch (e) {
                addLog(t("assets.app.logCodecOpsdDlErr", { error: String(e) }), "error", "downloader");
              } finally {
                isInstallingCodecOpsdRef.current = false;
                setIsInstallingCodecOpsd(false);
                setCodecOpsdInstallProgress(null);
              }
            }}
            onSendToEdit={handleSendToEdit}
            onSendToVideoI2V={handleSendToVideoI2V}
            onSendToVideoRef2VA={handleSendToVideoRef2VA}
            onSendPanelsToVideoRef2VA={handleSendPanelsToVideoRef2VA}
            onExtractLastFrameAndContinueI2V={handleExtractLastFrameAndContinueI2V}
            onOpenGallery={(slot) => {
              addLog(t("assets.app.logGalleryPickSlot", { slot }), "info");
            }}
            onAddLog={addLog}
            registryLoras={registryLoras}
            onRefreshLorasRegistry={refreshLorasRegistry}
            hasCivitaiApiKey={hasCivitaiApiKey}
            onOpenSettings={() => handleNavChange("settings")}
            gpuVramGb={specs?.gpu.vram_gb}
            onOpenConsole={() => setIsConsoleOpen(true)}
            comfyStatus={comfyStatus}
            isMossInstalled={isMossInstalled}
            isIdeogram46Installed={isIdeogram46Installed}
            isIdeogram46OutpaintLoraInstalled={isIdeogram46OutpaintLoraInstalled}
            isDownloadingIdeogramOutpaint={isDownloadingIdeogramOutpaint}
            isSam3Installed={isSam3Installed}
            isMiganInstalled={isMiganInstalled}
            isDownloadingSam3={isDownloadingSam3}
            isDownloadingMigan={isDownloadingMigan}
            onOpenComparisonGrid={() => setIsComparisonGridOpen(true)}
            onEnqueueCurrentJob={async () => {
              if (!workspacePath) return;
              const isVid = section === "videos";
              const promptText = (promptState.promptEn || promptState.userPrompt || "").trim();
              if (!promptText) {
                addLog(t("assets.app.logQueueEmptyPrompt"), "warn", "system");
                return;
              }
              const payload = isVid
                ? {
                    workspace_path: workspacePath,
                    mode: videoTab,
                    prompt: promptText,
                    user_prompt: promptState.userPrompt,
                    prompt_ru: promptState.promptRu,
                    duration: promptState.videoDuration,
                    width: promptState.videoWidth,
                    height: promptState.videoHeight,
                    video_base_model: promptState.videoBaseModel,
                  }
                : {
                    workspace_path: workspacePath,
                    mode: imageTab === "edit" ? "inpaint" : imageTab,
                    prompt: promptText,
                    user_prompt: promptState.userPrompt,
                    prompt_ru: promptState.promptRu,
                    negative_prompt: promptState.negativePrompt || null,
                    draft_mode: promptState.draftMode,
                    image_engine: promptState.imageBaseModel || "flux2_klein_9b",
                    steps: promptState.steps,
                    seed: promptState.randomSeed ? null : promptState.seed,
                    hires_fix: Boolean(promptState.hiresFix),
                    selected_loras: promptState.loras.map((l) => ({
                      name: l.name,
                      weight: l.weight,
                      on: true,
                    })),
                  };
              const job: PersistentQueueJob = {
                id: `q_${Date.now()}_${Math.random().toString(36).slice(2, 7)}`,
                title: promptText.slice(0, 80),
                kind: isVid ? "video" : "image",
                priority: 0,
                status: "queued",
                created_at_ms: Date.now(),
                payload,
              };
              try {
                await queueEnqueueJob(workspacePath, job);
                const updated = await queueListJobs(workspacePath);
                setQueueJobs(updated);
                addLog(t("assets.app.logQueueSaved", { title: job.title }), "info", "system");
              } catch (e) {
                addLog(t("assets.app.logQueueSaveErr", { error: String(e) }), "error", "system");
              }
            }}
            isMagicErasing={isMagicErasing}
            onDownloadSam3={async () => {
              if (!workspacePath || isDownloadingSam3) return;
              setIsDownloadingSam3(true);
              addLog(t("assets.app.logSam3DlStart"), "download", "downloader");
              try {
                await downloadSingleComponent(workspacePath, "sam3_onnx");
                setIsSam3Installed(true);
                addLog(t("assets.app.logSam3DlOk"), "info", "downloader");
              } catch (e) {
                addLog(t("assets.app.logSam3DlErr", { error: String(e) }), "error", "downloader");
              } finally {
                setIsDownloadingSam3(false);
              }
            }}
            onDownloadMigan={async () => {
              if (!workspacePath || isDownloadingMigan) return;
              setIsDownloadingMigan(true);
              addLog(t("assets.app.logMiganDlStart"), "download", "downloader");
              try {
                await downloadSingleComponent(workspacePath, "migan_onnx");
                setIsMiganInstalled(true);
                addLog(t("assets.app.logMiganDlOk"), "info", "downloader");
              } catch (e) {
                addLog(t("assets.app.logMiganDlErr", { error: String(e) }), "error", "downloader");
              } finally {
                setIsDownloadingMigan(false);
              }
            }}
            onMagicErase={async (maskUrl: string) => {
              if (!workspacePath || !editBaseImage || isMagicErasing) return;
              setIsMagicErasing(true);
              addLog(t("assets.app.logMiganStart"), "info", "system");
              try {
                const res = await miganMagicErase({
                  workspace_path: workspacePath,
                  image_source: editBaseImage,
                  mask_data_url: maskUrl,
                });
                const frame: SessionFrame = {
                  id: `magic_eraser_${Date.now()}`,
                  url: convertFileSrc(res.output_path),
                  filePath: res.output_path,
                  assetId: res.asset_id ?? undefined,
                  prompt: t("assets.app.miganPrompt"),
                  seed: 0,
                  width: res.width || editSourceDims?.width,
                  height: res.height || editSourceDims?.height,
                  isVideo: false,
                  engineLabel: "MI-GAN Magic Eraser",
                  createdAt: new Date().toISOString(),
                  isFavorite: false,
                };
                currentResultRef.current = frame;
                setCurrentResult(frame);
                setSessionFrames((prev) => [frame, ...prev.slice(0, 29)]);
                addLog(
                  t("assets.app.logMiganDoneSaved", {
                    ms: res.elapsed_ms,
                    filename: res.output_filename,
                  }),
                  "info",
                  "system"
                );
              } catch (e) {
                addLog(t("assets.app.logMiganErr", { error: String(e) }), "error", "system");
              } finally {
                setIsMagicErasing(false);
              }
            }}
            onDownloadIdeogram46OutpaintLora={async () => {
              if (!workspacePath || isDownloadingIdeogramOutpaint) return;
              setIsDownloadingIdeogramOutpaint(true);
              addLog(t("assets.app.logIdeogramOutpaintDlStart"), "download", "comfy");
              try {
                await downloadSingleComponent(workspacePath, "lora_ideogram46_outpaint");
                setIsIdeogram46OutpaintLoraInstalled(true);
                addLog(t("assets.app.logIdeogramOutpaintDlOk"), "info", "comfy");
              } catch (e) {
                addLog(t("assets.app.logIdeogramOutpaintDlErr", { error: String(e) }), "error", "comfy");
              } finally {
                setIsDownloadingIdeogramOutpaint(false);
              }
            }}
            onOpenIdeogram46Download={() => {
              setWizardPreselectIdeogram46(true);
              setCurrentView("wizard");
              addLog(t("assets.app.logOpenWizardIdeogram"), "info");
            }}
            onOpenMossDownload={() => {
              setWizardPreselectMoss(true);
              setCurrentView("wizard");
              addLog(t("assets.app.logOpenWizardMoss"), "info");
            }}
            isQwen21Installed={isQwen21Installed}
            onOpenQwen21Download={() => {
              setWizardPreselectQwen21(true);
              setCurrentView("wizard");
              addLog(t("assets.app.logOpenWizardQwen"), "info");
            }}
            isSeedvr2Installed={isSeedvr2Installed}
            seedvr2UnetName={specs?.preset?.seedvr2_unet}
            onOpenSeedvr2Download={() => {
              setWizardPreselectSeedvr2(true);
              setCurrentView("wizard");
              addLog(t("assets.app.logOpenWizardSeedvr2"), "info");
            }}
            supportsRtxVsr={Boolean(specs?.gpu?.is_nvidia && specs?.gpu?.is_rtx_20_plus)}
            isRtxVsrInstalled={isRtxVsrInstalled}
            isSingularityV2Installed={isSingularityV2Installed}
            is10ErosInstalled={is10ErosInstalled}
            isV3VideoTier={Boolean(specs?.preset?.minimax_h3_quant?.includes("Singularity V3"))}
            onOpenVideoModelDownload={(model) => {
              setActiveNav("settings");
              addLog(
                model === "singularity_v2"
                  ? t("assets.app.logInstallSingularity")
                  : t("assets.app.logInstallEros"),
                "info"
              );
            }}
            onOpenRtxVsrDownload={() => {
              setWizardPreselectRtxVsr(true);
              setCurrentView("wizard");
              addLog(t("assets.app.logOpenWizardRtxVsr"), "info");
            }}
            watermarkConfig={watermarkConfig}
            onToggleWatermark={(next) => {
              const updated: WatermarkConfig = {
                ...watermarkConfig,
                enabled_by_default: next,
              };
              setWatermarkConfig(updated);
              if (workspacePath) {
                void saveWatermarkConfig(workspacePath, updated).catch(() => {});
              }
            }}
            onOpenWatermarkSettings={() => {
              setSettingsInitialTab("watermark");
              setActiveNav("settings");
              setCurrentView("studio");
            }}
            generationStartedAtMs={generationStartedAtMs}
            generationEtaKey={generationEtaKey}
            onUpscaleFrame={handleUpscaleFrame}
            onRefineDetailsFrame={handleRefineDetailsFrame}
            onUpscaleVideoFrame={handleUpscaleVideoFrame}
            onSendToRemaster2k={(videoPath) => {
              setRemasterSourcePath(videoPath);
              setSection("videos");
              setActiveNav("videos");
              handleVideoTabChange("remaster2k");
            }}
            onSendToCharSwap={(videoPath) => {
              setCharSwapSourcePath(videoPath);
              setSection("videos");
              setActiveNav("videos");
              handleVideoTabChange("charswap");
            }}
            specs={specs}
            isRegenerate2kInstalled={isRegenerate2kInstalled}
            isCharacterSwapInstalled={isCharacterSwapInstalled}
            isWhisperInstalled={isWhisperInstalled}
            onWhisperInstalledChange={setIsWhisperInstalled}
            isPiH3Installed={isPiH3Installed}
            onOpenPiH3Download={() => setActiveNav("settings")}
            editSmartPresets={editSmartPresets}
            isApplyingSmartPreset={isApplyingSmartPreset}
            appliedSmartPreset={appliedSmartPreset}
            canUndoSmartPreset={Boolean(smartPresetUndoRef.current)}
            smartPresetError={smartPresetError}
            onApplyEditSmartPreset={handleApplyEditSmartPreset}
            onUndoEditSmartPreset={handleUndoEditSmartPreset}
            editTextMode={editTextMode}
            onEditTextModeChange={setEditTextMode}
            onDismissSmartPresetError={() => setSmartPresetError(null)}
            onOpenLoraCatalog={() => setActiveNav("loras")}
            isVideoVaeInt8Installed={isVideoVaeInt8Installed}
            videoVaeInt8Enabled={videoVaeInt8Enabled}
            onToggleVideoVaeInt8={async (next) => {
              await setVideoVaeInt8Enabled(workspacePath, next);
              setVideoVaeInt8EnabledState(next);
              addLog(
                next
                  ? t("assets.app.logInt8VaeOn")
                  : t("assets.app.logInt8VaeOff"),
                "info",
                "system"
              );
            }}
            supportsSageAttention={Boolean(specs?.gpu?.supports_sage_attention)}
            isSageAttentionInstalled={isSageAttentionInstalled}
            sageAttentionEnabled={sageAttentionEnabled}
            onToggleSageAttention={async (next) => {
              await setSageAttentionEnabled(workspacePath, next);
              setSageAttentionEnabledState(next);
              addLog(
                next
                  ? t("assets.app.logSageOn")
                  : t("assets.app.logSageOff"),
                "info",
                "system"
              );
            }}
            remasterSourcePath={remasterSourcePath}
            onConsumeRemasterSource={() => setRemasterSourcePath(null)}
            onRegenerate2kInstalledChange={(ok) => setIsRegenerate2kInstalled(ok)}
            charSwapSourcePath={charSwapSourcePath}
            charSwapCharacterId={charSwapCharacterId}
            onConsumeCharSwapSource={() => setCharSwapSourcePath(null)}
            onConsumeCharSwapCharacter={() => setCharSwapCharacterId(null)}
            onCharacterSwapInstalledChange={(ok) => setIsCharacterSwapInstalled(ok)}
            onRestartComfy={handleRestartComfyUI}
            onNavigateToGallery={() => setActiveNav("gallery")}
            charactersVersion={charactersVersion}
            onOpenCharacterManager={() => setActiveNav("characters")}
            onPickCharacter={handlePickCharacterInPrompt}
            onSaveAsCharacter={handleSaveAsCharacterFromFrame}
            isGenerationBusy={isAnyJobRunning}
            onCharSwapActiveJobChange={handleCharSwapActiveJobChange}
            onRemasterActiveJobChange={handleRemasterActiveJobChange}
            onDirectorBusyChange={setIsDirectorBusy}
            onDirectorStatusChange={setDirectorLiveStatus}
            aiAgentProgress={aiAgentProgress}
          />
        )}
      </div>

      {/* Collapsible Bottom Console */}
      <LogConsole
        isOpen={isConsoleOpen}
        onToggle={() => setIsConsoleOpen(!isConsoleOpen)}
        logs={logs}
        onClearLogs={() => setLogs([])}
        comfyStatus={comfyStatus}
        llamaStatus={llamaStatus}
        onRestartComfyUI={handleRestartComfyUI}
        isRestartingComfy={isRestartingComfy}
        isGenerationBusy={isAnyJobRunning}
        onStopActiveJob={handleGlobalStop}
        onOpenDiagnosticReport={() => setIsDiagnosticModalOpen(true)}
        workspacePath={workspacePath}
        lastStatusText={consoleStatusText}
      />

      {/* 1-Click AI Diagnostic Modal */}
      <DiagnosticModal
        isOpen={isDiagnosticModalOpen}
        onClose={() => setIsDiagnosticModalOpen(false)}
        workspacePath={workspacePath}
      />

      {/* Window Close Confirmation Modal */}
      {isCloseConfirmOpen && (
        <div
          role="dialog"
          aria-modal="true"
          aria-label={t("shell.exitDialog.ariaLabel")}
          className="fixed inset-0 z-[100] bg-black/75 backdrop-blur-sm flex items-center justify-center p-4"
          onClick={() => {
            if (!isExitingApp) setIsCloseConfirmOpen(false);
          }}
        >
          <div
            className="bg-brand-card border border-brand-border rounded-2xl max-w-md w-full p-5 shadow-2xl space-y-4"
            onClick={(e) => e.stopPropagation()}
          >
            <div className="space-y-1.5">
              <h2 className="text-base font-bold text-brand-text">
                {t("shell.exitDialog.title")}
              </h2>
              <p className="text-xs text-brand-muted leading-relaxed">
                {t("shell.exitDialog.body")}
              </p>
            </div>

            {(isAnyJobRunning ||
              isInstallingCodecOpsd ||
              isInstallingAdonis ||
              isRestartingComfy) && (
              <div className="rounded-xl bg-amber-500/10 border border-amber-500/35 px-3 py-2 text-xs text-amber-400">
                {t("shell.exitDialog.activeWarning")}
              </div>
            )}

            <div className="flex items-center justify-end gap-2.5 pt-1">
              <button
                type="button"
                disabled={isExitingApp}
                onClick={() => setIsCloseConfirmOpen(false)}
                className="px-4 py-2 rounded-lg bg-brand-surface hover:bg-brand-border/60 border border-brand-border text-xs font-semibold text-brand-text transition-colors cursor-pointer disabled:opacity-40"
              >
                {t("shell.exitDialog.stay")}
              </button>
              <button
                type="button"
                disabled={isExitingApp}
                onClick={handleConfirmExitApp}
                className="px-4 py-2 rounded-lg bg-brand-accent hover:bg-brand-accent-hover text-black text-xs font-bold transition-colors cursor-pointer disabled:opacity-50"
              >
                {isExitingApp ? t("shell.exitDialog.closing") : t("shell.exitDialog.confirm")}
              </button>
            </div>
          </div>
        </div>
      )}

      <CommandPaletteModal
        isOpen={isCommandPaletteOpen && currentView === "studio" && !isAnyJobRunning}
        onClose={() => setIsCommandPaletteOpen(false)}
        actions={[
          {
            id: "nav-txt2img",
            label: t("shell.commandPalette.navTxt2img"),
            group: t("shell.commandPalette.groupImages"),
            keywords: "txt2img фото текст генерация text image", // i18n-ignore
            icon: "image",
            onSelect: () => {
              setActiveNav("images");
              setSection("images");
              handleImageTabChange("txt2img");
            },
          },
          {
            id: "nav-ref2img",
            label: t("shell.commandPalette.navRef2img"),
            group: t("shell.commandPalette.groupImages"),
            keywords: "ref2img реф фото reference image", // i18n-ignore
            icon: "image",
            onSelect: () => {
              setActiveNav("images");
              setSection("images");
              handleImageTabChange("ref2img");
            },
          },
          {
            id: "nav-edit",
            label: t("shell.commandPalette.navEdit"),
            group: t("shell.commandPalette.groupImages"),
            keywords: "edit inpaint кисть маска правка mask brush", // i18n-ignore
            icon: "image",
            onSelect: () => {
              setActiveNav("images");
              setSection("images");
              handleImageTabChange("edit");
            },
          },
          {
            id: "nav-charsheet",
            label: t("shell.commandPalette.navCharsheet"),
            group: t("shell.commandPalette.groupImages"),
            keywords: "charsheet карта персонаж ракурсы character sheet", // i18n-ignore
            icon: "image",
            onSelect: () => {
              setActiveNav("images");
              setSection("images");
              handleImageTabChange("charsheet");
            },
          },
          ...PRESET_CATALOG_LIST.map((p) => ({
            id: `nav-preset-${p.id}`,
            label: t("shell.commandPalette.presetPrefix", { name: t(`presets.catalog.${p.id}.name` as any) }),
            group: t("shell.commandPalette.groupPresets"),
            keywords: `preset пресет ${p.id} ${t(`presets.catalog.${p.id}.name` as any)} ${t(`presets.catalog.${p.id}.shortDesc` as any)}`, // i18n-ignore
            icon: "preset" as const,
            onSelect: () => {
              setActiveNav("images");
              setSection("images");
              handleImageTabChange("presets");
              handleActivePresetKindChange(p.id);
            },
          })),
          {
            id: "nav-txt2vid",
            label: t("shell.commandPalette.navTxt2vid"),
            group: t("shell.commandPalette.groupVideos"),
            keywords: "txt2vid t2v видео minimax text video", // i18n-ignore
            icon: "video",
            onSelect: () => {
              setActiveNav("videos");
              setSection("videos");
              handleVideoTabChange("txt2vid");
            },
          },
          {
            id: "nav-img2vid",
            label: t("shell.commandPalette.navImg2vid"),
            group: t("shell.commandPalette.groupVideos"),
            keywords: "img2vid i2v оживление image video", // i18n-ignore
            icon: "video",
            onSelect: () => {
              setActiveNav("videos");
              setSection("videos");
              handleVideoTabChange("img2vid");
            },
          },
          {
            id: "nav-flf2vid",
            label: t("shell.commandPalette.navFlf2vid"),
            group: t("shell.commandPalette.groupVideos"),
            keywords: "flf2vid fl2va переход кадры first last frame", // i18n-ignore
            icon: "video",
            onSelect: () => {
              setActiveNav("videos");
              setSection("videos");
              handleVideoTabChange("flf2vid");
            },
          },
          {
            id: "nav-ref2vid",
            label: t("shell.commandPalette.navRef2vid"),
            group: t("shell.commandPalette.groupVideos"),
            keywords: "ref2vid ref2va персонаж сцена reference video", // i18n-ignore
            icon: "video",
            onSelect: () => {
              setActiveNav("videos");
              setSection("videos");
              handleVideoTabChange("ref2vid");
            },
          },
          {
            id: "nav-remaster2k",
            label: t("shell.commandPalette.navRemaster2k"),
            group: t("shell.commandPalette.groupVideos"),
            keywords: "remaster 2k апскейл видео upscale", // i18n-ignore
            icon: "video",
            onSelect: () => {
              setActiveNav("videos");
              setSection("videos");
              handleVideoTabChange("remaster2k");
            },
          },
          {
            id: "nav-charswap",
            label: t("shell.commandPalette.navCharswap"),
            group: t("shell.commandPalette.groupVideos"),
            keywords: "charswap swap замена лицо character swap", // i18n-ignore
            icon: "video",
            onSelect: () => {
              setActiveNav("videos");
              setSection("videos");
              handleVideoTabChange("charswap");
            },
          },
          {
            id: "nav-director",
            label: t("shell.commandPalette.navDirector"),
            group: t("shell.commandPalette.groupSections"),
            keywords: "director клип монтаж сцены clips", // i18n-ignore
            icon: "director",
            onSelect: () => setActiveNav("director"),
          },
          {
            id: "nav-gallery",
            label: t("shell.commandPalette.navGallery"),
            group: t("shell.commandPalette.groupSections"),
            keywords: "gallery файлы библиотека files", // i18n-ignore
            icon: "gallery",
            onSelect: () => setActiveNav("gallery"),
          },
          {
            id: "nav-characters",
            label: t("shell.commandPalette.navCharacters"),
            group: t("shell.commandPalette.groupSections"),
            keywords: "characters герои карточки", // i18n-ignore
            icon: "characters",
            onSelect: () => setActiveNav("characters"),
          },
          {
            id: "nav-loras",
            label: t("shell.commandPalette.navLoras"),
            group: t("shell.commandPalette.groupSections"),
            keywords: "lora каталог модели catalog", // i18n-ignore
            icon: "loras",
            onSelect: () => setActiveNav("loras"),
          },
          {
            id: "nav-settings",
            label: t("shell.commandPalette.navSettings"),
            group: t("shell.commandPalette.groupSections"),
            keywords: "settings тема движки обновления themes updates", // i18n-ignore
            icon: "settings",
            onSelect: () => setActiveNav("settings"),
          },
        ] as CommandPaletteAction[]}
      />

      <ComparisonGridModal
        isOpen={isComparisonGridOpen}
        onClose={() => setIsComparisonGridOpen(false)}
        workspacePath={workspacePath}
        promptState={promptState}
        installedEngines={[
          ...(isQwen21Installed ? [{ id: "qwen_21", label: "Qwen 2.1" }] : []),
          { id: "flux2_klein_9b", label: "FLUX Klein 9B" },
          ...(isMossInstalled ? [{ id: "moss_mix", label: "MOSS PM" }] : []),
          ...(isIdeogram46Installed ? [{ id: "ideogram46", label: "Ideogram 4.6" }] : []),
        ]}
        onRegisterGridJobId={(jobId) => {
          comparisonGridJobIdsRef.current.add(jobId);
        }}
        onUnregisterGridJobId={(jobId) => {
          comparisonGridJobIdsRef.current.delete(jobId);
        }}
        onOpenInExplorer={handleOpenInExplorer}
        onAddLog={(msg, level) => addLog(msg, level || "info", "system")}
      />

      <JobQueueDrawer
        isOpen={isJobQueueOpen}
        onClose={() => setIsJobQueueOpen(false)}
        jobs={queueJobs}
        isRunnerActive={isQueueRunnerActive}
        recoveredCount={recoveredQueueCount}
        onToggleRunner={() => {
          setIsQueueRunnerActive((prev) => {
            const next = !prev;
            if (next) setRecoveredQueueCount(0);
            return next;
          });
        }}
        onPromoteJob={async (jobId) => {
          if (!workspacePath) return;
          try {
            await queuePromoteJob(workspacePath, jobId);
            setQueueJobs(await queueListJobs(workspacePath));
            addLog(t("assets.app.logQueuePrioritized"), "info", "system");
          } catch (e) {
            addLog(t("assets.app.logQueuePriorityErr", { error: String(e) }), "error", "system");
          }
        }}
        onRemoveJob={async (jobId) => {
          if (!workspacePath) return;
          await queueRemoveJob(workspacePath, jobId);
          setQueueJobs(await queueListJobs(workspacePath));
        }}
        onClearFinished={async () => {
          if (!workspacePath) return;
          const n = await queueClearFinished(workspacePath);
          setQueueJobs(await queueListJobs(workspacePath));
          addLog(t("assets.app.logQueueCleared", { count: n }), "info", "system");
        }}
        onOpenInExplorer={handleOpenInExplorer}
      />

      {(comfyPortConflict || generationErrorToast) && (
        <div
          className="fixed top-16 right-4 z-50 w-full max-w-md space-y-2 pointer-events-none"
          aria-live="assertive"
        >
          {comfyPortConflict && (
            <div
              role="alert"
              className="pointer-events-auto flex items-start gap-2.5 p-3.5 rounded-xl bg-amber-950/95 border border-amber-500/70 text-amber-50 shadow-2xl text-xs"
            >
              <AlertTriangle className="w-4 h-4 text-amber-400 shrink-0 mt-0.5" />
              <div className="flex-1 min-w-0 space-y-2">
                <div className="font-bold text-amber-300">
                  {t("assets.app.portConflictTitle")}
                </div>
                <p className="text-amber-50/95 leading-relaxed whitespace-pre-wrap break-words">
                  {comfyPortConflict.message}
                </p>
                <div className="flex items-center gap-2">
                  <button
                    type="button"
                    onClick={handleRestartComfyUI}
                    disabled={isRestartingComfy}
                    className="inline-flex items-center gap-1.5 px-2.5 py-1 rounded-md bg-amber-500 hover:bg-amber-400 text-black font-bold transition-colors disabled:opacity-50"
                  >
                    <RotateCw className={`w-3.5 h-3.5 ${isRestartingComfy ? "animate-spin" : ""}`} />
                    {t("assets.app.portConflictRestart")}
                  </button>
                  <button
                    type="button"
                    onClick={() => setIsConsoleOpen(true)}
                    className="inline-flex items-center gap-1 px-2 py-1 rounded-md bg-white/10 hover:bg-white/20 text-amber-100 font-semibold transition-colors"
                  >
                    <Terminal className="w-3.5 h-3.5" />
                    {t("assets.app.genErrorOpenConsole")}
                  </button>
                </div>
              </div>
              <button
                type="button"
                onClick={() => setComfyPortConflict(null)}
                aria-label={t("assets.app.genErrorDismiss")}
                title={t("assets.app.genErrorDismiss")}
                className="p-1 text-amber-200/80 hover:text-white rounded hover:bg-white/10 shrink-0"
              >
                <X className="w-3.5 h-3.5" />
              </button>
            </div>
          )}

          {generationErrorToast && (
            <div
              role="alert"
              className="pointer-events-auto flex items-start gap-2.5 p-3.5 rounded-xl bg-rose-950/95 border border-rose-500/70 text-rose-50 shadow-2xl text-xs"
            >
              <AlertCircle className="w-4 h-4 text-rose-400 shrink-0 mt-0.5" />
              <div className="flex-1 min-w-0 space-y-2">
                <div className="font-bold text-rose-300">
                  {generationErrorToast.title}
                </div>
                <p className="text-rose-50/95 leading-relaxed max-h-40 overflow-y-auto whitespace-pre-wrap break-words">
                  {generationErrorToast.message}
                </p>
                <div className="flex items-center gap-2">
                  <button
                    type="button"
                    onClick={() => setIsConsoleOpen(true)}
                    className="inline-flex items-center gap-1 px-2 py-1 rounded-md bg-white/10 hover:bg-white/20 text-rose-100 font-semibold transition-colors"
                  >
                    <Terminal className="w-3.5 h-3.5" />
                    {t("assets.app.genErrorOpenConsole")}
                  </button>
                </div>
              </div>
              <button
                type="button"
                onClick={() => setGenerationErrorToast(null)}
                aria-label={t("assets.app.genErrorDismiss")}
                title={t("assets.app.genErrorDismiss")}
                className="p-1 text-rose-200/80 hover:text-white rounded hover:bg-white/10 shrink-0"
              >
                <X className="w-3.5 h-3.5" />
              </button>
            </div>
          )}
        </div>
      )}

      {eulaAcceptedVersion !== undefined && eulaAcceptedVersion !== CURRENT_EULA_VERSION && (
        <EulaModal onAccept={handleAcceptEula} onExit={handleExitFromEula} />
      )}

      <SupportModal
        isOpen={isSupportModalOpen}
        onClose={() => setIsSupportModalOpen(false)}
      />
      <UpdateModal
        isOpen={isUpdateModalOpen}
        onClose={() => setIsUpdateModalOpen(false)}
        updateInfo={availableUpdate}
        isGenerationBusy={isAnyJobRunning}
        onSkipVersion={handleSkipUpdateVersion}
      />

      <GlobalTooltipHost />
    </div>
  );
}
