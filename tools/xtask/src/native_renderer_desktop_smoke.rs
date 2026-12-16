//! Only the host sees the pinned responses. The guest gets editions and state.
use super::*;
use anomalous_program_flow::validation_workspace;
use desktop_preferences_proof as inputs;
use native_setup_state_smoke::pinned_input;
use preferences::wide;

pub(crate) const feature: &str = "native_renderer_desktop_test";
pub(crate) const code_pages: u64 = 43;
pub(super) const edition_fwcfg: &str = "opt/anomalous-renderer-desktop";
pub(super) const state_fwcfg: &str = "opt/anomalous-desktop-state";
pub(super) const state_event: &str = "kernel.native_setup_bridge_test.desktop_state";
const fixture_variable: &str = "ANOMALOUS_NATIVE_RENDERER_DESKTOP_FIXTURES";
const envelope: &[u8] = br#"{"channel":"desktop:get","args":[]}"#;

pub(super) const profile: task_profile = task_profile {
    image_bytes: inputs::package.bytes as u32,
    edition_bytes: inputs::edition.bytes as u32,
    reads: 44,
    edition_sha: inputs::edition.sha256,
    fuel: 65_536,
    bootstrap: [66, 322],
    ceiling: [1, 1025],
};

const output_snapshot: pinned_input = pinned_input {
    file: "output-limit.snapshot.json",
    bytes: 235,
    sha256: "f4c596a1b4b2c40519395a21b8dc4f2e67e84d3fbf41ff7f77126f5149352215",
};
const fuel_snapshot: pinned_input = pinned_input {
    file: "fuel-limit.snapshot.json",
    bytes: 4072,
    sha256: "f8fd12b1ea56e81f904eac870318ec0d8502650b703eff7958b016c5b439b421",
};

#[derive(Clone, Copy)]
pub(super) enum execution_limit {
    output,
    fuel,
}

impl execution_limit {
    pub(super) fn line(self) -> u32 {
        match self {
            Self::output => 15,
            Self::fuel => 47,
        }
    }
    pub(super) fn code(self) -> u32 {
        match self {
            Self::output => 0x102,
            Self::fuel => 0x101,
        }
    }
    pub(super) fn reason(self) -> &'static str {
        match self {
            Self::output => "output_limit",
            Self::fuel => "instruction_limit",
        }
    }
}

#[derive(Clone, Copy)]
pub(super) struct firmware<'a> {
    pub(super) program: &'a Path,
    pub(super) state: Option<&'a Path>,
}

impl firmware<'_> {
    pub(super) fn configure(self, command: &mut Command) -> Result<(), String> {
        durable::firmware_file(command, edition_fwcfg, self.program)?;
        if let Some(state) = self.state {
            durable::firmware_file(command, state_fwcfg, state)?;
        }
        Ok(())
    }
}

pub(crate) fn build() -> Result<built_image, String> {
    let image = build_image_with_context(&[feature], None)?;
    println!(
        "native renderer desktop image inspected: {}",
        image.path.display()
    );
    Ok(image)
}
fn desktop_request(bytes: &[u8], id: u64) -> Result<request, String> {
    ensure(
        bytes == envelope,
        "expected the canonical renderer desktop:get envelope",
    )?;
    request::try_new(id, wire::desktop_get)
        .map_err(|error| format!("construct desktop request: {error:?}"))
}

fn query_desktop<'a>(
    id: u64,
    snapshot: Option<&'a [u8]>,
    body: &'a [u8],
    instructions: u32,
    limit: Option<execution_limit>,
) -> Result<exchange<'a>, String> {
    ensure(
        body.is_empty() == limit.is_some(),
        "invalid desktop reply expectation",
    )?;
    Ok(exchange {
        label: "desktop",
        outgoing: desktop_request(envelope, id)?.encode_v2(),
        id,
        method: wire::desktop_get,
        status: if limit.is_some() {
            status::service_failure
        } else {
            status::ok
        },
        body,
        snapshot,
        instructions,
        limit,
    })
}

#[cfg(not(unix))]
pub(crate) fn smoke() -> Result<(), String> {
    Err("native renderer desktop smoke requires a host with Unix sockets".into())
}

