use serde::{Deserialize, Serialize};
use std::collections::{BTreeMap, BTreeSet};
use std::path::PathBuf;
use thread_core::{Level, State, LEVEL_COUNT};

#[derive(Clone, Copy, Serialize, Deserialize, Debug, PartialEq, Eq)]
pub enum Action {
    Tap(usize),
    Wind(usize, usize),
}

/// The stored preference is independent of the currently resolved UI language.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Language {
    #[default]
    System,
    Russian,
    English,
}
impl Language {
    pub fn russian(self, system: Option<&str>) -> bool {
        match self {
            Self::System => system.is_some_and(|tag| {
                tag.split(['-', '_'])
                    .next()
                    .is_some_and(|lang| lang.eq_ignore_ascii_case("ru"))
            }),
            Self::Russian => true,
            Self::English => false,
        }
    }
}

#[derive(Clone, Serialize, Deserialize)]
#[serde(default)]
pub struct Progress {
    pub current: usize,
    pub unlocked: usize,
    pub russian: bool,
    pub language: Language,
    pub tutorial_done: bool,
    /// Settled rack taps in the current campaign level.
    pub moves: Vec<usize>,
    /// Unfinished or completed runs in other campaign levels.
    pub saved_moves: BTreeMap<usize, Vec<usize>>,
    pub completed: BTreeSet<usize>,
    /// Existing runs keep their original level layouts across content revisions.
    pub legacy_levels: BTreeSet<usize>,
    /// Started runs from the preceding campaign revision.
    pub revision_one: BTreeSet<usize>,
    pub revision_two: BTreeSet<usize>,
    pub revision_three: BTreeSet<usize>,
    pub revision_four: BTreeSet<usize>,
    pub layout_revision: u32,
    /// Ordered input and completed winding events for concurrent runs.
    pub actions: Option<Vec<Action>>,
    pub saved_actions: BTreeMap<usize, Vec<Action>>,
}
impl Progress {
    pub fn level_revision(&self, index: usize) -> u8 {
        if self.legacy_levels.contains(&index) {
            0
        } else if self.revision_one.contains(&index) {
            1
        } else if self.revision_two.contains(&index) {
            2
        } else if self.revision_three.contains(&index) {
            3
        } else if self.revision_four.contains(&index) {
            4
        } else {
            5
        }
    }
    pub fn level(&self, index: usize) -> Level {
        match self.level_revision(index) {
            0 => thread_core::legacy_builtin_level(index),
            1 => thread_core::revision_one_level(index),
            2 => thread_core::revision_two_level(index),
            3 => thread_core::revision_three_level(index),
            4 => thread_core::revision_four_level(index),
            _ => thread_core::builtin_level(index),
        }
    }
    pub fn complete(&mut self) {
        self.completed.insert(self.current);
        self.unlocked = self.unlocked.max((self.current + 2).min(LEVEL_COUNT));
    }
    pub fn current_unfinished(&self) -> Option<usize> {
        (0..LEVEL_COUNT).find(|i| !self.completed.contains(i))
    }
    pub fn next_level(&self) -> Option<usize> {
        let next = self.current + 1;
        (next < self.unlocked && next < LEVEL_COUNT).then_some(next)
    }
}
impl Default for Progress {
    fn default() -> Self {
        Self {
            current: 0,
            unlocked: 1,
            russian: false,
            language: Language::System,
            tutorial_done: false,
            moves: Vec::new(),
            saved_moves: BTreeMap::new(),
            completed: BTreeSet::new(),
            legacy_levels: BTreeSet::new(),
            revision_one: BTreeSet::new(),
            revision_two: BTreeSet::new(),
            revision_three: BTreeSet::new(),
            revision_four: BTreeSet::new(),
            layout_revision: 5,
            actions: None,
            saved_actions: BTreeMap::new(),
        }
    }
}

pub fn replay_actions(level: &Level, actions: &[Action]) -> Option<(State, Vec<State>)> {
    let mut state = State::new(level);
    let mut history = Vec::new();
    for &action in actions {
        match action {
            Action::Tap(i) => {
                let before = state.clone();
                state.activate(level, i).ok()?;
                history.push(before);
            }
            Action::Wind(i, slot) if state.wind_at(level, i, slot) => {}
            Action::Wind(..) => return None,
        }
    }
    Some((state, history))
}

