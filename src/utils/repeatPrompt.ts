import { AssetRecord, GenerationSidecarConfig } from "../types/gallery";
import { CharacterSheetBackground, ClothingMode, LayoutPreset, RefSlotProcessMode, StylePreset } from "../types/generation";
import { LoraRegistryItem } from "../types/lora";
import {
  ASPECT_RESOLUTIONS,
  AspectRatio,
  DRAFT_RESOLUTIONS,
  HiresUpscaleMode,
  ImageBaseModel,
  ImageTab,
  LoraItem,
  LoRAMode,
  MainSection,
  VIDEO_ASPECT_RESOLUTIONS,
  VideoAspectRatio,
  VideoTab,
  VideoUpscaleMode,
} from "../types/prompt";

const SYSTEM_MOSS_EDIT_LORA = "moss_image_edit_lora_rank_64_bf16.safetensors";
const SYSTEM_QWEN21_TURBO_LORA = "chatrlabs-omni-turbo-8step-fp32.safetensors";

export interface ResolvedRepeatTarget {
  section: MainSection;
  imageTab: ImageTab;
  videoTab: VideoTab;
  modeLabelRu: string;
}

const IMAGE_TAB_LABELS: Record<ImageTab, string> = {
  txt2img: "Изображение по тексту",
  ref2img: "Изображение по референсам",
  edit: "Редактирование изображения",
  charsheet: "Создание карты персонажа",
  presets: "Пресеты",
};

const VIDEO_TAB_LABELS: Record<VideoTab, string> = {
  txt2vid: "Видео по тексту",
  img2vid: "Видео по изображению",
  flf2vid: "Первый и последний кадр",
  ref2vid: "Видео по референсам",
  remaster2k: "Ремастер 2K",
  charswap: "Замена персонажа",
  director: "Режиссёр",
};

export function resolveRepeatTarget(
  asset: AssetRecord,
  sidecar: GenerationSidecarConfig | null,
  fallbackImageTab: ImageTab,
  fallbackVideoTab: VideoTab
): ResolvedRepeatTarget {
  const rawMode = (sidecar?.mode || "").trim().toLowerCase();
  const fname = (asset.filename || "").toLowerCase();

  const isVideoMode = [
    "txt2vid",
    "img2vid",
    "flf2vid",
    "ref2vid",
    "t2v",
    "i2v",
    "fl2va",
    "ref2va",
  ].includes(rawMode);

  const isVideo =
    asset.asset_type === "video" ||
    (sidecar?.asset_type || "").toLowerCase() === "video" ||
    isVideoMode;

  if (isVideo) {
    let targetVideoTab: VideoTab = "txt2vid";
    if (rawMode === "char_swap" || rawMode === "charswap" || fname.startsWith("xaxix_charswap_")) {
      targetVideoTab = "charswap";
    } else if (rawMode === "txt2vid" || rawMode === "t2v") {
      targetVideoTab = "txt2vid";
    } else if (rawMode === "img2vid" || rawMode === "i2v") {
      targetVideoTab = "img2vid";
    } else if (rawMode === "flf2vid" || rawMode === "fl2va") {
      targetVideoTab = "flf2vid";
    } else if (rawMode === "ref2vid" || rawMode === "ref2va") {
      targetVideoTab = "ref2vid";
    } else if (
      sidecar?.last_frame ||
      fname.includes("fl2va") ||
      fname.includes("flf2v")
    ) {
      targetVideoTab = "flf2vid";
    } else if (
      (sidecar?.reference_images && sidecar.reference_images.length > 0) ||
      sidecar?.reference_audio ||
      fname.includes("ref2va") ||
      fname.includes("ref2v")
    ) {
      targetVideoTab = "ref2vid";
    } else if (
      sidecar?.first_frame ||
      fname.includes("_i2v_") ||
      fname.includes("img2v")
    ) {
      targetVideoTab = "img2vid";
    } else {
      targetVideoTab = "txt2vid";
    }

    return {
      section: "videos",
      imageTab: fallbackImageTab,
      videoTab: targetVideoTab,
      modeLabelRu: VIDEO_TAB_LABELS[targetVideoTab],
    };
  }

  let targetImageTab: ImageTab = "txt2img";
  if (rawMode === "txt2img") {
    targetImageTab = "txt2img";
  } else if (rawMode === "ref2img") {
    targetImageTab = "ref2img";
  } else if (rawMode === "edit" || rawMode === "inpaint") {
    targetImageTab = "edit";
  } else if (rawMode === "character_sheet" || rawMode === "charsheet") {
    targetImageTab = "charsheet";
  } else if (
    asset.asset_type === "character_sheet" ||
    (sidecar?.asset_type || "").toLowerCase() === "character_sheet" ||
    fname.includes("charsheet") ||
    fname.includes("character_sheet") ||
    fname.includes("charactersheet")
  ) {
    targetImageTab = "charsheet";
  } else if (
    fname.includes("ref2img") ||
    (sidecar?.reference_images && sidecar.reference_images.length > 0)
  ) {
    targetImageTab = "ref2img";
  } else if (
    fname.includes("_edit_") ||
    fname.includes("inpaint") ||
    sidecar?.original_image ||
    sidecar?.mask_image
  ) {
    targetImageTab = "edit";
  } else {
    targetImageTab = "txt2img";
  }

  return {
    section: "images",
    imageTab: targetImageTab,
    videoTab: fallbackVideoTab,
    modeLabelRu: IMAGE_TAB_LABELS[targetImageTab],
  };
}

