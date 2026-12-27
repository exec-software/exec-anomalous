module oculus.lambda.smoke

import nil.std.core
import nil.std.collections
import nil.std.text
import lambda.lattice.document
import lambda.lattice.operation
import lambda.host.permission
import lambda.surface.desktop
import oculus.lambda.dock_adapter
import lambda.surface.reactor
import lambda.surface.launcher
import oculus.window.geometry
import oculus.compositor.clipping
import oculus.compositor.damage
import oculus.lattice.cell
import oculus.lattice.resolve
import oculus.lattice.painting
import oculus.lambda.core
import oculus.lambda.instruments
import lambda.surface.scene
import oculus.lambda.scene_cells

fn expect(label: text, ok: bool) -> i32
    if ok then
        println(label)
        return 0
    end if
    println("FAILED: " + label)
    return 1
end fn

# Walk the real planner. A correct area with a skipped offset would still
# leave a stripe of old pixels after the drag.
fn patches_cover(dirty: damage_tracker) -> bool
    let mut index: i64 = 0
    while index < dirty.count
        let area = dirty.regions[index].rect
        let mut taken: i64 = 0
        while taken < area.width * area.height
            let plan = next_patch(area, taken)
            let pixels = patch_pixels(plan)
            if pixels <= 0 or pixels > patch_pixel_capacity then return false end if
            if rectangle_contains(area, plan.area) == false then return false end if
            let offset = (plan.area.origin.y - area.origin.y) * area.width
                       + plan.area.origin.x - area.origin.x
            if offset != taken then return false end if
            taken = taken + pixels
        end while
        if taken != area.width * area.height then return false end if
        index = index + 1
    end while
    return dirty.count > 0
end fn

# These are display fixtures. Use the same Lambda operations that produce
# the page a host receives. The presenter itself never edits a page.
fn check_stage(desk: Desktop, names: vec<text>, bounds: rectangle) -> i32
    let first = text_of(names, edge(desk.page.card_molecule, 0))
    let second = text_of(names, edge(desk.page.card_molecule, 1))
    let (solo, s1) = apply(desk.page, Operation.StageMolecule(StageRequest {
        molecule: first, mode: stage_single }), names)
    let (sample, _) = new_desktop()
    let mut shown = sample
    shown.page = solo.page
    let full = project_core(shown, bounds)
    let (unmoved, _) = core_pointer(shown, s1, full, desk_press, 850, 205)
    let mut errors = expect("a staged card covers the Core without capturing the hidden page",
        solo.ok and full.refusal == "" and core_card_at(full, 850, 205) == 0 and unmoved.drag == 0)
    let hidden = describe_core(shown, s1, bounds, point { x: 850, y: 205 }, 0, false)
    let refused = instrument_input(shown, s1, hidden, desk_press, 1100, 30)
    errors = errors + expect("a staged page refuses the free scene and its controls",
        hidden.core.refusal != "" and primitive_count(hidden.scene) == 0
        and vec_length(hidden.labels) == 0 and refused.dark == false)
    let (raised, _) = apply(solo.page, Operation.RaiseCard(CellValue { cell: second, value: 1 }), s1)
    shown.page = raised.page
    let over = project_core(shown, bounds)
    errors = errors + expect("an above-stage instrument keeps its own rectangle",
        raised.ok and core_card_at(over, 850, 205) == 1 and core_card_at(over, 850, 400) == 0)
    let (pair, s2) = apply(solo.page, Operation.StageMolecule(StageRequest {
        molecule: second, mode: stage_split }), s1)
    shown.page = pair.page
    let split = project_core(shown, bounds)
    errors = errors + expect("staged columns meet at a single half-open edge",
        pair.ok and core_card_at(split, 698, 100) == 0 and core_card_at(split, 699, 100) == 1)
    let (pip, _) = apply(pair.page, Operation.SetStageMode(stage_pip), s2)
    shown.page = pip.page
    let picture = project_core(shown, bounds)
    errors = errors + expect("the picture inset takes its own clicks",
        pip.ok and core_card_at(picture, 1100, 600) == 1 and core_card_at(picture, 990, 600) == 0
        and core_card_at(picture, 850, 205) == 0)
    return errors
