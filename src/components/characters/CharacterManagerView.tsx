import React, { useEffect, useMemo, useState } from "react";
import {
  Users,
  Plus,
  Search,
  Pencil,
  Trash2,
  Sparkles,
  Image as ImageIcon,
  ArrowRight,
  X,
  UserCheck,
} from "lucide-react";
import { CharacterCard } from "../../types/prompt";
import {
  convertFileSrc,
  deleteCharacterCard,
  listCharacters,
  saveCharacterCard,
} from "../../utils/tauri";
import {
  CharacterDraft,
  CharacterEditorModal,
  characterCardToDraft,
} from "../modals/CharacterEditorModal";
import { useI18n } from "../../i18n";

export interface CharacterManagerViewProps {
  workspacePath: string;
  /** Optional prefilled draft when opened via "Сохранить в Персонажи" from Studio or Gallery. */
  pendingCreateDraft?: CharacterDraft | null;
  onConsumePendingDraft?: () => void;
  onUseInStudio?: (card: CharacterCard) => void;
  onSendToCharSwap?: (card: CharacterCard) => void;
  onCharactersChanged?: (cards: CharacterCard[]) => void;
}

export const CharacterManagerView: React.FC<CharacterManagerViewProps> = ({
  workspacePath,
  pendingCreateDraft = null,
  onConsumePendingDraft,
  onUseInStudio,
  onSendToCharSwap,
  onCharactersChanged,
}) => {
  const { t } = useI18n();
  const [characters, setCharacters] = useState<CharacterCard[]>([]);
  const [isLoading, setIsLoading] = useState(true);
  const [searchQuery, setSearchQuery] = useState("");
  const [editorOpen, setEditorOpen] = useState(false);
  const [editorDraft, setEditorDraft] = useState<CharacterDraft | null>(null);
  const [deletingId, setDeletingId] = useState<string | null>(null);
  const [statusNotice, setStatusNotice] = useState<string | null>(null);

  useEffect(() => {
    setIsLoading(true);
    listCharacters(workspacePath)
      .then((list) => {
        setCharacters(list);
        onCharactersChanged?.(list);
      })
      .catch(() => setCharacters([]))
      .finally(() => setIsLoading(false));
  }, [workspacePath]);

  // Open prefilled creation modal when triggered from Studio result or Gallery
  useEffect(() => {
    if (pendingCreateDraft) {
      setEditorDraft(pendingCreateDraft);
      setEditorOpen(true);
      onConsumePendingDraft?.();
    }
  }, [pendingCreateDraft, onConsumePendingDraft]);

  const filteredCharacters = useMemo(() => {
    const q = searchQuery.trim().toLowerCase();
    if (!q) return characters;
    return characters.filter(
      (c) =>
        c.handle.toLowerCase().includes(q) ||
        c.display_name.toLowerCase().includes(q) ||
        (c.description_ru || "").toLowerCase().includes(q) ||
        (c.description_en || "").toLowerCase().includes(q)
    );
  }, [characters, searchQuery]);

  const handleSaveCharacter = async (card: CharacterCard) => {
    const updated = await saveCharacterCard(workspacePath, card);
    setCharacters(updated);
    onCharactersChanged?.(updated);
    setStatusNotice(t("assets.characters.savedNotice", { handle: card.handle }));
    setTimeout(() => setStatusNotice(null), 3000);
  };

  const handleDeleteCharacter = async (card: CharacterCard) => {
    try {
      const updated = await deleteCharacterCard(workspacePath, card.id || card.handle);
      setCharacters(updated);
      onCharactersChanged?.(updated);
      setDeletingId(null);
      setStatusNotice(t("assets.characters.deletedNotice", { handle: card.handle }));
      setTimeout(() => setStatusNotice(null), 3000);
    } catch (err) {
      setDeletingId(null);
      setStatusNotice(t("assets.characters.deleteError", { error: String(err) }));
      setTimeout(() => setStatusNotice(null), 5000);
    }
  };

  return (
    <div className="flex-1 min-h-0 bg-brand-black flex flex-col items-center select-none overflow-hidden">
      {/* Pinned Header */}
      <div className="w-full max-w-6xl shrink-0 px-6 pt-6 pb-4 border-b border-brand-border space-y-4 bg-brand-black">
        <div className="flex flex-wrap items-center justify-between gap-3">
          <div className="space-y-1">
            <div className="flex items-center space-x-2.5">
              <Users className="w-6 h-6 text-brand-accent" />
              <h1 className="text-2xl font-black text-white">{t("assets.characters.title")}</h1>
              <span className="px-2 py-0.5 rounded-full bg-brand-input border border-brand-border text-xs font-mono font-bold text-brand-muted">
                {characters.length}
              </span>
            </div>
            <p className="text-xs text-brand-muted">
              {t("assets.characters.subtitleBefore")}
              <code className="text-brand-accent">@Name</code>
              {t("assets.characters.subtitleAfter")}
            </p>
          </div>

          <button
            type="button"
            onClick={() => {
              setEditorDraft(null);
              setEditorOpen(true);
            }}
            className="px-4 py-2 bg-brand-accent hover:bg-brand-accent-hover text-black font-extrabold text-xs rounded-lg transition-colors flex items-center space-x-1.5 cursor-pointer"
          >
            <Plus className="w-4 h-4 stroke-[2.5]" />
            <span>{t("assets.characters.createBtn")}</span>
          </button>
        </div>

        {/* Search Bar (only when there are characters) */}
        {characters.length > 0 && (
          <div className="relative max-w-md">
            <Search className="w-3.5 h-3.5 text-brand-muted absolute left-3 top-1/2 -translate-y-1/2" />
            <input
              type="text"
              value={searchQuery}
              onChange={(e) => setSearchQuery(e.target.value)}
              placeholder={t("assets.characters.searchPlaceholder")}
              className="w-full bg-brand-input border border-brand-border rounded-lg pl-9 pr-8 py-2 text-xs text-white placeholder:text-brand-muted/70 focus:outline-none focus:border-brand-accent"
            />
            {searchQuery && (
              <button
                type="button"
                onClick={() => setSearchQuery("")}
                className="absolute right-2.5 top-1/2 -translate-y-1/2 text-brand-muted hover:text-white cursor-pointer"
              >
                <X className="w-3.5 h-3.5" />
              </button>
            )}
          </div>
        )}
      </div>

      {/* Scrollable Content */}
      <div className="flex-1 min-h-0 w-full overflow-y-auto px-6 pb-12 flex flex-col items-center">
        <div className="w-full max-w-6xl pt-5 space-y-4">
          {statusNotice && (
            <div className="text-xs text-emerald-400 bg-emerald-500/10 border border-emerald-500/30 rounded-lg px-3.5 py-2">
              {statusNotice}
            </div>
          )}

          {isLoading ? (
            <div className="py-20 text-center text-xs text-brand-muted">
              {t("assets.characters.loading")}
            </div>
          ) : characters.length === 0 ? (
            <div className="bg-brand-card border border-brand-border rounded-2xl p-8 text-center max-w-2xl mx-auto mt-6 space-y-5">
              <div className="w-14 h-14 rounded-2xl bg-brand-accent/15 border border-brand-accent/30 flex items-center justify-center mx-auto">
                <Users className="w-7 h-7 text-brand-accent" />
              </div>
              <div className="space-y-1.5">
                <h2 className="text-base font-extrabold text-white">
                  {t("assets.characters.emptyTitle")}
                </h2>
                <p className="text-xs text-brand-muted leading-relaxed">
                  {t("assets.characters.emptyDesc")}
                </p>
              </div>

              <div className="grid grid-cols-1 sm:grid-cols-3 gap-2.5 text-left pt-1">
                <div className="p-3 rounded-xl bg-brand-black/40 border border-brand-border/70 space-y-1">
                  <div className="text-[11px] font-bold text-brand-accent">{t("assets.characters.step1Title")}</div>
                  <p className="text-[11px] text-brand-muted leading-snug">
                    {t("assets.characters.step1Desc")}
                  </p>
                </div>
                <div className="p-3 rounded-xl bg-brand-black/40 border border-brand-border/70 space-y-1">
                  <div className="text-[11px] font-bold text-brand-accent">{t("assets.characters.step2Title")}</div>
                  <p className="text-[11px] text-brand-muted leading-snug">
                    {t("assets.characters.step2Desc")}
                  </p>
                </div>
                <div className="p-3 rounded-xl bg-brand-black/40 border border-brand-border/70 space-y-1">
                  <div className="text-[11px] font-bold text-brand-accent">{t("assets.characters.step3Title")}</div>
                  <p className="text-[11px] text-brand-muted leading-snug">
                    {t("assets.characters.step3Desc")}
                  </p>
                </div>
              </div>

              <button
                type="button"
                onClick={() => {
                  setEditorDraft(null);
                  setEditorOpen(true);
                }}
                className="px-5 py-2.5 bg-brand-accent hover:bg-brand-accent-hover text-black font-extrabold text-xs rounded-lg transition-colors inline-flex items-center space-x-2 cursor-pointer"
              >
                <Plus className="w-4 h-4 stroke-[2.5]" />
                <span>{t("assets.characters.createFirstBtn")}</span>
              </button>
            </div>
          ) : filteredCharacters.length === 0 ? (
            <div className="py-12 text-center text-xs text-brand-muted">
              {t("assets.characters.notFound", { query: searchQuery })}
            </div>
          ) : (
            <div className="grid grid-cols-1 sm:grid-cols-2 lg:grid-cols-3 xl:grid-cols-4 gap-4">
              {filteredCharacters.map((card) => {
                const desc = card.description_ru?.trim() || card.description_en?.trim() || "";
                const isConfirmingDelete = deletingId === card.id;
                return (
                  <div
                    key={card.id || card.handle}
                    className="bg-brand-card border border-brand-border hover:border-brand-accent/50 rounded-xl overflow-hidden flex flex-col transition-all group"
                  >
                    {/* Image (adaptive contain so wide character sheets & portraits are never cropped) */}
                    <div className="relative aspect-[16/10] bg-brand-black/90 overflow-hidden border-b border-brand-border/70 flex items-center justify-center p-1.5">
                      {card.image_path ? (
                        <img
                          src={convertFileSrc(card.image_path)}
                          alt={card.display_name}
                          className="max-w-full max-h-full object-contain rounded group-hover:scale-[1.02] transition-transform duration-300"
                        />
                      ) : (
                        <div className="flex flex-col items-center justify-center text-brand-muted/50 space-y-1">
                          <ImageIcon className="w-8 h-8" />
                          <span className="text-[10px]">{t("assets.characters.noPhoto")}</span>
                        </div>
                      )}

                      <span className="absolute top-2 left-2 px-2 py-0.5 rounded-md bg-black/80 backdrop-blur border border-brand-accent/50 text-brand-accent font-mono text-xs font-bold">
                        @{card.handle}
                      </span>
                      {card.panels && card.panels.length > 0 && (
                        <span
                          className="absolute top-2 right-2 px-1.5 py-0.5 rounded bg-black/80 backdrop-blur border border-brand-border text-[10px] font-semibold text-white"
                          title={t("assets.characters.panelsTitle", { count: card.panels.length })}
                        >
                          {t("assets.characters.panelsCount", { count: card.panels.length })}
                        </span>
                      )}
                    </div>

                    {/* Info */}
                    <div className="p-3.5 flex-1 flex flex-col justify-between space-y-3">
                      <div className="space-y-1">
                        <div className="text-sm font-bold text-white truncate">
                          {card.display_name || card.handle}
                        </div>
                        <p className="text-[11px] text-brand-muted line-clamp-2 leading-relaxed">
                          {desc || t("assets.characters.defaultDesc")}
                        </p>
                      </div>

                      {isConfirmingDelete ? (
                        <div className="flex items-center gap-1.5 pt-1">
                          <button
                            type="button"
                            onClick={() => handleDeleteCharacter(card)}
                            className="flex-1 py-1.5 rounded-lg bg-rose-600 hover:bg-rose-700 text-white text-[11px] font-bold transition-colors cursor-pointer"
                          >
                            {t("assets.characters.delete")}
                          </button>
                          <button
                            type="button"
                            onClick={() => setDeletingId(null)}
                            className="px-2.5 py-1.5 rounded-lg bg-brand-input hover:bg-brand-border text-white text-[11px] font-semibold border border-brand-border transition-colors cursor-pointer"
                          >
                            {t("assets.characters.cancel")}
                          </button>
                        </div>
                      ) : (
                        <div className="flex items-center gap-1.5 pt-1">
                          {onUseInStudio && (
                            <button
                              type="button"
                              onClick={() => onUseInStudio(card)}
                              className="flex-1 py-1.5 px-2.5 rounded-lg bg-brand-accent hover:bg-brand-accent-hover text-black text-xs font-extrabold transition-colors flex items-center justify-center space-x-1 cursor-pointer"
                              title={t("assets.characters.toStudioTitle", { handle: card.handle })}
                            >
                              <Sparkles className="w-3.5 h-3.5" />
                              <span>{t("assets.characters.toStudio")}</span>
                              <ArrowRight className="w-3 h-3" />
                            </button>
                          )}
                          {onSendToCharSwap && (
                            <button
                              type="button"
                              onClick={() => onSendToCharSwap(card)}
                              title={t("assets.characters.toCharSwapTitle")}
                              className="p-1.5 rounded-lg bg-brand-input hover:bg-brand-accent/15 text-brand-accent border border-brand-border hover:border-brand-accent/40 transition-colors cursor-pointer"
                            >
                              <UserCheck className="w-3.5 h-3.5" />
                            </button>
                          )}
                          <button
                            type="button"
                            onClick={() => {
                              setEditorDraft(characterCardToDraft(card));
                              setEditorOpen(true);
                            }}
                            title={t("assets.characters.editTitle")}
                            className="p-1.5 rounded-lg bg-brand-input hover:bg-brand-border text-brand-muted hover:text-white border border-brand-border transition-colors cursor-pointer"
                          >
                            <Pencil className="w-3.5 h-3.5" />
                          </button>
                          <button
                            type="button"
                            onClick={() => setDeletingId(card.id)}
                            title={t("assets.characters.deleteTitle")}
                            className="p-1.5 rounded-lg bg-brand-input hover:bg-rose-500/20 text-brand-muted hover:text-rose-400 border border-brand-border transition-colors cursor-pointer"
                          >
                            <Trash2 className="w-3.5 h-3.5" />
                          </button>
                        </div>
                      )}
                    </div>
                  </div>
                );
              })}
            </div>
          )}
        </div>
      </div>

      {/* Create / Edit Modal */}
      <CharacterEditorModal
        isOpen={editorOpen}
        onClose={() => setEditorOpen(false)}
        workspacePath={workspacePath}
        initialDraft={editorDraft}
        onSave={handleSaveCharacter}
      />
    </div>
  );
};
