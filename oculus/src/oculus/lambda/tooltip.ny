# A tooltip occupies the raised layer only while it is needed. Both its
# label and its optional second action are rebuilt from the current desk.
module oculus.lambda.tooltip

import nil.std.core
import nil.std.text
import nil.std.collections
import anomalous.desk
import lambda.surface.instruments
import lambda.surface.scene
import oculus.lambda.glyphs
import oculus.lambda.unibar

pub struct Tooltip
    id: text
    since: i64
    crossing_until: i64
    keyboard: bool
    alternate: bool
end struct

pub fn no_tip() -> Tooltip
    return Tooltip { id: "", since: -1, crossing_until: -1, keyboard: false, alternate: false }
end fn

pub fn tip_ready(t: Tooltip, ms: i64) -> bool
    return t.id != "" and (t.keyboard or ms - t.since >= 320)
end fn

pub fn tip_deadline(t: Tooltip, ms: i64, quiet: bool) -> i64
    if t.crossing_until >= 0 then return t.crossing_until end if
    if t.id == "" or t.keyboard then return -1 end if
    if ms < t.since + 320 then return t.since + 320 end if
    if not quiet and ms < t.since + 480 then return ms + 16 end if
    return -1
end fn

pub fn tip_box(key: Control, w: i32, h: i32, expanded: bool) -> Control
    let mut span = 252000 / w
    if span > 960 then span = 960 end if
    let x = bounded(key.x + key.w / 2 - span / 2, 1000 - span)
    let box = button("tooltip", "", x, key.y + key.h, span, false)
    box.h = 38000 / h
    if expanded then box.h = 97000 / h end if
    return box
end fn

pub fn tip_action(id: text) -> text
    if id == "activity" or id == "terminal" then return "shapes" end if
    if id == "settings" then return "canvas" end if
    if id == "reactor" then return "arrangements" end if
    if id == "arrangements" then return "rename" end if
    if id == "commands" then return "terminal" end if
    if id == "drawer" then return "settings" end if
    if id == "wiring" then return "access" end if
    if id == "desktop" then return "canvas" end if
    if id == "context" then return "reactor" end if
    return ""
end fn

pub fn tip_source(c: Control) -> bool
    return c.style == "glyph" or c.style == "tab" or c.style == "layer"
        or c.style == "action" or c.style == "port"
end fn

pub fn tip_option(key: Control, w: i32, h: i32) -> Control
    let box = tip_box(key, w, h, true)
    let action = tip_action(key.id)
    let mut title = ""
    if action == "canvas" then title = "Personalize canvas"
    else if action == "shapes" then title = "Inspect shapes"
    else if action == "arrangements" then title = "Desk arrangements"
    else if action == "rename" then title = "Rename desk"
    else if action == "terminal" then title = "Open Terminal"
    else if action == "settings" then title = "Drawer settings"
    else if action == "access" then title = "Monitor access"
    else if action == "reactor" then title = "Browse Reactor" end if
    let item = button(action, title, box.x, box.y + box.h * 61 / 97, box.w, false)
    item.h = box.y + box.h - item.y
    return item
end fn

fn shortcut(id: text) -> text
    if id == "home" then return "H" end if
    if id == "activity" then return "A" end if
    if id == "terminal" then return "`" end if
    if id == "settings" then return "S" end if
    if id == "commands" then return "K" end if
    if id == "drawer" then return "D" end if
    if id == "reactor" then return "R" end if
    if id == "new" then return "N" end if
    if id == "wiring" then return "W" end if
    if id == "access" then return "P" end if
    if id == "review" then return "V" end if
    if id == "shapes" then return "I" end if
    if id == "canvas" then return "C" end if
    if id == "rename" then return "E" end if
    return ""
end fn

