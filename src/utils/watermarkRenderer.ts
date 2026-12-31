import { WatermarkConfig } from "../types/watermark";

export interface RenderedWatermark {
  base64: string;
  dataUrl: string;
  width: number;
  height: number;
}

function loadImage(src: string): Promise<HTMLImageElement> {
  return new Promise((resolve, reject) => {
    const img = new Image();
    img.crossOrigin = "anonymous";
    img.onload = () => resolve(img);
    img.onerror = () => reject(new Error("Failed to load logo image"));
    img.src = src;
  });
}

function trimCanvasAlpha(canvas: HTMLCanvasElement, pad = 4): HTMLCanvasElement {
  const ctx = canvas.getContext("2d");
  if (!ctx) return canvas;
  const { width, height } = canvas;
  const data = ctx.getImageData(0, 0, width, height).data;
  let minX = width;
  let minY = height;
  let maxX = 0;
  let maxY = 0;
  let found = false;

  for (let y = 0; y < height; y++) {
    for (let x = 0; x < width; x++) {
      const a = data[(y * width + x) * 4 + 3];
      if (a > 8) {
        found = true;
        if (x < minX) minX = x;
        if (y < minY) minY = y;
        if (x > maxX) maxX = x;
        if (y > maxY) maxY = y;
      }
    }
  }
  if (!found) return canvas;

  const x0 = Math.max(0, minX - pad);
  const y0 = Math.max(0, minY - pad);
  const x1 = Math.min(width, maxX + 1 + pad);
  const y1 = Math.min(height, maxY + 1 + pad);
  const cw = Math.max(1, x1 - x0);
  const ch = Math.max(1, y1 - y0);

  const out = document.createElement("canvas");
  out.width = cw;
  out.height = ch;
  const octx = out.getContext("2d");
  if (!octx) return canvas;
  octx.drawImage(canvas, x0, y0, cw, ch, 0, 0, cw, ch);
  return out;
}

/**
 * Renders the configured watermark (text, logo, or combo) onto a crisp transparent PNG
 * (up to 1200 px wide, tightly alpha-cropped with 4 px padding).
 */
export async function renderWatermarkToPng(
  cfg: WatermarkConfig,
  logoDataUrl?: string | null
): Promise<RenderedWatermark | null> {
  const showText = (cfg.mode === "text" || cfg.mode === "combo") && cfg.text.trim().length > 0;
  const showLogo = (cfg.mode === "image" || cfg.mode === "combo") && Boolean(logoDataUrl);

  if (!showText && !showLogo) {
    return null;
  }

  let logoImg: HTMLImageElement | null = null;
  if (showLogo && logoDataUrl) {
    try {
      logoImg = await loadImage(logoDataUrl);
    } catch {
      logoImg = null;
    }
  }
  if (!showText && !logoImg) {
    return null;
  }

  const baseFontSize = 96;
  const textSizePct = Math.min(180, Math.max(40, cfg.text_size_pct ?? 100));
  const isCombo = showText && Boolean(logoImg);
  const fontSize = isCombo
    ? Math.max(24, Math.round((baseFontSize * textSizePct) / 100))
    : baseFontSize;
  const fontSpec = `${cfg.font_weight === "bold" ? "700" : "400"} ${fontSize}px "${cfg.font_family || "Segoe UI"}", sans-serif`;

  const measureCanvas = document.createElement("canvas");
  const mctx = measureCanvas.getContext("2d");
  if (!mctx) return null;
  mctx.font = fontSpec;

  const textStr = showText ? cfg.text.trim() : "";
  const metrics = showText ? mctx.measureText(textStr) : null;
  const textW = showText ? Math.ceil(metrics?.width ?? fontSize * 2) : 0;
  const textH = showText ? Math.ceil(fontSize * 1.25) : 0;

  let logoW = 0;
  let logoH = 0;
  if (logoImg) {
    const targetLogoH = showText ? Math.round(baseFontSize * 1.15) : 256;
    const ratio = logoImg.naturalWidth / Math.max(1, logoImg.naturalHeight);
    logoH = targetLogoH;
    logoW = Math.max(16, Math.round(targetLogoH * ratio));
  }

  const layout = isCombo ? (cfg.combo_layout ?? "right") : "right";
  const isVertical = isCombo && (layout === "top" || layout === "bottom");

  const gap = isCombo
    ? isVertical
      ? Math.round(Math.min(logoH, Math.max(fontSize, 48)) * 0.22)
      : Math.round(Math.min(baseFontSize, Math.max(fontSize, 48)) * 0.28)
    : 0;
  const effectPad = (cfg.outline_enabled ? 12 : 4) + (cfg.shadow_enabled ? 16 : 4);
  const rawW = isVertical
    ? Math.max(logoW, textW) + effectPad * 2
    : logoW + gap + textW + effectPad * 2;
  const rawH = isVertical
    ? logoH + gap + textH + effectPad * 2
    : Math.max(logoH, textH) + effectPad * 2;

  const maxDim = Math.max(rawW, rawH);
  const scale = maxDim > 1200 ? 1200 / maxDim : 1;
  const canvas = document.createElement("canvas");
  canvas.width = Math.max(8, Math.round(rawW * scale));
  canvas.height = Math.max(8, Math.round(rawH * scale));
  const ctx = canvas.getContext("2d");
  if (!ctx) return null;

  const drawLogo = (lx: number, ly: number) => {
    if (!logoImg) return;
    if (cfg.shadow_enabled) {
      ctx.shadowColor = "rgba(0, 0, 0, 0.55)";
      ctx.shadowBlur = 10;
      ctx.shadowOffsetX = 0;
      ctx.shadowOffsetY = 3;
    }
    ctx.drawImage(logoImg, lx, ly, logoW, logoH);
    ctx.shadowColor = "transparent";
    ctx.shadowBlur = 0;
  };

  const drawText = (tx: number, ty: number, align: CanvasTextAlign) => {
    if (!showText) return;
    ctx.font = fontSpec;
    ctx.textBaseline = "middle";
    ctx.textAlign = align;

    if (cfg.shadow_enabled) {
      ctx.shadowColor = "rgba(0, 0, 0, 0.72)";
      ctx.shadowBlur = 12;
      ctx.shadowOffsetX = 0;
      ctx.shadowOffsetY = 4;
    }
    if (cfg.outline_enabled) {
      ctx.lineJoin = "round";
      ctx.miterLimit = 2;
      ctx.lineWidth = Math.max(4, Math.round(fontSize * 0.085));
      ctx.strokeStyle = isDarkColor(cfg.text_color) ? "rgba(255,255,255,0.92)" : "rgba(0,0,0,0.88)";
      ctx.strokeText(textStr, tx, ty);
    }
    ctx.fillStyle = cfg.text_color || "#FFFFFF";
    ctx.fillText(textStr, tx, ty);
    ctx.shadowColor = "transparent";
    ctx.shadowBlur = 0;
  };

  ctx.save();
  ctx.scale(scale, scale);

  const centerX = rawW / 2;
  const centerY = rawH / 2;

  if (isCombo && isVertical) {
    if (layout === "top") {
      drawText(centerX, effectPad + textH / 2, "center");
      drawLogo(centerX - logoW / 2, effectPad + textH + gap);
    } else {
      drawLogo(centerX - logoW / 2, effectPad);
      drawText(centerX, effectPad + logoH + gap + textH / 2, "center");
    }
  } else if (isCombo && layout === "left") {
    drawText(effectPad, centerY, "left");
    drawLogo(effectPad + textW + gap, centerY - logoH / 2);
  } else {
    let cursorX = effectPad;
    if (logoImg) {
      drawLogo(cursorX, centerY - logoH / 2);
      cursorX += logoW + gap;
    }
    if (showText) {
      drawText(cursorX, centerY, "left");
    }
  }
  ctx.restore();

  const cropped = trimCanvasAlpha(canvas, 4);
  const dataUrl = cropped.toDataURL("image/png");
  const base64 = dataUrl.includes("base64,") ? dataUrl.split("base64,")[1] : dataUrl;
  return {
    base64,
    dataUrl,
    width: cropped.width,
    height: cropped.height,
  };
}

