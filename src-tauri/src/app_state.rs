use std::sync::Arc;

use crate::assistant::AssistantManager;
use crate::civitai_prompts::CivitaiPromptsCache;
use crate::comfy::{ComfyManager, EngineState};
#[cfg(feature = "qa-api")]
use crate::dev_api::DevApiState;
use crate::downloader::DownloaderState;
use crate::human_parser::HumanParserManager;
use crate::llama::LlamaManager;
use crate::onnx_vision::OnnxVisionManager;
use crate::process_manager::ProcessRegistry;

pub struct AppState {
    pub processes: Arc<ProcessRegistry>,
    pub comfy: Arc<ComfyManager>,
    pub llama: Arc<LlamaManager>,
    pub assistant: Arc<AssistantManager>,
    pub downloader: Arc<DownloaderState>,
    pub engine_state: Arc<EngineState>,
    #[cfg(feature = "qa-api")]
    pub dev_api: Arc<DevApiState>,
    pub human_parser: Arc<HumanParserManager>,
    pub onnx_vision: Arc<OnnxVisionManager>,
    pub civitai_prompts_cache: Arc<CivitaiPromptsCache>,
}
