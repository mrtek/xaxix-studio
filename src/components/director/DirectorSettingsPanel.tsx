import React from "react";
import {
  SlidersHorizontal,
  PanelLeftClose,
  Layers,
  Trash2,
  Dices,
  Sparkles,
  Zap,
  Cpu,
  Lock,
  Unlock,
  Image as ImageIcon,
} from "lucide-react";
import { DirectorAspectRatio, DirectorProject } from "../../types/director";
import { useI18n } from "../../i18n";

export interface DirectorSettingsPanelProps {
  project: DirectorProject;
  onUpdateProject: (patch: Partial<DirectorProject>) => void;
  onOpenGlobalLoraPicker: () => void;
  collapsed: boolean;
  onToggleCollapse: () => void;
  isCodecOpsdInstalled?: boolean;
  isVideoVaeInt8Installed?: boolean;
  isSingularityV2Installed?: boolean;
  is10ErosInstalled?: boolean;
  isV3VideoTier?: boolean;
  isSeedvr2Installed?: boolean;
  supportsRtxVsr?: boolean;
  isRtxVsrInstalled?: boolean;
  isQwen21Installed?: boolean;
  disabled?: boolean;
}

const ASPECT_OPTIONS: Array<{ id: DirectorAspectRatio; label: string; hint: string }> = [
  { id: "16:9", label: "16:9", hint: "director.settings.arHoriz" },
  { id: "9:16", label: "9:16", hint: "director.settings.arVert" },
  { id: "1:1", label: "1:1", hint: "director.settings.arSquare" },
];

const RESOLUTION_OPTIONS: Array<{ id: string; label: string }> = [
  { id: "fast", label: "director.settings.resFast" },
  { id: "standard", label: "director.settings.resStandard" },
  { id: "hd", label: "HD ~720p" },
  { id: "native_720p", label: "director.settings.resNative720" },
  { id: "fullhd", label: "Full HD ~1080p" },
];

const STEP_PRESETS = [4, 6, 8, 12, 16];

