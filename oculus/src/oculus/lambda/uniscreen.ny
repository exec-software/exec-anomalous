# A bounded Linux host for the Uniscreen model (ADR 0185).
# Lambda owns the instruments, their policy checks and all edits to the page.
module oculus.lambda.uniscreen

import nil.std.core
import nil.std.text
import nil.std.collections
import anomalous.desk
import vessels.cleanup_host
import lambda.lattice.document
import lambda.host.permission
import lambda.host.metrics
import lambda.host.wiring
import lambda.surface.wiring_view
import lambda.surface.monitor
import lambda.surface.access
import lambda.surface.reactor_view
import oculus.lambda.connected
import oculus.lambda.core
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
import oculus.lambda.inspection
import oculus.lambda.canvas
import oculus.lambda.tooltip
import oculus.lambda.commands
import oculus.lambda.preferences
import oculus.lambda.scene_cells

pub fn new_book(page: Desktop, names: vec<text>) -> Workbench
    let plans: array<saved_wire> = []
    return Workbench { desk: page, names: names, ui: new_launcher(page),
        stage: empty_stage(), history: empty_history(), snap: false, lens: new_wire_view(),
        wires: new_wiring(false), pending: plans, link_revision: 0 }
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
    tools: tool_state
    cleanup: cleanup_panel
    cleanup_intent: text
    bindings: array<desk_binding>
    output_name: text
    refresh_millihz: i64
    canvas: Canvas
    tip: Tooltip
    inspecting: text
    metrics: Metrics
    access: Access
    signal: bool
    compatible: bool
    feed: Monitor
    ms: i64
    strip: desk_strip
    books: array<Workbench>
    drawer: drawer_setting
    reveal: i32
    reduce_motion: bool
    panel: text
    review_index: i64
    review_focus: text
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

# Same read for Activity, the Terminal and an authorized in-process client.
# Do not cache by page revision. Consent and availability can change alone.
pub fn inspect_screen(s: Uniscreen) -> Result<desk_snapshot, text>
    return desk_metadata(s.strip, current_book(s), s.metrics.installed, s.signal, metrics_allowed(s.metrics), s.feed.status)
end fn

fn inspect_step(s: Uniscreen, backwards: bool)
    let result = inspect_screen(s)
    if result.is_error() then return end if
    let snapshot = result.unwrap()
    let n = snapshot.shapes.len()
    if n == 0 then return end if
    let at = shape_at(snapshot, s.inspecting)
    let mut step: i64 = 1
    if backwards then step = n - 1 end if
    s.inspecting = snapshot.shapes[(at + step) % n].atom_id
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
        configure_book(screen, book)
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
    let bindings: array<desk_binding> = []
    let screen = Uniscreen { tools: fresh_tools(), cleanup: cleanup_new(), cleanup_intent: "", bindings: bindings,
        output_name: "Output 1", refresh_millihz: 0,
        canvas: new_canvas(), tip: no_tip(), inspecting: "", metrics: new_metrics(false), access: new_access(false),
        signal: false, compatible: false, feed: new_monitor(), ms: 0, strip: empty_strip(), books: books,
        drawer: drawer_setting { edge: "right", anchor: 750 }, reveal: 1000, reduce_motion: false, panel: "", entry: "", reply: "",
        review_index: 0, review_focus: "", armed: idle_press(), dark: true, quit: false, width: 1280, height: 800 }
    append_book(screen, desk_tab { id: "workspace", title: "Workspace", application: "Workspace",
        package_id: package_for(reactor_workspace), view_id: "workspace", personal: false,
        action_id: "geometry", action_title: "+ Geometry" }, reactor_workspace)
    append_book(screen, desk_tab { id: "time", title: "Time", application: "Time",
        package_id: package_for(reactor_time), view_id: "time", personal: false,
        action_id: "clock", action_title: "+ Clock" }, reactor_time)
    return screen
end fn

# Registration is a host operation. It cannot be requested by a profile.
# A new registration starts with a fresh, ungranted session.
pub fn install_packages(s: Uniscreen, monitor: bool, signal: bool, compatible: bool)
    screen_cancel(s)
    s.metrics = new_metrics(monitor)
    s.access = new_access(monitor)
    s.signal = signal
    s.compatible = monitor and signal and compatible
    s.feed = new_monitor()
    for book in s.books
        park_links(book)
        book.wires = new_wiring(s.compatible)
        book.ui = new_launcher(book.desk)
        book.ui.menu = installed_reactor(monitor, signal)
        book.lens = new_wire_view()
    end for
    sync_readings(s, s.ms)
end fn

pub fn sync_readings(s: Uniscreen, ms: i64)
    s.ms = ms
    let allowed = metrics_allowed(s.metrics)
    if not allowed then
        if s.feed.count > 0 then s.feed = new_monitor() end if
        if s.metrics.installed then monitor_status(s.feed, monitor_locked) end if
    end if
    for book in s.books
        if not allowed and wire_count(book.wires) > 0 then park_links(book) end if
        sync_wiring(book.wires, book.desk, book.names, allowed, s.feed)
    end for
end fn

fn clear_gesture(book: Workbench)
    if book.lens.visible then
        let stamp = book.lens.last_sample
        book.lens = new_wire_view()
        toggle_wires(book.lens)
        book.lens.last_sample = stamp
    end if
end fn

# A connection plan can outlive a grant. The host always asks the person
# to restore a specific plan, even after they have approved the producer.
fn park_links(book: Workbench)
    if wire_count(book.wires) == 0 then return end if
    let mut i: i32 = 0
    while i < card_count(book.desk.page)
        let from = wire_source(book.wires, book.desk, i)
        if from >= 0 then book.pending.push(saved_wire { source: from, target: i }) end if
        i = i + 1
    end while
    clear_gesture(book)
end fn

fn remap_links(book: Workbench, next: Desktop)
    if book.pending.len() > 0 then
        let plans: array<saved_wire> = []
        for pair in book.pending
            let from = surviving_port(book.desk, next, pair.source)
            let to = surviving_port(book.desk, next, pair.target)
            if from >= 0 and to >= 0 then plans.push(saved_wire { source: from, target: to }) end if
        end for
        book.pending = plans
    end if
    # A removal followed by Undo within a single render burst must never
    # resurrect a live wire. Prune against the old arena before it disappears.
    if wire_count(book.wires) > 0 then
        let mut i: i32 = 0
        while i < card_count(book.desk.page)
            let from = wire_source(book.wires, book.desk, i)
            if from >= 0 and (surviving_port(book.desk, next, from) < 0 or surviving_port(book.desk, next, i) < 0) then
                let _ = disconnect_wire(book.wires, book.desk, i)
            end if
            i = i + 1
        end while
    end if
    clear_gesture(book)
end fn

