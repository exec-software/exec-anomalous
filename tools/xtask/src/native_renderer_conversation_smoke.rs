//! Five-method v3 sessions. Only the verifier receives the Linux replies.
use super::*;
use anomalous_program_flow::validation_workspace;
use conversation_preferences_proof::fixtures::{self as inputs, outcome};
use desktop_preferences_proof as desktop_inputs;
use preferences::{files, firmware, wide};
use sidebar_preferences_proof as sidebar_inputs;

pub(crate) const feature: &str = "native_renderer_conversation_test";
pub(crate) const code_pages: u64 = 45;
pub(super) const edition_fwcfg: &str = "opt/anomalous-renderer-conversation";
pub(super) const state_fwcfg: &str = "opt/anomalous-conversation-state";
pub(super) const state_event: &str = "kernel.native_setup_bridge_test.conversation_state";
const fixture_variable: &str = "ANOMALOUS_NATIVE_RENDERER_CONVERSATION_FIXTURES";
const envelope: &[u8] = br#"{"channel":"conversations:load","args":[]}"#;

pub(super) const profile: task_profile = task_profile {
    image_bytes: inputs::package.bytes as u32,
    edition_bytes: inputs::edition.bytes as u32,
    reads: 14,
    edition_sha: inputs::edition.sha256,
    fuel: 4096,
    bootstrap: [66, 1090],
    ceiling: [1, 4097],
};

pub(crate) fn build() -> Result<built_image, String> {
    let image = build_image_with_context(&[feature], None)?;
    println!(
        "native renderer conversation image inspected: {}",
        image.path.display()
    );
    Ok(image)
}

fn conversation_request(bytes: &[u8], id: u64) -> Result<request, String> {
    ensure(
        bytes == envelope,
        "expected the canonical renderer conversations:load envelope",
    )?;
    request::try_new(id, wire::conversation_load)
        .map_err(|error| format!("construct conversation request: {error:?}"))
}

fn query_conversation<'a>(
    id: u64,
    snapshot: Option<&'a [u8]>,
    linux: &'a [u8],
    capture: &inputs::capture,
) -> Result<exchange<'a>, String> {
    let failure = match capture.outcome {
        outcome::returned => {
            ensure(
                !linux.is_empty() && linux.len() <= wire::maximum_extended_body_bytes,
                "invalid conversation success length",
            )?;
            None
        }
        outcome::malformed => Some(failure::malformed),
        outcome::invalid => Some(failure::unsupported_version),
        outcome::oversized => {
            ensure(
                linux.len() > wire::maximum_extended_body_bytes,
                "expected an oversized conversation response",
            )?;
            Some(failure::output)
        }
    };
    Ok(exchange {
        label: "conversation",
        outgoing: conversation_request(envelope, id)?.encode_v3(),
        id,
        method: wire::conversation_load,
        status: if failure.is_some() {
            status::service_failure
        } else {
            status::ok
        },
        body: if failure.is_some() { b"" } else { linux },
        snapshot,
        instructions: capture.steps as u32,
        failure,
    })
}

#[cfg(not(unix))]
pub(crate) fn smoke() -> Result<(), String> {
    Err("native renderer conversation smoke requires a host with Unix sockets".into())
}

#[cfg(unix)]
pub(crate) fn smoke() -> Result<(), String> {
    preference_proof::run_proof("conversation renderer", fixture_variable, prove)
}

