module oculus.lambda.history_smoke

import nil.std.core
import nil.std.collections
import lambda.lattice.document
import lambda.lattice.operation
import lambda.host.permission
import lambda.host.surface
import lambda.surface.desktop
import oculus.lambda.history

fn require(ok: bool, message: text)
    if not ok then panic(message) end if
end fn

fn points(d: Desktop, x: i32, y: i32, want_x: i32, want_y: i32, message: text)
    let (got_x, got_y) = snap_point(d, x, y)
    if got_x != want_x or got_y != want_y then
        println(message + " got " + Convert.i32_to_text(got_x) + "," + Convert.i32_to_text(got_y))
        panic(message)
    end if
end fn

fn magnets()
    let (zero, start) = new_desktop()
    let (one, a) = restore_instrument(zero, start, desk_geometry, Rect { x: 375, y: 380, width: 250, height: 240 })
    let (two, b) = restore_instrument(one, a, desk_clock, Rect { x: 10, y: 100, width: 250, height: 240 })
    let (pressed, c) = desktop_input(two, b, desk_press, 50, 120)
    require(pressed.drag == drag_move and pressed.selected == 1, "captured")
    points(two, 150, 400, 150, 400, "no capture")
    points(pressed, 50, 120, 50, 120, "click")
    points(pressed, 139, 400, 165, 400, "left 26")
    points(pressed, 138, 400, 138, 400, "out of reach 27")
    points(pressed, 151, 244, 165, 244, "35 percent of 240")
    points(pressed, 151, 243, 151, 243, "less than 35 percent")
    points(pressed, 681, 400, 665, 400, "right")
    points(pressed, 400, 168, 400, 160, "top")
    points(pressed, 400, 625, 400, 640, "bottom")
    points(pressed, 630, 140, 630, 140, "distant corner")
    let (x, y) = snap_point(pressed, 139, 400)
    let (preview, e) = desktop_input(pressed, c, desk_move, x, y)
    require(preview.preview.x == 125 and preview.page.revision == 4 and
        value_at(preview.page.card_x, 1) == 10 and ledger_length(preview.policy) == 4, "no mutation")
    let (rx, ry) = snap_point(preview, 139, 400)
    let (moved, f) = desktop_input(preview, e, desk_release, rx, ry)
    require(value_at(moved.page.card_x, 1) == preview.preview.x and moved.page.revision == 5 and
        ledger_length(moved.policy) == 5 and value_at(moved.policy.seen_actor_kind, 4) == actor_person, "preview/release")
    let (scale, _) = desktop_input(two, b, desk_press, 250, 330)
    require(scale.drag == drag_resize, "resize captured")
    points(scale, 139, 400, 139, 400, "never resize")
    pressed.page = moved.page
    points(pressed, 139, 400, 139, 400, "stale drag")
    let (three, g) = restore_instrument(two, b, desk_geometry, Rect { x: 365, y: 380, width: 250, height: 240 })
    let (captured, _) = desktop_input(three, g, desk_press, 50, 120)
    points(captured, 150, 400, 155, 400, "nearest candidate")
    let (blocked, q) = restore_instrument(one, a, desk_geometry, Rect { x: 80, y: 80, width: 250, height: 300 })
    let (held, _) = desktop_input(blocked, q, desk_press, 120, 100)
    points(held, 400, 100, 400, 100, "no coincident movement")
    println("snap passed")
end fn

