# A bounded, in-memory Linux host for the Uniscreen model (ADR 0185).
# Lambda owns the instruments, their policy checks and all edits to the page.
module oculus.lambda.uniscreen

import nil.std.core
import nil.std.text
import nil.std.collections
import anomalous.desk
import lambda.lattice.document
import lambda.host.permission
import lambda.surface.desktop
import lambda.surface.scene
import lambda.surface.instruments
import lambda.surface.reactor
import lambda.surface.launcher
import oculus.lattice.cell
import oculus.window.geometry
import oculus.compositor.clipping
import oculus.lambda.instruments

pub struct Workbench
    desk: Desktop
    names: vec<text>
    ui: Launcher
end struct

# A press belongs to a particular presentation, even across A -> B -> A.
pub struct Press
    id: text
    generation: i64
    revision: i32
    action: text
end struct

pub struct Uniscreen
    strip: desk_strip
    books: array<Workbench>
    drawer: drawer_setting
    reveal: i32
    reduce_motion: bool
    panel: text
    entry: text
    reply: text
    armed: Press
    dark: bool
    quit: bool
end struct

fn idle_press() -> Press
    return Press { id: "", generation: -1, revision: -1, action: "" }
end fn

pub fn current_book(screen: Uniscreen) -> Workbench
    let mut index: i64 = 0
    while screen.strip.tabs[index].id != screen.strip.active
        index = index + 1
    end while
    return screen.books[index]
end fn

# A package is installed with the same three choices as opening the Reactor,
# selecting a package and choosing its complete arrangement.
fn choose(book: Workbench, action: i32, index: i32)
    let (next, words) = launch_action(book.ui, book.desk, book.names, action, index)
    book.desk = next
    book.names = words
end fn

fn append_book(screen: Uniscreen, tab: desk_tab, preset: i32)
    let added = add_desk(screen.strip, tab)
    if added.is_ok() then
        let (page, names) = new_desktop()
        let book = Workbench { desk: page, names: names, ui: new_launcher(page) }
        if preset != desk_none then
            choose(book, reactor_open, 0)
            let mut index: i32 = 0
            while index < vec_length(book.ui.menu.rows) and reactor_row(book.ui.menu, index) != preset
                index = index + 1
            end while
            choose(book, reactor_choose, index)
            if book.ui.menu.detail == preset then
                choose(book, reactor_choose, vec_length(book.ui.menu.rows) - 1)
            end if
        end if
        screen.books.push(book)
        screen.strip = added.unwrap()
    end if
end fn

pub fn new_screen() -> Uniscreen
    let books: array<Workbench> = []
    let screen = Uniscreen { strip: empty_strip(), books: books,
        drawer: drawer_setting { edge: "right", anchor: 750 }, reveal: 1000, reduce_motion: false, panel: "", entry: "", reply: "",
        armed: idle_press(), dark: true, quit: false }
    append_book(screen, desk_tab { id: "workspace", title: "Workspace", application: "Workspace",
        package_id: "lambda.workspace", view_id: "workspace", personal: false,
        action_id: "geometry", action_title: "+ Geometry" }, reactor_workspace)
    append_book(screen, desk_tab { id: "time", title: "Time", application: "Time",
        package_id: "lambda.time", view_id: "time", personal: false,
        action_id: "clock", action_title: "+ Clock" }, reactor_time)
    return screen
end fn

pub fn screen_cancel(screen: Uniscreen)
    screen.armed = idle_press()
    screen.panel = ""
    screen.reveal = 1000
    screen.entry = ""
    screen.reply = ""
    let book = current_book(screen)
    if book.ui.menu.visible then choose(book, reactor_close, 0) end if
    if book.desk.drag != 0 then
        let (next, words) = desktop_input(book.desk, book.names, desk_cancel, 0, 0)
        book.desk = next
        book.names = words
    end if
end fn

pub fn switch_to(screen: Uniscreen, id: text)
    let selected = select_desk(screen.strip, id)
    if selected.is_ok() then
        screen_cancel(screen)
        screen.strip = selected.unwrap()
    end if