#[cfg(unix)]
fn prove(directory: &Path) -> Result<(), String> {
    let fixtures = directory.join("conversation");
    let source = inputs::edition.read(&fixtures)?;
    let package =
        conversation_preferences_proof::prepare_program(&source, &mut validation_workspace::new())?;
    let sidebar_dir = directory.join("sidebar");
    let sidebar_source = sidebar_inputs::edition.read(&sidebar_dir)?;
    let sidebar_package =
        sidebar_inputs::prepare_program(&sidebar_source, &mut validation_workspace::new())?;
    let sidebar_saved = sidebar_inputs::saved_snapshot.read(&sidebar_dir)?;
    let sidebar_body = sidebar_inputs::saved_reply.read(&sidebar_dir)?;
    let desktop_source = desktop_inputs::edition.read(directory)?;
    let desktop_package =
        desktop_inputs::prepare_program(&desktop_source, &mut validation_workspace::new())?;
    let desktop_saved = desktop_inputs::saved_snapshot.read(directory)?;
    let desktop_body = desktop_inputs::saved_reply.read(directory)?;
    let appearance = preferences::fixture_directory()?;
    let appearance_body = preferences::stored.read(&appearance)?;
    let appearance_state = preferences::saved_snapshot.read(&appearance)?;
    let (setup_package, first) = native_setup_state_smoke::read_bridge_fixtures()?;

    build_and_inspect_normal_image()?;
    let image = build()?;
    let table_frames = bridge_table_frames(&image)?;
    let base = repository_root()?.join("build/native-renderer-conversation");
    let evidence = new_directory(&base, "conversation-proof")?;
    let sockets = socket_directory(new_directory(Path::new("/tmp"), "anomalous-conversation")?);
    let program = evidence.join(inputs::package.file);
    let setup_path = evidence.join("edition.re");
    let sidebar_program = evidence.join(sidebar_inputs::package.file);
    let sidebar_path = evidence.join("sidebar.snapshot");
    let desktop_program = evidence.join(desktop_inputs::package.file);
    let desktop_path = evidence.join("desktop.snapshot");
    let appearance_program = preferences::prepare_program(&appearance, &evidence)?;
    let appearance_path = evidence.join("appearance.snapshot");
    let boot = evidence.join("boot.img");
    let boot_hash = durable::sha256(&image.path)?;
    let boot_bytes = fs::read(&image.path).map_err(|e| e.to_string())?;
    let staged = [
        (&boot, &boot_bytes),
        (&program, &package),
        (&setup_path, &setup_package),
        (&sidebar_program, &sidebar_package),
        (&sidebar_path, &sidebar_saved),
        (&desktop_program, &desktop_package),
        (&desktop_path, &desktop_saved),
        (&appearance_path, &appearance_state),
    ];
    for (path, bytes) in staged {
        write_artifact(path, bytes)?;
    }
    write_artifact(
        &evidence.join("renderer-conversation.request.json"),
        envelope,
    )?;
    ensure(
        durable::sha256(&boot)? == boot_hash,
        "conversation boot copy changed",
    )?;
    let configured = firmware {
        program: &appearance_program,
        state: Some(&appearance_path),
        desktop: Some(files {
            program: &desktop_program,
            state: Some(&desktop_path),
        }),
        sidebar: Some(files {
            program: &sidebar_program,
            state: Some(&sidebar_path),
        }),
        conversation: None,
    };
    let other_methods = [
        sidebar::query_sidebar_for(
            reply_format::extended,
            102,
            Some(&sidebar_saved),
            &sidebar_body,
            21_537,
            None,
        )?,
        extended(desktop::query_desktop(
            103,
            Some(&desktop_saved),
            &desktop_body,
            49_181,
            None,
        )?)?,
        exchange {
            label: "appearance",
            outgoing: preferences::preference_request(preferences::envelope, 104)?.encode_v3(),
            id: 104,
            method: wire::appearance_get,
            status: status::ok,
            body: &appearance_body,
            snapshot: Some(&appearance_state),
            instructions: 323,
            failure: None,
        },
        exchange {
            label: "setup",
            outgoing: setup_request(setup_envelope, 105)?.encode_v3(),
            id: 105,
            method: wire::setup_get,
            status: status::ok,
            body: &first,
            snapshot: None,
            instructions: 1686,
            failure: None,
        },
    ];

    let mut ram = Vec::new();
    for memory in ["96M", "320M"] {
        let guest = bridge_boot {
            boot: &boot,
            package: &setup_path,
            evidence: &evidence,
            sockets: &sockets.0,
            table_frames,
            memory,
        };
        let baseline = run_cases(&guest, &fixtures, &program, configured, other_methods)?;
        controls(&guest, &program, configured, baseline)?;
        ram.push(baseline);
    }
    ensure(
        ram[0].total == memory_total_frames
            && ram[1].total == memory_total_frames
            && ram[1].free.checked_sub(ram[0].free) == Some(57344)
            && ram[0].unavailable.checked_sub(ram[1].unavailable) == Some(57344),
        "renderer conversation RAM receipts differ from the 224-MiB frame delta",
    )?;
    ensure(
        durable::sha256(&image.path)? == boot_hash,
        "conversation boot image changed",
    )?;
    for (path, input) in staged {
        ensure(
            durable::bounded_file(path, input.len())? == *input,
            format!("renderer input changed: {}", path.display()),
        )?;
    }
    println!(
        "native renderer conversations matched Linux bytes, checked refusals and recovery, and verified five-method v3 sessions at {}",
        evidence.display()
    );
    Ok(())
}