fn pages()
    let h = empty_history()
    let (a, n) = new_desktop()
    let (b, words) = desktop_input(a, n, desk_clock, 0, 0)
    let added = remember(h, a.page)
    let op = handle_of(words, "add-atom")
    b.policy = grant(b.policy, op, person(), -1)
    let (undone, c, after) = replay(added, b, words, true)
    require(not can_replay(h, true) and can_replay(added, true), "source preserved")
    require(c.reason == "" and card_count(c.page) == 0 and c.page.revision == 3, "undo")
    require(not can_replay(undone, true) and can_replay(undone, false), "undo stack")
    require(ledger_length(c.policy) == 3 and ledger_length(b.policy) == 2 and
        value_at(c.policy.seen_actor_kind, 2) == actor_person and ledger_operation(c.policy, 2) == handle_of(after, "undo"), "real ledger")
    require(is_granted(c.policy, op, 10), "grant survives")
    c.policy = revoke(c.policy, op)
    let (redone, d, final_names) = replay(undone, c, after, false)
    require(d.reason == "" and card_count(d.page) == 1 and d.page.revision == 4 and
        freshness(d.page, snapshot_of(b.page)) == stale and d.selected == none_index and d.drag == 0, "redo")
    require(not is_granted(d.policy, op, 10) and ledger_length(d.policy) == 4 and
        ledger_operation(d.policy, 3) == handle_of(final_names, "redo"), "revocation survives")
    require(can_replay(redone, true) and not can_replay(redone, false), "redo stack")
    require(instrument(d, final_names, 0) == desk_clock, "name handles")
    let branch = remember(undone, c.page)
    require(not can_replay(branch, false) and can_replay(undone, false), "branch")
    let (unchanged, no_op, _) = replay(undone, c, after, true)
    require(no_op.page.revision == 3 and ledger_length(no_op.policy) == 3 and can_replay(unchanged, false), "empty direction")
    let (preserved, denied, _) = replay(undone, c, n, false)
    require(denied.reason != "" and denied.page.revision == 3 and can_replay(preserved, false), "short names")
    let previous = remember(h, b.page)
    let (e, e_names) = desktop_input(b, words, desk_remove, 0, 0)
    b.page.card_x = vec_set(b.page.card_x, 0, 421)
    let (z, unremoved, latest) = replay(previous, e, e_names, true)
    require(unremoved.page.revision == 4 and value_at(unremoved.page.card_x, 0) == 65 and
        instrument(unremoved, latest, 0) == desk_clock, "independent old page")
    unremoved.page.card_x = vec_set(unremoved.page.card_x, 0, 119)
    require(value_at(previous.past[0].card_x, 0) == 65 and value_at(undone.future[0].card_x, 0) == 65, "independent replay")
    previous.past[0].stage_cards = vec_push(previous.past[0].stage_cards, 999)
    let (same, invalid, _) = replay(previous, e, e_names, true)
    require(invalid.reason != "" and invalid.page.revision == 3 and can_replay(same, true), "invariants")
    e.page.revision = 2147483647
    let (_, ceiling, _) = replay(added, e, e_names, true)
    require(ceiling.reason != "" and ceiling.page.revision == 2147483647, "revision ceiling")
    println("replay passed")
end fn

fn bound()
    let mut h = empty_history()
    let (d, names) = new_desktop()
    let mut i: i32 = 0
    while i < 57
        d.page.revision = i
        h = remember(h, d.page)
        i = i + 1
    end while
    require(h.past.len() == 50 and h.past[0].revision == 7 and h.past[49].revision == 56, "bounded history")
    d.page.revision = 57
    let mut desk = d
    let mut words = names
    while can_replay(h, true)
        let (next, edit, n) = replay(h, desk, words, true)
        require(edit.reason == "", "walk undo")
        h = next
        desk = edit
        words = n
    end while
    require(desk.page.revision == 107 and h.future.len() == 50, "undo across limit")
    while can_replay(h, false)
        let (next, edit, n) = replay(h, desk, words, false)
        require(edit.reason == "", "walk redo")
        h = next
        desk = edit
        words = n
    end while
    require(desk.page.revision == 157 and h.past.len() == 50 and ledger_length(desk.policy) == 100, "redo across limit")
    println("bound passed")
end fn

fn main() -> i32
    magnets()
    pages()
    bound()
    println("oculus history smoke passed")
    return 0
end fn