# The user may explicitly choose a different source for an inactive input.
# Discard that input's old plan so a later disconnect stays disconnected.
fn changed_links(book: Workbench, count: i32)
    if wire_count(book.wires) == count then return end if
    let plans: array<saved_wire> = []
    for pair in book.pending
        if wire_source(book.wires, book.desk, pair.target) < 0 then plans.push(pair) end if
    end for
    book.pending = plans
    book.link_revision = book.link_revision + 1
end fn

fn review_action(s: Uniscreen, action: text)
    let book = current_book(s)
    let count = book.pending.len()
    if count == 0 then return end if
    if action == "previous" or action == "next" then
        let mut step: i64 = 1
        if action == "previous" then step = count - 1 end if
        s.review_index = (s.review_index + step) % count
        s.review_focus = ""
        s.reply = ""
        return
    end if
    if action != "restore" and action != "forget" then return end if
    let pair = book.pending[s.review_index]
    if action == "restore" then
        if not metrics_allowed(s.metrics) then return end if
        if not connect_wire(book.wires, book.desk, book.names, person(), pair.source, pair.target) then
            s.reply = book.wires.reason
            return
        end if
    end if
    let rest: array<saved_wire> = []
    let mut i: i64 = 0
    while i < count
        if i != s.review_index then rest.push(book.pending[i]) end if
        i = i + 1
    end while
    book.pending = rest
    book.link_revision = book.link_revision + 1
    screen_cancel(s)
end fn

fn access_choice(s: Uniscreen)
    if s.access.visible then return end if
    if s.access.granted != metrics_allowed(s.metrics) then
        let _ = choose_metrics(s.metrics, person(), s.access.granted)
        s.access.granted = metrics_allowed(s.metrics)
        sync_readings(s, s.ms)
    end if
end fn

# This preset is a personal arrangement of two independently installed
# packages. Placing it neither enables a producer nor connects its ports.
pub fn add_wiring_desk(s: Uniscreen)
    if s.books.len() >= 4 or not s.metrics.installed or not s.signal then return end if
    let serial: i64 = s.books.len() + 1
    let tab = personal_tab(serial, package_for(reactor_signal), reactor_title(reactor_signal), "System usage")
    let added = add_desk(s.strip, tab)
    if added.is_error() then return end if
    let (empty, strings) = new_desktop()
    let (desk, names) = place_wiring(empty, strings, true, true)
    if desk.reason != "" or card_count(desk.page) != 3 then return end if
    screen_cancel(s)
    let book = new_book(desk, names)
    configure_book(s, book)
    toggle_wires(book.lens)
    s.books.push(book)
    s.strip = added.unwrap()
end fn

fn configure_book(s: Uniscreen, book: Workbench)
    book.ui.menu = installed_reactor(s.metrics.installed, s.signal)
    book.wires = new_wiring(s.compatible)
    sync_wiring(book.wires, book.desk, book.names, metrics_allowed(s.metrics), s.feed)
end fn

# A review and its trash selection belong only to the visible Storage page.
fn leave_storage(s: Uniscreen)
    if s.panel == "settings" and s.tools.category == "storage" then
        s.cleanup_intent = "cancel"
    end if
end fn

pub fn screen_cancel(screen: Uniscreen)
    leave_storage(screen)
    screen.tools = fresh_tools()
    screen.tip = no_tip()
    screen.armed = idle_press()
    if screen.access.visible then access_key(screen.access, 27) end if
    screen.panel = ""
    screen.inspecting = ""
    screen.review_index = 0
    screen.review_focus = ""
    screen.reveal = 1000
    screen.entry = ""
    screen.reply = ""
    let book = current_book(screen)
    clear_gesture(book)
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
        remap_links(book, next)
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
    if book.lens.visible then layer = "wiring" end if
    let frame = describe_unibar(s.strip, s.drawer, layer).unwrap()
    return BarState { width: s.width, height: s.height, mode: book.stage.mode,
        held: book.stage.held, undo: can_replay(book.history, true), redo: can_replay(book.history, false),
        snap: book.snap, frame: frame, count: card_count(book.desk.page), panel: s.panel,
        reactor: book.ui.menu.visible }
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
    if s.panel == "commands" or s.panel == "settings" then return tool_bounds(s.tools, s.panel == "commands", s.width, s.height) end if
    if s.panel == "canvas" then return canvas_dock(s.width, s.height) end if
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
    if s.panel == "shapes" then title = "Shapes" end if
    if s.panel == "review" then
        title = "Saved connection"
        let count = current_book(s).pending.len()
        if count > 1 then
            title = title + "    " + Convert.i64_to_text(s.review_index + 1) + " / " + Convert.i64_to_text(count)
        end if
    end if
    let box = button("", title, 245, 245, 510, false)
    box.h = 480
    return box
end fn

fn option(items: array<Control>, id: text, title: text, x: i32, y: i32, enabled: bool)
    let c = button(id, title, x, y, 210, false)
    c.enabled = enabled
    items.push(c)
end fn

fn port_key(id: text, title: text, x: i32, y: i32, span: i32) -> Control
    let c = button(id, title, x, y, span, false)
    c.style = "port"
    c.h = 32
    return c
end fn

