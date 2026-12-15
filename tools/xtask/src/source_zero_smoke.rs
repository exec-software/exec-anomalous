//! Controlled mixed replacement/population proof, separate from Linux policy.
use super::*;
use source_write_artifact as artifact;
use source_write_smoke::{physical, words};

pub(super) const feature: &str = "source_mapping_zero_test";
pub(super) const transcript_byte_limit: usize = source_write_smoke::transcript_byte_limit;
pub(super) const mapping_event: &str = "kernel.source_mapping_zero_test.mapping";

pub(super) fn selected(features: &[&str]) -> bool {
    features.contains(&feature) && !source_write_smoke::higher_priority(features)
}

pub(super) fn build() -> Result<built_image, String> {
    let image = build_image_with_context(&[feature], None)?;
    println!(
        "Controlled anonymous mapping image inspected: {}",
        image.path.display()
    );
    Ok(image)
}

pub(super) fn smoke() -> Result<(), String> {
    source_write_smoke::smoke_zero()
}

pub(super) fn verify_transcript(transcript: &str) -> Result<(), String> {
    source_write_smoke::verify_zero_transcript(transcript)
}

pub(super) fn verify_mapping(
    record: &structured_record,
    previous_ready: &[u64; 20],
    previous_terminal: &[u64; 20],
    caller: u64,
    candidate: u64,
    source_hash: u64,
    destination_hash: u64,
) -> Result<u64, String> {
    require_control_header(
        record,
        mapping_event,
        &[
            "scenario",
            "sequence",
            "write_epoch",
            "epoch",
            "caller_root",
            "candidate_root",
            "base",
            "byte_length",
            "rounded_byte_length",
            "confirmed_pages",
            "replaced_pages",
            "newly_populated_pages",
            "fresh_physical_base",
            "snapshot_physical_base",
            "verified_zero_bytes",
            "verified_snapshot_bytes",
            "verified_source_bytes",
            "source_fnv64",
            "original_destination_fnv64",
            "invalidations",
            "committed",
            "copy_roundtrip",
            "first_byte",
            "last_byte",
            "correlation_hex",
            "addresses_hex",
            "paths_ready_hex",
        ],
    )?;
    for (field, expected) in [
        ("scenario", 2),
        ("sequence", 4),
        ("write_epoch", 2),
        ("epoch", 3),
        ("caller_root", caller),
        ("candidate_root", candidate),
        ("base", artifact::zero_base),
        ("byte_length", artifact::zero_byte_length),
        ("rounded_byte_length", artifact::zero_rounded_length),
        ("confirmed_pages", 13),
        ("replaced_pages", 2),
        ("newly_populated_pages", 11),
        ("verified_zero_bytes", artifact::zero_rounded_length),
        ("verified_snapshot_bytes", artifact::rw_length),
        ("verified_source_bytes", artifact::zero_source_length),
        ("source_fnv64", source_hash),
        ("original_destination_fnv64", destination_hash),
        ("invalidations", 2),
        ("first_byte", u64::from(artifact::zero_first_byte)),
        ("last_byte", u64::from(artifact::zero_last_byte)),
    ] {
        require_number(record, mapping_event, field, expected)?;
    }
    for field in ["committed", "copy_roundtrip"] {
        require_bool(record, mapping_event, field, true)?;
    }
    if words::<4>(record, mapping_event, "correlation_hex")? != [1, 0, 7, 8] {
        return Err("anonymous mapping has an unrelated reply correlation".into());
    }
    if words::<6>(record, mapping_event, "addresses_hex")?
        != [
            artifact::rx_base,
            artifact::rw_base,
            artifact::zero_base,
            artifact::zero_base + 4096,
            artifact::zero_base + 8192,
            artifact::zero_base + artifact::zero_rounded_length - 4096,
        ]
    {
        return Err("anonymous mapping samples miss prior and mixed-transition boundaries".into());
    }

    let fresh = required_number(record, mapping_event, "fresh_physical_base")?;
    let snapshot = required_number(record, mapping_event, "snapshot_physical_base")?;
    let paths = words::<24>(record, mapping_event, "paths_ready_hex")?;
    verify_physical_ranges(previous_ready, caller, candidate, fresh, snapshot)?;
    verify_ready_paths(&paths, previous_ready, previous_terminal, fresh)?;
    Ok(fresh)
}

fn verify_physical_ranges(
    previous_ready: &[u64; 20],
    caller: u64,
    candidate: u64,
    fresh: u64,
    snapshot: u64,
) -> Result<(), String> {
    const address_mask: u64 = 0x000f_ffff_ffff_f000;
    let ranges = [
        (caller, 4096),
        (candidate, 4096),
        (previous_ready[0] & address_mask, 4096),
        (previous_ready[1] & address_mask, 4096),
        (previous_ready[2] & address_mask, 4096),
        (
            previous_ready[3] & address_mask,
            artifact::zero_source_length,
        ),
        (fresh, artifact::zero_rounded_length),
        (snapshot, artifact::rw_length),
    ];
    for (i, (base, length)) in ranges.into_iter().enumerate() {
        if !physical(base)
            || base + length > memory_address_limit
            || ranges[..i]
                .iter()
                .any(|(other, bytes)| base < other + bytes && *other < base + length)
        {
            return Err("anonymous backing/snapshot aliases retained lease or leaves RAM".into());
        }
    }
    Ok(())
}

fn verify_ready_paths(
    paths: &[u64; 24],
    previous_ready: &[u64; 20],
    previous_terminal: &[u64; 20],
    fresh: u64,
) -> Result<(), String> {
    const accessed: u64 = 1 << 5;
    const dirty: u64 = 1 << 6;
    const nx: u64 = 1 << 63;
    for path in paths.chunks_exact(4) {
        for (word, earlier) in path[..3].iter().zip(&previous_ready[..3]) {
            if word & !accessed != earlier & !accessed {
                return Err("anonymous mapping changed a retained ancestor".into());
            }
        }
        if path[..3] != paths[..3] {
            return Err("anonymous mapping leaves disagree on retained ancestry".into());
        }
    }
    if paths[3] != (previous_ready[7] | accessed)
        || paths[7] != (previous_ready[11] | accessed | dirty)
    {
        return Err("anonymous mapping disturbed earlier RX/RW leaves".into());
    }
    for (sample, offset) in [0, 4096, 8192, artifact::zero_rounded_length - 4096]
        .into_iter()
        .enumerate()
    {
        let expected = (fresh + offset) | nx | 0x207;
        if paths[(sample + 2) * 4 + 3] != expected {
            return Err(
                "anonymous ready leaf has wrong backing, rights or early Accessed/Dirty".into(),
            );
        }
    }
    if previous_terminal[19] != paths[11] | accessed | dirty {
        return Err("anonymous first leaf lacks terminal CPL3 Accessed/Dirty evidence".into());
    }
    Ok(())
}
