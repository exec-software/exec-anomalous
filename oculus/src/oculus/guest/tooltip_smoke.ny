# Strict VM checks for the freestanding UNIBAR. Each nonzero exit
# identifies a failed invariant without a display or a standard library.
module oculus.guest.tooltip_smoke

import oculus.guest.tooltip
import oculus.guest.model
import oculus.lambda.desk_actions

# Repaint the enabled keys after focus changes. Undo and the folded
# drawer can appear or disappear without changing the neighbouring IDs.
fn exec_anomalous_oculus_tooltip_test_bar(undo: i64, folded: i64)
    exec_anomalous_oculus_tooltip_bar_begin()
    exec_anomalous_oculus_tooltip_bar_key(action_shapes, 0, 88)
    if undo == 1 then exec_anomalous_oculus_tooltip_bar_key(history_undo, 127, 24) end if
    exec_anomalous_oculus_tooltip_bar_key(workspace_tab, 420, 92)
    if folded == 1 then exec_anomalous_oculus_tooltip_bar_key(drawer_toggle, 862, 24) end if
    exec_anomalous_oculus_tooltip_bar_key(action_activity, 888, 24)
    exec_anomalous_oculus_tooltip_bar_key(action_reactor, 966, 24)
    exec_anomalous_oculus_tooltip_bar_key(action_settings, 992, 24)
    exec_anomalous_oculus_tooltip_bar_end()
end fn

fn exec_anomalous_oculus_tooltip_test_keyboard() -> i64
    exec_anomalous_oculus_tooltip_explore(action_shapes)
    exec_anomalous_oculus_tooltip_test_bar(0, 0)
    if exec_anomalous_oculus_tooltip_keyboard() != 1 or exec_anomalous_oculus_tooltip_visible() != 1 then return 1 end if
    if exec_anomalous_oculus_tooltip_wakes() != 0 or exec_anomalous_oculus_tooltip_lift() != 0 then return 2 end if
    exec_anomalous_oculus_tooltip_cycle(-1)
    exec_anomalous_oculus_tooltip_test_bar(0, 0)
    if exec_anomalous_oculus_tooltip_target() != action_settings then return 3 end if
    exec_anomalous_oculus_tooltip_select()
    if exec_anomalous_oculus_tooltip_target() != action_canvas or exec_anomalous_oculus_tooltip_source() != action_settings then return 4 end if
    exec_anomalous_oculus_tooltip_cycle(1)
    exec_anomalous_oculus_tooltip_test_bar(0, 0)
    if exec_anomalous_oculus_tooltip_target() != action_shapes then return 5 end if
    exec_anomalous_oculus_tooltip_cycle(1)
    exec_anomalous_oculus_tooltip_test_bar(0, 0)
    if exec_anomalous_oculus_tooltip_target() != workspace_tab or exec_anomalous_oculus_tooltip_anchor() != 466 then return 6 end if
    exec_anomalous_oculus_tooltip_cycle(1)
    exec_anomalous_oculus_tooltip_test_bar(1, 1)
    if exec_anomalous_oculus_tooltip_target() != action_activity then return 7 end if
    exec_anomalous_oculus_tooltip_cycle(-1)
    exec_anomalous_oculus_tooltip_test_bar(1, 1)
    if exec_anomalous_oculus_tooltip_target() != drawer_toggle then return 8 end if
    exec_anomalous_oculus_tooltip_select()
    if exec_anomalous_oculus_tooltip_target() != drawer_settings then return 9 end if
    exec_anomalous_oculus_tooltip_select()
    if exec_anomalous_oculus_tooltip_target() != drawer_toggle then return 10 end if
    exec_anomalous_oculus_tooltip_test_bar(1, 0)
    if exec_anomalous_oculus_tooltip_visible() != 0 or exec_anomalous_oculus_tooltip_keyboard() != 0 or exec_anomalous_oculus_tooltip_target() != 0 then return 11 end if
    exec_anomalous_oculus_tooltip_explore(workspace_tab)
    exec_anomalous_oculus_tooltip_test_bar(1, 0)
    exec_anomalous_oculus_tooltip_cycle(-1)
    exec_anomalous_oculus_tooltip_test_bar(1, 0)
    exec_anomalous_oculus_tooltip_select()
    if exec_anomalous_oculus_tooltip_target() != history_undo or exec_anomalous_oculus_tooltip_height() != 38 then return 12 end if
    if exec_anomalous_oculus_tooltip_contains(139, 70) != 1 or exec_anomalous_oculus_tooltip_contains(139, 71) != 0 then return 13 end if
    exec_anomalous_oculus_tooltip_point(action_shapes, 72, 20)
    if exec_anomalous_oculus_tooltip_source() != action_shapes or exec_anomalous_oculus_tooltip_visible() != 0 then return 14 end if
    exec_anomalous_oculus_tooltip_explore(0)
    if exec_anomalous_oculus_tooltip_source() != 0 or exec_anomalous_oculus_tooltip_wakes() != 0 then return 15 end if
    return 0
end fn

