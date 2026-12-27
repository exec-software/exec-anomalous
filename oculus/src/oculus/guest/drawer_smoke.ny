# Strict VM smoke for the freestanding guest. Nonzero exits identify the
# failed invariant without importing a host display or the standard library.
module oculus.guest.drawer_smoke

import oculus.guest.drawer
import oculus.guest.model
import oculus.lambda.desk_actions

fn exec_anomalous_oculus_drawer_test_center(point: i64, extent: i64, inset: i64) -> i64
    if point < inset then return inset end if
    if point > extent - inset then return extent - inset end if
    return point
end fn

fn exec_anomalous_oculus_drawer_test_position(edge: i64, anchor: i64) -> i64
    if exec_anomalous_oculus_drawer_move(edge, anchor) != 1 then return 1 end if
    if exec_anomalous_oculus_drawer_edge() != edge then return 2 end if
    if exec_anomalous_oculus_drawer_anchor() != anchor then return 3 end if
    if exec_anomalous_oculus_drawer_pending() != 0 then return 4 end if
    let x = exec_anomalous_oculus_drawer_x()
    let y = exec_anomalous_oculus_drawer_y()
    let hx = exec_anomalous_oculus_drawer_handle_x()
    let hy = exec_anomalous_oculus_drawer_handle_y()
    if x < 0 or x + drawer_width > 1024 then return 5 end if
    if y < 33 or y + drawer_height > 768 then return 6 end if
    let folded = edge == drawer_top or (edge != drawer_bottom and anchor < 500)
    if folded then
        if exec_anomalous_oculus_drawer_folded() != 1 then return 7 end if
        if hx != drawer_slot or hy != 16 then return 8 end if
        if x + drawer_width / 2 != hx or y != 33 then return 9 end if
    else if edge == drawer_bottom then
        if hx != exec_anomalous_oculus_drawer_test_center(anchor * 1024 / 1000, 1024, 14) then return 10 end if
        if x + drawer_width / 2 != exec_anomalous_oculus_drawer_test_center(hx, 1024, drawer_width / 2) then return 11 end if
        if hy != 754 or y + drawer_height != 768 then return 12 end if
    else
        if hy != exec_anomalous_oculus_drawer_test_center(anchor * 768 / 1000, 768, 14) then return 13 end if
        if y + drawer_height / 2 != exec_anomalous_oculus_drawer_test_center(hy, 768, drawer_height / 2) then return 14 end if
        if edge == drawer_left then
            if hx != 14 or x != 0 then return 15 end if
        else
            if hx != 1010 or x + drawer_width != 1024 then return 16 end if
        end if
    end if
    exec_anomalous_oculus_drawer_begin()
    if folded then
        if exec_anomalous_oculus_drawer_pending() != 0 then return 17 end if
        return 0
    end if
    if exec_anomalous_oculus_drawer_folded() != 0 then return 18 end if
    if exec_anomalous_oculus_drawer_pending() != 1 then return 19 end if
    return 0
end fn

# Each step brings more of the panel into view. Reaching the target
# consumes the final wake and subsequent advances leave it stationary.
fn exec_anomalous_oculus_drawer_test_slide(edge: i64) -> i64
    if exec_anomalous_oculus_drawer_move(edge, 750) != 1 then return 20 end if
    let x = exec_anomalous_oculus_drawer_x()
    let y = exec_anomalous_oculus_drawer_y()
    exec_anomalous_oculus_drawer_begin()
    let mut previous = drawer_width
    if edge == drawer_bottom then previous = drawer_height end if
    let mut frame: i64 = 1
    while frame < drawer_steps do
        if exec_anomalous_oculus_drawer_pending() != 1 then return 21 end if
        let mut hidden = exec_anomalous_oculus_drawer_x() - x
        if edge == drawer_left then hidden = 0 - hidden end if
        if edge == drawer_bottom then
            if exec_anomalous_oculus_drawer_x() != x then return 22 end if
            hidden = exec_anomalous_oculus_drawer_y() - y
        else if exec_anomalous_oculus_drawer_y() != y then return 23 end if
        if hidden <= 0 or hidden >= previous then return 24 end if
        previous = hidden
        exec_anomalous_oculus_drawer_advance()
        frame = frame + 1
    end while
    if exec_anomalous_oculus_drawer_pending() != 0 then return 25 end if
    exec_anomalous_oculus_drawer_advance()
    if exec_anomalous_oculus_drawer_x() != x or exec_anomalous_oculus_drawer_y() != y then return 26 end if
    return 0
