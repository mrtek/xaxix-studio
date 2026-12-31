import React, { useCallback, useEffect, useMemo, useRef, useState } from "react";
import {
  AlertTriangle,
  Check,
  CheckCircle2,
  Compass,
  Copy,
  Download,
  ExternalLink,
  Film,
  Heart,
  Image as ImageIcon,
  Languages,
  Loader2,
  RefreshCw,
  Search,
  SearchX,
  SlidersHorizontal,
  Sparkles,
  WifiOff,
  X,
} from "lucide-react";
import { open as openExternal } from "@tauri-apps/plugin-shell";
import type { ImageBaseModel, LoraItem } from "../../types/prompt";
import type {
  CivitaiApplyPayload,
  CivitaiFilterState,
  CivitaiHost,
  CivitaiLoraMatch,
  CivitaiModelFamily,
  CivitaiPeriod,
  CivitaiPromptCard,
  CivitaiSort,
} from "../../types/civitai";
import {
  civitaiFamilyToImageBaseModel,
  createDefaultCivitaiFilters,
  getCivitaiFamilyLabel,
  imageBaseModelToCivitaiFamily,
  isNegativePromptEffective,
  resolveCivitaiImageRatio,
  resolveCivitaiVideoRatio,
} from "../../utils/civitaiCompat";
import {
  getCivitaiSessionCache,
  saveCivitaiSessionCache,
} from "../../utils/civitaiSessionCache";
import type { LoraRegistryItem } from "../../types/lora";
import {
  getCivitaiPromptDetails,
  installCivitaiLora,
  isTauri,
  searchCivitaiPrompts,
  translateEnToRu,
} from "../../utils/tauri";
import { useI18n } from "../../i18n";

interface CivitaiPromptExplorerModalProps {
  isOpen: boolean;
  onClose: () => void;
  mode: "txt2img" | "txt2vid";
  workspacePath: string;
  currentImageBaseModel: ImageBaseModel;
  qwenQualityMode?: string;
  gpuVramGb?: number;
  registryLoras: LoraRegistryItem[];
  hasCivitaiApiKey: boolean;
  isGenerationBusy: boolean;
  installedImageEngines: Partial<Record<ImageBaseModel, boolean>>;
  onApply: (payload: CivitaiApplyPayload) => void;
  onRefreshLorasRegistry?: () => Promise<void> | void;
  onOpenSettings?: () => void;
}

const VIDEO_FAMILY_OPTIONS: Array<{ value: CivitaiModelFamily; label: string }> = [
  { value: "minimax_h3", label: "MiniMax H3" },
];

function formatCompactCount(n: number): string {
  if (n >= 1000) return `${(n / 1000).toFixed(n >= 10000 ? 0 : 1)}k`;
  return String(n);
}

function openExternalSafe(url: string) {
  if (isTauri()) {
    openExternal(url).catch(() => {
      window.open(url, "_blank", "noopener,noreferrer");
    });
  } else {
    window.open(url, "_blank", "noopener,noreferrer");
  }
}