fn exec_anomalous_oculus_tooltip_test_bounds() -> i64
    if tooltip_width != 252 or tooltip_top != 33 then return 20 end if
    if tooltip_option_y != 94 or tooltip_option_height != 36 then return 21 end if
    exec_anomalous_oculus_tooltip_explore(action_settings)
    let mut x: i64 = 0
    while x < 1024 do
        exec_anomalous_oculus_tooltip_bar_begin()
        exec_anomalous_oculus_tooltip_bar_key(action_settings, x, 1)
        exec_anomalous_oculus_tooltip_bar_end()
        let mut left = x - 126
        if left < 4 then left = 4 end if
        if left > 768 then left = 768 end if
        if exec_anomalous_oculus_tooltip_anchor() != x or exec_anomalous_oculus_tooltip_left() != left then return 22 end if
        if exec_anomalous_oculus_tooltip_height() != 97 then return 23 end if
        if exec_anomalous_oculus_tooltip_contains(left, 33) != 1 or exec_anomalous_oculus_tooltip_contains(left + 251, 129) != 1 then return 24 end if
        if exec_anomalous_oculus_tooltip_contains(left - 1, 94) != 0 or exec_anomalous_oculus_tooltip_contains(left + 252, 94) != 0 then return 25 end if
        if exec_anomalous_oculus_tooltip_contains(left, 32) != 0 or exec_anomalous_oculus_tooltip_contains(left, 130) != 0 then return 26 end if
        x = x + 1
    end while
    exec_anomalous_oculus_tooltip_cycle(1)
    if exec_anomalous_oculus_tooltip_target() != action_settings then return 27 end if
    exec_anomalous_oculus_tooltip_bar_begin()
    exec_anomalous_oculus_tooltip_bar_end()
    if exec_anomalous_oculus_tooltip_contains(800, 94) != 0 or exec_anomalous_oculus_tooltip_source() != 0 then return 28 end if
    return 0
end fn

fn exec_anomalous_oculus_tooltip_test_dwell() -> i64
    exec_anomalous_oculus_tooltip_clear()
    exec_anomalous_oculus_tooltip_point(history_undo, 139, 10)
    exec_anomalous_oculus_tooltip_test_bar(0, 0)
    if exec_anomalous_oculus_tooltip_wakes() != 0 or exec_anomalous_oculus_tooltip_source() != 0 then return 30 end if
    exec_anomalous_oculus_tooltip_point(action_activity, 900, 8)
    if exec_anomalous_oculus_tooltip_elapsed(16, 1) != 0 then return 31 end if
    exec_anomalous_oculus_tooltip_point(action_settings, 1002, 9)
    exec_anomalous_oculus_tooltip_test_bar(0, 0)
    if exec_anomalous_oculus_tooltip_wakes() != 16 or exec_anomalous_oculus_tooltip_elapsed(16, 1) != 0 then return 32 end if
    exec_anomalous_oculus_tooltip_point(action_settings, 1003, 15)
    if exec_anomalous_oculus_tooltip_wakes() != 16 or exec_anomalous_oculus_tooltip_elapsed(15, 1) != 0 then return 33 end if
    if exec_anomalous_oculus_tooltip_wakes() != 1 or exec_anomalous_oculus_tooltip_target() != 0 or exec_anomalous_oculus_tooltip_visible() != 0 then return 34 end if
    if exec_anomalous_oculus_tooltip_elapsed(1, 1) != 1 or exec_anomalous_oculus_tooltip_lift() != 8 then return 35 end if
    exec_anomalous_oculus_tooltip_cycle(-1)
    exec_anomalous_oculus_tooltip_select()
    if exec_anomalous_oculus_tooltip_keyboard() != 0 or exec_anomalous_oculus_tooltip_target() != action_settings then return 36 end if
    exec_anomalous_oculus_tooltip_step()
    if exec_anomalous_oculus_tooltip_lift() != 2 then return 37 end if
    exec_anomalous_oculus_tooltip_step()
    exec_anomalous_oculus_tooltip_step()
    if exec_anomalous_oculus_tooltip_lift() != 0 or exec_anomalous_oculus_tooltip_elapsed(16, 1) != 0 then return 38 end if
    exec_anomalous_oculus_tooltip_point(action_reactor, 978, 15)
    if exec_anomalous_oculus_tooltip_visible() != 0 or exec_anomalous_oculus_tooltip_source() != action_reactor then return 39 end if
    exec_anomalous_oculus_tooltip_point(0, 500, 300)
    if exec_anomalous_oculus_tooltip_wakes() != 0 or exec_anomalous_oculus_tooltip_elapsed(16, 1) != 0 or exec_anomalous_oculus_tooltip_source() != 0 then return 40 end if
    return 0
end fn

