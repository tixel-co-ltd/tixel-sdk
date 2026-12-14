mod camera;
mod gizmo;
mod gpu;
mod slice;

use std::sync::Arc;

use bytemuck::{Pod, Zeroable};
use eframe::egui;
use eframe::egui_wgpu::{self, RenderState};
use eframe::wgpu;
use glam::{EulerRot, Quat, Vec2, Vec3};
use wgpu::util::DeviceExt;

use crate::settings::Settings;
use camera::Camera;
pub(crate) use gizmo::GizmoMode;
use gizmo::{DragUpdate, Gizmo, RING_SEGMENTS};
use gpu::{
    COLOR_FORMAT, MSAA_SAMPLES, Target, build_pipeline, create_color, create_depth, create_msaa,
};
pub(crate) use slice::{RESOLUTION_MAX, RESOLUTION_MIN, SLICE_MAX_MM, SLICE_MIN_MM};

const SLICE_MARGIN_MM: f32 = 40.0;
const SLICE_HEIGHT_MM: f32 = 260.0;
const SLICE_BOTTOM_MM: f32 = -10.0;
const FIELD_WORKGROUP: u32 = 8;

fn quat_from_euler_deg(v: Vec3) -> Quat {
    Quat::from_euler(
        EulerRot::XYZ,
        v.x.to_radians(),
        v.y.to_radians(),
        v.z.to_radians(),
    )
}

fn quat_to_euler_deg(q: Quat) -> Vec3 {
    let (x, y, z) = q.to_euler(EulerRot::XYZ);
    Vec3::new(x.to_degrees(), y.to_degrees(), z.to_degrees())
}

#[repr(C)]
#[derive(Clone, Copy, Pod, Zeroable)]
struct SceneUniforms {
    view_proj: [[f32; 4]; 4],
    origin: [f32; 4],
    u: [f32; 4],
    v: [f32; 4],
    eye: [f32; 4],
    sound_speed: f32,
    max_pressure: f32,
    num_trans: u32,
    marker_size: f32,
    colormap: u32,
    gizmo_len: f32,
    active_axis: i32,
    slice_w: u32,
    slice_h: u32,
    p0: f32,
    _pad: [u32; 2],
}

pub(crate) struct Renderer {
    egui_textures: Arc<egui::mutex::RwLock<egui_wgpu::Renderer>>,
    texture_id: egui::TextureId,
    width: u32,
    height: u32,
    sample_count: u32,
    device: wgpu::Device,
    queue: wgpu::Queue,
    slice_pipeline: wgpu::RenderPipeline,
    marker_pipeline: wgpu::RenderPipeline,
    gizmo_pipeline: wgpu::RenderPipeline,
    ring_pipeline: wgpu::RenderPipeline,
    field_pipeline: wgpu::ComputePipeline,
    bind_group_layout: wgpu::BindGroupLayout,
    field_compute_layout: wgpu::BindGroupLayout,
    field_render_layout: wgpu::BindGroupLayout,
    field_sampler: wgpu::Sampler,
    uniform_buf: wgpu::Buffer,
    color_tex: wgpu::Texture,
    color_view: wgpu::TextureView,
    depth_tex: wgpu::Texture,
    depth_view: wgpu::TextureView,
    msaa_tex: Option<wgpu::Texture>,
    msaa_view: Option<wgpu::TextureView>,
    field_tex: Option<wgpu::Texture>,
    positions_buf: Option<wgpu::Buffer>,
    directions_buf: Option<wgpu::Buffer>,
    states_buf: Option<wgpu::Buffer>,
    bind_group: Option<wgpu::BindGroup>,
    field_compute_bg: Option<wgpu::BindGroup>,
    field_render_bg: Option<wgpu::BindGroup>,
    uniforms: SceneUniforms,
    camera: Camera,
    initial_camera: Camera,
    aspect: f32,
    num_trans: u32,
    show_markers: bool,
    bg: wgpu::Color,

