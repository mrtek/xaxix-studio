import fs from "node:fs";
import fsp from "node:fs/promises";
import path from "node:path";
import zlib from "node:zlib";
import { spawnSync } from "node:child_process";
import { fileURLToPath } from "node:url";
import { buildTinyPngBuffer } from "./mock_comfy.mjs";

const __dirname = path.dirname(fileURLToPath(import.meta.url));
const SUITE_ROOT = path.resolve(__dirname, "..");
const REPO_ROOT = path.resolve(SUITE_ROOT, "..", "..");
const EXAMPLE_REGISTRY_PATH = path.join(REPO_ROOT, "resources", "loras_registry.example.json");

function crc32(buf) {
  let c = 0xffffffff;
  for (let i = 0; i < buf.length; i++) {
    c ^= buf[i];
    for (let k = 0; k < 8; k++) {
      c = (c >>> 1) ^ (0xedb88320 & -(c & 1));
    }
  }
  return (c ^ 0xffffffff) >>> 0;
}

export async function createValidPng(filePath, { width = 64, height = 64, rgb = [255, 163, 26] } = {}) {
  await fsp.mkdir(path.dirname(filePath), { recursive: true });
  const buf = buildTinyPngBuffer(width, height, rgb);
  await fsp.writeFile(filePath, buf);
  return filePath;
}

export async function createValidWav(
  filePath,
  { durationSec = 1.0, sampleRate = 16000, channels = 1, freqHz = 440 } = {},
) {
  await fsp.mkdir(path.dirname(filePath), { recursive: true });
  const numSamples = Math.max(1, Math.floor(durationSec * sampleRate));
  const bitsPerSample = 16;
  const blockAlign = (channels * bitsPerSample) / 8;
  const byteRate = sampleRate * blockAlign;
  const dataSize = numSamples * blockAlign;

  const buf = Buffer.alloc(44 + dataSize);
  buf.write("RIFF", 0, "ascii");
  buf.writeUInt32LE(36 + dataSize, 4);
  buf.write("WAVE", 8, "ascii");
  buf.write("fmt ", 12, "ascii");
  buf.writeUInt32LE(16, 16); // PCM chunk size
  buf.writeUInt16LE(1, 20); // PCM format
  buf.writeUInt16LE(channels, 22);
  buf.writeUInt32LE(sampleRate, 24);
  buf.writeUInt32LE(byteRate, 28);
  buf.writeUInt16LE(blockAlign, 32);
  buf.writeUInt16LE(bitsPerSample, 34);
  buf.write("data", 36, "ascii");
  buf.writeUInt32LE(dataSize, 40);

  for (let i = 0; i < numSamples; i++) {
    const sample = Math.round(Math.sin((2 * Math.PI * freqHz * i) / sampleRate) * 12000);
    for (let ch = 0; ch < channels; ch++) {
      buf.writeInt16LE(sample, 44 + (i * channels + ch) * 2);
    }
  }
  await fsp.writeFile(filePath, buf);
  return filePath;
}

export async function createValidMp4(
  filePath,
  { durationSec = 1.0, width = 128, height = 128, fps = 25, withAudio = true } = {},
) {
  await fsp.mkdir(path.dirname(filePath), { recursive: true });
  const args = [
    "-y",
    "-f",
    "lavfi",
    "-i",
    `color=c=#FFA31A:s=${width}x${height}:r=${fps}:d=${durationSec}`,
  ];
  if (withAudio) {
    args.push("-f", "lavfi", "-i", `sine=frequency=440:sample_rate=32000:duration=${durationSec}`);
  }
  args.push("-c:v", "libx264", "-pix_fmt", "yuv420p");
  if (withAudio) {
    args.push("-c:a", "aac", "-shortest");
  }
  args.push(filePath);

  const res = spawnSync("ffmpeg", args, {
    stdio: "pipe",
    windowsHide: true,
    timeout: 20000,
  });

  if (res.status !== 0) {
    throw new Error(
      `ffmpeg failed creating ${filePath} (code=${res.status}): ${res.stderr?.toString("utf8") || ""}`,
    );
  }
  return filePath;
}

