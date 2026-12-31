import type { TranslationDict } from "../types";
import { common } from "./common";
import { shell } from "./shell";
import { wizard } from "./wizard";
import { settings } from "./settings";
import { prompt } from "./prompt";
import { modals } from "./modals";
import { images } from "./images";
import { presets } from "./presets";
import { video } from "./video";
import { director } from "./director";
import { assets } from "./assets";
import { guide } from "./guide";
import { watermark } from "./watermark";
import { assistant } from "./assistant";

export const en = {
  common,
  shell,
  wizard,
  settings,
  prompt,
  modals,
  images,
  presets,
  video,
  director,
  assets,
  guide,
  watermark,
  assistant,
} satisfies TranslationDict;
