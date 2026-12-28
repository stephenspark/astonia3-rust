//! wgpu device/surface initialization, pipeline creation, shader hot-reload, offscreen targets, and resize.
//! Extracted from `renderer.rs`.

use super::*;

pub(super) struct BindGroupLayouts {
    pub(super) tex_bgl: wgpu::BindGroupLayout,
    pub(super) scene_bgl: wgpu::BindGroupLayout,
    pub(super) rt_gi_bgl: wgpu::BindGroupLayout,
    pub(super) post_bgl: wgpu::BindGroupLayout,
    pub(super) world_post_bgl: wgpu::BindGroupLayout,
    pub(super) comp_bgl: wgpu::BindGroupLayout,
    pub(super) part_cs_bgl: wgpu::BindGroupLayout,
    pub(super) part_draw_bgl: wgpu::BindGroupLayout,
    pub(super) mesh3d_bgl: wgpu::BindGroupLayout,
}

pub(super) fn create_bind_group_layouts(device: &wgpu::Device) -> BindGroupLayouts {
    let tex_bgl = device.create_bind_group_layout(&wgpu::BindGroupLayoutDescriptor {
        label: Some("tex_bgl"),
        entries: &[
            wgpu::BindGroupLayoutEntry {
                binding: 0,
                visibility: wgpu::ShaderStages::FRAGMENT,
                ty: wgpu::BindingType::Texture {
                    sample_type: wgpu::TextureSampleType::Float { filterable: true },
                    view_dimension: wgpu::TextureViewDimension::D2,
                    multisampled: false,
                },
                count: None,
            },
            wgpu::BindGroupLayoutEntry {
                binding: 1,
                visibility: wgpu::ShaderStages::FRAGMENT,
                ty: wgpu::BindingType::Sampler(wgpu::SamplerBindingType::Filtering),
                count: None,
            },
        ],
    });

    let scene_bgl = device.create_bind_group_layout(&wgpu::BindGroupLayoutDescriptor {
        label: Some("scene_bgl"),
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
                ty: wgpu::BindingType::Sampler(wgpu::SamplerBindingType::Filtering),
                count: None,
            },
            wgpu::BindGroupLayoutEntry {
                binding: 4,
                visibility: wgpu::ShaderStages::FRAGMENT,
                ty: wgpu::BindingType::Sampler(wgpu::SamplerBindingType::Filtering),
                count: None,
            },
            wgpu::BindGroupLayoutEntry {
                binding: 5,
                visibility: wgpu::ShaderStages::FRAGMENT,
                ty: wgpu::BindingType::Texture {
                    sample_type: wgpu::TextureSampleType::Float { filterable: true },
                    view_dimension: wgpu::TextureViewDimension::D2,
                    multisampled: false,
                },
                count: None,
            },
        ],
    });

    let rt_gi_bgl = device.create_bind_group_layout(&wgpu::BindGroupLayoutDescriptor {
        label: Some("rt_gi_bgl"),
        entries: &[
            wgpu::BindGroupLayoutEntry {
                binding: 0,
                visibility: wgpu::ShaderStages::FRAGMENT,
                ty: wgpu::BindingType::Texture {
                    sample_type: wgpu::TextureSampleType::Float { filterable: true },
                    view_dimension: wgpu::TextureViewDimension::D2,
                    multisampled: false,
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
            wgpu::BindGroupLayoutEntry {
                binding: 3,
                visibility: wgpu::ShaderStages::FRAGMENT,
                ty: wgpu::BindingType::Sampler(wgpu::SamplerBindingType::Filtering),
                count: None,
            },
            wgpu::BindGroupLayoutEntry {
                binding: 4,
                visibility: wgpu::ShaderStages::FRAGMENT,
                ty: wgpu::BindingType::Buffer {
                    ty: wgpu::BufferBindingType::Uniform,
                    has_dynamic_offset: false,
                    min_binding_size: None,
                },
                count: None,
            },
        ],
    });

    let post_bgl = device.create_bind_group_layout(&wgpu::BindGroupLayoutDescriptor {
        label: Some("post_bgl"),
        entries: &[
            wgpu::BindGroupLayoutEntry {
                binding: 0,
                visibility: wgpu::ShaderStages::FRAGMENT,
                ty: wgpu::BindingType::Texture {
                    sample_type: wgpu::TextureSampleType::Float { filterable: true },
                    view_dimension: wgpu::TextureViewDimension::D2,
                    multisampled: false,
                },
                count: None,
            },
            wgpu::BindGroupLayoutEntry {
                binding: 1,
                visibility: wgpu::ShaderStages::FRAGMENT,
                ty: wgpu::BindingType::Sampler(wgpu::SamplerBindingType::Filtering),
                count: None,
            },
            wgpu::BindGroupLayoutEntry {
                binding: 2,
                visibility: wgpu::ShaderStages::FRAGMENT,
                ty: wgpu::BindingType::Buffer {
                    ty: wgpu::BufferBindingType::Uniform,
                    has_dynamic_offset: false,
                    min_binding_size: None,
                },
                count: None,
            },
        ],
    });

    let world_post_bgl = device.create_bind_group_layout(&wgpu::BindGroupLayoutDescriptor {
        label: Some("world_post_bgl"),
        entries: &[
            wgpu::BindGroupLayoutEntry {
                binding: 0,
                visibility: wgpu::ShaderStages::FRAGMENT,
                ty: wgpu::BindingType::Texture {
                    sample_type: wgpu::TextureSampleType::Float { filterable: true },
                    view_dimension: wgpu::TextureViewDimension::D2,
                    multisampled: false,
                },
                count: None,
            },
            wgpu::BindGroupLayoutEntry {
                binding: 1,
                visibility: wgpu::ShaderStages::FRAGMENT,
                ty: wgpu::BindingType::Sampler(wgpu::SamplerBindingType::Filtering),
                count: None,
            },
            wgpu::BindGroupLayoutEntry {
                binding: 2,
                visibility: wgpu::ShaderStages::FRAGMENT,
                ty: wgpu::BindingType::Buffer {
                    ty: wgpu::BufferBindingType::Uniform,
                    has_dynamic_offset: false,
                    min_binding_size: None,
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
                    sample_type: wgpu::TextureSampleType::Float { filterable: true },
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

    let comp_bgl = device.create_bind_group_layout(&wgpu::BindGroupLayoutDescriptor {
        label: Some("comp_bgl"),
        entries: &[
            wgpu::BindGroupLayoutEntry {
                binding: 0,
                visibility: wgpu::ShaderStages::FRAGMENT,
                ty: wgpu::BindingType::Texture {
                    sample_type: wgpu::TextureSampleType::Float { filterable: true },
                    view_dimension: wgpu::TextureViewDimension::D2,
                    multisampled: false,
                },
                count: None,
            },
            wgpu::BindGroupLayoutEntry {
                binding: 1,
                visibility: wgpu::ShaderStages::FRAGMENT,
                ty: wgpu::BindingType::Sampler(wgpu::SamplerBindingType::Filtering),
                count: None,
            },
            wgpu::BindGroupLayoutEntry {
                binding: 2,
                visibility: wgpu::ShaderStages::FRAGMENT,
                ty: wgpu::BindingType::Buffer {
                    ty: wgpu::BufferBindingType::Uniform,
                    has_dynamic_offset: false,
                    min_binding_size: None,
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
        ],
    });

    let part_cs_bgl = device.create_bind_group_layout(&wgpu::BindGroupLayoutDescriptor {
        label: Some("part_cs_bgl"),
        entries: &[
            wgpu::BindGroupLayoutEntry {
                binding: 0,
                visibility: wgpu::ShaderStages::COMPUTE,
                ty: wgpu::BindingType::Buffer {
                    ty: wgpu::BufferBindingType::Storage { read_only: false },
                    has_dynamic_offset: false,
                    min_binding_size: None,
                },
                count: None,
            },
            wgpu::BindGroupLayoutEntry {
                binding: 1,
                visibility: wgpu::ShaderStages::COMPUTE,
                ty: wgpu::BindingType::Buffer {
                    ty: wgpu::BufferBindingType::Uniform,
                    has_dynamic_offset: false,
                    min_binding_size: None,
                },
                count: None,
            },
            wgpu::BindGroupLayoutEntry {
                binding: 2,
                visibility: wgpu::ShaderStages::COMPUTE,
                ty: wgpu::BindingType::Texture {
                    sample_type: wgpu::TextureSampleType::Float { filterable: true },
                    view_dimension: wgpu::TextureViewDimension::D2,
                    multisampled: false,
                },
                count: None,
            },
            wgpu::BindGroupLayoutEntry {
                binding: 3,
                visibility: wgpu::ShaderStages::COMPUTE,
                ty: wgpu::BindingType::Sampler(wgpu::SamplerBindingType::Filtering),
                count: None,
            },
        ],
    });

    let part_draw_bgl = device.create_bind_group_layout(&wgpu::BindGroupLayoutDescriptor {
        label: Some("part_draw_bgl"),
        entries: &[
            wgpu::BindGroupLayoutEntry {
                binding: 0,
                visibility: wgpu::ShaderStages::VERTEX,
                ty: wgpu::BindingType::Buffer {
                    ty: wgpu::BufferBindingType::Storage { read_only: true },
                    has_dynamic_offset: false,
                    min_binding_size: None,
                },
                count: None,
            },
            wgpu::BindGroupLayoutEntry {
                binding: 1,
                visibility: wgpu::ShaderStages::VERTEX,
                ty: wgpu::BindingType::Buffer {
                    ty: wgpu::BufferBindingType::Uniform,
                    has_dynamic_offset: false,
                    min_binding_size: None,
                },
                count: None,
            },
        ],
    });

    let mesh3d_bgl = device.create_bind_group_layout(&wgpu::BindGroupLayoutDescriptor {
        label: Some("mesh3d_bgl"),
        entries: &[
            wgpu::BindGroupLayoutEntry {
                binding: 0,
                visibility: wgpu::ShaderStages::VERTEX_FRAGMENT,
                ty: wgpu::BindingType::Buffer {
                    ty: wgpu::BufferBindingType::Storage { read_only: true },
                    has_dynamic_offset: false,
                    min_binding_size: None,
                },
                count: None,
            },
            wgpu::BindGroupLayoutEntry {
                binding: 1,
                visibility: wgpu::ShaderStages::VERTEX,
                ty: wgpu::BindingType::Buffer {
                    ty: wgpu::BufferBindingType::Storage { read_only: true },
                    has_dynamic_offset: false,
                    min_binding_size: None,
                },
                count: None,
            },
        ],
    });

    BindGroupLayouts {
        tex_bgl,
        scene_bgl,
        rt_gi_bgl,
        post_bgl,
        world_post_bgl,
        comp_bgl,
        part_cs_bgl,
        part_draw_bgl,
        mesh3d_bgl,
    }
}

impl WgpuRenderer {
    pub fn new_from_window(
        window: std::sync::Arc<winit::window::Window>,
        width: u32,
        height: u32,
        max_sc: usize,
    ) -> Result<Self, String> {
        let mut desc = wgpu::InstanceDescriptor::new_without_display_handle();
        desc.backends = wgpu::Backends::PRIMARY;
        let instance = wgpu::Instance::new(desc);
        let surface =
            instance.create_surface(window).map_err(|e| format!("create_surface: {e}"))?;
        Self::new_from_surface(instance, surface, width, height, max_sc)
    }

    pub fn new_from_surface(
        instance: wgpu::Instance,
        surface: wgpu::Surface<'static>,
        width: u32,
        height: u32,
        max_sc: usize,
    ) -> Result<Self, String> {
        let _ = &instance;

        let adapter = pollster::block_on(instance.request_adapter(&wgpu::RequestAdapterOptions {
            power_preference: wgpu::PowerPreference::HighPerformance,
            compatible_surface: Some(&surface),
            force_fallback_adapter: false,
            apply_limit_buckets: false,
        }))
        .map_err(|e| format!("No DX12/Vulkan GPU adapter found: {e}"))?;

        let info = adapter.get_info();
        let backend_name = match info.backend {
            wgpu::Backend::Dx12 => "DX12".to_string(),
            wgpu::Backend::Vulkan => "Vulkan".to_string(),
            other => format!("{other:?}"),
        };
        let adapter_name = info.name.clone();

        let (device, queue) = pollster::block_on(adapter.request_device(&wgpu::DeviceDescriptor {
            label: Some("astonia_wgpu_device"),
            required_features: wgpu::Features::empty(),
            required_limits: wgpu::Limits::default().using_resolution(adapter.limits()),
            memory_hints: wgpu::MemoryHints::Performance,
            ..Default::default()
        }))
        .map_err(|e| format!("request_device: {e}"))?;

        let caps = surface.get_capabilities(&adapter);
        let sdr_format = caps
            .formats
            .iter()
            .copied()
            .find(|f| {
                *f == wgpu::TextureFormat::Bgra8Unorm || *f == wgpu::TextureFormat::Rgba8Unorm
            })
            .unwrap_or(caps.formats[0]);
        let hdr_format_opt =
            caps.formats.iter().copied().find(|f| *f == wgpu::TextureFormat::Rgba16Float);
        let swap_format = sdr_format;

        let present_mode = if caps.present_modes.contains(&wgpu::PresentMode::Mailbox) {
            wgpu::PresentMode::Mailbox
        } else if caps.present_modes.contains(&wgpu::PresentMode::Immediate) {
            wgpu::PresentMode::Immediate
        } else {
            wgpu::PresentMode::Fifo
        };

        let cw = width.max(1);
        let ch = height.max(1);
        let config = wgpu::SurfaceConfiguration {
            usage: wgpu::TextureUsages::RENDER_ATTACHMENT,
            format: swap_format,
            color_space: wgpu::SurfaceColorSpace::Auto,
            width: cw,
            height: ch,
            present_mode,
            alpha_mode: caps.alpha_modes[0],
            view_formats: vec![],
            desired_maximum_frame_latency: 2,
        };
        surface.configure(&device, &config);

        let sampler_linear = device.create_sampler(&wgpu::SamplerDescriptor {
            label: Some("linear_clamp"),
            address_mode_u: wgpu::AddressMode::ClampToEdge,
            address_mode_v: wgpu::AddressMode::ClampToEdge,
            mag_filter: wgpu::FilterMode::Linear,
            min_filter: wgpu::FilterMode::Linear,
            mipmap_filter: wgpu::MipmapFilterMode::Linear,
            ..Default::default()
        });

        let sampler_nearest = device.create_sampler(&wgpu::SamplerDescriptor {
            label: Some("nearest_clamp"),
            address_mode_u: wgpu::AddressMode::ClampToEdge,
            address_mode_v: wgpu::AddressMode::ClampToEdge,
            mag_filter: wgpu::FilterMode::Nearest,
            min_filter: wgpu::FilterMode::Nearest,
            mipmap_filter: wgpu::MipmapFilterMode::Nearest,
            ..Default::default()
        });

        let BindGroupLayouts {
            tex_bgl,
            scene_bgl,
            rt_gi_bgl,
            post_bgl,
            world_post_bgl,
            comp_bgl,
            part_cs_bgl,
            part_draw_bgl,
            mesh3d_bgl,
        } = create_bind_group_layouts(&device);

        let pipes = Self::build_pipelines(
            &device,
            include_str!("../shaders.wgsl"),
            &tex_bgl,
            &scene_bgl,
            &rt_gi_bgl,
            &post_bgl,
            &world_post_bgl,
            &comp_bgl,
            &part_cs_bgl,
            &part_draw_bgl,
            &mesh3d_bgl,
            swap_format,
        );

        let u_scene = device.create_buffer(&wgpu::BufferDescriptor {
            label: Some("u_scene"),
            size: std::mem::size_of::<SceneUniforms>() as u64,
            usage: wgpu::BufferUsages::UNIFORM | wgpu::BufferUsages::COPY_DST,
            mapped_at_creation: false,
        });

        let rt_grid_tex = device.create_texture(&wgpu::TextureDescriptor {
            label: Some("rt_grid_tex"),
            size: wgpu::Extent3d { width: RT_GRID_W, height: RT_GRID_H, depth_or_array_layers: 1 },
            mip_level_count: 1,
            sample_count: 1,
            dimension: wgpu::TextureDimension::D2,
            format: wgpu::TextureFormat::Rgba8Unorm,
            usage: wgpu::TextureUsages::TEXTURE_BINDING | wgpu::TextureUsages::COPY_DST,
            view_formats: &[],
            texture_binding_view_dimension: None,
        });
        let rt_grid_view = rt_grid_tex.create_view(&wgpu::TextureViewDescriptor::default());

        let make_rt_gi = |label: &str| {
            let tex = device.create_texture(&wgpu::TextureDescriptor {
                label: Some(label),
                size: wgpu::Extent3d { width: RT_GI_W, height: RT_GI_H, depth_or_array_layers: 1 },
                mip_level_count: 1,
                sample_count: 1,
                dimension: wgpu::TextureDimension::D2,
                format: wgpu::TextureFormat::Rgba16Float,
                usage: wgpu::TextureUsages::RENDER_ATTACHMENT
                    | wgpu::TextureUsages::TEXTURE_BINDING,
                view_formats: &[],
                texture_binding_view_dimension: None,
            });
            let view = tex.create_view(&wgpu::TextureViewDescriptor::default());
            (tex, view)
        };
        let (rt_gi_a_tex, rt_gi_a_view) = make_rt_gi("rt_gi_a");
        let (rt_gi_b_tex, rt_gi_b_view) = make_rt_gi("rt_gi_b");

        let targets = Self::create_offscreen_targets(
            &device,
            &post_bgl,
            &world_post_bgl,
            &comp_bgl,
            &sampler_linear,
            &sampler_nearest,
            &rt_grid_view,
            &rt_gi_a_view,
            &rt_gi_b_view,
            cw,
            ch,
        );

        let (bg_scene_a, bg_scene_b, bg_water_a, bg_water_b) = Self::build_scene_bgs(
            &device,
            &scene_bgl,
            &u_scene,
            &rt_grid_view,
            &rt_gi_a_view,
            &rt_gi_b_view,
            &sampler_linear,
            &sampler_nearest,
            &targets.frosted_view,
            &targets.world_snap_view,
        );

        let make_bg_rt_gi = |label: &str, prev_view: &wgpu::TextureView| {
            device.create_bind_group(&wgpu::BindGroupDescriptor {
                label: Some(label),
                layout: &rt_gi_bgl,
                entries: &[
                    wgpu::BindGroupEntry {
                        binding: 0,
                        resource: wgpu::BindingResource::TextureView(&rt_grid_view),
                    },
                    wgpu::BindGroupEntry {
                        binding: 1,
                        resource: wgpu::BindingResource::TextureView(prev_view),
                    },
                    wgpu::BindGroupEntry {
                        binding: 2,
                        resource: wgpu::BindingResource::Sampler(&sampler_linear),
                    },
                    wgpu::BindGroupEntry {
                        binding: 3,
                        resource: wgpu::BindingResource::Sampler(&sampler_nearest),
                    },
                    wgpu::BindGroupEntry { binding: 4, resource: u_scene.as_entire_binding() },
                ],
            })
        };
        let bg_rt_gi_from_a = make_bg_rt_gi("bg_rt_gi_from_a", &rt_gi_a_view);
        let bg_rt_gi_from_b = make_bg_rt_gi("bg_rt_gi_from_b", &rt_gi_b_view);

        // GPU Compute Particle storage buffer (4,096 slots, zero-initialized = dead)
        let part_buf = device.create_buffer(&wgpu::BufferDescriptor {
            label: Some("gpu_particles_storage"),
            size: (MAX_GPU_PARTICLES * std::mem::size_of::<GpuParticle>()) as u64,
            usage: wgpu::BufferUsages::STORAGE | wgpu::BufferUsages::COPY_DST,
            mapped_at_creation: false,
        });
        let u_part_sim = device.create_buffer(&wgpu::BufferDescriptor {
            label: Some("u_part_sim"),
            size: std::mem::size_of::<ParticleSimUniforms>() as u64,
            usage: wgpu::BufferUsages::UNIFORM | wgpu::BufferUsages::COPY_DST,
            mapped_at_creation: false,
        });
        let bg_part_cs = device.create_bind_group(&wgpu::BindGroupDescriptor {
            label: Some("bg_part_cs"),
            layout: &part_cs_bgl,
            entries: &[
                wgpu::BindGroupEntry { binding: 0, resource: part_buf.as_entire_binding() },
                wgpu::BindGroupEntry { binding: 1, resource: u_part_sim.as_entire_binding() },
                wgpu::BindGroupEntry {
                    binding: 2,
                    resource: wgpu::BindingResource::TextureView(&rt_grid_view),
                },
                wgpu::BindGroupEntry {
                    binding: 3,
                    resource: wgpu::BindingResource::Sampler(&sampler_nearest),
                },
            ],
        });
        let bg_part_draw = device.create_bind_group(&wgpu::BindGroupDescriptor {
            label: Some("bg_part_draw"),
            layout: &part_draw_bgl,
            entries: &[
                wgpu::BindGroupEntry { binding: 0, resource: part_buf.as_entire_binding() },
                wgpu::BindGroupEntry { binding: 1, resource: u_part_sim.as_entire_binding() },
            ],
        });

        let white_tex = Self::upload_rgba_tex(
            &device,
            &queue,
            &tex_bgl,
            &sampler_linear,
            &sampler_nearest,
            1,
            1,
            &[255, 255, 255, 255],
        );
        let minimap_rgba = vec![0u8; (RT_GRID_W * RT_GRID_H * 4) as usize];
        let minimap_tex = Self::upload_rgba_tex(
            &device,
            &queue,
            &tex_bgl,
            &sampler_linear,
            &sampler_nearest,
            RT_GRID_W,
            RT_GRID_H,
            &minimap_rgba,
        );

        let vbuf_cap = 65536;
        let vbuf = device.create_buffer(&wgpu::BufferDescriptor {
            label: Some("quad_vbuf"),
            size: (vbuf_cap * std::mem::size_of::<QuadVertex>()) as u64,
            usage: wgpu::BufferUsages::VERTEX | wgpu::BufferUsages::COPY_DST,
            mapped_at_creation: false,
        });
        let water_vbuf_cap = 8192;
        let water_vbuf = device.create_buffer(&wgpu::BufferDescriptor {
            label: Some("water_vbuf"),
            size: (water_vbuf_cap * std::mem::size_of::<QuadVertex>()) as u64,
            usage: wgpu::BufferUsages::VERTEX | wgpu::BufferUsages::COPY_DST,
            mapped_at_creation: false,
        });

        let mesh3d_draw_cap = 512usize;
        let mesh3d_draw_buf = device.create_buffer(&wgpu::BufferDescriptor {
            label: Some("mesh3d_draw_buf"),
            size: (mesh3d_draw_cap * std::mem::size_of::<Mesh3DDrawGpu>()) as u64,
            usage: wgpu::BufferUsages::STORAGE | wgpu::BufferUsages::COPY_DST,
            mapped_at_creation: false,
        });
        let mesh3d_joint_cap = 64 * crate::model3d::MAX_JOINTS_PER_CHAR;
        let mesh3d_joint_buf = device.create_buffer(&wgpu::BufferDescriptor {
            label: Some("mesh3d_joint_buf"),
            size: (mesh3d_joint_cap * std::mem::size_of::<crate::model3d::Mat4>()) as u64,
            usage: wgpu::BufferUsages::STORAGE | wgpu::BufferUsages::COPY_DST,
            mapped_at_creation: false,
        });
        let bg_mesh3d = device.create_bind_group(&wgpu::BindGroupDescriptor {
            label: Some("bg_mesh3d"),
            layout: &mesh3d_bgl,
            entries: &[
                wgpu::BindGroupEntry { binding: 0, resource: mesh3d_draw_buf.as_entire_binding() },
                wgpu::BindGroupEntry { binding: 1, resource: mesh3d_joint_buf.as_entire_binding() },
            ],
        });

        let mut sprites = Vec::with_capacity(max_sc);
        for _ in 0..max_sc {
            sprites.push(SpriteSlot::default());
        }

        let mut popups = Vec::with_capacity(24);
        for _ in 0..24 {
            popups.push(Popup::default());
        }

        let now = Instant::now();
        Ok(Self {
            surface,
            device,
            queue,
            config,
            sdr_format,
            hdr_format_opt,
            backend_name,
            adapter_name,
            tex_bgl,
            scene_bgl,
            rt_gi_bgl,
            post_bgl,
            world_post_bgl,
            comp_bgl,
            part_cs_bgl,
            part_draw_bgl,
            mesh3d_bgl,
            sampler_linear,
            sampler_nearest,
            pipes,
            white_tex,
            minimap_tex,
            minimap_rgba,
            minimap_dirty: true,
            targets,
            u_scene,
            bg_scene_a,
            bg_scene_b,
            bg_water_a,
            bg_water_b,
            part_buf,
            u_part_sim,
            bg_part_cs,
            bg_part_draw,
            particles: GpuParticleSpawner::new(),
            last_particle_time: now,
            rt_grid_tex,
            rt_grid_view,
            _rt_gi_a_tex: rt_gi_a_tex,
            rt_gi_a_view,
            _rt_gi_b_tex: rt_gi_b_tex,
            rt_gi_b_view,
            bg_rt_gi_from_a,
            bg_rt_gi_from_b,
            rt_grid_base: vec![0u8; (RT_GRID_W * RT_GRID_H * 4) as usize],
            rt_grid_cpu: vec![0u8; (RT_GRID_W * RT_GRID_H * 4) as usize],
            rt_dynamic_stamps: Vec::with_capacity(64),
            rt_dynamic_stamps_prev: Vec::with_capacity(64),
            rt_grid_dirty: false,
            rt_ping: 0,
            rt_frame_idx: 0,
            rt_map_ox: 400.0,
            rt_map_oy: -450.0,
            rt_prev_origin_x: 0,
            rt_prev_origin_y: 0,
            rt_origin_init: false,
            rt_tile_dx: 0.0,
            rt_tile_dy: 0.0,
            vbuf,
            vbuf_cap,
            water_vbuf,
            water_vbuf_cap,
            atlas: SpriteAtlas::new(),
            sprites,
            png_cache: PngDiskCache::new(),
            char_sheets: crate::char_sheet::CharSheetCache::new(),
            char_sheet_tex: Vec::new(),
            models3d_scanned: false,
            model3d_paths: std::collections::HashMap::new(),
            models3d: std::collections::HashMap::new(),
            item_models3d: std::collections::HashMap::new(),
            gpu_models3d: Vec::new(),
            model3d_loader: crate::model3d::Model3DAsyncLoader::new(),
            entity_anim: crate::model3d::EntityAnimTracker::default(),
            entity_hit_flash: std::collections::HashMap::new(),
            mesh3d_draw_buf,
            mesh3d_draw_cap,
            mesh3d_joint_buf,
            mesh3d_joint_cap,
            bg_mesh3d,
            mesh3d_draws: Vec::with_capacity(256),
            mesh3d_joints: Vec::with_capacity(1024),
            mesh3d_calls: Vec::with_capacity(64),
            mesh3d_char_count: 0,
            ttf_fonts: std::array::from_fn(|_| TtfSlot::default()),
            login_fonts: std::array::from_fn(|_| TtfSlot::default()),
            login_bg: None,
            login_banner: None,
            ui_action_bar: None,
            ui_login_panel: None,
            ui_crest_astonia: None,
            ui_radar_frame: None,
            ui_top_strip: None,
            ui_chat_frame: None,
            ui_button_crimson: None,
            ui_button_iron: None,
            ui_move_target: None,
            ui_bar_frame: None,
            ui_drawer_panel: None,
            ui_globe_frame: None,
            ui_class_warrior: None,
            ui_class_warrior_female: None,
            ui_class_mage: None,
            ui_class_mage_female: None,
            ui_class_seyan: None,
            ui_warning_crest: None,
            ui_card_bezel: None,
            ui_slot_well: None,
            ui_portrait_frame: None,
            ui_teleport_map: None,
            spell_icons: std::array::from_fn(|_| None),
            buff_icons: std::array::from_fn(|_| None),
            hud_icons: std::array::from_fn(|_| None),
            fkey_tex: [(0, None), (0, None), (0, None), (0, None)],
            ttf_fonts_ready: false,
            login_assets_ready: false,
            dst_x: 0,
            dst_y: 0,
            dst_w: cw as i32,
            dst_h: ch as i32,
            log_w: 800,
            log_h: 600,
            in_world_pass: false,
            world_x_offset: 0,
            world_y_offset: 0,
            cam_sub_x: 0.0,
            cam_sub_y: 0.0,
            cam_world_x: 0.0,
            cam_world_y: 0.0,
            world_batch_end: 0,
            photo_overlay_batch_start: 0,
            frame_lights: Vec::with_capacity(MAX_POINT_LIGHTS),
            is_indoor: false,
            is_night: false,
            env_hour: 12,
            player_hp_pct: 1.0,
            player_frozen: false,
            next_highlight_kind: 0,
            next_sprite_sub_x: 0.0,
            next_sprite_sub_y: 0.0,
            next_ui_icon_box: None,
            pending_shot: None,
            shockwaves: Vec::with_capacity(MAX_DISTORTIONS),
            frame_heat_zones: Vec::with_capacity(MAX_DISTORTIONS),
            shake_mag: 0.0,
            minimap_dots: Vec::with_capacity(128),
            verts: Vec::with_capacity(16384),
            batches: Vec::with_capacity(2048),
            water_verts: Vec::with_capacity(2048),
            water_batches: Vec::with_capacity(128),
            last_batch_count: 0,
            start_time: now,
            popups,
            cur_fps: 0.0,
            fps_frames: 0,
            fps_last_ms: 0,
            tuning: RenderTuning::default(),
            dragging_slider: None,
            panel_mouse_captured: false,
            rebind_action: None,
            hover_mx: 0.0,
            hover_my: 0.0,
            world_labels: Vec::with_capacity(64),
            world_unit_plates: Vec::with_capacity(64),
            speech_bubbles: Vec::with_capacity(16),
            target_frame: TargetFrameState::default(),
            hud_state: ModernHudState::default(),
            hud_chat_lines: Vec::with_capacity(16),
            hud_last_chat_sig: 0,
            hud_last_chat_time: now,
            hud_pending_action: 0,
            hud_mouse_captured: false,
            in_game_frame: false,
            bag_sort_rect: None,
            bag_loot_rect: None,
            shop_sell_junk_rect: None,
            shop_buyback_rect: None,
            auto_loot_mode: 0,
            is_admin: false,
            actions_tab: 0,
            pending_slash_cmd: None,
            spell_bar: Vec::new(),
            player_cast: None,
            pending_spell_cast: None,
            armed_spell: None,
            citem_batch_start: None,
            citem_batch_range: None,
            zone_map_open: false,
            player_coords: (0, 0),
            quest_tracker_collapsed: false,
            active_quests: Vec::new(),
            info_card: None,
            companion: ui::companion::CompanionUiState::default(),
            disconnect_overlay: None,
        })
    }

    #[allow(clippy::too_many_arguments)]
    pub(super) fn build_scene_bgs(
        device: &wgpu::Device,
        scene_bgl: &wgpu::BindGroupLayout,
        u_scene: &wgpu::Buffer,
        rt_grid_view: &wgpu::TextureView,
        rt_gi_a_view: &wgpu::TextureView,
        rt_gi_b_view: &wgpu::TextureView,
        sampler_linear: &wgpu::Sampler,
        sampler_nearest: &wgpu::Sampler,
        frosted_view: &wgpu::TextureView,
        world_snap_view: &wgpu::TextureView,
    ) -> (wgpu::BindGroup, wgpu::BindGroup, wgpu::BindGroup, wgpu::BindGroup) {
        let make = |label: &str, gi_view: &wgpu::TextureView, aux_view: &wgpu::TextureView| {
            device.create_bind_group(&wgpu::BindGroupDescriptor {
                label: Some(label),
                layout: scene_bgl,
                entries: &[
                    wgpu::BindGroupEntry { binding: 0, resource: u_scene.as_entire_binding() },
                    wgpu::BindGroupEntry {
                        binding: 1,
                        resource: wgpu::BindingResource::TextureView(rt_grid_view),
                    },
                    wgpu::BindGroupEntry {
                        binding: 2,
                        resource: wgpu::BindingResource::TextureView(gi_view),
                    },
                    wgpu::BindGroupEntry {
                        binding: 3,
                        resource: wgpu::BindingResource::Sampler(sampler_linear),
                    },
                    wgpu::BindGroupEntry {
                        binding: 4,
                        resource: wgpu::BindingResource::Sampler(sampler_nearest),
                    },
                    wgpu::BindGroupEntry {
                        binding: 5,
                        resource: wgpu::BindingResource::TextureView(aux_view),
                    },
                ],
            })
        };
        (
            make("bg_scene_a", rt_gi_a_view, frosted_view),
            make("bg_scene_b", rt_gi_b_view, frosted_view),
            make("bg_water_a", rt_gi_a_view, world_snap_view),
            make("bg_water_b", rt_gi_b_view, world_snap_view),
        )
    }

    #[allow(clippy::too_many_arguments)]
    pub(super) fn build_pipelines(
        device: &wgpu::Device,
        wgsl_src: &str,
        tex_bgl: &wgpu::BindGroupLayout,
        scene_bgl: &wgpu::BindGroupLayout,
        rt_gi_bgl: &wgpu::BindGroupLayout,
        post_bgl: &wgpu::BindGroupLayout,
        world_post_bgl: &wgpu::BindGroupLayout,
        comp_bgl: &wgpu::BindGroupLayout,
        part_cs_bgl: &wgpu::BindGroupLayout,
        part_draw_bgl: &wgpu::BindGroupLayout,
        mesh3d_bgl: &wgpu::BindGroupLayout,
        swap_format: wgpu::TextureFormat,
    ) -> Pipelines {
        let shader = device.create_shader_module(wgpu::ShaderModuleDescriptor {
            label: Some("astonia_shaders"),
            source: wgpu::ShaderSource::Wgsl(wgsl_src.into()),
        });

        let hdr_format = wgpu::TextureFormat::Rgba16Float;

        let cs_layout = device.create_pipeline_layout(&wgpu::PipelineLayoutDescriptor {
            label: Some("part_cs_layout"),
            bind_group_layouts: &[Some(part_cs_bgl)],
            immediate_size: 0,
        });
        let cs_particles = device.create_compute_pipeline(&wgpu::ComputePipelineDescriptor {
            label: Some("cs_particles"),
            layout: Some(&cs_layout),
            module: &shader,
            entry_point: Some("cs_particles"),
            compilation_options: Default::default(),
            cache: None,
        });

        let part_draw_layout = device.create_pipeline_layout(&wgpu::PipelineLayoutDescriptor {
            label: Some("part_draw_layout"),
            bind_group_layouts: &[Some(part_draw_bgl)],
            immediate_size: 0,
        });
        let gpu_particles = device.create_render_pipeline(&wgpu::RenderPipelineDescriptor {
            label: Some("gpu_particles_draw"),
            layout: Some(&part_draw_layout),
            vertex: wgpu::VertexState {
                module: &shader,
                entry_point: Some("vs_gpu_particle"),
                buffers: &[],
                compilation_options: Default::default(),
            },
            fragment: Some(wgpu::FragmentState {
                module: &shader,
                entry_point: Some("fs_gpu_particle"),
                targets: &[Some(wgpu::ColorTargetState {
                    format: hdr_format,
                    blend: Some(wgpu::BlendState {
                        color: wgpu::BlendComponent {
                            src_factor: wgpu::BlendFactor::SrcAlpha,
                            dst_factor: wgpu::BlendFactor::One,
                            operation: wgpu::BlendOperation::Add,
                        },
                        alpha: wgpu::BlendComponent::OVER,
                    }),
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
            multiview_mask: None,
            cache: None,
        });

        let quad_layout = device.create_pipeline_layout(&wgpu::PipelineLayoutDescriptor {
            label: Some("quad_layout"),
            bind_group_layouts: &[Some(tex_bgl), Some(scene_bgl)],
            immediate_size: 0,
        });

        let make_quad_pipe =
            |label: &str, frag: &str, blend: Option<wgpu::BlendState>, with_depth: bool| {
                let depth_stencil = if with_depth {
                    Some(wgpu::DepthStencilState {
                        format: wgpu::TextureFormat::Depth32Float,
                        depth_write_enabled: Some(false),
                        depth_compare: Some(wgpu::CompareFunction::Always),
                        stencil: wgpu::StencilState::default(),
                        bias: wgpu::DepthBiasState::default(),
                    })
                } else {
                    None
                };
                device.create_render_pipeline(&wgpu::RenderPipelineDescriptor {
                    label: Some(label),
                    layout: Some(&quad_layout),
                    vertex: wgpu::VertexState {
                        module: &shader,
                        entry_point: Some("vs_quad"),
                        buffers: &[Some(QuadVertex::layout())],
                        compilation_options: Default::default(),
                    },
                    fragment: Some(wgpu::FragmentState {
                        module: &shader,
                        entry_point: Some(frag),
                        targets: &[Some(wgpu::ColorTargetState {
                            format: hdr_format,
                            blend,
                            write_mask: wgpu::ColorWrites::ALL,
                        })],
                        compilation_options: Default::default(),
                    }),
                    primitive: wgpu::PrimitiveState {
                        topology: wgpu::PrimitiveTopology::TriangleList,
                        ..Default::default()
                    },
                    depth_stencil,
                    multisample: wgpu::MultisampleState::default(),
                    multiview_mask: None,
                    cache: None,
                })
            };

        let additive_blend = Some(wgpu::BlendState {
            color: wgpu::BlendComponent {
                src_factor: wgpu::BlendFactor::SrcAlpha,
                dst_factor: wgpu::BlendFactor::One,
                operation: wgpu::BlendOperation::Add,
            },
            alpha: wgpu::BlendComponent::OVER,
        });
        let alpha =
            make_quad_pipe("quad_alpha", "fs_quad", Some(wgpu::BlendState::ALPHA_BLENDING), false);
        let opaque = make_quad_pipe("quad_opaque", "fs_quad", None, false);
        let additive = make_quad_pipe("quad_additive", "fs_quad", additive_blend, false);
        let world_alpha = make_quad_pipe(
            "world_quad_alpha",
            "fs_quad",
            Some(wgpu::BlendState::ALPHA_BLENDING),
            true,
        );
        let world_opaque = make_quad_pipe("world_quad_opaque", "fs_quad", None, true);
        let world_additive = make_quad_pipe("world_quad_additive", "fs_quad", additive_blend, true);

        let mesh3d_layout = device.create_pipeline_layout(&wgpu::PipelineLayoutDescriptor {
            label: Some("mesh3d_layout"),
            bind_group_layouts: &[Some(tex_bgl), Some(scene_bgl), Some(mesh3d_bgl)],
            immediate_size: 0,
        });
        let mesh3d = device.create_render_pipeline(&wgpu::RenderPipelineDescriptor {
            label: Some("mesh3d_skinned_pbr"),
            layout: Some(&mesh3d_layout),
            vertex: wgpu::VertexState {
                module: &shader,
                entry_point: Some("vs_mesh3d"),
                buffers: &[Some(crate::model3d::Mesh3DVertex::layout())],
                compilation_options: Default::default(),
            },
            fragment: Some(wgpu::FragmentState {
                module: &shader,
                entry_point: Some("fs_mesh3d"),
                targets: &[Some(wgpu::ColorTargetState {
                    format: hdr_format,
                    blend: Some(wgpu::BlendState::ALPHA_BLENDING),
                    write_mask: wgpu::ColorWrites::ALL,
                })],
                compilation_options: Default::default(),
            }),
            primitive: wgpu::PrimitiveState {
                topology: wgpu::PrimitiveTopology::TriangleList,
                cull_mode: None,
                ..Default::default()
            },
            depth_stencil: Some(wgpu::DepthStencilState {
                format: wgpu::TextureFormat::Depth32Float,
                depth_write_enabled: Some(true),
                depth_compare: Some(wgpu::CompareFunction::LessEqual),
                stencil: wgpu::StencilState::default(),
                bias: wgpu::DepthBiasState::default(),
            }),
            multisample: wgpu::MultisampleState::default(),
            multiview_mask: None,
            cache: None,
        });
        let water_reflect = make_quad_pipe(
            "water_reflect",
            "fs_water_reflect",
            Some(wgpu::BlendState::ALPHA_BLENDING),
            false,
        );

        let post_layout = device.create_pipeline_layout(&wgpu::PipelineLayoutDescriptor {
            label: Some("post_layout"),
            bind_group_layouts: &[Some(post_bgl)],
            immediate_size: 0,
        });

        let make_fs_pipe = |label: &str,
                            layout: &wgpu::PipelineLayout,
                            entry: &str,
                            fmt: wgpu::TextureFormat,
                            blend: Option<wgpu::BlendState>| {
            device.create_render_pipeline(&wgpu::RenderPipelineDescriptor {
                label: Some(label),
                layout: Some(layout),
                vertex: wgpu::VertexState {
                    module: &shader,
                    entry_point: Some("vs_fullscreen"),
                    buffers: &[],
                    compilation_options: Default::default(),
                },
                fragment: Some(wgpu::FragmentState {
                    module: &shader,
                    entry_point: Some(entry),
                    targets: &[Some(wgpu::ColorTargetState {
                        format: fmt,
                        blend,
                        write_mask: wgpu::ColorWrites::ALL,
                    })],
                    compilation_options: Default::default(),
                }),
                primitive: wgpu::PrimitiveState::default(),
                depth_stencil: None,
                multisample: wgpu::MultisampleState::default(),
                multiview_mask: None,
                cache: None,
            })
        };

        let rt_gi_layout = device.create_pipeline_layout(&wgpu::PipelineLayoutDescriptor {
            label: Some("rt_gi_layout"),
            bind_group_layouts: &[Some(rt_gi_bgl)],
            immediate_size: 0,
        });
        let rt_gi = make_fs_pipe("rt_gi_pass", &rt_gi_layout, "fs_rt_gi", hdr_format, None);

        let fog_layout = device.create_pipeline_layout(&wgpu::PipelineLayoutDescriptor {
            label: Some("fog_layout"),
            bind_group_layouts: &[Some(scene_bgl)],
            immediate_size: 0,
        });
        let volumetric_fog = make_fs_pipe(
            "volumetric_fog",
            &fog_layout,
            "fs_volumetric_fog",
            hdr_format,
            Some(wgpu::BlendState::PREMULTIPLIED_ALPHA_BLENDING),
        );

        let world_post_layout = device.create_pipeline_layout(&wgpu::PipelineLayoutDescriptor {
            label: Some("world_post_layout"),
            bind_group_layouts: &[Some(world_post_bgl)],
            immediate_size: 0,
        });
        let world_post =
            make_fs_pipe("world_post", &world_post_layout, "fs_world_post", hdr_format, None);

        let bloom_extract =
            make_fs_pipe("bloom_extract", &post_layout, "fs_bloom_extract", hdr_format, None);
        let kawase_down =
            make_fs_pipe("kawase_down", &post_layout, "fs_kawase_down", hdr_format, None);
        let kawase_up = make_fs_pipe(
            "kawase_up",
            &post_layout,
            "fs_kawase_up",
            hdr_format,
            Some(wgpu::BlendState {
                color: wgpu::BlendComponent {
                    src_factor: wgpu::BlendFactor::One,
                    dst_factor: wgpu::BlendFactor::One,
                    operation: wgpu::BlendOperation::Add,
                },
                alpha: wgpu::BlendComponent::REPLACE,
            }),
        );

        let comp_layout = device.create_pipeline_layout(&wgpu::PipelineLayoutDescriptor {
            label: Some("comp_layout"),
            bind_group_layouts: &[Some(comp_bgl)],
            immediate_size: 0,
        });
        let composite = make_fs_pipe("composite", &comp_layout, "fs_composite", swap_format, None);

        Pipelines {
            cs_particles,
            gpu_particles,
            rt_gi,
            alpha,
            opaque,
            additive,
            world_alpha,
            world_opaque,
            world_additive,
            mesh3d,
            water_reflect,
            volumetric_fog,
            world_post,
            bloom_extract,
            kawase_down,
            kawase_up,
            composite,
        }
    }

    /// Hot-reload shaders.wgsl, HD character sheets, and 3D GLB models from disk at runtime (Ctrl+R)!
    pub fn reload_shaders(&mut self) -> bool {
        self.char_sheets.reset();
        self.char_sheet_tex.clear();
        self.models3d_scanned = false;
        self.model3d_paths.clear();
        self.models3d.clear();
        self.item_models3d.clear();
        self.gpu_models3d.clear();
        self.model3d_loader.reset();
        self.entity_anim.clear();
        self.entity_hit_flash.clear();
        let candidates = [
            "../../astonia_client/src/shaders.wgsl",
            "astonia_client/src/shaders.wgsl",
            "shaders.wgsl",
        ];
        let mut src_opt = None;
        for path in candidates {
            if Path::new(path).exists()
                && let Ok(s) = std::fs::read_to_string(path)
            {
                src_opt = Some((path, s));
                break;
            }
        }
        let Some((path, src)) = src_opt else {
            self.spawn_popup("shaders.wgsl not found", 255, 120, 90, self.log_w / 2, 118);
            return false;
        };

        let error_scope = self.device.push_error_scope(wgpu::ErrorFilter::Validation);
        let new_pipes = Self::build_pipelines(
            &self.device,
            &src,
            &self.tex_bgl,
            &self.scene_bgl,
            &self.rt_gi_bgl,
            &self.post_bgl,
            &self.world_post_bgl,
            &self.comp_bgl,
            &self.part_cs_bgl,
            &self.part_draw_bgl,
            &self.mesh3d_bgl,
            self.config.format,
        );
        let err = pollster::block_on(error_scope.pop());
        if let Some(e) = err {
            eprintln!("WGSL hot-reload error in {path}: {e}");
            self.spawn_popup(
                "WGSL Syntax Error (see console)",
                255,
                90,
                90,
                self.log_w / 2 - 80,
                120,
            );
            false
        } else {
            self.pipes = new_pipes;
            println!("NOTE: Hot-reloaded WGSL shaders from {path}");
            self.spawn_popup("WGSL Shaders Reloaded!", 120, 255, 160, self.log_w / 2, 118);
            true
        }
    }

    pub(crate) fn apply_hdr_swapchain(&mut self) {
        let target_fmt = if self.tuning.hdr_output {
            self.hdr_format_opt.unwrap_or(self.sdr_format)
        } else {
            self.sdr_format
        };
        if self.config.format == target_fmt {
            return;
        }
        self.config.format = target_fmt;
        self.surface.configure(&self.device, &self.config);
        self.pipes = Self::build_pipelines(
            &self.device,
            include_str!("../shaders.wgsl"),
            &self.tex_bgl,
            &self.scene_bgl,
            &self.rt_gi_bgl,
            &self.post_bgl,
            &self.world_post_bgl,
            &self.comp_bgl,
            &self.part_cs_bgl,
            &self.part_draw_bgl,
            &self.mesh3d_bgl,
            self.config.format,
        );
    }

    #[allow(clippy::too_many_arguments)]
    pub(super) fn create_offscreen_targets(
        device: &wgpu::Device,
        post_bgl: &wgpu::BindGroupLayout,
        world_post_bgl: &wgpu::BindGroupLayout,
        comp_bgl: &wgpu::BindGroupLayout,
        sampler_linear: &wgpu::Sampler,
        sampler_nearest: &wgpu::Sampler,
        rt_grid_view: &wgpu::TextureView,
        rt_gi_a_view: &wgpu::TextureView,
        rt_gi_b_view: &wgpu::TextureView,
        width: u32,
        height: u32,
    ) -> OffscreenTargets {
        let w = width.max(1);
        let h = height.max(1);
        let mip_sizes = [
            ((w / 2).max(1), (h / 2).max(1)),
            ((w / 4).max(1), (h / 4).max(1)),
            ((w / 8).max(1), (h / 8).max(1)),
            ((w / 16).max(1), (h / 16).max(1)),
        ];
        let frost_w = mip_sizes[1].0;
        let frost_h = mip_sizes[1].1;

        let make_hdr = |label: &str, tw: u32, th: u32, extra_usage: wgpu::TextureUsages| {
            let tex = device.create_texture(&wgpu::TextureDescriptor {
                label: Some(label),
                size: wgpu::Extent3d { width: tw, height: th, depth_or_array_layers: 1 },
                mip_level_count: 1,
                sample_count: 1,
                dimension: wgpu::TextureDimension::D2,
                format: wgpu::TextureFormat::Rgba16Float,
                usage: wgpu::TextureUsages::RENDER_ATTACHMENT
                    | wgpu::TextureUsages::TEXTURE_BINDING
                    | extra_usage,
                view_formats: &[],
                texture_binding_view_dimension: None,
            });
            let view = tex.create_view(&wgpu::TextureViewDescriptor::default());
            (tex, view)
        };

        let (hdr_tex, hdr_view) = make_hdr("hdr_scene", w, h, wgpu::TextureUsages::COPY_SRC);
        let hdr_depth_tex = device.create_texture(&wgpu::TextureDescriptor {
            label: Some("hdr_depth"),
            size: wgpu::Extent3d { width: w.max(1), height: h.max(1), depth_or_array_layers: 1 },
            mip_level_count: 1,
            sample_count: 1,
            dimension: wgpu::TextureDimension::D2,
            format: wgpu::TextureFormat::Depth32Float,
            usage: wgpu::TextureUsages::RENDER_ATTACHMENT,
            view_formats: &[],
            texture_binding_view_dimension: None,
        });
        let hdr_depth_view = hdr_depth_tex.create_view(&wgpu::TextureViewDescriptor::default());
        let (world_snap_tex, world_snap_view) =
            make_hdr("world_snap", w, h, wgpu::TextureUsages::COPY_DST);

        let (bm0, bv0) =
            make_hdr("bloom_m0", mip_sizes[0].0, mip_sizes[0].1, wgpu::TextureUsages::empty());
        let (bm1, bv1) =
            make_hdr("bloom_m1", mip_sizes[1].0, mip_sizes[1].1, wgpu::TextureUsages::empty());
        let (bm2, bv2) =
            make_hdr("bloom_m2", mip_sizes[2].0, mip_sizes[2].1, wgpu::TextureUsages::empty());
        let (bm3, bv3) =
            make_hdr("bloom_m3", mip_sizes[3].0, mip_sizes[3].1, wgpu::TextureUsages::empty());
        let (frosted_tex, frosted_view) =
            make_hdr("frosted_ui", frost_w, frost_h, wgpu::TextureUsages::empty());

        let make_ubuf = |label: &str, size: usize| {
            device.create_buffer(&wgpu::BufferDescriptor {
                label: Some(label),
                size: size as u64,
                usage: wgpu::BufferUsages::UNIFORM | wgpu::BufferUsages::COPY_DST,
                mapped_at_creation: false,
            })
        };

        let ps = std::mem::size_of::<PostParams>();
        let u_extract = make_ubuf("u_extract", ps);
        let u_down = [make_ubuf("u_down0", ps), make_ubuf("u_down1", ps), make_ubuf("u_down2", ps)];
        let u_up = [make_ubuf("u_up0", ps), make_ubuf("u_up1", ps), make_ubuf("u_up2", ps)];
        let u_frost = make_ubuf("u_frost", ps);
        let u_world_post = make_ubuf("u_world_post", std::mem::size_of::<WorldPostParams>());
        let u_composite = make_ubuf("u_composite", ps);

        let make_post_bg = |label: &str, view: &wgpu::TextureView, ubuf: &wgpu::Buffer| {
            device.create_bind_group(&wgpu::BindGroupDescriptor {
                label: Some(label),
                layout: post_bgl,
                entries: &[
                    wgpu::BindGroupEntry {
                        binding: 0,
                        resource: wgpu::BindingResource::TextureView(view),
                    },
                    wgpu::BindGroupEntry {
                        binding: 1,
                        resource: wgpu::BindingResource::Sampler(sampler_linear),
                    },
                    wgpu::BindGroupEntry { binding: 2, resource: ubuf.as_entire_binding() },
                ],
            })
        };

        let bg_extract = make_post_bg("bg_extract", &hdr_view, &u_extract);
        let bg_down = [
            make_post_bg("bg_down0", &bv0, &u_down[0]),
            make_post_bg("bg_down1", &bv1, &u_down[1]),
            make_post_bg("bg_down2", &bv2, &u_down[2]),
        ];
        let bg_up = [
            make_post_bg("bg_up0", &bv3, &u_up[0]),
            make_post_bg("bg_up1", &bv2, &u_up[1]),
            make_post_bg("bg_up2", &bv1, &u_up[2]),
        ];
        let bg_frost = make_post_bg("bg_frost", &world_snap_view, &u_frost);

        let make_wp_bg = |label: &str, gi_view: &wgpu::TextureView| {
            device.create_bind_group(&wgpu::BindGroupDescriptor {
                label: Some(label),
                layout: world_post_bgl,
                entries: &[
                    wgpu::BindGroupEntry {
                        binding: 0,
                        resource: wgpu::BindingResource::TextureView(&world_snap_view),
                    },
                    wgpu::BindGroupEntry {
                        binding: 1,
                        resource: wgpu::BindingResource::Sampler(sampler_linear),
                    },
                    wgpu::BindGroupEntry { binding: 2, resource: u_world_post.as_entire_binding() },
                    wgpu::BindGroupEntry {
                        binding: 3,
                        resource: wgpu::BindingResource::TextureView(rt_grid_view),
                    },
                    wgpu::BindGroupEntry {
                        binding: 4,
                        resource: wgpu::BindingResource::TextureView(gi_view),
                    },
                    wgpu::BindGroupEntry {
                        binding: 5,
                        resource: wgpu::BindingResource::Sampler(sampler_nearest),
                    },
                ],
            })
        };
        let bg_world_post_a = make_wp_bg("bg_wp_a", rt_gi_a_view);
        let bg_world_post_b = make_wp_bg("bg_wp_b", rt_gi_b_view);

        let bg_composite = device.create_bind_group(&wgpu::BindGroupDescriptor {
            label: Some("bg_composite"),
            layout: comp_bgl,
            entries: &[
                wgpu::BindGroupEntry {
                    binding: 0,
                    resource: wgpu::BindingResource::TextureView(&hdr_view),
                },
                wgpu::BindGroupEntry {
                    binding: 1,
                    resource: wgpu::BindingResource::Sampler(sampler_linear),
                },
                wgpu::BindGroupEntry { binding: 2, resource: u_composite.as_entire_binding() },
                wgpu::BindGroupEntry {
                    binding: 3,
                    resource: wgpu::BindingResource::TextureView(&bv0),
                },
            ],
        });

        OffscreenTargets {
            width: w,
            height: h,
            mip_sizes,
            hdr_tex,
            hdr_view,
            _hdr_depth_tex: hdr_depth_tex,
            hdr_depth_view,
            world_snap_tex,
            world_snap_view,
            _bloom_tex: [bm0, bm1, bm2, bm3],
            bloom_view: [bv0, bv1, bv2, bv3],
            _frosted_tex: frosted_tex,
            frosted_view,
            bg_extract,
            bg_down,
            bg_up,
            bg_frost,
            bg_world_post_a,
            bg_world_post_b,
            bg_composite,
            u_extract,
            u_down,
            u_up,
            u_frost,
            u_world_post,
            u_composite,
        }
    }

    #[allow(clippy::too_many_arguments)]
    pub(super) fn upload_rgba_tex(
        device: &wgpu::Device,
        queue: &wgpu::Queue,
        tex_bgl: &wgpu::BindGroupLayout,
        sampler_linear: &wgpu::Sampler,
        sampler_nearest: &wgpu::Sampler,
        w: u32,
        h: u32,
        rgba: &[u8],
    ) -> GpuTex {
        let tex = device.create_texture(&wgpu::TextureDescriptor {
            label: Some("sprite_tex"),
            size: wgpu::Extent3d { width: w.max(1), height: h.max(1), depth_or_array_layers: 1 },
            mip_level_count: 1,
            sample_count: 1,
            dimension: wgpu::TextureDimension::D2,
            format: wgpu::TextureFormat::Rgba8Unorm,
            usage: wgpu::TextureUsages::TEXTURE_BINDING | wgpu::TextureUsages::COPY_DST,
            view_formats: &[],
            texture_binding_view_dimension: None,
        });

        queue.write_texture(
            wgpu::TexelCopyTextureInfo {
                texture: &tex,
                mip_level: 0,
                origin: wgpu::Origin3d::ZERO,
                aspect: wgpu::TextureAspect::All,
            },
            rgba,
            wgpu::TexelCopyBufferLayout {
                offset: 0,
                bytes_per_row: Some(w * 4),
                rows_per_image: Some(h),
            },
            wgpu::Extent3d { width: w, height: h, depth_or_array_layers: 1 },
        );

        let view = tex.create_view(&wgpu::TextureViewDescriptor::default());

        let bg_linear = device.create_bind_group(&wgpu::BindGroupDescriptor {
            label: Some("bg_lin"),
            layout: tex_bgl,
            entries: &[
                wgpu::BindGroupEntry {
                    binding: 0,
                    resource: wgpu::BindingResource::TextureView(&view),
                },
                wgpu::BindGroupEntry {
                    binding: 1,
                    resource: wgpu::BindingResource::Sampler(sampler_linear),
                },
            ],
        });

        let bg_nearest = device.create_bind_group(&wgpu::BindGroupDescriptor {
            label: Some("bg_near"),
            layout: tex_bgl,
            entries: &[
                wgpu::BindGroupEntry {
                    binding: 0,
                    resource: wgpu::BindingResource::TextureView(&view),
                },
                wgpu::BindGroupEntry {
                    binding: 1,
                    resource: wgpu::BindingResource::Sampler(sampler_nearest),
                },
            ],
        });

        GpuTex { tex, _view: view, bg_linear, bg_nearest }
    }

    pub fn resize(&mut self, width: u32, height: u32) {
        if width == 0 || height == 0 {
            return;
        }
        if self.config.width == width && self.config.height == height {
            return;
        }
        self.config.width = width;
        self.config.height = height;
        self.surface.configure(&self.device, &self.config);
        self.targets = Self::create_offscreen_targets(
            &self.device,
            &self.post_bgl,
            &self.world_post_bgl,
            &self.comp_bgl,
            &self.sampler_linear,
            &self.sampler_nearest,
            &self.rt_grid_view,
            &self.rt_gi_a_view,
            &self.rt_gi_b_view,
            width,
            height,
        );
        let (sa, sb, wa, wb) = Self::build_scene_bgs(
            &self.device,
            &self.scene_bgl,
            &self.u_scene,
            &self.rt_grid_view,
            &self.rt_gi_a_view,
            &self.rt_gi_b_view,
            &self.sampler_linear,
            &self.sampler_nearest,
            &self.targets.frosted_view,
            &self.targets.world_snap_view,
        );
        self.bg_scene_a = sa;
        self.bg_scene_b = sb;
        self.bg_water_a = wa;
        self.bg_water_b = wb;
    }
}
