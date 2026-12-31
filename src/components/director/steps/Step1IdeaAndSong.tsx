import React, { useEffect, useRef, useState } from "react";
import {
  Music,
  Sparkles,
  Upload,
  RefreshCw,
  ArrowRight,
  FileText,
  Wand2,
  PenLine,
  Play,
  Pause,
  Scissors,
  Users,
  Check,
  ChevronDown,
  ChevronUp,
  MapPin,
  Box,
  X,
  FolderOpen,
  Image as ImageIcon,
} from "lucide-react";
import { BibleAssetKind, DirectorBibleAsset, DirectorProject, TranscriptSegment } from "../../../types/director";
import { CharacterCard } from "../../../types/prompt";
import { convertFileSrc, listCharacters } from "../../../utils/tauri";
import { AudioTimelineBar } from "../AudioTimelineBar";
import { useI18n } from "../../../i18n";

function formatSecToMmSs(sec: number): string {
  const s = Math.max(0, Number.isFinite(sec) ? sec : 0);
  const mins = Math.floor(s / 60);
  const rem = s - mins * 60;
  return `${mins}:${rem < 10 ? "0" : ""}${rem.toFixed(1)}`;
}

function parseTimeInput(raw: string): number | null {
  const cleaned = raw.trim().replace(/,/g, ".");
  if (!cleaned) return null;
  if (cleaned.includes(":")) {
    const parts = cleaned.split(":");
    if (parts.length !== 2) return null;
    const mins = Number(parts[0].trim());
    const secs = Number(parts[1].trim());
    if (!Number.isFinite(mins) || !Number.isFinite(secs) || mins < 0 || secs < 0 || secs >= 60) {
      return null;
    }
    return mins * 60 + secs;
  }
  const val = Number(cleaned);
  if (!Number.isFinite(val) || val < 0) return null;
  return val;
}

function formatSegmentsAsLrc(segments: TranscriptSegment[]): string {
  return segments
    .map((s) => {
      const t = Math.max(0, Number.isFinite(s.start_sec) ? s.start_sec : 0);
      const mins = Math.floor(t / 60);
      const secs = t - mins * 60;
      const mm = String(mins).padStart(2, "0");
      const ss = secs < 10 ? `0${secs.toFixed(2)}` : secs.toFixed(2);
      return `[${mm}:${ss}] ${s.text.trim()}`;
    })
    .join("\n");
}

interface Step1IdeaAndSongProps {
  workspacePath: string;
  project: DirectorProject;
  songLanguage: string;
  onSongLanguageChange: (lang: string) => void;
  onUpdateProject: (patch: Partial<DirectorProject>) => void;
  onPickAudio: () => Promise<void>;
  onDropAudioFile: (file: File) => Promise<void>;
  onAnalyzeSong: (audioPath: string, langOverride?: string, lyricsHint?: string) => Promise<void>;
  onUpdateLyricsText: (text: string) => void;
  onGenerateScriptAndBible: (idea: string, style: string, directorTone: string) => Promise<void>;
  onAddPrecastFromDisk?: (kind: BibleAssetKind) => Promise<void>;
  onAddPrecastFromGallery?: (kind: BibleAssetKind) => void;
  onAuditScript: () => Promise<void>;
  auditSummaryRu?: string | null;
  onDismissAuditSummary?: () => void;
  onNextStep: () => void;
  isAnalyzingSong?: boolean;
  isGeneratingScript?: boolean;
  isAuditingScript?: boolean;
  disabled?: boolean;
}

const SONG_LANGUAGES = [
  { id: "ru", label: "RU" },
  { id: "en", label: "EN" },
  { id: "auto", label: "director.step1.auto" },
];

const DIRECTOR_TONES = [
  { id: "realism", label: "director.step1.toneRealism" },
  { id: "tension", label: "director.step1.toneTension" },
  { id: "lyric", label: "director.step1.toneLyric" },
  { id: "drive", label: "director.step1.toneDrive" },
];

const STYLE_CHIPS = [
  { id: "cinematic realistic", label: "director.step1.styleCinema" },
  { id: "neon cyberpunk night", label: "director.step1.styleCyber" },
  { id: "anime stylized dramatic", label: "director.step1.styleAnime" },
  { id: "dark noir thriller", label: "director.step1.styleNoir" },
  { id: "epic dark fantasy", label: "director.step1.styleFantasy" },
];

const LOOKBOOK_LIGHTING = [
  { id: "", label: "director.step1.auto" },
  { id: "golden_hour", label: "director.step1.lightGolden" },
  { id: "neon_rim", label: "director.step1.lightNeon" },
  { id: "soft_overcast", label: "director.step1.lightSoft" },
  { id: "noir_chiaroscuro", label: "director.step1.lightNoir" },
  { id: "studio_key", label: "director.step1.lightStudio" },
];

const LOOKBOOK_PALETTE = [
  { id: "", label: "director.step1.auto" },
  { id: "natural", label: "director.step1.palNatural" },
  { id: "warm_film", label: "director.step1.palWarm" },
  { id: "teal_orange", label: "director.step1.palTealOrange" },
  { id: "cold_muted", label: "director.step1.palCold" },
  { id: "vibrant", label: "director.step1.palVibrant" },
];

const LOOKBOOK_CAMERA = [
  { id: "", label: "director.step1.auto" },
  { id: "smooth_cinema", label: "director.step1.camSmooth" },
  { id: "handheld_live", label: "director.step1.camHandheld" },
  { id: "static_composed", label: "director.step1.camStatic" },
  { id: "dynamic_clip", label: "director.step1.camDynamic" },
];

const IDEA_EXAMPLES_FILM = [
  {
    label: "director.step1.exFilm1Label",
    style: "dark noir thriller",
    idea: "director.step1.exFilm1Idea",
  },
  {
    label: "director.step1.exFilm2Label",
    style: "neon cyberpunk night",
    idea: "director.step1.exFilm2Idea",
  },
  {
    label: "director.step1.exFilm3Label",
    style: "cinematic realistic",
    idea: "director.step1.exFilm3Idea",
  },
];

const IDEA_EXAMPLES_CLIP = [
  {
    label: "director.step1.exMusic1Label",
    style: "neon cyberpunk night",
    idea: "director.step1.exMusic1Idea",
  },
  {
    label: "director.step1.exMusic2Label",
    style: "cinematic realistic",
    idea: "director.step1.exMusic2Idea",
  },
  {
    label: "director.step1.exMusic3Label",
    style: "anime stylized dramatic",
    idea: "director.step1.exMusic3Idea",
  },
];