end fn

# Verify the labels actually referenced by the scene, independently of the
# document's string table. Clock labels must survive a subsequent sample.
fn shows(frame: instrument_frame, label: text) -> bool
    let mut i: i32 = 0
    while i < primitive_count(frame.scene)
        if scene_cell(frame.scene.kind, i) == draw_text then
            if text_of(frame.labels, scene_cell(frame.scene.text, i)) == label then return true end if
        end if
        i = i + 1
    end while
    return false
end fn

# The fixed strip places cards on press. Lambda's newer bar exposes
# placement only as a command and deliberately ignores raw strip presses.
fn exec_anomalous_oculus_test_place(d: Desktop, names: vec<text>, frame: core_frame,
        x: i64, y: i64, action: i32) -> (Desktop, vec<text>)
    if catalogue_bar then return desktop_input(d, names, action, 0, 0) end if
    return core_pointer(d, names, frame, desk_press, x, y)
end fn

fn check_instruments() -> i32
    let (desk, strings) = new_desktop()
    let bounds = rectangle_at(17, 9, 1280, 800)
    let away = point { x: -1, y: -1 }
    let blank = describe_core(desk, strings, bounds, point { x: 657, y: 409 }, 86399, false)
    let mut errors = expect("the empty field offers the sample and hides Remove",
        blank.sample and shows(blank, "Place instruments") and shows(blank, "Remove") == false)
    let sample = instrument_input(desk, strings, blank, desk_press, 657, 409)
    let live = describe_core(sample.desk, sample.names, bounds, away, 86399, false)
    errors = errors + expect("the sample installs three instruments through six permitted operations",
        card_count(sample.desk.page) == 3 and ledger_permitted(sample.desk.policy) == 6
        and shows(live, "23:59") and shows(live, "540") and shows(live, "1280 × 800")
        and (shows(live, "Remove") != catalogue_bar) and within_accent_budget(audit(live.scene))
        and damage_covers(instrument_damage(blank, live), bounds))
    if errors != 0 then return errors end if

    let stale = instrument_input(sample.desk, sample.names, blank, desk_press, 1194, 41)
    let invalid = describe_core(desk, strings, empty_rectangle(), away, 0, false)
    let refused = instrument_input(desk, strings, invalid, desk_press, 657, 409)
    let outside = instrument_input(desk, strings, blank, desk_press, 1041, 8)
    errors = errors + expect("stale, refused and off-output presses leave the presenter alone",
        stale.quit == false and invalid.core.refusal != "" and card_count(refused.desk.page) == 0
        and outside.dark == false and primitive_count(invalid.scene) == 0)
    let midnight = describe_core(sample.desk, sample.names, bounds, away, 0, false)
    let tick = instrument_damage(live, midnight)
    let dial = live.core.places[0].area
    errors = errors + expect("a new UTC second repaints just the clock and preserves the previous reading",
        shows(midnight, "00:00") and shows(live, "23:59") and damage_covers(tick, dial)
        and damaged_area(tick) == dial.width * dial.height)
    let same = describe_core(sample.desk, sample.names, bounds, away, 0, false)
    errors = errors + expect("rebuilding an identical live scene produces no damage",
        instrument_damage(midnight, same).count == 0)

    let over = describe_core(sample.desk, sample.names, bounds, point { x: 785, y: 201 }, 0, false)
    let geometry = over.core.places[1].area
    let hover = instrument_damage(midnight, over)
    errors = errors + expect("hover draws the grips and leaving repaints the same card",
        over.hover == 1 and primitive_count(over.scene) > primitive_count(midnight.scene)
        and damage_covers(hover, geometry) and damage_covers(instrument_damage(over, midnight), geometry))
    let held = instrument_input(sample.desk, sample.names, over, desk_press, 785, 201)
    let focused = describe_core(held.desk, held.names, bounds, away, 0, false)
    let focus = instrument_damage(midnight, focused)
    let session = focused.core.places[2].area
    errors = errors + expect("focus repaints both the previous and current selection",
        focused.core.selected == 1 and damage_covers(focus, session) and damage_covers(focus, geometry))
    let moved = instrument_input(held.desk, held.names, focused, desk_move, 657, 217)
    let preview = describe_core(moved.desk, moved.names, bounds, away, 0, false)
    let dropped = instrument_input(moved.desk, moved.names, preview, desk_release, 657, 217)
    let done = describe_core(dropped.desk, dropped.names, bounds, away, 0, false)
    let travel = instrument_damage(focused, preview)
    let commit = instrument_damage(preview, done)
    errors = errors + expect("the preview moves Geometry and release updates the stationary Session reading",
        shows(preview, "440") and shows(preview, "6") and shows(done, "7")
        and damage_covers(travel, geometry) and damage_covers(travel, preview.core.places[1].area)
        and damage_covers(travel, session) == false and damage_covers(commit, session)
        and damage_covers(commit, dial) == false and patches_cover(commit))

    # At this 1280 x 800 output Theme moves from the fixed strip to its
    # 28-pixel key. The former Quit target is no longer a quit command.
    let mut theme_x: i64 = 1041
    if catalogue_bar then theme_x = 975 end if
    let theme = instrument_input(dropped.desk, dropped.names, done, desk_press, theme_x, 24)
    let dark = describe_core(theme.desk, theme.names, bounds, away, 0, theme.dark)
    let quit = instrument_input(theme.desk, theme.names, dark, desk_press, 1194, 41)
    errors = errors + expect("theme repaints the entire Core and only a visible Quit key can exit",
        theme.dark and (shows(dark, "Light") != catalogue_bar) and damage_covers(instrument_damage(done, dark), bounds)
        and quit.quit != catalogue_bar and quit.dark and ledger_length(quit.desk.policy) == 7)
    return errors
