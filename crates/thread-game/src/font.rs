//! Metrics for the antialiased Noto Sans UI atlas.
include!("font_metrics.rs");

pub const WIDTH: u32 = 1280;
pub const HEIGHT: u32 = 1056;
pub const ATLAS: &[u8] = include_bytes!("../../../assets/fonts/ui-atlas.bin");

pub fn index(ch: char) -> usize {
    CHARS.chars().position(|c| c == ch).unwrap_or(0)
}

pub fn advance(ch: char) -> f32 {
    ADVANCES[index(ch)] as f32 / 64.
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn atlas_covers_ui_languages() {
        assert_eq!(ATLAS.len(), (WIDTH * HEIGHT) as usize);
        assert_eq!(CHARS.chars().count(), ADVANCES.len());
        for ch in "ThreadBloomПродолжитьУровниНастройкиЁё".chars() {
            assert_ne!(advance(ch), 0.);
            assert_eq!(CHARS.chars().nth(index(ch)), Some(ch));
        }
    }
}
