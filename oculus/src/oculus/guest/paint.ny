# Guest instruments use pixel coordinates throughout, including previews.
module oculus.guest.paint

import oculus.guest.draw

fn digits(value: i64) -> i64
    let mut n: i64 = 1
    let mut left = value
    while left >= 10 do
        left = left / 10
        n = n + 1
    end while
    return n
end fn

fn reading(x: i64, y: i64, title: text, value: i64)
    label(x, y, 1, dim(), title)
    number(x, y + 18, 3, ink(), value)
end fn

# A scale drawing of this card's bounds. The diagonal and its extensions
# follow the same aspect ratio when a split becomes a full stage.
pub fn paint_geometry(x: i64, y: i64, w: i64, h: i64)
    label(x + 24, y + 22, 2, ink(), "GEOMETRY")
    label(x + w - 60, y + 25, 1, dim(), "PIXELS")
    let mut high = h - 166
    let mut wide = high * w / h
    if wide > w - 96 then
        wide = w - 96
        high = wide * h / w
    end if
    let l = x + (w - wide) / 2
    let t = y + 64 + (h - 166 - high) / 2
    let r = l + wide - 1
    let b = t + high - 1
    box(l, t, wide, high, field())
    stroke(l - 9, t, r + 9, t, rule())
    stroke(l - 9, b, r + 9, b, rule())
    stroke(l, t - 9, l, b + 9, rule())
    stroke(r, t - 9, r, b + 9, rule())
    let mut i: i64 = 1
    while i < 4 do
        let dx = wide * i / 4
        let dy = high * i / 4
        box(l + dx, t, 1, 6, dim())
        box(l + dx, b - 5, 1, 6, dim())
        box(l, t + dy, 6, 1, dim())
        box(r - 5, t + dy, 6, 1, dim())
        i = i + 1
    end while
    stroke(l + 9, b - 9, r - 9, t + 9, accent())
    stroke(l + 9, b - 9, l + 9, b - 24, accent())
    stroke(l + 9, b - 9, l + 24, b - 9, accent())
    stroke(r - 9, t + 9, r - 9, t + 24, accent())
    stroke(r - 9, t + 9, r - 24, t + 9, accent())
    let first = x + 28
    let step = (w - 40) / 4
    let row = y + h - 67
    reading(first, row, "X", x)
    reading(first + step, row, "Y", y)
    reading(first + step * 2, row, "WIDTH", w)
    reading(first + step * 3, row, "HEIGHT", h)
end fn

# The counter and make code share an optically centred decimal readout.
fn large_number(x: i64, y: i64, w: i64, h: i64, value: i64)
    let mut scale = (h - 160) / 9
    if scale > 12 then scale = 12 end if
    let cells = digits(value) * 6 - 1
    if cells * scale > w - 56 then scale = (w - 56) / cells end if
    number(x + (w - cells * scale) / 2, y + (h - 7 * scale) / 2 - 30, scale, ink(), value)
end fn

pub fn paint_session(x: i64, y: i64, w: i64, h: i64, events: i64)
    label(x + 24, y + 22, 2, ink(), "SESSION")
    label(x + w - 126, y + 25, 1, dim(), "GUEST  1024 X 768")
    large_number(x, y, w, h, events)
    label(x + w / 2 - 72, y + h / 2 + 34, 2, dim(), "INPUT EVENTS")
    # Show exactly the low sixteen bits, most significant on the left.
    # A gap between nibbles keeps the strip legible as the counter turns.
    let base = y + h - 64
    let mut bit: i64 = 0
    while bit < 16 do
        let left = x + 24 + bit * (w - 72) / 16 + (bit / 4) * 8
        let right = x + 24 + (bit + 1) * (w - 72) / 16 + (bit / 4) * 8
        let mut colour = rule()
        if ((events >> (15 - bit)) & 1) != 0 then colour = accent() end if
        box(left, base, right - left - 3, 13, colour)
        bit = bit + 1
    end while
    label(x + 24, base + 27, 1, dim(), "LOW 16 BITS")
end fn

pub fn paint_pointer(x: i64, y: i64, w: i64, h: i64, px: i64, py: i64)
    label(x + 24, y + 22, 2, ink(), "POINTER")
    label(x + w - 84, y + 25, 1, dim(), "1024 X 768")
    let mut unit = (w - 80) / 4
    if 3 * unit > h - 150 then unit = (h - 150) / 3 end if
    let l = x + w / 2 - 2 * unit
    let t = y + 56 + (h - 150 - 3 * unit) / 2
    let wide = unit * 4
    let high = unit * 3
    box(l, t, wide, high, field())
    corners(l, t, wide, high, dim())
    let mut i: i64 = 1
    while i < 8 do
        let mut j: i64 = 1
        while j < 6 do
            box(l + i * unit / 2, t + j * unit / 2, 2, 2, rule())
            j = j + 1
        end while
        i = i + 1
    end while
    let mut available: i64 = 1
    if px < 0 then available = 0 end if
    if py < 0 then available = 0 end if
    if px >= 1024 then available = 0 end if
    if py >= 768 then available = 0 end if
    if available == 0 then
        label(l, y + h - 54, 2, dim(), "NO POSITION")
        return
    end if
    let cx = l + px * (wide - 1) / 1023
    let cy = t + py * (high - 1) / 767
    stroke(l, cy, l + wide - 1, cy, dim())
    stroke(cx, t, cx, t + high - 1, dim())
    box(cx - 5, cy - 5, 11, 11, field())
    box(cx - 3, cy - 3, 7, 7, accent())
    reading(l, y + h - 67, "X", px)
    reading(l + wide / 2, y + h - 67, "Y", py)
end fn

fn modifier(x: i64, y: i64, title: text, pressed: i64)
    let mut colour = dim()
    if pressed != 0 then colour = accent() end if
    box(x, y, 6, 6, colour)
    label(x + 14, y - 4, 2, colour, title)
end fn

pub fn paint_keyboard(x: i64, y: i64, w: i64, h: i64, last: i64)
    label(x + 24, y + 22, 2, ink(), "KEYBOARD")
    label(x + w - 54, y + 25, 1, dim(), "SET 1")
    let mid = x + w / 2
    let mut code = last & 127
    if last < 0 then code = 0 end if
    if code == 0 then
        label(mid - 90, y + h / 2 - 12, 2, dim(), "NO KEY RECEIVED")
        return
    end if
    large_number(x, y, w, h, code)
    label(mid - 84, y + h / 2 + 34, 2, dim(), "LAST MAKE CODE")
    let base = y + h - 47
    let step = (w - 32) / 4
    modifier(x + 24, base, "SHIFT", last & 256)
    modifier(x + 24 + step, base, "CTRL", last & 512)
    modifier(x + 24 + step * 2, base, "ALT", last & 1024)
    modifier(x + 24 + step * 3, base, "EXT", last & 128)
end fn
