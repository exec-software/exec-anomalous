# Settings and the palette use the same rectangles for painting and input.
module oculus.lambda.preferences

import nil.std.core
import nil.std.text
import nil.std.collections
import anomalous.desk
import vessels.cleanup_host
import lambda.surface.desktop
import lambda.surface.scene
import lambda.surface.instruments
import oculus.lambda.unibar
import oculus.lambda.glyphs
import oculus.lambda.commands
import oculus.lambda.canvas

pub fn categories() -> array<text>
    return ["appearance", "drawer", "shortcuts", "display", "access", "storage"]
end fn

fn category_name(id: text) -> text
    if id == "appearance" then return "Appearance" end if
    if id == "drawer" then return "Drawer" end if
    if id == "shortcuts" then return "Shortcuts" end if
    if id == "display" then return "Display" end if
    if id == "storage" then return "Storage" end if
    return "Access"
end fn

pub fn tool_box(palette: bool, w: i32, h: i32) -> Control
    let px = type_scale(w, h)
    let mut width = 844 * px / w
    let mut height = 492 * px / h
    if palette then
        width = 646 * px / w
        height = 432 * px / h
    end if
    if width > 950 then width = 950 end if
    if height > 885 then height = 885 end if
    let box = button("", "", (1000 - width) / 2, (1000 + band(h) - height) / 2, width, false)
    box.h = height
    return box
end fn

fn rail(w: i32) -> i32
    if w < 700 then return 105 end if
    return 245
end fn

fn region(box: Control, id: text, title: text, x: i32, y: i32, w: i32, h: i32, active: bool) -> Control
    let c = button(id, title, box.x + x * box.w / 1000, box.y + y * box.h / 1000, w * box.w / 1000, active)
    c.h = h * box.h / 1000
    c.style = "tool"
    return c
end fn

pub fn visible_rows(palette: bool, h: i32) -> i64
    if h < 470 then return 4 end if
    if palette then return 7 end if
    return 6
end fn

# Keep the search field and the first result anchored while typing. Move
# only the footer and bottom edge, with one row left for an empty result.
fn palette_footer(t: tool_state, h: i32) -> i32
    let count = visible_rows(true, h)
    let mut shown = t.rows.len()
    if shown >= count or is_blank(t.query) then return 900 end if
    if shown == 0 then shown = 1 end if
    return 900 - ((count - shown) as i32) * (714 / (count as i32))
end fn

pub fn tool_bounds(t: tool_state, palette: bool, w: i32, h: i32) -> Control
    let box = tool_box(palette, w, h)
    if palette then box.h = box.h * (palette_footer(t, h) + 100) / 1000 end if
    return box
end fn

fn result_controls(items: array<Control>, box: Control, t: tool_state, palette: bool, w: i32, h: i32)
    let count = visible_rows(palette, h)
    let start = t.index / count * count
    let mut x: i32 = 24
    let mut y: i32 = 168
    let mut height = 714 / (count as i32)
    let mut prefix = "run."
    if not palette then
        prefix = "bind."
        x = rail(w) + 32
        y = 260
        height = 510 / (count as i32)
    end if
    let mut i = start
    while i < t.rows.len() and i < start + count
        let row = t.rows[i]
        let c = region(box, prefix + row.id, row.title, x, y, 974 - x, height, i == t.index)
        c.style = "result"
        items.push(c)
        y = y + height
        i = i + 1
    end while
    let mut bottom = 868
    if palette then bottom = palette_footer(t, h) end if
    items.push(region(box, "page.back", "", 835, bottom, 63, 84, false))
    items.push(region(box, "page.next", "", 903, bottom, 63, 84, false))
end fn

