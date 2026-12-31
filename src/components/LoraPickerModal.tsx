import React, { useEffect, useMemo, useState } from "react";
import {
  Check,
  Layers,
  Loader2,
  Plus,
  Search,
  Sparkles,
  Trash2,
  X,
} from "lucide-react";
import { LoraRegistryItem } from "../types/lora";
import { ImageBaseModel, LoRAMode, LoraItem, MainSection } from "../types/prompt";
import { useI18n } from "../i18n";

interface LoraPickerModalProps {
  isOpen: boolean;
  onClose: () => void;
  section: MainSection;
  activeTab?: string;
  imageBaseModel?: ImageBaseModel;
  loraMode: LoRAMode;
  loras: LoraItem[];
  registryLoras: LoraRegistryItem[];
  isLoadingLoras: boolean;
  onLoraModeChange?: (mode: LoRAMode) => void;
  hideModeToggle?: boolean;
  onPickLora: (item: LoraRegistryItem) => void;
  onAddManualLora: (rawName: string) => void;
  onRemoveLora: (id: string) => void;
  onLoraWeightChange: (id: string, weight: number) => void;
  onClearAllLoras: () => void;
  getLoraBounds: (
    lora: LoraItem,
    registry: LoraRegistryItem[]
  ) => { min: number; max: number; step: number };
}

import {
  classifyImageLoraFamily,
  formatLoraDescription,
  formatLoraDisplayName,
  isVideoPreviewSrc as isVideoPreview,
  resolveLoraPreviewSrc as resolvePreviewSrc,
} from "../utils/loraPreview";

function normalizeLoraModeTab(tab?: string): string | null {
  if (!tab) return null;
  const t = tab.toLowerCase();
  if (t === "inpaint" || t === "edit") return "edit";
  if (t === "txt2img" || t === "ref2img" || t === "charsheet" || t === "txt2vid" || t === "img2vid" || t === "flf2vid" || t === "ref2vid") {
    return t;
  }
  return null;
}

const LORA_MODES: { id: LoRAMode; labelKey: "assets.loraPicker.modeAuto" | "assets.loraPicker.modeManual" | "assets.loraPicker.modeOff"; hintKey: "assets.loraPicker.modeAutoHint" | "assets.loraPicker.modeManualHint" | "assets.loraPicker.modeOffHint" }[] = [
  { id: "auto", labelKey: "assets.loraPicker.modeAuto", hintKey: "assets.loraPicker.modeAutoHint" },
  { id: "manual", labelKey: "assets.loraPicker.modeManual", hintKey: "assets.loraPicker.modeManualHint" },
  { id: "off", labelKey: "assets.loraPicker.modeOff", hintKey: "assets.loraPicker.modeOffHint" },
];

