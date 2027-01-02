#!/usr/bin/env python3
"""
XAXiX Studio — Automated User Manual PDF Builder.

Captures live screenshots from the running XAXiX Studio window via local QA API
(http://127.0.0.1:8190 + Win32 PrintWindow), applies temporary CSS blur over user
media thumbnails for privacy, embeds official SVG diagrams from public/guides/,
builds a print-ready HTML document, and renders it to PDF using headless Edge/Chrome.

Architecture supports future `--lang en` expansion.
"""

from __future__ import annotations

import argparse
import base64
import json
import os
import re
import subprocess
import sys
import time
import urllib.request
from pathlib import Path

from PIL import Image

REPO_ROOT = Path(__file__).resolve().parent.parent
sys.path.insert(0, str(REPO_ROOT / "scripts"))
import qa_gui  # noqa: E402

TEMP_DIR = Path(r"G:\XAXiX_Workspace\temp\manual_build")
API_BASE = "http://127.0.0.1:8190"

PRIVACY_CSS = """
/* Blur user-owned media thumbnails & previews during manual screenshot capture */
img[src*="asset.localhost"],
img[src*="outputs"],
img[src*="characters"],
img[src*="director"],
img[src*="thumbnails"],
img[src*="temp/"],
img[src*="temp%5C"],
img[src*="blob:"],
video {
  filter: blur(16px) !important;
  transform: scale(1.06) !important;
}
/* Hide dev QA API badge in header for clean user-facing screenshots */
header [title*="8190"],
header [title*="QA API"],
[data-manual-hide="1"] {
  display: none !important;
}
"""

GUIDE_SVGS = [
    ("txt2img_1", "public/guides/txt2img/step1.svg"),
    ("ref2img_1", "public/guides/ref2img/step1.svg"),
    ("edit_2", "public/guides/edit/step2.svg"),
    ("charsheet_1", "public/guides/charsheet/step1.svg"),
    ("txt2vid_2", "public/guides/txt2vid/step2.svg"),
    ("first_last_1", "public/guides/first_last/step1.svg"),
    ("ref2va_1", "public/guides/ref2va/step1.svg"),
    ("remaster2k_1", "public/guides/remaster2k/step1.svg"),
    ("charswap_1", "public/guides/charswap/step1_video_hero.svg"),
    ("charswap_3", "public/guides/charswap/step3_mask_tools.svg"),
]

SCREENS = [
    ("01_wizard", "Мастер установки"),
    ("02_images_txt2img", "Изображения → Изображение по тексту"),
    ("03_images_ref2img", "Изображения → Изображение по референсам"),
    ("04_images_edit", "Изображения → Редактирование изображения"),
    ("05_images_charsheet", "Изображения → Создание карты персонажа"),
    ("06_images_presets", "Изображения → Пресеты"),
    ("07_videos_txt2vid", "Видео → Видео по тексту"),
    ("08_videos_ref2va", "Видео → Видео по референсам"),
    ("09_videos_charswap", "Видео → Замена персонажа в видео"),
    ("10_director", "Режиссёр / Клипы — Шаг 1"),
    ("10b_director_step3", "Режиссёр / Клипы — Шаг 3 (Раскадровка и съёмка)"),
    ("10c_director_step4", "Режиссёр / Клипы — Шаг 4 (Монтаж и экспорт)"),
    ("11_gallery", "Галерея"),
    ("12_loras", "Менеджер LoRA"),
    ("13_settings", "Настройки → Основные"),
    ("14_settings_skills", "Настройки → Правила ИИ-помощника"),
    ("15_assistant", "Ассистент (ИИ-помощник)"),
    ("16_settings_watermark", "Настройки → Подпись"),
]


def read_app_version() -> str:
    pkg = json.loads((REPO_ROOT / "package.json").read_text(encoding="utf-8"))
    return str(pkg.get("version", "0.0.0"))


def check_qa_health() -> dict:
    with urllib.request.urlopen(f"{API_BASE}/api/qa/health", timeout=4) as resp:
        return json.loads(resp.read().decode("utf-8"))


def eval_val(js: str, timeout_sec: int = 15):
    res = qa_gui.qa_eval(js, timeout_sec=timeout_sec)
    if isinstance(res, dict) and "value" in res:
        return res["value"]
    return res


def click_text(labels: list[str], exact: bool = True) -> bool:
    js = f"""(() => {{
        const labels = {json.dumps(labels, ensure_ascii=False)};
        const exact = {json.dumps(exact)};
        const els = Array.from(document.querySelectorAll('button, [role="tab"], [role="button"], a'));
        for (const want of labels) {{
            const wl = want.toLowerCase();
            for (const el of els) {{
                const r = el.getBoundingClientRect();
                if (r.width <= 0 || r.height <= 0) continue;
                const txt = (el.innerText || el.textContent || '').replace(/\\s+/g, ' ').trim().toLowerCase();
                const aria = (el.getAttribute('aria-label') || '').trim().toLowerCase();
                const title = (el.getAttribute('title') || '').trim().toLowerCase();
                const hit = exact
                    ? (txt === wl || aria === wl || title === wl)
                    : (txt.includes(wl) || aria.includes(wl) || title.includes(wl));
                if (hit) {{
                    el.scrollIntoView({{ block: 'nearest', inline: 'nearest' }});
                    el.click();
                    return {{ ok: true, matched: want, text: txt }};
                }}
            }}
        }}
        return {{ ok: false, labels }};
    }})()"""
    out = eval_val(js)
    return bool(isinstance(out, dict) and out.get("ok"))


def close_modals() -> None:
    eval_val(
        """(() => {
            for (let i = 0; i < 3; i++) {
                window.dispatchEvent(new KeyboardEvent('keydown', { key: 'Escape', bubbles: true, cancelable: true }));
            }
            return true;
        })()"""
    )
    time.sleep(0.2)


def get_lang() -> str:
    val = eval_val("(() => localStorage.getItem('xaxix_ui_lang') || 'ru')()")
    return str(val or "ru")


def set_lang(target: str) -> None:
    target = "en" if target.lower().startswith("en") else "ru"
    if get_lang() == target:
        return
    eval_val(
        f"""(() => {{
            const wanted = {json.dumps(target)};
            const btns = Array.from(document.querySelectorAll('aside button, nav button, button'));
            const toggle = btns.find(b => {{
                const r = b.getBoundingClientRect();
                if (r.width === 0 || r.height === 0) return false;
                const txt = (b.innerText || '').trim();
                const title = (b.getAttribute('title') || '').toLowerCase();
                if (wanted === 'ru' && (txt === 'RU' || txt === 'English' || title.includes('русский'))) return true;
                if (wanted === 'en' && (txt === 'EN' || txt === 'Русский' || title.includes('english'))) return true;
                return false;
            }});
            if (toggle) {{ toggle.click(); return 'clicked'; }}
            localStorage.setItem('xaxix_ui_lang', wanted);
            window.dispatchEvent(new Event('storage'));
            return 'storage';
        }})()"""
    )
    time.sleep(0.6)


def get_theme() -> str:
    val = eval_val("(() => document.documentElement.getAttribute('data-theme') || localStorage.getItem('xaxix_theme') || 'ph-dark')()")
    return str(val or "ph-dark")


def set_theme(theme_id: str) -> None:
    eval_val(
        f"""(() => {{
            document.documentElement.setAttribute('data-theme', {json.dumps(theme_id)});
            localStorage.setItem('xaxix_theme', {json.dumps(theme_id)});
            return true;
        }})()"""
    )
    time.sleep(0.25)


def inject_privacy_css() -> None:
    eval_val(
        f"""(() => {{
            let st = document.getElementById('__manual_privacy_css');
            if (!st) {{
                st = document.createElement('style');
                st.id = '__manual_privacy_css';
                document.head.appendChild(st);
            }}
            st.textContent = {json.dumps(PRIVACY_CSS)};
            // Also tag QA API badge element in header even if title attribute is localized
            for (const el of document.querySelectorAll('header span, header div')) {{
                const txt = (el.textContent || '').trim();
                if (txt === 'QA API: 8190') {{
                    const container = el.closest('div[title], button, div');
                    if (container) container.setAttribute('data-manual-hide', '1');
                }}
            }}
            return true;
        }})()"""
    )
    time.sleep(0.25)


def remove_privacy_css() -> None:
    eval_val(
        """(() => {
            const st = document.getElementById('__manual_privacy_css');
            if (st) st.remove();
            for (const el of document.querySelectorAll('[data-manual-hide="1"]')) {
                el.removeAttribute('data-manual-hide');
            }
            return true;
        })()"""
    )


def ensure_not_wizard() -> None:
    # If currently on Wizard screen, click "В студию" / "Открыть студию"
    click_text(["В студию", "Открыть студию", "Open Studio", "To Studio"], exact=False)
    time.sleep(0.45)


def is_valid_screenshot(path: Path) -> bool:
    if not path.is_file() or path.stat().st_size < 10_000:
        return False
    with Image.open(path) as img:
        w, h = img.size
        if w < 800 or h < 500:
            return False
        extrema = img.convert("RGB").getextrema()
        if all(lo == hi for lo, hi in extrema):
            return False
    return True


def find_exact_xaxix_hwnd() -> int:
    import ctypes
    from ctypes import wintypes

    user32 = ctypes.windll.user32
    exact: list[int] = []
    fallback: list[int] = []
    EnumWindowsProc = ctypes.WINFUNCTYPE(wintypes.BOOL, wintypes.HWND, wintypes.LPARAM)

    def callback(hwnd, _lparam):
        if not user32.IsWindowVisible(hwnd):
            return True
        length = user32.GetWindowTextLengthW(hwnd)
        if length <= 0:
            return True
        buf = ctypes.create_unicode_buffer(length + 1)
        user32.GetWindowTextW(hwnd, buf, length + 1)
        title = buf.value.strip()
        if title == "XAXiX Studio":
            exact.append(hwnd)
        elif title.startswith("XAXiX Studio") and "Project" not in title and "Dev QA" not in title and "Init" not in title:
            fallback.append(hwnd)
        return True

    user32.EnumWindows(EnumWindowsProc(callback), 0)
    if exact:
        return exact[0]
    if fallback:
        return fallback[0]
    raise RuntimeError("Visible 'XAXiX Studio' app window (exact title) not found.")


def capture_hwnd_png(hwnd: int, out_path: Path) -> dict:
    import ctypes
    from ctypes import wintypes
    from PIL import ImageGrab

    user32 = ctypes.windll.user32
    gdi32 = ctypes.windll.gdi32
    try:
        user32.SetProcessDPIAware()
    except Exception:
        pass

    rect = wintypes.RECT()
    user32.GetWindowRect(hwnd, ctypes.byref(rect))
    width = max(1, rect.right - rect.left)
    height = max(1, rect.bottom - rect.top)

    hwnd_dc = user32.GetWindowDC(hwnd)
    mem_dc = gdi32.CreateCompatibleDC(hwnd_dc)
    bmp = gdi32.CreateCompatibleBitmap(hwnd_dc, width, height)
    old_bmp = gdi32.SelectObject(mem_dc, bmp)

    PW_RENDERFULLCONTENT = 2
    ok = user32.PrintWindow(hwnd, mem_dc, PW_RENDERFULLCONTENT)
    if not ok:
        ok = user32.PrintWindow(hwnd, mem_dc, 0)

    class BITMAPINFOHEADER(ctypes.Structure):
        _fields_ = [
            ("biSize", wintypes.DWORD),
            ("biWidth", wintypes.LONG),
            ("biHeight", wintypes.LONG),
            ("biPlanes", wintypes.WORD),
            ("biBitCount", wintypes.WORD),
            ("biCompression", wintypes.DWORD),
            ("biSizeImage", wintypes.DWORD),
            ("biXPelsPerMeter", wintypes.LONG),
            ("biYPelsPerMeter", wintypes.LONG),
            ("biClrUsed", wintypes.DWORD),
            ("biClrImportant", wintypes.DWORD),
        ]

    bmi = BITMAPINFOHEADER()
    bmi.biSize = ctypes.sizeof(BITMAPINFOHEADER)
    bmi.biWidth = width
    bmi.biHeight = -height
    bmi.biPlanes = 1
    bmi.biBitCount = 32
    bmi.biCompression = 0

    buf = ctypes.create_string_buffer(width * height * 4)
    gdi32.GetDIBits(mem_dc, bmp, 0, height, buf, ctypes.byref(bmi), 0)

    gdi32.SelectObject(mem_dc, old_bmp)
    gdi32.DeleteObject(bmp)
    gdi32.DeleteDC(mem_dc)
    user32.ReleaseDC(hwnd, hwnd_dc)

    img = Image.frombuffer("RGBA", (width, height), buf, "raw", "BGRA", 0, 1).convert("RGB")
    if not ok or img.getextrema() == ((0, 0), (0, 0), (0, 0)):
        try:
            user32.SetForegroundWindow(hwnd)
        except Exception:
            pass
        time.sleep(0.15)
        img = ImageGrab.grab(bbox=(rect.left, rect.top, rect.right, rect.bottom))
    out_path.parent.mkdir(parents=True, exist_ok=True)
    img.save(out_path, format="PNG")
    return {"ok": True, "path": str(out_path), "width": img.width, "height": img.height, "printWindowOk": bool(ok)}


def capture_screen(shot_dir: Path, name: str, wait_sec: float = 0.55) -> dict:
    time.sleep(wait_sec)
    out = shot_dir / f"{name}.png"
    hwnd = find_exact_xaxix_hwnd()
    info = capture_hwnd_png(hwnd, out)
    if not is_valid_screenshot(out):
        time.sleep(0.5)
        info = capture_hwnd_png(hwnd, out)
    if not is_valid_screenshot(out):
        raise RuntimeError(f"Captured screenshot {name} is empty, black, or too small: {info}")
    return {"name": name, "path": str(out), "width": info["width"], "height": info["height"], "bytes": out.stat().st_size}


