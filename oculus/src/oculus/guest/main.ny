module oculus.guest.main
import oculus.guest.draw
import oculus.guest.paint
import oculus.guest.model
import oculus.lambda.desk_actions
import oculus.lattice.stage_edges
import vesper.radeon

@interop("host")
fn guest_input() -> i64
end fn
@interop("host")
fn guest_present() -> i64
end fn
@interop("host")
fn guest_display_word(index: i64) -> i64
end fn

let* desk: i64 = 0
let* layout: i64 = 0
let* selected: i64 = 0
let* left_kind: i64 = 0
let* right_kind: i64 = 1
let* other_layout: i64 = 0
let* other_selected: i64 = 0
let* other_left: i64 = 2
let* other_right: i64 = 3
let* surface: i64 = 0
let* particles: i64 = 1
let* px: i64 = 512
let* py: i64 = 384
let* events: i64 = 0
let* last_code: i64 = 0
let* hovered: i64 = 0
let* pressed: i64 = 0
let* holding: i64 = 0
let* choice: i64 = 0
let* choices: i64 = 0
let* chosen: i64 = 0
let* editing: i64 = 0
let* conflict: i64 = 0
let* running: i64 = 1
let* adapter: i64 = 0

# Each desk owns a composition. The inlay, pointer and preferences
# belong to the one Uniscreen above them.
let* home: i64 = 0
let* other_home: i64 = 0
let* left_pos: i64 = 195 * 1024 + 62
let* right_pos: i64 = 195 * 1024 + 532
let* other_left_pos: i64 = 195 * 1024 + 62
let* other_right_pos: i64 = 195 * 1024 + 532
let* anchor_x: i64 = 0
let* anchor_y: i64 = 0

fn free_desk() -> i64
    if layout == 0 then return 1 end if
    return home
end fn

fn position(index: i64) -> i64
    let mut pos = left_pos
    if index == 1 then pos = right_pos end if
    if pressed != first_card + index then return pos end if
    let mut x = pos % 1024 + px - anchor_x
    let mut y = pos / 1024 + py - anchor_y
    if x < 8 then x = 8 end if
    if x > 586 then x = 586 end if
    if y < 56 then y = 56 end if
    if y > 314 then y = 314 end if
    return y * 1024 + x
end fn

fn switch_desk()
    desk = 1 - desk
    let old_home = home
    let old_layout = layout
    let old_selected = selected
    let a = left_kind
    let b = right_kind
    let l = left_pos
    let r = right_pos
    left_pos = other_left_pos
    right_pos = other_right_pos
    other_left_pos = l
    other_right_pos = r
    home = other_home
    layout = other_layout
    selected = other_selected
    left_kind = other_left
    right_kind = other_right
    other_home = old_home
    other_layout = old_layout
    other_selected = old_selected
    other_left = a
    other_right = b
end fn

fn open_inlay(next: i64)
    surface = next
    choice = 0
    editing = 0
    conflict = 0
    pressed = 0
    clear_query()
end fn

fn place(kind: i64)
    if selected == 0 then
        if right_kind == kind then right_kind = left_kind end if
        left_kind = kind
    else
        if left_kind == kind then left_kind = right_kind end if
        right_kind = kind
    end if
end fn

fn invoke(action: i64)
    if action == 0 then return end if
    if action >= bind_start then
        editing = action - bind_start + 1
        choice = editing - 1
        conflict = 0
        return
    end if
    let previous = surface
    open_inlay(0)
    if action == dismiss then return end if
    if action == previous then return end if
    if action == action_quit then running = 0
    else if action == action_home then
        if layout != 0 then home = 1 - home end if
    else if action == workspace_tab then
        if desk != 0 then switch_desk() end if
    else if action == input_tab then
        if desk != 1 then switch_desk() end if
    else if action == action_theme then flip_theme()
    else if action == action_source_plain then particles = 0
    else if action == action_source_field then particles = 1
    else if action == reset_bindings then
        reset_keys()
        open_inlay(action_category_shortcuts)
    else if action >= first_atom then
        if action == first_card then selected = 0
        else if action == second_card then selected = 1
        else place(action - first_atom) end if
    else if action <= action_next_shape then
        if action != action_next_shape then home = 0 end if
        if action == action_collapse then layout = 0
        else if action == action_across then layout = 1
        else if action == action_down then layout = 2
        else if action == action_stage then layout = 3
        else selected = 1 - selected end if
    else
        open_inlay(action)
    end if
    if previous == action_category_appearance then
        if action == action_theme then open_inlay(previous) end if
        if action == action_source_plain then open_inlay(previous) end if
        if action == action_source_field then open_inlay(previous) end if
    end if
