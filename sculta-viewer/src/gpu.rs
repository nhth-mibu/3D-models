//! GPU-accelerated 3D viewport via `iced`'s `wgpu` backend, with automatic
//! fallback to the CPU software rasterizer when running on `tiny-skia`.

use std::cell::{Cell, RefCell};
use std::sync::Arc;

use iced::advanced::layout::{self, Layout};
use iced::advanced::widget::tree::Tree;
use iced::advanced::{image as adv_image, mouse, renderer, Widget};
use iced::widget::shader::{self, Viewport};
use iced::widget::{image, Shader};
use iced::{wgpu, Element, Length, Point, Rectangle, Size, Theme};

use crate::render::{self, Camera, RenderBuffers, Shading, ViewMesh, FOV_Y, MAX_RENDER_DIM};

#[derive(PartialEq, Eq, Clone, Copy)]
pub struct FrameKey {
    pub w: u32,
    pub h: u32,
    pub cam_bits: [u32; 6],
    pub shading: Shading,
    pub generation: u64,
}

/// Column-major perspective view-projection matrix for Z-up right-handed world space
/// targeting WebGPU NDC (`x, y in [-1, 1]`, `z in [0, 1]`).
pub fn view_proj_matrix(cam: &Camera, aspect: f32) -> [[f32; 4]; 4] {
    let (eye, right, up, fwd) = cam.basis();
    let f = 1.0 / (FOV_Y * 0.5).tan();
    let aspect = aspect.max(1e-3);
    let sx = f / aspect;
    let sy = f;
    let near = (cam.distance * 1e-3).max(1e-5);
    let far = (cam.distance * 100.0).max(near + 1.0);
    let a = far / (far - near);
    let b = -(far * near) / (far - near);

    let dot = |u: [f32; 3], v: [f32; 3]| u[0] * v[0] + u[1] * v[1] + u[2] * v[2];
    let r_eye = dot(right, eye);
    let u_eye = dot(up, eye);
    let f_eye = dot(fwd, eye);

    [
        [sx * right[0], sy * up[0], a * fwd[0], fwd[0]],
        [sx * right[1], sy * up[1], a * fwd[1], fwd[1]],
        [sx * right[2], sy * up[2], a * fwd[2], fwd[2]],
        [-sx * r_eye, -sy * u_eye, b - a * f_eye, -f_eye],
    ]
}

fn pack_uniforms(cam: &Camera, aspect: f32, is_srgb: bool) -> [u8; 128] {
    let mat = view_proj_matrix(cam, aspect);
    let (_, right, up, fwd) = cam.basis();
    let mut out = [0u8; 128];
    let mut off = 0usize;
    let mut write_f32 = |v: f32| {
        out[off..off + 4].copy_from_slice(&v.to_ne_bytes());
        off += 4;
    };
    for col in mat {
        for v in col {
            write_f32(v);
        }
    }
    for v in [right[0], right[1], right[2], 0.0] {
        write_f32(v);
    }
    for v in [up[0], up[1], up[2], 0.0] {
        write_f32(v);
    }
    for v in [fwd[0], fwd[1], fwd[2], 0.0] {
        write_f32(v);
    }
    let srgb_flag: u32 = u32::from(is_srgb);
    for w in [srgb_flag, 0u32, 0u32, 0u32] {
        out[off..off + 4].copy_from_slice(&w.to_ne_bytes());
        off += 4;
    }
    debug_assert_eq!(off, 128);
    out
}

#[derive(Debug)]
struct ScenePrimitive {
    mesh: Option<Arc<ViewMesh>>,
    generation: u64,
    camera: Camera,
    shading: Shading,
    closed: bool,
}

struct GpuBuf {
    buffer: wgpu::Buffer,
    count: u32,
}

pub struct ScenePipeline {
    format_is_srgb: bool,
    uniform_buf: wgpu::Buffer,
    bind_group: wgpu::BindGroup,
    bg_pipeline: wgpu::RenderPipeline,
    solid_cull_pipeline: wgpu::RenderPipeline,
    solid_twosided_pipeline: wgpu::RenderPipeline,
    line_pipeline: wgpu::RenderPipeline,
    depth_size: (u32, u32),
    depth_view: Option<wgpu::TextureView>,
    solid_key: Option<(u64, bool)>,
    solid_buf: Option<GpuBuf>,
    wire_gen: Option<u64>,
    wire_buf: Option<GpuBuf>,
    grid_buf: Option<GpuBuf>,
}