def capture_all_screenshots(shot_dir: Path, lang: str) -> list[dict]:
    shot_dir.mkdir(parents=True, exist_ok=True)
    orig_lang = get_lang()
    orig_theme = get_theme()
    captured: list[dict] = []

    try:
        close_modals()
        set_lang(lang)
        set_theme("ph-dark")
        inject_privacy_css()

        # 1. Wizard
        ensure_not_wizard()
        click_text(["Мастер установки"], exact=False)
        captured.append(capture_screen(shot_dir, "01_wizard", 0.65))
        ensure_not_wizard()

        # 2. Images -> Text to Image
        click_text(["Изображения"], exact=True)
        time.sleep(0.35)
        click_text(["Изображение по тексту"], exact=False)
        captured.append(capture_screen(shot_dir, "02_images_txt2img", 0.55))

        # 3. Images -> Ref2Img
        click_text(["Изображение по референсам"], exact=False)
        captured.append(capture_screen(shot_dir, "03_images_ref2img", 0.5))

        # 4. Images -> Edit
        click_text(["Редактирование изображения"], exact=False)
        captured.append(capture_screen(shot_dir, "04_images_edit", 0.5))

        # 5. Images -> Character Sheet
        click_text(["Создание карты персонажа"], exact=False)
        captured.append(capture_screen(shot_dir, "05_images_charsheet", 0.5))

        # 6. Images -> Presets
        click_text(["Пресеты"], exact=False)
        captured.append(capture_screen(shot_dir, "06_images_presets", 0.5))

        # 7. Videos -> Text to Video
        click_text(["Видео"], exact=True)
        time.sleep(0.35)
        click_text(["Видео по тексту"], exact=False)
        captured.append(capture_screen(shot_dir, "07_videos_txt2vid", 0.55))

        # 8. Videos -> Ref2VA
        click_text(["Видео по референсам"], exact=False)
        captured.append(capture_screen(shot_dir, "08_videos_ref2va", 0.55))

        # 9. Videos -> Character Swap
        click_text(["Замена персонажа"], exact=False)
        captured.append(capture_screen(shot_dir, "09_videos_charswap", 0.6))

        # 10. Director (Step 1 + Step 3 + Step 4 if project stepper is available)
        click_text(["Режиссёр / Клипы", "Режиссёр"], exact=False)
        captured.append(capture_screen(shot_dir, "10_director", 0.65))
        if click_text(["Раскадровка и съёмка", "Раскадровка"], exact=False):
            captured.append(capture_screen(shot_dir, "10b_director_step3", 0.6))
        if click_text(["Монтаж и экспорт", "Монтаж"], exact=False):
            captured.append(capture_screen(shot_dir, "10c_director_step4", 0.6))

        # 11. Gallery
        click_text(["Галерея"], exact=True)
        captured.append(capture_screen(shot_dir, "11_gallery", 0.7))

        # 12. LoRA Manager
        click_text(["Менеджер LoRA"], exact=False)
        captured.append(capture_screen(shot_dir, "12_loras", 0.7))

        # 13. Settings -> General
        click_text(["Настройки"], exact=True)
        time.sleep(0.4)
        click_text(["Основные"], exact=False)
        captured.append(capture_screen(shot_dir, "13_settings", 0.55))

        # 14. Settings -> AI Assistant Rules
        click_text(["Правила ИИ-помощника"], exact=False)
        captured.append(capture_screen(shot_dir, "14_settings_skills", 0.55))

        # 16. Settings -> Watermark
        if click_text(["Подпись"], exact=True):
            captured.append(capture_screen(shot_dir, "16_settings_watermark", 0.55))

        # 15. Assistant (new section)
        if click_text(["Ассистент"], exact=True):
            captured.append(capture_screen(shot_dir, "15_assistant", 0.65))

    finally:
        try:
            close_modals()
            remove_privacy_css()
            ensure_not_wizard()
            set_theme(orig_theme)
            set_lang(orig_lang)
            click_text(["Изображения", "Images"], exact=True)
            time.sleep(0.2)
            click_text(["Изображение по тексту", "Text to Image"], exact=False)
        except Exception as e:
            print(f"WARN: cleanup error: {e}", file=sys.stderr)

    return captured


def img_to_data_uri(path: Path) -> str:
    raw = path.read_bytes()
    b64 = base64.b64encode(raw).decode("ascii")
    mime = "image/svg+xml" if path.suffix.lower() == ".svg" else "image/png"
    return f"data:{mime};base64,{b64}"


def render_svg_card(svg_path: Path, caption: str) -> str:
    if not svg_path.is_file():
        raise FileNotFoundError(f"Missing SVG guide asset: {svg_path}")
    uri = img_to_data_uri(svg_path)
    return f"""
    <figure class="guide-svg-card">
      <div class="svg-frame"><img src="{uri}" alt="{caption}" /></div>
      <figcaption>{caption}</figcaption>
    </figure>"""


EN_REPO_SCREENSHOT_MAP = {
    "01_wizard": "07_wizard.png",
    "02_images_txt2img": "01_photo_studio.png",
    "06_images_presets": "02_smart_presets.png",
    "07_videos_txt2vid": "03_video_studio.png",
    "10_director": "04_director.png",
    "15_assistant": "05_assistant.png",
    "16_settings_watermark": "06_watermark.png",
}


def resolve_shot_path(shot_dir: Path, name: str, lang: str = "ru") -> Path | None:
    p = shot_dir / f"{name}.png"
    if p.is_file():
        return p
    if lang == "en":
        mapped = EN_REPO_SCREENSHOT_MAP.get(name)
        if mapped:
            en_p = REPO_ROOT / "docs" / "screenshots" / "en" / mapped
            if en_p.is_file():
                return en_p
        ru_fallback = TEMP_DIR / "screenshots_ru" / f"{name}.png"
        if ru_fallback.is_file():
            return ru_fallback
    return None


def render_shot(shot_dir: Path, name: str, caption: str, lang: str = "ru") -> str:
    p = resolve_shot_path(shot_dir, name, lang)
    if p is None:
        raise FileNotFoundError(f"Missing screenshot: {shot_dir / f'{name}.png'}")
    uri = img_to_data_uri(p)
    return f"""
    <figure class="shot">
      <div class="shot-frame"><img src="{uri}" alt="{caption}" /></div>
      <figcaption>{caption}</figcaption>
    </figure>"""


