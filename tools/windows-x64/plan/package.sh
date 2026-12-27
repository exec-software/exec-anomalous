# Sourced by getkey.sh after vessel.sh. Everything the proof builds, links
# or modifies lives under its private run directory.
prepare_planned_peer() (
    cd "$root"
    local vessel=vessels/anomalous-ny-vessel carrier=$source_root/build/ny-plan
    mkdir -p "$carrier"
    sha256sum "$src/plan"/{build.sh,entry.S,getkey.ny,package.sh,planner.ld} >>"$run/toolchain.txt"
    bash "$src/plan/build.sh" "$run/plan"
    nm -n "$run/plan/planner.elf" >"$run/plan/symbols.txt"
    cp "$run/plan/planner.bin" "$carrier/"

    # Keep the reviewed RIP-relative spacing with native code in the gap.
    # ld rejects overlaps. Both placement policy and template fit in 8 KiB.
    cat "$root/$vessel/entry.S" "$src/getkey.S" >"$source_root/$vessel/entry.S"
    sed -e '/anomalous_ny_vessel_compiledcode_start =/i\        KEEP(*(.getkey_code))\n        . = ALIGN(16);' \
        -e '/anomalous_ny_vessel_compiledcode_end =/a\        . = getkey_entry + 0x1000;\n        KEEP(*(.getkey_imports))' \
        -e '/anomalous_ny_vessel_image_end =/i\    .ny_peer_policy anomalous_ny_vessel_image_start + 0x1f40 : { KEEP(*(.ny_peer_policy)) } :image' \
        "$root/$vessel/vessel.ld" >"$source_root/$vessel/vessel.ld"

    # The planner, complete file and terminal return address travel in
    # separate, bounded spans of kernel rodata outside the RX template.
    cat >"$carrier/payload.S" <<'ASM'
.section .rodata.ny_plan,"a",@progbits
.balign 16
.global x86_64_ny_plan_code_start, x86_64_ny_plan_code_end
x86_64_ny_plan_code_start:
.incbin "planner.bin"
x86_64_ny_plan_code_end:
.global x86_64_ny_plan_input_start, x86_64_ny_plan_input_end
x86_64_ny_plan_input_start:
.incbin "input.bin"
x86_64_ny_plan_input_end:
.if x86_64_ny_plan_input_end - x86_64_ny_plan_input_start != 9864
.error "unexpected planner input extent"
.endif
.balign 8
.global x86_64_ny_plan_exit
x86_64_ny_plan_exit:
.quad planner_exit_return
.section .note.GNU-stack,"",@progbits
ASM
    printf '\nINPUT(build/ny-plan/payload.o)\n' >>"$source_root/boot/threshold/x86_64/kernel.ld"
)

build_planned_peer() (
    local carrier=$source_root/build/ny-plan return_address
    return_address=$(cd "$run/plan" && symbol_address planner_exit_return)
    cp -- "$1" "$carrier/input.bin"
    cd "$carrier"
    as --64 --fatal-warnings --defsym "planner_exit_return=0x$return_address" -o payload.o payload.S
    cd "$source_root"
    "${xtask[@]}" ny-planned-peer-image
)

