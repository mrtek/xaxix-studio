# Third-Party Notices & License Audit

This document catalogs the third-party libraries, runtime binaries, ComfyUI custom nodes, AI model weights, and LoRA families referenced by **XAXiX Studio** (audited at version `0.1.51-beta` across `package.json`, `src-tauri/Cargo.toml`, `src-tauri/src/`, `resources/loras_registry.example.json`, and `resources/edit_smart_presets.json`).

> **Important:** Third-party binaries, custom nodes, models, and LoRAs are **NOT** licensed under the XAXiX Studio shell license (`LICENSE`). They are downloaded separately by the user directly from their upstream sources and remain governed by their own licenses.
>
> **Outputs & Commercial Use:** Commercial rights for generated images, videos, or text are governed **solely** by the license of the specific model(s) and LoRA(s) used. Items marked `[Requires model card verification]` / `[Требует проверки карточки модели]` could not be confirmed from local files or official license documentation during this audit and MUST be verified on their upstream model page before commercial use.

---

## 1. Core Application Dependencies (Shell)

| Name | Category | Source / URL | License | Commercial Use |
| :--- | :--- | :--- | :--- | :--- |
| React & React DOM (`^18.3.1`) | Frontend Library | https://github.com/facebook/react | MIT | Allowed |
| Vite (`^6.1.0`), Tailwind CSS (`^3.4.17`), PostCSS, Autoprefixer, TypeScript (`^5.7.3`) | Frontend Build Tools | https://github.com/vitejs/vite | MIT / Apache-2.0 | Allowed |
| lucide-react (`^0.475.0`) | UI Icons | https://github.com/lucide-icons/lucide | ISC | Allowed |
| Tauri v2 (`2.12.7`) & Plugins (`dialog`, `fs`, `shell`) | Desktop Core Framework | https://github.com/tauri-apps/tauri | MIT OR Apache-2.0 | Allowed |
| Rust crates (`serde`, `serde_json`, `tokio`, `reqwest`, `futures-util`, `tokio-tungstenite`, `uuid`, `base64`, `zip`, `sevenz-rust`, `image`, `sysinfo`, `windows`) | Backend Dependencies | https://crates.io | MIT / Apache-2.0 (see `Cargo.lock`) | Allowed |

---

## 2. External Runtime Binaries & Python Packages (Downloaded on Demand)

| Name | Category | Source / URL | License | Commercial Use |
| :--- | :--- | :--- | :--- | :--- |
| ComfyUI Windows Portable | Inference Engine | https://github.com/Comfy-Org/ComfyUI/releases/latest | GPL-3.0 | Allowed (copyleft obligations on modified distribution) |
| llama.cpp (`b12675` / latest) | Local LLM Runtime | https://github.com/ggml-org/llama.cpp | MIT | Allowed |
| whisper.cpp (`b5907`) | Local ASR Runtime | https://github.com/ggml-org/whisper.cpp | MIT | Allowed |
| FFmpeg (`7.1-essentials` by GyanD) | Media Processing Binary | https://github.com/GyanD/codexffmpeg / https://www.gyan.dev/ffmpeg/builds/ | LGPL-2.1+ / GPL-2.0+ (check specific build config) | Allowed (subject to LGPL/GPL linking & redistribution terms) |
| PyTorch (CUDA/ROCm wheels) | Python ML Runtime | https://download.pytorch.org/whl/ | BSD-3-Clause | Allowed |
| onnxruntime | Python ONNX Runtime | https://pypi.org/project/onnxruntime/ | MIT | Allowed |
| SageAttention (`v2.2.0-windows.post6`) | Attention Acceleration | https://github.com/woct0rdho/SageAttention | Apache-2.0 (verify release notes for prebuilt wheels) | Allowed |
| Embedded Python (NuGet package fallback) | Runtime Environment | https://www.nuget.org/api/v2/package/python/ | PSF License | Allowed |
| NVIDIA VFX / Python packages | Runtime Packages | https://pypi.nvidia.com | NVIDIA Software / Proprietary License (`[Requires model card verification]`) | Requires model card verification |

---

## 3. ComfyUI Custom Nodes

