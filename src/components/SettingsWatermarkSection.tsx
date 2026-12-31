import React, { useState, useEffect, useRef, useMemo, useCallback } from "react";
import {
  Stamp,
  Type,
  Image as ImageIcon,
  Layers,
  Upload,
  Trash2,
  Sparkles,
  Loader2,
  Check,
  AlertCircle,
  Bold,
  Bookmark,
  Plus,
  Pencil,
  Save,
} from "lucide-react";
import { convertFileSrc } from "@tauri-apps/api/core";
import { useI18n } from "../i18n";
import {
  WatermarkAnchor,
  WatermarkComboLayout,
  WatermarkConfig,
  WatermarkMode,
  WatermarkPreset,
  isWatermarkConfigured,
} from "../types/watermark";
import {
  listSystemFonts,
  saveWatermarkAsset,
  saveWatermarkConfig,
  generateWatermarkLogo,
  pickWatermarkLogoFile,
  listWatermarkPresets,
  saveWatermarkPreset,
  activateWatermarkPreset,
  deleteWatermarkPreset,
  isTauri,
} from "../utils/tauri";
import {
  computePreviewWatermarkRect,
  renderWatermarkToPng,
} from "../utils/watermarkRenderer";

interface SettingsWatermarkSectionProps {
  workspacePath: string;
  config: WatermarkConfig;
  onConfigChange: (next: WatermarkConfig) => void;
  isQwen21Installed: boolean;
}

type PreviewAspect = "16:9" | "9:16" | "1:1" | "4:3" | "3:4" | "3:2" | "2:3" | "21:9";
type PreviewBackdrop = "dark" | "light" | "gradient";

const COLOR_PRESETS = ["#FFFFFF", "#FFA31A", "#111111", "#FF4D6D", "#38BDF8", "#A3E635"];

const ASPECT_DIMS: Record<PreviewAspect, { w: number; h: number }> = {
  "16:9": { w: 1280, h: 720 },
  "9:16": { w: 720, h: 1280 },
  "1:1": { w: 1024, h: 1024 },
  "4:3": { w: 1280, h: 960 },
  "3:4": { w: 960, h: 1280 },
  "3:2": { w: 1200, h: 800 },
  "2:3": { w: 800, h: 1200 },
  "21:9": { w: 1680, h: 720 },
};

const QUICK_ANCHORS: { id: WatermarkAnchor; glyph: string }[] = [
  { id: "top-left", glyph: "↖" },
  { id: "top-right", glyph: "↗" },
  { id: "center", glyph: "•" },
  { id: "bottom-left", glyph: "↙" },
  { id: "bottom-right", glyph: "↘" },
];

