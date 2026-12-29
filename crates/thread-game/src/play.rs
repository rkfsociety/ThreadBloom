//! Portrait geometry and timing shared by input and rendering.
use thread_core::{Level, State, Thread};

// Reserve the lower 38% for the rack. Draw and hit-test the same cells,
// including the gutter around each mesh. Never scroll or crop the rack.
const RACK_TOP: f32 = -0.15;
const RACK_WIDTH: f32 = 1.86;
const RACK_HEIGHT: f32 = 0.774;
pub fn cell(level: &Level, aspect: f32) -> [f32; 2] {
    let rows = level.rack.len() / level.columns;
    let height = (RACK_HEIGHT / rows as f32).min(RACK_WIDTH * aspect / level.columns as f32);
    [height / aspect, height]
}
/// The mesh is rigid. NDC has unequal pixel units on a portrait screen,
/// so apply just one physical scale and compensate for the viewport.
pub fn spool_shape(_color: u32, scale: f32, aspect: f32, fill: f32) -> [f32; 4] {
    [0., scale / aspect, scale, fill.clamp(0., 1.)]
}

/// Include the partial segment at the live tip, but submit no future turns.
pub fn yarn_segments(fill: f32, steps: u32) -> u32 {
    (fill.clamp(0., 1.) * steps as f32).ceil() as u32
}
pub fn socket(level: &Level, aspect: f32) -> [f32; 4] {
    let [dx, dy] = cell(level, aspect);
    [7., dx * 0.48, dy * 0.48, 0.]
}
pub fn rack(level: &Level, i: usize, aspect: f32) -> [f32; 2] {
    let [dx, dy] = cell(level, aspect);
    let left = -(dx * level.columns as f32) * 0.5;
    [
        left + ((i % level.columns) as f32 + 0.5) * dx,
        RACK_TOP - ((i / level.columns) as f32 + 0.5) * dy,
    ]
}
pub fn hit(level: &Level, x: f32, y: f32, aspect: f32) -> Option<usize> {
    let [dx, dy] = cell(level, aspect);
    let left = -(dx * level.columns as f32) * 0.5;
    let right = -left;
    let bottom = RACK_TOP - dy * (level.rack.len() / level.columns) as f32;
    if !(left..right).contains(&x) || !(bottom..RACK_TOP).contains(&y) {
        return None;
    }
    let col = ((x - left) / dx).floor() as usize;
    let row = ((RACK_TOP - y) / dy).floor() as usize;
    let i = row * level.columns + col;
    (col < level.columns && i < level.rack.len()).then_some(i)
}
pub fn slot(level: &Level, i: usize, aspect: f32) -> [f32; 2] {
    [
        (i as f32 + 0.5 - level.slots as f32 * 0.5) * cell(level, aspect)[0],
        -0.033,
    ]
}
pub fn layout(aspect: f32) -> ([f32; 2], [f32; 2]) {
    let side = (aspect * 0.84).min(0.35);
    ([0., 0.455], [side / aspect, side])
}

/// Screen navigation is independent from the Android lifecycle.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Screen {
    #[default]
    Home,
    Playing,
    Pause,
    Settings,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum MenuAction {
    Continue,
    Settings,
    Home,
    Undo,
    Reset,
    System,
    Russian,
    English,
    Back,
}

pub const PLAY_Y: f32 = -0.68;
pub fn play_pulse(time: f32) -> f32 {
    1.025 - 0.025 * (time * std::f32::consts::PI).cos()
}
pub const PAUSE_BUTTONS: &[(f32, MenuAction)] = &[
    (0.42, MenuAction::Continue),
    (0.14, MenuAction::Settings),
    (-0.14, MenuAction::Home),
    (-0.42, MenuAction::Undo),
    (-0.70, MenuAction::Reset),
];
pub const SETTINGS_BUTTONS: &[(f32, MenuAction)] = &[
    (0.35, MenuAction::System),
    (0.07, MenuAction::Russian),
    (-0.21, MenuAction::English),
    (-0.57, MenuAction::Back),
];

pub fn menu_buttons(screen: Screen) -> &'static [(f32, MenuAction)] {
    match screen {
        Screen::Pause => PAUSE_BUTTONS,
        Screen::Settings => SETTINGS_BUTTONS,
        _ => &[],
    }
}

