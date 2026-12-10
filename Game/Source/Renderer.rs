use bytemuck::{Pod, Zeroable};
use glam::{Mat4, Vec3};
use std::sync::Arc;
use wgpu::util::DeviceExt;
use winit::window::Window;

use crate::character_asset::{CharacterAsset, SkinnedVertex, MAX_BONES};
use crate::game_objects::terrain_object::{TerrainObject, TERRAIN_GRID_SIZE};
use crate::game_settings::ShadowQuality;
use crate::render_culling::Frustum;
use crate::system_info::GpuInfo;
use crate::user_interface::{build_font_atlas, UiDrawList, UiVertex};

const CASCADE_SPLITS: [f32; 3] = [22.0, 65.0, 160.0];
const SUN_DIR: Vec3 = Vec3::new(0.55, 0.80, 0.35);

fn shadow_resolution(quality: ShadowQuality) -> u32 {
    match quality {
        ShadowQuality::Low => 512,
        ShadowQuality::Medium => 1024,
        ShadowQuality::High => 2048,
    }
}

const HDR_FORMAT: wgpu::TextureFormat = wgpu::TextureFormat::Rgba16Float;

#[derive(Clone, Copy, Debug)]
pub struct PostProcessSettings {
    pub sky_enabled: bool,
    pub time_of_day: f32,
    pub sun_size: f32,
    pub cloud_density: f32,
    pub fresnel_strength: f32,
    pub ssao_enabled: bool,
    pub ssao_radius: f32,
    pub ssao_bias: f32,
    pub ssao_intensity: f32,
    pub bloom_enabled: bool,
    pub bloom_threshold: f32,
    pub bloom_intensity: f32,
    pub dof_enabled: bool,
    pub dof_focus_dist: f32,
    pub dof_focus_range: f32,
    pub dof_strength: f32,
    pub fog_enabled: bool,
    pub fog_start: f32,
    pub fog_end: f32,
    pub fog_density: f32,
    pub exposure: f32,
    pub contrast: f32,
    pub saturation: f32,
    pub vignette: f32,
}

impl Default for PostProcessSettings {
    fn default() -> Self {
        Self {
            sky_enabled: true,
            time_of_day: 10.5,
            sun_size: 1.0,
            cloud_density: 0.55,
            fresnel_strength: 0.14,
            ssao_enabled: true,
            ssao_radius: 1.1,
            ssao_bias: 0.025,
            ssao_intensity: 0.55,
            bloom_enabled: true,
            bloom_threshold: 0.85,
            bloom_intensity: 0.30,
            dof_enabled: true,
            dof_focus_dist: 12.0,
            dof_focus_range: 45.0,
            dof_strength: 0.30,
            fog_enabled: true,
            fog_start: 70.0,
            fog_end: 320.0,
            fog_density: 0.85,
            exposure: 1.15,
            contrast: 1.06,
            saturation: 1.10,
            vignette: 0.25,
        }
    }
}

impl PostProcessSettings {
    pub fn sun_direction(&self) -> Vec3 {
        let angle = ((self.time_of_day - 6.0) / 24.0) * std::f32::consts::TAU;
        Vec3::new(angle.cos() * 0.85, angle.sin(), 0.35).normalize()
    }
}

#[repr(C)]
#[derive(Copy, Clone, Pod, Zeroable)]
struct SkyUniform {
    inv_view_proj: [[f32; 4]; 4],
    camera_pos: [f32; 4],
    sun_dir: [f32; 4],
    params: [f32; 4],
}

#[repr(C)]
#[derive(Copy, Clone, Pod, Zeroable)]
struct SsaoUniform {
    inv_proj: [[f32; 4]; 4],
    proj: [[f32; 4]; 4],
    screen_size: [f32; 4],
    params: [f32; 4],
}

#[repr(C)]
#[derive(Copy, Clone, Pod, Zeroable)]
struct BloomUniform {
    texel_dir: [f32; 4],
}

#[repr(C)]
#[derive(Copy, Clone, Pod, Zeroable)]
struct PostUniform {
    inv_proj: [[f32; 4]; 4],
    sun_dir: [f32; 4],
    screen_size: [f32; 4],
    fog_params: [f32; 4],
    dof_params: [f32; 4],
    color_params: [f32; 4],
    fx_params: [f32; 4],
}

struct PostProcessTargets {
    scene_color_view: wgpu::TextureView,
    ssao_view: wgpu::TextureView,
    bloom_a_view: wgpu::TextureView,
    bloom_b_view: wgpu::TextureView,
    ssao_bg: wgpu::BindGroup,
    bloom_prefilter_bg: wgpu::BindGroup,
    bloom_blur_h_bg: wgpu::BindGroup,
    bloom_blur_v_bg: wgpu::BindGroup,
    post_bg: wgpu::BindGroup,
}

#[repr(C)]
#[derive(Copy, Clone, Pod, Zeroable)]
pub struct Vertex {
    pub position: [f32; 3],
    pub normal: [f32; 3],
    pub color: [f32; 3],
}

impl Vertex {
    pub fn layout() -> wgpu::VertexBufferLayout<'static> {
        wgpu::VertexBufferLayout {
            array_stride: std::mem::size_of::<Vertex>() as wgpu::BufferAddress,
            step_mode: wgpu::VertexStepMode::Vertex,
            attributes: &[
                wgpu::VertexAttribute {
                    offset: 0,
                    shader_location: 0,
                    format: wgpu::VertexFormat::Float32x3,
                },
                wgpu::VertexAttribute {
                    offset: 12,
                    shader_location: 1,
                    format: wgpu::VertexFormat::Float32x3,
                },
                wgpu::VertexAttribute {
                    offset: 24,
                    shader_location: 2,
                    format: wgpu::VertexFormat::Float32x3,
                },
            ],
        }
    }
}

#[repr(C)]
#[derive(Copy, Clone, Pod, Zeroable)]
pub struct InstanceRaw {
    pub model: [[f32; 4]; 4],
    pub tint: [f32; 4],
}

impl InstanceRaw {
    pub fn from_matrix(mat: Mat4, tint: [f32; 4]) -> Self {
        Self {
            model: mat.to_cols_array_2d(),
            tint,
        }
    }

    pub fn max_scale(&self) -> f32 {
        let sx = Vec3::new(self.model[0][0], self.model[0][1], self.model[0][2]).length();
        let sy = Vec3::new(self.model[1][0], self.model[1][1], self.model[1][2]).length();
        let sz = Vec3::new(self.model[2][0], self.model[2][1], self.model[2][2]).length();
        sx.max(sy).max(sz)
    }

    pub fn layout() -> wgpu::VertexBufferLayout<'static> {
        wgpu::VertexBufferLayout {
            array_stride: std::mem::size_of::<InstanceRaw>() as wgpu::BufferAddress,
            step_mode: wgpu::VertexStepMode::Instance,
            attributes: &[
                wgpu::VertexAttribute {
                    offset: 0,
                    shader_location: 3,
                    format: wgpu::VertexFormat::Float32x4,
                },
                wgpu::VertexAttribute {
                    offset: 16,
                    shader_location: 4,
                    format: wgpu::VertexFormat::Float32x4,
                },
                wgpu::VertexAttribute {
                    offset: 32,
                    shader_location: 5,
                    format: wgpu::VertexFormat::Float32x4,
                },
                wgpu::VertexAttribute {
                    offset: 48,
                    shader_location: 6,
                    format: wgpu::VertexFormat::Float32x4,
                },
                wgpu::VertexAttribute {
                    offset: 64,
                    shader_location: 7,
                    format: wgpu::VertexFormat::Float32x4,
                },
            ],
        }
    }
}

#[repr(C)]
#[derive(Copy, Clone, Pod, Zeroable)]
struct CameraUniform {
    view_proj: [[f32; 4]; 4],
    camera_pos: [f32; 4],
    sun_dir: [f32; 4],
    cascade_splits: [f32; 4],
    light_view_proj: [[[f32; 4]; 4]; 3],
}

#[repr(C)]
#[derive(Copy, Clone, Pod, Zeroable)]
struct ShadowUniform {
    light_view_proj: [[f32; 4]; 4],
}

#[repr(C)]
#[derive(Copy, Clone, Pod, Zeroable)]
struct UiUniform {
    screen_size: [f32; 2],
    _pad: [f32; 2],
}

#[repr(C)]
#[derive(Copy, Clone, Pod, Zeroable)]
pub struct SkinnedUniform {
    pub model: [[f32; 4]; 4],
    pub tint: [f32; 4],
    pub bones: [[[f32; 4]; 4]; MAX_BONES],
}

pub struct SkinnedDrawCall {
    pub model: Mat4,
    pub tint: [f32; 4],
    pub bones: [[[f32; 4]; 4]; MAX_BONES],
}

pub struct Renderer {
    surface: wgpu::Surface<'static>,
    device: wgpu::Device,
    queue: wgpu::Queue,
    config: wgpu::SurfaceConfiguration,
    supported_present_modes: Vec<wgpu::PresentMode>,
    pub vsync_enabled: bool,
    pub size: winit::dpi::PhysicalSize<u32>,
    pub gpu_info: GpuInfo,
    pub last_cascade_counts: [usize; 3],

    world_pipeline: wgpu::RenderPipeline,
    camera_buffer: wgpu::Buffer,
    camera_bind_group: wgpu::BindGroup,

    shadow_pipeline: wgpu::RenderPipeline,
    shadow_size: u32,
    shadow_sampler: wgpu::Sampler,
    camera_bgl: wgpu::BindGroupLayout,
    shadow_layer_views: [wgpu::TextureView; 3],
    shadow_uniform_buffers: [wgpu::Buffer; 3],
    shadow_bind_groups: [wgpu::BindGroup; 3],
    shadow_instance_buffers: [wgpu::Buffer; 3],
    shadow_scratch: Vec<InstanceRaw>,

    ui_pipeline: wgpu::RenderPipeline,
    ui_uniform_buffer: wgpu::Buffer,
    ui_bind_group: wgpu::BindGroup,
    ui_vb: wgpu::Buffer,
    ui_ib: wgpu::Buffer,
    ui_max_vertices: usize,
    ui_max_indices: usize,

    skinned_pipeline: wgpu::RenderPipeline,
    skinned_shadow_pipeline: wgpu::RenderPipeline,
    skinned_uniform_buffer: wgpu::Buffer,
    skinned_bind_group: wgpu::BindGroup,
    skinned_vb: wgpu::Buffer,
    skinned_ib: wgpu::Buffer,
    skinned_index_count: u32,

    depth_view: wgpu::TextureView,