pub fn controls(s: Uniscreen) -> array<Control>
    let b = bar_state(s)
    let mut items = unibar(b, s.strip)
    if not b.frame.drawer_in_menu then items.push(drawer_button(s)) end if
    let book = current_book(s)
    if book.lens.visible and s.panel == "" and not s.access.visible then
        let y = band(s.height) + 1
        let unit = 34000 / s.width
        let left = 1000 - 2 * unit - 8000 / s.width
        if book.pending.len() > 0 then
            items.push(port_key("review", "Review saved  (" + Convert.i64_to_text(book.pending.len()) + ")", left, y, unit))
        else if s.compatible and s.books.len() < 4 and not offers_ports(book.desk, book.names) then
            items.push(port_key("usage", "+ Usage desk", left, y, unit))
        end if
        let mut access = "Monitor access"
        if s.access.granted then access = "Access on"
        else if not s.metrics.installed then access = "Monitor unavailable" end if
        items.push(port_key("access", access, left + unit, y, unit))
    end if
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
        if s.books.len() < 4 then
            items.push(button("profile", "+ New profile", 790, y, 200, false))
            if s.compatible and (ui.menu.detail == reactor_monitor or ui.menu.detail == reactor_signal) then
                if y + 52 <= 930 then items.push(button("usage", "+ Usage desk", 790, y + 52, 200, false)) end if
            end if
        end if
    end if
    if s.panel != "" then
        let box = panel_box(s)
        if s.panel == "canvas" then
            canvas_controls(items, box, s.canvas, s.dark, s.reduce_motion)
            return items
        end if
        if s.panel == "settings" or s.panel == "commands" then
            tool_controls(items, s.tools, s.panel == "commands", s.width, s.height, s.drawer,
                s.dark, s.reduce_motion, s.canvas, s.bindings.len() > 0, s.access.granted, s.cleanup)
            return items
        end if
        items.push(button("close", "Close", box.x + box.w - 73, box.y + 24, 65, false))
        if s.panel == "drawer" then
            items.push(button("reactor", "Browse Reactor", box.x + 18, box.y + 95, 230, false))
            items.push(button("rename", "Rename workbench", box.x + 18, box.y + 156, 230, false))
            items.push(button("theme", "Switch theme", box.x + 18, box.y + 217, 230, false))
        else if s.panel == "activity" then
            option(items, "shapes", "Inspect shapes    " + shortcut_for(s.bindings, "shapes"), 270, 660, true)
        else if s.panel == "shapes" and b.count > 1 then
            items.push(button("previous", "←", 552, 268, 52, false))
            items.push(button("next", "→", 611, 268, 52, false))
        else if s.panel == "review" then
            if book.pending.len() > 1 then
                items.push(button("previous", "←", 552, 268, 52, false))
                items.push(button("next", "→", 611, 268, 52, false))
            end if
            items.push(button("forget", "Forget link", 270, 595, 210, s.review_focus == "forget"))
            let mut action = button("restore", "Reconnect", 505, 595, 210, s.review_focus == "restore")
            action.enabled = book.wires.compatible
            if not s.access.granted then
                action = button("access", "Monitor access    " + shortcut_for(s.bindings, "access"), 505, 595, 210, s.review_focus == "access")
                action.enabled = s.metrics.installed
            end if
            items.push(action)
        else if s.panel == "arrangements" then
            let mut row: i32 = 353
            for tab in s.strip.tabs
                items.push(button("tab." + tab.id, tab.title, 270, row, 440, tab.id == s.strip.active))
                row = row + 56
            end for
            option(items, "new", "New desk     " + shortcut_for(s.bindings, "new"), 270, 625, s.books.len() < 4)
            option(items, "rename", "Rename desk     " + shortcut_for(s.bindings, "rename"), 505, 625, true)
        else if s.panel == "rename" then
            items.push(button("save", "Apply name", 275, 520, 145, false))
        end if
    end if
    return items
end fn

fn target(s: Uniscreen, x: i32, y: i32) -> text
    let mut found = ""
    let items = controls(s)
    let hit = tip_hit(s.tip, items, s.ms, x, y, s.width, s.height)
    if hit != "" then return hit end if
    let over_panel = s.panel != "" and contains_point(panel_box(s), x, y)
    for c in items
        if contains_point(c, x, y) then
            if not over_panel or c.id != "drawer" then
                if c.enabled then found = c.id
                else found = "block" end if
            end if
        end if
    end for
    if found != "" then return found end if
    if over_panel or y < desk_dock_height then return "block" end if
    if s.panel == "canvas" then return "block" end if
    if s.panel != "" then return "close" end if
    let book = current_book(s)
    if not book.ui.menu.visible then
        # Monitor keeps its access label in Wiring and on a staged card.
        # Use the same projection that painted the label for the hit test.
        if on_stage(book.stage) then
            if not book.lens.visible and access_hit(book.stage.desk, book.stage.names, x, y, s.width) then return "access" end if
        else
            if access_hit(book.desk, book.names, x, y, s.width) then return "access" end if
            if s.signal and not book.lens.visible and wiring_hit(book.desk, book.names, x, y, s.width) then return "wiring" end if
        end if
    end if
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
        else if command == "shapes" or starts_with(command, "inspect ") then
            let mut atom = ""
            if command != "shapes" then atom = trim(substring(command, 8, command.len() - 8)) end if
            let snapshot = inspect_screen(s)
            if snapshot.is_error() then s.reply = snapshot.unwrap_error()
            else if atom != "" and inspect_shape(snapshot.unwrap(), atom).is_error() then s.reply = "Unknown atom on this desk"
            else
                screen_cancel(s)
                s.panel = "shapes"
                s.inspecting = atom
            end if
        else if command == "clear" then s.reply = ""
        else s.reply = "desk    cards    shapes    inspect atom-ID    clear" end if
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

# Rebuild from current controls at dispatch. A result row carries no grant,
# saved function, mutable index into a different desk, or shell text.
pub fn screen_commands(s: Uniscreen) -> array<desk_command>
    let b = bar_state(s)
    let book = current_book(s)
    let checked = bind_commands(default_commands(), s.bindings)
    let empty: array<desk_command> = []
    if checked.is_error() then return empty end if
    let rows = checked.unwrap()
    for row in rows
        let id = row.id
        if id == "home" or id == "collapse" then row.enabled = b.mode != ""
        else if id == "stage" or id == "next_shape" then row.enabled = b.count > 0
        else if id == "remove" then row.enabled = book.desk.selected >= 0 and not on_stage(book.stage)
        else if id == "across" or id == "down" then row.enabled = b.count >= 2
        else if id == "undo" then row.enabled = b.undo
        else if id == "redo" then row.enabled = b.redo
        else if id == "new" then row.enabled = s.books.len() < 4
        else if id == "usage" then row.enabled = s.books.len() < 4 and s.compatible
        else if id == "review" then row.enabled = book.pending.len() > 0
        else if id == "motion" and s.reduce_motion then row.title = "Resume motion"
        else if id == "edge.minus" then row.enabled = s.drawer.anchor > 0
        else if id == "edge.plus" then row.enabled = s.drawer.anchor < 1000
        else if starts_with(id, "source.") then
            let mode = canvas_mode(substring(id, 7, id.len() - 7))
            row.enabled = mode == plain_canvas or canvas_handle(s.canvas, mode, s.reduce_motion) > 0
        else if starts_with(id, "create.") or starts_with(id, "preset.") then
            let owner = command_package(id)
            row.enabled = owner != desk_none and (owner != reactor_monitor or s.metrics.installed)
                and (owner != reactor_signal or s.signal)
            if starts_with(id, "create.") then row.enabled = row.enabled and s.books.len() < 4
            else row.enabled = row.enabled and b.count + 2 <= cell_capacity end if
        else if starts_with(id, "place.") then
            let kind = command_piece(id)
            row.enabled = kind != desk_none and b.count < cell_capacity
            if kind == desk_cpu or kind == desk_memory then row.enabled = row.enabled and s.metrics.installed end if
            if kind == desk_peak then row.enabled = row.enabled and s.signal end if
        end if
    end for
    for tab in s.strip.tabs
        if tab.id != s.strip.active then
            rows.push(command_row("tab." + tab.id, "Switch to " + tab.title, "Desks", "open tab profile " + tab.application, 0, 0))
        end if
    end for
    # Placement IDs are local to this desk. Resolve again at invocation, and
    # keep these transient targets out of the durable shortcut map.
    if s.panel == "commands" and not s.tools.scoped then
        let snapshot = inspect_screen(s)
        if snapshot.is_ok() then
            for shape in snapshot.unwrap().shapes
                rows.push(command_row("inspect." + shape.atom_id, "Inspect " + shape.title + "    /    " + shape.atom_id,
                    "Shapes", shape.module_id + " " + shape.card_id, 0, 0))
            end for
        end if
    end if
    return rows