pub fn menu_action(screen: Screen, x: f32, y: f32) -> Option<MenuAction> {
    if screen == Screen::Home {
        if x.abs() < 0.83 && (y - PLAY_Y).abs() < 0.11 {
            return Some(MenuAction::Continue);
        }
        if (x - 0.75).abs() < 0.23 && (y - 0.89).abs() < 0.085 {
            return Some(MenuAction::Settings);
        }
        return None;
    }
    if x.abs() > 0.72 {
        return None;
    }
    menu_buttons(screen)
        .iter()
        .find_map(|&(cy, action)| ((y - cy).abs() < 0.095).then_some(action))
}

pub fn action_label(action: MenuAction, russian: bool) -> &'static str {
    use MenuAction::*;
    match (action, russian) {
        (Continue, true) => "Продолжить",
        (Continue, false) => "Continue",
        (Settings, true) => "Настройки",
        (Settings, false) => "Settings",
        (Home, true) => "Главное меню",
        (Home, false) => "Main menu",
        (Undo, true) => "Отменить ход",
        (Undo, false) => "Undo",
        (Reset, true) => "Начать заново",
        (Reset, false) => "Restart",
        (System, true) => "Системный",
        (System, false) => "System",
        (Russian, _) => "Русский",
        (English, true) => "English",
        (English, false) => "English",
        (Back, true) => "Назад",
        (Back, false) => "Back",
    }
}

pub fn toolbar_hit(x: f32, y: f32, menu: bool) -> Option<usize> {
    if (y - 0.914).abs() > 0.056 {
        return None;
    }
    if (x - 0.83).abs() <= 0.17 {
        return Some(2);
    }
    if !menu {
        return None;
    }
    [(-0.75, 0), (-0.25, 1), (0.25, 3)]
        .into_iter()
        .find_map(|(center, action)| ((x - center).abs() <= 0.20).then_some(action))
}

/// Presentation of a rack cell after the previous move has settled.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
#[cfg(test)]
pub enum MoveHint {
    Locked,
    Waiting,
    Winds,
    Full,
}

/// The same exposed bottom stitches used by the rules determine immediate winding.
#[cfg(test)]
pub fn winding_colors(level: &Level, state: &State) -> Vec<bool> {
    let mut colors = vec![false; level.palette.len()];
    for col in &state.stacks {
        if let Some(&i) = col.last() {
            if state.exposed(level, i) {
                colors[level.stitches[i].color as usize] = true;
            }
        }
    }
    colors
}

/// Bottom stitches can wind, wait for a dependency, or unlock another stitch/gate.
#[cfg(test)]
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum BottomMarker {
    Available,
    Key,
    Blocked,
}

#[cfg(test)]
pub fn bottom_markers(level: &Level, state: &State) -> Vec<Option<BottomMarker>> {
    let mut keys = std::collections::HashSet::new();
    for gate in &level.obstacles {
        if !state.obstacle_open(level, gate) {
            keys.extend(gate.unlock_after.iter().copied());
        }
    }
    for (i, stitch) in level.stitches.iter().enumerate() {
        if !state.removed[i] {
            keys.extend(stitch.requires.iter().copied());
        }
    }
    let mut markers = vec![None; level.stitches.len()];
    for col in &state.stacks {
        if let Some(&i) = col.last() {
            markers[i] = Some(if !state.exposed(level, i) {
                BottomMarker::Blocked
            } else if keys.contains(&level.stitches[i].id) {
                BottomMarker::Key
            } else {
                BottomMarker::Available
            });
        }
    }
    markers
}

#[cfg(test)]
pub fn move_hint(level: &Level, state: &State, colors: &[bool], i: usize) -> MoveHint {
    if !state.unlocked(level, i) {
        MoveHint::Locked
    } else if state.slots.iter().all(Option::is_some) {
        MoveHint::Full
    } else if level
        .rack_color(i, state.extracted[i])
        .is_some_and(|c| colors[c as usize])
    {
        MoveHint::Winds
    } else {
        MoveHint::Waiting
    }
}

#[cfg(test)]
pub fn slot_risk(state: &State) -> (usize, bool) {
    let occupied = state.slots.iter().filter(|s| s.is_some()).count();
    (occupied, occupied + 1 >= state.slots.len())
}

