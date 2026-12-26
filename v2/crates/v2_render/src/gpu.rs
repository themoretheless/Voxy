use std::sync::Arc;

/// Thin wrapper over a vanilla `wgpu::Device` and `wgpu::Queue` (shared across Edit & Play).
#[derive(Clone, Debug)]
pub struct GpuContext {
    pub instance: wgpu::Instance,
    pub adapter: wgpu::Adapter,
    pub device: Arc<wgpu::Device>,
    pub queue: Arc<wgpu::Queue>,
    pub adapter_name: String,
}

impl GpuContext {
    pub fn new_headless() -> Result<Self, String> {
        Self::from_instance(new_instance(), None)
    }

    /// Creates the window surface together with a context able to present to it.
    /// Both must come from one `wgpu::Instance`, so callers never create an instance themselves.
    pub fn for_window(
        window: impl Into<wgpu::SurfaceTarget<'static>>,
    ) -> Result<(wgpu::Surface<'static>, Self), String> {
        let instance = new_instance();
        let surface = instance.create_surface(window).map_err(|e| e.to_string())?;
        let gpu = Self::from_instance(instance, Some(&surface))?;
        Ok((surface, gpu))
    }

    fn from_instance(
        instance: wgpu::Instance,
        compatible_surface: Option<&wgpu::Surface<'_>>,
    ) -> Result<Self, String> {
        let adapter = pollster::block_on(instance.request_adapter(&wgpu::RequestAdapterOptions {
            power_preference: wgpu::PowerPreference::HighPerformance,
            compatible_surface,
            ..Default::default()
        }))
        .map_err(|e| format!("failed to request GPU adapter: {e}"))?;
        let adapter_name = adapter.get_info().name;
        let (device, queue) =
            pollster::block_on(adapter.request_device(&wgpu::DeviceDescriptor::default()))
                .map_err(|e| format!("failed to request GPU device: {e}"))?;
        Ok(Self {
            instance,
            adapter,
            device: Arc::new(device),
            queue: Arc::new(queue),
            adapter_name,
        })
    }
}

fn new_instance() -> wgpu::Instance {
    wgpu::Instance::new(wgpu::InstanceDescriptor::new_without_display_handle())
}
