// Copyright (C) MMVIII - MMXXVI Execute Software. All rights reserved.
// SPDX-License-Identifier: MIT

//! Cold-boot oracle for the private native Enigma store proof. The host
//! constructs its expected disk images independently of the guest receipts.

use super::*;
use native_durable_smoke as durable;
use std::time::{SystemTime, UNIX_EPOCH};

pub(super) const feature: &str = "native_enigma_store_test";
pub(super) const activation_feature: &str = "native_provider_activation_test";
const firmware: &str = "opt/anomalous-enigma-store";
const passed_event: &str = "kernel.native_enigma_store.passed";
const activation_event: &str = "kernel.native_provider_activation.passed";
const incarnation_bytes: usize = 16;
const header_magic: &[u8; 8] = b"ANMENG01";
const publication_magic: &[u8; 8] = b"ANMEPUB1";
const media_bytes: usize = 1024 * 1024;
const sector_bytes: usize = 512;
const extent_start: usize = 32 * sector_bytes;
const extent_end: usize = 51 * sector_bytes;
const data_bytes: usize = 4096;

pub(super) fn verify_absent(symbols: &str, binary: &[u8]) -> Result<(), String> {
    if symbols.contains("native_enigma_store")
        || symbols.contains("native_provider_activation")
        || [
            firmware.as_bytes(),
            passed_event.as_bytes(),
            activation_event.as_bytes(),
            header_magic,
            publication_magic,
        ]
        .iter()
        .any(|needle| binary.windows(needle.len()).any(|window| window == *needle))
    {
        return Err("normal image retained the native Enigma store proof".into());
    }
    Ok(())
}

pub(super) fn smoke() -> Result<(), String> {
    run_smoke(feature, "native-enigma-store", "Native Enigma store", prove)
}

pub(super) fn activation_smoke() -> Result<(), String> {
    run_smoke(
        activation_feature,
        "native-provider-activation",
        "Native provider activation",
        prove_activation,
    )
}

fn run_smoke(
    kernel_feature: &str,
    evidence: &str,
    title: &str,
    proof: fn(&Path, &Path) -> Result<(), String>,
) -> Result<(), String> {
    build_and_inspect_normal_image()?;
    // The pre-interrupt harness has its own boot path and disk. The cumulative
    // development image keeps the existing terminal profile selection.
    let image = build_image_with_context(&[kernel_feature], None)?;
    let directory = evidence_directory(evidence)?;
    let image_hash = durable::sha256(&image.path)?;
    let boot = directory.join("boot.img");
    durable::write_new(
        &boot,
        &fs::read(&image.path).map_err(|error| error.to_string())?,
    )?;
    if durable::sha256(&boot)? != image_hash {
        return Err(format!(
            "{title} boot copy differed from the inspected image"
        ));
    }
    println!("{title} evidence at {}", directory.display());
    let result = proof(&directory, &boot);
    if durable::sha256(&image.path)? != image_hash {
        return Err(format!("{title} proof changed the inspected boot image"));
    }
    result
}

fn evidence_directory(name: &str) -> Result<PathBuf, String> {
    let parent = repository_root()?.join("build").join(name);
    fs::create_dir_all(&parent).map_err(|error| error.to_string())?;
    let nonce = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map_err(|error| error.to_string())?
        .as_nanos();
    let directory = parent.join(format!("cold-proof-{nonce}-{}", std::process::id()));
    let mut builder = fs::DirBuilder::new();
    #[cfg(unix)]
    {
        use std::os::unix::fs::DirBuilderExt;

        builder.mode(0o700);
    }
    builder
        .create(&directory)
        .map_err(|error| error.to_string())?;
    Ok(directory)
}

fn proof_seed() -> Result<[u8; 8], String> {
    let mut seed = [0; 8];
    File::open("/dev/urandom")
        .and_then(|mut source| source.read_exact(&mut seed))
        .map_err(|error| format!("read host proof seed: {error}"))?;
    if seed == [0; 8] {
        return Err("host proof seed must be nonzero".into());
    }
    Ok(seed)
}