/// Convert NDC to equal physical units for the Verlet simulation.
fn thread_point(p: [f32; 2], aspect: f32) -> [f32; 2] {
    [p[0] * aspect, p[1]]
}

/// The exact rendered position of the exposed bottom cell, including gravity.
pub fn bottom_position(level: &Level, i: usize, fall: f32, aspect: f32) -> [f32; 2] {
    let (c, s) = layout(aspect);
    let x = (level.column(&level.stitches[i]) as f32 + 0.5) * level.cell_size;
    let y = 1. - (0.5 + fall) * level.cell_size;
    [c[0] + (2. * x - 1.) * s[0], c[1] + (1. - 2. * y) * s[1]]
}

pub fn spool_scale(level: &Level, aspect: f32) -> f32 {
    let [dx, dy] = cell(level, aspect);
    (dy * 0.415)
        .min(dx * aspect * 0.44)
        .min(0.82 * aspect / level.slots as f32)
}
// Fixed simulation step for the wind thread so animation speed never depends
// on the display refresh rate. Backlog beyond the cap is dropped, not replayed.
const WIND_STEP: f32 = 1. / 60.;
/// Maximum verlet substeps applied in a single frame.
const MAX_WIND_SUBSTEPS: usize = 5;
pub enum Phase {
    Flight(usize),
    Wind(usize, Thread),
    Waiting,
}
pub struct Animation {
    pub phase: Phase,
    pub target: usize,
    pub t: f32,
    /// Time accumulated toward the next fixed wind substep.
    acc: f32,
    duration: f32,
}
impl Animation {
    pub fn begin(state: &mut State, l: &Level, i: usize) -> Option<Self> {
        Some(Self {
            target: state.activate(l, i).ok()?,
            phase: Phase::Flight(i),
            t: 0.,
            acc: 0.,
            duration: 0.055,
        })
    }
}

impl Animation {
    fn waiting(target: usize) -> Self {
        Self {
            phase: Phase::Waiting,
            target,
            t: 0.,
            acc: 0.,
            duration: 0.055,
        }
    }

    fn advance_parallel(
        &mut self,
        aspect: f32,
        dt: f32,
        level: &Level,
        falls: &[f32],
        state: &State,
    ) -> Option<usize> {
        match &mut self.phase {
            Phase::Flight(_) => {
                self.t = (self.t + dt.max(0.) / 0.42).min(1.);
                if self.t >= 1. {
                    self.phase = Phase::Waiting;
                    self.t = 0.;
                }
            }
            Phase::Wind(i, thread) => {
                self.t = (self.t + dt.max(0.) / self.duration).min(1.);
                let fall = falls[level.column(&level.stitches[*i])];
                let start = bottom_position(level, *i, fall, aspect);
                let mut end = slot(level, self.target, aspect);
                let spool = state.slots[self.target].as_ref()?;
                let fill = (spool.used as f32 + self.t) / spool.capacity as f32;
                let scale = spool_scale(level, aspect);
                // Project the front of the active turn with the mesh camera.
                end[0] -= scale * 0.037 / aspect;
                end[1] += scale * ((fill - 0.5) * 1.13 * 0.932 - 0.224);
                self.acc = (self.acc + dt.max(0.)).min(WIND_STEP * MAX_WIND_SUBSTEPS as f32);
                let steps = (self.acc / WIND_STEP) as usize;
                self.acc -= steps as f32 * WIND_STEP;
                for _ in 0..steps {
                    thread.step(
                        thread_point(start, aspect),
                        thread_point(end, aspect),
                        WIND_STEP,
                    );
                }
                if self.t >= 1. {
                    let index = *i;
                    self.phase = Phase::Waiting;
                    self.t = 0.;
                    self.acc = 0.;
                    return Some(index);
                }
            }
            Phase::Waiting => {}
        }
        None
    }
}

/// A completed spool leaves its slot immediately while its visual exit finishes.
pub struct Retired {
    pub slot: usize,
    pub spool: thread_core::Spool,
    pub t: f32,
}