| Name | Category | Source / URL | License | Commercial Use |
| :--- | :--- | :--- | :--- | :--- |
| `rgthree-comfy` | Custom Node | https://github.com/rgthree/rgthree-comfy | MIT | Allowed |
| `ComfyUI-GGUF` | Custom Node | https://github.com/city96/ComfyUI-GGUF | Apache-2.0 | Allowed |
| `ComfyUI-Easy-Media` | Custom Node | https://github.com/yolain/ComfyUI-Easy-Media | GPL-3.0 | Allowed (copyleft obligations on distribution) |
| `ComfyUI-ALLinONE-MinimaxH3` | Custom Node | https://github.com/LeonQ8/ComfyUI-ALLinONE-MinimaxH3 | `[Requires model card verification]` / `[Требует проверки карточки модели]` | Requires model card verification |
| `ComfyUI-SnapRef-Moss` | Custom Node | https://huggingface.co/0ppxnhximxr/SnapRef-Moss-PRE1/resolve/main/comfyui/ComfyUI-SnapRef-Moss/ | `[Requires model card verification]` / `[Требует проверки карточки модели]` | Requires model card verification |
| `ComfyUI_Nvidia_VFX_Nodes` | Custom Node | https://github.com/Comfy-Org/ComfyUI_Nvidia_VFX_Nodes | `[Requires model card verification]` / `[Требует проверки карточки модели]` | Requires model card verification |
| `CodecOPSD` | Custom Node | https://github.com/Kiteretsu77/CodecOPSD | `[Requires model card verification]` / `[Требует проверки карточки модели]` | Requires model card verification |
| `ComfyUI-Open-H3-Regenerate` | Custom Node | https://github.com/rdh9616/ComfyUI-Open-H3-Regenerate | `[Requires model card verification]` / `[Требует проверки карточки модели]` | Requires model card verification |
| `Comfyui_Minimax_h3_latent_Upscaler` | Custom Node | https://github.com/LBH-123-AI/Comfyui_Minimax_h3_latent_Upscaler | `[Requires model card verification]` / `[Требует проверки карточки модели]` | Requires model card verification |
| `nodesai-swap` | Custom Node | https://github.com/igorrazgonov777-code/nodesai-swap | `[Requires model card verification]` / `[Требует проверки карточки модели]` | Requires model card verification |
| `ComfyUI-piFlow` | Custom Node | https://github.com/Lakonik/ComfyUI-piFlow | `[Requires model card verification]` / `[Требует проверки карточки модели]` | Requires model card verification |

---

## 4. Base AI Models, Vision Models, Upscalers & Text Encoders

