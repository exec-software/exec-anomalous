# Commands specific to the built-in desks supplement the shared catalogue.
module oculus.guest.model
import oculus.lambda.desk_actions
import oculus.guest.draw
import vessels.atoma

pub const workspace_tab: i64 = 20
pub const input_tab: i64 = 21
pub const first_atom: i64 = 22
pub const last_atom: i64 = 25
pub const reset_bindings: i64 = 26
pub const dismiss: i64 = 27
pub const first_card: i64 = 28
pub const second_card: i64 = 29
pub const history_undo: i64 = 30
pub const history_redo: i64 = 31
pub const snap_toggle: i64 = 32
pub const desktop_layer: i64 = 33
pub const wiring_layer: i64 = 34
pub const desk_list: i64 = 35
pub const canvas_motion: i64 = 36
pub const drawer_toggle: i64 = 37
pub const drawer_settings: i64 = 38
pub const explore_unibar: i64 = 39
# Private Settings controls. The four edge IDs follow the placement order.
pub const drawer_edge_start: i64 = 40
pub const drawer_position: i64 = 44
pub const drawer_slide: i64 = 45
pub const drawer_map: i64 = 46
pub const atoma_status: i64 = 47
pub const bind_start: i64 = 50
pub const binding_count: i64 = 13

let* canvas_live: i64 = 0

pub fn exec_anomalous_oculus_canvas_motion_enabled() -> i64
    return canvas_live
end fn

pub fn exec_anomalous_oculus_canvas_motion_toggle()
    canvas_live = 1 - canvas_live
end fn

pub fn exec_anomalous_oculus_command_title(action: i64) -> text
    if action == atoma_status then return exec_anomalous_vessels_atoma_name() end if
    if action == explore_unibar then return "Explore UNIBAR" end if
    if action == history_undo then return "Undo" end if
    if action == history_redo then return "Redo" end if
    if action == snap_toggle then return "Snap cards" end if
    if action == desktop_layer then return "Desktop" end if
    if action == wiring_layer then return "Wiring" end if
    if action == desk_list then return "Desks" end if
    if action == drawer_toggle then return "Drawer" end if
    if action == drawer_settings then return "Drawer settings" end if
    if action == canvas_motion then
        if canvas_live == 1 then return "Pause motion" end if
        return "Enable motion"
    end if
    if action == workspace_tab then return "Workspace" end if
    if action == input_tab then return "Input" end if
    if action == first_atom then return "Geometry" end if
    if action == first_atom + 1 then return "Session" end if
    if action == first_atom + 2 then return "Pointer" end if
    if action == last_atom then return "Keyboard" end if
    if action == reset_bindings then return "Reset shortcuts" end if
    if action == dismiss then return "Close" end if
    if action == action_quit then return "Return to shell" end if
    return desk_title(action)
end fn

# US set 1 make codes. Extended keys never alias letters.
pub fn exec_anomalous_oculus_input_scan_symbol(raw: i64) -> i64
    let code = raw & 255
    if code >= 2 then
        if code <= 10 then return code + 47 end if
    end if
    if code == 11 then return 48 end if
    if code == 41 then return 96 end if
    if code == 53 then return 47 end if
    if code < 16 then return 0 end if
    if code <= 25 then return exec_anomalous_oculus_text_octet("qwertyuiop", code - 16) end if
    if code < 30 then return 0 end if
    if code <= 38 then return exec_anomalous_oculus_text_octet("asdfghjkl", code - 30) end if
    if code < 44 then return 0 end if
    if code <= 50 then return exec_anomalous_oculus_text_octet("zxcvbnm", code - 44) end if
    if code == 57 then return 32 end if
    return 0
end fn

# Seven nine-bit entries per bank. Zero inherits the catalogue default,
# one clears the binding. Other entries store a six-bit symbol and the
# three modifiers delivered by the guest keyboard.
const shortcut_bank_size: i64 = 7
let* shortcut_bank_first: i64 = 0
let* shortcut_bank_second: i64 = 0

pub fn exec_anomalous_oculus_shortcut_action(index: i64) -> i64
    # Guest-only bindings follow the nine shared catalogue entries.
    if index == 9 then return history_undo end if
    if index == 10 then return history_redo end if
    if index == 11 then return canvas_motion end if
    if index == 12 then return drawer_toggle end if
    let mut action: i64 = 1
    let mut seen: i64 = 0
    while action <= action_quit do
        if desk_key(action) != 0 then
            if seen == index then return action end if
            seen = seen + 1
        end if
        action = action + 1
    end while
    return 0
