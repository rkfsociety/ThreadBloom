//! Lathed spool geometry and depth-tested rendering pipeline.
use wgpu::util::DeviceExt;

#[repr(C)]
#[derive(Clone, Copy, bytemuck::Pod, bytemuck::Zeroable)]
struct Vertex {
    position: [f32; 3],
    normal: [f32; 3],
    material: [f32; 2],
}

/// Spools use a separate instance stream so rotation is evaluated once per
/// spool on the CPU, rather than once per vertex on the GPU.
#[repr(C)]
#[derive(Clone, Copy, bytemuck::Pod, bytemuck::Zeroable)]
pub(crate) struct Instance {
    position: [f32; 2],
    color: [f32; 4],
    shape: [f32; 4],
    rotation: [f32; 2],
}

impl Instance {
    pub(crate) fn matches(&self, value: &crate::ui::Instance) -> bool {
        self.position == value.position && self.color == value.color && self.shape == value.shape
    }
}

impl From<crate::ui::Instance> for Instance {
    fn from(value: crate::ui::Instance) -> Self {
        let turns = value.shape[0] + 20. * value.shape[3];
        let angle = (turns - turns.floor()) * std::f32::consts::TAU;
        let (sin, cos) = if angle == 0. {
            (0., 1.)
        } else {
            angle.sin_cos()
        };
        Self {
            position: value.position,
            color: value.color,
            shape: value.shape,
            rotation: [cos, sin],
        }
    }
}

/// Each segment has two strips of two triangles, or twelve indices.
pub(crate) const YARN_INDICES_PER_STEP: u32 = 12;

type DrawRanges = (std::ops::Range<u32>, std::ops::Range<u32>);

pub struct Spools {
    pub bindings: wgpu::BindGroup,
    pub pipeline: wgpu::RenderPipeline,
    pub mesh: wgpu::Buffer,
    pub indices: wgpu::Buffer,
    pub detailed: DrawRanges,
    pub reduced: DrawRanges,
    pub depth: wgpu::TextureView,
}