fn create_depth_view(device: &wgpu::Device, width: u32, height: u32) -> wgpu::TextureView {
    let tex = device.create_texture(&wgpu::TextureDescriptor {
        label: Some("sculta-viewer.depth"),
        size: wgpu::Extent3d {
            width: width.max(1),
            height: height.max(1),
            depth_or_array_layers: 1,
        },
        mip_level_count: 1,
        sample_count: 1,
        dimension: wgpu::TextureDimension::D2,
        format: wgpu::TextureFormat::Depth32Float,
        usage: wgpu::TextureUsages::RENDER_ATTACHMENT,
        view_formats: &[],
    });
    tex.create_view(&wgpu::TextureViewDescriptor::default())
}

fn upload_vertex_buffer(
    device: &wgpu::Device,
    label: &str,
    bytes: &[u8],
    count: u32,
) -> Option<GpuBuf> {
    if bytes.is_empty() || count == 0 {
        return None;
    }
    let buffer = device.create_buffer(&wgpu::BufferDescriptor {
        label: Some(label),
        size: bytes.len() as u64,
        usage: wgpu::BufferUsages::VERTEX | wgpu::BufferUsages::COPY_DST,
        mapped_at_creation: true,
    });
    buffer.slice(..).get_mapped_range_mut().copy_from_slice(bytes);
    buffer.unmap();
    Some(GpuBuf { buffer, count })
}