end fn

# Each edit is checked by the same instrument presenter used by Oculus.
# Provider input is already expressed in Lambda's thousandths.
fn sample(book: Workbench, x: i32, y: i32) -> instrument_frame
    return describe_instruments(book.desk, book.names, book.ui, rectangle_at(0, 0, 1000, 1000),
        point { x: x, y: y }, -1, 0, false)
end fn

fn accept(book: Workbench, result: presenter_result)
    book.desk = result.desk
    book.names = result.names
end fn

fn pick(book: Workbench, command: i32, value: i32)
    accept(book, reactor_action(book.desk, book.names, sample(book, -1, -1), command, value))
end fn

# Reference host controls. Their rectangles serve painting and hit testing.
struct Control
    id: text
    title: text
    x: i32
    y: i32
    w: i32
    h: i32
    selected: bool
end struct

fn button(id: text, title: text, x: i32, y: i32, w: i32, selected: bool) -> Control
    return Control { id: id, title: title, x: x, y: y, w: w, h: 40, selected: selected }
end fn

fn contains_point(c: Control, x: i32, y: i32) -> bool
    return x >= c.x and x < c.x + c.w and y >= c.y and y < c.y + c.h
end fn

fn bounded(value: i32, limit: i32) -> i32
    if value < 0 then return 0 end if
    if value > limit then return limit end if
    return value
end fn

fn drawer_button(s: Uniscreen) -> Control
    let active = s.panel == "drawer"
    if drawer_in_unibar(s.drawer).unwrap() then return button("drawer", "Drawer", 675, 0, 75, active) end if
    let at = s.drawer.anchor as i32
    if s.drawer.edge == "bottom" then return button("drawer", "Drawer", bounded(at - 40, 920), 960, 80, active) end if
    let mut x: i32 = 920
    if s.drawer.edge == "left" then x = 0 end if
    return button("drawer", "Drawer", x, bounded(at - 20, 960), 80, active)
end fn

# The display host supplies elapsed time. Other consumers can render a
# settled frame without owning a clock. Folded menus open immediately.
pub fn drawer_tick(s: Uniscreen, elapsed_ms: i64) -> bool
    s.reveal = 1000
    if s.panel != "drawer" or s.reduce_motion or drawer_in_unibar(s.drawer).unwrap() then return false end if
    if elapsed_ms < 0 or elapsed_ms >= 180 then return false end if
    let left = 180 - elapsed_ms as i32
    s.reveal = 1000 - left * left * 1000 / (180 * 180)
    return true
end fn

fn panel_box(s: Uniscreen) -> Control
    if s.panel == "drawer" then
        let c = drawer_button(s)
        let mut x = bounded(c.x - 90, 730)
        let mut y = bounded(c.y - 145, 670)
        if c.y == 0 then y = desk_dock_height
        else if s.drawer.edge == "bottom" then y = 1000 - 370 * s.reveal / 1000
        else if s.drawer.edge == "left" then x = -270 + 270 * s.reveal / 1000
        else x = 1000 - 270 * s.reveal / 1000 end if
        return Control { id: "", title: "Drawer", x: x, y: y, w: 270, h: 330, selected: false }
    end if
    let title = system_inlay(s.panel).unwrap_or("Name this workbench")
    return Control { id: "", title: title, x: 245, y: 245, w: 510, h: 430, selected: false }
end fn

fn shorten(title: text, limit: i32) -> text
    if title.len() <= limit then return title end if
    return substring(title, 0, limit - 1) + "…"
end fn

