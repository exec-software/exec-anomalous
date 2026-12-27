# The free Uniscreen stores a card as four ten-bit pixel coordinates.
# Its stage, split and Wiring projections never write back to this record.
module oculus.guest.card

pub const card_min_width: i64 = 235
pub const card_min_height: i64 = 230
pub const card_grip: i64 = 36
const card_left: i64 = 8
const card_top: i64 = 56
const card_right: i64 = 1016
const card_bottom: i64 = 712

pub fn exec_anomalous_oculus_card_bounds(x: i64, y: i64, w: i64, h: i64) -> i64
    return x + (y << 10) + (w << 20) + (h << 30)
end fn

pub fn exec_anomalous_oculus_card_x(box: i64) -> i64
    return box & 1023
end fn

pub fn exec_anomalous_oculus_card_y(box: i64) -> i64
    return (box >> 10) & 1023
end fn

pub fn exec_anomalous_oculus_card_width(box: i64) -> i64
    return (box >> 20) & 1023
end fn

pub fn exec_anomalous_oculus_card_height(box: i64) -> i64
    return (box >> 30) & 1023
end fn

fn exec_anomalous_oculus_card_limit(value: i64, low: i64, high: i64) -> i64
    if value < low then return low end if
    if value > high then return high end if
    return value
end fn

# Always take the displacement from the original press. A clamped preview
# can be reversed without a jump, even after crossing the opposite corner.
pub fn exec_anomalous_oculus_card_resize(box: i64, dx: i64, dy: i64) -> i64
    let x = exec_anomalous_oculus_card_x(box)
    let y = exec_anomalous_oculus_card_y(box)
    let w = exec_anomalous_oculus_card_limit(exec_anomalous_oculus_card_width(box) + dx, card_min_width, card_right - x)
    let h = exec_anomalous_oculus_card_limit(exec_anomalous_oculus_card_height(box) + dy, card_min_height, card_bottom - y)
    return exec_anomalous_oculus_card_bounds(x, y, w, h)
end fn

pub fn exec_anomalous_oculus_card_move(box: i64, peer: i64, dx: i64, dy: i64, snap: i64) -> i64
    if dx == 0 then
        if dy == 0 then return box end if
    end if
    let mut x = exec_anomalous_oculus_card_x(box) + dx
    let mut y = exec_anomalous_oculus_card_y(box) + dy
    let w = exec_anomalous_oculus_card_width(box)
    let h = exec_anomalous_oculus_card_height(box)
    if snap != 0 then
        let after = exec_anomalous_oculus_card_x(peer) + exec_anomalous_oculus_card_width(peer)
        let before = exec_anomalous_oculus_card_x(peer) - w
        if (x - after) * (x - after) < 144 then x = after
        else if (x - before) * (x - before) < 144 then x = before end if
        let vertical = y - exec_anomalous_oculus_card_y(peer)
        if vertical * vertical <= 144 then y = exec_anomalous_oculus_card_y(peer) end if
    end if
    return exec_anomalous_oculus_card_bounds(
        exec_anomalous_oculus_card_limit(x, card_left, card_right - w),
        exec_anomalous_oculus_card_limit(y, card_top, card_bottom - h), w, h)
end fn
