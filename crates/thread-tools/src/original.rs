//! Original, deterministic pixel illustrations and their certified rack layouts.
use thread_core::{solve_detailed, Level, Obstacle, State, Stitch};

const SIDE: usize = 32;
const RACK: usize = 100;

fn ellipse(x: f32, y: f32, cx: f32, cy: f32, rx: f32, ry: f32) -> bool {
    ((x - cx) / rx).powi(2) + ((y - cy) / ry).powi(2) <= 1.
}

fn art(design: &str, x: f32, y: f32, ix: usize, iy: usize) -> usize {
    let mut c = if y > 0.55 { 1 } else { 0 };
    match design {
        "harbor" => {
            if ellipse(x, y, 0.26, -0.37, 0.29, 0.29) {
                c = 2;
            }
            if y > -0.12 + 0.13 * (x * 5. + 0.7).sin() {
                c = 3;
            }
            if y > 0.12 + 0.07 * (x * 9.).sin() {
                c = 1;
            }
            if y > 0.25 && ((ix + (iy / 2) * 3) % 9 < 4) && iy.is_multiple_of(3) {
                c = 4;
            }
            // Sailboat and its warm cabin.
            if y > 0.12 && y < 0.29 && x.abs() < 0.52 - (y - 0.12) * 1.1 {
                c = 5;
            }
            if y > -0.52 && y < 0.09 && x < -0.07 && x > -0.07 - (y + 0.52) * 0.66 {
                c = 4;
            }
            if y > -0.39 && y < 0.09 && x > -0.02 && x < -0.02 + (y + 0.39) * 0.61 {
                c = 2;
            }
            if x.abs() < 0.026 && (-0.58..0.14).contains(&y) {
                c = 5;
            }
        }
        "lantern" => {
            if (ix * 17 + iy * 11).is_multiple_of(31) {
                c = 4;
            }
            if ellipse(x, y, 0., -0.03, 0.55, 0.64) {
                c = if x.abs() > 0.39 { 3 } else { 2 };
                let rib =
                    (x.abs() / (1. - ((y + 0.03) / 0.70).powi(2)).max(0.15).sqrt() * 15.).round();
                if (x.abs() / (1. - ((y + 0.03) / 0.70).powi(2)).max(0.15).sqrt() * 15. - rib).abs()
                    < 0.18
                {
                    c = 3;
                }
                if ellipse(x, y, -0.14, -0.24, 0.16, 0.24) {
                    c = 4;
                }
            }
            if x.abs() < 0.29 && ((-0.70..-0.58).contains(&y) || (0.54..0.65).contains(&y)) {
                c = 5;
            }
            if x.abs() < 0.035 && (0.65..0.81).contains(&y) {
                c = 5;
            }
            if y > 0.77 && y < 0.97 && x.abs() < 0.13 - (y - 0.77) * 0.25 {
                c = 3;
            }
        }
        "koi" => {
            if (ix + iy * 3).is_multiple_of(17) {
                c = 1;
            }
            // Two diagonal koi, each with a forked tail and patches.
            for (cx, cy, sign) in [(-0.48, -0.10, 1.), (0.48, 0.10, -1.)] {
                let u = ((x - cx) * 0.72 + (y - cy) * 0.69) * sign / 0.8;
                let v = (-(x - cx) * 0.69 + (y - cy) * 0.72) * sign / 0.8;
                if u > 0.35
                    && u < 0.66
                    && v.abs() < (u - 0.32) * 0.75
                    && (u < 0.53 || v.abs() > (u - 0.53) * 0.55)
                {
                    c = 4;
                }
                if ellipse(u, v, -0.03, 0., 0.43, 0.19) {
                    c = if sign > 0. { 4 } else { 2 };
                    if ((u + 0.19).powi(2) + (v - 0.08).powi(2) < 0.017)
                        || ((u - 0.12).powi(2) + (v + 0.10).powi(2) < 0.012)
                    {
                        c = 3;
                    }
                }
                if ellipse(u, v, -0.32, 0.06, 0.045, 0.045) {
                    c = 5;
                }
                if ellipse(u, v, 0.03, 0.21, 0.15, 0.07) {
                    c = 3;
                }
            }
        }
        "garden" => {
            if (ix * 13 + iy * 7).is_multiple_of(23) && y < 0.25 {
                c = 4;
            }
            if ellipse(x, y, 0.25, -0.43, 0.36, 0.36) && !ellipse(x, y, 0.40, -0.52, 0.30, 0.30) {
                c = 4;
            }
            if y > 0.48 + 0.13 * (x * 6.).sin() {
                c = 1;
            }
            for (cx, cy) in [(-0.62, 0.15), (-0.18, 0.35), (0.54, 0.21)] {
                if (x - cx - 0.12 * (y - cy)).abs() < 0.027 && y > cy {
                    c = 5;
                }
                if ellipse(x, y, cx + 0.10, cy + 0.22, 0.13, 0.065) {
                    c = 1;
                }
                for a in 0..5 {
                    let angle = a as f32 * std::f32::consts::TAU / 5.;
                    if ellipse(
                        x,
                        y,
                        cx + 0.105 * angle.cos(),
                        cy + 0.105 * angle.sin(),
                        0.09,
                        0.09,
                    ) {
                        c = 3;
                    }
                }
                if ellipse(x, y, cx, cy, 0.06, 0.06) {
                    c = 2;
                }
            }
        }
        _ => unreachable!(),
    }
    c
}

