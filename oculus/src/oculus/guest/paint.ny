# Proportional type and 1px instrument geometry on a shared 1024x768 plane.
module oculus.guest.paint
import oculus.guest.draw

pub fn exec_anomalous_oculus_instrument_name(kind: i64) -> text
    if kind == 0 then return "GEOMETRY" end if
    if kind == 1 then return "SESSION" end if
    if kind == 2 then return "POINTER" end if
    return "KEYBOARD"
end fn

pub fn exec_anomalous_oculus_instrument_header(x: i64, y: i64, kind: i64)
    let name = exec_anomalous_oculus_instrument_name(kind)
    exec_anomalous_oculus_text_tracked(x + 22, y + 19, 11, exec_anomalous_oculus_theme_ink(), name, 85)
    let left = x + 22 + exec_anomalous_oculus_text_measure(name, 11, 85)
    exec_anomalous_oculus_text_label(left + 9, y + 19, 11, exec_anomalous_oculus_theme_dim(), "/")
    let mut unit = "PX"
    if kind == 1 then unit = "INPUT" end if
    if kind == 3 then unit = "SET 1" end if
    exec_anomalous_oculus_text_tracked(left + 23, y + 19, 11, exec_anomalous_oculus_theme_dim(), unit, 58)
end fn

fn exec_anomalous_oculus_instrument_reading(x: i64, y: i64, caption: text, value: i64)
    exec_anomalous_oculus_text_tracked(x, y, 10, exec_anomalous_oculus_theme_dim(), caption, 74)
    exec_anomalous_oculus_text_number(x, y + 19, 24, exec_anomalous_oculus_theme_ink(), value)
end fn

pub fn exec_anomalous_oculus_instrument_geometry(x: i64, y: i64, w: i64, h: i64)
    # Map the selected region back to the entire surface. Position and
    # extent track the same preview that drag commits, including splits.
    let mut unit = (h - 150) / 3
    if unit * 4 > w - 80 then unit = (w - 80) / 4 end if
    let wide = unit * 4
    let high = unit * 3
    let l = x + (w - wide) / 2
    let t = y + 49 + (h - 150 - high) / 2
    let a = l + x * wide / 1024
    let b = t + y * high / 768
    let c = w * wide / 1024
    let d = h * high / 768
    exec_anomalous_oculus_draw_border(l, t, wide, high, exec_anomalous_oculus_theme_rule())
    let mut i: i64 = 1
    while i < 16 do
        let mut j: i64 = 1
        while j < 12 do
            exec_anomalous_oculus_draw_box(
                l + i * unit / 4, t + j * unit / 4, 1, 1, exec_anomalous_oculus_theme_line_tone())
            j = j + 1
        end while
        i = i + 1
    end while
    exec_anomalous_oculus_draw_box(
        a, b, c, d, exec_anomalous_oculus_theme_tint(exec_anomalous_oculus_theme_accent(), 13))
    exec_anomalous_oculus_draw_border(
        a, b, c, d, exec_anomalous_oculus_theme_tint(exec_anomalous_oculus_theme_accent(), 55))
    exec_anomalous_oculus_draw_corners(a, b, c, d, exec_anomalous_oculus_theme_accent())
    let u = a + c / 2
    let v = b + d / 2
    exec_anomalous_oculus_draw_box(u - 4, v, 9, 1, exec_anomalous_oculus_theme_accent())
    exec_anomalous_oculus_draw_box(u, v - 4, 1, 9, exec_anomalous_oculus_theme_accent())
    let first = x + 28
    let step = (w - 32) / 4
    let row = y + h - 68
    exec_anomalous_oculus_instrument_reading(first, row, "X", x)
    exec_anomalous_oculus_instrument_reading(first + step, row, "Y", y)
    exec_anomalous_oculus_instrument_reading(first + step * 2, row, "WIDTH", w)
    exec_anomalous_oculus_instrument_reading(first + step * 3, row, "HEIGHT", h)
end fn

fn exec_anomalous_oculus_instrument_large_number(mid: i64, y: i64, width: i64, value: i64)
    let mut digits: i64 = 1
    let mut n = value
    while n >= 10 do
        digits = digits + 1
        n = n / 10
    end while
    let mut size: i64 = 48
    while digits * exec_anomalous_oculus_text_advance(48, size) > width * 64 do
        if size <= 10 then break end if
        size = size - 1
    end while
    exec_anomalous_oculus_text_number(
        mid - digits * exec_anomalous_oculus_text_advance(48, size) / 128, y - size * 357 / 1000, size,
        exec_anomalous_oculus_theme_ink(), value)
end fn

