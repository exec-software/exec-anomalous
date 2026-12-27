# The only surface operations of the freestanding presenter. The workspace
# adapter stages a bounded display list and acknowledges the final row.
module oculus.guest.draw

@interop("host")
fn exec_anomalous_vessel_workspace_advance(ascii: i64, size: i64) -> i64
end fn
@interop("host")
fn exec_anomalous_vessel_workspace_radial(x: i64, y: i64, rx: i64, ry: i64, colour: i64, alpha: i64) -> i64
end fn
@interop("host")
fn exec_anomalous_vessel_workspace_vignette(colour: i64, opacity: i64, start: i64) -> i64
end fn

@interop("host")
fn exec_anomalous_vessel_workspace_rect(x: i64, y: i64, w: i64, h: i64, colour: i64) -> i64
end fn
@interop("host")
fn exec_anomalous_vessel_workspace_glyph(x: i64, y: i64, size: i64, colour: i64, ascii: i64) -> i64
end fn
@interop("host")
fn exec_anomalous_vessel_workspace_line(x1: i64, y1: i64, x2: i64, y2: i64, colour: i64) -> i64
end fn
@interop("host")
fn exec_anomalous_vessel_workspace_byte(value: text, index: i64) -> i64
end fn
@interop("host")
fn exec_anomalous_vessel_workspace_layer(x: i64, y: i64, w: i64, h: i64, opacity: i64) -> i64
end fn
@interop("host")
fn exec_anomalous_vessel_workspace_round(x: i64, y: i64, w: i64, h: i64, radius: i64, colour: i64) -> i64
end fn

pub fn exec_anomalous_oculus_draw_layer(x: i64, y: i64, w: i64, h: i64, opacity: i64)
    let done = exec_anomalous_vessel_workspace_layer(x, y, w, h, opacity)
end fn

pub fn exec_anomalous_oculus_draw_rounded(x: i64, y: i64, w: i64, h: i64, radius: i64, colour: i64)
    let done = exec_anomalous_vessel_workspace_round(x, y, w, h, radius, colour)
end fn

let* light_mode: i64 = 0

pub fn exec_anomalous_oculus_theme_light() -> i64
    return light_mode
end fn

pub fn exec_anomalous_oculus_theme_switch()
    light_mode = 1 - light_mode
end fn

pub fn exec_anomalous_oculus_draw_box(x: i64, y: i64, w: i64, h: i64, colour: i64)
    let done = exec_anomalous_vessel_workspace_rect(x, y, w, h, colour)
end fn

pub fn exec_anomalous_oculus_draw_stroke(x: i64, y: i64, x2: i64, y2: i64, colour: i64)
    let done = exec_anomalous_vessel_workspace_line(x, y, x2, y2, colour)
end fn

pub fn exec_anomalous_oculus_draw_border(x: i64, y: i64, w: i64, h: i64, colour: i64)
    exec_anomalous_oculus_draw_box(x, y, w, 1, colour)
    exec_anomalous_oculus_draw_box(x, y + h - 1, w, 1, colour)
    exec_anomalous_oculus_draw_box(x, y, 1, h, colour)
    exec_anomalous_oculus_draw_box(x + w - 1, y, 1, h, colour)
end fn

pub fn exec_anomalous_oculus_draw_corners(x: i64, y: i64, w: i64, h: i64, colour: i64)
    let mut i: i64 = 0
    while i < 4 do
        let right = i % 2
        let low = i / 2
        exec_anomalous_oculus_draw_box(x + right * (w - 10), y + low * (h - 1), 10, 1, colour)
        exec_anomalous_oculus_draw_box(x + right * (w - 1), y + low * (h - 10), 1, 10, colour)
        i = i + 1
    end while
end fn

pub fn exec_anomalous_oculus_text_letter(x: i64, y: i64, size: i64, colour: i64, ascii: i64)
    if ascii <= 32 then return end if
    if ascii >= 127 then return end if
    let done = exec_anomalous_vessel_workspace_glyph(x, y, size, colour, ascii)
end fn

pub fn exec_anomalous_oculus_text_octet(value: text, index: i64) -> i64
    return exec_anomalous_vessel_workspace_byte(value, index)
end fn

# Antimatter Lambda theme.css. Compose each role independently so that
# all native instruments use the same day and night colour system.
pub fn exec_anomalous_oculus_theme_ink() -> i64
    if light_mode == 1 then return 0x484440 end if
    return 0xe8e5e0
