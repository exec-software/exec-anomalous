#!/usr/bin/env bash
# One independently published Windows application, pinned before inspection.
set -euo pipefail
export LC_ALL=C
case ${1:-} in
    inspect|wine|smoke|image) [[ $# == 1 ]] || exit 2 ;;
    run) (( $# <= 2 )) || exit 2 ;;
    launch) (( $# == 3 || $# == 4 )) || exit 2 ;;
    *) echo 'usage: getkey.sh inspect|wine|smoke|image|run [KEY] | launch IMAGE_DIR EXE [KEY]' >&2; exit 2 ;;
esac
mode=$1
if [[ $mode == launch ]]; then
    bundle=$(realpath -e -- "$2")
    ANOMALOUS_GETKEY_EXE=$(realpath -e -- "$3")
    shift 2
fi
if [[ $# == 2 && $2 != [[:print:]] ]]; then
    echo 'Expected one printable ASCII byte.' >&2
    exit 2
fi
root=$(cd "$(dirname "$0")/../.." && pwd -P)
src=$root/tools/windows-x64
source "$src/vessel.sh"
source "$src/plan/package.sh"
mkdir -p "$root/build/windows-x64"
run=$(mktemp -d "$root/build/windows-x64/getkey.XXXXXXXX")
echo "GetKey evidence: $run"
sha256sum "$src"/{getkey.ny,getkey.sh,getkey.S,vessel.sh} >"$run/toolchain.txt"

# The loader build is independent of the publisher file and hosted SDK.
seal_image() {
    prepare_vessel
    prepare_planned_peer
    build_planned_peer
    cd "$source_root"
    retain_vessel "$run"
    verify_planned_peer
    sha256sum symbols.txt plan/symbols.txt >>verified.sha256
}

if [[ $mode == image ]]; then
    seal_image
    echo "GetKey image directory: $run"
    exit 0
fi

sdk=$(cd "${NY_RUNTIME_DIR:?set NY_RUNTIME_DIR to the hosted NIL SDK}" && pwd -P)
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
pin=2f27a4973bb8a036a1383daac8be8bb2f775d39da37da4e080ca6536e7432cea
echo "$pin  getkey.exe" >getkey.sha256
sha256sum -c getkey.sha256
sha256sum "$sdk"/{nilcompiler,nilinterpreter} >>toolchain.txt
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

if [[ $mode == launch ]]; then
    # Copy exactly the known data files into the new run. Never execute a
    # host program from the supplied directory or interpret its manifest.
    mkdir plan
    assets=(vessel.elf vessel_rx.bin ny-vessel-test.img plan/planner.bin plan/planner.elf symbols.txt plan/symbols.txt)
    for asset in "${assets[@]}"; do
        [[ -f "$bundle/$asset" ]]
        cp -- "$bundle/$asset" "$asset"
    done
    sha256sum "${assets[@]}" >verified.sha256
    cmp verified.sha256 "$bundle/verified.sha256"
    plan_trace_range="0x$(symbol_address anomalous_ny_vessel_image_start)+0x2000"
    qemu-system-x86_64 --version >>toolchain.txt
    source_root=$root
    export CARGO_TARGET_DIR="$root/build/windows-x64/host"
    xtask=(cargo run --quiet --locked --package xtask --)
else
    seal_image
fi
sha256sum --status -c getkey.sha256

# One versioned envelope on COM1. A second, separate handshake supplies
# the user's key only after the guest accepts the complete application.
send_image() {
    case $1 in
        ny_plan_frame_invalid) printf 'NYI2\x88\x26\0\0'; return ;;
        ny_plan_length_invalid) printf 'NYI1\x89\x26\0\0'; return ;;
    esac
    printf 'NYI1\x88\x26\0\0'
    if [[ $1 == ny_plan_transfer_failed ]]; then head -c 200 -- "$2"; return; fi
    cat -- "$2"
    if [[ $1 == ny_plan_trailer_invalid ]]; then printf 'END2'; else printf 'END1'; fi
}

boot_getkey() (
    local key=$1 expected=$2 memory=$3 accel=$4 input rc=0 sent=0
    input=$(printf '%d' "'$key")
    local refusal=${5:-} application=${6:-getkey.exe} image=ny-vessel-test.img
    local accepted='{"schema":1,"event":"kernel.ny_vessel.image.accepted","level":"info","transport":"com1","input_bytes":9864,"sha256":"'"$pin"'"}'
    local visit_label=$accel-$memory-$input
    if [[ -n $refusal ]]; then
        visit_label=$refusal
    fi
    local trace=execution-$visit_label.log serial=serial-$visit_label.log
    local options=()
    if [[ $accel == tcg ]]; then
        options=(-d exec,nochain -dfilter "$plan_trace_range" -D "$trace")
    else
        options=(-cpu host)
    fi
    # The UART is reset at boot. Wait until the kernel has initialized it
    # and announced readiness. Every case boots the same loader disk.
    coproc guest {
        timeout 60 qemu-system-x86_64 -machine q35 -accel "$accel" -m "$memory" \
            -drive "format=raw,file=$image,snapshot=on" \
            -nic none -no-reboot -display none -monitor none -serial stdio \
            -device isa-debug-exit,iobase=0xf4,iosize=0x04 "${options[@]}"
    }
    local pid=$guest_PID
    exec {out}<&"${guest[0]}" {in}>&"${guest[1]}"
    while IFS= read -r line <&"$out"; do
        printf '%s\n' "$line" >>"$serial"
        if [[ $sent == 0 && $line == *'"event":"kernel.ny_vessel.ready"'* ]]; then
            send_image "$refusal" "$application" >&"$in"
            sent=1
        elif [[ $sent == 1 && -z $refusal && ${line%$'\r'} == "$accepted" ]]; then
            printf '%s' "$key" >&"$in"
            sent=2
        fi
    done
    wait "$pid" || rc=$?
    if [[ -n $refusal ]]; then
        [[ $rc == 35 && $sent == 1 ]] || { echo "Expected a guest refusal for $refusal" >&2; exit 1; }
        # Require the identical 96 MiB startup through ready, followed by
        # just the specific failure. No task-entered event is permitted.
        {
            sed '/"event":"kernel.ny_vessel.ready"/q' serial-tcg-96M-65.log
            printf '{"schema":1,"event":"kernel.ny_vessel.failed","level":"fatal","reason":"%s"}\r\n' "$refusal"
        } | cmp - "$serial"
        verify_planned_visits "$refusal"
        echo "Guest refused $refusal before peer entry" | tee -a plan/refusals.txt
        exit 0
    fi
    if [[ $rc != 33 || $sent != 2 ]]; then
        echo "QEMU failed for $visit_label with status $rc. See $run/$serial" >&2
        exit 1
    fi
    (cd "$source_root" && "${xtask[@]}" verify-ny-sectioned-peer-transcript "$run/$serial" "$input" "$expected")
    grep -Fq "\"image_bytes\":$(stat -c %s vessel_rx.bin)," "$serial"
    if [[ $accel == tcg ]]; then
        verify_planned_visits
    fi
    # Display the verified guest values, independently of the test inputs.
    local echo_byte actual_exit echo_char
    echo_byte=$(sed -n '/"event":"kernel.ny_vessel.peer.committed"/s/.*"output_byte":\([0-9]*\).*/\1/p' "$serial")
    actual_exit=$(sed -n '/"run":"peering"/s/.*"code":\([0-9]*\).*/\1/p' "$serial")
    [[ $echo_byte == "$input" && $actual_exit == "$expected" ]]
    printf -v echo_char '%b' "\\$(printf '%03o' "$echo_byte")"
    printf 'GetKey (%s %s) echoed %q and exited %d\n' "$accel" "$memory" "$echo_char" "$actual_exit" | tee -a results.txt
)

if [[ $mode == run || $mode == launch ]]; then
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
    verify_plan_refusals
fi
sha256sum --status -c verified.sha256