#[cfg(unix)]
pub(crate) fn smoke() -> Result<(), String> {
    let fixtures = env::var_os(fixture_variable)
        .map(PathBuf::from)
        .filter(|dir| dir.is_absolute() && dir.is_dir())
        .ok_or_else(|| {
            format!(
                "set {fixture_variable} to the absolute directory of the pinned desktop fixtures"
            )
        })?;
    let default = inputs::absent_reply.read(&fixtures)?;
    let stored = inputs::saved_reply.read(&fixtures)?;
    let fallback = inputs::malformed_reply.read(&fixtures)?;
    let saved = inputs::saved_snapshot.read(&fixtures)?;
    let invalid = inputs::malformed_snapshot.read(&fixtures)?;
    let oversized = output_snapshot.read(&fixtures)?;
    let costly = fuel_snapshot.read(&fixtures)?;
    let source = inputs::edition.read(&fixtures)?;
    let package = inputs::prepare_program(&source, &mut validation_workspace::new())?;
    let appearance = preferences::fixture_directory()?;
    let appearance_body = preferences::stored.read(&appearance)?;
    let appearance_state = preferences::saved_snapshot.read(&appearance)?;
    let (setup_package, first) = native_setup_state_smoke::read_bridge_fixtures()?;
    let completed = setup_completion_proof::fixtures::read()?.first_run;
    build_and_inspect_normal_image()?;
    let image = build()?;
    let base = repository_root()?.join("build/native-renderer-desktop");
    let evidence = new_directory(&base, "desktop-proof")?;
    let sockets = socket_directory(new_directory(Path::new("/tmp"), "anomalous-desktop")?);
    let setup_path = evidence.join("edition.re");
    write_artifact(&setup_path, &setup_package)?;
    let program = evidence.join(inputs::package.file);
    write_artifact(&program, &package)?;
    write_artifact(&evidence.join("renderer-desktop.request.json"), envelope)?;
    let appearance_program = preferences::prepare_program(&appearance, &evidence)?;
    let appearance_path = evidence.join("appearance.snapshot");
    write_artifact(&appearance_path, &appearance_state)?;
    let boot = evidence.join("boot.img");
    let boot_hash = durable::sha256(&image.path)?;
    write_artifact(
        &boot,
        &fs::read(&image.path).map_err(|error| error.to_string())?,
    )?;
    ensure(
        durable::sha256(&boot)? == boot_hash,
        "renderer desktop boot copy changed",
    )?;

    // Keep the extent intact so these probes exercise the digest checks.
    let altered_program = evidence.join("tampered.re");
    let mut altered = package.clone();
    altered[0] ^= 1;
    write_artifact(&altered_program, &altered)?;
    let altered_snapshot = evidence.join("tampered.snapshot");
    let mut altered = saved.clone();
    altered[0] ^= 1;
    write_artifact(&altered_snapshot, &altered)?;

    let mut ram = Vec::new();
    for memory in ["96M", "320M"] {
        let guest = bridge_boot {
            boot: &boot,
            package: &setup_path,
            evidence: &evidence,
            sockets: &sockets.0,
            memory,
        };
        let mut baseline = None;
        let open = control("open", 100, wire::open_session, status::session_opened)?;
        let close = control("close", 106, wire::close_session, status::session_closed)?;
        let unsupported = control("unsupported", 101, wire::desktop_get, status::unsupported)?;
        let configured = preferences::firmware {
            program: &appearance_program,
            state: Some(&appearance_path),
            desktop: None,
        };
        for (label, state, body, instructions, limit) in [
            ("absent", None, default.as_slice(), 844, None),
            (
                "stored",
                Some(saved.as_slice()),
                stored.as_slice(),
                49_181,
                None,
            ),
            (
                "malformed",
                Some(invalid.as_slice()),
                fallback.as_slice(),
                427,
                None,
            ),
            (
                "output-limit",
                Some(oversized.as_slice()),
                &[][..],
                17_513,
                Some(execution_limit::output),
            ),
            (
                "fuel-limit",
                Some(costly.as_slice()),
                &[][..],
                65_536,
                Some(execution_limit::fuel),
            ),
            (
                "desktop-only",
                Some(saved.as_slice()),
                stored.as_slice(),
                49_181,
                None,
            ),
        ] {
            let staged = evidence.join(format!("{label}-{memory}.snapshot"));
            if let Some(bytes) = state {
                write_artifact(&staged, bytes)?;
            }
            let options = preferences::firmware {
                desktop: Some(firmware {
                    program: &program,
                    state: state.map(|_| staged.as_path()),
                }),
                ..configured
            };
            let completed_setup = label == "stored";
            let setup_snapshot = completed_setup.then_some(completed.committed.as_slice());
            let mut frames = vec![
                wide(open)?,
                query_desktop(101, state, body, instructions, limit)?,
            ];
            if label != "desktop-only" {
                // A stale ID cannot spend a launch. Both other methods must
                // still work after a desktop execution hits either limit.
                frames.push(wide(control(
                    "stale",
                    101,
                    wire::desktop_get,
                    status::stale_request,
                )?)?);
                frames.push(exchange {
                    label: "appearance",
                    outgoing: preferences::preference_request(preferences::envelope, 102)?
                        .encode_v2(),
                    id: 102,
                    method: wire::appearance_get,
                    status: status::ok,
                    body: &appearance_body,
                    snapshot: Some(&appearance_state),
                    instructions: 323,
                    limit: None,
                });
                frames.push(exchange {
                    label: "setup",
                    outgoing: setup_request(setup_envelope, 103)?.encode_v2(),
                    id: 103,
                    method: wire::setup_get,
                    status: status::ok,
                    body: if completed_setup {
                        &completed.response
                    } else {
                        &first
                    },
                    snapshot: setup_snapshot,
                    instructions: if completed_setup { 1690 } else { 1686 },
                    limit: None,
                });
            }
            if limit.is_none() {
                frames.push(query_desktop(104, state, body, instructions, limit)?);
            }
            frames.push(wide(close)?);
            let log = guest.run_configured(label, setup_snapshot, &frames, Some(options))?;
            let (_, current) = parse_transcript(&log)?;
            verify_session(
                &log,
                &frames,
                *baseline.get_or_insert(current),
                session_image::desktop,
            )?;
            if let Some(bytes) = state {
                ensure(
                    durable::bounded_file(&staged, bytes.len())? == bytes,
                    "desktop input changed",
                )?;
            }
        }
        let memory = baseline.expect("desktop sessions");
        for (label, frames, firmware) in [
            (
                "no-edition",
                [wide(open)?, wide(unsupported)?, wide(close)?],
                configured,
            ),
            (
                "legacy",
                [open, unsupported, close],
                preferences::firmware {
                    desktop: Some(firmware {
                        program: &program,
                        state: None,
                    }),
                    ..configured
                },
            ),
        ] {
            let log = guest.run_configured(label, None, &frames, Some(firmware))?;
            verify_session(&log, &frames, memory, session_image::desktop)?;
        }
        for (label, source, state, reason) in [
            (
                "tampered-edition",
                &altered_program,
                None,
                "program_source_hash",
            ),
            (
                "tampered-state",
                &program,
                Some(altered_snapshot.as_path()),
                "linux_source_hash",
            ),
        ] {
            let options = preferences::firmware {
                desktop: Some(firmware {
                    program: source,
                    state,
                }),
                ..configured
            };
            let log = guest.run_until_exit(
                label,
                None,
                &[wide(open)?],
                Some(options),
                Some(desktop_request(envelope, 101)?),
            )?;
            verify_rejection(&log, memory, reason)?;
        }
        ram.push(memory);
    }
    ensure(
        ram[0].total == memory_total_frames
            && ram[1].total == memory_total_frames
            && ram[1].free.checked_sub(ram[0].free) == Some(57344)
            && ram[0].unavailable.checked_sub(ram[1].unavailable) == Some(57344),
        "renderer desktop RAM receipts differ from the 224-MiB frame delta",
    )?;
    ensure(
        durable::sha256(&image.path)? == boot_hash,
        "renderer desktop changed the inspected boot image",
    )?;
    ensure(
        durable::bounded_file(&appearance_path, appearance_state.len())? == appearance_state,
        "appearance input changed",
    )?;
    inputs::package.verify(&durable::bounded_file(&program, package.len())?)?;
    println!(
        "native renderer desktop matched Linux replies, refused both limits without publication and verified mixed and isolated sessions at {}",
        evidence.display()
    );
    Ok(())
}

