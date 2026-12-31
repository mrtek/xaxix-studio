import React from "react";
import { useI18n } from "../../i18n";

export type CharacterSheetSvgPreset = "basic_4" | "standard_5" | "head_6" | "outfit_4";

const BODY_PROPS: React.SVGProps<SVGPathElement> = {
  fill: "currentColor",
  fillOpacity: 0.17,
  stroke: "currentColor",
  strokeWidth: 1.65,
  strokeLinecap: "round",
  strokeLinejoin: "round",
};

const BODY_FILL_ONLY: React.SVGProps<SVGPathElement> = {
  fill: "currentColor",
  fillOpacity: 0.17,
  stroke: "none",
};

const BODY_STROKE_ONLY: React.SVGProps<SVGPathElement> = {
  fill: "none",
  stroke: "currentColor",
  strokeWidth: 1.65,
  strokeLinecap: "round",
  strokeLinejoin: "round",
};

const DETAIL_PROPS: React.SVGProps<SVGPathElement> = {
  fill: "none",
  stroke: "currentColor",
  strokeWidth: 1.2,
  strokeLinecap: "round",
  strokeLinejoin: "round",
  opacity: 0.92,
};

const SUBTLE_PROPS: React.SVGProps<SVGPathElement> = {
  fill: "none",
  stroke: "currentColor",
  strokeWidth: 1.05,
  strokeLinecap: "round",
  strokeLinejoin: "round",
  opacity: 0.62,
};

const SOFT_FILL_PROPS: React.SVGProps<SVGPathElement> = {
  fill: "currentColor",
  fillOpacity: 0.72,
  stroke: "none",
};

const HeadFront: React.FC = () => (
  <>
    <path
      d="M 4 96 L 4 86 C 6 79, 20 75, 36 71 C 39.5 68, 40.5 63.5, 40.5 58 L 59.5 58 C 59.5 63.5, 60.5 68, 64 71 C 80 75, 94 79, 96 86 L 96 96 Z"
      {...BODY_FILL_ONLY}
    />
    <path
      d="M 4 86 C 6 79, 20 75, 36 71 C 39.5 68, 40.5 63.5, 40.5 58 M 59.5 58 C 59.5 63.5, 60.5 68, 64 71 C 80 75, 94 79, 96 86"
      {...BODY_STROKE_ONLY}
    />
    <path
      d="M 50 10 C 37.5 10, 31 19, 31 33 C 31 35, 31 36.2, 31 36.8 C 28 36.8, 27.3 41, 28.5 45.2 C 29.2 47.8, 30.8 48.6, 32.2 48.2 C 34 56.5, 40.2 65.2, 50 66.5 C 59.8 65.2, 66 56.5, 67.8 48.2 C 69.2 48.6, 70.8 47.8, 71.5 45.2 C 72.7 41, 72 36.8, 69 36.8 C 69 36.2, 69 35, 69 33 C 69 19, 62.5 10, 50 10 Z"
      {...BODY_PROPS}
    />
    <path
      d="M 30.4 39.2 C 29.2 40.5, 29.3 44.2, 30.8 45.8 M 69.6 39.2 C 70.8 40.5, 70.7 44.2, 69.2 45.8"
      {...SUBTLE_PROPS}
    />
    <path d="M 34.8 34.8 Q 40 32.5 46.2 34.5 Q 40.2 33.9 34.8 34.8 Z" {...SOFT_FILL_PROPS} />
    <path d="M 65.2 34.8 Q 60 32.5 53.8 34.5 Q 59.8 33.9 65.2 34.8 Z" {...SOFT_FILL_PROPS} />
    <path d="M 36 39.4 Q 40.8 36.8 45.4 39.5" {...DETAIL_PROPS} />
    <path d="M 37.4 40.3 Q 40.8 41.3 44.2 40.2" {...SUBTLE_PROPS} />
    <path d="M 54.6 39.5 Q 59.2 36.8 64 39.4" {...DETAIL_PROPS} />
    <path d="M 55.8 40.2 Q 59.2 41.3 62.6 40.3" {...SUBTLE_PROPS} />
    <path d="M 49.6 36.8 L 49.1 47.5 Q 50 49.4 51.8 48.2" {...DETAIL_PROPS} />
    <path d="M 47.2 48.4 Q 48.2 49.2 49.2 48.8 M 52.8 48.4 Q 51.8 49.2 50.8 48.8" {...SUBTLE_PROPS} />
    <path d="M 43.4 54.8 Q 47.2 53.2 50 54.4 Q 52.8 53.2 56.6 54.8 Q 50 56 43.4 54.8 Z" {...SOFT_FILL_PROPS} />
    <path d="M 45.2 57.4 Q 50 59.4 54.8 57.4" {...SUBTLE_PROPS} />
    <path d="M 27 79.5 Q 37.5 81.8 46.5 80.5 M 73 79.5 Q 62.5 81.8 53.5 80.5" {...SUBTLE_PROPS} />
  </>
);

