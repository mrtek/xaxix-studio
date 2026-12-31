import React from "react";
import { AlertCircle, Cpu, Download, Loader2, ShieldCheck } from "lucide-react";
import { useI18n } from "../../i18n";
import {
  ActivePresetKind,
  PixelArtCleanSettings,
  PixelArtGridPreset,
  SmartPresetOptionsState,
} from "../../types/generation";

interface PresetOptionsPanelProps {
  activePreset: ActivePresetKind;
  options: SmartPresetOptionsState;
  onOptionsChange: (patch: Partial<SmartPresetOptionsState>) => void;
  pixelSettings: PixelArtCleanSettings;
  onPixelSettingsChange: (patch: Partial<PixelArtCleanSettings>) => void;
  isHumanParserInstalled: boolean;
  onRequestInstallHumanParser?: () => void;
  isInstallingHumanParser?: boolean;
  disabled?: boolean;
}

const pillBtn = (active: boolean) =>
  `px-2 py-1.5 rounded-lg border text-[11px] font-semibold transition-colors cursor-pointer disabled:opacity-50 ${
    active
      ? "bg-brand-accent/15 border-brand-accent text-brand-accent"
      : "bg-brand-input/50 border-brand-border text-brand-muted hover:text-brand-text hover:border-brand-muted/70"
  }`;

