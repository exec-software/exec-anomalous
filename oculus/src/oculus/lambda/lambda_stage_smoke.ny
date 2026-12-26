module oculus.lambda.lambda_stage_smoke

import nil.std.core
import nil.std.collections
import lambda.host.permission
import lambda.lattice.document
import lambda.lattice.operation
import lambda.surface.desktop
import lambda.surface.instruments
import lambda.surface.scene
import oculus.lambda.scene_cells
import oculus.lambda.stage

fn require(ok: bool, label: text)
    if not ok then panic(label) end if
end fn

fn bounds(stage: Stage, card: i32, x: i32, y: i32, width: i32, height: i32) -> bool
    let at = desktop_rect(stage.desk, desktop_layout(stage.desk), card)
    return at.x == x and at.y == y and at.width == width and at.height == height
end fn

fn face(scene: Scene, words: vec<text>, title: text) -> bool
    let mut i: i32 = 0
    while i < primitive_count(scene)
        if scene_cell(scene.kind, i) == draw_text and text_of(words, scene_cell(scene.text, i)) == title then
            return true
        end if
        i = i + 1
    end while
    return false
end fn

fn main() -> i32
    let v = Viewport { width: 1280, height: 800, utc_day: 0, utc_seconds: 3660,
        pointer_x: 23, pointer_y: 180, dark: false }
    let free = empty_stage()
    let (blank, initial) = new_desktop()
    require(not on_stage(choose_stage(free, blank, initial, "down")), "empty stage")
    let (one, first) = desktop_input(blank, initial, desk_clock, 0, 0)
    let single = choose_stage(free, one, first, "across")
    require(single.mode == "stage" and single.second == "" and check(single.desk.page)
        and bounds(single, 0, 0, 80, 1000, 920), "single survivor fills the canvas below the dock")
    let (clock, clock_words) = show_stage(single, v)
    require(face(clock, clock_words, "CLOCK    /    UTC") and face(clock, clock_words, "01:01"),
        "stage uses the live clock")

    let (two, names) = desktop_input(one, first, desk_geometry, 0, 0)
    let before = vec_length(names)
    let x = value_at(two.page.card_x, 1)
    let across = choose_stage(single, two, names, "across")
    require(on_stage(across) and across.mode == "across" and cell_count(across.desk.page) == 5
        and check(across.desk.page) and card_count(across.desk.page) == 2,
        "two fields under the dock")
    require(instrument(across.desk, across.names, 0) == desk_geometry
        and instrument(across.desk, across.names, 1) == desk_clock
        and bounds(across, 0, 0, 80, 500, 920) and bounds(across, 1, 500, 80, 500, 920),
        "across with selection first")
    let down = choose_stage(across, two, names, "down")
    require(down.mode == "down" and check(down.desk.page)
        and bounds(down, 0, 0, 80, 1000, 460) and bounds(down, 1, 0, 540, 1000, 460),
        "stacked halves share the available height")
    let (scene, words) = show_stage(down, v)
    require(face(scene, words, "GEOMETRY    /    1000") and face(scene, words, "CLOCK    /    UTC"),
        "both instruments rendered")
    require(two.page.revision == 4 and ledger_length(two.policy) == 4 and vec_length(names) == before
        and value_at(two.page.card_x, 1) == x and cell_count(two.page) == 1 and two.selected == 1,
        "projection leaves live layout, selection, ledger and names untouched")
    let held = choose_stage(down, two, names, "home")
    let (hidden, unused) = show_stage(held, v)
    require(on_stage(down) and not on_stage(held) and held.held and primitive_count(hidden) == 0
        and vec_length(unused) == 0, "Home hides the projection")
    let (raised, r) = desktop_input(two, names, desk_next, 0, 0)
    let resumed = choose_stage(held, raised, r, "home")
    require(resumed.mode == "down" and on_stage(resumed) and resumed.first == down.first
        and resumed.second == down.second and instrument(resumed.desk, resumed.names, 0) == desk_geometry,
        "Home retains the pair across a change of selection")
    let (unfocused, u) = desktop_input(raised, r, desk_cancel, 0, 0)
    let top = choose_stage(free, unfocused, u, "stage")
    require(top.first == down.second and top.second == "", "unselected desk uses last in paint order")

    let (compacted, c) = desktop_input(raised, r, desk_remove, 0, 0)
    let survivor = choose_stage(held, compacted, c, "home")
    require(survivor.mode == "stage" and survivor.first == down.first and survivor.second == ""
        and instrument(survivor.desk, survivor.names, 0) == desk_geometry, "surviving ID after compaction")
    let (removed, m) = desktop_input(two, names, desk_remove, 0, 0)
    let (replaced, p) = desktop_input(removed, m, desk_geometry, 0, 0)
    let promoted = choose_stage(held, replaced, p, "home")
    require(promoted.mode == "stage" and promoted.first == down.second and promoted.second == ""
        and instrument(promoted.desk, promoted.names, 0) == desk_clock,
        "ignore a new card of the same kind in the same slot")
    let (gone, g) = desktop_input(removed, m, desk_remove, 0, 0)
    let (other, o) = desktop_input(gone, g, desk_calendar, 0, 0)
    require(choose_stage(held, other, o, "home").mode == "", "neither ID survived")
    let cleared = choose_stage(held, two, names, "collapse")
    require(not cleared.held and not on_stage(choose_stage(cleared, two, names, "home")),
        "collapse forgets the hold")
    println("oculus lambda stage smoke passed")
    return 0
end fn
