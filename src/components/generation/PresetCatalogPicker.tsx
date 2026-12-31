import React, { useEffect, useRef, useState } from "react";
import {
  Camera,
  Sparkles,
  Dumbbell,
  Palette,
  Smartphone,
  Film,
  Sun,
  Clock,
  Shirt,
  Grid2x2,
  Maximize2,
  Type,
  Wand2,
  EyeOff,
  Scissors,
  ChevronDown,
} from "lucide-react";
import {
  ActivePresetKind,
  PRESET_CATALOG_LIST,
  PRESET_CATALOG_META,
  PresetCategory,
} from "../../types/generation";
import { useI18n } from "../../i18n";

interface PresetCatalogPickerProps {
  activePreset: ActivePresetKind;
  onSelectPreset: (kind: ActivePresetKind) => void;
  disabled?: boolean;
}

const CATEGORIES: Array<{ id: PresetCategory; labelKey: string }> = [
  { id: "all", labelKey: "presets.picker.catAll" },
  { id: "body_outfit", labelKey: "presets.picker.catBodyOutfit" },
  { id: "style", labelKey: "presets.picker.catStyle" },
  { id: "light_photo", labelKey: "presets.picker.catLightPhoto" },
  { id: "utility", labelKey: "presets.picker.catUtility" },
];

export function renderPresetIcon(kind: ActivePresetKind, className = "w-4 h-4") {
  switch (kind) {
    case "art2real":
      return <Camera className={className} />;
    case "adonis_restore":
      return <Sparkles className={className} />;
    case "ideogram_restore_4mp":
      return <Maximize2 className={className} />;
    case "ideogram_skin_degloss":
      return <Wand2 className={className} />;
    case "ideogram_text_poster_edit":
      return <Type className={className} />;
    case "muscle_body":
      return <Dumbbell className={className} />;
    case "photo2anime":
      return <Palette className={className} />;
    case "make_selfie":
      return <Smartphone className={className} />;
    case "candid_film":
      return <Film className={className} />;
    case "cinema_relight":
      return <Sun className={className} />;
    case "age_shift":
      return <Clock className={className} />;
    case "outfit_change":
      return <Shirt className={className} />;
    case "pixel_art_clean":
      return <Grid2x2 className={className} />;
    case "decensor":
      return <EyeOff className={className} />;
    case "remove_bg":
      return <Scissors className={className} />;
  }
}

