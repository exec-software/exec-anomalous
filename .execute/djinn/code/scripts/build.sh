#!/bin/sh
# Copyright (C) MMVIII - MMXXVI Execute Software.  All rights reserved.
# Rebuild the shipped Matrix tool without requiring a working Djinn bundle.
set -eu
here=$(CDPATH='' cd -P -- "$(dirname -- "$0")/.." && pwd)
pipeline=$(CDPATH='' cd -P -- "$here/../.." && pwd)
sdk=${NIL_SDK:-"$pipeline/djinn-runtime/nil-sdk"}
case $sdk in /*) ;; *) sdk="$PWD/$sdk" ;; esac
compiler="$sdk/nilcompiler"
stdlib="$sdk/nilstd"
if [ -d "$sdk/nilstd/src" ]; then
    for dir in .execute/djinn-void/cmake/bin build/cmake/bin build/bin; do
        if [ -f "$sdk/$dir/nilcompiler" ] && [ -x "$sdk/$dir/nilcompiler" ]; then
            compiler="$sdk/$dir/nilcompiler"
            stdlib="$sdk/nilstd/src"
            break
        fi
    done
fi
if [ ! -f "$compiler" ] || [ ! -x "$compiler" ] || [ ! -d "$stdlib" ]; then
    printf '%s\n' 'Set NIL_SDK to an installed NIL SDK or a built framework checkout.' >&2
    exit 2
fi
work=$(mktemp -d "$pipeline/djinn-void/bootstrap.XXXXXXXX")
trap 'rm -rf -- "$work"' EXIT
trap 'exit 1' INT TERM HUP
cd "$here"
NIL_STRICT_BOUNDS=1 "$compiler" -I "$stdlib" -I src src/main.matrix -o "$work/djinn.an"
chmod 755 "$work/djinn.an"
"$work/djinn.an" version
mv -f -- "$work/djinn.an" "$pipeline/djinn.an"
