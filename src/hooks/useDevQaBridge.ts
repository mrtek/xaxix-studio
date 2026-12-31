import { useCallback, useEffect, useRef } from "react";
import {
  ASPECT_RESOLUTIONS,
  AppView,
  AspectRatio,
  ImageTab,
  LoRAMode,
  LoraItem,
  MainSection,
  PromptState,
  VideoTab,
  getDefaultResolutionForAspect,
  resolveImageDimensions,
} from "../types/prompt";
import { GenerationProgressPayload } from "../types/generation";
import { LoraRegistryItem } from "../types/lora";
import { LogType } from "../types/installer";
import { SidebarNavId } from "../components/Sidebar";
import { SessionFrame } from "../components/generation/GenerationResultPreview";
import {
  QaApiCommandEvent,
  QaUiSnapshot,
  completeQaAction,
  isTauri,
  onQaApiCommand,
  updateQaUiSnapshot,
} from "../utils/tauri";

const VALID_IMAGE_TABS: ImageTab[] = ["txt2img", "ref2img", "edit", "charsheet", "presets"];
const VALID_VIDEO_TABS: VideoTab[] = ["txt2vid", "img2vid", "flf2vid", "ref2vid", "director"];
const VALID_NAV_IDS: SidebarNavId[] = ["images", "videos", "director", "gallery", "loras", "settings"];
const seenQaRequestIds = new Set<string>();

function markQaRequestSeen(requestId: string): boolean {
  if (!requestId) return true;
  if (seenQaRequestIds.has(requestId)) return false;
  seenQaRequestIds.add(requestId);
  if (seenQaRequestIds.size > 200) {
    const oldest = seenQaRequestIds.values().next().value;
    if (oldest !== undefined) seenQaRequestIds.delete(oldest);
  }
  return true;
}

export interface UseDevQaBridgeProps {
  workspacePath: string;
  currentView: AppView;
  activeNav: SidebarNavId;
  section: MainSection;
  imageTab: ImageTab;
  videoTab: VideoTab;
  promptState: PromptState;
  generationProgress: GenerationProgressPayload | null;
  currentResult: SessionFrame | null;
  lastError: string | null;
  clearLastError: () => void;
  refImages: string[];
  editBaseImage: string | null;
  presetBaseImage?: string | null;
  activePresetKind?: string;
  smartPresetOptions?: Record<string, unknown>;
  isApplyingSmartPreset?: boolean;
  csCharRef: string | null;
  csCharRefs: string[];
  csOutfitRef: string | null;
  csLayout?: string;
  csClothingMode?: string;
  csBackground?: string;
  csSoftenBodyFaces?: boolean;
  videoFirstFrame: string | null;
  videoLastFrame: string | null;
  videoRefImages: string[];
  registryLoras: LoraRegistryItem[];
  onViewChange: (view: AppView) => void;
  onNavChange: (nav: SidebarNavId) => void;
  onSectionChange: (section: MainSection) => void;
  onImageTabChange: (tab: ImageTab) => void;
  onVideoTabChange: (tab: VideoTab) => void;
  onPromptStateChange: (updater: (prev: PromptState) => PromptState) => void;
  onRefImagesChange: (imgs: string[]) => void;
  onEditBaseImageChange: (img: string | null) => void;
  onPresetBaseImageChange?: (img: string | null) => void;
  onActivePresetKindChange?: (preset: string) => void;
  onSmartPresetOptionsChange?: (patch: Record<string, unknown>) => void;
  onApplyEditSmartPreset?: (presetId: string) => Promise<void> | void;
  onCsCharRefChange: (img: string | null) => void;
  onCsCharRefsChange: (imgs: string[]) => void;
  onCsOutfitRefChange: (img: string | null) => void;
  onCsLayoutChange?: (layout: any) => void;
  onCsClothingModeChange?: (mode: any) => void;
  onCsBackgroundChange?: (bg: any) => void;
  onCsSoftenBodyFacesChange?: (val: boolean) => void;
  onVideoFirstFrameChange: (img: string | null) => void;
  onVideoLastFrameChange: (img: string | null) => void;
  onVideoRefImagesChange: (imgs: string[]) => void;
  onEnhancePrompt: (
    promptOverride?: string,
    temperatureMode?: PromptState["enhanceTemperatureMode"]
  ) => Promise<void> | void;
  onSendDirect: (promptOverride?: string) => void;
  onGenerate: (promptOverride?: string) => void;
  onCancelGeneration: () => Promise<void> | void;
  onAddLog: (
    message: string,
    type?: LogType,
    source?: "comfy" | "llama" | "downloader" | "system"
  ) => void;
}