const HeadThreeQuarter: React.FC = () => (
  <>
    <path
      d="M 8 96 L 8 86 C 11 79, 23 75, 34 71.5 L 35 56 L 53.5 62.5 L 55 72 C 67 75.5, 80 79.5, 84 86.5 L 86 96 Z"
      {...BODY_FILL_ONLY}
    />
    <path
      d="M 8 86 C 11 79, 23 75, 34 71.5 L 35 56 M 53.5 62.5 L 55 72 C 67 75.5, 80 79.5, 84 86.5"
      {...BODY_STROKE_ONLY}
    />
    <path
      d="M 44.5 10.5 C 31.5 10.5, 24.5 20, 25 34.5 C 25.4 44.5, 28.5 51.5, 34.5 56.5 C 37 58.5, 40 60, 43.5 60.8 C 48.5 63.8, 55.8 66.8, 61 65.8 C 64.2 65.2, 66.2 60.2, 67.2 55.2 C 68.5 50.5, 70 46.8, 69.6 43 C 69.2 40.2, 67.2 37.8, 67.6 35 C 68 31.5, 68.8 27.5, 66 21.5 C 62 14.5, 54 10.5, 44.5 10.5 Z"
      {...BODY_PROPS}
    />
    <path d="M 41.2 38.8 C 36.2 38, 35.4 45.8, 38.6 49.8 C 40.4 51, 42.4 49.5, 42.4 46.8" {...BODY_PROPS} />
    <path d="M 40 40.8 C 37.8 41.8, 37.8 45.8, 39.8 47.4" {...SUBTLE_PROPS} />
    <path d="M 47.2 34.2 Q 53 32.1 58.8 34.4 Q 53.2 33.4 47.2 34.2 Z" {...SOFT_FILL_PROPS} />
    <path d="M 63 34.2 Q 65.8 33 68 34.4 Q 65.8 33.8 63 34.2 Z" {...SOFT_FILL_PROPS} />
    <path d="M 48.4 39.2 Q 53.2 36.8 57.6 39.2" {...DETAIL_PROPS} />
    <path d="M 49.8 40 Q 53.2 41 56.5 39.9" {...SUBTLE_PROPS} />
    <path d="M 63.4 39.2 Q 65.8 37.4 67.6 39.2" {...DETAIL_PROPS} />
    <path d="M 64.2 39.9 Q 65.8 40.7 67 39.8" {...SUBTLE_PROPS} />
    <path d="M 60.6 36.6 L 66.8 47.2 Q 67.4 49.2 63.8 49.5 L 60.4 48.8" {...DETAIL_PROPS} />
    <path d="M 61.2 48.2 Q 62.4 47 63.6 48.2" {...SUBTLE_PROPS} />
    <path d="M 55.2 55.2 Q 59.5 53.8 62.4 54.8 Q 64.4 54 66 54.8 Q 61 56.4 55.2 55.2 Z" {...SOFT_FILL_PROPS} />
    <path d="M 57 57.6 Q 61 59.2 64.4 57.4" {...SUBTLE_PROPS} />
    <path d="M 43.5 60.8 Q 45.6 56.8 45 52.8" {...SUBTLE_PROPS} />
    <path d="M 40 56 Q 46 68 51.5 80" {...SUBTLE_PROPS} />
    <path d="M 55 81.5 Q 64 83 72 80.5" {...SUBTLE_PROPS} />
  </>
);

const HeadThreeQuarterLeft: React.FC = () => (
  <g transform="translate(100, 0) scale(-1, 1)">
    <HeadThreeQuarter />
  </g>
);

