//! Offline image authoring with complete, equal-capacity spools.
use thread_core::{Level, Spool, State, Stitch};

pub fn author(
    input: &str,
    side: u32,
    colors: usize,
    capacity: u32,
    slots: usize,
    theme: &str,
    difficulty: &str,
) -> Result<Level, String> {
    if ![48, 64, 96, 128].contains(&side)
        || !(1..=6).contains(&colors)
        || capacity < 30
        || !(5..=8).contains(&slots)
        || !(side * side).is_multiple_of(capacity)
        || !(64..=154).contains(&(side * side / capacity))
    {
        return Err("invalid size, colors, capacity or slots".into());
    }
    let image = image::open(input)
        .map_err(|e| e.to_string())?
        .resize_exact(side, side, image::imageops::FilterType::Lanczos3)
        .to_rgb8();
    let mut histogram = std::collections::BTreeMap::<u32, usize>::new();
    for p in image.pixels() {
        let c = ((p[0] as u32 & 0xE0) << 16) | ((p[1] as u32 & 0xE0) << 8) | (p[2] as u32 & 0xE0);
        *histogram.entry(c).or_default() += 1;
    }
    let mut ranked: Vec<_> = histogram.into_iter().collect();
    ranked.sort_by_key(|&(c, n)| (std::cmp::Reverse(n), c));
    let palette: Vec<_> = ranked.iter().take(colors).map(|p| p.0).collect();
    let distance = |p: &image::Rgb<u8>, c: u32| -> i32 {
        (0..3)
            .map(|k| {
                let d = p[k] as i32 - ((c >> (16 - 8 * k)) & 255) as i32;
                d * d
            })
            .sum()
    };
    let mut stitches: Vec<_> = image
        .enumerate_pixels()
        .map(|(x, y, p)| {
            let color = (0..palette.len())
                .min_by_key(|&c| distance(p, palette[c]))
                .unwrap();
            Stitch {
                id: y * side + x,
                position: [
                    (x as f32 + 0.5) / side as f32,
                    (y as f32 + 0.5) / side as f32,
                ],
                color: color as u32,
                length: 1,
                requires: vec![],
            }
        })
        .collect();
    let mut counts = vec![0usize; palette.len()];
    for s in &stitches {
        counts[s.color as usize] += 1;
    }
    let mut targets: Vec<_> = counts
        .iter()
        .map(|n| n / capacity as usize * capacity as usize)
        .collect();
    let mut fractions: Vec<_> = (0..counts.len()).collect();
    fractions.sort_by_key(|&c| (std::cmp::Reverse(counts[c] % capacity as usize), c));
    let extra = (stitches.len() - targets.iter().sum::<usize>()) / capacity as usize;
    for &c in fractions.iter().take(extra) {
        targets[c] += capacity as usize;
    }
    while let Some(c) = (0..counts.len()).find(|&c| counts[c] > targets[c]) {
        let d = (0..counts.len())
            .find(|&d| counts[d] < targets[d])
            .ok_or("color balance")?;
        let i = (0..stitches.len())
            .filter(|&i| stitches[i].color as usize == c)
            .min_by_key(|&i| {
                distance(
                    image.get_pixel(i as u32 % side, i as u32 / side),
                    palette[d],
                ) - distance(
                    image.get_pixel(i as u32 % side, i as u32 / side),
                    palette[c],
                )
            })
            .unwrap();
        stitches[i].color = d as u32;
        counts[c] -= 1;
        counts[d] += 1;
    }
    let mut level = Level {
        name: "Image level".into(),
        palette,
        columns: 8,
        cell_size: 1. / side as f32,
        slots,
        spool_capacity: Some(capacity),
        queues: vec![],
        theme: theme.into(),
        difficulty: difficulty.into(),
        parallel_winding: true,
        scan_winding: true,
        legacy_order: false,
        witness: vec![],
        rack: vec![0; 64],
        stitches,
        obstacles: vec![],
    };
    let mut witness = None;
    for attempt in 0..100u32 {
        let mut seed = attempt + 1;
        let mut state = State::new(&level);
        let mut remaining: Vec<_> = counts.iter().map(|n| n / capacity as usize).collect();
        let mut order = Vec::new();
        loop {
            while !state.wind_round(&level).is_empty() {}
            if state.won() {
                witness = Some(order);
                break;
            }
            let Some(slot) = state.slots.iter().position(Option::is_none) else {
                break;
            };
            let mut visible = vec![0u32; counts.len()];
            for col in &state.stacks {
                if let Some(&i) = col.last() {
                    if state.exposed(&level, i) {
                        visible[level.stitches[i].color as usize] += 1;
                    }
                }
            }
            let mut choices = Vec::new();
            for (c, &n) in visible.iter().enumerate() {
                seed = seed.wrapping_mul(1664525).wrapping_add(1013904223);
                if n > 0 && remaining[c] > 0 {
                    choices.push((n * 100 + seed % (200 + attempt % 9 * 100), c));
                }
            }
            let Some((_, c)) = choices.into_iter().max() else {
                break;
            };
            remaining[c] -= 1;
            order.push(c as u32);
            state.slots[slot] = Some(Spool {
                color: c as u32,
                used: 0,
                capacity,
            });
        }
        if witness.is_some() {
            break;
        }
    }
    let order = witness.ok_or("no winding witness found; reduce colors or increase slots")?;
    level.rack.copy_from_slice(&order[..64]);
    level.queues = vec![vec![]; 64];
    for (i, &c) in order[64..].iter().enumerate() {
        level.queues[i % 10].push(c);
    }
    level.validate()?;
    Ok(level)
}
