#!/usr/bin/env bash
# One independently published Windows application, pinned before inspection.
set -euo pipefail
export LC_ALL=C
case ${1:-} in
    inspect|wine|smoke|run) mode=$1 ;;
    *) echo 'usage: tools/windows-x64/getkey.sh inspect|wine|smoke|run [KEY]' >&2; exit 2 ;;
esac
if (( $# > 1 )) && [[ $mode != run || $# != 2 || $2 != [[:print:]] ]]; then
    echo 'Only run accepts a key, one printable ASCII byte.' >&2
    exit 2
fi
root=$(cd "$(dirname "$0")/../.." && pwd -P)
src=$root/tools/windows-x64
sdk=$(cd "${NY_RUNTIME_DIR:?set NY_RUNTIME_DIR to the hosted NIL SDK}" && pwd -P)
mkdir -p "$root/build/windows-x64"
run=$(mktemp -d "$root/build/windows-x64/getkey.XXXXXXXX")
echo "GetKey evidence: $run"
if [[ -n ${ANOMALOUS_GETKEY_EXE:-} ]]; then
    test -f "$ANOMALOUS_GETKEY_EXE"
    head -c 9865 -- "$ANOMALOUS_GETKEY_EXE" >"$run/getkey.exe"
    cd "$run"
else
    cd "$run"
    curl -fsS --proto '=https' --max-time 45 --max-filesize 5645 \
        https://static.ltr-data.se/files/win64/getkey64.zip -o getkey64.zip
    echo '29db97aafbd4f61b911ce36864ed70966c558a051cccf0c96653bc72aecfd79c  getkey64.zip' | sha256sum -c -
    unzip -p getkey64.zip getkey.exe >getkey.exe
fi
echo '2f27a4973bb8a036a1383daac8be8bb2f775d39da37da4e080ca6536e7432cea  getkey.exe' >getkey.sha256
sha256sum -c getkey.sha256
sha256sum "$src"/{getkey.ny,getkey.sh,getkey.S,vessel.sh} "$sdk"/{nilcompiler,nilinterpreter} >toolchain.txt
"$sdk/nilcompiler" --quiet --no-bundle -I "$sdk/nilstd" -o getkey.nil "$src/getkey.ny"
inspect=("$sdk/nilinterpreter" --no-ai --strict-bounds --memory-mode=safe "$run/getkey.nil" --)
"${inspect[@]}" --self-test getkey.exe
"${inspect[@]}" getkey.exe >layout.txt
if [[ $(<layout.txt) != '1024 154 1536 230 2048 12 4096 8192 12288' ]]; then
    echo 'Unexpected GetKey section layout' >&2
    exit 1
fi
if [[ $mode == inspect ]]; then cat layout.txt; exit 0; fi

# The executable echoes the exact byte. It sets bit 5 in the exit code.
# Check against fixed observations as well as allowing a chosen key.
keys=(A a Z 7 @)
codes=(97 97 122 55 96)
# The longer comparison covers every printable byte. Keep the five
# traced keys at the front and run the rest on KVM for the guest sweep.
traced=${#keys[@]}
if [[ ${ANOMALOUS_GETKEY_SWEEP:-0} == 1 && ( $mode == wine || $mode == smoke ) ]]; then
    for ((byte=32; byte<=126; byte++)); do
        case $byte in 65|97|90|55|64) continue ;; esac
        printf -v key '%b' "\\$(printf '%03o' "$byte")"
        keys+=("$key")
        codes+=("$((byte | 32))")
    done
fi
if [[ $mode == wine ]]; then
    wine --version >>toolchain.txt
    export WINEPREFIX="$run/prefix" WINEARCH=win64 DISPLAY= WINEDEBUG=-all
    export WINEDLLOVERRIDES='mscoree,mshtml,winemenubuilder.exe=d'
    trap 'if [[ -d $run/prefix ]]; then rm -r -- "$run/prefix"; fi' EXIT
    for i in "${!keys[@]}"; do
        key=${keys[i]}
        printf '%s' "$key" >"input-$i.bin"
        rc=0
        timeout --preserve-status --kill-after=5s 60 wine ./getkey.exe <"input-$i.bin" >"stdout-$i.bin" 2>>wine.log || rc=$?
        cmp "input-$i.bin" "stdout-$i.bin"
        [[ $rc == "${codes[i]}" ]] || { echo "Unexpected Wine exit $rc" >&2; exit 1; }
        printf 'Wine echoed %q and exited %d\n' "$key" "$rc" | tee -a results.txt
    done
    timeout 30 wineserver -w
    exit 0
fi

source "$src/vessel.sh"
prepare_vessel
read -r code_raw code_size data_raw data_size _ _ code_rva data_rva _ <"$run/layout.txt"
cp "$run/getkey.exe" "$source_root/"
vessel=vessels/anomalous-ny-vessel
# The serial profile selects a distinct peer entry in the payload header.
# The ordinary peer and Ny remain untouched.
{
    cat "$root/$vessel/entry.S"
    printf '\n.set getkey_code_raw, %s\n.set getkey_code_size, %s\n' "$code_raw" "$code_size"
    printf '.set getkey_data_raw, %s\n.set getkey_data_size, %s\n' "$data_raw" "$data_size"
    cat "$src/getkey.S"
} >"$source_root/$vessel/entry.S"
# Use the gap between the PE's live sections for existing native code.
# ld rejects overlap. The normal Ny layout and its two-page limit remain.
sed -e '/anomalous_ny_vessel_compiledcode_start =/i\        KEEP(*(.getkey_code))\n        . = ALIGN(16);' \
    -e '/anomalous_ny_vessel_compiledcode_end =/a\        . = getkey_entry + 0x1000;\n        KEEP(*(.getkey_imports))' \
    "$root/$vessel/vessel.ld" >"$source_root/$vessel/vessel.ld"
cd "$source_root"
sha256sum -c "$run/getkey.sha256"
"${xtask[@]}" ny-serial-peer-image
retain_vessel "$run"
base=$(symbol_address anomalous_ny_vessel_image_start)
entry=$(symbol_address getkey_entry)
imports=$(symbol_address getkey_imports)
text_offset=$((16#$entry - 16#$base))
iat_offset=$((16#$imports - 16#$base))
(( iat_offset - text_offset == data_rva - code_rva ))
cmp -n "$code_size" -i "$code_raw:$text_offset" getkey.exe vessel_rx.bin
cmp -n "$((data_size - 40))" -i "$((data_raw + 40)):$((iat_offset + 40))" getkey.exe vessel_rx.bin
slots=(write_file read_file set_console_mode get_std_handle exit_process)
for i in "${!slots[@]}"; do
    read -r address < <(od -An -tx8 -j "$((iat_offset + 8*i))" -N8 vessel_rx.bin)
    target=$(symbol_address "getkey_${slots[i]}")
    [[ $address == "$target" ]] || { echo "Bad GetKey import slot $i" >&2; exit 1; }
done
echo 'Verified all 154 code bytes, five import addresses and the remaining .rdata bytes.'

boot_getkey() (
    local key=$1 expected=$2 memory=$3 accel=$4 input rc=0 sent=0
    input=$(printf '%d' "'$key")
    local visit_label=$accel-$memory-$input
    local trace=execution-$visit_label.log serial=serial-$visit_label.log
    local options=()
    if [[ $accel == tcg ]]; then
        local low high
        low=$(symbol_address anomalous_ny_vessel_serial_peer_entry)
        high=$(symbol_address getkey_code_end)
        options=(-d exec,nochain -dfilter "0x$low..0x$high" -D "$trace")
    else
        options=(-cpu host)
    fi
    # The UART is reset at boot. Wait until the kernel has initialized it
    # and announced readiness. No key or expected status is in the image.
    coproc guest {
        timeout 60 qemu-system-x86_64 -machine q35 -accel "$accel" -m "$memory" \
            -drive format=raw,file=ny-vessel-test.img,snapshot=on \
            -nic none -no-reboot -display none -monitor none -serial stdio \
            -device isa-debug-exit,iobase=0xf4,iosize=0x04 "${options[@]}"
    }
    local pid=$guest_PID
    exec {out}<&"${guest[0]}" {in}>&"${guest[1]}"
    while IFS= read -r line <&"$out"; do
        printf '%s\n' "$line" >>"$serial"
        if [[ $sent == 0 && $line == *'"event":"kernel.ny_vessel.ready"'* ]]; then
            printf '%s' "$key" >&"$in"
            sent=1
        fi
    done
    wait "$pid" || rc=$?
    if [[ $rc != 33 || $sent != 1 ]]; then
        echo "QEMU failed for $visit_label with status $rc. See $run/$serial" >&2
        exit 1
    fi
    (cd "$source_root" && "${xtask[@]}" verify-ny-serial-peer-transcript "$run/$serial" "$input" "$expected")
    grep -Fq "\"image_bytes\":$(stat -c %s vessel_rx.bin)," "$serial"
    if [[ $accel == tcg ]]; then
        require_visits anomalous_ny_vessel_serial_peer_entry 1
        require_visits getkey_entry 1
        require_visits getkey_get_std_handle 2
        for name in set_console_mode read_file read_returned write_file write_returned exit_process; do
            require_visits "getkey_$name" 1
        done
    fi
    # Display the verified guest values, independently of the test inputs.
    local echo_byte actual_exit echo_char
    echo_byte=$(sed -n '/"event":"kernel.ny_vessel.peer.committed"/s/.*"output_byte":\([0-9]*\).*/\1/p' "$serial")
    actual_exit=$(sed -n '/"run":"peering"/s/.*"code":\([0-9]*\).*/\1/p' "$serial")
    [[ $echo_byte == "$input" && $actual_exit == "$expected" ]]
    printf -v echo_char '%b' "\\$(printf '%03o' "$echo_byte")"
    printf 'GetKey (%s %s) echoed %q and exited %d\n' "$accel" "$memory" "$echo_char" "$actual_exit" | tee -a results.txt
)

if [[ $mode == run ]]; then
    if [[ $# == 2 ]]; then
        key=$2
    else
        IFS= read -r -s -n 1 -p 'Press one printable ASCII key: ' key
        echo
    fi
    [[ $key == [[:print:]] ]] || { echo 'Expected one printable ASCII key' >&2; exit 2; }
    input=$(printf '%d' "'$key")
    boot_getkey "$key" "$((input | 32))" 96M tcg
else
    for i in "${!keys[@]}"; do
        memory=96M
        if (( i % 2 )); then memory=320M; fi
        if (( i < traced )); then
            boot_getkey "${keys[i]}" "${codes[i]}" "$memory" tcg
        fi
        if [[ ${ANOMALOUS_GETKEY_SWEEP:-0} == 1 ]]; then
            boot_getkey "${keys[i]}" "${codes[i]}" "$memory" kvm
        fi
    done
fi
