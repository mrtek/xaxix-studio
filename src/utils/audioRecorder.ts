/**
 * Pure TypeScript microphone recorder producing a 16 kHz mono PCM16 WAV (base64)
 * ready for local Whisper large-v3-turbo transcription in Rust.
 * Includes adaptive RMS-based Voice Activity Detection (VAD) for automatic stop
 * after silence while still supporting immediate manual stop/cancel.
 */

export interface RecordedWavResult {
  wavBase64: string;
  durationSec: number;
  hasSpeech: boolean;
}

export interface AudioRecorderHandle {
  stop: () => Promise<RecordedWavResult>;
  cancel: () => void;
}

export type MicAutoStopReason = "silence" | "no_speech";

export interface StartMicRecorderOptions {
  /** Silence duration after speech ends before auto-stopping (ms). Default: 2000. */
  silenceStopMs?: number;
  /** Cancel automatically if no speech starts within this timeout (ms). Default: 7000. */
  noSpeechTimeoutMs?: number;
  /** Minimum cumulative speech duration (ms) before silence stop can trigger. Default: 250. */
  minSpeechMs?: number;
  /** Live audio level callback (normalized 0..1) and speaking flag. */
  onLevel?: (level01: number, isSpeaking: boolean) => void;
  /** Called once when VAD decides recording should auto-stop. */
  onAutoStop?: (reason: MicAutoStopReason) => void;
}

const TARGET_SAMPLE_RATE = 16000;

function resampleLinear(input: Float32Array, fromRate: number, toRate: number): Float32Array {
  if (fromRate === toRate || input.length === 0) return input;
  const ratio = fromRate / toRate;
  const outLength = Math.max(1, Math.round(input.length / ratio));
  const out = new Float32Array(outLength);
  for (let i = 0; i < outLength; i++) {
    const pos = i * ratio;
    const idx = Math.floor(pos);
    const frac = pos - idx;
    const s0 = input[idx] ?? 0;
    const s1 = input[Math.min(idx + 1, input.length - 1)] ?? s0;
    out[i] = s0 + (s1 - s0) * frac;
  }
  return out;
}

function encodePcm16Wav(samples: Float32Array, sampleRate: number): ArrayBuffer {
  const numBytes = samples.length * 2;
  const buffer = new ArrayBuffer(44 + numBytes);
  const view = new DataView(buffer);

  const writeString = (offset: number, str: string) => {
    for (let i = 0; i < str.length; i++) {
      view.setUint8(offset + i, str.charCodeAt(i));
    }
  };

  writeString(0, "RIFF");
  view.setUint32(4, 36 + numBytes, true);
  writeString(8, "WAVE");
  writeString(12, "fmt ");
  view.setUint32(16, 16, true); // PCM chunk size
  view.setUint16(20, 1, true); // PCM format
  view.setUint16(22, 1, true); // Mono
  view.setUint32(24, sampleRate, true);
  view.setUint32(28, sampleRate * 2, true); // Byte rate
  view.setUint16(32, 2, true); // Block align
  view.setUint16(34, 16, true); // Bits per sample
  writeString(36, "data");
  view.setUint32(40, numBytes, true);

  let offset = 44;
  for (let i = 0; i < samples.length; i++, offset += 2) {
    const s = Math.max(-1, Math.min(1, samples[i]));
    view.setInt16(offset, s < 0 ? s * 0x8000 : s * 0x7fff, true);
  }
  return buffer;
}

function arrayBufferToBase64(buffer: ArrayBuffer): string {
  const bytes = new Uint8Array(buffer);
  let binary = "";
  const chunkSize = 0x8000;
  for (let i = 0; i < bytes.length; i += chunkSize) {
    const slice = bytes.subarray(i, i + chunkSize);
    binary += String.fromCharCode(...slice);
  }
  return btoa(binary);
}