# Compare the final linked carrier with its original inputs. The carrier
# itself is temporary. Its offsets and hashes remain in the run directory.
verify_plan_carrier() (
    cd "$source_root/build"
    nm -n kernel.elf | awk '$3 ~ /^(kernel_rodata_(start|end)|x86_64_ny_plan_)/' >ny-plan/symbols.txt
    objcopy -O binary -j .rodata kernel.elf ny-plan/rodata.bin
    cd ny-plan
    local base start end name reference exit_slot actual
    base=$(symbol_address kernel_rodata_start)
    for name in code input; do
        start=$(symbol_address "x86_64_ny_plan_${name}_start")
        end=$(symbol_address "x86_64_ny_plan_${name}_end")
        if [[ $name == code ]]; then reference=$run/plan/planner.bin; else reference=${1:-$run/getkey.exe}; fi
        (( 16#$end - 16#$start == $(stat -c %s "$reference") ))
        cmp -n "$((16#$end - 16#$start))" -i "0:$((16#$start - 16#$base))" "$reference" rodata.bin
    done
    exit_slot=$(symbol_address x86_64_ny_plan_exit)
    read -r actual < <(od -An -tx8 -j "$((16#$exit_slot - 16#$base))" -N8 rodata.bin)
    [[ $actual == "$(cd "$run/plan" && symbol_address planner_exit_return)" ]]
    if [[ $# == 0 ]]; then cp symbols.txt "$run/plan/carrier-symbols.txt"; fi
)

verify_planned_peer() {
    verify_plan_carrier
    local base entry imports policy text_offset data_offset i target address name
    local code_raw code_size data_raw data_size code_rva data_rva
    read -r code_raw code_size data_raw data_size _ _ code_rva data_rva _ <layout.txt
    base=$(symbol_address anomalous_ny_vessel_image_start)
    entry=$(symbol_address getkey_entry)
    imports=$(symbol_address getkey_imports)
    policy=$(symbol_address getkey_policy)
    text_offset=$((16#$entry - 16#$base))
    data_offset=$((16#$imports - 16#$base))
    (( data_offset - text_offset == data_rva - code_rva ))
    (( 16#$policy - 16#$base == 0x1f40 && $(stat -c %s vessel_rx.bin) == 0x1fe8 ))
    cmp -n "$code_size" -i "0:$text_offset" /dev/zero vessel_rx.bin
    cmp -n "$data_size" -i "0:$data_offset" /dev/zero vessel_rx.bin

    # Reconstruct the expected transfer list from the hosted inspection
    # and the five reviewed imports. Compare every byte of the linked policy.
    local targets=(entry imports exit_process get_std_handle read_file set_console_mode write_file)
    local slots=(4 2 3 1 0)
    for i in "${!targets[@]}"; do
        name=getkey_${targets[i]}
        target=$(symbol_address "$name")
        read -r address < <(od -An -tx8 -j "$((0x1f40 + 8*i))" -N8 vessel_rx.bin)
        [[ $address == "$target" ]] || { echo "Unexpected policy address for $name" >&2; return 1; }
    done
    local delta=$((data_rva - code_rva))
    {
        echo "0 $code_raw 0 $code_size"
        for i in "${!slots[@]}"; do
            echo "1 $((8 * slots[i])) $((delta + 8*i)) 8"
        done
        echo "0 $((data_raw + 40)) $((delta + 40)) $((data_size - 40))"
    } >plan/expected-spans.txt
    od -An -v -tu4 -w16 -j "$((0x1f40 + 56))" -N112 vessel_rx.bin | awk '{$1=$1; print}' >plan/linked-spans.txt
    cmp plan/expected-spans.txt plan/linked-spans.txt
    sha256sum -c getkey.sha256
    sha256sum plan/planner.bin plan/planner.elf getkey.exe >>verified.sha256
    # The two independent user address spaces share this two-page window.
    [[ $(cd plan && symbol_address planner_entry) == "$base" ]]
    plan_trace_range="0x$base+0x2000"
    echo 'Verified the complete PE and planner in kernel rodata, both empty template ranges and all seven transfers.'
}

# Ny and the planner use the same entry address. Identify the planner by
# its final submission and count only its own block of execution. Keep
# both the original TCG log and the two slices used for counting.
verify_planned_visits() (
    local first last start submit name spans=7
    if [[ ${1:-} == ny_plan_declined ]]; then spans=0; fi
    start=$(cd plan && symbol_address planner_entry)
    submit=$(cd plan && symbol_address planner_submit)
    read -r first last < <(awk -v start="/$start/" -v submit="/$submit/" '
        index($0, start) { entry = NR }
        index($0, submit) { count++; first = entry; last = NR }
        END { if (count == 1 && first && first < last) print first, last }
    ' "$trace") || { echo 'Missing or ambiguous Ny planner execution' >&2; exit 1; }
    sed -n "${first},${last}p" "$trace" >"plan/$trace"
    (
        cd plan
        require_visits planner_entry 1
        require_visits __ny_entry 1
        require_visits planner_span "$spans"
        require_visits planner_submit 1
    )
    tail -n "+$((last+1))" "$trace" >"after-$trace"
    trace=after-$trace
    if [[ -n ${1:-} ]]; then
        require_visits anomalous_ny_vessel_serial_peer_entry 0
        require_visits getkey_entry 0
        exit 0
    fi
    require_visits anomalous_ny_vessel_serial_peer_entry 1
    require_visits getkey_entry 1
    require_visits getkey_get_std_handle 2
    for name in set_console_mode read_file read_returned write_file write_returned exit_process; do
        require_visits "getkey_$name" 1
    done
)

# These two fixtures differ from the verified release only in import
# metadata. The same template, policy and guest planner must refuse them
# at different stages. No alternate application or code is accepted here.
verify_plan_refusals() (
    local reason table
    local variant=$source_root/build/ny-plan/refusal.bin
    for reason in ny_plan_declined ny_plan_policy_mismatch; do
        sha256sum --status -c getkey.sha256
        cp getkey.exe "$variant"
        if [[ $reason == ny_plan_declined ]]; then
            # Unknown import name. The planner must offer zero transfers.
            printf 'X' | dd of="$variant" bs=1 seek=$((0x6a0)) conv=notrunc status=none
        else
            # Swap ReadFile and WriteFile in both tables. A name-based
            # resolver produces seven transfers that disagree with policy.
            for table in 1536 1632; do
                {
                    dd if=getkey.exe bs=1 skip=$((table+8)) count=8 status=none
                    dd if=getkey.exe bs=1 skip="$table" count=8 status=none
                } | dd of="$variant" bs=1 seek="$table" conv=notrunc status=none
            done
        fi
        build_planned_peer "$variant"
        verify_plan_carrier "$variant"
        cmp vessel_rx.bin "$source_root/build/ny-vessel/vessel_rx.bin"
        boot_getkey A 97 96M tcg "$reason"
    done
)