export function resolveRepeatImageEngine(
  asset: AssetRecord,
  sidecar: GenerationSidecarConfig | null,
  installed: {
    isMossInstalled: boolean;
    isQwen21Installed?: boolean;
    isIdeogram46Installed?: boolean;
  },
  targetImageTab?: ImageTab
): { engine: ImageBaseModel; warning?: string } {
  const hint = [
    sidecar?.image_engine || "",
    asset.engine || "",
    sidecar?.model || "",
    asset.filename || "",
  ]
    .join(" ")
    .toLowerCase();

  if (hint.includes("moss")) {
    if (targetImageTab === "charsheet") {
      return {
        engine: "base",
        warning:
          "Модель PornMaster Moss MIX_V2 не поддерживается в режиме «Создание карты персонажа» — выбрана базовая FLUX.2 Klein 9B.",
      };
    }
    if (installed.isMossInstalled) {
      return { engine: "moss_mix" };
    }
    return {
      engine: "base",
      warning:
        "Изображение создавалось на PornMaster Moss MIX_V2, но эта модель сейчас не установлена — выбрана базовая FLUX.2 Klein 9B.",
    };
  }

  if (hint.includes("qwen")) {
    if (installed.isQwen21Installed) {
      return { engine: "qwen_21" };
    }
    return {
      engine: "base",
      warning:
        "Изображение создавалось на Qwen Image 2.1 (NSFW), но эта модель сейчас не установлена — выбрана базовая FLUX.2 Klein 9B.",
    };
  }

  if (hint.includes("ideogram")) {
    if (targetImageTab === "charsheet") {
      return {
        engine: "base",
        warning:
          "Модель Ideogram 4.6 Dev не поддерживается в режиме «Создание карты персонажа» — выбрана базовая FLUX.2 Klein 9B.",
      };
    }
    if (installed.isIdeogram46Installed) {
      return { engine: "ideogram46" };
    }
    return {
      engine: "base",
      warning:
        "Изображение создавалось на Ideogram 4.6 Dev, но эта модель сейчас не установлена — выбрана базовая FLUX.2 Klein 9B.",
    };
  }

  // legacy fallback
  if (hint.includes("pornmaster")) {
    return {
      engine: "base",
      warning:
        "Устаревшая модель больше не используется — выбрана базовая FLUX.2 Klein 9B.",
    };
  }

  return { engine: "base" };
}

export function resolveImageResolutionFromDims(
  rawWidth: number,
  rawHeight: number,
  isDraft: boolean,
  isHiresAssetWithoutSidecar: boolean
): { aspectRatio: AspectRatio; customWidth: number; customHeight: number } | null {
  if (!Number.isFinite(rawWidth) || !Number.isFinite(rawHeight) || rawWidth < 64 || rawHeight < 64) {
    return null;
  }

  let width = rawWidth;
  let height = rawHeight;
  if (isHiresAssetWithoutSidecar && width * height > 2_500_000) {
    width = Math.round(width / 2);
    height = Math.round(height / 2);
  }

  const ratios = Object.keys(ASPECT_RESOLUTIONS) as AspectRatio[];

  if (isDraft) {
    for (const r of ratios) {
      const d = DRAFT_RESOLUTIONS[r];
      if (d.width === width && d.height === height) {
        const defOpt =
          ASPECT_RESOLUTIONS[r].find((o) => o.isDefault) || ASPECT_RESOLUTIONS[r][0];
        return {
          aspectRatio: r,
          customWidth: defOpt.width,
          customHeight: defOpt.height,
        };
      }
    }
  }

  for (const r of ratios) {
    const exact = ASPECT_RESOLUTIONS[r].find(
      (opt) => opt.width === width && opt.height === height
    );
    if (exact) {
      return {
        aspectRatio: r,
        customWidth: exact.width,
        customHeight: exact.height,
      };
    }
  }

  const targetAspect = width / height;
  let bestRatio: AspectRatio = "16:9";
  let bestDiff = Number.POSITIVE_INFINITY;
  for (const r of ratios) {
    const defOpt =
      ASPECT_RESOLUTIONS[r].find((o) => o.isDefault) || ASPECT_RESOLUTIONS[r][0];
    const diff = Math.abs(defOpt.width / defOpt.height - targetAspect);
    if (diff < bestDiff) {
      bestDiff = diff;
      bestRatio = r;
    }
  }

  const options = ASPECT_RESOLUTIONS[bestRatio];
  let bestOpt = options.find((o) => o.isDefault) || options[0];
  let bestAreaDiff = Number.POSITIVE_INFINITY;
  for (const opt of options) {
    const diff = Math.abs(opt.width * opt.height - width * height);
    if (diff < bestAreaDiff) {
      bestAreaDiff = diff;
      bestOpt = opt;
    }
  }

  return {
    aspectRatio: bestRatio,
    customWidth: bestOpt.width,
    customHeight: bestOpt.height,
  };
}

