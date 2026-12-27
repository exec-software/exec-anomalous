# Content and geometry belong to the same sample. Keep the scene's own text
# table alive for exactly as long as the display list that refers to it.
module oculus.lambda.instruments

import nil.std.core
import nil.std.collections
import lambda.lattice.document
import lambda.lattice.operation
import lambda.surface.desktop
import oculus.lambda.dock_adapter
import lambda.surface.scene
import lambda.surface.instruments
import lambda.surface.reactor
import lambda.surface.launcher
import lambda.surface.reactor_view
import oculus.window.geometry
import oculus.compositor.clipping
import oculus.compositor.damage
import oculus.lattice.cell
import oculus.lattice.resolve
import oculus.lattice.pointing
import oculus.lambda.core

pub struct instrument_frame
    core: core_frame
    scene: Scene
    labels: vec<text>
    kinds: vec<i32>
    hover: i32
    dock: i32
    sample: bool
    second: i32
    day: i32
    dark: bool
    reason: text
    captured: bool
    preview: Rect
    # Lambda replaces the menu as a unit while mutating the launcher. Retain
    # the displayed menu and gesture separately for damage and stale input.
    ui: Launcher
    menu: Reactor
    pressed: i32
    dragging: bool
    pointer_x: i32
    pointer_y: i32
end struct

# Callers with only a time of day have no date to show on the calendar.
pub fn describe_core(desk: Desktop, names: vec<text>, bounds: rectangle, pointer: point,
                     utc_seconds: i32, dark: bool) -> instrument_frame
    return describe_instruments(desk, names, new_launcher(desk), bounds, pointer, -1, utc_seconds, dark)
end fn

# Keep one launcher per desktop. The host supplies UTC days since 1970 and
# seconds within the day. Pointer coordinates and bounds are physical.
pub fn describe_instruments(desk: Desktop, names: vec<text>, ui: Launcher, bounds: rectangle,
                            pointer: point, utc_day: i32, utc_seconds: i32, dark: bool) -> instrument_frame
    let frame = project_core(desk, bounds)
    let mut result = instrument_frame {
        core: frame, scene: new_scene(1000, 1000), labels: vec_new<text>(), kinds: vec_new<i32>(),
        hover: none_index, dock: desk_none, sample: false, second: utc_seconds, dark: dark,
        reason: desk.reason, captured: desk.drag != 0, preview: desk.preview, day: utc_day,
        ui: ui, menu: ui.menu, pressed: ui.pressed, dragging: ui.dragging, pointer_x: -1, pointer_y: -1
    }
    if frame.refusal != "" then return result end if
    # Lambda's instrument scene depicts the free Core. Never render it behind
    # the host's back when a different view has exclusive use of the output.
    if frame.staged then
        result.core.refusal = "stage requires its own content presenter"
        return result
    end if
    if bounds.width > 1000000 or bounds.height > 1000000 then
        result.core.refusal = "output exceeds Lambda's coordinate range"
        return result
    end if
    let mut v = Viewport {
        width: bounds.width as i32, height: bounds.height as i32, utc_seconds: utc_seconds,
        utc_day: utc_day, pointer_x: -1, pointer_y: -1, dark: dark
    }
    if point_inside(pointer, bounds) or ui.dragging then
        v.pointer_x = coordinate(pointer.x - bounds.origin.x, bounds.width)
        v.pointer_y = coordinate(pointer.y - bounds.origin.y, bounds.height)
        result.pointer_x = v.pointer_x
        result.pointer_y = v.pointer_y
        result.hover = core_card_at(frame, pointer.x, pointer.y) as i32
        result.dock = exec_anomalous_oculus_dock_hit(desk, names, v.width, v.height, dark,
            v.pointer_x, v.pointer_y)
        result.sample = card_count(desk.page) == 0 and sample_hit(v.pointer_x, v.pointer_y)
    end if
    let mut index: i32 = 0
    while index < card_count(desk.page)
        result.kinds = vec_push(result.kinds, instrument(desk, names, index))
        index = index + 1
    end while
    let (scene, labels) = describe_desktop(desk, names, v)
    result.scene = describe_launcher(scene, labels, v, ui)
    result.labels = labels
    return result
end fn

# Presenter actions belong to the host. Quit is a request for this surface,
# and every change to the document still goes through Lambda's controller.
pub struct presenter_result
    desk: Desktop
    names: vec<text>
    dark: bool
    quit: bool
end struct

pub fn place_sample(desk: Desktop, names: vec<text>) -> (Desktop, vec<text>)
    let (clock, first) = desktop_input(desk, names, desk_clock, 0, 0)
    if clock.reason != "" then return (clock, first) end if
    let (geometry, second) = desktop_input(clock, first, desk_geometry, 0, 0)
    if geometry.reason != "" then return (geometry, second) end if
    return desktop_input(geometry, second, desk_stats, 0, 0)
end fn

fn same_menu(a: Reactor, b: Reactor) -> bool
    return a.visible == b.visible and a.query == b.query and a.detail == b.detail and a.active == b.active
end fn

