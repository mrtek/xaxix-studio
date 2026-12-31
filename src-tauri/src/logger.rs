use std::collections::VecDeque;
use std::fs::{self, OpenOptions};
use std::io::Write;
use std::net::{SocketAddr, TcpStream};
use std::path::{Path, PathBuf};
use std::sync::{Mutex, OnceLock};
use std::time::Duration;
use serde::{Deserialize, Serialize};
use sysinfo::Disks;
use tauri::AppHandle;

use crate::downloader::chrono_now_string;

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct DiagnosticLogEntry {
    pub id: String,
    pub timestamp: String,
    pub level: String,
    pub source: String,
    pub message: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct DiagnosticReport {
    pub timestamp: String,
    pub app_version: String,
    pub report_markdown: String,
    pub report_file_path: Option<String>,
    pub logs_folder_path: Option<String>,
}

pub struct AppLogger {
    logs: Mutex<VecDeque<DiagnosticLogEntry>>,
    workspace_dir: Mutex<Option<PathBuf>>,
    max_entries: usize,
}

static LOGGER_INSTANCE: OnceLock<AppLogger> = OnceLock::new();

impl AppLogger {
    pub fn global() -> &'static AppLogger {
        LOGGER_INSTANCE.get_or_init(|| AppLogger {
            logs: Mutex::new(VecDeque::with_capacity(2000)),
            workspace_dir: Mutex::new(None),
            max_entries: 2000,
        })
    }

    pub fn set_workspace_path(path: &str) {
        let p = PathBuf::from(path);
        let logger = Self::global();
        if let Ok(mut lock) = logger.workspace_dir.lock() {
            *lock = Some(p.clone());
        }

        // Гарантируем создание папки logs
        let logs_dir = p.join("logs");
        let _ = fs::create_dir_all(&logs_dir);
    }

    pub fn get_workspace_path() -> Option<PathBuf> {
        let logger = Self::global();
        if let Ok(lock) = logger.workspace_dir.lock() {
            lock.clone()
        } else {
            None
        }
    }

    pub fn log(level: &str, source: &str, message: &str) {
        let logger = Self::global();
        let now = chrono_now_string();
        let entry = DiagnosticLogEntry {
            id: format!("{}_{}", now, fastrand_u32()),
            timestamp: now.clone(),
            level: level.to_uppercase(),
            source: source.to_string(),
            message: message.to_string(),
        };

        // 1. Добавление в кольцевой буфер в памяти
        if let Ok(mut logs) = logger.logs.lock() {
            if logs.len() >= logger.max_entries {
                logs.pop_front();
            }
            logs.push_back(entry.clone());
        }

        // 2. Асинхронная / прямая запись в файл logs/xaxix_studio.log
        Self::append_to_file(&entry);
    }

    pub fn info(source: &str, message: &str) {
        Self::log("INFO", source, message);
    }

    pub fn warn(source: &str, message: &str) {
        Self::log("WARN", source, message);
    }

    pub fn error(source: &str, message: &str) {
        Self::log("ERROR", source, message);
    }

    pub fn download(source: &str, message: &str) {
        Self::log("DOWNLOAD", source, message);
    }

    pub fn sampler(source: &str, message: &str) {
        Self::log("SAMPLER", source, message);
    }

    fn append_to_file(entry: &DiagnosticLogEntry) {
        let logger = Self::global();
        let log_file_path = if let Ok(lock) = logger.workspace_dir.lock() {
            if let Some(ref ws) = *lock {
                let logs_dir = ws.join("logs");
                let _ = fs::create_dir_all(&logs_dir);
                logs_dir.join("xaxix_studio.log")
            } else {
                std::env::temp_dir().join("xaxix_studio.log")
            }
        } else {
            std::env::temp_dir().join("xaxix_studio.log")
        };

        let formatted = format!(
            "[{}] [{:5}] [{:10}] {}\n",
            entry.timestamp, entry.level, entry.source, entry.message
        );

        if let Ok(mut file) = OpenOptions::new().create(true).append(true).open(&log_file_path) {
            let _ = file.write_all(formatted.as_bytes());
        }
    }

    pub fn get_recent_logs(limit: usize) -> Vec<DiagnosticLogEntry> {
        let logger = Self::global();
        if let Ok(logs) = logger.logs.lock() {
            let start = if logs.len() > limit { logs.len() - limit } else { 0 };
            logs.iter().skip(start).cloned().collect()
        } else {
            Vec::new()
        }
    }

    pub fn clear() {
        let logger = Self::global();
        if let Ok(mut logs) = logger.logs.lock() {
            logs.clear();
        }
    }
}

