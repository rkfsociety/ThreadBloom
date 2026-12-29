//! Mobile GPU rendering, instanced embroidery and interface geometry.
use crate::{
    board::Board,
    color::art_rgb,
    font,
    play::{self, Animation, Phase},
    progress, spool,
};
use android_activity::{ndk::native_window::NativeWindow, AndroidAppWaker};
use std::sync::{
    atomic::{AtomicBool, Ordering},
    Arc,
};
use thread_core::{Level, State};
use wgpu::rwh::{
    AndroidNdkWindowHandle, DisplayHandle, HandleError, HasDisplayHandle, HasWindowHandle,
    WindowHandle,
};

use crate::ui::{backdrop, home, icon, label, panel, panel_button, patch, LINEN, WALNUT};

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

pub(crate) use crate::ui::Instance;
pub(crate) struct Scene<'a> {
    pub(crate) level: &'a Level,
    pub(crate) state: &'a State,
    pub(crate) animations: &'a [Option<Animation>],
    pub(crate) falls: &'a [f32],
    pub(crate) retired: &'a [play::Retired],
    pub(crate) russian: bool,
    pub(crate) screen: play::Screen,
    pub(crate) progress: &'a progress::Progress,
    pub(crate) map_clock: f32,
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
    backdrop_pipeline: wgpu::RenderPipeline,
    font_bindings: wgpu::BindGroup,
    backdrop_bindings: wgpu::BindGroup,
    instances: wgpu::Buffer,
    capacity: usize,
    // Per-frame instance scratch buffers reused across frames to avoid
    // per-frame reallocation on mobile GPUs. Cleared and refilled each frame.
    frame_instances: Vec<Instance>,
    spool_scratch: Vec<Instance>,
    spool_instances: Vec<spool::Instance>,
    spool_buffer: wgpu::Buffer,
    spool_capacity: usize,
    pub(crate) quality: play::Quality,
    spools: spool::Spools,
    board: Board,
    pub(crate) lost: Arc<AtomicBool>,
}
impl Gpu {
    fn material_texture(
        device: &wgpu::Device,
        queue: &wgpu::Queue,
        label: &'static str,
        bytes: &[u8],
    ) -> wgpu::Texture {
        let texture = device.create_texture(&wgpu::TextureDescriptor {
            label: Some(label),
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
            texture.as_image_copy(),
            bytes,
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
        texture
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
        eprintln!("ThreadBloom GPU adapter: {:?}", adapter.get_info());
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
        let mut config = surface
            .get_default_config(&adapter, width, height)
            .expect("surface configuration");
        if let Some(format) = surface
            .get_capabilities(&adapter)
            .formats
            .into_iter()
            .find(|f| f.is_srgb())
        {
            config.format = format;
        }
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
        let backdrop_pipeline = device.create_render_pipeline(&wgpu::RenderPipelineDescriptor {
            label: Some("Opaque textile backdrop"), layout: None,
            vertex: wgpu::VertexState {
                module: &shader, entry_point: Some("vertex"), compilation_options: Default::default(),
                buffers: &[wgpu::VertexBufferLayout {
                    array_stride: std::mem::size_of::<Instance>() as u64,
                    step_mode: wgpu::VertexStepMode::Instance,
                    attributes: &wgpu::vertex_attr_array![0 => Float32x2, 1 => Float32x4, 2 => Float32x4],
                }],
            },
            fragment: Some(wgpu::FragmentState {
                module: &shader, entry_point: Some("fragment_backdrop"), compilation_options: Default::default(),
                targets: &[Some(wgpu::ColorTargetState {
                    format: config.format, blend: None, write_mask: wgpu::ColorWrites::ALL,
                })],
            }),
            primitive: Default::default(), depth_stencil: None,
            multisample: Default::default(), multiview: None, cache: None,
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
        let material_sampler = device.create_sampler(&wgpu::SamplerDescriptor {
            address_mode_u: wgpu::AddressMode::Repeat,
            address_mode_v: wgpu::AddressMode::Repeat,
            mag_filter: wgpu::FilterMode::Linear,
            min_filter: wgpu::FilterMode::Linear,
            ..Default::default()
        });
        let wine_material = Self::material_texture(
            &device,
            &queue,
            "Wine velvet material",
            include_bytes!("../../../assets/materials/wine-velvet.r8"),
        );
        let linen_material = Self::material_texture(
            &device,
            &queue,
            "Flax linen material",
            include_bytes!("../../../assets/materials/linen-weave.r8"),
        );
        let wine_view = wine_material.create_view(&Default::default());
        let linen_view = linen_material.create_view(&Default::default());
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
                wgpu::BindGroupEntry {
                    binding: 2,
                    resource: wgpu::BindingResource::TextureView(&wine_view),
                },
                wgpu::BindGroupEntry {
                    binding: 3,
                    resource: wgpu::BindingResource::Sampler(&material_sampler),
                },
                wgpu::BindGroupEntry {
                    binding: 4,
                    resource: wgpu::BindingResource::TextureView(&linen_view),
                },
                wgpu::BindGroupEntry {
                    binding: 5,
                    resource: wgpu::BindingResource::Sampler(&material_sampler),
                },
            ],
        });
        let backdrop_bindings = device.create_bind_group(&wgpu::BindGroupDescriptor {
            label: Some("Wine velvet backdrop"),
            layout: &backdrop_pipeline.get_bind_group_layout(0),
            entries: &[
                wgpu::BindGroupEntry {
                    binding: 2,
                    resource: wgpu::BindingResource::TextureView(&wine_view),
                },
                wgpu::BindGroupEntry {
                    binding: 3,
                    resource: wgpu::BindingResource::Sampler(&material_sampler),
                },
            ],
        });
        let spools = spool::Spools::new(&device, &queue, &config);
        let board = Board::new(&device, &queue, config.format);
        let capacity = 1024;
        let instances = Self::instance_buffer(&device, capacity);
        let spool_capacity = 128;
        let spool_buffer = Self::spool_buffer(&device, spool_capacity);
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
            backdrop_pipeline,
            font_bindings,
            backdrop_bindings,
            instances,
            capacity,
            frame_instances: Vec::with_capacity(capacity),
            spool_scratch: Vec::with_capacity(128),
            spool_instances: Vec::with_capacity(spool_capacity),
            spool_buffer,
            spool_capacity,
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
    fn spool_buffer(device: &wgpu::Device, capacity: usize) -> wgpu::Buffer {
        device.create_buffer(&wgpu::BufferDescriptor {
            label: Some("Spool instances"),
            size: (capacity * std::mem::size_of::<spool::Instance>()) as u64,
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
            map_clock,
            transition,
            completion,
            celebration,
        } = scene;
        let mut instances = std::mem::take(&mut self.frame_instances);
        instances.clear();
        let (center, size) = self.layout();
        let aspect = self.config.width as f32 / self.config.height as f32;
        let lost = screen == play::Screen::Playing
            && animations.iter().all(Option::is_none)
            && state.lost(level);
        let mut board_index = None;
        self.spool_scratch.clear();
        backdrop(&mut instances);
        if screen == play::Screen::Playing {
            patch(&mut instances, [0., -0.537], [0.947, 0.396], WALNUT, 8.);
            let [dx, dy] = play::cell(level, aspect);
            patch(
                &mut instances,
                [0., -0.033],
                [dx * level.slots as f32 * 0.5 + 0.012, dy * 0.5 + 0.006],
                WALNUT,
                8.,
            );
            icon(&mut instances, [0.83, 0.914], aspect, false);
            // All picture sizes use one textured quad. The control row preserves
            // per-column gravity and winding without thousands of GPU instances.
            crate::ui::canvas(&mut instances, center, size, aspect, level.side());
            board_index = Some(instances.len() as u32 - 1);
            self.board.update(
                &self.queue,
                crate::board::BoardScene {
                    level,
                    state,
                    falls,
                    animations,
                    original: completion.is_some() && state.won(),
                },
            );
            if transition > 0. {
                instances.push(Instance {
                    position: center,
                    color: [0.96, 0.945, 0.925, (transition / 0.65).clamp(0., 1.) * 0.15],
                    shape: [5., size[0], size[1], 0.],
                });
            }
            let modal = completion.is_some() || lost;
            let scale = play::spool_scale(level, aspect);
            for i in 0..level.rack.len() {
                let queued = level.rack_count(i) > 1;
                let position = play::rack(level, i, aspect);
                let unlocked = state.unlocked(level, i);
                instances.push(Instance {
                    position,
                    color: if state.extracted[i] >= level.rack_count(i) {
                        [0.026, 0.015, 0.012, 1.]
                    } else if unlocked {
                        [1., 0.63, 0.38, 1.]
                    } else {
                        [0.085, 0.052, 0.048, 1.]
                    },
                    shape: play::socket(level, aspect),
                });
                if queued && state.extracted[i] < level.rack_count(i) {
                    let radius = (dx * aspect).min(dy) * 0.49;
                    instances.push(Instance {
                        position,
                        color: if unlocked {
                            [0.95, 0.68, 0.4, 1.]
                        } else {
                            WALNUT
                        },
                        shape: [10., radius / aspect, radius, 0.],
                    });
                }
                let Some(id) = level.rack_color(i, state.extracted[i]) else {
                    continue;
                };
                instances.push(Instance {
                    position: [
                        position[0] + scale * 0.06 / aspect,
                        position[1] - scale * 0.59,
                    ],
                    color: [0.035, 0.010, 0.016, 0.34],
                    shape: [2., scale * 1.35 / aspect, scale * 0.74, 0.],
                });
                let color = art_rgb(level.palette[id as usize]);
                self.spool_scratch.push(Instance {
                    position,
                    color,
                    shape: play::spool_shape(id, scale, aspect, 0.),
                });
            }
            for (i, spool) in state.slots.iter().enumerate() {
                let mut position = play::slot(level, i, aspect);
                instances.push(Instance {
                    position,
                    color: [0.65, 0.32, 0.17, 1.],
                    shape: play::socket(level, aspect),
                });
                let Some(spool) = spool else { continue };
                let mut fill = spool.used as f32;
                let mut turn = 0.;
                let h = scale;
                if let Some(a) = animations.get(i).and_then(Option::as_ref) {
                    match a.phase {
                        Phase::Flight(from) => {
                            let start = play::rack(level, from, aspect);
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
                        }
                        Phase::Waiting => {}
                    }
                }
                instances.push(Instance {
                    position: [
                        position[0] + scale * 0.10 / aspect,
                        position[1] - scale * 0.56,
                    ],
                    color: [0.11, 0.046, 0.028, 0.20],
                    shape: [2., scale * 1.16 / aspect, scale * 0.52, 0.],
                });
                let color = art_rgb(level.palette[spool.color as usize]);
                let mut shape =
                    play::spool_shape(spool.color, h, aspect, fill / spool.capacity as f32);
                shape[0] += turn;
                self.spool_scratch.push(Instance {
                    position,
                    color,
                    shape,
                });
            }
            for r in retired {
                let t = r.t * r.t * (3. - 2. * r.t);
                let mut position = play::slot(level, r.slot, aspect);
                position[1] += 0.14 * t;
                let mut color = art_rgb(level.palette[r.spool.color as usize]);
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
                                    let mut c = art_rgb(color);
                                    c[3] = (t / 0.14).min((1. - t) / 0.12).clamp(0., 1.);
                                    c
                                },
                                shape: [4., len * 0.5 + 0.0015, aspect, angle],
                            });
                        }
                    }
                }
            }
        }
        use play::{MenuAction, Screen};
        if screen != Screen::Playing {
            if screen != Screen::Home {
                panel(&mut instances, 0., 0.92, 0.82, aspect);
            }
            match screen {
                Screen::Home => {
                    home(
                        &mut instances,
                        progress.current_unfinished(),
                        russian,
                        aspect,
                        map_clock,
                    );
                }
                Screen::Pause => label(
                    &mut instances,
                    if russian { "Меню" } else { "Menu" },
                    [0., 0.77],
                    0.07_f32.min(aspect * 0.19),
                    aspect,
                ),
                Screen::Settings => label(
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
                Screen::Playing => unreachable!(),
            }
            for &(y, action) in play::menu_buttons(screen) {
                let primary = action == MenuAction::Continue
                    || matches!(
                        (action, progress.language),
                        (MenuAction::System, progress::Language::System)
                            | (MenuAction::Russian, progress::Language::Russian)
                            | (MenuAction::English, progress::Language::English)
                    );
                panel_button(
                    &mut instances,
                    [0., y],
                    play::action_label(action, russian),
                    primary,
                    aspect,
                );
            }
        }
        if let Some(has_next) = completion
            .or(lost.then_some(false))
            .filter(|_| screen == Screen::Playing)
        {
            panel(&mut instances, -0.56, 0.92, 0.414, aspect);
            let title = match (lost, russian) {
                (true, true) => "Нет ходов",
                (true, false) => "No moves left",
                (false, true) => "Победа",
                (false, false) => "Victory",
            };
            label(&mut instances, title, [0., -0.278], 0.047, aspect);
            let primary = if lost {
                MenuAction::Undo
            } else if has_next {
                MenuAction::Continue
            } else {
                MenuAction::Home
            };
            panel_button(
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
            if lost {
                panel_button(
                    &mut instances,
                    [0., -0.77],
                    play::action_label(MenuAction::Reset, russian),
                    false,
                    aspect,
                );
            }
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
        // Adjacent instances with the same segment count share a draw. Empty
        // rack spools never submit the yarn mesh.
        self.spool_scratch
            .sort_unstable_by(|a, b| a.shape[3].total_cmp(&b.shape[3]));
        let bare = self
            .spool_scratch
            .iter()
            .take_while(|item| item.shape[3] == 0.)
            .count() as u32;
        let spool_start = instances.len() as u32;
        // Counters sit above the full-size mesh, including on partly drained queues.
        let badge_start = instances.len() as u32;
        if !self.spool_scratch.is_empty() {
            let [dx, dy] = play::cell(level, aspect);
            for (i, &depth) in state.extracted.iter().enumerate() {
                if level.rack_count(i) <= 1 || depth >= level.rack_count(i) {
                    continue;
                }
                let position = play::rack(level, i, aspect);
                let counts = ["0", "1", "2", "3", "4", "5", "6", "7", "8", "9", "10"];
                let remaining = counts[level.rack_count(i) - depth];
                let badge = [position[0] + dx * 0.29, position[1] + dy * 0.29];
                let r = (dx * aspect).min(dy) * 0.216;
                instances.push(Instance {
                    position: badge,
                    color: [1., 0.77, 0.45, 1.],
                    shape: [25., r / aspect, r, 0.],
                });
                let start = instances.len();
                label(&mut instances, remaining, badge, r * 1.15, aspect);
                for glyph in &mut instances[start..] {
                    glyph.color = LINEN;
                }
            }
        }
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
        if self.spool_scratch.len() > self.spool_capacity {
            self.spool_capacity = self.spool_scratch.len().next_power_of_two();
            self.spool_buffer = Self::spool_buffer(&self.device, self.spool_capacity);
        }
        let spool_changed = self.spool_instances.len() != self.spool_scratch.len()
            || self
                .spool_instances
                .iter()
                .zip(&self.spool_scratch)
                .any(|(previous, current)| !previous.matches(current));
        if spool_changed {
            self.spool_instances.clear();
            self.spool_instances.extend(
                self.spool_scratch
                    .iter()
                    .copied()
                    .map(spool::Instance::from),
            );
            if !self.spool_instances.is_empty() {
                self.queue.write_buffer(
                    &self.spool_buffer,
                    0,
                    bytemuck::cast_slice(&self.spool_instances),
                );
            }
        }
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
            pass.set_vertex_buffer(0, self.instances.slice(..));
            // The first instance is always the opaque, full-screen backdrop.
            pass.set_pipeline(&self.backdrop_pipeline);
            pass.set_bind_group(0, &self.backdrop_bindings, &[]);
            pass.draw(0..6, 0..1);
            pass.set_pipeline(&self.pipeline);
            pass.set_bind_group(0, &self.font_bindings, &[]);
            if let Some(index) = board_index {
                pass.draw(0..6, 1..index);
                pass.set_pipeline(&self.board.pipeline);
                pass.set_bind_group(0, &self.board.bindings, &[]);
                pass.draw(0..6, index..index + 1);
                pass.set_pipeline(&self.pipeline);
                pass.set_bind_group(0, &self.font_bindings, &[]);
                pass.draw(0..6, index + 1..spool_start);
            } else {
                pass.draw(0..6, 1..spool_start);
            }
        }
        let spool_count = self.spool_scratch.len() as u32;
        if spool_count > 0 {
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
            pass.set_bind_group(0, &self.spools.bindings, &[]);
            pass.set_vertex_buffer(0, self.spools.mesh.slice(..));
            pass.set_vertex_buffer(1, self.spool_buffer.slice(..));
            pass.set_index_buffer(self.spools.indices.slice(..), wgpu::IndexFormat::Uint32);
            let range = if self.quality.reduced {
                &self.spools.reduced
            } else {
                &self.spools.detailed
            };
            pass.draw_indexed(range.0.clone(), 0, 0..spool_count);
            let steps = (range.1.end - range.1.start) / spool::YARN_INDICES_PER_STEP;
            let mut first = bare as usize;
            while first < self.spool_scratch.len() {
                let count = play::yarn_segments(self.spool_scratch[first].shape[3], steps);
                let mut end = first + 1;
                while end < self.spool_scratch.len()
                    && play::yarn_segments(self.spool_scratch[end].shape[3], steps) == count
                {
                    end += 1;
                }
                if count > 0 {
                    let start = range.1.start;
                    pass.draw_indexed(
                        start..start + count * spool::YARN_INDICES_PER_STEP,
                        0,
                        first as u32..end as u32,
                    );
                }
                first = end;
            }
        }
        if badge_start < instances.len() as u32 {
            let mut pass = encoder.begin_render_pass(&wgpu::RenderPassDescriptor {
                label: Some("Queue counters"),
                color_attachments: &[Some(wgpu::RenderPassColorAttachment {
                    view: &view,
                    resolve_target: None,
                    ops: wgpu::Operations {
                        load: wgpu::LoadOp::Load,
                        store: wgpu::StoreOp::Store,
                    },
                })],
                ..Default::default()
            });
            pass.set_pipeline(&self.pipeline);
            pass.set_bind_group(0, &self.font_bindings, &[]);
            pass.set_vertex_buffer(0, self.instances.slice(..));
            pass.draw(0..6, badge_start..instances.len() as u32);
        }
        self.queue.submit(Some(encoder.finish()));
        frame.present();
        // Keep the grown buffer for the next frame instead of freeing it.
        std::mem::swap(&mut instances, &mut self.frame_instances);
    }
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
}