pub fn tool_controls(items: array<Control>, t: tool_state, palette: bool, w: i32, h: i32, drawer: drawer_setting,
        dark: bool, quiet: bool, canvas: Canvas, changed: bool, granted: bool, cleanup: cleanup_panel)
    let box = tool_box(palette, w, h)
    items.push(region(box, "close", "Close", 920, 20, 68, 95, false))
    if palette then
        result_controls(items, box, t, true, w, h)
        return
    end if
    let left = rail(w)
    let x = left + 42
    let span = 952 - x
    items.push(region(box, "find", "Find a setting", 615, 20, 295, 95, false))
    let mut top: i32 = 182
    for id in categories()
        items.push(region(box, "category." + id, category_name(id), 17, top, left - 30, 94, t.category == id))
        top = top + 110
    end for
    if t.category == "appearance" then
        items.push(region(box, "canvas", "Canvas", x, 322, span, 133, false))
        items.push(region(box, "theme", "Theme", x, 470, span, 133, dark))
        items.push(region(box, "motion", "Reduce motion", x, 618, span, 133, quiet))
    else if t.category == "drawer" then
        let mut i: i32 = 0
        for side in ["left", "top", "right", "bottom"]
            items.push(region(box, side, side, x + span * i / 4, 345, span / 4, 113, drawer.edge == side))
            i = i + 1
        end for
        let minus = region(box, "minus", "−", x, 550, 85, 100, false)
        let plus = region(box, "plus", "+", x + span - 85, 550, 85, 100, false)
        minus.enabled = drawer.anchor > 0
        plus.enabled = drawer.anchor < 1000
        items.push(minus)
        items.push(plus)
    else if t.category == "storage" then
        let trash = region(box, "cleanup.trash", "Include my trash once  [T]", x, 326, span, 102, cleanup.include_trash)
        let preview = region(box, "cleanup.preview", "Preview cleanup  [P]", x, 431, span, 102, false)
        let apply = region(box, "cleanup.apply", "Delete reviewed  [Shift+Del]", x, 536, span, 102, cleanup.ready)
        let schedule = region(box, "cleanup.schedule", "System schedule  [S]", x, 641, span, 102, cleanup.cadence != 0)
        trash.enabled = cleanup.available
        preview.enabled = cleanup.available
        apply.enabled = cleanup.available and cleanup.ready
        schedule.enabled = cleanup.available
        items.push(trash)
        items.push(preview)
        items.push(apply)
        items.push(schedule)
    else if t.category == "access" then
        items.push(region(box, "access", "Monitor access", x, 330, span, 137, granted))
        items.push(region(box, "activity", "Activity", x, 480, span, 137, false))
    else if t.category == "shortcuts" then
        result_controls(items, box, t, false, w, h)
        let reset = region(box, "reset", "Reset key", x, 865, 135, 86, false)
        reset.enabled = t.rows.len() > 0
        items.push(reset)
        let all = region(box, "reset.all", "Reset all", x + 155, 865, 158, 86, t.confirm_reset)
        if t.confirm_reset then all.title = "Confirm reset" end if
        all.enabled = changed
        items.push(all)
    end if
end fn

fn symbol(id: text) -> text
    if id == "cleanup.preview" then return "find" end if
    if id == "cleanup.trash" then return "drawer" end if
    if id == "cleanup.apply" then return "trash" end if
    if id == "cleanup.schedule" then return "clock" end if
    if starts_with(id, "category.") then return substring(id, 9, id.len() - 9) end if
    if starts_with(id, "source.") then return substring(id, 7, id.len() - 7) end if
    if starts_with(id, "inspect.") then return "shapes" end if
    if starts_with(id, "preset.") then return "arrangements" end if
    if starts_with(id, "create.") then return "new" end if
    if starts_with(id, "place.") then
        let code = command_piece(id)
        if code == desk_clock then return "clock" end if
        if code == desk_geometry then return "geometry" end if
        return "shapes"
    end if
    if starts_with(id, "edge.") then return "drawer" end if
    if starts_with(id, "tab.") or id == "desktop" then return "home" end if
    if id == "remove" or id == "quit" then return "close" end if
    if id == "next_shape" then return "next" end if
    if id == "page.next" then return "next" end if
    if id == "page.back" then return "previous" end if
    if id == "reset" or id == "reset.all" then return "undo" end if
    return id