function isDarkColor(hex: string): boolean {
  const clean = hex.replace("#", "").trim();
  if (clean.length !== 6) return false;
  const r = parseInt(clean.slice(0, 2), 16);
  const g = parseInt(clean.slice(2, 4), 16);
  const b = parseInt(clean.slice(4, 6), 16);
  if ([r, g, b].some((v) => Number.isNaN(v))) return false;
  return (r * 299 + g * 587 + b * 114) / 1000 < 90;
}

/**
 * Exact frontend mirror of Rust `compute_watermark_rect` for 1:1 preview parity.
 */
export function computePreviewWatermarkRect(
  frameW: number,
  frameH: number,
  wmW: number,
  wmH: number,
  cfg: WatermarkConfig
): { x: number; y: number; w: number; h: number } {
  const fw = Math.max(1, frameW);
  const fh = Math.max(1, frameH);
  const shortSide = Math.min(fw, fh);
  const scale = Math.min(40, Math.max(4, cfg.scale_pct)) / 100;
  const aspect = Math.max(1, wmW) / Math.max(1, wmH);

  let targetH = Math.max(12, shortSide * scale);
  let targetW = targetH * aspect;

  const maxW = Math.max(2, fw * 0.85);
  const maxH = Math.max(2, fh * 0.85);
  if (targetW > maxW) {
    const ratio = maxW / targetW;
    targetW = maxW;
    targetH *= ratio;
  }
  if (targetH > maxH) {
    const ratio = maxH / targetH;
    targetH = maxH;
    targetW *= ratio;
  }

  const w = Math.min(fw, Math.max(2, Math.round(targetW)));
  const h = Math.min(fh, Math.max(2, Math.round(targetH)));
  const margin = Math.round((shortSide * Math.min(20, Math.max(0, cfg.margin_pct))) / 100);

  let rawX = fw - w - margin;
  let rawY = fh - h - margin;

  switch (cfg.anchor) {
    case "top-left":
      rawX = margin;
      rawY = margin;
      break;
    case "top-right":
      rawX = fw - w - margin;
      rawY = margin;
      break;
    case "bottom-left":
      rawX = margin;
      rawY = fh - h - margin;
      break;
    case "center":
      rawX = Math.round((fw - w) / 2);
      rawY = Math.round((fh - h) / 2);
      break;
    case "custom": {
      const cx = Math.min(1, Math.max(0, cfg.pos_x_pct)) * fw;
      const cy = Math.min(1, Math.max(0, cfg.pos_y_pct)) * fh;
      rawX = Math.round(cx - w / 2);
      rawY = Math.round(cy - h / 2);
      break;
    }
    default:
      rawX = fw - w - margin;
      rawY = fh - h - margin;
      break;
  }

  const x = Math.min(Math.max(0, rawX), Math.max(0, fw - w));
  const y = Math.min(Math.max(0, rawY), Math.max(0, fh - h));
  return { x, y, w, h };
}