#[cfg(unix)]
fn run_cases(
    guest: &bridge_boot<'_>,
    directory: &Path,
    program: &Path,
    configured: firmware<'_>,
    other_methods: [exchange<'_>; 4],
) -> Result<boot_memory, String> {
    let open = extended(control(
        "open",
        100,
        wire::open_session,
        status::session_opened,
    )?)?;
    let close = extended(control(
        "close",
        107,
        wire::close_session,
        status::session_closed,
    )?)?;
    let mut baseline = None;
    for capture in &inputs::cases {
        let mut snapshot = capture
            .snapshot
            .as_ref()
            .map(|pin| pin.read(directory))
            .transpose()?;
        let linux = capture.response.read(directory)?;
        let full_reply = linux.len() == wire::maximum_extended_body_bytes;
        for label in std::iter::once(capture.name).chain(full_reply.then_some("padded")) {
            // Whitespace fills the transfer page without changing the pinned response.
            if label == "padded" {
                snapshot
                    .as_mut()
                    .ok_or("missing boundary input")?
                    .resize(4096, b' ');
            }
            let path = guest
                .evidence
                .join(format!("{label}-{}.snapshot", guest.memory));
            let state = snapshot.as_deref();
            if let Some(bytes) = state {
                write_artifact(&path, bytes)?;
            }
            let options = firmware {
                conversation: Some(files {
                    program,
                    state: state.map(|_| path.as_path()),
                }),
                ..configured
            };
            let query = |id| query_conversation(id, state, &linux, capture);
            let mut frames = vec![open, query(101)?];
            if matches!(
                label,
                "absent"
                    | "pair"
                    | "malformed"
                    | "unsupported"
                    | "boundary-2048"
                    | "boundary-2049"
                    | "padded"
            ) {
                // Neither a repeated ID nor a wrong version can consume the next
                // valid ID. All other scopes must survive a refused conversation.
                let control_frame = if label == "absent" {
                    exchange {
                        outgoing: conversation_request(envelope, 102)?.encode_v2(),
                        ..control("version", 1, wire::conversation_load, status::bad_request)?
                    }
                } else {
                    extended(control(
                        "stale",
                        101,
                        wire::conversation_load,
                        status::stale_request,
                    )?)?
                };
                frames.push(control_frame);
                frames.extend(other_methods);
                frames.push(query(106)?);
            } else if capture.outcome != outcome::returned {
                frames.push(other_methods[0]);
            }
            frames.push(close);
            let log = guest.run_configured(label, None, &frames, Some(options))?;
            let (_, current) = parse_transcript(&log, guest.table_frames)?;
            verify_session(
                &log,
                &frames,
                *baseline.get_or_insert(current),
                session_image::conversation,
            )?;
            if let Some(bytes) = state {
                ensure(
                    durable::bounded_file(&path, bytes.len())? == bytes,
                    "conversation snapshot changed",
                )?;
            }
        }
    }
    baseline.ok_or_else(|| "missing conversation sessions".into())
}

#[cfg(unix)]
fn controls(
    guest: &bridge_boot<'_>,
    program: &Path,
    configured: firmware<'_>,
    baseline: boot_memory,
) -> Result<(), String> {
    let open = control("open", 100, wire::open_session, status::session_opened)?;
    let close = control("close", 102, wire::close_session, status::session_closed)?;
    let unsupported = control(
        "unsupported",
        101,
        wire::conversation_load,
        status::unsupported,
    )?;
    let options = firmware {
        conversation: Some(files {
            program,
            state: None,
        }),
        ..configured
    };
    for (label, frames, firmware) in [
        ("legacy", [open, unsupported, close], options),
        (
            "wide",
            [wide(open)?, wide(unsupported)?, wide(close)?],
            options,
        ),
        (
            "no-edition",
            [extended(open)?, extended(unsupported)?, extended(close)?],
            configured,
        ),
    ] {
        let log = guest.run_configured(label, None, &frames, Some(firmware))?;
        verify_session(&log, &frames, baseline, session_image::conversation)?;
    }
    let request = conversation_request(envelope, 101)?;
    let unopened = exchange {
        outgoing: request.encode_v3(),
        ..control("unopened", 1, wire::conversation_load, status::bad_request)?
    };
    let log = guest.run_configured("unopened", None, &[unopened], Some(options))?;
    ensure(
        verify_transcript_for(&log, unopened, code_pages, guest.table_frames)? == baseline,
        "unopened conversation changed boot memory",
    )?;

    // Change content while retaining the pinned length. The guest must
    // reject provisioning before a response becomes visible.
    let saved = guest
        .evidence
        .join(format!("pair-{}.snapshot", guest.memory));
    for (label, original, reason) in [
        ("tampered-edition", program, "program_source_hash"),
        ("tampered-state", saved.as_path(), "linux_source_hash"),
    ] {
        let mut altered = durable::bounded_file(original, inputs::package.bytes)?;
        *altered.first_mut().ok_or("missing tamper control bytes")? ^= 1;
        let path = guest
            .evidence
            .join(format!("{label}-{}.input", guest.memory));
        write_artifact(&path, &altered)?;
        let files = if original == program {
            files {
                program: &path,
                state: None,
            }
        } else {
            files {
                program,
                state: Some(&path),
            }
        };
        let firmware = firmware {
            conversation: Some(files),
            ..configured
        };
        let log = guest.run_until_exit(
            label,
            None,
            &[extended(open)?],
            Some(firmware),
            Some(request),
        )?;
        verify_rejection(&log, baseline, code_pages, wire::conversation_load, reason)?;
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    use anomalous_native_runtime::execution_report::report;

    #[test]
    fn only_the_empty_argument_load_query_selects_method_five() {
        let request = conversation_request(envelope, 37).unwrap();
        assert_eq!((request.method(), request.id()), (5, 37));
        assert_eq!(request::decode_v3(&request.encode_v3()), Ok(request));
        assert!(conversation_request(envelope, 0).is_err());
        for other in [
            br#"{"channel":"conversations:save","args":[]}"#.as_slice(),
            br#"{"channel":"conversations:load","args":[1]}"#,
            br#"{"channel":"sidebar:load","args":[]}"#,
            preferences::envelope,
            setup_envelope,
        ] {
            assert!(conversation_request(other, 37).is_err());
        }
        for marker in [
            feature,
            edition_fwcfg,
            state_fwcfg,
            "x86_64_native_renderer_conversation",
        ] {
            assert!(verify_absent("", marker.as_bytes()).is_err());
            assert!(verify_absent(marker, &[]).is_err());
        }
    }

    #[test]
    fn conversation_reports_only_publish_successful_bounded_linux_responses() {
        for input in &inputs::cases {
            let body = vec![b'x'; input.response.bytes];
            let query = query_conversation(37, None, &body, input).unwrap();
            let (result, line) = match input.outcome {
                outcome::returned => (Some(0), 12),
                outcome::malformed => (Some(42), 14),
                outcome::invalid => (Some(43), 15),
                outcome::oversized => (None, 15),
            };
            let success = result == Some(0);
            assert_eq!(query.status == status::ok, success);
            assert_eq!(query.body, if success { body.as_slice() } else { b"" });
            for admitted in [false, true] {
                let hex = expected_report(query, admitted);
                let bytes: Vec<_> = hex
                    .as_bytes()
                    .chunks_exact(2)
                    .map(|pair| u8::from_str_radix(str::from_utf8(pair).unwrap(), 16).unwrap())
                    .collect();
                let decoded = report::decode_conversation(&bytes).unwrap();
                assert_eq!(decoded.result(), result.filter(|_| admitted));
                assert_eq!(decoded.line(), if admitted { line } else { 0 });
                assert_eq!(decoded.ceiling(), if admitted { 4097 } else { 1 });
                assert_eq!(decoded.fuel(), 4096);
                assert_eq!(decoded.console_calls(), u64::from(admitted && success));
                assert_eq!(
                    decoded.console_bytes(),
                    if admitted { query.body.len() as u64 } else { 0 }
                );
                if admitted {
                    assert!(report::decode_appearance(&bytes).is_err());
                    assert!(report::decode_sidebar_extended(&bytes).is_err());
                    assert!(report::decode_desktop_extended(&bytes).is_err());
                }
            }
            if success {
                assert!(query_conversation(37, None, b"", input).is_err());
                assert!(query_conversation(37, None, &[0; 2049], input).is_err());
            } else if input.outcome == outcome::oversized {
                assert!(query_conversation(37, None, &[0; 2048], input).is_err());
            }
        }
    }
}