export const PresetOptionsPanel: React.FC<PresetOptionsPanelProps> = ({
  activePreset,
  options,
  onOptionsChange,
  pixelSettings,
  onPixelSettingsChange,
  isHumanParserInstalled,
  onRequestInstallHumanParser,
  isInstallingHumanParser = false,
  disabled = false,
}) => {
  const { t } = useI18n();
  if (activePreset === "art2real" || activePreset === "adonis_restore") {
    return null;
  }

  if (activePreset === "pixel_art_clean") {
    const gridPresets: Array<{ id: PixelArtGridPreset; title: string; sub: string }> = [
      { id: "64", title: t("presets.options.pixel64Title"), sub: t("presets.options.pixel64Sub") },
      { id: "128", title: t("presets.options.pixel128Title"), sub: t("presets.options.pixel128Sub") },
      { id: "256", title: t("presets.options.pixel256Title"), sub: t("presets.options.pixel256Sub") },
    ];
    return (
      <div className="rounded-xl border border-brand-border bg-brand-card p-3 space-y-2.5">
        <div className="flex items-center justify-between gap-2">
          <span className="text-[10px] font-bold uppercase tracking-wider text-brand-muted">
            {t("presets.options.pixelHeading")}
          </span>
          <span className="inline-flex items-center gap-1 text-[10px] font-mono font-semibold text-brand-accent bg-brand-accent/10 border border-brand-accent/35 px-1.5 py-0.5 rounded">
            <Cpu className="w-3 h-3" />
            {t("presets.options.pixelCpuBadge")}
          </span>
        </div>

        <div className="grid grid-cols-3 gap-1.5">
          {gridPresets.map((p) => {
            const act = pixelSettings.preset === p.id;
            return (
              <button
                key={p.id}
                type="button"
                disabled={disabled}
                onClick={() => onPixelSettingsChange({ preset: p.id })}
                className={`px-2 py-2 rounded-lg border text-left transition-colors cursor-pointer disabled:opacity-50 ${
                  act
                    ? "bg-brand-accent/15 border-brand-accent text-brand-text"
                    : "bg-brand-input/50 border-brand-border text-brand-muted hover:text-brand-text"
                }`}
              >
                <div className={`text-[11px] font-bold leading-tight ${act ? "text-brand-accent" : "text-brand-text"}`}>
                  {p.title}
                </div>
                <div className="text-[10px] font-mono text-brand-muted mt-0.5">{p.sub}</div>
              </button>
            );
          })}
        </div>

        <label className="flex items-center justify-between gap-2 px-2.5 py-2 rounded-lg bg-brand-input/40 border border-brand-border cursor-pointer">
          <div className="min-w-0">
            <div className="text-xs font-semibold text-brand-text">{t("presets.options.pixelExportTitle")}</div>
            <div className="text-[10px] text-brand-muted">
              {t("presets.options.pixelExportSub", { px: pixelSettings.preset })}
            </div>
          </div>
          <input
            type="checkbox"
            disabled={disabled}
            checked={pixelSettings.export1to1}
            onChange={(e) => onPixelSettingsChange({ export1to1: e.target.checked })}
            className="w-4 h-4 accent-[rgb(var(--brand-accent))] cursor-pointer shrink-0"
          />
        </label>

        <div className="flex items-start gap-1.5 px-2.5 py-2 rounded-lg bg-brand-input/40 border border-brand-border text-[10px] text-brand-muted leading-snug">
          <AlertCircle className="w-3.5 h-3.5 text-brand-accent shrink-0 mt-0.5" />
          <span>
            {t("presets.options.pixelNote")}
          </span>
        </div>
      </div>
    );
  }

  return (
    <div className="rounded-xl border border-brand-border bg-brand-card p-3 space-y-2.5">
      {activePreset === "muscle_body" && (
        <>
          <div className="space-y-1.5">
            <div className="text-[10px] font-bold uppercase tracking-wider text-brand-muted">
              {t("presets.options.physiqueHeading")}
            </div>
            <div className="grid grid-cols-3 gap-1.5">
              {(
                [
                  { id: "fitness", label: t("presets.options.physFitness") },
                  { id: "bodybuilder", label: t("presets.options.physBodybuilder") },
                  { id: "hardcore", label: t("presets.options.physHardcore") },
                  { id: "super_hardcore", label: t("presets.options.physSuperHardcore") },
                  { id: "lean", label: t("presets.options.physLean") },
                  { id: "curvy", label: t("presets.options.physCurvy") },
                ] as const
              ).map((it) => (
                <button
                  key={it.id}
                  type="button"
                  disabled={disabled}
                  onClick={() => onOptionsChange({ physique: it.id })}
                  className={pillBtn(options.physique === it.id)}
                >
                  {it.label}
                </button>
              ))}
            </div>
          </div>

          <div className="space-y-1.5">
            <div className="text-[10px] font-bold uppercase tracking-wider text-brand-muted">
              {t("presets.options.clothingHeading")}
            </div>
            <div className="grid grid-cols-2 gap-1.5">
              {(
                [
                  { id: "keep_tight", label: t("presets.options.clothKeep") },
                  { id: "gym", label: t("presets.options.clothGym") },
                  { id: "topless", label: t("presets.options.clothTopless") },
                  { id: "nude_18", label: t("presets.options.clothNude") },
                ] as const
              ).map((it) => (
                <button
                  key={it.id}
                  type="button"
                  disabled={disabled}
                  onClick={() => onOptionsChange({ outfitVariant: it.id })}
                  className={pillBtn(options.outfitVariant === it.id)}
                >
                  {it.label}
                </button>
              ))}
            </div>
          </div>

          <div className="space-y-1.5 pt-0.5">
            <label className="flex items-center justify-between gap-2 px-2.5 py-1.5 rounded-lg bg-brand-input/40 border border-brand-border cursor-pointer">
              <span className="text-[11px] font-semibold text-brand-text">{t("presets.options.vascularityLabel")}</span>
              <input
                type="checkbox"
                disabled={disabled}
                checked={options.boostVascularity}
                onChange={(e) => onOptionsChange({ boostVascularity: e.target.checked })}
                className="w-3.5 h-3.5 accent-[rgb(var(--brand-accent))] cursor-pointer"
              />
            </label>

            <label
              className="flex items-center justify-between gap-2 px-2.5 py-1.5 rounded-lg bg-brand-input/40 border border-brand-border cursor-pointer"
              title={t("presets.options.faceProtectTip")}
            >
              <div className="min-w-0">
                <span className="inline-flex items-center gap-1.5 text-[11px] font-semibold text-brand-text">
                  <ShieldCheck className="w-3.5 h-3.5 text-brand-accent shrink-0" />
                  <span>{t("presets.options.faceProtectLabel")}</span>
                </span>
                <div className="text-[9px] text-brand-muted leading-tight mt-0.5">
                  {t("presets.options.faceProtectSub")}
                </div>
              </div>
              <input
                type="checkbox"
                disabled={disabled}
                checked={options.protectFaceHair}
                onChange={(e) => onOptionsChange({ protectFaceHair: e.target.checked })}
                className="w-3.5 h-3.5 accent-[rgb(var(--brand-accent))] cursor-pointer shrink-0"
              />
            </label>

            {options.protectFaceHair && !isHumanParserInstalled && onRequestInstallHumanParser && (
              <div className="flex items-center justify-between gap-2 px-2.5 py-1.5 rounded-lg bg-brand-input/50 border border-brand-accent/35 text-[10px] text-brand-muted">
                <span>{t("presets.options.autoMaskMissing")}</span>
                <button
                  type="button"
                  disabled={disabled || isInstallingHumanParser}
                  onClick={onRequestInstallHumanParser}
                  className="px-2 py-1 rounded bg-brand-accent/15 hover:bg-brand-accent hover:text-[var(--brand-on-accent)] text-brand-accent font-bold inline-flex items-center gap-1 shrink-0 cursor-pointer transition-colors disabled:opacity-50"
                >
                  {isInstallingHumanParser ? (
                    <Loader2 className="w-3 h-3 animate-spin" />
                  ) : (
                    <Download className="w-3 h-3" />
                  )}
                  <span>{t("presets.options.download")}</span>
                </button>
              </div>
            )}
          </div>
        </>
      )}

      {activePreset === "photo2anime" && (
        <div className="space-y-1.5">
          <div className="text-[10px] font-bold uppercase tracking-wider text-brand-muted">
            {t("presets.options.animeStyleHeading")}
          </div>
          <div className="grid grid-cols-2 gap-1.5">
            {(
              [
                { id: "anime_2d", label: t("presets.options.anime2d") },
                { id: "semi_real_25d", label: t("presets.options.anime25d") },
                { id: "manga_lineart", label: t("presets.options.animeManga") },
                { id: "comic_graphic", label: t("presets.options.animeComic") },
              ] as const
            ).map((it) => (
              <button
                key={it.id}
                type="button"
                disabled={disabled}
                onClick={() => onOptionsChange({ animeStyle: it.id })}
                className={pillBtn(options.animeStyle === it.id)}
              >
                {it.label}
              </button>
            ))}
          </div>
        </div>
      )}

      {activePreset === "make_selfie" && (
        <div className="space-y-1.5">
          <div className="text-[10px] font-bold uppercase tracking-wider text-brand-muted">
            {t("presets.options.selfieHeading")}
          </div>
          <div className="grid grid-cols-3 gap-1.5">
            {(
              [
                { id: "above", label: t("presets.options.selfieAbove") },
                { id: "eye_level", label: t("presets.options.selfieEye") },
                { id: "mirror", label: t("presets.options.selfieMirror") },
              ] as const
            ).map((it) => (
              <button
                key={it.id}
                type="button"
                disabled={disabled}
                onClick={() => onOptionsChange({ selfieAngle: it.id })}
                className={pillBtn(options.selfieAngle === it.id)}
              >
                {it.label}
              </button>
            ))}
          </div>
        </div>
      )}

      {activePreset === "candid_film" && (
        <div className="space-y-1.5">
          <div className="text-[10px] font-bold uppercase tracking-wider text-brand-muted">
            {t("presets.options.cameraHeading")}
          </div>
          <div className="grid grid-cols-3 gap-1.5">
            {(
              [
                { id: "iphone_candid", label: t("presets.options.camPhone") },
                { id: "analog_35mm", label: t("presets.options.cam35mm") },
                { id: "flash_90s", label: t("presets.options.cam90s") },
              ] as const
            ).map((it) => (
              <button
                key={it.id}
                type="button"
                disabled={disabled}
                onClick={() => onOptionsChange({ cameraStyle: it.id })}
                className={pillBtn(options.cameraStyle === it.id)}
              >
                {it.label}
              </button>
            ))}
          </div>
        </div>
      )}

      {activePreset === "cinema_relight" && (
        <div className="space-y-1.5">
          <div className="text-[10px] font-bold uppercase tracking-wider text-brand-muted">
            {t("presets.options.lightHeading")}
          </div>
          <div className="grid grid-cols-3 gap-1.5">
            {(
              [
                { id: "golden_hour", label: t("presets.options.lightGolden") },
                { id: "night_neon", label: t("presets.options.lightNeon") },
                { id: "rainy_overcast", label: t("presets.options.lightRain") },
                { id: "bw_noir", label: t("presets.options.lightNoir") },
                { id: "studio_soft", label: t("presets.options.lightStudio") },
              ] as const
            ).map((it) => (
              <button
                key={it.id}
                type="button"
                disabled={disabled}
                onClick={() => onOptionsChange({ lightingMood: it.id })}
                className={pillBtn(options.lightingMood === it.id)}
              >
                {it.label}
              </button>
            ))}
          </div>
        </div>
      )}

      {activePreset === "age_shift" && (() => {
        const isManual = options.ageSourceMode === "manual";
        const srcAge = Math.min(90, Math.max(18, Math.round(options.ageSourceYears || 35)));
        const minShift = isManual ? 18 - srcAge : -50;
        const maxShift = isManual ? 95 - srcAge : 50;
        const clampedShift = Math.min(maxShift, Math.max(minShift, Math.round(options.ageShiftYears ?? -10)));
        const targetAge = Math.min(95, Math.max(18, srcAge + clampedShift));
        const applyShift = (nextShiftRaw: number) => {
          const nextShift = Math.min(maxShift, Math.max(minShift, Math.round(nextShiftRaw)));
          const nextDelta = Number(Math.max(-1.5, Math.min(1.5, nextShift / 25)).toFixed(2));
          onOptionsChange({ ageShiftYears: nextShift, ageDelta: nextDelta });
        };
        const applySourceAge = (nextSrcRaw: number) => {
          const nextSrc = Math.min(90, Math.max(18, Math.round(nextSrcRaw)));
          const nextMin = 18 - nextSrc;
          const nextMax = 95 - nextSrc;
          const nextShift = Math.min(nextMax, Math.max(nextMin, clampedShift));
          const nextDelta = Number(Math.max(-1.5, Math.min(1.5, nextShift / 25)).toFixed(2));
          onOptionsChange({
            ageSourceYears: nextSrc,
            ageShiftYears: nextShift,
            ageDelta: nextDelta,
          });
        };

        return (
          <div className="space-y-2.5">
            {/* Source age detection mode */}
            <div className="space-y-1.5">
              <div className="text-[10px] font-bold uppercase tracking-wider text-brand-muted">
                {t("presets.options.srcAgeHeading")}
              </div>
              <div className="grid grid-cols-2 gap-1.5">
                <button
                  type="button"
                  disabled={disabled}
                  onClick={() => onOptionsChange({ ageSourceMode: "auto" })}
                  className={pillBtn(!isManual)}
                >
                  {t("presets.options.srcAgeAuto")}
                </button>
                <button
                  type="button"
                  disabled={disabled}
                  onClick={() => onOptionsChange({ ageSourceMode: "manual" })}
                  className={pillBtn(isManual)}
                >
                  {t("presets.options.srcAgeManual")}
                </button>
              </div>
              {isManual && (
                <div className="flex items-center justify-between gap-2 px-2.5 py-1.5 rounded-lg bg-brand-input/40 border border-brand-border">
                  <span className="text-[11px] font-semibold text-brand-text">{t("presets.options.srcAgeNow")}</span>
                  <div className="flex items-center gap-1.5">
                    <button
                      type="button"
                      disabled={disabled || srcAge <= 18}
                      onClick={() => applySourceAge(srcAge - 5)}
                      className="px-1.5 py-0.5 rounded border border-brand-border bg-brand-card text-[10px] font-mono text-brand-muted hover:text-brand-text disabled:opacity-40 cursor-pointer"
                    >
                      −5
                    </button>
                    <input
                      type="number"
                      min={18}
                      max={90}
                      disabled={disabled}
                      value={srcAge}
                      onChange={(e) => {
                        const v = parseInt(e.target.value, 10);
                        if (!Number.isNaN(v)) applySourceAge(v);
                      }}
                      className="w-14 px-1.5 py-0.5 rounded border border-brand-border bg-brand-bg text-center text-xs font-mono font-bold text-brand-text focus:outline-none focus:border-brand-accent"
                    />
                    <button
                      type="button"
                      disabled={disabled || srcAge >= 90}
                      onClick={() => applySourceAge(srcAge + 5)}
                      className="px-1.5 py-0.5 rounded border border-brand-border bg-brand-card text-[10px] font-mono text-brand-muted hover:text-brand-text disabled:opacity-40 cursor-pointer"
                    >
                      +5
                    </button>
                  </div>
                </div>
              )}
            </div>

            {/* Age shift / target age */}
            <div className="space-y-1.5">
              <div className="flex items-center justify-between gap-2">
                <span className="text-[10px] font-bold uppercase tracking-wider text-brand-muted">
                  {t("presets.options.ageDeltaHeading")}
                </span>
                <span className="text-[10px] font-mono font-bold text-brand-accent">
                  {isManual
                    ? t("presets.options.ageDeltaRange", {
                        src: srcAge,
                        target: targetAge,
                        shift: clampedShift >= 0 ? `+${clampedShift}` : clampedShift,
                      })
                    : t("presets.options.ageDeltaShiftOnly", {
                        shift: clampedShift >= 0 ? `+${clampedShift}` : clampedShift,
                      })}
                </span>
              </div>

              <div className="flex items-center gap-2">
                <input
                  type="range"
                  min={minShift}
                  max={maxShift}
                  step={1}
                  disabled={disabled}
                  value={clampedShift}
                  onChange={(e) => applyShift(parseInt(e.target.value, 10))}
                  className="flex-1 accent-[rgb(var(--brand-accent))] cursor-pointer"
                />
                <input
                  type="number"
                  min={minShift}
                  max={maxShift}
                  disabled={disabled}
                  value={clampedShift}
                  onChange={(e) => {
                    const v = parseInt(e.target.value, 10);
                    if (!Number.isNaN(v)) applyShift(v);
                  }}
                  title={t("presets.options.ageSliderTip")}
                  className="w-16 px-1.5 py-1 rounded-lg border border-brand-border bg-brand-bg text-center text-xs font-mono font-bold text-brand-text focus:outline-none focus:border-brand-accent"
                />
              </div>

              {/* Quick ±10 step buttons */}
              <div className="grid grid-cols-4 gap-1.5">
                {([-20, -10, 10, 20] as const).map((step) => {
                  const canStep =
                    step < 0 ? clampedShift > minShift : clampedShift < maxShift;
                  return (
                    <button
                      key={step}
                      type="button"
                      disabled={disabled || !canStep}
                      onClick={() => applyShift(clampedShift + step)}
                      className="px-1.5 py-1.5 rounded-lg border border-brand-border bg-brand-input/50 hover:border-brand-accent/60 hover:text-brand-accent text-[11px] font-mono font-bold text-brand-text transition-colors cursor-pointer disabled:opacity-40"
                    >
                      {step > 0 ? `+${step}` : `−${Math.abs(step)}`}
                    </button>
                  );
                })}
              </div>
              <div className="text-[9px] text-brand-muted leading-tight">
                {t("presets.options.ageSafeHint")}
              </div>
            </div>
          </div>
        );
      })()}

      {activePreset === "outfit_change" && (
        <>
          <div className="space-y-1.5">
            <div className="text-[10px] font-bold uppercase tracking-wider text-brand-muted">
              {t("presets.options.outfitZoneHeading")}
            </div>
            <div className="grid grid-cols-3 gap-1.5">
              {(
                [
                  { id: "clothes", label: t("presets.options.zoneAll") },
                  { id: "top", label: t("presets.options.zoneTop") },
                  { id: "bottom", label: t("presets.options.zoneBottom") },
                ] as const
              ).map((it) => (
                <button
                  key={it.id}
                  type="button"
                  disabled={disabled}
                  onClick={() => onOptionsChange({ outfitZone: it.id })}
                  className={pillBtn(options.outfitZone === it.id)}
                >
                  {it.label}
                </button>
              ))}
            </div>
          </div>

          <div className="space-y-1.5">
            <div className="text-[10px] font-bold uppercase tracking-wider text-brand-muted">
              {t("presets.options.outfitStyleHeading")}
            </div>
            <div className="grid grid-cols-2 gap-1.5">
              {(
                [
                  { id: "business", label: t("presets.options.styleBusiness") },
                  { id: "evening", label: t("presets.options.styleEvening") },
                  { id: "sport", label: t("presets.options.styleSport") },
                  { id: "cyber_leather", label: t("presets.options.styleCyber") },
                  { id: "beach", label: t("presets.options.styleBeach") },
                  { id: "lingerie_18", label: t("presets.options.styleLingerie") },
                  { id: "sheer_18", label: t("presets.options.styleSheer") },
                  { id: "nude_18", label: t("presets.options.styleNude") },
                ] as const
              ).map((it) => (
                <button
                  key={it.id}
                  type="button"
                  disabled={disabled}
                  onClick={() => onOptionsChange({ outfitStyle: it.id })}
                  className={pillBtn(options.outfitStyle === it.id)}
                >
                  {it.label}
                </button>
              ))}
            </div>
          </div>

          <label
            className="flex items-center justify-between gap-2 px-2.5 py-1.5 rounded-lg bg-brand-input/40 border border-brand-border cursor-pointer"
            title={t("presets.options.outfitMaskTip")}
          >
            <div className="min-w-0">
              <div className="text-[11px] font-semibold text-brand-text">
                {t("presets.options.outfitMaskLabel")}
              </div>
              <div className="text-[9px] text-brand-muted leading-tight mt-0.5">
                {t("presets.options.outfitMaskSub")}
              </div>
            </div>
            <input
              type="checkbox"
              disabled={disabled}
              checked={options.useAutoMask}
              onChange={(e) => onOptionsChange({ useAutoMask: e.target.checked })}
              className="w-3.5 h-3.5 accent-[rgb(var(--brand-accent))] cursor-pointer shrink-0"
            />
          </label>

          {options.useAutoMask && !isHumanParserInstalled && onRequestInstallHumanParser && (
            <div className="flex items-center justify-between gap-2 px-2.5 py-1.5 rounded-lg bg-brand-input/50 border border-brand-accent/35 text-[10px] text-brand-muted">
              <span>{t("presets.options.outfitMaskMissing")}</span>
              <button
                type="button"
                disabled={disabled || isInstallingHumanParser}
                onClick={onRequestInstallHumanParser}
                className="px-2 py-1 rounded bg-brand-accent/15 hover:bg-brand-accent hover:text-[var(--brand-on-accent)] text-brand-accent font-bold inline-flex items-center gap-1 shrink-0 cursor-pointer transition-colors disabled:opacity-50"
              >
                {isInstallingHumanParser ? (
                  <Loader2 className="w-3 h-3 animate-spin" />
                ) : (
                  <Download className="w-3 h-3" />
                )}
                <span>{t("presets.options.download")}</span>
              </button>
            </div>
          )}
        </>
      )}

      {activePreset === "decensor" && (
        <>
          <div className="space-y-1.5">
            <div className="text-[10px] font-bold uppercase tracking-wider text-brand-muted">
              {t("presets.options.decensorTypeHeading")}
            </div>
            <div className="grid grid-cols-2 gap-1.5">
              {(
                [
                  { id: "auto", label: t("presets.options.decensorTypeAuto") },
                  { id: "mosaic", label: t("presets.options.decensorTypeMosaic") },
                  { id: "bar", label: t("presets.options.decensorTypeBar") },
                  { id: "blur", label: t("presets.options.decensorTypeBlur") },
                ] as const
              ).map((it) => (
                <button
                  key={it.id}
                  type="button"
                  disabled={disabled}
                  onClick={() => onOptionsChange({ censorType: it.id })}
                  className={pillBtn(options.censorType === it.id)}
                >
                  {it.label}
                </button>
              ))}
            </div>
          </div>

          <div className="space-y-1.5">
            <div className="text-[10px] font-bold uppercase tracking-wider text-brand-muted">
              {t("presets.options.decensorStyleHeading")}
            </div>
            <div className="grid grid-cols-3 gap-1.5">
              {(
                [
                  { id: "auto", label: t("presets.options.decensorStyleAuto") },
                  { id: "anime_2d", label: t("presets.options.decensorStyle2d") },
                  { id: "realistic", label: t("presets.options.decensorStyleReal") },
                ] as const
              ).map((it) => (
                <button
                  key={it.id}
                  type="button"
                  disabled={disabled}
                  onClick={() => onOptionsChange({ decensorStyle: it.id })}
                  className={pillBtn(options.decensorStyle === it.id)}
                >
                  {it.label}
                </button>
              ))}
            </div>
          </div>

          <div className="px-2.5 py-2 rounded-lg bg-brand-input/40 border border-brand-border text-[10px] text-brand-muted leading-relaxed">
            {t("presets.options.decensorHint")}
          </div>
        </>
      )}

      {activePreset === "remove_bg" && (
        <div className="px-2.5 py-2 rounded-lg bg-brand-input/40 border border-brand-border text-[10px] text-brand-muted leading-relaxed">
          {t("presets.options.removeBgHint")}
        </div>
      )}
    </div>
  );
};
