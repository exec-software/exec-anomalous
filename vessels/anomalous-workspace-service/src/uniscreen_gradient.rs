//! Elliptical colour stops for the workspace's RGB8 scanline compositor.
//! Opacity is linear in Euclidean distance from the centre to the ellipse.
//! The table is generated at compile time. There is no floating-point state.
#![cfg_attr(test, allow(non_upper_case_globals))]

const one: u32 = 1 << 16;
const unit_squared: u64 = 1 << 52;

// sqrt(m / 64) in Q15 for m = 64..=256. One extra bit rounds to nearest.
const fn roots() -> [u32; 193] {
    let mut table = [0; 193];
    let mut i = 0;
    while i < table.len() {
        table[i] = (((64 + i as u64) << 26).isqrt().div_ceil(2)) as u32;
        i += 1;
    }
    table
}
static root: [u32; 193] = roots();

// For 0 < squared < 2^52, normalising by an even number of bits places
// the leading pair in 01..11. Interpolate the mantissa in [1,4), then
// halve the exponent to return a Q16 distance. This also resolves the
// steepest part of the gradient near the centre with no flat inner ring.
fn distance(squared: u64) -> u32 {
    if squared == 0 {
        return 0;
    }
    let zeros = squared.leading_zeros();
    let mantissa = ((squared << (zeros & !1)) >> 48) as u32;
    let i = (mantissa >> 8) as usize - 64;
    let lo = root[i];
    let step = root[i + 1] - lo;
    (lo + ((step * (mantissa & 255) + 128) >> 8)) >> ((zeros - 12) >> 1)
}

// Ordered rounding spreads the last colour bit across broad, dim gradients.
// All channels use the same threshold so a neutral glow stays neutral.
const bayer: [[i32; 8]; 8] = [
    [0, 48, 12, 60, 3, 51, 15, 63],
    [32, 16, 44, 28, 35, 19, 47, 31],
    [8, 56, 4, 52, 11, 59, 7, 55],
    [40, 24, 36, 20, 43, 27, 39, 23],
    [2, 50, 14, 62, 1, 49, 13, 61],
    [34, 18, 46, 30, 33, 17, 45, 29],
    [10, 58, 6, 54, 9, 57, 5, 53],
    [42, 26, 38, 22, 41, 25, 37, 21],
];

pub fn paint(
    pixels: &mut [u8; 3072],
    x: i64,
    dy: i64,
    rx: i64,
    ry: i64,
    colour: [u8; 3],
    opacity: u8,
) {
    if opacity == 0
        || !(1..=4096).contains(&rx)
        || !(1..=4096).contains(&ry)
        || dy <= -ry
        || dy >= ry
        || x <= -rx
        || x >= 1023 + rx
    {
        return;
    }

    // Round reciprocals up so the transparent outer ellipse contributes
    // no ink. Only this row's visible span reaches the inner loop. Both
    // normalised squared components fit in 53 bits even before clipping.
    let sx = unit_squared.div_ceil((rx * rx) as u64);
    let vertical = unit_squared.div_ceil((ry * ry) as u64) * (dy * dy) as u64;
    // The squared span is strictly below rx², so it fits in 24 bits.
    let half_squared = ((unit_squared - 1 - vertical) / sx) as u32;
    let half = i64::from(half_squared.isqrt());
    let left = (x - half).max(0);
    let right = (x + half + 1).min(1024);
    if left >= right {
        return;
    }
    let strength = (u64::from(opacity) * u64::from(one) + 127) / 255;
    let thresholds = &bayer[dy.unsigned_abs() as usize & 7];
    let span = &mut pixels[left as usize * 3..right as usize * 3];
    for (dx, pixel) in (left - x..right - x).zip(span.chunks_exact_mut(3)) {
        let squared = (dx * dx) as u64 * sx + vertical;
        let falloff = one - distance(squared);
        let alpha = ((strength * u64::from(falloff) + 32768) >> 16) as i32;
        let rounding = if squared == 0 {
            32768
        } else {
            (thresholds[dx.unsigned_abs() as usize & 7] << 10) + 512
        };
        for (dst, src) in pixel.iter_mut().zip(colour) {
            let base = i32::from(*dst);
            let change = (i32::from(src) - base) * alpha;
            *dst = (base + ((change + rounding) >> 16)) as u8;
        }
    }
}

