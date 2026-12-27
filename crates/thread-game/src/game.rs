#![cfg_attr(not(target_os = "android"), allow(dead_code))]
//! ThreadBloom GPU client. The rules remain in thread-core.
use crate::{progress, spool};
use std::{
    path::PathBuf,
    sync::{
        atomic::{AtomicBool, Ordering},
        Arc,
    },
};
use thread_core::{builtin_level, Level, State, Thread, LEVEL_COUNT};
#[cfg(target_os = "android")]
use winit::event_loop::EventLoop;
use winit::{
    application::ApplicationHandler,
    dpi::PhysicalPosition,
    event::{ElementState, MouseButton, TouchPhase, WindowEvent},
    event_loop::ActiveEventLoop,
    keyboard::{KeyCode, PhysicalKey},
    window::{Window, WindowId},
};

#[repr(C)]
#[derive(Clone, Copy, bytemuck::Pod, bytemuck::Zeroable)]
pub(crate) struct Instance {
    position: [f32; 2],
    color: [f32; 4],
    shape: [f32; 4],
}
struct Gpu {
    window: Arc<Window>,
    surface: wgpu::Surface<'static>,
    device: wgpu::Device,
    queue: wgpu::Queue,
    config: wgpu::SurfaceConfiguration,
    pipeline: wgpu::RenderPipeline,
    instances: wgpu::Buffer,
    capacity: usize,
    spools: spool::Spools,
    lost: Arc<AtomicBool>,
}
impl Gpu {
    async fn new(window: Arc<Window>) -> Self {
        let size = window.inner_size();
        let instance = wgpu::Instance::default();
        let surface = instance.create_surface(window.clone()).expect("surface");
        let adapter = instance
            .request_adapter(&wgpu::RequestAdapterOptions {
                compatible_surface: Some(&surface),
                ..Default::default()
            })
            .await
            .expect("GPU adapter");
        let (device, queue) = adapter
            .request_device(
                &wgpu::DeviceDescriptor {
                    label: Some("ThreadBloom"),
                    ..Default::default()
                },
                None,
            )
            .await
            .expect("GPU device");
        let lost = Arc::new(AtomicBool::new(false));
        let lost_signal = lost.clone();
        let wake = window.clone();
        device.set_device_lost_callback(move |reason, message| {
            if reason == wgpu::DeviceLostReason::Unknown {
                eprintln!("GPU device lost: {message}");
                lost_signal.store(true, Ordering::Release);
                wake.request_redraw();
            }
        });
        let config = surface
            .get_default_config(&adapter, size.width.max(1), size.height.max(1))
            .expect("surface configuration");
        surface.configure(&device, &config);
        let shader = device.create_shader_module(wgpu::ShaderModuleDescriptor {
            label: Some("Embroidery"),
            source: wgpu::ShaderSource::Wgsl(include_str!("stitches.wgsl").into()),
        });
        let pipeline = device.create_render_pipeline(&wgpu::RenderPipelineDescriptor {
            label: Some("Instanced embroidery"), layout: None,
            vertex: wgpu::VertexState {
                module: &shader, entry_point: Some("vertex"), compilation_options: Default::default(),
                buffers: &[wgpu::VertexBufferLayout {
                    array_stride: std::mem::size_of::<Instance>() as u64,
                    step_mode: wgpu::VertexStepMode::Instance,
                    attributes: &wgpu::vertex_attr_array![0 => Float32x2, 1 => Float32x4, 2 => Float32x4],
                }],
            },
            fragment: Some(wgpu::FragmentState {
                module: &shader, entry_point: Some("fragment"), compilation_options: Default::default(),
                targets: &[Some(wgpu::ColorTargetState { format: config.format, blend: Some(wgpu::BlendState::ALPHA_BLENDING), write_mask: wgpu::ColorWrites::ALL })],
            }),
            primitive: Default::default(), depth_stencil: None, multisample: Default::default(), multiview: None, cache: None,
        });
        let spools = spool::Spools::new(&device, &config);
        let capacity = 1024;
        let instances = Self::instance_buffer(&device, capacity);
        Self {
            window,
            surface,
            device,
            queue,
            config,
            pipeline,
            instances,
            capacity,
            spools,
            lost,
        }
    }
    fn instance_buffer(device: &wgpu::Device, capacity: usize) -> wgpu::Buffer {
        device.create_buffer(&wgpu::BufferDescriptor {
            label: Some("Instances"),
            size: (capacity * std::mem::size_of::<Instance>()) as u64,
            usage: wgpu::BufferUsages::VERTEX | wgpu::BufferUsages::COPY_DST,
            mapped_at_creation: false,
        })
    }
    fn resize(&mut self, w: u32, h: u32) {
        if w == 0 || h == 0 {
            return;
        }
        self.config.width = w;
        self.config.height = h;
        self.surface.configure(&self.device, &self.config);
        self.spools.depth = spool::Spools::depth(&self.device, w, h);
    }
    fn layout(&self) -> ([f32; 2], [f32; 2]) {
        let w = self.config.width as f32;
        let h = self.config.height as f32;
        let side = (w * 0.88).min(h * 0.70);
        ([0., 0.10], [side / w, side / h])
    }
    fn point(&self, p: [f32; 2]) -> [f32; 2] {
        let (c, s) = self.layout();
        [
            c[0] + (p[0] * 2. - 1.) * s[0],
            c[1] + (1. - p[1] * 2.) * s[1],
        ]
    }
    fn text(
        &self,
        instances: &mut Vec<Instance>,
        text: &str,
        origin: [f32; 2],
        pixel: f32,
        aspect: f32,
    ) {
        for (letter, ch) in text.chars().enumerate() {
            for (row, bits) in glyph(ch).into_iter().enumerate() {
                for col in 0..5 {
                    if bits & (1 << (4 - col)) != 0 {
                        instances.push(Instance {
                            position: [
                                origin[0] + (letter * 6 + col) as f32 * pixel * 2. / aspect,
                                origin[1] - row as f32 * pixel * 2.,
                            ],
                            color: [0.88, 0.82, 0.68, 1.],
                            shape: [5., pixel / aspect, pixel, 0.],
                        });
                    }
                }
            }
        }
    }
    fn render(
        &mut self,
        level: &Level,
        state: &State,
        loose: Option<(&Thread, u32)>,
        russian: bool,
        menu: Option<&progress::Progress>,
        tutorial: Option<usize>,
    ) {
        let (center, size) = self.layout();
        let mut instances = vec![Instance {
            position: center,
            color: [0.20, 0.24, 0.27, 1.],
            shape: [0., size[0], size[1], 0.],
        }];
        for obstacle in &level.obstacles {
            if state.obstacle_open(level, obstacle) {
                continue;
            }
            let r = &obstacle.rect;
            instances.push(Instance {
                position: self.point([r[0] + r[2] / 2., r[1] + r[3] / 2.]),
                color: [0.32, 0.29, 0.25, 1.],
                shape: [3., size[0] * r[2], size[1] * r[3], 0.],
            });
        }
        let radius = size[0] * (0.8 / (level.stitches.len().max(1) as f32).sqrt()).min(0.10);
        // Equal pixel dimensions on both axes.
        let aspect = self.config.width as f32 / self.config.height as f32;
        for (i, stitch) in level.stitches.iter().enumerate() {
            if state.removed[i] {
                continue;
            }
            let mut color = rgb(level.palette[stitch.color as usize]);
            if !state.available(level, i) {
                for channel in &mut color[..3] {
                    *channel *= 0.52;
                }
            }
            instances.push(Instance {
                position: self.point(stitch.position),
                color,
                shape: [1., radius, radius * aspect, 0.],
            });
        }
        let mut spool_instances = Vec::new();
        for (i, spool) in state.slots.iter().enumerate() {
            let x = -0.75 + (i as f32 + 0.5) * 1.5 / state.slots.len() as f32;
            let color = spool.as_ref().map_or([0.38, 0.36, 0.33, 1.], |s| {
                rgb(level.palette[s.color as usize])
            });
            let sy = 0.12_f32.min(0.45 / aspect);
            spool_instances.push(Instance {
                position: [x, -0.80],
                color,
                shape: [2., sy / aspect, sy, 0.],
            });
        }
        if let Some((thread, color)) = loose {
            for pair in thread.particles.windows(2) {
                let a = self.point(pair[0].position);
                let b = self.point(pair[1].position);
                let dx = (b[0] - a[0]) * aspect;
                let dy = b[1] - a[1];
                let len = (dx * dx + dy * dy).sqrt();
                // Rotation is in NDC, so compute the angle in that coordinate system.
                let angle = (b[1] - a[1]).atan2(b[0] - a[0]);
                if len > 0.0001 {
                    instances.push(Instance {
                        position: [(a[0] + b[0]) / 2., (a[1] + b[1]) / 2.],
                        color: rgb(color),
                        shape: [4., ((b[0] - a[0]).hypot(b[1] - a[1])) / 2., 0.003, angle],
                    });
                }
            }
        }
        let pixel = 0.012_f32.min(aspect * 0.0065);
        if let Some(progress) = menu {
            instances.push(Instance {
                position: [0., 0.05],
                color: [0.09, 0.12, 0.15, 1.],
                shape: [5., 0.72, 0.67, 0.],
            });
            let label = if russian { "УРОВНИ" } else { "LEVELS" };
            let width = label.chars().count() as f32 * pixel * 12. / aspect;
            self.text(&mut instances, label, [-width / 2., 0.64], pixel, aspect);
            for i in 0..LEVEL_COUNT {
                let y = 0.38 - i as f32 * 0.38;
                let color = if i < progress.unlocked {
                    [0.30, 0.25, 0.16, 1.]
                } else {
                    [0.17, 0.20, 0.22, 1.]
                };
                instances.push(Instance {
                    position: [0., y - 0.04],
                    color,
                    shape: [5., 0.40, 0.13, 0.],
                });
                self.text(
                    &mut instances,
                    &(i + 1).to_string(),
                    [-pixel / aspect, y + 0.025],
                    pixel,
                    aspect,
                );
            }
        }
        if let Some(step) = tutorial {
            instances.push(Instance {
                position: [0., 0.05],
                color: [0.09, 0.12, 0.15, 1.],
                shape: [5., 0.78, 0.53, 0.],
            });
            let label = if russian {
                ["НАЖМИ СТЕЖОК", "НАМОТАЙ НИТЬ", "ОТКРОЙ ЗАМКИ"][step]
            } else {
                ["TAP A STITCH", "FILL THE SPOOLS", "UNLOCK GATES"][step]
            };
            let scale = pixel.min(1.30 * aspect / (label.chars().count() as f32 * 12.));
            let width = label.chars().count() as f32 * scale * 12. / aspect;
            self.text(&mut instances, label, [-width / 2., 0.30], scale, aspect);
            let next = if russian { "ДАЛЕЕ" } else { "NEXT" };
            let width = next.chars().count() as f32 * pixel * 12. / aspect;
            self.text(&mut instances, next, [-width / 2., -0.10], pixel, aspect);
            for i in 0..3 {
                instances.push(Instance {
                    position: [-0.12 + i as f32 * 0.12, -0.35],
                    color: if i == step {
                        [0.96, 0.77, 0.35, 1.]
                    } else {
                        [0.32, 0.36, 0.39, 1.]
                    },
                    shape: [5., 0.035, 0.025, 0.],
                });
            }
        }
        let count = state.removed.iter().filter(|v| **v).count();
        let progress = format!("{}/{}", count, level.stitches.len());
        self.text(
            &mut instances,
            &progress,
            [-0.25, -0.64],
            pixel.min(0.005),
            aspect,
        );
        let (reset, undo, language) = if russian {
            ("СБРОС", "НАЗАД", "ЯЗЫК")
        } else {
            ("RESET", "UNDO", "LANG")
        };
        self.text(&mut instances, reset, [-0.93, 0.94], pixel, aspect);
        self.text(&mut instances, undo, [-0.48, 0.94], pixel, aspect);
        self.text(
            &mut instances,
            if russian { "УРОВНИ" } else { "LEVELS" },
            [0.04, 0.94],
            pixel,
            aspect,
        );
        self.text(&mut instances, language, [0.55, 0.94], pixel, aspect);
        let spool_start = instances.len() as u32;
        instances.extend(spool_instances);
        let frame = match self.surface.get_current_texture() {
            Ok(f) => f,
            Err(wgpu::SurfaceError::Lost | wgpu::SurfaceError::Outdated) => {
                self.surface.configure(&self.device, &self.config);
                self.window.request_redraw();
                return;
            }
            Err(error) => {
                eprintln!("Surface error: {error}");
                return;
            }
        };
        let view = frame.texture.create_view(&Default::default());
        if instances.len() > self.capacity {
            self.capacity = instances.len().next_power_of_two();
            self.instances = Self::instance_buffer(&self.device, self.capacity);
        }
        self.queue
            .write_buffer(&self.instances, 0, bytemuck::cast_slice(&instances));
        let mut encoder = self.device.create_command_encoder(&Default::default());
        {
            let mut pass = encoder.begin_render_pass(&wgpu::RenderPassDescriptor {
                label: Some("Board"),
                color_attachments: &[Some(wgpu::RenderPassColorAttachment {
                    view: &view,
                    resolve_target: None,
                    ops: wgpu::Operations {
                        load: wgpu::LoadOp::Clear(wgpu::Color {
                            r: 0.025,
                            g: 0.035,
                            b: 0.045,
                            a: 1.,
                        }),
                        store: wgpu::StoreOp::Store,
                    },
                })],
                depth_stencil_attachment: None,
                timestamp_writes: None,
                occlusion_query_set: None,
            });
            pass.set_pipeline(&self.pipeline);
            pass.set_vertex_buffer(0, self.instances.slice(..));
            pass.draw(0..6, 0..spool_start);
        }
        {
            let mut pass = encoder.begin_render_pass(&wgpu::RenderPassDescriptor {
                label: Some("Spools"),
                color_attachments: &[Some(wgpu::RenderPassColorAttachment {
                    view: &view,
                    resolve_target: None,
                    ops: wgpu::Operations {
                        load: wgpu::LoadOp::Load,
                        store: wgpu::StoreOp::Store,
                    },
                })],
                depth_stencil_attachment: Some(wgpu::RenderPassDepthStencilAttachment {
                    view: &self.spools.depth,
                    depth_ops: Some(wgpu::Operations {
                        load: wgpu::LoadOp::Clear(1.),
                        store: wgpu::StoreOp::Store,
                    }),
                    stencil_ops: None,
                }),
                timestamp_writes: None,
                occlusion_query_set: None,
            });
            pass.set_pipeline(&self.spools.pipeline);
            pass.set_vertex_buffer(0, self.spools.mesh.slice(..));
            pass.set_vertex_buffer(1, self.instances.slice(..));
            pass.draw(0..self.spools.count, spool_start..instances.len() as u32);
        }
        self.queue.submit(Some(encoder.finish()));
        frame.present();
    }
}
// Original 5x7 interface glyphs.
fn glyph(c: char) -> [u8; 7] {
    match c {
        '0' => [14, 17, 19, 21, 25, 17, 14],
        '1' => [4, 12, 4, 4, 4, 4, 14],
        '2' => [14, 17, 1, 2, 4, 8, 31],
        '3' => [30, 1, 1, 14, 1, 1, 30],
        '4' => [2, 6, 10, 18, 31, 2, 2],
        '5' => [31, 16, 16, 30, 1, 1, 30],
        '6' => [14, 16, 16, 30, 17, 17, 14],
        '7' => [31, 1, 2, 4, 8, 8, 8],
        '8' => [14, 17, 17, 14, 17, 17, 14],
        '9' => [14, 17, 17, 15, 1, 1, 14],
        '/' => [1, 1, 2, 4, 8, 16, 16],
        'A' | 'А' => [14, 17, 17, 31, 17, 17, 17],
        'B' => [30, 17, 17, 30, 17, 17, 30],
        'C' | 'С' => [14, 17, 16, 16, 16, 17, 14],
        'G' => [14, 17, 16, 23, 17, 17, 15],
        'K' | 'К' => [17, 18, 20, 24, 20, 18, 17],
        'L' => [16, 16, 16, 16, 16, 16, 31],
        'N' => [17, 25, 25, 21, 19, 19, 17],
        'O' | 'О' => [14, 17, 17, 17, 17, 17, 14],
        'P' | 'Р' => [30, 17, 17, 30, 16, 16, 16],
        'R' => [30, 17, 17, 30, 20, 18, 17],
        'T' | 'Т' => [31, 4, 4, 4, 4, 4, 4],
        'D' => [30, 17, 17, 17, 17, 17, 30],
        'U' => [17, 17, 17, 17, 17, 17, 14],
        'У' => [17, 17, 10, 4, 8, 16, 16],
        'В' => [30, 17, 17, 30, 17, 17, 30],
        'И' => [17, 19, 21, 21, 25, 17, 17],
        'Л' => [7, 9, 9, 9, 9, 17, 17],
        'V' => [17, 17, 17, 17, 17, 10, 4],
        'S' => [15, 16, 16, 14, 1, 1, 30],
        'E' | 'Е' => [31, 16, 16, 30, 16, 16, 31],
        'H' | 'Н' => [17, 17, 17, 31, 17, 17, 17],
        'I' => [14, 4, 4, 4, 4, 4, 14],
        'F' => [31, 16, 16, 30, 16, 16, 16],
        'X' => [17, 17, 10, 4, 10, 17, 17],
        'М' => [17, 27, 21, 21, 17, 17, 17],
        'Ж' => [21, 21, 14, 4, 14, 21, 21],
        'Ь' => [16, 16, 16, 30, 17, 17, 30],
        'Й' => [10, 4, 17, 19, 21, 25, 17],
        'Д' => [6, 10, 10, 10, 10, 31, 17],
        'Б' => [31, 16, 16, 30, 17, 17, 30],
        'Я' => [15, 17, 17, 15, 5, 9, 17],
        'Ы' => [17, 17, 17, 29, 21, 21, 29],
        'З' => [14, 17, 1, 6, 1, 17, 14],
        _ => [0; 7],
    }
}
fn rgb(c: u32) -> [f32; 4] {
    [
        ((c >> 16) & 255) as f32 / 255.,
        ((c >> 8) & 255) as f32 / 255.,
        (c & 255) as f32 / 255.,
        1.,
    ]
}

