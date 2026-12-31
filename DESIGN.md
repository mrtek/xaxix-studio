---
name: XAXiX Studio
description: Darkroom desktop AI generation workbench with surgical #FF9000 amber focus on pure black #000000 and matte graphite #1B1B1B surfaces.
colors:
  amber-signal: "#FF9000"
  amber-hover: "#E07E00"
  amber-pressed: "#CC7300"
  amber-highlight: "#FFB84D"
  obsidian-canvas: "#000000"
  graphite-panel: "#1B1B1B"
  charcoal-field: "#292929"
  hairline-slate: "#363636"
  pure-white: "#FFFFFF"
  muted-ash: "#999999"
  signal-success: "#34D399"
  signal-warning: "#FFCC00"
  signal-danger: "#FF4444"
  danger-surface: "#2A1215"
  signal-info: "#22D3EE"
typography:
  display:
    fontFamily: "-apple-system, BlinkMacSystemFont, \"Segoe UI\", Roboto, \"Helvetica Neue\", Arial, sans-serif"
    fontSize: "1.5rem"
    fontWeight: 900
    lineHeight: 1.2
    letterSpacing: "0.05em"
  headline:
    fontFamily: "-apple-system, BlinkMacSystemFont, \"Segoe UI\", Roboto, \"Helvetica Neue\", Arial, sans-serif"
    fontSize: "1.25rem"
    fontWeight: 700
    lineHeight: 1.3
    letterSpacing: "-0.01em"
  title:
    fontFamily: "-apple-system, BlinkMacSystemFont, \"Segoe UI\", Roboto, \"Helvetica Neue\", Arial, sans-serif"
    fontSize: "0.875rem"
    fontWeight: 700
    lineHeight: 1.4
    letterSpacing: "0.025em"
  body:
    fontFamily: "-apple-system, BlinkMacSystemFont, \"Segoe UI\", Roboto, \"Helvetica Neue\", Arial, sans-serif"
    fontSize: "0.75rem"
    fontWeight: 400
    lineHeight: 1.5
    letterSpacing: "0em"
  label:
    fontFamily: "-apple-system, BlinkMacSystemFont, \"Segoe UI\", Roboto, \"Helvetica Neue\", Arial, sans-serif"
    fontSize: "0.6875rem"
    fontWeight: 700
    lineHeight: 1.2
    letterSpacing: "0.05em"
  mono:
    fontFamily: "ui-monospace, SFMono-Regular, Menlo, Monaco, Consolas, monospace"
    fontSize: "0.75rem"
    fontWeight: 500
    lineHeight: 1.5
    letterSpacing: "0em"
rounded:
  sm: "4px"
  md: "6px"
  lg: "8px"
  xl: "12px"
  full: "9999px"
spacing:
  xs: "4px"
  sm: "8px"
  md: "12px"
  lg: "16px"
  xl: "20px"
components:
  button-primary:
    backgroundColor: "{colors.amber-signal}"
    textColor: "{colors.obsidian-canvas}"
    typography: "{typography.title}"
    rounded: "{rounded.lg}"
    padding: "12px 16px"
  button-primary-hover:
    backgroundColor: "{colors.amber-hover}"
    textColor: "{colors.obsidian-canvas}"
  button-secondary:
    backgroundColor: "{colors.charcoal-field}"
    textColor: "{colors.pure-white}"
    typography: "{typography.body}"
    rounded: "{rounded.lg}"
    padding: "10px 12px"
  input-field:
    backgroundColor: "{colors.charcoal-field}"
    textColor: "{colors.pure-white}"
    typography: "{typography.body}"
    rounded: "{rounded.lg}"
    padding: "8px 12px"
  card-surface:
    backgroundColor: "{colors.graphite-panel}"
    textColor: "{colors.pure-white}"
    rounded: "{rounded.xl}"
    padding: "16px"
  nav-item-active:
    backgroundColor: "{colors.amber-signal}"
    textColor: "{colors.obsidian-canvas}"
    typography: "{typography.body}"
    rounded: "{rounded.lg}"
    padding: "10px 12px"
  chip-telemetry:
    backgroundColor: "{colors.charcoal-field}"
    textColor: "{colors.pure-white}"
    typography: "{typography.label}"
    rounded: "{rounded.md}"
    padding: "4px 10px"
    height: "26px"
---

# Design System: XAXiX Studio

## Overview

**Creative North Star: "Darkroom Studio Deck (Тёмная монтажная аппаратная)"**

XAXiX Studio is a high-contrast desktop workstation built for sustained image, character-sheet, and video synthesis. Like a grading suite, interface chrome recedes into pure obsidian black (`obsidian-canvas`) and matte graphite instrument panels (`graphite-panel`), reserving signal amber (`amber-signal`) strictly for active navigation, live telemetry, and primary execution triggers.

Operating in **Operate** mode inside a fixed desktop window, the workspace favors instant scanability, resizable split panes, and fast cross-tab handoffs over ornament. Light themes, SaaS glassmorphism, multi-hue neon gradients, and exposed ComfyUI node wiring are explicitly rejected.

