# The only surface operations of the freestanding presenter. The workspace
# adapter stages a bounded display list and acknowledges the final row.
module oculus.guest.draw

@interop("host")
fn guest_rect(x: i64, y: i64, w: i64, h: i64, colour: i64) -> i64
end fn
@interop("host")
fn guest_glyph(x: i64, y: i64, scale: i64, colour: i64, ascii: i64) -> i64
end fn
@interop("host")
fn guest_line(x1: i64, y1: i64, x2: i64, y2: i64, colour: i64) -> i64
end fn
@interop("host")
fn guest_byte(value: text, index: i64) -> i64
end fn
@interop("host")
fn guest_layer(x: i64, y: i64, w: i64, h: i64, opacity: i64) -> i64
end fn
@interop("host")
fn guest_round(x: i64, y: i64, w: i64, h: i64, radius: i64, colour: i64) -> i64
end fn

pub fn layer(x: i64, y: i64, w: i64, h: i64, opacity: i64)
    let done = guest_layer(x, y, w, h, opacity)
end fn

pub fn rounded(x: i64, y: i64, w: i64, h: i64, radius: i64, colour: i64)
    let done = guest_round(x, y, w, h, radius, colour)
end fn

let* light_mode: i64 = 0

pub fn light() -> i64
    return light_mode
end fn

pub fn flip_theme()
    light_mode = 1 - light_mode
end fn

pub fn ink() -> i64
    if light_mode == 1 then return 0x242320 end if
    return 0xeeeae2
end fn

pub fn dim() -> i64
    if light_mode == 1 then return 0x64615b end if
    return 0xaaa7a2
end fn

pub fn accent() -> i64
    if light_mode == 1 then return 0xb63d04 end if
    return 0xff772c
end fn

pub fn panel() -> i64
    if light_mode == 1 then return 0xf8f7f4 end if
    return 0x1d222b
end fn

pub fn field() -> i64
    if light_mode == 1 then return 0xe9e7e2 end if
    return 0x10141b
end fn

pub fn rule() -> i64
    if light_mode == 1 then return 0xc9c5be end if
    return 0x414b5b
end fn

# A shadow is a separate composited layer, so overlap between the desk
# and inlay can never dim the text inside the foreground surface.
pub fn elevation(x: i64, y: i64, w: i64, h: i64)
    let mut amount: i64 = 46
    if light_mode == 1 then amount = 14 end if
    layer(x - 7, y, w + 14, h + 17, amount)
    rounded(x - 7, y + 2, w + 14, h + 14, 23, 0x000000)
    layer(x - 2, y, w + 4, h + 9, amount)
    rounded(x - 2, y + 3, w + 4, h + 6, 18, 0x000000)
end fn

pub fn box(x: i64, y: i64, w: i64, h: i64, colour: i64)
    let done = guest_rect(x, y, w, h, colour)
end fn

pub fn stroke(x: i64, y: i64, x2: i64, y2: i64, colour: i64)
    let done = guest_line(x, y, x2, y2, colour)
end fn

pub fn border(x: i64, y: i64, w: i64, h: i64, colour: i64)
    box(x, y, w, 1, colour)
    box(x, y + h - 1, w, 1, colour)
    box(x, y, 1, h, colour)
    box(x + w - 1, y, 1, h, colour)
end fn

pub fn corners(x: i64, y: i64, w: i64, h: i64, colour: i64)
    let mut i: i64 = 0
    while i < 4 do
        let right = i % 2
        let low = i / 2
        box(x + right * (w - 12), y + low * (h - 1), 12, 1, colour)
        box(x + right * (w - 1), y + low * (h - 12), 1, 12, colour)
        i = i + 1
    end while
end fn

pub fn letter(x: i64, y: i64, scale: i64, colour: i64, ascii: i64)
    if ascii <= 32 then return end if
    if ascii >= 127 then return end if
    let done = guest_glyph(x, y, scale, colour, ascii)
end fn

pub fn octet(value: text, index: i64) -> i64
    return guest_byte(value, index)
end fn

pub fn label(x: i64, y: i64, scale: i64, colour: i64, value: text)
    let mut i: i64 = 0
    while i < 96 do
        let ascii = guest_byte(value, i)
        if ascii == 0 then return end if
        letter(x + i * 6 * scale, y, scale, colour, ascii)
        i = i + 1
    end while
end fn

pub fn number(x: i64, y: i64, scale: i64, colour: i64, value: i64)
    let mut n = value
    let mut digit: i64 = 1
    let mut pos = x
    while n / digit >= 10 do
        digit = digit * 10
    end while
    while digit > 0 do
        letter(pos, y, scale, colour, 48 + n / digit % 10)
        pos = pos + scale * 6
        digit = digit / 10
    end while
end fn
