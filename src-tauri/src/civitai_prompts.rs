use serde::{Deserialize, Serialize};
use serde_json::Value;
use std::collections::{HashMap, HashSet, VecDeque};
use std::time::{Duration, Instant};
use tokio::sync::RwLock;

use crate::downloader::load_workspace_config;
use crate::loras::{get_loras_registry_with_status, LoraRegistryItem};

const ENUMS_CACHE_TTL: Duration = Duration::from_secs(6 * 60 * 60);
const SEARCH_CACHE_TTL: Duration = Duration::from_secs(5 * 60);
const SEARCH_CACHE_MAX_ENTRIES: usize = 64;
const VERSION_CACHE_TTL: Duration = Duration::from_secs(30 * 60);
const VERSION_CACHE_MAX_ENTRIES: usize = 512;

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct CivitaiFamilyMapping {
    pub family_id: String,
    pub label_ru: String,
    pub media_type: String, // "image" | "video"
    pub local_base_model: String,
    pub civitai_base_models: Vec<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct CivitaiPromptSearchRequest {
    pub workspace_path: String,
    #[serde(default = "default_family")]
    pub model_family: String, // "qwen_21" | "flux2_klein9b" | "moss_mix" | "minimax_h3" | "all"
    #[serde(default)]
    pub media_type: Option<String>, // "image" | "video"
    #[serde(default)]
    pub host: Option<String>, // "civitai.com" | "civitai.red"
    #[serde(default = "default_browsing_level")]
    pub browsing_level: u32,
    #[serde(default = "default_sort")]
    pub sort: String, // "Most Reactions" | "Most Comments" | "Newest"
    #[serde(default = "default_period")]
    pub period: String, // "AllTime" | "Year" | "Month" | "Week" | "Day"
    #[serde(default)]
    pub query: Option<String>,
    #[serde(default = "default_true")]
    pub only_with_prompt: bool,
    #[serde(default)]
    pub only_comfyui: bool,
    #[serde(default)]
    pub cursor: Option<String>,
    #[serde(default)]
    pub limit: Option<u32>,
}

fn default_family() -> String {
    "qwen_21".to_string()
}
fn default_browsing_level() -> u32 {
    3
}
fn default_sort() -> String {
    "Most Reactions".to_string()
}
fn default_period() -> String {
    "AllTime".to_string()
}
fn default_true() -> bool {
    true
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum CivitaiLoraStatus {
    Installed,
    Downloadable,
    IncompatibleOrUnknown,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct CivitaiLoraMatch {
    pub status: CivitaiLoraStatus,
    pub display_name: String,
    #[serde(default)]
    pub weight: Option<f32>,
    #[serde(default)]
    pub civitai_model_id: Option<u64>,
    #[serde(default)]
    pub civitai_version_id: Option<u64>,
    #[serde(default)]
    pub hash: Option<String>,
    #[serde(default)]
    pub civitai_base_model: Option<String>,
    #[serde(default)]
    pub download_url: Option<String>,
    #[serde(default)]
    pub model_url: Option<String>,
    #[serde(default)]
    pub filename: Option<String>,
    #[serde(default)]
    pub size_mb: Option<f64>,
    #[serde(default)]
    pub trigger_words: Vec<String>,
    #[serde(default)]
    pub preview_url: Option<String>,
    #[serde(default)]
    pub local_lora_id: Option<String>,
    #[serde(default)]
    pub local_filename: Option<String>,
    #[serde(default)]
    pub incompatibility_reason: Option<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct CivitaiPromptCard {
    pub id: u64,
    pub media_type: String, // "image" | "video"
    pub url: String,
    pub thumbnail_url: String,
    pub width: u32,
    pub height: u32,
    pub browsing_level: u32,
    pub nsfw_level: String,
    pub base_model: String,
    #[serde(default)]
    pub xaxix_family: Option<String>,
    #[serde(default)]
    pub username: Option<String>,
    #[serde(default)]
    pub created_at: Option<String>,
    pub post_url: String,
    #[serde(default)]
    pub reactions_count: u64,
    #[serde(default)]
    pub comment_count: u64,
    #[serde(default)]
    pub prompt: String,
    #[serde(default)]
    pub negative_prompt: Option<String>,
    #[serde(default)]
    pub steps: Option<u32>,
    #[serde(default)]
    pub cfg_scale: Option<f64>,
    #[serde(default)]
    pub sampler: Option<String>,
    #[serde(default)]
    pub scheduler: Option<String>,
    #[serde(default)]
    pub seed: Option<i64>,
    #[serde(default)]
    pub is_comfyui: bool,
    #[serde(default)]
    pub model_version_ids: Vec<u64>,
    #[serde(default)]
    pub raw_meta: Option<Value>,
    #[serde(default)]
    pub lora_matches: Vec<CivitaiLoraMatch>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct CivitaiPromptSearchResponse {
    pub items: Vec<CivitaiPromptCard>,
    #[serde(default)]
    pub next_cursor: Option<String>,
    pub host_used: String,
    pub from_cache: bool,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct CivitaiGenerationDetails {
    pub card: CivitaiPromptCard,
    pub resolved_loras: Vec<CivitaiLoraMatch>,
    #[serde(default)]
    pub workflow_kind: Option<String>,
}

#[derive(Debug, Clone)]
struct TimedEntry<T> {
    value: T,
    inserted_at: Instant,
}

struct BoundedCache<K, V> {
    map: HashMap<K, TimedEntry<V>>,
    order: VecDeque<K>,
    ttl: Duration,
    max_entries: usize,
}

impl<K: Eq + std::hash::Hash + Clone, V: Clone> BoundedCache<K, V> {
    fn new(ttl: Duration, max_entries: usize) -> Self {
        Self {
            map: HashMap::new(),
            order: VecDeque::new(),
            ttl,
            max_entries: max_entries.max(1),
        }
    }

    fn get(&mut self, key: &K) -> Option<V> {
        let expired = self
            .map
            .get(key)
            .map(|e| e.inserted_at.elapsed() >= self.ttl)
            .unwrap_or(false);
        if expired {
            self.map.remove(key);
            self.order.retain(|k| k != key);
            return None;
        }
        self.map.get(key).map(|e| e.value.clone())
    }

    fn insert(&mut self, key: K, value: V) {
        if self.map.contains_key(&key) {
            self.order.retain(|k| k != &key);
        }
        while self.map.len() >= self.max_entries {
            if let Some(oldest) = self.order.pop_front() {
                self.map.remove(&oldest);
            } else {
                break;
            }
        }
        self.order.push_back(key.clone());
        self.map.insert(
            key,
            TimedEntry {
                value,
                inserted_at: Instant::now(),
            },
        );
    }

    #[cfg(test)]
    fn len(&self) -> usize {
        self.map.len()
    }
}

pub struct CivitaiPromptsCache {
    enums_cache: RwLock<Option<TimedEntry<Vec<String>>>>,
    search_cache: RwLock<BoundedCache<String, CivitaiPromptSearchResponse>>,
    version_cache: RwLock<BoundedCache<String, Option<ResolvedVersionInfo>>>,
}

impl CivitaiPromptsCache {
    pub fn new() -> Self {
        Self {
            enums_cache: RwLock::new(None),
            search_cache: RwLock::new(BoundedCache::new(
                SEARCH_CACHE_TTL,
                SEARCH_CACHE_MAX_ENTRIES,
            )),
            version_cache: RwLock::new(BoundedCache::new(
                VERSION_CACHE_TTL,
                VERSION_CACHE_MAX_ENTRIES,
            )),
        }
    }
}

impl Default for CivitaiPromptsCache {
    fn default() -> Self {
        Self::new()
    }
}

#[derive(Debug, Clone)]
struct ResolvedVersionInfo {
    model_id: Option<u64>,
    version_id: Option<u64>,
    model_name: String,
    model_type: String,
    base_model: String,
    filename: Option<String>,
    download_url: Option<String>,
    size_mb: Option<f64>,
    trigger_words: Vec<String>,
    preview_url: Option<String>,
}

#[derive(Debug, Clone, Default)]
struct RawLoraRef {
    name: Option<String>,
    hash: Option<String>,
    version_id: Option<u64>,
    weight: Option<f32>,
}

pub fn supported_families() -> Vec<CivitaiFamilyMapping> {
    vec![
        CivitaiFamilyMapping {
            family_id: "qwen_21".to_string(),
            label_ru: "Qwen Image 2.1".to_string(),
            media_type: "image".to_string(),
            local_base_model: "Qwen Image 2.1".to_string(),
            civitai_base_models: vec!["Qwen 2.1".to_string()],
        },
        CivitaiFamilyMapping {
            family_id: "flux2_klein9b".to_string(),
            label_ru: "FLUX.2 Klein 9B".to_string(),
            media_type: "image".to_string(),
            local_base_model: "FLUX.2 klein 9B".to_string(),
            civitai_base_models: vec![
                "Flux.2 Klein 9B".to_string(),
                "Flux.2 Klein 9B-base".to_string(),
            ],
        },
        CivitaiFamilyMapping {
            family_id: "moss_mix".to_string(),
            label_ru: "MOSS Image".to_string(),
            media_type: "image".to_string(),
            local_base_model: "MOSS Image".to_string(),
            civitai_base_models: vec!["MOSS Image".to_string()],
        },
        CivitaiFamilyMapping {
            family_id: "ideogram46".to_string(),
            label_ru: "Ideogram 4.6".to_string(),
            media_type: "image".to_string(),
            local_base_model: "Ideogram 4.6".to_string(),
            civitai_base_models: vec![
                "Ideogram 4.6".to_string(),
                "Ideogram 4.5".to_string(),
                "Ideogram 4.0".to_string(),
            ],
        },
        CivitaiFamilyMapping {
            family_id: "minimax_h3".to_string(),
            label_ru: "MiniMax H3".to_string(),
            media_type: "video".to_string(),
            local_base_model: "MiniMax H3".to_string(),
            civitai_base_models: vec!["MiniMax H3".to_string()],
        },
    ]
}

pub fn family_to_civitai_base_models(family: &str, media_type: Option<&str>) -> Vec<String> {
    let f = family.trim().to_ascii_lowercase();
    match f.as_str() {
        "qwen_21" | "qwen21" | "qwen 2.1" => vec!["Qwen 2.1".to_string()],
        "flux2_klein9b" | "flux2_klein_9b" | "base" | "pornmaster" | "flux.2 klein 9b" => { // legacy fallback for "pornmaster"
            vec![
                "Flux.2 Klein 9B".to_string(),
                "Flux.2 Klein 9B-base".to_string(),
            ]
        }
        "moss_mix" | "moss" | "moss image" => vec!["MOSS Image".to_string()],
        "ideogram46" | "ideogram_46" | "ideogram" | "ideogram 4.6" | "ideogram 4.5" | "ideogram 4.0" => vec![
            "Ideogram 4.6".to_string(),
            "Ideogram 4.5".to_string(),
            "Ideogram 4.0".to_string(),
        ],
        "minimax_h3" | "singularity_v2" | "10eros_turbo" | "minimax h3" => {
            vec!["MiniMax H3".to_string()]
        }
        _ => {
            if media_type == Some("video") {
                vec!["MiniMax H3".to_string()]
            } else {
                vec![
                    "Qwen 2.1".to_string(),
                    "Flux.2 Klein 9B".to_string(),
                    "Flux.2 Klein 9B-base".to_string(),
                    "MOSS Image".to_string(),
                    "Ideogram 4.6".to_string(),
                    "Ideogram 4.5".to_string(),
                    "Ideogram 4.0".to_string(),
                ]
            }
        }
    }
}

pub fn civitai_base_model_to_family(base_model: &str) -> Option<&'static str> {
    let bm = base_model.trim().to_ascii_lowercase();
    if bm.contains("qwen 2.1") || bm.contains("qwen image 2.1") || bm.contains("qwen2.1") {
        Some("qwen_21")
    } else if bm.contains("flux.2 klein 9b") || bm.contains("flux2 klein 9b") {
        Some("flux2_klein9b")
    } else if bm.contains("moss image") || bm == "moss" {
        Some("moss_mix")
    } else if bm.contains("ideogram") {
        Some("ideogram46")
    } else if bm.contains("minimax h3") || bm.contains("minimax-h3") {
        Some("minimax_h3")
    } else {
        None
    }
}

pub fn family_to_local_category_and_base(family: &str) -> (&'static str, &'static str) {
    match family.trim().to_ascii_lowercase().as_str() {
        "qwen_21" => ("image", "Qwen Image 2.1"),
        "moss_mix" => ("image", "MOSS Image"),
        "ideogram46" | "ideogram" => ("image", "Ideogram 4.6"),
        "minimax_h3" => ("video", "MiniMax H3"),
        _ => ("image", "FLUX.2 klein 9B"),
    }
}

pub fn normalize_host(host: Option<&str>, browsing_level: u32, family: &str) -> &'static str {
    if let Some(h) = host {
        let low = h.trim().to_ascii_lowercase();
        if low.contains("civitai.red") {
            return "civitai.red";
        }
        if low.contains("civitai.com") {
            return "civitai.com";
        }
    }
    if browsing_level > 3 || family.eq_ignore_ascii_case("minimax_h3") {
        "civitai.red"
    } else {
        "civitai.com"
    }
}

fn build_http_client() -> Result<reqwest::Client, String> {
    reqwest::Client::builder()
        .connect_timeout(Duration::from_secs(10))
        .timeout(Duration::from_secs(35))
        .user_agent("XAXiX-Studio/1.0")
        .build()
        .map_err(|e| format!("Не удалось инициализировать HTTP-клиент: {e}"))
}

pub fn parse_civitai_json_body(body: &str, content_type: Option<&str>) -> Result<Value, String> {
    let trimmed = body.trim();
    if trimmed.is_empty() {
        return Err(
            "Civitai вернул пустой ответ. Попробуйте повторить запрос или сменить хост (.com / .red)."
                .to_string(),
        );
    }
    let ct_low = content_type.unwrap_or("").to_ascii_lowercase();
    let head_low: String = trimmed.chars().take(64).collect::<String>().to_ascii_lowercase();
    if ct_low.contains("text/html")
        || head_low.starts_with("<!doctype")
        || head_low.starts_with("<html")
        || head_low.starts_with("<head")
    {
        return Err(
            "Civitai / Cloudflare вернул HTML-страницу вместо JSON. Проверьте VPN или переключите хост (.com / .red)."
                .to_string(),
        );
    }
    serde_json::from_str::<Value>(trimmed)
        .map_err(|e| format!("Не удалось разобрать JSON ответа Civitai: {e}"))
}

fn load_civitai_api_key(workspace_path: &str) -> Option<String> {
    load_workspace_config(workspace_path)
        .ok()
        .and_then(|c| c.civitai_api_key)
        .map(|k| k.trim().to_string())
        .filter(|k| !k.is_empty())
}

pub fn classify_http_error(status: Option<u16>, is_timeout_or_connect: bool, detail: &str) -> String {
    if is_timeout_or_connect {
        return "Не удалось подключиться к Civitai (таймаут или блокировка сети). Проверьте интернет или включите VPN.".to_string();
    }
    match status {
        Some(401) | Some(403) => {
            "Доступ к Civitai отклонён (401/403). Проверьте Civitai API Key в Настройках.".to_string()
        }
        Some(429) => {
            "Civitai временно ограничил частоту запросов (429). Подождите 10–30 секунд.".to_string()
        }
        Some(s) if s >= 500 => {
            format!("Сервер Civitai временно недоступен ({s}). Попробуйте позже или смените хост.")
        }
        Some(s) => format!("Ошибка ответа Civitai (HTTP {s}): {detail}"),
        None => format!("Ошибка запроса к Civitai: {detail}"),
    }
}

fn url_encode_component(s: &str) -> String {
    let mut out = String::with_capacity(s.len());
    for b in s.bytes() {
        match b {
            b'A'..=b'Z' | b'a'..=b'z' | b'0'..=b'9' | b'-' | b'_' | b'.' | b'~' => {
                out.push(b as char);
            }
            b' ' => out.push_str("%20"),
            _ => out.push_str(&format!("%{b:02X}")),
        }
    }
    out
}

pub fn build_images_query_url(
    host: &str,
    base_models: &[String],
    media_type: Option<&str>,
    browsing_level: u32,
    sort: &str,
    period: &str,
    cursor: Option<&str>,
    limit: u32,
) -> String {
    let clamped_limit = limit.clamp(1, 100);
    let clamped_level = browsing_level.clamp(1, 31);
    let nsfw_param = if clamped_level <= 1 {
        "false"
    } else if clamped_level <= 3 {
        "Soft"
    } else if clamped_level <= 7 {
        "Mature"
    } else {
        "true"
    };
    let mut params: Vec<String> = vec![
        "withMeta=true".to_string(),
        format!("limit={clamped_limit}"),
        format!("browsingLevel={clamped_level}"),
        format!("nsfw={nsfw_param}"),
        format!("sort={}", url_encode_component(sort)),
        format!("period={}", url_encode_component(period)),
    ];
    if let Some(mt) = media_type {
        let m = mt.trim().to_ascii_lowercase();
        if m == "image" || m == "video" {
            params.push(format!("type={m}"));
        }
    }
    for bm in base_models {
        if !bm.trim().is_empty() {
            params.push(format!("baseModels={}", url_encode_component(bm.trim())));
        }
    }
    if let Some(cur) = cursor {
        let trimmed = cur.trim();
        if !trimmed.is_empty() {
            params.push(format!("cursor={}", url_encode_component(trimmed)));
        }
    }
    format!("https://{host}/api/v1/images?{}", params.join("&"))
}

pub fn optimize_cdn_url(url: &str, width: u32, anim_false: bool) -> String {
    let trimmed = url.trim();
    if trimmed.is_empty() || !trimmed.contains("civitai") {
        return trimmed.to_string();
    }
    if !trimmed.contains("image.civitai.com/") && !trimmed.contains("image.civitai.red/") {
        return trimmed.to_string();
    }
    let flags = if anim_false {
        format!("anim=false,transcode=true,width={width},optimized=true")
    } else {
        format!("width={width},optimized=true")
    };
    // Civitai CDN format: https://image.civitai.com/<bucket>/<uuid>/<existing-flags-or-width>/<file>
    let parts: Vec<&str> = trimmed.split('/').collect();
    if parts.len() >= 6 {
        let mut rebuilt = parts[..5].to_vec();
        let seg5 = parts[5];
        if seg5.contains("width=")
            || seg5.contains("anim=")
            || seg5.contains("transcode=")
            || seg5.contains("optimized=")
            || seg5.starts_with("original=")
        {
            rebuilt.push(&flags);
            rebuilt.extend_from_slice(&parts[6..]);
        } else {
            rebuilt.push(&flags);
            rebuilt.extend_from_slice(&parts[5..]);
        }
        return rebuilt.join("/");
    }
    trimmed.to_string()
}

pub fn extract_version_id_from_url(url: &str) -> Option<u64> {
    let low = url.to_ascii_lowercase();
    let marker = "/api/download/models/";
    let idx = low.find(marker)?;
    let rest = &low[idx + marker.len()..];
    let digits: String = rest.chars().take_while(|c| c.is_ascii_digit()).collect();
    digits.parse::<u64>().ok()
}

pub fn extract_model_id_from_url(url: &str) -> Option<u64> {
    let low = url.to_ascii_lowercase();
    if low.contains("/api/download/models/") {
        return None;
    }
    let marker = "/models/";
    let idx = low.find(marker)?;
    let rest = &low[idx + marker.len()..];
    let digits: String = rest.chars().take_while(|c| c.is_ascii_digit()).collect();
    digits.parse::<u64>().ok()
}

fn value_as_u64(v: &Value) -> Option<u64> {
    v.as_u64()
        .or_else(|| v.as_i64().filter(|&x| x >= 0).map(|x| x as u64))
        .or_else(|| v.as_str().and_then(|s| s.trim().parse::<u64>().ok()))
}

fn value_as_i64(v: &Value) -> Option<i64> {
    v.as_i64()
        .or_else(|| v.as_u64().and_then(|x| i64::try_from(x).ok()))
        .or_else(|| v.as_str().and_then(|s| s.trim().parse::<i64>().ok()))
}

fn value_as_f64(v: &Value) -> Option<f64> {
    v.as_f64()
        .or_else(|| v.as_i64().map(|x| x as f64))
        .or_else(|| v.as_u64().map(|x| x as f64))
        .or_else(|| v.as_str().and_then(|s| s.trim().parse::<f64>().ok()))
}

fn normalize_name_key(name: &str) -> String {
    let base = name
        .replace('\\', "/")
        .rsplit('/')
        .next()
        .unwrap_or(name)
        .trim()
        .to_ascii_lowercase();
    base.strip_suffix(".safetensors")
        .or_else(|| base.strip_suffix(".pt"))
        .or_else(|| base.strip_suffix(".ckpt"))
        .unwrap_or(&base)
        .to_string()
}

fn extract_prompt_and_params_from_comfy_graph(comfy: &Value) -> (Option<String>, Option<String>, Option<u32>, Option<f64>, Option<String>, Option<String>, Option<i64>) {
    let mut prompt = None;
    let mut neg = None;
    let mut steps = None;
    let mut cfg = None;
    let mut sampler = None;
    let mut scheduler = None;
    let mut seed = None;

    let Some(obj) = comfy.as_object() else {
        return (prompt, neg, steps, cfg, sampler, scheduler, seed);
    };

    for (_id, node) in obj {
        let ct = node
            .get("class_type")
            .and_then(|v| v.as_str())
            .unwrap_or("");
        let Some(inputs) = node.get("inputs").and_then(|v| v.as_object()) else {
            continue;
        };
        if ct.contains("KSampler") && steps.is_none() {
            steps = inputs.get("steps").and_then(value_as_u64).map(|x| x as u32);
            cfg = inputs.get("cfg").and_then(value_as_f64);
            sampler = inputs
                .get("sampler_name")
                .and_then(|v| v.as_str())
                .map(str::to_string);
            scheduler = inputs
                .get("scheduler")
                .and_then(|v| v.as_str())
                .map(str::to_string);
            seed = inputs.get("seed").and_then(value_as_i64);
        }
        if (ct == "CLIPTextEncode" || ct.contains("TextEncodeQwenImage")) && (prompt.is_none() || neg.is_none()) {
            let text_val = inputs
                .get("text")
                .or_else(|| inputs.get("prompt"))
                .and_then(|v| v.as_str())
                .map(str::trim)
                .filter(|s| !s.is_empty());
            let title_low = node
                .get("_meta")
                .and_then(|m| m.get("title"))
                .and_then(|t| t.as_str())
                .unwrap_or("")
                .to_ascii_lowercase();
            if let Some(txt) = text_val {
                if title_low.contains("neg") {
                    if neg.is_none() {
                        neg = Some(txt.to_string());
                    }
                } else if prompt.is_none() {
                    prompt = Some(txt.to_string());
                }
            }
        }
    }

    (prompt, neg, steps, cfg, sampler, scheduler, seed)
}

fn parse_meta_fields(meta: &Value) -> (String, Option<String>, Option<u32>, Option<f64>, Option<String>, Option<String>, Option<i64>, bool) {
    let mut prompt = meta
        .get("prompt")
        .and_then(|v| v.as_str())
        .map(str::trim)
        .unwrap_or("")
        .to_string();
    let mut negative = meta
        .get("negativePrompt")
        .and_then(|v| v.as_str())
        .map(str::trim)
        .filter(|s| !s.is_empty())
        .map(str::to_string);
    let mut steps = meta.get("steps").and_then(value_as_u64).map(|x| x as u32);
    let mut cfg = meta.get("cfgScale").or_else(|| meta.get("cfg")).and_then(value_as_f64);
    let mut sampler = meta
        .get("sampler")
        .and_then(|v| v.as_str())
        .map(str::trim)
        .filter(|s| !s.is_empty())
        .map(str::to_string);
    let mut scheduler = meta
        .get("scheduler")
        .and_then(|v| v.as_str())
        .map(str::trim)
        .filter(|s| !s.is_empty())
        .map(str::to_string);
    let mut seed = meta.get("seed").and_then(value_as_i64);

    if let Some(extra_str) = meta.get("extraMetadata").and_then(|v| v.as_str()) {
        if let Ok(extra) = serde_json::from_str::<Value>(extra_str) {
            if prompt.is_empty() {
                if let Some(p) = extra.get("prompt").and_then(|v| v.as_str()) {
                    prompt = p.trim().to_string();
                }
            }
            if negative.is_none() {
                negative = extra
                    .get("negativePrompt")
                    .and_then(|v| v.as_str())
                    .map(str::trim)
                    .filter(|s| !s.is_empty())
                    .map(str::to_string);
            }
            if steps.is_none() {
                steps = extra.get("steps").and_then(value_as_u64).map(|x| x as u32);
            }
            if cfg.is_none() {
                cfg = extra.get("cfgScale").and_then(value_as_f64);
            }
            if sampler.is_none() {
                sampler = extra
                    .get("sampler")
                    .and_then(|v| v.as_str())
                    .map(str::to_string);
            }
            if seed.is_none() {
                seed = extra.get("seed").and_then(value_as_i64);
            }
        }
    }

    let mut is_comfy = meta.get("comfy").is_some()
        || meta.get("Lora_0 Model name").is_some()
        || meta.get("workflow").is_some();

    if let Some(engine_str) = meta.get("engine").and_then(|v| v.as_str()) {
        if engine_str.to_ascii_lowercase().contains("comfy") {
            is_comfy = true;
        }
    }
    if let Some(comfy_raw) = meta.get("comfy") {
        let comfy_val = if let Some(s) = comfy_raw.as_str() {
            serde_json::from_str::<Value>(s).ok()
        } else {
            Some(comfy_raw.clone())
        };
        if let Some(cv) = comfy_val {
            let graph = cv.get("prompt").unwrap_or(&cv);
            let (cp, cn, cs, ccfg, csmp, csch, csd) = extract_prompt_and_params_from_comfy_graph(graph);
            if prompt.is_empty() {
                if let Some(p) = cp {
                    prompt = p;
                }
            }
            if negative.is_none() {
                negative = cn;
            }
            if steps.is_none() {
                steps = cs;
            }
            if cfg.is_none() {
                cfg = ccfg;
            }
            if sampler.is_none() {
                sampler = csmp;
            }
            if scheduler.is_none() {
                scheduler = csch;
            }
            if seed.is_none() {
                seed = csd;
            }
        }
    }

    if let Some(stripped) = prompt.strip_prefix("rewritten_prompt\": \"") {
        prompt = stripped.trim().trim_end_matches('"').trim().to_string();
    } else if let Some(stripped) = prompt.strip_prefix("\"rewritten_prompt\": \"") {
        prompt = stripped.trim().trim_end_matches('"').trim().to_string();
    }
    if let Some(ref neg) = negative {
        if neg.trim() == prompt.trim() || neg.trim().starts_with("rewritten_prompt\": \"") {
            negative = None;
        }
    }

    (prompt, negative, steps, cfg, sampler, scheduler, seed, is_comfy)
}

fn extract_raw_lora_refs(meta: &Value, model_version_ids: &[u64]) -> Vec<RawLoraRef> {
    let mut refs: Vec<RawLoraRef> = Vec::new();
    let mut seen_versions: HashSet<u64> = HashSet::new();
    let mut seen_hashes: HashSet<String> = HashSet::new();
    let mut seen_names: HashSet<String> = HashSet::new();

    let push_ref = |r: RawLoraRef,
                    refs: &mut Vec<RawLoraRef>,
                    sv: &mut HashSet<u64>,
                    sh: &mut HashSet<String>,
                    sn: &mut HashSet<String>| {
        if let Some(vid) = r.version_id {
            if !sv.insert(vid) {
                return;
            }
        }
        if let Some(ref h) = r.hash {
            let hl = h.trim().to_ascii_lowercase();
            if !hl.is_empty() {
                if !sh.insert(hl) {
                    return;
                }
            }
        }
        if r.version_id.is_none() && r.hash.is_none() {
            if let Some(ref n) = r.name {
                let nk = normalize_name_key(n);
                if !nk.is_empty() && !sn.insert(nk) {
                    return;
                }
            }
        }
        refs.push(r);
    };

    // 1. meta.civitaiResources[]
    if let Some(arr) = meta.get("civitaiResources").and_then(|v| v.as_array()) {
        for item in arr {
            let t = item
                .get("type")
                .and_then(|v| v.as_str())
                .unwrap_or("")
                .to_ascii_lowercase();
            if t == "lora" || t == "locon" || t == "dora" {
                let vid = item.get("modelVersionId").and_then(value_as_u64);
                let name = item
                    .get("modelName")
                    .or_else(|| item.get("versionName"))
                    .and_then(|v| v.as_str())
                    .map(str::to_string);
                let weight = item.get("weight").and_then(value_as_f64).map(|x| x as f32);
                push_ref(
                    RawLoraRef {
                        name,
                        hash: None,
                        version_id: vid,
                        weight,
                    },
                    &mut refs,
                    &mut seen_versions,
                    &mut seen_hashes,
                    &mut seen_names,
                );
            }
        }
    }

    // 2. meta.resources[]
    if let Some(arr) = meta.get("resources").and_then(|v| v.as_array()) {
        for item in arr {
            let t = item
                .get("type")
                .and_then(|v| v.as_str())
                .unwrap_or("")
                .to_ascii_lowercase();
            if t == "lora" || t == "locon" || t == "dora" {
                let name = item.get("name").and_then(|v| v.as_str()).map(str::to_string);
                let hash = item.get("hash").and_then(|v| v.as_str()).map(str::to_string);
                let weight = item.get("weight").and_then(value_as_f64).map(|x| x as f32);
                push_ref(
                    RawLoraRef {
                        name,
                        hash,
                        version_id: None,
                        weight,
                    },
                    &mut refs,
                    &mut seen_versions,
                    &mut seen_hashes,
                    &mut seen_names,
                );
            }
        }
    }

    // 3. Flat ComfyUI SaveImageWithMetadata keys: Lora_N Model name / hash / Strength model
    for idx in 0..16 {
        let name_key = format!("Lora_{idx} Model name");
        let hash_key = format!("Lora_{idx} Model hash");
        let weight_key = format!("Lora_{idx} Strength model");
        let name = meta
            .get(&name_key)
            .and_then(|v| v.as_str())
            .map(str::trim)
            .filter(|s| !s.is_empty())
            .map(str::to_string);
        let hash = meta
            .get(&hash_key)
            .and_then(|v| v.as_str())
            .map(str::trim)
            .filter(|s| !s.is_empty())
            .map(str::to_string);
        let weight = meta
            .get(&weight_key)
            .and_then(value_as_f64)
            .map(|x| x as f32);
        if name.is_some() || hash.is_some() {
            push_ref(
                RawLoraRef {
                    name,
                    hash,
                    version_id: None,
                    weight,
                },
                &mut refs,
                &mut seen_versions,
                &mut seen_hashes,
                &mut seen_names,
            );
        }
    }

    // 4. meta.hashes["lora:<name>"] = "<hash>"
    if let Some(hashes) = meta.get("hashes").and_then(|v| v.as_object()) {
        for (k, v) in hashes {
            let kl = k.to_ascii_lowercase();
            if kl.starts_with("lora:") {
                let raw_name = k[5..].trim();
                let hash = v.as_str().map(str::trim).filter(|s| !s.is_empty()).map(str::to_string);
                push_ref(
                    RawLoraRef {
                        name: if raw_name.is_empty() {
                            None
                        } else {
                            Some(raw_name.to_string())
                        },
                        hash,
                        version_id: None,
                        weight: None,
                    },
                    &mut refs,
                    &mut seen_versions,
                    &mut seen_hashes,
                    &mut seen_names,
                );
            }
        }
    }

    // 5. Fallback: item.modelVersionIds[] (will be type-checked during lazy detail resolution)
    for &vid in model_version_ids {
        if !seen_versions.contains(&vid) {
            push_ref(
                RawLoraRef {
                    name: None,
                    hash: None,
                    version_id: Some(vid),
                    weight: None,
                },
                &mut refs,
                &mut seen_versions,
                &mut seen_hashes,
                &mut seen_names,
            );
        }
    }

    refs
}

struct RegistryIndex<'a> {
    by_version_id: HashMap<u64, &'a LoraRegistryItem>,
    by_model_id: HashMap<u64, &'a LoraRegistryItem>,
    by_filename: HashMap<String, &'a LoraRegistryItem>,
    by_stem: HashMap<String, &'a LoraRegistryItem>,
}

impl<'a> RegistryIndex<'a> {
    fn build(items: &'a [LoraRegistryItem]) -> Self {
        let mut by_version_id = HashMap::new();
        let mut by_model_id = HashMap::new();
        let mut by_filename = HashMap::new();
        let mut by_stem = HashMap::new();

        for item in items {
            if let Some(vid) = extract_version_id_from_url(&item.download_url) {
                by_version_id.insert(vid, item);
            }
            if let Some(mid) = extract_model_id_from_url(&item.model_url) {
                by_model_id.insert(mid, item);
            }
            let fn_low = item.filename.trim().to_ascii_lowercase();
            if !fn_low.is_empty() {
                by_filename.insert(fn_low, item);
            }
            let stem = normalize_name_key(&item.filename);
            if !stem.is_empty() {
                by_stem.insert(stem, item);
            }
        }

        Self {
            by_version_id,
            by_model_id,
            by_filename,
            by_stem,
        }
    }

    fn find_match(&self, version_id: Option<u64>, model_id: Option<u64>, name: Option<&str>) -> Option<&'a LoraRegistryItem> {
        if let Some(vid) = version_id {
            if let Some(hit) = self.by_version_id.get(&vid) {
                return Some(hit);
            }
        }
        if let Some(mid) = model_id {
            if let Some(hit) = self.by_model_id.get(&mid) {
                return Some(hit);
            }
        }
        if let Some(n) = name {
            let nl = n
                .replace('\\', "/")
                .rsplit('/')
                .next()
                .unwrap_or(n)
                .trim()
                .to_ascii_lowercase();
            if let Some(hit) = self.by_filename.get(&nl) {
                return Some(hit);
            }
            let stem = normalize_name_key(n);
            if let Some(hit) = self.by_stem.get(&stem) {
                return Some(hit);
            }
        }
        None
    }
}

fn is_base_model_compatible(lora_base_model: &str, target_family: Option<&str>) -> bool {
    let Some(tf) = target_family else {
        return true;
    };
    if tf == "all" || tf.trim().is_empty() {
        return true;
    }
    match civitai_base_model_to_family(lora_base_model) {
        Some(lf) => lf == tf,
        None => false,
    }
}

fn match_raw_lora_to_registry(
    raw: &RawLoraRef,
    resolved: Option<&ResolvedVersionInfo>,
    index: &RegistryIndex<'_>,
    target_family: Option<&str>,
) -> CivitaiLoraMatch {
    let eff_vid = raw.version_id.or_else(|| resolved.and_then(|r| r.version_id));
    let eff_mid = resolved.and_then(|r| r.model_id);
    let eff_name = resolved
        .map(|r| r.filename.as_deref().unwrap_or(r.model_name.as_str()))
        .or(raw.name.as_deref());
    let display_name = resolved
        .map(|r| r.model_name.clone())
        .or_else(|| raw.name.clone())
        .unwrap_or_else(|| {
            eff_vid
                .map(|v| format!("LoRA #{v}"))
                .unwrap_or_else(|| "Неизвестная LoRA".to_string())
        });

    let base_match = index.find_match(eff_vid, eff_mid, eff_name);
    let civitai_base_model = resolved
        .map(|r| r.base_model.clone())
        .filter(|s| !s.trim().is_empty());

    if let Some(local) = base_match {
        let local_compat = civitai_base_model_to_family(&local.base_model)
            .map(|lf| target_family.map(|tf| tf == "all" || tf == lf).unwrap_or(true))
            .unwrap_or(true);
        let status = if local.is_installed && local_compat {
            CivitaiLoraStatus::Installed
        } else if !local.download_url.trim().is_empty() && local_compat {
            CivitaiLoraStatus::Downloadable
        } else {
            CivitaiLoraStatus::IncompatibleOrUnknown
        };
        let incomp = if !local_compat {
            Some(format!("Другая база: {}", local.base_model))
        } else {
            None
        };
        return CivitaiLoraMatch {
            status,
            display_name: local.name.clone(),
            weight: raw.weight.or(Some(local.default_weight)),
            civitai_model_id: eff_mid.or_else(|| extract_model_id_from_url(&local.model_url)),
            civitai_version_id: eff_vid.or_else(|| extract_version_id_from_url(&local.download_url)),
            hash: raw.hash.clone(),
            civitai_base_model: civitai_base_model.or_else(|| Some(local.base_model.clone())),
            download_url: if !local.download_url.trim().is_empty() {
                Some(local.download_url.clone())
            } else {
                resolved.and_then(|r| r.download_url.clone())
            },
            model_url: if !local.model_url.trim().is_empty() {
                Some(local.model_url.clone())
            } else {
                None
            },
            filename: Some(local.filename.clone()),
            size_mb: Some(local.size_mb),
            trigger_words: if !local.trigger_words.is_empty() {
                local.trigger_words.clone()
            } else {
                resolved.map(|r| r.trigger_words.clone()).unwrap_or_default()
            },
            preview_url: local
                .preview_url
                .clone()
                .or_else(|| resolved.and_then(|r| r.preview_url.clone())),
            local_lora_id: Some(local.id.clone()),
            local_filename: Some(local.filename.clone()),
            incompatibility_reason: incomp,
        };
    }

    if let Some(res) = resolved {
        let compat = is_base_model_compatible(&res.base_model, target_family);
        let has_dl = res
            .download_url
            .as_deref()
            .map(|u| !u.trim().is_empty())
            .unwrap_or(false);
        let (status, reason) = if !compat {
            (
                CivitaiLoraStatus::IncompatibleOrUnknown,
                Some(format!("Другая база: {}", res.base_model)),
            )
        } else if has_dl {
            (CivitaiLoraStatus::Downloadable, None)
        } else {
            (
                CivitaiLoraStatus::IncompatibleOrUnknown,
                Some("Нет прямой ссылки на скачивание".to_string()),
            )
        };
        let model_url = res
            .model_id
            .map(|mid| format!("https://civitai.red/models/{mid}"));
        return CivitaiLoraMatch {
            status,
            display_name,
            weight: raw.weight,
            civitai_model_id: res.model_id,
            civitai_version_id: res.version_id,
            hash: raw.hash.clone(),
            civitai_base_model: Some(res.base_model.clone()),
            download_url: res.download_url.clone(),
            model_url,
            filename: res.filename.clone(),
            size_mb: res.size_mb,
            trigger_words: res.trigger_words.clone(),
            preview_url: res.preview_url.clone(),
            local_lora_id: None,
            local_filename: None,
            incompatibility_reason: reason,
        };
    }

    CivitaiLoraMatch {
        status: CivitaiLoraStatus::IncompatibleOrUnknown,
        display_name,
        weight: raw.weight,
        civitai_model_id: None,
        civitai_version_id: eff_vid,
        hash: raw.hash.clone(),
        civitai_base_model: None,
        download_url: None,
        model_url: None,
        filename: raw.name.clone(),
        size_mb: None,
        trigger_words: Vec::new(),
        preview_url: None,
        local_lora_id: None,
        local_filename: None,
        incompatibility_reason: Some("Нажмите на карточку, чтобы проверить на Civitai".to_string()),
    }
}

/// Infers `ideogram46` family from metadata/resources when Civitai omits or uses a generic `baseModel`.
fn infer_ideogram_family_from_meta(raw_meta: Option<&Value>, raw_loras: &[RawLoraRef]) -> bool {
    if raw_loras.iter().any(|r| {
        r.name
            .as_deref()
            .map(|n| {
                let low = n.to_ascii_lowercase();
                low.contains("ideogram")
                    || low.contains("id4.6")
                    || low.contains("id46dev")
            })
            .unwrap_or(false)
    }) {
        return true;
    }
    if let Some(m) = raw_meta {
        if let Some(model) = m.get("Model").and_then(|v| v.as_str()) {
            let low = model.to_ascii_lowercase();
            if low.contains("ideogram") || low.contains("id4.6") {
                return true;
            }
        }
        if let Some(arr) = m.get("civitaiResources").and_then(|v| v.as_array()) {
            for res in arr {
                let name = res
                    .get("modelVersionName")
                    .or_else(|| res.get("modelName"))
                    .and_then(|v| v.as_str())
                    .unwrap_or("");
                let low = name.to_ascii_lowercase();
                if low.contains("ideogram") || low.contains("id4.6") {
                    return true;
                }
            }
        }
    }
    false
}

fn parse_image_item(
    item: &Value,
    host: &str,
    registry_index: &RegistryIndex<'_>,
    target_family: Option<&str>,
) -> Option<CivitaiPromptCard> {
    let id = item.get("id").and_then(value_as_u64)?;
    let url = item
        .get("url")
        .and_then(|v| v.as_str())
        .map(str::trim)
        .filter(|s| !s.is_empty())?
        .to_string();
    let media_type = item
        .get("type")
        .and_then(|v| v.as_str())
        .map(|s| s.trim().to_ascii_lowercase())
        .unwrap_or_else(|| {
            if url.to_ascii_lowercase().ends_with(".mp4")
                || url.to_ascii_lowercase().ends_with(".webm")
            {
                "video".to_string()
            } else {
                "image".to_string()
            }
        });

    let thumbnail_url = if let Some(thumb_obj) = item.get("thumbnail") {
        if let Some(u) = thumb_obj.get("url").and_then(|v| v.as_str()) {
            optimize_cdn_url(u, 450, true)
        } else if let Some(u) = thumb_obj.as_str() {
            optimize_cdn_url(u, 450, true)
        } else {
            optimize_cdn_url(&url, 450, media_type == "video")
        }
    } else {
        optimize_cdn_url(&url, 450, media_type == "video")
    };

    let width = item.get("width").and_then(value_as_u64).unwrap_or(0) as u32;
    let height = item.get("height").and_then(value_as_u64).unwrap_or(0) as u32;
    let browsing_level = item
        .get("browsingLevel")
        .and_then(value_as_u64)
        .unwrap_or(1) as u32;
    let nsfw_level = item
        .get("nsfwLevel")
        .and_then(|v| v.as_str())
        .unwrap_or("PG")
        .to_string();
    let base_model = item
        .get("baseModel")
        .and_then(|v| v.as_str())
        .unwrap_or("")
        .to_string();
    let xaxix_family = civitai_base_model_to_family(&base_model).map(str::to_string);
    let username = item
        .get("username")
        .and_then(|v| v.as_str())
        .map(str::to_string);
    let created_at = item
        .get("createdAt")
        .and_then(|v| v.as_str())
        .map(str::to_string);
    let post_id = item.get("postId").and_then(value_as_u64);
    let post_url = if let Some(pid) = post_id {
        format!("https://{host}/posts/{pid}")
    } else {
        format!("https://{host}/images/{id}")
    };

    let stats = item.get("stats");
    let reactions_count = stats
        .map(|s| {
            s.get("heartCount").and_then(value_as_u64).unwrap_or(0)
                + s.get("likeCount").and_then(value_as_u64).unwrap_or(0)
                + s.get("laughCount").and_then(value_as_u64).unwrap_or(0)
                + s.get("cryCount").and_then(value_as_u64).unwrap_or(0)
        })
        .unwrap_or(0);
    let comment_count = stats
        .and_then(|s| s.get("commentCount"))
        .and_then(value_as_u64)
        .unwrap_or(0);

    let model_version_ids: Vec<u64> = item
        .get("modelVersionIds")
        .and_then(|v| v.as_array())
        .map(|arr| arr.iter().filter_map(value_as_u64).collect())
        .unwrap_or_default();

    let raw_meta = item.get("meta").filter(|m| !m.is_null()).cloned();
    let (prompt, negative_prompt, steps, cfg_scale, sampler, scheduler, seed, is_comfyui) =
        if let Some(ref m) = raw_meta {
            parse_meta_fields(m)
        } else {
            (String::new(), None, None, None, None, None, None, false)
        };

    let raw_lora_refs: Vec<RawLoraRef> = if let Some(ref m) = raw_meta {
        extract_raw_lora_refs(m, &model_version_ids)
    } else {
        Vec::new()
    };
    let mut xaxix_family = xaxix_family;
    if xaxix_family.is_none() && infer_ideogram_family_from_meta(raw_meta.as_ref(), &raw_lora_refs) {
        xaxix_family = Some("ideogram46".to_string());
    }
    let eff_family = xaxix_family.as_deref().or(target_family);
    let lora_matches: Vec<CivitaiLoraMatch> = raw_lora_refs
        .into_iter()
        .filter(|r| r.name.is_some() || r.hash.is_some() || r.version_id.is_some())
        .map(|r| match_raw_lora_to_registry(&r, None, registry_index, eff_family))
        .collect();

    Some(CivitaiPromptCard {
        id,
        media_type,
        url,
        thumbnail_url,
        width,
        height,
        browsing_level,
        nsfw_level,
        base_model,
        xaxix_family,
        username,
        created_at,
        post_url,
        reactions_count,
        comment_count,
        prompt,
        negative_prompt,
        steps,
        cfg_scale,
        sampler,
        scheduler,
        seed,
        is_comfyui,
        model_version_ids,
        raw_meta,
        lora_matches,
    })
}

pub fn matches_client_query(card: &CivitaiPromptCard, query: &str) -> bool {
    let q = query.trim().to_ascii_lowercase();
    if q.is_empty() {
        return true;
    }
    let terms: Vec<&str> = q.split_whitespace().collect();
    let haystack_prompt = card.prompt.to_ascii_lowercase();
    let haystack_user = card
        .username
        .as_deref()
        .unwrap_or("")
        .to_ascii_lowercase();
    let haystack_base = card.base_model.to_ascii_lowercase();
    let haystack_loras: Vec<String> = card
        .lora_matches
        .iter()
        .map(|l| l.display_name.to_ascii_lowercase())
        .collect();

    terms.iter().all(|term| {
        haystack_prompt.contains(term)
            || haystack_user.contains(term)
            || haystack_base.contains(term)
            || haystack_loras.iter().any(|ln| ln.contains(term))
    })
}

pub async fn search_prompts(
    req: &CivitaiPromptSearchRequest,
    cache: &CivitaiPromptsCache,
) -> Result<CivitaiPromptSearchResponse, String> {
    let host = normalize_host(req.host.as_deref(), req.browsing_level, &req.model_family);
    let media_type = req.media_type.as_deref().or_else(|| {
        if req.model_family.eq_ignore_ascii_case("minimax_h3") {
            Some("video")
        } else if req.model_family.eq_ignore_ascii_case("all") {
            None
        } else {
            Some("image")
        }
    });
    let base_models = family_to_civitai_base_models(&req.model_family, media_type);
    let limit = req.limit.unwrap_or(24).clamp(1, 100);
    let query_str = req.query.as_deref().unwrap_or("").trim();
    let target_family_opt = if req.model_family.eq_ignore_ascii_case("all") {
        None
    } else {
        Some(req.model_family.as_str())
    };

    let cache_key = format!(
        "{host}|{:?}|{:?}|{}|{}|{}|{}|{}|{}|{:?}|{}",
        base_models,
        media_type,
        req.browsing_level,
        req.sort,
        req.period,
        query_str.to_ascii_lowercase(),
        req.only_with_prompt,
        req.only_comfyui,
        req.cursor,
        limit
    );
    if let Some(mut hit) = cache.search_cache.write().await.get(&cache_key) {
        hit.from_cache = true;
        return Ok(hit);
    }

    let client = build_http_client()?;
    let api_key = load_civitai_api_key(&req.workspace_path);
    let registry_items = get_loras_registry_with_status(&req.workspace_path)
        .map(|r| r.loras)
        .unwrap_or_default();
    let registry_index = RegistryIndex::build(&registry_items);

    let max_pages = if !query_str.is_empty() || req.only_comfyui {
        3
    } else {
        1
    };
    let mut collected: Vec<CivitaiPromptCard> = Vec::new();
    let mut current_cursor = req.cursor.clone();
    let mut next_cursor_out: Option<String> = None;

    for _page in 0..max_pages {
        let fetch_limit = if max_pages > 1 { 60 } else { limit };
        let url = build_images_query_url(
            host,
            &base_models,
            media_type,
            req.browsing_level,
            &req.sort,
            &req.period,
            current_cursor.as_deref(),
            fetch_limit,
        );
        let mut last_err: Option<String> = None;
        let mut parsed_json: Option<Value> = None;
        for attempt in 0..2 {
            let mut request_builder = client.get(&url);
            if let Some(ref key) = api_key {
                request_builder = request_builder.bearer_auth(key);
            }
            let resp = match request_builder.send().await {
                Ok(r) => r,
                Err(e) => {
                    let msg = classify_http_error(None, e.is_timeout() || e.is_connect(), &e.to_string());
                    crate::logger::AppLogger::warn(
                        "civitai",
                        &format!(
                            "Сбой запроса к {host} (попытка {}/2): {e}",
                            attempt + 1
                        ),
                    );
                    last_err = Some(msg);
                    if attempt == 0 {
                        tokio::time::sleep(Duration::from_millis(400)).await;
                        continue;
                    }
                    break;
                }
            };
            let status = resp.status();
            let content_type = resp
                .headers()
                .get(reqwest::header::CONTENT_TYPE)
                .and_then(|v| v.to_str().ok())
                .map(|s| s.to_string());
            let content_encoding = resp
                .headers()
                .get(reqwest::header::CONTENT_ENCODING)
                .and_then(|v| v.to_str().ok())
                .unwrap_or("none")
                .to_string();
            if !status.is_success() {
                let body = resp.text().await.unwrap_or_default();
                let short = body.chars().take(180).collect::<String>();
                return Err(classify_http_error(Some(status.as_u16()), false, &short));
            }
            let body = match resp.text().await {
                Ok(t) => t,
                Err(e) => {
                    crate::logger::AppLogger::warn(
                        "civitai",
                        &format!(
                            "Обрыв чтения ответа {host} (HTTP {}, ct={:?}, enc={}, попытка {}/2): {e}",
                            status.as_u16(),
                            content_type,
                            content_encoding,
                            attempt + 1
                        ),
                    );
                    last_err = Some(format!("Ошибка чтения ответа Civitai (возможен обрыв сети/VPN): {e}"));
                    if attempt == 0 {
                        tokio::time::sleep(Duration::from_millis(400)).await;
                        continue;
                    }
                    break;
                }
            };
            match parse_civitai_json_body(&body, content_type.as_deref()) {
                Ok(j) => {
                    parsed_json = Some(j);
                    break;
                }
                Err(err_msg) => {
                    let preview: String = body.chars().take(180).collect();
                    crate::logger::AppLogger::warn(
                        "civitai",
                        &format!(
                            "Ошибка разбора JSON от {host} (HTTP {}, ct={:?}, enc={}): {err_msg}; head={:?}",
                            status.as_u16(),
                            content_type,
                            content_encoding,
                            preview
                        ),
                    );
                    return Err(err_msg);
                }
            }
        }
        let json = match parsed_json {
            Some(j) => j,
            None => return Err(last_err.unwrap_or_else(|| "Не удалось загрузить ответ Civitai.".to_string())),
        };

        let items = json
            .get("items")
            .and_then(|v| v.as_array())
            .cloned()
            .unwrap_or_default();
        for item in &items {
            if let Some(card) = parse_image_item(item, host, &registry_index, target_family_opt) {
                if req.only_with_prompt && card.prompt.trim().is_empty() {
                    continue;
                }
                if req.only_comfyui && !card.is_comfyui {
                    continue;
                }
                if !matches_client_query(&card, query_str) {
                    continue;
                }
                collected.push(card);
            }
        }

        next_cursor_out = json
            .get("metadata")
            .and_then(|m| m.get("nextCursor"))
            .and_then(|c| c.as_str().map(str::to_string).or_else(|| c.as_u64().map(|n| n.to_string())));

        if collected.len() >= limit as usize || next_cursor_out.is_none() || items.is_empty() {
            break;
        }
        current_cursor = next_cursor_out.clone();
    }

    let response = CivitaiPromptSearchResponse {
        items: collected,
        next_cursor: next_cursor_out,
        host_used: host.to_string(),
        from_cache: false,
    };
    cache
        .search_cache
        .write()
        .await
        .insert(cache_key, response.clone());
    Ok(response)
}

fn parse_model_version_response(json: &Value) -> Option<ResolvedVersionInfo> {
    let model = json.get("model");
    let model_type = model
        .and_then(|m| m.get("type"))
        .and_then(|v| v.as_str())
        .unwrap_or("")
        .to_string();
    let model_name = model
        .and_then(|m| m.get("name"))
        .and_then(|v| v.as_str())
        .or_else(|| json.get("name").and_then(|v| v.as_str()))
        .unwrap_or("LoRA")
        .to_string();
    let version_id = json.get("id").and_then(value_as_u64);
    let model_id = json
        .get("modelId")
        .and_then(value_as_u64)
        .or_else(|| model.and_then(|m| m.get("id")).and_then(value_as_u64));
    let base_model = json
        .get("baseModel")
        .and_then(|v| v.as_str())
        .unwrap_or("")
        .to_string();
    let trigger_words: Vec<String> = json
        .get("trainedWords")
        .and_then(|v| v.as_array())
        .map(|arr| {
            arr.iter()
                .filter_map(|w| w.as_str().map(str::trim).filter(|s| !s.is_empty()).map(str::to_string))
                .collect()
        })
        .unwrap_or_default();
    let preview_url = json
        .get("images")
        .and_then(|v| v.as_array())
        .and_then(|arr| arr.first())
        .and_then(|im| im.get("url"))
        .and_then(|v| v.as_str())
        .map(|u| optimize_cdn_url(u, 450, true));

    let primary_file = json
        .get("files")
        .and_then(|v| v.as_array())
        .and_then(|arr| {
            arr.iter()
                .find(|f| f.get("primary").and_then(|p| p.as_bool()).unwrap_or(false))
                .or_else(|| arr.first())
        });
    let filename = primary_file
        .and_then(|f| f.get("name"))
        .and_then(|v| v.as_str())
        .map(str::to_string);
    let size_mb = primary_file
        .and_then(|f| f.get("sizeKB"))
        .and_then(value_as_f64)
        .map(|kb| ((kb / 1024.0) * 10.0).round() / 10.0);
    let download_url = primary_file
        .and_then(|f| f.get("downloadUrl"))
        .and_then(|v| v.as_str())
        .map(str::to_string)
        .or_else(|| json.get("downloadUrl").and_then(|v| v.as_str()).map(str::to_string));

    Some(ResolvedVersionInfo {
        model_id,
        version_id,
        model_name,
        model_type,
        base_model,
        filename,
        download_url,
        size_mb,
        trigger_words,
        preview_url,
    })
}

async fn fetch_version_cached(
    client: &reqwest::Client,
    host: &str,
    api_key: Option<&str>,
    cache: &CivitaiPromptsCache,
    cache_key: String,
    url: String,
) -> Option<ResolvedVersionInfo> {
    if let Some(hit) = cache.version_cache.write().await.get(&cache_key) {
        return hit;
    }
    let mut rb = client.get(&url);
    if let Some(key) = api_key {
        rb = rb.bearer_auth(key);
    }
    let info = match rb.send().await {
        Ok(resp) if resp.status().is_success() => {
            resp.json::<Value>().await.ok().and_then(|j| parse_model_version_response(&j))
        }
        _ => None,
    };
    let _ = host;
    cache.version_cache.write().await.insert(cache_key, info.clone());
    info
}

pub async fn get_prompt_details(
    workspace_path: &str,
    card: CivitaiPromptCard,
    host_opt: Option<&str>,
    cache: &CivitaiPromptsCache,
) -> Result<CivitaiGenerationDetails, String> {
    let host = normalize_host(
        host_opt,
        card.browsing_level,
        card.xaxix_family.as_deref().unwrap_or(""),
    );
    let client = build_http_client()?;
    let api_key = load_civitai_api_key(workspace_path);
    let registry_items = get_loras_registry_with_status(workspace_path)
        .map(|r| r.loras)
        .unwrap_or_default();
    let registry_index = RegistryIndex::build(&registry_items);

    let raw_refs = if let Some(ref m) = card.raw_meta {
        extract_raw_lora_refs(m, &card.model_version_ids)
    } else {
        card.model_version_ids
            .iter()
            .map(|&vid| RawLoraRef {
                name: None,
                hash: None,
                version_id: Some(vid),
                weight: None,
            })
            .collect()
    };

    let target_family = card.xaxix_family.as_deref();
    let mut resolved_loras: Vec<CivitaiLoraMatch> = Vec::new();
    let mut seen_keys: HashSet<String> = HashSet::new();

    for r in raw_refs.into_iter().take(12) {
        let resolved = if let Some(vid) = r.version_id {
            let ck = format!("vid:{vid}");
            let url = format!("https://{host}/api/v1/model-versions/{vid}");
            fetch_version_cached(&client, host, api_key.as_deref(), cache, ck, url).await
        } else if let Some(ref h) = r.hash {
            let hl = h.trim().to_ascii_lowercase();
            if hl.len() >= 8 {
                let ck = format!("hash:{hl}");
                let url = format!(
                    "https://{host}/api/v1/model-versions/by-hash/{}",
                    url_encode_component(&hl)
                );
                fetch_version_cached(&client, host, api_key.as_deref(), cache, ck, url).await
            } else {
                None
            }
        } else {
            None
        };

        // Filter out non-LoRA resources (Checkpoints, VAE, UNet) when resolved
        if let Some(ref info) = resolved {
            let mt = info.model_type.to_ascii_lowercase();
            if !mt.is_empty() && mt != "lora" && mt != "locon" && mt != "dora" {
                continue;
            }
        }

        let m = match_raw_lora_to_registry(&r, resolved.as_ref(), &registry_index, target_family);
        let dedup_key = if let Some(vid) = m.civitai_version_id {
            format!("v:{vid}")
        } else if let Some(ref f) = m.filename {
            format!("f:{}", normalize_name_key(f))
        } else {
            format!("n:{}", normalize_name_key(&m.display_name))
        };
        if seen_keys.insert(dedup_key) {
            resolved_loras.push(m);
        }
    }

    let workflow_kind = Some(if card.media_type == "video" {
        "txt2vid".to_string()
    } else if card.is_comfyui {
        "ComfyUI txt2img".to_string()
    } else {
        "txt2img".to_string()
    });

    Ok(CivitaiGenerationDetails {
        card: CivitaiPromptCard {
            lora_matches: resolved_loras.clone(),
            ..card
        },
        resolved_loras,
        workflow_kind,
    })
}

pub async fn fetch_supported_families_with_enums(
    cache: &CivitaiPromptsCache,
) -> Vec<CivitaiFamilyMapping> {
    let base = supported_families();
    let cached_enums = {
        let guard = cache.enums_cache.read().await;
        guard
            .as_ref()
            .filter(|e| e.inserted_at.elapsed() < ENUMS_CACHE_TTL)
            .map(|e| e.value.clone())
    };
    if cached_enums.is_none() {
        if let Ok(client) = build_http_client() {
            if let Ok(resp) = client.get("https://civitai.com/api/v1/enums").send().await {
                if resp.status().is_success() {
                    if let Ok(json) = resp.json::<Value>().await {
                        let active: Vec<String> = json
                            .get("ActiveBaseModel")
                            .and_then(|v| v.as_array())
                            .map(|arr| {
                                arr.iter()
                                    .filter_map(|s| s.as_str().map(str::to_string))
                                    .collect()
                            })
                            .unwrap_or_default();
                        if !active.is_empty() {
                            *cache.enums_cache.write().await = Some(TimedEntry {
                                value: active,
                                inserted_at: Instant::now(),
                            });
                        }
                    }
                }
            }
        }
    }
    base
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    #[test]
    fn test_family_to_civitai_base_models_mapping() {
        assert_eq!(family_to_civitai_base_models("qwen_21", None), vec!["Qwen 2.1"]);
        assert_eq!(
            family_to_civitai_base_models("flux2_klein9b", None),
            vec!["Flux.2 Klein 9B", "Flux.2 Klein 9B-base"]
        );
        assert_eq!(
            family_to_civitai_base_models("moss_mix", None),
            vec!["MOSS Image"]
        );
        assert_eq!(
            family_to_civitai_base_models("minimax_h3", Some("video")),
            vec!["MiniMax H3"]
        );
        assert_eq!(
            civitai_base_model_to_family("Flux.2 Klein 9B-base"),
            Some("flux2_klein9b")
        );
        assert_eq!(civitai_base_model_to_family("SDXL 1.0"), None);
    }

    #[test]
    fn test_build_images_query_url_includes_with_meta_and_browsing_level() {
        let url = build_images_query_url(
            "civitai.red",
            &["Flux.2 Klein 9B".to_string(), "Flux.2 Klein 9B-base".to_string()],
            Some("image"),
            31,
            "Most Reactions",
            "Month",
            Some("abc|123"),
            24,
        );
        assert!(url.starts_with("https://civitai.red/api/v1/images?"));
        assert!(url.contains("withMeta=true"));
        assert!(url.contains("browsingLevel=31"));
        assert!(url.contains("nsfw=true"));
        assert!(url.contains("type=image"));
        let sfw_url = build_images_query_url(
            "civitai.com",
            &["Qwen 2.1".to_string()],
            Some("image"),
            1,
            "Most Reactions",
            "AllTime",
            None,
            40,
        );
        assert!(sfw_url.contains("nsfw=false"));
        assert!(url.contains("baseModels=Flux.2%20Klein%209B"));
        assert!(url.contains("baseModels=Flux.2%20Klein%209B-base"));
        assert!(url.contains("cursor=abc%7C123"));
    }

    #[test]
    fn test_parse_comfyui_flat_lora_metadata() {
        let meta = json!({
            "prompt": "editorial portrait in neon rain",
            "Lora_0 Model name": "klein_neon_v2.safetensors",
            "Lora_0 Model hash": "ABCDEF1234",
            "Lora_0 Strength model": 0.75,
            "hashes": {
                "lora:klein_neon_v2": "ABCDEF1234"
            }
        });
        let (_, _, _, _, _, _, _, is_comfy) = parse_meta_fields(&meta);
        assert!(is_comfy);
        let refs = extract_raw_lora_refs(&meta, &[]);
        assert_eq!(refs.len(), 1);
        assert_eq!(refs[0].name.as_deref(), Some("klein_neon_v2.safetensors"));
        assert_eq!(refs[0].hash.as_deref(), Some("ABCDEF1234"));
        assert!((refs[0].weight.unwrap() - 0.75).abs() < 1e-4);
    }

    #[test]
    fn test_parse_civitai_generator_resources_metadata() {
        let meta = json!({
            "prompt": "a quiet forest cabin at dusk",
            "negativePrompt": "blurry, watermark",
            "steps": 8,
            "cfgScale": 1.5,
            "sampler": "Euler",
            "scheduler": "Simple",
            "seed": 424242,
            "civitaiResources": [
                { "type": "lora", "modelVersionId": 2623944, "modelName": "Analog Film", "weight": 0.65 },
                { "type": "checkpoint", "modelVersionId": 111111, "modelName": "Base Model" }
            ]
        });
        let (p, neg, steps, cfg, sampler, sched, seed, _) = parse_meta_fields(&meta);
        assert_eq!(p, "a quiet forest cabin at dusk");
        assert_eq!(neg.as_deref(), Some("blurry, watermark"));
        assert_eq!(steps, Some(8));
        assert_eq!(cfg, Some(1.5));
        assert_eq!(sampler.as_deref(), Some("Euler"));
        assert_eq!(sched.as_deref(), Some("Simple"));
        assert_eq!(seed, Some(424242));
        let refs = extract_raw_lora_refs(&meta, &[]);
        assert_eq!(refs.len(), 1);
        assert_eq!(refs[0].version_id, Some(2623944));
    }

    #[test]
    fn test_parse_video_card_thumbnail_extraction() {
        let item = json!({
            "id": 999001,
            "type": "video",
            "url": "https://image.civitai.red/xG1nkqKTMzGDvpLrqFT7WA/abc-123/transcode=true/clip.mp4",
            "thumbnail": {
                "url": "https://image.civitai.red/xG1nkqKTMzGDvpLrqFT7WA/abc-123/original=true/frame.jpeg"
            },
            "width": 832,
            "height": 480,
            "baseModel": "MiniMax H3",
            "browsingLevel": 1,
            "nsfwLevel": "PG",
            "username": "creator1",
            "stats": { "heartCount": 12, "likeCount": 5, "commentCount": 3 },
            "meta": { "prompt": "smooth camera push-in through mist" }
        });
        let empty_reg: Vec<LoraRegistryItem> = Vec::new();
        let idx = RegistryIndex::build(&empty_reg);
        let card = parse_image_item(&item, "civitai.red", &idx, Some("minimax_h3")).unwrap();
        assert_eq!(card.media_type, "video");
        assert_eq!(card.xaxix_family.as_deref(), Some("minimax_h3"));
        assert_eq!(card.reactions_count, 17);
        assert!(card.thumbnail_url.contains("anim=false,transcode=true,width=450,optimized=true"));
    }

    #[test]
    fn test_extract_version_and_model_ids_from_registry_urls() {
        assert_eq!(
            extract_version_id_from_url("https://civitai.com/api/download/models/2623944?fileId=99"),
            Some(2623944)
        );
        assert_eq!(
            extract_version_id_from_url("https://civitai.red/api/download/models/3497519"),
            Some(3497519)
        );
        assert_eq!(
            extract_model_id_from_url("https://civitai.red/models/2925727/my-lora"),
            Some(2925727)
        );
        assert_eq!(
            extract_model_id_from_url("https://civitai.red/api/download/models/3497519"),
            None
        );
    }

    #[test]
    fn test_match_loras_statuses_installed_downloadable_incompatible() {
        let reg = vec![
            LoraRegistryItem {
                id: "local_inst".to_string(),
                name: "Installed LoRA".to_string(),
                category: "image".to_string(),
                group: "style".to_string(),
                base_model: "Qwen Image 2.1".to_string(),
                filename: "inst_qwen.safetensors".to_string(),
                size_mb: 120.0,
                always_on: false,
                nsfw: false,
                default_weight: 0.7,
                recommended_range: [0.0, 1.0],
                trigger_words: vec![],
                tags: vec![],
                modes: vec![],
                description: String::new(),
                description_en: None,
                manual_usage: String::new(),
                manual_usage_en: None,
                download_url: "https://civitai.com/api/download/models/1001".to_string(),
                model_url: "https://civitai.com/models/500".to_string(),
                preview_url: None,
                is_installed: true,
                is_custom: false,
                preview_image: None,
            },
        ];
        let idx = RegistryIndex::build(&reg);

        let r_inst = RawLoraRef {
            name: None,
            hash: None,
            version_id: Some(1001),
            weight: Some(0.8),
        };
        let m_inst = match_raw_lora_to_registry(&r_inst, None, &idx, Some("qwen_21"));
        assert_eq!(m_inst.status, CivitaiLoraStatus::Installed);
        assert_eq!(m_inst.local_lora_id.as_deref(), Some("local_inst"));

        let res_dl = ResolvedVersionInfo {
            model_id: Some(200),
            version_id: Some(2002),
            model_name: "New Qwen Style".to_string(),
            model_type: "LORA".to_string(),
            base_model: "Qwen 2.1".to_string(),
            filename: Some("new_qwen.safetensors".to_string()),
            download_url: Some("https://civitai.com/api/download/models/2002".to_string()),
            size_mb: Some(95.5),
            trigger_words: vec!["qwnsty".to_string()],
            preview_url: None,
        };
        let m_dl = match_raw_lora_to_registry(
            &RawLoraRef { version_id: Some(2002), ..Default::default() },
            Some(&res_dl),
            &idx,
            Some("qwen_21"),
        );
        assert_eq!(m_dl.status, CivitaiLoraStatus::Downloadable);

        let res_bad = ResolvedVersionInfo {
            base_model: "SDXL 1.0".to_string(),
            ..res_dl
        };
        let m_bad = match_raw_lora_to_registry(
            &RawLoraRef { version_id: Some(3003), ..Default::default() },
            Some(&res_bad),
            &idx,
            Some("qwen_21"),
        );
        assert_eq!(m_bad.status, CivitaiLoraStatus::IncompatibleOrUnknown);
        assert!(m_bad.incompatibility_reason.unwrap().contains("SDXL 1.0"));
    }

    #[test]
    fn test_client_side_query_filter() {
        let card = CivitaiPromptCard {
            id: 1,
            media_type: "image".to_string(),
            url: String::new(),
            thumbnail_url: String::new(),
            width: 1024,
            height: 1024,
            browsing_level: 1,
            nsfw_level: "PG".to_string(),
            base_model: "Qwen 2.1".to_string(),
            xaxix_family: Some("qwen_21".to_string()),
            username: Some("PhotoMaster".to_string()),
            created_at: None,
            post_url: String::new(),
            reactions_count: 10,
            comment_count: 1,
            prompt: "Golden hour cyberpunk street portrait".to_string(),
            negative_prompt: None,
            steps: None,
            cfg_scale: None,
            sampler: None,
            scheduler: None,
            seed: None,
            is_comfyui: false,
            model_version_ids: vec![],
            raw_meta: None,
            lora_matches: vec![],
        };
        assert!(matches_client_query(&card, "cyberpunk portrait"));
        assert!(matches_client_query(&card, "photomaster"));
        assert!(!matches_client_query(&card, "watercolor"));
    }

    #[test]
    fn test_http_error_classification_messages() {
        assert!(classify_http_error(None, true, "timeout").contains("VPN"));
        assert!(classify_http_error(Some(401), false, "").contains("API Key"));
        assert!(classify_http_error(Some(429), false, "").contains("429"));
        assert!(classify_http_error(Some(502), false, "").contains("502"));
    }

    #[test]
    fn test_cache_ttl_and_eviction() {
        let mut cache: BoundedCache<String, i32> = BoundedCache::new(Duration::from_secs(60), 2);
        cache.insert("a".to_string(), 1);
        cache.insert("b".to_string(), 2);
        assert_eq!(cache.get(&"a".to_string()), Some(1));
        cache.insert("c".to_string(), 3);
        assert_eq!(cache.len(), 2);
        assert_eq!(cache.get(&"a".to_string()), None);
        assert_eq!(cache.get(&"c".to_string()), Some(3));
    }

    #[test]
    fn test_ideogram46_civitai_card_filtering_and_lora_matching() {
        let ideo_bms = family_to_civitai_base_models("ideogram46", Some("image"));
        assert!(ideo_bms.contains(&"Ideogram 4.6".to_string()));
        assert!(ideo_bms.contains(&"Ideogram 4.5".to_string()));
        assert!(ideo_bms.contains(&"Ideogram 4.0".to_string()));
        assert!(!ideo_bms.contains(&"Ideogram".to_string()), "bare 'Ideogram' is rejected by Civitai Zod enum");

        let all_bms = family_to_civitai_base_models("all", Some("image"));
        assert!(all_bms.contains(&"Ideogram 4.6".to_string()));
        assert!(all_bms.contains(&"Ideogram 4.5".to_string()));
        assert!(all_bms.contains(&"Ideogram 4.0".to_string()));
        assert!(!all_bms.contains(&"Ideogram".to_string()));

        assert_eq!(civitai_base_model_to_family("Ideogram 4.6"), Some("ideogram46"));
        assert_eq!(civitai_base_model_to_family("Ideogram 4.0"), Some("ideogram46"));
        assert_eq!(civitai_base_model_to_family("Ideogram"), Some("ideogram46"));
        assert_eq!(civitai_base_model_to_family("Ideogram 4.6 Dev"), Some("ideogram46"));

        let loras = vec![LoraRegistryItem {
            id: "ideogram46_real_skin_texture".to_string(),
            name: "Real Skin Texture (Живая кожа)".to_string(),
            category: "image".to_string(),
            group: "photography".to_string(),
            base_model: "Ideogram 4.6 Dev".to_string(),
            filename: "ID46dev_NB3_000001400.safetensors".to_string(),
            size_mb: 201.9,
            always_on: false,
            nsfw: false,
            default_weight: 0.7,
            recommended_range: [0.5, 0.9],
            trigger_words: vec!["skntxtr".to_string()],
            tags: vec!["skin".to_string()],
            description: "skin".to_string(),
            description_en: None,
            manual_usage: String::new(),
            manual_usage_en: None,
            download_url: "https://huggingface.co/rdg0409/ideogram-4.6-dev-skin-texture-lora/resolve/main/ID46dev_NB3_000001400.safetensors".to_string(),
            model_url: "https://huggingface.co/rdg0409/ideogram-4.6-dev-skin-texture-lora".to_string(),
            preview_url: None,
            preview_image: None,
            is_installed: true,
            is_custom: false,
            modes: vec!["txt2img".to_string(), "edit".to_string()],
        }];
        let index = RegistryIndex::build(&loras);

        // Card labeled Ideogram 4.0
        let item_40 = json!({
            "id": 9001,
            "url": "https://image.civitai.com/example.png",
            "width": 1024,
            "height": 1024,
            "baseModel": "Ideogram 4.0",
            "meta": {
                "prompt": "clean editorial poster \"HELLO\"",
                "civitaiResources": [
                    { "type": "lora", "weight": 0.7, "modelName": "ID46dev_NB3_000001400.safetensors" }
                ]
            }
        });
        let card_40 = parse_image_item(&item_40, "civitai.com", &index, Some("ideogram46"))
            .expect("card_40 parsed");
        assert_eq!(card_40.xaxix_family.as_deref(), Some("ideogram46"));
        assert_eq!(card_40.lora_matches.len(), 1);
        assert_eq!(card_40.lora_matches[0].status, CivitaiLoraStatus::Installed);
        assert_eq!(
            card_40.lora_matches[0].local_lora_id.as_deref(),
            Some("ideogram46_real_skin_texture")
        );

        // Card with empty baseModel inferred from resource name
        let item_generic = json!({
            "id": 9002,
            "url": "https://image.civitai.com/example2.png",
            "width": 1024,
            "height": 1024,
            "baseModel": "",
            "meta": {
                "prompt": "AV_aprc_irl flash night street photo",
                "civitaiResources": [
                    { "type": "lora", "weight": 1.0, "modelName": "ideogram46_AV_aprc_irl_r32_7500_000008500.safetensors" }
                ]
            }
        });
        let card_gen = parse_image_item(&item_generic, "civitai.com", &index, None)
            .expect("card_gen parsed");
        assert_eq!(card_gen.xaxix_family.as_deref(), Some("ideogram46"));
    }

    #[test]
    fn test_parse_civitai_json_body_handles_valid_html_and_empty() {
        let ok = parse_civitai_json_body(r#"{"items": []}"#, Some("application/json; charset=utf-8")).unwrap();
        assert_eq!(ok["items"].as_array().unwrap().len(), 0);

        let empty_err = parse_civitai_json_body("   ", Some("application/json")).unwrap_err();
        assert!(empty_err.contains("пустой"));

        let html_err = parse_civitai_json_body("<!DOCTYPE html><html><body>Just a moment...</body></html>", Some("text/html")).unwrap_err();
        assert!(html_err.contains("HTML"));

        let bad_json = parse_civitai_json_body("{not-json", Some("application/json")).unwrap_err();
        assert!(bad_json.contains("JSON"));
    }
}
