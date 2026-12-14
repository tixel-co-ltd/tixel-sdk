use std::collections::HashSet;

use crate::buffer::Pooled;
use crate::pipelines::Layout;
use crate::{WgpuBackend, to_u32};

const UNIFORM_SIZE: u64 = 32;
const UNIFORM_SLOTS: u64 = 1024;
const MAX_BINDINGS: usize = 6;

#[derive(Clone, PartialEq, Eq, Hash)]
pub(crate) struct BindKey {
    layout: u8,
    buffers: [u64; MAX_BINDINGS],
}

#[derive(Default)]
pub(crate) struct Bindings<'a> {
    entries: Vec<wgpu::BindGroupEntry<'a>>,
    buffers: [u64; MAX_BINDINGS],
}

impl<'a> Bindings<'a> {
    pub(crate) fn storage(mut self, buf: &'a Pooled) -> Self {
        let at = self.entries.len();
        self.buffers[at] = buf.id();
        self.entries.push(wgpu::BindGroupEntry {
            binding: to_u32(at),
            resource: buf.as_entire_binding(),
        });
        self
    }

    pub(crate) fn uniform(mut self, dims: &'a Uniform) -> Self {
        let at = self.entries.len();
        self.entries.push(wgpu::BindGroupEntry {
            binding: to_u32(at),
            resource: dims.binding(),
        });
        self
    }
}

#[derive(Default)]
pub(crate) struct Pending {
    encoder: Option<wgpu::CommandEncoder>,
    pass: Option<wgpu::ComputePass<'static>>,
    touched: HashSet<u64>,
}

impl Pending {
    fn encoder(&mut self, device: &wgpu::Device) -> &mut wgpu::CommandEncoder {
        self.encoder.get_or_insert_with(|| {
            device.create_command_encoder(&wgpu::CommandEncoderDescriptor { label: None })
        })
    }
}

pub(crate) struct UniformRing {
    buf: wgpu::Buffer,
    stride: u64,
    cursor: u64,
}

impl UniformRing {
    pub(crate) fn new(device: &wgpu::Device) -> Self {
        let stride = u64::from(device.limits().min_uniform_buffer_offset_alignment)
            .max(UNIFORM_SIZE)
            .next_power_of_two();
        Self {
            buf: uniform_chunk(device, stride),
            stride,
            cursor: 0,
        }
    }
}

pub(crate) struct Uniform {
    buf: wgpu::Buffer,
    pub(crate) offset: u32,
}

impl Uniform {
    fn binding(&self) -> wgpu::BindingResource<'_> {
        wgpu::BindingResource::Buffer(wgpu::BufferBinding {
            buffer: &self.buf,
            offset: 0,
            size: core::num::NonZeroU64::new(UNIFORM_SIZE),
        })
    }
}

impl WgpuBackend {
    fn fresh_storage(&self, size: u64) -> Pooled {
        Pooled::new(
            &self.pool,
            self.device.create_buffer(&wgpu::BufferDescriptor {
                label: None,
                size,
                usage: wgpu::BufferUsages::STORAGE
                    | wgpu::BufferUsages::COPY_SRC
                    | wgpu::BufferUsages::COPY_DST,
                mapped_at_creation: false,
            }),
        )
    }

    pub(crate) fn storage(&self, bytes: u64) -> Pooled {
        let size = bytes.max(4);
        Pooled::take(&self.pool, size).unwrap_or_else(|| self.fresh_storage(size))
    }

    pub(crate) fn storage_init<T: bytemuck::NoUninit>(&self, data: &[T]) -> Pooled {
        let raw: &[u8] = bytemuck::cast_slice(data);
        let size = (raw.len() as u64).max(4);
        let buf = Pooled::take_avoiding(&self.pool, size, &self.pending.borrow().touched)
            .unwrap_or_else(|| self.fresh_storage(size));
        self.queue.write_buffer(&buf, 0, raw);
        buf
    }

    pub(crate) fn uniform(&self, dims: &[u32]) -> Uniform {
        debug_assert!(dims.len() <= 8);
        let mut padded = [0u32; 8];
        padded[..dims.len()].copy_from_slice(dims);
        let mut ring = self.uniforms.borrow_mut();
        if ring.cursor == UNIFORM_SLOTS {
            ring.buf = uniform_chunk(&self.device, ring.stride);
            ring.cursor = 0;
            self.bind_cache.borrow_mut().clear();
        }
        let offset = ring.cursor * ring.stride;
        ring.cursor += 1;
        self.queue
            .write_buffer(&ring.buf, offset, bytemuck::cast_slice(&padded));
        Uniform {
            buf: ring.buf.clone(),
            offset: u32::try_from(offset).unwrap_or(0),
        }
    }

