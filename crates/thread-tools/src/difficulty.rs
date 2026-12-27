//! Heuristic, path-specific content signals; not a playtest-based rating.
use thread_core::{analyze_path, AlternativeMetrics, Level, PathMetrics};

fn score(metrics: &PathMetrics, alternatives: Option<&AlternativeMetrics>) -> u32 {
    let n = metrics.decisions.max(1);
    let choices = metrics.legal_moves.max(n);
    let alternative_count = alternatives
        .map_or(0, |a| a.winning + a.dead_ends + a.unexplored)
        .max(1);
    let dead = alternatives.map_or(0, |a| a.dead_ends);
    let forced_planning = alternatives.map_or(0, |a| a.forced_planning_decisions);
    // Integer arithmetic makes generated reports reproducible across platforms.
    let score = 10
        + 20 * metrics.forced_decisions / n
        + 25 * metrics.waiting_steps / n
        + 40 * metrics.pressure_steps / n
        + 10 * n / choices
        + 20 * dead / alternative_count
        + 20 * forced_planning / n;
    score.min(100) as u32
}

pub fn assess(
    level: &Level,
    path: &[usize],
    alternatives: Option<&AlternativeMetrics>,
) -> Result<serde_json::Value, String> {
    let metrics = analyze_path(level, path)?;
    let value = score(&metrics, alternatives);
    let class = match value {
        0..=15 => "easy",
        16..=23 => "moderate",
        _ => "hard",
    };
    let transitions = level
        .rack
        .windows(2)
        .filter(|pair| pair[0] != pair[1])
        .count();
    let distinct = level
        .rack
        .iter()
        .copied()
        .collect::<std::collections::HashSet<_>>()
        .len();
    Ok(serde_json::json!({
        "class": class,
        "score": value,
        "basis": "heuristic_solution_path",
        "trivial_path": metrics.waiting_steps == 0 && metrics.pressure_steps == 0 && metrics.immediate_dead_ends == 0,
        "rack_color_transitions": transitions,
        "rack_colors": distinct,
        "alternatives_incomplete": alternatives.is_none_or(|a| a.unexplored > 0),
    }))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn campaign_estimates_progress_without_decreasing() {
        let mut previous = 0;
        for index in 4..thread_core::LEVEL_COUNT {
            let level = thread_core::revision_two_level(index);
            let path = thread_core::solve(&level, 100_000).unwrap();
            let path_metrics = analyze_path(&level, &path).unwrap();
            let alternatives = thread_core::analyze_alternatives(&level, &path, 1000).unwrap();
            let current = score(&path_metrics, Some(&alternatives));
            assert!(
                current >= previous,
                "level {index}: {current} after {previous}"
            );
            previous = current;
        }
    }

    #[test]
    fn score_reflects_pressure_planning_and_proven_dead_ends() {
        let mut metrics = PathMetrics {
            decisions: 10,
            legal_moves: 50,
            forced_decisions: 0,
            immediate_dead_ends: 0,
            pressure_steps: 0,
            waiting_steps: 0,
        };
        let easy = score(&metrics, None);
        metrics.waiting_steps = 4;
        metrics.pressure_steps = 3;
        let pressured = score(&metrics, None);
        assert!(pressured > easy);
        let alternatives = AlternativeMetrics {
            winning: 1,
            dead_ends: 1,
            unexplored: 5,
            risky_decisions: 1,
            forced_planning_decisions: 0,
            unresolved_decisions: 1,
            expanded: 20,
        };
        assert!(score(&metrics, Some(&alternatives)) > pressured);
        let unknown = AlternativeMetrics {
            winning: 0,
            dead_ends: 0,
            unexplored: 10,
            risky_decisions: 0,
            forced_planning_decisions: 0,
            unresolved_decisions: 1,
            expanded: 0,
        };
        assert_eq!(score(&metrics, Some(&unknown)), pressured);
    }
}