struct Animation {
    thread: Thread,
    color: u32,
    elapsed: f32,
    start: [f32; 2],
    end: [f32; 2],
}
struct Game {
    level: Level,
    state: State,
    history: Vec<State>,
    gpu: Option<Gpu>,
    cursor: PhysicalPosition<f64>,
    animation: Option<Animation>,
    russian: bool,
    progress: progress::Progress,
    directory: Option<PathBuf>,
    menu: bool,
    tutorial: Option<usize>,
    custom: bool,
}
impl Game {
    fn new(directory: Option<PathBuf>) -> Self {
        let progress = progress::load(&directory);
        let mut level = builtin_level(progress.current);
        let mut custom = false;
        if let Some(candidate) = directory
            .as_ref()
            .and_then(|p| std::fs::read_to_string(p.join("custom-level.json")).ok())
            .and_then(|s| serde_json::from_str::<Level>(&s).ok())
        {
            if candidate.validate().is_ok() {
                level = candidate;
                custom = true;
            }
        }
        level.validate().expect("valid demo");
        let state = State::new(&level);
        let tutorial = if !progress.tutorial_done && !custom {
            Some(0)
        } else {
            None
        };
        Self {
            level,
            state,
            history: Vec::new(),
            gpu: None,
            cursor: PhysicalPosition::new(0., 0.),
            animation: None,
            russian: progress.russian,
            progress,
            directory,
            menu: false,
            tutorial,
            custom,
        }
    }
    fn advance_tutorial(&mut self) {
        if let Some(step) = self.tutorial {
            if step < 2 {
                self.tutorial = Some(step + 1);
            } else {
                self.tutorial = None;
                self.progress.tutorial_done = true;
                self.persist();
            }
            self.title();
        }
    }
    fn persist(&self) {
        progress::save(&self.directory, &self.progress);
    }
    fn select_level(&mut self, index: usize) {
        if index >= self.progress.unlocked {
            return;
        }
        self.progress.current = index;
        self.level = builtin_level(index);
        self.custom = false;
        self.menu = false;
        self.reset();
        self.persist();
    }
    fn reset(&mut self) {
        self.state = State::new(&self.level);
        self.history.clear();
        self.menu = false;
        self.animation = None;
        self.title();
    }
    fn undo(&mut self) {
        if let Some(state) = self.history.pop() {
            self.state = state;
            self.animation = None;
            self.title();
        }
    }
    fn title(&self) {
        if let Some(gpu) = &self.gpu {
            let n = self.state.removed.iter().filter(|v| **v).count();
            let text = if self.russian {
                format!(
                    "ThreadBloom · {n}/{} · R заново · L язык",
                    self.level.stitches.len()
                )
            } else {
                format!(
                    "ThreadBloom · {n}/{} · R reset · L language",
                    self.level.stitches.len()
                )
            };
            gpu.window.set_title(&text);
            gpu.window.request_redraw();
        }
    }
    fn click(&mut self, p: PhysicalPosition<f64>) {
        if self.tutorial.is_some() {
            self.advance_tutorial();
            return;
        }
        let Some(gpu) = &self.gpu else { return };
        let (center, size) = gpu.layout();
        let nx = 2. * p.x as f32 / gpu.config.width as f32 - 1.;
        let ny = 1. - 2. * p.y as f32 / gpu.config.height as f32;
        if ny > 0.82 {
            if nx < -0.55 {
                self.reset();
            } else if nx > 0.55 {
                self.russian = !self.russian;
                self.progress.russian = self.russian;
                self.persist();
                self.title();
            } else if nx > 0.0 {
                self.menu = !self.menu;
                self.title();
            } else {
                self.undo();
            }
            return;
        }
        if self.menu {
            if nx.abs() < 0.45 {
                for i in 0..LEVEL_COUNT {
                    let y = 0.38 - i as f32 * 0.38;
                    if (ny - y + 0.04).abs() < 0.15 {
                        self.select_level(i);
                        break;
                    }
                }
            }
            return;
        }
        let pos = [
            ((nx - center[0]) / size[0] + 1.) / 2.,
            (1. - (ny - center[1]) / size[1]) / 2.,
        ];
        let selected = self
            .level
            .stitches
            .iter()
            .enumerate()
            .filter(|(i, _)| self.state.available(&self.level, *i))
            .map(|(i, s)| (i, (s.position[0] - pos[0]).hypot(s.position[1] - pos[1])))
            .filter(|(_, d)| *d < 0.055)
            .min_by(|a, b| a.1.total_cmp(&b.1))
            .map(|(i, _)| i);
        if let Some(i) = selected {
            let s = &self.level.stitches[i];
            let slot = self.state.slot_for(&self.level, s).unwrap_or(0);
            let x = -0.75 + (slot as f32 + 0.5) * 1.5 / self.level.slots as f32;
            let (center, size) = gpu.layout();
            let end = [
                ((x - center[0]) / size[0] + 1.) / 2.,
                (1. - (-0.80 - center[1]) / size[1]) / 2.,
            ];
            self.animation = Some(Animation {
                thread: Thread::new(s.position, end, 12),
                color: self.level.palette[s.color as usize],
                elapsed: 0.,
                start: s.position,
                end,
            });
            self.history.push(self.state.clone());
            let _ = self.state.take(&self.level, i);
            if self.state.won() && !self.custom {
                self.progress.unlocked = self
                    .progress
                    .unlocked
                    .max((self.progress.current + 2).min(LEVEL_COUNT));
                self.persist();
            }
            self.title();
        }
    }
}

