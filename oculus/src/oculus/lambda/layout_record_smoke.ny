module oculus.lambda.layout_record_smoke

import nil.std.core
import nil.std.collections
import nil.std.io
import anomalous.desk
import lambda.lattice.document
import lambda.host.metrics
import lambda.host.permission
import lambda.host.wiring
import lambda.surface.desktop
import lambda.surface.monitor
import lambda.surface.reactor
import oculus.lambda.uniscreen
import oculus.lambda.inspection
import oculus.lambda.layout_record
import oculus.lambda.commands

fn require(ok: bool, label: text)
    if not ok then panic(label) end if
end fn

fn same(a: array<u8>, b: array<u8>) -> bool
    if a.len() != b.len() then return false end if
    let mut i: i64 = 0
    while i < a.len()
        if a[i] != b[i] then return false end if
        i = i + 1
    end while
    return true
end fn

fn input(book: Workbench, action: i32, x: i32, y: i32)
    let (next, words) = desktop_input(book.desk, book.names, action, x, y)
    book.desk = next
    book.names = words
end fn

fn add_profile(s: Uniscreen, owner: i32, title: text)
    let tab = personal_tab(s.books.len() + 1, package_for(owner), reactor_title(owner), title)
    let (desk, names) = new_desktop()
    s.strip = add_desk(s.strip, tab).unwrap()
    s.books.push(new_book(desk, names))
end fn

fn round_trip()
    let s = new_screen()
    let original = encode_layout(s).unwrap()
    require(original.len() <= layout_limit, "bounded record")
    let initial = decode_layout(original).unwrap()
    require(initial.strip.active == "time" and initial.books.len() == 2 and initial.dark
        and not initial.reduce_motion and initial.drawer.edge == "right" and initial.drawer.anchor == 750,
        "default settings and selection")
    let time = current_book(s)
    let x = value_at(time.desk.page.card_x, 0)
    let y = value_at(time.desk.page.card_y, 0)
    input(time, desk_press, x + 15, y + 15)
    input(time, desk_move, x + 215, y + 40)
    require(time.desk.drag != 0 and same(original, encode_layout(s).unwrap()), "ignore captured preview")
    input(time, desk_release, x + 215, y + 40)
    let moved = encode_layout(s).unwrap()
    require(not same(original, moved), "committed movement saved")
    let raised = current_book(decode_layout(moved).unwrap())
    require(instrument(raised.desk, raised.names, 0) == desk_calendar
        and instrument(raised.desk, raised.names, 1) == desk_clock
        and value_at(raised.desk.page.card_x, 1) == x + 200
        and value_at(raised.desk.page.card_y, 1) == y + 25, "committed order and geometry")

    s.strip = rename_desk(s.strip, "workspace", "Lab").unwrap()
    add_profile(s, reactor_monitor, "Lab")
    let monitor = current_book(s)
    input(monitor, desk_cpu, 0, 0)
    input(monitor, desk_memory, 0, 0)
    input(monitor, desk_geometry, 0, 0)
    let third = encode_layout(s)
    if third.is_error() then panic(third.unwrap_error()) end if
    require(decode_layout(third.unwrap()).unwrap().books.len() == 3, "three desks")
    add_profile(s, reactor_time, "Another desk")
    switch_to(s, "workbench-3")
    s.dark = false
    s.reduce_motion = true
    s.drawer = drawer_setting { edge: "left", anchor: 249 }
    let committed = encode_layout(s).unwrap()

    # No pending input, open menu, actor grant or exit flag travels with the record.
    monitor.desk.policy = grant(monitor.desk.policy, 1, person(), absent)
    require(granted_count(monitor.desk.policy) == 1, "grant fixture")
    let (menu, _) = reactor_input(monitor.ui.menu, reactor_open, 0)
    monitor.ui.menu = menu
    s.entry = "temporary"
    s.reply = "private"
    s.quit = true
    require(same(committed, encode_layout(s).unwrap()), "transient state excluded")
    let restored = decode_layout(committed).unwrap()
    require(not restored.dark and restored.reduce_motion and restored.drawer.edge == "left"
        and restored.drawer.anchor == 249 and restored.strip.active == "workbench-3", "saved preferences")
    require(restored.books.len() == 4 and restored.strip.tabs.len() == 4
        and restored.strip.tabs[0].title == "Lab" and restored.strip.tabs[0].action_id == "geometry"
        and restored.strip.tabs[1].action_id == "clock" and restored.strip.tabs[2].title == "Lab"
        and restored.strip.tabs[2].package_id == "org.anomalous.monitor"
        and restored.strip.tabs[2].action_id == "reactor" and restored.strip.tabs[2].personal
        and restored.strip.tabs[3].package_id == "lambda.time" and restored.strip.tabs[3].id == "workbench-4"
        and card_count(restored.books[3].desk.page) == 0, "two profiles, owner order and local bindings")
    let back = current_book(restored)
    require(card_count(back.desk.page) == 3 and instrument(back.desk, back.names, 0) == desk_cpu
        and instrument(back.desk, back.names, 1) == desk_memory
        and instrument(back.desk, back.names, 2) == desk_geometry, "cross-package cards")
    require(not back.ui.menu.visible and restored.entry == "" and restored.reply == ""
        and not restored.quit and back.desk.drag == 0 and restored.armed.action == "", "fresh controller")
    require(granted_count(back.desk.policy) == 0 and ledger_permitted(back.desk.policy) == 6
        and value_at(back.desk.policy.seen_actor_kind, 0) == actor_host
        and value_at(back.desk.policy.seen_actor_kind, 5) == actor_host, "fresh host checks")
    require(same(committed, encode_layout(restored).unwrap()), "byte-stable round trip")
