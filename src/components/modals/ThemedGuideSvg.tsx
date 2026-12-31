import React, { useEffect, useId, useMemo, useState } from "react";
import { useI18n } from "../../i18n";

interface ThemedGuideSvgProps {
  src: string;
  alt: string;
  className?: string;
  fallback?: React.ReactNode;
}

const rawSvgCache = new Map<string, string>();

/**
 * Rewrites hardcoded dark/orange studio chrome colors in legacy guide SVGs
 * to XAXiX Studio semantic CSS variables so all 31 guide SVGs dynamically
 * follow all 6 UI themes (dark & light) in real time.
 */
function applyStudioThemeVars(svgMarkup: string, idPrefix: string): string {
  // Strip XML declaration if present
  let out = svgMarkup.replace(/<\?xml[\s\S]*?\?>\s*/i, "").trim();

  // Only rewrite hardcoded palette if the SVG isn't already using --brand-accent
  if (!out.includes("--brand-accent")) {
    // 1. Orange / amber accent gradients & fills -> dynamic theme accent
    out = out
      .replace(/rgba\(\s*255\s*,\s*(?:163|144)\s*,\s*(?:26|0)\s*,\s*([0-9.]+)\s*\)/gi, "rgb(var(--brand-accent) / $1)")
      .replace(/#FFB84D/gi, "rgb(var(--brand-accent))")
      .replace(/#FFA31A/gi, "rgb(var(--brand-accent))")
      .replace(/#FF9000/gi, "rgb(var(--brand-accent))")
      .replace(/#E67E00/gi, "rgb(var(--brand-accent-hover))")
      .replace(/#FF6B00/gi, "rgb(var(--brand-accent-hover))");

    // 2. Dark text inside accent buttons/pills (e.g. fill="#0A0A0A" or "#000000" on <text>) -> --brand-on-accent
    out = out.replace(
      /(<text\b[^>]*\bfill=")#(?:0A0A0A|000000|111111)(")/gi,
      "$1var(--brand-on-accent)$2"
    );

    // 3. White / light UI text -> --brand-fg (adapts cleanly to light themes too!)
    out = out.replace(
      /(<text\b[^>]*\bfill=")#(?:FFFFFF|F3F4F6|E5E7EB)(")/gi,
      "$1var(--brand-fg)$2"
    );

    // 4. Muted labels -> --brand-muted
    out = out.replace(
      /(fill|stroke)="#(?:9CA3AF|999999|888888|A1A1AA|737373)"/gi,
      "$1=\"rgb(var(--brand-muted))\""
    );

    // 5. Outer canvas & dark chrome surfaces -> --brand-black / --brand-card / --brand-input / --brand-border
    out = out
      .replace(/(fill|stop-color)="#(?:0A0A0A|0B0B0B|0D0D0D)"/gi, '$1="rgb(var(--brand-black))"')
      .replace(/(fill|stop-color)="#(?:121212|141414|151515|161616|181818|1A1A1A|1B1B1B)"/gi, '$1="rgb(var(--brand-card))"')
      .replace(/(fill|stop-color)="#(?:1F1F1F|202020|222222|242424|262626|292929)"/gi, '$1="rgb(var(--brand-input))"')
      .replace(/stroke="#(?:242424|262626|2A2A2A|2E2E2E|333333|363636|3A3A3A)"/gi, 'stroke="rgb(var(--brand-border))"');
  }

  // Scope defs IDs so multiple SVGs or transitions never collide
  const ids = new Set<string>();
  out.replace(/\bid="([^"]+)"/g, (_, id: string) => {
    ids.add(id);
    return _;
  });
  for (const id of ids) {
    const safe = `${idPrefix}_${id}`;
    const escaped = id.replace(/[.*+?^${}()|[\]\\]/g, "\\$&");
    out = out.replace(new RegExp(`\\bid="${escaped}"`, "g"), `id="${safe}"`);
    out = out.replace(new RegExp(`url\\(#${escaped}\\)`, "g"), `url(#${safe})`);
    out = out.replace(new RegExp(`href="#${escaped}"`, "g"), `href="#${safe}"`);
  }

  // Ensure responsive full-container sizing on the root <svg> tag
  out = out.replace(
    /<svg\b([^>]*)>/i,
    (_match, attrs: string) => {
      const cleaned = attrs
        .replace(/\bwidth="[^"]*"/gi, "")
        .replace(/\bheight="[^"]*"/gi, "")
        .replace(/\bclass="[^"]*"/gi, "");
      return `<svg${cleaned} class="w-full h-full block" preserveAspectRatio="xMidYMid meet">`;
    }
  );

  return out;
}

export const ThemedGuideSvg: React.FC<ThemedGuideSvgProps> = ({
  src,
  alt,
  className = "",
  fallback = null,
}) => {
  const { isEn } = useI18n();
  const reactId = useId().replace(/[^a-zA-Z0-9_-]/g, "");
  const effectiveSrc =
    isEn && src.startsWith("/guides/") && !src.startsWith("/guides/en/")
      ? `/guides/en/${src.slice("/guides/".length)}`
      : src;
  const [rawSvg, setRawSvg] = useState<string | null>(
    () => rawSvgCache.get(effectiveSrc) ?? rawSvgCache.get(src) ?? null
  );
  const [failed, setFailed] = useState(false);

  useEffect(() => {
    let cancelled = false;
    setFailed(false);

    if (!src.toLowerCase().endsWith(".svg")) {
      setRawSvg(null);
      return;
    }

    const loadSvg = async (url: string): Promise<string> => {
      const cached = rawSvgCache.get(url);
      if (cached) return cached;
      const res = await fetch(url);
      if (!res.ok) throw new Error(`HTTP ${res.status}`);
      const text = await res.text();
      if (!text.includes("<svg")) throw new Error("Not an SVG");
      rawSvgCache.set(url, text);
      return text;
    };

    loadSvg(effectiveSrc)
      .catch(() => (effectiveSrc !== src ? loadSvg(src) : Promise.reject(new Error("Missing"))))
      .then((text) => {
        if (!cancelled) setRawSvg(text);
      })
      .catch(() => {
        if (!cancelled) {
          setRawSvg(null);
          setFailed(true);
        }
      });

    return () => {
      cancelled = true;
    };
  }, [src, effectiveSrc]);

  const themedMarkup = useMemo(() => {
    if (!rawSvg) return null;
    return applyStudioThemeVars(rawSvg, `g_${reactId}`);
  }, [rawSvg, reactId]);

  if (!src.toLowerCase().endsWith(".svg")) {
    return (
      <img
        src={src}
        alt={alt}
        className={`w-full h-full object-cover ${className}`}
      />
    );
  }

  if (failed) {
    return <>{fallback}</>;
  }

  if (!themedMarkup) {
    return (
      <div
        role="img"
        aria-label={alt}
        className={`w-full h-full bg-brand-black/60 animate-pulse ${className}`}
      />
    );
  }

  return (
    <div
      role="img"
      aria-label={alt}
      className={`w-full h-full ${className}`}
      dangerouslySetInnerHTML={{ __html: themedMarkup }}
    />
  );
};
