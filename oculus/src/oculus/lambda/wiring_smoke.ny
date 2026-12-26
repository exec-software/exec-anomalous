module oculus.lambda.wiring_smoke

import nil.std.core
import nil.std.collections
import lambda.lattice.document
import lambda.lattice.operation
import lambda.host.metrics
import lambda.host.permission
import lambda.host.wiring
import lambda.surface.desktop
import lambda.surface.instruments
import lambda.surface.monitor
import lambda.surface.scene
import oculus.lambda.scene_cells
import oculus.lambda.uniscreen

fn require(ok: bool, message: text)
    if not ok then panic(message) end if
end fn

fn click(s: Uniscreen, x: i32, y: i32)
    screen_pointer(s, desk_press, x, y)
    screen_pointer(s, desk_release, x, y)
end fn

# Drive the same rectangles as the presenter, including the shared UNIBAR.
fn press(s: Uniscreen, id: text)
    for c in controls(s)
        if c.id == id and c.enabled then
            click(s, c.x + c.w / 2, c.y + c.h / 2)
            return
        end if
    end for
    panic("Missing enabled control " + id)
end fn

# A value must be drawn at the recipient. A label on a producer, in the
# standalone Lambda toolbar or simply present in the name table cannot pass.
fn peak_shows(s: Uniscreen, value: text) -> bool
    let (scene, words) = screen_scene(s, Viewport {
        width: s.width, height: s.height, utc_day: 0, utc_seconds: 0,
        pointer_x: -1, pointer_y: -1, dark: s.dark
    })
    let mut i: i32 = 0
    while i < primitive_count(scene)
        let x = scene_cell(scene.x, i)
        let y = scene_cell(scene.y, i)
        if scene_cell(scene.kind, i) == draw_text and x >= 580 and x < 930 and y >= 315 and y < 765
            and text_of(words, scene_cell(scene.text, i)) == value then return true end if
        i = i + 1
    end while
    return false
end fn

fn demo(compatible: bool) -> Uniscreen
    let s = new_screen()
    install_packages(s, true, true, compatible)
    add_wiring_desk(s)
    let book = current_book(s)
    require(s.books.len() == 3 and s.strip.tabs[2].personal and s.strip.tabs[2].title != ""
        and s.strip.active == s.strip.tabs[2].id, "Wiring opens its own named personal desk")
    require(check(book.desk.page) and card_count(book.desk.page) == 3 and book.desk.page.revision == 6
        and instrument(book.desk, book.names, 0) == desk_cpu
        and instrument(book.desk, book.names, 1) == desk_memory
        and instrument(book.desk, book.names, 2) == desk_peak, "Monitor and Signal placements")
    require(book.lens.visible and not s.access.visible and not metrics_allowed(s.metrics)
        and wire_count(book.wires) == 0 and book.pending.len() == 0, "placement carries no authority")
    return s
end fn

fn approve(s: Uniscreen)
    screen_key(s, 112, false)
    require(s.access.visible and not metrics_allowed(s.metrics), "open permissions")
    screen_key(s, 9, false)
    require(not metrics_allowed(s.metrics), "moving focus must not grant")
    screen_chord(s, 13, 1)
    screen_chord(s, 13, 2)
    screen_chord(s, 107, 2)
    require(s.access.visible and not metrics_allowed(s.metrics), "modified keys cannot bypass permission review")
    screen_key(s, 13, false)
    require(not s.access.visible and s.access.granted and metrics_allowed(s.metrics), "allow this session")
    require(wire_count(current_book(s).wires) == 0, "approval alone cannot attach a cable")
end fn

fn refusals()
    let plain = new_screen()
    install_packages(plain, false, false, false)
    add_wiring_desk(plain)
    require(plain.books.len() == 2 and plain.strip.active == "time", "no empty desk for missing packages")
    screen_key(plain, 112, false)
    require(plain.access.visible and not plain.access.installed, "unavailable Monitor is explicit")
    screen_key(plain, 9, false)
    screen_key(plain, 13, false)
    require(not metrics_allowed(plain.metrics) and ledger_length(plain.metrics.policy) == 0, "no absent grant")

    let s = demo(false)
    approve(s)
    let book = current_book(s)
    screen_key(s, 13, false)
    screen_key(s, 13, false)
    require(wire_count(book.wires) == 0 and ledger_length(book.wires.policy) == 0
        and book.lens.note == "The port types do not match.", "incompatible ports refuse even with access")
