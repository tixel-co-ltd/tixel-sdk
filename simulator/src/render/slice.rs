use eframe::wgpu;
use glam::{Quat, Vec3};

use super::gpu::{FIELD_FORMAT, create_texture};
use super::{Renderer, quat_from_euler_deg};

const FIELD_MAX_DIM: u32 = 1024;
pub(crate) const SLICE_MIN_MM: f32 = 1.0;
pub(crate) const SLICE_MAX_MM: f32 = 1024.0;
pub(crate) const RESOLUTION_MIN: f32 = 0.25;
pub(crate) const RESOLUTION_MAX: f32 = 8.0;

impl Renderer {
    pub(crate) fn set_slice_coord(&mut self, axis: usize, value: f32) {
        if axis < 3 {
            self.slice_center[axis] = value;
            self.apply_slice();
        }
    }

    pub(crate) fn set_slice_rot(&mut self, axis: usize, degrees: f32) {
        if axis < 3 {
            self.slice_rot[axis] = degrees;
            self.apply_slice();
        }
    }

    pub(crate) fn set_slice_size(&mut self, axis: usize, value: f32) {
        let value = value.clamp(SLICE_MIN_MM, SLICE_MAX_MM);
        match axis {
            0 => self.slice_size.x = value,
            1 => self.slice_size.y = value,
            _ => return,
        }
        self.apply_slice();
        self.create_field();
    }

    pub(crate) fn set_slice_resolution(&mut self, texels_per_mm: f32) {
        let texels_per_mm = texels_per_mm.clamp(RESOLUTION_MIN, RESOLUTION_MAX);
        if (texels_per_mm - self.texels_per_mm).abs() < f32::EPSILON && self.field_tex.is_some() {
            return;
        }
        self.texels_per_mm = texels_per_mm;
        self.create_field();
    }

    #[must_use]
    pub(crate) fn slice_size(&self) -> [f32; 2] {
        self.slice_size.to_array()
    }

    #[must_use]
    pub(crate) fn slice_center(&self) -> [f32; 3] {
        self.slice_center.to_array()
    }

    #[must_use]
    pub(crate) fn slice_rot(&self) -> [f32; 3] {
        self.slice_rot.to_array()
    }

    #[must_use]
    pub(crate) fn axis_bounds(&self) -> [(f32, f32); 3] {
        self.axis_range
    }

    pub(super) fn rotation(&self) -> Quat {
        quat_from_euler_deg(self.slice_rot)
    }

    pub(super) fn create_field(&mut self) {
        let wanted = self.slice_size * self.texels_per_mm;
        let cap = FIELD_MAX_DIM as f32;
        let scale = (cap / wanted.x.max(1.0))
            .min(cap / wanted.y.max(1.0))
            .min(1.0);
        let to_dim = |v: f32| -> u32 { ((v * scale) as u32).clamp(1, FIELD_MAX_DIM) };
        let (width, height) = (to_dim(wanted.x), to_dim(wanted.y));
        self.uniforms.slice_w = width;
        self.uniforms.slice_h = height;

        if let Some(old) = &self.field_tex {
            old.destroy();
        }
        let (texture, view) = create_texture(
            &self.device,
            "field",
            FIELD_FORMAT,
            1,
            wgpu::TextureUsages::STORAGE_BINDING | wgpu::TextureUsages::TEXTURE_BINDING,
            width,
            height,
        );
        self.field_compute_bg = Some(self.device.create_bind_group(&wgpu::BindGroupDescriptor {
            label: Some("field-compute-bg"),
            layout: &self.field_compute_layout,
            entries: &[wgpu::BindGroupEntry {
                binding: 0,
                resource: wgpu::BindingResource::TextureView(&view),
            }],
        }));
        self.field_render_bg = Some(self.device.create_bind_group(&wgpu::BindGroupDescriptor {
            label: Some("field-render-bg"),
            layout: &self.field_render_layout,
            entries: &[
                wgpu::BindGroupEntry {
                    binding: 1,
                    resource: wgpu::BindingResource::TextureView(&view),
                },
                wgpu::BindGroupEntry {
                    binding: 2,
                    resource: wgpu::BindingResource::Sampler(&self.field_sampler),
                },
            ],
        }));
        self.field_tex = Some(texture);
    }

    pub(super) fn apply_slice(&mut self) {
        let rot = self.rotation();
        let u = rot * (Vec3::X * self.slice_size.x);
        let v = rot * (Vec3::Z * self.slice_size.y);
        let origin = self.slice_center - u * 0.5 - v * 0.5;
        self.uniforms.origin = origin.extend(0.0).to_array();
        self.uniforms.u = u.extend(0.0).to_array();
        self.uniforms.v = v.extend(0.0).to_array();
    }
}