end fn

# Keep a detached catalogue for the life of a query. Typing only filters
# descriptions. Dispatch always resolves the ID against live state again.
fn filter_commands(t: tool_state)
    t.rows = search_commands(t.catalogue, t.query)
    if t.index >= t.rows.len() then t.index = 0 end if
end fn

fn list_commands(s: Uniscreen)
    let t = s.tools
    let rows: array<desk_command> = []
    let shortcuts = s.panel == "settings"
    for row in screen_commands(s)
        if shortcuts then
            if starts_with(row.id, "tab.") then continue end if
            row.keywords = row.keywords + " " + shortcut_label(row.key, row.mods)
        else if not row.enabled or row.id == "commands" or (t.scoped and not settings_command(row)) then
            continue
        end if
        rows.push(row)
    end for
    t.catalogue = rows
    filter_commands(t)
end fn

fn show_category(s: Uniscreen, category: text)
    leave_storage(s)
    s.panel = "settings"
    s.tools = fresh_tools()
    s.tools.category = category
    if category == "shortcuts" then list_commands(s) end if
end fn

fn bind_key(s: Uniscreen, id: text, key: i64, mods: i64, reset: bool)
    let t = s.tools
    if not reset and key != 0 then
        for row in screen_commands(s)
            if row.id != id and row.key == key and row.mods == mods then
                t.notice = shortcut_label(key, mods) + " is assigned to " + row.title
                return
            end if
        end for
    end if
    let changed = change_binding(s.bindings, id, key, mods, reset)
    if changed.is_error() then
        t.notice = changed.unwrap_error()
        return
    end if
    s.bindings = changed.unwrap()
    t.capturing = ""
    t.confirm_reset = false
    t.notice = "Shortcut updated"
    if key == 0 then t.notice = "Shortcut cleared" end if
    if reset then t.notice = "Default restored" end if
    list_commands(s)
end fn

fn tool_action(s: Uniscreen, id: text) -> bool
    let t = s.tools
    if starts_with(id, "category.") then
        show_category(s, substring(id, 9, id.len() - 9))
        return true
    end if
    if starts_with(id, "cleanup.") then
        if s.panel != "settings" or t.category != "storage" or not s.cleanup.available then return true end if
        if id == "cleanup.preview" then s.cleanup_intent = "preview"
        else if id == "cleanup.apply" and s.cleanup.ready then s.cleanup_intent = "apply"
        else if id == "cleanup.trash" then s.cleanup_intent = "trash"
        else if id == "cleanup.schedule" then s.cleanup_intent = "schedule" end if
        return true
    end if
    if id == "find" then
        leave_storage(s)
        s.tools = fresh_tools()
        s.tools.scoped = true
        s.tools.category = t.category
        s.panel = "commands"
        list_commands(s)
        return true
    end if
    if id == "page.next" or id == "page.back" then
        let count = visible_rows(s.panel == "commands", s.height)
        t.capturing = ""
        let page = t.index / count
        if id == "page.next" then
            t.index = (page + 1) * count
            if t.index >= t.rows.len() then t.index = 0 end if
        else if page > 0 then t.index = (page - 1) * count
        else if t.rows.len() > 0 then t.index = (t.rows.len() - 1) / count * count end if
        t.notice = ""
        t.confirm_reset = false
        return true
    end if
    if starts_with(id, "run.") and s.panel == "commands" then
        perform_command(s, substring(id, 4, id.len() - 4))
        return true
    end if
    if s.panel != "settings" or t.category != "shortcuts" then return false end if
    if starts_with(id, "bind.") then
        let mut i: i64 = 0
        for row in t.rows
            if id == "bind." + row.id then
                t.index = i
                t.capturing = row.id
                t.notice = ""
                t.confirm_reset = false
                return true
            end if
            i = i + 1
        end for
    else if id == "reset" and t.rows.len() > 0 then
        bind_key(s, t.rows[t.index].id, 0, 0, true)
        return true
    else if id == "reset.all" then
        t.capturing = ""
        if t.confirm_reset then
            let none: array<desk_binding> = []
            s.bindings = none
            t.notice = "All defaults restored"
            t.confirm_reset = false
            list_commands(s)
        else
            t.notice = "Select Confirm reset to restore every shortcut"
            t.confirm_reset = true
        end if
        return true
    end if
    return false
end fn

fn create_profile(s: Uniscreen, owner: i32)
    if not reactor_package(owner) or s.books.len() >= 4 then return end if
    let serial = s.books.len() + 1
    append_book(s, personal_tab(serial, package_for(owner), reactor_title(owner),
        "Desk " + Convert.i64_to_text(serial)), desk_none)
    if s.books.len() == serial then s.panel = "rename" end if
end fn

pub fn perform_command(s: Uniscreen, id: text)
    if s.access.visible or s.panel == "review" or s.tools.capturing != "" then return end if
    let mut enabled = false
    for row in screen_commands(s)
        if row.id == id and row.enabled then
            enabled = true
            break
        end if
    end for
    if not enabled then return end if
    let book = current_book(s)
    screen_cancel(s)
    if id == "quit" then s.quit = true
    else if id == "motion" then s.reduce_motion = not s.reduce_motion
    else if id == "wiring" and book.lens.visible then activate(s, "desktop")
    else if starts_with(id, "inspect.") then
        activate(s, "shapes")
        s.inspecting = substring(id, 8, id.len() - 8)
    else if starts_with(id, "category.") then show_category(s, substring(id, 9, id.len() - 9))
    else if starts_with(id, "source.") then
        s.canvas.mode = canvas_mode(substring(id, 7, id.len() - 7))
        s.canvas.failed = 0
    else if starts_with(id, "edge.") then configure(s, substring(id, 5, id.len() - 5))
    else if starts_with(id, "create.") then create_profile(s, command_package(id))
    else if starts_with(id, "place.") or starts_with(id, "preset.") or id == "next_shape" or id == "remove" then
        if on_stage(book.stage) then book.stage = choose_stage(book.stage, book.desk, book.names, "home") end if
        book.lens.visible = false
        if starts_with(id, "preset.") then
            let (placed, table) = place_default(book.desk, book.names, command_package(id))
            edited(book, placed, table)
            return
        end if
        let mut kind = command_piece(id)
        if id == "next_shape" then kind = desk_next
        else if id == "remove" then kind = desk_remove end if
        let (next, names) = desktop_input(book.desk, book.names, kind, 0, 0)
        edited(book, next, names)
    else activate(s, id) end if
end fn

