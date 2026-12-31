import React, { createContext, useCallback, useContext, useEffect, useMemo, useState } from "react";
import { ru } from "./ru";
import { en } from "./en";
import type { TranslationDict, TranslationKey, TranslationParams, UiLanguage } from "./types";

export type { UiLanguage, TranslationDict, TranslationKey, TranslationParams };

export const UI_LANG_STORAGE_KEY = "xaxix_ui_lang";

const DICTS: Record<UiLanguage, TranslationDict> = { ru, en };

export function detectInitialLanguage(): UiLanguage {
  try {
    const saved = localStorage.getItem(UI_LANG_STORAGE_KEY);
    if (saved === "ru" || saved === "en") return saved;
  } catch {
    // ignore storage errors
  }
  if (typeof navigator !== "undefined" && navigator.language) {
    const l = navigator.language.toLowerCase();
    if (l.startsWith("ru") || l.startsWith("uk") || l.startsWith("be") || l.startsWith("kk")) {
      return "ru";
    }
    return "en";
  }
  return "ru";
}

export function hasStoredLanguage(): boolean {
  try {
    const saved = localStorage.getItem(UI_LANG_STORAGE_KEY);
    return saved === "ru" || saved === "en";
  } catch {
    return false;
  }
}

function getNestedValue(dict: TranslationDict, key: string): string {
  const parts = key.split(".");
  let cur: unknown = dict;
  for (const part of parts) {
    if (cur && typeof cur === "object" && part in cur) {
      cur = (cur as Record<string, unknown>)[part];
    } else {
      return key;
    }
  }
  return typeof cur === "string" ? cur : key;
}

export function translate(
  lang: UiLanguage,
  key: TranslationKey,
  params?: TranslationParams
): string {
  const template = getNestedValue(DICTS[lang], key);
  if (!params) return template;
  return template.replace(/\{([a-zA-Z0-9_]+)\}/g, (match, name) => {
    const val = params[name];
    return val !== undefined ? String(val) : match;
  });
}

interface I18nContextValue {
  lang: UiLanguage;
  isRu: boolean;
  isEn: boolean;
  setLang: (next: UiLanguage) => void;
  t: (key: TranslationKey, params?: TranslationParams) => string;
}

const I18nContext = createContext<I18nContextValue>({
  lang: "ru",
  isRu: true,
  isEn: false,
  setLang: () => {},
  t: (key, params) => translate("ru", key, params),
});

export const I18nProvider: React.FC<{ children: React.ReactNode }> = ({ children }) => {
  const [lang, setLangState] = useState<UiLanguage>(() => detectInitialLanguage());

  useEffect(() => {
    if (typeof document !== "undefined") {
      document.documentElement.lang = lang;
    }
  }, [lang]);

  const setLang = useCallback((next: UiLanguage) => {
    setLangState(next);
    try {
      localStorage.setItem(UI_LANG_STORAGE_KEY, next);
    } catch {
      // ignore storage errors
    }
    if (typeof document !== "undefined") {
      document.documentElement.lang = next;
    }
  }, []);

  const t = useCallback(
    (key: TranslationKey, params?: TranslationParams) => translate(lang, key, params),
    [lang]
  );

  const value = useMemo<I18nContextValue>(
    () => ({
      lang,
      isRu: lang === "ru",
      isEn: lang === "en",
      setLang,
      t,
    }),
    [lang, setLang, t]
  );

  return <I18nContext.Provider value={value}>{children}</I18nContext.Provider>;
};

export function useI18n(): I18nContextValue {
  return useContext(I18nContext);
}
