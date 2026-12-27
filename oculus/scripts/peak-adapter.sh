#!/usr/bin/env bash
# Lambda's stage-aware presenter takes an extra argument for the Peak face.
set -eu
file=$1/src/surface/peak.ny
if [[ -f "$file" ]] && sed -n '/^pub fn peak_face(/,/-> Scene/p' "$file" | grep -Eq 'staged:[[:space:]]*bool'; then
    echo src/oculus/lambda/peak_staged.ny
else
    echo src/oculus/lambda/peak_legacy.ny
fi
