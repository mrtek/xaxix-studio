import React, { useEffect, useMemo, useRef, useState } from "react";
import {
  AlertCircle,
  ArrowRight,
  Check,
  CheckCircle2,
  ChevronDown,
  ChevronUp,
  Cpu,
  Download,
  FileText,
  FolderOpen,
  HardDrive,
  Key,
  Layers,
  Package,
  RefreshCw,
  Sparkles,
  XCircle,
} from "lucide-react";
import { DiskInfo, DriveType, SystemSpecs } from "../types/hardware";
import {
  InstallProgressPayload,
  InstallStage,
  StepperStepId,
} from "../types/installer";
import {
  getComponentsStatus,
  isTauri,
  pickWorkspaceFolder,
  saveCivitaiKey,
} from "../utils/tauri";
import { DiagnosticModal } from "./modals/DiagnosticModal";
import { useI18n } from "../i18n";

interface WizardScreenProps {
  specs: SystemSpecs | null;
  workspacePath: string;
  onWorkspacePathChange: (path: string) => void;
  onProceedToStudio: () => void;
  onRefreshSpecs: () => void;
  isLoadingSpecs: boolean;
  defaultSelectMoss?: boolean;
  defaultSelectQwen21?: boolean;
  defaultSelectIdeogram46?: boolean;
  defaultSelectSeedvr2?: boolean;
  defaultSelectRtxVsr?: boolean;
}

const DRIVE_RANK: Record<DriveType, number> = {
  "NVMe SSD": 0,
  "SATA SSD": 1,
  HDD: 2,
  Unknown: 3,
};

function getDriveFriendlyLabel(
  type: DriveType,
  t: ReturnType<typeof useI18n>["t"]
): string {
  switch (type) {
    case "NVMe SSD":
      return t("wizard.driveNvme");
    case "SATA SSD":
      return t("wizard.driveSata");
    case "HDD":
      return t("wizard.driveHdd");
    default:
      return t("wizard.driveDefault");
  }
}

function normalizeDrivePrefix(mountPoint: string): string {
  const trimmed = mountPoint.trim().replace(/[\\/]+$/, "");
  return trimmed.toUpperCase();
}

function getDrivePrefixFromPath(path: string): string {
  const m = path.trim().match(/^([a-zA-Z]:)/);
  return m ? m[1].toUpperCase() : "";
}

function buildWorkspacePathForDisk(mountPoint: string, currentPath: string): string {
  const drive = mountPoint.trim().replace(/[\\/]+$/, "");
  const parts = currentPath
    .trim()
    .split(/[\\/]+/)
    .filter(Boolean);
  const folderName =
    parts.length >= 2 ? parts[parts.length - 1] : "XAXiX_Workspace";
  return `${drive}\\${folderName}`;
}