# Process input only in the focused inlay. Search never dispatches a key
# binding, and a captured chord never executes the operation it describes.
fn tools_key(s: Uniscreen, key: i64, mods: i64)
    let t = s.tools
    let palette = s.panel == "commands"
    let shortcuts = not palette and t.category == "shortcuts"
    if t.capturing != "" then
        if key == 0 then return end if
        if key == 27 then
            t.capturing = ""
            t.notice = ""
        else if key == 127 and mods == 0 then bind_key(s, t.capturing, 0, 0, false)
        else bind_key(s, t.capturing, key, mods, false) end if
        return
    end if
    if key == 27 then
        if t.confirm_reset then
            t.confirm_reset = false
            t.notice = ""
        else if palette and t.scoped then show_category(s, t.category)
        else screen_cancel(s) end if
        return
    end if
    if mods >= 2 then
        if shortcuts and key == 8 and mods == 2 then activate(s, "reset") end if
        return
    end if
    if not palette and key == 9 then
        let paths = categories()
        let mut i: i64 = 0
        while i < paths.len() and paths[i] != t.category
            i = i + 1
        end while
        let mut step: i64 = 1
        if mods == 1 then step = paths.len() - 1 end if
        show_category(s, paths[(i + step) % paths.len()])
        return
    end if
    if not palette and key == 47 then activate(s, "find")
    else if palette or shortcuts then
        if key == 1003 or (key == 9 and mods == 1) then step_result(t, -1)
        else if key == 1004 or key == 9 then step_result(t, 1)
        else if key == 1001 then activate(s, "page.back")
        else if key == 1002 then activate(s, "page.next")
        else if key == 13 and t.rows.len() > 0 then
            let id = t.rows[t.index].id
            if palette then perform_command(s, id)
            else activate(s, "bind." + id) end if
        else if key == 8 or (key >= 32 and key <= 126) then
            s.entry = t.query
            edit_entry(s, key, mods == 1)
            t.query = s.entry
            s.entry = ""
            t.index = 0
            t.notice = ""
            t.confirm_reset = false
            filter_commands(t)
        end if
    else if t.category == "storage" then
        # Never bind Enter or a global command to the destructive operation.
        if key == 116 and mods == 0 then activate(s, "cleanup.trash")
        else if key == 112 and mods == 0 then activate(s, "cleanup.preview")
        else if key == 127 and mods == 1 then activate(s, "cleanup.apply")
        else if key == 115 and mods == 0 then activate(s, "cleanup.schedule") end if
    else if t.category == "drawer" and key == 1001 then configure(s, "minus")
    else if t.category == "drawer" and key == 1002 then configure(s, "plus")
    else
        let id = command_for(screen_commands(s), key, mods)
        if id == "canvas" or id == "access" or id == "theme" or id == "motion" then activate(s, id) end if
    end if
end fn

fn activate(s: Uniscreen, id: text)
    if id == "block" or id == "" then return end if
    if (s.panel == "commands" or s.panel == "settings") and tool_action(s, id) then return end if
    if s.panel == "shapes" and (id == "next" or id == "previous") then
        inspect_step(s, id == "previous")
        return
    end if
    if s.panel == "canvas" then
        let mode = canvas_mode(id)
        if mode >= 0 then
            if mode == plain_canvas or canvas_handle(s.canvas, mode, s.reduce_motion) > 0 then
                s.canvas.mode = mode
                s.canvas.failed = 0
            end if
            return
        end if
        if id == "motion" then
            s.reduce_motion = not s.reduce_motion
            return
        end if
    end if
    if s.panel == "review" and (id == "restore" or id == "forget" or id == "previous" or id == "next") then
        review_action(s, id)
        return
    end if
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
    if id == "category.drawer" then
        show_category(s, "drawer")
        return
    end if
    if id == "access" then
        open_access(s.access)
        return
    end if
    if id == "usage" then
        add_wiring_desk(s)
        return
    end if
    if id == "review" and current_book(s).pending.len() > 0 then
        s.panel = "review"
        return
    end if
    if system_inlay(id).is_ok() or id == "rename" or id == "drawer" or id == "canvas" or id == "shapes"
        or id == "arrangements" or id == "commands" then
        s.panel = id
        if id == "commands" then list_commands(s) end if
        if id == "terminal" then s.reply = "desk    cards    shapes    inspect atom-ID    clear" end if
        return
    end if
    for tab in s.strip.tabs
        if id == "tab." + tab.id or id == "profile." + tab.id then
            switch_to(s, tab.id)
            return
        end if
    end for
    let tab = active_desk(s.strip).unwrap()
    if id == "profile" and picking then
        create_profile(s, menu.detail)
        return
    end if
    if id == "new" and s.books.len() < 4 then
        let serial: i64 = s.books.len() + 1
        append_book(s, personal_tab(serial, tab.package_id, tab.application,
            "Desk " + Convert.i64_to_text(serial)), desk_none)
        return
    end if
    let book = current_book(s)
    if id == "desktop" or id == "wiring" then
        if id == "wiring" and on_stage(book.stage) and offers_ports(book.desk, book.names) then
            book.stage = choose_stage(book.stage, book.desk, book.names, "home")
        end if
        if book.lens.visible != (id == "wiring") then toggle_wires(book.lens) end if
        return
    end if
    if id == "snap" then
        book.snap = not book.snap
        return
    end if
    if id == "home" or id == "across" or id == "down" or id == "stage" or id == "collapse" then
        book.lens.visible = false
        book.stage = choose_stage(book.stage, book.desk, book.names, id)
        return
    end if
    if id == "undo" or id == "redo" then
        let (history, next, names) = replay(book.history, book.desk, book.names, id == "undo")
        if next.page.revision != book.desk.page.revision then
            remap_links(book, next)
            book.ui = new_launcher(next)
            book.ui.menu = installed_reactor(s.metrics.installed, s.signal)
            if on_stage(book.stage) then book.stage = choose_stage(book.stage, book.desk, book.names, "home") end if
        end if
        book.desk = next
        book.names = names
        book.history = history
        return
    end if
    if id == "reactor" or id == "context" then
        if on_stage(book.stage) then book.stage = choose_stage(book.stage, book.desk, book.names, "home") end if
        book.lens.visible = false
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
    if s.access.visible then
        access_pointer(s.access, command, x, y)
        access_choice(s)
        return
    end if
    if command == desk_move and s.panel == "" and not book.ui.menu.visible and s.armed.action == ""
        and book.desk.drag == 0 and book.ui.pressed == none_index and book.lens.pressed == none_index
        and book.lens.source < 0 then
        s.tip = hover_tip(s.tip, controls(s), s.ms, x, y, s.width, s.height)
        if s.tip.id != "" then return end if
    end if
    if command == desk_press then
        s.armed = idle_press()
        if x < 0 or x >= 1000 or y < 0 or y >= 1000 then return end if
        let hit = target(s, x, y)
        if not starts_with(hit, "tip.") and hit != "block" then s.tip = no_tip() end if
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
                if starts_with(held.action, "tip.") then
                    let action = tip_action(s.tip.id)
                    if held.action == "tip." + action then activate(s, action) end if
                else activate(s, held.action) end if
            end if
        end if
        return
    end if
    if s.panel != "" or on_stage(book.stage) then return end if
    if book.lens.visible then
        let count = wire_count(book.wires)
        wire_pointer(book.lens, book.wires, book.desk, book.names, command, x, y)
        changed_links(book, count)
        return
    end if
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
        else if key == 46 then glyph = "."
        else if (s.panel == "settings" or s.panel == "commands") and (key == 43 or (key == 61 and shifted)) then glyph = "+" end if
        s.entry = s.entry + glyph
    end if
