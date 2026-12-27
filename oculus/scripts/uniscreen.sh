#!/usr/bin/env bash
# A nested Linux window only. The display ABI has its own runtime build.
set -euo pipefail
cd "$(dirname "$0")/.."
umask 077
image_path=${OCULUS_IMAGE:-}
movie_path=${OCULUS_MOVIE:-}
unset OCULUS_IMAGE OCULUS_MOVIE ND_CANVAS_IMAGE ND_CANVAS_MOVIE
unset LAMBDA_MONITOR_REQUEST LAMBDA_MONITOR_OUTPUT LAMBDA_MONITOR_DECLARATION LAMBDA_SIGNAL_DECLARATION
mode=${1:-run}
if [[ $mode != run && $mode != smoke ]] || (( $# > 2 )) || [[ $# == 2 && $2 != --wiring && $2 != --canvas ]]; then
    echo "Usage: $0 [run|smoke] [--wiring|--canvas]" >&2
    exit 2
fi
args=()
if [[ $mode == smoke ]]; then
    args=(--once)
    # xvfb-run sets DISPLAY but may leave the login Wayland socket set.
    if [[ -n ${DISPLAY:-} ]]; then export SDL_VIDEODRIVER=${SDL_VIDEODRIVER:-x11}; fi
elif [[ ${OCULUS_EPHEMERAL:-0} != 1 ]]; then
    dir=${OCULUS_STATE_DIR:-${XDG_STATE_HOME:-$HOME/.local/state}/anomalous-uniscreen}
    [[ $dir = /* && $dir != */ ]] || { echo "Expected an absolute profile path" >&2; exit 2; }
    mkdir -p -- "$(dirname -- "$dir")"
    args=(--state "$dir")
fi
if [[ $# == 2 ]]; then args+=("$2"); fi

runtime=${NIL_ROOT:-../../exec-nil-framework-display-runtime}
display=${DISPLAY_ROOT:-../../exec-nil-framework-display}
lambda=${LAMBDA_DIR:-../../exec-lambda}
kit=${DIMENSION_DIR:-../../exec-anomalous-dimension}
installed=${LAMBDA_LINUX_DIR:-$lambda/build/linux}
tools="$runtime/build/bin"
export NIL_STDLIB_PATH="$runtime/nilstd/src" SDL_APP_NAME=Oculus
backend=linux-nested
if [[ -f "$display/build/linux-canvas.so" && ${OCULUS_CANVAS:-1} != 0 ]]; then backend=linux-canvas; fi
for path in "$tools"/{nilcompiler,nilinterpreter} "$display/build/$backend.so" \
            "$kit"/code/{anomalous.application,anomalous.desk,anomalous.settings}/open.ny; do
    [[ -f "$path" ]] || { echo "Missing $path" >&2; exit 1; }
done
upstream=("$lambda"/src/lattice/{document,operation}.ny "$lambda"/src/host/{permission,surface,catalogue,metrics}.ny
    "$lambda"/src/surface/{layout,scene,chrome,desktop,calendar,monitor}.ny "$lambda/src/host/wiring.ny"
    "$lambda"/src/surface/{peak,instruments,reactor,launcher,reactor_view,access,wiring_view}.ny
    "$lambda"/platform/linux/{display,monitor,registration}.ny)
dock=src/oculus/lambda/dock_legacy.ny
if [[ -f "$lambda/src/surface/unibar_actions.ny" ]]; then
    dock=src/oculus/lambda/dock_catalogue.ny
    upstream+=("$lambda"/src/surface/{unibar_actions,unibar_glyphs,unibar}.ny)
fi
for unit in "${upstream[@]}"; do
    [[ -f "$unit" ]] || { echo "Missing $unit. Set LAMBDA_DIR to an exec-lambda checkout with Monitor and Signal wiring." >&2; exit 1; }
done
provider=$(realpath "$display/build/$backend.so")
out=$(mktemp -d "${TMPDIR:-/tmp}/oculus-uniscreen.XXXXXXXX")
out=$(realpath "$out")
supervisor=''
screen=''
cleanup() {
    trap - EXIT INT TERM HUP
    for child in "$screen" "$supervisor"; do
        if [[ -n $child ]]; then
            kill -TERM "$child" 2>/dev/null || :
            wait "$child" 2>/dev/null || :
        fi
    done
    rm -rf -- "$out"
}
trap cleanup EXIT
trap 'exit 130' INT
trap 'exit 143' TERM
trap 'exit 129' HUP

# The layered Lambda presenter adds a save point and returns a layer token.
# Compile exactly one adapter against the selected source checkout.
presentation=src/oculus/lambda/present_legacy.ny
if grep -Eq '^[[:space:]]*pub[[:space:]]+fn[[:space:]]+present_motion[[:space:]]*[(]' "$lambda/platform/linux/display.ny"; then
    presentation=src/oculus/lambda/present_layered.ny
fi
# Both display APIs can be built with vector or array scene columns.
scene_storage=$(sed -nE '/^pub struct Scene$/,/^end struct$/s/^[[:space:]]*kind:[[:space:]]*(vec|array)<i32>.*/\1/p' \
    "$lambda/src/surface/scene.ny")
sources=("$display"/src/nildisplay/*.matrix "$kit"/code/{anomalous.application,anomalous.desk,anomalous.settings}/open.ny
    "${upstream[@]}" "$presentation" "$dock" "src/oculus/lambda/scene_$scene_storage.ny"
    "$(./scripts/peak-adapter.sh "$lambda")"
    src/oculus/lambda/{core,instruments,glyphs,unibar,history,stage,connected,inspection,canvas,desk_actions,commands,tooltip,preferences,uniscreen,layout_record,profile,screen_linux}.ny)
"$tools/nilcompiler" --quiet --no-bundle -I "$NIL_STDLIB_PATH" -I src -o "$out/screen.nil" "${sources[@]}"

# Match Lambda's fixed package slots. Hold each shared receipt lock until
# the screen exits. An absent or disabled package leaves its own slot empty.
if [[ -x "$installed/lambda-package" && ! -L "$installed/lambda-package" ]]; then
    installed=$(cd -- "$installed" && pwd -P)
    if [[ -f "$installed/monitor-approved.sha256" && ! -L "$installed/monitor-approved.sha256" ]] &&
       exec 8<"$installed/monitor-approved.sha256" && flock -sn 8 &&
       slot=$("$installed/lambda-package" path monitor) && [[ $slot == "$installed/packages/monitor" ]]; then
        export LAMBDA_MONITOR_DECLARATION="$slot/application.nildata"
    fi
    if [[ -f "$installed/signal-approved.sha256" && ! -L "$installed/signal-approved.sha256" ]] &&
       exec 6<"$installed/signal-approved.sha256" && flock -sn 6 &&
       slot=$("$installed/lambda-package" path signal) && [[ $slot == "$installed/packages/signal" ]]; then
        export LAMBDA_SIGNAL_DECLARATION="$slot/application.nildata"
    fi
fi

# Only the Ny host can request a subscription after the user grants access.
# The upstream supervisor rechecks its package before starting any worker.
if [[ $mode == run && -n ${LAMBDA_MONITOR_DECLARATION:-} ]]; then
    if [[ -x "$installed/watch-monitor" && ! -L "$installed/watch-monitor" ]] &&
       mailbox=$(mktemp -d "$out/lambda-monitor.XXXXXXXX"); then
        export LAMBDA_MONITOR_REQUEST="$mailbox" LAMBDA_MONITOR_OUTPUT="$mailbox"
        "$installed/watch-monitor" "$mailbox" "$mailbox" "$$" 6<&- </dev/null >&2 &
        supervisor=$!
    else
        unset LAMBDA_MONITOR_DECLARATION
    fi
fi
# Pass local media to the provider process only. The profile stores a mode.
ND_CANVAS_IMAGE="$image_path" ND_CANVAS_MOVIE="$movie_path" \
    "$tools/nilinterpreter" --no-ai --strict-bounds --memory-mode=safe "$out/screen.nil" -- "$provider" "${args[@]}" &
screen=$!
status=0
wait "$screen" || status=$?
screen=''
exit "$status"
