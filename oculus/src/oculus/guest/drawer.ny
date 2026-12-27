# Freestanding projection of the Dimension desk placement contract.
# Positions use permille of the whole edge. Never replace the user's
# requested edge and anchor with the folded presentation.
module oculus.guest.drawer

pub const drawer_left: i64 = 0
pub const drawer_right: i64 = 1
pub const drawer_top: i64 = 2
pub const drawer_bottom: i64 = 3
pub const drawer_width: i64 = 288
pub const drawer_height: i64 = 252
pub const drawer_slot: i64 = 874
pub const drawer_steps: i64 = 5
pub const drawer_map_x: i64 = 224
pub const drawer_map_y: i64 = 265
pub const drawer_map_width: i64 = 256
pub const drawer_map_height: i64 = 192

let* requested_edge: i64 = 1
let* requested_anchor: i64 = 750
let* slide: i64 = 1
let* step: i64 = 5

pub fn exec_anomalous_oculus_drawer_edge() -> i64
    return requested_edge
end fn

pub fn exec_anomalous_oculus_drawer_anchor() -> i64
    return requested_anchor
end fn

pub fn exec_anomalous_oculus_drawer_motion() -> i64
    return slide
end fn

pub fn exec_anomalous_oculus_drawer_move(edge: i64, anchor: i64) -> i64
    if edge < drawer_left then return 0 end if
    if edge > drawer_bottom then return 0 end if
    if anchor < 0 then return 0 end if
    if anchor > 1000 then return 0 end if
    requested_edge = edge
    requested_anchor = anchor
    step = drawer_steps
    return 1
end fn

pub fn exec_anomalous_oculus_drawer_motion_toggle()
    slide = 1 - slide
    step = drawer_steps
end fn

pub fn exec_anomalous_oculus_drawer_folded() -> i64
    if requested_edge == drawer_top then return 1 end if
    if requested_edge == drawer_bottom then return 0 end if
    if requested_anchor < 500 then return 1 end if
    return 0
end fn

fn exec_anomalous_oculus_drawer_clamp(value: i64, maximum: i64) -> i64
    if value < 0 then return 0 end if
    if value > maximum then return maximum end if
    return value
end fn

# Project a drag onto the nearest edge of the quarter-size desk. Compare
# distances before clamping so that dragging past an edge keeps it selected.
pub fn exec_anomalous_oculus_drawer_place_at(px: i64, py: i64)
    let x = px - drawer_map_x
    let y = py - drawer_map_y
    let mut edge = drawer_left
    let mut distance = x
    if drawer_map_width - x < distance then
        edge = drawer_right
        distance = drawer_map_width - x
    end if
    if y < distance then
        edge = drawer_top
        distance = y
    end if
    if drawer_map_height - y < distance then edge = drawer_bottom end if
    let mut anchor = (y * 1000 + drawer_map_height / 2) / drawer_map_height
    if edge >= drawer_top then anchor = (x * 1000 + drawer_map_width / 2) / drawer_map_width end if
    let moved = exec_anomalous_oculus_drawer_move(edge, exec_anomalous_oculus_drawer_clamp(anchor, 1000))
end fn

pub fn exec_anomalous_oculus_drawer_handle_x() -> i64
    if exec_anomalous_oculus_drawer_folded() == 1 then return drawer_slot end if
    if requested_edge == drawer_left then return 14 end if
    if requested_edge == drawer_right then return 1010 end if
    return 14 + exec_anomalous_oculus_drawer_clamp(requested_anchor * 1024 / 1000 - 14, 996)
end fn

pub fn exec_anomalous_oculus_drawer_handle_y() -> i64
    if exec_anomalous_oculus_drawer_folded() == 1 then return 16 end if
    if requested_edge == drawer_bottom then return 754 end if
    return 14 + exec_anomalous_oculus_drawer_clamp(requested_anchor * 768 / 1000 - 14, 740)
end fn

pub fn exec_anomalous_oculus_drawer_begin()
    step = drawer_steps
    if slide == 0 then return end if
    if exec_anomalous_oculus_drawer_folded() == 0 then step = 1 end if
end fn

pub fn exec_anomalous_oculus_drawer_pending() -> i64
    if step < drawer_steps then return 1 end if
    return 0
end fn

pub fn exec_anomalous_oculus_drawer_advance()
    if step < drawer_steps then step = step + 1 end if
end fn

pub fn exec_anomalous_oculus_drawer_finish()
    step = drawer_steps
end fn

# Quadratic ease-out. Each visible frame follows an idle opportunity,
# independent of the particle field's clock and reduced-motion preference.
fn exec_anomalous_oculus_drawer_hidden(size: i64) -> i64
    let remaining = drawer_steps - step
    return size * remaining * remaining / (drawer_steps * drawer_steps)
end fn

pub fn exec_anomalous_oculus_drawer_x() -> i64
    if exec_anomalous_oculus_drawer_folded() == 1 then return drawer_slot - drawer_width / 2 end if
    if requested_edge == drawer_left then return 0 - exec_anomalous_oculus_drawer_hidden(drawer_width) end if
    if requested_edge == drawer_right then return 1024 - drawer_width + exec_anomalous_oculus_drawer_hidden(drawer_width) end if
    return exec_anomalous_oculus_drawer_clamp(exec_anomalous_oculus_drawer_handle_x() - drawer_width / 2, 1024 - drawer_width)
end fn

pub fn exec_anomalous_oculus_drawer_y() -> i64
    if exec_anomalous_oculus_drawer_folded() == 1 then return 33 end if
    if requested_edge == drawer_bottom then return 768 - drawer_height + exec_anomalous_oculus_drawer_hidden(drawer_height) end if
    return exec_anomalous_oculus_drawer_clamp(exec_anomalous_oculus_drawer_handle_y() - drawer_height / 2, 768 - drawer_height)
end fn
