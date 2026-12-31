import React, { useEffect, useMemo, useState } from "react";
import { X, Sparkles, Save, Eye, Copy, Check, Loader2 } from "lucide-react";
import { SkillEntry, SkillMode } from "../../types/prompt";
import { SaveCustomSkillPayload } from "../../utils/tauri";
import { useI18n } from "../../i18n";

export interface SkillDraft {
  skillId?: string | null;
  name: string;
  description: string;
  category: "image" | "video" | "all";
  mode: SkillMode;
  keywords: string[];
  content: string;
}

export interface SkillEditorModalProps {
  isOpen: boolean;
  onClose: () => void;
  /** If true, displays the rule in read-only inspection mode (for built-in rules). */
  readOnly?: boolean;
  /** Initial data when editing, viewing, or starting from a quick template. */
  initialDraft: SkillDraft | null;
  /** True if viewing a built-in tab rule (shown with "Авто для своей вкладки" badge). */
  isBuiltinTabRule?: boolean;
  onSave?: (payload: SaveCustomSkillPayload) => Promise<void>;
}

const CATEGORY_IDS: Array<"image" | "video" | "all"> = ["image", "video", "all"];
const MODE_IDS: SkillMode[] = ["always", "auto", "off"];

export function skillEntryToDraft(sk: SkillEntry): SkillDraft {
  const category =
    sk.category === "image" || sk.category === "video" ? sk.category : "all";
  return {
    skillId: sk.source === "custom" ? sk.id : null,
    name: sk.name,
    description: sk.description,
    category,
    mode: sk.mode,
    keywords: sk.keywords || [],
    content: sk.content || "",
  };
}