| Name | Category | Source / URL | License | Commercial Use |
| :--- | :--- | :--- | :--- | :--- |
| FLUX.2 klein 9B (GGUF by unsloth) | Image Diffusion Model | https://huggingface.co/unsloth/FLUX.2-klein-9B-GGUF | FLUX Non-Commercial License (Black Forest Labs) | **Non-Commercial Only** (requires separate BFL license for commercial use) |
| FLUX.2 klein 4B VAE (`flux2-vae.safetensors`) | Image VAE | https://huggingface.co/Comfy-Org/Flux-2-Klein-4B | Apache-2.0 (FLUX.2-klein-4B family) | Allowed |
| FLUX.2 klein 9B Uncensored Text Encoder (GGUF) | Text Encoder | https://huggingface.co/wy8edhuh/flux2-klein-9b-uncensored-text-encoder-Q5_K_M-GGUF | `[Requires model card verification]` / `[Требует проверки карточки модели]` | Requires model card verification |
| Qwen3.5 (9B / 35B-A3B Uncensored GGUF by HauhauCS) | Local LLM / VLM | https://huggingface.co/HauhauCS/Qwen3.5-35B-A3B-Uncensored-HauhauCS-Aggressive / https://huggingface.co/HauhauCS/Qwen3.5-9B-Uncensored-HauhauCS-Aggressive | Apache-2.0 (base Qwen3.5 family) | Allowed |
| Qwen3-VL-8B-Instruct Abliterated (GGUF by mradermacher) | Local VLM | https://huggingface.co/mradermacher/Huihui-Qwen3-VL-8B-Instruct-abliterated-GGUF | Apache-2.0 (base Qwen3-VL) / verify derivative card | Allowed (verify derivative) |
| Huihui-gemma-4-E4B-it-abliterated (GGUF) | Local VLM | https://huggingface.co/huihui-ai/Huihui-gemma-4-E4B-it-qat-q4_0-unquantized-abliterated-GGUF | `[Requires model card verification]` / `[Требует проверки карточки модели]` (Gemma terms apply) | Requires model card verification |
| `qwen3.5_9b_ultra_uncensored_heretic_int8_convrot` | Text Encoder | https://huggingface.co/mdevoz/qwen3.5_9b_ultra_uncensored_heretic_int8_convrot | Apache-2.0 (base Qwen3.5) / verify derivative card | Allowed (verify derivative) |
| Qwen-Image-2.1 (Uncensored Omni Quantized by chatrlabs; text encoders & VAE by Comfy-Org) | Image / Edit Model | https://huggingface.co/chatrlabs/Qwen-Image-2.1-Uncensored-Omni-Quantized / https://huggingface.co/Comfy-Org/Qwen-Image-2.1 | **Qwen Research License Agreement** (NOT Apache 2.0) | **Non-Commercial Only** (research/evaluation only; separate Alibaba commercial license required) |
| Ideogram 4.6 Dev (`ausboss/Ideogram-4.6-dev-Comfy`) | Image / Edit Model | https://huggingface.co/ausboss/Ideogram-4.6-dev-Comfy | **Ideogram 4.6 Non-Commercial License** | **Non-Commercial Only** (small commercial use only if annual revenue < US $1M; no hosted API/service) |
| MOSS-Image (`Comfy-Org/MOSS-Image` edit LoRA) | Image Model / LoRA | https://huggingface.co/Comfy-Org/MOSS-Image | Apache-2.0 | Allowed |
| PornMaster Moss MIX V2 (`KZZrin/PornMasterMoss`) | Image Checkpoint | https://huggingface.co/KZZrin/PornMasterMoss | `[Requires model card verification]` / `[Требует проверки карточки модели]` | Requires model card verification |
| MiniMax H3 (base text encoders / VAE by Comfy-Org, GGUF by Abiray / unsloth) | Video Diffusion Model | https://huggingface.co/Comfy-Org/MiniMax-H3 / https://huggingface.co/Abiray/MiniMax-H3-GGUF / https://huggingface.co/unsloth/MiniMax-H3-GGUF | **MiniMax H3 Community License Agreement** | Restricted (territorial exclusions: EU, UK, Republic of Korea, USA; hosted service & >$1M/yr revenue restrictions apply on applicable editions) |
| MiniMini-H3-Singularity-V3-4-bit (`OrientLuna`) | Video Checkpoint | https://huggingface.co/OrientLuna/MiniMini-H3-Singularity-V3-4-bit | Inherits MiniMax H3 terms + `[Requires model card verification]` | Requires model card verification |
| Minimax-h3-Singularity-V2-Pruned-GGUF (`Abiray`) | Video Checkpoint | https://huggingface.co/Abiray/Minimax-h3-Singularity-V2-Pruned-GGUF | Inherits MiniMax H3 terms + `[Requires model card verification]` | Requires model card verification |
| PRISM (`OliviaRossi/Minimax-h3_Singularity-x-10Eros-Max_PRISM`) | Video Checkpoint | https://huggingface.co/OliviaRossi/Minimax-h3_Singularity-x-10Eros-Max_PRISM | Inherits MiniMax H3 terms + `[Requires model card verification]` | Requires model card verification |
| 10Eros-Max-Turbo-Beta7-GGUF (`Abiray`) | Video Checkpoint | https://huggingface.co/Abiray/10Eros-Max-Turbo-Beta7-GGUF | Inherits MiniMax H3 terms + `[Requires model card verification]` | Requires model card verification |
| Open-H3-Regenerate-2K (`1038lab`) | Video Upscaler / LoRA | https://huggingface.co/1038lab/Open-H3-Regenerate-2K | `[Requires model card verification]` / `[Требует проверки карточки модели]` | Requires model card verification |
| SeedVR2 (`Comfy-Org/SeedVR2`, ByteDance Seed) | Image / Video Upscaler | https://huggingface.co/Comfy-Org/SeedVR2 | Apache-2.0 | Allowed |
| TAEHV (`madebyollin/taehv`) | Fast Video VAE Decoder | https://github.com/madebyollin/taehv | `[Requires model card verification]` / `[Требует проверки карточки модели]` | Requires model card verification |
| Whisper large-v3-turbo (`ggml-large-v3-turbo-q5_0.bin`) | Speech Recognition | https://huggingface.co/ggerganov/whisper.cpp | MIT (OpenAI Whisper weights & whisper.cpp) | Allowed |
| `sheetsage2_bf16.safetensors` (`Comfy-Org/YuE2`) | Audio Encoder | https://huggingface.co/Comfy-Org/YuE2 | `[Requires model card verification]` / `[Требует проверки карточки модели]` | Requires model card verification |
| `4xNomosWebPhoto_RealPLKSR` (`Phips`) | Image Upscaler | https://huggingface.co/Phips/4xNomosWebPhoto_RealPLKSR | CC-BY-4.0 | Allowed (attribution required) |
| `fashn-human-parser` (`fashn-ai`, based on NVIDIA SegFormer-B4) | Human Parsing / Segmentation | https://huggingface.co/fashn-ai/fashn-human-parser | **NVIDIA Source Code License for SegFormer** | **Non-Commercial Only** (research / non-commercial restrictions apply) |
| SAM 3.1 (`Comfy-Org/sam3.1`) | Segmentation Model | https://huggingface.co/Comfy-Org/sam3.1 | **SAM License** (Meta) | Allowed with restrictions (no military/weapons; export/sanctions compliance required) |
| SAM3 ONNX (`KitsuMate/sam3-onnx`) | Segmentation Model (ONNX) | https://huggingface.co/KitsuMate/sam3-onnx | Inherits Meta **SAM License** + `[Requires model card verification]` | Allowed with SAM License restrictions (verify repo) |
| MI-GAN (`andraniksargsyan/migan`) | Inpainting Model | https://huggingface.co/andraniksargsyan/migan | MIT | Allowed |
| YOLOv11m-seg 2D censorship detection (`kitsumed`) | Detection / Segmentation | https://huggingface.co/kitsumed/yolov11m_seg-2d-censorship-detection | **Ultralytics AGPL-3.0** (inherited copyleft) | Restricted (AGPL-3.0 open-source copyleft obligations or paid Enterprise License) |
| `isnetis.onnx` (`skytnt/anime-seg`) | Anime Segmentation | https://huggingface.co/skytnt/anime-seg | `[Requires model card verification]` / `[Требует проверки карточки модели]` | Requires model card verification |
| Ultra-Light-Fast-Generic-Face-Detector-1MB (`Linzaer`) | Face Detection | https://github.com/Linzaer/Ultra-Light-Fast-Generic-Face-Detector-1MB | `[Requires model card verification]` / `[Требует проверки карточки модели]` | Requires model card verification |
| YuNet Face Detector (`opencv/face_detection_yunet`) | Face Detection | https://huggingface.co/opencv/face_detection_yunet | MIT | Allowed |
| Adonis (`n8te0/adonis_flux2klein`) | Image Restoration / Checkpoint | https://huggingface.co/n8te0/adonis_flux2klein | Inherits FLUX.2-klein-9B non-commercial terms + `[Requires model card verification]` | **Non-Commercial Only** / Requires model card verification |

