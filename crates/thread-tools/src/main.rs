use std::{env, fs, process};
#[cfg(test)]
use thread_core::solve;
use thread_core::{solve_detailed, Level, SearchStatus, Stitch};

fn read_level(path: &str) -> Result<Level, String> {
    let l: Level = serde_json::from_slice(&fs::read(path).map_err(|e| e.to_string())?)
        .map_err(|e| e.to_string())?;
    l.validate()?;
    Ok(l)
}
fn save(path: &str, level: &Level) -> Result<(), String> {
    level.validate()?;
    let data = serde_json::to_string_pretty(level).map_err(|e| e.to_string())?;
    fs::write(path, format!("{data}\n")).map_err(|e| e.to_string())
}
fn number(s: &str) -> Result<u32, String> {
    s.parse().map_err(|_| format!("invalid number: {s}"))
}

fn generate(input: &str, size: u32, max_colors: usize, layers: u32) -> Result<Level, String> {
    if !(2..=16).contains(&size) {
        return Err("size must be 2..16".into());
    }
    if !(1..=6).contains(&max_colors) || !(1..=size).contains(&layers) {
        return Err("colors must be 1..6 and layers 1..size".into());
    }
    let img = image::open(input)
        .map_err(|e| e.to_string())?
        .resize_exact(size, size, image::imageops::FilterType::Triangle)
        .to_rgb8();
    let mut counts = std::collections::BTreeMap::<u32, usize>::new();
    let quantize = |p: &image::Rgb<u8>| -> u32 {
        ((p[0] as u32 & 0xE0) << 16) | ((p[1] as u32 & 0xE0) << 8) | (p[2] as u32 & 0xE0)
    };
    for p in img.pixels() {
        *counts.entry(quantize(p)).or_default() += 1;
    }
    let mut colors: Vec<_> = counts.into_iter().collect();
    colors.sort_by_key(|(c, n)| (std::cmp::Reverse(*n), *c));
    let palette: Vec<u32> = colors.iter().take(max_colors).map(|p| p.0).collect();
    let mut stitches = Vec::new();
    for (x, y, p) in img.enumerate_pixels() {
        let c = quantize(p);
        let distance = |q: u32| -> i32 {
            [0, 8, 16]
                .into_iter()
                .map(|s| {
                    let d = ((c >> s) & 255) as i32 - ((q >> s) & 255) as i32;
                    d * d
                })
                .sum()
        };
        let color = palette
            .iter()
            .enumerate()
            .min_by_key(|(_, q)| distance(**q))
            .unwrap()
            .0;
        let id = y * size + x;
        let requires = vec![];
        stitches.push(Stitch {
            id,
            position: [
                (x as f32 + 0.5) / size as f32,
                (y as f32 + 0.5) / size as f32,
            ],
            color: color as u32,
            length: 1,
            requires,
        });
    }
    // Flood inward from color boundaries. Each stitch depends on an earlier
    // wave in the same connected color region.
    let side = size as usize;
    let neighbors = |i: usize| {
        let (x, y) = (i % side, i / side);
        [
            if x > 0 { Some(i - 1) } else { None },
            if x + 1 < side { Some(i + 1) } else { None },
            if y > 0 { Some(i - side) } else { None },
            if y + 1 < side { Some(i + side) } else { None },
        ]
        .into_iter()
        .flatten()
    };
    let mut distance = vec![usize::MAX; stitches.len()];
    let mut parent = vec![None; stitches.len()];
    let mut queue = std::collections::VecDeque::new();
    for i in 0..stitches.len() {
        let (x, y) = (i % side, i / side);
        if x == 0
            || y == 0
            || x + 1 == side
            || y + 1 == side
            || neighbors(i).any(|j| stitches[j].color != stitches[i].color)
        {
            distance[i] = 0;
            queue.push_back(i);
        }
    }
    while let Some(i) = queue.pop_front() {
        for j in neighbors(i) {
            if stitches[j].color == stitches[i].color && distance[j] == usize::MAX {
                distance[j] = distance[i] + 1;
                parent[j] = Some(i);
                queue.push_back(j);
            }
        }
    }
    for i in 0..stitches.len() {
        let wave = distance[i].min(layers as usize - 1);
        if wave > 0 {
            let mut j = i;
            while distance[j] > wave - 1 {
                j = parent[j].ok_or("invalid region boundary")?;
            }
            let required = stitches[j].id;
            stitches[i].requires.push(required);
        }
    }
    // Each color has independent dependencies and needs at most four spools.
    let mut counts = vec![0u32; palette.len()];
    for stitch in &stitches {
        counts[stitch.color as usize] += 1;
    }
    let spool_capacity = counts.iter().max().unwrap().div_ceil(4).max(2);
    // Give the first exposed stitch the remainder. All subsequent stitches
    // have unit length, so winding cannot strand a partial spool.
    for (i, &n) in counts.iter().enumerate() {
        let first = stitches
            .iter_mut()
            .find(|s| s.color as usize == i && s.requires.is_empty())
            .ok_or("missing color boundary")?;
        first.length += n.next_multiple_of(spool_capacity) - n;
    }
    let mut rack = Vec::new();
    for row in 0..4 {
        for (i, &n) in counts.iter().enumerate() {
            if n > row * spool_capacity {
                rack.push(i as u32)
            }
        }
    }
    let level = Level {
        name: "Image level".into(),
        slots: palette.len(),
        columns: palette.len(),
        rack,
        palette,
        spool_capacity,
        stitches,
        obstacles: vec![],
    };
    solve_detailed(&level, 100_000)?
        .path
        .ok_or("could not certify rack")?;
    Ok(level)
}
fn run(args: &[String]) -> Result<(), String> {
    match args {
        [cmd, file] if cmd == "validate" => { read_level(file)?; println!("Valid"); }
        [cmd, file] if cmd == "solve" => {
            let l = read_level(file)?;
            let path = solve_detailed(&l, 100_000)?.path.ok_or("no solution found within search budget")?;
            println!("{}", serde_json::to_string(&path).unwrap());
        }
        [cmd, file, budget] if cmd == "analyze" => {
            let level = read_level(file)?;
            let report = solve_detailed(&level, number(budget)? as usize)?;
            let status = match report.status {
                SearchStatus::Solved => "solved",
                SearchStatus::Unsolvable => "unsolvable",
                SearchStatus::BudgetExceeded => "budget_exceeded",
            };
            let ids = report.path;
            println!("{}", serde_json::json!({"status":status,"expanded":report.expanded,"rack_indices":ids}));
        }
        [cmd, input, output, size] if cmd == "generate" => {
            let size = number(size)?;
            save(output, &generate(input, size, 6, size)?)?;
        }
        [cmd, input, output, size, colors, layers] if cmd == "generate" => {
            save(output, &generate(input, number(size)?, number(colors)? as usize, number(layers)?)?)?;
        }
        [cmd, input, output, op, rest @ ..] if cmd == "edit" => {
            let mut l = read_level(input)?;
            match (op.as_str(), rest) {
                ("remove", [id]) => {
                    let id = number(id)?;
                    if l.stitches.iter().any(|s| s.requires.contains(&id)) { return Err("stitch is required by another stitch".into()); }
                    let n = l.stitches.len();
                    l.stitches.retain(|s| s.id != id);
                    if n == l.stitches.len() { return Err("unknown stitch".into()); }
                }
                ("add", [id, x, y, color]) => {
                    l.stitches.push(Stitch { id: number(id)?, position: [x.parse().map_err(|_| "invalid x")?, y.parse().map_err(|_| "invalid y")?],
                        color: number(color)?, length: 1, requires: vec![] });
                }
                ("link", [id, required]) | ("unlink", [id, required]) => {
                    let id = number(id)?;
                    let required = number(required)?;
                    let s = l.stitches.iter_mut().find(|s| s.id == id).ok_or("unknown stitch")?;
                    if op == "link" { if !s.requires.contains(&required) { s.requires.push(required); } }
                    else { s.requires.retain(|v| *v != required); }
                }
                _ => return Err("edit operation: add ID X Y COLOR | remove ID | link ID REQUIRED | unlink ID REQUIRED".into()),
            }
            save(output, &l)?;
        }
        _ => return Err("usage: thread-tools validate FILE | solve FILE | generate IMAGE OUTPUT SIZE [COLORS LAYERS] | analyze FILE BUDGET | edit INPUT OUTPUT OP ...".into()),
    }
    Ok(())
}
fn main() {
    if let Err(e) = run(&env::args().skip(1).collect::<Vec<_>>()) {
        eprintln!("{e}");
        process::exit(1);
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn generated_image_validates_and_solves() {
        let path = env::temp_dir().join(format!("threadbloom-test-{}.png", process::id()));
        let mut image = image::RgbImage::new(8, 8);
        for (x, _, pixel) in image.enumerate_pixels_mut() {
            *pixel = if x < 4 {
                image::Rgb([240, 32, 32])
            } else {
                image::Rgb([32, 32, 240])
            };
        }
        image.save(&path).unwrap();
        let level = generate(path.to_str().unwrap(), 8, 6, 8).unwrap();
        let flat = generate(path.to_str().unwrap(), 8, 2, 1).unwrap();
        assert!(flat.stitches.iter().all(|s| s.requires.is_empty()));
        assert!(level.stitches.iter().any(|s| !s.requires.is_empty()));
        image.put_pixel(0, 0, image::Rgb([32, 240, 32]));
        image.save(&path).unwrap();
        let uneven = generate(path.to_str().unwrap(), 8, 3, 3).unwrap();
        let mut state = thread_core::State::new(&uneven);
        for i in solve(&uneven, 1000).unwrap() {
            state.take(&uneven, i).unwrap();
        }
        assert!(state.won() && state.slots.iter().all(Option::is_none));
        fs::remove_file(path).unwrap();
        level.validate().unwrap();
        assert_eq!(solve(&level, 1000).unwrap().len(), 8);
    }
}
