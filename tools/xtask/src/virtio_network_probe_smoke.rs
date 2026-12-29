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
            "decode_enabled_here",
            "handshake_refusal",
            "agreed_features",
            "status",
            "bus_master_on",
            "queue_size",
            "queue_total_length",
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
    // The handshake must have completed, because a refusal here means the
    // device was reached and then declined to agree, which is a different and
    // worse outcome than not finding it at all.
    require_string(&record, probe_event, "handshake_refusal", "")?;
    let agreed = numbered("agreed_features")?;
    let status = numbered("status")?;

    // Feature bit 32 is how both sides say they speak the current
    // specification. Without it the agreement is for the legacy layout, which
    // is not what was negotiated.
    const version_1: u64 = 1 << 32;
    if agreed & version_1 == 0 {
        return Err(format!(
            "`{probe_event}` agreed {agreed:#x}, which does not include feature bit 32"
        ));
    }
    // The MAC feature lives in the lower half, so agreeing both it and bit 32
    // is what shows each half of the feature set was read and written.
    const network_mac: u64 = 1 << 5;
    if agreed & network_mac == 0 {
        return Err(format!(
            "`{probe_event}` agreed {agreed:#x}, which does not include the MAC feature; \
             the lower half of the feature set may not have been read"
        ));
    }
    // ACKNOWLEDGE, DRIVER and FEATURES_OK, and not DRIVER_OK: the device has
    // been agreed with, not put to use.
    const acknowledge: u64 = 1;
    const driver: u64 = 2;
    const driver_ok: u64 = 4;
    const features_ok: u64 = 8;
    const failed: u64 = 128;
    if status & (acknowledge | driver | features_ok) != (acknowledge | driver | features_ok) {
        return Err(format!(
            "`{probe_event}` left the device at status {status:#x}; expected acknowledge, \
             driver and features_ok"
        ));
    }
    if status & driver_ok != 0 {
        return Err(format!(
            "`{probe_event}` set driver_ok at status {status:#x}, claiming the driver was \
             ready before any queue existed"
        ));
    }
    if status & failed != 0 {
        return Err(format!(
            "`{probe_event}` left the device failed at status {status:#x}"
        ));
    }
    // Nothing here grants a device the means to reach host memory.
    if record_bool(&record, "bus_master_on") == Some(true) {
        return Err(format!(
            "`{probe_event}` reports the device bus mastering, which this probe must \
             never enable"
        ));
    }
    // The queue size comes from the device, so it must be a power of two the
    // specification allows; a zero would mean the register was never read.
    let queue_size = numbered("queue_size")?;
    let queue_total = numbered("queue_total_length")?;
    if queue_size == 0 || !queue_size.is_power_of_two() || queue_size > 1 << 15 {
        return Err(format!(
            "`{probe_event}` reported queue_size {queue_size}, which no queue can have"
        ));
    }
    // The layout the kernel derived must be the one the specification gives
    // for that size, recomputed here rather than trusted.
    let descriptors = queue_size * 16;
    let available = 6 + queue_size * 2;
    let used = 6 + queue_size * 8;
    let used_at = (descriptors + available + 3) & !3;
    let expected_total = used_at + used;
    if queue_total != expected_total {
        return Err(format!(
            "`{probe_event}` reported queue_total_length {queue_total} for a queue of \
             {queue_size}; the specification gives {expected_total}"
        ));
    }
    let enabled_here = record_bool(&record, "decode_enabled_here")
        .ok_or_else(|| format!("event `{probe_event}` has no decode_enabled_here"))?;
    println!(
        "Virtio network function verified: common at {common_base:#x} for {common_length:#x}, \
         notify at {notify_base:#x} for {notify_length:#x}, multiplier {multiplier}"
    );
    println!(
        "Handshake verified: agreed {agreed:#x}, status {status:#x}, \
         decoding enabled by the probe: {enabled_here}"
    );
    println!(
        "Queue verified: the device offers {queue_size} descriptors, which one queue \
         would occupy {queue_total} bytes to hold"
    );
    Ok(())
}
