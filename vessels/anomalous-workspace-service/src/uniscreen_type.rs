//! Scan convert immutable printable ASCII paths directly into the current RGB8
//! row. Coordinates use 1/256 pixels at scale one. Each of four vertical
//! samples integrates the horizontal coverage of every span, including both
//! fractional endpoints. A glyph needs no texture, allocator or floating point.

#![cfg_attr(test, allow(non_camel_case_types, non_upper_case_globals))]

#[path = "uniscreen_outlines.rs"]
mod outlines;

use outlines::contours;

const unit: i32 = 256;
const samples: usize = 4;
const max_scale: usize = 12;
const max_crossings: usize = 8;

fn glyph(ascii: u8) -> &'static [[i16; 4]] {
    if !(b' '..=b'~').contains(&ascii) {
        return &[];
    }
    let i = usize::from(ascii - b' ');
    let offsets = &contours.offsets;
    &contours.edges[usize::from(offsets[i])..usize::from(offsets[i + 1])]
}

// A horizontal ray through this subset intersects at most eight edges. The
// table test checks the bound at every change of the active edge set.
#[derive(Clone, Copy, Default)]
struct crossings {
    x: [u16; max_crossings],
    len: usize,
}

impl crossings {
    fn insert(&mut self, x: u16) {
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
                let pixel = l / unit as u16;
                let next = r.min((pixel + 1) * unit as u16);
                coverage[usize::from(pixel)] += next - l;
                l = next;
            }
        }
    }
}

pub fn paint_glyph(
    pixels: &mut [u8; 3072],
    x: i64,
    row_offset: i64,
    scale: i64,
    ascii: u8,
    colour: [u8; 3],
) {
    if !(1..=max_scale as i64).contains(&scale)
        || !(-scale..10 * scale).contains(&row_offset)
        || x <= -6 * scale
        || x >= 1024
    {
        return;
    }
    let scale = scale as i32;
    let row = row_offset as i32 * unit;
    let mut bands = [crossings::default(); samples];
    for &[top, bottom, x0, x1] in glyph(ascii) {
        let a = i32::from(top) * scale;
        if a >= row + unit {
            break;
        }
        let b = i32::from(bottom) * scale;
        if b <= row {
            continue;
        }
        // The half-open rule counts shared vertices once. The common scale
        // factor cancels in the slope. All products fit in signed 32 bits.
        let dx = i32::from(x1 - x0);
        let dy = i32::from(bottom - top);
        for (j, band) in bands.iter_mut().enumerate() {
            let y = row + (2 * j as i32 + 1) * (unit / (2 * samples as i32));
            if (a..b).contains(&y) {
                let at = i32::from(x0) * scale + (y - a) * dx / dy;
                band.insert(at as u16);
            }
        }
    }
    let mut coverage = [0_u16; 6 * max_scale];
    for band in &bands {
        band.accumulate(&mut coverage);
    }
    let start = (-x).max(0) as usize;
    let end = (1024 - x).min(i64::from(6 * scale)) as usize;
    let left = (x + start as i64) as usize * 3;
    const full: u32 = unit as u32 * samples as u32;
    for (&area, pixel) in coverage[start..end]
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
                assert!(-256 <= a && a < b && b <= 10 * 256);
                assert!((0..=6 * 256).contains(&x0));
                assert!((0..=6 * 256).contains(&x1));
                // Crossing counts are constant between successive endpoints.
                for y in [a, b] {
                    let count = edges.iter().filter(|e| e[0] <= y && y < e[1]).count();
                    assert!(count.is_multiple_of(2) && count <= max_crossings);
                }
            }
        }
    }

    #[test]
    fn every_visible_glyph_renders_at_every_scale() {
        for scale in 1..=12 {
            for ascii in b'!'..=b'~' {
                let mut ink = false;
                for y in -scale..10 * scale {
                    let mut row = [0; 3072];
                    paint_glyph(&mut row, 1, y, scale, ascii, [255; 3]);
                    let end = (1 + 6 * scale as usize) * 3;
                    assert_eq!(row[..3], [0; 3]);
                    assert_eq!(row[end..end + 3], [0; 3]);
                    ink |= row[3..end].iter().any(|&c| c != 0);
                }
                assert!(ink, "glyph {ascii} at scale {scale} has no ink");
            }
        }
    }

    #[test]
    fn curved_contours_blend_and_clip_against_the_existing_row() {
        let mut blended = false;
        for y in -12..120 {
            let background = [47; 3072];
            let mut row = background;
            let mut left = background;
            let mut right = background;
            let ink = [247, 47, 7];
            paint_glyph(&mut row, 300, y, 12, b'0', ink);
            paint_glyph(&mut left, -36, y, 12, b'0', ink);
            paint_glyph(&mut right, 1024 - 36, y, 12, b'0', ink);
            assert_eq!(&left[..108], &row[1008..1116]);
            assert_eq!(&right[3072 - 108..], &row[900..1008]);
            for rgb in row[900..1116].chunks_exact(3) {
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
        for (x, y, scale, byte) in [
            (0, 0, 1, 127),
            (0, 0, 2, 0),
            (0, 0, 13, b'X'),
            (0, 0, 0, b'X'),
            (0, i64::MAX, 1, b'X'),
            (0, i64::MIN, 1, b'X'),
            (i64::MAX, 3, 1, b'X'),
            (i64::MIN, 3, 1, b'X'),
        ] {
            paint_glyph(&mut pixels, x, y, scale, byte, [255; 3]);
        }
        assert_eq!(pixels, [17; 3072]);
    }
}