fn verify_rejection(log: &str, baseline: boot_memory, reason: &str) -> Result<(), String> {
    let (records, memory) = parse_transcript(log)?;
    ensure(
        memory == baseline,
        "provisioning control changed boot memory",
    )?;
    let [opened, ready, tail @ .., failed] = &records[8..] else {
        return Err("missing renderer provisioning failure".into());
    };
    native_document_smoke::verify_numbers(
        opened,
        opened_event,
        &[
            ("request_id", 100),
            ("reply_status", status::session_opened as u64),
            ("frame_limit", wire::session_frame_limit as u64),
        ],
        &[],
    )?;
    verify_ready(
        ready,
        memory,
        code_pages,
        control("desktop", 101, wire::desktop_get, status::ok)?,
    )?;
    if reason == "program_source_hash" {
        let [released] = tail else {
            return Err("missing edition rejection cleanup".into());
        };
        let event = "kernel.native_setup_bridge_test.source_rejected";
        require_control_header(
            released,
            event,
            &["reason", "source_released", "resources_restored"],
        )?;
        require_string(released, event, "reason", reason)?;
        require_bool(released, event, "source_released", true)?;
        require_bool(released, event, "resources_restored", true)?;
    } else {
        ensure(
            tail.is_empty(),
            "unexpected transaction after invalid state",
        )?;
    }
    let event = "kernel.native_application_test.failed";
    ensure(failed.len() == 4, "unexpected provisioning failure fields")?;
    require_number(failed, event, "schema", 1)?;
    require_string(failed, event, "event", event)?;
    require_string(failed, event, "level", "fatal")?;
    require_string(failed, event, "reason", reason)
}

