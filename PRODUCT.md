# Product

<!-- impeccable:product-schema 1 -->

## Platform

web

## Users

Primary users are solo digital creators, concept artists, illustrators, and AI video makers running local desktop workstations (`NVIDIA RTX 20xx+` or `AMD` GPUs with `>= 8 GB VRAM`). They work directly on their own hardware in an offline studio environment, seeking uncensored photo, character-sheet, and multi-scene video workflows without recurring cloud fees, external moderation filters, or node-graph setup overhead. Currently focused on Russian-language desktop creators on Windows, with planned expansion to cross-platform builds (`Linux`, `macOS`) and bilingual UI (`RU / EN`).

## Product Purpose

**XAXiX Studio** makes local generative AI image and video production approachable in a single self-contained desktop studio. It replaces manual ComfyUI graph wiring, dependency hunting, and terminal management with:

1. Automated hardware/storage detection and a 1-click installer into one unified workspace folder (e.g., `G:\XAXiX_Workspace`).
2. Unified creative workflows across **Изображения** (Text-to-Image, Reference-to-Image, Image Edit / Inpaint, Frame-by-Frame Character Sheet), **Видео** (MiniMax H3 T2V, I2V, First & Last Frame, Reference-to-Video), and **Режиссёр / Клипы** (multi-scene music/video storyboarding with FFmpeg assembly).
3. An integrated local VLM/LLM agent (`llama.cpp` with abliterated multimodal models and task-specific `SKILL.md` skills) that translates Russian prompts to English, refines prompt craft, suggests LoRAs, and automatically unloads from VRAM before image/video synthesis starts.

Success means a creator can go from hardware detection to predictable, repeatable, uncensored character and video outputs inside one workspace with clear feedback and zero exposed diffusion internals.

## Positioning

A fully offline, single-folder desktop creative studio backed by headless ComfyUI (`Krea 2`, `Moody V8.0`, `FLUX.2 klein`, `MiniMax H3`) and local abliterated `llama.cpp` + FFmpeg, engineered to give artists zero-jargon controls and deterministic multi-angle character & video workflows that cloud tools censor or charge per render for.

## Operating Context

- **Desktop Runtime:** Built with Tauri v2 (Rust backend) + React 18 / TypeScript / Tailwind CSS UI inside a fixed desktop window (`1440×900` default, `1024×700` minimum viewport, `overflow: hidden` shell; Windows primary today, Linux/macOS planned).
- **Zero Terminal Exposure:** Background engines (`ComfyUI` on `127.0.0.1:8188`, `llama.cpp` on `127.0.0.1:8189`, `FFmpeg`/`FFprobe`) spawn hidden (`CREATE_NO_WINDOW`) and terminate reliably with the host window.
- **Core Studio Surfaces:** Setup Wizard (`WizardScreen`), Two-Column Studio Workspace (`StudioWorkspace` + `PromptSection` + `GenerationResultPreview` / `MaskCanvas` / `CharacterSheetSection`), Multi-Scene Director (`DirectorWorkspace`), Asset Library (`GalleryView`), LoRA Manager (`LoraCatalogView`), Settings (`SettingsView`), and Collapsible Bottom Console (`LogConsole` + `DiagnosticModal`).
- **Session Rituals:** Describe scene in plain Russian or attach visual references → optionally enhance with local AI (`Улучшить промпт`) + inspect read-only Russian back-translation → send to queue → review live hardware telemetry (`CPU`, `RAM`, `GPU`, `VRAM`, `Temp`) and collapsible execution logs → send generated frames onward across Image Edit, Character Sheet, I2V, Ref2VA, or Director.

## Capabilities and Constraints

- **Hardware Floor:** Requires NVIDIA RTX 20xx+ or AMD GPU with `>= 8 GB VRAM`; presets scale model quantization (`nvfp4`, `Q8_0`, `Q6_K`, `Q4_K`, `fp8`) and offload policies automatically.
- **Strict Uncensored Mandate:** All bundled LLM, image, and video models remain abliterated/uncensored without safety stop-words or content blocks.
- **Strict VRAM Discipline:** `llama.cpp` server automatically stops and frees VRAM immediately before queueing ComfyUI generations; a one-click `Сброс VRAM` control sits in the header.
- **Zero Node-Graph Jargon:** UI controls must avoid exposing raw latent, VAE, ComfyUI node-graph, or low-level sampler internals to primary creative controls.
- **Planned Scope (Not Yet Implemented):** Cross-platform desktop installers/process management (`Linux` / `macOS`) and user-selectable interface localization (`RU / EN` beyond prompt translation) are planned product goals with implementation timelines currently undecided.

## Brand Commitments

- **Name & Wordmark:** **`XAXiX Studio`** — uppercase `XAXiX` in `#FFFFFF` paired with a rounded `#FF9000` badge holding bold `#000000` `Studio`.
- **Signature Visual Identity:** High-contrast darkroom studio palette anchored on `#000000` (obsidian canvas), `#1B1B1B` (matte instrument panels), `#292929` (inputs/chips), `#363636` (1px hairline borders), and `#FF9000` (signal amber CTA & active indicators).
- **Release & Changelog Discipline:** Every NSIS release installer increments `package.json`, `src-tauri/Cargo.toml`, `src-tauri/tauri.conf.json`, `CHANGELOG.md`, and `DEVLOG.md` synchronously.

## Evidence on Hand

- Frontend implementation: [src/App.tsx](file:///g:/Coding/XAXiX_Studio/src/App.tsx), [src/components/](file:///g:/Coding/XAXiX_Studio/src/components), [tailwind.config.js](file:///g:/Coding/XAXiX_Studio/tailwind.config.js), [src/index.css](file:///g:/Coding/XAXiX_Studio/src/index.css).
- Rust desktop core & workflow builders: [src-tauri/src/](file:///g:/Coding/XAXiX_Studio/src-tauri/src).
- Project context & UI rules: [GEMINI.md](file:///g:/Coding/XAXiX_Studio/GEMINI.md), [.agents/rules/02-ui-design.md](file:///g:/Coding/XAXiX_Studio/.agents/rules/02-ui-design.md).
- Release history & architecture log: [CHANGELOG.md](file:///g:/Coding/XAXiX_Studio/CHANGELOG.md), [DEVLOG.md](file:///g:/Coding/XAXiX_Studio/DEVLOG.md).

## Product Principles

1. **Creator Concepts, Never Graph Wiring:** Express capabilities in photography, framing, character identity, and motion terms — never raw graph plumbing.
2. **One Folder, One Hardware Truth:** Detect GPU, VRAM, and disk throughput automatically; organize all models, workflows, and outputs inside one predictable workspace root.
3. **Predictable VRAM Stewardship:** Explicitly coordinate `llama.cpp` and `ComfyUI` lifetimes so creative sessions never crash or thrash silently out of memory.
4. **Cross-Mode Creative Continuity:** Any generated portrait, edit, or final video frame can become the next stage's reference input in one click.

## Accessibility & Inclusion

- High-contrast dark surfaces (`#FFFFFF` / `#999999` on `#000000` / `#1B1B1B`, and `#000000` on `#FF9000`) reduce eye strain during extended studio sessions.
- Status banners and generation errors use explicit semantic alerts (`role="alert"`) and concise action recovery options (e.g., direct ComfyUI submission fallback when `llama.cpp` fails, `Ctrl+Z` recovery on cleared textareas).
- Full WCAG AA keyboard traversal, focus-visible ring consistency across all custom controls, and multi-language (`RU / EN`) UI accessibility are planned alongside cross-platform (`Linux` / `macOS`) parity.
