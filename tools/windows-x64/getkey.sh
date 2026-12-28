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
profile=getkey
source "$src/plan/driver.sh"
mkdir -p "$root/build/windows-x64"
run=$(mktemp -d "$root/build/windows-x64/getkey.XXXXXXXX")
echo "GetKey evidence: $run"
sha256sum "$src"/{getkey.ny,getkey.sh,getkey.S,vessel.sh,plan/driver.sh} >"$run/toolchain.txt"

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

prepare_disk

if [[ $mode == run || $mode == launch ]]; then
    if [[ $# == 2 ]]; then
        key=$2
    else
        IFS= read -r -s -n 1 -p 'Press one printable ASCII key: ' key
        echo
    fi
    [[ $key == [[:print:]] ]] || { echo 'Expected one printable ASCII key' >&2; exit 2; }
    input=$(printf '%d' "'$key")
    boot_peer "$key" "$((input | 32))" 96M tcg
else
    for i in "${!keys[@]}"; do
        memory=96M
        if (( i % 2 )); then memory=320M; fi
        if (( i < traced )); then
            boot_peer "${keys[i]}" "${codes[i]}" "$memory" tcg
        fi
        if [[ ${ANOMALOUS_GETKEY_SWEEP:-0} == 1 ]]; then
            boot_peer "${keys[i]}" "${codes[i]}" "$memory" kvm
        fi
    done
    verify_plan_refusals
fi
sha256sum --status -c verified.sha256
