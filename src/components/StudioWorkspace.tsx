import React, { useCallback, useEffect, useRef, useState } from "react";
import {
  IdeogramEditPanel,
  computeIdeogramOutpaintDims,
  resolveIdeogramEditSubMode,
} from "./IdeogramEditPanel";
import { IdeogramBoxCanvas } from "./IdeogramBoxCanvas";
import { IdeogramOutpaintCanvas } from "./IdeogramOutpaintCanvas";
import { IdeogramTextLayoutEditor } from "./IdeogramTextLayoutEditor";
import {
  Wand2,
  Layers,
  Scissors,
  Users,
  Film,
  Camera,
  Play,
  Upload,
  Sparkles,
  Image as ImageIcon,
  Video as VideoIcon,
  Plus,
  X,
  FolderOpen,
  Volume2,
  Music,
  AlertCircle,
  Trash2,
  ArrowLeftRight,
  CheckCircle2,
  Columns2,
  SlidersHorizontal,
  PenTool,
  Pause,
  Loader2,
  VolumeX,
  Zap,
  Download,
  UserCheck,
  HelpCircle,
  Shirt,
  Check,
  Save,
} from "lucide-react";
import { useSlotCutoutPreviews } from "../hooks/useSlotCutoutPreviews";
import { useI18n } from "../i18n";
import {
  CharacterCard,
  EnhanceTemperatureMode,
  ImageBaseModel,
  ImageTab,
  MainSection,
  PromptState,
  VideoTab,
  snapMinimaxDuration,
} from "../types/prompt";
import type { CivitaiApplyPayload } from "../types/civitai";
import { CivitaiPromptExplorerModal } from "./modals/CivitaiPromptExplorerModal";
import {
  ActivePresetKind,
  AdonisRestoreSettings,
  PixelArtCleanSettings,
  SmartPresetOptionsState,
  CharacterSheetBackground,
  CharacterSheetPanel,
  ClothingMode,
  EditPresetId,
  GenerationProgressPayload,
  LayoutPreset,
  OutpaintPad,
  RefSlotProcessMode,
  StylePreset,
} from "../types/generation";
import { AssetRecord } from "../types/gallery";
import { LogType } from "../types/installer";
import { LoraRegistryItem } from "../types/lora";
import type { AppliedSmartPresetInfo } from "./generation/EditSmartPresetBar";
import { PresetsCanvasSection } from "./generation/PresetsCanvasSection";
import type { EditSmartPresetSummary, EditTextMode } from "../utils/tauri";
import { PromptSection } from "./PromptSection";
import { GenerationProgressBar } from "./generation/GenerationProgressBar";
import {
  GenerationResultPreview,
  SessionFrame,
} from "./generation/GenerationResultPreview";
import { CharacterSheetSection } from "./generation/CharacterSheetSection";
import { MaskCanvas } from "./generation/MaskCanvas";
import { BeforeAfterSlider } from "./generation/BeforeAfterSlider";
import {
  EditLayerBlendCanvas,
  type EditLayerBlendCanvasHandle,
} from "./generation/EditLayerBlendCanvas";
import { AssetPickerModal } from "./modals/AssetPickerModal";
import { VideoToPromptModal } from "./modals/VideoToPromptModal";
import { StudioGuideModal } from "./modals/StudioGuideModal";
import type { StudioGuideId } from "../data/studioGuides";
import type { AiAgentProgressPayload } from "../utils/tauri";
import { DirectorWorkspace } from "./director/DirectorWorkspace";
import { VideoRemasterView } from "./VideoRemasterView";
import { CharacterSwapView } from "./CharacterSwapView";
import { SystemSpecs } from "../types/hardware";
import { WatermarkConfig } from "../types/watermark";
import {
  convertFileSrc,
  extractPromptFromImage,
  isTauri,
  pickAudioFile,
  pickImageFile,
  pickMultipleImageFiles,
  pickVideoFile,
  saveDroppedTempMedia,
} from "../utils/tauri";
import { readImageFileAsDataUrl, readImageFilesAsDataUrls } from "../utils/imageFile";

interface StudioWorkspaceProps {
  workspacePath?: string;
  section: MainSection;
  onSectionChange: (sec: MainSection) => void;
  imageTab: ImageTab;
  onImageTabChange: (tab: ImageTab) => void;
  videoTab: VideoTab;
  onVideoTabChange: (tab: VideoTab) => void;
  promptState: PromptState;
  onPromptStateChange: (updater: (prev: PromptState) => PromptState) => void;
  onSendDirect: () => void;
  onEnhancePrompt: (mode?: EnhanceTemperatureMode) => void;
  onGenerate: () => void;
  onCancelGeneration: () => void;
  generationProgress?: GenerationProgressPayload | null;
  currentResult?: SessionFrame | null;
  sessionFrames: SessionFrame[];
  onSelectSessionFrame: (frame: SessionFrame) => void;
  onOpenInExplorer?: (filePath: string) => void;
  onToggleFavorite?: (frame: SessionFrame) => Promise<void> | void;
  onRetryWithNewSeed?: () => void;
  // Reference-to-Image Tab State
  refImages: string[];
  onRefImagesChange: (imgs: string[]) => void;
  refImageModes?: RefSlotProcessMode[];
  onRefImageModesChange?: (modes: RefSlotProcessMode[]) => void;
  // Image Edit Tab State
  editBaseImage: string | null;
  onEditBaseImageChange: (url: string | null) => void;
  presetBaseImage: string | null;
  onPresetBaseImageChange: (url: string | null) => void;
  presetSourceDims: { width: number; height: number } | null;
  onPresetSourceDimsChange: (dims: { width: number; height: number } | null) => void;
  activePresetKind?: ActivePresetKind;
  onActivePresetKindChange?: (kind: ActivePresetKind) => void;
  smartPresetOptions?: SmartPresetOptionsState;
  onSmartPresetOptionsChange?: (patch: Partial<SmartPresetOptionsState>) => void;
  pixelArtSettings?: PixelArtCleanSettings;
  onPixelArtSettingsChange?: (patch: Partial<PixelArtCleanSettings>) => void;
  onRequestInstallHumanParser?: () => void;
  isInstallingHumanParser?: boolean;
  isAdonisInstalled?: boolean;
  isInstallingAdonis?: boolean;
  adonisInstallProgress?: { message: string; percent: number } | null;
  onInstallAdonis?: () => void;
  adonisSettings?: AdonisRestoreSettings;
  onAdonisSettingsChange?: (next: AdonisRestoreSettings) => void;
  editMaskDataUrl: string | null;
  onEditMaskDataUrlChange: (mask: string | null) => void;
  lastEditMaskDataUrl?: string | null;
  onRestoreLastEditMask?: () => void;
  editDenoise: number;
  onEditDenoiseChange: (denoise: number) => void;
  editSourceDims?: { width: number; height: number } | null;
  editPreset?: EditPresetId;
  onEditPresetChange?: (preset: EditPresetId) => void;
  editRefImages?: string[];
  onEditRefImagesChange?: (imgs: string[]) => void;
  editRefModes?: RefSlotProcessMode[];
  onEditRefModesChange?: (modes: RefSlotProcessMode[]) => void;
  editExpandMode?: boolean;
  onEditExpandModeChange?: (val: boolean) => void;
  editOutpaintPad?: OutpaintPad | null;
  onEditOutpaintPadChange?: (pad: OutpaintPad | null) => void;
  onAcceptEditResult?: (overrideImagePath?: string) => void;
  onSaveEditToGallery?: (opts: { bytes?: Uint8Array; sourcePath?: string }) => Promise<boolean> | boolean;
  onClearEditResult?: () => void;
  onClearResult?: () => void;
  // Character Sheet Tab State
  csLayout: LayoutPreset;
  onCsLayoutChange: (layout: LayoutPreset) => void;
  csClothingMode: ClothingMode;
  onCsClothingModeChange: (mode: ClothingMode) => void;
  csStyle: StylePreset;
  onCsStyleChange: (style: StylePreset) => void;
  csBackground?: CharacterSheetBackground;
  onCsBackgroundChange?: (bg: CharacterSheetBackground) => void;
  csCharRef: string | null;
  onCsCharRefChange: (url: string | null) => void;
  csCharRefs?: string[];
  onCsCharRefsChange?: (urls: string[]) => void;
  csOutfitRef: string | null;
  onCsOutfitRefChange: (url: string | null) => void;
  csOutfitRefMode?: RefSlotProcessMode;
  onCsOutfitRefModeChange?: (mode: RefSlotProcessMode) => void;
  isHumanParserInstalled?: boolean;
  isParsingBusy?: boolean;
  onParsingBusyChange?: (busy: boolean) => void;
  onRequestDownloadHumanParser?: () => void;
  csExpressionsMode?: boolean;
  onCsExpressionsModeChange?: (val: boolean) => void;
  csSoftenBodyFaces?: boolean;
  onCsSoftenBodyFacesChange?: (val: boolean) => void;
  csGender?: "auto" | "male" | "female" | "trans";
  onCsGenderChange?: (g: "auto" | "male" | "female" | "trans") => void;
  // Video State
  videoFirstFrame: string | null;
  onVideoFirstFrameChange: (url: string | null) => void;
  videoLastFrame: string | null;
  onVideoLastFrameChange: (url: string | null) => void;
  videoRefImages?: string[];
  onVideoRefImagesChange?: (imgs: string[]) => void;
  videoRefVideos?: string[];
  onVideoRefVideosChange?: (vids: string[]) => void;
  videoRefVideoAudioFlags?: boolean[];
  onVideoRefVideoAudioFlagsChange?: (flags: boolean[]) => void;
  videoRefAudios?: string[];
  onVideoRefAudiosChange?: (auds: string[]) => void;
  videoRefImageSize?: "match" | "max";
  onVideoRefImageSizeChange?: (size: "match" | "max") => void;
  isCodecOpsdInstalled?: boolean;
  codecOpsdMode?: "off" | "standard" | "extra";
  onCodecOpsdModeChange?: (mode: "off" | "standard" | "extra") => void;
  isInstallingCodecOpsd?: boolean;
  codecOpsdInstallProgress?: { percent: number; message: string } | null;
  onInstallCodecOpsd?: () => Promise<void> | void;
  // Cross-tab actions
  onSendToEdit?: (imageUrl: string, filePath?: string) => void;
  onSendToVideoI2V?: (imageUrl: string, filePath?: string) => void;
  onSendToVideoRef2VA?: (imageUrl: string, filePath?: string) => void;
  onSendPanelsToVideoRef2VA?: (panels: CharacterSheetPanel[], append?: boolean) => void;
  onOpenGallery?: (slot: string) => void;
  onExtractLastFrameAndContinueI2V?: (videoPath?: string) => Promise<void> | void;
  onAddLog?: (msg: string, level?: LogType) => void;
  registryLoras?: LoraRegistryItem[];
  onRefreshLorasRegistry?: () => Promise<void> | void;
  hasCivitaiApiKey?: boolean;
  onOpenSettings?: () => void;
  gpuVramGb?: number;
  onOpenConsole?: () => void;
  comfyStatus?: string;
  isMossInstalled?: boolean;
  onOpenMossDownload?: () => void;
  isQwen21Installed?: boolean;
  onOpenQwen21Download?: () => void;
  isIdeogram46Installed?: boolean;
  isIdeogram46OutpaintLoraInstalled?: boolean;
  isDownloadingIdeogramOutpaint?: boolean;
  onDownloadIdeogram46OutpaintLora?: () => void;
  isSam3Installed?: boolean;
  isMiganInstalled?: boolean;
  isDownloadingSam3?: boolean;
  isDownloadingMigan?: boolean;
  isMagicErasing?: boolean;
  onDownloadSam3?: () => void;
  onDownloadMigan?: () => void;
  onMagicErase?: (maskDataUrl: string) => Promise<void> | void;
  onOpenComparisonGrid?: () => void;
  onEnqueueCurrentJob?: () => void;
  onOpenIdeogram46Download?: () => void;
  isSeedvr2Installed?: boolean;
  seedvr2UnetName?: string;
  onOpenSeedvr2Download?: () => void;
  supportsRtxVsr?: boolean;
  isRtxVsrInstalled?: boolean;
  isSingularityV2Installed?: boolean;
  is10ErosInstalled?: boolean;
  isV3VideoTier?: boolean;
  onOpenVideoModelDownload?: (model: "singularity_v2" | "10eros_turbo") => void;
  onOpenRtxVsrDownload?: () => void;
  watermarkConfig?: WatermarkConfig;
  onToggleWatermark?: (next: boolean) => void;
  onOpenWatermarkSettings?: () => void;
  generationStartedAtMs?: number | null;
  generationEtaKey?: string | null;
  onUpscaleFrame?: (
    frame: SessionFrame,
    scale: 2 | 4,
    method: "nomos" | "seedvr2"
  ) => Promise<void> | void;
  onRefineDetailsFrame?: (frame: SessionFrame) => Promise<void> | void;
  onSendToRestoreFrame?: (frame: SessionFrame) => void;
  onUpscaleVideoFrame?: (
    frame: SessionFrame,
    method: "rtx_vsr" | "fast" | "quality",
    targetPreset: "fullhd" | "2x"
  ) => Promise<void> | void;
  onSendToRemaster2k?: (videoPath: string) => void;
  onSendToCharSwap?: (videoPath: string) => void;
  specs?: SystemSpecs | null;
  isRegenerate2kInstalled?: boolean;
  isCharacterSwapInstalled?: boolean;
  isWhisperInstalled?: boolean;
  onWhisperInstalledChange?: (installed: boolean) => void;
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
  remasterSourcePath?: string | null;
  onConsumeRemasterSource?: () => void;
  onRegenerate2kInstalledChange?: (installed: boolean) => void;
  charSwapSourcePath?: string | null;
  charSwapCharacterId?: string | null;
  onConsumeCharSwapSource?: () => void;
  onConsumeCharSwapCharacter?: () => void;
  onCharacterSwapInstalledChange?: (installed: boolean) => void;
  onRestartComfy?: () => Promise<void> | void;
  onNavigateToGallery?: () => void;
  charactersVersion?: number;
  onOpenCharacterManager?: () => void;
  onPickCharacter?: (card: CharacterCard) => void;
  onSaveAsCharacter?: (frame: SessionFrame, panels?: CharacterSheetPanel[]) => void;
  isGenerationBusy?: boolean;
  onCharSwapActiveJobChange?: (jobId: string | null) => void;
  onRemasterActiveJobChange?: (jobId: string | null) => void;
  onDirectorBusyChange?: (busy: boolean) => void;
  onDirectorStatusChange?: (status: string | null) => void;
  aiAgentProgress?: AiAgentProgressPayload | null;
}