end fn

fn exec_anomalous_oculus_drawer_test_preferences() -> i64
    if exec_anomalous_oculus_drawer_move(drawer_right, 500) != 1 then return 30 end if
    exec_anomalous_oculus_drawer_begin()
    let x = exec_anomalous_oculus_drawer_x()
    if exec_anomalous_oculus_drawer_move(-1, 0) != 0 then return 31 end if
    if exec_anomalous_oculus_drawer_move(4, 1000) != 0 then return 32 end if
    if exec_anomalous_oculus_drawer_move(drawer_left, -1) != 0 then return 33 end if
    if exec_anomalous_oculus_drawer_move(drawer_bottom, 1001) != 0 then return 34 end if
    if exec_anomalous_oculus_drawer_edge() != drawer_right or exec_anomalous_oculus_drawer_anchor() != 500 then return 35 end if
    if exec_anomalous_oculus_drawer_x() != x or exec_anomalous_oculus_drawer_pending() != 1 then return 36 end if
    exec_anomalous_oculus_drawer_motion_toggle()
    if exec_anomalous_oculus_drawer_motion() != 0 or exec_anomalous_oculus_drawer_pending() != 0 then return 37 end if
    exec_anomalous_oculus_drawer_begin()
    if exec_anomalous_oculus_drawer_pending() != 0 or exec_anomalous_oculus_drawer_x() + drawer_width != 1024 then return 38 end if
    exec_anomalous_oculus_drawer_motion_toggle()
    exec_anomalous_oculus_drawer_begin()
    if exec_anomalous_oculus_drawer_motion() != 1 or exec_anomalous_oculus_drawer_x() != x then return 39 end if
    return 0
end fn

fn exec_anomalous_oculus_drawer_test_shortcuts() -> i64
    if exec_anomalous_oculus_shortcut_resolve(100, 0) != drawer_toggle then return 40 end if
    if exec_anomalous_oculus_shortcut_rebind(12, 109) != 0 then return 41 end if
    if exec_anomalous_oculus_shortcut_rebind(11, 100) != 0 then return 42 end if
    # Bind P, Z and Y across both words, retaining Ctrl+Z and Ctrl+Y.
    if exec_anomalous_oculus_shortcut_rebind(0, 112) != 1 then return 43 end if
    if exec_anomalous_oculus_shortcut_rebind(11, 122) != 1 then return 44 end if
    if exec_anomalous_oculus_shortcut_rebind(12, 121) != 1 then return 45 end if
    if exec_anomalous_oculus_shortcut_resolve(112, 0) != action_home then return 46 end if
    if exec_anomalous_oculus_shortcut_resolve(122, 0) != canvas_motion then return 47 end if
    if exec_anomalous_oculus_shortcut_resolve(122, 2) != history_undo then return 48 end if
    if exec_anomalous_oculus_shortcut_resolve(121, 0) != drawer_toggle then return 49 end if
    if exec_anomalous_oculus_shortcut_resolve(121, 2) != history_redo then return 50 end if
    if exec_anomalous_oculus_shortcut_resolve(100, 0) != 0 then return 51 end if
    if exec_anomalous_oculus_shortcut_rebind(11, 121) != 0 then return 52 end if
    if exec_anomalous_oculus_shortcut_rebind(12, 122) != 0 then return 53 end if
    if exec_anomalous_oculus_shortcut_rebind(binding_count, 111) != 0 then return 54 end if
    if exec_anomalous_oculus_shortcut_rebind(-1, 111) != 0 then return 55 end if
    if exec_anomalous_oculus_shortcut_key(11) != 122 or exec_anomalous_oculus_shortcut_key(12) != 121 then return 56 end if
    # "key y" must find both the new Y and the unchanged Ctrl+Y.
    exec_anomalous_oculus_palette_query_edit(107)
    exec_anomalous_oculus_palette_query_edit(101)
    exec_anomalous_oculus_palette_query_edit(121)
    exec_anomalous_oculus_palette_query_edit(32)
    exec_anomalous_oculus_palette_query_edit(121)
    if exec_anomalous_oculus_command_matches(drawer_toggle) != 1 then return 68 end if
    if exec_anomalous_oculus_command_matches(history_redo) != 1 then return 69 end if
    if exec_anomalous_oculus_command_matches(canvas_motion) != 0 then return 70 end if
    exec_anomalous_oculus_shortcut_reset()
    if exec_anomalous_oculus_command_matches(drawer_toggle) != 0 then return 71 end if
    exec_anomalous_oculus_palette_query_clear()
    if exec_anomalous_oculus_shortcut_key(0) != 104 or exec_anomalous_oculus_shortcut_key(11) != 109 then return 57 end if
    if exec_anomalous_oculus_shortcut_key(12) != 100 then return 58 end if
    if exec_anomalous_oculus_shortcut_resolve(121, 0) != 0 then return 59 end if
    return 0
