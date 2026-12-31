import React, { useEffect, useRef, useState } from "react";
import { Square, Loader2, Clock, Hourglass, Check } from "lucide-react";
import { GenerationProgressPayload, LayoutPreset } from "../../types/generation";
import { ImageBaseModel, ImageTab } from "../../types/prompt";
import { formatDurationClock, getEtaStats } from "../../utils/generationEta";
import { useI18n } from "../../i18n";

interface GenerationProgressBarProps {
  progress?: GenerationProgressPayload | null;
  hiresFix?: boolean;
  isVideo?: boolean;
  imageBaseModel?: ImageBaseModel;
  imageTab?: ImageTab;
  csLayout?: LayoutPreset;
  draftMode?: boolean;
  expectedSteps?: number;
  videoUpscaleLabel?: string;
  startedAtMs?: number | null;
  etaKey?: string | null;
  onCancel: () => Promise<void> | void;
  isCancelling?: boolean;
}

interface StageItem {
  id: string;
  label: string;
}

export const GenerationProgressBar: React.FC<GenerationProgressBarProps> = ({
  progress,
  hiresFix = false,
  isVideo = false,
  imageBaseModel = "base",
  imageTab = "txt2img",
  csLayout,
  draftMode = false,
  expectedSteps,
  videoUpscaleLabel,
  startedAtMs,
  etaKey,
  onCancel,
  isCancelling = false,
}) => {
  const { t } = useI18n();
  const [cancelLoading, setCancelLoading] = useState(false);
  const [mountTimeMs] = useState(() => Date.now());
  const effectiveStartMs = startedAtMs && startedAtMs > 0 ? startedAtMs : mountTimeMs;
  const [nowMs, setNowMs] = useState(() => Date.now());

  const firstStepRef = useRef<{ step: number; atMs: number } | null>(null);
  const lastStepSeenRef = useRef<{ step: number; atMs: number; phase: string } | null>(null);
  const tailStartAtRef = useRef<number | null>(null);

  useEffect(() => {
    const id = window.setInterval(() => setNowMs(Date.now()), 1000);
    return () => window.clearInterval(id);
  }, []);

  useEffect(() => {
    firstStepRef.current = null;
    lastStepSeenRef.current = null;
    tailStartAtRef.current = null;
  }, [effectiveStartMs, etaKey]);

  const handleCancelClick = async () => {
    setCancelLoading(true);
    try {
      await onCancel();
    } finally {
      setCancelLoading(false);
    }
  };

  const isCharSheet = !isVideo && imageTab === "charsheet";
  const effectiveImageBaseModel: ImageBaseModel = isCharSheet
    ? imageBaseModel === "qwen_21"
      ? "qwen_21"
      : "base"
    : imageBaseModel;
  const isMoss = !isVideo && !isCharSheet && effectiveImageBaseModel === "moss_mix";
  const isQwen21 = !isVideo && effectiveImageBaseModel === "qwen_21";
  const isIdeogram46 = !isVideo && !isCharSheet && effectiveImageBaseModel === "ideogram46";
  const qwen21Steps = draftMode ? 4 : isCharSheet ? 8 : expectedSteps ?? 8;
  const csPanelCount =
    csLayout === "basic_4" ||
    csLayout === "basic4" ||
    csLayout === "outfit_4" ||
    csLayout === "outfit4"
      ? 4
      : csLayout === "head_6" || csLayout === "head6"
      ? 6
      : 5;

  const rawPhase = progress?.phase || "";
  const rawPhaseLow = rawPhase.toLowerCase();

  const isAdonisRestore =
    Boolean(etaKey?.startsWith("adonis_restore")) ||
    rawPhaseLow.includes("реставрац") || // i18n-ignore
    rawPhaseLow.includes("restor") ||
    rawPhaseLow.includes("adonis");

  const isStandaloneUpscale =
    Boolean(etaKey?.startsWith("upscale_")) ||
    rawPhaseLow.includes("4×") ||
    rawPhaseLow.includes("4x");

  const isDetailRefinePhase =
    !isAdonisRestore &&
    (Boolean(etaKey?.startsWith("refine_details")) ||
      rawPhaseLow.includes("анализ детал") || // i18n-ignore
      rawPhaseLow.includes("проработка лица") || // i18n-ignore
      rawPhaseLow.includes("детализац") || // i18n-ignore
      rawPhaseLow.includes("сборка результата") || // i18n-ignore
      rawPhaseLow.includes("refining detail"));

  // Clean model names matching Studio UI
  const engineLabel = isAdonisRestore
    ? t("prompt.progress.engineAdonis")
    : isStandaloneUpscale
    ? isVideo
      ? t("prompt.progress.engineVideoUpscale")
      : t("prompt.progress.engineImageUpscale")
    : isDetailRefinePhase
    ? t("prompt.progress.engineDetailRefine")
    : isVideo
    ? "MiniMax H3"
    : isIdeogram46
    ? "Ideogram 4.6"
    : isQwen21
    ? "Qwen Image 2.1"
    : isMoss
    ? "MOSS PM"
    : "FLUX Klein 9B";

  const defaultImageBaseSteps = isMoss
    ? draftMode
      ? 12
      : imageTab === "txt2img"
      ? 25
      : 28
    : isIdeogram46
    ? expectedSteps ?? 12
    : isQwen21
    ? qwen21Steps
    : draftMode
    ? 4
    : expectedSteps ?? (imageTab === "ref2img" || imageTab === "charsheet" ? 6 : 4);

  const step = progress?.step ?? 0;
  const fallbackTotalSteps = isVideo
    ? draftMode
      ? 6
      : expectedSteps ?? 8
    : isQwen21 && isCharSheet
    ? csPanelCount * qwen21Steps
    : hiresFix && !isMoss && !isQwen21
    ? defaultImageBaseSteps + 4
    : defaultImageBaseSteps;
  const totalSteps =
    progress?.total_steps && progress.total_steps > 0
      ? progress.total_steps
      : fallbackTotalSteps;
  const rawPercent = progress?.percent ?? (step / Math.max(totalSteps, 1)) * 100;
  const percent = Math.min(100, Math.max(2, Math.round(rawPercent)));

  useEffect(() => {
    if (step <= 0) return;
    const t = Date.now();
    if (
      lastStepSeenRef.current &&
      (step < lastStepSeenRef.current.step ||
        (rawPhase !== lastStepSeenRef.current.phase && step === 1))
    ) {
      firstStepRef.current = { step, atMs: t };
      tailStartAtRef.current = null;
    } else if (!firstStepRef.current) {
      firstStepRef.current = { step, atMs: t };
    }
    lastStepSeenRef.current = { step, atMs: t, phase: rawPhase };
    if (step >= totalSteps && !tailStartAtRef.current) {
      tailStartAtRef.current = t;
    }
  }, [step, totalSteps, rawPhase]);

  // Detect stage flags cleanly (compatible with both new/EN and legacy/RU phase strings)
  const isFinalizingPhase =
    rawPhaseLow.includes("финальн") || // i18n-ignore
    rawPhaseLow.includes("сохранен") || // i18n-ignore
    rawPhaseLow.includes("сборка видео") || // i18n-ignore
    rawPhaseLow.includes("mp4") ||
    rawPhaseLow.includes("vae") ||
    rawPhaseLow.includes("декодиров") || // i18n-ignore
    rawPhaseLow.includes("finaliz") ||
    rawPhaseLow.includes("saving") ||
    rawPhaseLow.includes("decod") ||
    rawPhaseLow.includes("encod");

  const isStitchPhase = rawPhaseLow.includes("склейк") || rawPhaseLow.includes("stitch"); // i18n-ignore

  const isHiresStep =
    hiresFix && !isVideo && !isMoss && !isQwen21 && !isCharSheet && step > defaultImageBaseSteps;

  const isUpscalePhase =
    !isDetailRefinePhase &&
    (rawPhaseLow.includes("чёткост") || // i18n-ignore
      rawPhaseLow.includes("четкост") || // i18n-ignore
      rawPhaseLow.includes("улучшение") || // i18n-ignore
      rawPhaseLow.includes("масштабирован") || // i18n-ignore
      rawPhaseLow.includes("upscal") ||
      rawPhaseLow.includes("enhanc") ||
      progress?.node === "38" ||
      progress?.node === "34" ||
      progress?.node === "40" ||
      progress?.node === "41" ||
      isHiresStep);

  const isPrepPhase =
    step === 0 &&
    !isFinalizingPhase &&
    !isUpscalePhase &&
    !isStitchPhase &&
    (rawPhase === "" ||
      rawPhaseLow.includes("подготов") || // i18n-ignore
      rawPhaseLow.includes("анализ") || // i18n-ignore
      rawPhaseLow.includes("загрузк") || // i18n-ignore
      rawPhaseLow.includes("узла") || // i18n-ignore
      rawPhaseLow.includes("обработ") || // i18n-ignore
      rawPhaseLow.includes("prepar") ||
      rawPhaseLow.includes("analyz") ||
      rawPhaseLow.includes("load") ||
      rawPhaseLow.includes("encod"));

  // Compute Elapsed & Remaining time
  const elapsedMs = Math.max(0, nowMs - effectiveStartMs);
  const historical = etaKey ? getEtaStats(etaKey) : null;
  const defaultTailMs = isVideo ? (videoUpscaleLabel ? 18000 : 9000) : hiresFix ? 8000 : 2500;
  const tailEstMs = historical && historical.avgTailMs > 0 ? historical.avgTailMs : defaultTailMs;

  let liveStepMs = 0;
  if (firstStepRef.current && step > firstStepRef.current.step && lastStepSeenRef.current) {
    const deltaSteps = lastStepSeenRef.current.step - firstStepRef.current.step;
    const deltaMs = lastStepSeenRef.current.atMs - firstStepRef.current.atMs;
    if (deltaSteps > 0 && deltaMs > 200) {
      liveStepMs = deltaMs / deltaSteps;
    }
  } else if (historical && historical.avgStepMs > 0) {
    liveStepMs = historical.avgStepMs;
  }

  let etaValue = t("prompt.progress.etaCalculating");
  let etaSublabel = t("prompt.progress.etaLeft");
  if (isFinalizingPhase || isStitchPhase || step >= totalSteps) {
    const sinceTail = tailStartAtRef.current ? Math.max(0, nowMs - tailStartAtRef.current) : 0;
    const remTail = Math.max(2000, tailEstMs - sinceTail);
    etaValue = `~${formatDurationClock(remTail)}`;
    etaSublabel = t("prompt.progress.etaUntilDone");
  } else if (liveStepMs > 0) {
    const remainingSteps = Math.max(0, totalSteps - step);
    const stepAnchorMs = lastStepSeenRef.current?.atMs ?? nowMs;
    const sinceLastStep = step > 0 ? Math.max(0, nowMs - stepAnchorMs) : 0;
    const warmupRem =
      step === 0 && historical && historical.avgWarmupMs > 0
        ? Math.max(0, historical.avgWarmupMs - elapsedMs)
        : 0;
    const remMs = Math.max(
      1000,
      warmupRem + Math.max(0, remainingSteps * liveStepMs - sinceLastStep) + tailEstMs
    );
    etaValue = `~${formatDurationClock(remMs)}`;
  }

  // Human-friendly title (never exposes "Executing node N" or ComfyUI jargon)
  let stageTitle = isVideo
    ? t("prompt.progress.titleVideo")
    : isCharSheet
    ? t("prompt.progress.titleCharSheet")
    : t("prompt.progress.titleImage");

  if (isAdonisRestore) {
    stageTitle = rawPhase || t("prompt.progress.titleAdonisDefault");
  } else if (isDetailRefinePhase) {
    stageTitle = rawPhase || t("prompt.progress.titleDetailDefault");
  } else if (rawPhaseLow.includes("сохранен") || rawPhaseLow.includes("saving")) { // i18n-ignore
    stageTitle = t("prompt.progress.titleSaving");
  } else if (rawPhaseLow.includes("сборка видео") || rawPhaseLow.includes("mp4")) { // i18n-ignore
    stageTitle = t("prompt.progress.titleEncodingMp4");
  } else if (isStitchPhase) {
    stageTitle = t("prompt.progress.titleStitching");
  } else if (isFinalizingPhase) {
    stageTitle = t("prompt.progress.titleFinalizing");
  } else if (isUpscalePhase) {
    if (isVideo) {
      stageTitle = t("prompt.progress.titleVideoUpscale");
    } else if (rawPhaseLow.includes("4×") || rawPhaseLow.includes("4x")) {
      stageTitle = rawPhase;
    } else if (isHiresStep) {
      const hiresStep = step - defaultImageBaseSteps;
      const hiresTotal =
        totalSteps > defaultImageBaseSteps ? totalSteps - defaultImageBaseSteps : 4;
      stageTitle = t("prompt.progress.titleHiresStep", { step: hiresStep, total: hiresTotal });
    } else {
      stageTitle = t("prompt.progress.titleHiresDefault");
    }
  } else if (rawPhaseLow.includes("ракурс") || rawPhaseLow.includes("angle")) { // i18n-ignore
    stageTitle = rawPhase;
  } else if (rawPhaseLow.includes("базового портрета") || rawPhaseLow.includes("эталонного") || rawPhaseLow.includes("base portrait")) { // i18n-ignore
    stageTitle = t("prompt.progress.titleBasePortrait");
  } else if (rawPhaseLow.includes("анализ референс") || rawPhaseLow.includes("analyzing ref")) { // i18n-ignore
    stageTitle = t("prompt.progress.titleAnalyzingRefs");
  } else if (rawPhaseLow.includes("анализ запрос") || rawPhaseLow.includes("encoding prompt")) { // i18n-ignore
    stageTitle = t("prompt.progress.titleAnalyzingPrompt");
  } else if (isPrepPhase) {
    stageTitle = t("prompt.progress.titlePreparingModel");
  }

  // Clean subtitle: model + step counter (+ 2x badge if active)
  const stepSummary =
    step > 0
      ? t("prompt.progress.stepOf", { step: Math.min(step, totalSteps), total: totalSteps })
      : t("prompt.progress.loadingMemory");
  const extraTag =
    !isVideo && hiresFix
      ? t("prompt.progress.tagSharpness2x")
      : isVideo && videoUpscaleLabel
      ? videoUpscaleLabel
      : isCharSheet
      ? t("prompt.progress.tagAngles", { count: csPanelCount })
      : null;

  // Adaptive stepper: shown only for multi-stage workflows (detail refine, 2x upscale, character sheet, video)
  const showStepper = isDetailRefinePhase || isVideo || isCharSheet || hiresFix;
  let stages: StageItem[] = [];
  let activeStageIdx = 0;

  if (isDetailRefinePhase) {
    stages = [
      { id: "analyze", label: t("prompt.progress.stageAnalyze") },
      { id: "refine", label: t("prompt.progress.stageRefine") },
      { id: "stitch", label: t("prompt.progress.stageStitch") },
    ];
    if (rawPhaseLow.includes("сборка") || rawPhaseLow.includes("сохранен") || rawPhaseLow.includes("saving")) activeStageIdx = 2; // i18n-ignore
    else if (rawPhaseLow.includes("проработка") || rawPhaseLow.includes("детализац") || rawPhaseLow.includes("refin")) activeStageIdx = 1; // i18n-ignore
    else activeStageIdx = 0;
  } else if (isCharSheet) {
    stages = [
      { id: "prep", label: t("prompt.progress.stagePrep") },
      { id: "angles", label: t("prompt.progress.stageAngles") },
      { id: "stitch", label: t("prompt.progress.stageStitch") },
      { id: "save", label: t("prompt.progress.stageDone") },
    ];
    if (rawPhaseLow.includes("сохранен") || rawPhaseLow.includes("saving")) activeStageIdx = 3; // i18n-ignore
    else if (isStitchPhase || isFinalizingPhase) activeStageIdx = 2;
    else if (step > 0 || rawPhaseLow.includes("ракурс") || rawPhaseLow.includes("портрет") || rawPhaseLow.includes("angle") || rawPhaseLow.includes("portrait")) activeStageIdx = 1; // i18n-ignore
    else activeStageIdx = 0;
  } else if (isVideo) {
    stages = videoUpscaleLabel
      ? [
          { id: "prep", label: t("prompt.progress.stagePrep") },
          { id: "gen", label: t("prompt.progress.stageVideo") },
          { id: "up", label: t("prompt.progress.stageUpscale") },
          { id: "mp4", label: t("prompt.progress.stageMp4") },
        ]
      : [
          { id: "prep", label: t("prompt.progress.stagePrep") },
          { id: "gen", label: t("prompt.progress.stageVideo") },
          { id: "mp4", label: t("prompt.progress.stageMp4") },
        ];
    if (isFinalizingPhase) activeStageIdx = stages.length - 1;
    else if (isUpscalePhase && videoUpscaleLabel) activeStageIdx = 2;
    else if (step > 0) activeStageIdx = 1;
    else activeStageIdx = 0;
  } else if (hiresFix) {
    stages = [
      { id: "prep", label: t("prompt.progress.stagePrep") },
      { id: "gen", label: t("prompt.progress.stageGen") },
      { id: "up", label: t("prompt.progress.tagSharpness2x") },
      { id: "save", label: t("prompt.progress.stageDone") },
    ];
    if (rawPhaseLow.includes("сохранен") || rawPhaseLow.includes("saving")) activeStageIdx = 3; // i18n-ignore
    else if (isUpscalePhase || (isFinalizingPhase && step >= totalSteps)) activeStageIdx = 2;
    else if (step > 0) activeStageIdx = 1;
    else activeStageIdx = 0;
  }

  return (
    <div className="w-full max-w-lg mx-auto bg-brand-card border border-brand-border rounded-2xl p-6 shadow-2xl space-y-5 animate-in fade-in zoom-in-95 duration-200">
      {/* Header: Human Stage + Model + Percent */}
      <div className="flex items-start justify-between gap-4">
        <div className="space-y-1.5 min-w-0">
          <div className="flex items-center space-x-2.5">
            <span className="relative flex h-2.5 w-2.5 shrink-0">
              <span className="animate-ping absolute inline-flex h-full w-full rounded-full bg-brand-accent opacity-75" />
              <span className="relative inline-flex rounded-full h-2.5 w-2.5 bg-brand-accent" />
            </span>
            <h4 className="text-base font-extrabold text-white tracking-tight truncate">
              {stageTitle}
            </h4>
          </div>
          <div className="flex items-center flex-wrap gap-1.5 text-xs text-brand-muted">
            <span className="font-semibold text-white/85">{engineLabel}</span>
            <span>·</span>
            <span>{stepSummary}</span>
            {extraTag && (
              <>
                <span>·</span>
                <span className="text-brand-accent font-semibold">{extraTag}</span>
              </>
            )}
          </div>
        </div>

        <div className="text-right shrink-0">
          <span className="text-3xl font-black text-brand-accent font-mono tracking-tight leading-none">
            {percent}%
          </span>
        </div>
      </div>

      {/* Adaptive Stage Stepper (only for multi-stage flows: 2x, Character Sheet, Video) */}
      {showStepper && stages.length > 0 && (
        <div className="flex items-center justify-between gap-1.5">
          {stages.map((st, idx) => {
            const isDone = idx < activeStageIdx;
            const isCurrent = idx === activeStageIdx;
            return (
              <React.Fragment key={st.id}>
                <div
                  className={`flex items-center space-x-1.5 px-2.5 py-1 rounded-lg text-[11px] font-semibold border transition-colors ${
                    isCurrent
                      ? "bg-brand-accent/15 text-brand-accent border-brand-accent/50"
                      : isDone
                      ? "bg-brand-input/80 text-white/90 border-brand-border"
                      : "bg-brand-black/30 text-brand-muted/70 border-brand-border/50"
                  }`}
                >
                  {isDone ? (
                    <Check className="w-3 h-3 text-brand-accent shrink-0" />
                  ) : (
                    <span
                      className={`w-1.5 h-1.5 rounded-full shrink-0 ${
                        isCurrent ? "bg-brand-accent" : "bg-brand-muted/50"
                      }`}
                    />
                  )}
                  <span className="whitespace-nowrap">{st.label}</span>
                </div>
                {idx < stages.length - 1 && (
                  <div
                    className={`h-px flex-1 ${
                      isDone ? "bg-brand-accent/50" : "bg-brand-border/60"
                    }`}
                  />
                )}
              </React.Fragment>
            );
          })}
        </div>
      )}

      {/* Glowing Progress Track */}
      <div className="h-3.5 w-full bg-brand-black/90 rounded-full p-0.5 border border-brand-border/80 overflow-hidden shadow-inner relative">
        <div
          className="h-full bg-brand-accent rounded-full transition-all duration-300 relative shadow-[0_0_14px_rgb(var(--brand-accent)/0.6)]"
          style={{ width: `${percent}%` }}
        >
          <div className="absolute inset-0 bg-white/20 animate-pulse rounded-full" />
        </div>
      </div>

      {/* Prominent Elapsed / Remaining Time Cards */}
      <div className="grid grid-cols-2 gap-3">
        <div className="bg-brand-black/50 border border-brand-border/70 rounded-xl px-4 py-2.5 flex items-center justify-between">
          <div className="space-y-0.5">
            <div className="text-[10px] font-bold uppercase tracking-wider text-brand-muted">
              {t("prompt.progress.elapsed")}
            </div>
            <div className="text-lg font-mono font-bold text-white leading-tight">
              {formatDurationClock(elapsedMs)}
            </div>
          </div>
          <Clock className="w-4 h-4 text-brand-muted shrink-0" />
        </div>

        <div className="bg-brand-black/50 border border-brand-accent/35 rounded-xl px-4 py-2.5 flex items-center justify-between">
          <div className="space-y-0.5 min-w-0">
            <div className="text-[10px] font-bold uppercase tracking-wider text-brand-muted">
              {etaSublabel}
            </div>
            <div className="text-lg font-mono font-bold text-brand-accent leading-tight truncate">
              {etaValue}
            </div>
          </div>
          <Hourglass className="w-4 h-4 text-brand-accent shrink-0" />
        </div>
      </div>

      {/* Preview if available */}
      {progress?.preview && (
        <div className="flex justify-center pt-0.5">
          <div className="relative rounded-xl overflow-hidden border border-brand-border max-h-40 max-w-full bg-black">
            <img
              src={progress.preview}
              alt={t("prompt.progress.previewAlt")}
              className="max-h-40 object-contain rounded filter blur-[0.5px]"
            />
            <div className="absolute bottom-1.5 right-1.5 px-2 py-0.5 bg-black/75 backdrop-blur rounded text-[10px] font-semibold text-white/85">
              {t("prompt.progress.previewBadge")}
            </div>
          </div>
        </div>
      )}

      {/* Bottom Action */}
      <div className="pt-2 flex items-center justify-between border-t border-brand-border/60">
        <span className="text-xs text-brand-muted">
          {t("prompt.progress.cancelHint")}
        </span>

        <button
          onClick={handleCancelClick}
          disabled={cancelLoading || isCancelling}
          className="flex items-center space-x-1.5 px-4 py-2 bg-brand-input hover:bg-rose-950/40 text-rose-300 hover:text-rose-200 border border-brand-border hover:border-rose-700/60 rounded-lg text-xs font-semibold transition-all cursor-pointer disabled:opacity-50"
          title={t("prompt.progress.cancelTitle")}
        >
          {cancelLoading || isCancelling ? (
            <>
              <Loader2 className="w-3.5 h-3.5 animate-spin" />
              <span>{t("prompt.progress.cancelling")}</span>
            </>
          ) : (
            <>
              <Square className="w-3.5 h-3.5 fill-current" />
              <span>{t("prompt.progress.cancel")}</span>
            </>
          )}
        </button>
      </div>
    </div>
  );
};