end fn

fn keyboard(raw: i64)
    let code = raw & 127
    let key = scan_letter(raw)
    let mods = (raw >> 8) & 7
    let capture = pressed
    pressed = 0
    if editing != 0 then
        if code == 1 then
            editing = 0
            conflict = 0
        else if key >= 97 then
            conflict = 1 - rebind(editing - 1, key)
            if conflict == 0 then editing = 0 end if
        end if
        return
    end if
    if code == 1 then
        if capture != 0 then return end if
        if surface != 0 then open_inlay(0)
        else if home != 0 then home = 0
        else layout = 0 end if
        return
    end if
    if surface != 0 then
        if code == 28 then invoke(chosen)
        else if code == 72 then
            if choices > 0 then choice = (choice + choices - 1) % choices end if
        else if code == 80 then
            if choices > 0 then choice = (choice + 1) % choices end if
        else if surface == action_commands then
            if code == 14 then edit_query(8)
            else if mods <= 1 then edit_query(key) end if
            choice = 0
        else
            let action = resolve(key, mods)
            if action != action_quit then invoke(action) end if
        end if
        return
    end if
    if mods == 3 then
        if key == 112 then invoke(action_commands) end if
        return
    end if
    if raw == 199 then invoke(action_home)
    else if code == 15 then switch_desk()
    else if code == 28 then invoke(action_stage)
    else if code == 75 then selected = 0
    else if code == 77 then selected = 1
    else invoke(resolve(key, mods)) end if
end fn

# Register regions in paint order. A new layer masks all lower hits.
fn region(x: i64, y: i64, w: i64, h: i64, action: i64)
    if px < x then return end if
    if py < y then return end if
    if px >= x + w then return end if
    if py >= y + h then return end if
    hovered = action
end fn

# Use the same radius for a card's visible edge and its pointer capture.
fn card_region(x: i64, y: i64, w: i64, h: i64, action: i64)
    let mut dx = px - x
    let mut dy = py - y
    if dx >= w / 2 then dx = w - 1 - dx end if
    if dy >= h / 2 then dy = h - 1 - dy end if
    if dx < 16 then
        if dy < 16 then
            let u = 31 - dx * 2
            let v = 31 - dy * 2
            if u * u + v * v > 1024 then return end if
        end if
    end if
    region(x, y, w, h, action)
end fn

# A deterministic plane of connected vertices. The pointer attracts nearby
# points. No new frames are requested while the guest is idle.
fn vertex(col: i64, row: i64) -> i64
    let u = col * 98 + (row * 71 + col * 29) % 69 - 20
    let v = 65 + row * 94 + (row * 17 + col * 37) % 67
    let dx = px - u
    let dy = py - v
    let distance = (dx * dx + dy * dy) / 450
    let x = u + dx * 5 / (distance + 10)
    let y = v + dy * 5 / (distance + 10)
    return y * 2048 + x + 64
end fn

fn connect(a: i64, b: i64, colour: i64)
    stroke(a % 2048 - 64, a / 2048, b % 2048 - 64, b / 2048, colour)
end fn