fn prove(directory: &Path, boot: &Path) -> Result<(), String> {
    let seed = proof_seed()?;
    let mut expected = provision();
    let disk = directory.join("store.img");
    durable::write_new(&disk, &expected)?;

    let first = payload(seed, 0x39);
    publish(&mut expected, 0, 1, &first);
    boot_phase(directory, boot, &disk, seed, 0)?;
    verify_disk(&disk, &expected, 0)?;

    let second = payload(seed, 0xa7);
    publish(&mut expected, 1, 2, &second);
    boot_phase(directory, boot, &disk, seed, 1)?;
    verify_disk(&disk, &expected, 1)?;

    boot_phase(directory, boot, &disk, seed, 2)?;
    verify_disk(&disk, &expected, 2)?;

    // The newest marker and the previous complete slot remain intact. A
    // reader that silently falls back to generation 1 fails this phase.
    let corrupt_disk = directory.join("corrupt-newest.img");
    let mut damaged = durable::bounded_file(&disk, media_bytes)?;
    damaged[slot_start(1) + data_bytes - 1] ^= 1;
    durable::write_new(&corrupt_disk, &damaged)?;
    boot_phase(directory, boot, &corrupt_disk, seed, 3)?;
    verify_disk(&corrupt_disk, &damaged, 3)?;
    verify_disk(&disk, &expected, 3)?;

    println!(
        "Native Enigma store proof verified both 4096-byte generations, cold recovery after an uncertain reply, refusal of corrupt newest data, and unchanged outside sectors."
    );
    Ok(())
}

fn prove_activation(directory: &Path, boot: &Path) -> Result<(), String> {
    let seed = proof_seed()?;
    let mut expected = provision();
    let disk = directory.join("store.img");
    durable::write_new(&disk, &expected)?;

    publish(&mut expected, 0, 1, &payload(seed, 0x39));
    boot_phase(directory, boot, &disk, seed, 0)?;
    verify_disk(&disk, &expected, 0)?;

    for (phase, generation) in [(4, 2), (5, 2), (6, 3), (7, 4)] {
        boot_phase(directory, boot, &disk, seed, phase)?;
        if phase == 5 {
            verify_disk(&disk, &expected, phase)?;
        } else {
            let actual = durable::bounded_file(&disk, media_bytes)?;
            verify_activation_media(&actual, &mut expected, generation, phase)?;
        }
    }

    println!(
        "Native provider activation proof verified fresh incarnation publication, unchanged media without entropy, quarantine on uncertain publication, and activation after cold recovery."
    );
    Ok(())
}

fn verify_activation_media(
    actual: &[u8],
    expected: &mut [u8],
    generation: u64,
    phase: u64,
) -> Result<(), String> {
    if actual.len() != media_bytes {
        return Err(format!(
            "Enigma store phase {phase} changed the disk length"
        ));
    }
    let slot = usize::from(generation.is_multiple_of(2));
    let predecessor = slot_start(slot ^ 1);
    let publication = slot_start(slot);

    // Only the new incarnation is supplied by the guest. Reconstruct the
    // rest of the body and marker from the verified predecessor and compare
    // the whole disk, including the inactive slot and guards. Do not report
    // either incarnation or any checksum derived from it.
    let incarnation = &actual[publication..publication + incarnation_bytes];
    let mut data = [0; data_bytes];
    data.copy_from_slice(&expected[predecessor..predecessor + data_bytes]);
    if incarnation == &data[..incarnation_bytes] {
        return Err(format!(
            "Enigma store phase {phase} reused the previous incarnation"
        ));
    }
    data[..incarnation_bytes].copy_from_slice(incarnation);
    publish(expected, slot, generation, &data);
    verify_media(actual, expected, phase)
}

fn provision() -> Vec<u8> {
    let mut disk = (0..media_bytes)
        .map(|index| ((index * 37) ^ (index >> 9) ^ 0xa7) as u8)
        .collect::<Vec<_>>();
    disk[extent_start..extent_end].fill(0);
    disk[extent_start..extent_start + 8].copy_from_slice(header_magic);
    disk
}

fn payload(seed: [u8; 8], tag: u8) -> [u8; data_bytes] {
    std::array::from_fn(|index| {
        (seed[index % 8] ^ (((index * 31) ^ (index >> 5)) as u8)).wrapping_add(tag)
    })
}

fn slot_start(slot: usize) -> usize {
    extent_start + sector_bytes + slot * (data_bytes + sector_bytes)
}

fn publish(disk: &mut [u8], slot: usize, generation: u64, data: &[u8; data_bytes]) {
    let start = slot_start(slot);
    disk[start..start + data_bytes].copy_from_slice(data);
    let mut marker = [0; sector_bytes];
    marker[..8].copy_from_slice(publication_magic);
    marker[8..16].copy_from_slice(&generation.to_le_bytes());
    marker[16..20].copy_from_slice(&(data_bytes as u32).to_le_bytes());
    marker[20..24].copy_from_slice(&durable::crc32c(data).to_le_bytes());
    let checksum = durable::crc32c(&marker[..508]);
    marker[508..].copy_from_slice(&checksum.to_le_bytes());
    disk[start + data_bytes..start + data_bytes + sector_bytes].copy_from_slice(&marker);
}

