//! Durable conversation updates in the opt-in v4 session.
use super::*;
use conversation_preferences_proof::fixtures::package as package_pin;

pub(crate) const feature: &str = "native_renderer_persistence_test";
pub(crate) const code_pages: u64 = 50;

pub(crate) fn build() -> Result<built_image, String> {
    let image = build_image_with_context(&[feature], None)?;
    println!(
        "native renderer persistence image inspected: {}",
        image.path.display()
    );
    Ok(image)
}

#[cfg(not(unix))]
pub(crate) fn smoke() -> Result<(), String> {
    Err("native renderer persistence smoke requires Unix sockets".into())
}

#[cfg(unix)]
pub(crate) fn smoke() -> Result<(), String> {
    preference_proof::run_proof(
        "conversation persistence",
        "ANOMALOUS_NATIVE_RENDERER_PERSISTENCE_FIXTURES",
        |fixtures| {
            let package = package_pin.read(fixtures)?;
            let image = build()?;
            let base = repository_root()?.join("build/native-renderer-persistence");
            prove(&base, &image.path, &package)
        },
    )
}

#[cfg(unix)]
fn prove(base: &Path, image: &Path, package: &[u8]) -> Result<(), String> {
    use wire::{conversation_load as load, conversation_save as save};
    let evidence = new_directory(base, "persistence-proof")?;
    println!(
        "native renderer persistence private evidence retained at {}",
        evidence.display()
    );
    let program = evidence.join(package_pin.file);
    write_artifact(&program, package)?;
    write_artifact(
        &evidence.join("boot.img"),
        &fs::read(image).map_err(|e| e.to_string())?,
    )?;

    // Preserve a nonzero guard on every sector outside this provisioned extent.
    let mut expected = vec![0xa5; media_bytes];
    expected[32 * 512..47 * 512].fill(0);
    expected[32 * 512..32 * 512 + 8].copy_from_slice(b"ANMCVOL1");
    let disk = evidence.join("conversations.raw");
    write_artifact(&disk, &expected)?;

    let initial_state =
        br#"{"activeThreadId":null,"drafts":{},"pinned":[],"revision":0,"threads":[],"version":1}"#;
    let empty = [br#"{"ok":true,"result":"#.as_slice(), initial_state, b"}"].concat();
    let draft = "Private synthetic draft. ".repeat(85);
    let patch = format!(
        r#"{{"threads":[{{"id":"a","title":"Notes","createdAt":1,"messages":[],"workspaceBinding":"untrusted"}}],"activeThreadId":"a","drafts":{{"a":{{"text":"{draft}","attachments":[]}}}}}}"#
    );
    let payload = format!(
        r#"{{"activeThreadId":"a","drafts":{{"a":{{"attachments":[],"text":"{draft}"}}}},"pinned":[],"revision":1,"threads":[{{"createdAt":1,"id":"a","messages":[],"revision":1,"title":"Notes"}}],"version":1}}"#
    );
    let reply = format!(r#"{{"ok":true,"result":{payload}}}"#);
    let saved = reply.as_bytes();
    ensure(
        saved.len() > wire::maximum_extended_body_bytes,
        "expected a v4-only reply",
    )?;

    run(
        &evidence,
        "save",
        false,
        None,
        &[
            frame(2, load, b"", status::ok, &empty),
            frame(3, save, patch.as_bytes(), status::ok, saved),
            frame(3, save, br#"{"threads":[]}"#, status::stale_request, b""),
            frame(4, load, b"unexpected", status::bad_request, b""),
            frame(5, save, b"{", status::service_failure, b""),
            frame(6, save, br#"{"revision":99}"#, status::service_failure, b""),
            frame(7, load, b"", status::ok, saved),
        ],
    )?;
    // Construct the exact independent disk image, including body padding,
    // checksums and the immutable marker. Never inspect a live QEMU disk.
    let start = 33 * 512;
    expected[start..start + payload.len()].copy_from_slice(payload.as_bytes());
    let marker = &mut expected[39 * 512..40 * 512];
    marker[..8].copy_from_slice(b"ANMCSLT1");
    marker[8..16].copy_from_slice(&1u64.to_le_bytes());
    marker[16..20].copy_from_slice(&(payload.len() as u32).to_le_bytes());
    marker[20..24].copy_from_slice(&durable::crc32c(payload.as_bytes()).to_le_bytes());
    let checksum = durable::crc32c(&marker[..508]);
    marker[508..].copy_from_slice(&checksum.to_le_bytes());
    ensure(
        durable::bounded_file(&disk, media_bytes)? == expected,
        "unexpected first commit or guard damage",
    )?;

    // This valid object fits in a single frame. Repeatedly decoding its
    // sorted keys exhausts the NILData work budget before a reply is staged.
    let keys = (0..400u16)
        .map(|index| {
            format!(
                r#""{}{}":0"#,
                char::from(b'a' + (index / 20) as u8),
                char::from(b'a' + (index % 20) as u8)
            )
        })
        .collect::<Vec<_>>()
        .join(",");
    let nested = format!(
        r#"{{"threads":[{{"id":"b","title":"T","createdAt":1,"messages":[{{{keys}}}]}}]}}"#
    );
    let mut work_limit = frame(5, save, nested.as_bytes(), status::service_failure, b"");
    work_limit.refusal = ("nildata_limit", 1033);
    run(
        &evidence,
        "reopen",
        false,
        Some(payload.len()),
        &[
            frame(2, load, b"", status::ok, saved),
            frame(3, save, patch.as_bytes(), status::ok, saved),
            // A stale editor cannot delete a thread introduced at revision 1.
            frame(
                4,
                save,
                br#"{"revision":0,"threads":[]}"#,
                status::ok,
                saved,
            ),
            work_limit,
            frame(6, load, b"", status::ok, saved),
        ],
    )?;
    ensure(
        durable::bounded_file(&disk, media_bytes)? == expected,
        "reopen or no-op changed media",
    )?;
    run(
        &evidence,
        "legacy",
        true,
        None,
        &[frame(2, save, b"", status::unsupported, b"")],
    )?;
    ensure(
        durable::bounded_file(&disk, media_bytes)? == expected,
        "legacy client changed media",
    )?;
    println!(
        "conversation save and cold reopen verified ({} reply bytes), no-op and v3 isolation passed",
        saved.len()
    );
    Ok(())
}

struct transaction<'a> {
    id: u64,
    method: u32,
    proposal: &'a [u8],
    refusal: (&'static str, u64),
    expected: status,
    reply: &'a [u8],
}

fn frame<'a>(
    id: u64,
    method: u32,
    proposal: &'a [u8],
    expected: status,
    reply: &'a [u8],
) -> transaction<'a> {
    transaction {
        id,
        method,
        proposal,
        refusal: ("service", 15),
        expected,
        reply,
    }
}

#[cfg(unix)]
fn run(
    evidence: &Path,
    name: &str,
    legacy: bool,
    initial: Option<usize>,
    steps: &[transaction<'_>],
) -> Result<(), String> {
    let boot = evidence.join("boot.img");
    let disk = evidence.join("conversations.raw");
    let sockets = socket_directory(new_directory(Path::new("/tmp"), "anomalous-persistence")?);
    let channel = sockets.0.join("com2");
    let mut command = durable::command_with_disks(&boot, &disk, "96M")?;
    durable::firmware_file(
        &mut command,
        conversation::edition_fwcfg,
        &evidence.join(package_pin.file),
    )?;
    // QEMU waits for our COM2 connection before running any guest code.
    command
        .args(["-nic", "none", "-chardev"])
        .arg(format!(
            "socket,id=bridge,path={},server=on,wait=on",
            channel.display()
        ))
        .args(["-device", "isa-serial,chardev=bridge,index=1"]);
    let log = evidence.join(format!("{name}.log"));
    let (exit, transcript, mut bridge) =
        durable::run_configured_boot_with(&boot, command, &log, |child, deadline| {
            let mut bridge = connect(&channel, child, deadline)?;
            let mut ready = [0; wire::ready.len()];
            bridge.read_exact(&mut ready).map_err(|e| e.to_string())?;
            ensure(ready == wire::ready, "missing persistence COM2 readiness")?;
            let open = frame(1, wire::open_session, b"", status::session_opened, b"");
            let close = frame(8, wire::close_session, b"", status::session_closed, b"");
            for (index, step) in std::iter::once(&open)
                .chain(steps)
                .chain([&close])
                .enumerate()
            {
                step.exchange(&mut bridge, legacy)
                    .map_err(|e| format!("{name} frame {index}: {e}"))?;
            }
            Ok(bridge)
        })?;
    ensure(
        exit.code() == Some(qemu_success_status),
        format!("{name} guest failed ({exit})"),
    )?;
    bridge.deadline = Instant::now() + Duration::from_secs(1);
    ensure(
        bridge.read(&mut [0]).map_err(|e| e.to_string())? == 0,
        "trailing persistence reply bytes",
    )?;
    verify(&transcript, steps, initial, legacy)
}

impl transaction<'_> {
    fn reply_id(&self) -> u64 {
        if self.expected == status::bad_request {
            0
        } else {
            self.id
        }
    }

    fn exchange(&self, bridge: &mut (impl Read + Write), legacy: bool) -> Result<(), String> {
        let request =
            request::try_new(self.id, self.method).map_err(|e| format!("request: {e:?}"))?;
        let header = if legacy {
            request.encode_v3()
        } else if self.expected == status::bad_request {
            // Bad method/body pairing, but the frame is bounded and recoverable.
            let mut header = request.encode_v4();
            header[10..12].copy_from_slice(
                &((wire::request_bytes + self.proposal.len()) as u16).to_le_bytes(),
            );
            header
        } else {
            request
                .encode_v4_header(self.proposal.len())
                .map_err(|e| format!("request length: {e:?}"))?
        };
        bridge
            .write_all(&header)
            .and_then(|()| bridge.write_all(self.proposal))
            .map_err(|e| e.to_string())?;
        let expected = if legacy {
            wire::extended_reply::try_new(self.reply_id(), self.expected, self.reply)
                .map(|r| r.encode_header())
        } else {
            wire::persistence_reply::try_new(self.reply_id(), self.expected, self.reply)
                .map(|r| r.encode_header())
        }
        .map_err(|e| format!("expected reply: {e:?}"))?;
        let mut actual = [0; wire::extended_reply_header_bytes];
        bridge
            .read_exact(&mut actual)
            .map_err(|e| format!("read reply: {e}"))?;
        ensure(
            actual == expected,
            format!("reply header mismatch: {actual:?}, expected {expected:?}"),
        )?;
        let mut body = vec![0; self.reply.len()];
        bridge.read_exact(&mut body).map_err(|e| e.to_string())?;
        ensure(body == self.reply, "unexpected conversation body")
    }
}

fn verify_observation(
    row: &structured_record,
    name: &str,
    scenario: u64,
    bytes: Option<usize>,
) -> Result<(), String> {
    let seen = if scenario == 0 { None } else { bytes };
    let outcome = match (scenario, seen) {
        (0, _) => "unread",
        (_, None) => "absent",
        (_, Some(_)) => "present",
    };
    require_number(row, name, "scenario", scenario)?;
    require_number(row, name, "attempts", scenario)?;
    require_number(row, name, "source_reads", u64::from(seen.is_some()))?;
    require_number(row, name, "bytes", seen.unwrap_or_default() as u64)?;
    require_string(row, name, "outcome", outcome)
}

fn verify(
    transcript: &str,
    steps: &[transaction<'_>],
    mut current: Option<usize>,
    legacy: bool,
) -> Result<(), String> {
    const proposal_event: &str = "kernel.native_setup_bridge_test.proposal_state";
    const commit_event: &str = "kernel.native_setup_bridge_test.conversation_commit";
    ensure(
        !transcript.contains("Private synthetic draft."),
        "conversation payload leaked to COM1",
    )?;
    let (records, _) = parse_transcript(transcript)?;
    let mut rows = records[8..].iter();
    let mut next = |name: &str, id| -> Result<&structured_record, String> {
        let row = rows.next().ok_or_else(|| format!("missing {name}"))?;
        require_string(row, name, "event", name)?;
        require_number(row, name, "schema", 1)?;
        require_string(row, name, "level", "info")?;
        require_number(row, name, "request_id", id)?;
        Ok(row)
    };
    let opened = next(opened_event, 1)?;
    require_number(
        opened,
        opened_event,
        "frame_limit",
        wire::session_frame_limit as u64,
    )?;
    let (mut loads, mut saves, mut commits, mut published, mut reads) = (0, 0, 0, 0, 0);
    for step in steps {
        let id = step.reply_id();
        let method = if id == 0 { 0 } else { u64::from(step.method) };
        let runs = matches!(step.expected, status::ok | status::service_failure);
        let success = step.expected == status::ok;
        let save = step.method == wire::conversation_save;
        let ready = next(ready_event, id)?;
        require_number(ready, ready_event, "method", method)?;
        require_number(ready, ready_event, "code_pages", code_pages)?;
        require_number(ready, ready_event, "scenarios", 2 * u64::from(runs))?;
        if runs {
            let recover_reads = if current.is_some() { 9 } else { 15 };
            reads += recover_reads;
            for scenario in 0..=1 {
                let task = next(scenario_event, id)?;
                let (outcome, reason, instructions) = match (scenario, success) {
                    (0, _) => ("admission_refused", "manifest_ceiling", 0),
                    (_, false) => ("execution_refused", step.refusal.0, step.refusal.1),
                    (_, true) if !save && current.is_none() => ("returned", "none", 2659),
                    _ => ("returned", "none", 2656),
                };
                require_string(task, scenario_event, "status", outcome)?;
                require_string(task, scenario_event, "reason", reason)?;
                for (field, expected) in [
                    ("scenario", scenario),
                    ("method", method),
                    ("instructions", instructions),
                    ("edition_reads", 14),
                    ("edition_read_bytes", package_pin.bytes as u64),
                    ("console_writes", 0),
                    ("sector_reads", 0),
                    ("sector_writes", 0),
                    ("sector_flushes", 0),
                    ("reply_attempts", scenario * u64::from(success)),
                    ("replies_staged", scenario * u64::from(success)),
                    ("reply_bytes", scenario * step.reply.len() as u64),
                ] {
                    require_number(task, scenario_event, field, expected)?;
                }
                if scenario == 1 && success {
                    require_number(task, scenario_event, "result", 0)?;
                }
                for field in ["resources_restored", "authority_revoked", "source_released"] {
                    require_bool(task, scenario_event, field, true)?;
                }
                verify_observation(
                    next(conversation::state_event, id)?,
                    conversation::state_event,
                    scenario,
                    current,
                )?;
                if save {
                    verify_observation(
                        next(proposal_event, id)?,
                        proposal_event,
                        scenario,
                        Some(step.proposal.len()),
                    )?;
                }
            }
            let launch = 2 * (loads + saves);
            let grants = next(grants_event, id)?;
            for (field, expected) in [
                ("first_launch", launch),
                ("denied_edition_handle", 0x41 + launch),
                ("accepted_edition_handle", 0x42 + launch),
                ("denied_state_handle", 0x83 + launch),
                ("accepted_state_handle", 0x84 + launch),
            ] {
                require_number(grants, grants_event, field, expected)?;
            }
            loads += u64::from(!save);
            saves += u64::from(save);
            if save && success {
                // Both the replay and the obsolete deletion must be no-ops.
                let changed = current.is_none();
                let length = step
                    .reply
                    .strip_prefix(br#"{"ok":true,"result":"#)
                    .and_then(|body| body.strip_suffix(b"}"))
                    .ok_or("invalid conversation fixture envelope")?
                    .len();
                let commit = next(commit_event, id)?;
                require_bool(commit, commit_event, "changed", changed)?;
                require_bool(commit, commit_event, "verified", true)?;
                require_number(commit, commit_event, "bytes", length as u64)?;
                commits += u64::from(changed);
                reads += recover_reads + 9 * u64::from(changed);
                current = Some(length);
            }
        }
        published += u64::from(success);
        let passed = next(passed_event, id)?;
        for (field, expected) in [
            ("method", method),
            ("program_tasks", 2 * u64::from(runs)),
            ("reply_status", step.expected as u64),
            ("reply_bytes", step.reply.len() as u64),
            ("reply_publications", u64::from(success)),
        ] {
            require_number(passed, passed_event, field, expected)?;
        }
    }
    let end = next(end_event, 8)?;
    require_string(end, end_event, "termination", "closed")?;
    require_bool(end, end_event, "resources_restored", true)?;
    require_bool(end, end_event, "authority_revoked", true)?;
    for (field, expected) in [
        ("frames", steps.len() as u64 + 1),
        ("conversation_requests", loads),
        ("program_tasks", 2 * (loads + saves)),
        ("reply_publications", published),
        ("device_identifications", u64::from(!legacy)),
        ("sector_reads", reads),
        ("sector_writes", 7 * commits),
        ("sector_flushes", 2 * commits),
    ] {
        require_number(end, end_event, field, expected)?;
    }
    if !legacy {
        require_number(end, end_event, "save_requests", saves)?;
        require_number(end, end_event, "commits", commits)?;
    }
    ensure(
        rows.next().is_none(),
        "unexpected events after session close",
    )
}