export const CivitaiPromptExplorerModal: React.FC<CivitaiPromptExplorerModalProps> = ({
  isOpen,
  onClose,
  mode,
  workspacePath,
  currentImageBaseModel,
  qwenQualityMode,
  gpuVramGb,
  registryLoras,
  hasCivitaiApiKey,
  isGenerationBusy,
  installedImageEngines,
  onApply,
  onRefreshLorasRegistry,
  onOpenSettings,
}) => {
  const { t, isRu } = useI18n();
  const sortOptions: Array<{ value: CivitaiSort; label: string }> = useMemo(
    () => [
      { value: "Most Reactions", label: t("modals.civitai.sortMostReactions") },
      { value: "Newest", label: t("modals.civitai.sortNewest") },
      { value: "Most Comments", label: t("modals.civitai.sortMostComments") },
    ],
    [t]
  );
  const periodOptions: Array<{ value: CivitaiPeriod; label: string }> = useMemo(
    () => [
      { value: "AllTime", label: t("modals.civitai.periodAllTime") },
      { value: "Year", label: t("modals.civitai.periodYear") },
      { value: "Month", label: t("modals.civitai.periodMonth") },
      { value: "Week", label: t("modals.civitai.periodWeek") },
      { value: "Day", label: t("modals.civitai.periodDay") },
    ],
    [t]
  );
  const browsingOptions: Array<{ level: number; label: string; title: string }> = useMemo(
    () => [
      { level: 1, label: "SFW", title: t("modals.civitai.browseSfwTitle") },
      { level: 3, label: "PG-13", title: t("modals.civitai.browsePg13Title") },
      { level: 7, label: "R", title: t("modals.civitai.browseRTitle") },
      { level: 31, label: "18+", title: t("modals.civitai.browse18Title") },
    ],
    [t]
  );
  const imageFamilyOptions: Array<{ value: CivitaiModelFamily; label: string }> = useMemo(
    () => [
      { value: "qwen_21", label: "Qwen Image 2.1" },
      { value: "flux2_klein9b", label: "FLUX.2 Klein 9B" },
      { value: "ideogram46", label: "Ideogram 4.6" },
      { value: "moss_mix", label: "MOSS Image" },
      { value: "all", label: t("modals.civitai.allPhotoModels") },
    ],
    [t]
  );
  const defaultFilters = useMemo(
    () => createDefaultCivitaiFilters(mode, currentImageBaseModel, hasCivitaiApiKey),
    [mode, currentImageBaseModel, hasCivitaiApiKey]
  );

  const [filters, setFilters] = useState<CivitaiFilterState>(defaultFilters);
  const [searchDraft, setSearchDraft] = useState<string>("");
  const [showAdvancedFilters, setShowAdvancedFilters] = useState(false);

  const [items, setItems] = useState<CivitaiPromptCard[]>([]);
  const [nextCursor, setNextCursor] = useState<string | null>(null);
  const [selectedId, setSelectedId] = useState<number | null>(null);
  const [resolvedLorasByCard, setResolvedLorasByCard] = useState<
    Record<number, CivitaiLoraMatch[]>
  >({});
  const [isLoadingDetails, setIsLoadingDetails] = useState(false);

  const [isLoading, setIsLoading] = useState(false);
  const [isLoadingMore, setIsLoadingMore] = useState(false);
  const [errorMsg, setErrorMsg] = useState<string | null>(null);

  const [ruTranslations, setRuTranslations] = useState<Record<number, string>>({});
  const [isTranslating, setIsTranslating] = useState(false);
  const [copiedId, setCopiedId] = useState<number | null>(null);
  const [hoveredVideoId, setHoveredVideoId] = useState<number | null>(null);

  // Per-LoRA download state
  const [downloadingLoraKeys, setDownloadingLoraKeys] = useState<Record<string, boolean>>({});
  const [loraDownloadError, setLoraDownloadError] = useState<string | null>(null);
  const [loraProgressMap, setLoraProgressMap] = useState<Record<string, number>>({});

  // Transfer checkboxes
  const [applyPrompt, setApplyPrompt] = useState(true);
  const [promptLang, setPromptLang] = useState<"en" | "ru">("en");
  const [applyNegative, setApplyNegative] = useState(true);
  const [applyRatio, setApplyRatio] = useState(true);
  const [applyLoras, setApplyLoras] = useState(true);
  const [applySeed, setApplySeed] = useState(false);
  const [switchEngine, setSwitchEngine] = useState(false);

  const didInitModeRef = useRef<string | null>(null);
  const loadMoreRef = useRef<HTMLDivElement | null>(null);

  const currentStudioFamily =
    mode === "txt2vid"
      ? "minimax_h3"
      : imageBaseModelToCivitaiFamily(currentImageBaseModel);

  const selectedCard = useMemo(
    () => items.find((it) => it.id === selectedId) ?? null,
    [items, selectedId]
  );

  const activeLoras: CivitaiLoraMatch[] = useMemo(() => {
    if (!selectedCard) return [];
    const raw = resolvedLorasByCard[selectedCard.id] ?? selectedCard.lora_matches ?? [];
    // Re-sync installed status against live registryLoras
    return raw.map((l) => {
      const hit = registryLoras.find(
        (r) =>
          (l.local_lora_id && r.id === l.local_lora_id) ||
          (l.filename && r.filename.toLowerCase() === l.filename.toLowerCase()) ||
          (l.local_filename && r.filename.toLowerCase() === l.local_filename.toLowerCase())
      );
      if (hit && hit.is_installed && l.status !== "incompatible_or_unknown") {
        return {
          ...l,
          status: "installed" as const,
          local_lora_id: hit.id,
          local_filename: hit.filename,
        };
      }
      return l;
    });
  }, [selectedCard, resolvedLorasByCard, registryLoras]);

  const installedCompatibleLoras = useMemo(
    () => activeLoras.filter((l) => l.status === "installed" && l.local_filename),
    [activeLoras]
  );

  const cardTargetImageEngine = useMemo(
    () =>
      mode === "txt2img" && selectedCard?.xaxix_family
        ? civitaiFamilyToImageBaseModel(selectedCard.xaxix_family)
        : null,
    [mode, selectedCard]
  );

  const isDifferentFamily = Boolean(
    mode === "txt2img" &&
      selectedCard?.xaxix_family &&
      selectedCard.xaxix_family !== currentStudioFamily
  );

  const canSwitchEngine = Boolean(
    isDifferentFamily &&
      cardTargetImageEngine &&
      installedImageEngines[cardTargetImageEngine]
  );

  const negativeEffective = isNegativePromptEffective(
    mode,
    switchEngine && cardTargetImageEngine
      ? cardTargetImageEngine
      : currentImageBaseModel,
    qwenQualityMode
  );

  const resolvedRatioPreview = useMemo(() => {
    if (!selectedCard) return null;
    if (mode === "txt2vid") {
      return resolveCivitaiVideoRatio(
        selectedCard.width,
        selectedCard.height,
        gpuVramGb
      );
    }
    return resolveCivitaiImageRatio(selectedCard.width, selectedCard.height);
  }, [selectedCard, mode, gpuVramGb]);

  const fetchFeed = useCallback(
    async (nextFilters: CivitaiFilterState, cursor: string | null, append: boolean) => {
      if (append) {
        setIsLoadingMore(true);
      } else {
        setIsLoading(true);
        setErrorMsg(null);
      }
      try {
        const res = await searchCivitaiPrompts({
          workspace_path: workspacePath,
          model_family: nextFilters.modelFamily,
          media_type: mode === "txt2vid" ? "video" : "image",
          host: nextFilters.host,
          browsing_level: nextFilters.browsingLevel,
          sort: nextFilters.sort,
          period: nextFilters.period,
          query: nextFilters.query.trim() || null,
          only_with_prompt: nextFilters.onlyWithPrompt,
          only_comfyui: nextFilters.onlyComfyui,
          cursor,
          limit: 40,
        });
        setNextCursor(res.next_cursor ?? null);
        setItems((prev) => {
          const next = append
            ? [
                ...prev,
                ...res.items.filter((ni) => !prev.some((pi) => pi.id === ni.id)),
              ]
            : res.items;
          if (!append) {
            setSelectedId((cur) =>
              cur && next.some((it) => it.id === cur) ? cur : next[0]?.id ?? null
            );
          }
          return next;
        });
      } catch (err) {
        const msg = err instanceof Error ? err.message : String(err);
        setErrorMsg(msg);
      } finally {
        setIsLoading(false);
        setIsLoadingMore(false);
      }
    },
    [workspacePath, mode]
  );

  // Restore session cache or auto-fetch on open
  useEffect(() => {
    if (!isOpen) {
      didInitModeRef.current = null;
      return;
    }
    if (didInitModeRef.current === mode) return;
    didInitModeRef.current = mode;

    const cached = getCivitaiSessionCache(mode);
    if (cached && cached.items.length > 0) {
      setFilters(cached.filters);
      setSearchDraft(cached.filters.query);
      setItems(cached.items);
      setNextCursor(cached.nextCursor);
      setSelectedId(cached.selectedId ?? cached.items[0]?.id ?? null);
      setRuTranslations(cached.ruTranslations);
      setErrorMsg(null);
    } else {
      const df = createDefaultCivitaiFilters(
        mode,
        currentImageBaseModel,
        hasCivitaiApiKey
      );
      setFilters(df);
      setSearchDraft(df.query);
      setItems([]);
      setNextCursor(null);
      setSelectedId(null);
      void fetchFeed(df, null, false);
    }
  }, [isOpen, mode, currentImageBaseModel, hasCivitaiApiKey, fetchFeed]);

  // Persist to session cache
  useEffect(() => {
    if (!isOpen) return;
    saveCivitaiSessionCache(mode, {
      filters,
      items,
      nextCursor,
      selectedId,
      ruTranslations,
    });
  }, [isOpen, mode, filters, items, nextCursor, selectedId, ruTranslations]);

  // Escape key closes modal
  useEffect(() => {
    if (!isOpen) return;
    const onKey = (e: KeyboardEvent) => {
      if (e.key === "Escape") onClose();
    };
    window.addEventListener("keydown", onKey);
    return () => window.removeEventListener("keydown", onKey);
  }, [isOpen, onClose]);

  // Infinite scroll sentinel
  useEffect(() => {
    if (!isOpen || !nextCursor || isLoading || isLoadingMore) return;
    const el = loadMoreRef.current;
    if (!el || typeof IntersectionObserver === "undefined") return;
    const obs = new IntersectionObserver(
      (entries) => {
        if (entries.some((en) => en.isIntersecting)) {
          void fetchFeed(filters, nextCursor, true);
        }
      },
      { rootMargin: "320px" }
    );
    obs.observe(el);
    return () => obs.disconnect();
  }, [isOpen, nextCursor, isLoading, isLoadingMore, filters, fetchFeed]);

  // Lazy resolve card LoRAs on selection
  useEffect(() => {
    if (!isOpen || !selectedCard) return;
    if (resolvedLorasByCard[selectedCard.id]) return;
    if (
      selectedCard.lora_matches.length === 0 &&
      (!selectedCard.model_version_ids || selectedCard.model_version_ids.length === 0)
    ) {
      return;
    }
    let cancelled = false;
    setIsLoadingDetails(true);
    setLoraDownloadError(null);
    getCivitaiPromptDetails(workspacePath, selectedCard, filters.host)
      .then((details) => {
        if (cancelled) return;
        setResolvedLorasByCard((prev) => ({
          ...prev,
          [selectedCard.id]: details.resolved_loras,
        }));
      })
      .catch(() => {
        // Non-blocking: card stays usable with initial parsed LoRAs
      })
      .finally(() => {
        if (!cancelled) setIsLoadingDetails(false);
      });
    return () => {
      cancelled = true;
    };
  }, [isOpen, selectedCard, workspacePath, filters.host, resolvedLorasByCard]);

  // Reset engine-switch flag & prompt lang when selecting another card
  useEffect(() => {
    setSwitchEngine(false);
    setLoraDownloadError(null);
    if (selectedCard && ruTranslations[selectedCard.id]) {
      setPromptLang("en");
    } else {
      setPromptLang("en");
    }
    setApplyNegative(Boolean(selectedCard?.negative_prompt) && negativeEffective);
    setApplySeed(false);
  }, [selectedId]); // eslint-disable-line react-hooks/exhaustive-deps

  // Track lora-download-progress for inline progressbars
  useEffect(() => {
    if (!isOpen || !isTauri()) return;
    let unlisten: (() => void) | null = null;
    import("@tauri-apps/api/event").then(({ listen }) => {
      listen<{
        lora_id: string;
        progress: number;
        status: string;
      }>("lora-download-progress", (ev) => {
        const p = ev.payload;
        if (!p?.lora_id) return;
        setLoraProgressMap((prev) => ({
          ...prev,
          [p.lora_id]: Math.max(0, Math.min(100, Math.round(p.progress || 0))),
        }));
        if (p.status === "completed" || p.status === "error") {
          setDownloadingLoraKeys((prev) => {
            const next = { ...prev };
            delete next[p.lora_id];
            return next;
          });
          if (p.status === "completed") {
            void onRefreshLorasRegistry?.();
          }
        }
      })
        .then((fn) => {
          unlisten = fn;
        })
        .catch(() => {});
    });
    return () => {
      if (unlisten) unlisten();
    };
  }, [isOpen, onRefreshLorasRegistry]);

  if (!isOpen) return null;

  const updateFiltersAndFetch = (patch: Partial<CivitaiFilterState>) => {
    const next: CivitaiFilterState = { ...filters, ...patch };
    setFilters(next);
    void fetchFeed(next, null, false);
  };

  const handleSearchSubmit = (e: React.FormEvent) => {
    e.preventDefault();
    updateFiltersAndFetch({ query: searchDraft.trim() });
  };

  const handleResetFilters = () => {
    const df = createDefaultCivitaiFilters(
      mode,
      currentImageBaseModel,
      hasCivitaiApiKey
    );
    setFilters(df);
    setSearchDraft("");
    void fetchFeed(df, null, false);
  };

  const handleTranslate = async () => {
    if (!selectedCard || !selectedCard.prompt.trim() || isTranslating) return;
    if (ruTranslations[selectedCard.id]) {
      setPromptLang("ru");
      return;
    }
    setIsTranslating(true);
    try {
      const ru = await translateEnToRu(selectedCard.prompt);
      if (ru && ru.trim()) {
        setRuTranslations((prev) => ({ ...prev, [selectedCard.id]: ru.trim() }));
      }
    } catch {
      // ignore translation failure
    } finally {
      setIsTranslating(false);
    }
  };

  const handleCopyPrompt = async (text: string, cardId: number) => {
    try {
      await navigator.clipboard.writeText(text);
      setCopiedId(cardId);
      setTimeout(() => setCopiedId((cur) => (cur === cardId ? null : cur)), 1800);
    } catch {
      // ignore clipboard errors
    }
  };

  const handleDownloadLora = async (lora: CivitaiLoraMatch) => {
    const key =
      lora.local_lora_id ||
      (lora.civitai_version_id ? `civitai_${lora.civitai_version_id}` : lora.display_name);
    const targetFam =
      selectedCard?.xaxix_family ||
      (filters.modelFamily === "all" ? currentStudioFamily : filters.modelFamily);
    setLoraDownloadError(null);
    setDownloadingLoraKeys((prev) => ({ ...prev, [key]: true }));
    setLoraProgressMap((prev) => ({ ...prev, [key]: 5 }));
    try {
      const saved = await installCivitaiLora(workspacePath, lora, targetFam);
      await onRefreshLorasRegistry?.();
      if (selectedCard) {
        setResolvedLorasByCard((prev) => {
          const cur = prev[selectedCard.id] ?? activeLoras;
          return {
            ...prev,
            [selectedCard.id]: cur.map((item) =>
              item === lora ||
              (item.civitai_version_id &&
                item.civitai_version_id === lora.civitai_version_id)
                ? {
                    ...item,
                    status: "installed",
                    local_lora_id: saved.id,
                    local_filename: saved.filename,
                  }
                : item
            ),
          };
        });
      }
    } catch (err) {
      setLoraDownloadError(err instanceof Error ? err.message : String(err));
    } finally {
      setDownloadingLoraKeys((prev) => {
        const next = { ...prev };
        delete next[key];
        return next;
      });
    }
  };

  const handleApplyToStudio = () => {
    if (!selectedCard || isGenerationBusy) return;
    const translatedRu = ruTranslations[selectedCard.id];
    const mappedLoras: LoraItem[] =
      applyLoras && installedCompatibleLoras.length > 0
        ? installedCompatibleLoras.map((l) => {
            const reg = registryLoras.find(
              (r) =>
                (l.local_lora_id && r.id === l.local_lora_id) ||
                r.filename.toLowerCase() === (l.local_filename || "").toLowerCase()
            );
            return {
              id: l.local_lora_id || reg?.id || l.local_filename || l.display_name,
              name: reg?.name || l.display_name,
              filename: l.local_filename || l.filename || "",
              weight: typeof l.weight === "number" ? l.weight : reg?.default_weight ?? 0.7,
              reason: t("modals.civitai.loraReasonFromCard"),
              recommendedRange: reg?.recommended_range,
              isAutoSelected: false,
            };
          })
        : [];

    const skippedLoraNames = activeLoras
      .filter((l) => l.status !== "installed")
      .map((l) => l.display_name);

    const payload: CivitaiApplyPayload = {
      sourceMode: mode,
      cardId: selectedCard.id,
      postUrl: selectedCard.post_url,
      promptEn: applyPrompt ? selectedCard.prompt : undefined,
      promptRu: applyPrompt && translatedRu ? translatedRu : undefined,
      insertLang: applyPrompt ? (promptLang === "ru" && translatedRu ? "ru" : "en") : undefined,
      negativePrompt:
        applyNegative && negativeEffective && selectedCard.negative_prompt
          ? selectedCard.negative_prompt
          : undefined,
      aspectRatio:
        mode === "txt2img" && applyRatio && resolvedRatioPreview
          ? resolvedRatioPreview.aspectRatio
          : undefined,
      customWidth:
        mode === "txt2img" && applyRatio && resolvedRatioPreview
          ? resolvedRatioPreview.width
          : undefined,
      customHeight:
        mode === "txt2img" && applyRatio && resolvedRatioPreview
          ? resolvedRatioPreview.height
          : undefined,
      videoAspectRatio:
        mode === "txt2vid" && applyRatio && resolvedRatioPreview
          ? resolvedRatioPreview.aspectRatio
          : undefined,
      videoWidth:
        mode === "txt2vid" && applyRatio && resolvedRatioPreview
          ? resolvedRatioPreview.width
          : undefined,
      videoHeight:
        mode === "txt2vid" && applyRatio && resolvedRatioPreview
          ? resolvedRatioPreview.height
          : undefined,
      loras: applyLoras && mappedLoras.length > 0 ? mappedLoras : undefined,
      seed: applySeed && selectedCard.seed != null ? selectedCard.seed : undefined,
      switchImageEngine:
        switchEngine && canSwitchEngine && cardTargetImageEngine
          ? cardTargetImageEngine
          : undefined,
      skippedLoraNames: skippedLoraNames.length > 0 ? skippedLoraNames : undefined,
    };

    onApply(payload);
    onClose();
  };

  const familyOptions =
    mode === "txt2vid" ? VIDEO_FAMILY_OPTIONS : imageFamilyOptions;
  const activeFilterCount =
    (filters.onlyWithPrompt ? 1 : 0) + (filters.onlyComfyui ? 1 : 0);

  return (
    <div
      className="fixed inset-0 z-50 flex items-center justify-center bg-black/75 p-3 sm:p-5"
      onClick={(e) => {
        if (e.target === e.currentTarget) onClose();
      }}
      role="dialog"
      aria-modal="true"
      aria-label={t("modals.civitai.ariaLabel")}
    >
      <div className="w-full max-w-[1320px] h-[90vh] flex flex-col rounded-xl border border-brand-border bg-brand-black shadow-2xl overflow-hidden">
        {/* Compact Header & Primary Filter Row */}
        <header className="shrink-0 border-b border-brand-border bg-brand-card px-4 py-3 space-y-2.5">
          <div className="flex items-center justify-between gap-3">
            <div className="flex items-center gap-2.5 min-w-0">
              <div className="w-8 h-8 rounded-lg bg-brand-input border border-brand-border flex items-center justify-center text-brand-accent shrink-0">
                <Compass className="w-4 h-4" />
              </div>
              <div className="min-w-0">
                <div className="flex items-center gap-2">
                  <h2 className="text-sm font-bold text-white truncate">
                    {t("modals.civitai.title")}
                  </h2>
                  <span className="px-1.5 py-0.5 rounded bg-brand-input border border-brand-border text-[10px] font-semibold text-brand-muted uppercase shrink-0">
                    {mode === "txt2vid"
                      ? t("modals.civitai.badgeVideo")
                      : t("modals.civitai.badgePhoto")}
                  </span>
                </div>
                <p className="text-[11px] text-brand-muted truncate">
                  {t("modals.civitai.subtitle")}
                </p>
              </div>
            </div>

            <div className="flex items-center gap-2 shrink-0">
              {/* Host Switcher */}
              <div className="flex items-center rounded-lg border border-brand-border bg-brand-input p-0.5 text-[10px] font-semibold">
                {(["civitai.com", "civitai.red"] as CivitaiHost[]).map((h) => (
                  <button
                    key={h}
                    type="button"
                    onClick={() => updateFiltersAndFetch({ host: h })}
                    className={`px-2 py-1 rounded-md transition-colors cursor-pointer ${
                      filters.host === h
                        ? "bg-brand-card text-white border border-brand-border"
                        : "text-brand-muted hover:text-white border border-transparent"
                    }`}
                  >
                    {h === "civitai.com" ? ".com" : ".red"}
                  </button>
                ))}
              </div>

              <button
                type="button"
                onClick={() => void fetchFeed(filters, null, false)}
                disabled={isLoading}
                className="w-8 h-8 rounded-lg border border-brand-border bg-brand-input hover:border-brand-accent/60 text-brand-muted hover:text-white flex items-center justify-center transition-colors cursor-pointer disabled:opacity-50"
                title={t("modals.civitai.refreshTooltip")}
              >
                <RefreshCw className={`w-3.5 h-3.5 ${isLoading ? "animate-spin" : ""}`} />
              </button>

              <button
                type="button"
                onClick={onClose}
                aria-label={t("common.close")}
                className="w-8 h-8 rounded-lg border border-brand-border bg-brand-input hover:border-brand-accent/60 text-brand-muted hover:text-white flex items-center justify-center transition-colors cursor-pointer"
                title={t("modals.civitai.closeEsc")}
              >
                <X className="w-4 h-4" />
              </button>
            </div>
          </div>

          {/* Filter Toolbar */}
          <div className="flex flex-wrap items-center gap-2">
            {/* Model Family */}
            <select
              value={filters.modelFamily}
              onChange={(e) =>
                updateFiltersAndFetch({
                  modelFamily: e.target.value as CivitaiModelFamily,
                })
              }
              className="h-8 px-2.5 rounded-lg border border-brand-border bg-brand-input text-xs font-semibold text-white focus:outline-none focus:border-brand-accent cursor-pointer"
            >
              {familyOptions.map((opt) => (
                <option key={opt.value} value={opt.value}>
                  {opt.label}
                </option>
              ))}
            </select>

            {/* Sort */}
            <select
              value={filters.sort}
              onChange={(e) =>
                updateFiltersAndFetch({ sort: e.target.value as CivitaiSort })
              }
              className="h-8 px-2.5 rounded-lg border border-brand-border bg-brand-input text-xs font-semibold text-white focus:outline-none focus:border-brand-accent cursor-pointer"
            >
              {sortOptions.map((opt) => (
                <option key={opt.value} value={opt.value}>
                  {opt.label}
                </option>
              ))}
            </select>

            {/* Period */}
            <select
              value={filters.period}
              onChange={(e) =>
                updateFiltersAndFetch({ period: e.target.value as CivitaiPeriod })
              }
              className="h-8 px-2.5 rounded-lg border border-brand-border bg-brand-input text-xs font-semibold text-white focus:outline-none focus:border-brand-accent cursor-pointer"
            >
              {periodOptions.map((opt) => (
                <option key={opt.value} value={opt.value}>
                  {opt.label}
                </option>
              ))}
            </select>

            {/* Browsing Level */}
            <div className="flex items-center rounded-lg border border-brand-border bg-brand-input p-0.5 text-[10px] font-bold">
              {browsingOptions.map((opt) => (
                <button
                  key={opt.level}
                  type="button"
                  title={opt.title}
                  onClick={() =>
                    updateFiltersAndFetch({
                      browsingLevel: opt.level,
                      ...(opt.level === 31 && filters.host === "civitai.com"
                        ? { host: "civitai.red" }
                        : {}),
                    })
                  }
                  className={`px-2 py-1 rounded-md transition-colors cursor-pointer ${
                    filters.browsingLevel === opt.level
                      ? "bg-brand-accent text-[var(--brand-on-accent)]"
                      : "text-brand-muted hover:text-white"
                  }`}
                >
                  {opt.label}
                </button>
              ))}
            </div>

            {/* Search Input */}
            <form onSubmit={handleSearchSubmit} className="flex-1 min-w-[160px] flex items-center gap-1.5">
              <div className="relative flex-1">
                <Search className="w-3.5 h-3.5 text-brand-muted absolute left-2.5 top-1/2 -translate-y-1/2 pointer-events-none" />
                <input
                  type="text"
                  value={searchDraft}
                  onChange={(e) => setSearchDraft(e.target.value)}
                  placeholder={t("modals.civitai.searchPlaceholder")}
                  className="w-full h-8 pl-8 pr-2.5 rounded-lg border border-brand-border bg-brand-input text-xs text-white placeholder:text-brand-muted focus:outline-none focus:border-brand-accent"
                />
              </div>
              <button
                type="submit"
                className="h-8 px-2.5 rounded-lg border border-brand-border bg-brand-input hover:border-brand-accent/60 text-xs font-semibold text-white cursor-pointer transition-colors"
              >
                {t("modals.civitai.searchBtn")}
              </button>
            </form>

            {/* Toggle extra filters */}
            <button
              type="button"
              onClick={() => setShowAdvancedFilters((v) => !v)}
              className={`h-8 px-2.5 rounded-lg border text-xs font-semibold flex items-center gap-1.5 cursor-pointer transition-colors ${
                showAdvancedFilters
                  ? "border-brand-accent text-brand-accent bg-brand-accent/10"
                  : "border-brand-border bg-brand-input text-brand-muted hover:text-white"
              }`}
            >
              <SlidersHorizontal className="w-3.5 h-3.5" />
              <span>
                {t("modals.civitai.filtersBtn")}
                {activeFilterCount > 0 ? ` (${activeFilterCount})` : ""}
              </span>
            </button>
          </div>

          {/* Expandable secondary filters */}
          {showAdvancedFilters && (
            <div className="flex flex-wrap items-center justify-between gap-2 pt-2 border-t border-brand-border text-xs">
              <div className="flex flex-wrap items-center gap-3">
                <label className="inline-flex items-center gap-1.5 text-white cursor-pointer">
                  <input
                    type="checkbox"
                    checked={filters.onlyWithPrompt}
                    onChange={(e) =>
                      updateFiltersAndFetch({ onlyWithPrompt: e.target.checked })
                    }
                    className="w-3.5 h-3.5 accent-[rgb(var(--brand-accent))]"
                  />
                  <span>{t("modals.civitai.onlyWithPrompt")}</span>
                </label>

                <label className="inline-flex items-center gap-1.5 text-white cursor-pointer">
                  <input
                    type="checkbox"
                    checked={filters.onlyComfyui}
                    onChange={(e) =>
                      updateFiltersAndFetch({ onlyComfyui: e.target.checked })
                    }
                    className="w-3.5 h-3.5 accent-[rgb(var(--brand-accent))]"
                  />
                  <span>{t("modals.civitai.onlyComfyui")}</span>
                </label>
              </div>

              <div className="flex items-center gap-3">
                {!hasCivitaiApiKey && (
                  <span className="text-[11px] text-amber-400 flex items-center gap-1.5">
                    <span>{t("modals.civitai.noApiKey")}</span>
                    {onOpenSettings && (
                      <button
                        type="button"
                        onClick={() => {
                          onClose();
                          onOpenSettings();
                        }}
                        className="underline hover:text-white cursor-pointer font-semibold"
                      >
                        {t("modals.civitai.settingsLink")}
                      </button>
                    )}
                  </span>
                )}
                <button
                  type="button"
                  onClick={handleResetFilters}
                  className="text-[11px] font-semibold text-brand-muted hover:text-white cursor-pointer"
                >
                  {t("modals.civitai.resetFilters")}
                </button>
              </div>
            </div>
          )}
        </header>

        {/* Body: Grid (Left) + Fixed Split-view Inspector (Right) */}
        <div className="flex-1 flex min-h-0 overflow-hidden">
          {/* Grid Area */}
          <div className="flex-1 overflow-y-auto p-3.5 min-w-0">
            {isLoading ? (
              <div className="grid grid-cols-2 sm:grid-cols-3 lg:grid-cols-4 gap-3">
                {Array.from({ length: 12 }).map((_, i) => (
                  <div
                    key={i}
                    className="aspect-[3/4] rounded-xl border border-brand-border bg-brand-card animate-pulse"
                  />
                ))}
              </div>
            ) : errorMsg ? (
              <div className="h-full flex items-center justify-center p-6">
                <div className="max-w-md w-full rounded-xl border border-rose-500/40 bg-brand-card p-5 text-center space-y-3">
                  <WifiOff className="w-8 h-8 text-rose-400 mx-auto" />
                  <div className="text-sm font-bold text-white">
                    {t("modals.civitai.loadErrorTitle")}
                  </div>
                  <p className="text-xs text-brand-muted leading-relaxed">{errorMsg}</p>
                  <div className="flex items-center justify-center gap-2 pt-1">
                    <button
                      type="button"
                      onClick={() => void fetchFeed(filters, null, false)}
                      className="px-3 py-1.5 rounded-lg bg-brand-accent hover:bg-brand-accent-hover text-[var(--brand-on-accent)] text-xs font-bold cursor-pointer"
                    >
                      {t("modals.civitai.retry")}
                    </button>
                    <button
                      type="button"
                      onClick={() =>
                        updateFiltersAndFetch({
                          host:
                            filters.host === "civitai.com"
                              ? "civitai.red"
                              : "civitai.com",
                        })
                      }
                      className="px-3 py-1.5 rounded-lg border border-brand-border bg-brand-input hover:border-brand-accent/60 text-white text-xs font-semibold cursor-pointer"
                    >
                      {t("modals.civitai.switchHost", {
                        host:
                          filters.host === "civitai.com"
                            ? "civitai.red"
                            : "civitai.com",
                      })}
                    </button>
                  </div>
                </div>
              </div>
            ) : items.length === 0 ? (
              <div className="h-full flex items-center justify-center p-6">
                <div className="max-w-sm text-center space-y-3">
                  <SearchX className="w-9 h-9 text-brand-muted mx-auto" />
                  <div className="text-sm font-bold text-white">
                    {t("modals.civitai.emptyTitle")}
                  </div>
                  <p className="text-xs text-brand-muted">
                    {t("modals.civitai.emptyHint")}
                  </p>
                  <button
                    type="button"
                    onClick={handleResetFilters}
                    className="px-3 py-1.5 rounded-lg border border-brand-border bg-brand-input hover:border-brand-accent/60 text-white text-xs font-semibold cursor-pointer"
                  >
                    {t("modals.civitai.resetFilters")}
                  </button>
                </div>
              </div>
            ) : (
              <div className="space-y-4">
                <div className="grid grid-cols-2 sm:grid-cols-3 lg:grid-cols-4 gap-3">
                  {items.map((card) => {
                    const isSelected = card.id === selectedId;
                    const isVideo = card.media_type === "video";
                    const isHovered = hoveredVideoId === card.id;
                    const hasLoras = card.lora_matches.length > 0;
                    return (
                      <button
                        key={card.id}
                        type="button"
                        onClick={() => setSelectedId(card.id)}
                        onMouseEnter={() => isVideo && setHoveredVideoId(card.id)}
                        onMouseLeave={() => isVideo && setHoveredVideoId((cur) => (cur === card.id ? null : cur))}
                        className={`group relative aspect-[3/4] rounded-xl overflow-hidden border text-left transition-all cursor-pointer bg-black ${
                          isSelected
                            ? "border-brand-accent ring-2 ring-brand-accent/40"
                            : "border-brand-border hover:border-brand-accent/60"
                        }`}
                      >
                        {isVideo && isHovered ? (
                          <video
                            src={card.url}
                            poster={card.thumbnail_url}
                            autoPlay
                            loop
                            muted
                            playsInline
                            className="w-full h-full object-cover"
                          />
                        ) : (
                          <img
                            src={card.thumbnail_url}
                            alt=""
                            loading="lazy"
                            className="w-full h-full object-cover transition-transform duration-300 group-hover:scale-[1.02]"
                          />
                        )}

                        {/* Top-left media / base badge */}
                        <div className="absolute top-1.5 left-1.5 flex items-center gap-1">
                          <span className="px-1.5 py-0.5 rounded bg-black/75 text-white text-[9px] font-bold flex items-center gap-1">
                            {isVideo ? (
                              <Film className="w-2.5 h-2.5 text-brand-accent" />
                            ) : (
                              <ImageIcon className="w-2.5 h-2.5 text-brand-accent" />
                            )}
                            {card.xaxix_family === "ideogram46"
                              ? "Ideogram 4.6"
                              : card.base_model || "Civitai"}
                          </span>
                        </div>

                        {/* Top-right LoRA / Prompt badges */}
                        <div className="absolute top-1.5 right-1.5 flex items-center gap-1">
                          {hasLoras && (
                            <span className="px-1.5 py-0.5 rounded bg-black/75 text-white text-[9px] font-bold">
                              +{card.lora_matches.length} LoRA
                            </span>
                          )}
                        </div>

                        {/* Bottom stats bar */}
                        <div className="absolute inset-x-0 bottom-0 bg-gradient-to-t from-black/85 via-black/40 to-transparent p-2 pt-6 flex items-end justify-between gap-1 text-[10px] text-white font-mono">
                          <span className="inline-flex items-center gap-1">
                            <Heart className="w-3 h-3 text-brand-accent" />
                            {formatCompactCount(card.reactions_count)}
                          </span>
                          <span className="opacity-85">
                            {card.width}×{card.height}
                          </span>
                        </div>
                      </button>
                    );
                  })}
                </div>

                {/* Pagination + Infinite scroll sentinel */}
                <div ref={loadMoreRef} className="flex items-center justify-center gap-3 pb-2 pt-1">
                  <span className="text-[11px] text-brand-muted">
                    {t("modals.civitai.shownCount", { count: items.length })}
                  </span>
                  {nextCursor && (
                    <button
                      type="button"
                      disabled={isLoadingMore}
                      onClick={() => void fetchFeed(filters, nextCursor, true)}
                      className="px-4 py-2 rounded-lg border border-brand-border bg-brand-card hover:border-brand-accent/60 text-white text-xs font-bold flex items-center gap-1.5 cursor-pointer disabled:opacity-50"
                    >
                      {isLoadingMore && <Loader2 className="w-3.5 h-3.5 animate-spin" />}
                      <span>{t("modals.civitai.loadMore")}</span>
                    </button>
                  )}
                </div>
              </div>
            )}
          </div>

          {/* Right Split-view Inspector */}
          <aside className="w-[360px] lg:w-[400px] xl:w-[430px] shrink-0 border-l border-brand-border bg-brand-card flex flex-col min-h-0">
            {!selectedCard ? (
              <div className="flex-1 flex flex-col items-center justify-center p-6 text-center space-y-2">
                <Sparkles className="w-7 h-7 text-brand-muted" />
                <div className="text-xs font-bold text-white">
                  {t("modals.civitai.selectCardTitle")}
                </div>
                <p className="text-[11px] text-brand-muted">
                  {t("modals.civitai.selectCardHint")}
                </p>
              </div>
            ) : (
              <>
                <div className="flex-1 overflow-y-auto p-3.5 space-y-3 min-h-0">
                  {/* Large Preview / Video Player */}
                  <div className="rounded-xl border border-brand-border bg-black max-h-[250px] flex items-center justify-center overflow-hidden relative">
                    {selectedCard.media_type === "video" ? (
                      <video
                        key={selectedCard.id}
                        src={selectedCard.url}
                        poster={selectedCard.thumbnail_url}
                        controls
                        autoPlay
                        loop
                        muted
                        playsInline
                        className="w-full max-h-[250px] object-contain"
                      />
                    ) : (
                      <img
                        src={selectedCard.thumbnail_url}
                        alt=""
                        className="w-full max-h-[250px] object-contain"
                      />
                    )}
                  </div>

                  {/* Card Meta Header */}
                  <div className="flex items-center justify-between gap-2 text-[11px] text-brand-muted">
                    <span className="truncate font-semibold text-white">
                      {selectedCard.username ? `@${selectedCard.username}` : "Civitai"}
                    </span>
                    <div className="flex items-center gap-2 shrink-0 font-mono">
                      <span>{selectedCard.base_model || "—"}</span>
                      <span>
                        {selectedCard.width}×{selectedCard.height}
                      </span>
                    </div>
                  </div>

                  {/* Different Base Model Warning */}
                  {isDifferentFamily && (
                    <div className="rounded-lg border border-amber-500/40 bg-brand-input px-2.5 py-2 space-y-1.5 text-[11px]">
                      <div className="flex items-start gap-1.5 text-amber-400 font-semibold">
                        <AlertTriangle className="w-3.5 h-3.5 shrink-0 mt-0.5" />
                        <span>
                          {t("modals.civitai.diffModelWarn", {
                            cardModel: getCivitaiFamilyLabel(selectedCard.xaxix_family || ""),
                            studioModel: getCivitaiFamilyLabel(currentStudioFamily),
                          })}
                        </span>
                      </div>
                      {canSwitchEngine && cardTargetImageEngine && (
                        <label className="flex items-center gap-1.5 text-white cursor-pointer">
                          <input
                            type="checkbox"
                            checked={switchEngine}
                            onChange={(e) => setSwitchEngine(e.target.checked)}
                            className="w-3.5 h-3.5 accent-[rgb(var(--brand-accent))]"
                          />
                          <span>
                            {t("modals.civitai.switchEngineLabel", {
                              model: getCivitaiFamilyLabel(selectedCard.xaxix_family || ""),
                            })}
                          </span>
                        </label>
                      )}
                    </div>
                  )}

                  {/* Positive Prompt */}
                  <div className="space-y-1.5">
                    <div className="flex items-center justify-between gap-2">
                      <span className="text-[10px] font-bold uppercase tracking-wider text-brand-muted">
                        {t("modals.civitai.promptLabel")}
                      </span>
                      <div className="flex items-center gap-1.5">
                        {isRu && (
                          <button
                            type="button"
                            onClick={() => void handleTranslate()}
                            disabled={!selectedCard.prompt.trim() || isTranslating}
                            className="px-2 py-1 rounded-md border border-brand-border bg-brand-input hover:border-brand-accent/60 text-[10px] font-semibold text-white flex items-center gap-1 cursor-pointer disabled:opacity-50"
                          >
                            {isTranslating ? (
                              <Loader2 className="w-3 h-3 animate-spin" />
                            ) : (
                              <Languages className="w-3 h-3 text-brand-accent" />
                            )}
                            <span>{t("modals.civitai.translateToRu")}</span>
                          </button>
                        )}
                        <button
                          type="button"
                          onClick={() =>
                            void handleCopyPrompt(
                              selectedCard.prompt,
                              selectedCard.id
                            )
                          }
                          disabled={!selectedCard.prompt.trim()}
                          className="px-2 py-1 rounded-md border border-brand-border bg-brand-input hover:border-brand-accent/60 text-[10px] font-semibold text-white flex items-center gap-1 cursor-pointer disabled:opacity-50"
                        >
                          {copiedId === selectedCard.id ? (
                            <Check className="w-3 h-3 text-emerald-400" />
                          ) : (
                            <Copy className="w-3 h-3" />
                          )}
                          <span>
                            {copiedId === selectedCard.id
                              ? t("modals.civitai.copied")
                              : t("modals.civitai.copy")}
                          </span>
                        </button>
                      </div>
                    </div>
                    <div className="max-h-28 overflow-y-auto rounded-lg border border-brand-border bg-brand-input p-2.5 text-[11px] font-mono text-white leading-relaxed select-text">
                      {selectedCard.prompt || t("modals.civitai.noPromptAuthor")}
                    </div>
                    {isRu && ruTranslations[selectedCard.id] && (
                      <div className="max-h-24 overflow-y-auto rounded-lg border border-brand-border bg-brand-input/60 p-2 text-[11px] text-brand-muted leading-relaxed select-text">
                        {ruTranslations[selectedCard.id]}
                      </div>
                    )}
                  </div>

                  {/* Negative Prompt */}
                  {selectedCard.negative_prompt && (
                    <div className="space-y-1">
                      <div className="flex items-center justify-between text-[10px] font-bold uppercase tracking-wider text-brand-muted">
                        <span>{t("modals.civitai.negativeLabel")}</span>
                        {!negativeEffective && (
                          <span className="text-amber-400 normal-case font-semibold">
                            {t("modals.civitai.negativeInactive")}
                          </span>
                        )}
                      </div>
                      <div className="max-h-20 overflow-y-auto rounded-lg border border-brand-border bg-brand-input/60 p-2 text-[11px] font-mono text-brand-muted select-text">
                        {selectedCard.negative_prompt}
                      </div>
                    </div>
                  )}

                  {/* Parameters */}
                  <div className="flex flex-wrap gap-1.5 text-[10px] font-mono">
                    {resolvedRatioPreview && (
                      <span className="px-2 py-1 rounded-md border border-brand-border bg-brand-input text-white">
                        {selectedCard.width}×{selectedCard.height} →{" "}
                        {resolvedRatioPreview.aspectRatio}
                      </span>
                    )}
                    {selectedCard.steps != null && (
                      <span className="px-2 py-1 rounded-md border border-brand-border bg-brand-input text-brand-muted">
                        {t("modals.civitai.stepsChip", { steps: selectedCard.steps })}
                      </span>
                    )}
                    {selectedCard.cfg_scale != null && (
                      <span className="px-2 py-1 rounded-md border border-brand-border bg-brand-input text-brand-muted">
                        CFG: {selectedCard.cfg_scale}
                      </span>
                    )}
                    {selectedCard.sampler && (
                      <span className="px-2 py-1 rounded-md border border-brand-border bg-brand-input text-brand-muted">
                        {selectedCard.sampler}
                      </span>
                    )}
                    {selectedCard.seed != null && (
                      <span className="px-2 py-1 rounded-md border border-brand-border bg-brand-input text-brand-muted">
                        Seed: {selectedCard.seed}
                      </span>
                    )}
                  </div>

                  {/* LoRAs List */}
                  <div className="space-y-1.5">
                    <div className="flex items-center justify-between text-[10px] font-bold uppercase tracking-wider text-brand-muted">
                      <span>
                        {t("modals.civitai.lorasHeader", { count: activeLoras.length })}
                      </span>
                      {isLoadingDetails && (
                        <span className="inline-flex items-center gap-1 normal-case text-brand-accent">
                          <Loader2 className="w-3 h-3 animate-spin" />
                          {t("modals.civitai.checking")}
                        </span>
                      )}
                    </div>
                    {loraDownloadError && (
                      <div className="text-[11px] text-rose-400">{loraDownloadError}</div>
                    )}
                    {activeLoras.length === 0 ? (
                      <div className="text-[11px] text-brand-muted">
                        {t("modals.civitai.noLorasMeta")}
                      </div>
                    ) : (
                      <div className="space-y-1.5">
                        {activeLoras.map((lora, idx) => {
                          const key =
                            lora.local_lora_id ||
                            (lora.civitai_version_id
                              ? `civitai_${lora.civitai_version_id}`
                              : lora.display_name);
                          const isDl = Boolean(downloadingLoraKeys[key]);
                          const pct = loraProgressMap[key] ?? 0;
                          return (
                            <div
                              key={`${key}-${idx}`}
                              className="rounded-lg border border-brand-border bg-brand-input px-2.5 py-2 space-y-1"
                            >
                              <div className="flex items-center justify-between gap-2">
                                <span className="text-[11px] font-semibold text-white truncate">
                                  {lora.display_name}
                                </span>
                                {lora.weight != null && (
                                  <span className="text-[10px] font-mono text-brand-accent shrink-0">
                                    {lora.weight.toFixed(2)}
                                  </span>
                                )}
                              </div>
                              <div className="flex items-center justify-between gap-2 text-[10px]">
                                {lora.status === "installed" ? (
                                  <span className="text-emerald-400 inline-flex items-center gap-1 font-semibold">
                                    <CheckCircle2 className="w-3 h-3" />
                                    {t("modals.civitai.loraInstalled")}
                                  </span>
                                ) : lora.status === "downloadable" ? (
                                  <div className="flex items-center justify-between w-full gap-2">
                                    <span className="text-brand-muted">
                                      {lora.size_mb
                                        ? t("modals.civitai.loraSizeMb", {
                                            size: lora.size_mb.toFixed(0),
                                          })
                                        : t("modals.civitai.loraOnCivitai")}
                                    </span>
                                    <button
                                      type="button"
                                      disabled={isDl}
                                      onClick={() => void handleDownloadLora(lora)}
                                      className="px-2 py-0.5 rounded border border-brand-accent/50 bg-brand-accent/15 hover:bg-brand-accent text-brand-accent hover:text-[var(--brand-on-accent)] font-bold inline-flex items-center gap-1 cursor-pointer transition-colors disabled:opacity-60"
                                    >
                                      {isDl ? (
                                        <Loader2 className="w-3 h-3 animate-spin" />
                                      ) : (
                                        <Download className="w-3 h-3" />
                                      )}
                                      <span>
                                        {isDl ? `${pct}%` : t("modals.civitai.loraDownload")}
                                      </span>
                                    </button>
                                  </div>
                                ) : (
                                  <span className="text-amber-400 inline-flex items-center gap-1 truncate">
                                    <AlertTriangle className="w-3 h-3 shrink-0" />
                                    <span className="truncate">
                                      {lora.incompatibility_reason ||
                                        t("modals.civitai.loraIncompatibleDefault")}
                                    </span>
                                  </span>
                                )}
                              </div>
                            </div>
                          );
                        })}
                      </div>
                    )}
                  </div>
                </div>

                {/* Sticky Footer: Selective Transfer Checkboxes + Single Accent CTA */}
                <footer className="shrink-0 border-t border-brand-border bg-brand-card p-3.5 space-y-2.5">
                  <div className="grid grid-cols-2 gap-x-3 gap-y-1.5 text-[11px] text-white">
                    <label className="inline-flex items-center gap-1.5 cursor-pointer">
                      <input
                        type="checkbox"
                        checked={applyPrompt}
                        onChange={(e) => setApplyPrompt(e.target.checked)}
                        className="w-3.5 h-3.5 accent-[rgb(var(--brand-accent))]"
                      />
                      <span>{t("modals.civitai.applyPrompt")}</span>
                      {isRu && ruTranslations[selectedCard.id] && applyPrompt && (
                        <span className="ml-auto inline-flex rounded border border-brand-border bg-brand-input text-[9px] font-bold overflow-hidden">
                          <button
                            type="button"
                            onClick={(e) => {
                              e.preventDefault();
                              setPromptLang("en");
                            }}
                            className={`px-1 py-0.5 cursor-pointer ${
                              promptLang === "en"
                                ? "bg-brand-accent text-[var(--brand-on-accent)]"
                                : "text-brand-muted"
                            }`}
                          >
                            EN
                          </button>
                          <button
                            type="button"
                            onClick={(e) => {
                              e.preventDefault();
                              setPromptLang("ru");
                            }}
                            className={`px-1 py-0.5 cursor-pointer ${
                              promptLang === "ru"
                                ? "bg-brand-accent text-[var(--brand-on-accent)]"
                                : "text-brand-muted"
                            }`}
                          >
                            RU
                          </button>
                        </span>
                      )}
                    </label>

                    <label
                      className={`inline-flex items-center gap-1.5 ${
                        !selectedCard.negative_prompt || !negativeEffective
                          ? "opacity-45 cursor-not-allowed"
                          : "cursor-pointer"
                      }`}
                    >
                      <input
                        type="checkbox"
                        disabled={!selectedCard.negative_prompt || !negativeEffective}
                        checked={
                          applyNegative &&
                          Boolean(selectedCard.negative_prompt) &&
                          negativeEffective
                        }
                        onChange={(e) => setApplyNegative(e.target.checked)}
                        className="w-3.5 h-3.5 accent-[rgb(var(--brand-accent))]"
                      />
                      <span>{t("modals.civitai.applyNegative")}</span>
                    </label>

                    <label
                      className={`inline-flex items-center gap-1.5 ${
                        !resolvedRatioPreview ? "opacity-45 cursor-not-allowed" : "cursor-pointer"
                      }`}
                    >
                      <input
                        type="checkbox"
                        disabled={!resolvedRatioPreview}
                        checked={applyRatio && Boolean(resolvedRatioPreview)}
                        onChange={(e) => setApplyRatio(e.target.checked)}
                        className="w-3.5 h-3.5 accent-[rgb(var(--brand-accent))]"
                      />
                      <span>
                        {t("modals.civitai.applyRatio")}
                        {resolvedRatioPreview ? ` (${resolvedRatioPreview.aspectRatio})` : ""}
                      </span>
                    </label>

                    <label
                      className={`inline-flex items-center gap-1.5 ${
                        installedCompatibleLoras.length === 0
                          ? "opacity-45 cursor-not-allowed"
                          : "cursor-pointer"
                      }`}
                    >
                      <input
                        type="checkbox"
                        disabled={installedCompatibleLoras.length === 0}
                        checked={applyLoras && installedCompatibleLoras.length > 0}
                        onChange={(e) => setApplyLoras(e.target.checked)}
                        className="w-3.5 h-3.5 accent-[rgb(var(--brand-accent))]"
                      />
                      <span>LoRA ({installedCompatibleLoras.length})</span>
                    </label>

                    <label
                      className={`inline-flex items-center gap-1.5 col-span-2 ${
                        selectedCard.seed == null ? "opacity-45 cursor-not-allowed" : "cursor-pointer"
                      }`}
                      title={t("modals.civitai.seedTitle")}
                    >
                      <input
                        type="checkbox"
                        disabled={selectedCard.seed == null}
                        checked={applySeed && selectedCard.seed != null}
                        onChange={(e) => setApplySeed(e.target.checked)}
                        className="w-3.5 h-3.5 accent-[rgb(var(--brand-accent))]"
                      />
                      <span>
                        {t("modals.civitai.applySeed")}
                        {selectedCard.seed != null ? `: ${selectedCard.seed}` : ""}
                      </span>
                    </label>
                  </div>

                  <button
                    type="button"
                    disabled={isGenerationBusy}
                    onClick={handleApplyToStudio}
                    title={
                      isGenerationBusy
                        ? t("modals.civitai.applyBtnBusyTitle")
                        : t("modals.civitai.applyBtnTitle")
                    }
                    className="w-full py-2.5 rounded-lg bg-brand-accent hover:bg-brand-accent-hover text-[var(--brand-on-accent)] font-bold text-xs transition-colors cursor-pointer disabled:opacity-50 disabled:cursor-not-allowed"
                  >
                    {isGenerationBusy
                      ? t("modals.civitai.applyBtnBusy")
                      : t("modals.civitai.applyBtn")}
                  </button>

                  <div className="flex items-center justify-center">
                    <button
                      type="button"
                      onClick={() => openExternalSafe(selectedCard.post_url)}
                      className="text-[11px] font-semibold text-brand-muted hover:text-brand-accent inline-flex items-center gap-1 cursor-pointer transition-colors"
                    >
                      <span>{t("modals.civitai.openOnCivitai")}</span>
                      <ExternalLink className="w-3 h-3" />
                    </button>
                  </div>
                </footer>
              </>
            )}
          </aside>
        </div>
      </div>
    </div>
  );
};
