module oculus.guest.main
import oculus.guest.draw
import oculus.guest.card
import oculus.guest.drawer
import oculus.guest.tooltip
import oculus.guest.paint
import oculus.guest.model
import oculus.lambda.desk_actions
import oculus.lattice.stage_edges
import vesper.radeon
import vesper.edid
import vessels.atoma

@interop("host")
fn exec_anomalous_vessel_workspace_blur() -> i64
end fn
@interop("host")
fn exec_anomalous_vessel_workspace_input(wakes: i64) -> i64
end fn
@interop("host")
fn exec_anomalous_vessel_workspace_present() -> i64
end fn
@interop("host")
fn exec_anomalous_vessel_workspace_display_word(index: i64) -> i64
end fn

let* desk: i64 = 0
let* layout: i64 = 0
let* selected: i64 = 0
let* left_kind: i64 = 0
let* right_kind: i64 = 1
let* surface: i64 = 0
let* particles: i64 = 1
let* canvas_phase: i64 = 0
let* ripple_age: i64 = 0
let* ripple_x: i64 = 0
let* ripple_y: i64 = 0
let* px: i64 = 512
let* py: i64 = 384
let* events: i64 = 0
let* last_code: i64 = 0
let* hovered: i64 = 0
let* pressed: i64 = 0
let* hovered_origin: i64 = 0
let* pressed_origin: i64 = 0
let* holding: i64 = 0
let* pointer_moved: i64 = 0
let* choice: i64 = 0
let* choices: i64 = 0
let* chosen: i64 = 0
# The palette borrows focus from a Settings page until cancelled.
# Private controls follow the thirteen binding slots at 50..62.
const palette_all: i64 = 64
const palette_settings: i64 = 65
const palette_keys: i64 = 66
const palette_previous: i64 = 67
const palette_next: i64 = 68
const shortcut_confirm: i64 = 69
const shortcut_cancel: i64 = 70
const shortcut_clear: i64 = 71
const shortcut_restore_start: i64 = 72
# The thirteen per-row restore controls occupy 72 through 84.
const first_grip: i64 = shortcut_restore_start + binding_count
const palette_rows: i64 = 8
let* palette_scope: i64 = 64
let* palette_parent: i64 = 0
let* palette_selection: i64 = 0
let* confirming: i64 = 0
let* editing: i64 = 0
let* conflict: i64 = 0
let* running: i64 = 1
let* adapter: i64 = 0
let* preferred_timing: i64 = 0

# Each desk owns a composition. The inlay, pointer and preferences
# belong to the one Uniscreen above them.
let* home: i64 = 0
let* left_bounds: i64 = 0
let* right_bounds: i64 = 0
let* other_snapshot: i64 = 0
let* other_right_bounds: i64 = 0
let* anchor_x: i64 = 0
let* anchor_y: i64 = 0

# The first word holds the left rectangle and eight bits of desk state.
# The second holds the right rectangle. With one reversible edit,
# either past or future owns history_right, never both.
let* history_right: i64 = 0
let* other_history_right: i64 = 0
let* past: i64 = 0
let* future: i64 = 0
let* other_past: i64 = 0
let* other_future: i64 = 0
let* snapping: i64 = 0
let* wiring: i64 = 0

fn exec_anomalous_oculus_desk_snapshot() -> i64
    let cards = left_bounds + (left_kind << 40) + (right_kind << 42)
    return cards + (layout << 44) + (home << 46) + (selected << 47)
end fn

# Swapping desks and replaying history use the same two-word restore.
fn exec_anomalous_oculus_desk_restore(saved: i64, peer: i64) -> i64
    let previous_right = right_bounds
    right_bounds = peer
    left_bounds = saved & 1099511627775
    left_kind = (saved >> 40) & 3
    right_kind = (saved >> 42) & 3
    layout = (saved >> 44) & 3
    home = (saved >> 46) & 1
    selected = (saved >> 47) & 1
    return previous_right
end fn

fn exec_anomalous_oculus_desk_record(before: i64, previous_right: i64)
    if before == exec_anomalous_oculus_desk_snapshot() then
        if previous_right == right_bounds then return end if
    end if
    history_right = previous_right
    past = before
    future = 0
end fn

fn exec_anomalous_oculus_desk_free() -> i64
    if layout == 0 then return 1 end if
    return home
end fn

fn exec_anomalous_oculus_desk_card_bounds(index: i64) -> i64
    if index == 0 then return left_bounds end if
    return right_bounds
end fn

fn exec_anomalous_oculus_desk_card_capture() -> i64
    if wiring != 0 then return -1 end if
    if exec_anomalous_oculus_desk_free() == 0 then return -1 end if
    if pressed == first_card then return 0 end if
    if pressed == second_card then return 1 end if
    if pressed == first_grip then return 0 end if
    if pressed == first_grip + 1 then return 1 end if
    return -1
end fn

fn exec_anomalous_oculus_desk_card_preview(index: i64) -> i64
    let box = exec_anomalous_oculus_desk_card_bounds(index)
    if exec_anomalous_oculus_desk_card_capture() != index then return box end if
    if pressed == first_grip + index then
        return exec_anomalous_oculus_card_resize(box, px - anchor_x, py - anchor_y)
    end if
    return exec_anomalous_oculus_card_move(box, exec_anomalous_oculus_desk_card_bounds(1 - index), px - anchor_x, py - anchor_y, snapping)
end fn

fn exec_anomalous_oculus_desk_card_commit(index: i64, box: i64)
    let before = exec_anomalous_oculus_desk_snapshot()
    let previous_right = right_bounds
    if index == 0 then left_bounds = box
    else right_bounds = box end if
    exec_anomalous_oculus_desk_record(before, previous_right)
    # A click may change focus without consuming an edit or losing redo.
    selected = index
end fn

fn exec_anomalous_oculus_desk_card_key(code: i64) -> i64
    let mut dx: i64 = 0
    let mut dy: i64 = 0
    if code == 75 then dx = -10
    else if code == 77 then dx = 10
    else if code == 72 then dy = -10
    else if code == 80 then dy = 10
    else return 0 end if
    if wiring != 0 then return 1 end if
    if holding != 0 then return 1 end if
    if exec_anomalous_oculus_desk_free() == 0 then return 1 end if
    exec_anomalous_oculus_desk_card_commit(selected, exec_anomalous_oculus_card_resize(exec_anomalous_oculus_desk_card_bounds(selected), dx, dy))
    return 1
end fn

fn exec_anomalous_oculus_desk_switch()
    exec_anomalous_oculus_tooltip_clear()
    desk = 1 - desk
    let prev = past
    let next = future
    past = other_past
    future = other_future
    other_past = prev
    other_future = next
    let previous_right = history_right
    history_right = other_history_right
    other_history_right = previous_right
    let current = exec_anomalous_oculus_desk_snapshot()
    other_right_bounds = exec_anomalous_oculus_desk_restore(other_snapshot, other_right_bounds)
    other_snapshot = current
end fn

fn exec_anomalous_oculus_settings_page(page: i64) -> i64
    if page == action_settings then return 1 end if
    if page == action_canvas then return 1 end if
    if page == drawer_settings then return 1 end if
    if page >= action_category_appearance then
        if page <= action_category_display then return 1 end if
    end if
    return 0
end fn

fn exec_anomalous_oculus_inlay_open(next: i64)
    palette_scope = palette_all
    palette_parent = 0
    if next == action_commands then
        if exec_anomalous_oculus_settings_page(surface) == 1 then
            palette_parent = surface
            palette_selection = choice
        end if
    end if
    exec_anomalous_oculus_tooltip_clear()
    if surface == drawer_toggle then exec_anomalous_oculus_drawer_finish() end if
    surface = next
    if next == drawer_toggle then exec_anomalous_oculus_drawer_begin() end if
    if next == drawer_settings then
        choice = exec_anomalous_oculus_drawer_edge()
    else choice = 0 end if
    ripple_age = 0
    confirming = 0
    editing = 0
    conflict = 0
    pressed = 0
    exec_anomalous_oculus_palette_query_clear()
end fn

fn exec_anomalous_oculus_palette_cancel()
    let page = palette_parent
    exec_anomalous_oculus_inlay_open(page)
    if page != 0 then choice = palette_selection end if
end fn

fn exec_anomalous_oculus_palette_control(action: i64)
    if action <= palette_keys then
        if surface != action_commands then
            if exec_anomalous_oculus_settings_page(surface) == 0 then return end if
            if editing != 0 then return end if
            exec_anomalous_oculus_inlay_open(action_commands)
        end if
        palette_scope = action
        choice = 0
    else if surface == action_commands then
        if action == palette_previous then
            if choice >= palette_rows then choice = choice - palette_rows end if
        else if action == palette_next then
            if (choice / palette_rows + 1) * palette_rows < choices then
                choice = choice + palette_rows
                if choice >= choices then choice = choices - 1 end if
            end if
        end if
    end if
end fn

# Binding results point to remap controls, including currently unavailable
# commands. Ordinary results must still be executable on this desk.
fn exec_anomalous_oculus_palette_rank(action: i64) -> i64
    if palette_scope == palette_keys then
        if action < bind_start then return 0 end if
        if action >= bind_start + binding_count then return 0 end if
        return exec_anomalous_oculus_command_rank(exec_anomalous_oculus_shortcut_action(action - bind_start))
    end if
    if action < 1 then return 0 end if
    if action >= drawer_edge_start then
        if action != atoma_status then return 0 end if
    end if
    if palette_scope == palette_settings then
        if exec_anomalous_oculus_palette_settings_action(action) == 0 then return 0 end if
    end if
    if action == action_commands then return 0 end if
    if action == dismiss then return 0 end if
    if action == first_card then return 0 end if
    if action == second_card then return 0 end if
    if layout == 0 then
        if action == action_home then return 0 end if
        if action == action_collapse then return 0 end if
    end if
    if past == 0 then
        if action == history_undo then return 0 end if
    end if
    if future == 0 then
        if action == history_redo then return 0 end if
    end if
    return exec_anomalous_oculus_command_rank(action)
end fn

fn exec_anomalous_oculus_desk_place(kind: i64)
    if selected == 0 then
        if right_kind == kind then right_kind = left_kind end if
        left_kind = kind
    else
        if left_kind == kind then left_kind = right_kind end if
        right_kind = kind
    end if
end fn

fn exec_anomalous_oculus_shortcut_finish(result: i64)
    conflict = result
    if result == 0 then editing = 0 end if
end fn

fn exec_anomalous_oculus_command_invoke(action: i64)
    if confirming != 0 then
        if action == shortcut_confirm then exec_anomalous_oculus_shortcut_reset()
        else if action != shortcut_cancel then return end if
        confirming = 0
        return
    end if
    if action == 0 then return end if
    if action >= shortcut_confirm then
        if surface != action_category_shortcuts then return end if
        if action == shortcut_clear then
            if editing != 0 then exec_anomalous_oculus_shortcut_finish(exec_anomalous_oculus_shortcut_assign(editing - 1, 0, 0)) end if
        else if action >= shortcut_restore_start then
            if action >= shortcut_restore_start + binding_count then return end if
            choice = action - shortcut_restore_start
            editing = 0
            conflict = exec_anomalous_oculus_shortcut_restore(choice)
        end if
        return
    end if
    if action >= palette_all then
        exec_anomalous_oculus_palette_control(action)
        return
    end if
    # Remember the origin before ordinary command dispatch closes it.
    if action == action_commands then
        if surface == action_commands then exec_anomalous_oculus_palette_cancel()
        else exec_anomalous_oculus_inlay_open(action_commands) end if
        return
    end if
    if surface == action_commands then
        if action == dismiss then
            exec_anomalous_oculus_palette_cancel()
            return
        end if
    end if
    if action == atoma_status then
        exec_anomalous_oculus_inlay_open(atoma_status)
        return
    end if
    if action == history_undo then
        if past == 0 then return end if
    else if action == history_redo then
        if future == 0 then return end if
    end if
    if action >= bind_start then
        if action >= bind_start + binding_count then return end if
        if surface == action_commands then exec_anomalous_oculus_inlay_open(action_category_shortcuts) end if
        if surface != action_category_shortcuts then return end if
        editing = action - bind_start + 1
        choice = editing - 1
        conflict = 0
        return
    end if
    if action >= drawer_edge_start then
        if surface != drawer_settings then return end if
        if action > drawer_slide then return end if
        choice = action - drawer_edge_start
        if action == drawer_slide then exec_anomalous_oculus_drawer_motion_toggle()
        else if action < drawer_position then
            let moved = exec_anomalous_oculus_drawer_move(choice, exec_anomalous_oculus_drawer_anchor())
        end if
        return
    end if
    let previous = surface
    exec_anomalous_oculus_inlay_open(0)
    if action == explore_unibar then
        exec_anomalous_oculus_tooltip_explore(action_activity)
        return
    end if
    if action == dismiss then return end if
    if action == previous then return end if
    let before = exec_anomalous_oculus_desk_snapshot()
    if action == history_undo then
        future = before
        history_right = exec_anomalous_oculus_desk_restore(past, history_right)
        past = 0
        return
    else if action == history_redo then
        past = before
        history_right = exec_anomalous_oculus_desk_restore(future, history_right)
        future = 0
        return
    else if action == snap_toggle then snapping = 1 - snapping
    else if action == desktop_layer then wiring = 0
    else if action == wiring_layer then wiring = 1
    else if action == desk_list then exec_anomalous_oculus_inlay_open(desk_list)
    else if action == drawer_toggle then exec_anomalous_oculus_inlay_open(drawer_toggle)
    else if action == drawer_settings then exec_anomalous_oculus_inlay_open(drawer_settings)
    else if action == action_quit then running = 0
    else if action == action_home then
        if layout != 0 then home = 1 - home end if
        wiring = 0
    else if action == workspace_tab then
        if desk != 0 then exec_anomalous_oculus_desk_switch() end if
    else if action == input_tab then
        if desk != 1 then exec_anomalous_oculus_desk_switch() end if
    else if action == action_theme then exec_anomalous_oculus_theme_switch()
    else if action == action_source_plain then
        particles = 0
        ripple_age = 0
    else if action == action_source_field then particles = 1
    else if action == canvas_motion then
        exec_anomalous_oculus_canvas_motion_toggle()
        ripple_age = 0
    else if action == reset_bindings then
        exec_anomalous_oculus_inlay_open(action_category_shortcuts)
        choice = binding_count
        confirming = 1
    else if action >= first_atom then
        if action > second_card then return end if
        if action == first_card then selected = 0
        else if action == second_card then selected = 1
        else
            exec_anomalous_oculus_desk_place(action - first_atom)
            exec_anomalous_oculus_desk_record(before, right_bounds)
        end if
    else if action <= action_next_shape then
        if action != action_next_shape then home = 0 end if
        if action == action_collapse then layout = 0
        else if action == action_across then layout = 1
        else if action == action_down then layout = 2
        else if action == action_stage then layout = 3
        else selected = 1 - selected end if
        if action != action_next_shape then
            wiring = 0
            exec_anomalous_oculus_desk_record(before, right_bounds)
        end if
    else
        exec_anomalous_oculus_inlay_open(action)
    end if
    if previous != action_category_appearance then
        if previous != action_canvas then return end if
    end if
    if action == action_theme then surface = previous
    else if action == action_source_plain then
        surface = previous
        choice = 1
    else if action == action_source_field then
        surface = previous
        choice = 2
    else if action == canvas_motion then
        surface = previous
        choice = 3
    end if