def build_html_ru(version: str, shot_dir: Path) -> str:
    logo_uri = img_to_data_uri(REPO_ROOT / "resources" / "xaxix_studio_logo.svg")
    svgs = {k: REPO_ROOT / rel for k, rel in GUIDE_SVGS}

    def shot(name: str, cap: str) -> str:
        return render_shot(shot_dir, name, cap)

    def shot_opt(name: str, cap: str) -> str:
        if (shot_dir / f"{name}.png").is_file():
            return render_shot(shot_dir, name, cap)
        return ""

    def gsvg(key: str, cap: str) -> str:
        return render_svg_card(svgs[key], cap)

    today = time.strftime("%d.%m.%Y")

    return f"""<!DOCTYPE html>
<html lang="ru">
<head>
<meta charset="utf-8" />
<title>XAXiX Studio — Руководство пользователя (v{version})</title>
<style>
  @page {{
    size: A4 portrait;
    margin: 16mm 15mm 18mm 15mm;
    @bottom-left {{
      content: "XAXiX Studio v{version} · Руководство пользователя";
      font-family: "Segoe UI", Arial, sans-serif;
      font-size: 8.5pt;
      color: #6b7280;
    }}
    @bottom-right {{
      content: "Стр. " counter(page) " из " counter(pages);
      font-family: "Segoe UI", Arial, sans-serif;
      font-size: 8.5pt;
      font-weight: 600;
      color: #374151;
    }}
  }}
  @page :first {{
    margin: 0;
    @bottom-left {{ content: none; }}
    @bottom-right {{ content: none; }}
  }}
  * {{ box-sizing: border-box; }}
  body {{
    font-family: "Segoe UI", "Inter", Arial, sans-serif;
    color: #18181b;
    background: #ffffff;
    font-size: 9.8pt;
    line-height: 1.52;
    margin: 0;
    padding: 0;
  }}
  .cover {{
    width: 210mm;
    height: 297mm;
    background: radial-gradient(circle at 82% 18%, rgba(249,115,22,0.18), transparent 45%),
                linear-gradient(155deg, #09090b 0%, #141417 58%, #1c1917 100%);
    color: #f4f4f5;
    padding: 26mm 22mm 22mm 22mm;
    display: flex;
    flex-direction: column;
    justify-content: space-between;
    page-break-after: always;
  }}
  .cover-top {{
    display: flex;
    align-items: center;
    justify-content: space-between;
  }}
  .cover-brand {{
    display: flex;
    align-items: center;
    gap: 14px;
  }}
  .cover-brand img {{
    width: 56px;
    height: 56px;
    border-radius: 12px;
  }}
  .cover-brand-name {{
    font-size: 20pt;
    font-weight: 800;
    letter-spacing: -0.02em;
  }}
  .cover-brand-name span {{ color: #f97316; }}
  .version-pill {{
    background: rgba(249,115,22,0.16);
    border: 1px solid rgba(249,115,22,0.55);
    color: #fdba74;
    padding: 6px 14px;
    border-radius: 999px;
    font-size: 9.5pt;
    font-weight: 700;
  }}
  .cover-hero {{
    margin-top: 28mm;
  }}
  .cover-kicker {{
    text-transform: uppercase;
    letter-spacing: 0.14em;
    font-size: 9pt;
    font-weight: 700;
    color: #f97316;
    margin-bottom: 10px;
  }}
  .cover h1 {{
    font-size: 38pt;
    line-height: 1.08;
    margin: 0 0 16px 0;
    font-weight: 800;
    letter-spacing: -0.03em;
    color: #ffffff;
  }}
  .cover-sub {{
    font-size: 13pt;
    line-height: 1.5;
    color: #d4d4d8;
    max-width: 148mm;
    margin: 0 0 26px 0;
  }}
  .cover-features {{
    display: grid;
    grid-template-columns: 1fr 1fr;
    gap: 12px;
    margin-top: 18px;
  }}
  .cover-feat {{
    background: rgba(255,255,255,0.05);
    border: 1px solid rgba(255,255,255,0.1);
    border-radius: 12px;
    padding: 13px 15px;
  }}
  .cover-feat strong {{
    display: block;
    color: #fdba74;
    font-size: 10.2pt;
    margin-bottom: 4px;
  }}
  .cover-feat span {{
    font-size: 9pt;
    color: #a1a1aa;
  }}
  .cover-req {{
    background: rgba(0,0,0,0.35);
    border-left: 4px solid #f97316;
    border-radius: 0 12px 12px 0;
    padding: 14px 18px;
    margin-top: 18px;
  }}
  .cover-req h3 {{
    margin: 0 0 8px 0;
    font-size: 10pt;
    color: #f97316;
    text-transform: uppercase;
    letter-spacing: 0.08em;
  }}
  .cover-req ul {{
    margin: 0;
    padding-left: 16px;
    font-size: 9.2pt;
    color: #e4e4e7;
    columns: 2;
    column-gap: 20px;
  }}
  .cover-req li {{ margin-bottom: 4px; }}
  .cover-footer {{
    display: flex;
    justify-content: space-between;
    font-size: 8.8pt;
    color: #71717a;
    border-top: 1px solid rgba(255,255,255,0.1);
    padding-top: 12px;
  }}

  /* Typography & Structure */
  h2.section-title {{
    font-size: 19pt;
    font-weight: 800;
    color: #09090b;
    margin: 0 0 12px 0;
    padding-bottom: 7px;
    border-bottom: 3px solid #f97316;
    display: flex;
    align-items: baseline;
    gap: 10px;
    page-break-after: avoid;
  }}
  h2.section-title .num {{
    color: #f97316;
    font-size: 14pt;
    font-weight: 800;
    text-transform: uppercase;
    letter-spacing: 0.05em;
  }}
  h3 {{
    font-size: 12.2pt;
    font-weight: 700;
    color: #18181b;
    margin: 15px 0 6px 0;
    page-break-after: avoid;
  }}
  h4 {{
    font-size: 10.2pt;
    font-weight: 700;
    color: #c2410c;
    margin: 10px 0 4px 0;
    page-break-after: avoid;
  }}
  p {{ margin: 0 0 8px 0; }}
  ul, ol {{ margin: 4px 0 10px 0; padding-left: 19px; }}
  li {{ margin-bottom: 3px; }}
  .btn-ref {{
    display: inline-block;
    background: #fff7ed;
    border: 1px solid #fed7aa;
    color: #9a3412;
    font-weight: 600;
    font-size: 8.8pt;
    padding: 1px 6px;
    border-radius: 5px;
  }}
  .kbd {{
    display: inline-block;
    background: #f4f4f5;
    border: 1px solid #d4d4d8;
    border-bottom-width: 2px;
    color: #18181b;
    font-family: Consolas, monospace;
    font-size: 8.4pt;
    padding: 1px 5px;
    border-radius: 4px;
    font-weight: 600;
  }}
  .page-break {{ page-break-before: always; }}

  /* Table of Contents */
  .toc {{
    page-break-after: always;
  }}
  .toc-list {{
    list-style: none;
    padding: 0;
    margin: 14px 0 0 0;
  }}
  .toc-group {{
    margin-bottom: 12px;
    padding: 10px 14px;
    background: #fafafa;
    border: 1px solid #e4e4e7;
    border-left: 4px solid #f97316;
    border-radius: 0 10px 10px 0;
    break-inside: avoid;
  }}
  .toc-main {{
    display: block;
    font-size: 11.4pt;
    font-weight: 700;
    color: #09090b;
    text-decoration: none;
    margin-bottom: 4px;
  }}
  .toc-main span {{ color: #f97316; margin-right: 6px; }}
  .toc-subs {{
    display: flex;
    flex-wrap: wrap;
    gap: 6px 14px;
  }}
  .toc-subs a {{
    font-size: 8.9pt;
    color: #52525b;
    text-decoration: none;
  }}

  /* Callouts */
  .callout {{
    padding: 10px 13px;
    border-radius: 9px;
    margin: 10px 0;
    font-size: 9.2pt;
    break-inside: avoid;
  }}
  .callout strong.tag {{
    display: inline-block;
    font-size: 8pt;
    text-transform: uppercase;
    letter-spacing: 0.06em;
    padding: 1px 6px;
    border-radius: 4px;
    margin-right: 6px;
    vertical-align: middle;
  }}
  .callout-tip {{
    background: #fff7ed;
    border: 1px solid #fed7aa;
    border-left: 4px solid #f97316;
  }}
  .callout-tip strong.tag {{ background: #f97316; color: #ffffff; }}
  .callout-warn {{
    background: #fef2f2;
    border: 1px solid #fecaca;
    border-left: 4px solid #dc2626;
  }}
  .callout-warn strong.tag {{ background: #dc2626; color: #ffffff; }}

  /* Screenshots & SVG cards */
  figure.shot {{
    margin: 10px 0 12px 0;
    break-inside: avoid;
  }}
  .shot-frame {{
    background: #0b0b0d;
    border-radius: 10px;
    padding: 4px;
    box-shadow: 0 6px 18px rgba(0,0,0,0.14);
    border: 1px solid #27272a;
    overflow: hidden;
  }}
  .shot-frame img {{
    display: block;
    width: 100%;
    height: auto;
    border-radius: 6px;
  }}
  figcaption {{
    font-size: 8.3pt;
    color: #52525b;
    margin-top: 4px;
    text-align: center;
    font-style: italic;
  }}
  .svg-row {{
    display: grid;
    grid-template-columns: 1fr 1fr;
    gap: 10px;
    margin: 10px 0;
    break-inside: avoid;
  }}
  figure.guide-svg-card {{
    margin: 6px 0 10px 0;
    break-inside: avoid;
  }}
  .svg-frame {{
    background: #141417;
    border-radius: 10px;
    padding: 6px;
    border: 1px solid #27272a;
  }}
  .svg-frame img {{
    display: block;
    width: 100%;
    height: auto;
    border-radius: 6px;
  }}

  /* Tables */
  table {{
    width: 100%;
    border-collapse: collapse;
    margin: 9px 0 12px 0;
    font-size: 8.8pt;
    break-inside: avoid;
  }}
  th {{
    background: #18181b;
    color: #ffffff;
    text-align: left;
    padding: 6px 9px;
    font-weight: 700;
  }}
  th:first-child {{ border-radius: 6px 0 0 0; }}
  th:last-child {{ border-radius: 0 6px 0 0; }}
  td {{
    padding: 6px 9px;
    border-bottom: 1px solid #e4e4e7;
    vertical-align: top;
  }}
  tr:nth-child(even) td {{ background: #fafafa; }}

  /* Grid cards */
  .grid-2 {{
    display: grid;
    grid-template-columns: 1fr 1fr;
    gap: 10px;
    margin: 8px 0;
    break-inside: avoid;
  }}
  .card {{
    border: 1px solid #e4e4e7;
    border-radius: 9px;
    padding: 10px 12px;
    background: #fafafa;
  }}
  .card h4 {{ margin-top: 0; }}
  .privacy-note {{
    font-size: 7.8pt;
    color: #71717a;
    text-align: center;
    margin-top: 10px;
    border-top: 1px dashed #d4d4d8;
    padding-top: 6px;
  }}
  #sec-6 figure.shot .shot-frame img {{
    max-height: 76mm;
    width: auto;
    max-width: 100%;
    margin: 0 auto;
  }}
  #sec-6 h3 {{
    margin: 10px 0 4px 0;
  }}
  #sec-6 table {{
    margin: 6px 0 8px 0;
    font-size: 8.4pt;
  }}
  #sec-6 td, #sec-6 th {{
    padding: 4.5px 8px;
  }}
  #sec-6 .card {{
    padding: 8px 10px;
    font-size: 8.6pt;
  }}
  #sec-6 .callout-warn {{
    margin: 8px 0 4px 0;
    padding: 7px 11px;
    font-size: 8.6pt;
  }}
</style>
</head>
<body>

<!-- ==================== COVER PAGE ==================== -->
<section class="cover">
  <div>
    <div class="cover-top">
      <div class="cover-brand">
        <img src="{logo_uri}" alt="XAXiX Studio" />
        <div class="cover-brand-name">XAXiX <span>Studio</span></div>
      </div>
      <div class="version-pill">Версия {version}</div>
    </div>

    <div class="cover-hero">
      <div class="cover-kicker">Руководство пользователя</div>
      <h1>Создавайте фото, видео и клипы на своём ПК</h1>
      <p class="cover-sub">
        Полное пошаговое руководство по локальной студии без облаков, подписок и цензуры:
        генерация и редактирование изображений, создание видео со звуком, монтаж целых сцен
        в «Режиссёре», библиотека персонажей и гибкая настройка под вашу видеокарту.
      </p>

      <div class="cover-features">
        <div class="cover-feat">
          <strong>Изображения и правка</strong>
          <span>4 модели генерации, редактирование по маске, выделение по слову, «Авто-ластик», Карта персонажа и 13 умных пресетов.</span>
        </div>
        <div class="cover-feat">
          <strong>Видео со звуком</strong>
          <span>Текст → Видео, Фото → Видео, переходы между кадрами, референсы с голосом, Ремастер 2К и Замена персонажа.</span>
        </div>
        <div class="cover-feat">
          <strong>Режиссёр / Клипы</strong>
          <span>Пошаговый конвейер из 4 этапов для создания фильмов, роликов и музыкальных клипов с единым актёрским составом.</span>
        </div>
        <div class="cover-feat">
          <strong>Локально и бесплатно</strong>
          <span>Все файлы хранятся в одной папке на вашем диске. Поддерживаются русский и английский интерфейсы.</span>
        </div>
      </div>

      <div class="cover-req">
        <h3>Системные требования</h3>
        <ul>
          <li><strong>ОС:</strong> Windows 10 или Windows 11 (64-bit)</li>
          <li><strong>Видеокарта:</strong> NVIDIA RTX 20xx+ или <strong>AMD Radeon RX 7000/9000 (ROCm)</strong> с быстрым INT8 VAE — от 8 ГБ видеопамяти</li>
          <li><strong>ОЗУ:</strong> от <strong>16 ГБ</strong> (комфортно благодаря автовыгрузке ИИ-помощника и лёгкому профилю Qwen3.5-9B; для 35B и длинного видео — 32 ГБ)</li>
          <li><strong>Диск:</strong> быстрый SSD / NVMe (от 60–120 ГБ свободного места)</li>
        </ul>
      </div>
    </div>
  </div>

  <div class="cover-footer">
    <span>Обновлено: {today}</span>
    <span>Все скриншоты сняты с живого интерфейса студии (личные медиафайлы размыты)</span>
  </div>
</section>

<!-- ==================== TABLE OF CONTENTS ==================== -->
<section class="toc">
  <h2 class="section-title"><span class="num">Содержание</span> Оглавление руководства</h2>
  <p>Нажмите на любой раздел, чтобы перейти к нужной инструкции.</p>

  <ul class="toc-list">
    <li class="toc-group">
      <a class="toc-main" href="#sec-1"><span>Раздел 1.</span> Первый запуск и интерфейс</a>
      <div class="toc-subs">
        <a href="#sec-1-1">Мастер установки и выбор диска</a>
        <a href="#sec-1-2">Язык интерфейса и боковое меню</a>
        <a href="#sec-1-3">Верхняя панель, Очередь и «Сброс VRAM»</a>
        <a href="#sec-1-4">Консоль и «Отчёт для ИИ»</a>
      </div>
    </li>
    <li class="toc-group">
      <a class="toc-main" href="#sec-2"><span>Раздел 2.</span> Изображения</a>
      <div class="toc-subs">
        <a href="#sec-2-1">Изображение по тексту и выбор модели</a>
        <a href="#sec-2-2">ИИ-помощник промптов, Civitai и Сетка сравнения</a>
        <a href="#sec-2-3">Референсы и быстрый вызов @Персонажа</a>
        <a href="#sec-2-4">Редактирование, SAM3 и «Авто-ластик»</a>
        <a href="#sec-2-5">Карта персонажа</a>
        <a href="#sec-2-6">Все 13 умных пресетов</a>
      </div>
    </li>
    <li class="toc-group">
      <a class="toc-main" href="#sec-3"><span>Раздел 3.</span> Видео</a>
      <div class="toc-subs">
        <a href="#sec-3-1">4 режима создания видео</a>
        <a href="#sec-3-2">Озвучка, ударения и «Видео в промпт»</a>
        <a href="#sec-3-3">Ремастер 2К</a>
        <a href="#sec-3-4">Замена персонажа в видео</a>
      </div>
    </li>
    <li class="toc-group">
      <a class="toc-main" href="#sec-4"><span>Раздел 4.</span> Режиссёр / Клипы</a>
      <div class="toc-subs">
        <a href="#sec-4-1">Формат проекта: фильм или клип</a>
        <a href="#sec-4-2">4 шага от идеи до монтажа</a>
      </div>
    </li>
    <li class="toc-group">
      <a class="toc-main" href="#sec-5"><span>Раздел 5.</span> Галерея, Персонажи и Менеджер LoRA</a>
      <div class="toc-subs">
        <a href="#sec-5-1">Галерея и просмотр</a>
        <a href="#sec-5-2">Персонажи (@Имя)</a>
        <a href="#sec-5-3">Менеджер LoRA</a>
      </div>
    </li>
    <li class="toc-group">
      <a class="toc-main" href="#sec-6"><span>Раздел 6.</span> Настройки, Подпись и Правила ИИ</a>
      <div class="toc-subs">
        <a href="#sec-6-1">Темы оформления и компоненты</a>
        <a href="#sec-6-2">Правила ИИ-помощника</a>
        <a href="#sec-6-3">Авторская подпись (вотермарка)</a>
        <a href="#sec-6-4">Обновления программы (GitHub Releases)</a>
        <a href="#sec-6-5">Горячие клавиши и экономия памяти</a>
      </div>
    </li>
    <li class="toc-group">
      <a class="toc-main" href="#sec-7"><span>Раздел 7.</span> Ассистент (ИИ-помощник)</a>
      <div class="toc-subs">
        <a href="#sec-7-1">Общение, картинки и голос Whisper</a>
        <a href="#sec-7-2">Кнопки-действия, логи и безопасность</a>
      </div>
    </li>
  </ul>

  <div class="callout callout-tip" style="margin-top:20px;">
    <strong class="tag">Совет</strong>
    Если вы открыли XAXiX Studio впервые, просто пройдите <strong>Мастер установки</strong>,
    выберите самый быстрый диск с большим запасом свободного места и откройте раздел
    <strong>«Изображения»</strong>. В правом верхнем углу любого режима всегда есть кнопка
    <span class="btn-ref">Как пользоваться</span> с краткими визуальными подсказками прямо внутри программы.
  </div>
</section>

<!-- ==================== SECTION 1 ==================== -->
<section id="sec-1">
  <h2 class="section-title"><span class="num">01</span> Первый запуск и интерфейс</h2>

  <h3 id="sec-1-1">Мастер установки и выбор рабочей папки</h3>
  <p>
    При первом запуске студия сама определяет вашу видеокарту, объём видеопамяти, оперативную память
    и подключённые диски. Все движки, модели, расширения и готовые файлы размещаются в <strong>одной общей папке</strong>
    (например, <code>G:\XAXiX_Workspace</code>), не засоряя системный диск и реестр Windows.
  </p>
  <ol>
    <li>Выберите самый быстрый диск (по возможности NVMe SSD) в левой колонке.</li>
    <li>Отметьте нужные дополнительные модели и ускорители в правой колонке — базовые модули уже выбраны автоматически.</li>
    <li>Нажмите кнопку запуска установки (а когда всё готово — <span class="btn-ref">Открыть студию</span> или <span class="btn-ref">В студию</span>).</li>
  </ol>
  {shot("01_wizard", "Рис. 1.1. Мастер установки: автоматический подбор папки на быстром диске и выбор модулей.")}

  <h3 id="sec-1-2">Язык интерфейса и боковое меню</h3>
  <p>
    Переключатель языка <span class="btn-ref">Русский / English</span> доступен в Мастере установки,
    в Настройках и в нижней части бокового меню. При смене языка на английский студия автоматически
    прячет лишние русскоязычные помощники (перевод и расстановку ударений) и ускоряет работу ИИ-агента.
  </p>
  <p>
    Слева расположены основные разделы: <strong>Изображения</strong>, <strong>Видео</strong>,
    <strong>Режиссёр / Клипы</strong>, <strong>Галерея</strong>, <strong>Персонажи</strong>,
    <strong>Менеджер LoRA</strong> и <strong>Настройки</strong>. Панель можно сворачивать для большего
    пространства на холсте — программа запоминает выбранную ширину между запусками.
  </p>

  <h3 id="sec-1-3">Верхняя панель, Очередь задач и «Сброс VRAM»</h3>
  <ul>
    <li><strong>Датчики ресурсов (CPU / RAM / GPU / VRAM):</strong> показывают текущую загрузку компьютера и видеопамяти в реальном времени.</li>
    <li><strong>Очередь:</strong> открывает боковую панель отложенных задач. Очередь сохраняется на диск — даже после перезапуска программы задачи не пропадут.</li>
    <li><strong>Бейдж диска (например, <code>G:\ NVMe SSD</code>):</strong> клик по нему сразу открывает рабочую папку студии в Проводнике Windows.</li>
    <li><strong><span class="btn-ref">Сброс VRAM</span>:</strong> мгновенно выгружает модели из видеопамяти и останавливает текстового помощника, если нужно освободить память перед тяжёлым видео или другой игрой/программой.</li>
    <li><strong>Индикаторы «Движок» и «ИИ-агент»:</strong> показывают готовность генератора и помощника промптов.</li>
  </ul>

  <h3 id="sec-1-4">Нижняя консоль и «Отчёт для ИИ»</h3>
  <p>
    Узкая полоска <strong>Консоль</strong> внизу экрана показывает статус текущей задачи и счётчик строк.
    При необходимости её можно развернуть, перезапустить движок кнопкой <span class="btn-ref">Перезапустить ComfyUI</span>
    или нажать <span class="btn-ref">Отчёт для ИИ</span> — студия сама соберёт компактный отчёт о железе и последних
    действиях, который удобно приложить при разборе любой ошибки.
  </p>
</section>

<!-- ==================== SECTION 2 ==================== -->
<section id="sec-2" class="page-break">
  <h2 class="section-title"><span class="num">02</span> Изображения</h2>
  <p>
    Раздел объединяет 5 вкладок: создание по тексту, генерацию по референсам, редактирование фото,
    создание карты персонажа и каталог готовых умных пресетов.
  </p>

  <h3 id="sec-2-1">Изображение по тексту и выбор модели</h3>
  <p>
    Напишите, что хотите увидеть, выберите соотношение сторон и нажмите главную оранжевую кнопку запуска.
    Встроенный переключатель позволяет выбрать одну из четырёх моделей:
  </p>
  <table>
    <thead>
      <tr><th>Модель</th><th>Чем хороша</th><th>Когда выбирать</th></tr>
    </thead>
    <tbody>
      <tr><td><strong>Qwen Image 2.1</strong></td><td>Отличная анатомия, понимание сложных сцен и до 10 референсов</td><td>Универсальный выбор для фото, портретов и редактирования</td></tr>
      <tr><td><strong>FLUX Klein 9B</strong></td><td>Быстрая генерация (4 шага), живой контраст и поддержка SNОFS</td><td>Когда нужна скорость и яркие художественные кадры</td></tr>
      <tr><td><strong>MOSS PM</strong></td><td>Выразительная стилистика SFW и 18+ без лишних ограничений</td><td>Для креативных, жанровых и авторских образов</td></tr>
      <tr><td><strong>Ideogram 4.6</strong></td><td>Безупречный текст на картинке, дизайн, плакаты и точная правка</td><td>Логотипы, вывески, постеры, надписи и аккуратный редизайн</td></tr>
    </tbody>
  </table>
  <p>
    Для быстрого поиска идеи включите <strong>Черновик</strong> — кадр построится быстрее и с меньшим расходом памяти.
    Когда композиция понравится, выключите Черновик, поднимите детализацию (в <code>Qwen Image 2.1</code>
    доступны чистые 8, 12 и обновлённый 24-шаговый режим) или включите <strong>Разрешение 2×</strong>
    (быстрый апскейл <strong>Nomos</strong> или диффузионный суперапскейл <strong>SeedVR2</strong> для максимальной чёткости).
    Для <code>Qwen Image 2.1</code> в режимах <em>Текст → Фото</em>, <em>Референсы</em> и <em>Редактирование</em>
    также доступен переключатель <strong>«Прозрачный фон (PNG)»</strong> — он сразу сохраняет изображение с
    прозрачным альфа-каналом (<code>PNG α</code>) без заливки фона, совместимый с Авторской подписью.
  </p>
  {shot("02_images_txt2img", "Рис. 2.1. Вкладка «Изображение по тексту»: слева — промпт и параметры, справа — холст результата.")}
  {gsvg("txt2img_1", "Схема работы режима «Текст → Изображение».")}

  <h3 id="sec-2-2">ИИ-помощник промптов, библиотека Civitai и Сетка сравнения</h3>
  <ul>
    <li><strong><span class="btn-ref">Улучшить промпт</span> vs <span class="btn-ref">Напрямую</span>:</strong> помощник сам переводит ваш короткий русский запрос, добавляет свет, композицию и детали, а также подбирает подходящие LoRA. Кнопка <span class="btn-ref">Напрямую</span> отправляет текст без переработки.</li>
    <li><strong>Перевод <span class="btn-ref">EN→RU</span>:</strong> помогает быстро проверить, что именно понял ИИ-агент перед генерацией.</li>
    <li><strong>Библиотека промптов Civitai:</strong> позволяет найти удачный пример, увидеть его настройки и в один клик перенести промпт в студию.</li>
    <li><strong>Сетка сравнения:</strong> запускает один и тот же запрос по разным моделям, весам LoRA, шагам или сидам и сохраняет наглядный лист сравнения одним PNG-файлом.</li>
  </ul>

  <h3 id="sec-2-3" class="page-break">Сохранение образа персонажа (Изображение по референсам)</h3>
  <p>
    Вкладка переименована для наглядности в блок <strong>«Сохранение образа персонажа (референс лица и стиля)»</strong>:
    перетащите от 1 до 10 готовых изображений (<code>Qwen-Image-2.1</code> — до 10 фото, <code>MOSS-Image + SnapRef</code> — до 4 фото),
    чтобы перенести лицо, одежду, стиль или композицию. Если персонаж уже сохранён в разделе <strong>«Персонажи»</strong>,
    достаточно нажать на чип <strong>@Имя</strong> прямо под полем ввода — студия сама подставит его описание и фото.
    Ползунок <strong>«Сила изменений / сохранения образа»</strong> позволяет тонко настроить баланс между максимальным сходством
    с исходником (левый край — «Сохранить образ») и свободой перерисовки.
  </p>
  {shot("03_images_ref2img", "Рис. 2.2. Блок «Сохранение образа персонажа» с загрузкой нескольких фото и вызовом @Персонажей.")}
  {gsvg("ref2img_1", "Схема переноса внешности и стиля по референсам.")}

  <h3 id="sec-2-4">Редактирование изображения, SAM3 и «Авто-ластик»</h3>
  <p>
    Загрузите исходное фото, выделите нужную область и примените правку. В панели над холстом доступны:
  </p>
  <div class="grid-2">
    <div class="card">
      <h4>Выделение области</h4>
      <ul>
        <li><strong>Кисть / Ластик:</strong> ручное рисование маски с точным совпадением кольца курсора на любом зуме (100%–500%).</li>
        <li><strong>SAM3 (авто-выделение):</strong> кликните по предмету или напишите слово (например, «куртка», «вывеска», «фон») — маска построится за доли секунды.</li>
        <li><strong>Быстрые чипы:</strong> <span class="btn-ref">Правка</span>, <span class="btn-ref">Убрать</span>, <span class="btn-ref">Вставить объект</span>, <span class="btn-ref">Замена лица</span>, <span class="btn-ref">Фон / Свет</span>. При выборе <span class="btn-ref">Убрать</span> и нарисованной маске кнопка <span class="btn-ref">Применить правки</span> срабатывает даже с пустым полем описания.</li>
      </ul>
    </div>
    <div class="card">
      <h4>«Авто-ластик» и результат</h4>
      <ul>
        <li><strong>Мгновенный «Авто-ластик»:</strong> стирает провода, логотипы и лишние предметы без запуска тяжёлого движка. Результат <strong>автоматически сохраняется в Галерею</strong>, а края аккуратно сглаживаются без тёмных ореолов.</li>
        <li><strong>Режимы просмотра:</strong> <span class="btn-ref">Редактор</span>, <span class="btn-ref">До / После</span>, <span class="btn-ref">Слой / Ластик</span> (прозрачность и ластик обратно к оригиналу) и <span class="btn-ref">Рядом</span>.</li>
        <li><strong>Кнопки результата:</strong> <span class="btn-ref">Принять за основу</span> и <span class="btn-ref">Сохранить в Галерею</span> (для уже сохранённых кадров показывается бейдж <span class="btn-ref">✓ В Галерее</span>).</li>
      </ul>
    </div>
  </div>
  <p>
    При выборе модели <strong>Ideogram 4.6</strong> открываются дополнительные режимы:
    <strong>Область рамкой</strong> (правка до 2 прямоугольных зон), <strong>Текст на фото</strong>
    (визуальное редактирование и добавление надписей прямо на холсте) и <strong>Расширение / Поворот</strong>
    (дорисовка краёв и выравнивание горизонта).
  </p>
  {shot("04_images_edit", "Рис. 2.3. Редактирование изображения: маска, SAM3, «Авто-ластик» и быстрые чипы правок.")}
  {gsvg("edit_2", "Схема точечного редактирования изображения по маске.")}

  <h3 id="sec-2-5" class="page-break">Создание карты персонажа</h3>
  <p>
    Инструмент формирует единый лист героя с разных ракурсов (4, 5 или 6 кадров: анфас, профиль, спина,
    крупный план и эмоции). На раскладке <code>Basic4</code> 4-й кадр-портрет
    изолирован от нижней части тела (<code>Qwen-Image-2.1</code>), выровнены пропорции фигур и обеспечен чистый
    студийный фон без утечки интерьера (<code>FLUX.2 Klein 9B</code>). Для портретных пресетов на <code>FLUX.2 Klein 9B</code>
    («Селфи», «Смена образа», «Изменение возраста») также доступна опциональная LoRA
    <strong>Flux2-Klein-9B-Consistency V2</strong> (~331 МБ в Менеджере компонентов) — она автоматически подключается
    для точного сохранения черт лица.
  </p>
  {shot("05_images_charsheet", "Рис. 2.4. Вкладка «Создание карты персонажа» с выбором раскладки и одежды.")}
  {gsvg("charsheet_1", "Пример схемы многоракурсной карты персонажа.")}

  <h3 id="sec-2-6">Умные пресеты (готовые сценарии)</h3>
  <p>
    Выберите пресет, загрузите фото — студия сама подберёт правильную модель, промпт и параметры обработки.
  </p>
  {shot("06_images_presets", "Рис. 2.5. Вкладка «Пресеты» с готовыми сценариями в 1 клик.")}
  <table>
    <thead>
      <tr><th>Пресет</th><th>Что делает</th></tr>
    </thead>
    <tbody>
      <tr><td><strong>Арт → Фото</strong></td><td>Рисунок, комикс или аниме в живое фото с сохранением композиции и текста (исправлены 24 шага на Qwen 2.1)</td></tr>
      <tr><td><strong>Реставрация (Adonis)</strong></td><td>Восстановление старых, сжатых и размытых фото (быстрый, 2-проходный или глубокий режим)</td></tr>
      <tr><td><strong>Реставрация 4 МП (Ideogram 4.6)</strong></td><td>Апскейл и восстановление деталей до 4 МП (до 2 МП на 8–12 ГБ видеопамяти)</td></tr>
      <tr><td><strong>Живая кожа (Анти-глянец)</strong></td><td>Убирает пластиковый ИИ-блеск и возвращает естественные поры кожи</td></tr>
      <tr><td><strong>Замена текста / Локализация</strong></td><td>Заменяет или переводит надписи на вывесках и постерах с сохранением перспективы</td></tr>
      <tr><td><strong>Мускулинность / Фигура</strong></td><td>Меняет рельеф, мышцы или комплекцию с опциональной защитой лица</td></tr>
      <tr><td><strong>Фото → Аниме / Комикс</strong></td><td>Стилизует фотографию под 2D-аниме, 2.5D, лайнарт манги или комикс</td></tr>
      <tr><td><strong>Сделать селфи</strong></td><td>Перестраивает обычный кадр в естественное селфи; на FLUX.2 Klein автоматически использует Consistency V2</td></tr>
      <tr><td><strong>Смартфон / Плёнка</strong></td><td>Превращает стерильный кадр в живое фото со смартфона, 35мм плёнки или вспышки 90-х</td></tr>
      <tr><td><strong>Киносвет и атмосфера</strong></td><td>Меняет освещение на золотой час, неон, дождь, нуар или студийный свет</td></tr>
      <tr><td><strong>Возраст (Машина времени)</strong></td><td>Плавное омоложение или старение портрета (в диапазоне 18–95 лет)</td></tr>
      <tr><td><strong>Смена образа</strong></td><td>Гендерно-умная смена одежды (отдельные мужские/женские правила), сохранение лиц и пропорций кадра</td></tr>
      <tr><td><strong>Децензура (снятие мозаики)</strong></td><td>Автоматическое обнаружение и художественное восстановление пикселизированных областей</td></tr>
      <tr><td><strong>Удалить фон (PNG)</strong></td><td>Вырезает объект на прозрачный фон PNG с альфа-каналом (<code>Qwen-Image-2.1</code>)</td></tr>
      <tr><td><strong>Чистка пиксель-арта</strong></td><td>Мгновенно выравнивает сетку и палитру готового пиксель-арта прямо на процессоре</td></tr>
    </tbody>
  </table>
</section>

<!-- ==================== SECTION 3 ==================== -->
<section id="sec-3" class="page-break">
  <h2 class="section-title"><span class="num">03</span> Видео</h2>
  <p>
    Видеораздел поддерживает создание роликов с синхронным звуком, речью, музыкой и звуковыми эффектами,
    улучшение разрешения до 2К и замену персонажа прямо в готовом видео.
  </p>

  <h3 id="sec-3-1">4 режима создания видео и модели нового поколения</h3>
  <table>
    <thead>
      <tr><th>Слот модели</th><th>Модель (12–16+ ГБ VRAM)</th><th>Особенности</th></tr>
    </thead>
    <tbody>
      <tr><td><strong>Основная</strong></td><td><strong>Singularity V3 (w4a8)</strong></td><td>Универсальная компактная модель (~13.7 ГБ) для кино, портретов и сцен со звуком; на 12 ГБ VRAM доступно качество ~720p.</td></tr>
      <tr><td><strong>18+ опция</strong></td><td><strong>PRISM 18+ (w6a8)</strong></td><td>Со встроенным ускорителем Turbo (~15.9 ГБ) — конфликтующие ускорители отключаются автоматически.</td></tr>
    </tbody>
  </table>
  <p style="font-size:8.9pt;color:#52525b;">
    <em>Примечание:</em> на видеокартах <strong>8–10 ГБ</strong> автоматически используются проверенные GGUF-версии (<code>Singularity V2</code> / <code>10Eros Turbo</code>).
    На видеокартах <strong>AMD Radeon RX 7000/9000 (ROCm)</strong> поддерживается быстрый видео-кодек <strong>INT8 VAE</strong> (2.6 ГБ вместо 4.97 ГБ).
  </p>
  <ul>
    <li><strong>Видео по тексту:</strong> ролик с нуля по описанию сцены и действиям камеры.</li>
    <li><strong>Видео по изображению:</strong> оживляет ваш стартовый кадр, фиксируя его на отметке 0.00 с.</li>
    <li><strong>Первый и последний кадр:</strong> строит плавный переход от начального кадра к конечному.</li>
    <li><strong>Видео по референсам (VA):</strong> принимает до <strong>9 фото</strong>, <strong>3 видео</strong> и <strong>3 аудио</strong> одновременно. Поддерживает ускорение <strong>CodecOPSD</strong> для более быстрого расчёта видео-референсов.</li>
    <li><strong>Живое превью генерации:</strong> прямо во время рендера отображается промежуточный кадр композиции — можно вовремя оценить сцену и остановить неудачную попытку.</li>
    <li><strong>Переключатель «Без речи (персонаж молчит)»:</strong> запрещает модели самопроизвольно шевелить губами, говорить или петь при оживлении фото и генерации немых сцен (учитывается и ИИ-помощником промптов).</li>
  </ul>
  {shot("07_videos_txt2vid", "Рис. 3.1. Вкладка «Видео по тексту» с выбором соотношения сторон, длительности и звука.")}
  {shot("08_videos_ref2va", "Рис. 3.2. Вкладка «Видео по референсам» с мульти-слотами фото, видео и аудио.")}
  <div class="svg-row">
    {gsvg("txt2vid_2", "Схема построения видео по тексту.")}
    {gsvg("first_last_1", "Переход между первым и последним кадром.")}
  </div>

  <h3 id="sec-3-2">Озвучка, ударения и «Видео в промпт»</h3>
  <ul>
    <li><strong>Диалоги и ударения (<span class="btn-ref">а́ Ударение</span>):</strong> в русском режиме можно прямо в тексте реплик расставить знаки ударения (например, <em>за́мок</em> vs <em>замо́к</em>), чтобы модель произносила слова правильно.</li>
    <li><strong>Разбивка «По секундам»:</strong> помогает описать, что происходит на 0–2 с, 2–5 с и далее, чтобы получить чёткую режиссуру кадра.</li>
    <li><strong>Анализ «Видео в промпт» + Whisper:</strong> загрузите готовый ролик — студия сама распознает речь и опишет происходящее в кадре для быстрого повторения стиля или монтажа.</li>
  </ul>
  {gsvg("ref2va_1", "Схема подключения нескольких фото, видео и аудио референсов.")}

  <h3 id="sec-3-3" class="page-break">Ремастер 2К</h3>
  <p>
    Загрузите готовый ролик с диска или из Галереи (через общий удобный пикер с поиском и фильтрами),
    выберите режим улучшения и сравните результат в окне <strong>До / После</strong> или <strong>Рядом</strong>.
    Для ускорения доступны аппаратное масштабирование (на видеокартах NVIDIA RTX) и быстрый видео-кодек.
  </p>
  {gsvg("remaster2k_1", "Схема улучшения чёткости и разрешения видео до 2К.")}

  <h3 id="sec-3-4">Замена персонажа в видео</h3>
  <p>
    Позволяет заменить человека в готовом видеоролике на вашего героя с сохранением движений и оригинального звука.
    Доступны два способа:
  </p>
  <div class="grid-2">
    <div class="card">
      <h4>По маске (точная замена)</h4>
      <p>Студия строит маску нужного человека, готовит эталонный первый кадр и аккуратно подменяет персонажа по всей длине ролика.</p>
    </div>
    <div class="card">
      <h4>Без маски (быстрый способ)</h4>
      <p>Облегчённый режим замены с сохранением атмосферы и плавным переносом внешности героя без ручной правки маски.</p>
    </div>
  </div>
  {shot("09_videos_charswap", "Рис. 3.3. Инструмент «Замена персонажа в видео» с выбором видео, героя и метода замены.")}
  <div class="svg-row">
    {gsvg("charswap_1", "Шаг 1: исходное видео и новый герой.")}
    {gsvg("charswap_3", "Шаг 3: инструменты уточнения маски.")}
  </div>
</section>

<!-- ==================== SECTION 4 ==================== -->
<section id="sec-4" class="page-break">
  <h2 class="section-title"><span class="num">04</span> Режиссёр / Клипы</h2>
  <p>
    Раздел <strong>«Режиссёр / Клипы»</strong> превращает идею, сценарий или аудиодорожку в законченный
    мини-фильм или музыкальный клип из множества согласованных сцен. Все изменения автоматически сохраняются
    даже при быстром переключении на другой раздел.
  </p>

  <h3 id="sec-4-1">Выбор формата: «Фильм» или «Музыкальный клип»</h3>
  <ul>
    <li><strong>Фильм / ролик:</strong> сюжетная разбивка с репликами, действиями персонажей и атмосферой каждой сцены.</li>
    <li><strong>Музыкальный клип:</strong> загрузка трека с автоматической синхронизацией сцен под ритм, куплеты и припевы.</li>
  </ul>

  <h3 id="sec-4-2">4 шага от идеи до готового видео</h3>
  <table>
    <thead>
      <tr><th>Шаг</th><th>Название</th><th>Что вы делаете</th></tr>
    </thead>
    <tbody>
      <tr><td><strong>1</strong></td><td><strong>Идея и песня / сценарий</strong></td><td>Описываете замысел, прикрепляете аудиодорожку и выбираете тип: <strong>«Песня / Клип»</strong> или <strong>«Озвучка / Подкаст»</strong> (во втором режиме студия не навязывает пение и липсинк).</td></tr>
      <tr><td><strong>2</strong></td><td><strong>Кастинг и декорации</strong></td><td>Формируете карточки героев, локаций и ключевого реквизита — они будут автоматически подставляться в нужные сцены.</td></tr>
      <tr><td><strong>3</strong></td><td><strong>Раскадровка и съёмка</strong></td><td>Интерактивная аудиодорожка, загрузка своего первого кадра, съёмка дублей и выбор лучшего варианта для каждой сцены.</td></tr>
      <tr><td><strong>4</strong></td><td><strong>Монтаж и экспорт</strong></td><td>Настройка стыков и звука, субтитры <code>.srt</code>, пересъёмка/апскейл отдельных клипов и сборка финального ролика в один файл.</td></tr>
    </tbody>
  </table>
  {shot("10_director", "Рис. 4.1. Рабочее пространство «Режиссёр / Клипы» — Шаг 1 (идея, режим аудио и пошаговый степпер).")}

  <div class="grid-2">
    <div class="card">
      <h4>Шаг 3 — Раскадровка и съёмка</h4>
      <ul>
        <li><strong>Интерактивная аудиодорожка (Rolling Edit):</strong> перетаскивайте границы («усики») между соседними шотами — соседний план сдвигается синхронно без зазоров и перекрытий. Есть магнитная привязка к сетке <code>0.5с</code> и секциям трека (удерживайте <span class="kbd">Shift</span> для шага <code>0.1с</code>) и тултип с таймкодами.</li>
        <li><strong>Автосдвиг и кнопка «Выровнять»:</strong> клик по длительности (<code>5с / 8с / 10с / 15с / 20с</code>) автоматически сдвигает последующие сцены, а кнопка <span class="btn-ref">Выровнять</span> в 1 клик убирает все перекрытия.</li>
        <li><strong>Гибкий контроль сцен:</strong> кнопки <span class="btn-ref">Свой кадр</span> и <span class="btn-ref">С последнего кадра</span>, всегда видимый переключатель <span class="btn-ref">Lip Sync</span> (с подсказкой, когда он доступен) и бесшовная съёмка 10-секундных сцен по фактическим последним 22 кадрам.</li>
      </ul>
    </div>
    <div class="card">
      <h4>Шаг 4 — Монтаж и экспорт</h4>
      <ul>
        <li><strong>Тип стыков:</strong> глобальный переключатель <span class="btn-ref">Жёсткая склейка</span> / <span class="btn-ref">Плавный переход (Crossfade 0.4с)</span> для всех переходов таймлайна.</li>
        <li><strong>Авто-громкость:</strong> автоматическое выравнивание громкости итогового ролика.</li>
        <li><strong>Экспорт субтитров <code>.srt</code>:</strong> сохраняет файл субтитров из текста песни, реплик и распознанного транскрипта в 1 клик.</li>
        <li><strong>Действия на линейке:</strong> кнопки <span class="btn-ref">Переснять</span> и <span class="btn-ref">Апскейл 2×</span> прямо на выбранном клипе (апскейл создаёт новый дубль и не затирает оригинал).</li>
      </ul>
    </div>
  </div>
  {shot_opt("10b_director_step3", "Рис. 4.2. Шаг 3 «Раскадровка и съёмка»: интерактивная аудиодорожка, карточки сцен и кнопки контроля.")}
  {shot_opt("10c_director_step4", "Рис. 4.3. Шаг 4 «Монтаж и экспорт»: переходы Crossfade 0.4с, авто-громкость, .srt и действия на клипах.")}

  <div class="callout callout-tip">
    <strong class="tag">Совет</strong>
    Если на карточке сцены обновился лучший дубль, в шаге <strong>«Монтаж и экспорт»</strong> подсветится
    кнопка синхронизации, чтобы одним кликом подтянуть свежий вариант на монтажный стол.
  </div>

  <div class="card" style="margin-top:10px;border-color:#fed7aa;background:#fff7ed;">
    <h4 style="color:#c2410c;">Режим «Финал» и советы по качеству и стабильности</h4>
    <p style="margin:4px 0 6px 0;font-size:8.7pt;">
      При переключении тумблера в режим <strong>«Финал»</strong>, если ранее было выбрано разрешение
      <code>~360p</code> (<code>fast</code>), студия автоматически поднимает пресет минимум до
      <strong><code>480p + апскейл</code></strong> (<code>standard</code> + <code>use_latent_upscale</code>).
      Вернуться на <code>~360p</code> вручную по-прежнему можно — в этом случае рядом с кнопкой запуска
      появится предупреждающий бейдж с быстрым исправлением в 1 клик.
    </p>
    <ul style="font-size:8.6pt;margin:0;padding-left:18px;">
      <li><strong>Почему не стоит снимать финал в <code>~360p</code>:</strong> на общих планах мелкие лица неизбежно теряют детали и мылятся. Для чистового результата выбирайте <strong><code>480p + апскейл</code></strong> либо <strong><code>720p</code></strong> + режим <strong>«Сначала ключевой кадр»</strong> (<em>Keyframe-First</em>).</li>
      <li><strong>Референсы локаций и реквизита:</strong> в разделе «Кастинг и декорации» генерируйте картинки не только для персонажей, но и для ключевых локаций и предметов — это заметно снижает смену одежды и «плавающий» фон между сценами.</li>
      <li><strong>Один референс на персонажа и умеренные слайдеры:</strong> в <code>ref2va</code> передаётся <strong>1 основная картинка на персонажа</strong> для защиты от двоения/близнецов, а слайдер-LoRA (например, <em>RealismSlider</em>) лучше держать на умеренном весе <code>0.3–0.5</code>, чтобы не возникали рывки движения.</li>
      <li><strong>Нужен ли <code>INT8 VAE</code> на 16 ГБ VRAM:</strong> на видеокартах с 16 ГБ видеопамяти <code>INT8 VAE</code> обычно не требуется — лучше оставлять его выключенным для максимальной чёткости изображения.</li>
      <li><strong>Надёжная пакетная съёмка:</strong> при транзиентном сбое ComfyUI студия делает автоматический повтор, не обрывает весь проект из-за одной проблемной сцены (выводя сводку в конце), очищает историю между кадрами и автоматически сохраняет <code>timeline</code> после сборки клипа.</li>
    </ul>
  </div>
</section>

<!-- ==================== SECTION 7 ==================== -->
<section id="sec-7" class="page-break">
  <h2 class="section-title"><span class="num">07</span> Ассистент (ИИ-помощник)</h2>
  <p>
    Новый встроенный раздел <strong>«Ассистент»</strong> в левом меню — ваш локальный помощник прямо внутри студии.
    Он работает на установленной модели <code>Qwen3.5</code> (<code>9B</code> или <code>35B-A3B</code>) без интернета,
    облаков и подписок.
  </p>

  <h3 id="sec-7-1">Общение, картинки и голосовой ввод Whisper</h3>
  <ul>
    <li><strong>Ответы в реальном времени:</strong> текст появляется по мере генерации, блоки с промптами можно скопировать одной кнопкой.</li>
    <li><strong>Анализ изображений (VLM):</strong> прикрепляйте до 3 картинок через <span class="kbd">Ctrl</span>+<span class="kbd">V</span>, перетаскивание, выбор с диска или прямо из Галереи — помощник опишет кадр, подскажет промпт или поможет разобраться с артефактом.</li>
    <li><strong>Голосовой ввод через локальный Whisper:</strong> нажмите на микрофон и говорите. Запись автоматически остановится после <strong>2 секунд тишины</strong> и сразу подставит распознанный текст в поле ввода. В любой момент можно остановить её вручную повторным кликом или кнопкой <strong>«Остановить»</strong>.</li>
    <li><strong>История чатов:</strong> сворачиваемая колонка слева хранит ваши прошлые диалоги с автоназванием и быстрым удалением.</li>
  </ul>
  {shot("15_assistant", "Рис. 7.1. Раздел «Ассистент»: история чатов, выбор модели LLM, статус VRAM и двухуровневая панель ввода.")}

  <h3 id="sec-7-2">Кнопки-действия, логи и безопасность</h3>
  <ul>
    <li><strong>Кнопки-действия под ответом:</strong> ассистент может предложить удобные кнопки — например, перенести готовый промпт во вкладку «Фото» или «Видео», открыть нужный Умный пресет, раздел или Менеджер компонентов. Действие выполняется <strong>только по вашему клику</strong>.</li>
    <li><strong>Разбор ошибок по логам:</strong> включите кнопку <strong>«Лог студии»</strong> прямо в панели ввода (или просто спросите про ошибку) — к сообщению аккуратно приложатся последние 40 строк журнала работы студии.</li>
    <li><strong>Режим «Только чтение» и контроль VRAM:</strong> помощник не имеет доступа к терминалу и не меняет настройки сам. Пока вы общаетесь, модель остаётся в памяти для быстрых ответов; освободить видеопамять можно кнопкой <strong>«Выгрузить»</strong>, а также она выгружается автоматически при старте генерации или через 7 минут простоя.</li>
  </ul>
</section>

<!-- ==================== SECTION 5 ==================== -->
<section id="sec-5" class="page-break">
  <h2 class="section-title"><span class="num">05</span> Галерея, Персонажи и Менеджер LoRA</h2>

  <h3 id="sec-5-1">Галерея и просмотр</h3>
  <p>
    Все сгенерированные фото, видео, карты персонажей и результаты «Авто-ластика» автоматически попадают в Галерею.
    Доступны поиск по тексту запроса, фильтры по типу и избранному, смена масштаба сетки (S / M / L) и массовый выбор.
  </p>
  <ul>
    <li><strong>Просмотр (Лайтбокс):</strong> увеличение деталей, переключение стрелками, отправка в любой режим (Референсы, Редактирование, Ремастер 2К, Оживление). Прозрачные кадры показываются на шахматной сетке с бейджем <strong><code>PNG α</code></strong>.</li>
    <li><strong>Наложить подпись в 1 клик:</strong> кнопка <strong>«Наложить подпись»</strong> на фото или видео создаёт подписанную копию с суффиксом <code>_signed</code>, не перезаписывая оригинал и сохраняя прозрачность PNG.</li>
    <li><strong>Апскейл прямо из Галереи:</strong> улучшение понравившегося фото или видео без повторного ввода промпта.</li>
    <li><strong>Сохранить без метаданных:</strong> экспорт чистого файла без вшитого промпта и истории настроек.</li>
    <li><strong>Корзина и отмена:</strong> удалённые работы можно вернуть обратно до окончательной очистки.</li>
  </ul>
  {shot("11_gallery", "Рис. 5.1. Галерея с фильтрами, поиском и быстрыми действиями (миниатюры размыты для приватности).")}

  <h3 id="sec-5-2">Персонажи (@Имя)</h3>
  <p>
    Создавайте карточки постоянных героев: укажите короткий тег <code>@Имя</code>, добавьте описание внешности
    и прикрепите 1 или несколько фото (лучше всего — готовую Карту персонажа). После этого упоминание
    <code>@Имя</code> в любом текстовом поле «Изображений» или «Видео» автоматически подставит внешность
    и референсы героя.
  </p>

  <h3 id="sec-5-3">Менеджер LoRA</h3>
  <p>
    Адаптеры LoRA добавляют нужный стиль, анатомию, освещение или характер изображения.
    В режиме <strong>Авто</strong> ИИ-помощник сам подбирает подходящие LoRA строго под выбранную модель.
    При желании переключитесь на ручной выбор, скачайте проверенные LoRA из встроенного каталога
    или просто положите свои файлы в рабочую папку — студия сама их увидит и покажет в списке.
  </p>
  {shot("12_loras", "Рис. 5.2. Менеджер LoRA: встроенный каталог, фильтры по моделям и управление установленными адаптерами.")}
</section>

<!-- ==================== SECTION 6 ==================== -->
<section id="sec-6" class="page-break">
  <h2 class="section-title"><span class="num">06</span> Настройки, Правила ИИ и советы</h2>

  <h3 id="sec-6-1">Темы оформления и компоненты</h3>
  <p>
    Вкладка <strong>«Основные»</strong> позволяет сменить рабочую папку, язык интерфейса (<span class="btn-ref">Русский / English</span>),
    одну из <strong>6 тем оформления</strong> (тёмные <em>Тёмная PH</em>, <em>Тёмная RT</em>, <em>Тёмная XN</em>,
    <em>Классическая тёмная</em> и светлые <em>Классическая светлая</em>, <em>Светлая XH</em>), а также выбрать
    <strong>профиль ИИ-помощника</strong>: <strong>«Лёгкий 9B (~6.1 ГБ)»</strong> (быстрый и экономный, выбран по умолчанию на ПК до 32 ГБ ОЗУ)
    или <strong>«Максимальный 35B»</strong> (для сложных сценариев на системах от 32 ГБ ОЗУ).
  </p>
  <p>
    Во вкладке <strong>«Модели и компоненты»</strong> можно проверить статус всех модулей, докачать недостающие
    ускорители (например, быстрый видео-кодек, Ремастер 2К, авто-выделение или «Авто-ластик») и обновить их в 1 клик.
  </p>
  {shot("13_settings", "Рис. 6.1. Настройки студии: выбор темы, языка и управление рабочей папкой.")}

  <h3 id="sec-6-2">Правила ИИ-помощника</h3>
  <p>
    Здесь можно включать, выключать и редактировать собственные правила, по которым ИИ-агент улучшает промпты:
    например, всегда сохранять естественный свет, автоматически добавлять актёрскую подачу диалогов или
    выдерживать нужный художественный стиль.
  </p>
  {shot("14_settings_skills", "Рис. 6.2. Редактор «Правил ИИ-помощника» для тонкой настройки стиля и поведения.")}

  <h3 id="sec-6-3">Авторская подпись (вотермарка) и библиотека подписей</h3>
  <p>
    Вкладка <strong>«Подпись»</strong> позволяет оформить единую авторскую подпись для фото и видео:
  </p>
  <ul>
    <li><strong>3 режима:</strong> <em>Текст</em> (любой системный шрифт, цвет, тень, обводка, размер), <em>Логотип PNG</em> (загрузка своего PNG/WebP или встроенная генерация прозрачного логотипа через <code>Qwen-Image-2.1</code>) и <em>Лого + Текст</em> (выбор положения текста: слева, справа, сверху или снизу).</li>
    <li><strong>Живое перетаскивание и все 8 форматов:</strong> разместите подпись мышкой прямо на предпросмотре и проверьте её масштаб на <code>1:1</code>, <code>16:9</code>, <code>9:16</code>, <code>4:3</code>, <code>3:4</code>, <code>3:2</code>, <code>2:3</code>, <code>21:9</code> и трёх фонах (тёмный, светлый, градиент).</li>
    <li><strong>Мини-библиотека подписей:</strong> сохраняйте разные варианты (например, основной и праздничный), переименовывайте, обновляйте и переключайтесь между ними в один клик.</li>
    <li><strong>Быстрый переключатель в генерациях:</strong> рядом с кнопкой запуска есть компактный тумблер <strong>«Подпись»</strong>. Оригиналы не перезаписываются — даже при повторном запуске с фиксированным сидом студия создаёт отдельный чистый файл для наложения.</li>
  </ul>
  {shot("16_settings_watermark", "Рис. 6.3. Редактор Авторской подписи с мини-библиотекой пресетов и живым предпросмотром.")}

  <h3 id="sec-6-4">Обновления программы (GitHub Releases)</h3>
  <p>
    В разделе <strong>Настройки → Основные → Обновления</strong> встроена безопасная система проверки
    и установки свежих релизов напрямую с GitHub (без облачных аккаунтов и лишних установщиков):
  </p>
  <ul>
    <li><strong>Автоматическая и ручная проверка:</strong> студия тихо проверяет наличие новой версии через несколько секунд после старта (если включён соответствующий переключатель). Ошибки сети не показывают навязчивых окон. Отдельный тумблер позволяет получать уведомления о бета-версиях (<strong>Pre-release</strong>).</li>
    <li><strong>Модальное окно обновления:</strong> при появлении новой версии рядом с номером в левом меню загорается компактный бейдж. В окне видны Release Notes, размер установщика и кнопки <strong>«Открыть на GitHub»</strong>, <strong>«Позже»</strong> и <strong>«Пропустить версию»</strong>.</li>
    <li><strong>Скачивание и проверка <code>SHA256SUMS.txt</code>:</strong> установщик потоково загружается во временную папку <code>%TEMP%\XAXiX_Studio_Updates\</code>. Контрольная сумма SHA-256 сверяется автоматически — при несовпадении битый файл удаляется и установка отменяется.</li>
    <li><strong>Безопасное обновление поверх:</strong> если идёт активная генерация, студия попросит подтверждение, корректно остановит фоновые процессы (<code>ComfyUI</code> / <code>llama.cpp</code>) и запустит установщик. Вся ваша рабочая папка <code>XAXiX_Workspace</code> (проекты, модели, LoRA и галерея) полностью сохраняется.</li>
  </ul>

  <h3 id="sec-6-5">Горячие клавиши и экономия видеопамяти</h3>
  <table>
    <thead>
      <tr><th>Сочетание</th><th>Действие</th></tr>
    </thead>
    <tbody>
      <tr><td><span class="kbd">Ctrl</span> + <span class="kbd">K</span></td><td>Быстрая палитра команд и переход по любым разделам и пресетам</td></tr>
      <tr><td><span class="kbd">Ctrl</span> + <span class="kbd">Enter</span></td><td>Запуск генерации из поля ввода</td></tr>
      <tr><td><span class="kbd">Esc</span></td><td>Закрытие открытых окон, диалогов и панели очереди</td></tr>
      <tr><td><span class="kbd">Ctrl</span> + <span class="kbd">Z</span> / <span class="kbd">Ctrl</span> + <span class="kbd">Shift</span> + <span class="kbd">Z</span></td><td>Отмена и повтор мазка на холсте редактирования</td></tr>
      <tr><td>Колёсико / СКМ (или Пробел + ЛКМ)</td><td>Масштабирование (100%–500%) и перемещение по холсту и в шторке «До / После»</td></tr>
    </tbody>
  </table>

  <div class="grid-2">
    <div class="card">
      <h4>Как экономить видеопамять (VRAM)</h4>
      <ul>
        <li>Подбирайте композицию в режиме <strong>Черновик</strong> — это быстрее и безопаснее на картах 8–12 ГБ.</li>
        <li>Для видео включайте быстрый кодек (<strong>INT8 VAE</strong>) — работает и на NVIDIA, и на AMD RX 7000/9000.</li>
        <li><strong>Автовыгрузка помощника:</strong> после улучшения промпта текстовый ИИ автоматически освобождает память перед генерацией фото/видео.</li>
        <li>Нажимайте <span class="btn-ref">Сброс VRAM</span> в шапке перед переходом к длинному видео.</li>
      </ul>
    </div>
    <div class="card">
      <h4>Если возникла ошибка</h4>
      <ul>
        <li>Проверьте статус <strong>Движок</strong> в шапке и при необходимости нажмите <span class="btn-ref">Перезапустить ComfyUI</span>.</li>
        <li>Нажмите кнопку <span class="btn-ref">Отчёт для ИИ</span> в нижней консоли — программа сохранит подробный диагностический файл.</li>
        <li>Приложите этот файл к вашему обращению — по нему причину найдут за минуты.</li>
      </ul>
    </div>
  </div>

  <div class="callout callout-warn">
    <strong class="tag">Важно</strong>
    Не удаляйте и не переименовывайте служебные подпапки внутри рабочей папки студии вручную —
    используйте для этого <strong>Галерею</strong>, <strong>Менеджер LoRA</strong> и <strong>Настройки → Модели и компоненты</strong>.
  </div>

  <div class="card" style="margin-top:8px;">
    <h4>Контакты, обновления и сообщество</h4>
    <p style="margin:0;font-size:8.6pt;">
      <strong>GitHub:</strong> <a href="https://github.com/mrtek/xaxix-studio" style="color:#c2410c;">github.com/mrtek/xaxix-studio</a> ·
      <strong>Telegram-канал:</strong> <a href="https://t.me/xaxix_studio" style="color:#c2410c;">t.me/xaxix_studio</a> — анонсы релизов, новости разработки и обратная связь.
    </p>
  </div>

  <p class="privacy-note">
    XAXiX Studio v{version} · Руководство пользователя (RU) · {today}
  </p>
</section>

</body>
</html>
"""


