import React, { useEffect, useMemo, useRef, useState } from "react";
import {
  Search,
  Image as ImageIcon,
  Video,
  Clapperboard,
  FolderHeart,
  Users,
  Sliders,
  Settings,
  Sparkles,
  Trash2,
  X,
} from "lucide-react";
import { useI18n } from "../../i18n";

export interface CommandPaletteAction {
  id: string;
  label: string;
  group: string;
  keywords: string;
  icon: "image" | "video" | "director" | "gallery" | "characters" | "loras" | "settings" | "preset" | "memory";
  onSelect: () => void;
}

interface CommandPaletteModalProps {
  isOpen: boolean;
  onClose: () => void;
  actions: CommandPaletteAction[];
}

const renderActionIcon = (kind: CommandPaletteAction["icon"]) => {
  const cls = "w-4 h-4 text-brand-accent shrink-0";
  switch (kind) {
    case "image":
      return <ImageIcon className={cls} />;
    case "video":
      return <Video className={cls} />;
    case "director":
      return <Clapperboard className={cls} />;
    case "gallery":
      return <FolderHeart className={cls} />;
    case "characters":
      return <Users className={cls} />;
    case "loras":
      return <Sliders className={cls} />;
    case "settings":
      return <Settings className={cls} />;
    case "preset":
      return <Sparkles className={cls} />;
    case "memory":
      return <Trash2 className={cls} />;
  }
};

export const CommandPaletteModal: React.FC<CommandPaletteModalProps> = ({
  isOpen,
  onClose,
  actions,
}) => {
  const { t } = useI18n();
  const [query, setQuery] = useState("");
  const [activeIdx, setActiveIdx] = useState(0);
  const inputRef = useRef<HTMLInputElement | null>(null);

  useEffect(() => {
    if (!isOpen) return;
    setQuery("");
    setActiveIdx(0);
    const timer = window.setTimeout(() => inputRef.current?.focus(), 20);
    return () => window.clearTimeout(timer);
  }, [isOpen]);

  const filtered = useMemo(() => {
    const q = query.trim().toLowerCase();
    if (!q) return actions;
    return actions.filter(
      (a) =>
        a.label.toLowerCase().includes(q) ||
        a.group.toLowerCase().includes(q) ||
        a.keywords.toLowerCase().includes(q)
    );
  }, [actions, query]);

  useEffect(() => {
    setActiveIdx(0);
  }, [query]);

  useEffect(() => {
    if (!isOpen) return;
    const onKeyDown = (e: KeyboardEvent) => {
      if (e.key === "Escape") {
        e.preventDefault();
        onClose();
      } else if (e.key === "ArrowDown") {
        e.preventDefault();
        setActiveIdx((prev) => (filtered.length > 0 ? (prev + 1) % filtered.length : 0));
      } else if (e.key === "ArrowUp") {
        e.preventDefault();
        setActiveIdx((prev) =>
          filtered.length > 0 ? (prev - 1 + filtered.length) % filtered.length : 0
        );
      } else if (e.key === "Enter" && filtered[activeIdx]) {
        e.preventDefault();
        const chosen = filtered[activeIdx];
        onClose();
        chosen.onSelect();
      }
    };
    window.addEventListener("keydown", onKeyDown);
    return () => window.removeEventListener("keydown", onKeyDown);
  }, [isOpen, filtered, activeIdx, onClose]);

  if (!isOpen) return null;

  return (
    <div
      role="dialog"
      aria-modal="true"
      className="fixed inset-0 z-[110] bg-black/70 backdrop-blur-sm flex items-start justify-center pt-[14vh] px-4"
      onClick={onClose}
    >
      <div
        className="w-full max-w-lg rounded-2xl bg-brand-card border border-brand-border shadow-2xl overflow-hidden animate-in fade-in zoom-in-95 duration-150"
        onClick={(e) => e.stopPropagation()}
      >
        <div className="flex items-center gap-2.5 px-4 py-3 border-b border-brand-border bg-brand-surface">
          <Search className="w-4 h-4 text-brand-accent shrink-0" />
          <input
            ref={inputRef}
            type="text"
            value={query}
            onChange={(e) => setQuery(e.target.value)}
            placeholder={t("shell.commandPalette.placeholder")}
            className="flex-1 bg-transparent text-sm text-brand-text placeholder:text-brand-muted outline-none"
          />
          <kbd className="hidden sm:inline-block px-1.5 py-0.5 text-[10px] font-mono text-brand-muted bg-brand-input border border-brand-border rounded">
            ESC
          </kbd>
          <button
            type="button"
            onClick={onClose}
            className="p-1 text-brand-muted hover:text-brand-text cursor-pointer"
            title={t("common.close")}
            aria-label={t("common.close")}
          >
            <X className="w-4 h-4" />
          </button>
        </div>

        <div className="max-h-[360px] overflow-y-auto p-2 space-y-0.5">
          {filtered.length === 0 ? (
            <div className="py-8 text-center text-xs text-brand-muted">
              {t("shell.commandPalette.empty", { query })}
            </div>
          ) : (
            filtered.map((item, idx) => {
              const isActive = idx === activeIdx;
              return (
                <button
                  key={item.id}
                  type="button"
                  onMouseEnter={() => setActiveIdx(idx)}
                  onClick={() => {
                    onClose();
                    item.onSelect();
                  }}
                  className={`w-full flex items-center justify-between gap-3 px-3 py-2 rounded-xl text-left transition-colors cursor-pointer ${
                    isActive
                      ? "bg-brand-accent/15 border border-brand-accent/45 text-brand-text"
                      : "border border-transparent text-brand-text hover:bg-brand-surface"
                  }`}
                >
                  <div className="flex items-center gap-2.5 min-w-0">
                    {renderActionIcon(item.icon)}
                    <span className="text-xs font-semibold truncate">{item.label}</span>
                  </div>
                  <span className="text-[10px] font-medium text-brand-muted shrink-0">
                    {item.group}
                  </span>
                </button>
              );
            })
          )}
        </div>

        <div className="px-4 py-2 border-t border-brand-border bg-brand-surface/70 flex items-center justify-between text-[10px] text-brand-muted">
          <span>{t("shell.commandPalette.footerHint")}</span>
          <span className="font-mono">Ctrl + K</span>
        </div>
      </div>
    </div>
  );
};
