module oculus.lambda.canvas_smoke

import nil.std.core
import nil.std.collections
import lambda.lattice.document
import lambda.lattice.operation
import lambda.host.permission
import lambda.surface.desktop
import lambda.surface.instruments
import lambda.surface.scene
import oculus.lambda.scene_cells
import oculus.lambda.canvas
import oculus.lambda.stage
import oculus.lambda.tooltip
import oculus.lambda.unibar
import oculus.lambda.uniscreen

fn require(ok: bool, label: text)
    if not ok then panic(label) end if
end fn

# Distinct opaque values let the proof check the submitted content without
# opening a display, loading an image or starting a decoder.
fn available() -> Uniscreen
    let s = new_screen()
    s.canvas.field = 41
    s.canvas.still = 42
    s.canvas.image = 43
    s.canvas.movie = 44
    s.canvas.paused = 45
    return s
end fn

fn control(s: Uniscreen, id: text) -> Control
    for c in controls(s)
        if c.id == id then return c end if
    end for
    panic("Missing control " + id)
    return button("", "", 0, 0, 0, false)
end fn

fn point_at(s: Uniscreen, command: i32, c: Control)
    screen_pointer(s, command, c.x + c.w / 2, c.y + c.h / 2)
end fn

fn click(s: Uniscreen, id: text)
    let c = control(s, id)
    point_at(s, desk_press, c)
    point_at(s, desk_release, c)
end fn

fn frame(s: Uniscreen) -> (Scene, vec<text>)
    return screen_scene(s, Viewport { width: s.width, height: s.height, utc_day: 0,
        utc_seconds: 0, pointer_x: -1, pointer_y: -1, dark: s.dark })
end fn

fn shows(s: Uniscreen, label: text) -> bool
    let (scene, words) = frame(s)
    let mut i: i32 = 0
    while i < primitive_count(scene)
        if scene_cell(scene.kind, i) == draw_text and text_of(words, scene_cell(scene.text, i)) == label then return true end if
        i = i + 1
    end while
    return false
end fn

fn background(s: Uniscreen) -> i32
    let (scene, _) = frame(s)
    require(scene_cell(scene.x, 0) == 0 and scene_cell(scene.y, 0) == 0
        and scene_cell(scene.w, 0) == 1000 and scene_cell(scene.h, 0) == 1000, "full canvas extent")
    if scene_cell(scene.kind, 0) == draw_fill and scene_cell(scene.role, 0) == role_field then return 0 end if
    require(scene_cell(scene.kind, 0) == draw_content and scene_cell(scene.role, 0) == role_none, "one content root")
    return scene_cell(scene.content, 0)
end fn

fn check_scene()
    let s = available()
    let mut scene = fill(new_scene(1000, 1000), depth_surface, role_field, 0, 0, 1000, 1000)
    scene = fill(scene, depth_surface, role_field, 0, 0, 1000, 80)
    scene = fill(scene, depth_surface, role_field, 250, 310, 430, 400)
    scene = fill(scene, depth_surface, role_field, 266, 320, 35, 35)
    lay_canvas(scene, s.canvas, false)
    require(primitive_count(scene) == 4 and scene_cell(scene.kind, 0) == draw_content
        and scene_cell(scene.content, 0) == 41 and scene_cell(scene.depth, 1) == depth_surface
        and scene_cell(scene.depth, 2) == depth_inlaid and scene_cell(scene.depth, 3) == depth_surface,
        "replace only the backdrop and tint the card, preserving bar and detail masks")
    let other = fill(new_scene(1000, 1000), depth_surface, role_field, 10, 10, 980, 980)
    lay_canvas(other, s.canvas, false)
    require(scene_cell(other.kind, 0) == draw_fill, "leave a partial first fill alone")
end fn

fn check_canvas()
    let s = available()
    let book = current_book(s)
    let revision = book.desk.page.revision
    let ledger = ledger_length(book.desk.policy)
    let selected = book.desk.selected
    let x = value_at(book.desk.page.card_x, 0)
    require(background(s) == 41 and canvas_rate(s.canvas, false) > 0 and shows(s, "CLOCK    /    UTC"),
        "animated field behind free instruments")
    click(s, "across")
    click(s, "home")
    let first = book.stage.first
    let second = book.stage.second
    require(book.stage.held and first != "" and second != "", "hold a pair")
    screen_key(s, 99, false)
    require(s.panel == "canvas" and shows(s, "Particle field") and not shows(s, "CLOCK    /    UTC"),
        "C reveals the bare canvas")
    screen_pointer(s, desk_press, x + 20, 400)
    screen_pointer(s, desk_move, x + 140, 500)
    screen_pointer(s, desk_release, x + 140, 500)
    require(s.panel == "canvas" and book.desk.drag == 0, "no click-through to the desk")
    screen_key(s, 49, false)
    require(s.canvas.mode == plain_canvas and background(s) == 0, "1 selects Plain")
    screen_key(s, 50, false)
    require(background(s) == 41, "2 selects field")
    screen_key(s, 51, false)
    require(background(s) == 43 and canvas_rate(s.canvas, false) == 0, "3 selects still image")
    screen_key(s, 52, false)
    require(background(s) == 44 and canvas_rate(s.canvas, false) > 0, "4 selects movie")
    click(s, "motion")
    require(s.reduce_motion and background(s) == 45 and canvas_rate(s.canvas, true) == 0, "pause movie")
    click(s, "field")
    click(s, "theme")
    require(not s.dark and background(s) == 42 and canvas_rate(s.canvas, true) == 0, "static light field")
    screen_key(s, 116, false)
    screen_key(s, 109, false)
    require(s.dark and not s.reduce_motion and background(s) == 41, "T and M restore motion and theme")
    screen_key(s, 27, false)
    require(s.panel == "" and shows(s, "CLOCK    /    UTC") and book.desk.page.revision == revision
        and book.desk.selected == selected and value_at(book.desk.page.card_x, 0) == x
        and ledger_length(book.desk.policy) == ledger and book.stage.held, "Escape restores the free desk")
    click(s, "home")
    require(on_stage(book.stage) and book.stage.mode == "across" and book.stage.first == first
        and book.stage.second == second, "same two staged identities")
    click(s, "settings")
    click(s, "canvas")
    require(s.panel == "canvas", "Settings opens canvas")
    click(s, "image")
    click(s, "close")
    require(s.panel == "" and background(s) == 43 and on_stage(book.stage), "Done preserves active stage")