end fn

pub fn exec_anomalous_oculus_shortcut_default_key(action: i64) -> i64
    if action == history_undo then return 122 end if
    if action == history_redo then return 121 end if
    if action == canvas_motion then return 109 end if
    if action == drawer_toggle then return 100 end if
    return desk_key(action)
end fn

pub fn exec_anomalous_oculus_shortcut_default_mods(action: i64) -> i64
    if action == history_undo then return 2 end if
    if action == history_redo then return 2 end if
    return desk_mods(action)
end fn

fn exec_anomalous_oculus_shortcut_override(index: i64) -> i64
    let mut bank = shortcut_bank_first
    if index >= shortcut_bank_size then bank = shortcut_bank_second end if
    return (bank >> (9 * (index % shortcut_bank_size))) & 511
end fn

pub fn exec_anomalous_oculus_shortcut_changed(index: i64) -> i64
    if index < 0 then return 0 end if
    if index >= binding_count then return 0 end if
    if exec_anomalous_oculus_shortcut_override(index) != 0 then return 1 end if
    return 0
end fn

pub fn exec_anomalous_oculus_shortcut_key(index: i64) -> i64
    if index < 0 then return 0 end if
    if index >= binding_count then return 0 end if
    let symbol = exec_anomalous_oculus_shortcut_override(index) & 63
    if symbol == 0 then return exec_anomalous_oculus_shortcut_default_key(exec_anomalous_oculus_shortcut_action(index)) end if
    if symbol == 1 then return 0 end if
    if symbol < 32 then return symbol + 45 end if
    return symbol + 64
end fn

pub fn exec_anomalous_oculus_shortcut_mods(index: i64) -> i64
    if index < 0 then return 0 end if
    if index >= binding_count then return 0 end if
    let value = exec_anomalous_oculus_shortcut_override(index)
    if value != 0 then return value >> 6 end if
    return exec_anomalous_oculus_shortcut_default_mods(exec_anomalous_oculus_shortcut_action(index))
end fn

pub fn exec_anomalous_oculus_shortcut_index(action: i64) -> i64
    let mut i: i64 = 0
    while i < binding_count do
        if exec_anomalous_oculus_shortcut_action(i) == action then return i end if
        i = i + 1
    end while
    return -1
end fn

pub fn exec_anomalous_oculus_shortcut_modifiers(action: i64) -> i64
    return exec_anomalous_oculus_shortcut_mods(exec_anomalous_oculus_shortcut_index(action))
end fn

pub fn exec_anomalous_oculus_shortcut_resolve(key: i64, mods: i64) -> i64
    # Modifier makes and non-printing keys must never select an empty row.
    if key == 0 then return 0 end if
    let mut i: i64 = 0
    while i < binding_count do
        if exec_anomalous_oculus_shortcut_key(i) == key then
            if exec_anomalous_oculus_shortcut_mods(i) == mods then return exec_anomalous_oculus_shortcut_action(i) end if
        end if
        i = i + 1
    end while
    return 0
end fn

# Zero means success, a positive value names the current owner, and
# negative means unsupported or reserved. Check before changing either bank.
pub fn exec_anomalous_oculus_shortcut_assign(index: i64, key: i64, mods: i64) -> i64
    if index < 0 then return -1 end if
    if index >= binding_count then return -1 end if
    if mods < 0 then return -1 end if
    if mods >= 6 then return -1 end if
    let mut value: i64 = 1
    if key == 0 then
        if mods != 0 then return -1 end if
    else
        if key < 47 then return -1 end if
        if key > 122 then return -1 end if
        if key == 47 then
            if mods == 0 then return -1 end if
        end if
        if key == 112 then
            if mods == 3 then return -1 end if
        end if
        if key <= 57 then value = key - 45
        else if key >= 96 then value = key - 64
        else return -1 end if
        value = value + (mods << 6)
        let action = exec_anomalous_oculus_shortcut_action(index)
        let existing = exec_anomalous_oculus_shortcut_resolve(key, mods)
        if existing != 0 then
            if existing != action then return existing end if
        end if
        if key == exec_anomalous_oculus_shortcut_default_key(action) then
            if mods == exec_anomalous_oculus_shortcut_default_mods(action) then value = 0 end if
        end if
    end if
    let shift = 9 * (index % shortcut_bank_size)
    let change = (value << shift) - (exec_anomalous_oculus_shortcut_override(index) << shift)
    if index < shortcut_bank_size then shortcut_bank_first = shortcut_bank_first + change
    else shortcut_bank_second = shortcut_bank_second + change end if
    return 0
