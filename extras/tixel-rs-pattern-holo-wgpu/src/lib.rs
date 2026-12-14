mod buffer;
mod dispatch;
mod pipelines;

use std::cell::RefCell;
use std::collections::HashMap;
use std::rc::Rc;

use nalgebra::Complex;

use tixel_rs_core::geometry::{Point3, UnitVector3};
use tixel_rs_core::value::{Intensity, Phase};
use tixel_rs_pattern_holo::{AmplitudeTarget, Directivity, IntensityConstraint, LinAlgBackend, P0};

use buffer::Pooled;
pub use buffer::{GpuMatrix, GpuVector};
use dispatch::{BindKey, Bindings, Pending, UniformRing};

const WG: u32 = 256;

#[derive(Debug, thiserror::Error)]
#[non_exhaustive]
pub enum WgpuError {
    #[error("no suitable GPU adapter was found")]
    NoAdapter,
    #[error("could not create a GPU device: {0}")]
    Device(String),
}

pub struct WgpuBackend {
    device: wgpu::Device,
    queue: wgpu::Queue,
    pipelines: pipelines::Pipelines,
    unused_ro: Pooled,
    unused_rw: Pooled,
    pool: Rc<buffer::BufferPool>,
    uniforms: RefCell<UniformRing>,
    pending: RefCell<Pending>,
    bind_cache: RefCell<HashMap<BindKey, wgpu::BindGroup>>,
}

impl WgpuBackend {
    pub fn new() -> Result<Self, WgpuError> {
        let instance =
            wgpu::Instance::new(wgpu::InstanceDescriptor::new_without_display_handle_from_env());
        let adapter =
            pollster::block_on(instance.request_adapter(&wgpu::RequestAdapterOptions::default()))
                .map_err(|_| WgpuError::NoAdapter)?;
        let (device, queue) =
            pollster::block_on(adapter.request_device(&wgpu::DeviceDescriptor::default()))
                .map_err(|e| WgpuError::Device(e.to_string()))?;
        let pipelines = pipelines::Pipelines::new(&device);
        let uniforms = UniformRing::new(&device);
        let pool: Rc<buffer::BufferPool> = Rc::default();
        let placeholder = || {
            Pooled::new(
                &pool,
                device.create_buffer(&wgpu::BufferDescriptor {
                    label: None,
                    size: 8,
                    usage: wgpu::BufferUsages::STORAGE,
                    mapped_at_creation: false,
                }),
            )
        };
        let read_only = placeholder();
        let read_write = placeholder();
        Ok(Self {
            device,
            queue,
            pipelines,
            unused_ro: read_only,
            unused_rw: read_write,
            pool,
            uniforms: RefCell::new(uniforms),
            pending: RefCell::new(Pending::default()),
            bind_cache: RefCell::new(HashMap::new()),
        })
    }

    fn materialize(&self, v: &GpuVector) {
        let taken = v.partial.borrow_mut().take();
        let Some(partial) = taken else {
            return;
        };
        let dims = self.uniform(&[to_u32(v.len), 0, partial.chunks]);
        self.dispatch(
            &self.pipelines.gemv_reduce,
            &self.pipelines.gemv_layout,
            &Bindings::default()
                .storage(&self.unused_ro)
                .storage(&self.unused_ro)
                .storage(&partial.buf)
                .storage(&v.buf)
                .uniform(&dims)
                .storage(&self.unused_ro),
            dims.offset,
            (to_u32(v.len).max(1), 1, 1),
        );
    }

    fn elementwise(&self, pipeline: &wgpu::ComputePipeline, x: &GpuVector, r: &GpuVector) {
        self.materialize(x);
        self.materialize(r);
        let dims = self.uniform(&[to_u32(x.len)]);
        self.dispatch(
            pipeline,
            &self.pipelines.elementwise_layout,
            &Bindings::default()
                .storage(&x.buf)
                .storage(&r.buf)
                .uniform(&dims),
            dims.offset,
            (workgroups(x.len, WG), 1, 1),
        );
    }

