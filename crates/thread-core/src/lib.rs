//! Platform-independent ThreadBloom rules, search and thread simulation.
use serde::{Deserialize, Serialize};
use std::collections::HashSet;

#[derive(Clone, Debug, Serialize, Deserialize, PartialEq)]
pub struct Stitch {
    pub id: u32,
    pub position: [f32; 2],
    pub color: u32,
    pub length: u32,
    #[serde(default)]
    pub requires: Vec<u32>,
}

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct Level {
    pub name: String,
    /// RGB colors encoded as 0xRRGGBB.
    pub palette: Vec<u32>,
    pub spool_capacity: u32,
    pub columns: usize,
    /// Palette indices in fixed row-major order.
    pub rack: Vec<u32>,
    pub slots: usize,
    pub stitches: Vec<Stitch>,
    #[serde(default)]
    pub obstacles: Vec<Obstacle>,
}

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct Obstacle {
    /// Rectangle in normalized board coordinates.
    pub rect: [f32; 4],
    /// The obstacle opens once all these stitches have been removed.
    pub unlock_after: Vec<u32>,
}
impl Obstacle {
    fn covers(&self, p: [f32; 2]) -> bool {
        let [x, y, w, h] = self.rect;
        p[0] >= x && p[0] <= x + w && p[1] >= y && p[1] <= y + h
    }
}

impl Level {
    pub fn validate(&self) -> Result<(), String> {
        if self.palette.is_empty()
            || !(1..=6).contains(&self.slots)
            || self.spool_capacity == 0
            || self.stitches.is_empty()
            || self.palette.iter().any(|&v| v > 0xffffff)
            || !(1..=6).contains(&self.columns)
            || self.rack.is_empty()
            || self.rack.len() > self.columns * 4
            || self.rack.iter().any(|&c| c as usize >= self.palette.len())
        {
            return Err("invalid palette, stitches, slots, capacity or rack (max 6 by 4)".into());
        }
        let mut ids = HashSet::new();
        for s in &self.stitches {
            if !ids.insert(s.id) {
                return Err(format!("duplicate stitch {}", s.id));
            }
            if s.color as usize >= self.palette.len()
                || s.length == 0
                || s.length > self.spool_capacity
            {
                return Err(format!("invalid color or length on {}", s.id));
            }
            if !s
                .position
                .iter()
                .all(|v| v.is_finite() && (0.0..=1.0).contains(v))
            {
                return Err(format!("invalid position on {}", s.id));
            }
        }
        for color in 0..self.palette.len() as u32 {
            let demand: u64 = self
                .stitches
                .iter()
                .filter(|s| s.color == color)
                .map(|s| u64::from(s.length))
                .sum();
            let supply = self.rack.iter().filter(|&&c| c == color).count() as u64
                * u64::from(self.spool_capacity);
            if demand > supply {
                return Err(format!("insufficient spools for color {color}"));
            }
        }
        for obstacle in &self.obstacles {
            let r = &obstacle.rect;
            if obstacle.unlock_after.is_empty()
                || obstacle.unlock_after.iter().any(|id| !ids.contains(id))
            {
                return Err("invalid obstacle keys".into());
            }
            if !r.iter().all(|v| v.is_finite() && (0.0..=1.0).contains(v))
                || r[0] + r[2] > 1.0
                || r[1] + r[3] > 1.0
            {
                return Err("invalid obstacle rectangle".into());
            }
        }
        let mut done = HashSet::new();
        loop {
            let before = done.len();
            for s in &self.stitches {
                if s.requires.iter().all(|id| done.contains(id))
                    && self
                        .obstacles
                        .iter()
                        .filter(|o| o.covers(s.position))
                        .all(|o| o.unlock_after.iter().all(|id| done.contains(id)))
                {
                    done.insert(s.id);
                }
            }
            if done.len() == self.stitches.len() {
                return Ok(());
            }
            if before == done.len() {
                return Err("missing dependency or dependency cycle".into());
            }
        }
    }
}

#[derive(Clone, Debug, PartialEq, Eq, Hash)]
pub struct Spool {
    pub color: u32,
    pub used: u32,
}

#[derive(Clone, Debug, PartialEq, Eq, Hash)]
pub struct State {
    pub taken: Vec<bool>,
    pub removed: Vec<bool>,
    pub slots: Vec<Option<Spool>>,
}

