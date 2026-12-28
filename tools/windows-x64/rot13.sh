#!/usr/bin/env bash
# One published text filter. The guest receives the original PE after boot.
set -euo pipefail
export LC_ALL=C
mode=${1:-}
case $mode in
    image|smoke|wine) [[ $# == 1 ]] || exit 2 ;;
    run) (( $# <= 2 )) || exit 2 ;;
    launch)
        (( $# == 3 || $# == 4 )) || exit 2
        bundle=$(realpath -e -- "$2")
        ANOMALOUS_ROT13_EXE=$(realpath -e -- "$3")
        shift 2 ;;
    *) echo 'usage: rot13.sh image|smoke|wine|run [TEXT] | launch IMAGE_DIR EXE [TEXT]' >&2; exit 2 ;;
esac
text=${2-Hello, Ny!}
if [[ ! $text =~ ^[[:print:]]{1,16}$ ]]; then
    echo 'Expected 1 to 16 printable ASCII bytes.' >&2
    exit 2
fi
root=$(cd "$(dirname "$0")/../.." && pwd -P)
src=$root/tools/windows-x64
profile=rot13
source "$src/plan/driver.sh"
mkdir -p "$root/build/windows-x64"
run=$(mktemp -d "$root/build/windows-x64/rot13.XXXXXXXX")
echo "ROT13 evidence: $run"
sha256sum "$src"/{rot13.sh,rot13.S,vessel.sh,plan/driver.sh} >"$run/toolchain.txt"
if [[ $mode == image ]]; then
    seal_image
    echo "ROT13 image directory: $run"
    exit 0
fi

if [[ -n ${ANOMALOUS_ROT13_EXE:-} ]]; then
    test -f "$ANOMALOUS_ROT13_EXE"
    head -c 9865 -- "$ANOMALOUS_ROT13_EXE" >"$run/rot13.exe"
    cd "$run"
else
    cd "$run"
    curl -fsS --proto '=https' --max-time 45 --max-filesize 2172956 \
        https://static.ltr-data.se/files/win64/exefiles.zip -o exefiles.zip
    echo '36744cdec89c29b59c15b09ac78da8733064ce05194cd5da6f478bfd7393ef0a  exefiles.zip' | sha256sum -c -
    unzip -p exefiles.zip rot13.exe >rot13.exe
fi
echo "$pin  rot13.exe" >rot13.sha256
sha256sum -c rot13.sha256

# Independent host expectation. Only the input bytes go to the guest.
expected_output() {
    printf '%s' "$1" | tr 'A-Za-z' 'N-ZA-Mn-za-m'
}

if [[ $mode == run || $mode == launch ]]; then
    prepare_disk
    boot_peer "$text" "$(expected_output "$text")" 96M tcg
    sha256sum --status -c verified.sha256
    exit 0
fi

# Exercise both count boundaries, then cover every printable ASCII byte
# with six more chunks. Use the identical inputs for the Wine reference.
samples=(A 'Hello, Ny!' 'Az-Mn 09!!' '0123456789ABCDef')
for ((base=32; base<=126; base+=16)); do
    chunk=''
    for ((i=base; i<base+16 && i<=126; i++)); do
        printf -v next '%b' "\\$(printf '%03o' "$i")"
        chunk+=$next
    done
    samples+=("$chunk")
done
if [[ $mode == wine ]]; then
    wine --version >>toolchain.txt
    export WINEPREFIX="$run/prefix" WINEARCH=win64 DISPLAY= WINEDEBUG=-all
    export WINEDLLOVERRIDES='mscoree,mshtml,winemenubuilder.exe=d'
    trap 'if [[ -d $run/prefix ]]; then rm -r -- "$run/prefix"; fi' EXIT
    for i in "${!samples[@]}"; do
        text=${samples[i]}
        printf '%s' "$text" >"input-$i.bin"
        expected_output "$text" >"expected-$i.bin"
        timeout --kill-after=5s 60 wine ./rot13.exe <"input-$i.bin" >"stdout-$i.bin" 2>>wine.log
        cmp "expected-$i.bin" "stdout-$i.bin"
        printf 'Wine printed %s and exited 0\n' "$(<"stdout-$i.bin")" | tee -a results.txt
    done
    timeout 30 wineserver -w
    exit 0
fi

prepare_disk
for i in "${!samples[@]}"; do
    memory=96M
    if (( i % 2 )); then memory=320M; fi
    text=${samples[i]}
    boot_peer "$text" "$(expected_output "$text")" "$memory" tcg
done
verify_plan_refusals
sha256sum --status -c verified.sha256
