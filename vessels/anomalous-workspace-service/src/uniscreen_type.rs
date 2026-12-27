//! Scan convert printable ASCII paths directly into the current RGB8 row.
//! Eight vertical samples integrate continuous horizontal spans. Coordinates
//! use half a font unit, so even the largest guest size needs only i32 math.

#![cfg_attr(test, allow(non_camel_case_types, non_upper_case_globals))]

#[path = "uniscreen_outlines.rs"]
mod outlines;

use outlines::contours;

const unit: i32 = 2000;
const samples: usize = 8;
const max_size: i64 = 96;
const max_crossings: usize = 10;
// At 96 px, J extends 7.488 px left of its origin. No glyph extends a
// full em to the right. These bounds are checked against every endpoint.
const overhang: i64 = 8;

fn glyph(ascii: u8) -> &'static [[i16; 4]] {
    if !(b' '..=b'~').contains(&ascii) {
        return &[];
    }
    let i = usize::from(ascii - b' ');
    let offsets = &contours.offsets;
    &contours.edges[usize::from(offsets[i])..usize::from(offsets[i + 1])]
}

/// Return the horizontal advance in 1/64 pixels. Retain the fractional
/// pen position across a run and round only when drawing each glyph.
pub fn advance(ascii: i64, size: i64) -> i64 {
    if !(32..=126).contains(&ascii) || !(8..=max_size).contains(&size) {
        return 0;
    }
    let width = i64::from(contours.advances[(ascii - 32) as usize]);
    (width * size * 64 + 500) / 1000
}

// A horizontal ray through this subset intersects at most ten edges. The
// table test checks the bound at every change of the active edge set.
#[derive(Clone, Copy, Default)]
struct crossings {
    x: [i32; max_crossings],
    len: usize,
}

impl crossings {
    fn insert(&mut self, x: i32) {
        let mut i = self.len;
        while i > 0 && self.x[i - 1] > x {
            self.x[i] = self.x[i - 1];
            i -= 1;
        }
        self.x[i] = x;
        self.len += 1;
    }

    fn accumulate(&self, coverage: &mut [u16]) {
        for pair in self.x[..self.len].chunks_exact(2) {
            let mut l = pair[0];
            let r = pair[1];
            while l < r {
                let pixel = l / unit;
                let next = r.min((pixel + 1) * unit);
                coverage[pixel as usize] += (next - l) as u16;
                l = next;
            }
        }
    }
}