    axis_range: [(f32, f32); 3],
    slice_center: Vec3,
    slice_rot: Vec3,
    slice_size: Vec2,
    texels_per_mm: f32,
    gizmo: Gizmo,
}

impl Renderer {
    #[allow(clippy::too_many_lines)]
    pub(crate) fn new(render_state: &RenderState, settings: &Settings) -> Self {
        let (width, height) = (1, 1);
        let device = render_state.device.clone();
        let queue = render_state.queue.clone();
        let format = COLOR_FORMAT;
        let sample_count = if render_state
            .adapter
            .get_texture_format_features(format)
            .flags
            .sample_count_supported(MSAA_SAMPLES)
        {
            MSAA_SAMPLES
        } else {
            1
        };

        let target = Target {
            format,
            sample_count,
        };
        let bind_group_layout = gpu::scene_layout(&device);
        let field_compute_layout = gpu::field_compute_layout(&device);
        let field_render_layout = gpu::field_render_layout(&device);
        let shader = device.create_shader_module(wgpu::ShaderModuleDescriptor {
            label: Some("scene-shader"),
            source: wgpu::ShaderSource::Wgsl(include_str!("render/scene.wgsl").into()),
        });
        let layouts = [&bind_group_layout, &field_render_layout];
        let field_pipeline = device.create_compute_pipeline(&wgpu::ComputePipelineDescriptor {
            label: Some("field_cs"),
            layout: Some(
                &device.create_pipeline_layout(&wgpu::PipelineLayoutDescriptor {
                    label: Some("field-pl"),
                    bind_group_layouts: &[Some(&bind_group_layout), Some(&field_compute_layout)],
                    immediate_size: 0,
                }),
            ),
            module: &shader,
            entry_point: Some("field_cs"),
            compilation_options: wgpu::PipelineCompilationOptions::default(),
            cache: None,
        });
        let slice_pipeline = build_pipeline(
            &device, &layouts, &shader, target, "slice_vs", "slice_fs", true,
        );
        let marker_pipeline = build_pipeline(
            &device,
            &layouts,
            &shader,
            target,
            "marker_vs",
            "marker_fs",
            true,
        );
        let gizmo_pipeline = build_pipeline(
            &device, &layouts, &shader, target, "gizmo_vs", "gizmo_fs", false,
        );
        let ring_pipeline = build_pipeline(
            &device, &layouts, &shader, target, "ring_vs", "gizmo_fs", false,
        );

        let field_sampler = device.create_sampler(&wgpu::SamplerDescriptor {
            label: Some("field-sampler"),
            address_mode_u: wgpu::AddressMode::ClampToEdge,
            address_mode_v: wgpu::AddressMode::ClampToEdge,
            address_mode_w: wgpu::AddressMode::ClampToEdge,
            mag_filter: wgpu::FilterMode::Linear,
            min_filter: wgpu::FilterMode::Linear,
            ..Default::default()
        });

        let uniform_buf = device.create_buffer(&wgpu::BufferDescriptor {
            label: Some("scene-uniforms"),
            size: size_of::<SceneUniforms>() as u64,
            usage: wgpu::BufferUsages::UNIFORM | wgpu::BufferUsages::COPY_DST,
            mapped_at_creation: false,
        });
        let (color_tex, color_view) = create_color(&device, width, height);
        let (depth_tex, depth_view) = create_depth(&device, width, height, sample_count);
        let (msaa_tex, msaa_view) = create_msaa(&device, width, height, sample_count)
            .map_or((None, None), |(t, v)| (Some(t), Some(v)));
        let egui_textures = Arc::clone(&render_state.renderer);
        let texture_id = egui_textures.write().register_native_texture(
            &device,
            &color_view,
            wgpu::FilterMode::Linear,
        );

        let camera = Camera {
            pos: Vec3::ZERO,
            rot: Vec3::ZERO,
            pivot: Vec3::ZERO,
            fov: settings.fov,
            near: settings.near,
            far: settings.far,
            move_speed: settings.move_speed,
        };
        let mut renderer = Self {
            egui_textures,
            texture_id,
            width,
            height,
            sample_count,
            device,
            queue,
            slice_pipeline,
            marker_pipeline,
            gizmo_pipeline,
            ring_pipeline,
            field_pipeline,
            bind_group_layout,
            field_compute_layout,
            field_render_layout,
            field_sampler,
            uniform_buf,
            color_tex,
            color_view,
            depth_tex,
            depth_view,
            msaa_tex,
            msaa_view,
            field_tex: None,
            positions_buf: None,
            directions_buf: None,
            states_buf: None,
            bind_group: None,
            field_compute_bg: None,
            field_render_bg: None,
            uniforms: SceneUniforms::zeroed(),
            camera,
            initial_camera: camera,
            aspect: width as f32 / height as f32,
            num_trans: 0,
            show_markers: true,
            bg: wgpu::Color::BLACK,
            axis_range: [(0.0, 0.0); 3],
            slice_center: Vec3::ZERO,
            slice_rot: Vec3::ZERO,
            slice_size: Vec2::ZERO,
            texels_per_mm: settings.slice_resolution,
            gizmo: Gizmo::new(),
        };
        renderer.apply_settings(settings);
        renderer
    }

