# Инструкция по превью-картинкам для LoRA в XAXiX Studio

В менеджере LoRA (**Менеджер LoRA**) рядом с каждой моделью отображается миниатюра (превью), а при наведении курсора на неё открывается увеличенный просмотр (`270 px`), чтобы сразу было видно визуальный эффект LoRA.

---

## 1. Куда складывать картинки и по каким правилам

Все превью хранятся **в той же папке**, что и сами файлы LoRA:

- Рабочая папка: `G:\XAXiX_Workspace\loras\` (или `<Ваша_Рабочая_Папка>\loras\`).
- Поддерживаемые форматы: `.png`, `.jpg`, `.jpeg`, `.webp`.
- Имя файла превью должно **в точности совпадать с именем файла LoRA без расширения** (учитываются все символы до `.safetensors`).

### Приоритет поиска файлов (как программа ищет картинку)
Если у вас есть файл LoRA `klein_snofs_v1_4.safetensors`, XAXiX Studio автоматически найдёт превью в таком порядке приоритета:

1. `klein_snofs_v1_4.preview.png` / `.preview.jpg` / `.preview.jpeg` / `.preview.webp` *(рекомендуемый формат)*
2. `klein_snofs_v1_4.png` / `.jpg` / `.jpeg` / `.webp` *(удобно, если файл уже скачан рядом с весами)*

### Два способа добавить превью
- **Способ 1 (через интерфейс):** откройте **Менеджер LoRA** -> нажмите **«Изменить»** у нужной LoRA -> в блоке **«Превью-картинка»** нажмите **«Выбрать картинку...»**. Студия сама скопирует выбранный файл в `loras\<имя_LoRA>.preview.<ext>` и удалит старое `.preview.*`.
- **Способ 2 (вручную):** положите скачанную картинку в `G:\XAXiX_Workspace\loras\` и переименуйте её по таблице ниже, затем нажмите **«Обновить»** в менеджере LoRA.

---

## 2. Откуда брать картинки-примеры

1. **Страница модели на Civitai / HuggingFace (ссылки в таблице ниже):**
   - Откройте карточку модели, выберите самый наглядный кадр из галереи примеров (лучше «до/после» или характерный результат работы LoRA).
   - Нажмите правой кнопкой мыши по изображению -> **«Сохранить картинку как...»** (обычно сохраняется `.jpeg`/`.png`/`.webp`).
   - **Важно для 18+ LoRA:** на обычном `civitai.com` часть карточек скрыта без авторизации или регионального доступа; используйте зеркало `civitai.red` (при необходимости с VPN) и/или включите отображение NSFW в настройках аккаунта.
   - Для **видео-LoRA (MiniMax H3)** на Civitai/HuggingFace часто лежат превью в формате `.mp4` / `.webp` / `.gif`. Если пример на странице — видео, сделайте скриншот ключевого кадра (или сохраните статичный постер / анимированный `.webp` не поддерживается как статичное фото в части случаев — лучше `.jpg` или `.png`).
2. **Собственные генерации из студии:**
   - Вы можете сгенерировать 1 показательный кадр в XAXiX Studio, открыть его в папке `G:\XAXiX_Workspace\outputs\images\` и выбрать через кнопку **«Выбрать картинку...»** в карточке LoRA.

---

## 3. Таблица LoRA для изображений — FLUX.2 Klein 9B (14 шт.)

| Название LoRA | Файл LoRA | Имя файла превью (рекомендуемое) | Установлена на ПК | Откуда брать пример |
| --- | --- | --- | :---: | --- |
| SNOFS v1.4 (FLUX.2 klein 9B NSFW Core) *(18+)* | `klein_snofs_v1_4.safetensors` | `klein_snofs_v1_4.preview.jpg` | Да | [HuggingFace](https://huggingface.co/Ashen3/SNOFS) |
| Klein Anime / Realistic Slider | `klein_slider_anime.safetensors` | `klein_slider_anime.preview.jpg` | Да | [Civitai](https://civitai.com/models/2332657) |
| [Klein 9B] Anime2Real - Nano Banana Style | `anime2real_v2.safetensors` | `anime2real_v2.preview.jpg` | Да | [Civitai](https://civitai.com/models/2650091) |
| Klein Anatomy / Quality Fixer | `klein_slider_anatomy.safetensors` | `klein_slider_anatomy.preview.jpg` | Да | [Civitai](https://civitai.com/models/2324991) |
| Portrait Engine FLUX / FLUX 2 KLEIN / Z-Image, Detailed Skin - [LORA] | `V4_flux_klein.safetensors` | `V4_flux_klein.preview.jpg` | Да | [Civitai](https://civitai.com/models/2067704) |
| Ultimate Upscaler Klein-9b | `Flux2-Klein-Image-RestoreV1.safetensors` | `Flux2-Klein-Image-RestoreV1.preview.jpg` | Да | [Civitai](https://civitai.com/models/2474084) |
| InstaPic : Ultrareal The Authentic Social Media Lora IG/Tiktok 📸\| Realism Flux \| ZIT \| Flux 2 Klein \| Krea2 \| Minimax | `V3_flux_klein.safetensors` | `V3_flux_klein.preview.jpg` | Да | [Civitai](https://civitai.com/models/2168120) |
| Klein 9B Body Weight Slider | `klein_slider_bodyweight_50.safetensors` | `klein_slider_bodyweight_50.preview.jpg` | Да | [Civitai](https://civitai.com/models/2318844) |
| Image Blend Fusion Edit for Qwen 2.1 & Flux Klein 9B/4B | `fusion2250.safetensors` | `fusion2250.preview.jpg` | Да | [Civitai](https://civitai.com/models/2548669) |
| Klein Detail Slider | `klein_slider_detail.safetensors` | `klein_slider_detail.preview.jpg` | Да | [Civitai](https://civitai.com/models/2334190) |
| K-Slider : Imaging control | `neon.safetensors` | `neon.preview.jpg` | Да | [Civitai](https://civitai.com/models/2425555) |
| Selfies (image2selfie) \| Klein-9b i2i | `f2k_selfies_13400s.safetensors` | `f2k_selfies_13400s.preview.jpg` | Да | [Civitai](https://civitai.com/models/2381375) |
| Flux2 Klein 9B Consistency V2 (Сходство лица и деталей) | `Flux2-Klein-9B-consistency-V2.safetensors` | `Flux2-Klein-9B-consistency-V2.preview.jpg` | Да | [HuggingFace](https://huggingface.co/dx8152/Flux2-Klein-9B-Consistency) |
| General Penis LoRA (FLUX.2 klein 9B) *(18+)* | `Klein9BGeneralPenis-v1-5BETA.safetensors` | `Klein9BGeneralPenis-v1-5BETA.preview.jpg` | Да | [Civitai](https://civitai.red/models/2333479/general-penis-lora-klein-9bz-image?modelVersionId=2790299) |

## 4. Таблица LoRA для видео — MiniMax H3 (51 шт.)

| Название LoRA | Файл LoRA | Имя файла превью (рекомендуемое) | Установлена на ПК | Откуда брать пример |
| --- | --- | --- | :---: | --- |
| MiniMax H3 Turbo V4 (6-8 Steps) | `minimax_h3_turbo_v4_step600_pruned_comfyui.safetensors` | `minimax_h3_turbo_v4_step600_pruned_comfyui.preview.jpg` | Да | [Civitai](https://civitai.red/models/2837571) |
| MiniMax H3 Mystic XXX V5 (Uncensored Core) *(18+)* | `MysticXXX_MMH3-V5-ref2va.safetensors` | `MysticXXX_MMH3-V5-ref2va.preview.jpg` | Да | [Civitai](https://civitai.red/models/2856467) |
| LightX2V Turbo 8-Step (FL2VA) | `minimax_h3_fl2v_lightx2v_turbo_8step_v1.0_resized_avg_rank_24_bf16.safetensors` | `minimax_h3_fl2v_lightx2v_turbo_8step_v1.0_resized_avg_rank_24_bf16.preview.jpg` | Да | [Civitai](https://civitai.red/models/1063735) |
| CROWN HyperPDMD-HD 3-4 Step Turbo (Ref2VA) | `CROWN_MiniMax_H3_HyperPDMD_HD_Ref2VA_3_4Step_r38.safetensors` | `CROWN_MiniMax_H3_HyperPDMD_HD_Ref2VA_3_4Step_r38.preview.jpg` | Да | [Civitai](https://civitai.red/models/3051154) |
| MiniMax H3 Realism Slider V1 | `MMH3-RealismSlider-V1.safetensors` | `MMH3-RealismSlider-V1.preview.jpg` | Да | [Civitai](https://civitai.red/models/3014078) |
| MiniMax H3 Realism V2 (Ref2VA) | `MMH3-Realism-V2-HyperFlow-ref2va.safetensors` | `MMH3-Realism-V2-HyperFlow-ref2va.preview.jpg` | Да | [Civitai](https://civitai.red/models/3041489) |
| BUNNY General Motion Continuity Repair V2 | `Motion_Repair_V2.safetensors` | `Motion_Repair_V2.preview.jpg` | Нет | [Civitai](https://civitai.red/models/2890788) |
| Better Human Motion H3 | `mvmt_h3_lora_v1_500.safetensors` | `mvmt_h3_lora_v1_500.preview.jpg` | Нет | [Civitai](https://civitai.red/models/2734359) |
| Natural Face & Speech V2 | `nafasp_h3_lora_v2_500.safetensors` | `nafasp_h3_lora_v2_500.preview.jpg` | Нет | [Civitai](https://civitai.red/models/2925394) |
| ASMR Whisper Audio | `aswhm_lora_v1_500.safetensors` | `aswhm_lora_v1_500.preview.jpg` | Нет | [Civitai](https://civitai.red/models/2946392) |
| MiniMax H3 Beauty & Clarity Enhancer | `MiniMaxH3_Enhancer_minimaxh3_3432130_epoch_10.safetensors` | `MiniMaxH3_Enhancer_minimaxh3_3432130_epoch_10.preview.jpg` | Да | [Civitai](https://civitai.red/models/3025511) |
| Polyhedron: Perfect Eyes, Skin & Hands | `polyhedron_minimax_h3_image_lora_v2__perfe8ct.safetensors` | `polyhedron_minimax_h3_image_lora_v2__perfe8ct.preview.jpg` | Да | [Civitai](https://civitai.red/models/2899220) |
| Authentic Texture & Master-Class Acting | `H3真实质感影帝表演lora.safetensors` | `H3真实质感影帝表演lora.preview.jpg` | Да | [Civitai](https://civitai.red/models/3038259) |
| Restore, Enhance & Extend Video | `Restore_Enhance_Improve_rank16_v1_H3-lora.safetensors` | `Restore_Enhance_Improve_rank16_v1_H3-lora.preview.jpg` | Да | [Civitai](https://civitai.red/models/2989135) |
| FaceSwap (MiniMax Ref2VA) | `SS_FaceSwap_MiniMax_H3_REF2VA.safetensors` | `SS_FaceSwap_MiniMax_H3_REF2VA.preview.jpg` | Да | [Civitai](https://civitai.red/models/2940916) |
| VFX-Edit (Video-to-Video Edit) | `minimax_h3_vfx_edit_v1.0_r128_ffp.safetensors` | `minimax_h3_vfx_edit_v1.0_r128_ffp.preview.jpg` | Да | [Civitai](https://civitai.red/models/2954203) |
| Live Wallpaper Style (Ref2VA) | `minimax_h3_live_wallpaper_v1.0_ref2va_r64.safetensors` | `minimax_h3_live_wallpaper_v1.0_ref2va_r64.preview.jpg` | Да | [Civitai](https://civitai.red/models/1264662) |
| Camera Motion Control H3 | `camera_motion_h3_lora_v1_3000_pruned.safetensors` | `camera_motion_h3_lora_v1_3000_pruned.preview.jpg` | Нет | [Civitai](https://civitai.red/models/2914784) |
| Drone Shot (Aerial Flyover) | `dr0nesh0t_aerial_flyover_000000500.safetensors` | `dr0nesh0t_aerial_flyover_000000500.preview.jpg` | Нет | [Civitai](https://civitai.red/models/2857065) |
| Bullet Time | `BulletTime-MMH3.safetensors` | `BulletTime-MMH3.preview.jpg` | Да | [Civitai](https://civitai.red/models/2934116) |
| CROWN True First-Person POV V2 | `CROWN_H3_True_POV_Interactive_V2_r64.safetensors` | `CROWN_H3_True_POV_Interactive_V2_r64.preview.jpg` | Нет | [Civitai](https://civitai.red/models/3042757) |
| Shaky Handheld Camera | `handheld_h3_100.safetensors` | `handheld_h3_100.preview.jpg` | Нет | [Civitai](https://civitai.red/models/2592748) |
| Dolly Zoom (Vertigo Effect) | `dolly_zoom_minimaxh3_v1.safetensors` | `dolly_zoom_minimaxh3_v1.preview.jpg` | Нет | [Civitai](https://civitai.red/models/2913768) |
| ORB360 Orbit & CardSpin (Ref2VA) | `minimax_h3_orb360_step1500.safetensors` | `minimax_h3_orb360_step1500.preview.jpg` | Нет | [Civitai](https://civitai.red/models/2969628) |
| MiniMax H3 Combat & Impact Booster V2 | `H3_Combat_V2.safetensors` | `H3_Combat_V2.preview.jpg` | Нет | [Civitai](https://civitai.red/models/2853878) |
| MiniMax H3 Dance Choreography | `DANCE-minimax-h3.safetensors` | `DANCE-minimax-h3.preview.jpg` | Нет | [Civitai](https://civitai.red/models/3056222) |
| Frozen World (Time-Freeze) | `FrozenWorld_v1.safetensors` | `FrozenWorld_v1.preview.jpg` | Нет | [Civitai](https://civitai.red/models/2986051) |
| MiniMax H3 Detail Slider | `DetailSlider-V1.safetensors` | `DetailSlider-V1.preview.jpg` | Да | [Civitai](https://civitai.red/models/2929154) |
| Motion Speed Slider (FoS) | `H3_speed_slider_1.1.safetensors` | `H3_speed_slider_1.1.preview.jpg` | Нет | [Civitai](https://civitai.red/models/2951265) |
| Focus / Depth of Field Slider | `MMH3-FocusSlider-V1.safetensors` | `MMH3-FocusSlider-V1.preview.jpg` | Да | [Civitai](https://civitai.red/models/2951898) |
| Day / Night Lighting Slider | `MMH3-DayNightSlider-V1.safetensors` | `MMH3-DayNightSlider-V1.preview.jpg` | Да | [Civitai](https://civitai.red/models/2949040) |
| Video Age / Analog Slider | `MMH3-VideoAgeSlider-V1.safetensors` | `MMH3-VideoAgeSlider-V1.preview.jpg` | Да | [Civitai](https://civitai.red/models/2941229) |
| 2D Anime ↔ Realism Style Slider | `H3_Ref2V_Anime_Slider_v1.safetensors` | `H3_Ref2V_Anime_Slider_v1.preview.jpg` | Да | [Civitai](https://civitai.red/models/2980230) |
| MiniMax H3 Cinematic V2 | `H3电影感V2.0.safetensors` | `H3电影感V2.0.preview.jpg` | Да | [Civitai](https://civitai.red/models/2890588) |
| Afterlight Style (Golden Hour) | `MMH3-AfterlightStyle-V1.safetensors` | `MMH3-AfterlightStyle-V1.preview.jpg` | Да | [Civitai](https://civitai.red/models/2969395) |
| InstaPic Ultrareal V3 (Social Media) | `Instapic_M3_V3.safetensors` | `Instapic_M3_V3.preview.jpg` | Да | [Civitai](https://civitai.red/models/2168120) |
| Neon VHS Dreams (1980s) | `h3_neon_vhs_dreams.safetensors` | `h3_neon_vhs_dreams.preview.jpg` | Да | [Civitai](https://civitai.red/models/2987989) |
| Cinematic Fantasy | `Cinematic_Fantasy_rank16_v1_H3-lora.safetensors` | `Cinematic_Fantasy_rank16_v1_H3-lora.preview.jpg` | Да | [Civitai](https://civitai.red/models/2957855) |
| Orion Expedition (Cinematic Sci-Fi + Audio) | `Orion-Expedition-H3.safetensors` | `Orion-Expedition-H3.preview.jpg` | Нет | [Civitai](https://civitai.red/models/3003215) |
| Cyberpunk — Neon Decay | `cyberpunkNEONDECAY_v1.safetensors` | `cyberpunkNEONDECAY_v1.preview.jpg` | Да | [Civitai](https://civitai.red/models/2951853) |
| 3D Animation Film Style | `3dsrx_minimax_h3.safetensors` | `3dsrx_minimax_h3.preview.jpg` | Да | [Civitai](https://civitai.red/models/2895989) |
| Cel Shading Style | `MMH3-CelShadingStyle-V1.safetensors` | `MMH3-CelShadingStyle-V1.preview.jpg` | Да | [Civitai](https://civitai.red/models/2966038) |
| Environmental Anime Style (Makoto Shinkai) | `YOURNAME_H3_V1-step00009900.safetensors` | `YOURNAME_H3_V1-step00009900.preview.jpg` | Да | [Civitai](https://civitai.red/models/2650155) |
| Sakuga Style (Anime Action & Fight) | `sakuga_staging_r16.safetensors` | `sakuga_staging_r16.preview.jpg` | Да | [Civitai](https://civitai.red/models/3055989) |
| MiniMax H3 NSFW Unlocked *(18+)* | `M3_Unlocked_V3.1_B.safetensors` | `M3_Unlocked_V3.1_B.preview.jpg` | Да | [Civitai](https://civitai.red/models/2925727) |
| HMNSFW Extreme Realism AIO *(18+)* | `HMNSFW-Extreme-Realism.safetensors` | `HMNSFW-Extreme-Realism.preview.jpg` | Да | [Civitai](https://civitai.red/models/2834417) |
| HMBreasts V2 (Natural Anatomy) *(18+)* | `HMBreastsV2.safetensors` | `HMBreastsV2.preview.jpg` | Да | [Civitai](https://civitai.red/models/2848799) |
| SoftBreastMotion (Natural Physics) *(18+)* | `SoftBreastMotion.safetensors` | `SoftBreastMotion.preview.jpg` | Нет | [Civitai](https://civitai.red/models/2949319) |
| 2D Anime Style NSFW (H3) *(18+)* | `NSFW_ANIME_H3_V16-step00002250.safetensors` | `NSFW_ANIME_H3_V16-step00002250.preview.jpg` | Да | [Civitai](https://civitai.red/models/2861135) |
| H3 Riding POV (I2V) *(18+)* | `riding_pose_H3_i2v_v1.0.safetensors` | `riding_pose_H3_i2v_v1.0.preview.jpg` | Нет | [Civitai](https://civitai.red/models/2446218?modelVersionId=3203205) |
| Side Splits Start (I2V) | `mm-h3-i2v-splits-os.safetensors` | `mm-h3-i2v-splits-os.preview.jpg` | Нет | [Civitai](https://civitai.red/models/1855103?modelVersionId=3428248) |

## 5. Незарегистрированные файлы на диске (`G:\XAXiX_Workspace\loras\` — 11 шт.)

Эти файлы сейчас лежат в папке `loras/`, но ещё не добавлены в каталог `loras_registry.json`. Как только вы зарегистрируете их (кнопкой **«+ Зарегистрировать»** в менеджере LoRA), к ним будут применяться те же правила превью:

- `biaoqing_lora_v1_000001000.safetensors` -> превью `biaoqing_lora_v1_000001000.preview.jpg` (или `.png` / `.webp`)
- `cum_facial_000005400.safetensors` -> превью `cum_facial_000005400.preview.jpg` (или `.png` / `.webp`)
- `deepthroat_v02.safetensors` -> превью `deepthroat_v02.preview.jpg` (или `.png` / `.webp`)
- `GOLDENBOY_H3_V3-step00004500.safetensors` -> превью `GOLDENBOY_H3_V3-step00004500.preview.jpg` (или `.png` / `.webp`)
- `H3_DR34ML4Y_P1.safetensors` -> превью `H3_DR34ML4Y_P1.preview.jpg` (или `.png` / `.webp`)
- `HMPussyV2.safetensors` -> превью `HMPussyV2.preview.jpg` (или `.png` / `.webp`)
- `Minimax H3真实电影质感V0.1（解决张量报错）.safetensors` -> превью `Minimax H3真实电影质感V0.1（解决张量报错）.preview.jpg` (или `.png` / `.webp`)
- `minimax_h3_character_swap_v1.1_ref2va_fro.safetensors` -> превью `minimax_h3_character_swap_v1.1_ref2va_fro.preview.jpg` (или `.png` / `.webp`)
- `PenisV2_minimax-h3_epoch60.safetensors` -> превью `PenisV2_minimax-h3_epoch60.preview.jpg` (или `.png` / `.webp`)
- `PLORA_H3_V2-step00006300.safetensors` -> превью `PLORA_H3_V2-step00006300.preview.jpg` (или `.png` / `.webp`)
- `SynthPussy_MinimaxH3_v1.safetensors` -> превью `SynthPussy_MinimaxH3_v1.preview.jpg` (или `.png` / `.webp`)
