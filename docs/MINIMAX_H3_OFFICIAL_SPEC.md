# MiniMax H3 — Официальные спецификации, инструкции и аудит для XAXiX Studio

> **Назначение документа:** главный технический справочник для разработки и настройки всех 4 видеорежимов XAXiX Studio (`T2V`, `I2V`, `FL2VA`, `Ref2VA`), видео-скиллов ИИ-агента, генератора карт персонажей и ускорения `CodecOPSD`.
> **Первоисточники:**
> - Официальный репозиторий: `MiniMaxAI/MiniMax-H3` (`docs/VIDEO_PROMPT_WRITING_GUIDE_base_en.md`, `docs/VIDEO_PROMPT_WRITING_GUIDE_ref_en.md`)
> - Нативные ноды ComfyUI (локально проверено в `G:\XAXiX_Workspace\comfyui\ComfyUI\comfy_extras\nodes_minimax_h3.py`)
> - `docs/FUTURE_IMPROVEMENTS.md` (раздел 7 — `CodecOPSD`)

---

## 1. Архитектура и технические инварианты (из `nodes_minimax_h3.py`)

| Параметр | Официальное значение / Инвариант | Примечание для XAXiX Studio |
|---|---|---|
| **Архитектура** | 33B Packed-DiT + `Qwen3-VL-32B` (text/vision encoder) + Video VAE (24 ch, stride 16) + Audio VAE (32 ch, 32 kHz stereo) | Единый проход: видео и стерео-аудио генерируются синхронно в `NestedTensor((video, audio))` |
| **Нативный FPS** | **24 FPS** (аудио-латент: 40 FPS) | Все расчёты длительности и таймкодов ведутся строго под `24 FPS` |
| **Сетка кадров (`length`)** | **`17k + 5`** (`5, 22, 39, 56, 73, 90, 107, 124, 141, 158, 175, 192, ..., 362`) | Обученный диапазон: **~5–15 сек** (`124–362` кадра). `124 ≈ 5.17с`, `192 ≈ 8.0с`, `243 ≈ 10.1с`, `362 ≈ 15.08с` |
| **Кратность разрешения** | **`32 px`** (`CANVAS_MULTIPLE = 32`) | Базовая короткая сторона `768 px`, рекомендуемый потолок базового прохода `768 × 1344` (~1.03 МП). Для FullHD/2K использовать 2-й проход (Latent Upscaler / RTX VSR / SeedVR2) |
| **Форматы кадра** | `16:9`, `9:16`, `1:1`, `4:3`, `3:4`, `21:9` | `adapt_canvas` в ComfyUI автоматически ограничивает площадь до `768 × 1344` с округлением к `32` |
| **Сэмплинг (наш стек `10Eros-Max / TriPRISM Turbo`)** | **8 шагов, `CFG = 1.0`** (`BasicGuider`), `euler` + `beta` + `MiniMaxH3SigmaShift` | **ВАЖНО:** при `CFG = 1.0` используется `BasicGuider`, поэтому **негативный промпт НЕ работает**. Все ограничения (в т.ч. SFW-защита) задаются только позитивным промптом и фильтрацией LoRA. (Для базовой не-Turbo модели: 20–30 шагов, CFG 3.5–6.0, `CFGGuider`) |
| **Синхронный звук** | **32 kHz stereo** | При `CFG = 1.0` звук управляется полями `overall_soundscape`, `non_diegetic_music` и диалогами `<d>` в промпте |

---

## 2. Лимиты референсов в `MiniMaxH3ReferenceToVideo` (`Ref2VA`)

Из схемы нативной ноды `MiniMaxH3ReferenceToVideo` (`nodes_minimax_h3.py:260-382`):

