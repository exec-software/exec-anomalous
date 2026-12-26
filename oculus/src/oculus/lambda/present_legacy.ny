# Lambda's original display API submits one complete scene.
module oculus.lambda.presentation

import nil.std.core
import nil.std.collections
import lambda.surface.scene
import lambda.linux.display

pub fn present_desktop(output: i64, scene: Scene, words: vec<text>) -> text
    return present(output, scene, words)
end fn
