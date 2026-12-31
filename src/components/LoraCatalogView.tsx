import React, { useState, useEffect, useMemo, useCallback, useRef } from "react";
import { useI18n } from "../i18n";
import {
  Search,
  Download,
  Trash2,
  Plus,
  RefreshCw,
  CheckCircle,
  Sliders,
  Sparkles,
  AlertCircle,
  X,
  Flame,
  Loader2,
  LayoutGrid,
  List,
  Image as ImageIcon,
  Copy,
  Check,
  ChevronDown,
  ChevronRight,
  Upload,
} from "lucide-react";
import { LoraCategory, LoraDownloadProgress, LoraRegistryItem } from "../types/lora";
import {
  deleteLoraFile,
  downloadLora,
  getLorasRegistry,
  isTauri,
  pickLoraPreviewImage,
  saveLoraCard,
  setLoraPreview,
  syncMissingLoraPreviews,
} from "../utils/tauri";

import {
  filterLoraTagsForLocale,
  formatLoraDescription,
  formatLoraDisplayName,
  isVideoPreviewSrc as isVideoPreview,
  resolveLoraPreviewSrc as resolvePreviewSrc,
} from "../utils/loraPreview";

type CatalogViewMode = "list" | "grid";

const VIEW_MODE_KEY = "xaxix_lora_catalog_view_mode";

const IMAGE_MODE_BADGE_KEYS: Record<string, string> = {
  txt2img: "assets.loraCatalog.modeTxt2Img",
  ref2img: "assets.loraCatalog.modeRef2Img",
  edit: "assets.loraCatalog.modeEdit",
  charsheet: "assets.loraCatalog.modeCharsheet",
  txt2vid: "assets.loraCatalog.modeTxt2Vid",
  img2vid: "assets.loraCatalog.modeImg2Vid",
  flf2vid: "assets.loraCatalog.modeFlf2Vid",
  ref2vid: "assets.loraCatalog.modeRef2Vid",
};

function isBoilerplateDescription(item: LoraRegistryItem): boolean {
  const desc = (item.description || "").trim();
  if (!desc) return true;
  return (
    desc.startsWith("Civitai LoRA для FLUX.2 klein 9B (") || // i18n-ignore
    desc.startsWith("Civitai LoRA для MiniMax H3 (") // i18n-ignore
  );
}

interface LoraCatalogViewProps {
  workspacePath: string;
  onAddLog?: (msg: string, type?: "info" | "warn" | "error" | "download") => void;
}

