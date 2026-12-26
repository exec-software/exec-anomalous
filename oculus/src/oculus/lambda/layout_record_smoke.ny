module oculus.lambda.layout_record_smoke

import nil.std.core
import nil.std.collections
import nil.std.io
import anomalous.desk
import lambda.lattice.document
import lambda.host.permission
import lambda.surface.desktop
import lambda.surface.reactor
import oculus.lambda.uniscreen
import oculus.lambda.layout_record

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

fn bad_records()
    let data = encode_layout(new_screen()).unwrap()
    let empty: array<u8> = []
    require(decode_layout(empty).is_error(), "empty record")
    data[7] = 0 as u8
    require(decode_layout(data).is_error(), "bad CRC")
    data[7] = 1 as u8
    reject(data, 0, 0, "bad magic")
    reject(data, 4, 2, "unsupported version")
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
    let last = data.len() - 4 - 9
    reject(data, last, desk_quit, "a command cannot be restored as an instrument")
    reject(data, last + 2, 4, "offscreen x")
    reject(data, last + 6, 0, "narrow final card")
    require(decode_layout(data).is_ok(), "mutations restored")
    let shorter: array<u8> = []
    let mut i: i64 = 0
    while i < data.len() - 1
        shorter.push(data[i])
        i = i + 1
    end while
    checksum(shorter)
    require(decode_layout(shorter).is_error(), "truncated final card with a valid checksum")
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
    bad_records()
    bad_bindings()
    println("oculus layout smoke passed")
    return 0
end fn
