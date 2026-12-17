//! Renders that are saved to files rather than shown: icons, sprite sheet
//! frames, stills and video frames. They use a second image, so the view
//! keeps its own picture, and they read the result back to the CPU.
//!
//! One frame is drawn the same way as the view, so a saved picture always
//! has the scene's current look. [`DrawParts`] picks what is in it.

use crate::{FrameSettings, InstanceData, Target, ViewportRenderer};

/// Which parts of the scene a frame draws.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct DrawParts {
    pub sky: bool,
    pub terrain: bool,
    /// The placed objects. Ignored when other objects are given instead.
    pub objects: bool,
    pub plants: bool,
    /// The character model.
    pub character: bool,
    pub water: bool,
    /// Falling rain and snow.
    pub falling: bool,
    /// The blue and amber "this will change" previews. Never in a saved picture.
    pub previews: bool,
}

impl DrawParts {
    /// Everything, as the view shows it.
    pub const VIEW: Self = Self {
        sky: true,
        terrain: true,
        objects: true,
        plants: true,
        character: true,
        water: true,
        falling: true,
        previews: true,
    };

    /// The whole scene as a saved picture: everything but the previews.
    pub const SCENE: Self = Self {
        previews: false,
        ..Self::VIEW
    };

    /// Nothing at all; turn on the parts wanted.
    pub const NONE: Self = Self {
        sky: false,
        terrain: false,
        objects: false,
        plants: false,
        character: false,
        water: false,
        falling: false,
        previews: false,
    };

    /// True when the background is left see-through.
    pub fn transparent(&self) -> bool {
        !self.sky
    }
}

/// A finished picture: `width` x `height` pixels, 4 bytes each (r, g, b, a),
/// rows from the top. Colours are sRGB as stored in the view's image; alpha
/// is 0 where nothing was drawn over a see-through background.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct OffscreenImage {
    pub width: u32,
    pub height: u32,
    pub rgba: Vec<u8>,
}

impl ViewportRenderer {
    /// The biggest side, in pixels, an offscreen picture can have on this
    /// graphics card.
    pub fn max_picture_side(device: &wgpu::Device) -> u32 {
        device.limits().max_texture_dimension_2d
    }

    /// Draw one frame at `width` x `height` into the second image and read
    /// it back. `only_objects`, when given, is drawn instead of the placed
    /// objects (as (object mesh, instances) batches); `parts.objects` is
    /// then ignored.
    ///
    /// The view's own image is not touched. Lakes and rivers are pointed at
    /// the second image for the frame and back at the view's afterwards.
    pub fn render_offscreen(
        &mut self,
        device: &wgpu::Device,
        queue: &wgpu::Queue,
        frame: &FrameSettings,
        (width, height): (u32, u32),
        parts: DrawParts,
        only_objects: Option<&[(u32, Vec<InstanceData>)]>,
    ) -> Result<OffscreenImage, String> {
        let max = Self::max_picture_side(device);
        if width == 0 || height == 0 || width > max || height > max {
            return Err(format!(
                "A picture of {width} x {height} pixels is too big for this graphics card \
                 (at most {max} pixels on a side)."
            ));
        }
        let size = (width, height);
        if self.offscreen.as_ref().is_none_or(|t| t.size != size) {
            self.offscreen = Some(Target::new(device, size, "offscreen"));
        }
        if let Some(batches) = only_objects {
            let mut set = std::mem::take(&mut self.isolated);
            set.upload(device, queue, batches);
            self.isolated = set;
        }
        let water = parts.water && self.water.has_bodies();
        let target = self.offscreen.as_ref().expect("made above");
        if water {
            self.water.bind_targets(
                device,
                &self.weather_uniforms,
                &target.color_copy.create_view(&Default::default()),
                &target.depth_copy.create_view(&Default::default()),
            );
        }
        let isolated = only_objects.map(|_| &self.isolated);
        self.draw_frame(device, queue, target, frame, parts, isolated);
        let rgba = read_texture(device, queue, &target.color, size);
        if water && let Some(view) = &self.target {
            self.water.bind_targets(
                device,
                &self.weather_uniforms,
                &view.color_copy.create_view(&Default::default()),
                &view.depth_copy.create_view(&Default::default()),
            );
        }
        Ok(OffscreenImage {
            width,
            height,
            rgba: rgba?,
        })
    }

    /// Free the second image. Big stills use a lot of graphics memory, so
    /// call this once a batch of saved pictures is done.
    pub fn release_offscreen(&mut self) {
        self.offscreen = None;
        self.isolated = Default::default();
    }
}

/// Copy a `Rgba8` texture of `size` to the CPU and wait for it. Rows come
/// back tightly packed, from the top.
pub fn read_texture(
    device: &wgpu::Device,
    queue: &wgpu::Queue,
    texture: &wgpu::Texture,
    (width, height): (u32, u32),
) -> Result<Vec<u8>, String> {
    // The GPU copies whole rows of a multiple of 256 bytes.
    let tight = width * 4;
    let row =
        tight.div_ceil(wgpu::COPY_BYTES_PER_ROW_ALIGNMENT) * wgpu::COPY_BYTES_PER_ROW_ALIGNMENT;
    let buffer = device.create_buffer(&wgpu::BufferDescriptor {
        label: Some("picture read back"),
        size: u64::from(row) * u64::from(height),
        usage: wgpu::BufferUsages::COPY_DST | wgpu::BufferUsages::MAP_READ,
        mapped_at_creation: false,
    });
    let mut encoder = device.create_command_encoder(&wgpu::CommandEncoderDescriptor {
        label: Some("picture read back"),
    });
    encoder.copy_texture_to_buffer(
        texture.as_image_copy(),
        wgpu::TexelCopyBufferInfo {
            buffer: &buffer,
            layout: wgpu::TexelCopyBufferLayout {
                offset: 0,
                bytes_per_row: Some(row),
                rows_per_image: Some(height),
            },
        },
        wgpu::Extent3d {
            width,
            height,
            depth_or_array_layers: 1,
        },
    );
    queue.submit([encoder.finish()]);
    let slice = buffer.slice(..);
    let (send, receive) = std::sync::mpsc::channel();
    slice.map_async(wgpu::MapMode::Read, move |r| {
        let _ = send.send(r);
    });
    device
        .poll(wgpu::PollType::wait_indefinitely())
        .map_err(|e| format!("The graphics card did not finish the picture: {e}"))?;
    receive
        .recv()
        .map_err(|e| e.to_string())?
        .map_err(|e| format!("Could not read the picture back: {e}"))?;
    let data = slice
        .get_mapped_range()
        .map_err(|e| format!("Could not read the picture back: {e}"))?;
    let mut pixels = Vec::with_capacity((tight * height) as usize);
    for y in 0..height as usize {
        let start = y * row as usize;
        pixels.extend_from_slice(&data[start..start + tight as usize]);
    }
    drop(data);
    buffer.unmap();
    Ok(pixels)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn scene_parts_leave_out_previews_only() {
        let s = DrawParts::SCENE;
        assert!(!s.previews);
        assert_eq!(
            DrawParts {
                previews: true,
                ..s
            },
            DrawParts::VIEW
        );
        assert!(!DrawParts::SCENE.transparent());
        assert!(
            DrawParts {
                sky: false,
                ..DrawParts::SCENE
            }
            .transparent()
        );
    }
}