fn fastrand_u32() -> u32 {
    use std::time::SystemTime;
    let nanos = SystemTime::now()
        .duration_since(SystemTime::UNIX_EPOCH)
        .map(|d| d.subsec_nanos())
        .unwrap_or(1234567);
    nanos ^ 0x5bf03635
}

/// Проверяет, слушает ли порт сокет
fn check_port_listening(addr_str: &str, timeout_ms: u64) -> bool {
    if let Ok(addr) = addr_str.parse::<SocketAddr>() {
        TcpStream::connect_timeout(&addr, Duration::from_millis(timeout_ms)).is_ok()
    } else {
        false
    }
}

/// Генерирует исчерпывающий Markdown-отчёт об ошибках и состоянии системы
pub fn generate_diagnostic_report<R: tauri::Runtime>(
    _app: Option<&AppHandle<R>>,
    custom_error: Option<String>,
    workspace_override: Option<String>,
) -> Result<DiagnosticReport, String> {
    let now = chrono_now_string();

    // 1. Определение рабочей папки
    let workspace_path = workspace_override
        .or_else(|| AppLogger::get_workspace_path().map(|p| p.to_string_lossy().to_string()))
        .unwrap_or_else(|| crate::hardware::detect_hardware().recommended_path);

    // Устанавливаем воркспейс в логгер
    AppLogger::set_workspace_path(&workspace_path);

    // 2. Сбор сведений об аппаратном обеспечении
    let specs = crate::hardware::detect_hardware();
    let ui_lang = crate::i18n::resolve_ui_language(None, Some(&workspace_path));
    let is_en = crate::i18n::is_en(ui_lang);

    // 3. Версия приложения
    let app_version = _app
        .map(|a| a.package_info().version.to_string())
        .unwrap_or_else(|| env!("CARGO_PKG_VERSION").to_string());

    // 4. Проверка портов и демонов
    let comfy_port_active = check_port_listening("127.0.0.1:8188", 300);
    let llama_port_active = check_port_listening("127.0.0.1:8189", 300);

    // 5. Проверка FFmpeg
    let ws_path_obj = Path::new(&workspace_path);
    let ffmpeg_path = crate::downloader::resolve_ffmpeg_path(ws_path_obj);
    let ffprobe_path = crate::downloader::resolve_ffprobe_path(ws_path_obj);

    let ffmpeg_status_str = if ffmpeg_path.exists() {
        if is_en {
            format!("Detected (`{}`)", ffmpeg_path.display())
        } else {
            format!("Обнаружен (`{}`)", ffmpeg_path.display())
        }
    } else {
        crate::i18n::tr(
            ui_lang,
            "Не найден (требуется установка)",
            "Not found (installation required)",
        )
        .to_string()
    };
    let ffprobe_status_str = if ffprobe_path.exists() {
        if is_en {
            format!("Detected (`{}`)", ffprobe_path.display())
        } else {
            format!("Обнаружен (`{}`)", ffprobe_path.display())
        }
    } else {
        crate::i18n::tr(ui_lang, "Не найден", "Not found").to_string()
    };

    // 6. Проверка конфигурации воркспейса
    let config_res = crate::downloader::load_workspace_config(&workspace_path);
    let (civitai_status, config_preset_id) = match config_res {
        Ok(cfg) => {
            let key_info = match cfg.civitai_api_key {
                Some(k) if !k.trim().is_empty() => {
                    let len = k.len();
                    let prefix = if len >= 4 { &k[..4] } else { "****" };
                    format!("Указан (длина {}, начинается на `{}...`)", len, prefix)
                }
                _ => "Не указан".to_string(),
            };
            (key_info, cfg.hardware_preset_id)
        }
        Err(_) => ("Файл конфигурации settings.json ещё не создан".to_string(), "не определён".to_string()),
    };

    // 7. Проверка компонентов
    let components = crate::downloader::check_components_status(&workspace_path, &specs.preset);
    let installed_count = components.iter().filter(|c| c.installed).count();
    let total_components = components.len();

    // 8. Диски
    let disks = Disks::new_with_refreshed_list();
    let mut disks_table = String::new();
    for d in disks.list() {
        let mount = d.mount_point().to_string_lossy();
        let total_gb = d.total_space() as f64 / (1024.0 * 1024.0 * 1024.0);
        let avail_gb = d.available_space() as f64 / (1024.0 * 1024.0 * 1024.0);
        let fs = d.file_system().to_string_lossy();
        disks_table.push_str(&format!(
            "- `{}` — свободно {:.1} GB из {:.1} GB (ФС: {})\n",
            mount, avail_gb, total_gb, fs
        ));
    }

    // 9. Логи (последние 250 записей)
    let recent_logs = AppLogger::get_recent_logs(250);
    let mut logs_formatted = String::new();
    if recent_logs.is_empty() {
        logs_formatted.push_str("(Логи в памяти пока отсутствуют. Все события пишутся в xaxix_studio.log)\n");
    } else {
        for l in recent_logs.iter().rev() {
            logs_formatted.push_str(&format!(
                "[{}] [{:5}] [{:10}] {}\n",
                l.timestamp, l.level, l.source, l.message
            ));
        }
    }

    // 10. Формирование Markdown
    let mut md = String::new();
    md.push_str("# XAXiX Studio — Диагностический отчёт об ошибках и окружении\n\n");
    md.push_str(&format!("- **Дата и время отчёта:** `{}`\n", now));
    md.push_str(&format!("- **Версия студии:** `v{}`\n", app_version));
    md.push_str(&format!("- **Рабочая папка (`XAXiX_Workspace`):** `{}`\n", workspace_path));
    md.push_str(&format!("- **Профиль оборудования:** `{}` (в конфиге: `{}`)\n\n", specs.preset.id, config_preset_id));

    // Блок ошибки
    if let Some(ref err) = custom_error {
        md.push_str("## ⚠️ Зафиксированная ошибка\n");
        md.push_str("```text\n");
        md.push_str(err);
        md.push_str("\n```\n\n");

        if err.contains("401") || err.to_lowercase().contains("civitai") || err.to_lowercase().contains("unauthorized") {
            md.push_str("> [!IMPORTANT]\n");
            md.push_str("> **Причина ошибки 401 Unauthorized:** загрузка моделей и 18+ LoRA с Civitai требует авторизации.\n");
            md.push_str("> Введите ваш Civitai API Key в разделе «Настройки» или продолжите установку студии (базовые компоненты ComfyUI, FLUX.2 klein 9B и MiniMax H3 работают без ключа).\n\n");
        }
    }

    let tdr_delay = crate::commands::read_windows_tdr_delay();
    let tdr_note = if specs.gpu.is_amd && tdr_delay < 60 {
        " ⚠️ (рекомендуется 60 сек для AMD + перезагрузка Windows)"
    } else {
        ""
    };
    md.push_str("## 1. Аппаратное обеспечение (Hardware)\n");
    md.push_str(&format!("- **Видеокарта (GPU):** `{}`\n", specs.gpu.name));
    md.push_str(&format!("- **Объём VRAM:** `{:.2} GB` ({})\n", specs.gpu.vram_gb, if specs.gpu.is_nvidia { "NVIDIA" } else if specs.gpu.is_amd { "AMD" } else { "Generic" }));
    md.push_str(&format!("- **Windows TDR (`TdrDelay`):** `{tdr_delay} сек`{tdr_note}\n"));
    md.push_str(&format!("- **Процессор (CPU):** `{}` ({} потоков)\n", specs.cpu_brand, specs.cpu_cores));
    md.push_str(&format!("- **Оперативная память (RAM):** `{:.1} GB` всего (доступно `{:.1} GB`)\n\n", specs.total_ram_gb, specs.available_ram_gb));

    md.push_str("## 2. Дисковая подсистема\n");
    md.push_str(&disks_table);
    md.push_str("\n");

    md.push_str(if is_en {
        "## 3. Services, Processes & Modules\n"
    } else {
        "## 3. Сервисы, процессы и модули\n"
    });
    if is_en {
        md.push_str(&format!(
            "- **ComfyUI API (port 8188):** {}\n",
            if comfy_port_active { "🟢 Active / listening" } else { "⚪ Stopped / free" }
        ));
        md.push_str(&format!(
            "- **llama.cpp server (port 8189):** {}\n",
            if llama_port_active { "🟢 Active / listening" } else { "⚪ Stopped / free" }
        ));
        md.push_str(&format!("- **FFmpeg (Director module):** {}\n", ffmpeg_status_str));
    } else {
        md.push_str(&format!(
            "- **ComfyUI API (порт 8188):** {}\n",
            if comfy_port_active { "🟢 Активен / слушает сокет" } else { "⚪ Остановлен / свободен" }
        ));
        md.push_str(&format!(
            "- **llama.cpp сервер (порт 8189):** {}\n",
            if llama_port_active { "🟢 Активен / слушает сокет" } else { "⚪ Остановлен / свободен" }
        ));
        md.push_str(&format!("- **FFmpeg (модуль Режиссёра):** {}\n", ffmpeg_status_str));
    }
    md.push_str(&format!("- **FFprobe:** {}\n", ffprobe_status_str));
    md.push_str(&format!("- **Civitai API Key:** {}\n\n", civitai_status));

    md.push_str(&format!("## 4. Состояние компонентов студии ({}/{} установлено)\n", installed_count, total_components));
    md.push_str("| Компонент | Категория | Статус | Путь к файлу |\n");
    md.push_str("| :--- | :--- | :---: | :--- |\n");
    for c in &components {
        let status_emoji = if c.installed { "✅ Установлен" } else { "❌ Отсутствует" };
        md.push_str(&format!("| {} | {} | {} | `{}` |\n", c.name, c.category, status_emoji, c.path));
    }
    md.push_str("\n");

    md.push_str("## 5. Журнал событий (последние 250 записей)\n");
    md.push_str("```log\n");
    md.push_str(&logs_formatted);
    md.push_str("```\n\n");

    md.push_str("---\n*Отчёт сформирован автоматически XAXiX Studio для передачи разработчикам или ИИ-ассистенту.*\n");

    // Сохранение в файл <workspace>/logs/diagnostic_report_<timestamp>.md
    let logs_dir = Path::new(&workspace_path).join("logs");
    let _ = fs::create_dir_all(&logs_dir);
    let safe_timestamp = now.replace(':', "-").replace(' ', "_");
    let report_filename = format!("diagnostic_report_{}.md", safe_timestamp);
    let report_path = logs_dir.join(&report_filename);

    let saved_path_str = match fs::write(&report_path, &md) {
        Ok(_) => {
            AppLogger::info("diagnostic", &format!("Диагностический отчёт сохранён: {}", report_path.display()));
            Some(report_path.to_string_lossy().to_string())
        }
        Err(e) => {
            AppLogger::error("diagnostic", &format!("Не удалось сохранить отчёт на диск: {e}"));
            None
        }
    };

    Ok(DiagnosticReport {
        timestamp: now,
        app_version,
        report_markdown: md,
        report_file_path: saved_path_str,
        logs_folder_path: Some(logs_dir.to_string_lossy().to_string()),
    })
}