export const LoraPickerModal: React.FC<LoraPickerModalProps> = ({
  isOpen,
  onClose,
  section,
  activeTab,
  imageBaseModel = "base",
  loraMode,
  loras,
  registryLoras,
  isLoadingLoras,
  onLoraModeChange,
  hideModeToggle = false,
  onPickLora,
  onAddManualLora,
  onRemoveLora,
  onLoraWeightChange,
  onClearAllLoras,
  getLoraBounds,
}) => {
  const { t, isRu } = useI18n();
  const [search, setSearch] = useState("");
  const [onlyNsfw, setOnlyNsfw] = useState(false);
  const [showAllModes, setShowAllModes] = useState(false);
  const [hoveredPreview, setHoveredPreview] = useState<{
    src: string;
    name: string;
    x: number;
    y: number;
  } | null>(null);

  useEffect(() => {
    if (!isOpen) {
      setHoveredPreview(null);
      return;
    }
    const onKeyDown = (e: KeyboardEvent) => {
      if (e.key === "Escape") {
        onClose();
      }
    };
    window.addEventListener("keydown", onKeyDown);
    return () => window.removeEventListener("keydown", onKeyDown);
  }, [isOpen, onClose]);

  const targetCategory = section === "videos" ? "video" : "image";
  const isMossActive = section === "images" && imageBaseModel === "moss_mix";
  const isQwen21Active = section === "images" && imageBaseModel === "qwen_21";
  const isIdeogram46Active = section === "images" && imageBaseModel === "ideogram46";
  const normalizedMode = normalizeLoraModeTab(activeTab);

  const { installedMatches, uninstalledMatches } = useMemo(() => {
    const q = search.trim().toLowerCase();
    const categoryLoras = registryLoras.filter((l) => {
      if (l.category.toLowerCase() !== targetCategory) return false;
      if (targetCategory === "image") {
        const fam = classifyImageLoraFamily(l);
        if (isIdeogram46Active) {
          if (fam !== "ideogram46") return false;
          if (l.filename.toLowerCase() === "ideogram-4.6-dev-outpaint.safetensors") {
            return false;
          }
        } else if (isMossActive) {
          if (fam !== "moss") return false;
          if (l.filename.toLowerCase() === "moss_image_edit_lora_rank_64_bf16.safetensors") {
            return false;
          }
        } else if (isQwen21Active) {
          if (fam !== "qwen21") return false;
          if (l.filename.toLowerCase() === "chatrlabs-omni-turbo-8step-fp32.safetensors") {
            return false;
          }
        } else if (fam !== "klein9b") {
          return false;
        }
      }
      return true;
    });
    const filtered = categoryLoras.filter((l) => {
      if (!showAllModes && normalizedMode && l.modes && l.modes.length > 0) {
        if (!l.modes.some((m) => m.toLowerCase() === normalizedMode)) {
          return false;
        }
      }
      if (onlyNsfw && !l.nsfw) return false;
      if (!q) return true;
      return (
        l.name.toLowerCase().includes(q) ||
        l.filename.toLowerCase().includes(q) ||
        l.description.toLowerCase().includes(q) ||
        (l.description_en || "").toLowerCase().includes(q) ||
        (l.manual_usage || "").toLowerCase().includes(q) ||
        (l.manual_usage_en || "").toLowerCase().includes(q) ||
        l.tags.some((t) => t.toLowerCase().includes(q)) ||
        l.trigger_words.some((tw) => tw.toLowerCase().includes(q))
      );
    });
    return {
      installedMatches: filtered.filter((l) => l.is_installed),
      uninstalledMatches: q ? filtered.filter((l) => !l.is_installed).slice(0, 6) : [],
    };
  }, [registryLoras, targetCategory, isIdeogram46Active, isMossActive, isQwen21Active, normalizedMode, showAllModes, search, onlyNsfw]);

  if (!isOpen) return null;

  const handleThumbEnter = (
    e: React.MouseEvent<HTMLElement>,
    src: string,
    name: string
  ) => {
    const rect = e.currentTarget.getBoundingClientRect();
    const footerH = 36;
    const previewSize = Math.min(540, Math.max(320, window.innerWidth - 40));
    const maxHeight = Math.min(540, Math.max(260, window.innerHeight - 64 - footerH));
    const spaceRight = window.innerWidth - rect.right - 28;
    const x =
      spaceRight >= previewSize
        ? rect.right + 12
        : Math.max(16, Math.min(rect.left - previewSize - 12, window.innerWidth - previewSize - 16));
    const y = Math.min(window.innerHeight - maxHeight - footerH - 16, Math.max(16, rect.top - 40));
    setHoveredPreview({ src, name, x, y });
  };

  const findRegistryMatch = (lora: LoraItem) =>
    registryLoras.find(
      (r) =>
        r.id === lora.id ||
        r.filename.toLowerCase() === lora.filename.toLowerCase()
    );

  const activeCount = loraMode === "off" ? 0 : loras.length;
  const trimmedSearch = search.trim();

  return (
    <div
      className="fixed inset-0 z-50 flex items-center justify-center bg-black/75 backdrop-blur-sm p-4 select-none"
      onMouseDown={(e) => {
        if (e.target === e.currentTarget) {
          onClose();
        }
      }}
      role="dialog"
      aria-modal="true"
      aria-label={t("assets.loraPicker.ariaLabel")}
    >
      <div className="w-full max-w-4xl h-[78vh] max-h-[680px] bg-brand-card border border-brand-border rounded-xl shadow-2xl flex flex-col overflow-hidden">
        {/* Header */}
        <div className="shrink-0 px-5 py-3.5 border-b border-brand-border bg-brand-card flex flex-wrap items-center justify-between gap-3">
          <div className="flex items-center gap-2.5">
            <div className="w-8 h-8 rounded-lg bg-brand-accent/15 border border-brand-accent/40 flex items-center justify-center text-brand-accent">
              <Layers className="w-4 h-4" />
            </div>
            <div>
              <div className="flex items-center gap-2">
                <h2 className="text-sm font-bold text-white">
                  {t("assets.loraPicker.title")}
                </h2>
                <span className="text-[11px] px-2 py-0.5 rounded border font-medium bg-brand-accent/15 border-brand-accent/30 text-brand-accent">
                  {section === "videos"
                    ? t("assets.loraPicker.familyVideo")
                    : isIdeogram46Active
                    ? t("assets.loraPicker.familyIdeogram")
                    : isMossActive
                    ? t("assets.loraPicker.familyMoss")
                    : isQwen21Active
                    ? t("assets.loraPicker.familyQwen")
                    : t("assets.loraPicker.familyKlein")}
                </span>
              </div>
              <p className="text-[11px] text-brand-muted">
                {t("assets.loraPicker.hoverHint")}
              </p>
            </div>
          </div>

          <div className="flex items-center gap-3">
            {/* Mode Switcher */}
            {!hideModeToggle && onLoraModeChange && (
              <div className="inline-flex rounded-lg border border-brand-border bg-brand-input p-0.5">
                {LORA_MODES.map((m) => {
                  const active = loraMode === m.id;
                  return (
                    <button
                      key={m.id}
                      type="button"
                      onClick={() => onLoraModeChange(m.id)}
                      title={t(m.hintKey)}
                      className={`px-2.5 py-1 rounded-md text-xs font-semibold transition-all ${
                        active
                          ? "bg-brand-accent text-black font-bold shadow-sm"
                          : "text-brand-muted hover:text-white"
                      }`}
                    >
                      {t(m.labelKey)}
                    </button>
                  );
                })}
              </div>
            )}

            <button
              type="button"
              onClick={onClose}
              className="px-3 py-1.5 rounded-lg bg-brand-accent hover:bg-brand-accent-hover text-black text-xs font-bold transition-colors"
            >
              {t("assets.loraPicker.done")}
            </button>
          </div>
        </div>

        {/* Body: Left Library + Right Active List */}
        <div className="flex-1 min-h-0 min-w-0 grid grid-cols-1 md:grid-cols-[minmax(0,1.15fr)_minmax(0,0.85fr)] divide-y md:divide-y-0 md:divide-x divide-brand-border">
          {/* Left Column: Search & Available Installed LoRAs */}
          <div className="flex flex-col min-h-0 min-w-0 overflow-hidden bg-brand-black/40">
            <div className="shrink-0 p-3 border-b border-brand-border/80 flex items-center gap-2 min-w-0">
              <div className="relative flex-1 min-w-0">
                <Search className="w-3.5 h-3.5 text-brand-muted absolute left-2.5 top-1/2 -translate-y-1/2" />
                <input
                  type="text"
                  autoFocus
                  value={search}
                  onChange={(e) => setSearch(e.target.value)}
                  placeholder={t("assets.loraPicker.searchPlaceholder")}
                  className="w-full bg-brand-input border border-brand-border rounded-lg pl-8 pr-7 py-1.5 text-xs text-white placeholder-brand-muted focus:outline-none focus:border-brand-accent"
                />
                {search && (
                  <button
                    type="button"
                    onClick={() => setSearch("")}
                    className="absolute right-2 top-1/2 -translate-y-1/2 text-brand-muted hover:text-white"
                    title={t("assets.loraPicker.clearSearchTitle")}
                  >
                    <X className="w-3.5 h-3.5" />
                  </button>
                )}
              </div>

              <button
                type="button"
                aria-pressed={onlyNsfw}
                onClick={() => setOnlyNsfw((v) => !v)}
                className={`px-2.5 py-1.5 rounded-lg border text-xs font-bold transition-colors shrink-0 ${
                  onlyNsfw
                    ? "bg-rose-500/20 border-rose-500/60 text-rose-300"
                    : "bg-brand-input border-brand-border text-brand-muted hover:text-white"
                }`}
                title={t("assets.loraPicker.onlyNsfwTitle")}
              >
                18+
              </button>

              {normalizedMode && (
                <button
                  type="button"
                  aria-pressed={showAllModes}
                  onClick={() => setShowAllModes((v) => !v)}
                  className={`px-2.5 py-1.5 rounded-lg border text-[11px] font-semibold transition-colors shrink-0 ${
                    showAllModes
                      ? "bg-brand-accent/20 border-brand-accent/60 text-brand-accent"
                      : "bg-brand-input border-brand-border text-brand-muted hover:text-white"
                  }`}
                  title={t("assets.loraPicker.modeFilterTitle")}
                >
                  {showAllModes ? t("assets.loraPicker.allModes") : t("assets.loraPicker.forMode")}
                </button>
              )}
            </div>

            <div className="flex-1 overflow-y-auto p-3 space-y-1.5">
              {isLoadingLoras ? (
                <div className="py-10 text-center text-xs text-brand-muted flex items-center justify-center gap-2">
                  <Loader2 className="w-4 h-4 animate-spin text-brand-accent" />
                  <span>{t("assets.loraPicker.loading")}</span>
                </div>
              ) : installedMatches.length > 0 ? (
                installedMatches.map((item) => {
                  const existing = loras.find(
                    (l) => l.filename.toLowerCase() === item.filename.toLowerCase()
                  );
                  const isAdded = Boolean(existing);
                  const previewSrc = resolvePreviewSrc(item.preview_image || item.preview_url);
                  const isVid = isVideoPreview(previewSrc);

                  return (
                    <div
                      key={item.id}
                      className={`flex items-center gap-2.5 p-2 rounded-lg border transition-all ${
                        isAdded
                          ? "bg-brand-accent/10 border-brand-accent/50"
                          : "bg-brand-card/70 hover:bg-brand-input/90 border-brand-border/80 hover:border-brand-muted"
                      }`}
                    >
                      {/* Thumbnail with hover zoom */}
                      {previewSrc ? (
                        <div
                          className="w-10 h-10 rounded-md overflow-hidden border border-brand-border bg-black shrink-0 cursor-zoom-in"
                          onMouseEnter={(e) => handleThumbEnter(e, previewSrc, formatLoraDisplayName(item.name, isRu))}
                          onMouseLeave={() => setHoveredPreview(null)}
                        >
                          {isVid ? (
                            <video
                              src={previewSrc}
                              autoPlay
                              loop
                              muted
                              playsInline
                              className="w-full h-full object-cover"
                            />
                          ) : (
                            <img
                              src={previewSrc}
                              alt={formatLoraDisplayName(item.name, isRu)}
                              className="w-full h-full object-cover"
                            />
                          )}
                        </div>
                      ) : (
                        <div className="w-10 h-10 rounded-md border border-brand-border/70 bg-black/50 shrink-0 flex items-center justify-center text-brand-muted/50">
                          <Layers className="w-4 h-4" />
                        </div>
                      )}

                      {/* Info */}
                      <div className="flex-1 min-w-0">
                        <div className="flex items-center gap-1.5">
                          <span className="text-xs font-bold text-white truncate">
                            {formatLoraDisplayName(item.name, isRu)}
                          </span>
                          {item.nsfw && (
                            <span className="text-[10px] px-1 py-0.5 rounded bg-rose-500/20 text-rose-300 font-bold leading-none shrink-0">
                              18+
                            </span>
                          )}
                        </div>
                        {(() => {
                          const descText = isRu
                            ? item.manual_usage || item.description
                            : item.manual_usage_en ||
                              formatLoraDescription(item.description, item.description_en, false);
                          return (
                            <p className="text-[11px] text-brand-muted truncate" title={descText}>
                              {descText || item.filename}
                            </p>
                          );
                        })()}
                      </div>

                      {/* Toggle / Pick Button */}
                      <button
                        type="button"
                        onClick={() => {
                          if (existing) {
                            onRemoveLora(existing.id);
                          } else {
                            onPickLora(item);
                          }
                        }}
                        className={`px-2.5 py-1.5 rounded-md text-[11px] font-bold flex items-center gap-1 shrink-0 transition-colors ${
                          isAdded
                            ? "bg-brand-accent/20 text-brand-accent border border-brand-accent/50 hover:bg-rose-500/20 hover:text-rose-300 hover:border-rose-500/40"
                            : "bg-brand-input hover:bg-brand-accent text-white hover:text-black border border-brand-border"
                        }`}
                        title={
                          isAdded
                            ? t("assets.loraPicker.removeFromSceneTitle")
                            : t("assets.loraPicker.addWithWeightTitle", { weight: item.default_weight.toFixed(2) })
                        }
                      >
                        {isAdded ? (
                          <>
                            <Check className="w-3 h-3" />
                            <span>{t("assets.loraPicker.connected")}</span>
                          </>
                        ) : (
                          <>
                            <Plus className="w-3 h-3" />
                            <span>{item.default_weight.toFixed(2)}</span>
                          </>
                        )}
                      </button>
                    </div>
                  );
                })
              ) : (
                <div className="py-8 px-3 text-xs text-brand-muted text-center">
                  {trimmedSearch
                    ? t("assets.loraPicker.emptySearch")
                    : t("assets.loraPicker.emptySection")}
                </div>
              )}

              {uninstalledMatches.length > 0 && (
                <div className="pt-2 mt-2 border-t border-brand-border/60 space-y-1">
                  <div className="text-[10px] uppercase tracking-wider text-brand-muted px-1">
                    {t("assets.loraPicker.notDownloadedHeader")}
                  </div>
                  {uninstalledMatches.map((item) => (
                    <div
                      key={item.id}
                      className="px-2.5 py-1.5 rounded-md bg-black/40 border border-brand-border/40 opacity-65 flex items-center justify-between gap-2"
                    >
                      <span className="text-[11px] text-gray-300 truncate">{formatLoraDisplayName(item.name, isRu)}</span>
                      <span className="text-[10px] text-brand-muted shrink-0">{t("assets.loraPicker.notDownloadedBadge")}</span>
                    </div>
                  ))}
                </div>
              )}

              {trimmedSearch &&
                !installedMatches.some(
                  (l) => l.filename.toLowerCase() === trimmedSearch.toLowerCase()
                ) && (
                  <button
                    type="button"
                    onClick={() => {
                      onAddManualLora(trimmedSearch);
                      setSearch("");
                    }}
                    className="w-full mt-2 py-2 px-3 bg-brand-input hover:bg-brand-border text-xs text-brand-accent font-semibold rounded-lg border border-brand-border text-left flex items-center gap-1.5"
                  >
                    <Plus className="w-3.5 h-3.5 shrink-0" />
                    <span className="truncate">{t("assets.loraPicker.addManualFile", { name: trimmedSearch })}</span>
                  </button>
                )}
            </div>
          </div>

          {/* Right Column: Active LoRAs & Weight Sliders */}
          <div className="flex flex-col min-h-0 bg-brand-input/30">
            <div className="shrink-0 px-3.5 py-3 border-b border-brand-border/80 flex items-center justify-between">
              <div className="flex items-center gap-2">
                <span className="text-xs font-bold text-white">
                  {t("assets.loraPicker.activeHeader")}
                </span>
                <span className="text-[11px] px-1.5 py-0.5 rounded bg-brand-accent/15 text-brand-accent font-mono font-bold">
                  {activeCount}
                </span>
              </div>

              {loras.length > 0 && loraMode !== "off" && (
                <button
                  type="button"
                  onClick={onClearAllLoras}
                  className="text-[11px] text-brand-muted hover:text-rose-400 flex items-center gap-1 transition-colors"
                  title={t("assets.loraPicker.clearAllTitle")}
                >
                  <Trash2 className="w-3 h-3" />
                  <span>{t("assets.loraPicker.clearAll")}</span>
                </button>
              )}
            </div>

            <div className="flex-1 overflow-y-auto p-3 space-y-2">
              {loraMode === "off" ? (
                <div className="p-4 rounded-xl bg-black/40 border border-brand-border/70 text-center space-y-3 my-4">
                  <p className="text-xs text-brand-muted leading-relaxed">
                    {t("assets.loraPicker.offNoticeBefore")}
                    <strong className="text-white">{t("assets.loraPicker.offNoticeBold")}</strong>
                    {t("assets.loraPicker.offNoticeAfter")}
                  </p>
                  {!hideModeToggle && onLoraModeChange && (
                    <div className="flex items-center justify-center gap-2">
                      <button
                        type="button"
                        onClick={() => onLoraModeChange("auto")}
                        className="px-3 py-1.5 rounded-lg bg-brand-accent/15 border border-brand-accent/50 text-brand-accent text-xs font-bold hover:bg-brand-accent/25 transition-colors flex items-center gap-1"
                      >
                        <Sparkles className="w-3.5 h-3.5" />
                        <span>{t("assets.loraPicker.enableAuto")}</span>
                      </button>
                      <button
                        type="button"
                        onClick={() => onLoraModeChange("manual")}
                        className="px-3 py-1.5 rounded-lg bg-brand-input border border-brand-border text-white text-xs font-semibold hover:border-brand-muted transition-colors"
                      >
                        {t("assets.loraPicker.manualMode")}
                      </button>
                    </div>
                  )}
                </div>
              ) : loras.length > 0 ? (
                loras.map((lora) => {
                  const { min, max, step } = getLoraBounds(lora, registryLoras);
                  const regMatch = findRegistryMatch(lora);
                  const previewSrc = resolvePreviewSrc(regMatch?.preview_image);

                  return (
                    <div
                      key={lora.id}
                      className="p-2.5 rounded-lg bg-brand-card border border-brand-accent/40 space-y-2 shadow-sm"
                    >
                      <div className="flex items-start justify-between gap-2">
                        <div className="flex items-center gap-2 min-w-0">
                          {previewSrc && (
                            <div
                              className="w-8 h-8 rounded overflow-hidden border border-brand-border bg-black shrink-0 cursor-zoom-in"
                              onMouseEnter={(e) => handleThumbEnter(e, previewSrc, formatLoraDisplayName(lora.name, isRu))}
                              onMouseLeave={() => setHoveredPreview(null)}
                            >
                              <img
                                src={previewSrc}
                                alt={formatLoraDisplayName(lora.name, isRu)}
                                className="w-full h-full object-cover"
                              />
                            </div>
                          )}
                          <div className="min-w-0">
                            {(() => {
                              const hasCyrillic = (text?: string | null) =>
                                Boolean(text && /[\u0410-\u042f\u0430-\u044f\u0401\u0451]/.test(text));
                              const localizedReason = isRu
                                ? hasCyrillic(lora.reason)
                                  ? lora.reason!.trim()
                                  : hasCyrillic(regMatch?.description)
                                  ? regMatch!.description.trim()
                                  : lora.isAutoSelected
                                  ? t("assets.loraPicker.autoReasonFallback")
                                  : ""
                                : formatLoraDescription(regMatch?.description, regMatch?.description_en, false) ||
                                  (lora.reason && !hasCyrillic(lora.reason) ? lora.reason.trim() : "") ||
                                  (lora.isAutoSelected ? t("assets.loraPicker.autoReasonFallback") : "");
                              return (
                                <>
                                  <div
                                    className="text-xs font-bold text-white truncate"
                                    title={formatLoraDisplayName(lora.name, isRu)}
                                  >
                                    {formatLoraDisplayName(lora.name, isRu)}
                                  </div>
                                  {localizedReason && (
                                    <div
                                      className="text-[11px] text-brand-muted line-clamp-2 leading-snug"
                                      title={localizedReason}
                                    >
                                      {localizedReason}
                                    </div>
                                  )}
                                </>
                              );
                            })()}
                          </div>
                        </div>

                        <button
                          type="button"
                          onClick={() => onRemoveLora(lora.id)}
                          className="p-1 text-brand-muted hover:text-rose-400 transition-colors rounded hover:bg-white/5 shrink-0"
                          title={t("assets.loraPicker.removeLoraTitle")}
                        >
                          <X className="w-3.5 h-3.5" />
                        </button>
                      </div>

                      <div className="flex items-center gap-2.5">
                        <span className="text-[10px] font-mono text-brand-muted">{t("assets.loraPicker.weight")}</span>
                        <input
                          type="range"
                          min={min}
                          max={max}
                          step={step}
                          value={lora.weight}
                          onChange={(e) =>
                            onLoraWeightChange(lora.id, parseFloat(e.target.value))
                          }
                          className="flex-1 h-1.5 bg-brand-input rounded-lg appearance-none cursor-pointer accent-brand-accent"
                          title={t("assets.loraPicker.weightTitle", { weight: lora.weight.toFixed(2), min, max })}
                        />
                        <span className="font-mono text-xs text-brand-accent font-bold w-10 text-right tabular-nums">
                          {lora.weight.toFixed(2)}
                        </span>
                      </div>
                    </div>
                  );
                })
              ) : (
                <div className="p-4 rounded-xl bg-black/30 border border-brand-border/60 text-center space-y-2 my-4">
                  <Layers className="w-6 h-6 text-brand-muted/50 mx-auto" />
                  <p className="text-xs text-brand-muted leading-relaxed">
                    {loraMode === "auto"
                      ? t("assets.loraPicker.emptyActiveAuto")
                      : t("assets.loraPicker.emptyActiveManual")}
                  </p>
                </div>
              )}
            </div>
          </div>
        </div>
      </div>

      {/* Floating Hover Zoom Preview */}
      {hoveredPreview && (
        <div
          className="fixed z-[60] pointer-events-none rounded-xl border-2 border-brand-accent/70 bg-black/95 shadow-2xl overflow-hidden"
          style={{
            left: hoveredPreview.x,
            top: hoveredPreview.y,
            width: Math.min(540, Math.max(320, window.innerWidth - 40)),
          }}
        >
          {isVideoPreview(hoveredPreview.src) ? (
            <video
              src={hoveredPreview.src}
              autoPlay
              loop
              muted
              playsInline
              className="w-full max-h-[540px] object-contain bg-black"
            />
          ) : (
            <img
              src={hoveredPreview.src}
              alt={hoveredPreview.name}
              className="w-full max-h-[540px] object-contain bg-black"
            />
          )}
          <div className="px-2.5 py-1.5 bg-brand-card border-t border-brand-border text-[11px] font-semibold text-white truncate">
            {hoveredPreview.name}
          </div>
        </div>
      )}
    </div>
  );
};