def build_html_en(version: str, shot_dir: Path) -> str:
    """Builds the English User Manual HTML reusing the exact RU stylesheet and EN screenshot resolver."""
    logo_uri = img_to_data_uri(REPO_ROOT / "resources" / "xaxix_studio_logo.svg")
    svgs = {k: REPO_ROOT / rel for k, rel in GUIDE_SVGS}

    def shot(name: str, cap: str) -> str:
        return render_shot(shot_dir, name, cap, lang="en")

    def shot_opt(name: str, cap: str) -> str:
        if resolve_shot_path(shot_dir, name, lang="en") is not None:
            return render_shot(shot_dir, name, cap, lang="en")
        return ""

    def gsvg(key: str, cap: str) -> str:
        return render_svg_card(svgs[key], cap)

    # Reuse exact print CSS from the Russian template (only swap footer strings)
    ru_sample = build_html_ru(version, TEMP_DIR / "screenshots_ru")
    style_match = re.search(r"<style>(.*?)</style>", ru_sample, flags=re.S)
    style_css = style_match.group(1) if style_match else ""
    style_css = style_css.replace(
        f'content: "XAXiX Studio v{version} · Руководство пользователя";',
        f'content: "XAXiX Studio v{version} · User Manual";',
    ).replace(
        'content: "Стр. " counter(page) " из " counter(pages);',
        'content: "Page " counter(page) " of " counter(pages);',
    )

    today = time.strftime("%Y-%m-%d")

    return f"""<!DOCTYPE html>
<html lang="en">
<head>
<meta charset="utf-8" />
<title>XAXiX Studio — User Manual (v{version})</title>
<style>{style_css}</style>
</head>
<body>

<!-- ==================== COVER PAGE ==================== -->
<section class="cover">
  <div>
    <div class="cover-top">
      <div class="cover-brand">
        <img src="{logo_uri}" alt="XAXiX Studio" />
        <div class="cover-brand-name">XAXiX <span>Studio</span></div>
      </div>
      <div class="version-pill">Version {version}</div>
    </div>

    <div class="cover-hero">
      <div class="cover-kicker">User Manual</div>
      <h1>Create Images, Videos &amp; Music Clips Locally</h1>
      <p class="cover-sub">
        Complete step-by-step guide to the local-first AI studio with no clouds, subscriptions, or built-in filters:
        image generation and editing, video with synchronized audio, multi-scene directing, character library,
        and built-in GitHub Releases updates.
      </p>

      <div class="cover-features">
        <div class="cover-feat">
          <strong>Images &amp; Editing</strong>
          <span>4 image engines, mask inpainting, SAM3 prompt selection, MI-GAN Magic Erase, Character Sheet, and smart presets.</span>
        </div>
        <div class="cover-feat">
          <strong>Video with Audio</strong>
          <span>Text-to-Video, Image-to-Video, First &amp; Last Frame, Ref2VA with voice, Remaster 2K, and Character Swap.</span>
        </div>
        <div class="cover-feat">
          <strong>Director / Clips</strong>
          <span>4-step workflow for short films and music videos with consistent cast, locations, props, and timeline assembly.</span>
        </div>
        <div class="cover-feat">
          <strong>Local &amp; Free</strong>
          <span>Everything stays in one portable workspace folder on your drive. Full bilingual RU / EN interface built in.</span>
        </div>
      </div>

      <div class="cover-req">
        <h3>System Requirements</h3>
        <ul>
          <li><strong>OS:</strong> Windows 10 or Windows 11 (64-bit)</li>
          <li><strong>GPU:</strong> NVIDIA RTX 20xx+ or <strong>AMD Radeon RX 7000/9000 (ROCm)</strong> with fast INT8 VAE — 8 GB VRAM minimum</li>
          <li><strong>RAM:</strong> <strong>16 GB</strong> minimum (comfortably handled via automatic LLM unloading and light Qwen3.5-9B profile; 32 GB recommended for 35B and long video)</li>
          <li><strong>Storage:</strong> Fast SSD / NVMe (60–120 GB free space recommended)</li>
        </ul>
      </div>
    </div>
  </div>

  <div class="cover-footer">
    <span>Updated: {today}</span>
    <span>Screenshots captured from the live studio UI (EN where available; personal media blurred)</span>
  </div>
</section>

<!-- ==================== TABLE OF CONTENTS ==================== -->
<section class="toc">
  <h2 class="section-title"><span class="num">Contents</span> Table of Contents</h2>
  <p>Click any section to jump directly to the guide.</p>

  <ul class="toc-list">
    <li class="toc-group">
      <a class="toc-main" href="#sec-1"><span>Section 1.</span> First Launch &amp; Interface</a>
      <div class="toc-subs">
        <a href="#sec-1-1">Setup Wizard &amp; Drive Selection</a>
        <a href="#sec-1-2">Language Toggle &amp; Sidebar</a>
        <a href="#sec-1-3">Top Bar, Job Queue &amp; Clear VRAM</a>
        <a href="#sec-1-4">Console &amp; AI Report</a>
      </div>
    </li>
    <li class="toc-group">
      <a class="toc-main" href="#sec-2"><span>Section 2.</span> Images</a>
      <div class="toc-subs">
        <a href="#sec-2-1">Text to Image &amp; Model Selection</a>
        <a href="#sec-2-2">Prompt Enhancer, Civitai &amp; Comparison Grid</a>
        <a href="#sec-2-3">Reference to Image &amp; @Character Mentions</a>
        <a href="#sec-2-4">Edit Image, SAM3 &amp; Magic Erase</a>
        <a href="#sec-2-5">Character Sheet</a>
        <a href="#sec-2-6">Smart Presets Catalog</a>
      </div>
    </li>
    <li class="toc-group">
      <a class="toc-main" href="#sec-3"><span>Section 3.</span> Video</a>
      <div class="toc-subs">
        <a href="#sec-3-1">4 Video Modes &amp; Next-Gen Models</a>
        <a href="#sec-3-2">Dialogue, Stress Marks &amp; Video to Prompt</a>
        <a href="#sec-3-3">Remaster 2K</a>
        <a href="#sec-3-4">Character Swap</a>
      </div>
    </li>
    <li class="toc-group">
      <a class="toc-main" href="#sec-4"><span>Section 4.</span> Director / Clips</a>
      <div class="toc-subs">
        <a href="#sec-4-1">Project Mode: Mini-Film or Music Clip</a>
        <a href="#sec-4-2">4 Steps from Idea to Assembly &amp; Quality Tips</a>
      </div>
    </li>
    <li class="toc-group">
      <a class="toc-main" href="#sec-5"><span>Section 5.</span> Gallery, Characters &amp; LoRA Manager</a>
      <div class="toc-subs">
        <a href="#sec-5-1">Gallery &amp; Lightbox</a>
        <a href="#sec-5-2">Characters (@Name)</a>
        <a href="#sec-5-3">LoRA Manager</a>
      </div>
    </li>
    <li class="toc-group">
      <a class="toc-main" href="#sec-6"><span>Section 6.</span> Settings, Updates, Watermark &amp; AI Rules</a>
      <div class="toc-subs">
        <a href="#sec-6-1">Themes &amp; Models &amp; Components</a>
        <a href="#sec-6-2">AI Assistant Rules (Skills)</a>
        <a href="#sec-6-3">Watermark &amp; Signature Library</a>
        <a href="#sec-6-4">Application Updates (GitHub Releases)</a>
        <a href="#sec-6-5">Shortcuts, VRAM Tips &amp; Contacts</a>
      </div>
    </li>
    <li class="toc-group">
      <a class="toc-main" href="#sec-7"><span>Section 7.</span> Assistant (Local AI)</a>
      <div class="toc-subs">
        <a href="#sec-7-1">Chat, Vision &amp; Whisper Voice Input</a>
        <a href="#sec-7-2">Action Cards, Logs &amp; Safety</a>
      </div>
    </li>
  </ul>

  <div class="callout callout-tip" style="margin-top:20px;">
    <strong class="tag">Tip</strong>
    If this is your first run, complete the <strong>Setup Wizard</strong>, pick the fastest drive with ample free space,
    and open <strong>Images</strong>. Every workspace includes a quick help button in the top-right corner with
    compact visual guides.
  </div>
</section>

<!-- ==================== SECTION 1 ==================== -->
<section id="sec-1">
  <h2 class="section-title"><span class="num">01</span> First Launch &amp; Interface</h2>

  <h3 id="sec-1-1">Setup Wizard &amp; Workspace Folder</h3>
  <p>
    On first launch, XAXiX Studio detects your GPU, VRAM, system RAM, and attached drives.
    All engines, models, custom nodes, and generated outputs live inside <strong>one portable folder</strong>
    (e.g., <code>G:\\XAXiX_Workspace</code>), keeping your OS drive and Windows registry clean.
  </p>
  <ol>
    <li>Select the fastest drive (NVMe SSD recommended) in the left column.</li>
    <li>Review the optional components in the right column — core backends are pre-selected automatically.</li>
    <li>Click install; once ready, click <span class="btn-ref">To Studio</span> to enter the workspace.</li>
  </ol>
  {shot("01_wizard", "Fig. 1.1. Setup Wizard: automatic workspace folder selection and component installation.")}

  <h3 id="sec-1-2">Language Switcher &amp; Sidebar</h3>
  <p>
    Switch between <span class="btn-ref">RU</span> and <span class="btn-ref">EN</span> anytime in the Setup Wizard,
    in Settings, or at the bottom of the left sidebar. In English mode, Russian-specific helpers (translation and
    stress-mark insertion) are automatically hidden to streamline the UI and speed up the prompt agent.
  </p>
  <p>
    The sidebar lists all sections: <strong>Images</strong>, <strong>Video</strong>, <strong>Director / Clips</strong>,
    <strong>Assistant</strong>, <strong>Gallery</strong>, <strong>Characters</strong>, <strong>LoRA Manager</strong>,
    and <strong>Settings</strong>. Drag the right edge to resize or collapse the sidebar for extra canvas space.
  </p>

  <h3 id="sec-1-3">Top Bar, Job Queue &amp; Clear VRAM</h3>
  <ul>
    <li><strong>Telemetry (CPU / RAM / GPU / VRAM):</strong> live hardware utilization monitors.</li>
    <li><strong>Job Queue:</strong> opens the persistent task queue saved to disk across restarts.</li>
    <li><strong>Disk badge (e.g., <code>G:\\ NVMe SSD</code>):</strong> click to open your workspace folder in Explorer.</li>
    <li><strong><span class="btn-ref">Clear VRAM</span>:</strong> unloads ComfyUI models and stops llama.cpp to immediately free VRAM and RAM.</li>
    <li><strong>Engine &amp; AI Agent badges:</strong> live readiness indicators for generation and prompt enhancement.</li>
  </ul>

  <h3 id="sec-1-4">Bottom Console &amp; AI Report</h3>
  <p>
    The bottom <strong>Console</strong> bar shows the current status and log line count. Expand it to inspect logs,
    run <span class="btn-ref">Restart ComfyUI</span>, or click <span class="btn-ref">AI Report</span> to generate a
    compact diagnostic summary of your hardware and recent events for bug reports.
  </p>
</section>

<!-- ==================== SECTION 2 ==================== -->
<section id="sec-2" class="page-break">
  <h2 class="section-title"><span class="num">02</span> Images</h2>
  <p>
    The <strong>Images</strong> section combines 5 tabs: <strong>Text to Image</strong>, <strong>Reference to Image</strong>,
    <strong>Edit Image</strong>, <strong>Character Sheet</strong>, and <strong>Smart Presets</strong>.
  </p>

  <h3 id="sec-2-1">Text to Image &amp; Model Selection</h3>
  <p>
    Describe your scene, choose an aspect ratio, and click the main Generate button. Switch between 4 image engines:
  </p>
  <table>
    <thead>
      <tr><th>Model</th><th>Strengths</th><th>Best For</th></tr>
    </thead>
    <tbody>
      <tr><td><strong>Qwen Image 2.1</strong></td><td>Strong anatomy, complex scene understanding, up to 10 references</td><td>General photography, portraits, editing, native PNG alpha</td></tr>
      <tr><td><strong>FLUX Klein 9B</strong></td><td>Fast 4-step generation, crisp contrast, SNOFS support</td><td>Speed, expressive lighting, artistic renders</td></tr>
      <tr><td><strong>MOSS PM</strong></td><td>Expressive SFW &amp; unrestricted styling</td><td>Creative, genre, and stylized compositions</td></tr>
      <tr><td><strong>Ideogram 4.6</strong></td><td>Accurate typography, layout design, targeted box/text editing</td><td>Posters, logos, signage, clean graphic edits</td></tr>
    </tbody>
  </table>
  <p>
    Use <strong>Draft</strong> mode for fast composition tests at lower VRAM cost. When ready, disable Draft and
    raise steps (<code>Qwen Image 2.1</code> supports clean 8, 12, and native CFG 1.0 24-step modes) or enable
    <strong>2× Upscale</strong> (<strong>Nomos</strong> or diffusion <strong>SeedVR2</strong>). For <code>Qwen Image 2.1</code>,
    enable <strong>Transparent background (PNG)</strong> to output real RGBA PNG files (<code>PNG α</code>).
  </p>
  {shot("02_images_txt2img", "Fig. 2.1. Text to Image tab: prompt controls on the left, live result canvas on the right.")}
  {gsvg("txt2img_1", "Text-to-Image generation flow.")}

  <h3 id="sec-2-2">Prompt Enhancer, Civitai Library &amp; Comparison Grid</h3>
  <ul>
    <li><strong>Enhance vs Direct:</strong> the local AI agent expands short descriptions with lighting, framing, and matching LoRAs, or sends your prompt untouched in Direct mode.</li>
    <li><strong>Civitai Prompt Library:</strong> browse community prompts, inspect metadata, and import prompt, aspect ratio, LoRAs, and fixed seed in one click.</li>
    <li><strong>Comparison Grid:</strong> run one prompt across multiple models, LoRA weights, steps, or seeds and export a side-by-side PNG contact sheet.</li>
  </ul>

  <h3 id="sec-2-3" class="page-break">Reference to Image &amp; @Character Mentions</h3>
  <p>
    Attach 1–10 reference images (<code>Qwen Image 2.1</code> supports up to 10; <code>MOSS-Image + SnapRef</code> up to 4)
    to preserve face, clothing, style, or composition. Click an <strong>@Name</strong> chip below the prompt to insert a
    saved character's description and portraits automatically. Use the edit strength slider to balance likeness against
    creative freedom.
  </p>
  {shot("03_images_ref2img", "Fig. 2.2. Reference to Image with multi-reference slots and @Character mentions.")}
  {gsvg("ref2img_1", "Identity and style preservation from references.")}

  <h3 id="sec-2-4">Edit Image, SAM3 &amp; Magic Erase</h3>
  <p>
    Upload a photo, mask the target area, and apply your edit using the toolbar above the canvas:
  </p>
  <div class="grid-2">
    <div class="card">
      <h4>Masking &amp; Selection</h4>
      <ul>
        <li><strong>Brush / Eraser:</strong> manual mask painting with accurate cursor scaling across 100%–500% zoom.</li>
        <li><strong>SAM3 auto-selection:</strong> click an object or type a word (e.g., <em>jacket</em>, <em>sign</em>, <em>background</em>) to generate a mask instantly.</li>
        <li><strong>Quick action chips:</strong> Edit, Remove, Insert object, Face swap, Background / Lighting.</li>
      </ul>
    </div>
    <div class="card">
      <h4>Magic Erase &amp; Comparison</h4>
      <ul>
        <li><strong>MI-GAN Magic Erase:</strong> removes wires, logos, and unwanted objects on the spot without spinning up ComfyUI and auto-saves to Gallery.</li>
        <li><strong>Preview modes:</strong> Editor, Before / After slider, Layer / Eraser (blend back to original), and Side by Side.</li>
        <li><strong>Result actions:</strong> Use as Base Image or Save to Gallery.</li>
      </ul>
    </div>
  </div>
  <p>
    With <strong>Ideogram 4.6</strong> selected, extra editing tools appear: <strong>Box edit</strong> (up to 2 rectangular zones),
    <strong>Text on image</strong>, and <strong>Outpaint / Rotate</strong>.
  </p>
  {shot("04_images_edit", "Fig. 2.3. Edit Image workspace: mask brush, SAM3, Magic Erase, and quick chips.")}
  {gsvg("edit_2", "Masked image editing workflow.")}

  <h3 id="sec-2-5" class="page-break">Character Sheet</h3>
  <p>
    Generates consistent multi-angle character sheets (4, 5, or 6 panels: front, side, back, close-up portrait, and expressions).
    On the <code>Basic4</code> layout, the 4th close-up portrait panel is isolated from lower-body clothing
    (<code>Qwen Image 2.1</code>), with balanced proportions and clean studio backdrops (<code>FLUX Klein 9B</code>).
    An optional <strong>Flux2-Klein-9B-Consistency V2</strong> LoRA (~331 MB in <strong>Models &amp; Components</strong>)
    automatically improves face likeness in FLUX portrait presets.
  </p>
  {shot("05_images_charsheet", "Fig. 2.4. Character Sheet tab with layout and outfit selectors.")}
  {gsvg("charsheet_1", "Multi-angle character sheet layout.")}

  <h3 id="sec-2-6">Smart Presets Catalog</h3>
  <p>
    Pick a preset and drop an image — XAXiX Studio selects the right engine, prompt template, and LoRAs automatically.
  </p>
  {shot("06_images_presets", "Fig. 2.5. Smart Presets tab with one-click workflows.")}
  <table>
    <thead>
      <tr><th>Preset</th><th>What It Does</th></tr>
    </thead>
    <tbody>
      <tr><td><strong>Art → Photo</strong></td><td>Converts illustrations, comics, or anime into realistic photos while preserving layout and text</td></tr>
      <tr><td><strong>Restore (Adonis)</strong></td><td>Recovers old, compressed, or blurry photos (fast, 2-pass, or deep modes)</td></tr>
      <tr><td><strong>Restore 4 MP (Ideogram 4.6)</strong></td><td>Upscales and restores fine detail up to 4 MP (2 MP cap on 8–12 GB VRAM)</td></tr>
      <tr><td><strong>Real Skin (De-gloss)</strong></td><td>Removes glossy AI skin shine and restores natural skin pores</td></tr>
      <tr><td><strong>Replace Text / Localize</strong></td><td>Edits or translates signage and poster text while keeping perspective intact</td></tr>
      <tr><td><strong>Physique / Muscle</strong></td><td>Adjusts muscle definition and build with optional face preservation</td></tr>
      <tr><td><strong>Photo → Anime / Comic</strong></td><td>Stylizes photos into 2D anime, 2.5D, manga line art, or comic styles</td></tr>
      <tr><td><strong>Make Selfie</strong></td><td>Reframes a portrait into a candid selfie (uses Consistency V2 on FLUX Klein 9B)</td></tr>
      <tr><td><strong>Phone / Film</strong></td><td>Adds smartphone, 35mm film, or 90s flash realism to clean renders</td></tr>
      <tr><td><strong>Cinema Relight</strong></td><td>Re-lights scenes for golden hour, neon, rain, noir, or studio atmosphere</td></tr>
      <tr><td><strong>Age Shift (Time Machine)</strong></td><td>Smoothly ages or de-ages a portrait between 18 and 95 years</td></tr>
      <tr><td><strong>Outfit Change</strong></td><td>Gender-aware clothing swap for men, women, and mixed groups while keeping heads and aspect ratio</td></tr>
      <tr><td><strong>Remove Mosaic / Decensor</strong></td><td>Automatically detects and artistically reconstructs pixelated/mosaic regions</td></tr>
      <tr><td><strong>Remove Background (PNG)</strong></td><td>Cuts out the subject onto a real transparent PNG alpha background (<code>Qwen Image 2.1</code>)</td></tr>
      <tr><td><strong>Pixel Art Clean</strong></td><td>Snaps grids and palettes of pixel art locally on CPU</td></tr>
    </tbody>
  </table>
</section>

<!-- ==================== SECTION 3 ==================== -->
<section id="sec-3" class="page-break">
  <h2 class="section-title"><span class="num">03</span> Video</h2>
  <p>
    Generate video clips with synchronized speech, music, and ambient audio, upscale footage to 2K,
    or swap characters directly inside existing videos.
  </p>

  <h3 id="sec-3-1">4 Video Modes &amp; Next-Gen Models</h3>
  <table>
    <thead>
      <tr><th>Model Slot</th><th>Model (12–16+ GB VRAM)</th><th>Notes</th></tr>
    </thead>
    <tbody>
      <tr><td><strong>Primary</strong></td><td><strong>Singularity V3 (w4a8)</strong></td><td>Compact flagship (~13.7 GB) for cinema, portraits, and audio-synced video; ~720p fits on 12 GB VRAM.</td></tr>
      <tr><td><strong>18+ Option</strong></td><td><strong>PRISM 18+ (w6a8)</strong></td><td>Baked-in Turbo accelerator (~15.9 GB); conflicting external accelerators are disabled automatically.</td></tr>
    </tbody>
  </table>
  <p style="font-size:8.9pt;color:#52525b;">
    <em>Note:</em> GPUs with <strong>8–10 GB VRAM</strong> automatically use proven GGUF weights (<code>Singularity V2</code> / <code>10Eros Turbo</code>).
    <strong>AMD Radeon RX 7000/9000 (ROCm)</strong> GPUs support the faster <strong>INT8 VAE</strong> (2.6 GB vs 4.97 GB).
  </p>
  <ul>
    <li><strong>Text to Video:</strong> create scenes from scratch with camera direction and native audio.</li>
    <li><strong>Image to Video:</strong> animate a starting image locked at 0.00 s.</li>
    <li><strong>First &amp; Last Frame:</strong> interpolate a smooth transition between two frames.</li>
    <li><strong>Reference to Video (Ref2VA):</strong> accepts up to <strong>9 images</strong>, <strong>3 videos</strong>, and <strong>3 audio clips</strong> with optional <strong>CodecOPSD</strong> speedup.</li>
    <li><strong>Live preview:</strong> displays intermediate latent frames during rendering so you can spot issues early and cancel.</li>
    <li><strong>No speech (silent) toggle:</strong> prevents unwanted lip movement, talking, or singing on silent shots and informs the prompt enhancer.</li>
  </ul>
  {shot("07_videos_txt2vid", "Fig. 3.1. Text to Video tab with aspect ratio, duration, and audio controls.")}
  {shot("08_videos_ref2va", "Fig. 3.2. Reference to Video tab with multi-slot image, video, and audio inputs.")}
  <div class="svg-row">
    {gsvg("txt2vid_2", "Text-to-Video generation workflow.")}
    {gsvg("first_last_1", "First & Last Frame transition workflow.")}
  </div>

  <h3 id="sec-3-2">Dialogue, Stress Marks &amp; Video to Prompt</h3>
  <ul>
    <li><strong>Dialogue &amp; pacing:</strong> write concise lines matching the clip duration for natural lip-sync.</li>
    <li><strong>Per-second staging:</strong> describe events across intervals (e.g., 0–2 s, 2–5 s) for tighter camera direction.</li>
    <li><strong>Video to Prompt + Whisper:</strong> upload a reference clip to transcribe speech and extract a reusable visual prompt.</li>
  </ul>
  {gsvg("ref2va_1", "Connecting multiple image, video, and audio references.")}

  <h3 id="sec-3-3" class="page-break">Remaster 2K</h3>
  <p>
    Load a video from disk or Gallery, choose an upscale mode, and compare results in <strong>Before / After</strong>
    or <strong>Side by Side</strong> view. Supports hardware scaling (NVIDIA RTX VSR) and fast video decoding.
  </p>
  {gsvg("remaster2k_1", "2K video remastering and upscale pipeline.")}

  <h3 id="sec-3-4">Character Swap</h3>
  <p>
    Replace a person in an existing video while keeping motion and original audio intact:
  </p>
  <div class="grid-2">
    <div class="card">
      <h4>Masked Swap (Precise)</h4>
      <p>Builds a subject mask, prepares an anchor first frame, and replaces the target character across the clip.</p>
    </div>
    <div class="card">
      <h4>Maskless Swap (Fast)</h4>
      <p>Lightweight swap mode for quick appearance transfer without manual mask cleanup.</p>
    </div>
  </div>
  {shot("09_videos_charswap", "Fig. 3.3. Character Swap workspace with video, hero reference, and swap mode selectors.")}
  <div class="svg-row">
    {gsvg("charswap_1", "Step 1: source video and replacement character.")}
    {gsvg("charswap_3", "Step 3: mask refinement tools.")}
  </div>
</section>

<!-- ==================== SECTION 4 ==================== -->
<section id="sec-4" class="page-break">
  <h2 class="section-title"><span class="num">04</span> Director / Clips</h2>
  <p>
    <strong>Director / Clips</strong> turns an idea, screenplay, or audio track into a complete short film or music
    video made of consistent scenes. Changes are auto-saved continuously as you switch steps or tabs.
  </p>

  <h3 id="sec-4-1">Project Mode: Mini-Film or Music Clip</h3>
  <ul>
    <li><strong>Mini-Film:</strong> story-driven shot breakdown with dialogue, actions, and scene continuity.</li>
    <li><strong>Music Clip:</strong> attach a track for automatic beat/section alignment across verses and choruses.</li>
  </ul>

  <h3 id="sec-4-2">4 Steps from Idea to Final Cut</h3>
  <table>
    <thead>
      <tr><th>Step</th><th>Stage</th><th>What You Do</th></tr>
    </thead>
    <tbody>
      <tr><td><strong>1</strong></td><td><strong>Idea &amp; Song / Script</strong></td><td>Describe the concept, attach audio, and choose <strong>Song / MV</strong> or <strong>Voiceover / Podcast</strong> (voiceover disables automatic singing and lip-sync).</td></tr>
      <tr><td><strong>2</strong></td><td><strong>Casting &amp; Props</strong></td><td>Build reference cards for characters, locations, and props so they stay consistent across shots.</td></tr>
      <tr><td><strong>3</strong></td><td><strong>Storyboard &amp; Shoot</strong></td><td>Adjust shot boundaries on the audio timeline, upload custom start frames, shoot takes, and pick the best take per scene.</td></tr>
      <tr><td><strong>4</strong></td><td><strong>Assembly &amp; Export</strong></td><td>Configure cuts/crossfades and audio mix, export <code>.srt</code> subtitles, reshoot or upscale clips, and assemble the final MP4.</td></tr>
    </tbody>
  </table>
  {shot("10_director", "Fig. 4.1. Director / Clips — Step 1 (concept, audio mode, and 4-step header).")}

  <div class="grid-2">
    <div class="card">
      <h4>Step 3 — Storyboard &amp; Shoot</h4>
      <ul>
        <li><strong>Interactive Audio Timeline (Rolling Edit):</strong> drag dividers between adjacent shots to resize symmetrically with <code>0.5s</code> magnetic snapping (hold <span class="kbd">Shift</span> for <code>0.1s</code>).</li>
        <li><strong>Auto-shift &amp; <span class="btn-ref">Align</span>:</strong> changing a shot's duration (<code>5s / 8s / 10s / 15s / 20s</code>) shifts following shots automatically; click <span class="btn-ref">Align</span> to clear overlaps in one click.</li>
        <li><strong>Flexible shooting:</strong> custom start frames, seamless 10-second multi-segment continuations using the actual last 22 frames, and batch shooting with <span class="btn-ref">Shoot All Shots</span>.</li>
      </ul>
    </div>
    <div class="card">
      <h4>Step 4 — Assembly &amp; Export</h4>
      <ul>
        <li><strong>Transitions:</strong> switch globally between Hard Cut and 0.4s Crossfade across the timeline.</li>
        <li><strong>Auto loudness:</strong> normalizes final audio levels automatically.</li>
        <li><strong><code>.srt</code> subtitles:</strong> export lyrics, dialogue, or transcript subtitles in one click.</li>
        <li><strong>Clip actions:</strong> reshoot or 2× upscale any clip right from the timeline (upscale creates a new take without overwriting the original).</li>
      </ul>
    </div>
  </div>
  {shot_opt("10b_director_step3", "Fig. 4.2. Step 3 Storyboard & Shoot: interactive timeline, shot cards, and shoot controls.")}
  {shot_opt("10c_director_step4", "Fig. 4.3. Step 4 Assembly & Export: transitions, audio mix, SRT export, and clip actions.")}

  <div class="card" style="margin-top:10px;border-color:#fed7aa;background:#fff7ed;">
    <h4 style="color:#c2410c;">Final Mode &amp; Quality / Stability Tips</h4>
    <p style="margin:4px 0 6px 0;font-size:8.7pt;">
      When switching to <strong>Final</strong> mode while resolution is set to <code>~360p</code> (<code>fast</code>),
      XAXiX Studio automatically raises the preset to <strong><code>480p + Upscale</code></strong> (<code>standard</code> +
      <code>use_latent_upscale</code>). You can still select <code>fast</code> manually — a warning badge with a 1-click
      quick-fix button will appear next to <span class="btn-ref">Shoot All Shots</span>.
    </p>
    <ul style="font-size:8.6pt;margin:0;padding-left:18px;">
      <li><strong>Avoid <code>~360p</code> for finals:</strong> wide shots soften small faces at 360p. Use <strong><code>480p + Upscale</code></strong> or <strong><code>720p</code></strong> paired with <strong>Keyframe-First</strong> for crisp results.</li>
      <li><strong>Generate location &amp; prop refs:</strong> generate reference images in Casting not only for characters, but also for key locations and props to prevent outfit and background drift.</li>
      <li><strong>1 reference per character &amp; gentle sliders:</strong> <code>ref2va</code> passes <strong>1 primary image per character</strong> to prevent twin spawning. Keep slider LoRAs (e.g., <em>RealismSlider</em>) at moderate weights (<code>0.3–0.5</code>) to avoid motion jitter.</li>
      <li><strong><code>INT8 VAE</code> on 16 GB VRAM:</strong> usually unnecessary on 16 GB GPUs — leave it off for maximum sharpness.</li>
      <li><strong>Resilient batch shooting:</strong> automatically retries transient ComfyUI failures, skips a persistently failing scene instead of aborting the whole overnight run (reporting a summary at the end), clears ComfyUI history between shots, and persists <code>timeline</code> after assembly.</li>
    </ul>
  </div>
</section>

<!-- ==================== SECTION 7 ==================== -->
<section id="sec-7" class="page-break">
  <h2 class="section-title"><span class="num">07</span> Assistant (Local AI)</h2>
  <p>
    The built-in <strong>Assistant</strong> tab runs locally on your installed <code>Qwen3.5</code> model
    (<code>9B</code> or <code>35B-A3B</code>) with zero internet, cloud accounts, or subscriptions.
  </p>

  <h3 id="sec-7-1">Chat, Vision Attachments &amp; Whisper Voice Input</h3>
  <ul>
    <li><strong>Streaming replies:</strong> answers appear in real time with one-click copy buttons on prompt blocks.</li>
    <li><strong>Image analysis (VLM):</strong> attach up to 3 images via <span class="kbd">Ctrl</span>+<span class="kbd">V</span>, drag-and-drop, disk picker, or Gallery.</li>
    <li><strong>Local Whisper voice input:</strong> click the mic and speak. Recording stops automatically after <strong>2 seconds of silence</strong> and inserts the transcript. Click again or press Stop to finish manually.</li>
    <li><strong>Chat history:</strong> collapsible left sidebar stores past conversations with auto-generated titles.</li>
  </ul>
  {shot("15_assistant", "Fig. 7.1. Assistant tab: chat history, model selector, VRAM status, and two-row composer.")}

  <h3 id="sec-7-2">Action Cards, Logs &amp; Safety</h3>
  <ul>
    <li><strong>Safe Action Cards:</strong> buttons beneath replies can send a prompt to Photo/Video, open a preset, jump to a tab, or open <strong>Models &amp; Components</strong> — executed <strong>only on your explicit click</strong>.</li>
    <li><strong>Studio log diagnostics:</strong> toggle <strong>Attach studio log</strong> (or ask about an error) to include the last 40 in-memory log lines.</li>
    <li><strong>Read-only sandbox &amp; VRAM control:</strong> no terminal or file-write access. Unload LLM memory anytime via the header button, or let it auto-unload on generation start or after 7 minutes idle.</li>
  </ul>
</section>

<!-- ==================== SECTION 5 ==================== -->
<section id="sec-5" class="page-break">
  <h2 class="section-title"><span class="num">05</span> Gallery, Characters &amp; LoRA Manager</h2>

  <h3 id="sec-5-1">Gallery &amp; Lightbox</h3>
  <p>
    Every generated image, video, character sheet, and Magic Erase result is stored in <strong>Gallery</strong> with
    prompt search, type/favorite filters, S/M/L grid sizing, and multi-select.
  </p>
  <ul>
    <li><strong>Lightbox viewer:</strong> zoom, keyboard navigation, and quick send to Reference, Edit, Remaster 2K, or Video. Transparent PNGs display on a checkerboard with a <strong><code>PNG α</code></strong> badge.</li>
    <li><strong>One-click watermark:</strong> applies your active signature to a <code>_signed</code> copy without modifying the original.</li>
    <li><strong>Upscale &amp; clean export:</strong> upscale directly from Gallery or export a clean copy stripped of embedded metadata.</li>
    <li><strong>Trash &amp; restore:</strong> recover deleted assets before emptying trash.</li>
  </ul>
  {shot("11_gallery", "Fig. 5.1. Gallery view with search, filters, and quick actions (thumbnails blurred for privacy).")}

  <h3 id="sec-5-2">Characters (@Name)</h3>
  <p>
    Create reusable character cards with an <code>@Name</code> handle, appearance description, and reference portraits
    (a Character Sheet works best). Mentioning <code>@Name</code> in Images, Video, or Director injects the character's
    appearance and references automatically.
  </p>

  <h3 id="sec-5-3">LoRA Manager</h3>
  <p>
    In <strong>Auto</strong> mode, the AI agent selects compatible LoRAs strictly matching your chosen engine.
    Switch to manual mode to tweak weights, download curated LoRAs from the built-in catalog, or drop your own
    <code>.safetensors</code> files into the workspace folder.
  </p>
  {shot("12_loras", "Fig. 5.2. LoRA Manager: built-in catalog, engine filters, and installed adapters.")}
</section>

<!-- ==================== SECTION 6 ==================== -->
<section id="sec-6" class="page-break">
  <h2 class="section-title"><span class="num">06</span> Settings, Updates, Watermark &amp; AI Rules</h2>

  <h3 id="sec-6-1">Themes &amp; Models &amp; Components</h3>
  <p>
    Under <strong>General</strong>, change your workspace folder, interface language (<span class="btn-ref">RU / EN</span>),
    one of <strong>6 UI themes</strong> (<em>Dark PH</em>, <em>Dark RT</em>, <em>Dark XN</em>, <em>Classic Dark</em>,
    <em>Classic Light</em>, <em>Light XH</em>), and the <strong>AI Assistant profile</strong>:
    <strong>Light 9B (~6.1 GB)</strong> (default on PCs up to 32 GB RAM) or <strong>Max 35B</strong>.
  </p>
  <p>
    Under <strong>Models &amp; Components</strong>, verify installed modules, download optional accelerators
    (INT8 VAE, Remaster 2K, SAM3, Magic Erase, Consistency V2), and update engines in one click.
  </p>
  {shot("13_settings", "Fig. 6.1. Settings → General: theme, language, and workspace controls.")}

  <h3 id="sec-6-2">AI Assistant Rules (Skills)</h3>
  <p>
    Toggle or customize the rules guiding the prompt enhancer — for example, enforcing natural lighting,
    dialogue acting cues, or a consistent visual style across runs.
  </p>
  {shot("14_settings_skills", "Fig. 6.2. AI Assistant Rules editor for fine-tuning prompt behavior.")}

  <h3 id="sec-6-3">Watermark &amp; Signature Library</h3>
  <p>
    Under <strong>Watermark</strong>, design a consistent PNG signature applied cleanly to images and videos:
  </p>
  <ul>
    <li><strong>3 modes:</strong> <em>Text</em> (system fonts, size, color, shadow, stroke), <em>Logo PNG</em> (upload or generate a transparent PNG logo with <code>Qwen Image 2.1</code>), and <em>Logo + Text</em> (left, right, top, or bottom placement).</li>
    <li><strong>Live drag &amp; 8 aspect ratios:</strong> drag directly on the preview and test scaling across <code>1:1</code>, <code>16:9</code>, <code>9:16</code>, <code>4:3</code>, <code>3:4</code>, <code>3:2</code>, <code>2:3</code>, <code>21:9</code>.</li>
    <li><strong>Signature Library:</strong> save, rename, update, and switch between presets (e.g., default vs seasonal).</li>
    <li><strong>Quick toggle:</strong> enable/disable signatures right beside the Generate button without overwriting clean originals.</li>
  </ul>
  {shot("16_settings_watermark", "Fig. 6.3. Watermark editor with preset library and live preview.")}

  <h3 id="sec-6-4">Application Updates (GitHub Releases)</h3>
  <p>
    Under <strong>Settings → General → Updates</strong>, XAXiX Studio includes a built-in updater powered directly
    by GitHub Releases (no accounts or signing keys required):
  </p>
  <ul>
    <li><strong>Automatic &amp; manual checks:</strong> silently checks a few seconds after startup (if enabled) without interrupting you on network errors. A dedicated toggle controls <strong>Pre-release</strong> (beta) notifications.</li>
    <li><strong>Update modal:</strong> when a newer version is found, a subtle badge appears near the version label in the sidebar. Open it to read Release Notes, view file size, open GitHub, or skip that version.</li>
    <li><strong><code>SHA256SUMS.txt</code> verification:</strong> streams the installer into <code>%TEMP%\\XAXiX_Studio_Updates\\</code> and verifies SHA-256 automatically. Corrupted files are deleted and never executed.</li>
    <li><strong>Safe in-place upgrade:</strong> asks confirmation if a generation is running, cleanly stops <code>ComfyUI</code> / <code>llama.cpp</code>, launches the installer, and preserves your entire <code>XAXiX_Workspace</code> folder (projects, models, LoRAs, and Gallery).</li>
  </ul>

  <h3 id="sec-6-5">Keyboard Shortcuts, VRAM Tips &amp; Contacts</h3>
  <table>
    <thead>
      <tr><th>Shortcut</th><th>Action</th></tr>
    </thead>
    <tbody>
      <tr><td><span class="kbd">Ctrl</span> + <span class="kbd">K</span></td><td>Command Palette for quick jumps across tabs and presets</td></tr>
      <tr><td><span class="kbd">Ctrl</span> + <span class="kbd">Enter</span></td><td>Start generation from the prompt box</td></tr>
      <tr><td><span class="kbd">Esc</span></td><td>Close active modals, dialogs, or the Job Queue</td></tr>
      <tr><td><span class="kbd">Ctrl</span> + <span class="kbd">Z</span> / <span class="kbd">Ctrl</span> + <span class="kbd">Shift</span> + <span class="kbd">Z</span></td><td>Undo / redo brush strokes on the Edit canvas</td></tr>
      <tr><td>Wheel / MMB (or Space + LMB)</td><td>Zoom (100%–500%) and pan the canvas or Before/After view</td></tr>
    </tbody>
  </table>

  <div class="grid-2">
    <div class="card">
      <h4>Saving VRAM</h4>
      <ul>
        <li>Use <strong>Draft</strong> mode while dialing in composition (great for 8–12 GB GPUs).</li>
        <li>Click <span class="btn-ref">Clear VRAM</span> before switching to long video renders.</li>
        <li>The prompt agent unloads automatically before ComfyUI renders.</li>
      </ul>
    </div>
    <div class="card">
      <h4>Troubleshooting</h4>
      <ul>
        <li>Check engine readiness in the top bar and use <span class="btn-ref">Restart ComfyUI</span> if needed.</li>
        <li>Click <span class="btn-ref">AI Report</span> in the Console to export a diagnostic summary.</li>
        <li>Attach the report when opening an issue on GitHub.</li>
      </ul>
    </div>
  </div>

  <div class="card" style="margin-top:8px;">
    <h4>Contacts, Updates &amp; Community</h4>
    <p style="margin:0;font-size:8.6pt;">
      <strong>GitHub:</strong> <a href="https://github.com/mrtek/xaxix-studio" style="color:#c2410c;">github.com/mrtek/xaxix-studio</a> ·
      <strong>Telegram Channel:</strong> <a href="https://t.me/xaxix_studio" style="color:#c2410c;">t.me/xaxix_studio</a> — release announcements, dev updates, and feedback.
    </p>
  </div>

  <p class="privacy-note">
    XAXiX Studio v{version} · User Manual (EN) · {today}
  </p>
</section>

</body>
</html>
"""