pub fn exec_anomalous_oculus_instrument_session(x: i64, y: i64, w: i64, h: i64, events: i64)
    let cx = x + w / 2
    let cy = y + h / 2 + 7
    let mut r = (h - 112) / 2
    if r > w / 2 - 45 then r = w / 2 - 45 end if
    # Fixed-point rotation through sixty intervals. The long mark is
    # moved by real input, once per event, without a wall clock.
    let mut dx: i64 = 0
    let mut dy: i64 = -1000000
    let mut i: i64 = 0
    while i < 60 do
        let nx = (dx * 994522 - dy * 104528) / 1000000
        let ny = (dy * 994522 + dx * 104528) / 1000000
        let mut length: i64 = 3
        let mut colour = exec_anomalous_oculus_theme_rule()
        if i % 5 == 0 then
            length = 8
            colour = exec_anomalous_oculus_theme_dim()
        end if
        if i == events % 60 then
            colour = exec_anomalous_oculus_theme_accent()
            length = 15
        end if
        exec_anomalous_oculus_draw_stroke(cx + dx * r / 1000000, cy + dy * r / 1000000,
               cx + dx * (r - length) / 1000000, cy + dy * (r - length) / 1000000, colour)
        let ring = r - 15
        exec_anomalous_oculus_draw_stroke(cx + dx * ring / 1000000, cy + dy * ring / 1000000,
               cx + nx * ring / 1000000, cy + ny * ring / 1000000, exec_anomalous_oculus_theme_rule())
        if i == events % 60 then
            exec_anomalous_oculus_draw_rounded(
                cx + dx * r / 1000000 - 2, cy + dy * r / 1000000 - 2, 5, 5, 2,
                exec_anomalous_oculus_theme_accent())
        end if
        dx = nx
        dy = ny
        i = i + 1
    end while
    # The caption is 85 px wide. Once the inner ring loses its padding,
    # move it below the dial and centre the count in the remaining circle.
    let mut number_y = cy - 9
    let mut caption_y = cy + 26
    if r < 76 then
        number_y = cy
        caption_y = cy + r + 16
    end if
    exec_anomalous_oculus_instrument_large_number(cx, number_y, r * 2 - 52, events)
    exec_anomalous_oculus_text_tracked(
        cx - exec_anomalous_oculus_text_measure("INPUT EVENTS", 10, 88) / 2, caption_y, 10,
        exec_anomalous_oculus_theme_dim(), "INPUT EVENTS", 88)
end fn

pub fn exec_anomalous_oculus_instrument_pointer(x: i64, y: i64, w: i64, h: i64, px: i64, py: i64)
    let mut unit = (w - 80) / 4
    if 3 * unit > h - 150 then unit = (h - 150) / 3 end if
    let l = x + w / 2 - 2 * unit
    let t = y + 49 + (h - 150 - 3 * unit) / 2
    let wide = unit * 4
    let high = unit * 3
    exec_anomalous_oculus_draw_corners(l, t, wide, high, exec_anomalous_oculus_theme_dim())
    let mut i: i64 = 1
    while i < 8 do
        let mut j: i64 = 1
        while j < 6 do
            exec_anomalous_oculus_draw_box(
                l + i * unit / 2, t + j * unit / 2, 2, 2, exec_anomalous_oculus_theme_rule())
            j = j + 1
        end while
        i = i + 1
    end while
    let cx = l + px * (wide - 1) / 1023
    let cy = t + py * (high - 1) / 767
    exec_anomalous_oculus_draw_stroke(l, cy, l + wide - 1, cy, exec_anomalous_oculus_theme_line_tone())
    exec_anomalous_oculus_draw_stroke(cx, t, cx, t + high - 1, exec_anomalous_oculus_theme_line_tone())
    exec_anomalous_oculus_canvas_glow(cx, cy, 25, 25, exec_anomalous_oculus_theme_accent(), 66)
    exec_anomalous_oculus_draw_rounded(cx - 5, cy - 5, 11, 11, 5, exec_anomalous_oculus_theme_field())
    exec_anomalous_oculus_draw_rounded(cx - 3, cy - 3, 7, 7, 3, exec_anomalous_oculus_theme_accent())
    # A four-digit X reading needs 55 px even when a short card has
    # shrunk the map to 104 px. Keep the Y column on the centre line.
    let middle = x + w / 2
    let mut first = l
    if first > middle - 68 then first = middle - 68 end if
    exec_anomalous_oculus_instrument_reading(first, y + h - 67, "X", px)
    exec_anomalous_oculus_instrument_reading(middle, y + h - 67, "Y", py)
end fn

fn exec_anomalous_oculus_instrument_modifier(x: i64, y: i64, name: text, pressed: i64)
    let mut colour = exec_anomalous_oculus_theme_dim()
    if pressed != 0 then colour = exec_anomalous_oculus_theme_accent() end if
    exec_anomalous_oculus_draw_rounded(x, y, 5, 5, 2, colour)
    exec_anomalous_oculus_text_tracked(x + 12, y - 1, 10, colour, name, 72)
end fn

pub fn exec_anomalous_oculus_instrument_keyboard(x: i64, y: i64, w: i64, h: i64, last: i64)
    let mid = x + w / 2
    let code = last & 127
    if code == 0 then
        exec_anomalous_oculus_text_centred(mid, y + h / 2 - 6, 14, exec_anomalous_oculus_theme_dim(), "Press a key")
    else
        exec_anomalous_oculus_instrument_large_number(mid, y + h / 2 - 10, w - 56, code)
        exec_anomalous_oculus_text_tracked(
            mid - exec_anomalous_oculus_text_measure("LAST MAKE CODE", 10, 88) / 2, y + h / 2 + 25, 10,
            exec_anomalous_oculus_theme_dim(), "LAST MAKE CODE", 88)
    end if
    let base = y + h - 47
    let step = (w - 32) / 4
    exec_anomalous_oculus_instrument_modifier(x + 24, base, "SHIFT", last & 256)
    exec_anomalous_oculus_instrument_modifier(x + 24 + step, base, "CTRL", last & 512)
    exec_anomalous_oculus_instrument_modifier(x + 24 + step * 2, base, "ALT", last & 1024)
    exec_anomalous_oculus_instrument_modifier(x + 24 + step * 3, base, "EXT", last & 128)
end fn