export const SettingsWatermarkSection: React.FC<SettingsWatermarkSectionProps> = ({
  workspacePath,
  config,
  onConfigChange,
  isQwen21Installed,
}) => {
  const { t } = useI18n();
  const [fonts, setFonts] = useState<string[]>([
    "Segoe UI",
    "Arial",
    "Verdana",
    "Georgia",
    "Impact",
    "Consolas",
    "Times New Roman",
    "Trebuchet MS",
  ]);
  const [logoDataUrl, setLogoDataUrl] = useState<string | null>(null);
  const [logoDirtyBase64, setLogoDirtyBase64] = useState<string | null | undefined>(undefined);
  const [renderedPreview, setRenderedPreview] = useState<{
    dataUrl: string;
    width: number;
    height: number;
  } | null>(null);

  const [previewAspect, setPreviewAspect] = useState<PreviewAspect>("16:9");
  const [backdrop, setBackdrop] = useState<PreviewBackdrop>("dark");
  const [saveStatus, setSaveStatus] = useState<"idle" | "saving" | "saved" | "error">("idle");

  // Signature Library (presets)
  const [presets, setPresets] = useState<WatermarkPreset[]>([]);
  const [isAddingPreset, setIsAddingPreset] = useState(false);
  const [newPresetName, setNewPresetName] = useState("");
  const [renamingPresetId, setRenamingPresetId] = useState<string | null>(null);
  const [renameDraft, setRenameDraft] = useState("");
  const [confirmDeleteId, setConfirmDeleteId] = useState<string | null>(null);
  const [presetBusy, setPresetBusy] = useState(false);
  const [libraryNotice, setLibraryNotice] = useState<{ kind: "ok" | "err"; text: string } | null>(
    null
  );
  const confirmDeleteTimerRef = useRef<number | null>(null);

  // Qwen 2.1 logo generation
  const [genPrompt, setGenPrompt] = useState("");
  const [isGeneratingLogo, setIsGeneratingLogo] = useState(false);
  const [genMessage, setGenMessage] = useState<{ kind: "ok" | "warn" | "err"; text: string } | null>(
    null
  );

  // Drag state
  const stageRef = useRef<HTMLDivElement>(null);
  const [stageSize, setStageSize] = useState<{ w: number; h: number }>({ w: 520, h: 356 });
  const canvasBoxRef = useRef<HTMLDivElement>(null);
  const [isDragging, setIsDragging] = useState(false);
  const [snapGuides, setSnapGuides] = useState<{ x: boolean; y: boolean }>({ x: false, y: false });
  const fileInputRef = useRef<HTMLInputElement>(null);
  const hydratedRef = useRef(false);

  useEffect(() => {
    const el = stageRef.current;
    if (!el) return;
    const measure = () => {
      setStageSize({
        w: Math.max(120, Math.floor(el.clientWidth - 24)),
        h: Math.max(120, Math.floor(el.clientHeight - 24)),
      });
    };
    measure();
    const ro = new ResizeObserver(measure);
    ro.observe(el);
    return () => ro.disconnect();
  }, []);

  useEffect(() => {
    listSystemFonts()
      .then((list) => {
        if (Array.isArray(list) && list.length > 0) setFonts(list);
      })
      .catch(() => {
        // Keep safe defaults
      });
  }, []);

  useEffect(() => {
    if (!workspacePath) return;
    listWatermarkPresets(workspacePath)
      .then((list) => {
        if (Array.isArray(list)) setPresets(list);
      })
      .catch(() => {
        // ignore
      });
  }, [workspacePath]);

  useEffect(() => {
    return () => {
      if (confirmDeleteTimerRef.current) window.clearTimeout(confirmDeleteTimerRef.current);
    };
  }, []);

  const flashNotice = (kind: "ok" | "err", text: string) => {
    setLibraryNotice({ kind, text });
    window.setTimeout(() => {
      setLibraryNotice((prev) => (prev?.text === text ? null : prev));
    }, 3200);
  };

  const loadLogoFromDisk = useCallback((logoPath: string | null | undefined) => {
    if (!logoPath || !isTauri()) {
      setLogoDataUrl(null);
      return;
    }
    const src = `${convertFileSrc(logoPath)}?v=${Date.now()}`;
    fetch(src)
      .then((r) => (r.ok ? r.blob() : null))
      .then((blob) => {
        if (!blob) {
          setLogoDataUrl(null);
          return;
        }
        const reader = new FileReader();
        reader.onloadend = () => {
          if (typeof reader.result === "string") {
            setLogoDataUrl(reader.result);
          }
        };
        reader.readAsDataURL(blob);
      })
      .catch(() => {
        setLogoDataUrl(null);
      });
  }, []);

  const flushCurrentAssets = async (): Promise<WatermarkConfig> => {
    const rendered = await renderWatermarkToPng(config, logoDataUrl);
    let nextCfg = { ...config };
    if (rendered) {
      const logoArg = logoDirtyBase64 !== undefined ? logoDirtyBase64 : undefined;
      const paths = await saveWatermarkAsset(workspacePath, rendered.base64, logoArg);
      nextCfg = {
        ...nextCfg,
        rendered_png_path: paths.rendered_png_path,
        logo_path: logoDirtyBase64 === "" ? null : paths.logo_path ?? nextCfg.logo_path,
      };
      if (logoDirtyBase64 !== undefined) setLogoDirtyBase64(undefined);
    } else if (logoDirtyBase64 === "") {
      nextCfg = { ...nextCfg, logo_path: null };
      setLogoDirtyBase64(undefined);
    }
    await saveWatermarkConfig(workspacePath, nextCfg);
    return nextCfg;
  };

  const handleSaveNewPreset = async () => {
    const name = newPresetName.trim();
    if (!name || presetBusy) return;
    setPresetBusy(true);
    try {
      const flushedCfg = await flushCurrentAssets();
      const saved = await saveWatermarkPreset(workspacePath, name, null, flushedCfg);
      const updatedList = await listWatermarkPresets(workspacePath);
      setPresets(updatedList);
      onConfigChange({ ...flushedCfg, active_preset_id: saved.id });
      setNewPresetName("");
      setIsAddingPreset(false);
      flashNotice("ok", t("watermark.librarySavedNotice"));
    } catch (err) {
      flashNotice("err", err instanceof Error ? err.message : String(err));
    } finally {
      setPresetBusy(false);
    }
  };

  const handleUpdateActivePreset = async (preset: WatermarkPreset) => {
    if (presetBusy) return;
    setPresetBusy(true);
    try {
      const flushedCfg = await flushCurrentAssets();
      await saveWatermarkPreset(workspacePath, preset.name, preset.id, flushedCfg);
      const updatedList = await listWatermarkPresets(workspacePath);
      setPresets(updatedList);
      onConfigChange({ ...flushedCfg, active_preset_id: preset.id });
      flashNotice("ok", t("watermark.libraryUpdatedNotice"));
    } catch (err) {
      flashNotice("err", err instanceof Error ? err.message : String(err));
    } finally {
      setPresetBusy(false);
    }
  };

  const handleRenamePreset = async (preset: WatermarkPreset) => {
    const trimmed = renameDraft.trim();
    if (!trimmed || presetBusy) {
      setRenamingPresetId(null);
      return;
    }
    setPresetBusy(true);
    try {
      const isActive = preset.id === config.active_preset_id;
      const baseCfg = isActive ? await flushCurrentAssets() : preset.config;
      await saveWatermarkPreset(workspacePath, trimmed, preset.id, baseCfg);
      const updatedList = await listWatermarkPresets(workspacePath);
      setPresets(updatedList);
      setRenamingPresetId(null);
      flashNotice("ok", t("watermark.libraryUpdatedNotice"));
    } catch (err) {
      flashNotice("err", err instanceof Error ? err.message : String(err));
    } finally {
      setPresetBusy(false);
    }
  };

  const handleActivatePreset = async (presetId: string) => {
    if (presetBusy) return;
    setPresetBusy(true);
    try {
      const activated = await activateWatermarkPreset(workspacePath, presetId);
      skipFirstRenderRef.current = true;
      setLogoDirtyBase64(undefined);
      loadLogoFromDisk(activated.logo_path);
      onConfigChange(activated);
      setSaveStatus("saved");
    } catch (err) {
      flashNotice("err", err instanceof Error ? err.message : String(err));
    } finally {
      setPresetBusy(false);
    }
  };

  const handleDeletePreset = async (presetId: string) => {
    if (confirmDeleteId !== presetId) {
      setConfirmDeleteId(presetId);
      if (confirmDeleteTimerRef.current) window.clearTimeout(confirmDeleteTimerRef.current);
      confirmDeleteTimerRef.current = window.setTimeout(() => setConfirmDeleteId(null), 3500);
      return;
    }
    setConfirmDeleteId(null);
    if (presetBusy) return;
    setPresetBusy(true);
    try {
      await deleteWatermarkPreset(workspacePath, presetId);
      const updatedList = await listWatermarkPresets(workspacePath);
      setPresets(updatedList);
      if (config.active_preset_id === presetId) {
        onConfigChange({ ...config, active_preset_id: null });
      }
    } catch (err) {
      flashNotice("err", err instanceof Error ? err.message : String(err));
    } finally {
      setPresetBusy(false);
    }
  };

  // Load existing logo image from disk into data URL when mounted
  useEffect(() => {
    if (hydratedRef.current) return;
    hydratedRef.current = true;
    if (config.logo_path && isTauri()) {
      const src = convertFileSrc(config.logo_path);
      fetch(src)
        .then((r) => (r.ok ? r.blob() : null))
        .then((blob) => {
          if (!blob) return;
          const reader = new FileReader();
          reader.onloadend = () => {
            if (typeof reader.result === "string") {
              setLogoDataUrl(reader.result);
            }
          };
          reader.readAsDataURL(blob);
        })
        .catch(() => {
          // ignore
        });
    }
  }, [config.logo_path]);

  // Debounced auto-render & persist to disk
  const saveTimerRef = useRef<number | null>(null);
  const skipFirstRenderRef = useRef(true);

  useEffect(() => {
    let cancelled = false;
    renderWatermarkToPng(config, logoDataUrl).then((res) => {
      if (cancelled) return;
      if (res) {
        setRenderedPreview({ dataUrl: res.dataUrl, width: res.width, height: res.height });
      } else {
        setRenderedPreview(null);
      }

      if (skipFirstRenderRef.current) {
        skipFirstRenderRef.current = false;
        return;
      }

      if (saveTimerRef.current) window.clearTimeout(saveTimerRef.current);
      setSaveStatus("saving");
      saveTimerRef.current = window.setTimeout(async () => {
        try {
          let nextCfg = { ...config };
          if (res) {
            const logoArg =
              logoDirtyBase64 !== undefined ? logoDirtyBase64 : undefined;
            const paths = await saveWatermarkAsset(workspacePath, res.base64, logoArg);
            nextCfg = {
              ...nextCfg,
              rendered_png_path: paths.rendered_png_path,
              logo_path:
                logoDirtyBase64 === ""
                  ? null
                  : paths.logo_path ?? nextCfg.logo_path,
            };
            if (logoDirtyBase64 !== undefined) setLogoDirtyBase64(undefined);
          } else if (logoDirtyBase64 === "") {
            nextCfg = { ...nextCfg, logo_path: null };
            setLogoDirtyBase64(undefined);
          }
          await saveWatermarkConfig(workspacePath, nextCfg);
          if (!cancelled) setSaveStatus("saved");
        } catch {
          if (!cancelled) setSaveStatus("error");
        }
      }, 260);
    });

    return () => {
      cancelled = true;
    };
    // eslint-disable-next-line react-hooks/exhaustive-deps
  }, [
    config.mode,
    config.text,
    config.font_family,
    config.font_weight,
    config.text_color,
    config.shadow_enabled,
    config.outline_enabled,
    config.combo_layout,
    config.text_size_pct,
    config.scale_pct,
    config.opacity,
    config.anchor,
    config.pos_x_pct,
    config.pos_y_pct,
    config.margin_pct,
    logoDataUrl,
  ]);

  const update = useCallback(
    (patch: Partial<WatermarkConfig>) => {
      onConfigChange({ ...config, ...patch });
    },
    [config, onConfigChange]
  );

  const applyUploadedDataUrl = useCallback(
    (dataUrl: string) => {
      const b64 = dataUrl.includes("base64,") ? dataUrl.split("base64,")[1] : dataUrl;
      setLogoDataUrl(dataUrl);
      setLogoDirtyBase64(b64);
      update({
        ...(config.mode === "text" ? { mode: "combo" as WatermarkMode } : {}),
        logo_path: `${workspacePath}/config/watermark_logo.png`,
      });
      setGenMessage(null);
    },
    [config.mode, update, workspacePath]
  );

  const handlePickLogoClick = async () => {
    if (isTauri()) {
      try {
        const picked = await pickWatermarkLogoFile(t("watermark.uploadLogo"));
        if (!picked) return;
        const resp = await fetch(convertFileSrc(picked));
        if (!resp.ok) {
          throw new Error(`HTTP ${resp.status}`);
        }
        const blob = await resp.blob();
        const dataUrl = await new Promise<string>((resolve, reject) => {
          const reader = new FileReader();
          reader.onload = () => {
            if (typeof reader.result === "string") resolve(reader.result);
            else reject(new Error("Failed to read logo file"));
          };
          reader.onerror = () => reject(reader.error || new Error("Failed to read logo file"));
          reader.readAsDataURL(blob);
        });
        applyUploadedDataUrl(dataUrl);
      } catch (err) {
        setGenMessage({
          kind: "err",
          text: err instanceof Error ? err.message : String(err),
        });
      }
      return;
    }
    fileInputRef.current?.click();
  };

  const handleUploadLogo = (e: React.ChangeEvent<HTMLInputElement>) => {
    const file = e.target.files?.[0];
    e.target.value = "";
    if (!file) return;
    const reader = new FileReader();
    reader.onload = () => {
      if (typeof reader.result === "string") {
        applyUploadedDataUrl(reader.result);
      }
    };
    reader.readAsDataURL(file);
  };

  const handleClearLogo = () => {
    setLogoDataUrl(null);
    setLogoDirtyBase64("");
    update({ logo_path: null });
    setGenMessage(null);
  };

  const handleGenerateLogo = async () => {
    if (!genPrompt.trim() || isGeneratingLogo || !isQwen21Installed) return;
    setIsGeneratingLogo(true);
    setGenMessage(null);
    try {
      const res = await generateWatermarkLogo(workspacePath, genPrompt.trim());
      setLogoDataUrl(res.data_url);
      setLogoDirtyBase64(undefined);
      update({
        logo_path: res.logo_path,
        mode: config.mode === "text" ? "image" : config.mode,
      });
      setGenMessage(
        res.has_native_alpha
          ? { kind: "ok", text: t("watermark.genSuccess") }
          : { kind: "warn", text: t("watermark.genFallbackAlpha") }
      );
    } catch (err) {
      setGenMessage({
        kind: "err",
        text: err instanceof Error ? err.message : String(err),
      });
    } finally {
      setIsGeneratingLogo(false);
    }
  };

  // Drag-and-drop placement on preview frame
  const handlePointerMove = useCallback(
    (e: React.PointerEvent<HTMLDivElement>) => {
      if (!isDragging || !canvasBoxRef.current) return;
      const rect = canvasBoxRef.current.getBoundingClientRect();
      if (rect.width <= 0 || rect.height <= 0) return;
      let nx = (e.clientX - rect.left) / rect.width;
      let ny = (e.clientY - rect.top) / rect.height;
      nx = Math.min(1, Math.max(0, nx));
      ny = Math.min(1, Math.max(0, ny));

      const snapX = Math.abs(nx - 0.5) < 0.03;
      const snapY = Math.abs(ny - 0.5) < 0.03;
      if (snapX) nx = 0.5;
      if (snapY) ny = 0.5;
      setSnapGuides({ x: snapX, y: snapY });

      update({
        anchor: "custom",
        pos_x_pct: Math.round(nx * 1000) / 1000,
        pos_y_pct: Math.round(ny * 1000) / 1000,
      });
    },
    [isDragging, update]
  );

  const stopDragging = () => {
    setIsDragging(false);
    setSnapGuides({ x: false, y: false });
  };

  const frameDims = ASPECT_DIMS[previewAspect];
  const previewBoxSize = useMemo(() => {
    const aspect = frameDims.w / frameDims.h;
    let w = stageSize.w;
    let h = w / aspect;
    if (h > stageSize.h) {
      h = stageSize.h;
      w = h * aspect;
    }
    return { width: Math.max(40, Math.round(w)), height: Math.max(40, Math.round(h)) };
  }, [stageSize, frameDims]);
  const placement = useMemo(() => {
    if (!renderedPreview) return null;
    return computePreviewWatermarkRect(
      frameDims.w,
      frameDims.h,
      renderedPreview.width,
      renderedPreview.height,
      config
    );
  }, [frameDims, renderedPreview, config]);

  const showTextControls = config.mode === "text" || config.mode === "combo";
  const showLogoControls = config.mode === "image" || config.mode === "combo";
  const activePreset = useMemo(
    () => presets.find((p) => p.id === config.active_preset_id) ?? null,
    [presets, config.active_preset_id]
  );
  const canSavePreset = isWatermarkConfigured(config) || Boolean(logoDataUrl);

  const backdropStyle =
    backdrop === "light"
      ? "bg-[#ECEEF1]"
      : backdrop === "gradient"
      ? "bg-gradient-to-br from-[#1f1c2c] via-[#928dab]/40 to-[#FFA31A]/35"
      : "bg-[#0D0D0F]";

  return (
    <div className="space-y-5">
      {/* Header */}
      <div className="flex flex-wrap items-start justify-between gap-3">
        <div className="space-y-1">
          <div className="flex items-center gap-2">
            <Stamp className="w-4 h-4 text-brand-accent shrink-0" />
            <h3 className="text-sm font-extrabold text-brand-text">
              {t("watermark.sectionTitle")}
            </h3>
          </div>
          <p className="text-xs text-brand-muted max-w-2xl leading-relaxed">
            {t("watermark.sectionSubtitle")}
          </p>
        </div>

        {/* Quiet autosave indicator */}
        <div className="h-6 flex items-center text-[11px] font-medium shrink-0">
          {saveStatus === "saving" && (
            <span className="inline-flex items-center gap-1.5 text-brand-muted">
              <Loader2 className="w-3 h-3 animate-spin" />
              {t("watermark.statusSaving")}
            </span>
          )}
          {saveStatus === "saved" && (
            <span className="inline-flex items-center gap-1 text-emerald-400">
              <Check className="w-3.5 h-3.5" />
              {t("watermark.statusSaved")}
            </span>
          )}
          {saveStatus === "error" && (
            <span className="inline-flex items-center gap-1 text-rose-400">
              <AlertCircle className="w-3.5 h-3.5" />
              {t("watermark.statusError")}
            </span>
          )}
        </div>
      </div>

      {/* Signature Library (Presets) strip */}
      <div className="bg-brand-card rounded-xl border border-brand-border p-3.5 space-y-3">
        <div className="flex flex-wrap items-center justify-between gap-2">
          <div className="flex items-center gap-2 min-w-0">
            <Bookmark className="w-3.5 h-3.5 text-brand-accent shrink-0" />
            <span className="text-[11px] font-bold uppercase tracking-wider text-brand-muted">
              {t("watermark.libraryTitle")}
            </span>
            {presets.length > 0 && (
              <span className="px-1.5 py-0.5 rounded-full bg-brand-input border border-brand-border text-[10px] font-bold text-brand-muted tabular-nums">
                {presets.length}
              </span>
            )}
            {libraryNotice && (
              <span
                className={`text-[11px] font-medium ${
                  libraryNotice.kind === "ok" ? "text-emerald-400" : "text-rose-400"
                }`}
              >
                {libraryNotice.text}
              </span>
            )}
          </div>

          <div className="flex flex-wrap items-center gap-1.5 shrink-0">
            {activePreset && !isAddingPreset && (
              <button
                type="button"
                disabled={presetBusy || !canSavePreset}
                onClick={() => handleUpdateActivePreset(activePreset)}
                className="inline-flex items-center gap-1.5 px-2.5 py-1.5 rounded-lg bg-brand-input hover:bg-brand-border border border-brand-border text-[11px] font-bold text-brand-text disabled:opacity-45 cursor-pointer transition-colors max-w-[200px]"
                title={t("watermark.libraryUpdateActive", { name: activePreset.name })}
              >
                <Save className="w-3 h-3 text-brand-accent shrink-0" />
                <span className="truncate">
                  {t("watermark.libraryUpdateActive", { name: activePreset.name })}
                </span>
              </button>
            )}
            {!isAddingPreset && (
              <button
                type="button"
                disabled={presetBusy || !canSavePreset}
                onClick={() => {
                  setIsAddingPreset(true);
                  setRenamingPresetId(null);
                  setNewPresetName("");
                }}
                className="inline-flex items-center gap-1 px-2.5 py-1.5 rounded-lg bg-brand-accent/15 hover:bg-brand-accent/25 border border-brand-accent/50 text-[11px] font-bold text-brand-accent disabled:opacity-40 disabled:cursor-not-allowed cursor-pointer transition-colors"
              >
                <Plus className="w-3.5 h-3.5 shrink-0" />
                <span>
                  {presets.length === 0
                    ? t("watermark.librarySaveCurrent")
                    : t("watermark.librarySaveNew")}
                </span>
              </button>
            )}
          </div>
        </div>

        {/* Inline save new preset bar */}
        {isAddingPreset && (
          <div className="flex flex-wrap items-center gap-2 pt-0.5">
            <input
              type="text"
              autoFocus
              value={newPresetName}
              onChange={(e) => setNewPresetName(e.target.value)}
              onKeyDown={(e) => {
                if (e.key === "Enter") void handleSaveNewPreset();
                if (e.key === "Escape") setIsAddingPreset(false);
              }}
              placeholder={t("watermark.libraryNamePlaceholder")}
              className="flex-1 min-w-[180px] px-3 py-1.5 rounded-lg bg-brand-input border border-brand-accent/60 text-xs text-brand-text placeholder:text-brand-muted/60 focus:outline-none"
            />
            <button
              type="button"
              disabled={presetBusy || !newPresetName.trim()}
              onClick={() => void handleSaveNewPreset()}
              className="inline-flex items-center gap-1.5 px-3 py-1.5 rounded-lg bg-brand-accent hover:bg-brand-accent-hover text-[var(--brand-on-accent)] text-xs font-bold disabled:opacity-45 cursor-pointer transition-colors"
            >
              {presetBusy ? <Loader2 className="w-3.5 h-3.5 animate-spin" /> : <Check className="w-3.5 h-3.5" />}
              <span>{t("watermark.librarySaveBtn")}</span>
            </button>
            <button
              type="button"
              onClick={() => setIsAddingPreset(false)}
              className="px-2.5 py-1.5 rounded-lg border border-brand-border text-xs text-brand-muted hover:text-brand-text cursor-pointer transition-colors"
            >
              {t("watermark.libraryCancelBtn")}
            </button>
          </div>
        )}

        {/* Preset cards or empty hint */}
        {presets.length === 0 ? (
          !isAddingPreset && (
            <p className="text-[11px] text-brand-muted leading-relaxed">
              {t("watermark.libraryEmptyHint")}
            </p>
          )
        ) : (
          <div className="flex flex-wrap gap-2.5">
            {presets.map((preset) => {
              const isActive = preset.id === config.active_preset_id;
              const isRenaming = renamingPresetId === preset.id;
              const isConfirmDelete = confirmDeleteId === preset.id;
              const thumbSrc =
                preset.config.rendered_png_path && isTauri()
                  ? `${convertFileSrc(preset.config.rendered_png_path)}?v=${encodeURIComponent(
                      preset.updated_at
                    )}`
                  : null;
              return (
                <div
                  key={preset.id}
                  className={`group w-[176px] rounded-xl border p-2 space-y-1.5 transition-all ${
                    isActive
                      ? "bg-brand-accent/10 border-brand-accent/70 shadow-sm"
                      : "bg-brand-input/50 border-brand-border hover:border-brand-border-light"
                  }`}
                >
                  <button
                    type="button"
                    disabled={presetBusy}
                    onClick={() => void handleActivatePreset(preset.id)}
                    className="w-full h-12 rounded-lg bg-[#141418] border border-brand-border flex items-center justify-center p-1.5 overflow-hidden cursor-pointer"
                    title={preset.name}
                  >
                    {thumbSrc ? (
                      <img
                        src={thumbSrc}
                        alt={preset.name}
                        className="max-w-full max-h-full object-contain"
                      />
                    ) : (
                      <span className="text-[11px] font-bold text-white/80 truncate px-1">
                        {preset.config.text || preset.name}
                      </span>
                    )}
                  </button>

                  {isRenaming ? (
                    <div className="flex items-center gap-1">
                      <input
                        type="text"
                        autoFocus
                        value={renameDraft}
                        onChange={(e) => setRenameDraft(e.target.value)}
                        onKeyDown={(e) => {
                          if (e.key === "Enter") void handleRenamePreset(preset);
                          if (e.key === "Escape") setRenamingPresetId(null);
                        }}
                        className="flex-1 min-w-0 px-1.5 py-0.5 rounded bg-brand-input border border-brand-accent/60 text-[11px] text-brand-text focus:outline-none"
                      />
                      <button
                        type="button"
                        onClick={() => void handleRenamePreset(preset)}
                        className="p-0.5 text-emerald-400 hover:text-emerald-300 cursor-pointer"
                      >
                        <Check className="w-3.5 h-3.5" />
                      </button>
                    </div>
                  ) : (
                    <div className="flex items-center justify-between gap-1">
                      <button
                        type="button"
                        onClick={() => void handleActivatePreset(preset.id)}
                        className="flex items-center gap-1.5 min-w-0 flex-1 text-left cursor-pointer"
                        title={preset.name}
                      >
                        {isActive && (
                          <span
                            className="w-1.5 h-1.5 rounded-full bg-brand-accent shrink-0"
                            title={t("watermark.libraryActiveBadge")}
                          />
                        )}
                        <span className="text-xs font-bold text-brand-text truncate">
                          {preset.name}
                        </span>
                      </button>
                      <div className="flex items-center gap-0.5 shrink-0">
                        <button
                          type="button"
                          onClick={() => {
                            setRenamingPresetId(preset.id);
                            setRenameDraft(preset.name);
                            setIsAddingPreset(false);
                          }}
                          title={t("watermark.libraryRenameTitle")}
                          className="p-1 rounded text-brand-muted hover:text-brand-text hover:bg-brand-border/60 cursor-pointer transition-colors"
                        >
                          <Pencil className="w-3 h-3" />
                        </button>
                        <button
                          type="button"
                          onClick={() => void handleDeletePreset(preset.id)}
                          title={
                            isConfirmDelete
                              ? t("watermark.libraryDeleteConfirm")
                              : t("watermark.libraryDeleteTitle")
                          }
                          className={`rounded text-[10px] font-bold cursor-pointer transition-colors ${
                            isConfirmDelete
                              ? "px-1.5 py-0.5 bg-rose-500/20 text-rose-400 border border-rose-500/40"
                              : "p-1 text-brand-muted hover:text-rose-400 hover:bg-rose-500/10"
                          }`}
                        >
                          {isConfirmDelete ? (
                            t("watermark.libraryDeleteConfirm")
                          ) : (
                            <Trash2 className="w-3 h-3" />
                          )}
                        </button>
                      </div>
                    </div>
                  )}
                </div>
              );
            })}
          </div>
        )}
      </div>

      {/* 2-column responsive layout */}
      <div className="grid grid-cols-1 xl:grid-cols-12 gap-5 items-start">
        {/* LEFT COLUMN: Controls with progressive disclosure */}
        <div className="xl:col-span-5 space-y-4">
          {/* Mode segmented control */}
          <div className="bg-brand-card p-4 rounded-xl border border-brand-border space-y-2.5">
            <label className="block text-[11px] font-bold uppercase tracking-wider text-brand-muted">
              {t("watermark.modeLabel")}
            </label>
            <div className="grid grid-cols-3 gap-1 p-1 rounded-lg bg-brand-black/60 border border-brand-border">
              {(
                [
                  { id: "text", label: t("watermark.modeText"), icon: Type },
                  { id: "image", label: t("watermark.modeImage"), icon: ImageIcon },
                  { id: "combo", label: t("watermark.modeCombo"), icon: Layers },
                ] as { id: WatermarkMode; label: string; icon: React.ComponentType<{ className?: string }> }[]
              ).map(({ id, label, icon: Icon }) => {
                const active = config.mode === id;
                return (
                  <button
                    key={id}
                    type="button"
                    onClick={() => update({ mode: id })}
                    className={`py-2 px-2 rounded-md text-xs font-bold flex items-center justify-center gap-1.5 transition-all cursor-pointer whitespace-nowrap ${
                      active
                        ? "bg-brand-accent text-[var(--brand-on-accent)] shadow-sm"
                        : "text-brand-muted hover:text-brand-text"
                    }`}
                  >
                    <Icon className="w-3.5 h-3.5 shrink-0" />
                    <span>{label}</span>
                  </button>
                );
              })}
            </div>
          </div>

          {/* Text block (text | combo) */}
          {showTextControls && (
            <div className="bg-brand-card p-4 rounded-xl border border-brand-border space-y-3.5">
              <div className="text-[11px] font-bold uppercase tracking-wider text-brand-muted">
                {t("watermark.textSection")}
              </div>
              <input
                type="text"
                value={config.text}
                onChange={(e) => update({ text: e.target.value })}
                placeholder={t("watermark.textPlaceholder")}
                className="w-full px-3 py-2 rounded-lg bg-brand-input border border-brand-border text-xs text-brand-text placeholder:text-brand-muted/60 focus:outline-none focus:border-brand-accent"
              />

              <div className="space-y-1.5">
                <label className="text-[11px] text-brand-muted">{t("watermark.fontLabel")}</label>
                <select
                  value={config.font_family}
                  onChange={(e) => update({ font_family: e.target.value })}
                  style={{ fontFamily: `"${config.font_family}", sans-serif` }}
                  className="w-full px-3 py-2 rounded-lg bg-brand-input border border-brand-border text-xs text-brand-text focus:outline-none focus:border-brand-accent cursor-pointer"
                >
                  {fonts.map((f) => (
                    <option key={f} value={f} style={{ fontFamily: `"${f}", sans-serif` }}>
                      {f}
                    </option>
                  ))}
                </select>
              </div>

              {/* Font size slider: frame scale in text mode, text-vs-logo ratio in combo mode */}
              {config.mode === "text" ? (
                <div className="space-y-1.5">
                  <div className="flex items-center justify-between text-xs">
                    <span className="text-brand-text">{t("watermark.fontSizeLabel")}</span>
                    <span className="font-mono font-bold text-brand-accent">
                      {Math.round(config.scale_pct)}%
                    </span>
                  </div>
                  <input
                    type="range"
                    min={4}
                    max={40}
                    step={1}
                    value={config.scale_pct}
                    onChange={(e) => update({ scale_pct: Number(e.target.value) })}
                    className="w-full accent-brand-accent cursor-pointer"
                  />
                </div>
              ) : (
                <div className="space-y-1.5">
                  <div className="flex items-center justify-between text-xs">
                    <span className="text-brand-text">{t("watermark.textSizeRatioLabel")}</span>
                    <span className="font-mono font-bold text-brand-accent">
                      {Math.round(config.text_size_pct ?? 100)}%
                    </span>
                  </div>
                  <input
                    type="range"
                    min={40}
                    max={180}
                    step={5}
                    value={config.text_size_pct ?? 100}
                    onChange={(e) => update({ text_size_pct: Number(e.target.value) })}
                    className="w-full accent-brand-accent cursor-pointer"
                  />
                </div>
              )}

              {/* Combo layout position (only in Logo + Text mode) */}
              {config.mode === "combo" && (
                <div className="space-y-1.5">
                  <label className="block text-[11px] text-brand-muted">
                    {t("watermark.comboLayoutLabel")}
                  </label>
                  <div className="grid grid-cols-4 gap-1 p-1 rounded-lg bg-brand-black/60 border border-brand-border">
                    {(
                      [
                        { id: "left", label: t("watermark.comboLeft") },
                        { id: "right", label: t("watermark.comboRight") },
                        { id: "top", label: t("watermark.comboTop") },
                        { id: "bottom", label: t("watermark.comboBottom") },
                      ] as { id: WatermarkComboLayout; label: string }[]
                    ).map(({ id, label }) => {
                      const active = (config.combo_layout ?? "right") === id;
                      return (
                        <button
                          key={id}
                          type="button"
                          onClick={() => update({ combo_layout: id })}
                          className={`py-1.5 px-1.5 rounded-md text-[11px] font-bold transition-colors cursor-pointer whitespace-nowrap ${
                            active
                              ? "bg-brand-accent text-[var(--brand-on-accent)] shadow-sm"
                              : "text-brand-muted hover:text-brand-text"
                          }`}
                        >
                          {label}
                        </button>
                      );
                    })}
                  </div>
                </div>
              )}

              {/* Compact style row: Bold, Color presets + picker, Shadow, Outline */}
              <div className="flex flex-wrap items-center justify-between gap-2 pt-0.5">
                <div className="flex items-center gap-1.5">
                  <button
                    type="button"
                    onClick={() =>
                      update({ font_weight: config.font_weight === "bold" ? "normal" : "bold" })
                    }
                    aria-pressed={config.font_weight === "bold"}
                    title={t("watermark.boldLabel")}
                    className={`p-1.5 rounded-lg border transition-colors cursor-pointer ${
                      config.font_weight === "bold"
                        ? "bg-brand-accent/15 border-brand-accent/60 text-brand-accent"
                        : "bg-brand-input border-brand-border text-brand-muted hover:text-brand-text"
                    }`}
                  >
                    <Bold className="w-3.5 h-3.5" />
                  </button>
                  <button
                    type="button"
                    onClick={() => update({ shadow_enabled: !config.shadow_enabled })}
                    aria-pressed={config.shadow_enabled}
                    className={`px-2 py-1 rounded-lg border text-[11px] font-bold transition-colors cursor-pointer ${
                      config.shadow_enabled
                        ? "bg-brand-accent/15 border-brand-accent/60 text-brand-accent"
                        : "bg-brand-input border-brand-border text-brand-muted hover:text-brand-text"
                    }`}
                  >
                    {t("watermark.shadowLabel")}
                  </button>
                  <button
                    type="button"
                    onClick={() => update({ outline_enabled: !config.outline_enabled })}
                    aria-pressed={config.outline_enabled}
                    className={`px-2 py-1 rounded-lg border text-[11px] font-bold transition-colors cursor-pointer ${
                      config.outline_enabled
                        ? "bg-brand-accent/15 border-brand-accent/60 text-brand-accent"
                        : "bg-brand-input border-brand-border text-brand-muted hover:text-brand-text"
                    }`}
                  >
                    {t("watermark.outlineLabel")}
                  </button>
                </div>

                <div className="flex items-center gap-1">
                  {COLOR_PRESETS.map((hex) => (
                    <button
                      key={hex}
                      type="button"
                      onClick={() => update({ text_color: hex })}
                      title={hex}
                      className={`w-5 h-5 rounded-full border transition-transform cursor-pointer ${
                        config.text_color.toUpperCase() === hex
                          ? "border-brand-accent scale-110 ring-1 ring-brand-accent/50"
                          : "border-brand-border hover:scale-105"
                      }`}
                      style={{ backgroundColor: hex }}
                    />
                  ))}
                  <input
                    type="color"
                    value={config.text_color}
                    onChange={(e) => update({ text_color: e.target.value })}
                    title={t("watermark.colorLabel")}
                    className="w-6 h-6 rounded cursor-pointer bg-transparent border-0 p-0"
                  />
                </div>
              </div>
            </div>
          )}

          {/* Logo block (image | combo) */}
          {showLogoControls && (
            <div className="bg-brand-card p-4 rounded-xl border border-brand-border space-y-3.5">
              <div className="text-[11px] font-bold uppercase tracking-wider text-brand-muted">
                {t("watermark.logoSection")}
              </div>

              <div className="flex items-center gap-3">
                <div
                  className="w-16 h-16 rounded-lg border border-brand-border shrink-0 flex items-center justify-center overflow-hidden"
                  style={{
                    backgroundImage:
                      "linear-gradient(45deg, #2a2a2e 25%, transparent 25%), linear-gradient(-45deg, #2a2a2e 25%, transparent 25%), linear-gradient(45deg, transparent 75%, #2a2a2e 75%), linear-gradient(-45deg, transparent 75%, #2a2a2e 75%)",
                    backgroundSize: "12px 12px",
                    backgroundPosition: "0 0, 0 6px, 6px -6px, -6px 0",
                    backgroundColor: "#1e1e22",
                  }}
                >
                  {logoDataUrl ? (
                    <img
                      src={logoDataUrl}
                      alt="Logo"
                      className="max-w-full max-h-full object-contain p-1"
                    />
                  ) : (
                    <ImageIcon className="w-5 h-5 text-brand-muted/50" />
                  )}
                </div>

                <div className="flex-1 min-w-0 space-y-2">
                  <div className="flex flex-wrap items-center gap-2">
                    <input
                      ref={fileInputRef}
                      type="file"
                      accept="image/png,image/webp,.png,.webp"
                      onChange={handleUploadLogo}
                      className="hidden"
                    />
                    <button
                      type="button"
                      onClick={handlePickLogoClick}
                      className="inline-flex items-center gap-1.5 px-3 py-1.5 rounded-lg bg-brand-input hover:bg-brand-border border border-brand-border text-xs font-bold text-brand-text cursor-pointer transition-colors"
                    >
                      <Upload className="w-3.5 h-3.5 text-brand-accent" />
                      <span>{t("watermark.uploadLogo")}</span>
                    </button>
                    {logoDataUrl && (
                      <button
                        type="button"
                        onClick={handleClearLogo}
                        className="inline-flex items-center gap-1 px-2.5 py-1.5 rounded-lg border border-brand-border text-xs text-brand-muted hover:text-rose-400 hover:border-rose-500/40 cursor-pointer transition-colors"
                      >
                        <Trash2 className="w-3.5 h-3.5" />
                        <span>{t("watermark.clearLogo")}</span>
                      </button>
                    )}
                  </div>
                  {!logoDataUrl && (
                    <p className="text-[11px] text-brand-muted">{t("watermark.noLogoHint")}</p>
                  )}
                </div>
              </div>

              {/* Qwen 2.1 RGBA Logo Generator */}
              <div className="pt-3 border-t border-brand-border/70 space-y-2">
                <div className="flex items-center gap-1.5 text-[11px] font-bold text-brand-text">
                  <Sparkles className="w-3.5 h-3.5 text-brand-accent" />
                  <span>{t("watermark.genTitle")}</span>
                </div>
                <div className="flex gap-2">
                  <input
                    type="text"
                    value={genPrompt}
                    disabled={!isQwen21Installed || isGeneratingLogo}
                    onChange={(e) => setGenPrompt(e.target.value)}
                    onKeyDown={(e) => {
                      if (e.key === "Enter") handleGenerateLogo();
                    }}
                    placeholder={t("watermark.genPlaceholder")}
                    className="flex-1 min-w-0 px-3 py-1.5 rounded-lg bg-brand-input border border-brand-border text-xs text-brand-text placeholder:text-brand-muted/60 focus:outline-none focus:border-brand-accent disabled:opacity-50"
                  />
                  <button
                    type="button"
                    disabled={!isQwen21Installed || isGeneratingLogo || !genPrompt.trim()}
                    onClick={handleGenerateLogo}
                    className="shrink-0 inline-flex items-center gap-1.5 px-3 py-1.5 rounded-lg bg-brand-accent hover:bg-brand-accent-hover disabled:opacity-45 disabled:cursor-not-allowed text-[var(--brand-on-accent)] text-xs font-bold cursor-pointer transition-colors"
                  >
                    {isGeneratingLogo ? (
                      <>
                        <Loader2 className="w-3.5 h-3.5 animate-spin" />
                        <span>{t("watermark.genBusy")}</span>
                      </>
                    ) : (
                      <>
                        <Sparkles className="w-3.5 h-3.5" />
                        <span>{t("watermark.genBtn")}</span>
                      </>
                    )}
                  </button>
                </div>
                {!isQwen21Installed && (
                  <p className="text-[11px] text-amber-400/90 leading-snug">
                    {t("watermark.genNeedsQwen")}
                  </p>
                )}
                {genMessage && (
                  <p
                    className={`text-[11px] leading-snug ${
                      genMessage.kind === "ok"
                        ? "text-emerald-400"
                        : genMessage.kind === "warn"
                        ? "text-amber-400"
                        : "text-rose-400"
                    }`}
                  >
                    {genMessage.text}
                  </p>
                )}
              </div>
            </div>
          )}

          {/* Geometry block */}
          <div className="bg-brand-card p-4 rounded-xl border border-brand-border space-y-3.5">
            <div className="text-[11px] font-bold uppercase tracking-wider text-brand-muted">
              {t("watermark.geometrySection")}
            </div>

            {config.mode !== "text" && (
              <div className="space-y-1.5">
                <div className="flex items-center justify-between text-xs">
                  <span className="text-brand-text">{t("watermark.scaleLabel")}</span>
                  <span className="font-mono font-bold text-brand-accent">
                    {Math.round(config.scale_pct)}%
                  </span>
                </div>
                <input
                  type="range"
                  min={4}
                  max={40}
                  step={1}
                  value={config.scale_pct}
                  onChange={(e) => update({ scale_pct: Number(e.target.value) })}
                  className="w-full accent-brand-accent cursor-pointer"
                />
              </div>
            )}

            <div className="space-y-1.5">
              <div className="flex items-center justify-between text-xs">
                <span className="text-brand-text">{t("watermark.opacityLabel")}</span>
                <span className="font-mono font-bold text-brand-accent">
                  {Math.round(config.opacity * 100)}%
                </span>
              </div>
              <input
                type="range"
                min={15}
                max={100}
                step={5}
                value={Math.round(config.opacity * 100)}
                onChange={(e) => update({ opacity: Number(e.target.value) / 100 })}
                className="w-full accent-brand-accent cursor-pointer"
              />
            </div>

            <div className="flex items-center justify-between gap-3 pt-1">
              <span className="text-xs text-brand-text">{t("watermark.anchorLabel")}</span>
              <div className="flex items-center gap-1">
                {QUICK_ANCHORS.map((a) => {
                  const active = config.anchor === a.id;
                  return (
                    <button
                      key={a.id}
                      type="button"
                      onClick={() => update({ anchor: a.id })}
                      className={`w-8 h-8 rounded-lg border text-sm font-bold flex items-center justify-center transition-colors cursor-pointer ${
                        active
                          ? "bg-brand-accent text-[var(--brand-on-accent)] border-brand-accent"
                          : "bg-brand-input border-brand-border text-brand-muted hover:text-brand-text"
                      }`}
                    >
                      {a.glyph}
                    </button>
                  );
                })}
              </div>
            </div>
            {config.anchor === "custom" && (
              <p className="text-[11px] text-brand-muted text-right">
                {t("watermark.anchorCustom")} ({Math.round(config.pos_x_pct * 100)}%,{" "}
                {Math.round(config.pos_y_pct * 100)}%)
              </p>
            )}
          </div>
        </div>

        {/* RIGHT COLUMN: Sticky Interactive Preview Canvas */}
        <div className="xl:col-span-7 xl:sticky xl:top-4 space-y-3">
          <div className="bg-brand-card p-4 rounded-xl border border-brand-border space-y-3">
            {/* Compact top toolbar: Aspect + Backdrop */}
            <div className="flex flex-wrap items-center justify-between gap-2">
              <div className="flex flex-wrap items-center gap-1 p-0.5 rounded-lg bg-brand-black/60 border border-brand-border">
                {(["16:9", "9:16", "1:1", "4:3", "3:4", "3:2", "2:3", "21:9"] as PreviewAspect[]).map((asp) => (
                  <button
                    key={asp}
                    type="button"
                    onClick={() => setPreviewAspect(asp)}
                    className={`px-2 py-1 rounded-md text-[11px] font-bold transition-colors cursor-pointer ${
                      previewAspect === asp
                        ? "bg-brand-accent text-[var(--brand-on-accent)]"
                        : "text-brand-muted hover:text-brand-text"
                    }`}
                  >
                    {asp}
                  </button>
                ))}
              </div>

              <div className="flex items-center gap-1 p-0.5 rounded-lg bg-brand-black/60 border border-brand-border">
                {(
                  [
                    { id: "dark", label: t("watermark.bgDark") },
                    { id: "light", label: t("watermark.bgLight") },
                    { id: "gradient", label: t("watermark.bgGradient") },
                  ] as { id: PreviewBackdrop; label: string }[]
                ).map((bg) => (
                  <button
                    key={bg.id}
                    type="button"
                    onClick={() => setBackdrop(bg.id)}
                    className={`px-2.5 py-1 rounded-md text-[11px] font-bold transition-colors cursor-pointer ${
                      backdrop === bg.id
                        ? "bg-brand-input text-brand-text border border-brand-border"
                        : "text-brand-muted hover:text-brand-text"
                    }`}
                  >
                    {bg.label}
                  </button>
                ))}
              </div>
            </div>

            {/* Frame preview box — fixed stage height so switching aspect ratio never jumps layout */}
            <div
              ref={stageRef}
              className="w-full h-[380px] rounded-xl bg-brand-black/50 border border-brand-border/70 flex items-center justify-center p-3 overflow-hidden"
            >
              <div
                ref={canvasBoxRef}
                onPointerMove={handlePointerMove}
                onPointerUp={stopDragging}
                onPointerCancel={stopDragging}
                onPointerLeave={stopDragging}
                style={{
                  width: `${previewBoxSize.width}px`,
                  height: `${previewBoxSize.height}px`,
                }}
                className={`relative shrink-0 rounded-lg border border-brand-border shadow-xl overflow-hidden select-none touch-none ${backdropStyle}`}
              >
                {/* Snap guides when dragging near center */}
                {isDragging && snapGuides.x && (
                  <div className="pointer-events-none absolute inset-y-0 left-1/2 -translate-x-px w-px bg-brand-accent/70" />
                )}
                {isDragging && snapGuides.y && (
                  <div className="pointer-events-none absolute inset-x-0 top-1/2 -translate-y-px h-px bg-brand-accent/70" />
                )}

                {renderedPreview && placement ? (
                  <img
                    src={renderedPreview.dataUrl}
                    alt="Watermark preview"
                    draggable={false}
                    onPointerDown={(e) => {
                      e.currentTarget.setPointerCapture?.(e.pointerId);
                      setIsDragging(true);
                    }}
                    style={{
                      left: `${(placement.x / frameDims.w) * 100}%`,
                      top: `${(placement.y / frameDims.h) * 100}%`,
                      width: `${(placement.w / frameDims.w) * 100}%`,
                      height: `${(placement.h / frameDims.h) * 100}%`,
                      opacity: config.opacity,
                    }}
                    className={`absolute object-contain ${
                      isDragging ? "cursor-grabbing ring-1 ring-brand-accent/70 rounded" : "cursor-grab"
                    }`}
                  />
                ) : (
                  <div className="absolute inset-0 flex items-center justify-center p-6 text-center">
                    <span
                      className={`text-xs font-medium max-w-xs ${
                        backdrop === "light" ? "text-black/50" : "text-white/45"
                      }`}
                    >
                      {t("watermark.previewEmpty")}
                    </span>
                  </div>
                )}
              </div>
            </div>

            <p className="text-[11px] text-brand-muted text-center">
              {t("watermark.previewHint")}
            </p>
          </div>
        </div>
      </div>
    </div>
  );
};