fn canvas()
    layer(0, 48, 1024, 720, 255)
    box(0, 0, 1024, 768, field())
    if particles == 0 then return end if
    let mut fine: i64 = 0x242f3c
    let mut edge: i64 = 0x593a29
    if light() == 1 then
        fine = 0xd8d6d2
        edge = 0xd2b098
    end if
    let mut band: i64 = 0
    while band < 32 do
        let mut shade = 0x10141b + (31 - band) / 3 * 0x010202
        if light() == 1 then shade = 0xe9e7e2 + (31 - band) / 3 * 0x010101 end if
        box(0, 48 + band * 23, 1024, 23, shade)
        band = band + 1
    end while
    let mut row: i64 = 0
    while row < 8 do
        let mut col: i64 = 0
        while col < 12 do
            let point = vertex(col, row)
            let mut colour = fine
            if (row + col * 3) % 7 == 1 then colour = edge end if
            if col > 0 then connect(point, vertex(col - 1, row), colour) end if
            if row > 0 then
                connect(point, vertex(col, row - 1), fine)
                if col % 2 == 0 then connect(point, vertex(col + 1, row - 1), fine) end if
            end if
            let mut dot = rule()
            if colour == edge then dot = accent() end if
            rounded(point % 2048 - 66, point / 2048 - 2, 5, 5, 2, dot)
            col = col + 1
        end while
        row = row + 1
    end while
end fn

fn card(index: i64, x: i64, y: i64, w: i64, h: i64)
    let mut kind = left_kind
    if index == 1 then kind = right_kind end if
    let mut edge = rule()
    if index == selected then edge = accent() end if
    card_region(x, y, w, h, first_card + index)
    elevation(x, y, w, h)
    let mut opacity: i64 = 255
    if pressed == first_card + index then opacity = 220 end if
    layer(x, y, w, h, opacity)
    rounded(x, y, w, h, 16, rule())
    rounded(x + 1, y + 1, w - 2, h - 2, 15, panel())
    rounded(x + 24, y, 72, 3, 1, edge)
    # Keep the scalar calls in registers. The pinned backend can emit
    # SIMD stack copies for wider signatures, unavailable on guest entry.
    if kind == 0 then paint_geometry(x, y, w, h)
    else if kind == 1 then paint_session(x, y, w, h, events)
    else if kind == 2 then paint_pointer(x, y, w, h, px, py)
    else if kind == 3 then paint_keyboard(x, y, w, h, last_code) end if
end fn

fn composition()
    if free_desk() == 1 then
        let mut front = selected
        if pressed == first_card then front = 0 end if
        if pressed == second_card then front = 1 end if
        let back = position(1 - front)
        let top = position(front)
        card(1 - front, back % 1024, back / 1024, 430, 398)
        card(front, top % 1024, top / 1024, 430, 398)
        return
    end if
    if layout == 3 then
        card(selected, 46, 94, 932, 604)
        return
    end if
    let mut i: i64 = 0
    while i < 2 do
        if layout == 1 then
            let l = stage_edge(0, 1024, 2, i)
            let r = stage_edge(0, 1024, 2, i + 1)
            card(i, l + 16, 74, r - l - 32, 636)
        else if layout == 2 then
            let t = stage_edge(64, 648, 2, i)
            let b = stage_edge(64, 648, 2, i + 1)
            card(i, 46, t + 10, 932, b - t - 20)
        end if
        i = i + 1
    end while
end fn

fn keycap(action: i64, right: i64, y: i64)
    if desk_key(action) == 0 then return end if
    let mut i: i64 = 0
    while i < binding_count do
        if binding_action(i) == action then
            if desk_mods(action) == 2 then label(right - 66, y + 4, 1, dim(), "CTRL +") end if
            rounded(right - 23, y - 5, 23, 24, 5, rule())
            rounded(right - 22, y - 4, 21, 22, 4, panel())
            letter(right - 16, y, 2, ink(), binding_key(i) - 32)
            return
        end if
        i = i + 1
    end while
end fn

