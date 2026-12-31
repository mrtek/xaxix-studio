import React, { useId } from "react";

export interface BrandLogoIconProps {
  className?: string;
}

/**
 * Inline SVG brand logo supporting dynamic CSS theme variables:
 * --logo-bg, --logo-border, --logo-accent, --logo-fg
 */
export const BrandLogoIcon: React.FC<BrandLogoIconProps> = ({ className = "w-9 h-9" }) => {
  const maskId = useId();

  return (
    <svg
      xmlns="http://www.w3.org/2000/svg"
      viewBox="0 0 512 512"
      className={className}
      aria-hidden="true"
    >
      <defs>
        <mask id={maskId}>
          <rect width="512" height="512" fill="white" />
          <path
            d="M 204 184 Q 204 164 221 174.6 L 335 245.4 Q 352 256 335 266.6 L 221 337.4 Q 204 348 204 328 Z"
            fill="black"
            stroke="black"
            strokeWidth={28}
            strokeLinejoin="round"
          />
        </mask>
      </defs>

      <rect
        x={44}
        y={44}
        width={424}
        height={424}
        rx={92}
        ry={92}
        style={{
          fill: "var(--logo-bg, #1C1D21)",
          stroke: "var(--logo-border, #54565B)",
        }}
        strokeWidth={7}
      />

      <g mask={`url(#${maskId})`}>
        <line
          x1={168}
          y1={168}
          x2={256}
          y2={256}
          style={{ stroke: "var(--logo-fg, #FFFFFF)" }}
          strokeWidth={26}
          strokeLinecap="butt"
        />
        <line
          x1={344}
          y1={344}
          x2={256}
          y2={256}
          style={{ stroke: "var(--logo-fg, #FFFFFF)" }}
          strokeWidth={26}
          strokeLinecap="butt"
        />
        <line
          x1={344}
          y1={168}
          x2={256}
          y2={256}
          style={{ stroke: "var(--logo-accent, #FF9500)" }}
          strokeWidth={26}
          strokeLinecap="butt"
        />
        <line
          x1={168}
          y1={344}
          x2={256}
          y2={256}
          style={{ stroke: "var(--logo-accent, #FF9500)" }}
          strokeWidth={26}
          strokeLinecap="butt"
        />
      </g>

      <circle
        cx={140}
        cy={140}
        r={39}
        fill="none"
        style={{ stroke: "var(--logo-fg, #FFFFFF)" }}
        strokeWidth={9}
      />
      <circle cx={140} cy={140} r={21} style={{ fill: "var(--logo-fg, #FFFFFF)" }} />

      <circle
        cx={372}
        cy={372}
        r={39}
        fill="none"
        style={{ stroke: "var(--logo-fg, #FFFFFF)" }}
        strokeWidth={9}
      />
      <circle cx={372} cy={372} r={21} style={{ fill: "var(--logo-fg, #FFFFFF)" }} />

      <circle
        cx={372}
        cy={140}
        r={39}
        fill="none"
        style={{ stroke: "var(--logo-accent, #FF9500)" }}
        strokeWidth={9}
      />
      <circle cx={372} cy={140} r={21} style={{ fill: "var(--logo-accent, #FF9500)" }} />

      <circle
        cx={140}
        cy={372}
        r={39}
        fill="none"
        style={{ stroke: "var(--logo-accent, #FF9500)" }}
        strokeWidth={9}
      />
      <circle cx={140} cy={372} r={21} style={{ fill: "var(--logo-accent, #FF9500)" }} />

      <path
        style={{ fill: "var(--logo-accent, #FF9500)" }}
        d="M 204 184 Q 204 164 221 174.6 L 335 245.4 Q 352 256 335 266.6 L 221 337.4 Q 204 348 204 328 Z"
      />

      <path
        style={{ fill: "var(--logo-fg, #FFFFFF)" }}
        d="M 244 203
           C 254 222 232 238 224 256
           C 217 273 226 295 245 303
           C 237 290 241 271 251 259
           C 251 271 258 279 262 283
           C 264 279 265 276 266 274
           C 271 282 271 293 266 301
           C 283 295 291 277 286 258
           C 283 247 278 240 273 235
           C 273 245 270 252 266 255
           C 268 232 261 212 244 203 Z"
      />
    </svg>
  );
};