/// Открывает папку с логами в проводнике Windows
pub fn open_logs_folder(workspace_override: Option<String>) -> Result<String, String> {
    let ws_path = workspace_override
        .or_else(|| AppLogger::get_workspace_path().map(|p| p.to_string_lossy().to_string()))
        .unwrap_or_else(|| crate::hardware::detect_hardware().recommended_path);
    let logs_dir = Path::new(&ws_path).join("logs");
    let _ = fs::create_dir_all(&logs_dir);
    crate::gallery::open_in_explorer(&logs_dir.to_string_lossy())?;
    Ok(logs_dir.to_string_lossy().to_string())
}

/// Сохраняет произвольный текст отчёта в Markdown-файл
pub fn save_diagnostic_report_file(content: &str, target_path: Option<String>) -> Result<String, String> {
    let path = if let Some(p) = target_path {
        PathBuf::from(p)
    } else {
        let ws_path = AppLogger::get_workspace_path()
            .map(|p| p.to_string_lossy().to_string())
            .unwrap_or_else(|| crate::hardware::detect_hardware().recommended_path);
        let logs_dir = Path::new(&ws_path).join("logs");
        let _ = fs::create_dir_all(&logs_dir);
        let now = chrono_now_string().replace(':', "-").replace(' ', "_");
        logs_dir.join(format!("diagnostic_report_{}.md", now))
    };

    fs::write(&path, content).map_err(|e| format!("Не удалось сохранить диагностический отчёт: {e}"))?;
    AppLogger::info("diagnostic", &format!("Диагностический отчёт сохранён вручную: {}", path.display()));
    Ok(path.to_string_lossy().to_string())
}

