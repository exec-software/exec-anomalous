# Antimatter's Lambda bar, elevated to the single host surface. The same
# rectangles drive rendering, hover, capture and release. Layout in pixels
# first so a short, wide output does not stretch the vector keys.
module oculus.lambda.unibar

import nil.std.core
import nil.std.collections
import nil.std.text
import anomalous.desk
import lambda.surface.scene
import oculus.lambda.glyphs

pub struct Control
    id: text
    title: text
    x: i32
    y: i32
    w: i32
    h: i32
    selected: bool
    enabled: bool
    style: text
end struct

pub fn button(id: text, title: text, x: i32, y: i32, w: i32, selected: bool) -> Control
    return Control { id: id, title: title, x: x, y: y, w: w, h: 40,
        selected: selected, enabled: true, style: "" }
end fn

pub fn contains_point(c: Control, x: i32, y: i32) -> bool
    return x >= c.x and x < c.x + c.w and y >= c.y and y < c.y + c.h
end fn

pub fn bounded(value: i32, limit: i32) -> i32
    if value < 0 then return 0 end if
    if value > limit then return limit end if
    return value
end fn

pub fn shorten(title: text, limit: i32) -> text
    if title.len() <= limit then return title end if
    if limit < 2 then return "…" end if
    return substring(title, 0, limit - 1) + "…"
end fn

pub fn bar_caption(scene: Scene, words: vec<text>, x: i32, y: i32, label: text, size: i32, role: i32) -> Scene
    let handle = vec_length(words)
    let _ = vec_push(words, label)
    return text_at(scene, depth_surface, role, x, y, handle, label.len(), size)
end fn

pub struct BarState
    width: i32
    height: i32
    mode: text
    held: bool
    undo: bool
    redo: bool
    snap: bool
    frame: unibar_frame
    count: i32
    panel: text
    reactor: bool
end struct

pub fn band(height: i32) -> i32
    if height < 525 then return 80 end if
    return 42000 / height
end fn

struct Rail
    items: array<Control>
    width: i32
    height: i32
    cursor: i32
end struct

fn key(r: Rail, id: text, title: text, span: i32, style: text, selected: bool, enabled: bool)
    let start = r.cursor * 1000 / r.width
    r.cursor = r.cursor + span
    let c = button(id, title, start, 0, r.cursor * 1000 / r.width - start, selected)
    c.style = style
    c.enabled = enabled
    c.h = band(r.height)
    r.items.push(c)
end fn

fn rule(r: Rail)
    key(r, "block", "", 14, "rule", false, false)
end fn

# The provider enlarges text with the smaller viewport ratio. Vector keys
# keep their pixel widths, but the label slots must grow with the type.
pub fn type_scale(width: i32, height: i32) -> i32
    let mut factor = width * 1000 / 1280
    if height * 1000 / 800 < factor then factor = height * 1000 / 800 end if
    if factor < 1000 then return 1000 end if
    return factor
end fn

# Share the width left over from short labels with the longer workbench
# names. On a very narrow canvas keep full names in Arrangements.
fn tab_span(title: text, cap: i32, scale: i32) -> i32
    let mut advance: i32 = 9
    if title.len() > 16 then advance = 6 end if
    let mut span = title.len() as i32 * advance * scale / 1000 + 20
    if span < 66 then span = 66 end if
    if span > cap then span = cap end if
    return span
end fn

fn place_tabs(r: Rail, strip: desk_strip, left: i32, right: i32, unit: i32)
    let scale = type_scale(r.width, r.height)
    let mut extra: i32 = 0
    if strip.tabs.len() < 4 then extra = unit end if
    let count = strip.tabs.len() as i32
    let room = right - left - extra - 10
    if room < 54 * count then return end if
    let mut cap = room / count
    let mut used: i32 = 0
    # At least one more short tab settles on each pass.
    let mut pending = count
    while pending > 0
        let mut flexible: i32 = 0
        used = 0
        for t in strip.tabs
            let span = tab_span(t.title, cap, scale)
            used = used + span
            if span == cap then flexible = flexible + 1 end if
        end for
        if flexible == 0 or room - used < flexible then break end if
        cap = cap + (room - used) / flexible
        pending = pending - 1
    end while
    # Pad both sides when the desk names are short.
    let mut pad = (room - used) / count
    if pad > 45 then pad = 45 end if
    r.cursor = left + (right - left - extra - used - count * pad) / 2
    for t in strip.tabs
        key(r, "tab." + t.id, t.title, tab_span(t.title, cap, scale) + pad, "tab", t.id == strip.active, true)
    end for
    if extra > 0 then key(r, "new", "New desk", unit, "glyph", false, true) end if
end fn

