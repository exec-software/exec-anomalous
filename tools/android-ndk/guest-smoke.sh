#!/usr/bin/env bash
# Use the normal application proof unchanged, with a private NDK entry build.
# Leave the normal Linux image, its evidence and Cargo cache untouched.
set -euo pipefail
if (( $# != 0 )); then
    echo 'usage: ANDROID_NDK_HOME=/path/to/ndk tools/android-ndk/guest-smoke.sh' >&2
    exit 2
fi
root=$(cd "$(dirname "$0")/../.." && pwd -P)
ndk=$(cd "${ANDROID_NDK_HOME:?set ANDROID_NDK_HOME to an installed Android NDK}" && pwd -P)
clang="$ndk/toolchains/llvm/prebuilt/linux-x86_64/bin/x86_64-linux-android35-clang"
if [[ ! -x $clang || ! -f $ndk/source.properties ]]; then
    echo "missing the Android NDK x86_64 API 35 compiler or source.properties in $ndk" >&2
    exit 1
fi
mkdir -p "$root/build/android-ndk-guest"
run=$(mktemp -d "$root/build/android-ndk-guest/run.XXXXXXXX")
source_root="$run/source"
echo "Android NDK guest evidence: $run"
# xtask resolves all deployment images and Cargo target paths from its own
# repository root. A fresh copy isolates the complete boot and pixel oracle.
mkdir -p "$source_root/tools" "$source_root/target/android-ndk"
trap 'rm -rf -- "$source_root"' EXIT
cd "$root"
cp -a .cargo Cargo.toml Cargo.lock rust-toolchain.toml VERSION boot crates kernel assets targets vessels "$source_root/"
cp -a tools/xtask tools/desktop-preferences-probe "$source_root/tools/"
cd "$source_root"
export CARGO_TARGET_DIR="$source_root/target"
export ANOMALOUS_NDK_GUEST_ROOT="$source_root"
client=vessels/anomalous-linux-client/src
objects=target/android-ndk
# Rename only the assembly call target. The kernel still enters the same
# process entry, and the two inspected SYSCALL sites stay in entry.S.
"$clang" -ffreestanding -fno-pic -fno-pie -c "$client/entry.S" \
    -Danomalous_linux_client_run=anomalous_android_ndk_start -o "$objects/entry.o"
"$clang" -std=c11 -Os -ffreestanding -fno-builtin -fno-stack-protector \
    -fno-pic -fno-pie -mgeneral-regs-only -fno-unwind-tables -fno-asynchronous-unwind-tables \
    -Wall -Wextra -Werror -c "$client/android_startup.c" -o "$objects/startup.o"
{
    grep '^Pkg.Revision' "$ndk/source.properties"
    "$clang" --version
    sha256sum "$client/entry.S" "$client/android_startup.c" "$objects/"*.o
} > "$run/toolchain.txt"

cargo run --locked --package xtask -- linux-application-smoke 2>&1 | tee "$run/smoke.log"
# xtask verified the complete linked RX bytes against the compact deployment,
# loader and final kernel. Also require the NDK path in that exact client.
image=build/linux-application/client.elf
for symbol in anomalous_linux_client_entry anomalous_android_ndk_start; do
    objdump -d --disassemble="$symbol" "$image" > "$run/$symbol.disassembly"
done
require_call() {
    if ! grep -Eq "[[:space:]]callq?[[:space:]]+[[:xdigit:]]+[[:space:]]+<$2>" "$run/$1.disassembly"; then
        echo "missing call from $1 to $2 in the deployed client" >&2
        exit 1
    fi
}
require_call anomalous_linux_client_entry anomalous_android_ndk_start
require_call anomalous_android_ndk_start anomalous_linux_client_syscall3
require_call anomalous_android_ndk_start anomalous_linux_client_run
cp "$objects/"*.o "$image" build/linux-application/{qualification.txt,deployment.elf} \
    build/linux-application{.ppm,-capture.json} build/qemu_linux_application_*.log "$run/"
sha256sum build/kernel.elf build/linux-application-test.img "$image" > "$run/verified.sha256"
echo "Verified the Android API 35 NDK entry, raw syscall and Rust editor handoff at 96 and 320 MiB."
