//! Mixed version-2 sessions with an independently pinned appearance program,
//! scoped input and Linux responses. No expected reply goes to the guest.
use super::*;
use anomalous_program_flow::{preference_response::appearance, validation_workspace};
use native_setup_state_smoke::pinned_input;

pub(crate) const feature: &str = "native_renderer_preferences_test";
pub(crate) const code_pages: u64 = 38;
pub(super) const edition_fwcfg: &str = "opt/anomalous-renderer-appearance";
pub(super) const state_fwcfg: &str = "opt/anomalous-renderer-appearance-state";
const appearance_event: &str = "kernel.native_setup_bridge_test.appearance_state";
const fixture_variable: &str = "ANOMALOUS_NATIVE_RENDERER_PREFERENCES_FIXTURES";
pub(super) const envelope: &[u8] = br#"{"channel":"appearance:get","args":[]}"#;

pub(super) const profile: task_profile = task_profile {
    image_bytes: 23459,
    edition_bytes: 23255,
    reads: 6,
    edition_sha: "7fabe9ed00b50155db7beeefc40cd9bbd2504795ece42fbcfbb213d229add94c",
    fuel: 4096,
    bootstrap: [66, 194],
    ceiling: [1, 513],
};

const edition: pinned_input = pinned_input {
    file: "appearance-text.nil",
    bytes: profile.edition_bytes as usize,
    sha256: profile.edition_sha,
};
const package: pinned_input = pinned_input {
    file: "appearance.re",
    bytes: profile.image_bytes as usize,
    sha256: "7b8ce4813becfec660fb9d1c1eb05fdb5a6756a08ebd51bf4c82b4baab6bf4e5",
};
const absent: pinned_input = pinned_input {
    file: "absent-appearance-first.response.body",
    bytes: 318,
    sha256: "5b4902ccbb66d74815134239ff8c66354a2cfaa04886de39d15683f162f726dc",
};
pub(super) const stored: pinned_input = pinned_input {
    file: "stored-appearance-first.response.body",
    bytes: 284,
    sha256: "cecc8874d0568fcdcc283a2fca0fafc72292bc198dd5591f85821814d7210deb",
};
pub(super) const saved_snapshot: pinned_input = pinned_input {
    file: "stored-appearance.snapshot.json",
    bytes: 263,
    sha256: "cfff13a006d9d6a83468efa52ac4dce3d8e3092af69c8513d50dfd5a453de83a",
};
const invalid_snapshot: pinned_input = pinned_input {
    file: "malformed-appearance.snapshot.json",
    bytes: 1,
    sha256: "021fb596db81e6d02bf3d2586ee3981fe519f275c0ac9ca76bbcf2ebb4097d96",
};

#[derive(Clone, Copy)]
pub(super) struct files<'a> {
    pub(super) program: &'a Path,
    pub(super) state: Option<&'a Path>,
}

#[derive(Clone, Copy)]
pub(super) struct firmware<'a> {
    pub(super) program: &'a Path,
    pub(super) state: Option<&'a Path>,
    pub(super) desktop: Option<files<'a>>,
    pub(super) sidebar: Option<files<'a>>,
    pub(super) conversation: Option<files<'a>>,
}

impl firmware<'_> {
    pub(super) fn configure(self, command: &mut Command) -> Result<(), String> {
        durable::firmware_file(command, edition_fwcfg, self.program)?;
        if let Some(state) = self.state {
            durable::firmware_file(command, state_fwcfg, state)?;
        }
        for (input, edition_key, state_key) in [
            (self.desktop, desktop::edition_fwcfg, desktop::state_fwcfg),
            (self.sidebar, sidebar::edition_fwcfg, sidebar::state_fwcfg),
            (
                self.conversation,
                conversation::edition_fwcfg,
                conversation::state_fwcfg,
            ),
        ] {
            if let Some(files) = input {
                durable::firmware_file(command, edition_key, files.program)?;
                if let Some(snapshot) = files.state {
                    durable::firmware_file(command, state_key, snapshot)?;
                }
            }
        }
        Ok(())
    }
}

pub(crate) fn build() -> Result<built_image, String> {
    let image = build_image_with_context(&[feature], None)?;
    println!(
        "native renderer preferences image inspected: {}",
        image.path.display()
    );
    Ok(image)
}

