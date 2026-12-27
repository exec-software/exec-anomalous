//! Four-method guest sessions. Only the host receives the Linux reference replies.
use super::*;
use anomalous_program_flow::validation_workspace;
use desktop_preferences_proof as desktop_inputs;
use preferences::{files, firmware, wide};
use sidebar_preferences_proof as inputs;

#[path = "native_renderer_replies_smoke.rs"]
mod replies;

pub(crate) const feature: &str = "native_renderer_sidebar_test";
pub(crate) const code_pages: u64 = 45;
pub(super) const edition_fwcfg: &str = "opt/anomalous-renderer-sidebar";
pub(super) const state_fwcfg: &str = "opt/anomalous-sidebar-state";
pub(super) const state_event: &str = "kernel.native_setup_bridge_test.sidebar_state";
const fixture_variable: &str = "ANOMALOUS_NATIVE_RENDERER_SIDEBAR_FIXTURES";
const envelope: &[u8] = br#"{"channel":"sidebar:load","args":[]}"#;

pub(super) const profile: task_profile = task_profile {
    image_bytes: inputs::package.bytes as u32,
    edition_bytes: inputs::edition.bytes as u32,
    reads: 28,
    edition_sha: inputs::edition.sha256,
    fuel: 65_536,
    bootstrap: [66, 578],
    ceiling: [1, 2049],
};

pub(crate) fn build() -> Result<built_image, String> {
    let image = build_image_with_context(&[feature], None)?;
    println!(
        "native renderer sidebar image inspected: {}",
        image.path.display()
    );
    Ok(image)
}

fn sidebar_request(bytes: &[u8], id: u64) -> Result<request, String> {
    ensure(
        bytes == envelope,
        "expected the canonical renderer sidebar:load envelope",
    )?;
    request::try_new(id, wire::sidebar_load)
        .map_err(|error| format!("construct sidebar request: {error:?}"))
}

fn query_sidebar<'a>(
    id: u64,
    snapshot: Option<&'a [u8]>,
    body: &'a [u8],
    instructions: u32,
    failure: Option<failure>,
) -> Result<exchange<'a>, String> {
    query_sidebar_for(
        reply_format::wide,
        id,
        snapshot,
        body,
        instructions,
        failure,
    )
}

pub(super) fn query_sidebar_for<'a>(
    protocol: reply_format,
    id: u64,
    snapshot: Option<&'a [u8]>,
    body: &'a [u8],
    instructions: u32,
    failure: Option<failure>,
) -> Result<exchange<'a>, String> {
    let request = sidebar_request(envelope, id)?;
    let (outgoing, limit) = match protocol {
        reply_format::legacy => return Err("sidebar requires v2 or v3".into()),
        reply_format::wide => (request.encode_v2(), wire::maximum_wide_body_bytes),
        reply_format::extended => (request.encode_v3(), wire::maximum_extended_body_bytes),
    };
    ensure(
        body.is_empty() == failure.is_some() && body.len() <= limit,
        "invalid sidebar reply expectation",
    )?;
    Ok(exchange {
        label: "sidebar",
        outgoing,
        id,
        method: wire::sidebar_load,
        status: if failure.is_some() {
            status::service_failure
        } else {
            status::ok
        },
        body,
        snapshot,
        instructions,
        failure,
    })
}

#[cfg(not(unix))]
pub(crate) fn smoke() -> Result<(), String> {
    Err("native renderer sidebar smoke requires a host with Unix sockets".into())
}

#[cfg(unix)]
pub(crate) fn smoke() -> Result<(), String> {
    preference_proof::run_proof("sidebar renderer", fixture_variable, |directory| {
        prove(directory, false)
    })
}

#[cfg(not(unix))]
pub(crate) fn smoke_replies() -> Result<(), String> {
    Err("native renderer replies smoke requires a host with Unix sockets".into())
}

#[cfg(unix)]
pub(crate) fn smoke_replies() -> Result<(), String> {
    preference_proof::run_proof(
        "renderer replies",
        "ANOMALOUS_NATIVE_RENDERER_REPLIES_FIXTURES",
        |directory| prove(directory, true),
    )
}