fn controls(s: Uniscreen) -> array<Control>
    let tab = active_desk(s.strip).unwrap()
    let mut items: array<Control> = []
    items.push(button("reactor", "Reactor", 10, 0, 90, current_book(s).ui.menu.visible))
    items.push(button("context", tab.action_title, 212, 0, 115, false))
    items.push(button("activity", "Activity", 750, 0, 80, s.panel == "activity"))
    items.push(button("settings", "Settings", 830, 0, 80, s.panel == "settings"))
    items.push(button("terminal", "Terminal", 910, 0, 90, s.panel == "terminal"))
    items.push(drawer_button(s))
    let mut x: i32 = 10
    for t in s.strip.tabs
        items.push(button("tab." + t.id, shorten(t.title, 29), x, 40, 205, t.id == s.strip.active))
        x = x + 205
    end for
    if s.books.len() < 4 then items.push(button("new", "+ Desk", x, 40, 80, false)) end if
    # Keep personal arrangements next to their package, separate from
    # Lambda's own list of shipped pieces and its active drag preview.
    let ui = current_book(s).ui
    if ui.menu.visible and ui.menu.detail != desk_none and not ui.dragging then
        let owner = "lambda." + to_lower(reactor_title(ui.menu.detail))
        let mut y: i32 = 325
        for t in s.strip.tabs
            if t.personal and t.package_id == owner then
                items.push(button("profile." + t.id, shorten(t.title, 29), 790, y, 200, t.id == s.strip.active))
                y = y + 52
            end if
        end for
        if s.books.len() < 4 then items.push(button("profile", "+ New profile", 790, y, 200, false)) end if
    end if
    if s.panel != "" then
        let box = panel_box(s)
        items.push(button("close", "Close", box.x + box.w - 73, box.y + 24, 65, false))
        if s.panel == "drawer" then
            items.push(button("reactor", "Browse Reactor", box.x + 18, box.y + 95, 230, false))
            items.push(button("rename", "Rename workbench", box.x + 18, box.y + 156, 230, false))
            items.push(button("theme", "Switch theme", box.x + 18, box.y + 217, 230, false))
        else if s.panel == "settings" then
            let mut left: i32 = 275
            for side in ["left", "top", "right", "bottom"]
                items.push(button(side, side, left, 387, 110, s.drawer.edge == side))
                left = left + 110
            end for
            items.push(button("minus", "−", 275, 479, 50, false))
            items.push(button("plus", "+", 630, 479, 50, false))
            items.push(button("theme", "Switch theme", 275, 594, 165, false))
            items.push(button("motion", "Reduce motion", 495, 594, 180, s.reduce_motion))
        else if s.panel == "rename" then
            items.push(button("save", "Apply name", 275, 520, 145, false))
        end if
    end if
    return items
end fn

fn target(s: Uniscreen, x: i32, y: i32) -> text
    let mut found = ""
    let items = controls(s)
    let over_panel = s.panel != "" and contains_point(panel_box(s), x, y)
    for c in items
        if contains_point(c, x, y) then
            if not over_panel or c.id != "drawer" then found = c.id end if
        end if
    end for
    if found != "" then return found end if
    if over_panel or y < desk_dock_height then return "block" end if
    if s.panel != "" then return "close" end if
    return ""
end fn

fn card_summary(book: Workbench) -> text
    return Convert.i32_to_text(card_count(book.desk.page)) + " cards"
end fn

fn submit(s: Uniscreen)
    if s.panel == "rename" then
        let changed = rename_desk(s.strip, s.strip.active, trim(s.entry))
        if changed.is_ok() then
            s.strip = changed.unwrap()
            screen_cancel(s)
        else
            s.reply = changed.unwrap_error()
        end if
    else if s.panel == "terminal" then
        # Introspection only. Never forward text to a host shell.
        let command = to_lower(trim(s.entry))
        s.entry = ""
        if command == "cards" then s.reply = card_summary(current_book(s))
        else if command == "desk" then s.reply = active_desk(s.strip).unwrap().title
        else if command == "clear" then s.reply = ""
        else s.reply = "Commands    desk    cards    clear" end if
    end if
end fn

