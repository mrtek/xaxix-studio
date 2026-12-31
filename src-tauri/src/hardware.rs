use serde::{Deserialize, Serialize};
use std::sync::{Mutex, OnceLock};
use sysinfo::{Disks, System};

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct LiveHardwareStats {
    pub cpu_usage_percent: f32,
    pub ram_used_gb: f64,
    pub ram_total_gb: f64,
    pub ram_usage_percent: f32,
    pub gpu_usage_percent: Option<f32>,
    pub vram_used_gb: Option<f64>,
    pub vram_total_gb: Option<f64>,
    pub vram_usage_percent: Option<f32>,
    pub gpu_temp_c: Option<f32>,
    pub gpu_power_w: Option<f32>,
    pub gpu_power_limit_w: Option<f32>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum DriveType {
    #[serde(rename = "NVMe SSD")]
    Nvme,
    #[serde(rename = "SATA SSD")]
    SataSsd,
    #[serde(rename = "HDD")]
    Hdd,
    #[serde(rename = "Unknown")]
    Unknown,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct DiskInfo {
    pub name: String,
    pub mount_point: String,
    pub total_space_gb: f64,
    pub available_space_gb: f64,
    pub is_removable: bool,
    pub file_system: String,
    pub drive_type: DriveType,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct GpuInfo {
    pub name: String,
    pub vram_gb: f64,
    pub is_nvidia: bool,
    pub is_amd: bool,
    pub is_rtx_20_plus: bool,
    pub supports_nvfp4: bool,
    #[serde(default)]
    pub supports_sage_attention: bool,
    pub vendor_id: u32,
    pub device_id: u32,
}

pub const LLM_QWEN35_9B_Q4_MODEL: &str = "Qwen3.5-9B-Uncensored-HauhauCS-Aggressive-Q4_K_M.gguf";
pub const LLM_QWEN35_9B_Q6_MODEL: &str = "Qwen3.5-9B-Uncensored-HauhauCS-Aggressive-Q6_K.gguf";
pub const LLM_QWEN35_9B_MMPROJ: &str = "mmproj-Qwen3.5-9B-Uncensored-HauhauCS-Aggressive-BF16.gguf";

pub const LLM_QWEN35_35B_IQ4_MODEL: &str = "Qwen3.5-35B-A3B-Uncensored-HauhauCS-Aggressive-IQ4_XS.gguf";
pub const LLM_QWEN35_35B_Q4_MODEL: &str = "Qwen3.5-35B-A3B-Uncensored-HauhauCS-Aggressive-Q4_K_M.gguf";
pub const LLM_QWEN35_35B_MMPROJ: &str = "mmproj-Qwen3.5-35B-A3B-Uncensored-HauhauCS-Aggressive-f16.gguf";

// Legacy fallbacks for existing workspaces not yet upgraded to Qwen3.5
pub const LLM_GEMMA4_MODEL: &str = "Huihui-gemma-4-E4B-it-qat-q4_0-unquantized-abliterated-Q4_K.gguf";
pub const LLM_GEMMA4_MMPROJ: &str = "mmproj-model-bf16.gguf";
pub const LLM_QWEN3_VL_MODEL: &str = "Huihui-Qwen3-VL-8B-Instruct-abliterated.Q4_K_M.gguf";
pub const LLM_QWEN3_VL_MMPROJ: &str = "Huihui-Qwen3-VL-8B-Instruct-abliterated.mmproj-Q8_0.gguf";

#[derive(Debug, Clone, Copy)]
pub struct LlmModelMeta {
    pub model_name: &'static str,
    pub model_url: &'static str,
    pub model_size_display: &'static str,
    pub model_estimated_mb: f64,
    pub mmproj_filename: &'static str,
    pub mmproj_name: &'static str,
    pub mmproj_url: &'static str,
    pub mmproj_size_display: &'static str,
    pub mmproj_estimated_mb: f64,
    pub short_label: &'static str,
}

pub fn llm_model_meta(model_filename: &str) -> LlmModelMeta {
    match model_filename {
        LLM_QWEN35_35B_Q4_MODEL => LlmModelMeta {
            model_name: "Qwen3.5-35B-A3B Uncensored (Q4_K_M MoE)",
            model_url: "https://huggingface.co/HauhauCS/Qwen3.5-35B-A3B-Uncensored-HauhauCS-Aggressive/resolve/main/Qwen3.5-35B-A3B-Uncensored-HauhauCS-Aggressive-Q4_K_M.gguf",
            model_size_display: "~19.7 GB",
            model_estimated_mb: 20193.0,
            mmproj_filename: LLM_QWEN35_35B_MMPROJ,
            mmproj_name: "Qwen3.5-35B-A3B Visual Projector (mmproj F16)",
            mmproj_url: "https://huggingface.co/HauhauCS/Qwen3.5-35B-A3B-Uncensored-HauhauCS-Aggressive/resolve/main/mmproj-Qwen3.5-35B-A3B-Uncensored-HauhauCS-Aggressive-f16.gguf",
            mmproj_size_display: "~858 MB",
            mmproj_estimated_mb: 858.0,
            short_label: "Qwen3.5-35B-A3B",
        },
        LLM_QWEN35_35B_IQ4_MODEL => LlmModelMeta {
            model_name: "Qwen3.5-35B-A3B Uncensored (IQ4_XS MoE)",
            model_url: "https://huggingface.co/HauhauCS/Qwen3.5-35B-A3B-Uncensored-HauhauCS-Aggressive/resolve/main/Qwen3.5-35B-A3B-Uncensored-HauhauCS-Aggressive-IQ4_XS.gguf",
            model_size_display: "~17.4 GB",
            model_estimated_mb: 17787.0,
            mmproj_filename: LLM_QWEN35_35B_MMPROJ,
            mmproj_name: "Qwen3.5-35B-A3B Visual Projector (mmproj F16)",
            mmproj_url: "https://huggingface.co/HauhauCS/Qwen3.5-35B-A3B-Uncensored-HauhauCS-Aggressive/resolve/main/mmproj-Qwen3.5-35B-A3B-Uncensored-HauhauCS-Aggressive-f16.gguf",
            mmproj_size_display: "~858 MB",
            mmproj_estimated_mb: 858.0,
            short_label: "Qwen3.5-35B-A3B",
        },
        LLM_QWEN35_9B_Q6_MODEL => LlmModelMeta {
            model_name: "Qwen3.5-9B Uncensored (Q6_K)",
            model_url: "https://huggingface.co/HauhauCS/Qwen3.5-9B-Uncensored-HauhauCS-Aggressive/resolve/main/Qwen3.5-9B-Uncensored-HauhauCS-Aggressive-Q6_K.gguf",
            model_size_display: "~6.9 GB",
            model_estimated_mb: 7014.0,
            mmproj_filename: LLM_QWEN35_9B_MMPROJ,
            mmproj_name: "Qwen3.5-9B Visual Projector (mmproj BF16)",
            mmproj_url: "https://huggingface.co/HauhauCS/Qwen3.5-9B-Uncensored-HauhauCS-Aggressive/resolve/main/mmproj-Qwen3.5-9B-Uncensored-HauhauCS-Aggressive-BF16.gguf",
            mmproj_size_display: "~880 MB",
            mmproj_estimated_mb: 880.0,
            short_label: "Qwen3.5-9B",
        },
        LLM_QWEN3_VL_MODEL => LlmModelMeta {
            model_name: "Huihui Qwen3-VL-8B Abliterated (Q4_K_M)",
            model_url: "https://huggingface.co/mradermacher/Huihui-Qwen3-VL-8B-Instruct-abliterated-GGUF/resolve/main/Huihui-Qwen3-VL-8B-Instruct-abliterated.Q4_K_M.gguf",
            model_size_display: "~4.7 GB",
            model_estimated_mb: 4795.0,
            mmproj_filename: LLM_QWEN3_VL_MMPROJ,
            mmproj_name: "Qwen3-VL-8B Visual Projector (mmproj Q8_0)",
            mmproj_url: "https://huggingface.co/mradermacher/Huihui-Qwen3-VL-8B-Instruct-abliterated-GGUF/resolve/main/Huihui-Qwen3-VL-8B-Instruct-abliterated.mmproj-Q8_0.gguf",
            mmproj_size_display: "~717 MB",
            mmproj_estimated_mb: 717.0,
            short_label: "Qwen3-VL-8B",
        },
        LLM_GEMMA4_MODEL => LlmModelMeta {
            model_name: "Huihui Gemma-4-E4B Abliterated (Q4_K)",
            model_url: "https://huggingface.co/huihui-ai/Huihui-gemma-4-E4B-it-qat-q4_0-unquantized-abliterated-GGUF/resolve/main/Huihui-gemma-4-E4B-it-qat-q4_0-unquantized-abliterated-Q4_K.gguf",
            model_size_display: "~2.8 GB",
            model_estimated_mb: 2850.0,
            mmproj_filename: LLM_GEMMA4_MMPROJ,
            mmproj_name: "Gemma-4-E4B Visual Projector (mmproj BF16)",
            mmproj_url: "https://huggingface.co/huihui-ai/Huihui-gemma-4-E4B-it-qat-q4_0-unquantized-abliterated-GGUF/resolve/main/mmproj-model-bf16.gguf",
            mmproj_size_display: "~946 MB",
            mmproj_estimated_mb: 946.0,
            short_label: "Gemma-4-E4B",
        },
        _ => LlmModelMeta {
            model_name: "Qwen3.5-9B Uncensored (Q4_K_M)",
            model_url: "https://huggingface.co/HauhauCS/Qwen3.5-9B-Uncensored-HauhauCS-Aggressive/resolve/main/Qwen3.5-9B-Uncensored-HauhauCS-Aggressive-Q4_K_M.gguf",
            model_size_display: "~5.2 GB",
            model_estimated_mb: 5365.0,
            mmproj_filename: LLM_QWEN35_9B_MMPROJ,
            mmproj_name: "Qwen3.5-9B Visual Projector (mmproj BF16)",
            mmproj_url: "https://huggingface.co/HauhauCS/Qwen3.5-9B-Uncensored-HauhauCS-Aggressive/resolve/main/mmproj-Qwen3.5-9B-Uncensored-HauhauCS-Aggressive-BF16.gguf",
            mmproj_size_display: "~880 MB",
            mmproj_estimated_mb: 880.0,
            short_label: "Qwen3.5-9B",
        },
    }
}

pub fn expected_mmproj_for_model(model_filename: &str) -> &'static str {
    let lower = model_filename.to_lowercase();
    if lower.contains("qwen3.5-35b") {
        LLM_QWEN35_35B_MMPROJ
    } else if lower.contains("qwen3.5-9b") || lower.contains("qwen3.5") {
        LLM_QWEN35_9B_MMPROJ
    } else if lower.contains("qwen3") {
        LLM_QWEN3_VL_MMPROJ
    } else {
        LLM_GEMMA4_MMPROJ
    }
}

pub fn select_llm_for_hardware(gpu: &GpuInfo, ram_gb: f64) -> (&'static str, &'static str) {
    if ram_gb <= 36.5 {
        return (LLM_QWEN35_9B_Q4_MODEL, LLM_QWEN35_9B_MMPROJ);
    }
    if gpu.vram_gb >= 22.0 {
        (LLM_QWEN35_35B_Q4_MODEL, LLM_QWEN35_35B_MMPROJ)
    } else if gpu.vram_gb >= 15.0 {
        (LLM_QWEN35_35B_IQ4_MODEL, LLM_QWEN35_35B_MMPROJ)
    } else {
        (LLM_QWEN35_9B_Q4_MODEL, LLM_QWEN35_9B_MMPROJ)
    }
}

fn default_flux2_unet() -> String {
    "flux-2-klein-9b-Q8_0.gguf".to_string()
}

fn default_seedvr2_unet() -> String {
    "seedvr2_7b_sharp_fp8_e4m3fn.safetensors".to_string()
}

fn default_flux2_clip() -> String {
    "flux2-klein-9b-uncensored-text-encoder-q5_k_m.gguf".to_string()
}

fn default_flux2_vae() -> String {
    "flux2-vae.safetensors".to_string()
}

fn default_flux2_snofs() -> String {
    "klein_snofs_v1_4.safetensors".to_string()
}

fn default_llm_model() -> String {
    LLM_QWEN35_9B_Q4_MODEL.to_string()
}

fn default_llm_mmproj() -> String {
    LLM_QWEN35_9B_MMPROJ.to_string()
}

fn default_qwen21_unet() -> String {
    "qwen-image-2.1-step90000-INT8-ConvRot-comfy.safetensors".to_string()
}

fn default_qwen21_clip() -> String {
    "qwen3vl_8b_int8_convrot.safetensors".to_string()
}

fn default_qwen21_vae() -> String {
    "qwen_image_2.1_vae_bf16.safetensors".to_string()
}

fn default_qwen21_turbo_lora() -> String {
    "chatrlabs-omni-turbo-8step-fp32.safetensors".to_string()
}

fn default_ideogram46_unet() -> String {
    "ideogram_4.6_int8_convrot.safetensors".to_string()
}

/// Safe default target megapixel budget for Ideogram 4.6 Dev by GPU VRAM tier.
/// - 8–12 GB VRAM → 1.25 MP (within safe 1.0–1.5 MP band)
/// - 16+ GB VRAM → 1.75 MP (within safe 1.5–2.0 MP band; manual up to 4K)
pub fn ideogram46_default_mp(vram_gb: f64) -> f64 {
    if vram_gb >= 15.0 {
        1.75
    } else {
        1.25
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct HardwarePreset {
    pub id: String,
    pub name: String,
    pub backend: String,
    #[serde(default = "default_flux2_unet")]
    pub flux2_unet: String,
    #[serde(default = "default_seedvr2_unet")]
    pub seedvr2_unet: String,
    #[serde(default = "default_flux2_clip")]
    pub flux2_clip: String,
    #[serde(default = "default_flux2_vae")]
    pub flux2_vae: String,
    #[serde(default = "default_flux2_snofs")]
    pub flux2_snofs_lora: String,
    #[serde(default = "default_qwen21_unet")]
    pub qwen21_unet: String,
    #[serde(default = "default_qwen21_clip")]
    pub qwen21_clip: String,
    #[serde(default = "default_qwen21_vae")]
    pub qwen21_vae: String,
    #[serde(default = "default_qwen21_turbo_lora")]
    pub qwen21_turbo_lora: String,
    #[serde(default = "default_ideogram46_unet")]
    pub ideogram46_unet: String,
    #[serde(default = "default_llm_model")]
    pub llm_model: String,
    #[serde(default = "default_llm_mmproj")]
    pub llm_mmproj: String,
    pub minimax_h3_quant: String,
    pub minimax_h3_text_encoder: String,
    pub comfy_args: Vec<String>,
    pub description: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct SystemSpecs {
    pub cpu_brand: String,
    pub cpu_cores: usize,
    pub total_ram_gb: f64,
    pub available_ram_gb: f64,
    pub disks: Vec<DiskInfo>,
    pub gpu: GpuInfo,
    pub all_gpus: Vec<GpuInfo>,
    pub recommended_path: String,
    #[serde(default)]
    pub is_existing_workspace: bool,
    pub preset: HardwarePreset,
}

#[cfg(windows)]
pub fn detect_gpus() -> Vec<GpuInfo> {
    use windows::Win32::Graphics::Dxgi::{
        CreateDXGIFactory1, IDXGIFactory1, DXGI_ADAPTER_FLAG_SOFTWARE,
    };

    let mut gpus = Vec::new();
    let factory: IDXGIFactory1 = match unsafe { CreateDXGIFactory1() } {
        Ok(f) => f,
        Err(_) => return gpus,
    };

    let mut i = 0;
    while let Ok(adapter) = unsafe { factory.EnumAdapters1(i) } {
        i += 1;
        let desc = match unsafe { adapter.GetDesc1() } {
            Ok(d) => d,
            Err(_) => continue,
        };

        // Filter out software / WARP rasterizer
        if (desc.Flags & DXGI_ADAPTER_FLAG_SOFTWARE.0 as u32) != 0 {
            continue;
        }

        let name = String::from_utf16_lossy(&desc.Description)
            .trim_matches('\0')
            .trim()
            .to_string();

        let vram_gb = desc.DedicatedVideoMemory as f64 / (1024.0 * 1024.0 * 1024.0);
        let name_lower = name.to_lowercase();

        let is_nvidia = desc.VendorId == 0x10DE || name_lower.contains("nvidia") || name_lower.contains("geforce");
        let is_amd = desc.VendorId == 0x1002 || name_lower.contains("amd") || name_lower.contains("radeon");

        let supports_nvfp4 = is_nvidia && (name_lower.contains("rtx 50") || name_lower.contains("blackwell"));
        let is_rtx_20_plus = is_nvidia && (
            name_lower.contains("rtx 20")
                || name_lower.contains("rtx 30")
                || name_lower.contains("rtx 40")
                || name_lower.contains("rtx 50")
                || name_lower.contains("rtx a")
                || name_lower.contains("titan rtx")
        );
        // SageAttention 2 requires Ampere (RTX 30xx) / Ada (RTX 40xx) / Blackwell (RTX 50xx) (SM >= 8.0)
        let supports_sage_attention = is_nvidia && (
            name_lower.contains("rtx 30")
                || name_lower.contains("rtx 40")
                || name_lower.contains("rtx 50")
                || name_lower.contains("rtx a")
                || name_lower.contains("blackwell")
        );

        gpus.push(GpuInfo {
            name,
            vram_gb: (vram_gb * 100.0).round() / 100.0,
            is_nvidia,
            is_amd,
            is_rtx_20_plus,
            supports_nvfp4,
            supports_sage_attention,
            vendor_id: desc.VendorId,
            device_id: desc.DeviceId,
        });
    }

    gpus
}

#[cfg(not(windows))]
pub fn detect_gpus() -> Vec<GpuInfo> {
    Vec::new()
}

#[cfg(windows)]
pub fn detect_drive_type(mount_point: &str) -> DriveType {
    use std::ffi::OsStr;
    use std::os::windows::ffi::OsStrExt;
    use windows::core::PCWSTR;
    use windows::Win32::Foundation::{CloseHandle, INVALID_HANDLE_VALUE};
    use windows::Win32::Storage::FileSystem::{
        CreateFileW, FILE_FLAGS_AND_ATTRIBUTES, FILE_SHARE_READ, FILE_SHARE_WRITE, OPEN_EXISTING,
    };
    use windows::Win32::System::IO::DeviceIoControl;
    use windows::Win32::System::Ioctl::IOCTL_STORAGE_QUERY_PROPERTY;

    #[repr(C)]
    struct StoragePropertyQuery {
        property_id: u32,
        query_type: u32,
        additional_parameters: [u8; 1],
    }

    #[repr(C)]
    struct StorageDeviceDescriptor {
        version: u32,
        size: u32,
        device_type: u8,
        device_type_modifier: u8,
        removable_media: u8,
        command_queueing: u8,
        vendor_id_offset: u32,
        product_id_offset: u32,
        product_revision_offset: u32,
        serial_number_offset: u32,
        bus_type: u32,
        raw_properties_length: u32,
    }

    #[repr(C)]
    struct DeviceSeekPenaltyDescriptor {
        version: u32,
        size: u32,
        incurs_seek_penalty: u8,
    }

    let letter = mount_point.chars().next().unwrap_or('C');
    let volume_path: Vec<u16> = OsStr::new(&format!(r"\\.\{}:", letter))
        .encode_wide()
        .chain(std::iter::once(0))
        .collect();

    let handle = unsafe {
        CreateFileW(
            PCWSTR(volume_path.as_ptr()),
            0, // DesiredAccess = 0 (Query only, no elevation required)
            FILE_SHARE_READ | FILE_SHARE_WRITE,
            None,
            OPEN_EXISTING,
            FILE_FLAGS_AND_ATTRIBUTES(0),
            None,
        )
    };

    let handle = match handle {
        Ok(h) if h != INVALID_HANDLE_VALUE => h,
        _ => return DriveType::Unknown,
    };

    let mut bus_type = 0u32;
    let query_dev = StoragePropertyQuery {
        property_id: 0, // StorageDeviceProperty
        query_type: 0,
        additional_parameters: [0],
    };
    let mut desc_dev = std::mem::MaybeUninit::<StorageDeviceDescriptor>::uninit();
    let mut bytes_ret = 0u32;

    let ok_dev = unsafe {
        DeviceIoControl(
            handle,
            IOCTL_STORAGE_QUERY_PROPERTY,
            Some(&query_dev as *const _ as *const _),
            std::mem::size_of::<StoragePropertyQuery>() as u32,
            Some(desc_dev.as_mut_ptr() as *mut _),
            std::mem::size_of::<StorageDeviceDescriptor>() as u32,
            Some(&mut bytes_ret),
            None,
        )
    };

    if ok_dev.is_ok() {
        let desc = unsafe { desc_dev.assume_init() };
        bus_type = desc.bus_type;
    }

    if bus_type == 0x11 {
        // BusTypeNvme = 17
        let _ = unsafe { CloseHandle(handle) };
        return DriveType::Nvme;
    }

    let query_seek = StoragePropertyQuery {
        property_id: 7, // StorageDeviceSeekPenaltyProperty
        query_type: 0,
        additional_parameters: [0],
    };
    let mut desc_seek = std::mem::MaybeUninit::<DeviceSeekPenaltyDescriptor>::uninit();

    let ok_seek = unsafe {
        DeviceIoControl(
            handle,
            IOCTL_STORAGE_QUERY_PROPERTY,
            Some(&query_seek as *const _ as *const _),
            std::mem::size_of::<StoragePropertyQuery>() as u32,
            Some(desc_seek.as_mut_ptr() as *mut _),
            std::mem::size_of::<DeviceSeekPenaltyDescriptor>() as u32,
            Some(&mut bytes_ret),
            None,
        )
    };

    let _ = unsafe { CloseHandle(handle) };

    if ok_seek.is_ok() {
        let desc = unsafe { desc_seek.assume_init() };
        if desc.incurs_seek_penalty == 0 {
            DriveType::SataSsd
        } else {
            DriveType::Hdd
        }
    } else {
        DriveType::Hdd
    }
}

#[cfg(not(windows))]
pub fn detect_drive_type(_mount_point: &str) -> DriveType {
    DriveType::Unknown
}

pub fn select_preset(gpu: &GpuInfo, ram_gb: f64, _cpu_cores: usize) -> HardwarePreset {
    let flux2_clip = "flux2-klein-9b-uncensored-text-encoder-q5_k_m.gguf".to_string();
    let flux2_vae = "flux2-vae.safetensors".to_string();
    let flux2_snofs_lora = "klein_snofs_v1_4.safetensors".to_string();
    let qwen21_unet = default_qwen21_unet();
    let qwen21_vae = default_qwen21_vae();
    let qwen21_turbo_lora = default_qwen21_turbo_lora();
    let qwen21_clip = if gpu.vram_gb >= 11.0 {
        "qwen3vl_8b_int8_convrot.safetensors".to_string()
    } else {
        "qwen3vl_8b_w4a8.safetensors".to_string()
    };

    let (llm_model_ref, llm_mmproj_ref) = select_llm_for_hardware(gpu, ram_gb);
    let llm_short_label = llm_model_meta(llm_model_ref).short_label;
    let llm_model = llm_model_ref.to_string();
    let llm_mmproj = llm_mmproj_ref.to_string();

    if gpu.is_nvidia && gpu.supports_nvfp4 && gpu.vram_gb >= 15.0 {
        HardwarePreset {
            id: "nvidia_rtx50_16gb".to_string(),
            name: "NVIDIA RTX 50 (Blackwell Q8_0)".to_string(),
            backend: "CUDA (SmartVRAM)".to_string(),
            flux2_unet: "flux-2-klein-9b-Q8_0.gguf".to_string(),
            seedvr2_unet: if gpu.vram_gb >= 22.0 {
                "seedvr2_7b_sharp_fp16.safetensors".to_string()
            } else {
                "seedvr2_7b_sharp_fp8_e4m3fn.safetensors".to_string()
            },
            flux2_clip,
            flux2_vae,
            flux2_snofs_lora,
            qwen21_unet,
            qwen21_clip,
            qwen21_vae,
            qwen21_turbo_lora,
            ideogram46_unet: default_ideogram46_unet(),
            llm_model,
            llm_mmproj,
            minimax_h3_quant: if crate::workflows_video::supports_v3_prism_video_models(gpu) {
                "Singularity V3 (w4a8) / PRISM (w6a8)".to_string()
            } else if gpu.vram_gb >= 23.0 {
                "10Eros×Singularity V2 (TriPRISM INT8, 8-step)".to_string()
            } else {
                "10Eros×Singularity V2 (GGUF Q5_K_M, 8-step)".to_string()
            },
            minimax_h3_text_encoder: "Qwen3-VL-32B (NVFP4, auto-unload)".to_string(),
            comfy_args: Vec::new(),
            description: format!("Максимальное качество на 16+ ГБ VRAM: FLUX.2 klein 9B Q8_0 + {llm_short_label} + SNOFS (фото) и MiniMax H3 (видео)"),
        }
    } else if gpu.is_nvidia && gpu.vram_gb >= 15.0 {
        HardwarePreset {
            id: "nvidia_cuda_16gb".to_string(),
            name: "NVIDIA RTX (16GB+ VRAM, Q8_0)".to_string(),
            backend: "CUDA (SmartVRAM)".to_string(),
            flux2_unet: "flux-2-klein-9b-Q8_0.gguf".to_string(),
            seedvr2_unet: if gpu.vram_gb >= 22.0 {
                "seedvr2_7b_sharp_fp16.safetensors".to_string()
            } else {
                "seedvr2_7b_sharp_fp8_e4m3fn.safetensors".to_string()
            },
            flux2_clip,
            flux2_vae,
            flux2_snofs_lora,
            qwen21_unet,
            qwen21_clip,
            qwen21_vae,
            qwen21_turbo_lora,
            ideogram46_unet: default_ideogram46_unet(),
            llm_model,
            llm_mmproj,
            minimax_h3_quant: if crate::workflows_video::supports_v3_prism_video_models(gpu) {
                "Singularity V3 (w4a8) / PRISM (w6a8)".to_string()
            } else if gpu.vram_gb >= 23.0 {
                "10Eros×Singularity V2 (TriPRISM INT8, 8-step)".to_string()
            } else {
                "10Eros×Singularity V2 (GGUF Q5_K_M, 8-step)".to_string()
            },
            minimax_h3_text_encoder: "Qwen3-VL-32B (GGUF Q4_K_M, auto-unload)".to_string(),
            comfy_args: Vec::new(),
            description: format!("Высокая производительность: FLUX.2 klein 9B Q8_0 + {llm_short_label} + SNOFS (фото) и MiniMax H3 (видео)"),
        }
    } else if gpu.is_nvidia && gpu.vram_gb >= 11.0 {
        HardwarePreset {
            id: "nvidia_cuda_12gb".to_string(),
            name: "NVIDIA RTX (12GB VRAM, Q6_K)".to_string(),
            backend: "CUDA (SmartVRAM)".to_string(),
            flux2_unet: "flux-2-klein-9b-Q6_K.gguf".to_string(),
            seedvr2_unet: "seedvr2_3b_fp8_e4m3fn.safetensors".to_string(),
            flux2_clip,
            flux2_vae,
            flux2_snofs_lora,
            qwen21_unet,
            qwen21_clip,
            qwen21_vae,
            qwen21_turbo_lora,
            ideogram46_unet: default_ideogram46_unet(),
            llm_model,
            llm_mmproj,
            minimax_h3_quant: if crate::workflows_video::supports_v3_prism_video_models(gpu) {
                "Singularity V3 (w4a8) / PRISM (w6a8)".to_string()
            } else {
                "10Eros×Singularity V2 (GGUF Q4_K_M, 8-step)".to_string()
            },
            minimax_h3_text_encoder: "Qwen3-VL-32B (GGUF Q4_K_M, CPU offload)".to_string(),
            comfy_args: Vec::new(),
            description: format!("Оптимизация для 12 ГБ VRAM: FLUX.2 klein 9B Q6_K + {llm_short_label} + SNOFS и MiniMax H3"),
        }
    } else if gpu.is_nvidia && gpu.vram_gb >= 7.5 {
        HardwarePreset {
            id: "nvidia_cuda_8_12gb".to_string(),
            name: "NVIDIA RTX (8GB VRAM, Q4_K_M LowVRAM)".to_string(),
            backend: "CUDA (lowvram)".to_string(),
            flux2_unet: "flux-2-klein-9b-Q4_K_M.gguf".to_string(),
            seedvr2_unet: "seedvr2_3b_fp8_e4m3fn.safetensors".to_string(),
            flux2_clip,
            flux2_vae,
            flux2_snofs_lora,
            qwen21_unet,
            qwen21_clip,
            qwen21_vae,
            qwen21_turbo_lora,
            ideogram46_unet: default_ideogram46_unet(),
            llm_model,
            llm_mmproj,
            minimax_h3_quant: if gpu.vram_gb >= 11.0 {
                "10Eros×Singularity V2 (GGUF Q4_K_M, 8-step)".to_string()
            } else {
                "10Eros×Singularity V2 (GGUF Q3_K_M, 8-step)".to_string()
            },
            minimax_h3_text_encoder: if gpu.vram_gb >= 11.0 {
                "Qwen3-VL-32B (GGUF Q4_K_M, CPU offload)".to_string()
            } else {
                "Qwen3-VL-32B (GGUF Q2_K_M, CPU offload)".to_string()
            },
            comfy_args: vec!["--lowvram".to_string()],
            description: format!("Оптимизация для 8–10 ГБ VRAM: FLUX.2 klein 9B Q4_K_M + {llm_short_label} + SNOFS с выгрузкой из VRAM"),
        }
    } else if gpu.is_amd && gpu.vram_gb >= 15.0 {
        HardwarePreset {
            id: "amd_directml_16gb".to_string(),
            name: "AMD Radeon (16GB+ VRAM, ROCm)".to_string(),
            backend: "AMD ROCm + Vulkan".to_string(),
            flux2_unet: "flux-2-klein-9b-Q8_0.gguf".to_string(),
            seedvr2_unet: "seedvr2_7b_sharp_fp8_e4m3fn.safetensors".to_string(),
            flux2_clip,
            flux2_vae,
            flux2_snofs_lora,
            qwen21_unet,
            qwen21_clip,
            qwen21_vae,
            qwen21_turbo_lora,
            ideogram46_unet: default_ideogram46_unet(),
            llm_model,
            llm_mmproj,
            minimax_h3_quant: if crate::workflows_video::supports_v3_prism_video_models(gpu) {
                "Singularity V3 (w4a8) / PRISM (w6a8)".to_string()
            } else if gpu.vram_gb >= 23.0 {
                "10Eros×Singularity V2 (TriPRISM INT8, 8-step)".to_string()
            } else {
                "10Eros×Singularity V2 (GGUF Q5_K_M, 8-step)".to_string()
            },
            minimax_h3_text_encoder: "Qwen3-VL-32B (GGUF Q4_K_M, auto-unload)".to_string(),
            comfy_args: if gpu.vram_gb >= 23.0 {
                vec!["--reserve-vram".to_string(), "2.5".to_string()]
            } else {
                vec!["--reserve-vram".to_string(), "3.0".to_string()]
            },
            description: format!("Поддержка AMD Radeon 16GB+: FLUX.2 klein 9B Q8_0 + {llm_short_label} + SNOFS на ComfyUI ROCm"),
        }
    } else if gpu.is_amd && gpu.vram_gb >= 7.5 {
        HardwarePreset {
            id: "amd_directml_8_12gb".to_string(),
            name: "AMD Radeon (8-12GB VRAM, ROCm LowVRAM)".to_string(),
            backend: "AMD ROCm + Vulkan (lowvram)".to_string(),
            flux2_unet: if gpu.vram_gb >= 11.0 {
                "flux-2-klein-9b-Q6_K.gguf".to_string()
            } else {
                "flux-2-klein-9b-Q4_K_M.gguf".to_string()
            },
            seedvr2_unet: "seedvr2_3b_fp8_e4m3fn.safetensors".to_string(),
            flux2_clip,
            flux2_vae,
            flux2_snofs_lora,
            qwen21_unet,
            qwen21_clip,
            qwen21_vae,
            qwen21_turbo_lora,
            ideogram46_unet: default_ideogram46_unet(),
            llm_model,
            llm_mmproj,
            minimax_h3_quant: if gpu.vram_gb >= 11.0 {
                "10Eros×Singularity V2 (GGUF Q4_K_M, 8-step)".to_string()
            } else {
                "10Eros×Singularity V2 (GGUF Q3_K_M, 8-step)".to_string()
            },
            minimax_h3_text_encoder: if gpu.vram_gb >= 11.0 {
                "Qwen3-VL-32B (GGUF Q4_K_M, CPU offload)".to_string()
            } else {
                "Qwen3-VL-32B (GGUF Q2_K_M, CPU offload)".to_string()
            },
            comfy_args: vec![
                "--lowvram".to_string(),
                "--reserve-vram".to_string(),
                "2.0".to_string(),
            ],
            description: "Оптимизация AMD Radeon для 8-12 GB: FLUX.2 klein 9B (Q4_K_M / Q6_K) + SNOFS".to_string(),
        }
    } else {
        HardwarePreset {
            id: "fallback_cpu".to_string(),
            name: "CPU Fallback (Не рекомендуется)".to_string(),
            backend: "CPU / Basic Render".to_string(),
            flux2_unet: "flux-2-klein-9b-Q4_K_M.gguf".to_string(),
            seedvr2_unet: "seedvr2_3b_fp8_e4m3fn.safetensors".to_string(),
            flux2_clip,
            flux2_vae,
            flux2_snofs_lora,
            qwen21_unet,
            qwen21_clip,
            qwen21_vae,
            qwen21_turbo_lora,
            ideogram46_unet: default_ideogram46_unet(),
            llm_model,
            llm_mmproj,
            minimax_h3_quant: "GGUF Q4_0".to_string(),
            minimax_h3_text_encoder: "Qwen3-VL-32B (GGUF Q4_0)".to_string(),
            comfy_args: vec!["--cpu".to_string(), "--lowvram".to_string()],
            description: "Внимание: Рекомендуется GPU с минимум 8 GB VRAM. Инференс на CPU будет крайне медленным.".to_string(),
        }
    }
}

pub fn find_existing_workspace(disks: &[DiskInfo]) -> Option<String> {
    use std::path::PathBuf;
    let mut candidates: Vec<(String, u32)> = Vec::new();

    let evaluate_candidate = |p: &std::path::Path| -> Option<u32> {
        if p.exists() && p.is_dir() {
            let mut score = 1u32;
            if p.join("comfyui").exists() { score += 5; }
            if p.join("models").exists() { score += 5; }
            if p.join("llama_cpp").exists() { score += 3; }
            if p.join("loras").exists() { score += 2; }
            if p.join("xaxix_config.json").exists() { score += 2; }
            Some(score)
        } else {
            None
        }
    };

    // Scan all disks passed in
    for d in disks {
        let clean_mount = d.mount_point.trim_end_matches(['\\', '/']);
        let candidate_str = format!("{}\\XAXiX_Workspace", clean_mount);
        let candidate_path = PathBuf::from(&candidate_str);
        if let Some(score) = evaluate_candidate(&candidate_path) {
            candidates.push((candidate_str, score));
        }
    }

    candidates.into_iter().max_by_key(|(_, score)| *score).map(|(p, _)| p)
}

pub fn select_best_workspace_path(disks: &[DiskInfo]) -> (String, bool) {
    // Priority 1: Check if an existing XAXiX_Workspace folder already exists on any disk
    if let Some(existing) = find_existing_workspace(disks) {
        return (existing, true);
    }

    // Priority 2: Fallback to the fastest disk with the most available space
    let speed_rank = |dtype: &DriveType| match dtype {
        DriveType::Nvme => 3,
        DriveType::SataSsd => 2,
        DriveType::Hdd => 1,
        DriveType::Unknown => 0,
    };

    let valid_disks: Vec<&DiskInfo> = disks
        .iter()
        .filter(|d| !d.is_removable && d.available_space_gb >= 20.0)
        .collect();

    let pool = if valid_disks.is_empty() {
        disks.iter().filter(|d| !d.is_removable).collect::<Vec<_>>()
    } else {
        valid_disks
    };

    let best = pool.iter().max_by(|a, b| {
        let rank_a = speed_rank(&a.drive_type);
        let rank_b = speed_rank(&b.drive_type);
        rank_a.cmp(&rank_b).then_with(|| {
            a.available_space_gb
                .partial_cmp(&b.available_space_gb)
                .unwrap_or(std::cmp::Ordering::Equal)
        })
    });

    let path = if let Some(target) = best {
        let clean_mount = target.mount_point.trim_end_matches(['\\', '/']);
        format!("{}\\XAXiX_Workspace", clean_mount)
    } else {
        "C:\\XAXiX_Workspace".to_string()
    };

    (path, false)
}

pub fn detect_hardware() -> SystemSpecs {
    let mut sys = System::new_all();
    sys.refresh_all();

    let cpu_brand = sys
        .cpus()
        .first()
        .map(|c| c.brand().to_string())
        .unwrap_or_else(|| "Unknown CPU".to_string());
    let cpu_cores = sys.cpus().len();

    let total_ram_gb = sys.total_memory() as f64 / (1024.0 * 1024.0 * 1024.0);
    let available_ram_gb = sys.available_memory() as f64 / (1024.0 * 1024.0 * 1024.0);

    let disks_obj = Disks::new_with_refreshed_list();
    let mut disks = Vec::new();

    for d in disks_obj.list() {
        let mount = d.mount_point().to_string_lossy().to_string();
        let total_gb = d.total_space() as f64 / (1024.0 * 1024.0 * 1024.0);
        let avail_gb = d.available_space() as f64 / (1024.0 * 1024.0 * 1024.0);
        let drive_type = detect_drive_type(&mount);

        disks.push(DiskInfo {
            name: d.name().to_string_lossy().to_string(),
            mount_point: mount,
            total_space_gb: (total_gb * 100.0).round() / 100.0,
            available_space_gb: (avail_gb * 100.0).round() / 100.0,
            is_removable: d.is_removable(),
            file_system: d.file_system().to_string_lossy().to_string(),
            drive_type,
        });
    }

    let all_gpus = detect_gpus();

    // Select primary GPU: prefer NVIDIA with high VRAM, then AMD, or highest VRAM
    let primary_gpu = all_gpus
        .iter()
        .max_by(|a, b| {
            let score = |g: &GpuInfo| -> (i32, i64) {
                let vendor_score = if g.is_nvidia {
                    2
                } else if g.is_amd {
                    1
                } else {
                    0
                };
                let vram_mb = (g.vram_gb * 1024.0) as i64;
                (vendor_score, vram_mb)
            };
            score(a).cmp(&score(b))
        })
        .cloned()
        .unwrap_or_else(|| GpuInfo {
            name: "Auto-detected GPU".to_string(),
            vram_gb: 0.0,
            is_nvidia: false,
            is_amd: false,
            is_rtx_20_plus: false,
            supports_nvfp4: false,
            supports_sage_attention: false,
            vendor_id: 0,
            device_id: 0,
        });

    let (recommended_path, is_existing_workspace) = select_best_workspace_path(&disks);
    let preset = select_preset(&primary_gpu, total_ram_gb, cpu_cores);

    SystemSpecs {
        cpu_brand,
        cpu_cores,
        total_ram_gb: (total_ram_gb * 100.0).round() / 100.0,
        available_ram_gb: (available_ram_gb * 100.0).round() / 100.0,
        disks,
        gpu: primary_gpu,
        all_gpus,
        recommended_path,
        is_existing_workspace,
        preset,
    }
}

static LIVE_SYS_MONITOR: OnceLock<Mutex<System>> = OnceLock::new();

/// Parses a single CSV line from
/// `nvidia-smi --query-gpu=utilization.gpu,memory.used,memory.total,temperature.gpu,power.draw,power.limit --format=csv,noheader,nounits`
/// Returns `(gpu_util_percent, vram_used_gb, vram_total_gb, temp_c, power_w, power_limit_w)`
pub fn parse_nvidia_smi_csv(
    output: &str,
) -> Option<(f32, f64, f64, f32, Option<f32>, Option<f32>)> {
    let first_line = output.lines().find(|l| !l.trim().is_empty())?;
    let parts: Vec<&str> = first_line.split(',').map(|s| s.trim()).collect();
    if parts.len() < 4 {
        return None;
    }

    let gpu_util = parts[0].parse::<f32>().ok()?;
    let mem_used_mib = parts[1].parse::<f64>().ok()?;
    let mem_total_mib = parts[2].parse::<f64>().ok()?;
    let temp_c = parts[3].parse::<f32>().ok()?;
    let power_w = parts
        .get(4)
        .and_then(|s| s.parse::<f32>().ok())
        .filter(|v| v.is_finite() && *v >= 0.0 && *v < 2000.0);
    let power_limit_w = parts
        .get(5)
        .and_then(|s| s.parse::<f32>().ok())
        .filter(|v| v.is_finite() && *v > 0.0 && *v < 2000.0);

    let vram_used_gb = (mem_used_mib / 1024.0 * 100.0).round() / 100.0;
    let vram_total_gb = (mem_total_mib / 1024.0 * 100.0).round() / 100.0;

    Some((gpu_util, vram_used_gb, vram_total_gb, temp_c, power_w, power_limit_w))
}

fn query_nvidia_smi_live() -> Option<(f32, f64, f64, f32, Option<f32>, Option<f32>)> {
    let mut cmd = std::process::Command::new("nvidia-smi");
    cmd.args([
        "--query-gpu=utilization.gpu,memory.used,memory.total,temperature.gpu,power.draw,power.limit",
        "--format=csv,noheader,nounits",
    ]);
    crate::process_manager::configure_hidden_command(&mut cmd);

    let output = cmd.output().ok()?;
    if !output.status.success() {
        return None;
    }

    let stdout = String::from_utf8_lossy(&output.stdout);
    parse_nvidia_smi_csv(&stdout)
}

#[cfg(windows)]
fn query_dxgi_vram_live() -> Option<(f64, f64, u32, i32, bool)> {
    use windows::core::Interface;
    use windows::Win32::Graphics::Dxgi::{
        CreateDXGIFactory1, IDXGIAdapter3, IDXGIFactory1, DXGI_ADAPTER_FLAG_SOFTWARE,
        DXGI_MEMORY_SEGMENT_GROUP_LOCAL, DXGI_QUERY_VIDEO_MEMORY_INFO,
    };

    let factory: IDXGIFactory1 = unsafe { CreateDXGIFactory1() }.ok()?;
    let mut best_mem = 0u64;
    let mut best_result: Option<(f64, f64, u32, i32, bool)> = None;

    let mut i = 0;
    while let Ok(adapter) = unsafe { factory.EnumAdapters1(i) } {
        i += 1;
        let desc = match unsafe { adapter.GetDesc1() } {
            Ok(d) => d,
            Err(_) => continue,
        };
        if (desc.Flags & DXGI_ADAPTER_FLAG_SOFTWARE.0 as u32) != 0 {
            continue;
        }
        let dedicated = desc.DedicatedVideoMemory as u64;
        if dedicated == 0 || dedicated < best_mem {
            continue;
        }
        let adapter3: IDXGIAdapter3 = match adapter.cast() {
            Ok(a) => a,
            Err(_) => continue,
        };
        let mut mem_info = DXGI_QUERY_VIDEO_MEMORY_INFO::default();
        if unsafe {
            adapter3.QueryVideoMemoryInfo(0, DXGI_MEMORY_SEGMENT_GROUP_LOCAL, &mut mem_info)
        }
        .is_err()
        {
            continue;
        }
        best_mem = dedicated;
        let used_gb =
            (mem_info.CurrentUsage as f64 / (1024.0 * 1024.0 * 1024.0) * 100.0).round() / 100.0;
        let total_gb =
            (dedicated as f64 / (1024.0 * 1024.0 * 1024.0) * 100.0).round() / 100.0;
        let name_lower = String::from_utf16_lossy(&desc.Description).to_lowercase();
        let is_amd =
            desc.VendorId == 0x1002 || name_lower.contains("amd") || name_lower.contains("radeon");
        best_result = Some((
            used_gb,
            total_gb,
            desc.AdapterLuid.LowPart,
            desc.AdapterLuid.HighPart,
            is_amd,
        ));
    }

    best_result
}

#[cfg(windows)]
struct PdhGpuMonitor {
    query: isize,
    util_counter: isize,
    mem_counter: isize,
}

#[cfg(windows)]
static PDH_GPU_MONITOR: OnceLock<Mutex<Option<PdhGpuMonitor>>> = OnceLock::new();

#[cfg(windows)]
unsafe fn read_pdh_counter_array(
    counter: windows::Win32::System::Performance::PDH_HCOUNTER,
) -> Option<Vec<(String, f64)>> {
    use windows::Win32::System::Performance::{
        PdhGetFormattedCounterArrayW, PDH_FMT_COUNTERVALUE_ITEM_W, PDH_FMT_DOUBLE,
    };

    let mut buf_size = 0u32;
    let mut item_count = 0u32;
    let status = PdhGetFormattedCounterArrayW(
        counter,
        PDH_FMT_DOUBLE,
        &mut buf_size,
        &mut item_count,
        None,
    );
    // PDH_MORE_DATA = 0x800007D2
    if status != 0x800007D2u32 || buf_size == 0 || item_count == 0 {
        return None;
    }

    let elem_size = std::mem::size_of::<PDH_FMT_COUNTERVALUE_ITEM_W>();
    let cap = (buf_size as usize + elem_size - 1) / elem_size;
    let mut buffer = vec![PDH_FMT_COUNTERVALUE_ITEM_W::default(); cap];
    if PdhGetFormattedCounterArrayW(
        counter,
        PDH_FMT_DOUBLE,
        &mut buf_size,
        &mut item_count,
        Some(buffer.as_mut_ptr()),
    ) != 0
    {
        return None;
    }

    let mut out = Vec::with_capacity(item_count as usize);
    for item in buffer.iter().take(item_count as usize) {
        if item.szName.is_null() {
            continue;
        }
        let name = item.szName.to_string().unwrap_or_default().to_lowercase();
        let val = item.FmtValue.Anonymous.doubleValue;
        if val.is_finite() {
            out.push((name, val));
        }
    }
    Some(out)
}

#[cfg(windows)]
fn query_pdh_gpu_stats(luid_low: u32, luid_high: i32) -> (Option<f32>, Option<f64>) {
    use windows::core::PCWSTR;
    use windows::Win32::System::Performance::{
        PdhAddEnglishCounterW, PdhCollectQueryData, PdhOpenQueryW, PDH_HCOUNTER, PDH_HQUERY,
    };

    let monitor_mutex = PDH_GPU_MONITOR.get_or_init(|| {
        let mut query = PDH_HQUERY::default();
        if unsafe { PdhOpenQueryW(PCWSTR::null(), 0, &mut query) } != 0 {
            return Mutex::new(None);
        }
        let util_path: Vec<u16> = "\\GPU Engine(*)\\Utilization Percentage\0"
            .encode_utf16()
            .collect();
        let mut util_counter = PDH_HCOUNTER::default();
        if unsafe { PdhAddEnglishCounterW(query, PCWSTR(util_path.as_ptr()), 0, &mut util_counter) }
            != 0
        {
            return Mutex::new(None);
        }

        let mem_path: Vec<u16> = "\\GPU Adapter Memory(*)\\Dedicated Usage\0"
            .encode_utf16()
            .collect();
        let mut mem_counter = PDH_HCOUNTER::default();
        let mem_ok =
            unsafe { PdhAddEnglishCounterW(query, PCWSTR(mem_path.as_ptr()), 0, &mut mem_counter) }
                == 0;

        // First sample establishes baseline for rate counters
        let _ = unsafe { PdhCollectQueryData(query) };
        Mutex::new(Some(PdhGpuMonitor {
            query: query.0 as isize,
            util_counter: util_counter.0 as isize,
            mem_counter: if mem_ok { mem_counter.0 as isize } else { 0 },
        }))
    });

    let Ok(guard) = monitor_mutex.lock() else {
        return (None, None);
    };
    let Some(mon) = guard.as_ref() else {
        return (None, None);
    };
    let query = PDH_HQUERY(mon.query as *mut _);
    let util_counter = PDH_HCOUNTER(mon.util_counter as *mut _);

    if unsafe { PdhCollectQueryData(query) } != 0 {
        return (None, None);
    }

    let luid_needle = format!("luid_0x{:08x}_0x{:08x}", luid_high as u32, luid_low);

    let util = unsafe { read_pdh_counter_array(util_counter) }.map(|items| {
        let mut engine_totals: std::collections::HashMap<String, f64> =
            std::collections::HashMap::new();
        for (name, val) in items {
            if !name.contains(&luid_needle) || val <= 0.0 {
                continue;
            }
            let eng = name
                .split("engtype_")
                .nth(1)
                .unwrap_or("other")
                .to_string();
            *engine_totals.entry(eng).or_insert(0.0) += val;
        }
        engine_totals
            .values()
            .copied()
            .fold(0.0f64, f64::max)
            .clamp(0.0, 100.0) as f32
    });

    let vram_used_gb = if mon.mem_counter != 0 {
        let mem_counter = PDH_HCOUNTER(mon.mem_counter as *mut _);
        unsafe { read_pdh_counter_array(mem_counter) }.and_then(|items| {
            let mut max_bytes = 0.0f64;
            let mut matched = false;
            for (name, val) in items {
                if name.contains(&luid_needle) && val >= 0.0 {
                    matched = true;
                    if val > max_bytes {
                        max_bytes = val;
                    }
                }
            }
            if matched {
                Some((max_bytes / (1024.0 * 1024.0 * 1024.0) * 100.0).round() / 100.0)
            } else {
                None
            }
        })
    } else {
        None
    };

    (util, vram_used_gb)
}

#[cfg(windows)]
#[allow(dead_code)]
fn query_pdh_gpu_utilization(luid_low: u32, luid_high: i32) -> Option<f32> {
    query_pdh_gpu_stats(luid_low, luid_high).0
}

#[cfg(windows)]
fn query_amd_adl_live() -> (Option<f32>, Option<f32>, Option<f32>) {
    use std::ffi::c_void;
    use windows::core::{PCSTR, PCWSTR};
    use windows::Win32::System::LibraryLoader::{GetProcAddress, LoadLibraryW};

    #[repr(C)]
    #[allow(non_snake_case)]
    struct ADLTemperature {
        iSize: i32,
        iTemperature: i32,
    }

    #[repr(C)]
    #[allow(non_snake_case)]
    struct ADLPMActivity {
        iSize: i32,
        iEngineClock: i32,
        iMemoryClock: i32,
        iVddc: i32,
        iActivityPercent: i32,
        iCurrentPerformanceLevel: i32,
        iCurrentBusSpeed: i32,
        iCurrentBusLanes: i32,
        iMaximumBusLanes: i32,
        iReserved: i32,
    }

    unsafe extern "system" fn adl_malloc(size: i32) -> *mut c_void {
        if size <= 0 {
            return std::ptr::null_mut();
        }
        let layout = match std::alloc::Layout::from_size_align(size as usize, 8) {
            Ok(l) => l,
            Err(_) => return std::ptr::null_mut(),
        };
        std::alloc::alloc_zeroed(layout) as *mut c_void
    }

    static ADL_AVAILABLE: OnceLock<bool> = OnceLock::new();
    if let Some(&false) = ADL_AVAILABLE.get() {
        return (None, None, None);
    }

    let dll_name: Vec<u16> = "atiadlxx.dll\0".encode_utf16().collect();
    let module = match unsafe { LoadLibraryW(PCWSTR(dll_name.as_ptr())) } {
        Ok(m) => m,
        Err(_) => {
            let _ = ADL_AVAILABLE.set(false);
            return (None, None, None);
        }
    };
    let _ = ADL_AVAILABLE.set(true);

    let mut found_temp: Option<f32> = None;
    let mut found_util: Option<f32> = None;
    let mut found_power: Option<f32> = None;

    // 1. Try modern ADL2 API (PMLogData + OverdriveN) — required for RDNA1/2/3/4 (RX 5000/6000/7000/9000)
    #[repr(C)]
    #[derive(Clone, Copy)]
    struct ADLSingleSensorData {
        supported: i32,
        value: i32,
    }

    #[repr(C)]
    struct ADLPMLogDataOutput {
        size: i32,
        sensors: [ADLSingleSensorData; 256],
    }

    type FnAdl2MainCreate =
        unsafe extern "C" fn(unsafe extern "system" fn(i32) -> *mut c_void, i32, *mut *mut c_void) -> i32;
    type FnAdl2MainDestroy = unsafe extern "C" fn(*mut c_void) -> i32;
    type FnAdl2NumAdapters = unsafe extern "C" fn(*mut c_void, *mut i32) -> i32;
    type FnAdl2PMLogGet =
        unsafe extern "C" fn(*mut c_void, i32, *mut ADLPMLogDataOutput) -> i32;
    type FnAdl2OdnTempGet = unsafe extern "C" fn(*mut c_void, i32, i32, *mut i32) -> i32;

    let adl2_create: Option<FnAdl2MainCreate> = unsafe {
        GetProcAddress(module, PCSTR(b"ADL2_Main_Control_Create\0".as_ptr()))
            .map(|f| std::mem::transmute(f))
    };
    let adl2_destroy: Option<FnAdl2MainDestroy> = unsafe {
        GetProcAddress(module, PCSTR(b"ADL2_Main_Control_Destroy\0".as_ptr()))
            .map(|f| std::mem::transmute(f))
    };
    let adl2_num_adapters: Option<FnAdl2NumAdapters> = unsafe {
        GetProcAddress(module, PCSTR(b"ADL2_Adapter_NumberOfAdapters_Get\0".as_ptr()))
            .map(|f| std::mem::transmute(f))
    };
    let adl2_pmlog_get: Option<FnAdl2PMLogGet> = unsafe {
        GetProcAddress(module, PCSTR(b"ADL2_New_QueryPMLogData_Get\0".as_ptr()))
            .map(|f| std::mem::transmute(f))
    };
    let adl2_odn_temp: Option<FnAdl2OdnTempGet> = unsafe {
        GetProcAddress(module, PCSTR(b"ADL2_OverdriveN_Temperature_Get\0".as_ptr()))
            .map(|f| std::mem::transmute(f))
    };

    if let Some(create2) = adl2_create {
        let mut ctx: *mut c_void = std::ptr::null_mut();
        if unsafe { create2(adl_malloc, 1, &mut ctx) } == 0 && !ctx.is_null() {
            let mut count2 = 0i32;
            if let Some(f) = adl2_num_adapters {
                let _ = unsafe { f(ctx, &mut count2) };
            }
            let max_idx2 = count2.clamp(1, 64);
            for idx in 0..max_idx2 {
                if let Some(pmlog) = adl2_pmlog_get {
                    let mut out = ADLPMLogDataOutput {
                        size: std::mem::size_of::<ADLPMLogDataOutput>() as i32,
                        sensors: [ADLSingleSensorData { supported: 0, value: 0 }; 256],
                    };
                    if unsafe { pmlog(ctx, idx, &mut out) } == 0 {
                        // Sensor 8 = PMLOG_TEMPERATURE_EDGE (°C), 16 = PMLOG_TEMPERATURE_HOTSPOT (°C)
                        if found_temp.is_none() {
                            for &s_idx in &[8usize, 16usize] {
                                let s = out.sensors[s_idx];
                                if s.supported != 0 && s.value > 10 && s.value < 130 {
                                    found_temp = Some(s.value as f32);
                                    break;
                                }
                            }
                        }
                        // Sensor 73 = PMLOG_BOARD_POWER (W, TBP), 23 = PMLOG_ASIC_POWER (W, fallback)
                        if found_power.is_none() {
                            for &s_idx in &[73usize, 23usize] {
                                let s = out.sensors[s_idx];
                                if s.supported != 0 && s.value > 0 && s.value < 1500 {
                                    found_power = Some(s.value as f32);
                                    break;
                                }
                            }
                        }
                    }
                }
                if found_temp.is_none() {
                    if let Some(odn) = adl2_odn_temp {
                        let mut milli_c = 0i32;
                        // 1 = ODN_TEMPERATURE_EDGE (milli-Celsius)
                        if unsafe { odn(ctx, idx, 1, &mut milli_c) } == 0 && milli_c > 0 {
                            let c = (milli_c as f32) / 1000.0;
                            if c > 10.0 && c < 130.0 {
                                found_temp = Some(c);
                            }
                        }
                    }
                }
                if found_temp.is_some() && found_power.is_some() {
                    break;
                }
            }
            if let Some(destroy2) = adl2_destroy {
                let _ = unsafe { destroy2(ctx) };
            }
        }
    }

    if found_temp.is_some() && found_util.is_some() {
        return (found_util, found_temp, found_power);
    }

    // 2. Fallback to legacy Overdrive5 API
    type FnMainCreate = unsafe extern "C" fn(unsafe extern "system" fn(i32) -> *mut c_void, i32) -> i32;
    type FnMainDestroy = unsafe extern "C" fn() -> i32;
    type FnNumAdapters = unsafe extern "C" fn(*mut i32) -> i32;
    type FnOverdrive5Temp = unsafe extern "C" fn(i32, i32, *mut ADLTemperature) -> i32;
    type FnOverdrive5Activity = unsafe extern "C" fn(i32, *mut ADLPMActivity) -> i32;

    let main_create: FnMainCreate = match unsafe {
        GetProcAddress(module, PCSTR(b"ADL_Main_Control_Create\0".as_ptr()))
    } {
        Some(f) => unsafe { std::mem::transmute(f) },
        None => return (found_util, found_temp, found_power),
    };
    let main_destroy: Option<FnMainDestroy> = unsafe {
        GetProcAddress(module, PCSTR(b"ADL_Main_Control_Destroy\0".as_ptr()))
            .map(|f| std::mem::transmute(f))
    };
    let num_adapters_fn: Option<FnNumAdapters> = unsafe {
        GetProcAddress(module, PCSTR(b"ADL_Adapter_NumberOfAdapters_Get\0".as_ptr()))
            .map(|f| std::mem::transmute(f))
    };
    let temp_fn: Option<FnOverdrive5Temp> = unsafe {
        GetProcAddress(module, PCSTR(b"ADL_Overdrive5_Temperature_Get\0".as_ptr()))
            .map(|f| std::mem::transmute(f))
    };
    let activity_fn: Option<FnOverdrive5Activity> = unsafe {
        GetProcAddress(module, PCSTR(b"ADL_Overdrive5_CurrentActivity_Get\0".as_ptr()))
            .map(|f| std::mem::transmute(f))
    };

    if unsafe { main_create(adl_malloc, 1) } != 0 {
        return (found_util, found_temp, found_power);
    }

    let mut count = 0i32;
    if let Some(f) = num_adapters_fn {
        let _ = unsafe { f(&mut count) };
    }
    let max_idx = count.clamp(1, 64);

    for idx in 0..max_idx {
        if found_temp.is_none() {
            if let Some(f) = temp_fn {
                let mut t = ADLTemperature {
                    iSize: std::mem::size_of::<ADLTemperature>() as i32,
                    iTemperature: 0,
                };
                if unsafe { f(idx, 0, &mut t) } == 0 && t.iTemperature > 0 {
                    let c = (t.iTemperature as f32) / 1000.0;
                    if c > 10.0 && c < 130.0 {
                        found_temp = Some(c);
                    }
                }
            }
        }
        if found_util.is_none() {
            if let Some(f) = activity_fn {
                let mut act = ADLPMActivity {
                    iSize: std::mem::size_of::<ADLPMActivity>() as i32,
                    iEngineClock: 0,
                    iMemoryClock: 0,
                    iVddc: 0,
                    iActivityPercent: 0,
                    iCurrentPerformanceLevel: 0,
                    iCurrentBusSpeed: 0,
                    iCurrentBusLanes: 0,
                    iMaximumBusLanes: 0,
                    iReserved: 0,
                };
                if unsafe { f(idx, &mut act) } == 0
                    && act.iActivityPercent >= 0
                    && act.iActivityPercent <= 100
                {
                    found_util = Some(act.iActivityPercent as f32);
                }
            }
        }
        if found_temp.is_some() && found_util.is_some() {
            break;
        }
    }

    if let Some(f) = main_destroy {
        let _ = unsafe { f() };
    }
    (found_util, found_temp, found_power)
}

pub fn get_live_hardware_stats() -> LiveHardwareStats {
    let sys_mutex = LIVE_SYS_MONITOR.get_or_init(|| {
        let mut s = System::new();
        s.refresh_cpu_usage();
        s.refresh_memory();
        Mutex::new(s)
    });

    let (cpu_usage_percent, ram_used_gb, ram_total_gb, ram_usage_percent) =
        if let Ok(mut sys) = sys_mutex.lock() {
            sys.refresh_cpu_usage();
            sys.refresh_memory();
            let cpu = sys.global_cpu_usage().clamp(0.0, 100.0);
            let total_bytes = sys.total_memory() as f64;
            let used_bytes = sys.used_memory() as f64;
            let total_gb = (total_bytes / (1024.0 * 1024.0 * 1024.0) * 10.0).round() / 10.0;
            let used_gb = (used_bytes / (1024.0 * 1024.0 * 1024.0) * 10.0).round() / 10.0;
            let ram_pct = if total_bytes > 0.0 {
                ((used_bytes / total_bytes) * 100.0).clamp(0.0, 100.0) as f32
            } else {
                0.0
            };
            (cpu.round(), used_gb, total_gb, ram_pct.round())
        } else {
            (0.0, 0.0, 0.0, 0.0)
        };

    let (
        gpu_usage_percent,
        vram_used_gb,
        vram_total_gb,
        vram_usage_percent,
        gpu_temp_c,
        gpu_power_w,
        gpu_power_limit_w,
    ) = if let Some((gpu_util, vram_used, vram_total, temp, power_w, power_limit_w)) =
        query_nvidia_smi_live()
    {
        let vram_pct = if vram_total > 0.0 {
            ((vram_used / vram_total) * 100.0).clamp(0.0, 100.0) as f32
        } else {
            0.0
        };
        (
            Some(gpu_util.round()),
            Some(vram_used),
            Some(vram_total),
            Some(vram_pct.round()),
            Some(temp.round()),
            power_w.map(|w| w.round()),
            power_limit_w.map(|w| w.round()),
        )
    } else {
        #[cfg(windows)]
        {
            if let Some((dxgi_vram_used, vram_total, luid_low, luid_high, is_amd)) =
                query_dxgi_vram_live()
            {
                let (pdh_util, pdh_vram_used) = query_pdh_gpu_stats(luid_low, luid_high);
                let vram_used = pdh_vram_used.unwrap_or(dxgi_vram_used);
                let vram_pct = if vram_total > 0.0 {
                    ((vram_used / vram_total) * 100.0).clamp(0.0, 100.0) as f32
                } else {
                    0.0
                };
                let (adl_util, adl_temp, adl_power) = if is_amd {
                    query_amd_adl_live()
                } else {
                    (None, None, None)
                };
                let gpu_util = pdh_util.or(adl_util).map(|v| v.round());
                (
                    gpu_util,
                    Some(vram_used),
                    Some(vram_total),
                    Some(vram_pct.round()),
                    adl_temp.map(|t| t.round()),
                    adl_power.map(|w| w.round()),
                    None,
                )
            } else {
                (None, None, None, None, None, None, None)
            }
        }
        #[cfg(not(windows))]
        {
            (None, None, None, None, None, None, None)
        }
    };

    LiveHardwareStats {
        cpu_usage_percent,
        ram_used_gb,
        ram_total_gb,
        ram_usage_percent,
        gpu_usage_percent,
        vram_used_gb,
        vram_total_gb,
        vram_usage_percent,
        gpu_temp_c,
        gpu_power_w,
        gpu_power_limit_w,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_detect_hardware_real() {
        let specs = detect_hardware();
        println!("CPU: {} ({} cores)", specs.cpu_brand, specs.cpu_cores);
        println!("RAM: {:.2} GB total, {:.2} GB avail", specs.total_ram_gb, specs.available_ram_gb);
        println!("GPU: {} ({:.2} GB, vendor=0x{:X})", specs.gpu.name, specs.gpu.vram_gb, specs.gpu.vendor_id);
        println!("Supports NVFP4: {}, RTX 20+: {}", specs.gpu.supports_nvfp4, specs.gpu.is_rtx_20_plus);
        println!("Preset: {} ({})", specs.preset.name, specs.preset.backend);
        println!("Recommended path: {}", specs.recommended_path);
        for d in &specs.disks {
            println!("Disk: {} ({}) - {:.2} GB free / {:.2} GB total - Type: {:?}", d.mount_point, d.name, d.available_space_gb, d.total_space_gb, d.drive_type);
        }

        assert!(specs.cpu_cores > 0);
        assert!(specs.total_ram_gb > 0.0);
        assert!(!specs.disks.is_empty());
        assert!(!specs.recommended_path.is_empty());
    }

    #[test]
    fn test_select_best_workspace_prioritizes_existing_folder() {
        let test_id = std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .unwrap()
            .as_nanos();
        let temp_dir = std::env::temp_dir().join(format!("xaxix_ws_test_{}", test_id));
        let existing_ws = temp_dir.join("XAXiX_Workspace");
        std::fs::create_dir_all(existing_ws.join("comfyui")).unwrap();
        std::fs::create_dir_all(existing_ws.join("models")).unwrap();

        let disk_with_ws = DiskInfo {
            name: "DiskWithWorkspace".to_string(),
            mount_point: temp_dir.to_string_lossy().to_string(),
            total_space_gb: 500.0,
            available_space_gb: 50.0, // Low free space
            is_removable: false,
            file_system: "NTFS".to_string(),
            drive_type: DriveType::Hdd, // Even on slower HDD
        };

        let empty_huge_disk = DiskInfo {
            name: "HugeEmptyDisk".to_string(),
            mount_point: "Z:\\NonExistentFakeMount".to_string(),
            total_space_gb: 4000.0,
            available_space_gb: 3000.0, // Massive free space
            is_removable: false,
            file_system: "NTFS".to_string(),
            drive_type: DriveType::Nvme, // Fast NVMe
        };

        let (chosen_path, is_existing) = select_best_workspace_path(&[empty_huge_disk, disk_with_ws]);
        assert!(is_existing, "Must detect existing workspace");
        assert!(chosen_path.contains("XAXiX_Workspace"), "Must point to XAXiX_Workspace");
        assert_eq!(chosen_path, format!("{}\\XAXiX_Workspace", temp_dir.to_string_lossy().trim_end_matches(['\\', '/'])));

        let _ = std::fs::remove_dir_all(&temp_dir);
    }

    #[test]
    fn test_select_best_workspace_fallback_when_none_exists() {
        let disk_a = DiskInfo {
            name: "DriveA".to_string(),
            mount_point: "Y:\\FakeY".to_string(),
            total_space_gb: 500.0,
            available_space_gb: 100.0,
            is_removable: false,
            file_system: "NTFS".to_string(),
            drive_type: DriveType::SataSsd,
        };

        let disk_b = DiskInfo {
            name: "DriveB".to_string(),
            mount_point: "X:\\FakeX".to_string(),
            total_space_gb: 1000.0,
            available_space_gb: 800.0,
            is_removable: false,
            file_system: "NTFS".to_string(),
            drive_type: DriveType::Nvme, // Faster + more space
        };

        let (chosen_path, is_existing) = select_best_workspace_path(&[disk_a, disk_b]);
        assert!(!is_existing, "Should report is_existing = false when no folder exists");
        assert_eq!(chosen_path, "X:\\FakeX\\XAXiX_Workspace");
    }

    #[test]
    fn test_parse_nvidia_smi_csv_valid() {
        let sample = "12, 10880, 16303, 34\n";
        let parsed = parse_nvidia_smi_csv(sample).expect("Should parse valid nvidia-smi output");
        assert_eq!(parsed.0, 12.0);
        assert!((parsed.1 - 10.63).abs() < 0.05);
        assert!((parsed.2 - 15.92).abs() < 0.05);
        assert_eq!(parsed.3, 34.0);
        assert_eq!(parsed.4, None);
        assert_eq!(parsed.5, None);

        let sample_with_power = "97, 14950, 16303, 77, 182.45, 220.00\n";
        let p2 = parse_nvidia_smi_csv(sample_with_power).expect("Should parse 6-col nvidia-smi");
        assert_eq!(p2.4, Some(182.45));
        assert_eq!(p2.5, Some(220.0));

        let sample_na_power = "50, 4096, 8192, 60, [N/A], [N/A]\n";
        let p3 = parse_nvidia_smi_csv(sample_na_power).expect("Should handle N/A power");
        assert_eq!(p3.4, None);
        assert_eq!(p3.5, None);
    }

    #[test]
    fn test_parse_nvidia_smi_csv_invalid() {
        assert!(parse_nvidia_smi_csv("").is_none());
        assert!(parse_nvidia_smi_csv("N/A, N/A, N/A, N/A").is_none());
        assert!(parse_nvidia_smi_csv("10, 20").is_none());
    }

    #[test]
    fn test_get_live_hardware_stats_returns_valid_ram() {
        let stats = get_live_hardware_stats();
        assert!(stats.ram_total_gb > 0.0);
        assert!(stats.ram_usage_percent >= 0.0 && stats.ram_usage_percent <= 100.0);
        assert!(stats.cpu_usage_percent >= 0.0 && stats.cpu_usage_percent <= 100.0);
    }

    #[cfg(windows)]
    #[test]
    fn test_dxgi_vram_live_and_pdh_query() {
        if let Some((used, total, luid_low, luid_high, _is_amd)) = query_dxgi_vram_live() {
            assert!(total > 0.0);
            assert!(used >= 0.0);
            let _ = query_pdh_gpu_utilization(luid_low, luid_high);
        }
    }

    #[test]
    fn test_select_preset_flux2_klein_9b_matrix() {
        let mk_gpu = |vram_gb: f64, is_nvidia: bool, is_amd: bool, supports_nvfp4: bool| GpuInfo {
            name: "Test GPU".to_string(),
            vram_gb,
            is_nvidia,
            is_amd,
            is_rtx_20_plus: is_nvidia,
            supports_nvfp4,
            supports_sage_attention: is_nvidia,
            vendor_id: if is_nvidia { 0x10DE } else { 0x1002 },
            device_id: 1,
        };

        let p8 = select_preset(&mk_gpu(8.0, true, false, false), 32.0, 12);
        assert_eq!(p8.flux2_unet, "flux-2-klein-9b-Q4_K_M.gguf");
        assert_eq!(p8.flux2_clip, "flux2-klein-9b-uncensored-text-encoder-q5_k_m.gguf");
        assert_eq!(p8.flux2_vae, "flux2-vae.safetensors");
        assert_eq!(p8.flux2_snofs_lora, "klein_snofs_v1_4.safetensors");
        assert_eq!(p8.llm_model, LLM_QWEN35_9B_Q4_MODEL);
        assert_eq!(p8.llm_mmproj, LLM_QWEN35_9B_MMPROJ);
        assert_eq!(p8.qwen21_unet, "qwen-image-2.1-step90000-INT8-ConvRot-comfy.safetensors");
        assert_eq!(p8.qwen21_clip, "qwen3vl_8b_w4a8.safetensors");
        assert_eq!(p8.qwen21_vae, "qwen_image_2.1_vae_bf16.safetensors");
        assert_eq!(p8.qwen21_turbo_lora, "chatrlabs-omni-turbo-8step-fp32.safetensors");

        let p12 = select_preset(&mk_gpu(12.0, true, false, false), 32.0, 12);
        assert_eq!(p12.flux2_unet, "flux-2-klein-9b-Q6_K.gguf");
        assert_eq!(p12.llm_model, LLM_QWEN35_9B_Q4_MODEL);
        assert_eq!(p12.llm_mmproj, LLM_QWEN35_9B_MMPROJ);
        assert_eq!(p12.qwen21_clip, "qwen3vl_8b_int8_convrot.safetensors");

        let p16_low_ram = select_preset(&mk_gpu(15.67, true, false, true), 16.0, 12);
        assert_eq!(p16_low_ram.llm_model, LLM_QWEN35_9B_Q4_MODEL);
        assert_eq!(p16_low_ram.llm_mmproj, LLM_QWEN35_9B_MMPROJ);

        let p16 = select_preset(&mk_gpu(15.67, true, false, true), 31.9, 12);
        assert_eq!(p16.flux2_unet, "flux-2-klein-9b-Q8_0.gguf");
        assert_eq!(p16.llm_model, LLM_QWEN35_9B_Q4_MODEL);
        assert_eq!(p16.llm_mmproj, LLM_QWEN35_9B_MMPROJ);

        let p16_64 = select_preset(&mk_gpu(15.67, true, false, true), 64.0, 12);
        assert_eq!(p16_64.llm_model, LLM_QWEN35_35B_IQ4_MODEL);
        assert_eq!(p16_64.llm_mmproj, LLM_QWEN35_35B_MMPROJ);

        let p24 = select_preset(&mk_gpu(24.0, true, false, false), 64.0, 16);
        assert_eq!(p24.flux2_unet, "flux-2-klein-9b-Q8_0.gguf");
        assert_eq!(p24.llm_model, LLM_QWEN35_35B_Q4_MODEL);
        assert_eq!(p24.llm_mmproj, LLM_QWEN35_35B_MMPROJ);

        let p_amd_8 = select_preset(&mk_gpu(8.0, false, true, false), 32.0, 12);
        assert_eq!(p_amd_8.flux2_unet, "flux-2-klein-9b-Q4_K_M.gguf");
        assert_eq!(p_amd_8.llm_model, LLM_QWEN35_9B_Q4_MODEL);

        let p_amd_16 = select_preset(&mk_gpu(16.0, false, true, false), 32.0, 12);
        assert_eq!(p_amd_16.flux2_unet, "flux-2-klein-9b-Q8_0.gguf");
        assert_eq!(p_amd_16.llm_model, LLM_QWEN35_9B_Q4_MODEL);
    }

    #[test]
    fn test_amd_16gb_and_12gb_presets_include_reserve_vram_and_lowvram() {
        let mk_gpu = |vram_gb: f64, is_nvidia: bool, is_amd: bool, supports_nvfp4: bool| GpuInfo {
            name: if is_amd { "AMD Radeon RX 9070".into() } else { "RTX 5060 Ti".into() },
            vram_gb,
            is_nvidia,
            is_amd,
            is_rtx_20_plus: is_nvidia,
            supports_nvfp4,
            supports_sage_attention: is_nvidia && supports_nvfp4,
            vendor_id: if is_nvidia { 0x10DE } else { 0x1002 },
            device_id: 1,
        };

        let p_amd_16 = select_preset(&mk_gpu(15.81, false, true, false), 32.0, 12);
        assert_eq!(p_amd_16.id, "amd_directml_16gb");
        assert_eq!(p_amd_16.comfy_args, vec!["--reserve-vram", "3.0"]);

        let p_amd_24 = select_preset(&mk_gpu(24.0, false, true, false), 32.0, 12);
        assert_eq!(p_amd_24.id, "amd_directml_16gb");
        assert_eq!(p_amd_24.comfy_args, vec!["--reserve-vram", "2.5"]);

        let p_amd_12 = select_preset(&mk_gpu(12.0, false, true, false), 32.0, 12);
        assert_eq!(p_amd_12.id, "amd_directml_8_12gb");
        assert_eq!(p_amd_12.comfy_args, vec!["--lowvram", "--reserve-vram", "2.0"]);

        let p_nv_16 = select_preset(&mk_gpu(15.81, true, false, true), 32.0, 12);
        assert!(p_nv_16.comfy_args.is_empty());
    }
}