# When the space between the fixed groups runs out, the Arrangements and
# command palette still expose all desks and all fitting actions.
pub fn unibar(b: BarState, strip: desk_strip) -> array<Control>
    let tab = b.frame.tab
    let items: array<Control> = []
    let r = Rail { items: items, width: b.width, height: b.height, cursor: 9 }
    let wide = b.width >= 1040
    let medium = b.width >= 810
    let small = b.width < 630
    let scale = type_scale(b.width, b.height)
    let mut unit: i32 = 30
    if not wide then unit = 26 end if
    if b.width >= 480 then
        # Reserve the same space for each owner. Home must not follow the
        # length of the application name when switching desks.
        let mut span: i32 = 92
        if small then span = 58 end if
        key(r, "block", shorten(to_upper(tab.application), (span - 10) / 8), span * scale / 1000, "owner", false, false)
    end if
    let mut home = "Show desktop"
    if b.held then home = "Return to stage"
    else if b.mode == "" then home = "Stage a card first" end if
    key(r, "home", home, unit, "glyph", b.held, b.mode != "")
    if medium then
        rule(r)
        key(r, "undo", "Undo", unit, "glyph", false, b.undo)
        key(r, "redo", "Redo", unit, "glyph", false, b.redo)
        rule(r)
        key(r, "snap", "Snap edges", unit, "glyph", b.snap, true)
    end if
    if not small then
        rule(r)
        key(r, "across", "Split across", unit, "glyph", b.mode == "across" and not b.held, b.count >= 2)
        key(r, "down", "Split down", unit, "glyph", b.mode == "down" and not b.held, b.count >= 2)
        key(r, "collapse", "Close region", unit, "glyph", false, b.mode != "")
    end if
    if b.width >= 390 then key(r, "stage", "Stage card", unit, "glyph", b.mode == "stage" and not b.held, b.count > 0) end if
    if wide then
        rule(r)
        key(r, "context", tab.action_title, unit + 12, "action", false, true)
    end if
    let left = r.cursor + 10
    let mut tools = 6 * unit + 10
    if b.frame.drawer_in_menu then tools = tools + unit end if
    let desktop = 70 * scale / 1000
    let wiring = 64 * scale / 1000
    if not small then tools = tools + desktop + wiring + 14 end if
    let right = b.width - tools
    place_tabs(r, strip, left, right, unit)
    r.cursor = right
    if not small then
        key(r, "desktop", "DESKTOP", desktop, "layer", b.frame.layer == "desktop", true)
        key(r, "wiring", "WIRING", wiring, "layer", b.frame.layer == "wiring", true)
        rule(r)
    end if
    if b.frame.drawer_in_menu then key(r, "drawer", "Drawer", unit, "glyph", b.panel == "drawer", true) end if
    key(r, "activity", "Activity", unit, "glyph", b.panel == "activity", true)
    key(r, "terminal", "Terminal", unit, "glyph", b.panel == "terminal", true)
    key(r, "arrangements", "Arrangements", unit, "glyph", b.panel == "arrangements", true)
    key(r, "commands", "Command palette", unit, "glyph", b.panel == "commands", true)
    key(r, "reactor", "Reactor", unit, "glyph", b.reactor, true)
    key(r, "settings", "Settings", unit, "glyph", b.panel == "settings", true)
    return r.items
end fn

pub fn paint_key(scene: Scene, words: vec<text>, b: BarState, c: Control, hover: bool) -> Scene
    let cx = c.x + c.w / 2
    let cy = c.h / 2
    let mut out = scene
    if c.style == "rule" then
        return line(out, depth_surface, role_line, cx, cy / 2, cx, cy + cy / 2, false)
    end if
    let mut ink = role_ink_dim
    if c.style == "glyph" or c.style == "action" then ink = role_ink end if
    if not c.enabled and c.style == "glyph" then ink = role_ink_dim
    else if c.selected or hover then ink = role_accent end if
    if c.style == "glyph" then
        return bar_glyph(out, c.id, cx, cy, b.width, b.height, ink)
    end if
    if c.style == "action" then
        let mut glyph = b.frame.tab.action_id
        if glyph == "reactor" then glyph = "shapes" end if
        out = bar_glyph(out, glyph, cx - 5000 / b.width, cy, b.width, b.height, ink)
        let plus = cx + 9000 / b.width
        out = line(out, depth_surface, ink, plus - 3000 / b.width, cy, plus + 3000 / b.width, cy, false)
        return line(out, depth_surface, ink, plus, cy - 3000 / b.height, plus, cy + 3000 / b.height, false)
    end if
    let available = c.w * b.width / 1000
    let mut title = c.title
    let mut size = text_ambient
    let scale = type_scale(b.width, b.height)
    let mut advance = (7 * scale + 500) / 1000
    if c.style == "tab" then
        if c.title.len() <= 16 then
            size = text_label
            advance = (9 * scale + 500) / 1000
        else
            advance = (6 * scale + 500) / 1000
        end if
        title = shorten(c.title, (available - 16) / advance)
        if c.selected then
            out = fill(out, depth_surface, role_accent, c.x + 5, c.h - 2, c.w - 10, 2)
        end if
    else if c.style == "layer" and c.selected then
        let top = cy - 11000 / b.height
        let bottom = cy + 11000 / b.height
        let right = c.x + c.w - 1
        out = line(out, depth_surface, ink, c.x, top, right, top, false)
        out = line(out, depth_surface, ink, right, top, right, bottom, false)
        out = line(out, depth_surface, ink, right, bottom, c.x, bottom, false)
        out = line(out, depth_surface, ink, c.x, bottom, c.x, top, false)
    end if
    let mut length = title.len() as i32
    if ends_with(title, "…") then length = length - 2 end if
    let mut x = cx - length * advance * 500 / b.width
    if c.style == "owner" then x = c.x + 8000 / b.width end if
    let y = cy - (text_height(size) * scale / 1000 + 5) * 500 / b.height
    return bar_caption(out, words, x, y, title, size, ink)
end fn
