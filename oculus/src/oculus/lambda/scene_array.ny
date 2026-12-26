# Lambda appends one array entry per primitive in each scene column.
module oculus.lambda.scene_cells

import nil.std.core

pub fn scene_cell(column: array<i32>, index: i32) -> i32
    return column[index]
end fn

pub fn set_scene_cell(column: array<i32>, index: i32, value: i32)
    column[index] = value
end fn
