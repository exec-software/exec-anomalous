//! Replay bounded groups of vector primitives directly into RGB8 rows.
//! The owner retains no frame-sized allocation, surface handles or references
//! to the supervisor's staging area. Layer rectangles have exclusive ends.
#![cfg_attr(test, allow(non_camel_case_types, non_upper_case_globals))]

#[path = "uniscreen_type.rs"]
mod uniscreen_type;

pub const width: usize = 1024;
pub const height: usize = 768;
pub const capacity: usize = 1792;
type scanline = [u8; width * 3];
const rect: u8 = 0;
const line: u8 = 1;
const round: u8 = 128;

// The implicit, opaque base preserves the original display list contract.
// Starting a group records a boundary without consuming a command slot.
const layer_capacity: usize = 24;

#[derive(Clone, Copy)]
struct layer {
    first: u16,
    left: u16,
    right: u16,
    top: u16,
    bottom: u16,
    opacity: u8,
}

pub struct composition {
    groups: [layer; layer_capacity + 1],
    count: usize,
}

impl composition {
    pub const fn new() -> Self {
        let base = layer {
            first: 0,
            left: 0,
            right: width as u16,
            top: 0,
            bottom: height as u16,
            opacity: 255,
        };
        Self {
            groups: [base; layer_capacity + 1],
            count: 1,
        }
    }

    pub fn begin(&mut self, first: usize, x: i64, y: i64, w: i64, h: i64, opacity: i64) -> bool {
        if self.count == self.groups.len()
            || first > capacity
            || first < usize::from(self.groups[self.count - 1].first)
        {
            return false;
        }
        self.groups[self.count] = layer {
            first: first as u16,
            left: x.clamp(0, width as i64) as u16,
            right: x.saturating_add(w).clamp(0, width as i64) as u16,
            top: y.clamp(0, height as i64) as u16,
            bottom: y.saturating_add(h).clamp(0, height as i64) as u16,
            opacity: opacity.clamp(0, 255) as u8,
        };
        self.count += 1;
        true
    }

    pub fn paint(&self, row: i64, commands: &[primitive], pixels: &mut scanline) {
        pixels.fill(0);
        let mut group = [0; width * 3];
        let layers = &self.groups[..self.count];
        for (i, layer) in layers.iter().enumerate() {
            if layer.opacity == 0
                || row < i64::from(layer.top)
                || row >= i64::from(layer.bottom)
                || layer.left >= layer.right
            {
                continue;
            }
            let end = layers
                .get(i + 1)
                .map_or(commands.len(), |next| usize::from(next.first));
            let ops = &commands[usize::from(layer.first)..end];
            if ops.is_empty() {
                continue;
            }
            if layer.opacity == 255 && layer.left == 0 && layer.right == width as u16 {
                for op in ops {
                    op.paint(row, pixels);
                }
                continue;
            }
            // Only the clipped span is observable. Starting that span with
            // its backdrop lets edge coverage see the colours already below
            // it. Apply opacity once, including where opaque shapes overlap.
            let clip = 3 * usize::from(layer.left)..3 * usize::from(layer.right);
            group[clip.clone()].copy_from_slice(&pixels[clip.clone()]);
            for op in ops {
                op.paint(row, &mut group);
            }
            let src = &group[clip.clone()];
            let dst = &mut pixels[clip];
            if layer.opacity == 255 {
                dst.copy_from_slice(src);
            } else {
                let alpha = u32::from(layer.opacity);
                for (pixel, &channel) in dst.iter_mut().zip(src) {
                    *pixel = mix(*pixel, channel, alpha);
                }
            }
        }
    }
}

fn mix(dst: u8, src: u8, alpha: u32) -> u8 {
    ((u32::from(dst) * (255 - alpha) + u32::from(src) * alpha + 127) / 255) as u8
}

// For a rectangle these are exclusive right/bottom bounds. For a line
// they are inclusive endpoints. Printable tags select an outline and use
// the third coordinate for scale. Tags above ASCII store a corner radius.
#[derive(Clone, Copy)]
pub struct primitive {
    x: i16,
    y: i16,
    end: i16,
    bottom: i16,
    colour: [u8; 3],
    tag: u8,
}

const _: () = assert!(core::mem::size_of::<primitive>() == 12);

impl primitive {
    pub const empty: Self = Self {
        x: 0,
        y: 0,
        end: 0,
        bottom: 0,
        colour: [0; 3],
        tag: rect,
    };

