use crate::boot_omen::{color_channel, framebuffer_info};
use core::ptr;

#[derive(Clone, Copy)]
struct color {
    red: u8,
    green: u8,
    blue: u8,
}

impl color {
    const fn rgb(red: u8, green: u8, blue: u8) -> Self {
        Self { red, green, blue }
    }
}

const background: color = color::rgb(222, 230, 237);
const highlight: color = color::rgb(250, 252, 254);
const shadow: color = color::rgb(170, 184, 196);
const surface: color = color::rgb(224, 232, 239);
const border: color = color::rgb(78, 91, 106);
const ink: color = color::rgb(22, 31, 43);
const muted_ink: color = color::rgb(61, 76, 92);
const accent: color = color::rgb(91, 70, 246);

/// Draw the first human-facing surface from the same boot milestone represented
/// by the machine-readable serial events.
///
/// # Safety
///
/// `info` must name the unique writable framebuffer supplied by the bootloader.
pub unsafe fn draw_boot_surface(info: framebuffer_info) {
    let Some(byte_len) = info.pitch.checked_mul(info.height) else {
        return;
    };
    // SAFETY: The caller guarantees exclusive access to the validated aperture
    // for its full pitch-by-height extent.
    let mut canvas = unsafe { canvas::new(info.address as *mut u8, byte_len, info) };
    canvas.clear(background);

    if info.width < 160 || info.height < 100 {
        return;
    }

    let panel_width = (info.width * 3 / 4).clamp(140, 840);
    let panel_height = (info.height / 2).clamp(90, 420);
    let panel_x = (info.width - panel_width) / 2;
    let panel_y = (info.height - panel_height) / 2;
    let depth = (info.width.min(info.height) / 90).clamp(3, 10);
    let radius = (panel_height / 12).clamp(8, 28);

    canvas.fill_rounded_rect(
        panel_x.saturating_sub(depth),
        panel_y.saturating_sub(depth),
        panel_width,
        panel_height,
        radius,
        highlight,
    );
    canvas.fill_rounded_rect(
        panel_x + depth,
        panel_y + depth,
        panel_width,
        panel_height,
        radius,
        shadow,
    );
    canvas.fill_rounded_rect(panel_x, panel_y, panel_width, panel_height, radius, border);
    canvas.fill_rounded_rect(
        panel_x + 2,
        panel_y + 2,
        panel_width.saturating_sub(4),
        panel_height.saturating_sub(4),
        radius.saturating_sub(2),
        surface,
    );

    let badge_size = (panel_height / 5).clamp(26, 72);
    let badge_x = panel_x + (panel_width - badge_size) / 2;
    let badge_y = panel_y + panel_height / 8;
    canvas.fill_rounded_rect(
        badge_x.saturating_sub(depth / 2),
        badge_y.saturating_sub(depth / 2),
        badge_size,
        badge_size,
        badge_size / 3,
        highlight,
    );
    canvas.fill_rounded_rect(
        badge_x + depth / 2,
        badge_y + depth / 2,
        badge_size,
        badge_size,
        badge_size / 3,
        shadow,
    );
    canvas.fill_rounded_rect(
        badge_x,
        badge_y,
        badge_size,
        badge_size,
        badge_size / 3,
        accent,
    );

    let badge_scale = (badge_size / 10).max(2);
    canvas.draw_text_centered(
        "A",
        badge_y + (badge_size - 7 * badge_scale) / 2,
        badge_scale,
        highlight,
    );

    let title_scale = (panel_width / 100).clamp(2, 7);
    let title_y = badge_y + badge_size + panel_height / 12;
    canvas.draw_text_centered("ANOMALOUS", title_y, title_scale, ink);

    let subtitle_scale = title_scale.saturating_sub(2).max(1);
    let subtitle_y = title_y + 7 * title_scale + panel_height / 12;
    canvas.draw_text_centered("PEOPLE + MACHINES", subtitle_y, subtitle_scale, muted_ink);

    let status_scale = subtitle_scale.max(1);
    let status_y = panel_y + panel_height.saturating_sub(7 * status_scale + panel_height / 10);
    canvas.draw_text_centered("BOOT READY", status_y, status_scale, accent);
}