end fn

fn check_access(s: Uniscreen)
    let book = current_book(s)
    screen_key(s, 13, false)
    screen_key(s, 13, false)
    require(book.lens.note == "Allow Monitor access first." and wire_count(book.wires) == 0,
        "Wiring cannot authorize Monitor")
    screen_key(s, 112, false)
    require(s.access.visible, "P works inside Wiring")
    screen_key(s, 13, false)
    require(not s.access.visible and not metrics_allowed(s.metrics), "Enter keeps access off by default")
    click(s, 320, 163)
    require(s.access.visible and book.lens.visible, "the CPU access label also works in Wiring")
    screen_key(s, 27, false)
    screen_pointer(s, desk_press, 444, 322)
    screen_pointer(s, desk_release, 556, 540)
    require(wire_count(book.wires) == 0 and ledger_length(book.wires.policy) == 0, "denied drag")

    press(s, "access")
    screen_pointer(s, desk_release, 640, 695)
    screen_pointer(s, desk_press, 640, 695)
    screen_pointer(s, desk_move, 300, 695)
    screen_pointer(s, desk_release, 640, 695)
    require(s.access.visible and ledger_length(s.metrics.policy) == 0, "stray and cancelled permission releases")
    screen_key(s, 27, false)
    approve(s)
    require(ledger_length(s.metrics.policy) == 1 and ledger_operation(s.metrics.policy, 0) == s.metrics.read
        and value_at(s.metrics.policy.seen_actor_kind, 0) == actor_person, "approval has a person and capability")
end fn

fn cancel_gestures(s: Uniscreen)
    let book = current_book(s)
    let id = s.strip.active
    screen_key(s, 119, false)
    require(not book.lens.visible, "W closes Wiring")
    press(s, "wiring")
    require(book.lens.visible, "the UNIBAR opens Wiring")
    screen_pointer(s, desk_press, 444, 742)
    screen_pointer(s, desk_move, 556, 540)
    require(book.lens.source == 1 and book.lens.pressed == 1, "Memory output captured")
    resize_screen(s, 960, 700)
    screen_pointer(s, desk_release, 556, 540)
    require(book.lens.source == none_index and book.lens.pressed == none_index
        and wire_count(book.wires) == 0, "resize disarms the old cable")
    resize_screen(s, 1280, 800)
    screen_key(s, 13, false)
    require(book.lens.source >= 0, "arm a keyboard cable")
    press(s, "tab.time")
    require(s.strip.active == "time" and book.lens.source == none_index, "desk switch cancels a loose end")
    press(s, "tab." + id)
    require(s.strip.active == id and book.lens.visible, "return to the same lens")
    screen_pointer(s, desk_release, 556, 540)
    require(wire_count(book.wires) == 0 and book.desk.drag == 0, "no release leaks across tabs")
end fn

fn deliver(s: Uniscreen, ms: i64, cpu: i32, memory: i32)
    monitor_update(s.feed, ms, cpu, memory)
    sync_readings(s, ms)
end fn