end fn

pub fn exec_anomalous_oculus_shortcut_restore(index: i64) -> i64
    let action = exec_anomalous_oculus_shortcut_action(index)
    return exec_anomalous_oculus_shortcut_assign(index, exec_anomalous_oculus_shortcut_default_key(action), exec_anomalous_oculus_shortcut_default_mods(action))
end fn

pub fn exec_anomalous_oculus_shortcut_rebind(index: i64, key: i64) -> i64
    if index < 0 then return 0 end if
    if index >= binding_count then return 0 end if
    if exec_anomalous_oculus_shortcut_assign(index, key, exec_anomalous_oculus_shortcut_mods(index)) == 0 then return 1 end if
    return 0
end fn

pub fn exec_anomalous_oculus_shortcut_reset()
    shortcut_bank_first = 0
    shortcut_bank_second = 0
end fn

# Two twelve-letter banks keep the query in positive 60-bit words.
# Store the first token in the low bits so appending never shifts it.
let* query: i64 = 0
let* query_tail: i64 = 0
let* length: i64 = 0
# Only the fifth character of a "key " query can be a non-letter key.
# Token 28 names that ASCII byte without widening every five-bit token.
let* query_symbol: i64 = 0

fn exec_anomalous_oculus_palette_token(key: i64) -> i64
    if key == 32 then return 27 end if
    if key >= 97 then
        if key <= 122 then return key - 96 end if
    end if
    if key >= 65 then
        if key <= 90 then return key - 64 end if
    end if
    return 0
end fn

pub fn exec_anomalous_oculus_palette_query_clear()
    query = 0
    query_tail = 0
    query_symbol = 0
    length = 0
end fn

fn exec_anomalous_oculus_palette_query_token(index: i64) -> i64
    if index < 0 then return 0 end if
    if index >= length then return 0 end if
    if index < 12 then return (query >> (index * 5)) & 31 end if
    return (query_tail >> ((index - 12) * 5)) & 31
end fn

pub fn exec_anomalous_oculus_palette_query_char(index: i64) -> i64
    let code = exec_anomalous_oculus_palette_query_token(index)
    if code == 0 then return 0 end if
    if code == 27 then return 32 end if
    if code == 28 then return query_symbol end if
    return code + 64
end fn

fn exec_anomalous_oculus_palette_key_prefix() -> i64
    if exec_anomalous_oculus_palette_query_char(0) != 75 then return 0 end if
    if exec_anomalous_oculus_palette_query_char(1) != 69 then return 0 end if
    if exec_anomalous_oculus_palette_query_char(2) != 89 then return 0 end if
    if exec_anomalous_oculus_palette_query_char(3) != 32 then return 0 end if
    return 1
end fn

pub fn exec_anomalous_oculus_palette_key_pending() -> i64
    if length != 4 then return 0 end if
    return exec_anomalous_oculus_palette_key_prefix()
end fn

pub fn exec_anomalous_oculus_palette_query_edit(key: i64)
    if key == 8 then
        if length == 0 then return end if
        length = length - 1
        let one: i64 = 1
        if length < 12 then query = query & ((one << (length * 5)) - 1)
        else query_tail = query_tail & ((one << ((length - 12) * 5)) - 1) end if
        return
    end if
    if length >= 24 then return end if
    let mut code = exec_anomalous_oculus_palette_token(key)
    if code == 0 then
        if exec_anomalous_oculus_palette_key_pending() == 0 then return end if
        # Slash, digits and backtick use their unshifted base symbols.
        if key != 96 then
            if key < 47 then return end if
            if key > 57 then return end if
        end if
        query_symbol = key
        code = 28
    end if
    if code == 27 then
        if length == 0 then return end if
        if exec_anomalous_oculus_palette_query_token(length - 1) == 27 then return end if
    end if
    if length < 12 then query = query + (code << (length * 5))
    else query_tail = query_tail + (code << ((length - 12) * 5)) end if
    length = length + 1
end fn

pub fn exec_anomalous_oculus_palette_query_size() -> i64
    return length
end fn

