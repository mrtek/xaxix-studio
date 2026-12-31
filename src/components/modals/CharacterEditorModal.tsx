import React, { useEffect, useState } from "react";
import {
  X,
  Users,
  Save,
  Sparkles,
  FolderOpen,
  Image as ImageIcon,
  Loader2,
  Trash2,
} from "lucide-react";
import { CharacterCard } from "../../types/prompt";
import type { CharacterSheetPanel } from "../../types/generation";
import {
  convertFileSrc,
  extractPromptFromImage,
  pickMediaFile,
} from "../../utils/tauri";
import { AssetPickerModal } from "./AssetPickerModal";
import { useI18n } from "../../i18n";

export interface CharacterDraft {
  id?: string;
  handle: string;
  display_name: string;
  description: string;
  image_path: string;
  created_at?: string;
  panels?: CharacterSheetPanel[];
  outfit_sheet_path?: string | null;
  ref2va_export_mode?: "panels" | "sheet" | null;
}

export interface CharacterEditorModalProps {
  isOpen: boolean;
  onClose: () => void;
  workspacePath: string;
  initialDraft: CharacterDraft | null;
  onSave: (card: CharacterCard) => Promise<void>;
}

function normalizeHandlePreview(raw: string): string {
  const cleaned = raw
    .trim()
    .replace(/^@+/, "")
    .replace(/[^\p{L}\p{N}_-]+/gu, "");
  return cleaned;
}

export function characterCardToDraft(card: CharacterCard): CharacterDraft {
  return {
    id: card.id,
    handle: card.handle,
    display_name: card.display_name,
    description: card.description_ru?.trim() || card.description_en?.trim() || "",
    image_path: card.image_path || "",
    created_at: card.created_at,
    panels: card.panels || [],
    outfit_sheet_path: card.outfit_sheet_path ?? null,
    ref2va_export_mode: card.ref2va_export_mode ?? "panels",
  };
}

