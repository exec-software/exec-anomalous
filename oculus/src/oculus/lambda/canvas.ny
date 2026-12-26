# The host owns opaque provider handles. Only the chosen mode is persistent.
module oculus.lambda.canvas

import nil.std.core
import nil.std.collections
import lambda.surface.scene
import oculus.lambda.scene_cells
import lambda.surface.instruments
import oculus.lambda.glyphs
import oculus.lambda.unibar

pub const plain_canvas: i32 = 0
pub const field_canvas: i32 = 1
pub const image_canvas: i32 = 2
pub const movie_canvas: i32 = 3

pub struct Canvas
    mode: i32
    field: i32
    still: i32
    image: i32
    movie: i32
    paused: i32
    failed: i32
end struct

pub fn new_canvas() -> Canvas
    return Canvas { mode: field_canvas, field: 0, still: 0, image: 0, movie: 0, paused: 0, failed: 0 }
end fn

pub fn canvas_handle(c: Canvas, mode: i32, quiet: bool) -> i32
    if mode == field_canvas then
        if quiet then return c.still end if
        return c.field
    end if
    if mode == movie_canvas then
        if quiet then return c.paused end if
        return c.movie
    end if
    if mode == image_canvas then return c.image end if
    return 0
end fn

pub fn canvas_name(mode: i32) -> text
    if mode == field_canvas then return "Particle field" end if
    if mode == image_canvas then return "Image" end if
    if mode == movie_canvas then return "Movie" end if
    return "Plain"
end fn

pub fn canvas_mode(id: text) -> i32
    if id == "plain" then return plain_canvas end if
    if id == "field" then return field_canvas end if
    if id == "image" then return image_canvas end if
    if id == "movie" then return movie_canvas end if
    return -1
end fn

pub fn canvas_rate(c: Canvas, quiet: bool) -> i64
    if quiet or c.mode == plain_canvas or c.mode == image_canvas then return 0 end if
    let handle = canvas_handle(c, c.mode, quiet)
    if handle <= 0 or handle == c.failed then return 0 end if
    if c.mode == movie_canvas then return 33 end if
    return 50
end fn

# Lambda starts a fresh, unshared scene with the field fill. Replace just
# that one primitive. The provider owns the actual media and its lifetime.
pub fn lay_canvas(scene: Scene, c: Canvas, quiet: bool)
    let handle = canvas_handle(c, c.mode, quiet)
    if handle <= 0 or handle == c.failed or primitive_count(scene) == 0 then return end if
    if scene_cell(scene.kind, 0) != draw_fill or scene_cell(scene.role, 0) != role_field
        or scene_cell(scene.x, 0) != 0 or scene_cell(scene.y, 0) != 0
        or scene_cell(scene.w, 0) != 1000 or scene_cell(scene.h, 0) != 1000 then return end if
    set_scene_cell(scene.kind, 0, draw_content)
    set_scene_cell(scene.role, 0, role_none)
    set_scene_cell(scene.content, 0, handle)
    # Keep the artwork behind the instruments. Leave the bar, the inlays
    # and every small mask (date cells, strokes, etc.) to their own painter.
    let mut i: i32 = 1
    while i < primitive_count(scene)
        if scene_cell(scene.kind, i) == draw_fill and scene_cell(scene.role, i) == role_field
            and scene_cell(scene.depth, i) == depth_surface and scene_cell(scene.y, i) >= 80
            and scene_cell(scene.w, i) >= 120 and scene_cell(scene.h, i) >= 115 then
            set_scene_cell(scene.depth, i, depth_inlaid)
        end if
        i = i + 1
    end while
end fn

pub fn canvas_dock(width: i32, height: i32) -> Control
    let mut span = 344000 / width
    if span > 960 then span = 960 end if
    let box = button("", "Canvas", (1000 - span) / 2, 1000 - 116000 / height, span, false)
    box.h = 88000 / height
    return box
end fn

pub fn canvas_controls(items: array<Control>, box: Control, c: Canvas, dark: bool, quiet: bool)
    let mut i: i32 = 0
    for id in ["plain", "field", "image", "movie", "theme", "motion", "close"]
        let mode = canvas_mode(id)
        let mut title = canvas_name(mode)
        let mut selected = c.mode == mode
        let mut enabled = mode <= 0 or canvas_handle(c, mode, quiet) > 0
        if id == "theme" then
            title = "Dark theme"
            if dark then title = "Light theme" end if
        else if id == "motion" then
            title = "Reduce motion"
            if quiet then title = "Resume motion" end if
            selected = quiet
        else if id == "close" then title = "Done" end if
        if not enabled then title = title + " unavailable" end if
        let item = button(id, title, box.x + (i * 2 + 1) * box.w / 16, box.y + box.h / 2, box.w / 8, selected)
        item.enabled = enabled
        item.h = box.h * 5 / 12
        item.style = "canvas"
        items.push(item)
        i = i + 1
    end for
end fn

pub fn paint_canvas_dock(scene: Scene, words: vec<text>, v: Viewport, c: Canvas, quiet: bool,
        items: array<Control>) -> Scene
    let box = canvas_dock(v.width, v.height)
    let mut out = fill(scene, depth_inlaid, role_field, box.x, box.y, box.w, box.h)
    out = corner_marks(out, depth_surface, role_line, box.x, box.y, box.w, box.h, 10)
    let mut label = canvas_name(c.mode)
    let handle = canvas_handle(c, c.mode, quiet)
    let unavailable = c.mode != plain_canvas and (handle <= 0 or handle == c.failed)
    if unavailable then
        label = label + " unavailable    /    Plain"
    end if
    for item in items
        if item.style == "canvas" then
            let over = contains_point(item, v.pointer_x, v.pointer_y)
            let mut ink = role_ink
            if not item.enabled then ink = role_ink_dim
            else if item.selected or over then ink = role_accent end if
            if over and not (unavailable and canvas_mode(item.id) == c.mode) then label = item.title end if
            let mid = item.x + item.w / 2
            out = bar_glyph(out, item.id, mid, item.y + item.h / 2, v.width, v.height, ink)
            if item.selected then
                out = fill(out, depth_surface, ink, mid - item.w / 5, item.y + item.h, item.w * 2 / 5, 2)
            end if
        end if
    end for
    out = bar_caption(out, words, box.x + box.w / 10, box.y + box.h / 6, label, text_label, role_ink)
    return bar_caption(out, words, box.x + box.w * 4 / 5, box.y + box.h / 5, "ESC", text_ambient, role_ink_dim)
end fn