const HeadProfile: React.FC = () => (
  <>
    <path
      d="M 14 96 L 14 86.5 C 16 80.5, 25 77, 33 74 L 34 58 L 52 64.5 L 53.5 75.5 C 62 78.5, 72 81.5, 75 87 L 77 96 Z"
      {...BODY_FILL_ONLY}
    />
    <path
      d="M 14 86.5 C 16 80.5, 25 77, 33 74 L 34 58 M 52 64.5 L 53.5 75.5 C 62 78.5, 72 81.5, 75 87"
      {...BODY_STROKE_ONLY}
    />
    <path
      d="M 43.5 10.5 C 30.5 10.5, 23.5 21, 23.5 34.5 C 23.5 44.5, 27.8 52.5, 34 58 C 38.8 61.5, 46.2 63.8, 52 64.8 L 57.5 65.4 C 61.5 65.4, 65.5 64.4, 66.8 62.5 C 67.6 61.2, 66 59.6, 65.8 58.8 C 67.5 57.8, 68.2 56.4, 67 55.2 L 64.8 54.6 L 68.2 53.4 C 69 52.6, 68 51, 66.8 50.4 L 66.4 48.6 L 71.8 47.8 C 73.4 47.4, 73.6 45.8, 72.4 44.4 L 66 36.4 C 65.4 35.4, 65.8 34, 66.6 32.5 C 67.2 30.8, 66.2 27.8, 65 25 C 62.8 16.5, 55 10.5, 43.5 10.5 Z"
      {...BODY_PROPS}
    />
    <path d="M 47.8 39 C 43 37.8, 42.2 46, 45.4 49.8 C 47.4 51, 49.4 49, 49 46.2" {...BODY_PROPS} />
    <path d="M 46.6 41.2 C 44.6 42.2, 44.8 45.8, 46.6 47.2" {...SUBTLE_PROPS} />
    <path d="M 58.2 34.2 Q 62.2 32.8 65.6 34.2" {...DETAIL_PROPS} />
    <path d="M 59.4 38.4 L 64.4 39.4 L 59.8 40.8" {...DETAIL_PROPS} />
    <path d="M 63.2 38.8 Q 63.8 39.6 63 40.4" {...SUBTLE_PROPS} />
    <path d="M 65.6 47.2 Q 66.8 46, 68 47.2" {...SUBTLE_PROPS} />
    <path d="M 48 52.5 L 49.4 60.5 Q 52.8 64.2 57.5 65" {...SUBTLE_PROPS} />
    <path d="M 42.5 55.5 Q 47.5 69 52.5 81" {...SUBTLE_PROPS} />
  </>
);

const HeadProfileLeft: React.FC = () => (
  <g transform="translate(100, 0) scale(-1, 1)">
    <HeadProfile />
  </g>
);

const HeadBack: React.FC = () => (
  <>
    <path
      d="M 4 96 L 4 86 C 6 79, 20 75, 36 71 C 39.5 68, 40.5 63.5, 40.5 58 L 59.5 58 C 59.5 63.5, 60.5 68, 64 71 C 80 75, 94 79, 96 86 L 96 96 Z"
      {...BODY_FILL_ONLY}
    />
    <path
      d="M 4 86 C 6 79, 20 75, 36 71 C 39.5 68, 40.5 63.5, 40.5 58 M 59.5 58 C 59.5 63.5, 60.5 68, 64 71 C 80 75, 94 79, 96 86"
      {...BODY_STROKE_ONLY}
    />
    <path
      d="M 50 10 C 37.5 10, 31 19, 31 33 C 31 35, 31 36.2, 31 36.8 C 28 36.8, 27.3 41, 28.5 45.2 C 29.2 47.8, 30.8 48.6, 32.4 48.2 C 34 54.5, 37.5 58.2, 40.8 60 C 45.8 61.5, 54.2 61.5, 59.2 60 C 62.5 58.2, 66 54.5, 67.6 48.2 C 69.2 48.6, 70.8 47.8, 71.5 45.2 C 72.7 41, 72 36.8, 69 36.8 C 69 36.2, 69 35, 69 33 C 69 19, 62.5 10, 50 10 Z"
      {...BODY_PROPS}
    />
    <path d="M 36.5 52.5 Q 50 55.5 63.5 52.5" {...SUBTLE_PROPS} />
    <path d="M 45 61 L 44 74 M 55 61 L 56 74" {...SUBTLE_PROPS} />
    <path d="M 50 64 L 50 93" {...SUBTLE_PROPS} />
    <path d="M 29 82 Q 38 86 42 93 M 71 82 Q 62 86 58 93" {...SUBTLE_PROPS} />
  </>
);

const HeadSmile: React.FC = () => (
  <>
    <path
      d="M 4 96 L 4 86 C 6 79, 20 75, 36 71 C 39.5 68, 40.5 63.5, 40.5 58 L 59.5 58 C 59.5 63.5, 60.5 68, 64 71 C 80 75, 94 79, 96 86 L 96 96 Z"
      {...BODY_FILL_ONLY}
    />
    <path
      d="M 4 86 C 6 79, 20 75, 36 71 C 39.5 68, 40.5 63.5, 40.5 58 M 59.5 58 C 59.5 63.5, 60.5 68, 64 71 C 80 75, 94 79, 96 86"
      {...BODY_STROKE_ONLY}
    />
    <path
      d="M 50 10 C 37.5 10, 31 19, 31 33 C 31 35, 31 36.2, 31 36.8 C 28 36.8, 27.3 41, 28.5 45.2 C 29.2 47.8, 30.8 48.6, 32.2 48.2 C 34 56.5, 40.2 65.2, 50 66.5 C 59.8 65.2, 66 56.5, 67.8 48.2 C 69.2 48.6, 70.8 47.8, 71.5 45.2 C 72.7 41, 72 36.8, 69 36.8 C 69 36.2, 69 35, 69 33 C 69 19, 62.5 10, 50 10 Z"
      {...BODY_PROPS}
    />
    <path d="M 34.5 33.8 Q 40 30.4 46.2 33.4 Q 40.2 32.2 34.5 33.8 Z" {...SOFT_FILL_PROPS} />
    <path d="M 65.5 33.8 Q 60 30.4 53.8 33.4 Q 59.8 32.2 65.5 33.8 Z" {...SOFT_FILL_PROPS} />
    <path d="M 35.8 39.2 Q 40.8 35.8 45.4 39.2" {...DETAIL_PROPS} />
    <path d="M 37.2 40.8 Q 40.8 39.4 44.2 40.8" {...SUBTLE_PROPS} />
    <path d="M 54.6 39.2 Q 59.2 35.8 64.2 39.2" {...DETAIL_PROPS} />
    <path d="M 55.8 40.8 Q 59.2 39.4 62.8 40.8" {...SUBTLE_PROPS} />
    <path d="M 49.6 36.8 L 49.1 47.2 Q 50 49 51.8 47.8" {...DETAIL_PROPS} />
    <path d="M 41.2 53.4 Q 50 55.6 58.8 53.4 Q 56.2 60.2 50 60.2 Q 43.8 60.2 41.2 53.4 Z" {...DETAIL_PROPS} />
    <path d="M 40 52 Q 38.8 53.8 40.2 55.5 M 60 52 Q 61.2 53.8 59.8 55.5" {...SUBTLE_PROPS} />
    <path d="M 27 79.5 Q 37.5 81.8 46.5 80.5 M 73 79.5 Q 62.5 81.8 53.5 80.5" {...SUBTLE_PROPS} />
  </>
);