end fn

fn exec_anomalous_oculus_drawer_set_position(anchor: i64)
    let mut next = anchor
    if next < 0 then next = 0 end if
    if next > 1000 then next = 1000 end if
    let moved = exec_anomalous_oculus_drawer_move(exec_anomalous_oculus_drawer_edge(), next)
    choice = drawer_position - drawer_edge_start
end fn

fn exec_anomalous_oculus_drawer_adjust(direction: i64, mods: i64)
    let mut delta: i64 = 250
    if mods == 1 then delta = 1 end if
    exec_anomalous_oculus_drawer_set_position(exec_anomalous_oculus_drawer_anchor() + direction * delta)
end fn

fn exec_anomalous_oculus_drawer_drag()
    if pressed == drawer_position then exec_anomalous_oculus_drawer_set_position((px - 532) * 4)
    else if pressed == drawer_map then
        exec_anomalous_oculus_drawer_place_at(px, py)
        choice = exec_anomalous_oculus_drawer_edge()
    end if
end fn

fn exec_anomalous_oculus_shortcut_lookup(key: i64, mods: i64) -> i64
    if mods == 3 then
        if key == 112 then return action_commands end if
    end if
    return exec_anomalous_oculus_shortcut_resolve(key, mods)
end fn

fn exec_anomalous_oculus_tooltip_key(raw: i64, code: i64, key: i64, mods: i64) -> i64
    if surface != 0 then return 0 end if
    if holding == 0 then
        if raw == 53 then
            if exec_anomalous_oculus_tooltip_keyboard() == 1 then exec_anomalous_oculus_tooltip_clear()
            else exec_anomalous_oculus_command_invoke(explore_unibar) end if
            return 1
        end if
    end if
    if exec_anomalous_oculus_tooltip_keyboard() == 0 then
        let active = exec_anomalous_oculus_tooltip_visible()
        exec_anomalous_oculus_tooltip_clear()
        if code == 1 then return active end if
        return 0
    end if
    # Modifier make codes arrive separately. Keep focus until the actual
    # key and preserve both ways into the command palette.
    if exec_anomalous_oculus_shortcut_lookup(key, mods) == action_commands then exec_anomalous_oculus_command_invoke(action_commands)
    else if mods == 0 then
        if code == 1 then exec_anomalous_oculus_tooltip_clear()
        else if code == 75 then exec_anomalous_oculus_tooltip_cycle(-1)
        else if code == 77 then exec_anomalous_oculus_tooltip_cycle(1)
        else if code == 15 then exec_anomalous_oculus_tooltip_select()
        else if code == 72 then exec_anomalous_oculus_tooltip_select()
        else if code == 80 then exec_anomalous_oculus_tooltip_select()
        else if code == 28 then
            let target = exec_anomalous_oculus_tooltip_target()
            exec_anomalous_oculus_tooltip_clear()
            exec_anomalous_oculus_command_invoke(target)
        end if
    end if
    return 1
end fn

fn exec_anomalous_oculus_palette_run(action: i64)
    if exec_anomalous_oculus_palette_rank(action) != 0 then exec_anomalous_oculus_command_invoke(action) end if
end fn

fn exec_anomalous_oculus_palette_input(raw: i64, code: i64, key: i64, mods: i64)
    if code == 28 then exec_anomalous_oculus_palette_run(chosen)
    else if raw == 53 then
        if exec_anomalous_oculus_palette_key_pending() == 1 then
            exec_anomalous_oculus_palette_query_edit(key)
            choice = 0
        else exec_anomalous_oculus_palette_control(palette_all + (palette_scope - palette_all + 1) % 3) end if
    else if code == 75 then exec_anomalous_oculus_palette_control(palette_previous)
    else if code == 77 then exec_anomalous_oculus_palette_control(palette_next)
    else if code == 15 then
        if choices == 0 then return end if
        choice = (choice + choices + 1 - 2 * (mods & 1)) % choices
    else
        let old = exec_anomalous_oculus_palette_query_size()
        if code == 14 then exec_anomalous_oculus_palette_query_edit(8)
        else if mods <= 1 then exec_anomalous_oculus_palette_query_edit(key) end if
        if old != exec_anomalous_oculus_palette_query_size() then choice = 0 end if
    end if
end fn

fn exec_anomalous_oculus_input_keyboard(raw: i64)
    let code = raw & 127
    let key = exec_anomalous_oculus_input_scan_symbol(raw)
    let mods = (raw >> 8) & 7
    let capture = pressed
    pressed = 0
    if exec_anomalous_oculus_tooltip_key(raw, code, key, mods) == 1 then return end if
    if confirming != 0 then
        # A repeated Enter on the reset row must not confirm a reset.
        if raw == 21 then exec_anomalous_oculus_command_invoke(shortcut_confirm)
        else if code == 1 then exec_anomalous_oculus_command_invoke(shortcut_cancel) end if
        return
    end if
    # Match the whole make for Ctrl+Backspace (512 + 14) and extended
    # Delete (128 + 83). Keypad decimal must leave the binding alone.
    if surface == action_category_shortcuts then
        if raw == 526 then
            if choice < binding_count then exec_anomalous_oculus_command_invoke(shortcut_restore_start + choice) end if
            return
        end if
    end if
    if editing != 0 then
        if code == 1 then
            editing = 0
            conflict = 0
        else if raw == 211 then exec_anomalous_oculus_command_invoke(shortcut_clear)
        else if key >= 47 then exec_anomalous_oculus_shortcut_finish(exec_anomalous_oculus_shortcut_assign(editing - 1, key, mods)) end if
        return
    end if
    if code == 72 then conflict = 0 end if
    if code == 80 then conflict = 0 end if
    if code == 1 then
        if capture != 0 then return end if
        if surface == action_commands then exec_anomalous_oculus_palette_cancel()
        else if surface != 0 then exec_anomalous_oculus_inlay_open(0)
        else if wiring == 1 then wiring = 0
        else if home != 0 then exec_anomalous_oculus_command_invoke(action_home)
        else exec_anomalous_oculus_command_invoke(action_collapse) end if
        return
    end if
    if exec_anomalous_oculus_settings_page(surface) == 1 then
        if raw == 53 then
            if surface == action_category_shortcuts then exec_anomalous_oculus_palette_control(palette_keys)
            else exec_anomalous_oculus_palette_control(palette_settings) end if
            return
        end if
    end if
    if surface == drawer_toggle then
        if code == 15 then
            exec_anomalous_oculus_inlay_open(0)
            exec_anomalous_oculus_desk_switch()
            return
        end if
    end if
    if surface == drawer_settings then
        if code == 75 then
            exec_anomalous_oculus_drawer_adjust(-1, mods)
            return
        end if
        if code == 77 then
            exec_anomalous_oculus_drawer_adjust(1, mods)
            return
        end if
    end if
    if surface != 0 then
        if code == 72 then
            if choices > 0 then choice = (choice + choices - 1) % choices end if
        else if code == 80 then
            if choices > 0 then choice = (choice + 1) % choices end if
        else if surface == action_commands then exec_anomalous_oculus_palette_input(raw, code, key, mods)
        else if code == 28 then exec_anomalous_oculus_command_invoke(chosen)
        else
            let action = exec_anomalous_oculus_shortcut_lookup(key, mods)
            if action != action_quit then exec_anomalous_oculus_command_invoke(action) end if
        end if
        return
    end if
    if mods == 1 then
        if exec_anomalous_oculus_desk_card_key(code) == 1 then return end if
    end if
    if raw == 199 then exec_anomalous_oculus_command_invoke(action_home)
    else if code == 15 then exec_anomalous_oculus_desk_switch()
    else if code == 28 then exec_anomalous_oculus_command_invoke(action_stage)
    else if code == 75 then selected = 0
    else if code == 77 then selected = 1
    else exec_anomalous_oculus_command_invoke(exec_anomalous_oculus_shortcut_lookup(key, mods)) end if
end fn

# Register regions in paint order. A new layer masks all lower hits.
fn exec_anomalous_oculus_input_hit_region(x: i64, y: i64, w: i64, h: i64, action: i64)
    if px < x then return end if
    if py < y then return end if
    if px >= x + w then return end if
    if py >= y + h then return end if
    hovered = action
    # Origins distinguish the same command in the drawer and UNIBAR.
    # The stride also accommodates partially exposed panel coordinates.
    hovered_origin = y * 4096 + x
end fn

# Idle wakes are opportunities to advance one step, not a wall clock.
# A zero budget keeps the service blocked on real input.
fn exec_anomalous_oculus_canvas_wakes() -> i64
    if particles == 0 then return 0 end if
    if surface != 0 then return 0 end if
    if wiring != 0 then return 0 end if
    if holding != 0 then return 0 end if
    return 5 * exec_anomalous_oculus_canvas_motion_enabled()
end fn

# Two parabolic half-cycles give a continuous slope at the wrap point.
# The range is [-16384, 16384]. Subtract the initial offset so enabling
# motion leaves each vertex exactly where it was in the still scene.
fn exec_anomalous_oculus_canvas_wave(phase: i64) -> i64
    let t = phase & 255
    let value = t * (256 - t)
    if (phase & 256) != 0 then return 0 - value end if
    return value
end fn

# Quantize before subtracting so different seeds cross pixel boundaries
# independently, including the steps immediately either side of phase zero.
fn exec_anomalous_oculus_canvas_drift(seed: i64, rate: i64, scale: i64) -> i64
    let now = exec_anomalous_oculus_canvas_wave(seed + rate * canvas_phase) / scale
    return now - exec_anomalous_oculus_canvas_wave(seed) / scale
end fn

# The displacement stays within 32 by 16 pixels. Both coordinates still
# fit the packed plane, including the 64-pixel margin on its left.
fn exec_anomalous_oculus_canvas_vertex(i: i64) -> i64
    let seed = (i * i * 7919 + i * 15731 + 947) % 104729
    let u = (i % 12) * 90 + seed % 87 - 20 + exec_anomalous_oculus_canvas_drift(seed, 2, 1024)
    let v = (i / 12) * 98 + seed / 97 % 93 + 16 + exec_anomalous_oculus_canvas_drift(seed + 128, 3, 2048)
    let dx = px - u
    let dy = py - v
    let distance = (dx * dx + dy * dy) / 380
    let x = u + dx * (3 + holding) / (distance + 9)
    let y = v + dy * (3 + holding) / (distance + 9)
    return y * 2048 + x + 64
end fn

fn exec_anomalous_oculus_canvas_connect(a: i64, b: i64, tone: i64)
    let dx = a % 2048 - b % 2048
    let dy = a / 2048 - b / 2048
    let d = dx * dx + dy * dy
    if d > 19000 then return end if
    exec_anomalous_oculus_draw_stroke(
        a % 2048 - 64, a / 2048, b % 2048 - 64, b / 2048,
        exec_anomalous_oculus_theme_tint(tone, 24 - d / 950))
end fn

# One bounded pulse on the empty canvas. Rotation advances by 1/48 of
# a turn per segment, with a quadratic fade as the pulse expands.
fn exec_anomalous_oculus_canvas_ripple()
    let fade = 20 - ripple_age
    let accent = exec_anomalous_oculus_theme_accent()
    let ink = exec_anomalous_oculus_theme_tint(accent, fade * fade / 5)
    exec_anomalous_oculus_canvas_glow(ripple_x, ripple_y, 96, 96, accent, fade * fade / 4)
    let mut dx = ripple_age * 17 * 1000000
    let mut dy: i64 = 0
    let mut i: i64 = 0
    while i < 48 do
        let nx = (dx * 991445 - dy * 130526) / 1000000
        let ny = (dy * 991445 + dx * 130526) / 1000000
        exec_anomalous_oculus_draw_stroke(
            ripple_x + dx / 1000000, ripple_y + dy / 1000000,
            ripple_x + nx / 1000000, ripple_y + ny / 1000000, ink)
        dx = nx
        dy = ny
        i = i + 1
    end while
end fn

fn exec_anomalous_oculus_canvas_paint()
    exec_anomalous_oculus_draw_layer(0, 33, 1024, 735, 255)
    exec_anomalous_oculus_draw_box(0, 33, 1024, 735, exec_anomalous_oculus_theme_field())
    if particles == 0 then return end if
    let mut cool: i64 = 0x35b6a7
    if exec_anomalous_oculus_theme_light() == 1 then cool = 0x167b78 end if
    let drift = exec_anomalous_oculus_canvas_wave(canvas_phase) / 384
    let lift = exec_anomalous_oculus_canvas_drift(128, 1, 512)
    exec_anomalous_oculus_canvas_glow(921 + drift, 69 - lift, 657, 536, exec_anomalous_oculus_theme_accent(), 42)
    exec_anomalous_oculus_canvas_glow(99 - drift, 691 + lift, 599, 517, cool, 33)
    exec_anomalous_oculus_canvas_glow(px, py, 220, 220, exec_anomalous_oculus_theme_accent(), 17)
    if ripple_age > 0 then exec_anomalous_oculus_canvas_ripple() end if
    let mut i: i64 = 0
    while i < 96 do
        let a = exec_anomalous_oculus_canvas_vertex(i)
        if i % 12 < 11 then
            exec_anomalous_oculus_canvas_connect(
                a, exec_anomalous_oculus_canvas_vertex(i + 1), exec_anomalous_oculus_theme_line_tone())
        end if
        if i < 84 then
            exec_anomalous_oculus_canvas_connect(
                a, exec_anomalous_oculus_canvas_vertex(i + 12), exec_anomalous_oculus_theme_line_tone())
            if i % 12 < 11 then
                exec_anomalous_oculus_canvas_connect(
                    a, exec_anomalous_oculus_canvas_vertex(i + 13), exec_anomalous_oculus_theme_accent())
            end if
            if i % 12 > 0 then
                exec_anomalous_oculus_canvas_connect(a, exec_anomalous_oculus_canvas_vertex(i + 11), cool)
            end if
        end if
        i = i + 1
    end while
    i = 0
    while i < 96 do
        let p = exec_anomalous_oculus_canvas_vertex(i)
        let x = p % 2048 - 64
        let y = p / 2048
        let mut colour = exec_anomalous_oculus_theme_line_tone()
        if i % 4 == 1 then colour = exec_anomalous_oculus_theme_accent()
        else if i % 7 == 0 then colour = cool end if
        if colour != exec_anomalous_oculus_theme_line_tone() then
            let glow = 54 + exec_anomalous_oculus_canvas_drift(i * 83, 5, 1536)
            exec_anomalous_oculus_canvas_glow(x, y, 9, 9, colour, glow)
        end if
        exec_anomalous_oculus_draw_rounded(x - 1, y - 1, 3, 3, 1, colour)
        i = i + 1
    end while
