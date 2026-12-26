# Earlier Lambda scenes keep the same columns in vectors.
module oculus.lambda.scene_cells

import nil.std.core
import nil.std.collections

pub fn scene_cell(column: vec<i32>, index: i32) -> i32
    return vec_get(column, index).unwrap()
end fn

pub fn set_scene_cell(column: vec<i32>, index: i32, value: i32)
    vec_set(column, index, value)
end fn