const HeadAngry: React.FC = () => (
  <>
    <path
      d="M 4 96 L 4 86 C 6 79, 20 75, 36 71 C 39.5 68, 40.5 63.5, 40.5 58 L 59.5 58 C 59.5 63.5, 60.5 68, 64 71 C 80 75, 94 79, 96 86 L 96 96 Z"
      {...BODY_FILL_ONLY}
    />
    <path
      d="M 4 86 C 6 79, 20 75, 36 71 C 39.5 68, 40.5 63.5, 40.5 58 M 59.5 58 C 59.5 63.5, 60.5 68, 64 71 C 80 75, 94 79, 96 86"
      {...BODY_STROKE_ONLY}
    />
    <path
      d="M 50 10 C 37.5 10, 31 19, 31 33 C 31 35, 31 36.2, 31 36.8 C 28 36.8, 27.3 41, 28.5 45.2 C 29.2 47.8, 30.8 48.6, 32.2 48.2 C 34 56.5, 40.2 65.2, 50 66.5 C 59.8 65.2, 66 56.5, 67.8 48.2 C 69.2 48.6, 70.8 47.8, 71.5 45.2 C 72.7 41, 72 36.8, 69 36.8 C 69 36.2, 69 35, 69 33 C 69 19, 62.5 10, 50 10 Z"
      {...BODY_PROPS}
    />
    <path d="M 34.8 33.4 L 46.8 37.2 L 46.2 38.2 L 34.8 34.6 Z" {...SOFT_FILL_PROPS} />
    <path d="M 65.2 33.4 L 53.2 37.2 L 53.8 38.2 L 65.2 34.6 Z" {...SOFT_FILL_PROPS} />
    <path d="M 48.5 34.2 L 48.5 37.6 M 51.5 34.2 L 51.5 37.6" {...SUBTLE_PROPS} />
    <path d="M 36.2 38.6 L 45.6 40" {...DETAIL_PROPS} />
    <path d="M 37.6 40.2 Q 41 41.2 44.6 40.4" {...SUBTLE_PROPS} />
    <path d="M 63.8 38.6 L 54.4 40" {...DETAIL_PROPS} />
    <path d="M 62.4 40.2 Q 59 41.2 55.4 40.4" {...SUBTLE_PROPS} />
    <path d="M 49.6 38 L 49.1 47.5 Q 50 49.4 51.8 48.2" {...DETAIL_PROPS} />
    <path d="M 42.6 56.8 Q 50 53.4 57.4 56.8" {...DETAIL_PROPS} />
    <path d="M 46 58.6 Q 50 57.6 54 58.6" {...SUBTLE_PROPS} />
    <path d="M 27 79.5 Q 37.5 81.8 46.5 80.5 M 73 79.5 Q 62.5 81.8 53.5 80.5" {...SUBTLE_PROPS} />
  </>
);