    pub(crate) fn apply_settings(&mut self, s: &Settings) {
        self.set_max_pressure(s.max_pressure);
        self.set_sound_speed(s.sound_speed);
        self.set_show_markers(s.show_markers);
        self.set_colormap(u32::from(s.colormap));
        self.set_background(s.bg);
        self.set_fov(s.fov);
        self.set_near(s.near);
        self.set_far(s.far);
        self.set_move_speed(s.move_speed);
        self.set_slice_resolution(s.slice_resolution);
    }

    #[must_use]
    pub(crate) fn texture_id(&self) -> egui::TextureId {
        self.texture_id
    }

    pub(crate) fn resize(&mut self, width: u32, height: u32) {
        let scale = (4.0e6 / (f64::from(width.max(1)) * f64::from(height.max(1))))
            .sqrt()
            .min(1.0);
        let to_dim = |px: u32| ((f64::from(px) * scale).round() as u32).clamp(1, 4096);
        let (width, height) = (to_dim(width), to_dim(height));
        if width == self.width && height == self.height {
            return;
        }
        self.width = width;
        self.height = height;

        self.color_tex.destroy();
        self.depth_tex.destroy();
        if let Some(msaa) = &self.msaa_tex {
            msaa.destroy();
        }
        let (color_tex, color_view) = create_color(&self.device, width, height);
        self.egui_textures
            .write()
            .update_egui_texture_from_wgpu_texture(
                &self.device,
                &color_view,
                wgpu::FilterMode::Linear,
                self.texture_id,
            );
        self.color_tex = color_tex;
        self.color_view = color_view;
        let (depth_tex, depth_view) = create_depth(&self.device, width, height, self.sample_count);
        self.depth_tex = depth_tex;
        self.depth_view = depth_view;
        let (msaa_tex, msaa_view) = create_msaa(&self.device, width, height, self.sample_count)
            .map_or((None, None), |(t, v)| (Some(t), Some(v)));
        self.msaa_tex = msaa_tex;
        self.msaa_view = msaa_view;

        self.aspect = width as f32 / height as f32;
    }