fn drag_memory(s: Uniscreen)
    let book = current_book(s)
    let id = s.strip.active
    deliver(s, 1000, 901, 987)
    # These are the three studs in Lambda's place_wiring layout, in thousandths.
    screen_pointer(s, desk_press, 444, 742)
    screen_pointer(s, desk_move, 556, 540)
    require(wire_count(book.wires) == 0 and ledger_length(book.wires.policy) == 0, "preview is inert")
    screen_pointer(s, desk_release, 556, 540)
    let w = book.wires
    require(wire_source(w, book.desk, 2) == 1 and ledger_permitted(w.policy) == 5, "drag Memory to Peak")
    let mut i: i32 = 0
    while i < 5
        require(ledger_link(w.policy, i) == i and value_at(w.policy.seen_actor_kind, i) == actor_person
            and text_of(w.names, ledger_operation(w.policy, i)) == "connect", "person approved all five links")
        i = i + 1
    end while
    sync_readings(s, 1100)
    require(not wire_live(w), "a new wire gets no preconnection samples")
    deliver(s, 1200, 800, 624)
    require(peak_shows(s, "62.4%") and book.lens.redraw_at == 1250, "delivery starts a short pulse")
    s.reduce_motion = true
    deliver(s, 1250, 800, 624)
    require(peak_shows(s, "62.4%") and book.lens.redraw_at == -1, "reduced motion keeps the value without a pulse")
    s.reduce_motion = false
    sync_readings(s, 1300)
    require(wire_reading(w, book.desk, 2).count == 2, "redraw cannot duplicate a sample")
    press(s, "tab.time")
    deliver(s, 1400, 200, 396)
    require(not wire_live(current_book(s).wires), "readings stay on their own desk")
    press(s, "tab." + id)
    let reading = wire_reading(w, book.desk, 2)
    require(reading.live and reading.count == 3 and reading.current == 396 and reading.peak == 624
        and reading.mean == 548, "inactive desk kept receiving only Memory")
    press(s, "desktop")
    require(not book.lens.visible and peak_shows(s, "62.4%") and peak_shows(s, "54.8%"),
        "the connected Peak face shows the actual maximum and mean")
    press(s, "stage")
    require(book.stage.mode == "stage" and peak_shows(s, "54.8%"), "Stage reads the original Peak input")
    screen_key(s, 119, false)
    require(book.stage.held and book.lens.visible, "Wiring returns to the free desk with Stage held")
    click(s, 556, 540)
    require(wire_count(w) == 0 and book.pending.len() == 0 and not wire_live(w), "click input to disconnect")
end fn

fn keyboard_and_revoke(s: Uniscreen)
    let book = current_book(s)
    press(s, "desktop")
    press(s, "wiring")
    screen_key(s, 13, false)
    require(book.lens.source == 0 and book.lens.focus == 2 and wire_count(book.wires) == 0,
        "first Enter chooses CPU, without connecting")
    screen_key(s, 13, false)
    require(wire_source(book.wires, book.desk, 2) == 0, "second Enter connects CPU")
    deliver(s, 1600, 310, 912)
    require(wire_reading(book.wires, book.desk, 2).current == 310, "CPU routing")
    screen_key(s, 127, false)
    require(wire_count(book.wires) == 0 and book.pending.len() == 0 and card_count(book.desk.page) == 3,
        "Delete disconnects the focused input without removing a card")

    click(s, 444, 322)
    click(s, 556, 540)
    deliver(s, 1800, 524, 123)
    monitor_status(s.feed, monitor_stale)
    sync_readings(s, 1900)
    require(not wire_live(book.wires) and wire_count(book.wires) == 1, "outage clears readings but keeps the cable")
    deliver(s, 2000, 201, 816)
    let fresh = wire_reading(book.wires, book.desk, 2)
    require(fresh.live and fresh.count == 1 and fresh.peak == 201, "fresh window after an outage")
    press(s, "access")
    click(s, 640, 695)
    require(not metrics_allowed(s.metrics) and not s.access.granted and s.feed.count == 0
        and wire_count(book.wires) == 0 and not wire_live(book.wires) and book.pending.len() == 1,
        "revoke removes live data and leaves only an inactive proposal")
    require(ledger_operation(s.metrics.policy, 1) == s.metrics.release, "revocation is recorded")
    press(s, "review")
    require(wire_count(book.wires) == 0 and not metrics_allowed(s.metrics), "review cannot grant or reconnect")
    screen_key(s, 27, false)
    approve(s)
    press(s, "review")
    press(s, "restore")
    require(wire_source(book.wires, book.desk, 2) == 0 and book.pending.len() == 0
        and not wire_live(book.wires), "explicit restoration has no cached samples")
    deliver(s, 2200, 387, 963)
    require(wire_reading(book.wires, book.desk, 2).peak == 387 and check(book.desk.page)
        and book.desk.page.revision == 6, "fresh delivery after restoration, no arrangement edits")
end fn

fn remove_source(s: Uniscreen)
    let book = current_book(s)
    press(s, "desktop")
    # Remove CPU by its top-right grip. Undo restores its geometry only,
    # even if the two actions happen before the next feed update or paint.
    click(s, 404, 156)
    require(card_count(book.desk.page) == 2 and wire_count(book.wires) == 0, "remove the source")
    press(s, "undo")
    deliver(s, 2400, 511, 299)
    require(card_count(book.desk.page) == 3 and check(book.desk.page)
        and instrument(book.desk, book.names, 0) == desk_cpu
        and wire_count(book.wires) == 0 and not wire_live(book.wires), "Undo cannot revive a removed wire")
