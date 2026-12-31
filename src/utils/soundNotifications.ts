const SOUND_ENABLED_KEY = "xaxix_sound_enabled";
const SOUND_VOLUME_KEY = "xaxix_sound_volume";

let sharedCtx: AudioContext | null = null;

function getAudioContext(): AudioContext | null {
  try {
    if (typeof window === "undefined") return null;
    const AudioCtx =
      window.AudioContext ||
      (window as unknown as { webkitAudioContext?: typeof AudioContext })
        .webkitAudioContext;
    if (!AudioCtx) return null;
    if (!sharedCtx) {
      sharedCtx = new AudioCtx();
    }
    if (sharedCtx.state === "suspended") {
      void sharedCtx.resume().catch(() => {});
    }
    return sharedCtx;
  } catch {
    return null;
  }
}

export function getSoundSettings(): { enabled: boolean; volume: number } {
  try {
    const rawEnabled = localStorage.getItem(SOUND_ENABLED_KEY);
    const enabled = rawEnabled === null ? true : rawEnabled === "true";
    const rawVol = localStorage.getItem(SOUND_VOLUME_KEY);
    const parsedVol = rawVol === null ? 0.5 : parseFloat(rawVol);
    const volume = Number.isFinite(parsedVol)
      ? Math.min(1, Math.max(0.05, parsedVol))
      : 0.5;
    return { enabled, volume };
  } catch {
    return { enabled: true, volume: 0.5 };
  }
}

export function setSoundEnabled(enabled: boolean): void {
  try {
    localStorage.setItem(SOUND_ENABLED_KEY, enabled ? "true" : "false");
  } catch {
    // ignore storage errors
  }
}

export function setSoundVolume(volume: number): void {
  try {
    const clamped = Math.min(1, Math.max(0.05, volume));
    localStorage.setItem(SOUND_VOLUME_KEY, clamped.toFixed(2));
  } catch {
    // ignore storage errors
  }
}

interface ToneSpec {
  freq: number;
  startOffset: number;
  duration: number;
  gainScale?: number;
  type?: OscillatorType;
}

function playToneSequence(tones: ToneSpec[], force = false): void {
  const { enabled, volume } = getSoundSettings();
  if (!force && !enabled) return;
  const ctx = getAudioContext();
  if (!ctx) return;

  try {
    const now = ctx.currentTime + 0.01;
    const baseGain = Math.min(1, Math.max(0.05, volume)) * 0.24;

    for (const tone of tones) {
      const osc = ctx.createOscillator();
      const gain = ctx.createGain();
      osc.type = tone.type ?? "sine";
      osc.frequency.setValueAtTime(tone.freq, now + tone.startOffset);

      const peak = baseGain * (tone.gainScale ?? 1);
      const t0 = now + tone.startOffset;
      const tAttack = t0 + 0.018;
      const tEnd = t0 + tone.duration;

      gain.gain.setValueAtTime(0.0001, t0);
      gain.gain.exponentialRampToValueAtTime(Math.max(0.0002, peak), tAttack);
      gain.gain.exponentialRampToValueAtTime(0.0001, tEnd);

      osc.connect(gain);
      gain.connect(ctx.destination);
      osc.start(t0);
      osc.stop(tEnd + 0.02);
    }
  } catch {
    // safely ignore audio playback errors
  }
}

/**
 * Light two-note chime played when prompt enhancement / smart preset finishes.
 * E5 (659 Hz) -> B5 (988 Hz), ~260 ms total.
 */
export function playPromptReadySound(force = false): void {
  playToneSequence(
    [
      { freq: 659.25, startOffset: 0, duration: 0.16, gainScale: 0.9, type: "sine" },
      { freq: 987.77, startOffset: 0.095, duration: 0.24, gainScale: 0.75, type: "sine" },
    ],
    force
  );
}

/**
 * Warm major-chord arpeggio played when image/video generation completes.
 * C5 (523 Hz) -> E5 (659 Hz) -> G5 (784 Hz) -> C6 (1046 Hz), ~550 ms total.
 */
export function playGenerationCompleteSound(force = false): void {
  playToneSequence(
    [
      { freq: 523.25, startOffset: 0, duration: 0.34, gainScale: 0.85, type: "triangle" },
      { freq: 659.25, startOffset: 0.085, duration: 0.36, gainScale: 0.8, type: "sine" },
      { freq: 783.99, startOffset: 0.17, duration: 0.38, gainScale: 0.75, type: "sine" },
      { freq: 1046.5, startOffset: 0.255, duration: 0.42, gainScale: 0.65, type: "sine" },
    ],
    force
  );
}
