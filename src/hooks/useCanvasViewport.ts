import React, { useCallback, useEffect, useRef, useState } from "react";

interface UseCanvasViewportOptions {
  contentWidth: number;
  contentHeight: number;
  padding?: number;
  minZoom?: number;
  maxZoom?: number;
}

export interface CanvasViewportState {
  containerRef: React.RefObject<HTMLDivElement>;
  fitWidth: number;
  fitHeight: number;
  zoom: number;
  zoomPercent: number;
  pan: { x: number; y: number };
  isSpacePressed: boolean;
  isPanning: boolean;
  stageStyle: React.CSSProperties;
  zoomIn: () => void;
  zoomOut: () => void;
  resetZoom: () => void;
  handleWheel: (e: React.WheelEvent<HTMLElement>) => void;
  handlePanPointerDown: (e: React.PointerEvent<HTMLElement>) => boolean;
  handlePanPointerMove: (e: React.PointerEvent<HTMLElement>) => boolean;
  handlePanPointerUp: (e?: React.PointerEvent<HTMLElement>) => void;
  handleAuxClick: (e: React.MouseEvent<HTMLElement>) => void;
}

export function useCanvasViewport({
  contentWidth,
  contentHeight,
  padding = 16,
  minZoom = 1,
  maxZoom = 5,
}: UseCanvasViewportOptions): CanvasViewportState {
  const containerRef = useRef<HTMLDivElement>(null);
  const [containerSize, setContainerSize] = useState<{ w: number; h: number }>({
    w: 640,
    h: 480,
  });
  const [zoom, setZoom] = useState<number>(1);
  const [pan, setPan] = useState<{ x: number; y: number }>({ x: 0, y: 0 });
  const [isSpacePressed, setIsSpacePressed] = useState<boolean>(false);
  const [isPanning, setIsPanning] = useState<boolean>(false);

  const panDragRef = useRef<{
    startX: number;
    startY: number;
    origPanX: number;
    origPanY: number;
    pointerId: number;
  } | null>(null);

  useEffect(() => {
    const el = containerRef.current;
    if (!el) return;

    const update = () => {
      const r = el.getBoundingClientRect();
      if (r.width > 0 && r.height > 0) {
        setContainerSize({ w: r.width, h: r.height });
      }
    };
    update();

    const ro = new ResizeObserver(update);
    ro.observe(el);
    return () => ro.disconnect();
  }, []);

  useEffect(() => {
    const isEditable = (target: EventTarget | null) => {
      if (!(target instanceof HTMLElement)) return false;
      const tag = target.tagName;
      return (
        tag === "INPUT" ||
        tag === "TEXTAREA" ||
        tag === "SELECT" ||
        tag === "BUTTON" ||
        target.isContentEditable
      );
    };
    const onKeyDown = (e: KeyboardEvent) => {
      if (e.code === "Space" && !isEditable(e.target)) {
        e.preventDefault();
        if (!e.repeat) {
          setIsSpacePressed(true);
        }
      }
    };
    const onKeyUp = (e: KeyboardEvent) => {
      if (e.code === "Space") {
        setIsSpacePressed(false);
      }
    };
    const onBlur = () => {
      setIsSpacePressed(false);
      panDragRef.current = null;
      setIsPanning(false);
    };
    window.addEventListener("keydown", onKeyDown);
    window.addEventListener("keyup", onKeyUp);
    window.addEventListener("blur", onBlur);
    return () => {
      window.removeEventListener("keydown", onKeyDown);
      window.removeEventListener("keyup", onKeyUp);
      window.removeEventListener("blur", onBlur);
    };
  }, []);

  const clampZoom = useCallback(
    (next: number) => Math.max(minZoom, Math.min(maxZoom, next)),
    [minZoom, maxZoom]
  );

  const zoomIn = useCallback(() => {
    setZoom((z) => clampZoom(Number((z * 1.25).toFixed(3))));
  }, [clampZoom]);

  const zoomOut = useCallback(() => {
    setZoom((z) => {
      const next = clampZoom(Number((z / 1.25).toFixed(3)));
      if (next <= 1.01) setPan({ x: 0, y: 0 });
      return next;
    });
  }, [clampZoom]);

  const resetZoom = useCallback(() => {
    setZoom(1);
    setPan({ x: 0, y: 0 });
  }, []);

  const handleWheel = useCallback(
    (e: React.WheelEvent<HTMLElement>) => {
      e.preventDefault();
      const factor = e.deltaY < 0 ? 1.18 : 1 / 1.18;
      setZoom((z) => {
        const next = clampZoom(Number((z * factor).toFixed(3)));
        if (next <= 1.01) {
          setPan({ x: 0, y: 0 });
        }
        return next;
      });
    },
    [clampZoom]
  );

  const handlePanPointerDown = useCallback(
    (e: React.PointerEvent<HTMLElement>): boolean => {
      const wantsPan = e.button === 1 || (isSpacePressed && e.button === 0);
      if (!wantsPan) return false;
      e.preventDefault();
      e.stopPropagation();
      try {
        e.currentTarget.setPointerCapture(e.pointerId);
      } catch {
        // ignore if capture unsupported
      }
      panDragRef.current = {
        startX: e.clientX,
        startY: e.clientY,
        origPanX: pan.x,
        origPanY: pan.y,
        pointerId: e.pointerId,
      };
      setIsPanning(true);
      return true;
    },
    [isSpacePressed, pan.x, pan.y]
  );

  const handlePanPointerMove = useCallback(
    (e: React.PointerEvent<HTMLElement>): boolean => {
      const st = panDragRef.current;
      if (!st || st.pointerId !== e.pointerId) return false;
      e.preventDefault();
      setPan({
        x: st.origPanX + (e.clientX - st.startX),
        y: st.origPanY + (e.clientY - st.startY),
      });
      return true;
    },
    []
  );

  const handlePanPointerUp = useCallback((e?: React.PointerEvent<HTMLElement>) => {
    const st = panDragRef.current;
    if (!st) return;
    if (e && st.pointerId === e.pointerId) {
      try {
        e.currentTarget.releasePointerCapture(e.pointerId);
      } catch {
        // ignore
      }
    }
    panDragRef.current = null;
    setIsPanning(false);
  }, []);

  const handleAuxClick = useCallback((e: React.MouseEvent<HTMLElement>) => {
    if (e.button === 1) {
      e.preventDefault();
    }
  }, []);

  const safeContentW = Math.max(1, contentWidth);
  const safeContentH = Math.max(1, contentHeight);
  const availW = Math.max(1, containerSize.w - padding * 2);
  const availH = Math.max(1, containerSize.h - padding * 2);
  const scale = Math.min(availW / safeContentW, availH / safeContentH);
  const fitWidth = Math.max(1, Math.floor(safeContentW * scale));
  const fitHeight = Math.max(1, Math.floor(safeContentH * scale));

  const stageStyle: React.CSSProperties = {
    width: `${fitWidth}px`,
    height: `${fitHeight}px`,
    transform: `translate(${pan.x}px, ${pan.y}px) scale(${zoom})`,
    transformOrigin: "center center",
  };

  return {
    containerRef,
    fitWidth,
    fitHeight,
    zoom,
    zoomPercent: Math.round(zoom * 100),
    pan,
    isSpacePressed,
    isPanning,
    stageStyle,
    zoomIn,
    zoomOut,
    resetZoom,
    handleWheel,
    handlePanPointerDown,
    handlePanPointerMove,
    handlePanPointerUp,
    handleAuxClick,
  };
}
