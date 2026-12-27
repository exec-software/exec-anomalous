# Earlier Lambda versions paint a fixed reaction strip.
module oculus.lambda.dock_adapter

import nil.std.core
import nil.std.collections
import lambda.surface.desktop

pub const catalogue_bar: bool = false

pub fn exec_anomalous_oculus_dock_hit(desk: Desktop, names: vec<text>, width: i32,
        height: i32, dark: bool, x: i32, y: i32) -> i32
    return dock_hit(x, y)
end fn
