//! Chọn kiểu vẽ wgpu lúc mở cửa sổ.

/// Kiểu vẽ wgpu được dò lúc mở app. Windows: chỉ DirectX 12 (+ OpenGL dự phòng), **không dò Vulkan** — driver
/// Vulkan Intel cũ (`igvk64.dll` 31.0.101.x) crash cả tiến trình (0xC0000005) ngay khi wgpu liệt kê adapter,
/// không bắt được như lỗi thường. Biến môi trường `WGPU_BACKEND` (vd `vulkan`, `gl`) vẫn ghi đè để chẩn đoán.
pub(super) fn backend_wgpu(windows: bool, bien_moi_truong: Option<&str>) -> eframe::wgpu::Backends {
    use eframe::wgpu::Backends;
    match bien_moi_truong.map(str::trim).filter(|s| !s.is_empty()) {
        Some(ds) => Backends::from_comma_list(ds),
        None if windows => Backends::DX12 | Backends::GL,
        None => Backends::PRIMARY | Backends::GL,
    }
}

pub(super) fn cau_hinh_wgpu() -> eframe::egui_wgpu::WgpuConfiguration {
    let mut c = eframe::egui_wgpu::WgpuConfiguration::default();
    if let eframe::egui_wgpu::WgpuSetup::CreateNew(tao) = &mut c.wgpu_setup {
        tao.instance_descriptor.backends = backend_wgpu(cfg!(windows), std::env::var("WGPU_BACKEND").ok().as_deref());
    }
    c
}
