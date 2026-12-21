//! End-to-end v5 proof. Exercise the separately pinned Matrix save edition,
//! both publication slots and a cold reopen without a firmware state seed.
use super::*;
use anomalous_native_runtime::execution_report::{self, report};
use conversation_preferences_proof::fixtures::package as reader;
use native_setup_state_smoke::pinned_input;
use persistence::{frame, proof, run};

pub(crate) const feature: &str = "native_renderer_baseline_test";
pub(crate) const code_pages: u64 = 50;
pub(super) const save_fwcfg: &str = "opt/anomalous-renderer-save";
pub(super) const package: pinned_input = pinned_input {
    file: "save.re",
    bytes: 129_328,
    sha256: "6aad5a4bfc0ebd9e7253b95e199e55e360fc0c54221b0c27d6aea394e604e723",
};

pub(crate) fn build() -> Result<built_image, String> {
    let image = build_image_with_context(&[feature], None)?;
    println!(
        "native renderer baseline image inspected: {}",
        image.path.display()
    );
    Ok(image)
}

#[cfg(not(unix))]
pub(crate) fn smoke(_full_residency: bool) -> Result<(), String> {
    Err("native renderer baseline smoke requires Unix sockets".into())
}

#[cfg(unix)]
pub(crate) fn smoke(full_residency: bool) -> Result<(), String> {
    preference_proof::run_proof(
        "native renderer baseline",
        "ANOMALOUS_NATIVE_RENDERER_BASELINE_FIXTURES",
        move |fixtures| {
            let load = reader.read(fixtures)?;
            let save = package.read(fixtures)?;
            let mut image = build()?;
            if full_residency {
                let capacity = owned_resident_limit - kernel_load_address;
                let padding = capacity
                    .checked_sub(image.manifest.kernel_memory_size)
                    .ok_or("baseline exceeds the resident mapping")?;
                image = build_image_with_layout(&[feature], None, Some(padding))?;
                ensure(
                    image.manifest.kernel_memory_size == capacity
                        && image.manifest.kernel.file_size > 1024 * 1024
                        && native_resident_table_frames(&image)? == 2,
                    "renderer proof did not reach the last supervisor page with both tables",
                )?;
                println!(
                    "Full resident renderer image inspected: {}",
                    image.path.display()
                );
            }
            let table_frames = bridge_table_frames(&image)?;
            let base = repository_root()?.join("build/native-renderer-baseline");
            let evidence = new_directory(&base, "baseline-proof")?;
            println!(
                "native renderer baseline private evidence retained at {}",
                evidence.display()
            );
            write_artifact(&evidence.join(reader.file), &load)?;
            write_artifact(&evidence.join(package.file), &save)?;
            write_artifact(
                &evidence.join("boot.img"),
                &fs::read(image.path).map_err(|e| e.to_string())?,
            )?;
            prove(&evidence, table_frames)
        },
    )
}