export function useDevQaBridge(props: UseDevQaBridgeProps): void {
  const propsRef = useRef(props);
  propsRef.current = props;

  const pendingSyncCompleteRef = useRef<string[]>([]);
  const pendingEnhanceRef = useRef<{ requestId: string; sawActive: boolean; startedAt: number } | null>(null);
  const pendingGenerateRef = useRef<{ requestId: string; sawActive: boolean; startedAt: number } | null>(null);
  const lastPushTimerRef = useRef<number | null>(null);
  const prevCriticalRef = useRef<string>("");

  const buildSnapshot = useCallback((): QaUiSnapshot => {
    const p = propsRef.current;
    const dims = resolveImageDimensions(p.promptState);
    const activeError = p.lastError || p.promptState.enhanceError || null;
    const resultPath = p.currentResult?.filePath || p.currentResult?.url || null;

    return {
      workspacePath: p.workspacePath,
      currentView: p.currentView,
      activeNav: p.activeNav,
      section: p.section,
      activeImageTab: p.imageTab,
      activeVideoTab: p.videoTab,
      promptRaw: p.promptState.userPrompt,
      promptEn: p.promptState.promptEn,
      promptRu: p.promptState.promptRu,
      aspectRatio: p.promptState.aspectRatio,
      width: dims.width,
      height: dims.height,
      resolution: `${dims.width}×${dims.height}`,
      draftMode: Boolean(p.promptState.draftMode),
      hiresFix: Boolean(p.promptState.hiresFix),
      imageBaseModel: p.promptState.imageBaseModel || "base",
      seed: p.promptState.seed,
      randomSeed: p.promptState.randomSeed,
      loraMode: p.promptState.loraMode,
      activeLoras: p.promptState.loras.map((l) => ({
        id: l.id,
        name: l.name,
        filename: l.filename,
        weight: l.weight,
        reason: l.reason ?? null,
        isAutoSelected: l.isAutoSelected ?? false,
      })),
      refImages: p.refImages.filter((s) => Boolean(s && s.trim())),
      editBaseImage: p.editBaseImage,
      presetBaseImage: p.presetBaseImage ?? null,
      activePresetKind: p.activePresetKind,
      smartPresetOptions: p.smartPresetOptions,
      isApplyingSmartPreset: Boolean(p.isApplyingSmartPreset),
      csLayout: p.csLayout,
      csClothingMode: p.csClothingMode,
      csBackground: p.csBackground,
      csSoftenBodyFaces: p.csSoftenBodyFaces,
      isEnhancing: p.promptState.isEnhancing,
      isGenerating: p.promptState.isGenerating,
      progress: p.generationProgress
        ? {
            step: p.generationProgress.step,
            totalSteps: p.generationProgress.total_steps,
            percent: p.generationProgress.percent,
            phase: p.generationProgress.phase,
            node: p.generationProgress.node ?? null,
          }
        : null,
      lastResultPath: resultPath,
      lastError: activeError,
      updatedAtMs: Date.now(),
    };
  }, []);

  const flushSnapshot = useCallback(async () => {
    if (!isTauri()) return;
    if (lastPushTimerRef.current !== null) {
      window.clearTimeout(lastPushTimerRef.current);
      lastPushTimerRef.current = null;
    }
    const snap = buildSnapshot();
    await updateQaUiSnapshot(snap);
  }, [buildSnapshot]);

  // Sync UI state snapshot to Rust (debounced ~150ms for text edits, immediate for lifecycle transitions)
  useEffect(() => {
    if (!isTauri()) return;

    const resultPath = props.currentResult?.filePath || props.currentResult?.url || "";
    const errText = props.lastError || props.promptState.enhanceError || "";
    const criticalSig = [
      props.currentView,
      props.activeNav,
      props.section,
      props.imageTab,
      props.videoTab,
      String(props.promptState.isEnhancing),
      String(props.promptState.isGenerating),
      resultPath,
      errText,
      String(props.generationProgress?.step ?? ""),
    ].join("|");

    const isCriticalChange =
      criticalSig !== prevCriticalRef.current || pendingSyncCompleteRef.current.length > 0;
    prevCriticalRef.current = criticalSig;

    if (isCriticalChange) {
      void flushSnapshot().then(() => {
        const queued = pendingSyncCompleteRef.current.splice(0);
        for (const reqId of queued) {
          void completeQaAction(reqId, { ok: true });
        }
      });
      return;
    }

    if (lastPushTimerRef.current !== null) {
      window.clearTimeout(lastPushTimerRef.current);
    }
    lastPushTimerRef.current = window.setTimeout(() => {
      void flushSnapshot();
    }, 150);

    return () => {
      if (lastPushTimerRef.current !== null) {
        window.clearTimeout(lastPushTimerRef.current);
        lastPushTimerRef.current = null;
      }
    };
  }, [
    props.workspacePath,
    props.currentView,
    props.activeNav,
    props.section,
    props.imageTab,
    props.videoTab,
    props.promptState,
    props.generationProgress,
    props.currentResult,
    props.lastError,
    props.refImages,
    props.editBaseImage,
    props.presetBaseImage,
    props.activePresetKind,
    props.smartPresetOptions,
    props.isApplyingSmartPreset,
    flushSnapshot,
  ]);

  // Watch Enhance completion for ?wait=true HTTP requests
  useEffect(() => {
    const pending = pendingEnhanceRef.current;
    if (!pending) return;

    if (props.promptState.isEnhancing) {
      pending.sawActive = true;
      return;
    }

    const activeErr = props.promptState.enhanceError || props.lastError || null;
    if (pending.sawActive || activeErr) {
      pendingEnhanceRef.current = null;
      void flushSnapshot().then(() => {
        const snap = buildSnapshot();
        void completeQaAction(pending.requestId, {
          ok: !activeErr && Boolean(snap.promptEn),
          promptEn: snap.promptEn,
          promptRu: snap.promptRu,
          activeLoras: snap.activeLoras,
          error: activeErr,
        });
      });
    }
  }, [
    props.promptState.isEnhancing,
    props.promptState.enhanceError,
    props.promptState.promptEn,
    props.lastError,
    flushSnapshot,
    buildSnapshot,
  ]);

  // Watch Generate completion for ?wait=true HTTP requests
  useEffect(() => {
    const pending = pendingGenerateRef.current;
    if (!pending) return;

    if (props.promptState.isGenerating) {
      pending.sawActive = true;
      return;
    }

    if (pending.sawActive || props.lastError) {
      pendingGenerateRef.current = null;
      void flushSnapshot().then(() => {
        const snap = buildSnapshot();
        void completeQaAction(pending.requestId, {
          ok: !snap.lastError && Boolean(snap.lastResultPath),
          lastResultPath: snap.lastResultPath,
          seed: snap.seed,
          width: snap.width,
          height: snap.height,
          error: snap.lastError,
        });
      });
    }
  }, [
    props.promptState.isGenerating,
    props.currentResult,
    props.lastError,
    flushSnapshot,
    buildSnapshot,
  ]);

  // Safety timeout if an action was rejected synchronously (e.g., empty prompt validation)
  useEffect(() => {
    const interval = window.setInterval(() => {
      const now = Date.now();
      const pEnh = pendingEnhanceRef.current;
      if (pEnh && !pEnh.sawActive && !propsRef.current.promptState.isEnhancing && now - pEnh.startedAt > 1200) {
        pendingEnhanceRef.current = null;
        void flushSnapshot().then(() => {
          const snap = buildSnapshot();
          void completeQaAction(pEnh.requestId, {
            ok: !snap.lastError && Boolean(snap.promptEn),
            promptEn: snap.promptEn,
            promptRu: snap.promptRu,
            activeLoras: snap.activeLoras,
            error: snap.lastError || "Улучшение промпта не запустилось (проверьте ввод).",
          });
        });
      }

      const pGen = pendingGenerateRef.current;
      if (pGen && !pGen.sawActive && !propsRef.current.promptState.isGenerating && now - pGen.startedAt > 3500) {
        pendingGenerateRef.current = null;
        void flushSnapshot().then(() => {
          const snap = buildSnapshot();
          void completeQaAction(pGen.requestId, {
            ok: false,
            lastResultPath: snap.lastResultPath,
            error: snap.lastError || "Генерация не запустилась (проверьте промпт или состояние ComfyUI).",
          });
        });
      }
    }, 300);

    return () => window.clearInterval(interval);
  }, [flushSnapshot, buildSnapshot]);

  const applyNavigationAndFields = useCallback((payload: Record<string, unknown>) => {
    const p = propsRef.current;

    if (typeof payload.view === "string" && (payload.view === "wizard" || payload.view === "studio")) {
      p.onViewChange(payload.view);
    }

    if (typeof payload.nav === "string" && VALID_NAV_IDS.includes(payload.nav as SidebarNavId)) {
      p.onViewChange("studio");
      p.onNavChange(payload.nav as SidebarNavId);
    }

    if (typeof payload.section === "string" && (payload.section === "images" || payload.section === "videos")) {
      p.onViewChange("studio");
      p.onNavChange(payload.section);
      p.onSectionChange(payload.section);
    }

    const tabArg =
      typeof payload.imageTab === "string"
        ? payload.imageTab
        : typeof payload.videoTab === "string"
        ? payload.videoTab
        : typeof payload.tab === "string"
        ? payload.tab
        : null;

    if (tabArg) {
      if (VALID_IMAGE_TABS.includes(tabArg as ImageTab)) {
        p.onViewChange("studio");
        p.onNavChange("images");
        p.onSectionChange("images");
        p.onImageTabChange(tabArg as ImageTab);
      } else if (VALID_VIDEO_TABS.includes(tabArg as VideoTab)) {
        p.onViewChange("studio");
        if (tabArg === "director") {
          p.onNavChange("director");
        } else {
          p.onNavChange("videos");
        }
        p.onSectionChange("videos");
        p.onVideoTabChange(tabArg as VideoTab);
      }
    }

    if (Array.isArray(payload.refImages)) {
      p.onRefImagesChange(payload.refImages.map((x) => String(x)));
    }
    if (payload.editBaseImage !== undefined) {
      p.onEditBaseImageChange(payload.editBaseImage ? String(payload.editBaseImage) : null);
    }
    if (payload.presetBaseImage !== undefined && p.onPresetBaseImageChange) {
      p.onPresetBaseImageChange(payload.presetBaseImage ? String(payload.presetBaseImage) : null);
    }
    const presetKindArg =
      typeof payload.activePresetKind === "string"
        ? payload.activePresetKind
        : typeof payload.presetId === "string"
        ? payload.presetId
        : null;
    if (presetKindArg && p.onActivePresetKindChange) {
      p.onActivePresetKindChange(presetKindArg);
    }
    if (
      payload.smartPresetOptions &&
      typeof payload.smartPresetOptions === "object" &&
      !Array.isArray(payload.smartPresetOptions) &&
      p.onSmartPresetOptionsChange
    ) {
      p.onSmartPresetOptionsChange(payload.smartPresetOptions as Record<string, unknown>);
    }
    if (payload.csCharRef !== undefined) {
      p.onCsCharRefChange(payload.csCharRef ? String(payload.csCharRef) : null);
    }
    if (Array.isArray(payload.csCharRefs)) {
      p.onCsCharRefsChange(payload.csCharRefs.map((x) => String(x)));
    }
    if (payload.csOutfitRef !== undefined) {
      p.onCsOutfitRefChange(payload.csOutfitRef ? String(payload.csOutfitRef) : null);
    }
    if (typeof payload.csLayout === "string" && p.onCsLayoutChange) {
      p.onCsLayoutChange(payload.csLayout);
    }
    if (typeof payload.csClothingMode === "string" && p.onCsClothingModeChange) {
      p.onCsClothingModeChange(payload.csClothingMode);
    }
    if (typeof payload.csBackground === "string" && p.onCsBackgroundChange) {
      p.onCsBackgroundChange(payload.csBackground === "gray" || payload.csBackground === "grey" ? "gray" : "white");
    }
    if (typeof payload.csSoftenBodyFaces === "boolean" && p.onCsSoftenBodyFacesChange) {
      p.onCsSoftenBodyFacesChange(payload.csSoftenBodyFaces);
    }
    if (payload.videoFirstFrame !== undefined) {
      p.onVideoFirstFrameChange(payload.videoFirstFrame ? String(payload.videoFirstFrame) : null);
    }
    if (payload.videoLastFrame !== undefined) {
      p.onVideoLastFrameChange(payload.videoLastFrame ? String(payload.videoLastFrame) : null);
    }
    if (Array.isArray(payload.videoRefImages)) {
      p.onVideoRefImagesChange(payload.videoRefImages.map((x) => String(x)));
    }

    const rawPrompt =
      typeof payload.prompt === "string"
        ? payload.prompt
        : typeof payload.promptRaw === "string"
        ? payload.promptRaw
        : typeof payload.userPrompt === "string"
        ? payload.userPrompt
        : undefined;

    const lorasPayload = Array.isArray(payload.loras)
      ? payload.loras
      : Array.isArray(payload.activeLoras)
      ? payload.activeLoras
      : undefined;

    const hasPromptPatch =
      rawPrompt !== undefined ||
      typeof payload.promptEn === "string" ||
      typeof payload.promptRu === "string" ||
      typeof payload.negativePrompt === "string" ||
      typeof payload.aspectRatio === "string" ||
      typeof payload.width === "number" ||
      typeof payload.height === "number" ||
      typeof payload.draftMode === "boolean" ||
      typeof payload.hiresFix === "boolean" ||
      typeof payload.hiresUpscaleMode === "string" ||
      typeof payload.steps === "number" ||
      typeof payload.imageBaseModel === "string" ||
      typeof payload.seed === "number" ||
      typeof payload.randomSeed === "boolean" ||
      typeof payload.loraMode === "string" ||
      lorasPayload !== undefined;

    if (hasPromptPatch) {
      p.onPromptStateChange((prev) => {
        const next: PromptState = { ...prev };
        if (rawPrompt !== undefined) {
          next.userPrompt = rawPrompt;
          if (!rawPrompt.trim()) {
            if (typeof payload.promptEn !== "string") next.promptEn = "";
            if (typeof payload.promptRu !== "string") next.promptRu = "";
          }
        }
        if (typeof payload.promptEn === "string") {
          next.promptEn = payload.promptEn;
        }
        if (typeof payload.promptRu === "string") {
          next.promptRu = payload.promptRu;
        }
        if (typeof payload.negativePrompt === "string") {
          next.negativePrompt = payload.negativePrompt;
          next.negativePromptIsAuto = false;
        }
        if (typeof payload.aspectRatio === "string" && payload.aspectRatio in ASPECT_RESOLUTIONS) {
          const ratio = payload.aspectRatio as AspectRatio;
          next.aspectRatio = ratio;
          const def = getDefaultResolutionForAspect(ratio);
          next.customWidth = def.width;
          next.customHeight = def.height;
        }
        if (typeof payload.width === "number" && Number.isFinite(payload.width)) {
          next.customWidth = Math.round(payload.width);
        }
        if (typeof payload.height === "number" && Number.isFinite(payload.height)) {
          next.customHeight = Math.round(payload.height);
        }
        if (typeof payload.draftMode === "boolean") {
          next.draftMode = payload.draftMode;
        }
        if (typeof payload.hiresFix === "boolean") {
          next.hiresFix = payload.hiresFix;
        }
        if (payload.hiresUpscaleMode === "nomos" || payload.hiresUpscaleMode === "seedvr2") {
          next.hiresUpscaleMode = payload.hiresUpscaleMode;
        }
        if (typeof payload.steps === "number" && Number.isFinite(payload.steps)) {
          next.steps = Math.round(payload.steps);
        }
        if (
          payload.imageBaseModel === "base" ||
          // legacy fallback removed pornmaster
          payload.imageBaseModel === "moss_mix" ||
          payload.imageBaseModel === "qwen_21" ||
          payload.imageBaseModel === "ideogram46"
        ) {
          const targetImageTab: ImageTab =
            tabArg && VALID_IMAGE_TABS.includes(tabArg as ImageTab)
              ? (tabArg as ImageTab)
              : p.imageTab;
          next.imageBaseModel =
            targetImageTab === "charsheet" && payload.imageBaseModel === "moss_mix"
              ? "base"
              : targetImageTab === "presets" && payload.imageBaseModel === "moss_mix"
              ? "qwen_21"
              : payload.imageBaseModel;
        }
        if (typeof payload.seed === "number" && Number.isFinite(payload.seed)) {
          next.seed = Math.round(payload.seed);
          if (typeof payload.randomSeed !== "boolean") {
            next.randomSeed = false;
          }
        }
        if (typeof payload.randomSeed === "boolean") {
          next.randomSeed = payload.randomSeed;
        }
        if (
          typeof payload.loraMode === "string" &&
          (payload.loraMode === "auto" || payload.loraMode === "manual" || payload.loraMode === "off")
        ) {
          next.loraMode = payload.loraMode as LoRAMode;
        }
        if (lorasPayload !== undefined) {
          next.loras = lorasPayload
            .filter((item): item is Record<string, unknown> => Boolean(item && typeof item === "object"))
            .map((item) => {
              const filename = String(item.filename || item.id || "");
              const reg = p.registryLoras.find(
                (r) =>
                  (typeof item.id === "string" && r.id === item.id) ||
                  r.filename.toLowerCase() === filename.toLowerCase()
              );
              const weightNum = typeof item.weight === "number" ? item.weight : reg?.default_weight ?? 0.8;
              return {
                id: String(item.id || reg?.id || filename),
                name: String(
                  item.name || reg?.name || filename.replace(/\.safetensors$/i, "").replace(/[_-]+/g, " ")
                ),
                filename: reg?.filename || filename,
                weight: weightNum,
                reason: typeof item.reason === "string" ? item.reason : reg?.description,
                recommendedRange: reg?.recommended_range,
                isAutoSelected: Boolean(item.isAutoSelected),
              } satisfies LoraItem;
            })
            .filter((l) => l.filename.length > 0);
        }
        return next;
      });
    }
  }, []);

  // Subscribe to QA API commands emitted by Rust HTTP server
  useEffect(() => {
    if (!isTauri()) return;
    let cancelled = false;
    let unlisten: (() => void) | undefined;

    onQaApiCommand((cmd: QaApiCommandEvent) => {
      if (cancelled) return;
      if (!markQaRequestSeen(cmd.requestId)) return;
      const p = propsRef.current;
      const payload = cmd.payload || {};

      if (cmd.action === "navigate" || cmd.action === "set") {
        pendingSyncCompleteRef.current.push(cmd.requestId);
        applyNavigationAndFields(payload);
        // Ensure completion fires even if no state fields actually changed (e.g., idempotent set)
        window.setTimeout(() => {
          const idx = pendingSyncCompleteRef.current.indexOf(cmd.requestId);
          if (idx >= 0) {
            pendingSyncCompleteRef.current.splice(idx, 1);
            void flushSnapshot().then(() => {
              void completeQaAction(cmd.requestId, { ok: true });
            });
          }
        }, 60);
        return;
      }

      if (cmd.action === "apply_preset") {
        p.clearLastError();
        p.onAddLog("[QA API] Запуск подбора умного пресета по HTTP-команде...", "info", "system");
        applyNavigationAndFields(payload);
        const targetPresetId =
          typeof payload.presetId === "string"
            ? payload.presetId
            : typeof payload.activePresetKind === "string"
            ? payload.activePresetKind
            : propsRef.current.activePresetKind || "art2real";
        window.setTimeout(() => {
          const fn = propsRef.current.onApplyEditSmartPreset;
          if (!fn) {
            void completeQaAction(cmd.requestId, {
              ok: false,
              error: "onApplyEditSmartPreset не подключён",
            });
            return;
          }
          Promise.resolve(fn(targetPresetId))
            .then(() => {
              void completeQaAction(cmd.requestId, { ok: true, presetId: targetPresetId });
            })
            .catch((err: unknown) => {
              void completeQaAction(cmd.requestId, {
                ok: false,
                error: err instanceof Error ? err.message : String(err),
              });
            });
        }, 120);
        return;
      }

      if (cmd.action === "enhance") {
        p.clearLastError();
        p.onAddLog("[QA API] Запуск улучшения промпта по HTTP-команде...", "info", "system");
        const hasMutations = Object.keys(payload).some(
          (k) => k !== "prompt" && k !== "promptRaw" && k !== "temperatureMode"
        );
        applyNavigationAndFields(payload);
        const promptOverride =
          typeof payload.prompt === "string"
            ? payload.prompt
            : typeof payload.promptRaw === "string"
            ? payload.promptRaw
            : undefined;
        const tempMode =
          payload.temperatureMode === "strict" ||
          payload.temperatureMode === "balanced" ||
          payload.temperatureMode === "creative"
            ? payload.temperatureMode
            : undefined;
        pendingEnhanceRef.current = {
          requestId: cmd.requestId,
          sawActive: false,
          startedAt: Date.now(),
        };
        if (hasMutations) {
          window.setTimeout(() => {
            void propsRef.current.onEnhancePrompt(promptOverride, tempMode);
          }, 80);
        } else {
          void p.onEnhancePrompt(promptOverride, tempMode);
        }
        return;
      }

      if (cmd.action === "generate") {
        p.clearLastError();
        p.onAddLog("[QA API] Запуск генерации по HTTP-команде...", "info", "system");
        const hasMutations = Object.keys(payload).some(
          (k) => !["direct", "prompt", "promptEn"].includes(k)
        );
        applyNavigationAndFields(payload);
        const direct = Boolean(payload.direct);
        const promptOverride =
          typeof payload.prompt === "string"
            ? payload.prompt
            : typeof payload.promptEn === "string"
            ? payload.promptEn
            : undefined;
        pendingGenerateRef.current = {
          requestId: cmd.requestId,
          sawActive: false,
          startedAt: Date.now(),
        };
        const runGen = () => {
          if (direct) {
            propsRef.current.onSendDirect(promptOverride);
          } else {
            propsRef.current.onGenerate(promptOverride);
          }
        };
        if (hasMutations) {
          window.setTimeout(runGen, 80);
        } else {
          runGen();
        }
        return;
      }

      if (cmd.action === "stop") {
        p.onAddLog("[QA API] Остановка генерации по HTTP-команде.", "warn", "system");
        const pendingGen = pendingGenerateRef.current;
        if (pendingGen) {
          pendingGenerateRef.current = null;
          void completeQaAction(pendingGen.requestId, {
            ok: false,
            stopped: true,
            error: "Остановлено через /api/qa/action/stop",
          });
        }
        void Promise.resolve(p.onCancelGeneration()).finally(() => {
          void flushSnapshot().then(() => {
            void completeQaAction(cmd.requestId, { ok: true, stopped: true });
          });
        });
        return;
      }

      void completeQaAction(cmd.requestId, {
        ok: false,
        error: `Unknown QA action: ${cmd.action}`,
      });
    }).then((fn) => {
      if (cancelled) {
        fn();
      } else {
        unlisten = fn;
      }
    });

    return () => {
      cancelled = true;
      if (unlisten) unlisten();
    };
  }, [applyNavigationAndFields, flushSnapshot]);
}
