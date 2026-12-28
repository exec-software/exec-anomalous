#!/usr/bin/env bash
# Build the separate ring-3 Ny planner with the Ny vessel's pinned SDK.
set -euo pipefail
export LC_ALL=C
if [[ $# -lt 1 || $# -gt 2 || -z $1 ]]; then
    echo 'usage: plan/build.sh OUTPUT_DIRECTORY [getkey|rot13]' >&2
    exit 2
fi
profile=${2-getkey}
case $profile in
    getkey) mailbox=0x600000005000 ;;
    rot13) mailbox=0x600000006000 ;;
    *) echo "Unknown Windows planner profile: $profile" >&2; exit 2 ;;
esac
src=$(cd "$(dirname "$0")" && pwd -P)
# Ask the same verifier that packages the native vessel. Use its resolved
# directory for all tools, even if the runtime symlink is later redirected.
# Keep the host tool separate from the copy built in the private vessel
# tree. Each xtask records its own Cargo manifest directory at build time.
sdk=$(cd "$src/../../.." && CARGO_TARGET_DIR="$PWD/target" cargo run --quiet --locked --package xtask -- ny-vessel-sdk-path)
mkdir -p "$1"
out=$(cd "$1" && pwd -P)
(
    cd "$sdk"
    sha256sum manifest.json nilcompiler nilassembler nilinterpreter nillib/native/libnilruntime_freestanding.a
) >"$out/planner-sdk.txt"
cd "$out"
"$sdk/nilcompiler" --quiet --no-bundle --no-stdlib -o planner.nil "$src/$profile.ny"
"$sdk/nilassembler" --unmanaged --freestanding --no-red-zone --code-model large \
    -o planner.o planner.nil
nm -u planner.o | awk '{print $NF}' | sort >planner.imports
diff -u - planner.imports <<'IMPORTS'
nyrt_abi_version
nyrt_context_begin
nyrt_context_end
nyrt_fail
nyrt_profile_site
planner_dword
planner_equal
planner_span
IMPORTS
as --64 --fatal-warnings --defsym "mailbox=$mailbox" -o planner-entry.o "$src/entry.S"
ld --build-id=none --fatal-warnings --no-undefined --orphan-handling=error \
    -nostdlib -static -z max-page-size=0x1000 -T "$src/planner.ld" -o planner.elf \
    planner-entry.o planner.o "$sdk/nillib/native/libnilruntime_freestanding.a"
objdump -d planner.elf >planner.disassembly
if grep -Eq '%([xyz]?mm[0-9]+|st\b)' planner.disassembly; then
    echo 'Unexpected vector or floating-point register in Ny planner' >&2
    exit 1
fi
objcopy -O binary -j .text -j .rodata planner.elf planner.bin
[[ -s planner.bin && $(stat -c %s planner.bin) -le 8192 ]]