export async function createZipArchive(filePath, entries) {
  await fsp.mkdir(path.dirname(filePath), { recursive: true });
  const localParts = [];
  const centralParts = [];
  let offset = 0;

  for (const entry of entries) {
    const nameBuf = Buffer.from(entry.name, "utf8");
    const rawData = Buffer.isBuffer(entry.content)
      ? entry.content
      : Buffer.from(String(entry.content), "utf8");
    const compData = zlib.deflateRawSync(rawData);
    const crc = crc32(rawData);

    const localHeader = Buffer.alloc(30);
    localHeader.writeUInt32LE(0x04034b50, 0);
    localHeader.writeUInt16LE(20, 4); // version needed
    localHeader.writeUInt16LE(0x0800, 6); // UTF-8
    localHeader.writeUInt16LE(8, 8); // deflate
    localHeader.writeUInt16LE(0, 10);
    localHeader.writeUInt16LE(0, 12);
    localHeader.writeUInt32LE(crc, 14);
    localHeader.writeUInt32LE(compData.length, 18);
    localHeader.writeUInt32LE(rawData.length, 22);
    localHeader.writeUInt16LE(nameBuf.length, 26);
    localHeader.writeUInt16LE(0, 28);

    localParts.push(localHeader, nameBuf, compData);

    const centralHeader = Buffer.alloc(46);
    centralHeader.writeUInt32LE(0x02014b50, 0);
    centralHeader.writeUInt16LE(20, 4);
    centralHeader.writeUInt16LE(20, 6);
    centralHeader.writeUInt16LE(0x0800, 8);
    centralHeader.writeUInt16LE(8, 10);
    centralHeader.writeUInt16LE(0, 12);
    centralHeader.writeUInt16LE(0, 14);
    centralHeader.writeUInt32LE(crc, 16);
    centralHeader.writeUInt32LE(compData.length, 20);
    centralHeader.writeUInt32LE(rawData.length, 24);
    centralHeader.writeUInt16LE(nameBuf.length, 28);
    centralHeader.writeUInt16LE(0, 30);
    centralHeader.writeUInt16LE(0, 32);
    centralHeader.writeUInt16LE(0, 34);
    centralHeader.writeUInt16LE(0, 36);
    centralHeader.writeUInt32LE(0, 38);
    centralHeader.writeUInt32LE(offset, 42);

    centralParts.push(centralHeader, nameBuf);
    offset += 30 + nameBuf.length + compData.length;
  }

  const centralSize = centralParts.reduce((s, b) => s + b.length, 0);
  const eocd = Buffer.alloc(22);
  eocd.writeUInt32LE(0x06054b50, 0);
  eocd.writeUInt16LE(0, 4);
  eocd.writeUInt16LE(0, 6);
  eocd.writeUInt16LE(entries.length, 8);
  eocd.writeUInt16LE(entries.length, 10);
  eocd.writeUInt32LE(centralSize, 12);
  eocd.writeUInt32LE(offset, 16);
  eocd.writeUInt16LE(0, 20);

  await fsp.writeFile(filePath, Buffer.concat([...localParts, ...centralParts, eocd]));
  return filePath;
}

export async function createCorruptFile(filePath, bytes = "CORRUPT_NOT_VALID_FORMAT") {
  await fsp.mkdir(path.dirname(filePath), { recursive: true });
  await fsp.writeFile(filePath, Buffer.isBuffer(bytes) ? bytes : Buffer.from(bytes, "utf8"));
  return filePath;
}

