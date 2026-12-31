export const LAYOUT_STORAGE_KEYS = {
  sidebarWidth: "xaxix_layout_sidebar_width",
  promptPanelWidth: "xaxix_layout_prompt_panel_width",
  consoleHeight: "xaxix_layout_console_height",
  userPromptHeight: "xaxix_layout_user_prompt_h",
  enPromptHeight: "xaxix_layout_en_prompt_h",
} as const;

export function readStoredSize(
  key: string,
  fallback: number,
  min: number,
  max: number
): number {
  try {
    const raw = window.localStorage.getItem(key);
    if (!raw) return fallback;
    const parsed = Number(raw);
    if (!Number.isFinite(parsed)) return fallback;
    return Math.max(min, Math.min(max, Math.round(parsed)));
  } catch {
    return fallback;
  }
}

export function writeStoredSize(key: string, value: number): void {
  try {
    window.localStorage.setItem(key, String(Math.round(value)));
  } catch {
    // Ignore storage quota errors
  }
}

export function startDragResize(options: {
  axis: "x" | "y";
  initialSize: number;
  min: number;
  max: number;
  invert?: boolean;
  startClientPos: number;
  onResize: (nextSize: number) => void;
  onCommit?: (finalSize: number) => void;
}): void {
  const { axis, initialSize, min, max, invert, startClientPos, onResize, onCommit } = options;
  let latestSize = initialSize;

  const prevUserSelect = document.body.style.userSelect;
  const prevCursor = document.body.style.cursor;
  document.body.style.userSelect = "none";
  document.body.style.cursor = axis === "x" ? "col-resize" : "row-resize";

  const handleMove = (ev: MouseEvent) => {
    const currentPos = axis === "x" ? ev.clientX : ev.clientY;
    const delta = invert ? startClientPos - currentPos : currentPos - startClientPos;
    latestSize = Math.max(min, Math.min(max, Math.round(initialSize + delta)));
    onResize(latestSize);
  };

  const handleUp = () => {
    document.body.style.userSelect = prevUserSelect;
    document.body.style.cursor = prevCursor;
    window.removeEventListener("mousemove", handleMove);
    window.removeEventListener("mouseup", handleUp);
    onCommit?.(latestSize);
  };

  window.addEventListener("mousemove", handleMove);
  window.addEventListener("mouseup", handleUp);
}
