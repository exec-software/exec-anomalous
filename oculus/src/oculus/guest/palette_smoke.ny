# Exercise the guest model in the strict VM. Each failed check has a
# distinct exit code. Only the literal reader comes from the test adapter.
module oculus.guest.palette_smoke

import oculus.guest.draw
import oculus.guest.model
import oculus.lambda.desk_actions

fn exec_anomalous_oculus_palette_test_type(value: text)
    exec_anomalous_oculus_palette_query_clear()
    let mut i: i64 = 0
    while i < 96 do
        let code = exec_anomalous_oculus_text_octet(value, i)
        if code == 0 then return end if
        exec_anomalous_oculus_palette_query_edit(code)
        i = i + 1
    end while
end fn

fn exec_anomalous_oculus_palette_test_edit() -> i64
    exec_anomalous_oculus_palette_test_type("  ")
    exec_anomalous_oculus_palette_query_edit(8)
    exec_anomalous_oculus_palette_query_edit(0)
    if exec_anomalous_oculus_palette_query_size() != 0 then return 1 end if
    if exec_anomalous_oculus_command_rank(action_stage) != 3 then return 2 end if

    # Cross the 12-letter boundary in both directions and reject overflow.
    exec_anomalous_oculus_palette_test_type("abcdefghijklmnopqrstuvwxyz")
    if exec_anomalous_oculus_palette_query_size() != 24 then return 3 end if
    if exec_anomalous_oculus_palette_query_char(-1) != 0 or exec_anomalous_oculus_palette_query_char(24) != 0 then return 9 end if
    let mut i: i64 = 24
    while i > 0 do
        if exec_anomalous_oculus_palette_query_char(i - 1) != 64 + i then return 4 end if
        exec_anomalous_oculus_palette_query_edit(8)
        i = i - 1
        if exec_anomalous_oculus_palette_query_size() != i then return 5 end if
    end while
    exec_anomalous_oculus_palette_test_type("  KeyBoard    ShoRtcUts  ")
    if exec_anomalous_oculus_command_rank(action_category_shortcuts) != 1 then return 6 end if
    exec_anomalous_oculus_palette_test_type("Drawer settinx")
    if exec_anomalous_oculus_command_matches(drawer_settings) != 0 then return 7 end if
    exec_anomalous_oculus_palette_query_edit(8)
    exec_anomalous_oculus_palette_query_edit(103)
    exec_anomalous_oculus_palette_query_edit(115)
    if exec_anomalous_oculus_command_rank(drawer_settings) != 1 then return 8 end if
    return 0
end fn

fn exec_anomalous_oculus_palette_test_rank() -> i64
    # Every named action in the guest catalogue fits in a complete query.
    let mut action: i64 = 1
    while action <= atoma_status do
        let title = exec_anomalous_oculus_command_title(action)
        if exec_anomalous_oculus_text_octet(title, 0) != 0 then
            exec_anomalous_oculus_palette_test_type(title)
            if exec_anomalous_oculus_command_rank(action) != 1 then return 100 + action end if
        end if
        action = action + 1
    end while
    exec_anomalous_oculus_palette_test_type("drawer")
    if exec_anomalous_oculus_command_rank(drawer_toggle) != 1 then return 10 end if
    if exec_anomalous_oculus_command_rank(drawer_settings) != 2 then return 11 end if
    exec_anomalous_oculus_palette_test_type("settings")
    if exec_anomalous_oculus_command_rank(action_settings) != 1 then return 12 end if
    if exec_anomalous_oculus_command_rank(drawer_settings) != 3 then return 13 end if
    exec_anomalous_oculus_palette_test_type("screen resolution")
    if exec_anomalous_oculus_command_rank(action_category_display) != 3 then return 14 end if
    exec_anomalous_oculus_palette_test_type("monitor settings disp")
    if exec_anomalous_oculus_command_rank(action_category_display) != 3 then return 15 end if
    if exec_anomalous_oculus_command_rank(action_category_appearance) != 0 then return 16 end if
    exec_anomalous_oculus_palette_test_type("displ refresh geometry")
    if exec_anomalous_oculus_command_rank(action_category_display) != 0 then return 17 end if

    exec_anomalous_oculus_palette_test_type("keys remap")
    if exec_anomalous_oculus_command_matches(action_category_shortcuts) != 1 then return 18 end if
    exec_anomalous_oculus_palette_test_type("colors dark")
    if exec_anomalous_oculus_command_matches(action_theme) != 1 then return 19 end if
    exec_anomalous_oculus_palette_test_type("position drawer")
    if exec_anomalous_oculus_command_matches(drawer_settings) != 1 then return 20 end if
    exec_anomalous_oculus_palette_test_type("shader field")
    if exec_anomalous_oculus_command_matches(action_source_field) != 1 then return 21 end if
    if exec_anomalous_oculus_command_matches(action_source_plain) != 0 then return 22 end if
    exec_anomalous_oculus_palette_test_type("Enable motion")
    if exec_anomalous_oculus_command_rank(canvas_motion) != 1 then return 23 end if
    exec_anomalous_oculus_canvas_motion_toggle()
    if exec_anomalous_oculus_command_rank(canvas_motion) == 1 then return 24 end if
    exec_anomalous_oculus_palette_test_type("Pause motion")
    if exec_anomalous_oculus_command_rank(canvas_motion) != 1 then return 25 end if
    exec_anomalous_oculus_canvas_motion_toggle()
    # The final letter alone distinguishes these full-width queries.
    exec_anomalous_oculus_palette_test_type("display resolution screz")
    if exec_anomalous_oculus_command_rank(action_category_display) != 0 then return 26 end if
    exec_anomalous_oculus_palette_query_edit(8)
    exec_anomalous_oculus_palette_query_edit(101)
    if exec_anomalous_oculus_command_rank(action_category_display) != 3 then return 27 end if
    return 0
