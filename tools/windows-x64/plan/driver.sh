# Shared disk packaging, serial delivery and trace checks for the two
# opt-in Windows console proofs. The caller selects a profile explicitly.
source "$src/vessel.sh"
source "$src/plan/package.sh"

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

prepare_disk() {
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
    sha256sum --status -c "$profile.sha256"
}

# One versioned envelope on COM1. A second, separate handshake supplies
# application input only after the guest accepts the complete application.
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

boot_peer() (
    local key=$1 expected=$2 memory=$3 accel=$4 input rc=0 sent=0
    local label reference=65 verifier=verify-ny-sectioned-peer-transcript
    if [[ $profile == rot13 ]]; then
        verifier=verify-ny-filter-peer-transcript
        input=$key
        label=$(printf '%s' "$key" | od -An -v -tx1 | tr -d '[:space:]')
        reference=41
    else
        input=$(printf '%d' "'$key")
        label=$input
    fi
    local refusal=${5:-} application=${6:-$profile.exe} image=ny-vessel-test.img
    local accepted='{"schema":1,"event":"kernel.ny_vessel.image.accepted","level":"info","transport":"com1","input_bytes":9864,"sha256":"'"$pin"'"}'
    local visit_label=$accel-$memory-$label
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
    # Allow slow TCG hosts to finish a traced boot. This wall-clock
    # deadline is independent of the guest's bounded UART poll budget.
    coproc guest {
        timeout 120 qemu-system-x86_64 -machine q35 -accel "$accel" -m "$memory" \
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
        elif [[ $sent == 1 && ${line%$'\r'} == "$accepted" ]]; then
            case $refusal in
                ny_vessel_peer_input_length) printf '\x11' >&"$in" ;;
                ny_vessel_peer_input_not_printable) printf '\x01\n' >&"$in" ;;
                ny_vessel_peer_input_failed) printf '\x02A' >&"$in" ;;
                '')
                    if [[ $profile == rot13 ]]; then
                        printf '%b' "\\$(printf '%03o' "${#key}")" >&"$in"
                    fi
                    printf '%s' "$key" >&"$in" ;;
                *) echo "Unexpected admission for $refusal" >&2; exit 1 ;;
            esac
            sent=2
        fi
    done
    wait "$pid" || rc=$?
    if [[ -n $refusal ]]; then
        # File refusals end after readiness. Text refusals follow a valid
        # application and the exact acceptance record, before peer entry.
        local stop=ready deliveries=1
        if [[ $refusal == ny_vessel_peer_input_* ]]; then
            stop=image.accepted
            deliveries=2
        fi
        [[ $rc == 35 && $sent == "$deliveries" ]] || { echo "Expected a guest refusal for $refusal" >&2; exit 1; }
        {
            sed '/"event":"kernel.ny_vessel.'"$stop"'"/q' "serial-tcg-96M-$reference.log"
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
    (cd "$source_root" && "${xtask[@]}" "$verifier" "$run/$serial" "$input" "$expected")
    grep -Fq "\"image_bytes\":$(stat -c %s vessel_rx.bin)," "$serial"
    if [[ $accel == tcg ]]; then
        verify_planned_visits
    fi
    # Display the verified guest values, independently of the test inputs.
    local echo_byte actual_exit echo_char output_hex output
    actual_exit=$(sed -n '/"run":"peering"/s/.*"code":\([0-9]*\).*/\1/p' "$serial")
    if [[ $profile == rot13 ]]; then
        output_hex=$(sed -n '/"event":"kernel.ny_vessel.peer.committed"/s/.*"output_hex":"\([0-9a-f]*\)".*/\1/p' "$serial")
        [[ $output_hex =~ ^([0-9a-f]{2}){1,16}$ && $actual_exit == 0 ]]
        printf -v output '%b' "$(printf '%s' "$output_hex" | sed 's/../\\x&/g')"
        [[ $output == "$expected" ]]
        printf '%s' "$output" >"stdout-$visit_label.bin"
        printf 'ROT13 (%s %s) printed %s and exited %d\n' "$accel" "$memory" "$output" "$actual_exit" | tee -a results.txt
        exit 0
    fi
    echo_byte=$(sed -n '/"event":"kernel.ny_vessel.peer.committed"/s/.*"output_byte":\([0-9]*\).*/\1/p' "$serial")
    [[ $echo_byte == "$input" && $actual_exit == "$expected" ]]
    printf -v echo_char '%b' "\\$(printf '%03o' "$echo_byte")"
    printf 'GetKey (%s %s) echoed %q and exited %d\n' "$accel" "$memory" "$echo_char" "$actual_exit" | tee -a results.txt
)