    fn new(tag: u8, x: i64, y: i64, end: i64, bottom: i64, rgb: i64) -> Self {
        let [_, r, g, b] = (rgb as u32).to_be_bytes();
        Self {
            x: x as i16,
            y: y as i16,
            end: end as i16,
            bottom: bottom as i16,
            colour: [r, g, b],
            tag,
        }
    }

    pub fn rectangle(x: i64, y: i64, w: i64, h: i64, rgb: i64) -> Self {
        Self::rounded(x, y, w, h, 0, rgb)
    }

    pub fn rounded(x: i64, y: i64, w: i64, h: i64, radius: i64, rgb: i64) -> Self {
        let right = x.saturating_add(w);
        let bottom = y.saturating_add(h);
        if w <= 0 || h <= 0 || right <= 0 || bottom <= 0 || x >= width as i64 || y >= height as i64
        {
            return Self::empty;
        }
        let r = radius.clamp(0, (w.min(h) / 2).min(127));
        let tag = if r == 0 { rect } else { round + r as u8 };
        // Keep a radius of off-screen geometry, so cropping a corner never
        // moves its circle centre onto the output edge.
        Self::new(
            tag,
            x.max(-r),
            y.max(-r),
            right.min(width as i64 + r),
            bottom.min(height as i64 + r),
            rgb,
        )
    }

    pub fn character(x: i64, y: i64, scale: i64, rgb: i64, ascii: i64) -> Self {
        if !(32..=126).contains(&ascii) || !(1..=12).contains(&scale) {
            return Self::empty;
        }
        if x <= -6 * scale || x >= width as i64 || y <= -10 * scale || y >= height as i64 + scale {
            return Self::empty;
        }
        Self::new(ascii as u8, x, y, scale, y + 10 * scale, rgb)
    }

    pub fn stroke(x: i64, y: i64, x2: i64, y2: i64, rgb: i64) -> Self {
        if x.max(x2) < 0
            || x.min(x2) >= width as i64
            || y.max(y2) < 0
            || y.min(y2) >= height as i64
            || [x, y, x2, y2]
                .into_iter()
                .any(|v| i16::try_from(v).is_err())
        {
            return Self::empty;
        }
        if y > y2 {
            Self::new(line, x2, y2, x, y, rgb)
        } else {
            Self::new(line, x, y, x2, y2, rgb)
        }
    }

    fn paint(&self, row: i64, pixels: &mut scanline) {
        let top = i64::from(self.y);
        let bottom = i64::from(self.bottom);
        let end = i64::from(self.end);
        let x = i64::from(self.x);
        let glyph = (32..=126).contains(&self.tag);
        if row < top - if glyph { end } else { 0 }
            || row > bottom
            || (row == bottom && self.tag != line)
        {
            return;
        }
        match self.tag {
            rect => self.span(pixels, x, end),
            line => self.paint_line(pixels, row - top),
            round..=255 => self.paint_round(pixels, row, i64::from(self.tag - round)),
            byte => uniscreen_type::paint_glyph(pixels, x, row - top, end, byte, self.colour),
        }
    }

    fn span(&self, pixels: &mut scanline, left: i64, right: i64) {
        let left = left.max(0);
        let right = right.min(width as i64);
        if left < right {
            for pixel in pixels[left as usize * 3..right as usize * 3].chunks_exact_mut(3) {
                pixel.copy_from_slice(&self.colour);
            }
        }
    }

    fn sample(&self, pixels: &mut scanline, x: i64, coverage: u32) {
        if coverage == 0 || !(0..width as i64).contains(&x) {
            return;
        }
        let alpha = (coverage * 255 + 8) / 16;
        let offset = x as usize * 3;
        for (dst, src) in pixels[offset..offset + 3].iter_mut().zip(self.colour) {
            *dst = mix(*dst, src, alpha);
        }
    }