end fn

fn exec_anomalous_oculus_drawer_test_preview() -> i64
    exec_anomalous_oculus_drawer_place_at(475, 361)
    if exec_anomalous_oculus_drawer_edge() != drawer_right or exec_anomalous_oculus_drawer_anchor() != 500 then return 60 end if
    exec_anomalous_oculus_drawer_begin()
    exec_anomalous_oculus_drawer_finish()
    if exec_anomalous_oculus_drawer_pending() != 0 or exec_anomalous_oculus_drawer_x() != 1024 - drawer_width then return 61 end if
    exec_anomalous_oculus_drawer_place_at(226, 313)
    if exec_anomalous_oculus_drawer_edge() != drawer_left or exec_anomalous_oculus_drawer_anchor() != 250 then return 62 end if
    exec_anomalous_oculus_drawer_place_at(416, 266)
    if exec_anomalous_oculus_drawer_edge() != drawer_top or exec_anomalous_oculus_drawer_anchor() != 750 then return 63 end if
    exec_anomalous_oculus_drawer_place_at(288, 453)
    if exec_anomalous_oculus_drawer_edge() != drawer_bottom or exec_anomalous_oculus_drawer_anchor() != 250 then return 64 end if
    exec_anomalous_oculus_drawer_place_at(495, 548)
    if exec_anomalous_oculus_drawer_edge() != drawer_bottom or exec_anomalous_oculus_drawer_anchor() != 1000 then return 65 end if
    exec_anomalous_oculus_drawer_place_at(164, 255)
    if exec_anomalous_oculus_drawer_edge() != drawer_left or exec_anomalous_oculus_drawer_anchor() != 0 then return 66 end if
    return 0
end fn

fn main() -> i64
    if exec_anomalous_oculus_drawer_edge() != drawer_right or exec_anomalous_oculus_drawer_anchor() != 750 then return 67 end if
    let preview = exec_anomalous_oculus_drawer_test_preview()
    if preview != 0 then return preview end if
    let mut edge = drawer_left
    while edge <= drawer_bottom do
        let mut anchor: i64 = 0
        while anchor <= 1000 do
            let position = exec_anomalous_oculus_drawer_test_position(edge, anchor)
            if position != 0 then return position end if
            anchor = anchor + 1
        end while
        if edge != drawer_top then
            let slide = exec_anomalous_oculus_drawer_test_slide(edge)
            if slide != 0 then return slide end if
        end if
        edge = edge + 1
    end while
    let preferences = exec_anomalous_oculus_drawer_test_preferences()
    if preferences != 0 then return preferences end if
    return exec_anomalous_oculus_drawer_test_shortcuts()
end fn
