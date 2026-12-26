# Oculus draws inlays and the UNIBAR after its wires. Keep the entire
# composition in one pass and skip the optional saved layer.
module oculus.lambda.presentation

import nil.std.core
import nil.std.collections
import lambda.surface.scene
import lambda.linux.display

pub fn present_desktop(output: i64, scene: Scene, words: vec<text>) -> text
    let (issue, _) = present(output, scene, words, -1)
    return issue
end fn