end fn

pub fn screen_key(s: Uniscreen, key: i64, shifted: bool)
    let mut mods: i64 = 0
    if shifted then mods = 1 end if
    screen_chord(s, key, mods)
end fn

fn bound_action(s: Uniscreen, key: i64, mods: i64) -> text
    let rows = screen_commands(s)
    let id = command_for(rows, key, mods)
    if id != "" then return id end if
    # The original bare K remains a desk-only alias until either key is remapped.
    if key == 107 and mods == 0 then
        for binding in s.bindings
            if binding.id == "commands" or (binding.key == 107 and binding.mods == 0) then return "" end if
        end for
        return "commands"
    end if
    return ""
end fn

pub fn screen_chord(s: Uniscreen, key: i64, mods: i64)
    s.armed = idle_press()
    let shifted = mods % 2 == 1
    let book = current_book(s)
    if s.access.visible then
        if mods >= 2 or (mods != 0 and key == 13) then return end if
        let mut code = key as i32
        if key >= 1001 and key <= 1004 then code = 9 end if
        access_key(s.access, code)
        access_choice(s)
        return
    end if
    if s.tools.capturing != "" then
        tools_key(s, key, mods)
        return
    end if
    # Protect typed drafts, consent and the Reactor's own search.
    if mods >= 2 and (s.panel == "terminal" or s.panel == "rename" or book.ui.menu.visible) then return end if
    if mods >= 2 then
        let id = bound_action(s, key, mods)
        if s.panel == "review" then
            if id == "access" then activate(s, "access") end if
        else if (key == 112 and mods == 3) or id == "commands" then
            activate(s, "commands")
        else if s.panel == "settings" or s.panel == "commands" then tools_key(s, key, mods)
        else if s.panel == "" and not s.tip.keyboard and id != "" then perform_command(s, id) end if
        return
    end if
    if s.panel == "settings" or s.panel == "commands" then
        tools_key(s, key, mods)
        return
    end if
    if s.panel == "" and not book.ui.menu.visible and book.desk.drag == 0 and book.lens.source < 0 then
        if (key == 47 or key == 63) and mods == 0 then
            if s.tip.keyboard then s.tip = no_tip()
            else
                s.tip = Tooltip { id: "activity", since: s.ms, crossing_until: -1, keyboard: true, alternate: false }
            end if
            return
        end if
        if s.tip.keyboard then
            if key == 1001 or key == 1002 then s.tip = cycle_tip(s.tip, controls(s), key == 1001)
            else if key == 9 or key == 1004 or key == 1003 then
                s.tip.alternate = not s.tip.alternate and tip_action(s.tip.id) != ""
            else if key == 13 then
                let mut action = s.tip.id
                if s.tip.alternate then action = tip_action(action) end if
                s.tip = no_tip()
                activate(s, action)
            else if key == 27 then s.tip = no_tip() end if
            return
        end if
    end if
    s.tip = no_tip()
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
    if s.panel == "review" then
        if key == 27 then screen_cancel(s)
        else if key == 1001 then review_action(s, "previous")
        else if key == 1002 then review_action(s, "next")
        else if bound_action(s, key, mods) == "access" then activate(s, "access")
        else if key == 9 then
            # A newly opened review has no selected action. Changing the
            # recipient also clears focus so Return cannot act on another link.
            let mut primary = "restore"
            if not s.access.granted then primary = "access" end if
            if s.review_focus == primary or (shifted and s.review_focus == "") then s.review_focus = "forget"
            else s.review_focus = primary end if
        else if key == 13 and mods == 0 and s.review_focus != "" then
            for c in controls(s)
                if c.id == s.review_focus and c.enabled then
                    activate(s, c.id)
                    return
                end if
            end for
        end if
        return
    end if
    if s.panel == "" and book.lens.visible and ((key == 9 and not shifted)
        or key == 13 or key == 127 or key == 27) then
        let count = wire_count(book.wires)
        wire_key(book.lens, book.wires, book.desk, book.names, key as i32)
        changed_links(book, count)
        return
    end if
    if key == 27 then screen_cancel(s)
    else if s.panel == "terminal" or s.panel == "rename" then edit_entry(s, key, shifted)
    else if s.panel == "shapes" and (key == 9 or key == 1001 or key == 1002) then
        inspect_step(s, key == 1001 or (key == 9 and shifted))
    else if s.panel == "canvas" then
        if key == 13 then screen_cancel(s)
        else if key == 116 then activate(s, "theme")
        else if key == 109 then activate(s, "motion")
        else if key >= 49 and key <= 52 then
            let options = ["plain", "field", "image", "movie"]
            activate(s, options[key - 49])
        else if bound_action(s, key, mods) == "canvas" then screen_cancel(s) end if
    else if s.panel != "" then
        let id = bound_action(s, key, mods)
        if id == "drawer" or (id == "shapes" and (s.panel == "activity" or s.panel == "shapes"))
            or (s.panel == "arrangements" and (id == "new" or id == "rename")) then activate(s, id) end if
    else if key == 13 and not book.lens.visible and card_count(book.desk.page) == 0 then
        let (next, names) = place_sample(book.desk, book.names)
        edited(book, next, names)
    else if key == 9 then
        let mut index: i64 = 0
        while s.strip.tabs[index].id != s.strip.active
            index = index + 1
        end while
        let mut step: i64 = 1
        if shifted then step = s.books.len() - 1 end if
        switch_to(s, s.strip.tabs[(index + step) % s.books.len()].id)
    else
        let id = bound_action(s, key, mods)
        if id != "" then perform_command(s, id) end if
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
    out = bar_caption(out, words, x, box.y + 28, box.title, text_reading, role_ink)
    if s.panel == "review" then
        let book = current_book(s)
        let pair = book.pending[s.review_index]
        let name = instrument_title(instrument(book.desk, book.names, pair.source))
        out = bar_caption(out, words, x, 365, "MONITOR    /    USAGE            →            SIGNAL    /    USAGE", text_ambient, role_ink_dim)
        out = bar_caption(out, words, x, 412, name + "  #" + Convert.i32_to_text(pair.source + 1)
            + "    →    Peak  #" + Convert.i32_to_text(pair.target + 1), text_reading, role_display)
        out = bar_caption(out, words, x, 490, "Calculate peak and mean usage over 30 seconds.", text_label, role_ink)
        let mut status = "Ready to reconnect for this session."
        if not book.wires.compatible then status = "Compatible Monitor and Signal packages required."
        else if not s.access.granted then status = "Off until you grant access and reconnect." end if
        out = bar_caption(out, words, x, 534, status, text_label, role_ink_dim)
        if s.reply != "" then out = bar_caption(out, words, x, 655, s.reply, text_label, role_accent)
        else
            out = bar_caption(out, words, x, 665, "Tab to choose    /    Enter to confirm    /    Esc to close", text_ambient, role_ink_dim)
        end if
    else if s.panel == "shapes" then
        let result = inspect_screen(s)
        if result.is_error() then return bar_caption(out, words, x, 385, result.unwrap_error(), text_label, role_accent) end if
        let shot = result.unwrap()
        if shot.shapes.len() == 0 then return bar_caption(out, words, x, 385, "Empty desk", text_label, role_ink_dim) end if
        let at = shape_at(shot, s.inspecting)
        let item = shot.shapes[at]
        out = bar_caption(out, words, x, 367, shorten(shot.tab.title, 24) + "     /     "
            + Convert.i64_to_text(at + 1) + " of " + Convert.i64_to_text(shot.shapes.len()), text_ambient, role_ink_dim)
        out = bar_caption(out, words, x, 412, item.title, text_reading, role_display)
        let mut state = item.state
        if item.staged then state = state + "    /    staged" end if
        let mut ink = role_ink_dim
        if item.state == "live" then ink = role_accent end if
        out = bar_caption(out, words, x + 265, 425, to_upper(state), text_ambient, ink)
        out = bar_caption(out, words, x, 486, item.module_id + "     /     " + item.atom_id, text_label, role_ink)
        out = line(out, depth_surface, role_line, x, 546, right - 25, 546, false)
        out = bar_glyph(out, "shapes", x + 7, 598, s.width, s.height, role_ink)
        out = bar_caption(out, words, x + 27, 586, shape_route(shot, item), text_label, role_ink)
        out = bar_caption(out, words, x, 661, item.card_id + "     /     " + shot.tab.id + "     /     rev "
            + Convert.i64_to_text(shot.revision), text_ambient, role_ink_dim)
    else if s.panel == "activity" then
        let book = current_book(s)
        let tab = active_desk(s.strip).unwrap()
        out = bar_caption(out, words, x, 376, shorten(tab.title, 44), text_label, role_ink)
        out = bar_caption(out, words, x, 450, card_summary(book) + "     Revision "
            + Convert.i32_to_text(book.desk.page.revision), text_label, role_ink)
        out = bar_caption(out, words, x, 530, Convert.i32_to_text(ledger_permitted(book.desk.policy))
            + " permitted of " + Convert.i32_to_text(ledger_length(book.desk.policy))
            + " recorded decisions", text_label, role_ink_dim)
        if offers_ports(book.desk, book.names) then
            out = bar_caption(out, words, x, 600, Convert.i32_to_text(wire_count(book.wires)) + " connected    /    "
                + Convert.i64_to_text(book.pending.len()) + " saved offline    /    "
                + Convert.i32_to_text(ledger_length(book.wires.policy)) + " wiring decisions", text_label, role_ink)
        end if
    else if s.panel == "terminal" or s.panel == "rename" then
        let mut hint = "Enter a title and press Return"
        if s.panel == "terminal" then hint = "READ ONLY     /     CURRENT DESK" end if
        out = bar_caption(out, words, x, 365, hint, text_ambient, role_ink_dim)
        out = bar_caption(out, words, x, 426, ">  " + s.entry + "_", text_label, role_ink)
        out = line(out, depth_surface, role_line, x, 465, x + 450, 465, false)
        if s.reply != "" then out = bar_caption(out, words, x, 580, s.reply, text_label, role_ink) end if
    end if
    return out