end fn

fn exec_anomalous_oculus_desk_card_paint(index: i64, x: i64, y: i64, w: i64, h: i64)
    let mut kind = left_kind
    if index == 1 then kind = right_kind end if
    exec_anomalous_oculus_input_hit_region(x, y, w, h, first_card + index)
    let mut opacity: i64 = 234
    if pressed == first_card + index then opacity = 191 end if
    exec_anomalous_oculus_draw_layer(x, y, w, h, opacity)
    exec_anomalous_oculus_draw_box(x, y, w, h, exec_anomalous_oculus_theme_field())
    let mut tone = exec_anomalous_oculus_theme_rule()
    if index == selected then tone = exec_anomalous_oculus_theme_accent() end if
    exec_anomalous_oculus_draw_corners(x, y, w, h, tone)
    exec_anomalous_oculus_instrument_header(x, y, kind)
    if kind == 0 then exec_anomalous_oculus_instrument_geometry(x, y, w, h)
    else if kind == 1 then exec_anomalous_oculus_instrument_session(x, y, w, h, events)
    else if kind == 2 then exec_anomalous_oculus_instrument_pointer(x, y, w, h, px, py)
    else if kind == 3 then exec_anomalous_oculus_instrument_keyboard(x, y, w, h, last_code) end if
end fn

# The guest exposes the routes it really consumes. Selecting a route
# focuses its destination on the desk. No new connection is authorized.
fn exec_anomalous_oculus_wiring_route(index: i64, kind: i64)
    let y = 245 + index * 162
    let mut colour = exec_anomalous_oculus_theme_dim()
    if index == selected then colour = exec_anomalous_oculus_theme_accent() end if
    exec_anomalous_oculus_draw_layer(139, y - 1, 747, 104, 255)
    exec_anomalous_oculus_input_hit_region(140, y, 744, 102, first_card + index)
    exec_anomalous_oculus_draw_box(140, y, 230, 102, exec_anomalous_oculus_theme_field())
    exec_anomalous_oculus_draw_box(654, y, 230, 102, exec_anomalous_oculus_theme_field())
    exec_anomalous_oculus_draw_corners(140, y, 230, 102, exec_anomalous_oculus_theme_rule())
    exec_anomalous_oculus_draw_corners(654, y, 230, 102, colour)
    let mut source = "Surface bounds"
    let mut shape = "REGION"
    if kind == 1 then
        source = "Input events"
        shape = "COUNT"
    else if kind == 2 then
        source = "Pointer position"
        shape = "POINT"
    else if kind == 3 then
        source = "Keyboard make"
        shape = "KEY"
    end if
    exec_anomalous_oculus_text_label(163, y + 30, 16, exec_anomalous_oculus_theme_ink(), source)
    if kind == 0 then
        exec_anomalous_oculus_text_label(163, y + 61, 12, exec_anomalous_oculus_theme_dim(), "1024 x 768")
    else if kind == 1 then exec_anomalous_oculus_text_number(
        163, y + 61, 12, exec_anomalous_oculus_theme_dim(), events)
    else if kind == 2 then
        exec_anomalous_oculus_text_number(163, y + 61, 12, exec_anomalous_oculus_theme_dim(), px)
        exec_anomalous_oculus_text_number(215, y + 61, 12, exec_anomalous_oculus_theme_dim(), py)
    else exec_anomalous_oculus_text_number(163, y + 61, 12, exec_anomalous_oculus_theme_dim(), last_code & 127) end if
    exec_anomalous_oculus_text_centred(512, y + 29, 11, exec_anomalous_oculus_theme_dim(), shape)
    exec_anomalous_oculus_draw_stroke(370, y + 51, 654, y + 51, colour)
    exec_anomalous_oculus_draw_stroke(644, y + 45, 651, y + 51, colour)
    exec_anomalous_oculus_draw_stroke(644, y + 57, 651, y + 51, colour)
    exec_anomalous_oculus_draw_rounded(366, y + 47, 9, 9, 4, colour)
    exec_anomalous_oculus_draw_rounded(650, y + 47, 9, 9, 4, colour)
    exec_anomalous_oculus_text_label(
        678, y + 30, 16, exec_anomalous_oculus_theme_ink(),
        exec_anomalous_oculus_command_title(first_atom + kind))
    exec_anomalous_oculus_text_label(
        678, y + 61, 12, exec_anomalous_oculus_theme_dim(),
        exec_anomalous_oculus_command_title(workspace_tab + desk))
end fn

fn exec_anomalous_oculus_desk_card_free_paint(index: i64)
    let box = exec_anomalous_oculus_desk_card_preview(index)
    let x = exec_anomalous_oculus_card_x(box)
    let y = exec_anomalous_oculus_card_y(box)
    let w = exec_anomalous_oculus_card_width(box)
    let h = exec_anomalous_oculus_card_height(box)
    exec_anomalous_oculus_desk_card_paint(index, x, y, w, h)
    if surface != 0 then return end if
    let right = x + w
    let bottom = y + h
    let grip = first_grip + index
    exec_anomalous_oculus_input_hit_region(right - card_grip, bottom - card_grip, card_grip, card_grip, grip)
    let mut ink = exec_anomalous_oculus_theme_dim()
    if hovered == grip then ink = exec_anomalous_oculus_theme_accent() end if
    if pressed == grip then
        ink = exec_anomalous_oculus_theme_accent()
        # Size readout stays opposite the grip, even at the minimum size.
        exec_anomalous_oculus_text_number(right - 82, y + 19, 11, exec_anomalous_oculus_theme_ink(), w)
        exec_anomalous_oculus_text_label(right - 53, y + 19, 11, exec_anomalous_oculus_theme_dim(), "x")
        exec_anomalous_oculus_text_number(right - 40, y + 19, 11, exec_anomalous_oculus_theme_ink(), h)
    end if
    exec_anomalous_oculus_draw_stroke(right - 18, bottom - 7, right - 7, bottom - 18, ink)
    exec_anomalous_oculus_draw_stroke(right - 12, bottom - 7, right - 7, bottom - 12, ink)
end fn

fn exec_anomalous_oculus_desk_paint()
    if wiring == 1 then
        exec_anomalous_oculus_text_tracked(140, 173, 24, exec_anomalous_oculus_theme_ink(), "WIRING", 150)
        exec_anomalous_oculus_text_label(
            140, 207, 12, exec_anomalous_oculus_theme_dim(), "Live input routes for this desk")
        exec_anomalous_oculus_wiring_route(0, left_kind)
        exec_anomalous_oculus_wiring_route(1, right_kind)
        return
    end if
    if exec_anomalous_oculus_desk_free() == 1 then
        let mut front = exec_anomalous_oculus_desk_card_capture()
        if front < 0 then front = selected end if
        exec_anomalous_oculus_desk_card_free_paint(1 - front)
        exec_anomalous_oculus_desk_card_free_paint(front)
        return
    end if
    if layout == 3 then
        exec_anomalous_oculus_desk_card_paint(selected, 46, 94, 932, 604)
        return
    end if
    let mut i: i64 = 0
    while i < 2 do
        if layout == 1 then
            let l = stage_edge(0, 1024, 2, i)
            let r = stage_edge(0, 1024, 2, i + 1)
            exec_anomalous_oculus_desk_card_paint(i, l + 16, 74, r - l - 32, 636)
        else if layout == 2 then
            let t = stage_edge(64, 648, 2, i)
            let b = stage_edge(64, 648, 2, i + 1)
            exec_anomalous_oculus_desk_card_paint(i, 46, t + 10, 932, b - t - 20)
        end if
        i = i + 1
    end while
end fn

fn exec_anomalous_oculus_shortcut_prefix(mods: i64) -> text
    if mods == 1 then return "Shift +" end if
    if mods == 2 then return "Ctrl +" end if
    if mods == 3 then return "Ctrl+Shift+" end if
    if mods == 4 then return "Alt +" end if
    if mods == 5 then return "Alt+Shift+" end if
    return ""
end fn

fn exec_anomalous_oculus_shortcut_chord(symbol: i64, mods: i64, right: i64, y: i64)
    if mods != 0 then
        let prefix = exec_anomalous_oculus_shortcut_prefix(mods)
        exec_anomalous_oculus_text_label(right - 24 - exec_anomalous_oculus_text_measure(prefix, 11, 0), y, 11, exec_anomalous_oculus_theme_dim(), prefix)
    end if
    let mut code = symbol
    if code >= 97 then code = code - 32 end if
    exec_anomalous_oculus_draw_border(right - 18, y - 5, 18, 18, exec_anomalous_oculus_theme_rule())
    exec_anomalous_oculus_text_letter(right - 9 - exec_anomalous_oculus_text_advance(code, 11) / 128, y, 11, exec_anomalous_oculus_theme_ink(), code)
end fn

fn exec_anomalous_oculus_shortcut_keycap(action: i64, right: i64, y: i64)
    if action == explore_unibar then
        exec_anomalous_oculus_draw_border(right - 18, y - 5, 18, 18, exec_anomalous_oculus_theme_rule())
        exec_anomalous_oculus_text_label(right - 11, y, 11, exec_anomalous_oculus_theme_ink(), "/")
        return
    end if
    let i = exec_anomalous_oculus_shortcut_index(action)
    if i < 0 then return end if
    let symbol = exec_anomalous_oculus_shortcut_key(i)
    if symbol != 0 then exec_anomalous_oculus_shortcut_chord(symbol, exec_anomalous_oculus_shortcut_mods(i), right, y)
    else if surface == action_category_shortcuts then exec_anomalous_oculus_text_label(right - 49, y, 11, exec_anomalous_oculus_theme_dim(), "Unbound")
    else if palette_scope == palette_keys then exec_anomalous_oculus_text_label(right - 49, y, 11, exec_anomalous_oculus_theme_dim(), "Unbound") end if
end fn

fn exec_anomalous_oculus_shortcut_undo_glyph(x: i64, y: i64, c: i64)
    exec_anomalous_oculus_draw_stroke(x - 5, y - 2, x + 2, y - 2, c)
    exec_anomalous_oculus_draw_stroke(x - 2, y - 5, x - 5, y - 2, c)
    exec_anomalous_oculus_draw_stroke(x - 2, y + 1, x - 5, y - 2, c)
    exec_anomalous_oculus_draw_stroke(x + 2, y - 2, x + 4, y, c)
    exec_anomalous_oculus_draw_stroke(x + 4, y, x + 4, y + 2, c)
    exec_anomalous_oculus_draw_stroke(x + 4, y + 2, x + 2, y + 4, c)
    exec_anomalous_oculus_draw_stroke(x + 2, y + 4, x - 2, y + 4, c)
end fn

fn exec_anomalous_oculus_unibar_key(x: i64, y: i64, w: i64, h: i64, action: i64)
    exec_anomalous_oculus_input_hit_region(x, y, w, h, action)
    exec_anomalous_oculus_tooltip_bar_key(action, x, w)
end fn

fn exec_anomalous_oculus_unibar_tool(x: i64, action: i64)
    let mut active: i64 = 0
    let mut enabled: i64 = 1
    if surface == action then active = 1 end if
    if action == history_undo then
        if past == 0 then enabled = 0 end if
    else if action == history_redo then
        if future == 0 then enabled = 0 end if
    else if action == snap_toggle then active = snapping
    else if action == action_home then
        active = home
        if layout == 0 then enabled = 0 end if
    else if action == action_stage then
        if exec_anomalous_oculus_desk_free() == 0 then
            if layout == 3 then active = 1 end if
        end if
    else if action == action_across then
        if layout == 1 then active = 1 - home end if
    else if action == action_down then
        if layout == 2 then active = 1 - home end if
    end if
    let mut c = exec_anomalous_oculus_theme_dim()
    if enabled == 1 then exec_anomalous_oculus_unibar_key(x - 12, 4, 24, 24, action) end if
    if py < 33 then
        if hovered == action then
            exec_anomalous_oculus_draw_box(
                x - 12, 4, 24, 24,
                exec_anomalous_oculus_theme_tint(exec_anomalous_oculus_theme_line_tone(), 16))
            c = exec_anomalous_oculus_theme_ink()
        end if
    end if
    if enabled == 0 then c = exec_anomalous_oculus_theme_tint(exec_anomalous_oculus_theme_dim(), 25) end if
    if active == 1 then
        c = exec_anomalous_oculus_theme_accent()
        exec_anomalous_oculus_draw_box(x - 12, 4, 24, 24, exec_anomalous_oculus_theme_tint(c, 10))
    end if
    if action == action_home then
        exec_anomalous_oculus_draw_border(x - 6, 11, 5, 5, c)
        exec_anomalous_oculus_draw_border(x + 1, 11, 5, 5, c)
        exec_anomalous_oculus_draw_border(x - 6, 17, 5, 5, c)
        exec_anomalous_oculus_draw_border(x + 1, 17, 5, 5, c)
    else if action == history_undo then exec_anomalous_oculus_shortcut_undo_glyph(x, 16, c)
    else if action == history_redo then
        exec_anomalous_oculus_draw_stroke(x + 5, 14, x - 2, 14, c)
        exec_anomalous_oculus_draw_stroke(x + 2, 11, x + 5, 14, c)
        exec_anomalous_oculus_draw_stroke(x + 2, 17, x + 5, 14, c)
        exec_anomalous_oculus_draw_stroke(x - 2, 14, x - 4, 16, c)
        exec_anomalous_oculus_draw_stroke(x - 4, 16, x - 4, 18, c)
        exec_anomalous_oculus_draw_stroke(x - 4, 18, x - 2, 20, c)
        exec_anomalous_oculus_draw_stroke(x - 2, 20, x + 2, 20, c)
    else if action == snap_toggle then
        exec_anomalous_oculus_draw_border(x - 6, 13, 5, 7, c)
        exec_anomalous_oculus_draw_border(x + 1, 13, 5, 7, c)
        exec_anomalous_oculus_draw_box(x - 1, 16, 2, 1, c)
    else if action == action_across then
        exec_anomalous_oculus_draw_border(x - 6, 11, 12, 10, c)
        exec_anomalous_oculus_draw_box(x, 11, 1, 10, c)
    else if action == action_down then
        exec_anomalous_oculus_draw_border(x - 6, 11, 12, 10, c)
        exec_anomalous_oculus_draw_box(x - 6, 16, 12, 1, c)
    else if action == action_stage then
        exec_anomalous_oculus_draw_border(x - 6, 11, 12, 10, c)
        exec_anomalous_oculus_draw_box(x - 3, 14, 6, 4, c)
    else if action == action_collapse then
        exec_anomalous_oculus_draw_border(x - 6, 11, 12, 10, c)
        exec_anomalous_oculus_draw_stroke(x - 2, 14, x + 2, 18, c)
        exec_anomalous_oculus_draw_stroke(x + 2, 14, x - 2, 18, c)
    else exec_anomalous_oculus_system_glyph(x, 16, action, c)
    end if
