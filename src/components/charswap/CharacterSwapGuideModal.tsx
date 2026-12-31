import React, { useEffect, useState } from "react";
import {
  X,
  ChevronLeft,
  ChevronRight,
  Film,
  Wand2,
  ScanFace,
  Sparkles,
  CheckCircle2,
  Lightbulb,
} from "lucide-react";
import { ThemedGuideSvg } from "../modals/ThemedGuideSvg";
import { useI18n } from "../../i18n";

interface CharacterSwapGuideModalProps {
  open: boolean;
  onClose: () => void;
}

interface GuideStep {
  id: number;
  badgeKey: string;
  pillKey: string;
  titleKey: string;
  subtitleKey: string;
  image: string;
  icon: React.ElementType;
  bulletKeys: string[];
  tipKey: string;
}

const GUIDE_STEPS: GuideStep[] = [
  {
    id: 1,
    badgeKey: "video.charSwapGuide.step1Badge",
    pillKey: "video.charSwapGuide.step1Pill",
    titleKey: "video.charSwapGuide.step1Title",
    subtitleKey: "video.charSwapGuide.step1Sub",
    image: "/guides/charswap/step1_video_hero.svg",
    icon: Film,
    bulletKeys: [
      "video.charSwapGuide.step1B1",
      "video.charSwapGuide.step1B2",
      "video.charSwapGuide.step1B3",
      "video.charSwapGuide.step1B4",
    ],
    tipKey: "video.charSwapGuide.step1Tip",
  },
  {
    id: 2,
    badgeKey: "video.charSwapGuide.step2Badge",
    pillKey: "video.charSwapGuide.step2Pill",
    titleKey: "video.charSwapGuide.step2Title",
    subtitleKey: "video.charSwapGuide.step2Sub",
    image: "/guides/charswap/step2_first_frame.svg",
    icon: Wand2,
    bulletKeys: [
      "video.charSwapGuide.step2B1",
      "video.charSwapGuide.step2B2",
      "video.charSwapGuide.step2B3",
    ],
    tipKey: "video.charSwapGuide.step2Tip",
  },
  {
    id: 3,
    badgeKey: "video.charSwapGuide.step3Badge",
    pillKey: "video.charSwapGuide.step3Pill",
    titleKey: "video.charSwapGuide.step3Title",
    subtitleKey: "video.charSwapGuide.step3Sub",
    image: "/guides/charswap/step3_mask_tools.svg",
    icon: ScanFace,
    bulletKeys: [
      "video.charSwapGuide.step3B1",
      "video.charSwapGuide.step3B2",
      "video.charSwapGuide.step3B3",
    ],
    tipKey: "video.charSwapGuide.step3Tip",
  },
  {
    id: 4,
    badgeKey: "video.charSwapGuide.step4Badge",
    pillKey: "video.charSwapGuide.step4Pill",
    titleKey: "video.charSwapGuide.step4Title",
    subtitleKey: "video.charSwapGuide.step4Sub",
    image: "/guides/charswap/step4_long_result.svg",
    icon: Sparkles,
    bulletKeys: [
      "video.charSwapGuide.step4B1",
      "video.charSwapGuide.step4B2",
      "video.charSwapGuide.step4B3",
    ],
    tipKey: "video.charSwapGuide.step4Tip",
  },
];