    pub(crate) fn set_geometry(&mut self, positions: &[[f32; 4]], directions: &[[f32; 4]]) {
        if positions.is_empty() {
            return;
        }
        self.num_trans = u32::try_from(positions.len()).unwrap_or(u32::MAX);

        let positions_buf = self
            .device
            .create_buffer_init(&wgpu::util::BufferInitDescriptor {
                label: Some("positions"),
                contents: bytemuck::cast_slice(positions),
                usage: wgpu::BufferUsages::STORAGE | wgpu::BufferUsages::COPY_DST,
            });
        let directions_buf = self
            .device
            .create_buffer_init(&wgpu::util::BufferInitDescriptor {
                label: Some("directions"),
                contents: bytemuck::cast_slice(directions),
                usage: wgpu::BufferUsages::STORAGE | wgpu::BufferUsages::COPY_DST,
            });
        let states_buf = self.device.create_buffer(&wgpu::BufferDescriptor {
            label: Some("states"),
            size: size_of_val(positions) as u64,
            usage: wgpu::BufferUsages::STORAGE | wgpu::BufferUsages::COPY_DST,
            mapped_at_creation: false,
        });
        self.bind_group = Some(self.device.create_bind_group(&wgpu::BindGroupDescriptor {
            label: Some("scene-bg"),
            layout: &self.bind_group_layout,
            entries: &[
                wgpu::BindGroupEntry {
                    binding: 0,
                    resource: self.uniform_buf.as_entire_binding(),
                },
                wgpu::BindGroupEntry {
                    binding: 1,
                    resource: positions_buf.as_entire_binding(),
                },
                wgpu::BindGroupEntry {
                    binding: 2,
                    resource: states_buf.as_entire_binding(),
                },
                wgpu::BindGroupEntry {
                    binding: 3,
                    resource: directions_buf.as_entire_binding(),
                },
            ],
        }));
        self.positions_buf = Some(positions_buf);
        self.directions_buf = Some(directions_buf);
        self.states_buf = Some(states_buf);

        self.configure_scene(positions);
    }

    fn configure_scene(&mut self, positions: &[[f32; 4]]) {
        let n = positions.len() as f32;
        let mut min = [f32::MAX; 3];
        let mut max = [f32::MIN; 3];
        let mut sum = [0.0f32; 3];
        for p in positions {
            for k in 0..3 {
                min[k] = min[k].min(p[k]);
                max[k] = max[k].max(p[k]);
                sum[k] += p[k];
            }
        }
        let center = [sum[0] / n, sum[1] / n, sum[2] / n];

        self.axis_range = [
            (min[0] - SLICE_MARGIN_MM, max[0] + SLICE_MARGIN_MM),
            (min[1] - SLICE_MARGIN_MM, max[1] + SLICE_MARGIN_MM),
            (SLICE_BOTTOM_MM, SLICE_BOTTOM_MM + SLICE_HEIGHT_MM),
        ];
        self.slice_rot = Vec3::ZERO;
        self.slice_size = Vec2::new(
            (self.axis_range[0].1 - self.axis_range[0].0).clamp(SLICE_MIN_MM, SLICE_MAX_MM),
            (self.axis_range[2].1 - self.axis_range[2].0).clamp(SLICE_MIN_MM, SLICE_MAX_MM),
        );
        self.slice_center = Vec3::new(
            f32::midpoint(self.axis_range[0].0, self.axis_range[0].1),
            f32::midpoint(self.axis_range[1].0, self.axis_range[1].1),
            f32::midpoint(self.axis_range[2].0, self.axis_range[2].1),
        );
        self.apply_slice();
        self.create_field();

        self.uniforms.marker_size = 4.5;
        self.uniforms.p0 = tixel_rs_pattern_holo::P0;
        self.uniforms.num_trans = self.num_trans;

        let extent = (max[0] - min[0]).max(max[1] - min[1]).max(SLICE_HEIGHT_MM);
        let pivot = Vec3::new(center[0], center[1], SLICE_HEIGHT_MM * 0.4);
        let dist = extent * 2.0 + 250.0;
        self.camera.pivot = pivot;
        self.camera.pos = pivot + Vec3::new(0.0, -0.955, 0.296).normalize() * dist;
        self.camera.aim_at_pivot();
        self.gizmo.len = dist * 0.2;
        self.initial_camera = self.camera;
    }

    pub(crate) fn set_states(&self, states: &[[f32; 4]]) {
        if let Some(buf) = &self.states_buf
            && states.len() == self.num_trans as usize
        {
            self.queue
                .write_buffer(buf, 0, bytemuck::cast_slice(states));
        }
    }

