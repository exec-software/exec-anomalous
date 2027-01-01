//! Strict oracle for a Ny vessel booted on the rite ABI.
//!
//! The vessel's Ny half composes a message into the region the kernel installs
//! and returns 42; its Anomalous half submits the message as one console_write
//! and exits with that value. Both are checked here against the values the
//! build stage measured, so a vessel that sends something else, or exits with
//! something else, fails rather than being reported as whatever arrived.
//!
//! Ny reads a line from the kernel, yields, then calls Matrix to compose the
//! third write. The kernel checks the reply against exact bytes. The oracle
//! checks its byte count, language attribution and place in the rite sequence.
//!
//! The same image also reports deliberate region exhaustion, draws a patch,
//! and exercises the permission checks on a single bonded message. A denied
//! receive must preserve the queue head until a permitted purpose consumes it.
//! With the same rights but no attendance, the send must leave the queue empty.
//! With attendance intact, withdrawing the send right after declaration must
//! also leave it empty. The transcript must show exactly when the grant changed.
//! Keep these checks in the existing Rust xtask so both live QEMU output and
//! retained transcripts are interpreted by the same verifier.
use super::*;

pub(super) const feature: &str = "ny_vessel_test";

/// What the vessel writes. Three times: the message it composed, a second line
/// it sends only because the first rite returned the count it expected -- which
/// is the vessel acting on the ABI rather than crossing it again -- and an
/// answer composed around the line the kernel delivered to it.
/// Taken from the payload stage's statement of what the vessel says, so the
/// two cannot disagree.
const expected_first_bytes: u64 = ny_vessel_artifact::expected_first_message.len() as u64;
const expected_second_bytes: u64 = ny_vessel_artifact::expected_second_message.len() as u64;
const expected_third_bytes: u64 = ny_vessel_artifact::expected_third_message.len() as u64;
/// The line the kernel hands over, as a length. The vessel's image cannot
/// contain it, so the third write's count is the evidence it arrived.
const expected_delivered_bytes: u64 = ny_vessel_artifact::expected_delivered_message.len() as u64;
const expected_exit_code: u64 = ny_vessel_artifact::expected_exit_code as u64;
/// What the binding exits with when Ny fails inside it, stated in the
/// vessel's `entry.S` and outside the range of values Ny itself returns.
const expected_failure_exit_code: u64 = 70;
/// The runtime's failure message, as a length. Its bytes are upstream's prose
/// and this oracle does not pin them, but the length is a tripwire: a reworded
/// message is a change to what a vessel's failure looks like from outside, and
/// it should fail here and be looked at rather than pass unnoticed.
const expected_failure_message_bytes: u64 = 64;
/// What the second task says, and the status it exits with. Both are the
/// image's own, stated in the vessel's binding.
const expected_peer_bytes: u64 = 33;
const expected_peer_exit_code: u64 = 55;
/// What the drawing run paints. One patch, because the cutting of a larger
/// region into patches is proven pixel by pixel in `oculus.lattice.painting`
/// and does not need a vessel to prove it again.
const expected_fill_width: u64 = 16;
const expected_fill_height: u64 = 3;
const expected_fill_bytes: u64 = expected_fill_width * expected_fill_height * 3;
const expected_drawing_exit_code: u64 = 44;
const expected_linking_exit_code: u64 = 43;
const expected_denied_send_exit_code: u64 = 22;

// These are the exact grants for this fixture, independent of the kernel's
// construction of each channel. Adding rights must change both sides explicitly.
const speaking_grant: u64 = 45;
const linking_grant: u64 = 1796;
const send_right: u64 = 512;
const remaining_grant: u64 = linking_grant & !send_right;

const expected_events: [&str; 48] = [
    "boot.kernel.enter",
    "kernel.fault_path.ready",
    "boot.omen.accepted",
    "boot.memory.map",
    "kernel.memory.ready",
    "boot.display.ready",
    "boot.ready",
    "kernel.ny_vessel.ready",
    // The working run.
    "kernel.ny_vessel.task.entered",
    "kernel.ny_vessel.console.committed",
    "kernel.ny_vessel.console.committed",
    "kernel.ny_vessel.input.delivered",
    "kernel.ny_vessel.yielded",
    "kernel.ny_vessel.console.committed",
    "kernel.ny_vessel.exited",
    // The second task, which ran while the vessel above was parked at its
    // yield. Reported after the run it interrupted, because every run here
    // reports once it is over.
    "kernel.ny_vessel.peer.committed",
    "kernel.ny_vessel.exited",
    "kernel.ny_vessel.released",
    // The failing run, from the same image.
    "kernel.ny_vessel.task.entered",
    "kernel.ny_vessel.failure.reported",
    "kernel.ny_vessel.exited",
    "kernel.ny_vessel.released",
    // The drawing run.
    "kernel.ny_vessel.task.entered",
    "kernel.ny_vessel.drew",
    "kernel.ny_vessel.exited",
    "kernel.ny_vessel.released",
    // The linking run, including the two refusals observed by Ny.
    "kernel.ny_vessel.task.entered",
    "kernel.ny_vessel.link",
    "kernel.ny_vessel.link",
    "kernel.ny_vessel.link",
    "kernel.ny_vessel.link",
    "kernel.ny_vessel.link",
    "kernel.ny_vessel.exited",
    "kernel.ny_vessel.released",
    // The same program under an unattended grant stops after its refused send.
    "kernel.ny_vessel.task.entered",
    "kernel.ny_vessel.link",
    "kernel.ny_vessel.link",
    "kernel.ny_vessel.link",
    "kernel.ny_vessel.exited",
    "kernel.ny_vessel.released",
    // The attended run loses only the send right between declaration and send.
    "kernel.ny_vessel.task.entered",
    "kernel.ny_vessel.link",
    "kernel.ny_vessel.link",
    "kernel.ny_vessel.revoked",
    "kernel.ny_vessel.link",
    "kernel.ny_vessel.exited",
    "kernel.ny_vessel.released",
    "kernel.ny_vessel.passed",
];

pub(super) fn selected(features: &[&str]) -> bool {
    features.contains(&feature)
        && !features.iter().any(|value| {
            matches!(
                *value,
                "fault_test"
                    | "circle_test"
                    | "control_test"
                    | "rite_test"
                    | "memory_test"
                    | "interrupt_test"
                    | "supervision_test"
                    | "shell_vessel_test"
                    | "input_wait_test"
                    | "display_vessel_test"
                    | "supervised_renderer_test"
                    | "semantic_surface_transport_test"
                    | "semantic_surface_presentation_test"
                    | "ny_object_test"
                    | "desktop_dev"
            )
        })
}

pub(super) fn build() -> Result<built_image, String> {
    let image = build_image_with_context(&[feature], None)?;
    println!("Ny vessel image inspected: {}", image.path.display());
    Ok(image)
}

pub(super) fn smoke() -> Result<(), String> {
    let build = repository_root()?.join("build");
    let log = build.join("qemu_ny_vessel.log");
    remove_optional_file(&log)?;
    build_and_inspect_normal_image()?;
    let image = self::build()?;
    let mut command = qemu_command(&image.path)?;
    command
        .args(["-nic", "none"])
        .arg("-display")
        .arg("none")
        .arg("-monitor")
        .arg("none")
        .arg("-device")
        .arg("isa-debug-exit,iobase=0xf4,iosize=0x04");
    run_qemu_with_transcript(command, smoke_timeout, |status, transcript| {
        // Retain failures too: diagnostic evidence must survive a rejected
        // oracle.
        fs::write(&log, transcript)
            .map_err(|error| format!("retain ny-vessel transcript: {error}"))?;
        if status.code() != Some(qemu_success_status) {
            return Err(format!(
                "QEMU did not report ny-vessel success (process status: {:?})",
                status.code()
            ));
        }
        verify_live_transcript(transcript)
    })?;
    println!(
        "Ny vessel booted and issued its own rites. Ny wrote {expected_first_bytes} bytes it \
         composed in the host's region, then {expected_second_bytes} more after reading \
         the first rite's result, then Matrix composed a {expected_third_bytes}-byte \
         reply to the {expected_delivered_bytes} delivered bytes and Ny exited \
         {expected_exit_code}. The same image exhausted its region on purpose, \
         spoke the runtime's {expected_failure_message_bytes}-byte failure as a rite, \
         and exited {expected_failure_exit_code} instead of spinning; a second task \
         in its own address space spoke {expected_peer_bytes} bytes and exited \
         {expected_peer_exit_code} while the vessel was parked. Then the same image \
         asked the kernel to paint: a {expected_fill_width} by {expected_fill_height} \
         rectangle filled with one colour, {expected_fill_bytes} bytes of RGB8 through \
         the display rite, every pixel checked as it arrived, and a rectangle with no \
         area refused as a value Ny could test. The linking run rejected a port \
         missing its required label, sent a bonded message and preserved it across \
         a denied receive until purpose 7 consumed its five bytes. With the same rights \
         and no attendance the send was denied and the queue stayed empty. The \
         final run stayed attended, lost its send right after declaration and \
         observed a denied send with an empty queue."
    );
    Ok(())
}

#[derive(Clone, Copy)]
enum expected_peer<'a> {
    native,
    echo(u8, u8),
    stream {
        inputs: &'a str,
        deliveries: u64,
    },
    filter {
        chunks: [&'a str; 3],
        // Complete attempts, including the uncommitted suffix of a short write.
        output: &'a str,
        live: bool,
    },
}

impl<'a> expected_peer<'a> {
    fn buffered_filter(input: &'a str, output: &'a str) -> Self {
        let (first, second) = input.split_at(input.len().min(filter_chunk_bytes));
        Self::filter {
            chunks: [first, second, ""],
            output,
            live: false,
        }
    }
}

fn verify_live_transcript(transcript: &str) -> Result<(), String> {
    let body = no_device_boot::verify(transcript, false)?;
    verify_lifecycle(&body, expected_peer::native, &[], session_start::direct)
}

pub(super) fn verify_transcript(transcript: &str) -> Result<(), String> {
    // Complete archives use the same replay contract as the other Ny
    // peers. Only verify_live_transcript admits a running guest.
    if transcript.ends_with('\n') {
        return verify_records(transcript, expected_peer::native, &[], false);
    }
    // Older extracted records without a final line ending must carry
    // the explicit adapter observation. Never infer it from truncation.
    let mut lines = transcript.lines().collect::<Vec<_>>();
    let absent = lines
        .get(5)
        .ok_or("Ny vessel omitted the network device record")?;
    network_device_smoke::verify_absent_device(absent)?;
    lines.remove(5);
    verify_records(&lines.join("\n"), expected_peer::native, &[], false)
}

/// The caller supplies the injected byte and expected exit independently.
/// Never choose the peer profile or its expected values from the log.
pub(super) fn verify_serial_peer_transcript(
    transcript: &str,
    input_byte: u8,
    exit_code: u8,
) -> Result<(), String> {
    verify_records(
        transcript,
        expected_peer::echo(input_byte, exit_code),
        &[],
        false,
    )
}

pub(super) fn verify_planned_peer_transcript(
    transcript: &str,
    input_byte: u8,
    exit_code: u8,
) -> Result<(), String> {
    verify_records(
        transcript,
        expected_peer::echo(input_byte, exit_code),
        &[prepared_image],
        false,
    )
}

pub(super) fn verify_streamed_peer_transcript(
    transcript: &str,
    input_byte: u8,
    exit_code: u8,
) -> Result<(), String> {
    verify_records(
        transcript,
        expected_peer::echo(input_byte, exit_code),
        &[accepted_stream, prepared_stream],
        false,
    )
}

pub(super) fn verify_sectioned_peer_transcript(
    transcript: &str,
    input_byte: u8,
    exit_code: u8,
    selected: bool,
) -> Result<(), String> {
    verify_records(
        transcript,
        expected_peer::echo(input_byte, exit_code),
        &[accepted_stream, prepared_stream, section_permissions],
        selected,
    )
}

const filter_chunk_bytes: usize = 16;
const filter_frame_bytes: usize = 2 * filter_chunk_bytes;

fn check_filter_text(name: &str, text: &str, min: usize, max: usize) -> Result<(), String> {
    if !(min..=max).contains(&text.len()) || !text.bytes().all(|b| (b' '..=b'~').contains(&b)) {
        return Err(format!(
            "{name} must contain {min} to {max} printable ASCII characters"
        ));
    }
    Ok(())
}

/// One or two length-preserving deliveries followed by EOF. The host
/// supplies both byte strings independently of what the guest recorded.
pub(super) fn verify_filter_peer_transcript(
    transcript: &str,
    input: &str,
    output: &str,
    selected: bool,
) -> Result<(), String> {
    check_filter_text("INPUT", input, 1, filter_frame_bytes)?;
    check_filter_text("OUTPUT", output, 1, filter_frame_bytes)?;
    if input.len() != output.len() {
        return Err("filter output length must match the input length".into());
    }
    verify_records(
        transcript,
        expected_peer::buffered_filter(input, output),
        &[accepted_filter, prepared_filter, section_permissions],
        selected,
    )
}

/// The program retries with the preceding write count. An empty response
/// at that boundary is EOF, so no second delivery or write can follow.
pub(super) fn verify_live_filter_peer_transcript(
    transcript: &str,
    first: &str,
    second: &str,
    output: &str,
    selected: bool,
) -> Result<(), String> {
    check_filter_text("FIRST", first, 1, filter_chunk_bytes)?;
    check_filter_text("SECOND", second, 0, first.len())?;
    check_filter_text("OUTPUT", output, 1, filter_frame_bytes)?;
    if first.len() + second.len() != output.len() {
        return Err("filter output length must match the input length".into());
    }
    verify_records(
        transcript,
        expected_peer::filter {
            chunks: [first, second, ""],
            output,
            live: true,
        },
        &[accepted_filter, prepared_filter, section_permissions],
        selected,
    )
}

/// The driver records exactly the delivered lines, including the first.
/// An empty answer ends the exchange without adding an input or a write.
fn stream_peer(inputs: &str) -> Result<expected_peer<'_>, String> {
    if !inputs.ends_with('\n') {
        return Err("expected at least one LF-terminated stream input".into());
    }
    let mut limit = filter_chunk_bytes;
    let mut deliveries = 0;
    for chunk in inputs.split_terminator('\n') {
        check_filter_text("stream input", chunk, 1, limit)
            .map_err(|reason| format!("line {}: {reason}", deliveries + 1))?;
        limit = chunk.len();
        deliveries += 1;
    }
    Ok(expected_peer::stream { inputs, deliveries })
}

pub(super) fn verify_stream_transcript(transcript: &str, inputs: &str) -> Result<(), String> {
    let expected = stream_peer(inputs)?;
    verify_records(transcript, expected, expected.image_records(), true)
}

pub(super) fn verify_stream_relaunch_transcript(
    transcript: &str,
    inputs: &str,
    replacement: [&str; 3],
) -> Result<(), String> {
    verify_replacement(
        transcript,
        stream_peer(inputs)?,
        replacement,
        speaking_run::ordinary,
    )
}

pub(super) fn verify_stream_pair_transcript(
    transcript: &str,
    first: &str,
    second: &str,
) -> Result<(), String> {
    // EOF belongs to one process. Even when the next file is identical,
    // its first read has full capacity and its first delivery is number one.
    let first = stream_peer(first).map_err(|error| format!("first stream: {error}"))?;
    let second = stream_peer(second).map_err(|error| format!("second stream: {error}"))?;
    verify_session(
        transcript,
        second,
        second.image_records(),
        session_start::paired(first, speaking_run::ordinary),
    )
}

fn filter_hex(text: &str) -> String {
    text.bytes().map(|byte| format!("{byte:02x}")).collect()
}

// Each profile has an exact sequence immediately after readiness. Check it
// separately so every profile still passes all 48 shared lifecycle checks.
const prepared_image: &str = r#"{"schema":1,"event":"kernel.ny_vessel.image.prepared","level":"info","input_bytes":9864,"copied_bytes":384,"bindings":5,"planner_exits":1,"planner_released":true}"#;
const accepted_stream: &str = r#"{"schema":1,"event":"kernel.ny_vessel.image.accepted","level":"info","transport":"com1","input_bytes":9864,"sha256":"2f27a4973bb8a036a1383daac8be8bb2f775d39da37da4e080ca6536e7432cea"}"#;
const prepared_stream: &str = r#"{"schema":1,"event":"kernel.ny_vessel.image.prepared","level":"info","input_bytes":9864,"copied_bytes":384,"bindings":5,"planner_exits":1,"planner_released":true,"source_released":true}"#;
const accepted_filter: &str = r#"{"schema":1,"event":"kernel.ny_vessel.image.accepted","level":"info","transport":"com1","input_bytes":9864,"sha256":"990842d8ea734d2756a2ec3636a9c09b88036e58295f02b244ee7f5c35ce49b7"}"#;
const prepared_filter: &str = r#"{"schema":1,"event":"kernel.ny_vessel.image.prepared","level":"info","input_bytes":9864,"copied_bytes":524,"bindings":5,"planner_exits":1,"planner_released":true,"source_released":true,"zeroed_bytes":8192}"#;
const section_permissions: &str = r#"{"schema":1,"event":"kernel.ny_vessel.image.sections","level":"info","code_pages":1,"read_only_pages":1,"code_writable":false,"data_writable":false,"data_executable":false,"verified":true}"#;

