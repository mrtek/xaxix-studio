export type DriveType = "NVMe SSD" | "SATA SSD" | "HDD" | "Unknown";

export interface DiskInfo {
  name: string;
  mount_point: string;
  total_space_gb: number;
  available_space_gb: number;
  is_removable: boolean;
  file_system: string;
  drive_type: DriveType;
}

export interface GpuInfo {
  name: string;
  vram_gb: number;
  is_nvidia: boolean;
  is_amd: boolean;
  is_rtx_20_plus: boolean;
  supports_nvfp4: boolean;
  supports_sage_attention?: boolean;
  vendor_id: number;
  device_id: number;
}

export interface HardwarePreset {
  id: string;
  name: string;
  backend: string;
  flux2_unet: string;
  qwen21_unet?: string;
  qwen21_clip?: string;
  qwen21_vae?: string;
  qwen21_turbo_lora?: string;
  ideogram46_unet?: string;
  seedvr2_unet?: string;
  flux2_clip: string;
  flux2_vae: string;
  flux2_snofs_lora: string;
  minimax_h3_quant: string;
  minimax_h3_text_encoder: string;
  comfy_args: string[];
  description: string;
}

export interface SystemSpecs {
  cpu_brand: string;
  cpu_cores: number;
  total_ram_gb: number;
  available_ram_gb: number;
  disks: DiskInfo[];
  gpu: GpuInfo;
  all_gpus: VecGpuInfo;
  recommended_path: string;
  is_existing_workspace?: boolean;
  preset: HardwarePreset;
}

export type VecGpuInfo = GpuInfo[];

export interface LiveHardwareStats {
  cpu_usage_percent: number;
  ram_used_gb: number;
  ram_total_gb: number;
  ram_usage_percent: number;
  gpu_usage_percent: number | null;
  vram_used_gb: number | null;
  vram_total_gb: number | null;
  vram_usage_percent: number | null;
  gpu_temp_c: number | null;
  gpu_power_w?: number | null;
  gpu_power_limit_w?: number | null;
}

export interface FreeMemoryResult {
  comfy_freed: boolean;
  llama_stopped: boolean;
  message: string;
}