    pub post_settings: PostProcessSettings,
    sky_time: f32,
    sky_pipeline: wgpu::RenderPipeline,
    sky_uniform_buffer: wgpu::Buffer,
    sky_bind_group: wgpu::BindGroup,
    ssao_pipeline: wgpu::RenderPipeline,
    ssao_uniform_buffer: wgpu::Buffer,
    ssao_bgl: wgpu::BindGroupLayout,
    bloom_prefilter_pipeline: wgpu::RenderPipeline,
    bloom_blur_pipeline: wgpu::RenderPipeline,
    bloom_h_buffer: wgpu::Buffer,
    bloom_v_buffer: wgpu::Buffer,
    bloom_pre_buffer: wgpu::Buffer,
    bloom_bgl: wgpu::BindGroupLayout,
    post_pipeline: wgpu::RenderPipeline,
    post_uniform_buffer: wgpu::Buffer,
    post_bgl: wgpu::BindGroupLayout,
    post_sampler: wgpu::Sampler,
    post_targets: PostProcessTargets,

    cube_vb: wgpu::Buffer,
    cube_ib: wgpu::Buffer,
    cube_index_count: u32,
    terrain_vb: wgpu::Buffer,
    terrain_ib: wgpu::Buffer,
    terrain_index_count: u32,
    terrain_instance_buffer: wgpu::Buffer,
    terrain_version: u64,
    instance_buffer: wgpu::Buffer,
    max_instances: usize,
}

