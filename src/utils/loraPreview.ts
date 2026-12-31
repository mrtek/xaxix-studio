import { convertFileSrc } from "@tauri-apps/api/core";
import { isTauri } from "./tauri";

export type ImageLoraFamily = "moss" | "qwen21" | "ideogram46" | "klein9b";

export function resolveLoraPreviewSrc(path?: string | null): string | null {
  if (!path) return null;
  if (/^(https?:|data:|blob:|asset:|http:\/\/asset\.localhost)/i.test(path)) {
    // Civitai /original=true/ .mp4 files may use HEVC/10-bit/non-faststart codecs that render black in WebView2.
    // Request Civitai CDN's web-safe H.264 (avc1) transcoded stream instead.
    if (
      /image\.civitai\.com/i.test(path) &&
      path.includes("/original=true/") &&
      /\.(mp4|webm)(\?.*)?$/i.test(path)
    ) {
      return path.replace("/original=true/", "/transcode=true,width=450,optimized=true/");
    }
    return path;
  }
  return isTauri() ? convertFileSrc(path) : path;
}

export function isVideoPreviewSrc(src?: string | null): boolean {
  if (!src) return false;
  return /\.(mp4|webm)(\?.*)?$/i.test(src);
}

export function classifyImageLoraFamily(item: {
  base_model?: string;
  filename?: string;
}): ImageLoraFamily {
  const bm = (item.base_model || "").toLowerCase();
  const fn = (item.filename || "").toLowerCase();
  if (bm.includes("ideogram") || fn.includes("ideogram")) return "ideogram46";
  if (bm.includes("moss") || fn.includes("moss")) return "moss";
  if (bm.includes("qwen") || fn.includes("qwen")) return "qwen21";
  return "klein9b";
}

const CYRILLIC_CHAR_RE = /[\u0400-\u04FF]/;
const LEGACY_CIVITAI_IMPORT_DESC_RU =
  "\u0414\u043e\u0431\u0430\u0432\u043b\u0435\u043d\u0430 \u0438\u0437 \u0431\u0438\u0431\u043b\u0438\u043e\u0442\u0435\u043a\u0438 \u043f\u0440\u043e\u043c\u043f\u0442\u043e\u0432 Civitai.";

export function formatLoraDisplayName(name: string, isRu: boolean): string {
  if (isRu || !name) return name;
  const cleaned = name.replace(/\s*\([^()]*[\u0400-\u04FF][^()]*\)\s*$/, "").trim();
  return cleaned || name;
}

export function formatLoraDescription(
  desc: string | null | undefined,
  descEn: string | null | undefined,
  isRu: boolean
): string {
  if (isRu) return (desc || "").trim();
  const en = (descEn || "").trim();
  if (en) return en;
  const raw = (desc || "").trim();
  if (!raw) return "";
  if (raw === LEGACY_CIVITAI_IMPORT_DESC_RU) {
    return "Added from Civitai Prompt Library.";
  }
  return CYRILLIC_CHAR_RE.test(raw) ? "" : raw;
}

export function filterLoraTagsForLocale(
  tags: string[] | undefined,
  isRu: boolean
): string[] {
  if (!tags || tags.length === 0) return [];
  if (isRu) return tags;
  return tags.filter((tag) => !CYRILLIC_CHAR_RE.test(tag));
}