export const WizardScreen: React.FC<WizardScreenProps> = ({
  specs,
  workspacePath,
  onWorkspacePathChange,
  onProceedToStudio,
  onRefreshSpecs,
  isLoadingSpecs,
  defaultSelectMoss = false,
  defaultSelectQwen21 = false,
  defaultSelectIdeogram46 = false,
  defaultSelectSeedvr2 = false,
  defaultSelectRtxVsr = false,
}) => {
  const { lang, setLang, t } = useI18n();
  const supportsRtxVsr = Boolean(specs?.gpu?.is_nvidia && specs?.gpu?.is_rtx_20_plus);
  const supportsSageAttention = Boolean(specs?.gpu?.supports_sage_attention);
  const [installPhoto, setInstallPhoto] = useState(false);
  const [installVideo, setInstallVideo] = useState(true);
  const [installMoss, setInstallMoss] = useState(defaultSelectMoss);
  const [installQwen21, setInstallQwen21] = useState(true);
  const [installIdeogram46, setInstallIdeogram46] = useState(defaultSelectIdeogram46);
  const [installSeedvr2, setInstallSeedvr2] = useState(defaultSelectSeedvr2);
  const [installAdonis, setInstallAdonis] = useState(false);
  const [installRtxVsr, setInstallRtxVsr] = useState(defaultSelectRtxVsr);
  const [installSageAttention, setInstallSageAttention] = useState(true);
  const [installCodecOpsd, setInstallCodecOpsd] = useState(false);
  const [installRegenerate2k, setInstallRegenerate2k] = useState(false);
  const [installVideoVaeInt8, setInstallVideoVaeInt8] = useState(false);
  const [installCharacterSwap, setInstallCharacterSwap] = useState(false);
  const [installWhisperSpeech, setInstallWhisperSpeech] = useState(false);
  const [installHumanParser, setInstallHumanParser] = useState(true);
  const [installSam3Onnx, setInstallSam3Onnx] = useState(true);
  const [installMiganOnnx, setInstallMiganOnnx] = useState(true);
  const [installPiH3, setInstallPiH3] = useState(false);
  const [installVideo10Eros, setInstallVideo10Eros] = useState(false);

  const [isCoreInstalled, setIsCoreInstalled] = useState(false);
  const [isOnlyFfmpegMissing, setIsOnlyFfmpegMissing] = useState(false);
  const [isPhotoInstalled, setIsPhotoInstalled] = useState(false);
  const [isVideoInstalled, setIsVideoInstalled] = useState(false);
  const [isMossInstalled, setIsMossInstalled] = useState(false);
  const [isQwen21Installed, setIsQwen21Installed] = useState(false);
  const [isIdeogram46Installed, setIsIdeogram46Installed] = useState(false);
  const [isSeedvr2Installed, setIsSeedvr2Installed] = useState(false);
  const [isAdonisInstalled, setIsAdonisInstalled] = useState(false);
  const [isRtxVsrInstalled, setIsRtxVsrInstalled] = useState(false);
  const [isSageAttentionInstalled, setIsSageAttentionInstalled] = useState(false);
  const [isCodecOpsdInstalled, setIsCodecOpsdInstalled] = useState(false);
  const [isRegenerate2kInstalled, setIsRegenerate2kInstalled] = useState(false);
  const [isVideoVaeInt8Installed, setIsVideoVaeInt8Installed] = useState(false);
  const [isCharacterSwapInstalled, setIsCharacterSwapInstalled] = useState(false);
  const [isWhisperInstalled, setIsWhisperInstalled] = useState(false);
  const [isHumanParserInstalled, setIsHumanParserInstalled] = useState(false);
  const [isSam3OnnxInstalled, setIsSam3OnnxInstalled] = useState(false);
  const [isMiganOnnxInstalled, setIsMiganOnnxInstalled] = useState(false);
  const [isPiH3Installed, setIsPiH3Installed] = useState(false);
  const [isVideo10ErosInstalled, setIsVideo10ErosInstalled] = useState(false);
  const [hasCheckedComponents, setHasCheckedComponents] = useState(false);

  const [showAllDisks, setShowAllDisks] = useState(false);
  const [showTechDetails, setShowTechDetails] = useState(false);

  const syncedWorkspaceRef = useRef<string | null>(null);

  const [installStage, setInstallStage] = useState<InstallStage>("idle");
  const [progress, setProgress] = useState<InstallProgressPayload>({
    stage: "idle",
    current_file: "",
    item_index: 0,
    total_items: 0,
    downloaded_mb: 0,
    total_mb: 0,
    speed_mb_s: 0,
    total_progress: 0,
    message: "",
  });
  const [errorMessage, setErrorMessage] = useState<string | null>(null);
  const [isDiagnosticOpen, setIsDiagnosticOpen] = useState(false);
  const [civitaiKeyInput, setCivitaiKeyInput] = useState("");
  const [isSavingCivitaiKey, setIsSavingCivitaiKey] = useState(false);

  useEffect(() => {
    let active = true;
    setHasCheckedComponents(false);

    getComponentsStatus(workspacePath)
      .catch(() => null)
      .then((items) => {
        if (!active) return;

      if (items) {
        const coreBaseItems = items.filter(
          (i) => i.category === "core" && i.id !== "engine_sage_attention"
        );
        const ffmpegItem = items.find((i) => i.id === "tool_ffmpeg");
        const photoItems = items.filter(
          (i) =>
            i.category === "photo" &&
            i.id !== "photo_moss_unet" &&
            i.id !== "photo_moss_clip" &&
            i.id !== "lora_moss_edit" &&
            i.id !== "lora_moss_snapref" &&
            i.id !== "photo_qwen21_unet" &&
            i.id !== "photo_qwen21_clip" &&
            i.id !== "photo_qwen21_vae" &&
            i.id !== "photo_qwen21_turbo_lora" &&
            i.id !== "photo_ideogram46_unet" &&
            i.id !== "lora_ideogram46_outpaint" &&
            i.id !== "photo_seedvr2"
        );
        const videoItems = items.filter(
          (i) =>
            i.category === "video" &&
            i.id !== "video_rtx_vsr" &&
            i.id !== "video_codecopsd" &&
            i.id !== "video_regenerate_2k" &&
            i.id !== "video_vae_int8" &&
            i.id !== "video_character_swap" &&
            i.id !== "video_character_swap_lora" &&
            i.id !== "video_pih3_turbo" &&
            i.id !== "video_unet" &&
            i.id !== "video_singularity_v3" &&
            i.id !== "video_prism_dmad"
        );
        const video10ErosItem = items.find((i) => i.id === "video_unet");
        const mossUnetItem = items.find((i) => i.id === "photo_moss_unet");
        const mossClipItem = items.find((i) => i.id === "photo_moss_clip");
        const mossEditItem = items.find((i) => i.id === "lora_moss_edit");
        const mossSnaprefItem = items.find((i) => i.id === "lora_moss_snapref");
        const mossSnaprefNodeItem = items.find((i) => i.id === "node_snapref_moss");
        const qwenUnetItem = items.find((i) => i.id === "photo_qwen21_unet");
        const qwenClipItem = items.find((i) => i.id === "photo_qwen21_clip");
        const qwenVaeItem = items.find((i) => i.id === "photo_qwen21_vae");
        const ideogramItem = items.find((i) => i.id === "photo_ideogram46_unet");
        const qwenTurboItem = items.find((i) => i.id === "photo_qwen21_turbo_lora");
        const svItem = items.find((i) => i.id === "photo_seedvr2");
        const adonisItem = items.find((i) => i.id === "photo_adonis_upscaler");
        const rtxItem = items.find((i) => i.id === "video_rtx_vsr");
        const sageItem = items.find((i) => i.id === "engine_sage_attention");
        const codecOpsdItem = items.find((i) => i.id === "video_codecopsd");
        const regenerate2kItem = items.find((i) => i.id === "video_regenerate_2k");
        const videoVaeInt8Item = items.find((i) => i.id === "video_vae_int8");
        const characterSwapItem = items.find((i) => i.id === "video_character_swap");
        const whisperItem = items.find((i) => i.id === "whisper_speech");
        const humanParserItem = items.find((i) => i.id === "human_parser");
        const sam3OnnxItem = items.find((i) => i.id === "sam3_onnx");
        const miganOnnxItem = items.find((i) => i.id === "migan_onnx");
        const pih3Item = items.find((i) => i.id === "video_pih3_turbo");

        const coreBaseOk = coreBaseItems.length > 0 && coreBaseItems.every((i) => i.installed);
        const ffmpegOk = Boolean(ffmpegItem?.installed);
        const coreOk = coreBaseOk && ffmpegOk;
        const photoOk = coreBaseOk && photoItems.length > 0 && photoItems.every((i) => i.installed);
        const videoOk = coreBaseOk && videoItems.length > 0 && videoItems.every((i) => i.installed);
        const mossOk =
          coreBaseOk &&
          Boolean(mossUnetItem?.installed) &&
          Boolean(mossClipItem?.installed) &&
          Boolean(mossEditItem?.installed) &&
          Boolean(mossSnaprefItem?.installed) &&
          Boolean(mossSnaprefNodeItem?.installed);
        const qwen21Ok =
          coreBaseOk &&
          Boolean(qwenUnetItem?.installed) &&
          Boolean(qwenClipItem?.installed) &&
          Boolean(qwenVaeItem?.installed) &&
          Boolean(qwenTurboItem?.installed);
        const svOk = coreBaseOk && Boolean(svItem?.installed);
        const rtxOk = coreBaseOk && Boolean(rtxItem?.installed);
        const sageOk = coreBaseOk && Boolean(sageItem?.installed);
        const codecOpsdOk = coreBaseOk && Boolean(codecOpsdItem?.installed);
        const regenerate2kOk = coreBaseOk && Boolean(regenerate2kItem?.installed);
        const videoVaeInt8Ok = coreBaseOk && Boolean(videoVaeInt8Item?.installed);
        const characterSwapOk = coreBaseOk && Boolean(characterSwapItem?.installed);
        const whisperOk = coreBaseOk && Boolean(whisperItem?.installed);
        const humanParserOk = coreBaseOk && Boolean(humanParserItem?.installed);
        const pih3Ok = coreBaseOk && Boolean(pih3Item?.installed);
        const video10ErosOk = coreBaseOk && Boolean(video10ErosItem?.installed);

        setIsCoreInstalled(coreOk);
        setIsOnlyFfmpegMissing(coreBaseOk && !ffmpegOk);
        setIsPhotoInstalled(photoOk);
        setIsVideoInstalled(videoOk);
        setIsMossInstalled(mossOk);
        setIsQwen21Installed(qwen21Ok);
        setIsIdeogram46Installed(coreBaseOk && Boolean(ideogramItem?.installed));
        setIsSeedvr2Installed(svOk);
        setIsAdonisInstalled(Boolean(adonisItem?.installed));
        setIsRtxVsrInstalled(rtxOk);
        setIsSageAttentionInstalled(sageOk);
        setIsCodecOpsdInstalled(codecOpsdOk);
        setIsRegenerate2kInstalled(regenerate2kOk);
        setIsVideoVaeInt8Installed(videoVaeInt8Ok);
        setIsCharacterSwapInstalled(characterSwapOk);
        setIsWhisperInstalled(whisperOk);
        setIsHumanParserInstalled(humanParserOk);
        setIsSam3OnnxInstalled(coreBaseOk && Boolean(sam3OnnxItem?.installed));
        setIsMiganOnnxInstalled(coreBaseOk && Boolean(miganOnnxItem?.installed));
        setIsPiH3Installed(pih3Ok);
        setIsVideo10ErosInstalled(video10ErosOk);
        setHasCheckedComponents(true);

        if (syncedWorkspaceRef.current !== workspacePath) {
          syncedWorkspaceRef.current = workspacePath;
          if (coreBaseOk) {
            setInstallQwen21(!qwen21Ok);
            setInstallVideo(!videoOk);
            setInstallPhoto(false);
            setInstallMoss(defaultSelectMoss && !mossOk);
            setInstallIdeogram46(defaultSelectIdeogram46 && !(coreBaseOk && Boolean(ideogramItem?.installed)));
            setInstallSeedvr2(defaultSelectSeedvr2 && !svOk);
            setInstallRtxVsr(supportsRtxVsr && defaultSelectRtxVsr && !rtxOk);
            setInstallSageAttention(supportsSageAttention && !sageOk);
            setInstallCodecOpsd(false);
            setInstallRegenerate2k(false);
            setInstallVideoVaeInt8(false);
            setInstallCharacterSwap(false);
          } else {
            setInstallQwen21(true);
            setInstallVideo(true);
            setInstallPhoto(false);
            setInstallMoss(defaultSelectMoss);
            setInstallIdeogram46(defaultSelectIdeogram46);
            setInstallSeedvr2(defaultSelectSeedvr2);
            setInstallRtxVsr(supportsRtxVsr && (defaultSelectRtxVsr || true));
            setInstallSageAttention(supportsSageAttention);
            setInstallCodecOpsd(true);
            setInstallRegenerate2k(false);
            setInstallVideoVaeInt8(false);
            setInstallCharacterSwap(false);
          }
        } else {
          if (defaultSelectMoss && !mossOk) {
            setInstallMoss(true);
          }
          if (defaultSelectQwen21 && !qwen21Ok) {
            setInstallQwen21(true);
          }
          if (defaultSelectIdeogram46 && !(coreBaseOk && Boolean(ideogramItem?.installed))) {
            setInstallIdeogram46(true);
          }
          if (defaultSelectSeedvr2 && !svOk) {
            setInstallSeedvr2(true);
          }
          if (supportsRtxVsr && defaultSelectRtxVsr && !rtxOk) {
            setInstallRtxVsr(true);
          }
          if (supportsSageAttention && !sageOk) {
            setInstallSageAttention(true);
          }
        }
      } else {
        setHasCheckedComponents(true);
      }
    });

    return () => {
      active = false;
    };
  }, [
    workspacePath,
    specs?.gpu?.name,
    supportsRtxVsr,
    supportsSageAttention,
    defaultSelectMoss,
    defaultSelectQwen21,
    defaultSelectIdeogram46,
    defaultSelectSeedvr2,
    defaultSelectRtxVsr,
  ]);

  useEffect(() => {
    let disposed = false;
    let unlisten: (() => void) | null = null;

    if (isTauri()) {
      import("@tauri-apps/api/event").then(({ listen }) => {
        listen<InstallProgressPayload>("install-progress", (event) => {
          if (disposed) return;
          const payload = event.payload;
          setProgress(payload);
          setInstallStage(payload.stage as InstallStage);

          if (payload.stage === "error") {
            setErrorMessage(payload.message || t("wizard.errorFallback"));
          } else if (payload.stage === "cancelled") {
            setErrorMessage(t("wizard.errorCancelled"));
          } else {
            setErrorMessage(null);
            if (payload.stage === "ready") {
              getComponentsStatus(workspacePath)
                .then((items) => {
                  const coreBaseItems = items.filter(
                    (i) => i.category === "core" && i.id !== "engine_sage_attention"
                  );
                  const ffmpegItem = items.find((i) => i.id === "tool_ffmpeg");
                  const photoItems = items.filter(
                    (i) =>
                      i.category === "photo" &&
                      i.id !== "photo_moss_unet" &&
                      i.id !== "photo_moss_clip" &&
                      i.id !== "lora_moss_edit" &&
                      i.id !== "lora_moss_snapref" &&
                      i.id !== "photo_qwen21_unet" &&
                      i.id !== "photo_qwen21_clip" &&
                      i.id !== "photo_qwen21_vae" &&
                      i.id !== "photo_qwen21_turbo_lora" &&
                      i.id !== "photo_ideogram46_unet" &&
                      i.id !== "lora_ideogram46_outpaint" &&
                      i.id !== "photo_seedvr2"
                  );
                  const videoItems = items.filter(
                    (i) =>
                      i.category === "video" &&
                      i.id !== "video_rtx_vsr" &&
                      i.id !== "video_codecopsd" &&
                      i.id !== "video_regenerate_2k" &&
                      i.id !== "video_vae_int8" &&
                      i.id !== "video_character_swap" &&
                      i.id !== "video_character_swap_lora" &&
                      i.id !== "video_pih3_turbo" &&
                      i.id !== "video_unet" &&
                      i.id !== "video_singularity_v3" &&
                      i.id !== "video_prism_dmad"
                  );
                  const video10ErosItem = items.find((i) => i.id === "video_unet");
                  const mossUnetItem = items.find((i) => i.id === "photo_moss_unet");
                  const mossClipItem = items.find((i) => i.id === "photo_moss_clip");
                  const mossEditItem = items.find((i) => i.id === "lora_moss_edit");
                  const mossSnaprefItem = items.find((i) => i.id === "lora_moss_snapref");
                  const mossSnaprefNodeItem = items.find((i) => i.id === "node_snapref_moss");
                  const qwenUnetItem = items.find((i) => i.id === "photo_qwen21_unet");
                  const qwenClipItem = items.find((i) => i.id === "photo_qwen21_clip");
                  const qwenVaeItem = items.find((i) => i.id === "photo_qwen21_vae");
                  const ideogramItem = items.find((i) => i.id === "photo_ideogram46_unet");
                  const qwenTurboItem = items.find((i) => i.id === "photo_qwen21_turbo_lora");
                  const svItem = items.find((i) => i.id === "photo_seedvr2");
        const adonisItem = items.find((i) => i.id === "photo_adonis_upscaler");
                  const rtxItem = items.find((i) => i.id === "video_rtx_vsr");
                  const sageItem = items.find((i) => i.id === "engine_sage_attention");
                  const codecOpsdItem = items.find((i) => i.id === "video_codecopsd");
        const regenerate2kItem = items.find((i) => i.id === "video_regenerate_2k");
        const videoVaeInt8Item = items.find((i) => i.id === "video_vae_int8");
        const characterSwapItem = items.find((i) => i.id === "video_character_swap");
        const whisperItem = items.find((i) => i.id === "whisper_speech");
        const humanParserItem = items.find((i) => i.id === "human_parser");
        const sam3OnnxItem = items.find((i) => i.id === "sam3_onnx");
        const miganOnnxItem = items.find((i) => i.id === "migan_onnx");
        const pih3Item = items.find((i) => i.id === "video_pih3_turbo");
                  const coreBaseOk = coreBaseItems.length > 0 && coreBaseItems.every((i) => i.installed);
                  const ffmpegOk = Boolean(ffmpegItem?.installed);
                  const coreOk = coreBaseOk && ffmpegOk;
                  setIsCoreInstalled(coreOk);
                  setIsOnlyFfmpegMissing(coreBaseOk && !ffmpegOk);
                  setIsPhotoInstalled(coreBaseOk && photoItems.length > 0 && photoItems.every((i) => i.installed));
                  setIsVideoInstalled(coreBaseOk && videoItems.length > 0 && videoItems.every((i) => i.installed));
                  setIsIdeogram46Installed(coreBaseOk && Boolean(ideogramItem?.installed));
                  setIsMossInstalled(
                    coreBaseOk &&
                      Boolean(mossUnetItem?.installed) &&
                      Boolean(mossClipItem?.installed) &&
                      Boolean(mossEditItem?.installed) &&
                      Boolean(mossSnaprefItem?.installed) &&
                      Boolean(mossSnaprefNodeItem?.installed)
                  );
                  setIsQwen21Installed(
                    coreBaseOk &&
                      Boolean(qwenUnetItem?.installed) &&
                      Boolean(qwenClipItem?.installed) &&
                      Boolean(qwenVaeItem?.installed) &&
                      Boolean(qwenTurboItem?.installed)
                  );
                  setIsSeedvr2Installed(coreBaseOk && Boolean(svItem?.installed));
                  setIsAdonisInstalled(Boolean(adonisItem?.installed));
                  setIsRtxVsrInstalled(coreBaseOk && Boolean(rtxItem?.installed));
                  setIsSageAttentionInstalled(coreBaseOk && Boolean(sageItem?.installed));
                  setIsCodecOpsdInstalled(coreBaseOk && Boolean(codecOpsdItem?.installed));
                  setIsRegenerate2kInstalled(coreBaseOk && Boolean(regenerate2kItem?.installed));
                  setIsVideoVaeInt8Installed(coreBaseOk && Boolean(videoVaeInt8Item?.installed));
                  setIsCharacterSwapInstalled(coreBaseOk && Boolean(characterSwapItem?.installed));
                  setIsWhisperInstalled(coreBaseOk && Boolean(whisperItem?.installed));
                  setIsHumanParserInstalled(coreBaseOk && Boolean(humanParserItem?.installed));
                  setIsSam3OnnxInstalled(coreBaseOk && Boolean(sam3OnnxItem?.installed));
                  setIsMiganOnnxInstalled(coreBaseOk && Boolean(miganOnnxItem?.installed));
                  setIsPiH3Installed(coreBaseOk && Boolean(pih3Item?.installed));
                  setIsVideo10ErosInstalled(coreBaseOk && Boolean(video10ErosItem?.installed));
                })
                .catch(() => {});
            }
          }
        }).then((fn) => {
          if (disposed) fn();
          else unlisten = fn;
        });
      });
    }

    return () => {
      disposed = true;
      unlisten?.();
    };
  }, [workspacePath]);

  const getStepperActiveStep = (stage: string): StepperStepId => {
    switch (stage) {
      case "extracting":
        return "unpack";
      case "configuring":
        return "configure";
      case "ready":
        return "ready";
      case "downloading":
      case "checking_space":
      default:
        return "download";
    }
  };

  const activeStep = getStepperActiveStep(progress.stage);

  const isRunning =
    installStage === "checking_space" ||
    installStage === "downloading" ||
    installStage === "extracting" ||
    installStage === "configuring";

  const seedvr2SizeGb = (() => {
    const svName = specs?.preset?.seedvr2_unet || "seedvr2_7b_sharp_fp8_e4m3fn.safetensors";
    if (svName.includes("7b_sharp_fp16")) return 16;
    if (svName.includes("7b_sharp_fp8")) return 8.3;
    return 3.7;
  })();

  const isV3VideoTier = Boolean(specs?.preset?.minimax_h3_quant?.includes("Singularity V3"));

  const videoSizeGb = (() => {
    const q = specs?.preset?.minimax_h3_quant || "";
    if (isV3VideoTier) return 35;
    if (q.includes("TriPRISM INT8")) return 40;
    if (q.includes("Q5_K_M")) return 33;
    if (q.includes("Q4_K_M")) return 28;
    return 24;
  })();

  const adultVideoSizeGb = isV3VideoTier ? 15.9 : 13.1;

  const rawDownloadRequiredGb =
    (!isCoreInstalled ? (isOnlyFfmpegMissing ? 0.1 : 6) : 0) +
    (installPhoto && !isPhotoInstalled ? 14 : 0) +
    (installMoss && !isMossInstalled ? 14.5 : 0) +
    (installQwen21 && !isQwen21Installed ? 16.7 : 0) +
    (installIdeogram46 && !isIdeogram46Installed ? 8.9 : 0) +
    (installSeedvr2 && !isSeedvr2Installed ? seedvr2SizeGb : 0) +
    (installAdonis && !isAdonisInstalled ? 2.0 : 0) +
    (installVideo && !isVideoInstalled ? videoSizeGb : 0) +
    (supportsRtxVsr && (installVideo || isVideoInstalled) && installRtxVsr && !isRtxVsrInstalled ? 0.4 : 0) +
    ((installVideo || isVideoInstalled) && installCodecOpsd && !isCodecOpsdInstalled ? 2.65 : 0) +
    ((installVideo || isVideoInstalled) && installRegenerate2k && !isRegenerate2kInstalled ? 2.52 : 0) +
    ((installVideo || isVideoInstalled) && installVideoVaeInt8 && !isVideoVaeInt8Installed ? 2.62 : 0) +
    ((installVideo || isVideoInstalled) && installCharacterSwap && !isCharacterSwapInstalled ? 1.63 : 0) +
    (installWhisperSpeech && !isWhisperInstalled ? 0.56 : 0) +
    (installHumanParser && !isHumanParserInstalled ? 0.24 : 0) +
    (installSam3Onnx && !isSam3OnnxInstalled ? 0.6 : 0) +
    (installMiganOnnx && !isMiganOnnxInstalled ? 0.03 : 0) +
    (installPiH3 && !isPiH3Installed && (installVideo || isVideoInstalled)
      ? specs?.gpu.is_nvidia
        ? 4.1
        : 0.96
      : 0) +
    (installVideo10Eros && !isVideo10ErosInstalled ? adultVideoSizeGb : 0);

  const downloadRequiredGb = Number.isFinite(rawDownloadRequiredGb)
    ? Math.max(0, Math.round(rawDownloadRequiredGb * 10) / 10)
    : 0;

  const selectedMount = getDrivePrefixFromPath(workspacePath);
  const recommendedMount = specs?.recommended_path
    ? getDrivePrefixFromPath(specs.recommended_path)
    : "";

  const isRecommendedDisk = (mount: string) =>
    Boolean(recommendedMount && normalizeDrivePrefix(mount) === recommendedMount);

  const sortedDisks = useMemo<DiskInfo[]>(() => {
    const list = [...(specs?.disks || [])];
    list.sort((a, b) => {
      const aRec = isRecommendedDisk(a.mount_point) ? 0 : 1;
      const bRec = isRecommendedDisk(b.mount_point) ? 0 : 1;
      if (aRec !== bRec) return aRec - bRec;
      const rankDiff = (DRIVE_RANK[a.drive_type] ?? 3) - (DRIVE_RANK[b.drive_type] ?? 3);
      if (rankDiff !== 0) return rankDiff;
      return b.available_space_gb - a.available_space_gb;
    });
    return list;
  }, [specs?.disks, recommendedMount]);

  const topDisks = useMemo<DiskInfo[]>(() => {
    const picked: DiskInfo[] = [];
    for (const d of sortedDisks) {
      const isSelected = normalizeDrivePrefix(d.mount_point) === selectedMount;
      if (isSelected || d.available_space_gb >= 15) {
        picked.push(d);
      }
      if (picked.length >= 3) break;
    }
    if (selectedMount && !picked.some((d) => normalizeDrivePrefix(d.mount_point) === selectedMount)) {
      const match = sortedDisks.find((d) => normalizeDrivePrefix(d.mount_point) === selectedMount);
      if (match) {
        if (picked.length >= 3) picked.pop();
        picked.unshift(match);
      }
    }
    return picked;
  }, [sortedDisks, selectedMount]);

  const selectedDisk = useMemo(
    () => sortedDisks.find((d) => normalizeDrivePrefix(d.mount_point) === selectedMount) || null,
    [sortedDisks, selectedMount]
  );

  const isPathValid = workspacePath.trim().length >= 4 && selectedMount.length === 2;
  const hasInsufficientSpace = Boolean(
    downloadRequiredGb > 0 &&
      selectedDisk &&
      selectedDisk.available_space_gb < downloadRequiredGb
  );

  const needsAction =
    !isCoreInstalled ||
    (installPhoto && !isPhotoInstalled) ||
    (installMoss && !isMossInstalled) ||
    (installQwen21 && !isQwen21Installed) ||
    (installIdeogram46 && !isIdeogram46Installed) ||
    (installSeedvr2 && !isSeedvr2Installed) ||
    (installAdonis && !isAdonisInstalled) ||
    (installVideo && !isVideoInstalled) ||
    (supportsRtxVsr && (installVideo || isVideoInstalled) && installRtxVsr && !isRtxVsrInstalled) ||
    ((installVideo || isVideoInstalled) && installCodecOpsd && !isCodecOpsdInstalled) ||
    ((installVideo || isVideoInstalled) && installRegenerate2k && !isRegenerate2kInstalled) ||
    ((installVideo || isVideoInstalled) && installVideoVaeInt8 && !isVideoVaeInt8Installed) ||
    ((installVideo || isVideoInstalled) && installCharacterSwap && !isCharacterSwapInstalled) ||
    (installWhisperSpeech && !isWhisperInstalled) ||
    (installHumanParser && !isHumanParserInstalled) ||
    (installSam3Onnx && !isSam3OnnxInstalled) ||
    (installMiganOnnx && !isMiganOnnxInstalled) ||
    (installPiH3 && !isPiH3Installed && (installVideo || isVideoInstalled)) ||
    (installVideo10Eros && !isVideo10ErosInstalled) ||
    (supportsSageAttention && installSageAttention && !isSageAttentionInstalled);

  const hasAnyGeneratorInstalled =
    isPhotoInstalled || isMossInstalled || isQwen21Installed || isIdeogram46Installed || isVideoInstalled;
  const isStudioReady =
    hasCheckedComponents && !needsAction && isCoreInstalled && hasAnyGeneratorInstalled;

  const handleBrowseFolder = async () => {
    const selected = await pickWorkspaceFolder(workspacePath);
    if (selected) {
      onWorkspacePathChange(selected);
    }
  };

  const handleSelectDisk = (disk: DiskInfo) => {
    if (isRunning) return;
    onWorkspacePathChange(buildWorkspacePathForDisk(disk.mount_point, workspacePath));
  };

  const handleStartInstall = async () => {
    if (!isPathValid || hasInsufficientSpace || isRunning) return;
    setErrorMessage(null);
    setInstallStage("downloading");

    if (isTauri()) {
      try {
        const { invoke } = await import("@tauri-apps/api/core");
        await invoke("start_installation", {
          workspacePath,
          installPhoto,
          installVideo,
          installPornmaster: false, // legacy param
          installMoss,
          installQwen21,
          installSeedvr2,
          installRtxVsr: supportsRtxVsr && (installVideo || isVideoInstalled) ? installRtxVsr : false,
          installSageAttention: supportsSageAttention ? installSageAttention : false,
          installCodecOpsd: installVideo || isVideoInstalled ? installCodecOpsd : false,
          installVideo10eros: installVideo10Eros,
          installRegenerate2k: installVideo || isVideoInstalled ? installRegenerate2k : false,
          installVideoVaeInt8: installVideo || isVideoInstalled ? installVideoVaeInt8 : false,
          installCharacterSwap: installVideo || isVideoInstalled ? installCharacterSwap : false,
          installWhisperSpeech,
          installHumanParser,
          installPih3Turbo: installVideo || isVideoInstalled ? installPiH3 : false,
          installIdeogram46,
          installSam3Onnx,
          installMiganOnnx,
        });
        if (installAdonis && !isAdonisInstalled) {
          await invoke("download_single_component", {
            workspacePath,
            componentId: "photo_adonis_upscaler",
          });
        }
      } catch (err) {
        setInstallStage("error");
        setErrorMessage(String(err));
      }
    } else {
      setProgress({
        stage: "downloading",
        current_file: t("wizard.mockDownloadingFile"),
        item_index: 1,
        total_items: 4,
        downloaded_mb: 450,
        total_mb: 2450,
        speed_mb_s: 24.5,
        total_progress: 25,
        message: t("wizard.mockDownloadingMsg"),
      });

      setTimeout(() => {
        setProgress((prev) => ({
          ...prev,
          stage: "extracting",
          total_progress: 60,
          current_file: t("wizard.mockExtractingFile"),
          message: t("wizard.mockExtractingMsg"),
        }));
      }, 700);

      setTimeout(() => {
        setProgress((prev) => ({
          ...prev,
          stage: "configuring",
          total_progress: 90,
          current_file: t("wizard.mockConfigFile"),
          message: t("wizard.mockConfigMsg"),
        }));
      }, 1300);

      setTimeout(() => {
        setInstallStage("ready");
        setIsCoreInstalled(true);
        if (installPhoto) setIsPhotoInstalled(true);
        if (installMoss) setIsMossInstalled(true);
        if (installQwen21) setIsQwen21Installed(true);
        if (installIdeogram46) setIsIdeogram46Installed(true);
        if (installSeedvr2) setIsSeedvr2Installed(true);
        if (installVideo) setIsVideoInstalled(true);
        setProgress((prev) => ({
          ...prev,
          stage: "ready",
          total_progress: 100,
          message: t("wizard.mockReadyMsg"),
        }));
      }, 1900);
    }
  };

  const handleCancelInstall = async () => {
    if (isTauri()) {
      try {
        const { invoke } = await import("@tauri-apps/api/core");
        await invoke("cancel_installation");
      } catch (err) {
        console.warn("Cancel failed:", err);
      }
    }
    setInstallStage("cancelled");
    setErrorMessage(t("wizard.errorCancelledByUser"));
  };

  const getDriveChipClass = (type: DriveType) => {
    switch (type) {
      case "NVMe SSD":
        return "bg-emerald-500/15 text-emerald-400 border-emerald-500/30";
      case "SATA SSD":
        return "bg-cyan-500/15 text-cyan-400 border-cyan-500/30";
      default:
        return "bg-brand-input text-brand-muted border-brand-border";
    }
  };

  return (
    <div className="flex-1 bg-brand-black overflow-y-auto px-6 py-5 flex flex-col items-center">
      <div className="w-full max-w-5xl space-y-4 pb-8">
        {/* 1. Compact Screen Header (no duplicate brand logo) */}
        <div className="flex flex-wrap items-center justify-between gap-3 border-b border-brand-border pb-4">
          <div className="space-y-1">
            <div className="flex items-center gap-2.5">
              <h1 className="text-xl font-bold text-white tracking-tight">
                {isStudioReady ? t("wizard.headerReady") : t("wizard.headerSetup")}
              </h1>
              {specs?.is_existing_workspace && (
                <span className="text-[11px] font-semibold px-2.5 py-0.5 rounded-md bg-emerald-500/15 text-emerald-400 border border-emerald-500/30">
                  {t("wizard.workspaceFound")}
                </span>
              )}
            </div>
            <p className="text-xs text-brand-muted">
              {isStudioReady ? t("wizard.subtitleReady") : t("wizard.subtitleSetup")}
            </p>
          </div>

          <div className="flex items-center gap-2.5">
            {/* Compact RU | EN Switcher */}
            <div
              className="inline-flex rounded-lg bg-brand-input p-0.5 border border-brand-border"
              title={t("shell.sidebar.langToggleTooltip")}
            >
              <button
                type="button"
                onClick={() => setLang("ru")}
                aria-pressed={lang === "ru"}
                className={`px-2 py-1 rounded-md text-[11px] font-bold transition-colors cursor-pointer ${
                  lang === "ru"
                    ? "bg-brand-accent text-black"
                    : "text-brand-muted hover:text-white"
                }`}
              >
                RU
              </button>
              <button
                type="button"
                onClick={() => setLang("en")}
                aria-pressed={lang === "en"}
                className={`px-2 py-1 rounded-md text-[11px] font-bold transition-colors cursor-pointer ${
                  lang === "en"
                    ? "bg-brand-accent text-black"
                    : "text-brand-muted hover:text-white"
                }`}
              >
                EN
              </button>
            </div>
            <button
              type="button"
              onClick={onRefreshSpecs}
              disabled={isLoadingSpecs || isRunning}
              className="flex items-center gap-1.5 px-3 py-2 bg-brand-input hover:bg-brand-border text-brand-muted hover:text-white rounded-lg border border-brand-border text-xs font-medium transition-colors disabled:opacity-50"
              title={t("wizard.refreshPcTitle")}
            >
              <RefreshCw
                className={`w-3.5 h-3.5 ${isLoadingSpecs ? "animate-spin text-brand-accent" : ""}`}
              />
              <span>{t("wizard.refreshPc")}</span>
            </button>
            <button
              type="button"
              onClick={onProceedToStudio}
              className="flex items-center gap-1.5 px-3.5 py-2 bg-brand-input hover:bg-brand-border text-white rounded-lg border border-brand-border text-xs font-semibold transition-colors"
            >
              <span>{isStudioReady ? t("wizard.goToStudio") : t("wizard.skipToStudio")}</span>
              <ArrowRight className="w-3.5 h-3.5 text-brand-muted" />
            </button>
          </div>
        </div>

        {/* 2. Compact 1-Row Hardware Summary Strip + Technical Disclosure */}
        <section className="bg-brand-card rounded-xl border border-brand-border overflow-hidden">
          <div className="px-4 py-3 flex flex-wrap items-center justify-between gap-3">
            <div className="flex flex-wrap items-center gap-x-5 gap-y-2 text-xs">
              <div className="flex items-center gap-2">
                <Cpu className="w-4 h-4 text-brand-accent shrink-0" />
                <span className="text-brand-muted">{t("wizard.gpuLabel")}</span>
                <span className="font-bold text-white">
                  {specs?.gpu.name || t("wizard.gpuDetecting")}
                </span>
                <span className="font-mono font-bold text-brand-accent">
                  {specs?.gpu.vram_gb ? `${specs.gpu.vram_gb.toFixed(1)} ${t("common.gbShort")}` : "—"}
                </span>
              </div>

              <div className="h-3.5 w-px bg-brand-border hidden sm:block" />

              <div className="flex items-center gap-1.5">
                <span className="text-brand-muted">{t("wizard.ramLabel")}</span>
                <span className="font-mono font-semibold text-white">
                  {specs?.total_ram_gb ? `${specs.total_ram_gb.toFixed(0)} ${t("common.gbShort")}` : "—"}
                </span>
                {specs?.available_ram_gb != null && (
                  <span className="text-[11px] text-brand-muted font-mono">
                    {t("wizard.ramFree", { gb: specs.available_ram_gb.toFixed(1) })}
                  </span>
                )}
              </div>

              <div className="h-3.5 w-px bg-brand-border hidden md:block" />

              {specs?.preset && (
                <div className="flex items-center gap-1.5">
                  <Layers className="w-3.5 h-3.5 text-brand-accent shrink-0" />
                  <span className="text-brand-muted">{t("wizard.profileLabel")}</span>
                  <span className="font-semibold text-white">{specs.preset.name}</span>
                </div>
              )}
            </div>

            <button
              type="button"
              onClick={() => setShowTechDetails((prev) => !prev)}
              className="flex items-center gap-1 px-2.5 py-1 rounded-md bg-brand-input hover:bg-brand-border border border-brand-border text-[11px] font-medium text-brand-muted hover:text-white transition-colors"
            >
              <span>{t("wizard.techDetails")}</span>
              {showTechDetails ? (
                <ChevronUp className="w-3.5 h-3.5" />
              ) : (
                <ChevronDown className="w-3.5 h-3.5" />
              )}
            </button>
          </div>

          {showTechDetails && specs && (
            <div className="px-4 py-3 border-t border-brand-border bg-brand-black/40 grid grid-cols-1 md:grid-cols-3 gap-3 text-[11px] text-brand-muted">
              <div className="space-y-1">
                <div className="font-bold text-white uppercase tracking-wider">{t("wizard.techHardware")}</div>
                <div>CPU: <span className="text-white">{specs.cpu_brand} ({specs.cpu_cores} {t("wizard.cpuThreads")})</span></div>
                <div>{t("wizard.gpuBackend")} <span className="font-mono text-brand-accent">{specs.preset.backend}</span></div>
                <div>
                  {t("wizard.acceleration")}{" "}
                  <span className="text-white">
                    {specs.gpu.supports_nvfp4
                      ? "Blackwell NVFP4"
                      : specs.gpu.is_rtx_20_plus
                      ? "RTX 20+ FP8/BF16"
                      : specs.gpu.is_amd
                      ? "AMD ROCm / DirectML"
                      : t("wizard.accelStandard")}
                  </span>
                </div>
              </div>

              <div className="space-y-1">
                <div className="font-bold text-white uppercase tracking-wider">{t("wizard.techImageStack")}</div>
                <div className="truncate" title={specs.preset.flux2_unet}>
                  Base UNet: <span className="font-mono text-white">{specs.preset.flux2_unet}</span>
                </div>
                <div className="truncate" title={specs.preset.flux2_clip}>
                  CLIP: <span className="font-mono text-white">{specs.preset.flux2_clip}</span>
                </div>
                <div className="truncate" title={specs.preset.flux2_vae}>
                  VAE: <span className="font-mono text-white">{specs.preset.flux2_vae}</span>
                </div>
              </div>

              <div className="space-y-1">
                <div className="font-bold text-white uppercase tracking-wider">{t("wizard.techVideoStack")}</div>
                <div className="truncate" title={specs.preset.minimax_h3_quant}>
                  MiniMax H3: <span className="font-mono text-white">{specs.preset.minimax_h3_quant}</span>
                </div>
                <div className="truncate" title={specs.preset.minimax_h3_text_encoder}>
                  Encoder: <span className="font-mono text-white">{specs.preset.minimax_h3_text_encoder}</span>
                </div>
                <div className="truncate" title={specs.preset.comfy_args.join(" ")}>
                  {t("wizard.flagsLabel")} <span className="font-mono text-brand-accent">{specs.preset.comfy_args.join(" ") || t("wizard.flagsDefault")}</span>
                </div>
              </div>
            </div>
          )}
        </section>

        {/* 3. Main Two-Column Setup Deck (Fits cleanly above the fold on 1440x900) */}
        <div className="grid grid-cols-1 lg:grid-cols-12 gap-4 items-stretch">
          {/* Left Column (5 cols): Step 1 — Disk Cards & Workspace Path */}
          <section className="lg:col-span-5 bg-brand-card p-4 rounded-xl border border-brand-border flex flex-col justify-between space-y-3.5">
            <div className="space-y-3">
              <div className="flex items-center justify-between gap-2">
                <h2 className="text-sm font-bold text-white flex items-center gap-2">
                  <HardDrive className="w-4 h-4 text-brand-accent" />
                  <span>{t("wizard.step1Title")}</span>
                </h2>
                {sortedDisks.length > topDisks.length && (
                  <button
                    type="button"
                    onClick={() => setShowAllDisks((prev) => !prev)}
                    className="text-[11px] font-medium text-brand-accent hover:text-brand-accent-hover transition-colors flex items-center gap-0.5"
                  >
                    <span>
                      {showAllDisks
                        ? t("wizard.collapse")
                        : t("wizard.allDisks", { count: sortedDisks.length })}
                    </span>
                    {showAllDisks ? (
                      <ChevronUp className="w-3.5 h-3.5" />
                    ) : (
                      <ChevronDown className="w-3.5 h-3.5" />
                    )}
                  </button>
                )}
              </div>

              {/* Clickable Recommended / Best Disk Cards */}
              <div className="space-y-2">
                {topDisks.map((disk) => {
                  const isActive = normalizeDrivePrefix(disk.mount_point) === selectedMount;
                  const isRec = isRecommendedDisk(disk.mount_point);
                  const diskTooSmall =
                    downloadRequiredGb > 0 && disk.available_space_gb < downloadRequiredGb;

                  return (
                    <button
                      key={disk.mount_point}
                      type="button"
                      disabled={isRunning}
                      onClick={() => handleSelectDisk(disk)}
                      className={`w-full text-left p-2.5 rounded-lg border transition-all flex items-center justify-between gap-2 disabled:opacity-60 ${
                        isActive
                          ? "bg-brand-accent/10 border-brand-accent"
                          : "bg-brand-input/50 border-brand-border hover:border-brand-muted"
                      }`}
                    >
                      <div className="min-w-0 space-y-0.5">
                        <div className="flex items-center gap-2 flex-wrap">
                          <span className="font-mono font-bold text-xs text-white">
                            {disk.mount_point}
                          </span>
                          <span className="text-xs text-brand-muted truncate max-w-[110px]">
                            {disk.name || t("wizard.localDisk")}
                          </span>
                          <span
                            className={`text-[11px] font-semibold px-1.5 py-0.5 rounded border ${getDriveChipClass(
                              disk.drive_type
                            )}`}
                          >
                            {getDriveFriendlyLabel(disk.drive_type, t)}
                          </span>
                        </div>
                      </div>

                      <div className="flex items-center gap-2 shrink-0">
                        <div className="text-right">
                          <div
                            className={`font-mono text-xs font-bold ${
                              diskTooSmall ? "text-[#FF4444]" : "text-white"
                            }`}
                          >
                            {disk.available_space_gb.toFixed(1)} {t("common.gbShort")}
                          </div>
                          <div className="text-[11px] text-brand-muted">{t("wizard.freeSpace")}</div>
                        </div>
                        {isRec && (
                          <span className="inline-flex items-center gap-1 px-2 py-0.5 rounded bg-brand-accent text-black font-bold text-[11px]">
                            <Sparkles className="w-3 h-3" />
                            <span>{t("wizard.bestBadge")}</span>
                          </span>
                        )}
                      </div>
                    </button>
                  );
                })}
              </div>

              {/* Optional Collapsible Full Disks List */}
              {showAllDisks && (
                <div className="rounded-lg border border-brand-border bg-brand-black/50 max-h-40 overflow-y-auto divide-y divide-brand-border/60">
                  {sortedDisks.map((disk) => {
                    const isActive = normalizeDrivePrefix(disk.mount_point) === selectedMount;
                    return (
                      <button
                        key={`all-${disk.mount_point}`}
                        type="button"
                        disabled={isRunning}
                        onClick={() => handleSelectDisk(disk)}
                        className={`w-full px-3 py-2 text-left flex items-center justify-between text-[11px] transition-colors ${
                          isActive
                            ? "bg-brand-accent/15 text-white font-semibold"
                            : "text-brand-muted hover:bg-brand-input/50 hover:text-white"
                        }`}
                      >
                        <span className="font-mono font-bold text-white w-10 shrink-0">
                          {disk.mount_point}
                        </span>
                        <span className="truncate flex-1 px-2">
                          {disk.name || t("wizard.driveDefault")} · {disk.drive_type} · {disk.file_system}
                        </span>
                        <span className="font-mono text-white shrink-0">
                          {disk.available_space_gb.toFixed(1)} / {disk.total_space_gb.toFixed(0)} {t("common.gbShort")}
                        </span>
                      </button>
                    );
                  })}
                </div>
              )}
            </div>

            {/* Folder Path Input + Pre-Flight Space Verification */}
            <div className="space-y-2 pt-2 border-t border-brand-border/60">
              <label className="text-[11px] font-bold text-brand-muted uppercase tracking-wider block">
                {t("wizard.installFolderLabel")}
              </label>
              <div className="flex items-center gap-2">
                <input
                  type="text"
                  value={workspacePath}
                  disabled={isRunning}
                  onChange={(e) => onWorkspacePathChange(e.target.value)}
                  className="flex-1 bg-brand-input border border-brand-border focus:border-brand-accent rounded-lg px-3 py-2 text-xs text-white font-mono outline-none transition-colors disabled:opacity-50"
                  placeholder="G:\XAXiX_Workspace"
                />
                <button
                  type="button"
                  onClick={handleBrowseFolder}
                  disabled={isRunning}
                  className="px-3 py-2 bg-brand-input hover:bg-brand-border text-white text-xs font-semibold rounded-lg border border-brand-border transition-colors flex items-center gap-1.5 shrink-0 disabled:opacity-50"
                >
                  <FolderOpen className="w-3.5 h-3.5 text-brand-accent" />
                  <span>{t("wizard.browse")}</span>
                </button>
              </div>

              <div className="text-[11px] leading-snug">
                {!isPathValid ? (
                  <span className="text-[#FF4444] font-medium">
                    {t("wizard.invalidPath")}
                  </span>
                ) : hasInsufficientSpace && selectedDisk ? (
                  <span className="text-[#FF4444] font-medium">
                    {t("wizard.insufficientSpace", {
                      mount: selectedDisk.mount_point,
                      free: selectedDisk.available_space_gb.toFixed(1),
                      need: downloadRequiredGb,
                    })}
                  </span>
                ) : downloadRequiredGb > 0 && selectedDisk ? (
                  <span className="text-emerald-400 font-medium">
                    {t("wizard.enoughSpace", {
                      free: selectedDisk.available_space_gb.toFixed(1),
                      need: downloadRequiredGb,
                    })}
                  </span>
                ) : (
                  <span className="text-brand-muted">
                    {t("wizard.sandboxNote")}
                  </span>
                )}
              </div>
            </div>
          </section>

          {/* Right Column (7 cols): Step 2 — Plain-Language Component Packages */}
          <section className="lg:col-span-7 bg-brand-card p-4 rounded-xl border border-brand-border flex flex-col justify-between space-y-3">
            <div className="flex flex-wrap items-center justify-between gap-2">
              <h2 className="text-sm font-bold text-white flex items-center gap-2">
                <Package className="w-4 h-4 text-brand-accent" />
                <span>{t("wizard.step2Title")}</span>
              </h2>
              <span className="text-[11px] font-mono px-2.5 py-1 rounded-md bg-brand-input border border-brand-border text-brand-accent font-bold">
                {downloadRequiredGb > 0
                  ? t("wizard.toDownload", { gb: downloadRequiredGb })
                  : t("wizard.noDownloadsNeeded")}
              </span>
            </div>

            <div className="space-y-3.5 flex-1">
              {/* Group 1: Base Modules */}
              <div className="space-y-1.5">
                <div className="text-[10px] font-bold uppercase tracking-wider text-brand-muted/80 px-0.5">
                  {t("wizard.groupBase")}
                </div>
                <div className="grid grid-cols-1 sm:grid-cols-2 gap-2">
                  {/* Core System Card (Always required) */}
                  <div
                    title={t("wizard.coreTitle")}
                    className="sm:col-span-2 px-3 py-2 rounded-lg border border-brand-border/80 bg-brand-input/35 flex items-center gap-2.5"
                  >
                    <div
                      className={`w-4 h-4 rounded flex items-center justify-center shrink-0 ${
                        isCoreInstalled
                          ? "bg-emerald-500/20 text-emerald-400"
                          : "bg-brand-accent text-black"
                      }`}
                    >
                      <Check className="w-3 h-3 stroke-[3]" />
                    </div>
                    <div className="min-w-0 flex-1">
                      <div className="flex items-center justify-between gap-2">
                        <span className="text-xs font-bold text-white truncate">{t("wizard.coreName")}</span>
                        <span
                          className={`text-[10px] font-semibold px-2 py-0.5 rounded border shrink-0 ${
                            isCoreInstalled
                              ? "bg-emerald-500/15 text-emerald-400 border-emerald-500/30"
                              : "bg-brand-accent/15 text-brand-accent border-brand-accent/30"
                          }`}
                        >
                          {isCoreInstalled
                            ? t("wizard.installedN")
                            : isOnlyFfmpegMissing
                            ? t("wizard.coreFfmpegBadge")
                            : t("wizard.coreReqBadge")}
                        </span>
                      </div>
                      <p className="text-[11px] text-brand-muted truncate mt-0.5">
                        {t("wizard.coreDesc")}
                      </p>
                    </div>
                  </div>

                  {/* Primary Photo Module Card: Qwen Image 2.1 */}
                  <button
                    type="button"
                    disabled={isRunning || isQwen21Installed}
                    aria-pressed={isQwen21Installed || installQwen21}
                    onClick={() => setInstallQwen21((prev) => !prev)}
                    title={t("wizard.qwenTitle")}
                    className={`text-left px-3 py-2 rounded-lg border transition-all flex items-center gap-2.5 disabled:cursor-default ${
                      isQwen21Installed
                        ? "border-brand-border/80 bg-brand-input/35"
                        : installQwen21
                        ? "border-brand-accent bg-brand-accent/10"
                        : "border-brand-border bg-brand-input/20 hover:border-brand-muted"
                    } ${isRunning ? "opacity-60" : ""}`}
                  >
                    <div
                      className={`w-4 h-4 rounded flex items-center justify-center shrink-0 border ${
                        isQwen21Installed
                          ? "bg-emerald-500/20 border-emerald-500/40 text-emerald-400"
                          : installQwen21
                          ? "bg-brand-accent border-brand-accent text-black"
                          : "bg-brand-input border-brand-border text-transparent"
                      }`}
                    >
                      <Check className="w-3 h-3 stroke-[3]" />
                    </div>
                    <div className="min-w-0 flex-1">
                      <div className="flex items-center justify-between gap-2">
                        <span className="text-xs font-bold text-white truncate">{t("wizard.qwenName")}</span>
                        <span
                          className={`text-[10px] font-semibold px-2 py-0.5 rounded border shrink-0 ${
                            isQwen21Installed
                              ? "bg-emerald-500/15 text-emerald-400 border-emerald-500/30"
                              : "bg-brand-accent/15 text-brand-accent border-brand-accent/30"
                          }`}
                        >
                          {isQwen21Installed ? t("wizard.installedN") : `~16.7 ${t("common.gbShort")}`}
                        </span>
                      </div>
                      <p className="text-[11px] text-brand-muted truncate mt-0.5">
                        {t("wizard.qwenDesc")}
                      </p>
                    </div>
                  </button>

                  {/* Video Module Card */}
                  <button
                    type="button"
                    disabled={isRunning || isVideoInstalled}
                    aria-pressed={isVideoInstalled || installVideo}
                    onClick={() => setInstallVideo((prev) => !prev)}
                    title={t("wizard.videoTitle")}
                    className={`text-left px-3 py-2 rounded-lg border transition-all flex items-center gap-2.5 disabled:cursor-default ${
                      isVideoInstalled
                        ? "border-brand-border/80 bg-brand-input/35"
                        : installVideo
                        ? "border-brand-accent bg-brand-accent/10"
                        : "border-brand-border bg-brand-input/20 hover:border-brand-muted"
                    } ${isRunning ? "opacity-60" : ""}`}
                  >
                    <div
                      className={`w-4 h-4 rounded flex items-center justify-center shrink-0 border ${
                        isVideoInstalled
                          ? "bg-emerald-500/20 border-emerald-500/40 text-emerald-400"
                          : installVideo
                          ? "bg-brand-accent border-brand-accent text-black"
                          : "bg-brand-input border-brand-border text-transparent"
                      }`}
                    >
                      <Check className="w-3 h-3 stroke-[3]" />
                    </div>
                    <div className="min-w-0 flex-1">
                      <div className="flex items-center justify-between gap-2">
                        <span className="text-xs font-bold text-white truncate">{t("wizard.videoName")}</span>
                        <span
                          className={`text-[10px] font-semibold px-2 py-0.5 rounded border shrink-0 ${
                            isVideoInstalled
                              ? "bg-emerald-500/15 text-emerald-400 border-emerald-500/30"
                              : "bg-brand-accent/15 text-brand-accent border-brand-accent/30"
                          }`}
                        >
                          {isVideoInstalled ? t("wizard.installedN") : `~${videoSizeGb} ${t("common.gbShort")}`}
                        </span>
                      </div>
                      <p className="text-[11px] text-brand-muted truncate mt-0.5">
                        {t("wizard.videoDesc")}
                      </p>
                    </div>
                  </button>
                </div>
              </div>

              {/* Group 2: Additional Photo Models (ordered to match Studio switcher) */}
              <div className="space-y-1.5">
                <div className="text-[10px] font-bold uppercase tracking-wider text-brand-muted/80 px-0.5">
                  {t("wizard.groupExtra")}
                </div>
                <div className="grid grid-cols-1 sm:grid-cols-2 gap-2">
                  {/* FLUX Klein 9B */}
                  <button
                    type="button"
                    disabled={isRunning || isPhotoInstalled}
                    aria-pressed={isPhotoInstalled || installPhoto}
                    onClick={() => setInstallPhoto((prev) => !prev)}
                    title={t("wizard.fluxTitle")}
                    className={`text-left px-3 py-2 rounded-lg border transition-all flex items-center gap-2.5 disabled:cursor-default ${
                      isPhotoInstalled
                        ? "border-brand-border/80 bg-brand-input/35"
                        : installPhoto
                        ? "border-brand-accent bg-brand-accent/10"
                        : "border-brand-border bg-brand-input/20 hover:border-brand-muted"
                    } ${isRunning ? "opacity-60" : ""}`}
                  >
                    <div
                      className={`w-4 h-4 rounded flex items-center justify-center shrink-0 border ${
                        isPhotoInstalled
                          ? "bg-emerald-500/20 border-emerald-500/40 text-emerald-400"
                          : installPhoto
                          ? "bg-brand-accent border-brand-accent text-black"
                          : "bg-brand-input border-brand-border text-transparent"
                      }`}
                    >
                      <Check className="w-3 h-3 stroke-[3]" />
                    </div>
                    <div className="min-w-0 flex-1">
                      <div className="flex items-center justify-between gap-2">
                        <span className="text-xs font-bold text-white truncate">{t("wizard.fluxName")}</span>
                        <span
                          className={`text-[10px] font-semibold px-2 py-0.5 rounded border shrink-0 ${
                            isPhotoInstalled
                              ? "bg-emerald-500/15 text-emerald-400 border-emerald-500/30"
                              : "bg-brand-accent/15 text-brand-accent border-brand-accent/30"
                          }`}
                        >
                          {isPhotoInstalled ? t("wizard.installedF") : `~14 ${t("common.gbShort")}`}
                        </span>
                      </div>
                      <p className="text-[11px] text-brand-muted truncate mt-0.5">
                        {t("wizard.fluxDesc")}
                      </p>
                    </div>
                  </button>

                  {/* MOSS PM */}
                  <button
                    type="button"
                    disabled={isRunning || isMossInstalled}
                    aria-pressed={isMossInstalled || installMoss}
                    onClick={() => setInstallMoss((prev) => !prev)}
                    title={t("wizard.mossTitle")}
                    className={`text-left px-3 py-2 rounded-lg border transition-all flex items-center gap-2.5 disabled:cursor-default ${
                      isMossInstalled
                        ? "border-brand-border/80 bg-brand-input/35"
                        : installMoss
                        ? "border-brand-accent bg-brand-accent/10"
                        : "border-brand-border bg-brand-input/20 hover:border-brand-muted"
                    } ${isRunning ? "opacity-60" : ""}`}
                  >
                    <div
                      className={`w-4 h-4 rounded flex items-center justify-center shrink-0 border ${
                        isMossInstalled
                          ? "bg-emerald-500/20 border-emerald-500/40 text-emerald-400"
                          : installMoss
                          ? "bg-brand-accent border-brand-accent text-black"
                          : "bg-brand-input border-brand-border text-transparent"
                      }`}
                    >
                      <Check className="w-3 h-3 stroke-[3]" />
                    </div>
                    <div className="min-w-0 flex-1">
                      <div className="flex items-center justify-between gap-2">
                        <span className="text-xs font-bold text-white truncate">{t("wizard.mossName")}</span>
                        <span
                          className={`text-[10px] font-semibold px-2 py-0.5 rounded border shrink-0 ${
                            isMossInstalled
                              ? "bg-emerald-500/15 text-emerald-400 border-emerald-500/30"
                              : "bg-brand-accent/15 text-brand-accent border-brand-accent/30"
                          }`}
                        >
                          {isMossInstalled ? t("wizard.installedF") : `~14.4 ${t("common.gbShort")}`}
                        </span>
                      </div>
                      <p className="text-[11px] text-brand-muted truncate mt-0.5">
                        {t("wizard.mossDesc")}
                      </p>
                    </div>
                  </button>

                  {/* Ideogram 4.6 Dev (Optional SFW / Design / Text / Edit Model) */}
                  <button
                    type="button"
                    disabled={isRunning || isIdeogram46Installed}
                    aria-pressed={isIdeogram46Installed || installIdeogram46}
                    onClick={() => setInstallIdeogram46((prev) => !prev)}
                    title={t("wizard.ideogramTitle")}
                    className={`text-left px-3 py-2 rounded-lg border transition-all flex items-center gap-2.5 disabled:cursor-default ${
                      isIdeogram46Installed
                        ? "border-brand-border/80 bg-brand-input/35"
                        : installIdeogram46
                        ? "border-brand-accent bg-brand-accent/10"
                        : "border-brand-border bg-brand-input/20 hover:border-brand-muted"
                    } ${isRunning ? "opacity-60" : ""}`}
                  >
                    <div
                      className={`w-4 h-4 rounded flex items-center justify-center shrink-0 border ${
                        isIdeogram46Installed
                          ? "bg-emerald-500/20 border-emerald-500/40 text-emerald-400"
                          : installIdeogram46
                          ? "bg-brand-accent border-brand-accent text-black"
                          : "bg-brand-input border-brand-border text-transparent"
                      }`}
                    >
                      <Check className="w-3 h-3 stroke-[3]" />
                    </div>
                    <div className="min-w-0 flex-1">
                      <div className="flex items-center justify-between gap-2">
                        <span className="text-xs font-bold text-white truncate">{t("wizard.ideogramName")}</span>
                        <span
                          className={`text-[10px] font-semibold px-2 py-0.5 rounded border shrink-0 ${
                            isIdeogram46Installed
                              ? "bg-emerald-500/15 text-emerald-400 border-emerald-500/30"
                              : "bg-brand-accent/15 text-brand-accent border-brand-accent/30"
                          }`}
                        >
                          {isIdeogram46Installed ? t("wizard.installedF") : `~8.9 ${t("common.gbShort")}`}
                        </span>
                      </div>
                      <p className="text-[11px] text-brand-muted truncate mt-0.5">
                        {t("wizard.ideogramDesc")}
                      </p>
                    </div>
                  </button>

                  {/* MiniMax H3 10Eros Turbo (Optional 18+ Video Model) */}
                  <button
                    type="button"
                    disabled={isRunning || isVideo10ErosInstalled}
                    aria-pressed={isVideo10ErosInstalled || installVideo10Eros}
                    onClick={() => setInstallVideo10Eros((prev) => !prev)}
                    title={t("wizard.erosTitle")}
                    className={`text-left px-3 py-2 rounded-lg border transition-all flex items-center gap-2.5 disabled:cursor-default ${
                      isVideo10ErosInstalled
                        ? "border-brand-border/80 bg-brand-input/35"
                        : installVideo10Eros
                        ? "border-brand-accent bg-brand-accent/10"
                        : "border-brand-border bg-brand-input/20 hover:border-brand-muted"
                    } ${isRunning ? "opacity-60" : ""}`}
                  >
                    <div
                      className={`w-4 h-4 rounded flex items-center justify-center shrink-0 border ${
                        isVideo10ErosInstalled
                          ? "bg-emerald-500/20 border-emerald-500/40 text-emerald-400"
                          : installVideo10Eros
                          ? "bg-brand-accent border-brand-accent text-black"
                          : "bg-brand-input border-brand-border text-transparent"
                      }`}
                    >
                      <Check className="w-3 h-3 stroke-[3]" />
                    </div>
                    <div className="min-w-0 flex-1">
                      <div className="flex items-center justify-between gap-2">
                        <span className="text-xs font-bold text-white truncate">{t("wizard.erosName")}</span>
                        <span
                          className={`text-[10px] font-semibold px-2 py-0.5 rounded border shrink-0 ${
                            isVideo10ErosInstalled
                              ? "bg-emerald-500/15 text-emerald-400 border-emerald-500/30"
                              : "bg-brand-accent/15 text-brand-accent border-brand-accent/30"
                          }`}
                        >
                          {isVideo10ErosInstalled ? t("wizard.installedF") : `~13.1 ${t("common.gbShort")}`}
                        </span>
                      </div>
                      <p className="text-[11px] text-brand-muted truncate mt-0.5">
                        {t("wizard.erosDesc")}
                      </p>
                    </div>
                  </button>
                </div>
              </div>

              {/* Group 3: Upscale & Acceleration */}
              <div className="space-y-1.5">
                <div className="text-[10px] font-bold uppercase tracking-wider text-brand-muted/80 px-0.5">
                  {t("wizard.groupTools")}
                </div>
                <div className="grid grid-cols-1 sm:grid-cols-2 gap-2">
                  {/* 1. SeedVR2 Super Upscale */}
                  <button
                    type="button"
                    disabled={isRunning || isSeedvr2Installed}
                    aria-pressed={isSeedvr2Installed || installSeedvr2}
                    onClick={() => setInstallSeedvr2((prev) => !prev)}
                    title={t("wizard.seedvr2Title", {
                      variant: specs?.preset?.seedvr2_unet?.includes("7b_sharp_fp16")
                        ? "7B Sharp FP16"
                        : specs?.preset?.seedvr2_unet?.includes("7b_sharp")
                        ? "7B Sharp FP8"
                        : "3B FP8",
                    })}
                    className={`text-left px-3 py-2 rounded-lg border transition-all flex items-center gap-2.5 disabled:cursor-default ${
                      isSeedvr2Installed
                        ? "border-brand-border/80 bg-brand-input/35"
                        : installSeedvr2
                        ? "border-brand-accent bg-brand-accent/10"
                        : "border-brand-border bg-brand-input/20 hover:border-brand-muted"
                    } ${isRunning ? "opacity-60" : ""}`}
                  >
                    <div
                      className={`w-4 h-4 rounded flex items-center justify-center shrink-0 border ${
                        isSeedvr2Installed
                          ? "bg-emerald-500/20 border-emerald-500/40 text-emerald-400"
                          : installSeedvr2
                          ? "bg-brand-accent border-brand-accent text-black"
                          : "bg-brand-input border-brand-border text-transparent"
                      }`}
                    >
                      <Check className="w-3 h-3 stroke-[3]" />
                    </div>
                    <div className="min-w-0 flex-1">
                      <div className="flex items-center justify-between gap-2">
                        <span className="text-xs font-bold text-white truncate">{t("wizard.seedvr2Name")}</span>
                        <span
                          className={`text-[10px] font-semibold px-2 py-0.5 rounded border shrink-0 ${
                            isSeedvr2Installed
                              ? "bg-emerald-500/15 text-emerald-400 border-emerald-500/30"
                              : "bg-brand-accent/15 text-brand-accent border-brand-accent/30"
                          }`}
                        >
                          {isSeedvr2Installed ? t("wizard.installedM") : `~${seedvr2SizeGb} ${t("common.gbShort")}`}
                        </span>
                      </div>
                      <p className="text-[11px] text-brand-muted truncate mt-0.5">
                        {t("wizard.seedvr2Desc")}
                      </p>
                    </div>
                  </button>

                  {/* 1b. Adonis Photo Restoration */}
                  <button
                    type="button"
                    disabled={isRunning || isAdonisInstalled}
                    aria-pressed={isAdonisInstalled || installAdonis}
                    onClick={() => setInstallAdonis((prev) => !prev)}
                    title={t("wizard.adonisTitle")}
                    className={`text-left px-3 py-2 rounded-lg border transition-all flex items-center gap-2.5 disabled:cursor-default ${
                      isAdonisInstalled
                        ? "border-brand-border/80 bg-brand-input/35"
                        : installAdonis
                        ? "border-brand-accent bg-brand-accent/10"
                        : "border-brand-border bg-brand-input/20 hover:border-brand-muted"
                    } ${isRunning ? "opacity-60" : ""}`}
                  >
                    <div
                      className={`w-4 h-4 rounded flex items-center justify-center border shrink-0 transition-colors ${
                        isAdonisInstalled
                          ? "bg-emerald-500/20 border-emerald-500/50 text-emerald-400"
                          : installAdonis
                          ? "bg-brand-accent border-brand-accent text-black"
                          : "bg-brand-input border-brand-border text-transparent"
                      }`}
                    >
                      <Check className="w-3 h-3 stroke-[3]" />
                    </div>
                    <div className="min-w-0 flex-1">
                      <div className="flex items-center justify-between gap-2">
                        <span className="text-xs font-bold text-white truncate">
                          {t("wizard.adonisName")}
                        </span>
                        <span
                          className={`text-[10px] font-semibold px-2 py-0.5 rounded border shrink-0 ${
                            isAdonisInstalled
                              ? "bg-emerald-500/15 text-emerald-400 border-emerald-500/30"
                              : "bg-brand-accent/15 text-brand-accent border-brand-accent/30"
                          }`}
                        >
                          {isAdonisInstalled ? t("wizard.installedM") : `~1.96 ${t("common.gbShort")}`}
                        </span>
                      </div>
                      <p className="text-[11px] text-brand-muted truncate mt-0.5">
                        {t("wizard.adonisDesc")}
                      </p>
                    </div>
                  </button>

                  {/* 2. CodecOPSD — Ref2VA Video Acceleration */}
                  <button
                    type="button"
                    disabled={isRunning || isCodecOpsdInstalled || !(installVideo || isVideoInstalled)}
                    aria-pressed={isCodecOpsdInstalled || ((installVideo || isVideoInstalled) && installCodecOpsd)}
                    onClick={() => setInstallCodecOpsd((prev) => !prev)}
                    title={t("wizard.codecTitle")}
                    className={`text-left px-3 py-2 rounded-lg border transition-all flex items-center gap-2.5 disabled:cursor-default ${
                      isCodecOpsdInstalled
                        ? "border-brand-border/80 bg-brand-input/35"
                        : (installVideo || isVideoInstalled) && installCodecOpsd
                        ? "border-brand-accent bg-brand-accent/10"
                        : "border-brand-border bg-brand-input/20 hover:border-brand-muted"
                    } ${isRunning || !(installVideo || isVideoInstalled) ? "opacity-60" : ""}`}
                  >
                    <div
                      className={`w-4 h-4 rounded flex items-center justify-center shrink-0 border ${
                        isCodecOpsdInstalled
                          ? "bg-emerald-500/20 border-emerald-500/40 text-emerald-400"
                          : (installVideo || isVideoInstalled) && installCodecOpsd
                          ? "bg-brand-accent border-brand-accent text-black"
                          : "bg-brand-input border-brand-border text-transparent"
                      }`}
                    >
                      <Check className="w-3 h-3 stroke-[3]" />
                    </div>
                    <div className="min-w-0 flex-1">
                      <div className="flex items-center justify-between gap-2">
                        <span className="text-xs font-bold text-white truncate">{t("wizard.codecName")}</span>
                        <span
                          className={`text-[10px] font-semibold px-2 py-0.5 rounded border shrink-0 ${
                            isCodecOpsdInstalled
                              ? "bg-emerald-500/15 text-emerald-400 border-emerald-500/30"
                              : "bg-brand-accent/15 text-brand-accent border-brand-accent/30"
                          }`}
                        >
                          {isCodecOpsdInstalled ? t("wizard.installedM") : `~2.65 ${t("common.gbShort")}`}
                        </span>
                      </div>
                      <p className="text-[11px] text-brand-muted truncate mt-0.5">
                        {t("wizard.codecDesc")}
                      </p>
                    </div>
                  </button>

                  {/* 3. SageAttention + Triton (RTX) */}
                  {supportsSageAttention && (
                    <button
                      type="button"
                      disabled={isRunning || isSageAttentionInstalled}
                      aria-pressed={isSageAttentionInstalled || installSageAttention}
                      onClick={() => setInstallSageAttention((prev) => !prev)}
                      title={t("wizard.sageTitle")}
                      className={`text-left px-3 py-2 rounded-lg border transition-all flex items-center gap-2.5 disabled:cursor-default ${
                        isSageAttentionInstalled
                          ? "border-brand-border/80 bg-brand-input/35"
                          : installSageAttention
                          ? "border-brand-accent bg-brand-accent/10"
                          : "border-brand-border bg-brand-input/20 hover:border-brand-muted"
                      } ${isRunning ? "opacity-60" : ""}`}
                    >
                      <div
                        className={`w-4 h-4 rounded flex items-center justify-center shrink-0 border ${
                          isSageAttentionInstalled
                            ? "bg-emerald-500/20 border-emerald-500/40 text-emerald-400"
                            : installSageAttention
                            ? "bg-brand-accent border-brand-accent text-black"
                            : "bg-brand-input border-brand-border text-transparent"
                        }`}
                      >
                        <Check className="w-3 h-3 stroke-[3]" />
                      </div>
                      <div className="min-w-0 flex-1">
                        <div className="flex items-center justify-between gap-2">
                          <span className="text-xs font-bold text-white truncate">{t("wizard.sageName")}</span>
                          <span
                            className={`text-[10px] font-semibold px-2 py-0.5 rounded border shrink-0 ${
                              isSageAttentionInstalled
                                ? "bg-emerald-500/15 text-emerald-400 border-emerald-500/30"
                                : "bg-brand-accent/15 text-brand-accent border-brand-accent/30"
                            }`}
                          >
                            {isSageAttentionInstalled ? t("wizard.installedM") : `~85 ${t("common.mbShort")}`}
                          </span>
                        </div>
                        <p className="text-[11px] text-brand-muted truncate mt-0.5">
                          {t("wizard.sageDesc")}
                        </p>
                      </div>
                    </button>
                  )}

                  {/* 4. NVIDIA RTX Video Super Resolution */}
                  {supportsRtxVsr && (
                    <button
                      type="button"
                      disabled={isRunning || isRtxVsrInstalled || !(installVideo || isVideoInstalled)}
                      aria-pressed={isRtxVsrInstalled || ((installVideo || isVideoInstalled) && installRtxVsr)}
                      onClick={() => setInstallRtxVsr((prev) => !prev)}
                      title={t("wizard.rtxVsrTitle")}
                      className={`text-left px-3 py-2 rounded-lg border transition-all flex items-center gap-2.5 disabled:cursor-default ${
                        isRtxVsrInstalled
                          ? "border-brand-border/80 bg-brand-input/35"
                          : (installVideo || isVideoInstalled) && installRtxVsr
                          ? "border-brand-accent bg-brand-accent/10"
                          : "border-brand-border bg-brand-input/20 hover:border-brand-muted"
                      } ${isRunning || !(installVideo || isVideoInstalled) ? "opacity-60" : ""}`}
                    >
                      <div
                        className={`w-4 h-4 rounded flex items-center justify-center shrink-0 border ${
                          isRtxVsrInstalled
                            ? "bg-emerald-500/20 border-emerald-500/40 text-emerald-400"
                            : (installVideo || isVideoInstalled) && installRtxVsr
                            ? "bg-brand-accent border-brand-accent text-black"
                            : "bg-brand-input border-brand-border text-transparent"
                        }`}
                      >
                        <Check className="w-3 h-3 stroke-[3]" />
                      </div>
                      <div className="min-w-0 flex-1">
                        <div className="flex items-center justify-between gap-2">
                          <span className="text-xs font-bold text-white truncate">{t("wizard.rtxVsrName")}</span>
                          <span
                            className={`text-[10px] font-semibold px-2 py-0.5 rounded border shrink-0 ${
                              isRtxVsrInstalled
                                ? "bg-emerald-500/15 text-emerald-400 border-emerald-500/30"
                                : "bg-brand-accent/15 text-brand-accent border-brand-accent/30"
                            }`}
                          >
                            {isRtxVsrInstalled ? t("wizard.installedM") : `~0.35 ${t("common.gbShort")}`}
                          </span>
                        </div>
                        <p className="text-[11px] text-brand-muted truncate mt-0.5">
                          {t("wizard.rtxVsrDesc")}
                        </p>
                      </div>
                    </button>
                  )}

                  {/* 5. Open-H3-Regenerate-2K — Video 2K Remaster */}
                  <button
                    type="button"
                    disabled={isRunning || isRegenerate2kInstalled || !(installVideo || isVideoInstalled)}
                    aria-pressed={
                      isRegenerate2kInstalled || ((installVideo || isVideoInstalled) && installRegenerate2k)
                    }
                    onClick={() => setInstallRegenerate2k((prev) => !prev)}
                    title={t("wizard.remasterTitle")}
                    className={`text-left px-3 py-2 rounded-lg border transition-all flex items-center gap-2.5 disabled:cursor-default ${
                      isRegenerate2kInstalled
                        ? "border-brand-border/80 bg-brand-input/35"
                        : (installVideo || isVideoInstalled) && installRegenerate2k
                        ? "border-brand-accent bg-brand-accent/10"
                        : "border-brand-border bg-brand-input/20 hover:border-brand-muted"
                    } ${isRunning || !(installVideo || isVideoInstalled) ? "opacity-60" : ""}`}
                  >
                    <div
                      className={`w-4 h-4 rounded flex items-center justify-center shrink-0 border ${
                        isRegenerate2kInstalled
                          ? "bg-emerald-500/20 border-emerald-500/40 text-emerald-400"
                          : (installVideo || isVideoInstalled) && installRegenerate2k
                          ? "bg-brand-accent border-brand-accent text-black"
                          : "bg-brand-input border-brand-border text-transparent"
                      }`}
                    >
                      <Check className="w-3 h-3 stroke-[3]" />
                    </div>
                    <div className="min-w-0 flex-1">
                      <div className="flex items-center justify-between gap-2">
                        <span className="text-xs font-bold text-white truncate">{t("wizard.remasterName")}</span>
                        <span
                          className={`text-[10px] font-semibold px-2 py-0.5 rounded border shrink-0 ${
                            isRegenerate2kInstalled
                              ? "bg-emerald-500/15 text-emerald-400 border-emerald-500/30"
                              : "bg-brand-accent/15 text-brand-accent border-brand-accent/30"
                          }`}
                        >
                          {isRegenerate2kInstalled ? t("wizard.installedM") : `~2.52 ${t("common.gbShort")}`}
                        </span>
                      </div>
                      <p className="text-[11px] text-brand-muted truncate mt-0.5">
                        {t("wizard.remasterDesc")}
                      </p>
                    </div>
                  </button>

                  {/* 6. Fast Video VAE (INT8 ConvRot) */}
                  <button
                    type="button"
                    disabled={isRunning || isVideoVaeInt8Installed || !(installVideo || isVideoInstalled)}
                    aria-pressed={
                      isVideoVaeInt8Installed || ((installVideo || isVideoInstalled) && installVideoVaeInt8)
                    }
                    onClick={() => setInstallVideoVaeInt8((prev) => !prev)}
                    title={t("wizard.vaeInt8Title")}
                    className={`text-left px-3 py-2 rounded-lg border transition-all flex items-center gap-2.5 disabled:cursor-default ${
                      isVideoVaeInt8Installed
                        ? "border-brand-border/80 bg-brand-input/35"
                        : (installVideo || isVideoInstalled) && installVideoVaeInt8
                        ? "border-brand-accent bg-brand-accent/10"
                        : "border-brand-border bg-brand-input/20 hover:border-brand-muted"
                    } ${isRunning || !(installVideo || isVideoInstalled) ? "opacity-60" : ""}`}
                  >
                    <div
                      className={`w-4 h-4 rounded flex items-center justify-center shrink-0 border ${
                        isVideoVaeInt8Installed
                          ? "bg-emerald-500/20 border-emerald-500/40 text-emerald-400"
                          : (installVideo || isVideoInstalled) && installVideoVaeInt8
                          ? "bg-brand-accent border-brand-accent text-black"
                          : "bg-brand-input border-brand-border text-transparent"
                      }`}
                    >
                      <Check className="w-3 h-3 stroke-[3]" />
                    </div>
                    <div className="min-w-0 flex-1">
                      <div className="flex items-center justify-between gap-2">
                        <span className="text-xs font-bold text-white truncate">{t("wizard.vaeInt8Name")}</span>
                        <span
                          className={`text-[10px] font-semibold px-2 py-0.5 rounded border shrink-0 ${
                            isVideoVaeInt8Installed
                              ? "bg-emerald-500/15 text-emerald-400 border-emerald-500/30"
                              : "bg-brand-accent/15 text-brand-accent border-brand-accent/30"
                          }`}
                        >
                          {isVideoVaeInt8Installed ? t("wizard.installedM") : `~2.62 ${t("common.gbShort")}`}
                        </span>
                      </div>
                      <p className="text-[11px] text-brand-muted truncate mt-0.5">
                        {t("wizard.vaeInt8Desc")}
                      </p>
                    </div>
                  </button>

                  {/* 7. Character Swap in Video (SAM 3.1 + nodesai-swap) */}
                  <button
                    type="button"
                    disabled={isRunning || isCharacterSwapInstalled || !(installVideo || isVideoInstalled)}
                    aria-pressed={
                      isCharacterSwapInstalled || ((installVideo || isVideoInstalled) && installCharacterSwap)
                    }
                    onClick={() => setInstallCharacterSwap((prev) => !prev)}
                    title={t("wizard.charSwapTitle")}
                    className={`text-left px-3 py-2 rounded-lg border transition-all flex items-center gap-2.5 disabled:cursor-default ${
                      isCharacterSwapInstalled
                        ? "border-brand-border/80 bg-brand-input/35"
                        : (installVideo || isVideoInstalled) && installCharacterSwap
                        ? "border-brand-accent bg-brand-accent/10"
                        : "border-brand-border bg-brand-input/20 hover:border-brand-muted"
                    } ${isRunning || !(installVideo || isVideoInstalled) ? "opacity-60" : ""}`}
                  >
                    <div
                      className={`w-4 h-4 rounded flex items-center justify-center shrink-0 border ${
                        isCharacterSwapInstalled
                          ? "bg-emerald-500/20 border-emerald-500/40 text-emerald-400"
                          : (installVideo || isVideoInstalled) && installCharacterSwap
                          ? "bg-brand-accent border-brand-accent text-black"
                          : "bg-brand-input border-brand-border text-transparent"
                      }`}
                    >
                      <Check className="w-3 h-3 stroke-[3]" />
                    </div>
                    <div className="min-w-0 flex-1">
                      <div className="flex items-center justify-between gap-2">
                        <span className="text-xs font-bold text-white truncate">{t("wizard.charSwapName")}</span>
                        <span
                          className={`text-[10px] font-semibold px-2 py-0.5 rounded border shrink-0 ${
                            isCharacterSwapInstalled
                              ? "bg-emerald-500/15 text-emerald-400 border-emerald-500/30"
                              : "bg-brand-accent/15 text-brand-accent border-brand-accent/30"
                          }`}
                        >
                          {isCharacterSwapInstalled ? t("wizard.installedM") : `~1.63 ${t("common.gbShort")}`}
                        </span>
                      </div>
                      <p className="text-[11px] text-brand-muted truncate mt-0.5">
                        {t("wizard.charSwapDesc")}
                      </p>
                    </div>
                  </button>

                  {/* 8. Whisper Speech-to-Text (whisper.cpp + large-v3-turbo Q5_0) */}
                  <button
                    type="button"
                    disabled={isRunning || isWhisperInstalled}
                    aria-pressed={isWhisperInstalled || installWhisperSpeech}
                    onClick={() => setInstallWhisperSpeech((prev) => !prev)}
                    title={t("wizard.whisperTitle")}
                    className={`text-left px-3 py-2 rounded-lg border transition-all flex items-center gap-2.5 disabled:cursor-default ${
                      isWhisperInstalled
                        ? "border-brand-border/80 bg-brand-input/35"
                        : installWhisperSpeech
                        ? "border-brand-accent bg-brand-accent/10"
                        : "border-brand-border bg-brand-input/20 hover:border-brand-muted"
                    } ${isRunning ? "opacity-60" : ""}`}
                  >
                    <div
                      className={`w-4 h-4 rounded flex items-center justify-center shrink-0 border ${
                        isWhisperInstalled
                          ? "bg-emerald-500/20 border-emerald-500/40 text-emerald-400"
                          : installWhisperSpeech
                          ? "bg-brand-accent border-brand-accent text-black"
                          : "bg-brand-input border-brand-border text-transparent"
                      }`}
                    >
                      <Check className="w-3 h-3 stroke-[3]" />
                    </div>
                    <div className="min-w-0 flex-1">
                      <div className="flex items-center justify-between gap-2">
                        <span className="text-xs font-bold text-white truncate">{t("wizard.whisperName")}</span>
                        <span
                          className={`text-[10px] font-semibold px-2 py-0.5 rounded border shrink-0 ${
                            isWhisperInstalled
                              ? "bg-emerald-500/15 text-emerald-400 border-emerald-500/30"
                              : "bg-brand-accent/15 text-brand-accent border-brand-accent/30"
                          }`}
                        >
                          {isWhisperInstalled ? t("wizard.installedM") : `~556 ${t("common.mbShort")}`}
                        </span>
                      </div>
                      <p className="text-[11px] text-brand-muted truncate mt-0.5">
                        {t("wizard.whisperDesc")}
                      </p>
                    </div>
                  </button>

                  {/* 9. FASHN Human Parser (SegFormer-B4, ~244 MB) */}
                  <button
                    type="button"
                    disabled={isRunning || isHumanParserInstalled}
                    aria-pressed={isHumanParserInstalled || installHumanParser}
                    onClick={() => setInstallHumanParser((prev) => !prev)}
                    title={t("wizard.humanParserTitle")}
                    className={`text-left px-3 py-2 rounded-lg border transition-all flex items-center gap-2.5 disabled:cursor-default ${
                      isHumanParserInstalled
                        ? "border-brand-border/80 bg-brand-input/35"
                        : installHumanParser
                        ? "border-brand-accent bg-brand-accent/10"
                        : "border-brand-border bg-brand-input/20 hover:border-brand-muted"
                    } ${isRunning ? "opacity-60" : ""}`}
                  >
                    <div
                      className={`w-4 h-4 rounded flex items-center justify-center shrink-0 border ${
                        isHumanParserInstalled
                          ? "bg-emerald-500/20 border-emerald-500/40 text-emerald-400"
                          : installHumanParser
                          ? "bg-brand-accent border-brand-accent text-black"
                          : "bg-brand-input border-brand-border text-transparent"
                      }`}
                    >
                      <Check className="w-3 h-3 stroke-[3]" />
                    </div>
                    <div className="min-w-0 flex-1">
                      <div className="flex items-center justify-between gap-2">
                        <span className="text-xs font-bold text-white truncate">{t("wizard.humanParserName")}</span>
                        <span
                          className={`text-[10px] font-semibold px-2 py-0.5 rounded border shrink-0 ${
                            isHumanParserInstalled
                              ? "bg-emerald-500/15 text-emerald-400 border-emerald-500/30"
                              : "bg-brand-accent/15 text-brand-accent border-brand-accent/30"
                          }`}
                        >
                          {isHumanParserInstalled ? t("wizard.installedM") : `~244 ${t("common.mbShort")}`}
                        </span>
                      </div>
                      <p className="text-[11px] text-brand-muted truncate mt-0.5">
                        {t("wizard.humanParserDesc")}
                      </p>
                    </div>
                  </button>

                  {/* 10. SAM3 ONNX Q4 (~600 MB) */}
                  <button
                    type="button"
                    disabled={isRunning || isSam3OnnxInstalled}
                    aria-pressed={isSam3OnnxInstalled || installSam3Onnx}
                    onClick={() => setInstallSam3Onnx((prev) => !prev)}
                    title={t("wizard.sam3Title")}
                    className={`text-left px-3 py-2 rounded-lg border transition-all flex items-center gap-2.5 disabled:cursor-default ${
                      isSam3OnnxInstalled
                        ? "border-brand-border/80 bg-brand-input/35"
                        : installSam3Onnx
                        ? "border-brand-accent bg-brand-accent/10"
                        : "border-brand-border bg-brand-input/20 hover:border-brand-muted"
                    } ${isRunning ? "opacity-60" : ""}`}
                  >
                    <div
                      className={`w-4 h-4 rounded flex items-center justify-center shrink-0 border ${
                        isSam3OnnxInstalled
                          ? "bg-emerald-500/20 border-emerald-500/40 text-emerald-400"
                          : installSam3Onnx
                          ? "bg-brand-accent border-brand-accent text-black"
                          : "bg-brand-input border-brand-border text-transparent"
                      }`}
                    >
                      <Check className="w-3 h-3 stroke-[3]" />
                    </div>
                    <div className="min-w-0 flex-1">
                      <div className="flex items-center justify-between gap-2">
                        <span className="text-xs font-bold text-white truncate">{t("wizard.sam3Name")}</span>
                        <span
                          className={`text-[10px] font-semibold px-2 py-0.5 rounded border shrink-0 ${
                            isSam3OnnxInstalled
                              ? "bg-emerald-500/15 text-emerald-400 border-emerald-500/30"
                              : "bg-brand-accent/15 text-brand-accent border-brand-accent/30"
                          }`}
                        >
                          {isSam3OnnxInstalled ? t("wizard.installedM") : `~600 ${t("common.mbShort")}`}
                        </span>
                      </div>
                      <p className="text-[11px] text-brand-muted truncate mt-0.5">
                        {t("wizard.sam3Desc")}
                      </p>
                    </div>
                  </button>

                  {/* 11. MI-GAN ONNX Magic Eraser (~28 MB) */}
                  <button
                    type="button"
                    disabled={isRunning || isMiganOnnxInstalled}
                    aria-pressed={isMiganOnnxInstalled || installMiganOnnx}
                    onClick={() => setInstallMiganOnnx((prev) => !prev)}
                    title={t("wizard.miganTitle")}
                    className={`text-left px-3 py-2 rounded-lg border transition-all flex items-center gap-2.5 disabled:cursor-default ${
                      isMiganOnnxInstalled
                        ? "border-brand-border/80 bg-brand-input/35"
                        : installMiganOnnx
                        ? "border-brand-accent bg-brand-accent/10"
                        : "border-brand-border bg-brand-input/20 hover:border-brand-muted"
                    } ${isRunning ? "opacity-60" : ""}`}
                  >
                    <div
                      className={`w-4 h-4 rounded flex items-center justify-center shrink-0 border ${
                        isMiganOnnxInstalled
                          ? "bg-emerald-500/20 border-emerald-500/40 text-emerald-400"
                          : installMiganOnnx
                          ? "bg-brand-accent border-brand-accent text-black"
                          : "bg-brand-input border-brand-border text-transparent"
                      }`}
                    >
                      <Check className="w-3 h-3 stroke-[3]" />
                    </div>
                    <div className="min-w-0 flex-1">
                      <div className="flex items-center justify-between gap-2">
                        <span className="text-xs font-bold text-white truncate">{t("wizard.miganName")}</span>
                        <span
                          className={`text-[10px] font-semibold px-2 py-0.5 rounded border shrink-0 ${
                            isMiganOnnxInstalled
                              ? "bg-emerald-500/15 text-emerald-400 border-emerald-500/30"
                              : "bg-brand-accent/15 text-brand-accent border-brand-accent/30"
                          }`}
                        >
                          {isMiganOnnxInstalled ? t("wizard.installedM") : `~28 ${t("common.mbShort")}`}
                        </span>
                      </div>
                      <p className="text-[11px] text-brand-muted truncate mt-0.5">
                        {t("wizard.miganDesc")}
                      </p>
                    </div>
                  </button>

                  {/* 10. pi-H3 Turbo Accelerator (2 & 4 steps, ~4.1 GB NVIDIA / ~960 MB AMD) */}
                  <button
                    type="button"
                    disabled={isRunning || isPiH3Installed || (!installVideo && !isVideoInstalled)}
                    aria-pressed={isPiH3Installed || installPiH3}
                    onClick={() => setInstallPiH3((prev) => !prev)}
                    title={t("wizard.pih3Title")}
                    className={`text-left px-3 py-2 rounded-lg border transition-all flex items-center gap-2.5 disabled:cursor-default ${
                      isPiH3Installed
                        ? "border-brand-border/80 bg-brand-input/35"
                        : !installVideo && !isVideoInstalled
                        ? "border-brand-border/50 bg-brand-input/10 opacity-45"
                        : installPiH3
                        ? "border-brand-accent bg-brand-accent/10"
                        : "border-brand-border bg-brand-input/20 hover:border-brand-muted"
                    } ${isRunning ? "opacity-60" : ""}`}
                  >
                    <div
                      className={`w-4 h-4 rounded flex items-center justify-center shrink-0 border ${
                        isPiH3Installed
                          ? "bg-emerald-500/20 border-emerald-500/40 text-emerald-400"
                          : installPiH3 && (installVideo || isVideoInstalled)
                          ? "bg-brand-accent border-brand-accent text-black"
                          : "bg-brand-input border-brand-border text-transparent"
                      }`}
                    >
                      <Check className="w-3 h-3 stroke-[3]" />
                    </div>
                    <div className="min-w-0 flex-1">
                      <div className="flex items-center justify-between gap-2">
                        <span className="text-xs font-bold text-white truncate">{t("wizard.pih3Name")}</span>
                        <span
                          className={`text-[10px] font-semibold px-2 py-0.5 rounded border shrink-0 ${
                            isPiH3Installed
                              ? "bg-emerald-500/15 text-emerald-400 border-emerald-500/30"
                              : "bg-brand-accent/15 text-brand-accent border-brand-accent/30"
                          }`}
                        >
                          {isPiH3Installed
                            ? t("wizard.installedM")
                            : specs?.gpu.is_nvidia
                            ? `~4.1 ${t("common.gbShort")}`
                            : `~960 ${t("common.mbShort")}`}
                        </span>
                      </div>
                      <p className="text-[11px] text-brand-muted truncate mt-0.5">
                        {t("wizard.pih3Desc")}
                      </p>
                    </div>
                  </button>
                </div>
              </div>
            </div>
          </section>
        </div>

        {/* 4. Action & Deployment Strip (Visible Above the Fold) */}
        <section className="bg-brand-card p-4 rounded-xl border border-brand-border space-y-3.5">
          {/* Active Install Stepper + Progress Bar (shown during or right after deployment) */}
          {(isRunning || installStage === "ready") && (
            <div className="space-y-3 border-b border-brand-border/60 pb-3.5">
              <div className="grid grid-cols-2 md:grid-cols-4 gap-2">
                {[
                  { id: "download", label: t("wizard.stepperDownload"), num: 1 },
                  { id: "unpack", label: t("wizard.stepperUnpack"), num: 2 },
                  { id: "configure", label: t("wizard.stepperConfigure"), num: 3 },
                  { id: "ready", label: t("wizard.stepperReady"), num: 4 },
                ].map((st) => {
                  const isPast =
                    (st.id === "download" && activeStep !== "download") ||
                    (st.id === "unpack" &&
                      (activeStep === "configure" || activeStep === "ready")) ||
                    (st.id === "configure" && activeStep === "ready");
                  const isCurrent = activeStep === st.id && isRunning;
                  const isStepDone = activeStep === "ready" || installStage === "ready";

                  return (
                    <div
                      key={st.id}
                      className={`flex items-center gap-2 p-2 rounded-lg text-xs font-semibold ${
                        isCurrent
                          ? "bg-brand-accent/15 border border-brand-accent/40 text-brand-accent"
                          : isPast || isStepDone
                          ? "text-emerald-400 bg-emerald-500/5"
                          : "text-brand-muted opacity-60"
                      }`}
                    >
                      <div
                        className={`w-5 h-5 rounded-full flex items-center justify-center text-[11px] font-bold shrink-0 ${
                          isCurrent
                            ? "bg-brand-accent text-black"
                            : isPast || isStepDone
                            ? "bg-emerald-500 text-black font-extrabold"
                            : "bg-brand-input text-brand-muted"
                        }`}
                      >
                        {isPast || isStepDone ? "✓" : st.num}
                      </div>
                      <span className="truncate">{st.label}</span>
                    </div>
                  );
                })}
              </div>

              {isRunning && (
                <div className="space-y-2">
                  <div className="flex flex-wrap items-center justify-between gap-2 text-xs font-mono">
                    <span className="text-white truncate max-w-lg font-semibold">
                      {progress.current_file || progress.message || t("wizard.preparingDownload")}
                    </span>
                    <div className="flex items-center gap-3 text-brand-muted shrink-0">
                      {progress.speed_mb_s > 0 && (
                        <span className="text-cyan-400 font-bold">
                          {progress.speed_mb_s.toFixed(1)} MB/s
                        </span>
                      )}
                      {progress.total_mb > 0 && (
                        <span>
                          {progress.downloaded_mb.toFixed(0)} / {progress.total_mb.toFixed(0)} MB
                        </span>
                      )}
                      <span className="text-brand-accent font-bold text-sm">
                        {progress.total_progress.toFixed(0)}%
                      </span>
                    </div>
                  </div>
                  <div className="w-full bg-brand-input h-2.5 rounded-full overflow-hidden border border-brand-border">
                    <div
                      className="bg-brand-accent h-full transition-all duration-300 ease-out"
                      style={{
                        width: `${Math.min(100, Math.max(0, progress.total_progress))}%`,
                      }}
                    />
                  </div>
                  <div className="flex items-center justify-between text-[11px] text-brand-muted">
                    <span>{progress.message}</span>
                    <button
                      type="button"
                      onClick={handleCancelInstall}
                      className="px-2.5 py-1 bg-brand-input hover:bg-rose-950/40 text-rose-400 rounded-md border border-brand-border text-[11px] font-semibold transition-colors flex items-center gap-1"
                    >
                      <XCircle className="w-3.5 h-3.5" />
                      <span>{t("wizard.cancelInstall")}</span>
                    </button>
                  </div>
                </div>
              )}
            </div>
          )}

          {/* Error / Recovery Alert */}
          {errorMessage && (
            <div
              role="alert"
              className="p-3.5 rounded-lg bg-[#2A1215] border border-[#FF4444]/60 text-xs space-y-2.5"
            >
              <div className="flex flex-col sm:flex-row sm:items-center justify-between gap-3">
                <div className="space-y-0.5">
                  <div className="font-bold text-[#FF4444] flex items-center gap-1.5">
                    <AlertCircle className="w-4 h-4 shrink-0" />
                    <span>{t("wizard.errorTitle")}</span>
                  </div>
                  <p className="text-rose-100">{errorMessage}</p>
                </div>
                <div className="flex items-center gap-2 shrink-0">
                  <button
                    type="button"
                    onClick={() => setIsDiagnosticOpen(true)}
                    className="px-3 py-1.5 bg-brand-input hover:bg-brand-border text-white rounded-md font-semibold text-xs border border-brand-border flex items-center gap-1.5 transition-colors"
                  >
                    <FileText className="w-3.5 h-3.5 text-brand-accent" />
                    <span>{t("wizard.aiReport")}</span>
                  </button>
                  <button
                    type="button"
                    onClick={handleStartInstall}
                    disabled={!isPathValid || hasInsufficientSpace}
                    className="px-3.5 py-1.5 bg-brand-accent hover:bg-brand-accent-hover text-black font-bold text-xs rounded-md transition-colors disabled:opacity-50"
                  >
                    {t("wizard.retry")}
                  </button>
                </div>
              </div>

              {(errorMessage.includes("401") ||
                errorMessage.toLowerCase().includes("civitai") ||
                errorMessage.toLowerCase().includes("unauthorized")) && (
                <div className="pt-2 border-t border-[#FF4444]/30 space-y-2">
                  <div className="text-[11px] text-rose-100">
                    <Key className="w-3.5 h-3.5 text-brand-accent inline-block mr-1 align-text-bottom" />
                    <strong className="text-white">{t("wizard.civitaiRequiredTitle")}</strong>{" "}
                    {t("wizard.civitaiRequiredBody")}
                  </div>
                  <div className="flex flex-col sm:flex-row items-stretch sm:items-center gap-2">
                    <input
                      type="password"
                      placeholder={t("wizard.civitaiPlaceholder")}
                      value={civitaiKeyInput}
                      onChange={(e) => setCivitaiKeyInput(e.target.value)}
                      className="flex-1 px-3 py-1.5 bg-brand-black border border-brand-border rounded-md text-xs text-white focus:outline-none focus:border-brand-accent font-mono"
                    />
                    <button
                      type="button"
                      onClick={async () => {
                        if (!civitaiKeyInput.trim()) return;
                        setIsSavingCivitaiKey(true);
                        try {
                          await saveCivitaiKey(workspacePath, civitaiKeyInput.trim());
                          handleStartInstall();
                        } catch (e) {
                          console.error(e);
                        } finally {
                          setIsSavingCivitaiKey(false);
                        }
                      }}
                      disabled={isSavingCivitaiKey || !civitaiKeyInput.trim()}
                      className="px-3 py-1.5 bg-brand-accent hover:bg-brand-accent-hover text-black font-bold text-xs rounded-md transition-colors disabled:opacity-50 shrink-0"
                    >
                      {isSavingCivitaiKey ? t("common.saving") : t("wizard.saveAndRetry")}
                    </button>
                    <button
                      type="button"
                      onClick={handleStartInstall}
                      className="px-3 py-1.5 bg-brand-input hover:bg-brand-border text-white rounded-md border border-brand-border text-xs transition-colors shrink-0"
                    >
                      {t("wizard.continueWithoutLora")}
                    </button>
                  </div>
                </div>
              )}
            </div>
          )}

          {/* Single Primary CTA Bar */}
          <div className="flex flex-col sm:flex-row items-center justify-between gap-4">
            <div className="space-y-0.5 text-center sm:text-left">
              <div className="text-sm font-bold text-white flex items-center justify-center sm:justify-start gap-2">
                {isStudioReady || installStage === "ready" ? (
                  <>
                    <CheckCircle2 className="w-4 h-4 text-emerald-400" />
                    <span>{t("wizard.readyHeading")}</span>
                  </>
                ) : isRunning ? (
                  <span>{t("wizard.deployingHeading", { path: workspacePath })}</span>
                ) : !isCoreInstalled || needsAction ? (
                  <span>{t("wizard.readyToInstallHeading")}</span>
                ) : (
                  <span>{t("wizard.chooseModuleHeading")}</span>
                )}
              </div>
              <p className="text-xs text-brand-muted">
                {isStudioReady || installStage === "ready"
                  ? t("wizard.readyDesc", { path: workspacePath })
                  : isRunning
                  ? t("wizard.deployingDesc")
                  : downloadRequiredGb > 0
                  ? t("wizard.installDesc", { path: workspacePath, gb: downloadRequiredGb })
                  : t("wizard.chooseModuleDesc")}
              </p>
            </div>

            <div className="flex items-center gap-3 w-full sm:w-auto">
              {isRunning ? (
                <div className="flex items-center justify-center gap-2 px-5 py-3 bg-brand-input text-white rounded-lg border border-brand-border text-xs font-bold w-full sm:w-auto">
                  <RefreshCw className="w-4 h-4 text-brand-accent animate-spin" />
                  <span>{t("wizard.installingPct", { pct: progress.total_progress.toFixed(0) })}</span>
                </div>
              ) : isStudioReady || installStage === "ready" ? (
                <button
                  type="button"
                  onClick={onProceedToStudio}
                  className="flex items-center justify-center gap-2 px-6 py-3 bg-brand-accent hover:bg-brand-accent-hover text-black font-extrabold text-sm rounded-lg border border-brand-accent/80 shadow-[0_0_20px_rgb(var(--brand-accent)/0.35)] transition-all w-full sm:w-auto"
                >
                  <span>{t("wizard.openStudio")}</span>
                  <ArrowRight className="w-4 h-4" />
                </button>
              ) : (
                <button
                  type="button"
                  onClick={handleStartInstall}
                  disabled={!isPathValid || hasInsufficientSpace || !needsAction}
                  className="flex items-center justify-center gap-2 px-6 py-3 bg-brand-accent hover:bg-brand-accent-hover text-black font-extrabold text-sm rounded-lg border border-brand-accent/80 shadow-[0_0_20px_rgb(var(--brand-accent)/0.35)] transition-all w-full sm:w-auto disabled:opacity-50 disabled:shadow-none disabled:cursor-not-allowed"
                >
                  <Download className="w-4 h-4" />
                  <span>
                    {downloadRequiredGb > 0
                      ? t("wizard.installOneClickSize", { gb: downloadRequiredGb })
                      : t("wizard.installOneClickAll")}
                  </span>
                </button>
              )}
            </div>
          </div>
        </section>
      </div>

      <DiagnosticModal
        isOpen={isDiagnosticOpen}
        onClose={() => setIsDiagnosticOpen(false)}
        customError={errorMessage || undefined}
        workspacePath={workspacePath}
      />
    </div>
  );
};