fn verify_disk(disk: &Path, expected: &[u8], phase: u64) -> Result<(), String> {
    let actual = durable::bounded_file(disk, media_bytes)?;
    verify_media(&actual, expected, phase)
}

fn verify_media(actual: &[u8], expected: &[u8], phase: u64) -> Result<(), String> {
    if actual.len() != media_bytes {
        return Err(format!(
            "Enigma store phase {phase} changed the disk length"
        ));
    }
    if actual[..extent_start] != expected[..extent_start]
        || actual[extent_end..] != expected[extent_end..]
    {
        return Err(format!(
            "Enigma store phase {phase} changed bytes outside its extent"
        ));
    }
    if actual[extent_start..extent_end] != expected[extent_start..extent_end] {
        return Err(format!(
            "Enigma store phase {phase} differed from the independently encoded extent"
        ));
    }
    Ok(())
}

fn boot_phase(
    directory: &Path,
    boot: &Path,
    disk: &Path,
    seed: [u8; 8],
    phase: u64,
) -> Result<(), String> {
    let input = directory.join(format!("phase-{phase}.input"));
    let serial = directory.join(format!("phase-{phase}.serial.log"));
    let mut wire = [0; 24];
    wire[..4].copy_from_slice(b"ANES");
    wire[4..8].copy_from_slice(&1u32.to_le_bytes());
    wire[8..16].copy_from_slice(&phase.to_le_bytes());
    wire[16..24].copy_from_slice(&seed);
    durable::write_new(&input, &wire)?;

    let mut command = match phase {
        4..=7 => {
            let cpu = if phase == 5 {
                "Nehalem,-rdrand"
            } else {
                "Nehalem,+rdrand"
            };
            let mut command = durable::command_with_disks_and_cpu(boot, disk, "96M", cpu)?;
            command.args(["-accel", "tcg"]);
            command
        }
        _ => durable::command_with_disks(boot, disk, "96M")?,
    };
    command.args(["-nic", "none"]);
    durable::firmware_file(&mut command, firmware, &input)?;
    let (status, transcript) = durable::run_configured_boot(boot, command, &serial)?;
    if status.code() != Some(qemu_success_status) {
        return Err(format!(
            "native Enigma store phase {phase} exited with {status}"
        ));
    }
    let result = if phase < 4 {
        verify_transcript(&transcript, phase)
    } else {
        verify_activation_transcript(&transcript, phase)
    };
    result.map_err(|_| {
        format!("native Enigma store phase {phase} reported an unexpected serial receipt")
    })
}

fn read_receipt(
    transcript: &str,
    event: &str,
    fields: &[&str],
) -> Result<structured_record, String> {
    let boot = no_device_boot::verify(transcript, false)?;
    let mut lines = boot.lines().skip(7);
    let line = lines.next().ok_or("Enigma store receipt missing")?;
    if lines.next().is_some() {
        return Err("Enigma store proof emitted unexpected serial records".into());
    }
    let record = json_parser::new(line).parse_record()?;
    require_control_header(&record, event, fields)?;
    let keys = supervised_renderer_canonical_fields(line)?;
    if !keys.starts_with(&["schema", "event", "level"]) || keys[3..] != *fields {
        return Err("Enigma store receipt field order changed".into());
    }
    Ok(record)
}

fn verify_transcript(transcript: &str, phase: u64) -> Result<(), String> {
    let fields = [
        "phase",
        "generation",
        "bytes",
        "state",
        "stale_refused",
        "quarantined",
        "writes",
        "flushes",
    ];
    let record = read_receipt(transcript, passed_event, &fields)?;
    let (generation, bytes, state, stale, quarantine, writes, flushes) = match phase {
        0 => (1, 4096, "committed", true, false, 9, 2),
        1 => (1, 4096, "outcome_unknown", false, true, 9, 2),
        2 => (2, 4096, "recovered", false, false, 0, 0),
        3 => (0, 0, "corrupt_refused", false, false, 0, 0),
        _ => return Err("unsupported Enigma store boot phase".into()),
    };
    for (key, value) in [
        ("phase", phase),
        ("generation", generation),
        ("bytes", bytes),
        ("writes", writes),
        ("flushes", flushes),
    ] {
        require_number(&record, passed_event, key, value)?;
    }
    require_string(&record, passed_event, "state", state)?;
    require_bool(&record, passed_event, "stale_refused", stale)?;
    require_bool(&record, passed_event, "quarantined", quarantine)
}

