import React, { useState, useEffect, useCallback } from "react";
import {
  X,
  FolderOpen,
  Plus,
  Trash2,
  Film,
  Music,
  Calendar,
  Check,
  RefreshCw,
  Clock,
  Layers,
} from "lucide-react";
import {
  DirectorProject,
  DirectorAspectRatio,
  ProjectMode,
} from "../../types/director";
import {
  listDirectorProjects,
  createDirectorProjectV2,
  deleteDirectorProject,
} from "../../utils/tauri";
import { useI18n } from "../../i18n";

export interface ProjectModalProps {
  isOpen: boolean;
  onClose: () => void;
  workspacePath: string;
  activeProjectId: string;
  onSelectProject: (projectId: string) => void;
  onProjectCreated: (project: DirectorProject) => void;
}

export const ProjectModal: React.FC<ProjectModalProps> = ({
  isOpen,
  onClose,
  workspacePath,
  activeProjectId,
  onSelectProject,
  onProjectCreated,
}) => {
  const { t, lang } = useI18n();
  const [projects, setProjects] = useState<DirectorProject[]>([]);
  const [isLoading, setIsLoading] = useState(false);
  const [isCreating, setIsCreating] = useState(false);
  const [newTitle, setNewTitle] = useState("");
  const [newAspect, setNewAspect] = useState<DirectorAspectRatio>("16:9");
  const [newMode, setNewMode] = useState<ProjectMode>("mini_film");
  const [confirmDeleteId, setConfirmDeleteId] = useState<string | null>(null);
  const [errorMsg, setErrorMsg] = useState<string | null>(null);

  const fetchProjects = useCallback(async () => {
    if (!workspacePath) return;
    setIsLoading(true);
    setErrorMsg(null);
    try {
      const list = await listDirectorProjects(workspacePath);
      setProjects(list);
    } catch (e: any) {
      setErrorMsg(e?.message || t("director.projectModal.errLoad"));
    } finally {
      setIsLoading(false);
    }
  }, [workspacePath]);

  useEffect(() => {
    if (isOpen) {
      fetchProjects();
      setNewTitle("");
      setNewAspect("16:9");
      setNewMode("mini_film");
      setConfirmDeleteId(null);
    }
  }, [isOpen, fetchProjects]);

  useEffect(() => {
    if (!isOpen) return;
    const onKeyDown = (e: KeyboardEvent) => {
      if (e.key === "Escape") onClose();
    };
    window.addEventListener("keydown", onKeyDown);
    return () => window.removeEventListener("keydown", onKeyDown);
  }, [isOpen, onClose]);

  if (!isOpen) return null;

  const handleCreate = async (e: React.FormEvent) => {
    e.preventDefault();
    const defaultName =
      newMode === "music_clip"
        ? t("director.projectModal.defaultMusicTitle", { n: projects.length + 1 })
        : t("director.projectModal.defaultFilmTitle", { n: projects.length + 1 });
    const title = newTitle.trim() || defaultName;
    setIsCreating(true);
    setErrorMsg(null);
    try {
      const created = await createDirectorProjectV2(
        workspacePath,
        title,
        newAspect,
        newMode,
        false
      );
      onProjectCreated(created);
      onClose();
    } catch (e: any) {
      setErrorMsg(e?.message || t("director.projectModal.errCreate"));
    } finally {
      setIsCreating(false);
    }
  };

  const handleDelete = async (e: React.MouseEvent, id: string) => {
    e.stopPropagation();
    if (confirmDeleteId !== id) {
      setConfirmDeleteId(id);
      return;
    }
    setErrorMsg(null);
    try {
      await deleteDirectorProject(workspacePath, id);
      setConfirmDeleteId(null);
      await fetchProjects();
    } catch (e: any) {
      setErrorMsg(t("director.projectModal.errDelete", { err: e?.message || String(e) }));
    }
  };

  const formatDate = (isoString?: string) => {
    if (!isoString) return "";
    try {
      const d = new Date(isoString);
      return d.toLocaleDateString(lang === "en" ? "en-US" : "ru-RU", {
        day: "2-digit",
        month: "short",
        hour: "2-digit",
        minute: "2-digit",
      });
    } catch {
      return isoString;
    }
  };

  return (
    <div
      role="dialog"
      aria-modal="true"
      onClick={onClose}
      className="fixed inset-0 z-50 bg-black/80 backdrop-blur-sm flex items-center justify-center p-4 select-none"
    >
      <div
        onClick={(e) => e.stopPropagation()}
        className="bg-brand-card border border-brand-border rounded-2xl w-full max-w-2xl max-h-[85vh] flex flex-col shadow-2xl overflow-hidden"
      >
        {/* Header */}
        <div className="px-6 py-4 border-b border-brand-border flex items-center justify-between bg-brand-card">
          <div className="flex items-center space-x-3">
            <div className="w-9 h-9 rounded-xl bg-brand-accent/20 border border-brand-accent/30 flex items-center justify-center text-brand-accent">
              <FolderOpen className="w-5 h-5" />
            </div>
            <div>
              <h2 className="text-base font-extrabold text-brand-text">{t("director.projectModal.title")}</h2>
              <p className="text-xs text-brand-muted">
                {t("director.projectModal.subtitle")}
              </p>
            </div>
          </div>
          <button
            type="button"
            onClick={onClose}
            className="w-8 h-8 rounded-lg bg-brand-input hover:bg-brand-border border border-brand-border flex items-center justify-center text-brand-muted hover:text-brand-text transition-all cursor-pointer"
          >
            <X className="w-4 h-4" />
          </button>
        </div>

        {/* Content body */}
        <div className="p-6 flex-1 overflow-y-auto space-y-5">
          {errorMsg && (
            <div className="bg-rose-500/10 border border-rose-500/30 text-rose-400 px-3 py-2 rounded-xl text-xs">
              {errorMsg}
            </div>
          )}

          {/* New Project Form */}
          <form
            onSubmit={handleCreate}
            className="bg-brand-black/60 border border-brand-border/70 rounded-xl p-4 space-y-3"
          >
            <div className="flex flex-wrap items-center justify-between gap-2">
              <span className="text-xs font-bold uppercase tracking-wider text-brand-muted flex items-center gap-1.5">
                <Plus className="w-3.5 h-3.5 text-brand-accent" /> {t("director.projectModal.newProject")}
              </span>
              <div className="flex items-center gap-2">
                {/* Mode picker */}
                <div className="flex items-center bg-brand-card border border-brand-border rounded-lg p-0.5">
                  <button
                    type="button"
                    onClick={() => setNewMode("mini_film")}
                    className={`inline-flex items-center gap-1 px-2.5 py-1 rounded-md text-[11px] font-bold transition-all cursor-pointer ${
                      newMode === "mini_film"
                        ? "bg-brand-accent text-on-accent"
                        : "text-brand-muted hover:text-brand-text"
                    }`}
                  >
                    <Film className="w-3 h-3" /> {t("director.projectModal.miniFilm")}
                  </button>
                  <button
                    type="button"
                    onClick={() => setNewMode("music_clip")}
                    className={`inline-flex items-center gap-1 px-2.5 py-1 rounded-md text-[11px] font-bold transition-all cursor-pointer ${
                      newMode === "music_clip"
                        ? "bg-brand-accent text-on-accent"
                        : "text-brand-muted hover:text-brand-text"
                    }`}
                  >
                    <Music className="w-3 h-3" /> {t("director.projectModal.musicClip")}
                  </button>
                </div>

                {/* Aspect Ratio picker */}
                <div className="flex items-center bg-brand-card border border-brand-border rounded-lg p-0.5">
                  {(["16:9", "9:16", "1:1"] as DirectorAspectRatio[]).map((ar) => (
                    <button
                      key={ar}
                      type="button"
                      onClick={() => setNewAspect(ar)}
                      className={`px-2 py-1 rounded-md text-[11px] font-mono font-bold transition-all cursor-pointer ${
                        newAspect === ar
                          ? "bg-brand-accent text-on-accent"
                          : "text-brand-muted hover:text-brand-text"
                      }`}
                    >
                      {ar}
                    </button>
                  ))}
                </div>
              </div>
            </div>

            <div className="flex gap-2">
              <input
                type="text"
                value={newTitle}
                onChange={(e) => setNewTitle(e.target.value)}
                placeholder={
                  newMode === "music_clip"
                    ? t("director.projectModal.placeholderMusic")
                    : t("director.projectModal.placeholderFilm")
                }
                className="flex-1 px-3 py-2 rounded-lg bg-brand-input border border-brand-border text-xs text-brand-text focus:outline-none focus:border-brand-accent"
              />
              <button
                type="submit"
                disabled={isCreating}
                className="px-4 py-2 rounded-lg bg-brand-accent hover:bg-brand-accent-hover disabled:opacity-50 text-on-accent text-xs font-extrabold transition-all cursor-pointer inline-flex items-center gap-1.5"
              >
                {isCreating ? (
                  <RefreshCw className="w-3.5 h-3.5 animate-spin" />
                ) : (
                  <Plus className="w-3.5 h-3.5" />
                )}
                {t("director.projectModal.createBtn")}
              </button>
            </div>
          </form>

          {/* Existing projects */}
          <div className="space-y-2">
            <div className="flex items-center justify-between text-xs text-brand-muted font-bold">
              <span>{t("director.projectModal.savedCount", { count: projects.length })}</span>
              {isLoading && <RefreshCw className="w-3.5 h-3.5 animate-spin text-brand-accent" />}
            </div>

            {projects.length === 0 && !isLoading ? (
              <div className="text-center py-8 text-xs text-brand-muted bg-brand-black/40 border border-brand-border rounded-xl">
                {t("director.projectModal.emptyHint")}
              </div>
            ) : (
              <div className="space-y-2">
                {projects.map((p) => {
                  const isActive = p.id === activeProjectId;
                  const isMusic = p.project_mode === "music_clip";
                  const totalDur = p.scenes.reduce((acc, s) => acc + (s.duration_sec || 0), 0);
                  const isConfirming = confirmDeleteId === p.id;
                  return (
                    <div
                      key={p.id}
                      onClick={() => {
                        onSelectProject(p.id);
                        onClose();
                      }}
                      className={`p-3 rounded-xl border transition-all cursor-pointer flex items-center justify-between gap-3 ${
                        isActive
                          ? "bg-brand-accent/10 border-brand-accent"
                          : "bg-brand-input/50 hover:bg-brand-input border-brand-border"
                      }`}
                    >
                      <div className="flex items-center gap-3 min-w-0">
                        <div className="w-9 h-9 rounded-lg bg-brand-card border border-brand-border flex items-center justify-center text-brand-accent shrink-0">
                          {isMusic ? <Music className="w-4 h-4" /> : <Film className="w-4 h-4" />}
                        </div>
                        <div className="min-w-0">
                          <div className="flex items-center gap-2">
                            <span className="text-xs font-extrabold text-brand-text truncate">
                              {p.title}
                            </span>
                            {isActive && (
                              <span className="inline-flex items-center gap-0.5 px-1.5 py-0.5 rounded bg-brand-accent text-on-accent text-[9px] font-bold">
                                <Check className="w-2.5 h-2.5" /> {t("director.projectModal.activeBadge")}
                              </span>
                            )}
                          </div>
                          <div className="flex flex-wrap items-center gap-2.5 text-[10px] text-brand-muted mt-0.5">
                            <span>{isMusic ? t("director.projectModal.musicClip") : t("director.projectModal.miniFilm")}</span>
                            <span className="font-mono">{p.aspect_ratio}</span>
                            <span className="inline-flex items-center gap-1">
                              <Layers className="w-3 h-3" /> {p.scenes.length}
                            </span>
                            <span className="inline-flex items-center gap-1">
                              <Clock className="w-3 h-3" /> {t("director.projectModal.secShort", { s: totalDur })}
                            </span>
                            <span className="inline-flex items-center gap-1">
                              <Calendar className="w-3 h-3" /> {formatDate(p.updated_at)}
                            </span>
                          </div>
                        </div>
                      </div>

                      <button
                        type="button"
                        onClick={(e) => handleDelete(e, p.id)}
                        onMouseLeave={() => {
                          if (isConfirming) setConfirmDeleteId(null);
                        }}
                        className={`px-2.5 py-1.5 rounded-lg text-[10px] font-bold transition-all cursor-pointer shrink-0 inline-flex items-center gap-1 ${
                          isConfirming
                            ? "bg-rose-600 text-white"
                            : "bg-brand-card hover:bg-rose-500/20 text-brand-muted hover:text-rose-400 border border-brand-border"
                        }`}
                      >
                        <Trash2 className="w-3.5 h-3.5" />
                        {isConfirming && <span>{t("director.projectModal.confirmDelete")}</span>}
                      </button>
                    </div>
                  );
                })}
              </div>
            )}
          </div>
        </div>
      </div>
    </div>
  );
};