    pub(crate) fn render(&mut self) {
        let (Some(bind_group), Some(field_compute_bg), Some(field_render_bg)) = (
            &self.bind_group,
            &self.field_compute_bg,
            &self.field_render_bg,
        ) else {
            return;
        };

        self.gizmo.len = (self.camera.pos - self.camera.pivot).length() * 0.2;
        self.uniforms.gizmo_len = self.gizmo.len;
        self.uniforms.view_proj = self.camera.view_proj(self.aspect).to_cols_array_2d();
        self.uniforms.eye = self.camera.pos.extend(0.0).to_array();
        self.uniforms.active_axis = self.gizmo.active_axis_i32();
        self.queue
            .write_buffer(&self.uniform_buf, 0, bytemuck::bytes_of(&self.uniforms));

        let view = &self.color_view;
        let (attach_view, resolve_target) = match &self.msaa_view {
            Some(msaa) => (msaa, Some(view)),
            None => (view, None),
        };
        let mut encoder = self
            .device
            .create_command_encoder(&wgpu::CommandEncoderDescriptor { label: None });
        {
            let mut cpass = encoder.begin_compute_pass(&wgpu::ComputePassDescriptor {
                label: Some("field-pass"),
                timestamp_writes: None,
            });
            cpass.set_pipeline(&self.field_pipeline);
            cpass.set_bind_group(0, bind_group, &[]);
            cpass.set_bind_group(1, field_compute_bg, &[]);
            cpass.dispatch_workgroups(
                self.uniforms.slice_w.div_ceil(FIELD_WORKGROUP),
                self.uniforms.slice_h.div_ceil(FIELD_WORKGROUP),
                1,
            );
        }
        {
            let mut rpass = encoder.begin_render_pass(&wgpu::RenderPassDescriptor {
                label: Some("scene-pass"),
                color_attachments: &[Some(wgpu::RenderPassColorAttachment {
                    view: attach_view,
                    resolve_target,
                    depth_slice: None,
                    ops: wgpu::Operations {
                        load: wgpu::LoadOp::Clear(self.bg),
                        store: wgpu::StoreOp::Store,
                    },
                })],
                depth_stencil_attachment: Some(wgpu::RenderPassDepthStencilAttachment {
                    view: &self.depth_view,
                    depth_ops: Some(wgpu::Operations {
                        load: wgpu::LoadOp::Clear(1.0),
                        store: wgpu::StoreOp::Store,
                    }),
                    stencil_ops: None,
                }),
                timestamp_writes: None,
                occlusion_query_set: None,
                multiview_mask: None,
            });
            rpass.set_bind_group(0, bind_group, &[]);
            rpass.set_bind_group(1, field_render_bg, &[]);
            rpass.set_pipeline(&self.slice_pipeline);
            rpass.draw(0..6, 0..1);
            if self.show_markers {
                rpass.set_pipeline(&self.marker_pipeline);
                rpass.draw(0..6, 0..self.num_trans);
            }
            if self.gizmo.visible && self.gizmo.len > 0.0 {
                match self.gizmo.mode {
                    GizmoMode::Move => {
                        rpass.set_pipeline(&self.gizmo_pipeline);
                        rpass.draw(0..9, 0..3);
                    }
                    GizmoMode::Rotate => {
                        rpass.set_pipeline(&self.ring_pipeline);
                        rpass.draw(0..RING_SEGMENTS * 6, 0..3);
                    }
                }
            }
        }
        self.queue.submit([encoder.finish()]);
    }

    pub(crate) fn orbit(&mut self, dx: f32, dy: f32) {
        self.camera.orbit(dx, dy);
    }

    pub(crate) fn pan(&mut self, dx: f32, dy: f32) {
        self.camera.pan(dx, dy);
    }

    pub(crate) fn zoom(&mut self, delta: f32) {
        self.camera.dolly(delta);
    }

