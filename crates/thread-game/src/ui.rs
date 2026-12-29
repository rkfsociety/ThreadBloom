//! Original procedural artwork. See assets/ui/README.md for replacement specs.
use crate::{font, play};
use thread_core::LEVEL_COUNT;
#[repr(C)]
#[derive(Clone, Copy)]
#[cfg_attr(target_os = "android", derive(bytemuck::Pod, bytemuck::Zeroable))]
pub(crate) struct Instance {
    pub(crate) position: [f32; 2],
    pub(crate) color: [f32; 4],
    pub(crate) shape: [f32; 4],
}
type Tint = [f32; 4];
const VELVET: Tint = [0.19, 0.019, 0.038, 1.];
pub(crate) const LINEN: Tint = [0.92, 0.74, 0.5, 1.];
pub(crate) const WALNUT: Tint = [0.32, 0.103, 0.036, 1.];
const ROSE: Tint = [0.55, 0.035, 0.064, 1.];
const TEAL: Tint = [0.007, 0.1, 0.078, 1.];
const GOLD: Tint = [0.9, 0.62, 0.24, 1.];
const INK: Tint = [0.085, 0.017, 0.009, 1.];

pub(crate) fn patch(
    out: &mut Vec<Instance>,
    position: [f32; 2],
    half: [f32; 2],
    color: Tint,
    kind: f32,
) {
    out.push(Instance {
        position,
        color,
        shape: [kind, half[0], half[1], 0.],
    });
}

pub(crate) fn panel(out: &mut Vec<Instance>, y: f32, w: f32, h: f32, aspect: f32) {
    patch(out, [0., y], [w, h], WALNUT, 8.);
    patch(out, [0., y], [w - 0.018 / aspect, h - 0.018], LINEN, 27.);
}

pub(crate) fn backdrop(instances: &mut Vec<Instance>) {
    patch(instances, [0.; 2], [1.; 2], VELVET, 9.);
}

/// Draw centered, antialiased glyphs at a physical scale.
pub(crate) fn label(
    instances: &mut Vec<Instance>,
    text: &str,
    center: [f32; 2],
    height: f32,
    aspect: f32,
) {
    text_label(instances, text, center, height, aspect, false);
}

pub(crate) fn brand_label(
    instances: &mut Vec<Instance>,
    text: &str,
    center: [f32; 2],
    height: f32,
    aspect: f32,
) {
    text_label(instances, text, center, height, aspect, true);
}

fn text_label(
    instances: &mut Vec<Instance>,
    text: &str,
    center: [f32; 2],
    height: f32,
    aspect: f32,
    serif: bool,
) {
    let advance = |ch| {
        if serif {
            font::serif_advance(ch)
        } else {
            font::advance(ch)
        }
    };
    let advances = text.chars().map(advance).sum::<f32>();
    let height = height.min(1.29 * aspect * 24. / advances.max(1.));
    let unit = 2. * height / 48.;
    let width = advances * unit / aspect;
    let mut x = center[0] - width * 0.5;
    for ch in text.chars() {
        if ch != ' ' {
            instances.push(Instance {
                position: [x + 17. * unit / aspect, center[1]],
                color: INK,
                shape: [
                    11.,
                    height * 40. / 48. / aspect,
                    height,
                    if serif {
                        font::serif_index(ch) as f32
                    } else {
                        font::index(ch) as f32
                    },
                ],
            });
        }
        x += advance(ch) * unit / aspect;
    }
}

pub(crate) fn panel_button(
    instances: &mut Vec<Instance>,
    center: [f32; 2],
    caption: &str,
    primary: bool,
    aspect: f32,
) {
    let [x, y] = center;
    patch(instances, [x, y - 0.009], [0.72, 0.101], INK, 6.);
    patch(
        instances,
        center,
        [0.72, 0.098],
        if primary { TEAL } else { GOLD },
        if primary { 26. } else { 27. },
    );
    let start = instances.len();
    label(instances, caption, center, 0.05, aspect);
    if primary {
        for glyph in &mut instances[start..] {
            glyph.color = LINEN;
        }
    }
}

pub(crate) fn icon(out: &mut Vec<Instance>, center: [f32; 2], aspect: f32, settings: bool) {
    let h = if settings { 0.064 } else { 0.046 };
    let w = (h / aspect).min(0.145);
    patch(out, center, [w, h], GOLD, 24.);
    for i in -1..=1 {
        let y = center[1] + i as f32 * h * 0.39;
        patch(out, [center[0], y], [w * 0.57, h * 0.066], INK, 6.);
        if settings {
            let x = center[0] + w * if i == 0 { 0.29 } else { -0.21 };
            patch(out, [x, y], [w * 0.13, h * 0.155], INK, 6.);
        }
    }
}

