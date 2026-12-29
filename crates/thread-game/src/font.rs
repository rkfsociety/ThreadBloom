//! Metrics for the antialiased Noto Sans/Serif Bold UI atlas.
include!("font_metrics.rs");

pub const WIDTH: u32 = 1280;
pub const HEIGHT: u32 = 2112;
pub const SERIF_OFFSET: usize = 2048;
pub const ATLAS: &[u8] = include_bytes!("../../../assets/fonts/ui-atlas.bin");

pub fn index(ch: char) -> usize {
    CHARS.chars().position(|c| c == ch).unwrap_or(0)
}

pub fn advance(ch: char) -> f32 {
    ADVANCES[index(ch)] as f32 / 64.
}

pub fn serif_index(ch: char) -> usize {
    SERIF_OFFSET + index(ch)
}

pub fn serif_advance(ch: char) -> f32 {
    SERIF_ADVANCES[index(ch)] as f32 / 64.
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
            assert_ne!(serif_advance(ch), 0.);
            assert_eq!(CHARS.chars().nth(index(ch)), Some(ch));
        }
    }
}
