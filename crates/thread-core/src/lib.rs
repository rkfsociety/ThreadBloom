//! Platform-independent ThreadBloom rules, search and thread simulation.
use serde::{Deserialize, Serialize};
use std::collections::{HashSet, VecDeque};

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
        if self.palette.is_empty() || self.slots == 0 || self.spool_capacity == 0 {
            return Err("palette, slots and capacity must be nonempty".into());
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
    pub removed: Vec<bool>,
    pub slots: Vec<Option<Spool>>,
}

impl State {
    pub fn new(level: &Level) -> Self {
        Self {
            removed: vec![false; level.stitches.len()],
            slots: vec![None; level.slots],
        }
    }
    pub fn won(&self) -> bool {
        self.removed.iter().all(|v| *v)
    }
    pub fn available(&self, level: &Level, index: usize) -> bool {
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
        self.slot_for(level, s).is_some()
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
    pub fn slot_for(&self, level: &Level, s: &Stitch) -> Option<usize> {
        if let Some(i) = self.slots.iter().position(|slot| {
            slot.as_ref()
                .is_some_and(|p| p.color == s.color && p.used <= level.spool_capacity - s.length)
        }) {
            return Some(i);
        }
        self.slots.iter().position(Option::is_none)
    }
    pub fn take(&mut self, level: &Level, index: usize) -> Result<(), &'static str> {
        if !self.available(level, index) {
            return Err("stitch unavailable");
        }
        let s = &level.stitches[index];
        let slot = self.slot_for(level, s).ok_or("no spool slot")?;
        let spool = self.slots[slot].get_or_insert(Spool {
            color: s.color,
            used: 0,
        });
        spool.used += s.length;
        if spool.used == level.spool_capacity {
            self.slots[slot] = None;
        }
        self.removed[index] = true;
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

/// Find a solution using a greedy pass followed by bounded breadth-first search.
pub fn solve_detailed(level: &Level, budget: usize) -> Result<SearchReport, String> {
    level.validate()?;
    if level.stitches.len() <= budget {
        let mut state = State::new(level);
        let mut path = Vec::new();
        while !state.won() {
            let next = (0..level.stitches.len())
                .filter(|&i| state.available(level, i))
                .max_by_key(|&i| {
                    let s = &level.stitches[i];
                    let used = state
                        .slots
                        .iter()
                        .flatten()
                        .find(|p| p.color == s.color && p.used <= level.spool_capacity - s.length)
                        .map_or(0, |p| p.used);
                    (used > 0, used + s.length, std::cmp::Reverse(i))
                });
            let Some(i) = next else { break };
            if state.take(level, i).is_err() {
                break;
            }
            path.push(i);
        }
        if state.won() {
            return Ok(SearchReport {
                status: SearchStatus::Solved,
                expanded: path.len(),
                path: Some(path),
            });
        }
    }
    let initial = State::new(level);
    let mut seen = HashSet::new();
    seen.insert(initial.clone());
    let mut queue = VecDeque::from([(initial, Vec::new())]);
    let mut expanded = 0;
    while let Some((state, path)) = queue.pop_front() {
        if state.won() {
            return Ok(SearchReport {
                status: SearchStatus::Solved,
                path: Some(path),
                expanded,
            });
        }
        if expanded >= budget {
            return Ok(SearchReport {
                status: SearchStatus::BudgetExceeded,
                path: None,
                expanded,
            });
        }
        expanded += 1;
        for i in 0..level.stitches.len() {
            if state.available(level, i) {
                let mut next = state.clone();
                if next.take(level, i).is_ok() && seen.insert(next.clone()) {
                    if seen.len() > budget.saturating_mul(8).max(1) {
                        return Ok(SearchReport {
                            status: SearchStatus::BudgetExceeded,
                            path: None,
                            expanded,
                        });
                    }
                    let mut steps = path.clone();
                    steps.push(i);
                    queue.push_back((next, steps));
                }
            }
        }
    }
    Ok(SearchReport {
        status: SearchStatus::Unsolvable,
        path: None,
        expanded,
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
                for k in 0..2 {
                    self.particles[i].position[k] += d[k] * correction * wa / (wa + wb);
                    self.particles[i + 1].position[k] -= d[k] * correction * wb / (wa + wb);
                }
            }
        }
    }
}

pub const LEVEL_COUNT: usize = 3;

pub fn builtin_level(index: usize) -> Level {
    let source = match index {
        1 => include_str!("../../../assets/levels/leaf.json"),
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
            assert!(solve(&level, 100_000).is_some(), "level {index}");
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
        assert!(state.take(&l, 0).is_err());
    }
    #[test]
    fn gate_and_spool_rules() {
        let level = demo_level();
        let mut state = State::new(&level);
        assert!(!state.available(&level, 11));
        state.take(&level, 0).unwrap();
        state.take(&level, 3).unwrap();
        assert!(state.obstacle_open(&level, &level.obstacles[0]));
        assert!(state.available(&level, 11));
        assert!(state.take(&level, 3).is_err());
        let mut tiny = level.clone();
        tiny.slots = 1;
        tiny.spool_capacity = 1;
        tiny.stitches.iter_mut().for_each(|s| s.length = 1);
        let mut state = State::new(&tiny);
        state.take(&tiny, 0).unwrap();
        assert!(state.slots[0].is_none());
    }
    #[test]
    fn search_distinguishes_dead_ends_and_budget() {
        let mut level = demo_level();
        level.stitches.truncate(2);
        level.stitches[0].requires.clear();
        level.stitches[1].requires.clear();
        level.stitches[0].color = 0;
        level.stitches[1].color = 1;
        level.obstacles.clear();
        level.slots = 1;
        level.spool_capacity = 2;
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
                assert!(state.available(&level, i));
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
    fn thread_pins_endpoints() {
        let mut t = Thread::new([0., 0.], [1., 0.], 8);
        for _ in 0..20 {
            t.step([0., 0.], [1., 0.], 1. / 60.);
        }
        assert_eq!(t.particles[0].position, [0., 0.]);
        assert_eq!(t.particles[8].position, [1., 0.]);
    }
}
