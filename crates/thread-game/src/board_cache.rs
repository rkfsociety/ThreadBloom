//! CPU-side texture cache shared with deterministic host validation.
use thread_core::{Level, State};
pub const SIDE: u32 = 128;

pub struct BoardPixels {
    pub pixels: Vec<u8>,
    removed: Vec<bool>,
    level_key: usize,
    original: bool,
    column_lengths: [usize; SIDE as usize],
    blocked_bottom: [bool; SIDE as usize],
    closed_obstacles: Vec<bool>,
}

impl Default for BoardPixels {
    fn default() -> Self {
        Self {
            pixels: vec![0; (SIDE * SIDE * 4) as usize],
            removed: Vec::new(),
            level_key: 0,
            original: false,
            column_lengths: [0; SIDE as usize],
            blocked_bottom: [false; SIDE as usize],
            closed_obstacles: Vec::new(),
        }
    }
}

impl BoardPixels {
    pub fn update(&mut self, level: &Level, state: &State, original: bool) -> bool {
        let side = level.side();
        let key = level.stitches.as_ptr() as usize;
        let changed_level = self.level_key != key || self.original != original;
        if changed_level || self.removed != state.removed {
            self.level_key = key;
            self.original = original;
            self.removed.clone_from(&state.removed);
            // Obstacle dependencies are resolved once per state, not for
            // every single texel. Unchanged columns retain their cached pixels.
            let obstacles_changed = self.closed_obstacles.len() != level.obstacles.len()
                || level
                    .obstacles
                    .iter()
                    .zip(&self.closed_obstacles)
                    .any(|(o, &was_closed)| was_closed == state.obstacle_open(level, o));
            if changed_level || obstacles_changed {
                self.closed_obstacles.clear();
                self.closed_obstacles.extend(
                    level
                        .obstacles
                        .iter()
                        .map(|o| !state.obstacle_open(level, o)),
                );
            }
            if changed_level {
                self.pixels.fill(0);
            }
            if original {
                for (i, s) in level.stitches.iter().enumerate() {
                    let x = ((s.position[0] * side as f32) as usize).min(side - 1);
                    let y = ((s.position[1] * side as f32) as usize).min(side - 1);
                    put_pixel(&mut self.pixels, level, x, y, i, false);
                }
            } else {
                for (x, col) in state.stacks.iter().enumerate() {
                    let blocked = col.last().is_some_and(|&i| !state.exposed(level, i));
                    if !changed_level
                        && !obstacles_changed
                        && self.column_lengths[x] == col.len()
                        && self.blocked_bottom[x] == blocked
                    {
                        continue;
                    }
                    self.column_lengths[x] = col.len();
                    self.blocked_bottom[x] = blocked;
                    for y in 0..side - col.len() {
                        let offset = (y * SIDE as usize + x) * 4;
                        self.pixels[offset..offset + 4].fill(0);
                    }
                    for (height, &i) in col.iter().rev().enumerate() {
                        let locked =
                            (height == 0 && blocked)
                                || level.obstacles.iter().zip(&self.closed_obstacles).any(
                                    |(o, &closed)| closed && o.covers(level.stitches[i].position),
                                );
                        put_pixel(&mut self.pixels, level, x, side - 1 - height, i, locked);
                    }
                }
            }
            true
        } else {
            false
        }
    }
}

fn put_pixel(pixels: &mut [u8], level: &Level, x: usize, y: usize, i: usize, locked: bool) {
    let c = crate::color::art_rgb(level.palette[level.stitches[i].color as usize]);
    let offset = (y * SIDE as usize + x) * 4;
    let shade = if locked { 0.87 } else { 1. };
    for (k, channel) in c.iter().take(3).enumerate() {
        pixels[offset + k] = (channel * shade * 255.).round() as u8;
    }
    pixels[offset + 3] = 255;
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn opening_obstacles_invalidates_other_columns() {
        let level = thread_core::revision_one_level(1);
        let mut state = State::new(&level);
        let moves = thread_core::solve(&level, 100_000).unwrap();
        let mut cache = BoardPixels::default();
        let mut full = BoardPixels::default();
        cache.update(&level, &state, false);
        assert!(cache.closed_obstacles.iter().any(|&v| v));
        for tap in moves {
            state.activate(&level, tap).unwrap();
            while state.wind(&level).is_some() {
                cache.update(&level, &state, false);
                full.level_key = 0;
                full.update(&level, &state, false);
                assert_eq!(cache.pixels, full.pixels);
                if cache.closed_obstacles.iter().all(|&v| !v) {
                    return;
                }
            }
        }
        panic!("verified legacy witness did not open the gate");
    }

    #[test]
    fn cached_columns_match_full_rebuild_after_winding_and_undo() {
        let level = thread_core::builtin_level(3);
        assert_eq!(level.side(), 128);
        let mut state = State::new(&level);
        let initial = state.clone();
        let mut cache = BoardPixels::default();
        assert!(cache.update(&level, &state, false));
        assert!(!cache.update(&level, &state, false));
        let mut full = BoardPixels::default();
        let mut count = 0;
        let mut cached_time = std::time::Duration::ZERO;
        let mut full_time = std::time::Duration::ZERO;
        for &tap in &level.witness {
            state.activate(&level, tap).unwrap();
            while let Some((i, slot)) = state.wind(&level) {
                // state.wind returns a committed stitch in the core.
                assert!(state.removed[i]);
                let _ = slot;
                let start = std::time::Instant::now();
                assert!(cache.update(&level, &state, false));
                cached_time += start.elapsed();
                full.level_key = 0;
                let start = std::time::Instant::now();
                assert!(full.update(&level, &state, false));
                full_time += start.elapsed();
                assert_eq!(cache.pixels, full.pixels);
                count += 1;
                if count >= 512 {
                    break;
                }
            }
            if count >= 512 {
                break;
            }
        }
        assert_eq!(count, 512);
        println!("128x128 CPU texture cache, {count} committed stitches: incremental {:.3}ms, full {:.3}ms",
            cached_time.as_secs_f64()*1000., full_time.as_secs_f64()*1000.);
        assert!(cache.update(&level, &initial, false));
        full.level_key = 0;
        full.update(&level, &initial, false);
        assert_eq!(cache.pixels, full.pixels);
        assert!(cache.update(&level, &state, true));
        full.level_key = 0;
        full.update(&level, &state, true);
        assert_eq!(cache.pixels, full.pixels);
    }
}