def find_browser_exe() -> Path:
    candidates = [
        Path(r"C:\Program Files (x86)\Microsoft\Edge\Application\msedge.exe"),
        Path(r"C:\Program Files\Microsoft\Edge\Application\msedge.exe"),
        Path(r"C:\Program Files\Google\Chrome\Application\chrome.exe"),
        Path(r"C:\Program Files (x86)\Google\Chrome\Application\chrome.exe"),
    ]
    for p in candidates:
        if p.is_file():
            return p
    raise RuntimeError("Neither Microsoft Edge nor Google Chrome was found for PDF rendering.")


def count_pdf_pages(pdf_path: Path) -> int:
    data = pdf_path.read_bytes()
    # Count PDF Page objects (/Type /Page but not /Type /Pages)
    matches = re.findall(rb"/Type\s*/Page(?!s)\b", data)
    return len(matches)


def render_pdf(html_path: Path, pdf_path: Path) -> None:
    browser = find_browser_exe()
    pdf_path.parent.mkdir(parents=True, exist_ok=True)
    if pdf_path.exists():
        pdf_path.unlink()
    url = html_path.resolve().as_uri()
    cmd = [
        str(browser),
        "--headless=new",
        "--disable-gpu",
        "--no-pdf-header-footer",
        "--allow-file-access-from-files",
        "--virtual-time-budget=10000",
        f"--print-to-pdf={pdf_path}",
        url,
    ]
    proc = subprocess.run(cmd, capture_output=True, text=True, timeout=120)
    if proc.returncode != 0 or not pdf_path.is_file() or pdf_path.stat().st_size < 10_000:
        raise RuntimeError(
            f"PDF render failed (rc={proc.returncode}).\nSTDOUT: {proc.stdout}\nSTDERR: {proc.stderr}"
        )


