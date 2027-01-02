import React, { useState, useEffect, useCallback, useMemo } from "react";
import {
  FolderOpen,
  CheckCircle2,
  RefreshCw,
  Cpu,
  ExternalLink,
  ShieldCheck,
  Download,
  Key,
  Eye,
  EyeOff,
  Check,
  FileText,
  Sparkles,
  Trash2,
  Upload,
  Terminal,
  ChevronDown,
  ChevronRight,
  Loader2,
  X,
  Sliders,
  RotateCcw,
  ArrowUpCircle,
  HelpCircle,
  Plus,
  Pencil,
  Film,
  User,
  Ban,
  Palette,
  Volume2,
  VolumeX,
  Globe,
  Stamp,
  Heart,
} from "lucide-react";
import { useI18n } from "../i18n";
import {
  getSoundSettings,
  setSoundEnabled,
  setSoundVolume,
  playPromptReadySound,
  playGenerationCompleteSound,
} from "../utils/soundNotifications";
import { SystemSpecs } from "../types/hardware";
import { ComponentStatusItem, InstallProgressPayload } from "../types/installer";
import { SkillEntry, SkillMode } from "../types/prompt";
import {
  DevApiStatus,
  isTauri,
  pickWorkspaceFolder,
  saveCivitaiKey,
  downloadSingleComponent,
  UpdateCheckResult,
  getAppDisplayVersion,
  getComponentsStatus,
  getDevApiStatus,
  setDevApiEnabled,
  openLogsFolder,
  listSkills,
  setSkillMode,
  importSkillFile,
  deleteCustomSkill,
  saveCustomSkill,
  SaveCustomSkillPayload,
  pickSkillFile,
  EnginesUpdateStatus,
  EngineUpdateProgressEvent,
  checkEnginesUpdates,
  updateComfyuiEngine,
  updateLlamaEngine,
  rollbackEngineUpdate,
  CustomNodeUpdateInfo,
  checkCustomNodesUpdates,
  updateCustomNode,
  rollbackCustomNode,
  onEngineUpdateProgress,
  WindowsTdrStatus,
  getWindowsTdrStatus,
  applyWindowsTdrFix,
  setSageAttentionEnabled,
  setVideoVaeInt8Enabled,
} from "../utils/tauri";
import { DiagnosticModal } from "./modals/DiagnosticModal";
import { BrandLogoIcon } from "./BrandLogoIcon";
import {
  STUDIO_THEMES,
  StudioThemeId,
  applyTheme,
  getStoredTheme,
} from "../utils/theme";
import {
  SkillDraft,
  SkillEditorModal,
  skillEntryToDraft,
} from "./modals/SkillEditorModal";
import { SettingsWatermarkSection } from "./SettingsWatermarkSection";
import { DEFAULT_WATERMARK_CONFIG, WatermarkConfig } from "../types/watermark";

import pkg from "../../package.json";

const FALLBACK_APP_VERSION = `v${pkg.version.replace("-", "_")}`;

type SettingsTab = "general" | "components" | "skills" | "watermark";
type ComponentFilter = "all" | "missing" | "optional";

const OPTIONAL_COMPONENT_IDS = new Set([
  "photo_moss_unet",
  "photo_moss_clip",
  "lora_moss_edit",
  "lora_moss_snapref",
  "node_snapref_moss",
  "photo_qwen21_unet",
  "photo_qwen21_clip",
  "photo_qwen21_vae",
  "photo_qwen21_turbo_lora",
  "photo_ideogram46_unet",
  "lora_ideogram46_outpaint",
  "photo_seedvr2",
  "photo_adonis_upscaler",
  "video_unet",
  "video_singularity_v3",
  "video_prism_dmad",
  "video_text_encoder",
  "video_vae",
  "video_audio_vae",
  "lora_mmh3_unlocked",
  "lora_mmh3_realism",
  "lora_mmh3_mystic",
  "video_rtx_vsr",
  "video_codecopsd",
  "video_regenerate_2k",
  "video_vae_int8",
  "video_character_swap",
  "video_character_swap_lora",
  "video_pih3_turbo",
  "tool_ffmpeg",
  "whisper_speech",
  "human_parser",
  "sam3_onnx",
  "migan_onnx",
  "flux2_klein_consistency_v2",
  "llm_qwen35_9b",
  "llm_qwen35_35b",
  "engine_sage_attention",
]);

const BASE_TAB_SKILL_IDS = new Set([
  "qwen21_txt2img",
  "qwen21_ref",
  "qwen21_edit",
  "qwen21_charsheet",
  "image_txt2img",
  "image_ref",
  "image_edit",
  "image_charsheet",
  "moss_txt2img",
  "moss_ref",
  "moss_edit",
  "video_txt2vid",
  "video_img2vid",
  "video_flf2vid",
  "video_ref2vid",
]);

const CATEGORY_CLS: Record<string, string> = {
  core: "bg-blue-500/20 text-blue-400 border-blue-500/30",
  node: "bg-purple-500/20 text-purple-400 border-purple-500/30",
  photo: "bg-amber-500/20 text-amber-400 border-amber-500/30",
  video: "bg-rose-500/20 text-rose-400 border-rose-500/30",
  lora: "bg-emerald-500/20 text-emerald-400 border-emerald-500/30",
  tool: "bg-cyan-500/20 text-cyan-400 border-cyan-500/30",
};

const SKILL_MODE_IDS: SkillMode[] = ["always", "auto", "off"];

interface SettingsViewProps {
  workspacePath: string;
  onWorkspacePathChange: (path: string) => void;
  specs: SystemSpecs | null;
  onTriggerInstall: () => void;
  devApiStatus?: DevApiStatus | null;
  onToggleDevApi?: (enabled: boolean) => Promise<void>;
  isGenerationBusy?: boolean;
  initialTab?: SettingsTab;
  watermarkConfig?: WatermarkConfig;
  onWatermarkConfigChange?: (next: WatermarkConfig) => void;
  isQwen21Installed?: boolean;
  onOpenSupport?: () => void;
  updateCheckOnStartup?: boolean;
  onToggleUpdateCheckOnStartup?: (next: boolean) => void;
  updateIncludePrereleases?: boolean;
  onToggleUpdateIncludePrereleases?: (next: boolean) => void;
  availableUpdate?: UpdateCheckResult | null;
  isCheckingUpdate?: boolean;
  updateCheckStatus?: "idle" | "up_to_date" | "available" | "error";
  updateCheckError?: string | null;
  onCheckUpdatesManual?: () => void;
  onOpenUpdateModal?: () => void;
}