impl shader::Pipeline for ScenePipeline {
    fn new(device: &wgpu::Device, _queue: &wgpu::Queue, format: wgpu::TextureFormat) -> Self {
        let shader = device.create_shader_module(wgpu::ShaderModuleDescriptor {
            label: Some("sculta-viewer.shader"),
            source: wgpu::ShaderSource::Wgsl(include_str!("shader.wgsl").into()),
        });

        let bind_group_layout = device.create_bind_group_layout(&wgpu::BindGroupLayoutDescriptor {
            label: Some("sculta-viewer.uniforms_layout"),
            entries: &[wgpu::BindGroupLayoutEntry {
                binding: 0,
                visibility: wgpu::ShaderStages::VERTEX_FRAGMENT,
                ty: wgpu::BindingType::Buffer {
                    ty: wgpu::BufferBindingType::Uniform,
                    has_dynamic_offset: false,
                    min_binding_size: wgpu::BufferSize::new(128),
                },
                count: None,
            }],
        });

        let uniform_buf = device.create_buffer(&wgpu::BufferDescriptor {
            label: Some("sculta-viewer.uniforms"),
            size: 128,
            usage: wgpu::BufferUsages::UNIFORM | wgpu::BufferUsages::COPY_DST,
            mapped_at_creation: false,
        });

        let bind_group = device.create_bind_group(&wgpu::BindGroupDescriptor {
            label: Some("sculta-viewer.uniforms_bg"),
            layout: &bind_group_layout,
            entries: &[wgpu::BindGroupEntry {
                binding: 0,
                resource: uniform_buf.as_entire_binding(),
            }],
        });

        let pipeline_layout = device.create_pipeline_layout(&wgpu::PipelineLayoutDescriptor {
            label: Some("sculta-viewer.pipeline_layout"),
            bind_group_layouts: &[&bind_group_layout],
            push_constant_ranges: &[],
        });

        let color_target = [Some(wgpu::ColorTargetState {
            format,
            blend: Some(wgpu::BlendState::REPLACE),
            write_mask: wgpu::ColorWrites::ALL,
        })];

        let bg_pipeline = device.create_render_pipeline(&wgpu::RenderPipelineDescriptor {
            label: Some("sculta-viewer.bg_pipeline"),
            layout: Some(&pipeline_layout),
            vertex: wgpu::VertexState {
                module: &shader,
                entry_point: Some("vs_bg"),
                buffers: &[],
                compilation_options: wgpu::PipelineCompilationOptions::default(),
            },
            fragment: Some(wgpu::FragmentState {
                module: &shader,
                entry_point: Some("fs_bg"),
                targets: &color_target,
                compilation_options: wgpu::PipelineCompilationOptions::default(),
            }),
            primitive: wgpu::PrimitiveState {
                topology: wgpu::PrimitiveTopology::TriangleList,
                ..Default::default()
            },
            depth_stencil: Some(wgpu::DepthStencilState {
                format: wgpu::TextureFormat::Depth32Float,
                depth_write_enabled: false,
                depth_compare: wgpu::CompareFunction::Always,
                stencil: wgpu::StencilState::default(),
                bias: wgpu::DepthBiasState::default(),
            }),
            multisample: wgpu::MultisampleState::default(),
            multiview: None,
            cache: None,
        });

        let solid_attrs = wgpu::vertex_attr_array!(
            0 => Float32x3,
            1 => Float32x3,
            2 => Float32x3,
            3 => Float32x3,
            4 => Float32x3,
        );
        let solid_layout = wgpu::VertexBufferLayout {
            array_stride: 60,
            step_mode: wgpu::VertexStepMode::Vertex,
            attributes: &solid_attrs,
        };

        let make_solid_pipeline = |label: &str, cull_mode: Option<wgpu::Face>| {
            device.create_render_pipeline(&wgpu::RenderPipelineDescriptor {
                label: Some(label),
                layout: Some(&pipeline_layout),
                vertex: wgpu::VertexState {
                    module: &shader,
                    entry_point: Some("vs_solid"),
                    buffers: std::slice::from_ref(&solid_layout),
                    compilation_options: wgpu::PipelineCompilationOptions::default(),
                },
                fragment: Some(wgpu::FragmentState {
                    module: &shader,
                    entry_point: Some("fs_solid"),
                    targets: &color_target,
                    compilation_options: wgpu::PipelineCompilationOptions::default(),
                }),
                primitive: wgpu::PrimitiveState {
                    topology: wgpu::PrimitiveTopology::TriangleList,
                    front_face: wgpu::FrontFace::Ccw,
                    cull_mode,
                    ..Default::default()
                },
                depth_stencil: Some(wgpu::DepthStencilState {
                    format: wgpu::TextureFormat::Depth32Float,
                    depth_write_enabled: true,
                    depth_compare: wgpu::CompareFunction::Less,
                    stencil: wgpu::StencilState::default(),
                    bias: wgpu::DepthBiasState::default(),
                }),
                multisample: wgpu::MultisampleState::default(),
                multiview: None,
                cache: None,
            })
        };

        let solid_cull_pipeline =
            make_solid_pipeline("sculta-viewer.solid_cull", Some(wgpu::Face::Back));
        let solid_twosided_pipeline =
            make_solid_pipeline("sculta-viewer.solid_twosided", None);

        let line_attrs = wgpu::vertex_attr_array!(
            0 => Float32x3,
            1 => Float32x3,
        );
        let line_layout = wgpu::VertexBufferLayout {
            array_stride: 24,
            step_mode: wgpu::VertexStepMode::Vertex,
            attributes: &line_attrs,
        };

        let line_pipeline = device.create_render_pipeline(&wgpu::RenderPipelineDescriptor {
            label: Some("sculta-viewer.line_pipeline"),
            layout: Some(&pipeline_layout),
            vertex: wgpu::VertexState {
                module: &shader,
                entry_point: Some("vs_line"),
                buffers: &[line_layout],
                compilation_options: wgpu::PipelineCompilationOptions::default(),
            },
            fragment: Some(wgpu::FragmentState {
                module: &shader,
                entry_point: Some("fs_line"),
                targets: &color_target,
                compilation_options: wgpu::PipelineCompilationOptions::default(),
            }),
            primitive: wgpu::PrimitiveState {
                topology: wgpu::PrimitiveTopology::LineList,
                ..Default::default()
            },
            depth_stencil: Some(wgpu::DepthStencilState {
                format: wgpu::TextureFormat::Depth32Float,
                depth_write_enabled: false,
                depth_compare: wgpu::CompareFunction::LessEqual,
                stencil: wgpu::StencilState::default(),
                bias: wgpu::DepthBiasState::default(),
            }),
            multisample: wgpu::MultisampleState::default(),
            multiview: None,
            cache: None,
        });

        Self {
            format_is_srgb: format.is_srgb(),
            uniform_buf,
            bind_group,
            bg_pipeline,
            solid_cull_pipeline,
            solid_twosided_pipeline,
            line_pipeline,
            depth_size: (0, 0),
            depth_view: None,
            solid_key: None,
            solid_buf: None,
            wire_gen: None,
            wire_buf: None,
            grid_buf: None,
        }
    }
}

