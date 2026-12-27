//! Mobile GPU rendering, instanced embroidery and interface geometry.
use crate::{
    board::Board,
    font,
    play::{self, Animation, Phase},
    progress, spool,
};
use android_activity::{ndk::native_window::NativeWindow, AndroidAppWaker};
use std::sync::{
    atomic::{AtomicBool, Ordering},
    Arc,
};
use thread_core::{Level, State, LEVEL_COUNT};
use wgpu::rwh::{
    AndroidNdkWindowHandle, DisplayHandle, HandleError, HasDisplayHandle, HasWindowHandle,
    WindowHandle,
};

struct AndroidWindow(NativeWindow);
impl HasWindowHandle for AndroidWindow {
    fn window_handle(&self) -> Result<WindowHandle<'_>, HandleError> {
        let handle = AndroidNdkWindowHandle::new(self.0.ptr().cast());
        // The acquired NativeWindow owns this pointer for the handle's lifetime.
        Ok(unsafe { WindowHandle::borrow_raw(handle.into()) })
    }
}
impl HasDisplayHandle for AndroidWindow {
    fn display_handle(&self) -> Result<DisplayHandle<'_>, HandleError> {
        Ok(DisplayHandle::android())
    }
}

#[repr(C)]
#[derive(Clone, Copy, bytemuck::Pod, bytemuck::Zeroable)]
pub(crate) struct Instance {
    position: [f32; 2],
    color: [f32; 4],
    shape: [f32; 4],
}
pub(crate) struct Scene<'a> {
    pub(crate) level: &'a Level,
    pub(crate) state: &'a State,
    pub(crate) animations: &'a [Option<Animation>],
    pub(crate) falls: &'a [f32],
    pub(crate) retired: &'a [play::Retired],
    pub(crate) russian: bool,
    pub(crate) screen: play::Screen,
    pub(crate) progress: &'a progress::Progress,
    pub(crate) menu_page: usize,
    pub(crate) feedback: Option<play::Feedback>,
    pub(crate) transition: f32,
    pub(crate) completion: Option<bool>,
    pub(crate) celebration: Option<f32>,
}
pub(crate) struct Gpu {
    pub(crate) window: Option<NativeWindow>,
    pub(crate) dirty: Arc<AtomicBool>,
    pub(crate) wake: AndroidAppWaker,
    surface: Option<wgpu::Surface<'static>>,
    instance: wgpu::Instance,
    adapter: wgpu::Adapter,
    device: wgpu::Device,
    queue: wgpu::Queue,
    pub(crate) config: wgpu::SurfaceConfiguration,
    pipeline: wgpu::RenderPipeline,
    font_bindings: wgpu::BindGroup,
    instances: wgpu::Buffer,
    capacity: usize,
    // Per-frame instance scratch buffers reused across frames to avoid
    // per-frame reallocation on mobile GPUs. Cleared and refilled each frame.
    frame_instances: Vec<Instance>,
    spool_scratch: Vec<Instance>,
    marker_level: usize,
    marker_removed: Vec<bool>,
    marker_cache: Arc<Vec<Option<play::BottomMarker>>>,
    pub(crate) quality: play::Quality,
    spools: spool::Spools,
    board: Board,
    pub(crate) lost: Arc<AtomicBool>,
}
impl Gpu {
    fn backdrop(instances: &mut Vec<Instance>, theme: &str, aspect: f32) {
        let (base, accent, motif) = match theme {
            "lavender" => ([0.79, 0.76, 0.92, 1.], [0.48, 0.42, 0.71, 0.34], 13.),
            "lagoon" => ([0.70, 0.88, 0.91, 1.], [0.32, 0.63, 0.71, 0.36], 14.),
            "dawn" => ([0.94, 0.80, 0.82, 1.], [0.78, 0.38, 0.49, 0.38], 12.),
            _ => ([0.78, 0.90, 0.77, 1.], [0.46, 0.64, 0.39, 0.38], 15.),
        };
        instances.push(Instance {
            position: [0., 0.],
            color: base,
            shape: [9., 1., 1., 0.],
        });
        // Keep motifs in the margins and use screen-space dimensions on every device.
        for i in 0..14 {
            let side = if i % 2 == 0 { -1. } else { 1. };
            let y = -0.94 + i as f32 * 0.145;
            let r = 0.030 + (i % 3) as f32 * 0.008;
            instances.push(Instance {
                position: [side * (0.95 - (i % 3) as f32 * 0.015), y],
                color: accent,
                shape: [motif, r / aspect, r, 0.],
            });
            if motif == 12. {
                instances.push(Instance {
                    position: [side * (0.95 - r * 0.85 / aspect), y + r * 0.7],
                    color: [0.44, 0.62, 0.46, 0.36],
                    shape: [13., r * 0.56 / aspect, r * 0.56, 0.],
                });
            }
        }
    }

