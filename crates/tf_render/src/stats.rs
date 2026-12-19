//! What the 3D view drew, and how long the graphics card took to draw it.
//!
//! These describe TerraForge's own drawing on this computer (the profiler);
//! the budget lights use tf_budget's game-like counts instead.

use std::cell::Cell;
use std::sync::Arc;
use std::sync::atomic::{AtomicU8, Ordering};

/// Draw calls and triangles the editor asked the graphics card for.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Drawn {
    pub draw_calls: u64,
    pub triangles: u64,
}

impl Drawn {
    /// One draw call of `index_or_vertex_count` corners as triangles, `instances` times.
    pub(crate) fn add(&mut self, corners: u32, instances: u32) {
        self.draw_calls += 1;
        self.triangles += corners as u64 / 3 * instances as u64;
    }
}

/// A read-back buffer's state.
const FREE: u8 = 0;
const WAITING: u8 = 1;
const READY: u8 = 2;

struct Slot {
    buffer: wgpu::Buffer,
    state: Arc<AtomicU8>,
}

/// Two timestamps the graphics card writes itself, at the start of the 3D
/// view's first pass and the end of its last, read back a few frames later.
/// Only made when the device has `TIMESTAMP_QUERY`.
pub(crate) struct GpuTimer {
    set: wgpu::QuerySet,
    resolve: wgpu::Buffer,
    slots: Vec<Slot>,
    /// The slot the next frame writes into, or None when every slot is still
    /// waiting to be read.
    taken: Cell<Option<usize>>,
    next: Cell<usize>,
    /// Nanoseconds per timestamp tick.
    period: f32,
    last_ms: Cell<Option<f32>>,
}

/// Bytes of two u64 timestamps.
const STAMPS: u64 = 16;

impl GpuTimer {
    pub(crate) fn new(device: &wgpu::Device, queue: &wgpu::Queue) -> Option<Self> {
        if !device.features().contains(wgpu::Features::TIMESTAMP_QUERY) {
            return None;
        }
        let set = device.create_query_set(&wgpu::QuerySetDescriptor {
            label: Some("3D view time"),
            ty: wgpu::QueryType::Timestamp,
            count: 2,
        });
        let resolve = device.create_buffer(&wgpu::BufferDescriptor {
            label: Some("3D view time resolve"),
            size: STAMPS,
            usage: wgpu::BufferUsages::QUERY_RESOLVE | wgpu::BufferUsages::COPY_SRC,
            mapped_at_creation: false,
        });
        let slots = (0..3)
            .map(|_| Slot {
                buffer: device.create_buffer(&wgpu::BufferDescriptor {
                    label: Some("3D view time read back"),
                    size: STAMPS,
                    usage: wgpu::BufferUsages::COPY_DST | wgpu::BufferUsages::MAP_READ,
                    mapped_at_creation: false,
                }),
                state: Arc::new(AtomicU8::new(FREE)),
            })
            .collect();
        Some(Self {
            set,
            resolve,
            slots,
            taken: Cell::new(None),
            next: Cell::new(0),
            period: queue.get_timestamp_period(),
            last_ms: Cell::new(None),
        })
    }

    /// Start timing a frame: picks a free slot. False when none is free, and
    /// this frame goes untimed.
    pub(crate) fn begin(&self) -> bool {
        let n = self.slots.len();
        let start = self.next.get();
        let free = (0..n)
            .map(|i| (start + i) % n)
            .find(|&i| self.slots[i].state.load(Ordering::Acquire) == FREE);
        self.taken.set(free);
        free.is_some()
    }

    /// The timestamp writes for a pass: `first` writes the start, `last` the end.
    pub(crate) fn writes(
        &self,
        first: bool,
        last: bool,
    ) -> Option<wgpu::RenderPassTimestampWrites<'_>> {
        self.taken.get()?;
        (first || last).then_some(wgpu::RenderPassTimestampWrites {
            query_set: &self.set,
            beginning_of_pass_write_index: first.then_some(0),
            end_of_pass_write_index: last.then_some(1),
        })
    }

    /// After the passes: copy the stamps to the slot's read-back buffer.
    pub(crate) fn resolve(&self, encoder: &mut wgpu::CommandEncoder) {
        let Some(i) = self.taken.get() else { return };
        encoder.resolve_query_set(&self.set, 0..2, &self.resolve, 0);
        encoder.copy_buffer_to_buffer(&self.resolve, 0, &self.slots[i].buffer, 0, STAMPS);
    }

    /// After the submit: ask for the slot to be read back.
    pub(crate) fn submitted(&self) {
        let Some(i) = self.taken.take() else { return };
        let slot = &self.slots[i];
        slot.state.store(WAITING, Ordering::Release);
        let state = slot.state.clone();
        slot.buffer.map_async(wgpu::MapMode::Read, .., move |r| {
            state.store(if r.is_ok() { READY } else { FREE }, Ordering::Release);
        });
        self.next.set((i + 1) % self.slots.len());
    }

    /// Read any stamps that have arrived. Returns the newest time in ms.
    pub(crate) fn read(&self, device: &wgpu::Device) -> Option<f32> {
        let _ = device.poll(wgpu::PollType::Poll);
        for slot in &self.slots {
            if slot.state.load(Ordering::Acquire) != READY {
                continue;
            }
            if let Ok(view) = slot.buffer.get_mapped_range(..) {
                let stamps: &[u64] = bytemuck::cast_slice(&view);
                if let [start, end] = stamps
                    && end > start
                {
                    let ms = (end - start) as f64 * self.period as f64 / 1_000_000.0;
                    self.last_ms.set(Some(ms as f32));
                }
            }
            slot.buffer.unmap();
            slot.state.store(FREE, Ordering::Release);
        }
        self.last_ms.get()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn counts_triangles_per_instance() {
        let mut d = Drawn::default();
        d.add(36, 10);
        d.add(3, 1);
        assert_eq!(
            d,
            Drawn {
                draw_calls: 2,
                triangles: 121
            }
        );
    }
}
