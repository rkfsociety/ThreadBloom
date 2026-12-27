//! Construct row-major witnesses using the same forced winding as the game.
use thread_core::{analyze_path, solve_detailed, Level, PathMetrics, State};

fn random(seed: &mut u32) -> u32 {
    *seed ^= *seed << 13;
    *seed ^= *seed >> 17;
    *seed ^= *seed << 5;
    *seed
}

pub fn diverse(level: &Level) -> bool {
    level
        .rack
        .windows(2)
        .filter(|pair| pair[0] != pair[1])
        .count()
        >= level.rack.len() / 4
}

pub fn construct(
    level: &mut Level,
    seed: u32,
    target_empty: f32,
    accept: impl Fn(&Level, &PathMetrics) -> bool,
) -> Result<(), String> {
    if level.rack.iter().all(|color| *color == level.rack[0]) {
        return Err("a single-color image cannot produce a varied rack".into());
    }
    let mut seed = if seed == 0 { 0x9843a17 } else { seed };
    let initial = level.rack.clone();
    let length = level.rack.len();
    for _ in 0..64 {
        level.rack.clone_from(&initial);
        let mut state = State::new(level);
        let mut complete = true;
        for i in 0..length {
            let before = state.removed.iter().filter(|&&v| v).count();
            let mut candidates = Vec::new();
            let mut visited = vec![false; level.palette.len()];
            for j in i..length {
                let color = level.rack[j] as usize;
                if visited[color] {
                    continue;
                }
                visited[color] = true;
                level.rack.swap(i, j);
                let mut next = state.clone();
                if next.take(level, i).is_ok() && !next.lost(level) {
                    let removed = next.removed.iter().filter(|&&v| v).count() - before;
                    let empty = next.slots.iter().filter(|s| s.is_none()).count();
                    let score = removed as f32 * 0.4 - (empty as f32 - target_empty).abs() * 4.
                        + (random(&mut seed) % 1600) as f32 / 100.;
                    candidates.push((score, j, next));
                }
                level.rack.swap(i, j);
            }
            let Some((_, j, next)) = candidates.into_iter().max_by(|a, b| a.0.total_cmp(&b.0))
            else {
                complete = false;
                break;
            };
            level.rack.swap(i, j);
            state = next;
        }
        if complete && state.won() {
            if let Some(path) = solve_detailed(level, 100_000)?.path {
                let metrics = analyze_path(level, &path)?;
                if accept(level, &metrics) {
                    return Ok(());
                }
            }
        }
    }
    Err("could not construct a varied, nontrivial certified rack within 64 attempts".into())
}
