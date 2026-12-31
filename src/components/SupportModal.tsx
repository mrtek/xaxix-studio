import React, { useEffect, useState } from "react";
import { AlertTriangle, Check, Copy, ExternalLink, Heart, X } from "lucide-react";
import { useI18n } from "../i18n";
import { openExternalUrl } from "../utils/tauri";
import qrCloudtips from "../assets/donate/qr_cloudtips.png";
import qrUsdtTrc20 from "../assets/donate/qr_usdt_trc20.png";
import qrTonUsdt from "../assets/donate/qr_ton_usdt.png";

const CLOUDTIPS_URL = "https://pay.cloudtips.ru/p/10956f76";
const USDT_TRC20_ADDRESS = "TGzw2g6nekPPiWXTBtHM72mRVwax7FmkdS";
const TON_USDT_ADDRESS = "UQCQtjUkkUDO_TiECuzGU_3U6w2ThB2uSOYVwe-EnEmgd4yt";

type SupportMethod = "cloudtips" | "crypto";
type CryptoNetwork = "trc20" | "ton";

interface SupportModalProps {
  isOpen: boolean;
  onClose: () => void;
}

export const SupportModal: React.FC<SupportModalProps> = ({ isOpen, onClose }) => {
  const { lang, t } = useI18n();
  const [activeMethod, setActiveMethod] = useState<SupportMethod>(
    lang === "ru" ? "cloudtips" : "crypto"
  );
  const [cryptoNetwork, setCryptoNetwork] = useState<CryptoNetwork>("trc20");
  const [copied, setCopied] = useState(false);

  useEffect(() => {
    if (!isOpen) return;
    setActiveMethod(lang === "ru" ? "cloudtips" : "crypto");
    setCopied(false);
  }, [isOpen, lang]);

  useEffect(() => {
    setCopied(false);
  }, [cryptoNetwork, activeMethod]);

  useEffect(() => {
    if (!isOpen) return;
    const handleKeyDown = (e: KeyboardEvent) => {
      if (e.key === "Escape") {
        onClose();
      }
    };
    window.addEventListener("keydown", handleKeyDown);
    return () => window.removeEventListener("keydown", handleKeyDown);
  }, [isOpen, onClose]);

  if (!isOpen) return null;

  const methods: SupportMethod[] =
    lang === "ru" ? ["cloudtips", "crypto"] : ["crypto", "cloudtips"];

  const currentAddress =
    cryptoNetwork === "trc20" ? USDT_TRC20_ADDRESS : TON_USDT_ADDRESS;
  const currentQr = cryptoNetwork === "trc20" ? qrUsdtTrc20 : qrTonUsdt;
  const currentNetworkWarning =
    cryptoNetwork === "trc20"
      ? t("modals.support.warningTrc20")
      : t("modals.support.warningTon");

  const handleCopy = async () => {
    try {
      await navigator.clipboard.writeText(currentAddress);
      setCopied(true);
      window.setTimeout(() => setCopied(false), 2000);
    } catch {
      const textarea = document.createElement("textarea");
      textarea.value = currentAddress;
      textarea.style.position = "fixed";
      textarea.style.opacity = "0";
      document.body.appendChild(textarea);
      textarea.select();
      try {
        document.execCommand("copy");
        setCopied(true);
        window.setTimeout(() => setCopied(false), 2000);
      } finally {
        document.body.removeChild(textarea);
      }
    }
  };

  const handleOpenCloudtips = () => {
    void openExternalUrl(CLOUDTIPS_URL);
  };

  return (
    <div
      className="fixed inset-0 z-[110] flex items-center justify-center bg-black/80 backdrop-blur-sm p-4"
      onClick={onClose}
      role="dialog"
      aria-modal="true"
      aria-labelledby="support-modal-title"
    >
      <div
        className="w-full max-w-md bg-brand-card border border-brand-border rounded-2xl shadow-2xl overflow-hidden"
        onClick={(e) => e.stopPropagation()}
      >
        {/* Header */}
        <div className="flex items-start justify-between gap-3 px-5 pt-5 pb-3">
          <div className="space-y-1.5">
            <h2
              id="support-modal-title"
              className="text-base font-bold text-white flex items-center gap-2"
            >
              <Heart className="w-4 h-4 text-brand-accent shrink-0" />
              <span>{t("modals.support.title")}</span>
            </h2>
            <p className="text-xs leading-relaxed text-brand-muted">
              {t("modals.support.subtitle")}
            </p>
          </div>
          <button
            type="button"
            onClick={onClose}
            aria-label={t("modals.support.closeAria")}
            title={t("modals.support.closeAria")}
            className="p-1.5 rounded-lg text-brand-muted hover:text-white hover:bg-brand-input transition-colors cursor-pointer shrink-0"
          >
            <X className="w-4 h-4" />
          </button>
        </div>

        {/* Method Tabs (order adapts to UI language) */}
        <div className="px-5 pb-4">
          <div className="grid grid-cols-2 gap-1 p-1 rounded-xl bg-brand-black/60 border border-brand-border">
            {methods.map((method) => {
              const isActive = activeMethod === method;
              const label =
                method === "cloudtips"
                  ? t("modals.support.tabCloudtips")
                  : t("modals.support.tabCrypto");
              return (
                <button
                  key={method}
                  type="button"
                  onClick={() => setActiveMethod(method)}
                  aria-pressed={isActive}
                  className={`px-2.5 py-2 rounded-lg text-[11px] font-semibold leading-tight transition-colors cursor-pointer ${
                    isActive
                      ? "bg-brand-accent text-black font-bold"
                      : "text-brand-muted hover:text-white"
                  }`}
                >
                  {label}
                </button>
              );
            })}
          </div>
        </div>

        {/* Content */}
        <div className="px-5 pb-4">
          {activeMethod === "cloudtips" ? (
            <div className="flex flex-col items-center text-center gap-3.5 bg-brand-black/40 border border-brand-border rounded-xl p-4">
              <div className="bg-white p-2.5 rounded-xl shadow-sm">
                <img
                  src={qrCloudtips}
                  alt={t("modals.support.qrCloudtipsAlt")}
                  className="w-44 h-44 object-contain"
                />
              </div>

              <button
                type="button"
                onClick={handleOpenCloudtips}
                className="w-full flex items-center justify-center gap-2 px-4 py-2.5 rounded-xl bg-brand-accent hover:bg-brand-accent-hover text-black font-bold text-xs transition-colors cursor-pointer"
              >
                <ExternalLink className="w-3.5 h-3.5 shrink-0" />
                <span>{t("modals.support.openCloudtips")}</span>
              </button>

              <p className="text-[11px] leading-snug text-brand-muted">
                {t("modals.support.cloudtipsNote")}
              </p>
            </div>
          ) : (
            <div className="flex flex-col items-center gap-3 bg-brand-black/40 border border-brand-border rounded-xl p-4">
              {/* Network Switcher */}
              <div className="w-full grid grid-cols-2 gap-1.5">
                <button
                  type="button"
                  onClick={() => setCryptoNetwork("trc20")}
                  aria-pressed={cryptoNetwork === "trc20"}
                  className={`px-2.5 py-1.5 rounded-lg text-[11px] font-semibold border transition-colors cursor-pointer ${
                    cryptoNetwork === "trc20"
                      ? "bg-brand-input text-white border-brand-accent/70"
                      : "bg-transparent text-brand-muted border-brand-border hover:text-white"
                  }`}
                >
                  USDT · TRON (TRC-20)
                </button>
                <button
                  type="button"
                  onClick={() => setCryptoNetwork("ton")}
                  aria-pressed={cryptoNetwork === "ton"}
                  className={`px-2.5 py-1.5 rounded-lg text-[11px] font-semibold border transition-colors cursor-pointer ${
                    cryptoNetwork === "ton"
                      ? "bg-brand-input text-white border-brand-accent/70"
                      : "bg-transparent text-brand-muted border-brand-border hover:text-white"
                  }`}
                >
                  TON / USDT · TON
                </button>
              </div>

              <div className="bg-white p-2.5 rounded-xl shadow-sm">
                <img
                  src={currentQr}
                  alt={
                    cryptoNetwork === "trc20"
                      ? t("modals.support.qrTrc20Alt")
                      : t("modals.support.qrTonAlt")
                  }
                  className="w-40 h-40 object-contain"
                />
              </div>

              {/* Address + Copy button */}
              <div className="w-full flex items-center gap-2 bg-brand-input border border-brand-border rounded-lg p-1.5 pl-2.5">
                <code className="flex-1 min-w-0 text-[11px] font-mono text-white truncate select-all">
                  {currentAddress}
                </code>
                <button
                  type="button"
                  onClick={handleCopy}
                  className={`shrink-0 inline-flex items-center gap-1.5 px-2.5 py-1.5 rounded-md text-[11px] font-bold transition-colors cursor-pointer ${
                    copied
                      ? "bg-emerald-500/20 text-emerald-300 border border-emerald-500/40"
                      : "bg-brand-accent hover:bg-brand-accent-hover text-black"
                  }`}
                >
                  {copied ? (
                    <>
                      <Check className="w-3 h-3 shrink-0" />
                      <span>{t("modals.support.copied")}</span>
                    </>
                  ) : (
                    <>
                      <Copy className="w-3 h-3 shrink-0" />
                      <span>{t("modals.support.copy")}</span>
                    </>
                  )}
                </button>
              </div>

              {/* Network warning */}
              <p className="w-full flex items-center justify-center gap-1.5 text-[11px] text-amber-300/90 text-center">
                <AlertTriangle className="w-3.5 h-3.5 shrink-0" />
                <span>{currentNetworkWarning}</span>
              </p>
            </div>
          )}
        </div>

        {/* Footer */}
        <div className="px-5 py-3 border-t border-brand-border bg-brand-black/40">
          <p className="text-[11px] leading-snug text-brand-muted/85 text-center">
            {t("modals.support.footerNote")}
          </p>
        </div>
      </div>
    </div>
  );
};
