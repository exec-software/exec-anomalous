# Common build isolation and trace checks for the opt-in Windows proofs.
# The caller supplies a private run directory and the repository root.
prepare_vessel() {
    source_root=$run/source
    mkdir -p "$source_root/tools" "$source_root/oculus/src/oculus/lattice"
    trap 'rm -r -- "$source_root"' EXIT
    cd "$root"
    qemu-system-x86_64 --version >>"$run/toolchain.txt"
    sha256sum runtime/manifest.json >>"$run/toolchain.txt"
    cp -a .cargo Cargo.toml Cargo.lock rust-toolchain.toml VERSION boot crates kernel assets targets vessels "$source_root/"
    cp -a tools/xtask tools/desktop-preferences-probe "$source_root/tools/"
    cp oculus/src/oculus/lattice/stage-edges.mat "$source_root/oculus/src/oculus/lattice/"
    ln -s "$(realpath -e runtime)" "$source_root/runtime"
    export CARGO_TARGET_DIR="$source_root/target"
    xtask=(cargo run --locked --package xtask --)
}

retain_vessel() {
    local evidence=$1
    cp build/ny-vessel/{vessel.elf,vessel_rx.bin} build/ny-vessel-test.img "$evidence/"
    cd "$evidence"
    nm -n vessel.elf >symbols.txt
    objdump -d vessel.elf >vessel.disassembly
    sha256sum vessel.elf vessel_rx.bin ny-vessel-test.img >verified.sha256
}

symbol_address() {
    awk -v name="$1" '$3 == name { print $1; found++ } END { exit found != 1 }' symbols.txt
}

require_visits() {
    local address actual
    address=$(symbol_address "$1")
    actual=$(grep -cF "/$address/" "$trace" || true)
    if [[ $actual != "$2" ]]; then
        echo "Expected $2 visits to $1, observed $actual" >&2
        exit 1
    fi
    printf '%s %s %s %s\n' "${visit_label:-$memory}" "$1" "$address" "$actual" | tee -a visits.txt
}
