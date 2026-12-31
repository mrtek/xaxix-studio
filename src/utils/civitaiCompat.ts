import {
  getAvailableVideoResolutions,
  getDefaultVideoResolutionForAspect,
  getMaxVideoDurationForVram,
  snapMinimaxDuration,
  type AspectRatio,
  type ImageBaseModel,
} from "../types/prompt";
import {
  resolveImageResolutionFromDims,
  resolveVideoResolutionFromDims,
} from "./repeatPrompt";
import type { CivitaiFilterState, CivitaiModelFamily } from "../types/civitai";

export function imageBaseModelToCivitaiFamily(
  model?: ImageBaseModel | null
): CivitaiModelFamily {
  if (model === "qwen_21") return "qwen_21";
  if (model === "moss_mix") return "moss_mix";
  if (model === "ideogram46") return "ideogram46";
  if (model === "base") return "flux2_klein9b";
  return "qwen_21";
}

export function civitaiFamilyToImageBaseModel(
  family?: string | null
): ImageBaseModel | null {
  switch ((family ?? "").toLowerCase()) {
    case "qwen_21":
      return "qwen_21";
    case "flux2_klein9b":
      return "base";
    case "moss_mix":
      return "moss_mix";
    case "ideogram46":
      return "ideogram46";
    default:
      return null;
  }
}

export function getCivitaiFamilyLabel(family: string): string {
  switch (family) {
    case "qwen_21":
      return "Qwen Image 2.1";
    case "flux2_klein9b":
      return "FLUX.2 Klein 9B";
    case "moss_mix":
      return "MOSS Image";
    case "ideogram46":
      return "Ideogram 4.6";
    case "minimax_h3":
      return "MiniMax H3";
    case "all":
      return "Все модели";
    default:
      return family;
  }
}

export function createDefaultCivitaiFilters(
  mode: "txt2img" | "txt2vid",
  imageBaseModel: ImageBaseModel | undefined,
  hasApiKey: boolean
): CivitaiFilterState {
  const modelFamily: CivitaiModelFamily =
    mode === "txt2vid"
      ? "minimax_h3"
      : imageBaseModelToCivitaiFamily(imageBaseModel);
  return {
    modelFamily,
    host: mode === "txt2vid" ? "civitai.red" : hasApiKey ? "civitai.red" : "civitai.com",
    browsingLevel: hasApiKey ? 3 : 1,
    sort: "Most Reactions",
    period: "AllTime",
    query: "",
    onlyWithPrompt: true,
    onlyComfyui: false,
  };
}

export function isNegativePromptEffective(
  mode: "txt2img" | "txt2vid",
  imageBaseModel?: ImageBaseModel,
  qwenQualityMode?: string
): boolean {
  if (mode === "txt2vid") return false;
  if (imageBaseModel === "ideogram46") return false;
  if (imageBaseModel === "qwen_21" && qwenQualityMode !== "quality") return false;
  return true;
}

export function resolveCivitaiImageRatio(
  width: number,
  height: number
): { aspectRatio: AspectRatio; width: number; height: number } | null {
  if (!width || !height || width < 64 || height < 64) return null;
  const resolved = resolveImageResolutionFromDims(width, height, false, false);
  if (!resolved) return null;
  return {
    aspectRatio: resolved.aspectRatio,
    width: resolved.customWidth,
    height: resolved.customHeight,
  };
}

export function resolveCivitaiVideoRatio(
  width: number,
  height: number,
  vramGb?: number
): { aspectRatio: AspectRatio; width: number; height: number } | null {
  if (!width || !height || width < 64 || height < 64) return null;
  const raw = resolveVideoResolutionFromDims(width, height);
  if (!raw) return null;
  const avail = getAvailableVideoResolutions(raw.videoAspectRatio, vramGb);
  const exact = avail.find(
    (r) => r.width === raw.videoWidth && r.height === raw.videoHeight
  );
  if (exact) {
    return {
      aspectRatio: raw.videoAspectRatio,
      width: exact.width,
      height: exact.height,
    };
  }
  const fallback = getDefaultVideoResolutionForAspect(
    raw.videoAspectRatio,
    vramGb
  );
  return {
    aspectRatio: raw.videoAspectRatio,
    width: fallback.width,
    height: fallback.height,
  };
}

export function resolveCivitaiVideoDuration(
  durationSec: number | null | undefined,
  vramGb?: number
): number | null {
  if (!durationSec || !Number.isFinite(durationSec) || durationSec <= 0) {
    return null;
  }
  const maxDur = getMaxVideoDurationForVram(vramGb);
  const clamped = Math.max(1, Math.min(maxDur, durationSec));
  return snapMinimaxDuration(clamped).exactSec;
}
