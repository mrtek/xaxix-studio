import React, { useRef, useState } from "react";
import { Music, Activity, Clock } from "lucide-react";
import { DirectorMusicAnalysis, DirectorScene } from "../../types/director";
import { useI18n } from "../../i18n";

interface AudioTimelineBarProps {
  analysis: DirectorMusicAnalysis;
  scenes?: DirectorScene[];
  activeSceneId?: string | null;
  onSelectScene?: (sceneId: string) => void;
  onResizeShotBoundary?: (leftSceneId: string, rightSceneId: string, newBoundarySec: number) => void;
  onAlignOverlaps?: () => void;
  compact?: boolean;
  clipStartSec?: number;
  clipEndSec?: number;
  onClipRangeChange?: (startSec: number, endSec: number) => void;
  playbackTimeSec?: number | null;
  onSeek?: (sec: number) => void;
}

const SECTION_LABEL_KEYS: Record<string, string> = {
  intro: "director.audioTimeline.intro",
  verse: "director.audioTimeline.verse",
  chorus: "director.audioTimeline.chorus",
  bridge: "director.audioTimeline.bridge",
  outro: "director.audioTimeline.outro",
};

const MIN_CLIP_LEN_SEC = 5.0;
const MIN_SHOT_LEN_SEC = 2.0;

function fmtTime(sec: number): string {
  const s = Math.max(0, Number.isFinite(sec) ? sec : 0);
  const m = Math.floor(s / 60);
  const rem = Math.floor(s % 60);
  return `${m}:${String(rem).padStart(2, "0")}`;
}

function fmtTimeTenths(sec: number): string {
  const s = Math.max(0, Number.isFinite(sec) ? sec : 0);
  const m = Math.floor(s / 60);
  const rem = s - m * 60;
  return `${m}:${rem < 10 ? "0" : ""}${rem.toFixed(1)}`;
}

function roundTenth(sec: number): number {
  return Math.round(sec * 10) / 10;
}

type DragMode = "left" | "right" | "move";

