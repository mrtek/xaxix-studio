import React, { useState, useEffect, useRef } from "react";
import { WatermarkConfig } from "../types/watermark";
import { WatermarkTogglePill } from "./generation/WatermarkTogglePill";
import {
  Sparkles,
  Play,
  Send,
  X,
  Grid2x2,
  Dices,
  Lock,
  Layers,
  Loader2,
  Languages,
  Film,
  Volume2,
  MicOff,
  Zap,
  AlertCircle,
  AlertTriangle,
  Eye,
  Users,
  Sliders,
  Eraser,
  ChevronDown,
  ChevronUp,
  ChevronRight,
  HelpCircle,
  Target,
  ImagePlus,
  FolderOpen,
  Image as ImageIcon,
  Plus,
  Video,
  MessageSquare,
  Music,
  AudioLines,
  Shirt,
  Scissors,
  Check,
  Download,
  Clock,
  Compass,
  LayoutGrid,
  ListPlus,
} from "lucide-react";
import { useSlotCutoutPreviews } from "../hooks/useSlotCutoutPreviews";
import { readImageFileAsDataUrl } from "../utils/imageFile";
import { formatLoraDescription, formatLoraDisplayName } from "../utils/loraPreview";
import { LoraPickerModal } from "./LoraPickerModal";
import { EditSmartPresetBar, type AppliedSmartPresetInfo } from "./generation/EditSmartPresetBar";
import { AdonisRestorePanel } from "./generation/AdonisRestorePanel";
import { PresetCatalogPicker } from "./generation/PresetCatalogPicker";
import { PresetOptionsPanel } from "./generation/PresetOptionsPanel";
import {
  DEFAULT_SMART_PRESET_OPTIONS,
  PRESET_CATALOG_META,
  type ActivePresetKind,
  type AdonisRestoreSettings,
  type PixelArtCleanSettings,
  type SmartPresetOptionsState,
} from "../types/generation";
import type { EditSmartPresetSummary, EditTextMode } from "../utils/tauri";
import { LoraRegistryItem } from "../types/lora";
import {
  LAYOUT_STORAGE_KEYS,
  readStoredSize,
  startDragResize,
  writeStoredSize,
} from "../utils/layoutStorage";
import {
  convertFileSrc,
  estimateVramBudget,
  getLorasRegistry,
  listCharacters,
  isTauri,
  pickImageFile,
  translateEnToRu,
  type VramBudgetEstimate,
} from "../utils/tauri";
import type { AiAgentProgressPayload } from "../utils/tauri";
import { useI18n } from "../i18n";
import {
  getImageAspectResolutions,
  AspectRatio,
  CharacterCard,
  ImageBaseModel,
  ImageTab,
  LoRAMode,
  LoraItem,
  MainSection,
  PromptState,
  VideoAspectRatio,
  VideoUpscaleMode,
  estimateVideoMemoryUsage,
  getAvailableVideoResolutions,
  isVideoResolutionAboveVram,
  getDefaultResolutionForAspect,
  getDefaultVideoResolutionForAspect,
  getMaxVideoDurationForVram,
  resolveHiresOutputDimensions,
  resolveImageDimensions,
  resolveVideoDimensions,
  resolveVideoFullHdDimensions,
  snapMinimaxDuration,
} from "../types/prompt";
import {
  CharacterSheetBackground,
  CharacterSheetGender,
  ClothingMode,
  EditPresetId,
  LayoutPreset,
  OutpaintPad,
  RefSlotProcessMode,
  StylePreset,
} from "../types/generation";

type LoraFamily = "klein" | "moss" | "qwen21" | "ideogram46" | "video";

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
    if (bm.includes("ideogram")) return "ideogram46";
    return "klein";
  }
  const fn = filename.toLowerCase();
  if (fn.includes("moss")) return "moss";
  if (fn.includes("qwen")) return "qwen21";
  if (fn.includes("ideogram")) return "ideogram46";
  return "klein";
}

interface PromptSectionProps {
  workspacePath?: string;
  promptState: PromptState;
  onPromptStateChange: (updater: (prev: PromptState) => PromptState) => void;
  onSendDirect: () => void;
  onEnhancePrompt: (mode?: PromptState["enhanceTemperatureMode"]) => void;
  onGenerate: () => void;
  section?: MainSection;
  imageTab?: ImageTab;
  videoTab?: import("../types/prompt").VideoTab;
  currentResultPath?: string | null;
  registryLoras?: LoraRegistryItem[];
  gpuVramGb?: number;
  onOpenConsole?: () => void;
  attachedImagesCount?: number;
  editDenoise?: number;
  onEditDenoiseChange?: (val: number) => void;
  hasEditBaseImage?: boolean;
  hasPresetBaseImage?: boolean;
  presetSourceDims?: { width: number; height: number } | null;
  activePresetKind?: ActivePresetKind;
  onActivePresetKindChange?: (kind: ActivePresetKind) => void;
  isAdonisInstalled?: boolean;
  isInstallingAdonis?: boolean;
  adonisInstallProgress?: { message: string; percent: number } | null;
  onInstallAdonis?: () => void;
  adonisSettings?: AdonisRestoreSettings;
  onAdonisSettingsChange?: (next: AdonisRestoreSettings) => void;
  hasEditMask?: boolean;
  onClearEditMask?: () => void;
  editSourceDims?: { width: number; height: number } | null;
  editPreset?: EditPresetId;
  onEditPresetChange?: (preset: EditPresetId) => void;
  editRefImages?: string[];
  onEditRefImagesChange?: (imgs: string[]) => void;
  editRefModes?: RefSlotProcessMode[];
  onEditRefModesChange?: (modes: RefSlotProcessMode[]) => void;
  onOpenEditRefGallery?: (slotIdx: number) => void;
  isHumanParserInstalled?: boolean;
  isParsingBusy?: boolean;
  onEditRefCutoutBusyChange?: (busy: boolean) => void;
  onRequestDownloadHumanParser?: () => void;
  editExpandMode?: boolean;
  onEditExpandModeChange?: (val: boolean) => void;
  editOutpaintPad?: OutpaintPad | null;
  onEditOutpaintPadChange?: (pad: OutpaintPad | null) => void;
  hasCharSheetRef?: boolean;
  csLayout?: LayoutPreset;
  csClothingMode?: ClothingMode;
  onCsClothingModeChange?: (mode: ClothingMode) => void;
  csGender?: CharacterSheetGender;
  onCsGenderChange?: (g: CharacterSheetGender) => void;
  csStyle?: StylePreset;
  onCsStyleChange?: (style: StylePreset) => void;
  csBackground?: CharacterSheetBackground;
  onCsBackgroundChange?: (bg: CharacterSheetBackground) => void;
  csExpressionsMode?: boolean;
  onCsExpressionsModeChange?: (val: boolean) => void;
  csSoftenBodyFaces?: boolean;
  onCsSoftenBodyFacesChange?: (val: boolean) => void;
  comfyStatus?: string;
  isMossInstalled?: boolean;
  onOpenMossDownload?: () => void;
  isQwen21Installed?: boolean;
  onOpenQwen21Download?: () => void;
  isIdeogram46Installed?: boolean;
  onOpenIdeogram46Download?: () => void;
  onOpenComparisonGrid?: () => void;
  onEnqueueCurrentJob?: () => void;
  onOpenIdeogramTextLayout?: () => void;
  isSeedvr2Installed?: boolean;
  seedvr2UnetName?: string;
  onOpenSeedvr2Download?: () => void;
  supportsRtxVsr?: boolean;
  isRtxVsrInstalled?: boolean;
  isSingularityV2Installed?: boolean;
  isPiH3Installed?: boolean;
  onOpenPiH3Download?: () => void;
  editSmartPresets?: EditSmartPresetSummary[];
  isApplyingSmartPreset?: boolean;
  appliedSmartPreset?: AppliedSmartPresetInfo | null;
  canUndoSmartPreset?: boolean;
  smartPresetError?: string | null;
  onApplyEditSmartPreset?: (presetId: string) => void;
  onUndoEditSmartPreset?: () => void;
  editTextMode?: EditTextMode;
  onEditTextModeChange?: (mode: EditTextMode) => void;
  onDismissSmartPresetError?: () => void;
  onOpenLoraCatalog?: () => void;
  isVideoVaeInt8Installed?: boolean;
  videoVaeInt8Enabled?: boolean;
  onToggleVideoVaeInt8?: (enabled: boolean) => Promise<void> | void;
  supportsSageAttention?: boolean;
  isSageAttentionInstalled?: boolean;
  sageAttentionEnabled?: boolean;
  onToggleSageAttention?: (enabled: boolean) => Promise<void> | void;
  is10ErosInstalled?: boolean;
  isV3VideoTier?: boolean;
  onOpenVideoModelDownload?: (model: "singularity_v2" | "10eros_turbo") => void;
  onOpenRtxVsrDownload?: () => void;
  extractSourceImage?: string | null;
  isExtractingPrompt?: boolean;
  extractPromptError?: string | null;
  onSelectExtractImageDisk?: (file: File) => void;
  onSelectExtractImagePath?: (filePath: string) => void;
  onOpenExtractImageGallery?: () => void;
  onClearExtractImage?: () => void;
  onExtractPromptFromImage?: () => void;
  onOpenVideoToPrompt?: () => void;
  onOpenCivitaiExplorer?: () => void;
  civitaiApplySeq?: number;
  isWhisperInstalled?: boolean;
  charactersVersion?: number;
  onOpenCharacterManager?: () => void;
  onPickCharacter?: (card: CharacterCard) => void;
  hasVideoFirstFrame?: boolean;
  hasVideoLastFrame?: boolean;
  isGlobalBusy?: boolean;
  aiAgentProgress?: AiAgentProgressPayload | null;
  watermarkConfig?: WatermarkConfig;
  onToggleWatermark?: (next: boolean) => void;
  onOpenWatermarkSettings?: () => void;
  smartPresetOptions?: SmartPresetOptionsState;
  onSmartPresetOptionsChange?: (patch: Partial<SmartPresetOptionsState>) => void;
  pixelArtSettings?: PixelArtCleanSettings;
  onPixelArtSettingsChange?: (patch: Partial<PixelArtCleanSettings>) => void;
  onRequestInstallHumanParser?: () => void;
  isInstallingHumanParser?: boolean;
}