export const CharacterSwapGuideModal: React.FC<CharacterSwapGuideModalProps> = ({
  open,
  onClose,
}) => {
  const { t } = useI18n();
  const [stepIdx, setStepIdx] = useState(0);

  useEffect(() => {
    if (!open) return;
    const onKeyDown = (e: KeyboardEvent) => {
      if (e.key === "Escape") {
        onClose();
      }
    };
    window.addEventListener("keydown", onKeyDown);
    return () => window.removeEventListener("keydown", onKeyDown);
  }, [open, onClose]);

  if (!open) return null;

  const step = GUIDE_STEPS[stepIdx];
  const StepIcon = step.icon;
  const isFirst = stepIdx === 0;
  const isLast = stepIdx === GUIDE_STEPS.length - 1;

  return (
    <div
      role="dialog"
      aria-modal="true"
      aria-label={t("video.charSwapGuide.dialogAria")}
      className="fixed inset-0 z-[60] bg-black/75 backdrop-blur-sm flex items-center justify-center p-4"
      onClick={onClose}
    >
      <div
        className="bg-brand-card border border-brand-border rounded-2xl max-w-2xl w-full max-h-[90vh] flex flex-col overflow-hidden shadow-2xl"
        onClick={(e) => e.stopPropagation()}
      >
        {/* Header */}
        <div className="flex items-center justify-between px-5 py-3.5 border-b border-brand-border shrink-0">
          <div className="flex items-center gap-2.5">
            <div className="w-8 h-8 rounded-lg bg-brand-accent/15 border border-brand-accent/35 flex items-center justify-center">
              <StepIcon className="w-4 h-4 text-brand-accent" />
            </div>
            <div>
              <h2 className="text-sm font-bold text-brand-text">
                {t("video.charSwapGuide.title")}
              </h2>
              <p className="text-[11px] text-brand-muted">
                {t("video.charSwapGuide.subtitle")}
              </p>
            </div>
          </div>
          <button
            type="button"
            onClick={onClose}
            className="p-1.5 rounded-lg text-brand-muted hover:text-brand-text hover:bg-brand-surface transition-colors cursor-pointer"
            aria-label={t("video.charSwapGuide.close")}
            title={t("video.charSwapGuide.close")}
          >
            <X className="w-4 h-4" />
          </button>
        </div>

        {/* Step pills navigation */}
        <div className="grid grid-cols-4 gap-1.5 px-5 pt-3 shrink-0">
          {GUIDE_STEPS.map((s, idx) => {
            const active = idx === stepIdx;
            return (
              <button
                key={s.id}
                type="button"
                onClick={() => setStepIdx(idx)}
                className={`py-1.5 px-2 rounded-lg text-[11px] font-semibold border transition-colors cursor-pointer truncate ${
                  active
                    ? "bg-brand-accent/15 border-brand-accent text-brand-accent"
                    : "bg-brand-surface border-brand-border text-brand-muted hover:text-brand-text"
                }`}
              >
                {t(s.pillKey as any)}
              </button>
            );
          })}
        </div>

        {/* Body */}
        <div className="p-5 overflow-y-auto space-y-4">
          {/* Illustration */}
          <div className="relative rounded-xl overflow-hidden border border-brand-border bg-brand-black aspect-video">
            <ThemedGuideSvg src={step.image} alt={t(step.titleKey as any)} />
            <span className="absolute top-3 left-3 px-2.5 py-1 rounded-md bg-brand-card/90 border border-brand-border text-brand-text text-[11px] font-bold shadow-sm">
              {t(step.badgeKey as any)}
            </span>
          </div>

          {/* Title & bullets */}
          <div className="space-y-1">
            <h3 className="text-base font-bold text-brand-text">{t(step.titleKey as any)}</h3>
            <p className="text-xs text-brand-muted">{t(step.subtitleKey as any)}</p>
          </div>

          <ul className="space-y-2">
            {step.bulletKeys.map((bKey, i) => (
              <li key={i} className="flex items-start gap-2.5 text-xs text-brand-text leading-relaxed">
                <CheckCircle2 className="w-4 h-4 text-emerald-400 shrink-0 mt-0.5" />
                <span>{t(bKey as any)}</span>
              </li>
            ))}
          </ul>

          {/* Pro Tip */}
          <div className="rounded-xl bg-brand-accent/10 border border-brand-accent/30 p-3 flex items-start gap-2.5 text-xs text-brand-text leading-relaxed">
            <Lightbulb className="w-4 h-4 text-brand-accent shrink-0 mt-0.5" />
            <span>{t(step.tipKey as any)}</span>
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
            {t("video.charSwapGuide.back")}
          </button>

          <div className="flex items-center gap-1.5">
            {GUIDE_STEPS.map((s, idx) => (
              <span
                key={s.id}
                className={`h-1.5 rounded-full transition-all ${
                  idx === stepIdx ? "w-5 bg-brand-accent" : "w-1.5 bg-brand-border"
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
              {t("video.charSwapGuide.done")}
            </button>
          ) : (
            <button
              type="button"
              onClick={() => setStepIdx((i) => Math.min(GUIDE_STEPS.length - 1, i + 1))}
              className="px-4 py-1.5 rounded-lg bg-brand-accent hover:bg-brand-accent-hover text-black text-xs font-bold flex items-center gap-1 transition-colors cursor-pointer"
            >
              {t("video.charSwapGuide.next")}
              <ChevronRight className="w-3.5 h-3.5" />
            </button>
          )}
        </div>
      </div>
    </div>
  );
};
