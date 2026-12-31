import React, { useEffect, useState } from "react";
import {
  X,
  ChevronLeft,
  ChevronRight,
  CheckCircle2,
  Lightbulb,
  Image as ImageIcon,
  Images,
  Paintbrush,
  UserSquare2,
  Film,
  Clapperboard,
  ArrowLeftRight,
  Layers,
  Sparkles,
} from "lucide-react";
import { getStudioGuide, type StudioGuideId } from "../../data/studioGuides";
import { ThemedGuideSvg } from "./ThemedGuideSvg";
import { useI18n } from "../../i18n";

export interface StudioGuideModalProps {
  guideId: StudioGuideId | null;
  onClose: () => void;
}

const GUIDE_ICONS: Record<StudioGuideId, React.ElementType> = {
  txt2img: ImageIcon,
  ref2img: Images,
  edit: Paintbrush,
  charsheet: UserSquare2,
  txt2vid: Film,
  img2vid: Clapperboard,
  first_last: ArrowLeftRight,
  ref2va: Layers,
  remaster2k: Sparkles,
};

export const StudioGuideModal: React.FC<StudioGuideModalProps> = ({
  guideId,
  onClose,
}) => {
  const { t } = useI18n();
  const [stepIdx, setStepIdx] = useState(0);

  const guide = guideId ? getStudioGuide(guideId, t as any) : null;
  const totalSteps = guide ? guide.steps.length : 0;

  useEffect(() => {
    setStepIdx(0);
  }, [guideId]);

  useEffect(() => {
    if (!guide) return;

    const handleKeyDown = (e: KeyboardEvent) => {
      if (e.key === "Escape") {
        e.preventDefault();
        onClose();
      } else if (e.key === "ArrowLeft") {
        e.preventDefault();
        setStepIdx((i) => Math.max(0, i - 1));
      } else if (e.key === "ArrowRight") {
        e.preventDefault();
        setStepIdx((i) => Math.min(totalSteps - 1, i + 1));
      }
    };

    window.addEventListener("keydown", handleKeyDown);
    return () => window.removeEventListener("keydown", handleKeyDown);
  }, [guide, totalSteps, onClose]);

  if (!guideId || !guide) return null;

  const safeIdx = Math.min(stepIdx, guide.steps.length - 1);
  const step = guide.steps[safeIdx];
  const HeaderIcon = GUIDE_ICONS[guideId];
  const isFirst = safeIdx === 0;
  const isLast = safeIdx === guide.steps.length - 1;

  return (
    <div
      role="dialog"
      aria-modal="true"
      className="fixed inset-0 z-50 bg-black/75 backdrop-blur-sm flex items-center justify-center p-4"
      onClick={onClose}
    >
      <div
        className="bg-brand-card border border-brand-border rounded-2xl max-w-2xl w-full max-h-[90vh] flex flex-col overflow-hidden shadow-2xl"
        onClick={(e) => e.stopPropagation()}
      >
        {/* Header */}
        <div className="flex items-center justify-between px-5 py-3.5 border-b border-brand-border shrink-0">
          <div className="flex items-center gap-2.5 min-w-0">
            <div className="w-8 h-8 rounded-lg bg-brand-accent/15 border border-brand-accent/35 flex items-center justify-center shrink-0">
              <HeaderIcon className="w-4 h-4 text-brand-accent" />
            </div>
            <div className="min-w-0">
              <h2 className="text-sm font-bold text-brand-text truncate">
                {guide.title}
              </h2>
              <p className="text-[11px] text-brand-muted truncate">
                {guide.subtitle}
              </p>
            </div>
          </div>
          <button
            type="button"
            onClick={onClose}
            className="p-1.5 rounded-lg text-brand-muted hover:text-brand-text hover:bg-brand-surface transition-colors cursor-pointer shrink-0"
            title={t("guide.modal.close")}
          >
            <X className="w-4 h-4" />
          </button>
        </div>

        {/* Step pills navigation */}
        <div className="grid grid-cols-3 gap-1.5 px-5 pt-3 shrink-0">
          {guide.steps.map((s, idx) => {
            const active = idx === safeIdx;
            return (
              <button
                key={s.id}
                type="button"
                onClick={() => setStepIdx(idx)}
                className={`py-1.5 px-2.5 rounded-lg text-[11px] font-semibold border transition-colors cursor-pointer truncate ${
                  active
                    ? "bg-brand-accent/15 border-brand-accent text-brand-accent"
                    : "bg-brand-surface border-brand-border text-brand-muted hover:text-brand-text"
                }`}
                title={s.title}
              >
                {idx + 1}. {s.title}
              </button>
            );
          })}
        </div>

        {/* Body */}
        <div className="p-5 overflow-y-auto space-y-4">
          {/* Illustration */}
          <div className="relative rounded-xl overflow-hidden border border-brand-border bg-brand-black aspect-video">
            <ThemedGuideSvg
              src={step.image}
              alt={step.title}
              fallback={
                <div className="w-full h-full flex flex-col items-center justify-center gap-2 bg-brand-surface text-brand-muted">
                  <div className="w-11 h-11 rounded-xl bg-brand-card border border-brand-border flex items-center justify-center">
                    <HeaderIcon className="w-5 h-5 text-brand-accent/80" />
                  </div>
                  <span className="text-xs font-medium text-brand-muted">
                    {t("guide.modal.stepIllustration", { step: safeIdx + 1 })}
                  </span>
                </div>
              }
            />
            <span className="absolute top-3 left-3 px-2.5 py-1 rounded-md bg-brand-card/90 border border-brand-border text-brand-text text-[11px] font-bold shadow-sm">
              {step.badge}
            </span>
          </div>

          {/* Title & subtitle */}
          <div className="space-y-1">
            <h3 className="text-base font-bold text-brand-text">{step.title}</h3>
            <p className="text-xs text-brand-muted">{step.subtitle}</p>
          </div>

          {/* Bullets */}
          <ul className="space-y-2">
            {step.bullets.map((b, i) => (
              <li
                key={i}
                className="flex items-start gap-2.5 text-xs text-brand-text leading-relaxed"
              >
                <CheckCircle2 className="w-4 h-4 text-emerald-400 shrink-0 mt-0.5" />
                <span>{b}</span>
              </li>
            ))}
          </ul>

          {/* Pro Tip */}
          <div className="rounded-xl bg-brand-accent/10 border border-brand-accent/30 p-3 flex items-start gap-2.5 text-xs text-brand-text leading-relaxed">
            <Lightbulb className="w-4 h-4 text-brand-accent shrink-0 mt-0.5" />
            <span>{step.tip}</span>
          </div>
        </div>

        {/* Footer */}
        <div className="flex items-center justify-between px-5 py-3.5 border-t border-brand-border bg-brand-surface/50 shrink-0">
          <button
            type="button"
            disabled={isFirst}
            onClick={() => setStepIdx((i) => Math.max(0, i - 1))}
            className="px-3 py-1.5 rounded-lg bg-brand-surface hover:bg-brand-border/60 border border-brand-border text-xs font-medium text-brand-text flex items-center gap-1 transition-colors cursor-pointer disabled:opacity-40 disabled:cursor-not-allowed"
          >
            <ChevronLeft className="w-3.5 h-3.5" />
            {t("guide.modal.back")}
          </button>

          <div className="flex items-center gap-1.5">
            {guide.steps.map((s, idx) => (
              <span
                key={s.id}
                className={`h-1.5 rounded-full transition-all ${
                  idx === safeIdx ? "w-5 bg-brand-accent" : "w-1.5 bg-brand-border"
                }`}
              />
            ))}
          </div>

          {isLast ? (
            <button
              type="button"
              onClick={onClose}
              className="px-4 py-1.5 rounded-lg bg-brand-accent hover:bg-brand-accent-hover text-black text-xs font-bold transition-colors cursor-pointer"
            >
              {t("guide.modal.gotIt")}
            </button>
          ) : (
            <button
              type="button"
              onClick={() =>
                setStepIdx((i) => Math.min(guide.steps.length - 1, i + 1))
              }
              className="px-4 py-1.5 rounded-lg bg-brand-accent hover:bg-brand-accent-hover text-black text-xs font-bold flex items-center gap-1 transition-colors cursor-pointer"
            >
              {t("guide.modal.next")}
              <ChevronRight className="w-3.5 h-3.5" />
            </button>
          )}
        </div>
      </div>
    </div>
  );
};