impl shader::Primitive for ScenePrimitive {
    type Pipeline = ScenePipeline;

    fn prepare(
        &self,
        pipeline: &mut Self::Pipeline,
        device: &wgpu::Device,
        queue: &wgpu::Queue,
        bounds: &Rectangle,
        viewport: &Viewport,
    ) {
        let phys = viewport.physical_size();
        if phys.width == 0 || phys.height == 0 {
            return;
        }
        if pipeline.depth_size != (phys.width, phys.height) {
            pipeline.depth_view = Some(create_depth_view(device, phys.width, phys.height));
            pipeline.depth_size = (phys.width, phys.height);
        }

        let scale = viewport.scale_factor();
        let phys_rect = Rectangle::new(
            Point::ORIGIN,
            Size::new(phys.width as f32, phys.height as f32),
        );
        let clip_size = (*bounds * scale)
            .intersection(&phys_rect)
            .map(|r| r.size())
            .unwrap_or(bounds.size());
        let aspect = (clip_size.width / clip_size.height.max(1.0)).max(1e-3);

        let uni = pack_uniforms(&self.camera, aspect, pipeline.format_is_srgb);
        queue.write_buffer(&pipeline.uniform_buf, 0, &uni);

        let Some(mesh) = &self.mesh else {
            pipeline.solid_buf = None;
            pipeline.wire_buf = None;
            pipeline.grid_buf = None;
            pipeline.solid_key = None;
            pipeline.wire_gen = None;
            return;
        };

        if pipeline.wire_gen != Some(self.generation) {
            let (wbytes, wcount) = mesh.wireframe_vertices_packed();
            pipeline.wire_buf = upload_vertex_buffer(device, "sculta-viewer.wire", &wbytes, wcount);
            let (gbytes, gcount) = mesh.grid_vertices_packed();
            pipeline.grid_buf = upload_vertex_buffer(device, "sculta-viewer.grid", &gbytes, gcount);
            pipeline.wire_gen = Some(self.generation);
        }

        if self.shading != Shading::Wireframe {
            let flat = self.shading == Shading::Flat;
            let key = (self.generation, flat);
            if pipeline.solid_key != Some(key) {
                let (sbytes, scount) = mesh.solid_vertices_packed(flat);
                pipeline.solid_buf =
                    upload_vertex_buffer(device, "sculta-viewer.solid", &sbytes, scount);
                pipeline.solid_key = Some(key);
            }
        }
    }