    fn bind_group(&self, layout: &Layout, bindings: &Bindings<'_>) -> wgpu::BindGroup {
        let key = BindKey {
            layout: layout.tag,
            buffers: bindings.buffers,
        };
        let mut cache = self.bind_cache.borrow_mut();
        if let Some(hit) = cache.get(&key) {
            return hit.clone();
        }
        if cache.len() >= 64 {
            cache.clear();
        }
        let fresh = self.device.create_bind_group(&wgpu::BindGroupDescriptor {
            label: None,
            layout: &layout.inner,
            entries: &bindings.entries,
        });
        cache.insert(key, fresh.clone());
        fresh
    }

    pub(crate) fn dispatch(
        &self,
        pipeline: &wgpu::ComputePipeline,
        layout: &Layout,
        bindings: &Bindings<'_>,
        uniform_offset: u32,
        groups: (u32, u32, u32),
    ) {
        let bind_group = self.bind_group(layout, bindings);
        let mut pending = self.pending.borrow_mut();
        pending
            .touched
            .extend(bindings.buffers.iter().copied().filter(|id| *id != 0));
        if pending.pass.is_none() {
            let pass = pending
                .encoder(&self.device)
                .begin_compute_pass(&wgpu::ComputePassDescriptor {
                    label: None,
                    timestamp_writes: None,
                })
                .forget_lifetime();
            pending.pass = Some(pass);
        }
        let pass = pending.pass.as_mut().unwrap();
        pass.set_pipeline(pipeline);
        pass.set_bind_group(0, &bind_group, &[uniform_offset]);
        pass.dispatch_workgroups(groups.0, groups.1, groups.2);
    }

    pub(crate) fn read_back<T>(
        &self,
        src: &wgpu::Buffer,
        bytes: u64,
        decode: impl FnOnce(&[u8]) -> T,
    ) -> T {
        let staging = self.device.create_buffer(&wgpu::BufferDescriptor {
            label: None,
            size: bytes.max(4),
            usage: wgpu::BufferUsages::MAP_READ | wgpu::BufferUsages::COPY_DST,
            mapped_at_creation: false,
        });
        {
            let mut pending = self.pending.borrow_mut();
            pending.pass = None;
            pending
                .encoder(&self.device)
                .copy_buffer_to_buffer(src, 0, &staging, 0, bytes);
        }
        self.flush();

        let slice = staging.slice(..);
        let (tx, rx) = std::sync::mpsc::channel();
        slice.map_async(wgpu::MapMode::Read, move |r| {
            let _ = tx.send(r);
        });
        if let Err(e) = self.device.poll(wgpu::PollType::Wait {
            submission_index: None,
            timeout: None,
        }) {
            panic!("GPU readback failed: the device never finished the copy ({e})");
        }
        match rx.recv() {
            Ok(Ok(())) => {}
            Ok(Err(e)) => {
                panic!("GPU readback failed: the staging buffer could not be mapped ({e})")
            }
            Err(e) => panic!("GPU readback failed: the map callback was dropped ({e})"),
        }
        let out = {
            let view = slice.get_mapped_range().unwrap_or_else(|e| {
                panic!("GPU readback failed: the mapped range was unavailable ({e})")
            });
            decode(&view)
        };
        staging.unmap();
        out
    }

    fn flush(&self) {
        let mut pending = self.pending.borrow_mut();
        pending.pass = None;
        if let Some(encoder) = pending.encoder.take() {
            self.queue.submit(Some(encoder.finish()));
        }
        pending.touched.clear();
        drop(pending);
        self.uniforms.borrow_mut().cursor = 0;
    }
}

fn uniform_chunk(device: &wgpu::Device, stride: u64) -> wgpu::Buffer {
    device.create_buffer(&wgpu::BufferDescriptor {
        label: None,
        size: stride * UNIFORM_SLOTS,
        usage: wgpu::BufferUsages::UNIFORM | wgpu::BufferUsages::COPY_DST,
        mapped_at_creation: false,
    })
}
