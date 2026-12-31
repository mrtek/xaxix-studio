# Security Policy / Политика безопасности

## Local-First Privacy Guarantee

**XAXiX Studio runs 100% locally on your hardware.**
- **Zero telemetry:** no usage tracking, analytics, crash reporters, or advertising SDKs.
- **Zero hidden connections:** no background phone-home, no license servers, no miners, no remote control endpoints.
- **Local-only AI inference:** all prompt processing (`llama.cpp`), speech transcription (`whisper.cpp`), computer vision (`onnxruntime`), and image/video generation (`ComfyUI`) execute over loopback (`127.0.0.1`) on your machine.

---

## Outbound Network Domains (Explicit User Action Only)

The Rust backend (`src-tauri/src/`) contacts external domains **only** when the user explicitly triggers a download, engine update, Civitai prompt lookup, or optional online translation fallback. Below is the exact audited list of outbound domains found in `src-tauri/src/` and `resources/loras_registry.example.json`:

| Domain | Trigger / Purpose |
| :--- | :--- |
| `huggingface.co` | Downloading AI model weights, text encoders, VAEs, ONNX models, LoRAs, and custom nodes |
| `cdn-uploads.huggingface.co` | Loading optional LoRA preview thumbnails from the registry |
| `civitai.com` | Civitai API queries, model metadata lookup, and LoRA downloads |
| `civitai.red` | Civitai Red API queries, model metadata lookup, and LoRA downloads |
| `image.civitai.com` | Loading Civitai preview images/videos when browsing prompts or LoRAs |
| `image.civitai.red` | Loading Civitai Red preview images/videos when browsing prompts or LoRAs |
| `blobs-b2.civitai.com` | Loading LoRA preview media referenced in `loras_registry.example.json` |
| `github.com` | Downloading ComfyUI Portable, `llama.cpp`, `whisper.cpp`, `FFmpeg`, `SageAttention`, `TAEHV`, face detector, and custom node archives / checking release tags |
| `api.github.com` | Checking latest release versions and commit hashes for engines and custom nodes |
| `download.pytorch.org` | Restoring GPU-accelerated PyTorch wheels during engine update guard (`engine_updater.rs`) |
| `pypi.nvidia.com` | Installing optional NVIDIA VFX Python packages when triggered by node setup (`downloader.rs`) |
| `www.nuget.org` | Fallback embedded Python package lookup during node dependency setup (`downloader.rs`) |
| `www.gyan.dev` | Fallback FFmpeg release archive download (`downloader.rs`) |
| `clients5.google.com` | Optional online translation fallback (`commands.rs`, only if invoked) |
| `translate.googleapis.com` | Optional online translation fallback (`commands.rs`, only if invoked) |
| `api.mymemory.translated.net` | Optional online translation fallback (`commands.rs`, only if invoked) |

> **Note:** GitHub release/archive downloads may issue standard HTTP redirects to GitHub's CDN hosts (such as `objects.githubusercontent.com`, `release-assets.githubusercontent.com`, or `codeload.github.com`). No other domains are contacted by the Rust backend.

*(Local dev mock data in `src/lib/tauri.ts` contains static sample media URLs on `images.unsplash.com`, `commondatastorage.googleapis.com`, and `actions.google.com` for browser-only UI preview without Tauri; they are not used in production local execution.)*

---

## Reporting a Vulnerability

If you discover a security vulnerability in XAXiX Studio (e.g., command injection, path traversal, unsafe archive extraction, local HTTP bridge exposure, or credential handling):

1. **Preferred (Private):** Report it via **GitHub Security Advisories** in this repository (`Security → Advisories → Report a vulnerability` at https://github.com/mrtek/xaxix-studio/security/advisories).
2. **Public Alternative:** For low-risk hardening suggestions or non-sensitive bugs, open an issue in the repository tracker with the `[security]` label.
3. Please include:
   - XAXiX Studio version (e.g., `0.1.51-beta`) and OS version;
   - minimal reproduction steps or proof-of-concept;
   - expected vs. actual behavior and potential impact.

Please **do not** disclose unpatched high-severity vulnerabilities publicly before maintainers have had a reasonable opportunity to investigate and release a fix.

---

## Security Architecture Notes

- Child processes (`ComfyUI`, `llama.cpp`, `whisper.cpp`, Python workers) are launched silently (`CREATE_NO_WINDOW`) and bound to Windows Job Objects so they terminate cleanly with the application.
- Downloaded archives and model paths are managed within the user-selected workspace directory.