fn tool(x: i64, action: i64)
    region(x - 20, 0, 40, 48, action)
    let mut c = dim()
    if py < 48 then
        if hovered == action then
            rounded(x - 18, 6, 36, 36, 9, field())
            c = ink()
        end if
    end if
    if surface == action then c = accent() end if
    if action == action_home then
        if home == 1 then c = accent() end if
        border(x - 10, 14, 9, 9, c)
        border(x + 2, 14, 9, 9, c)
        border(x - 10, 26, 9, 9, c)
        box(x + 2, 26, 9, 9, accent())
    else if action == action_across then
        if layout == 1 then
            if home == 0 then c = accent() end if
        end if
        border(x - 10, 15, 21, 18, c)
        box(x, 15, 1, 18, c)
    else if action == action_down then
        if layout == 2 then
            if home == 0 then c = accent() end if
        end if
        border(x - 10, 15, 21, 18, c)
        box(x - 10, 23, 21, 1, c)
    else if action == action_stage then
        if layout == 3 then
            if home == 0 then c = accent() end if
        end if
        corners(x - 10, 15, 21, 18, c)
        box(x - 4, 21, 9, 6, c)
    else if action == action_collapse then
        stroke(x - 7, 17, x + 7, 31, c)
        stroke(x + 7, 17, x - 7, 31, c)
    else if action == action_activity then
        stroke(x - 12, 25, x - 6, 25, c)
        stroke(x - 6, 25, x - 2, 14, c)
        stroke(x - 2, 14, x + 2, 33, c)
        stroke(x + 2, 33, x + 6, 22, c)
        stroke(x + 6, 22, x + 11, 22, c)
    else if action == action_commands then
        stroke(x - 9, 16, x - 2, 23, c)
        stroke(x - 2, 23, x - 9, 30, c)
        box(x, 29, 10, 2, c)
    else if action == action_reactor then
        stroke(x - 10, 29, x, 13, c)
        stroke(x, 13, x + 10, 29, c)
        stroke(x - 10, 29, x + 10, 29, c)
        box(x - 2, 12, 5, 5, accent())
        box(x - 11, 27, 5, 5, c)
        box(x + 7, 27, 5, 5, c)
    else if action == action_settings then
        let mut i: i64 = 0
        while i < 3 do
            let y = 16 + i * 8
            box(x - 10, y, 21, 1, c)
            box(x - 6 + i % 2 * 9, y - 2, 5, 5, c)
            i = i + 1
        end while
    end if
end fn

fn unibar()
    layer(0, 0, 1024, 48, 255)
    box(0, 0, 1024, 48, panel())
    box(0, 47, 1024, 1, rule())
    tool(26, action_home)
    box(51, 13, 1, 22, rule())
    tool(77, action_across)
    tool(119, action_down)
    tool(161, action_collapse)
    tool(203, action_stage)
    box(227, 13, 1, 22, rule())
    region(236, 0, 126, 48, action_shapes)
    let mut owner = left_kind
    if selected == 1 then owner = right_kind end if
    let mut colour = dim()
    if hovered == action_shapes then colour = accent() end if
    label(249, 17, 2, colour, title(first_atom + owner))
    let mut i: i64 = 0
    while i < 2 do
        let left = 371 + 141 * i
        region(left, 0, 141, 48, workspace_tab + i)
        let mut tone = dim()
        if desk == i then
            box(left + 8, 45, 125, 3, accent())
            tone = ink()
        end if
        if hovered == workspace_tab + i then tone = accent() end if
        label(left + 17 + 24 * i, 17, 2, tone, title(workspace_tab + i))
        i = i + 1
    end while
    tool(840, action_activity)
    box(867, 13, 1, 22, rule())
    tool(896, action_commands)
    tool(938, action_reactor)
    tool(986, action_settings)
    if py >= 48 then return end if
    if hovered < 1 then return end if
    if hovered > action_commands then return end if
    let mut left = px - 64
    if left < 8 then left = 8 end if
    if left > 832 then left = 832 end if
    layer(left, 54, 184, 36, 255)
    rounded(left, 54, 184, 36, 8, panel())
    rounded(left, 62, 3, 20, 1, accent())
    label(left + 12, 68, 1, ink(), title(hovered))
    keycap(hovered, left + 174, 65)
end fn

# A row is both a keyboard choice and a pointer target. Window the
# filtered catalogue around the keyboard cursor without allocating a list.
fn option(action: i64)
    let index = choices
    choices = choices + 1
    if index == choice then chosen = action end if
    let mut top: i64 = 0
    if surface == action_commands then top = choice / 9 * 9 end if
    if index < top then return end if
    if index >= top + 10 then return end if
    let mut y = 212 + (index - top) * 42
    if surface == action_commands then
        if index >= top + 9 then return end if
        y = y + 39
    end if
    region(252, y, 520, 40, action)
    if hovered == action then rounded(252, y, 520, 40, 7, field()) end if
    let mut target = action
    if action >= bind_start then target = binding_action(action - bind_start) end if
    let mut tone = ink()
    if index == choice then
        rounded(252, y, 520, 40, 7, field())
        rounded(252, y + 6, 3, 28, 1, accent())
        tone = accent()
    end if
    label(270, y + 13, 2, tone, title(target))
    keycap(target, 755, y + 13)
    if target == action_source_plain then
        if particles == 0 then box(744, y + 15, 10, 10, accent()) end if
    end if
    if target == action_source_field then
        if particles == 1 then box(744, y + 15, 10, 10, accent()) end if
    end if