// Each serial write is preceded by a separate input rite. Compare both
// sides of each delivery so a correct overall byte string cannot hide a
// repeated, shifted or omitted write.
fn verify_peer_write(
    peer: &structured_record,
    expected: expected_peer<'_>,
    index: usize,
) -> Result<(), String> {
    let event = expected_events[15];
    let mut fields = vec![
        "sequence",
        "status",
        "bytes",
        "composed_by",
        "issued_by",
        "from_region",
        "entered_ny",
    ];
    let sequence = if matches!(expected, expected_peer::native) {
        1
    } else {
        let delivery = index as u64 + 1;
        fields.extend(["grant", "delivery_sequence"]);
        require_number(peer, event, "grant", 37)?;
        require_number(peer, event, "delivery_sequence", delivery)?;
        2 * delivery
    };
    let bytes = match expected {
        expected_peer::native => expected_peer_bytes,
        expected_peer::stream { .. } => return Err("unexpected deferred stream write".into()),
        expected_peer::echo(input, _) => {
            fields.extend(["input_byte", "output_byte"]);
            require_number(peer, event, "input_byte", u64::from(input))?;
            require_number(peer, event, "output_byte", u64::from(input))?;
            1
        }
        expected_peer::filter { chunks, output, .. } => {
            // Every attempted byte has an output, even when the console
            // commits only a prefix. A subsequent write starts after the attempt.
            let input = chunks[index];
            let start = chunks[..index]
                .iter()
                .map(|chunk| chunk.len())
                .sum::<usize>();
            let output = &output[start..start + input.len()];
            fields.extend(["input_hex", "output_hex"]);
            require_string(peer, event, "input_hex", &filter_hex(input))?;
            require_string(peer, event, "output_hex", &filter_hex(output))?;
            input.len() as u64
        }
    };
    require_control_header(peer, event, &fields)?;
    require_number(peer, event, "sequence", sequence)?;
    require_string(peer, event, "status", "ok")?;
    require_number(peer, event, "bytes", bytes)?;
    require_string(peer, event, "composed_by", "image")?;
    require_string(peer, event, "issued_by", "binding")?;
    require_bool(peer, event, "from_region", false)?;
    require_bool(peer, event, "entered_ny", false)
}

const selection_prompt: &str = r#"{"schema":1,"event":"kernel.ny_vessel.select","level":"info","protocol":"NYS1","profiles":2}"#;
const selected_key: &str =
    r#"{"schema":1,"event":"kernel.ny_vessel.selected","level":"info","profile":"getkey"}"#;
const selected_filter: &str =
    r#"{"schema":1,"event":"kernel.ny_vessel.selected","level":"info","profile":"rot13"}"#;

const next_prompt: &str =
    r#"{"schema":1,"event":"kernel.ny_vessel.next","level":"info","protocol":"NYN1","launch":2}"#;

const retired_read_failure: &str = r#"{"schema":1,"event":"kernel.ny_vessel.peer.failed","level":"info","launch":1,"profile":"rot13","operation":"ReadFile","code":1,"deliveries":1,"retired":true}"#;

const retired_write_failure: &str = r#"{"schema":1,"event":"kernel.ny_vessel.peer.failed","level":"info","launch":1,"profile":"rot13","operation":"WriteFile","code":1,"deliveries":2,"retired":true}"#;

#[derive(Clone, Copy)]
enum failed_io {
    read,
    write,
}

const retry_prompt: &str =
    r#"{"schema":1,"event":"kernel.ny_vessel.retry","level":"info","protocol":"NYN1","attempt":2}"#;

enum session_start<'a> {
    direct,
    selected,
    paired(expected_peer<'a>, speaking_run),
    refused {
        confirmation: &'static str,
        reason: &'a str,
    },
}

// A failed ReadFile follows one committed live write. The program itself
// takes its error exit. Both runs still contribute to the paired totals.
pub(super) fn verify_failover_transcript(
    transcript: &str,
    first_text: &str,
    replacement: [&str; 3],
) -> Result<(), String> {
    verify_launches(
        transcript,
        ["live", first_text, ""],
        replacement,
        speaking_run::failed(failed_io::read),
    )
}

// An interrupted WriteFile requires a second delivery. Empty input would
// select EOF before the program could attempt another write.
pub(super) fn verify_write_failure_transcript(
    transcript: &str,
    first_text: &str,
    reply: &str,
    replacement: [&str; 3],
) -> Result<(), String> {
    check_filter_text("REPLY", reply, 1, first_text.len())?;
    verify_launches(
        transcript,
        ["live", first_text, reply],
        replacement,
        speaking_run::failed(failed_io::write),
    )
}

// The filter passes WriteFile's result straight to its next ReadFile.
// The device may return EOF then, or provide one more bounded chunk.
pub(super) fn verify_short_write_transcript(
    transcript: &str,
    first_text: &str,
    reply: &str,
    count: &str,
    next: Option<&str>,
    replacement: [&str; 3],
) -> Result<(), String> {
    check_filter_text("FIRST", first_text, 2, filter_chunk_bytes)?;
    check_filter_text("REPLY", reply, 2, first_text.len())?;
    let count = count
        .parse::<usize>()
        .ok()
        .filter(|n| (1..reply.len()).contains(n) && n.to_string() == count)
        .ok_or("COUNT must be a canonical decimal integer from 1 to REPLY length minus one")?;
    if let Some(next) = next {
        check_filter_text("NEXT", next, 1, count)?;
    }
    let chunks = [first_text, reply, next.unwrap_or_default()];
    let output = filter_output(&chunks);
    verify_replacement(
        transcript,
        expected_peer::filter {
            chunks,
            output: &output,
            live: true,
        },
        replacement,
        speaking_run::short_write(count),
    )
}

// The rejected offer has no console input, application entry or exit.
// Only a refusal after a complete transfer and a retired planner is eligible.
pub(super) fn verify_recovery_transcript(
    transcript: &str,
    first_profile: &str,
    reason: &str,
    replacement: [&str; 3],
) -> Result<(), String> {
    let confirmation = match first_profile {
        "getkey" => selected_key,
        "rot13" => selected_filter,
        _ => return Err("expected getkey or rot13 for the refused image".into()),
    };
    if !matches!(
        reason,
        "ny_plan_declined" | "ny_plan_policy_mismatch" | "ny_plan_digest_mismatch"
    ) {
        return Err("expected a recoverable Ny image refusal".into());
    }
    let output = filter_output(&replacement[1..]);
    let peer = paired_peer(replacement, &output)?;
    verify_session(
        transcript,
        peer,
        peer.image_records(),
        session_start::refused {
            confirmation,
            reason,
        },
    )
}

fn filter_output(chunks: &[&str]) -> String {
    chunks
        .iter()
        .flat_map(|chunk| chunk.bytes())
        .map(|byte| {
            char::from(match byte {
                b'A'..=b'M' | b'a'..=b'm' => byte + 13,
                b'N'..=b'Z' | b'n'..=b'z' => byte - 13,
                _ => byte,
            })
        })
        .collect()
}

// Expectations for both applications come from the requested inputs. In
// particular a second launch of the same executable starts at delivery one.
pub(super) fn verify_pair_transcript(
    transcript: &str,
    first: [&str; 3],
    second: [&str; 3],
) -> Result<(), String> {
    verify_launches(transcript, first, second, speaking_run::ordinary)
}

fn verify_launches(
    transcript: &str,
    first: [&str; 3],
    second: [&str; 3],
    first_run: speaking_run,
) -> Result<(), String> {
    let output = filter_output(&first[1..]);
    verify_replacement(transcript, paired_peer(first, &output)?, second, first_run)
}

fn verify_replacement(
    transcript: &str,
    first: expected_peer<'_>,
    second: [&str; 3],
    first_run: speaking_run,
) -> Result<(), String> {
    let second_output = filter_output(&second[1..]);
    let second = paired_peer(second, &second_output)?;
    verify_session(
        transcript,
        second,
        second.image_records(),
        session_start::paired(first, first_run),
    )
}

fn paired_peer<'a>(
    [mode, text, extra]: [&'a str; 3],
    output: &'a str,
) -> Result<expected_peer<'a>, String> {
    match mode {
        "getkey" if extra.is_empty() => {
            check_filter_text("KEY", text, 1, 1)?;
            let key = text.as_bytes()[0];
            Ok(expected_peer::echo(key, key | 32))
        }
        "rot13" if extra.is_empty() => {
            check_filter_text("INPUT", text, 1, filter_frame_bytes)?;
            Ok(expected_peer::buffered_filter(text, output))
        }
        "live" => {
            check_filter_text("FIRST", text, 1, filter_chunk_bytes)?;
            check_filter_text("SECOND", extra, 0, text.len())?;
            Ok(expected_peer::filter {
                chunks: [text, extra, ""],
                output,
                live: true,
            })
        }
        _ => Err("expected getkey, rot13 or live with extra input only for live".into()),
    }
}

impl expected_peer<'_> {
    fn image_records(self) -> &'static [&'static str] {
        match self {
            Self::echo(..) => &[accepted_stream, prepared_stream, section_permissions],
            Self::filter { .. } | Self::stream { .. } => {
                &[accepted_filter, prepared_filter, section_permissions]
            }
            Self::native => &[],
        }
    }

    fn deliveries(self) -> u64 {
        match self {
            Self::native => 0,
            Self::echo(..) => 1,
            Self::stream { deliveries, .. } => deliveries,
            Self::filter { chunks, .. } => {
                chunks.iter().filter(|chunk| !chunk.is_empty()).count() as u64
            }
        }
    }
}

type serial_lines<'a> = std::iter::Enumerate<std::str::Lines<'a>>;

fn read_record(lines: &mut serial_lines<'_>, event: &str) -> Result<structured_record, String> {
    let (index, line) = lines
        .find(|(_, line)| !line.trim().is_empty())
        .ok_or_else(|| format!("missing Ny vessel record {event}"))?;
    let line = line.trim();
    if !line.starts_with('{') {
        return Err(format!(
            "Ny vessel has unstructured serial line {}",
            index + 1
        ));
    }
    let record = json_parser::new(line)
        .parse_record()
        .map_err(|error| format!("malformed Ny vessel record {}: {error}", index + 1))?;
    require_string(&record, event, "event", event)?;
    require_number(&record, event, "schema", 1)?;
    require_string(&record, event, "level", "info")?;
    Ok(record)
}

fn verify_records(
    transcript: &str,
    expected: expected_peer<'_>,
    image_records: &[&str],
    selected: bool,
) -> Result<(), String> {
    let start = if selected {
        session_start::selected
    } else {
        session_start::direct
    };
    verify_session(transcript, expected, image_records, start)
}

fn verify_session(
    transcript: &str,
    expected: expected_peer<'_>,
    image_records: &[&str],
    start: session_start<'_>,
) -> Result<(), String> {
    // Stream relaunch was introduced after device reporting. Only
    // older profiles have valid captures without the device record.
    let body = match start {
        session_start::paired(expected_peer::stream { .. }, _) => {
            std::borrow::Cow::Owned(no_device_boot::verify(transcript, false)?)
        }
        _ => no_device_boot::replay(transcript, false)?,
    };
    verify_lifecycle(&body, expected, image_records, start)
}

fn verify_lifecycle(
    transcript: &str,
    expected: expected_peer<'_>,
    image_records: &[&str],
    start: session_start<'_>,
) -> Result<(), String> {
    let mut lines = transcript.lines().enumerate();
    let mut records = Vec::with_capacity(expected_events.len());
    for event in &expected_events[..7] {
        records.push(read_record(&mut lines, event)?);
    }
    validate_control_boot_records(&records)?;
    let initial_frames = required_number(&records[4], expected_events[4], "free_frames")?;

    // Both speaking runs in a pair or failover must restore the same
    // boot baseline. A refused image has no speaking run of its own.
    let (prompt, first, first_run) = match start {
        session_start::direct => (None, None, speaking_run::ordinary),
        session_start::selected => (Some(selection_prompt), None, speaking_run::ordinary),
        session_start::paired(peer, run) => {
            verify_speaking(
                &mut lines,
                &mut records,
                peer,
                peer.image_records(),
                Some(selection_prompt),
                initial_frames,
                run,
            )?;
            if let speaking_run::failed(operation) = run {
                let marker = match operation {
                    failed_io::read => retired_read_failure,
                    failed_io::write => retired_write_failure,
                };
                if lines.next().map(|(_, line)| line) != Some(marker) {
                    return Err(
                        "expected the retired ROT13 failure before the next selection".into(),
                    );
                }
            }
            records.truncate(7);
            (Some(next_prompt), Some(peer), run)
        }
        session_start::refused {
            confirmation,
            reason,
        } => {
            verify_selection(&mut lines, selection_prompt, confirmation)?;
            let ready = read_record(&mut lines, expected_events[7])?;
            verify_ready(&ready, true)?;
            let refusal = format!(
                r#"{{"schema":1,"event":"kernel.ny_vessel.image.refused","level":"info","reason":"{reason}","input_bytes":9864,"planner_exits":1,"planner_released":true,"source_released":true,"free_frames":{initial_frames},"initial_free_frames":{initial_frames},"data_owned_frames":0,"table_owned_frames":0,"active_leases":0,"bound_leases":0,"application_started":false}}"#
            );
            if lines.next().map(|(_, line)| line) != Some(refusal.as_str()) {
                return Err("expected exact image refusal with all resources returned".into());
            }
            (Some(retry_prompt), None, speaking_run::replacement)
        }
    };
    verify_speaking(
        &mut lines,
        &mut records,
        expected,
        image_records,
        prompt,
        initial_frames,
        // A stream ends normally, but its replacement still uses a
        // reviewed selectable template with a fixed image length.
        if matches!(first_run, speaking_run::ordinary)
            && !matches!(first, Some(expected_peer::stream { .. }))
        {
            speaking_run::ordinary
        } else {
            speaking_run::replacement
        },
    )?;
    for event in &expected_events[18..] {
        records.push(read_record(&mut lines, event)?);
    }
    if lines.any(|(_, line)| !line.trim().is_empty()) {
        return Err("extra Ny vessel lifecycle record".into());
    }
    verify_remaining_runs(&records, initial_frames, expected, first, first_run)
}

fn verify_selection(
    lines: &mut serial_lines<'_>,
    prompt: &str,
    confirmation: &str,
) -> Result<(), String> {
    for required in [prompt, confirmation] {
        if lines.next().map(|(_, line)| line) != Some(required) {
            return Err(format!("expected exact profile record: {required}"));
        }
    }
    Ok(())
}

fn verify_ready(ready: &structured_record, exact_template: bool) -> Result<(), String> {
    require_control_header(
        ready,
        expected_events[7],
        &[
            "arch",
            "vector",
            "grant",
            "image_bytes",
            "entry",
            "region_pages",
            "operations",
        ],
    )?;
    require_string(ready, expected_events[7], "arch", "x86_64")?;
    require_number(ready, expected_events[7], "vector", 243)?;
    require_number(ready, expected_events[7], "grant", speaking_grant)?;
    require_number(ready, expected_events[7], "region_pages", 1)?;
    require_number(ready, expected_events[7], "operations", 3)?;
    require_number(ready, expected_events[7], "entry", 0x0000_6000_0000_1000)?;
    let image_bytes = required_number(ready, expected_events[7], "image_bytes")?;
    if image_bytes == 0
        || image_bytes > ny_vessel_artifact::image_pages * ny_vessel_artifact::page_size
    {
        return Err("Ny vessel image must fit its code extent".into());
    }

    // Both reviewed selectable templates occupy 0x1fe8 bytes. Check the
    // refused one too, since it will never report any prepared sections.
    if exact_template && image_bytes != 0x1fe8 {
        return Err("unexpected selectable template length".into());
    }
    Ok(())
}

#[derive(Clone, Copy)]
enum speaking_run {
    ordinary,
    failed(failed_io),
    short_write(usize),
    replacement,
}

