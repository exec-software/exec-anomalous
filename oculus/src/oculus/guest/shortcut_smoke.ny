# Strict VM coverage of the same chord map used by the guest. Nonzero
# exit codes identify failed invariants without requiring a framebuffer.
module oculus.guest.shortcut_smoke

import oculus.guest.model
import oculus.lambda.desk_actions

fn exec_anomalous_oculus_shortcut_test_scans() -> i64
    # US set 1 uses the base key plus a modifier mask for shifted symbols.
    let mut i: i64 = 0
    while i < 10 do
        if exec_anomalous_oculus_input_scan_symbol(2 + i + 256) != 48 + (i + 1) % 10 then return 1 end if
        i = i + 1
    end while
    if exec_anomalous_oculus_input_scan_symbol(41) != 96 or exec_anomalous_oculus_input_scan_symbol(53) != 47 then return 2 end if
    if exec_anomalous_oculus_input_scan_symbol(25 + 768) != 112 or exec_anomalous_oculus_input_scan_symbol(44 + 1024) != 122 then return 3 end if
    if exec_anomalous_oculus_input_scan_symbol(29) != 0 or exec_anomalous_oculus_input_scan_symbol(56) != 0 then return 4 end if
    # Extended navigation, keypad divide and Delete must not alias base keys.
    i = 0
    while i < 128 do
        if exec_anomalous_oculus_input_scan_symbol(i + 128) != 0 then return 5 end if
        i = i + 1
    end while
    return 0
end fn

fn exec_anomalous_oculus_shortcut_test_defaults() -> i64
    if binding_count != 13 then return 10 end if
    let mut i: i64 = 0
    while i < binding_count do
        let action = exec_anomalous_oculus_shortcut_action(i)
        let mut key = desk_key(action)
        let mut mods = desk_mods(action)
        if action == history_undo then
            key = 122
            mods = 2
        else if action == history_redo then
            key = 121
            mods = 2
        else if action == canvas_motion then key = 109
        else if action == drawer_toggle then key = 100 end if
        if key == 0 or exec_anomalous_oculus_shortcut_key(i) != key then return 11 end if
        if exec_anomalous_oculus_shortcut_modifiers(action) != mods then return 12 end if
        if exec_anomalous_oculus_shortcut_resolve(key, mods) != action then return 13 end if
        if exec_anomalous_oculus_shortcut_changed(i) != 0 then return 14 end if
        i = i + 1
    end while
    return 0
end fn

fn exec_anomalous_oculus_shortcut_test_banks() -> i64
    # Fill both banks, including the highest usable modifier bit at slot 6.
    let mut i: i64 = 0
    while i < binding_count do
        if exec_anomalous_oculus_shortcut_assign(i, 97 + i, 5) != 0 then return 20 end if
        i = i + 1
    end while
    i = 0
    while i < binding_count do
        let action = exec_anomalous_oculus_shortcut_action(i)
        if exec_anomalous_oculus_shortcut_changed(i) != 1 or exec_anomalous_oculus_shortcut_key(i) != 97 + i then return 21 end if
        if exec_anomalous_oculus_shortcut_modifiers(action) != 5 then return 22 end if
        if exec_anomalous_oculus_shortcut_resolve(97 + i, 5) != action then return 23 end if
        if exec_anomalous_oculus_shortcut_assign(i, 0, 0) != 0 then return 24 end if
        if exec_anomalous_oculus_shortcut_changed(i) != 1 or exec_anomalous_oculus_shortcut_key(i) != 0 then return 25 end if
        if exec_anomalous_oculus_shortcut_modifiers(action) != 0 or exec_anomalous_oculus_shortcut_resolve(97 + i, 5) != 0 then return 26 end if
        i = i + 1
    end while
    # Modifier-only events have no base key. Clearing a row cannot make
    # those events invoke a command, even if all rows are unassigned.
    i = 0
    while i < 8 do
        if exec_anomalous_oculus_shortcut_resolve(0, i) != 0 then return 27 end if
        i = i + 1
    end while
    exec_anomalous_oculus_shortcut_reset()
    return exec_anomalous_oculus_shortcut_test_defaults()
end fn

