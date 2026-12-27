# The Oculus stage already resolved the reading against the source desk.
module oculus.lambda.peak_adapter

import nil.std.collections
import lambda.lattice.operation
import lambda.host.wiring
import lambda.surface.scene
import lambda.surface.peak

pub fn staged_peak(s: Scene, words: vec<text>, at: Rect, reading: WireReading,
        source: text, installed: bool, compatible: bool, allowed: bool,
        width: i32, height: i32) -> Scene
    return peak_face(s, words, at, reading, source, installed, compatible,
        allowed, width, height, true)
end fn