end fn

# Build a separate profile through Reactor. This exercises package discovery
# in new launchers and a different card order from the Usage shortcut.
fn compose_by_hand()
    let s = new_screen()
    install_packages(s, true, true, true)
    screen_key(s, 114, false)
    screen_key(s, 1003, false)
    screen_key(s, 13, false)
    press(s, "profile")
    require(s.panel == "rename" and s.strip.tabs[2].package_id == "org.anomalous.signal",
        "create under Signal")
    screen_key(s, 120, false)
    screen_key(s, 13, false)
    let book = current_book(s)
    press(s, "context")
    screen_key(s, 1003, false)
    screen_key(s, 13, false)
    screen_key(s, 13, false)
    require(card_count(book.desk.page) == 1 and instrument(book.desk, book.names, 0) == desk_peak,
        "add Peak to the empty profile")
    screen_key(s, 114, false)
    screen_key(s, 1003, false)
    screen_key(s, 1003, false)
    screen_key(s, 13, false)
    screen_pointer(s, desk_press, 350, 495)
    screen_pointer(s, desk_move, 230, 690)
    screen_pointer(s, desk_release, 230, 690)
    require(card_count(book.desk.page) == 2 and instrument(book.desk, book.names, 1) == desk_memory,
        "drag Memory from Monitor onto the Signal profile")
    press(s, "stage")
    click(s, 910, 104)
    require(s.access.visible, "the staged access label uses the projected card bounds")
    screen_key(s, 27, false)
    screen_key(s, 119, false)
    approve(s)
    screen_key(s, 13, false)
    screen_key(s, 13, false)
    require(wire_source(book.wires, book.desk, 0) == 1, "connect the hand-placed pieces by identity")

    # Add a second recipient for the same source, then revoke both.
    screen_key(s, 114, false)
    screen_key(s, 1003, false)
    screen_key(s, 13, false)
    screen_key(s, 13, false)
    screen_key(s, 119, false)
    screen_key(s, 13, false)
    screen_key(s, 9, false)
    screen_key(s, 13, false)
    require(wire_count(book.wires) == 2, "independent Peak inputs")
    screen_key(s, 112, false)
    screen_key(s, 9, false)
    screen_key(s, 13, false)
    require(book.pending.len() == 2 and wire_count(book.wires) == 0, "revoke parks both links")
    approve(s)
    screen_key(s, 118, false)
    screen_key(s, 9, false)
    screen_key(s, 1002, false)
    screen_key(s, 13, false)
    require(s.panel == "review" and s.review_index == 1 and book.pending.len() == 2
        and wire_count(book.wires) == 0, "changing recipients clears keyboard confirmation")
    press(s, "previous")
    require(s.review_index == 0, "pointer review goes back")
    press(s, "next")
    screen_key(s, 9, false)
    screen_chord(s, 13, 2)
    screen_chord(s, 13, 1)
    screen_chord(s, 112, 3)
    require(s.panel == "review" and book.pending.len() == 2 and wire_count(book.wires) == 0,
        "modified Return and the recovery shortcut cannot restore or dismiss")
    screen_key(s, 13, false)
    require(wire_source(book.wires, book.desk, 2) == 1 and wire_count(book.wires) == 1
        and book.pending.len() == 1 and book.pending[0].target == 0, "reconnect only the reviewed input")
    screen_key(s, 118, false)
    screen_key(s, 9, true)
    screen_chord(s, 13, 8)
    require(s.panel == "review" and book.pending.len() == 1, "modified Return cannot forget a plan")
    screen_key(s, 13, false)
    require(book.pending.len() == 0 and wire_count(book.wires) == 1, "forget only the remaining plan")
end fn

fn main() -> i32
    refusals()
    compose_by_hand()
    let s = demo(true)
    check_access(s)
    cancel_gestures(s)
    drag_memory(s)
    keyboard_and_revoke(s)
    remove_source(s)
    println("oculus wiring smoke passed")
    return 0
end fn