const BodyFront: React.FC = () => (
  <>
    <path
      d="M 40 7.5 C 36.2 7.5, 34 10.8, 34 15.2 C 33.1 15.5, 33 17.5, 33.8 18.4 C 34.5 21.5, 36.2 23.6, 37.5 24.4 L 37.2 28 C 34.5 29.2, 29.2 30.2, 27.6 31.8 C 25.6 33.8, 25 38.5, 24.4 45 L 22 57.5 L 18.2 70.5 L 17 76.8 C 16.8 78.2, 18.2 78.8, 19.2 77.6 L 20.6 74.2 L 21.4 76.5 C 22 77, 22.8 75.6, 22.6 73.5 L 25.5 58 L 29.5 43.2 C 30.6 47.5, 32.2 51.2, 31.5 54.5 C 30.5 58.5, 25.8 64.5, 25.8 72 C 25.8 80.5, 29.2 91.5, 30.6 101.5 C 30 109.5, 31.2 117.5, 32.8 126.5 L 30.2 131.2 C 29.8 132.4, 30.8 133.2, 33 133.2 L 36.4 133.2 C 37.4 133.2, 37.6 131.6, 37 127.5 L 38 101.5 L 39.2 78.2 C 39.5 76.6, 40.5 76.6, 40.8 78.2 L 42 101.5 L 43 127.5 C 42.4 131.6, 42.6 133.2, 43.6 133.2 L 47 133.2 C 49.2 133.2, 50.2 132.4, 49.8 131.2 L 47.2 126.5 C 48.8 117.5, 50 109.5, 49.4 101.5 C 50.8 91.5, 54.2 80.5, 54.2 72 C 54.2 64.5, 49.5 58.5, 48.5 54.5 C 47.8 51.2, 49.4 47.5, 50.5 43.2 L 54.5 58 L 57.4 73.5 C 57.2 75.6, 58 77, 58.6 76.5 L 59.4 74.2 L 60.8 77.6 C 61.8 78.8, 63.2 78.2, 63 76.8 L 61.8 70.5 L 58 57.5 L 55.6 45 C 55 38.5, 54.4 33.8, 52.4 31.8 C 50.8 30.2, 45.5 29.2, 42.8 28 L 42.5 24.4 C 43.8 23.6, 45.5 21.5, 46.2 18.4 C 47 17.5, 46.9 15.5, 46 15.2 C 46 10.8, 43.8 7.5, 40 7.5 Z"
      {...BODY_PROPS}
    />
    <path d="M 30.2 42.5 C 31 46.2, 34.5 47.2, 37.8 45.5 M 49.8 42.5 C 49 46.2, 45.5 47.2, 42.2 45.5" {...SUBTLE_PROPS} />
    <path d="M 37.4 73.2 Q 40 76.2 42.6 73.2" {...SUBTLE_PROPS} />
  </>
);

const BodySide: React.FC = () => (
  <>
    <path
      d="M 39 7.8 C 34.2 7.8, 31.4 11.4, 31.6 16.5 C 31.7 19.5, 30.6 22.8, 32.2 24.6 C 33.4 25.8, 35 25.2, 35.8 24.6 L 35.4 28.8 C 33.2 31.2, 32.2 35, 32.4 40.5 C 32.6 46.2, 34.2 51.8, 33.8 56.5 C 33.4 60.5, 29.8 65.5, 30.2 71.8 C 30.6 78.8, 33.4 89.5, 34.8 100.5 C 33.2 108.5, 33.6 117.5, 35.6 126.8 L 34.2 131.6 C 33.8 132.8, 35 133.2, 37.2 133.2 L 47.8 133.2 C 49.8 133.2, 50.2 131.8, 48.6 130.6 L 42.8 127.2 C 42.2 118.8, 43 110.5, 43.4 101.5 C 45.2 91.5, 46.2 80.5, 45.8 71.8 C 45.5 66.5, 44 61.5, 44.5 56.5 C 45 52, 46.2 48.5, 46.4 46.2 C 48.8 44.8, 49.4 41.2, 47.2 38.6 C 45.6 36.6, 44 33, 42.2 29.6 L 42 25.2 L 45.2 24.5 C 46.2 24.2, 46.6 23, 46 22.1 L 46.6 20.4 L 48 19.2 C 48.6 18.6, 48.4 17.8, 47.6 17.2 L 46 15 C 46 10.6, 43.4 7.8, 39 7.8 Z"
      {...BODY_PROPS}
    />
    <path d="M 38.6 15.8 C 37.2 16, 37.2 18.8, 38.8 19.4 M 35.8 24.6 C 37.2 22.5, 37.8 20.5, 38.2 19" {...SUBTLE_PROPS} />
    <path
      d="M 37.6 34 C 35.6 35.2, 35.4 44.5, 36.2 55 L 38.8 71.5 L 39.2 78.2 C 39.8 80.2, 42 80.2, 42.4 77.8 L 42.2 71 L 40.6 55 C 41.2 44.5, 41 35.8, 39.4 34"
      {...BODY_PROPS}
    />
  </>
);

const BodySideLeft: React.FC = () => (
  <g transform="translate(80, 0) scale(-1, 1)">
    <BodySide />
  </g>
);