export function resolveVideoResolutionFromDims(
  width: number,
  height: number
): { videoAspectRatio: VideoAspectRatio; videoWidth: number; videoHeight: number } | null {
  if (!Number.isFinite(width) || !Number.isFinite(height) || width < 64 || height < 64) {
    return null;
  }

  const ratios = Object.keys(VIDEO_ASPECT_RESOLUTIONS) as VideoAspectRatio[];
  for (const r of ratios) {
    const exact = VIDEO_ASPECT_RESOLUTIONS[r].find(
      (opt) => opt.width === width && opt.height === height
    );
    if (exact) {
      return {
        videoAspectRatio: r,
        videoWidth: exact.width,
        videoHeight: exact.height,
      };
    }
  }

  const targetAspect = width / height;
  let bestRatio: VideoAspectRatio = "16:9";
  let bestDiff = Number.POSITIVE_INFINITY;
  for (const r of ratios) {
    const opt = VIDEO_ASPECT_RESOLUTIONS[r][0];
    const diff = Math.abs(opt.width / opt.height - targetAspect);
    if (diff < bestDiff) {
      bestDiff = diff;
      bestRatio = r;
    }
  }

  const options = VIDEO_ASPECT_RESOLUTIONS[bestRatio];
  let bestOpt = options[0];
  let bestAreaDiff = Number.POSITIVE_INFINITY;
  for (const opt of options) {
    const diff = Math.abs(opt.width * opt.height - width * height);
    if (diff < bestAreaDiff) {
      bestAreaDiff = diff;
      bestOpt = opt;
    }
  }

  return {
    videoAspectRatio: bestRatio,
    videoWidth: bestOpt.width,
    videoHeight: bestOpt.height,
  };
}

export function resolveRestoredLoras(
  asset: AssetRecord,
  sidecar: GenerationSidecarConfig | null,
  registryLoras: LoraRegistryItem[],
  targetSection: MainSection,
  targetEngine?: ImageBaseModel
): { loras: LoraItem[]; loraMode: LoRAMode } | null {
  const category = targetSection === "videos" ? "video" : "image";
  const byFilename = new Map<string, LoraRegistryItem>();
  for (const item of registryLoras) {
    if (item.category.toLowerCase() === category) {
      byFilename.set(item.filename.toLowerCase(), item);
    }
  }

  const targetFamily: "klein" | "moss" | "qwen21" | null =
    targetSection === "images" && targetEngine
      ? targetEngine === "moss_mix"
        ? "moss"
        : targetEngine === "qwen_21"
        ? "qwen21"
        : "klein"
      : null;

  const isCompatibleWithEngine = (filename: string): boolean => {
    if (!targetFamily) return true;
    const reg = byFilename.get(filename.toLowerCase());
    const bm = (reg?.base_model || "").toLowerCase();
    const fn = filename.toLowerCase();
    const loraFamily: "klein" | "moss" | "qwen21" =
      bm.includes("moss") || fn.includes("moss")
        ? "moss"
        : bm.includes("qwen") || fn.includes("qwen")
        ? "qwen21"
        : "klein";
    return loraFamily === targetFamily;
  };

  if (sidecar) {
    const entries = (sidecar.loras || []).filter(
      (entry) =>
        entry.filename &&
        entry.filename.toLowerCase() !== SYSTEM_MOSS_EDIT_LORA &&
        entry.filename.toLowerCase() !== SYSTEM_QWEN21_TURBO_LORA &&
        isCompatibleWithEngine(entry.filename)
    );
    if (entries.length === 0) {
      return { loras: [], loraMode: "auto" };
    }
    const restored: LoraItem[] = entries.map((entry) => {
      const reg = byFilename.get(entry.filename.toLowerCase());
      return {
        id: reg?.id || entry.filename,
        name: reg?.name || entry.filename.replace(/\.safetensors$/i, ""),
        filename: reg?.filename || entry.filename,
        weight: Number.isFinite(entry.weight) ? entry.weight : reg?.default_weight ?? 0.75,
        reason: "Восстановлено из истории генерации",
        recommendedRange: reg?.recommended_range,
        isAutoSelected: false,
      };
    });
    return { loras: restored, loraMode: "manual" };
  }

  if (asset.loras && asset.loras.length > 0) {
    const entries = asset.loras.filter(
      (f) =>
        f &&
        f.toLowerCase() !== SYSTEM_MOSS_EDIT_LORA &&
        f.toLowerCase() !== SYSTEM_QWEN21_TURBO_LORA &&
        isCompatibleWithEngine(f)
    );
    if (entries.length === 0) {
      return targetFamily ? { loras: [], loraMode: "auto" } : null;
    }
    const restored: LoraItem[] = entries.map((filename) => {
      const reg = byFilename.get(filename.toLowerCase());
      return {
        id: reg?.id || filename,
        name: reg?.name || filename.replace(/\.safetensors$/i, ""),
        filename: reg?.filename || filename,
        weight: reg?.default_weight ?? 0.75,
        reason: "Восстановлено из истории генерации",
        recommendedRange: reg?.recommended_range,
        isAutoSelected: false,
      };
    });
    return { loras: restored, loraMode: "manual" };
  }

  return null;
}