end fn

fn sublabel(c: Control, canvas: Canvas, dark: bool, quiet: bool, granted: bool, cleanup: cleanup_panel) -> text
    if c.id == "cleanup.trash" then
        if cleanup.include_trash then return "On" end if
        return "Off"
    end if
    if c.id == "cleanup.schedule" then
        if cleanup.cadence == 1 then return "Daily" end if
        if cleanup.cadence == 7 then return "Weekly" end if
        return "Off"
    end if
    if c.id == "theme" then
        if dark then return "Dark" end if
        return "Light"
    end if
    if c.id == "canvas" then
        let handle = canvas_handle(canvas, canvas.mode, quiet)
        if handle == 0 or handle == canvas.failed then return "Plain" end if
        return canvas_name(canvas.mode)
    end if
    if c.id == "motion" then
        if quiet then return "On" end if
        return "Off"
    end if
    if c.id == "access" then
        if granted then return "This session" end if
        return "Off"
    end if
    return ""
end fn

fn prompt(t: tool_state, palette: bool) -> text
    if t.capturing != "" then return "Press a shortcut" end if
    if t.query != "" then return t.query + "_" end if
    if not palette then return "Find a shortcut" end if
    if t.scoped then return "Find a setting" end if
    return "Search commands, desks and atoms"
end fn

fn paint_rows(scene: Scene, words: vec<text>, v: Viewport, items: array<Control>, t: tool_state,
        box: Control, palette: bool, x: i32) -> Scene
    let mut out = scene
    let count = visible_rows(palette, v.height)
    let mut at = t.index / count * count
    let px = type_scale(v.width, v.height)
    let mut y = box.y + box.h * 72 / 1000
    if not palette then y = box.y + box.h * 193 / 1000 end if
    let mut style = role_ink
    if t.query == "" then style = role_ink_dim end if
    if t.capturing != "" then style = role_accent end if
    out = bar_glyph(out, "find", x + 8 * px / v.width, y, v.width, v.height, role_accent)
    let span = (box.x + box.w - x) * v.width / px
    out = bar_caption(out, words, x + 28 * px / v.width, y - 10 * px / v.height,
        shorten(prompt(t, palette), (span - 94) / 11), text_label, style)
    if t.rows.len() == 0 then
        let mut empty_y = box.y + box.h / 2
        if palette then empty_y = box.y + box.h * (168 + 357 / (count as i32)) / 1000 - 10 * px / v.height end if
        out = bar_caption(out, words, x, empty_y, "No matches", text_label, role_ink_dim)
    end if
    for c in items
        if c.style != "result" then continue end if
        let row = t.rows[at]
        let center = c.y + c.h / 2
        let mut ink = role_ink
        if c.selected or contains_point(c, v.pointer_x, v.pointer_y) then ink = role_accent end if
        if c.selected then
            out = fill(out, depth_surface, role_accent, c.x, c.y + 6, 2500 / v.width + 1, c.h - 12)
        end if
        # Reserve the complete key first. Fit the group and title to the
        # space before it, including a gap on each side of the group.
        let right = c.x + c.w - 12 * px / v.width
        let mut label = shortcut_label(row.key, row.mods)
        if label == "" and not palette then label = "—" end if
        if t.capturing == row.id then label = "Listening…" end if
        let mut end_title = right
        let baseline = center - 8 * px / v.height
        if label != "" then
            let mut width = (label.len() as i32) * 7 + 10
            if width < 20 then width = 20 end if
            end_title = right - width * px / v.width
            out = bar_caption(out, words, end_title, baseline, label, text_ambient, ink)
        end if
        if palette and span >= 480 then
            let group_x = right - 226 * px / v.width
            let limit = ((end_title - group_x) * v.width / px - 12) / 7
            out = bar_caption(out, words, group_x, baseline, shorten(row.group, limit), text_ambient, role_ink_dim)
            end_title = group_x
        end if
        let title_x = c.x + 43 * px / v.width
        let room = (end_title - title_x) * v.width / px - 14
        let mut title = row.title
        # Keep the instance ID on narrow rows by reducing separator space first.
        if starts_with(row.id, "inspect.") and title.len() * 11 > room then
            title = replace(title, "    /    ", " / ")
        end if
        out = bar_glyph(out, symbol(row.id), c.x + 21 * px / v.width, center, v.width, v.height, ink)
        out = bar_caption(out, words, title_x, center - 10 * px / v.height, shorten(title, room / 11), text_label, ink)
        at = at + 1
    end for
    let mut current: i64 = 0
    if t.rows.len() > 0 then current = t.index + 1 end if
    let mut footer = box.y + box.h * 910 / 1000
    if palette then
        footer = box.y + box.h * (palette_footer(t, v.height) + 43) / 1000
        if v.width > 480 then
            out = bar_caption(out, words, x, footer - 8 * px / v.height, "↑ ↓    Browse       Enter    Run       Esc    Close", text_ambient, role_ink_dim)
        end if
    else
        let mut note = "Enter    Change key"
        if t.capturing != "" then note = "Esc    Cancel       Delete    Clear" end if
        if t.notice != "" then note = t.notice end if
        out = bar_caption(out, words, x, box.y + box.h * 802 / 1000, shorten(note, (span - 20) / 7), text_ambient, role_ink)
    end if
    return bar_caption(out, words, box.x + box.w * 72 / 100, footer - 8 * px / v.height,
        Convert.i64_to_text(current) + " / " + Convert.i64_to_text(t.rows.len()), text_ambient, role_ink_dim)