fn level_cube(out: &mut Vec<Instance>, n: usize, y: f32, r: f32, aspect: f32, tint: Tint) {
    let size = [r / aspect, r];
    patch(out, [0., y - r * 0.11], size, INK, 23.);
    patch(out, [0., y], size, tint, 23.);
    let start = out.len();
    label(out, &n.to_string(), [0., y], r * 0.58, aspect);
    for glyph in &mut out[start..] {
        glyph.color = LINEN;
    }
}

pub(crate) fn home(
    instances: &mut Vec<Instance>,
    current: Option<usize>,
    russian: bool,
    aspect: f32,
    map_clock: f32,
) {
    let n = current.unwrap_or(LEVEL_COUNT - 1) + 1;
    let pulse = play::play_pulse(map_clock);
    panel(instances, 0.15, 0.89, 0.66, aspect);
    patch(instances, [0., 0.886], [0.53, 0.065], LINEN, 27.);
    brand_label(
        instances,
        "ThreadBloom",
        [0., 0.886],
        0.037_f32.min(aspect * 0.079),
        aspect,
    );
    icon(instances, [0.75, 0.89], aspect, true);
    patch(instances, [0., 0.813], [0.16, 0.006], GOLD, 14.);
    let r = 0.19_f32.min(aspect * 0.43);
    for side in [-1., 1.] {
        instances.push(Instance {
            position: [side * 0.67, 0.12],
            color: [0.09, 0.24, 0.19, 0.62],
            shape: [12., 0.09, 0.23, side],
        });
    }
    level_cube(instances, n, 0.12, r, aspect, ROSE);
    if n < LEVEL_COUNT {
        level_cube(instances, n + 1, 0.55, r * 0.50, aspect, WALNUT);
    }
    let hoop = 0.095_f32.min(aspect * 0.21);
    patch(instances, [0., -0.315], [hoop / aspect, hoop], VELVET, 16.);
    if current.is_some() {
        let start = instances.len();
        panel_button(
            instances,
            [0., play::PLAY_Y],
            if russian { "Играть" } else { "Play" },
            true,
            aspect,
        );
        for part in &mut instances[start..] {
            part.position[0] *= pulse;
            part.position[1] = play::PLAY_Y + (part.position[1] - play::PLAY_Y) * pulse;
            part.shape[1] *= pulse;
            part.shape[2] *= pulse;
        }
    } else {
        panel(instances, play::PLAY_Y, 0.87, 0.113, aspect);
        label(
            instances,
            if russian {
                "Все уровни пройдены"
            } else {
                "All levels completed"
            },
            [0., play::PLAY_Y],
            0.033,
            aspect,
        );
    }
}

pub(crate) fn canvas(
    out: &mut Vec<Instance>,
    center: [f32; 2],
    size: [f32; 2],
    aspect: f32,
    side: usize,
) {
    patch(
        out,
        center,
        [size[0] + 0.012 / aspect, size[1] + 0.012],
        WALNUT,
        8.,
    );
    // The final instance uses the board pipeline, including its matte ground.
    out.push(Instance {
        position: center,
        color: LINEN,
        shape: [0., size[0], size[1], side as f32],
    });
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn matte_ground_matches_square_board_inside_even_rim() {
        for aspect in [360. / 640., 720. / 1600., 720. / 1440.] {
            let (center, size) = play::layout(aspect);
            let mut layers = Vec::new();
            canvas(&mut layers, center, size, aspect, 128);
            let [rim, ground] = layers[..] else {
                panic!("expected two layers")
            };
            assert_eq!(ground.position, center);
            assert_eq!(ground.shape, [0., size[0], size[1], 128.]);
            assert!((rim.shape[1] * aspect - rim.shape[2]).abs() < 1e-6);
            assert_eq!(ground.color, LINEN);
            assert!((ground.shape[1] * aspect - ground.shape[2]).abs() < 1e-6);
        }
    }

    #[test]
    fn only_play_and_its_shadow_and_glyphs_pulse() {
        for aspect in [0.4, 0.45, 0.5625] {
            for russian in [true, false] {
                for level in [Some(0), Some(9), Some(LEVEL_COUNT - 1), None] {
                    let frame = |time| {
                        let mut out = Vec::new();
                        backdrop(&mut out);
                        home(&mut out, level, russian, aspect, time);
                        out
                    };
                    let a = frame(0.);
                    let b = frame(1.);
                    assert_eq!(a.len(), b.len());
                    let mut scaled = 0;
                    for (left, right) in a.iter().zip(b) {
                        if left.position[1] > -0.6 || level.is_none() {
                            assert_eq!(left.position, right.position);
                            assert_eq!(left.shape, right.shape);
                        } else {
                            scaled += 1;
                            assert_eq!(right.shape[1], left.shape[1] * play::play_pulse(1.));
                            assert_eq!(right.shape[2], left.shape[2] * play::play_pulse(1.));
                        }
                    }
                    assert_eq!(
                        scaled,
                        if level.is_none() {
                            0
                        } else if russian {
                            8
                        } else {
                            6
                        }
                    );
                }
            }
        }
    }
}