#[cfg(test)]
mod tests {
    use super::*;

    static LOGGER_TEST_LOCK: Mutex<()> = Mutex::new(());

    #[test]
    fn test_logger_ring_buffer_and_clear() {
        let _guard = LOGGER_TEST_LOCK.lock().unwrap_or_else(|e| e.into_inner());
        AppLogger::clear();
        AppLogger::info("test_src", "Information message 1");
        AppLogger::warn("test_src", "Warning message 2");
        AppLogger::error("test_src", "Error message 3");
        AppLogger::download("test_src", "Download progress 4");
        AppLogger::sampler("test_src", "Sampler step 5");

        let recent = AppLogger::get_recent_logs(10);
        assert!(recent.len() >= 5);
        assert!(
            recent
                .iter()
                .any(|e| e.source == "test_src" && e.message == "Sampler step 5" && e.level == "SAMPLER"),
            "Expected Sampler step 5 from test_src in recent logs: {recent:?}"
        );

        AppLogger::clear();
        let cleared = AppLogger::get_recent_logs(10);
        assert!(
            !cleared.iter().any(|e| e.source == "test_src"),
            "Expected test_src entries cleared: {cleared:?}"
        );
    }

    #[test]
    fn test_diagnostic_report_generation() {
        let _guard = LOGGER_TEST_LOCK.lock().unwrap_or_else(|e| e.into_inner());
        let temp_dir = std::env::temp_dir().join(format!("xaxix_diag_test_{}", fastrand_u32()));
        let _ = fs::create_dir_all(&temp_dir);

        let report_res = generate_diagnostic_report::<tauri::Wry>(
            None,
            Some("Download failed for FLUX.2 klein 9B SNOFS LoRA: HTTP error 401 Unauthorized".to_string()),
            Some(temp_dir.to_string_lossy().to_string()),
        );

        assert!(report_res.is_ok());
        let rep = report_res.unwrap();
        assert!(rep.report_markdown.contains("401 Unauthorized"));
        assert!(rep.report_markdown.contains("Civitai"));
        assert!(rep.report_markdown.contains("Аппаратное обеспечение"));
        assert!(rep.report_markdown.contains("TdrDelay"));
        assert!(rep.report_markdown.contains("последние 250 записей"));
        assert!(rep.report_markdown.contains("ComfyUI API"));
        assert!(rep.report_file_path.is_some());

        let _ = fs::remove_dir_all(&temp_dir);
    }

    #[test]
    fn test_save_diagnostic_report_custom_path() {
        let _guard = LOGGER_TEST_LOCK.lock().unwrap_or_else(|e| e.into_inner());
        let temp_file = std::env::temp_dir().join(format!("test_rep_{}.md", fastrand_u32()));
        let content = "# Test Diagnostic Report\nAll systems operational.";

        let res = save_diagnostic_report_file(content, Some(temp_file.to_string_lossy().to_string()));
        assert!(res.is_ok());

        let read_back = fs::read_to_string(&temp_file).unwrap();
        assert_eq!(read_back, content);

        let _ = fs::remove_file(&temp_file);
    }
}