export const PresetCatalogPicker: React.FC<PresetCatalogPickerProps> = ({
  activePreset,
  onSelectPreset,
  disabled = false,
}) => {
  const { t } = useI18n();
  const [open, setOpen] = useState(false);
  const [category, setCategory] = useState<PresetCategory>("all");
  const rootRef = useRef<HTMLDivElement>(null);

  useEffect(() => {
    if (!open) return;
    const onDown = (e: MouseEvent) => {
      if (rootRef.current && !rootRef.current.contains(e.target as Node)) {
        setOpen(false);
      }
    };
    const onKey = (e: KeyboardEvent) => {
      if (e.key === "Escape") setOpen(false);
    };
    window.addEventListener("mousedown", onDown);
    window.addEventListener("keydown", onKey);
    return () => {
      window.removeEventListener("mousedown", onDown);
      window.removeEventListener("keydown", onKey);
    };
  }, [open]);

  const current = PRESET_CATALOG_META[activePreset] || PRESET_CATALOG_META.art2real;
  const visibleItems =
    category === "all"
      ? PRESET_CATALOG_LIST
      : PRESET_CATALOG_LIST.filter((p) => p.category === category);

  return (
    <div ref={rootRef} className="relative">
      <button
        type="button"
        disabled={disabled}
        aria-expanded={open}
        aria-haspopup="listbox"
        onClick={() => setOpen((v) => !v)}
        className="w-full px-3 py-2 rounded-xl border border-brand-border bg-brand-card hover:border-brand-accent/60 transition-colors flex items-center justify-between gap-2 text-left cursor-pointer disabled:opacity-50"
      >
        <div className="flex items-center gap-2.5 min-w-0">
          <div className="w-7 h-7 rounded-lg bg-brand-accent/15 border border-brand-accent/35 text-brand-accent flex items-center justify-center shrink-0">
            {renderPresetIcon(current.id, "w-3.5 h-3.5")}
          </div>
          <div className="min-w-0">
            <div className="flex items-center gap-1.5">
              <span className="text-xs font-bold text-brand-text truncate">{t(`presets.catalog.${current.id}.name` as any)}</span>
              {current.hasBadge && (
                <span className="text-[9px] font-mono font-bold px-1.5 py-0.2 rounded bg-brand-accent/15 text-brand-accent border border-brand-accent/35 shrink-0">
                  {t(`presets.catalog.${current.id}.badge` as any)}
                </span>
              )}
            </div>
            <div className="text-[10px] text-brand-muted truncate">{t(`presets.catalog.${current.id}.shortDesc` as any)}</div>
          </div>
        </div>
        <div className="flex items-center gap-1 text-[10px] font-semibold text-brand-muted shrink-0 pl-1">
          <span>{t("presets.picker.allCount", { count: PRESET_CATALOG_LIST.length })}</span>
          <ChevronDown
            className={`w-3.5 h-3.5 transition-transform ${open ? "rotate-180 text-brand-accent" : ""}`}
          />
        </div>
      </button>

      {open && (
        <div
          role="listbox"
          aria-label={t("presets.picker.catalogAria")}
          className="absolute left-0 right-0 top-full mt-1.5 z-40 rounded-xl border border-brand-border bg-brand-card shadow-[0_25px_50px_-12px_rgba(0,0,0,0.85)] p-2.5 flex flex-col gap-2 max-h-[380px]"
        >
          <div className="flex flex-wrap gap-1 shrink-0">
            {CATEGORIES.map((cat) => {
              const isAct = category === cat.id;
              return (
                <button
                  key={cat.id}
                  type="button"
                  onClick={() => setCategory(cat.id)}
                  className={`px-2 py-1 rounded-md text-[10px] font-semibold border transition-colors cursor-pointer ${
                    isAct
                      ? "bg-brand-accent/15 text-brand-accent border-brand-accent/50"
                      : "bg-brand-input/50 text-brand-muted border-brand-border hover:text-brand-text"
                  }`}
                >
                  {t(cat.labelKey as any, { count: PRESET_CATALOG_LIST.length })}
                </button>
              );
            })}
          </div>

          <div className="grid grid-cols-2 gap-1.5 overflow-y-auto pr-0.5">
            {visibleItems.map((item) => {
              const isSelected = item.id === activePreset;
              return (
                <button
                  key={item.id}
                  type="button"
                  role="option"
                  aria-selected={isSelected}
                  onClick={() => {
                    onSelectPreset(item.id);
                    setOpen(false);
                  }}
                  className={`px-2.5 py-2 rounded-lg border text-left transition-colors cursor-pointer flex flex-col gap-0.5 ${
                    isSelected
                      ? "bg-brand-accent/15 border-brand-accent text-brand-text"
                      : "bg-brand-input/40 border-brand-border text-brand-muted hover:text-brand-text hover:border-brand-muted/70"
                  }`}
                >
                  <div className="flex items-center justify-between gap-1">
                    <span
                      className={`inline-flex items-center gap-1.5 text-[11px] font-bold truncate ${
                        isSelected ? "text-brand-accent" : "text-brand-text"
                      }`}
                    >
                      <span className="shrink-0 text-brand-accent">
                        {renderPresetIcon(item.id, "w-3 h-3")}
                      </span>
                      <span className="truncate">{t(`presets.catalog.${item.id}.name` as any)}</span>
                    </span>
                    {item.hasBadge && (
                      <span className="text-[9px] font-mono px-1 rounded bg-brand-accent/15 text-brand-accent shrink-0">
                        {t(`presets.catalog.${item.id}.badge` as any)}
                      </span>
                    )}
                  </div>
                  <span className="text-[10px] text-brand-muted leading-tight line-clamp-2">
                    {t(`presets.catalog.${item.id}.shortDesc` as any)}
                  </span>
                </button>
              );
            })}
          </div>
        </div>
      )}
    </div>
  );
};