export async function startMicRecorder(
  options: StartMicRecorderOptions = {}
): Promise<AudioRecorderHandle> {
  if (!navigator.mediaDevices || !navigator.mediaDevices.getUserMedia) {
    throw new Error("Microphone API is unavailable in this environment.");
  }

  const silenceStopMs = options.silenceStopMs ?? 2000;
  const noSpeechTimeoutMs = options.noSpeechTimeoutMs ?? 7000;
  const minSpeechMs = options.minSpeechMs ?? 250;

  const stream = await navigator.mediaDevices.getUserMedia({
    audio: {
      channelCount: 1,
      echoCancellation: true,
      noiseSuppression: true,
      autoGainControl: true,
    },
  });

  const AudioCtx =
    window.AudioContext ||
    (window as unknown as { webkitAudioContext: typeof AudioContext }).webkitAudioContext;
  const audioCtx = new AudioCtx();
  const source = audioCtx.createMediaStreamSource(stream);
  const processor = audioCtx.createScriptProcessor(4096, 1, 1);

  const chunks: Float32Array[] = [];
  let totalSamples = 0;
  const startedAt = performance.now();

  // Adaptive VAD state
  let noiseSamples = 0;
  let noiseSum = 0;
  let noiseFloor = 0.005;
  let calibrated = false;
  let speechMs = 0;
  let hasSpeech = false;
  let lastSpeechAt = 0;
  let lastSpeechSampleIdx = 0;
  let autoStopped = false;
  let closed = false;
  let stopPromise: Promise<RecordedWavResult> | null = null;

  processor.onaudioprocess = (event: AudioProcessingEvent) => {
    if (closed) return;
    const channelData = event.inputBuffer.getChannelData(0);
    const copy = new Float32Array(channelData.length);
    copy.set(channelData);
    chunks.push(copy);

    // Compute frame RMS
    let sumSq = 0;
    for (let i = 0; i < copy.length; i++) {
      sumSq += copy[i] * copy[i];
    }
    const rms = Math.sqrt(sumSq / Math.max(1, copy.length));
    const sampleRate = audioCtx.sampleRate || 48000;
    const frameMs = (copy.length / sampleRate) * 1000;
    const now = performance.now();
    const elapsedMs = now - startedAt;

    // Calibrate ambient room/fan noise floor during the first ~300 ms
    if (!calibrated) {
      noiseSum += rms;
      noiseSamples += 1;
      if (elapsedMs >= 300) {
        noiseFloor = Math.min(0.03, noiseSum / Math.max(1, noiseSamples));
        calibrated = true;
      }
    }

    const threshold = Math.max(0.014, noiseFloor * 2.4);
    const isSpeaking = rms >= threshold;

    if (isSpeaking) {
      speechMs += frameMs;
      lastSpeechAt = now;
      lastSpeechSampleIdx = totalSamples + copy.length;
      if (speechMs >= minSpeechMs) {
        hasSpeech = true;
      }
    }

    totalSamples += copy.length;

    // Emit normalized visual level (0..1)
    if (options.onLevel) {
      const level01 = Math.max(0, Math.min(1, (rms - noiseFloor * 0.5) / 0.08));
      options.onLevel(level01, isSpeaking);
    }

    if (!autoStopped && options.onAutoStop) {
      if (hasSpeech && now - lastSpeechAt >= silenceStopMs) {
        autoStopped = true;
        options.onAutoStop("silence");
      } else if (!hasSpeech && elapsedMs >= noSpeechTimeoutMs) {
        autoStopped = true;
        options.onAutoStop("no_speech");
      }
    }
  };

  source.connect(processor);
  processor.connect(audioCtx.destination);

  const cleanup = async () => {
    if (closed) return;
    closed = true;
    processor.disconnect();
    source.disconnect();
    stream.getTracks().forEach((t) => t.stop());
    try {
      await audioCtx.close();
    } catch {
      // ignore close errors
    }
  };

  return {
    stop: async (): Promise<RecordedWavResult> => {
      if (stopPromise) return stopPromise;
      stopPromise = (async () => {
        const sampleRate = audioCtx.sampleRate || 48000;
        await cleanup();
        const merged = new Float32Array(totalSamples);
        let offset = 0;
        for (const c of chunks) {
          merged.set(c, offset);
          offset += c.length;
        }
        // Trim trailing silence beyond last speech + 0.4s padding for faster Whisper inference
        let trimmed = merged;
        if (hasSpeech && lastSpeechSampleIdx > 0) {
          const keepEnd = Math.min(
            merged.length,
            Math.round(lastSpeechSampleIdx + sampleRate * 0.4)
          );
          if (keepEnd > 0 && keepEnd < merged.length) {
            trimmed = merged.subarray(0, keepEnd);
          }
        }
        const resampled = resampleLinear(trimmed, sampleRate, TARGET_SAMPLE_RATE);
        const wavBuffer = encodePcm16Wav(resampled, TARGET_SAMPLE_RATE);
        return {
          wavBase64: arrayBufferToBase64(wavBuffer),
          durationSec: Math.max(0.1, (performance.now() - startedAt) / 1000),
          hasSpeech,
        };
      })();
      return stopPromise;
    },
    cancel: () => {
      autoStopped = true;
      void cleanup();
    },
  };
}