| Тип референса | Пины ComfyUI (1-based) | Макс. кол-во | Тег в промпте | Особенности и ограничения |
|---|---|---|---|---|
| **Изображения** | `ref_image_1 .. ref_image_9` | **до 9** | `<Picture 1> .. <Picture 9>` | Режим `ref_image_size`: `"match"` (даунскейл до площади кадра — быстрее) или `"max"` (короткая сторона до `2048 px` — лучше детали лица, но в несколько раз медленнее) |
| **Видеоклипы** | `ref_video_1 .. ref_video_3` | **до 3** | `<Video 1> .. <Video 3>` | 24 fps, **2–15 сек** (мин. 5 кадров, обрезается по `17k + 5` и по длине целевого видео). Qwen-энкодер видит видео на 2 fps с таймкодами. Сильно увеличивает VRAM и время (решается через **CodecOPSD**) |
| **Звук из реф-видео** | `ref_video_audio_1 .. ref_video_audio_3` | **до 3** | `<Audio j>` (парный к `ref_video_N`) | Нумеруется **перед** своим `<Video k>` в общем порядке `<Audio j>` |
| **Отдельное аудио** | `ref_audio_1 .. ref_audio_3` | **до 3** | `<Audio j>` | Голос/тембр, музыка, SFX, ритм. Автоматически ресемплируется в `32 kHz` |
| **Общий лимит** | Все типы суммарно | **до 12 файлов** | — | Рекомендация для локальных GPU (16 GB VRAM): **1–4 фото + 0–1 видео + 0–1 аудио** (либо включать `CodecOPSD` при видеореференсах) |

**Порядок индексации токенов внутри ComfyUI (`nodes_minimax_h3.py:263-266`):**
1. Сначала все `ref_image_1..9` → `<Picture 1..N>`
2. Затем `ref_video_1..3` → для каждого видео с дорожкой `ref_video_audio_k` сначала регистрируется его `<Audio j>`, затем `<Video k>`
3. Затем самостоятельные `ref_audio_1..3` → следующие по порядку `<Audio j>`

> **Дополнительная нода `MiniMaxH3AddGuide`:** позволяет «прибить» картинку, короткий клип (`17k+5` кадров) или аудиодорожку к **любому кадру `frame_idx`** (включая отрицательный индекс с конца видео) — полезно для продолжения клипов и точной привязки ключевых кадров.

---

## 3. Карты персонажей (Character Sheets): что лучше всего воспринимает MiniMax H3

### Вывод по результатам официальных гайдов и практики сообщества
1. **Отдельные чистые кадры (3–5 ракурсов) ЗНАЧИТЕЛЬНО лучше, чем 1 коллаж 4-в-1:**
   - В режиме `ref_image_size = "match"` (по умолчанию ради скорости и VRAM) каждая входная картинка масштабируется до площади кадра видео (`~896×512` или `~1344×768`).
   - Если подать **1 горизонтальный коллаж 4-в-1**, на каждую панель и лицо остаётся в ~4 раза меньше пикселей → лицо замыливается и дрейфует, а модель иногда «подхватывает» белые границы сетки.
   - Если подать **3–4 отдельных чистых кадра** в `ref_image_1..4` и связать их в `subject_definitions` под одним `<Subject 1>`:
     ```text
     <Subject 1> is the woman shown across <Picture 1>, <Picture 2>, and <Picture 3>, with ...
     ```
     (прямой паттерн из официального примера `VIDEO_PROMPT_WRITING_GUIDE_ref_en.md`!), каждый ракурс получает полный бюджет пикселей.
2. **Оптимальный набор ракурсов для персонажа в MiniMax H3 (3–4 отдельных фото):**
   - `<Picture 1>`: **Крупный план лица (Neutral Close-Up)** — прямой взгляд, ровный свет, чёткие черты лица, причёска.
   - `<Picture 2>`: **В полный рост спереди (Full-Body Front)** — пропорции тела, рост, одежда, обувь.
   - `<Picture 3>`: **Ракурс 3/4 или профиль (Three-Quarter / Side)** — объём носа, скул, причёски.
   - `<Picture 4>` *(опционально)*: **Вид со спины (Back View)** — если важна причёска сзади или детали костюма.