    fn paint_round(&self, pixels: &mut scanline, row: i64, radius: i64) {
        let left = i64::from(self.x);
        let right = i64::from(self.end);
        let inset = (row - i64::from(self.y)).min(i64::from(self.bottom) - 1 - row);
        if inset >= radius {
            self.span(pixels, left, right);
            return;
        }
        // Opposite corners share the same coverage. Test the nearest and
        // furthest points first, then sample only the circle boundary.
        let r2 = (8 * radius).pow(2);
        let y = (radius - inset) * 8;
        for offset in 0..radius {
            let x = (radius - offset) * 8;
            if (x - 1).pow(2) + (y - 1).pow(2) <= r2 {
                self.span(pixels, left + offset, right - offset);
                return;
            }
            if (x - 7).pow(2) + (y - 7).pow(2) > r2 {
                continue;
            }
            let mut coverage = 0;
            for sy in [1, 3, 5, 7] {
                for sx in [1, 3, 5, 7] {
                    coverage += u32::from((x - sx).pow(2) + (y - sy).pow(2) <= r2);
                }
            }
            self.sample(pixels, left + offset, coverage);
            self.sample(pixels, right - offset - 1, coverage);
        }
        self.span(pixels, left + radius, right - radius);
    }

    fn paint_line(&self, pixels: &mut scanline, row: i64) {
        let x = i64::from(self.x);
        let end = i64::from(self.end);
        let dx = end - x;
        let dy = i64::from(self.bottom) - i64::from(self.y);
        if dy == 0 || dx == 0 {
            self.span(pixels, x.min(end), x.max(end) + 1);
            return;
        }
        // A pixel can intersect this one-pixel stroke only within one
        // projected row of the centre line. Clip before sampling. For i16
        // endpoints, all signed cross-products and lengths fit in i64.
        let at = x + row * dx / dy;
        let pad = dx.abs() / dy + 2;
        let start = (at - pad).max(x.min(end)).max(0);
        let stop = (at + pad).min(x.max(end)).min(width as i64 - 1);
        let threshold = (16 * (dx * dx + dy * dy)).isqrt();
        for col in start..=stop {
            let distance = ((col - x) * dy - row * dx) * 8;
            let mut coverage = 0;
            for sy in [-3, -1, 1, 3] {
                for sx in [-3, -1, 1, 3] {
                    coverage += u32::from((distance + sx * dy - sy * dx).abs() <= threshold);
                }
            }
            self.sample(pixels, col, coverage);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn pixel(row: &scanline, x: usize) -> [u8; 3] {
        row[x * 3..x * 3 + 3].try_into().unwrap()
    }

    #[test]
    fn opacity_applies_once_to_the_group_and_its_clip_is_half_open() {
        let ops = [
            primitive::rectangle(0, 0, 1024, 768, 0x0000ff),
            primitive::rectangle(0, 0, 8, 8, 0xff0000),
            primitive::rectangle(4, 0, 4, 8, 0x00ff00),
            primitive::rectangle(0, 0, 1024, 768, 0xffffff),
        ];
        let mut layers = composition::new();
        assert!(layers.begin(1, 2, 3, 6, 5, 128));
        assert!(layers.begin(3, 0, 0, 1024, 768, 0));
        let mut pixels = [123; width * 3];
        for y in 0..10 {
            layers.paint(y, &ops, &mut pixels);
            for x in 0..10 {
                let want = match (x, y) {
                    (2..=3, 3..=7) => [128, 0, 127],
                    (4..=7, 3..=7) => [0, 128, 127],
                    _ => [0, 0, 255],
                };
                assert_eq!(pixel(&pixels, x), want, "({x},{y})");
            }
        }
    }

    #[test]
    fn clipped_layers_do_not_leak_ink_or_stale_data() {
        let ops = [
            primitive::rectangle(0, 0, 1024, 768, 0x123456),
            primitive::character(0, 0, 2, 0xffffff, i64::from(b'R')),
            primitive::stroke(-10, 3, 80, 9, 0x657321),
            primitive::rounded(-3, -1, 14, 13, 4, 0x087654),
            primitive::empty,
        ];
        let mut layers = composition::new();
        assert!(layers.begin(0, 0, 0, 1024, 768, 255));
        assert!(layers.begin(1, 2, 4, 8, 10, 255));
        assert!(layers.begin(4, 0, 0, 40, 30, 173));
        for y in 0..18 {
            let mut clipped = [255; width * 3];
            let mut full = [0; width * 3];
            layers.paint(y, &ops, &mut clipped);
            composition::new().paint(y, &ops, &mut full);
            for x in 0..width {
                let want = if (2..10).contains(&x) && (4..14).contains(&y) {
                    pixel(&full, x)
                } else {
                    [0x12, 0x34, 0x56]
                };
                assert_eq!(pixel(&clipped, x), want, "({x},{y})");
            }
        }
    }

    #[test]
    fn list_and_layer_limits_are_independent() {
        let mut layers = composition::new();
        let ops = [primitive::rectangle(0, 0, 1, 1, 0xfefdfc); capacity];
        assert!(!layers.begin(capacity + 1, 0, 0, 1, 1, 255));
        for i in 0..layer_capacity {
            assert!(layers.begin(i, 0, 0, 1, 1, 255));
        }
        assert!(!layers.begin(layer_capacity, 0, 0, 1, 1, 255));
        let mut pixels = [0; width * 3];
        layers.paint(0, &ops, &mut pixels);
        assert_eq!(pixel(&pixels, 0), [254, 253, 252]);
        assert_eq!(pixel(&pixels, 1), [0; 3]);
        composition::new().paint(0, &[], &mut pixels);
        assert!(pixels.iter().all(|&c| c == 0));
    }

    #[test]
    fn rounded_clip_preserves_corner_centres_and_fractional_edges() {
        for radius in [1, 2, 5, 9, 128] {
            let full = primitive::rounded(0, 0, 21, 19, radius, 0xffffff);
            for (dx, dy) in [(0, 0), (3, 1), (13, 17), (20, 18)] {
                let clipped = primitive::rounded(-dx, -dy, 21, 19, radius, 0xffffff);
                for y in 0..19 {
                    let mut original = [0; width * 3];
                    let mut cropped = [0; width * 3];
                    full.paint(y + dy, &mut original);
                    clipped.paint(y, &mut cropped);
                    assert_eq!(
                        cropped[..63],
                        original[3 * dx as usize..3 * dx as usize + 63]
                    );
                }
            }
        }
        let mut row = [0; width * 3];
        primitive::rounded(0, 0, 32, 16, 6, 0xffffff).paint(0, &mut row);
        assert_eq!(pixel(&row, 0), [0; 3]);
        assert_eq!(pixel(&row, 6), [255; 3]);
        assert!(row[..18].iter().any(|&value| (1..255).contains(&value)));
        for x in 0..16 {
            assert_eq!(pixel(&row, x), pixel(&row, 31 - x));
        }
    }

    #[test]
    fn line_coverage_agrees_with_exhaustive_subpixel_distances() {
        // No span narrowing in this oracle. It also traverses each line in
        // both directions and includes endpoints exactly on a screen edge.
        for dx in [-27_i64, -5, 1, 4, 19, 38] {
            for dy in [1_i64, 3, 9, 21] {
                let start = 9;
                let end = start + dx;
                let a = primitive::stroke(start, 0, end, dy, 0xffffff);
                let b = primitive::stroke(end, dy, start, 0, 0xffffff);
                for row in 0..=dy {
                    let mut before = [0; width * 3];
                    let mut after = [0; width * 3];
                    a.paint(row, &mut before);
                    b.paint(row, &mut after);
                    assert_eq!(before, after);
                    for col in 0..50 {
                        let mut hits = 0;
                        if (start.min(end)..=start.max(end)).contains(&col) {
                            for sy in [-3, -1, 1, 3] {
                                for sx in [-3, -1, 1, 3] {
                                    let cross = ((col - start) * 8 + sx) * dy - (row * 8 + sy) * dx;
                                    hits += u32::from(cross * cross <= 16 * (dx * dx + dy * dy));
                                }
                            }
                        }
                        assert_eq!(
                            pixel(&before, col as usize),
                            [((hits * 255 + 8) / 16) as u8; 3]
                        );
                    }
                }
            }
        }
    }

    #[test]
    fn empty_and_extreme_geometry_cannot_wrap_onto_the_surface() {
        let mut pixels = [73; width * 3];
        for op in [
            primitive::rounded(i64::MAX, 0, i64::MAX, 8, 5, 0xffffff),
            primitive::rectangle(i64::MIN, 0, i64::MAX, 6, 0xffffff),
            primitive::rounded(0, 12, 8, -6, 2, 0xffffff),
            primitive::stroke(i64::MIN, 0, i64::MAX, 6, 0xffffff),
            primitive::character(0, i64::MAX, 12, 0xffffff, 84),
        ] {
            op.paint(3, &mut pixels);
        }
        assert_eq!(pixels, [73; width * 3]);
        primitive::stroke(-1, 3, 1024, 3, 0x123456).paint(3, &mut pixels);
        assert!(pixels.chunks_exact(3).all(|p| p == [0x12, 0x34, 0x56]));
    }
}