fn configure(s: Uniscreen, id: text)
    let mut edge_name = s.drawer.edge
    let mut anchor = s.drawer.anchor
    if id == "minus" then anchor = anchor - 250
    else if id == "plus" then anchor = anchor + 250
    else edge_name = id end if
    let proposed = drawer_setting { edge: edge_name, anchor: anchor }
    if drawer_in_unibar(proposed).is_ok() then s.drawer = proposed end if
end fn

fn activate(s: Uniscreen, id: text)
    if id == "block" or id == "" then return end if
    if id == "save" then
        submit(s)
        return
    end if
    if s.panel == "settings" then
        if id == "motion" then
            s.reduce_motion = not s.reduce_motion
            return
        end if
        if id == "plus" or id == "minus" or id == "left" or id == "right" or id == "top" or id == "bottom" then
            configure(s, id)
            return
        end if
    end if
    if id == "theme" then
        s.dark = not s.dark
        return
    end if
    let previous = s.panel
    let menu = current_book(s).ui.menu
    let picking = menu.visible
    screen_cancel(s)
    if id == previous or id == "close" then return end if
    if system_inlay(id).is_ok() or id == "rename" or id == "drawer" then
        s.panel = id
        if id == "terminal" then s.reply = "Commands    desk    cards    clear" end if
        return
    end if
    for tab in s.strip.tabs
        if id == "tab." + tab.id or id == "profile." + tab.id then
            switch_to(s, tab.id)
            return
        end if
    end for
    let tab = active_desk(s.strip).unwrap()
    if (id == "new" or id == "profile") and s.books.len() < 4 then
        let serial = Convert.i64_to_text(s.books.len() + 1)
        let mut application = tab.application
        let mut package_id = tab.package_id
        if id == "profile" then
            if not picking or not reactor_package(menu.detail) then return end if
            application = reactor_title(menu.detail)
            package_id = "lambda." + to_lower(application)
        end if
        append_book(s, desk_tab { id: "workbench-" + serial, title: "Desk " + serial,
            application: application, package_id: package_id, view_id: "personal-" + serial,
            personal: true, action_id: "reactor", action_title: "+ Atom" }, desk_none)
        if id == "profile" then s.panel = "rename" end if
        return
    end if
    let book = current_book(s)
    if id == "reactor" then
        if not picking then pick(book, reactor_open, 0) end if
    else if id == "context" then
        # Only the known, local instrument actions can be invoked here.
        if tab.action_id == "reactor" then pick(book, reactor_open, 0)
        else if tab.action_id == "clock" or tab.action_id == "geometry" then
            if card_count(book.desk.page) >= cell_capacity then return end if
            let mut action = desk_clock
            if tab.action_id == "geometry" then action = desk_geometry end if
            let (next, names) = desktop_input(book.desk, book.names, action, 0, 0)
            book.desk = next
            book.names = names
        end if
    end if
end fn

pub fn screen_pointer(s: Uniscreen, command: i32, x: i32, y: i32)
    let book = current_book(s)
    if command == desk_press then
        s.armed = idle_press()
        if x < 0 or x >= 1000 or y < 0 or y >= 1000 then return end if
        let hit = target(s, x, y)
        if hit != "" then
            s.armed = Press { id: s.strip.active, generation: s.strip.generation,
                revision: book.desk.page.revision, action: hit }
            return
        end if
    else if s.armed.action != "" then
        if command == desk_release then
            let held = s.armed
            s.armed = idle_press()
            if held.id == s.strip.active and held.generation == s.strip.generation
                and held.revision == book.desk.page.revision and held.action == target(s, x, y)
                and x >= 0 and x < 1000 and y >= 0 and y < 1000 then
                activate(s, held.action)
            end if
        end if
        return
    end if
    if s.panel != "" then return end if
    if book.desk.drag == 0 and book.ui.pressed == none_index and not book.ui.menu.visible
        and command != desk_press then return end if
    # A captured drop may finish above the desk, but a new press in the
    # UNIBAR can never fall through to the legacy host dock underneath it.
    accept(book, instrument_input(book.desk, book.names, sample(book, x, y), command, x, y))
end fn

