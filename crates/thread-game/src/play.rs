//! Portrait geometry and timing shared by input and rendering.
use thread_core::{Level, State, Thread};

// Reserve the lower 38% for the rack. Draw and hit-test the same cells,
// including the gutter around each mesh. Never scroll or crop the rack.
const LEFT: f32 = -0.96;
const TOP: f32 = -0.19;
pub fn cell(level: &Level) -> [f32; 2] {
    [
        1.92 / level.columns as f32,
        0.758 / (level.rack.len() / level.columns) as f32,
    ]
}
/// The mesh is rigid. NDC has unequal pixel units on a portrait screen,
/// so apply just one physical scale and compensate for the viewport.
pub fn spool_shape(color: u32, scale: f32, aspect: f32, fill: f32) -> [f32; 4] {
    [color as f32, scale / aspect, scale, fill.clamp(0., 1.)]
}
pub fn rack(level: &Level, i: usize) -> [f32; 2] {
    let [dx, dy] = cell(level);
    [
        LEFT + ((i % level.columns) as f32 + 0.5) * dx,
        TOP - ((i / level.columns) as f32 + 0.5) * dy,
    ]
}
pub fn hit(level: &Level, x: f32, y: f32) -> Option<usize> {
    let [dx, dy] = cell(level);
    if !(LEFT..-LEFT).contains(&x) || !(TOP - 0.758..TOP).contains(&y) {
        return None;
    }
    let col = ((x - LEFT) / dx).floor() as usize;
    let row = ((TOP - y) / dy).floor() as usize;
    let i = row * level.columns + col;
    (col < level.columns && i < level.rack.len()).then_some(i)
}
pub fn slot(level: &Level, i: usize) -> [f32; 2] {
    [((i as f32 + 0.5) / level.slots as f32 - 0.5) * 1.78, -0.058]
}
pub fn layout(aspect: f32) -> ([f32; 2], [f32; 2]) {
    let side = (aspect * 0.96).min(0.365);
    ([0., 0.455], [side / aspect, side])
}

/// Two-column level picker. Rendering and input share these bounds.
pub const MENU_PAGE_SIZE: usize = 6;
pub fn menu_page_hit(x: f32, y: f32) -> Option<i32> {
    if (y + 0.79).abs() < 0.075 {
        if (x + 0.76).abs() < 0.18 {
            return Some(-1);
        }
        if (x - 0.76).abs() < 0.18 {
            return Some(1);
        }
    }
    None
}
pub fn menu_cell(i: usize) -> [f32; 2] {
    [
        if i.is_multiple_of(2) { -0.48 } else { 0.48 },
        0.52 - (i / 2) as f32 * 0.33,
    ]
}

pub fn menu_hit(count: usize, x: f32, y: f32) -> Option<usize> {
    (0..count).find(|&i| {
        let [cx, cy] = menu_cell(i);
        (x - cx).abs() < 0.43 && (y - cy).abs() < 0.15
    })
}

pub fn menu_close_hit(x: f32, y: f32) -> bool {
    x.abs() < 0.43 && (y + 0.79).abs() < 0.075
}

pub const TUTORIAL_TAPS: [usize; 3] = [0, 1, 8];

pub fn toolbar_hit(x: f32, y: f32) -> Option<usize> {
    if (y - 0.914).abs() > 0.056 {
        return None;
    }
    (0..4).find(|&i| (x - (i as f32 * 0.5 - 0.75)).abs() <= 0.234)
}

/// Presentation of a rack cell after the previous move has settled.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum MoveHint {
    Locked,
    Waiting,
    Winds,
    Full,
}

/// The same exposed bottom stitches used by the rules determine immediate winding.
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
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum BottomMarker {
    Available,
    Key,
    Blocked,
}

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

pub fn move_hint(level: &Level, state: &State, colors: &[bool], i: usize) -> MoveHint {
    if !state.unlocked(level, i) {
        MoveHint::Locked
    } else if state.slots.iter().all(Option::is_some) {
        MoveHint::Full
    } else if colors[level.rack[i] as usize] {
        MoveHint::Winds
    } else {
        MoveHint::Waiting
    }
}

