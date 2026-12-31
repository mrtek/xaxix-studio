import type { CivitaiFilterState, CivitaiPromptCard } from "../types/civitai";

export interface CivitaiTabSessionCache {
  filters: CivitaiFilterState;
  items: CivitaiPromptCard[];
  nextCursor: string | null;
  selectedId: number | null;
  ruTranslations: Record<number, string>;
}

const sessionCache: Partial<Record<"txt2img" | "txt2vid", CivitaiTabSessionCache>> = {};

export function getCivitaiSessionCache(
  mode: "txt2img" | "txt2vid"
): CivitaiTabSessionCache | null {
  return sessionCache[mode] ?? null;
}

export function saveCivitaiSessionCache(
  mode: "txt2img" | "txt2vid",
  entry: CivitaiTabSessionCache
): void {
  sessionCache[mode] = entry;
}

export function clearCivitaiSessionCache(mode?: "txt2img" | "txt2vid"): void {
  if (mode) {
    delete sessionCache[mode];
  } else {
    delete sessionCache.txt2img;
    delete sessionCache.txt2vid;
  }
}