    fn render(
        &self,
        pipeline: &Self::Pipeline,
        encoder: &mut wgpu::CommandEncoder,
        target: &wgpu::TextureView,
        clip_bounds: &Rectangle<u32>,
    ) {
        if clip_bounds.width == 0 || clip_bounds.height == 0 {
            return;
        }
        let Some(depth_view) = &pipeline.depth_view else {
            return;
        };

        let mut pass = encoder.begin_render_pass(&wgpu::RenderPassDescriptor {
            label: Some("sculta-viewer.3d_pass"),
            color_attachments: &[Some(wgpu::RenderPassColorAttachment {
                view: target,
                depth_slice: None,
                resolve_target: None,
                ops: wgpu::Operations {
                    load: wgpu::LoadOp::Load,
                    store: wgpu::StoreOp::Store,
                },
            })],
            depth_stencil_attachment: Some(wgpu::RenderPassDepthStencilAttachment {
                view: depth_view,
                depth_ops: Some(wgpu::Operations {
                    load: wgpu::LoadOp::Clear(1.0),
                    store: wgpu::StoreOp::Store,
                }),
                stencil_ops: None,
            }),
            timestamp_writes: None,
            occlusion_query_set: None,
        });

        pass.set_viewport(
            clip_bounds.x as f32,
            clip_bounds.y as f32,
            clip_bounds.width as f32,
            clip_bounds.height as f32,
            0.0,
            1.0,
        );
        pass.set_scissor_rect(
            clip_bounds.x,
            clip_bounds.y,
            clip_bounds.width,
            clip_bounds.height,
        );
        pass.set_bind_group(0, &pipeline.bind_group, &[]);

        pass.set_pipeline(&pipeline.bg_pipeline);
        pass.draw(0..3, 0..1);

        match self.shading {
            Shading::Wireframe => {
                pass.set_pipeline(&pipeline.line_pipeline);
                if let Some(grid) = &pipeline.grid_buf {
                    pass.set_vertex_buffer(0, grid.buffer.slice(..));
                    pass.draw(0..grid.count, 0..1);
                }
                if let Some(wire) = &pipeline.wire_buf {
                    pass.set_vertex_buffer(0, wire.buffer.slice(..));
                    pass.draw(0..wire.count, 0..1);
                }
            }
            Shading::Smooth | Shading::Flat => {
                if let Some(solid) = &pipeline.solid_buf {
                    let solid_pipe = if self.closed {
                        &pipeline.solid_cull_pipeline
                    } else {
                        &pipeline.solid_twosided_pipeline
                    };
                    pass.set_pipeline(solid_pipe);
                    pass.set_vertex_buffer(0, solid.buffer.slice(..));
                    pass.draw(0..solid.count, 0..1);
                }
                if let Some(grid) = &pipeline.grid_buf {
                    pass.set_pipeline(&pipeline.line_pipeline);
                    pass.set_vertex_buffer(0, grid.buffer.slice(..));
                    pass.draw(0..grid.count, 0..1);
                }
            }
        }
    }
}

struct SceneProgram {
    mesh: Option<Arc<ViewMesh>>,
    generation: u64,
    camera: Camera,
    shading: Shading,
}

impl<Message> shader::Program<Message> for SceneProgram {
    type State = ();
    type Primitive = ScenePrimitive;

    fn draw(
        &self,
        _state: &Self::State,
        _cursor: mouse::Cursor,
        _bounds: Rectangle,
    ) -> Self::Primitive {
        let closed = self.mesh.as_ref().is_some_and(|m| m.is_closed());
        ScenePrimitive {
            mesh: self.mesh.clone(),
            generation: self.generation,
            camera: self.camera,
            shading: self.shading,
            closed,
        }
    }
}

/// Viewport widget that draws via `wgpu` when a GPU adapter is active and
/// transparently falls back to the CPU software rasterizer on `tiny-skia`.
pub struct ViewportWidget<'a, Message> {
    gpu_shader: Shader<Message, SceneProgram>,
    mesh: Option<Arc<ViewMesh>>,
    camera: Camera,
    shading: Shading,
    generation: u64,
    interactive: bool,
    view_size: &'a Cell<Size>,
    frame_cache: &'a RefCell<Option<(FrameKey, image::Handle)>>,
    buffers: &'a RefCell<RenderBuffers>,
    using_gpu: &'a Cell<Option<bool>>,
}

impl<'a, Message: 'a> ViewportWidget<'a, Message> {
    #[allow(clippy::too_many_arguments)]
    pub fn element(
        mesh: Option<Arc<ViewMesh>>,
        camera: Camera,
        shading: Shading,
        generation: u64,
        interactive: bool,
        view_size: &'a Cell<Size>,
        frame_cache: &'a RefCell<Option<(FrameKey, image::Handle)>>,
        buffers: &'a RefCell<RenderBuffers>,
        using_gpu: &'a Cell<Option<bool>>,
    ) -> Element<'a, Message> {
        let gpu_shader = Shader::new(SceneProgram {
            mesh: mesh.clone(),
            generation,
            camera,
            shading,
        })
        .width(Length::Fill)
        .height(Length::Fill);

        Element::new(Self {
            gpu_shader,
            mesh,
            camera,
            shading,
            generation,
            interactive,
            view_size,
            frame_cache,
            buffers,
            using_gpu,
        })
    }
}