export const SkillEditorModal: React.FC<SkillEditorModalProps> = ({
  isOpen,
  onClose,
  readOnly = false,
  initialDraft,
  isBuiltinTabRule = false,
  onSave,
}) => {
  const { t } = useI18n();
  const [name, setName] = useState("");
  const [description, setDescription] = useState("");
  const [category, setCategory] = useState<"image" | "video" | "all">("image");
  const [mode, setMode] = useState<SkillMode>("always");
  const [keywordsText, setKeywordsText] = useState("");
  const [content, setContent] = useState("");
  const [error, setError] = useState<string | null>(null);
  const [isSaving, setIsSaving] = useState(false);
  const [copied, setCopied] = useState(false);

  useEffect(() => {
    if (!isOpen) return;
    setError(null);
    setCopied(false);
    if (initialDraft) {
      setName(initialDraft.name);
      setDescription(initialDraft.description);
      setCategory(initialDraft.category);
      setMode(initialDraft.mode);
      setKeywordsText(initialDraft.keywords.join(", "));
      setContent(initialDraft.content);
    } else {
      setName("");
      setDescription("");
      setCategory("image");
      setMode("always");
      setKeywordsText("");
      setContent("");
    }
  }, [isOpen, initialDraft]);

  useEffect(() => {
    if (!isOpen) return;
    const onKeyDown = (e: KeyboardEvent) => {
      if (e.key === "Escape" && !isSaving) {
        onClose();
      }
    };
    window.addEventListener("keydown", onKeyDown);
    return () => window.removeEventListener("keydown", onKeyDown);
  }, [isOpen, isSaving, onClose]);

  const parsedKeywords = useMemo(
    () =>
      keywordsText
        .split(/[,;\n]+/)
        .map((s) => s.trim())
        .filter(Boolean),
    [keywordsText]
  );

  if (!isOpen) return null;

  const isEditing = Boolean(initialDraft?.skillId);
  const categoryLabel = (id: "image" | "video" | "all") =>
    id === "image" ? t("common.photo") : id === "video" ? t("common.video") : t("common.everywhere");
  const modeLabel = (id: SkillMode, shortAuto = false) =>
    id === "always"
      ? t("settings.modeAlways")
      : id === "auto"
      ? shortAuto
        ? t("settings.modeAuto")
        : t("settings.skillModal.modeAutoLabel")
      : t("settings.modeOff");
  const activeModeHint =
    mode === "always"
      ? t("settings.skillModal.modeAlwaysHint")
      : mode === "auto"
      ? t("settings.skillModal.modeAutoHint")
      : t("settings.skillModal.modeOffHint");

  const handleCopyContent = async () => {
    try {
      await navigator.clipboard.writeText(content);
      setCopied(true);
      setTimeout(() => setCopied(false), 2000);
    } catch {
      // ignore clipboard errors
    }
  };

  const handleSubmit = async (e: React.FormEvent) => {
    e.preventDefault();
    if (readOnly || !onSave) return;

    if (!name.trim()) {
      setError(t("settings.skillModal.errNameRequired"));
      return;
    }
    if (!content.trim()) {
      setError(t("settings.skillModal.errContentRequired"));
      return;
    }
    if (mode === "auto" && parsedKeywords.length === 0) {
      setError(t("settings.skillModal.errKeywordsRequired"));
      return;
    }

    setIsSaving(true);
    setError(null);
    try {
      await onSave({
        skillId: initialDraft?.skillId ?? null,
        name: name.trim(),
        description: description.trim(),
        category,
        mode,
        keywords: mode === "auto" ? parsedKeywords : [],
        content: content.trim(),
      });
      onClose();
    } catch (err) {
      setError(String(err));
    } finally {
      setIsSaving(false);
    }
  };

  return (
    <div
      role="dialog"
      aria-modal="true"
      className="fixed inset-0 z-50 flex items-center justify-center bg-black/80 backdrop-blur-sm p-4"
      onClick={(e) => {
        if (e.target === e.currentTarget && !isSaving) onClose();
      }}
    >
      <div className="w-full max-w-2xl bg-brand-card border border-brand-border rounded-xl shadow-2xl flex flex-col max-h-[88vh] overflow-hidden">
        {/* Header */}
        <div className="px-5 py-4 border-b border-brand-border bg-brand-black/40 flex items-center justify-between gap-3 shrink-0">
          <div className="flex items-center space-x-2.5 min-w-0">
            {readOnly ? (
              <Eye className="w-4 h-4 text-brand-accent shrink-0" />
            ) : (
              <Sparkles className="w-4 h-4 text-brand-accent shrink-0" />
            )}
            <h3 className="text-sm font-bold text-white truncate">
              {readOnly
                ? name || t("settings.skillModal.viewRuleFallback")
                : isEditing
                ? t("settings.skillModal.editRuleTitle")
                : t("settings.skillModal.newRuleTitle")}
            </h3>
          </div>
          <button
            type="button"
            onClick={onClose}
            disabled={isSaving}
            className="p-1.5 rounded-lg text-brand-muted hover:text-white hover:bg-brand-input transition-colors cursor-pointer"
            title={t("common.closeEsc")}
            aria-label={t("common.close")}
          >
            <X className="w-4 h-4" />
          </button>
        </div>

        {/* Body */}
        {readOnly ? (
          <div className="p-5 space-y-4 overflow-y-auto flex-1">
            <div className="flex flex-wrap items-center gap-2">
              <span className="text-[11px] font-bold px-2 py-0.5 rounded bg-brand-input text-white border border-brand-border">
                {categoryLabel(category)}
              </span>
              <span className="text-[11px] font-semibold px-2 py-0.5 rounded bg-brand-accent/15 text-brand-accent border border-brand-accent/30">
                {isBuiltinTabRule
                  ? t("settings.skillModal.badgeAutoTab")
                  : mode === "always"
                  ? t("settings.skillModal.badgeAlways")
                  : mode === "auto"
                  ? t("settings.skillModal.modeAutoLabel")
                  : t("settings.skillModal.badgeOff")}
              </span>
            </div>

            {description && (
              <p className="text-xs text-brand-muted leading-relaxed">{description}</p>
            )}

            {parsedKeywords.length > 0 && (
              <div className="space-y-1.5">
                <div className="text-[11px] font-bold uppercase tracking-wider text-brand-muted">
                  {t("settings.skillModal.triggersOnWords")}
                </div>
                <div className="flex flex-wrap gap-1.5">
                  {parsedKeywords.map((kw, i) => (
                    <span
                      key={`${kw}-${i}`}
                      className="text-[11px] px-2 py-0.5 rounded-md bg-brand-input text-white border border-brand-border"
                    >
                      {kw}
                    </span>
                  ))}
                </div>
              </div>
            )}

            <div className="space-y-1.5">
              <div className="flex items-center justify-between">
                <span className="text-[11px] font-bold uppercase tracking-wider text-brand-muted">
                  {t("settings.skillModal.instructionSentToAi")}
                </span>
                <button
                  type="button"
                  onClick={handleCopyContent}
                  className="px-2.5 py-1 rounded-md bg-brand-input hover:bg-brand-border text-[11px] font-semibold text-white border border-brand-border flex items-center space-x-1.5 transition-colors cursor-pointer"
                >
                  {copied ? (
                    <>
                      <Check className="w-3 h-3 text-emerald-400" />
                      <span className="text-emerald-400">{t("common.copied")}</span>
                    </>
                  ) : (
                    <>
                      <Copy className="w-3 h-3 text-brand-muted" />
                      <span>{t("common.copy")}</span>
                    </>
                  )}
                </button>
              </div>
              <pre className="w-full bg-brand-black border border-brand-border rounded-lg p-3.5 text-xs text-white/90 font-mono whitespace-pre-wrap leading-relaxed max-h-[42vh] overflow-y-auto select-text">
                {content}
              </pre>
            </div>
          </div>
        ) : (
          <form onSubmit={handleSubmit} className="flex flex-col flex-1 min-h-0">
            <div className="p-5 space-y-4 overflow-y-auto flex-1">
              {error && (
                <div className="text-xs text-red-400 bg-red-500/10 border border-red-500/30 rounded-lg px-3 py-2">
                  {error}
                </div>
              )}

              {/* Name */}
              <div className="space-y-1.5">
                <label className="block text-xs font-bold text-white">
                  {t("settings.skillModal.nameLabel")}
                </label>
                <input
                  type="text"
                  value={name}
                  onChange={(e) => setName(e.target.value)}
                  placeholder={t("settings.skillModal.namePlaceholder")}
                  className="w-full bg-brand-input border border-brand-border rounded-lg px-3 py-2 text-xs text-white placeholder:text-brand-muted/70 focus:outline-none focus:border-brand-accent"
                  autoFocus
                />
              </div>

              {/* Short Description */}
              <div className="space-y-1.5">
                <label className="block text-xs font-bold text-white">
                  {t("settings.skillModal.descLabel")}{" "}
                  <span className="text-brand-muted font-normal">
                    {t("settings.skillModal.descOptional")}
                  </span>
                </label>
                <input
                  type="text"
                  value={description}
                  onChange={(e) => setDescription(e.target.value)}
                  placeholder={t("settings.skillModal.descPlaceholder")}
                  className="w-full bg-brand-input border border-brand-border rounded-lg px-3 py-2 text-xs text-white placeholder:text-brand-muted/70 focus:outline-none focus:border-brand-accent"
                />
              </div>

              {/* Category + Trigger Mode */}
              <div className="grid grid-cols-1 sm:grid-cols-2 gap-4">
                <div className="space-y-1.5">
                  <label className="block text-xs font-bold text-white">
                    {t("settings.skillModal.whereLabel")}
                  </label>
                  <div className="grid grid-cols-3 rounded-lg bg-brand-input p-0.5 border border-brand-border">
                    {CATEGORY_IDS.map((id) => (
                      <button
                        key={id}
                        type="button"
                        onClick={() => setCategory(id)}
                        className={`py-1.5 text-xs font-bold rounded-md transition-colors cursor-pointer ${
                          category === id
                            ? "bg-brand-accent text-black"
                            : "text-brand-muted hover:text-white"
                        }`}
                      >
                        {categoryLabel(id)}
                      </button>
                    ))}
                  </div>
                </div>

                <div className="space-y-1.5">
                  <label className="block text-xs font-bold text-white">
                    {t("settings.skillModal.whenLabel")}
                  </label>
                  <div className="grid grid-cols-3 rounded-lg bg-brand-input p-0.5 border border-brand-border">
                    {MODE_IDS.map((id) => (
                      <button
                        key={id}
                        type="button"
                        onClick={() => setMode(id)}
                        className={`py-1.5 text-[11px] font-bold rounded-md transition-colors cursor-pointer ${
                          mode === id
                            ? "bg-brand-accent text-black"
                            : "text-brand-muted hover:text-white"
                        }`}
                      >
                        {modeLabel(id, true)}
                      </button>
                    ))}
                  </div>
                </div>
              </div>

              <p className="text-[11px] text-brand-muted -mt-1">{activeModeHint}</p>

              {/* Keywords (only for Auto mode) */}
              {mode === "auto" && (
                <div className="space-y-1.5 bg-brand-black/40 border border-brand-border/80 rounded-lg p-3">
                  <label className="block text-xs font-bold text-white">
                    {t("settings.skillModal.keywordsLabel")}
                  </label>
                  <input
                    type="text"
                    value={keywordsText}
                    onChange={(e) => setKeywordsText(e.target.value)}
                    placeholder={t("settings.skillModal.keywordsPlaceholder")}
                    className="w-full bg-brand-input border border-brand-border rounded-lg px-3 py-2 text-xs text-white placeholder:text-brand-muted/70 focus:outline-none focus:border-brand-accent"
                  />
                  {parsedKeywords.length > 0 && (
                    <div className="flex flex-wrap gap-1.5 pt-1">
                      {parsedKeywords.map((kw, idx) => (
                        <span
                          key={`${kw}-${idx}`}
                          className="text-[10px] px-2 py-0.5 rounded bg-brand-accent/15 text-brand-accent border border-brand-accent/30 font-semibold"
                        >
                          {kw}
                        </span>
                      ))}
                    </div>
                  )}
                </div>
              )}

              {/* Content */}
              <div className="space-y-1.5">
                <label className="block text-xs font-bold text-white">
                  {t("settings.skillModal.contentLabel")}
                </label>
                <textarea
                  value={content}
                  onChange={(e) => setContent(e.target.value)}
                  rows={6}
                  placeholder={t("settings.skillModal.contentPlaceholder")}
                  className="w-full bg-brand-input border border-brand-border rounded-lg px-3 py-2.5 text-xs text-white placeholder:text-brand-muted/70 focus:outline-none focus:border-brand-accent leading-relaxed resize-y select-text"
                />
              </div>
            </div>

            {/* Footer */}
            <div className="px-5 py-3.5 border-t border-brand-border bg-brand-black/40 flex items-center justify-end gap-2.5 shrink-0">
              <button
                type="button"
                onClick={onClose}
                disabled={isSaving}
                className="px-4 py-2 rounded-lg bg-brand-input hover:bg-brand-border text-xs font-semibold text-white border border-brand-border transition-colors cursor-pointer"
              >
                {t("common.cancel")}
              </button>
              <button
                type="submit"
                disabled={isSaving}
                className="px-4 py-2 rounded-lg bg-brand-accent hover:bg-brand-accent-hover text-xs font-bold text-black transition-colors flex items-center space-x-1.5 cursor-pointer disabled:opacity-50"
              >
                {isSaving ? (
                  <Loader2 className="w-3.5 h-3.5 animate-spin" />
                ) : (
                  <Save className="w-3.5 h-3.5" />
                )}
                <span>{isSaving ? t("common.saving") : t("settings.skillModal.saveRule")}</span>
              </button>
            </div>
          </form>
        )}

        {/* Footer for Read-Only Mode */}
        {readOnly && (
          <div className="px-5 py-3.5 border-t border-brand-border bg-brand-black/40 flex items-center justify-end shrink-0">
            <button
              type="button"
              onClick={onClose}
              className="px-4 py-2 rounded-lg bg-brand-accent hover:bg-brand-accent-hover text-xs font-bold text-black transition-colors cursor-pointer"
            >
              {t("common.gotIt")}
            </button>
          </div>
        )}
      </div>
    </div>
  );
};
