#!/usr/bin/env bash
# Build the separate ring-3 Ny planner with the Ny vessel's pinned SDK.
set -euo pipefail
export LC_ALL=C
[[ $# == 1 && -n $1 ]] || { echo 'usage: plan/build.sh OUTPUT_DIRECTORY' >&2; exit 2; }
src=$(cd "$(dirname "$0")" && pwd -P)
sdk=$src/../../../runtime
mkdir -p "$1"
out=$(cd "$1" && pwd -P)
(
    cd "$sdk"
    sha256sum -c - <<'PINS'
7292b787e330aae54f4fe172f03ea436cfba09f7dae70546545c2d4eb40370ea  manifest.json
6764709d059797bce815b51ea73b2adfd8d6404cbcfa0bf21c8b01e9f0a76f26  nilcompiler
df210e55b495fc1d72d4f06c384c504608b4b27561ae5bf890809c91a283929f  nilassembler
8bbcbd145b65b722d74a42b245b21bbaa35f3fb3e7078b364596b860f8b83e10  nillib/native/libnilruntime_freestanding.a
PINS
) >"$out/planner-sdk.txt"
cd "$out"
"$sdk/nilcompiler" --quiet --no-bundle --no-stdlib -o planner.nil "$src/getkey.ny"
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
as --64 --fatal-warnings -o planner-entry.o "$src/entry.S"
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