pub fn slot_risk(state: &State) -> (usize, bool) {
    let occupied = state.slots.iter().filter(|s| s.is_some()).count();
    (occupied, occupied + 1 >= state.slots.len())
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Rejection {
    Locked,
    Full,
    Guided,
}

#[derive(Clone, Copy)]
pub struct Feedback {
    pub cell: usize,
    pub reason: Rejection,
    pub remaining: f32,
}

impl Feedback {
    pub fn new(cell: usize, reason: Rejection) -> Self {
        Self {
            cell,
            reason,
            remaining: 0.7,
        }
    }

    pub fn advance(&mut self, dt: f32) -> bool {
        self.remaining = (self.remaining - dt.max(0.)).max(0.);
        self.remaining > 0.
    }
}

/// Convert NDC to equal physical units for the Verlet simulation.
fn thread_point(p: [f32; 2], aspect: f32) -> [f32; 2] {
    [p[0] * aspect, p[1]]
}

fn bottom(l: &Level, i: usize) -> [f32; 2] {
    [
        (l.column(&l.stitches[i]) as f32 + 0.5) * l.cell_size,
        1. - 0.5 * l.cell_size,
    ]
}
// Fixed simulation step for the wind thread so animation speed never depends
// on the display refresh rate. Backlog beyond the cap is dropped, not replayed.
const WIND_STEP: f32 = 1. / 60.;
/// Maximum verlet substeps applied in a single frame.
const MAX_WIND_SUBSTEPS: usize = 5;
pub enum Phase {
    Flight(usize),
    Wind(usize, Thread),
    Fall(usize),
}
pub struct Animation {
    pub phase: Phase,
    pub target: usize,
    pub t: f32,
    /// Time accumulated toward the next fixed wind substep.
    acc: f32,
}
impl Animation {
    pub fn begin(state: &mut State, l: &Level, i: usize) -> Option<Self> {
        Some(Self {
            target: state.activate(l, i).ok()?,
            phase: Phase::Flight(i),
            t: 0.,
            acc: 0.,
        })
    }
    /// Return true when all automatic work has settled.
    pub fn advance(&mut self, state: &mut State, l: &Level, aspect: f32, dt: f32) -> bool {
        let duration = match self.phase {
            Phase::Flight(_) => 0.34,
            Phase::Wind(..) => 0.060,
            Phase::Fall(_) => 0.075,
        };
        self.t = (self.t + dt / duration).min(1.);
        if let Phase::Wind(i, thread) = &mut self.phase {
            let [x, y] = bottom(l, *i);
            let (c, s) = layout(aspect);
            let mut end = slot(l, self.target);
            // Keep the thread attached to the shrinking patch and traverse
            // the bobbin as it winds, instead of detaching mid-flight.
            let phase = self.t * std::f32::consts::TAU;
            end[0] += 0.043 * phase.sin() / aspect;
            end[1] += 0.035 * phase.cos();
            let start = [c[0] + (2. * x - 1.) * s[0], c[1] + (1. - 2. * y) * s[1]];
            // Consume accumulated frame time in fixed substeps; backlog beyond
            // the cap is dropped so stalls cannot burst the simulation.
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
        }
        if self.t < 1. {
            return false;
        }
        if let Phase::Wind(i, _) = self.phase {
            let col = l.column(&l.stitches[i]);
            let event = state.wind(l);
            debug_assert_eq!(event, Some((i, self.target)));
            if !state.stacks[col].is_empty() {
                self.phase = Phase::Fall(col);
                self.t = 0.;
                return false;
            }
        }
        if let Some((i, target)) = state.pending(l) {
            let (c, s) = layout(aspect);
            let [x, y] = bottom(l, i);
            let start = [c[0] + (2. * x - 1.) * s[0], c[1] + (1. - 2. * y) * s[1]];
            self.phase = Phase::Wind(
                i,
                Thread::new(
                    thread_point(start, aspect),
                    thread_point(slot(l, target), aspect),
                    12,
                ),
            );
            self.target = target;
            self.t = 0.;
            self.acc = 0.;
            false
        } else {
            true
        }
    }
}
/// Wall-clock pacing of consecutive animated frames, excluding idle intervals.
#[derive(Default)]
pub struct FramePacing {
    count: u32,
    total: f32,
    worst: f32,
}
impl FramePacing {
    pub fn sample(&mut self, dt: f32) -> Option<(f32, f32)> {
        self.count += 1;
        self.total += dt;
        self.worst = self.worst.max(dt);
        if self.count < 120 {
            return None;
        }
        let result = (self.total / self.count as f32, self.worst);
        *self = Self::default();
        Some(result)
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
            if self.streak >= if self.reduced { 60 } else { 12 } {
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
    fn bottom_markers_distinguish_keys_and_blocked_stitches() {
        let mut level = thread_core::builtin_level(0);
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
        let level = thread_core::builtin_level(0);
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
    fn rejection_feedback_expires_without_changing_rules() {
        for reason in [Rejection::Locked, Rejection::Full, Rejection::Guided] {
            let mut f = Feedback::new(3, reason);
            assert_eq!(f.cell, 3);
            assert_eq!(f.reason, reason);
            assert!(f.advance(0.2));
            assert!(!f.advance(1.));
        }
    }

    #[test]
    fn picker_and_picture_fit_portrait_surfaces() {
        assert_eq!(MENU_PAGE_SIZE, 6);
        assert_eq!(menu_page_hit(-0.76, -0.79), Some(-1));
        assert_eq!(menu_page_hit(0.76, -0.79), Some(1));
        assert_eq!(menu_page_hit(0., -0.79), None);
        assert_eq!(TUTORIAL_TAPS, [0, 1, 8]);
        for i in 0..thread_core::LEVEL_COUNT {
            let [x, y] = menu_cell(i);
            assert_eq!(menu_hit(thread_core::LEVEL_COUNT, x, y), Some(i));
        }
        assert_eq!(menu_hit(thread_core::LEVEL_COUNT, 0., 0.), None);
        assert!(menu_close_hit(0., -0.79));
        assert_eq!(toolbar_hit(0., 0.83), None);
        for i in 0..4 {
            assert_eq!(toolbar_hit(i as f32 * 0.5 - 0.75, 0.914), Some(i));
        }
        for aspect in [360. / 640., 720. / 1440., 1080. / 2400.] {
            let ([_, y], [w, h]) = layout(aspect);
            assert!(w * 1.045 < 1.);
            assert!(y + h * 1.045 < 0.858);
            assert!(y - h * 1.045 > 0.024);
            assert!((w * aspect - h).abs() < 0.00001);
        }
        let level = thread_core::builtin_level(0);
        let mut state = State::new(&level);
        for i in TUTORIAL_TAPS
            .into_iter()
            .chain((0..level.rack.len()).filter(|i| !TUTORIAL_TAPS.contains(i)))
        {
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
            let l = thread_core::builtin_level(n);
            assert_eq!((l.columns, l.rack.len(), l.slots), (w, w * h, 5));
            let [dx, dy] = cell(&l);
            for (width, height) in [(360., 640.), (720., 1440.), (1080., 2400.)] {
                for i in 0..l.rack.len() {
                    let [x, y] = rack(&l, i);
                    for sx in [-0.43, 0., 0.43] {
                        for sy in [-0.43, 0., 0.43] {
                            let px = ((1. + x + dx * sx) * width / 2.).round();
                            let py = ((1. - y - dy * sy) * height / 2.).round();
                            assert!(px > 0. && px < width && py > 0. && py < height);
                            assert_eq!(
                                hit(&l, px * 2. / width - 1., 1. - py * 2. / height),
                                Some(i)
                            );
                        }
                    }
                }
            }
        }
    }
    #[test]
    fn replay_every_tap_and_frame() {
        for n in 0..thread_core::LEVEL_COUNT {
            let l = thread_core::builtin_level(n);
            let mut s = State::new(&l);
            assert_eq!(hit(&l, 0., 0.4), None);
            for i in thread_core::solve(&l, 100000).unwrap() {
                let [x, y] = rack(&l, i);
                assert_eq!(hit(&l, x, y), Some(i));
                let mut expected = s.clone();
                expected.take(&l, i).unwrap();
                let mut a = Animation::begin(&mut s, &l, i).unwrap();
                assert!(matches!(a.phase,Phase::Flight(j) if j==i));
                assert!((0..10000).any(|_| {
                    if let Phase::Fall(x) = a.phase {
                        assert!(!s.stacks[x].is_empty())
                    }
                    a.advance(&mut s, &l, 0.5, 1. / 60.)
                }));
                assert_eq!(expected, s);
            }
            assert!(s.won());
        }
    }
}