end fn

# Keep each system action recognizable across the bar and the drawer.
fn exec_anomalous_oculus_system_glyph(x: i64, y: i64, action: i64, c: i64)
    if action == action_shapes then
        exec_anomalous_oculus_draw_border(x - 6, y - 5, 8, 8, c)
        exec_anomalous_oculus_draw_rounded(x - 1, y - 1, 8, 8, 4, c)
        exec_anomalous_oculus_draw_rounded(x, y, 6, 6, 3, exec_anomalous_oculus_theme_field())
    else if action == action_category_shortcuts then
        exec_anomalous_oculus_draw_border(x - 7, y - 5, 15, 11, c)
        exec_anomalous_oculus_draw_box(x - 4, y - 2, 2, 2, c)
        exec_anomalous_oculus_draw_box(x - 1, y - 2, 2, 2, c)
        exec_anomalous_oculus_draw_box(x + 2, y - 2, 2, 2, c)
        exec_anomalous_oculus_draw_box(x - 4, y + 2, 9, 1, c)
    else if action == action_activity then
        exec_anomalous_oculus_draw_stroke(x - 6, y, x - 3, y, c)
        exec_anomalous_oculus_draw_stroke(x - 3, y, x - 1, y - 6, c)
        exec_anomalous_oculus_draw_stroke(x - 1, y - 6, x + 2, y + 5, c)
        exec_anomalous_oculus_draw_stroke(x + 2, y + 5, x + 4, y - 1, c)
        exec_anomalous_oculus_draw_stroke(x + 4, y - 1, x + 6, y - 1, c)
    else if action == desk_list then
        exec_anomalous_oculus_draw_border(x - 6, y - 5, 5, 5, c)
        exec_anomalous_oculus_draw_border(x + 1, y - 5, 5, 5, c)
        exec_anomalous_oculus_draw_border(x - 6, y + 1, 5, 5, c)
        exec_anomalous_oculus_draw_box(x + 1, y + 1, 5, 5, c)
    else if action == action_commands then
        exec_anomalous_oculus_draw_stroke(x - 5, y - 3, x - 2, y, c)
        exec_anomalous_oculus_draw_stroke(x - 2, y, x - 5, y + 3, c)
        exec_anomalous_oculus_draw_box(x, y + 3, 5, 1, c)
    else if action == action_reactor then
        exec_anomalous_oculus_draw_stroke(x - 6, y + 2, x - 3, y - 2, c)
        exec_anomalous_oculus_draw_stroke(x - 3, y - 2, x + 3, y - 4, c)
        exec_anomalous_oculus_draw_stroke(x + 3, y - 4, x + 5, y - 3, c)
        exec_anomalous_oculus_draw_stroke(x + 5, y - 3, x + 5, y - 1, c)
        exec_anomalous_oculus_draw_stroke(x + 5, y - 1, x + 2, y + 2, c)
        exec_anomalous_oculus_draw_stroke(x + 2, y + 2, x - 4, y + 4, c)
        exec_anomalous_oculus_draw_stroke(x - 4, y + 4, x - 6, y + 2, c)
        exec_anomalous_oculus_draw_box(x - 1, y - 1, 2, 2, c)
    else if action == action_settings then
        exec_anomalous_oculus_draw_rounded(x - 3, y - 3, 6, 6, 3, c)
        exec_anomalous_oculus_draw_rounded(x - 2, y - 2, 4, 4, 2, exec_anomalous_oculus_theme_field())
        exec_anomalous_oculus_draw_box(x - 1, y - 6, 2, 1, c)
        exec_anomalous_oculus_draw_box(x - 1, y + 5, 2, 1, c)
        exec_anomalous_oculus_draw_box(x - 6, y - 1, 1, 2, c)
        exec_anomalous_oculus_draw_box(x + 5, y - 1, 1, 2, c)
        exec_anomalous_oculus_draw_stroke(x - 4, y - 4, x - 3, y - 5, c)
        exec_anomalous_oculus_draw_stroke(x + 4, y - 4, x + 3, y - 5, c)
        exec_anomalous_oculus_draw_stroke(x - 4, y + 3, x - 3, y + 4, c)
        exec_anomalous_oculus_draw_stroke(x + 4, y + 3, x + 3, y + 4, c)
    else if action == drawer_toggle then
        exec_anomalous_oculus_draw_border(x - 6, y - 5, 12, 10, c)
        exec_anomalous_oculus_draw_box(x - 5, y, 3, 1, c)
        exec_anomalous_oculus_draw_box(x + 2, y, 3, 1, c)
        exec_anomalous_oculus_draw_stroke(x - 2, y, x - 1, y + 2, c)
        exec_anomalous_oculus_draw_stroke(x + 2, y, x + 1, y + 2, c)
        exec_anomalous_oculus_draw_box(x - 1, y + 2, 3, 1, c)
    else if action == action_theme then
        exec_anomalous_oculus_draw_rounded(x - 6, y - 6, 12, 12, 6, c)
        exec_anomalous_oculus_draw_rounded(x - 5, y - 5, 10, 10, 5, exec_anomalous_oculus_theme_field())
        exec_anomalous_oculus_draw_box(x, y - 5, 2, 10, c)
        exec_anomalous_oculus_draw_box(x + 2, y - 4, 2, 8, c)
        exec_anomalous_oculus_draw_box(x + 4, y - 2, 1, 4, c)
    else if action == action_canvas then
        exec_anomalous_oculus_draw_border(x - 7, y - 5, 14, 11, c)
        exec_anomalous_oculus_draw_stroke(x - 6, y + 4, x - 2, y, c)
        exec_anomalous_oculus_draw_stroke(x - 2, y, x, y + 2, c)
        exec_anomalous_oculus_draw_stroke(x, y + 2, x + 3, y - 1, c)
        exec_anomalous_oculus_draw_stroke(x + 3, y - 1, x + 6, y + 2, c)
        exec_anomalous_oculus_draw_box(x - 4, y - 3, 2, 2, c)
    end if
end fn

fn exec_anomalous_oculus_desk_owner_kind() -> i64
    if selected == 1 then return right_kind end if
    return left_kind
end fn

fn exec_anomalous_oculus_tooltip_detail(x: i64, y: i64, action: i64)
    let dim = exec_anomalous_oculus_theme_dim()
    if action == action_settings then
        let mut theme = "Dark"
        if exec_anomalous_oculus_theme_light() == 1 then theme = "Light" end if
        exec_anomalous_oculus_text_label(x, y, 11, dim, theme)
        let mut mode = "Plain background"
        if particles == 1 then mode = "Particle field" end if
        exec_anomalous_oculus_text_label(x + 46, y, 11, dim, "/")
        exec_anomalous_oculus_text_label(x + 65, y, 11, dim, mode)
    else if action == desktop_layer then
        let mut state = "Plain background"
        if particles == 1 then
            state = "Particle field    /    Paused"
            if exec_anomalous_oculus_canvas_motion_enabled() == 1 then state = "Particle field    /    Motion on" end if
        end if
        exec_anomalous_oculus_text_label(x, y, 11, dim, state)
    else if action == action_activity then
        exec_anomalous_oculus_text_label(x, y, 11, dim, "Input events")
        exec_anomalous_oculus_text_number(x + 83, y, 11, dim, events)
    else if action == drawer_toggle then
        let mut edge = "Top"
        if exec_anomalous_oculus_drawer_edge() == drawer_left then edge = "Left" end if
        if exec_anomalous_oculus_drawer_edge() == drawer_right then edge = "Right" end if
        exec_anomalous_oculus_text_label(x, y, 11, dim, edge)
        exec_anomalous_oculus_text_label(x + 48, y, 11, dim, "/    Folded into UNIBAR")
    else if action == action_commands then
        exec_anomalous_oculus_text_label(x, y, 11, dim, "Find actions, desks and shortcuts")
    else if action == wiring_layer then
        exec_anomalous_oculus_text_label(x, y, 11, dim, "Live input routes    /    Read only")
    else if action == action_reactor then
        exec_anomalous_oculus_text_label(x, y, 11, dim, "4 instruments    /    2 desks")
    else if action == action_shapes then
        exec_anomalous_oculus_text_label(x, y, 11, dim, exec_anomalous_oculus_command_title(workspace_tab + desk))
        exec_anomalous_oculus_text_label(x + 84, y, 11, dim, "/")
        exec_anomalous_oculus_text_label(x + 104, y, 11, dim, exec_anomalous_oculus_command_title(first_atom + exec_anomalous_oculus_desk_owner_kind()))
    else if action == desk_list then
        exec_anomalous_oculus_text_label(x, y, 11, dim, "Active desk")
        exec_anomalous_oculus_text_label(x + 78, y, 11, dim, exec_anomalous_oculus_command_title(workspace_tab + desk))
    else
        let mut a = left_kind
        let mut b = right_kind
        if action != workspace_tab + desk then
            a = (other_snapshot >> 40) & 3
            b = (other_snapshot >> 42) & 3
        end if
        exec_anomalous_oculus_text_label(x, y, 11, dim, exec_anomalous_oculus_command_title(first_atom + a))
        exec_anomalous_oculus_text_label(x + 82, y, 11, dim, "/")
        exec_anomalous_oculus_text_label(x + 102, y, 11, dim, exec_anomalous_oculus_command_title(first_atom + b))
    end if
end fn

fn exec_anomalous_oculus_tooltip_paint()
    let action = exec_anomalous_oculus_tooltip_source()
    let option = exec_anomalous_oculus_tooltip_related(action)
    let x = exec_anomalous_oculus_tooltip_left()
    let y = tooltip_top
    let w = tooltip_width
    let h = exec_anomalous_oculus_tooltip_height()
    let ink = exec_anomalous_oculus_theme_ink()
    let accent = exec_anomalous_oculus_theme_accent()
    let dim = exec_anomalous_oculus_theme_dim()
    let field = exec_anomalous_oculus_theme_field()
    let centre = exec_anomalous_oculus_tooltip_anchor()
    exec_anomalous_oculus_draw_layer(0, y, 1024, 735, 62)
    exec_anomalous_oculus_draw_box(x - 3, y, w + 6, h + 4, 0)
    exec_anomalous_oculus_draw_layer(x, y, w, h, 255)
    exec_anomalous_oculus_draw_box(x, y, w, h, field)
    exec_anomalous_oculus_draw_border(x, y, w, h, exec_anomalous_oculus_theme_rule())
    exec_anomalous_oculus_draw_corners(x, y, w, h, dim)
    exec_anomalous_oculus_draw_box(centre - 9, y, 18, 2, accent)
    exec_anomalous_oculus_input_hit_region(x, y, w, h, 0)
    if exec_anomalous_oculus_tooltip_keyboard() == 1 then
        if exec_anomalous_oculus_tooltip_target() == action then
            exec_anomalous_oculus_draw_box(x, y + 9, 2, 20, accent)
        end if
    end if
    let top = y + 13 + exec_anomalous_oculus_tooltip_lift()
    exec_anomalous_oculus_text_label(x + 15, top, 13, ink, exec_anomalous_oculus_command_title(action))
    exec_anomalous_oculus_shortcut_keycap(action, x + w - 15, top + 1)
    if option == 0 then return end if
    exec_anomalous_oculus_tooltip_detail(x + 15, y + 38, action)
    let row = tooltip_option_y
    exec_anomalous_oculus_input_hit_region(x, row, w, tooltip_option_height, option)
    let mut focus = exec_anomalous_oculus_tooltip_target()
    if exec_anomalous_oculus_tooltip_keyboard() == 0 then
        if hovered == option then focus = option end if
    end if
    let mut tone = ink
    if focus == option then
        tone = accent
        exec_anomalous_oculus_draw_box(x + 1, row, w - 2, tooltip_option_height - 1, exec_anomalous_oculus_theme_tint(accent, 10))
        exec_anomalous_oculus_draw_box(x, row, 2, tooltip_option_height, accent)
    end if
    exec_anomalous_oculus_draw_box(x + 15, row, w - 30, 1, exec_anomalous_oculus_theme_rule())
    let mut icon = option
    if option == drawer_settings then icon = action_settings end if
    exec_anomalous_oculus_system_glyph(x + 22, row + 18, icon, tone)
    exec_anomalous_oculus_text_label(x + 42, row + 12, 12, ink, exec_anomalous_oculus_command_title(option))
    exec_anomalous_oculus_shortcut_keycap(option, x + w - 15, row + 13)
end fn

