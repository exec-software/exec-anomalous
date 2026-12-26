# Antimatter Lambda's 16-unit bar glyphs, expressed as scene primitives.
module oculus.lambda.glyphs

import nil.std.core
import lambda.surface.scene

struct glyph_grid
    drawing: Scene
    cx: i32
    cy: i32
    width: i32
    height: i32
    ink: i32
end struct

# The source artwork uses half-pixel coordinates. Keep those as integers
# relative to the centre and round only when crossing into scene thousandths.
fn offset(half_pixels: i32, extent: i32) -> i32
    let value = half_pixels * 500
    if value < 0 then return -((0 - value + extent / 2) / extent) end if
    return (value + extent / 2) / extent
end fn

fn stroke(g: glyph_grid, x: i32, y: i32, end_x: i32, end_y: i32)
    g.drawing = line(g.drawing, depth_surface, g.ink,
        g.cx + offset(x, g.width), g.cy + offset(y, g.height),
        g.cx + offset(end_x, g.width), g.cy + offset(end_y, g.height), false)
end fn

fn path(g: glyph_grid, points: array<i32>)
    let mut i: i64 = 2
    while i < points.len()
        stroke(g, points[i - 2], points[i - 1], points[i], points[i + 1])
        i = i + 2
    end while
end fn

fn outline(g: glyph_grid, x: i32, y: i32, right: i32, bottom: i32)
    stroke(g, x, y, right, y)
    stroke(g, right, y, right, bottom)
    stroke(g, right, bottom, x, bottom)
    stroke(g, x, bottom, x, y)
end fn

fn solid(g: glyph_grid, x: i32, y: i32, right: i32, bottom: i32)
    let left = offset(x, g.width)
    let top = offset(y, g.height)
    let w = offset(right, g.width) - left
    let h = offset(bottom, g.height) - top
    if w > 0 and h > 0 then
        g.drawing = fill(g.drawing, depth_surface, g.ink, g.cx + left, g.cy + top, w, h)
    end if
end fn

pub fn bar_glyph(scene: Scene, id: text, cx: i32, cy: i32, width: i32, height: i32, ink: i32) -> Scene
    if width < 1 or height < 1 then return scene end if
    let g = glyph_grid { drawing: scene, cx: cx, cy: cy, width: width, height: height, ink: ink }
    # The display scales radii and corner arms against the shorter axis.
    let mut short = width
    if height < short then short = height end if

    if id == "home" or id == "arrangements" then
        # Leave a clear row and column between loose cards after rounding.
        outline(g, -13, -11, -3, -3)
        outline(g, 3, -11, 13, -3)
        outline(g, -13, 3, -3, 11)
        if id == "home" then
            outline(g, 3, 3, 13, 11)
        else
            solid(g, 3, 3, 13, 11)
        end if
    else if id == "undo" or id == "redo" then
        let mut d = 1
        if id == "redo" then d = -1 end if
        path(g, [-5 * d, -9, -11 * d, -3, -5 * d, 3])
        path(g, [-11 * d, -3, 3 * d, -3, 8 * d, -1, 10 * d, 4, 8 * d, 9, 3 * d, 11, -4 * d, 11])
    else if id == "snap" then
        outline(g, -13, -7, -3, 7)
        outline(g, 3, -7, 13, 7)
        stroke(g, -3, 0, 3, 0)
    else if id == "across" or id == "down" or id == "collapse" then
        outline(g, -13, -11, 13, 11)
        if id == "across" then stroke(g, 0, -11, 0, 11)
        else if id == "down" then stroke(g, -13, 0, 13, 0)
        else
            stroke(g, -5, -5, 5, 5)
            stroke(g, -5, 5, 5, -5)
        end if
    else if id == "reactor" then
        # One orbit, radii 6.5 and 3.2, rotated by -20 degrees.
        path(g, [12, -4, 12, -1, 8, 3, 2, 6, -4, 7, -9, 7, -12, 4,
                 -12, 1, -8, -3, -2, -6, 4, -7, 9, -7, 12, -4])
        let w = offset(6, width)
        let h = offset(6, height)
        g.drawing = fill(g.drawing, depth_surface, ink, cx - w / 2, cy - h / 2, w, h)
    else if id == "settings" then
        g.drawing = ring(g.drawing, depth_surface, ink, cx, cy, offset(6, short), false)
        # The provider's standard four-pixel dash would lose half the notches.
        stroke(g, -2, -12, 2, -12)
        stroke(g, 7, -10, 10, -7)
        stroke(g, 12, -2, 12, 2)
        stroke(g, 10, 7, 7, 10)
        stroke(g, 2, 12, -2, 12)
        stroke(g, -7, 10, -10, 7)
        stroke(g, -12, 2, -12, -2)
        stroke(g, -10, -7, -7, -10)
    else if id == "commands" then
        path(g, [-10, -7, -3, 0, -10, 7])
        stroke(g, 0, 8, 10, 8)
    else if id == "activity" then
        path(g, [-14, 0, -7, 0, -3, -11, 3, 11, 7, 0, 14, 0])
    else if id == "terminal" then
        outline(g, -14, -11, 14, 11)
        path(g, [-9, -5, -4, 0, -9, 5])
        stroke(g, 0, 5, 9, 5)
    else if id == "drawer" then
        outline(g, -13, -11, 13, 11)
        path(g, [-13, -1, -5, -1, -4, 3, 4, 3, 5, -1, 13, -1])
    else if id == "new" then
        stroke(g, 0, -10, 0, 10)
        stroke(g, -10, 0, 10, 0)
    else if id == "theme" then
        g.drawing = ring(g.drawing, depth_surface, ink, cx, cy, offset(12, short), false)
        solid(g, 0, -11, 7, 11)
        solid(g, 7, -7, 12, 7)
    else if id == "stage" then
        let x = offset(13, width)
        let y = offset(13, height)
        g.drawing = corner_marks(g.drawing, depth_surface, ink,
            cx - x, cy - y, x * 2, y * 2, offset(8, short))
    else if id == "close" then
        stroke(g, -8, -8, 8, 8)
        stroke(g, -8, 8, 8, -8)
    end if
    return g.drawing
end fn