fn edit_entry(s: Uniscreen, key: i64, shifted: bool)
    if key == 13 then submit(s)
    else if key == 8 and s.entry != "" then s.entry = substring(s.entry, 0, s.entry.len() - 1)
    else if s.entry.len() < 44 and key >= 32 and key <= 126 then
        let mut glyph = ""
        if key >= 97 and key <= 122 then
            glyph = char_at("abcdefghijklmnopqrstuvwxyz", key - 97)
            if shifted then glyph = to_upper(glyph) end if
        else if key >= 65 and key <= 90 then glyph = char_at("ABCDEFGHIJKLMNOPQRSTUVWXYZ", key - 65)
        else if key >= 48 and key <= 57 then glyph = char_at("0123456789", key - 48)
        else if key == 32 then glyph = " "
        else if key == 58 or (key == 59 and shifted) then glyph = ":"
        else if key == 45 then glyph = "-"
        else if key == 46 then glyph = "." end if
        s.entry = s.entry + glyph
    end if
end fn

pub fn screen_key(s: Uniscreen, key: i64, shifted: bool)
    s.armed = idle_press()
    let book = current_book(s)
    if book.ui.menu.visible then
        let mut command = reactor_type
        if key == 27 then command = reactor_escape
        else if key == 13 then command = reactor_enter
        else if key == 8 then command = reactor_backspace
        else if key == 1003 or (key == 9 and shifted) then command = reactor_previous
        else if key == 1004 or key == 9 then command = reactor_next end if
        pick(book, command, key as i32)
        return
    end if
    if key == 27 then screen_cancel(s)
    else if s.panel == "terminal" or s.panel == "rename" then edit_entry(s, key, shifted)
    else if key == 100 then activate(s, "drawer")
    else if s.panel == "settings" and key == 1001 then configure(s, "minus")
    else if s.panel == "settings" and key == 1002 then configure(s, "plus")
    else if s.panel != "" then return
    else if key == 13 and card_count(book.desk.page) == 0 then
        let (next, names) = place_sample(book.desk, book.names)
        book.desk = next
        book.names = names
    else if key == 97 then activate(s, "activity")
    else if key == 115 then activate(s, "settings")
    else if key == 96 then activate(s, "terminal")
    else if key == 114 then activate(s, "reactor")
    else if key == 110 then activate(s, "new")
    else if key == 101 then activate(s, "rename")
    else if key == 116 then activate(s, "theme")
    else if key == 113 then s.quit = true
    else if key == 9 then
        let mut index: i64 = 0
        while s.strip.tabs[index].id != s.strip.active
            index = index + 1
        end while
        let mut step: i64 = 1
        if shifted then step = s.books.len() - 1 end if
        switch_to(s, s.strip.tabs[(index + step) % s.books.len()].id)
    end if
end fn

fn caption(scene: Scene, words: vec<text>, x: i32, y: i32, label: text, size: i32, role: i32) -> Scene
    let handle = vec_length(words)
    let _ = vec_push(words, label)
    return text_at(scene, depth_surface, role, x, y, handle, label.len(), size)
end fn