**Key Characteristics:**
- **True Black Canvas:** Artwork, character sheets, and video previews sit on pure black so highlights and skin tones remain color-accurate.
- **Surgical Amber Discipline:** Signal amber flags active state and primary triggers; idle controls remain neutral charcoal and graphite.
- **Tonal Layering + 1px Hairlines:** Three matte surface steps separated by crisp `1px` borders replace ambient shadow clutter.
- **Persistent Resizable Workbench:** Sidebar, prompt deck, and bottom console resize via edge handles and persist per workspace.

## Colors

A calibrated darkroom palette pairing deep neutral surfaces with one authoritative signal amber and concise telemetry states.

### Primary
- **Amber Signal** (`amber-signal`): Brand accent for active sidebar routes, the `Studio` wordmark pill, active tabs, prompt refinement triggers, sampler telemetry, and generation CTAs. Hover uses **Amber Hover** (`amber-hover`), active press uses **Amber Pressed** (`amber-pressed`), and primary CTA borders use **Amber Highlight** (`amber-highlight`).

### Neutral
- **Obsidian Canvas** (`obsidian-canvas`): App shell background, right-hand generation preview stage, expanded log surface, and bold text inside amber buttons.
- **Graphite Panel** (`graphite-panel`): Matte surface for the `56px` header, sidebar, constructor cards, modals, and collapsed console bar.
- **Charcoal Field** (`charcoal-field`): Recessed fill for textareas, secondary buttons, hardware chips, and unselected tab tracks.
- **Hairline Slate** (`hairline-slate`): Universal `1px` border and divider tone across panels, cards, inputs, and scrollbars.
- **Pure White** (`pure-white`): Headings, prompt copy, active metric values, and the `XAXiX` wordmark.
- **Muted Ash** (`muted-ash`): Secondary labels, placeholders, read-only RU translations, timestamps, and idle nav items.

### Semantic Status
- **Signal Success** (`signal-success`): Running ComfyUI state, ready LLM status, completed ticks, and VRAM freed confirmations.
- **Signal Warning** (`signal-warning`): Engine startup state, missing optional models, and console warnings.
- **Signal Danger** (`signal-danger`) & **Danger Surface** (`danger-surface`): Engine errors, failed uploads, and inline alert banners.
- **Signal Info** (`signal-info`): Download log entries and idle LLM standby state.

### Named Rules
**The 10% Signal Amber Rule.** Signal amber covers at most ~10% of any studio screen so interactive hierarchy stays unmistakable.
**The Black-on-Amber Contrast Rule.** Text and icons on solid `amber-signal` fills are strictly bold black (`obsidian-canvas`) — never white.
**The Single Canonical Amber Rule.** `#FF9000` (`amber-signal` in `tailwind.config.js`) is the single normative amber token; legacy `#FFA31A` rules are superseded.

## Typography

**Display Font:** Native OS geometric sans (`-apple-system, BlinkMacSystemFont, "Segoe UI", Roboto, "Helvetica Neue", Arial, sans-serif`)
**Body Font:** Native OS sans stack (`-apple-system, BlinkMacSystemFont, "Segoe UI", Roboto, "Helvetica Neue", Arial, sans-serif`)
**Label/Mono Font:** System monospace stack (`ui-monospace, SFMono-Regular, Menlo, Monaco, Consolas, monospace`)

**Character:** Crisp, high-contrast system typography engineered for dense Russian labels, bilingual English prompt editing, and stable telemetry with zero font-loading delay.

### Hierarchy
- **Display** (`900`, `1.5rem`, `1.2`, `0.05em`): Header `XAXiX Studio` wordmark lockup only.
- **Headline** (`700`, `1.25rem`, `1.3`, `-0.01em`): Setup wizard headings and modal titles.
- **Title** (`700`, `0.875rem`, `1.4`, `0.025em`): Primary CTA button text and card headers.
- **Body** (`400–600`, `0.75rem–0.875rem`, `1.5`, `0em`): Prompt textareas, sidebar routes, helper text, and secondary buttons.
- **Label** (`700`, `0.6875rem`, `1.2`, `0.05em`, uppercase): Micro-headers, `26px` hardware tiles, and console badges.

### Named Rules
**The Telemetry Monospace Rule.** Live hardware readouts, seeds, pixel sizes, timestamps, and editable English prompt fields render in monospace (`mono`) so 2-second polling never shifts layout.

## Layout

XAXiX Studio locks to a desktop shell (`100vh`, `overflow: hidden` on `body`, default `1440×900`, minimum `1024×700`) with four deterministic regions:

1. **Instrument Header (`56px` fixed):** Brand lockup and live `CPU`, `RAM`, `GPU`, `VRAM`, `Temp` tiles + `Сброс VRAM` on the left; GPU chip, drive badge, engine status pills, and Wizard button on the right.
2. **Resizable Sidebar (`224px` default, `160px–360px`):** Six main routes (`Изображения`, `Видео`, `Режиссёр / Клипы`, `Галерея`, `Менеджер LoRA`, `Настройки`), Wizard switcher, GPU summary, and version label; `6px` right-edge resize handle.
3. **Studio Workspace (`flex-1`):** Left **Prompt Deck** (`460px` default, `320px–760px`) with resizable prompt boxes (`72px–420px`), LoRA chips, primary CTA, and compact toggles; right **Canvas Stage** (`obsidian-canvas`, `20px` padding) with mode constructors (including side-by-side Before/After in Image Edit), preview, and session thumbnails.
4. **Collapsible Bottom Console (`32px` bar / `120px–560px` drawer):** Engine dots, quick restart & `Отчёт для ИИ` controls, and scrollable monospace execution stream.

