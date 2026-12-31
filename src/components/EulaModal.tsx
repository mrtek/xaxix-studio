import React, { useState } from "react";
import { Check, LogOut, ShieldAlert } from "lucide-react";
import { useI18n } from "../i18n";

export const CURRENT_EULA_VERSION = "1.0";

interface EulaModalProps {
  onAccept: (version: string) => Promise<void> | void;
  onExit: () => Promise<void> | void;
}

export const EulaModal: React.FC<EulaModalProps> = ({ onAccept, onExit }) => {
  const { lang, setLang, t } = useI18n();
  const [ageConfirmed, setAgeConfirmed] = useState(false);
  const [termsAccepted, setTermsAccepted] = useState(false);
  const [isSubmitting, setIsSubmitting] = useState(false);
  const [errorMsg, setErrorMsg] = useState<string | null>(null);

  const canAccept = ageConfirmed && termsAccepted && !isSubmitting;

  const handleAccept = async () => {
    if (!canAccept) return;
    setErrorMsg(null);
    setIsSubmitting(true);
    try {
      await onAccept(CURRENT_EULA_VERSION);
    } catch (err) {
      setErrorMsg(
        t("modals.eula.errorSave", {
          err: err instanceof Error ? err.message : String(err),
        })
      );
      setIsSubmitting(false);
    }
  };

  return (
    <div
      role="dialog"
      aria-modal="true"
      aria-label={t("modals.eula.ariaLabel")}
      className="fixed inset-0 z-[9999] flex items-center justify-center bg-black/95 backdrop-blur-md p-4 select-none"
    >
      <div className="w-full max-w-2xl max-h-[90vh] flex flex-col rounded-2xl bg-[#1B1B1B] border border-white/10 shadow-2xl overflow-hidden">
        {/* Header */}
        <div className="flex items-start justify-between gap-4 px-6 py-5 border-b border-white/10 bg-[#141414]">
          <div className="flex items-start gap-3 min-w-0">
            <div className="mt-0.5 flex h-10 w-10 shrink-0 items-center justify-center rounded-xl bg-[#FFA31A]/15 border border-[#FFA31A]/30 text-[#FFA31A]">
              <ShieldAlert className="h-5 w-5" />
            </div>
            <div className="min-w-0">
              <div className="flex items-center gap-2 mb-1">
                <span className="inline-flex items-center rounded-md bg-[#FFA31A]/15 px-2 py-0.5 text-[11px] font-bold tracking-wide text-[#FFA31A] border border-[#FFA31A]/25">
                  {t("modals.eula.badge", { version: CURRENT_EULA_VERSION })}
                </span>
              </div>
              <h1 className="text-lg font-bold text-white leading-tight">
                {t("modals.eula.title")}
              </h1>
              <p className="mt-1 text-xs text-neutral-400">
                {t("modals.eula.subtitle")}
              </p>
            </div>
          </div>

          <div
            className="flex shrink-0 items-center rounded-lg bg-black/60 border border-white/10 p-0.5 text-xs font-bold"
            role="group"
            aria-label="Language"
          >
            <button
              type="button"
              onClick={() => setLang("ru")}
              className={`px-2.5 py-1 rounded-md transition-colors ${
                lang === "ru"
                  ? "bg-[#FFA31A] text-black"
                  : "text-neutral-400 hover:text-white"
              }`}
            >
              RU
            </button>
            <button
              type="button"
              onClick={() => setLang("en")}
              className={`px-2.5 py-1 rounded-md transition-colors ${
                lang === "en"
                  ? "bg-[#FFA31A] text-black"
                  : "text-neutral-400 hover:text-white"
              }`}
            >
              EN
            </button>
          </div>
        </div>

        {/* Scrollable Terms */}
        <div className="flex-1 overflow-y-auto px-6 py-5 space-y-5 text-sm leading-relaxed text-neutral-200 select-text">
          <section className="space-y-1.5">
            <h2 className="text-sm font-bold text-[#FFA31A]">
              {t("modals.eula.sectionAgeTitle")}
            </h2>
            <p className="text-neutral-300 text-[13px]">
              {t("modals.eula.sectionAgeBody")}
            </p>
          </section>

          <section className="space-y-1.5">
            <h2 className="text-sm font-bold text-[#FFA31A]">
              {t("modals.eula.sectionAupTitle")}
            </h2>
            <p className="text-neutral-300 text-[13px]">
              {t("modals.eula.sectionAupBody")}
            </p>
            <ul className="list-disc pl-5 space-y-1 text-[13px] text-neutral-300">
              <li>{t("modals.eula.sectionAupItem1")}</li>
              <li>{t("modals.eula.sectionAupItem2")}</li>
              <li>{t("modals.eula.sectionAupItem3")}</li>
            </ul>
          </section>

          <section className="space-y-1.5">
            <h2 className="text-sm font-bold text-[#FFA31A]">
              {t("modals.eula.sectionThirdPartyTitle")}
            </h2>
            <p className="text-neutral-300 text-[13px]">
              {t("modals.eula.sectionThirdPartyBody")}
            </p>
          </section>

          <section className="space-y-1.5">
            <h2 className="text-sm font-bold text-[#FFA31A]">
              {t("modals.eula.sectionWarrantyTitle")}
            </h2>
            <p className="text-neutral-300 text-[13px]">
              {t("modals.eula.sectionWarrantyBody")}
            </p>
          </section>

          <section className="rounded-xl bg-black/40 border border-white/10 px-4 py-3 space-y-1">
            <h2 className="text-xs font-bold text-neutral-200 uppercase tracking-wider">
              {t("modals.eula.sectionRefsTitle")}
            </h2>
            <p className="text-xs text-neutral-400">
              {t("modals.eula.sectionRefsBody")}
            </p>
          </section>
        </div>

        {/* Consent & Actions */}
        <div className="px-6 py-5 border-t border-white/10 bg-[#141414] space-y-4">
          <div className="space-y-3">
            <label className="flex items-start gap-3 cursor-pointer group">
              <button
                type="button"
                role="checkbox"
                aria-checked={ageConfirmed}
                onClick={() => setAgeConfirmed((v) => !v)}
                className={`mt-0.5 flex h-5 w-5 shrink-0 items-center justify-center rounded border transition-colors ${
                  ageConfirmed
                    ? "bg-[#FFA31A] border-[#FFA31A] text-black"
                    : "bg-black/60 border-white/25 group-hover:border-[#FFA31A]/60"
                }`}
              >
                {ageConfirmed && <Check className="h-3.5 w-3.5 stroke-[3]" />}
              </button>
              <span className="text-xs leading-snug text-neutral-200 group-hover:text-white transition-colors">
                {t("modals.eula.checkAge")}
              </span>
            </label>

            <label className="flex items-start gap-3 cursor-pointer group">
              <button
                type="button"
                role="checkbox"
                aria-checked={termsAccepted}
                onClick={() => setTermsAccepted((v) => !v)}
                className={`mt-0.5 flex h-5 w-5 shrink-0 items-center justify-center rounded border transition-colors ${
                  termsAccepted
                    ? "bg-[#FFA31A] border-[#FFA31A] text-black"
                    : "bg-black/60 border-white/25 group-hover:border-[#FFA31A]/60"
                }`}
              >
                {termsAccepted && <Check className="h-3.5 w-3.5 stroke-[3]" />}
              </button>
              <span className="text-xs leading-snug text-neutral-200 group-hover:text-white transition-colors">
                {t("modals.eula.checkTerms")}
              </span>
            </label>
          </div>

          {errorMsg && (
            <div
              role="alert"
              className="rounded-lg bg-rose-950/80 border border-rose-500/50 px-3 py-2 text-xs text-rose-100"
            >
              {errorMsg}
            </div>
          )}

          <div className="flex items-center justify-between gap-3 pt-1">
            <button
              type="button"
              onClick={() => void onExit()}
              disabled={isSubmitting}
              className="inline-flex items-center gap-2 rounded-xl px-4 py-2.5 text-sm font-semibold text-neutral-300 bg-white/5 hover:bg-white/10 border border-white/10 transition-colors disabled:opacity-50"
            >
              <LogOut className="h-4 w-4" />
              {t("modals.eula.btnExit")}
            </button>

            <button
              type="button"
              onClick={() => void handleAccept()}
              disabled={!canAccept}
              className={`inline-flex items-center gap-2 rounded-xl px-5 py-2.5 text-sm font-bold transition-colors ${
                canAccept
                  ? "bg-[#FFA31A] hover:bg-[#ffb340] text-black shadow-lg shadow-[#FFA31A]/20"
                  : "bg-white/10 text-neutral-500 cursor-not-allowed"
              }`}
            >
              <Check className="h-4 w-4 stroke-[2.5]" />
              {isSubmitting
                ? t("modals.eula.btnAccepting")
                : t("modals.eula.btnAccept")}
            </button>
          </div>
        </div>
      </div>
    </div>
  );
};
