#!/bin/sh
# Give Antimatter its own server and profile. Verify that this is the server
# we launched before giving the view an address. Linux host only.
set -eu
cd "$(dirname "$0")/.."
mode=${1:-run}
case "$mode" in run|smoke) ;; *) exit 2 ;; esac
sdk=${NIL_SDK:-../.runtime/oculus-host}
kit=${DIMENSION_DIR:-../../exec-anomalous-dimension}
antimatter=${ANTIMATTER_DIR:-../../exec-antimatter-next}
webview=${NILWEBVIEW_SRC:-../../exec-nil-framework-webview/src}
web=${NILWEB_SRC:-../../exec-nil-framework-web/src}
provider=${NILWEBVIEW_PROVIDER:-"$(realpath "$sdk")/libnilwebview.so"}
# Antimatter's interpreter must match its own standard library, independently
# of the SDK compiling the WebView client.
server_vm=${ANTIMATTER_SERVER_INTERPRETER:-}
# An opt-in local build of Antimatter's pinned interpreter can accompany
# the desktop SDK. Never apply it implicitly to a different source tree.
if [ -z "$server_vm" ] && [ -z "${ANTIMATTER_DIR:-}" ] && [ -x ../.runtime/oculus-server/bin/nilinterpreter ]; then
    server_vm=../.runtime/oculus-server/bin/nilinterpreter
fi
if [ -n "$server_vm" ]; then
    if [ ! -f "$server_vm" ] || [ ! -x "$server_vm" ]; then
        echo "Expected an executable ANTIMATTER_SERVER_INTERPRETER" >&2
        exit 2
    fi
    server_vm=$(realpath "$server_vm")
fi
case "$provider" in /*) ;; *) echo "Expected an absolute NILWEBVIEW_PROVIDER" >&2; exit 2 ;; esac
for path in "$provider" "$sdk/nilcompiler" "$sdk/nilassembler" "$sdk/nillinker" \
        "$webview/nilwebview/mount.matrix" "$web/nilweb/template/render.matrix" \
        "$kit/code/anomalous.html/open.ny" \
        "$antimatter/scripts/serve.sh" "${ANTIMATTER_RENDERER_DIR:-"$antimatter/dist"}/index.html"; do
    if [ ! -f "$path" ]; then echo "Missing $path. See oculus/README.md" >&2; exit 1; fi
done
if [ -n "${ANTIMATTER_RENDERER_DIR:-}" ]; then
    ANTIMATTER_RENDERER_DIR=$(realpath "$ANTIMATTER_RENDERER_DIR")
    export ANTIMATTER_RENDERER_DIR
fi
umask 077
scratch=$(mktemp -d "${TMPDIR:-/tmp}/oculus-lambda.XXXXXXXX")
server=
client=
cleanup() {
    if [ -n "$client" ]; then
        kill "$client" 2>/dev/null || :
        wait "$client" 2>/dev/null || :
    fi
    if [ -n "$server" ]; then
        kill "$server" 2>/dev/null || :
        wait "$server" 2>/dev/null || :
    fi
    rm -rf -- "$scratch"
}
trap cleanup EXIT
trap 'exit 130' INT
trap 'exit 143' TERM HUP
"$sdk/nilcompiler" --quiet --no-bundle --sdk-path "$sdk/nilstd" -I "$webview" -I "$web" \
    -o "$scratch/view.nil" src/oculus/lambda/web.ny "$kit/code/anomalous.html/open.ny"
"$sdk/nilassembler" -o "$scratch/view.o" "$scratch/view.nil"
"$sdk/nillinker" -o "$scratch/view" "$scratch/view.o"

port=${ANTIMATTER_PORT:-$(shuf -n 1 -i 49152-65535)}
case "$port" in ''|0*|*[!0-9]*|??????*) echo "Invalid port" >&2; exit 2 ;; esac
if [ "$port" -gt 65535 ]; then echo "Invalid port" >&2; exit 2; fi
token=$(od -An -N16 -tx1 /dev/urandom | tr -d ' \n')
[ "${#token}" -eq 32 ] || exit 1
# Keep the smoke independent of the user's profile, even with overrides.
if [ "$mode" = smoke ]; then
    mkdir "$scratch/data" "$scratch/cache" "$scratch/config"
    export ANTIMATTER_STATE_DIR="$scratch/profile" ANTIMATTER_KEYRING=off MESA_SHADER_CACHE_DISABLE=true
    export XDG_DATA_HOME="$scratch/data" XDG_CACHE_HOME="$scratch/cache" XDG_CONFIG_HOME="$scratch/config"
else
    export ANTIMATTER_STATE_DIR="${ANTIMATTER_STATE_DIR:-${XDG_DATA_HOME:-"$HOME/.local/share"}/oculus-lambda}"
fi
export ANTIMATTER_PORT="$port" ANTIMATTER_READY_TOKEN="$token"
# The server has its own pinned NIL ABI and standard library.
(
    unset NIL_SDK NIL_COMPILER NIL_INTERPRETER NIL_BUILDER NIL_STD NIL_STDLIB_PATH NIL_WEB_ROOT
    if [ -n "$server_vm" ]; then export NIL_INTERPRETER="$server_vm"; fi
    # A test server must not join the user's inter-instance relay.
    if [ "$mode" = smoke ]; then unset XDG_RUNTIME_DIR; fi
    cd "$antimatter"
    exec ./scripts/serve.sh
) &
server=$!
attempt=0
until [ "$(curl --noproxy '*' -fs --max-time 1 "http://127.0.0.1:$port/healthz" || :)" = "$token" ]; do
    if ! kill -0 "$server" 2>/dev/null || [ "$attempt" -ge 600 ]; then
        echo "Antimatter did not confirm readiness on port $port" >&2
        exit 1
    fi
    sleep 0.2
    attempt=$((attempt + 1))
done
unset ANTIMATTER_READY_TOKEN
run_smoke() {
    "$@" > "$scratch/result" &
    client=$!
    status=0
    wait "$client" || status=$?
    client=
    cat "$scratch/result"
    if ! kill -0 "$server" 2>/dev/null; then
        echo "Antimatter stopped during the smoke. Check its pinned SDK or set ANTIMATTER_SERVER_INTERPRETER." >&2
        return 1
    fi
    [ "$status" -eq 0 ] || return "$status"
    grep -Fxq 'Lambda mounted and the same-origin bridge replied' "$scratch/result"
    grep -Fxq 'Lambda resized in its native slot and retained the same document' "$scratch/result"
    grep -Fxq 'Agnes placed a note matching both inspection and the visible editor' "$scratch/result"
    grep -Fxq 'Agnes removed the note and the original Lambda field returned' "$scratch/result"
}
if [ "$mode" = smoke ]; then
    run_smoke "$sdk/nilinterpreter" --no-ai "$scratch/view.nil" -- "$provider" "$port" smoke
    run_smoke "$scratch/view" "$provider" "$port" smoke
else
    "$scratch/view" "$provider" "$port" run &
    client=$!
    wait "$client"
    client=
fi