pub(super) fn prepare_program(directory: &Path, evidence: &Path) -> Result<PathBuf, String> {
    let source = edition.read(directory)?;
    let mut workspace = validation_workspace::new();
    let mut image = vec![0; appearance::maximum_image_bytes];
    let length = appearance::encode(&source, &mut image, &mut workspace)
        .map_err(|error| format!("pack local appearance edition: {}", error.as_str()))?;
    image.truncate(length);
    package.verify(&image)?;
    let path = evidence.join(package.file);
    write_artifact(&path, &image)?;
    Ok(path)
}
pub(super) fn verify_state(
    record: &structured_record,
    index: usize,
    expected: exchange<'_>,
) -> Result<(), String> {
    let state_event = match expected.method {
        wire::conversation_load => conversation::state_event,
        wire::sidebar_load => sidebar::state_event,
        wire::desktop_get => desktop::state_event,
        wire::appearance_get => appearance_event,
        _ => return Err("unexpected preference method".into()),
    };
    let admitted = index == 1;
    let state = expected.snapshot.filter(|_| admitted);
    let outcome = match (admitted, state) {
        (false, _) => "unread",
        (true, None) => "absent",
        (true, Some(_)) => "present",
    };
    native_document_smoke::verify_numbers(
        record,
        state_event,
        &[
            ("request_id", expected.id),
            ("scenario", index as u64),
            ("attempts", u64::from(admitted)),
            ("bytes", state.map_or(0, |bytes| bytes.len() as u64)),
            ("source_reads", u64::from(state.is_some())),
        ],
        &["outcome"],
    )?;
    require_string(record, state_event, "outcome", outcome)
}