impl<Message> Widget<Message, Theme, iced::Renderer> for ViewportWidget<'_, Message> {
    fn size(&self) -> Size<Length> {
        Size::new(Length::Fill, Length::Fill)
    }

    fn children(&self) -> Vec<Tree> {
        vec![Tree::new(
            &self.gpu_shader as &dyn Widget<Message, Theme, iced::Renderer>,
        )]
    }

    fn diff(&self, tree: &mut Tree) {
        tree.diff_children(&[
            &self.gpu_shader as &dyn Widget<Message, Theme, iced::Renderer>
        ]);
    }

    fn layout(
        &mut self,
        _tree: &mut Tree,
        _renderer: &iced::Renderer,
        limits: &layout::Limits,
    ) -> layout::Node {
        let node = layout::atomic(limits, Length::Fill, Length::Fill);
        self.view_size.set(node.size());
        node
    }

    fn draw(
        &self,
        tree: &Tree,
        renderer: &mut iced::Renderer,
        theme: &Theme,
        style: &renderer::Style,
        layout: Layout<'_>,
        cursor: mouse::Cursor,
        viewport: &Rectangle,
    ) {
        match renderer {
            iced::Renderer::Primary(_) => {
                self.using_gpu.set(Some(true));
                self.gpu_shader.draw(
                    &tree.children[0],
                    renderer,
                    theme,
                    style,
                    layout,
                    cursor,
                    viewport,
                );
            }
            iced::Renderer::Secondary(_) => {
                self.using_gpu.set(Some(false));
                let bounds = layout.bounds();
                let ss = if self.interactive { 1.0 } else { 2.0 };
                let (w, h) = render::cap_dimensions(
                    (bounds.width * ss).max(1.0) as u32,
                    (bounds.height * ss).max(1.0) as u32,
                    MAX_RENDER_DIM,
                );
                let key = FrameKey {
                    w,
                    h,
                    cam_bits: self.camera.key_bits(),
                    shading: self.shading,
                    generation: self.generation,
                };
                let mut cache = self.frame_cache.borrow_mut();
                let handle = match &*cache {
                    Some((k, h)) if *k == key => h.clone(),
                    _ => {
                        let mut bufs = self.buffers.borrow_mut();
                        let px = render::render_into(
                            &mut bufs,
                            self.mesh.as_deref(),
                            &self.camera,
                            self.shading,
                            w,
                            h,
                        );
                        let h = image::Handle::from_rgba(w, h, px);
                        *cache = Some((key, h.clone()));
                        h
                    }
                };
                <iced::Renderer as adv_image::Renderer>::draw_image(
                    renderer,
                    adv_image::Image {
                        handle,
                        border_radius: Default::default(),
                        filter_method: image::FilterMethod::Linear,
                        rotation: iced::Radians(0.0),
                        opacity: 1.0,
                        snap: true,
                    },
                    bounds,
                    bounds,
                );
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn mul_mat4_vec4(m: [[f32; 4]; 4], v: [f32; 4]) -> [f32; 4] {
        [
            m[0][0] * v[0] + m[1][0] * v[1] + m[2][0] * v[2] + m[3][0] * v[3],
            m[0][1] * v[0] + m[1][1] * v[1] + m[2][1] * v[2] + m[3][1] * v[3],
            m[0][2] * v[0] + m[1][2] * v[1] + m[2][2] * v[2] + m[3][2] * v[3],
            m[0][3] * v[0] + m[1][3] * v[1] + m[2][3] * v[2] + m[3][3] * v[3],
        ]
    }

    #[test]
    fn view_proj_projects_front_ccw_face_in_ndc() {
        let cam = Camera {
            yaw: -90f32.to_radians(),
            pitch: 0.0,
            distance: 10.0,
            target: [0.0, 0.0, 0.0],
        };
        let vp = view_proj_matrix(&cam, 1.5);
        // Front face at y = -1: (-1,-1,-1) -> (+1,-1,-1) -> (+1,-1,+1) is CCW from -Y.
        let pts = [
            [-1.0, -1.0, -1.0, 1.0],
            [1.0, -1.0, -1.0, 1.0],
            [1.0, -1.0, 1.0, 1.0],
        ];
        let mut ndc = [[0.0f32; 3]; 3];
        for (i, p) in pts.iter().enumerate() {
            let c = mul_mat4_vec4(vp, *p);
            assert!(c[3] > 0.0);
            ndc[i] = [c[0] / c[3], c[1] / c[3], c[2] / c[3]];
            assert!(
                ndc[i][2] > 0.0 && ndc[i][2] < 1.0,
                "ndc depth out of [0,1]: {}",
                ndc[i][2]
            );
        }
        let area = (ndc[1][0] - ndc[0][0]) * (ndc[2][1] - ndc[0][1])
            - (ndc[2][0] - ndc[0][0]) * (ndc[1][1] - ndc[0][1]);
        assert!(area > 0.0, "expected CCW winding in NDC, got area={area}");
    }

    #[test]
    fn packed_gpu_buffers_have_exact_strides() {
        let mut scene = sculta_core::Scene::new();
        sculta_lang::eval_script(&mut scene, sculta_lang::Dialect::Pipe, "b = box(2, 3, 4)")
            .expect("eval");
        let mesh = scene.merged_scene_mesh().expect("mesh");
        let vm = ViewMesh::from_mesh(&mesh).expect("vm");

        for flat in [false, true] {
            let (bytes, count) = vm.solid_vertices_packed(flat);
            assert_eq!(count as usize, vm.triangle_count() * 3);
            assert_eq!(bytes.len(), count as usize * 60);
        }
        let (wbytes, wcount) = vm.wireframe_vertices_packed();
        assert!(wcount > 0);
        assert_eq!(wbytes.len(), wcount as usize * 24);

        let (gbytes, gcount) = vm.grid_vertices_packed();
        assert!(gcount > 0);
        assert_eq!(gbytes.len(), gcount as usize * 24);
    }

    #[test]
    fn line_bias_preserves_homogeneous_z_straddling_clip() {
        let wgsl = include_str!("shader.wgsl");
        assert!(
            wgsl.contains("clip.z -= 0.0002 * clip.w;"),
            "vs_line must subtract homogeneous depth bias without clamping"
        );
        assert!(
            !wgsl.contains("max(clip.z"),
            "vs_line must not clamp clip.z with max(..., 0.0)"
        );

        let cam = Camera {
            yaw: -90f32.to_radians(),
            pitch: 0.0,
            distance: 10.0,
            target: [0.0, 0.0, 0.0],
        };
        let vp = view_proj_matrix(&cam, 1.5);
        // Eye is at y = -10 looking toward +Y: y = -5 is 5 units in front, y = -13 is 3 units behind.
        let mut a = mul_mat4_vec4(vp, [0.0, -5.0, 0.0, 1.0]);
        let mut b = mul_mat4_vec4(vp, [0.0, -13.0, 0.0, 1.0]);
        a[2] -= 0.0002 * a[3];
        b[2] -= 0.0002 * b[3];

        assert!(a[3] > 0.0 && a[2] > 0.0 && a[2] < a[3]);
        assert!(b[3] < 0.0 && b[2] < 0.0);

        // Homogeneous near/far plane clip intervals: clip.z >= 0 and clip.z <= clip.w.
        let mut t0 = 0.0f32;
        let mut t1 = 1.0f32;
        for (p0, d) in [(a[2], b[2] - a[2]), (a[3] - a[2], (b[3] - b[2]) - (a[3] - a[2]))] {
            if d.abs() < 1e-12 {
                assert!(p0 >= 0.0);
            } else {
                let r = -p0 / d;
                if d > 0.0 {
                    t0 = t0.max(r);
                } else {
                    t1 = t1.min(r);
                }
            }
        }
        assert!(
            t0 < 0.01 && t1 > 0.5,
            "expected visible front span (~0..0.6), got t=[{t0}, {t1}]"
        );
    }
}