end fn

fn palette()
    rounded(252, 189, 520, 46, 9, field())
    letter(267, 205, 2, accent(), 62)
    let mut i: i64 = 0
    if query_size() == 0 then label(297, 205, 2, dim(), "Find a command") end if
    while i < query_size() do
        letter(297 + i * 12, 205, 2, ink(), query_char(i))
        i = i + 1
    end while
    if i == 0 then box(292, 202, 2, 20, accent())
    else box(298 + i * 12, 202, 2, 20, accent()) end if
    let mut action: i64 = 1
    while action <= reset_bindings do
        let mut available: i64 = 1
        if action == action_commands then available = 0 end if
        if layout == 0 then
            if action == action_home then available = 0 end if
            if action == action_collapse then available = 0 end if
        end if
        if available == 1 then
            if matches(action) == 1 then option(action) end if
        end if
        action = action + 1
    end while
    number(721, 205, 2, dim(), choices)
    if choices == 0 then label(271, 273, 2, dim(), "No matches") end if
end fn

fn inspector()
    label(268, 216, 1, dim(), "DESK")
    label(268, 240, 3, ink(), title(workspace_tab + desk))
    label(268, 308, 1, dim(), "SHAPES")
    label(268, 333, 2, ink(), title(first_atom + left_kind))
    label(268, 373, 2, ink(), title(first_atom + right_kind))
    box(252, 332 + selected * 40, 3, 16, accent())
    label(268, 451, 1, dim(), "INPUT EVENTS")
    number(268, 475, 3, ink(), events)
    label(503, 451, 1, dim(), "POINTER X / Y")
    number(503, 475, 3, ink(), px)
    number(610, 475, 3, ink(), py)
    label(268, 542, 1, dim(), "LAST KEY MAKE CODE")
    number(268, 566, 3, ink(), last_code & 127)
end fn

fn display_settings()
    option(action_settings)
    rounded(269, 286, 184, 138, 10, rule())
    rounded(271, 288, 180, 134, 9, field())
    label(301, 348, 2, ink(), "1024 x 768")
    box(360, 424, 2, 12, dim())
    rounded(335, 436, 52, 3, 1, dim())
    label(489, 304, 1, dim(), "PCI ADAPTER")
    label(489, 325, 2, ink(), exec_anomalous_vesper_radeon_description(adapter))
    label(489, 378, 1, dim(), "DISPLAY FAMILIAR")
    label(489, 399, 2, ink(), "Vesper Radeon / probe")
    box(269, 474, 486, 1, rule())
    label(269, 502, 1, dim(), "RENDERER")
    label(406, 498, 2, ink(), "Oculus / CPU vectors")
    label(269, 548, 1, dim(), "SCANOUT")
    label(406, 544, 2, ink(), "Threshold framebuffer")
    label(269, 593, 1, dim(), "FIXED MODE    4:3    RGB8 ROWS")
end fn