export const LoraCatalogView: React.FC<LoraCatalogViewProps> = ({
  workspacePath,
  onAddLog,
}) => {
  const { t, isRu } = useI18n();
  const [loras, setLoras] = useState<LoraRegistryItem[]>([]);
  const [unindexedFiles, setUnindexedFiles] = useState<string[]>([]);
  const [showUnindexedNames, setShowUnindexedNames] = useState<boolean>(false);
  const [isLoading, setIsLoading] = useState<boolean>(true);
  const [searchQuery, setSearchQuery] = useState<string>("");
  const [selectedModelFilter, setSelectedModelFilter] = useState<"all" | "klein9b" | "moss" | "qwen21" | "ideogram46" | "video">("all");
  const [selectedMode, setSelectedMode] = useState<"all" | "txt2img" | "ref2img" | "edit" | "charsheet">("all");
  const [selectedStatus, setSelectedStatus] = useState<"all" | "installed" | "downloadable">("all");
  const [onlyNsfw, setOnlyNsfw] = useState<boolean>(false);
  const [viewMode, setViewMode] = useState<CatalogViewMode>(() => {
    try {
      return localStorage.getItem(VIEW_MODE_KEY) === "grid" ? "grid" : "list";
    } catch {
      return "list";
    }
  });
  const [selectedIds, setSelectedIds] = useState<string[]>([]);
  const [isBatchDownloading, setIsBatchDownloading] = useState<boolean>(false);
  const [confirmDeleteFilename, setConfirmDeleteFilename] = useState<string | null>(null);
  const [copiedTriggerId, setCopiedTriggerId] = useState<string | null>(null);

  // Hover floating preview state
  const [hoveredPreview, setHoveredPreview] = useState<{
    src: string;
    name: string;
    x: number;
    y: number;
  } | null>(null);
  const previewSyncStartedRef = useRef<boolean>(false);

  // Active download tracking
  const [downloads, setDownloads] = useState<Record<string, LoraDownloadProgress>>({});

  // Add / Edit LoRA Modal State
  const [modalOpen, setModalOpen] = useState<boolean>(false);
  const [editingItem, setEditingItem] = useState<LoraRegistryItem | null>(null);
  const [formFilename, setFormFilename] = useState<string>("");
  const [formName, setFormName] = useState<string>("");
  const [formCategory, setFormCategory] = useState<LoraCategory>("image");
  const [formBaseModel, setFormBaseModel] = useState<string>("FLUX.2 klein 9B");
  const [formGroup, setFormGroup] = useState<string>("custom");
  const [formDescription, setFormDescription] = useState<string>("");
  const [formTriggerWords, setFormTriggerWords] = useState<string>("");
  const [formTags, setFormTags] = useState<string>("");
  const [formWeight, setFormWeight] = useState<number>(0.8);
  const [formAlwaysOn, setFormAlwaysOn] = useState<boolean>(false);
  const [formNsfw, setFormNsfw] = useState<boolean>(false);
  const [formPreviewPath, setFormPreviewPath] = useState<string | null>(null);
  const [modalError, setModalError] = useState<string | null>(null);

  useEffect(() => {
    if (!modalOpen) return;
    const onKeyDown = (e: KeyboardEvent) => {
      if (e.key === "Escape") {
        setModalOpen(false);
      }
    };
    window.addEventListener("keydown", onKeyDown);
    return () => window.removeEventListener("keydown", onKeyDown);
  }, [modalOpen]);

  const handleSetViewMode = (mode: CatalogViewMode) => {
    setViewMode(mode);
    setHoveredPreview(null);
    try {
      localStorage.setItem(VIEW_MODE_KEY, mode);
    } catch {
      // ignore storage errors
    }
  };

  const loadRegistry = useCallback(async () => {
    setIsLoading(true);
    try {
      const res = await getLorasRegistry(workspacePath);
      setLoras(res.loras);
      setUnindexedFiles(res.unindexed_files || []);

      if (
        !previewSyncStartedRef.current &&
        res.loras.some(
          (l) =>
            l.is_installed &&
            !l.preview_image &&
            (Boolean(l.preview_url) ||
              Boolean(l.model_url?.toLowerCase().includes("civitai.")) ||
              Boolean(l.download_url?.toLowerCase().includes("civitai.")))
        )
      ) {
        previewSyncStartedRef.current = true;
        void syncMissingLoraPreviews(workspacePath).then((count) => {
          if (count > 0) {
            onAddLog?.(t("assets.loraCatalog.logPreviewsDownloaded", { count }), "info");
            void getLorasRegistry(workspacePath)
              .then((updated) => {
                setLoras(updated.loras);
                setUnindexedFiles(updated.unindexed_files || []);
              })
              .catch(() => {});
          }
        });
      }
    } catch (e) {
      console.error("Failed to load loras registry:", e);
      onAddLog?.(t("assets.loraCatalog.logLoadError", { error: String(e) }), "error");
    } finally {
      setIsLoading(false);
    }
  }, [workspacePath, onAddLog]);

  useEffect(() => {
    loadRegistry();
  }, [loadRegistry]);

  useEffect(() => {
    let disposed = false;
    let unlisten: (() => void) | undefined;
    const setupListener = async () => {
      if (isTauri()) {
        const { listen } = await import("@tauri-apps/api/event");
        const unsub = await listen<LoraDownloadProgress>("lora-download-progress", (event) => {
          if (disposed) return;
          const payload = event.payload;
          setDownloads((prev) => ({
            ...prev,
            [payload.lora_id]: payload,
          }));
          if (payload.status === "completed") {
            onAddLog?.(t("assets.loraCatalog.logDownloadOk", { filename: payload.filename }), "info");
            loadRegistry();
          } else if (payload.status === "error") {
            onAddLog?.(t("assets.loraCatalog.logDownloadErr", { filename: payload.filename, message: payload.message }), "error");
          }
        });
        if (disposed) {
          unsub();
          return;
        }
        unlisten = unsub;
      }
    };
    setupListener();
    return () => {
      disposed = true;
      unlisten?.();
    };
  }, [loadRegistry, onAddLog]);

  const handleDownload = async (item: LoraRegistryItem) => {
    try {
      onAddLog?.(t("assets.loraCatalog.logDownloadStart", { name: item.name, filename: item.filename }), "download");
      setDownloads((prev) => ({
        ...prev,
        [item.id]: {
          lora_id: item.id,
          filename: item.filename,
          downloaded_bytes: 0,
          total_bytes: item.size_mb * 1024 * 1024,
          speed_mbps: 0,
          progress: 5,
          status: "downloading",
          message: t("assets.loraCatalog.initConnection"),
        },
      }));

      await downloadLora(
        workspacePath,
        item.id,
        item.download_url,
        item.filename,
        item.size_mb
      );
    } catch (e) {
      console.error("Failed to start lora download:", e);
      onAddLog?.(t("assets.loraCatalog.logDownloadFail", { filename: item.filename, error: String(e) }), "error");
      setDownloads((prev) => ({
        ...prev,
        [item.id]: {
          lora_id: item.id,
          filename: item.filename,
          downloaded_bytes: 0,
          total_bytes: 0,
          speed_mbps: 0,
          progress: 0,
          status: "error",
          message: String(e),
        },
      }));
    }
  };

  const handleDeleteConfirmed = async (filename: string) => {
    try {
      await deleteLoraFile(workspacePath, filename);
      onAddLog?.(t("assets.loraCatalog.logDeleteOk", { filename }), "info");
      setConfirmDeleteFilename(null);
      await loadRegistry();
    } catch (e) {
      onAddLog?.(t("assets.loraCatalog.logDeleteErr", { filename, error: String(e) }), "error");
    }
  };

  const toggleSelectId = (id: string) => {
    setSelectedIds((prev) =>
      prev.includes(id) ? prev.filter((x) => x !== id) : [...prev, id]
    );
  };

  const handleBatchDownload = async () => {
    const queue = filteredLoras.filter(
      (item) => selectedIds.includes(item.id) && !item.is_installed && Boolean(item.download_url)
    );
    if (queue.length === 0 || isBatchDownloading) return;
    setIsBatchDownloading(true);
    try {
      for (const item of queue) {
        await handleDownload(item);
      }
      setSelectedIds((prev) => prev.filter((id) => !queue.some((q) => q.id === id)));
    } finally {
      setIsBatchDownloading(false);
    }
  };

  const handleCopyTrigger = (id: string, words: string[]) => {
    const text = words.join(", ");
    if (!text) return;
    navigator.clipboard?.writeText(text).catch(() => {});
    setCopiedTriggerId(id);
    setTimeout(() => setCopiedTriggerId(null), 1800);
  };

  const handleOpenAddModal = (presetFilename?: string) => {
    setEditingItem(null);
    setFormFilename(presetFilename || unindexedFiles[0] || "");
    setFormName(
      presetFilename
        ? presetFilename.replace(/\.safetensors$/i, "").replace(/[_-]+/g, " ")
        : ""
    );
    const presetLow = (presetFilename || "").toLowerCase();
    const isPresetVideo =
      selectedModelFilter === "video" || presetLow.includes("video_loras");
    setFormCategory(isPresetVideo ? "video" : "image");
    setFormBaseModel(
      isPresetVideo
        ? "MiniMax H3"
        : selectedModelFilter === "ideogram46" || presetLow.includes("ideogram")
        ? "Ideogram 4.6 Dev"
        : selectedModelFilter === "moss" || presetLow.includes("moss")
        ? "MOSS Image"
        : selectedModelFilter === "qwen21" || presetLow.includes("qwen")
        ? "Qwen Image 2.1"
        : "FLUX.2 klein 9B"
    );
    setFormGroup("custom");
    setFormDescription("");
    setFormTriggerWords("");
    setFormTags("");
    setFormWeight(0.8);
    setFormAlwaysOn(false);
    setFormNsfw(false);
    setFormPreviewPath(null);
    setModalError(null);
    setModalOpen(true);
  };

  const handleOpenEditModal = (item: LoraRegistryItem) => {
    setEditingItem(item);
    setFormFilename(item.filename);
    setFormName(item.name);
    setFormCategory(item.category);
    setFormBaseModel(
      item.base_model || (item.category === "video" ? "MiniMax H3" : "FLUX.2 klein 9B")
    );
    setFormGroup(item.group || "custom");
    setFormDescription(item.description || "");
    setFormTriggerWords(item.trigger_words ? item.trigger_words.join(", ") : "");
    setFormTags(item.tags ? item.tags.join(", ") : "");
    setFormWeight(item.default_weight || 0.8);
    setFormAlwaysOn(item.always_on || false);
    setFormNsfw(item.nsfw || false);
    setFormPreviewPath(item.preview_image || null);
    setModalError(null);
    setModalOpen(true);
  };

  const handlePickPreviewInModal = async () => {
    setModalError(null);
    if (!formFilename.trim()) {
      setModalError(t("assets.loraCatalog.errSelectFilename"));
      return;
    }
    const picked = await pickLoraPreviewImage();
    if (!picked) return;
    try {
      const savedPath = await setLoraPreview(workspacePath, formFilename.trim(), picked);
      setFormPreviewPath(savedPath);
      onAddLog?.(t("assets.loraCatalog.logPreviewSaved", { filename: formFilename.trim() }), "info");
      await loadRegistry();
    } catch (err) {
      setModalError(t("assets.loraCatalog.errPreviewSave", { error: String(err) }));
    }
  };

  const handleSaveCard = async (e: React.FormEvent) => {
    e.preventDefault();
    setModalError(null);
    if (!formFilename.trim() || !formName.trim()) {
      setModalError(t("assets.loraCatalog.errRequiredFields"));
      return;
    }

    const newItem: LoraRegistryItem = {
      id: editingItem ? editingItem.id : `custom_${Date.now()}`,
      name: formName.trim(),
      category: formCategory,
      group: formGroup.trim() || "custom",
      base_model:
        formCategory === "video"
          ? "MiniMax H3"
          : formBaseModel.toLowerCase().includes("ideogram")
          ? "Ideogram 4.6 Dev"
          : formBaseModel.toLowerCase().includes("moss")
          ? "MOSS Image"
          : formBaseModel.toLowerCase().includes("qwen")
          ? "Qwen Image 2.1"
          : "FLUX.2 klein 9B",
      filename: formFilename.trim(),
      size_mb: editingItem ? editingItem.size_mb : 100.0,
      always_on: formAlwaysOn,
      nsfw: formNsfw,
      default_weight: formWeight,
      recommended_range: editingItem?.recommended_range ?? [0.1, 1.5],
      trigger_words: formTriggerWords
        .split(",")
        .map((s) => s.trim())
        .filter(Boolean),
      tags: formTags
        .split(",")
        .map((s) => s.trim())
        .filter(Boolean),
      modes: editingItem?.modes,
      description: formDescription.trim(),
      manual_usage: editingItem?.manual_usage,
      download_url: editingItem ? editingItem.download_url : "",
      model_url: editingItem ? editingItem.model_url : "",
      preview_url: editingItem?.preview_url,
      is_custom: editingItem ? editingItem.is_custom : true,
      is_installed: editingItem ? editingItem.is_installed : true,
      preview_image: formPreviewPath,
    };

    try {
      await saveLoraCard(workspacePath, newItem);
      onAddLog?.(t("assets.loraCatalog.logCardSaved", { name: newItem.name }), "info");
      setModalOpen(false);
      await loadRegistry();
    } catch (err) {
      setModalError(t("assets.loraCatalog.errSave", { error: String(err) }));
    }
  };

  const modelCounts = useMemo(() => {
    let klein = 0;
    let moss = 0;
    let qwen21 = 0;
    let ideogram46 = 0;
    let video = 0;
    for (const item of loras) {
      const bm = (item.base_model || "").toLowerCase();
      const fn = (item.filename || "").toLowerCase();
      if (item.category === "video") video++;
      else if (bm.includes("ideogram") || fn.includes("ideogram")) ideogram46++;
      else if (bm.includes("moss")) moss++;
      else if (bm.includes("qwen")) qwen21++;
      else klein++;
    }
    return { all: loras.length, klein, moss, qwen21, ideogram46, video };
  }, [loras]);

  const filteredLoras = useMemo(() => {
    return loras.filter((item) => {
      const bm = (item.base_model || "").toLowerCase();
      const fn = (item.filename || "").toLowerCase();
      const isIdeogramItem = item.category === "image" && (bm.includes("ideogram") || fn.includes("ideogram"));
      const isMossItem = item.category === "image" && bm.includes("moss");
      const isQwen21Item = item.category === "image" && bm.includes("qwen");
      if (selectedModelFilter === "klein9b" && (item.category !== "image" || isMossItem || isQwen21Item || isIdeogramItem)) return false;
      if (selectedModelFilter === "moss" && !isMossItem) return false;
      if (selectedModelFilter === "qwen21" && !isQwen21Item) return false;
      if (selectedModelFilter === "ideogram46" && !isIdeogramItem) return false;
      if (selectedModelFilter === "video" && item.category !== "video") return false;
      if (selectedMode !== "all") {
        if (item.category !== "image") return false;
        if (item.modes && item.modes.length > 0 && !item.modes.includes(selectedMode)) return false;
      }
      if (selectedStatus === "installed" && !item.is_installed) return false;
      if (selectedStatus === "downloadable" && item.is_installed) return false;
      if (onlyNsfw && !item.nsfw) return false;
      if (searchQuery.trim() !== "") {
        const q = searchQuery.toLowerCase();
        const inName = item.name.toLowerCase().includes(q);
        const inFilename = item.filename.toLowerCase().includes(q);
        const inDesc = item.description?.toLowerCase().includes(q) || (item.description_en || "").toLowerCase().includes(q);
        const inManual = item.manual_usage?.toLowerCase().includes(q) || (item.manual_usage_en || "").toLowerCase().includes(q);
        const inTags = item.tags?.some((t) => t.toLowerCase().includes(q));
        const inTriggers = item.trigger_words?.some((w) => w.toLowerCase().includes(q));
        if (!inName && !inFilename && !inDesc && !inManual && !inTags && !inTriggers) return false;
      }
      return true;
    });
  }, [loras, selectedModelFilter, selectedMode, selectedStatus, onlyNsfw, searchQuery]);

  const downloadableFiltered = useMemo(
    () => filteredLoras.filter((l) => !l.is_installed && Boolean(l.download_url)),
    [filteredLoras]
  );
  const selectedDownloadCount = useMemo(
    () => downloadableFiltered.filter((l) => selectedIds.includes(l.id)).length,
    [downloadableFiltered, selectedIds]
  );

  const handleThumbEnter = (e: React.MouseEvent<HTMLElement>, src: string, name: string) => {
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

  return (
    <div className="flex-1 min-h-0 bg-brand-black flex flex-col items-center select-none overflow-hidden">
      <div className="w-full max-w-6xl shrink-0 px-6 pt-5 pb-3 space-y-3 bg-brand-black">
        {/* Header */}
        <div className="flex flex-col sm:flex-row sm:items-center justify-between gap-3 border-b border-brand-border pb-4">
          <div className="space-y-0.5">
            <h1 className="text-2xl font-black text-white flex items-center space-x-2">
              <Sliders className="w-6 h-6 text-brand-accent" />
              <span>{t("assets.loraCatalog.title")}</span>
            </h1>
            <p className="text-xs text-brand-muted">
              {t("assets.loraCatalog.subtitle")}
            </p>
          </div>

          <div className="flex items-center space-x-2">
            {/* List / Grid View Switcher */}
            <div className="inline-flex rounded-lg bg-brand-input p-0.5 border border-brand-border">
              <button
                type="button"
                onClick={() => handleSetViewMode("list")}
                className={`p-1.5 rounded-md transition-colors cursor-pointer ${
                  viewMode === "list"
                    ? "bg-brand-accent text-black"
                    : "text-brand-muted hover:text-white"
                }`}
                title={t("assets.loraCatalog.viewListTitle")}
              >
                <List className="w-4 h-4" />
              </button>
              <button
                type="button"
                onClick={() => handleSetViewMode("grid")}
                className={`p-1.5 rounded-md transition-colors cursor-pointer ${
                  viewMode === "grid"
                    ? "bg-brand-accent text-black"
                    : "text-brand-muted hover:text-white"
                }`}
                title={t("assets.loraCatalog.viewGridTitle")}
              >
                <LayoutGrid className="w-4 h-4" />
              </button>
            </div>

            <button
              onClick={loadRegistry}
              disabled={isLoading}
              className="px-3 py-2 bg-brand-input hover:bg-brand-border text-white text-xs font-semibold rounded-lg border border-brand-border transition-colors flex items-center space-x-1.5 cursor-pointer"
            >
              <RefreshCw className={`w-3.5 h-3.5 ${isLoading ? "animate-spin text-brand-accent" : ""}`} />
              <span>{t("assets.loraCatalog.refresh")}</span>
            </button>

            <button
              onClick={() => handleOpenAddModal()}
              className="px-3.5 py-2 bg-brand-accent hover:bg-brand-accent-hover text-black text-xs font-bold rounded-lg transition-colors flex items-center space-x-1.5 shadow-sm cursor-pointer"
            >
              <Plus className="w-4 h-4" />
              <span>{t("assets.loraCatalog.addLora")}</span>
            </button>
          </div>
        </div>

        {/* Compact Unindexed Files Banner (1 line + expandable list) */}
        {unindexedFiles.length > 0 && (
          <div className="bg-amber-500/10 border border-amber-500/35 rounded-xl px-4 py-2.5 space-y-2">
            <div className="flex flex-wrap items-center justify-between gap-2">
              <div className="flex items-center space-x-2 text-xs">
                <AlertCircle className="w-4 h-4 text-amber-400 shrink-0" />
                <span className="font-bold text-amber-200">
                  {t("assets.loraCatalog.unindexedFoundBefore", { count: unindexedFiles.length })}<code className="text-amber-300">loras/</code>
                </span>
                <button
                  type="button"
                  onClick={() => setShowUnindexedNames((v) => !v)}
                  className="text-[11px] text-amber-300/90 hover:text-white inline-flex items-center space-x-0.5 underline cursor-pointer"
                >
                  {showUnindexedNames ? (
                    <ChevronDown className="w-3.5 h-3.5" />
                  ) : (
                    <ChevronRight className="w-3.5 h-3.5" />
                  )}
                  <span>{showUnindexedNames ? t("assets.loraCatalog.hideList") : t("assets.loraCatalog.showNames")}</span>
                </button>
              </div>
              <button
                onClick={() => handleOpenAddModal(unindexedFiles[0])}
                className="px-3 py-1 bg-amber-500 hover:bg-amber-400 text-black font-bold text-xs rounded-lg transition-colors flex items-center space-x-1 shrink-0 cursor-pointer"
              >
                <Plus className="w-3.5 h-3.5" />
                <span>{t("assets.loraCatalog.register")}</span>
              </button>
            </div>
            {showUnindexedNames && (
              <div className="flex flex-wrap gap-1.5 pt-1 border-t border-amber-500/20">
                {unindexedFiles.map((f) => (
                  <button
                    key={f}
                    type="button"
                    onClick={() => handleOpenAddModal(f)}
                    className="text-[10px] font-mono px-2 py-0.5 rounded bg-black/40 text-amber-200 border border-amber-500/30 hover:border-amber-400 cursor-pointer"
                    title={t("assets.loraCatalog.registerFileTitle")}
                  >
                    {f}
                  </button>
                ))}
              </div>
            )}
          </div>
        )}

        {/* Filters & Search Controls */}
        <div className="bg-brand-card p-3.5 rounded-xl border border-brand-border space-y-2.5">
          <div className="flex flex-col md:flex-row items-stretch md:items-center gap-2.5">
            <div className="flex-1 relative">
              <Search className="w-4 h-4 text-brand-muted absolute left-3 top-1/2 -translate-y-1/2" />
              <input
                type="text"
                value={searchQuery}
                onChange={(e) => setSearchQuery(e.target.value)}
                placeholder={t("assets.loraCatalog.searchPlaceholder")}
                className="w-full bg-brand-input border border-brand-border rounded-lg pl-9 pr-3 py-2 text-xs text-white placeholder-brand-muted focus:outline-none focus:border-brand-accent transition-colors"
              />
              {searchQuery && (
                <button
                  onClick={() => setSearchQuery("")}
                  className="absolute right-3 top-1/2 -translate-y-1/2 text-brand-muted hover:text-white"
                >
                  <X className="w-3.5 h-3.5" />
                </button>
              )}
            </div>

            <div className="flex flex-wrap items-center gap-1 bg-brand-input p-1 rounded-lg border border-brand-border text-xs shrink-0">
              {(
                [
                  { id: "all", label: t("assets.loraCatalog.tabAll", { count: modelCounts.all }), activeCls: "bg-brand-accent text-black font-bold" },
                  { id: "qwen21", label: `Qwen 2.1 (${modelCounts.qwen21})`, activeCls: "bg-brand-accent text-black font-bold" },
                  { id: "klein9b", label: `Klein 9B (${modelCounts.klein})`, activeCls: "bg-brand-accent text-black font-bold" },
                  { id: "ideogram46", label: `Ideogram 4.6 (${modelCounts.ideogram46})`, activeCls: "bg-brand-accent text-black font-bold" },
                  { id: "moss", label: `MOSS (${modelCounts.moss})`, activeCls: "bg-brand-accent text-black font-bold" },
                  { id: "video", label: t("assets.loraCatalog.tabVideo", { count: modelCounts.video }), activeCls: "bg-brand-accent text-black font-bold" },
                ] as const
              ).map((cat) => (
                <button
                  key={cat.id}
                  onClick={() => {
                    setSelectedModelFilter(cat.id);
                    if (cat.id === "video") setSelectedMode("all");
                  }}
                  className={`px-2.5 py-1.5 rounded-md font-semibold transition-colors cursor-pointer ${
                    selectedModelFilter === cat.id
                      ? cat.activeCls
                      : "text-brand-muted hover:text-white"
                  }`}
                >
                  {cat.label}
                </button>
              ))}
            </div>
          </div>

          <div className="flex flex-wrap items-center justify-between gap-2 pt-2 border-t border-brand-border/60 text-xs">
            <div className="flex flex-wrap items-center gap-1.5">
              {(
                [
                  { id: "all", label: t("assets.loraCatalog.statusAll") },
                  { id: "installed", label: t("assets.loraCatalog.statusInstalled") },
                  { id: "downloadable", label: t("assets.loraCatalog.statusDownloadable") },
                ] as const
              ).map((st) => (
                <button
                  key={st.id}
                  onClick={() => setSelectedStatus(st.id)}
                  className={`px-2.5 py-1 rounded border text-[11px] font-semibold transition-colors cursor-pointer ${
                    selectedStatus === st.id
                      ? "bg-brand-card border-brand-accent text-brand-accent"
                      : "bg-brand-input border-brand-border text-brand-muted hover:text-white"
                  }`}
                >
                  {st.label}
                </button>
              ))}

              <button
                type="button"
                onClick={() => setOnlyNsfw((v) => !v)}
                className={`px-2.5 py-1 rounded border text-[11px] font-semibold transition-colors inline-flex items-center space-x-1 cursor-pointer ${
                  onlyNsfw
                    ? "bg-rose-500/20 border-rose-500 text-rose-300"
                    : "bg-brand-input border-brand-border text-brand-muted hover:text-white"
                }`}
              >
                <Flame className="w-3 h-3" />
                <span>{t("assets.loraCatalog.onlyNsfw")}</span>
              </button>

              {selectedModelFilter !== "video" && (
                <div className="flex flex-wrap items-center gap-1 pl-1 border-l border-brand-border/60">
                  {(
                    [
                      { id: "all", label: t("assets.loraCatalog.modeAll") },
                      { id: "txt2img", label: t("assets.loraCatalog.modeTxt2Img") },
                      { id: "ref2img", label: t("assets.loraCatalog.modeRef2Img") },
                      { id: "edit", label: t("assets.loraCatalog.modeEdit") },
                      { id: "charsheet", label: t("assets.loraCatalog.modeCharsheet") },
                    ] as const
                  ).map((m) => (
                    <button
                      key={m.id}
                      type="button"
                      onClick={() => setSelectedMode(m.id)}
                      className={`px-2 py-1 rounded border text-[10px] font-semibold transition-colors cursor-pointer ${
                        selectedMode === m.id
                          ? "bg-brand-accent/20 border-brand-accent text-brand-accent"
                          : "bg-brand-input border-brand-border text-brand-muted hover:text-white"
                      }`}
                    >
                      {m.label}
                    </button>
                  ))}
                </div>
              )}
            </div>

            <div className="flex flex-wrap items-center gap-2">
              {downloadableFiltered.length > 0 && (
                <button
                  type="button"
                  onClick={() => {
                    const allSelected = downloadableFiltered.every((l) =>
                      selectedIds.includes(l.id)
                    );
                    setSelectedIds(allSelected ? [] : downloadableFiltered.map((l) => l.id));
                  }}
                  className="px-2.5 py-1 rounded bg-brand-input hover:bg-brand-border text-brand-muted hover:text-white border border-brand-border text-[11px] font-semibold cursor-pointer"
                >
                  {downloadableFiltered.every((l) => selectedIds.includes(l.id))
                    ? t("assets.loraCatalog.deselectAll")
                    : t("assets.loraCatalog.selectAllDownloadable", { count: downloadableFiltered.length })}
                </button>
              )}

              {selectedDownloadCount > 0 && (
                <button
                  type="button"
                  disabled={isBatchDownloading}
                  onClick={handleBatchDownload}
                  className="px-3 py-1 rounded bg-brand-accent hover:bg-brand-accent-hover disabled:opacity-50 text-black font-bold text-[11px] inline-flex items-center space-x-1.5 cursor-pointer"
                >
                  <Download className="w-3 h-3" />
                  <span>
                    {isBatchDownloading
                      ? t("assets.loraCatalog.downloading")
                      : t("assets.loraCatalog.downloadSelected", { count: selectedDownloadCount })}
                  </span>
                </button>
              )}

              <span className="text-[11px] text-brand-muted font-mono">
                {t("assets.loraCatalog.shownCount", { count: filteredLoras.length })}
              </span>
            </div>
          </div>
        </div>
      </div>

      {/* Scrollable Catalog List or Grid */}
      <div className="flex-1 min-h-0 w-full overflow-y-auto px-6 pb-8 flex flex-col items-center">
        <div className="w-full max-w-6xl">
        {/* Catalog List or Grid */}
        {isLoading && loras.length === 0 ? (
          <div className="py-12 text-center text-brand-muted text-sm">
            {t("assets.loraCatalog.scanning")}
          </div>
        ) : filteredLoras.length === 0 ? (
          <div className="py-12 text-center text-brand-muted text-sm bg-brand-card rounded-xl border border-brand-border">
            {t("assets.loraCatalog.nothingFound")}
          </div>
        ) : viewMode === "list" ? (
          /* COMPACT LIST VIEW */
          <div className="bg-brand-card rounded-xl border border-brand-border">
            <div className="hidden lg:grid lg:grid-cols-[44px_minmax(190px,1.2fr)_minmax(200px,1.4fr)_80px_110px_170px] items-center gap-3 px-4 py-2 text-[10px] font-bold uppercase tracking-wider text-brand-muted border-b border-brand-border bg-brand-card sticky top-0 z-10 rounded-t-xl">
              <div>{t("assets.loraCatalog.colPhoto")}</div>
              <div>{t("assets.loraCatalog.colNameFile")}</div>
              <div>{t("assets.loraCatalog.colEffectTriggers")}</div>
              <div>{t("assets.loraCatalog.colWeightMb")}</div>
              <div>{t("assets.loraCatalog.colStatus")}</div>
              <div className="text-right">{t("assets.loraCatalog.colActions")}</div>
            </div>

            <div className="divide-y divide-brand-border/60">
              {filteredLoras.map((item) => {
                const activeDownload = downloads[item.id];
                const isDownloading = activeDownload?.status === "downloading";
                const canSelect = !item.is_installed && Boolean(item.download_url);
                const isSelected = selectedIds.includes(item.id);
                const isConfirmingDelete = confirmDeleteFilename === item.filename;
                const previewSrc = resolvePreviewSrc(item.preview_image || item.preview_url);
                const isVid = isVideoPreview(previewSrc);
                const hideBoilerplate = isBoilerplateDescription(item);

                return (
                  <div
                    key={item.id}
                    className={`px-4 py-2.5 flex flex-col lg:grid lg:grid-cols-[44px_minmax(190px,1.2fr)_minmax(200px,1.4fr)_80px_110px_170px] lg:items-center gap-3 transition-colors ${
                      isSelected ? "bg-brand-accent/5" : "hover:bg-brand-input/25"
                    }`}
                  >
                    {/* 1. Thumbnail (with hover zoom) */}
                    <div className="flex items-center gap-2">
                      {previewSrc ? (
                        <div
                          className="w-10 h-10 rounded-lg overflow-hidden border border-brand-border bg-black shrink-0 cursor-zoom-in"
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
                              loading="lazy"
                            />
                          )}
                        </div>
                      ) : (
                        <button
                          type="button"
                          onClick={() => handleOpenEditModal(item)}
                          title={t("assets.loraCatalog.addPreviewTitle")}
                          className="w-10 h-10 rounded-lg border border-brand-border/70 bg-brand-input/50 flex items-center justify-center text-brand-muted/60 hover:text-brand-accent hover:border-brand-accent/50 transition-colors shrink-0 cursor-pointer"
                        >
                          <ImageIcon className="w-4 h-4" />
                        </button>
                      )}
                    </div>

                    {/* 2. Name, badges, filename */}
                    <div className="min-w-0">
                      <div className="flex items-center gap-1.5 min-w-0">
                        {canSelect && (
                          <input
                            type="checkbox"
                            checked={isSelected}
                            disabled={isDownloading}
                            onChange={() => toggleSelectId(item.id)}
                            title={t("assets.loraCatalog.selectBulkTitle")}
                            className="w-3.5 h-3.5 rounded border-brand-border bg-brand-input accent-brand-accent shrink-0 cursor-pointer"
                          />
                        )}
                        <h3 className="text-xs font-bold text-white truncate" title={formatLoraDisplayName(item.name, isRu)}>
                          {formatLoraDisplayName(item.name, isRu)}
                        </h3>
                        {item.nsfw && (
                          <span className="text-[9px] font-bold px-1 py-0.5 rounded bg-rose-500/20 text-rose-400 border border-rose-500/30 shrink-0">
                            18+
                          </span>
                        )}
                        <span className="text-[9px] font-bold px-1.5 py-0.5 rounded shrink-0 bg-brand-accent/15 text-brand-accent border border-brand-accent/30">
                          {item.category === "video"
                            ? "MiniMax H3"
                            : (item.base_model || "").toLowerCase().includes("ideogram")
                            ? "Ideogram 4.6"
                            : (item.base_model || "").toLowerCase().includes("moss")
                            ? "MOSS"
                            : (item.base_model || "").toLowerCase().includes("qwen")
                            ? "Qwen 2.1"
                            : "Klein 9B"}
                        </span>
                      </div>
                      <div
                        className="text-[10px] text-brand-muted font-mono truncate mt-0.5"
                        title={item.filename}
                      >
                        {item.filename}
                      </div>
                    </div>

                    {/* 3. Concise description + manual usage + clickable trigger chip + tags */}
                    <div className="min-w-0 space-y-1">
                      {!hideBoilerplate && (
                        <p className="text-[11px] text-gray-300 line-clamp-1" title={formatLoraDescription(item.description, item.description_en, isRu)}>
                          {formatLoraDescription(item.description, item.description_en, isRu)}
                        </p>
                      )}
                      {item.manual_usage && (
                        <p className="text-[10px] text-brand-muted line-clamp-1" title={isRu ? item.manual_usage : (item.manual_usage_en || item.manual_usage)}>
                          <span className="text-brand-accent font-semibold">{t("assets.loraCatalog.manualPrefix")}</span>
                          {isRu ? item.manual_usage : (item.manual_usage_en || item.manual_usage)}
                        </p>
                      )}
                      <div className="flex flex-wrap items-center gap-1">
                        {item.modes && item.modes.length > 0 && item.category === "image" && item.modes.map((m) => (
                          <span
                            key={m}
                            className="text-[9px] font-semibold px-1 py-0.5 rounded bg-black/50 text-brand-muted border border-brand-border/70"
                          >
                            {IMAGE_MODE_BADGE_KEYS[m] ? t(IMAGE_MODE_BADGE_KEYS[m] as any) : m}
                          </span>
                        ))}
                        {item.trigger_words && item.trigger_words.length > 0 && (
                          <button
                            type="button"
                            onClick={() => handleCopyTrigger(item.id, item.trigger_words)}
                            title={t("assets.loraCatalog.triggerCopyTitle", { triggers: item.trigger_words.join(", ") })}
                            className="inline-flex items-center gap-1 text-[10px] text-brand-accent font-mono bg-brand-input hover:bg-brand-border px-1.5 py-0.5 rounded border border-brand-border max-w-[230px] cursor-pointer"
                          >
                            {copiedTriggerId === item.id ? (
                              <Check className="w-2.5 h-2.5 text-emerald-400 shrink-0" />
                            ) : (
                              <Copy className="w-2.5 h-2.5 shrink-0" />
                            )}
                            <span className="truncate">{item.trigger_words.join(", ")}</span>
                          </button>
                        )}
                        {filterLoraTagsForLocale(item.tags, isRu).slice(0, 3).map((t, idx) => (
                          <span
                            key={idx}
                            className="text-[9px] px-1.5 py-0.5 rounded bg-black/40 text-brand-muted border border-brand-border/40"
                          >
                            #{t}
                          </span>
                        ))}
                      </div>
                    </div>

                    {/* 4. Weight & Size */}
                    <div className="text-[11px] font-mono text-brand-muted leading-tight">
                      <div className="text-white font-semibold">{item.default_weight}</div>
                      <div className="text-[10px]">{t("assets.loraCatalog.mbUnit", { mb: Math.round(item.size_mb) })}</div>
                    </div>

                    {/* 5. Status */}
                    <div className="min-w-0">
                      {isDownloading ? (
                        <div className="space-y-1">
                          <div className="flex items-center justify-between text-[10px]">
                            <Loader2 className="w-3 h-3 animate-spin text-brand-accent" />
                            <span className="font-mono text-white">
                              {activeDownload.progress.toFixed(0)}%
                            </span>
                          </div>
                          <div className="w-full bg-brand-input h-1 rounded-full overflow-hidden">
                            <div
                              className="bg-brand-accent h-full"
                              style={{ width: `${activeDownload.progress}%` }}
                            />
                          </div>
                        </div>
                      ) : activeDownload?.status === "error" ? (
                        <span className="text-[11px] text-rose-400 font-semibold" title={activeDownload.message}>
                          {t("assets.loraCatalog.statusError")}
                        </span>
                      ) : item.is_installed ? (
                        <span className="inline-flex items-center space-x-1 text-[11px] text-emerald-400 font-bold">
                          <CheckCircle className="w-3.5 h-3.5 shrink-0" />
                          <span>{t("assets.loraCatalog.statusReady")}</span>
                        </span>
                      ) : (
                        <span className="text-[11px] text-brand-muted">{t("assets.loraCatalog.statusNotDownloaded")}</span>
                      )}
                    </div>

                    {/* 6. Actions */}
                    <div className="flex items-center justify-end gap-1.5">
                      {isConfirmingDelete ? (
                        <>
                          <button
                            type="button"
                            onClick={() => handleDeleteConfirmed(item.filename)}
                            className="px-2 py-1 text-[11px] font-bold bg-rose-600 hover:bg-rose-500 text-white rounded cursor-pointer"
                          >
                            {t("assets.loraCatalog.deleteBtn")}
                          </button>
                          <button
                            type="button"
                            onClick={() => setConfirmDeleteFilename(null)}
                            className="px-2 py-1 text-[11px] bg-brand-input text-brand-muted hover:text-white rounded border border-brand-border cursor-pointer"
                          >
                            {t("assets.loraCatalog.cancelBtn")}
                          </button>
                        </>
                      ) : (
                        <>
                          {!item.is_installed && !isDownloading && item.download_url && (
                            <button
                              type="button"
                              onClick={() => handleDownload(item)}
                              className="px-2.5 py-1 bg-brand-accent hover:bg-brand-accent-hover text-black font-bold text-[11px] rounded-md inline-flex items-center space-x-1 cursor-pointer"
                            >
                              <Download className="w-3 h-3" />
                              <span>{t("assets.loraCatalog.downloadBtn")}</span>
                            </button>
                          )}
                          <button
                            type="button"
                            onClick={() => handleOpenEditModal(item)}
                            className="px-2.5 py-1 text-[11px] text-brand-muted hover:text-white rounded-md bg-brand-input hover:bg-brand-border border border-brand-border cursor-pointer"
                          >
                            {t("assets.loraCatalog.editBtn")}
                          </button>
                          {item.is_installed && (
                            <button
                              type="button"
                              onClick={() => setConfirmDeleteFilename(item.filename)}
                              className="p-1.5 text-brand-muted hover:text-rose-400 rounded-md bg-brand-input hover:bg-brand-border border border-brand-border cursor-pointer"
                              title={t("assets.loraCatalog.deleteDiskTitle")}
                            >
                              <Trash2 className="w-3.5 h-3.5" />
                            </button>
                          )}
                        </>
                      )}
                    </div>
                  </div>
                );
              })}
            </div>
          </div>
        ) : (
          /* GRID / TILE VIEW */
          <div className="grid grid-cols-1 sm:grid-cols-2 lg:grid-cols-3 gap-3.5">
            {filteredLoras.map((item) => {
              const activeDownload = downloads[item.id];
              const isDownloading = activeDownload?.status === "downloading";
              const canSelect = !item.is_installed && Boolean(item.download_url);
              const isSelected = selectedIds.includes(item.id);
              const isConfirmingDelete = confirmDeleteFilename === item.filename;
              const previewSrc = resolvePreviewSrc(item.preview_image || item.preview_url);
              const isVid = isVideoPreview(previewSrc);
              const hideBoilerplate = isBoilerplateDescription(item);

              return (
                <div
                  key={item.id}
                  className={`bg-brand-card rounded-xl border overflow-hidden flex flex-col transition-all ${
                    isSelected
                      ? "border-brand-accent bg-brand-accent/5"
                      : "border-brand-border hover:border-brand-accent/60"
                  }`}
                >
                  {/* Card Preview Header */}
                  <div
                    className="relative h-36 bg-black/60 border-b border-brand-border/60 flex items-center justify-center overflow-hidden group"
                    onMouseEnter={(e) => previewSrc && handleThumbEnter(e, previewSrc, formatLoraDisplayName(item.name, isRu))}
                    onMouseLeave={() => setHoveredPreview(null)}
                  >
                    {previewSrc ? (
                      isVid ? (
                        <video
                          src={previewSrc}
                          autoPlay
                          loop
                          muted
                          playsInline
                          className="w-full h-full object-cover group-hover:scale-105 transition-transform duration-300 cursor-zoom-in"
                        />
                      ) : (
                        <img
                          src={previewSrc}
                          alt={formatLoraDisplayName(item.name, isRu)}
                          className="w-full h-full object-cover group-hover:scale-105 transition-transform duration-300 cursor-zoom-in"
                          loading="lazy"
                        />
                      )
                    ) : (
                      <button
                        type="button"
                        onClick={() => handleOpenEditModal(item)}
                        className="flex flex-col items-center space-y-1.5 text-brand-muted/60 hover:text-brand-accent transition-colors cursor-pointer"
                      >
                        <ImageIcon className="w-7 h-7" />
                        <span className="text-[10px] font-medium">{t("assets.loraCatalog.addPreviewShort")}</span>
                      </button>
                    )}

                    {/* Top badges */}
                    <div className="absolute top-2 left-2 flex items-center gap-1.5">
                      {canSelect && (
                        <input
                          type="checkbox"
                          checked={isSelected}
                          disabled={isDownloading}
                          onChange={() => toggleSelectId(item.id)}
                          className="w-4 h-4 rounded border-brand-border bg-black/70 accent-brand-accent cursor-pointer"
                        />
                      )}
                      <span className="text-[9px] font-extrabold uppercase px-1.5 py-0.5 rounded backdrop-blur-sm bg-brand-accent/90 text-black">
                        {item.category === "video"
                          ? "MiniMax H3"
                          : (item.base_model || "").toLowerCase().includes("ideogram")
                          ? "Ideogram 4.6"
                          : (item.base_model || "").toLowerCase().includes("moss")
                          ? "MOSS"
                          : (item.base_model || "").toLowerCase().includes("qwen")
                          ? "Qwen 2.1"
                          : "Klein 9B"}
                      </span>
                      {item.nsfw && (
                        <span className="text-[9px] font-bold px-1.5 py-0.5 rounded bg-rose-600/85 text-white">
                          18+
                        </span>
                      )}
                    </div>

                    <div className="absolute top-2 right-2">
                      {item.is_installed ? (
                        <span className="text-[10px] font-bold px-2 py-0.5 rounded bg-emerald-500/85 text-black inline-flex items-center space-x-1">
                          <CheckCircle className="w-3 h-3" />
                          <span>{t("assets.loraCatalog.statusReady")}</span>
                        </span>
                      ) : (
                        <span className="text-[10px] font-semibold px-2 py-0.5 rounded bg-black/75 text-brand-muted border border-brand-border">
                          {t("assets.loraCatalog.mbUnit", { mb: Math.round(item.size_mb) })}
                        </span>
                      )}
                    </div>
                  </div>

                  {/* Card Body */}
                  <div className="p-3.5 flex-1 flex flex-col justify-between space-y-2.5">
                    <div className="space-y-1.5">
                      <div>
                        <h3 className="text-xs font-bold text-white truncate" title={formatLoraDisplayName(item.name, isRu)}>
                          {formatLoraDisplayName(item.name, isRu)}
                        </h3>
                        <div className="text-[10px] text-brand-muted font-mono truncate" title={item.filename}>
                          {item.filename}
                        </div>
                      </div>

                      {!hideBoilerplate && (
                        <p className="text-[11px] text-gray-300 line-clamp-2 leading-snug">
                          {formatLoraDescription(item.description, item.description_en, isRu)}
                        </p>
                      )}

                      {item.modes && item.modes.length > 0 && item.category === "image" && (
                        <div className="flex flex-wrap gap-1">
                          {item.modes.map((m) => (
                            <span
                              key={m}
                              className="text-[9px] font-semibold px-1.5 py-0.5 rounded bg-black/50 text-brand-muted border border-brand-border/70"
                            >
                              {IMAGE_MODE_BADGE_KEYS[m] ? t(IMAGE_MODE_BADGE_KEYS[m] as any) : m}
                            </span>
                          ))}
                        </div>
                      )}

                      {item.manual_usage && (
                        <div className="p-2 rounded-lg bg-black/40 border border-brand-border/60 text-[10px] text-gray-300 leading-relaxed">
                          <span className="font-bold text-brand-accent">{t("assets.loraCatalog.manualModePrefix")}</span>
                          {isRu ? item.manual_usage : (item.manual_usage_en || item.manual_usage)}
                        </div>
                      )}

                      {item.trigger_words && item.trigger_words.length > 0 && (
                        <button
                          type="button"
                          onClick={() => handleCopyTrigger(item.id, item.trigger_words)}
                          className="w-full text-left inline-flex items-center gap-1.5 text-[10px] text-brand-accent font-mono bg-brand-input hover:bg-brand-border px-2 py-1 rounded border border-brand-border cursor-pointer"
                          title={t("assets.loraCatalog.copyTriggerTitle")}
                        >
                          {copiedTriggerId === item.id ? (
                            <Check className="w-3 h-3 text-emerald-400 shrink-0" />
                          ) : (
                            <Sparkles className="w-3 h-3 shrink-0" />
                          )}
                          <span className="truncate">{item.trigger_words.join(", ")}</span>
                        </button>
                      )}
                    </div>

                    <div className="pt-2 border-t border-brand-border/60 flex items-center justify-between gap-2">
                      <span className="text-[11px] font-mono text-brand-muted">
                        {t("assets.loraCatalog.weightLabel")} <strong className="text-white">{item.default_weight}</strong>
                      </span>

                      <div className="flex items-center gap-1.5">
                        {isConfirmingDelete ? (
                          <>
                            <button
                              type="button"
                              onClick={() => handleDeleteConfirmed(item.filename)}
                              className="px-2 py-1 text-[11px] font-bold bg-rose-600 text-white rounded cursor-pointer"
                            >
                              {t("assets.loraCatalog.deleteBtn")}
                            </button>
                            <button
                              type="button"
                              onClick={() => setConfirmDeleteFilename(null)}
                              className="px-2 py-1 text-[11px] bg-brand-input text-brand-muted rounded cursor-pointer"
                            >
                              {t("assets.loraCatalog.noShort")}
                            </button>
                          </>
                        ) : (
                          <>
                            {!item.is_installed && !isDownloading && item.download_url && (
                              <button
                                type="button"
                                onClick={() => handleDownload(item)}
                                className="px-2.5 py-1 bg-brand-accent hover:bg-brand-accent-hover text-black font-bold text-[11px] rounded-md inline-flex items-center space-x-1 cursor-pointer"
                              >
                                <Download className="w-3 h-3" />
                                <span>{t("assets.loraCatalog.downloadBtn")}</span>
                              </button>
                            )}
                            {isDownloading && (
                              <span className="text-[11px] font-mono text-brand-accent font-bold">
                                {activeDownload.progress.toFixed(0)}%
                              </span>
                            )}
                            <button
                              type="button"
                              onClick={() => handleOpenEditModal(item)}
                              className="px-2.5 py-1 text-[11px] text-brand-muted hover:text-white rounded-md bg-brand-input hover:bg-brand-border border border-brand-border cursor-pointer"
                            >
                              {t("assets.loraCatalog.editBtn")}
                            </button>
                            {item.is_installed && (
                              <button
                                type="button"
                                onClick={() => setConfirmDeleteFilename(item.filename)}
                                className="p-1.5 text-brand-muted hover:text-rose-400 rounded-md bg-brand-input border border-brand-border cursor-pointer"
                                title={t("assets.loraCatalog.deleteFileTitle")}
                              >
                                <Trash2 className="w-3.5 h-3.5" />
                              </button>
                            )}
                          </>
                        )}
                      </div>
                    </div>
                  </div>
                </div>
              );
            })}
          </div>
        )}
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
              style={{ maxHeight: Math.min(540, Math.max(260, window.innerHeight - 100)) }}
              className="w-full object-contain bg-black"
            />
          ) : (
            <img
              src={hoveredPreview.src}
              alt={hoveredPreview.name}
              style={{ maxHeight: Math.min(540, Math.max(260, window.innerHeight - 100)) }}
              className="w-full object-contain bg-black"
            />
          )}
          <div className="px-2.5 py-1.5 bg-brand-card border-t border-brand-border text-[11px] font-semibold text-white truncate">
            {hoveredPreview.name}
          </div>
        </div>
      )}

      {/* Add / Edit LoRA Modal Form */}
      {modalOpen && (
        <div
          role="dialog"
          aria-modal="true"
          aria-label={editingItem ? t("assets.loraCatalog.modalEditTitle") : t("assets.loraCatalog.modalNewTitle")}
          onClick={() => setModalOpen(false)}
          className="fixed inset-0 z-[60] bg-black/80 backdrop-blur-sm flex items-center justify-center p-4"
        >
          <div
            onClick={(e) => e.stopPropagation()}
            className="bg-brand-card border border-brand-border rounded-2xl w-full max-w-lg overflow-hidden shadow-2xl flex flex-col max-h-[90vh]"
          >
            <div className="p-4 border-b border-brand-border flex items-center justify-between bg-brand-black/40">
              <h3 className="text-sm font-bold text-white flex items-center space-x-2">
                <Plus className="w-4 h-4 text-brand-accent" />
                <span>{editingItem ? t("assets.loraCatalog.modalEditTitle") : t("assets.loraCatalog.modalNewTitle")}</span>
              </h3>
              <button
                type="button"
                onClick={() => setModalOpen(false)}
                aria-label={t("assets.loraCatalog.close")}
                title={t("assets.loraCatalog.close")}
                className="text-brand-muted hover:text-white"
              >
                <X className="w-4 h-4" />
              </button>
            </div>

            <form onSubmit={handleSaveCard} className="p-5 overflow-y-auto space-y-4 text-xs">
              {modalError && (
                <div className="px-3 py-2 rounded-lg bg-rose-500/15 border border-rose-500/40 text-xs text-rose-300">
                  {modalError}
                </div>
              )}
              {/* Quick Guide: Where to download & how to connect custom LoRAs */}
              <details
                open={!editingItem}
                className="rounded-xl bg-brand-accent/5 border border-brand-accent/30 overflow-hidden"
              >
                <summary className="px-3.5 py-2.5 cursor-pointer select-none flex items-center justify-between text-[11px] font-bold text-brand-accent hover:bg-brand-accent/10 transition-colors">
                  <span className="flex items-center space-x-2">
                    <Sparkles className="w-3.5 h-3.5 shrink-0" />
                    <span>{t("assets.loraCatalog.guideTitle")}</span>
                  </span>
                  <ChevronDown className="w-3.5 h-3.5 shrink-0 opacity-80" />
                </summary>
                <div className="px-3.5 pb-3 pt-1 text-[11px] text-brand-muted leading-relaxed space-y-2 border-t border-brand-accent/15">
                  <div>
                    <span className="text-white font-semibold">{t("assets.loraCatalog.guide1Label")}</span>{" "}
                    {t("assets.loraCatalog.guide1Text1")}<code className="text-white">.safetensors</code>{t("assets.loraCatalog.guide1Text2")}
                    <span className="text-brand-accent font-medium">civitai.com</span>,{" "}
                    <span className="text-brand-accent font-medium">civitai.red</span> (18+){t("assets.loraCatalog.guide1Or")}
                    <span className="text-brand-accent font-medium">huggingface.co</span>.
                    <ul className="list-disc pl-4 mt-1 space-y-0.5">
                      <li>
                        {t("assets.loraCatalog.guide1ForImages")}<span className="text-white">{t("assets.loraCatalog.guide1Images")}</span>{t("assets.loraCatalog.guide1BaseModel")}
                        <code className="text-brand-accent">FLUX.2 Klein 9B</code>,{" "}
                        <code className="text-brand-accent">Ideogram 4.6</code>,{" "}
                        <code className="text-brand-accent">MOSS Image</code>{t("assets.loraCatalog.guide1Or")}
                        <code className="text-brand-accent">Qwen Image 2.1</code>.
                      </li>
                      <li>
                        {t("assets.loraCatalog.guide1ForVideo")}<span className="text-white">{t("assets.loraCatalog.guide1Video")}</span>{t("assets.loraCatalog.guide1BaseModel")}
                        <code className="text-brand-accent">MiniMax H3</code>.
                      </li>
                      <li className="text-amber-300/90">
                        {t("assets.loraCatalog.guide1Incompat")}
                      </li>
                    </ul>
                  </div>
                  <div>
                    <span className="text-white font-semibold">{t("assets.loraCatalog.guide2Label")}</span>{" "}
                    {t("assets.loraCatalog.guide2Text1")}<code className="text-white">.safetensors</code>{t("assets.loraCatalog.guide2Text2")}
                    <code className="text-white">{workspacePath}</code>:{" "}
                    <code className="text-brand-accent">loras\flux2_loras\</code> (FLUX.2 Klein 9B),{" "}
                    <code className="text-brand-accent">loras\ideogram46_loras\</code> (Ideogram 4.6),{" "}
                    <code className="text-brand-accent">loras\moss_loras\</code> (MOSS Image),{" "}
                    <code className="text-brand-accent">loras\qwen21_loras\</code>{t("assets.loraCatalog.guide2Text3")}
                    <code className="text-brand-accent">loras\video_loras\</code>{t("assets.loraCatalog.guide2Text4")}
                    <span className="text-white font-medium">{t("assets.loraCatalog.guide2Refresh")}</span>{t("assets.loraCatalog.guide2Text5")}
                  </div>
                  <div>
                    <span className="text-white font-semibold">{t("assets.loraCatalog.guide3Label")}</span>{" "}
                    {t("assets.loraCatalog.guide3Text1")}<span className="text-white">{t("assets.loraCatalog.guide3Effect")}</span>,{" "}
                    <span className="text-white">{t("assets.loraCatalog.guide3Triggers")}</span>{t("assets.loraCatalog.guide3TriggersHint")}
                    <span className="text-white">{t("assets.loraCatalog.guide3Tags")}</span>{t("assets.loraCatalog.guide3Text2")}
                    <span className="text-brand-accent font-medium">{t("assets.loraCatalog.guide3Auto")}</span>{t("assets.loraCatalog.guide3Text3")}
                    <span className="text-rose-400 font-medium">{t("assets.loraCatalog.guide3Nsfw")}</span>
                    {t("assets.loraCatalog.guide3Text4")}
                  </div>
                </div>
              </details>

              {/* Preview Image Picker */}
              <div className="flex items-center gap-3 p-3 rounded-xl bg-brand-black/40 border border-brand-border/70">
                <div className="w-16 h-16 rounded-lg overflow-hidden border border-brand-border bg-brand-input flex items-center justify-center shrink-0">
                  {resolvePreviewSrc(formPreviewPath) ? (
                    <img
                      src={resolvePreviewSrc(formPreviewPath)!}
                      alt={t("assets.loraCatalog.previewAlt")}
                      className="w-full h-full object-cover"
                    />
                  ) : (
                    <ImageIcon className="w-6 h-6 text-brand-muted" />
                  )}
                </div>
                <div className="flex-1 min-w-0 space-y-1.5">
                  <div className="text-[11px] font-bold text-white">{t("assets.loraCatalog.previewLabel")}</div>
                  <p className="text-[10px] text-brand-muted leading-snug">
                    {t("assets.loraCatalog.previewHint1")}<code className="text-brand-accent">loras/</code>{t("assets.loraCatalog.previewHint2")}<code className="text-white">.preview.png/jpg</code>.
                  </p>
                  <button
                    type="button"
                    onClick={handlePickPreviewInModal}
                    className="px-3 py-1 bg-brand-input hover:bg-brand-border text-white font-semibold text-[11px] rounded-md border border-brand-border inline-flex items-center space-x-1.5 cursor-pointer"
                  >
                    <Upload className="w-3 h-3 text-brand-accent" />
                    <span>{formPreviewPath ? t("assets.loraCatalog.replacePreview") : t("assets.loraCatalog.chooseImage")}</span>
                  </button>
                </div>
              </div>

              {/* Filename Selection */}
              <div className="space-y-1">
                <label className="text-[11px] font-bold text-white uppercase tracking-wider">
                  {t("assets.loraCatalog.fieldFilename")}
                </label>
                {unindexedFiles.length > 0 && !editingItem ? (
                  <div className="space-y-1.5">
                    <select
                      value={formFilename}
                      onChange={(e) => {
                        const val = e.target.value;
                        setFormFilename(val);
                        if (!formName) {
                          setFormName(val.replace(/\.safetensors$/i, "").replace(/[_-]+/g, " "));
                        }
                      }}
                      className="w-full bg-brand-input border border-brand-border rounded-lg p-2.5 text-xs text-white focus:outline-none focus:border-brand-accent"
                    >
                      <option value="">{t("assets.loraCatalog.selectFoundPlaceholder")}</option>
                      {unindexedFiles.map((f) => (
                        <option key={f} value={f}>
                          {f}
                        </option>
                      ))}
                    </select>
                    <input
                      type="text"
                      value={formFilename}
                      onChange={(e) => setFormFilename(e.target.value)}
                      placeholder={t("assets.loraCatalog.manualFilenamePlaceholder")}
                      className="w-full bg-brand-input border border-brand-border rounded-lg p-2 text-xs text-white focus:outline-none focus:border-brand-accent font-mono"
                    />
                  </div>
                ) : (
                  <input
                    type="text"
                    value={formFilename}
                    onChange={(e) => setFormFilename(e.target.value)}
                    placeholder="my_lora_model.safetensors"
                    className="w-full bg-brand-input border border-brand-border rounded-lg p-2.5 text-xs text-white focus:outline-none focus:border-brand-accent font-mono"
                    required
                  />
                )}
              </div>

              {/* LoRA Title */}
              <div className="space-y-1">
                <label className="text-[11px] font-bold text-white uppercase tracking-wider">
                  {t("assets.loraCatalog.fieldName")}
                </label>
                <input
                  type="text"
                  value={formName}
                  onChange={(e) => setFormName(e.target.value)}
                  placeholder={t("assets.loraCatalog.namePlaceholder")}
                  className="w-full bg-brand-input border border-brand-border rounded-lg p-2.5 text-xs text-white focus:outline-none focus:border-brand-accent"
                  required
                />
              </div>

              {/* Category & Group */}
              <div className="grid grid-cols-2 gap-3">
                <div className="space-y-1">
                  <label className="text-[11px] font-bold text-white">{t("assets.loraCatalog.fieldCategory")}</label>
                  <select
                    value={
                      formCategory === "video"
                        ? "video"
                        : formBaseModel.toLowerCase().includes("ideogram")
                        ? "ideogram46"
                        : formBaseModel.toLowerCase().includes("moss")
                        ? "moss"
                        : formBaseModel.toLowerCase().includes("qwen")
                        ? "qwen21"
                        : "klein9b"
                    }
                    onChange={(e) => {
                      const v = e.target.value;
                      if (v === "video") {
                        setFormCategory("video");
                        setFormBaseModel("MiniMax H3");
                      } else if (v === "ideogram46") {
                        setFormCategory("image");
                        setFormBaseModel("Ideogram 4.6 Dev");
                      } else if (v === "moss") {
                        setFormCategory("image");
                        setFormBaseModel("MOSS Image");
                      } else if (v === "qwen21") {
                        setFormCategory("image");
                        setFormBaseModel("Qwen Image 2.1");
                      } else {
                        setFormCategory("image");
                        setFormBaseModel("FLUX.2 klein 9B");
                      }
                    }}
                    className="w-full bg-brand-input border border-brand-border rounded-lg p-2.5 text-xs text-white focus:outline-none focus:border-brand-accent"
                  >
                    <option value="klein9b">{t("assets.loraCatalog.optKlein")}</option>
                    <option value="ideogram46">{t("assets.loraCatalog.optIdeogram")}</option>
                    <option value="moss">{t("assets.loraCatalog.optMoss")}</option>
                    <option value="qwen21">{t("assets.loraCatalog.optQwen")}</option>
                    <option value="video">{t("assets.loraCatalog.optVideo")}</option>
                  </select>
                </div>

                <div className="space-y-1">
                  <label className="text-[11px] font-bold text-white">{t("assets.loraCatalog.fieldGroup")}</label>
                  <select
                    value={formGroup}
                    onChange={(e) => setFormGroup(e.target.value)}
                    className="w-full bg-brand-input border border-brand-border rounded-lg p-2.5 text-xs text-white focus:outline-none focus:border-brand-accent"
                  >
                    <option value="custom">{t("assets.loraCatalog.grpCustom")}</option>
                    <option value="style">{t("assets.loraCatalog.grpStyle")}</option>
                    <option value="photography">{t("assets.loraCatalog.grpPhotography")}</option>
                    <option value="slider">{t("assets.loraCatalog.grpSlider")}</option>
                    <option value="nsfw">18+ (nsfw)</option>
                    <option value="enhancer">{t("assets.loraCatalog.grpEnhancer")}</option>
                  </select>
                </div>
              </div>

              {/* Auto-LoRA Hint */}
              <div className="flex items-start gap-2 px-3 py-2 rounded-lg bg-brand-accent/10 border border-brand-accent/30 text-[11px] text-amber-100 leading-snug">
                <Sparkles className="w-3.5 h-3.5 text-brand-accent shrink-0 mt-0.5" />
                <span>
                  {t("assets.loraCatalog.aiHint")}
                </span>
              </div>

              {/* Description */}
              <div className="space-y-1">
                <label className="text-[11px] font-bold text-white">{t("assets.loraCatalog.fieldEffectDesc")}</label>
                <textarea
                  value={formDescription}
                  onChange={(e) => setFormDescription(e.target.value)}
                  placeholder={t("assets.loraCatalog.effectPlaceholder")}
                  rows={2}
                  className="w-full bg-brand-input border border-brand-border rounded-lg p-2 text-xs text-white focus:outline-none focus:border-brand-accent resize-none"
                />
              </div>

              {/* Trigger Words */}
              <div className="space-y-1">
                <label className="text-[11px] font-bold text-white">
                  {t("assets.loraCatalog.fieldTriggers")}
                </label>
                <input
                  type="text"
                  value={formTriggerWords}
                  onChange={(e) => setFormTriggerWords(e.target.value)}
                  placeholder="neon_lights, cyberpunk_street, wet_look"
                  className="w-full bg-brand-input border border-brand-border rounded-lg p-2 text-xs text-white focus:outline-none focus:border-brand-accent font-mono"
                />
              </div>

              {/* Tags */}
              <div className="space-y-1">
                <label className="text-[11px] font-bold text-white">{t("assets.loraCatalog.fieldTags")}</label>
                <input
                  type="text"
                  value={formTags}
                  onChange={(e) => setFormTags(e.target.value)}
                  placeholder={t("assets.loraCatalog.tagsPlaceholder")}
                  className="w-full bg-brand-input border border-brand-border rounded-lg p-2 text-xs text-white focus:outline-none focus:border-brand-accent"
                />
              </div>

              {/* Weight Slider */}
              <div className="space-y-1 pt-1">
                <div className="flex items-center justify-between text-xs">
                  <span className="font-bold text-white">{t("assets.loraCatalog.fieldDefaultWeight")}</span>
                  <span className="font-mono text-brand-accent font-bold">{formWeight.toFixed(2)}</span>
                </div>
                <input
                  type="range"
                  min="0.1"
                  max="2.0"
                  step="0.05"
                  value={formWeight}
                  onChange={(e) => setFormWeight(parseFloat(e.target.value))}
                  className="w-full accent-brand-accent cursor-pointer"
                />
              </div>

              {/* Toggles */}
              <div className="flex items-center justify-end pt-2 border-t border-brand-border">
                <label className="flex items-center space-x-2 cursor-pointer">
                  <input
                    type="checkbox"
                    checked={formNsfw}
                    onChange={(e) => setFormNsfw(e.target.checked)}
                    className="w-4 h-4 rounded border-brand-border bg-brand-input text-rose-500 focus:ring-0 cursor-pointer accent-rose-500"
                  />
                  <span className="text-xs text-rose-400 font-semibold">{t("assets.loraCatalog.fieldNsfw")}</span>
                </label>
              </div>

              {/* Submit Buttons */}
              <div className="pt-3 flex items-center justify-end space-x-2 border-t border-brand-border">
                <button
                  type="button"
                  onClick={() => setModalOpen(false)}
                  className="px-4 py-2 bg-brand-input hover:bg-brand-border text-white text-xs font-semibold rounded-lg"
                >
                  {t("assets.loraCatalog.cancelBtn")}
                </button>
                <button
                  type="submit"
                  className="px-5 py-2 bg-brand-accent hover:bg-brand-accent-hover text-black text-xs font-bold rounded-lg shadow-sm"
                >
                  {t("assets.loraCatalog.saveCard")}
                </button>
              </div>
            </form>
          </div>
        </div>
      )}
    </div>
  );
};
