#!/usr/bin/env bash
# A nested Linux window only. The display ABI has its own runtime build.
set -euo pipefail
cd "$(dirname "$0")/.."
case "${1:-run}" in
    run) args=() ;;
    smoke)
        args=(--once)
        # xvfb-run sets DISPLAY but may leave the login Wayland socket set.
        if [[ -n ${DISPLAY:-} ]]; then export SDL_VIDEODRIVER=${SDL_VIDEODRIVER:-x11}; fi
        ;;
    *) echo "Usage: $0 [run|smoke]" >&2; exit 2 ;;
esac
runtime=${NIL_ROOT:-../../exec-nil-framework-display-runtime}
display=${DISPLAY_ROOT:-../../exec-nil-framework-display}
lambda=${LAMBDA_DIR:-../../exec-lambda}
kit=${DIMENSION_DIR:-../../exec-anomalous-dimension}
tools="$runtime/build/bin"
export NIL_STDLIB_PATH="$runtime/nilstd/src" SDL_APP_NAME=Oculus
for path in "$tools"/{nilcompiler,nilinterpreter} "$display/build/linux-nested.so" \
            "$kit/code/anomalous.desk/open.ny" "$lambda/platform/linux/display.ny"; do
    [[ -f "$path" ]] || { echo "Missing $path" >&2; exit 1; }
done
provider=$(realpath "$display/build/linux-nested.so")
out=$(mktemp -d "${TMPDIR:-/tmp}/oculus-uniscreen.XXXXXXXX")
trap 'rm -rf -- "$out"' EXIT
sources=("$display"/src/nildisplay/*.matrix "$kit/code/anomalous.desk/open.ny"
    "$lambda"/src/lattice/{document,operation}.ny "$lambda"/src/host/{permission,surface,catalogue}.ny
    "$lambda"/src/surface/{layout,scene,chrome,desktop,calendar,instruments,reactor,launcher,reactor_view}.ny
    "$lambda/platform/linux/display.ny" src/oculus/lambda/{core,instruments,uniscreen,screen_linux}.ny)
# Newer Lambda instruments also draw an optional monitor feed.
if [[ -f "$lambda/src/surface/monitor.ny" ]]; then sources+=("$lambda/src/surface/monitor.ny"); fi
"$tools/nilcompiler" --quiet --no-bundle -I "$NIL_STDLIB_PATH" -I src -o "$out/screen.nil" "${sources[@]}"
"$tools/nilinterpreter" --no-ai --strict-bounds --memory-mode=safe "$out/screen.nil" -- "$provider" "${args[@]}"