fn inlay()
    hovered = dismiss
    region(224, 110, 576, 574, 0)
    elevation(224, 110, 576, 574)
    layer(224, 110, 576, 574, 255)
    rounded(224, 110, 576, 574, 16, rule())
    rounded(225, 111, 574, 572, 15, panel())
    rounded(252, 110, 72, 3, 1, accent())
    label(253, 143, 3, ink(), title(surface))
    region(732, 124, 51, 51, dismiss)
    stroke(749, 142, 765, 158, dim())
    stroke(749, 158, 765, 142, dim())
    choices = 0
    chosen = 0
    if surface == action_commands then palette()
    else if surface == action_settings then
        option(action_category_appearance)
        option(action_category_shortcuts)
        option(action_category_display)
        label(270, 424, 1, dim(), "CURRENT SESSION")
        label(270, 455, 2, ink(), "1024 x 768")
        if light() == 0 then label(270, 495, 2, ink(), "Dark")
        else label(270, 495, 2, ink(), "Light") end if
    else if surface == action_category_shortcuts then
        let mut i: i64 = 0
        while i < binding_count do
            option(bind_start + i)
            i = i + 1
        end while
        option(reset_bindings)
    else if surface == action_category_display then
        display_settings()
    else if surface == action_reactor then
        label(270, 186, 1, dim(), "PLACE IN SELECTED REGION")
        let mut item = first_atom
        while item <= last_atom do
            option(item)
            item = item + 1
        end while
        option(action_next_shape)
        option(action_shapes)
    else if surface == action_activity then inspector()
    else if surface == action_shapes then inspector()
    else
        option(action_theme)
        option(action_source_plain)
        option(action_source_field)
        if light() == 1 then label(270, 383, 2, ink(), "Light theme")
        else label(270, 383, 2, ink(), "Dark theme") end if
        label(270, 429, 1, dim(), "APPLIES TO BOTH DESKS FOR THIS SESSION")
    end if
    box(252, 639, 520, 1, rule())
    if conflict == 1 then label(254, 655, 1, accent(), "ALREADY BOUND    TRY ANOTHER LETTER    ESC CANCEL")
    else if editing != 0 then label(254, 655, 1, accent(), "PRESS A LETTER    ESC CANCEL")
    else if surface == action_category_shortcuts then label(254, 655, 1, dim(), "UP / DOWN   ENTER TO REMAP    ESC CLOSE    SESSION ONLY")
    else if choices == 0 then label(254, 655, 1, dim(), "ESC CLOSE")
    else label(254, 655, 1, dim(), "UP / DOWN   ENTER TO RUN    ESC CLOSE") end if
end fn

fn frame()
    hovered = 0
    canvas()
    composition()
    if surface == 0 then
        layer(334, 721, 356, 37, 246)
        rounded(334, 721, 356, 37, 12, panel())
        keycap(action_commands, 416, 733)
        label(426, 737, 1, ink(), "COMMANDS")
        label(501, 737, 1, dim(), "TAB  DESKS     ENTER  STAGE")
    else
        layer(0, 48, 1024, 720, 145)
        box(0, 48, 1024, 720, 0x060910)
        inlay()
    end if
    unibar()
    layer(px - 2, py - 2, 20, 28, 255)
    let mut colour = ink()
    if holding != 0 then colour = accent() end if
    let mut row: i64 = 0
    while row < 17 do
        box(px - 1, py + row, 3 + row * 2 / 3, 1, field())
        if row < 15 then box(px, py + row, 1 + row * 2 / 3, 1, colour) end if
        row = row + 1
    end while
    stroke(px + 5, py + 13, px + 9, py + 21, colour)
    stroke(px + 6, py + 13, px + 10, py + 21, colour)
    let done = guest_present()
end fn

fn pointer_event(raw: i64)
    let pos = raw % 1000000
    let next = raw / 1000000 - 1
    let previous = py * 1024 + px
    px = pos % 1024
    py = pos / 1024
    if next == holding then return end if
    # A button may arrive with motion. Recompute the painted target before
    # capture or release, even when both edges come in a single input burst.
    if previous != pos then frame() end if
    holding = next
    if holding == 1 then
        pressed = hovered
        anchor_x = px
        anchor_y = py
    else
        let target = pressed
        # Position previews are tentative until the original button is
        # released. Cancelling or changing desks leaves both records intact.
        if free_desk() == 1 then
            if target == first_card then left_pos = position(0) end if
            if target == second_card then right_pos = position(1) end if
        end if
        pressed = 0
        if target == hovered then invoke(target) end if
    end if
end fn

fn main() -> i64
    adapter = exec_anomalous_vesper_radeon_probe(guest_display_word(0), guest_display_word(1), guest_display_word(2), guest_display_word(3), guest_display_word(4), guest_display_word(5))
    while running == 1 do
        frame()
        let event = guest_input()
        events = events + 1
        if event < 0 then
            holding = 0
            last_code = 0
            open_inlay(0)
        else if event >= 1000000 then
            pointer_event(event)
        else
            last_code = event
            keyboard(event)
        end if
    end while
    return 0
end fn