fn exec_anomalous_oculus_unibar_paint()
    exec_anomalous_oculus_tooltip_bar_begin()
    exec_anomalous_oculus_draw_layer(0, 0, 1024, 33, 255)
    exec_anomalous_oculus_input_hit_region(0, 0, 1024, 33, 0)
    exec_anomalous_oculus_draw_box(0, 0, 1024, 33, exec_anomalous_oculus_theme_field())
    exec_anomalous_oculus_draw_box(
        0, 32, 1024, 1, exec_anomalous_oculus_theme_tint(exec_anomalous_oculus_theme_line_tone(), 20))
    exec_anomalous_oculus_unibar_key(0, 0, 88, 33, action_shapes)
    let mut colour = exec_anomalous_oculus_theme_dim()
    if py < 33 then
        if hovered == action_shapes then colour = exec_anomalous_oculus_theme_ink() end if
    end if
    exec_anomalous_oculus_text_tracked(
        8, 12, 11, colour, exec_anomalous_oculus_instrument_name(exec_anomalous_oculus_desk_owner_kind()),
        113)
    exec_anomalous_oculus_unibar_tool(102, action_home)
    exec_anomalous_oculus_draw_box(120, 8, 1, 16, exec_anomalous_oculus_theme_rule())
    exec_anomalous_oculus_unibar_tool(139, history_undo)
    exec_anomalous_oculus_unibar_tool(165, history_redo)
    exec_anomalous_oculus_draw_box(183, 8, 1, 16, exec_anomalous_oculus_theme_rule())
    exec_anomalous_oculus_unibar_tool(202, snap_toggle)
    exec_anomalous_oculus_draw_box(220, 8, 1, 16, exec_anomalous_oculus_theme_rule())
    exec_anomalous_oculus_unibar_tool(239, action_across)
    exec_anomalous_oculus_unibar_tool(265, action_down)
    exec_anomalous_oculus_unibar_tool(291, action_collapse)
    exec_anomalous_oculus_unibar_tool(317, action_stage)
    let mut i: i64 = 0
    while i < 2 do
        let left = 420 + i * 92
        exec_anomalous_oculus_unibar_key(left, 0, 92, 33, workspace_tab + i)
        let mut tone = exec_anomalous_oculus_theme_dim()
        if i == desk then
            tone = exec_anomalous_oculus_theme_ink()
            exec_anomalous_oculus_draw_box(left + 4, 31, 84, 2, exec_anomalous_oculus_theme_accent())
        end if
        if py < 33 then
            if hovered == workspace_tab + i then tone = exec_anomalous_oculus_theme_accent() end if
        end if
        exec_anomalous_oculus_text_centred(
            left + 46, 11, 13, tone, exec_anomalous_oculus_command_title(workspace_tab + i))
        i = i + 1
    end while
    let offset = 26 * exec_anomalous_oculus_drawer_folded()
    exec_anomalous_oculus_unibar_key(770 - offset, 4, 59, 24, desktop_layer)
    exec_anomalous_oculus_unibar_key(830 - offset, 4, 52, 24, wiring_layer)
    let mut desktop = exec_anomalous_oculus_theme_dim()
    let mut routes = exec_anomalous_oculus_theme_dim()
    if wiring == 0 then
        desktop = exec_anomalous_oculus_theme_accent()
        exec_anomalous_oculus_draw_border(
            770 - offset, 7, 59, 19, exec_anomalous_oculus_theme_tint(exec_anomalous_oculus_theme_accent(), 50))
    else
        routes = exec_anomalous_oculus_theme_accent()
        exec_anomalous_oculus_draw_border(
            830 - offset, 7, 52, 19, exec_anomalous_oculus_theme_tint(exec_anomalous_oculus_theme_accent(), 50))
    end if
    exec_anomalous_oculus_text_tracked(776 - offset, 13, 10, desktop, "DESKTOP", 32)
    exec_anomalous_oculus_text_tracked(836 - offset, 13, 10, routes, "WIRING", 32)
    if offset != 0 then exec_anomalous_oculus_unibar_tool(drawer_slot, drawer_toggle) end if
    exec_anomalous_oculus_unibar_tool(900, action_activity)
    exec_anomalous_oculus_unibar_tool(926, desk_list)
    exec_anomalous_oculus_unibar_tool(952, action_commands)
    exec_anomalous_oculus_unibar_tool(978, action_reactor)
    exec_anomalous_oculus_unibar_tool(1004, action_settings)
    exec_anomalous_oculus_tooltip_bar_end()
    if pointer_moved == 1 then
        pointer_moved = 0
        if surface == 0 then
            if holding == 0 then
                let mut action: i64 = 0
                if py < tooltip_top then action = hovered end if
                exec_anomalous_oculus_tooltip_point(action, px, py)
            end if
        end if
    end if
    if exec_anomalous_oculus_tooltip_visible() == 1 then exec_anomalous_oculus_tooltip_paint() end if
end fn

# Expose exactly one trigger. A folded drawer gets the UNIBAR tool instead.
fn exec_anomalous_oculus_drawer_handle()
    if exec_anomalous_oculus_drawer_folded() == 1 then return end if
    let x = exec_anomalous_oculus_drawer_handle_x()
    let y = exec_anomalous_oculus_drawer_handle_y()
    exec_anomalous_oculus_draw_layer(0, 33, 1024, 735, 255)
    exec_anomalous_oculus_input_hit_region(x - 14, y - 14, 28, 28, drawer_toggle)
    let mut tone = exec_anomalous_oculus_theme_dim()
    if hovered == drawer_toggle then tone = exec_anomalous_oculus_theme_accent() end if
    if exec_anomalous_oculus_drawer_edge() == drawer_bottom then
        exec_anomalous_oculus_draw_rounded(x - 14, 760, 28, 4, 2, tone)
    else
        let mut left: i64 = 4
        if exec_anomalous_oculus_drawer_edge() == drawer_right then left = 1016 end if
        exec_anomalous_oculus_draw_rounded(left, y - 14, 4, 28, 2, tone)
    end if
    if hovered != drawer_toggle then return end if
    let mut width: i64 = 120
    if exec_anomalous_oculus_shortcut_modifiers(drawer_toggle) != 0 then width = 172 end if
    let mut hint_x = x - width / 2
    if hint_x < 24 then hint_x = 24 end if
    if hint_x > 1000 - width then hint_x = 1000 - width end if
    let mut hint_y = y - 17
    if hint_y > 704 then hint_y = 704 end if
    exec_anomalous_oculus_draw_box(hint_x, hint_y, width, 34, exec_anomalous_oculus_theme_field())
    exec_anomalous_oculus_draw_border(hint_x, hint_y, width, 34, exec_anomalous_oculus_theme_rule())
    exec_anomalous_oculus_text_label(hint_x + 12, hint_y + 12, 12, exec_anomalous_oculus_theme_ink(), "Drawer")
    exec_anomalous_oculus_shortcut_keycap(drawer_toggle, hint_x + width - 12, hint_y + 13)
end fn

fn exec_anomalous_oculus_drawer_item(x: i64, y: i64, action: i64)
    let index = choices
    choices = choices + 1
    if index == choice then chosen = action end if
    exec_anomalous_oculus_input_hit_region(x, y, 264, 35, action)
    let mut tone = exec_anomalous_oculus_theme_dim()
    if hovered == action then
        exec_anomalous_oculus_draw_box(x, y, 264, 35, exec_anomalous_oculus_theme_tint(exec_anomalous_oculus_theme_line_tone(), 10))
        tone = exec_anomalous_oculus_theme_ink()
    end if
    if index == choice then
        exec_anomalous_oculus_draw_box(x, y, 264, 35, exec_anomalous_oculus_theme_tint(exec_anomalous_oculus_theme_line_tone(), 16))
        exec_anomalous_oculus_draw_box(x, y, 2, 35, exec_anomalous_oculus_theme_accent())
        tone = exec_anomalous_oculus_theme_accent()
    end if
    let mut icon = action
    if action == drawer_settings then icon = action_settings end if
    exec_anomalous_oculus_system_glyph(x + 20, y + 17, icon, tone)
    exec_anomalous_oculus_text_label(x + 41, y + 12, 13, exec_anomalous_oculus_theme_ink(), exec_anomalous_oculus_command_title(action))
    exec_anomalous_oculus_shortcut_keycap(action, x + 250, y + 13)
end fn

fn exec_anomalous_oculus_drawer_paint()
    let x = exec_anomalous_oculus_drawer_x()
    let y = exec_anomalous_oculus_drawer_y()
    let dim = exec_anomalous_oculus_theme_dim()
    exec_anomalous_oculus_draw_layer(0, 33, 1024, 735, 62)
    exec_anomalous_oculus_draw_box(x - 4, y - 2, drawer_width + 8, drawer_height + 8, 0)
    exec_anomalous_oculus_draw_layer(x, y, drawer_width, drawer_height, 249)
    exec_anomalous_oculus_draw_box(x, y, drawer_width, drawer_height, exec_anomalous_oculus_theme_field())
    exec_anomalous_oculus_draw_border(x, y, drawer_width, drawer_height, exec_anomalous_oculus_theme_rule())
    exec_anomalous_oculus_draw_corners(x, y, drawer_width, drawer_height, exec_anomalous_oculus_theme_accent())
    exec_anomalous_oculus_input_hit_region(x, y, drawer_width, drawer_height, 0)
    exec_anomalous_oculus_text_tracked(x + 24, y + 20, 11, exec_anomalous_oculus_theme_ink(), "DRAWER", 108)
    exec_anomalous_oculus_text_label(x + 100, y + 20, 11, dim, exec_anomalous_oculus_command_title(workspace_tab + desk))
    exec_anomalous_oculus_input_hit_region(x + 245, y + 9, 28, 28, dismiss)
    exec_anomalous_oculus_draw_stroke(x + 255, y + 19, x + 263, y + 27, dim)
    exec_anomalous_oculus_draw_stroke(x + 263, y + 19, x + 255, y + 27, dim)
    exec_anomalous_oculus_drawer_item(x + 12, y + 47, action_reactor)
    exec_anomalous_oculus_drawer_item(x + 12, y + 84, desk_list)
    exec_anomalous_oculus_drawer_item(x + 12, y + 121, action_canvas)
    exec_anomalous_oculus_drawer_item(x + 12, y + 158, action_theme)
    exec_anomalous_oculus_draw_box(x + 24, y + 200, 240, 1, exec_anomalous_oculus_theme_rule())
    exec_anomalous_oculus_drawer_item(x + 12, y + 207, drawer_settings)
end fn

fn exec_anomalous_oculus_drawer_edge_option(edge: i64, name: text)
    let x = 224 + 146 * edge
    let action = drawer_edge_start + edge
    exec_anomalous_oculus_input_hit_region(x, 174, 138, 48, action)
    let mut fill = exec_anomalous_oculus_theme_tint(exec_anomalous_oculus_theme_line_tone(), 6)
    if hovered == action then fill = exec_anomalous_oculus_theme_tint(exec_anomalous_oculus_theme_line_tone(), 13) end if
    let mut tone = exec_anomalous_oculus_theme_dim()
    if exec_anomalous_oculus_drawer_edge() == edge then
        tone = exec_anomalous_oculus_theme_accent()
        fill = exec_anomalous_oculus_theme_tint(tone, 10)
    end if
    exec_anomalous_oculus_draw_box(x, 174, 138, 48, fill)
    if choice == edge then exec_anomalous_oculus_draw_border(x, 174, 138, 48, tone) end if
    exec_anomalous_oculus_draw_border(x + 18, 190, 23, 16, tone)
    if edge == drawer_left then exec_anomalous_oculus_draw_box(x + 18, 190, 5, 16, tone)
    else if edge == drawer_right then exec_anomalous_oculus_draw_box(x + 36, 190, 5, 16, tone)
    else if edge == drawer_top then exec_anomalous_oculus_draw_box(x + 18, 190, 23, 5, tone)
    else exec_anomalous_oculus_draw_box(x + 18, 201, 23, 5, tone) end if
    exec_anomalous_oculus_text_label(x + 55, 193, 13, exec_anomalous_oculus_theme_ink(), name)
end fn

# A quarter-scale projection of the actual menu and trigger positions.
fn exec_anomalous_oculus_drawer_preview(x: i64, y: i64)
    let dim = exec_anomalous_oculus_theme_dim()
    let accent = exec_anomalous_oculus_theme_accent()
    let rule = exec_anomalous_oculus_theme_rule()
    let field = exec_anomalous_oculus_theme_field()
    exec_anomalous_oculus_draw_box(x, y, 256, 192, exec_anomalous_oculus_theme_tint(exec_anomalous_oculus_theme_line_tone(), 7))
    exec_anomalous_oculus_draw_box(x, y, 256, 9, rule)
    exec_anomalous_oculus_draw_border(x, y, 256, 192, dim)
    exec_anomalous_oculus_draw_box(x + 106, y + 7, 22, 2, accent)
    exec_anomalous_oculus_draw_box(x + 8, y + 4, 17, 1, dim)
    let mut i: i64 = 0
    while i < 2 do
        let left = x + 16 + i * 117
        exec_anomalous_oculus_draw_box(left, y + 49, 107, 99, field)
        exec_anomalous_oculus_draw_corners(left, y + 49, 107, 99, rule)
        exec_anomalous_oculus_draw_box(left + 8, y + 56, 23, 2, rule)
        i = i + 1
    end while
    let a = x + exec_anomalous_oculus_drawer_x() / 4
    let b = y + exec_anomalous_oculus_drawer_y() / 4
    exec_anomalous_oculus_draw_box(a, b, drawer_width / 4, drawer_height / 4, exec_anomalous_oculus_theme_tint(accent, 18))
    exec_anomalous_oculus_draw_border(a, b, drawer_width / 4, drawer_height / 4, accent)
    i = 0
    while i < 5 do
        exec_anomalous_oculus_draw_box(a + 7, b + 12 + i * 10, 3, 3, accent)
        exec_anomalous_oculus_draw_box(a + 15, b + 13 + i * 10, 39 - (i % 3) * 7, 1, dim)
        i = i + 1
    end while
    exec_anomalous_oculus_draw_rounded(x + exec_anomalous_oculus_drawer_handle_x() / 4 - 3, y + exec_anomalous_oculus_drawer_handle_y() / 4 - 3, 7, 7, 3, accent)
end fn