/// Present a legible status when no packed-pixel framebuffer is available.
pub fn draw_text_fallback() {
    const vga_text: *mut u16 = 0xb8000 as *mut u16;
    for cell in 0..(80 * 25) {
        // SAFETY: The bootstrap identity maps VGA text memory, and each loop
        // iteration writes a distinct cell inside the 80x25 aperture.
        unsafe { ptr::write_volatile(vga_text.add(cell), 0x0720) };
    }
    write_vga_line(vga_text, 9, 31, b"ANOMALOUS", 0x0f);
    write_vga_line(vga_text, 11, 27, b"PEOPLE + MACHINES", 0x07);
    write_vga_line(vga_text, 14, 35, b"BOOT READY", 0x0d);
}

fn write_vga_line(target: *mut u16, row: usize, column: usize, text: &[u8], attribute: u8) {
    for (offset, byte) in text.iter().copied().enumerate() {
        let cell = u16::from(byte) | (u16::from(attribute) << 8);
        // SAFETY: Callers use fixed text that remains inside the 80x25 aperture.
        unsafe { ptr::write_volatile(target.add(row * 80 + column + offset), cell) };
    }
}

struct canvas {
    buffer: *mut u8,
    buffer_len: usize,
    info: framebuffer_info,
}

impl canvas {
    /// Create a drawing surface over a memory-mapped framebuffer.
    ///
    /// # Safety
    ///
    /// `buffer` must remain writable and exclusively owned for `buffer_len`
    /// bytes for the lifetime of this value.
    unsafe fn new(buffer: *mut u8, buffer_len: usize, info: framebuffer_info) -> Self {
        Self {
            buffer,
            buffer_len,
            info,
        }
    }

    fn clear(&mut self, color: color) {
        self.fill_rect(0, 0, self.info.width, self.info.height, color);
    }

    fn fill_rect(&mut self, x: usize, y: usize, width: usize, height: usize, color: color) {
        let end_x = x.saturating_add(width).min(self.info.width);
        let end_y = y.saturating_add(height).min(self.info.height);
        for pixel_y in y..end_y {
            for pixel_x in x..end_x {
                self.set_pixel(pixel_x, pixel_y, color);
            }
        }
    }

    #[allow(clippy::too_many_arguments)]
    fn fill_rounded_rect(
        &mut self,
        x: usize,
        y: usize,
        width: usize,
        height: usize,
        radius: usize,
        color: color,
    ) {
        let end_x = x.saturating_add(width).min(self.info.width);
        let end_y = y.saturating_add(height).min(self.info.height);
        let radius = radius.min(width / 2).min(height / 2);
        let radius_squared = radius.saturating_mul(radius);

        for pixel_y in y..end_y {
            for pixel_x in x..end_x {
                let local_x = pixel_x - x;
                let local_y = pixel_y - y;
                let corner_x = if local_x < radius {
                    radius - local_x
                } else if local_x >= width.saturating_sub(radius) {
                    local_x - width.saturating_sub(radius - 1)
                } else {
                    0
                };
                let corner_y = if local_y < radius {
                    radius - local_y
                } else if local_y >= height.saturating_sub(radius) {
                    local_y - height.saturating_sub(radius - 1)
                } else {
                    0
                };

                if corner_x == 0
                    || corner_y == 0
                    || corner_x.saturating_mul(corner_x) + corner_y.saturating_mul(corner_y)
                        <= radius_squared
                {
                    self.set_pixel(pixel_x, pixel_y, color);
                }
            }
        }
    }

    fn draw_text_centered(&mut self, text: &str, y: usize, scale: usize, color: color) {
        let width = text_width(text, scale);
        let x = self.info.width.saturating_sub(width) / 2;
        self.draw_text(text, x, y, scale, color);
    }

    fn draw_text(&mut self, text: &str, mut x: usize, y: usize, scale: usize, color: color) {
        for character in text.chars() {
            let rows = glyph(character);
            for (row_index, row) in rows.into_iter().enumerate() {
                for column in 0..5 {
                    if row & (1 << (4 - column)) != 0 {
                        self.fill_rect(
                            x + column * scale,
                            y + row_index * scale,
                            scale,
                            scale,
                            color,
                        );
                    }
                }
            }
            x = x.saturating_add(6 * scale);
        }
    }

