import React from "react";
import { Mic, Film } from "lucide-react";
import { ShotType } from "../../types/director";
import { useI18n } from "../../i18n";

interface LipsyncShotBadgeProps {
  shotType?: ShotType;
  audioStartSec?: number | null;
  audioEndSec?: number | null;
  compact?: boolean;
  interactive?: boolean;
}

function fmt(sec?: number | null): string {
  if (sec == null || !Number.isFinite(sec)) return "";
  const m = Math.floor(sec / 60);
  const s = (sec % 60).toFixed(1).padStart(4, "0");
  return `${m}:${s}`;
}

export const LipsyncShotBadge: React.FC<LipsyncShotBadgeProps> = ({
  shotType = "story",
  audioStartSec,
  audioEndSec,
  compact = false,
  interactive = false,
}) => {
  const { t } = useI18n();
  const isLipsync = shotType === "lipsync";
  const hasRange = audioStartSec != null && audioEndSec != null;

  if (isLipsync) {
    return (
      <span
        className={`inline-flex items-center gap-1 px-2 py-0.5 rounded-full text-[10px] font-bold bg-brand-accent/20 text-brand-accent border border-brand-accent/50 whitespace-nowrap transition-all ${
          interactive ? "hover:bg-brand-accent/30 hover:border-brand-accent shadow-xs" : ""
        }`}
      >
        {interactive && <span className="w-1.5 h-1.5 rounded-full bg-brand-accent shrink-0" />}
        <Mic className="w-3 h-3 shrink-0" />
        <span>{interactive ? t("director.lipsync.on") : t("director.lipsync.label")}</span>
        {!compact && hasRange && (
          <span className="font-mono opacity-85">
            {fmt(audioStartSec)}–{fmt(audioEndSec)}
          </span>
        )}
      </span>
    );
  }

  return (
    <span
      className={`inline-flex items-center gap-1 px-2 py-0.5 rounded-full text-[10px] font-semibold bg-brand-input text-brand-muted border border-brand-border whitespace-nowrap transition-all ${
        interactive ? "hover:text-brand-text hover:border-brand-accent/50" : ""
      }`}
    >
      {interactive && <span className="w-1.5 h-1.5 rounded-full bg-brand-muted/50 shrink-0" />}
      <Film className="w-3 h-3 shrink-0" />
      <span>{interactive ? t("director.lipsync.off") : t("director.lipsync.broll")}</span>
      {!compact && hasRange && (
        <span className="font-mono opacity-80">
          {fmt(audioStartSec)}–{fmt(audioEndSec)}
        </span>
      )}
    </span>
  );
};