### Named Rules
**The Persistent Split-Pane Rule.** Resized panel widths and heights save to `localStorage` via `6px` border drag handles that highlight in `amber-signal` when hovered or dragged.

## Elevation & Depth

Depth comes from **tonal surface stepping (`obsidian-canvas` → `graphite-panel` → `charcoal-field`) and `1px` `hairline-slate` borders**. Cards, inputs, and secondary buttons sit flat at rest.

### Shadow Vocabulary
- **Primary Action Glow** (`box-shadow: 0 0 20px rgba(255, 144, 0, 0.35)`): Applied solely to the primary generation CTA button.
- **Floating Overlay Depth** (`box-shadow: 0 25px 50px -12px rgba(0, 0, 0, 0.85)`): Applied to translation popovers, pickers, and lightboxes.

### Named Rules
**The Flat-By-Default Rule.** Standard panels, hardware tiles, cards, and secondary controls carry zero drop shadows at rest.
**The Singular Amber Glow Rule.** At most one primary execution button in any active view may emit an outer amber glow.

## Shapes

Rectilinear corners use a strict four-step scale (`4px / 6px / 8px / 12px`) with `1px` borders:
- **`4px` (`sm`):** Micro-tags (`NVFP4`, `SAMPLER`, `ERROR`).
- **`6px` (`md`):** `26px` header telemetry tiles, `Studio` pill, engine toggles, and console pills.
- **`8px` (`lg`):** Primary/secondary buttons, sidebar items, textareas, and aspect toggles.
- **`12px` (`xl`):** Constructor cards, preset tiles, dropzones, alert banners, modals, and preview frames.
- **`9999px` (`full`):** Status indicator dots and progress bars.

Custom desktop scrollbars use a `6px` `graphite-panel` track with a `3px`-rounded `hairline-slate` thumb turning `amber-signal` on hover.

## Components

### Buttons
- **Shape:** Rectilinear (`8px` radius).
- **Primary:** Solid `amber-signal` fill, bold `obsidian-canvas` label, `1px` `amber-highlight` stroke, and singular amber glow (`12px 16px` padding); `amber-hover` on hover, `60%` opacity when busy.
- **Secondary:** Recessed `charcoal-field`, white label, `1px` `hairline-slate` border (`10px 12px` padding).

### Chips & Telemetry Badges
- **Header `MeterTile`:** Fixed `26px` height, `6px` radius, `charcoal-field` base, proportional `amber-signal` (`70%` opacity) fill behind white tabular text.

### Cards / Containers
- **Style:** `12px` radius, `graphite-panel` fill, `1px` `hairline-slate` border, `12px–16px` padding; selected preset cards apply subtle `10%` amber tint + `1px` `amber-signal` border.

### Inputs / Fields
- **Style:** Recessed `charcoal-field`, `8px` radius, `1px` `hairline-slate` border, `muted-ash` placeholders, vertical resize on prompts; focus shifts border crisply to `amber-signal`.

### Navigation
- **Sidebar & Mode Tabs:** `#1B1B1B` rail with solid `amber-signal` active pill (`#000000` bold); workspace bar groups `#000000` realm switches (`Изображения` / `Видео`), `#FF9000`-underlined workflow tabs, and Engine switcher (`Базовый Krea 2` vs `Режим Moody`).

### Signature Component: Collapsible Log Console
- Anchored `<footer>` (`32px` collapsed bar, `120–560px` drawer) streaming color-coded monospace logs across `INFO`, `SAMPLER`, `WARN`, `ERROR`, and `DOWNLOAD`.

## Do's and Don'ts

### Do:
- **Do** frame generated images, edits, and videos on pure black (`obsidian-canvas`) to preserve visual color accuracy.
- **Do** render bold `#000000` text on all solid `#FF9000` fills (**The Black-on-Amber Contrast Rule**).
- **Do** express all controls in photography, framing, and character concepts — never ComfyUI node or tensor jargon.
- **Do** reserve amber shadow glow exclusively for the primary execution trigger (**The Singular Amber Glow Rule**).
- **Do** preserve `1px` `hairline-slate` hairlines and `6px` drag resize handles across the desktop grid.

### Don't:
- **Don't** introduce light surfaces, blurred glassmorphism cards, or cool blue/purple SaaS gradients.
- **Don't** use `#FFA31A` in new components or CSS; standardize accent tokens on `#FF9000` (**The Single Canonical Amber Rule**).
- **Don't** flood secondary controls or inactive cards with orange — enforce **The 10% Signal Amber Rule**.
- **Don't** enable page-level `body` scrolling; constrain overflow inside inner columns and the console drawer.