fn exec_anomalous_oculus_drawer_settings_paint()
    let dim = exec_anomalous_oculus_theme_dim()
    let ink = exec_anomalous_oculus_theme_ink()
    let rule = exec_anomalous_oculus_theme_rule()
    let accent = exec_anomalous_oculus_theme_accent()
    choices = 7
    chosen = drawer_edge_start + choice
    if choice == 6 then chosen = drawer_toggle end if
    exec_anomalous_oculus_text_tracked(224, 145, 10, dim, "SCREEN EDGE", 105)
    exec_anomalous_oculus_drawer_edge_option(drawer_left, "Left")
    exec_anomalous_oculus_drawer_edge_option(drawer_right, "Right")
    exec_anomalous_oculus_drawer_edge_option(drawer_top, "Top")
    exec_anomalous_oculus_drawer_edge_option(drawer_bottom, "Bottom")
    exec_anomalous_oculus_input_hit_region(drawer_map_x, drawer_map_y, drawer_map_width, drawer_map_height, drawer_map)
    exec_anomalous_oculus_drawer_preview(drawer_map_x, drawer_map_y)
    let anchor = exec_anomalous_oculus_drawer_anchor()
    exec_anomalous_oculus_text_tracked(532, 277, 10, dim, "POSITION", 100)
    exec_anomalous_oculus_text_number(719, 274, 14, ink, anchor / 10)
    let mut point: i64 = 728
    if anchor >= 100 then point = point + 8 end if
    if anchor == 1000 then point = point + 8 end if
    exec_anomalous_oculus_text_letter(point, 274, 14, ink, 46)
    exec_anomalous_oculus_text_letter(point + 4, 274, 14, ink, 48 + anchor % 10)
    exec_anomalous_oculus_text_letter(point + 15, 274, 14, ink, 37)
    exec_anomalous_oculus_input_hit_region(520, 298, 274, 36, drawer_position)
    let knob = 532 + anchor / 4
    exec_anomalous_oculus_draw_box(532, 315, 251, 2, rule)
    if knob > 532 then exec_anomalous_oculus_draw_box(532, 315, knob - 532, 2, accent) end if
    let mut mark: i64 = 0
    while mark <= 4 do
        exec_anomalous_oculus_draw_box(532 + 250 * mark / 4, 312, 1, 8, dim)
        mark = mark + 1
    end while
    if choice == 4 then exec_anomalous_oculus_draw_rounded(knob - 10, 306, 20, 20, 10, ink) end if
    exec_anomalous_oculus_draw_rounded(knob - 7, 309, 14, 14, 7, accent)
    if exec_anomalous_oculus_drawer_edge() < drawer_top then
        exec_anomalous_oculus_text_label(532, 341, 11, dim, "Top")
        exec_anomalous_oculus_text_label(744, 341, 11, dim, "Bottom")
    else
        exec_anomalous_oculus_text_label(532, 341, 11, dim, "Left")
        exec_anomalous_oculus_text_label(754, 341, 11, dim, "Right")
    end if
    exec_anomalous_oculus_input_hit_region(520, 388, 274, 52, drawer_slide)
    if choice == 5 then exec_anomalous_oculus_draw_border(520, 388, 274, 52, dim) end if
    exec_anomalous_oculus_text_label(532, 409, 13, ink, "Slide animation")
    let mut toggle = rule
    if exec_anomalous_oculus_drawer_motion() == 1 then toggle = accent end if
    exec_anomalous_oculus_draw_rounded(744, 404, 38, 20, 10, toggle)
    exec_anomalous_oculus_draw_rounded(747 + 18 * exec_anomalous_oculus_drawer_motion(), 407, 14, 14, 7, exec_anomalous_oculus_theme_field())
    let mut state = "Opens from the right"
    if exec_anomalous_oculus_drawer_folded() == 1 then state = "Opens in the UNIBAR"
    else if exec_anomalous_oculus_drawer_edge() == drawer_bottom then state = "Opens from the bottom"
    else if exec_anomalous_oculus_drawer_edge() == drawer_left then state = "Opens from the left" end if
    exec_anomalous_oculus_text_centred(352, 478, 12, ink, state)
    exec_anomalous_oculus_input_hit_region(224, 536, 576, 50, drawer_toggle)
    exec_anomalous_oculus_draw_box(224, 536, 576, 50, exec_anomalous_oculus_theme_tint(exec_anomalous_oculus_theme_line_tone(), 10))
    if choice == 6 then exec_anomalous_oculus_draw_box(224, 536, 2, 50, accent) end if
    exec_anomalous_oculus_system_glyph(247, 561, drawer_toggle, accent)
    exec_anomalous_oculus_text_label(270, 556, 13, ink, "Open drawer")
    exec_anomalous_oculus_shortcut_keycap(drawer_toggle, 782, 557)
    exec_anomalous_oculus_text_label(224, 609, 11, dim, "Drag on the preview to place the drawer. Upper positions fold into the UNIBAR.")
end fn


# In Settings the scope already names the group. Use that space for
# the current value, sharing the same sources as the preference pages.
fn exec_anomalous_oculus_palette_status(action: i64) -> text
    if action == action_theme then
        if exec_anomalous_oculus_theme_light() == 1 then return "LIGHT" end if
        return "DARK"
    end if
    if action == action_category_display then return "1024 x 768" end if
    if action == action_category_shortcuts then return "13 KEYS" end if
    if action == canvas_motion then
        if exec_anomalous_oculus_canvas_motion_enabled() == 1 then return "ON" end if
        return "OFF"
    end if
    if action == drawer_settings then
        if exec_anomalous_oculus_drawer_folded() == 1 then return "UNIBAR" end if
        if exec_anomalous_oculus_drawer_edge() == drawer_right then return "RIGHT" end if
        if exec_anomalous_oculus_drawer_edge() == drawer_left then return "LEFT" end if
        return "BOTTOM"
    end if
    if action == action_source_plain + particles then return "ACTIVE" end if
    return ""
end fn

fn exec_anomalous_oculus_shortcut_button(x: i64, y: i64, width: i64, action: i64, label: text)
    exec_anomalous_oculus_input_hit_region(x, y, width, 26, action)
    let mut tone = exec_anomalous_oculus_theme_dim()
    if action == shortcut_confirm then tone = exec_anomalous_oculus_theme_accent() end if
    if hovered == action then
        tone = exec_anomalous_oculus_theme_accent()
        exec_anomalous_oculus_draw_box(x, y, width, 26, exec_anomalous_oculus_theme_tint(tone, 14))
    end if
    exec_anomalous_oculus_draw_border(x, y, width, 26, exec_anomalous_oculus_theme_rule())
    exec_anomalous_oculus_text_centred(x + width / 2, y + 9, 11, tone, label)
end fn

# A row is both a keyboard choice and a pointer target. The filter counts
# every match, but replay needs only the eight rows on the current page.
fn exec_anomalous_oculus_inlay_row(action: i64)
    let index = choices
    choices = choices + 1
    if index == choice then chosen = action end if
    if surface == action_commands then
        let page = choice / palette_rows * palette_rows
        if index < page then return end if
        if index >= page + palette_rows then return end if
        let y = 175 + (index - page) * 47
        let height: i64 = 47
        exec_anomalous_oculus_input_hit_region(253, y, 518, height, action)
        if hovered == action then
            exec_anomalous_oculus_draw_box(
                253, y, 518, height,
                exec_anomalous_oculus_theme_tint(exec_anomalous_oculus_theme_line_tone(), 9))
        end if
        if index == choice then
            exec_anomalous_oculus_draw_box(
                253, y, 518, height,
                exec_anomalous_oculus_theme_tint(exec_anomalous_oculus_theme_line_tone(), 16))
        end if
        let mut command = action
        if palette_scope == palette_keys then command = exec_anomalous_oculus_shortcut_action(action - bind_start) end if
        exec_anomalous_oculus_text_label(269, y + 10, 13, exec_anomalous_oculus_theme_ink(), exec_anomalous_oculus_command_title(command))
        let mut group = exec_anomalous_oculus_command_category(command)
        if palette_scope == palette_settings then group = exec_anomalous_oculus_palette_status(command) end if
        exec_anomalous_oculus_shortcut_keycap(command, 652, y + 12)
        exec_anomalous_oculus_text_tracked(
            755 - exec_anomalous_oculus_text_measure(group, 9, 81), y + 13, 9,
            exec_anomalous_oculus_theme_dim(), group, 81)
        exec_anomalous_oculus_text_label(269, y + 28, 11, exec_anomalous_oculus_theme_dim(), exec_anomalous_oculus_command_detail(command))
        return
    end if
    let mut y = 179 + index * 60
    let mut tall: i64 = 55
    let mut target = action
    if surface == action_category_shortcuts then
        y = 173 + index * 33
        tall = 33
        if action >= bind_start then target = exec_anomalous_oculus_shortcut_action(action - bind_start) end if
    end if
    if surface == action_category_display then y = 537 end if
    exec_anomalous_oculus_input_hit_region(213, y, 598, tall, action)
    if hovered == action then
        exec_anomalous_oculus_draw_box(
            213, y, 598, tall,
            exec_anomalous_oculus_theme_tint(exec_anomalous_oculus_theme_line_tone(), 8))
    end if
    if index == choice then
        exec_anomalous_oculus_draw_box(
            213, y, 598, tall,
            exec_anomalous_oculus_theme_tint(exec_anomalous_oculus_theme_line_tone(), 14))
        exec_anomalous_oculus_draw_box(213, y, 1, tall, exec_anomalous_oculus_theme_accent())
    end if
    let mut tone = exec_anomalous_oculus_theme_ink()
    if editing != 0 then
        if index == choice then tone = exec_anomalous_oculus_theme_accent() end if
    end if
    let mut top = y + 11
    if tall == 33 then top = y + 12 end if
    exec_anomalous_oculus_text_label(224, top, 13, tone, exec_anomalous_oculus_command_title(target))
    if tall > 42 then
        exec_anomalous_oculus_text_label(
            224, y + 33, 11, exec_anomalous_oculus_theme_dim(),
            exec_anomalous_oculus_command_detail(target))
    end if
    if surface == action_category_shortcuts then
        if index < binding_count then
            if exec_anomalous_oculus_shortcut_changed(index) != 0 then
                # Preview the original chord on the reset control.
                let restore = shortcut_restore_start + index
                let mods = exec_anomalous_oculus_shortcut_default_mods(target)
                let mut left: i64 = 527
                if mods != 0 then left = 488 end if
                exec_anomalous_oculus_input_hit_region(left, y + 3, 582 - left, 26, restore)
                let mut ink = exec_anomalous_oculus_theme_dim()
                if hovered == restore then
                    ink = exec_anomalous_oculus_theme_accent()
                    exec_anomalous_oculus_draw_box(left, y + 3, 582 - left, 26, exec_anomalous_oculus_theme_tint(ink, 14))
                end if
                exec_anomalous_oculus_shortcut_undo_glyph(left + 13, y + 16, ink)
                exec_anomalous_oculus_shortcut_chord(exec_anomalous_oculus_shortcut_default_key(target), mods, 575, top + 1)
            end if
            if editing == index + 1 then
                exec_anomalous_oculus_shortcut_button(592, y + 3, 61, shortcut_clear, "Clear")
                exec_anomalous_oculus_text_label(729, top + 1, 11, exec_anomalous_oculus_theme_accent(), "Listening...")
                return
            end if
        end if
    end if
    exec_anomalous_oculus_shortcut_keycap(target, 798, top + 1)
    if target == action_source_plain then
        if particles == 0 then
            exec_anomalous_oculus_draw_rounded(788, top, 9, 9, 4, exec_anomalous_oculus_theme_accent())
        end if
    end if
    if target == action_source_field then
        if particles == 1 then
            exec_anomalous_oculus_draw_rounded(788, top, 9, 9, 4, exec_anomalous_oculus_theme_accent())
        end if
    end if
end fn

fn exec_anomalous_oculus_palette_find_glyph(x: i64, y: i64, tone: i64)
    exec_anomalous_oculus_draw_rounded(x, y, 10, 10, 5, tone)
    exec_anomalous_oculus_draw_rounded(x + 1, y + 1, 8, 8, 4, exec_anomalous_oculus_theme_field())
    exec_anomalous_oculus_draw_stroke(x + 8, y + 8, x + 13, y + 13, tone)
end fn

fn exec_anomalous_oculus_settings_find()
    if editing != 0 then return end if
    if confirming != 0 then return end if
    let mut mode = palette_settings
    let mut label = "Find a setting"
    if surface == action_category_shortcuts then
        mode = palette_keys
        label = "Find a shortcut"
    end if
    exec_anomalous_oculus_input_hit_region(592, 78, 174, 36, mode)
    let mut tone = exec_anomalous_oculus_theme_dim()
    if hovered == mode then tone = exec_anomalous_oculus_theme_accent() end if
    exec_anomalous_oculus_palette_find_glyph(601, 89, tone)
    exec_anomalous_oculus_text_label(625, 90, 12, exec_anomalous_oculus_theme_ink(), label)
    exec_anomalous_oculus_draw_box(592, 113, 174, 1, tone)
    exec_anomalous_oculus_shortcut_keycap(explore_unibar, 758, 91)
end fn

fn exec_anomalous_oculus_palette_tab(action: i64, x: i64, wide: i64, label: text)
    exec_anomalous_oculus_input_hit_region(x, 126, wide, 43, action)
    let mut tone = exec_anomalous_oculus_theme_dim()
    if hovered == action then tone = exec_anomalous_oculus_theme_ink() end if
    if palette_scope == action then
        tone = exec_anomalous_oculus_theme_ink()
        exec_anomalous_oculus_draw_box(x + 5, 169, wide - 10, 2, exec_anomalous_oculus_theme_accent())
    end if
    exec_anomalous_oculus_text_centred(x + wide / 2, 144, 11, tone, label)
end fn

fn exec_anomalous_oculus_palette_arrow(action: i64, x: i64, y: i64, direction: i64)
    exec_anomalous_oculus_input_hit_region(x - 15, y + 1, 30, 26, action)
    let mut tone = exec_anomalous_oculus_theme_ink()
    if hovered == action then tone = exec_anomalous_oculus_theme_accent() end if
    exec_anomalous_oculus_draw_stroke(x - 2 * direction, y + 9, x + 2 * direction, y + 13, tone)
    exec_anomalous_oculus_draw_stroke(x - 2 * direction, y + 17, x + 2 * direction, y + 13, tone)
end fn

# Each bit denotes an action ID (1..39 or 47) or binding slot (50..62).
# Score once per paint. Replay each rank in catalogue order.
fn exec_anomalous_oculus_palette_emit(mask: i64)
    let mut bits = mask
    let mut id: i64 = 0
    while bits > 0 do
        if (bits & 1) != 0 then exec_anomalous_oculus_inlay_row(id) end if
        bits = bits >> 1
        id = id + 1
    end while
end fn

