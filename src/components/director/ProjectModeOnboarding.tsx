import React, { useState } from "react";
import { Film, Music, ArrowRight, ArrowLeft, RefreshCw } from "lucide-react";
import { DirectorAspectRatio, ProjectMode } from "../../types/director";
import { useI18n } from "../../i18n";

interface ProjectModeOnboardingProps {
  onCreate: (title: string, aspectRatio: DirectorAspectRatio, mode: ProjectMode) => Promise<void>;
  onCancel?: () => void;
  initialMode?: ProjectMode;
  isCreating?: boolean;
}

export const ProjectModeOnboarding: React.FC<ProjectModeOnboardingProps> = ({
  onCreate,
  onCancel,
  initialMode = "mini_film",
  isCreating = false,
}) => {
  const { t } = useI18n();
  const [mode, setMode] = useState<ProjectMode>(initialMode);
  const [title, setTitle] = useState("");
  const [aspectRatio, setAspectRatio] = useState<DirectorAspectRatio>("16:9");

  const handleSubmit = async (e: React.FormEvent) => {
    e.preventDefault();
    const defaultTitle =
      mode === "music_clip"
        ? t("director.onboarding.defaultMusicTitle")
        : t("director.onboarding.defaultFilmTitle");
    await onCreate(title.trim() || defaultTitle, aspectRatio, mode);
  };

  return (
    <div className="max-w-3xl mx-auto py-8 px-4">
      {onCancel && (
        <button
          type="button"
          onClick={onCancel}
          className="inline-flex items-center gap-1.5 text-xs font-bold text-brand-muted hover:text-brand-text mb-4 cursor-pointer transition-colors"
        >
          <ArrowLeft className="w-3.5 h-3.5" />
          {t("director.onboarding.backToCurrent")}
        </button>
      )}

      <div className="text-center mb-6">
        <h2 className="text-xl font-extrabold text-brand-text">{t("director.onboarding.title")}</h2>
        <p className="text-xs text-brand-muted mt-1">
          {t("director.onboarding.subtitle")}
        </p>
      </div>

      <form onSubmit={handleSubmit} className="space-y-5">
        <div className="grid grid-cols-1 md:grid-cols-2 gap-4">
          {/* Card 1: Mini-film */}
          <button
            type="button"
            onClick={() => setMode("mini_film")}
            className={`text-left p-5 rounded-2xl border-2 transition-all cursor-pointer ${
              mode === "mini_film"
                ? "bg-brand-card border-brand-accent shadow-lg"
                : "bg-brand-card/60 border-brand-border hover:border-brand-accent/50"
            }`}
          >
            <div className="w-10 h-10 rounded-xl bg-brand-accent/15 border border-brand-accent/35 flex items-center justify-center text-brand-accent mb-3">
              <Film className="w-5 h-5" />
            </div>
            <h3 className="text-sm font-extrabold text-brand-text">{t("director.onboarding.filmTitle")}</h3>
            <p className="text-xs text-brand-muted mt-1.5 leading-relaxed">
              {t("director.onboarding.filmDesc")}
            </p>
          </button>

          {/* Card 2: Music clip */}
          <button
            type="button"
            onClick={() => setMode("music_clip")}
            className={`text-left p-5 rounded-2xl border-2 transition-all cursor-pointer ${
              mode === "music_clip"
                ? "bg-brand-card border-brand-accent shadow-lg"
                : "bg-brand-card/60 border-brand-border hover:border-brand-accent/50"
            }`}
          >
            <div className="w-10 h-10 rounded-xl bg-brand-accent/15 border border-brand-accent/35 flex items-center justify-center text-brand-accent mb-3">
              <Music className="w-5 h-5" />
            </div>
            <h3 className="text-sm font-extrabold text-brand-text">{t("director.onboarding.musicTitle")}</h3>
            <p className="text-xs text-brand-muted mt-1.5 leading-relaxed">
              {t("director.onboarding.musicDesc")}
            </p>
          </button>
        </div>

        <div className="bg-brand-card border border-brand-border rounded-xl p-4 flex flex-col sm:flex-row gap-3 items-stretch sm:items-end">
          <div className="flex-1 space-y-1">
            <label className="text-[11px] font-bold text-brand-muted uppercase">
              {t("director.onboarding.projectNameLabel")}
            </label>
            <input
              type="text"
              value={title}
              onChange={(e) => setTitle(e.target.value)}
              placeholder={
                mode === "music_clip"
                  ? t("director.onboarding.placeholderMusic")
                  : t("director.onboarding.placeholderFilm")
              }
              className="w-full px-3 py-2 rounded-lg bg-brand-input border border-brand-border text-xs text-brand-text focus:outline-none focus:border-brand-accent"
            />
          </div>

          <div className="space-y-1">
            <label className="text-[11px] font-bold text-brand-muted uppercase block">
              {t("director.onboarding.aspectLabel")}
            </label>
            <div className="flex items-center bg-brand-black border border-brand-border rounded-lg p-0.5">
              {(["16:9", "9:16", "1:1"] as DirectorAspectRatio[]).map((ar) => (
                <button
                  key={ar}
                  type="button"
                  onClick={() => setAspectRatio(ar)}
                  className={`px-3 py-1.5 rounded-md text-xs font-mono font-bold transition-all cursor-pointer ${
                    aspectRatio === ar
                      ? "bg-brand-accent text-on-accent"
                      : "text-brand-muted hover:text-brand-text"
                  }`}
                >
                  {ar}
                </button>
              ))}
            </div>
          </div>

          <button
            type="submit"
            disabled={isCreating}
            className="inline-flex items-center justify-center gap-2 px-5 py-2.5 rounded-lg bg-brand-accent hover:bg-brand-accent-hover disabled:opacity-50 text-on-accent text-xs font-extrabold transition-all cursor-pointer shrink-0"
          >
            {isCreating ? (
              <RefreshCw className="w-4 h-4 animate-spin" />
            ) : (
              <>
                <span>{t("director.onboarding.createBtn")}</span>
                <ArrowRight className="w-4 h-4" />
              </>
            )}
          </button>
        </div>
      </form>
    </div>
  );
};
