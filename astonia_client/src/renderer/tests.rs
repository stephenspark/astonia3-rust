//! WGSL shader pipeline and uniform layout validation tests.
//! Extracted from `renderer.rs`.

use super::*;

#[test]
fn validate_all_wgsl_pipelines_and_uniform_layouts() {
    // Mesa llvmpipe JIT compiles shaders on the calling thread in CI, which can
    // exceed Rust's default 2 MB test-thread stack on Linux.
    std::thread::Builder::new()
        .name("wgsl-validate".into())
        .stack_size(16 * 1024 * 1024)
        .spawn(validate_all_wgsl_pipelines_and_uniform_layouts_inner)
        .expect("spawn wgsl validation thread")
        .join()
        .expect("wgsl validation panicked");
}

fn validate_all_wgsl_pipelines_and_uniform_layouts_inner() {
    assert_eq!(std::mem::size_of::<SceneUniforms>() % 16, 0);
    assert_eq!(std::mem::size_of::<WorldPostParams>() % 16, 0);
    assert_eq!(std::mem::size_of::<PostParams>() % 16, 0);
    assert_eq!(std::mem::size_of::<GpuParticle>() % 16, 0);
    assert_eq!(std::mem::size_of::<ParticleSimUniforms>() % 16, 0);

    let instance = wgpu::Instance::new(&wgpu::InstanceDescriptor {
        backends: wgpu::Backends::PRIMARY,
        ..Default::default()
    });
    let adapter = pollster::block_on(instance.request_adapter(&wgpu::RequestAdapterOptions {
        power_preference: wgpu::PowerPreference::HighPerformance,
        compatible_surface: None,
        force_fallback_adapter: false,
    }))
    .or_else(|| {
        pollster::block_on(instance.request_adapter(&wgpu::RequestAdapterOptions {
            power_preference: wgpu::PowerPreference::LowPower,
            compatible_surface: None,
            force_fallback_adapter: true,
        }))
    })
    .expect("No GPU or fallback adapter available for validation");

    let (device, _queue) = pollster::block_on(adapter.request_device(
        &wgpu::DeviceDescriptor {
            label: Some("test_device"),
            required_features: wgpu::Features::empty(),
            required_limits: wgpu::Limits::default().using_resolution(adapter.limits()),
            memory_hints: wgpu::MemoryHints::Performance,
        },
        None,
    ))
    .expect("request_device failed");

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

    device.push_error_scope(wgpu::ErrorFilter::Validation);
    let pipes = WgpuRenderer::build_pipelines(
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
        wgpu::TextureFormat::Bgra8Unorm,
    );

    let sampler_linear = device.create_sampler(&wgpu::SamplerDescriptor {
        mag_filter: wgpu::FilterMode::Linear,
        min_filter: wgpu::FilterMode::Linear,
        ..Default::default()
    });
    let sampler_nearest = device.create_sampler(&wgpu::SamplerDescriptor {
        mag_filter: wgpu::FilterMode::Nearest,
        min_filter: wgpu::FilterMode::Nearest,
        ..Default::default()
    });
    let u_scene = device.create_buffer(&wgpu::BufferDescriptor {
        label: Some("u_scene"),
        size: std::mem::size_of::<SceneUniforms>() as u64,
        usage: wgpu::BufferUsages::UNIFORM | wgpu::BufferUsages::COPY_DST,
        mapped_at_creation: false,
    });
    let rt_grid_tex = device.create_texture(&wgpu::TextureDescriptor {
        label: Some("rt_grid"),
        size: wgpu::Extent3d { width: RT_GRID_W, height: RT_GRID_H, depth_or_array_layers: 1 },
        mip_level_count: 1,
        sample_count: 1,
        dimension: wgpu::TextureDimension::D2,
        format: wgpu::TextureFormat::Rgba8Unorm,
        usage: wgpu::TextureUsages::TEXTURE_BINDING | wgpu::TextureUsages::COPY_DST,
        view_formats: &[],
    });
    let rt_grid_view = rt_grid_tex.create_view(&wgpu::TextureViewDescriptor::default());
    let make_rt = |lbl: &str| {
        let t = device.create_texture(&wgpu::TextureDescriptor {
            label: Some(lbl),
            size: wgpu::Extent3d { width: RT_GI_W, height: RT_GI_H, depth_or_array_layers: 1 },
            mip_level_count: 1,
            sample_count: 1,
            dimension: wgpu::TextureDimension::D2,
            format: wgpu::TextureFormat::Rgba16Float,
            usage: wgpu::TextureUsages::RENDER_ATTACHMENT | wgpu::TextureUsages::TEXTURE_BINDING,
            view_formats: &[],
        });
        let v = t.create_view(&wgpu::TextureViewDescriptor::default());
        (t, v)
    };
    let (_ra, rva) = make_rt("ra");
    let (_rb, rvb) = make_rt("rb");
    let targets = WgpuRenderer::create_offscreen_targets(
        &device,
        &post_bgl,
        &world_post_bgl,
        &comp_bgl,
        &sampler_linear,
        &sampler_nearest,
        &rt_grid_view,
        &rva,
        &rvb,
        1066,
        600,
    );
    let (bg_scene_a, _bg_scene_b, bg_water_a, _bg_water_b) = WgpuRenderer::build_scene_bgs(
        &device,
        &scene_bgl,
        &u_scene,
        &rt_grid_view,
        &rva,
        &rvb,
        &sampler_linear,
        &sampler_nearest,
        &targets.frosted_view,
        &targets.world_snap_view,
    );
    let bg_rt_gi = device.create_bind_group(&wgpu::BindGroupDescriptor {
        label: Some("bg_rt_gi"),
        layout: &rt_gi_bgl,
        entries: &[
            wgpu::BindGroupEntry {
                binding: 0,
                resource: wgpu::BindingResource::TextureView(&rt_grid_view),
            },
            wgpu::BindGroupEntry { binding: 1, resource: wgpu::BindingResource::TextureView(&rvb) },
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
    });
    let part_buf = device.create_buffer(&wgpu::BufferDescriptor {
        label: Some("part_buf"),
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
    let white = WgpuRenderer::upload_rgba_tex(
        &device,
        &_queue,
        &tex_bgl,
        &sampler_linear,
        &sampler_nearest,
        1,
        1,
        &[255, 255, 255, 255],
    );
    let vbuf = device.create_buffer(&wgpu::BufferDescriptor {
        label: Some("vbuf"),
        size: (6 * std::mem::size_of::<QuadVertex>()) as u64,
        usage: wgpu::BufferUsages::VERTEX | wgpu::BufferUsages::COPY_DST,
        mapped_at_creation: false,
    });
    let swap_tex = device.create_texture(&wgpu::TextureDescriptor {
        label: Some("swap"),
        size: wgpu::Extent3d { width: 1066, height: 600, depth_or_array_layers: 1 },
        mip_level_count: 1,
        sample_count: 1,
        dimension: wgpu::TextureDimension::D2,
        format: wgpu::TextureFormat::Bgra8Unorm,
        usage: wgpu::TextureUsages::RENDER_ATTACHMENT,
        view_formats: &[],
    });
    let swap_view = swap_tex.create_view(&wgpu::TextureViewDescriptor::default());

    // Execute EVERY SINGLE PASS of a full world frame!
    let mut encoder = device
        .create_command_encoder(&wgpu::CommandEncoderDescriptor { label: Some("test_frame") });
    {
        let mut cp = encoder.begin_compute_pass(&wgpu::ComputePassDescriptor::default());
        cp.set_pipeline(&pipes.cs_particles);
        cp.set_bind_group(0, &bg_part_cs, &[]);
        cp.dispatch_workgroups((MAX_GPU_PARTICLES as u32) / 64, 1, 1);
    }
    {
        let mut rp = encoder.begin_render_pass(&wgpu::RenderPassDescriptor {
            label: Some("rt_gi"),
            color_attachments: &[Some(wgpu::RenderPassColorAttachment {
                view: &rva,
                resolve_target: None,
                ops: wgpu::Operations {
                    load: wgpu::LoadOp::Clear(wgpu::Color::BLACK),
                    store: wgpu::StoreOp::Store,
                },
            })],
            depth_stencil_attachment: None,
            timestamp_writes: None,
            occlusion_query_set: None,
        });
        rp.set_pipeline(&pipes.rt_gi);
        rp.set_bind_group(0, &bg_rt_gi, &[]);
        rp.draw(0..3, 0..1);
    }
    {
        let mut rp = encoder.begin_render_pass(&wgpu::RenderPassDescriptor {
            label: Some("world"),
            color_attachments: &[Some(wgpu::RenderPassColorAttachment {
                view: &targets.hdr_view,
                resolve_target: None,
                ops: wgpu::Operations {
                    load: wgpu::LoadOp::Clear(wgpu::Color::BLACK),
                    store: wgpu::StoreOp::Store,
                },
            })],
            depth_stencil_attachment: None,
            timestamp_writes: None,
            occlusion_query_set: None,
        });
        rp.set_pipeline(&pipes.alpha);
        rp.set_vertex_buffer(0, vbuf.slice(..));
        rp.set_bind_group(0, &white.bg_linear, &[]);
        rp.set_bind_group(1, &bg_scene_a, &[]);
        rp.draw(0..6, 0..1);
    }
    let copy_sz = wgpu::Extent3d { width: 1066, height: 600, depth_or_array_layers: 1 };
    encoder.copy_texture_to_texture(
        wgpu::TexelCopyTextureInfo {
            texture: &targets.hdr_tex,
            mip_level: 0,
            origin: wgpu::Origin3d::ZERO,
            aspect: wgpu::TextureAspect::All,
        },
        wgpu::TexelCopyTextureInfo {
            texture: &targets.world_snap_tex,
            mip_level: 0,
            origin: wgpu::Origin3d::ZERO,
            aspect: wgpu::TextureAspect::All,
        },
        copy_sz,
    );
    {
        let mut rp = encoder.begin_render_pass(&wgpu::RenderPassDescriptor {
            label: Some("world_fx"),
            color_attachments: &[Some(wgpu::RenderPassColorAttachment {
                view: &targets.hdr_view,
                resolve_target: None,
                ops: wgpu::Operations { load: wgpu::LoadOp::Load, store: wgpu::StoreOp::Store },
            })],
            depth_stencil_attachment: None,
            timestamp_writes: None,
            occlusion_query_set: None,
        });
        rp.set_pipeline(&pipes.water_reflect);
        rp.set_vertex_buffer(0, vbuf.slice(..));
        rp.set_bind_group(0, &white.bg_linear, &[]);
        rp.set_bind_group(1, &bg_water_a, &[]);
        rp.draw(0..6, 0..1);

        rp.set_pipeline(&pipes.volumetric_fog);
        rp.set_bind_group(0, &bg_scene_a, &[]);
        rp.draw(0..3, 0..1);

        rp.set_pipeline(&pipes.gpu_particles);
        rp.set_bind_group(0, &bg_part_draw, &[]);
        rp.draw(0..6, 0..MAX_GPU_PARTICLES as u32);
    }
    encoder.copy_texture_to_texture(
        wgpu::TexelCopyTextureInfo {
            texture: &targets.hdr_tex,
            mip_level: 0,
            origin: wgpu::Origin3d::ZERO,
            aspect: wgpu::TextureAspect::All,
        },
        wgpu::TexelCopyTextureInfo {
            texture: &targets.world_snap_tex,
            mip_level: 0,
            origin: wgpu::Origin3d::ZERO,
            aspect: wgpu::TextureAspect::All,
        },
        copy_sz,
    );
    {
        let mut rp = encoder.begin_render_pass(&wgpu::RenderPassDescriptor {
            label: Some("world_post"),
            color_attachments: &[Some(wgpu::RenderPassColorAttachment {
                view: &targets.hdr_view,
                resolve_target: None,
                ops: wgpu::Operations {
                    load: wgpu::LoadOp::Clear(wgpu::Color::BLACK),
                    store: wgpu::StoreOp::Store,
                },
            })],
            depth_stencil_attachment: None,
            timestamp_writes: None,
            occlusion_query_set: None,
        });
        rp.set_pipeline(&pipes.world_post);
        rp.set_bind_group(0, &targets.bg_world_post_a, &[]);
        rp.draw(0..3, 0..1);
    }
    {
        let mut rp = encoder.begin_render_pass(&wgpu::RenderPassDescriptor {
            label: Some("frosted"),
            color_attachments: &[Some(wgpu::RenderPassColorAttachment {
                view: &targets.frosted_view,
                resolve_target: None,
                ops: wgpu::Operations {
                    load: wgpu::LoadOp::Clear(wgpu::Color::BLACK),
                    store: wgpu::StoreOp::Store,
                },
            })],
            depth_stencil_attachment: None,
            timestamp_writes: None,
            occlusion_query_set: None,
        });
        rp.set_pipeline(&pipes.kawase_down);
        rp.set_bind_group(0, &targets.bg_frost, &[]);
        rp.draw(0..3, 0..1);
    }
    {
        let mut rp = encoder.begin_render_pass(&wgpu::RenderPassDescriptor {
            label: Some("bloom_extract"),
            color_attachments: &[Some(wgpu::RenderPassColorAttachment {
                view: &targets.bloom_view[0],
                resolve_target: None,
                ops: wgpu::Operations {
                    load: wgpu::LoadOp::Clear(wgpu::Color::BLACK),
                    store: wgpu::StoreOp::Store,
                },
            })],
            depth_stencil_attachment: None,
            timestamp_writes: None,
            occlusion_query_set: None,
        });
        rp.set_pipeline(&pipes.bloom_extract);
        rp.set_bind_group(0, &targets.bg_extract, &[]);
        rp.draw(0..3, 0..1);
    }
    for lvl in 0..3 {
        let mut rp = encoder.begin_render_pass(&wgpu::RenderPassDescriptor {
            label: Some("down"),
            color_attachments: &[Some(wgpu::RenderPassColorAttachment {
                view: &targets.bloom_view[lvl + 1],
                resolve_target: None,
                ops: wgpu::Operations {
                    load: wgpu::LoadOp::Clear(wgpu::Color::BLACK),
                    store: wgpu::StoreOp::Store,
                },
            })],
            depth_stencil_attachment: None,
            timestamp_writes: None,
            occlusion_query_set: None,
        });
        rp.set_pipeline(&pipes.kawase_down);
        rp.set_bind_group(0, &targets.bg_down[lvl], &[]);
        rp.draw(0..3, 0..1);
    }
    for step in 0..3 {
        let mut rp = encoder.begin_render_pass(&wgpu::RenderPassDescriptor {
            label: Some("up"),
            color_attachments: &[Some(wgpu::RenderPassColorAttachment {
                view: &targets.bloom_view[2 - step],
                resolve_target: None,
                ops: wgpu::Operations { load: wgpu::LoadOp::Load, store: wgpu::StoreOp::Store },
            })],
            depth_stencil_attachment: None,
            timestamp_writes: None,
            occlusion_query_set: None,
        });
        rp.set_pipeline(&pipes.kawase_up);
        rp.set_bind_group(0, &targets.bg_up[step], &[]);
        rp.draw(0..3, 0..1);
    }
    {
        let mut rp = encoder.begin_render_pass(&wgpu::RenderPassDescriptor {
            label: Some("hud"),
            color_attachments: &[Some(wgpu::RenderPassColorAttachment {
                view: &targets.hdr_view,
                resolve_target: None,
                ops: wgpu::Operations { load: wgpu::LoadOp::Load, store: wgpu::StoreOp::Store },
            })],
            depth_stencil_attachment: None,
            timestamp_writes: None,
            occlusion_query_set: None,
        });
        rp.set_pipeline(&pipes.alpha);
        rp.set_vertex_buffer(0, vbuf.slice(..));
        rp.set_bind_group(0, &white.bg_nearest, &[]);
        rp.set_bind_group(1, &bg_scene_a, &[]);
        rp.draw(0..6, 0..1);
    }
    {
        let mut rp = encoder.begin_render_pass(&wgpu::RenderPassDescriptor {
            label: Some("comp"),
            color_attachments: &[Some(wgpu::RenderPassColorAttachment {
                view: &swap_view,
                resolve_target: None,
                ops: wgpu::Operations {
                    load: wgpu::LoadOp::Clear(wgpu::Color::BLACK),
                    store: wgpu::StoreOp::Store,
                },
            })],
            depth_stencil_attachment: None,
            timestamp_writes: None,
            occlusion_query_set: None,
        });
        rp.set_pipeline(&pipes.composite);
        rp.set_bind_group(0, &targets.bg_composite, &[]);
        rp.draw(0..3, 0..1);
    }
    _queue.submit(std::iter::once(encoder.finish()));
    device.poll(wgpu::Maintain::Wait);

    if let Some(err) = pollster::block_on(device.pop_error_scope()) {
        panic!("wgpu WGSL/pipeline validation failed: {err}");
    }
}

#[test]
fn render_tuning_world_rates_defaults_include_no_fog_of_war() {
    let t = RenderTuning::default();
    assert_eq!(t.rate_exp, 1);
    assert_eq!(t.rate_gold, 1);
    assert_eq!(t.rate_military, 1);
    assert_eq!(t.rate_speed, 0);
    assert_eq!(t.rate_skill_max, 500);
    assert!(t.rate_auto_vip);
    assert!(t.rate_no_fog_of_war);
}

#[test]
fn walking_unit_plate_cancels_camera_subpixel_wobble() {
    const DIRXADD: [i32; 8] = [1, 0, -1, -2, -1, 0, 1, 2];
    const DIRYADD: [i32; 8] = [1, 2, 1, 0, -1, -2, -1, 0];

    // Verify that adding `cell_subpixel_err(cell)` to a walking player's nameplate position
    // cancels `cam_sub` exactly across every direction, tick step, and subtick fraction.
    crate::with_render_cfg(|c| c.interp_enabled = 1);
    for dir in 1u8..=8 {
        let dir_idx = (dir - 1) as usize;
        for step in 0u8..=8 {
            for frac in [0.0f32, 0.25, 0.5, 0.75] {
                crate::with_render_cfg(|c| c.subtick_alpha = frac);
                let mut cell: crate::net::server_map::CMap = unsafe { std::mem::zeroed() };
                cell.action = 1;
                cell.dir = dir;
                cell.step = step;
                cell.duration = 9;
                let fstep = (step as f32 + frac).min(9.0);
                let fx = 20.0 * fstep * DIRXADD[dir_idx] as f32 / 9.0;
                let fy = 10.0 * fstep * DIRYADD[dir_idx] as f32 / 9.0;
                cell.xadd = (fx + 0.5).floor() as i8;
                cell.yadd = (fy + 0.5).floor() as i8;

                let (sub_x, sub_y) = crate::sprite::cell_subpixel_err(&cell);
                let mapaddx = -(cell.xadd as i32);
                let mapaddy = -(cell.yadd as i32);
                let cam_sub_x = -(fx - cell.xadd as f32);
                let cam_sub_y = -(fy - cell.yadd as f32);

                let anchor_x = (mapaddx + cell.xadd as i32) as f32 + sub_x + cam_sub_x;
                let anchor_y = (mapaddy + cell.yadd as i32) as f32 + sub_y + cam_sub_y;
                assert!(anchor_x.abs() < 1e-4, "dir={dir} step={step} frac={frac} x={anchor_x}");
                assert!(anchor_y.abs() < 1e-4, "dir={dir} step={step} frac={frac} y={anchor_y}");
            }
        }
    }
    crate::with_render_cfg(|c| c.subtick_alpha = 0.0);
}

#[test]
fn embedded_hud_emblems_and_buff_icons_decode_as_128x128_rgba() {
    let assets: &[(&str, &[u8], bool)] = &[
        ("buff_potion", include_bytes!("../../../assets/ui/buff_potion.png"), false),
        ("buff_rage", include_bytes!("../../../assets/ui/buff_rage.png"), false),
        ("buff_burn", include_bytes!("../../../assets/ui/buff_burn.png"), false),
        ("buff_poison", include_bytes!("../../../assets/ui/buff_poison.png"), false),
        ("icon_quest_seal", include_bytes!("../../../assets/ui/icon_quest_seal.png"), true),
        (
            "icon_companion_crest",
            include_bytes!("../../../assets/ui/icon_companion_crest.png"),
            true,
        ),
        ("icon_gold_coin", include_bytes!("../../../assets/ui/icon_gold_coin.png"), true),
        ("icon_compass", include_bytes!("../../../assets/ui/icon_compass.png"), true),
    ];
    for (name, bytes, expect_transparent_bg) in assets {
        let (w, h, rgba) = WgpuRenderer::decode_embedded_png(bytes)
            .unwrap_or_else(|| panic!("failed to decode {name}.png"));
        assert_eq!((w, h), (128, 128), "{name}.png should be 128x128");
        let opaque_px = rgba.as_chunks::<4>().0.iter().filter(|p| p[3] > 200).count();
        assert!(
            opaque_px > 2_000,
            "{name}.png should have visible artwork ({opaque_px} opaque px)"
        );
        if *expect_transparent_bg {
            let corner_alpha = rgba[3];
            assert!(
                corner_alpha < 16,
                "{name}.png emblem should have transparent corners (got alpha={corner_alpha})"
            );
        }
    }
}

#[test]
fn ttf_atlas_measures_cap_height_metrics_for_optical_centering() {
    for &(px, bold, lh) in
        &[(34, false, 11.2f32), (34, true, 10.6), (42, true, 14.0), (28, true, 9.0)]
    {
        let data = crate::font::rasterize_ttf_atlas_face("Palatino", px, bold, lh);
        assert!(
            data.cap_h_logical > lh * 0.40 && data.cap_h_logical < lh * 0.95,
            "cap_h_logical={} out of sane range for logical_h={lh}",
            data.cap_h_logical
        );
        assert!(
            data.cap_top_logical >= 0.0 && data.cap_top_logical < lh * 0.60,
            "cap_top_logical={} out of sane range for logical_h={lh}",
            data.cap_top_logical
        );
    }
}

#[test]
fn embedded_female_class_portraits_decode_as_384x512_rgba() {
    let portraits: &[(&str, &[u8])] = &[
        (
            "ui_class_warrior_female",
            include_bytes!("../../../assets/ui/ui_class_warrior_female.png"),
        ),
        ("ui_class_mage_female", include_bytes!("../../../assets/ui/ui_class_mage_female.png")),
    ];
    for (name, bytes) in portraits {
        let (w, h, rgba) = WgpuRenderer::decode_embedded_png(bytes)
            .unwrap_or_else(|| panic!("failed to decode {name}.png"));
        assert_eq!((w, h), (384, 512), "{name}.png should match 384x512 class card dimensions");
        assert_eq!(rgba.len(), (w * h * 4) as usize);
    }
}

#[test]
fn entity_hit_flash_triggers_on_hp_drop_decays_and_ignores_corpses() {
    let mut map = std::collections::HashMap::new();
    // Initial observation never flashes
    assert_eq!(super::update_entity_hit_flash(&mut map, 42, 100, false, 1.0), 0.0);
    // Steady HP or healing never flashes
    assert_eq!(super::update_entity_hit_flash(&mut map, 42, 100, false, 1.1), 0.0);
    // HP drop triggers full-intensity hit-flash
    let peak = super::update_entity_hit_flash(&mut map, 42, 78, false, 2.0);
    assert!((peak - 1.0).abs() < 1e-4, "expected peak 1.0 flash on HP drop, got {peak}");
    // Mid-window decays quadratically
    let mid = super::update_entity_hit_flash(&mut map, 42, 78, false, 2.08);
    assert!(mid > 0.15 && mid < 0.40, "expected ~0.25 quadratic mid-flash, got {mid}");
    // Past 160ms decays cleanly to 0
    assert_eq!(super::update_entity_hit_flash(&mut map, 42, 78, false, 2.20), 0.0);
    // Healing does not trigger flash
    assert_eq!(super::update_entity_hit_flash(&mut map, 42, 95, false, 2.5), 0.0);
    // Static corpses never flash
    assert_eq!(super::update_entity_hit_flash(&mut map, 42, 0, true, 3.0), 0.0);
}
