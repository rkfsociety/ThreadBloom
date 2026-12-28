//! Downsample an immutable saved picture for the campaign picker.
use thread_core::Level;
const SIZE: usize = 48;

pub fn colors(level: &Level) -> Vec<u32> {
    let side = level.side();
    let mut source = vec![0xF5EFE7; side * side];
    let mut sums = vec![[0u32; 4]; SIZE * SIZE];
    let index = |v: f32, size: usize| ((v * size as f32) as usize).min(size - 1);
    for stitch in &level.stitches {
        let c = level.palette[stitch.color as usize];
        let [x, y] = stitch.position;
        source[index(y, side) * side + index(x, side)] = c;
        let row = &mut sums[index(y, SIZE) * SIZE + index(x, SIZE)];
        for (k, shift) in [16, 8, 0].into_iter().enumerate() {
            row[k] += (c >> shift) & 255;
        }
        row[3] += 1;
    }
    sums.iter()
        .enumerate()
        .map(|(i, row)| {
            if let Some(count) = std::num::NonZeroU32::new(row[3]) {
                let count = count.get();
                ((row[0] / count) << 16) | ((row[1] / count) << 8) | (row[2] / count)
            } else {
                let x = index((i % SIZE) as f32 / SIZE as f32 + 0.5 / SIZE as f32, side);
                let y = index((i / SIZE) as f32 / SIZE as f32 + 0.5 / SIZE as f32, side);
                source[y * side + x]
            }
        })
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn current_and_legacy_thumbnails_come_from_their_actual_pictures() {
        let current = thread_core::builtin_level(3);
        let old = thread_core::revision_three_level(3);
        let a = colors(&current);
        let b = colors(&old);
        assert_eq!(a.len(), SIZE * SIZE);
        assert_eq!(b.len(), SIZE * SIZE);
        assert_ne!(a, b);
        let bundled: serde_json::Value =
            serde_json::from_str(include_str!("../../../assets/level-previews.json")).unwrap();
        for i in 0..thread_core::LEVEL_COUNT {
            let generated = colors(&thread_core::builtin_level(i));
            let stored: Vec<u32> = serde_json::from_value(bundled[i]["colors"].clone()).unwrap();
            assert_eq!(generated, stored, "preview {i}");
        }
    }
}