/// Each slot owns its flight and at most one exposed column while winding.
#[derive(Default)]
pub struct Animations {
    pub slots: Vec<Option<Animation>>,
    pub falls: Vec<f32>,
    pub retired: Vec<Retired>,
}
impl Animations {
    pub fn is_some(&self) -> bool {
        self.slots.iter().any(Option::is_some)
            || self.falls.iter().any(|&t| t > 0.)
            || !self.retired.is_empty()
    }
    pub fn is_none(&self) -> bool {
        !self.is_some()
    }
    pub fn resume(&mut self, state: &State) {
        self.falls.clear();
        self.retired.clear();
        self.slots = state
            .slots
            .iter()
            .enumerate()
            .map(|(i, s)| s.as_ref().map(|_| Animation::waiting(i)))
            .collect();
    }
    pub fn insert(&mut self, animation: Animation, count: usize) {
        self.slots.resize_with(count, || None);
        let target = animation.target;
        self.slots[target] = Some(animation);
    }
    pub fn tick(
        &mut self,
        state: &mut State,
        level: &Level,
        aspect: f32,
        dt: f32,
    ) -> Vec<crate::progress::Action> {
        let mut events = Vec::new();
        let mut remaining = dt.clamp(0., 0.5);
        while remaining > 0.00001 {
            let step = remaining.min(WIND_STEP);
            self.tick_step(state, level, aspect, step, &mut events);
            remaining -= step;
            if self.is_none() {
                break;
            }
        }
        events
    }

    fn tick_step(
        &mut self,
        state: &mut State,
        level: &Level,
        aspect: f32,
        dt: f32,
        events: &mut Vec<crate::progress::Action>,
    ) {
        use crate::progress::Action;
        for retired in &mut self.retired {
            retired.t += dt.max(0.) / 0.22;
        }
        self.retired.retain(|r| r.t < 1.);
        self.slots.resize_with(state.slots.len(), || None);
        self.falls.resize(level.side(), 0.);
        for fall in &mut self.falls {
            *fall = (*fall - dt.max(0.) / 0.060).max(0.);
        }
        let mut completed = [(0usize, 0usize); 8];
        let mut completed_count = 0;
        for (slot, animation) in self.slots.iter_mut().enumerate() {
            if let Some(a) = animation {
                if let Some(i) = a.advance_parallel(aspect, dt, level, &self.falls, state) {
                    completed[completed_count] = (i, slot);
                    completed_count += 1;
                }
            }
        }
        let completed = &mut completed[..completed_count];
        completed.sort_by_key(|&(i, _)| level.column(&level.stitches[i]));
        for &(i, slot) in completed.iter() {
            let finishing = state.slots[slot]
                .as_ref()
                .filter(|s| s.used + 1 == s.capacity)
                .cloned();
            if state.wind_at(level, i, slot) {
                if let Some(spool) = finishing {
                    self.retired.push(Retired { slot, spool, t: 0. });
                }
                self.falls[level.column(&level.stitches[i])] = 1.;
                events.push(Action::Wind(i, slot));
            }
        }
        for (slot, animation) in self.slots.iter_mut().enumerate() {
            if state.slots[slot].is_none() {
                *animation = None;
            }
        }
        // A winding round is a snapshot, not an independent search per slot.
        // Flights and input still advance during the round.
        if self
            .slots
            .iter()
            .flatten()
            .any(|a| matches!(a.phase, Phase::Wind(..)))
        {
            return;
        }
        let targets = state.winding_targets(level, |slot| {
            self.slots[slot]
                .as_ref()
                .is_none_or(|a| matches!(a.phase, Phase::Waiting))
        });
        // A continuous scan batch commits together in spatial order, even
        // when one slot is winding its first thread. This keeps the cursor
        // identical to the solver and to the persisted Action::Wind sequence.
        let first_thread = targets
            .iter()
            .any(|&(_, slot)| state.slots[slot].as_ref().is_some_and(|s| s.used == 0));
        let synchronized = level.scan_winding && level.parallel_winding;
        for (i, slot) in targets {
            let fall = self.falls[level.column(&level.stitches[i])];
            let start = bottom_position(level, i, fall, aspect);
            self.slots[slot] = Some(Animation {
                phase: Phase::Wind(
                    i,
                    Thread::new(
                        thread_point(start, aspect),
                        thread_point(self::slot(level, slot, aspect), aspect),
                        12,
                    ),
                ),
                target: slot,
                t: 0.,
                acc: 0.,
                duration: if (synchronized && first_thread)
                    || state.slots[slot].as_ref().is_some_and(|s| s.used == 0)
                {
                    0.18
                } else if level.side() > 64 {
                    0.035
                } else {
                    0.055
                },
            });
        }
        for animation in &mut self.slots {
            if animation
                .as_ref()
                .is_some_and(|a| matches!(a.phase, Phase::Waiting))
            {
                *animation = None;
            }
        }
    }
}
/// Wall-clock pacing of consecutive animated frames, excluding idle intervals.
#[derive(Default)]
pub struct FramePacing {
    count: u32,
    total: f32,
    worst: f32,
    run_count: u32,
    run_total: f32,
    run_worst: f32,
    // 2 ms buckets; final bucket includes all intervals >= 62 ms.
    run_histogram: [u32; 32],
    run_late: u32,
}
impl FramePacing {
    pub fn sample(&mut self, dt: f32) -> Option<(f32, f32)> {
        self.count += 1;
        self.total += dt;
        self.worst = self.worst.max(dt);
        self.run_count += 1;
        self.run_total += dt;
        self.run_worst = self.run_worst.max(dt);
        let bucket = ((dt * 500.) as usize).min(self.run_histogram.len() - 1);
        self.run_histogram[bucket] += 1;
        self.run_late += u32::from(dt > 1. / 60.);
        if self.count < 120 {
            return None;
        }
        let result = (self.total / self.count as f32, self.worst);
        self.count = 0;
        self.total = 0.;
        self.worst = 0.;
        Some(result)
    }
    pub fn finish(&mut self) -> Option<(u32, f32, f32, u32, u32)> {
        let result = if self.run_count == 0 {
            None
        } else {
            let target = (self.run_count * 95).div_ceil(100);
            let mut seen = 0;
            let p95 = self
                .run_histogram
                .iter()
                .position(|&n| {
                    seen += n;
                    seen >= target
                })
                .unwrap_or(31) as u32;
            Some((
                self.run_count,
                self.run_total / self.run_count as f32,
                self.run_worst,
                p95 * 2,
                self.run_late,
            ))
        };
        *self = Self::default();
        result
    }
}