pub(super) fn wide(mut frame: exchange<'_>) -> Result<exchange<'_>, String> {
    frame.outgoing = request::try_new(frame.id, frame.method)
        .map_err(|error| format!("construct v2 frame: {error:?}"))?
        .encode_v2();
    Ok(frame)
}

pub(super) fn preference_request(bytes: &[u8], id: u64) -> Result<request, String> {
    ensure(
        bytes == envelope,
        "expected the canonical renderer appearance:get envelope",
    )?;
    request::try_new(id, wire::appearance_get)
        .map_err(|error| format!("construct appearance request: {error:?}"))
}

#[cfg(not(unix))]
pub(crate) fn smoke() -> Result<(), String> {
    Err("native renderer preferences smoke requires a host with Unix sockets".into())
}

#[cfg(unix)]
pub(super) fn fixture_directory() -> Result<PathBuf, String> {
    env::var_os(fixture_variable)
        .map(PathBuf::from)
        .filter(|dir| dir.is_absolute() && dir.is_dir())
        .ok_or_else(|| {
            format!(
                "set {fixture_variable} to the absolute directory of the pinned appearance fixtures"
            )
        })
}

#[cfg(unix)]
pub(crate) fn smoke() -> Result<(), String> {
    let fixtures = fixture_directory()?;
    let default_body = absent.read(&fixtures)?;
    let saved_body = stored.read(&fixtures)?;
    let saved = saved_snapshot.read(&fixtures)?;
    let invalid = invalid_snapshot.read(&fixtures)?;
    let (setup_package, first) = native_setup_state_smoke::read_bridge_fixtures()?;
    let completed = setup_completion_proof::fixtures::read()?.first_run;
    build_and_inspect_normal_image()?;
    let image = build()?;
    let table_frames = bridge_table_frames(&image)?;
    let base = repository_root()?.join("build/native-renderer-preferences");
    let evidence = new_directory(&base, "preferences-proof")?;
    let sockets = socket_directory(new_directory(Path::new("/tmp"), "anomalous-prefs")?);
    let setup_path = evidence.join("edition.re");
    write_artifact(&setup_path, &setup_package)?;
    let program = prepare_program(&fixtures, &evidence)?;
    write_artifact(&evidence.join("renderer-appearance.request.json"), envelope)?;
    let boot = evidence.join("boot.img");
    let boot_hash = durable::sha256(&image.path)?;
    write_artifact(
        &boot,
        &fs::read(&image.path).map_err(|error| error.to_string())?,
    )?;
    ensure(
        durable::sha256(&boot)? == boot_hash,
        "renderer preferences boot copy changed",
    )?;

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
        let mut baseline = None;
        for (label, state, body, instructions) in [
            ("absent", None, default_body.as_slice(), 324),
            ("stored", Some(saved.as_slice()), saved_body.as_slice(), 323),
            ("malformed", Some(invalid.as_slice()), &[][..], 210),
            (
                "appearance-only",
                Some(saved.as_slice()),
                saved_body.as_slice(),
                323,
            ),
        ] {
            let staged = evidence.join(format!("{label}-{memory}.snapshot"));
            if let Some(bytes) = state {
                write_artifact(&staged, bytes)?;
            }
            let firmware = firmware {
                program: &program,
                desktop: None,
                sidebar: None,
                conversation: None,
                state: state.map(|_| staged.as_path()),
            };
            let appearance_query = |id| -> Result<exchange<'_>, String> {
                Ok(exchange {
                    label: "appearance",
                    outgoing: preference_request(envelope, id)?.encode_v2(),
                    id,
                    method: wire::appearance_get,
                    status: if body.is_empty() {
                        status::service_failure
                    } else {
                        status::ok
                    },
                    body,
                    snapshot: state,
                    instructions,
                    failure: body.is_empty().then_some(failure::malformed),
                })
            };
            let completed_setup = label == "stored";
            let setup_snapshot = completed_setup.then_some(completed.committed.as_slice());
            let setup_frame = exchange {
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
                failure: None,
                instructions: if completed_setup { 1690 } else { 1686 },
            };
            let mut frames = vec![
                wide(control(
                    "open",
                    100,
                    wire::open_session,
                    status::session_opened,
                )?)?,
                appearance_query(101)?,
                wide(control(
                    "reused",
                    101,
                    wire::setup_get,
                    status::stale_request,
                )?)?,
                wide(control("unknown", 102, 3, status::unsupported)?)?,
            ];
            // A valid v1 frame cannot downgrade a v2 stream or consume id 103.
            let mut old = control("wrong-version", 103, wire::setup_get, status::unsupported)?;
            old.id = 0;
            old.method = 0;
            old.status = status::bad_request;
            frames.push(old);
            if label != "appearance-only" {
                frames.push(setup_frame);
            }
            frames.push(appearance_query(104)?);
            frames.push(wide(control(
                "close",
                105,
                wire::close_session,
                status::session_closed,
            )?)?);
            let log = guest.run_configured(label, setup_snapshot, &frames, Some(firmware))?;
            let (_, current) = parse_transcript(&log, guest.table_frames)?;
            verify_session(
                &log,
                &frames,
                *baseline.get_or_insert(current),
                session_image::preferences,
            )?;
            if let Some(bytes) = state {
                ensure(
                    durable::bounded_file(&staged, bytes.len())? == bytes,
                    "appearance input changed",
                )?;
            }
        }
        ram.push(baseline.expect("four preference cases"));
    }
    ensure(
        ram[0].total == memory_total_frames
            && ram[1].total == memory_total_frames
            && ram[1].free.checked_sub(ram[0].free) == Some(57344)
            && ram[0].unavailable.checked_sub(ram[1].unavailable) == Some(57344),
        "renderer preferences RAM receipts differ from the 224-MiB frame delta",
    )?;
    ensure(
        durable::sha256(&image.path)? == boot_hash,
        "renderer preferences changed the inspected boot image",
    )?;
    println!(
        "native renderer preferences matched Linux setup and appearance bytes, isolated malformed state and verified appearance-only sessions at {}",
        evidence.display()
    );
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn only_the_exact_appearance_envelope_selects_method_two() {
        let request = preference_request(envelope, 19).unwrap();
        assert_eq!(request.method(), 2);
        assert_eq!(request.id(), 19);
        assert!(preference_request(envelope, 0).is_err());
        assert!(preference_request(setup_envelope, 19).is_err());
        assert!(preference_request(br#"{"channel":"appearance:get","args":[1]}"#, 19).is_err());
        assert!(setup_request(envelope, 19).is_err());
    }

    #[test]
    fn appearance_receipts_bind_the_profile_and_publish_only_successes() {
        use anomalous_native_runtime::execution_report::report;
        for (outcome, length, instructions, result) in [
            (status::ok, 318, 324, 0),
            (status::ok, 284, 323, 0),
            (status::service_failure, 0, 210, 42),
        ] {
            let body = vec![b'x'; length];
            let mut expected =
                wide(control("appearance", 2, wire::appearance_get, outcome).unwrap()).unwrap();
            expected.instructions = instructions;
            expected.failure = (outcome == status::service_failure).then_some(failure::malformed);
            expected.body = &body;
            for admitted in [false, true] {
                let hex = expected_report(expected, admitted);
                let bytes: Vec<_> = hex
                    .as_bytes()
                    .chunks_exact(2)
                    .map(|pair| u8::from_str_radix(str::from_utf8(pair).unwrap(), 16).unwrap())
                    .collect();
                let decoded = report::decode_appearance(&bytes).unwrap();
                assert_eq!(decoded.result(), admitted.then_some(result));
                assert_eq!(
                    decoded.console_bytes(),
                    if admitted { length as u64 } else { 0 }
                );
                assert!(report::decode_setup_state(&bytes).is_err());
            }
        }
    }
}