export const PromptSection: React.FC<PromptSectionProps> = ({
  workspacePath = "G:\\XAXiX_Workspace",
  promptState,
  onPromptStateChange,
  onSendDirect,
  onEnhancePrompt,
  onGenerate,
  section = "images",
  imageTab = "txt2img",
  videoTab = "txt2vid",
  currentResultPath: _currentResultPath = null,
  registryLoras: propRegistryLoras,
  gpuVramGb,
  onOpenConsole,
  attachedImagesCount = 0,
  editDenoise = 0.7,
  onEditDenoiseChange,
  hasEditBaseImage = false,
  hasPresetBaseImage = false,
  presetSourceDims = null,
  activePresetKind = "art2real",
  onActivePresetKindChange,
  isAdonisInstalled = false,
  isInstallingAdonis = false,
  adonisInstallProgress = null,
  onInstallAdonis,
  adonisSettings = { mode: "natural", targetSize: 1536, preserveColors: true },
  onAdonisSettingsChange,
  editPreset = "general",
  onEditPresetChange,
  editRefImages = [],
  onEditRefImagesChange,
  editRefModes = [],
  onEditRefModesChange,
  onOpenEditRefGallery,
  isHumanParserInstalled = false,
  isParsingBusy = false,
  onEditRefCutoutBusyChange,
  onRequestDownloadHumanParser,
  editExpandMode = false,
  onEditExpandModeChange,
  hasCharSheetRef = false,
  csLayout = "basic_4",
  csClothingMode = "clothed",
  onCsClothingModeChange,
  csGender = "auto",
  onCsGenderChange,
  csStyle = "reference",
  onCsStyleChange,
  csBackground = "white",
  onCsBackgroundChange,
  csExpressionsMode = false,
  onCsExpressionsModeChange,
  csSoftenBodyFaces = false,
  onCsSoftenBodyFacesChange,
  comfyStatus = "running",
  isMossInstalled = false,
  onOpenMossDownload,
  isQwen21Installed = false,
  onOpenQwen21Download,
  isIdeogram46Installed = false,
  onOpenIdeogram46Download,
  onOpenComparisonGrid,
  onEnqueueCurrentJob,
  onOpenIdeogramTextLayout,
  isSeedvr2Installed = false,
  seedvr2UnetName,
  onOpenSeedvr2Download,
  supportsRtxVsr = false,
  isRtxVsrInstalled = false,
  isSingularityV2Installed = false,
  isPiH3Installed = false,
  onOpenPiH3Download,
  editSmartPresets = [],
  isApplyingSmartPreset = false,
  appliedSmartPreset = null,
  canUndoSmartPreset = false,
  smartPresetError = null,
  onApplyEditSmartPreset,
  onUndoEditSmartPreset,
  editTextMode = "preserve",
  onEditTextModeChange,
  onDismissSmartPresetError,
  onOpenLoraCatalog,
  isVideoVaeInt8Installed = false,
  videoVaeInt8Enabled = false,
  onToggleVideoVaeInt8,
  supportsSageAttention = false,
  isSageAttentionInstalled = false,
  sageAttentionEnabled = true,
  onToggleSageAttention,
  is10ErosInstalled = false,
  isV3VideoTier = false,
  onOpenVideoModelDownload,
  onOpenRtxVsrDownload,
  watermarkConfig,
  onToggleWatermark,
  onOpenWatermarkSettings,
  extractSourceImage = null,
  isExtractingPrompt = false,
  extractPromptError = null,
  onSelectExtractImageDisk,
  onSelectExtractImagePath,
  onOpenExtractImageGallery,
  onClearExtractImage,
  onExtractPromptFromImage,
  onOpenVideoToPrompt,
  onOpenCivitaiExplorer,
  civitaiApplySeq = 0,
  isWhisperInstalled = false,
  charactersVersion = 0,
  onOpenCharacterManager,
  onPickCharacter,
  hasVideoFirstFrame = false,
  hasVideoLastFrame = false,
  isGlobalBusy = false,
  aiAgentProgress = null,
  smartPresetOptions = DEFAULT_SMART_PRESET_OPTIONS,
  onSmartPresetOptionsChange,
  pixelArtSettings = { preset: "128", export1to1: false },
  onPixelArtSettingsChange,
  onRequestInstallHumanParser,
  isInstallingHumanParser = false,
}) => {
  const { t, isRu } = useI18n();
  const isImagesSection = section === "images";
  const isVideosSection = section === "videos";
  const isTxt2ImgMode = isImagesSection && imageTab === "txt2img";
  const isEditMode = isImagesSection && imageTab === "edit";
  const ideogramEditSubMode: "normal" | "edit_box" | "text_edit" | "outpaint" =
    isEditMode && (promptState.imageBaseModel || "base") === "ideogram46"
      ? promptState.ideogramOutpaintEnabled
        ? "outpaint"
        : promptState.ideogramEditBoxesEnabled
        ? "edit_box"
        : promptState.ideogramEditTextBoxesEnabled
        ? "text_edit"
        : "normal"
      : "normal";
  const isAnyOutpaintMode =
    isEditMode &&
    ((promptState.imageBaseModel || "base") === "ideogram46"
      ? ideogramEditSubMode === "outpaint"
      : Boolean(editExpandMode));
  const isCharSheetMode = isImagesSection && imageTab === "charsheet";
  const isPresetsMode = isImagesSection && imageTab === "presets";
  const isAdonisPresetMode = isPresetsMode && activePresetKind === "adonis_restore";
  const isPixelArtPresetMode = isPresetsMode && activePresetKind === "pixel_art_clean";
  const isUtilityPresetMode = isAdonisPresetMode || isPixelArtPresetMode;
  const activePresetMeta =
    PRESET_CATALOG_META[activePresetKind] || PRESET_CATALOG_META.art2real;
  const isRef2ImgMode = isImagesSection && imageTab === "ref2img";
  const isVideoI2V = isVideosSection && videoTab === "img2vid";
  const isVideoFL2VA = isVideosSection && videoTab === "flf2vid";
  const missingRequiredVideoFrames =
    (isVideoI2V && !hasVideoFirstFrame) ||
    (isVideoFL2VA && (!hasVideoFirstFrame || !hasVideoLastFrame));
  const activeCharSheetModel: ImageBaseModel =
    promptState.imageBaseModel === "qwen_21"
      ? "qwen_21"
      : promptState.imageBaseModel === "ideogram46"
      ? "ideogram46"
      : "base";

  const [showExtractSourceMenu, setShowExtractSourceMenu] = useState(false);
  const [extractPreviewPos, setExtractPreviewPos] = useState<{ top: number; left: number } | null>(null);
  const extractSourceMenuRef = useRef<HTMLDivElement>(null);
  const extractFileInputRef = useRef<HTMLInputElement>(null);

  useEffect(() => {
    if (!showExtractSourceMenu) return;
    const onMouseDown = (ev: MouseEvent) => {
      if (
        extractSourceMenuRef.current &&
        !extractSourceMenuRef.current.contains(ev.target as Node)
      ) {
        setShowExtractSourceMenu(false);
      }
    };
    const onKeyDown = (ev: KeyboardEvent) => {
      if (ev.key === "Escape") setShowExtractSourceMenu(false);
    };
    window.addEventListener("mousedown", onMouseDown);
    window.addEventListener("keydown", onKeyDown);
    return () => {
      window.removeEventListener("mousedown", onMouseDown);
      window.removeEventListener("keydown", onKeyDown);
    };
  }, [showExtractSourceMenu]);
  const prevIdeogramTurboActiveRef = useRef(false);
  useEffect(() => {
    const isIdeogram = section === "images" && (promptState.imageBaseModel || "base") === "ideogram46";
    const turboActive =
      isIdeogram &&
      (promptState.loras || []).some((l) =>
        (l.filename || "").toLowerCase().includes("ideogram46_3steps_edmd_ladd_rank_64_lora_comfyui")
      );
    const wasActive = prevIdeogramTurboActiveRef.current;
    prevIdeogramTurboActiveRef.current = turboActive;
    if (turboActive && !wasActive) {
      onPromptStateChange((prev) => ({ ...prev, steps: 3 }));
    } else if (!turboActive && wasActive) {
      onPromptStateChange((prev) => (prev.steps === 3 ? { ...prev, steps: 12 } : prev));
    }
  }, [section, promptState.imageBaseModel, promptState.loras, onPromptStateChange]);

  const activeIdeogramDetailLora =
    section === "images" &&
    (promptState.imageBaseModel || "base") === "ideogram46" &&
    (promptState.loras || []).some((l) => {
      const fn = (l.filename || "").toLowerCase();
      return fn.includes("id4.6_up_lora") || fn.includes("id46dev_nb3_000001400");
    });

  const isComfyReady = comfyStatus === "running";

  const editPresetChips: {
    id: EditPresetId;
    label: string;
    placeholder: string;
    tooltip: string;
  }[] = [
    {
      id: "general",
      label: t("prompt.section.editChipEditLabel"),
      placeholder: t("prompt.section.editChipEditPlaceholder"),
      tooltip: t("prompt.section.editChipEditTooltip"),
    },
    {
      id: "remove_object",
      label: t("prompt.section.editChipRemoveLabel"),
      placeholder: t("prompt.section.editChipRemovePlaceholder"),
      tooltip: t("prompt.section.editChipRemoveTooltip"),
    },
    {
      id: "add_object",
      label: t("prompt.section.editChipInsertLabel"),
      placeholder: t("prompt.section.editChipInsertPlaceholder"),
      tooltip: t("prompt.section.editChipInsertTooltip"),
    },
    {
      id: "faceswap",
      label: t("prompt.section.editChipFaceLabel"),
      placeholder: t("prompt.section.editChipFacePlaceholder"),
      tooltip: t("prompt.section.editChipFaceTooltip"),
    },
    {
      id: "change_bg",
      label: t("prompt.section.editChipBgLabel"),
      placeholder: t("prompt.section.editChipBgPlaceholder"),
      tooltip: t("prompt.section.editChipBgTooltip"),
    },
    {
      id: "outpaint",
      label: t("prompt.section.editChipOutpaintLabel"),
      placeholder: t("prompt.section.editChipOutpaintPlaceholder"),
      tooltip: t("prompt.section.editChipOutpaintTooltip"),
    },
  ];

  const activeEditPresetChip =
    editPresetChips.find((c) => c.id === editPreset) || editPresetChips[0];

  const [activeEditRefMenu, setActiveEditRefMenu] = useState<number | null>(null);
  const [editRefPreview, setEditRefPreview] = useState<{
    src: string;
    top: number;
    left: number;
    mode?: RefSlotProcessMode;
    isCutout?: boolean;
    fallback?: string;
  } | null>(null);
  const editRefMenuRef = useRef<HTMLDivElement>(null);
  const editRefFileInputRef = useRef<HTMLInputElement>(null);
  const editRefTargetSlotRef = useRef<number>(0);

  const editRefCutouts = useSlotCutoutPreviews(
    editRefImages,
    editRefModes,
    workspacePath,
    isHumanParserInstalled,
    onEditRefCutoutBusyChange
  );

  useEffect(() => {
    if (activeEditRefMenu === null) return;
    const onMouseDown = (ev: MouseEvent) => {
      if (editRefMenuRef.current && !editRefMenuRef.current.contains(ev.target as Node)) {
        setActiveEditRefMenu(null);
      }
    };
    const onKeyDown = (ev: KeyboardEvent) => {
      if (ev.key === "Escape") setActiveEditRefMenu(null);
    };
    window.addEventListener("mousedown", onMouseDown);
    window.addEventListener("keydown", onKeyDown);
    return () => {
      window.removeEventListener("mousedown", onMouseDown);
      window.removeEventListener("keydown", onKeyDown);
    };
  }, [activeEditRefMenu]);

  const handleSelectEditPreset = (presetId: EditPresetId) => {
    onEditPresetChange?.(presetId);
    if (presetId === "outpaint") {
      onEditExpandModeChange?.(true);
    } else if (editExpandMode) {
      onEditExpandModeChange?.(false);
    }
  };

  const handleSetEditRefSlot = (slotIdx: number, value: string) => {
    if (!onEditRefImagesChange) return;
    const next = [editRefImages[0] || "", editRefImages[1] || "", editRefImages[2] || ""];
    next[slotIdx] = value;
    onEditRefImagesChange(next.filter((s) => Boolean(s && s.trim())));
  };

  const handleRemoveEditRefSlot = (slotIdx: number) => {
    if (!onEditRefImagesChange) return;
    const next = [editRefImages[0] || "", editRefImages[1] || "", editRefImages[2] || ""];
    next[slotIdx] = "";
    onEditRefImagesChange(next.filter((s) => Boolean(s && s.trim())));
  };

  const promptTitle = isVideosSection
    ? videoTab === "img2vid"
      ? t("prompt.section.headingI2v")
      : videoTab === "flf2vid"
      ? t("prompt.section.headingFl2va")
      : videoTab === "ref2vid"
      ? t("prompt.section.headingRef2va")
      : t("prompt.section.headingVideo")
    : isAdonisPresetMode
    ? t("prompt.section.headingRestore")
    : isPresetsMode
    ? t("prompt.section.headingPresets")
    : isEditMode
    ? ideogramEditSubMode === "edit_box"
      ? t("prompt.section.headingEditBox")
      : ideogramEditSubMode === "text_edit"
      ? t("prompt.section.headingEditText")
      : isAnyOutpaintMode
      ? t("prompt.section.headingEditOutpaint")
      : t("prompt.section.headingEditDefault")
    : isCharSheetMode
    ? t("prompt.section.headingCharSheet")
    : isRef2ImgMode
    ? t("prompt.section.headingRef2img")
    : t("prompt.section.headingDefault");

  const promptPlaceholder = isVideosSection
    ? videoTab === "img2vid"
      ? t("prompt.section.placeholderI2v")
      : videoTab === "flf2vid"
      ? t("prompt.section.placeholderFl2va")
      : videoTab === "ref2vid"
      ? t("prompt.section.placeholderRef2va")
      : t("prompt.section.placeholderVideo")
    : isAdonisPresetMode
    ? t("prompt.section.placeholderRestore")
    : isEditMode
    ? ideogramEditSubMode === "edit_box"
      ? t("prompt.section.placeholderEditBox")
      : ideogramEditSubMode === "text_edit"
      ? t("prompt.section.placeholderEditText")
      : isAnyOutpaintMode
      ? t("prompt.section.placeholderEditOutpaint")
      : activeEditPresetChip.placeholder
    : isCharSheetMode
    ? hasCharSheetRef
      ? t("prompt.section.placeholderCharSheetRef")
      : t("prompt.section.placeholderCharSheetScratch")
    : isRef2ImgMode
    ? t("prompt.section.placeholderRef2img")
    : t("prompt.section.placeholderDefault");

  const [showCameraMenu, setShowCameraMenu] = useState(false);
  const cameraMenuRef = useRef<HTMLDivElement>(null);
  const [vramEstimate, setVramEstimate] = useState<VramBudgetEstimate | null>(null);

  useEffect(() => {
    if (!isTauri()) return;
    let cancelled = false;
    const runEstimate = () => {
      const dims = isVideosSection
        ? resolveVideoDimensions(promptState)
        : resolveImageDimensions(promptState);
      const engine = isVideosSection
        ? isV3VideoTier
          ? promptState.videoBaseModel === "10eros_turbo"
            ? "prism_dmad"
            : "singularity_v3"
          : promptState.videoBaseModel || "singularity_v2"
        : promptState.imageBaseModel || "flux2_klein_9b";
      void estimateVramBudget({
        section: isVideosSection ? "videos" : "images",
        engine,
        width: dims.width,
        height: dims.height,
        hires_fix: !isVideosSection && Boolean(promptState.hiresFix),
        hires_mode: !isVideosSection ? promptState.hiresUpscaleMode : null,
        duration_sec: isVideosSection ? promptState.videoDuration : null,
      })
        .then((res) => {
          if (!cancelled) setVramEstimate(res);
        })
        .catch(() => {
          if (!cancelled) setVramEstimate(null);
        });
    };
    const timer = window.setTimeout(runEstimate, 400);
    const interval = window.setInterval(runEstimate, 5000);
    return () => {
      cancelled = true;
      window.clearTimeout(timer);
      window.clearInterval(interval);
    };
  }, [
    isVideosSection,
    promptState.isGenerating,
    imageTab,
    videoTab,
    promptState.imageBaseModel,
    promptState.aspectRatio,
    promptState.imageSizePreset,
    promptState.customWidth,
    promptState.customHeight,
    promptState.draftMode,
    promptState.hiresFix,
    promptState.hiresUpscaleMode,
    promptState.videoDuration,
    promptState.videoWidth,
    promptState.videoHeight,
    promptState.videoAspectRatio,
    promptState.videoBaseModel,
    isV3VideoTier,
  ]);

  useEffect(() => {
    if (!showCameraMenu) return;
    const onMouseDown = (ev: MouseEvent) => {
      if (cameraMenuRef.current && !cameraMenuRef.current.contains(ev.target as Node)) {
        setShowCameraMenu(false);
      }
    };
    const onKeyDown = (ev: KeyboardEvent) => {
      if (ev.key === "Escape") setShowCameraMenu(false);
    };
    window.addEventListener("mousedown", onMouseDown);
    window.addEventListener("keydown", onKeyDown);
    return () => {
      window.removeEventListener("mousedown", onMouseDown);
      window.removeEventListener("keydown", onKeyDown);
    };
  }, [showCameraMenu]);

  const videoCameraPresets = [
    { label: t("prompt.section.camStatic"), cue: t("prompt.section.camStaticCue") },
    { label: t("prompt.section.camPushIn"), cue: t("prompt.section.camPushInCue") },
    { label: t("prompt.section.camPullOut"), cue: t("prompt.section.camPullOutCue") },
    { label: t("prompt.section.camTracking"), cue: t("prompt.section.camTrackingCue") },
    { label: t("prompt.section.camOrbit"), cue: t("prompt.section.camOrbitCue") },
    { label: t("prompt.section.camFollow"), cue: t("prompt.section.camFollowCue") },
    { label: t("prompt.section.camHandheld"), cue: t("prompt.section.camHandheldCue") },
  ];

  const appendVideoCue = (cue: string) => {
    onPromptStateChange((prev) => {
      const cur = prev.userPrompt.trimEnd();
      if (!cur) return { ...prev, userPrompt: cue };
      const needsPunct = !/[.,!?;:\n]$/.test(cur);
      return {
        ...prev,
        userPrompt: `${cur}${needsPunct ? ", " : " "}${cue}`,
      };
    });
    userPromptRef.current?.focus();
  };

  const handleToggleStressMark = () => {
    const ACUTE = "\u0301";
    const isEnFocused =
      typeof document !== "undefined" &&
      enPromptRef.current &&
      document.activeElement === enPromptRef.current;
    const el = isEnFocused ? enPromptRef.current : userPromptRef.current;
    const text = isEnFocused ? promptState.promptEn : promptState.userPrompt;
    const start = el?.selectionStart ?? text.length;
    const end = el?.selectionEnd ?? start;

    let nextText = text;
    let nextCursor = end;

    if (end > start) {
      const selected = text.slice(start, end);
      if (selected.includes(ACUTE)) {
        const cleaned = selected.replace(/\u0301/g, "");
        nextText = text.slice(0, start) + cleaned + text.slice(end);
        nextCursor = start + cleaned.length;
      } else {
        const chars = Array.from(selected);
        if (chars.length === 1) {
          const accented = chars[0] + ACUTE;
          nextText = text.slice(0, start) + accented + text.slice(end);
          nextCursor = start + accented.length;
        } else {
          const accented = chars[0] + ACUTE + chars.slice(1).join("");
          nextText = text.slice(0, start) + accented + text.slice(end);
          nextCursor = start + accented.length;
        }
      }
    } else if (start > 0 && text[start - 1] === ACUTE) {
      nextText = text.slice(0, start - 1) + text.slice(start);
      nextCursor = start - 1;
    } else if (start > 0 && /\p{L}/u.test(text[start - 1])) {
      nextText = text.slice(0, start) + ACUTE + text.slice(start);
      nextCursor = start + 1;
    } else if (start < text.length && /\p{L}/u.test(text[start])) {
      nextText = text.slice(0, start + 1) + ACUTE + text.slice(start + 1);
      nextCursor = start + 2;
    } else {
      return;
    }

    onPromptStateChange((prev) =>
      isEnFocused ? { ...prev, promptEn: nextText } : { ...prev, userPrompt: nextText }
    );
    requestAnimationFrame(() => {
      if (el) {
        el.focus();
        el.setSelectionRange(nextCursor, nextCursor);
      }
    });
  };
  const [showLoraModal, setShowLoraModal] = useState(false);
  const [localRegistryLoras, setLocalRegistryLoras] = useState<LoraRegistryItem[]>([]);
  const [isLoadingLoras, setIsLoadingLoras] = useState(false);

  // @Character chips loaded from Character Manager
  const [characters, setCharacters] = useState<CharacterCard[]>([]);

  // Progressive disclosure for EN prompt / LoRA / Hires
  const [showAdvanced, setShowAdvanced] = useState<boolean>(() =>
    Boolean(promptState.promptEn.trim())
  );
  const [seedDraft, setSeedDraft] = useState<string | null>(null);
  useEffect(() => {
    setSeedDraft(null);
  }, [section, imageTab, videoTab, promptState.randomSeed, promptState.seed]);
  const [showTranslatePopover, setShowTranslatePopover] = useState(false);
  const translatePopoverRef = useRef<HTMLDivElement>(null);
  const prevPromptEnRef = useRef<string>(promptState.promptEn);

  // On-demand Google Translate cache for edited EN prompt
  const [isTranslatingRu, setIsTranslatingRu] = useState(false);
  const [translateRuError, setTranslateRuError] = useState<string | null>(null);
  const isPromptEnEditedRef = useRef(false);

  useEffect(() => {
    if (civitaiApplySeq > 0) {
      setShowAdvanced(true);
      isPromptEnEditedRef.current = false;
    }
  }, [civitaiApplySeq]);
  const lastTranslatedEnRef = useRef<string>("");

  // Resizable panel & textarea dimensions persisted in localStorage
  const [panelWidth, setPanelWidth] = useState<number>(() =>
    readStoredSize(LAYOUT_STORAGE_KEYS.promptPanelWidth, 460, 360, 760)
  );
  const [userPromptHeight, setUserPromptHeight] = useState<number>(() =>
    readStoredSize(LAYOUT_STORAGE_KEYS.userPromptHeight, 104, 72, 420)
  );
  const [enPromptHeight, setEnPromptHeight] = useState<number>(() =>
    readStoredSize(LAYOUT_STORAGE_KEYS.enPromptHeight, 108, 72, 420)
  );

  // Refs & undo buffers so Clear buttons can always be reverted via Ctrl+Z
  const userPromptRef = useRef<HTMLTextAreaElement>(null);
  const enPromptRef = useRef<HTMLTextAreaElement>(null);
  const userUndoRef = useRef<string | null>(null);
  const enUndoRef = useRef<string | null>(null);

  const clearTextareaWithUndo = (
    el: HTMLTextAreaElement | null,
    previousValue: string,
    undoRef: React.MutableRefObject<string | null>,
    applyClear: () => void
  ) => {
    if (!previousValue) return;
    undoRef.current = previousValue;
    if (el) {
      el.focus();
      el.select();
      try {
        if (document.execCommand("delete", false)) {
          return;
        }
      } catch {
        // Fallback to manual state clear + Ctrl+Z handler below
      }
    }
    applyClear();
  };

  useEffect(() => {
    if (!isPromptEnEditedRef.current && promptState.promptRu.trim()) {
      lastTranslatedEnRef.current = promptState.promptEn.trim();
    }
  }, [promptState.promptRu, promptState.promptEn]);

  useEffect(() => {
    const prevEn = prevPromptEnRef.current.trim();
    const nextEn = promptState.promptEn.trim();
    prevPromptEnRef.current = promptState.promptEn;
    if (!prevEn && nextEn) {
      setShowAdvanced(true);
    }
  }, [promptState.promptEn]);

  useEffect(() => {
    if (!showTranslatePopover) return;
    const onDocDown = (e: MouseEvent) => {
      if (
        translatePopoverRef.current &&
        !translatePopoverRef.current.contains(e.target as Node)
      ) {
        setShowTranslatePopover(false);
      }
    };
    const onEsc = (e: KeyboardEvent) => {
      if (e.key === "Escape") {
        setShowTranslatePopover(false);
      }
    };
    window.addEventListener("mousedown", onDocDown);
    window.addEventListener("keydown", onEsc);
    return () => {
      window.removeEventListener("mousedown", onDocDown);
      window.removeEventListener("keydown", onEsc);
    };
  }, [showTranslatePopover]);

  const handleTranslateRu = async () => {
    if (!isRu) return;
    const currentEn = promptState.promptEn.trim();
    if (!currentEn || isTranslatingRu) return;
    if (currentEn === lastTranslatedEnRef.current && promptState.promptRu.trim()) {
      return;
    }

    setIsTranslatingRu(true);
    setTranslateRuError(null);
    try {
      const translated = await translateEnToRu(currentEn);
      if (translated) {
        lastTranslatedEnRef.current = currentEn;
        isPromptEnEditedRef.current = false;
        onPromptStateChange((prev) => ({ ...prev, promptRu: translated }));
      }
    } catch (err) {
      setTranslateRuError(err instanceof Error ? err.message : String(err));
    } finally {
      setIsTranslatingRu(false);
    }
  };

  const isAnyBusy =
    promptState.isGenerating ||
    promptState.isEnhancing ||
    isGlobalBusy ||
    isParsingBusy ||
    isApplyingSmartPreset;
  const isOtherGenerationBusy = Boolean(
    isGlobalBusy && !promptState.isGenerating && !promptState.isEnhancing
  );

  const hasPromptText = Boolean(
    promptState.userPrompt.trim() || promptState.promptEn.trim()
  );
  const canGenerateStandard =
    !isAnyBusy &&
    isComfyReady &&
    (isVideosSection
      ? hasPromptText && !missingRequiredVideoFrames
      : hasPromptText || attachedImagesCount > 0);

  const canGenerateAny = isEditMode
    ? !isAnyBusy && hasEditBaseImage && isComfyReady
    : isPixelArtPresetMode
      ? !isAnyBusy && hasPresetBaseImage
      : isAdonisPresetMode
        ? !isAnyBusy &&
          hasPresetBaseImage &&
          isComfyReady &&
          (isAdonisInstalled || adonisSettings?.mode === "deep_qwen")
        : isPresetsMode
          ? !isAnyBusy && hasPresetBaseImage && isComfyReady
          : isCharSheetMode
            ? !isAnyBusy && isComfyReady && (hasCharSheetRef || hasPromptText)
            : canGenerateStandard;

  const onGenerateRef = useRef(onGenerate);
  onGenerateRef.current = onGenerate;
  const canGenerateAnyRef = useRef(canGenerateAny);
  canGenerateAnyRef.current = canGenerateAny;

  // Global Ctrl+Enter / Cmd+Enter shortcut to trigger generation from anywhere in Studio
  useEffect(() => {
    const handleGlobalGenerateKey = (e: KeyboardEvent) => {
      if ((e.ctrlKey || e.metaKey) && e.key === "Enter") {
        // Don't hijack Ctrl+Enter if a modal dialog is open
        if (document.querySelector('[role="dialog"]')) return;
        e.preventDefault();
        if (canGenerateAnyRef.current) {
          onGenerateRef.current();
        }
      }
    };
    window.addEventListener("keydown", handleGlobalGenerateKey);
    return () => window.removeEventListener("keydown", handleGlobalGenerateKey);
  }, []);

  const [showEnhanceMenu, setShowEnhanceMenu] = useState(false);
  const enhanceMenuRef = useRef<HTMLDivElement | null>(null);

  useEffect(() => {
    if (!showEnhanceMenu) return;
    const handleOutsideClick = (e: MouseEvent) => {
      if (enhanceMenuRef.current && !enhanceMenuRef.current.contains(e.target as Node)) {
        setShowEnhanceMenu(false);
      }
    };
    const handleKeyDown = (e: KeyboardEvent) => {
      if (e.key === "Escape") setShowEnhanceMenu(false);
    };
    document.addEventListener("mousedown", handleOutsideClick);
    document.addEventListener("keydown", handleKeyDown);
    return () => {
      document.removeEventListener("mousedown", handleOutsideClick);
      document.removeEventListener("keydown", handleKeyDown);
    };
  }, [showEnhanceMenu]);

  const handleEnhanceClick = () => {
    setShowEnhanceMenu((prev) => !prev);
  };

  useEffect(() => {
    if (!showTranslatePopover) return;
    const onKeyDown = (e: KeyboardEvent) => {
      if (e.key === "Escape") {
        setShowTranslatePopover(false);
      }
    };
    window.addEventListener("keydown", onKeyDown);
    return () => window.removeEventListener("keydown", onKeyDown);
  }, [showTranslatePopover]);

  const handleSelectEnhanceMode = (mode: "strict" | "balanced" | "creative") => {
    setShowEnhanceMenu(false);
    setShowAdvanced(true);
    onPromptStateChange((prev) => ({ ...prev, enhanceTemperatureMode: mode }));
    onEnhancePrompt(mode);
  };

  useEffect(() => {
    if (!workspacePath) return;
    listCharacters(workspacePath)
      .then(setCharacters)
      .catch(() => setCharacters([]));
  }, [workspacePath, charactersVersion]);

  const handleInsertCharacter = (card: CharacterCard) => {
    if (onPickCharacter) {
      onPickCharacter(card);
      return;
    }
    onPromptStateChange((prev) => {
      const sep = prev.userPrompt && !prev.userPrompt.endsWith(" ") ? " " : "";
      return { ...prev, userPrompt: `${prev.userPrompt}${sep}@${card.handle} ` };
    });
  };

  const registryLoras =
    localRegistryLoras.length > 0
      ? localRegistryLoras
      : propRegistryLoras || [];

  useEffect(() => {
    if (!workspacePath) return;
    if (!showLoraModal && propRegistryLoras && propRegistryLoras.length > 0) return;

    let cancelled = false;
    if (showLoraModal) {
      setIsLoadingLoras(true);
    }
    getLorasRegistry(workspacePath)
      .then((res) => {
        if (!cancelled) {
          setLocalRegistryLoras(res.loras || []);
        }
      })
      .catch(() => {
        if (!cancelled) setLocalRegistryLoras([]);
      })
      .finally(() => {
        if (!cancelled) setIsLoadingLoras(false);
      });
    return () => {
      cancelled = true;
    };
  }, [showLoraModal, workspacePath, propRegistryLoras]);

  const getLoraBounds = (lora: LoraItem, registry: LoraRegistryItem[]) => {
    const match = registry.find(
      (r) =>
        r.id === lora.id ||
        r.filename.toLowerCase() === lora.filename.toLowerCase()
    );
    const range = lora.recommendedRange ?? match?.recommended_range;
    const rawMin = range ? range[0] : 0.0;
    const rawMax = range ? range[1] : 2.0;
    const min = Math.min(rawMin, lora.weight);
    const max = Math.max(rawMax, lora.weight);
    const step = max - min >= 6 ? 0.1 : 0.05;
    return { min, max, step };
  };

  const aspectOptions: {
    ratio: AspectRatio;
    title: string;
    rect: { x: number; y: number; w: number; h: number };
  }[] = [
    { ratio: "16:9", title: "prompt.section.aspect16_9", rect: { x: 2.5, y: 7, w: 19, h: 10 } },
    { ratio: "9:16", title: "prompt.section.aspect9_16", rect: { x: 7, y: 2.5, w: 10, h: 19 } },
    { ratio: "1:1", title: "prompt.section.aspect1_1", rect: { x: 5, y: 5, w: 14, h: 14 } },
    { ratio: "4:3", title: "prompt.section.aspect4_3", rect: { x: 4, y: 6, w: 16, h: 12 } },
    { ratio: "3:4", title: "prompt.section.aspect3_4", rect: { x: 6, y: 4, w: 12, h: 16 } },
    { ratio: "3:2", title: "prompt.section.aspect3_2", rect: { x: 3.5, y: 6.5, w: 17, h: 11 } },
    { ratio: "2:3", title: "prompt.section.aspect2_3", rect: { x: 6.5, y: 3.5, w: 11, h: 17 } },
    { ratio: "21:9", title: "prompt.section.aspect21_9", rect: { x: 2, y: 8, w: 20, h: 8 } },
  ];
  const handlePickLora = (item: LoraRegistryItem) => {
    onPromptStateChange((prev) => {
      const exists = prev.loras.some((l) => l.filename.toLowerCase() === item.filename.toLowerCase());
      if (exists) {
        return prev.loraMode === "manual" ? prev : { ...prev, loraMode: "manual" };
      }
      return {
        ...prev,
        loraMode: "manual",
        loras: [
          ...prev.loras,
          {
            id: item.id || `lora_${Date.now()}`,
            name: item.name,
            filename: item.filename,
            weight: item.default_weight ?? 0.85,
            reason: item.description,
            recommendedRange: item.recommended_range,
            isAutoSelected: false,
          },
        ],
      };
    });
  };

  const handleAddManualLora = (rawName: string) => {
    const cleanName = rawName.trim();
    if (!cleanName) return;
    const filename = cleanName.endsWith(".safetensors")
      ? cleanName
      : `${cleanName.toLowerCase().replace(/\s+/g, "_")}.safetensors`;
    onPromptStateChange((prev) => {
      const exists = prev.loras.some((l) => l.filename.toLowerCase() === filename.toLowerCase());
      if (exists) {
        return prev.loraMode === "manual" ? prev : { ...prev, loraMode: "manual" };
      }
      return {
        ...prev,
        loraMode: "manual",
        loras: [
          ...prev.loras,
          {
            id: `custom_${Date.now()}`,
            name: cleanName.replace(/\.safetensors$/i, ""),
            filename,
            weight: 0.8,
            reason: t("prompt.section.loraReasonManual"),
            isAutoSelected: false,
          },
        ],
      };
    });
  };

  const handleRemoveLora = (id: string) => {
    onPromptStateChange((prev) => {
      const nextLoras = prev.loras.filter((l) => l.id !== id);
      return {
        ...prev,
        loras: nextLoras,
        loraMode: prev.loraMode === "manual" && nextLoras.length === 0 ? "auto" : prev.loraMode,
      };
    });
  };

  const handleLoraWeightChange = (id: string, newWeight: number) => {
    onPromptStateChange((prev) => ({
      ...prev,
      loras: prev.loras.map((l) => {
        if (l.id !== id) return l;
        const { min, max } = getLoraBounds(l, registryLoras);
        const clamped = Math.max(min, Math.min(max, Math.round(newWeight * 100) / 100));
        return { ...l, weight: clamped };
      }),
    }));
  };

  const handleLoraModeChange = (mode: LoRAMode) => {
    onPromptStateChange((prev) => ({ ...prev, loraMode: mode }));
  };

  const handleClearAllLoras = () => {
    onPromptStateChange((prev) => ({
      ...prev,
      loras: [],
      loraMode: prev.loraMode === "manual" ? "auto" : prev.loraMode,
    }));
  };

  const renderLoraSummaryBar = () => {
    const activeCount = promptState.loraMode === "off" ? 0 : promptState.loras.length;
    const modeLabel =
      promptState.loraMode === "auto"
        ? t("prompt.section.loraModeAuto")
        : promptState.loraMode === "manual"
        ? t("prompt.section.loraModeManual")
        : t("prompt.section.loraModeOff");

    return (
      <div className="p-2.5 bg-brand-input/70 rounded-lg border border-brand-border space-y-2">
        <div className="flex items-center justify-between gap-2">
          <div className="flex items-center gap-2 min-w-0">
            <Layers className="w-3.5 h-3.5 text-brand-accent shrink-0" />
            <span className="text-xs font-bold text-white shrink-0">LoRA</span>
            <span
              className={`text-[11px] px-1.5 py-0.5 rounded font-semibold leading-none shrink-0 ${
                promptState.loraMode === "off"
                  ? "bg-white/5 text-brand-muted"
                  : "bg-brand-accent/15 text-brand-accent"
              }`}
            >
              {modeLabel} · {activeCount}
            </span>
          </div>

          <button
            type="button"
            onClick={() => setShowLoraModal(true)}
            className="px-2.5 py-1 rounded-md bg-brand-card hover:bg-brand-accent hover:text-black text-xs font-semibold text-white border border-brand-border hover:border-brand-accent transition-colors shrink-0"
          >
            {t("prompt.section.chooseLoraBtn")}
          </button>
        </div>

        {promptState.loraMode !== "off" && promptState.loras.length > 0 && (
          <div className="space-y-1.5 max-h-40 overflow-y-auto pr-0.5">
            {promptState.loras.map((lora) => {
              const { min, max, step } = getLoraBounds(lora, registryLoras);
              const regMatch = registryLoras.find(
                (r) =>
                  r.id === lora.id ||
                  r.filename.toLowerCase() === lora.filename.toLowerCase()
              );
              const hasCyrillic = (text?: string | null) =>
                Boolean(text && /[\u0400-\u04FF]/.test(text));
              const displayName = formatLoraDisplayName(lora.name, isRu);
              const localizedReason = isRu
                ? hasCyrillic(lora.reason)
                  ? lora.reason!.trim()
                  : hasCyrillic(regMatch?.description)
                  ? regMatch!.description.trim()
                  : lora.isAutoSelected
                  ? t("prompt.section.loraAutoReason")
                  : t("prompt.section.loraManualReason")
                : formatLoraDescription(regMatch?.description, regMatch?.description_en, false) ||
                  (lora.reason && !hasCyrillic(lora.reason) ? lora.reason.trim() : "") ||
                  (lora.isAutoSelected
                    ? t("prompt.section.loraAutoReason")
                    : t("prompt.section.loraManualReason"));
              return (
                <div
                  key={lora.id}
                  className="flex items-center gap-2 px-2 py-1.5 rounded-md bg-brand-card border border-brand-accent/40 text-[11px] text-white"
                >
                  <button
                    type="button"
                    onClick={() => setShowLoraModal(true)}
                    className="truncate min-w-0 flex-1 font-semibold hover:text-brand-accent transition-colors text-left"
                    title={`${displayName} — ${localizedReason}`}
                  >
                    {displayName}
                  </button>
                  <input
                    type="range"
                    min={min}
                    max={max}
                    step={step}
                    value={lora.weight}
                    onChange={(e) =>
                      handleLoraWeightChange(lora.id, parseFloat(e.target.value))
                    }
                    className="w-20 h-1 bg-brand-input rounded-lg appearance-none cursor-pointer accent-brand-accent shrink-0"
                    title={t("prompt.section.loraWeightTitle", { w: lora.weight.toFixed(2), min, max })}
                  />
                  <span className="font-mono text-brand-accent font-bold w-9 text-right tabular-nums shrink-0">
                    {lora.weight.toFixed(2)}
                  </span>
                  <button
                    type="button"
                    onClick={() => handleRemoveLora(lora.id)}
                    className="text-brand-muted hover:text-rose-400 transition-colors shrink-0 p-0.5"
                    title={t("prompt.section.loraRemoveTitle")}
                    aria-label={t("prompt.section.loraRemoveAria", { name: lora.name })}
                  >
                    <X className="w-3 h-3" />
                  </button>
                </div>
              );
            })}
          </div>
        )}
      </div>
    );
  };

  const renderQualityCards = () => {
    const activeDims = resolveImageDimensions(promptState);
    const hiresDims = resolveHiresOutputDimensions(activeDims.width, activeDims.height, gpuVramGb);
    const activeEngine = isCharSheetMode
      ? activeCharSheetModel
      : promptState.imageBaseModel || "base";
    const isMoss = !isCharSheetMode && activeEngine === "moss_mix";
    const isQwen21 = activeEngine === "qwen_21";
    const isIdeogram46 = activeEngine === "ideogram46";
    const hasIdeogramTurboLora =
      isIdeogram46 &&
      (promptState.loras || []).some((l) =>
        (l.filename || "").toLowerCase().includes("ideogram46_3steps_edmd_ladd_rank_64_lora_comfyui")
      );
    const draftStepsCount = isMoss ? 12 : isIdeogram46 ? (hasIdeogramTurboLora ? 3 : 8) : 4;
    const formatStepsWord = (n: number) =>
      n === 3 || n === 4 ? t("prompt.section.stepWordShort") : t("prompt.section.stepWordMany");
    const stepOptions: Array<{ val: number; label: string; sub: string; tip?: string }> = isMoss
      ? [
          { val: 20, label: "20", sub: t("prompt.section.stepFast") },
          { val: 25, label: "25", sub: t("prompt.section.stepOptimal") },
          { val: 30, label: "30", sub: t("prompt.section.stepMax") },
        ]
      : isIdeogram46
      ? [
          { val: 3, label: "3", sub: "Turbo" },
          { val: 8, label: "8", sub: t("prompt.section.stepFast") },
          { val: 12, label: "12", sub: t("prompt.section.stepOptimal") },
          { val: 20, label: "20", sub: t("prompt.section.stepMax") },
        ]
      : isQwen21
      ? [
          { val: 4, label: "4", sub: t("prompt.section.stepFast") },
          { val: 8, label: "8", sub: t("prompt.section.stepOptimal") },
          { val: 12, label: "12", sub: t("prompt.section.stepMax") },
          { val: 24, label: "24", sub: t("prompt.section.stepBase"), tip: t("prompt.section.stepBaseTip") },
        ]
      : [
          { val: 4, label: "4", sub: t("prompt.section.stepFast") },
          { val: 6, label: "6", sub: t("prompt.section.stepOptimal") },
          { val: 8, label: "8", sub: t("prompt.section.stepMax") },
        ];
    const defaultStepsForMode = isMoss
      ? 25
      : isIdeogram46
      ? 12
      : isQwen21
      ? 8
      : isRef2ImgMode || isCharSheetMode
      ? 6
      : 4;
    const activeSteps = stepOptions.some((o) => o.val === promptState.steps)
      ? (promptState.steps as number)
      : defaultStepsForMode;

    if (isCharSheetMode) {
      return (
        <div className="flex items-center justify-between p-2.5 bg-brand-input rounded-lg border border-brand-border">
          <div className="flex flex-col space-y-0.5">
            <span className="text-xs font-bold text-white flex items-center space-x-1.5">
              <span>{t("prompt.section.draftLong")}</span>
              {promptState.draftMode && (
                <span className="text-[11px] px-1.5 py-0.5 bg-brand-accent/15 text-brand-accent font-bold rounded leading-none">
                  {t("prompt.section.draftBadge", { steps: draftStepsCount, word: formatStepsWord(draftStepsCount).toUpperCase() })}
                </span>
              )}
            </span>
            <span className="text-[11px] text-brand-muted">
              {t("prompt.section.draftShortDesc", { steps: draftStepsCount, word: formatStepsWord(draftStepsCount) })}
            </span>
          </div>

          <button
            type="button"
            onClick={() =>
              onPromptStateChange((prev) => {
                const nextDraft = !prev.draftMode;
                return {
                  ...prev,
                  draftMode: nextDraft,
                  hiresFix: nextDraft ? false : prev.hiresFix,
                };
              })
            }
            className={`w-11 h-6 flex items-center rounded-full p-1 transition-colors shrink-0 ${
              promptState.draftMode ? "bg-brand-accent" : "bg-brand-border"
            }`}
            title={t("prompt.section.draftToggleTitle", { steps: draftStepsCount, word: formatStepsWord(draftStepsCount) })}
          >
            <div
              className={`bg-black w-4 h-4 rounded-full shadow-md transform transition-transform ${
                promptState.draftMode ? "translate-x-5" : "translate-x-0"
              }`}
            />
          </button>
        </div>
      );
    }

    return (
      <div className="space-y-1.5">
        <div className="flex items-center justify-between gap-2">
          <span className="text-xs font-bold text-white uppercase tracking-wider">
            {t("prompt.section.qualityHeading")}
          </span>
          {promptState.hiresFix && !promptState.draftMode && !isEditMode && (
            <span className="text-[11px] font-mono tabular-nums text-brand-accent font-semibold">
              → {hiresDims.width}×{hiresDims.height}
              {hiresDims.isCapped ? t("prompt.section.cap2560") : ""}
            </span>
          )}
        </div>

        {!isAnyOutpaintMode && (
        <div className="grid grid-cols-2 gap-1.5">
          {/* Left card: Draft mode */}
          <button
            type="button"
            aria-pressed={promptState.draftMode}
            onClick={() =>
              onPromptStateChange((prev) => {
                const nextDraft = !prev.draftMode;
                return {
                  ...prev,
                  draftMode: nextDraft,
                  hiresFix: nextDraft ? false : prev.hiresFix,
                };
              })
            }
            className={`p-2 rounded-lg border text-left transition-all flex flex-col justify-between gap-1.5 ${
              promptState.draftMode
                ? "bg-brand-accent/10 border-brand-accent text-white"
                : "bg-brand-input border-brand-border text-brand-muted hover:text-white hover:border-brand-muted"
            }`}
            title={t("prompt.section.draftToggleTitle", { steps: draftStepsCount, word: formatStepsWord(draftStepsCount) })}
          >
            <div className="flex items-center justify-between gap-1.5 w-full">
              <span
                className={`text-xs font-bold truncate ${
                  promptState.draftMode ? "text-brand-accent" : "text-white"
                }`}
              >
                {t("prompt.section.draftLabel")}
              </span>
              <span
                className={`w-8 h-4 flex items-center rounded-full p-0.5 transition-colors shrink-0 ${
                  promptState.draftMode ? "bg-brand-accent" : "bg-brand-border"
                }`}
              >
                <span
                  className={`bg-black w-3 h-3 rounded-full shadow transform transition-transform ${
                    promptState.draftMode ? "translate-x-4" : "translate-x-0"
                  }`}
                />
              </span>
            </div>
            <div className="text-[11px] text-brand-muted leading-tight">
              {t("prompt.section.draftSub", { steps: draftStepsCount, word: formatStepsWord(draftStepsCount) })}
            </div>
          </button>

          {/* Right card: Hires Fix 2x (Nomos / SeedVR2) */}
          <div
            className={`p-2 rounded-lg border transition-all flex flex-col justify-between gap-1.5 ${
              promptState.hiresFix && !promptState.draftMode
                ? "bg-brand-accent/10 border-brand-accent text-white"
                : "bg-brand-input border-brand-border text-brand-muted"
            }`}
          >
            <button
              type="button"
              aria-pressed={promptState.hiresFix}
              onClick={() =>
                onPromptStateChange((prev) => {
                  const nextHires = !prev.hiresFix;
                  return {
                    ...prev,
                    hiresFix: nextHires,
                    draftMode: nextHires ? false : prev.draftMode,
                  };
                })
              }
              className="flex items-center justify-between gap-1.5 w-full text-left"
              title={t("prompt.section.hiresToggleTitle")}
            >
              <span
                className={`text-xs font-bold truncate ${
                  promptState.hiresFix && !promptState.draftMode ? "text-brand-accent" : "text-white"
                }`}
              >
                {t("prompt.section.hiresLabel")}
              </span>
              <span
                className={`w-8 h-4 flex items-center rounded-full p-0.5 transition-colors shrink-0 ${
                  promptState.hiresFix && !promptState.draftMode ? "bg-brand-accent" : "bg-brand-border"
                }`}
              >
                <span
                  className={`bg-black w-3 h-3 rounded-full shadow transform transition-transform ${
                    promptState.hiresFix && !promptState.draftMode ? "translate-x-4" : "translate-x-0"
                  }`}
                />
              </span>
            </button>

            <div className="grid grid-cols-2 gap-1">
              {([
                {
                  id: "nomos" as const,
                  label: "Nomos",
                  available: true,
                  title: t("prompt.section.nomosTitle"),
                },
                {
                  id: "seedvr2" as const,
                  label: isSeedvr2Installed ? "SeedVR2" : "SeedVR2 ↓",
                  available: isSeedvr2Installed,
                  title: isSeedvr2Installed
                    ? t("prompt.section.seedvr2InstalledTitle", { name: seedvr2UnetName || t("prompt.section.seedvr2DefaultName") })
                    : t("prompt.section.seedvr2MissingTitle"),
                },
              ]).map((opt) => {
                const activeUpscale = promptState.hiresUpscaleMode || "nomos";
                const isSelected =
                  promptState.hiresFix && !promptState.draftMode && activeUpscale === opt.id;
                return (
                  <button
                    key={opt.id}
                    type="button"
                    aria-pressed={isSelected}
                    onClick={() => {
                      if (opt.id === "seedvr2" && !opt.available) {
                        onOpenSeedvr2Download?.();
                        return;
                      }
                      onPromptStateChange((prev) => ({
                        ...prev,
                        draftMode: false,
                        hiresFix: true,
                        hiresUpscaleMode: opt.id,
                      }));
                    }}
                    title={opt.title}
                    className={`px-1.5 py-0.5 rounded text-[10px] font-bold border truncate transition-colors ${
                      isSelected
                        ? "bg-brand-accent text-black border-brand-accent"
                        : opt.available
                        ? "bg-black/30 text-brand-muted border-brand-border/80 hover:text-white hover:border-brand-muted"
                        : "bg-black/20 text-brand-muted/70 border-brand-border/50 hover:text-brand-accent hover:border-brand-accent/50"
                    }`}
                  >
                    {opt.label}
                  </button>
                );
              })}
            </div>
          </div>
        </div>
        )}

        {/* Детализация (Шаги) и Вариантов за раз */}
        <div className="grid grid-cols-1 sm:grid-cols-2 gap-2">
          {/* Dynamic Steps for active engine (Klein 9B: 4/6/8, MOSS: 20/25/30) */}
          <div
            className="p-2 rounded-lg bg-brand-input/60 border border-brand-border space-y-1.5"
            title={
              isMoss
                ? t("prompt.section.stepsTipMoss")
                : isIdeogram46
                ? t("prompt.section.stepsTipIdeogram")
                : isQwen21
                ? t("prompt.section.stepsTipQwen")
                : t("prompt.section.stepsTipFlux")
            }
          >
            <div className="flex items-center justify-between gap-1">
              <span className="text-[11px] font-bold text-white inline-flex items-center gap-1">
                <span>{t("prompt.section.stepsHeading")}</span>
                <HelpCircle className="w-3 h-3 text-brand-muted/80 shrink-0" />
              </span>
              {promptState.draftMode && (
                <span className="text-[10px] text-brand-muted">
                  {t("prompt.section.draftEq", { steps: draftStepsCount })}
                </span>
              )}
            </div>
            <div className={`grid gap-1 ${stepOptions.length === 4 ? "grid-cols-2" : "grid-cols-3"}`}>
              {stepOptions.map((opt) => {
                const isSelected = !promptState.draftMode && activeSteps === opt.val;
                const isTurboWithoutLora = isIdeogram46 && opt.val === 3 && !hasIdeogramTurboLora;
                return (
                  <button
                    key={opt.val}
                    type="button"
                    disabled={Boolean(promptState.draftMode)}
                    title={
                      isTurboWithoutLora
                        ? t("prompt.section.ideogramTurboTip")
                        : opt.tip
                    }
                    onClick={() => {
                      if (isTurboWithoutLora) {
                        const turboReg = registryLoras.find(
                          (r) =>
                            r.is_installed &&
                            (r.filename || "")
                              .toLowerCase()
                              .includes("ideogram46_3steps_edmd_ladd_rank_64_lora_comfyui")
                        );
                        if (turboReg) {
                          onPromptStateChange((prev) => ({
                            ...prev,
                            steps: 3,
                            loras: [
                              ...(prev.loras || []),
                              {
                                id: turboReg.id,
                                name: turboReg.name,
                                filename: turboReg.filename,
                                weight: turboReg.default_weight || 1.0,
                                reason: t("prompt.section.ideogramTurboAutoReason"),
                                recommendedRange: turboReg.recommended_range,
                                isAutoSelected: false,
                              },
                            ],
                          }));
                          return;
                        }
                      }
                      onPromptStateChange((prev) => ({
                        ...prev,
                        steps: opt.val,
                      }));
                    }}
                    className={`py-1 px-1 rounded border text-center transition-all ${
                      promptState.draftMode
                        ? "opacity-50 cursor-not-allowed bg-black/20 border-brand-border/50 text-brand-muted"
                        : isSelected
                        ? "bg-brand-accent/15 border-brand-accent text-brand-accent font-bold"
                        : isTurboWithoutLora
                        ? "opacity-55 bg-black/30 border-brand-border/80 text-brand-muted hover:opacity-100 hover:text-white hover:border-brand-muted"
                        : "bg-black/30 border-brand-border/80 text-brand-muted hover:text-white hover:border-brand-muted"
                    }`}
                  >
                    <div className="text-xs font-bold leading-none">{opt.label}</div>
                    <div className="text-[9px] mt-0.5 leading-none opacity-85">{opt.sub}</div>
                  </button>
                );
              })}
            </div>
          </div>

          {/* Batch 1 / 2 / 4 */}
          <div
            className="p-2 rounded-lg bg-brand-input/60 border border-brand-border space-y-1.5"
            title={t("prompt.section.batchTitle")}
          >
            <div className="flex items-center justify-between gap-1">
              <span className="text-[11px] font-bold text-white inline-flex items-center gap-1">
                <span>{t("prompt.section.batchLabel")}</span>
                <HelpCircle className="w-3 h-3 text-brand-muted/80 shrink-0" />
              </span>
              {onOpenComparisonGrid && (isTxt2ImgMode || isRef2ImgMode) && (
                <button
                  type="button"
                  onClick={onOpenComparisonGrid}
                  className="px-1.5 py-0.5 rounded bg-brand-accent/15 hover:bg-brand-accent/25 border border-brand-accent/50 text-[10px] font-bold text-brand-accent inline-flex items-center gap-1 cursor-pointer"
                  title={t("prompt.section.gridBtnTitle")}
                >
                  <LayoutGrid className="w-3 h-3" />
                  <span>{t("prompt.section.gridBtnLabel")}</span>
                </button>
              )}
            </div>
            <div className="grid grid-cols-3 gap-1">
              {([1, 2, 4] as const).map((cnt) => {
                const activeBatch = promptState.batchCount ?? 1;
                const isSelected = activeBatch === cnt;
                return (
                  <button
                    key={cnt}
                    type="button"
                    onClick={() =>
                      onPromptStateChange((prev) => ({
                        ...prev,
                        batchCount: cnt,
                      }))
                    }
                    className={`py-1.5 px-1 rounded border text-xs font-bold transition-all ${
                      isSelected
                        ? "bg-brand-accent/15 border-brand-accent text-brand-accent"
                        : "bg-black/30 border-brand-border/80 text-brand-muted hover:text-white hover:border-brand-muted"
                    }`}
                  >
                    {t("prompt.section.batchUnit", { cnt })}
                  </button>
                );
              })}
            </div>
          </div>
        </div>
      </div>
    );
  };

  return (
    <div
      style={{ width: `${panelWidth}px` }}
      className="relative bg-brand-card flex flex-row shrink-0 h-full overflow-hidden select-none"
    >
      <div className="flex-1 min-w-0 flex flex-col h-full overflow-hidden">
      <div className="flex-1 overflow-y-auto p-4 space-y-4">
        {/* 1. User Prompt Input */}
        <div className="space-y-1.5">
          <div className="flex items-center justify-between gap-2">
            <label className="text-xs font-bold text-white uppercase tracking-wider">
              {promptTitle}
            </label>
            <div className="flex items-center gap-2 shrink-0">
              {!isCharSheetMode && attachedImagesCount > 0 && (
                <span
                  className="inline-flex items-center gap-1 px-2 py-0.5 rounded bg-brand-accent/15 border border-brand-accent/40 text-brand-accent text-[11px] font-bold"
                  title={t("prompt.section.vlmBadgeTitle")}
                >
                  <Eye className="w-3 h-3" />
                  <span>{t("prompt.section.vlmBadgeText", { count: attachedImagesCount })}</span>
                </span>
              )}
              {isCharSheetMode && hasCharSheetRef && (
                <span className="px-2 py-0.5 rounded bg-emerald-500/15 border border-emerald-500/40 text-emerald-300 text-[11px] font-bold">
                  {t("prompt.section.refLoadedBadge")}
                </span>
              )}
              {promptState.userPrompt && (
                <button
                  type="button"
                  onClick={() =>
                    clearTextareaWithUndo(
                      userPromptRef.current,
                      promptState.userPrompt,
                      userUndoRef,
                      () => onPromptStateChange((prev) => ({ ...prev, userPrompt: "" }))
                    )
                  }
                  className="p-1 rounded bg-brand-input hover:bg-brand-border text-brand-muted hover:text-white border border-brand-border/70 transition-colors cursor-pointer"
                  title={t("prompt.section.clearPromptTitle")}
                >
                  <Eraser className="w-3 h-3" />
                </button>
              )}
              {isRu && <span className="text-[11px] text-brand-muted">RU / EN</span>}
            </div>
          </div>

          {/* Quick Video Helpers Bar (1-row: Camera popover + Dialogue / Music / Ambient chips) */}
          {isVideosSection && videoTab !== "director" && (
            <div className="flex items-center gap-1 pb-0.5 flex-wrap">
              <div className="relative" ref={cameraMenuRef}>
                <button
                  type="button"
                  onClick={() => setShowCameraMenu((v) => !v)}
                  aria-expanded={showCameraMenu}
                  title={t("prompt.section.camBtnTitle")}
                  className={`inline-flex items-center gap-1 px-2 py-1 rounded-md text-[11px] font-semibold border transition-all cursor-pointer leading-none ${
                    showCameraMenu
                      ? "bg-brand-accent/15 text-brand-accent border-brand-accent"
                      : "bg-brand-input text-brand-muted border-brand-border hover:text-white hover:border-brand-accent/60"
                  }`}
                >
                  <Video className="w-3 h-3 text-brand-accent shrink-0" />
                  <span>{t("prompt.section.camBtnLabel")}</span>
                  <ChevronDown className={`w-3 h-3 transition-transform ${showCameraMenu ? "rotate-180" : ""}`} />
                </button>
                {showCameraMenu && (
                  <div className="absolute left-0 top-full mt-1 w-44 bg-brand-card border border-brand-border rounded-lg shadow-2xl p-1 z-40 space-y-0.5">
                    {videoCameraPresets.map((preset) => (
                      <button
                        key={preset.label}
                        type="button"
                        onClick={() => {
                          appendVideoCue(preset.cue);
                          setShowCameraMenu(false);
                        }}
                        className="w-full text-left px-2.5 py-1.5 rounded-md text-xs text-white hover:bg-brand-input hover:text-brand-accent transition-colors cursor-pointer flex items-center justify-between"
                      >
                        <span className="font-semibold">{preset.label}</span>
                      </button>
                    ))}
                  </div>
                )}
              </div>

              <button
                type="button"
                onClick={() => appendVideoCue(t("prompt.section.dialogueCue"))}
                title={t("prompt.section.dialogueBtnTitle")}
                className="inline-flex items-center gap-1 px-2 py-1 rounded-md text-[11px] font-semibold border bg-brand-input text-brand-muted border-brand-border hover:text-white hover:border-brand-accent/60 transition-all cursor-pointer leading-none"
              >
                <MessageSquare className="w-3 h-3 text-brand-accent shrink-0" />
                <span>{t("prompt.section.dialogueBtnLabel")}</span>
              </button>

              <button
                type="button"
                onClick={() => appendVideoCue(t("prompt.section.musicCue"))}
                title={t("prompt.section.musicBtnTitle")}
                className="inline-flex items-center gap-1 px-2 py-1 rounded-md text-[11px] font-semibold border bg-brand-input text-brand-muted border-brand-border hover:text-white hover:border-brand-accent/60 transition-all cursor-pointer leading-none"
              >
                <Music className="w-3 h-3 text-brand-accent shrink-0" />
                <span>{t("prompt.section.musicBtnLabel")}</span>
              </button>

              <button
                type="button"
                onClick={() => appendVideoCue(t("prompt.section.ambientCue"))}
                title={t("prompt.section.ambientBtnTitle")}
                className="inline-flex items-center gap-1 px-2 py-1 rounded-md text-[11px] font-semibold border bg-brand-input text-brand-muted border-brand-border hover:text-white hover:border-brand-accent/60 transition-all cursor-pointer leading-none"
              >
                <AudioLines className="w-3 h-3 text-brand-accent shrink-0" />
                <span>{t("prompt.section.ambientBtnLabel")}</span>
              </button>

              {isRu && (
                <button
                  type="button"
                  onMouseDown={(e) => e.preventDefault()}
                  onClick={handleToggleStressMark}
                  title={t("prompt.section.stressBtnTitle")}
                  className="inline-flex items-center gap-1 px-2 py-1 rounded-md text-[11px] font-semibold border bg-brand-input text-brand-muted border-brand-border hover:text-white hover:border-brand-accent/60 transition-all cursor-pointer leading-none"
                >
                  <span className="text-brand-accent font-extrabold text-xs leading-none">
                    {"\u0430\u0301"}
                  </span>
                  <span>{t("prompt.section.stressBtnLabel")}</span>
                </button>
              )}

              {(promptState.videoDuration ?? 5) >= 8 && (
                <button
                  type="button"
                  onClick={() => {
                    const dur = Math.round(promptState.videoDuration ?? 8);
                    const template = isRu
                      ? dur >= 14
                        ? "0–4 с: \n4–8 с: \n8–12 с: \n12–15 с: " // i18n-ignore
                        : dur >= 10
                        ? "0–3 с: \n3–7 с: \n7–10 с: " // i18n-ignore
                        : "0–3 с: \n3–6 с: \n6–8 с: " // i18n-ignore
                      : dur >= 14
                      ? "0–4s: \n4–8s: \n8–12s: \n12–15s: "
                      : dur >= 10
                      ? "0–3s: \n3–7s: \n7–10s: "
                      : "0–3s: \n3–6s: \n6–8s: ";
                    const cur = promptState.userPrompt.trim();
                    const nextText = cur ? `${cur}\n${template}` : template;
                    onPromptStateChange((prev) => ({ ...prev, userPrompt: nextText }));
                  }}
                  title={t("prompt.section.bySecTitle")}
                  className="inline-flex items-center gap-1 px-2 py-1 rounded-md text-[11px] font-semibold border bg-brand-input text-brand-muted border-brand-border hover:text-white hover:border-brand-accent/60 transition-all cursor-pointer leading-none"
                >
                  <Clock className="w-3 h-3 text-brand-accent" />
                  <span>{t("prompt.section.bySecLabel")}</span>
                </button>
              )}
            </div>
          )}

          {/* Quick Edit Preset Chips (compact 1-row bar above prompt) */}
          {isEditMode &&
            ideogramEditSubMode !== "text_edit" &&
            ideogramEditSubMode !== "outpaint" && (
            <div className="flex flex-wrap items-center gap-1 pb-0.5">
              {editPresetChips
                .filter((chip) => {
                  if (chip.id === "outpaint") return false;
                  if (
                    (promptState.imageBaseModel || "base") === "ideogram46" &&
                    ideogramEditSubMode === "edit_box" &&
                    chip.id === "change_bg"
                  ) {
                    return false;
                  }
                  return true;
                })
                .map((chip) => {
                const isActive = editPreset === chip.id;
                return (
                  <button
                    key={chip.id}
                    type="button"
                    aria-pressed={isActive}
                    onClick={() => handleSelectEditPreset(chip.id)}
                    title={t(chip.tooltip as any)}
                    className={`px-2 py-1 rounded-md text-[11px] font-semibold border transition-all cursor-pointer leading-none ${
                      isActive
                        ? "bg-brand-accent text-black font-bold border-brand-accent shadow-sm"
                        : "bg-brand-input text-brand-muted border-brand-border hover:text-white hover:border-brand-muted"
                    }`}
                  >
                    {t(chip.label as any)}
                  </button>
                );
              })}
            </div>
          )}

          {/* Smart Presets catalog picker + active preset settings (dedicated «Пресеты» tab) */}
          {isPresetsMode && (
            <div className="space-y-2.5">
              {onActivePresetKindChange && (
                <PresetCatalogPicker
                  activePreset={activePresetKind}
                  onSelectPreset={onActivePresetKindChange}
                  disabled={isAnyBusy}
                />
              )}

              {isAdonisPresetMode ? (
                <AdonisRestorePanel
                  isInstalled={isAdonisInstalled}
                  isInstalling={isInstallingAdonis}
                  installProgress={adonisInstallProgress}
                  onInstall={() => onInstallAdonis?.()}
                  settings={adonisSettings}
                  onChange={(next) => onAdonisSettingsChange?.(next)}
                  sourceDims={presetSourceDims}
                  gpuVramGb={gpuVramGb ?? 12}
                  disabled={isAnyBusy}
                />
              ) : (
                <>
                  <PresetOptionsPanel
                    activePreset={activePresetKind}
                    options={smartPresetOptions}
                    onOptionsChange={(patch) => onSmartPresetOptionsChange?.(patch)}
                    pixelSettings={pixelArtSettings}
                    onPixelSettingsChange={(patch) => onPixelArtSettingsChange?.(patch)}
                    isHumanParserInstalled={isHumanParserInstalled}
                    onRequestInstallHumanParser={onRequestInstallHumanParser}
                    isInstallingHumanParser={isInstallingHumanParser}
                    disabled={isAnyBusy}
                  />
                  {!isPixelArtPresetMode && onApplyEditSmartPreset && (
                    <EditSmartPresetBar
                      presets={editSmartPresets}
                      activePresetId={activePresetKind}
                      hasBaseImage={hasPresetBaseImage}
                      hasEditMask={false}
                      currentEngine={promptState.imageBaseModel ?? "base"}
                      isBusy={isApplyingSmartPreset}
                      isGenerating={isAnyBusy}
                      appliedInfo={appliedSmartPreset}
                      canUndo={canUndoSmartPreset}
                      errorText={smartPresetError}
                      onApplyPreset={onApplyEditSmartPreset}
                      onUndo={() => onUndoEditSmartPreset?.()}
                      editTextMode={editTextMode}
                      onEditTextModeChange={(m) => onEditTextModeChange?.(m)}
                      onOpenLoraCatalog={onOpenLoraCatalog}
                      onDismissError={onDismissSmartPresetError}
                    />
                  )}
                </>
              )}
            </div>
          )}

          {/* Image-to-Prompt bar (Image Text-to-Image and Reference-to-Image tabs) */}
          {(isTxt2ImgMode || isRef2ImgMode) && (
            <div className="space-y-1.5">
              <div className="flex items-center gap-2">
                <input
                  ref={extractFileInputRef}
                  type="file"
                  accept="image/png,image/jpeg,image/webp"
                  className="hidden"
                  onChange={(e) => {
                    const file = e.target.files?.[0];
                    if (file) {
                      onSelectExtractImageDisk?.(file);
                    }
                    e.target.value = "";
                  }}
                />

                {/* Compact thumbnail with large floating hover preview (placed first when loaded) */}
                {extractSourceImage && (
                  <div
                    className="relative group w-8 h-8 rounded-md border border-brand-accent/70 bg-black shrink-0"
                    onMouseEnter={(e) => {
                      const rect = e.currentTarget.getBoundingClientRect();
                      setExtractPreviewPos({
                        top: rect.bottom + 8,
                        left: Math.min(rect.left, window.innerWidth - 320),
                      });
                    }}
                    onMouseLeave={() => setExtractPreviewPos(null)}
                  >
                    <img
                      src={convertFileSrc(extractSourceImage)}
                      alt={t("prompt.section.selectedPhotoAlt")}
                      className="w-full h-full object-cover rounded-[5px] cursor-zoom-in"
                    />
                    <button
                      type="button"
                      disabled={isExtractingPrompt}
                      onClick={(e) => {
                        e.stopPropagation();
                        setExtractPreviewPos(null);
                        onClearExtractImage?.();
                      }}
                      title={t("prompt.section.removeSelectedImgTitle")}
                      className="absolute -top-1.5 -right-1.5 w-4 h-4 rounded-full bg-brand-card border border-brand-border hover:border-rose-500 hover:bg-rose-600 text-white flex items-center justify-center shadow-md transition-colors cursor-pointer z-10"
                    >
                      <X className="w-2.5 h-2.5" />
                    </button>

                    {extractPreviewPos && (
                      <div
                        style={{
                          top: `${extractPreviewPos.top}px`,
                          left: `${extractPreviewPos.left}px`,
                        }}
                        className="fixed z-50 pointer-events-none p-2 bg-brand-card border border-brand-accent/70 rounded-xl shadow-2xl animate-in fade-in zoom-in-95 duration-150"
                      >
                        <img
                          src={convertFileSrc(extractSourceImage)}
                          alt={t("prompt.section.previewSelectedImgAlt")}
                          className="max-w-[280px] max-h-[280px] rounded-lg object-contain bg-black block"
                        />
                      </div>
                    )}
                  </div>
                )}

                {/* Button 1: Upload / Pick / Replace image */}
                <div className="relative flex-1" ref={extractSourceMenuRef}>
                  <button
                    type="button"
                    disabled={isExtractingPrompt}
                    onClick={() => setShowExtractSourceMenu((v) => !v)}
                    title={t("prompt.section.uploadImgTitle")}
                    className={`w-full flex items-center justify-center gap-1.5 px-2.5 py-1.5 rounded-lg text-[11px] font-bold uppercase tracking-wide border transition-all cursor-pointer disabled:opacity-50 disabled:cursor-not-allowed ${
                      extractSourceImage
                        ? "bg-brand-input/90 border-brand-border text-white hover:border-brand-accent"
                        : "bg-brand-input border-brand-border text-brand-muted hover:text-white hover:border-brand-accent/60"
                    }`}
                  >
                    <ImagePlus className="w-3.5 h-3.5 text-brand-accent shrink-0" />
                    <span className="truncate">
                      {extractSourceImage ? t("prompt.section.replaceBtn") : t("prompt.section.uploadImgBtn")}
                    </span>
                  </button>

                  {showExtractSourceMenu && (
                    <div className="absolute left-0 top-full mt-1.5 w-full min-w-[190px] bg-brand-card border border-brand-border rounded-lg shadow-2xl p-1 z-40 space-y-0.5">
                      <button
                        type="button"
                        onClick={async () => {
                          setShowExtractSourceMenu(false);
                          if (isTauri()) {
                            const picked = await pickImageFile();
                            if (picked) {
                              onSelectExtractImagePath?.(picked);
                            }
                            return;
                          }
                          extractFileInputRef.current?.click();
                        }}
                        className="w-full flex items-center gap-2 px-2.5 py-1.5 rounded-md text-xs text-white hover:bg-brand-input hover:text-brand-accent transition-colors text-left cursor-pointer"
                      >
                        <FolderOpen className="w-3.5 h-3.5 text-brand-accent shrink-0" />
                        <span>{t("prompt.section.loadFromDisk")}</span>
                      </button>
                      <button
                        type="button"
                        onClick={() => {
                          setShowExtractSourceMenu(false);
                          onOpenExtractImageGallery?.();
                        }}
                        className="w-full flex items-center gap-2 px-2.5 py-1.5 rounded-md text-xs text-white hover:bg-brand-input hover:text-brand-accent transition-colors text-left cursor-pointer"
                      >
                        <ImageIcon className="w-3.5 h-3.5 text-brand-accent shrink-0" />
                        <span>{t("prompt.section.pickFromGallery")}</span>
                      </button>
                    </div>
                  )}
                </div>

                {/* Button 2: Extract prompt via local AI Vision agent */}
                <button
                  type="button"
                  disabled={
                    !extractSourceImage ||
                    isExtractingPrompt ||
                    isAnyBusy
                  }
                  onClick={() => onExtractPromptFromImage?.()}
                  title={
                    isOtherGenerationBusy
                      ? t("prompt.section.busyWaitTitle")
                      : extractSourceImage
                      ? t("prompt.section.extractImgReadyTitle")
                      : t("prompt.section.extractImgNeedTitle")
                  }
                  className={`flex-1 flex items-center justify-center gap-1.5 px-2.5 py-1.5 rounded-lg text-[11px] font-bold uppercase tracking-wide border transition-all ${
                    extractSourceImage && !isExtractingPrompt && !isAnyBusy
                      ? "bg-brand-accent/15 border-brand-accent/60 text-brand-accent hover:bg-brand-accent hover:text-black cursor-pointer"
                      : "bg-brand-input/50 border-brand-border/60 text-brand-muted/60 cursor-not-allowed"
                  }`}
                >
                  {isExtractingPrompt ? (
                    <>
                      <Loader2 className="w-3.5 h-3.5 animate-spin shrink-0" />
                      <span className="truncate">{t("prompt.section.extractingBtn")}</span>
                    </>
                  ) : (
                    <>
                      <Eye className="w-3.5 h-3.5 shrink-0" />
                      <span className="truncate">{t("prompt.section.extractPromptBtn")}</span>
                    </>
                  )}
                </button>
                {isTxt2ImgMode && onOpenCivitaiExplorer && (
                  <button
                    type="button"
                    disabled={isAnyBusy}
                    onClick={onOpenCivitaiExplorer}
                    title={t("prompt.section.civitaiPhotoTitle")}
                    className="shrink-0 flex items-center justify-center gap-1.5 px-2.5 py-1.5 rounded-lg bg-brand-input hover:bg-brand-border border border-brand-border hover:border-brand-accent/60 text-[11px] font-bold uppercase tracking-wide text-white transition-colors cursor-pointer disabled:opacity-45 disabled:cursor-not-allowed"
                  >
                    <Compass className="w-3.5 h-3.5 text-brand-accent shrink-0" />
                    <span>Civitai</span>
                  </button>
                )}
              </div>

              {extractPromptError && (
                <div className="flex items-start gap-1.5 px-2.5 py-1.5 rounded-md bg-rose-950/50 border border-rose-500/40 text-[11px] text-rose-200">
                  <AlertCircle className="w-3.5 h-3.5 text-rose-400 shrink-0 mt-0.5" />
                  <span className="flex-1 break-words">{extractPromptError}</span>
                </div>
              )}
            </div>
          )}

          {/* Video-to-Prompt + Civitai Prompt Explorer bar on Video generation tabs */}
          {section === "videos" && (
            <div className="rounded-lg border border-brand-border/80 bg-brand-card/70 p-2 flex items-center gap-1.5">
              <button
                type="button"
                disabled={isAnyBusy}
                onClick={() => onOpenVideoToPrompt?.()}
                title={
                  isOtherGenerationBusy
                    ? t("prompt.section.busyWaitTitle")
                    : t("prompt.section.v2pTitle")
                }
                className="flex-1 min-w-0 flex items-center justify-between gap-2 px-2.5 py-1.5 rounded-lg bg-brand-accent/10 hover:bg-brand-accent hover:text-[var(--brand-on-accent)] border border-brand-accent/45 text-brand-accent text-[11px] font-bold uppercase tracking-wide transition-colors cursor-pointer disabled:opacity-40 disabled:cursor-not-allowed group"
              >
                <span className="flex items-center gap-1.5 min-w-0">
                  <Film className="w-3.5 h-3.5 shrink-0" />
                  <span className="truncate">{t("prompt.section.v2pBtn")}</span>
                </span>
                <span className="text-[10px] font-medium normal-case px-1.5 py-0.5 rounded bg-brand-surface/80 group-hover:bg-black/15 text-brand-muted group-hover:text-[var(--brand-on-accent)] shrink-0">
                  {isWhisperInstalled ? t("prompt.section.v2pWhisperBadge") : "VLM"}
                </span>
              </button>
              {videoTab === "txt2vid" && onOpenCivitaiExplorer && (
                <button
                  type="button"
                  disabled={isAnyBusy}
                  onClick={onOpenCivitaiExplorer}
                  title={t("prompt.section.civitaiVideoTitle")}
                  className="shrink-0 flex items-center justify-center gap-1.5 px-2.5 py-1.5 rounded-lg bg-brand-input hover:bg-brand-border border border-brand-border hover:border-brand-accent/60 text-[11px] font-bold uppercase tracking-wide text-white transition-colors cursor-pointer disabled:opacity-45 disabled:cursor-not-allowed"
                >
                  <Compass className="w-3.5 h-3.5 text-brand-accent shrink-0" />
                  <span>Civitai</span>
                </button>
              )}
            </div>
          )}

          {!isPixelArtPresetMode && isAdonisPresetMode && (
            <div className="flex items-center justify-between pt-0.5">
              <span className="text-[11px] font-semibold text-brand-muted">
                {t("prompt.section.extraWishLabel")}<span className="font-normal opacity-75">{t("prompt.section.optionalTag")}</span>
              </span>
            </div>
          )}

          {!isPixelArtPresetMode && (
          <textarea
            ref={userPromptRef}
            value={promptState.userPrompt}
            onChange={(e) => {
              const val = e.target.value;
              if (val) userUndoRef.current = null;
              onPromptStateChange((prev) => ({ ...prev, userPrompt: val }));
            }}
            onKeyDown={(e) => {
              if ((e.ctrlKey || e.metaKey) && !e.shiftKey && e.key.toLowerCase() === "z") {
                if (!promptState.userPrompt && userUndoRef.current) {
                  e.preventDefault();
                  const restored = userUndoRef.current;
                  userUndoRef.current = null;
                  onPromptStateChange((prev) => ({ ...prev, userPrompt: restored }));
                }
              }
            }}
            onMouseUp={(e) => {
              if (isAdonisPresetMode) return;
              const h = e.currentTarget.offsetHeight;
              if (h >= 72 && h <= 420 && h !== userPromptHeight) {
                setUserPromptHeight(h);
                writeStoredSize(LAYOUT_STORAGE_KEYS.userPromptHeight, h);
              }
            }}
            style={{ height: isAdonisPresetMode ? "68px" : `${userPromptHeight}px` }}
            placeholder={promptPlaceholder}
            className={`w-full bg-brand-input border border-brand-border rounded-lg p-3 text-xs text-white placeholder-brand-muted focus:outline-none focus:border-brand-accent transition-colors resize-y leading-relaxed ${
              isAdonisPresetMode ? "min-h-[56px] max-h-[160px]" : "min-h-[72px] max-h-[420px]"
            }`}
          />
          )}

          {/* P0.9: Gentle inline negation detector for Video prompts (MiniMax H3 has no negative prompt) */}
          {!isImagesSection &&
            /(?:^|[\s,.;:!?])(без\s+[а-яёa-z]{3,}|никаких\s+[а-яёa-z]{3,}|without\s+[a-z]{3,}|no\s+(?:glasses|hat|text|music|cuts|people|crowd|watermark|subtitles|background|sound|speech|dialogue))/i.test( // i18n-ignore
              promptState.userPrompt
            ) && (
              <div className="flex items-start gap-1.5 px-2.5 py-1.5 rounded-lg bg-brand-input/70 border border-amber-500/35 text-[11px] text-brand-muted leading-snug">
                <AlertTriangle className="w-3.5 h-3.5 text-amber-400 shrink-0 mt-0.5" />
                <span>
                  {t("prompt.section.videoNegWarning")}
                </span>
              </div>
            )}

          {/* Compact @Character chips (Ref2Img / Edit / Ref2VA) */}
          {((isImagesSection && (isRef2ImgMode || isEditMode)) ||
            (!isImagesSection && videoTab === "ref2vid")) && (
            <div className="flex flex-wrap items-center gap-1.5 pt-0.5">
              <span className="inline-flex items-center gap-1 text-[11px] text-brand-muted">
                <Users className="w-3.5 h-3.5 text-brand-accent" />
                <span>{t("prompt.section.charsLabel")}</span>
              </span>
              {characters.slice(0, 6).map((ch) => (
                <button
                  key={ch.id || ch.handle}
                  type="button"
                  onClick={() => handleInsertCharacter(ch)}
                  title={`${ch.display_name || ch.handle}: ${
                    ch.description_ru?.trim() || ch.description_en?.trim() || t("prompt.section.charDefaultDesc")
                  }${ch.image_path ? t("prompt.section.charAttachHint") : ""}`}
                  className="inline-flex items-center gap-1.5 pl-1 pr-2 py-0.5 rounded-md bg-brand-input hover:bg-brand-accent/15 border border-brand-border hover:border-brand-accent/60 text-[11px] text-white hover:text-brand-accent font-mono font-bold transition-colors cursor-pointer"
                >
                  {ch.image_path ? (
                    <img
                      src={convertFileSrc(ch.image_path)}
                      alt={ch.handle}
                      className="w-4 h-4 rounded-sm object-cover bg-black shrink-0"
                    />
                  ) : (
                    <Users className="w-3 h-3 text-brand-accent ml-0.5 shrink-0" />
                  )}
                  <span>@{ch.handle}</span>
                </button>
              ))}
              {onOpenCharacterManager && (
                <button
                  type="button"
                  onClick={onOpenCharacterManager}
                  title={t("prompt.section.charManagerTitle")}
                  className="inline-flex items-center gap-1 px-2 py-0.5 rounded-md bg-brand-input/70 hover:bg-brand-border border border-brand-border text-brand-muted hover:text-white text-[11px] font-semibold transition-colors cursor-pointer"
                >
                  <span>{characters.length > 0 ? t("prompt.section.charAllBtn") : t("prompt.section.charManagerBtn")}</span>
                </button>
              )}
            </div>
          )}
        </div>

        {/* 2. Mode-specific Action Controls */}
        {isCharSheetMode ? (
          <div className="bg-brand-input/30 p-3 rounded-lg border border-brand-border">
            <p className="text-[11px] text-brand-muted leading-relaxed">
              {t("prompt.section.charsheetHint")}
            </p>
          </div>
        ) : isUtilityPresetMode ? null : (
        <div className="space-y-2.5">
        <div className="grid grid-cols-2 gap-2">
          <div className="relative" ref={enhanceMenuRef}>
            {showEnhanceMenu && !promptState.isEnhancing && (
              <div
                role="menu"
                aria-label={t("prompt.section.enhanceMenuAria")}
                className="absolute bottom-full left-0 mb-2 w-[272px] bg-brand-card border border-brand-border rounded-xl shadow-[0_12px_32px_rgba(0,0,0,0.75)] p-1.5 z-50 space-y-1"
              >
                <div className="px-2 py-1 text-[10px] font-semibold uppercase tracking-wider text-brand-muted">
                  {t("prompt.section.enhanceMenuHeader")}
                </div>
                {(
                  [
                    {
                      id: "strict" as const,
                      label: t("prompt.section.enhancePrecise"),
                      badge: "T 0.20",
                      desc: isEditMode
                        ? t("prompt.section.enhancePreciseEdit")
                        : t("prompt.section.enhancePreciseDefault"),
                      icon: Target,
                    },
                    {
                      id: "balanced" as const,
                      label: t("prompt.section.enhanceBalance"),
                      badge: "T 0.35",
                      desc: t("prompt.section.enhanceBalanceDesc"),
                      icon: Sliders,
                    },
                    {
                      id: "creative" as const,
                      label: t("prompt.section.enhanceCreative"),
                      badge: "T 0.65",
                      desc: t("prompt.section.enhanceCreativeDesc"),
                      icon: Sparkles,
                    },
                  ] as const
                ).map((opt) => {
                  const Icon = opt.icon;
                  const defaultTemp = isEditMode ? "strict" : "balanced";
                  const isActive = (promptState.enhanceTemperatureMode || defaultTemp) === opt.id;
                  return (
                    <button
                      key={opt.id}
                      type="button"
                      role="menuitem"
                      onClick={() => handleSelectEnhanceMode(opt.id)}
                      className={`w-full text-left flex items-start gap-2.5 px-2.5 py-2 rounded-lg border transition-colors cursor-pointer ${
                        isActive
                          ? "bg-brand-accent/15 border-brand-accent/60 text-white"
                          : "bg-transparent border-transparent hover:bg-brand-input hover:border-brand-border text-white/90"
                      }`}
                    >
                      <Icon
                        className={`w-3.5 h-3.5 mt-0.5 shrink-0 ${
                          isActive ? "text-brand-accent" : "text-brand-muted"
                        }`}
                      />
                      <div className="min-w-0 flex-1">
                        <div className="flex items-center justify-between gap-2">
                          <span className="text-xs font-semibold leading-none">{opt.label}</span>
                          <span
                            className={`text-[10px] font-mono px-1.5 py-0.5 rounded ${
                              isActive
                                ? "bg-brand-accent/20 text-brand-accent"
                                : "bg-brand-input text-brand-muted"
                            }`}
                          >
                            {opt.badge}
                          </span>
                        </div>
                        <p className="text-[10px] text-brand-muted leading-snug mt-1">
                          {opt.desc}
                        </p>
                      </div>
                    </button>
                  );
                })}
              </div>
            )}

            <button
              type="button"
              onClick={handleEnhanceClick}
              disabled={isAnyBusy || !promptState.userPrompt.trim()}
              aria-expanded={showEnhanceMenu}
              aria-haspopup="menu"
              className="w-full flex items-center justify-center space-x-1.5 px-3 py-2 bg-brand-input hover:bg-brand-accent/15 text-brand-accent border border-brand-accent/50 text-xs font-semibold rounded-lg transition-colors disabled:opacity-45 disabled:cursor-not-allowed cursor-pointer"
              title={
                isOtherGenerationBusy
                  ? t("prompt.section.busyWaitTitle")
                  : t("prompt.section.enhanceBtnTitle")
              }
            >
              {promptState.isEnhancing ? (
                <>
                  <Loader2 className="w-3.5 h-3.5 animate-spin shrink-0" />
                  <span>{t("prompt.section.enhancingBtn")}</span>
                </>
              ) : (
                <>
                  <Sparkles className="w-3.5 h-3.5 shrink-0" />
                  <span>{t("prompt.section.enhanceBtn")}</span>
                  <ChevronUp
                    className={`w-3 h-3 shrink-0 transition-transform ${
                      showEnhanceMenu ? "rotate-180" : ""
                    }`}
                  />
                </>
              )}
            </button>
          </div>

          <button
            type="button"
            onClick={onSendDirect}
            disabled={
              isAnyBusy ||
              !promptState.userPrompt.trim() ||
              !isComfyReady ||
              (isEditMode && !hasEditBaseImage) ||
              missingRequiredVideoFrames
            }
            className="flex items-center justify-center space-x-1.5 px-3 py-2 bg-brand-input hover:bg-brand-border text-white/90 text-xs font-medium rounded-lg border border-brand-border transition-colors disabled:opacity-45 disabled:cursor-not-allowed cursor-pointer"
            title={
              isOtherGenerationBusy
                ? t("prompt.section.busyWaitTitle")
                : t("prompt.section.directBtnTitle")
            }
          >
            <Play className="w-3.5 h-3.5 text-brand-muted shrink-0" />
            <span>{t("prompt.section.directBtn")}</span>
          </button>
        </div>

        {/* Live AI Agent Pulse (tokens, speed, elapsed time) */}
        {promptState.isEnhancing && (() => {
          const sec = aiAgentProgress ? Math.max(0, Math.floor(aiAgentProgress.elapsed_ms / 1000)) : 0;
          const mmss = `${Math.floor(sec / 60)}:${(sec % 60).toString().padStart(2, "0")}`;
          return (
            <div className="px-2.5 py-1.5 rounded-lg bg-brand-input/60 border border-brand-accent/40 space-y-1">
              <div className="flex items-center justify-between gap-2 text-[10px]">
                <span className="font-semibold text-brand-text truncate flex items-center gap-1.5">
                  <Loader2 className="w-3 h-3 animate-spin text-brand-accent shrink-0" />
                  <span>{aiAgentProgress?.stage || t("prompt.section.agentPulseWorking")}</span>
                </span>
                <span className="font-mono text-brand-muted shrink-0 tabular-nums">
                  {aiAgentProgress && aiAgentProgress.tokens > 0 ? (
                    <>
                      <span className="text-brand-accent font-semibold">
                        {t("prompt.section.agentPulseTokens", { tokens: aiAgentProgress.tokens })}
                      </span>
                      {" · "}
                      {t("prompt.section.agentPulseSpeed", { tps: aiAgentProgress.tokens_per_sec.toFixed(1) })}
                      {" · "}
                    </>
                  ) : null}
                  {mmss}
                </span>
              </div>
              <div className="h-0.5 w-full rounded-full bg-brand-border overflow-hidden">
                <div className="h-full w-1/3 rounded-full bg-brand-accent animate-pulse" />
              </div>
            </div>
          );
        })()}

        {/* Compact Extra References Row (Edit mode: up to 3 extra images — Фото 2..4) */}
        {isEditMode &&
          ideogramEditSubMode !== "text_edit" &&
          ideogramEditSubMode !== "outpaint" && (
          <div className="flex items-center justify-between gap-2 px-2.5 py-1.5 rounded-lg bg-brand-input/40 border border-brand-border">
            <input
              ref={editRefFileInputRef}
              type="file"
              accept="image/png,image/jpeg,image/webp"
              className="hidden"
              onChange={async (e) => {
                const file = e.target.files?.[0];
                e.target.value = "";
                if (!file) return;
                try {
                  const dataUrl = await readImageFileAsDataUrl(file);
                  handleSetEditRefSlot(editRefTargetSlotRef.current, dataUrl);
                } catch (err) {
                  console.warn(t("prompt.section.extraPhotoLoadErr"), err);
                }
              }}
            />

            <div className="min-w-0 flex-1">
              <div className="text-[11px] font-bold text-white leading-tight truncate">
                {t("prompt.section.extraPhotosLabel")}<span className="text-brand-muted font-normal">{t("prompt.section.extraPhotosMax")}</span>
              </div>
              <div className="text-[10px] text-brand-muted leading-tight truncate">
                {t("prompt.section.extraPhotosHint")}
              </div>
            </div>

            <div className="flex items-center gap-1.5 shrink-0" ref={editRefMenuRef}>
              {[0, 1, 2].map((slotIdx) => {
                const src = editRefImages[slotIdx] || "";
                const mode: RefSlotProcessMode = editRefModes[slotIdx] || "as_is";
                const cutoutSrc = editRefCutouts.previews[slotIdx];
                const fallbackMsg = editRefCutouts.fallbacks[slotIdx];
                const isSlotBusy = Boolean(editRefCutouts.busySlots[slotIdx]);
                const displaySrc = cutoutSrc || (src ? convertFileSrc(src) : "");
                const label = t("prompt.section.photoNum", { n: slotIdx + 2 });
                const isMenuOpen = activeEditRefMenu === slotIdx;
                return (
                  <div key={slotIdx} className="relative">
                    {src ? (
                      <div
                        className={`relative w-9 h-9 rounded-md border border-brand-accent/70 cursor-pointer group ${
                          cutoutSrc ? "xaxix-checkerboard" : "bg-brand-black"
                        }`}
                        onClick={() => setActiveEditRefMenu(isMenuOpen ? null : slotIdx)}
                        onMouseEnter={(e) => {
                          const rect = e.currentTarget.getBoundingClientRect();
                          setEditRefPreview({
                            src: displaySrc,
                            top: rect.bottom + 8,
                            left: Math.min(rect.left, window.innerWidth - 300),
                            mode,
                            isCutout: Boolean(cutoutSrc),
                            fallback: fallbackMsg,
                          });
                        }}
                        onMouseLeave={() => setEditRefPreview(null)}
                        title={
                          fallbackMsg
                            ? `${label} — ${fallbackMsg}`
                            : t("prompt.section.extraPhotoEditTitle", { label })
                        }
                      >
                        <img
                          src={displaySrc}
                          alt={label}
                          className={`w-full h-full rounded-[5px] ${
                            cutoutSrc ? "object-contain" : "object-cover"
                          }`}
                        />
                        {isSlotBusy && (
                          <div className="absolute inset-0 rounded-[5px] bg-black/65 flex items-center justify-center">
                            <Loader2 className="w-3.5 h-3.5 animate-spin text-brand-accent" />
                          </div>
                        )}
                        {!isSlotBusy && fallbackMsg && (
                          <span
                            className="pointer-events-none absolute -top-1.5 -left-1.5 w-3.5 h-3.5 rounded-full bg-black/85 text-amber-300 border border-amber-400/70 flex items-center justify-center shadow"
                            title={fallbackMsg}
                          >
                            <AlertCircle className="w-2.5 h-2.5" />
                          </span>
                        )}
                        {!isSlotBusy && !fallbackMsg && mode !== "as_is" && cutoutSrc && (
                          <span
                            className="pointer-events-none absolute -top-1.5 -left-1.5 w-3.5 h-3.5 rounded-full bg-brand-accent text-black flex items-center justify-center shadow"
                            title={mode === "clothes_only" ? t("prompt.section.modeClothesOnly") : t("prompt.section.modeRemoveBg")}
                          >
                            {mode === "clothes_only" ? (
                              <Shirt className="w-2.5 h-2.5" />
                            ) : (
                              <Scissors className="w-2.5 h-2.5" />
                            )}
                          </span>
                        )}
                        <span className="pointer-events-none absolute bottom-0 left-0 right-0 bg-black/80 text-[8px] font-bold text-center text-white leading-tight rounded-b-[4px]">
                          {t("prompt.section.photoShort", { n: slotIdx + 2 })}
                        </span>
                        <button
                          type="button"
                          onClick={(e) => {
                            e.stopPropagation();
                            setEditRefPreview(null);
                            setActiveEditRefMenu(null);
                            handleRemoveEditRefSlot(slotIdx);
                            if (onEditRefModesChange) {
                              const nextModes = [...editRefModes];
                              nextModes[slotIdx] = "as_is";
                              onEditRefModesChange(nextModes);
                            }
                          }}
                          title={t("prompt.section.removeLabelTitle", { label })}
                          aria-label={t("prompt.section.removeLabelTitle", { label })}
                          className="absolute -top-1.5 -right-1.5 w-4 h-4 rounded-full bg-brand-card border border-brand-border hover:border-rose-500 hover:bg-rose-600 text-white flex items-center justify-center shadow-md transition-colors cursor-pointer z-10"
                        >
                          <X className="w-2.5 h-2.5" />
                        </button>
                      </div>
                    ) : (
                      <button
                        type="button"
                        onClick={() => setActiveEditRefMenu(isMenuOpen ? null : slotIdx)}
                        title={t("prompt.section.addLabelTitle", { label })}
                        className={`w-9 h-9 rounded-md border border-dashed flex flex-col items-center justify-center gap-0.5 transition-colors cursor-pointer ${
                          isMenuOpen
                            ? "border-brand-accent bg-brand-accent/15 text-brand-accent"
                            : "border-brand-border bg-brand-input/70 text-brand-muted hover:text-white hover:border-brand-accent/60"
                        }`}
                      >
                        <Plus className="w-3 h-3" />
                        <span className="text-[8px] font-bold leading-none">{t("prompt.section.photoShort", { n: slotIdx + 2 })}</span>
                      </button>
                    )}

                    {isMenuOpen && (
                      <div className="absolute right-0 top-full mt-1.5 w-52 bg-brand-card border border-brand-border rounded-xl shadow-2xl p-1.5 z-50 space-y-1">
                        <div className="px-2 py-0.5 text-[10px] font-bold text-brand-accent uppercase">
                          {label}
                        </div>
                        {src && onEditRefModesChange && (
                          <div className="space-y-0.5 pb-1 border-b border-brand-border">
                            <div className="px-2 text-[9px] font-bold uppercase tracking-wider text-brand-muted">
                              {t("prompt.section.photoProcessing")}
                            </div>
                            {(
                              [
                                { id: "as_is" as RefSlotProcessMode, label: t("prompt.section.modeAsIs") },
                                { id: "clothes_only" as RefSlotProcessMode, label: t("prompt.section.modeClothesOnly") },
                                { id: "remove_bg" as RefSlotProcessMode, label: t("prompt.section.modeRemoveBg") },
                              ] as const
                            ).map((opt) => {
                              const needsDownload =
                                opt.id !== "as_is" && !isHumanParserInstalled;
                              const isActive = mode === opt.id && !needsDownload;
                              return (
                                <button
                                  key={opt.id}
                                  type="button"
                                  disabled={isGlobalBusy || promptState.isGenerating}
                                  onClick={() => {
                                    setActiveEditRefMenu(null);
                                    if (needsDownload) {
                                      onRequestDownloadHumanParser?.();
                                    } else {
                                      const nextModes: RefSlotProcessMode[] = [
                                        editRefModes[0] || "as_is",
                                        editRefModes[1] || "as_is",
                                        editRefModes[2] || "as_is",
                                      ];
                                      nextModes[slotIdx] = opt.id;
                                      onEditRefModesChange(nextModes);
                                    }
                                  }}
                                  className={`w-full flex items-center justify-between gap-2 px-2 py-1 rounded-md text-[11px] font-semibold transition-colors disabled:opacity-45 disabled:cursor-not-allowed cursor-pointer ${
                                    isActive
                                      ? "bg-brand-accent text-black font-bold"
                                      : "text-white hover:bg-brand-input"
                                  }`}
                                >
                                  <span>{opt.label}</span>
                                  {needsDownload ? (
                                    <span className="text-[9px] px-1 py-0.5 rounded bg-brand-accent/15 text-brand-accent border border-brand-accent/30 flex items-center gap-0.5">
                                      <Download className="w-2.5 h-2.5" />
                                      {t("prompt.section.downloadBtn")}
                                    </span>
                                  ) : isActive ? (
                                    <Check className="w-3 h-3 stroke-[3]" />
                                  ) : null}
                                </button>
                              );
                            })}
                          </div>
                        )}
                        <button
                          type="button"
                          onClick={async () => {
                            setActiveEditRefMenu(null);
                            editRefTargetSlotRef.current = slotIdx;
                            if (isTauri()) {
                              const picked = await pickImageFile();
                              if (picked) {
                                handleSetEditRefSlot(slotIdx, picked);
                              }
                              return;
                            }
                            editRefFileInputRef.current?.click();
                          }}
                          className="w-full flex items-center gap-2 px-2 py-1.5 rounded-md text-xs text-white hover:bg-brand-input hover:text-brand-accent transition-colors text-left cursor-pointer"
                        >
                          <FolderOpen className="w-3.5 h-3.5 text-brand-accent shrink-0" />
                          <span>{src ? t("prompt.section.replaceFromDisk") : t("prompt.section.fromDisk")}</span>
                        </button>
                        {onOpenEditRefGallery && (
                          <button
                            type="button"
                            onClick={() => {
                              setActiveEditRefMenu(null);
                              onOpenEditRefGallery(slotIdx);
                            }}
                            className="w-full flex items-center gap-2 px-2 py-1.5 rounded-md text-xs text-white hover:bg-brand-input hover:text-brand-accent transition-colors text-left cursor-pointer"
                          >
                            <ImageIcon className="w-3.5 h-3.5 text-brand-accent shrink-0" />
                            <span>{src ? t("prompt.section.replaceFromGallery") : t("prompt.section.fromGallery")}</span>
                          </button>
                        )}
                      </div>
                    )}
                  </div>
                );
              })}
            </div>

            {editRefPreview && (
              <div
                style={{
                  top: `${editRefPreview.top}px`,
                  left: `${editRefPreview.left}px`,
                }}
                className="fixed z-50 pointer-events-none p-2 bg-brand-card border border-brand-accent/70 rounded-xl shadow-2xl space-y-1.5"
              >
                <div
                  className={`rounded-lg overflow-hidden ${
                    editRefPreview.isCutout ? "xaxix-checkerboard" : "bg-brand-black"
                  }`}
                >
                  <img
                    src={editRefPreview.src}
                    alt={t("prompt.section.extraPreviewAlt")}
                    className="max-w-[260px] max-h-[260px] object-contain block"
                  />
                </div>
                {editRefPreview.fallback ? (
                  <div className="text-[10px] text-amber-400 font-medium max-w-[260px] leading-snug">
                    {editRefPreview.fallback}
                  </div>
                ) : editRefPreview.mode && editRefPreview.mode !== "as_is" ? (
                  <div className="text-[10px] text-brand-muted font-semibold">
                    {t("prompt.section.modePrefix")} {editRefPreview.mode === "clothes_only" ? t("prompt.section.modeClothesOnly") : t("prompt.section.modeRemoveBg")}
                  </div>
                ) : null}
              </div>
            )}
          </div>
        )}
        </div>
        )}

        {/* Inline Dismissible LLM Error Banner */}
        {promptState.enhanceError && (
          <div
            role="alert"
            className="flex items-start gap-2.5 p-3 rounded-lg bg-rose-950/60 border border-rose-500/60 text-xs"
          >
            <AlertCircle className="w-4 h-4 text-rose-400 shrink-0 mt-0.5" />
            <div className="flex-1 min-w-0 space-y-1">
              <div className="font-bold text-rose-400">
                {t("prompt.section.llamaErrHeader")}
              </div>
              <p className="text-rose-100 leading-relaxed whitespace-pre-wrap break-words">
                {promptState.enhanceError}
              </p>
              <div className="flex items-center gap-3 pt-0.5 text-[11px] text-brand-muted">
                <span>{t("prompt.section.llamaErrHint")}</span>
                {onOpenConsole && (
                  <button
                    type="button"
                    onClick={onOpenConsole}
                    className="text-brand-accent hover:underline font-semibold shrink-0"
                  >
                    {t("prompt.section.openConsole")}
                  </button>
                )}
              </div>
            </div>
            <button
              type="button"
              onClick={() => onPromptStateChange((prev) => ({ ...prev, enhanceError: null }))}
              className="p-1 text-brand-muted hover:text-white rounded hover:bg-white/5 shrink-0"
              title={t("prompt.section.hideMessage")}
            >
              <X className="w-3.5 h-3.5" />
            </button>
          </div>
        )}

        {/* 2.5 Model Switcher (Images section) */}
        {section === "images" && !isUtilityPresetMode && (
          <div className="pt-2 border-t border-brand-border space-y-2">
            <div className="flex items-center justify-between gap-2">
              <span className="text-xs font-bold text-brand-text uppercase tracking-wider">
                {t("prompt.section.imageModelHeading")}
              </span>
            </div>

            {(() => {
              const allImageEngines = [
                {
                  id: "qwen_21" as const,
                  label: "Qwen Image 2.1",
                  available: isQwen21Installed,
                  spanTwo: false,
                  tooltip: isQwen21Installed
                    ? t("prompt.section.qwenInstalledTip")
                    : t("prompt.section.qwenMissingTip"),
                },
                {
                  id: "base" as const,
                  label: "FLUX Klein 9B",
                  available: true,
                  spanTwo: false,
                  tooltip: t("prompt.section.fluxTip"),
                },
                {
                  id: "moss_mix" as const,
                  label: "MOSS PM",
                  available: isMossInstalled,
                  spanTwo: false,
                  tooltip: isMossInstalled
                    ? t("prompt.section.mossInstalledTip")
                    : t("prompt.section.mossMissingTip"),
                },
                {
                  id: "ideogram46" as const,
                  label: "Ideogram 4.6",
                  available: isIdeogram46Installed,
                  spanTwo: false,
                  tooltip: isIdeogram46Installed
                    ? t("prompt.section.ideogramInstalledTip")
                    : t("prompt.section.ideogramMissingTip"),
                },
              ];
              const visibleEngines = isPresetsMode
                ? allImageEngines.filter((e) =>
                    (activePresetMeta.compatibleEngines as readonly string[]).includes(e.id)
                  )
                : isCharSheetMode
                ? allImageEngines.filter(
                    (e) => e.id === "qwen_21" || e.id === "base" || e.id === "ideogram46"
                  )
                : allImageEngines;
              const colsCls =
                visibleEngines.length <= 1
                  ? "grid-cols-1"
                  : isCharSheetMode && visibleEngines.length === 3
                  ? "grid-cols-3"
                  : visibleEngines.length === 2
                  ? "grid-cols-2"
                  : "grid-cols-2";
              if (isPresetsMode && visibleEngines.length === 1) {
                const only = visibleEngines[0];
                return (
                  <div className="px-2.5 py-2 rounded-lg border border-brand-border bg-brand-input/50 flex items-center justify-between gap-2 text-[11px]">
                    <span className="text-brand-muted min-w-0 truncate">
                      {t("prompt.section.enginePrefix")}{" "}
                      <span className="text-brand-accent font-bold">{only.label}</span>{" "}
                      <span className="text-[10px]">{t("prompt.section.optimalForPreset")}</span>
                    </span>
                    {!only.available && (
                      <button
                        type="button"
                        onClick={() => {
                          if (only.id === "moss_mix") onOpenMossDownload?.();
                          else if (only.id === "qwen_21") onOpenQwen21Download?.();
                          else if (only.id === "ideogram46") onOpenIdeogram46Download?.();
                        }}
                        className="px-2 py-0.5 rounded bg-brand-accent/15 hover:bg-brand-accent/25 border border-brand-accent/40 text-brand-accent text-[10px] font-bold shrink-0 cursor-pointer"
                      >
                        {t("prompt.section.downloadBtn")}
                      </button>
                    )}
                  </div>
                );
              }
              return (
            <div className={`grid gap-1.5 ${colsCls}`}>
              {visibleEngines.map((opt) => {
                const activeModel = isCharSheetMode
                  ? activeCharSheetModel
                  : promptState.imageBaseModel || "base";
                const isSelected = activeModel === opt.id;
                const isRecommendedForPreset =
                  isPresetsMode &&
                  visibleEngines.length > 1 &&
                  opt.id === activePresetMeta.defaultEngine;
                return (
                  <button
                    key={opt.id}
                    type="button"
                    disabled={isAnyBusy}
                    aria-pressed={isSelected}
                    onClick={() => {
                      if (opt.id === "moss_mix" && !opt.available) {
                        onOpenMossDownload?.();
                        return;
                      }
                      if (opt.id === "qwen_21" && !opt.available) {
                        onOpenQwen21Download?.();
                        return;
                      }
                      if (opt.id === "ideogram46" && !opt.available) {
                        onOpenIdeogram46Download?.();
                        return;
                      }
                      onPromptStateChange((prev) => {
                        const getEngineFamily = (m?: string): "klein" | "moss" | "qwen21" | "ideogram46" => {
                          if (m === "moss_mix") return "moss";
                          if (m === "qwen_21") return "qwen21";
                          if (m === "ideogram46") return "ideogram46";
                          return "klein";
                        };
                        const prevFamily = getEngineFamily(prev.imageBaseModel || "base");
                        const nextFamily = getEngineFamily(opt.id);
                        const familyChanged = prevFamily !== nextFamily;

                        // Clear incompatible LoRAs when switching between Klein 9B / MOSS Image / Qwen Image 2.1
                        let syncedLoras = prev.loras;
                        if (familyChanged) {
                          syncedLoras = prev.loras.filter((l) => {
                            const reg = registryLoras.find(
                              (r) =>
                                r.id === l.id ||
                                r.filename.toLowerCase() === l.filename.toLowerCase()
                            );
                            return resolveLoraFamily(reg, l.filename) === nextFamily;
                          });
                        } else if (prev.loraMode === "auto" && nextFamily === "klein") {
                          syncedLoras = prev.loras.map((l) => {
                            if (!l.filename.toLowerCase().includes("snofs")) return l;
                            return l.weight <= 0.4
                              ? {
                                  ...l,
                                  weight: 0.7,
                                  reason: t("prompt.section.snofsAutoReason"),
                                }
                              : l;
                          });
                        }
                        return {
                          ...prev,
                          imageBaseModel: opt.id,
                          steps: familyChanged ? undefined : prev.steps,
                          loras: syncedLoras,
                          loraMode:
                            familyChanged &&
                            prev.loraMode === "manual" &&
                            syncedLoras.length === 0
                              ? "auto"
                              : prev.loraMode,
                        };
                      });
                    }}
                    className={`px-1.5 py-2 rounded-lg border text-center transition-all min-w-0 cursor-pointer ${
                      opt.spanTwo ? "col-span-2" : ""
                    } ${
                      isSelected
                        ? "bg-brand-accent/10 border-brand-accent text-white"
                        : opt.available
                        ? "bg-brand-input border-brand-border text-brand-muted hover:text-white hover:border-brand-muted"
                        : "bg-brand-input/40 border-brand-border/60 text-brand-muted/70 hover:border-brand-accent/50"
                    }`}
                    title={opt.tooltip}
                  >
                    <div className="flex flex-col items-center justify-center gap-0.5 min-w-0">
                      <span
                        className={`text-[11px] font-bold truncate w-full leading-tight ${
                          isSelected ? "text-brand-accent" : "text-white"
                        }`}
                        title={isRecommendedForPreset ? t("prompt.section.recommendedForPreset") : undefined}
                      >
                        {opt.label}
                        {isRecommendedForPreset && (
                          <span className="ml-1 text-brand-accent" aria-label={t("prompt.section.recommendedAria")}>
                            ★
                          </span>
                        )}
                      </span>
                      {!opt.available && (
                        <span className="text-[9px] px-1 py-0.5 rounded bg-brand-accent/15 text-brand-accent font-bold leading-none">
                          {t("prompt.section.downloadBtn")}
                        </span>
                      )}
                    </div>
                  </button>
                );
              })}
            </div>
              );
            })()}
            {isCharSheetMode && activeCharSheetModel === "ideogram46" && (
              <div className="space-y-1.5 pt-1">
                <div className="text-[10px] text-brand-muted leading-snug">
                  {t("prompt.section.ideogramQualityNote")}
                </div>
                {csClothingMode === "no_clothing" && (
                  <div className="flex items-center justify-between gap-2 px-2.5 py-1.5 rounded-lg bg-amber-500/10 border border-amber-500/35 text-[10px] text-amber-200">
                    <span>
                      {t("prompt.section.ideogramNsfwNote")}
                    </span>
                    <button
                      type="button"
                      onClick={() =>
                        onPromptStateChange((prev) => ({
                          ...prev,
                          imageBaseModel: "qwen_21",
                          steps: undefined,
                        }))
                      }
                      className="text-amber-300 hover:text-white underline font-bold shrink-0 cursor-pointer"
                    >
                      {t("prompt.section.switchToQwen")}
                    </button>
                  </div>
                )}
              </div>
            )}
          </div>
        )}

        {/* 3. Basic Settings Above the Fold (for standard txt2img / ref2img / edit / videos) */}
        {!isCharSheetMode ? (
          <>
            {section === "videos" ? (() => {
              const rawVRatio: VideoAspectRatio = promptState.videoAspectRatio || "16:9";
              const officialVideoRatios: AspectRatio[] = ["16:9", "9:16", "1:1", "4:3", "3:4", "21:9"];
              const vRatio: VideoAspectRatio = officialVideoRatios.includes(rawVRatio)
                ? rawVRatio
                : "16:9";
              const videoAspectOptions = aspectOptions.filter((o) =>
                officialVideoRatios.includes(o.ratio)
              );
              const availableVideoRes = getAvailableVideoResolutions(vRatio, gpuVramGb);
              const vDims = resolveVideoDimensions(
                { ...promptState, videoAspectRatio: vRatio },
                gpuVramGb
              );
              const fullHdDims = resolveVideoFullHdDimensions(vRatio);
              const isVideoFullHd = Boolean(promptState.videoEnableUpscaler && !promptState.draftMode);
              const rawUpscaleMode: VideoUpscaleMode = promptState.videoUpscaleMode ?? "fast";
              const effectiveUpscaleMode: VideoUpscaleMode =
                rawUpscaleMode === "rtx_vsr" && !supportsRtxVsr ? "fast" : rawUpscaleMode;
              const maxVideoDur = getMaxVideoDurationForVram(gpuVramGb);
              const durationPresets = [5, 8, 10, 15] as const;
              const rawDur = promptState.videoDuration ?? 5;
              const clampedVideoDur = Math.max(5, Math.min(rawDur, maxVideoDur));
              const snappedDur = snapMinimaxDuration(clampedVideoDur);
              const audioOn = promptState.videoEnableAudio ?? true;
              const memEst = estimateVideoMemoryUsage(
                vDims.width,
                vDims.height,
                clampedVideoDur,
                audioOn,
                gpuVramGb
              );
              const supportsPiH3 =
                (videoTab === "txt2vid" || videoTab === "img2vid" || videoTab === "flf2vid") &&
                (promptState.videoBaseModel ?? "singularity_v2") !== "10eros_turbo";
              const videoStepOptions = supportsPiH3
                ? ([2, 4, 6, 8, 12] as const)
                : ([6, 8, 12] as const);
              const rawVideoSteps = promptState.steps ?? 8;
              const activeVideoSteps = (videoStepOptions as readonly number[]).includes(rawVideoSteps)
                ? rawVideoSteps <= 4 && !isPiH3Installed
                  ? 8
                  : rawVideoSteps
                : 8;

              // Build 1-row friendly Resolution pills (~480p / ~720p / Макс on >=16GB VRAM)
              const res480 = availableVideoRes[1] ?? availableVideoRes[0];
              const res720 =
                availableVideoRes.find((o) => o.minVramGb === 12) ??
                availableVideoRes.find((o) => o.minVramGb === 10);
              const resMax = availableVideoRes.find((o) => o.minVramGb >= 15);
              const videoResPills: {
                key: string;
                tier: string;
                opt: (typeof availableVideoRes)[number];
              }[] = [];
              if (res480) {
                videoResPills.push({ key: "480p", tier: "~480p", opt: res480 });
              }
              if (res720 && (res720.width !== res480?.width || res720.height !== res480?.height)) {
                videoResPills.push({
                  key: "720p",
                  tier: res720.minVramGb >= 12 ? "~720p" : "~576p",
                  opt: res720,
                });
              }
              if (resMax) {
                videoResPills.push({ key: "max", tier: "~768p", opt: resMax });
              }
              if (videoResPills.length === 1 && availableVideoRes.length > 1) {
                videoResPills.unshift({
                  key: "360p",
                  tier: "~360p",
                  opt: availableVideoRes[0],
                });
              }

              const videoUpscaleOptions: {
                id: VideoUpscaleMode;
                badgeLabel: string;
                available: boolean;
                onDownload?: () => void;
                tooltip: string;
              }[] = [
                {
                  id: "fast",
                  badgeLabel: "Fast",
                  available: true,
                  tooltip:
                    t("prompt.section.vidUpNomosTip"),
                },
                {
                  id: "quality",
                  badgeLabel: isSeedvr2Installed ? "SeedVR2" : "SeedVR2 ↓",
                  available: isSeedvr2Installed,
                  onDownload: onOpenSeedvr2Download,
                  tooltip: isSeedvr2Installed
                    ? t("prompt.section.vidUpSeedvrInstalledTip", { name: seedvr2UnetName || "3B/7B" })
                    : t("prompt.section.vidUpSeedvrMissingTip"),
                },
                ...(supportsRtxVsr
                  ? [
                      {
                        id: "rtx_vsr" as VideoUpscaleMode,
                        badgeLabel: isRtxVsrInstalled ? "RTX VSR" : "RTX VSR ↓",
                        available: isRtxVsrInstalled,
                        onDownload: onOpenRtxVsrDownload,
                        tooltip: isRtxVsrInstalled
                          ? t("prompt.section.vidUpRtxInstalledTip")
                          : t("prompt.section.vidUpRtxMissingTip"),
                      },
                    ]
                  : []),
              ];

              return (
                <div className="pt-2 border-t border-brand-border space-y-2.5">
                  {/* Section Header + Compact VRAM Pill + Exact Dimensions */}
                  <div className="flex items-center justify-between gap-2">
                    <div className="flex items-center gap-1.5 min-w-0">
                      <Film className="w-3.5 h-3.5 text-brand-accent shrink-0" />
                      <span className="text-xs font-bold text-white uppercase tracking-wider truncate">
                        {t("prompt.section.videoSettingsHeading")}
                      </span>
                      <span
                        className={`text-[10px] font-mono tabular-nums font-bold px-1.5 py-0.5 rounded border shrink-0 ${
                          memEst.exceedsVram
                            ? "bg-amber-500/15 border-amber-500/45 text-amber-300"
                            : memEst.isTight
                            ? "bg-yellow-500/15 border-yellow-500/40 text-yellow-300"
                            : "bg-emerald-500/15 border-emerald-500/35 text-emerald-300"
                        }`}
                        title={
                          memEst.exceedsVram
                            ? t("prompt.section.vramSpillTitle", { vram: memEst.vramGbUsed, ram: memEst.ramSpillGb })
                            : t("prompt.section.vramFitTitle", { total: memEst.totalGb })
                        }
                      >
                        ~{memEst.totalGb} {t("prompt.section.gbUnit")} {memEst.exceedsVram ? "VRAM+RAM" : "VRAM"}
                      </span>
                    </div>
                    <span className="text-[11px] font-mono tabular-nums text-brand-accent font-semibold shrink-0">
                      {isVideoFullHd
                        ? `${fullHdDims.width}×${fullHdDims.height}`
                        : `${vDims.width}×${vDims.height}`}
                    </span>
                  </div>

                  {/* Video Base Model Switcher: 2 slots ("Main" vs "18+ option"), adaptive V3/PRISM vs V2/10Eros */}
                  <div className="grid grid-cols-2 gap-1.5">
                    {(
                      [
                        {
                          id: "singularity_v2" as const,
                          label: isV3VideoTier ? "Singularity V3" : "Singularity V2 HD",
                          sub: isSingularityV2Installed
                            ? isV3VideoTier
                              ? t("prompt.section.singularityV3SubInstalled")
                              : t("prompt.section.singularitySubInstalled")
                            : isV3VideoTier
                            ? t("prompt.section.singularityV3SubMissing")
                            : t("prompt.section.singularitySubMissing"),
                          installed: isSingularityV2Installed,
                          tooltip: isV3VideoTier
                            ? t("prompt.section.singularityV3Tip")
                            : t("prompt.section.singularityTip"),
                        },
                        {
                          id: "10eros_turbo" as const,
                          label: isV3VideoTier ? "PRISM 18+" : "10Eros Turbo",
                          sub: is10ErosInstalled
                            ? isV3VideoTier
                              ? t("prompt.section.prismSubInstalled")
                              : t("prompt.section.erosSubInstalled")
                            : isV3VideoTier
                            ? t("prompt.section.prismSubMissing")
                            : t("prompt.section.erosSubMissing"),
                          installed: is10ErosInstalled,
                          tooltip: isV3VideoTier
                            ? t("prompt.section.prismTip")
                            : t("prompt.section.erosTip"),
                        },
                      ] as const
                    ).map((m) => {
                      const activeModel =
                        promptState.videoBaseModel ??
                        (isSingularityV2Installed ? "singularity_v2" : "10eros_turbo");
                      const isActive = activeModel === m.id && m.installed;
                      return (
                        <button
                          key={m.id}
                          type="button"
                          onClick={() => {
                            if (!m.installed) {
                              onOpenVideoModelDownload?.(m.id);
                              return;
                            }
                            onPromptStateChange((prev) => ({ ...prev, videoBaseModel: m.id }));
                          }}
                          title={m.tooltip}
                          className={`px-2 py-1.5 rounded-lg border text-left transition-all cursor-pointer ${
                            isActive
                              ? "bg-brand-accent/15 border-brand-accent text-white"
                              : m.installed
                              ? "bg-brand-input border-brand-border text-brand-muted hover:text-white hover:border-brand-muted"
                              : "bg-brand-input/50 border-dashed border-brand-border/80 text-brand-muted hover:border-brand-accent/60 hover:text-white"
                          }`}
                        >
                          <div className="flex items-center justify-between gap-1">
                            <span
                              className={`text-[11px] font-bold truncate ${
                                isActive ? "text-brand-accent" : "text-white"
                              }`}
                            >
                              {m.label}
                            </span>
                            {!m.installed && (
                              <span className="text-[9px] font-bold text-brand-accent shrink-0">↓</span>
                            )}
                          </div>
                          <div className="text-[9.5px] text-brand-muted truncate leading-tight mt-0.5">
                            {m.sub}
                          </div>
                        </button>
                      );
                    })}
                  </div>

                  {/* 1-Row Official H3 Aspect Ratio (grid-cols-6, 14px SVG icons) */}
                  <div className="grid grid-cols-6 gap-1">
                    {videoAspectOptions.map(({ ratio, title, rect }) => {
                      const active = vRatio === ratio;
                      return (
                        <button
                          key={ratio}
                          type="button"
                          onClick={() => {
                            const defRes = getDefaultVideoResolutionForAspect(ratio, gpuVramGb);
                            onPromptStateChange((prev) => ({
                              ...prev,
                              videoAspectRatio: ratio,
                              videoWidth: defRes.width,
                              videoHeight: defRes.height,
                            }));
                          }}
                          title={title}
                          className={`py-1 px-0.5 rounded-md border flex flex-col items-center justify-center gap-0.5 transition-all cursor-pointer ${
                            active
                              ? "bg-brand-input text-brand-accent border-brand-accent shadow-sm"
                              : "bg-brand-input text-brand-muted border-brand-border hover:text-white hover:border-brand-muted"
                          }`}
                        >
                          <svg
                            width="14"
                            height="14"
                            viewBox="0 0 24 24"
                            fill="none"
                            stroke="currentColor"
                            strokeWidth="2"
                            className="shrink-0"
                          >
                            <rect
                              x={rect.x}
                              y={rect.y}
                              width={rect.w}
                              height={rect.h}
                              rx="1.5"
                            />
                          </svg>
                          <span className="text-[10px] font-bold leading-none">{ratio}</span>
                        </button>
                      );
                    })}
                  </div>

                  {/* 1-Row Resolution Pills (~480p / ~720p / Макс) */}
                  {vDims.isDraft ? (
                    <div className="px-2.5 py-1.5 rounded-lg bg-brand-accent/10 border border-brand-accent/40 text-[11px] text-brand-accent font-medium flex items-center justify-between">
                      <span>{t("prompt.section.videoDraftDims", { w: vDims.width, h: vDims.height })}</span>
                      <span className="font-mono">{t("prompt.section.videoSixSteps")}</span>
                    </div>
                  ) : (
                    <div className="space-y-1">
                      <div
                        className={`grid gap-1 ${
                          videoResPills.length === 3 ? "grid-cols-3" : "grid-cols-2"
                        }`}
                      >
                        {videoResPills.map(({ key, tier, opt }) => {
                          const isSelected =
                            vDims.width === opt.width && vDims.height === opt.height;
                          const isVramWarn = isVideoResolutionAboveVram(opt, gpuVramGb);
                          const warnTip = isVramWarn
                            ? t("prompt.section.vidResVramWarnTip", {
                                min: opt.minVramGb,
                                vram: (gpuVramGb && gpuVramGb > 0 ? gpuVramGb : 12).toFixed(1),
                              })
                            : "";
                          return (
                            <button
                              key={key}
                              type="button"
                              onClick={() =>
                                onPromptStateChange((prev) => ({
                                  ...prev,
                                  videoWidth: opt.width,
                                  videoHeight: opt.height,
                                }))
                              }
                              title={`${tier} — ${opt.label} (${isRu ? opt.tierLabel.replace("MP", "\u041c\u041f") : opt.tierLabel})${warnTip ? ` • ${warnTip}` : ""}`}
                              className={`py-1.5 px-2 rounded-md border text-center transition-all flex items-center justify-center gap-1.5 cursor-pointer ${
                                isSelected
                                  ? isVramWarn
                                    ? "bg-amber-500/15 text-amber-300 border-amber-500/70 font-bold"
                                    : "bg-brand-input text-brand-accent border-brand-accent font-bold"
                                  : "bg-brand-input text-brand-muted border-brand-border hover:text-white hover:border-brand-muted"
                              }`}
                            >
                              <span className="text-xs font-bold leading-none">
                                {isVramWarn ? `${tier} ⚠` : tier}
                              </span>
                              <span className="text-[10px] font-mono opacity-80 leading-none">
                                {opt.label}
                              </span>
                            </button>
                          );
                        })}
                      </div>
                      {(() => {
                        const activeOpt = videoResPills.find(
                          (p) => p.opt.width === vDims.width && p.opt.height === vDims.height
                        )?.opt;
                        if (!activeOpt || !isVideoResolutionAboveVram(activeOpt, gpuVramGb)) {
                          return null;
                        }
                        return (
                          <div className="text-[10px] text-amber-300/95 bg-amber-500/10 border border-amber-500/35 rounded px-2 py-1 leading-snug">
                            {t("prompt.section.vidResVramWarnTip", {
                              min: activeOpt.minVramGb,
                              vram: (gpuVramGb && gpuVramGb > 0 ? gpuVramGb : 12).toFixed(1),
                            })}
                          </div>
                        );
                      })()}
                    </div>
                  )}

                  {/* Duration Slider (4-15s, step 1s) + Quick Presets (5s / 8s / 10s / 15s) */}
                  <div className="space-y-1.5">
                    <div className="flex items-center justify-between text-[11px]">
                      <span className="text-brand-muted font-medium">
                        {t("prompt.section.durationLabel")}{" "}
                        <span className="font-mono font-bold text-white">{t("prompt.section.secShortVal", { sec: clampedVideoDur })}</span>
                      </span>
                      <span className="font-mono tabular-nums text-brand-accent font-semibold">
                        {t("prompt.section.framesReadout", { exact: snappedDur.exactSec.toFixed(2), frames: snappedDur.frames })}
                      </span>
                    </div>
                    <div className="flex items-center gap-2">
                      <input
                        type="range"
                        min={4}
                        max={Math.max(5, maxVideoDur)}
                        step={1}
                        value={Math.max(4, Math.min(Math.max(5, maxVideoDur), clampedVideoDur))}
                        onChange={(e) =>
                          onPromptStateChange((prev) => ({
                            ...prev,
                            videoDuration: Number(e.target.value),
                          }))
                        }
                        className="flex-1 h-1.5 accent-brand-accent cursor-pointer"
                        title={t("prompt.section.durationTip")}
                      />
                      <div className="flex items-center gap-1 shrink-0">
                        {durationPresets.map((sec) => {
                          const snap = snapMinimaxDuration(sec);
                          const disabledByVram = sec > maxVideoDur;
                          const active = clampedVideoDur === sec;
                          return (
                            <button
                              key={sec}
                              type="button"
                              disabled={disabledByVram}
                              onClick={() =>
                                onPromptStateChange((prev) => ({
                                  ...prev,
                                  videoDuration: sec,
                                }))
                              }
                              title={
                                disabledByVram
                                  ? t("prompt.section.durNeedMoreVram", { max: maxVideoDur })
                                  : t("prompt.section.durFramesTip", { sec, frames: snap.frames, exact: snap.exactSec.toFixed(2) })
                              }
                              className={`px-1.5 py-0.5 rounded border text-[10px] font-bold transition-all ${
                                disabledByVram
                                  ? "opacity-40 cursor-not-allowed bg-brand-black/30 border-brand-border/60 text-brand-muted"
                                  : active
                                  ? "bg-brand-accent/15 border-brand-accent text-brand-accent cursor-pointer"
                                  : "bg-brand-input border-brand-border text-brand-muted hover:text-white hover:border-brand-muted cursor-pointer"
                              }`}
                            >
                              {t("prompt.section.secShortVal", { sec })}
                            </button>
                          );
                        })}
                      </div>
                    </div>
                  </div>

                  {/* Unified 2x2 Quality & Sound Grid */}
                  <div className="space-y-1.5">
                    {/* Row 1: Draft | FullHD 2x (with inline Fast / SeedVR2 / RTX VSR pills) */}
                    <div className="grid grid-cols-2 gap-1.5">
                      {/* Card 1: Draft Mode */}
                      <button
                        type="button"
                        aria-pressed={Boolean(promptState.draftMode)}
                        onClick={() =>
                          onPromptStateChange((prev) => {
                            const nextDraft = !prev.draftMode;
                            return {
                              ...prev,
                              draftMode: nextDraft,
                              videoEnableUpscaler: nextDraft ? false : prev.videoEnableUpscaler,
                            };
                          })
                        }
                        className={`p-2 rounded-lg border text-left transition-all flex flex-col justify-between gap-1.5 cursor-pointer ${
                          promptState.draftMode
                            ? "bg-brand-accent/10 border-brand-accent text-white"
                            : "bg-brand-input border-brand-border text-brand-muted hover:text-white hover:border-brand-muted"
                        }`}
                        title={t("prompt.section.videoDraftTitle")}
                      >
                        <div className="flex items-center justify-between gap-1.5 w-full">
                          <span
                            className={`text-xs font-bold truncate ${
                              promptState.draftMode ? "text-brand-accent" : "text-white"
                            }`}
                          >
                            {t("prompt.section.draftLabel")}
                          </span>
                          <span
                            className={`w-8 h-4 flex items-center rounded-full p-0.5 transition-colors shrink-0 ${
                              promptState.draftMode ? "bg-brand-accent" : "bg-brand-border"
                            }`}
                          >
                            <span
                              className={`bg-black w-3 h-3 rounded-full shadow transform transition-transform ${
                                promptState.draftMode ? "translate-x-4" : "translate-x-0"
                              }`}
                            />
                          </span>
                        </div>
                        <div className="text-[11px] text-brand-muted leading-tight">
                          {t("prompt.section.videoDraftSub")}
                        </div>
                      </button>

                      {/* Card 2: FullHD 2x with inline method pills */}
                      <div
                        className={`p-2 rounded-lg border text-left transition-all flex flex-col justify-between gap-1.5 ${
                          isVideoFullHd
                            ? "bg-brand-accent/10 border-brand-accent text-white"
                            : "bg-brand-input border-brand-border text-brand-muted hover:border-brand-muted"
                        }`}
                        title={t("prompt.section.upscaleFullHdTitle", { w: fullHdDims.width, h: fullHdDims.height })}
                      >
                        <button
                          type="button"
                          aria-pressed={isVideoFullHd}
                          onClick={() =>
                            onPromptStateChange((prev) => {
                              const nextFullHd = !(prev.videoEnableUpscaler && !prev.draftMode);
                              return {
                                ...prev,
                                videoEnableUpscaler: nextFullHd,
                                draftMode: nextFullHd ? false : prev.draftMode,
                                videoUpscaleMode: prev.videoUpscaleMode ?? "fast",
                              };
                            })
                          }
                          className="flex items-center justify-between gap-1.5 w-full cursor-pointer"
                        >
                          <span
                            className={`text-xs font-bold truncate ${
                              isVideoFullHd ? "text-brand-accent" : "text-white"
                            }`}
                          >
                            FullHD 2×
                          </span>
                          <span
                            className={`w-8 h-4 flex items-center rounded-full p-0.5 transition-colors shrink-0 ${
                              isVideoFullHd ? "bg-brand-accent" : "bg-brand-border"
                            }`}
                          >
                            <span
                              className={`bg-black w-3 h-3 rounded-full shadow transform transition-transform ${
                                isVideoFullHd ? "translate-x-4" : "translate-x-0"
                              }`}
                            />
                          </span>
                        </button>

                        <div className="flex items-center gap-1">
                          {videoUpscaleOptions.map((opt) => {
                            const active = isVideoFullHd && effectiveUpscaleMode === opt.id;
                            return (
                              <button
                                key={opt.id}
                                type="button"
                                title={opt.tooltip}
                                onClick={() => {
                                  if (!opt.available && opt.onDownload) {
                                    opt.onDownload();
                                    return;
                                  }
                                  onPromptStateChange((prev) => ({
                                    ...prev,
                                    draftMode: false,
                                    videoEnableUpscaler: true,
                                    videoUpscaleMode: opt.id,
                                  }));
                                }}
                                className={`flex-1 min-w-0 py-0.5 px-1 rounded text-[10px] font-bold border transition-colors truncate cursor-pointer ${
                                  active
                                    ? "bg-brand-accent text-black border-brand-accent"
                                    : opt.available
                                    ? "bg-brand-black/40 text-brand-muted border-brand-border/80 hover:text-white"
                                    : "bg-brand-black/25 text-brand-muted/70 border-brand-border/60 hover:text-brand-accent hover:border-brand-accent/60"
                                }`}
                              >
                                {opt.badgeLabel}
                              </button>
                            );
                          })}
                        </div>
                      </div>
                    </div>

                    {/* Row 2: Stereo Audio 32kHz | Steps (6 / 8 / 12) */}
                    <div className="grid grid-cols-2 gap-1.5">
                      {/* Card 3: Stereo Audio 32kHz */}
                      <button
                        type="button"
                        aria-pressed={audioOn}
                        onClick={() =>
                          onPromptStateChange((prev) => ({
                            ...prev,
                            videoEnableAudio: !(prev.videoEnableAudio ?? true),
                          }))
                        }
                        className={`p-2 rounded-lg border text-left transition-all flex flex-col justify-between gap-1.5 cursor-pointer ${
                          audioOn
                            ? "bg-brand-accent/10 border-brand-accent/70 text-white"
                            : "bg-brand-input border-brand-border text-brand-muted hover:text-white hover:border-brand-muted"
                        }`}
                        title={t("prompt.section.audioTitle")}
                      >
                        <div className="flex items-center justify-between gap-1.5 w-full">
                          <span
                            className={`text-xs font-bold truncate flex items-center gap-1 ${
                              audioOn ? "text-brand-accent" : "text-white"
                            }`}
                          >
                            <Volume2 className="w-3.5 h-3.5 shrink-0" />
                            <span>{t("prompt.section.audioLabel")}</span>
                          </span>
                          <span
                            className={`w-8 h-4 flex items-center rounded-full p-0.5 transition-colors shrink-0 ${
                              audioOn ? "bg-brand-accent" : "bg-brand-border"
                            }`}
                          >
                            <span
                              className={`bg-black w-3 h-3 rounded-full shadow transform transition-transform ${
                                audioOn ? "translate-x-4" : "translate-x-0"
                              }`}
                            />
                          </span>
                        </div>
                        <div className="text-[11px] text-brand-muted leading-tight">
                          {audioOn ? t("prompt.section.audioOnSub") : t("prompt.section.audioOffSub")}
                        </div>
                      </button>

                      {/* Card 4: Steps (2 / 4 pi-H3 + 6 / 8 / 12 Pika) */}
                      <div
                        className="p-2 rounded-lg bg-brand-input border border-brand-border flex flex-col justify-between gap-1.5"
                        title={
                          supportsPiH3
                            ? t("prompt.section.videoStepsTipPiH3")
                            : t("prompt.section.videoStepsTipStd")
                        }
                      >
                        <div className="flex items-center justify-between gap-1">
                          <span className="text-xs font-bold text-white leading-none">{t("prompt.section.stepsWordCap")}</span>
                          {promptState.draftMode ? (
                            <span className="text-[10px] text-brand-muted leading-none">
                              {t("prompt.section.draftEq6")}
                            </span>
                          ) : supportsPiH3 && activeVideoSteps <= 4 ? (
                            <span className="text-[10px] font-bold text-brand-accent leading-none flex items-center gap-0.5">
                              <Zap className="w-2.5 h-2.5" />
                              pi-H3
                            </span>
                          ) : null}
                        </div>
                        <div className={`grid gap-1 ${supportsPiH3 ? "grid-cols-5" : "grid-cols-3"}`}>
                          {videoStepOptions.map((st) => {
                            const isPiStep = st <= 4;
                            const isSelected = !promptState.draftMode && activeVideoSteps === st;
                            const needsDownload = isPiStep && !isPiH3Installed;
                            return (
                              <button
                                key={st}
                                type="button"
                                disabled={Boolean(promptState.draftMode)}
                                title={
                                  needsDownload
                                    ? t("prompt.section.piH3MissingTip", { st })
                                    : isPiStep
                                    ? st === 2
                                      ? t("prompt.section.piH3Step2Tip")
                                      : t("prompt.section.piH3Step4Tip")
                                    : t("prompt.section.classicModeTip", { st })
                                }
                                onClick={() => {
                                  if (needsDownload) {
                                    onOpenPiH3Download?.();
                                    return;
                                  }
                                  onPromptStateChange((prev) => ({
                                    ...prev,
                                    steps: st,
                                  }));
                                }}
                                className={`py-1 rounded border text-[11px] font-bold transition-all leading-none ${
                                  promptState.draftMode
                                    ? "opacity-45 cursor-not-allowed bg-brand-black/25 border-brand-border/50 text-brand-muted"
                                    : needsDownload
                                    ? "bg-brand-black/20 border-dashed border-brand-border/70 text-brand-muted/70 hover:border-brand-accent/60 hover:text-brand-accent cursor-pointer"
                                    : isSelected
                                    ? "bg-brand-accent/15 border-brand-accent text-brand-accent cursor-pointer"
                                    : "bg-brand-black/35 border-brand-border/80 text-brand-muted hover:text-white hover:border-brand-muted cursor-pointer"
                                }`}
                              >
                                {st}
                              </button>
                            );
                          })}
                        </div>
                      </div>
                    </div>

                    {/* Row 2b: Silent character / No speech toggle */}
                    <button
                      type="button"
                      aria-pressed={Boolean(promptState.videoNoSpeech)}
                      onClick={() =>
                        onPromptStateChange((prev) => ({
                          ...prev,
                          videoNoSpeech: !prev.videoNoSpeech,
                        }))
                      }
                      title={t("prompt.section.noSpeechTip")}
                      className={`w-full p-2 rounded-lg border text-left transition-all flex items-center justify-between gap-2 cursor-pointer ${
                        promptState.videoNoSpeech
                          ? "bg-brand-accent/10 border-brand-accent/70 text-white"
                          : "bg-brand-input border-brand-border text-brand-muted hover:text-white hover:border-brand-muted"
                      }`}
                    >
                      <div className="min-w-0">
                        <div
                          className={`text-xs font-bold flex items-center gap-1.5 truncate ${
                            promptState.videoNoSpeech ? "text-brand-accent" : "text-white"
                          }`}
                        >
                          <MicOff className="w-3.5 h-3.5 shrink-0" />
                          <span>{t("prompt.section.noSpeechLabel")}</span>
                        </div>
                        <div className="text-[10.5px] text-brand-muted truncate mt-0.5">
                          {t("prompt.section.noSpeechSub")}
                        </div>
                      </div>
                      <span
                        className={`w-8 h-4 flex items-center rounded-full p-0.5 transition-colors shrink-0 ${
                          promptState.videoNoSpeech ? "bg-brand-accent" : "bg-brand-border"
                        }`}
                      >
                        <span
                          className={`bg-black w-3 h-3 rounded-full shadow transform transition-transform ${
                            promptState.videoNoSpeech ? "translate-x-4" : "translate-x-0"
                          }`}
                        />
                      </span>
                    </button>

                    {/* Row 3: Fast Video Codec (INT8 VAE) + SageAttention (2-column grid matching rows above) */}
                    <div className="grid grid-cols-2 gap-1.5">
                      <button
                        type="button"
                        disabled={!isVideoVaeInt8Installed}
                        onClick={() => {
                          if (!isVideoVaeInt8Installed) return;
                          void onToggleVideoVaeInt8?.(!videoVaeInt8Enabled);
                        }}
                        className={`p-2 rounded-lg border text-left transition-all flex flex-col justify-between gap-1.5 ${
                          !isVideoVaeInt8Installed
                            ? "bg-brand-input/50 border-brand-border/60 text-brand-muted opacity-65 cursor-not-allowed"
                            : videoVaeInt8Enabled
                            ? "bg-brand-accent/10 border-brand-accent/70 text-white cursor-pointer"
                            : "bg-brand-input border-brand-border text-brand-muted hover:text-white hover:border-brand-muted cursor-pointer"
                        }`}
                        title={t("prompt.section.int8VaeTitle")}
                      >
                        <div className="flex items-center justify-between gap-1.5 w-full">
                          <span
                            className={`text-xs font-bold truncate flex items-center gap-1 ${
                              videoVaeInt8Enabled && isVideoVaeInt8Installed
                                ? "text-brand-accent"
                                : "text-white"
                            }`}
                          >
                            <Zap className="w-3.5 h-3.5 shrink-0" />
                            <span className="truncate">INT8 VAE</span>
                          </span>
                          <span
                            className={`w-8 h-4 flex items-center rounded-full p-0.5 transition-colors shrink-0 ${
                              videoVaeInt8Enabled && isVideoVaeInt8Installed
                                ? "bg-brand-accent"
                                : "bg-brand-border"
                            }`}
                          >
                            <span
                              className={`bg-black w-3 h-3 rounded-full shadow transform transition-transform ${
                                videoVaeInt8Enabled && isVideoVaeInt8Installed
                                  ? "translate-x-4"
                                  : "translate-x-0"
                              }`}
                            />
                          </span>
                        </div>
                        <div className="text-[11px] text-brand-muted leading-tight truncate">
                          {!isVideoVaeInt8Installed
                            ? t("prompt.section.int8NotDownloaded")
                            : videoVaeInt8Enabled
                            ? t("prompt.section.int8OnSub")
                            : t("prompt.section.int8OffSub")}
                        </div>
                      </button>

                      <button
                        type="button"
                        disabled={!supportsSageAttention || !isSageAttentionInstalled}
                        onClick={() => {
                          if (!supportsSageAttention || !isSageAttentionInstalled) return;
                          void onToggleSageAttention?.(!sageAttentionEnabled);
                        }}
                        className={`p-2 rounded-lg border text-left transition-all flex flex-col justify-between gap-1.5 ${
                          !supportsSageAttention || !isSageAttentionInstalled
                            ? "bg-brand-input/50 border-brand-border/60 text-brand-muted opacity-65 cursor-not-allowed"
                            : sageAttentionEnabled
                            ? "bg-brand-accent/10 border-brand-accent/70 text-white cursor-pointer"
                            : "bg-brand-input border-brand-border text-brand-muted hover:text-white hover:border-brand-muted cursor-pointer"
                        }`}
                        title={
                          !supportsSageAttention
                            ? t("prompt.section.sageNoRtx")
                            : !isSageAttentionInstalled
                            ? t("prompt.section.sageMissing")
                            : t("prompt.section.sageInfo")
                        }
                      >
                        <div className="flex items-center justify-between gap-1.5 w-full">
                          <span
                            className={`text-xs font-bold truncate flex items-center gap-1 ${
                              sageAttentionEnabled && supportsSageAttention && isSageAttentionInstalled
                                ? "text-brand-accent"
                                : "text-white"
                            }`}
                          >
                            <Zap className="w-3.5 h-3.5 shrink-0" />
                            <span className="truncate">SageAttention</span>
                          </span>
                          <span
                            className={`w-8 h-4 flex items-center rounded-full p-0.5 transition-colors shrink-0 ${
                              sageAttentionEnabled && supportsSageAttention && isSageAttentionInstalled
                                ? "bg-brand-accent"
                                : "bg-brand-border"
                            }`}
                          >
                            <span
                              className={`bg-black w-3 h-3 rounded-full shadow transform transition-transform ${
                                sageAttentionEnabled && supportsSageAttention && isSageAttentionInstalled
                                  ? "translate-x-4"
                                  : "translate-x-0"
                              }`}
                            />
                          </span>
                        </div>
                        <div className="text-[11px] text-brand-muted leading-tight truncate">
                          {!supportsSageAttention
                            ? t("prompt.section.sageOnlyRtx")
                            : !isSageAttentionInstalled
                            ? t("prompt.section.sageNotDownloaded")
                            : sageAttentionEnabled
                            ? t("prompt.section.sageOnSub")
                            : t("prompt.section.sageOffSub")}
                        </div>
                      </button>
                    </div>
                  </div>
                </div>
              );
            })() : isEditMode ? (
              (() => {
                const isIdeogramEdit = (promptState.imageBaseModel || "base") === "ideogram46";
                return (
                  <div className="pt-2 border-t border-brand-border space-y-2.5">
                    {!isIdeogramEdit && onEditDenoiseChange && (
                      <div className="p-2.5 rounded-lg bg-brand-input/50 border border-brand-border space-y-1">
                        <div className="flex items-center justify-between text-[11px]">
                          <span className="text-white font-bold flex items-center space-x-1.5">
                            <Sliders className="w-3 h-3 text-brand-accent" />
                            <span>{t("prompt.section.editStrengthLabel")}</span>
                          </span>
                          <span className="font-mono text-brand-accent font-bold tabular-nums">
                            {editExpandMode ? t("prompt.section.editStrengthAuto") : `${Math.round(editDenoise * 100)}%`}
                          </span>
                        </div>
                        <input
                          type="range"
                          min={0.15}
                          max={1.0}
                          step={0.05}
                          disabled={editExpandMode}
                          value={editExpandMode ? 1.0 : editDenoise}
                          onChange={(e) => onEditDenoiseChange(parseFloat(e.target.value))}
                          className="w-full h-1.5 bg-brand-input rounded-lg appearance-none cursor-pointer accent-brand-accent disabled:opacity-45 disabled:cursor-not-allowed"
                        />
                        <div className="flex justify-between text-[10px] text-brand-muted">
                          {editExpandMode ? (
                            <span>{t("prompt.section.editStrengthOutpaintHint")}</span>
                          ) : (
                            <>
                              <span>{t("prompt.section.editStrengthLight")}</span>
                              <span>{t("prompt.section.editStrengthBalance")}</span>
                              <span>{t("prompt.section.editStrengthFull")}</span>
                            </>
                          )}
                        </div>
                      </div>
                    )}

                    {/* Draft & Hires Fix 2x Side-by-Side Cards + Steps + Batch */}
                    {renderQualityCards()}
                  </div>
                );
              })()
            ) : (
              (() => {
                const activeDims = resolveImageDimensions(promptState);
                const resolutionOptions = getImageAspectResolutions(
                  promptState.aspectRatio,
                  promptState.imageBaseModel
                );
                const resolutionColsClass =
                  resolutionOptions.length === 4 ? "grid-cols-4" : "grid-cols-3";
                const hiresDims = resolveHiresOutputDimensions(
                  activeDims.width,
                  activeDims.height,
                  gpuVramGb
                );

                return isPresetsMode ? (
                  isUtilityPresetMode ? null : (
                    <div className="pt-2 border-t border-brand-border space-y-2.5">
                      {renderQualityCards()}
                    </div>
                  )
                ) : (
                  <div className="pt-2 border-t border-brand-border space-y-2.5">
                    <div className="flex items-center justify-between gap-2">
                      <span className="text-xs font-bold text-white uppercase tracking-wider">
                        {t("prompt.section.aspectHeading")}
                      </span>
                      <span className="text-xs font-mono tabular-nums text-brand-accent font-semibold">
                        {activeDims.width} × {activeDims.height} px
                        {promptState.hiresFix && (
                          <span className="text-brand-muted ml-1">
                            → {hiresDims.width}×{hiresDims.height}
                            {hiresDims.isCapped ? t("prompt.section.cap2560") : ""}
                          </span>
                        )}
                      </span>
                    </div>

                    {/* Single-row 8-button Aspect Ratio Grid with Proportion Icons */}
                    <div className="grid grid-cols-8 gap-1">
                      {aspectOptions.map(({ ratio, title, rect }) => {
                        const isSelected = promptState.aspectRatio === ratio;
                        return (
                          <button
                            key={ratio}
                            type="button"
                            aria-pressed={isSelected}
                            onClick={() => {
                              const def = getDefaultResolutionForAspect(ratio, promptState.imageBaseModel);
                              onPromptStateChange((prev) => ({
                                ...prev,
                                aspectRatio: ratio,
                                customWidth: def.width,
                                customHeight: def.height,
                              }));
                            }}
                            title={title}
                            className={`py-1.5 px-0.5 flex flex-col items-center justify-center gap-0.5 rounded-md border text-[10px] font-bold leading-none tabular-nums transition-all cursor-pointer focus-visible:outline-none focus-visible:ring-2 focus-visible:ring-brand-accent/60 ${
                              isSelected
                                ? "bg-brand-accent/10 text-brand-accent border-brand-accent"
                                : "bg-brand-input text-brand-muted border-brand-border hover:text-white hover:border-brand-muted hover:bg-[#323232]"
                            }`}
                          >
                            <svg
                              viewBox="0 0 24 24"
                              className="w-3.5 h-3.5 shrink-0"
                              fill="none"
                              stroke="currentColor"
                              strokeWidth={2}
                              aria-hidden="true"
                            >
                              <rect
                                x={rect.x}
                                y={rect.y}
                                width={rect.w}
                                height={rect.h}
                                rx={2}
                              />
                            </svg>
                            <span>{ratio}</span>
                          </button>
                        );
                      })}
                    </div>

                    {/* Dynamic Native 64px-Aligned Pixel Resolutions */}
                    <div className="space-y-1.5">
                      <div className="flex items-center justify-between text-[11px] text-brand-muted font-medium">
                        <span>{t("prompt.section.resolutionLabel")}</span>
                      </div>
                      <div className={`grid ${resolutionColsClass} gap-1.5`}>
                        {resolutionOptions.map((opt) => {
                          const isSelected =
                            activeDims.width === opt.width && activeDims.height === opt.height;
                          const mp = (opt.width * opt.height) / 1_000_000;
                          const isHighRes = mp > 2.5;
                          const mpLabel =
                            mp >= 7.0 ? t("prompt.section.mp4k8") : mp >= 3.2 ? t("prompt.section.mp4") : null;
                          return (
                            <button
                              key={`${opt.width}x${opt.height}`}
                              type="button"
                              aria-pressed={isSelected}
                              title={
                                isHighRes
                                  ? t("prompt.section.resTiledHint", { w: opt.width, h: opt.height, mp: mp.toFixed(1) })
                                  : t("prompt.section.resNormalHint", { w: opt.width, h: opt.height, mp: mp.toFixed(1) })
                              }
                              onClick={() => {
                                const isId46High =
                                  (promptState.imageBaseModel || "base") === "ideogram46" && mp >= 3.2;
                                onPromptStateChange((prev) => ({
                                  ...prev,
                                  customWidth: opt.width,
                                  customHeight: opt.height,
                                  hiresFix: isId46High ? false : prev.hiresFix,
                                }));
                              }}
                              className={`min-h-8 py-1 px-1 rounded-md border text-[11px] font-mono tabular-nums whitespace-nowrap flex flex-col items-center justify-center leading-tight transition-all focus-visible:outline-none focus-visible:ring-2 focus-visible:ring-brand-accent/60 ${
                                isSelected
                                  ? "bg-brand-accent/10 text-brand-accent font-bold border-brand-accent"
                                  : "bg-brand-input text-brand-muted font-medium border-brand-border hover:text-white hover:border-brand-muted hover:bg-[#323232]"
                              }`}
                            >
                              <span>{opt.width}×{opt.height}</span>
                              {mpLabel && (
                                <span className="text-[9px] font-sans font-semibold opacity-80">
                                  {mpLabel}
                                </span>
                              )}
                            </button>
                          );
                        })}
                      </div>
                    </div>

                    {/* Top-level Ideogram 4.6 T2I Text Layout Editor trigger */}
                    {isTxt2ImgMode && (promptState.imageBaseModel || "base") === "ideogram46" && (
                      <div className="rounded-lg bg-brand-input/50 border border-brand-border/80 px-2.5 py-2 flex items-center justify-between gap-2">
                        <div className="min-w-0">
                          <div className="text-[11px] font-bold text-white flex items-center gap-1.5">
                            <span>{t("prompt.section.textLayoutHeading")}</span>
                            <span className="text-[10px] font-mono px-1.5 py-0.5 rounded bg-brand-accent/15 text-brand-accent border border-brand-accent/35">
                              {promptState.ideogramTextBoxes?.length ?? 0}/4
                            </span>
                          </div>
                          <div className="text-[10px] text-brand-muted leading-snug">
                            {t("prompt.section.textLayoutDesc")}
                          </div>
                        </div>
                        <button
                          type="button"
                          onClick={() => {
                            onPromptStateChange((prev) => ({
                              ...prev,
                              ideogramTextBoxesEnabled: true,
                            }));
                            onOpenIdeogramTextLayout?.();
                          }}
                          className={`px-2.5 py-1.5 rounded-md text-[11px] font-bold border transition-colors cursor-pointer shrink-0 ${
                            promptState.ideogramTextBoxesEnabled
                              ? "bg-brand-accent text-black border-brand-accent"
                              : "bg-brand-accent/15 hover:bg-brand-accent/25 border-brand-accent/40 text-brand-accent"
                          }`}
                        >
                          {promptState.ideogramTextBoxesEnabled ? t("prompt.section.textLayoutEdit") : t("prompt.section.textLayoutOpen")}
                        </button>
                      </div>
                    )}

                    {/* Draft & Hires Fix 2x Side-by-Side Cards */}
                    {renderQualityCards()}
                  </div>
                );
              })()
            )}

            {/* 4. Compact LoRA Summary Bar (opens LoraPickerModal) */}
            {!isUtilityPresetMode && renderLoraSummaryBar()}

            {/* 5. Collapsible Advanced Drawer (EN Prompt, Negative Prompt, Video Upscaler, Seed) */}
            {!isUtilityPresetMode && (
            <div className="border border-brand-border rounded-lg bg-brand-input/25 overflow-hidden">
              <button
                type="button"
                aria-expanded={showAdvanced}
                onClick={() => setShowAdvanced((v) => !v)}
                className="w-full px-3 py-2.5 flex items-center justify-between text-left hover:bg-brand-input/60 transition-colors"
              >
                <span className="flex items-center space-x-1.5 text-xs font-bold text-white">
                  {showAdvanced ? (
                    <ChevronDown className="w-4 h-4 text-brand-accent shrink-0" />
                  ) : (
                    <ChevronRight className="w-4 h-4 text-brand-muted shrink-0" />
                  )}
                  <span>{t("prompt.section.enhancedHeading")}</span>
                </span>
                <span className="text-[11px] text-brand-muted font-mono truncate ml-2">
                  {promptState.promptEn.trim() ? "EN · " : ""}
                  {promptState.negativePrompt?.trim() ? t("prompt.section.enhancedBadgeNeg") : t("prompt.section.enhancedBadgeDetails")}
                </span>
              </button>

              {showAdvanced && (
                <div className="p-3 pt-2 border-t border-brand-border space-y-3.5">
                  {/* Editable Enhanced EN Prompt Block */}
                  <div className="space-y-2">
                    <div className="flex items-center justify-between">
                      <label className="text-xs font-bold text-white uppercase tracking-wider">
                        {t("prompt.section.modelPromptEnLabel")}
                      </label>

                      <div className="flex items-center gap-1.5">
                        {/* Click-toggle RU Translation Popover (RU mode only) */}
                        {isRu && (
                        <div className="relative" ref={translatePopoverRef}>
                          <button
                            type="button"
                            aria-expanded={showTranslatePopover}
                            onClick={() => {
                              const next = !showTranslatePopover;
                              setShowTranslatePopover(next);
                              if (next) {
                                handleTranslateRu();
                              }
                            }}
                            className={`flex items-center space-x-1 px-2 py-0.5 rounded border text-[11px] font-medium cursor-pointer transition-colors ${
                              showTranslatePopover || promptState.promptRu || promptState.promptEn.trim()
                                ? "bg-brand-input border-brand-border text-brand-accent hover:border-brand-accent/60"
                                : "bg-brand-input/60 border-brand-border/60 text-brand-muted"
                            }`}
                          >
                            {isTranslatingRu ? (
                              <Loader2 className="w-3 h-3 animate-spin" />
                            ) : (
                              <Languages className="w-3 h-3" />
                            )}
                            <span>{isTranslatingRu ? t("prompt.section.translating") : t("prompt.section.translateBtn")}</span>
                          </button>

                          {showTranslatePopover && (
                            <div
                              role="dialog"
                              aria-modal="true"
                              aria-label={t("prompt.section.translateAria")}
                              className="fixed inset-0 z-[60] bg-black/70 flex items-center justify-center p-4"
                              onClick={() => setShowTranslatePopover(false)}
                            >
                              <div
                                className="w-full max-w-2xl max-h-[80vh] bg-brand-card border border-brand-border rounded-2xl shadow-2xl flex flex-col overflow-hidden"
                                onClick={(e) => e.stopPropagation()}
                              >
                                <div className="px-4 py-3 border-b border-brand-border flex items-center justify-between gap-2 shrink-0">
                                  <span className="text-xs font-bold text-brand-accent uppercase tracking-wider">
                                    {t("prompt.section.translateModalTitle")}
                                  </span>
                                  <div className="flex items-center gap-1.5">
                                    {promptState.promptRu && (
                                      <button
                                        type="button"
                                        onClick={() =>
                                          navigator.clipboard?.writeText(promptState.promptRu || "")
                                        }
                                        className="px-2 py-1 rounded-md bg-brand-input hover:bg-brand-border text-[11px] font-semibold text-brand-muted hover:text-white transition-colors cursor-pointer"
                                        title={t("prompt.section.copyRuTitle")}
                                      >
                                        {t("prompt.section.copyBtn")}
                                      </button>
                                    )}
                                    <button
                                      type="button"
                                      onClick={() => setShowTranslatePopover(false)}
                                      className="text-brand-muted hover:text-white p-1 rounded-md hover:bg-brand-input transition-colors cursor-pointer"
                                      aria-label={t("prompt.section.closeTranslateAria")}
                                    >
                                      <X className="w-4 h-4" />
                                    </button>
                                  </div>
                                </div>
                                <div className="p-4 overflow-y-auto select-text flex-1">
                                  <p className="text-xs text-white/90 leading-relaxed whitespace-pre-wrap break-words">
                                    {promptState.promptRu ||
                                      (promptState.promptEn.trim()
                                        ? isTranslatingRu
                                          ? t("prompt.section.translatingText")
                                          : t("prompt.section.translatePlaceholder")
                                        : t("prompt.section.translateEmptyHint"))}
                                  </p>
                                  {translateRuError && (
                                    <p className="text-[11px] text-amber-400 leading-snug mt-3 pt-2 border-t border-brand-border">
                                      {t("prompt.section.translateErrPrefix", { err: translateRuError })}
                                    </p>
                                  )}
                                </div>
                              </div>
                            </div>
                          )}
                        </div>
                        )}
                        {promptState.promptEn && (
                          <button
                            type="button"
                            onClick={() =>
                              clearTextareaWithUndo(
                                enPromptRef.current,
                                promptState.promptEn,
                                enUndoRef,
                                () => onPromptStateChange((prev) => ({ ...prev, promptEn: "" }))
                              )
                            }
                            className="p-1 rounded bg-brand-input hover:bg-brand-border text-brand-muted hover:text-white border border-brand-border/70 transition-colors cursor-pointer"
                            title={t("prompt.section.clearEnTitle")}
                          >
                            <Eraser className="w-3 h-3" />
                          </button>
                        )}
                      </div>
                    </div>

                    <textarea
                      ref={enPromptRef}
                      value={promptState.promptEn}
                      onChange={(e) => {
                        const val = e.target.value;
                        if (val) enUndoRef.current = null;
                        isPromptEnEditedRef.current = val.trim() !== lastTranslatedEnRef.current;
                        setTranslateRuError(null);
                        onPromptStateChange((prev) => ({ ...prev, promptEn: val }));
                      }}
                      onKeyDown={(e) => {
                        if ((e.ctrlKey || e.metaKey) && !e.shiftKey && e.key.toLowerCase() === "z") {
                          if (!promptState.promptEn && enUndoRef.current) {
                            e.preventDefault();
                            const restored = enUndoRef.current;
                            enUndoRef.current = null;
                            onPromptStateChange((prev) => ({ ...prev, promptEn: restored }));
                          }
                        }
                      }}
                      onMouseUp={(e) => {
                        const h = e.currentTarget.offsetHeight;
                        if (h >= 72 && h <= 420 && h !== enPromptHeight) {
                          setEnPromptHeight(h);
                          writeStoredSize(LAYOUT_STORAGE_KEYS.enPromptHeight, h);
                        }
                      }}
                      style={{ height: `${enPromptHeight}px` }}
                      placeholder={t("prompt.section.enPromptPlaceholder")}
                      className="w-full bg-brand-input border border-brand-border rounded-lg p-3 text-xs text-white placeholder-brand-muted focus:outline-none focus:border-brand-accent transition-colors resize-y min-h-[72px] max-h-[420px] leading-relaxed font-mono"
                    />
                  </div>

                  {/* Ideogram 4.6 controls: JSON prompt toggle, T2I Text Layout Boxes & Edit Snapback toggle */}
                  {section === "images" && !isCharSheetMode && (promptState.imageBaseModel || "base") === "ideogram46" && (
                    <div className="space-y-2 pt-1">
                      {!(imageTab === "edit" && promptState.ideogramOutpaintEnabled) && (
                        <label className="flex items-center justify-between gap-2 px-2.5 py-2 rounded-lg bg-brand-input/50 border border-brand-border/70 cursor-pointer">
                          <div className="min-w-0">
                            <div className="text-[11px] font-bold text-white">{t("prompt.section.ideogramJsonTitle")}</div>
                            <div className="text-[10px] text-brand-muted leading-snug">
                              {t("prompt.section.ideogramJsonDesc")}
                            </div>
                          </div>
                          <input
                            type="checkbox"
                            checked={promptState.ideogramJsonMode ?? true}
                            onChange={(e) =>
                              onPromptStateChange((prev) => ({
                                ...prev,
                                ideogramJsonMode: e.target.checked,
                              }))
                            }
                            className="accent-brand-accent w-4 h-4 shrink-0 cursor-pointer"
                          />
                        </label>
                      )}
                      {imageTab === "edit" && (
                        <div className="space-y-1">
                          <label className="flex items-center justify-between gap-2 px-2.5 py-2 rounded-lg bg-brand-input/50 border border-brand-border/70 cursor-pointer">
                            <div className="min-w-0">
                              <div className="text-[11px] font-bold text-white">{t("prompt.section.snapbackTitle")}</div>
                              <div className="text-[10px] text-brand-muted leading-snug">
                                {promptState.ideogramOutpaintEnabled ||
                                promptState.ideogramEditBoxesEnabled ||
                                promptState.ideogramEditTextBoxesEnabled
                                  ? t("prompt.section.snapbackAutoDesc")
                                  : t("prompt.section.snapbackOffDesc")}
                              </div>
                            </div>
                            <input
                              type="checkbox"
                              disabled={Boolean(
                                promptState.ideogramOutpaintEnabled ||
                                  promptState.ideogramEditBoxesEnabled ||
                                  promptState.ideogramEditTextBoxesEnabled
                              )}
                              checked={
                                promptState.ideogramOutpaintEnabled ||
                                promptState.ideogramEditBoxesEnabled ||
                                promptState.ideogramEditTextBoxesEnabled
                                  ? true
                                  : promptState.ideogramSnapback ?? true
                              }
                              onChange={(e) =>
                                onPromptStateChange((prev) => ({
                                  ...prev,
                                  ideogramSnapback: e.target.checked,
                                }))
                              }
                              className="accent-brand-accent w-4 h-4 shrink-0 cursor-pointer"
                            />
                          </label>
                          {activeIdeogramDetailLora &&
                            !promptState.ideogramOutpaintEnabled &&
                            !promptState.ideogramEditBoxesEnabled &&
                            !promptState.ideogramEditTextBoxesEnabled &&
                            (promptState.ideogramSnapback ?? true) && (
                              <div className="flex items-center justify-between gap-2 px-2.5 py-1.5 rounded-lg bg-amber-500/10 border border-amber-500/35 text-[10px] text-amber-200">
                                <span>
                                  {t("prompt.section.snapbackRestoreWarn")}
                                </span>
                                <button
                                  type="button"
                                  onClick={() =>
                                    onPromptStateChange((prev) => ({
                                      ...prev,
                                      ideogramSnapback: false,
                                    }))
                                  }
                                  className="text-amber-300 hover:text-white underline font-bold shrink-0 cursor-pointer"
                                >
                                  {t("prompt.section.disableBtn")}
                                </button>
                              </div>
                            )}
                        </div>
                      )}
                    </div>
                  )}

                  {/* Negative Prompt (EN) — hidden in MiniMax H3 Turbo & Ideogram 4.6 (BasicGuider 1-pass) */}
                  {isVideosSection ? (
                    <div className="px-2.5 py-2 rounded-lg bg-brand-input/50 border border-brand-border/70 text-[11px] text-brand-muted leading-snug">
                      {t("prompt.section.videoNoNegNote")}
                    </div>
                  ) : section === "images" && (promptState.imageBaseModel || "base") === "ideogram46" ? (
                    <div className="px-2.5 py-2 rounded-lg bg-brand-input/50 border border-brand-border/70 text-[11px] text-brand-muted leading-snug">
                      {t("prompt.section.ideogramNoNegNote")}
                    </div>
                  ) : (
                  <div className="space-y-1.5">
                    <div className="flex items-center justify-between gap-2">
                      <span className="text-[11px] font-bold uppercase tracking-wider text-brand-muted">
                        {t("prompt.section.negPromptLabel")}
                      </span>
                      <div className="flex items-center space-x-1.5">
                        <span className="text-[10px] text-brand-muted/80 font-mono">
                          {promptState.draftMode
                            ? t("prompt.section.negOffDraft")
                            : section === "images" && (promptState.imageBaseModel || "base") === "moss_mix"
                            ? "CFG 2.5–4.0 (MOSS)"
                            : section === "images" && (promptState.imageBaseModel || "base") === "qwen_21"
                            ? "CFG 1.0 Turbo (Qwen 2.1)"
                            : promptState.nagStrength === "soft"
                            ? t("prompt.section.negNagSoft")
                            : promptState.nagStrength === "strict"
                            ? t("prompt.section.negNagStrict")
                            : "NAG 5.0"}
                        </span>
                        {promptState.negativePrompt && (
                          <button
                            type="button"
                            onClick={() =>
                              onPromptStateChange((prev) => ({
                                ...prev,
                                negativePrompt: "",
                                negativePromptIsAuto: false,
                              }))
                            }
                            className="p-1 rounded bg-brand-input hover:bg-brand-border text-brand-muted hover:text-white border border-brand-border/70 transition-colors cursor-pointer"
                            title={t("prompt.section.clearNegTitle")}
                          >
                            <Eraser className="w-3 h-3" />
                          </button>
                        )}
                      </div>
                    </div>
                    <textarea
                      value={promptState.negativePrompt ?? ""}
                      onChange={(e) => {
                        const val = e.target.value;
                        onPromptStateChange((prev) => ({
                          ...prev,
                          negativePrompt: val,
                          negativePromptIsAuto: false,
                        }));
                      }}
                      rows={2}
                      placeholder={t("prompt.section.negPlaceholder")}
                      className="w-full bg-brand-input border border-brand-border rounded-lg p-2.5 text-[11px] text-white/90 placeholder-brand-muted focus:outline-none focus:border-brand-accent transition-colors resize-y min-h-[52px] max-h-[180px] leading-relaxed font-mono"
                    />

                    {section === "images" && (promptState.imageBaseModel || "base") === "base" && (
                      <div
                        className="pt-1 flex items-center justify-between gap-2"
                        title={t("prompt.section.negStrictTip")}
                      >
                        <span className="text-[11px] font-bold text-white inline-flex items-center gap-1">
                          <span>{t("prompt.section.negStrictLabel")}</span>
                          <HelpCircle className="w-3 h-3 text-brand-muted/80 shrink-0" />
                        </span>
                        <div className="inline-flex rounded-md bg-black/40 p-0.5 border border-brand-border">
                          {(
                            [
                              { id: "soft" as const, label: t("prompt.section.negSoft") },
                              { id: "normal" as const, label: t("prompt.section.negNormal") },
                              { id: "strict" as const, label: t("prompt.section.negStrict") },
                            ]
                          ).map((opt) => {
                            const cur = promptState.nagStrength ?? "normal";
                            const active = cur === opt.id;
                            return (
                              <button
                                key={opt.id}
                                type="button"
                                onClick={() =>
                                  onPromptStateChange((prev) => ({
                                    ...prev,
                                    nagStrength: opt.id,
                                  }))
                                }
                                className={`px-2 py-0.5 rounded text-[10px] font-semibold transition-colors ${
                                  active
                                    ? "bg-brand-accent text-black font-bold"
                                    : "text-brand-muted hover:text-white"
                                }`}
                              >
                                {opt.label}
                              </button>
                            );
                          })}
                        </div>
                      </div>
                    )}
                  </div>
                  )}
                </div>
              )}
            </div>
            )}
          </>
        ) : (
          /* CharSheet framing settings */
          <div className="pt-2 border-t border-brand-border space-y-3">
            <div className="flex items-center justify-between">
              <span className="text-xs font-bold text-white uppercase tracking-wider">
                {t("prompt.section.frameSettingsHeading")}
              </span>
              <span className="text-[11px] text-brand-muted">{t("prompt.section.simpleModeBadge")}</span>
            </div>

            <div className="px-3 py-2 rounded-lg bg-brand-input/50 border border-brand-border text-[11px] text-brand-muted">
              {t("prompt.section.csHint")}
            </div>

            {/* Draft & Hires Fix 2x Cards */}
            {renderQualityCards()}

            {/* Character Sheet Controls (moved under Draft for cleaner right-hand canvas) */}
            {isCharSheetMode && (
              <div className="space-y-3 pt-2 border-t border-brand-border/60">
                {onCsClothingModeChange && (
                  <div className="space-y-1.5">
                    <label className="text-[11px] font-bold text-brand-muted uppercase tracking-wider block">
                      {t("prompt.section.clothingModeLabel")}
                    </label>
                    <div className="grid grid-cols-2 p-1 bg-brand-black rounded-lg border border-brand-border">
                      <button
                        type="button"
                        onClick={() => onCsClothingModeChange("clothed")}
                        className={`py-1.5 text-xs font-semibold rounded-md transition-all cursor-pointer ${
                          csClothingMode === "clothed"
                            ? "bg-brand-accent text-black font-extrabold shadow-sm"
                            : "text-brand-muted hover:text-white"
                        }`}
                      >
                        {t("prompt.section.clothedBtn")}
                      </button>
                      <button
                        type="button"
                        onClick={() => onCsClothingModeChange("no_clothing")}
                        title={
                          activeCharSheetModel === "qwen_21"
                            ? t("prompt.section.nudeQwenTip")
                            : t("prompt.section.nudeFluxTip")
                        }
                        className={`py-1.5 text-xs font-semibold rounded-md transition-all cursor-pointer ${
                          csClothingMode === "no_clothing"
                            ? "bg-brand-accent text-black font-extrabold shadow-sm"
                            : "text-brand-muted hover:text-white"
                        }`}
                      >
                        {t("prompt.section.nudeBtn")}
                      </button>
                    </div>
                  </div>
                )}

                {csClothingMode === "no_clothing" && onCsGenderChange && (
                  <div className="space-y-1.5">
                    <label
                      className="text-[11px] font-bold text-brand-muted uppercase tracking-wider block cursor-help"
                      title={t("prompt.section.genderTip")}
                    >
                      {t("prompt.section.genderLabel")}
                    </label>
                    <div className="grid grid-cols-4 p-0.5 bg-brand-black rounded-lg border border-brand-border gap-0.5">
                      {(
                        [
                          { id: "auto", label: t("prompt.section.genderAuto") },
                          { id: "male", label: t("prompt.section.genderMale") },
                          { id: "female", label: t("prompt.section.genderFemale") },
                          { id: "trans", label: t("prompt.section.genderTrans") },
                        ] as const
                      ).map((g) => (
                        <button
                          key={g.id}
                          type="button"
                          onClick={() => onCsGenderChange(g.id)}
                          className={`py-1.5 text-[11px] font-semibold rounded-md transition-all cursor-pointer ${
                            csGender === g.id
                              ? "bg-brand-accent text-black font-extrabold"
                              : "text-brand-muted hover:text-white"
                          }`}
                        >
                          {g.label}
                        </button>
                      ))}
                    </div>
                  </div>
                )}

                {onCsStyleChange && (
                  <div className="space-y-1.5">
                    <label className="text-[11px] font-bold text-brand-muted uppercase tracking-wider block">
                      {t("prompt.section.styleLabel")}
                    </label>
                    <div className={`grid gap-1.5 ${isCharSheetMode ? "grid-cols-2" : "grid-cols-4"}`}>
                      {(
                        [
                          { id: "reference" as StylePreset, label: t("prompt.section.styleRef") },
                          { id: "photorealism" as StylePreset, label: t("prompt.section.stylePhoto") },
                          { id: "anime" as StylePreset, label: t("prompt.section.styleAnime") },
                          { id: "3d" as StylePreset, label: t("prompt.section.style3d") },
                        ] as const
                      ).map((st) => {
                        const isSelected =
                          csStyle === st.id ||
                          (st.id === "reference" && csStyle === "as_reference") ||
                          (st.id === "3d" && csStyle === "three_d");
                        return (
                          <button
                            key={st.id}
                            type="button"
                            onClick={() => onCsStyleChange(st.id)}
                            className={`py-1.5 px-2 text-[11px] font-medium rounded-lg border transition-all text-center truncate cursor-pointer ${
                              isSelected
                                ? "bg-brand-accent text-black font-bold border-brand-accent"
                                : "bg-brand-input/40 text-brand-muted border-brand-border hover:text-white"
                            }`}
                          >
                            {st.label}
                          </button>
                        );
                      })}
                    </div>
                  </div>
                )}

                {onCsBackgroundChange && (
                  <div className="space-y-1.5">
                    <div className="flex items-center justify-between gap-2">
                      <label className="text-[11px] font-bold text-brand-muted uppercase tracking-wider block">
                        {t("prompt.section.csBgLabel")}
                      </label>
                      <span
                        className="text-[10px] text-brand-muted/80"
                        title={t("prompt.section.csBgTip")}
                      >
                        {csBackground === "gray" ? t("prompt.section.csBgGray") : t("prompt.section.csBgWhite")}
                      </span>
                    </div>
                    <div className="grid grid-cols-2 gap-1.5 p-1 bg-brand-black rounded-lg border border-brand-border">
                      {(
                        [
                          { id: "white" as CharacterSheetBackground, label: t("prompt.section.csBgWhiteBtn"), swatch: "bg-white border-zinc-400" },
                          { id: "gray" as CharacterSheetBackground, label: t("prompt.section.csBgGrayBtn"), swatch: "bg-[#B8B8B8] border-zinc-500" },
                        ] as const
                      ).map((bgOpt) => {
                        const isSelected = csBackground === bgOpt.id;
                        return (
                          <button
                            key={bgOpt.id}
                            type="button"
                            onClick={() => onCsBackgroundChange(bgOpt.id)}
                            title={
                              bgOpt.id === "gray"
                                ? t("prompt.section.csBgGrayHint")
                                : t("prompt.section.csBgWhiteHint")
                            }
                            className={`flex items-center justify-center gap-1.5 py-1.5 px-2 text-xs rounded-md transition-all cursor-pointer ${
                              isSelected
                                ? "bg-brand-accent text-black font-extrabold shadow-sm"
                                : "text-brand-muted hover:text-white font-semibold"
                            }`}
                          >
                            <span
                              className={`w-2.5 h-2.5 rounded-full border shrink-0 ${bgOpt.swatch}`}
                            />
                            <span>{bgOpt.label}</span>
                          </button>
                        );
                      })}
                    </div>
                  </div>
                )}

                {(csLayout === "head_6" || csLayout === "head6") && onCsExpressionsModeChange && (
                  <label
                    className={`flex items-center justify-between p-2.5 rounded-lg border cursor-pointer transition-all ${
                      csExpressionsMode
                        ? "border-brand-accent/50 bg-brand-accent/5"
                        : "border-brand-border bg-brand-input/30 hover:border-brand-muted"
                    }`}
                  >
                    <div className="pr-2">
                      <div className="text-xs font-bold text-white">
                        {t("prompt.section.csExprTitle")}
                      </div>
                      <div className="text-[10px] text-brand-muted">
                        {t("prompt.section.csExprDesc")}
                      </div>
                    </div>
                    <input
                      type="checkbox"
                      checked={csExpressionsMode}
                      onChange={(e) => onCsExpressionsModeChange(e.target.checked)}
                      className="accent-brand-accent cursor-pointer shrink-0"
                    />
                  </label>
                )}

                {(csLayout === "basic_4" ||
                  csLayout === "basic4" ||
                  csLayout === "standard_5" ||
                  csLayout === "standard5") &&
                  onCsSoftenBodyFacesChange && (
                    <label
                      title={t("prompt.section.csSoftenTip")}
                      className={`flex items-center justify-between p-2.5 rounded-lg border cursor-pointer transition-all ${
                        csSoftenBodyFaces
                          ? "border-brand-accent/50 bg-brand-accent/5"
                          : "border-brand-border bg-brand-input/30 hover:border-brand-muted"
                      }`}
                    >
                      <div className="pr-2">
                        <div className="text-xs font-bold text-white">
                          {t("prompt.section.csSoftenTitle")}
                        </div>
                        <div className="text-[10px] text-brand-muted">
                          {t("prompt.section.csSoftenDesc")}
                        </div>
                      </div>
                      <input
                        type="checkbox"
                        checked={csSoftenBodyFaces}
                        onChange={(e) => onCsSoftenBodyFacesChange(e.target.checked)}
                        className="accent-brand-accent cursor-pointer shrink-0"
                      />
                    </label>
                  )}

                {(csLayout === "outfit_4" || csLayout === "outfit4") && (
                  <div className="p-2.5 rounded-lg border border-brand-accent/35 bg-brand-accent/5 text-[11px] text-brand-muted leading-snug">
                    <span className="font-bold text-brand-accent">{t("prompt.section.csH3TipPrefix")}</span>{" "}
                    {t("prompt.section.csH3TipBody")}
                  </div>
                )}
              </div>
            )}
          </div>
        )}
      </div>

      {/* Sticky Bottom Generation CTA Bar: Compact Seed (Left) + Generate Button (Right) */}
      <div className="shrink-0 border-t border-brand-border bg-brand-card px-4 py-3 space-y-1.5">
        {(() => {
          const isBusy = isAnyBusy;
          const ctaDisabled = isEditMode
            ? isBusy || !hasEditBaseImage || !isComfyReady
            : isPixelArtPresetMode
            ? isBusy || !hasPresetBaseImage
            : isAdonisPresetMode
            ? isBusy ||
              !hasPresetBaseImage ||
              !isComfyReady ||
              (!isAdonisInstalled && adonisSettings?.mode !== "deep_qwen")
            : isPresetsMode
            ? isBusy || !hasPresetBaseImage || !isComfyReady
            : isCharSheetMode
            ? isBusy ||
              !isComfyReady ||
              (!hasCharSheetRef && !promptState.userPrompt.trim() && !promptState.promptEn.trim())
            : !canGenerateStandard;

          const ctaLabel = isParsingBusy
            ? t("prompt.section.ctaPrepPhoto")
            : isOtherGenerationBusy
            ? t("prompt.section.ctaBusy")
            : isEditMode
            ? promptState.isGenerating
              ? t("prompt.section.ctaEditing")
              : !isComfyReady
              ? t("prompt.section.ctaStarting")
              : isAnyOutpaintMode
              ? t("prompt.section.ctaExpand")
              : ideogramEditSubMode === "edit_box"
              ? t("prompt.section.ctaFixBox")
              : ideogramEditSubMode === "text_edit"
              ? t("prompt.section.ctaUpdateText")
              : t("prompt.section.ctaApplyEdits")
            : isPixelArtPresetMode
            ? promptState.isGenerating
              ? t(`presets.catalog.${activePresetKind}.busy` as any)
              : t(`presets.catalog.${activePresetKind}.cta` as any)
            : isPresetsMode
            ? promptState.isGenerating
              ? t(`presets.catalog.${activePresetKind}.busy` as any)
              : !isComfyReady
              ? t("prompt.section.ctaStarting")
              : t(`presets.catalog.${activePresetKind}.cta` as any)
            : isCharSheetMode
            ? promptState.isGenerating
              ? t("prompt.section.ctaSheetWorking")
              : !isComfyReady
              ? t("prompt.section.ctaStarting")
              : t("prompt.section.ctaCreateSheet")
            : promptState.isGenerating
            ? t("prompt.section.ctaGenerating")
            : !isComfyReady
            ? t("prompt.section.ctaStarting")
            : t("prompt.section.ctaGenerate");

          const ctaTitle = isOtherGenerationBusy
            ? t("prompt.section.ctaBusyTitle")
            : isEditMode
            ? isAnyOutpaintMode
              ? t("prompt.section.ctaExpandTitle")
              : ideogramEditSubMode === "edit_box"
              ? t("prompt.section.ctaFixBoxTitle")
              : ideogramEditSubMode === "text_edit"
              ? t("prompt.section.ctaUpdateTextTitle")
              : t("prompt.section.ctaEditTitle")
            : isCharSheetMode
            ? t("prompt.section.ctaSheetTitle")
            : !isComfyReady
            ? t("prompt.section.ctaEngineStartingTitle")
            : isVideoI2V && !hasVideoFirstFrame
            ? t("prompt.section.ctaNeedI2vFrameTitle")
            : isVideoFL2VA && (!hasVideoFirstFrame || !hasVideoLastFrame)
            ? t("prompt.section.ctaNeedFl2vaFramesTitle")
            : !hasPromptText && (isVideosSection || attachedImagesCount === 0)
            ? t("prompt.section.ctaNeedPromptTitle")
            : t("prompt.section.ctaStartTitle");

          const displaySeed =
            seedDraft !== null
              ? seedDraft
              : promptState.randomSeed
              ? ""
              : String(promptState.seed);

          return (
            <div className="flex items-stretch gap-2">
              {/* Compact Seed Control: hidden for deterministic CPU pixel_art_clean */}
              {!isPixelArtPresetMode && (
              <div
                className={`flex items-center gap-1 rounded-lg border px-1.5 py-1 w-[46%] max-w-[215px] min-w-[155px] shrink-0 transition-colors ${
                  promptState.randomSeed
                    ? "bg-brand-input/70 border-brand-border"
                    : "bg-brand-input border-brand-accent/60"
                }`}
              >
                <button
                  type="button"
                  onClick={() => {
                    setSeedDraft(null);
                    onPromptStateChange((prev) => ({
                      ...prev,
                      randomSeed: !prev.randomSeed,
                      seed:
                        prev.randomSeed && prev.seed > 0
                          ? prev.seed
                          : Math.floor(10000000 + Math.random() * 89999999),
                    }));
                  }}
                  className={`shrink-0 px-1.5 py-1.5 rounded border text-[11px] flex items-center gap-1 transition-colors ${
                    !promptState.randomSeed
                      ? "bg-brand-accent/15 text-brand-accent border-brand-accent/50 font-bold"
                      : "bg-brand-card text-brand-muted border-brand-border hover:text-white"
                  }`}
                  title={
                    promptState.randomSeed
                      ? t("prompt.section.seedRandomTip")
                      : t("prompt.section.seedFixedTip")
                  }
                >
                  {promptState.randomSeed ? (
                    <Dices className="w-3.5 h-3.5" />
                  ) : (
                    <Lock className="w-3.5 h-3.5" />
                  )}
                  <span className="hidden sm:inline">
                    {promptState.randomSeed ? t("prompt.section.seedRandom") : t("prompt.section.seedFixed")}
                  </span>
                </button>

                <input
                  type="text"
                  inputMode="numeric"
                  aria-label={t("prompt.section.seedAria")}
                  value={displaySeed}
                  placeholder={t("prompt.section.seedPlaceholder")}
                  onFocus={() => {
                    if (seedDraft === null) {
                      setSeedDraft(promptState.randomSeed ? "" : String(promptState.seed));
                    }
                  }}
                  onChange={(e) => {
                    const digits = e.target.value.replace(/\D+/g, "").slice(0, 12);
                    setSeedDraft(digits);
                    if (digits.length > 0) {
                      const num = Number.parseInt(digits, 10);
                      if (Number.isFinite(num)) {
                        onPromptStateChange((prev) => ({
                          ...prev,
                          randomSeed: false,
                          seed: num,
                        }));
                      }
                    }
                  }}
                  onBlur={() => {
                    if (seedDraft !== null) {
                      const digits = seedDraft.trim();
                      if (digits.length === 0) {
                        onPromptStateChange((prev) => ({
                          ...prev,
                          randomSeed: true,
                        }));
                      } else {
                        const num = Number.parseInt(digits, 10);
                        if (Number.isFinite(num)) {
                          onPromptStateChange((prev) => ({
                            ...prev,
                            randomSeed: false,
                            seed: num,
                          }));
                        }
                      }
                      setSeedDraft(null);
                    }
                  }}
                  onKeyDown={(e) => {
                    if (e.key === "Enter") {
                      e.currentTarget.blur();
                    } else if (e.key === "Escape") {
                      setSeedDraft(null);
                      e.currentTarget.blur();
                    }
                  }}
                  className="flex-1 min-w-0 bg-transparent text-xs font-mono text-white placeholder:text-brand-muted/75 focus:outline-none px-1"
                  title={t("prompt.section.seedInputTip")}
                />

                {!promptState.randomSeed && (
                  <button
                    type="button"
                    onClick={() => {
                      setSeedDraft(null);
                      onPromptStateChange((prev) => ({
                        ...prev,
                        randomSeed: false,
                        seed: Math.floor(10000000 + Math.random() * 89999999),
                      }));
                    }}
                    className="shrink-0 p-1 rounded text-brand-muted hover:text-brand-accent transition-colors"
                    title={t("prompt.section.newSeedTip")}
                    aria-label={t("prompt.section.newSeedAria")}
                  >
                    <Dices className="w-3.5 h-3.5" />
                  </button>
                )}
              </div>
              )}

              {/* Reduced-width Primary Generate Button */}
              <button
                type="button"
                onClick={onGenerate}
                disabled={ctaDisabled}
                title={ctaTitle}
                className="flex-1 min-w-0 py-2.5 px-2.5 shadow-[0_0_18px_rgb(var(--brand-accent)/0.35)] border border-brand-accent bg-brand-accent hover:bg-brand-accent-hover text-[var(--brand-on-accent)] font-extrabold text-[13px] rounded-lg transition-all flex items-center justify-center gap-1.5 disabled:opacity-45 disabled:shadow-none disabled:cursor-not-allowed whitespace-nowrap"
              >
                <Send className={`w-4 h-4 shrink-0 ${promptState.isGenerating ? "animate-pulse" : ""}`} />
                <span className="truncate">{ctaLabel}</span>
              </button>
              {onEnqueueCurrentJob && !isCharSheetMode && !isPresetsMode && (
                <button
                  type="button"
                  onClick={onEnqueueCurrentJob}
                  title={t("prompt.section.queueAddTip")}
                  aria-label={t("prompt.section.queueAddAria")}
                  className="shrink-0 px-2 py-2.5 rounded-lg bg-brand-input hover:bg-brand-border border border-brand-border text-brand-accent hover:text-white transition-colors cursor-pointer flex items-center justify-center"
                >
                  <ListPlus className="w-4 h-4" />
                </button>
              )}
            </div>
          );
        })()}
        {!isPixelArtPresetMode && (
          <div className="flex flex-wrap items-center justify-end gap-1.5 px-0.5">
            {section === "images" &&
              (imageTab === "txt2img" || imageTab === "ref2img" || imageTab === "edit") &&
              promptState.imageBaseModel === "qwen_21" && (
                <button
                  type="button"
                  onClick={() =>
                    onPromptStateChange((prev) => ({
                      ...prev,
                      transparentBg: !prev.transparentBg,
                    }))
                  }
                  aria-pressed={Boolean(promptState.transparentBg)}
                  title={t("prompt.section.transparentBgTip")}
                  className={`inline-flex items-center gap-1.5 px-2 py-1 rounded-lg border text-[10px] font-bold transition-all cursor-pointer whitespace-nowrap shrink-0 ${
                    promptState.transparentBg
                      ? "bg-brand-accent/15 border-brand-accent/60 text-brand-accent hover:bg-brand-accent/20"
                      : "bg-brand-input/70 border-brand-border text-brand-muted hover:text-brand-text hover:border-brand-border-light"
                  }`}
                >
                  <Grid2x2 className="w-3 h-3 shrink-0" />
                  <span>{t("prompt.section.transparentBgLabel")}</span>
                  <span
                    className={`w-1.5 h-1.5 rounded-full transition-colors ${
                      promptState.transparentBg ? "bg-brand-accent" : "bg-brand-muted/50"
                    }`}
                  />
                </button>
              )}
            {watermarkConfig && onToggleWatermark && onOpenWatermarkSettings && (
              <WatermarkTogglePill
                config={watermarkConfig}
                enabled={Boolean(watermarkConfig.enabled_by_default)}
                onToggle={onToggleWatermark}
                onOpenSettings={onOpenWatermarkSettings}
                compact
              />
            )}
          </div>
        )}
        {vramEstimate && !isPixelArtPresetMode && (
          <div
            title={vramEstimate.hint_ru}
            className="flex items-center justify-between gap-2 px-2 py-1 rounded-lg bg-brand-black/60 border border-brand-border/70 text-[10px]"
          >
            <span className="flex items-center gap-1.5 min-w-0 truncate text-brand-muted">
              <span
                className={`w-2 h-2 rounded-full shrink-0 ${
                  vramEstimate.verdict === "fits"
                    ? "bg-emerald-400"
                    : vramEstimate.verdict === "offload"
                    ? "bg-amber-400"
                    : "bg-rose-500"
                }`}
              />
              <span className="truncate">
                VRAM:{" "}
                <strong
                  className={
                    vramEstimate.verdict === "fits"
                      ? "text-emerald-300"
                      : vramEstimate.verdict === "offload"
                      ? "text-amber-300"
                      : "text-rose-300"
                  }
                >
                  {vramEstimate.label_ru}
                </strong>{" "}
                <span className="font-mono">
                  (~{vramEstimate.required_gb.toFixed(1)} / {vramEstimate.effective_free_gb.toFixed(1)} {t("prompt.section.gbUnit")})
                </span>
              </span>
            </span>
            {vramEstimate.verdict === "oom_risk" && vramEstimate.suggested_action_label && (
              <button
                type="button"
                onClick={() => {
                  if (isVideosSection) {
                    onPromptStateChange((prev) => ({
                      ...prev,
                      videoWidth: prev.videoAspectRatio === "9:16" ? 480 : 832,
                      videoHeight: prev.videoAspectRatio === "9:16" ? 832 : 480,
                    }));
                  } else if (promptState.hiresFix) {
                    onPromptStateChange((prev) => ({
                      ...prev,
                      hiresFix: false,
                    }));
                  } else {
                    onPromptStateChange((prev) => ({
                      ...prev,
                      draftMode: true,
                    }));
                  }
                }}
                className="px-1.5 py-0.5 rounded bg-rose-500/20 hover:bg-rose-500/30 border border-rose-500/50 text-rose-200 font-bold shrink-0 cursor-pointer"
              >
                {vramEstimate.suggested_action_label}
              </button>
            )}
          </div>
        )}
        {isOtherGenerationBusy && (
          <p className="text-[11px] text-amber-400 text-center">
            {t("prompt.section.hintBusy")}
          </p>
        )}
        {!isOtherGenerationBusy && !isComfyReady && !isPixelArtPresetMode && (
          <p className="text-[11px] text-amber-400 text-center">
            {t("prompt.section.hintStarting")}
          </p>
        )}
        {isComfyReady && isVideoI2V && !hasVideoFirstFrame && (
          <p className="text-[11px] text-amber-400/90 text-center">
            {t("prompt.section.hintNeedI2v")}
          </p>
        )}
        {isComfyReady && isVideoFL2VA && (!hasVideoFirstFrame || !hasVideoLastFrame) && (
          <p className="text-[11px] text-amber-400/90 text-center">
            {t("prompt.section.hintNeedFl2va")}
          </p>
        )}
        {!isEditMode && !isCharSheetMode && !isPresetsMode && !missingRequiredVideoFrames && isComfyReady && !hasPromptText && (isVideosSection || attachedImagesCount === 0) && (
          <p className="text-[11px] text-brand-muted text-center">
            {t("prompt.section.hintNeedPrompt")}
          </p>
        )}
      </div>

      <LoraPickerModal
        isOpen={showLoraModal}
        onClose={() => setShowLoraModal(false)}
        section={section}
        activeTab={section === "images" ? imageTab : undefined}
        imageBaseModel={isCharSheetMode ? activeCharSheetModel : promptState.imageBaseModel || "base"}
        loraMode={promptState.loraMode}
        loras={promptState.loras}
        registryLoras={registryLoras}
        isLoadingLoras={isLoadingLoras}
        onLoraModeChange={handleLoraModeChange}
        onPickLora={handlePickLora}
        onAddManualLora={handleAddManualLora}
        onRemoveLora={handleRemoveLora}
        onLoraWeightChange={handleLoraWeightChange}
        onClearAllLoras={handleClearAllLoras}
        getLoraBounds={getLoraBounds}
      />
      </div>

      {/* Dedicated Right Resize Handle (separate column so it never overlaps the vertical scrollbar) */}
      <div
        onMouseDown={(e) => {
          e.preventDefault();
          startDragResize({
            axis: "x",
            initialSize: panelWidth,
            min: 360,
            max: 760,
            startClientPos: e.clientX,
            onResize: setPanelWidth,
            onCommit: (val) => writeStoredSize(LAYOUT_STORAGE_KEYS.promptPanelWidth, val),
          });
        }}
        title={t("prompt.section.resizeHandleTitle")}
        className="w-1.5 shrink-0 h-full cursor-col-resize border-l border-brand-border hover:bg-brand-accent/60 active:bg-brand-accent transition-colors"
      />
    </div>
  );
};
