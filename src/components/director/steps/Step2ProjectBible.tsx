import React, { useEffect, useState } from "react";
import {
  User,
  MapPin,
  Box,
  Plus,
  Trash2,
  Sparkles,
  Upload,
  FolderOpen,
  RefreshCw,
  ArrowRight,
  Image as ImageIcon,
  ChevronDown,
  ChevronUp,
} from "lucide-react";
import {
  BibleAssetKind,
  DirectorBibleAsset,
  DirectorProject,
} from "../../../types/director";
import { CharacterCard } from "../../../types/prompt";
import { convertFileSrc, isTauri, listCharacters, saveDroppedTempMedia } from "../../../utils/tauri";
import { useI18n } from "../../../i18n";

export interface CardLiveProgress {
  percent: number;
  step: number;
  maxSteps: number;
  stage: string;
  elapsedSec: number;
}

interface Step2ProjectBibleProps {
  workspacePath: string;
  project: DirectorProject;
  onUpdateProject: (patch: Partial<DirectorProject>) => void;
  onGenerateAssetImage: (assetId: string, promptOverride?: string) => Promise<void>;
  onRebuildAssetPromptEn?: (assetId: string) => Promise<void>;
  rebuildingAssetId?: string | null;
  onGenerateAllAssetImages: () => Promise<void>;
  onPickAssetImage: (assetId: string) => Promise<void>;
  onPickAssetFromGallery: (assetId: string) => void;
  onBreakIntoShots: () => Promise<void>;
  generatingAssetId?: string | null;
  activeCardProgress?: CardLiveProgress | null;
  isGeneratingAllAssets?: boolean;
  assetBatchProgress?: { current: number; total: number } | null;
  onCancelGenerateAllAssets?: () => void;
  isBreakingShots?: boolean;
  disabled?: boolean;
}

const KIND_META: Record<
  BibleAssetKind,
  { titleKey: string; addLabelKey: string; icon: React.ReactNode; emptyHintKey: string }
> = {
  character: {
    titleKey: "director.step2.charsTitle",
    addLabelKey: "director.step2.charsAdd",
    icon: <User className="w-4 h-4 text-brand-accent" />,
    emptyHintKey: "director.step2.charsEmpty",
  },
  location: {
    titleKey: "director.step2.locsTitle",
    addLabelKey: "director.step2.locsAdd",
    icon: <MapPin className="w-4 h-4 text-brand-accent" />,
    emptyHintKey: "director.step2.locsEmpty",
  },
  prop: {
    titleKey: "director.step2.propsTitle",
    addLabelKey: "director.step2.propsAdd",
    icon: <Box className="w-4 h-4 text-brand-accent" />,
    emptyHintKey: "director.step2.propsEmpty",
  },
};

