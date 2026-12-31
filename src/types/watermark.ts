export type WatermarkMode = "text" | "image" | "combo";
export type WatermarkFontWeight = "normal" | "bold";
export type WatermarkComboLayout = "left" | "right" | "top" | "bottom";
export type WatermarkAnchor =
  | "bottom-right"
  | "bottom-left"
  | "top-right"
  | "top-left"
  | "center"
  | "custom";

export interface WatermarkConfig {
  enabled_by_default: boolean;
  mode: WatermarkMode;
  text: string;
  font_family: string;
  font_weight: WatermarkFontWeight;
  text_color: string;
  shadow_enabled: boolean;
  outline_enabled: boolean;
  combo_layout?: WatermarkComboLayout;
  text_size_pct?: number; // 40..180 (relative to logo height in combo mode)
  logo_path: string | null;
  rendered_png_path: string | null;
  active_preset_id?: string | null;
  scale_pct: number; // 4..40
  opacity: number; // 0.15..1.0
  anchor: WatermarkAnchor;
  pos_x_pct: number; // 0..1
  pos_y_pct: number; // 0..1
  margin_pct: number; // 0..20
}

export interface WatermarkAssetPaths {
  rendered_png_path: string;
  logo_path: string | null;
}

export interface WatermarkLogoGenResult {
  logo_path: string;
  data_url: string;
  has_native_alpha: boolean;
  warning: string | null;
}

export interface WatermarkPreset {
  id: string;
  name: string;
  config: WatermarkConfig;
  created_at: string;
  updated_at: string;
}

export const DEFAULT_WATERMARK_CONFIG: WatermarkConfig = {
  enabled_by_default: false,
  mode: "text",
  text: "",
  font_family: "Segoe UI",
  font_weight: "bold",
  text_color: "#FFFFFF",
  shadow_enabled: true,
  outline_enabled: false,
  combo_layout: "right",
  text_size_pct: 100,
  logo_path: null,
  rendered_png_path: null,
  active_preset_id: null,
  scale_pct: 12,
  opacity: 0.75,
  anchor: "bottom-right",
  pos_x_pct: 0.97,
  pos_y_pct: 0.97,
  margin_pct: 3,
};

export function isWatermarkConfigured(cfg: WatermarkConfig | null | undefined): boolean {
  if (!cfg) return false;
  const hasText = cfg.text.trim().length > 0;
  const hasLogo = Boolean(cfg.logo_path);
  if (cfg.mode === "text") return hasText;
  if (cfg.mode === "image") return hasLogo;
  return hasText || hasLogo;
}
