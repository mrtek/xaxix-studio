import React, {
  useState,
  useEffect,
  useMemo,
  useCallback,
  useRef,
  useDeferredValue,
} from "react";
import {
  FolderHeart,
  Search,
  Upload,
  RefreshCw,
  X,
  Layers,
  Users,
  Image as ImageIcon,
  Star,
  Plus,
  Film,
  Volume2,
  Play,
  Pause,
  RotateCcw,
  FastForward,
  FolderOpen,
  Trash2,
  List,
  Grid,
  Check,
  CheckSquare,
  ArrowUpDown,
} from "lucide-react";
import { AssetRecord, GalleryCategory } from "../../types/gallery";
import {
  deleteLibraryAsset,
  restoreLibraryAsset,
  importLibraryAsset,
  listLibraryAssets,
  openAssetInExplorer,
  pickMediaFile,
  saveDroppedTempMedia,
  applyWatermarkToGalleryItem,
  toggleFavoriteAsset,
  onGenerationProgress,
  onGenerationComplete,
  onGenerationError,
  upscaleImage,
  refineImageDetails,
  upscaleVideo,
  interruptGeneration,
  convertFileSrc,
  isTauri,
  saveImageWithoutMetadata,
} from "../../utils/tauri";
import { AssetCard } from "./AssetCard";
import { useI18n } from "../../i18n";
import { AssetLightboxModal } from "../modals/AssetLightboxModal";

type GallerySortMode = "newest" | "oldest" | "name";
type GalleryGridScale = "sm" | "md" | "lg";

const BATCH_SIZE = 48;
const FOCUS_SYNC_COOLDOWN_MS = 15_000;
const GRID_SCALE_STORAGE_KEY = "xaxix_gallery_grid_scale";

const GRID_SCALE_CLASSES: Record<GalleryGridScale, string> = {
  sm: "grid-cols-3 sm:grid-cols-4 md:grid-cols-6 lg:grid-cols-7 xl:grid-cols-8 gap-2.5",
  md: "grid-cols-2 sm:grid-cols-3 md:grid-cols-4 lg:grid-cols-5 xl:grid-cols-6 gap-3.5",
  lg: "grid-cols-1 sm:grid-cols-2 md:grid-cols-3 lg:grid-cols-4 xl:grid-cols-4 gap-4",
};

function readStoredGridScale(): GalleryGridScale {
  try {
    const raw = localStorage.getItem(GRID_SCALE_STORAGE_KEY);
    if (raw === "sm" || raw === "md" || raw === "lg") return raw;
  } catch {
    // ignore storage errors
  }
  return "md";
}

function areAssetListsEquivalent(prev: AssetRecord[], next: AssetRecord[]): boolean {
  if (prev.length !== next.length) return false;
  for (let i = 0; i < prev.length; i++) {
    const a = prev[i];
    const b = next[i];
    if (
      a.id !== b.id ||
      a.is_favorite !== b.is_favorite ||
      a.thumbnail_path !== b.thumbnail_path ||
      a.path !== b.path
    ) {
      return false;
    }
  }
  return true;
}

export interface GalleryViewProps {
  workspacePath: string;
  onAddLog?: (
    msg: string,
    type?: "info" | "warn" | "error" | "sampler" | "download",
    source?: "comfy" | "llama" | "downloader" | "system"
  ) => void;
  onSendToRef2Img?: (asset: AssetRecord) => void;
  onSendToEdit?: (asset: AssetRecord) => void;
  onSendToCharSheet?: (asset: AssetRecord) => void;
  onSendToRestore?: (asset: AssetRecord) => void;
  onSendToVideoI2V?: (asset: AssetRecord) => void;
  onSendToVideoRef2VA?: (asset: AssetRecord) => void;
  onSendToRemaster2k?: (asset: AssetRecord) => void;
  onSendToCharSwap?: (asset: AssetRecord) => void;
  onRepeatPrompt?: (asset: AssetRecord) => void;
  onContinueWithLastFrame?: (asset: AssetRecord) => void;
  onUseAsReference?: (asset: AssetRecord) => void;
  onOpenInFolder?: (asset: AssetRecord) => void;
  isSeedvr2Installed?: boolean;
  isRtxVsrInstalled?: boolean;
  supportsRtxVsr?: boolean;
  onRegisterGalleryUpscaleJob?: (jobId: string) => void;
  onSaveAsCharacter?: (
    asset: AssetRecord,
    panels?: import("../../types/generation").CharacterSheetPanel[],
    sidecar?: import("../../types/gallery").GenerationSidecarConfig | null
  ) => void;
  onSendPanelsToVideoRef2VA?: (
    panels: import("../../types/generation").CharacterSheetPanel[],
    append?: boolean,
    asset?: AssetRecord
  ) => void;
  isGenerationBusy?: boolean;
  onUpscaleBusyChange?: (busy: boolean) => void;
}