impl State {
    pub fn new(level: &Level) -> Self {
        Self {
            taken: vec![false; level.rack.len()],
            removed: vec![false; level.stitches.len()],
            slots: vec![None; level.slots],
        }
    }
    pub fn won(&self) -> bool {
        self.removed.iter().all(|v| *v)
    }
    pub fn exposed(&self, level: &Level, index: usize) -> bool {
        let Some(s) = level.stitches.get(index) else {
            return false;
        };
        if self.removed[index] {
            return false;
        }
        if !s.requires.iter().all(|id| {
            level
                .stitches
                .iter()
                .position(|v| v.id == *id)
                .is_some_and(|i| self.removed[i])
        }) {
            return false;
        }
        if level
            .obstacles
            .iter()
            .filter(|o| o.covers(s.position))
            .any(|o| {
                !o.unlock_after.iter().all(|id| {
                    level
                        .stitches
                        .iter()
                        .position(|v| v.id == *id)
                        .is_some_and(|i| self.removed[i])
                })
            })
        {
            return false;
        }
        true
    }
    pub fn obstacle_open(&self, level: &Level, obstacle: &Obstacle) -> bool {
        obstacle.unlock_after.iter().all(|id| {
            level
                .stitches
                .iter()
                .position(|s| s.id == *id)
                .is_some_and(|i| self.removed[i])
        })
    }
    pub fn unlocked(&self, level: &Level, i: usize) -> bool {
        if i >= self.taken.len() || self.taken[i] {
            return false;
        }
        let w = level.columns;
        i < w
            || self.taken[i - w]
            || (!i.is_multiple_of(w) && self.taken[i - 1])
            || (i % w + 1 < w && self.taken.get(i + 1) == Some(&true))
            || self.taken.get(i + w) == Some(&true)
    }
    /// Only active spools compete. File order breaks stitch ties, then lowest slot.
    pub fn pending(&self, level: &Level) -> Option<(usize, usize)> {
        level.stitches.iter().enumerate().find_map(|(i, s)| {
            if self.removed[i] {
                return None;
            }
            let slot = self.slots.iter().position(|v| {
                v.as_ref().is_some_and(|p| {
                    p.color == s.color && p.used <= level.spool_capacity - s.length
                })
            })?;
            self.exposed(level, i).then_some((i, slot))
        })
    }
    pub fn lost(&self, level: &Level) -> bool {
        !self.won()
            && self.pending(level).is_none()
            && (self.slots.iter().all(Option::is_some)
                || (0..level.rack.len()).all(|i| !self.unlocked(level, i)))
    }
    pub fn activate(&mut self, level: &Level, i: usize) -> Result<usize, &'static str> {
        if self.won() || !self.unlocked(level, i) || self.pending(level).is_some() {
            return Err("unavailable spool");
        }
        let slot = self
            .slots
            .iter()
            .position(Option::is_none)
            .ok_or("full slots")?;
        self.taken[i] = true;
        self.slots[slot] = Some(Spool {
            color: level.rack[i],
            used: 0,
        });
        Ok(slot)
    }
    pub fn wind(&mut self, level: &Level) -> Option<(usize, usize)> {
        let (i, slot) = self.pending(level)?;
        self.removed[i] = true;
        let spool = self.slots[slot].as_mut().unwrap();
        spool.used += level.stitches[i].length;
        if spool.used == level.spool_capacity {
            self.slots[slot] = None
        }
        Some((i, slot))
    }
    pub fn take(&mut self, level: &Level, i: usize) -> Result<(), &'static str> {
        self.activate(level, i)?;
        while self.wind(level).is_some() {}
        Ok(())
    }
}

#[derive(Debug, PartialEq, Eq)]
pub enum SearchStatus {
    Solved,
    Unsolvable,
    BudgetExceeded,
}
#[derive(Debug)]
pub struct SearchReport {
    pub status: SearchStatus,
    pub path: Option<Vec<usize>>,
    pub expanded: usize,
}

/// Depth-first search favors moves that release a slot, then the most stitches.
/// One edge is a rack tap plus all forced winding, identical to the client.
pub fn solve_detailed(level: &Level, budget: usize) -> Result<SearchReport, String> {
    level.validate()?;
    let mut stack = vec![(State::new(level), vec![])];
    let mut seen = HashSet::new();
    while let Some((state, path)) = stack.pop() {
        if state.won() {
            return Ok(SearchReport {
                status: SearchStatus::Solved,
                path: Some(path),
                expanded: seen.len(),
            });
        }
        if seen.contains(&state) {
            continue;
        }
        if seen.len() >= budget {
            return Ok(SearchReport {
                status: SearchStatus::BudgetExceeded,
                path: None,
                expanded: seen.len(),
            });
        }
        let mut moves = Vec::new();
        if !state.lost(level) {
            for i in 0..level.rack.len() {
                if !state.unlocked(level, i) {
                    continue;
                }
                let mut next = state.clone();
                next.take(level, i)?;
                let score = (
                    next.slots.iter().filter(|s| s.is_none()).count(),
                    next.removed.iter().filter(|v| **v).count(),
                    std::cmp::Reverse(i),
                );
                let mut steps = path.clone();
                steps.push(i);
                moves.push((score, next, steps));
            }
        }
        seen.insert(state);
        moves.sort_unstable_by_key(|m| m.0);
        stack.extend(moves.into_iter().map(|(_, s, p)| (s, p)));
    }
    Ok(SearchReport {
        status: SearchStatus::Unsolvable,
        path: None,
        expanded: seen.len(),
    })
}

