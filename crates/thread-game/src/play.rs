//! Portrait geometry and timing shared by input and rendering.
use thread_core::{Level, State, Thread};

pub fn rack(level: &Level, i: usize) -> [f32; 2] {
    let w = level.columns;
    let rows = level.rack.len().div_ceil(w);
    [
        ((i % w) as f32 + 0.5) * 1.84 / w as f32 - 0.92,
        -0.36 - ((i / w) as f32 + 0.5) * 0.56 / rows as f32,
    ]
}
pub fn hit(level: &Level, x: f32, y: f32) -> Option<usize> {
    (0..level.rack.len()).find(|&i| {
        let [cx, cy] = rack(level, i);
        (x - cx).abs() < (0.9 / level.columns as f32).min(0.25)
            && (y - cy).abs() < (0.28 / level.rack.len().div_ceil(level.columns) as f32).min(0.14)
    })
}
pub fn slot(level: &Level, i: usize) -> [f32; 2] {
    [((i as f32 + 0.5) / level.slots as f32 - 0.5) * 1.65, -0.19]
}
pub fn layout(aspect: f32) -> ([f32; 2], [f32; 2]) {
    let side = (aspect * 0.91).min(0.405);
    ([0., 0.38], [side / aspect, side])
}

pub enum Phase {
    Flight(usize),
    Wind(usize, Thread),
}
pub struct Animation {
    pub phase: Phase,
    pub target: usize,
    pub t: f32,
}
impl Animation {
    pub fn begin(state: &mut State, l: &Level, i: usize) -> Option<Self> {
        Some(Self {
            target: state.activate(l, i).ok()?,
            phase: Phase::Flight(i),
            t: 0.,
        })
    }
    /// Return true when all automatic work has settled.
    pub fn advance(&mut self, state: &mut State, l: &Level, aspect: f32, dt: f32) -> bool {
        let duration = match self.phase {
            Phase::Flight(_) => 0.27,
            Phase::Wind(..) => 0.19,
        };
        self.t = (self.t + dt / duration).min(1.);
        if let Phase::Wind(i, thread) = &mut self.phase {
            let [x, y] = l.stitches[*i].position;
            let (c, s) = layout(aspect);
            let end = slot(l, self.target);
            let k = (1. - self.t * self.t).min(1.);
            let start = [
                end[0] + (c[0] + (2. * x - 1.) * s[0] - end[0]) * k,
                end[1] + (c[1] + (1. - 2. * y) * s[1] - end[1]) * k,
            ];
            thread.step(start, end, dt);
        }
        if self.t < 1. {
            return false;
        }
        if matches!(self.phase, Phase::Wind(..)) {
            state.wind(l);
        }
        if let Some((i, target)) = state.pending(l) {
            let (c, s) = layout(aspect);
            let [x, y] = l.stitches[i].position;
            let start = [c[0] + (2. * x - 1.) * s[0], c[1] + (1. - 2. * y) * s[1]];
            self.phase = Phase::Wind(i, Thread::new(start, slot(l, target), 12));
            self.target = target;
            self.t = 0.;
            false
        } else {
            true
        }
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
                assert!((0..10000).any(|_| a.advance(&mut s, &l, 0.5, 1. / 60.)));
                assert_eq!(expected, s);
            }
            assert!(s.won());
        }
    }
}