fn verify_activation_transcript(transcript: &str, phase: u64) -> Result<(), String> {
    let fields = [
        "phase",
        "generation",
        "state",
        "activated",
        "stale_refused",
        "quarantined",
        "writes",
        "flushes",
    ];
    let record = read_receipt(transcript, activation_event, &fields)?;
    let (generation, state, activated, stale, quarantine, writes, flushes) = match phase {
        4 => (2, "activated", true, true, false, 9, 2),
        5 => (2, "entropy_unavailable", false, false, false, 0, 0),
        6 => (2, "outcome_unknown", false, false, true, 9, 2),
        7 => (4, "activated", true, false, false, 9, 2),
        _ => return Err("unsupported provider activation boot phase".into()),
    };
    for (key, value) in [
        ("phase", phase),
        ("generation", generation),
        ("writes", writes),
        ("flushes", flushes),
    ] {
        require_number(&record, activation_event, key, value)?;
    }
    for (key, value) in [
        ("activated", activated),
        ("stale_refused", stale),
        ("quarantined", quarantine),
    ] {
        require_bool(&record, activation_event, key, value)?;
    }
    require_string(&record, activation_event, "state", state)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn activation_receipt_refuses_a_claim_after_uncertainty_and_extra_data() {
        use std::fmt::Write;

        let mut boot = String::new();
        for (index, event) in expected_interrupt_serial_events[..7].iter().enumerate() {
            if index == 5 {
                boot.push_str(concat!(
                    r#"{"schema":1,"event":"kernel.network_device","level":"info","opened":false,"refusal":"absent","mac":"00:00:00:00:00:00","buffers":0,"kept":false}"#,
                    "\n"
                ));
            }
            writeln!(boot, r#"{{"event":"{event}"}}"#).unwrap();
        }
        let receipt = concat!(
            r#"{"schema":1,"event":"kernel.native_provider_activation.passed","level":"info","phase":6,"generation":2,"state":"outcome_unknown","activated":false,"stale_refused":false,"quarantined":true,"writes":9,"flushes":2}"#,
            "\n"
        );
        assert!(verify_activation_transcript(&format!("{boot}{receipt}"), 6).is_ok());
        let premature_activation = receipt.replace(r#""activated":false"#, r#""activated":true"#);
        assert!(verify_activation_transcript(&format!("{boot}{premature_activation}"), 6).is_err());
        let extra_data = receipt.replace('}', r#","incarnation":"unexpected"}"#);
        assert!(verify_activation_transcript(&format!("{boot}{extra_data}"), 6).is_err());
    }

    #[test]
    fn activation_oracle_accepts_only_the_new_incarnation_and_its_publication() {
        let mut expected = provision();
        let old = payload(*b"fixture!", 0x39);
        publish(&mut expected, 0, 1, &old);

        let mut unchanged_incarnation = expected.clone();
        publish(&mut unchanged_incarnation, 1, 2, &old);
        assert!(
            verify_activation_media(&unchanged_incarnation, &mut expected.clone(), 2, 4)
                .unwrap_err()
                .contains("reused the previous incarnation")
        );

        let mut changed = old;
        changed[..incarnation_bytes].fill(0xda);
        let mut actual = expected.clone();
        publish(&mut actual, 1, 2, &changed);
        let mut reconstructed = expected.clone();
        assert!(verify_activation_media(&actual, &mut reconstructed, 2, 4).is_ok());
        assert!(verify_media(&actual, &reconstructed, 4).is_ok());

        let mut bad_marker = actual.clone();
        bad_marker[extent_end - 1] ^= 1;
        assert!(verify_activation_media(&bad_marker, &mut expected.clone(), 2, 4).is_err());
        let mut bad_guard = actual.clone();
        bad_guard[extent_end] ^= 1;
        assert!(verify_activation_media(&bad_guard, &mut expected.clone(), 2, 4).is_err());
        changed[incarnation_bytes] ^= 1;
        publish(&mut actual, 1, 2, &changed);
        assert!(verify_activation_media(&actual, &mut expected, 2, 4).is_err());
    }

    #[test]
    fn exact_disk_oracle_rejects_another_checksummed_snapshot_and_changed_guards() {
        let mut expected = provision();
        let seed = *b"fixture!";
        publish(&mut expected, 0, 1, &payload(seed, 0x39));
        publish(&mut expected, 1, 2, &payload(seed, 0xa7));
        assert!(verify_media(&expected, &expected, 2).is_ok());

        let mut other = expected.clone();
        publish(&mut other, 1, 2, &payload(*b"another!", 0xa7));
        assert!(
            verify_media(&other, &expected, 2)
                .unwrap_err()
                .contains("independently encoded extent")
        );

        let mut damaged = expected.clone();
        damaged[extent_end] ^= 1;
        assert!(
            verify_media(&damaged, &expected, 2)
                .unwrap_err()
                .contains("outside its extent")
        );
        assert!(
            verify_media(&damaged[..media_bytes - 1], &expected, 2)
                .unwrap_err()
                .contains("disk length")
        );
    }
}
