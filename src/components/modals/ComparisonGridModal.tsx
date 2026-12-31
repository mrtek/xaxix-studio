import React, { useEffect, useMemo, useRef, useState } from "react";
import {
  CheckCircle2,
  FolderOpen,
  Image as ImageIcon,
  LayoutGrid,
  Loader2,
  Play,
  Square,
  X,
} from "lucide-react";
import type { PromptState } from "../../types/prompt";
import {
  convertFileSrc,
  generateImage,
  interruptGeneration,
  onGenerationComplete,
  onGenerationError,
  saveComparisonGridPng,
} from "../../utils/tauri";
import { resolveImageDimensions } from "../../types/prompt";
import { useI18n } from "../../i18n";

type AxisXKind = "models" | "steps" | "seeds" | "lora_weight";
type AxisYKind = "none" | "seeds_2" | "seeds_3" | "steps_2";

interface GridAxisOption {
  label: string;
  engine?: string;
  steps?: number;
  seedOffset?: number;
  loraWeight?: number;
}

interface GridCell {
  row: number;
  col: number;
  rowLabel: string;
  colLabel: string;
  engine: string;
  steps: number;
  seed: number;
  loraWeight?: number;
  status: "pending" | "running" | "done" | "error" | "cancelled";
  outputPath?: string;
  elapsedSec?: number;
  error?: string;
}

export interface ComparisonGridModalProps {
  isOpen: boolean;
  onClose: () => void;
  workspacePath: string;
  promptState: PromptState;
  installedEngines: Array<{ id: string; label: string }>;
  onRegisterGridJobId: (jobId: string) => void;
  onUnregisterGridJobId: (jobId: string) => void;
  onOpenInExplorer?: (path: string) => void;
  onAddLog?: (msg: string, level?: "info" | "warn" | "error") => void;
}

const STEP_PRESETS = [4, 8, 12, 20];
const LORA_WEIGHT_PRESETS = [0.4, 0.7, 1.0, 1.2];

async function loadImageClean(path: string): Promise<HTMLImageElement> {
  const url = convertFileSrc(path);
  let objectUrl: string | null = null;
  try {
    const res = await fetch(url);
    if (res.ok) {
      const blob = await res.blob();
      objectUrl = URL.createObjectURL(blob);
    }
  } catch {
    // fallback below
  }
  return new Promise((resolve, reject) => {
    const img = new Image();
    img.crossOrigin = "anonymous";
    img.onload = () => {
      if (objectUrl) {
        // Keep alive briefly? Caller draws immediately, revoke on cleanup
        (img as HTMLImageElement & { __objUrl?: string }).__objUrl = objectUrl;
      }
      resolve(img);
    };
    img.onerror = (err) => {
      if (objectUrl) URL.revokeObjectURL(objectUrl);
      reject(err);
    };
    img.src = objectUrl || url;
  });
}

