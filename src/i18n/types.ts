import type { ru } from "./ru";

export type UiLanguage = "ru" | "en";

export type TranslationParams = Record<string, string | number>;

type WidenStrings<T> = {
  [K in keyof T]: T[K] extends string ? string : WidenStrings<T[K]>;
};

export type TranslationDict = WidenStrings<typeof ru>;

type NestedKeyOf<T> = T extends string
  ? never
  : {
      [K in keyof T & string]: T[K] extends string
        ? K
        : `${K}.${NestedKeyOf<T[K]>}`;
    }[keyof T & string];

export type TranslationKey = NestedKeyOf<typeof ru>;
