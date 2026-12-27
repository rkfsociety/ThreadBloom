//! Original, deterministic pixel illustrations and their certified rack layouts.
#[cfg(test)]
use thread_core::{analyze_path, solve_detailed, State};
use thread_core::{Level, Obstacle, Stitch};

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
        "moonrise" => {
            if ellipse(x, y, -0.10, -0.30, 0.39, 0.39) && !ellipse(x, y, 0.06, -0.40, 0.33, 0.33) {
                c = 2;
            }
            for (cx, top) in [(-0.65, -0.05), (-0.08, 0.02), (0.53, -0.18)] {
                if y > top + (x - cx).abs() * 1.3 && y < 0.62 {
                    c = if y < top + 0.15 {
                        4
                    } else if x < cx {
                        3
                    } else {
                        5
                    };
                }
            }
            if y > 0.60 {
                c = if (ix + iy * 2) % 9 < 3 { 4 } else { 1 };
            }
        }
        "mushroom" => {
            if ellipse(x, y, 0.0, 0.56, 0.80, 0.18) {
                c = 1;
            }
            if ellipse(x, y, 0.0, 0.22, 0.22, 0.46) {
                c = 4;
            }
            if ellipse(x, y, 0.0, -0.13, 0.72, 0.48) && y < 0.04 {
                c = 3;
                for (a, b) in [(-0.40, -0.19), (-0.13, -0.40), (0.22, -0.30), (0.46, -0.10)] {
                    if ellipse(x, y, a, b, 0.10, 0.075) {
                        c = 2;
                    }
                }
            }
            if y > 0.39 && y < 0.65 && (x.abs() - 0.63).abs() < (y - 0.37) * 0.45 {
                c = 5;
            }
        }
        "sailfish" => {
            if y > 0.48 + 0.08 * (x * 9.).sin() {
                c = 1;
            }
            let u = (x + y) * 0.707;
            let v = (y - x) * 0.707;
            if u > 0.35
                && u < 0.85
                && v.abs() < (u - 0.32) * 0.8
                && (u < 0.67 || v.abs() > (u - 0.67) * 0.6)
            {
                c = 3;
            }
            if ellipse(u, v, -0.10, 0., 0.53, 0.23) {
                c = if v > 0.03 { 4 } else { 2 };
            }
            if u > -0.24 && u < 0.28 && v < -0.12 && v > -0.45 + (u + 0.02).abs() * 0.8 {
                c = 3;
            }
            if ellipse(u, v, -0.45, -0.05, 0.055, 0.055) {
                c = 5;
            }
        }
        "orchid" => {
            for a in 0..5 {
                let t = a as f32 * std::f32::consts::TAU / 5. - 1.57;
                let u = (x * t.cos() + (y + 0.08) * t.sin()) - 0.34;
                let v = -x * t.sin() + (y + 0.08) * t.cos();
                if ellipse(u, v, 0., 0., 0.38, 0.22) {
                    c = if v.abs() < 0.035 { 4 } else { 3 };
                }
            }
            if ellipse(x, y, 0., 0.02, 0.18, 0.24) {
                c = 2;
            }
            if ellipse(x, y, 0., 0.09, 0.09, 0.10) {
                c = 5;
            }
            if y > 0.54 && x.abs() < 0.045 {
                c = 1;
            }
        }
        _ => unreachable!(),
    }
    c
}

pub fn generate(design: &str) -> Result<Level, String> {
    generate_with_seed(design, 0x9843a17)
}