export const Step1IdeaAndSong: React.FC<Step1IdeaAndSongProps> = ({
  workspacePath,
  project,
  songLanguage,
  onSongLanguageChange,
  onUpdateProject,
  onPickAudio,
  onDropAudioFile,
  onAnalyzeSong,
  onUpdateLyricsText,
  onGenerateScriptAndBible,
  onAddPrecastFromDisk,
  onAddPrecastFromGallery,
  onAuditScript,
  auditSummaryRu = null,
  onDismissAuditSummary,
  onNextStep,
  isAnalyzingSong = false,
  isGeneratingScript = false,
  isAuditingScript = false,
  disabled = false,
}) => {
  const { t } = useI18n();
  const isMusicClip = project.project_mode === "music_clip";
  const selectedStyle = project.visual_style || STYLE_CHIPS[0].id;
  const selectedTone = project.director_tone || DIRECTOR_TONES[0].id;
  const selectedLighting = project.lookbook_lighting || "";
  const selectedPalette = project.lookbook_palette || "";
  const selectedCamera = project.lookbook_camera || "";
  const [showManualScript, setShowManualScript] = useState(false);
  const [isLookbookOpen, setIsLookbookOpen] = useState(false);
  const [isDraggingAudio, setIsDraggingAudio] = useState(false);
  const [playMode, setPlayMode] = useState<"none" | "segment" | "full">("none");
  const [playbackTimeSec, setPlaybackTimeSec] = useState<number | null>(null);
  const [savedCharacters, setSavedCharacters] = useState<CharacterCard[]>([]);
  const [openAddMenu, setOpenAddMenu] = useState<null | BibleAssetKind>(null);
  const ideaTextareaRef = useRef<HTMLTextAreaElement | null>(null);
  const addMenuContainerRef = useRef<HTMLDivElement | null>(null);
  const segmentAudioRef = useRef<HTMLAudioElement | null>(null);

  useEffect(() => {
    if (!openAddMenu) return;
    const onDocClick = (ev: MouseEvent) => {
      if (
        addMenuContainerRef.current &&
        !addMenuContainerRef.current.contains(ev.target as Node)
      ) {
        setOpenAddMenu(null);
      }
    };
    document.addEventListener("mousedown", onDocClick);
    return () => document.removeEventListener("mousedown", onDocClick);
  }, [openAddMenu]);

  const insertHandleAtCursor = (handle: string) => {
    const tag = handle.startsWith("@") ? handle : `@${handle}`;
    const current = project.story_idea || "";
    const ta = ideaTextareaRef.current;
    const start = ta ? ta.selectionStart ?? current.length : current.length;
    const end = ta ? ta.selectionEnd ?? current.length : current.length;
    const before = current.slice(0, start);
    const after = current.slice(end);
    const needLeadSpace = before.length > 0 && !/\s$/.test(before);
    const needTrailSpace = after.length === 0 || !/^\s/.test(after);
    const inserted = `${needLeadSpace ? " " : ""}${tag}${needTrailSpace ? " " : ""}`;
    const nextVal = `${before}${inserted}${after}`;
    onUpdateProject({ story_idea: nextVal });
    const nextPos = before.length + inserted.length;
    window.requestAnimationFrame(() => {
      const el = ideaTextareaRef.current;
      if (el) {
        el.focus();
        el.setSelectionRange(nextPos, nextPos);
      }
    });
  };

  const removeBibleRef = (assetId: string) => {
    const existing = project.bible_assets || [];
    onUpdateProject({ bible_assets: existing.filter((a) => a.id !== assetId) });
  };

  useEffect(() => {
    let active = true;
    if (!workspacePath) return;
    listCharacters(workspacePath)
      .then((list) => {
        if (active) setSavedCharacters(list || []);
      })
      .catch(() => {});
    return () => {
      active = false;
    };
  }, [workspacePath]);

  const togglePrecastCharacter = (card: CharacterCard) => {
    const existing = project.bible_assets || [];
    const found = existing.find(
      (a) => a.kind === "character" && a.character_card_id === card.id
    );
    if (found) {
      onUpdateProject({
        bible_assets: existing.filter((a) => a.id !== found.id),
      });
      return;
    }
    const panelPaths = (card.panels || []).map((p) => p.path).filter(Boolean);
    const imgs =
      panelPaths.length > 0
        ? Array.from(new Set(panelPaths))
        : card.image_path
        ? [card.image_path]
        : [];
    const safeId = `char_${card.id.replace(/[^a-zA-Z0-9_]/g, "").slice(0, 12) || Date.now().toString(36)}`;
    const handle =
      card.handle?.trim() ||
      `@${card.display_name.toLowerCase().replace(/\s+/g, "_").replace(/[^a-z0-9_\u0430-\u044f\u0451]/gi, "")}`;
    const newAsset: DirectorBibleAsset = {
      id: safeId,
      kind: "character",
      name: card.display_name,
      handle,
      description_ru: card.description_ru || "",
      description_en: card.description_en || "",
      image_paths: imgs,
      character_card_id: card.id,
    };
    onUpdateProject({
      bible_assets: [...existing, newAsset],
    });
  };

  const selectedPrecastIds = new Set(
    (project.bible_assets || [])
      .filter((a) => a.kind === "character" && a.character_card_id)
      .map((a) => a.character_card_id as string)
  );

  const trackDuration = project.music_analysis?.duration_sec || 0;
  const minClipLen = trackDuration > 0 ? Math.min(5, trackDuration) : 5;
  const clipStart = Math.max(0, Math.min(project.clip_start_sec ?? 0, Math.max(0, trackDuration - minClipLen)));
  const clipEnd = Math.max(
    clipStart + minClipLen,
    Math.min(project.clip_end_sec ?? trackDuration, trackDuration || clipStart + 30)
  );
  const clipLen = Math.max(0, clipEnd - clipStart);

  const [startDraft, setStartDraft] = useState(clipStart.toFixed(1));
  const [endDraft, setEndDraft] = useState(clipEnd.toFixed(1));
  const [isStartFocused, setIsStartFocused] = useState(false);
  const [isEndFocused, setIsEndFocused] = useState(false);

  useEffect(() => {
    if (!isStartFocused) {
      setStartDraft(clipStart.toFixed(1));
    }
  }, [clipStart, isStartFocused]);

  useEffect(() => {
    if (!isEndFocused) {
      setEndDraft(clipEnd.toFixed(1));
    }
  }, [clipEnd, isEndFocused]);

  const commitStart = () => {
    const parsed = parseTimeInput(startDraft);
    if (parsed === null) {
      setStartDraft(clipStart.toFixed(1));
      return;
    }
    const maxStart = Math.max(0, clipEnd - minClipLen);
    const clamped = Number(Math.max(0, Math.min(maxStart, parsed)).toFixed(1));
    setStartDraft(clamped.toFixed(1));
    onUpdateProject({ clip_start_sec: clamped });
  };

  const commitEnd = () => {
    const parsed = parseTimeInput(endDraft);
    if (parsed === null) {
      setEndDraft(clipEnd.toFixed(1));
      return;
    }
    const maxEnd = trackDuration > 0 ? trackDuration : clipStart + 30;
    const clamped = Number(Math.max(clipStart + minClipLen, Math.min(maxEnd, parsed)).toFixed(1));
    setEndDraft(clamped.toFixed(1));
    onUpdateProject({ clip_end_sec: clamped });
  };

  const nudgeStart = (delta: number) => {
    const maxStart = Math.max(0, clipEnd - minClipLen);
    const next = Number(Math.max(0, Math.min(maxStart, clipStart + delta)).toFixed(1));
    onUpdateProject({ clip_start_sec: next });
  };

  const nudgeEnd = (delta: number) => {
    const maxEnd = trackDuration > 0 ? trackDuration : clipStart + 30;
    const next = Number(Math.max(clipStart + minClipLen, Math.min(maxEnd, clipEnd + delta)).toFixed(1));
    onUpdateProject({ clip_end_sec: next });
  };

  const isAllPreset =
    trackDuration > 0 && Math.abs(clipStart) <= 0.2 && Math.abs(clipEnd - trackDuration) <= 0.2;
  const is15Preset =
    !isAllPreset && Math.abs(clipLen - Math.min(15, trackDuration || 15)) <= 0.2;
  const is30Preset =
    !isAllPreset && Math.abs(clipLen - Math.min(30, trackDuration || 30)) <= 0.2;

  const activeLookbookBadges = [
    selectedLighting ? LOOKBOOK_LIGHTING.find((o) => o.id === selectedLighting)?.label : null,
    selectedPalette ? LOOKBOOK_PALETTE.find((o) => o.id === selectedPalette)?.label : null,
    selectedCamera ? LOOKBOOK_CAMERA.find((o) => o.id === selectedCamera)?.label : null,
  ].filter(Boolean) as string[];

  useEffect(() => {
    const el = segmentAudioRef.current;
    setPlayMode("none");
    setPlaybackTimeSec(null);
    return () => {
      if (el) {
        el.pause();
      }
    };
  }, [project.global_audio_path]);

  useEffect(() => {
    if (playMode === "none") return;
    let rafId = 0;
    const tick = () => {
      const el = segmentAudioRef.current;
      if (el && !el.paused) {
        const cur = el.currentTime;
        setPlaybackTimeSec(cur);
        if (playMode === "segment" && cur >= clipEnd) {
          el.pause();
          setPlayMode("none");
          return;
        }
        rafId = requestAnimationFrame(tick);
      }
    };
    rafId = requestAnimationFrame(tick);
    return () => cancelAnimationFrame(rafId);
  }, [playMode, clipEnd]);

  const togglePlaySegment = () => {
    const el = segmentAudioRef.current;
    if (!el || !project.global_audio_path) return;
    if (playMode === "segment") {
      el.pause();
      setPlayMode("none");
    } else {
      el.currentTime = clipStart;
      setPlaybackTimeSec(clipStart);
      void el.play().then(() => setPlayMode("segment")).catch(() => setPlayMode("none"));
    }
  };

  const togglePlayFull = () => {
    const el = segmentAudioRef.current;
    if (!el || !project.global_audio_path) return;
    if (playMode === "full") {
      el.pause();
      setPlayMode("none");
    } else {
      if (el.ended || el.currentTime >= trackDuration - 0.1) {
        el.currentTime = 0;
      }
      setPlaybackTimeSec(el.currentTime);
      void el.play().then(() => setPlayMode("full")).catch(() => setPlayMode("none"));
    }
  };

  const handleSeek = (sec: number) => {
    const el = segmentAudioRef.current;
    if (!el || !project.global_audio_path) return;
    const clamped = Math.max(0, Math.min(trackDuration || sec, sec));
    el.currentTime = clamped;
    setPlaybackTimeSec(clamped);
  };

  const formatMmSsShort = (sec: number) => {
    const s = Math.max(0, Number.isFinite(sec) ? sec : 0);
    const m = Math.floor(s / 60);
    const r = Math.floor(s % 60);
    return `${m}:${String(r).padStart(2, "0")}`;
  };

  const applySegmentPreset = (lenSec: number | "all") => {
    if (!trackDuration) return;
    if (lenSec === "all") {
      onUpdateProject({ clip_start_sec: 0, clip_end_sec: Number(trackDuration.toFixed(1)) });
      return;
    }
    const start = Math.max(0, Math.min(clipStart, Math.max(0, trackDuration - 1)));
    const end = Math.min(trackDuration, start + lenSec);
    onUpdateProject({
      clip_start_sec: Number(start.toFixed(1)),
      clip_end_sec: Number(end.toFixed(1)),
    });
  };

  const lyricsTextValue = (() => {
    const tr = project.music_analysis?.transcript;
    if (!tr) return "";
    if (tr.full_text && /\[\d{1,2}:\d{2}/.test(tr.full_text)) {
      return tr.full_text;
    }
    if (tr.segments && tr.segments.length > 0) {
      return formatSegmentsAsLrc(tr.segments);
    }
    return tr.full_text || "";
  })();

  const handleAudioDrop = async (e: React.DragEvent<HTMLDivElement>) => {
    e.preventDefault();
    e.stopPropagation();
    setIsDraggingAudio(false);
    if (disabled || isAnalyzingSong) return;
    const file = e.dataTransfer.files?.[0];
    if (file) {
      await onDropAudioFile(file);
    }
  };

  const hasScript = Boolean(project.script_ru?.trim());
  const isScriptVisible = hasScript || showManualScript;
  const examples = isMusicClip ? IDEA_EXAMPLES_CLIP : IDEA_EXAMPLES_FILM;

  const audioName = project.global_audio_path
    ? project.global_audio_path.split(/[\\/]/).pop()
    : null;

  return (
    <div className="space-y-4">
      {/* Music track block for music_clip mode */}
      {isMusicClip && (
        <div
          onDragOver={(e) => {
            e.preventDefault();
            e.stopPropagation();
            if (!disabled && !isAnalyzingSong) setIsDraggingAudio(true);
          }}
          onDragLeave={(e) => {
            if (e.currentTarget.contains(e.relatedTarget as Node)) return;
            setIsDraggingAudio(false);
          }}
          onDrop={handleAudioDrop}
          className={`bg-brand-card border rounded-xl p-4 space-y-3 transition-colors ${
            isDraggingAudio
              ? "border-brand-accent bg-brand-accent/10"
              : "border-brand-border"
          }`}
        >
          {!project.global_audio_path ? (
            <button
              type="button"
              disabled={disabled || isAnalyzingSong}
              onClick={onPickAudio}
              className={`w-full py-6 px-4 rounded-xl border-2 border-dashed transition-all flex flex-col items-center justify-center gap-2 cursor-pointer disabled:opacity-50 ${
                isDraggingAudio
                  ? "border-brand-accent bg-brand-accent/10"
                  : "border-brand-accent/40 hover:border-brand-accent bg-brand-black/40 hover:bg-brand-accent/5"
              }`}
            >
              <div className="w-10 h-10 rounded-full bg-brand-accent/15 border border-brand-accent/30 flex items-center justify-center text-brand-accent">
                <Upload className="w-5 h-5" />
              </div>
              <div className="text-sm font-extrabold text-brand-text">
                {isDraggingAudio
                  ? t("director.step1.dropAudioHere")
                  : t("director.step1.dropOrPickSong")}
              </div>
              <div className="text-xs text-brand-muted">
                {t("director.step1.audioFormatsHint")}
              </div>
            </button>
          ) : (
            <>
              <div className="flex flex-wrap items-center justify-between gap-2">
                <div className="flex items-center gap-2 min-w-0">
                  <div className="w-8 h-8 rounded-lg bg-brand-accent/15 border border-brand-accent/30 flex items-center justify-center text-brand-accent shrink-0">
                    <Music className="w-4 h-4" />
                  </div>
                  <div className="min-w-0">
                    <div className="text-xs font-extrabold text-brand-text truncate max-w-md">
                      {audioName}
                    </div>
                    <div className="text-[10px] text-brand-muted">
                      {isAnalyzingSong
                        ? t("director.step1.analyzingCpu")
                        : project.music_analysis
                        ? t("director.step1.analyzedHint")
                        : t("director.step1.pressReanalyze")}
                    </div>
                  </div>
                </div>

                <div className="flex flex-wrap items-center gap-2">
                  {/* Audio track kind toggle: Song vs Voiceover/Podcast */}
                  <div className="inline-flex items-center bg-brand-black border border-brand-border rounded-lg p-0.5">
                    {(["song", "voiceover"] as const).map((kind) => {
                      const active = (project.audio_track_kind || "song") === kind;
                      return (
                        <button
                          key={kind}
                          type="button"
                          disabled={disabled || isAnalyzingSong}
                          onClick={() => onUpdateProject({ audio_track_kind: kind })}
                          title={kind === "voiceover" ? t("director.step1.audioKindHintVoiceover") : undefined}
                          className={`px-2.5 py-1 rounded-md text-[11px] font-bold transition-all cursor-pointer whitespace-nowrap ${
                            active
                              ? "bg-brand-accent text-on-accent"
                              : "text-brand-muted hover:text-brand-text"
                          }`}
                        >
                          {kind === "song"
                            ? t("director.step1.audioKindSong")
                            : t("director.step1.audioKindVoiceover")}
                        </button>
                      );
                    })}
                  </div>

                  {/* Song language pills */}
                  <div className="inline-flex items-center bg-brand-black border border-brand-border rounded-lg p-0.5">
                    {SONG_LANGUAGES.map((lang) => (
                      <button
                        key={lang.id}
                        type="button"
                        disabled={disabled || isAnalyzingSong}
                        onClick={() => onSongLanguageChange(lang.id)}
                        className={`px-2 py-1 rounded-md text-[10px] font-bold transition-all cursor-pointer ${
                          songLanguage === lang.id
                            ? "bg-brand-accent text-on-accent"
                            : "text-brand-muted hover:text-brand-text"
                        }`}
                      >
                        {lang.label}
                      </button>
                    ))}
                  </div>

                  <button
                    type="button"
                    disabled={disabled || isAnalyzingSong}
                    onClick={onPickAudio}
                    className="inline-flex items-center gap-1.5 px-3 py-1.5 rounded-lg bg-brand-input hover:bg-brand-border border border-brand-border text-xs font-bold text-brand-text transition-all cursor-pointer"
                  >
                    <Upload className="w-3.5 h-3.5 text-brand-accent" />
                    {t("director.step1.changeTrack")}
                  </button>

                  <button
                    type="button"
                    disabled={disabled || isAnalyzingSong}
                    onClick={() => onAnalyzeSong(project.global_audio_path!)}
                    className="inline-flex items-center gap-1.5 px-3 py-1.5 rounded-lg bg-brand-input hover:bg-brand-border border border-brand-border text-xs font-bold text-brand-text transition-all cursor-pointer disabled:opacity-50"
                  >
                    {isAnalyzingSong ? (
                      <RefreshCw className="w-3.5 h-3.5 animate-spin text-brand-accent" />
                    ) : (
                      <Sparkles className="w-3.5 h-3.5 text-brand-accent" />
                    )}
                    {isAnalyzingSong ? t("director.step1.analyzing") : t("director.step1.reanalyze")}
                  </button>
                </div>
              </div>

              {project.music_analysis && (
                <div className="space-y-2.5">
                  <AudioTimelineBar
                    analysis={project.music_analysis}
                    clipStartSec={clipStart}
                    clipEndSec={clipEnd}
                    onClipRangeChange={(s, e) =>
                      onUpdateProject({ clip_start_sec: s, clip_end_sec: e })
                    }
                    playbackTimeSec={playbackTimeSec}
                    onSeek={handleSeek}
                  />

                  {/* Working song segment picker + preview */}
                  <div className="bg-brand-black/40 border border-brand-border rounded-lg p-2.5 space-y-2">
                    <audio
                      ref={segmentAudioRef}
                      src={project.global_audio_path ? convertFileSrc(project.global_audio_path) : undefined}
                      onTimeUpdate={(e) => {
                        const cur = e.currentTarget.currentTime;
                        setPlaybackTimeSec(cur);
                        if (playMode === "segment" && cur >= clipEnd) {
                          e.currentTarget.pause();
                          setPlayMode("none");
                        }
                      }}
                      onEnded={() => setPlayMode("none")}
                    />
                    <div className="flex flex-wrap items-center justify-between gap-2">
                      <span className="text-[11px] font-bold text-brand-text flex items-center gap-1.5">
                        <Scissors className="w-3.5 h-3.5 text-brand-accent" />
                        {t("director.step1.clipWindowHeading")}
                        <span className="font-mono text-[10px] text-brand-accent bg-brand-accent/15 border border-brand-accent/30 px-1.5 py-0.5 rounded">
                          {t("director.step1.secFloat", { s: clipLen.toFixed(1) })}
                        </span>
                      </span>
                      <div className="flex flex-wrap items-center gap-1.5">
                        <button
                          type="button"
                          onClick={() => applySegmentPreset(15)}
                          className={`px-2 py-0.5 rounded border text-[10px] font-bold cursor-pointer transition-colors ${
                            is15Preset
                              ? "bg-brand-accent/20 border-brand-accent/60 text-brand-accent"
                              : "bg-brand-input hover:bg-brand-border border-brand-border text-brand-text"
                          }`}
                        >
                          {t("director.step1.sec15")}
                        </button>
                        <button
                          type="button"
                          onClick={() => applySegmentPreset(30)}
                          className={`px-2 py-0.5 rounded border text-[10px] font-bold cursor-pointer transition-colors ${
                            is30Preset
                              ? "bg-brand-accent/20 border-brand-accent/60 text-brand-accent"
                              : "bg-brand-input hover:bg-brand-border border-brand-border text-brand-text"
                          }`}
                        >
                          {t("director.step1.sec30")}
                        </button>
                        <button
                          type="button"
                          onClick={() => applySegmentPreset("all")}
                          className={`px-2 py-0.5 rounded border text-[10px] font-bold cursor-pointer transition-colors ${
                            isAllPreset
                              ? "bg-brand-accent/20 border-brand-accent/60 text-brand-accent"
                              : "bg-brand-input hover:bg-brand-border border-brand-border text-brand-text"
                          }`}
                        >
                          {t("director.step1.fullTrack")}
                        </button>
                        <button
                          type="button"
                          onClick={togglePlayFull}
                          className="inline-flex items-center gap-1 px-2.5 py-0.5 rounded bg-brand-input hover:bg-brand-border border border-brand-border text-brand-text text-[10px] font-bold cursor-pointer"
                        >
                          {playMode === "full" ? (
                            <>
                              <Pause className="w-3 h-3 text-brand-accent" />
                              <span className="font-mono">
                                {formatMmSsShort(playbackTimeSec ?? 0)} / {formatMmSsShort(trackDuration)}
                              </span>
                            </>
                          ) : (
                            <>
                              <Play className="w-3 h-3 text-brand-accent" />
                              <span>
                                {t("director.step1.fullSongProgress", { cur: formatMmSsShort(playbackTimeSec ?? 0), total: formatMmSsShort(trackDuration) })}
                              </span>
                            </>
                          )}
                        </button>
                        <button
                          type="button"
                          onClick={togglePlaySegment}
                          className="inline-flex items-center gap-1 px-2.5 py-0.5 rounded bg-brand-accent hover:bg-brand-accent-hover text-on-accent text-[10px] font-extrabold cursor-pointer"
                        >
                          {playMode === "segment" ? (
                            <>
                              <Pause className="w-3 h-3" />
                              {t("director.step1.pause")}
                            </>
                          ) : (
                            <>
                              <Play className="w-3 h-3" />
                              {t("director.step1.playSegment")}
                            </>
                          )}
                        </button>
                      </div>
                    </div>

                    <div className="grid grid-cols-2 gap-3">
                      <div className="space-y-1">
                        <div className="flex justify-between text-[10px] text-brand-muted">
                          <span>{t("director.step1.startLabel")}</span>
                          <span className="font-mono text-brand-text">{formatSecToMmSs(clipStart)}</span>
                        </div>
                        <div className="flex items-center gap-1">
                          <button
                            type="button"
                            disabled={disabled || isAnalyzingSong}
                            onClick={() => nudgeStart(-1)}
                            title={t("director.step1.startMinusTip")}
                            className="px-1.5 py-1 rounded bg-brand-input hover:bg-brand-border border border-brand-border text-[10px] font-mono font-bold text-brand-muted hover:text-brand-text cursor-pointer disabled:opacity-40 shrink-0"
                          >
                            {t("director.step1.minus1s")}
                          </button>
                          <input
                            type="text"
                            inputMode="decimal"
                            value={startDraft}
                            onFocus={() => setIsStartFocused(true)}
                            onChange={(e) => setStartDraft(e.target.value)}
                            onBlur={() => {
                              setIsStartFocused(false);
                              commitStart();
                            }}
                            onKeyDown={(e) => {
                              if (e.key === "Enter") {
                                commitStart();
                                e.currentTarget.blur();
                              } else if (e.key === "Escape") {
                                setStartDraft(clipStart.toFixed(1));
                                e.currentTarget.blur();
                              }
                            }}
                            placeholder={t("director.step1.startPlaceholder")}
                            className="flex-1 min-w-0 px-2 py-1 rounded bg-brand-input border border-brand-border text-[11px] font-mono text-brand-text focus:outline-none focus:border-brand-accent"
                          />
                          <button
                            type="button"
                            disabled={disabled || isAnalyzingSong}
                            onClick={() => nudgeStart(1)}
                            title={t("director.step1.startPlusTip")}
                            className="px-1.5 py-1 rounded bg-brand-input hover:bg-brand-border border border-brand-border text-[10px] font-mono font-bold text-brand-muted hover:text-brand-text cursor-pointer disabled:opacity-40 shrink-0"
                          >
                            {t("director.step1.plus1s")}
                          </button>
                        </div>
                      </div>
                      <div className="space-y-1">
                        <div className="flex justify-between text-[10px] text-brand-muted">
                          <span>{t("director.step1.endLabel")}</span>
                          <span className="font-mono text-brand-text">{formatSecToMmSs(clipEnd)}</span>
                        </div>
                        <div className="flex items-center gap-1">
                          <button
                            type="button"
                            disabled={disabled || isAnalyzingSong}
                            onClick={() => nudgeEnd(-1)}
                            title={t("director.step1.endMinusTip")}
                            className="px-1.5 py-1 rounded bg-brand-input hover:bg-brand-border border border-brand-border text-[10px] font-mono font-bold text-brand-muted hover:text-brand-text cursor-pointer disabled:opacity-40 shrink-0"
                          >
                            {t("director.step1.minus1s")}
                          </button>
                          <input
                            type="text"
                            inputMode="decimal"
                            value={endDraft}
                            onFocus={() => setIsEndFocused(true)}
                            onChange={(e) => setEndDraft(e.target.value)}
                            onBlur={() => {
                              setIsEndFocused(false);
                              commitEnd();
                            }}
                            onKeyDown={(e) => {
                              if (e.key === "Enter") {
                                commitEnd();
                                e.currentTarget.blur();
                              } else if (e.key === "Escape") {
                                setEndDraft(clipEnd.toFixed(1));
                                e.currentTarget.blur();
                              }
                            }}
                            placeholder={t("director.step1.endPlaceholder")}
                            className="flex-1 min-w-0 px-2 py-1 rounded bg-brand-input border border-brand-border text-[11px] font-mono text-brand-text focus:outline-none focus:border-brand-accent"
                          />
                          <button
                            type="button"
                            disabled={disabled || isAnalyzingSong}
                            onClick={() => nudgeEnd(1)}
                            title={t("director.step1.endPlusTip")}
                            className="px-1.5 py-1 rounded bg-brand-input hover:bg-brand-border border border-brand-border text-[10px] font-mono font-bold text-brand-muted hover:text-brand-text cursor-pointer disabled:opacity-40 shrink-0"
                          >
                            {t("director.step1.plus1s")}
                          </button>
                        </div>
                      </div>
                    </div>
                  </div>

                  <div className="space-y-1.5">
                    <div className="flex flex-wrap items-center justify-between gap-2 text-[10px] text-brand-muted">
                      <span className="font-bold text-brand-text">
                        {t("director.step1.lyricsHeading")}
                      </span>
                      <div className="flex items-center gap-2">
                        <span>
                          {project.music_analysis.transcript.language
                            ? t("director.step1.langLabel", { lang: project.music_analysis.transcript.language.toUpperCase() })
                            : t("director.step1.noLinesDetected")}
                        </span>
                        <button
                          type="button"
                          disabled={
                            disabled ||
                            isAnalyzingSong ||
                            !lyricsTextValue.trim()
                          }
                          onClick={() =>
                            onAnalyzeSong(
                              project.global_audio_path!,
                              songLanguage,
                              lyricsTextValue
                            )
                          }
                          title={t("director.step1.syncLyricsTip")}
                          className="inline-flex items-center gap-1 px-2 py-0.5 rounded bg-brand-accent/15 hover:bg-brand-accent/25 border border-brand-accent/40 text-brand-accent text-[10px] font-bold cursor-pointer disabled:opacity-40"
                        >
                          <Sparkles className="w-3 h-3" />
                          {t("director.step1.syncLyricsBtn")}
                        </button>
                      </div>
                    </div>
                    <textarea
                      value={lyricsTextValue}
                      onChange={(e) => onUpdateLyricsText(e.target.value)}
                      rows={5}
                      placeholder={t("director.step1.lyricsPlaceholder")}
                      className="w-full bg-brand-black/40 border border-brand-border rounded-lg p-2 text-[11px] font-mono text-brand-text focus:outline-none focus:border-brand-accent resize-y"
                    />
                  </div>
                </div>
              )}
            </>
          )}
        </div>
      )}

      {/* Idea + Style + Single Primary CTA */}
      <div className="bg-brand-card border border-brand-border rounded-xl p-4 space-y-3">
        <div className="flex flex-wrap items-center justify-between gap-2">
          <div>
            <h3 className="text-sm font-extrabold text-brand-text flex items-center gap-2">
              <Wand2 className="w-4 h-4 text-brand-accent" />
              {t("director.step1.ideaHeading")}
            </h3>
            <p className="text-xs text-brand-muted mt-0.5">
              {isMusicClip
                ? t("director.step1.ideaSubMusic")
                : t("director.step1.ideaSubFilm")}
            </p>
          </div>
        </div>

        {/* Compact Project References Dock (<= 1-2 rows, click chip to insert @handle at cursor) */}
        <div ref={addMenuContainerRef} className="space-y-1.5">
          <div className="flex flex-wrap items-center justify-between gap-1.5">
            <div className="flex items-center gap-1.5 text-[10px] font-bold text-brand-muted">
              <Users className="w-3.5 h-3.5 text-brand-accent shrink-0" />
              <span>{t("director.step1.refsDockHeading")}</span>
              {(project.bible_assets?.length || 0) > 0 && (
                <span className="px-1.5 py-0.5 rounded bg-brand-accent/15 border border-brand-accent/40 text-brand-accent font-mono">
                  {project.bible_assets?.length || 0}
                </span>
              )}
            </div>
            <div className="flex flex-wrap items-center gap-1 relative">
              {(
                [
                  { kind: "character" as const, label: t("director.step1.addCharBtn"), cls: "hover:border-brand-accent/60 hover:text-brand-accent" },
                  { kind: "location" as const, label: t("director.step1.addLocBtn"), cls: "hover:border-sky-400/60 hover:text-sky-300" },
                  { kind: "prop" as const, label: t("director.step1.addPropBtn"), cls: "hover:border-emerald-400/60 hover:text-emerald-300" },
                ] as const
              ).map((btn) => (
                <div key={btn.kind} className="relative">
                  <button
                    type="button"
                    disabled={disabled}
                    onClick={() => setOpenAddMenu((prev) => (prev === btn.kind ? null : btn.kind))}
                    className={`px-2 py-0.5 rounded-full text-[10px] font-bold bg-brand-black/50 border border-brand-border text-brand-muted transition-colors cursor-pointer disabled:opacity-40 ${btn.cls}`}
                  >
                    {btn.label}
                  </button>
                  {openAddMenu === btn.kind && (
                    <div className="absolute right-0 top-full mt-1 w-56 rounded-xl bg-brand-card border border-brand-border shadow-2xl p-1.5 z-40 space-y-1">
                      {onAddPrecastFromDisk && (
                        <button
                          type="button"
                          onClick={() => {
                            setOpenAddMenu(null);
                            void onAddPrecastFromDisk(btn.kind);
                          }}
                          className="w-full flex items-center gap-2 px-2.5 py-1.5 rounded-lg text-[11px] font-semibold text-brand-text hover:bg-brand-input transition-colors cursor-pointer text-left"
                        >
                          <FolderOpen className="w-3.5 h-3.5 text-brand-accent shrink-0" />
                          <span>{t("director.step1.pickFromDisk")}</span>
                        </button>
                      )}
                      {onAddPrecastFromGallery && (
                        <button
                          type="button"
                          onClick={() => {
                            setOpenAddMenu(null);
                            onAddPrecastFromGallery(btn.kind);
                          }}
                          className="w-full flex items-center gap-2 px-2.5 py-1.5 rounded-lg text-[11px] font-semibold text-brand-text hover:bg-brand-input transition-colors cursor-pointer text-left"
                        >
                          <ImageIcon className="w-3.5 h-3.5 text-brand-accent shrink-0" />
                          <span>{t("director.step1.pickFromGallery")}</span>
                        </button>
                      )}
                      {btn.kind === "character" && savedCharacters.length > 0 && (
                        <>
                          <div className="border-t border-brand-border/60 my-1 pt-1 px-2 text-[9px] font-bold uppercase tracking-wider text-brand-muted">
                            {t("director.step1.pickFromManager")}
                          </div>
                          <div className="max-h-40 overflow-y-auto space-y-0.5">
                            {savedCharacters.map((card) => {
                              const selected = selectedPrecastIds.has(card.id);
                              const thumb = card.image_path || card.panels?.[0]?.path;
                              return (
                                <button
                                  key={card.id}
                                  type="button"
                                  onClick={() => {
                                    togglePrecastCharacter(card);
                                    setOpenAddMenu(null);
                                  }}
                                  className="w-full flex items-center justify-between gap-2 px-2 py-1 rounded-lg hover:bg-brand-input text-[11px] text-brand-text transition-colors cursor-pointer text-left"
                                >
                                  <span className="flex items-center gap-1.5 min-w-0">
                                    {thumb ? (
                                      <img
                                        src={convertFileSrc(thumb)}
                                        alt={card.display_name}
                                        className="w-4 h-4 rounded-full object-cover shrink-0"
                                      />
                                    ) : (
                                      <Users className="w-3.5 h-3.5 text-brand-muted shrink-0" />
                                    )}
                                    <span className="truncate">{card.display_name}</span>
                                  </span>
                                  {selected && <Check className="w-3 h-3 text-brand-accent shrink-0" />}
                                </button>
                              );
                            })}
                          </div>
                        </>
                      )}
                    </div>
                  )}
                </div>
              ))}
            </div>
          </div>

          {(project.bible_assets?.length || 0) > 0 && (
            <div className="flex flex-wrap items-center gap-1.5">
              {(project.bible_assets || []).map((asset) => {
                const thumb = asset.image_paths?.[0];
                const handle = asset.handle?.trim() || `@${asset.id}`;
                const chipCls =
                  asset.kind === "character"
                    ? "bg-brand-accent/12 border-brand-accent/45 text-brand-text hover:bg-brand-accent/20"
                    : asset.kind === "location"
                    ? "bg-sky-500/12 border-sky-400/45 text-brand-text hover:bg-sky-500/20"
                    : "bg-emerald-500/12 border-emerald-400/45 text-brand-text hover:bg-emerald-500/20";
                const handleCls =
                  asset.kind === "character"
                    ? "text-brand-accent"
                    : asset.kind === "location"
                    ? "text-sky-300"
                    : "text-emerald-300";
                const KindIcon =
                  asset.kind === "character"
                    ? Users
                    : asset.kind === "location"
                    ? MapPin
                    : Box;
                return (
                  <button
                    key={asset.id}
                    type="button"
                    onClick={() => insertHandleAtCursor(handle)}
                    title={t("director.step1.insertTagTip", { handle })}
                    className={`inline-flex items-center gap-1.5 pl-1 pr-1.5 py-0.5 rounded-full border text-[11px] transition-all cursor-pointer max-w-[230px] ${chipCls}`}
                  >
                    {thumb ? (
                      <img
                        src={convertFileSrc(thumb)}
                        alt={asset.name}
                        className="w-5 h-5 rounded-full object-cover shrink-0 border border-white/15"
                      />
                    ) : (
                      <span className="w-5 h-5 rounded-full bg-brand-card border border-brand-border flex items-center justify-center shrink-0">
                        <KindIcon className="w-3 h-3 text-brand-muted" />
                      </span>
                    )}
                    <span className="truncate font-semibold">{asset.name}</span>
                    <span className={`font-mono text-[10px] shrink-0 ${handleCls}`}>{handle}</span>
                    <span
                      role="button"
                      tabIndex={-1}
                      aria-label={t("director.step1.removeRefTip")}
                      title={t("director.step1.removeRefTip")}
                      onClick={(ev) => {
                        ev.stopPropagation();
                        removeBibleRef(asset.id);
                      }}
                      className="p-0.5 rounded-full hover:bg-black/30 text-brand-muted hover:text-white transition-colors shrink-0"
                    >
                      <X className="w-2.5 h-2.5" />
                    </span>
                  </button>
                );
              })}
            </div>
          )}
        </div>

        {/* Quick example chips */}
        <div className="flex flex-wrap items-center gap-1.5">
          <span className="text-[10px] font-bold text-brand-muted mr-1">{t("director.step1.examplesLabel")}</span>
          {examples.map((ex) => (
            <button
              key={t(ex.label as any)}
              type="button"
              onClick={() => {
                onUpdateProject({ visual_style: ex.style, story_idea: t(ex.idea as any) });
              }}
              className="px-2.5 py-1 rounded-full text-[11px] bg-brand-black/50 hover:bg-brand-input border border-brand-border text-brand-muted hover:text-brand-text transition-colors cursor-pointer"
            >
              {t(ex.label as any)}
            </button>
          ))}
        </div>

        <textarea
          ref={ideaTextareaRef}
          value={project.story_idea || ""}
          onChange={(e) => onUpdateProject({ story_idea: e.target.value })}
          rows={4}
          placeholder={
            (project.bible_assets?.length || 0) > 0
              ? t("director.step1.ideaPlaceholderWithRefs", {
                  sample: (project.bible_assets || [])
                    .slice(0, 2)
                    .map((a) => a.handle || `@${a.id}`)
                    .join(" → "),
                })
              : isMusicClip
              ? t("director.step1.ideaPlaceholderMusic")
              : t("director.step1.ideaPlaceholderFilm")
          }
          className="w-full px-3 py-2.5 rounded-lg bg-brand-input border border-brand-border text-xs text-brand-text leading-relaxed focus:outline-none focus:border-brand-accent resize-y"
        />

        <div className="space-y-2">
          <div className="flex flex-wrap items-center gap-1.5">
            {STYLE_CHIPS.map((chip) => (
              <button
                key={chip.id}
                type="button"
                onClick={() => onUpdateProject({ visual_style: chip.id })}
                className={`px-2.5 py-1 rounded-full text-[11px] font-bold border transition-all cursor-pointer ${
                  selectedStyle === chip.id
                    ? "bg-brand-accent/20 text-brand-accent border-brand-accent/60"
                    : "bg-brand-input border-brand-border text-brand-muted hover:text-brand-text"
                }`}
              >
                {t(chip.label as any)}
              </button>
            ))}
          </div>
          <div className="flex flex-wrap items-center gap-1.5">
            <span className="text-[10px] font-bold text-brand-muted mr-1">{t("director.step1.toneLabel")}</span>
            {DIRECTOR_TONES.map((tone) => (
              <button
                key={tone.id}
                type="button"
                onClick={() => onUpdateProject({ director_tone: tone.id })}
                className={`px-2 py-0.5 rounded-full text-[10px] font-bold border transition-all cursor-pointer ${
                  selectedTone === tone.id
                    ? "bg-brand-accent/15 text-brand-accent border-brand-accent/50"
                    : "bg-brand-black/40 border-brand-border text-brand-muted hover:text-brand-text"
                }`}
              >
                {t(tone.label as any)}
              </button>
            ))}
          </div>

          {/* Collapsible Art Direction (Lookbook) */}
          <div className="pt-2 border-t border-brand-border/60 space-y-1.5">
            <button
              type="button"
              onClick={() => setIsLookbookOpen((v) => !v)}
              className="w-full flex flex-wrap items-center justify-between gap-2 text-left cursor-pointer group"
            >
              <div className="flex flex-wrap items-center gap-1.5 min-w-0">
                <span className="text-[10px] font-extrabold text-brand-text/90 group-hover:text-brand-accent transition-colors">
                  {t("director.step1.lookbookHeading")}
                </span>
                {!isLookbookOpen &&
                  (activeLookbookBadges.length > 0 ? (
                    activeLookbookBadges.map((label) => (
                      <span
                        key={label}
                        className="px-1.5 py-0.5 rounded-full text-[9px] font-bold bg-brand-accent/15 text-brand-accent border border-brand-accent/40"
                      >
                        {t(label as any)}
                      </span>
                    ))
                  ) : (
                    <span className="text-[10px] text-brand-muted">{t("director.step1.auto")}</span>
                  ))}
              </div>
              {isLookbookOpen ? (
                <ChevronUp className="w-3.5 h-3.5 text-brand-muted shrink-0" />
              ) : (
                <ChevronDown className="w-3.5 h-3.5 text-brand-muted shrink-0" />
              )}
            </button>

            {isLookbookOpen && (
              <div className="space-y-1.5 pt-1">
                <div className="flex flex-wrap items-center gap-1">
                  <span className="text-[10px] font-bold text-brand-muted w-14 shrink-0">{t("director.step1.lightLabel")}</span>
                  {LOOKBOOK_LIGHTING.map((opt) => (
                    <button
                      key={opt.id || "auto"}
                      type="button"
                      onClick={() => onUpdateProject({ lookbook_lighting: opt.id })}
                      className={`px-2 py-0.5 rounded-full text-[10px] font-bold border transition-all cursor-pointer ${
                        selectedLighting === opt.id
                          ? "bg-brand-accent/15 text-brand-accent border-brand-accent/50"
                          : "bg-brand-black/40 border-brand-border text-brand-muted hover:text-brand-text"
                      }`}
                    >
                      {t(opt.label as any)}
                    </button>
                  ))}
                </div>
                <div className="flex flex-wrap items-center gap-1">
                  <span className="text-[10px] font-bold text-brand-muted w-14 shrink-0">{t("director.step1.paletteLabel")}</span>
                  {LOOKBOOK_PALETTE.map((opt) => (
                    <button
                      key={opt.id || "auto"}
                      type="button"
                      onClick={() => onUpdateProject({ lookbook_palette: opt.id })}
                      className={`px-2 py-0.5 rounded-full text-[10px] font-bold border transition-all cursor-pointer ${
                        selectedPalette === opt.id
                          ? "bg-brand-accent/15 text-brand-accent border-brand-accent/50"
                          : "bg-brand-black/40 border-brand-border text-brand-muted hover:text-brand-text"
                      }`}
                    >
                      {t(opt.label as any)}
                    </button>
                  ))}
                </div>
                <div className="flex flex-wrap items-center gap-1">
                  <span className="text-[10px] font-bold text-brand-muted w-14 shrink-0">{t("director.step1.cameraLabel")}</span>
                  {LOOKBOOK_CAMERA.map((opt) => (
                    <button
                      key={opt.id || "auto"}
                      type="button"
                      onClick={() => onUpdateProject({ lookbook_camera: opt.id })}
                      className={`px-2 py-0.5 rounded-full text-[10px] font-bold border transition-all cursor-pointer ${
                        selectedCamera === opt.id
                          ? "bg-brand-accent/15 text-brand-accent border-brand-accent/50"
                          : "bg-brand-black/40 border-brand-border text-brand-muted hover:text-brand-text"
                      }`}
                    >
                      {t(opt.label as any)}
                    </button>
                  ))}
                </div>
              </div>
            )}
          </div>
        </div>

        <div className="pt-3 border-t border-brand-border/60 flex justify-end">
          <button
            type="button"
            disabled={disabled || isGeneratingScript}
            onClick={() =>
              onGenerateScriptAndBible(project.story_idea || "", selectedStyle, selectedTone)
            }
            className={`inline-flex items-center gap-2 px-4 py-2 rounded-lg text-xs font-extrabold transition-all cursor-pointer disabled:opacity-50 ${
              !hasScript
                ? "bg-brand-accent hover:bg-brand-accent-hover text-on-accent shadow-sm"
                : "bg-brand-input hover:bg-brand-border border border-brand-border text-brand-text"
            }`}
          >
            {isGeneratingScript ? (
              <>
                <RefreshCw className="w-4 h-4 animate-spin" />
                <span>{t("director.step1.generatingScript")}</span>
              </>
            ) : (
              <>
                <Sparkles className="w-4 h-4" />
                <span>
                  {hasScript ? t("director.step1.regenerateScript") : t("director.step1.generateScript")}
                </span>
              </>
            )}
          </button>
        </div>
      </div>

      {/* Progressive disclosure: Script block */}
      {isScriptVisible ? (
        <div className="bg-brand-card border border-brand-border rounded-xl p-4 space-y-2.5">
          <div className="flex flex-wrap items-center justify-between gap-2">
            <h3 className="text-sm font-extrabold text-brand-text flex items-center gap-2">
              <FileText className="w-4 h-4 text-brand-accent" />
              {t("director.step1.scriptHeading")}
            </h3>
            <div className="flex items-center gap-2">
              {hasScript && (
                <button
                  type="button"
                  disabled={disabled || isAuditingScript}
                  onClick={onAuditScript}
                  className="inline-flex items-center gap-1.5 px-3 py-1.5 rounded-lg bg-brand-input hover:bg-brand-border border border-brand-accent/40 text-[11px] font-bold text-brand-accent transition-all cursor-pointer disabled:opacity-50"
                >
                  {isAuditingScript ? (
                    <RefreshCw className="w-3.5 h-3.5 animate-spin" />
                  ) : (
                    <Sparkles className="w-3.5 h-3.5" />
                  )}
                  <span>{isAuditingScript ? t("director.step1.auditingScript") : t("director.step1.auditScriptBtn")}</span>
                </button>
              )}
              <span className="text-[11px] text-brand-muted hidden sm:inline">
                {t("director.step1.editableHint")}
              </span>
            </div>
          </div>

          {auditSummaryRu && (
            <div className="px-3 py-2 rounded-lg bg-emerald-500/10 border border-emerald-500/30 text-[11px] text-emerald-500 flex items-center justify-between gap-2">
              <span>{auditSummaryRu}</span>
              {onDismissAuditSummary && (
                <button
                  type="button"
                  onClick={onDismissAuditSummary}
                  className="text-emerald-500/80 hover:text-emerald-400 font-bold cursor-pointer"
                >
                  ×
                </button>
              )}
            </div>
          )}

          <textarea
            value={project.script_ru || ""}
            onChange={(e) => onUpdateProject({ script_ru: e.target.value })}
            rows={7}
            placeholder={t("director.step1.scriptPlaceholder")}
            className="w-full px-3 py-2.5 rounded-lg bg-brand-input border border-brand-border text-xs text-brand-text font-mono leading-relaxed focus:outline-none focus:border-brand-accent resize-y"
          />

          <div className="flex justify-end pt-1">
            <button
              type="button"
              onClick={onNextStep}
              className={`inline-flex items-center gap-2 px-5 py-2.5 rounded-lg text-xs font-extrabold transition-all cursor-pointer ${
                hasScript
                  ? "bg-brand-accent hover:bg-brand-accent-hover text-on-accent shadow-sm"
                  : "bg-brand-input hover:bg-brand-border border border-brand-border text-brand-text"
              }`}
            >
              <span>{t("director.step1.nextStep2")}</span>
              <ArrowRight className="w-4 h-4" />
            </button>
          </div>
        </div>
      ) : (
        <div className="bg-brand-card/60 border border-brand-border/70 rounded-xl px-4 py-3 flex flex-wrap items-center justify-between gap-3">
          <div className="flex items-center gap-2 text-xs text-brand-muted">
            <FileText className="w-4 h-4 shrink-0" />
            <span>{t("director.step1.scriptEmptyHint")}</span>
          </div>

          <div className="flex items-center gap-2">
            <button
              type="button"
              onClick={() => setShowManualScript(true)}
              className="inline-flex items-center gap-1.5 px-3 py-1.5 rounded-lg bg-brand-input hover:bg-brand-border border border-brand-border text-xs font-bold text-brand-text transition-all cursor-pointer"
            >
              <PenLine className="w-3.5 h-3.5 text-brand-muted" />
              {t("director.step1.writeManually")}
            </button>
            <button
              type="button"
              onClick={onNextStep}
              className="inline-flex items-center gap-1.5 px-3 py-1.5 rounded-lg bg-brand-input hover:bg-brand-border border border-brand-border text-xs font-bold text-brand-text transition-all cursor-pointer"
            >
              <span>{t("director.step1.toStep2")}</span>
              <ArrowRight className="w-3.5 h-3.5 text-brand-muted" />
            </button>
          </div>
        </div>
      )}
    </div>
  );
};