end fn

# At width 508 a one-thousandth move changes neither edge of Geometry.
# Cancel still has to erase the preview reading even though the controller
# retains the last preview rectangle and never commits the move.
fn check_cancel() -> i32
    let (desk, initial) = new_desktop()
    let (one, names) = desktop_input(desk, initial, desk_geometry, 0, 0)
    let bounds = rectangle_at(0, 0, 508, 800)
    let pointer = point { x: 285, y: 200 }
    let start = describe_core(one, names, bounds, pointer, 0, false)
    let held = instrument_input(one, names, start, desk_press, 284, 200)
    let moved = instrument_input(held.desk, held.names, start, desk_move, 285, 200)
    let preview = describe_core(moved.desk, moved.names, bounds, pointer, 0, false)
    let cancelled = instrument_input(moved.desk, moved.names, preview, desk_cancel, 0, 0)
    let back = describe_core(cancelled.desk, cancelled.names, bounds, pointer, 0, false)
    let area = back.core.places[0].area
    return expect("cancelling a subpixel move restores the original Geometry reading",
        shows(preview, "541") and shows(back, "540") and cancelled.desk.drag == 0
        and core_damage(preview.core, back.core).count == 0
        and damage_covers(instrument_damage(preview, back), area))
end fn

fn check_search() -> i32
    let (desk, names) = new_desktop()
    let ui = new_launcher(desk)
    let bounds = rectangle_at(17, 9, 1280, 800)
    let away = point { x: -1, y: -1 }
    let blank = describe_instruments(desk, names, ui, bounds, away, 30, 0, false)
    let mut reactor_x: i64 = 657
    if catalogue_bar then reactor_x = 1219 end if
    let opened = instrument_input(desk, names, blank, desk_press, reactor_x, 24)
    let shelf = describe_instruments(opened.desk, opened.names, ui, bounds, away, 30, 0, false)
    let mut errors = expect("the Reactor opens over the same Core with both shipped packages",
        shows(blank, "Reactor") != catalogue_bar and not blank.menu.visible and shelf.menu.visible
        and shows(shelf, "Time") and shows(shelf, "Workspace") and opened.desk.page.revision == 0
        and damage_covers(instrument_damage(blank, shelf), bounds))
    let stale = instrument_input(desk, names, blank, desk_press, 1194, 41)
    let typed = reactor_action(desk, names, shelf, reactor_type, 99)
    let c = describe_instruments(typed.desk, typed.names, ui, bounds, away, 30, 0, false)
    let ignored = reactor_action(desk, names, shelf, reactor_enter, 0)
    let typed_again = reactor_action(desk, names, c, reactor_type, 97)
    let ca = describe_instruments(typed_again.desk, typed_again.names, ui, bounds, away, 30, 0, false)
    errors = errors + expect("search owns input and stale rows cannot activate at the same page revision",
        not stale.quit and ignored.desk.page.revision == 0 and shelf.menu.query == ""
        and c.menu.query == "c" and shows(ca, "ca") and shows(ca, "Calendar")
        and reactor_row(ca.menu, 0) == desk_calendar and damage_covers(instrument_damage(c, ca), bounds))
    let placed = reactor_action(desk, names, ca, reactor_enter, 0)
    let jan = describe_instruments(placed.desk, placed.names, ui, bounds, away, 30, 0, false)
    errors = errors + expect("Enter places the selected Calendar through two permitted operations",
        not jan.menu.visible and shows(jan, "January") and shows(jan, "1970")
        and card_count(placed.desk.page) == 1 and edge(jan.kinds, 0) == desk_calendar
        and ledger_permitted(placed.desk.policy) == 2 and check(placed.desk.page))
    if errors != 0 then return errors end if
    let feb = describe_instruments(placed.desk, placed.names, ui, bounds, away, 31, 0, false)
    let next = describe_instruments(placed.desk, placed.names, ui, bounds, away, 31, 1, false)
    let missing = describe_core(placed.desk, placed.names, bounds, away, 0, false)
    let calendar = feb.core.places[0].area
    let dirty = instrument_damage(jan, feb)
    errors = errors + expect("a UTC day change repaints Calendar and a seconds-only tick leaves it alone",
        shows(jan, "January") and shows(feb, "February") and shows(missing, "Date unavailable")
        and damage_covers(dirty, calendar) and damaged_area(dirty) == calendar.width * calendar.height
        and instrument_damage(feb, next).count == 0)
    let reopened = reactor_action(placed.desk, placed.names, feb, reactor_open, 0)
    let modal = describe_instruments(reopened.desk, reopened.names, ui, bounds, away, 31, 0, false)
    let closed = instrument_input(reopened.desk, reopened.names, modal, desk_press, 1194, 41)
    errors = errors + expect("dismissing the Reactor over Quit never activates the covered control",
        not closed.quit and not ui.menu.visible and closed.desk.page.revision == 2)
    return errors
