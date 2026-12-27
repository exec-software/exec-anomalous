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
    else if id == "find" then
        g.drawing = ring(g.drawing, depth_surface, ink, cx + offset(-3, width), cy + offset(-3, height), offset(9, short), false)
        stroke(g, 4, 4, 13, 13)
    else if id == "shortcuts" then
        outline(g, -15, -10, 15, 10)
        for x in [-10, -4, 2, 8]
            stroke(g, x, -4, x + 2, -4)
        end for
        stroke(g, -8, 4, 8, 4)
    else if id == "storage" then
        outline(g, -13, 1, 13, 11)
        path(g, [-13, 1, -8, -11, 8, -11, 13, 1])
        stroke(g, 4, 6, 8, 6)
    else if id == "trash" then
        path(g, [-9, -6, -7, 12, 7, 12, 9, -6])
        stroke(g, -12, -7, 12, -7)
        stroke(g, -4, -12, 4, -12)
        stroke(g, -3, -2, -3, 7)
        stroke(g, 3, -2, 3, 7)
    else if id == "display" then
        outline(g, -14, -12, 14, 7)
        stroke(g, 0, 7, 0, 13)
        stroke(g, -7, 13, 7, 13)
    else if id == "appearance" then
        stroke(g, -13, -7, 13, -7)
        stroke(g, -13, 7, 13, 7)
        solid(g, -8, -11, -3, -2)
        solid(g, 3, 3, 8, 12)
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
    else if id == "field" or id == "canvas" then
        path(g, [-11, 7, -4, -10, 11, -3, 6, 11, -11, 7, 11, -3])
        solid(g, -14, 5, -9, 10)
        solid(g, -6, -13, -1, -8)
        solid(g, 9, -5, 14, 0)
        solid(g, 4, 9, 9, 14)
    else if id == "image" then
        outline(g, -14, -11, 14, 11)
        path(g, [-13, 8, -4, -1, 3, 6, 8, 1, 13, 6])
        solid(g, 5, -7, 9, -3)
    else if id == "movie" then
        outline(g, -14, -11, 14, 11)
        path(g, [-4, -6, 6, 0, -4, 6, -4, -6])
    else if id == "plain" then
        outline(g, -12, -12, 12, 12)
    else if id == "motion" then
        stroke(g, -13, -6, -4, -6)
        stroke(g, -15, 0, -6, 0)
        stroke(g, -13, 6, -4, 6)
        path(g, [1, -10, 13, 0, 1, 10, 1, -10])
    else if id == "rename" then
        path(g, [-12, 12, -10, 4, 6, -12, 12, -6, -4, 10, -12, 12])
        stroke(g, 3, -9, 9, -3)
    else if id == "previous" or id == "next" then
        let mut dir = 1
        if id == "previous" then dir = -1 end if
        path(g, [-4 * dir, -9, 5 * dir, 0, -4 * dir, 9])
    else if id == "shapes" then
        path(g, [0, -14, 12, -7, 12, 7, 0, 14, -12, 7, -12, -7, 0, -14])
        path(g, [-12, -7, 0, 0, 12, -7])
        stroke(g, 0, 0, 0, 14)
    else if id == "access" then
        path(g, [0, -13, 11, -9, 10, 3, 6, 9, 0, 13, -6, 9, -10, 3, -11, -9, 0, -13])
        path(g, [-5, -1, -1, 3, 6, -4])
    else if id == "review" or id == "wiring" then
        outline(g, -14, -10, -6, -2)
        outline(g, 6, 2, 14, 10)
        path(g, [-6, -6, 0, -6, 0, 6, 6, 6])
    else if id == "clock" then
        g.drawing = ring(g.drawing, depth_surface, ink, cx, cy, offset(12, short), false)
        path(g, [0, -8, 0, 0, 6, 3])
    else if id == "geometry" then
        path(g, [-13, -4, -13, 11, 13, 11, 13, -4, -13, -4])
        path(g, [-13, -9, -13, -13, 13, -13, 13, -9])
        stroke(g, 0, -13, 0, -9)
    else if id == "new" or id == "usage" then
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
