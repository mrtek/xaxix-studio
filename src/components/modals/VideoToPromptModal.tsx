import React, { useEffect, useState } from "react";
import {
  X,
  Film,
  Upload,
  FolderOpen,
  Sparkles,
  Loader2,
  Mic,
  Download,
  CheckCircle2,
  AlertCircle,
  UserMinus,
  Scissors,
  Copy,
  Check,
} from "lucide-react";
import {
  convertFileSrc,
  downloadSingleComponent,
  extractPromptFromVideo,
  isTauri,
  pickVideoFile,
  VideoToPromptResult,
} from "../../utils/tauri";
import { AssetPickerModal } from "./AssetPickerModal";
import { useI18n } from "../../i18n";

export interface VideoToPromptModalProps {
  open: boolean;
  workspacePath: string;
  isWhisperInstalled: boolean;
  onWhisperInstalledChange?: (installed: boolean) => void;
  onApplyPrompt: (promptText: string) => void;
  onNotify?: (message: string, level?: "info" | "error") => void;
  onClose: () => void;
}

function getFileName(path: string): string {
  const parts = path.replace(/\\/g, "/").split("/");
  return parts[parts.length - 1] || path;
}

export const VideoToPromptModal: React.FC<VideoToPromptModalProps> = ({
  open,
  workspacePath,
  isWhisperInstalled,
  onWhisperInstalledChange,
  onApplyPrompt,
  onNotify,
  onClose,
}) => {
  const { t } = useI18n();
  const [videoPath, setVideoPath] = useState<string>("");
  const [videoDuration, setVideoDuration] = useState<number>(0);
  const [clipMode, setClipMode] = useState<"fit_15s" | "window">("fit_15s");
  const [startSec, setStartSec] = useState<number>(0);
  const [durationSec, setDurationSec] = useState<number>(10);
  const [outputFormat, setOutputFormat] = useState<"ru_prompt" | "minimax_h3">("ru_prompt");
  const [omitCharacter, setOmitCharacter] = useState<boolean>(false);
  const [transcribeAudio, setTranscribeAudio] = useState<boolean>(false);

  const [isAnalyzing, setIsAnalyzing] = useState<boolean>(false);
  const [error, setError] = useState<string | null>(null);
  const [result, setResult] = useState<VideoToPromptResult | null>(null);
  const [editedPrompt, setEditedPrompt] = useState<string>("");
  const [copied, setCopied] = useState<boolean>(false);

  const [showGalleryPicker, setShowGalleryPicker] = useState<boolean>(false);
  const [isDownloadingWhisper, setIsDownloadingWhisper] = useState<boolean>(false);
  const [whisperProgress, setWhisperProgress] = useState<number>(0);
  const [whisperStatusMsg, setWhisperStatusMsg] = useState<string>("");

  // Close modal on Escape when not actively analyzing/downloading
  useEffect(() => {
    if (!open) return;
    const onKeyDown = (e: KeyboardEvent) => {
      if (e.key === "Escape" && !isAnalyzing && !isDownloadingWhisper) {
        onClose();
      }
    };
    window.addEventListener("keydown", onKeyDown);
    return () => window.removeEventListener("keydown", onKeyDown);
  }, [open, isAnalyzing, isDownloadingWhisper, onClose]);

  // Auto-enable speech toggle once Whisper is installed if user hasn't touched it yet
  useEffect(() => {
    if (isWhisperInstalled && open && !result) {
      setTranscribeAudio(true);
    }
  }, [isWhisperInstalled, open, result]);

  // Listen to download progress while installing Whisper in 1 click
  useEffect(() => {
    if (!isDownloadingWhisper || !isTauri()) return;
    let disposed = false;
    let unlisten: (() => void) | null = null;
    import("@tauri-apps/api/event").then(({ listen }) => {
      listen<{ total_progress?: number; message?: string }>("install-progress", (ev) => {
        if (disposed) return;
        if (typeof ev.payload?.total_progress === "number") {
          setWhisperProgress(Math.round(ev.payload.total_progress));
        }
        if (ev.payload?.message) {
          setWhisperStatusMsg(ev.payload.message);
        }
      }).then((fn) => {
        if (disposed) fn();
        else unlisten = fn;
      });
    });
    return () => {
      disposed = true;
      unlisten?.();
    };
  }, [isDownloadingWhisper]);

  if (!open) return null;

  const handleSelectVideo = (path: string) => {
    setVideoPath(path);
    setVideoDuration(0);
    setStartSec(0);
    setDurationSec(10);
    setResult(null);
    setEditedPrompt("");
    setError(null);
  };

  const handlePickFromDisk = async () => {
    const picked = await pickVideoFile();
    if (picked) handleSelectVideo(picked);
  };

  const handleInstallWhisper = async () => {
    if (isDownloadingWhisper) return;
    setError(null);
    setIsDownloadingWhisper(true);
    setWhisperProgress(2);
    setWhisperStatusMsg(t("video.videoToPrompt.whisperStatusInit"));
    try {
      await downloadSingleComponent(workspacePath, "whisper_speech");
      onWhisperInstalledChange?.(true);
      setTranscribeAudio(true);
      onNotify?.(t("video.videoToPrompt.whisperInstalledNotify"), "info");
    } catch (err) {
      const msg = err instanceof Error ? err.message : String(err);
      setError(t("video.videoToPrompt.whisperErr", { err: msg }));
      onNotify?.(t("video.videoToPrompt.whisperErrNotify", { err: msg }), "error");
    } finally {
      setIsDownloadingWhisper(false);
    }
  };

  const handleAnalyze = async () => {
    if (!videoPath || isAnalyzing) return;
    setIsAnalyzing(true);
    setError(null);
    setResult(null);
    onNotify?.(t("video.videoToPrompt.notifyAnalyzing"), "info");
    try {
      const res = await extractPromptFromVideo({
        video_path: videoPath,
        workspace_path: workspacePath,
        clip_mode: videoDuration > 15.05 ? clipMode : "fit_15s",
        start_sec: clipMode === "window" ? startSec : 0,
        duration_sec: clipMode === "window" ? durationSec : 0,
        output_format: outputFormat,
        omit_character_appearance: omitCharacter,
        transcribe_audio: isWhisperInstalled && transcribeAudio,
      });
      setResult(res);
      setEditedPrompt(res.prompt);
      onNotify?.(
        t("video.videoToPrompt.notifyDone", { shots: res.detected_shots, frames: res.frames_analyzed }),
        "info"
      );
    } catch (err) {
      const msg = err instanceof Error ? err.message : String(err);
      setError(msg);
      onNotify?.(t("video.videoToPrompt.notifyErr", { err: msg }), "error");
    } finally {
      setIsAnalyzing(false);
    }
  };

  const handleApply = () => {
    const text = editedPrompt.trim();
    if (!text) return;
    onApplyPrompt(text);
    onClose();
  };

  const handleCopy = async () => {
    if (!editedPrompt.trim()) return;
    try {
      await navigator.clipboard.writeText(editedPrompt);
      setCopied(true);
      setTimeout(() => setCopied(false), 1500);
    } catch {
      // ignore
    }
  };

  const isLongVideo = videoDuration > 15.05;

  return (
    <div
      role="dialog"
      aria-modal="true"
      aria-label={t("video.videoToPrompt.dialogAria")}
      className="fixed inset-0 z-[60] bg-black/75 backdrop-blur-sm flex items-center justify-center p-4"
      onClick={() => {
        if (!isAnalyzing && !isDownloadingWhisper) onClose();
      }}
    >
      <div
        className="bg-brand-card border border-brand-border rounded-2xl max-w-2xl w-full max-h-[90vh] flex flex-col overflow-hidden shadow-2xl"
        onClick={(e) => e.stopPropagation()}
      >
        {/* Header */}
        <div className="flex items-center justify-between px-5 py-3.5 border-b border-brand-border shrink-0">
          <div className="flex items-center gap-2.5">
            <div className="w-8 h-8 rounded-lg bg-brand-accent/15 border border-brand-accent/35 flex items-center justify-center">
              <Film className="w-4 h-4 text-brand-accent" />
            </div>
            <div>
              <h2 className="text-sm font-bold text-brand-text">{t("video.videoToPrompt.title")}</h2>
              <p className="text-[11px] text-brand-muted">
                {t("video.videoToPrompt.subtitle")}
              </p>
            </div>
          </div>
          <button
            type="button"
            disabled={isAnalyzing || isDownloadingWhisper}
            onClick={onClose}
            className="p-1.5 rounded-lg text-brand-muted hover:text-brand-text hover:bg-brand-surface transition-colors cursor-pointer disabled:opacity-40"
            aria-label={t("video.videoToPrompt.close")}
            title={t("video.videoToPrompt.close")}
          >
            <X className="w-4 h-4" />
          </button>
        </div>

        {/* Scrollable Body */}
        <div className="p-5 overflow-y-auto space-y-4">
          {/* 1. Source Video Picker + Compact Preview */}
          <div className="rounded-xl bg-brand-surface/60 border border-brand-border p-3.5 space-y-3">
            <div className="flex items-center justify-between gap-2">
              <span className="text-xs font-bold uppercase tracking-wide text-brand-text">
                {t("video.videoToPrompt.step1Heading")}
              </span>
              <div className="flex items-center gap-1.5">
                <button
                  type="button"
                  disabled={isAnalyzing}
                  onClick={() => setShowGalleryPicker(true)}
                  className="px-2.5 py-1 rounded-lg bg-brand-card hover:bg-brand-border/60 border border-brand-border text-[11px] font-medium text-brand-text flex items-center gap-1.5 transition-colors cursor-pointer disabled:opacity-40"
                >
                  <FolderOpen className="w-3.5 h-3.5 text-brand-accent" />
                  {t("video.videoToPrompt.fromGallery")}
                </button>
                <button
                  type="button"
                  disabled={isAnalyzing}
                  onClick={handlePickFromDisk}
                  className="px-2.5 py-1 rounded-lg bg-brand-card hover:bg-brand-border/60 border border-brand-border text-[11px] font-medium text-brand-text flex items-center gap-1.5 transition-colors cursor-pointer disabled:opacity-40"
                >
                  <Upload className="w-3.5 h-3.5 text-brand-accent" />
                  {t("video.videoToPrompt.fromDisk")}
                </button>
              </div>
            </div>

            {videoPath ? (
              <div className="space-y-2.5">
                <div className="relative rounded-lg overflow-hidden border border-brand-border bg-black max-h-52 flex items-center justify-center">
                  <video
                    key={videoPath}
                    src={convertFileSrc(videoPath)}
                    controls
                    playsInline
                    onLoadedMetadata={(e) => {
                      const d = e.currentTarget.duration;
                      if (Number.isFinite(d) && d > 0) {
                        setVideoDuration(d);
                        setDurationSec(Math.min(15, Math.max(4, Math.round(d))));
                      }
                    }}
                    className="max-h-52 w-full object-contain"
                  />
                </div>
                <div className="flex items-center justify-between text-[11px] text-brand-muted">
                  <span className="truncate font-medium text-brand-text">{getFileName(videoPath)}</span>
                  {videoDuration > 0 && (
                    <span className="font-mono shrink-0 ml-2">
                      {t("video.videoToPrompt.durationLabel", { sec: videoDuration.toFixed(1) })}
                    </span>
                  )}
                </div>

                {/* Long video (>15s) mode selector — shown ONLY when needed */}
                {isLongVideo && (
                  <div className="pt-2 border-t border-brand-border/60 space-y-2">
                    <div className="flex items-center justify-between gap-2">
                      <span className="text-[11px] text-brand-muted flex items-center gap-1.5">
                        <Scissors className="w-3.5 h-3.5 text-brand-accent" />
                        {t("video.videoToPrompt.longVideoLabel")}
                      </span>
                      <div className="grid grid-cols-2 gap-1.5">
                        <button
                          type="button"
                          disabled={isAnalyzing}
                          onClick={() => setClipMode("fit_15s")}
                          className={`px-2.5 py-1 rounded-lg text-[11px] font-semibold border transition-colors cursor-pointer ${
                            clipMode === "fit_15s"
                              ? "bg-brand-accent/15 border-brand-accent text-brand-accent"
                              : "bg-brand-card border-brand-border text-brand-muted hover:text-brand-text"
                          }`}
                        >
                          {t("video.videoToPrompt.clipFit15")}
                        </button>
                        <button
                          type="button"
                          disabled={isAnalyzing}
                          onClick={() => setClipMode("window")}
                          className={`px-2.5 py-1 rounded-lg text-[11px] font-semibold border transition-colors cursor-pointer ${
                            clipMode === "window"
                              ? "bg-brand-accent/15 border-brand-accent text-brand-accent"
                              : "bg-brand-card border-brand-border text-brand-muted hover:text-brand-text"
                          }`}
                        >
                          {t("video.videoToPrompt.clipWindow")}
                        </button>
                      </div>
                    </div>

                    {clipMode === "window" && (
                      <div className="grid grid-cols-2 gap-3 pt-1">
                        <div className="space-y-1">
                          <div className="flex justify-between text-[11px]">
                            <span className="text-brand-muted">{t("video.videoToPrompt.rangeStart")}</span>
                            <span className="font-mono text-brand-text">{t("video.videoToPrompt.secVal", { s: startSec.toFixed(1) })}</span>
                          </div>
                          <input
                            type="range"
                            min={0}
                            max={Math.max(0, videoDuration - 2)}
                            step={0.5}
                            value={startSec}
                            disabled={isAnalyzing}
                            onChange={(e) => setStartSec(parseFloat(e.target.value))}
                            className="w-full accent-brand-accent cursor-pointer"
                          />
                        </div>
                        <div className="space-y-1">
                          <div className="flex justify-between text-[11px]">
                            <span className="text-brand-muted">{t("video.videoToPrompt.rangeLength")}</span>
                            <span className="font-mono text-brand-text">{t("video.videoToPrompt.secVal", { s: durationSec.toFixed(0) })}</span>
                          </div>
                          <input
                            type="range"
                            min={3}
                            max={Math.min(15, Math.max(3, Math.floor(videoDuration - startSec)))}
                            step={1}
                            value={Math.min(durationSec, Math.max(3, videoDuration - startSec))}
                            disabled={isAnalyzing}
                            onChange={(e) => setDurationSec(parseFloat(e.target.value))}
                            className="w-full accent-brand-accent cursor-pointer"
                          />
                        </div>
                      </div>
                    )}
                  </div>
                )}
              </div>
            ) : (
              <button
                type="button"
                onClick={handlePickFromDisk}
                className="w-full py-7 rounded-xl border border-dashed border-brand-border hover:border-brand-accent/70 bg-brand-card/40 flex flex-col items-center justify-center gap-2 text-brand-muted hover:text-brand-text transition-colors cursor-pointer"
              >
                <Film className="w-6 h-6 text-brand-accent" />
                <span className="text-xs font-semibold">{t("video.videoToPrompt.emptyTitle")}</span>
                <span className="text-[11px] text-brand-muted">
                  {t("video.videoToPrompt.emptySub")}
                </span>
              </button>
            )}
          </div>

          {/* 2. Clean 2-column options */}
          <div className="rounded-xl bg-brand-surface/60 border border-brand-border p-3.5 space-y-3">
            <div className="flex items-center justify-between gap-2">
              <span className="text-xs font-bold uppercase tracking-wide text-brand-text">
                {t("video.videoToPrompt.step2Heading")}
              </span>
              <div className="grid grid-cols-2 gap-1.5">
                <button
                  type="button"
                  disabled={isAnalyzing}
                  onClick={() => setOutputFormat("ru_prompt")}
                  className={`px-2.5 py-1 rounded-lg text-[11px] font-semibold border transition-colors cursor-pointer ${
                    outputFormat === "ru_prompt"
                      ? "bg-brand-accent/15 border-brand-accent text-brand-accent"
                      : "bg-brand-card border-brand-border text-brand-muted hover:text-brand-text"
                  }`}
                  title={t("video.videoToPrompt.fmtPromptTip")}
                >
                  {t("video.videoToPrompt.fmtPromptLabel")}
                </button>
                <button
                  type="button"
                  disabled={isAnalyzing}
                  onClick={() => setOutputFormat("minimax_h3")}
                  className={`px-2.5 py-1 rounded-lg text-[11px] font-semibold border transition-colors cursor-pointer ${
                    outputFormat === "minimax_h3"
                      ? "bg-brand-accent/15 border-brand-accent text-brand-accent"
                      : "bg-brand-card border-brand-border text-brand-muted hover:text-brand-text"
                  }`}
                  title={t("video.videoToPrompt.fmtH3Tip")}
                >
                  {t("video.videoToPrompt.fmtH3Label")}
                </button>
              </div>
            </div>

            {/* Option A: Omit character appearance (killer feature for @character / Ref2VA) */}
            <label className="flex items-start gap-2.5 p-2.5 rounded-lg bg-brand-card/70 border border-brand-border cursor-pointer hover:border-brand-accent/50 transition-colors">
              <input
                type="checkbox"
                checked={omitCharacter}
                disabled={isAnalyzing}
                onChange={(e) => setOmitCharacter(e.target.checked)}
                className="accent-brand-accent mt-0.5 cursor-pointer"
              />
              <div className="min-w-0 flex-1">
                <div className="text-xs font-semibold text-brand-text flex items-center gap-1.5">
                  <UserMinus className="w-3.5 h-3.5 text-brand-accent shrink-0" />
                  <span>{t("video.videoToPrompt.omitCharLabel")}</span>
                </div>
                <p className="text-[11px] text-brand-muted mt-0.5 leading-snug">
                  {t("video.videoToPrompt.omitCharDescPrefix")}{" "}
                  <span className="text-brand-text font-medium">{t("video.videoToPrompt.omitCharTag")}</span>{" "}
                  {t("video.videoToPrompt.omitCharDescSuffix")}
                </p>
              </div>
            </label>

            {/* Option B: Whisper speech transcription (with 1-click install if missing) */}
            <div className="p-2.5 rounded-lg bg-brand-card/70 border border-brand-border space-y-2">
              <div className="flex items-start justify-between gap-3">
                <label
                  className={`flex items-start gap-2.5 min-w-0 flex-1 ${
                    isWhisperInstalled ? "cursor-pointer" : "cursor-default opacity-80"
                  }`}
                >
                  <input
                    type="checkbox"
                    checked={isWhisperInstalled && transcribeAudio}
                    disabled={isAnalyzing || !isWhisperInstalled}
                    onChange={(e) => setTranscribeAudio(e.target.checked)}
                    className="accent-brand-accent mt-0.5 cursor-pointer disabled:cursor-not-allowed"
                  />
                  <div className="min-w-0 flex-1">
                    <div className="text-xs font-semibold text-brand-text flex items-center gap-1.5">
                      <Mic className="w-3.5 h-3.5 text-brand-accent shrink-0" />
                      <span>{t("video.videoToPrompt.whisperLabel")}</span>
                      {isWhisperInstalled && (
                        <span className="text-[10px] font-medium text-emerald-400">{t("video.videoToPrompt.whisperReady")}</span>
                      )}
                    </div>
                    <p className="text-[11px] text-brand-muted mt-0.5 leading-snug">
                      {t("video.videoToPrompt.whisperDesc")}
                    </p>
                  </div>
                </label>

                {!isWhisperInstalled && (
                  <button
                    type="button"
                    disabled={isDownloadingWhisper || isAnalyzing}
                    onClick={handleInstallWhisper}
                    className="shrink-0 px-2.5 py-1.5 rounded-lg bg-brand-accent/15 hover:bg-brand-accent hover:text-black border border-brand-accent/50 text-[11px] font-bold text-brand-accent flex items-center gap-1.5 transition-colors cursor-pointer disabled:opacity-50"
                  >
                    {isDownloadingWhisper ? (
                      <>
                        <Loader2 className="w-3.5 h-3.5 animate-spin" />
                        <span>{whisperProgress}%</span>
                      </>
                    ) : (
                      <>
                        <Download className="w-3.5 h-3.5" />
                        <span>{t("video.videoToPrompt.whisperInstallBtn")}</span>
                      </>
                    )}
                  </button>
                )}
              </div>

              {isDownloadingWhisper && (
                <div className="space-y-1">
                  <div className="h-1.5 w-full rounded-full bg-brand-surface overflow-hidden">
                    <div
                      className="h-full bg-brand-accent transition-all duration-300"
                      style={{ width: `${Math.max(4, whisperProgress)}%` }}
                    />
                  </div>
                  <div className="text-[10px] text-brand-muted truncate">{whisperStatusMsg}</div>
                </div>
              )}
            </div>
          </div>

          {/* Error banner */}
          {error && (
            <div className="flex items-start gap-2 px-3 py-2.5 rounded-xl bg-red-500/10 border border-red-500/35 text-xs text-red-400">
              <AlertCircle className="w-4 h-4 shrink-0 mt-0.5" />
              <span className="break-words">{error}</span>
            </div>
          )}

          {/* 3. Result preview (editable before inserting) */}
          {result && (
            <div className="rounded-xl bg-brand-surface/60 border border-emerald-500/35 p-3.5 space-y-2.5">
              <div className="flex flex-wrap items-center justify-between gap-2">
                <span className="text-xs font-bold text-emerald-400 flex items-center gap-1.5">
                  <CheckCircle2 className="w-4 h-4" />
                  {t("video.videoToPrompt.resultTitle")}
                </span>
                <div className="flex items-center gap-2 text-[11px] text-brand-muted">
                  <span>
                    {t("video.videoToPrompt.resultStats", {
                      shots: result.detected_shots,
                      frames: result.frames_analyzed,
                      dur: result.target_duration_sec.toFixed(1),
                    })}
                  </span>
                  <button
                    type="button"
                    onClick={handleCopy}
                    className="px-2 py-0.5 rounded bg-brand-card hover:bg-brand-border/60 border border-brand-border text-brand-text flex items-center gap-1 cursor-pointer"
                  >
                    {copied ? (
                      <>
                        <Check className="w-3 h-3 text-emerald-400" />
                        <span>{t("video.videoToPrompt.copied")}</span>
                      </>
                    ) : (
                      <>
                        <Copy className="w-3 h-3" />
                        <span>{t("video.videoToPrompt.copy")}</span>
                      </>
                    )}
                  </button>
                </div>
              </div>

              {result.note && (
                <div className="text-[11px] text-brand-muted">{result.note}</div>
              )}

              {result.transcript && (
                <div className="rounded-lg bg-brand-card border border-brand-border px-2.5 py-2 text-[11px]">
                  <span className="font-semibold text-brand-accent">{t("video.videoToPrompt.transcriptLabel")}</span>
                  <span className="text-brand-text">{result.transcript}</span>
                </div>
              )}

              <textarea
                rows={6}
                value={editedPrompt}
                onChange={(e) => setEditedPrompt(e.target.value)}
                className="w-full bg-brand-input border border-brand-border rounded-lg p-2.5 text-xs text-brand-text leading-relaxed focus:outline-none focus:border-brand-accent resize-y"
              />
            </div>
          )}
        </div>

        {/* Footer CTA */}
        <div className="flex items-center justify-between gap-3 px-5 py-3.5 border-t border-brand-border bg-brand-surface/50 shrink-0">
          <button
            type="button"
            disabled={isAnalyzing || isDownloadingWhisper}
            onClick={onClose}
            className="px-3.5 py-2 rounded-lg bg-brand-card hover:bg-brand-border/60 border border-brand-border text-xs font-medium text-brand-text transition-colors cursor-pointer disabled:opacity-40"
          >
            {t("video.videoToPrompt.close")}
          </button>

          <div className="flex items-center gap-2">
            <button
              type="button"
              disabled={!videoPath || isAnalyzing || isDownloadingWhisper}
              onClick={handleAnalyze}
              className={`px-4 py-2 rounded-lg text-xs font-bold flex items-center gap-2 transition-colors cursor-pointer disabled:opacity-40 disabled:cursor-not-allowed ${
                result
                  ? "bg-brand-card hover:bg-brand-border/60 border border-brand-border text-brand-text"
                  : "bg-brand-accent hover:bg-brand-accent-hover text-black"
              }`}
            >
              {isAnalyzing ? (
                <>
                  <Loader2 className="w-3.5 h-3.5 animate-spin" />
                  <span>{t("video.videoToPrompt.analyzingBtn")}</span>
                </>
              ) : (
                <>
                  <Sparkles className="w-3.5 h-3.5" />
                  <span>{result ? t("video.videoToPrompt.reanalyzeBtn") : t("video.videoToPrompt.analyzeBtn")}</span>
                </>
              )}
            </button>

            {result && (
              <button
                type="button"
                disabled={!editedPrompt.trim()}
                onClick={handleApply}
                className="px-4 py-2 rounded-lg bg-brand-accent hover:bg-brand-accent-hover text-black text-xs font-bold flex items-center gap-1.5 transition-colors cursor-pointer disabled:opacity-40"
              >
                <CheckCircle2 className="w-3.5 h-3.5" />
                <span>{t("video.videoToPrompt.applyBtn")}</span>
              </button>
            )}
          </div>
        </div>
      </div>

      {/* Native Gallery Video Picker */}
      <AssetPickerModal
        isOpen={showGalleryPicker}
        workspacePath={workspacePath}
        initialCategory="video"
        title={t("video.videoToPrompt.pickerTitle")}
        onClose={() => setShowGalleryPicker(false)}
        onSelectAsset={(asset) => {
          setShowGalleryPicker(false);
          if (asset.path) handleSelectVideo(asset.path);
        }}
      />
    </div>
  );
};