export const Step2ProjectBible: React.FC<Step2ProjectBibleProps> = ({
  workspacePath,
  project,
  onUpdateProject,
  onGenerateAssetImage,
  onRebuildAssetPromptEn,
  rebuildingAssetId = null,
  onGenerateAllAssetImages,
  onPickAssetImage,
  onPickAssetFromGallery,
  onBreakIntoShots,
  generatingAssetId = null,
  activeCardProgress = null,
  isGeneratingAllAssets = false,
  assetBatchProgress = null,
  onCancelGenerateAllAssets,
  isBreakingShots = false,
  disabled = false,
}) => {
  const { t, isRu } = useI18n();
  const [characters, setCharacters] = useState<CharacterCard[]>([]);
  const [expandedPromptIds, setExpandedPromptIds] = useState<Record<string, boolean>>({});
  const [dragOverAssetId, setDragOverAssetId] = useState<string | null>(null);
  const [hoverPreview, setHoverPreview] = useState<{
    src: string;
    alt: string;
    left: number;
    top: number;
  } | null>(null);
  const [copiedHandleId, setCopiedHandleId] = useState<string | null>(null);

  const copyHandle = async (assetId: string, handle: string) => {
    try {
      await navigator.clipboard.writeText(handle);
    } catch {
      // ignore clipboard errors
    }
    setCopiedHandleId(assetId);
    window.setTimeout(() => {
      setCopiedHandleId((prev) => (prev === assetId ? null : prev));
    }, 1500);
  };

  const formatMmSs = (sec: number) => {
    const s = Math.max(0, Math.floor(sec));
    const m = Math.floor(s / 60);
    const r = s % 60;
    return `${m}:${r.toString().padStart(2, "0")}`;
  };
  const assets = project.bible_assets || [];
  const missingCount = assets.filter((a) => !a.image_paths?.[0]).length;

  useEffect(() => {
    let active = true;
    listCharacters(workspacePath)
      .then((list) => {
        if (active) setCharacters(list || []);
      })
      .catch(() => {});
  
  return () => {
      active = false;
    };
  }, [workspacePath]);

  const toggleEnPrompt = (id: string) => {
    setExpandedPromptIds((prev) => ({ ...prev, [id]: !prev[id] }));
  };

  const updateAsset = (id: string, patch: Partial<DirectorBibleAsset>) => {
    const next = assets.map((a) => (a.id === id ? { ...a, ...patch } : a));
    onUpdateProject({ bible_assets: next });
  };

  const removeAsset = (id: string) => {
    const next = assets.filter((a) => a.id !== id);
    onUpdateProject({ bible_assets: next });
  };

  const addAsset = (kind: BibleAssetKind) => {
    const prefix = kind === "character" ? "char" : kind === "location" ? "loc" : "prop";
    const pattern = new RegExp(`^@?${prefix}_(\\d+)$`, "i");
    let maxIdx = 0;
    for (const a of assets) {
      const hMatch = (a.handle || "").trim().match(pattern);
      if (hMatch) {
        maxIdx = Math.max(maxIdx, parseInt(hMatch[1], 10));
      }
      const idMatch = (a.id || "").trim().match(pattern);
      if (idMatch) {
        maxIdx = Math.max(maxIdx, parseInt(idMatch[1], 10));
      }
    }
    const num = maxIdx + 1;
    const id = `${prefix}_${Date.now().toString(36).slice(-4)}_${num}`;
    const newAsset: DirectorBibleAsset = {
      id,
      kind,
      name:
        kind === "character"
          ? t("director.step2.defaultCharName", { n: num })
          : kind === "location"
          ? t("director.step2.defaultLocName", { n: num })
          : t("director.step2.defaultPropName", { n: num }),
      handle: `@${prefix}_${num}`,
      description_ru: "",
      description_en: "",
      image_paths: [],
      character_card_id: null,
    };
    onUpdateProject({ bible_assets: [...assets, newAsset] });
  };

  const linkCharacterCard = (assetId: string, cardId: string) => {
    if (!cardId) {
      updateAsset(assetId, { character_card_id: null });
      return;
    }
    const card = characters.find((c) => c.id === cardId);
    if (!card) return;
    const imgs = [
      ...(card.image_path ? [card.image_path] : []),
      ...(card.panels?.map((p) => p.path) || []),
    ];
    updateAsset(assetId, {
      character_card_id: card.id,
      name: card.display_name,
      handle: card.handle || `@${card.display_name.toLowerCase().replace(/\s+/g, "_")}`,
      description_ru: card.description_ru || "",
      description_en: card.description_en || "",
      image_paths: imgs.length > 0 ? Array.from(new Set(imgs)) : [],
    });
  };


  const handleDropAssetImage = async (assetId: string, file: File) => {
    const lower = file.name.toLowerCase();
    const isImg =
      file.type.startsWith("image/") ||
      [".png", ".jpg", ".jpeg", ".webp"].some((ext) => lower.endsWith(ext));
    if (!isImg) return;
    const asset = assets.find((a) => a.id === assetId);
    if (!asset) return;

    const nativePath = (file as File & { path?: string }).path;
    if (nativePath) {
      updateAsset(assetId, {
        image_paths: [nativePath, ...asset.image_paths.filter((p) => p !== nativePath)],
      });
      return;
    }
    if (isTauri() && file.size <= 25 * 1024 * 1024) {
      try {
        const bytes = new Uint8Array(await file.arrayBuffer());
        const savedPath = await saveDroppedTempMedia(workspacePath, file.name, bytes);
        updateAsset(assetId, {
          image_paths: [savedPath, ...asset.image_paths.filter((p) => p !== savedPath)],
        });
      } catch {
        // ignore transient drop errors
      }
    }
  };
  return (
    <div className="space-y-4">
      {/* Top action bar */}
      {assets.length > 0 && (
        <div className="flex flex-wrap items-center justify-between gap-2 bg-brand-card border border-brand-border rounded-xl px-4 py-2.5">
          <span className="text-xs text-brand-muted">
            {t("director.step2.totalAssets")} <strong className="text-brand-text">{assets.length}</strong>
            {missingCount > 0 && (
              <>
                {" "}· {t("director.step2.missingCount")} <strong className="text-brand-accent">{missingCount}</strong>
              </>
            )}
          </span>
          {(missingCount > 0 || isGeneratingAllAssets) && (
            <div className="flex items-center gap-2">
              {isGeneratingAllAssets ? (
                <>
                  <span className="inline-flex items-center gap-1.5 px-3 py-1.5 rounded-lg bg-brand-input border border-brand-accent/40 text-xs font-bold text-brand-accent">
                    <RefreshCw className="w-3.5 h-3.5 animate-spin" />
                    <span>
                      {assetBatchProgress
                        ? t("director.step2.genProgress", { cur: assetBatchProgress.current, total: assetBatchProgress.total })
                        : t("director.step2.genAssetsBusy")}
                    </span>
                  </span>
                  {onCancelGenerateAllAssets && (
                    <button
                      type="button"
                      onClick={onCancelGenerateAllAssets}
                      className="inline-flex items-center gap-1.5 px-3 py-1.5 rounded-lg bg-rose-500/15 hover:bg-rose-500/25 border border-rose-500/40 text-xs font-bold text-rose-300 transition-all cursor-pointer"
                    >
                      {t("director.step2.stop")}
                    </button>
                  )}
                </>
              ) : (
                <button
                  type="button"
                  disabled={disabled || Boolean(generatingAssetId)}
                  onClick={onGenerateAllAssetImages}
                  className="inline-flex items-center gap-1.5 px-3 py-1.5 rounded-lg bg-brand-input hover:bg-brand-border border border-brand-accent/40 text-xs font-bold text-brand-accent transition-all cursor-pointer disabled:opacity-50"
                >
                  <Sparkles className="w-3.5 h-3.5" />
                  <span>{t("director.step2.genAllBtn", { count: missingCount })}</span>
                </button>
              )}
            </div>
          )}
        </div>
      )}

      {(["character", "location", "prop"] as BibleAssetKind[]).map((kind) => {
        const meta = KIND_META[kind];
        const group = assets.filter((a) => a.kind === kind);

        // Collapse empty optional "Props" section to a single subtle row
        if (kind === "prop" && group.length === 0) {
        
  return (
            <div key={kind} className="flex justify-start">
              <button
                type="button"
                onClick={() => addAsset("prop")}
                className="inline-flex items-center gap-1.5 px-3 py-1.5 rounded-lg bg-brand-card/70 hover:bg-brand-input border border-brand-border text-xs font-semibold text-brand-muted hover:text-brand-text transition-colors cursor-pointer"
              >
                <Plus className="w-3.5 h-3.5 text-brand-accent" />
                {t("director.step2.addPropOptional")}
              </button>
            </div>
          );
        }

      
  return (
          <div
            key={kind}
            className="bg-brand-card border border-brand-border rounded-xl p-4 space-y-3"
          >
            <div className="flex items-center justify-between">
              <h3 className="text-sm font-extrabold text-brand-text flex items-center gap-2">
                {meta.icon}
                <span>{t(meta.titleKey as any)}</span>
                <span className="text-xs font-mono text-brand-muted">({group.length})</span>
              </h3>
              <button
                type="button"
                onClick={() => addAsset(kind)}
                className="inline-flex items-center gap-1 px-2.5 py-1.5 rounded-lg bg-brand-input hover:bg-brand-border border border-brand-border text-[11px] font-bold text-brand-text transition-all cursor-pointer"
              >
                <Plus className="w-3.5 h-3.5 text-brand-accent" />
                {t(meta.addLabelKey as any)}
              </button>
            </div>

            {group.length === 0 ? (
              <div className="text-xs text-brand-muted py-3 px-3 rounded-lg bg-brand-black/40 border border-brand-border/60">
                {t(meta.emptyHintKey as any)}
              </div>
            ) : (
              <div className="grid grid-cols-1 xl:grid-cols-2 gap-3">
                {group.map((asset) => {
                  const preview = asset.image_paths?.[0];
                  const isBusy = generatingAssetId === asset.id;
                  const showEn = Boolean(expandedPromptIds[asset.id]);
                
  return (
                    <div
                      key={asset.id}
                      className="bg-brand-black/50 border border-brand-border rounded-xl p-3 flex gap-3"
                    >
                      {/* Thumbnail with click-to-pick, drag-and-drop, and hover preview */}
                      <div
                        title={t("director.step2.dropImgTip")}
                        onClick={() => {
                          if (!disabled && !isBusy) void onPickAssetImage(asset.id);
                        }}
                        onDragEnter={(e) => {
                          e.preventDefault();
                          e.stopPropagation();
                          if (dragOverAssetId !== asset.id) setDragOverAssetId(asset.id);
                        }}
                        onDragOver={(e) => {
                          e.preventDefault();
                          e.stopPropagation();
                          if (e.dataTransfer) e.dataTransfer.dropEffect = "copy";
                          if (dragOverAssetId !== asset.id) setDragOverAssetId(asset.id);
                        }}
                        onDragLeave={(e) => {
                          if (e.currentTarget.contains(e.relatedTarget as Node)) return;
                          if (dragOverAssetId === asset.id) setDragOverAssetId(null);
                        }}
                        onDrop={async (e) => {
                          e.preventDefault();
                          e.stopPropagation();
                          setDragOverAssetId(null);
                          const file = e.dataTransfer.files?.[0];
                          if (file) await handleDropAssetImage(asset.id, file);
                        }}
                        className={`w-24 h-24 rounded-lg bg-brand-card border overflow-hidden shrink-0 flex items-center justify-center relative cursor-pointer transition-all ${
                          dragOverAssetId === asset.id
                            ? "border-brand-accent ring-2 ring-brand-accent/40 bg-brand-accent/10"
                            : "border-brand-border hover:border-brand-accent/70"
                        }`}
                        onMouseEnter={(e) => {
                          if (!preview) return;
                          const rect = e.currentTarget.getBoundingClientRect();
                          const maxW = 280;
                          const maxH = 280;
                          const left =
                            rect.right + 12 + maxW < window.innerWidth
                              ? rect.right + 12
                              : Math.max(12, rect.left - maxW - 12);
                          const top = Math.max(
                            12,
                            Math.min(window.innerHeight - maxH - 12, rect.top)
                          );
                          setHoverPreview({
                            src: convertFileSrc(preview),
                            alt: asset.name,
                            left,
                            top,
                          });
                        }}
                        onMouseLeave={() => setHoverPreview(null)}
                      >
                        {preview ? (
                          <img
                            src={convertFileSrc(preview)}
                            alt={asset.name}
                            className="w-full h-full object-cover"
                          />
                        ) : (
                          <ImageIcon className="w-6 h-6 text-brand-muted/50" />
                        )}
                        {isBusy && (() => {
                          const hasStep = Boolean(activeCardProgress && activeCardProgress.maxSteps > 0);
                          const pct = hasStep
                            ? Math.min(100, Math.max(0, Math.round(activeCardProgress!.percent)))
                            : 0;
                          const elapsed = activeCardProgress ? formatMmSs(activeCardProgress.elapsedSec) : "0:00";
                          return (
                            <div className="absolute inset-0 bg-black/78 flex flex-col items-center justify-center p-1.5 text-center">
                              {hasStep ? (
                                <div className="text-lg font-extrabold text-brand-accent leading-none tabular-nums">
                                  {pct}%
                                </div>
                              ) : (
                                <RefreshCw className="w-4 h-4 text-brand-accent animate-spin mb-1" />
                              )}
                              <div className="text-[10px] font-semibold text-white/95 leading-tight mt-1">
                                {hasStep
                                  ? t("director.workspace.cardStepShort", {
                                      step: activeCardProgress!.step,
                                      total: activeCardProgress!.maxSteps,
                                    })
                                  : t("director.workspace.cardLoading")}
                              </div>
                              <div className="text-[9px] text-white/75 font-mono tabular-nums mt-0.5">
                                {elapsed}
                              </div>
                              <div className="absolute inset-x-1.5 bottom-1.5 h-1 rounded-full bg-white/20 overflow-hidden">
                                <div
                                  className={`h-full rounded-full bg-brand-accent transition-all duration-300 ${
                                    hasStep ? "" : "w-1/3 animate-pulse"
                                  }`}
                                  style={hasStep ? { width: `${Math.max(4, pct)}%` } : undefined}
                                />
                              </div>
                            </div>
                          );
                        })()}
                      </div>

                      {/* Details */}
                      <div className="flex-1 min-w-0 space-y-2">
                        <div className="flex items-center gap-2">
                          <input
                            type="text"
                            value={asset.name}
                            onChange={(e) => updateAsset(asset.id, { name: e.target.value })}
                            className="flex-1 min-w-0 px-2 py-1 rounded bg-brand-input border border-brand-border text-xs font-bold text-brand-text focus:outline-none focus:border-brand-accent"
                          />
                          {Boolean(asset.character_card_id || (asset.image_paths && asset.image_paths.length > 0)) && (
                            <span
                              title={t("director.step2.pinnedTip")}
                              className="px-1.5 py-0.5 rounded-full bg-brand-accent/15 border border-brand-accent/40 text-brand-accent text-[9px] font-bold shrink-0"
                            >
                              {t("director.step2.pinnedBadge")}
                            </span>
                          )}
                          <button
                            type="button"
                            onClick={() => removeAsset(asset.id)}
                            title={t("director.step2.deleteTip")}
                            className="p-1 rounded hover:bg-rose-500/20 text-brand-muted hover:text-rose-400 transition-all cursor-pointer"
                          >
                            <Trash2 className="w-3.5 h-3.5" />
                          </button>
                        </div>

                        {kind === "character" && characters.length > 0 && (
                          <select
                            value={asset.character_card_id || ""}
                            onChange={(e) => linkCharacterCard(asset.id, e.target.value)}
                            className="w-full px-2 py-1 rounded bg-brand-input border border-brand-border text-[11px] text-brand-text focus:outline-none focus:border-brand-accent"
                          >
                            <option value="">{t("director.step2.linkCharCard")}</option>
                            {characters.map((c) => (
                              <option key={c.id} value={c.id}>
                                {c.display_name}
                              </option>
                            ))}
                          </select>
                        )}

                        {isRu ? (
                          <>
                            <textarea
                              rows={3}
                              value={asset.description_ru}
                              onChange={(e) =>
                                updateAsset(asset.id, {
                                  description_ru: e.target.value,
                                  description_en: "",
                                })
                              }
                              placeholder={t("director.step2.descPlaceholderRu")}
                              className="w-full px-2 py-1.5 rounded bg-brand-input border border-brand-border text-[11px] text-brand-text leading-snug focus:outline-none focus:border-brand-accent resize-y"
                            />
                            {asset.description_ru.trim().length > 0 && !asset.description_en.trim() && (
                              <div className="text-[10px] text-amber-400/90">
                                {t("director.step2.enWillUpdate")}
                              </div>
                            )}

                            {kind === "character" && (
                              <input
                                type="text"
                                value={asset.acting_notes_ru || ""}
                                onChange={(e) =>
                                  updateAsset(asset.id, { acting_notes_ru: e.target.value })
                                }
                                placeholder={t("director.step2.actingPlaceholderRu")}
                                className="w-full px-2 py-1 rounded bg-brand-input/70 border border-brand-border text-[11px] text-brand-text focus:outline-none focus:border-brand-accent"
                              />
                            )}

                            {showEn && (
                              <div className="space-y-1.5 pt-0.5">
                                <div className="flex items-center justify-between gap-2">
                                  <button
                                    type="button"
                                    onClick={() => void copyHandle(asset.id, asset.handle)}
                                    title={t("director.workspace.handleCopyTip")}
                                    className="text-[10px] font-mono text-brand-muted hover:text-brand-accent transition-colors cursor-pointer text-left"
                                  >
                                    {copiedHandleId === asset.id
                                      ? `✓ ${t("director.workspace.handleCopied")}`
                                      : t("director.step2.handleLabel", { handle: asset.handle })}
                                  </button>
                                  {onRebuildAssetPromptEn && (
                                    <button
                                      type="button"
                                      disabled={
                                        disabled ||
                                        isBusy ||
                                        rebuildingAssetId === asset.id ||
                                        !asset.description_ru.trim()
                                      }
                                      onClick={() => void onRebuildAssetPromptEn(asset.id)}
                                      className="inline-flex items-center gap-1 px-2 py-0.5 rounded bg-brand-input hover:bg-brand-border border border-brand-border text-[10px] font-semibold text-brand-text disabled:opacity-40 transition-all cursor-pointer"
                                      title={t("director.step2.rebuildEnTip")}
                                    >
                                      <RefreshCw
                                        className={`w-2.5 h-2.5 ${
                                          rebuildingAssetId === asset.id ? "animate-spin" : ""
                                        }`}
                                      />
                                      <span>{t("director.step2.rebuildEnBtn")}</span>
                                    </button>
                                  )}
                                </div>
                                <textarea
                                  rows={3}
                                  value={asset.description_en}
                                  onChange={(e) =>
                                    updateAsset(asset.id, { description_en: e.target.value })
                                  }
                                  placeholder={t("director.step2.promptEnPlaceholder")}
                                  className="w-full px-2 py-1.5 rounded bg-brand-input border border-brand-border text-[10px] font-mono text-brand-text/90 leading-snug focus:outline-none focus:border-brand-accent resize-y"
                                />
                                {kind === "character" && (
                                  <input
                                    type="text"
                                    value={asset.voice_prompt_en || ""}
                                    onChange={(e) =>
                                      updateAsset(asset.id, { voice_prompt_en: e.target.value })
                                    }
                                    placeholder={t("director.step2.voicePromptPlaceholder")}
                                    className="w-full px-2 py-1 rounded bg-brand-input border border-brand-border text-[10px] font-mono text-brand-muted focus:outline-none focus:border-brand-accent"
                                  />
                                )}
                              </div>
                            )}
                          </>
                        ) : (
                          <>
                            <textarea
                              rows={3}
                              value={asset.description_en || asset.description_ru}
                              onChange={(e) =>
                                updateAsset(asset.id, {
                                  description_en: e.target.value,
                                  description_ru: e.target.value,
                                })
                              }
                              placeholder={t("director.step2.descPlaceholderEn")}
                              className="w-full px-2 py-1.5 rounded bg-brand-input border border-brand-border text-[11px] text-brand-text leading-snug focus:outline-none focus:border-brand-accent resize-y"
                            />
                            {kind === "character" && (
                              <input
                                type="text"
                                value={asset.voice_prompt_en || asset.acting_notes_ru || ""}
                                onChange={(e) =>
                                  updateAsset(asset.id, {
                                    voice_prompt_en: e.target.value,
                                    acting_notes_ru: e.target.value,
                                  })
                                }
                                placeholder={t("director.step2.actingPlaceholderEn")}
                                className="w-full px-2 py-1 rounded bg-brand-input/70 border border-brand-border text-[11px] text-brand-text focus:outline-none focus:border-brand-accent"
                              />
                            )}
                            <button
                              type="button"
                              onClick={() => void copyHandle(asset.id, asset.handle)}
                              title={t("director.workspace.handleCopyTip")}
                              className="text-[10px] font-mono text-brand-muted hover:text-brand-accent transition-colors cursor-pointer text-left"
                            >
                              {copiedHandleId === asset.id
                                ? `✓ ${t("director.workspace.handleCopied")}`
                                : t("director.step2.handleLabel", { handle: asset.handle })}
                            </button>
                          </>
                        )}

                        <div className="flex flex-wrap items-center justify-between gap-1.5 pt-0.5">
                          <div className="flex flex-wrap items-center gap-1.5">
                            <button
                              type="button"
                              disabled={disabled || isBusy || isGeneratingAllAssets}
                              onClick={() =>
                                onGenerateAssetImage(
                                  asset.id,
                                  asset.description_en || undefined
                                )
                              }
                              className="inline-flex items-center gap-1 px-2.5 py-1 rounded-md bg-brand-accent hover:bg-brand-accent-hover disabled:opacity-50 text-on-accent text-[10px] font-extrabold transition-all cursor-pointer"
                            >
                              {isBusy ? (
                                <RefreshCw className="w-3 h-3 animate-spin" />
                              ) : (
                                <Sparkles className="w-3 h-3" />
                              )}
                              {t("director.step2.generateBtn")}
                            </button>

                            <button
                              type="button"
                              disabled={disabled || isBusy}
                              onClick={() => onPickAssetImage(asset.id)}
                              className="inline-flex items-center gap-1 px-2.5 py-1 rounded-md bg-brand-input hover:bg-brand-border border border-brand-border text-[10px] font-bold text-brand-text transition-all cursor-pointer"
                            >
                              <Upload className="w-3 h-3 text-brand-accent" />
                              {t("director.step2.uploadPhotoBtn")}
                            </button>

                            <button
                              type="button"
                              disabled={disabled || isBusy}
                              onClick={() => onPickAssetFromGallery(asset.id)}
                              className="inline-flex items-center gap-1 px-2.5 py-1 rounded-md bg-brand-input hover:bg-brand-border border border-brand-border text-[10px] font-bold text-brand-text transition-all cursor-pointer"
                            >
                              <FolderOpen className="w-3 h-3 text-brand-accent" />
                              {t("director.step2.fromGalleryBtn")}
                            </button>
                          </div>

                          <button
                            type="button"
                            onClick={() => toggleEnPrompt(asset.id)}
                            className="inline-flex items-center gap-0.5 text-[10px] text-brand-muted hover:text-brand-text cursor-pointer"
                          >
                            <span>{t("director.step2.promptEnToggle")}</span>
                            {showEn ? (
                              <ChevronUp className="w-3 h-3" />
                            ) : (
                              <ChevronDown className="w-3 h-3" />
                            )}
                          </button>
                        </div>
                      </div>
                    </div>
                  );
                })}
              </div>
            )}
          </div>
        );
      })}

      {/* Bottom CTA */}
      <div className="flex justify-end">
        <button
          type="button"
          disabled={disabled || isBreakingShots}
          onClick={onBreakIntoShots}
          className="inline-flex items-center gap-2 px-5 py-2.5 rounded-lg bg-brand-accent hover:bg-brand-accent-hover disabled:opacity-50 text-on-accent text-xs font-extrabold transition-all cursor-pointer shadow-md"
        >
          {isBreakingShots ? (
            <>
              <RefreshCw className="w-4 h-4 animate-spin" />
              <span>{t("director.step2.breakingShots")}</span>
            </>
          ) : (
            <>
              <span>{t("director.step2.toStep3Btn")}</span>
              <ArrowRight className="w-4 h-4" />
            </>
          )}
        </button>
      </div>

      {/* Fixed Hover Preview */}
      {hoverPreview && (
        <div
          style={{ left: hoverPreview.left, top: hoverPreview.top }}
          className="fixed z-50 pointer-events-none rounded-xl bg-brand-card border border-brand-accent/60 shadow-2xl p-1.5"
        >
          <img
            src={hoverPreview.src}
            alt={hoverPreview.alt}
            className="max-w-[280px] max-h-[280px] object-contain rounded-lg"
          />
        </div>
      )}
    </div>
  );
};