end fn

fn checksum(data: array<u8>)
    let limit = data.len() - 4
    let sum = crc32(data, 0, limit).unwrap()
    let _ = write_u32_le(data, limit, data.len(), sum).unwrap()
end fn

# Repair the checksum after each mutation to exercise the field checks.
fn reject(data: array<u8>, offset: i64, value: i32, label: text)
    let previous = data[offset]
    data[offset] = value as u8
    checksum(data)
    require(decode_layout(data).is_error(), label)
    data[offset] = previous
    checksum(data)
end fn

fn shortened(data: array<u8>, cut: i64, version: i32) -> array<u8>
    let prior: array<u8> = []
    let mut i: i64 = 0
    while i < data.len() - cut
        prior.push(data[i])
        i = i + 1
    end while
    prior[4] = version as u8
    checksum(prior)
    return prior
end fn

fn legacy_layout()
    # A complete v1 record with Geometry on Workspace and an empty Time desk.
    let old: array<u8> = [
        79 as u8, 67 as u8, 85 as u8, 76 as u8, 1 as u8, 2 as u8, 0 as u8, 0 as u8,
        1 as u8, 3 as u8, 244 as u8, 1 as u8, 102 as u8, 1 as u8, 1 as u8, 87 as u8,
        2 as u8, 100 as u8, 0 as u8, 100 as u8, 0 as u8, 44 as u8, 1 as u8, 44 as u8,
        1 as u8, 101 as u8, 1 as u8, 0 as u8, 84 as u8, 19 as u8, 110 as u8, 185 as u8, 152 as u8]
    let s = decode_layout(old).unwrap()
    let book = current_book(s)
    require(s.strip.active == "workspace" and s.strip.tabs[0].title == "W" and not s.dark
        and s.reduce_motion and s.drawer.anchor == 500 and s.drawer.edge == "bottom"
        and instrument(book.desk, book.names, 0) == desk_geometry and book.pending.len() == 0
        and card_count(s.books[1].desk.page) == 0, "read v1 without wire counts")
    let upgraded = encode_layout(s).unwrap()
    require(upgraded[4] == 4 as u8 and s.bindings.len() == 0 and decode_layout(upgraded).unwrap().canvas.mode == 0,
        "v1 upgrades with plain background and default shortcuts")
    let second = decode_layout(shortened(upgraded, 2, 2)).unwrap()
    require(second.canvas.mode == 0 and second.bindings.len() == 0, "v2 keeps its plain background and defaults")
    for mode in [0, 1, 2, 3]
        s.canvas.mode = mode
        s.canvas.movie = 42
        let current = encode_layout(s).unwrap()
        let third = decode_layout(shortened(current, 1, 3)).unwrap()
        require(third.bindings.len() == 0 and same(current, encode_layout(third).unwrap()), "v3 keeps canvas and defaults")
        let restored = decode_layout(current).unwrap()
        require(restored.canvas.mode == mode and restored.canvas.movie == 0, "only the mode persists")
    end for
end fn

