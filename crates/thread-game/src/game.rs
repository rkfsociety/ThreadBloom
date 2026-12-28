//! ThreadBloom GPU client. The rules remain in thread-core.
use crate::{
    play::{self, Animation, Animations},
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
    animation: Animations,
    russian: bool,
    system_language: Option<String>,
    progress: progress::Progress,
    directory: Option<PathBuf>,
    screen: play::Screen,
    return_screen: play::Screen,
    map_scroll: f32,
    map_target: f32,
    map_clock: f32,
    map_drag: Option<(u64, f64)>,
    unlock_flash: Vec<f32>,
    victory_elapsed: f32,
    custom: bool,
    feedback: Option<play::Feedback>,
    transition: f32,
    save_elapsed: f32,
}
impl Game {
    fn new(directory: Option<PathBuf>, system_language: Option<String>) -> Self {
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
            progress::restore(&level, &mut progress)
        };
        progress.russian = progress.language.russian(system_language.as_deref());
        eprintln!(
            "ThreadBloom locale: {:?}, system={:?}, russian={}",
            progress.language, system_language, progress.russian
        );
        let mut animation = Animations::default();
        animation.resume(&state);
        let map_scroll = progress.current_unfinished().unwrap_or(LEVEL_COUNT - 1) as f32;
        Self {
            level,
            state,
            history,
            gpu: None,
            taps: TapTracker::default(),
            animation,
            russian: progress.russian,
            system_language,
            progress,
            directory,
            screen: play::Screen::Home,
            return_screen: play::Screen::Home,
            map_scroll,
            map_target: map_scroll,
            map_clock: 0.,
            map_drag: None,
            unlock_flash: Vec::new(),
            victory_elapsed: 0.,
            custom,
            feedback: None,
            transition: 0.,
            save_elapsed: 0.,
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
            self.reset();
        }
    }
    fn refresh_language(&mut self, system_language: Option<String>) {
        self.system_language = system_language;
        self.russian = self
            .progress
            .language
            .russian(self.system_language.as_deref());
        self.progress.russian = self.russian;
        eprintln!(
            "ThreadBloom locale: {:?}, system={:?}, russian={}",
            self.progress.language, self.system_language, self.russian
        );
        self.redraw();
    }
    fn persist(&self) {
        progress::save(&self.directory, &self.progress);
    }
    fn select_level(&mut self, index: usize) {
        if index >= self.progress.unlocked {
            return;
        }
        if index == self.progress.current && !self.custom {
            self.screen = play::Screen::Playing;
            self.redraw();
            return;
        }
        if index != self.progress.current {
            self.progress.saved_moves.insert(
                self.progress.current,
                std::mem::take(&mut self.progress.moves),
            );
            if let Some(actions) = self.progress.actions.take() {
                self.progress
                    .saved_actions
                    .insert(self.progress.current, actions);
            }
            self.progress.current = index;
            self.progress.moves = self.progress.saved_moves.remove(&index).unwrap_or_default();
            self.progress.actions = self.progress.saved_actions.remove(&index);
        }
        self.feedback = None;
        self.unlock_flash.clear();
        self.victory_elapsed = 0.;
        self.transition = 0.65;
        self.level = self.progress.level(index);
        self.custom = false;
        self.screen = play::Screen::Playing;
        let (state, history) = progress::restore(&self.level, &mut self.progress);
        self.state = state;
        self.history = history;
        self.animation.resume(&self.state);
        self.persist();
        self.redraw();
    }
    fn open_map(&mut self, animate: bool) {
        self.screen = play::Screen::Home;
        self.map_target = self
            .progress
            .current_unfinished()
            .unwrap_or(LEVEL_COUNT - 1) as f32;
        self.map_scroll = if animate {
            self.progress.current as f32
        } else {
            self.map_target
        };
        self.map_clock = 0.;
        self.victory_elapsed = 0.;
        self.map_drag = None;
        self.redraw();
    }
    fn reset(&mut self) {
        self.feedback = None;
        self.unlock_flash.clear();
        self.victory_elapsed = 0.;
        self.transition = 0.;
        self.state = State::new(&self.level);
        self.history.clear();
        self.screen = play::Screen::Playing;
        self.animation = Animations::default();
        if !self.custom {
            self.progress.moves.clear();
            self.progress.actions = Some(Vec::new());
            self.persist();
        }
        self.redraw();
    }
    fn undo(&mut self) {
        if let Some(state) = self.history.pop() {
            self.feedback = None;
            self.unlock_flash.clear();
            self.transition = 0.;
            self.state = state;
            self.animation.resume(&self.state);
            if !self.custom {
                self.progress.moves.pop();
                if let Some(actions) = &mut self.progress.actions {
                    if let Some(i) = actions
                        .iter()
                        .rposition(|a| matches!(a, progress::Action::Tap(_)))
                    {
                        actions.truncate(i);
                    }
                }
                self.persist();
            }
            self.redraw();
        }
    }
    fn is_animating(&self) -> bool {
        self.screen == play::Screen::Playing && self.animation.is_some()
    }
    fn transient(&self) -> bool {
        self.screen == play::Screen::Home
            || (self.screen == play::Screen::Playing
                && (self.feedback.is_some()
                    || self.transition > 0.
                    || self.unlock_flash.iter().any(|&t| t > 0.)
                    || (self.state.won() && !self.custom)))
    }
    fn redraw(&self) {
        if let Some(gpu) = &self.gpu {
            gpu.request_redraw();
        }
    }
    fn back(&mut self) {
        if self.screen == play::Screen::Settings && self.return_screen == play::Screen::Home {
            self.open_map(false);
            return;
        }
        self.screen = match self.screen {
            play::Screen::Playing => play::Screen::Pause,
            play::Screen::Pause => play::Screen::Playing,
            play::Screen::Settings => self.return_screen,
            play::Screen::Home => play::Screen::Home,
        };
        self.redraw();
    }
    fn click(&mut self, p: [f64; 2]) {
        let Some(gpu) = &self.gpu else { return };

        let nx = 2. * p[0] as f32 / gpu.config.width as f32 - 1.;
        let ny = 1. - 2. * p[1] as f32 / gpu.config.height as f32;
        use play::{MenuAction, Screen};
        if self.screen == Screen::Playing && play::toolbar_hit(nx, ny, false).is_some() {
            self.screen = Screen::Pause;
            self.redraw();
            return;
        }
        if self.screen != Screen::Playing {
            if let Some(action) = play::menu_action(self.screen, nx, ny) {
                match action {
                    MenuAction::Continue => {
                        if self.screen == Screen::Home {
                            if let Some(index) = self.progress.current_unfinished() {
                                self.select_level(index);
                            }
                        } else {
                            self.screen = Screen::Playing;
                        }
                    }
                    MenuAction::Settings => {
                        self.return_screen = self.screen;
                        self.screen = Screen::Settings;
                    }
                    MenuAction::Home => self.open_map(false),
                    MenuAction::Back => {
                        if self.return_screen == Screen::Home {
                            self.open_map(false);
                        } else {
                            self.screen = self.return_screen;
                        }
                    }
                    MenuAction::Undo => {
                        self.screen = Screen::Playing;
                        self.undo();
                    }
                    MenuAction::Reset => self.reset(),
                    MenuAction::System | MenuAction::Russian | MenuAction::English => {
                        self.progress.language = match action {
                            MenuAction::System => progress::Language::System,
                            MenuAction::Russian => progress::Language::Russian,
                            _ => progress::Language::English,
                        };
                        self.refresh_language(self.system_language.clone());
                        self.persist();
                    }
                }
                self.redraw();
            }
            return;
        }
        if self.state.won() {
            if self.animation.is_none() && nx.abs() < 0.55 && (-0.63..-0.35).contains(&ny) {
                self.open_map(true);
            }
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
            let reason = if !self.state.unlocked(&self.level, i) {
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
                self.unlock_flash.resize(self.level.rack.len(), 0.);
                for (cell, flash) in self.unlock_flash.iter_mut().enumerate() {
                    if !before.unlocked(&self.level, cell) && self.state.unlocked(&self.level, cell)
                    {
                        *flash = 0.32;
                    }
                }
                self.history.push(before);
                if !self.custom {
                    self.progress.moves.push(i);
                    self.progress
                        .actions
                        .get_or_insert_with(Vec::new)
                        .push(progress::Action::Tap(i));
                    self.persist();
                }
                self.animation.insert(animation, self.level.slots);
                self.redraw();
            }
        }
    }
    fn tick(&mut self, dt: f32) {
        if self.screen == play::Screen::Home {
            self.map_clock = (self.map_clock + dt) % 2.;
            if self.map_drag.is_none() {
                let delta = self.map_target - self.map_scroll;
                self.map_scroll += delta * (dt * 9.).min(1.);
                if delta.abs() < 0.001 {
                    self.map_scroll = self.map_target;
                }
            }
            return;
        }
        if self.screen != play::Screen::Playing {
            return;
        }
        self.save_elapsed += dt;
        for flash in &mut self.unlock_flash {
            *flash = (*flash - dt).max(0.);
        }
        self.transition = (self.transition - dt).max(0.);
        if let Some(feedback) = &mut self.feedback {
            if !feedback.advance(dt) {
                self.feedback = None;
            }
        }
        let Some(gpu) = &self.gpu else { return };
        let aspect = gpu.config.width as f32 / gpu.config.height as f32;
        if self.animation.is_none() {
            if self.state.won() && !self.custom {
                self.victory_elapsed += dt;
                if self.victory_elapsed >= 4. {
                    self.open_map(true);
                }
            }
            return;
        }
        let events = self
            .animation
            .tick(&mut self.state, &self.level, aspect, dt);
        if !self.custom {
            if let Some(actions) = &mut self.progress.actions {
                actions.extend(events.iter().copied());
            }
        }
        if self.animation.is_none() {
            if self.state.won() && !self.custom {
                self.progress.complete();
                self.persist();
            }
            if !self.custom {
                self.persist();
            }
        } else if !self.custom && !events.is_empty() && self.save_elapsed >= 1. {
            self.persist();
            self.save_elapsed = 0.;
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
        if continuous && self.game.is_animating() {
            if let Some((mean, worst)) = elapsed.and_then(|dt| self.pacing.sample(dt)) {
                eprintln!(
                    "ThreadBloom frame pacing: mean {:.2} ms, worst {:.2} ms",
                    mean * 1000.,
                    worst * 1000.
                );
            }
        }
        let dt = elapsed.unwrap_or(1. / 60.).min(0.5);
        let was_animating = self.game.is_animating();
        self.game.tick(dt);
        if was_animating && !self.game.is_animating() {
            if let Some((frames, mean, worst, p95_bucket, late)) = self.pacing.finish() {
                eprintln!(
                    "ThreadBloom animation pacing: {frames} frames, mean {:.2} ms, worst {:.2} ms, p95 bucket {} ms, over 16.67 ms: {late}/{frames}",
                    mean * 1000.,
                    worst * 1000.,
                    if p95_bucket == 62 { "62+".to_owned() } else { format!("{p95_bucket}–{}",p95_bucket+2) }
                );
            }
        }
        if was_animating && !self.game.is_animating() && self.game.state.won() {
            self.celebration = Some(now);
        }
        let celebration = self.celebration.and_then(|start| {
            let t = (now - start).as_secs_f32() / 1.2;
            (t < 1.).then_some(t)
        });
        if celebration.is_none() {
            self.celebration = None;
        }
        if !self.game.is_animating() && celebration.is_none() && !self.game.transient() {
            self.last_frame = None;
        }
        let animating = self.game.is_animating();
        if let Some(gpu) = &mut self.game.gpu {
            gpu.dirty.store(false, Ordering::Release);
            // Brief UI feedback must not change the mesh detail of every spool.
            if continuous && (animating || celebration.is_some()) {
                gpu.quality.sample(dt);
            }
            gpu.render(Scene {
                level: &self.game.level,
                state: &self.game.state,
                animations: &self.game.animation.slots,
                falls: &self.game.animation.falls,
                retired: &self.game.animation.retired,
                russian: self.game.russian,
                screen: self.game.screen,
                progress: &self.game.progress,
                map_scroll: self.game.map_scroll,
                map_clock: self.game.map_clock,
                unlock_flash: &self.game.unlock_flash,
                feedback: self.game.feedback,
                transition: self.game.transition,
                celebration,
                completion: (self.game.state.won()
                    && !animating
                    && self.game.screen == play::Screen::Playing)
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
            if let InputEvent::KeyEvent(key) = event {
                use android_activity::input::{KeyAction, Keycode};
                if key.key_code() == Keycode::Back {
                    if key.action() == KeyAction::Up {
                        self.game.back();
                    }
                    return InputStatus::Handled;
                }
                return InputStatus::Unhandled;
            }
            let InputEvent::MotionEvent(motion) = event else {
                return InputStatus::Unhandled;
            };
            match motion.action() {
                MotionAction::Down | MotionAction::PointerDown => {
                    let p = motion.pointer_at_index(motion.pointer_index());
                    if self.game.screen == play::Screen::Home
                        && self.game.map_drag.is_none()
                        && matches!(motion.action(), MotionAction::Down)
                    {
                        if let Some(gpu) = &self.game.gpu {
                            let y = 1. - 2. * p.y() / gpu.config.height as f32;
                            if (-0.62..0.74).contains(&y) {
                                self.game.map_drag = Some((p.pointer_id() as u64, p.y() as f64));
                            }
                        }
                    }
                    self.game
                        .taps
                        .start(p.pointer_id() as u64, [p.x() as f64, p.y() as f64]);
                }
                MotionAction::Up | MotionAction::PointerUp => {
                    let p = motion.pointer_at_index(motion.pointer_index());
                    if self
                        .game
                        .map_drag
                        .is_some_and(|(id, _)| id == p.pointer_id() as u64)
                    {
                        self.game.map_drag = None;
                    }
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
                        if let Some((id, previous)) = self.game.map_drag {
                            if id == p.pointer_id() as u64 {
                                if let Some(gpu) = &self.game.gpu {
                                    let delta = (p.y() as f64 - previous) as f32 * 2.
                                        / gpu.config.height as f32
                                        / play::MAP_SPACING;
                                    self.game.map_scroll = (self.game.map_scroll + delta)
                                        .clamp(0., (LEVEL_COUNT - 1) as f32);
                                    self.game.map_target = self.game.map_scroll;
                                    self.game.map_drag = Some((id, p.y() as f64));
                                }
                            }
                        }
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
                    self.game.map_drag = None;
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
        game: Game::new(
            android_app.internal_data_path(),
            android_app.config().language(),
        ),
        last_frame: None,
        celebration: None,
        pacing: play::FramePacing::default(),
    };
    let mut active = false;
    let mut destroyed = false;
    let wake = android_app.create_waker();
    while !destroyed {
        let frame_interval = Duration::from_secs_f64(if app.game.screen == play::Screen::Home {
            1. / 30.
        } else {
            1. / 60.
        });
        let dirty = app
            .game
            .gpu
            .as_ref()
            .is_some_and(|g| g.dirty.load(Ordering::Acquire));
        let animating =
            app.game.is_animating() || app.celebration.is_some() || app.game.transient();
        let timeout = if active && dirty {
            Some(Duration::ZERO)
        } else if active && animating {
            Some(app.last_frame.map_or(Duration::ZERO, |last| {
                frame_interval.saturating_sub(last.elapsed())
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
                app.game.map_drag = None;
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
                app.game.refresh_language(android_app.config().language());
                app.game.receive_import();
                app.game.redraw();
            }
            PollEvent::Main(MainEvent::Pause) => {
                app.game.persist();
                active = false;
                app.game.taps.clear();
                app.game.map_drag = None;
                app.last_frame = None;
            }
            PollEvent::Main(MainEvent::ConfigChanged { .. }) => {
                app.game.refresh_language(android_app.config().language());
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
                || ((app.game.is_animating() || app.celebration.is_some() || app.game.transient())
                    && app
                        .last_frame
                        .is_none_or(|last| last.elapsed() >= frame_interval)))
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
            animation: Animations::default(),
            russian: false,
            system_language: None,
            progress: progress::load(&None),
            directory: None,
            screen: play::Screen::Home,
            return_screen: play::Screen::Home,
            map_scroll: 0.,
            map_target: 0.,
            map_clock: 0.,
            map_drag: None,
            unlock_flash: Vec::new(),
            victory_elapsed: 0.,
            custom: false,
            feedback: None,
            transition: 0.,
            save_elapsed: 0.,
        }
    }

    #[test]
    fn concurrent_taps_are_undoable() {
        let mut game = host_game();
        for cell in [0, 1, 8] {
            let animation = Animation::begin(&mut game.state, &game.level, cell).unwrap();
            game.history.push(State::new(&game.level));
            game.animation.insert(animation, game.level.slots);
        }
        assert!(game.animation.is_some());
        game.undo();
        assert!(game.animation.is_none());
    }

    #[test]
    fn reset_clears_history_menu_and_animation() {
        let mut game = host_game();
        game.screen = play::Screen::Pause;
        game.history.push(game.state.clone());
        game.reset();
        assert!(game.history.is_empty());
        assert_eq!(game.screen, play::Screen::Playing);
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