export const GalleryView: React.FC<GalleryViewProps> = ({
  workspacePath,
  onAddLog,
  onSendToRef2Img,
  onSendToEdit,
  onSendToCharSheet,
  onSendToRestore,
  onSendToVideoI2V,
  onSendToVideoRef2VA,
  onSendToRemaster2k,
  onSendToCharSwap,
  onRepeatPrompt,
  onContinueWithLastFrame,
  onUseAsReference,
  onOpenInFolder,
  isSeedvr2Installed = true,
  isRtxVsrInstalled = false,
  supportsRtxVsr = false,
  onRegisterGalleryUpscaleJob,
  onSaveAsCharacter,
  onSendPanelsToVideoRef2VA,
  isGenerationBusy = false,
  onUpscaleBusyChange,
}) => {
  const { t } = useI18n();
  const [assets, setAssets] = useState<AssetRecord[]>([]);
  const [isLoading, setIsLoading] = useState<boolean>(true);
  const [isRefreshing, setIsRefreshing] = useState<boolean>(false);
  const [searchQuery, setSearchQuery] = useState<string>("");
  const deferredSearch = useDeferredValue(searchQuery);
  const [selectedCategory, setSelectedCategory] = useState<GalleryCategory>("all");
  const [sortMode, setSortMode] = useState<GallerySortMode>("newest");
  const [gridScale, setGridScale] = useState<GalleryGridScale>(readStoredGridScale);
  const [visibleCount, setVisibleCount] = useState<number>(BATCH_SIZE);
  const [activeLightboxAsset, setActiveLightboxAsset] = useState<AssetRecord | null>(null);
  const [isDraggingOver, setIsDraggingOver] = useState<boolean>(false);
  const [isImporting, setIsImporting] = useState<boolean>(false);
  const [viewMode, setViewMode] = useState<"grid" | "list">("grid");
  const [assetToDelete, setAssetToDelete] = useState<AssetRecord | null>(null);
  const [selectedIds, setSelectedIds] = useState<Set<string>>(() => new Set());
  const [bulkDeleteIds, setBulkDeleteIds] = useState<string[] | null>(null);
  const [undoToast, setUndoToast] = useState<{ ids: string[]; label: string } | null>(null);
  const [isRestoringUndo, setIsRestoringUndo] = useState(false);
  const undoTimerRef = useRef<number | null>(null);

  const showUndoToast = useCallback((ids: string[], label: string) => {
    if (undoTimerRef.current) {
      window.clearTimeout(undoTimerRef.current);
    }
    setUndoToast({ ids, label });
    undoTimerRef.current = window.setTimeout(() => {
      setUndoToast(null);
      undoTimerRef.current = null;
    }, 8000);
  }, []);

  useEffect(() => {
    return () => {
      if (undoTimerRef.current) window.clearTimeout(undoTimerRef.current);
    };
  }, []);

  const handleUndoDelete = async () => {
    if (!undoToast || isRestoringUndo) return;
    setIsRestoringUndo(true);
    const restored: AssetRecord[] = [];
    for (const id of undoToast.ids) {
      try {
        const rec = await restoreLibraryAsset(workspacePath, id);
        restored.push(rec);
      } catch (err) {
        onAddLog?.(t("assets.gallery.logRestoreFailed", { error: String(err) }), "warn");
      }
    }
    if (restored.length > 0) {
      setAssets((prev) => {
        const existing = new Set(prev.map((a) => a.id));
        const toAdd = restored.filter((r) => !existing.has(r.id));
        return [...toAdd, ...prev];
      });
      onAddLog?.(t("assets.gallery.logRestored", { count: restored.length }), "info");
    }
    if (undoTimerRef.current) {
      window.clearTimeout(undoTimerRef.current);
      undoTimerRef.current = null;
    }
    setUndoToast(null);
    setIsRestoringUndo(false);
  };
  const [isDeleting, setIsDeleting] = useState<boolean>(false);

  useEffect(() => {
    if (!assetToDelete && !(bulkDeleteIds && bulkDeleteIds.length > 0)) return;
    const onKeyDown = (e: KeyboardEvent) => {
      if (e.key === "Escape" && !isDeleting) {
        if (assetToDelete) setAssetToDelete(null);
        else if (bulkDeleteIds && bulkDeleteIds.length > 0) setBulkDeleteIds(null);
      }
    };
    window.addEventListener("keydown", onKeyDown);
    return () => window.removeEventListener("keydown", onKeyDown);
  }, [assetToDelete, bulkDeleteIds, isDeleting]);
  const [isUpscaling, setIsUpscaling] = useState<boolean>(false);
  const [upscaleStatusText, setUpscaleStatusText] = useState<string | null>(null);
  const [upscaleError, setUpscaleError] = useState<string | null>(null);
  const upscalingJobIdRef = useRef<string | null>(null);

  useEffect(() => {
    onUpscaleBusyChange?.(isUpscaling);
  }, [isUpscaling, onUpscaleBusyChange]);

  const [playingAudioId, setPlayingAudioId] = useState<string | null>(null);
  const listAudioRef = useRef<HTMLAudioElement | null>(null);
  const fileInputRef = useRef<HTMLInputElement>(null);
  const lastSyncAtRef = useRef<number>(0);
  const lastSelectedIdRef = useRef<string | null>(null);
  const loadMoreSentinelRef = useRef<HTMLDivElement | null>(null);

  const handleGridScaleChange = useCallback((scale: GalleryGridScale) => {
    setGridScale(scale);
    try {
      localStorage.setItem(GRID_SCALE_STORAGE_KEY, scale);
    } catch {
      // ignore
    }
  }, []);

  // Load assets from backend (async non-blocking in Rust)
  const loadAssets = useCallback(
    async (showRefreshIndicator = false) => {
      if (showRefreshIndicator) setIsRefreshing(true);
      else setIsLoading(true);
      lastSyncAtRef.current = Date.now();

      try {
        const records = await listLibraryAssets(workspacePath);
        setAssets((prev) => (areAssetListsEquivalent(prev, records) ? prev : records));
      } catch (err) {
        onAddLog?.(t("assets.gallery.logLoadError", { error: String(err) }), "error");
      } finally {
        setIsLoading(false);
        setIsRefreshing(false);
      }
    },
    [workspacePath, onAddLog]
  );

  useEffect(() => {
    loadAssets();
  }, [loadAssets]);

  // Listen for background 384px JPEG thumbnail updates from Rust
  useEffect(() => {
    if (!isTauri()) return;
    let disposed = false;
    let unlistenThumbs: (() => void) | undefined;
    import("@tauri-apps/api/event").then(({ listen }) => {
      listen<{ id: string; thumbnail_path: string }[]>("gallery-thumbnails-ready", (event) => {
        if (disposed) return;
        const updates = event.payload;
        if (!Array.isArray(updates) || updates.length === 0) return;
        const map = new Map<string, string>();
        for (const u of updates) {
          map.set(u.id, u.thumbnail_path);
        }
        setAssets((prev) => {
          let changed = false;
          const next = prev.map((a) => {
            const thumb = map.get(a.id);
            if (thumb && a.thumbnail_path !== thumb) {
              changed = true;
              return { ...a, thumbnail_path: thumb };
            }
            return a;
          });
          return changed ? next : prev;
        });
      }).then((fn) => {
        if (disposed) fn();
        else unlistenThumbs = fn;
      });
    });
    return () => {
      disposed = true;
      unlistenThumbs?.();
    };
  }, []);

  // Automatically refresh gallery when a new generation completes in background
  useEffect(() => {
    let cancelled = false;
    let unlistenProgress: (() => void) | undefined;
    let unlistenComplete: (() => void) | undefined;
    let unlistenError: (() => void) | undefined;

    onGenerationProgress((p) => {
      if (upscalingJobIdRef.current && p.job_id === upscalingJobIdRef.current) {
        const pct = Math.max(5, Math.min(99, Math.round(p.percent || 0)));
        setUpscaleStatusText(`${p.phase || t("assets.gallery.upscalingFallback")} (${pct}%)`);
      }
    }).then((fn) => {
      if (cancelled) fn();
      else unlistenProgress = fn;
    });

    onGenerationComplete(async (payload) => {
      const isOurUpscale = Boolean(
        upscalingJobIdRef.current && payload.job_id === upscalingJobIdRef.current
      );
      if (isOurUpscale) {
        upscalingJobIdRef.current = null;
        setIsUpscaling(false);
        setUpscaleStatusText(null);
        setUpscaleError(null);
      }

      try {
        lastSyncAtRef.current = Date.now();
        const records = await listLibraryAssets(workspacePath);
        if (cancelled) return;
        setAssets(records);
        if (isOurUpscale) {
          const created = records.find(
            (r) =>
              (payload.asset_id && r.id === payload.asset_id) ||
              (payload.output_path && r.path === payload.output_path) ||
              (payload.output_filename && r.filename === payload.output_filename)
          );
          if (created) {
            setActiveLightboxAsset(created);
          }
        }
      } catch {
        if (!cancelled) loadAssets(true);
      }
    }).then((fn) => {
      if (cancelled) fn();
      else unlistenComplete = fn;
    });

    onGenerationError((err) => {
      if (upscalingJobIdRef.current && err.job_id === upscalingJobIdRef.current) {
        upscalingJobIdRef.current = null;
        setIsUpscaling(false);
        setUpscaleStatusText(null);
        setUpscaleError(err.error || t("assets.gallery.upscaleErrorFallback"));
      }
    }).then((fn) => {
      if (cancelled) fn();
      else unlistenError = fn;
    });

    return () => {
      cancelled = true;
      if (unlistenProgress) unlistenProgress();
      if (unlistenComplete) unlistenComplete();
      if (unlistenError) unlistenError();
    };
  }, [loadAssets, workspacePath]);

  // Throttled background sync when returning focus to the app (max once per 15s)
  useEffect(() => {
    const syncIfStale = () => {
      if (Date.now() - lastSyncAtRef.current < FOCUS_SYNC_COOLDOWN_MS) return;
      loadAssets(true);
    };
    const onVisibilityChange = () => {
      if (document.visibilityState === "visible") syncIfStale();
    };
    window.addEventListener("focus", syncIfStale);
    document.addEventListener("visibilitychange", onVisibilityChange);
    return () => {
      window.removeEventListener("focus", syncIfStale);
      document.removeEventListener("visibilitychange", onVisibilityChange);
    };
  }, [loadAssets]);

  const [refineOriginAsset, setRefineOriginAsset] = useState<AssetRecord | null>(null);

  const handleRefineDetailsAsset = useCallback(
    async (asset: AssetRecord) => {
      if (isUpscaling) return;
      setRefineOriginAsset(asset);
      setIsUpscaling(true);
      setUpscaleError(null);
      setUpscaleStatusText(t("assets.gallery.analyzingDetails"));
      onAddLog?.(
        t("assets.gallery.logDetailStart", { filename: asset.filename }),
        "info",
        "comfy"
      );

      try {
        const jobId = await refineImageDetails({
          workspace_path: workspacePath,
          source_path: asset.path,
        });
        upscalingJobIdRef.current = jobId;
        onRegisterGalleryUpscaleJob?.(jobId);
      } catch (err) {
        upscalingJobIdRef.current = null;
        setIsUpscaling(false);
        setUpscaleStatusText(null);
        setUpscaleError(String(err));
        onAddLog?.(t("assets.gallery.logDetailError", { error: String(err) }), "error", "comfy");
      }
    },
    [isUpscaling, workspacePath, onAddLog, onRegisterGalleryUpscaleJob]
  );

  const handleUpscaleAsset = useCallback(
    async (asset: AssetRecord, scale: 2 | 4, method: "nomos" | "seedvr2") => {
      if (isUpscaling) return;
      const methodLabel = method === "seedvr2" ? "SeedVR2" : "Nomos";
      setIsUpscaling(true);
      setUpscaleError(null);
      setUpscaleStatusText(t("assets.gallery.upscalingScale", { scale, method: methodLabel }));
      onAddLog?.(
        t("assets.gallery.logUpscaleStart", { scale, method: methodLabel, filename: asset.filename }),
        "info",
        "comfy"
      );

      try {
        const jobId = await upscaleImage({
          workspace_path: workspacePath,
          source_path: asset.path,
          scale_factor: scale,
          method,
        });
        upscalingJobIdRef.current = jobId;
        onRegisterGalleryUpscaleJob?.(jobId);
      } catch (err) {
        upscalingJobIdRef.current = null;
        setIsUpscaling(false);
        setUpscaleStatusText(null);
        setUpscaleError(String(err));
        onAddLog?.(t("assets.gallery.logUpscaleError", { error: String(err) }), "error", "comfy");
      }
    },
    [isUpscaling, workspacePath, onAddLog, onRegisterGalleryUpscaleJob]
  );

  const handleUpscaleVideoAsset = useCallback(
    async (
      asset: AssetRecord,
      method: "rtx_vsr" | "fast" | "quality",
      targetPreset: "fullhd" | "2x"
    ) => {
      if (isUpscaling) return;
      const methodLabel =
        method === "rtx_vsr" ? "RTX VSR" : method === "quality" ? "SeedVR2" : "Nomos";
      const presetLabel = targetPreset === "2x" ? "2×" : "FullHD";
      setIsUpscaling(true);
      setUpscaleError(null);
      setUpscaleStatusText(t("assets.gallery.upscalingVideo", { preset: presetLabel, method: methodLabel }));
      onAddLog?.(
        t("assets.gallery.logUpscaleVideoStart", { preset: presetLabel, method: methodLabel, filename: asset.filename }),
        "info",
        "comfy"
      );

      try {
        const jobId = await upscaleVideo({
          workspace_path: workspacePath,
          source_path: asset.path,
          method,
          target_preset: targetPreset,
        });
        upscalingJobIdRef.current = jobId;
        onRegisterGalleryUpscaleJob?.(jobId);
      } catch (err) {
        upscalingJobIdRef.current = null;
        setIsUpscaling(false);
        setUpscaleStatusText(null);
        setUpscaleError(String(err));
        onAddLog?.(t("assets.gallery.logUpscaleVideoError", { error: String(err) }), "error", "comfy");
      }
    },
    [isUpscaling, workspacePath, onAddLog, onRegisterGalleryUpscaleJob]
  );

  const handleCancelUpscale = useCallback(async () => {
    try {
      await interruptGeneration();
    } catch {
      // ignore
    }
    upscalingJobIdRef.current = null;
    setIsUpscaling(false);
    setUpscaleStatusText(null);
  }, []);

  // Category counts
  const counts = useMemo(() => {
    let image = 0;
    let character_sheet = 0;
    let video = 0;
    let audio = 0;
    let favorite = 0;

    for (const a of assets) {
      if (a.is_favorite) favorite++;
      if (a.asset_type === "image" || a.asset_type === "imported_image") image++;
      else if (a.asset_type === "character_sheet") character_sheet++;
      else if (a.asset_type === "video") video++;
      else if (a.asset_type === "audio") audio++;
    }

    return { all: assets.length, image, character_sheet, video, audio, favorite };
  }, [assets]);

  const categoryTabs: {
    id: GalleryCategory;
    label: string;
    icon: React.ElementType;
    count: number;
  }[] = [
    { id: "all", label: t("assets.gallery.catAll"), icon: Layers, count: counts.all },
    { id: "image", label: t("assets.gallery.catImage"), icon: ImageIcon, count: counts.image },
    { id: "character_sheet", label: t("assets.gallery.catSheet"), icon: Users, count: counts.character_sheet },
    { id: "video", label: t("assets.gallery.catVideo"), icon: Film, count: counts.video },
    { id: "audio", label: t("assets.gallery.catAudio"), icon: Volume2, count: counts.audio },
    { id: "favorite", label: t("assets.gallery.catFavorite"), icon: Star, count: counts.favorite },
  ];

  // Filtered + sorted assets (uses deferredSearch for smooth typing)
  const filteredAssets = useMemo(() => {
    let list = assets;

    if (selectedCategory === "favorite") {
      list = list.filter((a) => a.is_favorite);
    } else if (selectedCategory === "image") {
      list = list.filter((a) => a.asset_type === "image" || a.asset_type === "imported_image");
    } else if (selectedCategory === "character_sheet") {
      list = list.filter((a) => a.asset_type === "character_sheet");
    } else if (selectedCategory === "video") {
      list = list.filter((a) => a.asset_type === "video");
    } else if (selectedCategory === "audio") {
      list = list.filter((a) => a.asset_type === "audio");
    }

    if (deferredSearch.trim()) {
      const q = deferredSearch.toLowerCase().trim();
      list = list.filter(
        (a) =>
          a.filename.toLowerCase().includes(q) ||
          (a.prompt_ru && a.prompt_ru.toLowerCase().includes(q)) ||
          (a.prompt_en && a.prompt_en.toLowerCase().includes(q)) ||
          (a.engine && a.engine.toLowerCase().includes(q))
      );
    }

    if (sortMode === "oldest") {
      return [...list].sort((a, b) => a.created_at.localeCompare(b.created_at));
    }
    if (sortMode === "name") {
      return [...list].sort((a, b) => a.filename.localeCompare(b.filename));
    }
    return list;
  }, [assets, selectedCategory, deferredSearch, sortMode]);

  // Reset visible batch when filter/sort changes
  useEffect(() => {
    setVisibleCount(BATCH_SIZE);
  }, [selectedCategory, deferredSearch, sortMode, viewMode]);

  // Progressive infinite scroll: mount 48 cards initially, append 48 as user scrolls
  useEffect(() => {
    const sentinel = loadMoreSentinelRef.current;
    if (!sentinel || visibleCount >= filteredAssets.length) return;
    const observer = new IntersectionObserver(
      (entries) => {
        if (entries.some((e) => e.isIntersecting)) {
          setVisibleCount((prev) => Math.min(filteredAssets.length, prev + BATCH_SIZE));
        }
      },
      { rootMargin: "400px" }
    );
    observer.observe(sentinel);
    return () => observer.disconnect();
  }, [visibleCount, filteredAssets.length]);

  const visibleAssets = useMemo(
    () => filteredAssets.slice(0, visibleCount),
    [filteredAssets, visibleCount]
  );

  // Stable callbacks for React.memo(AssetCard)
  const handleOpenLightbox = useCallback((asset: AssetRecord) => {
    setActiveLightboxAsset(asset);
  }, []);

  const handleToggleFavorite = useCallback(
    async (asset: AssetRecord) => {
      try {
        const newFav = await toggleFavoriteAsset(workspacePath, asset.id);
        const isFav = newFav ?? !asset.is_favorite;
        setAssets((prev) =>
          prev.map((a) => (a.id === asset.id ? { ...a, is_favorite: isFav } : a))
        );
        setActiveLightboxAsset((prev) =>
          prev && prev.id === asset.id ? { ...prev, is_favorite: isFav } : prev
        );
        onAddLog?.(
          t("assets.gallery.logFavEntry", { action: isFav ? t("assets.gallery.logFavAdded") : t("assets.gallery.logFavRemoved"), filename: asset.filename }),
          "info"
        );
      } catch (err) {
        onAddLog?.(t("assets.gallery.logFavError", { error: String(err) }), "error");
      }
    },
    [workspacePath, onAddLog]
  );

  // Multi-select with Shift+Click range selection
  const filteredAssetsRef = useRef<AssetRecord[]>(filteredAssets);
  filteredAssetsRef.current = filteredAssets;

  const handleToggleSelect = useCallback((asset: AssetRecord, shiftKey = false) => {
    setSelectedIds((prev) => {
      const next = new Set(prev);
      if (shiftKey && lastSelectedIdRef.current) {
        const list = filteredAssetsRef.current;
        const fromIdx = list.findIndex((a) => a.id === lastSelectedIdRef.current);
        const toIdx = list.findIndex((a) => a.id === asset.id);
        if (fromIdx !== -1 && toIdx !== -1) {
          const [start, end] = fromIdx <= toIdx ? [fromIdx, toIdx] : [toIdx, fromIdx];
          for (let i = start; i <= end; i++) {
            next.add(list[i].id);
          }
          lastSelectedIdRef.current = asset.id;
          return next;
        }
      }
      if (next.has(asset.id)) next.delete(asset.id);
      else next.add(asset.id);
      lastSelectedIdRef.current = asset.id;
      return next;
    });
  }, []);

  const handleSelectAllFiltered = useCallback(() => {
    setSelectedIds((prev) => {
      const next = new Set(prev);
      for (const a of filteredAssets) {
        next.add(a.id);
      }
      return next;
    });
  }, [filteredAssets]);

  const handleClearSelection = useCallback(() => {
    setSelectedIds(new Set());
    lastSelectedIdRef.current = null;
  }, []);

  const requestDelete = useCallback((asset: AssetRecord) => {
    setAssetToDelete(asset);
  }, []);

  const confirmDelete = async () => {
    if (!assetToDelete || isDeleting) return;
    const asset = assetToDelete;
    setIsDeleting(true);
    try {
      await deleteLibraryAsset(workspacePath, asset.id);
      setAssets((prev) => prev.filter((a) => a.id !== asset.id));
      setSelectedIds((prev) => {
        if (!prev.has(asset.id)) return prev;
        const next = new Set(prev);
        next.delete(asset.id);
        return next;
      });
      if (activeLightboxAsset && activeLightboxAsset.id === asset.id) {
        setActiveLightboxAsset(null);
      }
      if (playingAudioId === asset.id) {
        setPlayingAudioId(null);
        if (listAudioRef.current) listAudioRef.current.pause();
      }
      onAddLog?.(t("assets.gallery.logMovedToTrash", { filename: asset.filename }), "info");
      showUndoToast([asset.id], t("assets.gallery.toastDeletedFile", { filename: asset.filename }));
      setAssetToDelete(null);
    } catch (err) {
      onAddLog?.(t("assets.gallery.logDeleteError", { error: String(err) }), "error");
    } finally {
      setIsDeleting(false);
    }
  };

  const confirmBulkDelete = async () => {
    if (!bulkDeleteIds || bulkDeleteIds.length === 0 || isDeleting) return;
    setIsDeleting(true);
    const deletedOk = new Set<string>();
    let failedCount = 0;

    for (const id of bulkDeleteIds) {
      try {
        await deleteLibraryAsset(workspacePath, id);
        deletedOk.add(id);
      } catch (err) {
        failedCount++;
        onAddLog?.(t("assets.gallery.logDeleteErrorId", { id, error: String(err) }), "error");
      }
    }

    if (deletedOk.size > 0) {
      setAssets((prev) => prev.filter((a) => !deletedOk.has(a.id)));
      setSelectedIds((prev) => {
        const next = new Set(prev);
        for (const id of deletedOk) next.delete(id);
        return next;
      });
      if (activeLightboxAsset && deletedOk.has(activeLightboxAsset.id)) {
        setActiveLightboxAsset(null);
      }
      if (playingAudioId && deletedOk.has(playingAudioId)) {
        setPlayingAudioId(null);
        if (listAudioRef.current) listAudioRef.current.pause();
      }
      onAddLog?.(
        t("assets.gallery.logBulkDeleted", { count: deletedOk.size, failed: failedCount > 0 ? t("assets.gallery.logBulkFailedPart", { count: failedCount }) : "" }),
        failedCount > 0 ? "warn" : "info"
      );
      showUndoToast(Array.from(deletedOk), t("assets.gallery.toastDeletedCount", { count: deletedOk.size }));
    }

    setBulkDeleteIds(null);
    setIsDeleting(false);
  };

  const handleApplyWatermark = useCallback(
    async (asset: AssetRecord) => {
      try {
        await applyWatermarkToGalleryItem(workspacePath, asset.path);
        onAddLog?.(t("watermark.gallerySignSuccess"), "info", "system");
        await loadAssets(true);
      } catch (err) {
        const msg = err instanceof Error ? err.message : String(err);
        onAddLog?.(t("watermark.gallerySignError", { error: msg }), "error", "system");
      }
    },
    [workspacePath, onAddLog, t, loadAssets]
  );

  const handleOpenInExplorer = useCallback(
    async (path: string) => {
      try {
        await openAssetInExplorer(path);
        onAddLog?.(t("assets.gallery.logExplorerOpen", { path }), "info", "system");
      } catch (err) {
        onAddLog?.(t("assets.gallery.logExplorerError", { error: String(err) }), "error", "system");
      }
    },
    [onAddLog]
  );

  const handleSaveWithoutMetadata = useCallback(
    async (asset: AssetRecord): Promise<string | null> => {
      try {
        const savedPath = await saveImageWithoutMetadata(asset.path, asset.filename);
        if (savedPath) {
          onAddLog?.(t("assets.gallery.logSavedClean", { path: savedPath }), "info");
        }
        return savedPath;
      } catch (err) {
        onAddLog?.(
          t("assets.gallery.logSaveCleanError", { error: String(err) }),
          "error"
        );
        throw err;
      }
    },
    [onAddLog]
  );

  const handleImportClick = async () => {
    try {
      const selectedPath = await pickMediaFile();
      if (selectedPath) {
        setIsImporting(true);
        const imported = await importLibraryAsset(workspacePath, selectedPath);
        setAssets((prev) => [imported, ...prev]);
        onAddLog?.(t("assets.gallery.logImportOk", { filename: imported.filename }), "info");
        setIsImporting(false);
      }
      if (isTauri()) return;
    } catch (err) {
      console.warn("pickMediaFile error:", err);
      onAddLog?.(t("assets.gallery.logImportError", { error: String(err) }), "error");
      setIsImporting(false);
      if (isTauri()) return;
    }

    fileInputRef.current?.click();
  };

  const resolveDroppedMediaPath = async (file: File): Promise<string | null> => {
    const nativePath = (file as unknown as { path?: string }).path;
    if (nativePath) return nativePath;
    if (isTauri()) {
      const bytes = new Uint8Array(await file.arrayBuffer());
      return await saveDroppedTempMedia(workspacePath, file.name, bytes);
    }
    return null;
  };

  const handleFileInputChange = async (e: React.ChangeEvent<HTMLInputElement>) => {
    const files = e.target.files;
    if (!files || files.length === 0) return;

    setIsImporting(true);
    for (let i = 0; i < files.length; i++) {
      const file = files[i];
      try {
        const filePath = await resolveDroppedMediaPath(file);
        if (!filePath) {
          onAddLog?.(t("assets.gallery.logImportNoPath", { name: file.name }), "error");
          continue;
        }
        const record = await importLibraryAsset(workspacePath, filePath);
        setAssets((prev) => [record, ...prev]);
        onAddLog?.(t("assets.gallery.logImportFileOk", { name: file.name }), "info");
      } catch (err) {
        onAddLog?.(t("assets.gallery.logImportFileFail", { name: file.name, error: String(err) }), "error");
      }
    }
    setIsImporting(false);
    e.target.value = "";
  };

  const handleDragOver = (e: React.DragEvent) => {
    e.preventDefault();
    e.stopPropagation();
    setIsDraggingOver(true);
  };

  const handleDragLeave = (e: React.DragEvent) => {
    e.preventDefault();
    e.stopPropagation();
    if (e.currentTarget.contains(e.relatedTarget as Node)) return;
    setIsDraggingOver(false);
  };

  const handleDrop = async (e: React.DragEvent) => {
    e.preventDefault();
    e.stopPropagation();
    setIsDraggingOver(false);

    const files = e.dataTransfer.files;
    if (!files || files.length === 0) return;

    setIsImporting(true);
    for (let i = 0; i < files.length; i++) {
      const file = files[i];
      const isMedia =
        file.type.startsWith("image/") ||
        file.type.startsWith("video/") ||
        file.type.startsWith("audio/") ||
        /\.(png|jpe?g|webp|mp4|webm|wav|mp3|ogg|flac|m4a|opus)$/i.test(file.name);

      if (!isMedia) continue;

      try {
        const filePath = await resolveDroppedMediaPath(file);
        if (!filePath) {
          onAddLog?.(t("assets.gallery.logImportNoPath", { name: file.name }), "error");
          continue;
        }
        const record = await importLibraryAsset(workspacePath, filePath);
        setAssets((prev) => [record, ...prev]);
        onAddLog?.(t("assets.gallery.logImportDropOk", { name: file.name }), "info");
      } catch (err) {
        onAddLog?.(t("assets.gallery.logImportDropFail", { name: file.name, error: String(err) }), "error");
      }
    }
    setIsImporting(false);
  };

  const toggleListAudio = (asset: AssetRecord) => {
    if (playingAudioId === asset.id) {
      listAudioRef.current?.pause();
      setPlayingAudioId(null);
    } else {
      setPlayingAudioId(asset.id);
      if (listAudioRef.current) {
        listAudioRef.current.src = convertFileSrc(asset.path);
        listAudioRef.current.play().catch((err) => console.warn(err));
      }
    }
  };

  const cycleSortMode = () => {
    setSortMode((prev) =>
      prev === "newest" ? "oldest" : prev === "oldest" ? "name" : "newest"
    );
  };

  const sortLabel =
    sortMode === "newest" ? t("assets.gallery.sortNewest") : sortMode === "oldest" ? t("assets.gallery.sortOldest") : t("assets.gallery.sortName");

  return (
    <div
      onDragOver={handleDragOver}
      onDragLeave={handleDragLeave}
      onDrop={handleDrop}
      className="flex-1 flex flex-col h-full bg-brand-black overflow-hidden select-none relative"
    >
      <input
        ref={fileInputRef}
        type="file"
        multiple
        accept=".png,.jpg,.jpeg,.webp,.mp4,.webm,.wav,.mp3,.ogg,.flac,.m4a,.opus,image/png,image/jpeg,image/webp,video/mp4,video/webm,audio/*"
        className="hidden"
        onChange={handleFileInputChange}
      />

      <audio
        ref={listAudioRef}
        onEnded={() => setPlayingAudioId(null)}
        className="hidden"
      />

      {/* Drag & Drop Visual Overlay */}
      {isDraggingOver && (
        <div className="absolute inset-0 z-40 bg-brand-black/85 border-2 border-dashed border-brand-accent rounded-2xl m-4 flex flex-col items-center justify-center p-6 pointer-events-none">
          <div className="w-14 h-14 rounded-full bg-brand-accent/20 text-brand-accent flex items-center justify-center mb-3 shadow-xl">
            <Upload className="w-7 h-7 animate-bounce" />
          </div>
          <h3 className="text-base font-bold text-white mb-1">
            {t("assets.gallery.dropTitle")}
          </h3>
          <p className="text-xs text-brand-muted">
            {t("assets.gallery.dropHint")}
          </p>
        </div>
      )}

      {/* Compact Single-Row Header */}
      <div className="px-4 py-2.5 border-b border-brand-border bg-brand-card/70 flex flex-wrap items-center justify-between gap-2.5 shrink-0">
        <div className="flex items-center gap-2.5">
          <div className="p-1.5 rounded-lg bg-brand-input border border-brand-border text-brand-accent">
            <FolderHeart className="w-4 h-4" />
          </div>
          <h2 className="text-sm font-black text-white tracking-wide">{t("assets.gallery.title")}</h2>
          <span className="px-2 py-0.5 rounded-full bg-brand-input border border-brand-border text-[11px] font-mono text-brand-accent font-bold">
            {filteredAssets.length !== counts.all
              ? `${filteredAssets.length} / ${counts.all}`
              : counts.all}
          </span>
        </div>

        {/* Right Header Actions */}
        <div className="flex items-center gap-2 flex-wrap">
          {selectedIds.size > 0 && (
            <div className="flex items-center gap-1.5 px-2 py-1 rounded-lg bg-brand-input border border-brand-accent/50">
              <span className="text-[11px] font-bold text-brand-accent px-1 tabular-nums">
                {t("assets.gallery.selectedCount", { count: selectedIds.size })}
              </span>
              <button
                type="button"
                onClick={handleSelectAllFiltered}
                title={t("assets.gallery.selectAllTitle")}
                className="px-2 py-0.5 rounded bg-brand-card hover:bg-brand-border text-[11px] font-semibold text-white transition-colors flex items-center gap-1 cursor-pointer"
              >
                <CheckSquare className="w-3 h-3 text-brand-accent" />
                <span>{t("assets.gallery.selectAll")}</span>
              </button>
              <button
                type="button"
                onClick={handleClearSelection}
                title={t("assets.gallery.clearSelectionTitle")}
                className="px-2 py-0.5 rounded bg-brand-card hover:bg-brand-border text-[11px] font-semibold text-brand-muted hover:text-white transition-colors cursor-pointer"
              >
                {t("assets.gallery.clearSelection")}
              </button>
              <button
                type="button"
                onClick={() => setBulkDeleteIds(Array.from(selectedIds))}
                className="flex items-center gap-1 px-2.5 py-0.5 bg-rose-600 hover:bg-rose-500 text-white font-bold text-[11px] rounded transition-colors cursor-pointer"
              >
                <Trash2 className="w-3 h-3" />
                <span>{t("assets.gallery.deleteSelected", { count: selectedIds.size })}</span>
              </button>
            </div>
          )}

          <button
            type="button"
            onClick={() => loadAssets(true)}
            title={t("assets.gallery.refreshTitle")}
            disabled={isRefreshing}
            className="p-2 rounded-lg bg-brand-input hover:bg-brand-border text-brand-muted hover:text-white border border-brand-border transition-colors cursor-pointer"
          >
            <RefreshCw className={`w-3.5 h-3.5 ${isRefreshing ? "animate-spin text-brand-accent" : ""}`} />
          </button>

          <button
            type="button"
            onClick={handleImportClick}
            disabled={isImporting}
            className="flex items-center gap-1.5 px-3 py-1.5 bg-brand-accent hover:bg-brand-accent-hover text-black font-extrabold text-xs rounded-lg transition-colors cursor-pointer"
          >
            <Upload className="w-3.5 h-3.5 stroke-[2.5]" />
            <span>{isImporting ? t("assets.gallery.importing") : t("assets.gallery.importBtn")}</span>
          </button>
        </div>
      </div>

      {/* Compact Filter, Sort, Scale & Search Toolbar */}
      <div className="px-4 py-2 border-b border-brand-border bg-brand-black/60 flex flex-wrap items-center justify-between gap-2 shrink-0">
        {/* Category Filter Tabs */}
        <div className="flex items-center gap-1 p-0.5 bg-brand-card rounded-lg border border-brand-border overflow-x-auto">
          {categoryTabs.map((tab) => {
            const Icon = tab.icon;
            const isActive = selectedCategory === tab.id;
            return (
              <button
                key={tab.id}
                type="button"
                onClick={() => setSelectedCategory(tab.id)}
                className={`flex items-center gap-1.5 px-2.5 py-1 rounded-md text-xs font-bold transition-colors whitespace-nowrap cursor-pointer ${
                  isActive
                    ? "bg-brand-accent text-black"
                    : "text-brand-muted hover:text-white hover:bg-brand-input"
                }`}
              >
                <Icon className="w-3.5 h-3.5" />
                <span>{tab.label}</span>
                <span
                  className={`text-[10px] px-1.5 rounded-full font-mono ${
                    isActive
                      ? "bg-black/20 text-black font-extrabold"
                      : "bg-brand-input text-brand-muted"
                  }`}
                >
                  {tab.count}
                </span>
              </button>
            );
          })}
        </div>

        {/* Controls: Search + Sort + Grid Scale (S/M/L) + View Mode */}
        <div className="flex items-center gap-1.5 flex-wrap">
          {/* Search Input (RU/EN prompt, filename, model) */}
          <div className="relative w-56">
            <Search className="w-3.5 h-3.5 absolute left-2.5 top-1/2 -translate-y-1/2 text-brand-muted" />
            <input
              type="text"
              value={searchQuery}
              onChange={(e) => setSearchQuery(e.target.value)}
              placeholder={t("assets.gallery.searchPlaceholder")}
              className="w-full pl-8 pr-7 py-1.5 bg-brand-card border border-brand-border focus:border-brand-accent focus:outline-none rounded-lg text-xs text-white placeholder-brand-muted transition-colors"
            />
            {searchQuery && (
              <button
                type="button"
                onClick={() => setSearchQuery("")}
                className="absolute right-2 top-1/2 -translate-y-1/2 text-brand-muted hover:text-white cursor-pointer"
              >
                <X className="w-3.5 h-3.5" />
              </button>
            )}
          </div>

          {/* Sort Mode Toggle */}
          <button
            type="button"
            onClick={cycleSortMode}
            title={t("assets.gallery.sortTitle")}
            className="flex items-center gap-1 px-2.5 py-1.5 rounded-lg bg-brand-card hover:bg-brand-input border border-brand-border text-xs font-semibold text-brand-muted hover:text-white transition-colors cursor-pointer whitespace-nowrap"
          >
            <ArrowUpDown className="w-3 h-3 text-brand-accent" />
            <span>{sortLabel}</span>
          </button>

          {/* Grid Density Switcher (S / M / L) */}
          {viewMode === "grid" && (
            <div
              className="flex items-center p-0.5 bg-brand-card rounded-lg border border-brand-border"
              title={t("assets.gallery.cardSizeTitle")}
            >
              {(
                [
                  { id: "sm" as const, label: "S", tip: t("assets.gallery.sizeSmTip") },
                  { id: "md" as const, label: "M", tip: t("assets.gallery.sizeMdTip") },
                  { id: "lg" as const, label: "L", tip: t("assets.gallery.sizeLgTip") },
                ] as const
              ).map((opt) => (
                <button
                  key={opt.id}
                  type="button"
                  title={opt.tip}
                  onClick={() => handleGridScaleChange(opt.id)}
                  className={`px-2 py-1 rounded-md text-[11px] font-bold transition-colors cursor-pointer ${
                    gridScale === opt.id
                      ? "bg-brand-accent text-black"
                      : "text-brand-muted hover:text-white hover:bg-brand-input"
                  }`}
                >
                  {opt.label}
                </button>
              ))}
            </div>
          )}

          {/* Grid / List Switcher */}
          <div className="flex items-center p-0.5 bg-brand-card rounded-lg border border-brand-border">
            <button
              type="button"
              onClick={() => setViewMode("grid")}
              title={t("assets.gallery.viewGridTitle")}
              className={`p-1.5 rounded-md transition-colors cursor-pointer ${
                viewMode === "grid"
                  ? "bg-brand-accent text-black"
                  : "text-brand-muted hover:text-white hover:bg-brand-input"
              }`}
            >
              <Grid className="w-3.5 h-3.5" />
            </button>
            <button
              type="button"
              onClick={() => setViewMode("list")}
              title={t("assets.gallery.viewListTitle")}
              className={`p-1.5 rounded-md transition-colors cursor-pointer ${
                viewMode === "list"
                  ? "bg-brand-accent text-black"
                  : "text-brand-muted hover:text-white hover:bg-brand-input"
              }`}
            >
              <List className="w-3.5 h-3.5" />
            </button>
          </div>
        </div>
      </div>

      {/* Main Scrollable Asset Area */}
      <div className="flex-1 overflow-y-auto p-4">
        {isLoading ? (
          <div className={`grid ${GRID_SCALE_CLASSES[gridScale]}`}>
            {Array.from({ length: 12 }).map((_, n) => (
              <div
                key={n}
                className="aspect-square rounded-xl bg-brand-card border border-brand-border animate-pulse"
              />
            ))}
          </div>
        ) : filteredAssets.length > 0 ? (
          viewMode === "list" ? (
            <div className="space-y-2">
              {visibleAssets.map((asset) => {
                const isItemAudio = asset.asset_type === "audio";
                const isItemVideo = asset.asset_type === "video";
                const isPlayingThisAudio = playingAudioId === asset.id;
                const isRowSelected = selectedIds.has(asset.id);

                return (
                  <div
                    key={asset.id}
                    onClick={() => setActiveLightboxAsset(asset)}
                    style={{ contentVisibility: "auto", containIntrinsicSize: "64px" }}
                    className={`p-2.5 bg-brand-card hover:bg-brand-input/70 border rounded-xl flex items-center justify-between gap-3 transition-colors cursor-pointer group ${
                      isRowSelected
                        ? "border-brand-accent ring-1 ring-brand-accent/40"
                        : "border-brand-border hover:border-brand-accent/60"
                    }`}
                  >
                    <div className="flex items-center gap-3 min-w-0 flex-1">
                      <button
                        type="button"
                        onClick={(e) => {
                          e.stopPropagation();
                          handleToggleSelect(asset, e.shiftKey);
                        }}
                        aria-pressed={isRowSelected}
                        title={isRowSelected ? t("assets.gallery.deselectRow") : t("assets.gallery.selectRow")}
                        className={`w-5 h-5 rounded-md border flex items-center justify-center shrink-0 transition-colors cursor-pointer ${
                          isRowSelected
                            ? "bg-brand-accent border-brand-accent text-black"
                            : "bg-brand-black/50 border-brand-border text-transparent hover:border-brand-accent"
                        }`}
                      >
                        <Check className="w-3.5 h-3.5 stroke-[3]" />
                      </button>

                      {isItemAudio ? (
                        <button
                          type="button"
                          onClick={(e) => {
                            e.stopPropagation();
                            toggleListAudio(asset);
                          }}
                          className="w-10 h-10 rounded-lg bg-brand-accent hover:bg-brand-accent-hover text-black flex items-center justify-center shrink-0 cursor-pointer"
                          title={isPlayingThisAudio ? t("assets.gallery.pause") : t("assets.gallery.playAudio")}
                        >
                          {isPlayingThisAudio ? (
                            <Pause className="w-4 h-4 fill-current" />
                          ) : (
                            <Play className="w-4 h-4 fill-current ml-0.5" />
                          )}
                        </button>
                      ) : (
                        <div className="w-11 h-11 rounded-lg bg-brand-black border border-brand-border overflow-hidden shrink-0 relative flex items-center justify-center">
                          <img
                            src={
                              asset.thumbnail_path
                                ? convertFileSrc(asset.thumbnail_path)
                                : convertFileSrc(asset.path)
                            }
                            alt={asset.filename}
                            loading="lazy"
                            decoding="async"
                            className="w-full h-full object-cover"
                          />
                          {isItemVideo && (
                            <div className="absolute inset-0 bg-black/40 flex items-center justify-center">
                              <Play className="w-3.5 h-3.5 text-brand-accent fill-current" />
                            </div>
                          )}
                        </div>
                      )}

                      <div className="min-w-0 flex-1">
                        <div className="flex items-center gap-2">
                          <span className="text-xs font-bold text-white truncate max-w-xs sm:max-w-md">
                            {asset.filename}
                          </span>
                          <span
                            className={`text-[9px] font-bold px-1.5 py-0.2 rounded border ${
                              isItemVideo
                                ? "bg-emerald-950/80 text-emerald-300 border-emerald-700/60"
                                : isItemAudio
                                ? "bg-amber-950/80 text-amber-300 border-amber-700/60"
                                : "bg-brand-input text-brand-accent border-brand-accent/30"
                            }`}
                          >
                            {isItemVideo ? t("assets.gallery.typeVideo") : isItemAudio ? t("assets.gallery.typeAudio") : t("assets.gallery.typeImage")}
                          </span>
                          {asset.engine && (
                            <span className="text-[10px] text-brand-muted truncate max-w-[140px]">
                              {asset.engine}
                            </span>
                          )}
                          {asset.duration && (
                            <span className="text-[10px] font-mono text-brand-accent bg-brand-black/60 px-1.5 rounded border border-brand-border">
                              {t("assets.gallery.secSuffix", { s: Math.round(asset.duration) })}
                            </span>
                          )}
                        </div>
                        <p className="text-[11px] text-brand-muted truncate mt-0.5">
                          {asset.prompt_ru || asset.prompt_en || t("assets.gallery.noPrompt")}
                        </p>
                      </div>
                    </div>

                    <div
                      className="flex items-center gap-1 shrink-0"
                      onClick={(e) => e.stopPropagation()}
                    >
                      {isItemVideo && onContinueWithLastFrame && (
                        <button
                          type="button"
                          onClick={() => onContinueWithLastFrame(asset)}
                          title={t("assets.gallery.continueI2vTitle")}
                          className="px-2 py-1 bg-brand-input hover:bg-brand-accent text-white hover:text-black text-[11px] font-bold rounded-md border border-brand-border transition-colors flex items-center gap-1 cursor-pointer"
                        >
                          <FastForward className="w-3 h-3" />
                          <span>I2V</span>
                        </button>
                      )}

                      {onUseAsReference && (
                        <button
                          type="button"
                          onClick={() => onUseAsReference(asset)}
                          title={t("assets.gallery.useAsRefTitle")}
                          className="px-2 py-1 bg-brand-input hover:bg-brand-accent text-white hover:text-black text-[11px] font-bold rounded-md border border-brand-border transition-colors flex items-center gap-1 cursor-pointer"
                        >
                          <Layers className="w-3 h-3" />
                          <span>{t("assets.gallery.refShort")}</span>
                        </button>
                      )}

                      {onRepeatPrompt && (
                        <button
                          type="button"
                          onClick={() => onRepeatPrompt(asset)}
                          title={t("assets.gallery.repeatPromptTitle")}
                          className="p-1.5 bg-brand-input hover:bg-brand-accent text-white hover:text-black rounded-md border border-brand-border transition-colors cursor-pointer"
                        >
                          <RotateCcw className="w-3.5 h-3.5" />
                        </button>
                      )}

                      <button
                        type="button"
                        onClick={() => handleToggleFavorite(asset)}
                        title={asset.is_favorite ? t("assets.gallery.unfavorite") : t("assets.gallery.favorite")}
                        className={`p-1.5 rounded-md border transition-colors cursor-pointer ${
                          asset.is_favorite
                            ? "bg-brand-accent/20 text-brand-accent border-brand-accent/40"
                            : "bg-brand-input border-brand-border text-brand-muted hover:text-brand-accent"
                        }`}
                      >
                        <Star className={`w-3.5 h-3.5 ${asset.is_favorite ? "fill-current" : ""}`} />
                      </button>

                      <button
                        type="button"
                        onClick={() => {
                          if (onOpenInFolder) onOpenInFolder(asset);
                          else handleOpenInExplorer(asset.path);
                        }}
                        title={t("assets.gallery.openFolderTitle")}
                        className="p-1.5 bg-brand-input hover:bg-brand-border text-brand-muted hover:text-white rounded-md border border-brand-border transition-colors cursor-pointer"
                      >
                        <FolderOpen className="w-3.5 h-3.5" />
                      </button>

                      <button
                        type="button"
                        onClick={() => requestDelete(asset)}
                        title={t("assets.gallery.toTrashTitle")}
                        className="p-1.5 bg-brand-input hover:bg-rose-600 text-brand-muted hover:text-white rounded-md border border-brand-border transition-colors cursor-pointer"
                      >
                        <Trash2 className="w-3.5 h-3.5" />
                      </button>
                    </div>
                  </div>
                );
              })}

              {visibleCount < filteredAssets.length && (
                <div ref={loadMoreSentinelRef} className="py-4 flex justify-center">
                  <button
                    type="button"
                    onClick={() =>
                      setVisibleCount((prev) => Math.min(filteredAssets.length, prev + BATCH_SIZE))
                    }
                    className="px-4 py-1.5 rounded-lg bg-brand-card hover:bg-brand-input border border-brand-border text-xs font-semibold text-brand-muted hover:text-white transition-colors cursor-pointer"
                  >
                    {t("assets.gallery.showMore", { count: filteredAssets.length - visibleCount })}
                  </button>
                </div>
              )}
            </div>
          ) : (
            /* Progressive Cards Grid */
            <>
              <div className={`grid ${GRID_SCALE_CLASSES[gridScale]}`}>
                {visibleAssets.map((asset) => (
                  <AssetCard
                    key={asset.id}
                    asset={asset}
                    isSelected={selectedIds.has(asset.id)}
                    showSelectionCheckbox={selectedIds.size > 0}
                    onToggleSelect={handleToggleSelect}
                    onOpenLightbox={handleOpenLightbox}
                    onToggleFavorite={handleToggleFavorite}
                    onDelete={requestDelete}
                    onOpenInExplorer={handleOpenInExplorer}
                    onSendToEdit={onSendToEdit}
                    onContinueWithLastFrame={onContinueWithLastFrame}
                    onUseAsReference={onUseAsReference}
                    onRepeatPrompt={onRepeatPrompt}
                    onOpenInFolder={onOpenInFolder}
                    onApplyWatermark={handleApplyWatermark}
                  />
                ))}
              </div>

              {visibleCount < filteredAssets.length && (
                <div ref={loadMoreSentinelRef} className="py-6 flex justify-center">
                  <button
                    type="button"
                    onClick={() =>
                      setVisibleCount((prev) => Math.min(filteredAssets.length, prev + BATCH_SIZE))
                    }
                    className="px-4 py-1.5 rounded-lg bg-brand-card hover:bg-brand-input border border-brand-border text-xs font-semibold text-brand-muted hover:text-white transition-colors cursor-pointer"
                  >
                    {t("assets.gallery.showMore", { count: filteredAssets.length - visibleCount })}
                  </button>
                </div>
              )}
            </>
          )
        ) : (
          /* Empty State */
          <div className="h-full flex flex-col items-center justify-center p-12 text-center text-brand-muted select-none">
            <div className="w-14 h-14 rounded-2xl bg-brand-card border border-brand-border flex items-center justify-center mb-3 text-brand-accent">
              {searchQuery ? (
                <Search className="w-7 h-7 opacity-60" />
              ) : selectedCategory === "favorite" ? (
                <Star className="w-7 h-7 opacity-60" />
              ) : selectedCategory === "video" ? (
                <Film className="w-7 h-7 opacity-60" />
              ) : selectedCategory === "audio" ? (
                <Volume2 className="w-7 h-7 opacity-60" />
              ) : (
                <ImageIcon className="w-7 h-7 opacity-60" />
              )}
            </div>

            <h3 className="text-sm font-bold text-white mb-1">
              {searchQuery
                ? t("assets.gallery.emptySearch", { query: searchQuery })
                : selectedCategory === "favorite"
                ? t("assets.gallery.emptyFav")
                : selectedCategory === "video"
                ? t("assets.gallery.emptyVideo")
                : selectedCategory === "audio"
                ? t("assets.gallery.emptyAudio")
                : selectedCategory === "character_sheet"
                ? t("assets.gallery.emptySheet")
                : t("assets.gallery.emptyAll")}
            </h3>

            <p className="text-xs text-brand-muted max-w-md leading-relaxed mb-5">
              {searchQuery
                ? t("assets.gallery.emptySearchHint")
                : selectedCategory === "favorite"
                ? t("assets.gallery.emptyFavHint")
                : t("assets.gallery.emptyAllHint")}
            </p>

            {searchQuery ? (
              <button
                type="button"
                onClick={() => setSearchQuery("")}
                className="px-4 py-2 bg-brand-input hover:bg-brand-border text-white text-xs font-semibold rounded-lg border border-brand-border transition-colors cursor-pointer"
              >
                {t("assets.gallery.resetSearch")}
              </button>
            ) : (
              <button
                type="button"
                onClick={handleImportClick}
                className="flex items-center gap-1.5 px-4 py-2 bg-brand-accent hover:bg-brand-accent-hover text-black font-extrabold text-xs rounded-lg transition-colors cursor-pointer"
              >
                <Plus className="w-4 h-4 stroke-[2.5]" />
                <span>{t("assets.gallery.importFileBtn")}</span>
              </button>
            )}
          </div>
        )}
      </div>

      {/* Fullscreen Lightbox Modal */}
      {activeLightboxAsset && (
        <AssetLightboxModal
          workspacePath={workspacePath}
          asset={activeLightboxAsset}
          assets={filteredAssets}
          onClose={() => setActiveLightboxAsset(null)}
          onNavigate={(nextAsset) => setActiveLightboxAsset(nextAsset)}
          onToggleFavorite={handleToggleFavorite}
          onDelete={requestDelete}
          onOpenInExplorer={handleOpenInExplorer}
          onSendToRef2Img={onSendToRef2Img}
          onSendToEdit={onSendToEdit}
          onSendToCharSheet={onSendToCharSheet}
          onSendToRestore={onSendToRestore}
          onSendToVideoI2V={onSendToVideoI2V}
          onSendToVideoRef2VA={onSendToVideoRef2VA}
          onRepeatPrompt={onRepeatPrompt}
          onContinueWithLastFrame={onContinueWithLastFrame}
          onUseAsReference={onUseAsReference}
          onApplyWatermark={handleApplyWatermark}
          onOpenInFolder={onOpenInFolder}
          isSeedvr2Installed={isSeedvr2Installed}
          isRtxVsrInstalled={isRtxVsrInstalled}
          supportsRtxVsr={supportsRtxVsr}
          isUpscaling={isUpscaling}
          upscaleStatusText={upscaleStatusText}
          upscaleError={upscaleError}
          onUpscaleAsset={handleUpscaleAsset}
          onRefineDetailsAsset={handleRefineDetailsAsset}
          refineOriginAsset={
            refineOriginAsset && refineOriginAsset.id !== activeLightboxAsset.id
              ? refineOriginAsset
              : null
          }
          onBackToRefineOrigin={() => {
            if (refineOriginAsset) {
              setActiveLightboxAsset(refineOriginAsset);
              setRefineOriginAsset(null);
            }
          }}
          onUpscaleVideoAsset={handleUpscaleVideoAsset}
          onSendToRemaster2k={onSendToRemaster2k}
          onSendToCharSwap={onSendToCharSwap}
          onCancelUpscale={handleCancelUpscale}
          onSaveAsCharacter={onSaveAsCharacter}
          onSendPanelsToVideoRef2VA={onSendPanelsToVideoRef2VA}
          onSaveWithoutMetadata={handleSaveWithoutMetadata}
          isGenerationBusy={isGenerationBusy}
        />
      )}

      {/* Delete Confirmation Modal */}
      {assetToDelete && (
        <div
          role="dialog"
          aria-modal="true"
          aria-label={t("assets.gallery.confirmDeleteAria")}
          className="fixed inset-0 z-[60] bg-black/75 flex items-center justify-center p-4"
          onClick={() => !isDeleting && setAssetToDelete(null)}
        >
          <div
            className="w-full max-w-md bg-brand-card border border-brand-border rounded-2xl shadow-2xl overflow-hidden"
            onClick={(e) => e.stopPropagation()}
          >
            <div className="px-5 py-3.5 border-b border-brand-border flex items-center justify-between">
              <div className="flex items-center gap-2.5">
                <div className="w-8 h-8 rounded-lg bg-red-500/15 border border-red-500/30 flex items-center justify-center text-red-400">
                  <Trash2 className="w-4 h-4" />
                </div>
                <h3 className="text-sm font-bold text-white">{t("assets.gallery.confirmDeleteTitle")}</h3>
              </div>
              <button
                type="button"
                disabled={isDeleting}
                onClick={() => setAssetToDelete(null)}
                aria-label={t("assets.gallery.close")}
                title={t("assets.gallery.close")}
                className="text-brand-muted hover:text-white transition-colors cursor-pointer"
              >
                <X className="w-4 h-4" />
              </button>
            </div>

            <div className="p-5 space-y-3">
              <p className="text-xs text-brand-muted leading-relaxed">
                {t("assets.gallery.confirmDeleteBodyBefore")}
                <span className="text-white font-semibold">{t("assets.gallery.windowsTrash")}</span>.
              </p>
              <div className="px-3 py-2 bg-brand-input border border-brand-border rounded-lg">
                <span className="text-xs font-mono text-brand-accent truncate block">
                  {assetToDelete.filename}
                </span>
              </div>
            </div>

            <div className="px-5 py-3 bg-brand-black/30 border-t border-brand-border flex items-center justify-end gap-2">
              <button
                type="button"
                disabled={isDeleting}
                onClick={() => setAssetToDelete(null)}
                className="px-4 py-1.5 text-xs font-semibold text-brand-muted hover:text-white bg-brand-input hover:bg-brand-border border border-brand-border rounded-lg transition-colors cursor-pointer"
              >
                {t("assets.gallery.cancel")}
              </button>
              <button
                type="button"
                disabled={isDeleting}
                onClick={confirmDelete}
                className="px-4 py-1.5 text-xs font-bold text-white bg-red-600 hover:bg-red-500 rounded-lg flex items-center gap-1.5 transition-colors disabled:opacity-50 cursor-pointer"
              >
                <Trash2 className="w-3.5 h-3.5" />
                <span>{isDeleting ? t("assets.gallery.deleting") : t("assets.gallery.toTrashBtn")}</span>
              </button>
            </div>
          </div>
        </div>
      )}

      {/* Bulk Delete Confirmation Modal */}
      {bulkDeleteIds && bulkDeleteIds.length > 0 && (
        <div
          role="dialog"
          aria-modal="true"
          aria-label={t("assets.gallery.confirmBulkAria")}
          className="fixed inset-0 z-[60] bg-black/75 flex items-center justify-center p-4"
          onClick={() => !isDeleting && setBulkDeleteIds(null)}
        >
          <div
            className="w-full max-w-md bg-brand-card border border-brand-border rounded-2xl shadow-2xl overflow-hidden"
            onClick={(e) => e.stopPropagation()}
          >
            <div className="px-5 py-3.5 border-b border-brand-border flex items-center justify-between">
              <div className="flex items-center gap-2.5">
                <div className="w-8 h-8 rounded-lg bg-red-500/15 border border-red-500/30 flex items-center justify-center text-red-400">
                  <Trash2 className="w-4 h-4" />
                </div>
                <h3 className="text-sm font-bold text-white">
                  {t("assets.gallery.confirmBulkTitle", { count: bulkDeleteIds.length })}
                </h3>
              </div>
              <button
                type="button"
                disabled={isDeleting}
                onClick={() => setBulkDeleteIds(null)}
                aria-label={t("assets.gallery.close")}
                title={t("assets.gallery.close")}
                className="text-brand-muted hover:text-white transition-colors cursor-pointer"
              >
                <X className="w-4 h-4" />
              </button>
            </div>

            <div className="p-5 space-y-3">
              <p className="text-xs text-brand-muted leading-relaxed">
                {t("assets.gallery.confirmBulkBodyBefore", { count: bulkDeleteIds.length })}
                <span className="text-white font-semibold">{t("assets.gallery.windowsTrash")}</span>.
              </p>
              <div className="max-h-28 overflow-y-auto px-3 py-2 bg-brand-input border border-brand-border rounded-lg space-y-1">
                {assets
                  .filter((a) => bulkDeleteIds.includes(a.id))
                  .slice(0, 6)
                  .map((a) => (
                    <div key={a.id} className="text-[11px] font-mono text-brand-accent truncate">
                      {a.filename}
                    </div>
                  ))}
                {bulkDeleteIds.length > 6 && (
                  <div className="text-[11px] text-brand-muted">
                    {t("assets.gallery.andMore", { count: bulkDeleteIds.length - 6 })}
                  </div>
                )}
              </div>
            </div>

            <div className="px-5 py-3 bg-brand-black/30 border-t border-brand-border flex items-center justify-end gap-2">
              <button
                type="button"
                disabled={isDeleting}
                onClick={() => setBulkDeleteIds(null)}
                className="px-4 py-1.5 text-xs font-semibold text-brand-muted hover:text-white bg-brand-input hover:bg-brand-border border border-brand-border rounded-lg transition-colors cursor-pointer"
              >
                {t("assets.gallery.cancel")}
              </button>
              <button
                type="button"
                disabled={isDeleting}
                onClick={confirmBulkDelete}
                className="px-4 py-1.5 text-xs font-bold text-white bg-red-600 hover:bg-red-500 rounded-lg flex items-center gap-1.5 transition-colors disabled:opacity-50 cursor-pointer"
              >
                <Trash2 className="w-3.5 h-3.5" />
                <span>{isDeleting ? t("assets.gallery.deleting") : t("assets.gallery.deleteCountBtn", { count: bulkDeleteIds.length })}</span>
              </button>
            </div>
          </div>
        </div>
      )}

      {/* Undo Delete Toast */}
      {undoToast && (
        <div className="fixed bottom-12 left-1/2 -translate-x-1/2 z-50 flex items-center gap-3 px-4 py-2.5 rounded-xl bg-brand-card border border-brand-accent/60 shadow-2xl text-xs text-brand-text animate-in fade-in slide-in-from-bottom-2 duration-150">
          <Trash2 className="w-4 h-4 text-brand-accent shrink-0" />
          <span className="font-medium max-w-[280px] truncate">{undoToast.label}</span>
          <button
            type="button"
            disabled={isRestoringUndo}
            onClick={handleUndoDelete}
            className="inline-flex items-center gap-1 px-2.5 py-1 rounded-lg bg-brand-accent text-black font-bold hover:brightness-110 transition-all cursor-pointer disabled:opacity-50"
          >
            <RotateCcw className="w-3.5 h-3.5" />
            <span>{isRestoringUndo ? t("assets.gallery.restoring") : t("assets.gallery.undo")}</span>
          </button>
          <button
            type="button"
            onClick={() => setUndoToast(null)}
            className="p-0.5 text-brand-muted hover:text-brand-text cursor-pointer"
            title={t("assets.gallery.dismiss")}
          >
            <X className="w-3.5 h-3.5" />
          </button>
        </div>
      )}
    </div>
  );
};