pub fn paint_tip(scene: Scene, words: vec<text>, v: Viewport, t: Tooltip, key: Control,
        ms: i64, quiet: bool, detail: text) -> Scene
    let action = tip_action(key.id)
    let box = tip_box(key, v.width, v.height, action != "")
    let x = box.x + 15000 / v.width
    let right = box.x + box.w - 24000 / v.width
    let mut shift: i32 = 0
    if not quiet and not t.keyboard and ms - t.since < 480 then
        let left = (480 - (ms - t.since)) as i32
        shift = left * left * 8 / 25600 * 1000 / v.height
    end if
    let y = box.y + shift
    # Only the caption moves. The alternate and its hit area stay aligned.
    let mut out = fill(scene, depth_surface, role_field, box.x, box.y, box.w, box.h)
    out = corner_marks(out, depth_surface, role_ink_dim, box.x, box.y, box.w, box.h, 7)
    out = line(out, depth_surface, role_accent, key.x + 3, box.y, key.x + key.w - 3, box.y, false)
    let mut ink = role_ink
    if not key.enabled then ink = role_ink_dim end if
    out = bar_caption(out, words, x, y + 10000 / v.height, shorten(key.title, 24), text_label, ink)
    let hint = shortcut(key.id)
    if hint != "" then out = bar_caption(out, words, right, y + 12000 / v.height, hint, text_ambient, role_ink_dim) end if
    if action == "" then return out end if
    out = bar_caption(out, words, x, y + 34000 / v.height, shorten(detail, 33), text_ambient, role_ink_dim)
    let option = tip_option(key, v.width, v.height)
    let top = option.y
    out = line(out, depth_surface, role_line, x, top, right + 8000 / v.width, top, false)
    let mut accent = role_ink
    if t.alternate or contains_point(option, v.pointer_x, v.pointer_y) then accent = role_accent end if
    let mid = top + 17500 / v.height
    out = bar_glyph(out, action, x + 8000 / v.width, mid, v.width, v.height, accent)
    out = bar_caption(out, words, x + 26000 / v.width, top + 9000 / v.height, option.title, text_label, accent)
    let code = shortcut(action)
    if code != "" then out = bar_caption(out, words, right, top + 11000 / v.height, code, text_ambient, role_ink_dim) end if
    return out
end fn

pub fn hover_tip(t: Tooltip, items: array<Control>, ms: i64, x: i32, y: i32, w: i32, h: i32) -> Tooltip
    if tip_ready(t, ms) then
        for c in items
            if c.id == t.id and tip_source(c) then
                let expanded = tip_action(t.id) != ""
                let box = tip_box(c, w, h, expanded)
                if contains_point(box, x, y) or contains_point(c, x, y) then
                    t.crossing_until = -1
                    return t
                end if
                # A diagonal path into a wide panel can briefly cross a
                # neighbouring icon. Hold only while heading into its span.
                if expanded and y >= c.y + c.h / 2 and y < box.y and x >= box.x and x < box.x + box.w then
                    if t.crossing_until < 0 then t.crossing_until = ms + 180 end if
                    if ms < t.crossing_until then return t end if
                end if
            end if
        end for
    end if
    for c in items
        if tip_source(c) and contains_point(c, x, y) then
            if c.id == t.id then return t end if
            return Tooltip { id: c.id, since: ms, crossing_until: -1, keyboard: false, alternate: false }
        end if
    end for
    return no_tip()
end fn

pub fn cycle_tip(t: Tooltip, items: array<Control>, backwards: bool) -> Tooltip
    let choices: array<text> = []
    let mut at: i64 = -1
    for c in items
        if tip_source(c) and c.enabled then
            if c.id == t.id then at = choices.len() end if
            choices.push(c.id)
        end if
    end for
    if choices.len() == 0 then return no_tip() end if
    if backwards then
        if at < 0 then at = 0 end if
        at = at + choices.len() - 1
    else at = at + 1 end if
    return Tooltip { id: choices[at % choices.len()], since: 0, crossing_until: -1, keyboard: true, alternate: false }
end fn

pub fn tip_hit(t: Tooltip, items: array<Control>, ms: i64, x: i32, y: i32, w: i32, h: i32) -> text
    if not tip_ready(t, ms) then return "" end if
    for c in items
        if c.id == t.id and tip_source(c) then
            let action = tip_action(t.id)
            let box = tip_box(c, w, h, action != "")
            if not contains_point(box, x, y) then return "" end if
            if action != "" and contains_point(tip_option(c, w, h), x, y) then return "tip." + action end if
            return "block"
        end if
    end for
    return ""
end fn
