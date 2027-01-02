<div align="center">

# XAXiX Studio

**Local Desktop Studio for AI Image & Video Generation**

[![Version](https://img.shields.io/badge/version-0.1.52--beta-FFA31A?style=flat-square)](CHANGELOG.md)
[![Platform](https://img.shields.io/badge/platform-Windows%2010%2F11%20x64-1B1B1B?style=flat-square)](#system-requirements)
[![Stack](https://img.shields.io/badge/stack-Tauri%202%20%2B%20Rust%20%2B%20React-1B1B1B?style=flat-square)](#building-from-source)
[![License](https://img.shields.io/badge/license-Open%20Source%20%2B%20RAIL-1B1B1B?style=flat-square)](LICENSE)
[![Telegram](https://img.shields.io/badge/Telegram-Channel-2CA5E0?logo=telegram&logoColor=white)](https://t.me/xaxix_studio)

**English** | [Русский](README_RU.md)

</div>

---

**XAXiX Studio** is a local, offline-capable Windows desktop studio for generating and editing AI images and videos without cloud subscriptions or node-graph setup. Built on **Tauri 2 (Rust)** and **React**, it automatically detects your GPU, VRAM, RAM, and fastest drives, installs the required backends (`ComfyUI`, `llama.cpp`, `whisper.cpp`, models, and LoRAs) into a single workspace folder, and provides a clean creator-focused interface with full **English + Russian** localization.

## Trust & Privacy

- **Fully Open Source for Audit:** The complete source code of the XAXiX Studio desktop shell and build scripts is open for inspection and independent security review.
- **Zero Telemetry & Zero Hidden Traffic:** No analytics, crash reporters, miners, tracking beacons, or background phone-home connections.
- **User-Initiated Network Only:** Outbound network requests occur **exclusively** when you explicitly trigger a download (models, LoRAs, custom nodes, or backend components). See [SECURITY.md](SECURITY.md) for the exact list of external domains.
- **Local Execution:** Image generation, video generation, voice transcription, and the built-in AI assistant run entirely on your machine.
- **Verifiable Releases:** Prebuilt `.exe` installers are published alongside `SHA-256` checksums so you can verify file integrity before installation.

## Key Features

- **Photo Generation & Editing:** Unified studio supporting `Text-to-Image`, `Reference-to-Image`, `Image Edit / Inpainting / Outpainting`, and `Character Sheet` workflows across multiple engines:
  - `FLUX.2 Klein 9B` (with optional `Consistency V2` face-preservation adapter)
  - `Qwen-Image-2.1` (including native transparent background output `PNG α`)
  - `Ideogram 4.6` (typography, design, and structured editing)
  - `MOSS` (high-detail stylistic and photorealistic workflows)
- **Video Generation (`MiniMax H3`):** `Text-to-Video`, `Image-to-Video`, `First & Last Frame-to-Video`, and `Reference-to-Video` with synchronized stereo audio (`32 kHz`), draft mode, and `2x` upscaling options (`SeedVR2`, `RTX VSR`).
- **Director & Music Video Studio:** Multi-scene storyboard workspace for planning mini-films and music videos — script generation, casting, reference consistency, shot-by-shot rendering, and export.
- **Character Sheet:** Dedicated multi-view character turnaround generator for consistent faces, outfits, and studio lighting across photo and video scenes.
- **13 Smart Presets:** One-click image processing workflows (such as `Art → Photo`, background removal to transparent `PNG`, outfit change, restoration, and more) with automatic model and parameter selection.
- **Watermark / Signature Editor:** Built-in editor (`Settings → Signature`) supporting text, transparent `PNG` logo, and logo+text signatures, drag-and-drop placement across all 8 aspect ratios, a signature mini-library, transparent logo generation via `Qwen-Image-2.1`, and non-destructive `_signed` exports in the Gallery.
- **Local AI Assistant (`Qwen3.5` + `Whisper`):** Built-in read-only assistant powered by your local `Qwen3.5` LLM/VLM with image attachments (`Ctrl+V` / drag-and-drop), local **`Whisper large-v3-turbo`** voice input with adaptive silence detection, one-click Action Cards, studio log diagnostics, and automatic/manual VRAM unloading.
- **Component Manager & Hardware Profiles:** One-click installation wizard and component manager with automatic VRAM profiles for **NVIDIA** (CUDA / NVFP4 / INT8 / GGUF) and **AMD Radeon** (ROCm) GPUs.

## Interface Screenshots

| Photo Studio (`Txt2Img`) | Smart Presets |
| :---: | :---: |
| ![Photo Studio](docs/screenshots/en/01_photo_studio.png) | ![Smart Presets](docs/screenshots/en/02_smart_presets.png) |

| Video Studio (`MiniMax H3`) | Director / Music Video Studio |
| :---: | :---: |
| ![Video Studio](docs/screenshots/en/03_video_studio.png) | ![Director Studio](docs/screenshots/en/04_director.png) |

| Local AI Assistant (`Qwen3.5` + `Whisper`) | Watermark / Signature Editor |
| :---: | :---: |
| ![AI Assistant](docs/screenshots/en/05_assistant.png) | ![Watermark Editor](docs/screenshots/en/06_watermark.png) |

<div align="center">

| Setup Wizard & Component Manager |
| :---: |
| ![Setup Wizard](docs/screenshots/en/07_wizard.png) |

</div>

## System Requirements

| Component | Minimum | Recommended |
| :--- | :--- | :--- |
| **OS** | Windows 10 (x64, 21H2+) | Windows 11 (x64) |
| **GPU** | NVIDIA RTX 20xx+ or AMD Radeon RX 7000/9000 (ROCm) | NVIDIA RTX 30xx/40xx/50xx (16 GB+ VRAM) |
| **VRAM** | 8 GB | 16 GB+ |
| **RAM** | 16 GB | 32 GB+ |
| **Storage** | SSD with 50+ GB free (more for video & optional models) | NVMe SSD with 150+ GB free |

## Quick Start

### Option 1: Install the Prebuilt `.exe` Installer

1. Download the latest `XAXiX Studio` NSIS installer (`.exe`) and its `SHA-256` checksum from the Releases page.
2. Verify the installer hash (PowerShell):
   ```powershell
   Get-FileHash .\XAXiX_Studio_v0.1.52_beta.exe -Algorithm SHA256
   ```
3. Run the installer (per-user install, supports English and Russian).
4. Launch **XAXiX Studio**, choose the recommended workspace folder (e.g. `G:\XAXiX_Workspace\`), and click to install the core backends and models for your GPU profile.
5. **Updates:** built-in GitHub Releases checker (**Settings → General → Updates**, with optional `Pre-release` notifications and `SHA256SUMS.txt` verification before launching the installer).

### Option 2: Building from Source

**Prerequisites:** Node.js 18+, Rust toolchain (`rustup`), Visual Studio C++ Build Tools (MSVC), and WebView2 Runtime.

```bash
git clone https://github.com/mrtek/xaxix-studio.git
cd xaxix-studio

npm install
npm run build
npm run tauri build
```

Useful validation scripts:

```bash
npm run check:i18n          # Verify RU/EN translation keys
npm run check:assistant-kb  # Validate built-in assistant knowledge base
```

### 💬 Community & Updates
* **User Manual:** [English (PDF)](docs/XAXiX_Studio_Manual_EN.pdf) · [Русский (PDF)](docs/XAXiX_Studio_Manual_RU.pdf)
* **Telegram Channel:** [t.me/xaxix_studio](https://t.me/xaxix_studio) — releases, dev updates, and community feedback.
* **Bug Reports & Ideas:** [GitHub Issues](https://github.com/mrtek/xaxix-studio/issues)

## Support the Project

XAXiX Studio is free, local-first software with no subscriptions, ads, or cloud lock-in. If you find it useful and would like to support ongoing development, documentation, and hardware testing, voluntary contributions are appreciated:

- **[Support XAXiX Studio → DONATE.md](DONATE.md)** (`USDT TRC-20`, `TON / USDT TON`, `CloudTips (Russia)`)

## License, Responsible AI & Third-Party Models

- **Source Code License:** The XAXiX Studio application shell is distributed under an **Open Source + Responsible AI / Acceptable Use Policy (RAIL)** license. See [LICENSE](LICENSE) (English) and [LICENSE_RU.md](LICENSE_RU.md) (Russian).
- **18+ & Acceptable Use:** XAXiX Studio is intended for responsible adult use (18+). The license strictly prohibits unlawful content, CSAM/CSAE, non-consensual intimate imagery / deepfakes of real people, harassment, fraud, and disinformation.
- **Separation of Rights & Commercial Use of Outputs:** The XAXiX Studio license applies **only to the XAXiX Studio shell source code** and grants no rights to third-party model weights, LoRAs, custom nodes, or external binaries. Those components are downloaded separately by the user and remain governed by their own respective licenses. **Rights to use (including commercial use) images, videos, or text generated by a model are determined solely by that model's license** — if a model or adapter is licensed as `Non-Commercial` or `Research Only`, commercial use of outputs generated with it is prohibited by the rightsholder.
- **Third-Party Inventory:** A full catalog of bundled libraries, backends, custom nodes, models, and LoRAs — with licenses and commercial-use notes — is maintained in [THIRD_PARTY_NOTICES.md](THIRD_PARTY_NOTICES.md).
- **Security & Network Policy:** Vulnerability reporting and the complete list of user-initiated external domains are documented in [SECURITY.md](SECURITY.md).