end fn

fn refresh_text(millihz: i64) -> text
    if millihz <= 0 then return "Unknown" end if
    let mut rate = Convert.i64_to_text(millihz / 1000)
    let fraction = millihz % 1000
    if fraction != 0 then
        let digits = Convert.i64_to_text(1000 + fraction)
        rate = rate + "." + substring(digits, 1, 3)
    end if
    return rate + " Hz"
end fn

pub fn paint_tools(scene: Scene, words: vec<text>, v: Viewport, items: array<Control>, t: tool_state,
        palette: bool, drawer: drawer_setting, dark: bool, quiet: bool, canvas: Canvas, granted: bool,
        output_name: text, refresh: i64, cleanup: cleanup_panel) -> Scene
    let box = tool_box(palette, v.width, v.height)
    let bounds = tool_bounds(t, palette, v.width, v.height)
    let px = type_scale(v.width, v.height)
    let top = band(v.height) + 1
    let mut out = fill(scene, depth_inlaid, role_field, 0, top, 1000, 1000 - top)
    out = fill(out, depth_surface, role_field, bounds.x, bounds.y, bounds.w, bounds.h)
    out = corner_marks(out, depth_surface, role_line, bounds.x, bounds.y, bounds.w, bounds.h, 13)
    let right = box.x + box.w
    let split = box.x + box.w * rail(v.width) / 1000
    let mut x = split + box.w * 42 / 1000
    let head = box.y + box.h * 14 / 100
    out = line(out, depth_surface, role_line, box.x + 18, head, right - 18, head, false)
    if palette then x = box.x + box.w * 49 / 1000
    else
        out = bar_caption(out, words, box.x + box.w * 42 / 1000, box.y + box.h / 15 - 19 * px / v.height, "Settings", text_reading, role_ink)
        out = line(out, depth_surface, role_line, split, head + 19, split, box.y + box.h - 32, false)
        if t.category != "shortcuts" then
            out = bar_caption(out, words, x, box.y + box.h * 214 / 1000, category_name(t.category), text_reading, role_ink)
        end if
        if t.category == "drawer" then
            let mid = (x + right - box.w * 48 / 1000) / 2
            out = bar_caption(out, words, mid - 41 * px / v.width, box.y + box.h * 6 / 10 - 9 * px / v.height,
                "Anchor    " + Convert.i64_to_text(drawer.anchor / 10) + "%", text_label, role_ink)
            let mut location = "Slide from " + drawer.edge
            if drawer_in_unibar(drawer).unwrap() then location = "In the UNIBAR menu" end if
            out = bar_caption(out, words, x, box.y + box.h * 76 / 100, location, text_label, role_ink_dim)
        else if t.category == "storage" then
            let space = (right - x) * v.width / px - 30
            let mut size = text_label
            if space < 370 then size = text_ambient end if
            out = bar_caption(out, words, x, box.y + box.h * 804 / 1000,
                shorten(cleanup.message, space / 7), size, role_ink)
            out = bar_caption(out, words, x, box.y + box.h * 884 / 1000,
                shorten("Schedules clear only retired caches and temporary files.", space / 7), text_ambient, role_ink)
        else if t.category == "display" then
            let labels = ["Output", "Surface size", "Refresh rate"]
            let values = [output_name, Convert.i32_to_text(v.width) + " × " + Convert.i32_to_text(v.height), refresh_text(refresh)]
            let mut i: i64 = 0
            while i < 3
                let y = box.y + box.h * (370 + (i as i32) * 121) / 1000
                out = bar_caption(out, words, x, y, labels[i], text_label, role_ink_dim)
                let limit = ((right - x) * v.width / (2 * px) - 24) / 11
                out = bar_caption(out, words, x + (right - x) / 2, y, shorten(values[i], limit), text_label, role_ink)
                i = i + 1
            end while
            out = bar_caption(out, words, x, box.y + box.h * 79 / 100, "Hosted output    /    Read only", text_ambient, role_ink_dim)
        end if
    end if
    if palette or t.category == "shortcuts" then
        out = paint_rows(out, words, v, items, t, box, palette, x)
    end if
    for c in items
        if c.style != "tool" then continue end if
        let mut ink = role_ink
        if c.selected or contains_point(c, v.pointer_x, v.pointer_y) then ink = role_accent end if
        if not c.enabled then ink = role_ink_dim end if
        let center = c.y + c.h / 2
        let mut left = c.x + 9000 / v.width
        if c.id == "close" or starts_with(c.id, "page.") then
            out = bar_glyph(out, symbol(c.id), c.x + c.w / 2, center, v.width, v.height, ink)
            continue
        end if
        if starts_with(c.id, "category.") then
            if c.selected then out = fill(out, depth_surface, role_accent, c.x, c.y + 8, 3, c.h - 16) end if
            if v.width < 700 then
                out = bar_glyph(out, symbol(c.id), c.x + c.w / 2, center, v.width, v.height, ink)
                continue
            end if
        else if c.id == "find" then
            if v.width < 600 then
                out = bar_glyph(out, "find", c.x + c.w / 2, center, v.width, v.height, ink)
                continue
            end if
        else if c.id == "reset" or c.id == "reset.all" then
            out = bar_caption(out, words, left, center - 8 * px / v.height, c.title, text_ambient, ink)
            continue
        else if t.category == "drawer" then
            out = bar_caption(out, words, c.x + c.w / 2 - (c.title.len() as i32) * 7 * px / (2 * v.width),
                center - 10 * px / v.height, c.title, text_label, ink)
            if c.selected then out = fill(out, depth_surface, role_accent, c.x + 7, c.y + c.h - 3, c.w - 14, 3) end if
            continue
        else
            let value = sublabel(c, canvas, dark, quiet, granted, cleanup)
            out = line(out, depth_surface, role_line, c.x, c.y + c.h, c.x + c.w, c.y + c.h, false)
            out = bar_caption(out, words, c.x + c.w - ((value.len() as i32) * 8 + 31) * px / v.width,
                center - 10 * px / v.height, value, text_label, role_ink)
            out = bar_glyph(out, "next", c.x + c.w - 11000 / v.width, center, v.width, v.height, ink)
        end if
        out = bar_glyph(out, symbol(c.id), left + 12000 / v.width, center, v.width, v.height, ink)
        out = bar_caption(out, words, left + 34000 / v.width, center - 10 * px / v.height, c.title, text_label, ink)
    end for
    return out
end fn