fn random(seed: &mut u32) -> u32 {
    *seed ^= *seed << 13;
    *seed ^= *seed >> 17;
    *seed ^= *seed << 5;
    *seed
}

pub fn generate(design: &str) -> Result<Level, String> {
    let (name, palette) = match design {
        "harbor" => (
            "Dusk Harbor",
            [0x27365d, 0x225d72, 0xffae55, 0x694e80, 0x65d4cb, 0xf4dfad],
        ),
        "lantern" => (
            "Paper Lantern",
            [0x272d59, 0x493d72, 0xf3813d, 0xc54345, 0xffcf70, 0x804d39],
        ),
        "koi" => (
            "Koi",
            [0x19455b, 0x247e89, 0xffdfad, 0xf36c42, 0xf3b65b, 0x353351],
        ),
        "garden" => (
            "Moon Garden",
            [0x25294f, 0x38766e, 0xffc463, 0xe878a8, 0xf3dfa3, 0x509b7c],
        ),
        _ => return Err("unknown original design".into()),
    };
    let mut stitches = Vec::new();
    let mut counts = [0usize; 6];
    for y in 0..SIDE {
        for x in 0..SIDE {
            let color = art(
                design,
                (x as f32 + 0.5) * 2. / SIDE as f32 - 1.,
                (y as f32 + 0.5) * 2. / SIDE as f32 - 1.,
                x,
                y,
            );
            counts[color] += 1;
            stitches.push(Stitch {
                id: (y * SIDE + x) as u32,
                position: [
                    (x as f32 + 0.5) / SIDE as f32,
                    (y as f32 + 0.5) / SIDE as f32,
                ],
                color: color as u32,
                length: 1,
                requires: vec![],
            });
        }
    }
    // Allocate spools proportionally, then construct a row-major witness
    // using the same forced winding as the game.
    let mut quotas = counts.map(|n| usize::from(n > 0));
    for _ in quotas.iter().sum::<usize>()..RACK {
        let c = (0..6)
            .max_by(|&a, &b| {
                (counts[a] as f64 / (quotas[a] + 1) as f64)
                    .total_cmp(&(counts[b] as f64 / (quotas[b] + 1) as f64))
            })
            .unwrap();
        quotas[c] += 1;
    }
    let rack: Vec<u32> = quotas
        .iter()
        .enumerate()
        .flat_map(|(c, &n)| std::iter::repeat_n(c as u32, n))
        .collect();
    let gate_count = match design {
        "harbor" => 4,
        "lantern" => 5,
        "koi" => 6,
        _ => 7,
    };
    let obstacles = (0..gate_count)
        .map(|i| Obstacle {
            rect: [
                i as f32 / gate_count as f32,
                0.,
                1. / gate_count as f32,
                0.30,
            ],
            unlock_after: vec![
                ((SIDE * 3 / 4 + i % 4) * SIDE + (2 * i + 1) * SIDE / (2 * gate_count)) as u32,
            ],
        })
        .collect();
    let mut level = Level {
        name: name.into(),
        palette: palette.to_vec(),
        columns: 10,
        cell_size: 1. / SIDE as f32,
        rack,
        slots: 5,
        stitches,
        obstacles,
    };
    let mut seed = 0x9843a17u32;
    let initial = level.rack.clone();
    for _ in 0..64 {
        level.rack.clone_from(&initial);
        let mut state = State::new(&level);
        let mut complete = true;
        for i in 0..RACK {
            let before = state.removed.iter().filter(|&&v| v).count();
            let mut candidates = Vec::new();
            let mut visited = [false; 6];
            for j in i..RACK {
                let color = level.rack[j] as usize;
                if visited[color] {
                    continue;
                }
                visited[color] = true;
                level.rack.swap(i, j);
                let mut next = state.clone();
                if next.take(&level, i).is_ok() && !next.lost(&level) {
                    let removed = next.removed.iter().filter(|&&v| v).count() - before;
                    let empty = next.slots.iter().filter(|s| s.is_none()).count();
                    let score = removed as f32 * 2.
                        + empty as f32 * 3.
                        + (random(&mut seed) % 1200) as f32 / 100.;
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
            let report = solve_detailed(&level, 100_000)?;
            if report.path.is_some() {
                return Ok(level);
            }
        }
    }
    Err("could not construct a certified rack".into())
}
