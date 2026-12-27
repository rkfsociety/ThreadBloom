//! Texture-backed rendering for dense boards. One texel represents one thread.
use crate::play::{Animation, BottomMarker, Phase};
use thread_core::{Level, State};

const SIDE: u32 = 128;
const CONTROL_ROW: u32 = SIDE;

pub struct BoardScene<'a> {
    pub level: &'a Level,
    pub state: &'a State,
    pub markers: &'a [Option<BottomMarker>],
    pub falls: &'a [f32],
    pub animations: &'a [Option<Animation>],
    pub original: bool,
}

pub struct Board {
    pub pipeline: wgpu::RenderPipeline,
    pub bindings: wgpu::BindGroup,
    texture: wgpu::Texture,
    pixels: Vec<u8>,
    removed: Vec<bool>,
    level_key: usize,
    original: bool,
}

impl Board {
    pub fn invalidate(&mut self) {
        self.level_key = 0;
    }

    pub fn new(device: &wgpu::Device, format: wgpu::TextureFormat) -> Self {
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
        let layout = device.create_bind_group_layout(&wgpu::BindGroupLayoutDescriptor {
            label: Some("Dense board texture layout"),
            entries: &[wgpu::BindGroupLayoutEntry {
                binding: 0,
                visibility: wgpu::ShaderStages::FRAGMENT,
                ty: wgpu::BindingType::Texture {
                    sample_type: wgpu::TextureSampleType::Float { filterable: false },
                    view_dimension: wgpu::TextureViewDimension::D2,
                    multisampled: false,
                },
                count: None,
            }],
        });
        let bindings = device.create_bind_group(&wgpu::BindGroupDescriptor {
            label: Some("Dense board texture"),
            layout: &layout,
            entries: &[wgpu::BindGroupEntry {
                binding: 0,
                resource: wgpu::BindingResource::TextureView(
                    &texture.create_view(&Default::default()),
                ),
            }],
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
            pixels: vec![0; (SIDE * SIDE * 4) as usize],
            removed: Vec::new(),
            level_key: 0,
            original: false,
        }
    }

    pub fn update(&mut self, queue: &wgpu::Queue, scene: BoardScene<'_>) {
        let BoardScene {
            level,
            state,
            markers,
            falls,
            animations,
            original,
        } = scene;
        let side = level.side();
        let key = level.stitches.as_ptr() as usize;
        if self.level_key != key || self.removed != state.removed || self.original != original {
            self.level_key = key;
            self.original = original;
            self.removed.clone_from(&state.removed);
            self.pixels.fill(0);
            let mut put = |x: usize, y: usize, i: usize, locked: bool| {
                let c = crate::renderer::rgb(level.palette[level.stitches[i].color as usize]);
                let offset = (y * SIDE as usize + x) * 4;
                let shade = if locked { 0.42 } else { 1. };
                for (k, channel) in c.iter().take(3).enumerate() {
                    self.pixels[offset + k] = (channel * shade * 255.).round() as u8;
                }
                self.pixels[offset + 3] = 255;
            };
            if original {
                for (i, s) in level.stitches.iter().enumerate() {
                    let x = ((s.position[0] * side as f32) as usize).min(side - 1);
                    let y = ((s.position[1] * side as f32) as usize).min(side - 1);
                    put(x, y, i, false);
                }
            } else {
                for (x, col) in state.stacks.iter().enumerate() {
                    for (height, &i) in col.iter().rev().enumerate() {
                        let locked = markers[i] == Some(BottomMarker::Blocked)
                            || level.obstacles.iter().any(|o| {
                                !state.obstacle_open(level, o)
                                    && o.covers(level.stitches[i].position)
                            });
                        put(x, side - 1 - height, i, locked);
                    }
                }
            }
            queue.write_texture(
                wgpu::TexelCopyTextureInfo {
                    texture: &self.texture,
                    mip_level: 0,
                    origin: wgpu::Origin3d::ZERO,
                    aspect: wgpu::TextureAspect::All,
                },
                &self.pixels,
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
                    let height = state.stacks[x].len().saturating_sub(1);
                    let row = side - 1 - height;
                    controls[x * 4 + 1] = (row + 1) as u8;
                    controls[x * 4 + 2] = ((1. - a.t * a.t).clamp(0., 1.) * 255.).round() as u8;
                }
            }
        }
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
