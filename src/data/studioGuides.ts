export type StudioGuideId =
  | "txt2img"
  | "ref2img"
  | "edit"
  | "charsheet"
  | "txt2vid"
  | "img2vid"
  | "first_last"
  | "ref2va"
  | "remaster2k";

export interface StudioGuideStep {
  id: number;
  badge: string;
  title: string;
  subtitle: string;
  image: string;
  bullets: string[];
  tip: string;
}

export interface StudioGuideDefinition {
  id: StudioGuideId;
  title: string;
  subtitle: string;
  steps: StudioGuideStep[];
}

export function getStudioGuide(
  id: StudioGuideId,
  t: (key: string, params?: Record<string, string | number>) => string
): StudioGuideDefinition {
  const base = `guide.guides.${id}`;
  return {
    id,
    title: t(`${base}.title`),
    subtitle: t(`${base}.subtitle`),
    steps: [1, 2, 3].map((stepNum) => ({
      id: stepNum,
      badge: t(`${base}.s${stepNum}Badge`),
      title: t(`${base}.s${stepNum}Title`),
      subtitle: t(`${base}.s${stepNum}Subtitle`),
      image: `/guides/${id}/step${stepNum}.svg`,
      bullets: [
        t(`${base}.s${stepNum}Bullet1`),
        t(`${base}.s${stepNum}Bullet2`),
        t(`${base}.s${stepNum}Bullet3`),
      ],
      tip: t(`${base}.s${stepNum}Tip`),
    })),
  };
}
