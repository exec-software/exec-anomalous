// Copyright (C) MMVIII - MMXXVI Execute Software. All rights reserved.
// SPDX-License-Identifier: MIT

//! Cold-boot oracle for the private native Enigma store proof. The host
//! constructs its expected disk images independently of the guest receipts.

use super::*;
use native_durable_smoke as durable;
use std::time::{SystemTime, UNIX_EPOCH};

pub(super) const feature: &str = "native_enigma_store_test";
const firmware: &str = "opt/anomalous-enigma-store";
const passed_event: &str = "kernel.native_enigma_store.passed";
const header_magic: &[u8; 8] = b"ANMENG01";
const publication_magic: &[u8; 8] = b"ANMEPUB1";
const media_bytes: usize = 1024 * 1024;
const sector_bytes: usize = 512;
const extent_start: usize = 32 * sector_bytes;
const extent_end: usize = 51 * sector_bytes;
const data_bytes: usize = 4096;

pub(super) fn verify_absent(symbols: &str, binary: &[u8]) -> Result<(), String> {
    if symbols.contains("native_enigma_store")
        || [
            firmware.as_bytes(),
            passed_event.as_bytes(),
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
    build_and_inspect_normal_image()?;
    // The pre-interrupt harness has its own boot path and disk. The cumulative
    // development image keeps the existing terminal profile selection.
    let image = build_image_with_context(&[feature], None)?;
    let directory = evidence_directory()?;
    let image_hash = durable::sha256(&image.path)?;
    let boot = directory.join("boot.img");
    durable::write_new(
        &boot,
        &fs::read(&image.path).map_err(|error| error.to_string())?,
    )?;
    if durable::sha256(&boot)? != image_hash {
        return Err("native Enigma store boot copy differed from the inspected image".into());
    }
    println!("Native Enigma store evidence at {}", directory.display());
    let result = prove(&directory, &boot);
    if durable::sha256(&image.path)? != image_hash {
        return Err("native Enigma store proof changed the inspected boot image".into());
    }
    result
}

fn evidence_directory() -> Result<PathBuf, String> {
    let parent = repository_root()?.join("build/native-enigma-store");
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

fn prove(directory: &Path, boot: &Path) -> Result<(), String> {
    let mut seed = [0; 8];
    File::open("/dev/urandom")
        .and_then(|mut source| source.read_exact(&mut seed))
        .map_err(|error| format!("read host proof seed: {error}"))?;
    if seed == [0; 8] {
        return Err("host proof seed must be nonzero".into());
    }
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

    let mut command = durable::command_with_disks(boot, disk, "96M")?;
    command.args(["-nic", "none"]);
    durable::firmware_file(&mut command, firmware, &input)?;
    let (status, transcript) = durable::run_configured_boot(boot, command, &serial)?;
    if status.code() != Some(qemu_success_status) {
        return Err(format!(
            "native Enigma store phase {phase} exited with {status}"
        ));
    }
    verify_transcript(&transcript, phase).map_err(|_| {
        format!("native Enigma store phase {phase} reported an unexpected serial receipt")
    })
}

fn verify_transcript(transcript: &str, phase: u64) -> Result<(), String> {
    let boot = no_device_boot::verify(transcript, false)?;
    let mut lines = boot.lines().skip(7);
    let line = lines.next().ok_or("Enigma store receipt missing")?;
    if lines.next().is_some() {
        return Err("Enigma store proof emitted unexpected serial records".into());
    }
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
    let record = json_parser::new(line).parse_record()?;
    require_control_header(&record, passed_event, &fields)?;
    let keys = supervised_renderer_canonical_fields(line)?;
    if !keys.starts_with(&["schema", "event", "level"]) || keys[3..] != fields {
        return Err("Enigma store receipt field order changed".into());
    }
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

#[cfg(test)]
mod tests {
    use super::*;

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
