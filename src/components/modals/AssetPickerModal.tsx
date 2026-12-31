import React, { useState, useEffect, useMemo, useCallback } from "react";
import {
  X,
  Search,
  Check,
  FolderOpen,
  Image as ImageIcon,
  Users,
  Upload,
  Star,
  Layers,
  Film,
  Volume2,
  Loader2,
  Scissors,
} from "lucide-react";
import { AssetRecord, GalleryCategory } from "../../types/gallery";
import {
  extractLastFrame,
  extractSwapFirstFrame,
  listLibraryAssets,
  toggleFavoriteAsset,
} from "../../utils/tauri";
import { AssetCard } from "../gallery/AssetCard";
import { useI18n } from "../../i18n";

export interface AssetPickerModalProps {
  isOpen: boolean;
  onClose: () => void;
  onSelectAsset: (asset: AssetRecord) => void;
  workspacePath: string;
  title?: string;
  initialCategory?: GalleryCategory;
}

export const AssetPickerModal: React.FC<AssetPickerModalProps> = ({
  isOpen,
  onClose,
  onSelectAsset,
  workspacePath,
  title,
  initialCategory = "all",
}) => {
  const { t } = useI18n();
  const effectiveTitle = title ?? t("assets.picker.defaultTitle");
  const [assets, setAssets] = useState<AssetRecord[]>([]);
  const [isLoading, setIsLoading] = useState(false);
  const [searchQuery, setSearchQuery] = useState("");
  const [selectedCategory, setSelectedCategory] = useState<GalleryCategory>(initialCategory);
  const [selectedAsset, setSelectedAsset] = useState<AssetRecord | null>(null);
  const [extractSec, setExtractSec] = useState<string>("2");
  const [isExtractingFrame, setIsExtractingFrame] = useState(false);
  const [extractError, setExtractError] = useState<string | null>(null);

  const expectsImageSlot = initialCategory !== "video" && initialCategory !== "audio";
  const isVideoSelectedForImage =
    expectsImageSlot && selectedAsset?.asset_type === "video";

  const handleExtractVideoFrame = async (mode: "first" | "last" | "time") => {
    if (!selectedAsset || selectedAsset.asset_type !== "video" || isExtractingFrame) return;
    setIsExtractingFrame(true);
    setExtractError(null);
    try {
      if (mode === "last") {
        const asset = await extractLastFrame(workspacePath, selectedAsset.path);
        onSelectAsset(asset);
        onClose();
        return;
      }
      const sec = mode === "first" ? 0 : Math.max(0, Number.parseFloat(extractSec) || 0);
      const framePath = await extractSwapFirstFrame(workspacePath, selectedAsset.path, sec);
      const frameAsset: AssetRecord = {
        ...selectedAsset,
        id: `frame_${Date.now()}`,
        filename: `${selectedAsset.filename.replace(/\.[^.]+$/, "")}_${mode === "first" ? "first" : `${sec}s`}.png`,
        path: framePath,
        asset_type: "image",
      };
      onSelectAsset(frameAsset);
      onClose();
    } catch (err) {
      setExtractError(String(err));
    } finally {
      setIsExtractingFrame(false);
    }
  };

  // Load assets from library
  const loadAssets = useCallback(async () => {
    setIsLoading(true);
    try {
      const records = await listLibraryAssets(workspacePath);
      setAssets(records);
    } catch (err) {
      console.warn("AssetPickerModal load error:", err);
    } finally {
      setIsLoading(false);
    }
  }, [workspacePath]);

  useEffect(() => {
    if (isOpen) {
      loadAssets();
      setSelectedCategory(initialCategory);
      setSelectedAsset(null);
      setSearchQuery("");
    }
  }, [isOpen, loadAssets, initialCategory]);

  // Esc key closes modal, Enter confirms selection
  useEffect(() => {
    if (!isOpen) return;
    const handleKeyDown = (e: KeyboardEvent) => {
      if (e.key === "Escape") {
        onClose();
      } else if (e.key === "Enter" && selectedAsset) {
        if (expectsImageSlot && selectedAsset.asset_type === "video") return;
        onSelectAsset(selectedAsset);
        onClose();
      }
    };
    window.addEventListener("keydown", handleKeyDown);
    return () => window.removeEventListener("keydown", handleKeyDown);
  }, [isOpen, selectedAsset, expectsImageSlot, onSelectAsset, onClose]);

  // Filter tabs definition
  const categoryTabs: { id: GalleryCategory; label: string; icon: React.ElementType }[] = [
    { id: "all", label: t("assets.picker.catAll"), icon: Layers },
    { id: "image", label: t("assets.picker.catImage"), icon: ImageIcon },
    { id: "character_sheet", label: t("assets.picker.catSheet"), icon: Users },
    { id: "video", label: t("assets.picker.catVideo"), icon: Film },
    { id: "audio", label: t("assets.picker.catAudio"), icon: Volume2 },
    { id: "imported_image", label: t("assets.picker.catImport"), icon: Upload },
    { id: "favorite", label: t("assets.picker.catFavorite"), icon: Star },
  ];

  // Filtered assets memo
  const filteredAssets = useMemo(() => {
    let list = assets;

    // Filter by tab
    if (selectedCategory === "favorite") {
      list = list.filter((a) => a.is_favorite);
    } else if (selectedCategory === "image") {
      list = list.filter((a) => a.asset_type === "image" || a.asset_type === "imported_image");
    } else if (selectedCategory !== "all") {
      list = list.filter((a) => a.asset_type === selectedCategory);
    }

    // Filter by search query
    if (searchQuery.trim()) {
      const q = searchQuery.toLowerCase().trim();
      list = list.filter(
        (a) =>
          a.filename.toLowerCase().includes(q) ||
          (a.prompt_ru && a.prompt_ru.toLowerCase().includes(q)) ||
          (a.prompt_en && a.prompt_en.toLowerCase().includes(q))
      );
    }

    return list;
  }, [assets, selectedCategory, searchQuery]);

  // Toggle favorite in-situ
  const handleToggleFavorite = async (asset: AssetRecord) => {
    try {
      const newFav = await toggleFavoriteAsset(workspacePath, asset.id);
      const isFav = newFav ?? !asset.is_favorite;
      setAssets((prev) =>
        prev.map((a) => (a.id === asset.id ? { ...a, is_favorite: isFav } : a))
      );
      if (selectedAsset && selectedAsset.id === asset.id) {
        setSelectedAsset((prev) => (prev ? { ...prev, is_favorite: isFav } : null));
      }
    } catch (e) {
      console.warn("Toggle favorite error in picker:", e);
    }
  };

  const handleConfirm = () => {
    if (selectedAsset) {
      onSelectAsset(selectedAsset);
      onClose();
    }
  };

  const handleDoubleClick = (asset: AssetRecord) => {
    if (expectsImageSlot && asset.asset_type === "video") {
      setSelectedAsset(asset);
      return;
    }
    onSelectAsset(asset);
    onClose();
  };

  if (!isOpen) return null;

  return (
    <div
      role="dialog"
      aria-modal="true"
      className="fixed inset-0 z-50 flex items-center justify-center p-6 bg-black/80 backdrop-blur-md select-none animate-in fade-in duration-150"
      onClick={onClose}
    >
      <div
        className="w-full max-w-4xl h-[85vh] bg-brand-card border border-brand-border rounded-2xl flex flex-col overflow-hidden shadow-2xl"
        onClick={(e) => e.stopPropagation()}
      >
        {/* Modal Header */}
        <div className="p-4 border-b border-brand-border flex items-center justify-between">
          <div className="flex items-center space-x-2.5">
            <div className="p-2 rounded-lg bg-brand-accent/10 border border-brand-accent/25 text-brand-accent">
              <FolderOpen className="w-5 h-5" />
            </div>
            <div>
              <h3 className="text-base font-extrabold text-white leading-tight">
                {effectiveTitle}
              </h3>
              <p className="text-xs text-brand-muted">
                {expectsImageSlot
                  ? t("assets.picker.subtitleImage")
                  : t("assets.picker.subtitleDefault")}
              </p>
            </div>
          </div>

          <button
            type="button"
            onClick={onClose}
            className="p-2 rounded-lg text-brand-muted hover:text-white hover:bg-brand-input transition-colors cursor-pointer"
          >
            <X className="w-5 h-5" />
          </button>
        </div>

        {/* Toolbar: Category Tabs + Search Bar */}
        <div className="p-4 border-b border-brand-border bg-brand-card/80 flex flex-wrap items-center justify-between gap-3">
          {/* Category Tabs */}
          <div className="flex items-center space-x-1 p-1 bg-brand-black rounded-xl border border-brand-border">
            {categoryTabs.map((tab) => {
              const Icon = tab.icon;
              const isActive = selectedCategory === tab.id;
              return (
                <button
                  key={tab.id}
                  type="button"
                  onClick={() => setSelectedCategory(tab.id)}
                  className={`flex items-center space-x-1.5 px-3 py-1.5 rounded-lg text-xs font-bold transition-all cursor-pointer ${
                    isActive
                      ? "bg-brand-accent text-black shadow-md shadow-brand-accent/10"
                      : "text-brand-muted hover:text-white hover:bg-brand-input"
                  }`}
                >
                  <Icon className="w-3.5 h-3.5" />
                  <span>{tab.label}</span>
                </button>
              );
            })}
          </div>

          {/* Search Box */}
          <div className="relative w-64">
            <Search className="w-4 h-4 absolute left-3 top-1/2 -translate-y-1/2 text-brand-muted" />
            <input
              type="text"
              value={searchQuery}
              onChange={(e) => setSearchQuery(e.target.value)}
              placeholder={t("assets.picker.searchPlaceholder")}
              className="w-full pl-9 pr-8 py-1.5 bg-brand-input border border-brand-border focus:border-brand-accent focus:outline-none rounded-xl text-xs text-white placeholder-brand-muted transition-colors"
            />
            {searchQuery && (
              <button
                type="button"
                onClick={() => setSearchQuery("")}
                className="absolute right-2.5 top-1/2 -translate-y-1/2 text-brand-muted hover:text-white cursor-pointer"
              >
                <X className="w-3.5 h-3.5" />
              </button>
            )}
          </div>
        </div>

        {/* Modal Body: Grid of Selectable Assets */}
        <div className="flex-1 overflow-y-auto p-4">
          {isLoading ? (
            <div className="grid grid-cols-2 sm:grid-cols-3 md:grid-cols-4 gap-3">
              {[1, 2, 3, 4, 5, 6, 7, 8].map((i) => (
                <div
                  key={i}
                  className="aspect-square rounded-xl bg-brand-input/50 animate-pulse border border-brand-border"
                />
              ))}
            </div>
          ) : filteredAssets.length > 0 ? (
            <div className="grid grid-cols-2 sm:grid-cols-3 md:grid-cols-4 gap-3">
              {filteredAssets.map((asset) => (
                <AssetCard
                  key={asset.id}
                  asset={asset}
                  isPickerMode={true}
                  isSelected={selectedAsset?.id === asset.id}
                  onSelect={(a) => {
                    setSelectedAsset(a);
                    setExtractError(null);
                  }}
                  onDoubleClick={handleDoubleClick}
                  onToggleFavorite={handleToggleFavorite}
                />
              ))}
            </div>
          ) : (
            <div className="h-full flex flex-col items-center justify-center p-8 text-center text-brand-muted">
              <ImageIcon className="w-12 h-12 mb-3 text-brand-border" />
              <h4 className="text-sm font-bold text-white mb-1">
                {searchQuery
                  ? t("assets.picker.emptySearch")
                  : selectedCategory === "favorite"
                  ? t("assets.picker.emptyFav")
                  : t("assets.picker.emptyAll")}
              </h4>
              <p className="text-xs text-brand-muted max-w-sm">
                {searchQuery
                  ? t("assets.picker.emptySearchHint")
                  : t("assets.picker.emptyAllHint")}
              </p>
            </div>
          )}
        </div>

        {/* Modal Footer / Action Bar */}
        <div className="p-4 border-t border-brand-border bg-brand-card flex flex-wrap items-center justify-between gap-2.5">
          <div className="flex flex-col gap-0.5 text-xs min-w-0">
            {selectedAsset ? (
              <div className="flex items-center space-x-2 text-white">
                <span className="font-semibold text-brand-accent shrink-0">{t("assets.picker.selectedLabel")}</span>
                <span className="font-mono truncate max-w-xs text-white/90">
                  {selectedAsset.filename}
                </span>
                <span className="text-[10px] text-brand-muted font-mono shrink-0">
                  ({selectedAsset.width}×{selectedAsset.height})
                </span>
              </div>
            ) : (
              <span className="text-brand-muted">
                {t("assets.picker.hintClick")}
              </span>
            )}
            {extractError && (
              <span className="text-[11px] text-rose-400 truncate max-w-md">{extractError}</span>
            )}
          </div>

          <div className="flex flex-wrap items-center gap-2">
            <button
              type="button"
              onClick={onClose}
              disabled={isExtractingFrame}
              className="px-4 py-2 bg-brand-input hover:bg-brand-border text-white text-xs font-semibold rounded-xl border border-brand-border transition-colors cursor-pointer disabled:opacity-50"
            >
              {t("assets.picker.cancel")}
            </button>

            {isVideoSelectedForImage ? (
              <>
                <button
                  type="button"
                  disabled={isExtractingFrame}
                  onClick={() => void handleExtractVideoFrame("first")}
                  className="flex items-center space-x-1.5 px-3 py-2 bg-brand-input hover:bg-brand-border text-white text-xs font-semibold rounded-xl border border-brand-border hover:border-brand-accent transition-all cursor-pointer disabled:opacity-50"
                  title={t("assets.picker.firstFrameTitle")}
                >
                  {isExtractingFrame ? (
                    <Loader2 className="w-3.5 h-3.5 animate-spin text-brand-accent" />
                  ) : (
                    <Scissors className="w-3.5 h-3.5 text-brand-accent" />
                  )}
                  <span>{t("assets.picker.firstFrame")}</span>
                </button>
                <button
                  type="button"
                  disabled={isExtractingFrame}
                  onClick={() => void handleExtractVideoFrame("last")}
                  className="flex items-center space-x-1.5 px-3 py-2 bg-brand-accent hover:bg-brand-accent-hover text-black text-xs font-extrabold rounded-xl shadow-lg shadow-brand-accent/20 transition-all cursor-pointer disabled:opacity-50"
                  title={t("assets.picker.lastFrameTitle")}
                >
                  <Scissors className="w-3.5 h-3.5" />
                  <span>{t("assets.picker.lastFrame")}</span>
                </button>
                <div className="inline-flex items-center rounded-xl border border-brand-border bg-brand-input overflow-hidden">
                  <input
                    type="number"
                    min="0"
                    step="0.5"
                    value={extractSec}
                    disabled={isExtractingFrame}
                    onChange={(e) => setExtractSec(e.target.value)}
                    className="w-14 px-2 py-2 bg-transparent text-xs text-white font-mono focus:outline-none text-center"
                    title={t("assets.picker.secInputTitle")}
                  />
                  <button
                    type="button"
                    disabled={isExtractingFrame}
                    onClick={() => void handleExtractVideoFrame("time")}
                    className="px-2.5 py-2 border-l border-brand-border text-xs font-semibold text-brand-accent hover:bg-brand-accent/15 transition-colors cursor-pointer disabled:opacity-50"
                    title={t("assets.picker.extractSecTitle")}
                  >
                    {t("assets.picker.secArrow")}
                  </button>
                </div>
              </>
            ) : (
              <button
                type="button"
                onClick={handleConfirm}
                disabled={!selectedAsset}
                className={`flex items-center space-x-1.5 px-5 py-2 rounded-xl text-xs font-extrabold transition-all ${
                  selectedAsset
                    ? "bg-brand-accent hover:bg-brand-accent-hover text-black shadow-lg shadow-brand-accent/20 cursor-pointer active:scale-95"
                    : "bg-brand-input text-brand-muted cursor-not-allowed border border-brand-border"
                }`}
              >
                <Check className="w-4 h-4 stroke-[2.5]" />
                <span>{initialCategory === "video" ? t("assets.picker.chooseVideo") : t("assets.picker.chooseImage")}</span>
              </button>
            )}
          </div>
        </div>
      </div>
    </div>
  );
};