fn exec_anomalous_oculus_palette_paint()
    let mut count: i64 = 0
    let mut exact: i64 = 0
    let mut prefix: i64 = 0
    let mut other: i64 = 0
    let mut action: i64 = 1
    let mut stop = atoma_status + 1
    if palette_scope == palette_keys then
        action = bind_start
        stop = bind_start + binding_count
    end if
    let one: i64 = 1
    while action < stop do
        let rank = exec_anomalous_oculus_palette_rank(action)
        if rank != 0 then count = count + 1 end if
        let bit = one << action
        if rank == 1 then exact = exact + bit
        else if rank == 2 then prefix = prefix + bit
        else if rank == 3 then other = other + bit end if
        action = action + 1
    end while
    let mut rows = count - choice / palette_rows * palette_rows
    if rows > palette_rows then rows = palette_rows end if
    if rows <= 0 then rows = 2 end if
    let footer = 181 + rows * 47
    let height = footer + 29 - 123
    exec_anomalous_oculus_input_hit_region(250, 123, 524, height, 0)
    exec_anomalous_oculus_draw_layer(250, 123, 524, height, 255)
    exec_anomalous_oculus_draw_box(252, 125, 520, height - 2, exec_anomalous_oculus_theme_field())
    exec_anomalous_oculus_draw_border(
        252, 125, 520, height - 2, exec_anomalous_oculus_theme_tint(exec_anomalous_oculus_theme_line_tone(), 40))
    exec_anomalous_oculus_draw_border(250, 123, 524, 51, exec_anomalous_oculus_theme_accent())
    exec_anomalous_oculus_draw_box(
        253, 170, 518, 1, exec_anomalous_oculus_theme_tint(exec_anomalous_oculus_theme_line_tone(), 30))
    let mut i: i64 = 0
    let mut pen: i64 = 32
    if exec_anomalous_oculus_palette_query_size() == 0 then
        let mut hint = "Find a command"
        if palette_scope == palette_settings then hint = "Find a setting" end if
        if palette_scope == palette_keys then hint = "Find a shortcut or type 'key d'" end if
        exec_anomalous_oculus_palette_find_glyph(269, 142, exec_anomalous_oculus_theme_dim())
        exec_anomalous_oculus_text_label(294, 143, 13, exec_anomalous_oculus_theme_dim(), hint)
    end if
    while i < exec_anomalous_oculus_palette_query_size() do
        let mut key = exec_anomalous_oculus_palette_query_char(i)
        if key >= 65 then
            if key <= 90 then key = key + 32 end if
        end if
        exec_anomalous_oculus_text_letter(269 + pen / 64, 143, 13, exec_anomalous_oculus_theme_ink(), key)
        pen = pen + exec_anomalous_oculus_text_advance(key, 13)
        i = i + 1
    end while
    if exec_anomalous_oculus_palette_query_size() > 0 then
        exec_anomalous_oculus_draw_box(270 + pen / 64, 140, 1, 16, exec_anomalous_oculus_theme_accent())
    end if
    exec_anomalous_oculus_palette_tab(palette_all, 578, 42, "All")
    exec_anomalous_oculus_palette_tab(palette_settings, 620, 79, "Settings")
    exec_anomalous_oculus_palette_tab(palette_keys, 699, 60, "Keys")
    exec_anomalous_oculus_palette_emit(exact)
    exec_anomalous_oculus_palette_emit(prefix)
    exec_anomalous_oculus_palette_emit(other)
    if choices == 0 then
        exec_anomalous_oculus_text_centred(512, 202, 15, exec_anomalous_oculus_theme_ink(), "No matches")
        exec_anomalous_oculus_text_centred(512, 230, 12, exec_anomalous_oculus_theme_dim(), "Change the search or press / to switch scope.")
    end if
    exec_anomalous_oculus_draw_box(253, footer, 518, 1, exec_anomalous_oculus_theme_tint(exec_anomalous_oculus_theme_line_tone(), 23))
    let mut hint = "Enter to run"
    if palette_scope == palette_keys then hint = "Enter to remap" end if
    if choices == 0 then hint = "" end if
    exec_anomalous_oculus_text_label(269, footer + 9, 11, exec_anomalous_oculus_theme_ink(), hint)
    exec_anomalous_oculus_text_label(382, footer + 9, 11, exec_anomalous_oculus_theme_dim(), "/   Switch scope        Esc   Back")
    if choices > 0 then
        if choice >= palette_rows then exec_anomalous_oculus_palette_arrow(palette_previous, 661, footer, -1) end if
        exec_anomalous_oculus_text_number(689, footer + 9, 11, exec_anomalous_oculus_theme_ink(), choice + 1)
        exec_anomalous_oculus_text_label(706, footer + 9, 11, exec_anomalous_oculus_theme_dim(), "/")
        exec_anomalous_oculus_text_number(717, footer + 9, 11, exec_anomalous_oculus_theme_dim(), choices)
        if (choice / palette_rows + 1) * palette_rows < choices then
            exec_anomalous_oculus_palette_arrow(palette_next, 749, footer, 1)
        end if
    end if
end fn

fn exec_anomalous_oculus_inlay_inspect()
    exec_anomalous_oculus_text_tracked(224, 155, 10, exec_anomalous_oculus_theme_dim(), "ACTIVE DESK", 105)
    exec_anomalous_oculus_text_label(
        224, 181, 22, exec_anomalous_oculus_theme_ink(),
        exec_anomalous_oculus_command_title(workspace_tab + desk))
    exec_anomalous_oculus_text_tracked(224, 248, 10, exec_anomalous_oculus_theme_dim(), "SHAPES", 105)
    exec_anomalous_oculus_text_label(
        224, 279, 15, exec_anomalous_oculus_theme_ink(),
        exec_anomalous_oculus_command_title(first_atom + left_kind))
    exec_anomalous_oculus_text_label(
        224, 312, 15, exec_anomalous_oculus_theme_ink(),
        exec_anomalous_oculus_command_title(first_atom + right_kind))
    exec_anomalous_oculus_draw_box(213, 277 + selected * 33, 2, 15, exec_anomalous_oculus_theme_accent())
    exec_anomalous_oculus_text_tracked(224, 389, 10, exec_anomalous_oculus_theme_dim(), "INPUT EVENTS", 105)
    exec_anomalous_oculus_text_number(224, 418, 26, exec_anomalous_oculus_theme_ink(), events)
    exec_anomalous_oculus_text_tracked(498, 389, 10, exec_anomalous_oculus_theme_dim(), "POINTER   X / Y", 105)
    exec_anomalous_oculus_text_number(498, 418, 26, exec_anomalous_oculus_theme_ink(), px)
    exec_anomalous_oculus_text_number(592, 418, 26, exec_anomalous_oculus_theme_ink(), py)
    exec_anomalous_oculus_text_tracked(224, 501, 10, exec_anomalous_oculus_theme_dim(), "LAST KEY MAKE CODE", 105)
    exec_anomalous_oculus_text_number(224, 530, 26, exec_anomalous_oculus_theme_ink(), last_code & 127)
end fn

fn exec_anomalous_oculus_display_preferred(x: i64, y: i64)
    let ink = exec_anomalous_oculus_theme_ink()
    let dim = exec_anomalous_oculus_theme_dim()
    if preferred_timing == 0 then
        exec_anomalous_oculus_text_label(x, y, 14, dim, "Unavailable")
        return
    end if
    let rate = (preferred_timing >> 24) + 5
    exec_anomalous_oculus_text_number(x, y, 14, ink, preferred_timing & 4095)
    exec_anomalous_oculus_text_label(x + 40, y, 14, dim, "x")
    exec_anomalous_oculus_text_number(x + 55, y, 14, ink, (preferred_timing >> 12) & 4095)
    exec_anomalous_oculus_text_label(x + 99, y, 14, dim, "/")
    exec_anomalous_oculus_text_number(x + 116, y, 14, ink, rate / 1000)
    let mut pen = x + 124
    if rate >= 10000 then pen = pen + 8 end if
    if rate >= 100000 then pen = pen + 8 end if
    if rate >= 1000000 then pen = pen + 8 end if
    exec_anomalous_oculus_text_label(pen, y, 14, ink, ".")
    exec_anomalous_oculus_text_number(pen + 4, y, 14, ink, rate / 100 % 10)
    exec_anomalous_oculus_text_number(pen + 12, y, 14, ink, rate / 10 % 10)
    exec_anomalous_oculus_text_label(pen + 25, y, 14, dim, "Hz")
end fn

fn exec_anomalous_oculus_inlay_display()
    exec_anomalous_oculus_text_tracked(224, 155, 10, exec_anomalous_oculus_theme_dim(), "CURRENT OUTPUT", 105)
    exec_anomalous_oculus_draw_border(224, 185, 204, 153, exec_anomalous_oculus_theme_rule())
    exec_anomalous_oculus_draw_corners(224, 185, 204, 153, exec_anomalous_oculus_theme_accent())
    exec_anomalous_oculus_text_centred(326, 254, 18, exec_anomalous_oculus_theme_ink(), "1024 x 768")
    exec_anomalous_oculus_draw_box(326, 338, 1, 12, exec_anomalous_oculus_theme_line_tone())
    exec_anomalous_oculus_draw_box(305, 350, 43, 1, exec_anomalous_oculus_theme_line_tone())
    exec_anomalous_oculus_text_tracked(480, 202, 10, exec_anomalous_oculus_theme_dim(), "PCI ADAPTER", 90)
    exec_anomalous_oculus_text_label(
        480, 227, 16, exec_anomalous_oculus_theme_ink(), exec_anomalous_vesper_radeon_description(adapter))
    exec_anomalous_oculus_text_tracked(480, 279, 10, exec_anomalous_oculus_theme_dim(), "DISCOVERY", 90)
    exec_anomalous_oculus_text_label(480, 305, 16, exec_anomalous_oculus_theme_ink(), "Vesper / Radeon + EDID")
    exec_anomalous_oculus_draw_box(224, 367, 576, 1, exec_anomalous_oculus_theme_rule())
    exec_anomalous_oculus_text_tracked(224, 384, 10, exec_anomalous_oculus_theme_dim(), "RENDERER", 90)
    exec_anomalous_oculus_text_label(374, 382, 14, exec_anomalous_oculus_theme_ink(), "Oculus / CPU vectors")
    exec_anomalous_oculus_text_tracked(224, 417, 10, exec_anomalous_oculus_theme_dim(), "EDID PREFERRED", 90)
    exec_anomalous_oculus_display_preferred(374, 415)
    exec_anomalous_oculus_text_tracked(224, 455, 10, exec_anomalous_oculus_theme_dim(), "SCANOUT", 90)
    exec_anomalous_oculus_text_label(374, 453, 14, exec_anomalous_oculus_theme_ink(), "Threshold framebuffer")
    exec_anomalous_oculus_text_tracked(224, 493, 10, exec_anomalous_oculus_theme_dim(), "MODE", 90)
    exec_anomalous_oculus_text_label(374, 491, 14, exec_anomalous_oculus_theme_ink(), "Fixed   /   4:3   /   RGB8")
    exec_anomalous_oculus_inlay_row(action_settings)
    exec_anomalous_oculus_text_label(
        224, 613, 11, exec_anomalous_oculus_theme_dim(), "EDID describes the display preference. Output stays fixed.")
end fn

fn exec_anomalous_oculus_inlay_heading() -> text
    if surface == atoma_status then return exec_anomalous_vessels_atoma_name() end if
    if surface == action_settings then return "SETTINGS" end if
    if surface == drawer_settings then return "DRAWER" end if
    if surface == action_category_shortcuts then return "KEYBOARD SHORTCUTS" end if
    if surface == action_category_display then return "DISPLAY" end if
    if surface == action_reactor then return "REACTOR" end if
    if surface == action_activity then return "ACTIVITY" end if
    if surface == action_shapes then return "SHAPES" end if
    if surface == desk_list then return "DESKS" end if
    if surface == action_canvas then return "CANVAS" end if
    return "APPEARANCE"
end fn