---

## 5. Key Adapters & LoRAs Referenced in Code and Registry

`resources/loras_registry.example.json` references **148 community LoRAs** across 5 base model families:
- `MiniMax H3`: 57 LoRAs
- `FLUX.2 klein 9B`: 35 LoRAs
- `MOSS Image`: 30 LoRAs
- `Qwen Image 2.1`: 19 LoRAs
- `Ideogram 4.6 Dev`: 7 LoRAs

Key LoRAs hardcoded or highlighted in `src-tauri/src/` and `resources/edit_smart_presets.json`:

| Name | Category | Source / URL | License | Commercial Use |
| :--- | :--- | :--- | :--- | :--- |
| SNOFS v1.4 (`Ashen3/SNOFS`) | LoRA (FLUX.2 klein 9B) | https://huggingface.co/Ashen3/SNOFS | `[Requires model card verification]` / `[Требует проверки карточки модели]` (inherits base model restrictions) | Non-Commercial Only (base FLUX.2-klein-9B) / verify card |
| Consistency V2 (`dx8152/Flux2-Klein-9B-Consistency`) | LoRA (FLUX.2 klein 9B) | https://huggingface.co/dx8152/Flux2-Klein-9B-Consistency | `[Requires model card verification]` / `[Требует проверки карточки модели]` | Non-Commercial Only (base FLUX.2-klein-9B) / verify card |
| ChatR Labs Omni Turbo LoRA (`chatrlabs`) | LoRA (Qwen-Image-2.1) | https://huggingface.co/chatrlabs/Qwen-Image-2.1-Uncensored-Omni-LoRA-v0.1 | `[Requires model card verification]` / `[Требует проверки карточки модели]` | Non-Commercial Only (base Qwen-Image-2.1) / verify card |
| Pika H3 Flex Turbo LoRA (`Pika-Labs`) | LoRA (MiniMax H3) | https://huggingface.co/Pika-Labs/Pika-H3-Flex-Turbo-LoRA | `[Requires model card verification]` / `[Требует проверки карточки модели]` | Requires model card verification (MiniMax H3 terms) |
| CodecOPSD H3 Ref2VA (`HikariDawn`) | LoRA (MiniMax H3) | https://huggingface.co/HikariDawn/CodecOPSD-H3-Ref2VA | `[Requires model card verification]` / `[Требует проверки карточки модели]` | Requires model card verification (MiniMax H3 terms) |
| pi-H3 Adapters (`Lakonik/pi-H3`) | LoRA / Adapter (MiniMax H3) | https://huggingface.co/Lakonik/pi-H3 | `[Requires model card verification]` / `[Требует проверки карточки модели]` | Requires model card verification (MiniMax H3 terms) |
| MiniMax H3 Character Swap LoRA (`akatz-ai`) | LoRA (MiniMax H3) | https://huggingface.co/akatz-ai/MiniMax-H3-Character-Swap-LoRA | `[Requires model card verification]` / `[Требует проверки карточки модели]` | Requires model card verification (MiniMax H3 terms) |
| SnapRef-Moss (`0ppxnhximxr/SnapRef-Moss-PRE1`) | Adapter (MOSS Image) | https://huggingface.co/0ppxnhximxr/SnapRef-Moss-PRE1 | `[Requires model card verification]` / `[Требует проверки карточки модели]` | Requires model card verification |
| Ideogram 4.6 Dev Outpaint LoRA (`ausboss`) | LoRA (Ideogram 4.6 Dev) | https://huggingface.co/ausboss/Ideogram-4.6-Dev-Outpaint-LoRA | `[Requires model card verification]` / `[Требует проверки карточки модели]` | Non-Commercial Only / Ideogram 4.6 cap |
| Ideogram 4.6 Skin Texture LoRA (`rdg0409`) | LoRA (Ideogram 4.6 Dev) | https://huggingface.co/rdg0409/ideogram-4.6-dev-skin-texture-lora | `[Requires model card verification]` / `[Требует проверки карточки модели]` | Non-Commercial Only / Ideogram 4.6 cap |
| Character Sheet LoRAs (`character_sheet.rs`) | LoRAs (Civitai) | https://civitai.red/api/download/models/3325168, `3175060`, `3319758`, `3144203` | `[Requires model card verification]` / `[Требует проверки карточки модели]` | Requires model card verification |
| Default MiniMax H3 Video LoRAs (`downloader.rs`) | LoRAs (Civitai) | https://civitai.red/api/download/models/3497519, `3421124`, `3416478` | `[Requires model card verification]` / `[Требует проверки карточки модели]` | Requires model card verification |
| Remaining 130+ Registry LoRAs (`resources/loras_registry.example.json`) | Community LoRAs | `huggingface.co`, `civitai.com`, `civitai.red` (see `model_url` per item) | `[Requires model card verification]` / `[Требует проверки карточки модели]` | Requires model card verification |

---

## 6. Verification Checklist for Users

Before using any downloaded checkpoint or LoRA in a commercial project:
1. Open the item's `model_url` or repository page listed above.
2. Check both the **base model license** (e.g., FLUX.2-klein-9B, Qwen-Image-2.1, Ideogram 4.6, MiniMax H3, SegFormer, YOLOv11) and the **LoRA/fine-tune license**.
3. Confirm whether attribution, revenue caps, territorial limits, or copyleft (GPL-3.0 / AGPL-3.0) obligations apply.