end fn

fn exec_anomalous_oculus_palette_test_settings() -> i64
    if exec_anomalous_oculus_palette_settings_action(action_category_appearance) != 1 then return 30 end if
    if exec_anomalous_oculus_palette_settings_action(action_category_shortcuts) != 1 then return 31 end if
    if exec_anomalous_oculus_palette_settings_action(action_category_display) != 1 then return 32 end if
    if exec_anomalous_oculus_palette_settings_action(drawer_settings) != 1 then return 33 end if
    if exec_anomalous_oculus_palette_settings_action(action_theme) != 1 then return 34 end if
    if exec_anomalous_oculus_palette_settings_action(action_canvas) != 1 then return 35 end if
    if exec_anomalous_oculus_palette_settings_action(action_source_plain) != 1 then return 36 end if
    if exec_anomalous_oculus_palette_settings_action(action_source_field) != 1 then return 37 end if
    if exec_anomalous_oculus_palette_settings_action(canvas_motion) != 1 then return 38 end if
    if exec_anomalous_oculus_palette_settings_action(reset_bindings) != 1 then return 39 end if
    # Only these ten entries belong in Settings. Check the remaining
    # catalogue, private drawer controls and binding rows for leaks.
    let mut count: i64 = 0
    let mut action: i64 = 0
    while action < bind_start + binding_count do
        count = count + exec_anomalous_oculus_palette_settings_action(action)
        action = action + 1
    end while
    if count != 10 then return 40 end if
    return 0
end fn

fn exec_anomalous_oculus_palette_test_bindings() -> i64
    exec_anomalous_oculus_palette_test_type("key d")
    if exec_anomalous_oculus_command_matches(drawer_toggle) != 1 then return 50 end if
    if exec_anomalous_oculus_command_matches(drawer_settings) != 0 then return 51 end if
    if exec_anomalous_oculus_shortcut_rebind(12, 121) != 1 then return 52 end if
    if exec_anomalous_oculus_command_matches(drawer_toggle) != 0 then return 53 end if
    exec_anomalous_oculus_palette_test_type(" KEY   Y  ")
    if exec_anomalous_oculus_command_matches(drawer_toggle) != 1 then return 54 end if
    if exec_anomalous_oculus_command_matches(history_redo) != 1 then return 55 end if
    exec_anomalous_oculus_shortcut_reset()
    if exec_anomalous_oculus_command_matches(drawer_toggle) != 0 then return 56 end if
    if exec_anomalous_oculus_command_matches(history_redo) != 1 then return 57 end if
    return 0
end fn

