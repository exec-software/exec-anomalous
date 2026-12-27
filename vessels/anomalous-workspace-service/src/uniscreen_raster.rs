//! A bounded display list, replayed in paint order into one RGB8 row.
//! Storage belongs to the workspace task. No frame-sized allocation or
//! reference to the supervisor's staging area crosses the bridge.

#[path = "../../../crates/anomalous-desktop-compositor/src/font.rs"]
mod font;

pub const width: usize = 1024;
pub const height: usize = 768;
pub const capacity: usize = 1792;
const rect: u8 = 0;
const line: u8 = 1;

// For a rectangle these are exclusive right/bottom bounds. For a line
// they are inclusive endpoints. Printable tags select a font character
// and use the third coordinate for scale.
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
            x: i16::try_from(x).unwrap(),
            y: i16::try_from(y).unwrap(),
            end: i16::try_from(end).unwrap(),
            bottom: i16::try_from(bottom).unwrap(),
            colour: [r, g, b],
            tag,
        }
    }

    pub fn rectangle(x: i64, y: i64, w: i64, h: i64, rgb: i64) -> Self {
        let right = x.saturating_add(w).clamp(0, width as i64);
        let bottom = y.saturating_add(h).clamp(0, height as i64);
        Self::new(
            rect,
            x.clamp(0, right),
            y.clamp(0, bottom),
            right,
            bottom,
            rgb,
        )
    }

    pub fn character(x: i64, y: i64, scale: i64, rgb: i64, ascii: i64) -> Self {
        if !(32..=126).contains(&ascii) || !(1..=12).contains(&scale) {
            return Self::empty;
        }
        if x <= -5 * scale || x >= width as i64 || y <= -7 * scale || y >= height as i64 {
            return Self::empty;
        }
        Self::new(ascii as u8, x, y, scale, y + 7 * scale, rgb)
    }

    pub fn stroke(x: i64, y: i64, x2: i64, y2: i64, rgb: i64) -> Self {
        if x.max(x2) < 0 || x.min(x2) >= width as i64 || y.max(y2) < 0 || y.min(y2) >= height as i64
        {
            return Self::empty;
        }
        if y > y2 {
            Self::new(line, x2, y2, x, y, rgb)
        } else {
            Self::new(line, x, y, x2, y2, rgb)
        }
    }

    pub fn paint(&self, row: i64, pixels: &mut [u8; width * 3]) {
        let top = i64::from(self.y);
        let bottom = i64::from(self.bottom);
        if row < top || row > bottom || (row == bottom && self.tag != line) {
            return;
        }
        let x = i64::from(self.x);
        let end = i64::from(self.end);
        let mut span = |left: i64, right: i64| {
            let left = left.clamp(0, width as i64) as usize;
            let right = right.clamp(0, width as i64) as usize;
            if left < right {
                for pixel in pixels[3 * left..3 * right].chunks_exact_mut(3) {
                    pixel.copy_from_slice(&self.colour);
                }
            }
        };
        match self.tag {
            rect => span(x, end),
            line => {
                let (left, right) = line_span(x, end, bottom - top, row - top);
                span(left, right);
            }
            byte => {
                let scale = end;
                let bits = font::glyph(char::from(byte))[((row - top) / scale) as usize];
                for col in 0..5 {
                    if bits & (16 >> col) != 0 {
                        span(x + col * scale, x + (col + 1) * scale);
                    }
                }
            }
        }
    }
}

// Compute the set of samples of an inclusive, nearest-pixel line on this
// row directly. Even a shallow line costs one span per intersected row.
// Inputs originate from i16 endpoints, so all products fit in i64.
fn line_span(x: i64, end: i64, dy: i64, row: i64) -> (i64, i64) {
    if dy == 0 {
        return (x.min(end), x.max(end) + 1);
    }
    let dx = (end - x).abs();
    let sign = (end - x).signum();
    if dy >= dx {
        let at = x + sign * ((row * dx + dy / 2) / dy);
        return (at, at + 1);
    }
    // Invert floor((step * dy + dx / 2) / dx) at both row boundaries.
    let first = |r: i64| ((r * dx - dx / 2 + dy - 1) / dy).clamp(0, dx + 1);
    let left = first(row);
    let right = first(row + 1);
    if sign > 0 {
        (x + left, x + right)
    } else {
        (x - right + 1, x - left + 1)
    }
}