#[cfg(unix)]
fn prove(evidence: &Path, table_frames: u64) -> Result<(), String> {
    use wire::{conversation_load as load, conversation_save as save};
    let profile = proof::baseline;
    let disk = evidence.join("conversations.raw");
    let mut expected = profile.provision();
    write_artifact(&disk, &expected)?;

    // Independently spell the expected canonical document. The reconciler
    // must sort keys, scope the thread revision and remove workspaceBinding.
    let empty = br#"{"ok":true,"result":{"activeThreadId":null,"drafts":{},"pinned":[],"revision":0,"threads":[],"version":1}}"#;
    let draft = "Private synthetic draft. ".repeat(170);
    let patch = format!(
        r#"{{"threads":[{{"id":"a","title":"Notes","createdAt":1,"messages":[],"workspaceBinding":"untrusted"}}],"activeThreadId":"a","drafts":{{"a":{{"text":"{draft}","attachments":[]}}}}}}"#
    );
    let document = |text: &str, revision: u64| {
        format!(
            r#"{{"activeThreadId":"a","drafts":{{"a":{{"attachments":[],"text":"{text}"}}}},"pinned":[],"revision":{revision},"threads":[{{"createdAt":1,"id":"a","messages":[],"revision":1,"title":"Notes"}}],"version":1}}"#
        )
    };
    let first = document(&draft, 1);
    let first_reply = format!(r#"{{"ok":true,"result":{first}}}"#);
    let saved = first_reply.as_bytes();
    ensure(
        patch.len() > 4096
            && first.len() > 4096
            && saved.len() <= wire::maximum_baseline_body_bytes,
        "expected a multi-page v5 save and response",
    )?;

    // Pinned profile-61 instruction counts come from independent host Matrix
    // execution on these exact inputs. Rejected proposals return application
    // result 42 and never stage a document or receive a commit.
    run(
        profile,
        table_frames,
        evidence,
        "save",
        false,
        None,
        &[
            frame(2, load, b"", status::ok, empty),
            frame(3, save, patch.as_bytes(), status::ok, saved).matrix(16_887),
            frame(3, save, br#"{"threads":[]}"#, status::stale_request, b""),
            frame(4, load, b"unexpected", status::bad_request, b""),
            frame(5, save, b"{", status::service_failure, b"").matrix(2_720),
            frame(6, save, br#"{"revision":99}"#, status::service_failure, b"").matrix(4_623),
            frame(7, load, b"", status::ok, saved),
        ],
    )?;
    profile.publish(&mut expected, 1, first.as_bytes());
    ensure(
        durable::bounded_file(&disk, media_bytes)? == expected,
        "baseline first commit or guard mismatch",
    )?;

    // Neither a byte-identical replay nor an older editor deleting the new
    // thread can replace it. A current draft edit must publish generation 2.
    let second = document("replaced", 2);
    let second_reply = format!(r#"{{"ok":true,"result":{second}}}"#);
    let replaced = second_reply.as_bytes();
    let update = br#"{"revision":1,"drafts":{"a":{"text":"replaced","attachments":[]}}}"#;
    run(
        profile,
        table_frames,
        evidence,
        "replace",
        false,
        Some(first.as_bytes()),
        &[
            frame(2, load, b"", status::ok, saved),
            frame(3, save, patch.as_bytes(), status::ok, saved).matrix(19_979),
            frame(
                4,
                save,
                br#"{"revision":0,"threads":[]}"#,
                status::ok,
                saved,
            )
            .matrix(16_411),
            frame(5, save, update, status::ok, replaced).matrix(22_287),
            frame(6, load, b"", status::ok, replaced),
        ],
    )?;
    profile.publish(&mut expected, 2, second.as_bytes());
    ensure(
        durable::bounded_file(&disk, media_bytes)? == expected,
        "baseline replacement or guard mismatch",
    )?;
    // A bounded proposal can expand into a document one byte too large.
    // The guest must report the profile-61 output limit and keep revision 2
    // readable without any publication, even on a cold start.
    let too_long = "x".repeat(16_364 - document("", 3).len());
    let oversize =
        format!(r#"{{"drafts":{{"a":{{"attachments":[],"text":"{too_long}"}}}},"revision":2}}"#);
    ensure(
        document(&too_long, 3).len() == execution_report::save_output_budget as usize + 1
            && oversize.len() <= wire::maximum_baseline_body_bytes,
        "expected an in-frame proposal with a one-byte output overrun",
    )?;
    run(
        profile,
        table_frames,
        evidence,
        "reopen",
        false,
        Some(second.as_bytes()),
        &[
            frame(2, load, b"", status::ok, replaced),
            frame(3, save, oversize.as_bytes(), status::service_failure, b"")
                .matrix_output_limit(22_283),
            frame(4, load, b"", status::ok, replaced),
        ],
    )?;
    run(
        profile,
        table_frames,
        evidence,
        "legacy",
        true,
        None,
        &[frame(2, save, b"", status::unsupported, b"")],
    )?;
    ensure(
        durable::bounded_file(&disk, media_bytes)? == expected,
        "baseline reopen or legacy client changed media",
    )?;
    println!(
        "native Matrix save verified ({} reply bytes), both slots, no-op, refusal, cold reopen and v3 isolation passed",
        saved.len()
    );
    Ok(())
}

pub(super) fn verify_layout(row: &structured_record) -> Result<(), String> {
    for (field, value) in [
        ("program_pages", code_pages),
        ("arena_pages", 480),
        ("arena_bytes", 480 * 4096),
        ("stack_pages", 320),
        ("stack_bytes", 320 * 4096),
        ("data_frames", code_pages + 480 + 320 + 6),
    ] {
        require_number(row, ready_event, field, value)?;
    }
    Ok(())
}

pub(super) fn verify_report(
    row: &structured_record,
    scenario: u64,
    instructions: u64,
    success: bool,
    staged: usize,
    output_limit: bool,
) -> Result<(), String> {
    let encoded = required_string(row, scenario_event, "report_hex")?;
    let mut bytes = [0; execution_report::report_bytes];
    ensure(
        encoded.len() == 2 * bytes.len() && encoded.is_ascii(),
        "invalid Matrix report length",
    )?;
    for (byte, pair) in bytes.iter_mut().zip(encoded.as_bytes().chunks_exact(2)) {
        *byte = u8::from_str_radix(str::from_utf8(pair).map_err(|e| e.to_string())?, 16)
            .map_err(|e| format!("invalid Matrix report hex: {e}"))?;
    }
    let value = report::decode_save(&bytes).map_err(|_| "invalid Matrix save report")?;
    let admitted = scenario == 1;
    let result = (admitted && !output_limit).then_some(if success { 0 } else { 42 });
    if let Some(expected) = result {
        require_number(row, scenario_event, "result", expected)?;
    } else {
        ensure(
            matches!(row.get("result"), Some(json_scalar::null)),
            "refused Matrix task exposed a result",
        )?;
    }
    let identity = "608d142feda0c2f7be03133ccded34d7062aaf4cd8c53dc3625a32e89f359113";
    ensure(
        value.fuel() == 524_288
            && value.ceiling() == scenario
            && value.required_services() == scenario
            && value.granted_services() == scenario
            && value.read_calls() == package.bytes.div_ceil(4096) as u64
            && value.image_length() == package.bytes as u64
            && value.instructions() == instructions
            && value.console_bytes() == scenario * staged as u64
            && value.result() == result.map(|n| n as i64)
            && if admitted {
                let terminal = if output_limit {
                    value.status() == execution_report::status::execution_refused
                        && value.reason() == execution_report::reason::output_limit
                } else {
                    value.status() == execution_report::status::returned
                };
                terminal
                    && value.edition_length() == 129_105
                    && &encoded[2 * execution_report::offset::identity..] == identity
            } else {
                value.status() == execution_report::status::admission_refused
                    && value.reason() == execution_report::reason::ceiling
            },
        "unexpected profile-61 fuel, authority, identity or execution result",
    )
}