fn shortcuts()
    let s = new_screen()
    let original = encode_layout(s).unwrap()
    s.bindings.push(desk_binding { id: "settings", key: 106, mods: 2 })
    s.bindings.push(desk_binding { id: "theme", key: 0, mods: 0 })
    let data = encode_layout(s).unwrap()
    let back = decode_layout(data).unwrap()
    let map = bind_commands(default_commands(), back.bindings).unwrap()
    require(back.bindings.len() == 2 and command_for(map, 106, 2) == "settings"
        and command_for(map, 115, 0) == "" and command_for(map, 116, 0) == ""
        and same(data, encode_layout(back).unwrap()), "explicit override and unbound shortcut")
    let empty: array<desk_binding> = []
    back.bindings = empty
    require(same(original, encode_layout(back).unwrap()), "reset stores no overrides")
    # A full record already needs the header, four 44-byte titles, 64 cards
    # and up to 63 wires per desk, the canvas, override count and checksum.
    let occupied: i64 = 12 + 4 * (3 + 44 + 64 * 9 + 1 + 63 * 2) + 1 + 1 + 4
    for row in default_commands()
        back.bindings.push(desk_binding { id: row.id, key: 0, mods: 0 })
    end for
    let all = encode_layout(back).unwrap()
    require(occupied + all.len() - original.len() <= layout_limit
        and same(all, encode_layout(decode_layout(all).unwrap()).unwrap()), "all overrides fit on four full desks")

    # Count, settings (8 ID bytes), theme (5 ID bytes), checksum.
    let start = original.len() - 5
    reject(data, start, 255, "impossible shortcut count")
    reject(data, start, 1, "extra shortcut row")
    reject(data, start + 1, 0, "empty shortcut ID")
    reject(data, start + 1, 255, "oversized shortcut ID")
    reject(data, start + 2, 0, "NUL in command ID")
    reject(data, start + 2, 120, "unknown command ID")
    reject(data, start + 10, 65, "non-normalized key")
    reject(data, start + 11, 16, "unknown modifier bit")
    reject(data, start + 18, 97, "conflict with Activity")
    reject(data, start + 18, 47, "reserved shortcut")
    reject(data, start + 19, 2, "modifiers without a key")
    require(decode_layout(shortened(data, 1, 4)).is_error(), "truncated shortcut with a valid checksum")

    s.bindings[0] = desk_binding { id: "settings", key: 97, mods: 0 }
    require(encode_layout(s).is_error(), "reject a conflict on save")
    s.bindings[1] = desk_binding { id: "activity", key: 115, mods: 0 }
    let swapped = encode_layout(s).unwrap()
    require(same(swapped, encode_layout(decode_layout(swapped).unwrap()).unwrap()), "exchange two shortcuts together")
    let mut j: i64 = 0
    while j < 8
        swapped[start + 13 + j] = swapped[start + 2 + j]
        j = j + 1
    end while
    checksum(swapped)
    require(decode_layout(swapped).is_error(), "duplicate command ID")
    s.bindings[1].id = "unknown"
    require(encode_layout(s).is_error(), "unknown command on save")
end fn

fn wire_intent()
    let s = new_screen()
    add_profile(s, reactor_signal, "Meters")
    let book = current_book(s)
    for kind in [desk_cpu, desk_memory, desk_cpu, desk_peak, desk_peak, desk_peak]
        input(book, kind, 0, 0)
    end for
    install_packages(s, true, true, true)
    require(choose_metrics(s.metrics, person(), true), "grant the source in this session")
    sync_readings(s, 0)
    require(connect_wire(book.wires, book.desk, book.names, person(), 0, 3)
        and connect_wire(book.wires, book.desk, book.names, person(), 0, 5), "one source, two inputs")
    book.pending.push(saved_wire { source: 1, target: 4 })
    book.pending.push(saved_wire { source: 1, target: 3 })
    # Raise the first CPU above the other CPU and all three Peaks. Both
    # endpoint indices change when the new page is rebuilt in paint order.
    input(book, desk_next, 0, 0)
    let data = encode_layout(s).unwrap()
    monitor_update(s.feed, 1000, 187, 520)
    sync_readings(s, 1000)
    require(wire_live(book.wires) and same(data, encode_layout(s).unwrap()), "samples stay in the session")
    let restored = decode_layout(data).unwrap()
    let back = current_book(restored)
    require(restored.strip.tabs[2].package_id == "org.anomalous.signal"
        and restored.strip.tabs[2].application == "Signal" and back.pending.len() == 3,
        "Signal owner and one intent per input")
    require(instrument(back.desk, back.names, 0) == desk_memory
        and instrument(back.desk, back.names, 1) == desk_cpu
        and instrument(back.desk, back.names, 2) == desk_peak
        and instrument(back.desk, back.names, 5) == desk_cpu, "saved paint order")
    require(back.pending[0].source == 5 and back.pending[0].target == 2
        and back.pending[1].source == 0 and back.pending[1].target == 3
        and back.pending[2].source == 5 and back.pending[2].target == 4,
        "live choice supersedes pending, preserves exact instances and fan-out")
    require(not restored.signal and not restored.metrics.installed and not back.wires.allowed
        and wire_count(back.wires) == 0 and not wire_live(back.wires)
        and ledger_length(back.wires.policy) == 0 and granted_count(back.wires.policy) == 0
        and back.wires.window.count == 0, "no registration, grant, connection, decisions or samples restored")
    require(same(data, encode_layout(restored).unwrap()), "pending wires survive another save")
    install_packages(restored, true, true, true)
    require(not metrics_allowed(restored.metrics) and wire_count(back.wires) == 0
        and back.pending.len() == 3, "registration cannot replay a grant or connection")

    let start = data.len() - 6 - 7
    reject(data, start, 4, "truncated wire list")
    reject(data, start + 1, 255, "out-of-bounds output")
    reject(data, start + 2, 6, "out-of-bounds input")
    reject(data, start + 1, 3, "Peak cannot supply a sample")
    reject(data, start + 2, 0, "Memory cannot receive a sample")
    reject(data, start + 4, 2, "two sources for one input")
    reject(data, start + 6, 2, "duplicate pair")
    back.pending.push(saved_wire { source: 0, target: 2 })
    require(encode_layout(restored).is_error(), "conflicting pending choices")
    book.pending.push(saved_wire { source: -1, target: 4 })
    require(encode_layout(s).is_error(), "missing pending output")
