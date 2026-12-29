//! Probe one virtio network function in a booted kernel.
//!
//! Every decision the probe makes is already settled by host tests over
//! synthetic configuration space. What those cannot establish is that the same
//! code reads a real device correctly, so this boots the kernel with a virtio
//! network function present and checks what it reported.
//!
//! The guest has no network stack, and this adds none. The device is attached
//! to a restricted user-mode backend so that nothing the guest could do would
//! reach the host or any network, which keeps the proof to what it claims: the
//! device was found and described, not spoken to.
use super::*;

pub(super) const feature: &str = "virtio_network_probe";
pub(super) const probe_event: &str = "kernel.virtio_network_probe.function";
pub(super) const transcript_byte_limit: usize = 1 << 16;

pub(super) fn build() -> Result<built_image, String> {
    let image = build_image_with_context(&[feature], None)?;
    println!(
        "Virtio network probe image inspected: {}",
        image.path.display()
    );
    Ok(image)
}

pub(super) fn smoke() -> Result<(), String> {
    let image = build()?;
    run_qemu_virtio_network_probe_smoke(&image.path)
}

/// Check the one record the probe emits.
///
/// The assertions are the properties any correct modern virtio device must
/// satisfy, not the particular numbers this version of QEMU happens to use. A
/// test pinned to those numbers would fail on an unrelated QEMU change while
/// still passing if the kernel read the fields in the wrong order.
pub(super) fn verify_transcript(transcript: &str) -> Result<(), String> {
    let mut seen = None;
    for (index, line) in transcript.lines().enumerate() {
        let line = line.trim();
        if line.is_empty() || !line.starts_with('{') {
            continue;
        }
        let record = json_parser::new(line).parse_record().map_err(|error| {
            format!("malformed structured record on line {}: {error}", index + 1)
        })?;
        let Some(event) = record_string(&record, "event") else {
            continue;
        };
        if event != probe_event {
            continue;
        }
        if seen.is_some() {
            return Err(format!("`{probe_event}` was reported more than once"));
        }
        seen = Some(record);
    }
    let record = seen.ok_or_else(|| format!("the transcript has no `{probe_event}`"))?;
    require_control_header(
        &record,
        probe_event,
        &[
            "found",
            "refusal",
            "refused_structure",
            "address",
            "common_base",
            "common_length",
            "notify_base",
            "notify_length",
            "notify_multiplier",
        ],
    )?;
    require_bool(&record, probe_event, "found", true)?;
    // A refusal alongside a function that was found would mean the kernel
    // reported two different answers in one record.
    require_string(&record, probe_event, "refusal", "")?;
    require_string(&record, probe_event, "refused_structure", "")?;

    let numbered = |field: &str| -> Result<u64, String> {
        record_u64(&record, field).ok_or_else(|| {
            format!("event `{probe_event}` has missing or invalid number field `{field}`")
        })
    };
    let address = numbered("address")?;
    let common_base = numbered("common_base")?;
    let common_length = numbered("common_length")?;
    let notify_base = numbered("notify_base")?;
    let notify_length = numbered("notify_length")?;
    let multiplier = numbered("notify_multiplier")?;

    for (name, value) in [
        ("address", address),
        ("common_base", common_base),
        ("common_length", common_length),
        ("notify_base", notify_base),
        ("notify_length", notify_length),
        // A multiplier of zero would send every queue's notification to one
        // address, so reading it as zero is indistinguishable from not
        // reading it at all.
        ("notify_multiplier", multiplier),
    ] {
        if value == 0 {
            return Err(format!("`{probe_event}` reported {name} as zero"));
        }
    }
    // Two structures sharing bytes would mean the offsets or the lengths were
    // read from the wrong place, which is the failure a correct-looking record
    // would otherwise hide.
    let common_end = common_base
        .checked_add(common_length)
        .ok_or("the common structure's end does not fit")?;
    let notify_end = notify_base
        .checked_add(notify_length)
        .ok_or("the notify structure's end does not fit")?;
    if common_base < notify_end && notify_base < common_end {
        return Err(format!(
            "the common structure [{common_base}, {common_end}) and the notify structure \
             [{notify_base}, {notify_end}) overlap"
        ));
    }
    println!(
        "Virtio network function verified: common at {common_base:#x} for {common_length:#x}, \
         notify at {notify_base:#x} for {notify_length:#x}, multiplier {multiplier}"
    );
    Ok(())
}
