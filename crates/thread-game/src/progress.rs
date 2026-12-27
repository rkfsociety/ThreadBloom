use serde::{Deserialize, Serialize};
use std::path::PathBuf;
use thread_core::LEVEL_COUNT;

#[derive(Clone, Serialize, Deserialize)]
#[serde(default)]
pub struct Progress {
    pub current: usize,
    pub unlocked: usize,
    pub russian: bool,
    pub tutorial_done: bool,
}
impl Progress {
    pub fn complete(&mut self) {
        self.unlocked = self.unlocked.max((self.current + 2).min(LEVEL_COUNT));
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
            russian: true,
            tutorial_done: false,
        }
    }
}
pub fn load(directory: &Option<PathBuf>) -> Progress {
    let json = directory
        .as_ref()
        .and_then(|p| std::fs::read_to_string(p.join("progress.json")).ok());
    let mut progress: Progress = json
        .and_then(|s| serde_json::from_str(&s).ok())
        .unwrap_or_default();
    progress.unlocked = progress.unlocked.clamp(1, LEVEL_COUNT);
    progress.current = progress.current.min(progress.unlocked - 1);
    progress
}
pub fn save(directory: &Option<PathBuf>, progress: &Progress) {
    let Ok(json) = serde_json::to_string(progress) else {
        return;
    };
    if let Some(path) = directory {
        if std::fs::create_dir_all(path).is_ok() {
            if let Err(e) = std::fs::write(path.join("progress.json"), json) {
                eprintln!("Could not save progress: {e}");
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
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
                tutorial_done: true,
            },
        );
        let saved = load(&path);
        assert_eq!(saved.current, 1);
        assert!(!saved.russian && saved.tutorial_done);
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
}
