import React, { useState, useEffect } from "react";
import {
  FolderOpen,
  Plus,
  Film,
  Music,
  Check,
  Pencil,
} from "lucide-react";
import {
  DirectorProject,
  DirectorStep,
  ProjectMode,
} from "../../types/director";
import { useI18n } from "../../i18n";

interface DirectorStepperHeaderProps {
  project: DirectorProject;
  activeStep: DirectorStep;
  onStepChange: (step: DirectorStep) => void;
  onOpenProjects: () => void;
  onNewProject: () => void;
  onSwitchMode: (mode: ProjectMode) => void;
  onRenameProject: (title: string) => void;
  disabled?: boolean;
}

export const DirectorStepperHeader: React.FC<DirectorStepperHeaderProps> = ({
  project,
  activeStep,
  onStepChange,
  onOpenProjects,
  onNewProject,
  onSwitchMode,
  onRenameProject,
  disabled = false,
}) => {
  const { t } = useI18n();
  const mode: ProjectMode = project.project_mode || "mini_film";
  const isMusicClip = mode === "music_clip";
  const bibleCount = project.bible_assets?.length || 0;
  const totalShots = project.scenes.length;
  const renderedShots = project.scenes.filter(
    (s) => s.active_take_id && s.takes.some((t) => t.id === s.active_take_id)
  ).length;

  const [isEditingTitle, setIsEditingTitle] = useState(false);
  const [draftTitle, setDraftTitle] = useState(project.title);

  useEffect(() => {
    setDraftTitle(project.title);
  }, [project.title]);

  const commitTitle = () => {
    setIsEditingTitle(false);
    const trimmed = draftTitle.trim();
    if (trimmed && trimmed !== project.title) {
      onRenameProject(trimmed);
    } else {
      setDraftTitle(project.title);
    }
  };

  const steps: Array<{
    id: DirectorStep;
    label: string;
    badge?: string;
    done?: boolean;
  }> = [
    {
      id: 1,
      label: isMusicClip ? t("director.stepper.step1Music") : t("director.stepper.step1Film"),
      done: Boolean(project.script_ru?.trim() || (isMusicClip && project.music_analysis)),
    },
    {
      id: 2,
      label: t("director.stepper.step2"),
      badge: bibleCount > 0 ? String(bibleCount) : undefined,
      done: bibleCount > 0,
    },
    {
      id: 3,
      label: t("director.stepper.step3"),
      badge: totalShots > 0 ? `${renderedShots}/${totalShots}` : undefined,
      done: totalShots > 0 && renderedShots === totalShots,
    },
    {
      id: 4,
      label: t("director.stepper.step4"),
      done: Boolean(project.assembled_video_path),
    },
  ];

  return (
    <div className="bg-brand-card border border-brand-border rounded-xl p-3 space-y-2.5 shrink-0">
      {/* Row 1: Live Mode Switcher + Editable Title + Aspect + Actions */}
      <div className="flex flex-wrap items-center justify-between gap-2.5">
        <div className="flex flex-wrap items-center gap-2.5 min-w-0">
          {/* Live segmented mode switcher */}
          <div
            className="inline-flex items-center bg-brand-black border border-brand-border rounded-lg p-0.5 shrink-0"
            role="tablist"
            aria-label={t("director.stepper.formatAria")}
          >
            <button
              type="button"
              role="tab"
              aria-selected={!isMusicClip}
              disabled={disabled}
              onClick={() => onSwitchMode("mini_film")}
              className={`inline-flex items-center gap-1.5 px-2.5 py-1 rounded-md text-xs font-bold transition-all cursor-pointer ${
                !isMusicClip
                  ? "bg-brand-accent text-on-accent shadow-sm"
                  : "text-brand-muted hover:text-brand-text"
              }`}
            >
              <Film className="w-3.5 h-3.5 shrink-0" />
              <span>{t("director.stepper.miniFilm")}</span>
            </button>
            <button
              type="button"
              role="tab"
              aria-selected={isMusicClip}
              disabled={disabled}
              onClick={() => onSwitchMode("music_clip")}
              className={`inline-flex items-center gap-1.5 px-2.5 py-1 rounded-md text-xs font-bold transition-all cursor-pointer ${
                isMusicClip
                  ? "bg-brand-accent text-on-accent shadow-sm"
                  : "text-brand-muted hover:text-brand-text"
              }`}
            >
              <Music className="w-3.5 h-3.5 shrink-0" />
              <span>{t("director.stepper.musicClip")}</span>
            </button>
          </div>

          <div className="h-5 w-px bg-brand-border hidden sm:block shrink-0" />

          {/* Inline editable title */}
          {isEditingTitle ? (
            <input
              type="text"
              value={draftTitle}
              autoFocus
              onChange={(e) => setDraftTitle(e.target.value)}
              onBlur={commitTitle}
              onKeyDown={(e) => {
                if (e.key === "Enter") commitTitle();
                if (e.key === "Escape") {
                  setDraftTitle(project.title);
                  setIsEditingTitle(false);
                }
              }}
              className="px-2 py-0.5 rounded bg-brand-input border border-brand-accent text-sm font-extrabold text-brand-text focus:outline-none min-w-[180px]"
            />
          ) : (
            <button
              type="button"
              onClick={() => setIsEditingTitle(true)}
              title={t("director.stepper.renameTip")}
              className="group inline-flex items-center gap-1.5 min-w-0 cursor-pointer"
            >
              <h2 className="text-sm font-extrabold text-brand-text truncate max-w-[260px]">
                {project.title}
              </h2>
              <Pencil className="w-3 h-3 text-brand-muted opacity-0 group-hover:opacity-100 transition-opacity shrink-0" />
            </button>
          )}

        </div>

        {/* Right actions */}
        <div className="flex items-center gap-2">
          <button
            type="button"
            disabled={disabled}
            onClick={onNewProject}
            className="inline-flex items-center gap-1.5 px-3 py-1.5 rounded-lg bg-brand-input hover:bg-brand-border border border-brand-accent/40 text-xs font-bold text-brand-accent transition-all cursor-pointer"
          >
            <Plus className="w-3.5 h-3.5" />
            <span>{t("director.stepper.newBtn")}</span>
          </button>

          <button
            type="button"
            onClick={onOpenProjects}
            className="inline-flex items-center gap-1.5 px-3 py-1.5 rounded-lg bg-brand-input hover:bg-brand-border border border-brand-border text-xs font-bold text-brand-text transition-all cursor-pointer"
          >
            <FolderOpen className="w-3.5 h-3.5 text-brand-muted" />
            <span>{t("director.stepper.projectsBtn")}</span>
          </button>
        </div>
      </div>

      {/* Row 2: Visual stepper route */}
      <div className="flex items-center gap-1.5 overflow-x-auto pt-1 border-t border-brand-border/50">
        {steps.map((st, idx) => {
          const isActive = activeStep === st.id;
          return (
            <React.Fragment key={st.id}>
              <button
                type="button"
                onClick={() => onStepChange(st.id)}
                className={`flex-1 min-w-[120px] xl:min-w-[155px] flex items-center justify-between gap-2 px-2.5 xl:px-3 py-1.5 rounded-lg border text-xs transition-all cursor-pointer ${
                  isActive
                    ? "bg-brand-accent/15 border-brand-accent text-brand-text font-extrabold"
                    : "bg-transparent hover:bg-brand-input/60 border-transparent text-brand-muted hover:text-brand-text font-semibold"
                }`}
              >
                <span className="flex items-center gap-2 truncate">
                  <span
                    className={`w-5 h-5 rounded-full flex items-center justify-center text-[10px] font-extrabold shrink-0 transition-colors ${
                      isActive
                        ? "bg-brand-accent text-on-accent"
                        : st.done
                        ? "bg-emerald-500/20 text-emerald-500 border border-emerald-500/40"
                        : "bg-brand-input text-brand-muted border border-brand-border"
                    }`}
                  >
                    {st.done && !isActive ? <Check className="w-3 h-3" /> : st.id}
                  </span>
                  <span className="truncate">{st.label}</span>
                </span>
                {st.badge && (
                  <span
                    className={`px-1.5 py-0.5 rounded-full text-[10px] font-mono shrink-0 ${
                      isActive
                        ? "bg-brand-accent/25 text-brand-accent font-bold"
                        : "bg-brand-black/60 text-brand-muted border border-brand-border"
                    }`}
                  >
                    {st.badge}
                  </span>
                )}
              </button>
              {idx < steps.length - 1 && (
                <div className="w-3 h-px bg-brand-border shrink-0 hidden sm:block" />
              )}
            </React.Fragment>
          );
        })}
      </div>
    </div>
  );
};
