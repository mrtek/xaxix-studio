import { useEffect, useRef, useState } from "react";
import { RefSlotProcessMode } from "../types/generation";
import { extractHumanParseCutout } from "../utils/tauri";

export interface SlotCutoutPreviewState {
  previews: Record<number, string>;
  fallbacks: Record<number, string>;
  busySlots: Record<number, boolean>;
  isAnyBusy: boolean;
}

/**
 * Manages asynchronous WYSIWYG transparent cutout previews for an array of
 * reference slots (`Ref2Img` 1..10 or `Edit` extra refs 1..3) with stale-request guards.
 */
export function useSlotCutoutPreviews(
  sources: string[],
  modes: RefSlotProcessMode[],
  workspacePath: string | undefined,
  isHumanParserInstalled: boolean | undefined,
  onBusyChange?: (busy: boolean) => void
): SlotCutoutPreviewState {
  const [previews, setPreviews] = useState<Record<number, string>>({});
  const [fallbacks, setFallbacks] = useState<Record<number, string>>({});
  const [busySlots, setBusySlots] = useState<Record<number, boolean>>({});
  const reqIdsRef = useRef<Record<number, number>>({});
  const lastKeysRef = useRef<Record<number, string>>({});

  const slotCount = Math.max(sources.length, modes.length);
  const signature = Array.from({ length: slotCount }, (_, i) => {
    const s = sources[i] || "";
    const m = modes[i] || "as_is";
    return `${i}:${m}:${s.length}:${s.slice(0, 64)}`;
  }).join("|");

  useEffect(() => {
    const nextKeys: Record<number, string> = {};

    for (let i = 0; i < slotCount; i++) {
      const src = (sources[i] || "").trim();
      const mode: RefSlotProcessMode = modes[i] || "as_is";
      const key = `${mode}::${src}`;
      nextKeys[i] = key;

      if (!src || mode === "as_is" || !workspacePath || !isHumanParserInstalled) {
        if (lastKeysRef.current[i] !== key) {
          reqIdsRef.current[i] = (reqIdsRef.current[i] || 0) + 1;
          setPreviews((prev) => {
            if (!(i in prev)) return prev;
            const copy = { ...prev };
            delete copy[i];
            return copy;
          });
          setFallbacks((prev) => {
            if (!(i in prev)) return prev;
            const copy = { ...prev };
            delete copy[i];
            return copy;
          });
          setBusySlots((prev) => {
            if (!prev[i]) return prev;
            const copy = { ...prev };
            delete copy[i];
            return copy;
          });
        }
        continue;
      }

      if (lastKeysRef.current[i] === key) {
        continue;
      }

      const reqId = (reqIdsRef.current[i] || 0) + 1;
      reqIdsRef.current[i] = reqId;

      setBusySlots((prev) => ({ ...prev, [i]: true }));
      setFallbacks((prev) => {
        if (!(i in prev)) return prev;
        const copy = { ...prev };
        delete copy[i];
        return copy;
      });

      void extractHumanParseCutout({
        workspace_path: workspacePath,
        image_source: src,
        mode,
        transparent_preview: true,
      })
        .then((res) => {
          if (reqIdsRef.current[i] !== reqId) return;
          if (res.fallback_used) {
            setPreviews((prev) => {
              const copy = { ...prev };
              delete copy[i];
              return copy;
            });
            setFallbacks((prev) => ({
              ...prev,
              [i]:
                res.fallback_reason ||
                "Не удалось чётко отделить область — используется исходник целиком",
            }));
          } else {
            setPreviews((prev) => ({ ...prev, [i]: res.preview_data_url }));
            setFallbacks((prev) => {
              const copy = { ...prev };
              delete copy[i];
              return copy;
            });
          }
        })
        .catch(() => {
          if (reqIdsRef.current[i] !== reqId) return;
          setPreviews((prev) => {
            const copy = { ...prev };
            delete copy[i];
            return copy;
          });
        })
        .finally(() => {
          if (reqIdsRef.current[i] === reqId) {
            setBusySlots((prev) => {
              const copy = { ...prev };
              delete copy[i];
              return copy;
            });
          }
        });
    }

    lastKeysRef.current = nextKeys;
  }, [signature, workspacePath, isHumanParserInstalled]);

  const isAnyBusy = Object.values(busySlots).some(Boolean);

  useEffect(() => {
    onBusyChange?.(isAnyBusy);
    return () => {
      if (isAnyBusy) onBusyChange?.(false);
    };
  }, [isAnyBusy, onBusyChange]);

  return { previews, fallbacks, busySlots, isAnyBusy };
}
