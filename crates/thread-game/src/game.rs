//! ThreadBloom GPU client. The rules remain in thread-core.
use crate::{
    play::{self, Animation},
    progress,
    renderer::{Gpu, Scene},
    touch::TapTracker,
};
use std::{
    path::PathBuf,
    sync::{atomic::Ordering, Arc},
};
use thread_core::{builtin_level, Level, State, LEVEL_COUNT};
#[cfg(target_os = "android")]
use winit::event_loop::EventLoop;
use winit::{
    application::ApplicationHandler,
    dpi::PhysicalPosition,
    event::{TouchPhase, WindowEvent},
    event_loop::ActiveEventLoop,
    window::{Window, WindowId},
};

struct Game {
    level: Level,
    state: State,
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
        let mut progress = progress::load(&directory);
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
        let (state, history) = if custom {
            (State::new(&level), Vec::new())
        } else {
            progress::replay(&level, &progress.moves).unwrap_or_else(|| {
                // Discard incompatible moves after a level revision.
                progress.moves.clear();
                (State::new(&level), Vec::new())
            })
        };
        let tutorial = if !progress.tutorial_done
            && !custom
            && progress.current == 0
            && progress.moves.len() < play::TUTORIAL_TAPS.len()
        {
            Some(progress.moves.len())
        } else {
            None
        };
        Self {
            level,
            state,
            history,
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
    fn receive_import(&mut self) {
        if let Some(level) = crate::import::PENDING
            .lock()
            .ok()
            .and_then(|mut slot| slot.take())
        {
            self.level = level;
            self.custom = true;
            self.tutorial = None;
            self.reset();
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
            self.redraw();
        }
    }
    fn persist(&self) {
        progress::save(&self.directory, &self.progress);
    }
    fn select_level(&mut self, index: usize) {
        if index >= self.progress.unlocked {
            return;
        }
        if index == self.progress.current && !self.custom {
            self.menu = false;
            self.redraw();
            return;
        }
        if index != self.progress.current {
            self.progress.saved_moves.insert(
                self.progress.current,
                std::mem::take(&mut self.progress.moves),
            );
            self.progress.current = index;
            self.progress.moves = self.progress.saved_moves.remove(&index).unwrap_or_default();
        }
        self.level = builtin_level(index);
        self.custom = false;
        self.menu = false;
        let (state, history) =
            progress::replay(&self.level, &self.progress.moves).unwrap_or_else(|| {
                self.progress.moves.clear();
                (State::new(&self.level), Vec::new())
            });
        self.state = state;
        self.history = history;
        self.animation = None;
        self.tutorial = (!self.progress.tutorial_done
            && index == 0
            && self.progress.moves.len() < play::TUTORIAL_TAPS.len())
        .then_some(self.progress.moves.len());
        self.persist();
        self.redraw();
    }
    fn reset(&mut self) {
        self.state = State::new(&self.level);
        self.history.clear();
        self.menu = false;
        self.animation = None;
        if !self.custom {
            self.progress.moves.clear();
            if !self.progress.tutorial_done && self.progress.current == 0 {
                self.tutorial = Some(0);
            }
            self.persist();
        }
        self.redraw();
    }
    fn undo(&mut self) {
        if let Some(state) = self.history.pop() {
            self.state = state;
            self.animation = None;
            if !self.custom {
                self.progress.moves.pop();
                if self.tutorial.is_some() {
                    self.tutorial = Some(self.progress.moves.len());
                }
                self.persist();
            }
            self.redraw();
        }
    }
    fn redraw(&self) {
        if let Some(gpu) = &self.gpu {
            gpu.window.request_redraw();
        }
    }
    fn click(&mut self, p: PhysicalPosition<f64>) {
        let Some(gpu) = &self.gpu else { return };

        let nx = 2. * p.x as f32 / gpu.config.width as f32 - 1.;
        let ny = 1. - 2. * p.y as f32 / gpu.config.height as f32;
        if let Some(button) = play::toolbar_hit(nx, ny) {
            if self.menu && button < 2 {
                return;
            }
            match button {
                0 => self.reset(),
                1 => self.undo(),
                2 => {
                    self.menu = !self.menu;
                    self.redraw();
                }
                3 => {
                    self.russian = !self.russian;
                    self.progress.russian = self.russian;
                    self.persist();
                    self.redraw();
                }
                _ => unreachable!(),
            }
            return;
        }
        if self.menu {
            if play::menu_close_hit(nx, ny) {
                self.menu = false;
                self.redraw();
            } else if let Some(i) = play::menu_hit(LEVEL_COUNT, nx, ny) {
                self.select_level(i);
            }
            return;
        }
        if self.state.won() {
            if self.animation.is_none() && nx.abs() < 0.55 {
                if (-0.20..0.12).contains(&ny) {
                    if let Some(next) = self.progress.next_level().filter(|_| !self.custom) {
                        self.select_level(next);
                    } else {
                        self.menu = true;
                        self.redraw();
                    }
                } else if (-0.52..-0.20).contains(&ny) {
                    self.reset();
                }
            }
            return;
        }
        if self.animation.is_some() {
            return;
        }
        if self.state.lost(&self.level) {
            if nx.abs() < 0.55 {
                if (-0.20..0.12).contains(&ny) {
                    self.undo()
                } else if (-0.52..-0.20).contains(&ny) {
                    self.reset()
                }
            }
            return;
        }
        if let Some(i) = play::hit(&self.level, nx, ny) {
            if self
                .tutorial
                .is_some_and(|step| play::TUTORIAL_TAPS[step] != i)
            {
                return;
            }
            let before = self.state.clone();
            if let Some(animation) = Animation::begin(&mut self.state, &self.level, i) {
                self.history.push(before);
                if !self.custom {
                    self.progress.moves.push(i);
                }
                self.animation = Some(animation);
                self.redraw();
            }
        }
    }
    fn tick(&mut self, dt: f32) {
        let Some(gpu) = &self.gpu else { return };
        let aspect = gpu.config.width as f32 / gpu.config.height as f32;
        let Some(animation) = &mut self.animation else {
            return;
        };
        if animation.advance(&mut self.state, &self.level, aspect, dt) {
            self.animation = None;
            if self.tutorial.is_some() {
                self.advance_tutorial();
            }
            if self.state.won() && !self.custom {
                self.progress.complete();
                self.persist();
            }
            if !self.custom {
                self.persist();
            }
        }
    }
}

struct App {
    game: Game,
    last_frame: Option<std::time::Instant>,
    celebration: Option<std::time::Instant>,
    pacing: play::FramePacing,
}
impl ApplicationHandler for App {
    fn resumed(&mut self, event_loop: &ActiveEventLoop) {
        self.game.receive_import();
        if self.game.gpu.is_some() {
            return;
        }
        let attrs = Window::default_attributes().with_title("ThreadBloom");
        let window = Arc::new(event_loop.create_window(attrs).expect("window"));
        self.game.gpu = Some(pollster::block_on(Gpu::new(window)));
        self.game.redraw();
    }
    fn suspended(&mut self, _: &ActiveEventLoop) {
        self.game.gpu = None;
        self.game.taps.clear();
        self.last_frame = None;
    }
    fn window_event(&mut self, event_loop: &ActiveEventLoop, _: WindowId, event: WindowEvent) {
        match event {
            WindowEvent::Focused(true) => self.game.receive_import(),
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
                let continuous = self.last_frame.is_some();
                let elapsed = self
                    .last_frame
                    .replace(now)
                    .map(|last| (now - last).as_secs_f32());
                if continuous {
                    if let Some((mean, worst)) = elapsed.and_then(|dt| self.pacing.sample(dt)) {
                        eprintln!(
                            "ThreadBloom frame pacing: mean {:.2} ms, worst {:.2} ms",
                            mean * 1000.,
                            worst * 1000.
                        );
                    }
                }
                let dt = elapsed.unwrap_or(1. / 60.).min(0.05);
                let was_animating = self.game.animation.is_some();
                self.game.tick(dt);
                if was_animating && self.game.animation.is_none() && self.game.state.won() {
                    self.celebration = Some(now);
                }
                let celebration = self.celebration.and_then(|start| {
                    let t = (now - start).as_secs_f32() / 1.2;
                    (t < 1.).then_some(t)
                });
                if celebration.is_none() {
                    self.celebration = None;
                }
                if self.game.animation.is_none() {
                    self.last_frame = None;
                }
                if let Some(gpu) = &mut self.game.gpu {
                    if continuous {
                        gpu.quality.sample(dt);
                    }
                    let animation = self.game.animation.as_ref();
                    gpu.render(Scene {
                        level: &self.game.level,
                        state: &self.game.state,
                        animation,
                        russian: self.game.russian,
                        menu: self.game.menu.then_some(&self.game.progress),
                        tutorial: self.game.tutorial,
                        celebration,
                        completion: (self.game.state.won()
                            && self.game.animation.is_none()
                            && !self.game.menu
                            && self.game.tutorial.is_none())
                        .then_some(!self.game.custom && self.game.progress.next_level().is_some()),
                    });
                    if animation.is_some() || celebration.is_some() {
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
        celebration: None,
        pacing: play::FramePacing::default(),
    };
    event_loop.run_app(&mut app).expect("event loop");
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Host-safe Game without a GPU: tutorial/reset/undo/select-level logic
    /// must not require wgpu context.
    fn host_game() -> Game {
        let level = builtin_level(0);
        let state = State::new(&level);
        Game {
            level,
            state,
            history: Vec::new(),
            gpu: None,
            taps: TapTracker::default(),
            animation: None,
            russian: false,
            progress: progress::load(&None),
            directory: None,
            menu: false,
            tutorial: None,
            custom: false,
        }
    }

    #[test]
    fn tutorial_advances_after_a_settled_move() {
        let mut game = host_game();
        game.tutorial = Some(0);
        game.click(PhysicalPosition::new(0., 0.));
        assert_eq!(game.tutorial, Some(0));
        game.advance_tutorial();
        assert_eq!(game.tutorial, Some(1));
        game.advance_tutorial();
        assert_eq!(game.tutorial, Some(2));
        game.advance_tutorial();
        assert!(game.tutorial.is_none() && game.progress.tutorial_done);
    }

    #[test]
    fn guided_moves_are_legal_and_recoverable() {
        let mut game = host_game();
        for i in play::TUTORIAL_TAPS {
            assert!(game.state.unlocked(&game.level, i));
            game.state.take(&game.level, i).unwrap();
            assert!(!game.state.lost(&game.level));
        }
        for i in (0..game.level.rack.len()).filter(|i| !play::TUTORIAL_TAPS.contains(i)) {
            game.state.take(&game.level, i).unwrap();
        }
        assert!(game.state.won());
    }

    #[test]
    fn reset_clears_history_menu_and_animation() {
        let mut game = host_game();
        game.menu = true;
        game.history.push(game.state.clone());
        game.reset();
        assert!(game.history.is_empty());
        assert!(!game.menu);
        assert!(game.animation.is_none());
    }

    #[test]
    fn undo_pops_latest_state_and_stops_animation() {
        let mut game = host_game();
        let previous = game.state.clone();
        game.history.push(previous.clone());
        game.undo();
        assert!(game.history.is_empty());
        assert!(game.animation.is_none());
        assert_eq!(game.state.won(), previous.won());
    }

    #[test]
    fn undo_without_history_is_noop() {
        let mut game = host_game();
        game.undo();
        assert!(game.history.is_empty());
        assert!(!game.state.won());
    }

    #[test]
    fn select_level_refuses_locked_index() {
        let mut game = host_game();
        let unlocked = game.progress.unlocked;
        let before = game.progress.current;
        // Selecting a locked level must be ignored entirely.
        game.select_level(unlocked);
        assert_eq!(game.progress.current, before);
    }
}