const BodyThreeQuarterLeft: React.FC = () => (
  <>
    {/* Turned ~45 deg left: foreshortened left shoulder, full right shoulder, staggered legs */}
    <path
      d="M 38.5 7.5 C 34.4 7.5, 32.2 10.8, 32.3 15.6 C 31.6 16.4, 31.5 18.2, 32.4 19 C 32.8 21.8, 34.4 23.8, 35.8 24.5 L 35.6 28 C 32.6 29.5, 29.2 31.2, 28.4 33.4 C 27.6 36.2, 27 42.5, 26.8 49 L 25.4 61 L 24 72.5 C 23.6 74.2, 24.8 75, 26.2 74 L 28.2 69 L 30.2 55 L 31.8 43.8 C 32.2 48.2, 32.6 52, 31.8 56 C 30.8 60.5, 28.2 66.5, 28.6 73.5 C 29.2 82.5, 31.8 92.5, 33 102 L 31.6 116 L 32.8 127 L 28.8 131.6 C 28.2 132.6, 29.4 133.2, 31.8 133.2 L 36.5 133.2 C 37.6 133.2, 37.8 131.5, 37 127.5 L 37.4 102.5 L 39 79.5 C 39.8 78.2, 41 78.4, 41.6 80 L 43 103 L 44.5 127.2 L 42.2 131.4 C 41.8 132.6, 43 133.2, 45.2 133.2 L 49.4 133.2 C 51.2 133.2, 51.6 131.8, 50.2 130.6 L 47.6 126.5 C 48.4 117.5, 48.8 109.5, 48.2 101.5 C 49.6 91.5, 51.2 80.5, 50.8 72.2 C 50.5 65.5, 47.8 59.5, 47.2 55 C 46.8 51.2, 48 47.2, 49.2 43.2 L 53.5 58 L 56.5 72.5 C 56.6 74.5, 58.2 74.8, 59 73 L 57.5 57.5 L 54.4 44.2 C 53.2 37.8, 52.4 33.4, 50.2 31.4 C 48.4 29.8, 44.4 29, 42.2 28 L 42 24.4 C 43.5 23.6, 44.8 21.2, 45.2 18.2 C 45.8 17.4, 45.6 15.6, 44.8 15.2 C 44.8 10.6, 42.4 7.5, 38.5 7.5 Z"
      {...BODY_PROPS}
    />
    <path d="M 33.5 40.5 C 35 45.2, 39.5 46.8, 43 44.8 M 36 72.8 Q 39 75.8 42.5 72.5" {...SUBTLE_PROPS} />
  </>
);

const BodyBack: React.FC = () => (
  <>
    <path
      d="M 40 7.5 C 35.8 7.5, 33.4 11, 33.2 16.5 C 33 19.8, 32.5 22.5, 34 24.2 C 35 25.2, 36.4 25.4, 37.2 25.2 L 37.2 28 C 34.5 29.2, 29.2 30.2, 27.6 31.8 C 25.6 33.8, 25 38.5, 24.4 45 L 22 57.5 L 18.2 70.5 L 17 76.8 C 16.8 78.2, 18.2 78.8, 19.2 77.6 L 20.6 74.2 L 21.4 76.5 C 22 77, 22.8 75.6, 22.6 73.5 L 25.5 58 L 29.5 43.2 C 30.6 47.5, 32.2 51.2, 31.5 54.5 C 30.5 58.5, 25.8 64.5, 25.8 72 C 25.8 80.5, 29.2 91.5, 30.6 101.5 C 30 109.5, 31.2 117.5, 32.8 126.5 L 30.2 131.2 C 29.8 132.4, 30.8 133.2, 33 133.2 L 36.4 133.2 C 37.4 133.2, 37.6 131.6, 37 127.5 L 38 101.5 L 39.2 78.2 C 39.5 76.6, 40.5 76.6, 40.8 78.2 L 42 101.5 L 43 127.5 C 42.4 131.6, 42.6 133.2, 43.6 133.2 L 47 133.2 C 49.2 133.2, 50.2 132.4, 49.8 131.2 L 47.2 126.5 C 48.8 117.5, 50 109.5, 49.4 101.5 C 50.8 91.5, 54.2 80.5, 54.2 72 C 54.2 64.5, 49.5 58.5, 48.5 54.5 C 47.8 51.2, 49.4 47.5, 50.5 43.2 L 54.5 58 L 57.4 73.5 C 57.2 75.6, 58 77, 58.6 76.5 L 59.4 74.2 L 60.8 77.6 C 61.8 78.8, 63.2 78.2, 63 76.8 L 61.8 70.5 L 58 57.5 L 55.6 45 C 55 38.5, 54.4 33.8, 52.4 31.8 C 50.8 30.2, 45.5 29.2, 42.8 28 L 42.8 25.2 C 43.6 25.4, 45 25.2, 46 24.2 C 47.5 22.5, 47 19.8, 46.8 16.5 C 46.6 11, 44.2 7.5, 40 7.5 Z"
      {...BODY_PROPS}
    />
    <path d="M 40 32 L 40 69.5" {...SUBTLE_PROPS} />
    <path d="M 33.5 38.5 Q 35.5 43 36.5 46.5 M 46.5 38.5 Q 44.5 43 43.5 46.5" {...SUBTLE_PROPS} />
    <path d="M 29.8 73.5 Q 35 76.8 39.6 74.2 M 50.2 73.5 Q 45 76.8 40.4 74.2" {...SUBTLE_PROPS} />
  </>
);

