//! Texture-backed rendering for dense boards. One texel represents one thread.
use crate::{
    board_cache::{BoardPixels, SIDE},
    play::{Animation, Phase},
};
use thread_core::{Level, State};

const CONTROL_ROW: u32 = SIDE;

pub struct BoardScene<'a> {
    pub level: &'a Level,
    pub state: &'a State,
    pub falls: &'a [f32],
    pub animations: &'a [Option<Animation>],
    pub original: bool,
}

pub struct Board {
    pub pipeline: wgpu::RenderPipeline,
    pub bindings: wgpu::BindGroup,
    texture: wgpu::Texture,
    _linen: wgpu::Texture,
    cache: BoardPixels,
    controls: Option<[u8; (SIDE * 4) as usize]>,
}

impl Board {
    pub fn new(device: &wgpu::Device, queue: &wgpu::Queue, format: wgpu::TextureFormat) -> Self {
        let texture = device.create_texture(&wgpu::TextureDescriptor {
            label: Some("Dense embroidery"),
            size: wgpu::Extent3d {
                width: SIDE,
                height: SIDE + 1,
                depth_or_array_layers: 1,
            },
            mip_level_count: 1,
            sample_count: 1,
            dimension: wgpu::TextureDimension::D2,
            format: wgpu::TextureFormat::Rgba8Unorm,
            usage: wgpu::TextureUsages::TEXTURE_BINDING | wgpu::TextureUsages::COPY_DST,
            view_formats: &[],
        });
        let linen = device.create_texture(&wgpu::TextureDescriptor {
            label: Some("Linen weave material"),
            size: wgpu::Extent3d {
                width: 128,
                height: 128,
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
            linen.as_image_copy(),
            include_bytes!("../../../assets/materials/linen-weave.r8"),
            wgpu::TexelCopyBufferLayout {
                offset: 0,
                bytes_per_row: Some(128),
                rows_per_image: Some(128),
            },
            wgpu::Extent3d {
                width: 128,
                height: 128,
                depth_or_array_layers: 1,
            },
        );
        let linen_view = linen.create_view(&Default::default());
        let sampler = device.create_sampler(&wgpu::SamplerDescriptor {
            address_mode_u: wgpu::AddressMode::Repeat,
            address_mode_v: wgpu::AddressMode::Repeat,
            mag_filter: wgpu::FilterMode::Linear,
            min_filter: wgpu::FilterMode::Linear,
            ..Default::default()
        });
        let layout = device.create_bind_group_layout(&wgpu::BindGroupLayoutDescriptor {
            label: Some("Dense board texture layout"),
            entries: &[
                wgpu::BindGroupLayoutEntry {
                    binding: 0,
                    visibility: wgpu::ShaderStages::FRAGMENT,
                    ty: wgpu::BindingType::Texture {
                        sample_type: wgpu::TextureSampleType::Float { filterable: false },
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
            ],
        });
        let bindings = device.create_bind_group(&wgpu::BindGroupDescriptor {
            label: Some("Dense board texture"),
            layout: &layout,
            entries: &[
                wgpu::BindGroupEntry {
                    binding: 0,
                    resource: wgpu::BindingResource::TextureView(
                        &texture.create_view(&Default::default()),
                    ),
                },
                wgpu::BindGroupEntry {
                    binding: 1,
                    resource: wgpu::BindingResource::TextureView(&linen_view),
                },
                wgpu::BindGroupEntry {
                    binding: 2,
                    resource: wgpu::BindingResource::Sampler(&sampler),
                },
            ],
        });
        let pipeline_layout = device.create_pipeline_layout(&wgpu::PipelineLayoutDescriptor {
            label: Some("Dense board pipeline layout"),
            bind_group_layouts: &[&layout],
            push_constant_ranges: &[],
        });
        let shader = device.create_shader_module(wgpu::ShaderModuleDescriptor {
            label: Some("Dense embroidery shader"),
            source: wgpu::ShaderSource::Wgsl(include_str!("board.wgsl").into()),
        });
        let pipeline = device.create_render_pipeline(&wgpu::RenderPipelineDescriptor {
            label: Some("Dense embroidery"), layout: Some(&pipeline_layout),
            vertex: wgpu::VertexState {
                module: &shader, entry_point: Some("vertex"), compilation_options: Default::default(),
                buffers: &[wgpu::VertexBufferLayout {
                    array_stride: std::mem::size_of::<crate::renderer::Instance>() as u64,
                    step_mode: wgpu::VertexStepMode::Instance,
                    attributes: &wgpu::vertex_attr_array![0 => Float32x2, 1 => Float32x4, 2 => Float32x4],
                }],
            },
            fragment: Some(wgpu::FragmentState {
                module: &shader, entry_point: Some("fragment"), compilation_options: Default::default(),
                targets: &[Some(format.into())],
            }),
            primitive: Default::default(), depth_stencil: None, multisample: Default::default(),
            multiview: None, cache: None,
        });
        Self {
            pipeline,
            bindings,
            texture,
            _linen: linen,
            cache: BoardPixels::default(),
            controls: None,
        }
    }

    pub fn update(&mut self, queue: &wgpu::Queue, scene: BoardScene<'_>) {
        let BoardScene {
            level,
            state,
            falls,
            animations,
            original,
        } = scene;
        let side = level.side();
        if self.cache.update(level, state, original) {
            queue.write_texture(
                wgpu::TexelCopyTextureInfo {
                    texture: &self.texture,
                    mip_level: 0,
                    origin: wgpu::Origin3d::ZERO,
                    aspect: wgpu::TextureAspect::All,
                },
                &self.cache.pixels,
                wgpu::TexelCopyBufferLayout {
                    offset: 0,
                    bytes_per_row: Some(SIDE * 4),
                    rows_per_image: Some(SIDE),
                },
                wgpu::Extent3d {
                    width: SIDE,
                    height: SIDE,
                    depth_or_array_layers: 1,
                },
            );
        }
        let mut controls = [0u8; (SIDE * 4) as usize];
        for x in 0..side {
            if !original {
                controls[x * 4] =
                    (falls.get(x).copied().unwrap_or(0.).clamp(0., 1.) * 255.).round() as u8;
            }
        }
        if !original {
            for a in animations.iter().flatten() {
                if let Phase::Wind(i, _) = a.phase {
                    let x = level.column(&level.stitches[i]);
                    let row = side - 1;
                    controls[x * 4 + 1] = (row + 1) as u8;
                    controls[x * 4 + 2] = ((1. - a.t * a.t).clamp(0., 1.) * 255.).round() as u8;
                }
            }
        }
        if self.controls == Some(controls) {
            return;
        }
        self.controls = Some(controls);
        queue.write_texture(
            wgpu::TexelCopyTextureInfo {
                texture: &self.texture,
                mip_level: 0,
                origin: wgpu::Origin3d {
                    x: 0,
                    y: CONTROL_ROW,
                    z: 0,
                },
                aspect: wgpu::TextureAspect::All,
            },
            &controls,
            wgpu::TexelCopyBufferLayout {
                offset: 0,
                bytes_per_row: Some(SIDE * 4),
                rows_per_image: Some(1),
            },
            wgpu::Extent3d {
                width: SIDE,
                height: 1,
                depth_or_array_layers: 1,
            },
        );
    }
}