fn exec_anomalous_oculus_shortcut_test_conflicts() -> i64
    # Unavailable Home and Undo still own their chords. Distinct
    # modifiers on the same base key remain independently dispatchable.
    if exec_anomalous_oculus_shortcut_assign(2, 104, 0) != action_home then return 30 end if
    if exec_anomalous_oculus_shortcut_assign(2, 122, 2) != history_undo then return 31 end if
    if exec_anomalous_oculus_shortcut_resolve(115, 0) != action_settings then return 32 end if
    if exec_anomalous_oculus_shortcut_assign(2, 122, 0) != 0 or exec_anomalous_oculus_shortcut_assign(12, 122, 3) != 0 then return 33 end if
    if exec_anomalous_oculus_shortcut_assign(7, 122, 3) != drawer_toggle then return 34 end if
    if exec_anomalous_oculus_shortcut_resolve(122, 0) != action_settings or exec_anomalous_oculus_shortcut_resolve(122, 2) != history_undo then return 35 end if
    if exec_anomalous_oculus_shortcut_resolve(122, 3) != drawer_toggle or exec_anomalous_oculus_shortcut_resolve(107, 2) != action_commands then return 36 end if

    # A reset cannot take a default that was assigned to another row.
    if exec_anomalous_oculus_shortcut_assign(7, 0, 0) != 0 or exec_anomalous_oculus_shortcut_assign(2, 107, 2) != 0 then return 37 end if
    if exec_anomalous_oculus_shortcut_restore(7) != action_settings then return 38 end if
    if exec_anomalous_oculus_shortcut_key(7) != 0 or exec_anomalous_oculus_shortcut_resolve(107, 2) != action_settings then return 39 end if
    if exec_anomalous_oculus_shortcut_restore(2) != 0 or exec_anomalous_oculus_shortcut_restore(7) != 0 then return 40 end if
    if exec_anomalous_oculus_shortcut_changed(2) != 0 or exec_anomalous_oculus_shortcut_changed(7) != 0 then return 41 end if
    if exec_anomalous_oculus_shortcut_assign(12, 100, 0) != 0 or exec_anomalous_oculus_shortcut_changed(12) != 0 then return 42 end if
    return exec_anomalous_oculus_shortcut_test_defaults()
end fn

fn exec_anomalous_oculus_shortcut_test_validation() -> i64
    if exec_anomalous_oculus_shortcut_assign(-1, 97, 2) != -1 or exec_anomalous_oculus_shortcut_assign(binding_count, 97, 2) != -1 then return 50 end if
    if exec_anomalous_oculus_shortcut_restore(-1) != -1 or exec_anomalous_oculus_shortcut_restore(binding_count) != -1 then return 51 end if
    if exec_anomalous_oculus_shortcut_changed(-1) != 0 or exec_anomalous_oculus_shortcut_changed(binding_count) != 0 then return 61 end if
    if exec_anomalous_oculus_shortcut_key(-1) != 0 or exec_anomalous_oculus_shortcut_key(binding_count) != 0 then return 62 end if
    if exec_anomalous_oculus_shortcut_assign(6, 47, 0) != -1 or exec_anomalous_oculus_shortcut_assign(6, 112, 3) != -1 then return 52 end if
    if exec_anomalous_oculus_shortcut_assign(6, 0, 1) != -1 or exec_anomalous_oculus_shortcut_assign(6, 32, 0) != -1 then return 53 end if
    if exec_anomalous_oculus_shortcut_assign(6, 65, 0) != -1 or exec_anomalous_oculus_shortcut_assign(6, 123, 0) != -1 then return 54 end if
    if exec_anomalous_oculus_shortcut_assign(6, 106, -1) != -1 or exec_anomalous_oculus_shortcut_assign(6, 106, 8) != -1 then return 55 end if
    if exec_anomalous_oculus_shortcut_assign(6, 106, 6) != -1 or exec_anomalous_oculus_shortcut_assign(6, 106, 7) != -1 then return 56 end if
    let intact = exec_anomalous_oculus_shortcut_test_defaults()
    if intact != 0 then return intact end if
    # Exercise the endpoints of each symbol range at the last occupied
    # position of each bank, including a write with the highest modifier bit set.
    let mut slot: i64 = 6
    while slot <= 12 do
        let action = exec_anomalous_oculus_shortcut_action(slot)
        if exec_anomalous_oculus_shortcut_assign(slot, 47, 2) != 0 or exec_anomalous_oculus_shortcut_resolve(47, 2) != action then return 57 end if
        if exec_anomalous_oculus_shortcut_assign(slot, 96, 0) != 0 or exec_anomalous_oculus_shortcut_resolve(96, 0) != action then return 58 end if
        if exec_anomalous_oculus_shortcut_assign(slot, 122, 5) != 0 or exec_anomalous_oculus_shortcut_resolve(122, 5) != action then return 63 end if
        let mut i: i64 = 0
        while i < 10 do
            if exec_anomalous_oculus_shortcut_assign(slot, 48 + i, i % 6) != 0 then return 59 end if
            if exec_anomalous_oculus_shortcut_resolve(48 + i, i % 6) != action then return 60 end if
            i = i + 1
        end while
        if exec_anomalous_oculus_shortcut_restore(slot) != 0 then return 64 end if
        slot = slot + 6
    end while
    exec_anomalous_oculus_shortcut_reset()
    return exec_anomalous_oculus_shortcut_test_defaults()
end fn

fn main() -> i64
    let scans = exec_anomalous_oculus_shortcut_test_scans()
    if scans != 0 then return scans end if
    let defaults = exec_anomalous_oculus_shortcut_test_defaults()
    if defaults != 0 then return defaults end if
    let banks = exec_anomalous_oculus_shortcut_test_banks()
    if banks != 0 then return banks end if
    let conflicts = exec_anomalous_oculus_shortcut_test_conflicts()
    if conflicts != 0 then return conflicts end if
    return exec_anomalous_oculus_shortcut_test_validation()
end fn