fn inlay(s: Uniscreen, scene: Scene, words: vec<text>) -> Scene
    let box = panel_box(s)
    let x = box.x + 25
    let mut out = fill(scene, depth_surface, role_field, box.x, box.y, box.w, box.h)
    let right = box.x + box.w
    let bottom = box.y + box.h
    out = line(out, depth_surface, role_line, box.x, box.y, right, box.y, false)
    out = line(out, depth_surface, role_line, right, box.y, right, bottom, false)
    out = line(out, depth_surface, role_line, right, bottom, box.x, bottom, false)
    out = line(out, depth_surface, role_line, box.x, bottom, box.x, box.y, false)
    out = line(out, depth_surface, role_line, x, box.y + 83, right - 25, box.y + 83, false)
    out = caption(out, words, x, box.y + 28, box.title, text_reading, role_ink)
    if s.panel == "activity" then
        let book = current_book(s)
        let tab = active_desk(s.strip).unwrap()
        out = caption(out, words, x, 376, shorten(tab.title, 44), text_label, role_ink)
        out = caption(out, words, x, 450, card_summary(book) + "     Revision "
            + Convert.i32_to_text(book.desk.page.revision), text_label, role_ink)
        out = caption(out, words, x, 530, Convert.i32_to_text(ledger_permitted(book.desk.policy))
            + " permitted of " + Convert.i32_to_text(ledger_length(book.desk.policy))
            + " recorded decisions", text_label, role_ink_dim)
    else if s.panel == "settings" then
        out = caption(out, words, x, 348, "DRAWER EDGE", text_ambient, role_ink_dim)
        out = caption(out, words, x + 70, 489, "Anchor    " + Convert.i64_to_text(s.drawer.anchor / 10)
            + "%", text_label, role_ink)
        let mut location = "Slide from " + s.drawer.edge
        if drawer_in_unibar(s.drawer).unwrap() then location = "In the UNIBAR menu" end if
        out = caption(out, words, x, 548, location, text_label, role_ink)
    else if s.panel == "terminal" or s.panel == "rename" then
        let mut hint = "Enter a title and press Return"
        if s.panel == "terminal" then hint = "READ ONLY     /     CURRENT DESK" end if
        out = caption(out, words, x, 365, hint, text_ambient, role_ink_dim)
        out = caption(out, words, x, 426, ">  " + s.entry + "_", text_label, role_ink)
        out = line(out, depth_surface, role_line, x, 465, x + 450, 465, false)
        if s.reply != "" then out = caption(out, words, x, 580, s.reply, text_label, role_ink) end if
    end if
    return out
end fn

pub fn screen_scene(s: Uniscreen, v: Viewport) -> (Scene, vec<text>)
    let book = current_book(s)
    let bounds = rectangle_at(0, 0, v.width, v.height)
    let mouse = point { x: v.pointer_x as i64 * v.width / 1000, y: v.pointer_y as i64 * v.height / 1000 }
    if s.panel != "" or v.pointer_x < 0 or v.pointer_y < 0 then
        mouse.x = -1
        mouse.y = -1
    end if
    let frame = describe_instruments(book.desk, book.names, book.ui, bounds, mouse, v.utc_day, v.utc_seconds, s.dark)
    let words = frame.labels
    if frame.core.refusal != "" then
        return (caption(frame.scene, words, 20, 110, frame.core.refusal, text_label, role_ink), words)
    end if
    # The host owns exactly the band reserved for controls by Lambda.
    let mut out = fill(frame.scene, depth_surface, role_field, 0, 0, 1000, desk_dock_height)
    out = line(out, depth_surface, role_line, 0, 40, 1000, 40, false)
    out = caption(out, words, 116, 10, active_desk(s.strip).unwrap().application, text_label, role_ink)
    let items = controls(s)
    let over = target(s, v.pointer_x, v.pointer_y)
    if book.ui.menu.visible and book.ui.menu.detail != desk_none and not book.ui.dragging then
        out = caption(out, words, 800, 282, "PERSONAL PROFILES", text_ambient, role_ink)
    end if
    for c in items
        if c.id == "close" then
            out = inlay(s, out, words)
        end if
        if c.id == "drawer" and c.y > 0 then
            out = fill(out, depth_surface, role_field, c.x, c.y, c.w, c.h)
            out = corner_marks(out, depth_surface, role_line, c.x, c.y, c.w, c.h, 10)
        end if
        let mut role = role_ink
        if c.selected or c.id == over then role = role_accent end if
        if c.selected then
            out = fill(out, depth_surface, role_accent, c.x + 7, c.y + c.h - 3, c.w - 14, 3)
        end if
        let mut size = text_label
        if c.title.len() > 22 then size = text_ambient end if
        out = caption(out, words, c.x + 10, c.y + 10, c.title, size, role)
    end for
    return (out, words)
end fn