def main() -> None:
    parser = argparse.ArgumentParser(description="Build XAXiX Studio User Manual PDF")
    parser.add_argument("--lang", choices=["ru", "en"], default="ru", help="Manual language")
    parser.add_argument("--skip-capture", action="store_true", help="Reuse existing screenshots in temp dir")
    args = parser.parse_args()

    version = read_app_version()
    shot_dir = TEMP_DIR / f"screenshots_{args.lang}"
    html_path = TEMP_DIR / f"manual_{args.lang}.html"
    pdf_path = REPO_ROOT / "docs" / f"XAXiX_Studio_Manual_{args.lang.upper()}.pdf"

    if not args.skip_capture:
        health = check_qa_health()
        print(f"QA API OK: {health.get('version')} | GPU: {health.get('gpuName')}", file=sys.stderr)
        captured = capture_all_screenshots(shot_dir, args.lang)
    else:
        captured = []
        for name, _label in SCREENS:
            p = resolve_shot_path(shot_dir, name, args.lang)
            if p is not None:
                captured.append({"name": name, "path": str(p), "bytes": p.stat().st_size})

    TEMP_DIR.mkdir(parents=True, exist_ok=True)
    html_text = build_html_ru(version, shot_dir) if args.lang == "ru" else build_html_en(version, shot_dir)
    if 'src=""' in html_text or "src=''" in html_text:
        raise RuntimeError("Found empty image src in generated HTML.")
    html_path.write_text(html_text, encoding="utf-8")

    render_pdf(html_path, pdf_path)
    pages = count_pdf_pages(pdf_path)
    summary = {
        "ok": True,
        "version": version,
        "lang": args.lang,
        "pdf_path": str(pdf_path),
        "pdf_bytes": pdf_path.stat().st_size,
        "pdf_mb": round(pdf_path.stat().st_size / (1024 * 1024), 2),
        "pages": pages,
        "html_path": str(html_path),
        "screenshots_count": len(captured),
        "screenshots": captured,
    }
    print(json.dumps(summary, ensure_ascii=False, indent=2))


if __name__ == "__main__":
    main()