fn exec_anomalous_oculus_tooltip_test_crossing() -> i64
    exec_anomalous_oculus_tooltip_explore(action_settings)
    exec_anomalous_oculus_tooltip_test_bar(0, 0)
    exec_anomalous_oculus_tooltip_select()
    exec_anomalous_oculus_tooltip_point(action_reactor, 978, 16)
    if exec_anomalous_oculus_tooltip_keyboard() != 0 or exec_anomalous_oculus_tooltip_target() != action_settings then return 50 end if
    if exec_anomalous_oculus_tooltip_wakes() != 16 or exec_anomalous_oculus_tooltip_elapsed(16, 1) != 0 then return 51 end if
    exec_anomalous_oculus_tooltip_point(0, 955, 32)
    if exec_anomalous_oculus_tooltip_wakes() != 2 or exec_anomalous_oculus_tooltip_elapsed(1, 1) != 0 then return 52 end if
    exec_anomalous_oculus_tooltip_point(0, 955, 33)
    if exec_anomalous_oculus_tooltip_wakes() != 0 or exec_anomalous_oculus_tooltip_target() != action_settings then return 53 end if
    exec_anomalous_oculus_tooltip_point(action_reactor, 978, 20)
    exec_anomalous_oculus_tooltip_point(action_settings, 1002, 20)
    if exec_anomalous_oculus_tooltip_wakes() != 0 then return 54 end if
    exec_anomalous_oculus_tooltip_point(action_reactor, 978, 20)
    if exec_anomalous_oculus_tooltip_elapsed(16, 0) != 0 then return 55 end if
    exec_anomalous_oculus_tooltip_point(action_activity, 900, 25)
    if exec_anomalous_oculus_tooltip_elapsed(1, 0) != 0 or exec_anomalous_oculus_tooltip_wakes() != 1 then return 56 end if
    if exec_anomalous_oculus_tooltip_elapsed(1, 0) != 1 or exec_anomalous_oculus_tooltip_visible() != 0 then return 57 end if
    if exec_anomalous_oculus_tooltip_source() != action_activity or exec_anomalous_oculus_tooltip_target() != 0 then return 58 end if
    exec_anomalous_oculus_tooltip_test_bar(0, 0)
    if exec_anomalous_oculus_tooltip_elapsed(16, 0) != 0 or exec_anomalous_oculus_tooltip_wakes() != 16 then return 59 end if
    if exec_anomalous_oculus_tooltip_elapsed(16, 0) != 1 or exec_anomalous_oculus_tooltip_lift() != 0 then return 60 end if
    if exec_anomalous_oculus_tooltip_target() != action_activity then return 61 end if
    exec_anomalous_oculus_tooltip_point(0, 768, 32)
    if exec_anomalous_oculus_tooltip_elapsed(16, 1) != 0 or exec_anomalous_oculus_tooltip_elapsed(2, 1) != 1 then return 62 end if
    if exec_anomalous_oculus_tooltip_source() != 0 or exec_anomalous_oculus_tooltip_wakes() != 0 then return 63 end if
    exec_anomalous_oculus_tooltip_explore(action_settings)
    exec_anomalous_oculus_tooltip_test_bar(0, 0)
    exec_anomalous_oculus_tooltip_point(0, 767, 32)
    if exec_anomalous_oculus_tooltip_visible() != 0 or exec_anomalous_oculus_tooltip_wakes() != 0 then return 64 end if
    return 0
end fn

fn exec_anomalous_oculus_tooltip_test_options() -> i64
    if exec_anomalous_oculus_tooltip_related(action_activity) != action_shapes then return 70 end if
    if exec_anomalous_oculus_tooltip_related(action_settings) != action_canvas then return 71 end if
    if exec_anomalous_oculus_tooltip_related(action_reactor) != desk_list then return 72 end if
    if exec_anomalous_oculus_tooltip_related(action_commands) != action_category_shortcuts then return 73 end if
    if exec_anomalous_oculus_tooltip_related(action_shapes) != action_reactor then return 74 end if
    if exec_anomalous_oculus_tooltip_related(desk_list) != action_reactor then return 75 end if
    if exec_anomalous_oculus_tooltip_related(drawer_toggle) != drawer_settings then return 76 end if
    if exec_anomalous_oculus_tooltip_related(desktop_layer) != action_canvas then return 77 end if
    if exec_anomalous_oculus_tooltip_related(wiring_layer) != action_shapes then return 78 end if
    if exec_anomalous_oculus_tooltip_related(workspace_tab) != desk_list or exec_anomalous_oculus_tooltip_related(input_tab) != desk_list then return 79 end if
    if exec_anomalous_oculus_tooltip_related(history_undo) != 0 or exec_anomalous_oculus_tooltip_related(0) != 0 then return 80 end if
    return 0
end fn

fn main() -> i64
    let keys = exec_anomalous_oculus_tooltip_test_keyboard()
    if keys != 0 then return keys end if
    let bounds = exec_anomalous_oculus_tooltip_test_bounds()
    if bounds != 0 then return bounds end if
    let dwell = exec_anomalous_oculus_tooltip_test_dwell()
    if dwell != 0 then return dwell end if
    let crossing = exec_anomalous_oculus_tooltip_test_crossing()
    if crossing != 0 then return crossing end if
    return exec_anomalous_oculus_tooltip_test_options()
end fn
