#!/bin/sh
# capture.sh OUT < events.txt   (one width height command x y per line)
# Reuse OUT/capture with the same stdin protocol after the first build.
set -eu
umask 077
: "${1:?usage: capture.sh OUT}"
src=$(CDPATH= cd -- "$(dirname -- "$0")" && pwd)
display=${DISPLAY_ROOT:?Set DISPLAY_ROOT to the NIL display checkout}
mkdir -p -- "$1"
out=$(CDPATH= cd -- "$1" && pwd)
export TMPDIR="$out"
cflags=$(pkg-config --cflags 'sdl2 >= 2.26' pangocairo)
libs=$(pkg-config --libs 'sdl2 >= 2.26' pangocairo)
native="$display/native"
# Build the requested nested provider in the private output directory.
"${CC:-cc}" -std=c11 -O2 -Wall -Wextra -Wpedantic $cflags \
    -I"$native/include" -I"$native/src" -fPIC -shared -Wl,-z,defs \
    -Wl,--version-script="$native/src/linux_exports.map" \
    "$native/src/linux_nested.c" "$native/src/linux_provider.c" \
    -o "$out/linux-nested.so" $libs -lm -pthread
"${CC:-cc}" -std=c11 -O2 -Wall -Wextra -Wpedantic $cflags \
    -I"$native/include" "$src/capture.c" -L"$out" -l:linux-nested.so \
    -Wl,-rpath,'$ORIGIN' -o "$out/capture" $libs -lm -pthread
exec "$out/capture"