fn current_launcher(frame: instrument_frame) -> bool
    return same_menu(frame.menu, frame.ui.menu) and frame.pressed == frame.ui.pressed
        and frame.dragging == frame.ui.dragging
end fn

# A package is indivisible. If it cannot fit in a single Oculus frame, keep
# the original page and names together and retain the decisions Lambda made.
fn launch_result(result: presenter_result, changed: Desktop, names: vec<text>) -> presenter_result
    if card_count(changed.page) > cell_capacity then
        let mut refused = changed
        refused.page = result.desk.page
        refused.selected = result.desk.selected
        refused.reason = "This layout exceeds the Oculus card limit."
        result.desk = refused
        return result
    end if
    result.desk = changed
    result.names = names
    return result
end fn

# Route typed characters, navigation and semantic selections to the same
# controller as the pointer. A new search can change rows without editing the page.
pub fn reactor_action(desk: Desktop, names: vec<text>, frame: instrument_frame,
                      action: i32, value: i32) -> presenter_result
    let result = presenter_result { desk: desk, names: names, dark: frame.dark, quit: false }
    if not accepts_frame(desk, frame.core) or not current_launcher(frame) then return result end if
    let (changed, table) = launch_action(frame.ui, desk, names, action, value)
    return launch_result(result, changed, table)
end fn

pub fn instrument_input(desk: Desktop, names: vec<text>, frame: instrument_frame,
                        command: i32, x: i64, y: i64) -> presenter_result
    let mut result = presenter_result { desk: desk, names: names, dark: frame.dark, quit: false }
    if not accepts_pointer(desk, frame.core, command, x, y) or not current_launcher(frame) then
        return result
    end if
    let bounds = frame.core.bounds
    let local_x = coordinate(x - bounds.origin.x, bounds.width)
    let local_y = coordinate(y - bounds.origin.y, bounds.height)
    if frame.menu.visible then
        if command == desk_cancel then return reactor_action(desk, names, frame, reactor_escape, 0) end if
        let (picked, table) = launch_pointer(frame.ui, desk, names, command, local_x, local_y)
        return launch_result(result, picked, table)
    end if
    if command == desk_press then
        let action = exec_anomalous_oculus_dock_hit(desk, names, bounds.width as i32,
            bounds.height as i32, frame.dark, local_x, local_y)
        if action == desk_reactor then return reactor_action(desk, names, frame, reactor_open, 0) end if
        if action == desk_theme or action == desk_quit then
            if action == desk_theme then result.dark = frame.dark == false end if
            result.quit = action == desk_quit
            return result
        end if
        if card_count(desk.page) == 0 and sample_hit(local_x, local_y) then
            let (sample, table) = place_sample(desk, names)
            result.desk = sample
            result.names = table
            return result
        end if
    end if
    let (changed, updated) = core_pointer(desk, names, frame.core, command, x, y)
    result.desk = changed
    result.names = updated
    return result
end fn

# Geometry readings are in thousandths. They can change even if an edge
# still falls in the same physical pixel on a compact output.
fn preview_changed(a: Rect, b: Rect) -> bool
    return a.x != b.x or a.y != b.y or a.width != b.width or a.height != b.height
end fn

pub fn instrument_damage(before: instrument_frame, after: instrument_frame) -> damage_tracker
    let a = before.core
    let b = after.core
    let dirty = core_damage(a, b)
    if b.refusal != "" then return dirty end if
    if a.refusal != "" or rectangles_equal(a.bounds, b.bounds) == false then return dirty end if
    let was_empty = vec_length(before.kinds) == 0
    let empty = vec_length(after.kinds) == 0
    let moved = before.pointer_x != after.pointer_x or before.pointer_y != after.pointer_y
    if before.dark != after.dark or before.reason != after.reason or was_empty != empty
            or before.sample != after.sample or not same_menu(before.menu, after.menu)
            or before.dragging != after.dragging or (after.dragging and moved) then
        mark_everything(dirty, b.bounds)
        return dirty
    end if
    if before.dock != after.dock or (a.selected == none_index) != (b.selected == none_index) then
        mark_damaged(dirty, rectangle_at(b.bounds.origin.x, b.bounds.origin.y, b.bounds.width,
                                        b.bounds.height * desk_dock_height / 1000 + 1))
    end if
    if before.hover != after.hover then
        if before.hover != none_index then mark_damaged(dirty, a.places[before.hover].area) end if
        if after.hover != none_index then mark_damaged(dirty, b.places[after.hover].area) end if
    end if
    let revision = a.revision != b.revision
    # Cancel leaves the last preview in the controller but stops displaying it.
    let measuring = before.captured != after.captured or preview_changed(before.preview, after.preview)
    let mut index: i32 = 0
    while index < vec_length(after.kinds)
        let kind = value_at(after.kinds, index)
        let reading = revision or (measuring and (a.selected == index or b.selected == index))
        if (kind == desk_stats and revision) or (kind == desk_clock and before.second != after.second)
                or (kind == desk_calendar and before.day != after.day)
                or (kind == desk_geometry and reading) or edge(before.kinds, index) != kind then
            mark_damaged(dirty, b.places[index].area)
        end if
        index = index + 1
    end while
    return dirty
end fn
