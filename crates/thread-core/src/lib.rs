//! Platform-independent ThreadBloom rules, search and thread simulation.
use serde::{Deserialize, Serialize};
use std::collections::{HashMap, HashSet};
use std::hash::{Hash, Hasher};
use std::sync::Arc;

#[derive(Clone, Debug, Serialize, Deserialize, PartialEq)]
pub struct Stitch {
    pub id: u32,
    pub position: [f32; 2],
    pub color: u32,
    #[serde(default = "one", skip_serializing_if = "is_one")]
    pub length: u32,
    #[serde(default)]
    pub requires: Vec<u32>,
}

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct Level {
    pub name: String,
    /// RGB colors encoded as 0xRRGGBB.
    pub palette: Vec<u32>,

    pub columns: usize,
    /// Side of one patch in normalized picture coordinates.
    #[serde(default = "default_cell_size")]
    pub cell_size: f32,
    /// Palette indices in fixed row-major order.
    pub rack: Vec<u32>,
    pub slots: usize,
    /// Fixed capacity for new levels. Absent in older saved layouts.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub spool_capacity: Option<u32>,
    /// Additional colors behind each rack cell, in extraction order.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub queues: Vec<Vec<u32>>,
    #[serde(default, skip_serializing_if = "String::is_empty")]
    pub theme: String,
    /// Author-assigned campaign label. It does not change the artwork or rules.
    #[serde(default, skip_serializing_if = "String::is_empty")]
    pub difficulty: String,
    /// Wind each active slot once per round, reserving distinct columns.
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub parallel_winding: bool,
    /// Use the continuous left-to-right scan for current campaign layouts.
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub scan_winding: bool,
    /// Only immutable historical layouts use their original winding scheduler.
    #[serde(skip)]
    pub legacy_order: bool,
    /// Optional authored tap order. The solver replays it before accepting it.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub witness: Vec<usize>,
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
    pub fn covers(&self, p: [f32; 2]) -> bool {
        let [x, y, w, h] = self.rect;
        p[0] >= x && p[0] <= x + w && p[1] >= y && p[1] <= y + h
    }
}

fn one() -> u32 {
    1
}
fn is_one(v: &u32) -> bool {
    *v == 1
}
fn default_cell_size() -> f32 {
    0.1
}

impl Level {
    pub fn side(&self) -> usize {
        (1. / self.cell_size).round() as usize
    }
    pub fn column(&self, s: &Stitch) -> usize {
        ((s.position[0] * self.side() as f32) as usize).min(self.side() - 1)
    }
    fn stacks(&self) -> Vec<Vec<usize>> {
        let mut cols = vec![Vec::new(); self.side()];
        for (i, s) in self.stitches.iter().enumerate() {
            cols[self.column(s)].push(i)
        }
        for col in &mut cols {
            col.sort_unstable_by(|&i, &j| {
                self.stitches[i].position[1].total_cmp(&self.stitches[j].position[1])
            });
        }
        cols
    }

