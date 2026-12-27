//! ThreadBloom GPU client. The rules remain in thread-core.
use crate::{
    play::{self, Animation},
    progress,
    renderer::{Gpu, Scene},
    touch::TapTracker,
};
use std::{path::PathBuf, sync::atomic::Ordering};
#[cfg(test)]
use thread_core::builtin_level;
use thread_core::{Level, State, LEVEL_COUNT};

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
    menu_page: usize,
    tutorial: Option<usize>,
    custom: bool,
    feedback: Option<play::Feedback>,
    transition: f32,
}
impl Game {
    fn new(directory: Option<PathBuf>) -> Self {
        let mut progress = progress::load(&directory);
        let mut level = progress.level(progress.current);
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
            menu_page: 0,
            tutorial,
            custom,
            feedback: None,
            transition: 0.,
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
        self.feedback = None;
        self.transition = 0.65;
        self.level = self.progress.level(index);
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
        self.feedback = None;
        self.transition = 0.;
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
            self.feedback = None;
            self.transition = 0.;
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
    fn transient(&self) -> bool {
        self.feedback.is_some() || self.transition > 0.
    }
    fn redraw(&self) {
        if let Some(gpu) = &self.gpu {
            gpu.request_redraw();
        }
    }
    fn click(&mut self, p: [f64; 2]) {
        let Some(gpu) = &self.gpu else { return };

        let nx = 2. * p[0] as f32 / gpu.config.width as f32 - 1.;
        let ny = 1. - 2. * p[1] as f32 / gpu.config.height as f32;
        if let Some(button) = play::toolbar_hit(nx, ny) {
            if self.menu && button < 2 {
                return;
            }
            match button {
                0 => self.reset(),
                1 => self.undo(),
                2 => {
                    self.menu = !self.menu;
                    self.menu_page = self.progress.current / play::MENU_PAGE_SIZE;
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
            } else if let Some(delta) = play::menu_page_hit(nx, ny) {
                self.menu_page = (self.menu_page as i32 + delta)
                    .clamp(0, ((LEVEL_COUNT - 1) / play::MENU_PAGE_SIZE) as i32)
                    as usize;
                self.redraw();
            } else if let Some(i) = play::menu_hit(play::MENU_PAGE_SIZE, nx, ny) {
                let index = self.menu_page * play::MENU_PAGE_SIZE + i;
                if index < LEVEL_COUNT {
                    self.select_level(index);
                }
            }
            return;
        }
        if self.state.won() {
            if self.animation.is_none() && nx.abs() < 0.55 {
                if (-0.63..-0.35).contains(&ny) {
                    if let Some(next) = self.progress.next_level().filter(|_| !self.custom) {
                        self.select_level(next);
                    } else {
                        self.menu = true;
                        self.menu_page = self.progress.current / play::MENU_PAGE_SIZE;
                        self.redraw();
                    }
                } else if (-0.92..-0.63).contains(&ny) {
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
                if (-0.63..-0.35).contains(&ny) {
                    self.undo()
                } else if (-0.92..-0.63).contains(&ny) {
                    self.reset()
                }
            }
            return;
        }
        if let Some(i) = play::hit(&self.level, nx, ny) {
            let reason = if self
                .tutorial
                .is_some_and(|step| play::TUTORIAL_TAPS[step] != i)
            {
                Some(play::Rejection::Guided)
            } else if !self.state.unlocked(&self.level, i) {
                Some(play::Rejection::Locked)
            } else if self.state.slots.iter().all(Option::is_some) {
                Some(play::Rejection::Full)
            } else {
                None
            };
            if let Some(reason) = reason {
                self.feedback = Some(play::Feedback::new(i, reason));
                self.redraw();
                return;
            }
            self.feedback = None;
            self.transition = 0.;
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
        self.transition = (self.transition - dt).max(0.);
        if let Some(feedback) = &mut self.feedback {
            if !feedback.advance(dt) {
                self.feedback = None;
            }
        }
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

impl App {
    fn frame(&mut self) {
        if self
            .game
            .gpu
            .as_ref()
            .is_some_and(|gpu| gpu.lost.load(Ordering::Acquire))
        {
            if let Some(old) = self.game.gpu.take() {
                if let Some(window) = old.window.clone() {
                    let wake = old.wake.clone();
                    drop(old);
                    self.game.gpu = Some(pollster::block_on(Gpu::new(window, wake)));
                } else {
                    self.game.gpu = Some(old);
                }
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
        if self.game.animation.is_none() && celebration.is_none() && !self.game.transient() {
            self.last_frame = None;
        }
        if let Some(gpu) = &mut self.game.gpu {
            gpu.dirty.store(false, Ordering::Release);
            // Brief UI feedback must not change the mesh detail of every spool.
            if continuous && (self.game.animation.is_some() || celebration.is_some()) {
                gpu.quality.sample(dt);
            }
            gpu.render(Scene {
                level: &self.game.level,
                state: &self.game.state,
                animation: self.game.animation.as_ref(),
                russian: self.game.russian,
                menu: self
                    .game
                    .menu
                    .then_some((&self.game.progress, self.game.menu_page)),
                tutorial: self.game.tutorial,
                feedback: self.game.feedback,
                transition: self.game.transition,
                celebration,
                completion: (self.game.state.won()
                    && self.game.animation.is_none()
                    && !self.game.menu
                    && self.game.tutorial.is_none())
                .then_some(!self.game.custom && self.game.progress.next_level().is_some()),
            });
        }
    }

    fn input(&mut self, app: &android_activity::AndroidApp, slop: f64) {
        use android_activity::{
            input::{InputEvent, MotionAction},
            InputStatus,
        };
        let Ok(mut events) = app.input_events_iter() else {
            return;
        };
        while events.next(|event| {
            let InputEvent::MotionEvent(motion) = event else {
                return InputStatus::Unhandled;
            };
            match motion.action() {
                MotionAction::Down | MotionAction::PointerDown => {
                    let p = motion.pointer_at_index(motion.pointer_index());
                    self.game
                        .taps
                        .start(p.pointer_id() as u64, [p.x() as f64, p.y() as f64]);
                }
                MotionAction::Up | MotionAction::PointerUp => {
                    let p = motion.pointer_at_index(motion.pointer_index());
                    if let Some(pos) = self.game.taps.end(
                        p.pointer_id() as u64,
                        [p.x() as f64, p.y() as f64],
                        slop,
                    ) {
                        self.game.click(pos);
                    }
                }
                MotionAction::Move => {
                    for p in motion.pointers() {
                        self.game.taps.moved(
                            p.pointer_id() as u64,
                            [p.x() as f64, p.y() as f64],
                            slop,
                        );
                    }
                }
                MotionAction::Cancel => {
                    for p in motion.pointers() {
                        self.game.taps.cancel(p.pointer_id() as u64);
                    }
                    self.game.taps.clear();
                }
                _ => return InputStatus::Unhandled,
            }
            InputStatus::Handled
        }) {}
    }
}

#[cfg(target_os = "android")]
pub fn run(android_app: android_activity::AndroidApp) {
    use android_activity::{MainEvent, PollEvent};
    use std::time::Duration;
    let mut app = App {
        game: Game::new(android_app.internal_data_path()),
        last_frame: None,
        celebration: None,
        pacing: play::FramePacing::default(),
    };
    let mut active = false;
    let mut destroyed = false;
    let wake = android_app.create_waker();
    while !destroyed {
        let dirty = app
            .game
            .gpu
            .as_ref()
            .is_some_and(|g| g.dirty.load(Ordering::Acquire));
        let animating =
            app.game.animation.is_some() || app.celebration.is_some() || app.game.transient();
        let timeout = if active && dirty {
            Some(Duration::ZERO)
        } else if active && animating {
            let interval = Duration::from_secs_f64(1. / 60.);
            Some(app.last_frame.map_or(Duration::ZERO, |last| {
                interval.saturating_sub(last.elapsed())
            }))
        } else {
            None
        };
        android_app.poll_events(timeout, |event| match event {
            PollEvent::Main(MainEvent::InitWindow { .. }) => {
                if let Some(window) = android_app.native_window() {
                    let attached = app
                        .game
                        .gpu
                        .as_mut()
                        .is_some_and(|gpu| gpu.attach(window.clone()));
                    if !attached {
                        drop(app.game.gpu.take());
                        app.game.gpu = Some(pollster::block_on(Gpu::new(window, wake.clone())));
                    }
                    active = true;
                    app.frame();
                }
            }
            PollEvent::Main(MainEvent::TerminateWindow { .. }) => {
                if let Some(gpu) = &mut app.game.gpu {
                    gpu.detach();
                }
                app.game.taps.clear();
                app.last_frame = None;
                active = false;
            }
            PollEvent::Main(MainEvent::WindowResized { .. }) => {
                if let (Some(window), Some(gpu)) = (android_app.native_window(), &mut app.game.gpu)
                {
                    gpu.resize(window.width().max(0) as u32, window.height().max(0) as u32);
                    gpu.request_redraw();
                }
            }
            PollEvent::Main(MainEvent::RedrawNeeded { .. }) => {
                if active && app.game.gpu.is_some() {
                    app.frame();
                }
            }
            PollEvent::Main(MainEvent::Resume { .. }) => {
                active = true;
                app.game.receive_import();
                app.game.redraw();
            }
            PollEvent::Main(MainEvent::Pause) => {
                active = false;
                app.game.taps.clear();
                app.last_frame = None;
            }
            PollEvent::Main(MainEvent::GainedFocus) => app.game.receive_import(),
            PollEvent::Main(MainEvent::InputAvailable) => {
                let density = android_app.config().density().unwrap_or(160) as f64 / 160.;
                app.input(&android_app, 12. * density);
            }
            PollEvent::Main(MainEvent::Destroy) => {
                app.game.gpu = None;
                destroyed = true;
            }
            _ => {}
        });
        if !destroyed
            && active
            && app.game.gpu.is_some()
            && (app
                .game
                .gpu
                .as_ref()
                .is_some_and(|g| g.dirty.load(Ordering::Acquire))
                || app.game.animation.is_some()
                || app.celebration.is_some()
                || app.game.transient())
        {
            app.frame();
        }
    }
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
            menu_page: 0,
            tutorial: None,
            custom: false,
            feedback: None,
            transition: 0.,
        }
    }

    #[test]
    fn tutorial_advances_after_a_settled_move() {
        let mut game = host_game();
        game.tutorial = Some(0);
        game.click([0., 0.]);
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