// CSS ellipse at center, sized to the farthest corner. Evaluate pixel
// centres relative to half the output extent. Both axes contribute 1/2
// at a corner. The transparent stop and edge colour belong to the scene.
pub fn edge_wash(pixels: &mut [u8; 3072], row: i64, colour: [u8; 3], opacity: u32, start: u32) {
    if !(0..768).contains(&row) || opacity == 0 || opacity > 255 || start >= 100 {
        return;
    }
    let dy = row * 2 - 767;
    let vertical = (dy * dy) as u64 * (unit_squared / (2 * 768 * 768));
    let stop = one * start / 100;
    let factor = (opacity << 16) / (one - stop);
    for (x, pixel) in pixels.chunks_exact_mut(3).enumerate() {
        let dx = x as i64 * 2 - 1023;
        let d = distance(vertical + (dx * dx) as u64 * (unit_squared / (2 * 1024 * 1024)));
        if d <= stop {
            continue;
        }
        let alpha = ((d - stop) * factor + 32768) >> 16;
        for (dst, src) in pixel.iter_mut().zip(colour) {
            *dst = ((u32::from(*dst) * (255 - alpha) + u32::from(src) * alpha + 127) / 255) as u8;
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn edge_wash_matches_the_css_transparent_stop_and_corner() {
        let mut row = [42; 3072];
        edge_wash(&mut row, 384, [28; 3], 107, 45);
        assert_eq!(rgb(&row, 512), [42; 3]);
        assert_eq!(rgb(&row, 0), [39; 3]);
        let mut corner = [42; 3072];
        edge_wash(&mut corner, 0, [28; 3], 107, 45);
        assert_eq!(rgb(&corner, 0), [36; 3]);
        assert_eq!(rgb(&corner, 0), rgb(&corner, 1023));
    }

    fn rgb(row: &[u8; 3072], x: usize) -> [u8; 3] {
        row[x * 3..x * 3 + 3].try_into().unwrap()
    }

    #[test]
    fn centre_blends_once_and_the_ellipse_boundary_is_transparent() {
        let mut row = [31; 3072];
        paint(&mut row, 100, 0, 70, 12, [255, 0, 31], 255);
        assert_eq!(rgb(&row, 100), [255, 0, 31]);
        assert_eq!(rgb(&row, 30), [31; 3]);
        assert_eq!(rgb(&row, 170), [31; 3]);
        paint(&mut row, 100, 0, 1, 1, [0, 255, 31], 128);
        assert_eq!(rgb(&row, 100), [127, 128, 31]);
        let before = row;
        paint(&mut row, 100, -12, 70, 12, [200; 3], 255);
        paint(&mut row, 100, 12, 70, 12, [200; 3], 255);
        assert_eq!(row, before);

        // 3/5 and 4/5 meet at the edge, even with unequal radii.
        let mut edge = [0; 3072];
        paint(&mut edge, 100, 8, 50, 10, [255; 3], 255);
        assert_eq!(rgb(&edge, 130), [0; 3]);
        assert!(rgb(&edge, 129)[0] > 0);
    }

    #[test]
    fn offscreen_centres_crop_without_recentering_or_changing_the_dither() {
        for dy in [0, 1, 18, 27, 28] {
            let mut full = [4; 3072];
            let mut left = full;
            let mut right = full;
            paint(&mut full, 200, dy, 128, 29, [228; 3], 127);
            paint(&mut left, -9, -dy, 128, 29, [228; 3], 127);
            paint(&mut right, 1032, dy, 128, 29, [228; 3], 127);
            for x in 0..128 {
                assert_eq!(rgb(&left, x), rgb(&full, 209 + x));
                assert_eq!(rgb(&right, 1023 - x), rgb(&left, x));
            }
            assert!(left[128 * 3..].iter().all(|&v| v == 4));
            assert!(right[..(1024 - 128) * 3].iter().all(|&v| v == 4));
        }
    }

    #[test]
    fn invalid_or_invisible_spans_keep_every_channel_intact() {
        let mut row = [103; 3072];
        for (x, dy, rx, ry, opacity) in [
            (20, 0, 0, 8, 255),
            (20, 0, 12, -2, 255),
            (20, 0, 4097, 100, 255),
            (20, 0, 30, 4097, 255),
            (20, 0, 30, 70, 0),
            (i64::MIN, 0, 40, 20, 255),
            (i64::MAX, 0, 40, 20, 255),
            (20, i64::MIN, 40, 20, 255),
            (20, i64::MAX, 40, 20, 255),
            (-85, 80, 100, 100, 255),
            (1108, -80, 100, 100, 255),
        ] {
            paint(&mut row, x, dy, rx, ry, [255; 3], opacity);
        }
        assert_eq!(row, [103; 3072]);
    }

    #[test]
    fn linear_falloff_tracks_an_independent_integer_reference_within_one_bit() {
        let foreground = [253, 124, 3];
        let background = [12, 173, 241];
        for (rx, ry) in [
            (1, 1),
            (12, 29),
            (87, 2),
            (502, 101),
            (4096, 4095),
            (4096, 4096),
        ] {
            for dy in [0, 1, ry / 3, ry / 2, ry - 1] {
                let mut row = [0; 3072];
                for p in row.chunks_exact_mut(3) {
                    p.copy_from_slice(&background);
                }
                paint(&mut row, 499, dy, rx, ry, foreground, 217);
                for x in 0..1024 {
                    let dx = x as i64 - 499;
                    let numerator = ((dx * ry).pow(2) + (dy * rx).pow(2)) as u128;
                    let denominator = (rx * ry).pow(2) as u128;
                    if numerator >= denominator {
                        assert_eq!(rgb(&row, x), background);
                        continue;
                    }
                    let radius = ((numerator << 32) / denominator).isqrt();
                    let weight = (65536 - radius) * 217;
                    let whole = 65536 * 255;
                    for i in 0..3 {
                        let exact = (u128::from(background[i]) * (whole - weight)
                            + u128::from(foreground[i]) * weight
                            + whole / 2)
                            / whole;
                        assert!(
                            rgb(&row, x)[i].abs_diff(exact as u8) <= 1,
                            "x={x}, dy={dy}, rx={rx}, ry={ry}"
                        );
                    }
                }
            }
        }
    }

    #[test]
    fn faint_gradients_spread_rounding_without_changing_hue() {
        let mut dim: u32 = 0;
        let mut bright = 0;
        for dy in 0..8 {
            let mut row = [74; 3072];
            paint(&mut row, 0, dy, 1024, 1024, [75; 3], 255);
            for x in 480..544 {
                match rgb(&row, x) {
                    [74, 74, 74] => dim += 1,
                    [75, 75, 75] => bright += 1,
                    other => panic!("unexpected colour {other:?}"),
                }
            }
        }
        assert!(dim.abs_diff(bright) < 12_u32);
    }
}
