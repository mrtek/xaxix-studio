export type StudioThemeId =
  | "ph-dark"
  | "rd-dark"
  | "xn-dark"
  | "xh-light"
  | "classic-dark"
  | "classic-light";

export interface StudioThemeMeta {
  id: StudioThemeId;
  nameKey: string;
  subtitleKey: string;
  isLight: boolean;
  preview: {
    bg: string;
    card: string;
    input: string;
    border: string;
    accent: string;
    onAccent: string;
    fg: string;
    logoBg: string;
    logoBorder: string;
  };
}

export const STUDIO_THEMES: StudioThemeMeta[] = [
  {
    id: "ph-dark",
    nameKey: "settings.themes.phDarkName",
    subtitleKey: "settings.themes.phDarkSub",
    isLight: false,
    preview: {
      bg: "#000000",
      card: "#1B1B1B",
      input: "#292929",
      border: "#363636",
      accent: "#FF9000",
      onAccent: "#000000",
      fg: "#FFFFFF",
      logoBg: "#1C1D21",
      logoBorder: "#54565B",
    },
  },
  {
    id: "rd-dark",
    nameKey: "settings.themes.rdDarkName",
    subtitleKey: "settings.themes.rdDarkSub",
    isLight: false,
    preview: {
      bg: "#0B0B0D",
      card: "#18181B",
      input: "#25252A",
      border: "#34343C",
      accent: "#E11D38",
      onAccent: "#FFFFFF",
      fg: "#FFFFFF",
      logoBg: "#18181B",
      logoBorder: "#4B4B55",
    },
  },
  {
    id: "xn-dark",
    nameKey: "settings.themes.xnDarkName",
    subtitleKey: "settings.themes.xnDarkSub",
    isLight: false,
    preview: {
      bg: "#070B1A",
      card: "#101830",
      input: "#1B2747",
      border: "#2A3B66",
      accent: "#3B82F6",
      onAccent: "#FFFFFF",
      fg: "#FFFFFF",
      logoBg: "#101830",
      logoBorder: "#395085",
    },
  },
  {
    id: "classic-dark",
    nameKey: "settings.themes.classicDarkName",
    subtitleKey: "settings.themes.classicDarkSub",
    isLight: false,
    preview: {
      bg: "#121212",
      card: "#1E1E1E",
      input: "#2A2A2A",
      border: "#3A3A3A",
      accent: "#E4E4E7",
      onAccent: "#111111",
      fg: "#FFFFFF",
      logoBg: "#1E1E1E",
      logoBorder: "#4A4A4A",
    },
  },
  {
    id: "classic-light",
    nameKey: "settings.themes.classicLightName",
    subtitleKey: "settings.themes.classicLightSub",
    isLight: true,
    preview: {
      bg: "#F2F2F3",
      card: "#FFFFFF",
      input: "#F5F5F6",
      border: "#DCDCE0",
      accent: "#27272A",
      onAccent: "#FFFFFF",
      fg: "#18181B",
      logoBg: "#FFFFFF",
      logoBorder: "#D4D4D8",
    },
  },
  {
    id: "xh-light",
    nameKey: "settings.themes.xhLightName",
    subtitleKey: "settings.themes.xhLightSub",
    isLight: true,
    preview: {
      bg: "#EEF0F4",
      card: "#FFFFFF",
      input: "#F3F4F6",
      border: "#D5DAE2",
      accent: "#E03E42",
      onAccent: "#FFFFFF",
      fg: "#181A1F",
      logoBg: "#FFFFFF",
      logoBorder: "#CBD2DC",
    },
  },
];

export const THEME_STORAGE_KEY = "xaxix_studio_theme";

const VALID_THEME_IDS = new Set<StudioThemeId>(STUDIO_THEMES.map((t) => t.id));
const LIGHT_THEME_IDS = new Set<StudioThemeId>(
  STUDIO_THEMES.filter((t) => t.isLight).map((t) => t.id)
);

export function getStoredTheme(): StudioThemeId {
  try {
    const raw = localStorage.getItem(THEME_STORAGE_KEY) as StudioThemeId | null;
    if (raw && VALID_THEME_IDS.has(raw)) {
      return raw;
    }
  } catch {
    // ignore storage errors
  }
  return "ph-dark";
}

export function applyTheme(themeId: StudioThemeId): void {
  const safeId: StudioThemeId = VALID_THEME_IDS.has(themeId) ? themeId : "ph-dark";
  const isLight = LIGHT_THEME_IDS.has(safeId);
  const root = document.documentElement;
  root.dataset.theme = safeId;
  root.dataset.colorMode = isLight ? "light" : "dark";
  if (isLight) {
    root.classList.remove("dark");
  } else {
    root.classList.add("dark");
  }
  try {
    localStorage.setItem(THEME_STORAGE_KEY, safeId);
  } catch {
    // ignore storage errors
  }
}

export function initTheme(): StudioThemeId {
  const theme = getStoredTheme();
  applyTheme(theme);
  return theme;
}