impl Spools {
    pub fn depth(device: &wgpu::Device, width: u32, height: u32) -> wgpu::TextureView {
        device
            .create_texture(&wgpu::TextureDescriptor {
                label: Some("Spool depth"),
                size: wgpu::Extent3d {
                    width: width.max(1),
                    height: height.max(1),
                    depth_or_array_layers: 1,
                },
                mip_level_count: 1,
                sample_count: 1,
                dimension: wgpu::TextureDimension::D2,
                format: wgpu::TextureFormat::Depth24Plus,
                usage: wgpu::TextureUsages::RENDER_ATTACHMENT,
                view_formats: &[],
            })
            .create_view(&Default::default())
    }
    pub fn new(
        device: &wgpu::Device,
        queue: &wgpu::Queue,
        config: &wgpu::SurfaceConfiguration,
    ) -> Self {
        // Each profile segment has its own normals for crisp wooden rims.
        let profile: [(f32, f32); 17] = [
            (0., -0.85),
            (0.60, -0.85),
            (0.70, -0.82),
            (0.74, -0.76),
            (0.74, -0.68),
            (0.70, -0.64),
            (0.50, -0.60),
            (0.50, 0.60),
            (0.70, 0.64),
            (0.74, 0.68),
            (0.74, 0.76),
            (0.70, 0.82),
            (0.60, 0.85),
            (0.21, 0.85),
            (0.18, 0.80),
            (0.18, 0.61),
            (0., 0.61),
        ];
        let mut vertices = Vec::new();
        let mut indices = Vec::<u32>::new();
        let reduced_profile: [(f32, f32); 12] = [
            (0., -0.85),
            (0.60, -0.85),
            (0.74, -0.72),
            (0.70, -0.64),
            (0.50, -0.60),
            (0.50, 0.60),
            (0.70, 0.64),
            (0.74, 0.72),
            (0.60, 0.85),
            (0.21, 0.85),
            (0.18, 0.61),
            (0., 0.61),
        ];
        let mut mesh_range = |profile: &[(f32, f32)], sides: usize, core: usize, hole: usize| {
            let start = indices.len() as u32;
            for (i, pair) in profile.windows(2).enumerate() {
                if i == core {
                    continue;
                }
                let (r0, y0) = pair[0];
                let (r1, y1) = pair[1];
                let dr = r1 - r0;
                let dy = y1 - y0;
                let norm = (dr * dr + dy * dy).sqrt();
                let base = vertices.len() as u32;
                for j in 0..sides {
                    let make = |r: f32, y: f32, k: usize| {
                        let angle = k as f32 * std::f32::consts::TAU / sides as f32;
                        let (sin, cos) = angle.sin_cos();
                        Vertex {
                            position: [r * cos, y, r * sin],
                            normal: [dy * cos / norm, -dr / norm, dy * sin / norm],
                            material: [if i >= hole { 2. } else { 0. }, y],
                        }
                    };
                    vertices.extend_from_slice(&[make(r0, y0, j), make(r1, y1, j)]);
                }
                for j in 0..sides as u32 {
                    let a = base + j * 2;
                    let b = a + 1;
                    let d = base + ((j + 1) % sides as u32) * 2;
                    let c = d + 1;
                    indices.extend_from_slice(&[a, b, c, a, c, d]);
                }
            }
            // The spindle remains visible above the growing yarn cylinder.
            let base = vertices.len() as u32;
            for j in 0..sides {
                let make = |k: usize, y: f32| {
                    let angle = k as f32 * std::f32::consts::TAU / sides as f32;
                    let (sin, cos) = angle.sin_cos();
                    Vertex {
                        position: [0.50 * cos, y, 0.50 * sin],
                        normal: [cos, 0., sin],
                        material: [4., y],
                    }
                };
                vertices.extend_from_slice(&[make(j, -0.60), make(j, 0.60)]);
            }
            for j in 0..sides as u32 {
                let a = base + j * 2;
                let b = a + 1;
                let d = base + ((j + 1) % sides as u32) * 2;
                let c = d + 1;
                indices.extend_from_slice(&[a, b, c, a, c, d]);
            }
            let split = indices.len() as u32;
            // One continuous strip. Store the radial direction in the mesh.
            // The final partial segment is evaluated in the shader.
            let base = vertices.len() as u32;
            let steps = 20 * sides;
            for step in 0..=steps {
                let t = step as f32 / steps as f32;
                let angle = -std::f32::consts::FRAC_PI_2 - t * (20. * std::f32::consts::TAU);
                let (sin, cos) = angle.sin_cos();
                for edge in [-1., 0., 1.] {
                    vertices.push(Vertex {
                        position: [t, edge, 0.],
                        normal: [cos, 0., sin],
                        material: [1., edge],
                    });
                }
                if step != steps {
                    for side in 0..2 {
                        let a = base + step as u32 * 3 + side;
                        indices.extend_from_slice(&[a, a + 1, a + 4, a, a + 4, a + 3]);
                    }
                }
            }
            (start..split, split..indices.len() as u32)
        };
        let detailed = mesh_range(&profile, 24, 6, 13);
        // Keep the same silhouette and material regions with fewer bevels
        // when the GPU cannot sustain the detailed mesh.
        let reduced = mesh_range(&reduced_profile, 16, 4, 9);
        let mesh = device.create_buffer_init(&wgpu::util::BufferInitDescriptor {
            label: Some("Lathed spool"),
            contents: bytemuck::cast_slice(&vertices),
            usage: wgpu::BufferUsages::VERTEX,
        });
        let indices = device.create_buffer_init(&wgpu::util::BufferInitDescriptor {
            label: Some("Spool mesh indices"),
            contents: bytemuck::cast_slice(&indices),
            usage: wgpu::BufferUsages::INDEX,
        });
        let shader = device.create_shader_module(wgpu::ShaderModuleDescriptor {
            label: Some("Spool"),
            source: wgpu::ShaderSource::Wgsl(include_str!("spool.wgsl").into()),
        });
        let pipeline = device.create_render_pipeline(&wgpu::RenderPipelineDescriptor {
            label: Some("Spools"), layout: None,
            vertex: wgpu::VertexState {
                module: &shader, entry_point: Some("vertex"), compilation_options: Default::default(),
                buffers: &[
                    wgpu::VertexBufferLayout {
                        array_stride: std::mem::size_of::<Vertex>() as u64,
                        step_mode: wgpu::VertexStepMode::Vertex,
                        attributes: &wgpu::vertex_attr_array![3 => Float32x3, 4 => Float32x3, 5 => Float32x2],
                    },
                    wgpu::VertexBufferLayout {
                        array_stride: std::mem::size_of::<Instance>() as u64,
                        step_mode: wgpu::VertexStepMode::Instance,
                        attributes: &wgpu::vertex_attr_array![0 => Float32x2, 1 => Float32x4, 2 => Float32x4, 6 => Float32x2],
                    },
                ],
            },
            fragment: Some(wgpu::FragmentState {
                module: &shader, entry_point: Some("fragment"), compilation_options: Default::default(),
                targets: &[Some(wgpu::ColorTargetState {
                    format: config.format, blend: Some(wgpu::BlendState::ALPHA_BLENDING),
                    write_mask: wgpu::ColorWrites::ALL,
                })],
            }),
            primitive: Default::default(),
            depth_stencil: Some(wgpu::DepthStencilState {
                format: wgpu::TextureFormat::Depth24Plus, depth_write_enabled: true,
                depth_compare: wgpu::CompareFunction::Less, stencil: Default::default(), bias: Default::default(),
            }),
            multisample: Default::default(), multiview: None, cache: None,
        });
        let grain = device.create_texture_with_data(
            queue,
            &wgpu::TextureDescriptor {
                label: Some("Atelier maple"),
                size: wgpu::Extent3d {
                    width: 64,
                    height: 96,
                    depth_or_array_layers: 1,
                },
                mip_level_count: 1,
                sample_count: 1,
                dimension: wgpu::TextureDimension::D2,
                format: wgpu::TextureFormat::R8Unorm,
                usage: wgpu::TextureUsages::TEXTURE_BINDING,
                view_formats: &[],
            },
            wgpu::util::TextureDataOrder::LayerMajor,
            include_bytes!("maple.r8"),
        );
        let grain_view = grain.create_view(&Default::default());
        let bindings = device.create_bind_group(&wgpu::BindGroupDescriptor {
            label: Some("Maple grain"),
            layout: &pipeline.get_bind_group_layout(0),
            entries: &[wgpu::BindGroupEntry {
                binding: 0,
                resource: wgpu::BindingResource::TextureView(&grain_view),
            }],
        });
        Self {
            bindings,
            pipeline,
            mesh,
            indices,
            detailed,
            reduced,
            depth: Self::depth(device, config.width, config.height),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Guards the wgpu vertex layout
    /// `vertex_attr_array![3 => Float32x3, 4 => Float32x3, 5 => Float32x2]`:
    /// three f32x3 plus one f32x2 must remain 32 bytes, 4-byte aligned.
    #[test]
    fn vertex_stride_matches_wgpu_layout() {
        assert_eq!(std::mem::size_of::<Vertex>(), 32);
        assert_eq!(std::mem::align_of::<Vertex>(), 4);
    }
}