end fn

fn check_package() -> i32
    let (desk, names) = new_desktop()
    let ui = new_launcher(desk)
    let bounds = rectangle_at(17, 9, 1280, 800)
    let row = point { x: 465, y: 309 }
    let drop = point { x: 785, y: 553 }
    let blank = describe_instruments(desk, names, ui, bounds, row, 30, 0, false)
    let opened = reactor_action(desk, names, blank, reactor_open, 0)
    let shelf = describe_instruments(opened.desk, opened.names, ui, bounds, row, 30, 0, false)
    let press = instrument_input(desk, names, shelf, desk_press, row.x, row.y)
    let held = describe_instruments(press.desk, press.names, ui, bounds, row, 30, 0, false)
    let moved = instrument_input(press.desk, press.names, held, desk_move, drop.x, drop.y)
    let preview = describe_instruments(moved.desk, moved.names, ui, bounds, drop, 30, 0, false)
    let later = describe_instruments(moved.desk, moved.names, ui, bounds, point { x: 800, y: 560 }, 30, 0, false)
    let mut errors = expect("dragging Time previews both pieces without editing the page",
        preview.dragging and shows(preview, "Clock") and shows(preview, "Calendar")
        and card_count(moved.desk.page) == 0 and ledger_length(moved.desk.policy) == 0
        and damage_covers(instrument_damage(held, preview), bounds)
        and damage_covers(instrument_damage(preview, later), bounds)
        and instrument_damage(preview, preview).count == 0)
    let placed = instrument_input(moved.desk, moved.names, preview, desk_release, drop.x, drop.y)
    let done = describe_instruments(placed.desk, placed.names, ui, bounds, drop, 30, 0, false)
    let replay = instrument_input(placed.desk, placed.names, preview, desk_release, drop.x, drop.y)
    errors = errors + expect("one package drop places both instruments in order exactly once",
        not done.menu.visible and not done.dragging and card_count(placed.desk.page) == 2
        and replay.desk.page.revision == 4 and ledger_permitted(placed.desk.policy) == 4
        and edge(done.kinds, 0) == desk_clock and edge(done.kinds, 1) == desk_calendar
        and value_at(placed.desk.page.card_x, 0) == 230 and value_at(placed.desk.page.card_x, 1) == 590
        and check(placed.desk.page) and damage_covers(instrument_damage(preview, done), bounds))
    return errors
