#!/usr/bin/env bash
# This proof only builds the checked-in client. No caller-supplied images.
set -euo pipefail
if [[ $# != 1 || ( $1 != inspect && $1 != guest && $1 != wine ) ]]; then
    echo 'usage: tools/windows-x64/proof.sh inspect|guest|wine' >&2
    exit 2
fi
mode=$1
root=$(cd "$(dirname "$0")/../.." && pwd -P)
src=$root/tools/windows-x64
sdk=$(cd "${NY_RUNTIME_DIR:?set NY_RUNTIME_DIR to a hosted NIL SDK with checked binary readers}" && pwd -P)
mkdir -p "$root/build/windows-x64"
run=$(mktemp -d "$root/build/windows-x64/run.XXXXXXXX")
echo "Windows x64 evidence: $run"
cd "$run"
{
    clang-18 --version
    lld-link-18 --version
    sha256sum "$src"/{client.c,kernel32.def,bridge.S,inspect.ny,proof.sh} "$sdk"/{nilcompiler,nilinterpreter}
} >toolchain.txt
"$sdk/nilcompiler" --quiet --no-bundle -I "$sdk/nilstd" -o inspect.nil "$src/inspect.ny"
inspect=("$sdk/nilinterpreter" --no-ai --strict-bounds --memory-mode=safe "$run/inspect.nil" --)
llvm-dlltool-18 -m i386:x86-64 -d "$src/kernel32.def" -l kernel32.lib

# Independent identities couple the bridge's stack slot, message location
# and RIP-relative addressing to reviewed machine code. Inspection alone
# never authorizes execution.
build_client() (
    local profile=$1 digest=$2 layout=$3
    shift 3
    mkdir "$run/$profile"
    cd "$run/$profile"
    clang-18 --target=x86_64-pc-windows-msvc -std=c11 -Oz -ffreestanding -fno-builtin \
        -fno-stack-protector -fno-unwind-tables -fno-asynchronous-unwind-tables \
        -mgeneral-regs-only -Wall -Wextra -Werror "$@" -c "$src/client.c" -o client.obj
    lld-link-18 /nologo /nodefaultlib /machine:x64 /entry:windows_entry /subsystem:console \
        /fixed /timestamp:0 /merge:.rdata=.text /out:client.exe client.obj ../kernel32.lib
    llvm-readobj-18 --file-headers --sections --coff-imports client.exe >headers.txt
    llvm-objdump-18 -d client.exe >client.disassembly
    "${inspect[@]}" --self-test client.exe
    "${inspect[@]}" client.exe >layout.txt
    sha256sum client.exe >client.sha256
    echo "$profile: $(<layout.txt)"
    if [[ $(<layout.txt) != "$layout" || $(<client.sha256) != "$digest  client.exe" ]]; then
        echo "Unreviewed Windows $profile fixture. Inspect $PWD before updating any pin." >&2
        exit 1
    fi
)

build_client console a25391a7fc0c1da4c2b1c5087f2dab84d5e66b1ef81fcb35594ade8c482576fd '512 264 0 168 176'
if [[ $mode == wine ]]; then
    # Only compare the shared successful path. The refusals express the
    # guest's narrower policy and must never run against a host API.
    cd "$run/console"
    wine --version >>"$run/toolchain.txt"
    export WINEPREFIX="$run/prefix" WINEARCH=win64 DISPLAY= WINEDEBUG=-all
    export WINEDLLOVERRIDES='mscoree,mshtml,winemenubuilder.exe=d'
    trap 'rm -rf -- "$run/prefix"' EXIT
    status=0
    timeout 60 wine ./client.exe >stdout.bin 2>wine.log || status=$?
    timeout 30 wineserver -w
    if [[ $status != 23 ]]; then
        echo "Expected Wine status 23, received $status. See $PWD/wine.log" >&2
        exit 1
    fi
    printf '%s' 'ny saw the rite succeed' | cmp - stdout.bin
    echo 'Wine returned 23 and wrote the expected 23 bytes.'
    exit 0
fi
build_client refusals 62cca687eadff9f434c219f6ca14e07f730fd925072c02f992e4fbe6af58ab78 '512 504 0 400 408' -Dwindows_refusals
if [[ $mode == inspect ]]; then exit 0; fi

# Isolate both proof images from the ordinary Ny build and its evidence.
source_root=$run/source
mkdir -p "$source_root/tools" "$source_root/oculus/src/oculus/lattice"
trap 'rm -rf -- "$source_root"' EXIT
cd "$root"
qemu-system-x86_64 --version >>"$run/toolchain.txt"
sha256sum runtime/manifest.json >>"$run/toolchain.txt"
cp -a .cargo Cargo.toml Cargo.lock rust-toolchain.toml VERSION boot crates kernel assets targets vessels "$source_root/"
cp -a tools/xtask tools/desktop-preferences-probe "$source_root/tools/"
cp oculus/src/oculus/lattice/stage-edges.mat "$source_root/oculus/src/oculus/lattice/"
ln -s "$(realpath -e runtime)" "$source_root/runtime"
export CARGO_TARGET_DIR="$source_root/target"
xtask=(cargo run --locked --package xtask --)

symbol_address() {
    awk -v name="$1" '$3 == name { print $1; found++ } END { exit found != 1 }' symbols.txt
}

# The ordinary Ny transcript would also pass without the bridge. Check
# execution at the linked PE entry, both imports and the native return.
require_visits() {
    local address actual
    address=$(symbol_address "$1")
    actual=$(grep -cF "/$address/" "$trace" || true)
    if [[ $actual != "$2" ]]; then
        echo "Expected $2 visits to $1, observed $actual" >&2
        exit 1
    fi
    printf '%s %s %s %s\n' "$memory" "$1" "$address" "$actual" | tee -a visits.txt
}

guest_proof() (
    local profile=$1 attempts=$2
    local evidence=$run/$profile
    read -r raw size entry handles writes <"$evidence/layout.txt"
    cp "$evidence/client.exe" "$source_root/"
    # The peer and failure stubs in the original assembly still write directly.
    # Only calls from the unchanged Ny object go through the private wrapper.
    binding=vessels/anomalous-ny-vessel/entry.S
    {
        sed 's/anomalous_rite_console_write/windows_native_write/g' "$root/$binding"
        printf '\n.set pe_raw, %s\n.set pe_size, %s\n.set pe_entry, %s\n' "$raw" "$size" "$entry"
        printf '.set pe_handles, %s\n.set pe_writes, %s\n' "$handles" "$writes"
        cat "$src/bridge.S"
    } >"$source_root/$binding"
    cd "$source_root"
    sha256sum -c "$evidence/client.sha256"
    "${xtask[@]}" ny-vessel-image
    cp build/ny-vessel/{vessel.elf,vessel_rx.bin} build/ny-vessel-test.img "$evidence/"
    cd "$evidence"
    nm -n vessel.elf >symbols.txt
    objdump -d vessel.elf >vessel.disassembly
    sha256sum vessel.elf vessel_rx.bin ny-vessel-test.img >verified.sha256

    # Compare all bytes on both sides of the IAT. Resolve the expected
    # pointers independently from the linked symbols on this x86-64 host.
    base=$(symbol_address anomalous_ny_vessel_image_start)
    section=$(symbol_address windows_section)
    offset=$((16#$section - 16#$base))
    tail_offset=$((writes + 8))
    cmp -n "$handles" -i "$raw:$offset" client.exe vessel_rx.bin
    cmp -n "$((size - tail_offset))" -i "$((raw + tail_offset)):$((offset + tail_offset))" client.exe vessel_rx.bin
    read -r handle_target write_target < <(od -An -tx8 -j "$((offset + handles))" -N16 vessel_rx.bin)
    if [[ $handle_target != "$(symbol_address windows_get_std_handle)" ||
          $write_target != "$(symbol_address windows_write_file)" ]]; then
        echo 'Windows IAT does not name the linked guest functions' >&2
        exit 1
    fi

    image_size=$(stat -c %s vessel_rx.bin)
    start=$(symbol_address anomalous_rite_console_write)
    end=$(symbol_address windows_end)
    for memory in 96M 320M; do
        status=0
        trace="execution-$memory.log"
        serial="serial-$memory.log"
        timeout 60 qemu-system-x86_64 -machine q35 -accel tcg -m "$memory" \
            -drive format=raw,file=ny-vessel-test.img,snapshot=on -no-reboot -display none -monitor none \
            -serial "file:$serial" -device isa-debug-exit,iobase=0xf4,iosize=0x04 \
            -d exec,nochain -dfilter "0x$start..0x$end" -D "$trace" || status=$?
        if [[ $status != 33 ]]; then
            echo "Windows $profile failed at $memory with QEMU status $status" >&2
            exit 1
        fi
        (cd "$source_root" && "${xtask[@]}" verify-ny-vessel-transcript "$evidence/$serial")
        if ! grep -Fq "\"image_bytes\":$image_size," "$serial"; then
            echo "Guest loaded a different Ny image size at $memory" >&2
            exit 1
        fi
        require_visits windows_entry 1
        require_visits windows_get_std_handle 1
        require_visits windows_write_file "$attempts"
        require_visits windows_write_committed 1
    done
)
guest_proof console 1
guest_proof refusals 6
echo 'Windows x64 passed at 96 and 320 MiB. Both clients wrote 23 bytes once and returned to Ny.'