end fn

fn check_unavailable()
    let s = new_screen()
    screen_key(s, 99, false)
    require(background(s) == 0 and not control(s, "movie").enabled and not control(s, "field").enabled
        and canvas_rate(s.canvas, false) == 0, "missing handles leave a plain field")
    click(s, "plain")
    click(s, "image")
    screen_key(s, 52, false)
    require(s.canvas.mode == plain_canvas and s.panel == "canvas", "absent media disabled for both inputs")
    s.canvas.movie = 44
    click(s, "movie")
    s.canvas.failed = 44
    require(canvas_rate(s.canvas, false) == 0 and background(s) == 0 and shows(s, "Movie unavailable    /    Plain"),
        "failed movie stops requesting frames")
    click(s, "movie")
    require(s.canvas.failed == 0 and background(s) == 44, "explicit retry")
    click(s, "motion")
    require(background(s) == 0 and not control(s, "movie").enabled, "never animate a missing still")
    screen_key(s, 13, false)
    require(s.panel == "", "Return dismisses canvas")
end fn

fn check_tooltips()
    let s = available()
    require(control(s, "context").style == "action" and not shows(s, "+ Clock"), "idle contextual glyph")
    let key = control(s, "settings")
    s.ms = 1000
    point_at(s, desk_move, key)
    s.ms = 1319
    require(not shows(s, "Personalize canvas") and tip_deadline(s.tip, s.ms, false) == 1320,
        "wait for dwell")
    s.ms = 1320
    require(shows(s, "Personalize canvas") and shows(s, "Particle field    /    Dark")
        and tip_deadline(s.tip, s.ms, false) > s.ms and tip_deadline(s.tip, s.ms, true) == -1,
        "live settings detail and reduced-motion schedule")
    let option = tip_option(key, s.width, s.height)
    s.ms = 1500
    let neighbor = control(s, "reactor")
    point_at(s, desk_move, neighbor)
    require(s.tip.id == "settings" and tip_deadline(s.tip, s.ms, true) == 1680, "cross adjacent key toward panel")
    let expired = hover_tip(s.tip, controls(s), 1680, neighbor.x + neighbor.w / 2,
        neighbor.y + neighbor.h / 2, s.width, s.height)
    require(expired.id == "reactor" and not tip_ready(expired, 1680), "retarget after crossing timeout")
    s.ms = 1570
    point_at(s, desk_move, option)
    require(s.tip.crossing_until == -1, "arrival in panel ends crossing")
    point_at(s, desk_press, option)
    require(s.tip.id == "settings" and s.armed.action == "tip.canvas" and s.panel == "", "capture alternate")
    resize_screen(s, 1120, 700)
    point_at(s, desk_release, option)
    require(s.panel == "" and s.tip.id == "" and s.armed.action == "", "resize disarms alternate")
    let resized = control(s, "settings")
    point_at(s, desk_move, resized)
    s.ms = 2100
    let next = tip_option(resized, s.width, s.height)
    point_at(s, desk_move, next)
    point_at(s, desk_press, next)
    point_at(s, desk_release, next)
    require(s.panel == "canvas" and s.tip.id == "", "alternate opens canvas on release")
    screen_key(s, 99, false)
    require(s.panel == "", "C toggles canvas")
    screen_key(s, 47, false)
    require(s.tip.keyboard and shows(s, "Inspect shapes"), "slash skips dwell")
    screen_key(s, 27, false)
    require(s.tip.id == "" and s.panel == "", "Escape dismisses the tooltip")
    screen_key(s, 47, false)
    let mut steps: i32 = 0
    while s.tip.id != "settings" and steps < 30
        screen_key(s, 1002, false)
        steps = steps + 1
    end while
    screen_key(s, 9, false)
    require(s.tip.id == "settings" and s.tip.alternate and s.strip.active == "time", "Tab selects alternate")
    screen_key(s, 13, false)
    require(s.panel == "canvas" and s.tip.id == "", "keyboard activates the alternate")
end fn

fn main() -> i32
    check_scene()
    check_canvas()
    check_unavailable()
    check_tooltips()
    println("oculus canvas smoke passed")
    return 0
end fn