end fn

fn check_capacity() -> i32
    let (blank, initial) = new_desktop()
    let mut desk = blank
    let mut names = initial
    let mut slot = 0
    while slot < cell_capacity - 1
        let (placed, table) = desktop_input(desk, names, desk_stats, 0, 0)
        desk = placed
        names = table
        slot = slot + 1
    end while
    let ui = new_launcher(desk)
    let bounds = rectangle_at(17, 9, 1280, 800)
    let away = point { x: -1, y: -1 }
    let before = describe_instruments(desk, names, ui, bounds, away, 0, 0, false)
    let opened = reactor_action(desk, names, before, reactor_open, 0)
    let shelf = describe_instruments(opened.desk, opened.names, ui, bounds, away, 0, 0, false)
    let detail = reactor_action(desk, names, shelf, reactor_choose, 1)
    let picker = describe_instruments(detail.desk, detail.names, ui, bounds, away, 0, 0, false)
    let original_names = vec_length(names)
    let refused = reactor_action(desk, names, picker, reactor_choose, 2)
    let after = project_core(refused.desk, bounds)
    return expect("one remaining slot refuses the whole Workspace pair and retains the decision ledger",
        picker.menu.detail == reactor_workspace and refused.desk.reason != "" and after.refusal == ""
        and card_count(refused.desk.page) == slot and after.revision == before.core.revision
        and vec_length(refused.names) == original_names
        and ledger_length(refused.desk.policy) == ledger_length(desk.policy) + 4)
end fn