end fn

fn bad_records()
    let data = encode_layout(new_screen()).unwrap()
    let empty: array<u8> = []
    require(decode_layout(empty).is_error(), "empty record")
    data[7] = 0 as u8
    require(decode_layout(data).is_error(), "bad CRC")
    data[7] = 1 as u8
    reject(data, 0, 0, "bad magic")
    reject(data, 4, 5, "unsupported version")
    reject(data, data.len() - 6, 4, "unknown canvas")
    reject(data, 5, 1, "missing preset")
    reject(data, 5, 5, "too many tabs")
    reject(data, 6, 2, "missing active desk")
    reject(data, 7, 2, "theme flag")
    reject(data, 8, 3, "motion flag")
    reject(data, 9, 4, "unknown edge")
    reject(data, 11, 4, "anchor past end")
    reject(data, 12, reactor_time, "wrong preset owner")
    reject(data, 12, desk_clock, "an atom cannot own a desk")
    reject(data, 13, 45, "overlong title")
    reject(data, 14, 65, "too many cards")
    reject(data, 15, 0, "embedded NUL")
    reject(data, 15, 32, "untrimmed title")
    reject(data, 15, 255, "invalid title byte")
    let last = data.len() - 6 - 1 - 9
    reject(data, last, desk_quit, "a command cannot be restored as an instrument")
    reject(data, last + 2, 4, "offscreen x")
    reject(data, last + 6, 0, "narrow final card")
    require(decode_layout(data).is_ok(), "mutations restored")
    require(decode_layout(shortened(data, 1, 4)).is_error(), "missing shortcut count")
    require(decode_layout(shortened(data, 2, 4)).is_error(), "missing canvas with a valid checksum")
    data.push(0 as u8)
    checksum(data)
    require(decode_layout(data).is_error(), "trailing byte")
    while data.len() <= layout_limit
        data.push(0 as u8)
    end while
    require(decode_layout(data).is_error(), "oversized input")
end fn

fn bad_bindings()
    let s = new_screen()
    add_profile(s, reactor_workspace, "Personal")
    let profile = s.strip.tabs[2]
    profile.title = "  "
    require(encode_layout(s).is_error(), "blank title")
    profile.title = "Personal"
    profile.action_id = "quit"
    require(encode_layout(s).is_error(), "unexpected action")
    profile.action_id = "reactor"
    profile.package_id = "unregistered.package"
    require(encode_layout(s).is_error(), "unregistered owner")
    profile.package_id = "lambda.workspace"
    require(encode_layout(s).is_ok(), "valid profile")
    s.strip.active = "expired"
    require(encode_layout(s).is_error(), "unknown selected desk")
end fn

fn main() -> i32
    round_trip()
    legacy_layout()
    shortcuts()
    wire_intent()
    bad_records()
    bad_bindings()
    println("oculus layout smoke passed")
    return 0
end fn
