//! ThreadBloom GPU client. The rules remain in thread-core.
use crate::{
    progress,
    renderer::{Gpu, Scene},
    touch::TapTracker,
};
use std::{
    path::PathBuf,
    sync::{atomic::Ordering, Arc},
};
use thread_core::{builtin_level, Level, State, Thread, LEVEL_COUNT};
#[cfg(target_os = "android")]
use winit::event_loop::EventLoop;
use winit::{
    application::ApplicationHandler,
    dpi::PhysicalPosition,
    event::{TouchPhase, WindowEvent},
    event_loop::ActiveEventLoop,
    window::{Window, WindowId},
};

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
    available: Vec<bool>,
    history: Vec<State>,
    gpu: Option<Gpu>,
    taps: TapTracker,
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
        let available = (0..level.stitches.len())
            .map(|i| state.available(&level, i))
            .collect();
        let tutorial = if !progress.tutorial_done && !custom {
            Some(0)
        } else {
            None
        };
        Self {
            level,
            state,
            available,
            history: Vec::new(),
            gpu: None,
            taps: TapTracker::default(),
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
    fn refresh_availability(&mut self) {
        self.available = (0..self.level.stitches.len())
            .map(|i| self.state.available(&self.level, i))
            .collect();
    }
    fn reset(&mut self) {
        self.state = State::new(&self.level);
        self.refresh_availability();
        self.history.clear();
        self.menu = false;
        self.animation = None;
        self.title();
    }
    fn undo(&mut self) {
        if let Some(state) = self.history.pop() {
            self.state = state;
            self.refresh_availability();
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
        if self.state.won() {
            if self.animation.is_none() && nx.abs() < 0.55 {
                if (-0.20..0.12).contains(&ny) {
                    if self.custom {
                        self.reset();
                    } else if self.progress.current + 1 < LEVEL_COUNT {
                        self.select_level(self.progress.current + 1);
                    } else {
                        self.menu = true;
                        self.title();
                    }
                } else if (-0.52..-0.20).contains(&ny) {
                    self.reset();
                }
            }
            return;
        }
        let pos = [
            ((nx - center[0]) / size[0] + 1.) / 2.,
            (1. - (ny - center[1]) / size[1]) / 2.,
        ];
        // Use a density-aware radius while limiting overlap between nearby stitches.
        let board_pixels = size[0] * gpu.config.width as f32;
        let radius = (20. * gpu.window.scale_factor() as f32 / board_pixels).clamp(0.055, 0.10);
        let selected = self
            .level
            .stitches
            .iter()
            .enumerate()
            .filter(|(i, _)| !self.state.removed[*i])
            .map(|(i, s)| (i, (s.position[0] - pos[0]).hypot(s.position[1] - pos[1])))
            .filter(|(_, d)| *d < radius)
            .min_by(|a, b| a.1.total_cmp(&b.1))
            .map(|(i, _)| i)
            .filter(|&i| self.available[i]);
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
            self.refresh_availability();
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
        self.game.taps.clear();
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
            WindowEvent::Touch(t) => {
                let position = [t.location.x, t.location.y];
                let scale = self
                    .game
                    .gpu
                    .as_ref()
                    .map_or(1., |gpu| gpu.window.scale_factor());
                let slop = 12. * scale;
                match t.phase {
                    TouchPhase::Started => self.game.taps.start(t.id, position),
                    TouchPhase::Moved => self.game.taps.moved(t.id, position, slop),
                    TouchPhase::Ended => {
                        if let Some([x, y]) = self.game.taps.end(t.id, position, slop) {
                            self.game.click(PhysicalPosition::new(x, y));
                        }
                    }
                    TouchPhase::Cancelled => self.game.taps.cancel(t.id),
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
                    gpu.render(Scene {
                        level: &self.game.level,
                        state: &self.game.state,
                        loose,
                        russian: self.game.russian,
                        menu: self.game.menu.then_some(&self.game.progress),
                        tutorial: self.game.tutorial,
                        available: &self.game.available,
                        completion: (self.game.state.won()
                            && self.game.animation.is_none()
                            && !self.game.menu
                            && self.game.tutorial.is_none())
                        .then_some(
                            !self.game.custom && self.game.progress.current + 1 < LEVEL_COUNT,
                        ),
                    });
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