pub fn exec_anomalous_oculus_palette_settings_action(action: i64) -> i64
    if action >= action_category_appearance then
        if action <= action_theme then return 1 end if
    end if
    if action >= action_canvas then
        if action <= action_source_field then return 1 end if
    end if
    if action == canvas_motion then return 1 end if
    if action == drawer_settings then return 1 end if
    if action == reset_bindings then return 1 end if
    return 0
end fn

fn exec_anomalous_oculus_palette_keywords(action: i64) -> text
    if action == atoma_status then return "agent connection" end if
    if action == action_category_display then return "screen resolution refresh output monitor adapter edid" end if
    if action == action_category_shortcuts then return "hotkeys bindings remap keys" end if
    if action == action_category_appearance then return "personalization colors" end if
    if action == action_theme then return "dark light colors appearance" end if
    if action == action_canvas then return "wallpaper background appearance" end if
    if action == action_source_plain then return "solid canvas" end if
    if action == action_source_field then return "shader animated canvas background" end if
    if action == canvas_motion then return "animation particles drift ripple effects" end if
    if action == drawer_settings then return "edge position anchor slide panel" end if
    if action == reset_bindings then return "restore default bindings" end if
    if action == action_settings then return "preferences configure" end if
    if action == action_activity then return "status input events" end if
    if action == action_reactor then return "open applications modules atoms" end if
    if action == action_shapes then return "data cards" end if
    if action == action_across then return "horizontal side by side" end if
    if action == action_down then return "vertical stack" end if
    if action == action_stage then return "maximize focus" end if
    if action == action_collapse then return "collapse split" end if
    if action == snap_toggle then return "align edges" end if
    if action == history_undo then return "history" end if
    if action == history_redo then return "history" end if
    if action == drawer_toggle then return "open side panel" end if
    if action == desk_list then return "switch tabs" end if
    if action == wiring_layer then return "connections input routes" end if
    if action == explore_unibar then return "tooltips toolbar" end if
    return ""
end fn

# Compare a slice of the folded query directly with immutable catalogue
# text. The field ends at its NUL, including for a partial match.
fn exec_anomalous_oculus_palette_contains(field: text, start: i64, stop: i64) -> i64
    let mut pos: i64 = 0
    while pos < 96 do
        let mut i = start
        while i < stop do
            let byte = exec_anomalous_oculus_text_octet(field, pos + i - start)
            if byte == 0 then return 0 end if
            if exec_anomalous_oculus_palette_token(byte) != exec_anomalous_oculus_palette_query_token(i) then break end if
            i = i + 1
        end while
        if i == stop then return 1 end if
        pos = pos + 1
    end while
    return 0
end fn

# Return the requested base key, zero for an explicitly cleared row or
# -1 for an ordinary text query. Trailing space is already trimmed.
fn exec_anomalous_oculus_palette_key_filter(size: i64) -> i64
    if size == 7 then
        if exec_anomalous_oculus_palette_contains("unbound", 0, size) == 1 then return 0 end if
    end if
    if size != 5 then return -1 end if
    if exec_anomalous_oculus_palette_key_prefix() == 0 then return -1 end if
    let key = exec_anomalous_oculus_palette_query_char(4)
    if key >= 65 then
        if key <= 90 then return key + 32 end if
    end if
    return key
end fn

# Stable ranks follow Dimension. Zero excludes a row.
pub fn exec_anomalous_oculus_command_rank(action: i64) -> i64
    let mut size = length
    if exec_anomalous_oculus_palette_query_token(size - 1) == 27 then size = size - 1 end if
    if size == 0 then return 3 end if
    let key = exec_anomalous_oculus_palette_key_filter(size)
    if key >= 0 then
        # Search all modifier variants, but never treat a command that
        # has no editable slot as an unbound shortcut.
        let slot = exec_anomalous_oculus_shortcut_index(action)
        if slot < 0 then return 0 end if
        if exec_anomalous_oculus_shortcut_key(slot) == key then return 3 end if
        return 0
    end if
    let name = exec_anomalous_oculus_command_title(action)
    let mut i: i64 = 0
    while i < size do
        if exec_anomalous_oculus_palette_token(exec_anomalous_oculus_text_octet(name, i)) != exec_anomalous_oculus_palette_query_token(i) then break end if
        i = i + 1
    end while
    if i == size then
        if exec_anomalous_oculus_text_octet(name, size) == 0 then return 1 end if
        return 2
    end if
    let mut start: i64 = 0
    while start < size do
        let mut stop = start
        while stop < size do
            if exec_anomalous_oculus_palette_query_token(stop) == 27 then break end if
            stop = stop + 1
        end while
        if exec_anomalous_oculus_palette_contains(name, start, stop) == 0 then
            if exec_anomalous_oculus_palette_contains(exec_anomalous_oculus_command_category(action), start, stop) == 0 then
                if exec_anomalous_oculus_palette_contains(exec_anomalous_oculus_palette_keywords(action), start, stop) == 0 then return 0 end if
            end if
        end if
        start = stop + 1
    end while
    return 3