pub fn generate_with_seed(design: &str, seed: u32) -> Result<Level, String> {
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
        "moonrise" => (
            "Alpine Moon",
            [0x27365d, 0x225d72, 0xffcf70, 0x5577a0, 0xd4e7ef, 0x365574],
        ),
        "mushroom" => (
            "Forest Toadstool",
            [0x253d40, 0x39785d, 0xffe6ae, 0xd55348, 0xe5b579, 0x76ad71],
        ),
        "sailfish" => (
            "Sailfish",
            [0x173b59, 0x247e89, 0x9fe5dc, 0xf39648, 0x58b8cf, 0x292c50],
        ),
        "orchid" => (
            "Orchid",
            [0x332c51, 0x527b67, 0xffba57, 0xd46ca6, 0xf2a7d1, 0x8c456c],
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
        "harbor" | "lantern" => 4,
        "koi" | "garden" => 5,
        "moonrise" | "mushroom" => 6,
        "sailfish" => 7,
        _ => 8,
    };
    // Place every key below every gate. The layout varies with the seed while
    // retaining an acyclic bottom-up witness and the same obstacle rules.
    let obstacles = (0..gate_count)
        .map(|i| {
            let variant = (seed.wrapping_add(i as u32) % 3) as usize;
            let rect = match variant {
                0 => [
                    i as f32 / gate_count as f32,
                    0.08 + (i % 3) as f32 * 0.10,
                    1. / gate_count as f32,
                    0.10,
                ],
                1 => [
                    0.12 + (i % 3) as f32 * 0.18,
                    i as f32 * 0.4 / gate_count as f32,
                    0.18,
                    0.4 / gate_count as f32,
                ],
                _ => [
                    i as f32 / gate_count as f32,
                    0.16 + (i % 2) as f32 * 0.12,
                    1. / gate_count as f32,
                    0.12,
                ],
            };
            let key_col = (2 * i + 1) * SIDE / (2 * gate_count);
            let mut unlock_after = vec![((SIDE * 3 / 4 + i % 3) * SIDE + key_col) as u32];
            if matches!(design, "moonrise" | "mushroom" | "sailfish" | "orchid") && i % 2 == 0 {
                unlock_after.push(((SIDE - 1) * SIDE + (key_col + SIDE / 2) % SIDE) as u32);
            }
            Obstacle { rect, unlock_after }
        })
        .collect();
    let mut level = Level {
        name: name.into(),
        palette: palette.to_vec(),
        columns: 10,
        cell_size: 1. / SIDE as f32,
        rack,
        slots: 5,
        spool_capacity: None,
        queues: vec![],
        theme: String::new(),
        difficulty: String::new(),
        parallel_winding: false,
        scan_winding: true,
        legacy_order: false,
        witness: vec![],
        stitches,
        obstacles,
    };
    let target_empty = if matches!(design, "harbor" | "lantern" | "koi") {
        3.0_f32
    } else {
        2.0_f32
    };
    crate::rack::construct(&mut level, seed, target_empty, |level, metrics| {
        let pressure = metrics.pressure_steps;
        let in_band = match design {
            "harbor" => pressure <= 15,
            "lantern" | "koi" => (5..=30).contains(&pressure),
            "garden" | "moonrise" => (10..=45).contains(&pressure),
            _ => pressure >= 20,
        };
        metrics.waiting_steps > 0
            && metrics.immediate_dead_ends > 0
            && in_band
            && crate::rack::diverse(level)
    })?;
    Ok(level)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn original_candidates_are_nontrivial_diverse_and_replayable() {
        for design in [
            "harbor", "lantern", "koi", "garden", "moonrise", "mushroom", "sailfish", "orchid",
        ] {
            let first = generate_with_seed(design, 1).unwrap();
            let second = generate_with_seed(design, 2).unwrap();
            assert_ne!(
                first.obstacles[0].rect, second.obstacles[0].rect,
                "{design}"
            );
            let path = solve_detailed(&first, 100_000).unwrap().path.unwrap();
            let metrics = analyze_path(&first, &path).unwrap();
            assert!(metrics.waiting_steps > 0, "{design}");
            assert!(
                first
                    .rack
                    .windows(2)
                    .filter(|pair| pair[0] != pair[1])
                    .count()
                    >= first.rack.len() / 4
            );
            let mut state = State::new(&first);
            for i in path {
                state.take(&first, i).unwrap();
            }
            assert!(state.won());
        }
    }
}