impl Renderer {
    pub async fn new(window: Arc<Window>, character: &CharacterAsset) -> Self {
        let size = window.inner_size();
        let instance = wgpu::Instance::new(&wgpu::InstanceDescriptor {
            backends: wgpu::Backends::PRIMARY,
            ..Default::default()
        });

        let surface = instance
            .create_surface(window)
            .expect("Falha ao criar Surface wgpu");

        let adapter = instance
            .request_adapter(&wgpu::RequestAdapterOptions {
                power_preference: wgpu::PowerPreference::HighPerformance,
                compatible_surface: Some(&surface),
                force_fallback_adapter: false,
            })
            .await
            .expect("Nenhuma GPU compatível encontrada");

        let gpu_info = GpuInfo::from_adapter(&adapter);
        gpu_info.log_summary();

        let (device, queue) = adapter
            .request_device(
                &wgpu::DeviceDescriptor {
                    label: Some("Main Device"),
                    required_features: wgpu::Features::empty(),
                    required_limits: wgpu::Limits::default(),
                    memory_hints: wgpu::MemoryHints::Performance,
                },
                None,
            )
            .await
            .expect("Falha ao criar Device wgpu");

        let caps = surface.get_capabilities(&adapter);
        let format = caps
            .formats
            .iter()
            .copied()
            .find(|f| f.is_srgb())
            .unwrap_or(caps.formats[0]);

        let supported_present_modes = caps.present_modes.clone();
        let vsync_enabled = false;
        let present_mode = Self::pick_present_mode(&supported_present_modes, vsync_enabled);

        let config = wgpu::SurfaceConfiguration {
            usage: wgpu::TextureUsages::RENDER_ATTACHMENT,
            format,
            width: size.width.max(1),
            height: size.height.max(1),
            present_mode,
            alpha_mode: caps.alpha_modes[0],
            view_formats: vec![],
            desired_maximum_frame_latency: 2,
        };
        surface.configure(&device, &config);

        let depth_view = Self::create_depth_view(&device, config.width, config.height);

        let shadow_size = shadow_resolution(ShadowQuality::High);
        let (shadow_layer_views, shadow_array_view) =
            Self::create_shadow_views(&device, shadow_size);

        let shadow_sampler = device.create_sampler(&wgpu::SamplerDescriptor {
            label: Some("Shadow Comparison Sampler"),
            address_mode_u: wgpu::AddressMode::ClampToEdge,
            address_mode_v: wgpu::AddressMode::ClampToEdge,
            address_mode_w: wgpu::AddressMode::ClampToEdge,
            mag_filter: wgpu::FilterMode::Linear,
            min_filter: wgpu::FilterMode::Linear,
            mipmap_filter: wgpu::FilterMode::Nearest,
            compare: Some(wgpu::CompareFunction::LessEqual),
            ..Default::default()
        });

        // Shadow Pipeline
        let shadow_shader = device.create_shader_module(wgpu::ShaderModuleDescriptor {
            label: Some("Shadow Shader"),
            source: wgpu::ShaderSource::Wgsl(include_str!("../shaders/shadow.wgsl").into()),
        });

        let shadow_bgl = device.create_bind_group_layout(&wgpu::BindGroupLayoutDescriptor {
            label: Some("Shadow BGL"),
            entries: &[wgpu::BindGroupLayoutEntry {
                binding: 0,
                visibility: wgpu::ShaderStages::VERTEX,
                ty: wgpu::BindingType::Buffer {
                    ty: wgpu::BufferBindingType::Uniform,
                    has_dynamic_offset: false,
                    min_binding_size: None,
                },
                count: None,
            }],
        });

        let shadow_uniform_buffers = std::array::from_fn(|i| {
            device.create_buffer_init(&wgpu::util::BufferInitDescriptor {
                label: Some(&format!("Shadow Uniform {i}")),
                contents: bytemuck::cast_slice(&[ShadowUniform {
                    light_view_proj: Mat4::IDENTITY.to_cols_array_2d(),
                }]),
                usage: wgpu::BufferUsages::UNIFORM | wgpu::BufferUsages::COPY_DST,
            })
        });

        let shadow_bind_groups = std::array::from_fn(|i| {
            device.create_bind_group(&wgpu::BindGroupDescriptor {
                label: Some(&format!("Shadow BG {i}")),
                layout: &shadow_bgl,
                entries: &[wgpu::BindGroupEntry {
                    binding: 0,
                    resource: shadow_uniform_buffers[i].as_entire_binding(),
                }],
            })
        });

        let shadow_pipeline_layout =
            device.create_pipeline_layout(&wgpu::PipelineLayoutDescriptor {
                label: Some("Shadow Pipeline Layout"),
                bind_group_layouts: &[&shadow_bgl],
                push_constant_ranges: &[],
            });

        let shadow_pipeline = device.create_render_pipeline(&wgpu::RenderPipelineDescriptor {
            label: Some("Shadow Render Pipeline"),
            layout: Some(&shadow_pipeline_layout),
            vertex: wgpu::VertexState {
                module: &shadow_shader,
                entry_point: Some("vs_main"),
                buffers: &[Vertex::layout(), InstanceRaw::layout()],
                compilation_options: Default::default(),
            },
            fragment: None,
            primitive: wgpu::PrimitiveState {
                topology: wgpu::PrimitiveTopology::TriangleList,
                strip_index_format: None,
                front_face: wgpu::FrontFace::Ccw,
                cull_mode: Some(wgpu::Face::Back),
                polygon_mode: wgpu::PolygonMode::Fill,
                unclipped_depth: false,
                conservative: false,
            },
            depth_stencil: Some(wgpu::DepthStencilState {
                format: wgpu::TextureFormat::Depth32Float,
                depth_write_enabled: true,
                depth_compare: wgpu::CompareFunction::Less,
                stencil: wgpu::StencilState::default(),
                bias: wgpu::DepthBiasState {
                    constant: 2,
                    slope_scale: 2.0,
                    clamp: 0.0,
                },
            }),
            multisample: wgpu::MultisampleState::default(),
            multiview: None,
            cache: None,
        });

        // World Pipeline
        let world_shader = device.create_shader_module(wgpu::ShaderModuleDescriptor {
            label: Some("World Shader"),
            source: wgpu::ShaderSource::Wgsl(include_str!("../shaders/world.wgsl").into()),
        });

        let camera_uniform = CameraUniform {
            view_proj: Mat4::IDENTITY.to_cols_array_2d(),
            camera_pos: [0.0, 5.0, 10.0, 1.0],
            sun_dir: [SUN_DIR.x, SUN_DIR.y, SUN_DIR.z, 0.0],
            cascade_splits: [CASCADE_SPLITS[0], CASCADE_SPLITS[1], CASCADE_SPLITS[2], 0.0],
            light_view_proj: [Mat4::IDENTITY.to_cols_array_2d(); 3],
        };

        let camera_buffer = device.create_buffer_init(&wgpu::util::BufferInitDescriptor {
            label: Some("Camera Uniform Buffer"),
            contents: bytemuck::cast_slice(&[camera_uniform]),
            usage: wgpu::BufferUsages::UNIFORM | wgpu::BufferUsages::COPY_DST,
        });

        let camera_bind_group_layout =
            device.create_bind_group_layout(&wgpu::BindGroupLayoutDescriptor {
                label: Some("Camera Bind Group Layout"),
                entries: &[
                    wgpu::BindGroupLayoutEntry {
                        binding: 0,
                        visibility: wgpu::ShaderStages::VERTEX_FRAGMENT,
                        ty: wgpu::BindingType::Buffer {
                            ty: wgpu::BufferBindingType::Uniform,
                            has_dynamic_offset: false,
                            min_binding_size: None,
                        },
                        count: None,
                    },
                    wgpu::BindGroupLayoutEntry {
                        binding: 1,
                        visibility: wgpu::ShaderStages::FRAGMENT,
                        ty: wgpu::BindingType::Texture {
                            sample_type: wgpu::TextureSampleType::Depth,
                            view_dimension: wgpu::TextureViewDimension::D2Array,
                            multisampled: false,
                        },
                        count: None,
                    },
                    wgpu::BindGroupLayoutEntry {
                        binding: 2,
                        visibility: wgpu::ShaderStages::FRAGMENT,
                        ty: wgpu::BindingType::Sampler(wgpu::SamplerBindingType::Comparison),
                        count: None,
                    },
                ],
            });

        let camera_bind_group = device.create_bind_group(&wgpu::BindGroupDescriptor {
            label: Some("Camera Bind Group"),
            layout: &camera_bind_group_layout,
            entries: &[
                wgpu::BindGroupEntry {
                    binding: 0,
                    resource: camera_buffer.as_entire_binding(),
                },
                wgpu::BindGroupEntry {
                    binding: 1,
                    resource: wgpu::BindingResource::TextureView(&shadow_array_view),
                },
                wgpu::BindGroupEntry {
                    binding: 2,
                    resource: wgpu::BindingResource::Sampler(&shadow_sampler),
                },
            ],
        });

        let world_pipeline_layout =
            device.create_pipeline_layout(&wgpu::PipelineLayoutDescriptor {
                label: Some("World Pipeline Layout"),
                bind_group_layouts: &[&camera_bind_group_layout],
                push_constant_ranges: &[],
            });

        let world_pipeline = device.create_render_pipeline(&wgpu::RenderPipelineDescriptor {
            label: Some("World Render Pipeline"),
            layout: Some(&world_pipeline_layout),
            vertex: wgpu::VertexState {
                module: &world_shader,
                entry_point: Some("vs_main"),
                buffers: &[Vertex::layout(), InstanceRaw::layout()],
                compilation_options: Default::default(),
            },
            fragment: Some(wgpu::FragmentState {
                module: &world_shader,
                entry_point: Some("fs_main"),
                targets: &[Some(wgpu::ColorTargetState {
                    format: HDR_FORMAT,
                    blend: Some(wgpu::BlendState::REPLACE),
                    write_mask: wgpu::ColorWrites::ALL,
                })],
                compilation_options: Default::default(),
            }),
            primitive: wgpu::PrimitiveState {
                topology: wgpu::PrimitiveTopology::TriangleList,
                strip_index_format: None,
                front_face: wgpu::FrontFace::Ccw,
                cull_mode: Some(wgpu::Face::Back),
                polygon_mode: wgpu::PolygonMode::Fill,
                unclipped_depth: false,
                conservative: false,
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
        });

        let (vertices, indices) = build_unit_cube();
        let cube_vb = device.create_buffer_init(&wgpu::util::BufferInitDescriptor {
            label: Some("Cube Vertex Buffer"),
            contents: bytemuck::cast_slice(&vertices),
            usage: wgpu::BufferUsages::VERTEX,
        });
        let cube_ib = device.create_buffer_init(&wgpu::util::BufferInitDescriptor {
            label: Some("Cube Index Buffer"),
            contents: bytemuck::cast_slice(&indices),
            usage: wgpu::BufferUsages::INDEX,
        });

        let max_instances = 65536;
        let instance_buf_size = (max_instances * std::mem::size_of::<InstanceRaw>()) as u64;

        let instance_buffer = device.create_buffer(&wgpu::BufferDescriptor {
            label: Some("Instance Buffer"),
            size: instance_buf_size,
            usage: wgpu::BufferUsages::VERTEX | wgpu::BufferUsages::COPY_DST,
            mapped_at_creation: false,
        });

        let shadow_instance_buffers = std::array::from_fn(|i| {
            device.create_buffer(&wgpu::BufferDescriptor {
                label: Some(&format!("Shadow Instance Buffer {i}")),
                size: instance_buf_size,
                usage: wgpu::BufferUsages::VERTEX | wgpu::BufferUsages::COPY_DST,
                mapped_at_creation: false,
            })
        });

        // UI 2D Pipeline + Atlas de Fonte Bitmap
        let ui_shader = device.create_shader_module(wgpu::ShaderModuleDescriptor {
            label: Some("UI Shader"),
            source: wgpu::ShaderSource::Wgsl(include_str!("../shaders/ui.wgsl").into()),
        });

        let (font_w, font_h, font_pixels) = build_font_atlas();
        let font_texture = device.create_texture(&wgpu::TextureDescriptor {
            label: Some("UI Font Atlas"),
            size: wgpu::Extent3d {
                width: font_w,
                height: font_h,
                depth_or_array_layers: 1,
            },
            mip_level_count: 1,
            sample_count: 1,
            dimension: wgpu::TextureDimension::D2,
            format: wgpu::TextureFormat::R8Unorm,
            usage: wgpu::TextureUsages::TEXTURE_BINDING | wgpu::TextureUsages::COPY_DST,
            view_formats: &[],
        });
        queue.write_texture(
            wgpu::TexelCopyTextureInfo {
                texture: &font_texture,
                mip_level: 0,
                origin: wgpu::Origin3d::ZERO,
                aspect: wgpu::TextureAspect::All,
            },
            &font_pixels,
            wgpu::TexelCopyBufferLayout {
                offset: 0,
                bytes_per_row: Some(font_w),
                rows_per_image: Some(font_h),
            },
            wgpu::Extent3d {
                width: font_w,
                height: font_h,
                depth_or_array_layers: 1,
            },
        );
        let font_view = font_texture.create_view(&wgpu::TextureViewDescriptor::default());
        let font_sampler = device.create_sampler(&wgpu::SamplerDescriptor {
            label: Some("UI Font Sampler"),
            mag_filter: wgpu::FilterMode::Nearest,
            min_filter: wgpu::FilterMode::Nearest,
            ..Default::default()
        });

        let ui_uniform_buffer = device.create_buffer_init(&wgpu::util::BufferInitDescriptor {
            label: Some("UI Uniform Buffer"),
            contents: bytemuck::cast_slice(&[UiUniform {
                screen_size: [config.width as f32, config.height as f32],
                _pad: [0.0, 0.0],
            }]),
            usage: wgpu::BufferUsages::UNIFORM | wgpu::BufferUsages::COPY_DST,
        });

        let ui_bgl = device.create_bind_group_layout(&wgpu::BindGroupLayoutDescriptor {
            label: Some("UI BGL"),
            entries: &[
                wgpu::BindGroupLayoutEntry {
                    binding: 0,
                    visibility: wgpu::ShaderStages::VERTEX,
                    ty: wgpu::BindingType::Buffer {
                        ty: wgpu::BufferBindingType::Uniform,
                        has_dynamic_offset: false,
                        min_binding_size: None,
                    },
                    count: None,
                },
                wgpu::BindGroupLayoutEntry {
                    binding: 1,
                    visibility: wgpu::ShaderStages::FRAGMENT,
                    ty: wgpu::BindingType::Texture {
                        sample_type: wgpu::TextureSampleType::Float { filterable: true },
                        view_dimension: wgpu::TextureViewDimension::D2,
                        multisampled: false,
                    },
                    count: None,
                },
                wgpu::BindGroupLayoutEntry {
                    binding: 2,
                    visibility: wgpu::ShaderStages::FRAGMENT,
                    ty: wgpu::BindingType::Sampler(wgpu::SamplerBindingType::Filtering),
                    count: None,
                },
            ],
        });

        let ui_bind_group = device.create_bind_group(&wgpu::BindGroupDescriptor {
            label: Some("UI Bind Group"),
            layout: &ui_bgl,
            entries: &[
                wgpu::BindGroupEntry {
                    binding: 0,
                    resource: ui_uniform_buffer.as_entire_binding(),
                },
                wgpu::BindGroupEntry {
                    binding: 1,
                    resource: wgpu::BindingResource::TextureView(&font_view),
                },
                wgpu::BindGroupEntry {
                    binding: 2,
                    resource: wgpu::BindingResource::Sampler(&font_sampler),
                },
            ],
        });

        let ui_pipeline_layout = device.create_pipeline_layout(&wgpu::PipelineLayoutDescriptor {
            label: Some("UI Pipeline Layout"),
            bind_group_layouts: &[&ui_bgl],
            push_constant_ranges: &[],
        });

        let ui_pipeline = device.create_render_pipeline(&wgpu::RenderPipelineDescriptor {
            label: Some("UI Render Pipeline"),
            layout: Some(&ui_pipeline_layout),
            vertex: wgpu::VertexState {
                module: &ui_shader,
                entry_point: Some("vs_main"),
                buffers: &[UiVertex::layout()],
                compilation_options: Default::default(),
            },
            fragment: Some(wgpu::FragmentState {
                module: &ui_shader,
                entry_point: Some("fs_main"),
                targets: &[Some(wgpu::ColorTargetState {
                    format: config.format,
                    blend: Some(wgpu::BlendState::ALPHA_BLENDING),
                    write_mask: wgpu::ColorWrites::ALL,
                })],
                compilation_options: Default::default(),
            }),
            primitive: wgpu::PrimitiveState {
                topology: wgpu::PrimitiveTopology::TriangleList,
                ..Default::default()
            },
            depth_stencil: None,
            multisample: wgpu::MultisampleState::default(),
            multiview: None,
            cache: None,
        });

        let ui_max_vertices = 65536;
        let ui_max_indices = 98304;
        let ui_vb = device.create_buffer(&wgpu::BufferDescriptor {
            label: Some("UI Vertex Buffer"),
            size: (ui_max_vertices * std::mem::size_of::<UiVertex>()) as u64,
            usage: wgpu::BufferUsages::VERTEX | wgpu::BufferUsages::COPY_DST,
            mapped_at_creation: false,
        });
        let ui_ib = device.create_buffer(&wgpu::BufferDescriptor {
            label: Some("UI Index Buffer"),
            size: (ui_max_indices * std::mem::size_of::<u32>()) as u64,
            usage: wgpu::BufferUsages::INDEX | wgpu::BufferUsages::COPY_DST,
            mapped_at_creation: false,
        });

        // Skinned Character Pipelines (GPU Skinning)
        let skinned_bgl = device.create_bind_group_layout(&wgpu::BindGroupLayoutDescriptor {
            label: Some("Skinned BGL"),
            entries: &[wgpu::BindGroupLayoutEntry {
                binding: 0,
                visibility: wgpu::ShaderStages::VERTEX,
                ty: wgpu::BindingType::Buffer {
                    ty: wgpu::BufferBindingType::Uniform,
                    has_dynamic_offset: false,
                    min_binding_size: None,
                },
                count: None,
            }],
        });

        let skinned_uniform_buffer = device.create_buffer_init(&wgpu::util::BufferInitDescriptor {
            label: Some("Skinned Uniform Buffer"),
            contents: bytemuck::cast_slice(&[SkinnedUniform {
                model: Mat4::IDENTITY.to_cols_array_2d(),
                tint: [1.0, 1.0, 1.0, 1.0],
                bones: [Mat4::IDENTITY.to_cols_array_2d(); MAX_BONES],
            }]),
            usage: wgpu::BufferUsages::UNIFORM | wgpu::BufferUsages::COPY_DST,
        });

        let skinned_bind_group = device.create_bind_group(&wgpu::BindGroupDescriptor {
            label: Some("Skinned Bind Group"),
            layout: &skinned_bgl,
            entries: &[wgpu::BindGroupEntry {
                binding: 0,
                resource: skinned_uniform_buffer.as_entire_binding(),
            }],
        });

        let skinned_shader = device.create_shader_module(wgpu::ShaderModuleDescriptor {
            label: Some("Skinned Shader"),
            source: wgpu::ShaderSource::Wgsl(include_str!("../shaders/skinned.wgsl").into()),
        });
        let skinned_pipeline_layout =
            device.create_pipeline_layout(&wgpu::PipelineLayoutDescriptor {
                label: Some("Skinned Pipeline Layout"),
                bind_group_layouts: &[&camera_bind_group_layout, &skinned_bgl],
                push_constant_ranges: &[],
            });
        let skinned_pipeline = device.create_render_pipeline(&wgpu::RenderPipelineDescriptor {
            label: Some("Skinned Render Pipeline"),
            layout: Some(&skinned_pipeline_layout),
            vertex: wgpu::VertexState {
                module: &skinned_shader,
                entry_point: Some("vs_main"),
                buffers: &[SkinnedVertex::layout()],
                compilation_options: Default::default(),
            },
            fragment: Some(wgpu::FragmentState {
                module: &skinned_shader,
                entry_point: Some("fs_main"),
                targets: &[Some(wgpu::ColorTargetState {
                    format: HDR_FORMAT,
                    blend: Some(wgpu::BlendState::REPLACE),
                    write_mask: wgpu::ColorWrites::ALL,
                })],
                compilation_options: Default::default(),
            }),
            primitive: wgpu::PrimitiveState {
                topology: wgpu::PrimitiveTopology::TriangleList,
                front_face: wgpu::FrontFace::Ccw,
                cull_mode: Some(wgpu::Face::Back),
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
        });

        let skinned_shadow_shader = device.create_shader_module(wgpu::ShaderModuleDescriptor {
            label: Some("Skinned Shadow Shader"),
            source: wgpu::ShaderSource::Wgsl(
                include_str!("../shaders/skinned_shadow.wgsl").into(),
            ),
        });
        let skinned_shadow_layout =
            device.create_pipeline_layout(&wgpu::PipelineLayoutDescriptor {
                label: Some("Skinned Shadow Pipeline Layout"),
                bind_group_layouts: &[&shadow_bgl, &skinned_bgl],
                push_constant_ranges: &[],
            });
        let skinned_shadow_pipeline =
            device.create_render_pipeline(&wgpu::RenderPipelineDescriptor {
                label: Some("Skinned Shadow Pipeline"),
                layout: Some(&skinned_shadow_layout),
                vertex: wgpu::VertexState {
                    module: &skinned_shadow_shader,
                    entry_point: Some("vs_main"),
                    buffers: &[SkinnedVertex::layout()],
                    compilation_options: Default::default(),
                },
                fragment: None,
                primitive: wgpu::PrimitiveState {
                    topology: wgpu::PrimitiveTopology::TriangleList,
                    front_face: wgpu::FrontFace::Ccw,
                    cull_mode: Some(wgpu::Face::Back),
                    ..Default::default()
                },
                depth_stencil: Some(wgpu::DepthStencilState {
                    format: wgpu::TextureFormat::Depth32Float,
                    depth_write_enabled: true,
                    depth_compare: wgpu::CompareFunction::Less,
                    stencil: wgpu::StencilState::default(),
                    bias: wgpu::DepthBiasState {
                        constant: 2,
                        slope_scale: 2.0,
                        clamp: 0.0,
                    },
                }),
                multisample: wgpu::MultisampleState::default(),
                multiview: None,
                cache: None,
            });

        let skinned_vb = device.create_buffer_init(&wgpu::util::BufferInitDescriptor {
            label: Some("Skinned Vertex Buffer"),
            contents: bytemuck::cast_slice(&character.vertices),
            usage: wgpu::BufferUsages::VERTEX,
        });
        let skinned_ib = device.create_buffer_init(&wgpu::util::BufferInitDescriptor {
            label: Some("Skinned Index Buffer"),
            contents: bytemuck::cast_slice(&character.indices),
            usage: wgpu::BufferUsages::INDEX,
        });

        let terrain_vert_count = TERRAIN_GRID_SIZE * TERRAIN_GRID_SIZE;
        let terrain_index_count = ((TERRAIN_GRID_SIZE - 1) * (TERRAIN_GRID_SIZE - 1) * 6) as u32;
        let terrain_vb = device.create_buffer(&wgpu::BufferDescriptor {
            label: Some("Terrain Vertex Buffer"),
            size: (terrain_vert_count * std::mem::size_of::<Vertex>()) as u64,
            usage: wgpu::BufferUsages::VERTEX | wgpu::BufferUsages::COPY_DST,
            mapped_at_creation: false,
        });
        let terrain_ib = device.create_buffer(&wgpu::BufferDescriptor {
            label: Some("Terrain Index Buffer"),
            size: (terrain_index_count as usize * std::mem::size_of::<u32>()) as u64,
            usage: wgpu::BufferUsages::INDEX | wgpu::BufferUsages::COPY_DST,
            mapped_at_creation: false,
        });
        let terrain_instance_buffer = device.create_buffer_init(&wgpu::util::BufferInitDescriptor {
            label: Some("Terrain Instance Buffer"),
            contents: bytemuck::cast_slice(&[InstanceRaw::from_matrix(
                Mat4::IDENTITY,
                [1.0, 1.0, 1.0, 1.0],
            )]),
            usage: wgpu::BufferUsages::VERTEX,
        });

        // Pós-processamento e Skybox Dinâmico
        let post_settings = PostProcessSettings::default();
        let post_sampler = device.create_sampler(&wgpu::SamplerDescriptor {
            label: Some("Post Linear Sampler"),
            address_mode_u: wgpu::AddressMode::ClampToEdge,
            address_mode_v: wgpu::AddressMode::ClampToEdge,
            mag_filter: wgpu::FilterMode::Linear,
            min_filter: wgpu::FilterMode::Linear,
            mipmap_filter: wgpu::FilterMode::Nearest,
            ..Default::default()
        });

        // Skybox
        let sky_shader = device.create_shader_module(wgpu::ShaderModuleDescriptor {
            label: Some("Skybox Shader"),
            source: wgpu::ShaderSource::Wgsl(include_str!("../shaders/skybox.wgsl").into()),
        });
        let sky_uniform_buffer = device.create_buffer(&wgpu::BufferDescriptor {
            label: Some("Sky Uniform Buffer"),
            size: std::mem::size_of::<SkyUniform>() as u64,
            usage: wgpu::BufferUsages::UNIFORM | wgpu::BufferUsages::COPY_DST,
            mapped_at_creation: false,
        });
        let sky_bgl = device.create_bind_group_layout(&wgpu::BindGroupLayoutDescriptor {
            label: Some("Sky BGL"),
            entries: &[wgpu::BindGroupLayoutEntry {
                binding: 0,
                visibility: wgpu::ShaderStages::FRAGMENT,
                ty: wgpu::BindingType::Buffer {
                    ty: wgpu::BufferBindingType::Uniform,
                    has_dynamic_offset: false,
                    min_binding_size: None,
                },
                count: None,
            }],
        });
        let sky_bind_group = device.create_bind_group(&wgpu::BindGroupDescriptor {
            label: Some("Sky Bind Group"),
            layout: &sky_bgl,
            entries: &[wgpu::BindGroupEntry {
                binding: 0,
                resource: sky_uniform_buffer.as_entire_binding(),
            }],
        });
        let sky_pipeline_layout = device.create_pipeline_layout(&wgpu::PipelineLayoutDescriptor {
            label: Some("Sky Pipeline Layout"),
            bind_group_layouts: &[&sky_bgl],
            push_constant_ranges: &[],
        });
        let sky_pipeline = device.create_render_pipeline(&wgpu::RenderPipelineDescriptor {
            label: Some("Sky Pipeline"),
            layout: Some(&sky_pipeline_layout),
            vertex: wgpu::VertexState {
                module: &sky_shader,
                entry_point: Some("vs_main"),
                buffers: &[],
                compilation_options: Default::default(),
            },
            fragment: Some(wgpu::FragmentState {
                module: &sky_shader,
                entry_point: Some("fs_main"),
                targets: &[Some(wgpu::ColorTargetState {
                    format: HDR_FORMAT,
                    blend: Some(wgpu::BlendState::REPLACE),
                    write_mask: wgpu::ColorWrites::ALL,
                })],
                compilation_options: Default::default(),
            }),
            primitive: wgpu::PrimitiveState::default(),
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

        // SSAO
        let ssao_shader = device.create_shader_module(wgpu::ShaderModuleDescriptor {
            label: Some("SSAO Shader"),
            source: wgpu::ShaderSource::Wgsl(include_str!("../shaders/ssao.wgsl").into()),
        });
        let ssao_uniform_buffer = device.create_buffer(&wgpu::BufferDescriptor {
            label: Some("SSAO Uniform Buffer"),
            size: std::mem::size_of::<SsaoUniform>() as u64,
            usage: wgpu::BufferUsages::UNIFORM | wgpu::BufferUsages::COPY_DST,
            mapped_at_creation: false,
        });
        let ssao_bgl = device.create_bind_group_layout(&wgpu::BindGroupLayoutDescriptor {
            label: Some("SSAO BGL"),
            entries: &[
                wgpu::BindGroupLayoutEntry {
                    binding: 0,
                    visibility: wgpu::ShaderStages::FRAGMENT,
                    ty: wgpu::BindingType::Buffer {
                        ty: wgpu::BufferBindingType::Uniform,
                        has_dynamic_offset: false,
                        min_binding_size: None,
                    },
                    count: None,
                },
                wgpu::BindGroupLayoutEntry {
                    binding: 1,
                    visibility: wgpu::ShaderStages::FRAGMENT,
                    ty: wgpu::BindingType::Texture {
                        sample_type: wgpu::TextureSampleType::Depth,
                        view_dimension: wgpu::TextureViewDimension::D2,
                        multisampled: false,
                    },
                    count: None,
                },
            ],
        });
        let ssao_pipeline_layout = device.create_pipeline_layout(&wgpu::PipelineLayoutDescriptor {
            label: Some("SSAO Pipeline Layout"),
            bind_group_layouts: &[&ssao_bgl],
            push_constant_ranges: &[],
        });
        let ssao_pipeline = device.create_render_pipeline(&wgpu::RenderPipelineDescriptor {
            label: Some("SSAO Pipeline"),
            layout: Some(&ssao_pipeline_layout),
            vertex: wgpu::VertexState {
                module: &ssao_shader,
                entry_point: Some("vs_main"),
                buffers: &[],
                compilation_options: Default::default(),
            },
            fragment: Some(wgpu::FragmentState {
                module: &ssao_shader,
                entry_point: Some("fs_main"),
                targets: &[Some(wgpu::ColorTargetState {
                    format: wgpu::TextureFormat::Rgba8Unorm,
                    blend: Some(wgpu::BlendState::REPLACE),
                    write_mask: wgpu::ColorWrites::ALL,
                })],
                compilation_options: Default::default(),
            }),
            primitive: wgpu::PrimitiveState::default(),
            depth_stencil: None,
            multisample: wgpu::MultisampleState::default(),
            multiview: None,
            cache: None,
        });

        // Bloom
        let bloom_shader = device.create_shader_module(wgpu::ShaderModuleDescriptor {
            label: Some("Bloom Shader"),
            source: wgpu::ShaderSource::Wgsl(include_str!("../shaders/bloom.wgsl").into()),
        });
        let bloom_pre_buffer = device.create_buffer(&wgpu::BufferDescriptor {
            label: Some("Bloom Pre Uniform"),
            size: std::mem::size_of::<BloomUniform>() as u64,
            usage: wgpu::BufferUsages::UNIFORM | wgpu::BufferUsages::COPY_DST,
            mapped_at_creation: false,
        });
        let bloom_h_buffer = device.create_buffer(&wgpu::BufferDescriptor {
            label: Some("Bloom H Uniform"),
            size: std::mem::size_of::<BloomUniform>() as u64,
            usage: wgpu::BufferUsages::UNIFORM | wgpu::BufferUsages::COPY_DST,
            mapped_at_creation: false,
        });
        let bloom_v_buffer = device.create_buffer(&wgpu::BufferDescriptor {
            label: Some("Bloom V Uniform"),
            size: std::mem::size_of::<BloomUniform>() as u64,
            usage: wgpu::BufferUsages::UNIFORM | wgpu::BufferUsages::COPY_DST,
            mapped_at_creation: false,
        });
        let bloom_bgl = device.create_bind_group_layout(&wgpu::BindGroupLayoutDescriptor {
            label: Some("Bloom BGL"),
            entries: &[
                wgpu::BindGroupLayoutEntry {
                    binding: 0,
                    visibility: wgpu::ShaderStages::FRAGMENT,
                    ty: wgpu::BindingType::Buffer {
                        ty: wgpu::BufferBindingType::Uniform,
                        has_dynamic_offset: false,
                        min_binding_size: None,
                    },
                    count: None,
                },
                wgpu::BindGroupLayoutEntry {
                    binding: 1,
                    visibility: wgpu::ShaderStages::FRAGMENT,
                    ty: wgpu::BindingType::Texture {
                        sample_type: wgpu::TextureSampleType::Float { filterable: true },
                        view_dimension: wgpu::TextureViewDimension::D2,
                        multisampled: false,
                    },
                    count: None,
                },
                wgpu::BindGroupLayoutEntry {
                    binding: 2,
                    visibility: wgpu::ShaderStages::FRAGMENT,
                    ty: wgpu::BindingType::Sampler(wgpu::SamplerBindingType::Filtering),
                    count: None,
                },
            ],
        });
        let bloom_pipeline_layout = device.create_pipeline_layout(&wgpu::PipelineLayoutDescriptor {
            label: Some("Bloom Pipeline Layout"),
            bind_group_layouts: &[&bloom_bgl],
            push_constant_ranges: &[],
        });
        let bloom_prefilter_pipeline = device.create_render_pipeline(&wgpu::RenderPipelineDescriptor {
            label: Some("Bloom Prefilter Pipeline"),
            layout: Some(&bloom_pipeline_layout),
            vertex: wgpu::VertexState {
                module: &bloom_shader,
                entry_point: Some("vs_main"),
                buffers: &[],
                compilation_options: Default::default(),
            },
            fragment: Some(wgpu::FragmentState {
                module: &bloom_shader,
                entry_point: Some("fs_prefilter"),
                targets: &[Some(wgpu::ColorTargetState {
                    format: HDR_FORMAT,
                    blend: Some(wgpu::BlendState::REPLACE),
                    write_mask: wgpu::ColorWrites::ALL,
                })],
                compilation_options: Default::default(),
            }),
            primitive: wgpu::PrimitiveState::default(),
            depth_stencil: None,
            multisample: wgpu::MultisampleState::default(),
            multiview: None,
            cache: None,
        });
        let bloom_blur_pipeline = device.create_render_pipeline(&wgpu::RenderPipelineDescriptor {
            label: Some("Bloom Blur Pipeline"),
            layout: Some(&bloom_pipeline_layout),
            vertex: wgpu::VertexState {
                module: &bloom_shader,
                entry_point: Some("vs_main"),
                buffers: &[],
                compilation_options: Default::default(),
            },
            fragment: Some(wgpu::FragmentState {
                module: &bloom_shader,
                entry_point: Some("fs_blur"),
                targets: &[Some(wgpu::ColorTargetState {
                    format: HDR_FORMAT,
                    blend: Some(wgpu::BlendState::REPLACE),
                    write_mask: wgpu::ColorWrites::ALL,
                })],
                compilation_options: Default::default(),
            }),
            primitive: wgpu::PrimitiveState::default(),
            depth_stencil: None,
            multisample: wgpu::MultisampleState::default(),
            multiview: None,
            cache: None,
        });

        // Composite Post-Processing
        let post_shader = device.create_shader_module(wgpu::ShaderModuleDescriptor {
            label: Some("PostProcess Shader"),
            source: wgpu::ShaderSource::Wgsl(include_str!("../shaders/postprocess.wgsl").into()),
        });
        let post_uniform_buffer = device.create_buffer(&wgpu::BufferDescriptor {
            label: Some("Post Uniform Buffer"),
            size: std::mem::size_of::<PostUniform>() as u64,
            usage: wgpu::BufferUsages::UNIFORM | wgpu::BufferUsages::COPY_DST,
            mapped_at_creation: false,
        });
        let post_bgl = device.create_bind_group_layout(&wgpu::BindGroupLayoutDescriptor {
            label: Some("Post BGL"),
            entries: &[
                wgpu::BindGroupLayoutEntry {
                    binding: 0,
                    visibility: wgpu::ShaderStages::FRAGMENT,
                    ty: wgpu::BindingType::Buffer {
                        ty: wgpu::BufferBindingType::Uniform,
                        has_dynamic_offset: false,
                        min_binding_size: None,
                    },
                    count: None,
                },
                wgpu::BindGroupLayoutEntry {
                    binding: 1,
                    visibility: wgpu::ShaderStages::FRAGMENT,
                    ty: wgpu::BindingType::Texture {
                        sample_type: wgpu::TextureSampleType::Float { filterable: true },
                        view_dimension: wgpu::TextureViewDimension::D2,
                        multisampled: false,
                    },
                    count: None,
                },
                wgpu::BindGroupLayoutEntry {
                    binding: 2,
                    visibility: wgpu::ShaderStages::FRAGMENT,
                    ty: wgpu::BindingType::Texture {
                        sample_type: wgpu::TextureSampleType::Float { filterable: true },
                        view_dimension: wgpu::TextureViewDimension::D2,
                        multisampled: false,
                    },
                    count: None,
                },
                wgpu::BindGroupLayoutEntry {
                    binding: 3,
                    visibility: wgpu::ShaderStages::FRAGMENT,
                    ty: wgpu::BindingType::Texture {
                        sample_type: wgpu::TextureSampleType::Float { filterable: true },
                        view_dimension: wgpu::TextureViewDimension::D2,
                        multisampled: false,
                    },
                    count: None,
                },
                wgpu::BindGroupLayoutEntry {
                    binding: 4,
                    visibility: wgpu::ShaderStages::FRAGMENT,
                    ty: wgpu::BindingType::Texture {
                        sample_type: wgpu::TextureSampleType::Depth,
                        view_dimension: wgpu::TextureViewDimension::D2,
                        multisampled: false,
                    },
                    count: None,
                },
                wgpu::BindGroupLayoutEntry {
                    binding: 5,
                    visibility: wgpu::ShaderStages::FRAGMENT,
                    ty: wgpu::BindingType::Sampler(wgpu::SamplerBindingType::Filtering),
                    count: None,
                },
            ],
        });
        let post_pipeline_layout = device.create_pipeline_layout(&wgpu::PipelineLayoutDescriptor {
            label: Some("Post Pipeline Layout"),
            bind_group_layouts: &[&post_bgl],
            push_constant_ranges: &[],
        });
        let post_pipeline = device.create_render_pipeline(&wgpu::RenderPipelineDescriptor {
            label: Some("PostProcess Pipeline"),
            layout: Some(&post_pipeline_layout),
            vertex: wgpu::VertexState {
                module: &post_shader,
                entry_point: Some("vs_main"),
                buffers: &[],
                compilation_options: Default::default(),
            },
            fragment: Some(wgpu::FragmentState {
                module: &post_shader,
                entry_point: Some("fs_main"),
                targets: &[Some(wgpu::ColorTargetState {
                    format: config.format,
                    blend: Some(wgpu::BlendState::REPLACE),
                    write_mask: wgpu::ColorWrites::ALL,
                })],
                compilation_options: Default::default(),
            }),
            primitive: wgpu::PrimitiveState::default(),
            depth_stencil: None,
            multisample: wgpu::MultisampleState::default(),
            multiview: None,
            cache: None,
        });

        let post_targets = Self::create_post_targets(
            &device,
            config.width,
            config.height,
            &depth_view,
            &post_sampler,
            &ssao_bgl,
            &ssao_uniform_buffer,
            &bloom_bgl,
            &bloom_pre_buffer,
            &bloom_h_buffer,
            &bloom_v_buffer,
            &post_bgl,
            &post_uniform_buffer,
        );

        Self {
            surface,
            device,
            queue,
            config,
            supported_present_modes,
            vsync_enabled,
            size,
            gpu_info,
            last_cascade_counts: [0; 3],
            world_pipeline,
            camera_buffer,
            camera_bind_group,
            shadow_pipeline,
            shadow_size,
            shadow_sampler,
            camera_bgl: camera_bind_group_layout,
            shadow_layer_views,
            shadow_uniform_buffers,
            shadow_bind_groups,
            shadow_instance_buffers,
            shadow_scratch: Vec::with_capacity(max_instances),
            ui_pipeline,
            ui_uniform_buffer,
            ui_bind_group,
            ui_vb,
            ui_ib,
            ui_max_vertices,
            ui_max_indices,
            skinned_pipeline,
            skinned_shadow_pipeline,
            skinned_uniform_buffer,
            skinned_bind_group,
            skinned_vb,
            skinned_ib,
            skinned_index_count: character.indices.len() as u32,
            depth_view,
            post_settings,
            sky_time: 0.0,
            sky_pipeline,
            sky_uniform_buffer,
            sky_bind_group,
            ssao_pipeline,
            ssao_uniform_buffer,
            ssao_bgl,
            bloom_prefilter_pipeline,
            bloom_blur_pipeline,
            bloom_h_buffer,
            bloom_v_buffer,
            bloom_pre_buffer,
            bloom_bgl,
            post_pipeline,
            post_uniform_buffer,
            post_bgl,
            post_sampler,
            post_targets,
            cube_vb,
            cube_ib,
            cube_index_count: indices.len() as u32,
            terrain_vb,
            terrain_ib,
            terrain_index_count,
            terrain_instance_buffer,
            terrain_version: 0,
            instance_buffer,
            max_instances,
        }
    }

    fn pick_present_mode(
        supported: &[wgpu::PresentMode],
        vsync: bool,
    ) -> wgpu::PresentMode {
        if vsync {
            if supported.contains(&wgpu::PresentMode::AutoVsync) {
                wgpu::PresentMode::AutoVsync
            } else {
                wgpu::PresentMode::Fifo
            }
        } else if supported.contains(&wgpu::PresentMode::Immediate) {
            wgpu::PresentMode::Immediate
        } else if supported.contains(&wgpu::PresentMode::AutoNoVsync) {
            wgpu::PresentMode::AutoNoVsync
        } else {
            wgpu::PresentMode::Fifo
        }
    }

    fn create_shadow_views(
        device: &wgpu::Device,
        shadow_size: u32,
    ) -> ([wgpu::TextureView; 3], wgpu::TextureView) {
        let shadow_texture = device.create_texture(&wgpu::TextureDescriptor {
            label: Some("Cascade Shadow Map Array"),
            size: wgpu::Extent3d {
                width: shadow_size,
                height: shadow_size,
                depth_or_array_layers: 3,
            },
            mip_level_count: 1,
            sample_count: 1,
            dimension: wgpu::TextureDimension::D2,
            format: wgpu::TextureFormat::Depth32Float,
            usage: wgpu::TextureUsages::RENDER_ATTACHMENT | wgpu::TextureUsages::TEXTURE_BINDING,
            view_formats: &[],
        });

        let layer_views = std::array::from_fn(|i| {
            shadow_texture.create_view(&wgpu::TextureViewDescriptor {
                label: Some(&format!("Shadow Layer {i}")),
                dimension: Some(wgpu::TextureViewDimension::D2),
                base_array_layer: i as u32,
                array_layer_count: Some(1),
                ..Default::default()
            })
        });

        let array_view = shadow_texture.create_view(&wgpu::TextureViewDescriptor {
            label: Some("Shadow Array View"),
            dimension: Some(wgpu::TextureViewDimension::D2Array),
            base_array_layer: 0,
            array_layer_count: Some(3),
            ..Default::default()
        });

        (layer_views, array_view)
    }

    pub fn set_shadow_quality(&mut self, quality: ShadowQuality) {
        let new_size = shadow_resolution(quality);
        if new_size == self.shadow_size {
            return;
        }
        self.shadow_size = new_size;
        let (layer_views, array_view) = Self::create_shadow_views(&self.device, new_size);
        self.shadow_layer_views = layer_views;
        self.camera_bind_group = self.device.create_bind_group(&wgpu::BindGroupDescriptor {
            label: Some("Camera Bind Group"),
            layout: &self.camera_bgl,
            entries: &[
                wgpu::BindGroupEntry {
                    binding: 0,
                    resource: self.camera_buffer.as_entire_binding(),
                },
                wgpu::BindGroupEntry {
                    binding: 1,
                    resource: wgpu::BindingResource::TextureView(&array_view),
                },
                wgpu::BindGroupEntry {
                    binding: 2,
                    resource: wgpu::BindingResource::Sampler(&self.shadow_sampler),
                },
            ],
        });
    }

    pub fn toggle_vsync(&mut self) -> bool {
        self.vsync_enabled = !self.vsync_enabled;
        self.config.present_mode =
            Self::pick_present_mode(&self.supported_present_modes, self.vsync_enabled);
        self.surface.configure(&self.device, &self.config);
        self.vsync_enabled
    }

    fn create_depth_view(device: &wgpu::Device, width: u32, height: u32) -> wgpu::TextureView {
        let texture = device.create_texture(&wgpu::TextureDescriptor {
            label: Some("Depth Texture"),
            size: wgpu::Extent3d {
                width: width.max(1),
                height: height.max(1),
                depth_or_array_layers: 1,
            },
            mip_level_count: 1,
            sample_count: 1,
            dimension: wgpu::TextureDimension::D2,
            format: wgpu::TextureFormat::Depth32Float,
            usage: wgpu::TextureUsages::RENDER_ATTACHMENT | wgpu::TextureUsages::TEXTURE_BINDING,
            view_formats: &[],
        });
        texture.create_view(&wgpu::TextureViewDescriptor::default())
    }

    #[allow(clippy::too_many_arguments)]
    fn create_post_targets(
        device: &wgpu::Device,
        width: u32,
        height: u32,
        depth_view: &wgpu::TextureView,
        sampler: &wgpu::Sampler,
        ssao_bgl: &wgpu::BindGroupLayout,
        ssao_uniform_buffer: &wgpu::Buffer,
        bloom_bgl: &wgpu::BindGroupLayout,
        bloom_pre_buffer: &wgpu::Buffer,
        bloom_h_buffer: &wgpu::Buffer,
        bloom_v_buffer: &wgpu::Buffer,
        post_bgl: &wgpu::BindGroupLayout,
        post_uniform_buffer: &wgpu::Buffer,
    ) -> PostProcessTargets {
        let w = width.max(1);
        let h = height.max(1);
        let hw = (w / 2).max(1);
        let hh = (h / 2).max(1);

        let make_tex = |label: &str, tw: u32, th: u32, format: wgpu::TextureFormat| {
            let tex = device.create_texture(&wgpu::TextureDescriptor {
                label: Some(label),
                size: wgpu::Extent3d {
                    width: tw,
                    height: th,
                    depth_or_array_layers: 1,
                },
                mip_level_count: 1,
                sample_count: 1,
                dimension: wgpu::TextureDimension::D2,
                format,
                usage: wgpu::TextureUsages::RENDER_ATTACHMENT | wgpu::TextureUsages::TEXTURE_BINDING,
                view_formats: &[],
            });
            tex.create_view(&wgpu::TextureViewDescriptor::default())
        };

        let scene_color_view = make_tex("Scene HDR Color", w, h, HDR_FORMAT);
        let ssao_view = make_tex("SSAO Texture", hw, hh, wgpu::TextureFormat::Rgba8Unorm);
        let bloom_a_view = make_tex("Bloom Tex A", hw, hh, HDR_FORMAT);
        let bloom_b_view = make_tex("Bloom Tex B", hw, hh, HDR_FORMAT);

        let ssao_bg = device.create_bind_group(&wgpu::BindGroupDescriptor {
            label: Some("SSAO BG"),
            layout: ssao_bgl,
            entries: &[
                wgpu::BindGroupEntry {
                    binding: 0,
                    resource: ssao_uniform_buffer.as_entire_binding(),
                },
                wgpu::BindGroupEntry {
                    binding: 1,
                    resource: wgpu::BindingResource::TextureView(depth_view),
                },
            ],
        });

        let make_bloom_bg = |label: &str, buf: &wgpu::Buffer, view: &wgpu::TextureView| {
            device.create_bind_group(&wgpu::BindGroupDescriptor {
                label: Some(label),
                layout: bloom_bgl,
                entries: &[
                    wgpu::BindGroupEntry {
                        binding: 0,
                        resource: buf.as_entire_binding(),
                    },
                    wgpu::BindGroupEntry {
                        binding: 1,
                        resource: wgpu::BindingResource::TextureView(view),
                    },
                    wgpu::BindGroupEntry {
                        binding: 2,
                        resource: wgpu::BindingResource::Sampler(sampler),
                    },
                ],
            })
        };

        let bloom_prefilter_bg = make_bloom_bg("Bloom Pre BG", bloom_pre_buffer, &scene_color_view);
        let bloom_blur_h_bg = make_bloom_bg("Bloom H BG", bloom_h_buffer, &bloom_a_view);
        let bloom_blur_v_bg = make_bloom_bg("Bloom V BG", bloom_v_buffer, &bloom_b_view);

        let post_bg = device.create_bind_group(&wgpu::BindGroupDescriptor {
            label: Some("Post BG"),
            layout: post_bgl,
            entries: &[
                wgpu::BindGroupEntry {
                    binding: 0,
                    resource: post_uniform_buffer.as_entire_binding(),
                },
                wgpu::BindGroupEntry {
                    binding: 1,
                    resource: wgpu::BindingResource::TextureView(&scene_color_view),
                },
                wgpu::BindGroupEntry {
                    binding: 2,
                    resource: wgpu::BindingResource::TextureView(&ssao_view),
                },
                wgpu::BindGroupEntry {
                    binding: 3,
                    resource: wgpu::BindingResource::TextureView(&bloom_a_view),
                },
                wgpu::BindGroupEntry {
                    binding: 4,
                    resource: wgpu::BindingResource::TextureView(depth_view),
                },
                wgpu::BindGroupEntry {
                    binding: 5,
                    resource: wgpu::BindingResource::Sampler(sampler),
                },
            ],
        });

        PostProcessTargets {
            scene_color_view,
            ssao_view,
            bloom_a_view,
            bloom_b_view,
            ssao_bg,
            bloom_prefilter_bg,
            bloom_blur_h_bg,
            bloom_blur_v_bg,
            post_bg,
        }
    }

    pub fn sync_terrain(&mut self, terrain: &mut TerrainObject) {
        if terrain.dirty || terrain.version != self.terrain_version {
            let (verts, inds) = terrain.build_mesh();
            self.queue
                .write_buffer(&self.terrain_vb, 0, bytemuck::cast_slice(&verts));
            self.queue
                .write_buffer(&self.terrain_ib, 0, bytemuck::cast_slice(&inds));
            self.terrain_index_count = inds.len() as u32;
            self.terrain_version = terrain.version;
            terrain.dirty = false;
        }
    }

    pub fn resize(&mut self, new_size: winit::dpi::PhysicalSize<u32>) {
        if new_size.width > 0 && new_size.height > 0 {
            self.size = new_size;
            self.config.width = new_size.width;
            self.config.height = new_size.height;
            self.surface.configure(&self.device, &self.config);
            self.depth_view = Self::create_depth_view(&self.device, new_size.width, new_size.height);
            self.post_targets = Self::create_post_targets(
                &self.device,
                new_size.width,
                new_size.height,
                &self.depth_view,
                &self.post_sampler,
                &self.ssao_bgl,
                &self.ssao_uniform_buffer,
                &self.bloom_bgl,
                &self.bloom_pre_buffer,
                &self.bloom_h_buffer,
                &self.bloom_v_buffer,
                &self.post_bgl,
                &self.post_uniform_buffer,
            );
        }
    }

    fn compute_cascade_matrix(
        center: Vec3,
        half_extent: f32,
        shadow_size: u32,
        sun_dir: Vec3,
    ) -> Mat4 {
        let mut sun = sun_dir.normalize_or_zero();
        if sun.y < 0.15 {
            sun.y = 0.15;
            sun = sun.normalize();
        }
        let light_view = Mat4::look_at_rh(center + sun * 120.0, center, Vec3::Y);

        let world_units_per_texel = (2.0 * half_extent) / shadow_size as f32;
        let center_ls = light_view.transform_point3(center);
        let snapped_x = (center_ls.x / world_units_per_texel).floor() * world_units_per_texel;
        let snapped_y = (center_ls.y / world_units_per_texel).floor() * world_units_per_texel;
        let dx = snapped_x - center_ls.x;
        let dy = snapped_y - center_ls.y;

        let light_proj = Mat4::orthographic_rh(
            -half_extent - dx,
            half_extent - dx,
            -half_extent - dy,
            half_extent - dy,
            1.0,
            260.0,
        );
        light_proj * light_view
    }

    pub fn render(
        &mut self,
        view_proj: Mat4,
        camera_pos: Vec3,
        player_pos: Vec3,
        instances: &[InstanceRaw],
        skinned_draw: Option<&SkinnedDrawCall>,
        ui_draw: &UiDrawList,
    ) -> Result<(), wgpu::SurfaceError> {
        self.sky_time += 0.016;
        let sun_dir = self.post_settings.sun_direction();

        let cascade_matrices = [
            Self::compute_cascade_matrix(player_pos, CASCADE_SPLITS[0], self.shadow_size, sun_dir),
            Self::compute_cascade_matrix(player_pos, CASCADE_SPLITS[1], self.shadow_size, sun_dir),
            Self::compute_cascade_matrix(Vec3::ZERO, CASCADE_SPLITS[2], self.shadow_size, sun_dir),
        ];

        let uniform = CameraUniform {
            view_proj: view_proj.to_cols_array_2d(),
            camera_pos: [camera_pos.x, camera_pos.y, camera_pos.z, 1.0],
            sun_dir: [
                sun_dir.x,
                sun_dir.y,
                sun_dir.z,
                self.post_settings.fresnel_strength,
            ],
            cascade_splits: [
                CASCADE_SPLITS[0],
                CASCADE_SPLITS[1],
                CASCADE_SPLITS[2],
                1.0 / self.shadow_size as f32,
            ],
            light_view_proj: [
                cascade_matrices[0].to_cols_array_2d(),
                cascade_matrices[1].to_cols_array_2d(),
                cascade_matrices[2].to_cols_array_2d(),
            ],
        };
        self.queue
            .write_buffer(&self.camera_buffer, 0, bytemuck::cast_slice(&[uniform]));

        let count = instances.len().min(self.max_instances);
        if count > 0 {
            self.queue.write_buffer(
                &self.instance_buffer,
                0,
                bytemuck::cast_slice(&instances[..count]),
            );
        }

        let cascade_frustums = [
            Frustum::from_view_proj(cascade_matrices[0]),
            Frustum::from_view_proj(cascade_matrices[1]),
            Frustum::from_view_proj(cascade_matrices[2]),
        ];
        let mut cascade_counts = [0usize; 3];
        for c in 0..3 {
            self.queue.write_buffer(
                &self.shadow_uniform_buffers[c],
                0,
                bytemuck::cast_slice(&[ShadowUniform {
                    light_view_proj: cascade_matrices[c].to_cols_array_2d(),
                }]),
            );

            self.shadow_scratch.clear();
            for inst in &instances[..count] {
                let scale = inst.max_scale();
                // Cascade 2 ignora objetos pequenos (< 2m)
                if c == 2 && scale < 2.0 {
                    continue;
                }
                let pos = Vec3::new(inst.model[3][0], inst.model[3][1], inst.model[3][2]);
                let radius = scale * 1.2 + 0.5;
                // Frustum culling do cascade
                if !cascade_frustums[c].intersects_sphere(pos, radius) {
                    continue;
                }
                // Evita redesenhar objetos já inteiramente cobertos pelo cascade anterior (com margem de overlap)
                if c > 0 {
                    let inner_margin = CASCADE_SPLITS[c - 1] * 0.78 - radius;
                    if inner_margin > 0.0
                        && (pos.x - player_pos.x).abs() < inner_margin
                        && (pos.z - player_pos.z).abs() < inner_margin
                    {
                        continue;
                    }
                }
                self.shadow_scratch.push(*inst);
            }
            cascade_counts[c] = self.shadow_scratch.len();
            if cascade_counts[c] > 0 {
                self.queue.write_buffer(
                    &self.shadow_instance_buffers[c],
                    0,
                    bytemuck::cast_slice(&self.shadow_scratch),
                );
            }
        }
        self.last_cascade_counts = cascade_counts;

        if let Some(sk) = skinned_draw {
            self.queue.write_buffer(
                &self.skinned_uniform_buffer,
                0,
                bytemuck::cast_slice(&[SkinnedUniform {
                    model: sk.model.to_cols_array_2d(),
                    tint: sk.tint,
                    bones: sk.bones,
                }]),
            );
        }

        let output = self.surface.get_current_texture()?;
        let view = output
            .texture
            .create_view(&wgpu::TextureViewDescriptor::default());

        let mut encoder = self
            .device
            .create_command_encoder(&wgpu::CommandEncoderDescriptor {
                label: Some("Main Render Encoder"),
            });

        // 1. Passes de Sombra (3 Cascades)
        for c in 0..3 {
            let mut shadow_pass = encoder.begin_render_pass(&wgpu::RenderPassDescriptor {
                label: Some(&format!("Shadow Cascade Pass {c}")),
                color_attachments: &[],
                depth_stencil_attachment: Some(wgpu::RenderPassDepthStencilAttachment {
                    view: &self.shadow_layer_views[c],
                    depth_ops: Some(wgpu::Operations {
                        load: wgpu::LoadOp::Clear(1.0),
                        store: wgpu::StoreOp::Store,
                    }),
                    stencil_ops: None,
                }),
                occlusion_query_set: None,
                timestamp_writes: None,
            });

            if cascade_counts[c] > 0 {
                shadow_pass.set_pipeline(&self.shadow_pipeline);
                shadow_pass.set_bind_group(0, &self.shadow_bind_groups[c], &[]);
                shadow_pass.set_vertex_buffer(0, self.cube_vb.slice(..));
                shadow_pass.set_vertex_buffer(1, self.shadow_instance_buffers[c].slice(..));
                shadow_pass.set_index_buffer(self.cube_ib.slice(..), wgpu::IndexFormat::Uint16);
                shadow_pass.draw_indexed(0..self.cube_index_count, 0, 0..cascade_counts[c] as u32);
            }

            if self.terrain_version > 0 {
                shadow_pass.set_pipeline(&self.shadow_pipeline);
                shadow_pass.set_bind_group(0, &self.shadow_bind_groups[c], &[]);
                shadow_pass.set_vertex_buffer(0, self.terrain_vb.slice(..));
                shadow_pass.set_vertex_buffer(1, self.terrain_instance_buffer.slice(..));
                shadow_pass.set_index_buffer(self.terrain_ib.slice(..), wgpu::IndexFormat::Uint32);
                shadow_pass.draw_indexed(0..self.terrain_index_count, 0, 0..1);
            }

            if c < 2 && skinned_draw.is_some() {
                shadow_pass.set_pipeline(&self.skinned_shadow_pipeline);
                shadow_pass.set_bind_group(0, &self.shadow_bind_groups[c], &[]);
                shadow_pass.set_bind_group(1, &self.skinned_bind_group, &[]);
                shadow_pass.set_vertex_buffer(0, self.skinned_vb.slice(..));
                shadow_pass.set_index_buffer(self.skinned_ib.slice(..), wgpu::IndexFormat::Uint16);
                shadow_pass.draw_indexed(0..self.skinned_index_count, 0, 0..1);
            }
        }

        // Atualiza uniforms de Skybox, SSAO, Bloom e Pós-processamento
        let fw = self.config.width.max(1) as f32;
        let fh = self.config.height.max(1) as f32;
        let hw = (self.config.width / 2).max(1) as f32;
        let hh = (self.config.height / 2).max(1) as f32;
        let proj = Mat4::perspective_rh(60.0_f32.to_radians(), fw / fh, 0.1, 800.0);
        let inv_proj = proj.inverse();

        self.queue.write_buffer(
            &self.sky_uniform_buffer,
            0,
            bytemuck::cast_slice(&[SkyUniform {
                inv_view_proj: view_proj.inverse().to_cols_array_2d(),
                camera_pos: [camera_pos.x, camera_pos.y, camera_pos.z, 1.0],
                sun_dir: [sun_dir.x, sun_dir.y, sun_dir.z, 0.0],
                params: [
                    self.sky_time,
                    self.post_settings.sun_size,
                    self.post_settings.cloud_density,
                    if self.post_settings.sky_enabled { 1.0 } else { 0.0 },
                ],
            }]),
        );

        self.queue.write_buffer(
            &self.ssao_uniform_buffer,
            0,
            bytemuck::cast_slice(&[SsaoUniform {
                inv_proj: inv_proj.to_cols_array_2d(),
                proj: proj.to_cols_array_2d(),
                screen_size: [fw, fh, 1.0 / fw, 1.0 / fh],
                params: [
                    self.post_settings.ssao_radius,
                    self.post_settings.ssao_bias,
                    self.post_settings.ssao_intensity,
                    if self.post_settings.ssao_enabled { 1.0 } else { 0.0 },
                ],
            }]),
        );

        self.queue.write_buffer(
            &self.bloom_pre_buffer,
            0,
            bytemuck::cast_slice(&[BloomUniform {
                texel_dir: [1.0 / fw, 1.0 / fh, self.post_settings.bloom_threshold, 0.25],
            }]),
        );
        self.queue.write_buffer(
            &self.bloom_h_buffer,
            0,
            bytemuck::cast_slice(&[BloomUniform {
                texel_dir: [1.5 / hw, 0.0, 0.0, 0.0],
            }]),
        );
        self.queue.write_buffer(
            &self.bloom_v_buffer,
            0,
            bytemuck::cast_slice(&[BloomUniform {
                texel_dir: [0.0, 1.5 / hh, 0.0, 0.0],
            }]),
        );

        self.queue.write_buffer(
            &self.post_uniform_buffer,
            0,
            bytemuck::cast_slice(&[PostUniform {
                inv_proj: inv_proj.to_cols_array_2d(),
                sun_dir: [sun_dir.x, sun_dir.y, sun_dir.z, 0.0],
                screen_size: [fw, fh, 1.0 / fw, 1.0 / fh],
                fog_params: [
                    if self.post_settings.fog_enabled { 1.0 } else { 0.0 },
                    self.post_settings.fog_start,
                    self.post_settings.fog_end,
                    self.post_settings.fog_density,
                ],
                dof_params: [
                    if self.post_settings.dof_enabled { 1.0 } else { 0.0 },
                    self.post_settings.dof_focus_dist,
                    self.post_settings.dof_focus_range,
                    self.post_settings.dof_strength,
                ],
                color_params: [
                    self.post_settings.exposure,
                    self.post_settings.contrast,
                    self.post_settings.saturation,
                    self.post_settings.vignette,
                ],
                fx_params: [
                    if self.post_settings.ssao_enabled { 1.0 } else { 0.0 },
                    self.post_settings.ssao_intensity,
                    if self.post_settings.bloom_enabled { 1.0 } else { 0.0 },
                    self.post_settings.bloom_intensity,
                ],
            }]),
        );

        // 2. Pass Principal do Mundo (Offscreen HDR + Skybox Dinâmico)
        {
            let mut pass = encoder.begin_render_pass(&wgpu::RenderPassDescriptor {
                label: Some("World Pass HDR"),
                color_attachments: &[Some(wgpu::RenderPassColorAttachment {
                    view: &self.post_targets.scene_color_view,
                    resolve_target: None,
                    ops: wgpu::Operations {
                        load: wgpu::LoadOp::Clear(wgpu::Color {
                            r: 0.53,
                            g: 0.72,
                            b: 0.92,
                            a: 1.0,
                        }),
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
                occlusion_query_set: None,
                timestamp_writes: None,
            });

            pass.set_pipeline(&self.sky_pipeline);
            pass.set_bind_group(0, &self.sky_bind_group, &[]);
            pass.draw(0..3, 0..1);

            if self.terrain_version > 0 {
                pass.set_pipeline(&self.world_pipeline);
                pass.set_bind_group(0, &self.camera_bind_group, &[]);
                pass.set_vertex_buffer(0, self.terrain_vb.slice(..));
                pass.set_vertex_buffer(1, self.terrain_instance_buffer.slice(..));
                pass.set_index_buffer(self.terrain_ib.slice(..), wgpu::IndexFormat::Uint32);
                pass.draw_indexed(0..self.terrain_index_count, 0, 0..1);
            }

            if count > 0 {
                pass.set_pipeline(&self.world_pipeline);
                pass.set_bind_group(0, &self.camera_bind_group, &[]);
                pass.set_vertex_buffer(0, self.cube_vb.slice(..));
                pass.set_vertex_buffer(1, self.instance_buffer.slice(..));
                pass.set_index_buffer(self.cube_ib.slice(..), wgpu::IndexFormat::Uint16);
                pass.draw_indexed(0..self.cube_index_count, 0, 0..count as u32);
            }

            if skinned_draw.is_some() {
                pass.set_pipeline(&self.skinned_pipeline);
                pass.set_bind_group(0, &self.camera_bind_group, &[]);
                pass.set_bind_group(1, &self.skinned_bind_group, &[]);
                pass.set_vertex_buffer(0, self.skinned_vb.slice(..));
                pass.set_index_buffer(self.skinned_ib.slice(..), wgpu::IndexFormat::Uint16);
                pass.draw_indexed(0..self.skinned_index_count, 0, 0..1);
            }
        }

        // 2b. Pass de SSAO (meia resolução)
        if self.post_settings.ssao_enabled {
            let mut ssao_pass = encoder.begin_render_pass(&wgpu::RenderPassDescriptor {
                label: Some("SSAO Pass"),
                color_attachments: &[Some(wgpu::RenderPassColorAttachment {
                    view: &self.post_targets.ssao_view,
                    resolve_target: None,
                    ops: wgpu::Operations {
                        load: wgpu::LoadOp::Clear(wgpu::Color::WHITE),
                        store: wgpu::StoreOp::Store,
                    },
                })],
                depth_stencil_attachment: None,
                occlusion_query_set: None,
                timestamp_writes: None,
            });
            ssao_pass.set_pipeline(&self.ssao_pipeline);
            ssao_pass.set_bind_group(0, &self.post_targets.ssao_bg, &[]);
            ssao_pass.draw(0..3, 0..1);
        }

        // 2c. Passes de Bloom (Prefilter + Blur H + Blur V)
        if self.post_settings.bloom_enabled {
            {
                let mut pre_pass = encoder.begin_render_pass(&wgpu::RenderPassDescriptor {
                    label: Some("Bloom Prefilter Pass"),
                    color_attachments: &[Some(wgpu::RenderPassColorAttachment {
                        view: &self.post_targets.bloom_a_view,
                        resolve_target: None,
                        ops: wgpu::Operations {
                            load: wgpu::LoadOp::Clear(wgpu::Color::BLACK),
                            store: wgpu::StoreOp::Store,
                        },
                    })],
                    depth_stencil_attachment: None,
                    occlusion_query_set: None,
                    timestamp_writes: None,
                });
                pre_pass.set_pipeline(&self.bloom_prefilter_pipeline);
                pre_pass.set_bind_group(0, &self.post_targets.bloom_prefilter_bg, &[]);
                pre_pass.draw(0..3, 0..1);
            }
            {
                let mut h_pass = encoder.begin_render_pass(&wgpu::RenderPassDescriptor {
                    label: Some("Bloom Blur H Pass"),
                    color_attachments: &[Some(wgpu::RenderPassColorAttachment {
                        view: &self.post_targets.bloom_b_view,
                        resolve_target: None,
                        ops: wgpu::Operations {
                            load: wgpu::LoadOp::Clear(wgpu::Color::BLACK),
                            store: wgpu::StoreOp::Store,
                        },
                    })],
                    depth_stencil_attachment: None,
                    occlusion_query_set: None,
                    timestamp_writes: None,
                });
                h_pass.set_pipeline(&self.bloom_blur_pipeline);
                h_pass.set_bind_group(0, &self.post_targets.bloom_blur_h_bg, &[]);
                h_pass.draw(0..3, 0..1);
            }
            {
                let mut v_pass = encoder.begin_render_pass(&wgpu::RenderPassDescriptor {
                    label: Some("Bloom Blur V Pass"),
                    color_attachments: &[Some(wgpu::RenderPassColorAttachment {
                        view: &self.post_targets.bloom_a_view,
                        resolve_target: None,
                        ops: wgpu::Operations {
                            load: wgpu::LoadOp::Clear(wgpu::Color::BLACK),
                            store: wgpu::StoreOp::Store,
                        },
                    })],
                    depth_stencil_attachment: None,
                    occlusion_query_set: None,
                    timestamp_writes: None,
                });
                v_pass.set_pipeline(&self.bloom_blur_pipeline);
                v_pass.set_bind_group(0, &self.post_targets.bloom_blur_v_bg, &[]);
                v_pass.draw(0..3, 0..1);
            }
        }

        // 2d. Pass Final de Pós-processamento (DoF, SSAO, Fog, Bloom, Tone Mapping)
        {
            let mut post_pass = encoder.begin_render_pass(&wgpu::RenderPassDescriptor {
                label: Some("PostProcess Composite Pass"),
                color_attachments: &[Some(wgpu::RenderPassColorAttachment {
                    view: &view,
                    resolve_target: None,
                    ops: wgpu::Operations {
                        load: wgpu::LoadOp::Clear(wgpu::Color::BLACK),
                        store: wgpu::StoreOp::Store,
                    },
                })],
                depth_stencil_attachment: None,
                occlusion_query_set: None,
                timestamp_writes: None,
            });
            post_pass.set_pipeline(&self.post_pipeline);
            post_pass.set_bind_group(0, &self.post_targets.post_bg, &[]);
            post_pass.draw(0..3, 0..1);
        }

        // 3. Pass de Interface 2D (Menus, HUD, Pausa)
        let ui_vcount = ui_draw.vertices.len().min(self.ui_max_vertices);
        let ui_icount = ui_draw.indices.len().min(self.ui_max_indices);
        if ui_vcount > 0 && ui_icount > 0 {
            self.queue.write_buffer(
                &self.ui_uniform_buffer,
                0,
                bytemuck::cast_slice(&[UiUniform {
                    screen_size: [self.config.width as f32, self.config.height as f32],
                    _pad: [0.0, 0.0],
                }]),
            );
            self.queue.write_buffer(
                &self.ui_vb,
                0,
                bytemuck::cast_slice(&ui_draw.vertices[..ui_vcount]),
            );
            self.queue.write_buffer(
                &self.ui_ib,
                0,
                bytemuck::cast_slice(&ui_draw.indices[..ui_icount]),
            );

            let mut ui_pass = encoder.begin_render_pass(&wgpu::RenderPassDescriptor {
                label: Some("UI Pass"),
                color_attachments: &[Some(wgpu::RenderPassColorAttachment {
                    view: &view,
                    resolve_target: None,
                    ops: wgpu::Operations {
                        load: wgpu::LoadOp::Load,
                        store: wgpu::StoreOp::Store,
                    },
                })],
                depth_stencil_attachment: None,
                occlusion_query_set: None,
                timestamp_writes: None,
            });

            ui_pass.set_pipeline(&self.ui_pipeline);
            ui_pass.set_bind_group(0, &self.ui_bind_group, &[]);
            ui_pass.set_vertex_buffer(0, self.ui_vb.slice(..));
            ui_pass.set_index_buffer(self.ui_ib.slice(..), wgpu::IndexFormat::Uint32);
            ui_pass.draw_indexed(0..ui_icount as u32, 0, 0..1);
        }

        self.queue.submit(std::iter::once(encoder.finish()));
        output.present();
        Ok(())
    }
}

fn build_unit_cube() -> (Vec<Vertex>, Vec<u16>) {
    let c = [1.0, 1.0, 1.0];
    let vertices = vec![
        Vertex { position: [-0.5, -0.5,  0.5], normal: [0.0, 0.0, 1.0], color: c },
        Vertex { position: [ 0.5, -0.5,  0.5], normal: [0.0, 0.0, 1.0], color: c },
        Vertex { position: [ 0.5,  0.5,  0.5], normal: [0.0, 0.0, 1.0], color: c },
        Vertex { position: [-0.5,  0.5,  0.5], normal: [0.0, 0.0, 1.0], color: c },

        Vertex { position: [ 0.5, -0.5, -0.5], normal: [0.0, 0.0, -1.0], color: c },
        Vertex { position: [-0.5, -0.5, -0.5], normal: [0.0, 0.0, -1.0], color: c },
        Vertex { position: [-0.5,  0.5, -0.5], normal: [0.0, 0.0, -1.0], color: c },
        Vertex { position: [ 0.5,  0.5, -0.5], normal: [0.0, 0.0, -1.0], color: c },

        Vertex { position: [ 0.5, -0.5,  0.5], normal: [1.0, 0.0, 0.0], color: c },
        Vertex { position: [ 0.5, -0.5, -0.5], normal: [1.0, 0.0, 0.0], color: c },
        Vertex { position: [ 0.5,  0.5, -0.5], normal: [1.0, 0.0, 0.0], color: c },
        Vertex { position: [ 0.5,  0.5,  0.5], normal: [1.0, 0.0, 0.0], color: c },

        Vertex { position: [-0.5, -0.5, -0.5], normal: [-1.0, 0.0, 0.0], color: c },
        Vertex { position: [-0.5, -0.5,  0.5], normal: [-1.0, 0.0, 0.0], color: c },
        Vertex { position: [-0.5,  0.5,  0.5], normal: [-1.0, 0.0, 0.0], color: c },
        Vertex { position: [-0.5,  0.5, -0.5], normal: [-1.0, 0.0, 0.0], color: c },

        Vertex { position: [-0.5,  0.5,  0.5], normal: [0.0, 1.0, 0.0], color: c },
        Vertex { position: [ 0.5,  0.5,  0.5], normal: [0.0, 1.0, 0.0], color: c },
        Vertex { position: [ 0.5,  0.5, -0.5], normal: [0.0, 1.0, 0.0], color: c },
        Vertex { position: [-0.5,  0.5, -0.5], normal: [0.0, 1.0, 0.0], color: c },

        Vertex { position: [-0.5, -0.5, -0.5], normal: [0.0, -1.0, 0.0], color: c },
        Vertex { position: [ 0.5, -0.5, -0.5], normal: [0.0, -1.0, 0.0], color: c },
        Vertex { position: [ 0.5, -0.5,  0.5], normal: [0.0, -1.0, 0.0], color: c },
        Vertex { position: [-0.5, -0.5,  0.5], normal: [0.0, -1.0, 0.0], color: c },
    ];

    let indices: Vec<u16> = (0..6)
        .flat_map(|face| {
            let base = (face * 4) as u16;
            [base, base + 1, base + 2, base, base + 2, base + 3]
        })
        .collect();

    (vertices, indices)
}