export async function createTempWorkspace(options = {}) {
  const runId =
    options.runId || `run_${Date.now()}_${Math.random().toString(36).slice(2, 8)}`;
  const rootDir = path.join(SUITE_ROOT, ".tmp", runId);
  const workspacePath = path.join(rootDir, "XAXiX_Workspace");
  const fixturesDir = path.join(rootDir, "fixtures");

  const dirs = [
    "config",
    "loras",
    "outputs/images",
    "outputs/videos",
    "outputs/audio",
    "outputs/imports",
    "projects",
    "skills",
    "models/llm",
    "models/diffusion_models",
    "models/clip",
    "models/vae",
    "models/upscale_models",
    "models/minimax",
    "llama_cpp",
    "comfyui/python_embeded",
    "comfyui/ComfyUI/custom_nodes",
    "bin",
  ];

  await Promise.all(dirs.map((d) => fsp.mkdir(path.join(workspacePath, d), { recursive: true })));
  await fsp.mkdir(fixturesDir, { recursive: true });

  const now = new Date().toISOString().replace(/\.\d{3}Z$/, "Z");
  const configObj = {
    workspace_path: workspacePath,
    hardware_preset_id: options.presetId || "nvidia_rtx50_16gb",
    comfy_port: options.comfyPort || 8188,
    llama_port: options.llamaPort || 8189,
    installed_components: options.installedComponents || [],
    has_photo_stack: options.hasPhotoStack ?? true,
    has_video_stack: options.hasVideoStack ?? true,
    is_installed: options.isInstalled ?? true,
    civitai_api_key: options.civitaiApiKey ?? null,
    created_at: now,
    updated_at: now,
  };

  // Write config/settings.json (used by downloader::load_workspace_config) AND config/workspace_config.json
  const configText = JSON.stringify(configObj, null, 2);
  await fsp.writeFile(path.join(workspacePath, "config", "settings.json"), configText, "utf8");
  await fsp.writeFile(path.join(workspacePath, "config", "workspace_config.json"), configText, "utf8");

  // Seed config/loras_registry.json from resources/loras_registry.example.json (with optional filter)
  let registry = { schema_version: 1, updated_at: "2026-11-23", loras: [] };
  if (fs.existsSync(EXAMPLE_REGISTRY_PATH)) {
    registry = JSON.parse(await fsp.readFile(EXAMPLE_REGISTRY_PATH, "utf8"));
  }
  if (typeof options.loraFilter === "function") {
    registry.loras = registry.loras.filter(options.loraFilter);
  }
  if (Array.isArray(options.extraLoras)) {
    registry.loras.push(...options.extraLoras);
  }
  await fsp.writeFile(
    path.join(workspacePath, "config", "loras_registry.json"),
    JSON.stringify(registry, null, 2),
    "utf8",
  );

  // Create dummy .safetensors files in loras/
  const installedFiles = new Set(options.installedLoras || []);
  if (options.installAlwaysOnLoras) {
    for (const item of registry.loras) {
      if (item.always_on) installedFiles.add(item.filename);
    }
  }
  for (const fname of installedFiles) {
    const target = path.join(workspacePath, "loras", fname);
    await fsp.writeFile(target, Buffer.from("SAFETENSORS_E2E_MOCK"));
  }

  return {
    runId,
    rootDir,
    workspacePath,
    fixturesDir,
    config: configObj,

    async updateConfig(patch) {
      Object.assign(configObj, patch, { updated_at: new Date().toISOString().replace(/\.\d{3}Z$/, "Z") });
      const nextText = JSON.stringify(configObj, null, 2);
      await fsp.writeFile(path.join(workspacePath, "config", "settings.json"), nextText, "utf8");
      await fsp.writeFile(path.join(workspacePath, "config", "workspace_config.json"), nextText, "utf8");
      return configObj;
    },

    async installDummyLora(filename) {
      const target = path.join(workspacePath, "loras", filename);
      await fsp.writeFile(target, Buffer.from("SAFETENSORS_E2E_MOCK"));
      return target;
    },

    async createPng(name = "sample.png", opts) {
      return createValidPng(path.join(fixturesDir, name), opts);
    },

    async createWav(name = "sample.wav", opts) {
      return createValidWav(path.join(fixturesDir, name), opts);
    },

    async createMp4(name = "sample.mp4", opts) {
      return createValidMp4(path.join(fixturesDir, name), opts);
    },

    async createZip(name = "archive.zip", entries) {
      return createZipArchive(path.join(fixturesDir, name), entries);
    },

    async createCorrupt(name, bytes) {
      return createCorruptFile(path.join(fixturesDir, name), bytes);
    },

    async cleanup() {
      await fsp.rm(rootDir, { recursive: true, force: true });
    },
  };
}

export async function withWorkspace(fn, options = {}) {
  const ws = await createTempWorkspace(options);
  try {
    return await fn(ws);
  } finally {
    await ws.cleanup();
  }
}

export async function cleanupAllTempWorkspaces() {
  const tmpBase = path.join(SUITE_ROOT, ".tmp");
  await fsp.rm(tmpBase, { recursive: true, force: true }).catch(() => {});
}
