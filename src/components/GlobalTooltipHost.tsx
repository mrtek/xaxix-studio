import React, { useEffect, useLayoutEffect, useRef, useState } from "react";
import { createPortal } from "react-dom";

interface ActiveTooltip {
  text: string;
  rect: DOMRect;
  el: HTMLElement;
}

/**
 * Глобальный хост фирменных тёмных тултипов XAXiX Studio.
 * Перехватывает все `title` и `data-tooltip` по всей программе, подавляет
 * системные тултипы WebView2/Windows и рисует единые тёмные подсказки с оранжевой рамкой.
 */
export const GlobalTooltipHost: React.FC = () => {
  const [tooltip, setTooltip] = useState<ActiveTooltip | null>(null);
  const [coords, setCoords] = useState<{ left: number; top: number } | null>(null);
  const boxRef = useRef<HTMLDivElement | null>(null);
  const timerRef = useRef<number | null>(null);
  const activeElRef = useRef<HTMLElement | null>(null);

  const clearTimer = () => {
    if (timerRef.current !== null) {
      window.clearTimeout(timerRef.current);
      timerRef.current = null;
    }
  };

  const hideTooltip = () => {
    clearTimer();
    activeElRef.current = null;
    setTooltip(null);
    setCoords(null);
  };

  useEffect(() => {
    const stealNativeTitle = (el: HTMLElement): string => {
      const nativeTitle = el.getAttribute("title");
      if (nativeTitle && nativeTitle.trim()) {
        el.setAttribute("data-tooltip", nativeTitle);
        el.removeAttribute("title");
        return nativeTitle.trim();
      }
      return (el.getAttribute("data-tooltip") || "").trim();
    };

    const handleMouseOver = (e: MouseEvent) => {
      const target = e.target as HTMLElement | null;
      if (!target || typeof target.closest !== "function") {
        hideTooltip();
        return;
      }
      const host = target.closest<HTMLElement>("[title], [data-tooltip]");
      if (!host) {
        if (activeElRef.current) hideTooltip();
        return;
      }
      const text = stealNativeTitle(host);
      if (!text) {
        hideTooltip();
        return;
      }
      if (activeElRef.current === host) return;

      clearTimer();
      activeElRef.current = host;
      timerRef.current = window.setTimeout(() => {
        if (activeElRef.current === host && document.contains(host)) {
          setTooltip({ text, rect: host.getBoundingClientRect(), el: host });
        }
      }, 160);
    };

    const handleMouseOut = (e: MouseEvent) => {
      const active = activeElRef.current;
      if (!active) return;
      const related = e.relatedTarget as Node | null;
      if (related && active.contains(related)) return;
      hideTooltip();
    };

    const handleAnyDismiss = () => {
      hideTooltip();
    };

    const observer = new MutationObserver((mutations) => {
      for (const m of mutations) {
        if (m.type === "attributes" && m.attributeName === "title" && m.target instanceof HTMLElement) {
          const el = m.target;
          const t = el.getAttribute("title");
          if (t && t.trim()) {
            el.setAttribute("data-tooltip", t);
            el.removeAttribute("title");
            if (activeElRef.current === el) {
              setTooltip((prev) => (prev ? { ...prev, text: t.trim() } : prev));
            }
          }
        }
      }
    });

    observer.observe(document.body, {
      attributes: true,
      attributeFilter: ["title"],
      subtree: true,
    });

    document.addEventListener("mouseover", handleMouseOver, true);
    document.addEventListener("mouseout", handleMouseOut, true);
    document.addEventListener("mousedown", handleAnyDismiss, true);
    document.addEventListener("scroll", handleAnyDismiss, true);
    window.addEventListener("keydown", handleAnyDismiss, true);
    window.addEventListener("blur", handleAnyDismiss);

    return () => {
      clearTimer();
      observer.disconnect();
      document.removeEventListener("mouseover", handleMouseOver, true);
      document.removeEventListener("mouseout", handleMouseOut, true);
      document.removeEventListener("mousedown", handleAnyDismiss, true);
      document.removeEventListener("scroll", handleAnyDismiss, true);
      window.removeEventListener("keydown", handleAnyDismiss, true);
      window.removeEventListener("blur", handleAnyDismiss);
    };
  }, []);

  useLayoutEffect(() => {
    if (!tooltip || !boxRef.current) {
      setCoords(null);
      return;
    }
    const boxRect = boxRef.current.getBoundingClientRect();
    const pad = 10;
    const gap = 8;
    const { rect } = tooltip;

    let left = rect.left + rect.width / 2 - boxRect.width / 2;
    left = Math.max(pad, Math.min(window.innerWidth - boxRect.width - pad, left));

    let top = rect.top - boxRect.height - gap;
    if (top < pad) {
      top = Math.min(window.innerHeight - boxRect.height - pad, rect.bottom + gap);
    }

    setCoords({ left, top });
  }, [tooltip]);

  if (!tooltip) return null;

  return createPortal(
    <div
      ref={boxRef}
      role="tooltip"
      style={{
        left: coords ? coords.left : -9999,
        top: coords ? coords.top : -9999,
        opacity: coords ? 1 : 0,
      }}
      className="fixed z-[9999] pointer-events-none max-w-[300px] px-2.5 py-1.5 rounded-lg bg-brand-card/95 backdrop-blur-sm border border-brand-accent/75 text-brand-text text-[11px] leading-snug font-medium shadow-2xl whitespace-normal break-words transition-opacity duration-100"
    >
      {tooltip.text}
    </div>,
    document.body
  );
};