export const DirectorSettingsPanel: React.FC<DirectorSettingsPanelProps> = ({
  project,
  onUpdateProject,
  onOpenGlobalLoraPicker,
  collapsed,
  onToggleCollapse,
  isCodecOpsdInstalled = false,
  isVideoVaeInt8Installed = false,
  isSingularityV2Installed = false,
  is10ErosInstalled = false,
  isV3VideoTier = false,
  isSeedvr2Installed = false,
  supportsRtxVsr = false,
  isRtxVsrInstalled = false,
  isQwen21Installed = false,
  disabled = false,
}) => {
  const { t } = useI18n();
  if (collapsed) {
    return (
      <button
        type="button"
        onClick={onToggleCollapse}
        title={t("director.settings.expandTip")}
        className="w-9 shrink-0 bg-brand-card border-r border-brand-border flex flex-col items-center py-3 gap-3 hover:bg-brand-input/70 transition-colors cursor-pointer"
      >
        <SlidersHorizontal className="w-4 h-4 text-brand-accent shrink-0" />
        <span className="text-[11px] font-extrabold text-brand-muted tracking-wide [writing-mode:vertical-rl] rotate-180 select-none">
          {t("director.settings.collapsedLabel")}
        </span>
      </button>
    );
  }

  const isDraft = Boolean(project.draft_mode);
  const activeResolution = project.resolution_tier || (isDraft ? "standard" : "hd");
  const activeModel =
    project.video_base_model === "10eros_turbo" || project.video_base_model === "10eros"
      ? "10eros_turbo"
      : "singularity_v2";
  const defaultSteps = isDraft ? 6 : 8;
  const activeSteps = project.steps ?? defaultSteps;
  const activeUpscaleMode = project.upscale_mode || "latent_2x";
  const activeCodecMode = project.codec_opsd_mode || "off";
  const activeLoras = project.global_loras || [];
  const activeBibleEngine =
    project.bible_image_engine === "flux2_klein_9b" || !isQwen21Installed
      ? "flux2_klein_9b"
      : "qwen_21";

  const activeResolutionLabel =
    (RESOLUTION_OPTIONS.find((r) => r.id === activeResolution)
      ? t(RESOLUTION_OPTIONS.find((r) => r.id === activeResolution)!.label as any).replace(/^[^\d~]+/, "")
      : "") ||
    (isDraft ? "~480p" : "~720p");

  const handleUpdateLoraWeight = (index: number, weight: number) => {
    const next = activeLoras.map((slot, idx) =>
      idx === index ? { ...slot, weight } : slot
    );
    onUpdateProject({ global_loras: next });
  };

  const handleRemoveLora = (index: number) => {
    const next = activeLoras.filter((_, idx) => idx !== index);
    onUpdateProject({ global_loras: next });
  };

  const handleRandomizeSeed = () => {
    const seed = Math.floor(Math.random() * 2_000_000_000) + 1;
    onUpdateProject({ base_seed: seed, seed_locked: true });
  };

  const modelOptions: Array<{
    id: string;
    label: string;
    desc: string;
    available: boolean;
  }> = [
    {
      id: "singularity_v2",
      label: isV3VideoTier ? "Singularity V3" : "Singularity V2",
      desc: isV3VideoTier
        ? t("prompt.section.singularityV3SubInstalled")
        : t("director.settings.engineSingularityDesc"),
      available: isSingularityV2Installed || !is10ErosInstalled,
    },
    {
      id: "10eros_turbo",
      label: isV3VideoTier ? "PRISM 18+" : "10Eros Turbo (18+)",
      desc: isV3VideoTier
        ? t("prompt.section.prismSubInstalled")
        : t("director.settings.engineErosDesc"),
      available: is10ErosInstalled,
    },
  ];

  const upscaleOptions: Array<{ id: string; label: string; available: boolean }> = [
    { id: "latent_2x", label: t("director.settings.upscaleLatent2x"), available: true },
    { id: "seedvr2", label: "SeedVR2", available: isSeedvr2Installed },
    ...(supportsRtxVsr && isRtxVsrInstalled
      ? [{ id: "rtx_vsr", label: "RTX VSR", available: true }]
      : []),
  ];

  return (
    <aside className="w-[308px] shrink-0 bg-brand-card border-r border-brand-border flex flex-col overflow-hidden">
      {/* Header */}
      <div className="px-3.5 py-2.5 border-b border-brand-border flex items-center justify-between shrink-0 bg-brand-black/30">
        <div className="flex items-center gap-2 min-w-0">
          <SlidersHorizontal className="w-4 h-4 text-brand-accent shrink-0" />
          <h3 className="text-xs font-extrabold text-brand-text truncate">
            {t("director.settings.panelTitle")}
          </h3>
        </div>
        <button
          type="button"
          onClick={onToggleCollapse}
          title={t("director.settings.collapseTip")}
          aria-label={t("director.settings.collapseTip")}
          className="p-1 rounded-md bg-brand-input hover:bg-brand-border border border-brand-border text-brand-muted hover:text-brand-text cursor-pointer transition-colors"
        >
          <PanelLeftClose className="w-3.5 h-3.5" />
        </button>
      </div>

      {/* Scrollable body */}
      <div className="flex-1 overflow-y-auto p-3.5 space-y-4">
        {/* 1. Aspect Ratio & Quality Mode */}
        <section className="space-y-2">
          <label className="text-[11px] font-extrabold text-brand-text block">
            {t("director.settings.aspectHeading")}
          </label>
          <div className="grid grid-cols-3 gap-1.5">
            {ASPECT_OPTIONS.map((opt) => {
              const active = project.aspect_ratio === opt.id;
              return (
                <button
                  key={opt.id}
                  type="button"
                  disabled={disabled}
                  onClick={() => onUpdateProject({ aspect_ratio: opt.id })}
                  className={`px-2 py-1.5 rounded-lg border text-center transition-all cursor-pointer disabled:opacity-50 ${
                    active
                      ? "bg-brand-accent/15 border-brand-accent text-brand-text"
                      : "bg-brand-input border-brand-border text-brand-muted hover:text-brand-text"
                  }`}
                >
                  <div className="text-[11px] font-mono font-extrabold">{opt.label}</div>
                  <div className="text-[9px] opacity-80">{t(opt.hint as any)}</div>
                </button>
              );
            })}
          </div>

          <div className="grid grid-cols-2 gap-1.5 bg-brand-black border border-brand-border rounded-lg p-0.5">
            <button
              type="button"
              disabled={disabled}
              onClick={() =>
                onUpdateProject({ draft_mode: true, steps: null, resolution_tier: "standard" })
              }
              className={`inline-flex items-center justify-center gap-1 py-1 rounded-md text-[11px] font-bold transition-all cursor-pointer ${
                isDraft
                  ? "bg-brand-input text-brand-accent border border-brand-accent/40"
                  : "text-brand-muted hover:text-brand-text border border-transparent"
              }`}
            >
              <Zap className="w-3 h-3" />
              {t("director.settings.modeDraft")}
            </button>
            <button
              type="button"
              disabled={disabled}
              onClick={() => {
                if (activeResolution === "fast") {
                  onUpdateProject({
                    draft_mode: false,
                    steps: null,
                    resolution_tier: "standard",
                    use_latent_upscale: true,
                    upscale_mode: project.upscale_mode || "latent_2x",
                  });
                } else {
                  onUpdateProject({ draft_mode: false, steps: null, resolution_tier: "hd" });
                }
              }}
              className={`inline-flex items-center justify-center gap-1 py-1 rounded-md text-[11px] font-bold transition-all cursor-pointer ${
                !isDraft
                  ? "bg-brand-input text-brand-accent border border-brand-accent/40"
                  : "text-brand-muted hover:text-brand-text border border-transparent"
              }`}
            >
              <Sparkles className="w-3 h-3" />
              {t("director.settings.modeFinal")}
            </button>
          </div>
          <div className="text-[10px] font-mono text-brand-muted">
            {t("director.settings.actualSummaryPrefix")} <span className="text-brand-text">{activeResolutionLabel}</span> ·{" "}
            <span className="text-brand-text">{t("director.settings.stepsUnit", { n: activeSteps })}</span>
          </div>
          {!isDraft && activeResolution === "fast" && !project.use_latent_upscale && (
            <div className="p-2 rounded-lg bg-amber-500/10 border border-amber-500/40 space-y-1.5">
              <div className="text-[10px] font-semibold text-amber-300 leading-snug">
                {t("director.settings.finalFastWarn")}
              </div>
              <button
                type="button"
                disabled={disabled}
                onClick={() =>
                  onUpdateProject({
                    resolution_tier: "standard",
                    use_latent_upscale: true,
                    upscale_mode: project.upscale_mode || "latent_2x",
                  })
                }
                className="px-2 py-1 rounded-md bg-amber-500/20 hover:bg-amber-500/30 border border-amber-500/50 text-amber-200 text-[10px] font-bold cursor-pointer disabled:opacity-50"
              >
                {t("director.settings.finalFastFixBtn")}
              </button>
            </div>
          )}
        </section>

        {/* 2. Base Video Model */}
        <section className="space-y-1.5 pt-2 border-t border-brand-border/60">
          <label className="text-[11px] font-extrabold text-brand-text block">
            {t("director.settings.videoModelHeading")}
          </label>
          <div className="space-y-1.5">
            {modelOptions.map((opt) => {
              const active = activeModel === opt.id;
              return (
                <button
                  key={opt.id}
                  type="button"
                  disabled={disabled || !opt.available}
                  onClick={() => onUpdateProject({ video_base_model: opt.id })}
                  className={`w-full text-left px-2.5 py-2 rounded-lg border transition-all ${
                    active
                      ? "bg-brand-accent/15 border-brand-accent text-brand-text cursor-pointer"
                      : opt.available
                      ? "bg-brand-input border-brand-border text-brand-muted hover:text-brand-text cursor-pointer"
                      : "bg-brand-black/40 border-brand-border/60 text-brand-muted/60 cursor-not-allowed"
                  }`}
                >
                  <div className="flex items-center justify-between gap-2">
                    <span className="text-[11px] font-bold">{opt.label}</span>
                    {!opt.available && (
                      <span className="text-[9px] px-1 py-0.5 rounded bg-brand-black border border-brand-border text-brand-muted">
                        {t("director.settings.missingShort")}
                      </span>
                    )}
                  </div>
                  <div className="text-[9px] opacity-80 mt-0.5">{opt.desc}</div>
                </button>
              );
            })}
          </div>
        </section>

        {/* 3. Resolution */}
        <section className="space-y-1.5 pt-2 border-t border-brand-border/60">
          <label className="text-[11px] font-extrabold text-brand-text block">
            {t("director.settings.videoResHeading")}
          </label>
          <div className="grid grid-cols-2 gap-1.5">
            {RESOLUTION_OPTIONS.map((opt) => {
              const active = activeResolution === opt.id;
              return (
                <button
                  key={opt.id}
                  type="button"
                  disabled={disabled}
                  onClick={() =>
                    onUpdateProject(
                      opt.id === "native_720p"
                        ? { resolution_tier: opt.id, use_latent_upscale: false }
                        : { resolution_tier: opt.id }
                    )
                  }
                  className={`px-2 py-1.5 rounded-lg border text-left text-[10px] font-bold transition-all cursor-pointer disabled:opacity-50 ${
                    active
                      ? "bg-brand-accent/15 border-brand-accent text-brand-text"
                      : "bg-brand-input border-brand-border text-brand-muted hover:text-brand-text"
                  }`}
                >
                  {t(opt.label as any)}
                </button>
              );
            })}
          </div>
        </section>

        {/* 4. Steps */}
        <section className="space-y-1.5 pt-2 border-t border-brand-border/60">
          <div className="flex items-center justify-between">
            <label className="text-[11px] font-extrabold text-brand-text">
              {t("director.settings.stepsHeading")}
            </label>
            <div className="flex items-center gap-1.5">
              <span className="text-[11px] font-mono font-bold text-brand-accent">
                {project.steps ? t("director.settings.stepsUnit", { n: project.steps }) : t("director.settings.stepsAuto", { n: defaultSteps })}
              </span>
              {project.steps != null && (
                <button
                  type="button"
                  disabled={disabled}
                  onClick={() => onUpdateProject({ steps: null })}
                  className="text-[9px] font-bold text-brand-muted hover:text-brand-text underline cursor-pointer"
                >
                  {t("director.settings.autoLabel")}
                </button>
              )}
            </div>
          </div>
          <input
            type="range"
            min={4}
            max={16}
            step={1}
            disabled={disabled}
            value={activeSteps}
            onChange={(e) => onUpdateProject({ steps: parseInt(e.target.value, 10) })}
            className="w-full accent-brand-accent cursor-pointer"
          />
          <div className="flex items-center gap-1">
            {STEP_PRESETS.map((st) => (
              <button
                key={st}
                type="button"
                disabled={disabled}
                onClick={() => onUpdateProject({ steps: st })}
                className={`flex-1 py-0.5 rounded border text-[10px] font-mono font-bold cursor-pointer transition-colors ${
                  project.steps === st
                    ? "bg-brand-accent text-on-accent border-brand-accent"
                    : "bg-brand-input border-brand-border text-brand-muted hover:text-brand-text"
                }`}
              >
                {st}
              </button>
            ))}
          </div>
          <p className="text-[9px] text-brand-muted leading-snug">
            {t("director.settings.stepsMinRefHint")}
          </p>
        </section>

        {/* 5. Enhancement & Acceleration */}
        <section className="space-y-2 pt-2 border-t border-brand-border/60">
          <div className="bg-brand-black/40 border border-brand-border rounded-lg p-2.5 space-y-2">
            <label className="flex items-center justify-between gap-2 cursor-pointer">
              <div>
                <div className="text-[11px] font-bold text-brand-text">{t("director.settings.upscaleTitle")}</div>
                <div className="text-[9px] text-brand-muted">
                  {t("director.settings.upscaleSub")}
                </div>
              </div>
              <input
                type="checkbox"
                disabled={disabled}
                checked={Boolean(project.use_latent_upscale)}
                onChange={(e) =>
                  onUpdateProject({
                    use_latent_upscale: e.target.checked,
                    upscale_mode: e.target.checked
                      ? project.upscale_mode || "latent_2x"
                      : project.upscale_mode,
                  })
                }
                className="w-3.5 h-3.5 accent-brand-accent cursor-pointer"
              />
            </label>

            {project.use_latent_upscale && (
              <div className="flex flex-wrap gap-1 pt-0.5">
                {upscaleOptions.map((u) => {
                  const active = activeUpscaleMode === u.id;
                  return (
                    <button
                      key={u.id}
                      type="button"
                      disabled={disabled || !u.available}
                      onClick={() => onUpdateProject({ upscale_mode: u.id })}
                      className={`px-2 py-0.5 rounded border text-[10px] font-bold transition-all ${
                        active
                          ? "bg-brand-accent/15 border-brand-accent text-brand-text cursor-pointer"
                          : u.available
                          ? "bg-brand-input border-brand-border text-brand-muted hover:text-brand-text cursor-pointer"
                          : "bg-brand-black/50 border-brand-border/50 text-brand-muted/50 cursor-not-allowed"
                      }`}
                    >
                      {u.label}
                      {!u.available ? t("director.settings.missingParen") : ""}
                    </button>
                  );
                })}
              </div>
            )}
          </div>

          <div className="bg-brand-black/40 border border-brand-border rounded-lg p-2.5 space-y-1.5">
            <label className="flex items-center justify-between gap-2 cursor-pointer">
              <span className="text-[11px] font-bold text-brand-text flex items-center gap-1">
                <ImageIcon className="w-3 h-3 text-brand-accent shrink-0" />
                {t("director.settings.keyframeFirstTitle")}
              </span>
              <input
                type="checkbox"
                disabled={disabled}
                checked={Boolean(project.keyframe_first_mode)}
                onChange={(e) =>
                  onUpdateProject({ keyframe_first_mode: e.target.checked })
                }
                className="w-3.5 h-3.5 accent-brand-accent cursor-pointer"
              />
            </label>
            <div className="text-[9px] text-brand-muted leading-snug">
              {t("director.settings.keyframeFirstDesc")}
            </div>
          </div>

          <div className="bg-brand-black/40 border border-brand-border rounded-lg p-2.5 space-y-1.5">
            <div className="flex items-center justify-between gap-1">
              <div className="text-[11px] font-bold text-brand-text flex items-center gap-1">
                <Zap className="w-3 h-3 text-brand-accent shrink-0" />
                CodecOPSD
              </div>
              {!isCodecOpsdInstalled && (
                <span className="text-[9px] text-brand-muted">{t("director.settings.notInstalled")}</span>
              )}
            </div>
            <div className="text-[9px] text-brand-muted leading-snug">
              {t("director.settings.codecDesc")}
            </div>
            <div className="grid grid-cols-3 gap-1">
              {(
                [
                  { id: "off", label: t("director.settings.codecOff") },
                  { id: "standard", label: t("director.settings.codecStd") },
                  { id: "extra", label: t("director.settings.codecExtra") },
                ] as const
              ).map((m) => {
                const isDisabled =
                  disabled || (m.id !== "off" && !isCodecOpsdInstalled);
                const active = activeCodecMode === m.id;
                return (
                  <button
                    key={m.id}
                    type="button"
                    disabled={isDisabled}
                    onClick={() => onUpdateProject({ codec_opsd_mode: m.id })}
                    className={`py-1 rounded border text-[10px] font-bold transition-all ${
                      active
                        ? "bg-brand-accent/15 border-brand-accent text-brand-text cursor-pointer"
                        : isDisabled
                        ? "bg-brand-black/50 border-brand-border/50 text-brand-muted/50 cursor-not-allowed"
                        : "bg-brand-input border-brand-border text-brand-muted hover:text-brand-text cursor-pointer"
                    }`}
                  >
                    {m.label}
                  </button>
                );
              })}
            </div>
          </div>

          {isVideoVaeInt8Installed && (
            <label className="bg-brand-black/40 border border-brand-border rounded-lg p-2.5 flex items-center justify-between gap-2 cursor-pointer">
              <div className="flex items-start gap-1.5">
                <Cpu className="w-3.5 h-3.5 text-brand-accent mt-0.5 shrink-0" />
                <div>
                  <div className="text-[11px] font-bold text-brand-text">
                    {t("director.settings.int8Title")}
                  </div>
                  <div className="text-[9px] text-brand-muted">
                    {t("director.settings.int8Sub")}
                  </div>
                </div>
              </div>
              <input
                type="checkbox"
                disabled={disabled}
                checked={Boolean(project.use_int8_vae)}
                onChange={(e) => onUpdateProject({ use_int8_vae: e.target.checked })}
                className="w-3.5 h-3.5 accent-brand-accent cursor-pointer"
              />
            </label>
          )}
        </section>

        {/* 6. Seed */}
        <section className="space-y-1.5 pt-2 border-t border-brand-border/60">
          <div className="flex items-center justify-between">
            <label className="text-[11px] font-extrabold text-brand-text flex items-center gap-1">
              {project.seed_locked ? (
                <Lock className="w-3 h-3 text-brand-accent" />
              ) : (
                <Unlock className="w-3 h-3 text-brand-muted" />
              )}
              {t("director.settings.seedHeading")}
            </label>
            <label className="inline-flex items-center gap-1 text-[10px] font-bold text-brand-muted cursor-pointer">
              <input
                type="checkbox"
                disabled={disabled}
                checked={Boolean(project.seed_locked)}
                onChange={(e) =>
                  onUpdateProject({
                    seed_locked: e.target.checked,
                    base_seed:
                      e.target.checked && !project.base_seed
                        ? Math.floor(Math.random() * 2_000_000_000) + 1
                        : project.base_seed,
                  })
                }
                className="accent-brand-accent cursor-pointer"
              />
              {t("director.settings.seedFixed")}
            </label>
          </div>
          <div className="flex items-center gap-1.5">
            <input
              type="number"
              disabled={disabled || !project.seed_locked}
              value={project.base_seed ?? ""}
              placeholder={t("director.settings.seedRandomPlaceholder")}
              onChange={(e) => {
                const v = e.target.value.trim();
                onUpdateProject({ base_seed: v ? Math.max(0, parseInt(v, 10) || 0) : null });
              }}
              className="flex-1 min-w-0 px-2.5 py-1 rounded-lg bg-brand-input border border-brand-border text-[11px] font-mono text-brand-text disabled:opacity-50 focus:outline-none focus:border-brand-accent"
            />
            <button
              type="button"
              disabled={disabled}
              onClick={handleRandomizeSeed}
              title={t("director.settings.seedNewTip")}
              className="p-1.5 rounded-lg bg-brand-input hover:bg-brand-border border border-brand-border text-brand-text cursor-pointer"
            >
              <Dices className="w-3.5 h-3.5 text-brand-accent" />
            </button>
          </div>
        </section>

        {/* 7. Global Project LoRAs */}
        <section className="space-y-2 pt-2 border-t border-brand-border/60">
          <div className="flex items-center justify-between gap-2">
            <h4 className="text-[11px] font-extrabold text-brand-text flex items-center gap-1">
              <Layers className="w-3.5 h-3.5 text-brand-accent" />
              {t("director.settings.globalLorasHeading")}
            </h4>
            <button
              type="button"
              disabled={disabled}
              onClick={onOpenGlobalLoraPicker}
              className="px-2 py-0.5 rounded bg-brand-accent hover:bg-brand-accent-hover text-on-accent text-[10px] font-extrabold cursor-pointer transition-colors"
            >
              {t("director.settings.pickBtn")}
            </button>
          </div>

          {activeLoras.length === 0 ? (
            <div className="px-2.5 py-2 rounded-lg bg-brand-black/40 border border-brand-border text-[10px] text-brand-muted">
              {t("director.settings.globalLorasHint")}
            </div>
          ) : (
            <div className="space-y-1.5">
              {activeLoras.map((slot, idx) => (
                <div
                  key={`${slot.name}-${idx}`}
                  className="bg-brand-black/40 border border-brand-border rounded-lg p-2 space-y-1"
                >
                  <div className="flex items-center justify-between gap-1.5">
                    <span className="text-[10px] font-bold text-brand-text truncate">
                      {slot.name}
                    </span>
                    <div className="flex items-center gap-1 shrink-0">
                      <span className="text-[10px] font-mono font-bold text-brand-accent">
                        {slot.weight.toFixed(2)}
                      </span>
                      <button
                        type="button"
                        disabled={disabled}
                        onClick={() => handleRemoveLora(idx)}
                        className="p-0.5 rounded hover:bg-rose-500/20 text-brand-muted hover:text-rose-400 cursor-pointer"
                        title={t("director.settings.removeLoraTip")}
                      >
                        <Trash2 className="w-3 h-3" />
                      </button>
                    </div>
                  </div>
                  <input
                    type="range"
                    min={0.1}
                    max={1.5}
                    step={0.05}
                    disabled={disabled}
                    value={slot.weight}
                    onChange={(e) =>
                      handleUpdateLoraWeight(idx, parseFloat(e.target.value))
                    }
                    className="w-full accent-brand-accent cursor-pointer"
                  />
                </div>
              ))}
            </div>
          )}
        </section>

        {/* 8. Casting & Locations Image Engine */}
        <section className="space-y-2 pt-2 border-t border-brand-border/60">
          <h4 className="text-[11px] font-extrabold text-brand-text flex items-center gap-1.5">
            <ImageIcon className="w-3.5 h-3.5 text-brand-accent" />
            {t("director.settings.bibleHeading")}
          </h4>
          <div className="grid grid-cols-2 gap-1.5">
            <button
              type="button"
              disabled={disabled || !isQwen21Installed}
              onClick={() => onUpdateProject({ bible_image_engine: "qwen_21" })}
              className={`px-2 py-1.5 rounded-lg border text-left transition-all ${
                activeBibleEngine === "qwen_21"
                  ? "bg-brand-accent/15 border-brand-accent text-brand-text cursor-pointer"
                  : isQwen21Installed
                  ? "bg-brand-input border-brand-border text-brand-muted hover:text-brand-text cursor-pointer"
                  : "bg-brand-black/40 border-brand-border/60 text-brand-muted/60 cursor-not-allowed"
              }`}
            >
              <div className="flex items-center justify-between gap-1">
                <span className="text-[10px] font-bold">Qwen Image 2.1</span>
                {!isQwen21Installed && (
                  <span className="text-[9px] px-1 py-0.5 rounded bg-brand-black border border-brand-border text-brand-muted">
                    {t("director.settings.missingShort")}
                  </span>
                )}
              </div>
              <div className="text-[9px] opacity-80">{t("director.settings.steps8Sub")}</div>
            </button>
            <button
              type="button"
              disabled={disabled}
              onClick={() => onUpdateProject({ bible_image_engine: "flux2_klein_9b" })}
              className={`px-2 py-1.5 rounded-lg border text-left transition-all cursor-pointer disabled:opacity-50 ${
                activeBibleEngine === "flux2_klein_9b"
                  ? "bg-brand-accent/15 border-brand-accent text-brand-text"
                  : "bg-brand-input border-brand-border text-brand-muted hover:text-brand-text"
              }`}
            >
              <div className="text-[10px] font-bold">FLUX Klein 9B</div>
              <div className="text-[9px] opacity-80">{t("director.settings.steps6Sub")}</div>
            </button>
          </div>
          <div className="px-2.5 py-2 rounded-lg bg-brand-black/40 border border-brand-border text-[9px] text-brand-muted leading-relaxed font-mono">
            <div>{t("director.settings.dimChar")}</div>
            <div>{t("director.settings.dimLoc")}</div>
            <div>{t("director.settings.dimProp")}</div>
          </div>
        </section>
      </div>
    </aside>
  );
};