3. **Когда допустим единый лист-коллаж:**
   - Если используется один готовый коллаж из вкладки «Карта персонажа», желательно:
     - либо сохранять/передавать в `Ref2VA` **исходные отдельные панели** (наш `character_sheet.rs` уже рендерит их покадрово!),
     - либо при подаче коллажа 1 файлом переключать `ref_image_size = "max"` (для 1 файла это приемлемо по скорости) и явно писать в промпте, что это только референс внешности персонажа (без белого студийного фона и без коллажа).

---

## 4. Официальные правила написания промптов для MiniMax H3

### 4.1. Общие правила для всех 4 режимов
- **Язык:** весь каркас, описания сцен, камеры и звука — строго на **английском (English)**.
- **Диалоги и текст на экране:** сохраняются **на языке оригинала** (русский, английский и т.д., без перевода!):
  - Диалог: `<Subject 1> (S1)` или `The young woman with a calm voice (S1) says: <d>[Russian] Привет, как дела?</d>`
  - Закадровый голос (voiceover): `The man (S1) says in an off-screen voiceover: <d>[Russian] Я всё помню.</d> while his lips remain completely closed.`
  - Текст на экране (вывески, таблички): в двойных кавычках `"ОТКРЫТО"`, без перевода.
  - Перенос речи через склейку кадров: `<scenetrans>` + фраза `continues seamlessly across the cut`.
- **Кадры и таймкоды:**
  - `[Shot 1]` — **без таймкода**!
  - `[Shot 2] At 00:03.500, the camera cuts to...` — строго возрастающие таймкоды в пределах длительности клипа.
- **Официальный словарь движений камеры (`Motion Type + Amplitude + Speed`):**
  - Типы: `Zoom In / Zoom Out`, `Push In / Pull Out`, `Pan Left / Pan Right`, `Truck Left / Truck Right`, `Tilt Up / Tilt Down`, `Pedestal Up / Pedestal Down`, `Arc Shot`, `Tracking Shot`, `Static Shot`, `Shake Slightly / Shake Strongly`, `POV`, `Roll Clockwise / Roll Counterclockwise`.
  - Амплитуда (опционально): `with small amplitude` / `with large amplitude`.
  - Скорость (опционально): `at slow speed` / `at fast speed`.
  - Пишется **естественной английской фразой внутри шота** (например: `The camera pushes in with small amplitude at slow speed toward...` или `The camera holds a static shot...`), а НЕ списком тегов в конце.
- **Звук разделён на 2 независимых блока:**
  - `overall_soundscape:` — 1–4 предложения: эмбиент, физические звуки (шаги, ветер, дождь, шорох одежды, дыхание/смех). **Без диалогов и без закадровой музыки.** `N/A` — только если пользователь явно просил полную тишину.
  - `non_diegetic_music:` — 1–3 предложения: только закадровая музыка (инструменты, темп, ритм, динамика; без абстрактных эмоций). `N/A` — если музыки нет.

### 4.2. Формат базовых режимов (`T2V`, `I2V`, `FL2VA`)

**1) T2V (Text-to-Video Audio)** — без строки выравнивания:
```text
integrated_multimodal_description: [Shot 1] Live-action, cinematic, ...

overall_soundscape: ...

non_diegetic_music: ...
```

**2) I2V (Image-to-Video Audio)** — обязательная 1-я строка + пустая строка:
```text
For the target video, at 0.00 seconds into the target video, <Picture 1> (from [Shot 1]) is fully referenced.

integrated_multimodal_description: [Shot 1] Live-action, cinematic, ... (якорь первого кадра -> начало действия -> развитие -> реакция)

overall_soundscape: ...

non_diegetic_music: ...
```

**3) FL2VA (First & Last Frame to Video Audio)** — обязательная 1-я строка с длительностью `S.SS` + пустая строка:
```text
How the reference pictures align with the target video — Picture 1 (from Shot 1) aligns with the 0.00-second mark of the target video; Picture 2 (from Shot 1) aligns with the 5.17-second mark of the target video.

integrated_multimodal_description: [Shot 1] Live-action, cinematic, ... (предпочтителен 1 непрерывный шот: состояние Picture 1 -> плавный путь изменения -> приземление в точную композицию Picture 2)

overall_soundscape: ...

non_diegetic_music: ...
```