// Derive the whole attempted write and any committed prefix from the
// requested inputs. An interruption commits nothing.
fn verify_limited_write(
    lines: &mut serial_lines<'_>,
    expected: expected_peer<'_>,
    prefix: Option<usize>,
) -> Result<(), String> {
    let expected_peer::filter {
        chunks: [first, second, _],
        output,
        live: true,
    } = expected
    else {
        return Err("expected a live filter for a limited write".into());
    };
    let input = filter_hex(second);
    let transformed = &output[first.len()..first.len() + second.len()];
    let attempted = filter_hex(transformed);
    let record = if let Some(count) = prefix {
        // The caller has checked 0 < count < second.len() and ASCII.
        let output = filter_hex(&transformed[..count]);
        format!(
            r#"{{"schema":1,"event":"kernel.ny_vessel.peer.write_short","level":"info","sequence":4,"status":"ok","bytes":{count},"input_hex":"{input}","attempted_hex":"{attempted}","output_hex":"{output}","grant":37,"delivery_sequence":2}}"#
        )
    } else {
        format!(
            r#"{{"schema":1,"event":"kernel.ny_vessel.peer.write_failed","level":"info","sequence":4,"status":"interrupted","bytes":0,"input_hex":"{input}","attempted_hex":"{attempted}","grant":37,"delivery_sequence":2}}"#
        )
    };
    if lines.next().map(|(_, line)| line) != Some(record.as_str()) {
        return Err("expected the exact second write attempt and committed byte count".into());
    }
    Ok(())
}

fn verify_wait(
    lines: &mut serial_lines<'_>,
    delivery: usize,
    committed: &str,
) -> Result<(), String> {
    let sequence = 2 * delivery;
    let capacity = committed.len();
    let output = filter_hex(committed);
    let waiting = format!(
        r#"{{"schema":1,"event":"kernel.ny_vessel.peer.waiting","level":"info","sequence":{sequence},"delivery_sequence":{delivery},"capacity":{capacity},"output_hex":"{output}"}}"#
    );
    if lines.next().map(|(_, line)| line) != Some(waiting.as_str()) {
        return Err(format!(
            "expected exact live filter wait after delivery {delivery}"
        ));
    }
    Ok(())
}

// A stream publishes each write before requesting the next input. Compare
// it in place so the shared lifecycle table stays constant in size.
fn verify_stream_writes(lines: &mut serial_lines<'_>, inputs: &str) -> Result<(), String> {
    for (index, chunk) in inputs.split_terminator('\n').enumerate() {
        let delivery = index + 1;
        let sequence = 2 * delivery;
        let capacity = chunk.len();
        let input = filter_hex(chunk);
        let output = filter_hex(&filter_output(&[chunk]));
        let expected = format!(
            r#"{{"schema":1,"event":"kernel.ny_vessel.peer.stream","level":"info","sequence":{sequence},"delivery_sequence":{delivery},"capacity":{capacity},"input_hex":"{input}","output_hex":"{output}","grant":37}}"#
        );
        if lines.next().map(|(_, line)| line) != Some(expected.as_str()) {
            return Err(format!("expected exact ROT13 stream delivery {delivery}"));
        }
    }
    Ok(())
}

fn verify_stream_close(
    lines: &mut serial_lines<'_>,
    inputs: &str,
    deliveries: u64,
) -> Result<structured_record, String> {
    let event = "kernel.ny_vessel.peer.stream_closed";
    let record = read_record(lines, event)?;
    require_control_header(
        &record,
        event,
        &["sequence", "status", "bytes", "deliveries", "grant"],
    )?;
    require_string(&record, event, "status", "ok")?;
    require_number(&record, event, "sequence", 2 * deliveries)?;
    require_number(&record, event, "deliveries", deliveries)?;
    // Every input line has exactly one LF that never reaches the console.
    require_number(&record, event, "bytes", inputs.len() as u64 - deliveries)?;
    require_number(&record, event, "grant", 37)?;
    Ok(record)
}

fn verify_speaking(
    lines: &mut serial_lines<'_>,
    records: &mut Vec<structured_record>,
    expected: expected_peer<'_>,
    image_records: &[&str],
    prompt: Option<&str>,
    initial_frames: u64,
    run: speaking_run,
) -> Result<(), String> {
    if let Some(prompt) = prompt {
        let confirmation = match expected {
            expected_peer::echo(..) => selected_key,
            expected_peer::filter { .. } | expected_peer::stream { .. } => selected_filter,
            expected_peer::native => return Err("native peer has no selectable image".into()),
        };
        verify_selection(lines, prompt, confirmation)?;
    }
    let deliveries = expected.deliveries();
    let attempts = deliveries.max(1);
    while records.len() < 18 {
        if records.len() == 15
            && let expected_peer::stream { inputs, .. } = expected
        {
            records.push(verify_stream_close(lines, inputs, deliveries)?);
            continue;
        }
        let event = expected_events[records.len()];
        let record = read_record(lines, event)?;
        if event == "kernel.ny_vessel.peer.committed" {
            verify_peer_write(&record, expected, 0)?;
            // Only the second attempt can be limited. Verify any later
            // commit as an ordinary write with its own delivery number.
            for index in 1..attempts as usize {
                match (index, run) {
                    (1, speaking_run::failed(failed_io::write)) => {
                        verify_limited_write(lines, expected, None)?
                    }
                    (1, speaking_run::short_write(count)) => {
                        verify_limited_write(lines, expected, Some(count))?
                    }
                    _ => verify_peer_write(&read_record(lines, event)?, expected, index)?,
                }
            }
        }
        records.push(record);
        if event == "kernel.ny_vessel.ready" {
            for expected in image_records {
                if lines.next().map(|(_, line)| line) != Some(*expected) {
                    return Err(format!(
                        "expected exact image record after Ny vessel ready: {expected}"
                    ));
                }
            }
        }
        if records.len() == 9
            && let expected_peer::stream { inputs, .. } = expected
        {
            verify_stream_writes(lines, inputs)?;
        }
        // Live prompts follow task entry, before deferred rite records.
        // Only the committed prefix can set the capacity of the next read.
        if records.len() == 9
            && let expected_peer::filter {
                chunks: [first, _, next],
                output,
                live: true,
            } = expected
        {
            verify_wait(lines, 1, &output[..first.len()])?;
            if !next.is_empty()
                && let speaking_run::short_write(count) = run
            {
                verify_wait(lines, 2, &output[first.len()..first.len() + count])?;
            }
        }
    }
    verify_ready(
        &records[7],
        !matches!(run, speaking_run::ordinary) || matches!(expected, expected_peer::stream { .. }),
    )?;
    verify_entry(records, 8, "speaking", speaking_grant)?;

    // Three committed console writes, all issued from inside Ny. The first
    // carries the message Ny composed in the region the kernel installed; the
    // second is the one Ny only sends because the first returned its count;
    // Matrix composes the third around the delivered line. It is in the
    // region and carries the delivery.
    for (index, sequence, bytes, composed_by, from_region, carries_delivery) in [
        (9usize, 1u64, expected_first_bytes, "ny", true, false),
        (10usize, 2u64, expected_second_bytes, "ny", false, false),
        (13usize, 5u64, expected_third_bytes, "matrix", true, true),
    ] {
        let console = &records[index];
        let event = expected_events[index];
        require_control_header(
            console,
            event,
            &[
                "sequence",
                "status",
                "bytes",
                "composed_by",
                "issued_by",
                "from_region",
                "carries_delivery",
            ],
        )?;
        require_number(console, event, "sequence", sequence)?;
        require_string(console, event, "status", "ok")?;
        require_number(console, event, "bytes", bytes)?;
        require_string(console, event, "composed_by", composed_by)?;
        require_string(console, event, "issued_by", "ny")?;
        require_bool(console, event, "from_region", from_region)?;
        require_bool(console, event, "carries_delivery", carries_delivery)?;
    }

    // The delivery Ny asked for. `waited` must be false: the vessel's request
    // asks to wait, and this fixture answers immediately, so a transcript
    // claiming a wait would be claiming a path nothing here exercises.
    let delivered = &records[11];
    require_control_header(
        delivered,
        expected_events[11],
        &[
            "sequence",
            "status",
            "bytes",
            "origin",
            "delivery_sequence",
            "waited",
            "read_by",
        ],
    )?;
    require_number(delivered, expected_events[11], "sequence", 3)?;
    require_string(delivered, expected_events[11], "status", "ok")?;
    require_number(
        delivered,
        expected_events[11],
        "bytes",
        expected_delivered_bytes,
    )?;
    require_string(delivered, expected_events[11], "origin", "human_text")?;
    require_number(delivered, expected_events[11], "delivery_sequence", 1)?;
    require_bool(delivered, expected_events[11], "waited", false)?;
    require_string(delivered, expected_events[11], "read_by", "ny")?;

    // The vessel's address space was left and resumed across the yield.
    let yielded = &records[12];
    require_control_header(
        yielded,
        expected_events[12],
        &[
            "sequence",
            "status",
            "address_space_round_trips",
            "resumed_in_ny",
            "peer_ran",
            "scheduler_preempted",
        ],
    )?;
    require_number(yielded, expected_events[12], "sequence", 4)?;
    require_string(yielded, expected_events[12], "status", "ok")?;
    require_number(yielded, expected_events[12], "address_space_round_trips", 1)?;
    require_bool(yielded, expected_events[12], "resumed_in_ny", true)?;
    // A second task did get the processor. It was not the scheduler that gave
    // it: this fixture entered the peer directly while the vessel was parked,
    // so `scheduler_preempted` is required to be false and no reader can take
    // this for evidence of scheduler-driven preemption.
    require_bool(yielded, expected_events[12], "peer_ran", true)?;
    require_bool(yielded, expected_events[12], "scheduler_preempted", false)?;

    let peer_exit = match expected {
        expected_peer::native => expected_peer_exit_code,
        expected_peer::stream { .. } => 0,
        expected_peer::echo(_, code) => u64::from(code),
        expected_peer::filter { .. } => u64::from(matches!(run, speaking_run::failed(_))),
    };
    verify_exit(records, 14, "speaking", 6, expected_exit_code, true)?;
    verify_exit(
        records,
        16,
        "peering",
        1 + deliveries + attempts,
        peer_exit,
        false,
    )?;
    verify_release(records, 17, initial_frames)
}

fn verify_entry(
    records: &[structured_record],
    index: usize,
    run: &str,
    grant: u64,
) -> Result<(), String> {
    let entered = &records[index];
    let event = expected_events[index];
    require_control_header(
        entered,
        event,
        &[
            "origin",
            "run",
            "grant",
            "mappings",
            "code_permissions",
            "writable_permissions",
            "stack_permissions",
            "guards_absent",
        ],
    )?;
    require_number(entered, event, "grant", grant)?;
    require_string(entered, event, "origin", "user")?;
    require_string(entered, event, "run", run)?;
    require_number(entered, event, "mappings", 3)?;
    require_string(entered, event, "code_permissions", "user_rx")?;
    require_string(entered, event, "writable_permissions", "user_rw_nx")?;
    require_string(entered, event, "stack_permissions", "user_rw_nx")?;
    require_bool(entered, event, "guards_absent", true)?;
    Ok(())
}

fn verify_exit(
    records: &[structured_record],
    index: usize,
    run: &str,
    sequence: u64,
    code: u64,
    returned: bool,
) -> Result<(), String> {
    let exited = &records[index];
    let event = expected_events[index];
    require_control_header(
        exited,
        event,
        &["sequence", "status", "run", "code", "returned_from_ny"],
    )?;
    require_number(exited, event, "sequence", sequence)?;
    require_string(exited, event, "status", "ok")?;
    require_string(exited, event, "run", run)?;
    require_number(exited, event, "code", code)?;
    require_bool(exited, event, "returned_from_ny", returned)?;
    Ok(())
}

fn verify_release(
    records: &[structured_record],
    index: usize,
    initial_frames: u64,
) -> Result<(), String> {
    let released = &records[index];
    let event = expected_events[index];
    require_control_header(
        released,
        event,
        &[
            "free_frames",
            "initial_free_frames",
            "data_owned_frames",
            "table_owned_frames",
            "active_circles",
            "active_tasks",
            "active_mappings",
            "channel_retired",
            "region_wiped",
            "transition_stack_wiped",
        ],
    )?;
    for field in ["free_frames", "initial_free_frames"] {
        require_number(released, event, field, initial_frames)?;
    }
    for field in [
        "data_owned_frames",
        "table_owned_frames",
        "active_circles",
        "active_tasks",
        "active_mappings",
    ] {
        require_number(released, event, field, 0)?;
    }
    for field in ["channel_retired", "region_wiped", "transition_stack_wiped"] {
        require_bool(released, event, field, true)?;
    }
    Ok(())
}

fn verify_remaining_runs(
    records: &[structured_record],
    initial_frames: u64,
    expected: expected_peer<'_>,
    first: Option<expected_peer<'_>>,
    first_run: speaking_run,
) -> Result<(), String> {
    // Each run receives a separate grant for its own mapped image.
    for (index, run, grant) in [
        (18, "failing", 5),
        (22, "drawing", 20),
        (26, "linking", linking_grant),
        (34, "unattended", linking_grant),
        (40, "revoked", linking_grant),
    ] {
        verify_entry(records, index, run, grant)?;
    }

    let reported = &records[19];
    require_control_header(
        reported,
        expected_events[19],
        &[
            "sequence",
            "status",
            "bytes",
            "composed_by",
            "issued_by",
            "from_region",
            "names_the_cause",
        ],
    )?;
    require_number(reported, expected_events[19], "sequence", 1)?;
    require_string(reported, expected_events[19], "status", "ok")?;
    require_number(
        reported,
        expected_events[19],
        "bytes",
        expected_failure_message_bytes,
    )?;
    require_string(reported, expected_events[19], "composed_by", "runtime")?;
    require_string(reported, expected_events[19], "issued_by", "binding")?;
    require_bool(reported, expected_events[19], "from_region", false)?;
    require_bool(reported, expected_events[19], "names_the_cause", true)?;

    let drew = &records[23];
    let event = expected_events[23];
    require_control_header(
        drew,
        event,
        &[
            "sequence",
            "status",
            "x",
            "y",
            "width",
            "height",
            "pixel_bytes",
            "every_pixel_matched",
            "issued_by",
        ],
    )?;
    require_number(drew, event, "sequence", 1)?;
    require_string(drew, event, "status", "ok")?;
    require_string(drew, event, "issued_by", "ny")?;
    require_number(drew, event, "x", 4)?;
    require_number(drew, event, "y", 7)?;
    require_number(drew, event, "width", expected_fill_width)?;
    require_number(drew, event, "height", expected_fill_height)?;
    require_number(drew, event, "pixel_bytes", expected_fill_bytes)?;
    require_bool(drew, event, "every_pixel_matched", true)?;

    // Revocation is a host action between calls, so it consumes no rite
    // sequence number. The next call must report the reduced grant.
    let revoked = &records[43];
    let event = expected_events[43];
    require_control_header(
        revoked,
        event,
        &["run", "after_sequence", "withdrawn", "remaining"],
    )?;
    require_string(revoked, event, "run", "revoked")?;
    require_number(revoked, event, "after_sequence", 2)?;
    require_number(revoked, event, "withdrawn", send_right)?;
    require_number(revoked, event, "remaining", remaining_grant)?;

    // Depth is measured after each call. A denied receive returns no bytes
    // and leaves the queued message available for the permitted retry.
    for (index, sequence, operation, status, depth, bytes, purpose) in [
        (27, 1, "port_declare", "denied", 0, 0, 0),
        (28, 2, "port_declare", "ok", 0, 24, 0),
        (29, 3, "endpoint_send", "ok", 1, 0, 0),
        (30, 4, "endpoint_receive", "denied", 1, 0, 99),
        (31, 5, "endpoint_receive", "ok", 0, 5, 7),
        (35, 1, "port_declare", "denied", 0, 0, 0),
        (36, 2, "port_declare", "ok", 0, 24, 0),
        (37, 3, "endpoint_send", "denied", 0, 0, 0),
        (41, 1, "port_declare", "denied", 0, 0, 0),
        (42, 2, "port_declare", "ok", 0, 24, 0),
        (44, 3, "endpoint_send", "denied", 0, 0, 0),
    ] {
        let record = &records[index];
        let event = expected_events[index];
        require_control_header(
            record,
            event,
            &[
                "sequence",
                "operation",
                "status",
                "run",
                "attended",
                "depth",
                "bytes",
                "purpose",
                "grant",
            ],
        )?;
        let (run, attended, grant) = match index {
            27..=31 => ("linking", true, linking_grant),
            35..=37 => ("unattended", false, linking_grant),
            41 | 42 => ("revoked", true, linking_grant),
            44 => ("revoked", true, remaining_grant),
            _ => return Err(format!("unexpected link record index {index}")),
        };
        require_string(record, event, "run", run)?;
        require_bool(record, event, "attended", attended)?;
        require_number(record, event, "sequence", sequence)?;
        require_string(record, event, "operation", operation)?;
        require_string(record, event, "status", status)?;
        require_number(record, event, "depth", depth)?;
        require_number(record, event, "bytes", bytes)?;
        require_number(record, event, "purpose", purpose)?;
        require_number(record, event, "grant", grant)?;
    }

    for (index, run, sequence, code, returned) in [
        (20, "failing", 2, expected_failure_exit_code, false),
        (24, "drawing", 2, expected_drawing_exit_code, true),
        (32, "linking", 6, expected_linking_exit_code, true),
        (38, "unattended", 4, expected_denied_send_exit_code, true),
        (45, "revoked", 4, expected_denied_send_exit_code, true),
    ] {
        verify_exit(records, index, run, sequence, code, returned)?;
    }

    // A run must return to the original boot accounting, even on failure.
    for index in [21, 25, 33, 39, 46] {
        verify_release(records, index, initial_frames)?;
    }

    // The base has a single peer write and exit. Each additional speaking
    // run has six Ny rites, a peer exit and two rites per delivered chunk.
    let extra_runs = u64::from(first.is_some());
    let deliveries = expected.deliveries() + first.map_or(0, expected_peer::deliveries);
    let attempts = deliveries.max(1);
    let extra_calls = 7 * extra_runs + deliveries + attempts - 1;
    // An interrupted rite still consumes its sequence number and call.
    let interrupted = u64::from(matches!(first_run, speaking_run::failed(failed_io::write)));
    let passed = &records[47];
    let event = expected_events[47];
    require_control_header(
        passed,
        event,
        &[
            "runs",
            "peer_tasks",
            "calls",
            "commits",
            "denials",
            "revocations",
            "console_writes",
            "deliveries",
            "link_deliveries",
            "yields",
            "ny_failures",
            "patches",
            "issued_by",
            "terminal",
        ],
    )?;
    for (field, expected) in [
        ("runs", 6 + extra_runs),
        ("peer_tasks", 1 + extra_runs),
        ("calls", 26 + extra_calls),
        ("commits", 20 + extra_calls - interrupted),
        ("denials", 6),
        ("revocations", 1),
        (
            "console_writes",
            4 + 3 * extra_runs + attempts - interrupted,
        ),
        ("deliveries", 1 + extra_runs + deliveries),
        ("link_deliveries", 1),
        ("yields", 1 + extra_runs),
        ("ny_failures", 1),
        ("patches", 1),
    ] {
        require_number(passed, event, field, expected)?;
    }
    require_string(passed, event, "issued_by", "ny")?;
    require_bool(passed, event, "terminal", true)
}

