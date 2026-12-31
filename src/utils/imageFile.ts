export const MAX_IMAGE_FILE_BYTES = 25 * 1024 * 1024; // 25 MB

const ALLOWED_IMAGE_EXTENSIONS = /\.(png|jpe?g|webp|gif|bmp)$/i;
const ALLOWED_IMAGE_MIMES = new Set([
  "image/png",
  "image/jpeg",
  "image/jpg",
  "image/webp",
  "image/gif",
  "image/bmp",
]);

/**
 * Validates that a picked or dropped file is a non-empty raster image within size limits.
 * Returns a Russian error message if invalid, or null if valid.
 */
export function validateImageFile(file: File): string | null {
  if (file.size <= 0) {
    return `Файл «${file.name}» пуст (0 байт) и не может быть использован.`;
  }

  if (file.size > MAX_IMAGE_FILE_BYTES) {
    return `Файл «${file.name}» превышает максимальный размер 25 МБ.`;
  }

  const mime = (file.type || "").toLowerCase().trim();
  if (mime) {
    if (mime === "image/svg+xml" || !ALLOWED_IMAGE_MIMES.has(mime)) {
      return `Файл «${file.name}» не является поддерживаемым изображением (допустимы PNG, JPG, WebP, GIF, BMP).`;
    }
  } else if (!ALLOWED_IMAGE_EXTENSIONS.test(file.name)) {
    return `Файл «${file.name}» не является поддерживаемым изображением (допустимы PNG, JPG, WebP, GIF, BMP).`;
  }

  return null;
}

/**
 * Reads a validated image File into a base64 `data:image/...;base64,...` URI.
 */
export function readImageFileAsDataUrl(file: File): Promise<string> {
  const err = validateImageFile(file);
  if (err) {
    return Promise.reject(new Error(err));
  }

  return new Promise<string>((resolve, reject) => {
    const reader = new FileReader();
    reader.onload = () => {
      const result = reader.result;
      if (
        typeof result === "string" &&
        result.startsWith("data:image/") &&
        result.includes(";base64,") &&
        (result.split(",")[1]?.length ?? 0) > 0
      ) {
        resolve(result);
      } else {
        reject(new Error(`Не удалось прочитать содержимое изображения «${file.name}».`));
      }
    };
    reader.onerror = () => {
      reject(new Error(`Ошибка чтения файла «${file.name}».`));
    };
    reader.readAsDataURL(file);
  });
}

/**
 * Reads multiple image files up to `maxCount` into base64 data URIs,
 * collecting per-file Russian validation errors without failing valid entries.
 */
export async function readImageFilesAsDataUrls(
  files: FileList | File[],
  maxCount = 9
): Promise<{ urls: string[]; errors: string[] }> {
  const list = Array.from(files);
  const urls: string[] = [];
  const errors: string[] = [];

  for (const file of list) {
    if (urls.length >= maxCount) {
      break;
    }
    try {
      const dataUrl = await readImageFileAsDataUrl(file);
      urls.push(dataUrl);
    } catch (e) {
      const msg = e instanceof Error ? e.message : String(e);
      errors.push(msg);
    }
  }

  return { urls, errors };
}

export interface EditTargetDimOptions {
  maxArea?: number;
  maxLong?: number;
  align?: number;
}

/**
 * Computes safe aligned target dimensions preserving the aspect ratio of the source image
 * for edit/inpaint/presets workflows. Defaults to ~1.3 MP (64px align) for 8-12 GB VRAM;
 * callers can pass higher `maxArea` / `maxLong` / `align: 32` on 16+ GB VRAM GPUs.
 */
export function computeEditTargetDimensions(
  srcW: number,
  srcH: number,
  options?: EditTargetDimOptions
): { width: number; height: number } {
  if (!Number.isFinite(srcW) || !Number.isFinite(srcH) || srcW <= 0 || srcH <= 0) {
    return { width: 1024, height: 1024 };
  }

  const align = Math.max(32, Math.round(options?.align ?? 64));
  const aspect = srcW / srcH;
  const rawArea = srcW * srcH;
  const minArea = 1024 * 1024;
  const maxArea = Math.max(minArea, options?.maxArea ?? 1280 * 1024);
  const clampedArea = Math.min(maxArea, Math.max(minArea, rawArea));

  let idealW = Math.sqrt(clampedArea * aspect);
  let idealH = Math.sqrt(clampedArea / aspect);

  const maxLong = Math.max(1536, options?.maxLong ?? 1536);
  const minShort = 512;

  const long = Math.max(idealW, idealH);
  if (long > maxLong) {
    const k = maxLong / long;
    idealW *= k;
    idealH *= k;
  }

  const short = Math.min(idealW, idealH);
  if (short < minShort) {
    const k = minShort / short;
    idealW *= k;
    idealH *= k;
    const newLong = Math.max(idealW, idealH);
    if (newLong > maxLong) {
      const clampK = maxLong / newLong;
      idealW *= clampK;
      idealH *= clampK;
    }
  }

  const minStep = Math.ceil(minShort / align);
  const maxStep = Math.floor(maxLong / align);
  const clampSteps = (v: number) => Math.min(maxStep, Math.max(minStep, Math.round(v)));
  const baseW = clampSteps(idealW / align);
  const baseH = clampSteps(idealH / align);

  let bestW = baseW * align;
  let bestH = baseH * align;
  let bestScore = Number.MAX_VALUE;

  for (let dw = -1; dw <= 1; dw++) {
    for (let dh = -1; dh <= 1; dh++) {
      const cw = clampSteps(baseW + dw) * align;
      const ch = clampSteps(baseH + dh) * align;
      const candAspect = cw / ch;
      const aspectErr = (Math.abs(candAspect - aspect) / Math.max(0.01, aspect)) * 100;
      const sizeErr = (Math.abs(cw - idealW) + Math.abs(ch - idealH)) / 1024;
      const score = aspectErr + sizeErr * 0.15;
      if (score < bestScore) {
        bestScore = score;
        bestW = cw;
        bestH = ch;
      }
    }
  }

  return { width: bestW, height: bestH };
}

/**
 * Downscales an image URL/data-URL to max `maxSide` px (JPEG) for fast VLM prompt-agent analysis,
 * keeping original image untouched for ComfyUI generation. Falls back to `src` on error.
 */
export function downscaleImageForVlm(src: string, maxSide = 512): Promise<string> {
  return new Promise((resolve) => {
    if (!src || !src.trim()) {
      resolve(src);
      return;
    }
    const img = new Image();
    img.crossOrigin = "anonymous";
    img.onload = () => {
      const w = img.naturalWidth;
      const h = img.naturalHeight;
      if (w <= 0 || h <= 0 || (w <= maxSide && h <= maxSide && src.startsWith("data:image/jpeg"))) {
        resolve(src);
        return;
      }
      const scale = Math.min(1, maxSide / Math.max(w, h));
      const targetW = Math.max(64, Math.round(w * scale));
      const targetH = Math.max(64, Math.round(h * scale));
      const canvas = document.createElement("canvas");
      canvas.width = targetW;
      canvas.height = targetH;
      const ctx = canvas.getContext("2d");
      if (!ctx) {
        resolve(src);
        return;
      }
      ctx.drawImage(img, 0, 0, targetW, targetH);
      try {
        resolve(canvas.toDataURL("image/jpeg", 0.85));
      } catch {
        resolve(src);
      }
    };
    img.onerror = () => resolve(src);
    img.src = src;
  });
}