end fn

pub fn exec_anomalous_oculus_theme_dim() -> i64
    if light_mode == 1 then return 0x96918a end if
    return 0x96928c
end fn

pub fn exec_anomalous_oculus_theme_accent() -> i64
    if light_mode == 1 then return 0x9e3a30 end if
    return 0xc44e3a
end fn

pub fn exec_anomalous_oculus_theme_field() -> i64
    if light_mode == 1 then return 0xeeebe5 end if
    return 0x2a2826
end fn

pub fn exec_anomalous_oculus_theme_edge() -> i64
    if light_mode == 1 then return 0xcec9c0 end if
    return 0x1c1a18
end fn

pub fn exec_anomalous_oculus_theme_line_tone() -> i64
    if light_mode == 1 then return 0x96918a end if
    return 0x78746e
end fn

pub fn exec_anomalous_oculus_theme_tint(foreground: i64, percent: i64) -> i64
    let mut shift: i64 = 0
    let mut rgb: i64 = 0
    while shift < 24 do
        let a = (exec_anomalous_oculus_theme_field() >> shift) & 255
        let b = (foreground >> shift) & 255
        rgb = rgb + (((a * (100 - percent) + b * percent + 50) / 100) << shift)
        shift = shift + 8
    end while
    return rgb
end fn

pub fn exec_anomalous_oculus_theme_rule() -> i64
    return exec_anomalous_oculus_theme_tint(exec_anomalous_oculus_theme_line_tone(), 30)
end fn

pub fn exec_anomalous_oculus_canvas_glow(x: i64, y: i64, rx: i64, ry: i64, colour: i64, alpha: i64)
    let done = exec_anomalous_vessel_workspace_radial(x, y, rx, ry, colour, alpha)
end fn

pub fn exec_anomalous_oculus_canvas_falloff()
    exec_anomalous_oculus_draw_layer(0, 0, 1024, 768, 255)
    let done = exec_anomalous_vessel_workspace_vignette(exec_anomalous_oculus_theme_edge(), 107 - light_mode * 30, 45)
end fn

# Preserve the fractional advance until each glyph origin is snapped.
pub fn exec_anomalous_oculus_text_advance(ascii: i64, size: i64) -> i64
    return exec_anomalous_vessel_workspace_advance(ascii, size)
end fn

pub fn exec_anomalous_oculus_text_measure(value: text, size: i64, spacing: i64) -> i64
    let mut i: i64 = 0
    let mut pen: i64 = 32
    while i < 96 do
        let ascii = exec_anomalous_oculus_text_octet(value, i)
        if ascii == 0 then return pen / 64 end if
        pen = pen + exec_anomalous_oculus_text_advance(ascii, size) + spacing
        i = i + 1
    end while
    return pen / 64
end fn

pub fn exec_anomalous_oculus_text_tracked(x: i64, y: i64, size: i64, colour: i64, value: text, spacing: i64)
    let mut i: i64 = 0
    let mut pen: i64 = 32
    while i < 96 do
        let ascii = exec_anomalous_oculus_text_octet(value, i)
        if ascii == 0 then return end if
        exec_anomalous_oculus_text_letter(x + pen / 64, y, size, colour, ascii)
        pen = pen + exec_anomalous_oculus_text_advance(ascii, size) + spacing
        i = i + 1
    end while
end fn

pub fn exec_anomalous_oculus_text_label(x: i64, y: i64, size: i64, colour: i64, value: text)
    exec_anomalous_oculus_text_tracked(x, y, size, colour, value, 0)
end fn

pub fn exec_anomalous_oculus_text_centred(x: i64, y: i64, size: i64, colour: i64, value: text)
    exec_anomalous_oculus_text_label(
        x - exec_anomalous_oculus_text_measure(value, size, 0) / 2, y, size, colour, value)
end fn

pub fn exec_anomalous_oculus_text_number(x: i64, y: i64, size: i64, colour: i64, value: i64)
    let mut digit: i64 = 1
    let mut pen: i64 = 32
    while value / digit >= 10 do
        digit = digit * 10
    end while
    while digit > 0 do
        let ascii = 48 + value / digit % 10
        exec_anomalous_oculus_text_letter(x + pen / 64, y, size, colour, ascii)
        pen = pen + exec_anomalous_oculus_text_advance(ascii, size)
        digit = digit / 10
    end while
end fn