end fn

# Time and Workspace publish no ports. Show their stable atom IDs in place.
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
        out = bar_caption(out, words, at.x + 12, at.y + 16, instrument_title(kind), text_label, role_ink)
        out = bar_caption(out, words, at.x + 12, at.y + 48, instrument_id(kind), text_ambient, role_ink_dim)
        i = i + 1
    end while
    out = bar_caption(out, words, 22, 952, "No ports published on this desk", text_ambient, role_ink_dim)
    return (out, words)
end fn

fn surface(s: Uniscreen, v: Viewport) -> (Scene, vec<text>)
    if s.panel == "canvas" then
        return (fill(new_scene(1000, 1000), depth_surface, role_field, 0, 0, 1000, 1000), vec_new<text>())
    end if
    let book = current_book(s)
    if offers_ports(book.desk, book.names) then
        let p = project_core(book.desk, rectangle_at(0, 0, v.width, v.height))
        if p.refusal != "" then
            let words = vec_new<text>()
            return (bar_caption(new_scene(1000, 1000), words, 20, 110, p.refusal, text_label, role_ink), words)
        end if
        if on_stage(book.stage) then
            return connected_stage(book.stage, book.desk, book.names, v, s.feed, book.wires, s.signal)
        end if
        let view = Viewport { width: v.width, height: v.height, dark: s.dark,
            utc_day: v.utc_day, utc_seconds: v.utc_seconds, pointer_x: v.pointer_x, pointer_y: v.pointer_y }
        if s.panel != "" or s.access.visible then
            view.pointer_x = -1
            view.pointer_y = -1
        end if
        let (base, words) = describe_connected_desktop(book.desk, book.names, view, s.feed,
            book.wires, s.signal, book.lens.visible)
        let mut stamp = s.ms
        if s.reduce_motion or s.access.visible or s.panel != "" then stamp = -1 end if
        let drawn = describe_wires(base, words, view, book.lens, book.wires, book.desk, book.names, stamp)
        return (describe_launcher(drawn, words, view, book.ui), words)
    end if
    if book.lens.visible then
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
        return (bar_caption(frame.scene, words, 20, 110, frame.core.refusal, text_label, role_ink), words)
    end if
    return (frame.scene, words)
end fn

# Invalidate a press when the output changes, even if its release is
# queued before the next paint. Other presenters may resize at paint time.
pub fn resize_screen(s: Uniscreen, width: i32, height: i32)
    if width > 0 and height > 0 and (s.width != width or s.height != height) then
        s.width = width
        s.height = height
        s.tools.capturing = ""
        s.tools.confirm_reset = false
        s.tools.notice = ""
        s.armed = idle_press()
        s.tip = no_tip()
        let book = current_book(s)
        clear_gesture(book)
        if s.access.visible then
            access_key(s.access, 27)
            open_access(s.access)
        end if
        if book.ui.pressed != none_index then choose(book, reactor_escape, 0) end if
        if book.desk.drag != 0 then
            let (next, words) = desktop_input(book.desk, book.names, desk_cancel, 0, 0)
            book.desk = next
            book.names = words
        end if
    end if
