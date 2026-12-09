use wgpu::Adapter;

pub struct GpuInfo {
    pub name: String,
    pub backend: String,
    pub device_type: String,
}

impl GpuInfo {
    pub fn from_adapter(adapter: &Adapter) -> Self {
        let info = adapter.get_info();
        Self {
            name: info.name,
            backend: format!("{:?}", info.backend),
            device_type: format!("{:?}", info.device_type),
        }
    }

    pub fn log_summary(&self) {
        log::info!(
            "GPU Detectada: {} | Backend: {} | Tipo: {}",
            self.name,
            self.backend,
            self.device_type
        );
    }
}
