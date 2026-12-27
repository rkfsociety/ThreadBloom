//! Mobile GPU rendering, instanced embroidery and interface geometry.
use crate::{
    board::Board,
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
    pub(crate) russian: bool,
    pub(crate) menu: Option<(&'a progress::Progress, usize)>,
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
                            color: [0.92, 0.85, 0.70, 1.],
                            shape: [5., pixel / aspect, pixel, 0.],
                        });
                    }
                }
            }
        }
    }
    pub(crate) fn render(&mut self, scene: Scene<'_>) {
        let Scene {
            level,
            state,
            animations,
            falls,
            russian,
            menu,
            feedback,
            transition,
            completion,
            celebration,
        } = scene;
        let mut instances = std::mem::take(&mut self.frame_instances);
        instances.clear();
        let (center, size) = self.layout();
        instances.push(Instance {
            position: [0., 0.],
            color: match level.theme.as_str() {
                "dawn" => [0.69, 0.43, 0.46, 1.],
                "lavender" => [0.49, 0.45, 0.68, 1.],
                "meadow" => [0.43, 0.65, 0.49, 1.],
                _ => [0.42, 0.63, 0.65, 1.],
            },
            shape: [9., 1., 1., 0.],
        });
        instances.push(Instance {
            position: center,
            color: [0.64, 0.36, 0.16, 1.],
            shape: [8., size[0] * 1.045, size[1] * 1.045, 0.],
        });
        instances.push(Instance {
            position: center,
            color: [0.025, 0.045, 0.052, 1.],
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
                            *c *= 0.42;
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
                    if locked {
                        instances.push(Instance {
                            position: pos,
                            color: [0.53, 0.59, 1., 0.75],
                            shape: [3., r, r * aspect * 0.18, 0.],
                        });
                    }
                    // A solid underline survives small screens: gold identifies a
                    // prerequisite, pale teal identifies a currently windable pixel.
                    if let Some(marker) = marker {
                        let color = match marker {
                            play::BottomMarker::Key => [1.0, 0.77, 0.26, 1.0],
                            play::BottomMarker::Available => [0.68, 0.93, 0.86, 1.0],
                            play::BottomMarker::Blocked => [0.60, 0.65, 1.0, 1.0],
                        };
                        instances.push(Instance {
                            position: [pos[0], pos[1] - r * aspect * 0.82],
                            color,
                            shape: [
                                3.,
                                r * 0.72,
                                (r * aspect * 0.14).max(1. / self.config.height as f32),
                                0.,
                            ],
                        });
                    }
                }
            }
        }
        if transition > 0. {
            instances.push(Instance {
                position: center,
                color: [
                    0.025,
                    0.065,
                    0.075,
                    (transition / 0.65).clamp(0., 1.) * 0.72,
                ],
                shape: [5., size[0], size[1], 0.],
            });
        }
        let lost = animations.iter().all(Option::is_none) && state.lost(level);
        let modal = menu.is_some() || completion.is_some() || lost;
        self.spool_scratch.clear();
        let [dx, dy] = play::cell(level);
        let scale = (dy * 0.43).min(dx * aspect * 0.55);
        instances.push(Instance {
            position: [0., -0.568],
            color: [0.045, 0.095, 0.105, 1.],
            shape: [6., 0.993, 0.39, 0.],
        });
        let colors = play::winding_colors(level, state);
        let (_, risk) = play::slot_risk(state);
        for i in 0..level.rack.len() {
            let queued = level.rack_count(i) > 1;
            if queued && state.extracted[i] >= level.rack_count(i) {
                continue;
            }
            let position = play::rack(level, i);
            let hint = play::move_hint(level, state, &colors, i);
            let unlocked = hint != play::MoveHint::Locked;
            instances.push(Instance {
                position,
                color: if let Some(f) = feedback.filter(|f| f.cell == i) {
                    match f.reason {
                        play::Rejection::Locked => [0.52, 0.36, 0.46, 1.],
                        play::Rejection::Full => [
                            0.48 + 0.18 * (f.remaining * 30.).sin().abs(),
                            0.15,
                            0.10,
                            1.,
                        ],
                    }
                } else if unlocked {
                    [0.16, 0.31, 0.30, 1.]
                } else {
                    [0.075, 0.12, 0.13, 1.]
                },
                shape: [6., dx * 0.487, dy * 0.481, 0.],
            });
            if queued {
                // Recessed opening and woven rim distinguish a spool queue.
                instances.push(Instance {
                    position: [position[0], position[1] - dy * 0.24],
                    color: [0.36, 0.57, 0.52, 1.],
                    shape: [10., scale * 1.30 / aspect, scale * 0.48, 0.],
                });
            }
            if unlocked && !state.taken[i] && !modal {
                // Gold marks immediate winding; teal marks a legal waiting spool.
                let color = match hint {
                    play::MoveHint::Winds => [0.85, 0.61, 0.23, 1.],
                    play::MoveHint::Waiting if risk => [0.86, 0.38, 0.17, 1.],
                    play::MoveHint::Waiting => [0.20, 0.68, 0.55, 1.],
                    _ => [0.45, 0.23, 0.16, 1.],
                };
                instances.push(Instance {
                    position: [position[0], position[1] - dy * 0.39],
                    color,
                    shape: [6., dx * 0.22, dy * 0.027, 0.],
                });
            }
            if !unlocked {
                // A subdued central mark remains visible beneath locked spools.
                instances.push(Instance {
                    position: [position[0], position[1] - dy * 0.36],
                    color: [0.19, 0.23, 0.23, 1.],
                    shape: [6., dx * 0.12, dy * 0.025, 0.],
                });
            }
            let Some(id) = level.rack_color(i, state.extracted[i]) else {
                continue;
            };
            let remaining = (level.rack_count(i) - state.extracted[i]).to_string();
            if level.rack_count(i) > 1 {
                let px = (dy * 0.025).min(dx * aspect * 0.032);
                self.text(
                    &mut instances,
                    &remaining,
                    [position[0] + dx * 0.30, position[1] + dy * 0.23 + 6. * px],
                    px,
                    aspect,
                );
            }
            instances.push(Instance {
                position: [
                    position[0] + scale * 0.08 / aspect,
                    position[1] - scale * 0.72,
                ],
                color: [0.048, 0.034, 0.2, 0.42],
                shape: [2., scale * 1.12 / aspect, scale * 0.55, 0.],
            });
            let mut color = rgb(level.palette[id as usize]);
            if !unlocked {
                color[3] = 0.78
            }
            self.spool_scratch.push(Instance {
                position,
                color,
                shape: play::spool_shape(id, scale, aspect, 0.),
            });
        }
        let sy = 0.068_f32.min(0.85 * aspect / level.slots as f32);
        for (i, spool) in state.slots.iter().enumerate() {
            let mut position = play::slot(level, i);
            instances.push(Instance {
                position,
                color: if risk && spool.is_none() {
                    [0.78, 0.33, 0.13, 1.]
                } else {
                    [0.22, 0.29, 0.26, 1.]
                },
                shape: [7., (sy * 1.18 / aspect).min(0.16), sy * 1.16, 0.],
            });
            instances.push(Instance {
                position,
                color: [0.065, 0.13, 0.14, 1.],
                shape: [7., (sy * 1.08 / aspect).min(0.145), sy * 1.02, 0.],
            });
            let Some(spool) = spool else { continue };
            let mut fill = spool.used as f32;
            let mut turn = 0.;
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
                    }
                    Phase::Wind(..) => {
                        fill += a.t;
                        turn = a.t;
                    }
                    Phase::Waiting => {}
                }
            }
            let color = rgb(level.palette[spool.color as usize]);
            let mut shape = play::spool_shape(spool.color, h, aspect, fill / spool.capacity as f32);
            shape[0] += turn;
            self.spool_scratch.push(Instance {
                position,
                color,
                shape,
            });
        }
        if modal {
            self.spool_scratch.clear()
        }
        for animation in animations.iter().flatten() {
            if let Animation {
                phase: Phase::Flight(from),
                target,
                t,
                ..
            } = animation
            {
                let start = play::rack(level, *from);
                let end = play::slot(level, *target);
                let ease = |v: f32| v * v * v * (10. + v * (6. * v - 15.));
                for n in 1..=4 {
                    let v = ease((t - n as f32 * 0.045).max(0.));
                    let r = scale * (0.25 - n as f32 * 0.045) * (1. - t);
                    instances.push(Instance {
                        position: [
                            start[0] + (end[0] - start[0]) * v,
                            start[1] + (end[1] - start[1]) * v + 0.18 * v * (1. - v),
                        ],
                        color: [0.85, 0.62, 0.28, 0.32 - n as f32 * 0.045],
                        shape: [2., r / aspect, r, 0.],
                    });
                }
            }
            if let a @ Animation {
                phase: Phase::Wind(i, thread),
                ..
            } = animation
            {
                let color = level.palette[level.stitches[*i].color as usize];
                // Short-lived fibers peel from the bottom stitch toward the bobbin.
                let origin = self.point([
                    (level.column(&level.stitches[*i]) as f32 + 0.5) * level.cell_size,
                    1. - 0.5 * level.cell_size,
                ]);
                let end = play::slot(level, a.target);
                let t = a.t;
                for n in 0..4 {
                    let v = (t * 1.45 - n as f32 * 0.11).clamp(0., 1.);
                    if v <= 0. || v >= 1. {
                        continue;
                    }
                    let spread = n as f32 - 1.5;
                    instances.push(Instance {
                        position: [
                            origin[0] + (end[0] - origin[0]) * v + spread * 0.014 * v / aspect,
                            origin[1] + (end[1] - origin[1]) * v - 0.09 * v * (1. - v),
                        ],
                        color: rgb(color),
                        shape: [4., 0.009 * (1. - v), aspect, spread * 0.7],
                    });
                }
                for pair in thread.particles.windows(2) {
                    let a = [pair[0].position[0] / aspect, pair[0].position[1]];
                    let b = [pair[1].position[0] / aspect, pair[1].position[1]];
                    let dx = (b[0] - a[0]) * aspect;
                    let dy = b[1] - a[1];
                    let len = (dx * dx + dy * dy).sqrt();
                    let angle = dy.atan2(dx);
                    if len > 0.0001 {
                        instances.push(Instance {
                            position: [(a[0] + b[0]) / 2., (a[1] + b[1]) / 2.],
                            color: rgb(color),
                            shape: [4., len * 0.5 + 0.0015, aspect, angle],
                        });
                    }
                }
            }
        }
        let pixel = 0.012_f32.min(aspect * 0.0065);
        if let Some((progress, page)) = menu {
            instances.push(Instance {
                position: [0., 0.],
                color: [0.035, 0.085, 0.10, 1.],
                shape: [6., 1., 1., 0.],
            });
            let label = if russian { "УРОВНИ" } else { "LEVELS" };
            let px = pixel.min(0.85 * aspect / (label.chars().count() as f32 * 12.));
            let width = label.chars().count() as f32 * px * 12. / aspect;
            self.text(&mut instances, label, [-width / 2., 0.79], px, aspect);
            for i in
                page * play::MENU_PAGE_SIZE..((page + 1) * play::MENU_PAGE_SIZE).min(LEVEL_COUNT)
            {
                let [x, y] = play::menu_cell(i % play::MENU_PAGE_SIZE);
                let color = if i < progress.unlocked {
                    [0.19, 0.29, 0.26, 1.]
                } else {
                    [0.085, 0.15, 0.16, 1.]
                };
                if i == progress.current {
                    instances.push(Instance {
                        position: [x, y],
                        color: [0.62, 0.43, 0.19, 1.],
                        shape: [6., 0.43, 0.15, 0.],
                    });
                }
                instances.push(Instance {
                    position: [x, y],
                    color,
                    shape: [
                        6.,
                        if i == progress.current { 0.414 } else { 0.43 },
                        if i == progress.current { 0.143 } else { 0.15 },
                        0.,
                    ],
                });
                let r = 0.085_f32.min(0.22 * aspect);
                for (j, &c) in previews()[i].colors.iter().enumerate() {
                    let mut color = rgb(c);
                    if i >= progress.unlocked {
                        for channel in &mut color[..3] {
                            *channel *= 0.70;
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
                        "ЦВЕТОК",
                        "ЛИСТ",
                        "ЗВЕЗДА",
                        "БАБОЧКА",
                        "ГАВАНЬ",
                        "ФОНАРЬ",
                        "КОИ",
                        "ЛУНА",
                        "ГОРЫ",
                        "ГРИБ",
                        "РЫБА",
                        "ОРХИДЕЯ",
                    ]
                } else {
                    [
                        "BLOOM",
                        "LEAF",
                        "STAR",
                        "BUTTERFLY",
                        "HARBOR",
                        "LANTERN",
                        "KOI",
                        "GARDEN",
                        "ALPINE",
                        "TOADSTOOL",
                        "SAILFISH",
                        "ORCHID",
                    ]
                };
                let number = format!("{} {}", i + 1, names[i]);
                if progress.completed.contains(&i) {
                    instances.push(Instance {
                        position: [x, y + 0.125],
                        color: [0.35, 0.80, 0.65, 1.],
                        shape: [6., 0.30, 0.008, 0.],
                    });
                } else if let Some(moves) = if i == progress.current {
                    Some(&progress.moves)
                } else {
                    progress.saved_moves.get(&i)
                } {
                    let fraction = (moves.len() as f32 / previews()[i].spools as f32).min(1.);
                    if fraction > 0. {
                        instances.push(Instance {
                            position: [x - 0.30 + 0.30 * fraction, y + 0.125],
                            color: [0.72, 0.53, 0.24, 1.],
                            shape: [6., 0.30 * fraction, 0.008, 0.],
                        });
                    }
                }
                let px = 0.004_f32.min(0.74 * aspect / (12. * number.chars().count() as f32));
                self.text(
                    &mut instances,
                    &number,
                    [
                        x - (number.chars().count() as f32 * 6. - 1.) * px / aspect,
                        y - 0.075,
                    ],
                    px,
                    aspect,
                );
            }
            for (x, label, enabled) in [
                (-0.76, "<", page > 0),
                (0.76, ">", (page + 1) * play::MENU_PAGE_SIZE < LEVEL_COUNT),
            ] {
                if enabled {
                    instances.push(Instance {
                        position: [x, -0.79],
                        color: [0.12, 0.24, 0.23, 1.],
                        shape: [6., 0.18, 0.075, 0.],
                    });
                    let caption = match (russian, label) {
                        (true, "<") => "ПРЕД",
                        (true, _) => "ДАЛЕЕ",
                        (false, "<") => "PREV",
                        (false, _) => "NEXT",
                    };
                    let px = 0.003_f32.min(0.28 * aspect / (12. * caption.chars().count() as f32));
                    self.text(
                        &mut instances,
                        caption,
                        [
                            x - (caption.chars().count() as f32 * 6. - 1.) * px / aspect,
                            -0.79 + 6. * px,
                        ],
                        px,
                        aspect,
                    );
                }
            }
            instances.push(Instance {
                position: [0., -0.79],
                color: [0.12, 0.24, 0.23, 1.],
                shape: [6., 0.43, 0.075, 0.],
            });
            let back = if russian { "НАЗАД" } else { "BACK" };
            let px = 0.004;
            self.text(
                &mut instances,
                back,
                [
                    -(back.chars().count() as f32 * 6. - 1.) * px / aspect,
                    -0.79 + 6. * px,
                ],
                px,
                aspect,
            );
        }
        if let Some(has_next) = completion
            .or(lost.then_some(false))
            .filter(|_| menu.is_none())
        {
            // Keep the finished picture visible above the result panel.
            instances.push(Instance {
                position: [0., -0.57],
                color: [0.035, 0.085, 0.10, 1.],
                shape: [5., 1., 0.43, 0.],
            });
            let primary = match (lost, has_next, russian) {
                (true, _, true) => "НАЗАД",
                (true, _, false) => "UNDO",
                (false, true, true) => "ДАЛЕЕ",
                (false, true, false) => "NEXT",
                (false, false, true) => "УРОВНИ",
                (false, false, false) => "LEVELS",
            };
            let segments = if lost {
                [
                    ([-0.022, -0.022], [0.022, 0.022]),
                    ([-0.022, 0.022], [0.022, -0.022]),
                ]
            } else {
                [
                    ([-0.028, 0.0], [-0.008, -0.018]),
                    ([-0.008, -0.018], [0.030, 0.021]),
                ]
            };
            for (a, b) in segments {
                let dx: f32 = b[0] - a[0];
                let dy: f32 = b[1] - a[1];
                instances.push(Instance {
                    position: [(a[0] + b[0]) * 0.5 / aspect, -0.23 + (a[1] + b[1]) * 0.5],
                    color: if lost {
                        [0.82, 0.42, 0.36, 1.]
                    } else {
                        [0.60, 0.83, 0.64, 1.]
                    },
                    shape: [4., (dx * dx + dy * dy).sqrt() * 0.5, aspect, dy.atan2(dx)],
                });
            }
            let reset = if russian { "СБРОС" } else { "RESET" };
            for y in [-0.49, -0.77] {
                instances.push(Instance {
                    position: [0., y],
                    color: if y == -0.49 {
                        [0.23, 0.39, 0.32, 1.]
                    } else {
                        [0.08, 0.18, 0.19, 1.]
                    },
                    shape: [6., 0.73, 0.105, 0.],
                });
            }
            for (label, y) in [(primary, -0.49), (reset, -0.77)] {
                let px = pixel.min(1.30 * aspect / (label.chars().count() as f32 * 12.));
                self.text(
                    &mut instances,
                    label,
                    [
                        -(label.chars().count() as f32 * 6. - 1.) * px / aspect,
                        y + 6. * px,
                    ],
                    px,
                    aspect,
                );
            }
        }
        if let Some(t) = celebration {
            // Deterministic, short-lived motes around the finished embroidery.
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
        let (reset, undo, language) = if russian {
            ("СБРОС", "НАЗАД", "ЯЗЫК")
        } else {
            ("RESET", "UNDO", "LANG")
        };
        let levels = if russian { "УРОВНИ" } else { "LEVELS" };
        if menu.is_some() {
            let px = 0.0025_f32.min(0.90 * aspect / (12. * 11.));
            self.text(
                &mut instances,
                "THREADBLOOM",
                [-0.95, 0.914 + 6. * px],
                px,
                aspect,
            );
        }
        for (i, label) in [reset, undo, levels, language].into_iter().enumerate() {
            if menu.is_some() && i < 2 {
                continue;
            }
            let x = i as f32 * 0.5 - 0.75;
            instances.push(Instance {
                position: [x, 0.914],
                color: [0.065, 0.16, 0.17, 1.],
                shape: [6., 0.234, 0.056, 0.],
            });
            if menu.is_none() {
                let mut line = |a: [f32; 2], b: [f32; 2]| {
                    let dx = b[0] - a[0];
                    let dy = b[1] - a[1];
                    instances.push(Instance {
                        position: [
                            x + (a[0] + b[0]) * 0.5 / aspect,
                            0.914 + (a[1] + b[1]) * 0.5,
                        ],
                        color: [0.85, 0.89, 0.79, 1.],
                        shape: [4., (dx * dx + dy * dy).sqrt() * 0.5, aspect, dy.atan2(dx)],
                    });
                };
                match i {
                    0 | 1 => {
                        let sign = if i == 0 { 1. } else { -1. };
                        for k in 0..14 {
                            let point = |n: usize| {
                                let a = -2.5 + n as f32 * 0.36;
                                [sign * 0.024 * a.cos(), 0.024 * a.sin()]
                            };
                            line(point(k), point(k + 1));
                        }
                        line([sign * 0.024, -0.002], [sign * 0.009, 0.008]);
                        line([sign * 0.024, -0.002], [sign * 0.036, 0.010]);
                    }
                    2 => {
                        for a in [-0.014, 0.014] {
                            for b in [-0.014, 0.014] {
                                line([a - 0.007, b], [a + 0.007, b]);
                            }
                        }
                    }
                    _ => {
                        for k in 0..20 {
                            let p = |n: usize| {
                                let a = n as f32 * std::f32::consts::TAU / 20.;
                                [0.025 * a.cos(), 0.025 * a.sin()]
                            };
                            line(p(k), p(k + 1));
                        }
                        line([-0.025, 0.], [0.025, 0.]);
                        line([0., -0.025], [0., 0.025]);
                    }
                }
                continue;
            }
            let scale = pixel.min(0.41 * aspect / (label.chars().count() as f32 * 12.));
            self.text(
                &mut instances,
                label,
                [
                    x - (label.chars().count() as f32 * 6. - 1.) * scale / aspect,
                    0.914 + scale * 6.,
                ],
                scale,
                aspect,
            );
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
            pass.set_vertex_buffer(0, self.instances.slice(..));
            if let Some(index) = board_index {
                pass.draw(0..6, 0..index);
                pass.set_pipeline(&self.board.pipeline);
                pass.set_bind_group(0, &self.board.bindings, &[]);
                pass.draw(0..6, index..index + 1);
                pass.set_pipeline(&self.pipeline);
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
    spools: usize,
}
fn previews() -> &'static [Preview] {
    static PREVIEWS: std::sync::OnceLock<Vec<Preview>> = std::sync::OnceLock::new();
    PREVIEWS.get_or_init(|| {
        serde_json::from_str(include_str!("../../../assets/level-previews.json"))
            .expect("bundled level previews")
    })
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
        'П' => [31, 17, 17, 17, 17, 17, 17],
        'Ш' => [21, 21, 21, 21, 21, 21, 31],
        'G' => [14, 17, 16, 23, 17, 17, 15],
        'K' | 'К' => [17, 18, 20, 24, 20, 18, 17],
        'L' => [16, 16, 16, 16, 16, 16, 31],
        'M' => [17, 27, 21, 21, 17, 17, 17],
        'Y' => [17, 17, 10, 4, 4, 4, 4],
        'W' => [17, 17, 17, 21, 21, 27, 17],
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
        'X' | 'Х' => [17, 17, 10, 4, 10, 17, 17],
        'М' => [17, 27, 21, 21, 17, 17, 17],
        'Г' => [31, 16, 16, 16, 16, 16, 16],
        'Ж' => [21, 21, 14, 4, 14, 21, 21],
        'Ь' => [16, 16, 16, 30, 17, 17, 30],
        'Й' => [10, 4, 17, 19, 21, 25, 17],
        'Д' => [6, 10, 10, 10, 10, 31, 17],
        'Б' => [31, 16, 16, 30, 17, 17, 30],
        'Ц' => [17, 17, 17, 17, 17, 31, 1],
        'Ф' => [4, 14, 21, 21, 14, 4, 4],
        'Ч' => [17, 17, 17, 15, 1, 1, 1],
        'Ю' => [18, 21, 21, 29, 21, 21, 18],
        'Я' => [15, 17, 17, 15, 5, 9, 17],
        'Ы' => [17, 17, 17, 29, 21, 21, 29],
        'З' => [14, 17, 1, 6, 1, 17, 14],
        _ => [0; 7],
    }
}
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

    #[test]
    fn glyphs_are_seven_five_bit_rows() {
        // 'T' bitmap as declared in the glyph table.
        let t = glyph('T');
        assert_eq!(t[0], 31);
        assert_eq!(t[1], 4);
        assert_eq!(t[6], 4);
        // Latin and Cyrillic look-alikes must render identically.
        assert!(glyph('O') == glyph('О'));
        assert!(glyph('E') == glyph('Е'));
    }
}