    fn set_pixel(&mut self, x: usize, y: usize, color: color) {
        if x >= self.info.width || y >= self.info.height {
            return;
        }
        let bytes_per_pixel = usize::from(self.info.bits_per_pixel).div_ceil(8);
        let index = y
            .saturating_mul(self.info.pitch)
            .saturating_add(x.saturating_mul(bytes_per_pixel));
        let end = index.saturating_add(bytes_per_pixel);
        if end > self.buffer_len || bytes_per_pixel > 4 {
            return;
        }

        let packed = encode_channel(color.red, self.info.red)
            | encode_channel(color.green, self.info.green)
            | encode_channel(color.blue, self.info.blue);
        for offset in 0..bytes_per_pixel {
            let byte = (packed >> (offset * 8)) as u8;
            // SAFETY: `index..end` was checked against the unique framebuffer
            // aperture supplied to `canvas::new`. Volatile stores preserve MMIO
            // writes until the VM subsystem establishes explicit cache policy.
            unsafe { ptr::write_volatile(self.buffer.add(index + offset), byte) };
        }
    }
}

fn encode_channel(value: u8, channel: color_channel) -> u32 {
    let bits = channel.size.min(16);
    if bits == 0 || channel.position >= 32 {
        return 0;
    }
    let maximum = (1u32 << bits) - 1;
    let scaled = (u32::from(value) * maximum + 127) / 255;
    scaled.checked_shl(u32::from(channel.position)).unwrap_or(0)
}

fn text_width(text: &str, scale: usize) -> usize {
    text.chars()
        .count()
        .saturating_mul(6 * scale)
        .saturating_sub(scale)
}

fn glyph(character: char) -> [u8; 7] {
    match character {
        'A' => [
            0b01110, 0b10001, 0b10001, 0b11111, 0b10001, 0b10001, 0b10001,
        ],
        'B' => [
            0b11110, 0b10001, 0b10001, 0b11110, 0b10001, 0b10001, 0b11110,
        ],
        'C' => [
            0b01111, 0b10000, 0b10000, 0b10000, 0b10000, 0b10000, 0b01111,
        ],
        'D' => [
            0b11110, 0b10001, 0b10001, 0b10001, 0b10001, 0b10001, 0b11110,
        ],
        'E' => [
            0b11111, 0b10000, 0b10000, 0b11110, 0b10000, 0b10000, 0b11111,
        ],
        'H' => [
            0b10001, 0b10001, 0b10001, 0b11111, 0b10001, 0b10001, 0b10001,
        ],
        'I' => [
            0b11111, 0b00100, 0b00100, 0b00100, 0b00100, 0b00100, 0b11111,
        ],
        'L' => [
            0b10000, 0b10000, 0b10000, 0b10000, 0b10000, 0b10000, 0b11111,
        ],
        'M' => [
            0b10001, 0b11011, 0b10101, 0b10101, 0b10001, 0b10001, 0b10001,
        ],
        'N' => [
            0b10001, 0b11001, 0b10101, 0b10011, 0b10001, 0b10001, 0b10001,
        ],
        'O' => [
            0b01110, 0b10001, 0b10001, 0b10001, 0b10001, 0b10001, 0b01110,
        ],
        'P' => [
            0b11110, 0b10001, 0b10001, 0b11110, 0b10000, 0b10000, 0b10000,
        ],
        'R' => [
            0b11110, 0b10001, 0b10001, 0b11110, 0b10100, 0b10010, 0b10001,
        ],
        'S' => [
            0b01111, 0b10000, 0b10000, 0b01110, 0b00001, 0b00001, 0b11110,
        ],
        'T' => [
            0b11111, 0b00100, 0b00100, 0b00100, 0b00100, 0b00100, 0b00100,
        ],
        'U' => [
            0b10001, 0b10001, 0b10001, 0b10001, 0b10001, 0b10001, 0b01110,
        ],
        'Y' => [
            0b10001, 0b10001, 0b01010, 0b00100, 0b00100, 0b00100, 0b00100,
        ],
        '+' => [
            0b00000, 0b00100, 0b00100, 0b11111, 0b00100, 0b00100, 0b00000,
        ],
        _ => [0; 7],
    }
}