end fn

fn tip_detail(s: Uniscreen, id: text) -> text
    let book = current_book(s)
    if id == "settings" or id == "desktop" then
        let mut look = "Light"
        if s.dark then look = "Dark" end if
        let mut name = canvas_name(s.canvas.mode)
        let handle = canvas_handle(s.canvas, s.canvas.mode, s.reduce_motion)
        if handle <= 0 or handle == s.canvas.failed then name = "Plain" end if
        return name + "    /    " + look
    end if
    if id == "activity" or id == "terminal" then
        let result = inspect_screen(s)
        if result.is_error() then return "Desk unavailable" end if
        let snapshot = result.unwrap()
        let mut n: i64 = 0
        for link in snapshot.wires
            if link.connected then n = n + 1 end if
        end for
        return Convert.i64_to_text(snapshot.shapes.len()) + " shapes    /    " + Convert.i64_to_text(n) + " connected"
    end if
    if id == "wiring" then return Convert.i32_to_text(wire_count(book.wires)) + " connected    /    "
        + Convert.i64_to_text(book.pending.len()) + " saved offline" end if
    if id == "commands" then return "Search actions, desks and atoms" end if
    if id == "reactor" then return "Applications and profiles" end if
    if id == "drawer" then return s.drawer.edge + "    /    " + Convert.i64_to_text(s.drawer.anchor / 10) + "%" end if
    return active_desk(s.strip).unwrap().title
end fn

# Lambda's standalone instruments assume a fixed P. Adapt only their own
# generated text primitives. Never edit a shared label or a stored shape.
fn access_caption(label: text, key: text) -> text
    if key == "P" then return label end if
    if label == "ACCESS   P" then
        if key == "" or key.len() > 4 then return "ACCESS" end if
        return "ACCESS   " + key
    end if
    if label == "Press P to revisit permissions." then
        if key == "" then return "Review access in Settings." end if
        return "Press " + key + " to revisit permissions."
    end if
    if label == "Press P to review access" or label == "P to allow Monitor access"
        or label == "Press P to allow Monitor access." then
        if key == "" or key.len() > 10 then return "Review access in Settings" end if
        return key + " to review access"
    end if
    return label
end fn

fn access_labels(scene: Scene, words: vec<text>, first: i32, key: text)
    if key == "P" then return end if
    let mut i = first
    while i < primitive_count(scene)
        if scene_cell(scene.kind, i) == draw_text then
            let before = vec_get(words, scene_cell(scene.text, i)).unwrap_or("")
            let after = access_caption(before, key)
            if before != after then
                let handle = vec_length(words)
                let _ = vec_push(words, after)
                set_scene_cell(scene.text, i, handle)
                set_scene_cell(scene.text_len, i, after.len() as i32)
            end if
        end if
        i = i + 1
    end while
end fn

pub fn screen_scene(s: Uniscreen, v: Viewport) -> (Scene, vec<text>)
    resize_screen(s, v.width, v.height)
    let book = current_book(s)
    let (scene, words) = surface(s, v)
    let mut access_key_name = "P"
    for binding in s.bindings
        if binding.id == "access" then access_key_name = shortcut_label(binding.key, binding.mods) end if
    end for
    if access_key_name != "P" and offers_ports(book.desk, book.names) then
        access_labels(scene, words, 0, access_key_name)
    end if
    lay_canvas(scene, s.canvas, s.reduce_motion)
    let b = bar_state(s)
    let bottom = band(s.height)
    # Cover Lambda's standalone reaction strip, including its boundary stroke.
    let mut cover = desk_dock_height + 2
    if s.panel == "canvas" then cover = bottom end if
    let mut out = fill(scene, depth_surface, role_field, 0, 0, 1000, cover)
    out = line(out, depth_surface, role_line, 0, bottom, 1000, bottom, false)
    if book.lens.visible and s.panel == "" and not s.access.visible and offers_ports(book.desk, book.names)
        and (book.lens.source >= 0 or book.lens.note != "") then
        let hint = access_caption(connection_hint(book.lens, book.wires, book.desk, book.names), access_key_name)
        out = bar_caption(out, words, 18, bottom + 7, shorten(hint, s.width * 58 / 700), text_ambient, role_ink_dim)
    end if
    let items = controls(s)
    if s.tip.crossing_until >= 0 and s.ms >= s.tip.crossing_until then
        s.tip = hover_tip(s.tip, items, s.ms, v.pointer_x, v.pointer_y, s.width, s.height)
    end if
    if book.ui.menu.visible and book.ui.menu.detail != desk_none and not book.ui.dragging then
        out = bar_caption(out, words, 800, 282, "PERSONAL PROFILES", text_ambient, role_ink)
    end if
    for c in items
        let hover = contains_point(c, v.pointer_x, v.pointer_y)
        if c.style == "canvas" or c.style == "tool" or c.style == "result" then continue end if
        if c.style == "port" then
            let mut ink = role_ink
            if hover or c.id == "review" or (c.id == "access" and s.access.granted) then ink = role_accent end if
            out = bar_glyph(out, c.id, c.x + c.w / 2, c.y + c.h / 2, s.width, s.height, ink)
            continue
        end if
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
                out = bar_caption(out, words, x, c.y - 20000 / s.height, "Drawer", text_ambient, role_ink)
            end if
            continue
        end if
        if c.style != "" then
            out = paint_key(out, words, b, c, (hover or s.tip.id == c.id) and c.id != "block")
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
        out = bar_caption(out, words, c.x + 10, c.y + 10, c.title, size, role)
    end for
    if s.panel == "settings" or s.panel == "commands" then
        out = paint_tools(out, words, v, items, s.tools, s.panel == "commands", s.drawer, s.dark, s.reduce_motion,
            s.canvas, s.access.granted, s.output_name, s.refresh_millihz, s.cleanup)
    end if
    if s.panel == "canvas" then out = paint_canvas_dock(out, words, v, s.canvas, s.reduce_motion, items) end if
    if s.panel == "" and not s.access.visible and tip_ready(s.tip, s.ms) then
        for c in items
            if s.tip.id == c.id and tip_source(c) then
                out = paint_tip(out, words, v, s.tip, c, s.ms, s.reduce_motion, tip_detail(s, c.id), s.bindings)
            end if
        end for
    end if
    if s.access.visible then
        let first = primitive_count(out)
        out = describe_access(out, words, v, s.access)
        access_labels(out, words, first, access_key_name)
    end if
    return (out, words)
end fn