### 4.3. Формат полного референса (`Ref2VA`) — строгие 6 секций
```text
subject_definitions:
<Subject 1> is the young woman shown across <Picture 1> and <Picture 2>, with ...
<Subject 2> is the café interior in <Picture 3>, featuring ...
<Video 1> is the motion/camera reference video...
<Audio 1> is the voice-timbre reference for <Subject 1> (S1).

summary:
[reference generation + audio reference] One concise paragraph describing the scene and asset roles.

retention_analysis:
<Subject 1> (appears in [Shot 1]): fully_preserved - ...
<Audio 1>: reference - ...

detailed_description:
The target video is in a cinematic live-action style with natural lighting.
[Shot 1] ...

overall_soundscape:
...

non_diegetic_music:
N/A
```
- **Допустимые префиксы задач в `summary`:** `reference generation`, `keyframe completion`, `video editing`, `video continuation`, `audio reuse`, `audio reference` (комбинируются через ` + `).
- **Допустимые маркеры в `retention_analysis`:**
  - Визуал (`<Subject N>`, `<Picture N>`, `<Video N>`): `fully_preserved`, `partially_preserved`, `attribute_transfer`, `weak_reference`.
  - Аудио (`<Audio N>`): `fully_copy`, `partially_copy`, `reference`, `weak_reference`.

---

## 5. Аудит текущего состояния XAXiX Studio (что не соответствует спецификации)

1. **Промпт-скиллы (`resources/ai_skills/video_*/SKILL.md`) и `prompt_agent.rs`:**
   - Сейчас все 4 видео-скилла пишут 1 плоский абзац без официальных секций (`integrated_multimodal_description`, `overall_soundscape`, `non_diegetic_music`, `subject_definitions`, `summary`, `retention_analysis`, `detailed_description`), без строки выравнивания I2VA/FL2VA, без `<Picture N>` / `<Subject N>` / `<Video N>` / `<Audio N>` и без синтаксиса диалогов `(S1) <d>[Russian] ...</d>`.
   - В `video_txt2vid/SKILL.md` всё ещё прописан `negative_prompt`, который игнорируется в `BasicGuider` при `CFG = 1.0`.
2. **Воркфлоу `Ref2VA` (`workflows_video.rs` + UI):**
   - Сейчас в `build_ref2va_workflow` подключены только `ref_image_1..9` и **1** `ref_audio_1`.
   - **Не подключены:** `ref_video_1..3`, `ref_video_audio_1..3` и `ref_audio_2..3`, а также выбор `ref_image_size` (`match` vs `max`).
3. **Ускорение видеореференсов (`CodecOPSD`):**
   - Как зафиксировано в `docs/FUTURE_IMPROVEMENTS.md` (раздел 7), при добавлении **видеореференсов** в `Ref2VA` крайне желательно предусмотреть опциональную интеграцию **`Kiteretsu77/CodecOPSD`** + `CodecOPSD-H3-Ref2VA` LoRA (~2.6 ГБ) для ускорения денойзинга в **1.9×–8×** и экономии VRAM.
4. **Карты персонажей (`character_sheet.rs` + `CharacterManagerView`):**
   - Сейчас при создании карты персонажа сохраняется только итоговый 4-панельный коллаж. Для максимальной точности лица в `MiniMax H3 Ref2VA` стоит либо сохранять также отдельные чистые панели (или автонарезать карту на 3–4 отдельных `<Picture 1..4>`), либо давать выбор `ref_image_size = "max"` для единой карты.
5. **Отображение длительности:**
   - В `workflows_video.rs` `compute_minimax_length` уже учитывает `17k + 5` (5–15 сек), нужно синхронизировать точный расчёт `S.SS` (например, `5.17`, `8.00`, `10.13`) с промпт-агентом для строки выравнивания `FL2VA` и таймкодов `[Shot N]`.
