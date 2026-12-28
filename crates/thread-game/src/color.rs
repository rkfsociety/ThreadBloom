// Approximate sRGB to linear for the existing mobile material pipeline.
pub(crate) fn rgb(c: u32) -> [f32; 4] {
    let channel = |value: u32| {
        let v = (value & 255) as f32 / 255.;
        v * v
    };
    [channel(c >> 16), channel(c >> 8), channel(c), 1.]
}

/// Presentation-only chroma adjustment; never mutate palette IDs or layouts.
pub(crate) fn art_rgb(c: u32) -> [f32; 4] {
    // Dye swatches shared by the introductory embroidery, flanges and live yarn.
    match c {
        0xf9c5ca => return rgb(0xff80a6),
        0xe49dae => return rgb(0xff3878),
        0xd17490 => return rgb(0xe90956),
        0x985b71 => return rgb(0x9d0737),
        0x739585 => return rgb(0x668909),
        0xb3caa8 => return rgb(0xacc535),
        0xf8cd7d => return rgb(0xffbf09),
        _ => {}
    }
    let r = ((c >> 16) & 255) as f32 / 255.;
    let g = ((c >> 8) & 255) as f32 / 255.;
    let b = (c & 255) as f32 / 255.;
    if r == g && g == b {
        return rgb(c);
    }
    let luma = 0.2126 * r + 0.7152 * g + 0.0722 * b;
    let channel = |v: f32| {
        let v = (luma + (v - luma) * 1.46).clamp(0., 1.);
        v * v
    };
    [channel(r), channel(g), channel(b), 1.]
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn rgb_applies_gamma_and_opaque_alpha() {
        assert_eq!(rgb(0x00_00_00), [0., 0., 0., 1.]);
        assert_eq!(rgb(0xFF_FF_FF), [1., 1., 1., 1.]);
        let v = 128. / 255.;
        assert_eq!(rgb(0x80_80_80), [v * v, v * v, v * v, 1.]);
    }
    #[test]
    fn chroma_preserves_neutrals_and_increases_color_separation() {
        assert_eq!(art_rgb(0x808080), rgb(0x808080));
        let c = 0xb98caa;
        let old = rgb(c);
        let new = art_rgb(c);
        assert!(new[0] - new[1] > old[0] - old[1]);
        assert_eq!(new[3], 1.);
    }
}