    fn gemv_maybe_normalized(
        &self,
        a: &GpuMatrix,
        x: &GpuVector,
        r: Option<&GpuVector>,
    ) -> GpuVector {
        let rowwise = a.cols <= 256;
        if let Some(r) = r {
            self.materialize(r);
        }
        if !rowwise {
            self.materialize(x);
        }
        let x_partial = x.partial.borrow();
        let x_chunks = x_partial.as_ref().map_or(0, |p| p.chunks);
        let out = self.storage(bytes_of(a.rows));
        let chunks = if rowwise { 1 } else { workgroups(a.cols, 1024) };
        let partial = if rowwise {
            None
        } else {
            Some(self.storage(bytes_of(a.rows * chunks as usize)))
        };
        let partial_buf: &Pooled = partial
            .as_ref()
            .or_else(|| x_partial.as_ref().map(|p| &p.buf))
            .unwrap_or(&self.unused_rw);
        let dims = self.uniform(&[
            to_u32(a.rows),
            to_u32(a.cols),
            chunks,
            u32::from(r.is_some()),
            u32::from(a.row_major),
            x_chunks,
        ]);
        let r = r.map_or(&self.unused_ro, |r| &r.buf);
        let bindings = Bindings::default()
            .storage(&a.buf)
            .storage(&x.buf)
            .storage(partial_buf)
            .storage(&out)
            .uniform(&dims)
            .storage(r);
        if rowwise {
            self.dispatch(
                if x_chunks == 0 {
                    &self.pipelines.gemv_rowwise
                } else {
                    &self.pipelines.gemv_rowwise_pending
                },
                &self.pipelines.gemv_layout,
                &bindings,
                dims.offset,
                (workgroups(a.rows, WG), 1, 1),
            );
            return GpuVector::new(out, a.rows);
        }
        self.dispatch(
            &self.pipelines.gemv_partial,
            &self.pipelines.gemv_layout,
            &bindings,
            dims.offset,
            (chunks, to_u32(a.rows).max(1), 1),
        );
        drop(bindings);
        GpuVector::deferred(
            out,
            a.rows,
            buffer::PartialSum {
                buf: partial.expect("the two-pass path always allocates partials"),
                chunks,
            },
        )
    }
}

fn to_u32(v: usize) -> u32 {
    u32::try_from(v).unwrap_or(u32::MAX)
}

fn workgroups(a: usize, b: u32) -> u32 {
    to_u32(a.div_ceil(b as usize)).max(1)
}

fn bytes_of(elems: usize) -> u64 {
    (elems as u64) * 8
}

impl LinAlgBackend for WgpuBackend {
    type Matrix = GpuMatrix;
    type Vector = GpuVector;

    fn make_vector(&self, data: Vec<Complex<f32>>) -> Self::Vector {
        GpuVector::new(self.storage_init(&data), data.len())
    }

    fn vector_to_host(&self, v: &Self::Vector) -> Vec<Complex<f32>> {
        self.materialize(v);
        self.read_back(&v.buf, bytes_of(v.len), |raw| {
            bytemuck::cast_slice::<u8, Complex<f32>>(raw).to_vec()
        })
    }

    fn propagation_matrix(
        &self,
        tr_pos: &[Point3<f32>],
        _tr_dir: &[UnitVector3<f32>],
        foci: &[AmplitudeTarget],
        wavenumber: f32,
        directivity: Directivity,
    ) -> Self::Matrix {
        assert_eq!(
            directivity,
            Directivity::Sphere,
            "the wgpu backend only implements spherical directivity"
        );
        let rows = foci.len();
        let cols = tr_pos.len();
        let pos: Vec<[f32; 4]> = tr_pos.iter().map(|p| [p.x, p.y, p.z, 0.0]).collect();
        let tgt: Vec<[f32; 4]> = foci
            .iter()
            .map(|f| [f.point.x, f.point.y, f.point.z, 0.0])
            .collect();
        let pos = self.storage_init(&pos);
        let tgt = self.storage_init(&tgt);
        let out = self.storage(bytes_of(rows * cols));
        let dims = self.uniform(&[
            to_u32(rows),
            to_u32(cols),
            wavenumber.to_bits(),
            P0.to_bits(),
        ]);
        self.dispatch(
            &self.pipelines.propagation,
            &self.pipelines.propagation_layout,
            &Bindings::default()
                .storage(&pos)
                .storage(&tgt)
                .storage(&out)
                .uniform(&dims),
            dims.offset,
            (workgroups(rows * cols, WG), 1, 1),
        );
        GpuMatrix {
            buf: out,
            rows,
            cols,
            row_major: true,
        }
    }

    fn back_prop(&self, g: &Self::Matrix) -> Self::Matrix {
        let row_norm = self.storage(g.rows as u64 * 4);
        let out = self.storage(bytes_of(g.rows * g.cols));
        let dims = self.uniform(&[to_u32(g.rows), to_u32(g.cols), u32::from(g.row_major)]);
        let bindings = Bindings::default()
            .storage(&g.buf)
            .storage(&row_norm)
            .storage(&out)
            .uniform(&dims);
        self.dispatch(
            &self.pipelines.back_prop_row_norm,
            &self.pipelines.back_prop_layout,
            &bindings,
            dims.offset,
            (to_u32(g.rows).max(1), 1, 1),
        );
        self.dispatch(
            &self.pipelines.back_prop_write,
            &self.pipelines.back_prop_layout,
            &bindings,
            dims.offset,
            (workgroups(g.rows * g.cols, WG), 1, 1),
        );
        GpuMatrix {
            buf: out,
            rows: g.cols,
            cols: g.rows,
            row_major: false,
        }
    }