export const StudioWorkspace: React.FC<StudioWorkspaceProps> = ({
  workspacePath,
  section,
  onSectionChange: _onSectionChange,
  imageTab,
  onImageTabChange,
  videoTab,
  onVideoTabChange,
  promptState,
  onPromptStateChange,
  onSendDirect,
  onEnhancePrompt,
  onGenerate,
  onCancelGeneration,
  generationProgress,
  currentResult,
  sessionFrames,
  onSelectSessionFrame,
  onOpenInExplorer,
  onToggleFavorite,
  onRetryWithNewSeed,
  refImages,
  onRefImagesChange,
  refImageModes = [],
  onRefImageModesChange,
  editBaseImage,
  onEditBaseImageChange,
  presetBaseImage,
  onPresetBaseImageChange,
  presetSourceDims,
  onPresetSourceDimsChange,
  activePresetKind = "art2real",
  onActivePresetKindChange,
  smartPresetOptions,
  onSmartPresetOptionsChange,
  pixelArtSettings,
  onPixelArtSettingsChange,
  onRequestInstallHumanParser,
  isInstallingHumanParser = false,
  isAdonisInstalled = false,
  isInstallingAdonis = false,
  adonisInstallProgress = null,
  onInstallAdonis,
  adonisSettings,
  onAdonisSettingsChange,
  editMaskDataUrl,
  onEditMaskDataUrlChange,
  lastEditMaskDataUrl = null,
  onRestoreLastEditMask,
  editDenoise,
  onEditDenoiseChange,
  editSourceDims = null,
  editPreset = "general",
  onEditPresetChange,
  editRefImages = [],
  onEditRefImagesChange,
  editRefModes = [],
  onEditRefModesChange,
  editExpandMode = false,
  onEditExpandModeChange,
  editOutpaintPad = null,
  onEditOutpaintPadChange,
  onAcceptEditResult,
  onSaveEditToGallery,
  onClearEditResult,
  onClearResult,
  csLayout,
  onCsLayoutChange,
  csClothingMode,
  onCsClothingModeChange,
  csStyle,
  onCsStyleChange,
  csBackground = "white",
  onCsBackgroundChange,
  csCharRef,
  onCsCharRefChange,
  csCharRefs = ["", "", ""],
  onCsCharRefsChange,
  csOutfitRef,
  onCsOutfitRefChange,
  csOutfitRefMode = "as_is",
  onCsOutfitRefModeChange,
  isHumanParserInstalled = false,
  isParsingBusy = false,
  onParsingBusyChange,
  onRequestDownloadHumanParser,
  csExpressionsMode = false,
  onCsExpressionsModeChange,
  csSoftenBodyFaces = false,
  onCsSoftenBodyFacesChange,
  csGender = "auto",
  onCsGenderChange,
  videoFirstFrame,
  onVideoFirstFrameChange,
  videoLastFrame,
  onVideoLastFrameChange,
  videoRefImages = [],
  onVideoRefImagesChange,
  videoRefVideos = [],
  onVideoRefVideosChange,
  videoRefVideoAudioFlags = [],
  onVideoRefVideoAudioFlagsChange,
  videoRefAudios = [],
  onVideoRefAudiosChange,
  videoRefImageSize = "match",
  onVideoRefImageSizeChange,
  isCodecOpsdInstalled = false,
  codecOpsdMode = "extra",
  onCodecOpsdModeChange,
  isInstallingCodecOpsd = false,
  codecOpsdInstallProgress = null,
  onInstallCodecOpsd,
  onSendToEdit,
  onSendToVideoI2V,
  onSendToVideoRef2VA,
  onSendPanelsToVideoRef2VA,
  onOpenGallery,
  onExtractLastFrameAndContinueI2V,
  onAddLog,
  registryLoras,
  onRefreshLorasRegistry,
  hasCivitaiApiKey = false,
  onOpenSettings,
  gpuVramGb,
  onOpenConsole,
  comfyStatus = "running",
  isMossInstalled = false,
  onOpenMossDownload,
  isQwen21Installed = false,
  onOpenQwen21Download,
  isIdeogram46Installed = false,
  isIdeogram46OutpaintLoraInstalled = false,
  isDownloadingIdeogramOutpaint = false,
  onDownloadIdeogram46OutpaintLora,
  isSam3Installed = false,
  isMiganInstalled = false,
  isDownloadingSam3 = false,
  isDownloadingMigan = false,
  isMagicErasing = false,
  onDownloadSam3,
  onDownloadMigan,
  onMagicErase,
  onOpenComparisonGrid,
  onEnqueueCurrentJob,
  onOpenIdeogram46Download,
  isSeedvr2Installed = false,
  seedvr2UnetName,
  onOpenSeedvr2Download,
  supportsRtxVsr = false,
  isRtxVsrInstalled = false,
  isSingularityV2Installed = false,
  is10ErosInstalled = false,
  isV3VideoTier = false,
  onOpenVideoModelDownload,
  onOpenRtxVsrDownload,
  watermarkConfig,
  onToggleWatermark,
  onOpenWatermarkSettings,
  generationStartedAtMs = null,
  generationEtaKey = null,
  onUpscaleFrame,
  onRefineDetailsFrame,
  onSendToRestoreFrame,
  onUpscaleVideoFrame,
  onSendToRemaster2k,
  onSendToCharSwap,
  specs = null,
  isRegenerate2kInstalled = false,
  isCharacterSwapInstalled = false,
  isWhisperInstalled = false,
  onWhisperInstalledChange,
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
  remasterSourcePath = null,
  onConsumeRemasterSource,
  onRegenerate2kInstalledChange,
  charSwapSourcePath = null,
  charSwapCharacterId = null,
  onConsumeCharSwapSource,
  onConsumeCharSwapCharacter,
  onCharacterSwapInstalledChange,
  onRestartComfy,
  onNavigateToGallery,
  charactersVersion = 0,
  onOpenCharacterManager,
  onPickCharacter,
  onSaveAsCharacter,
  isGenerationBusy = false,
  onCharSwapActiveJobChange,
  onRemasterActiveJobChange,
  onDirectorBusyChange,
  onDirectorStatusChange,
  aiAgentProgress = null,
}) => {
  const refFileInputRef = useRef<HTMLInputElement>(null);
  const videoFirstInputRef = useRef<HTMLInputElement>(null);
  const videoLastInputRef = useRef<HTMLInputElement>(null);
  const videoRefFilesInputRef = useRef<HTMLInputElement>(null);
  const videoRefReplaceInputRef = useRef<HTMLInputElement>(null);
  const videoAudioInputRef = useRef<HTMLInputElement>(null);

  // Asset Picker Modal State
  const [isPickerOpen, setIsPickerOpen] = useState(false);
  const [pickerSlot, setPickerSlot] = useState<string | null>(null);
  const { t } = useI18n();
  const [pickerTitle, setPickerTitle] = useState(() => t("images.workspace.pickerDefaultTitle"));
  const [attachmentError, setAttachmentError] = useState<string | null>(null);
  const [activeGuideId, setActiveGuideId] = useState<StudioGuideId | null>(null);

  const currentGuideId: StudioGuideId | null = (() => {
    if (section === "images") {
      return imageTab === "presets" ? null : imageTab;
    }
    switch (videoTab) {
      case "txt2vid":
        return "txt2vid";
      case "img2vid":
        return "img2vid";
      case "flf2vid":
        return "first_last";
      case "ref2vid":
        return "ref2va";
      case "remaster2k":
        return "remaster2k";
      case "director":
      case "charswap":
      default:
        return null;
    }
  })();

  const reportAttachmentError = (msg: string) => {
    setAttachmentError(msg);
    onAddLog?.(t("images.workspace.errAttachPrefix", { msg }), "error");
  };

  const clearAttachmentError = () => {
    if (attachmentError) setAttachmentError(null);
  };

  const [activeSlotMenu, setActiveSlotMenu] = useState<string | null>(null);
  const [targetRefSlot, setTargetRefSlot] = useState<number>(0);
  const [targetVideoRefSlot, setTargetVideoRefSlot] = useState<number>(0);
  const [dragOverSlot, setDragOverSlot] = useState<string | null>(null);
  const [editViewMode, setEditViewMode] = useState<"editor" | "compare" | "blend" | "side_by_side">("compare");
  const editBlendCanvasRef = useRef<EditLayerBlendCanvasHandle | null>(null);
  const videoRefVideoInputRef = useRef<HTMLInputElement>(null);
  const [ref2vaHoverPreview, setRef2vaHoverPreview] = useState<{
    src: string;
    top: number;
    left: number;
  } | null>(null);
  const [playingAudioIdx, setPlayingAudioIdx] = useState<number | null>(null);
  const audioPreviewRef = useRef<HTMLAudioElement | null>(null);

  useEffect(() => {
    return () => {
      if (audioPreviewRef.current) {
        audioPreviewRef.current.pause();
        audioPreviewRef.current = null;
      }
    };
  }, []);

  const totalVideoRefsCount =
    videoRefImages.length + videoRefVideos.length + videoRefAudios.length;

  const handleAddVideoRefPath = (path: string) => {
    if (!onVideoRefVideosChange) return;
    if (videoRefVideos.length >= 3 || totalVideoRefsCount >= 12) {
      reportAttachmentError(t("images.workspace.errVideoLimit"));
      return;
    }
    if (videoRefVideos.includes(path)) return;
    clearAttachmentError();
    onVideoRefVideosChange([...videoRefVideos, path]);
    onVideoRefVideoAudioFlagsChange?.([...videoRefVideoAudioFlags, false]);
  };

  const handleRemoveVideoRefAt = (idx: number) => {
    onVideoRefVideosChange?.(videoRefVideos.filter((_, i) => i !== idx));
    onVideoRefVideoAudioFlagsChange?.(videoRefVideoAudioFlags.filter((_, i) => i !== idx));
  };

  const handleToggleVideoRefAudio = (idx: number) => {
    const next = videoRefVideos.map((_, i) =>
      i === idx ? !Boolean(videoRefVideoAudioFlags[i]) : Boolean(videoRefVideoAudioFlags[i])
    );
    onVideoRefVideoAudioFlagsChange?.(next);
  };

  const handleAddAudioRefPath = (path: string) => {
    if (!onVideoRefAudiosChange) return;
    if (videoRefAudios.length >= 3 || totalVideoRefsCount >= 12) {
      reportAttachmentError(t("images.workspace.errAudioLimit"));
      return;
    }
    if (videoRefAudios.includes(path)) return;
    clearAttachmentError();
    onVideoRefAudiosChange([...videoRefAudios, path]);
  };

  const handleRemoveAudioRefAt = (idx: number) => {
    if (playingAudioIdx === idx && audioPreviewRef.current) {
      audioPreviewRef.current.pause();
      setPlayingAudioIdx(null);
    }
    onVideoRefAudiosChange?.(videoRefAudios.filter((_, i) => i !== idx));
  };

  const handleToggleAudioPreview = (idx: number, audioPath: string) => {
    if (playingAudioIdx === idx && audioPreviewRef.current) {
      audioPreviewRef.current.pause();
      setPlayingAudioIdx(null);
      return;
    }
    if (audioPreviewRef.current) {
      audioPreviewRef.current.pause();
    }
    const audio = new Audio(convertFileSrc(audioPath));
    audio.onended = () => setPlayingAudioIdx(null);
    audio.onerror = () => setPlayingAudioIdx(null);
    audioPreviewRef.current = audio;
    setPlayingAudioIdx(idx);
    audio.play().catch(() => setPlayingAudioIdx(null));
  };

  const handleVideoPickClick = async () => {
    if (isTauri()) {
      const selected = await pickVideoFile();
      if (selected) {
        handleAddVideoRefPath(selected);
      }
      return;
    }
    videoRefVideoInputRef.current?.click();
  };

  const handleVideoFileFallback = async (file: File) => {
    if (file.size <= 0) {
      reportAttachmentError(t("images.workspace.errVideoEmpty", { name: file.name }));
      return;
    }
    if (!/\.(mp4|webm|mov|mkv)$/i.test(file.name) && !file.type.startsWith("video/")) {
      reportAttachmentError(t("images.workspace.errVideoType", { name: file.name }));
      return;
    }
    const nativePath = (file as File & { path?: string }).path;
    if (nativePath) {
      handleAddVideoRefPath(nativePath);
      return;
    }
    if (isTauri()) {
      const MAX_DND_BYTES = 50 * 1024 * 1024;
      if (file.size > MAX_DND_BYTES) {
        reportAttachmentError(t("images.workspace.errFileTooBig"));
        return;
      }
      try {
        const bytes = new Uint8Array(await file.arrayBuffer());
        const savedPath = await saveDroppedTempMedia(
          workspacePath || "G:\\XAXiX_Workspace",
          file.name,
          bytes
        );
        handleAddVideoRefPath(savedPath);
      } catch (err) {
        reportAttachmentError(t("images.workspace.errVideoSave", { err: String(err) }));
      }
      return;
    }
    reportAttachmentError(t("images.workspace.errVideoPick"));
  };

  const prevEditResultIdRef = useRef<string | null>(null);
  const [editBlendDirty, setEditBlendDirty] = useState(false);
  const [savedBlendToGallery, setSavedBlendToGallery] = useState(false);
  const [isSavingEditToGallery, setIsSavingEditToGallery] = useState(false);
  useEffect(() => {
    if (section === "images" && imageTab === "edit") {
      if (currentResult && currentResult.id !== prevEditResultIdRef.current) {
        prevEditResultIdRef.current = currentResult.id;
        setEditViewMode("compare");
        setEditBlendDirty(false);
        setSavedBlendToGallery(false);
      } else if (!currentResult) {
        prevEditResultIdRef.current = null;
        setEditBlendDirty(false);
        setSavedBlendToGallery(false);
      }
    }
  }, [section, imageTab, currentResult]);

  const handleEditBlendDirtyChange = useCallback((dirty: boolean) => {
    setEditBlendDirty(dirty);
    if (dirty) {
      setSavedBlendToGallery(false);
    }
  }, []);

  // Image-to-Prompt (txt2img) state
  const [extractSourceImage, setExtractSourceImage] = useState<string | null>(null);
  const extractSourceImageRef = useRef<string | null>(extractSourceImage);
  extractSourceImageRef.current = extractSourceImage;
  const activeTabKeyRef = useRef<string>(`${section}:${imageTab}:${videoTab}`);
  activeTabKeyRef.current = `${section}:${imageTab}:${videoTab}`;
  const [isExtractingPrompt, setIsExtractingPrompt] = useState(false);
  const [extractPromptError, setExtractPromptError] = useState<string | null>(null);
  const [isVideoToPromptOpen, setIsVideoToPromptOpen] = useState<boolean>(false);
  const [isCivitaiExplorerOpen, setIsCivitaiExplorerOpen] = useState<boolean>(false);
  const [civitaiApplySeq, setCivitaiApplySeq] = useState<number>(0);
  const [isIdeogramTextLayoutVisible, setIsIdeogramTextLayoutVisible] = useState<boolean>(false);

  // Auto-close Ideogram text layout editor when generation starts so the result is immediately visible
  useEffect(() => {
    if (promptState.isGenerating) {
      setIsIdeogramTextLayoutVisible(false);
    }
  }, [promptState.isGenerating]);

  // Reset old Ideogram edit boxes/outpaint when switching base image
  const prevEditBaseImageRef = useRef<string | null>(editBaseImage);
  useEffect(() => {
    if (
      prevEditBaseImageRef.current &&
      editBaseImage !== prevEditBaseImageRef.current
    ) {
      onPromptStateChange((prev) => ({
        ...prev,
        ideogramEditBoxes: [],
        ideogramEditTextBoxes: [],
        ideogramOutpaint: undefined,
      }));
    }
    prevEditBaseImageRef.current = editBaseImage;
  }, [editBaseImage, onPromptStateChange]);

  const handleApplyCivitaiPayload = (payload: CivitaiApplyPayload) => {
    onPromptStateChange((prev) => {
      const next = { ...prev };
      if (payload.switchImageEngine) {
        next.imageBaseModel = payload.switchImageEngine;
      }
      if (payload.promptEn !== undefined) {
        next.promptEn = payload.promptEn;
        if (payload.insertLang === "ru" && payload.promptRu) {
          next.userPrompt = payload.promptRu;
          next.promptRu = payload.promptRu;
        } else if (payload.promptRu) {
          next.promptRu = payload.promptRu;
        } else if (!next.userPrompt.trim()) {
          next.userPrompt = payload.promptEn;
        }
      }
      if (payload.negativePrompt !== undefined) {
        next.negativePrompt = payload.negativePrompt;
        next.negativePromptIsAuto = false;
      }
      if (payload.sourceMode === "txt2img") {
        if (payload.aspectRatio) next.aspectRatio = payload.aspectRatio;
        if (payload.customWidth) next.customWidth = payload.customWidth;
        if (payload.customHeight) next.customHeight = payload.customHeight;
      } else {
        if (payload.videoAspectRatio) next.videoAspectRatio = payload.videoAspectRatio;
        if (payload.videoWidth) next.videoWidth = payload.videoWidth;
        if (payload.videoHeight) next.videoHeight = payload.videoHeight;
        if (payload.videoDuration) next.videoDuration = payload.videoDuration;
      }
      if (payload.loras && payload.loras.length > 0) {
        next.loras = payload.loras;
        next.loraMode = "manual";
      } else if (payload.switchImageEngine) {
        next.loras = [];
        next.loraMode = "auto";
      }
      if (payload.seed !== undefined) {
        next.seed = payload.seed;
        next.randomSeed = false;
      }
      if (payload.sourceMode === "txt2img" && next.imageBaseModel === "ideogram46") {
        next.negativePrompt = "";
        const hasDistill3Step = (next.loras || []).some((l) => {
          const fn = (l.filename || "").toLowerCase();
          return (
            fn.includes("ideogram46_3steps_edmd_ladd_rank_64_lora_comfyui") ||
            fn.includes("3steps")
          );
        });
        next.steps = hasDistill3Step ? 3 : 12;
        if (payload.promptEn !== undefined && !payload.promptEn.trim().startsWith("{")) {
          next.ideogramJsonMode = false;
        }
      }
      return next;
    });
    setCivitaiApplySeq((s) => s + 1);
    const parts: string[] = [];
    if (payload.promptEn) parts.push(t("images.workspace.civitaiPrompt"));
    if (payload.negativePrompt) parts.push(t("images.workspace.civitaiNegative"));
    if (payload.aspectRatio || payload.videoAspectRatio) {
      parts.push(t("images.workspace.civitaiRatio", { ratio: String(payload.aspectRatio ?? payload.videoAspectRatio) }));
    }
    if (payload.loras && payload.loras.length > 0) {
      parts.push(`LoRA: ${payload.loras.length}`);
    }
    if (payload.seed !== undefined) parts.push(`seed ${payload.seed}`);
    if (payload.switchImageEngine) {
      parts.push(t("images.workspace.civitaiEngine", { engine: String(payload.switchImageEngine) }));
    }
    onAddLog?.(
      t("images.workspace.civitaiLog", {
        id: payload.cardId,
        parts: parts.join(", ") || t("images.workspace.civitaiUnchanged"),
        skipped:
          payload.skippedLoraNames && payload.skippedLoraNames.length > 0
            ? t("images.workspace.civitaiSkipped", { count: payload.skippedLoraNames.length })
            : "",
      }) + ".",
      "info"
    );
  };

  const handleSubViewNotify = useCallback(
    (msg: string, type?: string) => {
      onAddLog?.(msg, type === "error" ? "error" : "info");
    },
    [onAddLog]
  );

  const handleExtractImageDiskFile = async (file: File) => {
    try {
      setExtractPromptError(null);
      const dataUrl = await readImageFileAsDataUrl(file);
      setExtractSourceImage(dataUrl);
    } catch (err) {
      const msg = err instanceof Error ? err.message : String(err);
      setExtractPromptError(t("images.workspace.errLoadFile", { msg }));
    }
  };

  const handleExtractImageDiskPath = (filePath: string) => {
    setExtractPromptError(null);
    setExtractSourceImage(filePath);
  };

  const pickRef2ImgSlot = async (slotIdx: number) => {
    if (isTauri()) {
      const picked = await pickImageFile();
      if (picked) {
        const totalLen = Math.max(maxRefSlots, refImages.length);
        const next = Array.from({ length: totalLen }, (_, idx) => refImages[idx] || "");
        next[slotIdx] = picked;
        onRefImagesChange(next);
      }
      return;
    }
    setTargetRefSlot(slotIdx);
    refFileInputRef.current?.click();
  };

  const pickVideoFirstFrameDisk = async () => {
    if (isTauri()) {
      const picked = await pickImageFile();
      if (picked) {
        clearAttachmentError();
        onVideoFirstFrameChange(picked);
      }
      return;
    }
    videoFirstInputRef.current?.click();
  };

  const pickVideoLastFrameDisk = async () => {
    if (isTauri()) {
      const picked = await pickImageFile();
      if (picked) {
        clearAttachmentError();
        onVideoLastFrameChange(picked);
      }
      return;
    }
    videoLastInputRef.current?.click();
  };

  const pickVideoRefImagesAddDisk = async () => {
    if (isTauri() && onVideoRefImagesChange) {
      const remaining = Math.min(9 - videoRefImages.length, 12 - totalVideoRefsCount);
      if (remaining <= 0) return;
      const picked = await pickMultipleImageFiles();
      if (picked.length > 0) {
        clearAttachmentError();
        onVideoRefImagesChange([...videoRefImages, ...picked.slice(0, remaining)].slice(0, 9));
      }
      return;
    }
    videoRefFilesInputRef.current?.click();
  };

  const pickVideoRefImageReplaceDisk = async (slotIdx: number) => {
    if (isTauri() && onVideoRefImagesChange) {
      const picked = await pickImageFile();
      if (picked) {
        clearAttachmentError();
        const next = [...videoRefImages];
        if (slotIdx >= 0 && slotIdx < next.length) {
          next[slotIdx] = picked;
          onVideoRefImagesChange(next);
        }
      }
      return;
    }
    setTargetVideoRefSlot(slotIdx);
    videoRefReplaceInputRef.current?.click();
  };

  const handleRunExtractPromptFromImage = async () => {
    if (!extractSourceImage || isExtractingPrompt) return;
    const originKey = `${section}:${imageTab}:${videoTab}`;
    const originImg = extractSourceImage;
    setIsExtractingPrompt(true);
    setExtractPromptError(null);
    onAddLog?.(t("images.workspace.logExtractStart"), "info");
    try {
      const extracted = await extractPromptFromImage(
        originImg,
        workspacePath || "G:\\XAXiX_Workspace"
      );
      if (activeTabKeyRef.current !== originKey || extractSourceImageRef.current !== originImg) {
        onAddLog?.(t("images.workspace.logExtractCancel"), "warn");
        return;
      }
      onPromptStateChange((prev) => ({
        ...prev,
        userPrompt: extracted,
      }));
      onAddLog?.(t("images.workspace.logExtractDone"), "info");
    } catch (err) {
      if (activeTabKeyRef.current !== originKey || extractSourceImageRef.current !== originImg) {
        return;
      }
      const msg = err instanceof Error ? err.message : String(err);
      setExtractPromptError(msg);
      onAddLog?.(t("images.workspace.logExtractErr", { msg }), "error");
    } finally {
      setIsExtractingPrompt(false);
    }
  };

  useEffect(() => {
    if (activeSlotMenu === null) return;
    const handleOutsideMouseDown = (ev: MouseEvent) => {
      const target = ev.target as HTMLElement | null;
      if (target?.closest(`[data-slot-menu="${activeSlotMenu}"]`)) {
        return;
      }
      setActiveSlotMenu(null);
    };
    const handleEsc = (ev: KeyboardEvent) => {
      if (ev.key === "Escape") {
        setActiveSlotMenu(null);
      }
    };
    window.addEventListener("mousedown", handleOutsideMouseDown);
    window.addEventListener("keydown", handleEsc);
    return () => {
      window.removeEventListener("mousedown", handleOutsideMouseDown);
      window.removeEventListener("keydown", handleEsc);
    };
  }, [activeSlotMenu]);

  const maxRefSlots = promptState.imageBaseModel === "qwen_21" ? 10 : 4;
  const normalizedRefSlots: string[] = Array.from(
    { length: maxRefSlots },
    (_, i) => refImages[i] || ""
  );
  const filledRefCount = normalizedRefSlots.filter((s) => Boolean(s.trim())).length;
  const hiddenExtraRefCount =
    maxRefSlots < 10
      ? refImages.slice(maxRefSlots).filter((s) => Boolean(s && s.trim())).length
      : 0;

  const setRefSlotValues = (startIdx: number, urls: string[]) => {
    const totalLen = Math.max(maxRefSlots, refImages.length);
    const next = Array.from({ length: totalLen }, (_, i) => refImages[i] || "");
    if (urls.length === 1) {
      next[startIdx] = urls[0];
    } else {
      let cursor = startIdx;
      for (const u of urls) {
        if (cursor >= maxRefSlots) break;
        next[cursor] = u;
        cursor += 1;
      }
    }
    onRefImagesChange(next);
  };

  const activeAttachedImagesCount = (() => {
    if (section === "images") {
      if (imageTab === "ref2img") return filledRefCount;
      if (imageTab === "edit") {
        return (
          (editBaseImage ? 1 : 0) +
          editRefImages.filter((s) => Boolean(s && s.trim())).length
        );
      }
      if (imageTab === "charsheet") {
        const filledCharCount = csCharRefs.filter((s) => Boolean(s && s.trim())).length;
        return Math.max(filledCharCount, csCharRef ? 1 : 0) + (csOutfitRef ? 1 : 0);
      }
      return 0;
    }
    if (videoTab === "img2vid") return videoFirstFrame ? 1 : 0;
    if (videoTab === "flf2vid") return (videoFirstFrame ? 1 : 0) + (videoLastFrame ? 1 : 0);
    if (videoTab === "ref2vid") return videoRefImages.length;
    return 0;
  })();

  const handleOpenPicker = (slot: string, customTitle?: string) => {
    setPickerSlot(slot);
    setPickerTitle(customTitle || t("images.workspace.pickerDefaultTitle"));
    setIsPickerOpen(true);
    onOpenGallery?.(slot);
  };

  const handleSelectPickedAsset = (asset: AssetRecord) => {
    if (!pickerSlot) return;
    const target = asset.path;

    if (pickerSlot === "ref2img") {
      setRefSlotValues(targetRefSlot, [target]);
    } else if (pickerSlot === "edit" || pickerSlot === "edit_base") {
      onEditBaseImageChange(target);
      onEditMaskDataUrlChange(null);
    } else if (pickerSlot === "preset_base") {
      onPresetBaseImageChange(target);
    } else if (
      pickerSlot === "edit_ref_0" ||
      pickerSlot === "edit_ref_1" ||
      pickerSlot === "edit_ref_2"
    ) {
      const slotIdx = Number(pickerSlot.split("_")[2]) || 0;
      if (onEditRefImagesChange) {
        const next = [editRefImages[0] || "", editRefImages[1] || "", editRefImages[2] || ""];
        next[slotIdx] = target;
        onEditRefImagesChange(next.filter((s) => Boolean(s && s.trim())));
      }
    } else if (pickerSlot === "char" || pickerSlot === "cs_char") {
      onCsCharRefChange(target);
      if (onCsCharRefsChange) {
        const next = [csCharRefs[0] || "", csCharRefs[1] || "", csCharRefs[2] || ""];
        next[0] = target;
        onCsCharRefsChange(next);
      }
    } else if (pickerSlot === "char_0" || pickerSlot === "char_1" || pickerSlot === "char_2") {
      const slotIdx = Number(pickerSlot.split("_")[1]) || 0;
      if (onCsCharRefsChange) {
        const next = [csCharRefs[0] || "", csCharRefs[1] || "", csCharRefs[2] || ""];
        next[slotIdx] = target;
        onCsCharRefsChange(next);
        onCsCharRefChange(next.find((s) => Boolean(s.trim())) || null);
      } else {
        onCsCharRefChange(target);
      }
    } else if (pickerSlot === "outfit" || pickerSlot === "cs_outfit") {
      onCsOutfitRefChange(target);
    } else if (pickerSlot === "video_first_frame") {
      onVideoFirstFrameChange(target);
    } else if (pickerSlot === "video_last_frame") {
      onVideoLastFrameChange(target);
    } else if (pickerSlot === "video_ref" || pickerSlot === "video_ref_images") {
      if (onVideoRefImagesChange) {
        if (videoRefImages.length < 9 && totalVideoRefsCount < 12) {
          onVideoRefImagesChange([...videoRefImages, target]);
        }
      }
    } else if (pickerSlot === "video_ref_replace") {
      if (onVideoRefImagesChange) {
        const next = [...videoRefImages];
        if (targetVideoRefSlot >= 0 && targetVideoRefSlot < next.length) {
          next[targetVideoRefSlot] = target;
          onVideoRefImagesChange(next);
        }
      }
    } else if (pickerSlot === "video_ref_videos") {
      handleAddVideoRefPath(target);
    } else if (pickerSlot === "video_audio_ref" || pickerSlot === "video_ref_audios") {
      handleAddAudioRefPath(target);
    } else if (pickerSlot === "extract_prompt") {
      setExtractPromptError(null);
      setExtractSourceImage(target);
    }
  };

  const imageTabs: { id: ImageTab; label: string; icon: React.ElementType }[] = [
    { id: "txt2img", label: t("images.workspace.tabTxt2Img"), icon: Wand2 },
    { id: "ref2img", label: t("images.workspace.tabRef2Img"), icon: Layers },
    { id: "edit", label: t("images.workspace.tabEdit"), icon: Scissors },
    { id: "charsheet", label: t("images.workspace.tabCharSheet"), icon: Users },
    { id: "presets", label: t("images.workspace.tabPresets"), icon: Sparkles },
  ];

  const videoTabs: { id: VideoTab; label: string; icon: React.ElementType }[] = [
    { id: "txt2vid", label: t("images.workspace.tabTxt2Vid"), icon: Film },
    { id: "img2vid", label: t("images.workspace.tabImg2Vid"), icon: Camera },
    { id: "flf2vid", label: t("images.workspace.tabFlf2Vid"), icon: Play },
    { id: "ref2vid", label: t("images.workspace.tabRef2Vid"), icon: Layers },
    { id: "remaster2k", label: t("images.workspace.tabRemaster2k"), icon: Sparkles },
    { id: "charswap", label: t("images.workspace.tabCharSwap"), icon: UserCheck },
  ];

  const sceneSamples =
    section === "images"
      ? [
          {
            label: t("images.workspace.exImg1Label"),
            prompt:
              t("images.workspace.exImg1Prompt"),
          },
          {
            label: t("images.workspace.exImg2Label"),
            prompt:
              t("images.workspace.exImg2Prompt"),
          },
          {
            label: t("images.workspace.exImg3Label"),
            prompt:
              t("images.workspace.exImg3Prompt"),
          },
        ]
      : [
          {
            label: t("images.workspace.exVid1Label"),
            prompt:
              t("images.workspace.exVid1Prompt"),
          },
          {
            label: t("images.workspace.exVid2Label"),
            prompt:
              t("images.workspace.exVid2Prompt"),
          },
          {
            label: t("images.workspace.exVid3Label"),
            prompt:
              t("images.workspace.exVid3Prompt"),
          },
        ];

  const handleAddRefImage = async (e: React.ChangeEvent<HTMLInputElement>) => {
    const files = Array.from(e.target.files || []);
    e.target.value = "";
    if (files.length === 0) return;
    const remaining = Math.max(1, maxRefSlots - targetRefSlot);
    const { urls, errors } = await readImageFilesAsDataUrls(files, remaining);
    if (urls.length > 0) {
      clearAttachmentError();
      setRefSlotValues(targetRefSlot, urls);
    }
    if (errors.length > 0) {
      reportAttachmentError(errors[0]);
    }
  };

  const handleDropRefToSlot = async (
    e: React.DragEvent<HTMLDivElement>,
    slotIdx: number
  ) => {
    e.preventDefault();
    setDragOverSlot(null);
    const files = Array.from(e.dataTransfer.files || []);
    if (files.length === 0) return;
    const remaining = Math.max(1, maxRefSlots - slotIdx);
    const { urls, errors } = await readImageFilesAsDataUrls(files, remaining);
    if (urls.length > 0) {
      clearAttachmentError();
      setRefSlotValues(slotIdx, urls);
      setActiveSlotMenu(null);
    }
    if (errors.length > 0) {
      reportAttachmentError(errors[0]);
    }
  };

  const handleSingleImageSelection = async (
    file: File,
    onSelect: (dataUrl: string) => void
  ) => {
    try {
      const dataUrl = await readImageFileAsDataUrl(file);
      clearAttachmentError();
      onSelect(dataUrl);
    } catch (err) {
      const msg = err instanceof Error ? err.message : String(err);
      reportAttachmentError(msg);
    }
  };

  const handleAudioPickClick = async () => {
    if (isTauri()) {
      const selected = await pickAudioFile();
      if (selected) {
        handleAddAudioRefPath(selected);
      }
      return;
    }
    videoAudioInputRef.current?.click();
  };

  const handleAudioFileFallback = async (file: File) => {
    if (file.size <= 0) {
      reportAttachmentError(t("images.workspace.errAudioEmpty", { name: file.name }));
      return;
    }
    if (!/\.(wav|mp3|ogg|flac|m4a)$/i.test(file.name) && !file.type.startsWith("audio/")) {
      reportAttachmentError(t("images.workspace.errAudioType", { name: file.name }));
      return;
    }
    const nativePath = (file as File & { path?: string }).path;
    if (nativePath) {
      handleAddAudioRefPath(nativePath);
      return;
    }
    if (isTauri()) {
      const MAX_DND_BYTES = 50 * 1024 * 1024;
      if (file.size > MAX_DND_BYTES) {
        reportAttachmentError(t("images.workspace.errFileTooBig"));
        return;
      }
      try {
        const bytes = new Uint8Array(await file.arrayBuffer());
        const savedPath = await saveDroppedTempMedia(
          workspacePath || "G:\\XAXiX_Workspace",
          file.name,
          bytes
        );
        handleAddAudioRefPath(savedPath);
      } catch (err) {
        reportAttachmentError(t("images.workspace.errAudioSave", { err: String(err) }));
      }
      return;
    }
    reportAttachmentError(
      t("images.workspace.errAudioPick")
    );
  };

  const handleRemoveRefImage = (index: number) => {
    const totalLen = Math.max(maxRefSlots, refImages.length);
    const next = Array.from({ length: totalLen }, (_, i) => refImages[i] || "");
    next[index] = "";
    onRefImagesChange(next);
    if (onRefImageModesChange) {
      const nextModes: RefSlotProcessMode[] = Array.from(
        { length: totalLen },
        (_, i) => refImageModes[i] || "as_is"
      );
      nextModes[index] = "as_is";
      onRefImageModesChange(nextModes);
    }
    if (activeSlotMenu === `ref_${index}`) {
      setActiveSlotMenu(null);
    }
  };

  const [ref2ImgHoverPreview, setRef2ImgHoverPreview] = useState<{
    src: string;
    top: number;
    left: number;
    label: string;
    mode: RefSlotProcessMode;
    isCutout: boolean;
    fallback?: string;
  } | null>(null);

  const ref2ImgCutouts = useSlotCutoutPreviews(
    refImages,
    refImageModes,
    workspacePath,
    isHumanParserInstalled,
    onParsingBusyChange
  );

  const renderSlotMenu = (opts: {
    slotKey: string;
    hasMedia: boolean;
    onDisk: () => void;
    onGallery: () => void;
  }) => {
    if (activeSlotMenu !== opts.slotKey) return null;
    return (
      <div
        onClick={(e) => {
          e.stopPropagation();
          setActiveSlotMenu(null);
        }}
        className="absolute inset-0 z-30 rounded-lg bg-black/90 backdrop-blur-sm border border-brand-accent/70 p-2 flex flex-col items-center justify-center gap-1.5 shadow-xl"
      >
        <button
          type="button"
          onClick={(e) => {
            e.stopPropagation();
            setActiveSlotMenu(null);
            opts.onDisk();
          }}
          className="w-full flex items-center justify-center gap-1.5 px-2 py-1.5 rounded bg-brand-accent hover:bg-brand-accent-hover text-black text-[11px] font-bold transition-colors cursor-pointer"
        >
          <Upload className="w-3 h-3 shrink-0" />
          <span>{opts.hasMedia ? t("images.workspace.replaceDisk") : t("images.workspace.addDisk")}</span>
        </button>
        <button
          type="button"
          onClick={(e) => {
            e.stopPropagation();
            setActiveSlotMenu(null);
            opts.onGallery();
          }}
          className="w-full flex items-center justify-center gap-1.5 px-2 py-1.5 rounded bg-brand-input hover:bg-brand-border text-white text-[11px] font-semibold border border-brand-border transition-colors cursor-pointer"
        >
          <FolderOpen className="w-3 h-3 text-brand-accent shrink-0" />
          <span>{opts.hasMedia ? t("images.workspace.replaceGallery") : t("images.workspace.addGallery")}</span>
        </button>
      </div>
    );
  };

  const renderDragOverlay = (slotKey: string, label = t("images.workspace.dropReplace")) =>
    dragOverSlot === slotKey ? (
      <div className="pointer-events-none absolute inset-0 z-20 rounded-lg bg-black/80 border-2 border-dashed border-brand-accent flex flex-col items-center justify-center text-center p-2">
        <Upload className="w-4 h-4 text-brand-accent mb-1" />
        <span className="text-[11px] font-bold text-white leading-tight">{label}</span>
      </div>
    ) : null;

  return (
    <div className="flex-1 flex flex-col h-full overflow-hidden bg-brand-black select-none">
      {/* Top Sub-tabs & Engine Mode Bar (hidden in Director 2.0 which has its own compact header) */}
      {!(section === "videos" && videoTab === "director") && (
      <div className="h-12 border-b border-brand-border bg-brand-card/70 px-4 flex items-center justify-between gap-4 shrink-0">
        <div className="flex items-center space-x-3 min-w-0">
          <div className="flex items-center space-x-1.5 text-xs font-bold text-white shrink-0">
            {section === "images" ? (
              <ImageIcon className="w-4 h-4 text-brand-accent" />
            ) : (
              <VideoIcon className="w-4 h-4 text-brand-accent" />
            )}
            <span>{section === "images" ? t("images.workspace.sectionImages") : t("images.workspace.sectionVideos")}</span>
          </div>

          <div className="h-4 w-px bg-brand-border shrink-0" />

          {/* Mode Sub-tabs */}
          <div className="relative flex-1 min-w-0 flex items-center">
            <div className="flex space-x-1.5 overflow-x-auto pr-5">
              {(section === "images" ? imageTabs : videoTabs).map((tab) => {
                const Icon = tab.icon;
                const isActive =
                  section === "images" ? imageTab === tab.id : videoTab === tab.id;
                return (
                  <button
                    key={tab.id}
                    type="button"
                    onClick={() => {
                      if (section === "images") onImageTabChange(tab.id as ImageTab);
                      else onVideoTabChange(tab.id as VideoTab);
                    }}
                    className={`flex items-center space-x-2 px-3 py-1.5 rounded-lg text-xs transition-all shrink-0 ${
                      isActive
                        ? "bg-brand-input text-brand-accent border border-brand-accent/60 font-bold shadow-sm"
                        : "text-brand-muted hover:text-white hover:bg-brand-input/40 border border-transparent"
                    }`}
                  >
                    <Icon className="w-3.5 h-3.5 shrink-0" />
                    <span className="truncate">{tab.label}</span>
                  </button>
                );
              })}
            </div>
            <div className="pointer-events-none absolute right-0 top-0 bottom-0 w-6 bg-gradient-to-l from-brand-card/90 to-transparent" />
          </div>
        </div>

        {currentGuideId && (
          <button
            type="button"
            onClick={() => setActiveGuideId(currentGuideId)}
            className="px-2.5 py-1.5 rounded-lg bg-brand-accent/15 hover:bg-brand-accent/25 border border-brand-accent/40 text-brand-accent text-xs font-semibold flex items-center gap-1.5 transition-colors cursor-pointer shrink-0"
          >
            <HelpCircle className="w-3.5 h-3.5 shrink-0" />
            <span>{t("images.workspace.howToUse")}</span>
          </button>
        )}
      </div>
      )}

      {/* Main Studio Body: Director View vs Standard Single-generation Studio */}
      {section === "videos" && videoTab === "director" ? (
        <DirectorWorkspace
          workspacePath={workspacePath || "G:\\XAXiX_Workspace"}
          onAddLog={onAddLog}
          globalBusy={isGenerationBusy}
          onBusyChange={onDirectorBusyChange}
          watermarkConfig={watermarkConfig}
          onToggleWatermark={onToggleWatermark}
          onOpenWatermarkSettings={onOpenWatermarkSettings}
          onStatusChange={onDirectorStatusChange}
          registryLoras={registryLoras}
          isCodecOpsdInstalled={isCodecOpsdInstalled}
          isVideoVaeInt8Installed={isVideoVaeInt8Installed}
          isSingularityV2Installed={isSingularityV2Installed}
          is10ErosInstalled={is10ErosInstalled}
          isV3VideoTier={isV3VideoTier}
          isSeedvr2Installed={isSeedvr2Installed}
          supportsRtxVsr={supportsRtxVsr}
          isRtxVsrInstalled={isRtxVsrInstalled}
          isQwen21Installed={isQwen21Installed}
        />
      ) : section === "videos" && videoTab === "remaster2k" ? (
        <VideoRemasterView
          workspacePath={workspacePath || "G:\\XAXiX_Workspace"}
          specs={specs}
          isInstalled={isRegenerate2kInstalled}
          isVideoVaeInt8Installed={isVideoVaeInt8Installed}
          videoVaeInt8Enabled={videoVaeInt8Enabled}
          onToggleVideoVaeInt8={onToggleVideoVaeInt8}
          initialSourcePath={remasterSourcePath}
          onConsumeInitialSource={onConsumeRemasterSource}
          onInstalledChange={(ok) => onRegenerate2kInstalledChange?.(ok)}
          onRestartComfy={onRestartComfy}
          onOpenGallery={onNavigateToGallery}
          onNotify={handleSubViewNotify}
          globalBusy={isGenerationBusy}
          onActiveJobChange={onRemasterActiveJobChange}
        />
      ) : section === "videos" && videoTab === "charswap" ? (
        <CharacterSwapView
          workspacePath={workspacePath || "G:\\XAXiX_Workspace"}
          specs={specs}
          isInstalled={isCharacterSwapInstalled}
          isCodecOpsdInstalled={isCodecOpsdInstalled}
          isVideoVaeInt8Installed={isVideoVaeInt8Installed}
          videoVaeInt8Enabled={videoVaeInt8Enabled}
          onToggleVideoVaeInt8={onToggleVideoVaeInt8}
          initialSourcePath={charSwapSourcePath}
          initialCharacterId={charSwapCharacterId}
          onConsumeInitialSource={onConsumeCharSwapSource}
          onConsumeInitialCharacter={onConsumeCharSwapCharacter}
          onInstalledChange={(ok) => onCharacterSwapInstalledChange?.(ok)}
          onRestartComfy={onRestartComfy}
          onSendToRemaster={onSendToRemaster2k}
          onOpenGallery={onNavigateToGallery}
          onNotify={handleSubViewNotify}
          globalBusy={isGenerationBusy}
          onActiveJobChange={onCharSwapActiveJobChange}
        />
      ) : (
        <div className="flex-1 flex overflow-hidden">
        {/* Left Column: Prompt Input & Controls */}
        <PromptSection
          workspacePath={workspacePath}
          promptState={promptState}
          onPromptStateChange={onPromptStateChange}
          onSendDirect={onSendDirect}
          onEnhancePrompt={onEnhancePrompt}
          aiAgentProgress={aiAgentProgress}
          onGenerate={onGenerate}
          section={section}
          imageTab={imageTab}
          videoTab={videoTab}
          currentResultPath={currentResult?.url}
          registryLoras={registryLoras}
          gpuVramGb={gpuVramGb}
          onOpenConsole={onOpenConsole}
          attachedImagesCount={activeAttachedImagesCount}
          editDenoise={editDenoise}
          onEditDenoiseChange={onEditDenoiseChange}
          hasEditBaseImage={Boolean(editBaseImage)}
          hasPresetBaseImage={Boolean(presetBaseImage)}
          presetSourceDims={presetSourceDims}
          activePresetKind={activePresetKind}
          onActivePresetKindChange={onActivePresetKindChange}
          smartPresetOptions={smartPresetOptions}
          onSmartPresetOptionsChange={onSmartPresetOptionsChange}
          pixelArtSettings={pixelArtSettings}
          onPixelArtSettingsChange={onPixelArtSettingsChange}
          onRequestInstallHumanParser={onRequestInstallHumanParser}
          isInstallingHumanParser={isInstallingHumanParser}
          isAdonisInstalled={isAdonisInstalled}
          isInstallingAdonis={isInstallingAdonis}
          adonisInstallProgress={adonisInstallProgress}
          onInstallAdonis={onInstallAdonis}
          adonisSettings={adonisSettings}
          onAdonisSettingsChange={onAdonisSettingsChange}
          hasEditMask={Boolean(editMaskDataUrl)}
          onClearEditMask={() => onEditMaskDataUrlChange(null)}
          editSourceDims={editSourceDims}
          editPreset={editPreset}
          onEditPresetChange={onEditPresetChange}
          editRefImages={editRefImages}
          onEditRefImagesChange={onEditRefImagesChange}
          editRefModes={editRefModes}
          onEditRefModesChange={onEditRefModesChange}
          onOpenEditRefGallery={(slotIdx) =>
            handleOpenPicker(`edit_ref_${slotIdx}`, t("images.workspace.pickEditRef", { n: slotIdx + 2 }))
          }
          isHumanParserInstalled={isHumanParserInstalled}
          isParsingBusy={isParsingBusy}
          onEditRefCutoutBusyChange={onParsingBusyChange}
          onRequestDownloadHumanParser={onRequestDownloadHumanParser}
          editExpandMode={editExpandMode}
          onEditExpandModeChange={onEditExpandModeChange}
          editOutpaintPad={editOutpaintPad}
          onEditOutpaintPadChange={onEditOutpaintPadChange}
          hasCharSheetRef={Boolean(
            csCharRef || csCharRefs.some((s) => Boolean(s && s.trim())) || csOutfitRef
          )}
          csLayout={csLayout}
          csClothingMode={csClothingMode}
          onCsClothingModeChange={onCsClothingModeChange}
          csGender={csGender}
          onCsGenderChange={onCsGenderChange}
          csStyle={csStyle}
          onCsStyleChange={onCsStyleChange}
          csBackground={csBackground}
          onCsBackgroundChange={onCsBackgroundChange}
          csExpressionsMode={csExpressionsMode}
          onCsExpressionsModeChange={onCsExpressionsModeChange}
          csSoftenBodyFaces={csSoftenBodyFaces}
          onCsSoftenBodyFacesChange={onCsSoftenBodyFacesChange}
          comfyStatus={comfyStatus}
          isMossInstalled={isMossInstalled}
          onOpenMossDownload={onOpenMossDownload}
          isQwen21Installed={isQwen21Installed}
          onOpenQwen21Download={onOpenQwen21Download}
          isIdeogram46Installed={isIdeogram46Installed}
          onOpenIdeogram46Download={onOpenIdeogram46Download}
          onOpenComparisonGrid={onOpenComparisonGrid}
          onEnqueueCurrentJob={onEnqueueCurrentJob}
          onOpenIdeogramTextLayout={() => setIsIdeogramTextLayoutVisible(true)}
          isSeedvr2Installed={isSeedvr2Installed}
          seedvr2UnetName={seedvr2UnetName}
          onOpenSeedvr2Download={onOpenSeedvr2Download}
          supportsRtxVsr={supportsRtxVsr}
          isRtxVsrInstalled={isRtxVsrInstalled}
          isSingularityV2Installed={isSingularityV2Installed}
          isV3VideoTier={isV3VideoTier}
          isPiH3Installed={isPiH3Installed}
          onOpenPiH3Download={onOpenPiH3Download}
          editSmartPresets={editSmartPresets}
          isApplyingSmartPreset={isApplyingSmartPreset}
          appliedSmartPreset={appliedSmartPreset}
          canUndoSmartPreset={canUndoSmartPreset}
          smartPresetError={smartPresetError}
          onApplyEditSmartPreset={onApplyEditSmartPreset}
          onUndoEditSmartPreset={onUndoEditSmartPreset}
          editTextMode={editTextMode}
          onEditTextModeChange={onEditTextModeChange}
          onDismissSmartPresetError={onDismissSmartPresetError}
          onOpenLoraCatalog={onOpenLoraCatalog}
          isVideoVaeInt8Installed={isVideoVaeInt8Installed}
          videoVaeInt8Enabled={videoVaeInt8Enabled}
          onToggleVideoVaeInt8={onToggleVideoVaeInt8}
          supportsSageAttention={supportsSageAttention}
          isSageAttentionInstalled={isSageAttentionInstalled}
          sageAttentionEnabled={sageAttentionEnabled}
          onToggleSageAttention={onToggleSageAttention}
          is10ErosInstalled={is10ErosInstalled}
          onOpenVideoModelDownload={onOpenVideoModelDownload}
          onOpenRtxVsrDownload={onOpenRtxVsrDownload}
          watermarkConfig={watermarkConfig}
          onToggleWatermark={onToggleWatermark}
          onOpenWatermarkSettings={onOpenWatermarkSettings}
          extractSourceImage={extractSourceImage}
          isExtractingPrompt={isExtractingPrompt}
          extractPromptError={extractPromptError}
          onSelectExtractImageDisk={handleExtractImageDiskFile}
          onSelectExtractImagePath={handleExtractImageDiskPath}
          onOpenExtractImageGallery={() =>
            handleOpenPicker("extract_prompt", t("images.workspace.pickExtractImg"))
          }
          onClearExtractImage={() => {
            setExtractSourceImage(null);
            setExtractPromptError(null);
          }}
          onExtractPromptFromImage={handleRunExtractPromptFromImage}
          onOpenVideoToPrompt={() => setIsVideoToPromptOpen(true)}
          onOpenCivitaiExplorer={() => setIsCivitaiExplorerOpen(true)}
          civitaiApplySeq={civitaiApplySeq}
          isWhisperInstalled={isWhisperInstalled}
          charactersVersion={charactersVersion}
          onOpenCharacterManager={onOpenCharacterManager}
          onPickCharacter={onPickCharacter}
          hasVideoFirstFrame={Boolean(videoFirstFrame)}
          hasVideoLastFrame={Boolean(videoLastFrame)}
          isGlobalBusy={isGenerationBusy}
        />

        {/* Right Column: Dynamic Workspace Preview / Multi-mode Canvas */}
        <div
          className={`flex-1 bg-brand-black flex flex-col p-5 min-h-0 ${
            section === "images" && imageTab === "edit"
              ? "overflow-hidden"
              : "overflow-y-auto"
          }`}
        >
          {attachmentError && (
            <div
              role="alert"
              className="mb-4 flex items-center justify-between gap-2.5 px-3.5 py-2.5 rounded-xl bg-[#2A1215] border border-[#FF4444]/60 text-xs text-rose-100"
            >
              <div className="flex items-center gap-2">
                <AlertCircle className="w-4 h-4 text-[#FF4444] shrink-0" />
                <span>{attachmentError}</span>
              </div>
              <button
                type="button"
                onClick={() => setAttachmentError(null)}
                className="p-1 text-brand-muted hover:text-white rounded"
                title={t("images.workspace.hideError")}
              >
                <X className="w-3.5 h-3.5" />
              </button>
            </div>
          )}
          {/* Tab 2: Reference-to-Image (1-4 or 1-10 reference slots with DnD and Gallery button) */}
          {section === "images" && imageTab === "ref2img" && (
            <div className="mb-4 p-4 rounded-xl bg-brand-card border border-brand-border space-y-3">
              <div className="space-y-1">
                <div className="flex items-center justify-between gap-2">
                  <span className="text-xs font-bold text-white uppercase tracking-wider flex items-center space-x-2">
                    <Layers className="w-4 h-4 text-brand-accent" />
                    <span>
                      {t("images.workspace.refHeader", { max: maxRefSlots, word: maxRefSlots === 10 ? t("images.workspace.framesMany") : t("images.workspace.framesFew") })}
                    </span>
                  </span>
                  <span className="text-[11px] text-brand-muted shrink-0">
                    {t("images.workspace.refSub")}
                  </span>
                </div>
                <p className="text-[11px] text-brand-muted/90 leading-snug">
                  {t("images.workspace.refIdentityHint")}
                </p>
              </div>

              {hiddenExtraRefCount > 0 && (
                <div className="px-3 py-1.5 rounded-lg bg-violet-500/10 border border-violet-500/30 text-[11px] text-violet-200 flex items-center justify-between gap-2">
                  <span>
                    {t("images.workspace.refCapWarn", { count: hiddenExtraRefCount, word: hiddenExtraRefCount === 1 ? t("images.workspace.refSavedOne") : t("images.workspace.refSavedMany") })}
                  </span>
                </div>
              )}

              <div
                className={
                  maxRefSlots === 10
                    ? "grid grid-cols-2 sm:grid-cols-5 gap-2.5"
                    : "grid grid-cols-4 gap-3"
                }
              >
                {normalizedRefSlots.map((imgUrl, i) => {
                  const slotKey = `ref_${i}`;
                  const hasImg = Boolean(imgUrl.trim());
                  const isMenuOpen = activeSlotMenu === slotKey;
                  const isDragOver = dragOverSlot === slotKey;

                  return (
                    <div
                      key={i}
                      data-slot-menu={slotKey}
                      onDragEnter={(e) => {
                        e.preventDefault();
                        e.stopPropagation();
                        if (dragOverSlot !== slotKey) setDragOverSlot(slotKey);
                      }}
                      onDragOver={(e) => {
                        e.preventDefault();
                        e.stopPropagation();
                        if (e.dataTransfer) e.dataTransfer.dropEffect = "copy";
                        if (dragOverSlot !== slotKey) setDragOverSlot(slotKey);
                      }}
                      onDragLeave={(e) => {
                        if (e.currentTarget.contains(e.relatedTarget as Node)) return;
                        if (dragOverSlot === slotKey) setDragOverSlot(null);
                      }}
                      onDrop={(e) => {
                        e.stopPropagation();
                        handleDropRefToSlot(e, i);
                      }}
                      onClick={() => setActiveSlotMenu(isMenuOpen ? null : slotKey)}
                      className={`relative ${
                        maxRefSlots === 10 ? "h-24" : "h-28"
                      } rounded-lg transition-colors cursor-pointer ${
                        hasImg
                          ? `border bg-brand-bg ${
                              isDragOver
                                ? "border-brand-accent ring-2 ring-brand-accent/40"
                                : "border-brand-border hover:border-brand-accent/70"
                            }`
                          : `border-2 border-dashed flex flex-col items-center justify-center p-2 text-center ${
                              isDragOver
                                ? "border-brand-accent bg-brand-accent/10"
                                : "border-brand-border hover:border-brand-accent/70 bg-brand-input/30"
                            }`
                      }`}
                    >
                      {hasImg ? (
                        (() => {
                          const slotMode: RefSlotProcessMode = refImageModes[i] || "as_is";
                          const cutoutSrc = ref2ImgCutouts.previews[i];
                          const fallbackMsg = ref2ImgCutouts.fallbacks[i];
                          const isSlotBusy = Boolean(ref2ImgCutouts.busySlots[i]);
                          const displaySrc = cutoutSrc || convertFileSrc(imgUrl);
                          return (
                            <>
                              <div
                                className={`w-full h-full rounded-lg overflow-hidden ${
                                  cutoutSrc ? "xaxix-checkerboard" : "bg-brand-bg"
                                }`}
                                onMouseEnter={(e) => {
                                  const rect = e.currentTarget.getBoundingClientRect();
                                  setRef2ImgHoverPreview({
                                    src: displaySrc,
                                    top: Math.min(rect.bottom + 8, window.innerHeight - 310),
                                    left: Math.min(rect.left, window.innerWidth - 290),
                                    label: t("images.workspace.refLabel", { n: i + 1 }),
                                    mode: slotMode,
                                    isCutout: Boolean(cutoutSrc),
                                    fallback: fallbackMsg,
                                  });
                                }}
                                onMouseLeave={() => setRef2ImgHoverPreview(null)}
                              >
                                <img
                                  src={displaySrc}
                                  alt={t("images.workspace.refLabel", { n: i + 1 })}
                                  className="w-full h-full object-contain"
                                />
                              </div>
                              <div className="absolute top-1 left-1 px-1.5 py-0.5 bg-black/80 rounded text-[11px] text-white font-mono">
                                #{i + 1}
                              </div>
                              {isSlotBusy && (
                                <div className="absolute inset-0 z-10 rounded-lg bg-black/65 flex items-center justify-center gap-1 text-white text-[10px] font-semibold">
                                  <Loader2 className="w-3.5 h-3.5 animate-spin text-brand-accent" />
                                  <span>{t("images.workspace.cutting")}</span>
                                </div>
                              )}
                              {!isSlotBusy && fallbackMsg && (
                                <div
                                  className="absolute bottom-1 left-1 z-10 px-1.5 py-0.5 rounded bg-black/85 text-amber-300 border border-amber-400/60 text-[10px] font-semibold flex items-center gap-1 max-w-[90%]"
                                  title={fallbackMsg}
                                >
                                  <AlertCircle className="w-3 h-3 shrink-0" />
                                  <span className="truncate">{t("images.workspace.notFound")}</span>
                                </div>
                              )}
                              {!isSlotBusy &&
                                !fallbackMsg &&
                                slotMode !== "as_is" &&
                                cutoutSrc && (
                                  <div
                                    className="absolute bottom-1 left-1 z-10 px-1.5 py-0.5 rounded bg-black/80 text-white border border-brand-accent/60 text-[10px] font-semibold flex items-center gap-1"
                                    title={
                                      slotMode === "clothes_only"
                                        ? t("images.workspace.clothesCutTip")
                                        : t("images.workspace.bgRemovedTip")
                                    }
                                  >
                                    {slotMode === "clothes_only" ? (
                                      <Shirt className="w-2.5 h-2.5 text-brand-accent shrink-0" />
                                    ) : (
                                      <Scissors className="w-2.5 h-2.5 text-brand-accent shrink-0" />
                                    )}
                                    <span>
                                      {slotMode === "clothes_only" ? t("images.workspace.badgeClothes") : t("images.workspace.badgeNoBg")}
                                    </span>
                                  </div>
                                )}
                              <button
                                type="button"
                                onClick={(e) => {
                                  e.stopPropagation();
                                  setRef2ImgHoverPreview(null);
                                  handleRemoveRefImage(i);
                                }}
                                className="absolute top-1 right-1 z-10 p-1 bg-black/80 hover:bg-rose-900 text-white rounded-md transition-colors cursor-pointer"
                                title={t("images.workspace.removeRefTitle")}
                                aria-label={t("images.workspace.removeRefAria", { n: i + 1 })}
                              >
                                <X className="w-3.5 h-3.5" />
                              </button>
                              {renderDragOverlay(slotKey)}
                            </>
                          );
                        })()
                      ) : (
                        <>
                          <Plus className="w-5 h-5 text-brand-muted mb-1" />
                          <span className="text-[11px] text-white font-medium">
                            {t("images.workspace.refLabel", { n: i + 1 })}
                          </span>
                          <span className="text-[11px] text-brand-muted mt-0.5">
                            {t("images.workspace.clickOrDrop")}
                          </span>
                        </>
                      )}

                      {isMenuOpen && hasImg ? (
                        <div
                          onClick={(e) => e.stopPropagation()}
                          className={`absolute left-0 ${
                            maxRefSlots === 10 && i >= 5
                              ? "bottom-full mb-1.5"
                              : "top-full mt-1.5"
                          } w-52 z-40 rounded-xl bg-brand-card border border-brand-border p-2 flex flex-col gap-1.5 shadow-2xl`}
                        >
                          {onRefImageModesChange && (
                            <div className="space-y-1 pb-1.5 border-b border-brand-border">
                              <div className="text-[10px] font-bold uppercase tracking-wider text-brand-muted px-1">
                                {t("images.workspace.photoProcessing")}
                              </div>
                              {(
                                [
                                  { id: "as_is" as RefSlotProcessMode, label: t("images.workspace.asIs") },
                                  { id: "clothes_only" as RefSlotProcessMode, label: t("images.workspace.clothesOnly") },
                                  { id: "remove_bg" as RefSlotProcessMode, label: t("images.workspace.noBg") },
                                ] as const
                              ).map((opt) => {
                                const currentMode: RefSlotProcessMode =
                                  refImageModes[i] || "as_is";
                                const needsDownload =
                                  opt.id !== "as_is" && !isHumanParserInstalled;
                                const isActive = currentMode === opt.id && !needsDownload;
                                return (
                                  <button
                                    key={opt.id}
                                    type="button"
                                    disabled={Boolean(isGenerationBusy || promptState.isGenerating)}
                                    onClick={() => {
                                      setActiveSlotMenu(null);
                                      if (needsDownload) {
                                        onRequestDownloadHumanParser?.();
                                      } else {
                                        const totalLen = Math.max(maxRefSlots, refImages.length);
                                        const nextModes: RefSlotProcessMode[] = Array.from(
                                          { length: totalLen },
                                          (_, idx) => refImageModes[idx] || "as_is"
                                        );
                                        nextModes[i] = opt.id;
                                        onRefImageModesChange(nextModes);
                                      }
                                    }}
                                    className={`w-full flex items-center justify-between gap-2 px-2 py-1 rounded-lg text-[11px] font-semibold transition-colors disabled:opacity-45 disabled:cursor-not-allowed cursor-pointer ${
                                      isActive
                                        ? "bg-brand-accent text-black font-bold"
                                        : "bg-brand-input/60 hover:bg-brand-border text-white"
                                    }`}
                                  >
                                    <span>{opt.label}</span>
                                    {needsDownload ? (
                                      <span className="text-[9px] px-1.5 py-0.5 rounded bg-brand-accent/15 text-brand-accent border border-brand-accent/30 flex items-center gap-0.5">
                                        <Download className="w-2.5 h-2.5" />
                                        {t("images.workspace.download")}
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
                            onClick={() => {
                              setActiveSlotMenu(null);
                              void pickRef2ImgSlot(i);
                            }}
                            className="w-full flex items-center justify-center gap-1.5 px-2 py-1.5 rounded-lg bg-brand-accent hover:bg-brand-accent-hover text-black text-[11px] font-bold transition-colors cursor-pointer"
                          >
                            <Upload className="w-3 h-3" />
                            <span>{t("images.workspace.replaceDisk")}</span>
                          </button>
                          <button
                            type="button"
                            onClick={() => {
                              setActiveSlotMenu(null);
                              setTargetRefSlot(i);
                              handleOpenPicker("ref2img", t("images.workspace.pickRefFromGallery", { n: i + 1 }));
                            }}
                            className="w-full flex items-center justify-center gap-1.5 px-2 py-1.5 rounded-lg bg-brand-input hover:bg-brand-border text-white text-[11px] font-semibold border border-brand-border transition-colors cursor-pointer"
                          >
                            <FolderOpen className="w-3 h-3 text-brand-accent" />
                            <span>{t("images.workspace.replaceGallery")}</span>
                          </button>
                        </div>
                      ) : (
                        renderSlotMenu({
                          slotKey,
                          hasMedia: hasImg,
                          onDisk: () => {
                            void pickRef2ImgSlot(i);
                          },
                          onGallery: () => {
                            setTargetRefSlot(i);
                            handleOpenPicker("ref2img", t("images.workspace.pickRefFromGallery", { n: i + 1 }));
                          },
                        })
                      )}
                    </div>
                  );
                })}
              </div>

              <div className="flex items-center justify-between pt-1">
                <span className="text-[11px] text-brand-muted">
                  {t("images.workspace.loadedRefsCount", { filled: filledRefCount, max: maxRefSlots })}
                </span>
                {filledRefCount > 1 && (
                  <button
                    type="button"
                    onClick={() => {
                      setActiveSlotMenu(null);
                      onRefImagesChange(Array.from({ length: maxRefSlots }, () => ""));
                      onRefImageModesChange?.(Array.from({ length: maxRefSlots }, () => "as_is"));
                    }}
                    className="flex items-center space-x-1 px-2.5 py-1 rounded bg-brand-input hover:bg-rose-950/60 text-brand-muted hover:text-rose-300 border border-brand-border hover:border-rose-500/50 text-[11px] font-medium transition-colors cursor-pointer"
                    title={t("images.workspace.clearAllRefsTitle")}
                  >
                    <Trash2 className="w-3 h-3" />
                    <span>{t("images.workspace.clearAll")}</span>
                  </button>
                )}
              </div>

              <input
                ref={refFileInputRef}
                type="file"
                accept="image/*"
                className="hidden"
                onChange={handleAddRefImage}
              />

              {ref2ImgHoverPreview && (
                <div
                  style={{
                    top: `${ref2ImgHoverPreview.top}px`,
                    left: `${ref2ImgHoverPreview.left}px`,
                  }}
                  className="fixed z-50 pointer-events-none p-2 bg-brand-card border border-brand-accent/70 rounded-xl shadow-2xl space-y-1.5"
                >
                  <div
                    className={`rounded-lg overflow-hidden ${
                      ref2ImgHoverPreview.isCutout ? "xaxix-checkerboard" : "bg-brand-black"
                    }`}
                  >
                    <img
                      src={ref2ImgHoverPreview.src}
                      alt={ref2ImgHoverPreview.label}
                      className="max-w-[260px] max-h-[260px] object-contain block"
                    />
                  </div>
                  <div className="flex items-center justify-between gap-2 text-[10px]">
                    <span className="font-bold text-white">{ref2ImgHoverPreview.label}</span>
                    {ref2ImgHoverPreview.fallback ? (
                      <span className="text-amber-400 font-medium truncate max-w-[180px]">
                        {t("images.workspace.notFoundSource")}
                      </span>
                    ) : ref2ImgHoverPreview.mode !== "as_is" ? (
                      <span className="text-brand-accent font-semibold">
                        {ref2ImgHoverPreview.mode === "clothes_only" ? t("images.workspace.clothesOnly") : t("images.workspace.noBg")}
                      </span>
                    ) : null}
                  </div>
                </div>
              )}
            </div>
          )}

          {/* Tab 3: Image Edit Top Result Bar (View Switcher + Accept) */}
          {section === "images" &&
            imageTab === "edit" &&
            Boolean(currentResult) &&
            !promptState.isGenerating && (
              <div className="mb-3 p-2 bg-brand-card rounded-xl border border-brand-border flex flex-wrap items-center justify-between gap-2 shrink-0">
                <div className="inline-flex items-center p-0.5 bg-brand-black rounded-lg border border-brand-border gap-0.5">
                  {(
                    [
                      { id: "editor" as const, label: t("images.workspace.editViewEditor"), icon: PenTool },
                      { id: "compare" as const, label: t("images.workspace.editViewCompare"), icon: SlidersHorizontal },
                      { id: "blend" as const, label: t("images.workspace.editViewBlend"), icon: Layers },
                      { id: "side_by_side" as const, label: t("images.workspace.editViewSide"), icon: Columns2 },
                    ] as const
                  ).map((v) => {
                    const Icon = v.icon;
                    const active = editViewMode === v.id;
                    return (
                      <button
                        key={v.id}
                        type="button"
                        aria-pressed={active}
                        onClick={() => setEditViewMode(v.id)}
                        className={`flex items-center gap-1.5 px-2.5 py-1.5 rounded-md text-xs font-semibold transition-all cursor-pointer ${
                          active
                            ? "bg-brand-accent text-black font-extrabold shadow-sm"
                            : "text-brand-muted hover:text-white"
                        }`}
                      >
                        <Icon className="w-3.5 h-3.5 shrink-0" />
                        <span>{v.label}</span>
                      </button>
                    );
                  })}
                </div>

                <div className="flex items-center gap-2">
                  {onSaveEditToGallery && (() => {
                    const isDirtyBlend = editViewMode === "blend" && editBlendDirty && !savedBlendToGallery;
                    const alreadyInGallery = !isDirtyBlend && (Boolean(currentResult?.assetId) || savedBlendToGallery);
                    if (alreadyInGallery) {
                      return (
                        <span
                          className="inline-flex items-center gap-1 px-2.5 py-1.5 rounded-lg bg-emerald-500/15 border border-emerald-500/35 text-emerald-300 text-xs font-semibold shrink-0"
                          title={t("images.workspace.inGalleryTitle")}
                        >
                          <Check className="w-3.5 h-3.5 shrink-0" />
                          <span>{t("images.workspace.inGalleryBadge").replace(/^✓\s*/, "")}</span>
                        </span>
                      );
                    }
                    return (
                      <button
                        type="button"
                        disabled={isSavingEditToGallery}
                        onClick={async () => {
                          if (isSavingEditToGallery) return;
                          setIsSavingEditToGallery(true);
                          try {
                            if (editViewMode === "blend" && editBlendCanvasRef.current) {
                              const bytes = await editBlendCanvasRef.current.exportBlendedBytes();
                              if (!bytes) return;
                              const ok = await onSaveEditToGallery({ bytes });
                              if (ok) {
                                setSavedBlendToGallery(true);
                              }
                            } else if (currentResult?.filePath) {
                              await onSaveEditToGallery({ sourcePath: currentResult.filePath });
                            }
                          } finally {
                            setIsSavingEditToGallery(false);
                          }
                        }}
                        className="flex items-center gap-1.5 px-2.5 py-1.5 rounded-lg bg-brand-input hover:bg-brand-border text-brand-text border border-brand-border text-xs font-semibold transition-colors cursor-pointer disabled:opacity-60 disabled:cursor-wait shrink-0"
                        title={
                          editViewMode === "blend"
                            ? t("images.workspace.saveLayerToGalleryTitle")
                            : t("images.workspace.saveToGalleryTitle")
                        }
                      >
                        {isSavingEditToGallery ? (
                          <Loader2 className="w-3.5 h-3.5 shrink-0 animate-spin" />
                        ) : (
                          <Save className="w-3.5 h-3.5 shrink-0" />
                        )}
                        <span>
                          {isSavingEditToGallery
                            ? t("images.workspace.savingToGalleryBtn")
                            : t("images.workspace.saveToGalleryBtn")}
                        </span>
                      </button>
                    );
                  })()}
                  {onAcceptEditResult && (
                    <button
                      type="button"
                      onClick={() => {
                        if (editViewMode === "blend" && editBlendCanvasRef.current) {
                          void editBlendCanvasRef.current.applyLayer();
                        } else {
                          onAcceptEditResult();
                        }
                      }}
                      className="flex items-center gap-1.5 px-3 py-1.5 rounded-lg bg-brand-accent hover:bg-brand-accent-hover text-black text-xs font-extrabold shadow-sm transition-colors cursor-pointer"
                      title={
                        editViewMode === "blend"
                          ? t("images.workspace.acceptLayerTitle")
                          : t("images.workspace.acceptResultTitle")
                      }
                    >
                      <CheckCircle2 className="w-3.5 h-3.5 shrink-0" />
                      <span>
                        {editViewMode === "blend"
                          ? t("images.workspace.acceptLayerBtn")
                          : t("images.workspace.acceptResultBtn")}
                      </span>
                    </button>
                  )}
                  {(onClearEditResult || onClearResult) && (
                    <button
                      type="button"
                      onClick={() => (onClearEditResult || onClearResult)?.()}
                      className="p-1.5 rounded-lg bg-brand-input hover:bg-brand-border text-brand-muted hover:text-white border border-brand-border transition-colors cursor-pointer"
                      title={t("images.workspace.hideResultTitle")}
                      aria-label={t("images.workspace.hideResultAria")}
                    >
                      <X className="w-3.5 h-3.5" />
                    </button>
                  )}
                </div>
              </div>
            )}

          {/* Tab 3: Image Edit (Inpainting Canvas) + Result Views */}
          <div
            className={
              section === "images" &&
              imageTab === "edit" &&
              !promptState.isGenerating &&
              Boolean(currentResult) &&
              editViewMode === "side_by_side"
                ? "grid grid-cols-1 xl:grid-cols-2 gap-3 flex-1 min-h-0 overflow-hidden"
                : "contents"
            }
          >
          {section === "images" &&
            imageTab === "edit" &&
            (promptState.isGenerating ||
              !currentResult ||
              editViewMode === "editor" ||
              editViewMode === "side_by_side") && (
              <div className="relative flex-1 min-h-0 h-full flex flex-col overflow-hidden">
                {(() => {
                  const isIdeogramEditEngine =
                    (promptState.imageBaseModel || "base") === "ideogram46";
                  const subMode = isIdeogramEditEngine
                    ? resolveIdeogramEditSubMode(promptState)
                    : editExpandMode
                    ? "outpaint"
                    : "normal";
                  const baseSrc = editBaseImage ? convertFileSrc(editBaseImage) : null;
                  const imgRatio =
                    editSourceDims && editSourceDims.width > 0 && editSourceDims.height > 0
                      ? editSourceDims.width / editSourceDims.height
                      : null;
                  const srcW = editSourceDims?.width || 1024;
                  const srcH = editSourceDims?.height || 1024;
                  const outPad = isIdeogramEditEngine
                    ? promptState.ideogramOutpaint ||
                      (editOutpaintPad
                        ? {
                            pad_left: editOutpaintPad.left,
                            pad_right: editOutpaintPad.right,
                            pad_top: editOutpaintPad.top,
                            pad_bottom: editOutpaintPad.bottom,
                            rotate_deg: 0,
                          }
                        : {
                            pad_left: 0,
                            pad_right: 0,
                            pad_top: 0,
                            pad_bottom: 0,
                            rotate_deg: 0,
                          })
                    : editOutpaintPad
                    ? {
                        pad_left: editOutpaintPad.left,
                        pad_right: editOutpaintPad.right,
                        pad_top: editOutpaintPad.top,
                        pad_bottom: editOutpaintPad.bottom,
                        rotate_deg: 0,
                      }
                    : promptState.ideogramOutpaint
                    ? { ...promptState.ideogramOutpaint, rotate_deg: 0 }
                    : {
                        pad_left: 0,
                        pad_right: 0,
                        pad_top: 0,
                        pad_bottom: 0,
                        rotate_deg: 0,
                      };
                  const outDims = computeIdeogramOutpaintDims(
                    srcW,
                    srcH,
                    outPad,
                    isIdeogramEditEngine
                  );

                  return (
                    <>
                      <IdeogramEditPanel
                        baseImageSrc={baseSrc}
                        promptState={promptState}
                        onPromptStateChange={onPromptStateChange}
                        isIdeogramEngine={isIdeogramEditEngine}
                        editExpandMode={editExpandMode}
                        onEditExpandModeChange={onEditExpandModeChange}
                        editOutpaintPad={editOutpaintPad}
                        onEditOutpaintPadChange={onEditOutpaintPadChange}
                        isOutpaintLoraInstalled={isIdeogram46OutpaintLoraInstalled}
                        isDownloadingOutpaintLora={isDownloadingIdeogramOutpaint}
                        onDownloadOutpaintLora={onDownloadIdeogram46OutpaintLora}
                        hideOutpaintPreview={Boolean(editBaseImage)}
                      />

                      {!editBaseImage || subMode === "normal" ? (
                        <MaskCanvas
                          baseImage={editBaseImage}
                          onBaseImageChange={onEditBaseImageChange}
                          maskDataUrl={editMaskDataUrl}
                          onMaskChange={onEditMaskDataUrlChange}
                          lastMaskDataUrl={lastEditMaskDataUrl}
                          onRestoreLastMask={onRestoreLastEditMask}
                          denoise={editDenoise}
                          onDenoiseChange={onEditDenoiseChange}
                          expandMode={false}
                          compact={!promptState.isGenerating && Boolean(currentResult) && editViewMode === "side_by_side"}
                          outpaintPad={null}
                          onOutpaintPadChange={onEditOutpaintPadChange}
                          onOpenGallery={() =>
                            handleOpenPicker("edit_base", t("images.workspace.pickEditBase"))
                          }
                          onClearResult={onClearEditResult}
                          onError={reportAttachmentError}
                          workspacePath={workspacePath}
                          isHumanParserInstalled={isHumanParserInstalled}
                          isSam3Installed={isSam3Installed}
                          isMiganInstalled={isMiganInstalled}
                          isDownloadingSam3={isDownloadingSam3}
                          isDownloadingMigan={isDownloadingMigan}
                          isMagicErasing={isMagicErasing}
                          onDownloadSam3={onDownloadSam3}
                          onDownloadMigan={onDownloadMigan}
                          onMagicErase={onMagicErase}
                          isGenerationBusy={Boolean(isGenerationBusy || promptState.isGenerating)}
                          onAutoMaskBusyChange={onParsingBusyChange}
                          onRequestDownloadHumanParser={onRequestDownloadHumanParser}
                        />
                      ) : subMode === "edit_box" ? (
                        <IdeogramBoxCanvas
                          boxes={promptState.ideogramEditBoxes || []}
                          onChange={(next) =>
                            onPromptStateChange((prev) => ({
                              ...prev,
                              ideogramEditBoxes: next,
                            }))
                          }
                          maxBoxes={2}
                          borderColor="#FF2A2A"
                          backgroundImageSrc={baseSrc}
                          naturalWidth={editSourceDims?.width}
                          naturalHeight={editSourceDims?.height}
                          aspectRatio={imgRatio || 1}
                          enableViewportControls
                          onReplaceImage={() =>
                            handleOpenPicker("edit_base", t("images.workspace.pickEditBase"))
                          }
                          onClearImage={() => {
                            onEditBaseImageChange(null);
                            onClearEditResult?.();
                          }}
                          onClearBoxes={() =>
                            onPromptStateChange((prev) => ({
                              ...prev,
                              ideogramEditBoxes: [],
                            }))
                          }
                          hintText={t("images.workspace.boxHintText")}
                        />
                      ) : subMode === "text_edit" ? (
                        <div className="flex-1 min-h-0 overflow-hidden">
                          <IdeogramTextLayoutEditor
                            aspectRatio={promptState.aspectRatio}
                            boxes={promptState.ideogramEditTextBoxes || []}
                            onChange={(next) =>
                              onPromptStateChange((prev) => ({
                                ...prev,
                                ideogramEditTextBoxes: next,
                              }))
                            }
                            backgroundImageSrc={baseSrc}
                            mode="edit"
                            imageNaturalRatio={imgRatio}
                            imageNaturalDims={editSourceDims}
                            hideCloseButton
                            onReplaceImage={() =>
                              handleOpenPicker("edit_base", t("images.workspace.pickEditBase"))
                            }
                            onClearImage={() => {
                              onEditBaseImageChange(null);
                              onClearEditResult?.();
                            }}
                            onClose={() =>
                              onPromptStateChange((prev) => ({
                                ...prev,
                                ideogramEditTextBoxesEnabled: false,
                              }))
                            }
                          />
                        </div>
                      ) : (
                        <IdeogramOutpaintCanvas
                          baseImageSrc={baseSrc!}
                          srcWidth={srcW}
                          srcHeight={srcH}
                          outCanvasW={outDims.canvasW}
                          outCanvasH={outDims.canvasH}
                          outWidth={isIdeogramEditEngine ? outDims.w : outDims.canvasW}
                          outHeight={isIdeogramEditEngine ? outDims.h : outDims.canvasH}
                          pad={outPad}
                          allowRotation={isIdeogramEditEngine}
                          onPadChange={(next) => {
                            onPromptStateChange((prev) => ({
                              ...prev,
                              ideogramOutpaint: next,
                            }));
                            onEditOutpaintPadChange?.({
                              left: next.pad_left,
                              right: next.pad_right,
                              top: next.pad_top,
                              bottom: next.pad_bottom,
                              feather: editOutpaintPad?.feather ?? 40,
                            });
                          }}
                          onReplaceImage={() =>
                            handleOpenPicker("edit_base", t("images.workspace.pickEditBase"))
                          }
                          onClearImage={() => {
                            onEditBaseImageChange(null);
                            onClearEditResult?.();
                          }}
                        />
                      )}
                    </>
                  );
                })()}
                {promptState.isGenerating && (
                  <div className="absolute inset-0 z-40 rounded-2xl bg-brand-black/65 backdrop-blur-sm flex items-center justify-center p-6">
                    <GenerationProgressBar
                      progress={generationProgress}
                      hiresFix={!promptState.draftMode && promptState.hiresFix}
                      isVideo={false}
                      imageBaseModel={promptState.imageBaseModel || "base"}
                      imageTab={imageTab}
                      draftMode={Boolean(promptState.draftMode)}
                      expectedSteps={promptState.steps}
                      startedAtMs={generationStartedAtMs}
                      etaKey={generationEtaKey}
                      onCancel={onCancelGeneration}
                    />
                  </div>
                )}
              </div>
            )}

          {/* Tab 5: Smart Presets Section (Dedicated Canvas + Before/After) */}
          {section === "images" && imageTab === "presets" && !promptState.isGenerating && (
            <PresetsCanvasSection
              activePresetKind={activePresetKind}
              baseImage={presetBaseImage}
              sourceDims={presetSourceDims}
              resultSrc={currentResult ? currentResult.filePath || currentResult.url : null}
              isGenerating={Boolean(isGenerationBusy || promptState.isGenerating || isApplyingSmartPreset)}
              onBaseImageChange={onPresetBaseImageChange}
              onSourceDimsChange={onPresetSourceDimsChange}
              onOpenGalleryPicker={() => handleOpenPicker("preset_base", t("images.workspace.pickPresetBase"))}
              onRefineDetails={
                onRefineDetailsFrame && currentResult
                  ? () => onRefineDetailsFrame(currentResult)
                  : undefined
              }
            />
          )}

          {/* Tab 4: Character Sheet Section */}
          {section === "images" && imageTab === "charsheet" && (
            <CharacterSheetSection
              layout={csLayout}
              onLayoutChange={onCsLayoutChange}
              charRef={csCharRef}
              onCharRefChange={onCsCharRefChange}
              charRefs={csCharRefs}
              onCharRefsChange={onCsCharRefsChange}
              outfitRef={csOutfitRef}
              onOutfitRefChange={onCsOutfitRefChange}
              outfitRefMode={csOutfitRefMode}
              onOutfitRefModeChange={onCsOutfitRefModeChange}
              workspacePath={workspacePath}
              isHumanParserInstalled={isHumanParserInstalled}
              isGenerationBusy={Boolean(isGenerationBusy || promptState.isGenerating)}
              onSlotCutoutBusyChange={onParsingBusyChange}
              onRequestDownloadHumanParser={onRequestDownloadHumanParser}
              expressionsMode={csExpressionsMode}
              clothingMode={csClothingMode}
              gpuVramGb={gpuVramGb}
              draftMode={Boolean(promptState.draftMode)}
              imageBaseModel={
                promptState.imageBaseModel === "qwen_21" ||
                promptState.imageBaseModel === "ideogram46"
                  ? promptState.imageBaseModel
                  : "base"
              }
              onOpenGallery={(slot) =>
                handleOpenPicker(
                  slot,
                  slot === "outfit"
                    ? t("images.workspace.pickOutfitRef")
                    : t("images.workspace.pickCharRef")
                )
              }
              onError={reportAttachmentError}
            />
          )}

          {/* Video Section: Image-to-Video Slot (img2vid) */}
          {section === "videos" && videoTab === "img2vid" && (() => {
            const slotKey = "img2vid_first";
            const hasFrame = Boolean(videoFirstFrame);
            const isDragOver = dragOverSlot === slotKey;
            const isMenuOpen = activeSlotMenu === slotKey;
            const isCompactStrip = Boolean(currentResult && !promptState.isGenerating);
            const videoUpscaleLabel =
              promptState.videoEnableUpscaler && !promptState.draftMode
                ? promptState.videoUpscaleMode === "quality"
                  ? "FullHD (SeedVR2)"
                  : promptState.videoUpscaleMode === "rtx_vsr" && supportsRtxVsr
                  ? "FullHD (RTX VSR)"
                  : "FullHD (Fast)"
                : undefined;

            return (
              <div
                className={
                  isCompactStrip
                    ? "mb-3 px-3 py-2 rounded-xl bg-brand-card border border-brand-border flex items-center justify-between gap-3 shrink-0"
                    : "flex-1 min-h-[360px] p-4 rounded-2xl bg-brand-card border border-brand-border flex flex-col gap-3 relative overflow-hidden"
                }
              >
                <input
                  ref={videoFirstInputRef}
                  type="file"
                  accept="image/*"
                  className="hidden"
                  onChange={async (e) => {
                    const file = e.target.files?.[0];
                    e.target.value = "";
                    if (file) {
                      await handleSingleImageSelection(file, onVideoFirstFrameChange);
                    }
                  }}
                />

                {isCompactStrip ? (
                  <>
                    <div className="flex items-center gap-3 min-w-0">
                      <div className="relative h-14 w-24 rounded-lg overflow-hidden border border-brand-border bg-brand-bg shrink-0">
                        {videoFirstFrame ? (
                          <img
                            src={convertFileSrc(videoFirstFrame)}
                            alt={t("images.workspace.startFrameAlt")}
                            className="w-full h-full object-contain"
                          />
                        ) : null}
                        <span className="absolute bottom-1 left-1 px-1 py-0.5 rounded bg-black/80 text-brand-accent font-mono text-[10px] font-bold leading-none">
                          {t("images.workspace.secZero")}
                        </span>
                      </div>
                      <div className="min-w-0">
                        <div className="text-xs font-bold text-white flex items-center gap-1.5">
                          <Camera className="w-3.5 h-3.5 text-brand-accent shrink-0" />
                          <span>{t("images.workspace.startFrame")}</span>
                        </div>
                        <p className="text-[11px] text-brand-muted truncate">
                          {t("images.workspace.startFrameSub")}
                        </p>
                      </div>
                    </div>
                    <div className="flex items-center gap-1.5 shrink-0">
                      <button
                        type="button"
                        onClick={() => void pickVideoFirstFrameDisk()}
                        className="px-2.5 py-1 bg-brand-input hover:bg-brand-border text-white text-[11px] font-semibold rounded border border-brand-border transition-colors cursor-pointer"
                      >
                        {t("images.workspace.replaceEllipsis")}
                      </button>
                      <button
                        type="button"
                        onClick={() =>
                          handleOpenPicker("video_first_frame", t("images.workspace.pickFirstFrame"))
                        }
                        className="flex items-center gap-1 px-2.5 py-1 bg-brand-input hover:bg-brand-border text-brand-accent text-[11px] font-bold rounded border border-brand-border transition-colors cursor-pointer"
                      >
                        <FolderOpen className="w-3 h-3" />
                        <span>{t("images.workspace.gallery")}</span>
                      </button>
                    </div>
                  </>
                ) : (
                  <>
                    <div className="flex items-center justify-between gap-2 shrink-0">
                      <span className="text-xs font-bold text-white uppercase tracking-wider flex items-center gap-2">
                        <Camera className="w-4 h-4 text-brand-accent" />
                        <span>{t("images.workspace.i2vHeader")}</span>
                      </span>
                      <div className="flex items-center gap-1.5">
                        <span className="px-2 py-0.5 rounded bg-brand-accent/15 border border-brand-accent/40 text-brand-accent font-mono text-[11px] font-bold">
                          {t("images.workspace.secZero")}
                        </span>
                      </div>
                    </div>

                    <div
                      data-slot-menu={slotKey}
                      onDragEnter={(e) => {
                        e.preventDefault();
                        e.stopPropagation();
                        if (dragOverSlot !== slotKey) setDragOverSlot(slotKey);
                      }}
                      onDragOver={(e) => {
                        e.preventDefault();
                        e.stopPropagation();
                        if (e.dataTransfer) e.dataTransfer.dropEffect = "copy";
                        if (dragOverSlot !== slotKey) setDragOverSlot(slotKey);
                      }}
                      onDragLeave={(e) => {
                        if (e.currentTarget.contains(e.relatedTarget as Node)) return;
                        if (dragOverSlot === slotKey) setDragOverSlot(null);
                      }}
                      onDrop={async (e) => {
                        e.preventDefault();
                        e.stopPropagation();
                        setDragOverSlot(null);
                        setActiveSlotMenu(null);
                        const file = e.dataTransfer.files?.[0];
                        if (file) {
                          await handleSingleImageSelection(file, onVideoFirstFrameChange);
                        }
                      }}
                      onClick={() => {
                        setActiveSlotMenu(isMenuOpen ? null : slotKey);
                      }}
                      className={`relative flex-1 min-h-[280px] rounded-xl transition-colors overflow-hidden flex flex-col items-center justify-center cursor-pointer ${
                        hasFrame
                          ? `border bg-brand-bg ${
                              isDragOver
                                ? "border-brand-accent ring-2 ring-brand-accent/40"
                                : "border-brand-border hover:border-brand-accent/70"
                            }`
                          : `border-2 border-dashed p-6 text-center ${
                              isDragOver
                                ? "border-brand-accent bg-brand-accent/10"
                                : "border-brand-border hover:border-brand-accent bg-brand-input/25"
                            }`
                      }`}
                    >
                      {hasFrame && videoFirstFrame ? (
                        <>
                          <img
                            src={convertFileSrc(videoFirstFrame)}
                            alt={t("images.workspace.startFrameAlt")}
                            className="w-full h-full max-h-[520px] object-contain"
                          />
                          <span className="absolute top-2.5 left-2.5 px-2 py-0.5 bg-black/80 border border-brand-accent/40 text-brand-accent font-mono text-[11px] font-bold rounded">
                            &lt;Picture 1&gt; · {t("images.workspace.secZero")}
                          </span>
                          <button
                            type="button"
                            onClick={(e) => {
                              e.stopPropagation();
                              setActiveSlotMenu(null);
                              onVideoFirstFrameChange(null);
                            }}
                            className="absolute top-2.5 right-2.5 p-1.5 bg-black/80 hover:bg-rose-900 text-white rounded-lg transition-colors cursor-pointer"
                            title={t("images.workspace.removeStartTitle")}
                            aria-label={t("images.workspace.removeStartTitle")}
                          >
                            <X className="w-4 h-4" />
                          </button>
                          {renderDragOverlay(slotKey)}
                          {renderSlotMenu({
                            slotKey,
                            hasMedia: true,
                            onDisk: () => void pickVideoFirstFrameDisk(),
                            onGallery: () =>
                              handleOpenPicker("video_first_frame", t("images.workspace.pickFirstFrame")),
                          })}
                        </>
                      ) : (
                        <>
                          <div className="w-14 h-14 rounded-2xl bg-brand-input border border-brand-border flex items-center justify-center mb-3">
                            <Upload className="w-6 h-6 text-brand-accent" />
                          </div>
                          <span className="text-sm font-bold text-white">
                            {t("images.workspace.dropStartTitle")}
                          </span>
                          <span className="text-xs text-brand-muted mt-1 max-w-md">
                            {t("images.workspace.dropStartSub")}
                          </span>
                          <div className="flex items-center space-x-2.5 mt-4">
                            <button
                              type="button"
                              onClick={(e) => {
                                e.stopPropagation();
                                void pickVideoFirstFrameDisk();
                              }}
                              className="px-3.5 py-1.5 bg-brand-input hover:bg-brand-border text-white text-xs font-semibold rounded-lg border border-brand-border transition-colors cursor-pointer"
                            >
                              {t("images.workspace.browseDisk")}
                            </button>
                            <button
                              type="button"
                              onClick={(e) => {
                                e.stopPropagation();
                                handleOpenPicker("video_first_frame", t("images.workspace.pickFirstFrame"));
                              }}
                              className="flex items-center space-x-1.5 px-3.5 py-1.5 bg-brand-input hover:bg-brand-border text-brand-accent text-xs font-bold rounded-lg border border-brand-border transition-colors cursor-pointer"
                            >
                              <FolderOpen className="w-3.5 h-3.5" />
                              <span>{t("images.workspace.fromGallery")}</span>
                            </button>
                          </div>
                          {renderDragOverlay(slotKey, t("images.workspace.dropFrameHere"))}
                          {renderSlotMenu({
                            slotKey,
                            hasMedia: false,
                            onDisk: () => void pickVideoFirstFrameDisk(),
                            onGallery: () =>
                              handleOpenPicker("video_first_frame", t("images.workspace.pickFirstFrame")),
                          })}
                        </>
                      )}
                    </div>

                    {/* Generating overlay over input frame (identical to Edit) */}
                    {promptState.isGenerating && (
                      <div className="absolute inset-0 z-30 flex items-center justify-center bg-brand-black/65 backdrop-blur-sm p-6">
                        <GenerationProgressBar
                          progress={generationProgress}
                          hiresFix={false}
                          isVideo={true}
                          draftMode={Boolean(promptState.draftMode)}
                          expectedSteps={promptState.steps}
                          videoUpscaleLabel={videoUpscaleLabel}
                          startedAtMs={generationStartedAtMs}
                          etaKey={generationEtaKey}
                          onCancel={onCancelGeneration}
                        />
                      </div>
                    )}
                  </>
                )}
              </div>
            );
          })()}

          {/* Video Section: First & Last Frame Controls (flf2vid) */}
          {section === "videos" && videoTab === "flf2vid" && (() => {
            const flfEndSec = snapMinimaxDuration(promptState.videoDuration ?? 5).exactSec;
            const isCompactStrip = Boolean(currentResult && !promptState.isGenerating);
            const videoUpscaleLabel =
              promptState.videoEnableUpscaler && !promptState.draftMode
                ? promptState.videoUpscaleMode === "quality"
                  ? "FullHD (SeedVR2)"
                  : promptState.videoUpscaleMode === "rtx_vsr" && supportsRtxVsr
                  ? "FullHD (RTX VSR)"
                  : "FullHD (Fast)"
                : undefined;

            const handleSwapFrames = () => {
              const prevFirst = videoFirstFrame;
              const prevLast = videoLastFrame;
              onVideoFirstFrameChange(prevLast);
              onVideoLastFrameChange(prevFirst);
            };

            return (
              <div
                className={
                  isCompactStrip
                    ? "mb-3 px-3 py-2 rounded-xl bg-brand-card border border-brand-border flex items-center justify-between gap-3 shrink-0"
                    : "flex-1 min-h-[360px] p-4 rounded-2xl bg-brand-card border border-brand-border flex flex-col gap-3 relative overflow-hidden"
                }
              >
                <input
                  ref={videoFirstInputRef}
                  type="file"
                  accept="image/*"
                  className="hidden"
                  onChange={async (e) => {
                    const file = e.target.files?.[0];
                    e.target.value = "";
                    if (file) {
                      await handleSingleImageSelection(file, onVideoFirstFrameChange);
                    }
                  }}
                />
                <input
                  ref={videoLastInputRef}
                  type="file"
                  accept="image/*"
                  className="hidden"
                  onChange={async (e) => {
                    const file = e.target.files?.[0];
                    e.target.value = "";
                    if (file) {
                      await handleSingleImageSelection(file, onVideoLastFrameChange);
                    }
                  }}
                />

                {isCompactStrip ? (
                  <>
                    <div className="flex items-center gap-2.5 min-w-0">
                      <div className="relative h-14 w-24 rounded-lg overflow-hidden border border-brand-border bg-brand-bg shrink-0">
                        {videoFirstFrame && (
                          <img
                            src={convertFileSrc(videoFirstFrame)}
                            alt={t("images.workspace.firstFrameAlt")}
                            className="w-full h-full object-contain"
                          />
                        )}
                        <span className="absolute bottom-1 left-1 px-1 py-0.5 rounded bg-black/80 text-brand-accent font-mono text-[10px] font-bold leading-none">
                          {t("images.workspace.secZero")}
                        </span>
                      </div>
                      <button
                        type="button"
                        onClick={handleSwapFrames}
                        className="p-1.5 rounded-lg bg-brand-input hover:bg-brand-border text-brand-accent border border-brand-border transition-colors cursor-pointer shrink-0"
                        title={t("images.workspace.swapFramesTitle")}
                      >
                        <ArrowLeftRight className="w-3.5 h-3.5" />
                      </button>
                      <div className="relative h-14 w-24 rounded-lg overflow-hidden border border-brand-border bg-brand-bg shrink-0">
                        {videoLastFrame && (
                          <img
                            src={convertFileSrc(videoLastFrame)}
                            alt={t("images.workspace.lastFrameAlt")}
                            className="w-full h-full object-contain"
                          />
                        )}
                        <span className="absolute bottom-1 left-1 px-1 py-0.5 rounded bg-black/80 text-brand-accent font-mono text-[10px] font-bold leading-none">
                          {t("images.workspace.secVal", { s: flfEndSec.toFixed(2) })}
                        </span>
                      </div>
                    </div>
                    <div className="flex items-center gap-1.5 shrink-0">
                      <button
                        type="button"
                        onClick={() => void pickVideoFirstFrameDisk()}
                        className="px-2 py-1 bg-brand-input hover:bg-brand-border text-white text-[11px] font-semibold rounded border border-brand-border transition-colors cursor-pointer"
                        title={t("images.workspace.pickFirstDisk")}
                      >
                        {t("images.workspace.firstShort")}
                      </button>
                      <button
                        type="button"
                        onClick={() =>
                          handleOpenPicker("video_first_frame", t("images.workspace.pickFirstFrame"))
                        }
                        className="p-1 bg-brand-input hover:bg-brand-border text-brand-accent rounded border border-brand-border transition-colors cursor-pointer"
                        title={t("images.workspace.pickFirstGallery")}
                      >
                        <FolderOpen className="w-3.5 h-3.5" />
                      </button>
                      <button
                        type="button"
                        onClick={() => void pickVideoLastFrameDisk()}
                        className="px-2 py-1 bg-brand-input hover:bg-brand-border text-white text-[11px] font-semibold rounded border border-brand-border transition-colors cursor-pointer"
                        title={t("images.workspace.pickLastDisk")}
                      >
                        {t("images.workspace.lastShort")}
                      </button>
                      <button
                        type="button"
                        onClick={() =>
                          handleOpenPicker("video_last_frame", t("images.workspace.pickLastFrame"))
                        }
                        className="p-1 bg-brand-input hover:bg-brand-border text-brand-accent rounded border border-brand-border transition-colors cursor-pointer"
                        title={t("images.workspace.pickLastGallery")}
                      >
                        <FolderOpen className="w-3.5 h-3.5" />
                      </button>
                    </div>
                  </>
                ) : (
                  <>
                    <div className="flex flex-wrap items-center justify-between gap-2 shrink-0">
                      <span className="text-xs font-bold text-white uppercase tracking-wider flex items-center space-x-2">
                        <Play className="w-4 h-4 text-brand-accent" />
                        <span>{t("images.workspace.flfHeader")}</span>
                      </span>
                      <div className="flex items-center gap-2">
                        {(videoFirstFrame || videoLastFrame) && (
                          <button
                            type="button"
                            onClick={handleSwapFrames}
                            className="flex items-center space-x-1.5 px-2.5 py-1 bg-brand-input hover:bg-brand-border text-white hover:text-brand-accent text-[11px] font-semibold rounded-md border border-brand-border hover:border-brand-accent/60 transition-colors cursor-pointer"
                            title={t("images.workspace.swapFramesTitle")}
                          >
                            <ArrowLeftRight className="w-3.5 h-3.5 text-brand-accent" />
                            <span>{t("images.workspace.swapFramesBtn")}</span>
                          </button>
                        )}
                        <span className="text-[11px] font-mono text-brand-accent font-semibold">
                          {t("images.workspace.secZero")} → {t("images.workspace.secVal", { s: flfEndSec.toFixed(2) })}
                        </span>
                      </div>
                    </div>

                    <div className="grid grid-cols-2 gap-4 flex-1 min-h-[280px]">
                      {[
                        {
                          slotKey: "flf_first",
                          title: t("images.workspace.slot1Title"),
                          timeBadge: t("images.workspace.secZero"),
                          emptyTitle: t("images.workspace.slot1Empty"),
                          frameUrl: videoFirstFrame,
                          onFrameChange: onVideoFirstFrameChange,
                          inputRef: videoFirstInputRef,
                          onPickDisk: pickVideoFirstFrameDisk,
                          pickerId: "video_first_frame",
                          pickerLabel: t("images.workspace.pickFirstFrame"),
                        },
                        {
                          slotKey: "flf_last",
                          title: t("images.workspace.slot2Title"),
                          timeBadge: t("images.workspace.secVal", { s: flfEndSec.toFixed(2) }),
                          emptyTitle: t("images.workspace.slot2Empty"),
                          frameUrl: videoLastFrame,
                          onFrameChange: onVideoLastFrameChange,
                          inputRef: videoLastInputRef,
                          onPickDisk: pickVideoLastFrameDisk,
                          pickerId: "video_last_frame",
                          pickerLabel: t("images.workspace.pickLastFrame"),
                        },
                      ].map((slot) => {
                        const hasImg = Boolean(slot.frameUrl);
                        const isDragOver = dragOverSlot === slot.slotKey;
                        const isMenuOpen = activeSlotMenu === slot.slotKey;

                        return (
                          <div key={slot.slotKey} className="flex flex-col space-y-2 min-h-0">
                            <div className="flex items-center justify-between">
                              <span className="text-[11px] font-bold text-brand-muted uppercase">
                                {slot.title}
                              </span>
                              <span className="px-1.5 py-0.5 rounded bg-brand-accent/15 border border-brand-accent/40 text-brand-accent font-mono text-[10px] font-bold">
                                {slot.timeBadge}
                              </span>
                            </div>
                            <div
                              data-slot-menu={slot.slotKey}
                              onDragEnter={(e) => {
                                e.preventDefault();
                                e.stopPropagation();
                                if (dragOverSlot !== slot.slotKey) setDragOverSlot(slot.slotKey);
                              }}
                              onDragOver={(e) => {
                                e.preventDefault();
                                e.stopPropagation();
                                if (e.dataTransfer) e.dataTransfer.dropEffect = "copy";
                                if (dragOverSlot !== slot.slotKey) setDragOverSlot(slot.slotKey);
                              }}
                              onDragLeave={(e) => {
                                if (e.currentTarget.contains(e.relatedTarget as Node)) return;
                                if (dragOverSlot === slot.slotKey) setDragOverSlot(null);
                              }}
                              onDrop={async (e) => {
                                e.preventDefault();
                                e.stopPropagation();
                                setDragOverSlot(null);
                                setActiveSlotMenu(null);
                                const file = e.dataTransfer.files?.[0];
                                if (file) {
                                  await handleSingleImageSelection(file, slot.onFrameChange);
                                }
                              }}
                              onClick={() => setActiveSlotMenu(isMenuOpen ? null : slot.slotKey)}
                              className={`flex-1 min-h-[200px] rounded-xl transition-colors overflow-hidden relative p-3 text-center cursor-pointer flex flex-col items-center justify-center ${
                                hasImg
                                  ? `border bg-brand-bg ${
                                      isDragOver
                                        ? "border-brand-accent ring-2 ring-brand-accent/40"
                                        : "border-brand-border hover:border-brand-accent/70"
                                    }`
                                  : `border-2 border-dashed ${
                                      isDragOver
                                        ? "border-brand-accent bg-brand-accent/10"
                                        : "border-brand-border hover:border-brand-accent bg-brand-input/25"
                                    }`
                              }`}
                            >
                              {hasImg && slot.frameUrl ? (
                                <>
                                  <img
                                    src={convertFileSrc(slot.frameUrl)}
                                    alt={slot.title}
                                    className="w-full h-full max-h-[420px] object-contain"
                                  />
                                  <button
                                    type="button"
                                    onClick={(e) => {
                                      e.stopPropagation();
                                      setActiveSlotMenu(null);
                                      slot.onFrameChange(null);
                                    }}
                                    className="absolute top-2 right-2 p-1 bg-black/80 hover:bg-rose-900 text-white rounded-md transition-colors cursor-pointer"
                                    title={t("images.workspace.removeFrameTitle")}
                                    aria-label={t("images.workspace.removeSlotAria", { title: slot.title })}
                                  >
                                    <X className="w-3.5 h-3.5" />
                                  </button>
                                  {renderDragOverlay(slot.slotKey)}
                                </>
                              ) : (
                                <>
                                  <Upload className="w-6 h-6 text-brand-muted mb-1.5" />
                                  <span className="text-xs font-semibold text-white">
                                    {slot.emptyTitle}
                                  </span>
                                  <span className="text-[11px] text-brand-muted mt-0.5">
                                    {t("images.workspace.clickOrDropLower")}
                                  </span>
                                </>
                              )}

                              {renderSlotMenu({
                                slotKey: slot.slotKey,
                                hasMedia: hasImg,
                                onDisk: () => void slot.onPickDisk(),
                                onGallery: () => handleOpenPicker(slot.pickerId, slot.pickerLabel),
                              })}
                            </div>
                            <div className="flex items-center space-x-2 shrink-0">
                              <button
                                type="button"
                                onClick={() => void slot.onPickDisk()}
                                className="flex-1 py-1 px-2.5 bg-brand-input hover:bg-brand-border text-white text-[11px] font-semibold rounded border border-brand-border transition-colors cursor-pointer"
                              >
                                {hasImg ? t("images.workspace.replaceEllipsis") : t("images.workspace.browseEllipsis")}
                              </button>
                              <button
                                type="button"
                                onClick={() => handleOpenPicker(slot.pickerId, slot.pickerLabel)}
                                className="flex items-center justify-center space-x-1.5 py-1 px-2.5 bg-brand-input hover:bg-brand-border text-brand-accent text-[11px] font-bold rounded border border-brand-border transition-colors cursor-pointer"
                              >
                                <FolderOpen className="w-3 h-3" />
                                <span>{t("images.workspace.fromGallery")}</span>
                              </button>
                            </div>
                          </div>
                        );
                      })}
                    </div>

                    {/* Generating overlay over input frames (identical to Edit) */}
                    {promptState.isGenerating && (
                      <div className="absolute inset-0 z-30 flex items-center justify-center bg-brand-black/65 backdrop-blur-sm p-6">
                        <GenerationProgressBar
                          progress={generationProgress}
                          hiresFix={false}
                          isVideo={true}
                          draftMode={Boolean(promptState.draftMode)}
                          expectedSteps={promptState.steps}
                          videoUpscaleLabel={videoUpscaleLabel}
                          startedAtMs={generationStartedAtMs}
                          etaKey={generationEtaKey}
                          onCancel={onCancelGeneration}
                        />
                      </div>
                    )}
                  </>
                )}
              </div>
            );
          })()}

          {/* Video Section: Progressive Disclosure Multi-Reference Panel (ref2vid) */}
          {section === "videos" && videoTab === "ref2vid" && (() => {
            const totalVideoAudioCount = videoRefVideos.reduce(
              (acc, _, i) => acc + (videoRefVideoAudioFlags[i] ? 1 : 0),
              0
            );
            const isLowVramHint = totalVideoRefsCount > 4 && (gpuVramGb ?? 16) <= 16;

            return (
              <div
                onDragOver={(e) => {
                  e.preventDefault();
                }}
                onDrop={async (e) => {
                  const files = Array.from(e.dataTransfer.files || []);
                  if (files.length === 0) return;
                  // Auto-route dropped files if dropped outside specific image slot
                  const audioFiles = files.filter(
                    (f) => f.type.startsWith("audio/") || /\.(wav|mp3|ogg|flac|m4a)$/i.test(f.name)
                  );
                  const videoFiles = files.filter(
                    (f) => f.type.startsWith("video/") || /\.(mp4|webm|mov|mkv)$/i.test(f.name)
                  );
                  if (audioFiles.length > 0 || videoFiles.length > 0) {
                    e.preventDefault();
                    e.stopPropagation();
                    audioFiles.forEach(handleAudioFileFallback);
                    videoFiles.forEach(handleVideoFileFallback);
                  }
                }}
                className="mb-4 p-4 rounded-xl bg-brand-card border border-brand-border space-y-3"
              >
                {/* Header: Scene references (N/12) + Photo detail: Match | Max */}
                <div className="flex flex-wrap items-center justify-between gap-2">
                  <div className="flex items-center gap-2 min-w-0">
                    <Layers className="w-4 h-4 text-brand-accent shrink-0" />
                    <span className="text-xs font-bold text-white uppercase tracking-wider">
                      {t("images.workspace.sceneRefsHeader")}
                    </span>
                    <span
                      className={`text-[11px] font-mono font-bold px-1.5 py-0.5 rounded border ${
                        isLowVramHint
                          ? "bg-amber-500/15 border-amber-500/45 text-amber-300"
                          : "bg-brand-accent/15 border-brand-accent/40 text-brand-accent"
                      }`}
                      title={
                        isLowVramHint
                          ? t("images.workspace.sceneRefsWarn16")
                          : t("images.workspace.sceneRefsLimit")
                      }
                    >
                      {totalVideoRefsCount}/12
                    </span>
                    {videoRefImages.length > 1 && (
                      <button
                        type="button"
                        onClick={() => {
                          setActiveSlotMenu(null);
                          onVideoRefImagesChange?.([]);
                        }}
                        className="flex items-center gap-1 px-2 py-0.5 bg-brand-input hover:bg-rose-950/60 text-brand-muted hover:text-rose-300 text-[11px] font-medium rounded border border-brand-border hover:border-rose-500/50 transition-colors cursor-pointer"
                        title={t("images.workspace.clearPhotosTitle")}
                      >
                        <Trash2 className="w-3 h-3" />
                        <span>{t("images.workspace.clearPhotos")}</span>
                      </button>
                    )}
                  </div>

                  {/* Segmented toggle: Photo detail: Match | Max */}
                  <div
                    className="flex items-center gap-2"
                    title={t("images.workspace.photoDetailTip")}
                  >
                    <span className="text-[11px] text-brand-muted font-medium">
                      {t("images.workspace.photoDetailLabel")}
                    </span>
                    <div className="inline-flex rounded-md bg-brand-black p-0.5 border border-brand-border">
                      {(
                        [
                          { id: "match" as const, label: t("images.workspace.photoDetailMatch") },
                          { id: "max" as const, label: t("images.workspace.photoDetailMax") },
                        ] as const
                      ).map((opt) => {
                        const active = videoRefImageSize === opt.id;
                        return (
                          <button
                            key={opt.id}
                            type="button"
                            onClick={() => onVideoRefImageSizeChange?.(opt.id)}
                            className={`px-2 py-0.5 rounded text-[11px] font-semibold transition-colors cursor-pointer ${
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
                </div>

                {/* Hidden inputs */}
                <input
                  ref={videoRefFilesInputRef}
                  type="file"
                  accept="image/*"
                  multiple
                  className="hidden"
                  onChange={async (e) => {
                    const files = Array.from(e.target.files || []);
                    e.target.value = "";
                    if (files.length > 0 && onVideoRefImagesChange) {
                      const remaining = Math.min(
                        9 - videoRefImages.length,
                        12 - totalVideoRefsCount
                      );
                      if (remaining <= 0) return;
                      const { urls, errors } = await readImageFilesAsDataUrls(files, remaining);
                      if (urls.length > 0) {
                        clearAttachmentError();
                        onVideoRefImagesChange([...videoRefImages, ...urls].slice(0, 9));
                      }
                      if (errors.length > 0) {
                        reportAttachmentError(errors[0]);
                      }
                    }
                  }}
                />
                <input
                  ref={videoRefReplaceInputRef}
                  type="file"
                  accept="image/*"
                  className="hidden"
                  onChange={async (e) => {
                    const file = e.target.files?.[0];
                    e.target.value = "";
                    if (file && onVideoRefImagesChange) {
                      const { urls, errors } = await readImageFilesAsDataUrls([file], 1);
                      if (urls.length > 0) {
                        clearAttachmentError();
                        const next = [...videoRefImages];
                        if (targetVideoRefSlot >= 0 && targetVideoRefSlot < next.length) {
                          next[targetVideoRefSlot] = urls[0];
                          onVideoRefImagesChange(next);
                        }
                      }
                      if (errors.length > 0) {
                        reportAttachmentError(errors[0]);
                      }
                    }
                  }}
                />
                <input
                  ref={videoRefVideoInputRef}
                  type="file"
                  accept="video/mp4,video/webm,video/quicktime"
                  className="hidden"
                  onChange={(e) => {
                    const file = e.target.files?.[0];
                    e.target.value = "";
                    if (file) handleVideoFileFallback(file);
                  }}
                />
                <input
                  ref={videoAudioInputRef}
                  type="file"
                  accept="audio/*"
                  className="hidden"
                  onChange={(e) => {
                    const file = e.target.files?.[0];
                    e.target.value = "";
                    if (file) handleAudioFileFallback(file);
                  }}
                />

                {/* Primary Zone: All 9 Independent Photo Slots (<Picture 1..9>) */}
                <div className="space-y-1.5">
                  <div className="flex items-center justify-between text-[10px] font-semibold uppercase tracking-wider text-brand-muted">
                    <span>{t("images.workspace.photoRefsLabel")}</span>
                    <span className="font-mono">{videoRefImages.length}/9</span>
                  </div>
                  <div className="grid grid-cols-3 sm:grid-cols-5 2xl:grid-cols-9 gap-1.5">
                    {Array.from({ length: 9 }).map((_, idx) => {
                      const imgUrl = videoRefImages[idx];
                      const slotKey = `ref2vid_${idx}`;
                      const isDragOver = dragOverSlot === slotKey;
                      const isMenuOpen = activeSlotMenu === slotKey;
                      const limitReached = !imgUrl && totalVideoRefsCount >= 12;

                      if (imgUrl) {
                        return (
                          <div
                            key={slotKey}
                            data-slot-menu={slotKey}
                            onDragEnter={(e) => {
                              e.preventDefault();
                              e.stopPropagation();
                              if (dragOverSlot !== slotKey) setDragOverSlot(slotKey);
                            }}
                            onDragOver={(e) => {
                              e.preventDefault();
                              e.stopPropagation();
                              if (e.dataTransfer) e.dataTransfer.dropEffect = "copy";
                              if (dragOverSlot !== slotKey) setDragOverSlot(slotKey);
                            }}
                            onDragLeave={(e) => {
                              if (e.currentTarget.contains(e.relatedTarget as Node)) return;
                              if (dragOverSlot === slotKey) setDragOverSlot(null);
                            }}
                            onDrop={async (e) => {
                              e.preventDefault();
                              e.stopPropagation();
                              setDragOverSlot(null);
                              setActiveSlotMenu(null);
                              const file = e.dataTransfer.files?.[0];
                              if (file && onVideoRefImagesChange) {
                                const { urls, errors } = await readImageFilesAsDataUrls([file], 1);
                                if (urls.length > 0) {
                                  clearAttachmentError();
                                  const next = [...videoRefImages];
                                  next[idx] = urls[0];
                                  onVideoRefImagesChange(next);
                                }
                                if (errors.length > 0) {
                                  reportAttachmentError(errors[0]);
                                }
                              }
                            }}
                            onMouseEnter={(e) => {
                              if (activeSlotMenu) return;
                              const rect = e.currentTarget.getBoundingClientRect();
                              setRef2vaHoverPreview({
                                src: convertFileSrc(imgUrl),
                                top: Math.min(rect.bottom + 8, window.innerHeight - 300),
                                left: Math.min(rect.left, window.innerWidth - 320),
                              });
                            }}
                            onMouseLeave={() => setRef2vaHoverPreview(null)}
                            onClick={() => {
                              setRef2vaHoverPreview(null);
                              setActiveSlotMenu(isMenuOpen ? null : slotKey);
                            }}
                            className={`relative h-20 rounded-lg border bg-brand-bg shadow-sm cursor-pointer transition-colors group ${
                              isDragOver
                                ? "border-brand-accent ring-2 ring-brand-accent/40"
                                : "border-brand-border hover:border-brand-accent/70"
                            }`}
                          >
                            <img
                              src={convertFileSrc(imgUrl)}
                              alt={`Picture ${idx + 1}`}
                              className="w-full h-full object-contain rounded-lg"
                            />
                            <span className="absolute top-1 left-1 px-1 py-0.5 bg-black/80 text-brand-accent font-mono text-[9px] font-bold rounded leading-none">
                              #{idx + 1}
                            </span>
                            <button
                              type="button"
                              onClick={(e) => {
                                e.stopPropagation();
                                setActiveSlotMenu(null);
                                setRef2vaHoverPreview(null);
                                onVideoRefImagesChange?.(videoRefImages.filter((_, i) => i !== idx));
                              }}
                              className="absolute top-1 right-1 p-0.5 bg-black/80 hover:bg-rose-900 text-white rounded transition-colors cursor-pointer"
                              title={t("images.workspace.removeRefTitle")}
                              aria-label={t("images.workspace.removeRefPicAria", { n: idx + 1 })}
                            >
                              <X className="w-3 h-3" />
                            </button>

                            {renderDragOverlay(slotKey)}
                            {isMenuOpen && (
                              <div
                                onClick={(e) => e.stopPropagation()}
                                className="absolute left-0 top-full mt-1 w-44 bg-brand-card border border-brand-border rounded-lg shadow-2xl p-1 z-40 space-y-0.5"
                              >
                                <button
                                  type="button"
                                  onClick={() => {
                                    setActiveSlotMenu(null);
                                    void pickVideoRefImageReplaceDisk(idx);
                                  }}
                                  className="w-full flex items-center gap-2 px-2 py-1.5 rounded-md text-xs text-white hover:bg-brand-input hover:text-brand-accent transition-colors text-left cursor-pointer"
                                >
                                  <Upload className="w-3.5 h-3.5 text-brand-accent shrink-0" />
                                  <span>{t("images.workspace.replaceDiskEllipsis")}</span>
                                </button>
                                <button
                                  type="button"
                                  onClick={() => {
                                    setActiveSlotMenu(null);
                                    setTargetVideoRefSlot(idx);
                                    handleOpenPicker(
                                      "video_ref_replace",
                                      t("images.workspace.replacePicGallery", { n: idx + 1 })
                                    );
                                  }}
                                  className="w-full flex items-center gap-2 px-2 py-1.5 rounded-md text-xs text-white hover:bg-brand-input hover:text-brand-accent transition-colors text-left cursor-pointer"
                                >
                                  <FolderOpen className="w-3.5 h-3.5 text-brand-accent shrink-0" />
                                  <span>{t("images.workspace.fromGallery")}</span>
                                </button>
                              </div>
                            )}
                          </div>
                        );
                      }

                      return (
                        <div
                          key={slotKey}
                          data-slot-menu={slotKey}
                          onDragEnter={(e) => {
                            e.preventDefault();
                            e.stopPropagation();
                            if (!limitReached) setDragOverSlot(slotKey);
                          }}
                          onDragOver={(e) => {
                            e.preventDefault();
                            e.stopPropagation();
                            if (e.dataTransfer) e.dataTransfer.dropEffect = limitReached ? "none" : "copy";
                          }}
                          onDragLeave={(e) => {
                            if (e.currentTarget.contains(e.relatedTarget as Node)) return;
                            if (dragOverSlot === slotKey) setDragOverSlot(null);
                          }}
                          onDrop={async (e) => {
                            e.preventDefault();
                            e.stopPropagation();
                            setDragOverSlot(null);
                            if (limitReached || !onVideoRefImagesChange) return;
                            const files = e.dataTransfer.files;
                            if (files) {
                              const remaining = Math.min(
                                9 - videoRefImages.length,
                                12 - totalVideoRefsCount
                              );
                              if (remaining <= 0) return;
                              const { urls, errors } = await readImageFilesAsDataUrls(files, remaining);
                              if (urls.length > 0) {
                                clearAttachmentError();
                                onVideoRefImagesChange([...videoRefImages, ...urls].slice(0, 9));
                              }
                              if (errors.length > 0) {
                                reportAttachmentError(errors[0]);
                              }
                            }
                          }}
                          onClick={() => {
                            if (limitReached) return;
                            setActiveSlotMenu(isMenuOpen ? null : slotKey);
                          }}
                          className={`relative h-20 rounded-lg border border-dashed flex flex-col items-center justify-center p-1.5 text-center transition-colors group ${
                            limitReached
                              ? "opacity-40 cursor-not-allowed border-brand-border/50 bg-brand-black/20"
                              : isDragOver
                              ? "border-brand-accent bg-brand-accent/10 cursor-pointer"
                              : "border-brand-border hover:border-brand-accent bg-brand-input/20 cursor-pointer"
                          }`}
                          title={
                            limitReached
                              ? t("images.workspace.limit12Reached")
                              : t("images.workspace.addPicTitle", { n: idx + 1 })
                          }
                        >
                          <Plus className="w-3.5 h-3.5 text-brand-muted group-hover:text-brand-accent mb-0.5 transition-colors" />
                          <span className="text-[10px] font-mono font-semibold text-brand-muted group-hover:text-white leading-tight">
                            {t("images.workspace.photoNum", { n: idx + 1 })}
                          </span>
                          {!limitReached && isMenuOpen && (
                            <div
                              onClick={(e) => e.stopPropagation()}
                              className="absolute left-0 top-full mt-1 w-40 bg-brand-card border border-brand-border rounded-lg shadow-2xl p-1 z-40 space-y-0.5"
                            >
                              <button
                                type="button"
                                onClick={() => {
                                  setActiveSlotMenu(null);
                                  void pickVideoRefImagesAddDisk();
                                }}
                                className="w-full flex items-center gap-2 px-2 py-1.5 rounded-md text-xs text-white hover:bg-brand-input hover:text-brand-accent transition-colors text-left cursor-pointer"
                              >
                                <Upload className="w-3.5 h-3.5 text-brand-accent shrink-0" />
                                <span>{t("images.workspace.fromDiskEllipsis")}</span>
                              </button>
                              <button
                                type="button"
                                onClick={() => {
                                  setActiveSlotMenu(null);
                                  handleOpenPicker(
                                    "video_ref_images",
                                    t("images.workspace.pickPicGallery", { n: idx + 1 })
                                  );
                                }}
                                className="w-full flex items-center gap-2 px-2 py-1.5 rounded-md text-xs text-white hover:bg-brand-input hover:text-brand-accent transition-colors text-left cursor-pointer"
                              >
                                <FolderOpen className="w-3.5 h-3.5 text-brand-accent shrink-0" />
                                <span>{t("images.workspace.fromGallery")}</span>
                              </button>
                            </div>
                          )}
                        </div>
                      );
                    })}
                  </div>
                </div>

                {/* Floating Hover Preview for Ref2VA photos */}
                {ref2vaHoverPreview && !activeSlotMenu && (
                  <div
                    style={{
                      top: `${ref2vaHoverPreview.top}px`,
                      left: `${ref2vaHoverPreview.left}px`,
                    }}
                    className="fixed z-50 pointer-events-none p-2 bg-brand-card border border-brand-accent/70 rounded-xl shadow-2xl animate-in fade-in zoom-in-95 duration-150"
                  >
                    <img
                      src={ref2vaHoverPreview.src}
                      alt={t("images.workspace.refPreviewAlt")}
                      className="max-w-[280px] max-h-[280px] rounded-lg object-contain bg-brand-bg block"
                    />
                  </div>
                )}

                {/* Secondary Zone: All 3 Video Slots (<Video 1..3>) + All 3 Audio Slots (<Audio 1..3>) */}
                <div className="grid grid-cols-1 xl:grid-cols-2 gap-3 pt-2 border-t border-brand-border/60">
                  {/* 3 Video Slots */}
                  <div className="space-y-1.5">
                    <div className="flex items-center justify-between text-[10px] font-semibold uppercase tracking-wider text-brand-muted">
                      <span className="flex items-center gap-1">
                        <Film className="w-3 h-3 text-brand-accent" />
                        <span>{t("images.workspace.videoRefsLabel")}</span>
                      </span>
                      <span className="font-mono">{videoRefVideos.length}/3</span>
                    </div>
                    <div className="grid grid-cols-3 gap-1.5">
                      {Array.from({ length: 3 }).map((_, idx) => {
                        const vidPath = videoRefVideos[idx];
                        const slotKey = `ref2vid_video_${idx}`;
                        const isMenuOpen = activeSlotMenu === slotKey;
                        const limitReached = !vidPath && totalVideoRefsCount >= 12;

                        if (vidPath) {
                          const includeAudio = Boolean(videoRefVideoAudioFlags[idx]);
                          const pairedAudioIndex =
                            1 +
                            videoRefVideos
                              .slice(0, idx)
                              .reduce((acc, _, i) => acc + (videoRefVideoAudioFlags[i] ? 1 : 0), 0);
                          const filename = vidPath.split(/[/\\]/).pop() || vidPath;

                          return (
                            <div
                              key={slotKey}
                              className="rounded-lg bg-brand-input border border-brand-border overflow-hidden flex flex-col"
                            >
                              <div className="relative h-16 bg-brand-bg">
                                <video
                                  src={convertFileSrc(vidPath)}
                                  preload="metadata"
                                  muted
                                  className="w-full h-full object-contain"
                                />
                                <span className="absolute top-1 left-1 px-1 py-0.5 bg-black/80 text-brand-accent font-mono text-[9px] font-bold rounded leading-none">
                                  &lt;Video {idx + 1}&gt;
                                </span>
                                <button
                                  type="button"
                                  onClick={() => handleRemoveVideoRefAt(idx)}
                                  className="absolute top-1 right-1 p-0.5 bg-black/80 hover:bg-rose-900 text-white rounded transition-colors cursor-pointer"
                                  title={t("images.workspace.removeVideoRefTitle")}
                                  aria-label={`Delete Video ${idx + 1}`}
                                >
                                  <X className="w-3 h-3" />
                                </button>
                              </div>
                              <div className="p-1 space-y-1">
                                <div className="text-[9px] text-brand-muted font-mono truncate" title={vidPath}>
                                  {filename}
                                </div>
                                <button
                                  type="button"
                                  onClick={() => handleToggleVideoRefAudio(idx)}
                                  className={`w-full flex items-center justify-center gap-1 py-0.5 px-1 rounded text-[9px] font-bold border transition-colors cursor-pointer ${
                                    includeAudio
                                      ? "bg-brand-accent/15 border-brand-accent/60 text-brand-accent"
                                      : "bg-brand-card border-brand-border text-brand-muted hover:text-white"
                                  }`}
                                  title={t("images.workspace.useVideoAudioTip")}
                                >
                                  {includeAudio ? (
                                    <>
                                      <Volume2 className="w-2.5 h-2.5 shrink-0" />
                                      <span className="truncate">{t("images.workspace.soundToAudio", { n: pairedAudioIndex })}</span>
                                    </>
                                  ) : (
                                    <>
                                      <VolumeX className="w-2.5 h-2.5 shrink-0" />
                                      <span className="truncate">{t("images.workspace.noSound")}</span>
                                    </>
                                  )}
                                </button>
                              </div>
                            </div>
                          );
                        }

                        return (
                          <div key={slotKey} className="relative" data-slot-menu={slotKey}>
                            <button
                              type="button"
                              disabled={limitReached}
                              onClick={() => setActiveSlotMenu(isMenuOpen ? null : slotKey)}
                              className={`w-full h-20 rounded-lg border border-dashed flex flex-col items-center justify-center p-1.5 text-center transition-colors group ${
                                limitReached
                                  ? "opacity-40 cursor-not-allowed border-brand-border/50 bg-brand-black/20"
                                  : "border-brand-border hover:border-brand-accent bg-brand-input/20 cursor-pointer"
                              }`}
                              title={
                                limitReached
                                  ? t("images.workspace.limit12Reached")
                                  : t("images.workspace.addVideoTitle", { n: idx + 1 })
                              }
                            >
                              <Film className="w-3.5 h-3.5 text-brand-muted group-hover:text-brand-accent mb-0.5 transition-colors" />
                              <span className="text-[10px] font-mono font-semibold text-brand-muted group-hover:text-white leading-tight">
                                {t("images.workspace.videoNum", { n: idx + 1 })}
                              </span>
                            </button>
                            {isMenuOpen && !limitReached && (
                              <div className="absolute left-0 top-full mt-1 w-40 bg-brand-card border border-brand-border rounded-lg shadow-2xl p-1 z-40 space-y-0.5">
                                <button
                                  type="button"
                                  onClick={() => {
                                    setActiveSlotMenu(null);
                                    void handleVideoPickClick();
                                  }}
                                  className="w-full flex items-center gap-2 px-2 py-1.5 rounded-md text-xs text-white hover:bg-brand-input hover:text-brand-accent transition-colors text-left cursor-pointer"
                                >
                                  <Upload className="w-3.5 h-3.5 text-brand-accent shrink-0" />
                                  <span>{t("images.workspace.fromDiskEllipsis")}</span>
                                </button>
                                <button
                                  type="button"
                                  onClick={() => {
                                    setActiveSlotMenu(null);
                                    handleOpenPicker(
                                      "video_ref_videos",
                                      t("images.workspace.pickVideoGallery", { n: idx + 1 })
                                    );
                                  }}
                                  className="w-full flex items-center gap-2 px-2 py-1.5 rounded-md text-xs text-white hover:bg-brand-input hover:text-brand-accent transition-colors text-left cursor-pointer"
                                >
                                  <FolderOpen className="w-3.5 h-3.5 text-brand-accent shrink-0" />
                                  <span>{t("images.workspace.fromGallery")}</span>
                                </button>
                              </div>
                            )}
                          </div>
                        );
                      })}
                    </div>
                  </div>

                  {/* 3 Audio Slots */}
                  <div className="space-y-1.5">
                    <div className="flex items-center justify-between text-[10px] font-semibold uppercase tracking-wider text-brand-muted">
                      <span className="flex items-center gap-1">
                        <Music className="w-3 h-3 text-brand-accent" />
                        <span>{t("images.workspace.audioRefsLabel")}</span>
                      </span>
                      <span className="font-mono">{videoRefAudios.length}/3</span>
                    </div>
                    <div className="grid grid-cols-3 gap-1.5">
                      {Array.from({ length: 3 }).map((_, idx) => {
                        const audPath = videoRefAudios[idx];
                        const slotKey = `ref2vid_audio_${idx}`;
                        const isMenuOpen = activeSlotMenu === slotKey;
                        const limitReached = !audPath && totalVideoRefsCount >= 12;

                        if (audPath) {
                          const audioTokenIndex = totalVideoAudioCount + idx + 1;
                          const isPlaying = playingAudioIdx === idx;
                          const filename = audPath.split(/[/\\]/).pop() || audPath;

                          return (
                            <div
                              key={slotKey}
                              className="h-20 rounded-lg bg-brand-input border border-brand-accent/40 p-1.5 flex flex-col justify-between relative"
                            >
                              <div className="flex items-center justify-between gap-1">
                                <span className="px-1 py-0.5 rounded bg-brand-black text-brand-accent font-mono text-[9px] font-bold">
                                  &lt;Audio {audioTokenIndex}&gt;
                                </span>
                                <button
                                  type="button"
                                  onClick={() => handleRemoveAudioRefAt(idx)}
                                  className="p-0.5 text-brand-muted hover:text-rose-400 transition-colors cursor-pointer"
                                  title={t("images.workspace.removeAudioRefTitle")}
                                  aria-label={`Delete Audio ${audioTokenIndex}`}
                                >
                                  <X className="w-3 h-3" />
                                </button>
                              </div>
                              <div className="flex items-center gap-1.5 min-w-0">
                                <button
                                  type="button"
                                  onClick={() => handleToggleAudioPreview(idx, audPath)}
                                  className="w-6 h-6 rounded-md bg-brand-accent/20 hover:bg-brand-accent text-brand-accent hover:text-black flex items-center justify-center transition-colors shrink-0 cursor-pointer"
                                  title={isPlaying ? t("images.workspace.pause") : t("images.workspace.listen")}
                                >
                                  {isPlaying ? (
                                    <Pause className="w-3 h-3 fill-current" />
                                  ) : (
                                    <Play className="w-3 h-3 fill-current" />
                                  )}
                                </button>
                                <span className="text-[10px] text-white truncate" title={audPath}>
                                  {filename}
                                </span>
                              </div>
                            </div>
                          );
                        }

                        return (
                          <div key={slotKey} className="relative" data-slot-menu={slotKey}>
                            <button
                              type="button"
                              disabled={limitReached}
                              onClick={() => setActiveSlotMenu(isMenuOpen ? null : slotKey)}
                              className={`w-full h-20 rounded-lg border border-dashed flex flex-col items-center justify-center p-1.5 text-center transition-colors group ${
                                limitReached
                                  ? "opacity-40 cursor-not-allowed border-brand-border/50 bg-brand-black/20"
                                  : "border-brand-border hover:border-brand-accent bg-brand-input/20 cursor-pointer"
                              }`}
                              title={
                                limitReached
                                  ? t("images.workspace.limit12Reached")
                                  : t("images.workspace.addAudioTitle", { n: totalVideoAudioCount + idx + 1 })
                              }
                            >
                              <Music className="w-3.5 h-3.5 text-brand-muted group-hover:text-brand-accent mb-0.5 transition-colors" />
                              <span className="text-[10px] font-mono font-semibold text-brand-muted group-hover:text-white leading-tight">
                                {t("images.workspace.audioNum", { n: idx + 1 })}
                              </span>
                            </button>
                            {isMenuOpen && !limitReached && (
                              <div className="absolute left-0 top-full mt-1 w-40 bg-brand-card border border-brand-border rounded-lg shadow-2xl p-1 z-40 space-y-0.5">
                                <button
                                  type="button"
                                  onClick={() => {
                                    setActiveSlotMenu(null);
                                    void handleAudioPickClick();
                                  }}
                                  className="w-full flex items-center gap-2 px-2 py-1.5 rounded-md text-xs text-white hover:bg-brand-input hover:text-brand-accent transition-colors text-left cursor-pointer"
                                >
                                  <Upload className="w-3.5 h-3.5 text-brand-accent shrink-0" />
                                  <span>{t("images.workspace.fromDiskEllipsis")}</span>
                                </button>
                                <button
                                  type="button"
                                  onClick={() => {
                                    setActiveSlotMenu(null);
                                    handleOpenPicker(
                                      "video_ref_audios",
                                      t("images.workspace.pickAudioGallery", { n: idx + 1 })
                                    );
                                  }}
                                  className="w-full flex items-center gap-2 px-2 py-1.5 rounded-md text-xs text-white hover:bg-brand-input hover:text-brand-accent transition-colors text-left cursor-pointer"
                                >
                                  <FolderOpen className="w-3.5 h-3.5 text-brand-accent shrink-0" />
                                  <span>{t("images.workspace.fromGallery")}</span>
                                </button>
                              </div>
                            )}
                          </div>
                        );
                      })}
                    </div>
                  </div>
                </div>

                {/* Contextual CodecOPSD Acceleration Bar (appears whenever >= 1 video reference is attached) */}
                {videoRefVideos.length > 0 && (
                  <div className="pt-2.5 border-t border-brand-border/60 flex flex-wrap items-center justify-between gap-2.5">
                    <div className="flex items-center gap-2 min-w-0">
                      <Zap className="w-3.5 h-3.5 text-brand-accent shrink-0" />
                      <div className="flex flex-wrap items-center gap-x-2 gap-y-0.5 min-w-0">
                        <span className="text-[11px] font-bold text-white whitespace-nowrap">
                          {t("images.workspace.codecHeading")}
                        </span>
                        <span className="text-[11px] text-brand-muted truncate">
                          {isCodecOpsdInstalled
                            ? codecOpsdMode === "extra"
                              ? t("images.workspace.codecExtraStatus")
                              : codecOpsdMode === "standard"
                              ? t("images.workspace.codecStdStatus")
                              : t("images.workspace.codecOffStatus")
                            : t("images.workspace.codecDesc")}
                        </span>
                      </div>
                    </div>

                    {isCodecOpsdInstalled ? (
                      <div
                        className="inline-flex rounded-md bg-brand-black p-0.5 border border-brand-border shrink-0"
                        title={t("images.workspace.codecTip")}
                      >
                        {(
                          [
                            {
                              id: "off" as const,
                              label: t("images.workspace.codecOffLabel"),
                              tip: t("images.workspace.codecOffTip"),
                            },
                            {
                              id: "standard" as const,
                              label: t("images.workspace.codecStdLabel"),
                              tip: t("images.workspace.codecStdTip"),
                            },
                            {
                              id: "extra" as const,
                              label: t("images.workspace.codecExtraLabel"),
                              tip: t("images.workspace.codecExtraTip"),
                            },
                          ] as const
                        ).map((opt) => {
                          const active = codecOpsdMode === opt.id;
                          return (
                            <button
                              key={opt.id}
                              type="button"
                              title={opt.tip}
                              onClick={() => onCodecOpsdModeChange?.(opt.id)}
                              className={`px-2 py-0.5 rounded text-[11px] font-semibold transition-colors cursor-pointer ${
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
                    ) : isInstallingCodecOpsd ? (
                      <div className="flex items-center gap-2 shrink-0 min-w-[200px]">
                        <Loader2 className="w-3.5 h-3.5 text-brand-accent animate-spin shrink-0" />
                        <div className="flex-1 min-w-[120px]">
                          <div className="flex items-center justify-between text-[10px] text-brand-muted mb-0.5 gap-2">
                            <span className="truncate max-w-[150px]">
                              {codecOpsdInstallProgress?.message || t("images.workspace.installing")}
                            </span>
                            <span className="font-mono text-brand-accent font-semibold">
                              {codecOpsdInstallProgress?.percent ?? 0}%
                            </span>
                          </div>
                          <div className="h-1 rounded-full bg-brand-black overflow-hidden border border-brand-border/60">
                            <div
                              className="h-full bg-brand-accent transition-all duration-300"
                              style={{
                                width: `${Math.max(4, codecOpsdInstallProgress?.percent ?? 0)}%`,
                              }}
                            />
                          </div>
                        </div>
                      </div>
                    ) : (
                      <button
                        type="button"
                        onClick={() => void onInstallCodecOpsd?.()}
                        className="flex items-center gap-1.5 px-2.5 py-1 rounded-md bg-brand-accent hover:bg-brand-accent-hover text-black text-[11px] font-bold transition-colors cursor-pointer shrink-0"
                        title={t("images.workspace.codecInstallTip")}
                      >
                        <Download className="w-3 h-3" />
                        <span>{t("images.workspace.codecInstallBtn")}</span>
                      </button>
                    )}
                  </div>
                )}
              </div>
            );
          })()}

          {/* Right Main Preview Canvas Area (hidden in Edit/CharSheet idle/overlay and I2V/FL2VA idle/generating overlay) */}
          {!(
            (section === "images" &&
              ((imageTab === "edit" && promptState.isGenerating) ||
                (!promptState.isGenerating &&
                  ((!currentResult && (imageTab === "edit" || imageTab === "charsheet")) ||
                    imageTab === "presets" ||
                    (imageTab === "edit" && Boolean(currentResult) && editViewMode === "editor"))))) ||
            (section === "videos" &&
              (videoTab === "img2vid" || videoTab === "flf2vid") &&
              (!currentResult || promptState.isGenerating))
          ) && (
          <div
            className={`flex-1 rounded-2xl border border-brand-border bg-brand-card/40 flex flex-col relative overflow-hidden ${
              section === "images" && imageTab === "edit" ? "min-h-0 h-full" : "min-h-[360px]"
            }`}
          >
            {section === "images" &&
              imageTab === "txt2img" &&
              (promptState.imageBaseModel || "base") === "ideogram46" &&
              promptState.ideogramTextBoxesEnabled &&
              !isIdeogramTextLayoutVisible &&
              !promptState.isGenerating && (
                <div className="px-3 py-1.5 border-b border-brand-border bg-brand-accent/10 flex items-center justify-between gap-2 shrink-0">
                  <span className="text-[11px] font-semibold text-white">
                    {t("images.workspace.textLayoutActive")}{" "}
                    <span className="text-brand-accent font-bold">
                      {(() => {
                        const n = promptState.ideogramTextBoxes?.length ?? 0;
                        return n === 1 ? t("images.workspace.blockOne") : n >= 2 && n <= 4 ? t("images.workspace.blockFew", { n }) : t("images.workspace.blockMany", { n });
                      })()}
                    </span>
                  </span>
                  <div className="flex items-center gap-1.5">
                    <button
                      type="button"
                      onClick={() => setIsIdeogramTextLayoutVisible(true)}
                      className="px-2 py-0.5 rounded bg-brand-accent/20 hover:bg-brand-accent/30 border border-brand-accent/50 text-brand-accent text-[10px] font-bold transition-colors cursor-pointer"
                    >
                      {t("images.workspace.edit")}
                    </button>
                    <button
                      type="button"
                      onClick={() =>
                        onPromptStateChange((prev) => ({
                          ...prev,
                          ideogramTextBoxesEnabled: false,
                        }))
                      }
                      className="px-2 py-0.5 rounded bg-brand-input hover:bg-brand-border border border-brand-border text-brand-muted hover:text-white text-[10px] font-semibold transition-colors cursor-pointer"
                    >
                      {t("images.workspace.off")}
                    </button>
                  </div>
                </div>
              )}
            {promptState.isGenerating ? (
              <div className="flex-1 flex items-center justify-center p-6">
                <GenerationProgressBar
                  progress={generationProgress}
                  hiresFix={!promptState.draftMode && promptState.hiresFix}
                  isVideo={section === "videos"}
                  imageBaseModel={
                    imageTab === "charsheet"
                      ? promptState.imageBaseModel === "qwen_21"
                        ? "qwen_21"
                        : promptState.imageBaseModel === "ideogram46"
                        ? "ideogram46"
                        : "base"
                      : promptState.imageBaseModel || "base"
                  }
                  imageTab={imageTab}
                  csLayout={imageTab === "charsheet" ? csLayout : undefined}
                  draftMode={Boolean(promptState.draftMode)}
                  expectedSteps={promptState.steps}
                  videoUpscaleLabel={
                    section === "videos" &&
                    promptState.videoEnableUpscaler &&
                    !promptState.draftMode
                      ? promptState.videoUpscaleMode === "quality"
                        ? "FullHD (SeedVR2)"
                        : promptState.videoUpscaleMode === "rtx_vsr" && supportsRtxVsr
                        ? "FullHD (RTX VSR)"
                        : "FullHD (Fast)"
                      : undefined
                  }
                  startedAtMs={generationStartedAtMs}
                  etaKey={generationEtaKey}
                  onCancel={onCancelGeneration}
                />
              </div>
            ) : section === "images" &&
              imageTab === "txt2img" &&
              (promptState.imageBaseModel || "base") === "ideogram46" &&
              promptState.ideogramTextBoxesEnabled &&
              isIdeogramTextLayoutVisible ? (
              <IdeogramTextLayoutEditor
                aspectRatio={promptState.aspectRatio}
                boxes={promptState.ideogramTextBoxes || []}
                onChange={(next) =>
                  onPromptStateChange((prev) => ({
                    ...prev,
                    ideogramTextBoxes: next,
                  }))
                }
                backgroundImageSrc={
                  currentResult
                    ? currentResult.filePath
                      ? convertFileSrc(currentResult.filePath)
                      : currentResult.url
                    : null
                }
                onClose={() => setIsIdeogramTextLayoutVisible(false)}
              />
            ) : currentResult &&
              section === "images" &&
              imageTab === "edit" &&
              editViewMode === "blend" &&
              editBaseImage ? (
              <EditLayerBlendCanvas
                ref={editBlendCanvasRef}
                beforeSrc={editBaseImage}
                afterSrc={currentResult.filePath || currentResult.url}
                outpaintPad={
                  editExpandMode
                    ? editOutpaintPad
                    : (promptState.imageBaseModel || "base") === "ideogram46" &&
                      promptState.ideogramOutpaintEnabled &&
                      promptState.ideogramOutpaint
                    ? {
                        left: promptState.ideogramOutpaint.pad_left,
                        right: promptState.ideogramOutpaint.pad_right,
                        top: promptState.ideogramOutpaint.pad_top,
                        bottom: promptState.ideogramOutpaint.pad_bottom,
                      }
                    : null
                }
                sourceDims={editSourceDims}
                workspacePath={workspacePath}
                onApplyBlendedImage={(savedPath) => onAcceptEditResult?.(savedPath)}
                onDirtyChange={handleEditBlendDirtyChange}
                onError={reportAttachmentError}
              />
            ) : currentResult &&
              section === "images" &&
              imageTab === "edit" &&
              editViewMode === "compare" &&
              editBaseImage ? (
              <BeforeAfterSlider
                beforeSrc={editBaseImage}
                afterSrc={currentResult.filePath || currentResult.url}
                beforeLabel={t("images.workspace.editViewCompare").split(" / ")[0] || "Before"}
                afterLabel={t("images.workspace.editViewCompare").split(" / ")[1] || "After"}
                outpaintPad={
                  editExpandMode
                    ? editOutpaintPad
                    : (promptState.imageBaseModel || "base") === "ideogram46" &&
                      promptState.ideogramOutpaintEnabled &&
                      promptState.ideogramOutpaint
                    ? {
                        left: promptState.ideogramOutpaint.pad_left,
                        right: promptState.ideogramOutpaint.pad_right,
                        top: promptState.ideogramOutpaint.pad_top,
                        bottom: promptState.ideogramOutpaint.pad_bottom,
                      }
                    : null
                }
                sourceDims={editSourceDims}
              />
            ) : currentResult ? (
              <GenerationResultPreview
                currentFrame={currentResult}
                sessionFrames={sessionFrames}
                activeEngineLabel={
                  imageTab === "charsheet"
                    ? promptState.imageBaseModel === "qwen_21"
                      ? "Qwen Image 2.1"
                      : promptState.imageBaseModel === "ideogram46"
                      ? "Ideogram 4.6"
                      : "FLUX Klein 9B"
                    : promptState.imageBaseModel === "moss_mix"
                    ? "MOSS PM"
                    : promptState.imageBaseModel === "qwen_21"
                    ? "Qwen Image 2.1"
                    : promptState.imageBaseModel === "ideogram46"
                    ? "Ideogram 4.6"
                    : "FLUX Klein 9B"
                }
                workspacePath={workspacePath}
                onSelectFrame={onSelectSessionFrame}
                onOpenInExplorer={onOpenInExplorer}
                onToggleFavorite={onToggleFavorite}
                onSendToEdit={onSendToEdit}
                onSendToVideoI2V={onSendToVideoI2V}
                onSendToVideoRef2VA={onSendToVideoRef2VA}
                onSendPanelsToVideoRef2VA={onSendPanelsToVideoRef2VA}
                onRetryWithNewSeed={onRetryWithNewSeed}
                onExtractLastFrameAndContinueI2V={onExtractLastFrameAndContinueI2V}
                onClearCanvas={onClearResult || onClearEditResult}
                onUpscaleFrame={onUpscaleFrame}
                onRefineDetailsFrame={onRefineDetailsFrame}
                onSendToRestoreFrame={onSendToRestoreFrame}
                onUpscaleVideoFrame={onUpscaleVideoFrame}
                onSendToRemaster2k={onSendToRemaster2k}
                onSendToCharSwap={onSendToCharSwap}
                onSaveAsCharacter={onSaveAsCharacter}
                isSeedvr2Installed={isSeedvr2Installed}
                isRtxVsrInstalled={isRtxVsrInstalled}
                supportsRtxVsr={supportsRtxVsr}
                compact={section === "images" && imageTab === "edit" && editViewMode === "side_by_side"}
                hideSendToEdit={section === "images" && imageTab === "edit"}
                isGenerationBusy={isGenerationBusy}
              />
            ) : (
              <div className="flex-1 flex flex-col items-center justify-center p-6 text-center">
                <div className="max-w-lg space-y-3 flex flex-col items-center">
                  <div className="w-16 h-16 rounded-2xl bg-brand-input border border-brand-border flex items-center justify-center text-brand-muted mb-1 shadow-inner">
                    {section === "images" ? (
                      <ImageIcon className="w-8 h-8 text-brand-muted" />
                    ) : (
                      <VideoIcon className="w-8 h-8 text-brand-muted" />
                    )}
                  </div>
                  <h3 className="text-lg font-extrabold text-white">
                    {section === "images" ? t("images.workspace.emptyCanvasImageTitle") : t("images.workspace.emptyCanvasVideoTitle")}
                  </h3>
                  <p className="text-xs text-brand-muted leading-relaxed">
                    {t("images.workspace.emptyCanvasSub")}
                  </p>

                  <div className="pt-2 flex flex-wrap items-center justify-center gap-2">
                    {sceneSamples.map((sample) => (
                      <button
                        key={sample.label}
                        type="button"
                        onClick={() =>
                          onPromptStateChange((prev) => ({
                            ...prev,
                            userPrompt: sample.prompt,
                          }))
                        }
                        className="px-3 py-1.5 bg-brand-input hover:bg-brand-border text-white hover:text-brand-accent text-xs font-medium rounded-lg border border-brand-border hover:border-brand-accent/60 transition-all flex items-center space-x-1.5"
                      >
                        <Sparkles className="w-3.5 h-3.5 text-brand-accent shrink-0" />
                        <span>{sample.label}</span>
                      </button>
                    ))}
                  </div>
                </div>
              </div>
            )}
          </div>
          )}
          </div>
        </div>
      </div>
      )}

      {/* In-situ Asset Picker Modal */}
      <AssetPickerModal
        isOpen={isPickerOpen}
        onClose={() => setIsPickerOpen(false)}
        onSelectAsset={handleSelectPickedAsset}
        workspacePath={workspacePath || "G:\\XAXiX_Workspace"}
        title={pickerTitle}
        initialCategory={
          pickerSlot === "video_audio_ref" || pickerSlot === "video_ref_audios"
            ? "audio"
            : pickerSlot === "video_ref_videos"
            ? "video"
            : pickerSlot === "char" || pickerSlot === "outfit"
            ? "character_sheet"
            : pickerSlot === "video_first_frame" ||
              pickerSlot === "video_last_frame" ||
              pickerSlot === "video_ref_images" ||
              pickerSlot === "video_ref_replace"
            ? "image"
            : "all"
        }
      />

      {/* Video-to-Prompt Modal (ffmpeg cuts + VLM + optional Whisper) */}
      <VideoToPromptModal
        open={isVideoToPromptOpen}
        workspacePath={workspacePath || "G:\\XAXiX_Workspace"}
        isWhisperInstalled={isWhisperInstalled}
        onWhisperInstalledChange={onWhisperInstalledChange}
        onApplyPrompt={(promptText) => {
          onPromptStateChange((prev) => ({
            ...prev,
            userPrompt: promptText,
          }));
          onAddLog?.(
            t("images.workspace.logV2pInserted"),
            "info"
          );
        }}
        onNotify={(msg, level) => onAddLog?.(msg, level === "error" ? "error" : "info")}
        onClose={() => setIsVideoToPromptOpen(false)}
      />

      {/* Illustrated Studio Guide Modal */}
      <StudioGuideModal
        guideId={activeGuideId}
        onClose={() => setActiveGuideId(null)}
      />

      {/* Civitai Prompt Explorer Modal */}
      <CivitaiPromptExplorerModal
        isOpen={isCivitaiExplorerOpen}
        onClose={() => setIsCivitaiExplorerOpen(false)}
        mode={section === "videos" ? "txt2vid" : "txt2img"}
        workspacePath={workspacePath || "G:\\XAXiX_Workspace"}
        currentImageBaseModel={(promptState.imageBaseModel ?? "qwen_21") as ImageBaseModel}
        qwenQualityMode={
          promptState.imageBaseModel === "qwen_21" && (promptState.steps ?? 0) >= 16
            ? "quality"
            : "turbo"
        }
        gpuVramGb={gpuVramGb}
        registryLoras={registryLoras ?? []}
        hasCivitaiApiKey={hasCivitaiApiKey}
        isGenerationBusy={Boolean(promptState.isGenerating || isParsingBusy)}
        installedImageEngines={{
          qwen_21: Boolean(isQwen21Installed),
          base: true,
          moss_mix: Boolean(isMossInstalled),
          ideogram46: Boolean(isIdeogram46Installed),
        }}
        onApply={handleApplyCivitaiPayload}
        onRefreshLorasRegistry={onRefreshLorasRegistry}
        onOpenSettings={onOpenSettings}
      />
    </div>
  );
};