/// Convert an older settled tap history without changing its winding order.
pub fn actions_from_moves(level: &Level, moves: &[usize]) -> Option<Vec<Action>> {
    let mut state = State::new(level);
    let mut actions = Vec::new();
    for &i in moves {
        state.activate(level, i).ok()?;
        actions.push(Action::Tap(i));
        loop {
            let targets = if level.scan_winding {
                state.winding_targets(level, |_| true)
            } else {
                state.legacy_winding_targets(level)
            };
            if targets.is_empty() {
                break;
            }
            for (i, slot) in targets {
                if !state.wind_at(level, i, slot) {
                    return None;
                }
                actions.push(Action::Wind(i, slot));
            }
        }
    }
    Some(actions)
}

pub fn restore(level: &Level, progress: &mut Progress) -> (State, Vec<State>) {
    if let Some(actions) = progress.actions.take() {
        if let Some(result) = replay_actions(level, &actions) {
            progress.actions = Some(actions);
            return result;
        }
    }
    if let Some(actions) = actions_from_moves(level, &progress.moves) {
        let result = replay_actions(level, &actions).unwrap();
        progress.actions = Some(actions);
        result
    } else {
        progress.moves.clear();
        progress.actions = Some(Vec::new());
        (State::new(level), Vec::new())
    }
}
#[cfg(test)]
pub fn replay(level: &Level, moves: &[usize]) -> Option<(State, Vec<State>)> {
    let mut state = State::new(level);
    let mut history = Vec::new();
    for &i in moves {
        let before = state.clone();
        state.take(level, i).ok()?;
        history.push(before);
    }
    Some((state, history))
}
pub fn load(directory: &Option<PathBuf>) -> Progress {
    let json = directory
        .as_ref()
        .and_then(|p| std::fs::read_to_string(p.join("progress.json")).ok());
    let old_layout = json
        .as_ref()
        .and_then(|s| serde_json::from_str::<serde_json::Value>(s).ok())
        .is_some_and(|v| v.get("layout_revision").is_none());
    let legacy = json
        .as_ref()
        .and_then(|s| serde_json::from_str::<serde_json::Value>(s).ok())
        .is_some_and(|v| v.get("completed").is_none());
    // Older versions stored only a bool; an explicit preference cannot be
    // distinguished from their former default. Preserve it on upgrade.
    let old_language = json
        .as_ref()
        .and_then(|s| serde_json::from_str::<serde_json::Value>(s).ok())
        .filter(|v| v.get("language").is_none())
        .and_then(|v| v.get("russian").and_then(serde_json::Value::as_bool));
    let mut progress: Progress = json
        .and_then(|s| serde_json::from_str(&s).ok())
        .unwrap_or_default();
    if let Some(russian) = old_language {
        progress.language = if russian {
            Language::Russian
        } else {
            Language::English
        };
    }
    if old_layout {
        if !progress.moves.is_empty() {
            progress.legacy_levels.insert(progress.current);
        }
        progress.legacy_levels.extend(
            progress
                .saved_moves
                .iter()
                .filter_map(|(&index, moves)| (!moves.is_empty()).then_some(index)),
        );
    } else if progress.layout_revision == 1 {
        if !progress.moves.is_empty() && !progress.legacy_levels.contains(&progress.current) {
            progress.revision_one.insert(progress.current);
        }
        progress
            .revision_one
            .extend(progress.saved_moves.iter().filter_map(|(&i, moves)| {
                (!moves.is_empty() && !progress.legacy_levels.contains(&i)).then_some(i)
            }));
    } else if progress.layout_revision == 2 {
        let current = progress.current;
        if !progress.moves.is_empty()
            && thread_core::has_revision_two_layout(current)
            && !progress.legacy_levels.contains(&current)
            && !progress.revision_one.contains(&current)
        {
            progress.revision_two.insert(current);
        }
        progress
            .revision_two
            .extend(progress.saved_moves.iter().filter_map(|(&i, moves)| {
                (!moves.is_empty()
                    && thread_core::has_revision_two_layout(i)
                    && !progress.legacy_levels.contains(&i)
                    && !progress.revision_one.contains(&i))
                .then_some(i)
            }));
    }
    if !old_layout && progress.layout_revision == 3 {
        if !progress.moves.is_empty()
            && !progress.legacy_levels.contains(&progress.current)
            && !progress.revision_one.contains(&progress.current)
            && !progress.revision_two.contains(&progress.current)
        {
            progress.revision_three.insert(progress.current);
        }
        progress
            .revision_three
            .extend(progress.saved_moves.iter().filter_map(|(&i, moves)| {
                (!moves.is_empty()
                    && !progress.legacy_levels.contains(&i)
                    && !progress.revision_one.contains(&i)
                    && !progress.revision_two.contains(&i))
                .then_some(i)
            }));
    }
    if !old_layout && progress.layout_revision == 4 {
        if !progress.moves.is_empty() && progress.level_revision(progress.current) == 5 {
            progress.revision_four.insert(progress.current);
        }
        let started: Vec<_> = progress
            .saved_moves
            .iter()
            .filter_map(|(&i, moves)| {
                (!moves.is_empty() && progress.level_revision(i) == 5).then_some(i)
            })
            .collect();
        progress.revision_four.extend(started);
    }
    progress.layout_revision = 5;
    progress.unlocked = progress.unlocked.clamp(1, LEVEL_COUNT);
    progress.current = progress.current.min(progress.unlocked - 1);
    if legacy {
        progress
            .completed
            .extend(0..progress.unlocked.saturating_sub(1));
    }
    progress
}
pub fn save(directory: &Option<PathBuf>, progress: &Progress) {
    let Ok(json) = serde_json::to_string(progress) else {
        return;
    };
    if let Some(path) = directory {
        if std::fs::create_dir_all(path).is_ok() {
            let temporary = path.join("progress.tmp");
            let result = std::fs::write(&temporary, json)
                .and_then(|()| std::fs::rename(temporary, path.join("progress.json")));
            if let Err(e) = result {
                eprintln!("Could not save progress: {e}");
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn language_resolution_and_upgrade() {
        assert_eq!(Progress::default().language, Language::System);
        assert!(Language::System.russian(Some("ru-RU")));
        assert!(Language::System.russian(Some("ru")));
        assert!(!Language::System.russian(Some("cs-CZ")));
        assert!(!Language::System.russian(None));
        assert!(Language::Russian.russian(Some("en")));
        assert!(!Language::English.russian(Some("ru")));
        let dir = std::env::temp_dir().join(format!("threadbloom-lang-{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        let path = Some(dir.clone());
        std::fs::write(dir.join("progress.json"), r#"{"russian":true}"#).unwrap();
        assert_eq!(load(&path).language, Language::Russian);
        std::fs::write(dir.join("progress.json"), r#"{"russian":false}"#).unwrap();
        assert_eq!(load(&path).language, Language::English);
        let mut p = load(&path);
        p.language = Language::System;
        save(&path, &p);
        assert_eq!(load(&path).language, Language::System);
        std::fs::remove_dir_all(dir).unwrap();
    }
    #[test]
    fn progress_map_chooses_only_first_unfinished_level() {
        let mut p = Progress::default();
        assert_eq!(p.current_unfinished(), Some(0));
        p.completed.extend([0, 2]);
        assert_eq!(p.current_unfinished(), Some(1));
        p.completed.extend(0..LEVEL_COUNT);
        assert_eq!(p.current_unfinished(), None);
    }

    #[test]
    fn completion_unlocks_one_level_and_finishes_at_menu() {
        let mut p = Progress::default();
        for i in 0..LEVEL_COUNT {
            assert_eq!(p.current, i);
            assert_eq!(p.next_level(), None);
            p.complete();
            p.complete();
            if i + 1 < LEVEL_COUNT {
                p.current = p.next_level().unwrap();
            }
        }
        assert_eq!(p.next_level(), None);
        assert_eq!(p.unlocked, LEVEL_COUNT);
        p.current = 0;
        p.complete();
        assert_eq!(p.unlocked, LEVEL_COUNT);
    }
    #[test]
    fn revision_three_runs_keep_their_art_and_scheduler() {
        let dir = std::env::temp_dir().join(format!("threadbloom-v3-{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        let old = Progress {
            layout_revision: 3,
            moves: vec![0],
            ..Default::default()
        };
        save(&Some(dir.clone()), &old);
        let mut migrated = load(&Some(dir.clone()));
        assert!(migrated.revision_three.contains(&0));
        let level = migrated.level(0);
        assert!(!level.scan_winding);
        assert_ne!(level.palette, thread_core::builtin_level(0).palette);
        let (state, _) = restore(&level, &mut migrated);
        assert_eq!(state.taken.iter().filter(|&&v| v).count(), 1);
        std::fs::remove_dir_all(dir).unwrap();
    }

    #[test]
    fn progress_round_trip_and_old_save() {
        let nonce = std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .unwrap()
            .as_nanos();
        let dir = std::env::temp_dir().join(format!("threadbloom-progress-{nonce}"));
        std::fs::create_dir(&dir).unwrap();
        let path = Some(dir.clone());
        save(
            &path,
            &Progress {
                current: 1,
                unlocked: 2,
                russian: false,
                language: Language::English,
                tutorial_done: true,
                moves: vec![0, 1],
                saved_moves: BTreeMap::new(),
                completed: BTreeSet::new(),
                legacy_levels: BTreeSet::new(),
                revision_one: BTreeSet::new(),
                revision_two: BTreeSet::new(),
                revision_three: BTreeSet::new(),
                revision_four: BTreeSet::new(),
                layout_revision: 1,
                actions: None,
                saved_actions: BTreeMap::new(),
            },
        );
        let saved = load(&path);
        assert_eq!(saved.current, 1);
        assert!(!saved.russian && saved.tutorial_done);
        assert_eq!(saved.moves, vec![0, 1]);
        std::fs::write(dir.join("progress.json"), r#"{"current":99,"unlocked":0}"#).unwrap();
        let old = load(&path);
        assert_eq!(old.current, 0);
        assert_eq!(old.unlocked, 1);
        assert!(!old.tutorial_done);
        std::fs::write(dir.join("progress.json"), "invalid json").unwrap();
        assert_eq!(load(&path).unlocked, 1);
        std::fs::remove_file(dir.join("progress.json")).unwrap();
        std::fs::remove_dir(dir).unwrap();
    }

    #[test]
    fn old_runs_keep_their_original_layout_after_upgrade() {
        let nonce = std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .unwrap()
            .as_nanos();
        let dir = std::env::temp_dir().join(format!("threadbloom-legacy-{nonce}"));
        std::fs::create_dir(&dir).unwrap();
        let legacy = thread_core::legacy_builtin_level(4);
        let path = thread_core::solve(&legacy, 100_000).unwrap();
        let other = thread_core::legacy_builtin_level(9);
        let other_path = thread_core::solve(&other, 100_000).unwrap();
        let json = serde_json::json!({"current":4,"unlocked":10,"moves":&path[..20],
            "saved_moves":{"9":&other_path[..20]}});
        std::fs::write(dir.join("progress.json"), json.to_string()).unwrap();
        let location = Some(dir.clone());
        let progress = load(&location);
        assert_eq!(progress.legacy_levels, BTreeSet::from([4, 9]));
        assert!(replay(&progress.level(4), &progress.moves).is_some());
        assert!(replay(&progress.level(9), &progress.saved_moves[&9]).is_some());
        assert_eq!(progress.level(4).rack, legacy.rack);
        assert_ne!(thread_core::builtin_level(4).rack, legacy.rack);
        save(&location, &progress);
        let reloaded = load(&location);
        assert_eq!(reloaded.legacy_levels, progress.legacy_levels);
        assert!(replay(&reloaded.level(4), &reloaded.moves).is_some());
        assert_eq!(reloaded.level(5).rack, thread_core::builtin_level(5).rack);
        std::fs::remove_dir_all(dir).unwrap();
    }

    #[test]
    fn dense_revision_preserves_in_flight_v2_actions() {
        let nonce = std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .unwrap()
            .as_nanos();
        let dir = std::env::temp_dir().join(format!("threadbloom-v2-{nonce}"));
        std::fs::create_dir(&dir).unwrap();
        let old = thread_core::revision_two_level(4);
        let mut state = State::new(&old);
        state.activate(&old, 0).unwrap();
        let (i, slot) = state.wind(&old).unwrap();
        let actions = vec![Action::Tap(0), Action::Wind(i, slot)];
        let json = serde_json::json!({"current":4,"unlocked":5,"layout_revision":2,
            "moves":[0],"actions":actions,"saved_moves":{"5":[0]}});
        std::fs::write(dir.join("progress.json"), json.to_string()).unwrap();
        let progress = load(&Some(dir.clone()));
        assert_eq!(progress.revision_two, BTreeSet::from([4, 5]));
        assert_eq!(progress.level(4).stitches.len(), 4096);
        assert_eq!(thread_core::builtin_level(4).stitches.len(), 16384);
        let (restored, _) =
            replay_actions(&progress.level(4), progress.actions.as_ref().unwrap()).unwrap();
        assert_eq!(restored, state);
        std::fs::remove_dir_all(dir).unwrap();
    }

    #[test]
    fn replay_rejects_invalid_moves_and_restores_history() {
        let level = thread_core::builtin_level(0);
        let (state, history) = replay(&level, &[0, 1, 8]).unwrap();
        assert_eq!(history.len(), 3);
        assert!(state.taken[8]);
        assert!(replay(&level, &[63, 63]).is_none());
        assert!(replay(&level, &[usize::MAX]).is_none());
    }
}
