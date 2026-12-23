//! Headless wgpu renderer. Neither surfaces nor window event loops are used.
mod car;
mod clay;
mod director;
mod frame;
mod geometry;
mod gpu;
mod mannequin;
mod mesh;
mod terrain;

pub use director::{cast as cast_colors, cast_color_name};
pub use frame::Frame;
pub use gpu::{AdapterReport, Renderer};

const COLOR: wgpu::TextureFormat = wgpu::TextureFormat::Rgba8UnormSrgb;
const DEPTH: wgpu::TextureFormat = wgpu::TextureFormat::Depth32Float;

#[derive(Debug, thiserror::Error)]
pub enum RenderError {
    #[error("no headless adapter found (including software) for {0}")]
    NoAdapter(String),
    #[error("could not initialize a verified device: {0}")]
    Device(String),
    #[error("graphics operation failed: {0}")]
    Gpu(String),
    #[error("off-screen readback failed: {0}")]
    Readback(String),
    #[error("requested frame exceeds the adapter's {0} pixel texture limit")]
    TextureLimit(u32),
}

impl RenderError {
    pub fn code(&self) -> &'static str {
        match self {
            Self::NoAdapter(_) => "NO_ADAPTER",
            Self::Device(_) => "DEVICE_ERROR",
            Self::Gpu(_) => "GPU_ERROR",
            Self::Readback(_) => "READBACK_ERROR",
            Self::TextureLimit(_) => "TEXTURE_LIMIT",
        }
    }
}