export function normalizeHiresUpscaleMode(
  raw: string | null | undefined,
  isSeedvr2Installed: boolean
): HiresUpscaleMode {
  if ((raw || "").toLowerCase() === "seedvr2" && isSeedvr2Installed) {
    return "seedvr2";
  }
  return "nomos";
}

export function normalizeVideoUpscaleMode(
  raw: string | null | undefined,
  installed: { isSeedvr2Installed: boolean; isRtxVsrInstalled: boolean }
): VideoUpscaleMode {
  const low = (raw || "").toLowerCase();
  if (low === "rtx_vsr" && installed.isRtxVsrInstalled) return "rtx_vsr";
  if (low === "quality" && installed.isSeedvr2Installed) return "quality";
  return "fast";
}

export function normalizeNagStrength(
  raw: string | null | undefined
): "soft" | "normal" | "strict" | undefined {
  const low = (raw || "").toLowerCase();
  if (low === "soft" || low === "normal" || low === "strict") {
    return low;
  }
  return undefined;
}

export function normalizeCharacterSheetLayout(raw: string | null | undefined): LayoutPreset | null {
  const low = (raw || "").toLowerCase();
  if (low === "basic_4" || low === "basic4") return "basic_4";
  if (low === "standard_5" || low === "standard5") return "standard_5";
  if (low === "head_6" || low === "head6") return "head_6";
  if (low === "outfit_4" || low === "outfit4") return "outfit_4";
  return null;
}

export function normalizeCharacterSheetClothing(
  raw: string | null | undefined
): ClothingMode | null {
  const low = (raw || "").toLowerCase();
  if (low === "clothed") return "clothed";
  if (low === "no_clothing") return "no_clothing";
  return null;
}

export function normalizeCharacterSheetStyle(raw: string | null | undefined): StylePreset | null {
  const low = (raw || "").toLowerCase();
  if (low === "reference" || low === "as_reference") return "reference";
  if (low === "photorealism" || low === "photorealistic") return "photorealism";
  if (low === "anime") return "anime";
  if (low === "3d" || low === "three_d" || low === "3d_render") return "3d";
  return null;
}

export function normalizeCharacterSheetGender(
  raw: string | null | undefined
): "auto" | "male" | "female" | "trans" | null {
  const low = (raw || "").toLowerCase();
  if (low === "auto" || low === "male" || low === "female" || low === "trans") {
    return low;
  }
  return null;
}

export function normalizeCharacterSheetBackground(
  raw: string | null | undefined
): CharacterSheetBackground | null {
  const low = (raw || "").toLowerCase();
  if (low === "white") return "white";
  if (low === "gray" || low === "grey") return "gray";
  return null;
}

export function normalizeRefSlotProcessMode(
  raw: string | null | undefined
): RefSlotProcessMode {
  const low = (raw || "").trim().toLowerCase();
  if (low === "clothes_only" || low === "clothes" || low === "outfit") return "clothes_only";
  if (low === "remove_bg" || low === "no_bg" || low === "nobg") return "remove_bg";
  return "as_is";
}
