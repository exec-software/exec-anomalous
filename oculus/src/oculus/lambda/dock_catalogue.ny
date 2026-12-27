# Standalone Core follows the same measured hit regions Lambda painted.
# The full Uniscreen owns its UNIBAR and handles that band before Core.
module oculus.lambda.dock_adapter

import nil.std.core
import nil.std.collections
import lambda.surface.desktop
import lambda.surface.unibar_actions

pub const catalogue_bar: bool = true

pub fn exec_anomalous_oculus_dock_hit(desk: Desktop, names: vec<text>, width: i32,
        height: i32, dark: bool, x: i32, y: i32) -> i32
    if y < 0 or y >= bar_height(height) then return desk_none end if
    return bar_hit(bar_for(desk, names, width, height, false, dark, false, false), x, y)
end fn