/// Count only consecutive animated frames, never idle or suspended time.
#[derive(Default)]
pub struct Quality {
    pub reduced: bool,
    streak: u8,
}
impl Quality {
    pub fn sample(&mut self, dt: f32) {
        let switch = if self.reduced { dt < 0.020 } else { dt > 0.028 };
        if switch {
            self.streak += 1;
            let threshold = if self.reduced {
                60
            } else if dt > 0.10 {
                2
            } else {
                12
            };
            if self.streak >= threshold {
                self.reduced = !self.reduced;
                self.streak = 0;
            }
        } else {
            self.streak = 0;
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn yarn_draw_includes_only_segments_up_to_the_live_tip() {
        for steps in [320, 480] {
            assert_eq!(yarn_segments(0., steps), 0);
            assert_eq!(yarn_segments(1., steps), steps);
            assert_eq!(yarn_segments(-1., steps), 0);
            assert_eq!(yarn_segments(2., steps), steps);
            assert_eq!(yarn_segments(0.5, steps), steps / 2);
            assert_eq!(
                yarn_segments(0.5 + 0.1 / steps as f32, steps),
                steps / 2 + 1
            );
        }
    }
    #[test]
    fn navigation_buttons_have_matching_hit_areas() {
        for screen in [Screen::Home, Screen::Pause, Screen::Settings] {
            for &(y, action) in menu_buttons(screen) {
                assert_eq!(menu_action(screen, 0., y), Some(action));
                assert_eq!(menu_action(screen, 0.9, y), None);
                assert!(!action_label(action, true).is_empty());
                assert!(!action_label(action, false).is_empty());
            }
        }
        assert_eq!(Screen::default(), Screen::Home);
    }
    #[test]
    fn bottom_markers_distinguish_keys_and_blocked_stitches() {
        let mut level = thread_core::revision_one_level(0);
        level.obstacles.clear();
        for stitch in &mut level.stitches {
            stitch.requires.clear();
        }
        let state = State::new(&level);
        let key = *state.stacks[0].last().unwrap();
        let blocked = *state.stacks[1].last().unwrap();
        let key_id = level.stitches[key].id;
        level.stitches[blocked].requires.push(key_id);
        let state = State::new(&level);
        let markers = bottom_markers(&level, &state);
        assert_eq!(markers[key], Some(BottomMarker::Key));
        assert_eq!(markers[blocked], Some(BottomMarker::Blocked));
        let other = *state.stacks[2].last().unwrap();
        assert_eq!(markers[other], Some(BottomMarker::Available));
    }
    #[test]
    fn hints_follow_exposed_bottom_stitches_and_slot_capacity() {
        let level = thread_core::revision_one_level(0);
        let mut state = State::new(&level);
        let colors = winding_colors(&level, &state);
        assert!(colors.iter().any(|&v| v));
        assert_eq!(
            move_hint(&level, &state, &colors, level.columns),
            MoveHint::Locked
        );
        let i = (0..level.columns)
            .find(|&i| colors[level.rack[i] as usize])
            .unwrap();
        assert_eq!(move_hint(&level, &state, &colors, i), MoveHint::Winds);
        let waiting = vec![false; level.palette.len()];
        assert_eq!(move_hint(&level, &state, &waiting, i), MoveHint::Waiting);
        state.slots.fill(Some(thread_core::Spool {
            color: 0,
            used: 0,
            capacity: 1,
        }));
        assert_eq!(slot_risk(&state), (level.slots, true));
        assert_eq!(move_hint(&level, &state, &colors, i), MoveHint::Full);
    }

    #[test]
    fn home_and_picture_fit_portrait_surfaces() {
        assert_eq!(menu_action(Screen::Home, 0., 0.48), None);
        assert_eq!(menu_action(Screen::Home, 0., 0.08), None);
        assert_eq!(
            menu_action(Screen::Home, 0., PLAY_Y),
            Some(MenuAction::Continue)
        );
        assert_eq!(
            menu_action(Screen::Home, 0.75, 0.89),
            Some(MenuAction::Settings)
        );
        assert!((play_pulse(0.) - 1.).abs() < 0.0001);
        assert!((play_pulse(1.) - 1.05).abs() < 0.0001);
        assert!((play_pulse(2.) - 1.).abs() < 0.0001);
        assert_eq!(toolbar_hit(0., 0.83, false), None);
        assert_eq!(toolbar_hit(0.76, 0.914, false), Some(2));
        for (x, action) in [(-0.75, 0), (-0.25, 1), (0.25, 3)] {
            assert_eq!(toolbar_hit(x, 0.914, false), None);
            assert_eq!(toolbar_hit(x, 0.914, true), Some(action));
        }
        for aspect in [360. / 640., 720. / 1440., 1080. / 2400.] {
            let ([_, y], [w, h]) = layout(aspect);
            assert!(w * 1.045 < 1.);
            assert!(y + h * 1.045 < 0.88);
            assert!(y - h * 1.045 > 0.0);
            assert!((w * aspect - h).abs() < 0.00001);
        }
        let level = thread_core::revision_one_level(0);
        let mut state = State::new(&level);
        for i in 0..level.rack.len() {
            state.take(&level, i).unwrap();
        }
        assert!(state.won());
    }
    #[test]
    fn pacing_reports_measured_intervals_and_resets() {
        let mut pacing = FramePacing::default();
        for _ in 0..119 {
            assert!(pacing.sample(0.01).is_none());
        }
        let (mean, worst) = pacing.sample(0.03).unwrap();
        assert!((mean - 0.0101667).abs() < 0.00001);
        assert_eq!(worst, 0.03);
        assert!(pacing.sample(0.01).is_none());
        let (frames, mean, worst, p95_bucket, late) = pacing.finish().unwrap();
        assert_eq!(frames, 121);
        assert_eq!(p95_bucket, 10);
        assert_eq!(late, 1);
        assert!((mean - 0.0101653).abs() < 0.00001);
        assert_eq!(worst, 0.03);
        assert!(pacing.finish().is_none());
    }
    #[test]
    fn detail_ignores_spikes_and_recovers_after_sustained_fast_frames() {
        let mut q = Quality::default();
        for _ in 0..30 {
            q.sample(0.04);
            q.sample(0.017);
        }
        assert!(!q.reduced);
        for _ in 0..12 {
            q.sample(0.033);
        }
        assert!(q.reduced);
        for _ in 0..59 {
            q.sample(0.017);
        }
        assert!(q.reduced);
        q.sample(0.017);
        assert!(!q.reduced);
    }
    #[test]
    fn opening_geometry_matches_the_portrait_trays() {
        for aspect in [360. / 640., 720. / 1600., 1080. / 2400.] {
            for index in 0..thread_core::LEVEL_COUNT {
                let level = thread_core::builtin_level(index);
                let state = State::new(&level);
                let [dx, dy] = cell(&level, aspect);
                let [_, w, h, _] = socket(&level, aspect);
                assert!(2. * w <= dx && 2. * h <= dy);
                for i in 0..level.rack.len() {
                    assert_eq!(state.unlocked(&level, i), i < level.columns);
                }
                for i in 0..level.slots {
                    let [x, y] = slot(&level, i, aspect);
                    assert!(x.abs() + w < 0.92 && y - h > -0.10 && y + h < 0.03);
                    if i > 0 {
                        assert!((x - slot(&level, i - 1, aspect)[0] - dx).abs() < 0.00001);
                    }
                }
            }
        }
    }

    #[test]
    fn board_texels_and_rack_cells_are_square_on_portrait_screens() {
        for aspect in [360. / 900., 360. / 800., 360. / 640., 720. / 1600.] {
            for index in 0..thread_core::LEVEL_COUNT {
                let level = thread_core::builtin_level(index);
                let [dx, dy] = cell(&level, aspect);
                assert!((dx * aspect - dy).abs() < 0.000001);
                assert!(dx * level.columns as f32 <= RACK_WIDTH + 0.000001);
                assert!(dy * (level.rack.len() / level.columns) as f32 <= RACK_HEIGHT + 0.000001);
                let (center, size) = layout(aspect);
                assert!((size[0] * aspect - size[1]).abs() < 0.000001);
                assert_eq!(center, [0., 0.455]);
                assert!(size[0] * aspect / level.side() as f32 > 0.);
            }
        }
    }

    #[test]
    fn spool_pixel_scale_is_uniform_in_rack_flight_and_slots() {
        for (width, height) in [(360., 640.), (720., 1440.), (1080., 2400.)] {
            let aspect = width / height;
            for step in 0..=20 {
                let t = step as f32 / 20.;
                let scale = 0.032 + (0.068 - 0.032) * t;
                let empty = spool_shape(1, scale, aspect, 0.);
                let full = spool_shape(1, scale, aspect, 1.);
                assert_eq!(&empty[..3], &full[..3]);
                assert!((empty[1] * width - empty[2] * height).abs() < 0.0001);
            }
        }
    }
    #[test]
    fn every_rack_cell_fits_and_accepts_touch_near_its_edges() {
        for (n, (w, h)) in [(8, 8), (8, 9), (9, 9), (10, 10)].into_iter().enumerate() {
            let l = thread_core::revision_one_level(n);
            assert_eq!((l.columns, l.rack.len(), l.slots), (w, w * h, 5));
            for (width, height) in [(360., 640.), (720., 1440.), (1080., 2400.)] {
                let aspect = width / height;
                let [dx, dy] = cell(&l, aspect);
                for i in 0..l.rack.len() {
                    let [x, y] = rack(&l, i, aspect);
                    for sx in [-0.43, 0., 0.43] {
                        for sy in [-0.43, 0., 0.43] {
                            let px = ((1. + x + dx * sx) * width / 2.).round();
                            let py = ((1. - y - dy * sy) * height / 2.).round();
                            assert!(px > 0. && px < width && py > 0. && py < height);
                            assert_eq!(
                                hit(&l, px * 2. / width - 1., 1. - py * 2. / height, aspect),
                                Some(i)
                            );
                        }
                    }
                }
            }
        }
    }
    #[test]
    fn each_winding_thread_starts_at_its_actual_falling_column() {
        let level = thread_core::builtin_level(3);
        let state = State::new(&level);
        let a = *state.stacks[0].last().unwrap();
        let b = *state.stacks[11].last().unwrap();
        let aspect = 0.5;
        let left = bottom_position(&level, a, 0., aspect);
        let right = bottom_position(&level, b, 0., aspect);
        assert!(left[0] < right[0]);
        assert_eq!(left[1], right[1]);
        let raised = bottom_position(&level, a, 1., aspect);
        assert_eq!(raised[0], left[0]);
        assert!(raised[1] > left[1]);
        let yarn = Thread::new(
            thread_point(raised, aspect),
            thread_point(slot(&level, 0, aspect), aspect),
            12,
        );
        assert_eq!(yarn.particles[0].position, thread_point(raised, aspect));
        for level_index in 0..thread_core::LEVEL_COUNT {
            let level = thread_core::builtin_level(level_index);
            let scale = spool_scale(&level, aspect);
            assert_eq!(
                spool_shape(0, scale, aspect, 0.)[..3],
                spool_shape(1, scale, aspect, 1.)[..3]
            );
        }
    }

    #[test]
    fn concurrent_flights_wind_and_replay() {
        let level = thread_core::revision_one_level(0);
        let mut state = State::new(&level);
        let mut animations = Animations::default();
        let mut actions = Vec::new();
        for cell in [0, 1, 8] {
            let animation = Animation::begin(&mut state, &level, cell).unwrap();
            assert!(matches!(animation.phase, Phase::Flight(i) if i == cell));
            animations.insert(animation, level.slots);
            actions.push(crate::progress::Action::Tap(cell));
        }
        assert_eq!(animations.slots.iter().flatten().count(), 3);
        for _ in 0..10000 {
            actions.extend(animations.tick(&mut state, &level, 0.5, 1. / 60.));
            if animations.is_none() {
                break;
            }
        }
        assert!(animations.is_none());
        let (replayed, history) = crate::progress::replay_actions(&level, &actions).unwrap();
        assert_eq!(state, replayed);
        assert_eq!(history.len(), 3);
        assert!(actions
            .iter()
            .any(|a| matches!(a, crate::progress::Action::Wind(..))));
        let mut progress = crate::progress::Progress {
            moves: vec![0, 1, 8],
            ..Default::default()
        };
        let (restored, _) = crate::progress::restore(&level, &mut progress);
        let mut resumed = Animations::default();
        resumed.resume(&restored);
        assert!(resumed.is_none());
    }

    #[test]
    fn certified_campaign_paths_win_with_client_scheduling() {
        for index in 0..thread_core::LEVEL_COUNT {
            let level = thread_core::builtin_level(index);
            let mut state = State::new(&level);
            let mut animations = Animations::default();
            let mut solver_state = State::new(&level);
            for cell in thread_core::solve(&level, 1000).unwrap() {
                solver_state.take(&level, cell).unwrap();
                let animation = Animation::begin(&mut state, &level, cell)
                    .unwrap_or_else(|| panic!("client rejected level {index}, cell {cell}"));
                animations.insert(animation, level.slots);
                for _ in 0..10000 {
                    animations.tick(&mut state, &level, 0.5, 1.);
                    if animations.is_none() {
                        break;
                    }
                }
                assert!(animations.is_none());
                assert_eq!(
                    state, solver_state,
                    "client cursor or state diverged at {index}"
                );
            }
            assert!(state.won(), "client scheduling failed for level {index}");
            assert!(state.slots.iter().all(Option::is_none));
        }
    }

    #[test]
    fn winding_preserves_rims_and_handles_parallel_fills() {
        for slots in [1, 5, 8] {
            for capacity in [30, 32, 45, 64, 128] {
                for tick in 0..=capacity * 4 {
                    for slot in 0..slots {
                        let t = (tick + slot) as f32 / (capacity * 4) as f32;
                        let shape = spool_shape(slot, 0.05, 0.45, t);
                        let y = (shape[3] - 0.5) * 1.13;
                        assert!(y.abs() + 0.029 < 0.60);
                        assert_eq!(shape[2], 0.05);
                        assert_eq!(shape[3], t.min(1.));
                    }
                }
            }
        }
    }

    #[test]
    fn winding_catches_up_after_slow_frames() {
        let level = thread_core::builtin_level(0);
        let mut fast = State::new(&level);
        let mut slow = fast.clone();
        let mut fast_animation = Animations::default();
        let mut slow_animation = Animations::default();
        fast_animation.insert(Animation::begin(&mut fast, &level, 0).unwrap(), level.slots);
        slow_animation.insert(Animation::begin(&mut slow, &level, 0).unwrap(), level.slots);
        for _ in 0..240 {
            fast_animation.tick(&mut fast, &level, 0.5, 1. / 60.);
        }
        for _ in 0..8 {
            slow_animation.tick(&mut slow, &level, 0.5, 0.5);
        }
        assert!(fast_animation.is_none() && slow_animation.is_none());
        assert_eq!(fast, slow);
    }
}
