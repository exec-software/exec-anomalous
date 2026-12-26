# A bounded Linux host for the Uniscreen model (ADR 0185).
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
import oculus.lambda.unibar
import oculus.lambda.glyphs
import oculus.lambda.history
import oculus.lambda.stage

pub struct Workbench
    desk: Desktop
    names: vec<text>
    ui: Launcher
    stage: Stage
    history: History
    snap: bool
    wiring: bool
end struct

pub fn new_book(page: Desktop, names: vec<text>) -> Workbench
    return Workbench { desk: page, names: names, ui: new_launcher(page),
        stage: empty_stage(), history: empty_history(), snap: false, wiring: false }
end fn

# A press belongs to a particular presentation, even across A -> B -> A.
pub struct Press
    id: text
    generation: i64
    revision: i32
    action: text
    in_bar: bool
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
    width: i32
    height: i32
end struct

fn idle_press() -> Press
    return Press { id: "", generation: -1, revision: -1, action: "", in_bar: false }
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
        let book = new_book(page, names)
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

# A caption can change without rebinding a personal profile. Only package
# entries from the Reactor own profiles, never the IDs of individual atoms.
pub fn package_for(code: i32) -> text
    if not reactor_package(code) then return "" end if
    return reactor_id(code)
end fn

# The live launcher and the Linux restore path both construct these bindings
# locally. No saved record may supply executable commands or control labels.
pub fn personal_tab(serial: i64, package_id: text, application: text, title: text) -> desk_tab
    let suffix = Convert.i64_to_text(serial)
    return desk_tab { id: "workbench-" + suffix, title: title, application: application,
        package_id: package_id, view_id: "personal-" + suffix,
        personal: true, action_id: "reactor", action_title: "+ Atom" }
end fn