    fn gemm(&self, a: &Self::Matrix, b: &Self::Matrix) -> Self::Matrix {
        let (rows, inner, cols) = (a.rows, a.cols, b.cols);
        let out = self.storage(bytes_of(rows * cols));
        let dims = self.uniform(&[
            to_u32(rows),
            to_u32(inner),
            to_u32(cols),
            u32::from(a.row_major),
            u32::from(b.row_major),
        ]);
        self.dispatch(
            &self.pipelines.gemm,
            &self.pipelines.gemm_layout,
            &Bindings::default()
                .storage(&a.buf)
                .storage(&b.buf)
                .storage(&out)
                .uniform(&dims),
            dims.offset,
            (to_u32(rows).max(1), to_u32(cols).max(1), 1),
        );
        GpuMatrix {
            buf: out,
            rows,
            cols,
            row_major: false,
        }
    }

    fn gemv(&self, a: &Self::Matrix, x: &Self::Vector) -> Self::Vector {
        self.gemv_maybe_normalized(a, x, None)
    }

    fn gemv_hadamard_normalized(
        &self,
        a: &Self::Matrix,
        x: Self::Vector,
        r: &Self::Vector,
    ) -> Self::Vector {
        self.gemv_maybe_normalized(a, &x, Some(r))
    }

    fn repeat_gemv_normalized(
        &self,
        a: &Self::Matrix,
        x: Self::Vector,
        r: &Self::Vector,
        repeat: usize,
    ) -> Self::Vector {
        if repeat == 0 {
            return x;
        }
        if a.rows != a.cols || a.cols > 256 {
            let mut x = x;
            for _ in 0..repeat {
                x = self.gemv_maybe_normalized(a, &x, Some(r));
            }
            return x;
        }
        self.materialize(&x);
        self.materialize(r);
        let n = a.cols;
        let out = self.storage(bytes_of(n));
        let dims = self.uniform(&[to_u32(n), to_u32(repeat), u32::from(a.row_major)]);
        self.dispatch(
            &self.pipelines.repeat_gemv,
            &self.pipelines.gemv_layout,
            &Bindings::default()
                .storage(&a.buf)
                .storage(&x.buf)
                .storage(&self.unused_rw)
                .storage(&out)
                .uniform(&dims)
                .storage(&r.buf),
            dims.offset,
            (1, 1, 1),
        );
        GpuVector::new(out, n)
    }

    fn amplitude_correct(&self, x: &mut Self::Vector, r: &Self::Vector) {
        self.elementwise(&self.pipelines.amplitude_correct, x, r);
    }

    fn quantize(
        &self,
        v: &Self::Vector,
        constraint: IntensityConstraint,
    ) -> (Vec<Phase>, Vec<Intensity>) {
        self.materialize(v);
        let len = v.len;
        let words = len.div_ceil(2);
        let bytes = words as u64 * 4;
        let (mode, p0, p1) = match constraint {
            IntensityConstraint::Multiply(v) => (0, v.to_bits(), 0),
            IntensityConstraint::Clamp(min, max) => {
                (1, f32::from(min.0).to_bits(), f32::from(max.0).to_bits())
            }
            _ => unreachable!(),
        };
        let out = self.storage(bytes);
        let max = (mode == 0).then(|| self.storage(4));
        let max_buf: &Pooled = max.as_ref().unwrap_or(&self.unused_rw);
        let dims = self.uniform(&[to_u32(len), mode, p0, p1, to_u32(words)]);
        let bindings = Bindings::default()
            .storage(&v.buf)
            .storage(max_buf)
            .storage(&out)
            .uniform(&dims);
        if max.is_some() {
            self.dispatch(
                &self.pipelines.quantize_max,
                &self.pipelines.quantize_layout,
                &bindings,
                dims.offset,
                (1, 1, 1),
            );
        }
        self.dispatch(
            &self.pipelines.quantize_write,
            &self.pipelines.quantize_layout,
            &bindings,
            dims.offset,
            (workgroups(words, WG), 1, 1),
        );

        self.read_back(&out, bytes, |raw| {
            raw[..len * 2]
                .as_chunks::<2>()
                .0
                .iter()
                .map(|b| (Phase(b[0]), Intensity(b[1])))
                .unzip()
        })
    }
}