export const ComparisonGridModal: React.FC<ComparisonGridModalProps> = ({
  isOpen,
  onClose,
  workspacePath,
  promptState,
  installedEngines,
  onRegisterGridJobId,
  onUnregisterGridJobId,
  onOpenInExplorer,
  onAddLog,
}) => {
  const { t } = useI18n();
  const [axisX, setAxisX] = useState<AxisXKind>("models");
  const [axisY, setAxisY] = useState<AxisYKind>("none");
  const [selectedEngines, setSelectedEngines] = useState<string[]>(() =>
    installedEngines.slice(0, 3).map((e) => e.id)
  );
  const [selectedSteps, setSelectedSteps] = useState<number[]>([8, 12, 20]);
  const [selectedWeights, setSelectedWeights] = useState<number[]>([0.4, 0.7, 1.0]);
  const [baseSeed, setBaseSeed] = useState<number>(() =>
    promptState.randomSeed ? Math.floor(100000 + Math.random() * 899999) : promptState.seed
  );

  const [cells, setCells] = useState<GridCell[]>([]);
  const [isRunning, setIsRunning] = useState(false);
  const [isExporting, setIsExporting] = useState(false);
  const [savedGridPath, setSavedGridPath] = useState<string | null>(null);
  const [statusError, setStatusError] = useState<string | null>(null);

  const cancelRef = useRef(false);
  const activeJobIdRef = useRef<string | null>(null);

  useEffect(() => {
    if (isOpen) {
      setSelectedEngines((prev) => {
        const valid = prev.filter((id) => installedEngines.some((e) => e.id === id));
        if (valid.length >= 2) return valid;
        return installedEngines.slice(0, Math.min(3, installedEngines.length)).map((e) => e.id);
      });
      setBaseSeed(
        promptState.randomSeed ? Math.floor(100000 + Math.random() * 899999) : promptState.seed
      );
      setSavedGridPath(null);
      setStatusError(null);
    }
  }, [isOpen, installedEngines, promptState.randomSeed, promptState.seed]);

  const firstLora = promptState.loras[0];

  const colOptions: GridAxisOption[] = useMemo(() => {
    if (axisX === "models") {
      return installedEngines
        .filter((e) => selectedEngines.includes(e.id))
        .slice(0, 4)
        .map((e) => ({ label: e.label, engine: e.id }));
    }
    if (axisX === "steps") {
      return selectedSteps
        .slice(0, 4)
        .map((s) => ({ label: t("modals.comparisonGrid.stepsSuffix", { steps: s }), steps: s }));
    }
    if (axisX === "lora_weight") {
      return selectedWeights
        .slice(0, 4)
        .map((w) => ({ label: `LoRA ${w.toFixed(1)}`, loraWeight: w }));
    }
    return [0, 1, 2, 3].map((off) => ({
      label: `Seed ${baseSeed + off}`,
      seedOffset: off,
    }));
  }, [axisX, installedEngines, selectedEngines, selectedSteps, selectedWeights, baseSeed, t]);

  const rowOptions: GridAxisOption[] = useMemo(() => {
    if (axisY === "seeds_2") {
      return [0, 1].map((off) => ({ label: `Seed +${off}`, seedOffset: off }));
    }
    if (axisY === "seeds_3") {
      return [0, 1, 2].map((off) => ({ label: `Seed +${off}`, seedOffset: off }));
    }
    if (axisY === "steps_2") {
      return [
        { label: t("modals.comparisonGrid.stepsSuffix", { steps: 8 }), steps: 8 },
        { label: t("modals.comparisonGrid.stepsSuffix", { steps: 16 }), steps: 16 },
      ];
    }
    return [{ label: "—" }];
  }, [axisY, t]);

  const totalCells = colOptions.length * rowOptions.length;
  const promptText = (promptState.promptEn || promptState.userPrompt || "").trim();

  const toggleEngine = (id: string) => {
    setSelectedEngines((prev) =>
      prev.includes(id) ? prev.filter((x) => x !== id) : [...prev, id].slice(0, 4)
    );
  };

  const toggleStep = (s: number) => {
    setSelectedSteps((prev) =>
      prev.includes(s) ? prev.filter((x) => x !== s) : [...prev, s].sort((a, b) => a - b).slice(0, 4)
    );
  };

  const toggleWeight = (w: number) => {
    setSelectedWeights((prev) =>
      prev.includes(w) ? prev.filter((x) => x !== w) : [...prev, w].sort((a, b) => a - b).slice(0, 4)
    );
  };

  const runGrid = async () => {
    if (!promptText) {
      setStatusError(t("modals.comparisonGrid.errNoPrompt"));
      return;
    }
    if (totalCells === 0 || totalCells > 12) {
      setStatusError(t("modals.comparisonGrid.errCellCount"));
      return;
    }
    if (axisX === "lora_weight" && !firstLora) {
      setStatusError(t("modals.comparisonGrid.errNoLora"));
      return;
    }

    setStatusError(null);
    setSavedGridPath(null);
    cancelRef.current = false;
    setIsRunning(true);

    const dims = resolveImageDimensions(promptState);
    const defaultEngine = promptState.imageBaseModel || "flux2_klein_9b";
    const defaultSteps = promptState.steps || 12;

    const planned: GridCell[] = [];
    rowOptions.forEach((rOpt, rIdx) => {
      colOptions.forEach((cOpt, cIdx) => {
        planned.push({
          row: rIdx,
          col: cIdx,
          rowLabel: rOpt.label,
          colLabel: cOpt.label,
          engine: cOpt.engine ?? rOpt.engine ?? defaultEngine,
          steps: cOpt.steps ?? rOpt.steps ?? defaultSteps,
          seed: baseSeed + (cOpt.seedOffset ?? 0) + (rOpt.seedOffset ?? 0) * 100,
          loraWeight: cOpt.loraWeight,
          status: "pending",
        });
      });
    });
    setCells(planned);

    for (let i = 0; i < planned.length; i++) {
      if (cancelRef.current) {
        setCells((prev) =>
          prev.map((cell, idx) =>
            idx >= i && cell.status === "pending" ? { ...cell, status: "cancelled" } : cell
          )
        );
        break;
      }

      const cell = planned[i];
      setCells((prev) => prev.map((c, idx) => (idx === i ? { ...c, status: "running" } : c)));
      const t0 = performance.now();

      try {
        const loras = (
          cell.loraWeight !== undefined && promptState.loras.length > 0
            ? promptState.loras.map((l, li) =>
                li === 0 ? { ...l, weight: cell.loraWeight! } : l
              )
            : promptState.loras
        ).map((l) => ({
          name: l.name,
          weight: l.weight,
          on: true,
        }));

        let unlistenComplete: (() => void) | undefined;
        let unlistenError: (() => void) | undefined;
        let jobId: string | null = null;

        try {
          const donePromise = new Promise<string>((resolve, reject) => {
            void onGenerationComplete((ev) => {
              if (!jobId || ev.job_id !== jobId) return;
              resolve(ev.output_path || "");
            }).then((fn) => {
              unlistenComplete = fn;
            });
            void onGenerationError((ev) => {
              if (!jobId || ev.job_id !== jobId) return;
              reject(new Error(ev.error || t("modals.comparisonGrid.cellErrorDefault")));
            }).then((fn) => {
              unlistenError = fn;
            });
          });

          jobId = await generateImage({
            workspace_path: workspacePath,
            mode: "txt2img",
            prompt: promptText,
            user_prompt: promptState.userPrompt,
            prompt_ru: promptState.promptRu,
            negative_prompt: promptState.negativePrompt || null,
            draft_mode: promptState.draftMode,
            width: dims.width,
            height: dims.height,
            steps: cell.steps,
            seed: cell.seed,
            hires_fix: false,
            selected_loras: loras,
            image_engine: cell.engine,
          });
          activeJobIdRef.current = jobId;
          onRegisterGridJobId(jobId);

          const outPath = await donePromise;
          const elapsedSec = (performance.now() - t0) / 1000;
          setCells((prev) =>
            prev.map((c, idx) =>
              idx === i
                ? {
                    ...c,
                    status: "done",
                    outputPath: outPath,
                    elapsedSec: Number(elapsedSec.toFixed(1)),
                  }
                : c
            )
          );
        } finally {
          if (jobId) onUnregisterGridJobId(jobId);
          activeJobIdRef.current = null;
          if (unlistenComplete) unlistenComplete();
          if (unlistenError) unlistenError();
        }
      } catch (err) {
        setCells((prev) =>
          prev.map((c, idx) =>
            idx === i
              ? {
                  ...c,
                  status: cancelRef.current ? "cancelled" : "error",
                  error: String(err),
                }
              : c
          )
        );
      }
    }

    setIsRunning(false);
    onAddLog?.(t("modals.comparisonGrid.logDone"), "info");
  };

  const handleCancel = () => {
    cancelRef.current = true;
    void interruptGeneration();
  };

  const doneCount = cells.filter((c) => c.status === "done" && c.outputPath).length;

  const handleExportPng = async () => {
    if (doneCount === 0 || isExporting) return;
    setIsExporting(true);
    setStatusError(null);
    const createdObjUrls: string[] = [];

    try {
      const cols = Math.max(1, colOptions.length);
      const rows = Math.max(1, rowOptions.length);
      const hasRowHeaders = rowOptions.length > 1;
      const cellW = 512;
      const cellH = 512;
      const gap = 16;
      const pad = 24;
      const titleH = 72;
      const colHeaderH = 34;
      const rowHeaderW = hasRowHeaders ? 120 : 0;

      const canvas = document.createElement("canvas");
      canvas.width = pad * 2 + rowHeaderW + cols * cellW + (cols - 1) * gap;
      canvas.height = pad * 2 + titleH + colHeaderH + rows * cellH + (rows - 1) * gap;
      const ctx = canvas.getContext("2d");
      if (!ctx) throw new Error(t("modals.comparisonGrid.errNoCanvasCtx"));

      ctx.fillStyle = "#0B0B0B";
      ctx.fillRect(0, 0, canvas.width, canvas.height);

      // Header
      ctx.fillStyle = "#FFA31A";
      ctx.font = "bold 20px sans-serif";
      ctx.fillText(t("modals.comparisonGrid.canvasTitle"), pad, pad + 24);
      ctx.fillStyle = "#CCCCCC";
      ctx.font = "14px sans-serif";
      const shortPrompt =
        promptText.length > 110 ? `${promptText.slice(0, 110)}…` : promptText;
      ctx.fillText(shortPrompt, pad, pad + 50);

      // Column headers
      ctx.fillStyle = "#FFFFFF";
      ctx.font = "bold 15px sans-serif";
      ctx.textAlign = "center";
      colOptions.forEach((opt, cIdx) => {
        const cx = pad + rowHeaderW + cIdx * (cellW + gap) + cellW / 2;
        ctx.fillText(opt.label, cx, pad + titleH + 22);
      });

      // Row headers & cells
      for (const cell of cells) {
        const x = pad + rowHeaderW + cell.col * (cellW + gap);
        const y = pad + titleH + colHeaderH + cell.row * (cellH + gap);

        if (hasRowHeaders && cell.col === 0) {
          ctx.fillStyle = "#FFA31A";
          ctx.font = "bold 14px sans-serif";
          ctx.textAlign = "left";
          ctx.fillText(cell.rowLabel, pad, y + cellH / 2);
        }

        ctx.fillStyle = "#1B1B1B";
        ctx.fillRect(x, y, cellW, cellH);

        if (cell.status === "done" && cell.outputPath) {
          const img = await loadImageClean(cell.outputPath);
          const maybeUrl = (img as HTMLImageElement & { __objUrl?: string }).__objUrl;
          if (maybeUrl) createdObjUrls.push(maybeUrl);

          const scale = Math.min(cellW / img.naturalWidth, cellH / img.naturalHeight);
          const dw = img.naturalWidth * scale;
          const dh = img.naturalHeight * scale;
          ctx.drawImage(img, x + (cellW - dw) / 2, y + (cellH - dh) / 2, dw, dh);

          // Badge
          const badge = `seed ${cell.seed}${cell.elapsedSec ? ` · ${cell.elapsedSec}s` : ""}`;
          ctx.fillStyle = "rgba(0,0,0,0.72)";
          ctx.fillRect(x + 8, y + cellH - 28, Math.min(cellW - 16, badge.length * 8 + 16), 22);
          ctx.fillStyle = "#FFA31A";
          ctx.font = "12px monospace";
          ctx.textAlign = "left";
          ctx.fillText(badge, x + 14, y + cellH - 13);
        } else {
          ctx.fillStyle = "#777777";
          ctx.font = "14px sans-serif";
          ctx.textAlign = "center";
          ctx.fillText(
            cell.status === "error"
              ? t("modals.comparisonGrid.statusError")
              : t("modals.comparisonGrid.statusCancelled"),
            x + cellW / 2,
            y + cellH / 2
          );
        }
      }

      const blob = await new Promise<Blob | null>((resolve) =>
        canvas.toBlob((b) => resolve(b), "image/png")
      );
      if (!blob) throw new Error(t("modals.comparisonGrid.errPngBlob"));

      const bytes = new Uint8Array(await blob.arrayBuffer());
      const ts = new Date().toISOString().replace(/[:.]/g, "-").slice(0, 19);
      const savedPath = await saveComparisonGridPng(
        workspacePath,
        `XAXiX_Grid_${ts}.png`,
        bytes
      );
      setSavedGridPath(savedPath);
      onAddLog?.(t("modals.comparisonGrid.logSaved", { path: savedPath }), "info");
    } catch (err) {
      setStatusError(t("modals.comparisonGrid.errExportPrefix", { err: String(err) }));
    } finally {
      createdObjUrls.forEach((u) => URL.revokeObjectURL(u));
      setIsExporting(false);
    }
  };

  useEffect(() => {
    if (!isOpen) return;
    const onKeyDown = (e: KeyboardEvent) => {
      if (e.key === "Escape" && !isRunning) {
        onClose();
      }
    };
    window.addEventListener("keydown", onKeyDown);
    return () => window.removeEventListener("keydown", onKeyDown);
  }, [isOpen, isRunning, onClose]);

  if (!isOpen) return null;

  return (
    <div
      role="dialog"
      aria-modal="true"
      aria-label={t("modals.comparisonGrid.ariaLabel")}
      className="fixed inset-0 z-[60] flex items-center justify-center bg-black/80 backdrop-blur-sm p-4"
      onClick={() => {
        if (!isRunning) onClose();
      }}
    >
      <div
        className="w-full max-w-6xl max-h-[92vh] flex flex-col rounded-2xl border border-brand-border bg-brand-card shadow-2xl overflow-hidden"
        onClick={(e) => e.stopPropagation()}
      >
        {/* Header */}
        <div className="flex items-center justify-between px-4 py-3 border-b border-brand-border bg-brand-black/60 shrink-0">
          <div className="flex items-center gap-2">
            <LayoutGrid className="w-5 h-5 text-brand-accent" />
            <div>
              <h2 className="text-sm font-extrabold text-white">
                {t("modals.comparisonGrid.title")}
              </h2>
              <p className="text-[11px] text-brand-muted truncate max-w-xl">
                {promptText || t("modals.comparisonGrid.noPrompt")}
              </p>
            </div>
          </div>
          <button
            type="button"
            onClick={onClose}
            aria-label={t("common.close")}
            title={t("common.close")}
            className="p-1.5 rounded-lg text-brand-muted hover:text-white hover:bg-brand-input cursor-pointer"
          >
            <X className="w-4 h-4" />
          </button>
        </div>

        {/* Axis controls */}
        <div className="px-4 py-3 border-b border-brand-border bg-brand-black/30 space-y-2.5 shrink-0">
          <div className="flex flex-wrap items-center gap-3 text-xs">
            <label className="flex items-center gap-1.5 text-brand-muted">
              <span className="font-bold text-white">{t("modals.comparisonGrid.axisX")}</span>
              <select
                value={axisX}
                disabled={isRunning}
                onChange={(e) => setAxisX(e.target.value as AxisXKind)}
                className="px-2 py-1 rounded bg-brand-input border border-brand-border text-white"
              >
                <option value="models">{t("modals.comparisonGrid.optModels")}</option>
                <option value="steps">{t("modals.comparisonGrid.optSteps")}</option>
                <option value="seeds">{t("modals.comparisonGrid.optSeeds4")}</option>
                <option value="lora_weight">{t("modals.comparisonGrid.optLoraWeight")}</option>
              </select>
            </label>

            <label className="flex items-center gap-1.5 text-brand-muted">
              <span className="font-bold text-white">{t("modals.comparisonGrid.axisY")}</span>
              <select
                value={axisY}
                disabled={isRunning}
                onChange={(e) => setAxisY(e.target.value as AxisYKind)}
                className="px-2 py-1 rounded bg-brand-input border border-brand-border text-white"
              >
                <option value="none">{t("modals.comparisonGrid.optNone")}</option>
                <option value="seeds_2">{t("modals.comparisonGrid.optSeeds2")}</option>
                <option value="seeds_3">{t("modals.comparisonGrid.optSeeds3")}</option>
                <option value="steps_2">{t("modals.comparisonGrid.optSteps2")}</option>
              </select>
            </label>

            <label className="flex items-center gap-1.5 text-brand-muted">
              <span>{t("modals.comparisonGrid.baseSeed")}</span>
              <input
                type="number"
                value={baseSeed}
                disabled={isRunning}
                onChange={(e) => setBaseSeed(Number(e.target.value) || 0)}
                className="w-24 px-2 py-1 rounded bg-brand-input border border-brand-border text-white font-mono text-[11px]"
              />
            </label>

            <span className="ml-auto text-[11px] font-mono text-brand-accent font-bold">
              {t("modals.comparisonGrid.totalCells", { count: totalCells })}
            </span>
          </div>

          {axisX === "models" && (
            <div className="flex flex-wrap items-center gap-2 text-xs">
              {installedEngines.map((eng) => {
                const active = selectedEngines.includes(eng.id);
                return (
                  <button
                    key={eng.id}
                    type="button"
                    disabled={isRunning}
                    onClick={() => toggleEngine(eng.id)}
                    className={`px-2.5 py-1 rounded-md border font-semibold cursor-pointer ${
                      active
                        ? "bg-brand-accent/20 border-brand-accent text-brand-accent"
                        : "bg-brand-input border-brand-border text-brand-muted hover:text-white"
                    }`}
                  >
                    {eng.label}
                  </button>
                );
              })}
            </div>
          )}

          {axisX === "steps" && (
            <div className="flex flex-wrap items-center gap-2 text-xs">
              {STEP_PRESETS.map((s) => {
                const active = selectedSteps.includes(s);
                return (
                  <button
                    key={s}
                    type="button"
                    disabled={isRunning}
                    onClick={() => toggleStep(s)}
                    className={`px-2.5 py-1 rounded-md border font-semibold cursor-pointer ${
                      active
                        ? "bg-brand-accent/20 border-brand-accent text-brand-accent"
                        : "bg-brand-input border-brand-border text-brand-muted hover:text-white"
                    }`}
                  >
                    {t("modals.comparisonGrid.stepsSuffix", { steps: s })}
                  </button>
                );
              })}
            </div>
          )}

          {axisX === "lora_weight" && (
            <div className="flex flex-wrap items-center gap-2 text-xs">
              <span className="text-brand-muted">
                {firstLora
                  ? t("modals.comparisonGrid.loraSelected", { name: firstLora.name })
                  : t("modals.comparisonGrid.loraNone")}
              </span>
              {LORA_WEIGHT_PRESETS.map((w) => {
                const active = selectedWeights.includes(w);
                return (
                  <button
                    key={w}
                    type="button"
                    disabled={isRunning}
                    onClick={() => toggleWeight(w)}
                    className={`px-2.5 py-1 rounded-md border font-semibold cursor-pointer ${
                      active
                        ? "bg-brand-accent/20 border-brand-accent text-brand-accent"
                        : "bg-brand-input border-brand-border text-brand-muted hover:text-white"
                    }`}
                  >
                    {w.toFixed(1)}
                  </button>
                );
              })}
            </div>
          )}
        </div>

        {/* Grid preview */}
        <div className="flex-1 min-h-0 overflow-auto p-4 bg-brand-black/50">
          {statusError && (
            <div className="mb-3 px-3 py-2 rounded-lg bg-rose-500/15 border border-rose-500/40 text-xs text-rose-200">
              {statusError}
            </div>
          )}

          {cells.length === 0 ? (
            <div className="h-64 flex flex-col items-center justify-center text-brand-muted text-xs gap-2 border border-dashed border-brand-border rounded-xl">
              <LayoutGrid className="w-8 h-8 opacity-40" />
              <span>{t("modals.comparisonGrid.emptyHint")}</span>
            </div>
          ) : (
            <div
              className="grid gap-3"
              style={{
                gridTemplateColumns: `${
                  rowOptions.length > 1 ? "96px " : ""
                }repeat(${Math.max(1, colOptions.length)}, minmax(160px, 1fr))`,
              }}
            >
              {rowOptions.length > 1 && <div />}
              {colOptions.map((c, ci) => (
                <div
                  key={ci}
                  className="text-center text-xs font-bold text-white pb-1 border-b border-brand-border"
                >
                  {c.label}
                </div>
              ))}

              {rowOptions.map((r, ri) => (
                <React.Fragment key={ri}>
                  {rowOptions.length > 1 && (
                    <div className="flex items-center text-xs font-bold text-brand-accent">
                      {r.label}
                    </div>
                  )}
                  {colOptions.map((_, ci) => {
                    const cell = cells.find((x) => x.row === ri && x.col === ci);
                    if (!cell) return <div key={ci} />;
                    return (
                      <div
                        key={ci}
                        className="rounded-xl border border-brand-border bg-brand-card overflow-hidden flex flex-col"
                      >
                        <div className="aspect-square bg-brand-black flex items-center justify-center relative">
                          {cell.status === "done" && cell.outputPath ? (
                            <img
                              src={convertFileSrc(cell.outputPath)}
                              alt={`${cell.colLabel} ${cell.rowLabel}`}
                              className="w-full h-full object-contain"
                            />
                          ) : cell.status === "running" ? (
                            <div className="flex flex-col items-center gap-1.5 text-brand-accent text-xs">
                              <Loader2 className="w-6 h-6 animate-spin" />
                              <span>{t("modals.comparisonGrid.statusRunning")}</span>
                            </div>
                          ) : cell.status === "error" ? (
                            <span className="text-rose-400 text-[11px] px-2 text-center">
                              {cell.error || t("modals.comparisonGrid.statusError")}
                            </span>
                          ) : cell.status === "cancelled" ? (
                            <span className="text-brand-muted text-xs">
                              {t("modals.comparisonGrid.statusCancelled")}
                            </span>
                          ) : (
                            <span className="text-brand-muted text-xs">
                              {t("modals.comparisonGrid.statusPending")}
                            </span>
                          )}
                        </div>
                        <div className="px-2 py-1 text-[10px] font-mono text-brand-muted flex items-center justify-between border-t border-brand-border/60">
                          <span>seed {cell.seed}</span>
                          <span>
                            {cell.elapsedSec
                              ? `${cell.elapsedSec}s`
                              : t("modals.comparisonGrid.stepsShort", { steps: cell.steps })}
                          </span>
                        </div>
                      </div>
                    );
                  })}
                </React.Fragment>
              ))}
            </div>
          )}
        </div>

        {/* Footer */}
        <div className="flex flex-wrap items-center justify-between gap-2 px-4 py-3 border-t border-brand-border bg-brand-black/60 shrink-0">
          <div className="flex items-center gap-2 text-xs text-brand-muted min-w-0">
            {savedGridPath && (
              <>
                <CheckCircle2 className="w-4 h-4 text-emerald-400 shrink-0" />
                <span className="truncate font-mono text-[11px] text-white">
                  {savedGridPath}
                </span>
                {onOpenInExplorer && (
                  <button
                    type="button"
                    onClick={() => onOpenInExplorer(savedGridPath)}
                    className="px-2 py-1 rounded bg-brand-input hover:bg-brand-border text-brand-accent text-[11px] font-semibold flex items-center gap-1 cursor-pointer shrink-0"
                  >
                    <FolderOpen className="w-3.5 h-3.5" />
                    <span>{t("modals.comparisonGrid.open")}</span>
                  </button>
                )}
              </>
            )}
          </div>

          <div className="flex items-center gap-2">
            <button
              type="button"
              disabled={doneCount === 0 || isExporting || isRunning}
              onClick={() => void handleExportPng()}
              className="px-3 py-2 rounded-lg bg-brand-input hover:bg-brand-border border border-brand-border text-white text-xs font-bold flex items-center gap-1.5 disabled:opacity-45 cursor-pointer"
            >
              {isExporting ? (
                <Loader2 className="w-3.5 h-3.5 animate-spin" />
              ) : (
                <ImageIcon className="w-3.5 h-3.5 text-brand-accent" />
              )}
              <span>{t("modals.comparisonGrid.savePng")}</span>
            </button>

            {isRunning ? (
              <button
                type="button"
                onClick={handleCancel}
                className="px-4 py-2 rounded-lg bg-rose-600 hover:bg-rose-500 text-white text-xs font-extrabold flex items-center gap-1.5 cursor-pointer"
              >
                <Square className="w-3.5 h-3.5" />
                <span>{t("modals.comparisonGrid.cancel")}</span>
              </button>
            ) : (
              <button
                type="button"
                disabled={totalCells === 0 || totalCells > 12}
                onClick={() => void runGrid()}
                className="px-4 py-2 rounded-lg bg-brand-accent hover:bg-brand-accent-hover text-black text-xs font-extrabold flex items-center gap-1.5 disabled:opacity-45 cursor-pointer"
              >
                <Play className="w-3.5 h-3.5" />
                <span>{t("modals.comparisonGrid.runGrid", { count: totalCells })}</span>
              </button>
            )}
          </div>
        </div>
      </div>
    </div>
  );
};
