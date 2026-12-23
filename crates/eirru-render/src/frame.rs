use crate::{COLOR, RenderError, Renderer};
use std::{io::Write, sync::mpsc, time::Duration};

/// Packed, top-to-bottom RGBA8 in sRGB. The staging buffer padding is removed.
pub struct Frame {
    pub width: u32,
    pub height: u32,
    pub row_pitch_bytes: u32,
    pub samples: u32,
    pub rgba: Vec<u8>,
}

impl Frame {
    pub fn write_png(&self, out: impl Write) -> Result<(), png::EncodingError> {
        let mut encoder = png::Encoder::new(out, self.width, self.height);
        encoder.set_color(png::ColorType::Rgba);
        encoder.set_depth(png::BitDepth::Eight);
        encoder.set_source_srgb(png::SrgbRenderingIntent::Perceptual);
        encoder.set_compression(png::Compression::Balanced);
        let mut writer = encoder.write_header()?;
        writer.write_image_data(&self.rgba)?;
        writer.finish()
    }
}

fn pitch(width: u32) -> u32 {
    (width * 4).next_multiple_of(wgpu::COPY_BYTES_PER_ROW_ALIGNMENT)
}

fn unpack(data: &[u8], width: u32, height: u32) -> Result<Vec<u8>, RenderError> {
    let row = width as usize * 4;
    let stride = pitch(width) as usize;
    if data.len() != stride * height as usize {
        return Err(RenderError::Readback(
            "mapped buffer length mismatch".into(),
        ));
    }
    let mut pixels = Vec::with_capacity(row * height as usize);
    for line in data.chunks_exact(stride) {
        pixels.extend_from_slice(&line[..row]);
    }
    Ok(pixels)
}

impl Renderer {
    pub(crate) fn texture(
        &self,
        label: &str,
        width: u32,
        height: u32,
        samples: u32,
        format: wgpu::TextureFormat,
        extra: wgpu::TextureUsages,
    ) -> wgpu::Texture {
        self.device.create_texture(&wgpu::TextureDescriptor {
            label: Some(label),
            size: wgpu::Extent3d {
                width,
                height,
                depth_or_array_layers: 1,
            },
            mip_level_count: 1,
            sample_count: samples,
            dimension: wgpu::TextureDimension::D2,
            format,
            usage: wgpu::TextureUsages::RENDER_ATTACHMENT | extra,
            view_formats: &[],
            texture_binding_view_dimension: None,
        })
    }

    pub(crate) fn target(&self, width: u32, height: u32) -> wgpu::Texture {
        self.texture(
            "sRGB output",
            width,
            height,
            1,
            COLOR,
            wgpu::TextureUsages::COPY_SRC,
        )
    }

    pub(crate) fn readback(
        &self,
        mut encoder: wgpu::CommandEncoder,
        target: &wgpu::Texture,
        samples: u32,
    ) -> Result<Frame, RenderError> {
        let (width, height) = (target.width(), target.height());
        let row_pitch_bytes = pitch(width);
        let buffer = self.device.create_buffer(&wgpu::BufferDescriptor {
            label: Some("aligned RGBA readback"),
            size: u64::from(row_pitch_bytes) * u64::from(height),
            usage: wgpu::BufferUsages::COPY_DST | wgpu::BufferUsages::MAP_READ,
            mapped_at_creation: false,
        });
        encoder.copy_texture_to_buffer(
            target.as_image_copy(),
            wgpu::TexelCopyBufferInfo {
                buffer: &buffer,
                layout: wgpu::TexelCopyBufferLayout {
                    offset: 0,
                    bytes_per_row: Some(row_pitch_bytes),
                    rows_per_image: Some(height),
                },
            },
            target.size(),
        );
        let submission = self
            .queue
            .submit([encoder.finish()])
            .ok_or_else(|| RenderError::Gpu("command submission failed".into()))?;
        let slice = buffer.slice(..);
        let (tx, rx) = mpsc::channel();
        slice.map_async(wgpu::MapMode::Read, move |result| {
            let _ = tx.send(result);
        });
        self.device
            .poll(wgpu::PollType::Wait {
                submission_index: Some(submission),
                timeout: Some(Duration::from_secs(60)),
            })
            .map_err(|e| RenderError::Readback(e.to_string()))?;
        rx.recv_timeout(Duration::from_secs(5))
            .map_err(|e| RenderError::Readback(e.to_string()))?
            .map_err(|e| RenderError::Readback(e.to_string()))?;
        let rgba = {
            let view = slice
                .get_mapped_range()
                .map_err(|e| RenderError::Readback(e.to_string()))?;
            unpack(&view, width, height)?
        };
        buffer.unmap();
        Ok(Frame {
            width,
            height,
            row_pitch_bytes,
            samples,
            rgba,
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn padding_never_reaches_the_next_row() {
        for width in [1, 63, 64, 65, 640, 641, 1280, 8192] {
            let stride = pitch(width) as usize;
            let mut bytes = vec![255; stride * 3];
            for row in 0..3 {
                bytes[row * stride..row * stride + width as usize * 4].fill(row as u8);
            }
            let packed = unpack(&bytes, width, 3).unwrap();
            assert_eq!(packed.len(), width as usize * 12);
            for (n, line) in packed.chunks_exact(width as usize * 4).enumerate() {
                assert!(line.iter().all(|&p| p == n as u8));
            }
            assert!(unpack(&bytes[1..], width, 3).is_err());
        }
        assert_eq!(pitch(641), 2816);
    }
}