export const AudioTimelineBar: React.FC<AudioTimelineBarProps> = ({
  analysis,
  scenes = [],
  activeSceneId,
  onSelectScene,
  onResizeShotBoundary,
  onAlignOverlaps,
  compact = false,
  clipStartSec,
  clipEndSec,
  onClipRangeChange,
  playbackTimeSec = null,
  onSeek,
}) => {
  const { t } = useI18n();
  const total = Math.max(1, analysis.duration_sec || 1);
  const curve = analysis.energy_curve || [];
  const barHeightClass = compact ? (onResizeShotBoundary ? "h-12" : "h-10") : "h-14";
  const interactive = Boolean(onClipRangeChange) && !compact;

  const waveRef = useRef<HTMLDivElement | null>(null);
  const dragRef = useRef<{
    mode: DragMode;
    startClientX: number;
    origStart: number;
    origEnd: number;
    moved: boolean;
  } | null>(null);
  const shotDragRef = useRef<{
    index: number;
    leftId: string;
    rightId: string;
    leftStart: number;
    rightEnd: number;
  } | null>(null);

  const [dragState, setDragState] = useState<{ mode: DragMode } | null>(null);
  const [hoveredHandle, setHoveredHandle] = useState<"left" | "right" | null>(null);
  const [hoveredBoundary, setHoveredBoundary] = useState<number | null>(null);
  const [draggingBoundary, setDraggingBoundary] = useState<number | null>(null);

  const hasAnyOverlap = scenes.some((sc, i) => {
    const next = scenes[i + 1];
    return (
      sc.audio_end_sec != null &&
      next?.audio_start_sec != null &&
      sc.audio_end_sec > next.audio_start_sec + 0.05
    );
  });

  const snapBoundarySec = (rawSec: number, shiftKey: boolean): number => {
    if (shiftKey) return roundTenth(rawSec);
    // Magnetic snap to nearby section boundaries first (within 0.18s)
    for (const sec of analysis.sections || []) {
      if (Math.abs(rawSec - sec.t0) <= 0.18) {
        return roundTenth(sec.t0);
      }
    }
    // Default snap to 0.5s grid
    return Math.round(rawSec * 2) / 2;
  };

  const beginBoundaryDrag = (
    index: number,
    leftScene: DirectorScene,
    rightScene: DirectorScene,
    e: React.PointerEvent<HTMLDivElement>
  ) => {
    if (e.button !== 0 || !onResizeShotBoundary) return;
    if (leftScene.audio_start_sec == null || rightScene.audio_end_sec == null) return;
    e.stopPropagation();
    e.currentTarget.setPointerCapture(e.pointerId);
    shotDragRef.current = {
      index,
      leftId: leftScene.id,
      rightId: rightScene.id,
      leftStart: leftScene.audio_start_sec,
      rightEnd: rightScene.audio_end_sec,
    };
    setDraggingBoundary(index);
  };

  const handleBoundaryPointerMove = (e: React.PointerEvent<HTMLDivElement>) => {
    const d = shotDragRef.current;
    if (!d || !onResizeShotBoundary) return;
    e.stopPropagation();
    const raw = secFromClientX(e.clientX);
    const snapped = snapBoundarySec(raw, e.shiftKey);
    const minBound = d.leftStart + MIN_SHOT_LEN_SEC;
    const maxBound = Math.min(total, d.rightEnd - MIN_SHOT_LEN_SEC);
    const clamped =
      maxBound >= minBound
        ? Math.max(minBound, Math.min(maxBound, snapped))
        : Math.min(total, Math.max(minBound, snapped));
    onResizeShotBoundary(d.leftId, d.rightId, roundTenth(clamped));
  };

  const endBoundaryDrag = (e: React.PointerEvent<HTMLDivElement>) => {
    if (!shotDragRef.current) return;
    e.stopPropagation();
    if (e.currentTarget.hasPointerCapture(e.pointerId)) {
      e.currentTarget.releasePointerCapture(e.pointerId);
    }
    shotDragRef.current = null;
    setDraggingBoundary(null);
  };

  const minLen = Math.min(MIN_CLIP_LEN_SEC, total);
  const safeStart = Math.max(0, Math.min(clipStartSec ?? 0, Math.max(0, total - minLen)));
  const safeEnd = Math.max(
    safeStart + minLen,
    Math.min(clipEndSec ?? total, total)
  );
  const startPct = (safeStart / total) * 100;
  const endPct = (safeEnd / total) * 100;
  const widthPct = Math.max(0, endPct - startPct);

  const playheadPct =
    playbackTimeSec != null && Number.isFinite(playbackTimeSec)
      ? Math.max(0, Math.min(100, (playbackTimeSec / total) * 100))
      : null;

  const secFromClientX = (clientX: number): number => {
    const rect = waveRef.current?.getBoundingClientRect();
    if (!rect || rect.width <= 0) return 0;
    const ratio = Math.max(0, Math.min(1, (clientX - rect.left) / rect.width));
    return ratio * total;
  };

  const beginDrag = (mode: DragMode, e: React.PointerEvent<HTMLElement>) => {
    if (e.button !== 0 || !interactive || !onClipRangeChange) return;
    e.stopPropagation();
    e.currentTarget.setPointerCapture(e.pointerId);
    dragRef.current = {
      mode,
      startClientX: e.clientX,
      origStart: safeStart,
      origEnd: safeEnd,
      moved: false,
    };
    setDragState({ mode });
  };

  const handlePointerMove = (e: React.PointerEvent<HTMLElement>) => {
    const d = dragRef.current;
    if (!d || !onClipRangeChange) return;
    const rect = waveRef.current?.getBoundingClientRect();
    if (!rect || rect.width <= 0) return;

    const dxPx = e.clientX - d.startClientX;
    if (Math.abs(dxPx) > 3) {
      d.moved = true;
    }
    if (d.mode === "move" && !d.moved) {
      return;
    }
    const deltaSec = (dxPx / rect.width) * total;

    if (d.mode === "left") {
      const nextStart = roundTenth(
        Math.max(0, Math.min(d.origEnd - minLen, d.origStart + deltaSec))
      );
      onClipRangeChange(nextStart, roundTenth(d.origEnd));
    } else if (d.mode === "right") {
      const nextEnd = roundTenth(
        Math.min(total, Math.max(d.origStart + minLen, d.origEnd + deltaSec))
      );
      onClipRangeChange(roundTenth(d.origStart), nextEnd);
    } else {
      const len = d.origEnd - d.origStart;
      const nextStart = roundTenth(
        Math.max(0, Math.min(total - len, d.origStart + deltaSec))
      );
      const nextEnd = roundTenth(Math.min(total, nextStart + len));
      onClipRangeChange(nextStart, nextEnd);
    }
  };

  const endDrag = (e: React.PointerEvent<HTMLElement>) => {
    const d = dragRef.current;
    if (!d) return;
    if (e.currentTarget.hasPointerCapture(e.pointerId)) {
      e.currentTarget.releasePointerCapture(e.pointerId);
    }
    const wasClick = !d.moved && d.mode === "move";
    dragRef.current = null;
    setDragState(null);
    if (wasClick && onSeek) {
      onSeek(roundTenth(secFromClientX(e.clientX)));
    }
  };

  const handleWaveClick = (e: React.MouseEvent<HTMLDivElement>) => {
    if (!onSeek) return;
    onSeek(roundTenth(secFromClientX(e.clientX)));
  };

  const jumpToSection = (secStart: number) => {
    if (!onClipRangeChange) return;
    const len = Math.max(minLen, safeEnd - safeStart);
    const nextStart = roundTenth(Math.max(0, Math.min(total - minLen, secStart)));
    const nextEnd = roundTenth(Math.min(total, nextStart + len));
    onClipRangeChange(nextStart, nextEnd);
  };

  return (
    <div className="bg-brand-black/60 border border-brand-border rounded-xl p-3 space-y-2">
      <div className="flex flex-wrap items-center justify-between gap-2 text-xs">
        <div className="flex items-center gap-3">
          <span className="inline-flex items-center gap-1.5 font-bold text-brand-text">
            <Music className="w-3.5 h-3.5 text-brand-accent" />
            {t("director.audioTimeline.analyzing")}
          </span>
          <span className="inline-flex items-center gap-1 px-2 py-0.5 rounded bg-brand-card border border-brand-border font-mono text-[11px] text-brand-text">
            <Activity className="w-3 h-3 text-brand-accent" />
            {Math.round(analysis.bpm || 120)} BPM
          </span>
          <span className="inline-flex items-center gap-1 font-mono text-[11px] text-brand-muted">
            <Clock className="w-3 h-3" />
            {fmtTime(total)}
          </span>
          {hasAnyOverlap && onAlignOverlaps && (
            <button
              type="button"
              onClick={onAlignOverlaps}
              title={t("director.audioTimeline.alignOverlapsTip")}
              className="px-2 py-0.5 rounded bg-amber-500/20 hover:bg-amber-500/30 border border-amber-500/50 text-[10px] font-bold text-amber-300 cursor-pointer transition-colors"
            >
              {t("director.audioTimeline.alignOverlapsBtn")}
            </button>
          )}
        </div>
        {analysis.sections.length > 0 && (
          <div className="flex items-center gap-1.5 flex-wrap">
            {analysis.sections.map((sec, idx) =>
              interactive ? (
                <button
                  key={`${sec.name}_${idx}`}
                  type="button"
                  onClick={() => jumpToSection(sec.t0)}
                  title={t("director.audioTimeline.moveSectionTip", {
                    name: SECTION_LABEL_KEYS[sec.name.toLowerCase()]
                      ? t(SECTION_LABEL_KEYS[sec.name.toLowerCase()] as any)
                      : sec.name,
                    time: fmtTime(sec.t0),
                  })}
                  className="px-1.5 py-0.5 rounded bg-brand-input hover:bg-brand-accent/20 border border-brand-border hover:border-brand-accent/50 text-[10px] text-brand-muted hover:text-brand-text cursor-pointer transition-colors"
                >
                  {SECTION_LABEL_KEYS[sec.name.toLowerCase()]
                    ? t(SECTION_LABEL_KEYS[sec.name.toLowerCase()] as any)
                    : sec.name}{" "}
                  {fmtTime(sec.t0)}
                </button>
              ) : (
                <span
                  key={`${sec.name}_${idx}`}
                  className="px-1.5 py-0.5 rounded bg-brand-input border border-brand-border text-[10px] text-brand-muted"
                >
                  {SECTION_LABEL_KEYS[sec.name.toLowerCase()]
                    ? t(SECTION_LABEL_KEYS[sec.name.toLowerCase()] as any)
                    : sec.name}{" "}
                  {fmtTime(sec.t0)}
                </span>
              )
            )}
          </div>
        )}
      </div>

      {/* Outer relative wrapper WITHOUT overflow-hidden so handles & tooltips never clip */}
      <div className="relative select-none pt-1">
        {/* Inner clipped waveform box */}
        <div
          ref={waveRef}
          onClick={onSeek ? handleWaveClick : undefined}
          className={`relative w-full ${barHeightClass} bg-brand-card border border-brand-border rounded-lg overflow-hidden ${
            onSeek ? "cursor-pointer" : ""
          }`}
        >
          {/* RMS energy bars */}
          <div className="absolute inset-0 flex items-end gap-px px-1 py-1 pointer-events-none">
            {curve.length > 0 ? (
              curve.map((val, i) => (
                <div
                  key={i}
                  className="flex-1 rounded-t-sm bg-brand-accent/45 transition-all"
                  style={{ height: `${Math.max(8, Math.round(val * 100))}%` }}
                />
              ))
            ) : (
              <div className="w-full h-1/2 bg-brand-accent/15 rounded" />
            )}
          </div>

          {/* Section divider ticks */}
          {analysis.sections.map((sec, idx) => {
            const leftPct = Math.min(100, Math.max(0, (sec.t0 / total) * 100));
            return idx > 0 ? (
              <div
                key={`div_${idx}`}
                className="absolute top-0 bottom-0 w-px bg-brand-border pointer-events-none"
                style={{ left: `${leftPct}%` }}
              />
            ) : null;
          })}

          {/* Interactive clip window dimmers & draggable middle area */}
          {interactive && (
            <>
              <div
                className="absolute top-0 bottom-0 left-0 bg-black/55 pointer-events-none"
                style={{ width: `${startPct}%` }}
              />
              <div
                className="absolute top-0 bottom-0 right-0 bg-black/55 pointer-events-none"
                style={{ width: `${Math.max(0, 100 - endPct)}%` }}
              />
              <div
                role="slider"
                aria-label={t("director.audioTimeline.dragWindowAria")}
                aria-valuemin={0}
                aria-valuemax={Math.round(total)}
                aria-valuenow={Math.round(safeStart)}
                tabIndex={0}
                onPointerDown={(e) => beginDrag("move", e)}
                onPointerMove={handlePointerMove}
                onPointerUp={endDrag}
                onPointerCancel={endDrag}
                onClick={(e) => e.stopPropagation()}
                style={{ left: `${startPct}%`, width: `${widthPct}%` }}
                className={`absolute top-0 bottom-0 border-y-2 border-brand-accent bg-brand-accent/10 ${
                  dragState?.mode === "move" ? "cursor-grabbing" : "cursor-grab"
                }`}
              />
            </>
          )}

          {/* Clickable shot overlay segments (used on Step 3 compact mode) */}
          {scenes.map((sc, idx) => {
            if (sc.audio_start_sec == null || sc.audio_end_sec == null) return null;
            const left = Math.max(0, (sc.audio_start_sec / total) * 100);
            const width = Math.max(2, ((sc.audio_end_sec - sc.audio_start_sec) / total) * 100);
            const isActive = activeSceneId === sc.id;
            const isLipsync = sc.shot_type === "lipsync";
            const nextSc = scenes[idx + 1];
            const isOverlapping =
              nextSc?.audio_start_sec != null && sc.audio_end_sec > nextSc.audio_start_sec + 0.05;
            return (
              <button
                key={sc.id}
                type="button"
                onClick={(e) => {
                  e.stopPropagation();
                  onSelectScene?.(sc.id);
                }}
                title={`${sc.order}. ${sc.title} (${fmtTimeTenths(sc.audio_start_sec)}–${fmtTimeTenths(sc.audio_end_sec)})`}
                style={{ left: `${left}%`, width: `${width}%` }}
                className={`absolute top-0 bottom-0 border-r transition-all cursor-pointer flex items-start justify-start p-0.5 ${
                  isOverlapping ? "border-r-amber-400/80" : "border-r-brand-black/60"
                } ${
                  isActive
                    ? "bg-brand-accent/35 ring-1 ring-inset ring-brand-accent"
                    : isLipsync
                    ? "bg-brand-accent/15 hover:bg-brand-accent/25"
                    : "bg-brand-text/5 hover:bg-brand-text/10"
                }`}
              >
                <span className="px-1 rounded bg-black/70 text-[9px] font-bold text-white leading-tight">
                  {sc.order}
                </span>
              </button>
            );
          })}

          {/* Playback cursor */}
          {playheadPct !== null && (
            <div
              className="absolute top-0 bottom-0 w-0.5 bg-white shadow-[0_0_6px_rgba(255,255,255,0.8)] pointer-events-none z-10"
              style={{ left: `${playheadPct}%` }}
            />
          )}
        </div>

        {/* Draggable rolling-edit handles between adjacent shots (Step 3 audio timeline) */}
        {onResizeShotBoundary &&
          scenes.map((leftSc, idx) => {
            const rightSc = scenes[idx + 1];
            if (
              !rightSc ||
              leftSc.audio_start_sec == null ||
              leftSc.audio_end_sec == null ||
              rightSc.audio_start_sec == null ||
              rightSc.audio_end_sec == null
            ) {
              return null;
            }
            const boundPct = Math.max(0, Math.min(100, (leftSc.audio_end_sec / total) * 100));
            const isHot = hoveredBoundary === idx || draggingBoundary === idx;
            const leftDur = Math.max(0, leftSc.audio_end_sec - leftSc.audio_start_sec).toFixed(1);
            const rightDur = Math.max(0, rightSc.audio_end_sec - rightSc.audio_start_sec).toFixed(1);
            const secUnit = t("director.audioTimeline.secUnit");
            const tooltipAlign =
              boundPct < 18
                ? "left-0 translate-x-0"
                : boundPct > 82
                ? "right-0 translate-x-0"
                : "left-1/2 -translate-x-1/2";
            return (
              <div
                key={`bnd_${leftSc.id}_${rightSc.id}`}
                role="separator"
                aria-orientation="vertical"
                aria-label={t("director.audioTimeline.dragBoundaryTip", {
                  left: leftSc.order,
                  right: rightSc.order,
                })}
                onPointerDown={(e) => beginBoundaryDrag(idx, leftSc, rightSc, e)}
                onPointerMove={handleBoundaryPointerMove}
                onPointerUp={endBoundaryDrag}
                onPointerCancel={endBoundaryDrag}
                onMouseEnter={() => setHoveredBoundary(idx)}
                onMouseLeave={() => setHoveredBoundary((h) => (h === idx ? null : h))}
                onClick={(e) => e.stopPropagation()}
                style={{ left: `${boundPct}%` }}
                title={t("director.audioTimeline.dragBoundaryTip", {
                  left: leftSc.order,
                  right: rightSc.order,
                })}
                className="absolute top-1 bottom-0 -translate-x-1/2 w-3 flex items-center justify-center cursor-ew-resize z-20 group"
              >
                <div
                  className={`h-full rounded-full transition-all flex items-center justify-center ${
                    isHot
                      ? "w-1.5 bg-brand-accent shadow-[0_0_8px_rgba(255,163,26,0.7)]"
                      : "w-1 bg-white/35 group-hover:w-1.5 group-hover:bg-brand-accent"
                  }`}
                >
                  <div className="w-px h-4 bg-black/70" />
                </div>
                {isHot && (
                  <div
                    className={`on-media-overlay absolute -top-7 ${tooltipAlign} px-2 py-0.5 rounded bg-black/95 border border-brand-accent/70 text-[9px] font-mono text-white whitespace-nowrap pointer-events-none shadow-lg z-30`}
                  >
                    #{leftSc.order} {fmtTimeTenths(leftSc.audio_start_sec)}–{fmtTimeTenths(leftSc.audio_end_sec)} ({leftDur}{secUnit}) | #{rightSc.order} {fmtTimeTenths(rightSc.audio_start_sec)}–{fmtTimeTenths(rightSc.audio_end_sec)} ({rightDur}{secUnit})
                  </div>
                )}
              </div>
            );
          })}

        {/* Left & Right trim handles outside overflow-hidden so edges 0%/100% never clip */}
        {interactive && (
          <>
            <div
              onPointerDown={(e) => beginDrag("left", e)}
              onPointerMove={handlePointerMove}
              onPointerUp={endDrag}
              onPointerCancel={endDrag}
              onMouseEnter={() => setHoveredHandle("left")}
              onMouseLeave={() => setHoveredHandle((h) => (h === "left" ? null : h))}
              onClick={(e) => e.stopPropagation()}
              style={{ left: `${startPct}%` }}
              title={t("director.audioTimeline.startHandleTip", { time: fmtTimeTenths(safeStart) })}
              className="absolute top-1 bottom-0 -translate-x-1/2 w-3 flex items-center justify-center cursor-ew-resize z-20 group"
            >
              <div className="w-1.5 h-full rounded-l bg-brand-accent flex items-center justify-center shadow">
                <div className="w-px h-5 bg-black/70" />
              </div>
              {(hoveredHandle === "left" || dragState?.mode === "left") && (
                <div className="on-media-overlay absolute -top-6 left-1/2 -translate-x-1/2 px-1.5 py-0.5 rounded bg-black/90 border border-brand-accent/60 text-[9px] font-mono text-white whitespace-nowrap pointer-events-none">
                  {fmtTimeTenths(safeStart)}
                </div>
              )}
            </div>

            <div
              onPointerDown={(e) => beginDrag("right", e)}
              onPointerMove={handlePointerMove}
              onPointerUp={endDrag}
              onPointerCancel={endDrag}
              onMouseEnter={() => setHoveredHandle("right")}
              onMouseLeave={() => setHoveredHandle((h) => (h === "right" ? null : h))}
              onClick={(e) => e.stopPropagation()}
              style={{ left: `${endPct}%` }}
              title={t("director.audioTimeline.endHandleTip", { time: fmtTimeTenths(safeEnd) })}
              className="absolute top-1 bottom-0 -translate-x-1/2 w-3 flex items-center justify-center cursor-ew-resize z-20 group"
            >
              <div className="w-1.5 h-full rounded-r bg-brand-accent flex items-center justify-center shadow">
                <div className="w-px h-5 bg-black/70" />
              </div>
              {(hoveredHandle === "right" || dragState?.mode === "right") && (
                <div className="on-media-overlay absolute -top-6 left-1/2 -translate-x-1/2 px-1.5 py-0.5 rounded bg-black/90 border border-brand-accent/60 text-[9px] font-mono text-white whitespace-nowrap pointer-events-none">
                  {fmtTimeTenths(safeEnd)}
                </div>
              )}
            </div>
          </>
        )}
      </div>
    </div>
  );
};