#[cfg(test)]
mod tests {
    use super::*;

    // Independent input to the oracle. This is synthetic evidence for the
    // host parser, never a substitute for the live QEMU run.
    fn fixture() -> Vec<&'static str> {
        let released = r#"{"schema":1,"event":"kernel.ny_vessel.released","level":"info","free_frames":65111,"initial_free_frames":65111,"data_owned_frames":0,"table_owned_frames":0,"active_circles":0,"active_tasks":0,"active_mappings":0,"channel_retired":true,"region_wiped":true,"transition_stack_wiped":true}"#;
        vec![
            r#"{"schema":1,"event":"boot.kernel.enter","level":"info","arch":"x86_64"}"#,
            r#"{"schema":1,"event":"kernel.fault_path.ready","level":"info","vectors":32,"tss":true,"double_fault_ist":1,"nmi_ist":2,"nmi_masked":true}"#,
            r#"{"schema":1,"event":"boot.omen.accepted","level":"info","version":2,"boot_drive":128}"#,
            r#"{"schema":1,"event":"boot.memory.map","level":"info","regions":9,"usable_bytes":266694656}"#,
            r#"{"schema":1,"event":"kernel.memory.ready","level":"info","frame_size":4096,"address_limit":4294967296,"total_frames":1048576,"free_frames":65111,"unavailable_frames":983465,"data_owned_frames":0,"table_owned_frames":0}"#,
            r#"{"schema":1,"event":"boot.display.ready","level":"info","width":1024,"height":768,"pitch":3072,"bpp":24}"#,
            r#"{"schema":1,"event":"boot.ready","level":"info","control_abi":"0.1","framebuffer":true}"#,
            r#"{"schema":1,"event":"kernel.ny_vessel.ready","level":"info","arch":"x86_64","vector":243,"grant":45,"image_bytes":6726,"entry":105553116270592,"region_pages":1,"operations":3}"#,
            r#"{"schema":1,"event":"kernel.ny_vessel.task.entered","level":"info","origin":"user","run":"speaking","mappings":3,"code_permissions":"user_rx","writable_permissions":"user_rw_nx","stack_permissions":"user_rw_nx","guards_absent":true,"grant":45}"#,
            r#"{"schema":1,"event":"kernel.ny_vessel.console.committed","level":"info","sequence":1,"status":"ok","bytes":38,"composed_by":"ny","issued_by":"ny","from_region":true,"carries_delivery":false}"#,
            r#"{"schema":1,"event":"kernel.ny_vessel.console.committed","level":"info","sequence":2,"status":"ok","bytes":23,"composed_by":"ny","issued_by":"ny","from_region":false,"carries_delivery":false}"#,
            r#"{"schema":1,"event":"kernel.ny_vessel.input.delivered","level":"info","sequence":3,"status":"ok","bytes":11,"origin":"human_text","delivery_sequence":1,"waited":false,"read_by":"ny"}"#,
            r#"{"schema":1,"event":"kernel.ny_vessel.yielded","level":"info","sequence":4,"status":"ok","address_space_round_trips":1,"resumed_in_ny":true,"peer_ran":true,"scheduler_preempted":false}"#,
            r#"{"schema":1,"event":"kernel.ny_vessel.console.committed","level":"info","sequence":5,"status":"ok","bytes":21,"composed_by":"matrix","issued_by":"ny","from_region":true,"carries_delivery":true}"#,
            r#"{"schema":1,"event":"kernel.ny_vessel.exited","level":"info","sequence":6,"status":"ok","run":"speaking","code":42,"returned_from_ny":true}"#,
            r#"{"schema":1,"event":"kernel.ny_vessel.peer.committed","level":"info","sequence":1,"status":"ok","bytes":33,"composed_by":"image","issued_by":"binding","from_region":false,"entered_ny":false}"#,
            r#"{"schema":1,"event":"kernel.ny_vessel.exited","level":"info","sequence":2,"status":"ok","run":"peering","code":55,"returned_from_ny":false}"#,
            released,
            r#"{"schema":1,"event":"kernel.ny_vessel.task.entered","level":"info","origin":"user","run":"failing","mappings":3,"code_permissions":"user_rx","writable_permissions":"user_rw_nx","stack_permissions":"user_rw_nx","guards_absent":true,"grant":5}"#,
            r#"{"schema":1,"event":"kernel.ny_vessel.failure.reported","level":"info","sequence":1,"status":"ok","bytes":64,"composed_by":"runtime","issued_by":"binding","from_region":false,"names_the_cause":true}"#,
            r#"{"schema":1,"event":"kernel.ny_vessel.exited","level":"info","sequence":2,"status":"ok","run":"failing","code":70,"returned_from_ny":false}"#,
            released,
            r#"{"schema":1,"event":"kernel.ny_vessel.task.entered","level":"info","origin":"user","run":"drawing","mappings":3,"code_permissions":"user_rx","writable_permissions":"user_rw_nx","stack_permissions":"user_rw_nx","guards_absent":true,"grant":20}"#,
            r#"{"schema":1,"event":"kernel.ny_vessel.drew","level":"info","sequence":1,"status":"ok","x":4,"y":7,"width":16,"height":3,"pixel_bytes":144,"every_pixel_matched":true,"issued_by":"ny"}"#,
            r#"{"schema":1,"event":"kernel.ny_vessel.exited","level":"info","sequence":2,"status":"ok","run":"drawing","code":44,"returned_from_ny":true}"#,
            released,
            r#"{"schema":1,"event":"kernel.ny_vessel.task.entered","level":"info","origin":"user","run":"linking","mappings":3,"code_permissions":"user_rx","writable_permissions":"user_rw_nx","stack_permissions":"user_rw_nx","guards_absent":true,"grant":1796}"#,
            r#"{"schema":1,"event":"kernel.ny_vessel.link","level":"info","run":"linking","attended":true,"sequence":1,"operation":"port_declare","status":"denied","depth":0,"bytes":0,"purpose":0,"grant":1796}"#,
            r#"{"schema":1,"event":"kernel.ny_vessel.link","level":"info","run":"linking","attended":true,"sequence":2,"operation":"port_declare","status":"ok","depth":0,"bytes":24,"purpose":0,"grant":1796}"#,
            r#"{"schema":1,"event":"kernel.ny_vessel.link","level":"info","run":"linking","attended":true,"sequence":3,"operation":"endpoint_send","status":"ok","depth":1,"bytes":0,"purpose":0,"grant":1796}"#,
            r#"{"schema":1,"event":"kernel.ny_vessel.link","level":"info","run":"linking","attended":true,"sequence":4,"operation":"endpoint_receive","status":"denied","depth":1,"bytes":0,"purpose":99,"grant":1796}"#,
            r#"{"schema":1,"event":"kernel.ny_vessel.link","level":"info","run":"linking","attended":true,"sequence":5,"operation":"endpoint_receive","status":"ok","depth":0,"bytes":5,"purpose":7,"grant":1796}"#,
            r#"{"schema":1,"event":"kernel.ny_vessel.exited","level":"info","sequence":6,"status":"ok","run":"linking","code":43,"returned_from_ny":true}"#,
            released,
            r#"{"schema":1,"event":"kernel.ny_vessel.task.entered","level":"info","origin":"user","run":"unattended","mappings":3,"code_permissions":"user_rx","writable_permissions":"user_rw_nx","stack_permissions":"user_rw_nx","guards_absent":true,"grant":1796}"#,
            r#"{"schema":1,"event":"kernel.ny_vessel.link","level":"info","run":"unattended","attended":false,"sequence":1,"operation":"port_declare","status":"denied","depth":0,"bytes":0,"purpose":0,"grant":1796}"#,
            r#"{"schema":1,"event":"kernel.ny_vessel.link","level":"info","run":"unattended","attended":false,"sequence":2,"operation":"port_declare","status":"ok","depth":0,"bytes":24,"purpose":0,"grant":1796}"#,
            r#"{"schema":1,"event":"kernel.ny_vessel.link","level":"info","run":"unattended","attended":false,"sequence":3,"operation":"endpoint_send","status":"denied","depth":0,"bytes":0,"purpose":0,"grant":1796}"#,
            r#"{"schema":1,"event":"kernel.ny_vessel.exited","level":"info","sequence":4,"status":"ok","run":"unattended","code":22,"returned_from_ny":true}"#,
            released,
            r#"{"schema":1,"event":"kernel.ny_vessel.task.entered","level":"info","origin":"user","run":"revoked","mappings":3,"code_permissions":"user_rx","writable_permissions":"user_rw_nx","stack_permissions":"user_rw_nx","guards_absent":true,"grant":1796}"#,
            r#"{"schema":1,"event":"kernel.ny_vessel.link","level":"info","run":"revoked","attended":true,"sequence":1,"operation":"port_declare","status":"denied","depth":0,"bytes":0,"purpose":0,"grant":1796}"#,
            r#"{"schema":1,"event":"kernel.ny_vessel.link","level":"info","run":"revoked","attended":true,"sequence":2,"operation":"port_declare","status":"ok","depth":0,"bytes":24,"purpose":0,"grant":1796}"#,
            r#"{"schema":1,"event":"kernel.ny_vessel.revoked","level":"info","run":"revoked","after_sequence":2,"withdrawn":512,"remaining":1284}"#,
            r#"{"schema":1,"event":"kernel.ny_vessel.link","level":"info","run":"revoked","attended":true,"sequence":3,"operation":"endpoint_send","status":"denied","depth":0,"bytes":0,"purpose":0,"grant":1284}"#,
            r#"{"schema":1,"event":"kernel.ny_vessel.exited","level":"info","sequence":4,"status":"ok","run":"revoked","code":22,"returned_from_ny":true}"#,
            released,
            r#"{"schema":1,"event":"kernel.ny_vessel.passed","level":"info","runs":6,"peer_tasks":1,"calls":26,"commits":20,"console_writes":5,"deliveries":1,"yields":1,"ny_failures":1,"patches":1,"issued_by":"ny","terminal":true,"denials":6,"revocations":1,"link_deliveries":1}"#,
        ]
    }

    #[test]
    fn accepts_all_six_runs_and_serial_line_endings() {
        let records = fixture();
        verify_native_fixture(&records, "\n").unwrap();
        verify_native_fixture(&records, "\r\n").unwrap();
    }

    fn verify_native_fixture(records: &[&str], separator: &str) -> Result<(), String> {
        let mut records = records.to_vec();
        records.insert(5, network_device_smoke::absent_device);
        verify_transcript(&records.join(separator))
    }

    #[test]
    fn rejects_an_absent_or_changed_network_record() {
        let original = fixture();
        assert!(verify_transcript(&original.join("\n")).is_err());
        let mut misplaced = original.clone();
        misplaced.insert(6, network_device_smoke::absent_device);
        assert!(verify_transcript(&misplaced.join("\n")).is_err());
        let mut changed = original;
        let opened =
            network_device_smoke::absent_device.replace("\"opened\":false", "\"opened\":true");
        changed.insert(5, &opened);
        assert!(verify_transcript(&changed.join("\n")).is_err());
    }

    #[test]
    fn live_boot_requires_the_absent_adapter_and_replay_preserves_older_captures() {
        let mut records = fixture();
        let old = records.join("\n") + "\n";
        verify_transcript(&old).unwrap();
        assert!(verify_live_transcript(&old).is_err());

        let probe = network_device_smoke::absent_device;
        records.insert(5, probe);
        for ending in ["\n", "\r\n"] {
            let current = records.join(ending) + ending;
            verify_live_transcript(&current).unwrap();
            verify_transcript(&current).unwrap();
            for changed in [
                current.replace(r#""kept":false"#, r#""kept":true"#),
                current.replace(r#""runs":6"#, r#""runs":5"#),
                current.replace(probe, &format!("{probe}{ending}{probe}")),
            ] {
                assert!(verify_live_transcript(&changed).is_err());
                assert!(verify_transcript(&changed).is_err());
            }
        }
    }

    #[test]
    fn rejects_missing_repeated_and_reordered_events() {
        let records = fixture();
        for index in 0..records.len() {
            let mut removed = records.clone();
            removed.remove(index);
            assert!(
                verify_native_fixture(&removed, "\n").is_err(),
                "missing {index}"
            );
            let mut duplicated = records.clone();
            duplicated.insert(index, records[index]);
            assert!(
                verify_native_fixture(&duplicated, "\n").is_err(),
                "duplicate {index}"
            );
            if index + 1 < records.len() {
                let mut reordered = records.clone();
                reordered.swap(index, index + 1);
                assert!(
                    verify_native_fixture(&reordered, "\n").is_err(),
                    "reordered {index}"
                );
            }
        }
    }

    #[test]
    fn rejects_widened_grants_lost_messages_and_incorrect_attendance() {
        let records = fixture();
        for (index, original, replacement) in [
            (7, r#""grant":45"#, r#""grant":63"#),
            (26, r#""grant":1796"#, r#""grant":1797"#),
            (30, r#""depth":1"#, r#""depth":0"#),
            (30, r#""bytes":0"#, r#""bytes":5"#),
            (31, r#""purpose":7"#, r#""purpose":99"#),
            (37, r#""attended":false"#, r#""attended":true"#),
            (37, r#""status":"denied""#, r#""status":"ok""#),
            (37, r#""depth":0"#, r#""depth":1"#),
            (40, r#""grant":1796"#, r#""grant":1284"#),
            (41, r#""attended":true"#, r#""attended":false"#),
            (42, r#""grant":1796"#, r#""grant":1284"#),
            (43, r#""after_sequence":2"#, r#""after_sequence":3"#),
            (43, r#""withdrawn":512"#, r#""withdrawn":256"#),
            (43, r#""remaining":1284"#, r#""remaining":1796"#),
            (44, r#""grant":1284"#, r#""grant":1796"#),
            (44, r#""attended":true"#, r#""attended":false"#),
            (44, r#""status":"denied""#, r#""status":"ok""#),
            (44, r#""depth":0"#, r#""depth":1"#),
            (45, r#""code":22"#, r#""code":43"#),
            (47, r#""denials":6"#, r#""denials":4"#),
            (47, r#""revocations":1"#, r#""revocations":0"#),
        ] {
            let changed = records[index].replace(original, replacement);
            assert_ne!(changed, records[index], "ineffective mutation at {index}");
            let mut lines = records.clone();
            lines[index] = &changed;
            assert!(
                verify_native_fixture(&lines, "\n").is_err(),
                "accepted {index} {replacement}"
            );
        }
    }

    #[test]
    fn rejects_a_missing_or_late_revocation_even_when_the_send_was_denied() {
        let mut records = fixture();
        let withdrawal = records.remove(43);
        assert!(verify_native_fixture(&records, "\n").is_err());
        records.insert(44, withdrawal);
        assert!(verify_native_fixture(&records, "\n").is_err());
    }

    #[test]
    fn rejects_a_successful_send_after_revocation_even_with_matching_totals() {
        let mut records = fixture();
        let sent = records[44].replace(
            r#""status":"denied","depth":0"#,
            r#""status":"ok","depth":1"#,
        );
        let totals = records[47]
            .replace(r#""commits":20"#, r#""commits":21"#)
            .replace(r#""denials":6"#, r#""denials":5"#);
        assert_ne!(sent, records[44]);
        assert_ne!(totals, records[47]);
        records[44] = &sent;
        records[47] = &totals;
        assert!(verify_native_fixture(&records, "\n").is_err());
    }

    fn serial_fixture() -> Vec<&'static str> {
        let mut records = fixture();
        records[15] = r#"{"schema":1,"event":"kernel.ny_vessel.peer.committed","level":"info","sequence":2,"status":"ok","bytes":1,"composed_by":"image","issued_by":"binding","from_region":false,"entered_ny":false,"input_byte":65,"output_byte":65,"grant":37,"delivery_sequence":1}"#;
        records[16] = r#"{"schema":1,"event":"kernel.ny_vessel.exited","level":"info","sequence":3,"status":"ok","run":"peering","code":97,"returned_from_ny":false}"#;
        records[47] = r#"{"schema":1,"event":"kernel.ny_vessel.passed","level":"info","runs":6,"peer_tasks":1,"calls":27,"commits":21,"console_writes":5,"deliveries":2,"yields":1,"ny_failures":1,"patches":1,"issued_by":"ny","terminal":true,"denials":6,"revocations":1,"link_deliveries":1}"#;
        records
    }

    #[test]
    fn verifies_only_the_requested_serial_peer_and_checks_the_shared_lifecycle() {
        assert!(verify_serial_peer_transcript(&fixture().join("\n"), 65, 97).is_err());
        let records = serial_fixture();
        let transcript = records.join("\r\n");
        verify_serial_peer_transcript(&transcript, 65, 97).unwrap();
        assert!(verify_native_fixture(&records, "\r\n").is_err());
        assert!(verify_serial_peer_transcript(&transcript, 66, 97).is_err());
        assert!(verify_serial_peer_transcript(&transcript, 65, 98).is_err());
        reject_field_mutations(records, expected_peer::echo(65, 97), &[]);
    }

    #[test]
    fn planned_peer_requires_one_exact_preparation_record_immediately_after_ready() {
        let mut records = serial_fixture();
        let verify = |lines: &[&str]| verify_planned_peer_transcript(&lines.join("\r\n"), 65, 97);
        assert!(verify(&records).is_err());
        let prepared = r#"{"schema":1,"event":"kernel.ny_vessel.image.prepared","level":"info","input_bytes":9864,"copied_bytes":384,"bindings":5,"planner_exits":1,"planner_released":true}"#;
        records.insert(8, prepared);
        verify(&records).unwrap();
        let transcript = records.join("\n");
        assert!(verify_native_fixture(&records, "\n").is_err());
        assert!(verify_serial_peer_transcript(&transcript, 65, 97).is_err());
        assert!(verify_planned_peer_transcript(&transcript, 66, 97).is_err());
        assert!(verify_planned_peer_transcript(&transcript, 65, 98).is_err());
        for index in [7, 9] {
            let mut reordered = records.clone();
            reordered.swap(8, index);
            assert!(verify(&reordered).is_err());
        }
        for extra in [prepared, ""] {
            let mut duplicate = records.clone();
            duplicate.insert(8, extra);
            assert!(verify(&duplicate).is_err());
        }
        for changed in [
            prepared.replace(
                r#""input_bytes":9864,"copied_bytes":384"#,
                r#""copied_bytes":384,"input_bytes":9864"#,
            ),
            prepared.replace(',', ", "),
            format!("{prepared} "),
        ] {
            let mut altered = records.clone();
            altered[8] = &changed;
            assert!(verify(&altered).is_err());
        }
        assert!(verify_streamed_peer_transcript(&transcript, 65, 97).is_err());
        reject_field_mutations(records, expected_peer::echo(65, 97), &[prepared_image]);
    }

    #[test]
    fn streamed_peer_requires_exact_acceptance_then_retirement_of_planner_and_source() {
        let mut records = serial_fixture();
        let verify = |lines: &[&str]| verify_streamed_peer_transcript(&lines.join("\r\n"), 65, 97);
        assert!(verify(&records).is_err());
        let accepted = r#"{"schema":1,"event":"kernel.ny_vessel.image.accepted","level":"info","transport":"com1","input_bytes":9864,"sha256":"2f27a4973bb8a036a1383daac8be8bb2f775d39da37da4e080ca6536e7432cea"}"#;
        let prepared = r#"{"schema":1,"event":"kernel.ny_vessel.image.prepared","level":"info","input_bytes":9864,"copied_bytes":384,"bindings":5,"planner_exits":1,"planner_released":true,"source_released":true}"#;
        records.splice(8..8, [accepted, prepared]);
        assert_eq!(records.len(), 50);
        verify(&records).unwrap();
        let transcript = records.join("\n");
        assert!(verify_native_fixture(&records, "\n").is_err());
        assert!(verify_serial_peer_transcript(&transcript, 65, 97).is_err());
        assert!(verify_planned_peer_transcript(&transcript, 65, 97).is_err());
        assert!(verify_streamed_peer_transcript(&transcript, 66, 97).is_err());
        assert!(verify_streamed_peer_transcript(&transcript, 65, 98).is_err());
        for index in [8, 9] {
            let mut missing = records.clone();
            missing.remove(index);
            assert!(verify(&missing).is_err());
            let mut duplicate = records.clone();
            duplicate.insert(index, records[index]);
            assert!(verify(&duplicate).is_err());
            let mut blank = records.clone();
            blank.insert(index, "");
            assert!(verify(&blank).is_err());
        }
        for index in [7, 8, 9] {
            let mut reordered = records.clone();
            reordered.swap(index, index + 1);
            assert!(verify(&reordered).is_err());
        }
        for (index, changed) in [
            (8, accepted.replace("2f27a497", "2f27a498")),
            (8, accepted.replace("com1", "com2")),
            (8, accepted.replace(',', ", ")),
            (9, prepared.replace(r#","source_released":true"#, "")),
            (9, prepared.replace(r#","planner_released":true"#, "")),
            (
                9,
                prepared.replace(
                    r#""planner_released":true,"source_released":true"#,
                    r#""source_released":true,"planner_released":true"#,
                ),
            ),
        ] {
            let mut altered = records.clone();
            altered[index] = &changed;
            assert!(verify(&altered).is_err());
        }
        reject_field_mutations(
            records,
            expected_peer::echo(65, 97),
            &[accepted_stream, prepared_stream],
        );
    }

    #[test]
    fn selection_must_precede_readiness_and_match_the_requested_program() {
        let mut lines = serial_fixture();
        lines.splice(
            8..8,
            [accepted_stream, prepared_stream, section_permissions],
        );
        let verify =
            |lines: &[&str]| verify_sectioned_peer_transcript(&lines.join("\r\n"), 65, 97, true);
        assert!(verify(&lines).is_err());
        lines.splice(7..7, [selection_prompt, selected_key]);
        verify(&lines).unwrap();
        assert!(verify_sectioned_peer_transcript(&lines.join("\n"), 65, 97, false).is_err());
        for i in [7, 8] {
            let mut altered = lines.clone();
            altered.remove(i);
            assert!(verify(&altered).is_err());
            let mut altered = lines.clone();
            altered.insert(i, lines[i]);
            assert!(verify(&altered).is_err());
            let mut altered = lines.clone();
            altered.swap(i, i + 1);
            assert!(verify(&altered).is_err());
        }
        lines[8] = selected_filter;
        assert!(verify(&lines).is_err());
    }

    #[test]
    fn sectioned_peer_requires_exact_permissions_immediately_after_preparation() {
        let verify =
            |lines: &[&str]| verify_sectioned_peer_transcript(&lines.join("\r\n"), 65, 97, false);
        assert!(verify(&fixture()).is_err());
        let mut records = serial_fixture();
        assert!(verify(&records).is_err());
        records.insert(8, prepared_image);
        assert!(verify(&records).is_err());
        records.splice(8..9, [accepted_stream, prepared_stream]);
        assert!(verify(&records).is_err());
        let sections = r#"{"schema":1,"event":"kernel.ny_vessel.image.sections","level":"info","code_pages":1,"read_only_pages":1,"code_writable":false,"data_writable":false,"data_executable":false,"verified":true}"#;
        records.insert(10, sections);
        assert_eq!(records.len(), 51);
        verify(&records).unwrap();
        let transcript = records.join("\n");
        assert!(verify_native_fixture(&records, "\n").is_err());
        assert!(verify_serial_peer_transcript(&transcript, 65, 97).is_err());
        assert!(verify_planned_peer_transcript(&transcript, 65, 97).is_err());
        assert!(verify_streamed_peer_transcript(&transcript, 65, 97).is_err());
        assert!(verify_sectioned_peer_transcript(&transcript, 66, 97, false).is_err());
        assert!(verify_sectioned_peer_transcript(&transcript, 65, 98, false).is_err());
        for index in [8, 9, 10] {
            let mut missing = records.clone();
            missing.remove(index);
            assert!(verify(&missing).is_err());
            let mut reordered = records.clone();
            reordered.swap(index, index + 1);
            assert!(verify(&reordered).is_err());
            for extra in [records[index], ""] {
                let mut extended = records.clone();
                extended.insert(index, extra);
                assert!(verify(&extended).is_err());
            }
        }
        for changed in [
            sections.replace(',', ", "),
            sections.replace(
                r#""code_pages":1,"read_only_pages":1"#,
                r#""read_only_pages":1,"code_pages":1"#,
            ),
        ] {
            let mut altered = records.clone();
            altered[10] = &changed;
            assert!(verify(&altered).is_err());
        }
        reject_field_mutations(
            records,
            expected_peer::echo(65, 97),
            &[accepted_stream, prepared_stream, section_permissions],
        );
    }

    #[test]
    fn filter_peer_requires_the_pinned_image_zero_fill_and_both_byte_strings() {
        let mut records = serial_fixture();
        records[15] = r#"{"schema":1,"event":"kernel.ny_vessel.peer.committed","level":"info","sequence":2,"status":"ok","bytes":10,"composed_by":"image","issued_by":"binding","from_region":false,"entered_ny":false,"input_hex":"48656c6c6f2c204e7921","output_hex":"55727979622c20416c21","grant":37,"delivery_sequence":1}"#;
        records[16] = r#"{"schema":1,"event":"kernel.ny_vessel.exited","level":"info","sequence":3,"status":"ok","run":"peering","code":0,"returned_from_ny":false}"#;
        let accepted = r#"{"schema":1,"event":"kernel.ny_vessel.image.accepted","level":"info","transport":"com1","input_bytes":9864,"sha256":"990842d8ea734d2756a2ec3636a9c09b88036e58295f02b244ee7f5c35ce49b7"}"#;
        let prepared = r#"{"schema":1,"event":"kernel.ny_vessel.image.prepared","level":"info","input_bytes":9864,"copied_bytes":524,"bindings":5,"planner_exits":1,"planner_released":true,"source_released":true,"zeroed_bytes":8192}"#;
        records.splice(8..8, [accepted, prepared, section_permissions]);
        assert_eq!(records.len(), 51);
        let transcript = records.join("\r\n");
        let (input, output) = ("Hello, Ny!", "Uryyb, Al!");
        let verify = |text: &str| verify_filter_peer_transcript(text, input, output, false);
        verify(&transcript).unwrap();
        assert!(verify_sectioned_peer_transcript(&transcript, 72, 0, false).is_err());
        assert!(verify_filter_peer_transcript(&transcript, "Hello, NY!", output, false).is_err());
        assert!(verify_filter_peer_transcript(&transcript, input, input, false).is_err());
        for (original, replacement) in [
            (accepted, accepted_stream),
            (prepared, prepared_stream),
            (r#""zeroed_bytes":8192"#, r#""zeroed_bytes":8191"#),
            ("55727979622c20416c21", "55727979622C20416C21"),
            ("48656c6c6f2c204e7921", "48656c6c6f2c204e79"),
        ] {
            let changed = transcript.replace(original, replacement);
            assert_ne!(changed, transcript);
            assert!(verify(&changed).is_err());
        }
        reject_field_mutations(
            records,
            expected_peer::buffered_filter(input, output),
            &[accepted_filter, prepared_filter, section_permissions],
        );
    }

    fn filter_write(sequence: usize, delivery: usize, start: usize, end: usize) -> String {
        let input_hex = "4142434445464748494a4b4c4d4e4f505152535455565758595a313233343536";
        let output_hex = "4e4f505152535455565758595a4142434445464748494a4b4c4d313233343536";
        let bytes = end - start;
        let input = &input_hex[2 * start..2 * end];
        let output = &output_hex[2 * start..2 * end];
        format!(
            r#"{{"schema":1,"event":"kernel.ny_vessel.peer.committed","level":"info","sequence":{sequence},"status":"ok","bytes":{bytes},"composed_by":"image","issued_by":"binding","from_region":false,"entered_ny":false,"input_hex":"{input}","output_hex":"{output}","grant":37,"delivery_sequence":{delivery}}}"#
        )
    }

    fn filter_fixture<'a>(first: &'a str, second: Option<&'a str>) -> Vec<&'a str> {
        let mut records = serial_fixture();
        records[15] = first;
        records[16] = r#"{"schema":1,"event":"kernel.ny_vessel.exited","level":"info","sequence":3,"status":"ok","run":"peering","code":0,"returned_from_ny":false}"#;
        if let Some(second) = second {
            records[16] = r#"{"schema":1,"event":"kernel.ny_vessel.exited","level":"info","sequence":5,"status":"ok","run":"peering","code":0,"returned_from_ny":false}"#;
            records[47] = r#"{"schema":1,"event":"kernel.ny_vessel.passed","level":"info","runs":6,"peer_tasks":1,"calls":29,"commits":23,"console_writes":6,"deliveries":3,"yields":1,"ny_failures":1,"patches":1,"issued_by":"ny","terminal":true,"denials":6,"revocations":1,"link_deliveries":1}"#;
            records.insert(16, second);
        }
        let image = [accepted_filter, prepared_filter, section_permissions];
        records.splice(8..8, image);
        records
    }

    #[test]
    fn recovery_requires_complete_rollback_before_one_fresh_selection() {
        let mut key = serial_fixture();
        key.splice(
            8..8,
            [accepted_stream, prepared_stream, section_permissions],
        );
        let ready = key[7].replace("6726", "8168");
        let refusal = r#"{"schema":1,"event":"kernel.ny_vessel.image.refused","level":"info","reason":"ny_plan_declined","input_bytes":9864,"planner_exits":1,"planner_released":true,"source_released":true,"free_frames":65111,"initial_free_frames":65111,"data_owned_frames":0,"table_owned_frames":0,"active_leases":0,"bound_leases":0,"application_started":false}"#;
        let mut rows = key[..7].to_vec();
        rows.extend([
            selection_prompt,
            selected_filter,
            &ready,
            refusal,
            retry_prompt,
            selected_key,
            &ready,
        ]);
        rows.extend_from_slice(&key[8..]);
        let input = ["getkey", "A", ""];
        let verify =
            |text: &str| verify_recovery_transcript(text, "rot13", "ny_plan_declined", input);
        let transcript = rows.join("\r\n");
        verify(&transcript).unwrap();
        assert!(verify_sectioned_peer_transcript(&transcript, 65, 97, true).is_err());
        assert!(verify_pair_transcript(&transcript, ["rot13", "A", ""], input).is_err());
        for (profile, reason, replacement) in [
            ("getkey", "ny_plan_declined", input),
            ("rot13", "ny_plan_digest_mismatch", input),
            ("rot13", "ny_plan_declined", ["getkey", "B", ""]),
            ("rot13", "ny_plan_declined", ["rot13", "A", ""]),
            ("rot13", "ny_plan_declined", ["getkey", "A", "A"]),
        ] {
            assert!(verify_recovery_transcript(&transcript, profile, reason, replacement).is_err());
        }
        for reason in [
            "ny_plan_transfer_failed",
            "ny_plan_retirement",
            "ny_plan_source_release",
            "ny_plan_trailer_invalid",
        ] {
            let changed = transcript.replace("ny_plan_declined", reason);
            assert!(verify_recovery_transcript(&changed, "rot13", reason, input).is_err());
        }
        for (from, to) in [
            ("NYN1", "NYP1"),
            (r#""attempt":2"#, r#""attempt":3"#),
            (r#""input_bytes":9864"#, r#""input_bytes":9863"#),
            (r#""planner_exits":1"#, r#""planner_exits":0"#),
            (r#""planner_released":true"#, r#""planner_released":false"#),
            (r#""source_released":true"#, r#""source_released":false"#),
            (
                r#""free_frames":65111,"initial"#,
                r#""free_frames":65110,"initial"#,
            ),
            (
                r#""initial_free_frames":65111"#,
                r#""initial_free_frames":65110"#,
            ),
            (
                r#""data_owned_frames":0,"table_owned_frames":0,"active_leases""#,
                r#""data_owned_frames":1,"table_owned_frames":0,"active_leases""#,
            ),
            (
                r#""table_owned_frames":0,"active_leases""#,
                r#""table_owned_frames":1,"active_leases""#,
            ),
            (r#""active_leases":0"#, r#""active_leases":1"#),
            (r#""bound_leases":0"#, r#""bound_leases":1"#),
            (
                r#""application_started":false"#,
                r#""application_started":true"#,
            ),
            (r#""peer_tasks":1"#, r#""peer_tasks":2"#),
            (r#""code":97"#, r#""code":0"#),
        ] {
            let changed = transcript.replacen(from, to, 1);
            assert_ne!(changed, transcript);
            assert!(verify(&changed).is_err(), "accepted {to}");
        }
        for index in [9, 13] {
            let mut changed = rows.clone();
            changed[index] = key[7];
            assert!(
                verify(&changed.join("\n")).is_err(),
                "template size {index}"
            );
        }
        for index in 7..=14 {
            let mut changed = rows.clone();
            changed.remove(index);
            assert!(verify(&changed.join("\n")).is_err(), "missing {index}");
            let mut changed = rows.clone();
            changed.insert(index, rows[index]);
            assert!(verify(&changed.join("\n")).is_err(), "duplicate {index}");
            let mut changed = rows.clone();
            changed.swap(index, index + 1);
            assert!(verify(&changed.join("\n")).is_err(), "displaced {index}");
        }
        for unexpected in [
            accepted_filter,
            prepared_filter,
            rows[17],
            next_prompt,
            rows[0],
        ] {
            let mut changed = rows.clone();
            changed.insert(10, unexpected);
            assert!(verify(&changed.join("\n")).is_err());
        }
        let mut rebooted = rows.clone();
        rebooted.splice(11..11, key[..7].iter().copied());
        assert!(verify(&rebooted.join("\n")).is_err());
        assert!(verify(&format!("{transcript}\n{retry_prompt}")).is_err());
    }

    #[test]
    fn recovery_checks_buffered_and_live_replacements_across_both_profiles() {
        let first = filter_write(2, 1, 0, 2);
        let second = filter_write(4, 2, 2, 3);
        for (profile, confirmation, reason, mode, extra) in [
            (
                "getkey",
                selected_key,
                "ny_plan_policy_mismatch",
                "rot13",
                "",
            ),
            (
                "rot13",
                selected_filter,
                "ny_plan_digest_mismatch",
                "live",
                "C",
            ),
        ] {
            let mut records = filter_fixture(&first, (mode == "live").then_some(second.as_str()));
            if mode == "live" {
                records.insert(12, r#"{"schema":1,"event":"kernel.ny_vessel.peer.waiting","level":"info","sequence":2,"delivery_sequence":1,"capacity":2,"output_hex":"4e4f"}"#);
            }
            let ready = records[7].replace("6726", "8168");
            let refusal = format!(
                r#"{{"schema":1,"event":"kernel.ny_vessel.image.refused","level":"info","reason":"{reason}","input_bytes":9864,"planner_exits":1,"planner_released":true,"source_released":true,"free_frames":65111,"initial_free_frames":65111,"data_owned_frames":0,"table_owned_frames":0,"active_leases":0,"bound_leases":0,"application_started":false}}"#
            );
            records.splice(
                7..8,
                [
                    selection_prompt,
                    confirmation,
                    &ready,
                    &refusal,
                    retry_prompt,
                    selected_filter,
                    &ready,
                ],
            );
            let transcript = records.join("\n");
            verify_recovery_transcript(&transcript, profile, reason, [mode, "AB", extra]).unwrap();
            assert!(
                verify_recovery_transcript(&transcript, profile, reason, [mode, "AB", "D"])
                    .is_err()
            );
        }
    }

    #[test]
    fn failover_requires_a_failed_live_read_and_a_fully_retired_first_run() {
        let write = filter_write(2, 1, 0, 2);
        let followup = filter_write(4, 2, 2, 3);
        let wait = r#"{"schema":1,"event":"kernel.ny_vessel.peer.waiting","level":"info","sequence":2,"delivery_sequence":1,"capacity":2,"output_hex":"4e4f"}"#;
        let mut opening = filter_fixture(&write, None);
        opening.insert(12, wait);
        // Keep only the speaking run, through the shared release.
        opening.truncate(opening.len() - 30);
        let ready = opening[7].replace("6726", "8168");
        opening.splice(7..8, [selection_prompt, selected_filter, &ready]);
        let exit = opening.len() - 2;
        let success = opening[exit];
        let failure = success.replace(r#""code":0"#, r#""code":1"#);
        opening[exit] = &failure;
        let boundary = opening.len();
        let marker = r#"{"schema":1,"event":"kernel.ny_vessel.peer.failed","level":"info","launch":1,"profile":"rot13","operation":"ReadFile","code":1,"deliveries":1,"retired":true}"#;
        let mut key = serial_fixture();
        key.splice(
            8..8,
            [accepted_stream, prepared_stream, section_permissions],
        );
        let filter = filter_fixture(&write, None);
        let mut live = filter_fixture(&write, Some(&followup));
        live.insert(12, wait);
        for (replacement, profile, args) in [
            (&key, selected_key, ["getkey", "A", ""]),
            (&filter, selected_filter, ["rot13", "AB", ""]),
            (&live, selected_filter, ["live", "AB", "C"]),
        ] {
            let mut rows = opening.clone();
            rows.extend([marker, next_prompt, profile, &ready]);
            rows.extend_from_slice(&replacement[8..replacement.len() - 1]);
            rows.push(if args[2].is_empty() {
                r#"{"schema":1,"event":"kernel.ny_vessel.passed","level":"info","runs":7,"peer_tasks":2,"calls":36,"commits":30,"console_writes":9,"deliveries":4,"yields":2,"ny_failures":1,"patches":1,"issued_by":"ny","terminal":true,"denials":6,"revocations":1,"link_deliveries":1}"#
            } else {
                r#"{"schema":1,"event":"kernel.ny_vessel.passed","level":"info","runs":7,"peer_tasks":2,"calls":38,"commits":32,"console_writes":10,"deliveries":5,"yields":2,"ny_failures":1,"patches":1,"issued_by":"ny","terminal":true,"denials":6,"revocations":1,"link_deliveries":1}"#
            });
            let verify = |text: &str| verify_failover_transcript(text, "AB", args);
            let text = rows.join("\r\n");
            verify(&text).unwrap();
            assert!(verify_failover_transcript(&text, "AC", args).is_err());
            let pair = |text: &str| verify_pair_transcript(text, ["live", "AB", ""], args);
            assert!(pair(&text).is_err());
            let mut ordinary = rows.clone();
            ordinary[exit] = success;
            assert!(verify(&ordinary.join("\n")).is_err());
            ordinary.remove(boundary);
            let eof = ordinary.join("\n");
            pair(&eof).unwrap();
            assert!(verify(&eof).is_err());

            for (from, to) in [
                (r#""operation":"ReadFile""#, r#""operation":"WriteFile""#),
                (r#""launch":1"#, r#""launch":2"#),
                (r#""retired":true"#, r#""retired":false"#),
                (r#""region_wiped":true"#, r#""region_wiped":false"#),
                (r#""delivery_sequence":1"#, r#""delivery_sequence":2"#),
                (r#""yields":2"#, r#""yields":1"#),
                (r#""peer_tasks":2"#, r#""peer_tasks":1"#),
            ] {
                let changed = text.replacen(from, to, 1);
                assert_ne!(changed, text);
                assert!(verify(&changed).is_err(), "accepted {to}");
            }
            for index in exit..=boundary + 2 {
                let mut changed = rows.clone();
                changed.remove(index);
                assert!(verify(&changed.join("\n")).is_err(), "missing {index}");
                let mut changed = rows.clone();
                changed.swap(index, index + 1);
                assert!(verify(&changed.join("\n")).is_err(), "displaced {index}");
            }
            let mut reboot = rows.clone();
            reboot.splice(boundary + 1..boundary + 1, rows[..7].iter().copied());
            assert!(verify(&reboot.join("\n")).is_err());
        }
    }

    #[test]
    fn interrupted_write_counts_the_attempt_but_only_commits_first_output() {
        let first = filter_write(2, 1, 0, 2);
        let second = filter_write(4, 2, 2, 4);
        let wait = r#"{"schema":1,"event":"kernel.ny_vessel.peer.waiting","level":"info","sequence":2,"delivery_sequence":1,"capacity":2,"output_hex":"4e4f"}"#;
        let interrupted = r#"{"schema":1,"event":"kernel.ny_vessel.peer.write_failed","level":"info","sequence":4,"status":"interrupted","bytes":0,"input_hex":"4344","attempted_hex":"5051","grant":37,"delivery_sequence":2}"#;
        let marker = r#"{"schema":1,"event":"kernel.ny_vessel.peer.failed","level":"info","launch":1,"profile":"rot13","operation":"WriteFile","code":1,"deliveries":2,"retired":true}"#;
        let mut live = filter_fixture(&first, Some(&second));
        live.insert(12, wait);
        let ready = live[7].replace("6726", "8168");
        live[7] = &ready;
        let mut rows = live[..live.len() - 30].to_vec();
        rows.splice(7..7, [selection_prompt, selected_filter]);
        let boundary = rows.len();
        let attempt = boundary - 3;
        let exit = boundary - 2;
        let success = rows[exit];
        let failure = success.replace(r#""code":0"#, r#""code":1"#);
        rows[attempt] = interrupted;
        rows[exit] = &failure;
        // The replacement gets exactly the same inputs and commits both.
        rows.extend([marker, next_prompt, selected_filter]);
        rows.extend_from_slice(&live[7..live.len() - 1]);
        rows.push(r#"{"schema":1,"event":"kernel.ny_vessel.passed","level":"info","runs":7,"peer_tasks":2,"calls":40,"commits":33,"console_writes":10,"deliveries":6,"yields":2,"ny_failures":1,"patches":1,"issued_by":"ny","terminal":true,"denials":6,"revocations":1,"link_deliveries":1}"#);
        let args = ["live", "AB", "CD"];
        let verify = |text: &str| verify_write_failure_transcript(text, "AB", "CD", args);
        let text = rows.join("\r\n");
        verify(&text).unwrap();
        assert!(verify_pair_transcript(&text, args, args).is_err());
        assert!(verify_failover_transcript(&text, "AB", args).is_err());
        assert!(verify_write_failure_transcript(&text, "AB", "CE", args).is_err());
        assert!(verify_write_failure_transcript(&text, "AB", "CD", ["live", "AB", "CE"]).is_err());

        let mut committed = rows.clone();
        committed[attempt] = &second;
        assert!(verify(&committed.join("\n")).is_err());
        committed[exit] = success;
        committed.remove(boundary);
        let control = committed
            .join("\n")
            .replace(r#""commits":33"#, r#""commits":34"#)
            .replace(r#""console_writes":10"#, r#""console_writes":11"#);
        verify_pair_transcript(&control, args, args).unwrap();
        assert!(verify(&control).is_err());

        for (from, to) in [
            ("interrupted", "ok"),
            (r#""bytes":0,"input_hex""#, r#""bytes":2,"input_hex""#),
            (r#""input_hex":"4344""#, r#""input_hex":"4345""#),
            (r#""attempted_hex":"5051""#, r#""attempted_hex":"4e4f""#),
            (r#""code":1,"returned"#, r#""code":0,"returned"#),
            ("WriteFile", "ReadFile"),
            (r#""retired":true"#, r#""retired":false"#),
            (r#""calls":40"#, r#""calls":39"#),
            (r#""commits":33"#, r#""commits":34"#),
            (r#""console_writes":10"#, r#""console_writes":11"#),
            (r#""deliveries":6"#, r#""deliveries":5"#),
            (r#""denials":6"#, r#""denials":7"#),
        ] {
            let changed = text.replacen(from, to, 1);
            assert_ne!(changed, text);
            assert!(verify(&changed).is_err(), "accepted {to}");
        }
        for index in attempt - 1..=boundary + 1 {
            let mut changed = rows.clone();
            changed.remove(index);
            assert!(verify(&changed.join("\n")).is_err(), "missing {index}");
            let mut changed = rows.clone();
            changed.insert(index, rows[index]);
            assert!(verify(&changed.join("\n")).is_err(), "duplicate {index}");
            let mut changed = rows.clone();
            changed.swap(index, index + 1);
            assert!(verify(&changed.join("\n")).is_err(), "displaced {index}");
        }
    }

    #[test]
    fn short_write_requires_the_original_attempt_and_only_the_accepted_prefix() {
        let first = filter_write(2, 1, 0, 2);
        let second = filter_write(4, 2, 2, 4);
        let wait = r#"{"schema":1,"event":"kernel.ny_vessel.peer.waiting","level":"info","sequence":2,"delivery_sequence":1,"capacity":2,"output_hex":"4e4f"}"#;
        let short = r#"{"schema":1,"event":"kernel.ny_vessel.peer.write_short","level":"info","sequence":4,"status":"ok","bytes":1,"input_hex":"4344","attempted_hex":"5051","output_hex":"50","grant":37,"delivery_sequence":2}"#;
        let mut live = filter_fixture(&first, Some(&second));
        live.insert(12, wait);
        let ready = live[7].replace("6726", "8168");
        live[7] = &ready;
        let mut rows = live[..live.len() - 30].to_vec();
        rows.splice(7..7, [selection_prompt, selected_filter]);
        let attempt = rows.len() - 3;
        // The replacement receives both chunks again and writes them in full.
        rows.extend([next_prompt, selected_filter]);
        rows.extend_from_slice(&live[7..live.len() - 1]);
        rows.push(r#"{"schema":1,"event":"kernel.ny_vessel.passed","level":"info","runs":7,"peer_tasks":2,"calls":40,"commits":34,"console_writes":11,"deliveries":6,"yields":2,"ny_failures":1,"patches":1,"issued_by":"ny","terminal":true,"denials":6,"revocations":1,"link_deliveries":1}"#);
        let args = ["live", "AB", "CD"];
        let verify = |text: &str| verify_short_write_transcript(text, "AB", "CD", "1", None, args);
        let control = rows.join("\n");
        verify_pair_transcript(&control, args, args).unwrap();
        assert!(verify(&control).is_err());

        rows[attempt] = short;
        let text = rows.join("\r\n");
        verify(&text).unwrap();
        assert!(verify_pair_transcript(&text, args, args).is_err());
        assert!(verify_failover_transcript(&text, "AB", args).is_err());
        assert!(verify_write_failure_transcript(&text, "AB", "CD", args).is_err());
        assert!(verify_short_write_transcript(&text, "AB", "CE", "1", None, args).is_err());
        assert!(
            verify_short_write_transcript(&text, "AB", "CD", "1", None, ["live", "AB", "CE"])
                .is_err()
        );

        for (from, to) in [
            (r#""status":"ok""#, r#""status":"interrupted""#),
            (r#""bytes":1"#, r#""bytes":0"#),
            (r#""bytes":1"#, r#""bytes":2"#),
            (r#""input_hex":"4344""#, r#""input_hex":"4345""#),
            (r#""attempted_hex":"5051""#, r#""attempted_hex":"5052""#),
            (r#""output_hex":"50""#, r#""output_hex":"51""#),
            (r#""output_hex":"50""#, r#""output_hex":"5051""#),
            (r#""grant":37"#, r#""grant":36"#),
            (r#""delivery_sequence":2"#, r#""delivery_sequence":1"#),
        ] {
            let changed = short.replace(from, to);
            assert_ne!(changed, short);
            assert!(
                verify(&text.replace(short, &changed)).is_err(),
                "accepted {to}"
            );
        }
        for (from, to) in [
            (r#""code":0,"returned"#, r#""code":1,"returned"#),
            (r#""commits":34"#, r#""commits":33"#),
            (r#""console_writes":11"#, r#""console_writes":10"#),
            (r#""region_wiped":true"#, r#""region_wiped":false"#),
            (second.as_str(), short),
        ] {
            let changed = text.replacen(from, to, 1);
            assert_ne!(changed, text);
            assert!(verify(&changed).is_err(), "accepted {to}");
        }
        for index in attempt - 1..=attempt + 3 {
            let mut changed = rows.clone();
            changed.remove(index);
            assert!(verify(&changed.join("\n")).is_err(), "missing {index}");
            let mut changed = rows.clone();
            changed.insert(index, rows[index]);
            assert!(verify(&changed.join("\n")).is_err(), "duplicate {index}");
            let mut changed = rows.clone();
            changed.swap(index, index + 1);
            assert!(verify(&changed.join("\n")).is_err(), "displaced {index}");
        }

        // At full delivery capacity every proper prefix must round-trip,
        // including two-digit counts. A second valid count must not match.
        let long = text
            .replacen(&first, &filter_write(2, 1, 0, 16), 1)
            .replacen(
                r#""capacity":2,"output_hex":"4e4f""#,
                r#""capacity":16,"output_hex":"4e4f505152535455565758595a414243""#,
                1,
            );
        let attempted = "4445464748494a4b4c4d313233343536";
        for count in 1..16 {
            let output = &attempted[..2 * count];
            let record = format!(
                r#"{{"schema":1,"event":"kernel.ny_vessel.peer.write_short","level":"info","sequence":4,"status":"ok","bytes":{count},"input_hex":"5152535455565758595a313233343536","attempted_hex":"{attempted}","output_hex":"{output}","grant":37,"delivery_sequence":2}}"#
            );
            let text = long.replace(short, &record);
            let check = |n: usize| {
                verify_short_write_transcript(
                    &text,
                    "ABCDEFGHIJKLMNOP",
                    "QRSTUVWXYZ123456",
                    &n.to_string(),
                    None,
                    args,
                )
            };
            check(count).unwrap();
            assert!(check(count % 15 + 1).is_err());
        }
    }

    #[test]
    fn short_continue_checks_the_wait_the_new_input_and_a_fresh_replacement() {
        let first = filter_write(2, 1, 0, 3);
        let second = filter_write(4, 2, 3, 6);
        let third = filter_write(6, 3, 6, 7);
        let wait = r#"{"schema":1,"event":"kernel.ny_vessel.peer.waiting","level":"info","sequence":2,"delivery_sequence":1,"capacity":3,"output_hex":"4e4f50"}"#;
        let again = r#"{"schema":1,"event":"kernel.ny_vessel.peer.waiting","level":"info","sequence":4,"delivery_sequence":2,"capacity":2,"output_hex":"5152"}"#;
        let short = r#"{"schema":1,"event":"kernel.ny_vessel.peer.write_short","level":"info","sequence":4,"status":"ok","bytes":2,"input_hex":"444546","attempted_hex":"515253","output_hex":"5152","grant":37,"delivery_sequence":2}"#;
        let mut live = filter_fixture(&first, Some(&second));
        let ready = live[7].replace("6726", "8168");
        live[7] = &ready;
        live.insert(12, wait);
        let mut rows = live[..live.len() - 30].to_vec();
        rows.splice(7..7, [selection_prompt, selected_filter]);
        let prompt = rows.iter().position(|row| *row == wait).unwrap() + 1;
        rows.insert(prompt, again);
        let attempt = rows.len() - 3;
        rows[attempt] = short;
        rows.insert(attempt + 1, &third);
        rows[attempt + 2] = r#"{"schema":1,"event":"kernel.ny_vessel.exited","level":"info","sequence":7,"status":"ok","run":"peering","code":0,"returned_from_ny":false}"#;

        // A second copy of the program must still accept all three bytes.
        rows.extend([next_prompt, selected_filter]);
        rows.extend_from_slice(&live[7..live.len() - 1]);
        rows.push(r#"{"schema":1,"event":"kernel.ny_vessel.passed","level":"info","runs":7,"peer_tasks":2,"calls":42,"commits":36,"console_writes":12,"deliveries":7,"yields":2,"ny_failures":1,"patches":1,"issued_by":"ny","terminal":true,"denials":6,"revocations":1,"link_deliveries":1}"#);
        let args = ["live", "ABC", "DEF"];
        let check = |text: &str, next: Option<&str>| {
            verify_short_write_transcript(text, "ABC", "DEF", "2", next, args)
        };
        let verify = |text: &str| check(text, Some("G"));
        let text = rows.join("\r\n");
        verify(&text).unwrap();
        check(&text.replace(&third, &filter_write(6, 3, 6, 8)), Some("GH")).unwrap();
        assert!(check(&text, None).is_err());
        assert!(check(&text, Some("F")).is_err());
        assert!(verify_pair_transcript(&text, args, args).is_err());
        for next in ["", "GHI", "\n", "\u{7f}", "é"] {
            assert!(check(&text, Some(next)).unwrap_err().contains("NEXT"));
        }

        for (from, to) in [
            (r#""capacity":2"#, r#""capacity":3"#),
            (r#""capacity":2"#, r#""capacity":1"#),
            (r#""output_hex":"5152""#, r#""output_hex":"515253""#),
            (r#""attempted_hex":"515253""#, r#""attempted_hex":"515254""#),
            (r#""input_hex":"47""#, r#""input_hex":"46""#),
            (r#""output_hex":"54""#, r#""output_hex":"53""#),
            (r#""delivery_sequence":3"#, r#""delivery_sequence":2"#),
            (
                r#""sequence":7,"status":"ok","run":"peering""#,
                r#""sequence":5,"status":"ok","run":"peering""#,
            ),
            (r#""calls":42"#, r#""calls":40"#),
            (r#""commits":36"#, r#""commits":34"#),
            (r#""console_writes":12"#, r#""console_writes":11"#),
            (r#""deliveries":7"#, r#""deliveries":6"#),
            (second.as_str(), short),
        ] {
            let changed = text.replacen(from, to, 1);
            assert_ne!(changed, text);
            assert!(verify(&changed).is_err(), "accepted {to}");
        }
        for index in [
            prompt - 1,
            prompt,
            attempt,
            attempt + 1,
            attempt + 2,
            attempt + 3,
        ] {
            let mut changed = rows.clone();
            changed.remove(index);
            assert!(verify(&changed.join("\n")).is_err(), "missing {index}");
            let mut changed = rows.clone();
            changed.insert(index, rows[index]);
            assert!(verify(&changed.join("\n")).is_err(), "duplicate {index}");
            let mut changed = rows.clone();
            changed.swap(index, index + 1);
            assert!(verify(&changed.join("\n")).is_err(), "displaced {index}");
        }
    }

    #[test]
    fn short_write_requires_a_canonical_count_inside_the_reply() {
        let check = |first, reply, count| {
            verify_short_write_transcript("", first, reply, count, None, ["getkey", "Z", ""])
                .unwrap_err()
        };
        for count in [
            "",
            "0",
            "2",
            "3",
            "01",
            "1 ",
            " 1",
            "+1",
            "-1",
            "1.0",
            "0x1",
            "18446744073709551616",
        ] {
            assert!(check("AB", "CD", count).contains("COUNT"), "{count:?}");
        }
        for (first, reply) in [
            ("", "AB"),
            ("A", "AB"),
            ("AB", ""),
            ("AB", "C"),
            ("AB", "CDE"),
            ("AB", "é"),
            ("AB", "C\n"),
            ("0123456789ABCDEFG", "CD"),
        ] {
            assert!(
                check(first, reply, "1").contains("printable ASCII"),
                "{first:?} {reply:?}"
            );
        }
    }

    #[test]
    fn write_failure_requires_one_printable_reply_within_live_capacity() {
        for (first, reply) in [
            ("", "A"),
            ("AB", ""),
            ("AB", "CDE"),
            ("AB", "é"),
            ("AB", "\n"),
            ("0123456789ABCDEFG", "A"),
        ] {
            let error =
                verify_write_failure_transcript("", first, reply, ["getkey", "Z", ""]).unwrap_err();
            assert!(
                error.contains("printable ASCII"),
                "{first:?} {reply:?}: {error}"
            );
        }
    }

    #[test]
    fn pair_requires_one_boot_and_two_independently_released_launches() {
        let mut key = serial_fixture();
        key.splice(
            8..8,
            [accepted_stream, prepared_stream, section_permissions],
        );
        let first = filter_write(2, 1, 0, 2);
        let second = filter_write(4, 2, 2, 3);
        let mut live = filter_fixture(&first, Some(&second));
        live.insert(12, r#"{"schema":1,"event":"kernel.ny_vessel.peer.waiting","level":"info","sequence":2,"delivery_sequence":1,"capacity":2,"output_hex":"4e4f"}"#);
        let key_args = ["getkey", "A", ""];
        let live_args = ["live", "AB", "C"];
        for (a, b, first_args, second_args) in [
            (
                (&key, selected_key),
                (&live, selected_filter),
                key_args,
                live_args,
            ),
            (
                (&live, selected_filter),
                (&key, selected_key),
                live_args,
                key_args,
            ),
        ] {
            let mut records = key[..7].to_vec();
            records.extend([selection_prompt, a.1]);
            // The final 30 shared events belong only to the last launch.
            records.extend_from_slice(&a.0[7..a.0.len() - 30]);
            let boundary = records.len();
            records.extend([next_prompt, b.1]);
            records.extend_from_slice(&b.0[7..b.0.len() - 1]);
            records.push(r#"{"schema":1,"event":"kernel.ny_vessel.passed","level":"info","runs":7,"peer_tasks":2,"calls":38,"commits":32,"console_writes":10,"deliveries":5,"yields":2,"ny_failures":1,"patches":1,"issued_by":"ny","terminal":true,"denials":6,"revocations":1,"link_deliveries":1}"#);
            let verify = |text: &str| verify_pair_transcript(text, first_args, second_args);
            let transcript = records.join("\r\n");
            verify(&transcript).unwrap();
            assert!(verify_pair_transcript(&transcript, second_args, first_args).is_err());
            assert!(verify_sectioned_peer_transcript(&transcript, 65, 97, true).is_err());
            for (from, to) in [
                ("NYN1", "NYS1"),
                (r#""launch":2"#, r#""launch":3"#),
                (r#""grant":37"#, r#""grant":45"#),
                (r#""output_byte":65"#, r#""output_byte":97"#),
                (r#""code":97"#, r#""code":65"#),
                (r#""output_hex":"50""#, r#""output_hex":"51""#),
                (
                    r#""initial_free_frames":65111"#,
                    r#""initial_free_frames":65110"#,
                ),
                (r#""channel_retired":true"#, r#""channel_retired":false"#),
                (r#""source_released":true"#, r#""source_released":false"#),
                (r#""calls":38"#, r#""calls":37"#),
                (r#""peer_tasks":2"#, r#""peer_tasks":1"#),
                (r#""terminal":true"#, r#""terminal":false"#),
            ] {
                let changed = transcript.replacen(from, to, 1);
                assert_ne!(changed, transcript);
                assert!(verify(&changed).is_err(), "accepted {to}");
            }
            for i in 0..records.len() {
                let mut changed = records.clone();
                changed.remove(i);
                assert!(verify(&changed.join("\n")).is_err(), "missing {i}");
                let mut changed = records.clone();
                changed.insert(i, records[i]);
                assert!(verify(&changed.join("\n")).is_err(), "duplicate {i}");
            }
            for i in boundary - 2..=boundary + 2 {
                let mut changed = records.clone();
                changed.swap(i, i + 1);
                assert!(verify(&changed.join("\n")).is_err(), "reordered {i}");
            }
            let mut rebooted = records.clone();
            rebooted.splice(boundary..boundary, key[..7].iter().copied());
            assert!(verify(&rebooted.join("\n")).is_err());
            assert!(verify(&format!("{transcript}\n{next_prompt}")).is_err());
        }
    }

    #[test]
    fn pair_checks_each_input_mode_before_parsing() {
        let key = ["getkey", "A", ""];
        for bad in [
            ["unknown", "A", ""],
            ["getkey", "AB", ""],
            ["getkey", "A", "B"],
            ["rot13", "A", "B"],
            ["rot13", "é", ""],
            ["live", "A", "BC"],
            ["live", "A", "\n"],
        ] {
            for (first, second) in [(bad, key), (key, bad)] {
                let error = verify_pair_transcript("", first, second).unwrap_err();
                assert!(!error.contains("missing Ny vessel record"), "{bad:?}");
            }
        }
    }

    #[test]
    fn filter_peer_requires_each_delivery_in_order_and_accounts_for_its_rites() {
        let input = "ABCDEFGHIJKLMNOPQRSTUVWXYZ123456";
        let output = "NOPQRSTUVWXYZABCDEFGHIJKLM123456";
        let image = [accepted_filter, prepared_filter, section_permissions];
        for len in [1, 16, 17, 31, 32] {
            let first = filter_write(2, 1, 0, len.min(16));
            let second = (len > 16).then(|| filter_write(4, 2, 16, len));
            let records = filter_fixture(&first, second.as_deref());
            let input = &input[..len];
            let output = &output[..len];
            let verify = |lines: &[&str]| {
                verify_filter_peer_transcript(&lines.join("\n"), input, output, false)
            };
            verify(&records).unwrap();
            if len == 17 {
                let mut changed = records.clone();
                changed.swap(18, 19);
                assert!(verify(&changed).is_err());
                changed[18] = &first;
                assert!(verify(&changed).is_err());
                changed.remove(19);
                assert!(verify(&changed).is_err());
                // Identical concatenated strings, but the delivery boundary moved.
                let short = filter_write(2, 1, 0, 15);
                let long = filter_write(4, 2, 15, 17);
                changed = records.clone();
                changed[18] = &short;
                changed[19] = &long;
                assert!(verify(&changed).is_err());
                reject_field_mutations(
                    records,
                    expected_peer::buffered_filter(input, output),
                    &image,
                );
            }
        }
    }

    fn stream_fixture(count: usize) -> (String, String) {
        let mut records: Vec<_> = fixture().into_iter().map(str::to_owned).collect();
        records[7] = records[7].replace("6726", "8168");
        let mut inputs = String::new();
        let mut writes = Vec::new();
        let mut bytes = 0;
        for delivery in 1..=count {
            let (text, input, output) = match delivery {
                1 => (
                    "ABCDEFGHIJKLMNOP",
                    "4142434445464748494a4b4c4d4e4f50",
                    "4e4f505152535455565758595a414243",
                ),
                2 => ("zM ", "7a4d20", "6d5a20"),
                _ => ("t", "74", "67"),
            };
            let capacity = text.len();
            bytes += capacity;
            inputs.push_str(text);
            inputs.push('\n');
            writes.push(format!(
                r#"{{"schema":1,"event":"kernel.ny_vessel.peer.stream","level":"info","sequence":{},"delivery_sequence":{delivery},"capacity":{capacity},"input_hex":"{input}","output_hex":"{output}","grant":37}}"#,
                delivery * 2
            ));
        }
        records[15] = format!(
            r#"{{"schema":1,"event":"kernel.ny_vessel.peer.stream_closed","level":"info","sequence":{},"status":"ok","bytes":{bytes},"deliveries":{count},"grant":37}}"#,
            2 * count
        );
        records[16] = format!(
            r#"{{"schema":1,"event":"kernel.ny_vessel.exited","level":"info","sequence":{},"status":"ok","run":"peering","code":0,"returned_from_ny":false}}"#,
            2 * count + 1
        );
        records[47] = format!(
            r#"{{"schema":1,"event":"kernel.ny_vessel.passed","level":"info","runs":6,"peer_tasks":1,"calls":{},"commits":{},"console_writes":{},"deliveries":{},"yields":1,"ny_failures":1,"patches":1,"issued_by":"ny","terminal":true,"denials":6,"revocations":1,"link_deliveries":1}}"#,
            25 + 2 * count,
            19 + 2 * count,
            4 + count,
            1 + count
        );
        records.splice(9..9, writes);
        records.splice(
            8..8,
            [accepted_filter, prepared_filter, section_permissions].map(str::to_owned),
        );
        records.splice(7..7, [selection_prompt, selected_filter].map(str::to_owned));
        (records.join("\r\n"), inputs)
    }

    #[test]
    fn stream_counts_each_commit_through_eof_without_a_byte_sized_counter() {
        for count in [1, 2, 3, 4, 255, 256, 257] {
            let (log, inputs) = stream_fixture(count);
            verify_stream_transcript(&log, &inputs).unwrap();
            assert!(verify_stream_transcript(&log, &format!("{inputs}t\n")).is_err());
            assert!(verify_stream_transcript(&log, &inputs.replace('A', "Z")).is_err());
            assert!(verify_stream_transcript(&log, &inputs[..inputs.len() - 1]).is_err());
        }
    }

    fn stream_opening(stream: &str) -> Vec<&str> {
        let mut rows: Vec<_> = stream.lines().collect();
        // Keep the first speaking run through its release. The five
        // native runs and the terminal record follow the second peer.
        rows.truncate(rows.len() - expected_events[18..].len());
        rows.insert(5, network_device_smoke::absent_device);
        rows
    }

    #[test]
    fn stream_relaunch_checks_both_retirements_and_resets_the_read_capacity() {
        // The first process ended with a one-byte read limit after its
        // 257th write. The next process can read a full chunk immediately.
        let (stream, inputs) = stream_fixture(257);
        let opening = stream_opening(&stream);
        let ready = opening[10];
        let mut key = serial_fixture();
        key.splice(
            8..8,
            [accepted_stream, prepared_stream, section_permissions],
        );
        let first = filter_write(2, 1, 0, 16);
        let second = filter_write(4, 2, 16, 32);
        let buffered = filter_fixture(&first, None);
        let mut live = filter_fixture(&first, Some(&second));
        live.insert(12, r#"{"schema":1,"event":"kernel.ny_vessel.peer.waiting","level":"info","sequence":2,"delivery_sequence":1,"capacity":16,"output_hex":"4e4f505152535455565758595a414243"}"#);
        for (replacement, profile, args) in [
            (&key, selected_key, ["getkey", "A", ""]),
            (
                &buffered,
                selected_filter,
                ["rot13", "ABCDEFGHIJKLMNOP", ""],
            ),
            (
                &live,
                selected_filter,
                ["live", "ABCDEFGHIJKLMNOP", "QRSTUVWXYZ123456"],
            ),
        ] {
            let mut rows = opening.clone();
            let handoff = rows.len();
            rows.extend([next_prompt, profile, ready]);
            rows.extend_from_slice(&replacement[8..replacement.len() - 1]);
            rows.push(if args[2].is_empty() {
                r#"{"schema":1,"event":"kernel.ny_vessel.passed","level":"info","runs":7,"peer_tasks":2,"calls":548,"commits":542,"console_writes":265,"deliveries":260,"yields":2,"ny_failures":1,"patches":1,"issued_by":"ny","terminal":true,"denials":6,"revocations":1,"link_deliveries":1}"#
            } else {
                r#"{"schema":1,"event":"kernel.ny_vessel.passed","level":"info","runs":7,"peer_tasks":2,"calls":550,"commits":544,"console_writes":266,"deliveries":261,"yields":2,"ny_failures":1,"patches":1,"issued_by":"ny","terminal":true,"denials":6,"revocations":1,"link_deliveries":1}"#
            });
            let text = rows.join("\r\n") + "\r\n";
            let verify = |text: &str| verify_stream_relaunch_transcript(text, &inputs, args);
            verify(&text).unwrap();
            let mut missing_probe = rows.clone();
            missing_probe.remove(5);
            assert!(verify(&(missing_probe.join("\n") + "\n")).is_err());
            assert!(verify(text.trim_end()).is_err());
            assert!(verify(&stream).is_err());
            assert!(verify_stream_transcript(&text, &inputs).is_err());
            let missing_last = inputs.strip_suffix("t\n").unwrap();
            assert!(verify_stream_relaunch_transcript(&text, missing_last, args).is_err());
            assert!(
                verify_stream_relaunch_transcript(&text, &inputs, ["getkey", "Z", ""]).is_err()
            );
            for i in handoff - 3..=handoff + 2 {
                let mut changed = rows.clone();
                changed.remove(i);
                assert!(verify(&(changed.join("\n") + "\n")).is_err(), "missing {i}");
                let mut changed = rows.clone();
                changed.swap(i, i + 1);
                assert!(
                    verify(&(changed.join("\n") + "\n")).is_err(),
                    "reordered {i}"
                );
            }
            let opening = opening.join("\n");
            let tail = rows[handoff..].join("\n") + "\n";
            for (from, to) in [
                ("NYN1", "NYT1"),
                ("8168", "6726"),
                (r#""delivery_sequence":1}"#, r#""delivery_sequence":258}"#),
                (r#""channel_retired":true"#, r#""channel_retired":false"#),
                (r#""peer_tasks":2"#, r#""peer_tasks":1"#),
                (r#""deliveries":26"#, r#""deliveries":16"#),
            ] {
                let changed = tail.replacen(from, to, 1);
                assert_ne!(tail, changed);
                assert!(
                    verify(&format!("{opening}\n{changed}")).is_err(),
                    "accepted {to}"
                );
            }
            if args[0] == "live" {
                let inherited = tail.replace(r#""capacity":16"#, r#""capacity":1"#);
                assert!(verify(&format!("{opening}\n{inherited}")).is_err());
            }
        }
    }

    fn stream_pair_fixture(first_writes: usize, second_writes: usize) -> (String, String, String) {
        let (first, first_inputs) = stream_fixture(first_writes);
        let (second, second_inputs) = stream_fixture(second_writes);
        let mut rows = stream_opening(&first);
        rows.push(next_prompt);
        // Replace the second boot and initial prompt, keeping the complete
        // second selection, image transfer, writes, close and retirement.
        rows.extend(second.lines().skip(8));
        let writes = first_writes + second_writes;
        let terminal = format!(
            r#"{{"schema":1,"event":"kernel.ny_vessel.passed","level":"info","runs":7,"peer_tasks":2,"calls":{},"commits":{},"console_writes":{},"deliveries":{},"yields":2,"ny_failures":1,"patches":1,"issued_by":"ny","terminal":true,"denials":6,"revocations":1,"link_deliveries":1}}"#,
            32 + 2 * writes,
            26 + 2 * writes,
            7 + writes,
            2 + writes,
        );
        *rows.last_mut().unwrap() = &terminal;
        (rows.join("\r\n") + "\r\n", first_inputs, second_inputs)
    }

    #[test]
    fn stream_pair_checks_each_history_from_a_fresh_first_read() {
        for (a, b) in [(1, 1), (1, 4), (3, 1), (257, 258)] {
            let (log, first, second) = stream_pair_fixture(a, b);
            let verify = |left: &str, right: &str| verify_stream_pair_transcript(&log, left, right);
            verify(&first, &second).unwrap();
            if a != b {
                assert!(verify(&second, &first).is_err());
            }
            for invalid in ["", "A", "A\n\n", "A\nAB\n", "A\r\n"] {
                assert!(
                    verify(invalid, &second)
                        .unwrap_err()
                        .starts_with("first stream")
                );
                assert!(
                    verify(&first, invalid)
                        .unwrap_err()
                        .starts_with("second stream")
                );
            }
            assert!(verify(&first.replace('A', "Z"), &second).is_err());
            assert!(verify(&first, &second.replace('B', "Z")).is_err());
            assert!(
                verify_stream_relaunch_transcript(&log, &first, ["live", "ABCDEFGHIJKLMNOP", ""])
                    .is_err()
            );
        }
    }

    #[test]
    fn stream_pair_requires_separate_closes_and_one_combined_terminal_record() {
        let (log, first, second) = stream_pair_fixture(3, 4);
        let verify = |text: &str| verify_stream_pair_transcript(text, &first, &second);
        verify(&log).unwrap();
        verify(&log.replace("\r\n", "\n")).unwrap();
        assert!(verify(log.trim_end()).is_err());
        let probe = format!("{}\r\n", network_device_smoke::absent_device);
        assert!(verify(&log.replace(&probe, "")).is_err());
        assert!(verify(&log.replacen("\r\n", "\n", 1)).is_err());
        let (opening, tail) = log.split_once(next_prompt).unwrap();
        for (from, to) in [
            (accepted_filter, accepted_stream),
            ("8168", "6726"),
            (r#""delivery_sequence":1"#, r#""delivery_sequence":4"#),
            (r#""capacity":16"#, r#""capacity":1"#),
            (
                r#""bytes":21,"deliveries":4"#,
                r#""bytes":41,"deliveries":7"#,
            ),
            (r#""channel_retired":true"#, r#""channel_retired":false"#),
            (r#""calls":46"#, r#""calls":40"#),
            (r#""commits":40"#, r#""commits":34"#),
            (r#""console_writes":14"#, r#""console_writes":11"#),
            (r#""deliveries":9"#, r#""deliveries":6"#),
        ] {
            let changed = tail.replacen(from, to, 1);
            assert_ne!(changed, tail);
            assert!(
                verify(&format!("{opening}{next_prompt}{changed}")).is_err(),
                "accepted {to}"
            );
        }
        let rows: Vec<_> = log.lines().collect();
        for (index, row) in rows.iter().enumerate() {
            if row.contains("peer.stream_closed") || *row == next_prompt || *row == prepared_filter
            {
                let mut changed = rows.clone();
                changed.remove(index);
                assert!(verify(&(changed.join("\n") + "\n")).is_err());
                let mut changed = rows.clone();
                changed.insert(index, row);
                assert!(verify(&(changed.join("\n") + "\n")).is_err());
            }
        }
    }

    #[test]
    fn stream_requires_each_prompt_and_the_exact_terminal_accounting() {
        let (log, inputs) = stream_fixture(3);
        let reject = |changed: &str| {
            assert_ne!(changed, log);
            assert!(verify_stream_transcript(changed, &inputs).is_err());
        };
        for (before, after) in [
            (r#""capacity":3"#, r#""capacity":16"#),
            (r#""input_hex":"7a4d20""#, r#""input_hex":"7a4d21""#),
            (r#""output_hex":"6d5a20""#, r#""output_hex":"6d5a21""#),
            (r#""delivery_sequence":2"#, r#""delivery_sequence":1"#),
            (
                r#""sequence":4,"delivery_sequence":2"#,
                r#""sequence":3,"delivery_sequence":2"#,
            ),
            (r#""bytes":20"#, r#""bytes":1"#),
            (r#""deliveries":3"#, r#""deliveries":2"#),
            (r#""sequence":7"#, r#""sequence":5"#),
            (r#""code":0"#, r#""code":1"#),
            (r#""calls":31"#, r#""calls":29"#),
            (r#""commits":25"#, r#""commits":23"#),
            (r#""console_writes":7"#, r#""console_writes":6"#),
            (r#""deliveries":4"#, r#""deliveries":3"#),
            (r#""region_wiped":true"#, r#""region_wiped":false"#),
            ("peer.stream_closed", "peer.committed"),
            ("peer.stream", "peer.waiting"),
            ("8168", "6726"),
        ] {
            reject(&log.replacen(before, after, 1));
        }
        let records: Vec<_> = log.lines().collect();
        for (index, record) in records.iter().enumerate() {
            if record.contains("peer.stream") {
                let mut changed = records.clone();
                changed.swap(index, index + 1);
                reject(&changed.join("\r\n"));
                let mut changed = records.clone();
                changed.insert(index, record);
                reject(&changed.join("\r\n"));
                changed.drain(index..index + 2);
                reject(&changed.join("\r\n"));
                reject(&format!("{log}\r\n{record}"));
            }
        }
        reject(&format!("{log}\r\npartial"));
        assert!(verify_live_filter_peer_transcript(&log, "A", "", "N", true).is_err());
    }

    #[test]
    fn stream_input_must_be_nonempty_lf_terminated_and_never_grow() {
        for bad in [
            "",
            "\n",
            "A",
            "A\nB",
            "A\n\n",
            "A\n\nB\n",
            "A\r\n",
            "a\x00\n",
            "x\t\n",
            "é\n",
            "A\nAB\n",
            "ABCD\nAB\nABC\n",
            "0123456789abcdefg\n",
        ] {
            let error = verify_stream_transcript("", bad).unwrap_err();
            assert!(error.contains("stream input"), "{bad:?}: {error}");
        }
    }

    #[test]
    fn live_filter_checks_the_first_output_before_the_second_delivery_or_eof() {
        let input = "ABCDEFGHIJKLMNOPQRSTUVWXYZ123456";
        let output = "NOPQRSTUVWXYZABCDEFGHIJKLM123456";
        for (capacity, extra) in [(1, 0), (1, 1), (5, 2), (7, 7), (16, 0), (16, 16)] {
            let len = capacity + extra;
            let input = &input[..len];
            let (first, second) = input.split_at(capacity);
            let output = &output[..len];
            let first_write = filter_write(2, 1, 0, capacity);
            let second_write = (extra > 0).then(|| filter_write(4, 2, capacity, len));
            let mut records = filter_fixture(&first_write, second_write.as_deref());
            let verify = |lines: &[&str]| {
                verify_live_filter_peer_transcript(
                    &lines.join("\r\n"),
                    first,
                    second,
                    output,
                    false,
                )
            };
            assert!(verify(&records).is_err());
            let hex = &"4e4f505152535455565758595a414243"[..2 * capacity];
            let waiting = format!(
                r#"{{"schema":1,"event":"kernel.ny_vessel.peer.waiting","level":"info","sequence":2,"delivery_sequence":1,"capacity":{capacity},"output_hex":"{hex}"}}"#
            );
            records.insert(12, &waiting);
            verify(&records).unwrap();
            assert!(
                verify_filter_peer_transcript(&records.join("\n"), input, output, false).is_err()
            );

            if capacity == 5 {
                for index in [11, 13, 19] {
                    let mut changed = records.clone();
                    changed.swap(12, index);
                    assert!(verify(&changed).is_err());
                }
                let mut changed = records.clone();
                changed.insert(12, &waiting);
                assert!(verify(&changed).is_err());
                for bad in [waiting.replace("4e", "4E"), waiting.replace('{', "{ ")] {
                    let mut changed = records.clone();
                    changed[12] = &bad;
                    assert!(verify(&changed).is_err());
                }
                // Even two individually plausible writes cannot move the boundary.
                let short = filter_write(2, 1, 0, 4);
                let long = filter_write(4, 2, 4, len);
                let mut changed = records.clone();
                changed[19] = &short;
                changed[20] = &long;
                assert!(verify(&changed).is_err());
                reject_field_mutations(
                    records,
                    expected_peer::filter {
                        chunks: [first, second, ""],
                        output,
                        live: true,
                    },
                    &[accepted_filter, prepared_filter, section_permissions],
                );
            }
        }
    }

    #[test]
    fn live_filter_rejects_invalid_text_and_a_reply_larger_than_the_first_write() {
        for (field, first, second, output) in [
            ("FIRST", "", "a", "n"),
            ("FIRST", "12345678901234567", "", "12345678901234567"),
            ("FIRST", "\n", "", "a"),
            ("SECOND", "a", "bc", "nop"),
            ("SECOND", "ab", "é", "nopq"),
            ("OUTPUT", "a", "", "\x7f"),
            ("filter output length", "ab", "c", "no"),
        ] {
            let error =
                verify_live_filter_peer_transcript("", first, second, output, false).unwrap_err();
            assert!(error.starts_with(field), "{error}");
        }
    }

    #[test]
    fn filter_peer_checks_text_arguments_before_reading_evidence() {
        for bad in [
            "",
            "123456789012345678901234567890123",
            "\n",
            "\x7f",
            "é",
            "1234567890123456\n",
        ] {
            for (field, input, output) in [("INPUT", bad, "a"), ("OUTPUT", "b", bad)] {
                let error = verify_filter_peer_transcript("", input, output, false).unwrap_err();
                assert!(error.starts_with(field), "{error}");
            }
        }
        let error = verify_filter_peer_transcript("", "ok", "a", false).unwrap_err();
        assert!(error.contains("length"), "{error}");
    }

    #[test]
    fn rejects_missing_changed_duplicate_and_unexpected_vessel_fields() {
        reject_field_mutations(fixture(), expected_peer::native, &[]);
    }

    fn reject_field_mutations(
        records: Vec<&str>,
        expected: expected_peer<'_>,
        image_records: &[&str],
    ) {
        for (index, line) in records.iter().enumerate().skip(7) {
            let reject = |changed: String| {
                let mut lines = records.clone();
                lines[index] = &changed;
                assert!(
                    verify_records(&lines.join("\n"), expected, image_records, false).is_err(),
                    "accepted {index} {changed}"
                );
            };
            // Every field in this literal fixture is a comma-free scalar.
            // Mutate the wire text so duplicate keys also exercise the parser.
            let body = &line[1..line.len() - 1];
            reject(format!(r#"{{{body},"unexpected":0}}"#));
            let fields: Vec<_> = body.split(',').collect();
            for (position, field) in fields.iter().enumerate() {
                let (name, value) = field.split_once(':').unwrap();
                let mut shorter = fields.clone();
                shorter.remove(position);
                reject(format!("{{{}}}", shorter.join(",")));
                reject(format!("{{{body},{field}}}"));
                let wrong = match value {
                    "true" => "false",
                    "false" => "true",
                    _ if value.starts_with('"') => r#""changed""#,
                    _ => "18446744073709551615",
                };
                for replacement in ["null", wrong] {
                    reject(line.replacen(field, &format!("{name}:{replacement}"), 1));
                }
            }
        }
    }
}