pub fn new_screen() -> Uniscreen
    let books: array<Workbench> = []
    let screen = Uniscreen { strip: empty_strip(), books: books,
        drawer: drawer_setting { edge: "right", anchor: 750 }, reveal: 1000, reduce_motion: false, panel: "", entry: "", reply: "",
        armed: idle_press(), dark: true, quit: false, width: 1280, height: 800 }
    append_book(screen, desk_tab { id: "workspace", title: "Workspace", application: "Workspace",
        package_id: package_for(reactor_workspace), view_id: "workspace", personal: false,
        action_id: "geometry", action_title: "+ Geometry" }, reactor_workspace)
    append_book(screen, desk_tab { id: "time", title: "Time", application: "Time",
        package_id: package_for(reactor_time), view_id: "time", personal: false,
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

# Only real changes of content or geometry take an undo step. Selecting
# a card raises it quietly, even when that changes the page revision.
fn edited(book: Workbench, next: Desktop, names: vec<text>)
    let before = book.desk
    if next.page.revision != before.page.revision then
        let origin = before.origin
        let at = next.preview
        if before.drag == 0 or origin.x != at.x or origin.y != at.y
            or origin.width != at.width or origin.height != at.height then
            book.history = remember(book.history, before.page)
        end if
    end if
    book.desk = next
    book.names = names
end fn

fn accept(book: Workbench, result: presenter_result)
    edited(book, result.desk, result.names)
end fn

fn pick(book: Workbench, command: i32, value: i32)
    accept(book, reactor_action(book.desk, book.names, sample(book, -1, -1), command, value))
end fn

fn bar_state(s: Uniscreen) -> BarState
    let book = current_book(s)
    let mut layer = "desktop"
    if book.wiring then layer = "wiring" end if
    let frame = describe_unibar(s.strip, s.drawer, layer).unwrap()
    return BarState { width: s.width, height: s.height, mode: book.stage.mode,
        held: book.stage.held, undo: can_replay(book.history, true), redo: can_replay(book.history, false),
        snap: book.snap, frame: frame, count: card_count(book.desk.page), panel: s.panel,
        reactor: book.ui.menu.visible }
end fn

fn bounded(value: i32, limit: i32) -> i32
    if value < 0 then return 0 end if
    if value > limit then return limit end if
    return value
end fn

fn drawer_button(s: Uniscreen) -> Control
    let active = s.panel == "drawer"
    if drawer_in_unibar(s.drawer).unwrap() then
        for item in unibar(bar_state(s), s.strip)
            if item.id == "drawer" then return item end if
        end for
    end if
    let at = s.drawer.anchor as i32
    let w = 28000 / s.width + 1
    let h = 28000 / s.height + 1
    let c = button("drawer", "Drawer", 0, bounded(at - h / 2, 1000 - h), w, active)
    c.h = h
    c.style = "handle"
    if s.drawer.edge == "bottom" then
        c.x = bounded(at - w / 2, 1000 - w)
        c.y = 1000 - h
    else if s.drawer.edge == "right" then c.x = 1000 - w end if
    return c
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
        if c.y == 0 then y = band(s.height) + 1
        else if s.drawer.edge == "bottom" then y = 1000 - (330 + c.h) * s.reveal / 1000
        else if s.drawer.edge == "left" then x = -270 + 270 * s.reveal / 1000
        else x = 1000 - 270 * s.reveal / 1000 end if
        let box = button("", "Drawer", x, y, 270, false)
        box.h = 330
        return box
    end if
    let mut title = system_inlay(s.panel).unwrap_or("Name this workbench")
    if s.panel == "arrangements" then title = "Arrangements" end if
    if s.panel == "commands" then title = "Commands" end if
    let box = button("", title, 245, 245, 510, false)
    box.h = 480
    return box
end fn

fn option(items: array<Control>, id: text, title: text, x: i32, y: i32, enabled: bool)
    let c = button(id, title, x, y, 210, false)
    c.enabled = enabled
    items.push(c)
end fn

pub fn controls(s: Uniscreen) -> array<Control>
    let b = bar_state(s)
    let mut items = unibar(b, s.strip)
    if not b.frame.drawer_in_menu then items.push(drawer_button(s)) end if
    # Keep personal arrangements next to their package, separate from
    # Lambda's own list of shipped pieces and its active drag preview.
    let ui = current_book(s).ui
    if ui.menu.visible and ui.menu.detail != desk_none and not ui.dragging then
        let owner = package_for(ui.menu.detail)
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
        else if s.panel == "arrangements" then
            let mut row: i32 = 353
            for tab in s.strip.tabs
                items.push(button("tab." + tab.id, tab.title, 270, row, 440, tab.id == s.strip.active))
                row = row + 56
            end for
            option(items, "new", "New desk     N", 270, 625, s.books.len() < 4)
            option(items, "rename", "Rename desk     E", 505, 625, true)
        else if s.panel == "commands" then
            option(items, "undo", "Undo", 270, 354, b.undo)
            option(items, "redo", "Redo", 270, 406, b.redo)
            items.push(button("snap", "Snap edges", 270, 458, 200, b.snap))
            option(items, "stage", "Stage card", 270, 510, b.count > 0)
            option(items, "across", "Split across", 270, 562, b.count >= 2)
            option(items, "down", "Split down", 270, 614, b.count >= 2)
            option(items, "collapse", "Close region", 270, 666, b.mode != "")
            option(items, "context", active_desk(s.strip).unwrap().action_title, 505, 354, true)
            option(items, "desktop", "Desktop", 505, 406, true)
            option(items, "wiring", "Wiring", 505, 458, true)
            option(items, "reactor", "Reactor     R", 505, 510, true)
            option(items, "drawer", "Drawer     D", 505, 562, true)
            option(items, "arrangements", "Arrangements", 505, 614, true)
            option(items, "rename", "Rename desk     E", 505, 666, true)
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
            if not over_panel or c.id != "drawer" or s.panel == "commands" then
                if c.enabled then found = c.id
                else found = "block" end if
            end if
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
    if system_inlay(id).is_ok() or id == "rename" or id == "drawer"
        or id == "arrangements" or id == "commands" then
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
        let serial: i64 = s.books.len() + 1
        let mut application = tab.application
        let mut package_id = tab.package_id
        if id == "profile" then
            if not picking or not reactor_package(menu.detail) then return end if
            application = reactor_title(menu.detail)
            package_id = package_for(menu.detail)
        end if
        append_book(s, personal_tab(serial, package_id, application,
            "Desk " + Convert.i64_to_text(serial)), desk_none)
        if id == "profile" then s.panel = "rename" end if
        return
    end if
    let book = current_book(s)
    if id == "desktop" or id == "wiring" then
        book.wiring = id == "wiring"
        return
    end if
    if id == "snap" then
        book.snap = not book.snap
        return
    end if
    if id == "home" or id == "across" or id == "down" or id == "stage" or id == "collapse" then
        book.wiring = false
        book.stage = choose_stage(book.stage, book.desk, book.names, id)
        return
    end if
    if id == "undo" or id == "redo" then
        let (history, next, names) = replay(book.history, book.desk, book.names, id == "undo")
        if next.page.revision != book.desk.page.revision then
            book.ui = new_launcher(next)
            if on_stage(book.stage) then book.stage = choose_stage(book.stage, book.desk, book.names, "home") end if
        end if
        book.desk = next
        book.names = names
        book.history = history
        return
    end if
    if id == "reactor" or id == "context" then
        if on_stage(book.stage) then book.stage = choose_stage(book.stage, book.desk, book.names, "home") end if
        book.wiring = false
    end if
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
            edited(book, next, names)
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
                revision: book.desk.page.revision, action: hit, in_bar: y < band(s.height) }
            return
        end if
    else if s.armed.action != "" then
        if command == desk_release then
            let held = s.armed
            s.armed = idle_press()
            if held.id == s.strip.active and held.generation == s.strip.generation
                and held.revision == book.desk.page.revision and held.in_bar == (y < band(s.height))
                and held.action == target(s, x, y)
                and x >= 0 and x < 1000 and y >= 0 and y < 1000 then
                activate(s, held.action)
            end if
        end if
        return
    end if
    if s.panel != "" or book.wiring or on_stage(book.stage) then return end if
    if book.desk.drag == 0 and book.ui.pressed == none_index and not book.ui.menu.visible
        and command != desk_press then return end if
    # A captured drop may finish above the desk, but a new press in the
    # UNIBAR can never fall through to the legacy host dock underneath it.
    if book.snap and book.desk.drag == drag_move and (command == desk_move or command == desk_release) then
        let (sx, sy) = snap_point(book.desk, x, y)
        accept(book, instrument_input(book.desk, book.names, sample(book, sx, sy), command, sx, sy))
    else
        accept(book, instrument_input(book.desk, book.names, sample(book, x, y), command, x, y))
    end if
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
    else if key == 101 and (s.panel == "commands" or s.panel == "arrangements") then activate(s, "rename")
    else if key == 110 and s.panel == "arrangements" and s.books.len() < 4 then activate(s, "new")
    else if key == 114 and s.panel == "commands" then activate(s, "reactor")
    else if key == 107 and s.panel == "commands" then screen_cancel(s)
    else if s.panel == "settings" and key == 1001 then configure(s, "minus")
    else if s.panel == "settings" and key == 1002 then configure(s, "plus")
    else if s.panel != "" then return
    else if key == 13 and not book.wiring and card_count(book.desk.page) == 0 then
        let (next, names) = place_sample(book.desk, book.names)
        edited(book, next, names)
    else if key == 104 then activate(s, "home")
    else if key == 107 then activate(s, "commands")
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

fn inlay(s: Uniscreen, scene: Scene, words: vec<text>) -> Scene
    let box = panel_box(s)
    let x = box.x + 25
    let right = box.x + box.w
    let mut out = scene
    if s.panel == "drawer" then
        out = fill(out, depth_surface, role_field, box.x, box.y, box.w, box.h)
        out = corner_marks(out, depth_surface, role_line, box.x, box.y, box.w, box.h, 12)
    else
        let top = band(s.height) + 1
        out = fill(out, depth_inlaid, role_field, 0, top, 1000, 1000 - top)
    end if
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

# The installed reference instruments do not publish ports. Reveal their
# stable atom IDs in place, without inventing any connections or moving cards.
fn describe_wiring(desk: Desktop, names: vec<text>) -> (Scene, vec<text>)
    let words = vec_new<text>()
    let mut out = new_scene(1000, 1000)
    out = fill(out, depth_surface, role_field, 0, 0, 1000, 1000)
    let layout = desktop_layout(desk)
    let mut i: i32 = 0
    while i < vec_length(layout.order)
        let card = value_at(layout.order, i)
        let at = desktop_rect(desk, layout, card)
        let kind = instrument(desk, names, card)
        out = fill(out, depth_surface, role_field, at.x, at.y, at.width, at.height)
        out = corner_marks(out, depth_surface, role_line, at.x, at.y, at.width, at.height, 12)
        out = caption(out, words, at.x + 12, at.y + 16, instrument_title(kind), text_label, role_ink)
        out = caption(out, words, at.x + 12, at.y + 48, instrument_id(kind), text_ambient, role_ink_dim)
        i = i + 1
    end while
    out = caption(out, words, 22, 952, "No ports published on this desk", text_ambient, role_ink_dim)
    return (out, words)
end fn

fn surface(s: Uniscreen, v: Viewport) -> (Scene, vec<text>)
    let book = current_book(s)
    if book.wiring then
        if on_stage(book.stage) then return describe_wiring(book.stage.desk, book.stage.names) end if
        return describe_wiring(book.desk, book.names)
    end if
    if on_stage(book.stage) then return show_stage(book.stage, v) end if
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
    return (frame.scene, words)
end fn

# Invalidate a press when the output changes, even if its release is
# queued before the next paint. Other presenters may resize at paint time.
pub fn resize_screen(s: Uniscreen, width: i32, height: i32)
    if width > 0 and height > 0 and (s.width != width or s.height != height) then
        s.width = width
        s.height = height
        s.armed = idle_press()
        let book = current_book(s)
        if book.ui.pressed != none_index then choose(book, reactor_escape, 0) end if
        if book.desk.drag != 0 then
            let (next, words) = desktop_input(book.desk, book.names, desk_cancel, 0, 0)
            book.desk = next
            book.names = words
        end if
    end if
end fn

pub fn screen_scene(s: Uniscreen, v: Viewport) -> (Scene, vec<text>)
    resize_screen(s, v.width, v.height)
    let book = current_book(s)
    let (scene, words) = surface(s, v)
    let b = bar_state(s)
    let bottom = band(s.height)
    # Cover Lambda's standalone reaction strip, including its boundary stroke.
    let mut out = fill(scene, depth_surface, role_field, 0, 0, 1000, desk_dock_height + 2)
    out = line(out, depth_surface, role_line, 0, bottom, 1000, bottom, false)
    let items = controls(s)
    if book.ui.menu.visible and book.ui.menu.detail != desk_none and not book.ui.dragging then
        out = caption(out, words, 800, 282, "PERSONAL PROFILES", text_ambient, role_ink)
    end if
    for c in items
        let hover = contains_point(c, v.pointer_x, v.pointer_y)
        if c.style == "handle" then
            let mut ink = role_ink_dim
            if hover or c.selected then ink = role_accent end if
            if s.drawer.edge == "bottom" then
                out = fill(out, depth_surface, ink, c.x, 1000 - c.h / 7, c.w, c.h / 7)
            else
                let mut x: i32 = 0
                if c.x > 0 then x = 1000 - c.w / 7 end if
                out = fill(out, depth_surface, ink, x, c.y, c.w / 7, c.h)
            end if
            if hover and s.panel == "" then
                let x = bounded(c.x - 32000 / s.width, 1000 - 60000 / s.width)
                out = caption(out, words, x, c.y - 20000 / s.height, "Drawer", text_ambient, role_ink)
            end if
            continue
        end if
        if c.style != "" then
            out = paint_key(out, words, b, c, hover and c.id != "block")
            if hover and s.panel == "" and (c.style == "glyph" or c.style == "tab") then
                let width = (c.title.len() as i32 * 7 + 18) * 1000 / b.width
                let at = bounded(c.x + c.w / 2 - width / 2, 1000 - width)
                out = fill(out, depth_surface, role_field, at, bottom + 1, width, 23000 / b.height)
                out = caption(out, words, at + 7000 / b.width, bottom + 6000 / b.height, c.title, text_ambient, role_ink_dim)
            end if
            continue
        end if
        if c.id == "close" then
            out = inlay(s, out, words)
            let mut ink = role_ink
            if hover then ink = role_accent end if
            out = bar_glyph(out, "close", c.x + c.w / 2, c.y + c.h / 2, b.width, b.height, ink)
            continue
        end if
        let mut role = role_ink
        if not c.enabled then role = role_line
        else if c.selected or hover then role = role_accent end if
        if c.selected then
            out = fill(out, depth_surface, role_accent, c.x + 7, c.y + c.h - 3, c.w - 14, 3)
        end if
        let mut size = text_label
        if c.title.len() > 22 then size = text_ambient end if
        out = caption(out, words, c.x + 10, c.y + 10, c.title, size, role)
    end for
    return (out, words)
end fn
