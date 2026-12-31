export interface EtaStatRecord {
  avgWarmupMs: number;
  avgStepMs: number;
  avgTailMs: number;
  samples: number;
}

const STORAGE_KEY = "xaxix_generation_eta_stats_v1";

function readAllStats(): Record<string, EtaStatRecord> {
  try {
    const raw = window.localStorage.getItem(STORAGE_KEY);
    if (!raw) return {};
    const parsed = JSON.parse(raw);
    return parsed && typeof parsed === "object" ? parsed : {};
  } catch {
    return {};
  }
}

function writeAllStats(stats: Record<string, EtaStatRecord>): void {
  try {
    const keys = Object.keys(stats);
    if (keys.length > 48) {
      // Keep storage bounded
      const trimmed: Record<string, EtaStatRecord> = {};
      for (const k of keys.slice(-48)) {
        trimmed[k] = stats[k];
      }
      window.localStorage.setItem(STORAGE_KEY, JSON.stringify(trimmed));
      return;
    }
    window.localStorage.setItem(STORAGE_KEY, JSON.stringify(stats));
  } catch {
    // Ignore storage quota errors
  }
}

export function getEtaStats(key: string): EtaStatRecord | null {
  if (!key) return null;
  const all = readAllStats();
  return all[key] ?? null;
}

export function saveEtaSample(
  key: string,
  sample: { warmupMs?: number; stepMs?: number; tailMs?: number }
): void {
  if (!key) return;
  const all = readAllStats();
  const prev = all[key];
  const alpha = 0.4;
  const lerp = (oldVal: number, nextVal?: number) =>
    typeof nextVal === "number" && Number.isFinite(nextVal) && nextVal > 0
      ? oldVal > 0
        ? oldVal * (1 - alpha) + nextVal * alpha
        : nextVal
      : oldVal;

  const updated: EtaStatRecord = {
    avgWarmupMs: lerp(prev?.avgWarmupMs ?? 0, sample.warmupMs),
    avgStepMs: lerp(prev?.avgStepMs ?? 0, sample.stepMs),
    avgTailMs: lerp(prev?.avgTailMs ?? 0, sample.tailMs),
    samples: (prev?.samples ?? 0) + 1,
  };
  all[key] = updated;
  writeAllStats(all);
}

export function buildEtaKey(opts: {
  section: "images" | "videos";
  tab: string;
  width: number;
  height: number;
  durationSec?: number;
  draftMode?: boolean;
  upscaleKey?: string;
}): string {
  const mpBucket = Math.max(1, Math.round(((opts.width * opts.height) / 1_000_000) * 4)); // 0.25 MP buckets
  const modeTag = opts.draftMode ? "draft" : opts.upscaleKey || "base";
  if (opts.section === "videos") {
    return `video:${opts.tab}:mp${mpBucket}:d${opts.durationSec ?? 5}:${modeTag}`;
  }
  return `image:${opts.tab}:mp${mpBucket}:${modeTag}`;
}

export function formatDurationClock(ms: number): string {
  const totalSec = Math.max(0, Math.round(ms / 1000));
  const mins = Math.floor(totalSec / 60);
  const secs = totalSec % 60;
  return `${String(mins).padStart(2, "0")}:${String(secs).padStart(2, "0")}`;
}

export function formatDurationHuman(
  ms: number,
  lang: "ru" | "en",
  units?: { min: string; sec: string }
): string {
  const totalSec = Math.max(0, Math.round(ms / 1000));
  const mins = Math.floor(totalSec / 60);
  const secs = totalSec % 60;
  if (units) {
    return mins > 0 ? `${mins} ${units.min} ${secs} ${units.sec}` : `${secs} ${units.sec}`;
  }
  if (lang === "en") {
    return mins > 0 ? `${mins}m ${secs}s` : `${secs}s`;
  }
  return mins > 0 ? `${mins} ${"\u043c\u0438\u043d"} ${secs} ${"\u0441\u0435\u043a"}` : `${secs} ${"\u0441\u0435\u043a"}`;
}