fn exec_anomalous_oculus_palette_test_symbols() -> i64
    exec_anomalous_oculus_palette_test_type("key")
    if exec_anomalous_oculus_palette_key_pending() != 0 then return 60 end if
    exec_anomalous_oculus_palette_test_type("keys")
    if exec_anomalous_oculus_palette_key_pending() != 0 then return 61 end if
    exec_anomalous_oculus_palette_test_type("  KeY   ")
    if exec_anomalous_oculus_palette_key_pending() != 1 then return 62 end if
    exec_anomalous_oculus_palette_query_edit(58)
    if exec_anomalous_oculus_palette_key_pending() != 1 then return 63 end if
    # A single base key may belong to several commands, even across banks.
    if exec_anomalous_oculus_shortcut_assign(2, 49, 0) != 0 or exec_anomalous_oculus_shortcut_assign(12, 49, 4) != 0 then return 64 end if
    exec_anomalous_oculus_palette_query_edit(49)
    if exec_anomalous_oculus_palette_key_pending() != 0 or exec_anomalous_oculus_palette_query_char(4) != 49 then return 65 end if
    if exec_anomalous_oculus_command_rank(action_settings) != 3 or exec_anomalous_oculus_command_rank(drawer_toggle) != 3 then return 66 end if
    if exec_anomalous_oculus_shortcut_assign(12, 47, 2) != 0 or exec_anomalous_oculus_command_matches(drawer_toggle) != 0 then return 67 end if
    exec_anomalous_oculus_palette_query_edit(8)
    if exec_anomalous_oculus_palette_key_pending() != 1 or exec_anomalous_oculus_palette_query_char(4) != 0 then return 68 end if
    exec_anomalous_oculus_palette_query_edit(47)
    if exec_anomalous_oculus_palette_query_char(4) != 47 or exec_anomalous_oculus_command_rank(drawer_toggle) != 3 then return 69 end if
    if exec_anomalous_oculus_command_matches(action_settings) != 0 then return 70 end if
    if exec_anomalous_oculus_shortcut_assign(12, 96, 5) != 0 then return 71 end if
    exec_anomalous_oculus_palette_test_type("key ` ")
    if exec_anomalous_oculus_palette_query_char(4) != 96 or exec_anomalous_oculus_command_rank(drawer_toggle) != 3 then return 72 end if
    let mut digit: i64 = 48
    while digit <= 57 do
        if exec_anomalous_oculus_shortcut_assign(12, digit, 4) != 0 then return 73 end if
        exec_anomalous_oculus_palette_test_type("key ")
        exec_anomalous_oculus_palette_query_edit(digit)
        if exec_anomalous_oculus_palette_query_char(4) != digit or exec_anomalous_oculus_command_rank(drawer_toggle) != 3 then return 74 end if
        digit = digit + 1
    end while
    exec_anomalous_oculus_palette_test_type("Dr4a`w/er")
    if exec_anomalous_oculus_command_rank(drawer_toggle) != 1 then return 75 end if
    exec_anomalous_oculus_shortcut_reset()
    return 0
end fn

fn exec_anomalous_oculus_palette_test_unbound() -> i64
    exec_anomalous_oculus_palette_test_type("  Unbound  ")
    if exec_anomalous_oculus_command_matches(action_home) != 0 or exec_anomalous_oculus_command_matches(drawer_settings) != 0 then return 80 end if
    if exec_anomalous_oculus_shortcut_assign(0, 0, 0) != 0 or exec_anomalous_oculus_shortcut_assign(9, 0, 0) != 0 then return 81 end if
    if exec_anomalous_oculus_command_rank(action_home) != 3 or exec_anomalous_oculus_command_rank(history_undo) != 3 then return 82 end if
    if exec_anomalous_oculus_command_matches(action_settings) != 0 or exec_anomalous_oculus_command_matches(reset_bindings) != 0 then return 83 end if
    if exec_anomalous_oculus_shortcut_restore(0) != 0 or exec_anomalous_oculus_command_matches(action_home) != 0 then return 84 end if
    if exec_anomalous_oculus_command_matches(history_undo) != 1 then return 85 end if
    exec_anomalous_oculus_shortcut_reset()
    if exec_anomalous_oculus_command_matches(history_undo) != 0 then return 86 end if
    return 0
end fn

fn main() -> i64
    let edit = exec_anomalous_oculus_palette_test_edit()
    if edit != 0 then return edit end if
    let rank = exec_anomalous_oculus_palette_test_rank()
    if rank != 0 then return rank end if
    let settings = exec_anomalous_oculus_palette_test_settings()
    if settings != 0 then return settings end if
    let bindings = exec_anomalous_oculus_palette_test_bindings()
    if bindings != 0 then return bindings end if
    let symbols = exec_anomalous_oculus_palette_test_symbols()
    if symbols != 0 then return symbols end if
    return exec_anomalous_oculus_palette_test_unbound()
end fn