#[cfg(unix)]
fn prove(directory: &Path, extended: bool) -> Result<(), String> {
    let fixtures = directory.join("sidebar");
    let source = inputs::edition.read(&fixtures)?;
    let package = inputs::prepare_program(&source, &mut validation_workspace::new())?;
    let default = inputs::absent_reply.read(&fixtures)?;
    let saved = inputs::saved_snapshot.read(&fixtures)?;
    let stored = inputs::saved_reply.read(&fixtures)?;
    let nested = inputs::nested_snapshot.read(&fixtures)?;
    let unicode = inputs::nested_reply.read(&fixtures)?;
    let six = inputs::six_projects_snapshot.read(&fixtures)?;
    let six_body = inputs::six_projects_reply.read(&fixtures)?;
    let boundary = inputs::boundary_snapshot.read(&fixtures)?;
    let full = inputs::boundary_reply.read(&fixtures)?;
    let malformed = inputs::malformed_snapshot.read(&fixtures)?;
    let unsupported = inputs::unsupported_snapshot.read(&fixtures)?;
    let cyclic = inputs::cyclic_snapshot.read(&fixtures)?;
    let oversized = inputs::oversized_reply_snapshot.read(&fixtures)?;
    let desktop_source = desktop_inputs::edition.read(directory)?;
    let desktop_package =
        desktop_inputs::prepare_program(&desktop_source, &mut validation_workspace::new())?;
    let desktop_saved = desktop_inputs::saved_snapshot.read(directory)?;
    let desktop_body = desktop_inputs::saved_reply.read(directory)?;
    let appearance = preferences::fixture_directory()?;
    let appearance_body = preferences::stored.read(&appearance)?;
    let appearance_state = preferences::saved_snapshot.read(&appearance)?;
    let (setup_package, first) = native_setup_state_smoke::read_bridge_fixtures()?;
    let completed = setup_completion_proof::fixtures::read()?.first_run;

    build_and_inspect_normal_image()?;
    let image = build()?;
    let table_frames = bridge_table_frames(&image)?;
    let base = repository_root()?.join("build/native-renderer-sidebar");
    let evidence = new_directory(
        &base,
        if extended {
            "replies-proof"
        } else {
            "sidebar-proof"
        },
    )?;
    let sockets = socket_directory(new_directory(Path::new("/tmp"), "anomalous-sidebar")?);
    let setup_path = evidence.join("edition.re");
    let program = evidence.join(inputs::package.file);
    let desktop_program = evidence.join(desktop_inputs::package.file);
    let desktop_path = evidence.join("desktop.snapshot");
    let appearance_program = preferences::prepare_program(&appearance, &evidence)?;
    let appearance_path = evidence.join("appearance.snapshot");
    write_artifact(&setup_path, &setup_package)?;
    write_artifact(&program, &package)?;
    write_artifact(&desktop_program, &desktop_package)?;
    write_artifact(&desktop_path, &desktop_saved)?;
    write_artifact(&appearance_path, &appearance_state)?;
    write_artifact(&evidence.join("renderer-sidebar.request.json"), envelope)?;
    let boot = evidence.join("boot.img");
    let boot_hash = durable::sha256(&image.path)?;
    write_artifact(
        &boot,
        &fs::read(&image.path).map_err(|error| error.to_string())?,
    )?;
    ensure(
        durable::sha256(&boot)? == boot_hash,
        "renderer sidebar boot copy changed",
    )?;

    // Preserve lengths to reach the integrity checks in both source paths.
    let altered_program = evidence.join("tampered.re");
    let mut altered = package.clone();
    altered[0] ^= 1;
    write_artifact(&altered_program, &altered)?;
    let altered_snapshot = evidence.join("tampered.snapshot");
    let mut altered = saved.clone();
    altered[0] ^= 1;
    write_artifact(&altered_snapshot, &altered)?;

    let configured = firmware {
        program: &appearance_program,
        state: Some(&appearance_path),
        desktop: Some(files {
            program: &desktop_program,
            state: Some(&desktop_path),
        }),
        sidebar: None,
        conversation: None,
    };
    let appearance_query = exchange {
        label: "appearance",
        outgoing: preferences::preference_request(preferences::envelope, 103)?.encode_v2(),
        id: 103,
        method: wire::appearance_get,
        status: status::ok,
        body: &appearance_body,
        snapshot: Some(&appearance_state),
        instructions: 323,
        failure: None,
    };
    let setup_query = exchange {
        label: "setup",
        outgoing: setup_request(setup_envelope, 104)?.encode_v2(),
        id: 104,
        method: wire::setup_get,
        status: status::ok,
        body: &first,
        snapshot: None,
        instructions: 1686,
        failure: None,
    };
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
        if extended {
            ram.push(replies::run(
                &guest,
                directory,
                &program,
                configured,
                appearance_query,
                setup_query,
            )?);
            continue;
        }
        let mut baseline = None;
        let open = control("open", 100, wire::open_session, status::session_opened)?;
        let close = control("close", 106, wire::close_session, status::session_closed)?;
        for (label, state, body, instructions, failure) in [
            ("absent", None, default.as_slice(), 14_771, None),
            (
                "stored",
                Some(saved.as_slice()),
                stored.as_slice(),
                21_537,
                None,
            ),
            (
                "nested-unicode",
                Some(nested.as_slice()),
                unicode.as_slice(),
                19_244,
                None,
            ),
            (
                "reversed-6",
                Some(six.as_slice()),
                six_body.as_slice(),
                24_490,
                None,
            ),
            (
                "boundary-512",
                Some(boundary.as_slice()),
                full.as_slice(),
                24_311,
                None,
            ),
            (
                "malformed",
                Some(malformed.as_slice()),
                &[][..],
                251,
                Some(failure::malformed),
            ),
            (
                "invalid",
                Some(unsupported.as_slice()),
                &[][..],
                1_110,
                Some(failure::unsupported_version),
            ),
            (
                "invalid-project",
                Some(cyclic.as_slice()),
                &[][..],
                21_840,
                Some(failure::invalid_project),
            ),
            (
                "output-limit",
                Some(oversized.as_slice()),
                &[][..],
                24_380,
                Some(failure::output),
            ),
            (
                "sidebar-only",
                Some(saved.as_slice()),
                stored.as_slice(),
                21_537,
                None,
            ),
        ] {
            let staged = evidence.join(format!("{label}-{memory}.snapshot"));
            if let Some(bytes) = state {
                write_artifact(&staged, bytes)?;
            }
            let options = firmware {
                sidebar: Some(files {
                    program: &program,
                    state: state.map(|_| staged.as_path()),
                }),
                ..configured
            };
            let completed_setup = label == "stored";
            let setup_snapshot = completed_setup.then_some(completed.committed.as_slice());
            let mut frames = vec![
                wide(open)?,
                query_sidebar(101, state, body, instructions, failure)?,
            ];
            if label != "sidebar-only" {
                // The stale request must not spend a launch. Each other
                // method must still work after an invalid or oversized reply.
                frames.push(wide(control(
                    "stale",
                    101,
                    wire::sidebar_load,
                    status::stale_request,
                )?)?);
                frames.push(desktop::query_desktop(
                    102,
                    Some(&desktop_saved),
                    &desktop_body,
                    49_181,
                    None,
                )?);
                frames.push(appearance_query);
                frames.push(exchange {
                    body: if completed_setup {
                        &completed.response
                    } else {
                        &first
                    },
                    snapshot: setup_snapshot,
                    instructions: if completed_setup { 1690 } else { 1686 },
                    ..setup_query
                });
            }
            if failure.is_none() {
                frames.push(query_sidebar(105, state, body, instructions, None)?);
            }
            frames.push(wide(close)?);
            let log = guest.run_configured(label, setup_snapshot, &frames, Some(options))?;
            let (_, current) = parse_transcript(&log, guest.table_frames)?;
            verify_session(
                &log,
                &frames,
                *baseline.get_or_insert(current),
                session_image::sidebar,
            )?;
            if let Some(bytes) = state {
                ensure(
                    durable::bounded_file(&staged, bytes.len())? == bytes,
                    "sidebar input changed",
                )?;
            }
        }

        let memory = baseline.expect("sidebar sessions");
        let missing = control("unsupported", 101, wire::sidebar_load, status::unsupported)?;
        for (label, frames, options) in [
            (
                "no-edition",
                [wide(open)?, wide(missing)?, wide(close)?],
                configured,
            ),
            (
                "legacy",
                [open, missing, close],
                firmware {
                    sidebar: Some(files {
                        program: &program,
                        state: None,
                    }),
                    ..configured
                },
            ),
        ] {
            let log = guest.run_configured(label, None, &frames, Some(options))?;
            verify_session(&log, &frames, memory, session_image::sidebar)?;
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
            let options = firmware {
                sidebar: Some(files {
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
                Some(sidebar_request(envelope, 101)?),
            )?;
            verify_rejection(&log, memory, code_pages, wire::sidebar_load, reason)?;
        }
        ram.push(memory);
    }
    ensure(
        ram[0].total == memory_total_frames
            && ram[1].total == memory_total_frames
            && ram[1].free.checked_sub(ram[0].free) == Some(57344)
            && ram[0].unavailable.checked_sub(ram[1].unavailable) == Some(57344),
        "renderer sidebar RAM receipts differ from the 224-MiB frame delta",
    )?;
    ensure(
        durable::sha256(&image.path)? == boot_hash && durable::sha256(&boot)? == boot_hash,
        "renderer sidebar changed the inspected boot image",
    )?;
    for (path, input) in [
        (&program, &package),
        (&setup_path, &setup_package),
        (&desktop_program, &desktop_package),
        (&desktop_path, &desktop_saved),
        (&appearance_path, &appearance_state),
    ] {
        ensure(
            durable::bounded_file(path, input.len())? == *input,
            format!("renderer input changed: {}", path.display()),
        )?;
    }
    if extended {
        println!(
            "native renderer replies matched Linux bytes, checked the v3 limit and recovery, and preserved v1 and v2 sessions at {}",
            evidence.display()
        );
    } else {
        println!(
            "native renderer sidebar matched Linux replies, checked project errors and output refusal, and verified mixed and isolated sessions at {}",
            evidence.display()
        );
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    use anomalous_native_runtime::execution_report::report;

    #[test]
    fn only_the_observed_sidebar_load_envelope_selects_method_four() {
        let frame = sidebar_request(envelope, 17).unwrap();
        assert_eq!((frame.method(), frame.id()), (4, 17));
        assert_eq!(request::decode_v2(&frame.encode_v2()), Ok(frame));
        assert!(sidebar_request(envelope, 0).is_err());
        assert!(sidebar_request(br#"{"channel":"sidebar:load","args":[1]}"#, 17).is_err());
        assert!(sidebar_request(br#"{"channel":"sidebar:save","args":[]}"#, 17).is_err());
        assert!(sidebar_request(setup_envelope, 17).is_err());
        assert!(sidebar_request(preferences::envelope, 17).is_err());
        assert!(desktop::desktop_request(envelope, 17).is_err());
        assert!(preferences::preference_request(envelope, 17).is_err());
        assert!(setup_request(envelope, 17).is_err());
    }

    #[test]
    fn sidebar_selection_is_explicit_and_preserves_earlier_methods() {
        let expanded = build_feature_dependencies(&[feature]);
        for earlier in [
            desktop::feature,
            preferences::feature,
            native_setup_bridge_smoke::feature,
        ] {
            assert!(expanded.contains(&earlier));
            assert!(!build_feature_dependencies(&[earlier]).contains(&feature));
        }
        assert_eq!(build_feature_dependencies(&expanded), expanded);
        assert!(native_manifest_smoke::selected(&expanded));
        for marker in [
            feature,
            edition_fwcfg,
            state_fwcfg,
            "x86_64_native_renderer_sidebar",
        ] {
            assert!(verify_absent("", marker.as_bytes()).is_err());
            assert!(verify_absent(marker, &[]).is_err());
        }
    }

    #[test]
    fn sidebar_reports_preserve_application_results_and_withhold_failed_replies() {
        for (length, steps, line, error, result) in [
            (352, 14_771, 12, None, Some(0)),
            (512, 24_311, 12, None, Some(0)),
            (0, 251, 14, Some(failure::malformed), Some(42)),
            (0, 1_110, 15, Some(failure::unsupported_version), Some(43)),
            (0, 21_840, 17, Some(failure::invalid_project), Some(44)),
            (0, 24_380, 15, Some(failure::output), None),
        ] {
            let body = vec![b'x'; length];
            let expected = query_sidebar(17, None, &body, steps, error).unwrap();
            assert_eq!(expected.status == status::ok, result == Some(0));
            for admitted in [false, true] {
                let hex = expected_report(expected, admitted);
                let bytes: Vec<_> = hex
                    .as_bytes()
                    .chunks_exact(2)
                    .map(|pair| u8::from_str_radix(str::from_utf8(pair).unwrap(), 16).unwrap())
                    .collect();
                let decoded = report::decode_sidebar(&bytes).unwrap();
                assert_eq!(decoded.result(), result.filter(|_| admitted));
                assert_eq!(decoded.line(), if admitted { line } else { 0 });
                assert_eq!(decoded.ceiling(), if admitted { 2049 } else { 1 });
                assert_eq!(decoded.console_calls(), u64::from(admitted && length != 0));
                assert_eq!(
                    decoded.console_bytes(),
                    if admitted { length as u64 } else { 0 }
                );
                if admitted {
                    assert!(report::decode_desktop(&bytes).is_err());
                }
                assert!(report::decode_appearance(&bytes).is_err());
                assert!(report::decode_setup_state(&bytes).is_err());
            }
            if error.is_some() {
                assert!(query_sidebar(17, None, b"partial", steps, error).is_err());
            }
        }
        assert!(query_sidebar(17, None, &[0; 513], 24_380, None).is_err());
        assert!(query_sidebar(17, None, b"", 14_771, None).is_err());
    }
}