pub fn solve(level: &Level, budget: usize) -> Option<Vec<usize>> {
    solve_detailed(level, budget).ok()?.path
}

#[derive(Clone, Copy, Debug)]
pub struct Particle {
    pub position: [f32; 2],
    previous: [f32; 2],
}

/// Verlet chain with fixed endpoints and iterative distance constraints.
pub struct Thread {
    pub particles: Vec<Particle>,
    segment: f32,
}

impl Thread {
    pub fn new(start: [f32; 2], end: [f32; 2], segments: usize) -> Self {
        let n = segments.max(1);
        let mut particles = Vec::with_capacity(n + 1);
        for i in 0..=n {
            let t = i as f32 / n as f32;
            let p = [
                start[0] + (end[0] - start[0]) * t,
                start[1] + (end[1] - start[1]) * t,
            ];
            particles.push(Particle {
                position: p,
                previous: p,
            });
        }
        let dx = end[0] - start[0];
        let dy = end[1] - start[1];
        Self {
            particles,
            segment: (dx * dx + dy * dy).sqrt() / n as f32,
        }
    }
    pub fn step(&mut self, start: [f32; 2], end: [f32; 2], dt: f32) {
        let last = self.particles.len() - 1;
        self.segment = (start[0] - end[0]).hypot(start[1] - end[1]) * 1.025 / last as f32;
        for p in &mut self.particles[1..last] {
            let old = p.position;
            for (axis, acceleration) in [0.0, -0.8].into_iter().enumerate() {
                p.position[axis] +=
                    (p.position[axis] - p.previous[axis]) * 0.98 + acceleration * dt * dt;
            }
            p.previous = old;
        }
        self.particles[0].position = start;
        self.particles[last].position = end;
        for _ in 0..8 {
            for i in 0..last {
                let a = self.particles[i].position;
                let b = self.particles[i + 1].position;
                let d = [b[0] - a[0], b[1] - a[1]];
                let len = (d[0] * d[0] + d[1] * d[1]).sqrt();
                if len < 1e-6 {
                    continue;
                }
                let correction = (len - self.segment) / len;
                let wa = if i == 0 { 0.0 } else { 1.0 };
                let wb = if i + 1 == last { 0.0 } else { 1.0 };
                if wa + wb == 0.0 {
                    continue;
                }
                for (k, delta) in d.iter().enumerate() {
                    self.particles[i].position[k] += delta * correction * wa / (wa + wb);
                    self.particles[i + 1].position[k] -= delta * correction * wb / (wa + wb);
                }
            }
        }
    }
}

pub const LEVEL_COUNT: usize = 4;

pub fn builtin_level(index: usize) -> Level {
    let source = match index {
        1 => include_str!("../../../assets/levels/leaf.json"),
        3 => include_str!("../../../assets/levels/butterfly.json"),
        2 => include_str!("../../../assets/levels/star.json"),
        _ => include_str!("../../../assets/levels/bloom.json"),
    };
    serde_json::from_str(source).expect("bundled level")
}