/// The caller supplies the pixel offset from the top of the capital H.
/// Align the baseline to the nearest pixel without rounding each outline.
pub fn paint_glyph(
    pixels: &mut [u8; 3072],
    x: i64,
    row_offset: i64,
    size: i64,
    ascii: u8,
    colour: [u8; 3],
) {
    if !(8..=max_size).contains(&size)
        || !(-size / 4..size + size / 4).contains(&row_offset)
        || x <= -size
        || x >= 1024 + overhang
    {
        return;
    }
    let baseline = (714 * size + 500) / 1000;
    let row = (row_offset - baseline) as i32 * unit;
    let mut bands = [crossings::default(); samples];
    let mut first = i32::MAX;
    let mut last: i32 = 0;
    for &[top, bottom, x0, x1] in glyph(ascii) {
        let a = i32::from(top) * size as i32;
        if a >= row + unit {
            break;
        }
        let b = i32::from(bottom) * size as i32;
        if b <= row {
            continue;
        }
        // The half-open rule counts shared vertices once. The common size
        // factor cancels in the slope. Even the full product is below 2^29.
        let dx = i32::from(x1 - x0);
        let dy = i32::from(bottom - top);
        let start = i32::from(x0) * size as i32 + overhang as i32 * unit;
        for (j, band) in bands.iter_mut().enumerate() {
            let y = row + (2 * j as i32 + 1) * (unit / (2 * samples as i32));
            if (a..b).contains(&y) {
                let at = start + (y - a) * dx / dy;
                band.insert(at);
                first = first.min(at);
                last = last.max(at);
            }
        }
    }
    let origin = x - overhang;
    let start = i64::from(first / unit).max(-origin);
    let end = i64::from((last + unit - 1) / unit).min(1024 - origin);
    if start >= end {
        return;
    }
    let mut coverage = [0_u16; (overhang + max_size) as usize];
    for band in &bands {
        band.accumulate(&mut coverage);
    }
    let left = (origin + start) as usize * 3;
    const full: u32 = unit as u32 * samples as u32;
    for (&area, pixel) in coverage[start as usize..end as usize]
        .iter()
        .zip(pixels[left..].chunks_exact_mut(3))
    {
        if area == 0 {
            continue;
        }
        let alpha = u32::from(area);
        for (dest, src) in pixel.iter_mut().zip(colour) {
            let ink = u32::from(src) * alpha;
            let background = u32::from(*dest) * (full - alpha);
            *dest = ((ink + background + full / 2) / full) as u8;
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn paths_fit_the_fixed_scanline_buffers() {
        assert_eq!(contours.offsets[0], 0);
        assert_eq!(usize::from(contours.offsets[95]), contours.edges.len());
        for ascii in b' '..=b'~' {
            let edges = glyph(ascii);
            assert_eq!(edges.is_empty(), ascii == b' ');
            assert!(edges.is_sorted());
            for &[a, b, x0, x1] in edges {
                assert!(-1532 <= a && a < b && b <= 482);
                for x in [x0, x1] {
                    assert!(i64::from(x) * max_size >= -overhang * i64::from(unit));
                    assert!(i32::from(x) <= unit);
                }
                // Crossing counts are constant between successive endpoints.
                for y in [a, b] {
                    let count = edges.iter().filter(|e| e[0] <= y && y < e[1]).count();
                    assert!(count.is_multiple_of(2) && count <= max_crossings);
                }
            }
        }
    }

    #[test]
    fn advances_are_proportional_and_fractional() {
        assert_eq!(advance(i64::from(b' '), 16), 266);
        assert_eq!(advance(i64::from(b'i'), 16), 264);
        assert_eq!(advance(i64::from(b'W'), 16), 952);
        assert_eq!(advance(i64::from(b'0'), 96), 3514);
        for size in 8..=96 {
            let digit = advance(i64::from(b'0'), size);
            assert!((b'0'..=b'9').all(|c| advance(i64::from(c), size) == digit));
            for c in 32..=126 {
                let width = i64::from(contours.advances[(c - 32) as usize]);
                assert!((advance(c, size) * 1000 - width * size * 64).abs() <= 500);
            }
        }
    }

    #[test]
    fn every_visible_glyph_renders_at_every_size() {
        let mut row = [0; 3072];
        for size in 8..=96 {
            for ascii in b'!'..=b'~' {
                let mut ink = false;
                for y in -size / 4..size + size / 4 {
                    row[..318].fill(0);
                    paint_glyph(&mut row, 9, y, size, ascii, [255; 3]);
                    let end = (9 + size as usize) * 3;
                    assert_eq!(row[..3], [0; 3]);
                    assert_eq!(row[end..end + 3], [0; 3]);
                    if !ink {
                        ink = row[3..end].iter().any(|&c| c != 0);
                    }
                }
                assert!(ink, "glyph {ascii} at size {size} has no ink");
            }
        }
    }

    #[test]
    fn baseline_and_left_overhang_survive_scan_conversion() {
        for size in 8..=96 {
            let baseline = (714 * size + 500) / 1000;
            for y in [baseline - 1, baseline] {
                let mut row = [0; 3072];
                paint_glyph(&mut row, 0, y, size, b'H', [255; 3]);
                assert_eq!(row.iter().any(|&v| v != 0), y < baseline);
            }
        }
        let mut overhang_seen = false;
        for y in 0..100 {
            let mut row = [0; 3072];
            paint_glyph(&mut row, 1024, y, 96, b'J', [255; 3]);
            overhang_seen |= row[3072 - 24..].iter().any(|&v| v != 0);
        }
        assert!(overhang_seen);
    }

    #[test]
    fn curved_contours_blend_and_clip_against_the_existing_row() {
        let mut blended = false;
        for y in -24..120 {
            let mut row = [47; 3072];
            let mut left = row;
            let mut right = row;
            let ink = [247, 47, 7];
            paint_glyph(&mut row, 300, y, 96, b'O', ink);
            paint_glyph(&mut left, -35, y, 96, b'O', ink);
            paint_glyph(&mut right, 1024 - 35, y, 96, b'O', ink);
            assert_eq!(&left[..61 * 3], &row[335 * 3..396 * 3]);
            assert_eq!(&right[3072 - 43 * 3..], &row[292 * 3..335 * 3]);
            for rgb in row[292 * 3..396 * 3].chunks_exact(3) {
                assert_eq!(rgb[1], 47);
                assert!((47..=247).contains(&rgb[0]) && (7..=47).contains(&rgb[2]));
                blended |= 47 < rgb[0] && rgb[0] < 247;
            }
        }
        assert!(blended);
    }

    #[test]
    fn invalid_and_offscreen_primitives_are_empty() {
        let mut pixels = [17; 3072];
        for (x, y, size, byte) in [
            (0, 0, 16, 127),
            (0, 0, 16, 0),
            (0, 0, 97, b'X'),
            (0, 0, 7, b'X'),
            (0, i64::MAX, 16, b'X'),
            (0, i64::MIN, 16, b'X'),
            (i64::MAX, 3, 16, b'X'),
            (i64::MIN, 3, 16, b'X'),
        ] {
            paint_glyph(&mut pixels, x, y, size, byte, [255; 3]);
        }
        for (ascii, size) in [
            (31, 16),
            (127, 16),
            (i64::MIN, 12),
            (80, 7),
            (80, 97),
            (80, i64::MAX),
        ] {
            assert_eq!(advance(ascii, size), 0);
        }
        assert_eq!(pixels, [17; 3072]);
    }
}