export const CharacterEditorModal: React.FC<CharacterEditorModalProps> = ({
  isOpen,
  onClose,
  workspacePath,
  initialDraft,
  onSave,
}) => {
  const { t } = useI18n();
  const [handle, setHandle] = useState("");
  const [description, setDescription] = useState("");
  const [imagePath, setImagePath] = useState("");
  const [error, setError] = useState<string | null>(null);
  const [isSaving, setIsSaving] = useState(false);
  const [isDescribing, setIsDescribing] = useState(false);
  const [isGalleryPickerOpen, setIsGalleryPickerOpen] = useState(false);
  const [isWideImage, setIsWideImage] = useState(false);
  const [panels, setPanels] = useState<CharacterSheetPanel[]>([]);
  const [ref2vaExportMode, setRef2vaExportMode] = useState<"panels" | "sheet">("panels");

  useEffect(() => {
    if (!isOpen) return;
    setError(null);
    setIsDescribing(false);
    setIsWideImage(false);
    if (initialDraft) {
      setHandle(initialDraft.handle.replace(/^@+/, ""));
      setDescription(initialDraft.description);
      setImagePath(initialDraft.image_path);
      setPanels(initialDraft.panels || []);
      setRef2vaExportMode(initialDraft.ref2va_export_mode === "sheet" ? "sheet" : "panels");
    } else {
      setHandle("");
      setDescription("");
      setImagePath("");
      setPanels([]);
      setRef2vaExportMode("panels");
    }
  }, [isOpen, initialDraft]);

  useEffect(() => {
    if (!isOpen || isGalleryPickerOpen) return;
    const onKeyDown = (e: KeyboardEvent) => {
      if (e.key === "Escape" && !isSaving && !isDescribing) {
        onClose();
      }
    };
    window.addEventListener("keydown", onKeyDown);
    return () => window.removeEventListener("keydown", onKeyDown);
  }, [isOpen, isGalleryPickerOpen, isSaving, isDescribing, onClose]);

  if (!isOpen) return null;

  const isEditing = Boolean(initialDraft?.id);
  const cleanHandle = normalizeHandlePreview(handle);

  const handlePickFromDisk = async () => {
    try {
      const picked = await pickMediaFile();
      if (picked) {
        setImagePath(picked);
        setError(null);
      }
    } catch (err) {
      setError(t("assets.charEditor.pickFileError", { error: String(err) }));
    }
  };

  const handleDescribeFromImage = async () => {
    if (!imagePath.trim() || isDescribing) return;
    setIsDescribing(true);
    setError(null);
    try {
      const extracted = await extractPromptFromImage(
        imagePath.trim(),
        workspacePath || "G:\\XAXiX_Workspace",
        true
      );
      if (extracted && extracted.trim()) {
        setDescription(extracted.trim());
      }
    } catch (err) {
      setError(t("assets.charEditor.describeError", { error: String(err) }));
    } finally {
      setIsDescribing(false);
    }
  };

  const handleSubmit = async (e: React.FormEvent) => {
    e.preventDefault();
    if (!cleanHandle) {
      setError(t("assets.charEditor.nameRequired"));
      return;
    }
    if (!description.trim() && !imagePath.trim()) {
      setError(t("assets.charEditor.photoOrDescRequired"));
      return;
    }

    setIsSaving(true);
    setError(null);
    try {
      const desc = description.trim();
      const hasCyrillic = /[\u0430-\u044f\u0451]/i.test(desc);
      await onSave({
        id: initialDraft?.id || "",
        handle: cleanHandle,
        display_name: handle.trim().replace(/^@+/, "") || cleanHandle,
        description_en: hasCyrillic ? "" : desc,
        description_ru: hasCyrillic ? desc : "",
        image_path: imagePath.trim(),
        created_at: initialDraft?.created_at || "",
        panels,
        outfit_sheet_path: initialDraft?.outfit_sheet_path ?? null,
        ref2va_export_mode: panels.length > 0 ? ref2vaExportMode : null,
      });
      onClose();
    } catch (err) {
      setError(String(err));
    } finally {
      setIsSaving(false);
    }
  };

  return (
    <>
      <div
        role="dialog"
        aria-modal="true"
        className="fixed inset-0 z-50 flex items-center justify-center bg-black/80 backdrop-blur-sm p-4"
        onClick={(e) => {
          if (e.target === e.currentTarget && !isSaving && !isDescribing) onClose();
        }}
      >
        <div className="w-full max-w-2xl bg-brand-card border border-brand-border rounded-xl shadow-2xl flex flex-col max-h-[90vh] overflow-hidden">
          {/* Header */}
          <div className="px-5 py-4 border-b border-brand-border bg-brand-black/40 flex items-center justify-between gap-3 shrink-0">
            <div className="flex items-center space-x-2.5 min-w-0">
              <Users className="w-4 h-4 text-brand-accent shrink-0" />
              <h3 className="text-sm font-bold text-white truncate">
                {isEditing ? t("assets.charEditor.editTitle") : t("assets.charEditor.newTitle")}
              </h3>
            </div>
            <button
              type="button"
              onClick={onClose}
              disabled={isSaving || isDescribing}
              className="p-1.5 rounded-lg text-brand-muted hover:text-white hover:bg-brand-input transition-colors cursor-pointer"
              title={t("assets.charEditor.closeEsc")}
            >
              <X className="w-4 h-4" />
            </button>
          </div>

          {/* Form */}
          <form onSubmit={handleSubmit} className="flex flex-col flex-1 min-h-0">
            <div className="p-5 space-y-4 overflow-y-auto flex-1">
              {error && (
                <div className="text-xs text-red-400 bg-red-500/10 border border-red-500/30 rounded-lg px-3 py-2">
                  {error}
                </div>
              )}

              {/* Photo / Character Sheet + Handle (adapts to wide character sheets vs portraits) */}
              <div
                className={
                  isWideImage && imagePath
                    ? "space-y-4"
                    : "grid grid-cols-1 sm:grid-cols-[176px_1fr] gap-4 items-start"
                }
              >
                {/* Preview Box */}
                <div className="space-y-2">
                  <div
                    className={`relative w-full rounded-xl overflow-hidden border border-brand-border bg-brand-black/80 flex items-center justify-center ${
                      isWideImage && imagePath ? "h-44 p-1.5" : "aspect-[3/4] p-1"
                    }`}
                  >
                    {imagePath ? (
                      <>
                        <img
                          src={convertFileSrc(imagePath)}
                          alt={t("assets.charEditor.photoAlt")}
                          onLoad={(e) => {
                            const { naturalWidth, naturalHeight } = e.currentTarget;
                            setIsWideImage(naturalWidth > naturalHeight * 1.25);
                          }}
                          className="max-w-full max-h-full object-contain rounded-lg"
                        />
                        <button
                          type="button"
                          onClick={() => {
                            setImagePath("");
                            setIsWideImage(false);
                          }}
                          title={t("assets.charEditor.removePhotoTitle")}
                          className="absolute top-1.5 right-1.5 p-1 rounded-md bg-black/75 hover:bg-rose-600 text-white transition-colors cursor-pointer"
                        >
                          <Trash2 className="w-3.5 h-3.5" />
                        </button>
                      </>
                    ) : (
                      <div className="text-center p-3 space-y-1.5 text-brand-muted">
                        <ImageIcon className="w-7 h-7 mx-auto opacity-45" />
                        <div className="text-[11px] leading-tight">
                          {t("assets.charEditor.photoLabel")}
                        </div>
                      </div>
                    )}
                  </div>

                  <div
                    className={
                      isWideImage && imagePath
                        ? "flex items-center gap-2"
                        : "grid grid-cols-2 gap-1.5"
                    }
                  >
                    <button
                      type="button"
                      onClick={() => setIsGalleryPickerOpen(true)}
                      className="px-2.5 py-1.5 rounded-lg bg-brand-input hover:bg-brand-border text-white text-[11px] font-semibold border border-brand-border transition-colors flex items-center justify-center space-x-1 cursor-pointer"
                      title={t("assets.charEditor.fromGalleryTitle")}
                    >
                      <ImageIcon className="w-3 h-3 text-brand-accent shrink-0" />
                      <span className="truncate">{t("assets.charEditor.fromGallery")}</span>
                    </button>
                    <button
                      type="button"
                      onClick={handlePickFromDisk}
                      className="px-2.5 py-1.5 rounded-lg bg-brand-input hover:bg-brand-border text-white text-[11px] font-semibold border border-brand-border transition-colors flex items-center justify-center space-x-1 cursor-pointer"
                      title={t("assets.charEditor.fromDiskTitle")}
                    >
                      <FolderOpen className="w-3 h-3 text-brand-accent shrink-0" />
                      <span className="truncate">{t("assets.charEditor.fromDisk")}</span>
                    </button>
                  </div>
                </div>

                {/* Right Fields */}
                <div className="space-y-3.5 min-w-0">
                  <div className="space-y-1.5">
                    <div className="flex items-center justify-between gap-2">
                      <label className="text-xs font-bold text-white">
                        {t("assets.charEditor.handleLabel")}
                      </label>
                      {cleanHandle && (
                        <span className="text-[11px] font-mono font-bold px-2 py-0.5 rounded bg-brand-accent/15 text-brand-accent border border-brand-accent/30">
                          @{cleanHandle}
                        </span>
                      )}
                    </div>
                    <input
                      type="text"
                      value={handle}
                      onChange={(e) => setHandle(e.target.value)}
                      placeholder={t("assets.charEditor.handlePlaceholder")}
                      className="w-full bg-brand-input border border-brand-border rounded-lg px-3 py-2 text-xs text-white placeholder:text-brand-muted/70 focus:outline-none focus:border-brand-accent"
                      autoFocus
                    />
                    <p className="text-[11px] text-brand-muted">
                      {t("assets.charEditor.handleHintBefore")}
                      <code className="text-brand-accent">@{cleanHandle || "Name"}</code>
                      {t("assets.charEditor.handleHintAfter")}
                    </p>
                  </div>

                  {/* Description (optional when photo is attached) + AI Describe Button */}
                  <div className="space-y-1.5">
                    <div className="flex items-center justify-between gap-2">
                      <label className="text-xs font-bold text-white">
                        {t("assets.charEditor.descLabel")}{" "}
                        <span className="text-brand-muted font-normal">
                          {t("assets.charEditor.descOptional")}
                        </span>
                      </label>
                      <button
                        type="button"
                        disabled={!imagePath.trim() || isDescribing}
                        onClick={handleDescribeFromImage}
                        title={
                          imagePath.trim()
                            ? t("assets.charEditor.describeTitleReady")
                            : t("assets.charEditor.describeTitleEmpty")
                        }
                        className={`px-2.5 py-1 rounded-md text-[11px] font-bold border transition-colors flex items-center space-x-1.5 ${
                          imagePath.trim() && !isDescribing
                            ? "bg-brand-accent/15 hover:bg-brand-accent text-brand-accent hover:text-black border-brand-accent/50 cursor-pointer"
                            : "bg-brand-input/50 text-brand-muted/60 border-brand-border/50 cursor-not-allowed"
                        }`}
                      >
                        {isDescribing ? (
                          <>
                            <Loader2 className="w-3 h-3 animate-spin" />
                            <span>{t("assets.charEditor.describing")}</span>
                          </>
                        ) : (
                          <>
                            <Sparkles className="w-3 h-3" />
                            <span>{t("assets.charEditor.describeBtn")}</span>
                          </>
                        )}
                      </button>
                    </div>
                    <textarea
                      value={description}
                      onChange={(e) => setDescription(e.target.value)}
                      rows={4}
                      placeholder={t("assets.charEditor.descPlaceholder")}
                      className="w-full bg-brand-input border border-brand-border rounded-lg px-3 py-2.5 text-xs text-white placeholder:text-brand-muted/70 focus:outline-none focus:border-brand-accent leading-relaxed resize-y select-text"
                    />
                    <p className="text-[11px] text-brand-muted leading-snug">
                      {t("assets.charEditor.descHint")}
                    </p>
                  </div>

                  {panels.length > 0 && (
                    <div className="p-3 rounded-xl bg-brand-black/50 border border-brand-border space-y-2">
                      <div className="flex items-center justify-between gap-2">
                        <span className="text-xs font-bold text-white">
                          {t("assets.charEditor.panelsHeader", { count: panels.length })}
                        </span>
                        <button
                          type="button"
                          onClick={() => setPanels([])}
                          className="text-[11px] text-rose-400 hover:text-rose-300 cursor-pointer"
                        >
                          {t("assets.charEditor.clearPanels")}
                        </button>
                      </div>
                      <div className="flex items-center gap-1.5 overflow-x-auto pb-1">
                        {panels.map((p, idx) => (
                          <div
                            key={`${p.role}_${idx}`}
                            className="shrink-0 w-12 h-12 rounded-lg border border-brand-border overflow-hidden bg-black relative"
                            title={p.label_ru}
                          >
                            <img
                              src={convertFileSrc(p.path)}
                              alt={p.label_ru}
                              className="w-full h-full object-contain"
                            />
                            <span className="absolute bottom-0 inset-x-0 bg-black/80 text-[8px] text-white px-0.5 truncate leading-tight">
                              {p.label_ru}
                            </span>
                          </div>
                        ))}
                      </div>
                      <div className="flex items-center justify-between gap-2 pt-1 border-t border-brand-border/50">
                        <span className="text-[11px] text-brand-muted">
                          {t("assets.charEditor.videoRefModeLabel")}
                        </span>
                        <div className="grid grid-cols-2 p-0.5 bg-brand-black rounded-lg border border-brand-border gap-0.5">
                          {(
                            [
                              { id: "panels", label: t("assets.charEditor.modePanels") },
                              { id: "sheet", label: t("assets.charEditor.modeSheet") },
                            ] as const
                          ).map((m) => (
                            <button
                              key={m.id}
                              type="button"
                              onClick={() => setRef2vaExportMode(m.id)}
                              className={`px-2 py-1 text-[10px] font-bold rounded transition-colors cursor-pointer ${
                                ref2vaExportMode === m.id
                                  ? "bg-brand-accent text-black"
                                  : "text-brand-muted hover:text-white"
                              }`}
                            >
                              {m.label}
                            </button>
                          ))}
                        </div>
                      </div>
                    </div>
                  )}
                </div>
              </div>
            </div>

            {/* Footer */}
            <div className="px-5 py-3.5 border-t border-brand-border bg-brand-black/40 flex items-center justify-end gap-2.5 shrink-0">
              <button
                type="button"
                onClick={onClose}
                disabled={isSaving || isDescribing}
                className="px-4 py-2 rounded-lg bg-brand-input hover:bg-brand-border text-xs font-semibold text-white border border-brand-border transition-colors cursor-pointer"
              >
                {t("assets.charEditor.cancel")}
              </button>
              <button
                type="submit"
                disabled={isSaving || isDescribing}
                className="px-4 py-2 rounded-lg bg-brand-accent hover:bg-brand-accent-hover text-xs font-bold text-black transition-colors flex items-center space-x-1.5 cursor-pointer disabled:opacity-50"
              >
                {isSaving ? (
                  <Loader2 className="w-3.5 h-3.5 animate-spin" />
                ) : (
                  <Save className="w-3.5 h-3.5" />
                )}
                <span>{isSaving ? t("assets.charEditor.saving") : t("assets.charEditor.save")}</span>
              </button>
            </div>
          </form>
        </div>
      </div>

      {/* Gallery Asset Picker */}
      <AssetPickerModal
        isOpen={isGalleryPickerOpen}
        onClose={() => setIsGalleryPickerOpen(false)}
        workspacePath={workspacePath}
        title={t("assets.charEditor.selectPhotoTitle")}
        initialCategory="all"
        onSelectAsset={(asset) => {
          setImagePath(asset.path);
          setIsGalleryPickerOpen(false);
          setError(null);
        }}
      />
    </>
  );
};