    pub(crate) async fn new(window: NativeWindow, wake: AndroidAppWaker) -> Self {
        let (width, height) = (window.width().max(1) as u32, window.height().max(1) as u32);
        let instance = wgpu::Instance::new(&wgpu::InstanceDescriptor {
            backends: wgpu::Backends::VULKAN | wgpu::Backends::GL,
            ..Default::default()
        });
        let surface = instance
            .create_surface(AndroidWindow(window.clone()))
            .expect("surface");
        let adapter = instance
            .request_adapter(&wgpu::RequestAdapterOptions {
                power_preference: wgpu::PowerPreference::LowPower,
                compatible_surface: Some(&surface),
                ..Default::default()
            })
            .await
            .expect("GPU adapter");
        let (device, queue) = adapter
            .request_device(
                &wgpu::DeviceDescriptor {
                    label: Some("ThreadBloom"),
                    // Vertex-only instance data needs neither storage nor compute.
                    // GLES 3 devices can expose just 16 KiB for uniform bindings.
                    required_limits: wgpu::Limits::downlevel_webgl2_defaults()
                        .using_resolution(adapter.limits())
                        .using_alignment(adapter.limits()),
                    ..Default::default()
                },
                None,
            )
            .await
            .expect("GPU device");
        let lost = Arc::new(AtomicBool::new(false));
        let lost_signal = lost.clone();
        let dirty = Arc::new(AtomicBool::new(true));
        let wake_signal = wake.clone();
        let dirty_signal = dirty.clone();
        device.set_device_lost_callback(move |reason, message| {
            if reason == wgpu::DeviceLostReason::Unknown {
                eprintln!("GPU device lost: {message}");
                lost_signal.store(true, Ordering::Release);
                dirty_signal.store(true, Ordering::Release);
                wake_signal.wake();
            }
        });
        let config = surface
            .get_default_config(&adapter, width, height)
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
        let atlas = device.create_texture(&wgpu::TextureDescriptor {
            label: Some("Noto Sans UI atlas"),
            size: wgpu::Extent3d {
                width: font::WIDTH,
                height: font::HEIGHT,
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
            atlas.as_image_copy(),
            font::ATLAS,
            wgpu::TexelCopyBufferLayout {
                offset: 0,
                bytes_per_row: Some(font::WIDTH),
                rows_per_image: Some(font::HEIGHT),
            },
            wgpu::Extent3d {
                width: font::WIDTH,
                height: font::HEIGHT,
                depth_or_array_layers: 1,
            },
        );
        let sampler = device.create_sampler(&wgpu::SamplerDescriptor {
            mag_filter: wgpu::FilterMode::Linear,
            min_filter: wgpu::FilterMode::Linear,
            ..Default::default()
        });
        let font_bindings = device.create_bind_group(&wgpu::BindGroupDescriptor {
            label: Some("UI font"),
            layout: &pipeline.get_bind_group_layout(0),
            entries: &[
                wgpu::BindGroupEntry {
                    binding: 0,
                    resource: wgpu::BindingResource::TextureView(
                        &atlas.create_view(&Default::default()),
                    ),
                },
                wgpu::BindGroupEntry {
                    binding: 1,
                    resource: wgpu::BindingResource::Sampler(&sampler),
                },
            ],
        });
        let spools = spool::Spools::new(&device, &config);
        let board = Board::new(&device, config.format);
        let capacity = 1024;
        let instances = Self::instance_buffer(&device, capacity);
        Self {
            window: Some(window),
            dirty,
            wake,
            surface: Some(surface),
            instance,
            adapter,
            device,
            queue,
            config,
            pipeline,
            font_bindings,
            instances,
            capacity,
            frame_instances: Vec::with_capacity(capacity),
            spool_scratch: Vec::with_capacity(128),
            marker_level: 0,
            marker_removed: Vec::new(),
            marker_cache: Arc::new(Vec::new()),
            quality: play::Quality::default(),
            spools,
            board,
            lost,
        }
    }
    pub(crate) fn request_redraw(&self) {
        self.dirty.store(true, Ordering::Release);
        self.wake.wake();
    }
    fn instance_buffer(device: &wgpu::Device, capacity: usize) -> wgpu::Buffer {
        device.create_buffer(&wgpu::BufferDescriptor {
            label: Some("Instances"),
            size: (capacity * std::mem::size_of::<Instance>()) as u64,
            usage: wgpu::BufferUsages::VERTEX | wgpu::BufferUsages::COPY_DST,
            mapped_at_creation: false,
        })
    }
    /// Release the Android window before TerminateWindow returns. Keep device
    /// resources across Activity recreation to avoid repeated driver startup.
    pub(crate) fn detach(&mut self) {
        self.surface = None;
        self.window = None;
    }

    pub(crate) fn attach(&mut self, window: NativeWindow) -> bool {
        let Ok(surface) = self.instance.create_surface(AndroidWindow(window.clone())) else {
            return false;
        };
        let caps = surface.get_capabilities(&self.adapter);
        if !caps.formats.contains(&self.config.format) {
            return false;
        }
        let width = window.width().max(1) as u32;
        let height = window.height().max(1) as u32;
        let Some(mut config) = surface.get_default_config(&self.adapter, width, height) else {
            return false;
        };
        config.format = self.config.format;
        surface.configure(&self.device, &config);
        if width != self.config.width || height != self.config.height {
            self.spools.depth = spool::Spools::depth(&self.device, width, height);
        }
        self.config = config;
        self.window = Some(window);
        self.surface = Some(surface);
        self.request_redraw();
        true
    }

    pub(crate) fn resize(&mut self, w: u32, h: u32) {
        if w == 0 || h == 0 || (w == self.config.width && h == self.config.height) {
            return;
        }
        let Some(surface) = &self.surface else { return };
        self.config.width = w;
        self.config.height = h;
        surface.configure(&self.device, &self.config);
        self.spools.depth = spool::Spools::depth(&self.device, w, h);
    }
    pub(crate) fn layout(&self) -> ([f32; 2], [f32; 2]) {
        play::layout(self.config.width as f32 / self.config.height as f32)
    }
    fn point(&self, p: [f32; 2]) -> [f32; 2] {
        let (c, s) = self.layout();
        [
            c[0] + (p[0] * 2. - 1.) * s[0],
            c[1] + (1. - p[1] * 2.) * s[1],
        ]
    }
    /// Draw centered, antialiased glyphs at a physical scale.
    fn label(
        &self,
        instances: &mut Vec<Instance>,
        text: &str,
        center: [f32; 2],
        height: f32,
        aspect: f32,
    ) {
        let unit = 2. * height / 48.;
        let width: f32 = text.chars().map(font::advance).sum::<f32>() * unit / aspect;
        let mut x = center[0] - width * 0.5;
        for ch in text.chars() {
            if ch != ' ' {
                instances.push(Instance {
                    position: [x + 17. * unit / aspect, center[1]],
                    color: [0.105, 0.075, 0.085, 1.],
                    shape: [
                        11.,
                        height * 40. / 48. / aspect,
                        height,
                        font::index(ch) as f32,
                    ],
                });
            }
            x += font::advance(ch) * unit / aspect;
        }
    }

    fn panel_button(
        &self,
        instances: &mut Vec<Instance>,
        center: [f32; 2],
        label: &str,
        primary: bool,
        aspect: f32,
    ) {
        let color = if primary {
            [0.78, 0.63, 0.66, 1.]
        } else {
            [0.93, 0.85, 0.82, 1.]
        };
        instances.push(Instance {
            position: [center[0], center[1] - 0.012],
            color: [0.39, 0.25, 0.28, 0.18],
            shape: [6., 0.73, 0.105, 0.],
        });
        instances.push(Instance {
            position: center,
            color,
            shape: [6., 0.72, 0.098, 0.],
        });
        self.label(
            instances,
            label,
            center,
            0.050_f32.min(aspect * 0.16),
            aspect,
        );
    }

    pub(crate) fn render(&mut self, scene: Scene<'_>) {
        let Scene {
            level,
            state,
            animations,
            falls,
            retired,
            russian,
            screen,
            progress,
            menu_page,
            feedback,
            transition,
            completion,
            celebration,
        } = scene;
        let mut instances = std::mem::take(&mut self.frame_instances);
        instances.clear();
        let (center, size) = self.layout();
        Self::backdrop(
            &mut instances,
            &level.theme,
            self.config.width as f32 / self.config.height as f32,
        );
        // A thin fabric edge and diffuse shadow, not a heavy wooden frame.
        instances.push(Instance {
            position: [center[0], center[1] - 0.012],
            color: [0.55, 0.48, 0.44, 0.12],
            shape: [6., size[0] * 1.025, size[1] * 1.025, 0.],
        });
        instances.push(Instance {
            position: center,
            color: [0.89, 0.86, 0.82, 1.],
            shape: [0., size[0], size[1], 0.],
        });
        let radius = size[0] * level.cell_size;
        let aspect = self.config.width as f32 / self.config.height as f32;
        // A column is ordered top to bottom. Only the column whose lowest
        // pixel was consumed interpolates from its old height.
        let level_key = level.stitches.as_ptr() as usize;
        if self.marker_level != level_key || self.marker_removed != state.removed {
            self.marker_level = level_key;
            self.marker_removed.clone_from(&state.removed);
            self.marker_cache = Arc::new(if level.side() > 64 {
                let mut markers = vec![None; level.stitches.len()];
                for col in &state.stacks {
                    if let Some(&i) = col.last() {
                        if !state.exposed(level, i) {
                            markers[i] = Some(play::BottomMarker::Blocked);
                        }
                    }
                }
                markers
            } else {
                play::bottom_markers(level, state)
            });
        }
        let bottom_markers = Arc::clone(&self.marker_cache);
        let gates: Vec<_> = level
            .obstacles
            .iter()
            .filter(|o| !state.obstacle_open(level, o))
            .collect();
        let board_index = if level.side() > 64 {
            let index = instances.len() as u32;
            instances.push(Instance {
                position: center,
                color: [1.; 4],
                shape: [0., size[0], size[1], level.side() as f32],
            });
            self.board.update(
                &self.queue,
                crate::board::BoardScene {
                    level,
                    state,
                    markers: &bottom_markers,
                    falls,
                    animations,
                    original: completion.is_some() && state.won(),
                },
            );
            Some(index)
        } else {
            self.board.invalidate();
            None
        };
        if board_index.is_some() {
            // Dense boards are drawn in one textured quad below.
        } else if completion.is_some() && state.won() {
            // The result shows the original artwork after all threads are wound.
            for stitch in &level.stitches {
                instances.push(Instance {
                    position: self.point(stitch.position),
                    color: rgb(level.palette[stitch.color as usize]),
                    shape: [1., radius, radius * aspect, stitch.color as f32],
                });
            }
        } else {
            for (x, col) in state.stacks.iter().enumerate() {
                let fall = falls.get(x).copied().unwrap_or(0.);
                for (height, &i) in col.iter().rev().enumerate() {
                    let stitch = &level.stitches[i];
                    let pos = self.point([
                        (x as f32 + 0.5) * level.cell_size,
                        1. - (height as f32 + 0.5 + fall) * level.cell_size,
                    ]);
                    let mut color = rgb(level.palette[stitch.color as usize]);
                    let marker = bottom_markers[i];
                    let locked = gates.iter().any(|o| o.covers(stitch.position))
                        || marker == Some(play::BottomMarker::Blocked);
                    if locked {
                        for c in &mut color[..3] {
                            *c = *c * 0.80 + 0.12;
                        }
                    }
                    let r = match animations
                        .iter()
                        .flatten()
                        .find(|a| matches!(a.phase, Phase::Wind(j, _) if j == i))
                    {
                        Some(Animation {
                            phase: Phase::Wind(j, _),
                            t,
                            ..
                        }) if *j == i => radius * (1. - t * t),
                        _ => radius,
                    };
                    instances.push(Instance {
                        position: pos,
                        color,
                        shape: [1., r, r * aspect, stitch.color as f32],
                    });
                }
            }
        }
        if transition > 0. {
            instances.push(Instance {
                position: center,
                color: [0.96, 0.945, 0.925, (transition / 0.65).clamp(0., 1.) * 0.72],
                shape: [5., size[0], size[1], 0.],
            });
        }
        let lost = animations.iter().all(Option::is_none) && state.lost(level);
        let modal = screen != play::Screen::Playing || completion.is_some() || lost;
        self.spool_scratch.clear();
        let [dx, dy] = play::cell(level);
        let scale = play::spool_scale(level, aspect);
        for i in 0..level.rack.len() {
            let queued = level.rack_count(i) > 1;
            if queued && state.extracted[i] >= level.rack_count(i) {
                continue;
            }
            let position = play::rack(level, i);
            let unlocked = state.unlocked(level, i);
            instances.push(Instance {
                position,
                color: if let Some(f) = feedback.filter(|f| f.cell == i) {
                    match f.reason {
                        play::Rejection::Locked => [0.95, 0.82, 0.82, 1.],
                        play::Rejection::Full => [0.97, 0.73, 0.72, 1.],
                    }
                } else if unlocked {
                    [0.89, 0.85, 0.82, 1.]
                } else {
                    [0.935, 0.915, 0.89, 1.]
                },
                shape: [6., dx * 0.465, dy * 0.45, 0.],
            });
            if queued {
                instances.push(Instance {
                    position: [position[0], position[1] - dy * 0.20],
                    color: [0.80, 0.74, 0.70, 1.],
                    shape: [10., scale * 1.02 / aspect, scale * 0.43, 0.],
                });
            }
            let Some(id) = level.rack_color(i, state.extracted[i]) else {
                continue;
            };
            let remaining = (level.rack_count(i) - state.extracted[i]).to_string();
            if level.rack_count(i) > 1 {
                let height = (dy * 0.040).min(dx * aspect * 0.045);
                self.label(
                    &mut instances,
                    &remaining,
                    [position[0] + dx * 0.30, position[1] + dy * 0.28],
                    height,
                    aspect,
                );
            }
            instances.push(Instance {
                position: [
                    position[0] + scale * 0.08 / aspect,
                    position[1] - scale * 0.72,
                ],
                color: [0.45, 0.35, 0.30, 0.22],
                shape: [2., scale * 1.12 / aspect, scale * 0.55, 0.],
            });
            let mut color = rgb(level.palette[id as usize]);
            if !unlocked {
                for channel in &mut color[..3] {
                    *channel = *channel * 0.82 + 0.08;
                }
            }
            self.spool_scratch.push(Instance {
                position,
                color,
                shape: play::spool_shape(id, scale, aspect, 0.55),
            });
        }
        for (i, spool) in state.slots.iter().enumerate() {
            let mut position = play::slot(level, i);
            instances.push(Instance {
                position,
                color: [0.88, 0.835, 0.80, 1.],
                shape: [7., scale * 1.05 / aspect, scale * 1.02, 0.],
            });
            instances.push(Instance {
                position,
                color: [0.965, 0.945, 0.92, 1.],
                shape: [7., scale * 0.98 / aspect, scale * 0.95, 0.],
            });
            let Some(spool) = spool else { continue };
            let mut fill = spool.used as f32;
            let mut turn = spool.used as f32 * 0.5;
            let h = scale;
            if let Some(a) = animations.get(i).and_then(Option::as_ref) {
                match a.phase {
                    Phase::Flight(from) => {
                        let start = play::rack(level, from);
                        // Ease into the arc and settle gently into the slot.
                        let t = a.t * a.t * a.t * (10. + a.t * (6. * a.t - 15.));
                        for j in 0..2 {
                            position[j] = start[j] + (position[j] - start[j]) * t
                        }
                        position[1] += 0.18 * t * (1. - t);
                        turn += (std::f32::consts::PI * t).sin() * 0.20;
                    }
                    Phase::Wind(..) => {
                        fill += a.t;
                        turn += a.t * 0.5;
                    }
                    Phase::Waiting => {}
                }
            }
            let color = rgb(level.palette[spool.color as usize]);
            let mut shape = play::spool_shape(
                spool.color,
                h,
                aspect,
                0.55 + 0.45 * fill / spool.capacity as f32,
            );
            shape[0] += turn;
            self.spool_scratch.push(Instance {
                position,
                color,
                shape,
            });
        }
        for r in retired {
            let t = r.t * r.t * (3. - 2. * r.t);
            let mut position = play::slot(level, r.slot);
            position[1] += 0.14 * t;
            let mut color = rgb(level.palette[r.spool.color as usize]);
            color[3] = 1. - t;
            self.spool_scratch.push(Instance {
                position,
                color,
                shape: play::spool_shape(r.spool.color, scale, aspect, 1.),
            });
        }
        if modal {
            self.spool_scratch.clear()
        }
        for animation in animations.iter().flatten() {
            if let Animation {
                phase: Phase::Wind(i, thread),
                t,
                ..
            } = animation
            {
                let color = level.palette[level.stitches[*i].color as usize];
                let count = thread.particles.len() - 1;
                let curve = |particle: &thread_core::Particle, index: usize| {
                    let u = index as f32 / count as f32;
                    let bow = (std::f32::consts::PI * u).sin();
                    [
                        particle.position[0] / aspect,
                        particle.position[1] - 0.023 * bow,
                    ]
                };
                for (index, pair) in thread.particles.windows(2).enumerate() {
                    let a = curve(&pair[0], index);
                    let b = curve(&pair[1], index + 1);
                    let dx = (b[0] - a[0]) * aspect;
                    let dy = b[1] - a[1];
                    let len = (dx * dx + dy * dy).sqrt();
                    let angle = dy.atan2(dx);
                    if len > 0.0001 {
                        instances.push(Instance {
                            position: [(a[0] + b[0]) / 2., (a[1] + b[1]) / 2.],
                            color: {
                                let mut c = rgb(color);
                                c[3] = (t / 0.14).min((1. - t) / 0.12).clamp(0., 1.);
                                c
                            },
                            shape: [4., len * 0.5 + 0.0015, aspect, angle],
                        });
                    }
                }
            }
        }
        use play::{MenuAction, Screen};
        if screen != Screen::Playing {
            Self::backdrop(&mut instances, "dawn", aspect);
            match screen {
                Screen::Home => {
                    // A woven flower emblem anchors the title screen.
                    instances.push(Instance {
                        position: [0., 0.61],
                        color: [0.75, 0.43, 0.52, 1.],
                        shape: [16., 0.21 / aspect, 0.21, 0.],
                    });
                    self.label(
                        &mut instances,
                        "ThreadBloom",
                        [0., 0.32],
                        0.085_f32.min(aspect * 0.20),
                        aspect,
                    );
                }
                Screen::Pause => self.label(
                    &mut instances,
                    if russian { "Меню" } else { "Menu" },
                    [0., 0.77],
                    0.07_f32.min(aspect * 0.19),
                    aspect,
                ),
                Screen::Settings => self.label(
                    &mut instances,
                    if russian {
                        "Настройки"
                    } else {
                        "Settings"
                    },
                    [0., 0.67],
                    0.07_f32.min(aspect * 0.19),
                    aspect,
                ),
                Screen::Levels => self.label(
                    &mut instances,
                    if russian { "Уровни" } else { "Levels" },
                    [0., 0.79],
                    0.065_f32.min(aspect * 0.19),
                    aspect,
                ),
                Screen::Playing => unreachable!(),
            }
            for &(y, action) in play::menu_buttons(screen) {
                let primary = action == MenuAction::Continue
                    || (action == MenuAction::Russian && russian)
                    || (action == MenuAction::English && !russian);
                self.panel_button(
                    &mut instances,
                    [0., y],
                    play::action_label(action, russian),
                    primary,
                    aspect,
                );
            }
            if screen == Screen::Levels {
                for i in menu_page * play::MENU_PAGE_SIZE
                    ..((menu_page + 1) * play::MENU_PAGE_SIZE).min(LEVEL_COUNT)
                {
                    let [x, y] = play::menu_cell(i % play::MENU_PAGE_SIZE);
                    let unlocked = i < progress.unlocked;
                    instances.push(Instance {
                        position: [x, y],
                        color: if unlocked {
                            [0.93, 0.84, 0.82, 1.]
                        } else {
                            [0.91, 0.86, 0.85, 1.]
                        },
                        shape: [6., 0.43, 0.15, 0.],
                    });
                    let r = 0.085_f32.min(0.22 * aspect);
                    for (j, &c) in previews()[i].colors.iter().enumerate() {
                        let mut color = rgb(c);
                        if !unlocked {
                            for ch in &mut color[..3] {
                                *ch = *ch * 0.55 + 0.22;
                            }
                        }
                        instances.push(Instance {
                            position: [
                                x + ((j % 8) as f32 - 3.5) * r / (4. * aspect),
                                y + 0.035 - ((j / 8) as f32 - 3.5) * r / 4.,
                            ],
                            color,
                            shape: [1., r / (8. * aspect), r / 8., 0.],
                        });
                    }
                    let names = if russian {
                        [
                            "Цветок",
                            "Лист",
                            "Звезда",
                            "Бабочка",
                            "Гавань",
                            "Фонарь",
                            "Кои",
                            "Сад",
                            "Луна",
                            "Гриб",
                            "Рыба",
                            "Орхидея",
                        ]
                    } else {
                        [
                            "Bloom",
                            "Leaf",
                            "Star",
                            "Butterfly",
                            "Harbor",
                            "Lantern",
                            "Koi",
                            "Garden",
                            "Moon",
                            "Mushroom",
                            "Sailfish",
                            "Orchid",
                        ]
                    };
                    self.label(
                        &mut instances,
                        names[i],
                        [x, y - 0.095],
                        0.027_f32.min(aspect * 0.07),
                        aspect,
                    );
                }
                for (x, label, enabled) in [
                    (-0.76, "<", menu_page > 0),
                    (
                        0.76,
                        ">",
                        (menu_page + 1) * play::MENU_PAGE_SIZE < LEVEL_COUNT,
                    ),
                ] {
                    if enabled {
                        instances.push(Instance {
                            position: [x, -0.79],
                            color: [0.93, 0.84, 0.82, 1.],
                            shape: [6., 0.18, 0.075, 0.],
                        });
                        self.label(&mut instances, label, [x, -0.79], 0.045, aspect);
                    }
                }
                instances.push(Instance {
                    position: [0., -0.79],
                    color: [0.93, 0.84, 0.82, 1.],
                    shape: [6., 0.43, 0.075, 0.],
                });
                self.label(
                    &mut instances,
                    if russian { "Назад" } else { "Back" },
                    [0., -0.79],
                    0.040,
                    aspect,
                );
            }
        }
        if let Some(has_next) = completion
            .or(lost.then_some(false))
            .filter(|_| screen == Screen::Playing)
        {
            instances.push(Instance {
                position: [0., -0.57],
                color: [0.94, 0.86, 0.88, 1.],
                shape: [5., 1., 0.43, 0.],
            });
            let primary = if lost {
                MenuAction::Undo
            } else if has_next {
                MenuAction::Continue
            } else {
                MenuAction::Levels
            };
            self.panel_button(
                &mut instances,
                [0., -0.49],
                if !lost && has_next {
                    if russian {
                        "Далее"
                    } else {
                        "Next"
                    }
                } else {
                    play::action_label(primary, russian)
                },
                true,
                aspect,
            );
            self.panel_button(
                &mut instances,
                [0., -0.77],
                play::action_label(MenuAction::Reset, russian),
                false,
                aspect,
            );
        }
        if let Some(t) = celebration {
            for i in 0..28 {
                let angle = i as f32 * 2.399963;
                let distance = 0.12 + t * (0.32 + (i % 5) as f32 * 0.045);
                let r = 0.012 * (1. - t);
                instances.push(Instance {
                    position: [
                        center[0] + angle.cos() * distance / aspect,
                        center[1] + angle.sin() * distance - 0.12 * t * t,
                    ],
                    color: [0.95, 0.66 + (i % 3) as f32 * 0.09, 0.30, 1. - t],
                    shape: [2., r / aspect, r, 0.],
                });
            }
        }
        if screen == Screen::Playing && completion.is_none() && !lost {
            let x = 0.76;
            instances.push(Instance {
                position: [x, 0.914],
                color: [0.91, 0.81, 0.79, 1.],
                shape: [6., 0.145, 0.050, 0.],
            });
            for y in [0.898, 0.914, 0.930] {
                instances.push(Instance {
                    position: [x, y],
                    color: [0.30, 0.24, 0.22, 1.],
                    shape: [6., 0.068, 0.003, 0.],
                });
            }
        }
        let spool_start = instances.len() as u32;
        instances.append(&mut self.spool_scratch);
        let Some(surface) = &self.surface else {
            std::mem::swap(&mut instances, &mut self.frame_instances);
            return;
        };
        let frame = match surface.get_current_texture() {
            Ok(f) => f,
            Err(wgpu::SurfaceError::Lost | wgpu::SurfaceError::Outdated) => {
                std::mem::swap(&mut instances, &mut self.frame_instances);
                surface.configure(&self.device, &self.config);
                self.request_redraw();
                return;
            }
            Err(error) => {
                std::mem::swap(&mut instances, &mut self.frame_instances);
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
            pass.set_bind_group(0, &self.font_bindings, &[]);
            pass.set_vertex_buffer(0, self.instances.slice(..));
            if let Some(index) = board_index {
                pass.draw(0..6, 0..index);
                pass.set_pipeline(&self.board.pipeline);
                pass.set_bind_group(0, &self.board.bindings, &[]);
                pass.draw(0..6, index..index + 1);
                pass.set_pipeline(&self.pipeline);
                pass.set_bind_group(0, &self.font_bindings, &[]);
                pass.draw(0..6, index + 1..spool_start);
            } else {
                pass.draw(0..6, 0..spool_start);
            }
        }
        if spool_start < instances.len() as u32 {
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
                        store: wgpu::StoreOp::Discard,
                    }),
                    stencil_ops: None,
                }),
                timestamp_writes: None,
                occlusion_query_set: None,
            });
            pass.set_pipeline(&self.spools.pipeline);
            pass.set_vertex_buffer(0, self.spools.mesh.slice(..));
            pass.set_vertex_buffer(1, self.instances.slice(..));
            let range = if self.quality.reduced {
                &self.spools.reduced
            } else {
                &self.spools.detailed
            };
            pass.draw(range.clone(), spool_start..instances.len() as u32);
        }
        self.queue.submit(Some(encoder.finish()));
        frame.present();
        // Keep the grown buffer for the next frame instead of freeing it.
        std::mem::swap(&mut instances, &mut self.frame_instances);
    }
}
#[derive(serde::Deserialize)]
struct Preview {
    colors: Vec<u32>,
}
fn previews() -> &'static [Preview] {
    static PREVIEWS: std::sync::OnceLock<Vec<Preview>> = std::sync::OnceLock::new();
    PREVIEWS.get_or_init(|| {
        serde_json::from_str(include_str!("../../../assets/level-previews.json"))
            .expect("bundled level previews")
    })
}

// Original 5x7 interface glyphs.
pub(crate) fn rgb(c: u32) -> [f32; 4] {
    let channel = |value: u32| {
        let v = (value & 255) as f32 / 255.;
        v * v
    };
    [channel(c >> 16), channel(c >> 8), channel(c), 1.]
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Guards the wgpu instance layout
    /// `vertex_attr_array![0 => Float32x2, 1 => Float32x4, 2 => Float32x4]`:
    /// f32x2 + two f32x4 must remain 40 bytes, 4-byte aligned.
    #[test]
    fn instance_stride_matches_wgpu_layout() {
        assert_eq!(std::mem::size_of::<Instance>(), 40);
        assert_eq!(std::mem::align_of::<Instance>(), 4);
    }

    #[test]
    fn rgb_applies_gamma_and_opaque_alpha() {
        assert_eq!(rgb(0x00_00_00), [0., 0., 0., 1.]);
        assert_eq!(rgb(0xFF_FF_FF), [1., 1., 1., 1.]);
        let v = 128. / 255.;
        assert_eq!(rgb(0x80_80_80), [v * v, v * v, v * v, 1.]);
    }
}