#[cfg(test)]
mod tests {
    use super::*;
    use anomalous_native_runtime::execution_report::report;

    #[test]
    fn only_the_zero_argument_desktop_envelope_selects_method_three() {
        assert_eq!(desktop_request(envelope, 17).unwrap().method(), 3);
        assert!(desktop_request(envelope, 0).is_err());
        assert!(desktop_request(setup_envelope, 17).is_err());
        assert!(desktop_request(preferences::envelope, 17).is_err());
        assert!(desktop_request(br#"{"channel":"desktop:get","args":[1]}"#, 17).is_err());
        assert!(preferences::preference_request(envelope, 17).is_err());
        assert!(setup_request(envelope, 17).is_err());
    }

    #[test]
    fn desktop_reports_bind_the_scope_and_never_publish_limit_failures() {
        for (length, steps, limit) in [
            (310, 844, None),
            (333, 49_181, None),
            (310, 427, None),
            (0, 17_513, Some(execution_limit::output)),
            (0, 65_536, Some(execution_limit::fuel)),
        ] {
            let body = vec![b'x'; length];
            let expected = query_desktop(17, None, &body, steps, limit).unwrap();
            for admitted in [false, true] {
                let hex = expected_report(expected, admitted);
                let bytes: Vec<_> = hex
                    .as_bytes()
                    .chunks_exact(2)
                    .map(|pair| u8::from_str_radix(str::from_utf8(pair).unwrap(), 16).unwrap())
                    .collect();
                let decoded = report::decode_desktop(&bytes).unwrap();
                assert_eq!(decoded.result(), (admitted && limit.is_none()).then_some(0));
                assert_eq!(
                    decoded.console_bytes(),
                    if admitted { length as u64 } else { 0 }
                );
                assert!(report::decode_appearance(&bytes).is_err());
                assert!(report::decode_setup_state(&bytes).is_err());
            }
        }
        assert!(
            query_desktop(17, None, b"partial", 17_513, Some(execution_limit::output)).is_err()
        );
    }
}