    pub fn validate(&self) -> Result<(), String> {
        if !self.cell_size.is_finite()
            || self.cell_size <= 0.
            || self.cell_size > 0.5
            || self.palette.is_empty()
            || !(5..=8).contains(&self.slots)
            || self.spool_capacity.is_some_and(|n| n < 30)
            || (!self.queues.is_empty() && self.spool_capacity.is_none())
            || (!self.theme.is_empty()
                && !["meadow", "dawn", "lavender", "lagoon"].contains(&self.theme.as_str()))
            || (!self.difficulty.is_empty()
                && !["easy", "medium", "hard", "nightmare"].contains(&self.difficulty.as_str()))
            || self.queues.len() > self.rack.len()
            || self.queues.iter().filter(|q| !q.is_empty()).count() > 10
            || self
                .queues
                .iter()
                .any(|q| q.len() > 9 || q.iter().any(|&c| c as usize >= self.palette.len()))
            || !(2..=128).contains(&self.side())
            || (self.side() as f32 * self.cell_size - 1.).abs() > 0.001
            || self.stitches.is_empty()
            || self.palette.iter().any(|&v| v > 0xffffff)
            || !(8..=16).contains(&self.columns)
            || !self.rack.len().is_multiple_of(self.columns)
            || !(8..=16).contains(&(self.rack.len() / self.columns))
            || self.rack.iter().any(|&c| c as usize >= self.palette.len())
        {
            return Err(
                "expected a square grid, 5..8 slots, a full 8..16 by 8..16 rack and valid queues"
                    .into(),
            );
        }
        let mut ids = HashSet::new();
        for s in &self.stitches {
            if !ids.insert(s.id) {
                return Err(format!("duplicate stitch {}", s.id));
            }
            if s.color as usize >= self.palette.len() || s.length != 1 {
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
        let mut below = vec![None; self.stitches.len()];
        for col in self.stacks() {
            let mut rows = HashSet::new();
            for &i in &col {
                let row = ((self.stitches[i].position[1] * self.side() as f32) as usize)
                    .min(self.side() - 1);
                if !rows.insert(row) {
                    return Err("duplicate picture cell".into());
                }
            }
            for pair in col.windows(2) {
                below[pair[0]] = Some(self.stitches[pair[1]].id)
            }
        }
        for color in 0..self.palette.len() as u32 {
            let pixels = self.stitches.iter().filter(|s| s.color == color).count();
            let spools = self.rack.iter().filter(|&&c| c == color).count()
                + self
                    .queues
                    .iter()
                    .flatten()
                    .filter(|&&c| c == color)
                    .count();
            if pixels < spools
                || (pixels > 0 && spools == 0)
                || self
                    .spool_capacity
                    .is_some_and(|n| pixels != spools * n as usize)
            {
                return Err(format!("invalid spool count for color {color}"));
            }
        }
        if !self.witness.is_empty() {
            let mut visits = vec![0usize; self.rack.len()];
            for &cell in &self.witness {
                let count = visits.get_mut(cell).ok_or("invalid witness cell")?;
                *count += 1;
            }
            if visits
                .iter()
                .enumerate()
                .any(|(i, &n)| n != self.rack_count(i))
            {
                return Err("witness must extract every spool exactly once".into());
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
        // Topologically sort gravity, explicit prerequisites and gate keys.
        // This stays linear in the number of edges for dense pictures.
        let index: HashMap<_, _> = self
            .stitches
            .iter()
            .enumerate()
            .map(|(i, s)| (s.id, i))
            .collect();
        let mut successors = vec![Vec::new(); self.stitches.len()];
        let mut degree = vec![0usize; self.stitches.len()];
        for (i, s) in self.stitches.iter().enumerate() {
            let dependencies = below[i]
                .into_iter()
                .chain(s.requires.iter().copied())
                .chain(
                    self.obstacles
                        .iter()
                        .filter(|o| o.covers(s.position))
                        .flat_map(|o| o.unlock_after.iter().copied()),
                );
            for id in dependencies {
                let &from = index
                    .get(&id)
                    .ok_or("missing dependency or dependency cycle")?;
                successors[from].push(i);
                degree[i] += 1;
            }
        }
        let mut ready: Vec<_> = (0..degree.len()).filter(|&i| degree[i] == 0).collect();
        let mut visited = 0;
        while let Some(i) = ready.pop() {
            visited += 1;
            for &next in &successors[i] {
                degree[next] -= 1;
                if degree[next] == 0 {
                    ready.push(next);
                }
            }
        }
        if visited == self.stitches.len() {
            Ok(())
        } else {
            Err("missing dependency or dependency cycle".into())
        }
    }

    pub fn rack_color(&self, cell: usize, depth: usize) -> Option<u32> {
        if depth == 0 {
            self.rack.get(cell).copied()
        } else {
            self.queues.get(cell)?.get(depth - 1).copied()
        }
    }

    pub fn rack_count(&self, cell: usize) -> usize {
        usize::from(cell < self.rack.len()) + self.queues.get(cell).map_or(0, Vec::len)
    }
}

#[derive(Clone, Debug, PartialEq, Eq, Hash)]
pub struct Spool {
    pub color: u32,
    pub used: u32,
    pub capacity: u32,
}

#[derive(Clone, Debug)]
pub struct State {
    pub taken: Vec<bool>,
    pub extracted: Vec<usize>,
    pub removed: Vec<bool>,
    pub stacks: Vec<Vec<usize>>,
    pub slots: Vec<Option<Spool>>,
    /// Next column in the continuous bottom-row scan.
    pub scan_column: usize,
    /// Stitch id to index, resolved once so dependency checks stay O(1).
    /// Duplicate ids keep the first occurrence, matching `.position()`.
    /// Kept out of equality and hashing: one level yields one identical map.
    id_index: Arc<HashMap<u32, usize>>,
}

impl PartialEq for State {
    fn eq(&self, other: &Self) -> bool {
        self.taken == other.taken
            && self.extracted == other.extracted
            && self.removed == other.removed
            && self.stacks == other.stacks
            && self.slots == other.slots
            && self.scan_column == other.scan_column
    }
}
impl Eq for State {}
impl Hash for State {
    fn hash<H: Hasher>(&self, state: &mut H) {
        self.taken.hash(state);
        self.extracted.hash(state);
        self.removed.hash(state);
        self.stacks.hash(state);
        self.slots.hash(state);
        self.scan_column.hash(state);
    }
}

impl State {
    pub fn new(level: &Level) -> Self {
        let mut id_index = HashMap::with_capacity(level.stitches.len());
        for (i, s) in level.stitches.iter().enumerate() {
            id_index.entry(s.id).or_insert(i);
        }
        Self {
            taken: vec![false; level.rack.len()],
            extracted: vec![0; level.rack.len()],
            stacks: level.stacks(),
            removed: vec![false; level.stitches.len()],
            slots: vec![None; level.slots],
            scan_column: 0,
            id_index: Arc::new(id_index),
        }
    }
    pub fn won(&self) -> bool {
        self.stacks.iter().all(Vec::is_empty)
    }
    pub fn exposed(&self, level: &Level, index: usize) -> bool {
        let Some(s) = level.stitches.get(index) else {
            return false;
        };
        if self.stacks[level.column(s)].last() != Some(&index) {
            return false;
        }
        if !s
            .requires
            .iter()
            .all(|id| self.id_index.get(id).is_some_and(|&i| self.removed[i]))
        {
            return false;
        }
        if level
            .obstacles
            .iter()
            .filter(|o| o.covers(s.position))
            .any(|o| {
                !o.unlock_after
                    .iter()
                    .all(|id| self.id_index.get(id).is_some_and(|&i| self.removed[i]))
            })
        {
            return false;
        }
        true
    }
    pub fn obstacle_open(&self, _level: &Level, obstacle: &Obstacle) -> bool {
        obstacle
            .unlock_after
            .iter()
            .all(|id| self.id_index.get(id).is_some_and(|&i| self.removed[i]))
    }
    pub fn unlocked(&self, level: &Level, i: usize) -> bool {
        if i >= self.taken.len() || self.extracted[i] >= level.rack_count(i) {
            return false;
        }
        if self.taken[i] {
            return true;
        }
        let w = level.columns;
        i < w
            || self.taken[i - w]
            || (!i.is_multiple_of(w) && self.taken[i - 1])
            || (i % w + 1 < w && self.taken.get(i + 1) == Some(&true))
            || self.taken.get(i + w) == Some(&true)
    }
    /// Scan the exposed bottom row in spatial order, regardless of the
    /// order stitches were serialized in the level. Lowest slot breaks color ties.
    pub fn pending(&self, level: &Level) -> Option<(usize, usize)> {
        self.winding_targets(level, |_| true).into_iter().next()
    }

    /// One target per available spool and per exposed column in a snapshot.
    /// Both the solver and Android use this left-to-right scan.
    pub fn winding_targets(
        &self,
        level: &Level,
        available: impl Fn(usize) -> bool,
    ) -> Vec<(usize, usize)> {
        if level.legacy_order {
            return self.historical_targets(level, available);
        }
        if level.scan_winding {
            // Reserve in one global pass. A busy matching spool ends this
            // batch rather than skipping its next stitch. Never reserve a
            // wrapped column in the same batch, keeping commit order stable.
            let side = self.stacks.len();
            let mut targets = Vec::new();
            let mut assigned = [false; 8];
            for range in [self.scan_column..side, 0..self.scan_column] {
                for col in range {
                    let Some(&i) = self.stacks[col].last() else {
                        continue;
                    };
                    if !self.exposed(level, i) {
                        continue;
                    }
                    let color = level.stitches[i].color;
                    let matching = |slot: usize, spool: &Option<Spool>| {
                        available(slot) && spool.as_ref().is_some_and(|p| p.color == color)
                    };
                    if let Some(slot) = self
                        .slots
                        .iter()
                        .enumerate()
                        .position(|(slot, spool)| !assigned[slot] && matching(slot, spool))
                    {
                        assigned[slot] = true;
                        targets.push((i, slot));
                        if !level.parallel_winding {
                            return targets;
                        }
                    } else if self
                        .slots
                        .iter()
                        .enumerate()
                        .any(|(slot, spool)| matching(slot, spool))
                    {
                        return targets;
                    }
                }
                if !targets.is_empty() {
                    break;
                }
            }
            return targets;
        }
        let mut targets = Vec::new();
        let mut assigned = vec![false; self.slots.len()];
        for col in &self.stacks {
            let Some(&i) = col.last() else { continue };
            if !self.exposed(level, i) {
                continue;
            }
            if let Some(slot) = self.slots.iter().enumerate().position(|(slot, spool)| {
                available(slot)
                    && !assigned[slot]
                    && spool
                        .as_ref()
                        .is_some_and(|p| p.color == level.stitches[i].color)
            }) {
                assigned[slot] = true;
                targets.push((i, slot));
                if !level.parallel_winding {
                    break;
                }
            }
        }
        targets
    }
    /// Historical scheduler for tap-only save migration and immutable old
    /// layouts. Current campaign and imported levels use spatial winding.
    pub fn legacy_winding_targets(&self, level: &Level) -> Vec<(usize, usize)> {
        self.historical_targets(level, |_| true)
    }

    fn historical_targets(
        &self,
        level: &Level,
        available: impl Fn(usize) -> bool,
    ) -> Vec<(usize, usize)> {
        let mut targets = Vec::new();
        if !level.parallel_winding {
            if let Some(target) = self
                .stacks
                .iter()
                .filter_map(|col| {
                    let &i = col.last()?;
                    let slot = self.slots.iter().enumerate().position(|(slot, v)| {
                        available(slot)
                            && v.as_ref()
                                .is_some_and(|p| p.color == level.stitches[i].color)
                    })?;
                    self.exposed(level, i).then_some((i, slot))
                })
                .min()
            {
                targets.push(target);
            }
            return targets;
        }
        for (slot, spool) in self.slots.iter().enumerate() {
            let Some(spool) = spool else { continue };
            if !available(slot) {
                continue;
            }
            if let Some(i) = self
                .stacks
                .iter()
                .filter_map(|col| col.last().copied())
                .filter(|&i| {
                    level.stitches[i].color == spool.color
                        && !targets.iter().any(|&(j, _)| i == j)
                        && self.exposed(level, i)
                })
                .min()
            {
                targets.push((i, slot));
            }
        }
        targets
    }

    /// Already assigned, unwound pixels belong to active spools. Divide
    /// only the unreserved remainder among matching rack cells, rounding up.
    fn capacity(&self, level: &Level, color: u32) -> u32 {
        if let Some(capacity) = level.spool_capacity {
            return capacity;
        }
        let pixels = level
            .stitches
            .iter()
            .zip(&self.removed)
            .filter(|(s, r)| !**r && s.color == color)
            .count() as u32;
        let reserved: u32 = self
            .slots
            .iter()
            .flatten()
            .filter(|p| p.color == color)
            .map(|p| p.capacity - p.used)
            .sum();
        let count = level
            .rack
            .iter()
            .zip(&self.taken)
            .filter(|(c, t)| **c == color && !**t)
            .count() as u32;
        // Slots may still hold more reserved pixels than remain unwound;
        // degrade the quota to zero instead of underflowing u32.
        pixels.saturating_sub(reserved).div_ceil(count)
    }
    pub fn lost(&self, level: &Level) -> bool {
        !self.won()
            && self.pending(level).is_none()
            && (self.slots.iter().all(Option::is_some)
                || (0..level.rack.len()).all(|i| !self.unlocked(level, i)))
    }
    pub fn activate(&mut self, level: &Level, i: usize) -> Result<usize, &'static str> {
        if self.won() || !self.unlocked(level, i) {
            return Err("unavailable spool");
        }
        let slot = self
            .slots
            .iter()
            .position(Option::is_none)
            .ok_or("full slots")?;
        let color = level
            .rack_color(i, self.extracted[i])
            .ok_or("empty queue")?;
        let capacity = self.capacity(level, color);
        if capacity == 0 {
            return Err("no remaining threads");
        }
        self.taken[i] = true;
        self.extracted[i] += 1;
        self.slots[slot] = Some(Spool {
            color,
            used: 0,
            capacity,
        });
        Ok(slot)
    }
    pub fn wind(&mut self, level: &Level) -> Option<(usize, usize)> {
        let (i, slot) = self.pending(level)?;
        self.wind_at(level, i, slot).then_some((i, slot))
    }
    /// Complete one reserved thread. Different slots may wind concurrently,
    /// provided each owns a distinct exposed column.
    pub fn wind_at(&mut self, level: &Level, i: usize, slot: usize) -> bool {
        let Some(spool) = self.slots.get(slot).and_then(Option::as_ref) else {
            return false;
        };
        if !self.exposed(level, i) || level.stitches[i].color != spool.color {
            return false;
        }
        let column = level.column(&level.stitches[i]);
        self.stacks[column].pop();
        if level.scan_winding && !level.legacy_order {
            self.scan_column = (column + 1) % self.stacks.len();
        }
        self.removed[i] = true;
        let spool = self.slots[slot].as_mut().unwrap();
        spool.used += 1;
        if spool.used == spool.capacity {
            self.slots[slot] = None
        }
        true
    }
    /// Commit the shared left-to-right snapshot in its original order.
    pub fn wind_round(&mut self, level: &Level) -> Vec<(usize, usize)> {
        let targets = self.winding_targets(level, |_| true);
        for &(i, slot) in &targets {
            assert!(self.wind_at(level, i, slot));
        }
        targets
    }
    pub fn take(&mut self, level: &Level, i: usize) -> Result<(), &'static str> {
        self.activate(level, i)?;
        if level.parallel_winding {
            while !self.wind_round(level).is_empty() {}
        } else {
            while self.wind(level).is_some() {}
        }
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

// Bound both the frontier and visited states on mobile. Search exhaustion is
// reported as unknown, even when the caller supplied a larger node budget.
fn search_state_limit(level: &Level) -> usize {
    let bytes = level.stitches.len() * (std::mem::size_of::<usize>() + 1)
        + level.rack.len() * (std::mem::size_of::<usize>() + 1)
        + level.side() * std::mem::size_of::<Vec<usize>>()
        + 4096;
    (64 * 1024 * 1024 / bytes.max(1)).max(1)
}

/// Depth-first search favors moves that release a slot, then the most stitches.
/// One edge is a rack tap plus all forced winding, identical to the client.
pub fn solve_detailed(level: &Level, budget: usize) -> Result<SearchReport, String> {
    level.validate()?;
    if !level.witness.is_empty() && budget >= level.witness.len() {
        let mut state = State::new(level);
        if level.witness.iter().all(|&i| state.take(level, i).is_ok()) && state.won() {
            return Ok(SearchReport {
                status: SearchStatus::Solved,
                path: Some(level.witness.clone()),
                expanded: level.witness.len(),
            });
        }
    }
    // Constructed levels often carry a simple row-major witness.
    let spool_count: usize = (0..level.rack.len()).map(|i| level.rack_count(i)).sum();
    if budget >= spool_count {
        let mut replay = State::new(level);
        let mut path = Vec::new();
        let mut valid = true;
        for depth in 0..10 {
            for i in 0..level.rack.len() {
                if depth < level.rack_count(i) {
                    if replay.take(level, i).is_err() {
                        valid = false;
                        break;
                    }
                    path.push(i);
                }
            }
            if !valid {
                break;
            }
        }
        if valid && replay.won() {
            return Ok(SearchReport {
                status: SearchStatus::Solved,
                path: Some(path),
                expanded: spool_count,
            });
        }
    }
    let mut stack = vec![(State::new(level), vec![])];
    let mut seen = HashSet::new();
    let state_limit = search_state_limit(level);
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
                if seen.len() + stack.len() + moves.len() + 1 >= state_limit {
                    return Ok(SearchReport {
                        status: SearchStatus::BudgetExceeded,
                        path: None,
                        expanded: seen.len(),
                    });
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

/// Result of bounded exploration of alternatives along a verified solution.
/// Each count describes a distinct rack tap at a path state, not a probability.
#[derive(Debug, PartialEq, Eq)]
pub struct AlternativeMetrics {
    pub winning: usize,
    pub dead_ends: usize,
    pub unexplored: usize,
    pub risky_decisions: usize,
    pub forced_planning_decisions: usize,
    pub unresolved_decisions: usize,
    pub expanded: usize,
}

/// Explore alternative taps with a shared state-expansion budget. Exhausting the
/// budget is reported separately from proving that an alternative cannot win.
pub fn analyze_alternatives(
    level: &Level,
    path: &[usize],
    budget: usize,
) -> Result<AlternativeMetrics, String> {
    analyze_path(level, path)?;
    let mut result = AlternativeMetrics {
        winning: 0,
        dead_ends: 0,
        unexplored: 0,
        risky_decisions: 0,
        forced_planning_decisions: 0,
        unresolved_decisions: 0,
        expanded: 0,
    };
    let mut state = State::new(level);
    for &chosen in path {
        let before = (result.winning, result.dead_ends, result.unexplored);
        for i in 0..level.rack.len() {
            if i == chosen || !state.unlocked(level, i) {
                continue;
            }
            let mut next = state.clone();
            next.take(level, i)?;
            let mut stack = vec![next];
            let mut seen = HashSet::new();
            let mut outcome = SearchStatus::Unsolvable;
            'search: while let Some(current) = stack.pop() {
                if current.won() {
                    outcome = SearchStatus::Solved;
                    break;
                }
                if current.lost(level) || seen.contains(&current) {
                    continue;
                }
                if result.expanded >= budget {
                    outcome = SearchStatus::BudgetExceeded;
                    break;
                }
                seen.insert(current.clone());
                result.expanded += 1;
                for j in 0..level.rack.len() {
                    if current.unlocked(level, j) {
                        if seen.len() + stack.len() + 1 >= search_state_limit(level) {
                            outcome = SearchStatus::BudgetExceeded;
                            break 'search;
                        }
                        let mut child = current.clone();
                        child.take(level, j)?;
                        stack.push(child);
                    }
                }
            }
            match outcome {
                SearchStatus::Solved => result.winning += 1,
                SearchStatus::Unsolvable => result.dead_ends += 1,
                SearchStatus::BudgetExceeded => result.unexplored += 1,
            }
        }
        let wins = result.winning - before.0;
        let dead = result.dead_ends - before.1;
        let unknown = result.unexplored - before.2;
        result.risky_decisions += usize::from(dead > 0);
        result.forced_planning_decisions += usize::from(dead > 0 && wins == 0 && unknown == 0);
        result.unresolved_decisions += usize::from(unknown > 0);
        state.take(level, chosen)?;
    }
    Ok(result)
}

/// Measurements along one verified solution. Dead ends count only alternatives
/// that lose immediately after the forced winding, not deeper search failures.
#[derive(Debug, PartialEq, Eq)]
pub struct PathMetrics {
    pub decisions: usize,
    pub legal_moves: usize,
    pub forced_decisions: usize,
    pub immediate_dead_ends: usize,
    pub pressure_steps: usize,
    pub waiting_steps: usize,
}

/// Low-cost measurements along a certified path. No alternative search is run.
#[derive(Debug, Serialize)]
pub struct TraceMetrics {
    pub taps: usize,
    pub waiting_taps: usize,
    pub pressure_steps: usize,
    pub peak_settled_slots: usize,
    pub legal_options: usize,
    pub opening_waiting_spools: usize,
    pub opening_can_jam: bool,
}

pub fn trace_path(level: &Level, path: &[usize]) -> Result<TraceMetrics, String> {
    level.validate()?;
    let mut state = State::new(level);
    let initial = State::new(level);
    let visible: HashSet<_> = initial
        .stacks
        .iter()
        .filter_map(|col| col.last().copied())
        .filter(|&i| initial.exposed(level, i))
        .map(|i| level.stitches[i].color)
        .collect();
    let waiting: Vec<_> = (0..level.columns)
        .filter(|&i| !visible.contains(&level.rack[i]))
        .collect();
    let mut opening = initial;
    for &i in waiting.iter().take(level.slots) {
        let _ = opening.take(level, i);
    }
    let mut trace = TraceMetrics {
        taps: 0,
        waiting_taps: 0,
        pressure_steps: 0,
        peak_settled_slots: 0,
        legal_options: 0,
        opening_waiting_spools: waiting.len(),
        opening_can_jam: opening.lost(level),
    };
    for &cell in path {
        if state.won() || state.lost(level) {
            return Err("path continues after terminal state".into());
        }
        trace.legal_options += (0..level.rack.len())
            .filter(|&i| state.unlocked(level, i))
            .count();
        state.activate(level, cell)?;
        trace.taps += 1;
        trace.waiting_taps += usize::from(state.pending(level).is_none());
        if level.parallel_winding {
            while !state.wind_round(level).is_empty() {}
        } else {
            while state.wind(level).is_some() {}
        }
        let occupied = state.slots.iter().flatten().count();
        trace.peak_settled_slots = trace.peak_settled_slots.max(occupied);
        trace.pressure_steps += usize::from(occupied + 1 >= level.slots);
    }
    if !state.won() {
        return Err("path does not win".into());
    }
    Ok(trace)
}

pub fn analyze_path(level: &Level, path: &[usize]) -> Result<PathMetrics, String> {
    level.validate()?;
    let mut state = State::new(level);
    let mut metrics = PathMetrics {
        decisions: 0,
        legal_moves: 0,
        forced_decisions: 0,
        immediate_dead_ends: 0,
        pressure_steps: 0,
        waiting_steps: 0,
    };
    for &chosen in path {
        if state.won() || state.lost(level) {
            return Err("path continues after terminal state".into());
        }
        let mut legal = 0;
        for i in 0..level.rack.len() {
            if state.unlocked(level, i) {
                let mut next = state.clone();
                next.take(level, i)?;
                legal += 1;
                metrics.immediate_dead_ends += usize::from(next.lost(level));
            }
        }
        metrics.decisions += 1;
        metrics.legal_moves += legal;
        metrics.forced_decisions += usize::from(legal == 1);
        let removed = state.removed.iter().filter(|&&v| v).count();
        state.take(level, chosen)?;
        metrics.waiting_steps +=
            usize::from(state.removed.iter().filter(|&&v| v).count() == removed);
        metrics.pressure_steps +=
            usize::from(state.slots.iter().flatten().count() >= level.slots - 1);
    }
    if !state.won() {
        return Err("path does not win".into());
    }
    Ok(metrics)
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

pub const LEVEL_COUNT: usize = 12;

pub fn builtin_level(index: usize) -> Level {
    let source = match index {
        11 => include_str!("../../../assets/levels/orchid.json"),
        10 => include_str!("../../../assets/levels/sailfish.json"),
        9 => include_str!("../../../assets/levels/mushroom.json"),
        8 => include_str!("../../../assets/levels/moonrise.json"),
        7 => include_str!("../../../assets/levels/garden.json"),
        6 => include_str!("../../../assets/levels/koi.json"),
        5 => include_str!("../../../assets/levels/lantern.json"),
        4 => include_str!("../../../assets/levels/harbor.json"),
        1 => include_str!("../../../assets/levels/leaf.json"),
        3 => include_str!("../../../assets/levels/butterfly.json"),
        2 => include_str!("../../../assets/levels/star.json"),
        _ => include_str!("../../../assets/levels/bloom.json"),
    };
    serde_json::from_str(source).expect("bundled level")
}

pub fn revision_four_level(index: usize) -> Level {
    let source = match index {
        11 => include_str!("../../../assets/revision-4-levels/orchid.json"),
        10 => include_str!("../../../assets/revision-4-levels/sailfish.json"),
        9 => include_str!("../../../assets/revision-4-levels/mushroom.json"),
        8 => include_str!("../../../assets/revision-4-levels/moonrise.json"),
        7 => include_str!("../../../assets/revision-4-levels/garden.json"),
        6 => include_str!("../../../assets/revision-4-levels/koi.json"),
        5 => include_str!("../../../assets/revision-4-levels/lantern.json"),
        4 => include_str!("../../../assets/revision-4-levels/harbor.json"),
        1 => include_str!("../../../assets/revision-4-levels/leaf.json"),
        3 => include_str!("../../../assets/revision-4-levels/butterfly.json"),
        2 => include_str!("../../../assets/revision-4-levels/star.json"),
        _ => include_str!("../../../assets/revision-4-levels/bloom.json"),
    };
    let mut level: Level = serde_json::from_str(source).expect("revision four level");
    // Its scan always scheduled one thread at a time.
    level.parallel_winding = false;
    level
}

pub fn revision_one_level(index: usize) -> Level {
    let source = match index {
        11 => include_str!("../../../assets/revision-1-levels/orchid.json"),
        10 => include_str!("../../../assets/revision-1-levels/sailfish.json"),
        9 => include_str!("../../../assets/revision-1-levels/mushroom.json"),
        8 => include_str!("../../../assets/revision-1-levels/moonrise.json"),
        7 => include_str!("../../../assets/revision-1-levels/garden.json"),
        6 => include_str!("../../../assets/revision-1-levels/koi.json"),
        5 => include_str!("../../../assets/revision-1-levels/lantern.json"),
        4 => include_str!("../../../assets/revision-1-levels/harbor.json"),
        1 => include_str!("../../../assets/revision-1-levels/leaf.json"),
        3 => include_str!("../../../assets/revision-1-levels/butterfly.json"),
        2 => include_str!("../../../assets/revision-1-levels/star.json"),
        _ => include_str!("../../../assets/revision-1-levels/bloom.json"),
    };
    let mut level: Level = serde_json::from_str(source).expect("bundled level");
    level.legacy_order = true;
    level
}

/// The campaign shipped before the continuous scan and artwork revision.
pub fn revision_three_level(index: usize) -> Level {
    let source = match index {
        1 => include_str!("../../../assets/revision-3-levels/leaf.json"),
        2 => include_str!("../../../assets/revision-3-levels/star.json"),
        3 => include_str!("../../../assets/revision-3-levels/butterfly.json"),
        4 => include_str!("../../../assets/revision-3-levels/harbor.json"),
        5 => include_str!("../../../assets/revision-3-levels/lantern.json"),
        6 => include_str!("../../../assets/revision-3-levels/koi.json"),
        7 => include_str!("../../../assets/revision-3-levels/garden.json"),
        8 => include_str!("../../../assets/revision-3-levels/moonrise.json"),
        9 => include_str!("../../../assets/revision-3-levels/mushroom.json"),
        10 => include_str!("../../../assets/revision-3-levels/sailfish.json"),
        11 => include_str!("../../../assets/revision-3-levels/orchid.json"),
        _ => include_str!("../../../assets/revision-3-levels/bloom.json"),
    };
    serde_json::from_str(source).expect("bundled revision-three level")
}

/// Layouts used by the first dense campaign.
pub fn revision_two_level(index: usize) -> Level {
    let source = match index {
        3 => include_str!("../../../assets/revision-2-levels/butterfly.json"),
        4 => include_str!("../../../assets/revision-2-levels/harbor.json"),
        5 => include_str!("../../../assets/revision-2-levels/lantern.json"),
        6 => include_str!("../../../assets/revision-2-levels/koi.json"),
        7 => include_str!("../../../assets/revision-2-levels/garden.json"),
        8 => include_str!("../../../assets/revision-2-levels/moonrise.json"),
        11 => include_str!("../../../assets/revision-2-levels/orchid.json"),
        9 => include_str!("../../../assets/revision-2-levels/mushroom.json"),
        10 => include_str!("../../../assets/revision-2-levels/sailfish.json"),
        _ => return revision_three_level(index),
    };
    let mut level: Level = serde_json::from_str(source).expect("valid revision-two level");
    level.legacy_order = true;
    level
}

pub fn has_revision_two_layout(index: usize) -> bool {
    matches!(index, 3..=11)
}

/// Layouts used by saved runs created before the campaign rebalance.
/// The first four levels were not changed and do not need a snapshot.
pub fn legacy_builtin_level(index: usize) -> Level {
    let source = match index {
        4 => include_str!("../../../assets/legacy-levels/harbor.json"),
        5 => include_str!("../../../assets/legacy-levels/lantern.json"),
        6 => include_str!("../../../assets/legacy-levels/koi.json"),
        7 => include_str!("../../../assets/legacy-levels/garden.json"),
        8 => include_str!("../../../assets/legacy-levels/moonrise.json"),
        9 => include_str!("../../../assets/legacy-levels/mushroom.json"),
        10 => include_str!("../../../assets/legacy-levels/sailfish.json"),
        11 => include_str!("../../../assets/legacy-levels/orchid.json"),
        _ => return revision_one_level(index),
    };
    let mut level: Level = serde_json::from_str(source).expect("valid legacy level");
    level.legacy_order = true;
    level
}

pub fn demo_level() -> Level {
    revision_one_level(0)
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn dense_campaign_has_complete_spools_and_authored_queues() {
        for index in 0..LEVEL_COUNT {
            let level = builtin_level(index);
            level.validate().unwrap();
            assert!(level.stitches.len() >= 4 * revision_one_level(index).stitches.len());
            assert!(level.spool_capacity.unwrap() >= 30);
            assert!((5..=8).contains(&level.slots));
            let path = solve(&level, 1000).expect("certified winding order");
            let mut state = State::new(&level);
            for cell in path {
                let slot = state.activate(&level, cell).unwrap();
                assert_eq!(
                    state.slots[slot].as_ref().unwrap().capacity,
                    level.spool_capacity.unwrap()
                );
                if level.rack_count(cell) > state.extracted[cell] {
                    assert!(state.unlocked(&level, cell));
                }
                if level.parallel_winding {
                    while !state.wind_round(&level).is_empty() {}
                } else {
                    while state.wind(&level).is_some() {}
                }
            }
            assert!(state.won());
            assert!(state.slots.iter().all(Option::is_none));
        }
    }
    #[test]
    fn campaign_has_short_relaxing_runs_and_verified_opening_risk() {
        let expected = [
            "easy",
            "easy",
            "easy",
            "medium",
            "medium",
            "medium",
            "hard",
            "hard",
            "nightmare",
            "easy",
            "easy",
            "hard",
        ];
        for (index, &difficulty) in expected.iter().enumerate() {
            let level = builtin_level(index);
            assert_eq!(level.difficulty, difficulty);
            let path = solve(&level, 1000).unwrap();
            let trace = trace_path(&level, &path).unwrap();
            match difficulty {
                "easy" => {
                    assert!(level.stitches.len() <= 4096);
                    assert!(path.len() <= 72);
                }
                "medium" => assert!(trace.opening_waiting_spools >= 2),
                "hard" => assert!(trace.opening_waiting_spools >= 4),
                "nightmare" => {
                    assert!(trace.opening_can_jam);
                    assert!(trace.opening_waiting_spools >= level.slots);
                }
                _ => unreachable!(),
            }
        }
    }

    #[test]
    fn continuous_scan_keeps_its_position_and_wraps_only_at_the_edge() {
        let mut level = builtin_level(0);
        level.obstacles.clear();
        for stitch in &mut level.stitches {
            stitch.requires.clear();
            stitch.color = 2;
        }
        let mut state = State::new(&level);
        let bottom = |s: &State, col: usize| *s.stacks[col].last().unwrap();
        let left = bottom(&state, 0);
        let right = bottom(&state, 3);
        let above_left = state.stacks[0][state.stacks[0].len() - 2];
        level.stitches[left].color = 0;
        level.stitches[right].color = 0;
        level.stitches[above_left].color = 0;
        state.slots[0] = Some(Spool {
            color: 0,
            used: 0,
            capacity: 10,
        });
        assert_eq!(state.winding_targets(&level, |_| true), vec![(left, 0)]);
        assert!(state.wind_at(&level, left, 0));
        assert!(!state.wind_at(&level, left, 0));
        assert_eq!(state.winding_targets(&level, |_| true), vec![(right, 0)]);
        assert!(state.wind_at(&level, right, 0));
        assert_eq!(
            state.winding_targets(&level, |_| true),
            vec![(above_left, 0)]
        );
    }

    #[test]
    fn scan_reserves_parallel_colors_and_preserves_cursor_across_wrap() {
        let mut level = builtin_level(0);
        level.obstacles.clear();
        for stitch in &mut level.stitches {
            stitch.color = 2;
            stitch.requires.clear();
        }
        let mut state = State::new(&level);
        let left = *state.stacks[0].last().unwrap();
        let mid = *state.stacks[3].last().unwrap();
        let right = *state.stacks[5].last().unwrap();
        level.stitches[left].color = 0;
        level.stitches[mid].color = 0;
        level.stitches[right].color = 1;
        for (slot, color) in [0, 1].into_iter().enumerate() {
            state.slots[slot] = Some(Spool {
                color,
                used: 0,
                capacity: 10,
            });
        }
        state.scan_column = 3;
        assert_eq!(state.wind_round(&level), vec![(mid, 0), (right, 1)]);
        assert_eq!(state.scan_column, 6);
        assert_eq!(state.wind_round(&level), vec![(left, 0)]);
        assert_eq!(state.scan_column, 1);
    }

    #[test]
    fn spatial_winding_ignores_file_order_and_skips_mismatched_colors() {
        let mut level = builtin_level(0);
        level.parallel_winding = true;
        level.scan_winding = false;
        level.stitches.reverse();
        level.obstacles.clear();
        for stitch in &mut level.stitches {
            stitch.requires.clear();
        }
        let mut state = State::new(&level);
        let bottom = |x: usize| *state.stacks[x].last().unwrap();
        let (left, skip, right) = (bottom(0), bottom(1), bottom(2));
        for stitch in &mut level.stitches {
            stitch.color = 2;
        }
        level.stitches[left].color = 0;
        level.stitches[right].color = 1;
        state.slots[0] = Some(Spool {
            color: 1,
            used: 0,
            capacity: 2,
        });
        state.slots[1] = Some(Spool {
            color: 0,
            used: 0,
            capacity: 2,
        });
        assert_eq!(state.pending(&level), Some((left, 1)));
        assert_eq!(state.wind_round(&level), vec![(left, 1), (right, 0)]);
        assert!(!state.removed[skip]);
        assert_ne!(state.stacks[0].last(), Some(&left));
        assert_eq!(state.stacks[1].last(), Some(&skip));
        assert!(state.winding_targets(&level, |_| true).is_empty());
    }

    #[test]
    fn concurrent_taps_and_winds_respect_slots_and_columns() {
        let level = builtin_level(0);
        let mut state = State::new(&level);
        let a = state.activate(&level, 0).unwrap();
        let b = state.activate(&level, 1).unwrap();
        assert_ne!(a, b);
        let (i, slot) = state.pending(&level).unwrap();
        assert!(state.wind_at(&level, i, slot));
        assert!(!state.wind_at(&level, i, slot));
        assert_eq!(state.slots.iter().flatten().count(), 2);
    }
    #[test]
    fn step_keeps_segment_lengths_near_their_rest_length() {
        let mut th = Thread::new([0., 0.], [1., 0.], 12);
        let rest = th.segment;
        for _ in 0..60 {
            th.step([0., 0.], [1., 0.], 1. / 60.);
        }
        for w in th.particles.windows(2) {
            let d = [
                w[1].position[0] - w[0].position[0],
                w[1].position[1] - w[0].position[1],
            ];
            let len = d[0].hypot(d[1]);
            assert!((len - rest).abs() <= 0.02, "segment drifted to {len}");
        }
    }
    #[test]
    fn step_pulls_the_average_position_downward() {
        let mut th = Thread::new([0., 0.], [1., 0.], 12);
        for _ in 0..30 {
            th.step([0., 0.], [1., 0.], 1. / 60.);
        }
        let mean_y =
            th.particles.iter().map(|p| p.position[1]).sum::<f32>() / th.particles.len() as f32;
        assert!(mean_y < -1e-4, "thread did not sag: {mean_y}");
    }
    #[test]
    fn a_single_clamped_spike_never_blows_up_the_thread() {
        let start = [0., 0.];
        let end = [1., 0.];
        let mut th = Thread::new(start, end, 12);
        th.step(start, end, 1.0);
        assert_eq!(th.particles[0].position, start);
        assert_eq!(th.particles.last().unwrap().position, end);
        for p in &th.particles {
            assert!(p.position.iter().all(|v| v.is_finite()));
        }
    }
    #[test]
    fn all_builtin_levels_solve() {
        for index in 0..LEVEL_COUNT {
            let level = builtin_level(index);
            level.validate().unwrap();
            let path = solve(&level, 100_000).unwrap_or_else(|| panic!("level {index}"));
            let mut state = State::new(&level);
            for i in path {
                assert!(!state.lost(&level));
                state.take(&level, i).unwrap();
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
    fn gravity_exposes_only_the_lowest_thread() {
        let l = demo_level();
        let mut s = State::new(&l);
        let bottom = s.stacks[0].last().copied().unwrap();
        let above = s.stacks[0][l.side() - 2];
        assert!(!s.exposed(&l, above));
        assert!(s.exposed(&l, bottom));
        assert!(s.pending(&l).is_none());
        let next_column = s.stacks[1].clone();
        s.activate(&l, 0).unwrap();
        assert_eq!(s.wind(&l), Some((bottom, 0)));
        assert_eq!(s.slots[0].as_ref().unwrap().used, 1);
        assert!(s.exposed(&l, above));
        assert_eq!(next_column, s.stacks[1]);
        assert!(s.activate(&l, 1).is_ok());
    }
    #[test]
    fn holes_unlock_only_orthogonal_cells() {
        let l = demo_level();
        let mut s = State::new(&l);
        assert!((0..64).all(|i| s.unlocked(&l, i) == (i < 8)));
        for i in [1, 9, 17, 16] {
            s.take(&l, i).unwrap();
        }
        assert!(
            s.unlocked(&l, 8) && s.unlocked(&l, 10) && s.unlocked(&l, 18) && s.unlocked(&l, 25)
        );
        assert!(!s.unlocked(&l, 15) && !s.unlocked(&l, 26));
        assert_eq!(s.taken.iter().filter(|v| **v).count(), 4);
    }
    #[test]
    fn blocked_spools_reserve_only_their_own_share() {
        let l = revision_one_level(1);
        let mut state = State::new(&l);
        let mut unreserved = l.stitches.iter().filter(|s| s.color == 0).count() as u32;
        let mut count = l.rack.iter().filter(|&&c| c == 0).count() as u32;
        for i in (0..8).filter(|&i| l.rack[i] == 0).take(5) {
            let j = state.activate(&l, i).unwrap();
            let quota = state.slots[j].as_ref().unwrap().capacity;
            assert_eq!(quota, unreserved.div_ceil(count));
            unreserved -= quota;
            count -= 1;
        }
        assert!(state.lost(&l));
        assert!(state.activate(&l, 0).is_err());
    }
    #[test]
    fn bounded_analysis_finds_a_real_slot_dead_end_without_assuming_unknowns() {
        let level = revision_one_level(1);
        let mut path = vec![1, 2, 3, 5, 0];
        path.extend((0..level.rack.len()).filter(|i| ![0, 1, 2, 3, 5].contains(i)));
        let mut state = State::new(&level);
        for &i in &path[..4] {
            state.take(&level, i).unwrap();
        }
        let mut wrong = state.clone();
        wrong.take(&level, 6).unwrap();
        assert!(wrong.lost(&level));
        state.take(&level, 0).unwrap();
        assert!(!state.lost(&level));
        let metrics = analyze_alternatives(&level, &path, 0).unwrap();
        assert!(metrics.dead_ends > 0);
        assert!(metrics.risky_decisions > 0);
        assert!(metrics.unresolved_decisions > 0);
        assert!(metrics.forced_planning_decisions <= metrics.risky_decisions);
    }

    #[test]
    fn rebalanced_campaign_has_progressive_pressure_and_legacy_solutions() {
        let mut previous_pressure = 0;
        let mut previous_gates = 0;
        for index in 4..LEVEL_COUNT {
            let level = revision_one_level(index);
            let path = solve(&level, 100_000).unwrap();
            let metrics = analyze_path(&level, &path).unwrap();
            assert!(
                metrics.waiting_steps > 0,
                "level {index} has no waiting moves"
            );
            assert!(
                metrics.pressure_steps >= previous_pressure,
                "level {index} pressure regressed"
            );
            assert!(
                level.obstacles.len() >= previous_gates,
                "level {index} gate count regressed"
            );
            assert!(level.rack.windows(2).filter(|p| p[0] != p[1]).count() >= level.rack.len() / 4);
            previous_pressure = metrics.pressure_steps;
            previous_gates = level.obstacles.len();
            let legacy = legacy_builtin_level(index);
            let old_path = solve(&legacy, 100_000).unwrap();
            let mut state = State::new(&legacy);
            for i in old_path {
                state.take(&legacy, i).unwrap();
            }
            assert!(state.won());
        }
    }

    #[test]
    fn search_distinguishes_dead_ends_and_budget() {
        let mut l = revision_one_level(1);
        l.rack.fill(0);
        l.rack[64..69].copy_from_slice(&[1, 2, 3, 4, 5]);
        assert_eq!(
            solve_detailed(&l, 0).unwrap().status,
            SearchStatus::BudgetExceeded
        );
        assert_eq!(
            solve_detailed(&l, 10000).unwrap().status,
            SearchStatus::Unsolvable
        );
    }
    #[test]
    fn path_metrics_count_alternatives_and_reject_incomplete_paths() {
        let level = revision_one_level(1);
        let path = solve(&level, 100_000).unwrap();
        let metrics = analyze_path(&level, &path).unwrap();
        assert_eq!(metrics.decisions, path.len());
        assert!(metrics.legal_moves >= path.len());
        assert!(metrics.pressure_steps <= path.len());
        assert!(metrics.waiting_steps <= path.len());
        assert!(analyze_path(&level, &path[..path.len() - 1]).is_err());
        let mut extra = path.clone();
        extra.push(0);
        assert!(analyze_path(&level, &extra).is_err());
    }
    #[test]
    fn alternative_search_respects_budget_and_validates_path() {
        let level = revision_one_level(1);
        let path = solve(&level, 100_000).unwrap();
        let metrics = analyze_alternatives(&level, &path, 0).unwrap();
        assert_eq!(metrics.expanded, 0);
        assert!(metrics.unexplored > 0);
        assert!(analyze_alternatives(&level, &path[..1], 0).is_err());
        let path_metrics = analyze_path(&level, &path).unwrap();
        assert_eq!(
            metrics.winning + metrics.dead_ends + metrics.unexplored,
            path_metrics.legal_moves - path.len()
        );
    }
    #[test]
    fn detects_gate_cycles() {
        let mut l = revision_one_level(1);
        l.obstacles[0].unlock_after = vec![l.stitches[2].id];
        assert!(l.validate().is_err());
        assert!(solve(&l, 100).is_none());
    }
    #[test]
    fn grid_and_unit_contract() {
        let mut l = demo_level();
        l.slots = 4;
        assert!(l.validate().is_err());
        l.slots = 5;
        l.stitches[0].length = 2;
        assert!(l.validate().is_err());
        l.stitches[0].length = 1;
        l.rack.pop();
        assert!(l.validate().is_err());
    }
    #[test]
    fn generated_dependency_graphs_preserve_rules() {
        for seed in 0..64u32 {
            let mut l = demo_level();
            for s in &mut l.stitches {
                if s.id >= 16 && (s.id + seed).is_multiple_of(3) {
                    s.requires.push(s.id - 16);
                }
            }
            // IDs rise downwards, so requiring the pixel above is a cycle.
            assert!(l.validate().is_err());
            for s in &mut l.stitches {
                s.requires.clear();
                if s.id < 240 && (s.id + seed).is_multiple_of(3) {
                    s.requires.push(s.id + 16);
                }
            }
            assert!(solve(&l, 1000).is_some());
        }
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
    #[test]
    fn quota_degrades_safely_when_slots_overreserve() {
        let l = demo_level();
        let color = (0..l.palette.len() as u32)
            .find(|&c| l.stitches.iter().filter(|s| s.color == c).count() >= 2)
            .expect("multicolour palette");
        let mut s = State::new(&l);
        let mut first = true;
        for (i, st) in l.stitches.iter().enumerate() {
            if st.color != color {
                continue;
            }
            if first {
                first = false;
            } else {
                s.removed[i] = true;
            }
        }
        // Exactly one pixel of this colour is left while a slot holds more.
        s.slots[0] = Some(Spool {
            color,
            used: 0,
            capacity: 16,
        });
        assert!(l.rack.contains(&color), "colour keeps a live rack cell");
        // Previously `(pixels - reserved)` would underflow-panic in debug.
        assert_eq!(s.capacity(&l, color), 0);
    }
    #[test]
    fn level_files_match_level_count() {
        // Anchor at the manifest and walk up structurally: verbatim Windows
        // paths (\\?\…) never normalize "..", so relative hops would miss.
        let manifest = std::path::Path::new(env!("CARGO_MANIFEST_DIR"));
        let dir = manifest
            .ancestors()
            .map(|ancestor| ancestor.join("assets/levels"))
            .find(|candidate| candidate.is_dir())
            .expect("bundled levels directory");
        let mut paths = Vec::new();
        for entry in std::fs::read_dir(dir).expect("bundled levels directory") {
            let path = entry.expect("level entry").path();
            if path
                .extension()
                .is_some_and(|e| e.eq_ignore_ascii_case("json"))
            {
                paths.push(path);
            }
        }
        assert_eq!(
            paths.len(),
            LEVEL_COUNT,
            "assets/levels holds {} json files but LEVEL_COUNT is {}; \
             wire a new level into builtin_level and the menu",
            paths.len(),
            LEVEL_COUNT
        );
        let bundled: Vec<String> = (0..LEVEL_COUNT).map(|i| builtin_level(i).name).collect();
        for path in paths {
            let name = serde_json::from_str::<Level>(&std::fs::read_to_string(&path).unwrap())
                .expect("parse level")
                .name;
            assert!(
                bundled.contains(&name),
                "{} is not reachable through builtin_level",
                path.display()
            );
        }
    }
}