const SlotRect: React.FC<{ x: number; y: number; w: number; h: number; accent?: boolean }> = ({
  x,
  y,
  w,
  h,
  accent = false,
}) => (
  <rect
    x={x}
    y={y}
    width={w}
    height={h}
    rx={7}
    fill="currentColor"
    fillOpacity={accent ? 0.08 : 0.03}
    stroke="currentColor"
    strokeOpacity={accent ? 0.65 : 0.22}
    strokeWidth={accent ? 1.2 : 1}
  />
);

const SlotLabel: React.FC<{ x: number; y: number; text: string; accent?: boolean }> = ({
  x,
  y,
  text,
  accent = false,
}) => (
  <text
    x={x}
    y={y}
    textAnchor="middle"
    fontFamily="Inter, system-ui, sans-serif"
    fontSize={8.5}
    fontWeight={accent ? 700 : 600}
    letterSpacing="0.06em"
    fill="currentColor"
    opacity={accent ? 0.95 : 0.62}
  >
    {text}
  </text>
);

export const CharacterSheetPresetSvg: React.FC<{
  preset: CharacterSheetSvgPreset;
  expressionsMode?: boolean;
}> = ({ preset, expressionsMode = false }) => {
  const { t } = useI18n();
  if (preset === "basic_4") {
    const bodyScale = 0.87;
    const bodyY = 9;
    const headScale = 1.02;
    const headY = 24;
    return (
      <svg viewBox="0 0 420 156" className="w-full h-auto block" role="img" aria-label={t("images.charSheetSvg.aria4")}>
        <SlotRect x={6} y={6} w={94} h={144} />
        <g transform={`translate(${53 - 40 * bodyScale}, ${bodyY}) scale(${bodyScale})`}>
          <BodyFront />
        </g>
        <SlotLabel x={53} y={142} text={t("images.charSheetSvg.front")} />

        <SlotRect x={108} y={6} w={94} h={144} />
        <g transform={`translate(${155 - 40 * bodyScale}, ${bodyY}) scale(${bodyScale})`}>
          <BodySideLeft />
        </g>
        <SlotLabel x={155} y={142} text={t("images.charSheetSvg.side")} />

        <SlotRect x={210} y={6} w={94} h={144} />
        <g transform={`translate(${257 - 40 * bodyScale}, ${bodyY}) scale(${bodyScale})`}>
          <BodyBack />
        </g>
        <SlotLabel x={257} y={142} text={t("images.charSheetSvg.back")} />

        <SlotRect x={312} y={6} w={102} h={144} accent />
        <g transform={`translate(${363 - 50 * headScale}, ${headY}) scale(${headScale})`}>
          <HeadFront />
        </g>
        <SlotLabel x={363} y={142} text={t("images.charSheetSvg.face")} accent />
      </svg>
    );
  }

  if (preset === "standard_5") {
    const headScale = 0.58;
    const bodyScale = 0.85;
    const bodyY = 11;
    return (
      <svg viewBox="0 0 420 156" className="w-full h-auto block" role="img" aria-label={t("images.charSheetSvg.aria5")}>
        {/* Left column: 2 stacked portraits */}
        <SlotRect x={6} y={6} w={74} h={70} accent />
        <g transform={`translate(${43 - 50 * headScale}, 8) scale(${headScale})`}>
          <HeadFront />
        </g>
        <SlotLabel x={43} y={71} text={t("images.charSheetSvg.fullFront")} accent />

        <SlotRect x={6} y={80} w={74} h={70} accent />
        <g transform={`translate(${43 - 50 * headScale}, 82) scale(${headScale})`}>
          <HeadThreeQuarterLeft />
        </g>
        <SlotLabel x={43} y={145} text="3/4" accent />

        <line
          x1={88}
          y1={14}
          x2={88}
          y2={142}
          stroke="currentColor"
          strokeOpacity={0.22}
          strokeWidth={1}
          strokeDasharray="3 3"
        />

        {/* Right block: 3 full-body panels */}
        <SlotRect x={96} y={6} w={102} h={144} />
        <g transform={`translate(${147 - 40 * bodyScale}, ${bodyY}) scale(${bodyScale})`}>
          <BodyFront />
        </g>
        <SlotLabel x={147} y={142} text={t("images.charSheetSvg.front")} />

        <SlotRect x={204} y={6} w={102} h={144} />
        <g transform={`translate(${255 - 40 * bodyScale}, ${bodyY}) scale(${bodyScale})`}>
          <BodySideLeft />
        </g>
        <SlotLabel x={255} y={142} text={t("images.charSheetSvg.side")} />

        <SlotRect x={312} y={6} w={102} h={144} />
        <g transform={`translate(${363 - 40 * bodyScale}, ${bodyY}) scale(${bodyScale})`}>
          <BodyBack />
        </g>
        <SlotLabel x={363} y={142} text={t("images.charSheetSvg.back")} />
      </svg>
    );
  }

  if (preset === "outfit_4") {
    const bodyScale = 0.92;
    const panels: Array<{ x: number; label: string; clipId: string; icon: React.ReactNode }> = [
      { x: 6, label: t("images.charSheetSvg.front"), clipId: "outfit-crop-0", icon: <BodyFront /> },
      { x: 108, label: "3/4", clipId: "outfit-crop-1", icon: <BodyThreeQuarterLeft /> },
      { x: 210, label: t("images.charSheetSvg.profile"), clipId: "outfit-crop-2", icon: <BodySideLeft /> },
      { x: 312, label: t("images.charSheetSvg.backBody"), clipId: "outfit-crop-3", icon: <BodyBack /> },
    ];
    return (
      <svg viewBox="0 0 420 156" className="w-full h-auto block" role="img" aria-label={t("images.charSheetSvg.ariaOutfit4")}>
        <defs>
          {panels.map((p) => (
            <clipPath key={p.clipId} id={p.clipId}>
              <rect x={p.x + 2} y={24} width={90} height={108} rx={4} />
            </clipPath>
          ))}
        </defs>
        {panels.map((p) => (
          <g key={p.clipId}>
            <SlotRect x={p.x} y={6} w={94} h={144} />
            <line
              x1={p.x + 12}
              y1={24}
              x2={p.x + 82}
              y2={24}
              stroke="currentColor"
              strokeOpacity={0.45}
              strokeWidth={1}
              strokeDasharray="3 2"
            />
            <g clipPath={`url(#${p.clipId})`}>
              <g transform={`translate(${p.x + 47 - 40 * bodyScale}, 0) scale(${bodyScale})`}>
                {p.icon}
              </g>
            </g>
            <SlotLabel x={p.x + 47} y={142} text={p.label} />
          </g>
        ))}
      </svg>
    );
  }

  const cells: Array<{
    x: number;
    y: number;
    idx: string;
    label: string;
    accent?: boolean;
    Icon: React.FC;
  }> = expressionsMode
    ? [
        { x: 6, y: 6, idx: "#1", label: t("images.charSheetSvg.neutral"), accent: true, Icon: HeadFront },
        { x: 144, y: 6, idx: "#2", label: t("images.charSheetSvg.smile"), Icon: HeadSmile },
        { x: 282, y: 6, idx: "#3", label: t("images.charSheetSvg.surprise"), Icon: HeadFront },
        { x: 6, y: 82, idx: "#4", label: t("images.charSheetSvg.anger"), Icon: HeadAngry },
        { x: 144, y: 82, idx: "#5", label: t("images.charSheetSvg.sadness"), Icon: HeadFront },
        { x: 282, y: 82, idx: "#6", label: t("images.charSheetSvg.fear"), Icon: HeadFront },
      ]
    : [
        { x: 6, y: 6, idx: "#1", label: t("images.charSheetSvg.front"), accent: true, Icon: HeadFront },
        { x: 144, y: 6, idx: "#2", label: t("images.charSheetSvg.profile"), Icon: HeadProfile },
        { x: 282, y: 6, idx: "#3", label: t("images.charSheetSvg.threeQRight"), Icon: HeadThreeQuarter },
        { x: 6, y: 82, idx: "#4", label: t("images.charSheetSvg.profile"), Icon: HeadProfileLeft },
        { x: 144, y: 82, idx: "#5", label: t("images.charSheetSvg.threeQLeft"), Icon: HeadThreeQuarterLeft },
        { x: 282, y: 82, idx: "#6", label: t("images.charSheetSvg.backHead"), Icon: HeadBack },
      ];

  const headScale = 0.62;
  return (
    <svg viewBox="0 0 420 156" className="w-full h-auto block" role="img" aria-label={t("images.charSheetSvg.ariaHead6")}>
      {cells.map(({ x, y, idx, label, accent, Icon }) => (
        <g key={idx}>
          <SlotRect x={x} y={y} w={132} h={68} accent={accent} />
          <g transform={`translate(${x + 8}, ${y + 4}) scale(${headScale})`}>
            <Icon />
          </g>
          <text
            x={x + 74}
            y={y + 29}
            fontFamily="JetBrains Mono, monospace"
            fontSize={8}
            fontWeight={600}
            fill="currentColor"
            opacity={0.45}
          >
            {idx}
          </text>
          <text
            x={x + 74}
            y={y + 43}
            fontFamily="Inter, system-ui, sans-serif"
            fontSize={8.5}
            fontWeight={700}
            letterSpacing="0.04em"
            fill="currentColor"
            opacity={accent ? 0.95 : 0.72}
          >
            {label}
          </text>
        </g>
      ))}
    </svg>
  );
};