fn main() -> i32
    let (desk, initial) = new_desktop()
    let bounds = rectangle_at(17, 9, 1365, 769)
    let empty = project_core(desk, bounds)
    let mut errors = expect("the Core starts empty",
        empty.refusal == "" and core_card_at(empty, 105, 147) == -1)

    let (clock, s1) = exec_anomalous_oculus_test_place(desk, initial, empty, 51, 31, desk_clock)
    let one = project_core(clock, bounds)
    let (both, s2) = exec_anomalous_oculus_test_place(clock, s1, one, 290, 30, desk_geometry)
    let start = project_core(both, bounds)
    errors = errors + expect("place two instruments through four permitted operations",
        start.refusal == "" and card_count(both.page) == 2 and ledger_permitted(both.policy) == 4)
    if errors != 0 then return 1 end if

    errors = errors + check_stage(both, s2, bounds)

    # [65,480) x [180,820) per mille, in a viewport whose origin is not zero.
    errors = errors + expect("fractional edges agree on all four sides",
        core_card_at(start, 105, 147) == 0 and core_card_at(start, 671, 638) == 0
        and core_card_at(start, 104, 147) == -1 and core_card_at(start, 105, 146) == -1
        and core_card_at(start, 672, 638) == -1 and core_card_at(start, 671, 639) == -1)
    let (edge_press, _) = core_pointer(both, s2, start, desk_press, 105, 147)
    errors = errors + expect("the first painted pixel is clickable",
        edge_press.selected == 0 and edge_press.drag == drag_move)

    let (held, s3) = core_pointer(both, s2, start, desk_press, 153, 162)
    let (moving, s4) = core_pointer(held, s3, start, desk_move, 808, 193)
    let preview = project_core(moving, bounds)
    errors = errors + expect("a captured preview rises without editing the page",
        core_card_at(preview, 850, 205) == 0 and core_card_at(start, 850, 205) == 1
        and preview.revision == start.revision and ledger_length(moving.policy) == 4)
    let (dropped, s5) = core_pointer(moving, s4, preview, desk_release, 836, 185)
    let done = project_core(dropped, bounds)
    let at = done.places[0].area
    errors = errors + expect("release commits once at the final pointer with the original grab offset",
        at.origin.x == 788 and at.origin.y == 170 and done.revision == start.revision + 1
        and ledger_length(dropped.policy) == 5 and core_card_at(done, 850, 205) == 0)
    let dirty = core_damage(start, done)
    errors = errors + expect("bounded display patches cover the vacated and newly occupied pixels",
        damage_covers(dirty, start.places[0].area) and damage_covers(dirty, at)
        and damaged_area(dirty) < bounds.width * bounds.height and patches_cover(dirty))
    errors = errors + expect("replaying a frame needs no patches", core_damage(done, done).count == 0)
    let (stale, _) = core_pointer(dropped, s5, start, desk_press, 850, 205)
    errors = errors + expect("a stale frame cannot capture a newly exposed card", stale.drag == 0)

    let (grip, s6) = core_pointer(dropped, s5, done, desk_press, 1330, 642)
    let (smaller, s7) = core_pointer(grip, s6, done, desk_move, 1190, 480)
    let resized = project_core(smaller, bounds)
    let (cancelled, s8) = desktop_input(smaller, s7, desk_cancel, 0, 0)
    let restored = project_core(cancelled, bounds)
    errors = errors + expect("cancel restores a resize without another policy decision",
        grip.drag == drag_resize and resized.places[0].area.width < at.width
        and rectangles_equal(restored.places[0].area, at)
        and ledger_length(cancelled.policy) == 5 and restored.revision == done.revision)
    let (again, s9) = core_pointer(cancelled, s8, restored, desk_press, 1330, 642)
    let (grown, _) = core_pointer(again, s9, restored, desk_release, 1500, 900)
    let final_frame = project_core(grown, bounds)
    errors = errors + expect("a captured resize ends on the output edge",
        right_edge(final_frame.places[0].area) == 1382 and bottom_edge(final_frame.places[0].area) == 778
        and grown.drag == 0 and check(grown.page))
    let other = project_core(grown, rectangle_at(0, 0, 1024, 768))
    errors = errors + expect("a changed output repaints the new viewport",
        damaged_area(core_damage(final_frame, other)) == 1024 * 768)
    let invalid = project_core(grown, empty_rectangle())
    errors = errors + expect("empty outputs refuse input", invalid.refusal != "" and core_card_at(invalid, 0, 0) == -1)
    errors = errors + check_instruments() + check_cancel() + check_search() + check_package()
    errors = errors + check_capacity()
    if errors != 0 then return 1 end if
    println("oculus lambda smoke passed")
    return 0
end fn
