# Project Lambda's free desktop onto an Oculus output. Lambda owns the page,
# preview and permissions. Oculus keeps only the frame the user can point at.
module oculus.lambda.core

import nil.std.core
import nil.std.collections
import lambda.lattice.document
import lambda.lattice.operation
import lambda.surface.layout
import lambda.surface.desktop
import oculus.lambda.dock_adapter
import oculus.window.geometry
import oculus.compositor.clipping
import oculus.compositor.damage
import oculus.lattice.cell
import oculus.lattice.fraction
import oculus.lattice.resolve
import oculus.lattice.pointing
import oculus.lattice.present
import oculus.lattice.stage

pub struct core_frame
    bounds: rectangle
    revision: i32
    selected: i32
    staged: bool
    places: array<resolved_cell>
    refusal: text
end struct

# Lambda stores thousandths. Convert to the basis points used by the Matrix
# resolver before computing either edge. A card index belongs to this frame
# only. Its molecule handle survives a rebuild that renumbers the cards.
fn component(value: i32) -> fraction
    return fraction { basis: value * 10 }
end fn

pub fn project_core(desk: Desktop, bounds: rectangle) -> core_frame
    let mut frame = core_frame {
        bounds: bounds, revision: desk.page.revision, selected: desk.selected,
        staged: vec_length(desk.page.stage_cards) > 0, places: blank_places(), refusal: ""
    }
    if rectangle_is_empty(bounds) then
        frame.refusal = "empty output"
        return frame
    end if
    if card_count(desk.page) > cell_capacity then
        frame.refusal = "too many cards for one Oculus frame"
        return frame
    end if
    if check(desk.page) == false then
        frame.refusal = "invalid Lambda page"
        return frame
    end if
    let view = desktop_layout(desk)
    let count = vec_length(desk.page.stage_cards)
    if count > card_count(desk.page) then
        frame.refusal = "invalid stage membership"
        return frame
    end if
    let mut mode = stage_mode.Solo
    if desk.page.stage_mode == stage_split then
        mode = stage_mode.Paired
    else if desk.page.stage_mode == stage_pip then
        mode = stage_mode.Picture
    else if desk.page.stage_mode != stage_single then
        frame.refusal = "unknown stage mode"
        return frame
    end if

    # The stage is a view. Keep the card's original arena index even if the
    # stage reorders it or hides the other cards entirely.
    let mut index: i32 = 0
    while index < count
        let card = value_at(desk.page.stage_cards, index)
        if frame.places[card].paint_order != no_cell then
            frame.refusal = "duplicate staged card"
            return frame
        end if
        let area = stage_area(bounds, mode, count, index)
        frame.places[card] = resolved_cell {
            cell: card, area: area, placed: rectangle_is_empty(area) == false,
            paint_order: index, molecule: edge(desk.page.card_molecule, card)
        }
        index = index + 1
    end while

    # An above-stage card keeps its free position and draws only once.
    let mut rank: i32 = 0
    while rank < vec_length(view.order)
        let card = value_at(view.order, rank)
        let above = value_at(desk.page.card_above, card) == 1
        if count == 0 or (above and frame.places[card].paint_order == no_cell) then
            let at = desktop_rect(desk, view, card)
            let place = spot {
                left: component(at.x), top: component(at.y),
                width: component(at.width), height: component(at.height)
            }
            frame.places[card] = resolved_cell {
                cell: card, area: spot_in_region(bounds, place), placed: true,
                paint_order: count + rank, molecule: edge(desk.page.card_molecule, card)
            }
        end if
        rank = rank + 1
    end while
    return frame
end fn

pub fn core_card_at(frame: core_frame, x: i64, y: i64) -> i64
    if frame.refusal != "" then
        return no_cell
    end if
    return region_under(frame.places, point { x: x, y: y })
end fn

# A boundary b is painted at floor(b * extent / 1000). Its inverse is the
# largest b whose first pixel is at or before this pixel. Truncating again
# loses the leftmost clickable column of many cards on odd-sized screens.
pub fn coordinate(pixel: i64, extent: i64) -> i32
    if pixel < 0 then
        return 0
    end if
    if pixel >= extent then
        return 1000
    end if
    let index: i32 = ((pixel + 1) * 1000 - 1) / extent
    return index
end fn

# A staged target is available through core_card_at. The free Core's
# controls must never act on the hidden page underneath.
pub fn accepts_frame(desk: Desktop, frame: core_frame) -> bool
    return frame.refusal == "" and not frame.staged and frame.revision == desk.page.revision
end fn

# Pointer presses must start on the output. A captured gesture may finish
# outside it, and its final position still belongs to the controller.
pub fn accepts_pointer(desk: Desktop, frame: core_frame, command: i32, x: i64, y: i64) -> bool
    if not accepts_frame(desk, frame) then return false end if
    if command == desk_press then
        return point_inside(point { x: x, y: y }, frame.bounds)
    end if
    return command == desk_move or command == desk_release or command == desk_cancel
end fn

pub fn core_pointer(desk: Desktop, names: vec<text>, frame: core_frame,
                    command: i32, x: i64, y: i64) -> (Desktop, vec<text>)
    if accepts_pointer(desk, frame, command, x, y) == false then
        return (desk, names)
    end if
    if command == desk_cancel then return desktop_input(desk, names, desk_cancel, 0, 0) end if
    let local_x = coordinate(x - frame.bounds.origin.x, frame.bounds.width)
    let local_y = coordinate(y - frame.bounds.origin.y, frame.bounds.height)
    if command == desk_press and card_count(desk.page) == cell_capacity then
        let action = exec_anomalous_oculus_dock_hit(desk, names, frame.bounds.width as i32,
            frame.bounds.height as i32, false, local_x, local_y)
        if known_instrument(action) then
            return (desk, names)
        end if
    end if
    return desktop_input(desk, names, command, local_x, local_y)
end fn

# Damage due to placement and focus. Content changes such as a ticking
# instrument remain the responsibility of the surface that draws the content.
pub fn core_damage(before: core_frame, after: core_frame) -> damage_tracker
    let dirty = fresh_tracker()
    if after.refusal != "" then
        return dirty
    end if
    if before.refusal != "" or rectangles_equal(before.bounds, after.bounds) == false then
        mark_everything(dirty, after.bounds)
        return dirty
    end if
    damage_between(before.places, after.places, dirty)
    if before.selected != after.selected then
        if before.selected >= 0 and before.selected < cell_capacity then
            mark_damaged(dirty, before.places[before.selected].area)
        end if
        if after.selected >= 0 and after.selected < cell_capacity then
            mark_damaged(dirty, after.places[after.selected].area)
        end if
    end if
    return dirty
end fn