export const SettingsView: React.FC<SettingsViewProps> = ({
  workspacePath,
  onWorkspacePathChange,
  specs,
  onTriggerInstall,
  devApiStatus,
  onToggleDevApi,
  isGenerationBusy = false,
  initialTab = "general",
  watermarkConfig,
  onWatermarkConfigChange,
  isQwen21Installed = false,
  onOpenSupport,
  updateCheckOnStartup = true,
  onToggleUpdateCheckOnStartup,
  updateIncludePrereleases = true,
  onToggleUpdateIncludePrereleases,
  availableUpdate = null,
  isCheckingUpdate = false,
  updateCheckStatus = "idle",
  updateCheckError = null,
  onCheckUpdatesManual,
  onOpenUpdateModal,
}) => {
  const { lang, setLang, t } = useI18n();
  const [activeTab, setActiveTab] = useState<SettingsTab>(initialTab);
  const [localWatermarkCfg, setLocalWatermarkCfg] = useState<WatermarkConfig>(
    watermarkConfig ?? DEFAULT_WATERMARK_CONFIG
  );
  useEffect(() => {
    setActiveTab(initialTab);
  }, [initialTab]);
  useEffect(() => {
    if (watermarkConfig) setLocalWatermarkCfg(watermarkConfig);
  }, [watermarkConfig]);
  const [componentFilter, setComponentFilter] = useState<ComponentFilter>("all");
  const [showBuiltinTabSkills, setShowBuiltinTabSkills] = useState(false);

  const [components, setComponents] = useState<ComponentStatusItem[]>([]);
  const [isLoading, setIsLoading] = useState(false);
  const [lastChecked, setLastChecked] = useState<string | null>(null);

  // Engine updater state (ComfyUI + llama.cpp)
  const [enginesStatus, setEnginesStatus] = useState<EnginesUpdateStatus | null>(null);
  const [isCheckingEngines, setIsCheckingEngines] = useState(false);
  const [updatingEngine, setUpdatingEngine] = useState<"comfyui" | "llama_cpp" | null>(null);
  const [engineProgress, setEngineProgress] = useState<EngineUpdateProgressEvent | null>(null);
  const [engineNotice, setEngineNotice] = useState<{ type: "ok" | "error"; text: string } | null>(null);
  const [updateComfyDeps, setUpdateComfyDeps] = useState(true);

  // Custom Nodes updater state (with backup & rollback)
  const [customNodesStatus, setCustomNodesStatus] = useState<CustomNodeUpdateInfo[]>([]);
  const [isCheckingNodes, setIsCheckingNodes] = useState(false);
  const [updatingNodeId, setUpdatingNodeId] = useState<string | null>(null);
  const [nodeNotice, setNodeNotice] = useState<{ type: "ok" | "error"; text: string } | null>(null);
  const [nodesCheckedOnce, setNodesCheckedOnce] = useState(false);

  // Per-component download state
  const [downloadingId, setDownloadingId] = useState<string | null>(null);
  const [downloadProgress, setDownloadProgress] = useState<InstallProgressPayload | null>(null);
  const [downloadError, setDownloadError] = useState<string | null>(null);

  // Civitai API Key state
  const [civitaiKey, setCivitaiKey] = useState<string>("");
  const [savedCivitaiKey, setSavedCivitaiKey] = useState<string>("");
  const [showKey, setShowKey] = useState<boolean>(false);
  const [isSavingKey, setIsSavingKey] = useState<boolean>(false);
  const [keySavedMessage, setKeySavedMessage] = useState<boolean>(false);
  const [civitaiError, setCivitaiError] = useState<string | null>(null);

  // Release Version & Diagnostics
  const [appVersion, setAppVersion] = useState<string>(FALLBACK_APP_VERSION);
  const [isDiagnosticOpen, setIsDiagnosticOpen] = useState<boolean>(false);

  // Skills state
  const [skills, setSkills] = useState<SkillEntry[]>([]);
  const [skillStatusMsg, setSkillStatusMsg] = useState<string | null>(null);
  const [skillModalOpen, setSkillModalOpen] = useState(false);
  const [skillModalReadOnly, setSkillModalReadOnly] = useState(false);
  const [skillModalIsTabRule, setSkillModalIsTabRule] = useState(false);
  const [skillModalDraft, setSkillModalDraft] = useState<SkillDraft | null>(null);

  // Live QA API state
  const [localDevApiStatus, setLocalDevApiStatus] = useState<DevApiStatus | null>(null);
  const [isTogglingDevApi, setIsTogglingDevApi] = useState(false);
  const [devApiError, setDevApiError] = useState<string | null>(null);

  // SageAttention + Triton speedup toggle state
  const [sageAttentionEnabled, setSageAttentionEnabledState] = useState<boolean>(true);
  const [isTogglingSage, setIsTogglingSage] = useState(false);
  const [sageNotice, setSageNotice] = useState<string | null>(null);

  // Fast Video VAE (INT8 ConvRot) toggle state
  const [videoVaeInt8Enabled, setVideoVaeInt8EnabledState] = useState<boolean>(false);
  const [isTogglingVaeInt8, setIsTogglingVaeInt8] = useState(false);
  const [vaeInt8Notice, setVaeInt8Notice] = useState<string | null>(null);

  // Studio UI Theme state
  const [activeTheme, setActiveTheme] = useState<StudioThemeId>(() => getStoredTheme());

  // Sound notifications state
  const [soundEnabled, setSoundEnabledState] = useState<boolean>(
    () => getSoundSettings().enabled
  );
  const [soundVolume, setSoundVolumeState] = useState<number>(
    () => getSoundSettings().volume
  );

  const handleToggleSoundEnabled = () => {
    const next = !soundEnabled;
    setSoundEnabledState(next);
    setSoundEnabled(next);
    if (next) {
      playPromptReadySound(true);
    }
  };

  const handleSoundVolumeChange = (nextVol: number) => {
    setSoundVolumeState(nextVol);
    setSoundVolume(nextVol);
  };

  const handleSelectTheme = (themeId: StudioThemeId) => {
    setActiveTheme(themeId);
    applyTheme(themeId);
  };

  const effectiveDevApiStatus = devApiStatus ?? localDevApiStatus;

  useEffect(() => {
    if (devApiStatus !== undefined) return;
    getDevApiStatus(workspacePath).then(setLocalDevApiStatus).catch(() => {});
  }, [devApiStatus, workspacePath]);

  const handleDevApiToggle = async () => {
    const nextEnabled = !Boolean(effectiveDevApiStatus?.enabled);
    setIsTogglingDevApi(true);
    setDevApiError(null);
    try {
      if (onToggleDevApi) {
        await onToggleDevApi(nextEnabled);
      } else {
        const updated = await setDevApiEnabled(nextEnabled, workspacePath);
        setLocalDevApiStatus(updated);
      }
    } catch (e) {
      setDevApiError(typeof e === "string" ? e : e instanceof Error ? e.message : String(e));
    } finally {
      setIsTogglingDevApi(false);
    }
  };

  const [tdrStatus, setTdrStatus] = useState<WindowsTdrStatus | null>(null);
  const [isApplyingTdr, setIsApplyingTdr] = useState(false);
  const [tdrFeedback, setTdrFeedback] = useState<string | null>(null);

  useEffect(() => {
    getAppDisplayVersion().then(setAppVersion);
    getWindowsTdrStatus()
      .then(setTdrStatus)
      .catch(() => {});
  }, []);

  const handleApplyTdrFix = async () => {
    setIsApplyingTdr(true);
    setTdrFeedback(null);
    try {
      const updated = await applyWindowsTdrFix();
      setTdrStatus(updated);
      if (updated.tdr_delay_sec >= 60) {
        setTdrFeedback(t("settings.tdrAppliedMsg"));
      } else {
        setTdrFeedback(t("settings.tdrDeniedMsg"));
      }
    } catch (e) {
      setTdrFeedback(typeof e === "string" ? e : e instanceof Error ? e.message : String(e));
    } finally {
      setIsApplyingTdr(false);
    }
  };

  const [llmProfile, setLlmProfileState] = useState<"auto" | "light_9b" | "max_35b">("auto");
  const [isLlm9bInstalled, setIsLlm9bInstalled] = useState(false);
  const [isLlm35bInstalled, setIsLlm35bInstalled] = useState(false);

  useEffect(() => {
    const loadConfig = async () => {
      if (!isTauri()) return;
      try {
        const { invoke } = await import("@tauri-apps/api/core");
        const config = await invoke<{
          civitai_api_key?: string;
          sage_attention_enabled?: boolean;
          video_vae_int8_enabled?: boolean;
          llm_profile?: string | null;
        }>(
          "get_workspace_config",
          { workspacePath }
        );
        const loaded = config?.civitai_api_key || "";
        setCivitaiKey(loaded);
        setSavedCivitaiKey(loaded);
        setSageAttentionEnabledState(config?.sage_attention_enabled ?? true);
        setVideoVaeInt8EnabledState(Boolean(config?.video_vae_int8_enabled));
        if (config?.llm_profile === "light_9b" || config?.llm_profile === "max_35b") {
          setLlmProfileState(config.llm_profile);
        } else {
          setLlmProfileState("auto");
        }
        const comps = await invoke<Array<{ id: string; installed: boolean }>>(
          "check_components_status",
          { workspacePath }
        ).catch(() => []);
        setIsLlm9bInstalled(Boolean(comps.find((c) => c.id === "llm_qwen35_9b")?.installed));
        setIsLlm35bInstalled(Boolean(comps.find((c) => c.id === "llm_qwen35_35b")?.installed));
      } catch (e) {
        console.warn("Failed to load workspace config in SettingsView:", e);
      }
    };
    loadConfig();
  }, [workspacePath]);

  const checkEngines = useCallback(async () => {
    setIsCheckingEngines(true);
    try {
      const res = await checkEnginesUpdates(workspacePath);
      setEnginesStatus(res);
    } catch (err) {
      console.warn("Failed to check engines updates:", err);
    } finally {
      setIsCheckingEngines(false);
    }
  }, [workspacePath]);

  const checkStatus = useCallback(async () => {
    setIsLoading(true);
    try {
      const items = await getComponentsStatus(workspacePath, specs?.preset);
      setComponents(items);
    } catch (err) {
      console.warn("Failed to check component status:", err);
    }
    try {
      const sk = await listSkills(workspacePath);
      setSkills(sk);
    } catch (e) {
      console.warn("Failed to list skills in settings:", e);
    }
    void checkEngines();
    setLastChecked(new Date().toLocaleTimeString());
    setIsLoading(false);
  }, [workspacePath, specs, checkEngines, lang]);

  useEffect(() => {
    const timer = setTimeout(() => {
      void getComponentsStatus(workspacePath, specs?.preset)
        .then(setComponents)
        .catch(() => {});
      void listSkills(workspacePath)
        .then(setSkills)
        .catch(() => {});
    }, 150);
    return () => clearTimeout(timer);
  }, [lang, workspacePath, specs?.preset]);

  useEffect(() => {
    checkStatus();
  }, [checkStatus]);

  useEffect(() => {
    let cancelled = false;
    let unlisten: (() => void) | undefined;
    onEngineUpdateProgress((ev) => {
      setEngineProgress(ev);
    }).then((fn) => {
      if (cancelled) fn();
      else unlisten = fn;
    });
    return () => {
      cancelled = true;
      if (unlisten) unlisten();
    };
  }, []);

  const handleCheckCustomNodes = useCallback(async () => {
    setIsCheckingNodes(true);
    setNodeNotice(null);
    try {
      const list = await checkCustomNodesUpdates(workspacePath);
      setCustomNodesStatus(list);
      setNodesCheckedOnce(true);
    } catch (e) {
      setNodeNotice({
        type: "error",
        text: typeof e === "string" ? e : e instanceof Error ? e.message : String(e),
      });
    } finally {
      setIsCheckingNodes(false);
    }
  }, [workspacePath]);

  const handleUpdateCustomNode = async (nodeId: string) => {
    if (updatingNodeId || updatingEngine || isGenerationBusy) return;
    setNodeNotice(null);
    setUpdatingNodeId(nodeId);
    try {
      const msg = await updateCustomNode(workspacePath, nodeId, true);
      setNodeNotice({ type: "ok", text: msg });
      await handleCheckCustomNodes();
    } catch (e) {
      setNodeNotice({
        type: "error",
        text: typeof e === "string" ? e : e instanceof Error ? e.message : String(e),
      });
    } finally {
      setUpdatingNodeId(null);
    }
  };

  const handleRollbackCustomNode = async (nodeId: string) => {
    if (updatingNodeId || updatingEngine || isGenerationBusy) return;
    setNodeNotice(null);
    setUpdatingNodeId(nodeId);
    try {
      const msg = await rollbackCustomNode(workspacePath, nodeId);
      setNodeNotice({ type: "ok", text: msg });
      await handleCheckCustomNodes();
    } catch (e) {
      setNodeNotice({
        type: "error",
        text: typeof e === "string" ? e : e instanceof Error ? e.message : String(e),
      });
    } finally {
      setUpdatingNodeId(null);
    }
  };

  const handleUpdateComfyui = async () => {
    if (updatingEngine) return;
    setEngineNotice(null);
    setEngineProgress({
      engine: "comfyui",
      stage: "stopping",
      progress: 2,
      message: t("settings.preparingComfyUpdate"),
    });
    setUpdatingEngine("comfyui");
    try {
      const msg = await updateComfyuiEngine(workspacePath, updateComfyDeps);
      setEngineNotice({ type: "ok", text: msg });
      await checkEngines();
    } catch (e) {
      setEngineNotice({
        type: "error",
        text: typeof e === "string" ? e : e instanceof Error ? e.message : String(e),
      });
    } finally {
      setUpdatingEngine(null);
    }
  };

  const handleUpdateLlama = async () => {
    if (updatingEngine) return;
    setEngineNotice(null);
    setEngineProgress({
      engine: "llama_cpp",
      stage: "checking",
      progress: 2,
      message: t("settings.checkingLlamaUpdate"),
    });
    setUpdatingEngine("llama_cpp");
    try {
      const msg = await updateLlamaEngine(workspacePath);
      setEngineNotice({ type: "ok", text: msg });
      await checkEngines();
    } catch (e) {
      setEngineNotice({
        type: "error",
        text: typeof e === "string" ? e : e instanceof Error ? e.message : String(e),
      });
    } finally {
      setUpdatingEngine(null);
    }
  };

  const handleRollbackEngine = async (engine: "comfyui" | "llama_cpp") => {
    if (updatingEngine) return;
    setEngineNotice(null);
    setEngineProgress({
      engine,
      stage: "rolling_back",
      progress: 10,
      message: t("settings.rollingBackMsg"),
    });
    setUpdatingEngine(engine);
    try {
      const msg = await rollbackEngineUpdate(workspacePath, engine);
      setEngineNotice({ type: "ok", text: msg });
      await checkEngines();
    } catch (e) {
      setEngineNotice({
        type: "error",
        text: typeof e === "string" ? e : e instanceof Error ? e.message : String(e),
      });
    } finally {
      setUpdatingEngine(null);
    }
  };

  useEffect(() => {
    if (!downloadingId || !isTauri()) return;
    let disposed = false;
    let unlisten: (() => void) | undefined;
    import("@tauri-apps/api/event").then(({ listen }) => {
      listen<InstallProgressPayload>("install-progress", (event) => {
        if (!disposed) setDownloadProgress(event.payload);
      }).then((fn) => {
        if (disposed) fn();
        else unlisten = fn;
      });
    });
    return () => {
      disposed = true;
      unlisten?.();
    };
  }, [downloadingId]);

  const handleSaveCivitaiKey = async (e: React.FormEvent) => {
    e.preventDefault();
    setIsSavingKey(true);
    setCivitaiError(null);
    try {
      await saveCivitaiKey(workspacePath, civitaiKey);
      setSavedCivitaiKey(civitaiKey);
      setKeySavedMessage(true);
      setTimeout(() => setKeySavedMessage(false), 3000);
    } catch (err) {
      setCivitaiError(t("settings.civitaiSaveErr", { error: String(err) }));
    } finally {
      setIsSavingKey(false);
    }
  };

  const handleBrowseFolder = async () => {
    const selected = await pickWorkspaceFolder(workspacePath);
    if (selected) onWorkspacePathChange(selected);
  };

  const handleOpenPathInExplorer = async (targetPath: string) => {
    if (!isTauri()) return;
    try {
      const { invoke } = await import("@tauri-apps/api/core");
      await invoke("open_in_explorer", { path: targetPath });
    } catch (e) {
      console.warn("Failed to open folder:", e);
    }
  };

  const handleDownloadComponent = async (componentId: string) => {
    if (downloadingId) return;
    setDownloadingId(componentId);
    setDownloadError(null);
    setDownloadProgress(null);
    try {
      await downloadSingleComponent(workspacePath, componentId);
      await checkStatus();
    } catch (err) {
      setDownloadError(typeof err === "string" ? err : String(err));
    } finally {
      setDownloadingId(null);
      setDownloadProgress(null);
    }
  };

  const handleCancelDownload = async () => {
    if (!isTauri()) return;
    try {
      const { invoke } = await import("@tauri-apps/api/core");
      await invoke("cancel_installation");
    } catch (e) {
      console.warn("Cancel error:", e);
    }
  };

  const handleImportSkill = async () => {
    const file = await pickSkillFile();
    if (!file) return;
    try {
      const updated = await importSkillFile(workspacePath, file);
      setSkills(updated);
      setSkillStatusMsg(t("settings.skillImported"));
      setTimeout(() => setSkillStatusMsg(null), 3500);
    } catch (e) {
      setSkillStatusMsg(t("settings.skillImportErr", { error: String(e) }));
      setTimeout(() => setSkillStatusMsg(null), 5000);
    }
  };

  const handleSaveCustomSkill = async (payload: SaveCustomSkillPayload) => {
    const updated = await saveCustomSkill(workspacePath, payload);
    setSkills(updated);
    setSkillStatusMsg(
      payload.skillId
        ? t("settings.skillUpdated")
        : t("settings.skillCreated", { name: payload.name })
    );
    setTimeout(() => setSkillStatusMsg(null), 3500);
  };

  const openCreateSkillModal = (draft: SkillDraft | null = null) => {
    setSkillModalDraft(draft);
    setSkillModalReadOnly(false);
    setSkillModalIsTabRule(false);
    setSkillModalOpen(true);
  };

  const openEditSkillModal = (sk: SkillEntry) => {
    setSkillModalDraft(skillEntryToDraft(sk));
    setSkillModalReadOnly(false);
    setSkillModalIsTabRule(false);
    setSkillModalOpen(true);
  };

  const openViewSkillModal = (sk: SkillEntry, isTabRule: boolean) => {
    setSkillModalDraft(skillEntryToDraft(sk));
    setSkillModalReadOnly(true);
    setSkillModalIsTabRule(isTabRule);
    setSkillModalOpen(true);
  };

  const handleChangeSkillMode = async (skillId: string, mode: SkillMode) => {
    try {
      const updated = await setSkillMode(workspacePath, skillId, mode);
      setSkills(updated);
    } catch (e) {
      setSkillStatusMsg(t("settings.skillModeErr", { error: String(e) }));
      setTimeout(() => setSkillStatusMsg(null), 5000);
    }
  };

  const handleDeleteSkill = async (skillId: string) => {
    try {
      const updated = await deleteCustomSkill(workspacePath, skillId);
      setSkills(updated);
      setSkillStatusMsg(t("settings.skillDeleted"));
      setTimeout(() => setSkillStatusMsg(null), 3000);
    } catch (e) {
      setSkillStatusMsg(t("settings.skillDeleteErr", { error: String(e) }));
      setTimeout(() => setSkillStatusMsg(null), 5000);
    }
  };

  const installedCount = components.filter((c) => c.installed).length;
  const missingCount = components.length - installedCount;
  const isCivitaiDirty = civitaiKey !== savedCivitaiKey;

  const filteredComponents = useMemo(() => {
    if (componentFilter === "missing") {
      return components.filter((c) => !c.installed);
    }
    if (componentFilter === "optional") {
      return components.filter((c) => OPTIONAL_COMPONENT_IDS.has(c.id));
    }
    return components;
  }, [components, componentFilter]);

  const customSkills = useMemo(
    () => skills.filter((s) => s.source === "custom"),
    [skills]
  );
  const builtinAddonSkills = useMemo(
    () => skills.filter((s) => s.source !== "custom" && !BASE_TAB_SKILL_IDS.has(s.id)),
    [skills]
  );
  const builtinTabSkills = useMemo(
    () => skills.filter((s) => s.source !== "custom" && BASE_TAB_SKILL_IDS.has(s.id)),
    [skills]
  );

  const categoryLabel = (category: string) => {
    switch (category) {
      case "core":
        return t("settings.catCore");
      case "node":
        return t("settings.catNode");
      case "photo":
        return t("settings.catPhoto");
      case "video":
        return t("settings.catVideo");
      case "lora":
        return t("settings.catLora");
      case "tool":
        return t("settings.catTool");
      default:
        return category;
    }
  };

  const skillModeMeta = (id: SkillMode) =>
    id === "always"
      ? { label: t("settings.modeAlways"), title: t("settings.modeAlwaysTitle") }
      : id === "auto"
      ? { label: t("settings.modeAuto"), title: t("settings.modeAutoTitle") }
      : { label: t("settings.modeOff"), title: t("settings.modeOffTitle") };

  const quickSkillTemplates = useMemo<
    Array<{ id: string; badge: string; icon: "film" | "user" | "ban"; draft: SkillDraft }>
  >(
    () => [
      {
        id: "tpl_cinematic",
        badge: t("settings.tplCinematicBadge"),
        icon: "film",
        draft: {
          skillId: null,
          name: t("settings.tplCinematicName"),
          description: t("settings.tplCinematicDesc"),
          category: "image",
          mode: "auto",
          keywords: t("settings.tplCinematicKeywords").split(",").map((s) => s.trim()).filter(Boolean),
          content: t("settings.tplCinematicContent"),
        },
      },
      {
        id: "tpl_character",
        badge: t("settings.tplCharBadge"),
        icon: "user",
        draft: {
          skillId: null,
          name: t("settings.tplCharName"),
          description: t("settings.tplCharDesc"),
          category: "all",
          mode: "auto",
          keywords: t("settings.tplCharKeywords").split(",").map((s) => s.trim()).filter(Boolean),
          content: t("settings.tplCharContent"),
        },
      },
      {
        id: "tpl_no_junk",
        badge: t("settings.tplNoJunkBadge"),
        icon: "ban",
        draft: {
          skillId: null,
          name: t("settings.tplNoJunkName"),
          description: t("settings.tplNoJunkDesc"),
          category: "image",
          mode: "always",
          keywords: [],
          content: t("settings.tplNoJunkContent"),
        },
      },
    ],
    [t]
  );

  const renderSkillRow = (sk: SkillEntry) => {
    const isOff = sk.mode === "off";
    const visibleKeywords = sk.keywords.slice(0, 6);
    const hiddenKeywordsCount = Math.max(0, sk.keywords.length - visibleKeywords.length);

    return (
      <div
        key={sk.id}
        className={`bg-brand-black/40 border rounded-lg p-3.5 flex flex-col sm:flex-row sm:items-center justify-between gap-3 transition-opacity ${
          isOff
            ? "border-brand-border/40 opacity-60 hover:opacity-90"
            : "border-brand-border/80"
        }`}
      >
        <div className="min-w-0 space-y-1.5 flex-1">
          <div className="flex items-center gap-2 flex-wrap">
            <span className="text-xs font-bold text-white">{sk.name}</span>
            <span className="text-[10px] font-semibold px-1.5 py-0.5 rounded bg-brand-input text-brand-muted border border-brand-border">
              {sk.category === "image"
                ? t("common.photo")
                : sk.category === "video"
                ? t("common.video")
                : t("common.everywhere")}
            </span>
            {sk.source === "custom" && (
              <span className="text-[10px] px-1.5 py-0.5 rounded bg-brand-accent/15 text-brand-accent border border-brand-accent/30 font-bold">
                {t("settings.customBadge")}
              </span>
            )}
          </div>
          <p className="text-[11px] text-brand-muted line-clamp-2 leading-relaxed">
            {sk.description}
          </p>
          {sk.mode === "auto" && visibleKeywords.length > 0 && (
            <div className="flex flex-wrap items-center gap-1 pt-0.5">
              <span className="text-[10px] text-brand-muted mr-0.5">{t("settings.wordsLabel")}</span>
              {visibleKeywords.map((kw, i) => (
                <span
                  key={`${sk.id}-kw-${i}`}
                  className="text-[10px] px-1.5 py-0.5 rounded bg-brand-input/90 text-white/85 border border-brand-border/80"
                >
                  {kw}
                </span>
              ))}
              {hiddenKeywordsCount > 0 && (
                <span
                  className="text-[10px] px-1.5 py-0.5 rounded bg-brand-input/50 text-brand-muted border border-brand-border/60"
                  title={sk.keywords.join(", ")}
                >
                  +{hiddenKeywordsCount}
                </span>
              )}
            </div>
          )}
        </div>

        <div className="flex items-center space-x-2 shrink-0">
          <div className="inline-flex rounded-lg bg-brand-input p-0.5 border border-brand-border">
            {SKILL_MODE_IDS.map((id) => {
              const opt = skillModeMeta(id);
              return (
                <button
                  key={id}
                  type="button"
                  title={opt.title}
                  onClick={() => handleChangeSkillMode(sk.id, id)}
                  className={`px-2.5 py-1 text-[11px] font-bold rounded-md transition-colors cursor-pointer ${
                    sk.mode === id
                      ? id === "off"
                        ? "bg-brand-border text-white"
                        : "bg-brand-accent text-black"
                      : "text-brand-muted hover:text-white"
                  }`}
                >
                  {opt.label}
                </button>
              );
            })}
          </div>

          {sk.source === "custom" ? (
            <>
              <button
                type="button"
                onClick={() => openEditSkillModal(sk)}
                title={t("settings.editRuleTitle")}
                className="p-1.5 rounded-lg bg-brand-input hover:bg-brand-border text-brand-muted hover:text-white border border-brand-border transition-colors cursor-pointer"
              >
                <Pencil className="w-3.5 h-3.5" />
              </button>
              <button
                type="button"
                onClick={() => handleDeleteSkill(sk.id)}
                title={t("settings.deleteRuleTitle")}
                className="p-1.5 rounded-lg bg-brand-input hover:bg-red-500/20 text-brand-muted hover:text-red-400 border border-brand-border transition-colors cursor-pointer"
              >
                <Trash2 className="w-3.5 h-3.5" />
              </button>
            </>
          ) : (
            <button
              type="button"
              onClick={() => openViewSkillModal(sk, false)}
              title={t("settings.viewRuleTitle")}
              className="p-1.5 rounded-lg bg-brand-input hover:bg-brand-border text-brand-muted hover:text-white border border-brand-border transition-colors cursor-pointer"
            >
              <Eye className="w-3.5 h-3.5" />
            </button>
          )}
        </div>
      </div>
    );
  };

  const renderBuiltinTabSkillRow = (sk: SkillEntry) => (
    <div
      key={sk.id}
      className="bg-brand-black/30 border border-brand-border/50 rounded-lg px-3.5 py-2.5 flex flex-col sm:flex-row sm:items-center justify-between gap-2.5"
    >
      <div className="min-w-0 space-y-0.5 flex-1">
        <div className="flex items-center gap-2 flex-wrap">
          <span className="text-xs font-semibold text-white">{sk.name}</span>
          <span className="text-[10px] font-semibold px-1.5 py-0.5 rounded bg-brand-input text-brand-muted border border-brand-border">
            {sk.category === "image" ? t("common.photo") : t("common.video")}
          </span>
        </div>
        <p className="text-[11px] text-brand-muted line-clamp-1">{sk.description}</p>
      </div>
      <div className="flex items-center space-x-2 shrink-0">
        <span className="text-[10px] font-semibold px-2 py-1 rounded bg-brand-input/80 text-brand-muted border border-brand-border">
          {t("settings.autoForTab")}
        </span>
        <button
          type="button"
          onClick={() => openViewSkillModal(sk, true)}
          title={t("settings.viewSystemRuleTitle")}
          className="px-2.5 py-1 rounded-lg bg-brand-input hover:bg-brand-border text-brand-muted hover:text-white border border-brand-border text-[11px] font-semibold flex items-center space-x-1 transition-colors cursor-pointer"
        >
          <Eye className="w-3 h-3" />
          <span>{t("settings.textBtn")}</span>
        </button>
      </div>
    </div>
  );

  return (
    <div className="flex-1 min-h-0 bg-brand-black flex flex-col items-center select-none overflow-hidden">
      {/* Sticky / Pinned Header + Sub-tabs (like LoRA Manager) */}
      <div className="w-full max-w-5xl shrink-0 px-6 pt-6 pb-4 border-b border-brand-border space-y-4 bg-brand-black">
        <div className="flex flex-wrap items-center justify-between gap-3">
          <div className="space-y-1">
            <div className="flex items-center space-x-3">
              <h1 className="text-2xl font-black text-white">{t("settings.title")}</h1>
              <span className="px-2.5 py-0.5 rounded-full bg-brand-accent/15 border border-brand-accent/40 text-brand-accent font-mono text-xs font-bold tracking-tight">
                {appVersion}
              </span>
            </div>
            <p className="text-xs text-brand-muted">
              {t("settings.subtitle")}
            </p>
          </div>

          <button
            onClick={checkStatus}
            disabled={isLoading || isCheckingEngines}
            className="px-3.5 py-2 bg-brand-input hover:bg-brand-border text-white text-xs font-semibold rounded-lg border border-brand-border hover:border-brand-muted transition-colors flex items-center space-x-2 cursor-pointer"
          >
            <RefreshCw className={`w-3.5 h-3.5 ${isLoading || isCheckingEngines ? "animate-spin text-brand-accent" : ""}`} />
            <span>{isLoading ? t("settings.checking") : t("settings.refreshStatus")}</span>
          </button>
        </div>

        {/* 3 Clean Tabs */}
        <div className="flex flex-wrap items-center gap-2">
          <button
            type="button"
            onClick={() => setActiveTab("general")}
            className={`px-3.5 py-2 rounded-lg text-xs font-bold border transition-all flex items-center space-x-2 cursor-pointer ${
              activeTab === "general"
                ? "bg-brand-accent text-black border-brand-accent"
                : "bg-brand-card text-brand-muted border-brand-border hover:text-white"
            }`}
          >
            <Sliders className="w-3.5 h-3.5" />
            <span>{t("settings.tabGeneral")}</span>
          </button>

          <button
            type="button"
            onClick={() => setActiveTab("components")}
            className={`px-3.5 py-2 rounded-lg text-xs font-bold border transition-all flex items-center space-x-2 cursor-pointer ${
              activeTab === "components"
                ? "bg-brand-accent text-black border-brand-accent"
                : "bg-brand-card text-brand-muted border-brand-border hover:text-white"
            }`}
          >
            <ShieldCheck className="w-3.5 h-3.5" />
            <span>{t("settings.tabComponents")}</span>
            {missingCount > 0 && (
              <span
                className={`px-1.5 py-0.5 rounded text-[10px] font-bold ${
                  activeTab === "components"
                    ? "bg-black/20 text-black"
                    : "bg-amber-500/20 text-amber-400 border border-amber-500/30"
                }`}
              >
                -{missingCount}
              </span>
            )}
          </button>

          <button
            type="button"
            onClick={() => setActiveTab("skills")}
            className={`px-3.5 py-2 rounded-lg text-xs font-bold border transition-all flex items-center space-x-2 cursor-pointer ${
              activeTab === "skills"
                ? "bg-brand-accent text-black border-brand-accent"
                : "bg-brand-card text-brand-muted border-brand-border hover:text-white"
            }`}
          >
            <Sparkles className="w-3.5 h-3.5" />
            <span>{t("settings.tabSkills")}</span>
          </button>

          <button
            type="button"
            onClick={() => setActiveTab("watermark")}
            className={`px-3.5 py-2 rounded-lg text-xs font-bold border transition-all flex items-center space-x-2 cursor-pointer ${
              activeTab === "watermark"
                ? "bg-brand-accent text-black border-brand-accent"
                : "bg-brand-card text-brand-muted border-brand-border hover:text-white"
            }`}
          >
            <Stamp className="w-3.5 h-3.5" />
            <span>{t("watermark.tabTitle")}</span>
          </button>
        </div>
      </div>

      {/* Scrollable Body */}
      <div className="flex-1 min-h-0 w-full overflow-y-auto px-6 pb-12 flex flex-col items-center">
        <div className="w-full max-w-5xl space-y-5 pt-5">

        {isGenerationBusy && (
          <div className="rounded-xl bg-amber-500/10 border border-amber-500/35 px-4 py-2.5 text-xs text-amber-400 flex items-center gap-2">
            <Loader2 className="w-3.5 h-3.5 animate-spin shrink-0" />
            <span>
              {t("settings.busyBanner")}
            </span>
          </div>
        )}

        {/* TAB 4: WATERMARK / AUTHOR SIGNATURE */}
        {activeTab === "watermark" && (
          <SettingsWatermarkSection
            workspacePath={workspacePath}
            config={watermarkConfig ?? localWatermarkCfg}
            onConfigChange={(next) => {
              setLocalWatermarkCfg(next);
              onWatermarkConfigChange?.(next);
            }}
            isQwen21Installed={isQwen21Installed}
          />
        )}

        {/* TAB 1: GENERAL */}
        {activeTab === "general" && (
          <div className="space-y-5">
            {/* Interface Language Selector */}
            <section className="bg-brand-card p-4 rounded-xl border border-brand-border flex flex-col sm:flex-row sm:items-center justify-between gap-3">
              <div className="space-y-0.5">
                <h3 className="text-sm font-bold text-white flex items-center space-x-2">
                  <Globe className="w-4 h-4 text-brand-accent" />
                  <span>{t("settings.langCardTitle")}</span>
                </h3>
                <p className="text-[11px] text-brand-muted">
                  {t("settings.langCardHint")}
                </p>
              </div>
              <div className="inline-flex rounded-lg bg-brand-input p-1 border border-brand-border shrink-0">
                <button
                  type="button"
                  onClick={() => setLang("ru")}
                  aria-pressed={lang === "ru"}
                  className={`px-4 py-1.5 rounded-md text-xs font-bold transition-colors cursor-pointer ${
                    lang === "ru"
                      ? "bg-brand-accent text-black"
                      : "text-brand-muted hover:text-white"
                  }`}
                >
                  {t("common.langNameRu")}
                </button>
                <button
                  type="button"
                  onClick={() => setLang("en")}
                  aria-pressed={lang === "en"}
                  className={`px-4 py-1.5 rounded-md text-xs font-bold transition-colors cursor-pointer ${
                    lang === "en"
                      ? "bg-brand-accent text-black"
                      : "text-brand-muted hover:text-white"
                  }`}
                >
                  {t("common.langNameEn")}
                </button>
              </div>
            </section>

            {/* UI Theme Selector (compact single-row 6-card grid) */}
            <section className="bg-brand-card p-4 rounded-xl border border-brand-border space-y-3">
              <div className="flex items-center justify-between gap-2">
                <h3 className="text-sm font-bold text-white flex items-center space-x-2">
                  <Palette className="w-4 h-4 text-brand-accent" />
                  <span>{t("settings.themeTitle")}</span>
                </h3>
                <span className="text-[11px] text-brand-muted">
                  {t("settings.themeHint")}
                </span>
              </div>

              <div className="grid grid-cols-2 sm:grid-cols-3 lg:grid-cols-6 gap-2">
                {STUDIO_THEMES.map((theme) => {
                  const isSelected = activeTheme === theme.id;
                  const p = theme.preview;
                  const themeName = t(theme.nameKey as any);
                  const themeSub = t(theme.subtitleKey as any);
                  return (
                    <button
                      key={theme.id}
                      type="button"
                      onClick={() => handleSelectTheme(theme.id)}
                      aria-pressed={isSelected}
                      title={`${themeName} — ${themeSub}`}
                      className={`text-left rounded-lg border p-2 transition-all cursor-pointer space-y-1.5 ${
                        isSelected
                          ? "bg-brand-accent/10 border-brand-accent ring-1 ring-brand-accent/40"
                          : "bg-brand-black/30 border-brand-border hover:border-brand-muted"
                      }`}
                    >
                      {/* Compact Mini UI Preview */}
                      <div
                        style={{
                          backgroundColor: p.bg,
                          borderColor: p.border,
                        }}
                        className="rounded-md border p-1.5 space-y-1 overflow-hidden"
                      >
                        <div
                          style={{
                            backgroundColor: p.card,
                            borderColor: p.border,
                          }}
                          className="rounded border px-1.5 py-1 flex items-center justify-between"
                        >
                          <span
                            style={
                              {
                                "--logo-bg": p.logoBg,
                                "--logo-border": p.logoBorder,
                                "--logo-accent": p.accent,
                                "--logo-fg":
                                  theme.id === "classic-dark"
                                    ? "#A1A1AA"
                                    : theme.id === "classic-light"
                                    ? "#71717A"
                                    : p.fg,
                              } as React.CSSProperties
                            }
                          >
                            <BrandLogoIcon className="w-3.5 h-3.5" />
                          </span>
                          <span
                            style={{ backgroundColor: p.accent }}
                            className="h-1.5 w-6 rounded-sm"
                          />
                        </div>

                        <div className="grid grid-cols-2 gap-1">
                          <div
                            style={{ backgroundColor: p.input }}
                            className="h-3 rounded-sm"
                          />
                          <div
                            style={{ backgroundColor: p.card, borderColor: p.border }}
                            className="h-3 rounded-sm border"
                          />
                        </div>
                      </div>

                      {/* Theme Name + Active Dot/Check */}
                      <div className="flex items-center justify-between gap-1">
                        <span
                          className={`text-[11px] font-bold leading-tight truncate ${
                            isSelected ? "text-brand-accent" : "text-white"
                          }`}
                        >
                          {themeName}
                        </span>
                        {isSelected && (
                          <span className="w-3.5 h-3.5 rounded-full bg-brand-accent text-black flex items-center justify-center shrink-0">
                            <Check className="w-2.5 h-2.5 stroke-[3]" />
                          </span>
                        )}
                      </div>
                    </button>
                  );
                })}
              </div>
            </section>

            {/* Workspace Path */}
            <section className="bg-brand-card p-5 rounded-xl border border-brand-border space-y-3">
              <div className="flex items-center justify-between">
                <h3 className="text-sm font-bold text-white flex items-center space-x-2">
                  <FolderOpen className="w-4 h-4 text-brand-accent" />
                  <span>{t("settings.workspaceTitle")}</span>
                </h3>
                <span className="text-xs text-emerald-400 font-medium">{t("settings.workspaceReady")}</span>
              </div>
              <p className="text-xs text-brand-muted">
                {t("settings.workspaceDesc")}
              </p>

              <div className="flex flex-col sm:flex-row gap-2.5 pt-1">
                <input
                  type="text"
                  value={workspacePath}
                  disabled={isGenerationBusy}
                  onChange={(e) => onWorkspacePathChange(e.target.value)}
                  title={
                    isGenerationBusy
                      ? t("settings.workspaceBusyTitle")
                      : undefined
                  }
                  className="flex-1 bg-brand-input border border-brand-border rounded-lg px-3.5 py-2 text-xs text-white font-mono focus:outline-none focus:border-brand-accent disabled:opacity-45 disabled:cursor-not-allowed"
                />
                <div className="flex items-center space-x-2">
                  <button
                    disabled={isGenerationBusy}
                    onClick={handleBrowseFolder}
                    title={
                      isGenerationBusy
                        ? t("settings.workspaceBusyTitle")
                        : t("settings.changeBtnTitle")
                    }
                    className="px-4 py-2 bg-brand-input hover:bg-brand-border text-white text-xs font-semibold rounded-lg border border-brand-border transition-colors flex items-center space-x-1.5 cursor-pointer disabled:opacity-40 disabled:cursor-not-allowed"
                  >
                    <FolderOpen className="w-3.5 h-3.5 text-brand-accent" />
                    <span>{t("settings.changeBtn")}</span>
                  </button>
                  <button
                    onClick={() => handleOpenPathInExplorer(workspacePath)}
                    className="px-3.5 py-2 bg-brand-input hover:bg-brand-border text-brand-muted hover:text-white text-xs font-semibold rounded-lg border border-brand-border transition-colors flex items-center space-x-1.5 cursor-pointer"
                    title={t("settings.explorerBtnTitle")}
                  >
                    <ExternalLink className="w-3.5 h-3.5" />
                    <span>{t("settings.explorerBtn")}</span>
                  </button>
                </div>
              </div>
            </section>

            {/* Civitai API Key */}
            <section className="bg-brand-card p-5 rounded-xl border border-brand-border space-y-3">
              <div className="flex items-center justify-between">
                <h3 className="text-sm font-bold text-white flex items-center space-x-2">
                  <Key className="w-4 h-4 text-brand-accent" />
                  <span>{t("settings.civitaiTitle")}</span>
                </h3>
                {savedCivitaiKey ? (
                  <span className="text-xs text-emerald-400 font-medium flex items-center space-x-1">
                    <Check className="w-3.5 h-3.5" />
                    <span>{t("settings.civitaiSet")}</span>
                  </span>
                ) : (
                  <span className="text-xs text-brand-muted font-medium">{t("settings.civitaiNotSet")}</span>
                )}
              </div>
              <p className="text-xs text-brand-muted">
                {t("settings.civitaiDescPrefix")} <code className="text-brand-accent">settings.json</code>.
              </p>

              <form onSubmit={handleSaveCivitaiKey} className="flex flex-col sm:flex-row gap-2.5 pt-1">
                <div className="relative flex-1">
                  <input
                    type={showKey ? "text" : "password"}
                    value={civitaiKey}
                    onChange={(e) => {
                      setCivitaiKey(e.target.value);
                      if (civitaiError) setCivitaiError(null);
                    }}
                    placeholder={t("settings.civitaiPlaceholder")}
                    className="w-full bg-brand-input border border-brand-border rounded-lg pl-3.5 pr-10 py-2 text-xs text-white font-mono focus:outline-none focus:border-brand-accent"
                  />
                  <button
                    type="button"
                    onClick={() => setShowKey(!showKey)}
                    className="absolute right-2.5 top-1/2 -translate-y-1/2 text-brand-muted hover:text-white p-1"
                    title={showKey ? t("settings.civitaiHide") : t("settings.civitaiShow")}
                  >
                    {showKey ? <EyeOff className="w-3.5 h-3.5" /> : <Eye className="w-3.5 h-3.5" />}
                  </button>
                </div>
                <button
                  type="submit"
                  disabled={isSavingKey || (!isCivitaiDirty && Boolean(savedCivitaiKey))}
                  className={`px-5 py-2 font-bold text-xs rounded-lg transition-colors flex items-center justify-center space-x-1.5 shrink-0 ${
                    isCivitaiDirty
                      ? "bg-brand-accent hover:bg-brand-accent-hover text-black cursor-pointer"
                      : "bg-brand-input text-brand-muted border border-brand-border cursor-default"
                  }`}
                >
                  <Check className="w-3.5 h-3.5" />
                  <span>
                    {isSavingKey
                      ? t("common.saving")
                      : keySavedMessage
                      ? t("common.saved")
                      : isCivitaiDirty
                      ? t("common.save")
                      : t("common.saved")}
                  </span>
                </button>
              </form>
              {civitaiError && (
                <div className="text-xs text-rose-400 bg-rose-500/10 border border-rose-500/30 rounded-lg px-3 py-2">
                  {civitaiError}
                </div>
              )}
            </section>

            {/* Hardware Summary */}
            {specs && (
              <section className="bg-brand-card p-5 rounded-xl border border-brand-border space-y-3">
                <div className="flex items-center justify-between">
                  <h3 className="text-sm font-bold text-white flex items-center space-x-2">
                    <Cpu className="w-4 h-4 text-brand-accent" />
                    <span>{t("settings.hwTitle")}</span>
                  </h3>
                  <span className="text-[11px] font-mono px-2 py-0.5 rounded bg-brand-input border border-brand-border text-brand-accent">
                    {specs.preset.id}
                  </span>
                </div>
                <div className="grid grid-cols-1 md:grid-cols-3 gap-3 text-xs">
                  <div className="bg-brand-black/40 p-3 rounded-lg border border-brand-border/60">
                    <div className="text-brand-muted mb-0.5">{t("settings.hwGpu")}</div>
                    <div className="font-bold text-white truncate" title={specs.gpu.name}>
                      {specs.gpu.name}
                    </div>
                    <div className="text-[11px] text-brand-accent font-mono">
                      {specs.gpu.vram_gb.toFixed(1)} {t("common.gbShort")} VRAM
                    </div>
                  </div>
                  <div className="bg-brand-black/40 p-3 rounded-lg border border-brand-border/60">
                    <div className="text-brand-muted mb-0.5">{t("settings.hwCpuRam")}</div>
                    <div className="font-bold text-white truncate" title={specs.cpu_brand}>
                      {specs.cpu_brand}
                    </div>
                    <div className="text-[11px] text-brand-muted font-mono">
                      {specs.cpu_cores} {t("settings.hwThreads")} · {specs.total_ram_gb.toFixed(0)} {t("common.gbShort")} {t("settings.hwRam")}
                    </div>
                  </div>
                  <div className="bg-brand-black/40 p-3 rounded-lg border border-brand-border/60">
                    <div className="text-brand-muted mb-0.5">{t("settings.hwActivePreset")}</div>
                    <div className="font-bold text-white truncate">{specs.preset.name}</div>
                    <div className="text-[11px] text-brand-muted truncate">
                      {specs.preset.flux2_unet}
                    </div>
                  </div>
                </div>

                {/* AI Agent LLM Profile Switcher (9B vs 35B) */}
                <div className="bg-brand-input/60 border border-brand-border rounded-lg p-3.5 space-y-2.5">
                  <div className="flex items-center justify-between gap-2">
                    <span className="text-xs font-bold text-white">
                      {t("settings.llmProfileTitle")}
                    </span>
                    <span className="text-[10px] font-mono text-brand-muted">
                      {t("settings.llmProfileHint")}
                    </span>
                  </div>
                  <div className="grid grid-cols-1 sm:grid-cols-2 gap-2">
                    {(
                      [
                        {
                          id: "light_9b" as const,
                          installed: isLlm9bInstalled,
                          title: t("settings.llmProfile9bTitle"),
                          desc: isLlm9bInstalled
                            ? t("settings.llmProfile9bDesc")
                            : t("settings.llmProfile9bMissing"),
                        },
                        {
                          id: "max_35b" as const,
                          installed: isLlm35bInstalled,
                          title: t("settings.llmProfile35bTitle"),
                          desc: isLlm35bInstalled
                            ? t("settings.llmProfile35bDesc")
                            : t("settings.llmProfile35bMissing"),
                        },
                      ] as const
                    ).map((opt) => {
                      const effectiveActive =
                        llmProfile === "auto"
                          ? (specs.total_ram_gb <= 36.5 && isLlm9bInstalled) || !isLlm35bInstalled
                            ? "light_9b"
                            : "max_35b"
                          : llmProfile;
                      const active = effectiveActive === opt.id;
                      return (
                        <button
                          key={opt.id}
                          type="button"
                          onClick={async () => {
                            if (!opt.installed) {
                              setActiveTab("components");
                              return;
                            }
                            setLlmProfileState(opt.id);
                            try {
                              const { setLlmProfile } = await import("../utils/tauri");
                              await setLlmProfile(workspacePath, opt.id);
                            } catch (err) {
                              console.warn("set_llm_profile failed:", err);
                            }
                          }}
                          className={`text-left px-3 py-2 rounded-lg border transition-all cursor-pointer ${
                            active
                              ? "bg-brand-accent/15 border-brand-accent text-white"
                              : "bg-brand-black/40 border-brand-border text-brand-muted hover:text-white hover:border-brand-muted"
                          }`}
                        >
                          <div className={`text-xs font-bold ${active ? "text-brand-accent" : "text-white"}`}>
                            {opt.title}
                          </div>
                          <div className="text-[11px] text-brand-muted mt-0.5 leading-snug">
                            {opt.desc}
                          </div>
                        </button>
                      );
                    })}
                  </div>
                </div>

                {specs.gpu.supports_sage_attention && (
                  <div className="flex flex-col sm:flex-row sm:items-center justify-between gap-3 bg-brand-input/60 border border-brand-border rounded-lg p-3.5">
                    <div className="space-y-1">
                      <div className="flex items-center space-x-2">
                        <Sparkles className="w-4 h-4 text-brand-accent shrink-0" />
                        <span className="text-xs font-bold text-white">
                          {t("settings.sageTitle")}
                        </span>
                        {sageAttentionEnabled && (
                          <span className="text-[11px] font-mono px-2 py-0.5 rounded bg-emerald-500/15 text-emerald-400 border border-emerald-500/30 font-semibold">
                            {t("settings.enabledBadge")}
                          </span>
                        )}
                      </div>
                      <p className="text-[11px] text-brand-muted">
                        {t("settings.sageDesc")}
                      </p>
                      {sageNotice && <p className="text-[11px] text-brand-accent">{sageNotice}</p>}
                    </div>

                    <button
                      type="button"
                      role="switch"
                      aria-checked={sageAttentionEnabled}
                      disabled={isTogglingSage}
                      onClick={async () => {
                        const next = !sageAttentionEnabled;
                        setIsTogglingSage(true);
                        setSageNotice(null);
                        try {
                          await setSageAttentionEnabled(workspacePath, next);
                          setSageAttentionEnabledState(next);
                          setSageNotice(t("settings.sageSavedNotice"));
                        } catch (e) {
                          setSageNotice(`${t("common.error")}: ${String(e)}`);
                        } finally {
                          setIsTogglingSage(false);
                        }
                      }}
                      className={`relative inline-flex h-6 w-11 shrink-0 items-center rounded-full border transition-colors cursor-pointer disabled:opacity-50 ${
                        sageAttentionEnabled
                          ? "bg-brand-accent border-brand-accent"
                          : "bg-brand-black border-brand-border"
                      }`}
                    >
                      <span
                        className={`inline-block h-4 w-4 transform rounded-full transition-transform ${
                          sageAttentionEnabled
                            ? "translate-x-6 bg-black"
                            : "translate-x-1 bg-brand-muted"
                        }`}
                      />
                    </button>
                  </div>
                )}

                {/* Fast Video VAE (INT8 ConvRot) user toggle */}
                {(() => {
                  const vaeInt8Installed = Boolean(
                    components.find((c) => c.id === "video_vae_int8")?.installed
                  );
                  return (
                    <div className="mt-3 pt-3 border-t border-brand-border/60 flex items-center justify-between gap-4">
                      <div className="space-y-1">
                        <div className="flex items-center space-x-2 flex-wrap gap-y-1">
                          <span className="text-xs font-bold text-white">
                            {t("settings.vaeInt8Title")}
                          </span>
                          {videoVaeInt8Enabled && vaeInt8Installed ? (
                            <span className="text-[11px] font-mono px-2 py-0.5 rounded bg-emerald-500/15 text-emerald-400 border border-emerald-500/30 font-semibold">
                              {t("settings.enabledBadge")}
                            </span>
                          ) : !vaeInt8Installed ? (
                            <span className="text-[11px] font-mono px-2 py-0.5 rounded bg-brand-input text-brand-muted border border-brand-border">
                              {t("settings.vaeInt8NotDownloaded")}
                            </span>
                          ) : null}
                        </div>
                        <p className="text-[11px] text-brand-muted leading-relaxed">
                          {t("settings.vaeInt8Desc")}
                        </p>
                        {!vaeInt8Installed && (
                          <p className="text-[11px] text-brand-accent">
                            {t("settings.vaeInt8Hint")}
                          </p>
                        )}
                        {vaeInt8Notice && <p className="text-[11px] text-brand-accent">{vaeInt8Notice}</p>}
                      </div>

                      <button
                        type="button"
                        role="switch"
                        aria-checked={videoVaeInt8Enabled && vaeInt8Installed}
                        disabled={isTogglingVaeInt8 || !vaeInt8Installed}
                        title={
                          vaeInt8Installed
                            ? t("settings.vaeInt8TooltipOn")
                            : t("settings.vaeInt8TooltipOff")
                        }
                        onClick={async () => {
                          const next = !videoVaeInt8Enabled;
                          setIsTogglingVaeInt8(true);
                          setVaeInt8Notice(null);
                          try {
                            await setVideoVaeInt8Enabled(workspacePath, next);
                            setVideoVaeInt8EnabledState(next);
                            setVaeInt8Notice(
                              next
                                ? t("settings.vaeInt8EnabledMsg")
                                : t("settings.vaeInt8DisabledMsg")
                            );
                          } catch (e) {
                            setVaeInt8Notice(`${t("common.error")}: ${String(e)}`);
                          } finally {
                            setIsTogglingVaeInt8(false);
                          }
                        }}
                        className={`relative inline-flex h-6 w-11 shrink-0 items-center rounded-full border transition-colors cursor-pointer disabled:opacity-40 disabled:cursor-not-allowed ${
                          videoVaeInt8Enabled && vaeInt8Installed
                            ? "bg-brand-accent border-brand-accent"
                            : "bg-brand-black border-brand-border"
                        }`}
                      >
                        <span
                          className={`inline-block h-4 w-4 transform rounded-full transition-transform ${
                            videoVaeInt8Enabled && vaeInt8Installed
                              ? "translate-x-6 bg-black"
                              : "translate-x-1 bg-brand-muted"
                          }`}
                        />
                      </button>
                    </div>
                  );
                })()}
              </section>
            )}

            {/* Sound Notifications */}
            <section className="bg-brand-card p-5 rounded-xl border border-brand-border space-y-4">
              <div className="flex items-center justify-between border-b border-brand-border pb-3">
                <h3 className="text-sm font-bold text-white flex items-center space-x-2">
                  {soundEnabled ? (
                    <Volume2 className="w-4 h-4 text-brand-accent" />
                  ) : (
                    <VolumeX className="w-4 h-4 text-brand-muted" />
                  )}
                  <span>{t("settings.soundTitle")}</span>
                </h3>
                <button
                  type="button"
                  onClick={handleToggleSoundEnabled}
                  role="switch"
                  aria-checked={soundEnabled}
                  className={`relative inline-flex h-6 w-11 shrink-0 items-center rounded-full border transition-colors cursor-pointer ${
                    soundEnabled
                      ? "bg-brand-accent border-brand-accent"
                      : "bg-brand-black border-brand-border"
                  }`}
                >
                  <span
                    className={`inline-block h-4 w-4 transform rounded-full transition-transform ${
                      soundEnabled
                        ? "translate-x-6 bg-black"
                        : "translate-x-1 bg-brand-muted"
                    }`}
                  />
                </button>
              </div>

              <div className="flex flex-col sm:flex-row sm:items-center justify-between gap-4">
                <div className="flex items-center gap-3 flex-1 max-w-xs">
                  <span className="text-xs text-brand-muted whitespace-nowrap">{t("settings.soundVolume")}</span>
                  <input
                    type="range"
                    min={0.1}
                    max={1}
                    step={0.05}
                    value={soundVolume}
                    disabled={!soundEnabled}
                    onChange={(e) => handleSoundVolumeChange(parseFloat(e.target.value))}
                    className="flex-1 accent-[rgb(var(--brand-accent))] cursor-pointer disabled:opacity-40"
                  />
                  <span className="text-xs font-mono text-white w-9 text-right">
                    {Math.round(soundVolume * 100)}%
                  </span>
                </div>

                <div className="flex flex-wrap items-center gap-2">
                  <button
                    type="button"
                    onClick={() => playPromptReadySound(true)}
                    className="px-3 py-1.5 rounded-lg border border-brand-border bg-brand-input hover:border-brand-accent text-xs font-semibold text-white transition-colors flex items-center gap-1.5 cursor-pointer"
                  >
                    <Volume2 className="w-3.5 h-3.5 text-brand-accent" />
                    <span>{t("settings.soundPromptReady")}</span>
                  </button>
                  <button
                    type="button"
                    onClick={() => playGenerationCompleteSound(true)}
                    className="px-3 py-1.5 rounded-lg border border-brand-border bg-brand-input hover:border-brand-accent text-xs font-semibold text-white transition-colors flex items-center gap-1.5 cursor-pointer"
                  >
                    <Volume2 className="w-3.5 h-3.5 text-brand-accent" />
                    <span>{t("settings.soundGenReady")}</span>
                  </button>
                </div>
              </div>
            </section>

            {/* Diagnostics & QA API */}
            <section className="bg-brand-card p-5 rounded-xl border border-brand-border space-y-4">
              <div className="flex items-center justify-between border-b border-brand-border pb-3">
                <h3 className="text-sm font-bold text-white flex items-center space-x-2">
                  <FileText className="w-4 h-4 text-brand-accent" />
                  <span>{t("settings.diagTitle")}</span>
                </h3>
                <span className="text-[11px] text-brand-muted">{t("settings.diagHint")}</span>
              </div>

              <div className="flex flex-wrap items-center gap-3">
                <button
                  onClick={() => setIsDiagnosticOpen(true)}
                  className="px-4 py-2 bg-brand-accent hover:bg-brand-accent-hover text-black font-bold text-xs rounded-lg transition-colors flex items-center space-x-2 cursor-pointer"
                >
                  <FileText className="w-4 h-4" />
                  <span>{t("settings.diagReportBtn")}</span>
                </button>

                <button
                  onClick={async () => {
                    try {
                      await openLogsFolder(workspacePath);
                    } catch (e) {
                      console.error(e);
                    }
                  }}
                  className="px-4 py-2 bg-brand-input hover:bg-brand-border text-white font-semibold text-xs rounded-lg border border-brand-border transition-colors flex items-center space-x-2 cursor-pointer"
                >
                  <FolderOpen className="w-4 h-4 text-brand-muted" />
                  <span>{t("settings.diagLogsBtn")}</span>
                </button>
              </div>

              {effectiveDevApiStatus?.available !== false && (
              <div className="flex flex-col sm:flex-row sm:items-center justify-between gap-3 bg-brand-input/60 border border-brand-border rounded-lg p-3.5">
                <div className="space-y-1">
                  <div className="flex items-center space-x-2">
                    <Terminal className="w-4 h-4 text-brand-accent shrink-0" />
                    <span className="text-xs font-bold text-white">
                      {t("settings.qaApiTitle")}
                    </span>
                    {effectiveDevApiStatus?.enabled && (
                      <span className="text-[11px] font-mono px-2 py-0.5 rounded bg-brand-accent/15 text-brand-accent border border-brand-accent/40 font-semibold">
                        {t("settings.qaApiActive")}
                      </span>
                    )}
                  </div>
                  <p className="text-[11px] text-brand-muted">
                    {t("settings.qaApiDesc")}
                  </p>
                  {devApiError && <p className="text-[11px] text-red-400">{devApiError}</p>}
                </div>

                <button
                  type="button"
                  role="switch"
                  aria-checked={Boolean(effectiveDevApiStatus?.enabled)}
                  disabled={isTogglingDevApi}
                  onClick={handleDevApiToggle}
                  className={`relative inline-flex h-6 w-11 shrink-0 items-center rounded-full border transition-colors cursor-pointer disabled:opacity-50 ${
                    effectiveDevApiStatus?.enabled
                      ? "bg-brand-accent border-brand-accent"
                      : "bg-brand-black border-brand-border"
                  }`}
                >
                  <span
                    className={`inline-block h-4 w-4 transform rounded-full transition-transform ${
                      effectiveDevApiStatus?.enabled
                        ? "translate-x-6 bg-black"
                        : "translate-x-1 bg-brand-muted"
                    }`}
                  />
                </button>
              </div>
              )}
            </section>

            {/* Updates */}
            <section className="bg-brand-card p-5 rounded-xl border border-brand-border space-y-4">
              <div className="flex flex-col sm:flex-row sm:items-center justify-between gap-3">
                <div className="space-y-0.5">
                  <h3 className="text-sm font-bold text-white flex items-center space-x-2">
                    <RefreshCw className={`w-4 h-4 text-brand-accent shrink-0 ${isCheckingUpdate ? "animate-spin" : ""}`} />
                    <span>{t("settings.updatesTitle")}</span>
                  </h3>
                  <p className="text-[11px] text-brand-muted font-mono">
                    {t("settings.updatesCurrentVersion")} <span className="text-white font-semibold">{appVersion}</span>
                  </p>
                </div>
                {onCheckUpdatesManual && (
                  <button
                    type="button"
                    disabled={isCheckingUpdate}
                    onClick={onCheckUpdatesManual}
                    className="shrink-0 inline-flex items-center justify-center gap-2 px-4 py-2 rounded-lg bg-brand-input hover:bg-brand-border text-white border border-brand-border text-xs font-semibold transition-colors cursor-pointer disabled:opacity-50"
                  >
                    <RefreshCw className={`w-3.5 h-3.5 text-brand-accent shrink-0 ${isCheckingUpdate ? "animate-spin" : ""}`} />
                    <span>{isCheckingUpdate ? t("settings.updatesChecking") : t("settings.updatesCheckBtn")}</span>
                  </button>
                )}
              </div>

              {updateCheckStatus === "up_to_date" && (
                <div className="text-xs text-emerald-400 font-medium">
                  {t("settings.updatesUpToDate")}
                </div>
              )}
              {updateCheckStatus === "available" && availableUpdate && (
                <div className="flex flex-wrap items-center justify-between gap-2 rounded-lg bg-brand-accent/10 border border-brand-accent/40 px-3 py-2 text-xs">
                  <span className="text-brand-accent font-semibold">
                    {t("settings.updatesAvailable", { version: availableUpdate.latest_version })}
                  </span>
                  {onOpenUpdateModal && (
                    <button
                      type="button"
                      onClick={onOpenUpdateModal}
                      className="px-3 py-1 rounded-md bg-brand-accent hover:bg-brand-accent-hover text-black text-[11px] font-bold cursor-pointer"
                    >
                      {t("settings.updatesOpenBtn")}
                    </button>
                  )}
                </div>
              )}
              {updateCheckStatus === "error" && updateCheckError && (
                <div className="text-xs text-rose-400 break-words">
                  {t("settings.updatesErrorPrefix")} {updateCheckError}
                </div>
              )}

              <div className="space-y-2.5 pt-2 border-t border-brand-border/60">
                <div className="flex items-center justify-between gap-3">
                  <span className="text-xs text-brand-text">{t("settings.updatesCheckOnStartup")}</span>
                  <button
                    type="button"
                    role="switch"
                    aria-checked={updateCheckOnStartup}
                    onClick={() => onToggleUpdateCheckOnStartup?.(!updateCheckOnStartup)}
                    className={`relative inline-flex h-5 w-10 items-center rounded-full transition-colors cursor-pointer ${
                      updateCheckOnStartup ? "bg-brand-accent" : "bg-brand-input border border-brand-border"
                    }`}
                  >
                    <span
                      className={`inline-block h-3.5 w-3.5 transform rounded-full transition-transform ${
                        updateCheckOnStartup ? "translate-x-5 bg-black" : "translate-x-1 bg-brand-muted"
                      }`}
                    />
                  </button>
                </div>

                <div className="flex items-center justify-between gap-3">
                  <span className="text-xs text-brand-text">{t("settings.updatesIncludePrereleases")}</span>
                  <button
                    type="button"
                    role="switch"
                    aria-checked={updateIncludePrereleases}
                    onClick={() => onToggleUpdateIncludePrereleases?.(!updateIncludePrereleases)}
                    className={`relative inline-flex h-5 w-10 items-center rounded-full transition-colors cursor-pointer ${
                      updateIncludePrereleases ? "bg-brand-accent" : "bg-brand-input border border-brand-border"
                    }`}
                  >
                    <span
                      className={`inline-block h-3.5 w-3.5 transform rounded-full transition-transform ${
                        updateIncludePrereleases ? "translate-x-5 bg-black" : "translate-x-1 bg-brand-muted"
                      }`}
                    />
                  </button>
                </div>
              </div>
            </section>

            {/* About & Voluntary Support */}
            <section className="bg-brand-card p-5 rounded-xl border border-brand-border flex flex-col sm:flex-row sm:items-center justify-between gap-4">
              <div className="space-y-1">
                <h3 className="text-sm font-bold text-white flex items-center space-x-2">
                  <Heart className="w-4 h-4 text-brand-accent shrink-0" />
                  <span>{t("settings.aboutTitle")}</span>
                  <span className="text-[11px] font-mono text-brand-muted font-normal">
                    {appVersion}
                  </span>
                </h3>
                <p className="text-[11px] text-brand-muted max-w-xl">
                  {t("settings.aboutDesc")}
                </p>
              </div>
              {onOpenSupport && (
                <button
                  type="button"
                  onClick={onOpenSupport}
                  className="shrink-0 inline-flex items-center justify-center gap-2 px-4 py-2 rounded-lg bg-brand-input hover:bg-brand-border text-white hover:text-brand-accent border border-brand-border text-xs font-semibold transition-colors cursor-pointer"
                >
                  <Heart className="w-3.5 h-3.5 text-brand-accent shrink-0" />
                  <span>{t("settings.aboutSupportBtn")}</span>
                </button>
              )}
            </section>
          </div>
        )}

        {/* TAB 2: COMPONENTS & MODELS */}
        {activeTab === "components" && (
          <div className="space-y-5">
            {/* AMD Windows TDR Driver Timeout Guard (shown only on AMD GPUs) */}
            {tdrStatus?.is_amd && (
              <section
                className={`rounded-xl border p-4 flex flex-wrap items-center justify-between gap-3 ${
                  tdrStatus.needs_fix
                    ? "bg-brand-card border-amber-500/45"
                    : "bg-brand-card border-emerald-500/35"
                }`}
              >
                <div className="space-y-1 min-w-0 flex-1">
                  <div className="flex items-center gap-2 flex-wrap">
                    <ShieldCheck
                      className={`w-4 h-4 shrink-0 ${
                        tdrStatus.needs_fix ? "text-amber-400" : "text-emerald-400"
                      }`}
                    />
                    <h3 className="text-sm font-bold text-white">
                      {t("settings.tdrTitle")}
                    </h3>
                    <span
                      className={`text-[10px] font-bold px-2 py-0.5 rounded border ${
                        tdrStatus.needs_fix
                          ? "bg-amber-500/15 text-amber-400 border-amber-500/35"
                          : "bg-emerald-500/15 text-emerald-400 border-emerald-500/35"
                      }`}
                    >
                      {tdrStatus.needs_fix
                        ? t("settings.tdrNeedsFix", { sec: tdrStatus.tdr_delay_sec })
                        : t("settings.tdrOk", { sec: tdrStatus.tdr_delay_sec })}
                    </span>
                  </div>
                  <p className="text-xs text-brand-muted leading-relaxed">
                    {t("settings.tdrDesc", { sec: tdrStatus.recommended_sec })}
                  </p>
                  {tdrFeedback && (
                    <p className="text-xs text-brand-accent font-medium pt-0.5">{tdrFeedback}</p>
                  )}
                </div>
                {tdrStatus.needs_fix && (
                  <button
                    type="button"
                    disabled={isApplyingTdr}
                    onClick={handleApplyTdrFix}
                    className="px-3.5 py-2 rounded-lg bg-brand-accent hover:bg-brand-accent-hover text-black text-xs font-bold transition-colors flex items-center gap-1.5 cursor-pointer disabled:opacity-50 shrink-0"
                  >
                    {isApplyingTdr ? (
                      <Loader2 className="w-3.5 h-3.5 animate-spin" />
                    ) : (
                      <ShieldCheck className="w-3.5 h-3.5" />
                    )}
                    <span>{t("settings.tdrApplyBtn")}</span>
                  </button>
                )}
              </section>
            )}

            {/* Engine Updater Card */}
            <section className="bg-brand-card rounded-xl border border-brand-border overflow-hidden">
              <div className="p-4 border-b border-brand-border bg-brand-black/30 flex flex-wrap items-center justify-between gap-3">
                <div className="space-y-0.5">
                  <h3 className="text-sm font-bold text-white flex items-center space-x-2">
                    <ArrowUpCircle className="w-4 h-4 text-brand-accent" />
                    <span>{t("settings.enginesTitle")}</span>
                    <span
                      title={t("settings.enginesHelp")}
                      className="text-brand-muted hover:text-brand-accent cursor-help"
                    >
                      <HelpCircle className="w-3.5 h-3.5" />
                    </span>
                  </h3>
                  <p className="text-xs text-brand-muted">
                    {t("settings.enginesDesc")}
                  </p>
                </div>

                <button
                  type="button"
                  onClick={checkEngines}
                  disabled={isCheckingEngines || updatingEngine !== null}
                  className="px-3 py-1.5 bg-brand-input hover:bg-brand-border text-white text-xs font-semibold rounded-lg border border-brand-border transition-colors flex items-center space-x-1.5 cursor-pointer disabled:opacity-50"
                >
                  <RefreshCw className={`w-3.5 h-3.5 ${isCheckingEngines ? "animate-spin text-brand-accent" : ""}`} />
                  <span>{isCheckingEngines ? t("settings.checking") : t("settings.checkUpdates")}</span>
                </button>
              </div>

              {updatingEngine && engineProgress && (
                <div className="px-4 py-3 bg-brand-accent/10 border-b border-brand-accent/30 space-y-1.5">
                  <div className="flex items-center justify-between text-xs">
                    <span className="font-bold text-white flex items-center space-x-2 truncate">
                      <Loader2 className="w-3.5 h-3.5 animate-spin text-brand-accent shrink-0" />
                      <span className="truncate">{engineProgress.message}</span>
                    </span>
                    <span className="font-mono text-brand-accent font-bold shrink-0 ml-2">
                      {Math.round(engineProgress.progress)}%
                    </span>
                  </div>
                  <div className="w-full h-1.5 bg-black/50 rounded-full overflow-hidden">
                    <div
                      className="h-full bg-brand-accent transition-all duration-300"
                      style={{ width: `${Math.min(100, Math.round(engineProgress.progress))}%` }}
                    />
                  </div>
                </div>
              )}

              {engineNotice && (
                <div
                  className={`px-4 py-2.5 border-b text-xs flex items-center justify-between ${
                    engineNotice.type === "ok"
                      ? "bg-emerald-500/10 border-emerald-500/30 text-emerald-400"
                      : "bg-red-500/10 border-red-500/30 text-red-400"
                  }`}
                >
                  <span>{engineNotice.text}</span>
                  <button
                    type="button"
                    onClick={() => setEngineNotice(null)}
                    className="ml-2 opacity-80 hover:opacity-100 cursor-pointer"
                  >
                    <X className="w-3.5 h-3.5" />
                  </button>
                </div>
              )}

              <div className="p-4 grid grid-cols-1 md:grid-cols-2 gap-4">
                {/* ComfyUI */}
                <div className="bg-brand-black/40 border border-brand-border/80 rounded-xl p-4 space-y-3">
                  <div className="flex items-start justify-between gap-2">
                    <div>
                      <div className="flex items-center space-x-2">
                        <span className="text-sm font-bold text-white">ComfyUI Portable</span>
                        <span className="text-[10px] font-mono px-2 py-0.5 rounded bg-brand-input border border-brand-border text-brand-muted">
                          {enginesStatus?.comfyui.hardware_profile || t("settings.profileAuto")}
                        </span>
                      </div>
                      <div className="text-[11px] text-brand-muted mt-1 space-y-0.5">
                        <div>
                          {t("settings.installedLabel")}{" "}
                          <span className="font-mono text-white font-semibold">
                            {enginesStatus?.comfyui.installed
                              ? enginesStatus.comfyui.local_version || t("settings.installedVal")
                              : t("settings.notInstalledVal")}
                          </span>
                          {enginesStatus?.comfyui.latest_version && (
                            <>
                              {" · "}{t("settings.stableRelease")}{" "}
                              <span className="font-mono text-brand-accent font-semibold">
                                {enginesStatus.comfyui.latest_version}
                              </span>
                            </>
                          )}
                        </div>
                        {enginesStatus?.comfyui.pytorch_version && (
                          <div className="font-mono text-[10px] text-brand-muted/90">
                            PyTorch: {enginesStatus.comfyui.pytorch_version}
                          </div>
                        )}
                        {enginesStatus?.comfyui.check_error && (
                          <div className="text-[10px] text-amber-400">
                            {enginesStatus.comfyui.check_error}
                          </div>
                        )}
                      </div>
                    </div>

                    {enginesStatus?.comfyui.update_available ? (
                      <span className="text-[10px] font-bold px-2 py-0.5 rounded bg-brand-accent/20 text-brand-accent border border-brand-accent/40 shrink-0">
                        {t("settings.updateAvailable")}
                      </span>
                    ) : enginesStatus?.comfyui.installed ? (
                      <span className="text-[10px] font-bold px-2 py-0.5 rounded bg-emerald-500/15 text-emerald-400 border border-emerald-500/30 shrink-0">
                        {t("settings.upToDate")}
                      </span>
                    ) : null}
                  </div>

                  <label className="flex items-center space-x-2 text-[11px] text-brand-muted cursor-pointer">
                    <input
                      type="checkbox"
                      checked={updateComfyDeps}
                      onChange={(e) => setUpdateComfyDeps(e.target.checked)}
                      className="rounded border-brand-border bg-brand-input accent-brand-accent cursor-pointer"
                    />
                    <span>{t("settings.updateComfyDeps")}</span>
                    <span
                      title={t("settings.updateComfyDepsHelp")}
                      className="text-brand-muted hover:text-brand-accent"
                    >
                      <HelpCircle className="w-3 h-3" />
                    </span>
                  </label>

                  <div className="flex flex-wrap items-center gap-2 pt-1">
                    <button
                      type="button"
                      onClick={handleUpdateComfyui}
                      disabled={
                        isGenerationBusy ||
                        !enginesStatus?.comfyui.installed ||
                        !enginesStatus?.comfyui.update_available ||
                        updatingEngine !== null
                      }
                      title={
                        isGenerationBusy
                          ? t("settings.updateComfyBusy")
                          : enginesStatus?.comfyui.update_available
                          ? t("settings.updateComfyReady")
                          : t("settings.updateComfyLatest")
                      }
                      className={`px-3 py-1.5 rounded-lg text-xs font-bold transition-colors flex items-center space-x-1.5 disabled:opacity-40 disabled:cursor-not-allowed ${
                        enginesStatus?.comfyui.update_available
                          ? "bg-brand-accent hover:bg-brand-accent-hover text-black cursor-pointer"
                          : "bg-brand-input border border-brand-border text-brand-muted"
                      }`}
                    >
                      {updatingEngine === "comfyui" ? (
                        <Loader2 className="w-3.5 h-3.5 animate-spin" />
                      ) : (
                        <ArrowUpCircle className="w-3.5 h-3.5" />
                      )}
                      <span>{t("settings.updateComfyBtn")}</span>
                    </button>

                    {enginesStatus?.comfyui.backup_available && (
                      <button
                        type="button"
                        onClick={() => handleRollbackEngine("comfyui")}
                        disabled={isGenerationBusy || updatingEngine !== null}
                        title={
                          isGenerationBusy
                            ? t("settings.rollbackComfyBusy")
                            : t("settings.rollbackComfyTip", {
                                ts: enginesStatus.comfyui.backup_timestamp || t("settings.prevUpdate"),
                              })
                        }
                        className="px-2.5 py-1.5 rounded-lg text-xs font-semibold bg-brand-input hover:bg-brand-border text-white border border-brand-border transition-colors flex items-center space-x-1.5 cursor-pointer disabled:opacity-40 disabled:cursor-not-allowed"
                      >
                        <RotateCcw className="w-3.5 h-3.5 text-amber-400" />
                        <span>{t("settings.rollbackBtn")}</span>
                      </button>
                    )}
                  </div>
                </div>

                {/* llama.cpp */}
                <div className="bg-brand-black/40 border border-brand-border/80 rounded-xl p-4 space-y-3 flex flex-col justify-between">
                  <div className="flex items-start justify-between gap-2">
                    <div>
                      <div className="flex items-center space-x-2">
                        <span className="text-sm font-bold text-white">{t("settings.llamaTitle")}</span>
                        <span className="text-[10px] font-mono px-2 py-0.5 rounded bg-brand-input border border-brand-border text-brand-muted">
                          {enginesStatus?.llama_cpp.hardware_profile || t("settings.profileAuto")}
                        </span>
                      </div>
                      <div className="text-[11px] text-brand-muted mt-1 space-y-0.5">
                        <div>
                          {t("settings.installedLabel")}{" "}
                          <span className="font-mono text-white font-semibold">
                            {enginesStatus?.llama_cpp.installed
                              ? enginesStatus.llama_cpp.local_version || t("settings.installedVal")
                              : t("settings.notInstalledVal")}
                          </span>
                          {enginesStatus?.llama_cpp.latest_version && (
                            <>
                              {" · "}{t("settings.stableRelease")}{" "}
                              <span className="font-mono text-brand-accent font-semibold">
                                {enginesStatus.llama_cpp.latest_version}
                              </span>
                            </>
                          )}
                        </div>
                        <div className="text-[10px] text-brand-muted/80">
                          {t("settings.llamaAutoRollback")}
                        </div>
                        {enginesStatus?.llama_cpp.check_error && (
                          <div className="text-[10px] text-amber-400">
                            {enginesStatus.llama_cpp.check_error}
                          </div>
                        )}
                      </div>
                    </div>

                    {enginesStatus?.llama_cpp.update_available ? (
                      <span className="text-[10px] font-bold px-2 py-0.5 rounded bg-brand-accent/20 text-brand-accent border border-brand-accent/40 shrink-0">
                        {t("settings.updateAvailable")}
                      </span>
                    ) : enginesStatus?.llama_cpp.installed ? (
                      <span className="text-[10px] font-bold px-2 py-0.5 rounded bg-emerald-500/15 text-emerald-400 border border-emerald-500/30 shrink-0">
                        {t("settings.upToDate")}
                      </span>
                    ) : null}
                  </div>

                  <div className="flex flex-wrap items-center gap-2 pt-1">
                    <button
                      type="button"
                      onClick={handleUpdateLlama}
                      disabled={
                        isGenerationBusy ||
                        !enginesStatus?.llama_cpp.installed ||
                        !enginesStatus?.llama_cpp.update_available ||
                        updatingEngine !== null
                      }
                      title={
                        isGenerationBusy
                          ? t("settings.updateLlamaBusy")
                          : enginesStatus?.llama_cpp.update_available
                          ? t("settings.updateLlamaReady")
                          : t("settings.updateLlamaLatest")
                      }
                      className={`px-3 py-1.5 rounded-lg text-xs font-bold transition-colors flex items-center space-x-1.5 disabled:opacity-40 disabled:cursor-not-allowed ${
                        enginesStatus?.llama_cpp.update_available
                          ? "bg-brand-accent hover:bg-brand-accent-hover text-black cursor-pointer"
                          : "bg-brand-input border border-brand-border text-brand-muted"
                      }`}
                    >
                      {updatingEngine === "llama_cpp" ? (
                        <Loader2 className="w-3.5 h-3.5 animate-spin" />
                      ) : (
                        <ArrowUpCircle className="w-3.5 h-3.5" />
                      )}
                      <span>{t("settings.updateLlamaBtn")}</span>
                    </button>

                    {enginesStatus?.llama_cpp.backup_available && (
                      <button
                        type="button"
                        onClick={() => handleRollbackEngine("llama_cpp")}
                        disabled={isGenerationBusy || updatingEngine !== null}
                        title={
                          isGenerationBusy
                            ? t("settings.rollbackLlamaBusy")
                            : t("settings.rollbackLlamaTip", {
                                ts: enginesStatus.llama_cpp.backup_timestamp || t("settings.prevUpdate"),
                              })
                        }
                        className="px-2.5 py-1.5 rounded-lg text-xs font-semibold bg-brand-input hover:bg-brand-border text-white border border-brand-border transition-colors flex items-center space-x-1.5 cursor-pointer disabled:opacity-40 disabled:cursor-not-allowed"
                      >
                        <RotateCcw className="w-3.5 h-3.5 text-amber-400" />
                        <span>{t("settings.rollbackBtn")}</span>
                      </button>
                    )}
                  </div>
                </div>
              </div>
            </section>

            {/* Custom Nodes Updater (Pinned Verified Commits + On-Demand Update & Rollback) */}
            <section className="bg-brand-card rounded-xl border border-brand-border overflow-hidden">
              <div className="p-4 border-b border-brand-border bg-brand-black/30 flex flex-col sm:flex-row sm:items-center justify-between gap-3">
                <div className="space-y-0.5">
                  <h3 className="text-sm font-bold text-white flex items-center space-x-2">
                    <Sparkles className="w-4 h-4 text-brand-accent" />
                    <span>{t("settings.nodesTitle")}</span>
                  </h3>
                  <p className="text-[11px] text-brand-muted">
                    {t("settings.nodesDesc")}
                  </p>
                </div>
                <button
                  type="button"
                  onClick={handleCheckCustomNodes}
                  disabled={isCheckingNodes || updatingNodeId !== null}
                  className="px-3 py-1.5 rounded-lg text-xs font-semibold bg-brand-input hover:bg-brand-border text-white border border-brand-border transition-colors flex items-center space-x-1.5 cursor-pointer disabled:opacity-40 shrink-0"
                >
                  <RefreshCw className={`w-3.5 h-3.5 text-brand-accent ${isCheckingNodes ? "animate-spin" : ""}`} />
                  <span>{isCheckingNodes ? t("settings.nodesChecking") : t("settings.nodesCheckBtn")}</span>
                </button>
              </div>

              {engineProgress && engineProgress.engine.startsWith("node:") && updatingNodeId && (
                <div className="px-4 py-2.5 bg-brand-accent/10 border-b border-brand-accent/30 space-y-1.5">
                  <div className="flex items-center justify-between text-xs">
                    <span className="font-semibold text-white flex items-center gap-2">
                      <Loader2 className="w-3.5 h-3.5 animate-spin text-brand-accent" />
                      <span>{engineProgress.message}</span>
                    </span>
                    <span className="font-mono text-brand-accent font-bold">
                      {Math.round(engineProgress.progress)}%
                    </span>
                  </div>
                  <div className="w-full h-1.5 bg-black/40 rounded-full overflow-hidden">
                    <div
                      className="h-full bg-brand-accent transition-all duration-300"
                      style={{ width: `${Math.min(100, Math.max(4, Math.round(engineProgress.progress)))}%` }}
                    />
                  </div>
                </div>
              )}

              {nodeNotice && (
                <div
                  className={`px-4 py-2.5 border-b text-xs flex items-center justify-between ${
                    nodeNotice.type === "ok"
                      ? "bg-emerald-500/10 border-emerald-500/30 text-emerald-400"
                      : "bg-red-500/10 border-red-500/30 text-red-400"
                  }`}
                >
                  <span>{nodeNotice.text}</span>
                  <button
                    type="button"
                    onClick={() => setNodeNotice(null)}
                    className="ml-2 opacity-70 hover:opacity-100 cursor-pointer"
                  >
                    <X className="w-3.5 h-3.5" />
                  </button>
                </div>
              )}

              <div className="p-4">
                {!nodesCheckedOnce ? (
                  <div className="text-xs text-brand-muted flex items-center justify-between gap-3 py-1">
                    <span>
                      {t("settings.nodesEmptyPrompt")}
                    </span>
                  </div>
                ) : (
                  <div className="divide-y divide-brand-border/60">
                    {customNodesStatus
                      .filter((n) => n.installed)
                      .map((node) => {
                        const isBusyThis = updatingNodeId === node.id;
                        const anyBusy =
                          isGenerationBusy || updatingNodeId !== null || updatingEngine !== null;
                        return (
                          <div
                            key={node.id}
                            className="py-2.5 flex flex-col sm:flex-row sm:items-center justify-between gap-2 text-xs"
                          >
                            <div className="min-w-0 space-y-0.5">
                              <div className="flex items-center gap-2 flex-wrap">
                                <span className="font-bold text-white">{node.name}</span>
                                <span className="text-[10px] font-mono px-1.5 py-0.5 rounded bg-brand-input border border-brand-border text-brand-muted">
                                  {node.local_commit || node.pinned_commit}
                                </span>
                                {node.update_available && node.latest_commit ? (
                                  <span className="text-[10px] font-bold px-1.5 py-0.5 rounded bg-brand-accent/20 text-brand-accent border border-brand-accent/40">
                                    → {node.latest_commit}
                                    {node.latest_date ? ` (${node.latest_date})` : ""}
                                  </span>
                                ) : !node.check_error ? (
                                  <span className="text-[10px] font-semibold text-emerald-400">
                                    {t("settings.nodeUpToDate")}
                                  </span>
                                ) : (
                                  <span className="text-[10px] text-amber-400" title={node.check_error}>
                                    {t("settings.nodeCheckFailed")}
                                  </span>
                                )}
                              </div>
                              <div className="text-[10px] text-brand-muted/80 font-mono truncate">
                                {node.repo}
                              </div>
                            </div>

                            <div className="flex items-center gap-2 shrink-0">
                              <button
                                type="button"
                                disabled={anyBusy || !node.update_available}
                                onClick={() => handleUpdateCustomNode(node.id)}
                                title={
                                  isGenerationBusy
                                    ? t("settings.nodeUpdateBusy")
                                    : node.update_available
                                    ? t("settings.nodeUpdateTip")
                                    : t("settings.nodeLatestTip")
                                }
                                className={`px-2.5 py-1.5 rounded-lg text-[11px] font-bold transition-colors inline-flex items-center gap-1.5 disabled:opacity-40 disabled:cursor-not-allowed ${
                                  node.update_available
                                    ? "bg-brand-accent hover:bg-brand-accent-hover text-black cursor-pointer"
                                    : "bg-brand-input border border-brand-border text-brand-muted"
                                }`}
                              >
                                {isBusyThis ? (
                                  <Loader2 className="w-3 h-3 animate-spin" />
                                ) : (
                                  <ArrowUpCircle className="w-3 h-3" />
                                )}
                                <span>{t("settings.nodeUpdateBtn")}</span>
                              </button>

                              {node.backup_available && (
                                <button
                                  type="button"
                                  disabled={anyBusy}
                                  onClick={() => handleRollbackCustomNode(node.id)}
                                  title={
                                    isGenerationBusy
                                      ? t("settings.nodeRollbackBusy")
                                      : t("settings.nodeRollbackTip", {
                                          ts: node.backup_timestamp || t("settings.prevUpdate"),
                                        })
                                  }
                                  className="px-2.5 py-1.5 rounded-lg text-[11px] font-semibold bg-brand-input hover:bg-brand-border text-white border border-brand-border transition-colors inline-flex items-center gap-1.5 cursor-pointer disabled:opacity-40 disabled:cursor-not-allowed"
                                >
                                  <RotateCcw className="w-3 h-3 text-amber-400" />
                                  <span>{t("settings.rollbackBtn")}</span>
                                </button>
                              )}
                            </div>
                          </div>
                        );
                      })}
                    {customNodesStatus.filter((n) => n.installed).length === 0 && (
                      <div className="text-xs text-brand-muted py-2">
                        {t("settings.nodesNoneFound")}
                      </div>
                    )}
                  </div>
                )}
              </div>
            </section>

            <section className="bg-brand-card rounded-xl border border-brand-border overflow-hidden">
            <div className="p-4 border-b border-brand-border bg-brand-black/30 flex flex-col sm:flex-row sm:items-center justify-between gap-3">
              <div className="space-y-0.5">
                <h3 className="text-sm font-bold text-white flex items-center space-x-2">
                  <ShieldCheck className="w-4 h-4 text-brand-accent" />
                  <span>{t("settings.compTitle")}</span>
                </h3>
                <p className="text-xs text-brand-muted">
                  {lastChecked ? t("settings.compChecked", { time: lastChecked }) : t("settings.compChecking")} · {t("settings.compInstalled")}{" "}
                  <span className="text-emerald-400 font-semibold">{installedCount}</span>
                  {missingCount > 0 && (
                    <>
                      {" · "}{t("settings.compMissing")}{" "}
                      <span className="text-amber-400 font-semibold">{missingCount}</span>
                    </>
                  )}
                </p>
              </div>

              <div className="flex flex-wrap items-center gap-2">
                <div className="inline-flex rounded-lg bg-brand-input p-0.5 border border-brand-border text-[11px]">
                  {(
                    [
                      { id: "all", label: t("settings.filterAll", { count: components.length }) },
                      { id: "missing", label: t("settings.filterMissing", { count: missingCount }) },
                      { id: "optional", label: t("settings.filterOptional") },
                    ] as Array<{ id: ComponentFilter; label: string }>
                  ).map((f) => (
                    <button
                      key={f.id}
                      type="button"
                      onClick={() => setComponentFilter(f.id)}
                      className={`px-2.5 py-1 rounded-md font-semibold transition-colors cursor-pointer ${
                        componentFilter === f.id
                          ? "bg-brand-accent text-black"
                          : "text-brand-muted hover:text-white"
                      }`}
                    >
                      {f.label}
                    </button>
                  ))}
                </div>

                {missingCount > 0 && (
                  <button
                    disabled={isGenerationBusy}
                    onClick={onTriggerInstall}
                    title={
                      isGenerationBusy
                        ? t("settings.wizardBusyTitle")
                        : t("settings.wizardTip")
                    }
                    className="px-3 py-1.5 bg-brand-accent hover:bg-brand-accent-hover text-black font-bold text-xs rounded-lg transition-colors flex items-center space-x-1.5 cursor-pointer disabled:opacity-40 disabled:cursor-not-allowed"
                  >
                    <Download className="w-3.5 h-3.5" />
                    <span>{t("settings.wizardBtn")}</span>
                  </button>
                )}
              </div>
            </div>

            {/* Active single-component download banner */}
            {downloadingId && (
              <div className="px-4 py-3 bg-brand-accent/10 border-b border-brand-accent/30 flex items-center justify-between gap-4">
                <div className="flex-1 min-w-0 space-y-1">
                  <div className="flex items-center justify-between text-xs">
                    <span className="font-bold text-white flex items-center space-x-2 truncate">
                      <Loader2 className="w-3.5 h-3.5 animate-spin text-brand-accent shrink-0" />
                      <span className="truncate">
                        {downloadProgress?.current_file || t("settings.downloadingPrepare")}
                      </span>
                    </span>
                    <span className="font-mono text-brand-accent font-bold shrink-0 ml-2">
                      {downloadProgress ? `${Math.round(downloadProgress.total_progress)}%` : "..."}
                    </span>
                  </div>
                  <div className="w-full h-1.5 bg-black/50 rounded-full overflow-hidden">
                    <div
                      className="h-full bg-brand-accent transition-all duration-300"
                      style={{ width: `${Math.min(100, Math.round(downloadProgress?.total_progress || 0))}%` }}
                    />
                  </div>
                </div>
                <button
                  type="button"
                  onClick={handleCancelDownload}
                  className="p-1.5 rounded-lg bg-black/40 hover:bg-red-500/20 text-brand-muted hover:text-red-400 border border-brand-border cursor-pointer"
                  title={t("settings.cancelDownloadTitle")}
                >
                  <X className="w-3.5 h-3.5" />
                </button>
              </div>
            )}

            {downloadError && (
              <div className="px-4 py-2.5 bg-red-500/10 border-b border-red-500/30 text-xs text-red-400 flex items-center justify-between">
                <span>{t("settings.downloadErr", { error: downloadError })}</span>
                <button
                  type="button"
                  onClick={() => setDownloadError(null)}
                  className="text-red-300 hover:text-white ml-2"
                >
                  <X className="w-3.5 h-3.5" />
                </button>
              </div>
            )}

            <div className="overflow-x-auto">
              <table className="w-full text-left text-xs border-collapse">
                <thead>
                  <tr className="border-b border-brand-border bg-brand-black/20 text-brand-muted font-bold">
                    <th className="py-2.5 px-4">{t("settings.colComponent")}</th>
                    <th className="py-2.5 px-3">{t("settings.colCategory")}</th>
                    <th className="py-2.5 px-3">{t("settings.colSize")}</th>
                    <th className="py-2.5 px-4 text-right">{t("settings.colStatus")}</th>
                  </tr>
                </thead>
                <tbody className="divide-y divide-brand-border/60">
                  {filteredComponents.length === 0 ? (
                    <tr>
                      <td colSpan={4} className="py-8 text-center text-brand-muted">
                        {t("settings.filterEmpty")}
                      </td>
                    </tr>
                  ) : (
                    filteredComponents.map((item) => {
                      const catCls = CATEGORY_CLS[item.category] || "bg-brand-input text-brand-muted border-brand-border";
                      const isDownloadingThis = downloadingId === item.id;
                      return (
                        <tr key={item.id} className="hover:bg-brand-input/30 transition-colors">
                          <td className="py-2.5 px-4 font-semibold text-white">
                            <div className="flex items-center space-x-2">
                              <span>{item.name}</span>
                              {OPTIONAL_COMPONENT_IDS.has(item.id) && (
                                <span className="text-[10px] px-1.5 py-0.5 rounded bg-brand-input text-brand-muted border border-brand-border">
                                  {t("settings.optionalBadge")}
                                </span>
                              )}
                            </div>
                            {item.id === "flux2_klein_consistency_v2" && (
                              <p className="text-[11px] font-normal text-brand-muted mt-0.5 leading-snug">
                                {t("settings.compDescFlux2ConsistencyV2")}
                              </p>
                            )}
                          </td>
                          <td className="py-2.5 px-3">
                            <span
                              className={`px-1.5 py-0.5 rounded text-[10px] font-bold border ${catCls}`}
                            >
                              {categoryLabel(item.category)}
                            </span>
                          </td>
                          <td className="py-2.5 px-3 font-mono text-brand-muted whitespace-nowrap">
                            {item.size_display || "—"}
                          </td>
                          <td className="py-2.5 px-4 text-right">
                            <div className="inline-flex items-center space-x-2">
                              <button
                                type="button"
                                onClick={() => handleOpenPathInExplorer(item.path)}
                                title={t("settings.openPathTip", { path: item.path })}
                                className="p-1.5 rounded bg-brand-input/60 hover:bg-brand-input text-brand-muted hover:text-white border border-brand-border/60 transition-colors cursor-pointer"
                              >
                                <FolderOpen className="w-3.5 h-3.5" />
                              </button>

                              {item.installed ? (
                                <span className="inline-flex items-center space-x-1 text-emerald-400 font-semibold min-w-[95px] justify-end">
                                  <CheckCircle2 className="w-3.5 h-3.5" />
                                  <span>{t("settings.readyBadge")}</span>
                                </span>
                              ) : (
                                <button
                                  type="button"
                                  disabled={Boolean(downloadingId) || isGenerationBusy}
                                  onClick={() => handleDownloadComponent(item.id)}
                                  title={
                                    isGenerationBusy
                                      ? t("settings.downloadBusyTitle")
                                      : undefined
                                  }
                                  className="px-3 py-1.5 bg-brand-accent hover:bg-brand-accent-hover disabled:opacity-40 disabled:cursor-not-allowed text-black font-bold text-[11px] rounded-md transition-colors inline-flex items-center space-x-1.5 cursor-pointer"
                                >
                                  {isDownloadingThis ? (
                                    <Loader2 className="w-3 h-3 animate-spin" />
                                  ) : (
                                    <Download className="w-3 h-3" />
                                  )}
                                  <span>{isDownloadingThis ? t("settings.downloadingBtn") : t("settings.downloadBtn")}</span>
                                </button>
                              )}
                            </div>
                          </td>
                        </tr>
                      );
                    })
                  )}
                </tbody>
              </table>
            </div>
            </section>

          </div>
        )}

        {/* TAB 3: AI ASSISTANT RULES */}
        {activeTab === "skills" && (
          <div className="space-y-5">
            <section className="bg-brand-card p-5 rounded-xl border border-brand-border space-y-5">
              {/* Header */}
              <div className="flex flex-col sm:flex-row sm:items-center justify-between gap-3 border-b border-brand-border pb-4">
                <div className="space-y-1">
                  <h3 className="text-sm font-bold text-white flex items-center space-x-2">
                    <Sparkles className="w-4 h-4 text-brand-accent" />
                    <span>{t("settings.skillsTitle")}</span>
                  </h3>
                  <p className="text-xs text-brand-muted">
                    {t("settings.skillsDesc")}
                  </p>
                </div>
                <div className="flex flex-wrap items-center gap-2 shrink-0">
                  <button
                    type="button"
                    onClick={() => openCreateSkillModal(null)}
                    className="px-3.5 py-2 bg-brand-accent hover:bg-brand-accent-hover text-black font-bold text-xs rounded-lg transition-colors flex items-center space-x-1.5 cursor-pointer"
                  >
                    <Plus className="w-3.5 h-3.5 stroke-[2.5]" />
                    <span>{t("settings.createRuleBtn")}</span>
                  </button>
                  <button
                    type="button"
                    onClick={handleImportSkill}
                    title={t("settings.importTitle")}
                    className="px-3 py-2 bg-brand-input hover:bg-brand-border text-white font-semibold text-xs rounded-lg border border-brand-border transition-colors flex items-center space-x-1.5 cursor-pointer"
                  >
                    <Upload className="w-3.5 h-3.5 text-brand-muted" />
                    <span>{t("settings.importBtn")}</span>
                  </button>
                  <button
                    type="button"
                    onClick={() => handleOpenPathInExplorer(`${workspacePath}\\skills`)}
                    className="p-2 bg-brand-input hover:bg-brand-border text-brand-muted hover:text-white rounded-lg border border-brand-border transition-colors cursor-pointer"
                    title={t("settings.openSkillsFolderTitle")}
                  >
                    <FolderOpen className="w-3.5 h-3.5" />
                  </button>
                </div>
              </div>

              {skillStatusMsg && (
                <div className="text-xs text-emerald-400 bg-emerald-500/10 border border-emerald-500/30 rounded-lg px-3 py-2">
                  {skillStatusMsg}
                </div>
              )}

              {/* Section 1: User Rules + Quick Templates */}
              <div className="space-y-2.5">
                <div className="flex items-center justify-between gap-2">
                  <div className="text-[11px] font-bold uppercase tracking-wider text-brand-muted">
                    {t("settings.myRulesTitle", { count: customSkills.length })}
                  </div>
                  <div className="text-[11px] text-brand-muted hidden sm:block">
                    <span className="text-white font-semibold">{t("settings.rulesLegendAlways")}</span> — {t("settings.rulesLegendAlwaysDesc")} ·{" "}
                    <span className="text-white font-semibold">{t("settings.rulesLegendAuto")}</span> — {t("settings.rulesLegendAutoDesc")} ·{" "}
                    <span className="text-white font-semibold">{t("settings.rulesLegendOff")}</span> — {t("settings.rulesLegendOffDesc")}
                  </div>
                </div>

                {customSkills.length > 0 && (
                  <div className="space-y-2">{customSkills.map(renderSkillRow)}</div>
                )}

                {/* Quick Templates */}
                <div className={customSkills.length > 0 ? "pt-2" : ""}>
                  <div className="text-[11px] text-brand-muted mb-2">
                    {customSkills.length === 0
                      ? t("settings.noCustomRules")
                      : t("settings.quickTemplatesHint")}
                  </div>
                  <div className="grid grid-cols-1 md:grid-cols-3 gap-2.5">
                    {quickSkillTemplates.map((tpl) => (
                      <button
                        key={tpl.id}
                        type="button"
                        onClick={() => openCreateSkillModal(tpl.draft)}
                        className="text-left bg-brand-black/40 hover:bg-brand-input/70 border border-brand-border/70 hover:border-brand-accent/60 rounded-lg p-3 transition-all cursor-pointer group space-y-1.5"
                      >
                        <div className="flex items-center justify-between gap-2">
                          <span className="inline-flex items-center space-x-1.5 text-xs font-bold text-white group-hover:text-brand-accent transition-colors">
                            {tpl.icon === "film" && (
                              <Film className="w-3.5 h-3.5 text-brand-accent shrink-0" />
                            )}
                            {tpl.icon === "user" && (
                              <User className="w-3.5 h-3.5 text-brand-accent shrink-0" />
                            )}
                            {tpl.icon === "ban" && (
                              <Ban className="w-3.5 h-3.5 text-brand-accent shrink-0" />
                            )}
                            <span className="truncate">{tpl.draft.name}</span>
                          </span>
                          <span className="text-[10px] font-semibold px-1.5 py-0.5 rounded bg-brand-input text-brand-muted border border-brand-border shrink-0">
                            {tpl.badge}
                          </span>
                        </div>
                        <p className="text-[11px] text-brand-muted line-clamp-2 leading-relaxed">
                          {tpl.draft.description}
                        </p>
                      </button>
                    ))}
                  </div>
                </div>
              </div>

              {/* Section 2: Built-in Add-ons */}
              <div className="space-y-2.5 pt-2 border-t border-brand-border/60">
                <div className="text-[11px] font-bold uppercase tracking-wider text-brand-muted">
                  {t("settings.builtinAddonsTitle", { count: builtinAddonSkills.length })}
                </div>
                <div className="space-y-2">{builtinAddonSkills.map(renderSkillRow)}</div>
              </div>

              {/* Section 3: Read-only System Tab Rules */}
              <div className="pt-2 border-t border-brand-border/60">
                <button
                  type="button"
                  onClick={() => setShowBuiltinTabSkills((prev) => !prev)}
                  className="flex items-center space-x-2 text-xs font-semibold text-brand-muted hover:text-white transition-colors cursor-pointer"
                >
                  {showBuiltinTabSkills ? (
                    <ChevronDown className="w-4 h-4 text-brand-accent" />
                  ) : (
                    <ChevronRight className="w-4 h-4 text-brand-muted" />
                  )}
                  <span>
                    {t("settings.systemTabRulesTitle", { count: builtinTabSkills.length })}
                  </span>
                </button>

                {showBuiltinTabSkills && (
                  <div className="mt-3 space-y-2">
                    <p className="text-[11px] text-brand-muted pb-1">
                      {t("settings.systemTabRulesDesc")}
                    </p>
                    {builtinTabSkills.map(renderBuiltinTabSkillRow)}
                  </div>
                )}
              </div>
            </section>

          </div>
        )}
        </div>
      </div>

      {/* 1-Click AI Diagnostic Modal */}
      <DiagnosticModal
        isOpen={isDiagnosticOpen}
        onClose={() => setIsDiagnosticOpen(false)}
        workspacePath={workspacePath}
      />

      {/* Rule Creator / Editor / Viewer Modal */}
      <SkillEditorModal
        isOpen={skillModalOpen}
        onClose={() => setSkillModalOpen(false)}
        readOnly={skillModalReadOnly}
        initialDraft={skillModalDraft}
        isBuiltinTabRule={skillModalIsTabRule}
        onSave={handleSaveCustomSkill}
      />
    </div>
  );
};