    pub(crate) fn reset_camera(&mut self) {
        self.camera.pos = self.initial_camera.pos;
        self.camera.rot = self.initial_camera.rot;
        self.camera.pivot = self.initial_camera.pivot;
    }

    pub(crate) fn set_fov(&mut self, deg: f32) {
        self.camera.fov = deg.clamp(5.0, 150.0);
    }

    pub(crate) fn set_near(&mut self, value: f32) {
        self.camera.near = value.max(0.01);
        self.camera.far = self.camera.far.max(self.camera.near + 1.0);
    }

    pub(crate) fn set_far(&mut self, value: f32) {
        self.camera.far = value.max(self.camera.near + 1.0);
    }

    pub(crate) fn set_move_speed(&mut self, value: f32) {
        self.camera.move_speed = value.max(0.0);
    }

    #[must_use]
    pub(crate) fn camera_pos(&self) -> [f32; 3] {
        self.camera.pos.to_array()
    }

    #[must_use]
    pub(crate) fn camera_rot(&self) -> [f32; 3] {
        self.camera.rot.to_array()
    }

    pub(crate) fn set_camera_pos(&mut self, axis: usize, value: f32) {
        if axis < 3 {
            let mut pos = self.camera.pos;
            pos[axis] = value;
            self.camera.set_pos(pos);
        }
    }

    pub(crate) fn set_camera_rot(&mut self, axis: usize, degrees: f32) {
        if axis < 3 {
            let mut rot = self.camera.rot;
            rot[axis] = degrees;
            self.camera.set_rot(rot);
        }
    }

    pub(crate) fn set_max_pressure(&mut self, value: f32) {
        self.uniforms.max_pressure = value.max(1.0);
    }

    pub(crate) fn set_sound_speed(&mut self, value: f32) {
        self.uniforms.sound_speed = value.max(1.0);
    }

    pub(crate) fn set_colormap(&mut self, index: u32) {
        self.uniforms.colormap = index;
    }

    pub(crate) fn set_show_markers(&mut self, show: bool) {
        self.show_markers = show;
    }

    pub(crate) fn set_background(&mut self, rgb: [f32; 3]) {
        self.bg = wgpu::Color {
            r: f64::from(rgb[0]),
            g: f64::from(rgb[1]),
            b: f64::from(rgb[2]),
            a: 1.0,
        };
    }

    pub(crate) fn set_gizmo_visible(&mut self, visible: bool) {
        self.gizmo.set_visible(visible);
    }

    pub(crate) fn set_gizmo_mode(&mut self, mode: GizmoMode) {
        self.gizmo.set_mode(mode);
    }

    pub(crate) fn pick_gizmo_axis(&self, ndc: Vec2) -> Option<usize> {
        self.bind_group.as_ref()?;
        let (o, rd) = self.camera.ray(ndc, self.aspect);
        self.gizmo.pick(self.slice_center, self.rotation(), o, rd)
    }

    pub(crate) fn set_hover(&mut self, ndc: Vec2) {
        let (o, rd) = self.camera.ray(ndc, self.aspect);
        self.gizmo
            .set_hover(self.slice_center, self.rotation(), o, rd);
    }

    pub(crate) fn begin_gizmo_drag(&mut self, axis: usize, ndc: Vec2) {
        let (o, rd) = self.camera.ray(ndc, self.aspect);
        self.gizmo
            .begin_drag(axis, self.slice_center, self.rotation(), o, rd);
    }

    pub(crate) fn update_gizmo_drag(&mut self, ndc: Vec2, snap: bool) {
        let (o, rd) = self.camera.ray(ndc, self.aspect);
        if let Some(update) = self.gizmo.update_drag(o, rd, snap) {
            match update {
                DragUpdate::Translate(c) => self.slice_center = Vec3::from_array(c),
                DragUpdate::Rotate(r) => self.slice_rot = Vec3::from_array(r),
            }
            self.apply_slice();
        }
    }

    pub(crate) fn end_gizmo_drag(&mut self) {
        self.gizmo.end_drag();
    }
}
