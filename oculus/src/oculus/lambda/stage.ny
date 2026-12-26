# A stage belongs to one desk. Only the original card IDs survive Home.
# All layout operations below run against a separate, disposable page.
module oculus.lambda.stage

import nil.std.core
import nil.std.collections
import lambda.lattice.document
import lambda.lattice.operation
import lambda.surface.desktop
import lambda.surface.instruments
import lambda.surface.layout
import lambda.surface.scene

pub struct Stage
    mode: text
    held: bool
    first: text
    second: text
    desk: Desktop
    names: vec<text>
end struct

pub fn empty_stage() -> Stage
    let (desk, names) = new_desktop()
    return Stage { mode: "", held: false, first: "", second: "", desk: desk, names: names }
end fn

pub fn on_stage(stage: Stage) -> bool
    return stage.mode != "" and not stage.held
end fn

fn project(stage: Stage, source: Desktop, names: vec<text>, card: i32) -> bool
    let kind = instrument(source, names, card)
    let (desk, table) = restore_instrument(stage.desk, stage.names, kind, Rect {
        x: 0, y: desk_dock_height, width: 1000, height: 1000 - desk_dock_height
    })
    if desk.reason != "" or not check(desk.page) then return false end if
    stage.desk = desk
    stage.names = table
    return true
end fn

fn arrange(stage: Stage, op: Operation) -> bool
    let (result, table) = apply(stage.desk.page, op, stage.names)
    if not result.ok or not check(result.page) then return false end if
    stage.desk.page = result.page
    stage.names = table
    return true
end fn

# Carve off the dock once. Each card then fills its own field exactly, even
# when the two fields are stacked below the dock.
fn split_pair(stage: Stage) -> bool
    let left = text_of(stage.names, edge(stage.desk.page.card_molecule, 0))
    let right = text_of(stage.names, edge(stage.desk.page.card_molecule, 1))
    if not arrange(stage, Operation.SplitCell(SplitRequest {
        cell: "root", direction: split_column, insert: insert_before, fraction: desk_dock_height,
        as_kind: kind_field, arrangement: arrange_grid, fresh_id: "header", split_id: "surface"
    })) then return false end if
    let mut axis = split_row
    if stage.mode == "down" then axis = split_column end if
    if not arrange(stage, Operation.SplitCell(SplitRequest {
        cell: "root", direction: axis, insert: insert_after, fraction: 500,
        as_kind: kind_field, arrangement: arrange_grid, fresh_id: "neighbor", split_id: "pair"
    })) then return false end if
    if not arrange(stage, Operation.MovePlacement(PlacementRequest {
        molecule: left, x: 0, y: 0, width: 1000, height: 1000, z: none_index
    })) then return false end if
    return arrange(stage, Operation.MoveMolecule(MoveRequest {
        molecule: right, cell: "neighbor", index: none_index,
        at: Rect { x: 0, y: 0, width: 1000, height: 1000 }
    }))
end fn

fn build_stage(page: Desktop, names: vec<text>, mode: text, first: i32, second: i32) -> Stage
    let stage = empty_stage()
    if first == none_index then return stage end if
    stage.first = text_of(names, edge(page.page.card_id, first))
    if stage.first == "" or not project(stage, page, names, first) then return empty_stage() end if
    stage.mode = "stage"
    if second != none_index then
        stage.mode = mode
        stage.second = text_of(names, edge(page.page.card_id, second))
        if stage.second == "" or not project(stage, page, names, second) then return empty_stage() end if
        if not split_pair(stage) then return empty_stage() end if
    end if
    stage.desk.selected = none_index
    return stage
end fn

pub fn choose_stage(previous: Stage, page: Desktop, names: vec<text>, mode: text) -> Stage
    if mode == "collapse" then return empty_stage() end if
    if not check(page.page) then return empty_stage() end if
    if mode == "home" then
        if previous.mode == "" then return previous end if
        if not previous.held then
            let saved = empty_stage()
            saved.held = true
            saved.mode = previous.mode
            saved.first = previous.first
            saved.second = previous.second
            return saved
        end if
        # Removals can compact the arena. Resolve both IDs again and promote
        # the surviving neighbor if the original focus disappeared.
        let first = card_named(page.page, names, previous.first)
        let second = card_named(page.page, names, previous.second)
        if first == none_index then return build_stage(page, names, "stage", second, none_index) end if
        return build_stage(page, names, previous.mode, first, second)
    end if
    if mode != "stage" and mode != "across" and mode != "down" then return previous end if
    let order = lay_out(page.page, 1000, 1000).order
    let last = vec_length(order) - 1
    if last < 0 then return empty_stage() end if
    let mut index = last
    if page.selected != none_index then
        while index >= 0 and edge(order, index) != page.selected
            index = index - 1
        end while
        if index < 0 then index = last end if
    end if
    let mut second = none_index
    if mode != "stage" and last > 0 then
        if index > 0 then second = edge(order, index - 1)
        else second = edge(order, 1) end if
    end if
    return build_stage(page, names, mode, edge(order, index), second)
end fn

pub fn show_stage(stage: Stage, v: Viewport) -> (Scene, vec<text>)
    if not on_stage(stage) or v.width <= 0 or v.height <= 0
        or v.width > 1000000 or v.height > 1000000 then
        return (new_scene(1000, 1000), vec_new<text>())
    end if
    # A read-only projection never advertises drag, resize or close targets.
    return describe_desktop(stage.desk, stage.names, Viewport {
        width: v.width, height: v.height, utc_day: v.utc_day, utc_seconds: v.utc_seconds,
        pointer_x: -1, pointer_y: -1, dark: v.dark
    })
end fn
