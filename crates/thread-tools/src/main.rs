use std::{env, fs, process};
#[cfg(test)]
use thread_core::solve;
use thread_core::{
    analyze_alternatives, analyze_path, solve_detailed, Level, SearchStatus, Stitch,
};
mod dense;
mod difficulty;
mod original;
mod rack;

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
    // A playable rack needs at least 64 individual threads.
    let size = size.max(8);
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
    // Use the physical bottom-up order as a constructive solution.
    // A layer boundary adds a horizontal prerequisite in the row below.
    for s in &mut stitches {
        let y = s.id / size;
        if y + 1 < size && y * layers / size != (y + 1) * layers / size {
            s.requires.push((y + 1) * size + (s.id % size + 1) % size);
        }
    }
    let rack = stitches
        .chunks_exact(size as usize)
        .rev()
        .flatten()
        .map(|s| s.color)
        .collect();
    let mut level = Level {
        name: "Image level".into(),
        slots: 5,
        spool_capacity: None,
        queues: vec![],
        theme: String::new(),
        difficulty: String::new(),
        parallel_winding: false,
        scan_winding: true,
        legacy_order: false,
        witness: vec![],
        columns: size as usize,
        cell_size: 1. / size as f32,
        rack,
        palette,
        stitches,
        obstacles: vec![],
    };
    rack::construct(&mut level, 0x9843a17, 2.5, |candidate, metrics| {
        metrics.waiting_steps > 0
            && (metrics.immediate_dead_ends > 0 || metrics.pressure_steps > 0)
            && rack::diverse(candidate)
    })?;
    Ok(level)
}
fn run(args: &[String]) -> Result<(), String> {
    match args {
        [cmd, count] if cmd == "stress" => {
            let count = number(count)?;
            if !(1..=1000).contains(&count) {
                return Err("stress count must be 1..1000".into());
            }
            let designs = ["harbor", "lantern", "koi", "garden", "moonrise", "mushroom", "sailfish", "orchid"];
            for seed in 1..=count {
                let level = original::generate_with_seed(designs[(seed as usize - 1) % designs.len()], seed).map_err(|error| format!("seed {seed}: {error}"))?;
                level.validate()?;
                let path = solve_detailed(&level, 100_000)?.path.ok_or("uncertified generated level")?;
                let metrics = analyze_path(&level, &path)?;
                if metrics.waiting_steps == 0 || metrics.immediate_dead_ends == 0 || !rack::diverse(&level) {
                    return Err(format!("quality filter failed for seed {seed}"));
                }
                let mut state = thread_core::State::new(&level);
                for index in path {
                    state.take(&level, index)?;
                }
                if !state.won() {
                    return Err(format!("replay failed for seed {seed}"));
                }
            }
            println!("{count} generated levels validated, solved and replayed");
        }
        [cmd, design, output] if cmd == "original" => {
            save(output, &original::generate(design)?)?;
        }
        [cmd, design, output, seed] if cmd == "original" => {
            save(output, &original::generate_with_seed(design, number(seed)?)?)?;
        }
        [cmd, file] if cmd == "validate" => { read_level(file)?; println!("Valid"); }
        [cmd, file] if cmd == "solve" => {
            let l = read_level(file)?;
            let path = solve_detailed(&l, 100_000)?.path.ok_or("no solution found within search budget")?;
            println!("{}", serde_json::to_string(&path).unwrap());
        }
        [cmd, file] if cmd == "profile" => {
            let level = read_level(file)?;
            let path = solve_detailed(&level, 100_000)?.path.ok_or("no verified solution")?;
            let metrics = thread_core::trace_path(&level, &path)?;
            println!("{}", serde_json::json!({"name":level.name,"difficulty":level.difficulty,
                "threads":level.stitches.len(),"slots":level.slots,"metrics":metrics}));
        }
        [cmd, file, budget] if cmd == "analyze" => {
            let level = read_level(file)?;
            let budget = number(budget)? as usize;
            let report = solve_detailed(&level, budget)?;
            let status = match report.status {
                SearchStatus::Solved => "solved",
                SearchStatus::Unsolvable => "unsolvable",
                SearchStatus::BudgetExceeded => "budget_exceeded",
            };
            let metrics = report.path.as_ref().map(|path| analyze_path(&level, path)).transpose()?;
            let metrics = metrics.map(|m| serde_json::json!({"decisions":m.decisions,"legal_moves":m.legal_moves,"forced_decisions":m.forced_decisions,"immediate_dead_ends":m.immediate_dead_ends,"pressure_steps":m.pressure_steps,"waiting_steps":m.waiting_steps}));
            let alternatives = report.path.as_ref().map(|path| analyze_alternatives(&level, path, budget)).transpose()?;
            let assessment = report.path.as_ref().map(|path| difficulty::assess(&level, path, alternatives.as_ref())).transpose()?;
            let alternatives = alternatives.map(|m| serde_json::json!({"winning":m.winning,"dead_ends":m.dead_ends,"unexplored":m.unexplored,"risky_decisions":m.risky_decisions,"forced_planning_decisions":m.forced_planning_decisions,"unresolved_decisions":m.unresolved_decisions,"expanded":m.expanded}));
            println!("{}", serde_json::json!({"status":status,"expanded":report.expanded,"rack_indices":report.path,"path_metrics":metrics,"alternatives":alternatives,"difficulty":assessment}));
        }
        [cmd, input, output, size] if cmd == "generate" => {
            let size = number(size)?;
            save(output, &generate(input, size, 6, size)?)?;
        }
        [cmd, input, output, side, colors, capacity, slots, theme, difficulty] if cmd == "author" => {
            let level = dense::author(input, number(side)?, number(colors)? as usize,
                number(capacity)?, number(slots)? as usize, theme, difficulty)?;
            if solve_detailed(&level, 1000)?.path.is_none() {
                return Err("authored level has no verified solution".into());
            }
            save(output, &level)?;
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
        _ => return Err("usage: thread-tools validate FILE | solve FILE | original DESIGN OUTPUT [SEED] | generate IMAGE OUTPUT SIZE [COLORS LAYERS] | analyze FILE BUDGET | edit INPUT OUTPUT OP ...".into()),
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
        // With no dependencies, both colors are always exposed; reject this
        // intentionally trivial image instead of certifying it as a puzzle.
        assert!(generate(path.to_str().unwrap(), 8, 2, 1).is_err());
        assert!(level.stitches.iter().any(|s| !s.requires.is_empty()));
        image.put_pixel(0, 0, image::Rgb([32, 240, 32]));
        image.save(&path).unwrap();
        let dense = dense::author(path.to_str().unwrap(), 48, 2, 32, 5, "meadow", "easy").unwrap();
        assert_eq!(dense.stitches.len(), 2304);
        assert!(solve(&dense, 1000).is_some());
        let large = dense::author(path.to_str().unwrap(), 128, 2, 128, 5, "dawn", "hard").unwrap();
        assert_eq!(large.stitches.len(), 16384);
        assert!(solve(&large, 1000).is_some());
        assert!(generate(path.to_str().unwrap(), 8, 3, 3).is_err());
        let uneven = generate(path.to_str().unwrap(), 8, 3, 8).unwrap();
        let mut state = thread_core::State::new(&uneven);
        for i in solve(&uneven, 1000).unwrap() {
            state.take(&uneven, i).unwrap();
        }
        assert!(state.won() && state.slots.iter().all(Option::is_none));
        fs::remove_file(path).unwrap();
        level.validate().unwrap();
        assert_eq!(solve(&level, 1000).unwrap().len(), 64);
    }
}