end fn

pub fn exec_anomalous_oculus_command_matches(action: i64) -> i64
    if exec_anomalous_oculus_command_rank(action) == 0 then return 0 end if
    return 1
end fn

pub fn exec_anomalous_oculus_command_category(action: i64) -> text
    if exec_anomalous_oculus_palette_settings_action(action) == 1 then return "SETTINGS" end if
    if action == action_settings then return "SYSTEM" end if
    if action == action_commands then return "SYSTEM" end if
    if action == atoma_status then return "SYSTEM" end if
    if action <= action_collapse then return "ARRANGEMENT" end if
    if action == history_undo then return "ARRANGEMENT" end if
    if action == history_redo then return "ARRANGEMENT" end if
    if action == snap_toggle then return "ARRANGEMENT" end if
    if action == action_next_shape then return "CARDS" end if
    if action == action_activity then return "SYSTEM" end if
    if action == action_reactor then return "ATOMS" end if
    if action == action_shapes then return "CARDS" end if
    if action == action_quit then return "SYSTEM" end if
    if action >= first_atom then
        if action <= last_atom then return "ATOMS" end if
    end if
    return "DESKTOP"
end fn

pub fn exec_anomalous_oculus_command_detail(action: i64) -> text
    if action == atoma_status then return "Check the default agent's connection." end if
    if action == action_commands then return "Search the commands on this desk." end if
    if action == explore_unibar then return "Left or Right to browse, Tab for the related action." end if
    if action == action_across then return "Divide the selected region left and right." end if
    if action == action_down then return "Divide the selected region top and bottom." end if
    if action == action_stage then return "Give the selected card the full desk." end if
    if action == action_collapse then return "Release the cards from their arrangement." end if
    if action == action_next_shape then return "Move focus to the other card." end if
    if action == action_home then return "Set the stage aside or bring it back." end if
    if action == action_activity then return "Inspect live keyboard and pointer activity." end if
    if action == action_settings then return "Personalize the desktop and its controls." end if
    if action == action_category_appearance then return "Theme, backdrop and canvas effects." end if
    if action == action_category_shortcuts then return "Browse, change or reset key assignments." end if
    if action == action_category_display then return "Adapter, renderer and current output." end if
    if action == action_theme then return "Switch between light and dark." end if
    if action == action_reactor then return "Place an instrument on this desk." end if
    if action == action_shapes then return "See which shapes belong to the active desk." end if
    if action == action_canvas then return "Choose a theme and a background." end if
    if action == action_source_plain then return "Use the Lambda field with a soft vignette." end if
    if action == action_source_field then return "Draw a field that responds to the pointer." end if
    if action == canvas_motion then
        if canvas_live == 1 then return "Hold the particle field in place." end if
        return "Let the particle field drift and ripple on click."
    end if
    if action == action_quit then return "End this session and return to the shell." end if
    if action == history_undo then return "Restore this desk before the last edit." end if
    if action == history_redo then return "Reapply the last edit on this desk." end if
    if action == snap_toggle then return "Toggle alignment to the neighbouring card." end if
    if action == desktop_layer then return "Return to the cards on this desk." end if
    if action == wiring_layer then return "Inspect the inputs behind the live cards." end if
    if action == desk_list then return "Switch between this session's desks." end if
    if action == drawer_toggle then return "Open your desktop tools." end if
    if action == drawer_settings then return "Choose an edge, position and slide animation." end if
    if action == reset_bindings then return "Restore all default shortcuts." end if
    if action == workspace_tab then return "Switch to the Workspace desk." end if
    if action == input_tab then return "Switch to the Input desk." end if
    if action == first_atom then return "Measure the current card against the display." end if
    if action == first_atom + 1 then return "Count delivered input events." end if
    if action == first_atom + 2 then return "Track the pointer across the surface." end if
    if action == last_atom then return "Inspect the last make code and modifiers." end if
    return ""
end fn