pub fn demo_level() -> Level {
    serde_json::from_str(include_str!("../../../assets/levels/bloom.json")).expect("bundled level")
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn all_builtin_levels_solve() {
        for index in 0..LEVEL_COUNT {
            let level = builtin_level(index);
            level.validate().unwrap();
            let path = solve(&level, 100_000).unwrap_or_else(|| panic!("level {index}"));
            let mut state = State::new(&level);
            for i in path {
                assert!(!state.lost(&level));
                state.activate(&level, i).unwrap();
                while state.wind(&level).is_some() {}
            }
            assert!(state.won() && !state.lost(&level));
            assert!(state.slots.iter().all(Option::is_none));
        }
    }
    #[test]
    fn demo_is_solvable() {
        let l = demo_level();
        l.validate().unwrap();
        let path = solve(&l, 100_000).unwrap();
        let mut state = State::new(&l);
        for i in path {
            state.take(&l, i).unwrap();
        }
        assert!(state.won());
    }
    #[test]
    fn rejects_cycles_and_invalid_moves() {
        let mut l = demo_level();
        l.stitches[0].requires = vec![l.stitches[0].id];
        assert!(l.validate().is_err());
        let mut state = State::new(&l);
        assert!(state.take(&l, l.columns).is_err());
    }
    #[test]
    fn gate_and_spool_rules() {
        let level = demo_level();
        let mut state = State::new(&level);
        assert_eq!(state.pending(&level), None);
        state.activate(&level, 0).unwrap();
        assert!(state.unlocked(&level, level.columns));
        assert!(!state.unlocked(&level, level.columns + 1));
        assert!(state.activate(&level, 1).is_err());
        assert_eq!(state.wind(&level), Some((0, 0)));
        assert!(state.slots[0].is_none());
        assert!(state.take(&level, 0).is_err());
        assert!(!state.obstacle_open(&level, &level.obstacles[0]));
        state.take(&level, 1).unwrap();
        assert!(state.obstacle_open(&level, &level.obstacles[0]));
    }
    #[test]
    fn holes_unlock_only_orthogonal_cells() {
        let mut l = demo_level();
        l.columns = 3;
        l.rack = vec![0; 12];
        l.slots = 6;
        let mut s = State::new(&l);
        for i in [1, 4, 7, 6] {
            s.take(&l, i).unwrap();
        }
        assert!(s.unlocked(&l, 3) && s.unlocked(&l, 5) && s.unlocked(&l, 8) && s.unlocked(&l, 10));
        assert!(!s.unlocked(&l, 11));
        assert_eq!(s.taken.iter().filter(|v| **v).count(), 4);
    }
    #[test]
    fn search_distinguishes_dead_ends_and_budget() {
        let mut level = demo_level();
        level.stitches.truncate(2);
        level.stitches[0].length = 1;
        level.stitches[0].requires.clear();
        level.stitches[1].requires.clear();
        level.stitches[0].color = 0;
        level.stitches[1].color = 1;
        level.obstacles.clear();
        level.slots = 1;
        level.spool_capacity = 2;
        level.rack = vec![0, 1];
        assert_eq!(
            solve_detailed(&level, 0).unwrap().status,
            SearchStatus::BudgetExceeded
        );
        assert_eq!(
            solve_detailed(&level, 100).unwrap().status,
            SearchStatus::Unsolvable
        );
    }
    #[test]
    fn generated_dependency_graphs_preserve_rules() {
        for seed in 0..64u32 {
            let mut rng = seed + 1;
            let mut next = || {
                rng = rng.wrapping_mul(1_664_525).wrapping_add(1_013_904_223);
                rng
            };
            let mut level = demo_level();
            level.stitches.clear();
            level.obstacles.clear();
            level.slots = level.palette.len();
            level.spool_capacity = 4;
            level.columns = 6;
            level.rack = (0..24).map(|i| i % 4).collect();
            for id in 0..24 {
                let requires = if id > 0 && next() % 3 != 0 {
                    vec![next() % id]
                } else {
                    vec![]
                };
                level.stitches.push(Stitch {
                    id,
                    position: [(id % 6) as f32 / 6., (id / 6) as f32 / 4.],
                    color: next() % level.palette.len() as u32,
                    length: 1,
                    requires,
                });
            }
            level.validate().unwrap();
            let path = solve(&level, 10_000).unwrap();
            let mut state = State::new(&level);
            for i in path {
                assert!(state.unlocked(&level, i));
                state.take(&level, i).unwrap();
                assert!(state.take(&level, i).is_err());
                assert!(state
                    .slots
                    .iter()
                    .flatten()
                    .all(|s| s.used < level.spool_capacity));
            }
            assert!(state.won());
        }
    }
    #[test]
    fn detects_gate_cycles() {
        let mut level = demo_level();
        level.obstacles[0].unlock_after = vec![11];
        assert!(level.validate().is_err());
        assert!(solve(&level, 100).is_none());
    }
    #[test]
    fn blocked_slots_lose_only_after_winding() {
        let l = builtin_level(3);
        let mut s = State::new(&l);
        s.take(&l, 0).unwrap();
        assert!(!s.lost(&l));
        let before = s.clone();
        s.take(&l, 3).unwrap();
        assert!(s.lost(&l));
        assert!(s.take(&l, 1).is_err());
        s = before;
        s.activate(&l, 1).unwrap();
        assert!(!s.lost(&l));
        assert!(s.slots.iter().all(Option::is_some));
        while s.wind(&l).is_some() {}
        assert!(!s.lost(&l));
    }
    #[test]
    fn thread_pins_endpoints() {
        let mut t = Thread::new([0., 0.], [1., 0.], 8);
        for _ in 0..20 {
            t.step([0., 0.], [1., 0.], 1. / 60.);
        }
        assert_eq!(t.particles[0].position, [0., 0.]);
        assert_eq!(t.particles[8].position, [1., 0.]);
    }
}