struct App {
    game: Game,
    last_frame: Option<std::time::Instant>,
}
impl ApplicationHandler for App {
    fn resumed(&mut self, event_loop: &ActiveEventLoop) {
        if self.game.gpu.is_some() {
            return;
        }
        let attrs = Window::default_attributes().with_title("ThreadBloom");
        let window = Arc::new(event_loop.create_window(attrs).expect("window"));
        self.game.gpu = Some(pollster::block_on(Gpu::new(window)));
        self.game.title();
    }
    fn suspended(&mut self, _: &ActiveEventLoop) {
        self.game.gpu = None;
        self.last_frame = None;
    }
    fn window_event(&mut self, event_loop: &ActiveEventLoop, _: WindowId, event: WindowEvent) {
        match event {
            WindowEvent::CloseRequested => event_loop.exit(),
            WindowEvent::Resized(s) => {
                if let Some(gpu) = &mut self.game.gpu {
                    gpu.resize(s.width, s.height);
                    gpu.window.request_redraw();
                }
            }
            WindowEvent::CursorMoved { position, .. } => self.game.cursor = position,
            WindowEvent::MouseInput {
                state: ElementState::Pressed,
                button: MouseButton::Left,
                ..
            } => self.game.click(self.game.cursor),
            WindowEvent::Touch(t) if t.phase == TouchPhase::Started => self.game.click(t.location),
            WindowEvent::KeyboardInput { event, .. }
                if event.state == ElementState::Pressed && !event.repeat =>
            {
                match event.physical_key {
                    PhysicalKey::Code(KeyCode::Enter) if self.game.tutorial.is_some() => {
                        self.game.advance_tutorial()
                    }
                    _ if self.game.tutorial.is_some() => {}
                    PhysicalKey::Code(KeyCode::KeyR) => {
                        self.game.reset();
                    }
                    PhysicalKey::Code(KeyCode::KeyZ) => self.game.undo(),
                    PhysicalKey::Code(KeyCode::KeyM) => {
                        self.game.menu = !self.game.menu;
                        self.game.title();
                    }
                    PhysicalKey::Code(KeyCode::KeyL) => {
                        self.game.russian = !self.game.russian;
                        self.game.progress.russian = self.game.russian;
                        self.game.persist();
                        self.game.title();
                    }
                    _ => {}
                }
            }
            WindowEvent::RedrawRequested => {
                if self
                    .game
                    .gpu
                    .as_ref()
                    .is_some_and(|gpu| gpu.lost.load(Ordering::Acquire))
                {
                    if let Some(old) = self.game.gpu.take() {
                        let window = old.window.clone();
                        drop(old);
                        self.game.gpu = Some(pollster::block_on(Gpu::new(window)));
                    }
                }
                let now = std::time::Instant::now();
                let dt = self
                    .last_frame
                    .replace(now)
                    .map_or(1. / 60., |last| (now - last).as_secs_f32().min(0.05));
                if let Some(animation) = &mut self.game.animation {
                    animation.elapsed += dt;
                    let t = (animation.elapsed / 0.6).min(1.);
                    let (start, end) = (animation.start, animation.end);
                    let moving = [
                        start[0] + (end[0] - start[0]) * t,
                        start[1] + (end[1] - start[1]) * t,
                    ];
                    animation.thread.step(start, moving, dt);
                    if t >= 1. {
                        self.game.animation = None;
                    }
                }
                if self.game.animation.is_none() {
                    self.last_frame = None;
                }
                if let Some(gpu) = &mut self.game.gpu {
                    let loose = self.game.animation.as_ref().map(|a| (&a.thread, a.color));
                    gpu.render(
                        &self.game.level,
                        &self.game.state,
                        loose,
                        self.game.russian,
                        self.game.menu.then_some(&self.game.progress),
                        self.game.tutorial,
                    );
                    if loose.is_some() {
                        gpu.window.request_redraw();
                    }
                }
            }
            _ => {}
        }
    }
}
#[cfg(target_os = "android")]
pub fn run(android_app: android_activity::AndroidApp) {
    use winit::platform::android::EventLoopBuilderExtAndroid;
    let directory = android_app.internal_data_path();
    let event_loop = EventLoop::builder()
        .with_android_app(android_app)
        .build()
        .expect("event loop");
    let mut app = App {
        game: Game::new(directory),
        last_frame: None,
    };
    event_loop.run_app(&mut app).expect("event loop");
}