fn exec_anomalous_oculus_inlay_paint()
    hovered = dismiss
    hovered_origin = -1
    choices = 0
    chosen = 0
    if surface == drawer_toggle then
        exec_anomalous_oculus_drawer_paint()
        return
    end if
    if surface == action_commands then
        exec_anomalous_oculus_draw_layer(0, 33, 1024, 735, 115)
        exec_anomalous_oculus_draw_box(0, 33, 1024, 735, exec_anomalous_oculus_theme_edge())
        exec_anomalous_oculus_palette_paint()
        return
    end if
    let blurred = exec_anomalous_vessel_workspace_blur()
    exec_anomalous_oculus_draw_layer(0, 33, 1024, 735, 237)
    exec_anomalous_oculus_draw_box(0, 33, 1024, 735, exec_anomalous_oculus_theme_field())
    exec_anomalous_oculus_draw_layer(0, 33, 1024, 735, 255)
    exec_anomalous_oculus_input_hit_region(185, 60, 654, 665, 0)
    let heading = exec_anomalous_oculus_inlay_heading()
    exec_anomalous_oculus_text_tracked(224, 83, 26, exec_anomalous_oculus_theme_ink(), heading, 200)
    let owner_x = 237 + exec_anomalous_oculus_text_measure(heading, 26, 200)
    if owner_x < 510 then
        exec_anomalous_oculus_text_label(owner_x, 94, 11, exec_anomalous_oculus_theme_dim(),
            exec_anomalous_oculus_command_title(first_atom + exec_anomalous_oculus_desk_owner_kind()))
    end if
    if exec_anomalous_oculus_settings_page(surface) == 1 then exec_anomalous_oculus_settings_find() end if
    exec_anomalous_oculus_input_hit_region(778, 80, 30, 30, dismiss)
    exec_anomalous_oculus_draw_stroke(789, 91, 797, 99, exec_anomalous_oculus_theme_dim())
    exec_anomalous_oculus_draw_stroke(789, 99, 797, 91, exec_anomalous_oculus_theme_dim())
    if surface == atoma_status then
        exec_anomalous_oculus_text_label(224, 155, 13, exec_anomalous_oculus_theme_dim(), "Default system agent")
        exec_anomalous_oculus_text_label(224, 188, 18, exec_anomalous_oculus_theme_ink(),
            exec_anomalous_vessels_atoma_offline())
        exec_anomalous_oculus_text_label(224, 218, 12, exec_anomalous_oculus_theme_dim(),
            "Use Antimatter on a supported host to chat with Atoma.")
    else if surface == action_settings then
        exec_anomalous_oculus_text_tracked(224, 155, 10, exec_anomalous_oculus_theme_dim(), "PREFERENCES", 105)
        exec_anomalous_oculus_inlay_row(action_category_appearance)
        exec_anomalous_oculus_inlay_row(action_category_shortcuts)
        exec_anomalous_oculus_inlay_row(action_category_display)
        exec_anomalous_oculus_inlay_row(drawer_settings)
        exec_anomalous_oculus_text_tracked(224, 471, 10, exec_anomalous_oculus_theme_dim(), "CURRENT SESSION", 105)
        exec_anomalous_oculus_text_label(224, 502, 13, exec_anomalous_oculus_theme_ink(), "1024 x 768")
        exec_anomalous_oculus_text_label(528, 502, 13, exec_anomalous_oculus_theme_ink(), exec_anomalous_oculus_command_title(explore_unibar))
        exec_anomalous_oculus_shortcut_keycap(explore_unibar, 798, 503)
        exec_anomalous_oculus_text_label(528, 527, 11, exec_anomalous_oculus_theme_dim(), "Left or Right to browse, Tab for more")
        if exec_anomalous_oculus_theme_light(
            ) == 0 then exec_anomalous_oculus_text_label(224, 527, 11, exec_anomalous_oculus_theme_dim(), "Dark theme")
        else exec_anomalous_oculus_text_label(224, 527, 11, exec_anomalous_oculus_theme_dim(), "Light theme") end if
    else if surface == drawer_settings then exec_anomalous_oculus_drawer_settings_paint()
    else if surface == action_category_shortcuts then
        exec_anomalous_oculus_text_tracked(224, 145, 10, exec_anomalous_oculus_theme_dim(), "COMMAND", 105)
        exec_anomalous_oculus_text_tracked(748, 145, 10, exec_anomalous_oculus_theme_dim(), "BINDING", 77)
        let mut i: i64 = 0
        while i < binding_count do
            exec_anomalous_oculus_inlay_row(bind_start + i)
            i = i + 1
        end while
        exec_anomalous_oculus_inlay_row(reset_bindings)
    else if surface == action_category_display then exec_anomalous_oculus_inlay_display()
    else if surface == action_reactor then
        exec_anomalous_oculus_text_tracked(
            224, 155, 10, exec_anomalous_oculus_theme_dim(), "PLACE IN SELECTED REGION", 105)
        let mut item = first_atom
        while item <= last_atom do
            exec_anomalous_oculus_inlay_row(item)
            item = item + 1
        end while
        exec_anomalous_oculus_inlay_row(action_next_shape)
        exec_anomalous_oculus_inlay_row(action_shapes)
    else if surface == desk_list then
        exec_anomalous_oculus_text_tracked(224, 155, 10, exec_anomalous_oculus_theme_dim(), "OPEN DESKS", 105)
        exec_anomalous_oculus_inlay_row(workspace_tab)
        exec_anomalous_oculus_inlay_row(input_tab)
    else if surface == action_activity then exec_anomalous_oculus_inlay_inspect()
    else if surface == action_shapes then exec_anomalous_oculus_inlay_inspect()
    else
        exec_anomalous_oculus_text_tracked(224, 155, 10, exec_anomalous_oculus_theme_dim(), "THEME AND BACKDROP", 105)
        exec_anomalous_oculus_inlay_row(action_theme)
        exec_anomalous_oculus_inlay_row(action_source_plain)
        exec_anomalous_oculus_inlay_row(action_source_field)
        exec_anomalous_oculus_inlay_row(canvas_motion)
        let mut theme = "Dark theme"
        if exec_anomalous_oculus_theme_light() == 1 then theme = "Light theme" end if
        exec_anomalous_oculus_text_label(224, 465, 13, exec_anomalous_oculus_theme_ink(), theme)
        let mut state = "Motion paused"
        if exec_anomalous_oculus_canvas_motion_enabled() == 1 then
            state = "Motion enabled"
            if particles == 0 then state = "Motion enabled for Particle field" end if
        end if
        exec_anomalous_oculus_text_label(340, 465, 13, exec_anomalous_oculus_theme_ink(), state)
        exec_anomalous_oculus_text_label(
            224, 489, 11, exec_anomalous_oculus_theme_dim(), "Applies to both desks for this session.")
    end if
    exec_anomalous_oculus_draw_box(224, 645, 576, 1, exec_anomalous_oculus_theme_rule())
    if surface == drawer_settings then exec_anomalous_oculus_text_label(
        224, 667, 12, exec_anomalous_oculus_theme_dim(),
        "Up / Down    Enter to select     Left / Right to position     Shift for fine steps")
    else if confirming != 0 then
        exec_anomalous_oculus_input_hit_region(0, 33, 1024, 735, 0)
        exec_anomalous_oculus_input_hit_region(778, 80, 30, 30, shortcut_cancel)
        exec_anomalous_oculus_text_label(224, 667, 13, exec_anomalous_oculus_theme_ink(), "Restore all default shortcuts?")
        exec_anomalous_oculus_shortcut_button(544, 658, 118, shortcut_cancel, "Cancel   Esc")
        exec_anomalous_oculus_shortcut_button(674, 658, 126, shortcut_confirm, "Reset all   Y")
    else if conflict > 0 then
        exec_anomalous_oculus_text_label(224, 667, 12, exec_anomalous_oculus_theme_accent(), "Already bound to")
        exec_anomalous_oculus_text_label(329, 667, 12, exec_anomalous_oculus_theme_ink(), exec_anomalous_oculus_command_title(conflict))
        if editing != 0 then exec_anomalous_oculus_text_label(584, 667, 12, exec_anomalous_oculus_theme_dim(), "Try another or press Esc to cancel") end if
    else if conflict < 0 then exec_anomalous_oculus_text_label(
        224, 667, 12, exec_anomalous_oculus_theme_accent(), "Reserved shortcut. Try another or press Esc to cancel.")
    else if editing != 0 then exec_anomalous_oculus_text_label(
        224, 667, 12, exec_anomalous_oculus_theme_accent(), "Record a shortcut     A-Z   0-9   /   `          Delete to clear     Esc to cancel")
    else if surface == action_category_shortcuts then exec_anomalous_oculus_text_label(
        224, 667, 12, exec_anomalous_oculus_theme_dim(),
        "Enter to record     Ctrl + Backspace to reset one     Esc to close     Session only")
    else if choices == 0 then exec_anomalous_oculus_text_label(
        224, 667, 12, exec_anomalous_oculus_theme_dim(), "Esc to close")
    else exec_anomalous_oculus_text_label(
        224, 667, 12, exec_anomalous_oculus_theme_dim(),
        "Up / Down     Enter to select     Esc to close") end if
end fn

fn exec_anomalous_oculus_desk_card_cursor() -> i64
    let mut target = hovered
    if holding != 0 then target = pressed end if
    if target < first_grip then return 0 end if
    if target > first_grip + 1 then return 0 end if
    exec_anomalous_oculus_draw_layer(px - 10, py - 10, 21, 21, 255)
    # Draw an outlined diagonal double arrow centred on the captured point.
    let mut pass: i64 = 0
    while pass < 2 do
        let mut ink = exec_anomalous_oculus_theme_field()
        if pass == 1 then ink = exec_anomalous_oculus_theme_ink() end if
        let size = 3 - 2 * pass
        let edge = 9 - pass
        exec_anomalous_oculus_draw_box(px - edge, py - edge, edge + 1, size, ink)
        exec_anomalous_oculus_draw_box(px - edge, py - edge, size, edge + 1, ink)
        exec_anomalous_oculus_draw_box(px, py + edge + 1 - size, edge + 1, size, ink)
        exec_anomalous_oculus_draw_box(px + edge + 1 - size, py, size, edge + 1, ink)
        let mut d = pass - 1
        while d <= 1 - pass do
            exec_anomalous_oculus_draw_stroke(px - 8 + d, py - 8, px + 8 + d, py + 8, ink)
            d = d + 1
        end while
        pass = pass + 1
    end while
    return 1
end fn

fn exec_anomalous_oculus_surface_cursor()
    if exec_anomalous_oculus_desk_card_cursor() == 1 then return end if
    exec_anomalous_oculus_draw_layer(px - 1, py - 1, 21, 25, 255)
    let mut fill = exec_anomalous_oculus_theme_field()
    let mut outline = exec_anomalous_oculus_theme_ink()
    if hovered > 0 then
        if hovered != dismiss then
            fill = exec_anomalous_oculus_theme_accent()
            outline = 0xfffaf8
        end if
    end if
    let mut row: i64 = 0
    while row < 17 do
        let mut width = 1 + row * 14 / 12
        if row > 12 then width = 17 - row end if
        exec_anomalous_oculus_draw_box(px, py + row, width, 1, fill)
        row = row + 1
    end while
    exec_anomalous_oculus_draw_stroke(px + 5, py + 12, px + 8, py + 19, fill)
    exec_anomalous_oculus_draw_stroke(px + 6, py + 12, px + 9, py + 19, fill)
    exec_anomalous_oculus_draw_stroke(px + 7, py + 12, px + 10, py + 19, fill)
    exec_anomalous_oculus_draw_stroke(px, py, px, py + 17, outline)
    exec_anomalous_oculus_draw_stroke(px, py + 17, px + 4, py + 13, outline)
    exec_anomalous_oculus_draw_stroke(px + 4, py + 13, px + 8, py + 20, outline)
    exec_anomalous_oculus_draw_stroke(px + 8, py + 20, px + 11, py + 18, outline)
    exec_anomalous_oculus_draw_stroke(px + 11, py + 18, px + 7, py + 12, outline)
    exec_anomalous_oculus_draw_stroke(px + 7, py + 12, px + 14, py + 12, outline)
    exec_anomalous_oculus_draw_stroke(px + 14, py + 12, px, py, outline)
end fn

fn exec_anomalous_oculus_surface_frame()
    hovered = 0
    exec_anomalous_oculus_canvas_paint()
    exec_anomalous_oculus_desk_paint()
    if surface == 0 then exec_anomalous_oculus_drawer_handle() end if
    if surface != 0 then exec_anomalous_oculus_inlay_paint() end if
    exec_anomalous_oculus_unibar_paint()
    exec_anomalous_oculus_canvas_falloff()
    exec_anomalous_oculus_surface_cursor()
    let done = exec_anomalous_vessel_workspace_present()
end fn

fn exec_anomalous_oculus_input_pointer_event(raw: i64)
    let pos = raw % 1000000
    let next = raw / 1000000 - 1
    let previous = py * 1024 + px
    px = pos % 1024
    py = pos / 1024
    if previous != pos then pointer_moved = 1 end if
    exec_anomalous_oculus_drawer_drag()
    if next == holding then return end if
    # A button may arrive with motion. Recompute the painted target before
    # capture or release, even when both edges come in a single input burst.
    if previous != pos then exec_anomalous_oculus_surface_frame() end if
    if next == 1 then
        if exec_anomalous_oculus_tooltip_contains(px, py) == 0 then
            exec_anomalous_oculus_tooltip_clear()
            if hovered == 0 then
                if py >= 33 then
                    if exec_anomalous_oculus_canvas_wakes() > 0 then
                        ripple_x = px
                        ripple_y = py
                        ripple_age = 1
                    end if
                end if
            end if
        end if
    end if
    holding = next
    if holding == 1 then
        pressed = hovered
        pressed_origin = hovered_origin
        exec_anomalous_oculus_drawer_drag()
        anchor_x = px
        anchor_y = py
    else
        let target = pressed
        # Motion during capture keeps the original option alive. Recheck
        # the release position even if the mouse stops outside the tip.
        if exec_anomalous_oculus_tooltip_visible() == 1 then pointer_moved = 1 end if
        # Commit the same rectangle we painted, even when the pointer
        # reached a limit and is no longer inside the original grip.
        let card = exec_anomalous_oculus_desk_card_capture()
        if card >= 0 then
            exec_anomalous_oculus_desk_card_commit(card, exec_anomalous_oculus_desk_card_preview(card))
            pressed = 0
            return
        end if
        pressed = 0
        if target != hovered then return end if
        # Remaining controls need the same painted region on both edges.
        if pressed_origin != hovered_origin then return end if
        if surface == action_commands then
            if target < palette_all then
                if pressed_origin / 4096 >= 175 then
                    exec_anomalous_oculus_palette_run(target)
                    return
                end if
            end if
        end if
        exec_anomalous_oculus_command_invoke(target)
    end if
end fn

# The service returns -2 only after a complete wait without input. Keep
# partial dwell waits private. Neither the desk nor the counter advances.
fn exec_anomalous_oculus_input_wait() -> i64
    if holding != 0 then return exec_anomalous_vessel_workspace_input(0) end if
    if surface == drawer_toggle then
        return exec_anomalous_vessel_workspace_input(exec_anomalous_oculus_drawer_pending())
    end if
    let cadence = exec_anomalous_oculus_canvas_wakes()
    while running == 1 do
        let mut wakes = exec_anomalous_oculus_tooltip_wakes()
        if cadence != 0 then wakes = cadence end if
        let event = exec_anomalous_vessel_workspace_input(wakes)
        if event != -2 then return event end if
        let mut motion: i64 = 0
        if cadence != 0 then
            motion = 1
            exec_anomalous_oculus_tooltip_step()
        end if
        let changed = exec_anomalous_oculus_tooltip_elapsed(wakes, motion)
        if cadence != 0 then return -2 end if
        if changed == 1 then return -2 end if
    end while
    return -1
end fn

fn main() -> i64
    left_bounds = exec_anomalous_oculus_card_bounds(62, 195, 430, 398)
    right_bounds = exec_anomalous_oculus_card_bounds(532, 195, 430, 398)
    # Input starts with Pointer and Keyboard in the same free rectangles.
    left_kind = 2
    right_kind = 3
    other_snapshot = exec_anomalous_oculus_desk_snapshot()
    other_right_bounds = right_bounds
    left_kind = 0
    right_kind = 1
    preferred_timing = exec_anomalous_vesper_edid_timing(
        exec_anomalous_vessel_workspace_display_word(6),
        exec_anomalous_vessel_workspace_display_word(7),
        exec_anomalous_vessel_workspace_display_word(8),
        exec_anomalous_vessel_workspace_display_word(9))
    adapter = exec_anomalous_vesper_radeon_probe(
        exec_anomalous_vessel_workspace_display_word(0),
        exec_anomalous_vessel_workspace_display_word(1),
        exec_anomalous_vessel_workspace_display_word(2),
        exec_anomalous_vessel_workspace_display_word(3),
        exec_anomalous_vessel_workspace_display_word(4),
        exec_anomalous_vessel_workspace_display_word(5))
    while running == 1 do
        exec_anomalous_oculus_surface_frame()
        let event = exec_anomalous_oculus_input_wait()
        if event == -2 then
            if surface == drawer_toggle then exec_anomalous_oculus_drawer_advance()
            else if exec_anomalous_oculus_canvas_wakes() != 0 then
                canvas_phase = (canvas_phase + 1) % 512
                if ripple_age > 0 then ripple_age = (ripple_age + 1) % 20 end if
            end if
        else
            events = events + 1
            if event < 0 then
                holding = 0
                last_code = 0
                exec_anomalous_oculus_inlay_open(0)
            else if event >= 1000000 then
                exec_anomalous_oculus_input_pointer_event(event)
            else
                last_code = event
                exec_anomalous_oculus_input_keyboard(event)
            end if
        end if
    end while
    return 0
end fn
