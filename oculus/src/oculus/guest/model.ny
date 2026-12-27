# Commands specific to the built-in desks supplement the shared catalogue.
module oculus.guest.model
import oculus.lambda.desk_actions
import oculus.guest.draw

pub const workspace_tab: i64 = 20
pub const input_tab: i64 = 21
pub const first_atom: i64 = 22
pub const last_atom: i64 = 25
pub const reset_bindings: i64 = 26
pub const dismiss: i64 = 27
pub const first_card: i64 = 28
pub const second_card: i64 = 29
pub const bind_start: i64 = 30
pub const binding_count: i64 = 9

pub fn title(action: i64) -> text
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
pub fn scan_letter(raw: i64) -> i64
    let code = raw & 255
    if code < 16 then return 0 end if
    if code <= 25 then return octet("qwertyuiop", code - 16) end if
    if code < 30 then return 0 end if
    if code <= 38 then return octet("asdfghjkl", code - 30) end if
    if code < 44 then return 0 end if
    if code <= 50 then return octet("zxcvbnm", code - 44) end if
    if code == 57 then return 32 end if
    return 0
end fn

# Each populated slot is a replacement letter. Modifiers stay with the
# command, and dispatch, collision checks and painted keycaps share this map.
let* overrides: i64 = 0

pub fn binding_action(index: i64) -> i64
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

pub fn binding_key(index: i64) -> i64
    let custom = (overrides >> (5 * index)) & 31
    if custom != 0 then return custom + 96 end if
    return desk_key(binding_action(index))
end fn

pub fn resolve(key: i64, mods: i64) -> i64
    let mut i: i64 = 0
    while i < binding_count do
        if binding_key(i) == key then
            let action = binding_action(i)
            if desk_mods(action) == mods then return action end if
        end if
        i = i + 1
    end while
    return 0
end fn

pub fn rebind(index: i64, key: i64) -> i64
    if index < 0 then return 0 end if
    if index >= binding_count then return 0 end if
    if key < 97 then return 0 end if
    if key > 122 then return 0 end if
    let action = binding_action(index)
    let existing = resolve(key, desk_mods(action))
    if existing != 0 then
        if existing != action then return 0 end if
    end if
    let shift = 5 * index
    let previous = (overrides >> shift) & 31
    overrides = overrides - (previous << shift) + ((key - 96) << shift)
    return 1
end fn

pub fn reset_keys()
    overrides = 0
end fn

# Twelve 5-bit characters keep the substring filter inside one scalar.
let* query: i64 = 0
let* length: i64 = 0

fn token(key: i64) -> i64
    if key == 32 then return 27 end if
    if key >= 97 then
        if key <= 122 then return key - 96 end if
    end if
    if key >= 65 then
        if key <= 90 then return key - 64 end if
    end if
    return 0
end fn

pub fn clear_query()
    query = 0
    length = 0
end fn

pub fn edit_query(key: i64)
    if key == 8 then
        if length == 0 then return end if
        query = query >> 5
        length = length - 1
        return
    end if
    let code = token(key)
    if code == 0 then return end if
    if length >= 12 then return end if
    query = (query << 5) + code
    length = length + 1
end fn

pub fn query_size() -> i64
    return length
end fn

pub fn query_char(index: i64) -> i64
    let code = (query >> (5 * (length - index - 1))) & 31
    if code == 27 then return 32 end if
    return code + 64
end fn

pub fn matches(action: i64) -> i64
    if length == 0 then return 1 end if
    let name = title(action)
    let mask = (1 << (5 * length)) - 1
    let mut word: i64 = 0
    let mut i: i64 = 0
    while i < 96 do
        let key = octet(name, i)
        if key == 0 then return 0 end if
        word = ((word & (mask >> 5)) << 5) + token(key)
        if word == query then return 1 end if
        i = i + 1
    end while
    return 0
end fn
